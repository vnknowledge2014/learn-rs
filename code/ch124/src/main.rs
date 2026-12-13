#![forbid(unsafe_code)]

//! Chương 124 (Capstone IV): Đóng gói Agent Harness sản xuất, Chi phí MicroUsd, Prompt Registry,
//! Cache FNV-1a, Giao thức MCP JSON-RPC 2.0 thuần `std` & Kiểm toán Sẵn sàng (Modules 12–14).

pub use crate::cache::{CacheKey, CacheStats, RequestCache, fnv1a_64};
pub use crate::cost::{BudgetError, CostTracker, MicroUsd, ModelPricing, TokenUsage};
pub use crate::harness::{
    AgentHarness, HarnessConfig, HarnessError, HarnessTurnResult, ProductionReadinessReport,
    ReadinessCheck,
};
pub use crate::mcp::{
    InMemoryMcpClient, JsonRpcError, JsonRpcRequest, JsonRpcResponse, McpToolServer, McpToolSpec,
    format_inspection_report, inspect_tools,
};
pub use crate::prompts::{PromptError, PromptRegistry, PromptTemplate};

pub mod prompts {
    //! Quản lý phiên bản Prompt & kiểm tra thiếu biến giữ chỗ `{placeholder}` trước khi gọi LLM.

    use std::collections::{BTreeMap, BTreeSet};
    use std::fmt;

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct PromptTemplate {
        pub id: String,
        pub version: u32,
        pub template: String,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum PromptError {
        NotFound(String),
        VersionNotFound { id: String, version: u32 },
        CannotRollback(String),
        MissingPlaceholder(String),
    }

    impl fmt::Display for PromptError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::NotFound(id) => write!(f, "prompt '{id}' not registered"),
                Self::VersionNotFound { id, version } => {
                    write!(f, "prompt '{id}' v{version} not found")
                }
                Self::CannotRollback(id) => write!(f, "prompt '{id}' has no earlier version"),
                Self::MissingPlaceholder(key) => {
                    write!(f, "missing template variable '{{{key}}}'")
                }
            }
        }
    }

    impl std::error::Error for PromptError {}

    #[derive(Debug, Default, Clone)]
    pub struct PromptRegistry {
        versions: BTreeMap<String, Vec<PromptTemplate>>,
        active: BTreeMap<String, u32>,
    }

    impl PromptRegistry {
        pub fn new() -> Self {
            Self::default()
        }

        pub fn register_version(
            &mut self,
            id: impl Into<String>,
            template: impl Into<String>,
        ) -> u32 {
            let id = id.into();
            let list = self.versions.entry(id.clone()).or_default();
            let next_ver = list.last().map_or(1, |t| t.version + 1);
            list.push(PromptTemplate {
                id: id.clone(),
                version: next_ver,
                template: template.into(),
            });
            self.active.insert(id, next_ver);
            next_ver
        }

        pub fn set_active(&mut self, id: &str, version: u32) -> Result<(), PromptError> {
            let list = self
                .versions
                .get(id)
                .ok_or_else(|| PromptError::NotFound(id.to_string()))?;
            if !list.iter().any(|t| t.version == version) {
                return Err(PromptError::VersionNotFound {
                    id: id.to_string(),
                    version,
                });
            }
            self.active.insert(id.to_string(), version);
            Ok(())
        }

        pub fn rollback(&mut self, id: &str) -> Result<u32, PromptError> {
            let cur = *self
                .active
                .get(id)
                .ok_or_else(|| PromptError::NotFound(id.to_string()))?;
            if cur <= 1 {
                return Err(PromptError::CannotRollback(id.to_string()));
            }
            let prev = cur - 1;
            self.set_active(id, prev)?;
            Ok(prev)
        }

        pub fn active_template(&self, id: &str) -> Result<&PromptTemplate, PromptError> {
            let ver = *self
                .active
                .get(id)
                .ok_or_else(|| PromptError::NotFound(id.to_string()))?;
            let list = self
                .versions
                .get(id)
                .ok_or_else(|| PromptError::NotFound(id.to_string()))?;
            list.iter()
                .find(|t| t.version == ver)
                .ok_or_else(|| PromptError::VersionNotFound {
                    id: id.to_string(),
                    version: ver,
                })
        }

        /// Điền `{key}` theo danh sách `vars` và từ chối nếu còn bất kỳ placeholder nào bị bỏ trống.
        pub fn render(&self, id: &str, vars: &[(&str, &str)]) -> Result<String, PromptError> {
            let tpl = self.active_template(id)?;
            let var_map: BTreeMap<&str, &str> = vars.iter().copied().collect();
            let placeholders = extract_placeholders(&tpl.template);
            for ph in &placeholders {
                if !var_map.contains_key(ph.as_str()) {
                    return Err(PromptError::MissingPlaceholder(ph.clone()));
                }
            }
            let mut rendered = tpl.template.clone();
            for (k, v) in vars {
                rendered = rendered.replace(&format!("{{{k}}}"), v);
            }
            Ok(rendered)
        }
    }

    fn extract_placeholders(tpl: &str) -> BTreeSet<String> {
        let mut keys = BTreeSet::new();
        let bytes = tpl.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b'{'
                && let Some(end_rel) = bytes[i + 1..].iter().position(|&b| b == b'}')
            {
                let inner = &tpl[i + 1..i + 1 + end_rel];
                if !inner.is_empty()
                    && inner
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'_')
                {
                    keys.insert(inner.to_string());
                }
                i += 1 + end_rel + 1;
                continue;
            }
            i += 1;
        }
        keys
    }
}

