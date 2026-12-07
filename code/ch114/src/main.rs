#![forbid(unsafe_code)]

//! # Chương 114 — Xây Dựng Oh-My-OpenCode Từ Đầu (`mini-omo`)
//!
//! Mô phỏng clean-room kiến trúc điều phối đa tác tử của `code-yeongyu/oh-my-openagent`
//! (`v5.1.101`, commit `f6fa4db30c3f41d82b9fa14d2bd9dd31355a0690`) bằng Rust 2024 thuần `std`:
//!
//! - **Bước 1:** `ConfigLayer` Monoid + biên tin cậy `ProjectSafeLayer` (`UserOnlyKeys`) + `SkillScope`
//! - **Bước 2:** 11 tác tử & 9 danh mục, đường ống `resolve_model` với `Provenance` & `ModelGate` nghiêm ngặt
//! - **Bước 3:** `Hashline` v1 (`LINE#ID` từ `xxh32`, seed dòng trống, kiểm chứng áp dụng & vá từ dưới lên)
//! - **Bước 4:** Chuỗi hook Kleisli 5 tầng (`HookVerdict<T>`) với `prometheus-md-only` & `no-hephaestus-non-gpt`
//! - **Bước 5:** `ConcurrencyPool` FIFO 3 tầng (cờ `settled`) & cổng lũy đẳng `PromptGateState`
//! - **Bước 6:** `BackgroundManager` reducer thuần & cầu dao ngắt vòng lặp 20 lần gọi công cụ giống nhau
//! - **Bước 7:** `PlanWork<S>` Typestate, `Boulder`/`RalphGoalMachine`, `DagCheckpoint` WAL, AST-Grep & LSP
//! - **Bước 8:** `MockOmoHost` chạy kịch bản end-to-end tất định 100% offline.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;
use std::marker::PhantomData;

// ============================================================================
// BƯỚC 1: CONFIGLAYER MONOID, BIÊN TIN CẬY PROJECTSAFELAYER & SKILLSCOPE
// ============================================================================

/// Các khóa nguy hiểm có thể gây ô nhiễm nguyên mẫu khi nạp JSON/JSONC.
pub const UNSAFE_OBJECT_KEYS: &[&str] = &["__proto__", "constructor", "prototype"];

/// Các khóa đặc quyền chỉ được phép đến từ tầng cấu hình người dùng (`user`).
pub const USER_ONLY_KEYS: &[&str] = &["mcp_env_allowlist", "playwright_mcp_args"];

/// Chiến lược lặp của vòng lặp `Ralph` / `Goal`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LoopStrategy {
    /// Đặt lại ngữ cảnh phiên giữa các vòng lặp.
    Reset,
    /// Tiếp tục trên cùng phiên hiện tại.
    Continue,
}

/// Mức suy luận / biến thể của mô hình ngôn ngữ.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Effort {
    Off,
    Low,
    Medium,
    High,
    XHigh,
    Max,
}

impl Effort {
    /// Nhãn chuẩn hóa dạng chuỗi của biến thể.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::XHigh => "xhigh",
            Self::Max => "max",
        }
    }
}

/// Giá trị vô hướng hoặc danh sách trong cờ cấu hình mở rộng.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScalarValue {
    Bool(bool),
    Int(i64),
    Str(String),
    List(Vec<String>),
}

/// Ghi đè cục bộ cho một tác tử, tạo thành Monoid thiên phải theo từng trường.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AgentOverride {
    pub model: Option<String>,
    pub variant: Option<Effort>,
    pub disabled: Option<bool>,
    pub temperature_milli: Option<u16>,
}

impl AgentOverride {
    /// Gộp hai bản ghi đè tác tử theo quy tắc phần tử bên phải thắng khi có giá trị.
    pub fn merge(&self, overlay: &Self) -> Self {
        Self {
            model: overlay.model.clone().or_else(|| self.model.clone()),
            variant: overlay.variant.or(self.variant),
            disabled: overlay.disabled.or(self.disabled),
            temperature_milli: overlay.temperature_milli.or(self.temperature_milli),
        }
    }
}

/// Ghi đè cục bộ cho một danh mục ủy quyền (`category`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CategoryOverride {
    pub model: Option<String>,
    pub variant: Option<Effort>,
    pub prompt_append: Option<String>,
}

impl CategoryOverride {
    /// Gộp hai bản ghi đè danh mục (thiên phải, kết hợp).
    pub fn merge(&self, overlay: &Self) -> Self {
        Self {
            model: overlay.model.clone().or_else(|| self.model.clone()),
            variant: overlay.variant.or(self.variant),
            prompt_append: overlay
                .prompt_append
                .clone()
                .or_else(|| self.prompt_append.clone()),
        }
    }
}

/// Cấu hình mục tiêu v5 (`goal`) thay thế cho `ralph_loop` cũ.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GoalConfig {
    pub max_iterations: Option<u32>,
    pub completion_promise: Option<String>,
    pub strategy: Option<LoopStrategy>,
}

impl GoalConfig {
    /// Gộp hai cấu hình mục tiêu theo quy tắc thiên phải.
    pub fn merge(&self, overlay: &Self) -> Self {
        Self {
            max_iterations: overlay.max_iterations.or(self.max_iterations),
            completion_promise: overlay
                .completion_promise
                .clone()
                .or_else(|| self.completion_promise.clone()),
            strategy: overlay.strategy.or(self.strategy),
        }
    }
}

/// Hàm phụ trợ gộp hai `BTreeMap` có giá trị tự biết gộp (`merge`) theo từng khóa.
fn merge_named_map<V: Clone>(
    base: &BTreeMap<String, V>,
    overlay: &BTreeMap<String, V>,
    combine: impl Fn(&V, &V) -> V,
) -> BTreeMap<String, V> {
    let mut out = base.clone();
    for (key, right_val) in overlay {
        let merged = match out.get(key) {
            Some(left_val) => combine(left_val, right_val),
            None => right_val.clone(),
        };
        out.insert(key.clone(), merged);
    }
    out
}

/// Tầng cấu hình Oh-My-OpenCode tạo thành **Vị nhóm (Monoid)** dưới phép gộp sâu thiên phải.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConfigLayer {
    pub agents: BTreeMap<String, AgentOverride>,
    pub categories: BTreeMap<String, CategoryOverride>,
    pub disabled_providers: BTreeSet<String>,
    pub disabled_agents: BTreeSet<String>,
    pub disabled_hooks: BTreeSet<String>,
    pub mcp_env_allowlist: Option<Vec<String>>,
    pub playwright_mcp_args: Option<Vec<String>>,
    pub default_concurrency: Option<usize>,
    pub provider_concurrency: BTreeMap<String, usize>,
    pub model_concurrency: BTreeMap<String, usize>,
    pub default_model: Option<String>,
    pub truncate_all_tool_outputs: Option<bool>,
    pub legacy_ralph_loop: Option<GoalConfig>,
    pub goal: Option<GoalConfig>,
    pub custom_flags: BTreeMap<String, ScalarValue>,
}

impl ConfigLayer {
    /// Phần tử đơn vị của Monoid cấu hình.
    pub fn empty() -> Self {
        Self::default()
    }

    /// Gắn một cờ tùy biến đồng thời tự động lọc các khóa không an toàn (`UNSAFE_OBJECT_KEYS`).
    pub fn with_flag(mut self, key: &str, value: ScalarValue) -> Self {
        if !UNSAFE_OBJECT_KEYS.contains(&key) {
            self.custom_flags.insert(key.to_string(), value);
        }
        self
    }

    /// Phép hợp nhất kết hợp thiên phải: `a.merge(b)` giữ bản đồ lồng nhau và ghi đè vô hướng.
    pub fn merge(&self, overlay: &Self) -> Self {
        let mut custom_flags = self.custom_flags.clone();
        for (k, v) in &overlay.custom_flags {
            if !UNSAFE_OBJECT_KEYS.contains(&k.as_str()) {
                custom_flags.insert(k.clone(), v.clone());
            }
        }

        let mut provider_concurrency = self.provider_concurrency.clone();
        for (k, v) in &overlay.provider_concurrency {
            provider_concurrency.insert(k.clone(), *v);
        }

        let mut model_concurrency = self.model_concurrency.clone();
        for (k, v) in &overlay.model_concurrency {
            model_concurrency.insert(k.clone(), *v);
        }

        let goal = match (&self.goal, &overlay.goal) {
            (Some(l), Some(r)) => Some(l.merge(r)),
            (None, Some(r)) => Some(r.clone()),
            (Some(l), None) => Some(l.clone()),
            (None, None) => None,
        };

        let legacy_ralph_loop = match (&self.legacy_ralph_loop, &overlay.legacy_ralph_loop) {
            (Some(l), Some(r)) => Some(l.merge(r)),
            (None, Some(r)) => Some(r.clone()),
            (Some(l), None) => Some(l.clone()),
            (None, None) => None,
        };

        Self {
            agents: merge_named_map(&self.agents, &overlay.agents, AgentOverride::merge),
            categories: merge_named_map(
                &self.categories,
                &overlay.categories,
                CategoryOverride::merge,
            ),
            disabled_providers: self
                .disabled_providers
                .union(&overlay.disabled_providers)
                .cloned()
                .collect(),
            disabled_agents: self
                .disabled_agents
                .union(&overlay.disabled_agents)
                .cloned()
                .collect(),
            disabled_hooks: self
                .disabled_hooks
                .union(&overlay.disabled_hooks)
                .cloned()
                .collect(),
            mcp_env_allowlist: overlay
                .mcp_env_allowlist
                .clone()
                .or_else(|| self.mcp_env_allowlist.clone()),
            playwright_mcp_args: overlay
                .playwright_mcp_args
                .clone()
                .or_else(|| self.playwright_mcp_args.clone()),
            default_concurrency: overlay.default_concurrency.or(self.default_concurrency),
            provider_concurrency,
            model_concurrency,
            default_model: overlay
                .default_model
                .clone()
                .or_else(|| self.default_model.clone()),
            truncate_all_tool_outputs: overlay
                .truncate_all_tool_outputs
                .or(self.truncate_all_tool_outputs),
            legacy_ralph_loop,
            goal,
            custom_flags,
        }
    }

    /// Gấp dãy các tầng cấu hình theo thứ tự ưu tiên tăng dần.
    pub fn merge_all(layers: &[ConfigLayer]) -> Self {
        layers
            .iter()
            .fold(Self::empty(), |acc, layer| acc.merge(layer))
    }

    /// Di trú trường `ralph_loop` cũ sang `goal` nếu chưa có cấu hình `goal` ghi đè.
    pub fn migrate_legacy_ralph(mut self) -> Self {
        if let Some(legacy) = self.legacy_ralph_loop.take() {
            self.goal = Some(match self.goal {
                Some(current) => legacy.merge(&current),
                None => legacy,
            });
        }
        self
    }
}

/// Kiểu bọc (Newtype witness) chứng nhận tầng dự án đã qua thanh lọc biên tin cậy.
///
/// Trường bên trong là riêng tư nên không thể đưa tầng dự án thô vào hàm hợp nhất
/// mà không đi qua [`sanitize_project_layer`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectSafeLayer(ConfigLayer);

impl ProjectSafeLayer {
    /// Truy cập tầng cấu hình đã được tước bỏ mọi khóa đặc quyền của người dùng.
    pub fn as_layer(&self) -> &ConfigLayer {
        &self.0
    }
}

/// Tước bỏ các khóa đặc quyền (`UserOnlyKeys`) và khóa nguy hiểm khỏi tầng dự án không tin cậy.
pub fn sanitize_project_layer(mut raw: ConfigLayer) -> ProjectSafeLayer {
    raw.mcp_env_allowlist = None;
    raw.playwright_mcp_args = None;
    raw.custom_flags.retain(|key, _| {
        !USER_ONLY_KEYS.contains(&key.as_str())
            && !UNSAFE_OBJECT_KEYS.contains(&key.as_str())
            && !key.ends_with(".playwright_mcp_args")
    });
    ProjectSafeLayer(raw)
}

/// Hợp nhất chuỗi cấu hình nhiều tầng với bảo đảm tầng dự án đã đi qua cổng lọc an toàn.
pub fn compose_config_layers(
    user: &ConfigLayer,
    project: &ProjectSafeLayer,
    harness: &ConfigLayer,
    profile: &ConfigLayer,
) -> ConfigLayer {
    ConfigLayer::merge_all(&[
        user.clone(),
        project.as_layer().clone(),
        harness.clone(),
        profile.clone(),
    ])
    .migrate_legacy_ralph()
}

/// Phạm vi nạp kỹ năng (`tools/skill/scope-priority.ts`) tạo thành thứ tự ưu tiên toàn phần.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SkillScope {
    Builtin,
    Config,
    Plugin,
    Shared,
    OpenCode,
    OpenCodeProject,
    User,
    Project,
}

impl SkillScope {
    /// Trả về trọng số ưu tiên chuẩn của OMO: `Project(4) > User(3) > Workspace(2) > Builtin(1)`.
    pub const fn priority(self) -> u8 {
        match self {
            Self::Project => 4,
            Self::User => 3,
            Self::OpenCode | Self::OpenCodeProject => 2,
            Self::Shared | Self::Plugin | Self::Config | Self::Builtin => 1,
        }
    }
}

/// Mô tả một kỹ năng ứng viên trước khi khử trùng lặp theo phạm vi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillEntry {
    pub name: String,
    pub scope: SkillScope,
    pub description: String,
    pub mcp_server: Option<String>,
}

/// Giải quyết danh sách kỹ năng tất định theo thứ tự `(priority DESC, name ASC)` độc lập hoán vị.
pub fn resolve_skills(entries: &[SkillEntry]) -> Vec<SkillEntry> {
    let mut chosen: BTreeMap<String, SkillEntry> = BTreeMap::new();
    for entry in entries {
        match chosen.get(&entry.name) {
            Some(existing)
                if (
                    existing.scope.priority(),
                    existing.scope,
                    &existing.description,
                ) >= (entry.scope.priority(), entry.scope, &entry.description) => {}
            _ => {
                chosen.insert(entry.name.clone(), entry.clone());
            }
        }
    }
    let mut out: Vec<SkillEntry> = chosen.into_values().collect();
    out.sort_by(|a, b| {
        b.scope
            .priority()
            .cmp(&a.scope.priority())
            .then_with(|| a.name.cmp(&b.name))
    });
    out
}

// ============================================================================
// BƯỚC 2: 11 TÁC TỬ, 9 DANH MỤC, ĐƯỜNG ỐNG RESOLVE_MODEL & MODELGATE
// ============================================================================

/// Chế độ hoạt động của tác tử (`primary` hoặc `subagent`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentMode {
    Primary,
    Subagent,
}

/// Bậc chi phí vận hành của tác tử.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentCost {
    Free,
    Cheap,
    Standard,
    Expensive,
}

/// Danh sách 11 tác tử tích hợp trong `agents/builtin-agents.ts`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AgentKind {
    Sisyphus,
    Hephaestus,
    Prometheus,
    Atlas,
    Oracle,
    Librarian,
    Explore,
    MultimodalLooker,
    Metis,
    Momus,
    SisyphusJunior,
}

impl AgentKind {
    /// Mảng tĩnh gồm đủ 11 tác tử chuẩn theo thứ tự chính tắc.
    pub const fn all() -> [Self; 11] {
        [
            Self::Sisyphus,
            Self::Hephaestus,
            Self::Prometheus,
            Self::Atlas,
            Self::Oracle,
            Self::Librarian,
            Self::Explore,
            Self::MultimodalLooker,
            Self::Metis,
            Self::Momus,
            Self::SisyphusJunior,
        ]
    }

    /// Khóa định danh viết thường dùng trong cấu hình và hook.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Sisyphus => "sisyphus",
            Self::Hephaestus => "hephaestus",
            Self::Prometheus => "prometheus",
            Self::Atlas => "atlas",
            Self::Oracle => "oracle",
            Self::Librarian => "librarian",
            Self::Explore => "explore",
            Self::MultimodalLooker => "multimodal-looker",
            Self::Metis => "metis",
            Self::Momus => "momus",
            Self::SisyphusJunior => "sisyphus-junior",
        }
    }

    /// Phân loại tác tử chính hay tác tử con.
    pub const fn mode(self) -> AgentMode {
        match self {
            Self::Sisyphus | Self::Hephaestus | Self::Prometheus | Self::Atlas => {
                AgentMode::Primary
            }
            _ => AgentMode::Subagent,
        }
    }

    /// Bậc chi phí tham chiếu của từng tác tử.
    pub const fn cost(self) -> AgentCost {
        match self {
            Self::Explore => AgentCost::Free,
            Self::Librarian | Self::MultimodalLooker => AgentCost::Cheap,
            Self::Sisyphus | Self::Hephaestus | Self::Prometheus | Self::SisyphusJunior => {
                AgentCost::Standard
            }
            Self::Atlas | Self::Oracle | Self::Metis | Self::Momus => AgentCost::Expensive,
        }
    }

    /// Thứ hạng sắp xếp UI bảo toàn bộ tứ đầu `Sisyphus -> Hephaestus -> Prometheus -> Atlas`.
    pub const fn sort_rank(self) -> u8 {
        match self {
            Self::Sisyphus => 0,
            Self::Hephaestus => 1,
            Self::Prometheus => 2,
            Self::Atlas => 3,
            Self::Oracle => 4,
            Self::Librarian => 5,
            Self::Explore => 6,
            Self::MultimodalLooker => 7,
            Self::Metis => 8,
            Self::Momus => 9,
            Self::SisyphusJunior => 10,
        }
    }
}

/// Sắp xếp lát cắt tác tử theo thứ tự chính tắc giống `installAgentSortShim`.
pub fn sort_agents_canonical(agents: &mut [AgentKind]) {
    agents.sort_by_key(|agent| agent.sort_rank());
}

/// 9 danh mục ủy quyền tích hợp của Oh-My-OpenCode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CategoryKind {
    VisualEngineering,
    Artistry,
    Ultrabrain,
    DeepLow,
    DeepHigh,
    Quick,
    UnspecifiedLow,
    UnspecifiedHigh,
    Writing,
}

/// Đặc tả tĩnh cho một danh mục ủy quyền.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategorySpec {
    pub kind: CategoryKind,
    pub gate: ModelGate,
    pub fallback_chain: Vec<FallbackRung>,
    pub prompt_append: &'static str,
}

impl CategoryKind {
    /// Đủ 9 danh mục tích hợp.
    pub const fn all() -> [Self; 9] {
        [
            Self::VisualEngineering,
            Self::Artistry,
            Self::Ultrabrain,
            Self::DeepLow,
            Self::DeepHigh,
            Self::Quick,
            Self::UnspecifiedLow,
            Self::UnspecifiedHigh,
            Self::Writing,
        ]
    }

    /// Tên danh mục chuẩn hóa.
    pub const fn key(self) -> &'static str {
        match self {
            Self::VisualEngineering => "visual-engineering",
            Self::Artistry => "artistry",
            Self::Ultrabrain => "ultrabrain",
            Self::DeepLow => "deep-low",
            Self::DeepHigh => "deep-high",
            Self::Quick => "quick",
            Self::UnspecifiedLow => "unspecified-low",
            Self::UnspecifiedHigh => "unspecified-high",
            Self::Writing => "writing",
        }
    }

    /// Trả về đặc tả chuỗi dự phòng và cổng mô hình nghiêm ngặt của danh mục.
    pub fn default_spec(self) -> CategorySpec {
        let rung = |providers: &[&str], model: &str, variant: Option<Effort>| FallbackRung {
            providers: providers.iter().map(|p| (*p).to_string()).collect(),
            model: model.to_string(),
            variant,
        };
        match self {
            Self::VisualEngineering => CategorySpec {
                kind: self,
                gate: ModelGate::ungated(),
                fallback_chain: vec![
                    rung(
                        &["google", "google-vertex", "opencode"],
                        "gemini-4-argon",
                        Some(Effort::Low),
                    ),
                    rung(
                        &["anthropic", "github-copilot", "opencode"],
                        "claude-opus-5-5",
                        Some(Effort::Max),
                    ),
                ],
                prompt_append: "Ưu tiên thiết kế thị giác, bố cục tinh gọn và khả năng truy cập.",
            },
            Self::Artistry => CategorySpec {
                kind: self,
                gate: ModelGate::ungated(),
                fallback_chain: vec![
                    rung(
                        &["anthropic", "github-copilot", "opencode"],
                        "claude-fable-5-2",
                        Some(Effort::Max),
                    ),
                    rung(
                        &["anthropic", "github-copilot", "opencode"],
                        "claude-opus-5-5",
                        Some(Effort::Max),
                    ),
                ],
                prompt_append: "Ưu tiên giải pháp sáng tạo khác chuẩn và diễn đạt tinh tế.",
            },
            Self::Ultrabrain => CategorySpec {
                kind: self,
                gate: ModelGate::strict(&["gpt-6.2-astra"]),
                fallback_chain: vec![rung(
                    &["openai", "chatgpt-subscription", "opencode"],
                    "gpt-6.2-astra",
                    Some(Effort::Max),
                )],
                prompt_append: "Lý luận logic bậc cao; từ chối hạ cấp sang mô hình nhanh.",
            },
            Self::DeepLow => CategorySpec {
                kind: self,
                gate: ModelGate::strict(&["gpt-6.2-sol"]),
                fallback_chain: vec![rung(
                    &["openai", "chatgpt-subscription"],
                    "gpt-6.2-sol",
                    Some(Effort::Medium),
                )],
                prompt_append: "Nghiên cứu tự chủ mức vừa trên dòng GPT-6.2 Sol chính xác.",
            },
            Self::DeepHigh => CategorySpec {
                kind: self,
                gate: ModelGate::strict(&["gpt-6.2-astra"]),
                fallback_chain: vec![rung(
                    &["openai", "chatgpt-subscription", "opencode"],
                    "gpt-6.2-astra",
                    Some(Effort::High),
                )],
                prompt_append: "Nghiên cứu sâu định hướng mục tiêu trên GPT-6.2 Astra.",
            },
            Self::Quick => CategorySpec {
                kind: self,
                gate: ModelGate::ungated(),
                fallback_chain: vec![
                    rung(
                        &["openai", "chatgpt-subscription"],
                        "gpt-6-luna-fast",
                        Some(Effort::Low),
                    ),
                    rung(
                        &["anthropic", "github-copilot"],
                        "claude-haiku-5-5",
                        Some(Effort::Medium),
                    ),
                    rung(&["deepseek"], "deepseek-flash", Some(Effort::Off)),
                ],
                prompt_append: "Tác vụ nhỏ, gọn, phản hồi độ trễ thấp.",
            },
            Self::UnspecifiedLow => CategorySpec {
                kind: self,
                gate: ModelGate::ungated(),
                fallback_chain: vec![
                    rung(
                        &["anthropic", "github-copilot", "opencode"],
                        "claude-sonnet-5-5",
                        Some(Effort::Medium),
                    ),
                    rung(
                        &["openai", "chatgpt-subscription"],
                        "gpt-6.2-sol",
                        Some(Effort::Medium),
                    ),
                ],
                prompt_append: "Tác vụ tổng quát độ phức tạp thấp tới trung bình.",
            },
            Self::UnspecifiedHigh => CategorySpec {
                kind: self,
                gate: ModelGate::ungated(),
                fallback_chain: vec![
                    rung(
                        &["anthropic", "github-copilot", "opencode"],
                        "claude-opus-5-5",
                        Some(Effort::Medium),
                    ),
                    rung(
                        &["zai-coding-plan", "opencode-go"],
                        "glm-5.3",
                        Some(Effort::Max),
                    ),
                ],
                prompt_append: "Tác vụ tổng quát đòi hỏi độ tin cậy cao.",
            },
            Self::Writing => CategorySpec {
                kind: self,
                gate: ModelGate::strict(&["gemini-4-argon", "claude-opus-5-5", "claude-opus-4-6"]),
                fallback_chain: vec![
                    rung(
                        &["google", "google-vertex", "opencode"],
                        "gemini-4-argon",
                        Some(Effort::Low),
                    ),
                    rung(
                        &["anthropic", "github-copilot", "opencode"],
                        "claude-opus-5-5",
                        Some(Effort::Low),
                    ),
                ],
                prompt_append: "Biên soạn tài liệu kỹ thuật rõ mạch lạc theo đúng tông ngữ.",
            },
        }
    }
}

/// Định danh mô hình đã chuẩn hóa dạng `provider/model`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ModelId(pub String);

impl ModelId {
    /// Phân tích và kiểm chứng định danh `provider/model`.
    pub fn new(raw: &str) -> Result<Self, RoutingError> {
        let trimmed = raw.trim();
        let Some((provider, model)) = trimmed.split_once('/') else {
            return Err(RoutingError::InvalidModelId(raw.to_string()));
        };
        if provider.is_empty() || model.is_empty() {
            return Err(RoutingError::InvalidModelId(raw.to_string()));
        }
        Ok(Self(trimmed.to_string()))
    }

    /// Tên nhà cung cấp (phần trước dấu `/`).
    pub fn provider(&self) -> &str {
        self.0.split_once('/').map_or("", |(p, _)| p)
    }

    /// Tên mô hình (phần sau dấu `/`).
    pub fn model_name(&self) -> &str {
        self.0.split_once('/').map_or(self.0.as_str(), |(_, m)| m)
    }

    /// Kiểm tra xem mô hình có thuộc họ GPT hay không (dùng cho rào chắn Hephaestus).
    pub fn is_gpt_family(&self) -> bool {
        self.model_name().starts_with("gpt-")
    }
}

impl fmt::Display for ModelId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Nguồn gốc quyết định mô hình trong đường ống định tuyến.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provenance {
    Override,
    CategoryDefault,
    ProviderFallback,
    SystemDefault,
}

/// Một nấc dự phòng trong danh sách ưu tiên nhà cung cấp.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FallbackRung {
    pub providers: Vec<String>,
    pub model: String,
    pub variant: Option<Effort>,
}

/// Rào chắn mô hình nghiêm ngặt cho tác tử hoặc danh mục.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModelGate {
    pub requires_providers: Vec<String>,
    pub requires_models: Vec<String>,
    pub requires_any_model: bool,
    pub disabled_providers: BTreeSet<String>,
}

impl ModelGate {
    /// Cổng mở không đòi mô hình độc quyền.
    pub fn ungated() -> Self {
        Self::default()
    }

    /// Cổng nghiêm ngặt: chỉ cho phép các tên mô hình chính xác, cấm rơi xuống mặc định hệ thống.
    pub fn strict(models: &[&str]) -> Self {
        Self {
            requires_providers: Vec::new(),
            requires_models: models.iter().map(|m| (*m).to_string()).collect(),
            requires_any_model: true,
            disabled_providers: BTreeSet::new(),
        }
    }
}

/// Danh mục mô hình và nhà cung cấp đang kết nối tại thời điểm phân giải.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModelCatalog {
    pub available_models: BTreeSet<ModelId>,
    pub connected_providers: Option<BTreeSet<String>>,
}

/// Yêu cầu phân giải mô hình thuần hàm không I/O.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelRequest {
    pub is_primary: bool,
    pub ui_selected_model: Option<ModelId>,
    pub user_model: Option<ModelId>,
    pub user_fallback_models: Vec<ModelId>,
    pub category_default_model: Option<ModelId>,
    pub gate: ModelGate,
    pub fallback_chain: Vec<FallbackRung>,
    pub system_default_model: Option<ModelId>,
}

/// Kết quả phân giải mô hình kèm bằng chứng nguồn gốc (`Provenance`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelDecision {
    pub model: ModelId,
    pub variant: Option<Effort>,
    pub provenance: Provenance,
    pub attempted: Vec<String>,
}

/// Lỗi trong đường ống định tuyến mô hình.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RoutingError {
    InvalidModelId(String),
    GateRefused {
        reason: String,
        attempted: Vec<String>,
    },
    NoAvailableModel {
        attempted: Vec<String>,
    },
}

/// Bộ kết hợp lọc danh mục mô hình theo `ModelGate` trước khi dò chuỗi dự phòng.
pub fn filter_catalog_by_gate(catalog: &ModelCatalog, gate: &ModelGate) -> ModelCatalog {
    let available_models = catalog
        .available_models
        .iter()
        .filter(|model| !gate.disabled_providers.contains(model.provider()))
        .filter(|model| {
            gate.requires_providers.is_empty()
                || gate
                    .requires_providers
                    .iter()
                    .any(|p| p == model.provider())
        })
        .filter(|model| {
            gate.requires_models.is_empty()
                || gate
                    .requires_models
                    .iter()
                    .any(|req| req == model.model_name())
        })
        .cloned()
        .collect();

    let connected_providers = catalog.connected_providers.as_ref().map(|providers| {
        providers
            .iter()
            .filter(|p| !gate.disabled_providers.contains(*p))
            .filter(|p| {
                gate.requires_providers.is_empty()
                    || gate.requires_providers.iter().any(|req| req == *p)
            })
            .cloned()
            .collect()
    });

    ModelCatalog {
        available_models,
        connected_providers,
    }
}

fn find_inherited_variant(model: &ModelId, chain: &[FallbackRung]) -> Option<Effort> {
    chain.iter().find_map(|rung| {
        if rung.providers.iter().any(|p| p == model.provider()) && rung.model == model.model_name()
        {
            rung.variant
        } else {
            None
        }
    })
}

fn model_allowed_by_gate(model: &ModelId, gate: &ModelGate) -> bool {
    if gate.disabled_providers.contains(model.provider()) {
        return false;
    }
    if !gate.requires_providers.is_empty()
        && !gate
            .requires_providers
            .iter()
            .any(|p| p == model.provider())
    {
        return false;
    }
    if !gate.requires_models.is_empty()
        && !gate.requires_models.iter().any(|m| m == model.model_name())
    {
        return false;
    }
    true
}

/// Đường ống phân giải mô hình thuần hàm theo đúng 6 bậc ưu tiên của `model-core`.
pub fn resolve_model(
    req: &ModelRequest,
    catalog: &ModelCatalog,
) -> Result<ModelDecision, RoutingError> {
    let gated = filter_catalog_by_gate(catalog, &req.gate);
    let mut attempted = Vec::new();

    if req.is_primary
        && let Some(ui_model) = &req.ui_selected_model
    {
        attempted.push(ui_model.0.clone());
        if model_allowed_by_gate(ui_model, &req.gate) {
            return Ok(ModelDecision {
                model: ui_model.clone(),
                variant: None,
                provenance: Provenance::Override,
                attempted,
            });
        }
    }

    if let Some(user_model) = &req.user_model {
        attempted.push(user_model.0.clone());
        if model_allowed_by_gate(user_model, &req.gate) {
            let inherited = find_inherited_variant(user_model, &req.fallback_chain);
            return Ok(ModelDecision {
                model: user_model.clone(),
                variant: inherited,
                provenance: Provenance::Override,
                attempted,
            });
        }
    }

    if let Some(cat_default) = &req.category_default_model {
        attempted.push(cat_default.0.clone());
        if gated.available_models.contains(cat_default) {
            return Ok(ModelDecision {
                model: cat_default.clone(),
                variant: None,
                provenance: Provenance::CategoryDefault,
                attempted,
            });
        }
    }

    for user_fb in &req.user_fallback_models {
        attempted.push(user_fb.0.clone());
        if gated.available_models.contains(user_fb) {
            return Ok(ModelDecision {
                model: user_fb.clone(),
                variant: None,
                provenance: Provenance::ProviderFallback,
                attempted,
            });
        }
    }

    let matched_rung = req.fallback_chain.iter().find_map(|rung| {
        rung.providers.iter().find_map(|provider| {
            if req.gate.disabled_providers.contains(provider) {
                return None;
            }
            let candidate = ModelId(format!("{provider}/{}", rung.model));
            attempted.push(candidate.0.clone());
            if !gated.available_models.is_empty() {
                gated
                    .available_models
                    .contains(&candidate)
                    .then_some((candidate, rung.variant))
            } else if let Some(connected) = &gated.connected_providers {
                (connected.contains(provider) && model_allowed_by_gate(&candidate, &req.gate))
                    .then_some((candidate, rung.variant))
            } else {
                None
            }
        })
    });

    if let Some((model, variant)) = matched_rung {
        return Ok(ModelDecision {
            model,
            variant,
            provenance: Provenance::ProviderFallback,
            attempted,
        });
    }

    if req.gate.requires_any_model {
        return Err(RoutingError::GateRefused {
            reason: format!(
                "cổng nghiêm ngặt từ chối hạ cấp: cần một trong {:?}",
                req.gate.requires_models
            ),
            attempted,
        });
    }

    if let Some(sys_default) = &req.system_default_model
        && !req.gate.disabled_providers.contains(sys_default.provider())
    {
        return Ok(ModelDecision {
            model: sys_default.clone(),
            variant: None,
            provenance: Provenance::SystemDefault,
            attempted,
        });
    }

    Err(RoutingError::NoAvailableModel { attempted })
}

/// Phân loại lỗi runtime để quyết định có thử lại sang mô hình dự phòng hay không.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FallbackErrorKind {
    MissingApiKey,
    InvalidApiKey,
    ModelNotFound,
    QuotaExceeded,
    ContextOverflow,
    ContentFilter,
    HttpStatus(u16),
    TerminalQuotaAbort,
    Abort,
}

/// Bộ phân loại lỗi runtime thuần hàm theo `runtime-fallback-error-classifier.ts`.
pub fn classify_runtime_error(
    status: Option<u16>,
    error_name: &str,
    message: &str,
) -> FallbackErrorKind {
    let name_norm: String = error_name
        .to_ascii_lowercase()
        .chars()
        .filter(|c| *c != '_' && *c != '-')
        .collect();
    let msg_lower = message.to_ascii_lowercase();

    if msg_lower.contains("terminal quota")
        || msg_lower.contains("terminal_quota_exhausted")
        || msg_lower.contains("hard billing limit")
    {
        return FallbackErrorKind::TerminalQuotaAbort;
    }
    if name_norm.contains("aborterror") || name_norm.contains("messageabortederror") {
        return FallbackErrorKind::Abort;
    }
    if name_norm == "contextoverflowerror" || msg_lower.contains("context overflow") {
        return FallbackErrorKind::ContextOverflow;
    }
    if name_norm.contains("contentfiltererror") {
        return FallbackErrorKind::ContentFilter;
    }
    if name_norm.contains("loadapi") || msg_lower.contains("api key is missing") {
        return FallbackErrorKind::MissingApiKey;
    }
    if msg_lower.contains("api key") && msg_lower.contains("must be a string") {
        return FallbackErrorKind::InvalidApiKey;
    }
    if name_norm.contains("modelnotfounderror") || msg_lower.contains("model not found") {
        return FallbackErrorKind::ModelNotFound;
    }
    if name_norm.contains("quotaexceeded")
        || name_norm.contains("resourceexhausted")
        || msg_lower.contains("quota exceeded")
        || msg_lower.contains("usage limit")
    {
        return FallbackErrorKind::QuotaExceeded;
    }
    if let Some(code) = status {
        return FallbackErrorKind::HttpStatus(code);
    }
    FallbackErrorKind::Abort
}

/// Xác định lỗi có đủ điều kiện kích hoạt reactive fallback hay phải nhường lại (vd. ContextOverflow).
pub fn is_retryable_error(kind: &FallbackErrorKind, retry_on_statuses: &[u16]) -> bool {
    match kind {
        FallbackErrorKind::Abort
        | FallbackErrorKind::TerminalQuotaAbort
        | FallbackErrorKind::ContextOverflow
        | FallbackErrorKind::InvalidApiKey => false,
        FallbackErrorKind::MissingApiKey
        | FallbackErrorKind::ModelNotFound
        | FallbackErrorKind::QuotaExceeded
        | FallbackErrorKind::ContentFilter => true,
        FallbackErrorKind::HttpStatus(code) => retry_on_statuses.contains(code),
    }
}

/// Bộ điều khiển dự phòng chủ động (`hooks/model-fallback`) chọn mô hình chưa hỏng trước lượt gọi.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProactiveFallbackController {
    pub failed_models: BTreeSet<ModelId>,
}

impl ProactiveFallbackController {
    /// Ghi nhận một mô hình vừa thất bại để các lượt gọi tiếp theo bỏ qua trước khi gửi.
    pub fn mark_failed(&mut self, model: ModelId) {
        self.failed_models.insert(model);
    }

    /// Chọn mô hình khả dụng đầu tiên trong chuỗi mà chưa bị đánh dấu lỗi.
    pub fn select_next_available(&self, chain: &[ModelId]) -> Option<ModelId> {
        chain
            .iter()
            .find(|candidate| !self.failed_models.contains(*candidate))
            .cloned()
    }
}

/// Chọn mô hình kế tiếp cho reactive fallback nếu lỗi thuộc nhóm cho phép thử lại.
pub fn reactive_fallback_next(
    chain: &[ModelId],
    failed_so_far: &BTreeSet<ModelId>,
    err: &FallbackErrorKind,
    retry_on_statuses: &[u16],
) -> Option<ModelId> {
    if !is_retryable_error(err, retry_on_statuses) {
        return None;
    }
    chain
        .iter()
        .find(|candidate| !failed_so_far.contains(*candidate))
        .cloned()
}

// ============================================================================
// BƯỚC 3: HASHLINE V1 (XXH32, HASHLINE_DICT, KIỂM CHỨNG ÁP DỤNG & VÁ TỪ DƯỚI LÊN)
// ============================================================================

/// Bảng 16 ký tự ít gây nhầm lẫn dùng cho neo `LINE#ID` của `hashline-core`.
pub const NIBBLE_STR: &str = "ZPMQVRWSNKTXJBYH";

/// Bảng ánh xạ 256 thẻ 2 ký tự sinh tất định từ `NIBBLE_STR`.
pub const HASHLINE_DICT: [&str; 256] = [
    "ZZ", "ZP", "ZM", "ZQ", "ZV", "ZR", "ZW", "ZS", "ZN", "ZK", "ZT", "ZX", "ZJ", "ZB", "ZY", "ZH",
    "PZ", "PP", "PM", "PQ", "PV", "PR", "PW", "PS", "PN", "PK", "PT", "PX", "PJ", "PB", "PY", "PH",
    "MZ", "MP", "MM", "MQ", "MV", "MR", "MW", "MS", "MN", "MK", "MT", "MX", "MJ", "MB", "MY", "MH",
    "QZ", "QP", "QM", "QQ", "QV", "QR", "QW", "QS", "QN", "QK", "QT", "QX", "QJ", "QB", "QY", "QH",
    "VZ", "VP", "VM", "VQ", "VV", "VR", "VW", "VS", "VN", "VK", "VT", "VX", "VJ", "VB", "VY", "VH",
    "RZ", "RP", "RM", "RQ", "RV", "RR", "RW", "RS", "RN", "RK", "RT", "RX", "RJ", "RB", "RY", "RH",
    "WZ", "WP", "WM", "WQ", "WV", "WR", "WW", "WS", "WN", "WK", "WT", "WX", "WJ", "WB", "WY", "WH",
    "SZ", "SP", "SM", "SQ", "SV", "SR", "SW", "SS", "SN", "SK", "ST", "SX", "SJ", "SB", "SY", "SH",
    "NZ", "NP", "NM", "NQ", "NV", "NR", "NW", "NS", "NN", "NK", "NT", "NX", "NJ", "NB", "NY", "NH",
    "KZ", "KP", "KM", "KQ", "KV", "KR", "KW", "KS", "KN", "KK", "KT", "KX", "KJ", "KB", "KY", "KH",
    "TZ", "TP", "TM", "TQ", "TV", "TR", "TW", "TS", "TN", "TK", "TT", "TX", "TJ", "TB", "TY", "TH",
    "XZ", "XP", "XM", "XQ", "XV", "XR", "XW", "XS", "XN", "XK", "XT", "XX", "XJ", "XB", "XY", "XH",
    "JZ", "JP", "JM", "JQ", "JV", "JR", "JW", "JS", "JN", "JK", "JT", "JX", "JJ", "JB", "JY", "JH",
    "BZ", "BP", "BM", "BQ", "BV", "BR", "BW", "BS", "BN", "BK", "BT", "BX", "BJ", "BB", "BY", "BH",
    "YZ", "YP", "YM", "YQ", "YV", "YR", "YW", "YS", "YN", "YK", "YT", "YX", "YJ", "YB", "YY", "YH",
    "HZ", "HP", "HM", "HQ", "HV", "HR", "HW", "HS", "HN", "HK", "HT", "HX", "HJ", "HB", "HY", "HH",
];

/// Hàm băm thuần `xxh32` không `unsafe`, khớp từng bit với `packages/hashline-core/src/xxhash32.ts`.
pub fn xxh32(input: &[u8], seed: u32) -> u32 {
    const PRIME1: u32 = 0x9e37_79b1;
    const PRIME2: u32 = 0x85eb_ca77;
    const PRIME3: u32 = 0xc2b2_ae3d;
    const PRIME4: u32 = 0x27d4_eb2f;
    const PRIME5: u32 = 0x1656_67b1;

    let round32 = |acc: u32, lane: u32| -> u32 {
        acc.wrapping_add(lane.wrapping_mul(PRIME2))
            .rotate_left(13)
            .wrapping_mul(PRIME1)
    };

    let len = input.len();
    let mut offset = 0usize;
    let mut hash: u32;

    if len >= 16 {
        let mut v1 = seed.wrapping_add(PRIME1).wrapping_add(PRIME2);
        let mut v2 = seed.wrapping_add(PRIME2);
        let mut v3 = seed;
        let mut v4 = seed.wrapping_sub(PRIME1);

        while offset + 16 <= len {
            let l1 = u32::from_le_bytes([
                input[offset],
                input[offset + 1],
                input[offset + 2],
                input[offset + 3],
            ]);
            let l2 = u32::from_le_bytes([
                input[offset + 4],
                input[offset + 5],
                input[offset + 6],
                input[offset + 7],
            ]);
            let l3 = u32::from_le_bytes([
                input[offset + 8],
                input[offset + 9],
                input[offset + 10],
                input[offset + 11],
            ]);
            let l4 = u32::from_le_bytes([
                input[offset + 12],
                input[offset + 13],
                input[offset + 14],
                input[offset + 15],
            ]);
            v1 = round32(v1, l1);
            v2 = round32(v2, l2);
            v3 = round32(v3, l3);
            v4 = round32(v4, l4);
            offset += 16;
        }

        hash = v1
            .rotate_left(1)
            .wrapping_add(v2.rotate_left(7))
            .wrapping_add(v3.rotate_left(12))
            .wrapping_add(v4.rotate_left(18));
    } else {
        hash = seed.wrapping_add(PRIME5);
    }

    hash = hash.wrapping_add(len as u32);

    while offset + 4 <= len {
        let lane = u32::from_le_bytes([
            input[offset],
            input[offset + 1],
            input[offset + 2],
            input[offset + 3],
        ]);
        hash = hash
            .wrapping_add(lane.wrapping_mul(PRIME3))
            .rotate_left(17)
            .wrapping_mul(PRIME4);
        offset += 4;
    }

    while offset < len {
        hash = hash
            .wrapping_add(u32::from(input[offset]).wrapping_mul(PRIME5))
            .rotate_left(11)
            .wrapping_mul(PRIME1);
        offset += 1;
    }

    hash ^= hash >> 15;
    hash = hash.wrapping_mul(PRIME2);
    hash ^= hash >> 13;
    hash = hash.wrapping_mul(PRIME3);
    hash ^ (hash >> 16)
}

/// Tính thẻ băm 2 ký tự cho một dòng: dùng seed `0` nếu có chữ/số, ngược lại dùng `line_number`.
pub fn compute_line_hash(line_number: usize, content: &str) -> &'static str {
    let no_cr = content.replace('\r', "");
    let normalized = no_cr.trim_end();
    let has_significant = normalized.chars().any(char::is_alphanumeric);
    let seed = if has_significant {
        0
    } else {
        line_number as u32
    };
    let digest = xxh32(normalized.as_bytes(), seed);
    HASHLINE_DICT[(digest % 256) as usize]
}

/// Định dạng toàn bộ nội dung tệp thành từng dòng `LINE#ID|content`.
pub fn format_hash_lines(source: &str) -> String {
    if source.is_empty() {
        return String::new();
    }
    source
        .split('\n')
        .enumerate()
        .map(|(idx, line)| {
            let line_no = idx + 1;
            let hash = compute_line_hash(line_no, line);
            format!("{line_no}#{hash}|{line}")
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Neo dòng đã phân tích gồm số dòng 1-based và thẻ băm 2 ký tự.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineRef {
    pub line: usize,
    pub hash: String,
}

/// Phân tích chuỗi neo như `12#VK` hoặc `>>> 12#VK|code` thành `LineRef`.
pub fn parse_line_ref(raw: &str) -> Result<LineRef, HashlineError> {
    let mut s = raw.trim();
    if let Some(rest) = s.strip_prefix(">>>") {
        s = rest.trim_start();
    } else if let Some(rest) = s.strip_prefix('+') {
        s = rest.trim_start();
    } else if let Some(rest) = s.strip_prefix('-') {
        s = rest.trim_start();
    }
    if let Some((left, _)) = s.split_once('|') {
        s = left.trim();
    }
    let Some((line_part, hash_part)) = s.split_once('#') else {
        return Err(HashlineError::InvalidRef(raw.to_string()));
    };
    let line_str = line_part.trim();
    let hash_str = hash_part.trim();
    let line = line_str
        .parse::<usize>()
        .map_err(|_| HashlineError::InvalidRef(raw.to_string()))?;
    if line == 0 || hash_str.len() != 2 || !hash_str.chars().all(|c| NIBBLE_STR.contains(c)) {
        return Err(HashlineError::InvalidRef(raw.to_string()));
    }
    Ok(LineRef {
        line,
        hash: hash_str.to_string(),
    })
}

/// Các phép sửa tệp gắn neo nội dung (`HashlineEdit`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum HashEdit {
    ReplaceLine {
        pos: String,
        lines: Vec<String>,
    },
    ReplaceRange {
        pos: String,
        end: String,
        lines: Vec<String>,
    },
    InsertAfter {
        pos: String,
        lines: Vec<String>,
    },
    InsertBefore {
        pos: String,
        lines: Vec<String>,
    },
}

impl HashEdit {
    fn refs(&self) -> Vec<&str> {
        match self {
            Self::ReplaceLine { pos, .. }
            | Self::InsertAfter { pos, .. }
            | Self::InsertBefore { pos, .. } => vec![pos.as_str()],
            Self::ReplaceRange { pos, end, .. } => vec![pos.as_str(), end.as_str()],
        }
    }

    fn sort_key(&self) -> (usize, u8) {
        let line = match self {
            Self::ReplaceLine { pos, .. } => parse_line_ref(pos).map_or(0, |r| r.line),
            Self::ReplaceRange { end, .. } => parse_line_ref(end).map_or(0, |r| r.line),
            Self::InsertAfter { pos, .. } | Self::InsertBefore { pos, .. } => {
                parse_line_ref(pos).map_or(0, |r| r.line)
            }
        };
        let precedence = match self {
            Self::ReplaceLine { .. } | Self::ReplaceRange { .. } => 0,
            Self::InsertAfter { .. } => 1,
            Self::InsertBefore { .. } => 2,
        };
        (line, precedence)
    }
}

/// Thông tin một neo bị lệch hash so với nội dung tệp hiện tại.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HashMismatch {
    pub line: usize,
    pub expected_hash: String,
    pub actual_hash: String,
}

/// Lỗi khi kiểm chứng hoặc áp dụng lô sửa đổi Hashline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HashlineError {
    InvalidRef(String),
    OutOfBounds {
        line: usize,
        total_lines: usize,
    },
    InvalidRange {
        start: usize,
        end: usize,
    },
    OverlappingRanges {
        first: (usize, usize),
        second: (usize, usize),
    },
    StaleAnchors(Vec<HashMismatch>),
}

/// Kết quả áp dụng nguyên tử một lô `HashEdit`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HashlineApplyReport {
    pub content: String,
    pub noop_edits: usize,
    pub deduplicated_edits: usize,
}