pub mod cost {
    //! Kế toán chi phí số nguyên `MicroUsd(u64)` (1 USD = 1_000_000 micro-USD) + cầu dao ngân sách.

    use std::collections::BTreeMap;
    use std::fmt;

    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
    pub struct MicroUsd(pub u64);

    impl MicroUsd {
        pub const MICRO_PER_USD: u64 = 1_000_000;

        pub fn from_usd_cents(cents: u64) -> Self {
            Self(cents.saturating_mul(10_000))
        }

        pub fn checked_add(self, rhs: Self) -> Option<Self> {
            self.0.checked_add(rhs.0).map(Self)
        }

        pub fn saturating_sub(self, rhs: Self) -> Self {
            Self(self.0.saturating_sub(rhs.0))
        }
    }

    impl fmt::Display for MicroUsd {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let whole = self.0 / Self::MICRO_PER_USD;
            let frac = self.0 % Self::MICRO_PER_USD;
            write!(f, "{whole}.{frac:06} USD")
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct ModelPricing {
        pub input_per_million: u64,
        pub output_per_million: u64,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub struct TokenUsage {
        pub input_tokens: u64,
        pub output_tokens: u64,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum BudgetError {
        UnknownModelPricing(String),
        CapExceeded {
            spent: MicroUsd,
            attempted: MicroUsd,
            cap: MicroUsd,
        },
    }

    impl fmt::Display for BudgetError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::UnknownModelPricing(m) => write!(f, "no pricing table configured for '{m}'"),
                Self::CapExceeded {
                    spent,
                    attempted,
                    cap,
                } => write!(
                    f,
                    "budget cap exceeded: spent={spent}, attempted={attempted}, cap={cap}"
                ),
            }
        }
    }

    impl std::error::Error for BudgetError {}

    #[derive(Debug, Clone)]
    pub struct CostTracker {
        budget_cap: MicroUsd,
        total_spent: MicroUsd,
        pricing: BTreeMap<String, ModelPricing>,
        events: Vec<(String, TokenUsage, MicroUsd)>,
    }

    impl CostTracker {
        pub fn new(budget_cap: MicroUsd) -> Self {
            let mut pricing = BTreeMap::new();
            pricing.insert(
                "local-free".to_string(),
                ModelPricing {
                    input_per_million: 0,
                    output_per_million: 0,
                },
            );
            pricing.insert(
                "economy-model".to_string(),
                ModelPricing {
                    input_per_million: 150_000,  // 0.15 USD / 1M input
                    output_per_million: 600_000, // 0.60 USD / 1M output
                },
            );
            Self {
                budget_cap,
                total_spent: MicroUsd(0),
                pricing,
                events: Vec::new(),
            }
        }

        pub fn set_pricing(&mut self, model: impl Into<String>, price: ModelPricing) {
            self.pricing.insert(model.into(), price);
        }

        pub fn estimate_cost(
            &self,
            model: &str,
            usage: TokenUsage,
        ) -> Result<MicroUsd, BudgetError> {
            let p = self
                .pricing
                .get(model)
                .ok_or_else(|| BudgetError::UnknownModelPricing(model.to_string()))?;
            let in_cost = (usage.input_tokens as u128 * p.input_per_million as u128)
                / MicroUsd::MICRO_PER_USD as u128;
            let out_cost = (usage.output_tokens as u128 * p.output_per_million as u128)
                / MicroUsd::MICRO_PER_USD as u128;
            let total = (in_cost + out_cost).min(u64::MAX as u128) as u64;
            Ok(MicroUsd(total))
        }

        /// Ngắt cầu dao nếu khoản chi mới làm vượt `budget_cap`.
        pub fn record_usage(
            &mut self,
            model: &str,
            usage: TokenUsage,
        ) -> Result<MicroUsd, BudgetError> {
            let cost = self.estimate_cost(model, usage)?;
            let projected = self
                .total_spent
                .checked_add(cost)
                .ok_or(BudgetError::CapExceeded {
                    spent: self.total_spent,
                    attempted: cost,
                    cap: self.budget_cap,
                })?;
            if projected > self.budget_cap {
                return Err(BudgetError::CapExceeded {
                    spent: self.total_spent,
                    attempted: cost,
                    cap: self.budget_cap,
                });
            }
            self.total_spent = projected;
            self.events.push((model.to_string(), usage, cost));
            Ok(cost)
        }

        pub fn total_spent(&self) -> MicroUsd {
            self.total_spent
        }

        pub fn remaining_budget(&self) -> MicroUsd {
            self.budget_cap.saturating_sub(self.total_spent)
        }

        pub fn event_count(&self) -> usize {
            self.events.len()
        }
    }
}

pub mod cache {
    //! Bộ đệm yêu cầu tất định dùng băm FNV-1a 64-bit và khóa chuẩn hóa danh sách công cụ.

    use std::collections::BTreeMap;

    const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const FNV_PRIME: u64 = 0x0100_0000_01b3;