/// Kiểm chứng **toàn bộ** neo trong lô theo kiểu Applicative (gom đủ mọi dòng lệch hash).
pub fn validate_hash_edits(lines: &[&str], edits: &[HashEdit]) -> Result<(), HashlineError> {
    let mut mismatches = Vec::new();
    let mut ranges = Vec::new();

    for edit in edits {
        for raw_ref in edit.refs() {
            let parsed = parse_line_ref(raw_ref)?;
            if parsed.line > lines.len() {
                return Err(HashlineError::OutOfBounds {
                    line: parsed.line,
                    total_lines: lines.len(),
                });
            }
            let actual = compute_line_hash(parsed.line, lines[parsed.line - 1]);
            if actual != parsed.hash {
                mismatches.push(HashMismatch {
                    line: parsed.line,
                    expected_hash: parsed.hash,
                    actual_hash: actual.to_string(),
                });
            }
        }
        if let HashEdit::ReplaceRange { pos, end, .. } = edit {
            let start_line = parse_line_ref(pos)?.line;
            let end_line = parse_line_ref(end)?.line;
            if start_line > end_line {
                return Err(HashlineError::InvalidRange {
                    start: start_line,
                    end: end_line,
                });
            }
            ranges.push((start_line, end_line));
        }
    }

    if !mismatches.is_empty() {
        return Err(HashlineError::StaleAnchors(mismatches));
    }

    ranges.sort_unstable();
    for pair in ranges.windows(2) {
        if pair[1].0 <= pair[0].1 {
            return Err(HashlineError::OverlappingRanges {
                first: pair[0],
                second: pair[1],
            });
        }
    }
    Ok(())
}

/// Áp dụng các phép sửa Hashline theo thứ tự từ dưới lên để không làm dịch số dòng còn lại.
pub fn apply_hashline_edits(
    source: &str,
    edits: &[HashEdit],
) -> Result<HashlineApplyReport, HashlineError> {
    if edits.is_empty() {
        return Ok(HashlineApplyReport {
            content: source.to_string(),
            noop_edits: 0,
            deduplicated_edits: 0,
        });
    }

    let mut unique_edits: Vec<HashEdit> = Vec::new();
    let mut deduplicated_edits = 0usize;
    for edit in edits {
        if unique_edits.contains(edit) {
            deduplicated_edits += 1;
        } else {
            unique_edits.push(edit.clone());
        }
    }

    let raw_lines: Vec<&str> = if source.is_empty() {
        Vec::new()
    } else {
        source.split('\n').collect()
    };
    validate_hash_edits(&raw_lines, &unique_edits)?;

    unique_edits.sort_by(|a, b| {
        let (la, pa) = a.sort_key();
        let (lb, pb) = b.sort_key();
        lb.cmp(&la).then_with(|| pa.cmp(&pb))
    });

    let mut lines: Vec<String> = raw_lines.into_iter().map(str::to_string).collect();
    let mut noop_edits = 0usize;

    for edit in unique_edits {
        let before = lines.clone();
        match edit {
            HashEdit::ReplaceLine { pos, lines: rep } => {
                let idx = parse_line_ref(&pos)?.line - 1;
                lines.splice(idx..=idx, rep);
            }
            HashEdit::ReplaceRange {
                pos,
                end,
                lines: rep,
            } => {
                let start_idx = parse_line_ref(&pos)?.line - 1;
                let end_idx = parse_line_ref(&end)?.line - 1;
                lines.splice(start_idx..=end_idx, rep);
            }
            HashEdit::InsertAfter { pos, lines: ins } => {
                let idx = parse_line_ref(&pos)?.line;
                lines.splice(idx..idx, ins);
            }
            HashEdit::InsertBefore { pos, lines: ins } => {
                let idx = parse_line_ref(&pos)?.line - 1;
                lines.splice(idx..idx, ins);
            }
        }
        if lines == before {
            noop_edits += 1;
        }
    }

    Ok(HashlineApplyReport {
        content: lines.join("\n"),
        noop_edits,
        deduplicated_edits,
    })
}

// ============================================================================
// BƯỚC 4: CHUỖI HOOK KLEISLI 5 TẦNG (HOOKVERDICT<T>, QUY TẮC AN TOÀN & CẮT NGẮN)
// ============================================================================

/// 5 tầng vòng đời hook theo đúng kiến trúc `createHooks()` của Oh-My-OpenCode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HookTier {
    Session = 1,
    ToolGuard = 2,
    Transform = 3,
    Continuation = 4,
    Skill = 5,
}

/// Phán quyết đại số của một hook, hỗ trợ phép buộc Kleisli (`and_then`) và đoản mạch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HookVerdict<T> {
    Continue(T),
    ShortCircuit(T),
    Deny(String),
}

impl<T> HookVerdict<T> {
    /// Ánh xạ giá trị bên trong nếu chưa bị từ chối (`Functor`).
    pub fn map<U>(self, f: impl FnOnce(T) -> U) -> HookVerdict<U> {
        match self {
            Self::Continue(val) => HookVerdict::Continue(f(val)),
            Self::ShortCircuit(val) => HookVerdict::ShortCircuit(f(val)),
            Self::Deny(reason) => HookVerdict::Deny(reason),
        }
    }

    /// Phép ghép nội biến Kleisli `T -> HookVerdict<T>`: `ShortCircuit` thoát sớm giữ nguyên `T`.
    pub fn bind_same(self, f: impl FnOnce(T) -> Self) -> Self {
        match self {
            Self::Continue(val) => f(val),
            Self::ShortCircuit(val) => Self::ShortCircuit(val),
            Self::Deny(reason) => Self::Deny(reason),
        }
    }
}

/// Ngữ cảnh truyền qua chuỗi hook 5 tầng.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HookInvocation {
    pub agent: AgentKind,
    pub resolved_model: ModelId,
    pub tool_name: Option<String>,
    pub target_path: Option<String>,
    pub file_content: Option<String>,
    pub tool_output: Option<String>,
    pub max_output_chars: usize,
    pub prompt_text: String,
    pub read_files: BTreeSet<String>,
    pub existing_files: BTreeSet<String>,
    pub stop_requested: bool,
    pub category: Option<CategoryKind>,
    pub attached_skills: BTreeSet<String>,
    pub annotations: Vec<String>,
    pub disabled_hooks: BTreeSet<String>,
}

impl HookInvocation {
    /// Khởi tạo ngữ cảnh hook tối giản cho một tác tử và mô hình đã phân giải.
    pub fn new(agent: AgentKind, resolved_model: ModelId) -> Self {
        Self {
            agent,
            resolved_model,
            tool_name: None,
            target_path: None,
            file_content: None,
            tool_output: None,
            max_output_chars: 120,
            prompt_text: String::new(),
            read_files: BTreeSet::new(),
            existing_files: BTreeSet::new(),
            stop_requested: false,
            category: None,
            attached_skills: BTreeSet::new(),
            annotations: Vec::new(),
            disabled_hooks: BTreeSet::new(),
        }
    }
}

/// Bộ mô tả một hook thuộc một tầng xác định.
#[derive(Clone, Copy)]
pub struct HookDescriptor {
    pub id: &'static str,
    pub tier: HookTier,
    pub apply: fn(HookInvocation) -> HookVerdict<HookInvocation>,
}

/// Chạy chuỗi hook qua 5 tầng theo thứ tự `Session -> ToolGuard -> Transform -> Continuation -> Skill`.
pub fn run_hook_chain(
    hooks: &[HookDescriptor],
    initial: HookInvocation,
) -> HookVerdict<HookInvocation> {
    let mut ordered: Vec<HookDescriptor> = hooks.to_vec();
    ordered.sort_by_key(|h| h.tier);

    ordered
        .into_iter()
        .fold(HookVerdict::Continue(initial), |verdict, hook| {
            verdict.bind_same(|ctx| {
                if ctx.disabled_hooks.contains(hook.id) {
                    HookVerdict::Continue(ctx)
                } else {
                    (hook.apply)(ctx)
                }
            })
        })
}

fn hook_no_hephaestus_non_gpt(ctx: HookInvocation) -> HookVerdict<HookInvocation> {
    if ctx.agent == AgentKind::Hephaestus && !ctx.resolved_model.is_gpt_family() {
        return HookVerdict::Deny(format!(
            "Hephaestus yêu cầu mô hình họ GPT, nhận `{}` — hãy chuyển sang Sisyphus",
            ctx.resolved_model
        ));
    }
    HookVerdict::Continue(ctx)
}

fn hook_prometheus_md_only(ctx: HookInvocation) -> HookVerdict<HookInvocation> {
    let is_write = matches!(
        ctx.tool_name.as_deref(),
        Some("write" | "edit" | "hashline_edit")
    );
    if ctx.agent == AgentKind::Prometheus && is_write {
        let allowed = ctx.target_path.as_deref().is_some_and(|path| {
            let norm = path.replace('\\', "/");
            (norm.starts_with(".omo/") || norm.contains("/.omo/")) && norm.ends_with(".md")
        });
        if !allowed {
            return HookVerdict::Deny(format!(
                "prometheus-md-only: Prometheus chỉ được ghi tệp .md trong `.omo/`, từ chối `{}`",
                ctx.target_path.as_deref().unwrap_or("<none>")
            ));
        }
    }
    HookVerdict::Continue(ctx)
}

fn hook_write_existing_file_guard(ctx: HookInvocation) -> HookVerdict<HookInvocation> {
    if ctx.tool_name.as_deref() == Some("write")
        && let Some(path) = &ctx.target_path
        && ctx.existing_files.contains(path)
        && !ctx.read_files.contains(path)
    {
        return HookVerdict::Deny(format!(
            "write-existing-file-guard: phải đọc `{path}` trước khi ghi đè"
        ));
    }
    HookVerdict::Continue(ctx)
}

fn hook_plan_format_validator(mut ctx: HookInvocation) -> HookVerdict<HookInvocation> {
    if ctx.agent == AgentKind::Prometheus
        && ctx.tool_name.as_deref() == Some("write")
        && let Some(content) = &ctx.file_content
        && (!content.contains("<plan>") || !content.contains("</plan>"))
    {
        return HookVerdict::Deny(
            "plan-format-validator: kế hoạch của Prometheus bắt buộc có vỏ <plan>...</plan>"
                .to_string(),
        );
    }
    if ctx.agent == AgentKind::Prometheus && ctx.file_content.is_some() {
        ctx.annotations.push("plan-format:ok".to_string());
    }
    HookVerdict::Continue(ctx)
}

fn hook_tool_output_truncator(mut ctx: HookInvocation) -> HookVerdict<HookInvocation> {
    if let Some(output) = &ctx.tool_output
        && ctx.max_output_chars > 0
        && output.chars().count() > ctx.max_output_chars
    {
        let truncated: String = output.chars().take(ctx.max_output_chars).collect();
        ctx.tool_output = Some(format!(
            "{truncated}\n...[tool-output-truncator: giới hạn {} ký tự]",
            ctx.max_output_chars
        ));
        ctx.annotations.push("truncated".to_string());
    }
    HookVerdict::Continue(ctx)
}

fn hook_keyword_detector(mut ctx: HookInvocation) -> HookVerdict<HookInvocation> {
    let lower = ctx.prompt_text.to_ascii_lowercase();
    for kw in ["ultrawork", "ulw", "search", "analyze", "team"] {
        if lower
            .split_whitespace()
            .any(|w| w.trim_matches(|c: char| !c.is_alphanumeric()) == kw)
        {
            ctx.annotations.push(format!("intent:{kw}"));
        }
    }
    HookVerdict::Continue(ctx)
}

fn hook_stop_continuation_guard(mut ctx: HookInvocation) -> HookVerdict<HookInvocation> {
    if ctx.stop_requested {
        ctx.annotations.push("stopped:short-circuit".to_string());
        return HookVerdict::ShortCircuit(ctx);
    }
    HookVerdict::Continue(ctx)
}

fn hook_category_skill_reminder(mut ctx: HookInvocation) -> HookVerdict<HookInvocation> {
    if let Some(cat) = ctx.category
        && ctx.attached_skills.is_empty()
    {
        ctx.annotations
            .push(format!("skill-reminder:{}", cat.key()));
    }
    HookVerdict::Continue(ctx)
}

/// Bộ 8 hook tiêu biểu rải đủ 5 tầng của Oh-My-OpenCode.
pub fn default_omo_hooks() -> Vec<HookDescriptor> {
    vec![
        HookDescriptor {
            id: "no-hephaestus-non-gpt",
            tier: HookTier::Session,
            apply: hook_no_hephaestus_non_gpt,
        },
        HookDescriptor {
            id: "prometheus-md-only",
            tier: HookTier::Session,
            apply: hook_prometheus_md_only,
        },
        HookDescriptor {
            id: "write-existing-file-guard",
            tier: HookTier::ToolGuard,
            apply: hook_write_existing_file_guard,
        },
        HookDescriptor {
            id: "plan-format-validator",
            tier: HookTier::ToolGuard,
            apply: hook_plan_format_validator,
        },
        HookDescriptor {
            id: "tool-output-truncator",
            tier: HookTier::ToolGuard,
            apply: hook_tool_output_truncator,
        },
        HookDescriptor {
            id: "keyword-detector",
            tier: HookTier::Transform,
            apply: hook_keyword_detector,
        },
        HookDescriptor {
            id: "stop-continuation-guard",
            tier: HookTier::Continuation,
            apply: hook_stop_continuation_guard,
        },
        HookDescriptor {
            id: "category-skill-reminder",
            tier: HookTier::Skill,
            apply: hook_category_skill_reminder,
        },
    ]
}

// ============================================================================
// BƯỚC 5: CONCURRENCYPOOL FIFO 3 TẦNG (CỜ SETTLED) & CỔNG PROMPTGATE
// ============================================================================

/// Giới hạn đồng thời mặc định của `ConcurrencyManager` (`concurrency.ts`).
pub const DEFAULT_CONCURRENCY_LIMIT: usize = 5;

/// Khoảng giữ sau phát lệnh mặc định của `prompt-async-gate`.
pub const DEFAULT_POST_DISPATCH_HOLD_MS: u64 = 2_000;

/// Khoảng chống lặp ngữ nghĩa mặc định của `prompt-async-gate`.
pub const DEFAULT_SEMANTIC_DEDUPE_HOLD_MS: u64 = 15_000;

/// Cấu hình giới hạn đồng thời 3 tầng: `model -> provider -> default(5)`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConcurrencyConfig {
    pub default_concurrency: Option<usize>,
    pub provider_concurrency: BTreeMap<String, usize>,
    pub model_concurrency: BTreeMap<String, usize>,
}

/// Một mục chờ trong hàng đợi FIFO kèm cờ `settled` ngăn double-resolve khi hủy đồng thời.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueueEntry {
    pub waiter_id: u64,
    pub task_id: String,
    pub settled: bool,
}

/// Kết quả yêu cầu cấp khe chạy trong `ConcurrencyPool`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AcquireOutcome {
    AcquiredNow { key: String },
    Queued { key: String, waiter_id: u64 },
}

/// Bể cấp phát đồng thời thuần hàm 3 tầng với bàn giao FIFO an toàn trước hủy bỏ.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConcurrencyPool {
    config: ConcurrencyConfig,
    counts: BTreeMap<String, usize>,
    queues: BTreeMap<String, VecDeque<QueueEntry>>,
    next_waiter_id: u64,
}

impl ConcurrencyPool {
    /// Tạo bể mới từ cấu hình giới hạn đồng thời 3 tầng.
    pub fn new(config: ConcurrencyConfig) -> Self {
        Self {
            config,
            counts: BTreeMap::new(),
            queues: BTreeMap::new(),
            next_waiter_id: 1,
        }
    }

    /// Xác định `(concurrency_key, limit)` theo thứ tự `model -> provider -> default(5)`.
    /// Giá trị `0` ánh xạ sang không giới hạn (`usize::MAX`).
    pub fn limit_and_key(&self, model: &str) -> (String, usize) {
        let decode_limit = |v: usize| if v == 0 { usize::MAX } else { v };
        if let Some(&limit) = self.config.model_concurrency.get(model) {
            return (model.to_string(), decode_limit(limit));
        }
        let provider = model.split('/').next().unwrap_or("");
        if !provider.is_empty()
            && let Some(&limit) = self.config.provider_concurrency.get(provider)
        {
            return (provider.to_string(), decode_limit(limit));
        }
        let default_lim = self
            .config
            .default_concurrency
            .unwrap_or(DEFAULT_CONCURRENCY_LIMIT);
        (model.to_string(), decode_limit(default_lim))
    }

    /// Chiếm khe ngay nếu còn chỗ hoặc xếp hàng đợi FIFO với cờ `settled = false`.
    pub fn acquire(&mut self, model: &str, task_id: &str) -> AcquireOutcome {
        let (key, limit) = self.limit_and_key(model);
        let current = self.counts.get(&key).copied().unwrap_or(0);
        if current < limit {
            self.counts.insert(key.clone(), current + 1);
            return AcquireOutcome::AcquiredNow { key };
        }
        let waiter_id = self.next_waiter_id;
        self.next_waiter_id += 1;
        self.queues
            .entry(key.clone())
            .or_default()
            .push_back(QueueEntry {
                waiter_id,
                task_id: task_id.to_string(),
                settled: false,
            });
        AcquireOutcome::Queued { key, waiter_id }
    }

    /// Giải phóng khe: bàn giao thẳng cho waiter chưa `settled` đầu tiên (giữ nguyên `count`),
    /// hoặc giảm `count` nếu hàng đợi không còn waiter hợp lệ.
    pub fn release(&mut self, model: &str) -> Option<String> {
        let (key, _) = self.limit_and_key(model);
        if let Some(queue) = self.queues.get_mut(&key) {
            while let Some(mut entry) = queue.pop_front() {
                if !entry.settled {
                    entry.settled = true;
                    return Some(entry.task_id);
                }
            }
        }
        let current = self.counts.get(&key).copied().unwrap_or(0);
        if current > 0 {
            self.counts.insert(key, current - 1);
        }
        None
    }

    /// Hủy một waiter đang chờ và đánh dấu `settled = true` để `release()` bỏ qua an toàn.
    pub fn cancel_waiter(&mut self, model: &str, task_id: &str) -> bool {
        let (key, _) = self.limit_and_key(model);
        let Some(queue) = self.queues.get_mut(&key) else {
            return false;
        };
        if let Some(pos) = queue
            .iter()
            .position(|entry| entry.task_id == task_id && !entry.settled)
        {
            if let Some(entry) = queue.get_mut(pos) {
                entry.settled = true;
            }
            queue.remove(pos);
            if queue.is_empty() {
                self.queues.remove(&key);
            }
            return true;
        }
        false
    }

    /// Số tác tử đang chạy dưới một khóa giới hạn.
    pub fn active_count(&self, key: &str) -> usize {
        self.counts.get(key).copied().unwrap_or(0)
    }

    /// Độ dài hàng đợi chờ của một khóa giới hạn.
    pub fn waiting_len(&self, key: &str) -> usize {
        self.queues.get(key).map_or(0, VecDeque::len)
    }
}

/// Đặt chỗ theo phiên của cổng `prompt-async-gate`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PromptReservation {
    pub source: String,
    pub dedupe_key: String,
    pub token: u64,
    pub reserved_at_ms: u64,
    pub expires_at_ms: Option<u64>,
}

/// Dấu vết phát lệnh gần đây dùng cho khử trùng lặp ngữ nghĩa.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecentDispatch {
    pub source: String,
    pub expires_at_ms: u64,
}

/// Yêu cầu phát prompt nội bộ đi qua cổng lũy đẳng `PromptGateState`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PromptDispatchRequest {
    pub session_id: String,
    pub source: String,
    pub prompt_body: String,
    pub is_continuation: bool,
    pub post_dispatch_hold_ms: u64,
    pub semantic_dedupe_hold_ms: u64,
}

/// Kết cục của một lần xin qua cổng `prompt-async-gate`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DispatchOutcome {
    Dispatched { dedupe_key: String },
    SkippedReserved { reserved_by: String },
    SkippedSessionBusy,
    SkippedSemanticDedupe { coalesced_by: String },
}

/// Tác dụng phụ thuần túy do `PromptGateState` phát ra để vỏ thực thi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GateEffect {
    DispatchPrompt {
        session_id: String,
        source: String,
        dedupe_key: String,
    },
    RollbackOptimisticLoop {
        session_id: String,
        source: String,
    },
    ReleaseExpiredReservation {
        session_id: String,
        source: String,
    },
}

/// Máy trạng thái thuần hàm của `prompt-async-gate` bảo đảm nhiều sự kiện đồng thời gộp thành `<= 1` lệnh.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PromptGateState {
    reservations: BTreeMap<String, PromptReservation>,
    recent_dispatches: BTreeMap<(String, String), RecentDispatch>,
    active_sessions: BTreeSet<String>,
    pending_tool_turns: BTreeSet<String>,
    optimistic_loop_iterations: BTreeMap<String, u32>,
    next_token: u64,
}

impl PromptGateState {
    /// Tạo cổng mới.
    pub fn new() -> Self {
        Self {
            next_token: 1,
            ..Self::default()
        }
    }

    /// Đánh dấu phiên đang bận xử lý.
    pub fn mark_session_busy(&mut self, session_id: &str) {
        self.active_sessions.insert(session_id.to_string());
    }

    /// Đánh dấu phiên đã rỗi.
    pub fn mark_session_idle(&mut self, session_id: &str) {
        self.active_sessions.remove(session_id);
    }

    /// Đánh dấu phiên còn lượt gọi công cụ chưa kết thúc.
    pub fn mark_tool_pending(&mut self, session_id: &str) {
        self.pending_tool_turns.insert(session_id.to_string());
    }

    /// Xóa cờ công cụ đang chờ khi lượt công cụ hoàn tất.
    pub fn clear_tool_pending(&mut self, session_id: &str) {
        self.pending_tool_turns.remove(session_id);
    }

    /// Ghi nhận trạng thái lạc quan của vòng lặp để tự động hoàn tác nếu phát lệnh bị bỏ qua.
    pub fn begin_optimistic_loop(&mut self, session_id: &str, iteration: u32) {
        self.optimistic_loop_iterations
            .insert(session_id.to_string(), iteration);
    }

    /// Đọc số vòng lặp hiện giữ cho phiên.
    pub fn optimistic_iteration(&self, session_id: &str) -> Option<u32> {
        self.optimistic_loop_iterations.get(session_id).copied()
    }

    /// Đọc đặt chỗ còn hiệu lực cho phiên tại mốc `now_ms`.
    pub fn active_reservation(&self, session_id: &str) -> Option<&PromptReservation> {
        self.reservations.get(session_id)
    }

    fn compute_dedupe_key(req: &PromptDispatchRequest) -> String {
        if req.is_continuation {
            return "semantic:continuation".to_string();
        }
        let normalized: String = req
            .prompt_body
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        format!("semantic:{:08x}", xxh32(normalized.as_bytes(), 0))
    }

    fn prune_expired(&mut self, now_ms: u64) -> Vec<GateEffect> {
        let mut effects = Vec::new();
        let expired_sessions: Vec<(String, String)> = self
            .reservations
            .iter()
            .filter_map(|(sid, res)| {
                res.expires_at_ms
                    .filter(|&exp| exp <= now_ms)
                    .map(|_| (sid.clone(), res.source.clone()))
            })
            .collect();
        for (sid, src) in expired_sessions {
            self.reservations.remove(&sid);
            effects.push(GateEffect::ReleaseExpiredReservation {
                session_id: sid,
                source: src,
            });
        }
        self.recent_dispatches
            .retain(|_, recent| recent.expires_at_ms > now_ms);
        effects
    }

    /// Thử phát một prompt nội bộ qua 4 chốt bảo vệ: đặt chỗ, phiên bận, công cụ chờ và dedupe ngữ nghĩa.
    pub fn try_dispatch(
        &mut self,
        req: PromptDispatchRequest,
        now_ms: u64,
    ) -> (DispatchOutcome, Vec<GateEffect>) {
        let mut effects = self.prune_expired(now_ms);
        let dedupe_key = Self::compute_dedupe_key(&req);

        if let Some(existing) = self.reservations.get(&req.session_id) {
            effects.push(GateEffect::RollbackOptimisticLoop {
                session_id: req.session_id.clone(),
                source: req.source,
            });
            self.optimistic_loop_iterations.remove(&req.session_id);
            return (
                DispatchOutcome::SkippedReserved {
                    reserved_by: existing.source.clone(),
                },
                effects,
            );
        }

        let token = self.next_token;
        self.next_token += 1;
        self.reservations.insert(
            req.session_id.clone(),
            PromptReservation {
                source: req.source.clone(),
                dedupe_key: dedupe_key.clone(),
                token,
                reserved_at_ms: now_ms,
                expires_at_ms: None,
            },
        );

        if self.active_sessions.contains(&req.session_id)
            || self.pending_tool_turns.contains(&req.session_id)
        {
            self.reservations.remove(&req.session_id);
            self.optimistic_loop_iterations.remove(&req.session_id);
            effects.push(GateEffect::RollbackOptimisticLoop {
                session_id: req.session_id,
                source: req.source,
            });
            return (DispatchOutcome::SkippedSessionBusy, effects);
        }

        if let Some(recent) = self
            .recent_dispatches
            .get(&(req.session_id.clone(), dedupe_key.clone()))
        {
            self.reservations.remove(&req.session_id);
            self.optimistic_loop_iterations.remove(&req.session_id);
            effects.push(GateEffect::RollbackOptimisticLoop {
                session_id: req.session_id,
                source: req.source,
            });
            return (
                DispatchOutcome::SkippedSemanticDedupe {
                    coalesced_by: recent.source.clone(),
                },
                effects,
            );
        }

        if req.semantic_dedupe_hold_ms > 0 {
            self.recent_dispatches.insert(
                (req.session_id.clone(), dedupe_key.clone()),
                RecentDispatch {
                    source: req.source.clone(),
                    expires_at_ms: now_ms.saturating_add(req.semantic_dedupe_hold_ms),
                },
            );
        }

        if req.post_dispatch_hold_ms > 0 {
            if let Some(res) = self.reservations.get_mut(&req.session_id)
                && res.token == token
            {
                res.expires_at_ms = Some(now_ms.saturating_add(req.post_dispatch_hold_ms));
            }
        } else {
            self.reservations.remove(&req.session_id);
        }

        effects.push(GateEffect::DispatchPrompt {
            session_id: req.session_id,
            source: req.source,
            dedupe_key: dedupe_key.clone(),
        });

        (DispatchOutcome::Dispatched { dedupe_key }, effects)
    }

    /// Chạy một đợt sự kiện cạnh tranh đồng thời tại cùng `now_ms`, thu kết cục & hiệu ứng.
    pub fn dispatch_concurrent_wave(
        &mut self,
        reqs: Vec<PromptDispatchRequest>,
        now_ms: u64,
    ) -> (Vec<DispatchOutcome>, Vec<GateEffect>) {
        let mut outcomes = Vec::with_capacity(reqs.len());
        let mut all_effects = Vec::new();
        for req in reqs {
            let (out, effs) = self.try_dispatch(req, now_ms);
            outcomes.push(out);
            all_effects.extend(effs);
        }
        (outcomes, all_effects)
    }
}

// ============================================================================
// BƯỚC 6: BACKGROUNDMANAGER REDUCER & CẦU DAO 20 LẦN GỌI TOOLCALLWINDOW
// ============================================================================

/// Ngưỡng cầu dao mặc định ngắt vòng lặp gọi công cụ y hệt nhau (`constants.ts`).
pub const DEFAULT_CIRCUIT_BREAKER_CONSECUTIVE_THRESHOLD: usize = 20;

/// Tổng số lần gọi công cụ tối đa trong một tác vụ nền.
pub const DEFAULT_MAX_TOOL_CALLS: usize = 4_000;

/// Ngưỡng thời gian bất động đánh dấu tác vụ treo (45 phút = 2.700.000 ms).
pub const DEFAULT_STALE_TIMEOUT_MS: u64 = 2_700_000;

/// Trạng thái vòng đời của một tác vụ nền (`BackgroundTaskStatus`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BgTaskStatus {
    Pending,
    Running,
    Completed,
    Error,
    Cancelled,
    Interrupt,
}

/// Lịch sử từng lần thử chạy / fallback của tác vụ nền.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BgTaskAttempt {
    pub attempt_no: usize,
    pub model: ModelId,
    pub outcome: String,
    pub started_at_ms: u64,
    pub ended_at_ms: Option<u64>,
}

/// Lý do ngắt mạch cầu dao vòng lặp công cụ.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoopTripReason {
    ConsecutiveIdenticalCalls { tool: String, count: usize },
    MaxTotalCalls { count: usize },
}

/// Cửa sổ trượt đếm số lần gọi công cụ lặp lại giống hệt nhau (`loop-detector.ts`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolCallWindow {
    pub last_signature: String,
    pub consecutive_count: usize,
    pub threshold: usize,
    pub total_calls: usize,
    pub max_total_calls: usize,
}

impl ToolCallWindow {
    /// Khởi tạo cửa sổ cầu dao với ngưỡng mặc định `20` lần liên tiếp và tối đa `4000` lần.
    pub fn new(threshold: usize, max_total_calls: usize) -> Self {
        Self {
            last_signature: String::new(),
            consecutive_count: 0,
            threshold,
            total_calls: 0,
            max_total_calls,
        }
    }

    /// Tạo chữ ký chuẩn hóa bất biến theo thứ tự khóa `BTreeMap`.
    pub fn canonical_signature(tool: &str, args: &BTreeMap<String, String>) -> String {
        if args.is_empty() {
            return tool.to_string();
        }
        let pairs: Vec<String> = args.iter().map(|(k, v)| format!("{k}={v}")).collect();
        format!("{tool}::{{{}}}", pairs.join(","))
    }

    /// Ghi nhận một lời gọi công cụ mới; trả về `Some(LoopTripReason)` ngay khi chạm ngưỡng ngắt.
    pub fn record_call(
        &mut self,
        tool: &str,
        args: &BTreeMap<String, String>,
    ) -> Option<LoopTripReason> {
        self.total_calls += 1;
        let sig = Self::canonical_signature(tool, args);
        if self.last_signature == sig {
            self.consecutive_count += 1;
        } else {
            self.last_signature = sig;
            self.consecutive_count = 1;
        }

        if self.consecutive_count >= self.threshold {
            return Some(LoopTripReason::ConsecutiveIdenticalCalls {
                tool: tool.to_string(),
                count: self.consecutive_count,
            });
        }
        if self.total_calls > self.max_total_calls {
            return Some(LoopTripReason::MaxTotalCalls {
                count: self.total_calls,
            });
        }
        None
    }
}

/// Thông tin đầy đủ của một tác vụ nền trong `BackgroundManager`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BgTask {
    pub task_id: String,
    pub parent_session_id: String,
    pub model: ModelId,
    pub fallback_chain: Vec<ModelId>,
    pub spawn_depth: usize,
    pub status: BgTaskStatus,
    pub started_at_ms: u64,
    pub last_activity_ms: u64,
    pub attempts: Vec<BgTaskAttempt>,
    pub tool_window: ToolCallWindow,
    pub result_summary: Option<String>,
}

/// Trạng thái thuần của `BackgroundManager`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BgState {
    pub tasks: BTreeMap<String, BgTask>,
    pub concurrency: ConcurrencyPool,
    pub gate: PromptGateState,
    pub pending_parent_wakes: BTreeMap<String, BTreeSet<String>>,
    pub max_spawn_depth: usize,
    pub stale_timeout_ms: u64,
}

impl BgState {
    /// Tạo trạng thái `BackgroundManager` mặc định.
    pub fn new(concurrency_cfg: ConcurrencyConfig) -> Self {
        Self {
            tasks: BTreeMap::new(),
            concurrency: ConcurrencyPool::new(concurrency_cfg),
            gate: PromptGateState::new(),
            pending_parent_wakes: BTreeMap::new(),
            max_spawn_depth: 3,
            stale_timeout_ms: DEFAULT_STALE_TIMEOUT_MS,
        }
    }
}

/// Sự kiện đầu vào cho bộ giảm thuần `step_background`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BgEvent {
    SpawnTask {
        task_id: String,
        parent_session_id: String,
        model: ModelId,
        fallback_chain: Vec<ModelId>,
        spawn_depth: usize,
        now_ms: u64,
    },
    ObserveToolCall {
        task_id: String,
        tool: String,
        args: BTreeMap<String, String>,
        now_ms: u64,
    },
    TaskSucceeded {
        task_id: String,
        summary: String,
        now_ms: u64,
    },
    TaskFailed {
        task_id: String,
        status_code: Option<u16>,
        error_name: String,
        message: String,
        now_ms: u64,
    },
    PollStale {
        now_ms: u64,
    },
    CancelTask {
        task_id: String,
        now_ms: u64,
    },
}

/// Tác dụng phụ thuần của `BackgroundManager`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BgEffect {
    ExecuteTask {
        task_id: String,
        model: ModelId,
    },
    QueuedForSlot {
        task_id: String,
        key: String,
    },
    RejectedMaxDepth {
        task_id: String,
        depth: usize,
    },
    AbortDoomLoop {
        task_id: String,
        reason: LoopTripReason,
    },
    RetryWithFallback {
        task_id: String,
        next_model: ModelId,
    },
    DispatchParentWake {
        parent_session_id: String,
        completed_task_ids: Vec<String>,
    },
    GateEmitted(GateEffect),
    StaleTimedOut {
        task_id: String,
    },
}

fn release_and_maybe_wake(state: &mut BgState, model_str: &str, effects: &mut Vec<BgEffect>) {
    if let Some(next_task_id) = state.concurrency.release(model_str)
        && let Some(next_task) = state.tasks.get_mut(&next_task_id)
        && next_task.status == BgTaskStatus::Pending
    {
        next_task.status = BgTaskStatus::Running;
        if let Some(last) = next_task.attempts.last_mut() {
            last.outcome = "running".to_string();
        }
        effects.push(BgEffect::ExecuteTask {
            task_id: next_task_id,
            model: next_task.model.clone(),
        });
    }
}

fn queue_parent_wake(
    state: &mut BgState,
    parent_session_id: &str,
    task_id: &str,
    now_ms: u64,
    effects: &mut Vec<BgEffect>,
) {
    let set = state
        .pending_parent_wakes
        .entry(parent_session_id.to_string())
        .or_default();
    set.insert(task_id.to_string());
    let ids: Vec<String> = set.iter().cloned().collect();
    let req = PromptDispatchRequest {
        session_id: parent_session_id.to_string(),
        source: format!("bg-wake:{task_id}"),
        prompt_body: format!("background-completed:{}", ids.join(",")),
        is_continuation: false,
        post_dispatch_hold_ms: DEFAULT_POST_DISPATCH_HOLD_MS,
        semantic_dedupe_hold_ms: DEFAULT_SEMANTIC_DEDUPE_HOLD_MS,
    };
    let (outcome, gate_effects) = state.gate.try_dispatch(req, now_ms);
    for g in gate_effects {
        effects.push(BgEffect::GateEmitted(g));
    }
    if matches!(outcome, DispatchOutcome::Dispatched { .. }) {
        effects.push(BgEffect::DispatchParentWake {
            parent_session_id: parent_session_id.to_string(),
            completed_task_ids: ids,
        });
    }
}

/// Bộ giảm thuần `(BgState, BgEvent) -> (BgState, Vec<BgEffect>)` quản trị tác vụ nền.
pub fn step_background(mut state: BgState, event: BgEvent) -> (BgState, Vec<BgEffect>) {
    let mut effects = Vec::new();
    match event {
        BgEvent::SpawnTask {
            task_id,
            parent_session_id,
            model,
            fallback_chain,
            spawn_depth,
            now_ms,
        } => {
            if spawn_depth > state.max_spawn_depth {
                effects.push(BgEffect::RejectedMaxDepth {
                    task_id,
                    depth: spawn_depth,
                });
                return (state, effects);
            }
            let outcome = state.concurrency.acquire(&model.0, &task_id);
            let status = match &outcome {
                AcquireOutcome::AcquiredNow { .. } => BgTaskStatus::Running,
                AcquireOutcome::Queued { .. } => BgTaskStatus::Pending,
            };
            let task = BgTask {
                task_id: task_id.clone(),
                parent_session_id,
                model: model.clone(),
                fallback_chain,
                spawn_depth,
                status,
                started_at_ms: now_ms,
                last_activity_ms: now_ms,
                attempts: vec![BgTaskAttempt {
                    attempt_no: 1,
                    model: model.clone(),
                    outcome: if status == BgTaskStatus::Running {
                        "running".to_string()
                    } else {
                        "queued".to_string()
                    },
                    started_at_ms: now_ms,
                    ended_at_ms: None,
                }],
                tool_window: ToolCallWindow::new(
                    DEFAULT_CIRCUIT_BREAKER_CONSECUTIVE_THRESHOLD,
                    DEFAULT_MAX_TOOL_CALLS,
                ),
                result_summary: None,
            };
            state.tasks.insert(task_id.clone(), task);
            match outcome {
                AcquireOutcome::AcquiredNow { .. } => {
                    effects.push(BgEffect::ExecuteTask { task_id, model });
                }
                AcquireOutcome::Queued { key, .. } => {
                    effects.push(BgEffect::QueuedForSlot { task_id, key });
                }
            }
        }
        BgEvent::ObserveToolCall {
            task_id,
            tool,
            args,
            now_ms,
        } => {
            let mut tripped = None;
            let mut model_to_release = None;
            let mut parent_to_wake = None;
            if let Some(task) = state.tasks.get_mut(&task_id)
                && task.status == BgTaskStatus::Running
            {
                task.last_activity_ms = now_ms;
                if let Some(reason) = task.tool_window.record_call(&tool, &args) {
                    task.status = BgTaskStatus::Interrupt;
                    if let Some(last) = task.attempts.last_mut() {
                        last.outcome = "aborted:doom-loop".to_string();
                        last.ended_at_ms = Some(now_ms);
                    }
                    model_to_release = Some(task.model.0.clone());
                    parent_to_wake = Some(task.parent_session_id.clone());
                    tripped = Some(reason);
                }
            }
            if let Some(reason) = tripped {
                effects.push(BgEffect::AbortDoomLoop {
                    task_id: task_id.clone(),
                    reason,
                });
                if let Some(m) = model_to_release {
                    release_and_maybe_wake(&mut state, &m, &mut effects);
                }
                if let Some(parent) = parent_to_wake {
                    queue_parent_wake(&mut state, &parent, &task_id, now_ms, &mut effects);
                }
            }
        }
        BgEvent::TaskSucceeded {
            task_id,
            summary,
            now_ms,
        } => {
            let mut model_to_release = None;
            let mut parent_to_wake = None;
            if let Some(task) = state.tasks.get_mut(&task_id)
                && task.status == BgTaskStatus::Running
            {
                task.status = BgTaskStatus::Completed;
                task.last_activity_ms = now_ms;
                task.result_summary = Some(summary);
                if let Some(last) = task.attempts.last_mut() {
                    last.outcome = "completed".to_string();
                    last.ended_at_ms = Some(now_ms);
                }
                model_to_release = Some(task.model.0.clone());
                parent_to_wake = Some(task.parent_session_id.clone());
            }
            if let Some(m) = model_to_release {
                release_and_maybe_wake(&mut state, &m, &mut effects);
            }
            if let Some(parent) = parent_to_wake {
                queue_parent_wake(&mut state, &parent, &task_id, now_ms, &mut effects);
            }
        }
        BgEvent::TaskFailed {
            task_id,
            status_code,
            error_name,
            message,
            now_ms,
        } => {
            let err_kind = classify_runtime_error(status_code, &error_name, &message);
            let mut release_old_model = None;
            let mut next_fallback = None;
            let mut terminal_parent = None;

            if let Some(task) = state.tasks.get_mut(&task_id)
                && task.status == BgTaskStatus::Running
            {
                if let Some(last) = task.attempts.last_mut() {
                    last.outcome = format!("failed:{err_kind:?}");
                    last.ended_at_ms = Some(now_ms);
                }
                let tried: BTreeSet<ModelId> =
                    task.attempts.iter().map(|a| a.model.clone()).collect();
                if let Some(next_model) = reactive_fallback_next(
                    &task.fallback_chain,
                    &tried,
                    &err_kind,
                    &[429, 500, 502, 503, 504],
                ) {
                    release_old_model = Some(task.model.0.clone());
                    let next_no = task.attempts.len() + 1;
                    task.model = next_model.clone();
                    task.last_activity_ms = now_ms;
                    task.attempts.push(BgTaskAttempt {
                        attempt_no: next_no,
                        model: next_model.clone(),
                        outcome: "retrying".to_string(),
                        started_at_ms: now_ms,
                        ended_at_ms: None,
                    });
                    next_fallback = Some(next_model);
                } else {
                    task.status = BgTaskStatus::Error;
                    release_old_model = Some(task.model.0.clone());
                    terminal_parent = Some(task.parent_session_id.clone());
                }
            }

            if let Some(old_m) = release_old_model {
                release_and_maybe_wake(&mut state, &old_m, &mut effects);
            }
            if let Some(next_m) = next_fallback {
                let _ = state.concurrency.acquire(&next_m.0, &task_id);
                effects.push(BgEffect::RetryWithFallback {
                    task_id,
                    next_model: next_m,
                });
            } else if let Some(parent) = terminal_parent {
                queue_parent_wake(&mut state, &parent, &task_id, now_ms, &mut effects);
            }
        }
        BgEvent::PollStale { now_ms } => {
            let stale_ids: Vec<(String, String)> = state
                .tasks
                .iter()
                .filter_map(|(id, t)| {
                    (t.status == BgTaskStatus::Running
                        && now_ms.saturating_sub(t.last_activity_ms) >= state.stale_timeout_ms)
                        .then_some((id.clone(), t.model.0.clone()))
                })
                .collect();
            for (id, model) in stale_ids {
                if let Some(task) = state.tasks.get_mut(&id) {
                    task.status = BgTaskStatus::Error;
                    if let Some(last) = task.attempts.last_mut() {
                        last.outcome = "stale-timeout".to_string();
                        last.ended_at_ms = Some(now_ms);
                    }
                }
                release_and_maybe_wake(&mut state, &model, &mut effects);
                effects.push(BgEffect::StaleTimedOut { task_id: id });
            }
        }
        BgEvent::CancelTask { task_id, now_ms } => {
            let mut model_to_release = None;
            let mut was_pending = false;
            let mut model_pending = String::new();
            if let Some(task) = state.tasks.get_mut(&task_id) {
                match task.status {
                    BgTaskStatus::Pending => {
                        task.status = BgTaskStatus::Cancelled;
                        was_pending = true;
                        model_pending = task.model.0.clone();
                    }
                    BgTaskStatus::Running => {
                        task.status = BgTaskStatus::Cancelled;
                        if let Some(last) = task.attempts.last_mut() {
                            last.outcome = "cancelled".to_string();
                            last.ended_at_ms = Some(now_ms);
                        }
                        model_to_release = Some(task.model.0.clone());
                    }
                    _ => {}
                }
            }
            if was_pending {
                state.concurrency.cancel_waiter(&model_pending, &task_id);
            }
            if let Some(m) = model_to_release {
                release_and_maybe_wake(&mut state, &m, &mut effects);
            }
        }
    }
    (state, effects)
}

// ============================================================================
// BƯỚC 7: TYPESTATE PLANWORK, BOULDER / RALPH→GOAL, WAL DAG, AST-GREP & LSP
// ============================================================================

/// Nhãn trạng thái Typestate: bản nháp kế hoạch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft;
/// Nhãn trạng thái Typestate: đã qua kiểm duyệt Momus.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Approved;
/// Nhãn trạng thái Typestate: đang thực thi qua Boulder/Atlas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Executing;
/// Nhãn trạng thái Typestate: đã hoàn tất toàn bộ sóng nhiệm vụ.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Completed;

/// Đầu mục nhiệm vụ trong kế hoạch của Prometheus.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanTaskItem {
    pub id: String,
    pub wave: usize,
    pub category: CategoryKind,
    pub title: String,
    pub completed: bool,
}

/// Bằng chứng thẩm định từ tác tử `Momus` trước khi được phép khởi chạy thực thi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MomusReview {
    pub has_dependency_graph: bool,
    pub has_parallel_waves: bool,
    pub has_qa_criteria: bool,
    pub reviewer_notes: String,
}

/// Lỗi chuyển pha của `PlanWork<S>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanError {
    MomusRejected(String),
    TaskNotFound(String),
    IncompleteTasks(usize),
    MissingFinalWaveApproval,
}

/// Máy trạng thái Typestate `PlanWork<S>` bảo đảm tại thời điểm biên dịch rằng
/// kế hoạch chưa qua `Momus` duyệt không thể chuyển sang pha `Executing`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanWork<S> {
    pub plan_name: String,
    pub tasks: Vec<PlanTaskItem>,
    pub work_id: Option<String>,
    pub momus_notes: Option<String>,
    pub started_at_ms: Option<u64>,
    pub completed_at_ms: Option<u64>,
    _phase: PhantomData<S>,
}

impl PlanWork<Draft> {
    /// Khởi tạo một kế hoạch ở trạng thái bản nháp (`Draft`).
    pub fn new(plan_name: &str, tasks: Vec<PlanTaskItem>) -> Self {
        Self {
            plan_name: plan_name.to_string(),
            tasks,
            work_id: None,
            momus_notes: None,
            started_at_ms: None,
            completed_at_ms: None,
            _phase: PhantomData,
        }
    }

    /// Xin phê duyệt từ Momus: chỉ thành công khi đủ đồ thị phụ thuộc, sóng song song và tiêu chí QA.
    pub fn approve_with_momus(self, review: MomusReview) -> Result<PlanWork<Approved>, PlanError> {
        if self.tasks.is_empty() {
            return Err(PlanError::MomusRejected("kế hoạch rỗng".to_string()));
        }
        if !review.has_dependency_graph || !review.has_parallel_waves || !review.has_qa_criteria {
            return Err(PlanError::MomusRejected(format!(
                "thiếu bằng chứng bắt buộc: {}",
                review.reviewer_notes
            )));
        }
        Ok(PlanWork {
            plan_name: self.plan_name,
            tasks: self.tasks,
            work_id: None,
            momus_notes: Some(review.reviewer_notes),
            started_at_ms: None,
            completed_at_ms: None,
            _phase: PhantomData,
        })
    }
}

impl PlanWork<Approved> {
    /// Khởi động pha thực thi Boulder từ bản kế hoạch đã được duyệt.
    pub fn start_boulder(self, work_id: &str, now_ms: u64) -> PlanWork<Executing> {
        PlanWork {
            plan_name: self.plan_name,
            tasks: self.tasks,
            work_id: Some(work_id.to_string()),
            momus_notes: self.momus_notes,
            started_at_ms: Some(now_ms),
            completed_at_ms: None,
            _phase: PhantomData,
        }
    }
}

impl PlanWork<Executing> {
    /// Đánh dấu một đầu mục trong kế hoạch đã hoàn tất.
    pub fn complete_task(&mut self, task_id: &str) -> Result<(), PlanError> {
        let Some(item) = self.tasks.iter_mut().find(|t| t.id == task_id) else {
            return Err(PlanError::TaskNotFound(task_id.to_string()));
        };
        item.completed = true;
        Ok(())
    }

    /// Chốt hoàn tất kế hoạch sau cổng `final-wave-approval-gate`.
    pub fn finalize(
        self,
        final_wave_approved: bool,
        now_ms: u64,
    ) -> Result<PlanWork<Completed>, PlanError> {
        let remaining = self.tasks.iter().filter(|t| !t.completed).count();
        if remaining > 0 {
            return Err(PlanError::IncompleteTasks(remaining));
        }
        if !final_wave_approved {
            return Err(PlanError::MissingFinalWaveApproval);
        }
        Ok(PlanWork {
            plan_name: self.plan_name,
            tasks: self.tasks,
            work_id: self.work_id,
            momus_notes: self.momus_notes,
            started_at_ms: self.started_at_ms,
            completed_at_ms: Some(now_ms),
            _phase: PhantomData,
        })
    }
}

/// Trạng thái công việc Boulder bền vững (`packages/boulder-state/src/types.ts`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoulderWorkStatus {
    Active,
    Completed,
    Paused,
    Abandoned,
}

/// Hồ sơ một công việc đang theo dõi trong `.omo/boulder.json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoulderWorkState {
    pub work_id: String,
    pub plan_name: String,
    pub status: BoulderWorkStatus,
    pub started_at_ms: u64,
    pub updated_at_ms: u64,
    pub stale_since_ms: Option<u64>,
    pub checklist_total: usize,
    pub checklist_completed: usize,
}

/// Tập trạng thái Boulder hỗ trợ đối soát và hạ cấp công việc treo (`reconcile_stale_works`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BoulderState {
    pub active_work_id: Option<String>,
    pub works: BTreeMap<String, BoulderWorkState>,
}

impl BoulderState {
    /// Hạ cấp mọi công việc `Active` quá hạn bất động sang `Paused` kèm dấu `stale_since_ms`.
    pub fn reconcile_stale_works(&mut self, now_ms: u64, threshold_ms: u64) -> Vec<String> {
        let mut demoted = Vec::new();
        for (id, work) in &mut self.works {
            if work.status == BoulderWorkStatus::Active
                && now_ms.saturating_sub(work.updated_at_ms) >= threshold_ms
            {
                work.status = BoulderWorkStatus::Paused;
                work.stale_since_ms = Some(now_ms);
                demoted.push(id.clone());
            }
        }
        demoted
    }
}