    pub fn fnv1a_64(input: &str) -> u64 {
        let mut hash = FNV_OFFSET;
        for &b in input.as_bytes() {
            hash ^= b as u64;
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        hash
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct CacheKey {
        pub hash: u64,
        pub canonical: String,
    }

    impl CacheKey {
        pub fn canonical(
            model: &str,
            prompt_version: u32,
            user_input: &str,
            tool_names: &[&str],
        ) -> Self {
            let mut sorted_tools: Vec<&str> = tool_names.to_vec();
            sorted_tools.sort_unstable();
            let canonical = format!(
                "m={model}|pv={prompt_version}|t=[{}]|q={user_input}",
                sorted_tools.join(",")
            );
            let hash = fnv1a_64(&canonical);
            Self { hash, canonical }
        }
    }

    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct CacheStats {
        pub hits: u64,
        pub misses: u64,
        pub evictions: u64,
        pub entries: usize,
    }

    #[derive(Debug, Clone)]
    struct CacheSlot {
        canonical: String,
        response: String,
        seq: u64,
    }

    #[derive(Debug, Clone)]
    pub struct RequestCache {
        max_entries: usize,
        next_seq: u64,
        slots: BTreeMap<u64, CacheSlot>,
        hits: u64,
        misses: u64,
        evictions: u64,
    }

    impl RequestCache {
        pub fn new(max_entries: usize) -> Self {
            Self {
                max_entries: max_entries.max(1),
                next_seq: 1,
                slots: BTreeMap::new(),
                hits: 0,
                misses: 0,
                evictions: 0,
            }
        }

        pub fn get(&mut self, key: &CacheKey) -> Option<&str> {
            match self.slots.get(&key.hash) {
                Some(slot) if slot.canonical == key.canonical => {
                    self.hits += 1;
                    Some(slot.response.as_str())
                }
                _ => {
                    self.misses += 1;
                    None
                }
            }
        }

        pub fn insert(&mut self, key: &CacheKey, response: impl Into<String>) {
            if !self.slots.contains_key(&key.hash)
                && self.slots.len() >= self.max_entries
                && let Some(oldest_hash) = self
                    .slots
                    .iter()
                    .min_by_key(|&(_, s)| s.seq)
                    .map(|(&h, _)| h)
            {
                self.slots.remove(&oldest_hash);
                self.evictions += 1;
            }
            let seq = self.next_seq;
            self.next_seq += 1;
            self.slots.insert(
                key.hash,
                CacheSlot {
                    canonical: key.canonical.clone(),
                    response: response.into(),
                    seq,
                },
            );
        }

        pub fn clear(&mut self) {
            self.slots.clear();
        }

        pub fn stats(&self) -> CacheStats {
            CacheStats {
                hits: self.hits,
                misses: self.misses,
                evictions: self.evictions,
                entries: self.slots.len(),
            }
        }
    }
}

pub mod mcp {
    //! Module 13: Giao thức MCP JSON-RPC 2.0 thuần `std` (`McpToolServer` + `inspect_tools` không cần LLM).

    use std::collections::BTreeMap;

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct McpToolSpec {
        pub name: String,
        pub description: String,
        pub required_params: Vec<String>,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct JsonRpcRequest {
        pub id: u64,
        pub method: String,
        pub params: BTreeMap<String, String>,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct JsonRpcError {
        pub code: i32,
        pub message: String,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct JsonRpcResponse {
        pub id: u64,
        pub result: Result<String, JsonRpcError>,
    }

    type ToolFn = Box<dyn Fn(&BTreeMap<String, String>) -> Result<String, String>>;

    struct RegisteredMcpTool {
        spec: McpToolSpec,
        handler: ToolFn,
    }

    #[derive(Default)]
    pub struct McpToolServer {
        tools: BTreeMap<String, RegisteredMcpTool>,
    }

    impl McpToolServer {
        pub fn new() -> Self {
            Self::default()
        }

        pub fn with_defaults() -> Self {
            let mut srv = Self::new();
            srv.register_tool(
                McpToolSpec {
                    name: "echo".into(),
                    description: "Echo a normalized UTF-8 payload".into(),
                    required_params: vec!["text".into()],
                },
                |params| Ok(params["text"].trim().to_string()),
            );
            srv.register_tool(
                McpToolSpec {
                    name: "word_count".into(),
                    description: "Count whitespace-delimited words in text".into(),
                    required_params: vec!["text".into()],
                },
                |params| Ok(params["text"].split_whitespace().count().to_string()),
            );
            srv.register_tool(
                McpToolSpec {
                    name: "kv_lookup".into(),
                    description: "Read static service metadata by key".into(),
                    required_params: vec!["key".into()],
                },
                |params| match params["key"].as_str() {
                    "runtime" => Ok("rust-2024-std".into()),
                    "protocol" => Ok("mcp-jsonrpc-2.0".into()),
                    other => Err(format!("unknown metadata key '{other}'")),
                },
            );
            srv
        }

        pub fn register_tool<F>(&mut self, spec: McpToolSpec, handler: F)
        where
            F: Fn(&BTreeMap<String, String>) -> Result<String, String> + 'static,
        {
            self.tools.insert(
                spec.name.clone(),
                RegisteredMcpTool {
                    spec,
                    handler: Box::new(handler),
                },
            );
        }

        pub fn handle_request(&self, req: &JsonRpcRequest) -> JsonRpcResponse {
            let result = match req.method.as_str() {
                "initialize" => Ok("protocolVersion=2024-11-05;server=learn-rs-mcp".to_string()),
                "tools/list" => {
                    let lines: Vec<String> = self
                        .tools
                        .values()
                        .map(|t| {
                            format!(
                                "{}|{}|{}",
                                t.spec.name,
                                t.spec.description,
                                t.spec.required_params.join(",")
                            )
                        })
                        .collect();
                    Ok(lines.join("\n"))
                }
                "tools/call" => self.handle_tool_call(&req.params),
                other => Err(JsonRpcError {
                    code: -32601,
                    message: format!("Method not found: {other}"),
                }),
            };
            JsonRpcResponse { id: req.id, result }
        }

        fn handle_tool_call(
            &self,
            params: &BTreeMap<String, String>,
        ) -> Result<String, JsonRpcError> {
            let name = params.get("name").ok_or_else(|| JsonRpcError {
                code: -32602,
                message: "missing param 'name'".to_string(),
            })?;
            let tool = self.tools.get(name).ok_or_else(|| JsonRpcError {
                code: -32602,
                message: format!("unknown MCP tool '{name}'"),
            })?;
            for req_key in &tool.spec.required_params {
                if !params.contains_key(req_key) {
                    return Err(JsonRpcError {
                        code: -32602,
                        message: format!("tool '{name}' missing required param '{req_key}'"),
                    });
                }
            }
            (tool.handler)(params).map_err(|msg| JsonRpcError {
                code: -32603,
                message: msg,
            })
        }
    }

    pub struct InMemoryMcpClient {
        server: McpToolServer,
        next_id: u64,
        pub calls_made: u64,
    }

    impl InMemoryMcpClient {
        pub fn new(server: McpToolServer) -> Self {
            Self {
                server,
                next_id: 1,
                calls_made: 0,
            }
        }

        fn send(
            &mut self,
            method: &str,
            params: BTreeMap<String, String>,
        ) -> Result<String, JsonRpcError> {
            let id = self.next_id;
            self.next_id += 1;
            self.calls_made += 1;
            self.server
                .handle_request(&JsonRpcRequest {
                    id,
                    method: method.to_string(),
                    params,
                })
                .result
        }

        pub fn initialize(&mut self) -> Result<String, JsonRpcError> {
            self.send("initialize", BTreeMap::new())
        }

        pub fn list_tools(&mut self) -> Result<Vec<McpToolSpec>, JsonRpcError> {
            let raw = self.send("tools/list", BTreeMap::new())?;
            let mut out = Vec::new();
            for line in raw.lines() {
                if line.trim().is_empty() {
                    continue;
                }
                let parts: Vec<&str> = line.splitn(3, '|').collect();
                if parts.len() == 3 {
                    let required_params = parts[2]
                        .split(',')
                        .filter(|s| !s.is_empty())
                        .map(ToString::to_string)
                        .collect();
                    out.push(McpToolSpec {
                        name: parts[0].to_string(),
                        description: parts[1].to_string(),
                        required_params,
                    });
                }
            }
            Ok(out)
        }

        pub fn call_tool(
            &mut self,
            name: &str,
            args: BTreeMap<String, String>,
        ) -> Result<String, JsonRpcError> {
            let mut params = args;
            params.insert("name".to_string(), name.to_string());
            self.send("tools/call", params)
        }
    }

    /// Tương đương `inspect_tools.py` trong Module 13: khám phá công cụ MCP KHÔNG TỐN TOKEN LLM.
    pub fn inspect_tools(client: &mut InMemoryMcpClient) -> Result<Vec<McpToolSpec>, String> {
        client.initialize().map_err(|e| e.message)?;
        client.list_tools().map_err(|e| e.message)
    }

    pub fn format_inspection_report(specs: &[McpToolSpec]) -> String {
        let mut out = format!("MCP Tools Discovered: {}\n", specs.len());
        for s in specs {
            out.push_str(&format!(
                "  - {} (params: [{}]): {}\n",
                s.name,
                s.required_params.join(", "),
                s.description
            ));
        }
        out
    }
}

pub mod harness {
    //! Modules 12 & 14: Gói điều phối `AgentHarness` hợp nhất và kiểm toán `ProductionReadinessReport`.

    use crate::cache::{CacheKey, RequestCache};
    use crate::cost::{BudgetError, CostTracker, MicroUsd, TokenUsage};
    use crate::mcp::{InMemoryMcpClient, JsonRpcError};
    use crate::prompts::{PromptError, PromptRegistry};
    use std::collections::BTreeMap;
    use std::fmt;

    #[derive(Debug, Clone)]
    pub struct HarnessConfig {
        pub model: String,
        pub prompt_id: String,
        pub budget_cap: MicroUsd,
        pub cache_capacity: usize,
        pub max_steps: usize,
        pub hitl_enabled: bool,
        pub tracing_enabled: bool,
        pub prompt_version_pinned: bool,
        pub mcp_discovery_verified: bool,
    }

    impl Default for HarnessConfig {
        fn default() -> Self {
            Self {
                model: "economy-model".to_string(),
                prompt_id: "default_agent".to_string(),
                budget_cap: MicroUsd::from_usd_cents(25),
                cache_capacity: 64,
                max_steps: 8,
                hitl_enabled: true,
                tracing_enabled: true,
                prompt_version_pinned: true,
                mcp_discovery_verified: true,
            }
        }
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct ReadinessCheck {
        pub id: &'static str,
        pub passed: bool,
        pub detail: String,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct ProductionReadinessReport {
        pub checks: Vec<ReadinessCheck>,
        pub score_out_of_7: usize,
        pub ready_for_prod: bool,
    }

    impl ProductionReadinessReport {
        /// Đánh giá 7 hạng mục sẵn sàng sản xuất theo lộ trình Module 14.
        pub fn evaluate(cfg: &HarnessConfig) -> Self {
            let checks = vec![
                ReadinessCheck {
                    id: "budget_cap_enforced",
                    passed: cfg.budget_cap.0 > 0,
                    detail: format!("cap={}", cfg.budget_cap),
                },
                ReadinessCheck {
                    id: "request_cache_enabled",
                    passed: cfg.cache_capacity > 0,
                    detail: format!("capacity={}", cfg.cache_capacity),
                },
                ReadinessCheck {
                    id: "bounded_step_loop",
                    passed: (1..=32).contains(&cfg.max_steps),
                    detail: format!("max_steps={}", cfg.max_steps),
                },
                ReadinessCheck {
                    id: "hitl_guardrails_active",
                    passed: cfg.hitl_enabled,
                    detail: format!("hitl={}", cfg.hitl_enabled),
                },
                ReadinessCheck {
                    id: "structured_tracing_enabled",
                    passed: cfg.tracing_enabled,
                    detail: format!("tracing={}", cfg.tracing_enabled),
                },
                ReadinessCheck {
                    id: "prompt_version_pinned",
                    passed: cfg.prompt_version_pinned,
                    detail: format!("pinned={}", cfg.prompt_version_pinned),
                },
                ReadinessCheck {
                    id: "mcp_tools_pre_inspected",
                    passed: cfg.mcp_discovery_verified,
                    detail: format!("mcp_verified={}", cfg.mcp_discovery_verified),
                },
            ];
            let score = checks.iter().filter(|c| c.passed).count();
            Self {
                ready_for_prod: score == checks.len(),
                score_out_of_7: score,
                checks,
            }
        }
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum HarnessError {
        Prompt(PromptError),
        Budget(BudgetError),
        Mcp(JsonRpcError),
    }

    impl fmt::Display for HarnessError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::Prompt(e) => write!(f, "prompt error: {e}"),
                Self::Budget(e) => write!(f, "budget error: {e}"),
                Self::Mcp(e) => write!(f, "MCP error {}: {}", e.code, e.message),
            }
        }
    }

    impl std::error::Error for HarnessError {}

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct HarnessTurnResult {
        pub prompt_version: u32,
        pub rendered_prompt: String,
        pub response: String,
        pub cache_hit: bool,
        pub cost: MicroUsd,
        pub mcp_output: Option<String>,
    }

    pub struct AgentHarness {
        pub config: HarnessConfig,
        pub prompts: PromptRegistry,
        pub cost: CostTracker,
        pub cache: RequestCache,
        pub mcp: InMemoryMcpClient,
    }

    impl AgentHarness {
        pub fn new(config: HarnessConfig, prompts: PromptRegistry, mcp: InMemoryMcpClient) -> Self {
            let cost = CostTracker::new(config.budget_cap);
            let cache = RequestCache::new(config.cache_capacity);
            Self {
                config,
                prompts,
                cost,
                cache,
                mcp,
            }
        }

        pub fn run_turn<F>(
            &mut self,
            vars: &[(&str, &str)],
            user_input: &str,
            mcp_call: Option<(&str, BTreeMap<String, String>)>,
            mut llm_fn: F,
        ) -> Result<HarnessTurnResult, HarnessError>
        where
            F: FnMut(&str, &str) -> (String, TokenUsage),
        {
            let active = self
                .prompts
                .active_template(&self.config.prompt_id)
                .map_err(HarnessError::Prompt)?;
            let prompt_version = active.version;
            let rendered_prompt = self
                .prompts
                .render(&self.config.prompt_id, vars)
                .map_err(HarnessError::Prompt)?;

            let tools = self.mcp.list_tools().map_err(HarnessError::Mcp)?;
            let tool_names: Vec<&str> = tools.iter().map(|t| t.name.as_str()).collect();
            let cache_key =
                CacheKey::canonical(&self.config.model, prompt_version, user_input, &tool_names);

            if let Some(cached) = self.cache.get(&cache_key) {
                return Ok(HarnessTurnResult {
                    prompt_version,
                    rendered_prompt,
                    response: cached.to_string(),
                    cache_hit: true,
                    cost: MicroUsd(0),
                    mcp_output: None,
                });
            }

            let mcp_output = if let Some((tool_name, args)) = mcp_call {
                Some(
                    self.mcp
                        .call_tool(tool_name, args)
                        .map_err(HarnessError::Mcp)?,
                )
            } else {
                None
            };

            let (reply, usage) = llm_fn(&rendered_prompt, mcp_output.as_deref().unwrap_or(""));
            let cost = self
                .cost
                .record_usage(&self.config.model, usage)
                .map_err(HarnessError::Budget)?;
            self.cache.insert(&cache_key, &reply);

            Ok(HarnessTurnResult {
                prompt_version,
                rendered_prompt,
                response: reply,
                cache_hit: false,
                cost,
                mcp_output,
            })
        }
    }
}

fn demo_offline() {
    println!("=== Ch124 (Capstone IV): Production Agent Harness & Pure-std MCP ===");

    // 1. Module 13: MCP Tool Server + Model-free inspection
    let mut mcp_client = InMemoryMcpClient::new(McpToolServer::with_defaults());
    let discovered = inspect_tools(&mut mcp_client).expect("mcp discovery ok");
    println!("{}", format_inspection_report(&discovered));

    // 2. Module 12: Prompt Registry + Versioning + MicroUsd + RequestCache
    let mut prompts = PromptRegistry::new();
    let v1 = prompts.register_version(
        "default_agent",
        "Role: {role}. Inspect MCP context deterministically.",
    );
    let cfg = HarnessConfig {
        budget_cap: MicroUsd::from_usd_cents(10), // 0.100000 USD
        ..HarnessConfig::default()
    };

    let mut harness = AgentHarness::new(cfg, prompts, mcp_client);
    let mut kv_args = std::collections::BTreeMap::new();
    kv_args.insert("key".to_string(), "runtime".to_string());

    let t1 = harness
        .run_turn(
            &[("role", "Rust Auditor")],
            "Which runtime powers this harness?",
            Some(("kv_lookup", kv_args.clone())),
            |_, mcp_out| {
                (
                    format!("Verified runtime via MCP: {mcp_out} (prompt v{v1})"),
                    TokenUsage {
                        input_tokens: 1_000,
                        output_tokens: 500,
                    },
                )
            },
        )
        .expect("turn 1 ok");
    let t2 = harness
        .run_turn(
            &[("role", "Rust Auditor")],
            "Which runtime powers this harness?",
            Some(("kv_lookup", kv_args)),
            |_, _| unreachable!("cache hit skips provider"),
        )
        .expect("turn 2 cached ok");

    println!(
        "[M12 Turn 1] cache_hit={} cost={} mcp={:?} reply={}",
        t1.cache_hit, t1.cost, t1.mcp_output, t1.response
    );
    println!(
        "[M12 Turn 2] cache_hit={} cost={} remaining_budget={}",
        t2.cache_hit,
        t2.cost,
        harness.cost.remaining_budget()
    );

    // 3. Module 14: Production Readiness Checklist
    let report = ProductionReadinessReport::evaluate(&harness.config);
    println!(
        "[M14 Readiness] score={}/7 ready_for_prod={}",
        report.score_out_of_7, report.ready_for_prod
    );
}

fn main() {
    demo_offline();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    #[test]
    fn prompt_registry_versions_rollbacks_and_checks_placeholders() {
        let mut reg = PromptRegistry::new();
        assert_eq!(reg.register_version("agent", "Hello {name}"), 1);
        assert_eq!(reg.register_version("agent", "Hi {name} in {env}"), 2);
        assert_eq!(
            reg.render("agent", &[("name", "An"), ("env", "prod")])
                .unwrap(),
            "Hi An in prod"
        );
        assert!(matches!(
            reg.render("agent", &[("name", "An")]),
            Err(PromptError::MissingPlaceholder(k)) if k == "env"
        ));

        let prev = reg.rollback("agent").unwrap();
        assert_eq!(prev, 1);
        assert_eq!(reg.render("agent", &[("name", "An")]).unwrap(), "Hello An");
        assert!(matches!(
            reg.rollback("agent"),
            Err(PromptError::CannotRollback(_))
        ));
    }

    #[test]
    fn micro_usd_cost_tracker_enforces_exact_budget_cap() {
        let mut tracker = CostTracker::new(MicroUsd(1_000)); // 0.001000 USD
        tracker.set_pricing(
            "test-model",
            ModelPricing {
                input_per_million: 1_000_000,  // 1 USD / 1M = 1 micro-USD per token
                output_per_million: 2_000_000, // 2 USD / 1M = 2 micro-USD per token
            },
        );
        let c1 = tracker
            .record_usage(
                "test-model",
                TokenUsage {
                    input_tokens: 300,
                    output_tokens: 200,
                },
            )
            .unwrap();
        assert_eq!(c1, MicroUsd(700));
        assert_eq!(tracker.remaining_budget(), MicroUsd(300));
        assert_eq!(format!("{}", tracker.total_spent()), "0.000700 USD");

        let err = tracker
            .record_usage(
                "test-model",
                TokenUsage {
                    input_tokens: 200,
                    output_tokens: 100,
                },
            )
            .unwrap_err();
        assert!(matches!(err, BudgetError::CapExceeded { .. }));
        assert_eq!(tracker.total_spent(), MicroUsd(700)); // Không trừ tiền khi bị chặn
    }

    #[test]
    fn request_cache_canonicalizes_tool_order_and_evicts_oldest() {
        let k1 = CacheKey::canonical("m1", 1, "hello", &["b", "a"]);
        let k2 = CacheKey::canonical("m1", 1, "hello", &["a", "b"]);
        assert_eq!(k1, k2);

        let mut cache = RequestCache::new(2);
        cache.insert(&k1, "resp_1");
        assert_eq!(cache.get(&k2), Some("resp_1"));

        let k_other1 = CacheKey::canonical("m1", 1, "q2", &[]);
        let k_other2 = CacheKey::canonical("m1", 1, "q3", &[]);
        cache.insert(&k_other1, "resp_2");
        cache.insert(&k_other2, "resp_3"); // Đẩy k1 (seq=1) ra ngoài
        assert!(cache.get(&k1).is_none());
        assert_eq!(cache.get(&k_other2), Some("resp_3"));
        let st = cache.stats();
        assert_eq!(st.evictions, 1);
        assert_eq!(st.hits, 2);
        assert_eq!(st.misses, 1);
    }

    #[test]
    fn mcp_client_discovers_and_invokes_tools_without_llm() {
        let mut client = InMemoryMcpClient::new(McpToolServer::with_defaults());
        let tools = inspect_tools(&mut client).unwrap();
        assert_eq!(tools.len(), 3);
        let report = format_inspection_report(&tools);
        assert!(report.contains("echo"));
        assert!(report.contains("word_count"));

        let mut args = BTreeMap::new();
        args.insert("text".to_string(), "Rust pure std MCP server".to_string());
        let wc = client.call_tool("word_count", args).unwrap();
        assert_eq!(wc, "5");
    }

    #[test]
    fn mcp_server_returns_standard_jsonrpc_error_codes() {
        let srv = McpToolServer::with_defaults();
        let bad_method = srv.handle_request(&JsonRpcRequest {
            id: 1,
            method: "resources/unknown".into(),
            params: BTreeMap::new(),
        });
        assert_eq!(bad_method.result.unwrap_err().code, -32601);

        let mut missing_param = BTreeMap::new();
        missing_param.insert("name".into(), "echo".into());
        let bad_params = srv.handle_request(&JsonRpcRequest {
            id: 2,
            method: "tools/call".into(),
            params: missing_param,
        });
        assert_eq!(bad_params.result.unwrap_err().code, -32602);
    }

    #[test]
    fn harness_integrates_cache_prompt_cost_and_mcp_cleanly() {
        let mut reg = PromptRegistry::new();
        reg.register_version("default_agent", "Task: {topic}");
        let client = InMemoryMcpClient::new(McpToolServer::with_defaults());
        let mut harness = AgentHarness::new(HarnessConfig::default(), reg, client);

        let mut provider_calls = 0usize;
        let mut args = BTreeMap::new();
        args.insert("text".into(), "  clean output  ".into());

        let r1 = harness
            .run_turn(
                &[("topic", "audit")],
                "check echo",
                Some(("echo", args.clone())),
                |prompt, mcp| {
                    provider_calls += 1;
                    assert_eq!(prompt, "Task: audit");
                    (
                        format!("Result:{mcp}"),
                        TokenUsage {
                            input_tokens: 1_000,
                            output_tokens: 1_000,
                        },
                    )
                },
            )
            .unwrap();
        assert!(!r1.cache_hit);
        assert_eq!(r1.response, "Result:clean output");

        let r2 = harness
            .run_turn(
                &[("topic", "audit")],
                "check echo",
                Some(("echo", args)),
                |_, _| {
                    provider_calls += 1;
                    ("never".into(), TokenUsage::default())
                },
            )
            .unwrap();
        assert!(r2.cache_hit);
        assert_eq!(r2.cost, MicroUsd(0));
        assert_eq!(provider_calls, 1);
    }

    #[test]
    fn harness_invalidates_cache_when_prompt_version_changes() {
        let mut reg = PromptRegistry::new();
        reg.register_version("default_agent", "V1:{q}");
        let client = InMemoryMcpClient::new(McpToolServer::with_defaults());
        let mut harness = AgentHarness::new(HarnessConfig::default(), reg, client);

        let r1 = harness
            .run_turn(&[("q", "x")], "same input", None, |p, _| {
                (p.to_string(), TokenUsage::default())
            })
            .unwrap();
        assert_eq!(r1.prompt_version, 1);

        harness.prompts.register_version("default_agent", "V2:{q}");
        let r2 = harness
            .run_turn(&[("q", "x")], "same input", None, |p, _| {
                (p.to_string(), TokenUsage::default())
            })
            .unwrap();
        assert!(!r2.cache_hit);
        assert_eq!(r2.prompt_version, 2);
        assert_eq!(r2.response, "V2:x");
    }

    #[test]
    fn production_readiness_audit_evaluates_all_seven_criteria() {
        let good = HarnessConfig::default();
        let rep = ProductionReadinessReport::evaluate(&good);
        assert_eq!(rep.score_out_of_7, 7);
        assert!(rep.ready_for_prod);

        let mut weak = good;
        weak.hitl_enabled = false;
        weak.budget_cap = MicroUsd(0);
        let bad_rep = ProductionReadinessReport::evaluate(&weak);
        assert_eq!(bad_rep.score_out_of_7, 5);
        assert!(!bad_rep.ready_for_prod);
    }

    #[test]
    fn fnv1a_is_deterministic_and_sensitive_to_single_bit_change() {
        assert_eq!(fnv1a_64("learn-rs"), fnv1a_64("learn-rs"));
        assert_ne!(fnv1a_64("learn-rs"), fnv1a_64("learn-rt"));
    }

    #[test]
    fn cost_tracker_handles_unknown_model_pricing_cleanly() {
        let mut tracker = CostTracker::new(MicroUsd(10_000));
        let err = tracker
            .record_usage("unlisted-model", TokenUsage::default())
            .unwrap_err();
        assert!(matches!(err, BudgetError::UnknownModelPricing(_)));
        assert_eq!(tracker.event_count(), 0);
    }

    #[test]
    fn prompt_registry_supports_explicit_version_activation_and_error() {
        let mut reg = PromptRegistry::new();
        reg.register_version("sys", "v1");
        reg.register_version("sys", "v2");
        reg.set_active("sys", 1).unwrap();
        assert_eq!(reg.active_template("sys").unwrap().template, "v1");
        assert!(matches!(
            reg.set_active("sys", 99),
            Err(PromptError::VersionNotFound { version: 99, .. })
        ));
    }

    #[test]
    fn request_cache_clear_resets_entries_but_preserves_historical_stats() {
        let mut cache = RequestCache::new(4);
        let k = CacheKey::canonical("m", 1, "q", &[]);
        cache.insert(&k, "ans");
        assert_eq!(cache.get(&k), Some("ans"));
        cache.clear();
        assert_eq!(cache.stats().entries, 0);
        assert!(cache.get(&k).is_none());
        assert_eq!(cache.stats().hits, 1);
        assert_eq!(cache.stats().misses, 1);
    }

    #[test]
    fn harness_propagates_budget_error_without_caching_failed_turn() {
        let mut reg = PromptRegistry::new();
        reg.register_version("default_agent", "Prompt:{x}");
        let cfg = HarnessConfig {
            budget_cap: MicroUsd(10), // Quá thấp cho economy-model
            ..HarnessConfig::default()
        };
        let client = InMemoryMcpClient::new(McpToolServer::with_defaults());
        let mut harness = AgentHarness::new(cfg, reg, client);

        let err = harness
            .run_turn(&[("x", "1")], "heavy", None, |_, _| {
                (
                    "expensive".into(),
                    TokenUsage {
                        input_tokens: 1_000_000,
                        output_tokens: 1_000,
                    },
                )
            })
            .unwrap_err();
        assert!(matches!(
            err,
            HarnessError::Budget(BudgetError::CapExceeded { .. })
        ));
        assert_eq!(harness.cache.stats().entries, 0);
    }

    #[test]
    fn mcp_server_supports_custom_tool_registration_and_handler_errors() {
        let mut srv = McpToolServer::new();
        srv.register_tool(
            McpToolSpec {
                name: "div".into(),
                description: "Divide two ints".into(),
                required_params: vec!["a".into(), "b".into()],
            },
            |p| {
                let a: i64 = p["a"].parse().map_err(|_| "bad a".to_string())?;
                let b: i64 = p["b"].parse().map_err(|_| "bad b".to_string())?;
                if b == 0 {
                    Err("divide by zero".into())
                } else {
                    Ok((a / b).to_string())
                }
            },
        );
        let mut client = InMemoryMcpClient::new(srv);
        let mut args = BTreeMap::new();
        args.insert("a".into(), "10".into());
        args.insert("b".into(), "0".into());
        let err = client.call_tool("div", args).unwrap_err();
        assert_eq!(err.code, -32603);
        assert_eq!(err.message, "divide by zero");
    }

    #[test]
    fn readiness_audit_flags_each_disabled_production_guard() {
        let cfg = HarnessConfig {
            budget_cap: MicroUsd(0),
            cache_capacity: 0,
            max_steps: 0,
            hitl_enabled: false,
            tracing_enabled: false,
            prompt_version_pinned: false,
            mcp_discovery_verified: false,
            ..HarnessConfig::default()
        };
        let rep = ProductionReadinessReport::evaluate(&cfg);
        assert_eq!(rep.score_out_of_7, 0);
        assert!(!rep.ready_for_prod);
        assert!(rep.checks.iter().all(|c| !c.passed));
    }

    #[test]
    fn mcp_unknown_tool_call_returns_invalid_params_minus_32602() {
        let mut client = InMemoryMcpClient::new(McpToolServer::with_defaults());
        let err = client.call_tool("ghost_tool", BTreeMap::new()).unwrap_err();
        assert_eq!(err.code, -32602);
        assert!(err.message.contains("unknown MCP tool"));
    }

    #[test]
    fn micro_usd_rounding_and_saturating_sub_behave_safely() {
        assert_eq!(MicroUsd(1_250_000).to_string(), "1.250000 USD");
        assert_eq!(MicroUsd(10).saturating_sub(MicroUsd(99)), MicroUsd(0));
        assert!(MicroUsd(u64::MAX).checked_add(MicroUsd(1)).is_none());
    }

    #[test]
    fn harness_propagates_prompt_placeholder_error() {
        let mut reg = PromptRegistry::new();
        reg.register_version("default_agent", "Missing {secret_var}");
        let client = InMemoryMcpClient::new(McpToolServer::with_defaults());
        let mut harness = AgentHarness::new(HarnessConfig::default(), reg, client);
        let err = harness
            .run_turn(&[], "hi", None, |_, _| {
                ("nope".into(), TokenUsage::default())
            })
            .unwrap_err();
        assert!(matches!(
            err,
            HarnessError::Prompt(PromptError::MissingPlaceholder(k)) if k == "secret_var"
        ));
    }

    #[test]
    fn request_cache_zero_capacity_clamps_to_one_slot() {
        let mut cache = RequestCache::new(0);
        let k1 = CacheKey::canonical("m", 1, "q1", &[]);
        let k2 = CacheKey::canonical("m", 1, "q2", &[]);
        cache.insert(&k1, "a1");
        cache.insert(&k2, "a2");
        assert!(cache.get(&k1).is_none());
        assert_eq!(cache.get(&k2), Some("a2"));
        assert_eq!(cache.stats().evictions, 1);
    }

    #[test]
    fn prompt_registry_ignores_empty_or_non_identifier_braces() {
        let mut reg = PromptRegistry::new();
        reg.register_version("json_hint", "Send {} or {bad-key} with {valid_key}");
        let rendered = reg
            .render("json_hint", &[("valid_key", "OK")])
            .expect("ignores non-placeholder braces");
        assert_eq!(rendered, "Send {} or {bad-key} with OK");
    }
}