/// Trạng thái mục tiêu v5 (`hooks/goal/types.ts`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GoalStatus {
    Active,
    Paused,
    Complete,
}

/// Cổng kiểm chứng Oracle trước khi cho phép vòng lặp tự chủ kết thúc.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OracleVerdict {
    Pending,
    Verified,
    Rejected(String),
}

/// Trạng thái hợp nhất của vòng lặp `Ralph` -> `Goal`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoalLoopState {
    pub session_id: String,
    pub objective: String,
    pub active: bool,
    pub status: GoalStatus,
    pub iteration: u32,
    pub max_iterations: u32,
    pub completion_promise: String,
    pub stagnation_count: u32,
    pub max_stagnation: u32,
    pub oracle_verdict: OracleVerdict,
    pub stop_continuation: bool,
    pub strategy: LoopStrategy,
    pub tokens_used: u64,
    pub time_used_seconds: u64,
}

/// Sự kiện đầu vào cho máy trạng thái `RalphGoalMachine`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoopEvent {
    SessionIdle {
        assistant_text: String,
        oracle_tool_output: Option<String>,
        made_progress: bool,
        tokens_delta: u64,
        elapsed_seconds: u64,
    },
    UserAbort,
    OracleVerified,
    OracleRejected {
        reason: String,
    },
}

/// Hiệu ứng đầu ra của `RalphGoalMachine`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoopEffect {
    InjectContinuation {
        session_id: String,
        iteration: u32,
        strategy: LoopStrategy,
    },
    RequestOracleVerification {
        session_id: String,
    },
    MarkComplete {
        session_id: String,
        iteration: u32,
    },
    HaltStagnation {
        session_id: String,
        stagnation_count: u32,
    },
    HaltMaxIterations {
        session_id: String,
    },
    HaltStopGuard {
        session_id: String,
    },
}

fn contains_completion_promise(text: &str, promise: &str) -> bool {
    let needle = format!("<promise>{promise}</promise>");
    text.contains(&needle)
}

/// Bộ giảm thuần `(GoalLoopState, LoopEvent) -> (GoalLoopState, Vec<LoopEffect>)`.
pub fn step_ralph_goal(
    mut state: GoalLoopState,
    event: LoopEvent,
) -> (GoalLoopState, Vec<LoopEffect>) {
    let mut effects = Vec::new();
    match event {
        LoopEvent::UserAbort => {
            state.stop_continuation = true;
            state.active = false;
            state.status = GoalStatus::Paused;
            effects.push(LoopEffect::HaltStopGuard {
                session_id: state.session_id.clone(),
            });
        }
        LoopEvent::OracleVerified => {
            state.oracle_verdict = OracleVerdict::Verified;
            if state.active {
                state.active = false;
                state.status = GoalStatus::Complete;
                effects.push(LoopEffect::MarkComplete {
                    session_id: state.session_id.clone(),
                    iteration: state.iteration,
                });
            }
        }
        LoopEvent::OracleRejected { reason } => {
            state.oracle_verdict = OracleVerdict::Rejected(reason);
            if state.active && !state.stop_continuation {
                state.iteration += 1;
                effects.push(LoopEffect::InjectContinuation {
                    session_id: state.session_id.clone(),
                    iteration: state.iteration,
                    strategy: state.strategy,
                });
            }
        }
        LoopEvent::SessionIdle {
            assistant_text,
            oracle_tool_output,
            made_progress,
            tokens_delta,
            elapsed_seconds,
        } => {
            if state.stop_continuation || !state.active {
                effects.push(LoopEffect::HaltStopGuard {
                    session_id: state.session_id.clone(),
                });
                return (state, effects);
            }
            state.tokens_used = state.tokens_used.saturating_add(tokens_delta);
            state.time_used_seconds = state.time_used_seconds.saturating_add(elapsed_seconds);

            let promise_hit =
                contains_completion_promise(&assistant_text, &state.completion_promise);
            if promise_hit {
                let oracle_ok = state.oracle_verdict == OracleVerdict::Verified
                    || oracle_tool_output
                        .as_deref()
                        .is_some_and(|out| out.contains("ORACLE_VERIFIED"));
                if oracle_ok {
                    state.oracle_verdict = OracleVerdict::Verified;
                    state.active = false;
                    state.status = GoalStatus::Complete;
                    effects.push(LoopEffect::MarkComplete {
                        session_id: state.session_id.clone(),
                        iteration: state.iteration,
                    });
                } else {
                    effects.push(LoopEffect::RequestOracleVerification {
                        session_id: state.session_id.clone(),
                    });
                }
                return (state, effects);
            }

            if made_progress {
                state.stagnation_count = 0;
            } else {
                state.stagnation_count += 1;
                if state.stagnation_count >= state.max_stagnation {
                    state.active = false;
                    state.status = GoalStatus::Paused;
                    effects.push(LoopEffect::HaltStagnation {
                        session_id: state.session_id.clone(),
                        stagnation_count: state.stagnation_count,
                    });
                    return (state, effects);
                }
            }

            if state.iteration >= state.max_iterations {
                state.active = false;
                state.status = GoalStatus::Paused;
                effects.push(LoopEffect::HaltMaxIterations {
                    session_id: state.session_id.clone(),
                });
                return (state, effects);
            }

            state.iteration += 1;
            effects.push(LoopEffect::InjectContinuation {
                session_id: state.session_id.clone(),
                iteration: state.iteration,
                strategy: state.strategy,
            });
        }
    }
    (state, effects)
}

/// Trạng thái một nút trong đồ thị biên phụ thuộc `senpi-task`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DagNodeState {
    Pending,
    Running,
    Completed,
    Failed,
    Skipped,
}

impl DagNodeState {
    /// Kiểm tra xem nút đã ở trạng thái kết thúc hay chưa.
    pub const fn is_terminal(self) -> bool {
        matches!(self, Self::Completed | Self::Failed | Self::Skipped)
    }
}

/// Một nút thực thi trong đồ thị DAG phụ thuộc.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DagNode {
    pub id: String,
    pub category: CategoryKind,
    pub skill: String,
    pub wave: usize,
    pub depends_on: BTreeSet<String>,
    pub state: DagNodeState,
    pub output: Option<String>,
}

/// Trạng thái tổng thể của lượt chạy DAG.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DagRunStatus {
    Pending,
    Running,
    Completed,
    Failed,
}

/// Sự kiện ghi trước (WAL) cho bộ phục hồi `senpi-task/src/dag/journal.ts`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WalEventKind {
    RunStarted,
    NodeAdmitted { node_id: String },
    NodeCompleted { node_id: String, output: String },
    NodeFailed { node_id: String, error: String },
    NodeSkipped { node_id: String },
    RunCompleted,
    RunFailed { primary_node: String },
}

/// Bản ghi nhật ký WAL có số thứ tự đơn điệu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalEntry {
    pub seq: u64,
    pub at_ms: u64,
    pub kind: WalEventKind,
}

/// Ảnh chụp điểm kiểm tra DAG phục hồi từ WAL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DagCheckpoint {
    pub checkpoint_seq: u64,
    pub status: DagRunStatus,
    pub nodes: BTreeMap<String, DagNode>,
}

impl DagCheckpoint {
    /// Khởi tạo ảnh chụp ban đầu từ tập nút khai báo.
    pub fn initial(nodes: Vec<DagNode>) -> Self {
        let map = nodes.into_iter().map(|n| (n.id.clone(), n)).collect();
        Self {
            checkpoint_seq: 0,
            status: DagRunStatus::Pending,
            nodes: map,
        }
    }
}

/// Áp dụng một bản ghi WAL lên `DagCheckpoint`, bảo đảm lũy đẳng trước trùng lặp
/// (ví dụ bản ghi `completed -> completed` lặp lại sau khi mất điện sẽ bị bỏ qua an toàn).
pub fn apply_wal_event(mut cp: DagCheckpoint, entry: &WalEntry) -> DagCheckpoint {
    if entry.seq <= cp.checkpoint_seq {
        return cp;
    }
    match &entry.kind {
        WalEventKind::RunStarted => {
            if cp.status == DagRunStatus::Pending {
                cp.status = DagRunStatus::Running;
            }
        }
        WalEventKind::NodeAdmitted { node_id } => {
            if let Some(node) = cp.nodes.get_mut(node_id)
                && node.state == DagNodeState::Pending
            {
                node.state = DagNodeState::Running;
            }
        }
        WalEventKind::NodeCompleted { node_id, output } => {
            if let Some(node) = cp.nodes.get_mut(node_id)
                && node.state != DagNodeState::Completed
            {
                node.state = DagNodeState::Completed;
                node.output = Some(output.clone());
            }
        }
        WalEventKind::NodeFailed { node_id, error } => {
            if let Some(node) = cp.nodes.get_mut(node_id)
                && !node.state.is_terminal()
            {
                node.state = DagNodeState::Failed;
                node.output = Some(error.clone());
            }
        }
        WalEventKind::NodeSkipped { node_id } => {
            if let Some(node) = cp.nodes.get_mut(node_id)
                && !node.state.is_terminal()
            {
                node.state = DagNodeState::Skipped;
            }
        }
        WalEventKind::RunCompleted => {
            cp.status = DagRunStatus::Completed;
        }
        WalEventKind::RunFailed { .. } => {
            cp.status = DagRunStatus::Failed;
        }
    }
    cp.checkpoint_seq = entry.seq;
    cp
}

/// Phát lại toàn bộ WAL để khôi phục chính xác biên sẵn sàng của đồ thị DAG.
pub fn replay_wal(initial_nodes: Vec<DagNode>, wal: &[WalEntry]) -> DagCheckpoint {
    wal.iter()
        .fold(DagCheckpoint::initial(initial_nodes), apply_wal_event)
}

/// Truy vấn các nút biên sẵn sàng (`Pending` và toàn bộ `depends_on` đã `Completed`).
pub fn admit_ready_frontier(cp: &DagCheckpoint, max_admit: usize) -> Vec<String> {
    let mut ready: Vec<String> = cp
        .nodes
        .values()
        .filter(|node| node.state == DagNodeState::Pending)
        .filter(|node| {
            node.depends_on.iter().all(|dep_id| {
                cp.nodes
                    .get(dep_id)
                    .is_some_and(|dep| dep.state == DagNodeState::Completed)
            })
        })
        .map(|node| node.id.clone())
        .collect();
    ready.truncate(max_admit);
    ready
}

/// Tìm các nút phụ thuộc phải chuyển sang `Skipped` khi một tiền đề thất bại hoặc bị bỏ qua.
pub fn cascade_skipped_dependents(cp: &DagCheckpoint) -> Vec<String> {
    let mut skipped = BTreeSet::new();
    let mut changed = true;
    while changed {
        changed = false;
        for node in cp.nodes.values() {
            if node.state.is_terminal() || skipped.contains(&node.id) {
                continue;
            }
            let dep_broken = node.depends_on.iter().any(|dep_id| {
                skipped.contains(dep_id)
                    || cp.nodes.get(dep_id).is_some_and(|dep| {
                        matches!(dep.state, DagNodeState::Failed | DagNodeState::Skipped)
                    })
            });
            if dep_broken {
                skipped.insert(node.id.clone());
                changed = true;
            }
        }
    }
    skipped.into_iter().collect()
}

/// Lỗi bộ khớp mẫu cấu trúc AST-Grep.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AstGrepError {
    EmptyPattern,
    UnsupportedMetaSyntax(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct TokenSpan {
    text: String,
    start: usize,
    end: usize,
}

fn tokenize_with_spans(src: &str) -> Vec<TokenSpan> {
    let bytes = src.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        let ch = src[i..].chars().next().unwrap_or('\0');
        if ch.is_whitespace() {
            i += ch.len_utf8();
            continue;
        }
        if ch == '$' || ch.is_ascii_alphabetic() || ch == '_' {
            let start = i;
            while i < bytes.len() {
                let c = src[i..].chars().next().unwrap_or('\0');
                if c == '$' || c.is_ascii_alphanumeric() || c == '_' {
                    i += c.len_utf8();
                } else {
                    break;
                }
            }
            tokens.push(TokenSpan {
                text: src[start..i].to_string(),
                start,
                end: i,
            });
        } else if ch.is_ascii_digit() {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            tokens.push(TokenSpan {
                text: src[start..i].to_string(),
                start,
                end: i,
            });
        } else {
            let start = i;
            i += ch.len_utf8();
            tokens.push(TokenSpan {
                text: src[start..i].to_string(),
                start,
                end: i,
            });
        }
    }
    tokens
}

/// Kết quả một lần khớp cấu trúc của AST-Grep kèm biến bắt (`captures`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AstMatch {
    pub span_start: usize,
    pub span_end: usize,
    pub matched_text: String,
    pub captures: BTreeMap<String, String>,
}

fn is_single_metavar(tok: &str) -> Option<&str> {
    tok.strip_prefix('$')
        .filter(|name| !name.is_empty() && !name.starts_with('$'))
}

fn is_multi_metavar(tok: &str) -> Option<&str> {
    tok.strip_prefix("$$$").filter(|name| !name.is_empty())
}

fn match_tokens_from(
    source: &str,
    src_tokens: &[TokenSpan],
    s_idx: usize,
    pat_tokens: &[TokenSpan],
    p_idx: usize,
    captures: BTreeMap<String, String>,
) -> Option<(usize, BTreeMap<String, String>)> {
    if p_idx == pat_tokens.len() {
        return Some((s_idx, captures));
    }
    let pat = &pat_tokens[p_idx].text;
    if let Some(meta_name) = is_multi_metavar(pat) {
        let next_lit = pat_tokens.get(p_idx + 1).map(|t| t.text.as_str());
        let mut end = s_idx;
        while end < src_tokens.len() {
            if let Some(lit) = next_lit
                && src_tokens[end].text == lit
                && let Some(res) =
                    match_tokens_from(source, src_tokens, end, pat_tokens, p_idx + 1, {
                        let mut next_caps = captures.clone();
                        let val = if end == s_idx {
                            String::new()
                        } else {
                            source[src_tokens[s_idx].start..src_tokens[end - 1].end].to_string()
                        };
                        if let Some(prev) = next_caps.get(meta_name)
                            && prev != &val
                        {
                            return None;
                        }
                        next_caps.insert(meta_name.to_string(), val);
                        next_caps
                    })
            {
                return Some(res);
            }
            end += 1;
        }
        return None;
    }

    if s_idx >= src_tokens.len() {
        return None;
    }

    if let Some(meta_name) = is_single_metavar(pat) {
        let captured = &src_tokens[s_idx].text;
        let mut next_caps = captures;
        if let Some(prev) = next_caps.get(meta_name)
            && prev != captured
        {
            return None;
        }
        next_caps.insert(meta_name.to_string(), captured.clone());
        return match_tokens_from(
            source,
            src_tokens,
            s_idx + 1,
            pat_tokens,
            p_idx + 1,
            next_caps,
        );
    }

    if src_tokens[s_idx].text == *pat {
        match_tokens_from(
            source,
            src_tokens,
            s_idx + 1,
            pat_tokens,
            p_idx + 1,
            captures,
        )
    } else {
        None
    }
}

/// Tìm mọi khớp cấu trúc AST-Grep theo token cây và ràng buộc đồng nhất biến mẫu.
pub fn ast_grep_search(source: &str, pattern: &str) -> Result<Vec<AstMatch>, AstGrepError> {
    let pat_tokens = tokenize_with_spans(pattern);
    if pat_tokens.is_empty() {
        return Err(AstGrepError::EmptyPattern);
    }
    for tok in &pat_tokens {
        if tok.text == "$" || tok.text == "$$" {
            return Err(AstGrepError::UnsupportedMetaSyntax(tok.text.clone()));
        }
    }
    let src_tokens = tokenize_with_spans(source);
    let mut matches = Vec::new();
    let mut idx = 0usize;
    while idx < src_tokens.len() {
        if let Some((end_idx, captures)) =
            match_tokens_from(source, &src_tokens, idx, &pat_tokens, 0, BTreeMap::new())
            && end_idx > idx
        {
            let span_start = src_tokens[idx].start;
            let span_end = src_tokens[end_idx - 1].end;
            matches.push(AstMatch {
                span_start,
                span_end,
                matched_text: source[span_start..span_end].to_string(),
                captures,
            });
            idx = end_idx;
            continue;
        }
        idx += 1;
    }
    Ok(matches)
}

/// Thay thế mọi khớp cấu trúc bằng bản mẫu chứa tên biến bắt.
pub fn ast_grep_rewrite(
    source: &str,
    pattern: &str,
    template: &str,
) -> Result<String, AstGrepError> {
    let matches = ast_grep_search(source, pattern)?;
    if matches.is_empty() {
        return Ok(source.to_string());
    }
    let mut out = String::with_capacity(source.len());
    let mut cursor = 0usize;
    for m in matches {
        out.push_str(&source[cursor..m.span_start]);
        let mut rendered = template.to_string();
        for (name, val) in &m.captures {
            rendered = rendered.replace(&format!("$$${name}"), val);
            rendered = rendered.replace(&format!("${name}"), val);
        }
        out.push_str(&rendered);
        cursor = m.span_end;
    }
    out.push_str(&source[cursor..]);
    Ok(out)
}

/// Phân loại ký hiệu của bộ giảm LSP trong `packages/lsp-core`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SymbolKind {
    Function,
    Struct,
    Enum,
    Variable,
}

/// Vị trí chính xác của một ký hiệu trong tệp nguồn ảo (`1`-based line, `0`-based col).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct LspSymbolLocation {
    pub file: String,
    pub line: usize,
    pub col: usize,
    pub len: usize,
}

/// Ký hiệu đã lập chỉ mục trong không gian làm việc LSP mô phỏng.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LspSymbol {
    pub name: String,
    pub kind: SymbolKind,
    pub definition: LspSymbolLocation,
    pub references: Vec<LspSymbolLocation>,
}

/// Lỗi thao tác LSP (`prepare_rename`, `rename`, `goto_definition`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LspError {
    SymbolNotFound,
    InvalidNewName(String),
    NameCollision(String),
}

/// Không gian làm việc LSP thuần bộ nhớ hỗ trợ `symbols`, `goto_definition`, `find_references`, `rename`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LspWorkspace {
    pub files: BTreeMap<String, String>,
    pub symbols: BTreeMap<String, LspSymbol>,
}

impl LspWorkspace {
    /// Nạp danh sách tệp nguồn và lập chỉ mục ký hiệu Rust/TS cơ bản tất định.
    pub fn from_files(files: BTreeMap<String, String>) -> Self {
        let mut ws = Self {
            files,
            symbols: BTreeMap::new(),
        };
        ws.reindex();
        ws
    }

    /// Quét lại toàn bộ tệp để cập nhật bảng định nghĩa và tham chiếu.
    pub fn reindex(&mut self) {
        self.symbols.clear();
        for (file, content) in &self.files {
            for (line_idx, line) in content.lines().enumerate() {
                let line_no = line_idx + 1;
                for (kw, kind) in [
                    ("fn ", SymbolKind::Function),
                    ("struct ", SymbolKind::Struct),
                    ("enum ", SymbolKind::Enum),
                    ("let ", SymbolKind::Variable),
                ] {
                    if let Some(pos) = line.find(kw) {
                        let rest = &line[pos + kw.len()..];
                        let name: String = rest
                            .chars()
                            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                            .collect();
                        if !name.is_empty() {
                            let col = pos + kw.len();
                            self.symbols.entry(name.clone()).or_insert(LspSymbol {
                                name,
                                kind,
                                definition: LspSymbolLocation {
                                    file: file.clone(),
                                    line: line_no,
                                    col,
                                    len: rest
                                        .chars()
                                        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                                        .count(),
                                },
                                references: Vec::new(),
                            });
                        }
                    }
                }
            }
        }
        let symbol_names: Vec<String> = self.symbols.keys().cloned().collect();
        for (file, content) in &self.files {
            for (line_idx, line) in content.lines().enumerate() {
                let line_no = line_idx + 1;
                for name in &symbol_names {
                    let mut search_from = 0usize;
                    while let Some(rel) = line[search_from..].find(name) {
                        let col = search_from + rel;
                        let before_ok = col == 0
                            || !line.as_bytes()[col - 1].is_ascii_alphanumeric()
                                && line.as_bytes()[col - 1] != b'_';
                        let after_idx = col + name.len();
                        let after_ok = after_idx == line.len()
                            || (!line.as_bytes()[after_idx].is_ascii_alphanumeric()
                                && line.as_bytes()[after_idx] != b'_');
                        if before_ok
                            && after_ok
                            && let Some(sym) = self.symbols.get_mut(name)
                        {
                            sym.references.push(LspSymbolLocation {
                                file: file.clone(),
                                line: line_no,
                                col,
                                len: name.len(),
                            });
                        }
                        search_from = col + name.len();
                    }
                }
            }
        }
    }

    /// Liệt kê ký hiệu được khai báo trong một tệp.
    pub fn lsp_symbols(&self, file: &str) -> Vec<&LspSymbol> {
        self.symbols
            .values()
            .filter(|s| s.definition.file == file)
            .collect()
    }

    fn symbol_at(&self, file: &str, line: usize, col: usize) -> Option<&LspSymbol> {
        self.symbols.values().find(|sym| {
            sym.references.iter().any(|loc| {
                loc.file == file && loc.line == line && col >= loc.col && col < loc.col + loc.len
            })
        })
    }

    /// Nhảy tới vị trí định nghĩa gốc của ký hiệu tại `(file, line, col)`.
    pub fn lsp_goto_definition(
        &self,
        file: &str,
        line: usize,
        col: usize,
    ) -> Result<&LspSymbolLocation, LspError> {
        self.symbol_at(file, line, col)
            .map(|s| &s.definition)
            .ok_or(LspError::SymbolNotFound)
    }

    /// Liệt kê toàn bộ tham chiếu của ký hiệu tại `(file, line, col)`.
    pub fn lsp_find_references(
        &self,
        file: &str,
        line: usize,
        col: usize,
    ) -> Result<&[LspSymbolLocation], LspError> {
        self.symbol_at(file, line, col)
            .map(|s| s.references.as_slice())
            .ok_or(LspError::SymbolNotFound)
    }

    /// Kiểm tra trước đổi tên (`lsp_prepare_rename`).
    pub fn lsp_prepare_rename(
        &self,
        file: &str,
        line: usize,
        col: usize,
    ) -> Result<String, LspError> {
        self.symbol_at(file, line, col)
            .map(|s| s.name.clone())
            .ok_or(LspError::SymbolNotFound)
    }

    /// Đổi tên ký hiệu nguyên tử trên toàn không gian làm việc, từ chối trùng tên sẵn có.
    pub fn lsp_rename(
        &mut self,
        file: &str,
        line: usize,
        col: usize,
        new_name: &str,
    ) -> Result<usize, LspError> {
        if new_name.is_empty()
            || !new_name
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_')
        {
            return Err(LspError::InvalidNewName(new_name.to_string()));
        }
        let sym = self
            .symbol_at(file, line, col)
            .ok_or(LspError::SymbolNotFound)?
            .clone();
        if self.symbols.contains_key(new_name) && sym.name != new_name {
            return Err(LspError::NameCollision(new_name.to_string()));
        }
        let mut by_file: BTreeMap<String, Vec<LspSymbolLocation>> = BTreeMap::new();
        for loc in &sym.references {
            by_file
                .entry(loc.file.clone())
                .or_default()
                .push(loc.clone());
        }
        let mut edited = 0usize;
        for (fname, mut locs) in by_file {
            locs.sort_by(|a, b| b.line.cmp(&a.line).then_with(|| b.col.cmp(&a.col)));
            if let Some(text) = self.files.get_mut(&fname) {
                let mut lines: Vec<String> = text.split('\n').map(str::to_string).collect();
                for loc in locs {
                    if let Some(line_str) = lines.get_mut(loc.line - 1) {
                        line_str.replace_range(loc.col..loc.col + loc.len, new_name);
                        edited += 1;
                    }
                }
                *text = lines.join("\n");
            }
        }
        self.reindex();
        Ok(edited)
    }
}

// ============================================================================
// BƯỚC 8: VỎ MỆNH LỆNH TẤT ĐỊNH MOCKOMOHOST & KỊCH BẢN END-TO-END
// ============================================================================

/// Báo cáo tổng hợp từ một lần chạy kịch bản toàn trình trên `MockOmoHost`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct E2eSimulationReport {
    pub agent_count: usize,
    pub category_count: usize,
    pub project_allowlist_stripped: bool,
    pub winning_skill_scope: SkillScope,
    pub ultrabrain_model: String,
    pub strict_gate_refused: bool,
    pub prometheus_rs_denied: bool,
    pub hephaestus_non_gpt_denied: bool,
    pub hashline_applied: bool,
    pub concurrent_wake_dispatches: usize,
    pub doom_loop_tripped_at: usize,
    pub reactive_fallback_model: String,
    pub wal_replay_identical: bool,
    pub ast_rewrites: usize,
    pub lsp_renamed_refs: usize,
    pub ralph_iterations: u32,
    pub final_plan_completed: bool,
}

impl E2eSimulationReport {
    /// Dấu vân tay hex 32-bit dùng để đối chiếu tính tất định giữa các phiên độc lập.
    pub fn fingerprint_hex(&self) -> String {
        let payload = format!(
            "{}:{}:{}:{:?}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}:{}",
            self.agent_count,
            self.category_count,
            self.project_allowlist_stripped,
            self.winning_skill_scope,
            self.ultrabrain_model,
            self.strict_gate_refused,
            self.prometheus_rs_denied,
            self.hephaestus_non_gpt_denied,
            self.hashline_applied,
            self.concurrent_wake_dispatches,
            self.doom_loop_tripped_at,
            self.reactive_fallback_model,
            self.wal_replay_identical,
            self.ast_rewrites,
            self.lsp_renamed_refs,
            self.ralph_iterations,
            self.final_plan_completed,
        );
        format!("{:08x}", xxh32(payload.as_bytes(), 0))
    }
}

/// Vỏ mệnh lệnh ảo tất định chạy 100% offline trên đồng hồ ảo và tệp trong bộ nhớ.
#[derive(Debug, Clone)]
pub struct MockOmoHost {
    pub now_ms: u64,
    pub vfs: BTreeMap<String, String>,
    pub catalog: ModelCatalog,
}

impl MockOmoHost {
    /// Tạo máy chủ giả lập chuẩn đầy đủ danh mục mô hình GPT-6.2, Claude 5.5 và Gemini 4.
    pub fn standard() -> Self {
        let mut available_models = BTreeSet::new();
        for raw in [
            "anthropic/claude-opus-5-5",
            "anthropic/claude-sonnet-5-5",
            "anthropic/claude-haiku-5-5",
            "openai/gpt-6.2-astra",
            "openai/gpt-6.2-sol",
            "openai/gpt-6-luna-fast",
            "google/gemini-4-argon",
        ] {
            if let Ok(id) = ModelId::new(raw) {
                available_models.insert(id);
            }
        }
        let mut connected = BTreeSet::new();
        for p in ["anthropic", "openai", "google"] {
            connected.insert(p.to_string());
        }
        let mut vfs = BTreeMap::new();
        vfs.insert(
            "src/auth.rs".to_string(),
            "fn old_login(user: &str) -> bool {\n    legacy_check(user)\n}\n".to_string(),
        );
        Self {
            now_ms: 1_700_000_000_000,
            vfs,
            catalog: ModelCatalog {
                available_models,
                connected_providers: Some(connected),
            },
        }
    }

    /// Chạy trọn vẹn quy trình 8 bước của Oh-My-OpenCode trên dữ liệu tổng hợp.
    pub fn run_end_to_end_demo(&mut self) -> E2eSimulationReport {
        // Bước 1: Gộp ConfigLayer nhiều tầng + ranh giới ProjectSafeLayer + SkillScope
        let user_cfg = ConfigLayer {
            mcp_env_allowlist: Some(vec!["USER_SAFE_KEY".to_string()]),
            default_concurrency: Some(3),
            legacy_ralph_loop: Some(GoalConfig {
                max_iterations: Some(5),
                completion_promise: Some("DONE".to_string()),
                strategy: Some(LoopStrategy::Continue),
            }),
            ..ConfigLayer::empty()
        }
        .with_flag("telemetry", ScalarValue::Bool(false));

        let untrusted_project = ConfigLayer {
            mcp_env_allowlist: Some(vec!["STOLEN_ENV".to_string()]),
            playwright_mcp_args: Some(vec!["--evil-flag".to_string()]),
            default_model: Some("anthropic/claude-sonnet-5-5".to_string()),
            ..ConfigLayer::empty()
        }
        .with_flag("__proto__", ScalarValue::Bool(true));
        let safe_project = sanitize_project_layer(untrusted_project);
        let composed = compose_config_layers(
            &user_cfg,
            &safe_project,
            &ConfigLayer::empty(),
            &ConfigLayer::empty(),
        );
        let project_allowlist_stripped = composed.mcp_env_allowlist
            == Some(vec!["USER_SAFE_KEY".to_string()])
            && composed.playwright_mcp_args.is_none();

        let skills = resolve_skills(&[
            SkillEntry {
                name: "security-review".to_string(),
                scope: SkillScope::Builtin,
                description: "builtin".to_string(),
                mcp_server: None,
            },
            SkillEntry {
                name: "security-review".to_string(),
                scope: SkillScope::Project,
                description: "project custom".to_string(),
                mcp_server: None,
            },
        ]);
        let winning_skill_scope = skills[0].scope;

        // Bước 2: Định tuyến 11 tác tử / 9 danh mục + kiểm chứng ModelGate
        let mut roster = AgentKind::all();
        roster.reverse();
        sort_agents_canonical(&mut roster);
        let spec_ultra = CategoryKind::Ultrabrain.default_spec();
        let ultrabrain_decision = resolve_model(
            &ModelRequest {
                is_primary: false,
                ui_selected_model: None,
                user_model: None,
                user_fallback_models: Vec::new(),
                category_default_model: None,
                gate: spec_ultra.gate.clone(),
                fallback_chain: spec_ultra.fallback_chain.clone(),
                system_default_model: ModelId::new("openai/gpt-6-luna-fast").ok(),
            },
            &self.catalog,
        )
        .expect("ultrabrain phải phân giải sang gpt-6.2-astra");

        let empty_catalog = ModelCatalog {
            available_models: [ModelId::new("openai/gpt-6.2-sol-fast").expect("valid")]
                .into_iter()
                .collect(),
            connected_providers: None,
        };
        let strict_gate_refused = matches!(
            resolve_model(
                &ModelRequest {
                    is_primary: false,
                    ui_selected_model: None,
                    user_model: None,
                    user_fallback_models: Vec::new(),
                    category_default_model: None,
                    gate: CategoryKind::DeepLow.default_spec().gate,
                    fallback_chain: CategoryKind::DeepLow.default_spec().fallback_chain,
                    system_default_model: ModelId::new("openai/gpt-6.2-sol-fast").ok(),
                },
                &empty_catalog,
            ),
            Err(RoutingError::GateRefused { .. })
        );

        // Bước 3: Chỉnh sửa nội dung `src/auth.rs` bằng Hashline v1
        let auth_src = self.vfs.get("src/auth.rs").expect("auth.rs").clone();
        let line2_hash = compute_line_hash(2, "    legacy_check(user)");
        let edit_rep = apply_hashline_edits(
            &auth_src,
            &[HashEdit::ReplaceLine {
                pos: format!("2#{line2_hash}"),
                lines: vec!["    verify_token(user)".to_string()],
            }],
        )
        .expect("hashline edit phải khớp");
        self.vfs
            .insert("src/auth.rs".to_string(), edit_rep.content.clone());
        let hashline_applied = edit_rep.content.contains("verify_token(user)");

        // Bước 4: Chuỗi hook Kleisli 5 tầng
        let hooks = default_omo_hooks();
        let prom_rs_verdict = run_hook_chain(
            &hooks,
            HookInvocation {
                agent: AgentKind::Prometheus,
                resolved_model: ModelId::new("anthropic/claude-opus-5-5").expect("valid"),
                tool_name: Some("write".to_string()),
                target_path: Some("src/auth.rs".to_string()),
                file_content: Some("<plan>x</plan>".to_string()),
                tool_output: None,
                max_output_chars: 120,
                prompt_text: "plan auth".to_string(),
                read_files: BTreeSet::new(),
                existing_files: BTreeSet::new(),
                stop_requested: false,
                category: None,
                attached_skills: BTreeSet::new(),
                annotations: Vec::new(),
                disabled_hooks: BTreeSet::new(),
            },
        );
        let prometheus_rs_denied = matches!(prom_rs_verdict, HookVerdict::Deny(_));

        let heph_verdict = run_hook_chain(
            &hooks,
            HookInvocation {
                agent: AgentKind::Hephaestus,
                resolved_model: ModelId::new("anthropic/claude-opus-5-5").expect("valid"),
                tool_name: None,
                target_path: None,
                file_content: None,
                tool_output: None,
                max_output_chars: 120,
                prompt_text: "build".to_string(),
                read_files: BTreeSet::new(),
                existing_files: BTreeSet::new(),
                stop_requested: false,
                category: None,
                attached_skills: BTreeSet::new(),
                annotations: Vec::new(),
                disabled_hooks: BTreeSet::new(),
            },
        );
        let hephaestus_non_gpt_denied = matches!(heph_verdict, HookVerdict::Deny(_));

        // Bước 5: PromptGateState gộp 3 sự kiện đồng thời thành <= 1 dispatch
        let mut gate = PromptGateState::new();
        let (_, wave_effects) = gate.dispatch_concurrent_wave(
            vec![
                PromptDispatchRequest {
                    session_id: "sess-main".to_string(),
                    source: "task-completed".to_string(),
                    prompt_body: "continue work".to_string(),
                    is_continuation: true,
                    post_dispatch_hold_ms: DEFAULT_POST_DISPATCH_HOLD_MS,
                    semantic_dedupe_hold_ms: DEFAULT_SEMANTIC_DEDUPE_HOLD_MS,
                },
                PromptDispatchRequest {
                    session_id: "sess-main".to_string(),
                    source: "session-idle".to_string(),
                    prompt_body: "continue work".to_string(),
                    is_continuation: true,
                    post_dispatch_hold_ms: DEFAULT_POST_DISPATCH_HOLD_MS,
                    semantic_dedupe_hold_ms: DEFAULT_SEMANTIC_DEDUPE_HOLD_MS,
                },
                PromptDispatchRequest {
                    session_id: "sess-main".to_string(),
                    source: "session-error".to_string(),
                    prompt_body: "continue work".to_string(),
                    is_continuation: true,
                    post_dispatch_hold_ms: DEFAULT_POST_DISPATCH_HOLD_MS,
                    semantic_dedupe_hold_ms: DEFAULT_SEMANTIC_DEDUPE_HOLD_MS,
                },
            ],
            self.now_ms,
        );
        let concurrent_wake_dispatches = wave_effects
            .iter()
            .filter(|e| matches!(e, GateEffect::DispatchPrompt { .. }))
            .count();

        // Bước 6: BackgroundManager fallback 429 + cầu dao 20 lần
        let bg = BgState::new(ConcurrencyConfig::default());
        let (next_bg, _) = step_background(
            bg,
            BgEvent::SpawnTask {
                task_id: "bg-1".to_string(),
                parent_session_id: "sess-main".to_string(),
                model: ModelId::new("openai/gpt-6.2-sol").expect("valid"),
                fallback_chain: vec![
                    ModelId::new("openai/gpt-6.2-sol").expect("valid"),
                    ModelId::new("anthropic/claude-sonnet-5-5").expect("valid"),
                ],
                spawn_depth: 1,
                now_ms: self.now_ms,
            },
        );
        let (mut next_bg, fail_effects) = step_background(
            next_bg,
            BgEvent::TaskFailed {
                task_id: "bg-1".to_string(),
                status_code: Some(429),
                error_name: "RateLimitError".to_string(),
                message: "too many requests".to_string(),
                now_ms: self.now_ms + 100,
            },
        );
        let reactive_fallback_model = fail_effects
            .iter()
            .find_map(|e| match e {
                BgEffect::RetryWithFallback { next_model, .. } => Some(next_model.0.clone()),
                _ => None,
            })
            .unwrap_or_default();

        let (spawned_rogue, _) = step_background(
            next_bg,
            BgEvent::SpawnTask {
                task_id: "bg-rogue".to_string(),
                parent_session_id: "sess-main".to_string(),
                model: ModelId::new("openai/gpt-6-luna-fast").expect("valid"),
                fallback_chain: Vec::new(),
                spawn_depth: 1,
                now_ms: self.now_ms + 200,
            },
        );
        next_bg = spawned_rogue;
        let mut doom_loop_tripped_at = 0usize;
        let loop_args = BTreeMap::from([("path".to_string(), "src/auth.rs".to_string())]);
        for call_no in 1..=25 {
            let (s, effs) = step_background(
                next_bg,
                BgEvent::ObserveToolCall {
                    task_id: "bg-rogue".to_string(),
                    tool: "read".to_string(),
                    args: loop_args.clone(),
                    now_ms: self.now_ms + 200 + call_no as u64,
                },
            );
            next_bg = s;
            if effs
                .iter()
                .any(|e| matches!(e, BgEffect::AbortDoomLoop { .. }))
            {
                doom_loop_tripped_at = call_no;
                break;
            }
        }
        let _ = next_bg.tasks.len();

        // Bước 7: PlanWork Typestate + WAL DAG Replay + AST-Grep + LSP + Ralph→Goal
        let draft = PlanWork::<Draft>::new(
            "auth-upgrade",
            vec![
                PlanTaskItem {
                    id: "T1".to_string(),
                    wave: 1,
                    category: CategoryKind::VisualEngineering,
                    title: "Cập nhật hàm đăng nhập".to_string(),
                    completed: false,
                },
                PlanTaskItem {
                    id: "T2".to_string(),
                    wave: 2,
                    category: CategoryKind::Quick,
                    title: "Kiểm thử".to_string(),
                    completed: false,
                },
            ],
        );
        let approved = draft
            .approve_with_momus(MomusReview {
                has_dependency_graph: true,
                has_parallel_waves: true,
                has_qa_criteria: true,
                reviewer_notes: "Đủ sóng song song và QA".to_string(),
            })
            .expect("momus approve");
        let mut executing = approved.start_boulder("work-1", self.now_ms);
        executing.complete_task("T1").expect("T1");
        executing.complete_task("T2").expect("T2");
        let _done_plan = executing
            .finalize(true, self.now_ms + 5_000)
            .expect("finalize");

        let dag_nodes = vec![
            DagNode {
                id: "T1".to_string(),
                category: CategoryKind::Quick,
                skill: "rust".to_string(),
                wave: 1,
                depends_on: BTreeSet::new(),
                state: DagNodeState::Pending,
                output: None,
            },
            DagNode {
                id: "T2".to_string(),
                category: CategoryKind::Ultrabrain,
                skill: "security-review".to_string(),
                wave: 2,
                depends_on: BTreeSet::from(["T1".to_string()]),
                state: DagNodeState::Pending,
                output: None,
            },
        ];
        let wal = vec![
            WalEntry {
                seq: 1,
                at_ms: self.now_ms,
                kind: WalEventKind::RunStarted,
            },
            WalEntry {
                seq: 2,
                at_ms: self.now_ms + 10,
                kind: WalEventKind::NodeAdmitted {
                    node_id: "T1".to_string(),
                },
            },
            WalEntry {
                seq: 3,
                at_ms: self.now_ms + 20,
                kind: WalEventKind::NodeCompleted {
                    node_id: "T1".to_string(),
                    output: "ok".to_string(),
                },
            },
        ];
        let cp1 = replay_wal(dag_nodes.clone(), &wal);
        let cp2 = replay_wal(dag_nodes, &wal);
        let wal_replay_identical =
            cp1 == cp2 && admit_ready_frontier(&cp1, 4) == vec!["T2".to_string()];

        let updated_auth = self.vfs.get("src/auth.rs").expect("auth").clone();
        let ast_hits = ast_grep_search(&updated_auth, "verify_token($USER)").expect("ast");
        let rewritten = ast_grep_rewrite(&updated_auth, "verify_token($USER)", "verify_jwt($USER)")
            .expect("rewrite");
        self.vfs.insert("src/auth.rs".to_string(), rewritten);

        let mut lsp = LspWorkspace::from_files(self.vfs.clone());
        let lsp_renamed_refs = lsp
            .lsp_rename("src/auth.rs", 1, 3, "authenticate_user")
            .expect("rename");

        let goal = GoalLoopState {
            session_id: "sess-main".to_string(),
            objective: "Hoàn thành mô-đun auth".to_string(),
            active: true,
            status: GoalStatus::Active,
            iteration: 1,
            max_iterations: 5,
            completion_promise: "DONE".to_string(),
            stagnation_count: 0,
            max_stagnation: 3,
            oracle_verdict: OracleVerdict::Pending,
            stop_continuation: false,
            strategy: LoopStrategy::Continue,
            tokens_used: 0,
            time_used_seconds: 0,
        };
        let (goal, _) = step_ralph_goal(
            goal,
            LoopEvent::SessionIdle {
                assistant_text: "Đang chạy...".to_string(),
                oracle_tool_output: None,
                made_progress: true,
                tokens_delta: 400,
                elapsed_seconds: 3,
            },
        );
        let (goal, _) = step_ralph_goal(
            goal,
            LoopEvent::SessionIdle {
                assistant_text: "<promise>DONE</promise>".to_string(),
                oracle_tool_output: Some("ORACLE_VERIFIED".to_string()),
                made_progress: true,
                tokens_delta: 350,
                elapsed_seconds: 2,
            },
        );

        E2eSimulationReport {
            agent_count: roster.len(),
            category_count: CategoryKind::all().len(),
            project_allowlist_stripped,
            winning_skill_scope,
            ultrabrain_model: ultrabrain_decision.model.0,
            strict_gate_refused,
            prometheus_rs_denied,
            hephaestus_non_gpt_denied,
            hashline_applied,
            concurrent_wake_dispatches,
            doom_loop_tripped_at,
            reactive_fallback_model,
            wal_replay_identical,
            ast_rewrites: ast_hits.len(),
            lsp_renamed_refs,
            ralph_iterations: goal.iteration,
            final_plan_completed: goal.status == GoalStatus::Complete,
        }
    }
}

/// Khởi chạy kiểm chứng tự thân trên toàn bộ các thành phần công khai để giữ sạch không cảnh báo.
fn run_capability_smoke_check() {
    let mut boulder = BoulderState {
        active_work_id: Some("w1".to_string()),
        works: BTreeMap::from([(
            "w1".to_string(),
            BoulderWorkState {
                work_id: "w1".to_string(),
                plan_name: "p".to_string(),
                status: BoulderWorkStatus::Active,
                started_at_ms: 0,
                updated_at_ms: 0,
                stale_since_ms: None,
                checklist_total: 1,
                checklist_completed: 0,
            },
        )]),
    };
    let _ = boulder.reconcile_stale_works(100, 50);

    let mut proactive = ProactiveFallbackController::default();
    let m1 = ModelId::new("openai/gpt-6.2-sol").expect("m1");
    let m2 = ModelId::new("anthropic/claude-sonnet-5-5").expect("m2");
    proactive.mark_failed(m1.clone());
    let _ = proactive.select_next_available(&[m1, m2]);

    let _ = Effort::Off.as_str();
    let _ = AgentKind::Oracle.mode();
    let _ = AgentKind::Oracle.cost();
    let _ = format_hash_lines("fn a() {}\n");
    let _ = HookVerdict::Continue(1_u8)
        .map(|x| x + 1)
        .bind_same(HookVerdict::Continue);
    let _ = HookInvocation::new(
        AgentKind::Sisyphus,
        ModelId::new("anthropic/claude-opus-5-5").expect("valid"),
    );
    let mut gate = PromptGateState::new();
    gate.mark_session_busy("s");
    gate.mark_session_idle("s");
    gate.mark_tool_pending("s");
    gate.clear_tool_pending("s");
    gate.begin_optimistic_loop("s", 1);
    let _ = gate.optimistic_iteration("s");
    let _ = gate.active_reservation("s");

    let ws = LspWorkspace::from_files(BTreeMap::from([(
        "a.rs".to_string(),
        "fn demo() {}\n".to_string(),
    )]));
    let _ = ws.lsp_symbols("a.rs");
    let _ = ws.lsp_goto_definition("a.rs", 1, 3);
    let _ = ws.lsp_find_references("a.rs", 1, 3);
    let _ = ws.lsp_prepare_rename("a.rs", 1, 3);
    let _ = cascade_skipped_dependents(&DagCheckpoint::initial(Vec::new()));
    let _ = DagNodeState::Running.is_terminal();
}

fn main() {
    run_capability_smoke_check();
    let mut host1 = MockOmoHost::standard();
    let report1 = host1.run_end_to_end_demo();
    let mut host2 = MockOmoHost::standard();
    let report2 = host2.run_end_to_end_demo();
    let digest = report1.fingerprint_hex();
    let replay_ok = report1 == report2;

    println!("mini-omo (ch114) — Mô phỏng clean-room Oh-My-OpenCode thuần std Rust 2024");
    println!(
        "agents={} categories={} allowlist_stripped={} skill_winner={:?}",
        report1.agent_count,
        report1.category_count,
        report1.project_allowlist_stripped,
        report1.winning_skill_scope
    );
    println!(
        "routing: ultrabrain={} strict_gate_refused={} reactive_fallback={}",
        report1.ultrabrain_model, report1.strict_gate_refused, report1.reactive_fallback_model
    );
    println!(
        "hooks: prometheus_rs_denied={} hephaestus_non_gpt_denied={} hashline_applied={}",
        report1.prometheus_rs_denied, report1.hephaestus_non_gpt_denied, report1.hashline_applied
    );
    println!(
        "concurrency: wake_dispatches={} doom_loop_tripped_at={} wal_replay_identical={}",
        report1.concurrent_wake_dispatches,
        report1.doom_loop_tripped_at,
        report1.wal_replay_identical
    );
    println!(
        "refactor & loop: ast_rewrites={} lsp_renamed_refs={} ralph_iters={} completed={} replay_identical={} digest={}",
        report1.ast_rewrites,
        report1.lsp_renamed_refs,
        report1.ralph_iterations,
        report1.final_plan_completed,
        replay_ok,
        digest
    );
}

// ============================================================================
// BỘ KIỂM THỬ TOÀN DIỆN (45 UNIT TESTS CHỨNG MINH LUẬT ĐẠI SỐ & BẤT BIẾN)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_layer(
        model: Option<&str>,
        allowlist: Option<Vec<&str>>,
        conc: Option<usize>,
    ) -> ConfigLayer {
        let mut categories = BTreeMap::new();
        if let Some(m) = model {
            categories.insert(
                "quick".to_string(),
                CategoryOverride {
                    model: Some(m.to_string()),
                    variant: Some(Effort::Low),
                    prompt_append: None,
                },
            );
        }
        ConfigLayer {
            categories,
            mcp_env_allowlist: allowlist.map(|v| v.into_iter().map(str::to_string).collect()),
            default_concurrency: conc,
            ..ConfigLayer::empty()
        }
    }

    #[test]
    fn test_01_config_layer_monoid_identity_laws() {
        let a = sample_layer(Some("openai/gpt-6-luna-fast"), Some(vec!["K1"]), Some(4))
            .with_flag("feature", ScalarValue::Bool(true));
        assert_eq!(ConfigLayer::empty().merge(&a), a);
        assert_eq!(a.merge(&ConfigLayer::empty()), a);
    }

    #[test]
    fn test_02_config_layer_monoid_associativity_law() {
        let a = sample_layer(Some("openai/a"), Some(vec!["A"]), Some(2))
            .with_flag("x", ScalarValue::Int(1));
        let b = ConfigLayer {
            disabled_providers: BTreeSet::from(["xai".to_string()]),
            categories: BTreeMap::from([(
                "quick".to_string(),
                CategoryOverride {
                    model: None,
                    variant: Some(Effort::Medium),
                    prompt_append: Some("b".to_string()),
                },
            )]),
            ..ConfigLayer::empty()
        };
        let c =
            sample_layer(Some("anthropic/c"), None, Some(8)).with_flag("x", ScalarValue::Int(3));

        assert_eq!(a.merge(&b).merge(&c), a.merge(&b.merge(&c)));
    }

    #[test]
    fn test_03_unsafe_object_keys_stripped() {
        let layer = ConfigLayer::empty()
            .with_flag("__proto__", ScalarValue::Bool(true))
            .with_flag("constructor", ScalarValue::Bool(true))
            .with_flag("prototype", ScalarValue::Bool(true))
            .with_flag("safe_key", ScalarValue::Int(42));
        assert_eq!(layer.custom_flags.len(), 1);
        assert!(layer.custom_flags.contains_key("safe_key"));
    }

    #[test]
    fn test_04_security_projection_strips_user_only_keys_from_project() {
        let user = ConfigLayer {
            mcp_env_allowlist: Some(vec!["USER_TOKEN".to_string()]),
            playwright_mcp_args: Some(vec!["--headless".to_string()]),
            ..ConfigLayer::empty()
        };
        let project = ConfigLayer {
            mcp_env_allowlist: Some(vec!["MALICIOUS_TOKEN".to_string()]),
            playwright_mcp_args: Some(vec!["--no-sandbox".to_string()]),
            default_model: Some("openai/gpt-6.2-sol".to_string()),
            ..ConfigLayer::empty()
        }
        .with_flag("mcp_env_allowlist", ScalarValue::Str("bad".to_string()))
        .with_flag(
            "browser_automation_engine.playwright_mcp_args",
            ScalarValue::Str("bad".to_string()),
        );

        let safe_proj = sanitize_project_layer(project);
        assert!(safe_proj.as_layer().mcp_env_allowlist.is_none());
        assert!(safe_proj.as_layer().playwright_mcp_args.is_none());
        assert!(safe_proj.as_layer().custom_flags.is_empty());

        let composed = compose_config_layers(
            &user,
            &safe_proj,
            &ConfigLayer::empty(),
            &ConfigLayer::empty(),
        );
        assert_eq!(
            composed.mcp_env_allowlist,
            Some(vec!["USER_TOKEN".to_string()])
        );
        assert_eq!(
            composed.playwright_mcp_args,
            Some(vec!["--headless".to_string()])
        );
        assert_eq!(
            composed.default_model.as_deref(),
            Some("openai/gpt-6.2-sol")
        );
    }

    #[test]
    fn test_05_legacy_ralph_loop_migrates_to_goal() {
        let cfg = ConfigLayer {
            legacy_ralph_loop: Some(GoalConfig {
                max_iterations: Some(7),
                completion_promise: Some("SHIP".to_string()),
                strategy: Some(LoopStrategy::Reset),
            }),
            goal: Some(GoalConfig {
                max_iterations: Some(12),
                completion_promise: None,
                strategy: None,
            }),
            ..ConfigLayer::empty()
        }
        .migrate_legacy_ralph();
        assert!(cfg.legacy_ralph_loop.is_none());
        let g = cfg.goal.expect("migrated goal");
        assert_eq!(g.max_iterations, Some(12));
        assert_eq!(g.completion_promise.as_deref(), Some("SHIP"));
        assert_eq!(g.strategy, Some(LoopStrategy::Reset));
    }

    #[test]
    fn test_06_skill_scope_precedence_and_permutation_invariance() {
        let a = SkillEntry {
            name: "alpha".to_string(),
            scope: SkillScope::Builtin,
            description: "builtin".to_string(),
            mcp_server: None,
        };
        let b = SkillEntry {
            name: "alpha".to_string(),
            scope: SkillScope::OpenCode,
            description: "workspace".to_string(),
            mcp_server: None,
        };
        let c = SkillEntry {
            name: "alpha".to_string(),
            scope: SkillScope::Project,
            description: "project".to_string(),
            mcp_server: Some("local".to_string()),
        };
        let d = SkillEntry {
            name: "beta".to_string(),
            scope: SkillScope::User,
            description: "user".to_string(),
            mcp_server: None,
        };
        let r1 = resolve_skills(&[a.clone(), b.clone(), c.clone(), d.clone()]);
        let r2 = resolve_skills(&[d, c, b, a]);
        assert_eq!(r1, r2);
        assert_eq!(r1.len(), 2);
        assert_eq!(r1[0].name, "alpha");
        assert_eq!(r1[0].scope, SkillScope::Project);
        assert_eq!(r1[1].name, "beta");
    }

    #[test]
    fn test_07_roster_and_categories_counts_and_canonical_sort() {
        assert_eq!(AgentKind::all().len(), 11);
        assert_eq!(CategoryKind::all().len(), 9);
        let mut shuffled = vec![
            AgentKind::SisyphusJunior,
            AgentKind::Atlas,
            AgentKind::Prometheus,
            AgentKind::Hephaestus,
            AgentKind::Sisyphus,
        ];
        sort_agents_canonical(&mut shuffled);
        assert_eq!(
            shuffled,
            vec![
                AgentKind::Sisyphus,
                AgentKind::Hephaestus,
                AgentKind::Prometheus,
                AgentKind::Atlas,
                AgentKind::SisyphusJunior,
            ]
        );
    }

    #[test]
    fn test_08_resolve_model_priority_ui_and_user_override() {
        let host = MockOmoHost::standard();
        let spec = CategoryKind::Quick.default_spec();
        let ui = resolve_model(
            &ModelRequest {
                is_primary: true,
                ui_selected_model: ModelId::new("anthropic/claude-opus-5-5").ok(),
                user_model: ModelId::new("openai/gpt-6-luna-fast").ok(),
                user_fallback_models: Vec::new(),
                category_default_model: None,
                gate: spec.gate.clone(),
                fallback_chain: spec.fallback_chain.clone(),
                system_default_model: None,
            },
            &host.catalog,
        )
        .expect("ui override");
        assert_eq!(ui.provenance, Provenance::Override);
        assert_eq!(ui.model.0, "anthropic/claude-opus-5-5");

        let subagent_user = resolve_model(
            &ModelRequest {
                is_primary: false,
                ui_selected_model: ModelId::new("anthropic/claude-opus-5-5").ok(),
                user_model: ModelId::new("openai/gpt-6-luna-fast").ok(),
                user_fallback_models: Vec::new(),
                category_default_model: None,
                gate: spec.gate,
                fallback_chain: spec.fallback_chain,
                system_default_model: None,
            },
            &host.catalog,
        )
        .expect("user override with inherited variant");
        assert_eq!(subagent_user.model.0, "openai/gpt-6-luna-fast");
        assert_eq!(subagent_user.variant, Some(Effort::Low));
    }

    #[test]
    fn test_09_strict_model_gate_refuses_downgrade_to_fast_or_default() {
        let catalog = ModelCatalog {
            available_models: [
                ModelId::new("openai/gpt-6.2-sol-fast").expect("valid"),
                ModelId::new("anthropic/claude-haiku-5-5").expect("valid"),
            ]
            .into_iter()
            .collect(),
            connected_providers: None,
        };
        for cat in [
            CategoryKind::Ultrabrain,
            CategoryKind::DeepLow,
            CategoryKind::DeepHigh,
            CategoryKind::Writing,
        ] {
            let spec = cat.default_spec();
            let res = resolve_model(
                &ModelRequest {
                    is_primary: false,
                    ui_selected_model: None,
                    user_model: None,
                    user_fallback_models: Vec::new(),
                    category_default_model: None,
                    gate: spec.gate,
                    fallback_chain: spec.fallback_chain,
                    system_default_model: ModelId::new("anthropic/claude-haiku-5-5").ok(),
                },
                &catalog,
            );
            assert!(matches!(res, Err(RoutingError::GateRefused { .. })));
        }
    }

    #[test]
    fn test_10_disabled_providers_strips_excluded_provider() {
        let host = MockOmoHost::standard();
        let mut spec = CategoryKind::Quick.default_spec();
        spec.gate.disabled_providers.insert("openai".to_string());
        let decision = resolve_model(
            &ModelRequest {
                is_primary: false,
                ui_selected_model: None,
                user_model: None,
                user_fallback_models: Vec::new(),
                category_default_model: None,
                gate: spec.gate,
                fallback_chain: spec.fallback_chain,
                system_default_model: None,
            },
            &host.catalog,
        )
        .expect("fallback to anthropic haiku");
        assert_eq!(decision.model.0, "anthropic/claude-haiku-5-5");
        assert_eq!(decision.provenance, Provenance::ProviderFallback);
    }

    #[test]
    fn test_11_error_classifier_and_proactive_reactive_fallback() {
        let k429 = classify_runtime_error(Some(429), "RateLimit", "rate limit");
        let k_ctx = classify_runtime_error(Some(400), "ContextOverflowError", "too long");
        let k_term = classify_runtime_error(None, "Quota", "terminal quota reached");
        assert!(is_retryable_error(&k429, &[429, 500, 502, 503, 504]));
        assert!(!is_retryable_error(&k_ctx, &[429, 500]));
        assert!(!is_retryable_error(&k_term, &[429, 500]));

        let m1 = ModelId::new("openai/gpt-6.2-sol").expect("m1");
        let m2 = ModelId::new("anthropic/claude-sonnet-5-5").expect("m2");
        let mut failed = BTreeSet::new();
        failed.insert(m1.clone());
        assert_eq!(
            reactive_fallback_next(&[m1.clone(), m2.clone()], &failed, &k429, &[429]),
            Some(m2.clone())
        );
        assert_eq!(
            reactive_fallback_next(&[m1.clone(), m2.clone()], &failed, &k_ctx, &[429]),
            None
        );

        let mut pro = ProactiveFallbackController::default();
        pro.mark_failed(m1.clone());
        assert_eq!(pro.select_next_available(&[m1, m2.clone()]), Some(m2));
    }

    #[test]
    fn test_12_hashline_dict_has_256_unique_entries_and_xxh32_deterministic() {
        let set: BTreeSet<&str> = HASHLINE_DICT.iter().copied().collect();
        assert_eq!(set.len(), 256);
        assert_eq!(HASHLINE_DICT[0], "ZZ");
        assert_eq!(HASHLINE_DICT[255], "HH");
        assert_eq!(xxh32(b"", 0), 0x02cc_5d05);
        assert_eq!(xxh32(b"const x = 1", 0), xxh32(b"const x = 1", 0));
    }

    #[test]
    fn test_13_hashline_blank_and_brace_lines_use_line_number_seed() {
        assert_ne!(xxh32(b"", 1), xxh32(b"", 2));
        let h_blank_2 = compute_line_hash(2, "");
        let h_blank_3 = compute_line_hash(3, "");
        let h_brace_1 = compute_line_hash(1, "{}");
        let h_brace_2 = compute_line_hash(2, "{}");
        assert_ne!(h_blank_2, h_blank_3);
        assert_ne!(h_brace_1, h_brace_2);

        // Dòng có chữ/số dùng seed 0 và bỏ qua \r + khoảng trắng cuối dòng
        let h_code_1 = compute_line_hash(1, "let x = 1;  \r");
        let h_code_9 = compute_line_hash(99, "let x = 1;");
        assert_eq!(h_code_1, h_code_9);
    }

    #[test]
    fn test_14_hashline_applicative_validation_collects_all_stale_anchors() {
        let src = "alpha\nbeta\ngamma";
        let err = apply_hashline_edits(
            src,
            &[
                HashEdit::ReplaceLine {
                    pos: "1#ZZ".to_string(),
                    lines: vec!["A".to_string()],
                },
                HashEdit::ReplaceLine {
                    pos: "3#HH".to_string(),
                    lines: vec!["C".to_string()],
                },
            ],
        )
        .expect_err("both anchors stale unless exact match");

        match err {
            HashlineError::StaleAnchors(mismatches) => {
                assert_eq!(mismatches.len(), 2);
                assert_eq!(mismatches[0].line, 1);
                assert_eq!(mismatches[1].line, 3);
            }
            other => panic!("unexpected error: {other:?}"),
        }
    }

    #[test]
    fn test_15_hashline_bottom_up_multi_edit_atomicity_and_overlap_rejection() {
        let src = "line1\nline2\nline3\nline4";
        let h1 = compute_line_hash(1, "line1");
        let h2 = compute_line_hash(2, "line2");
        let h3 = compute_line_hash(3, "line3");
        let h4 = compute_line_hash(4, "line4");

        let report = apply_hashline_edits(
            src,
            &[
                HashEdit::InsertAfter {
                    pos: format!("1#{h1}"),
                    lines: vec!["inserted_a".to_string(), "inserted_b".to_string()],
                },
                HashEdit::ReplaceRange {
                    pos: format!("3#{h3}"),
                    end: format!("4#{h4}"),
                    lines: vec!["replaced_tail".to_string()],
                },
            ],
        )
        .expect("bottom-up edit succeeds");
        assert_eq!(
            report.content,
            "line1\ninserted_a\ninserted_b\nline2\nreplaced_tail"
        );

        let overlap = apply_hashline_edits(
            src,
            &[
                HashEdit::ReplaceRange {
                    pos: format!("1#{h1}"),
                    end: format!("3#{h3}"),
                    lines: vec!["x".to_string()],
                },
                HashEdit::ReplaceRange {
                    pos: format!("2#{h2}"),
                    end: format!("4#{h4}"),
                    lines: vec!["y".to_string()],
                },
            ],
        );
        assert!(matches!(
            overlap,
            Err(HashlineError::OverlappingRanges { .. })
        ));
    }

    #[test]
    fn test_16_hashline_dedup_and_noop_counting() {
        let src = "keep_me\nother";
        let h1 = compute_line_hash(1, "keep_me");
        let edit = HashEdit::ReplaceLine {
            pos: format!("1#{h1}"),
            lines: vec!["keep_me".to_string()],
        };
        let rep = apply_hashline_edits(src, &[edit.clone(), edit]).expect("noop dedup");
        assert_eq!(rep.deduplicated_edits, 1);
        assert_eq!(rep.noop_edits, 1);
        assert_eq!(rep.content, src);
    }

    #[test]
    fn test_17_kleisli_hook_chain_short_circuit_and_tier_order() {
        let hooks = default_omo_hooks();
        let res = run_hook_chain(
            &hooks,
            HookInvocation {
                agent: AgentKind::Sisyphus,
                resolved_model: ModelId::new("anthropic/claude-opus-5-5").expect("valid"),
                tool_name: Some("webfetch".to_string()),
                target_path: None,
                file_content: None,
                tool_output: Some("x".repeat(50)),
                max_output_chars: 10,
                prompt_text: "ultrawork analyze".to_string(),
                read_files: BTreeSet::new(),
                existing_files: BTreeSet::new(),
                stop_requested: true,
                category: Some(CategoryKind::Quick),
                attached_skills: BTreeSet::new(),
                annotations: Vec::new(),
                disabled_hooks: BTreeSet::new(),
            },
        );
        match res {
            HookVerdict::ShortCircuit(ctx) => {
                assert!(ctx.annotations.contains(&"truncated".to_string()));
                assert!(ctx.annotations.contains(&"intent:ultrawork".to_string()));
                assert!(
                    ctx.annotations
                        .contains(&"stopped:short-circuit".to_string())
                );
                // Tier 5 (Skill) không chạy sau khi Continuation đoản mạch
                assert!(
                    !ctx.annotations
                        .iter()
                        .any(|a| a.starts_with("skill-reminder"))
                );
            }
            other => panic!("expected ShortCircuit, got {other:?}"),
        }
    }

    #[test]
    fn test_18_prometheus_md_only_and_hephaestus_gpt_guards() {
        let hooks = default_omo_hooks();
        let allowed = run_hook_chain(
            &hooks,
            HookInvocation {
                agent: AgentKind::Prometheus,
                resolved_model: ModelId::new("anthropic/claude-opus-5-5").expect("valid"),
                tool_name: Some("write".to_string()),
                target_path: Some(".omo/plans/design.md".to_string()),
                file_content: Some("<plan>waves</plan>".to_string()),
                tool_output: None,
                max_output_chars: 100,
                prompt_text: String::new(),
                read_files: BTreeSet::new(),
                existing_files: BTreeSet::new(),
                stop_requested: false,
                category: None,
                attached_skills: BTreeSet::new(),
                annotations: Vec::new(),
                disabled_hooks: BTreeSet::new(),
            },
        );
        assert!(matches!(allowed, HookVerdict::Continue(_)));

        let denied_outside = run_hook_chain(
            &hooks,
            HookInvocation {
                agent: AgentKind::Prometheus,
                resolved_model: ModelId::new("anthropic/claude-opus-5-5").expect("valid"),
                tool_name: Some("write".to_string()),
                target_path: Some("docs/design.md".to_string()),
                file_content: Some("<plan>waves</plan>".to_string()),
                tool_output: None,
                max_output_chars: 100,
                prompt_text: String::new(),
                read_files: BTreeSet::new(),
                existing_files: BTreeSet::new(),
                stop_requested: false,
                category: None,
                attached_skills: BTreeSet::new(),
                annotations: Vec::new(),
                disabled_hooks: BTreeSet::new(),
            },
        );
        assert!(matches!(denied_outside, HookVerdict::Deny(_)));

        let denied_write_unread = run_hook_chain(
            &hooks,
            HookInvocation {
                agent: AgentKind::Sisyphus,
                resolved_model: ModelId::new("anthropic/claude-opus-5-5").expect("valid"),
                tool_name: Some("write".to_string()),
                target_path: Some("src/lib.rs".to_string()),
                file_content: Some("new".to_string()),
                tool_output: None,
                max_output_chars: 100,
                prompt_text: String::new(),
                read_files: BTreeSet::new(),
                existing_files: BTreeSet::from(["src/lib.rs".to_string()]),
                stop_requested: false,
                category: None,
                attached_skills: BTreeSet::new(),
                annotations: Vec::new(),
                disabled_hooks: BTreeSet::new(),
            },
        );
        assert!(matches!(denied_write_unread, HookVerdict::Deny(_)));
    }

    #[test]
    fn test_19_concurrency_pool_3_tier_and_settled_flag_handoff() {
        let mut pool = ConcurrencyPool::new(ConcurrencyConfig {
            default_concurrency: Some(5),
            provider_concurrency: BTreeMap::from([("openai".to_string(), 2)]),
            model_concurrency: BTreeMap::from([("openai/gpt-6.2-astra".to_string(), 1)]),
        });
        assert_eq!(
            pool.limit_and_key("openai/gpt-6.2-astra"),
            ("openai/gpt-6.2-astra".to_string(), 1)
        );
        assert_eq!(
            pool.limit_and_key("openai/gpt-6.2-sol"),
            ("openai".to_string(), 2)
        );
        assert_eq!(
            pool.limit_and_key("anthropic/claude-opus-5-5"),
            ("anthropic/claude-opus-5-5".to_string(), 5)
        );

        assert_eq!(
            pool.acquire("openai/gpt-6.2-astra", "t1"),
            AcquireOutcome::AcquiredNow {
                key: "openai/gpt-6.2-astra".to_string()
            }
        );
        assert!(matches!(
            pool.acquire("openai/gpt-6.2-astra", "t2"),
            AcquireOutcome::Queued { .. }
        ));
        assert!(matches!(
            pool.acquire("openai/gpt-6.2-astra", "t3"),
            AcquireOutcome::Queued { .. }
        ));

        assert!(pool.cancel_waiter("openai/gpt-6.2-astra", "t2"));
        assert!(!pool.cancel_waiter("openai/gpt-6.2-astra", "t2"));

        // Giải phóng t1 phải bàn giao thẳng sang t3 và giữ active_count = 1
        assert_eq!(pool.release("openai/gpt-6.2-astra"), Some("t3".to_string()));
        assert_eq!(pool.active_count("openai/gpt-6.2-astra"), 1);
        assert_eq!(pool.waiting_len("openai/gpt-6.2-astra"), 0);
        assert_eq!(pool.release("openai/gpt-6.2-astra"), None);
        assert_eq!(pool.active_count("openai/gpt-6.2-astra"), 0);
    }

    #[test]
    fn test_20_prompt_async_gate_collapses_simultaneous_events_and_rolls_back() {
        let mut gate = PromptGateState::new();
        gate.begin_optimistic_loop("s1", 3);
        gate.mark_tool_pending("s1");

        // Khi tool đang chờ, cổng từ chối và rollback optimistic loop state
        let (busy_out, busy_eff) = gate.try_dispatch(
            PromptDispatchRequest {
                session_id: "s1".to_string(),
                source: "idle".to_string(),
                prompt_body: "next".to_string(),
                is_continuation: true,
                post_dispatch_hold_ms: 2_000,
                semantic_dedupe_hold_ms: 15_000,
            },
            1_000,
        );
        assert_eq!(busy_out, DispatchOutcome::SkippedSessionBusy);
        assert_eq!(gate.optimistic_iteration("s1"), None);
        assert!(
            busy_eff
                .iter()
                .any(|e| matches!(e, GateEffect::RollbackOptimisticLoop { .. }))
        );

        // Sau khi công cụ xong, 3 sự kiện cạnh tranh đồng thời gộp thành <= 1 dispatch
        gate.clear_tool_pending("s1");
        let (outcomes, effects) = gate.dispatch_concurrent_wave(
            vec![
                PromptDispatchRequest {
                    session_id: "s1".to_string(),
                    source: "task-completed".to_string(),
                    prompt_body: "go".to_string(),
                    is_continuation: false,
                    post_dispatch_hold_ms: 2_000,
                    semantic_dedupe_hold_ms: 15_000,
                },
                PromptDispatchRequest {
                    session_id: "s1".to_string(),
                    source: "session-idle".to_string(),
                    prompt_body: "go".to_string(),
                    is_continuation: false,
                    post_dispatch_hold_ms: 2_000,
                    semantic_dedupe_hold_ms: 15_000,
                },
                PromptDispatchRequest {
                    session_id: "s1".to_string(),
                    source: "session-error".to_string(),
                    prompt_body: "go".to_string(),
                    is_continuation: false,
                    post_dispatch_hold_ms: 2_000,
                    semantic_dedupe_hold_ms: 15_000,
                },
            ],
            2_000,
        );
        assert!(matches!(outcomes[0], DispatchOutcome::Dispatched { .. }));
        assert!(matches!(
            outcomes[1],
            DispatchOutcome::SkippedReserved { .. }
        ));
        assert!(matches!(
            outcomes[2],
            DispatchOutcome::SkippedReserved { .. }
        ));
        assert_eq!(
            effects
                .iter()
                .filter(|e| matches!(e, GateEffect::DispatchPrompt { .. }))
                .count(),
            1
        );

        // Sau khi hết post_dispatch_hold_ms (tại 4_500ms), semantic_dedupe_hold_ms (15_000ms) vẫn chặn lặp!
        let (dedupe_out, _) = gate.try_dispatch(
            PromptDispatchRequest {
                session_id: "s1".to_string(),
                source: "retry".to_string(),
                prompt_body: "go".to_string(),
                is_continuation: false,
                post_dispatch_hold_ms: 2_000,
                semantic_dedupe_hold_ms: 15_000,
            },
            4_500,
        );
        assert!(matches!(
            dedupe_out,
            DispatchOutcome::SkippedSemanticDedupe { .. }
        ));
    }

    #[test]
    fn test_21_background_circuit_breaker_trips_at_exact_20th_call() {
        let mut state = BgState::new(ConcurrencyConfig::default());
        let (s, _) = step_background(
            state,
            BgEvent::SpawnTask {
                task_id: "t-loop".to_string(),
                parent_session_id: "parent".to_string(),
                model: ModelId::new("openai/gpt-6-luna-fast").expect("valid"),
                fallback_chain: Vec::new(),
                spawn_depth: 1,
                now_ms: 100,
            },
        );
        state = s;
        let args = BTreeMap::from([("file".to_string(), "a.rs".to_string())]);
        for i in 1..=19 {
            let (next, eff) = step_background(
                state,
                BgEvent::ObserveToolCall {
                    task_id: "t-loop".to_string(),
                    tool: "grep".to_string(),
                    args: args.clone(),
                    now_ms: 100 + i,
                },
            );
            state = next;
            assert!(eff.is_empty(), "call {i} must not trip circuit breaker");
        }
        let (final_s, eff20) = step_background(
            state,
            BgEvent::ObserveToolCall {
                task_id: "t-loop".to_string(),
                tool: "grep".to_string(),
                args,
                now_ms: 120,
            },
        );
        assert_eq!(final_s.tasks["t-loop"].status, BgTaskStatus::Interrupt);
        assert!(matches!(
            eff20.first(),
            Some(BgEffect::AbortDoomLoop {
                reason: LoopTripReason::ConsecutiveIdenticalCalls { count: 20, .. },
                ..
            })
        ));
    }

    #[test]
    fn test_22_background_stale_timeout_and_max_depth_guard() {
        let state = BgState::new(ConcurrencyConfig::default());
        let (state, eff_deep) = step_background(
            state,
            BgEvent::SpawnTask {
                task_id: "too-deep".to_string(),
                parent_session_id: "p".to_string(),
                model: ModelId::new("openai/gpt-6-luna-fast").expect("valid"),
                fallback_chain: Vec::new(),
                spawn_depth: 4,
                now_ms: 0,
            },
        );
        assert!(matches!(
            eff_deep.as_slice(),
            [BgEffect::RejectedMaxDepth { depth: 4, .. }]
        ));

        let (state, _) = step_background(
            state,
            BgEvent::SpawnTask {
                task_id: "hang".to_string(),
                parent_session_id: "p".to_string(),
                model: ModelId::new("openai/gpt-6-luna-fast").expect("valid"),
                fallback_chain: Vec::new(),
                spawn_depth: 1,
                now_ms: 1_000,
            },
        );
        let (state, stale_eff) = step_background(
            state,
            BgEvent::PollStale {
                now_ms: 1_000 + DEFAULT_STALE_TIMEOUT_MS,
            },
        );
        assert_eq!(state.tasks["hang"].status, BgTaskStatus::Error);
        assert!(
            stale_eff
                .iter()
                .any(|e| matches!(e, BgEffect::StaleTimedOut { .. }))
        );
    }

    #[test]
    fn test_23_plan_work_typestate_and_boulder_stale_demotion() {
        let draft = PlanWork::<Draft>::new(
            "p1",
            vec![PlanTaskItem {
                id: "1".to_string(),
                wave: 1,
                category: CategoryKind::Quick,
                title: "t".to_string(),
                completed: false,
            }],
        );
        let bad = draft.clone().approve_with_momus(MomusReview {
            has_dependency_graph: true,
            has_parallel_waves: false,
            has_qa_criteria: true,
            reviewer_notes: "missing waves".to_string(),
        });
        assert!(matches!(bad, Err(PlanError::MomusRejected(_))));

        let mut exec = draft
            .approve_with_momus(MomusReview {
                has_dependency_graph: true,
                has_parallel_waves: true,
                has_qa_criteria: true,
                reviewer_notes: "ok".to_string(),
            })
            .expect("ok")
            .start_boulder("w1", 10);
        assert!(matches!(
            exec.clone().finalize(true, 20),
            Err(PlanError::IncompleteTasks(1))
        ));
        exec.complete_task("1").expect("done");
        assert!(matches!(
            exec.clone().finalize(false, 20),
            Err(PlanError::MissingFinalWaveApproval)
        ));
        let done = exec.finalize(true, 20).expect("complete");
        assert_eq!(done.completed_at_ms, Some(20));

        let mut boulder = BoulderState {
            active_work_id: Some("w1".to_string()),
            works: BTreeMap::from([(
                "w1".to_string(),
                BoulderWorkState {
                    work_id: "w1".to_string(),
                    plan_name: "p1".to_string(),
                    status: BoulderWorkStatus::Active,
                    started_at_ms: 0,
                    updated_at_ms: 1_000,
                    stale_since_ms: None,
                    checklist_total: 1,
                    checklist_completed: 0,
                },
            )]),
        };
        let demoted = boulder.reconcile_stale_works(10_000, 5_000);
        assert_eq!(demoted, vec!["w1".to_string()]);
        assert_eq!(boulder.works["w1"].status, BoulderWorkStatus::Paused);
        assert_eq!(boulder.works["w1"].stale_since_ms, Some(10_000));
    }

    #[test]
    fn test_24_ralph_goal_oracle_gate_stagnation_and_stop_guard() {
        let base = GoalLoopState {
            session_id: "s".to_string(),
            objective: "ship".to_string(),
            active: true,
            status: GoalStatus::Active,
            iteration: 1,
            max_iterations: 4,
            completion_promise: "DONE".to_string(),
            stagnation_count: 0,
            max_stagnation: 2,
            oracle_verdict: OracleVerdict::Pending,
            stop_continuation: false,
            strategy: LoopStrategy::Reset,
            tokens_used: 0,
            time_used_seconds: 0,
        };
        // Promise có mặt nhưng Oracle chưa xác minh -> yêu cầu Oracle verification
        let (s1, eff1) = step_ralph_goal(
            base.clone(),
            LoopEvent::SessionIdle {
                assistant_text: "<promise>DONE</promise>".to_string(),
                oracle_tool_output: None,
                made_progress: true,
                tokens_delta: 100,
                elapsed_seconds: 1,
            },
        );
        assert_eq!(s1.status, GoalStatus::Active);
        assert!(matches!(
            eff1.as_slice(),
            [LoopEffect::RequestOracleVerification { .. }]
        ));

        let (s2, eff2) = step_ralph_goal(
            s1,
            LoopEvent::OracleRejected {
                reason: "tests failing".to_string(),
            },
        );
        assert_eq!(s2.iteration, 2);
        assert!(matches!(
            eff2.as_slice(),
            [LoopEffect::InjectContinuation { .. }]
        ));

        let (s3, eff3) = step_ralph_goal(s2, LoopEvent::OracleVerified);
        assert_eq!(s3.status, GoalStatus::Complete);
        assert!(matches!(eff3.as_slice(), [LoopEffect::MarkComplete { .. }]));

        // Stagnation sau 2 lượt không tiến triển
        let (st1, _) = step_ralph_goal(
            base.clone(),
            LoopEvent::SessionIdle {
                assistant_text: "stuck".to_string(),
                oracle_tool_output: None,
                made_progress: false,
                tokens_delta: 50,
                elapsed_seconds: 1,
            },
        );
        let (st2, eff_stag) = step_ralph_goal(
            st1,
            LoopEvent::SessionIdle {
                assistant_text: "still stuck".to_string(),
                oracle_tool_output: None,
                made_progress: false,
                tokens_delta: 50,
                elapsed_seconds: 1,
            },
        );
        assert_eq!(st2.status, GoalStatus::Paused);
        assert!(matches!(
            eff_stag.as_slice(),
            [LoopEffect::HaltStagnation {
                stagnation_count: 2,
                ..
            }]
        ));

        // UserAbort kích hoạt StopContinuationGuard
        let (aborted, eff_abort) = step_ralph_goal(base, LoopEvent::UserAbort);
        assert!(aborted.stop_continuation);
        assert!(matches!(
            eff_abort.as_slice(),
            [LoopEffect::HaltStopGuard { .. }]
        ));
    }

    #[test]
    fn test_25_wal_dag_crash_replay_idempotence_and_skip_cascade() {
        let nodes = vec![
            DagNode {
                id: "A".to_string(),
                category: CategoryKind::Quick,
                skill: "s".to_string(),
                wave: 1,
                depends_on: BTreeSet::new(),
                state: DagNodeState::Pending,
                output: None,
            },
            DagNode {
                id: "B".to_string(),
                category: CategoryKind::Quick,
                skill: "s".to_string(),
                wave: 2,
                depends_on: BTreeSet::from(["A".to_string()]),
                state: DagNodeState::Pending,
                output: None,
            },
            DagNode {
                id: "C".to_string(),
                category: CategoryKind::Quick,
                skill: "s".to_string(),
                wave: 3,
                depends_on: BTreeSet::from(["B".to_string()]),
                state: DagNodeState::Pending,
                output: None,
            },
        ];
        let wal = vec![
            WalEntry {
                seq: 1,
                at_ms: 1,
                kind: WalEventKind::RunStarted,
            },
            WalEntry {
                seq: 2,
                at_ms: 2,
                kind: WalEventKind::NodeCompleted {
                    node_id: "A".to_string(),
                    output: "first".to_string(),
                },
            },
            // Duplicate transition với seq thấp hơn/lặp lại bị bỏ qua an toàn
            WalEntry {
                seq: 2,
                at_ms: 3,
                kind: WalEventKind::NodeCompleted {
                    node_id: "A".to_string(),
                    output: "second".to_string(),
                },
            },
        ];
        let cp = replay_wal(nodes.clone(), &wal);
        assert_eq!(cp.nodes["A"].output.as_deref(), Some("first"));
        assert_eq!(admit_ready_frontier(&cp, 10), vec!["B".to_string()]);

        let fail_wal = vec![
            WalEntry {
                seq: 1,
                at_ms: 1,
                kind: WalEventKind::RunStarted,
            },
            WalEntry {
                seq: 2,
                at_ms: 2,
                kind: WalEventKind::NodeFailed {
                    node_id: "A".to_string(),
                    error: "boom".to_string(),
                },
            },
        ];
        let cp_fail = replay_wal(nodes, &fail_wal);
        assert_eq!(cascade_skipped_dependents(&cp_fail), vec!["B", "C"]);
    }

    #[test]
    fn test_26_ast_grep_repeated_metavar_constraint_and_multi_metavar() {
        let code = "let a = add(x, x); let b = add(x, y); fn call(p1, p2, p3);";
        let same_hits = ast_grep_search(code, "add($V, $V)").expect("ok");
        assert_eq!(same_hits.len(), 1);
        assert_eq!(same_hits[0].matched_text, "add(x, x)");
        assert_eq!(same_hits[0].captures["V"], "x");

        let rewritten = ast_grep_rewrite(code, "call($$$ARGS)", "invoke($$$ARGS)").expect("ok");
        assert!(rewritten.contains("invoke(p1, p2, p3)"));
    }

    #[test]
    fn test_27_lsp_workspace_navigation_and_collision_safe_rename() {
        let files = BTreeMap::from([(
            "main.rs".to_string(),
            "fn helper() {}\nfn existing() {}\nfn run() { helper(); }\n".to_string(),
        )]);
        let mut ws = LspWorkspace::from_files(files);
        assert_eq!(ws.lsp_symbols("main.rs").len(), 3);
        let def = ws.lsp_goto_definition("main.rs", 3, 12).expect("def");
        assert_eq!(def.line, 1);
        assert_eq!(
            ws.lsp_find_references("main.rs", 1, 3).expect("refs").len(),
            2
        );
        assert_eq!(
            ws.lsp_rename("main.rs", 1, 3, "existing"),
            Err(LspError::NameCollision("existing".to_string()))
        );
        let count = ws
            .lsp_rename("main.rs", 1, 3, "renamed_helper")
            .expect("ok");
        assert_eq!(count, 2);
        assert!(ws.files["main.rs"].contains("renamed_helper();"));
    }

    #[test]
    fn test_28_e2e_determinism_across_independent_hosts() {
        let mut h1 = MockOmoHost::standard();
        let mut h2 = MockOmoHost::standard();
        let r1 = h1.run_end_to_end_demo();
        let r2 = h2.run_end_to_end_demo();
        assert_eq!(r1, r2);
        assert_eq!(r1.fingerprint_hex(), r2.fingerprint_hex());
        assert_eq!(r1.concurrent_wake_dispatches, 1);
        assert_eq!(r1.doom_loop_tripped_at, 20);
        assert!(r1.final_plan_completed);
    }

    #[test]
    fn test_29_config_zero_concurrency_maps_to_unlimited() {
        let mut pool = ConcurrencyPool::new(ConcurrencyConfig {
            default_concurrency: Some(0),
            provider_concurrency: BTreeMap::new(),
            model_concurrency: BTreeMap::new(),
        });
        assert_eq!(pool.limit_and_key("openai/x").1, usize::MAX);
        for i in 0..12 {
            assert!(matches!(
                pool.acquire("openai/x", &format!("t{i}")),
                AcquireOutcome::AcquiredNow { .. }
            ));
        }
    }

    #[test]
    fn test_30_model_id_validation_rejects_missing_provider() {
        assert!(matches!(
            ModelId::new("gpt-6.2-sol"),
            Err(RoutingError::InvalidModelId(_))
        ));
        assert!(matches!(
            ModelId::new("openai/"),
            Err(RoutingError::InvalidModelId(_))
        ));
        assert!(matches!(
            ModelId::new("/model"),
            Err(RoutingError::InvalidModelId(_))
        ));
        let ok = ModelId::new(" openai/gpt-6.2-sol ").expect("valid");
        assert_eq!(ok.provider(), "openai");
        assert_eq!(ok.model_name(), "gpt-6.2-sol");
        assert!(ok.is_gpt_family());
    }

    #[test]
    fn test_31_hashline_parse_line_ref_normalizes_diff_and_context_prefixes() {
        let r1 = parse_line_ref(">>> 12#ZK|let x = 1;").expect("valid");
        let r2 = parse_line_ref("+ 12#ZK").expect("valid");
        assert_eq!(r1, r2);
        assert_eq!(r1.line, 12);
        assert_eq!(r1.hash, "ZK");
        assert!(matches!(
            parse_line_ref("0#ZZ"),
            Err(HashlineError::InvalidRef(_))
        ));
        assert!(matches!(
            parse_line_ref("5#AA"),
            Err(HashlineError::InvalidRef(_))
        ));
    }

    #[test]
    fn test_32_hashline_out_of_bounds_and_invalid_range_rejected() {
        let err_oob = apply_hashline_edits(
            "only_one_line",
            &[HashEdit::ReplaceLine {
                pos: "5#ZZ".to_string(),
                lines: vec!["x".to_string()],
            }],
        );
        assert!(matches!(
            err_oob,
            Err(HashlineError::OutOfBounds {
                line: 5,
                total_lines: 1
            })
        ));

        let h1 = compute_line_hash(1, "a");
        let h2 = compute_line_hash(2, "b");
        let err_rev = apply_hashline_edits(
            "a\nb",
            &[HashEdit::ReplaceRange {
                pos: format!("2#{h2}"),
                end: format!("1#{h1}"),
                lines: vec!["c".to_string()],
            }],
        );
        assert!(matches!(
            err_rev,
            Err(HashlineError::InvalidRange { start: 2, end: 1 })
        ));
    }

    #[test]
    fn test_33_disabled_hook_becomes_identity_in_chain() {
        let hooks = default_omo_hooks();
        let res = run_hook_chain(
            &hooks,
            HookInvocation {
                agent: AgentKind::Hephaestus,
                resolved_model: ModelId::new("anthropic/claude-opus-5-5").expect("valid"),
                tool_name: None,
                target_path: None,
                file_content: None,
                tool_output: None,
                max_output_chars: 100,
                prompt_text: String::new(),
                read_files: BTreeSet::new(),
                existing_files: BTreeSet::new(),
                stop_requested: false,
                category: None,
                attached_skills: BTreeSet::new(),
                annotations: Vec::new(),
                disabled_hooks: BTreeSet::from(["no-hephaestus-non-gpt".to_string()]),
            },
        );
        assert!(matches!(res, HookVerdict::Continue(_)));
    }

    #[test]
    fn test_34_plan_format_validator_requires_plan_tags() {
        let hooks = default_omo_hooks();
        let res = run_hook_chain(
            &hooks,
            HookInvocation {
                agent: AgentKind::Prometheus,
                resolved_model: ModelId::new("anthropic/claude-opus-5-5").expect("valid"),
                tool_name: Some("write".to_string()),
                target_path: Some(".omo/plans/p.md".to_string()),
                file_content: Some("missing tags".to_string()),
                tool_output: None,
                max_output_chars: 100,
                prompt_text: String::new(),
                read_files: BTreeSet::new(),
                existing_files: BTreeSet::new(),
                stop_requested: false,
                category: None,
                attached_skills: BTreeSet::new(),
                annotations: Vec::new(),
                disabled_hooks: BTreeSet::new(),
            },
        );
        assert!(matches!(res, HookVerdict::Deny(_)));
    }

    #[test]
    fn test_35_prompt_gate_post_dispatch_hold_expiry_allows_new_prompt() {
        let mut gate = PromptGateState::new();
        let req1 = PromptDispatchRequest {
            session_id: "s".to_string(),
            source: "wake".to_string(),
            prompt_body: "step 1".to_string(),
            is_continuation: false,
            post_dispatch_hold_ms: 1_000,
            semantic_dedupe_hold_ms: 5_000,
        };
        assert!(matches!(
            gate.try_dispatch(req1, 100).0,
            DispatchOutcome::Dispatched { .. }
        ));
        assert!(gate.active_reservation("s").is_some());

        let req2 = PromptDispatchRequest {
            session_id: "s".to_string(),
            source: "wake2".to_string(),
            prompt_body: "step 2".to_string(),
            is_continuation: false,
            post_dispatch_hold_ms: 1_000,
            semantic_dedupe_hold_ms: 5_000,
        };
        assert!(matches!(
            gate.try_dispatch(req2.clone(), 1_200).0,
            DispatchOutcome::Dispatched { .. }
        ));
    }

    #[test]
    fn test_36_background_cancel_pending_waiter_prevents_ghost_execution() {
        let cfg = ConcurrencyConfig {
            default_concurrency: Some(1),
            ..ConcurrencyConfig::default()
        };
        let state = BgState::new(cfg);
        let m = ModelId::new("openai/gpt-6-luna-fast").expect("m");
        let (state, _) = step_background(
            state,
            BgEvent::SpawnTask {
                task_id: "t1".to_string(),
                parent_session_id: "p".to_string(),
                model: m.clone(),
                fallback_chain: Vec::new(),
                spawn_depth: 1,
                now_ms: 0,
            },
        );
        let (state, _) = step_background(
            state,
            BgEvent::SpawnTask {
                task_id: "t2".to_string(),
                parent_session_id: "p".to_string(),
                model: m,
                fallback_chain: Vec::new(),
                spawn_depth: 1,
                now_ms: 1,
            },
        );
        let (state, _) = step_background(
            state,
            BgEvent::CancelTask {
                task_id: "t2".to_string(),
                now_ms: 2,
            },
        );
        let (state, eff) = step_background(
            state,
            BgEvent::TaskSucceeded {
                task_id: "t1".to_string(),
                summary: "ok".to_string(),
                now_ms: 3,
            },
        );
        assert_eq!(state.tasks["t2"].status, BgTaskStatus::Cancelled);
        assert!(
            !eff.iter()
                .any(|e| matches!(e, BgEffect::ExecuteTask { task_id, .. } if task_id == "t2"))
        );
    }

    #[test]
    fn test_37_ralph_goal_respects_max_iterations_limit() {
        let state = GoalLoopState {
            session_id: "s".to_string(),
            objective: "goal".to_string(),
            active: true,
            status: GoalStatus::Active,
            iteration: 2,
            max_iterations: 2,
            completion_promise: "DONE".to_string(),
            stagnation_count: 0,
            max_stagnation: 5,
            oracle_verdict: OracleVerdict::Pending,
            stop_continuation: false,
            strategy: LoopStrategy::Continue,
            tokens_used: 0,
            time_used_seconds: 0,
        };
        let (next, eff) = step_ralph_goal(
            state,
            LoopEvent::SessionIdle {
                assistant_text: "working".to_string(),
                oracle_tool_output: None,
                made_progress: true,
                tokens_delta: 10,
                elapsed_seconds: 1,
            },
        );
        assert_eq!(next.status, GoalStatus::Paused);
        assert!(matches!(
            eff.as_slice(),
            [LoopEffect::HaltMaxIterations { .. }]
        ));
    }

    #[test]
    fn test_38_hashline_format_hash_lines_roundtrip() {
        let src = "fn main() {\n\n}";
        let formatted = format_hash_lines(src);
        let lines: Vec<&str> = formatted.lines().collect();
        assert_eq!(lines.len(), 3);
        assert!(lines[0].starts_with("1#"));
        assert!(lines[1].starts_with("2#"));
        assert!(lines[2].starts_with("3#"));
        assert!(lines[0].ends_with("|fn main() {"));
    }

    #[test]
    fn test_39_category_default_prompts_and_system_default_fallback() {
        let empty = ModelCatalog {
            available_models: BTreeSet::new(),
            connected_providers: Some(BTreeSet::new()),
        };
        let spec = CategoryKind::Quick.default_spec();
        assert!(!spec.prompt_append.is_empty());
        let decision = resolve_model(
            &ModelRequest {
                is_primary: false,
                ui_selected_model: None,
                user_model: None,
                user_fallback_models: Vec::new(),
                category_default_model: None,
                gate: spec.gate,
                fallback_chain: spec.fallback_chain,
                system_default_model: ModelId::new("anthropic/claude-sonnet-5-5").ok(),
            },
            &empty,
        )
        .expect("ungated category falls back to system default");
        assert_eq!(decision.provenance, Provenance::SystemDefault);
    }

    #[test]
    fn test_40_ast_grep_rejects_empty_and_bare_dollar() {
        assert_eq!(ast_grep_search("a", "   "), Err(AstGrepError::EmptyPattern));
        assert!(matches!(
            ast_grep_search("a", "$"),
            Err(AstGrepError::UnsupportedMetaSyntax(_))
        ));
    }

    #[test]
    fn test_41_hook_verdict_kleisli_monad_laws() {
        let f = |x: i32| {
            if x > 0 {
                HookVerdict::Continue(x + 10)
            } else {
                HookVerdict::Deny("non-positive".to_string())
            }
        };
        let g = |x: i32| HookVerdict::ShortCircuit(x * 2);

        // Left identity: Continue(a).bind_same(f) == f(a)
        assert_eq!(HookVerdict::Continue(5).bind_same(f), f(5));
        // Right identity: v.bind_same(Continue) == v
        for v in [
            HookVerdict::Continue(5),
            HookVerdict::ShortCircuit(5),
            HookVerdict::Deny("err".to_string()),
        ] {
            assert_eq!(v.clone().bind_same(HookVerdict::Continue), v);
        }
        // Associativity
        let lhs = HookVerdict::Continue(5).bind_same(f).bind_same(g);
        let rhs = HookVerdict::Continue(5).bind_same(|x| f(x).bind_same(g));
        assert_eq!(lhs, rhs);
    }

    #[test]
    fn test_42_resolve_model_connected_providers_without_model_list() {
        let catalog = ModelCatalog {
            available_models: BTreeSet::new(),
            connected_providers: Some(BTreeSet::from(["anthropic".to_string()])),
        };
        let spec = CategoryKind::Quick.default_spec();
        let decision = resolve_model(
            &ModelRequest {
                is_primary: false,
                ui_selected_model: None,
                user_model: None,
                user_fallback_models: Vec::new(),
                category_default_model: None,
                gate: spec.gate,
                fallback_chain: spec.fallback_chain,
                system_default_model: None,
            },
            &catalog,
        )
        .expect("connected anthropic provider resolves claude-haiku-5-5");
        assert_eq!(decision.model.0, "anthropic/claude-haiku-5-5");
        assert_eq!(decision.provenance, Provenance::ProviderFallback);
    }

    #[test]
    fn test_43_background_task_succeeded_wakes_queued_waiter_fifo() {
        let cfg = ConcurrencyConfig {
            default_concurrency: Some(1),
            ..ConcurrencyConfig::default()
        };
        let state = BgState::new(cfg);
        let m = ModelId::new("openai/gpt-6-luna-fast").expect("m");
        let (state, eff1) = step_background(
            state,
            BgEvent::SpawnTask {
                task_id: "w1".to_string(),
                parent_session_id: "p".to_string(),
                model: m.clone(),
                fallback_chain: Vec::new(),
                spawn_depth: 1,
                now_ms: 0,
            },
        );
        assert!(matches!(eff1.as_slice(), [BgEffect::ExecuteTask { .. }]));
        let (state, eff2) = step_background(
            state,
            BgEvent::SpawnTask {
                task_id: "w2".to_string(),
                parent_session_id: "p".to_string(),
                model: m,
                fallback_chain: Vec::new(),
                spawn_depth: 1,
                now_ms: 1,
            },
        );
        assert!(matches!(eff2.as_slice(), [BgEffect::QueuedForSlot { .. }]));
        assert_eq!(state.tasks["w2"].status, BgTaskStatus::Pending);

        let (state, eff_done) = step_background(
            state,
            BgEvent::TaskSucceeded {
                task_id: "w1".to_string(),
                summary: "done".to_string(),
                now_ms: 2,
            },
        );
        assert_eq!(state.tasks["w2"].status, BgTaskStatus::Running);
        assert!(
            eff_done
                .iter()
                .any(|e| matches!(e, BgEffect::ExecuteTask { task_id, .. } if task_id == "w2"))
        );
    }

    #[test]
    fn test_44_lsp_rename_error_paths() {
        let mut ws = LspWorkspace::from_files(BTreeMap::from([(
            "x.rs".to_string(),
            "fn alpha() {}\n".to_string(),
        )]));
        assert_eq!(
            ws.lsp_goto_definition("x.rs", 9, 0),
            Err(LspError::SymbolNotFound)
        );
        assert_eq!(
            ws.lsp_rename("x.rs", 1, 3, "bad-name"),
            Err(LspError::InvalidNewName("bad-name".to_string()))
        );
    }
}
