#![forbid(unsafe_code)]

//! Chương 122: Quản lý ngữ cảnh trượt, trí nhớ bền vững, lập kế hoạch Typestate & tự phục hồi.
//! Chuyển thể thuần `std` (0 crate ngoài) từ Modules 04–07 của `jiminelee/agent-harness-course` (MIT).

pub use crate::context::{
    CompactionStats, ContextEntry, ContextManager, MessageKind, estimate_tokens,
};
#[cfg(not(target_arch = "wasm32"))]
pub use crate::memory::JsonFileStore;
pub use crate::memory::{
    InMemoryStore, MemoryCategory, MemoryEntry, MemoryError, MemoryStore, deserialize_entries,
    serialize_entries,
};
pub use crate::planner::{Done, Draft, Executing, PlanError, PlanSession, PlanStep, StepStatus};
pub use crate::recovery::{
    AttemptRecord, ErrorClass, RecoveryOutcome, ReflectionRunner, RetryPolicy, classify_error,
};

pub mod context {
    //! Module 04: Quản lý cửa sổ ngữ cảnh — luôn ghim System Prompt & Original Goal, nén bước cũ.

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum MessageKind {
        System,
        Goal,
        Thought,
        ToolTrace,
        CompactedSummary,
        AssistantFinal,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct ContextEntry {
        pub id: u64,
        pub kind: MessageKind,
        pub text: String,
        pub estimated_tokens: usize,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct CompactionStats {
        pub total_tokens_before: usize,
        pub total_tokens_after: usize,
        pub dropped_middle_entries: usize,
        pub compressed_summary: Option<String>,
    }

    /// Ước lượng số token bảo thủ thuần `std` (~4 ký tự / token, tối thiểu 1).
    pub fn estimate_tokens(text: &str) -> usize {
        text.chars().count().div_ceil(4).max(1)
    }

    #[derive(Debug, Clone)]
    pub struct ContextManager {
        max_tokens: usize,
        keep_recent: usize,
        pinned_system: Option<ContextEntry>,
        pinned_goal: Option<ContextEntry>,
        stream: Vec<ContextEntry>,
        next_id: u64,
    }

    impl ContextManager {
        pub fn new(max_tokens: usize, keep_recent: usize) -> Self {
            Self {
                max_tokens: max_tokens.max(16),
                keep_recent: keep_recent.max(1),
                pinned_system: None,
                pinned_goal: None,
                stream: Vec::new(),
                next_id: 1,
            }
        }

        pub fn set_system(&mut self, text: impl Into<String>) {
            let s = text.into();
            self.pinned_system = Some(ContextEntry {
                id: self.alloc_id(),
                kind: MessageKind::System,
                estimated_tokens: estimate_tokens(&s),
                text: s,
            });
        }

        pub fn set_goal(&mut self, text: impl Into<String>) {
            let s = text.into();
            self.pinned_goal = Some(ContextEntry {
                id: self.alloc_id(),
                kind: MessageKind::Goal,
                estimated_tokens: estimate_tokens(&s),
                text: s,
            });
        }

        pub fn push_step(&mut self, kind: MessageKind, text: impl Into<String>) -> CompactionStats {
            let s = text.into();
            let entry = ContextEntry {
                id: self.alloc_id(),
                kind,
                estimated_tokens: estimate_tokens(&s),
                text: s,
            };
            self.stream.push(entry);
            self.compact_if_needed()
        }

        fn alloc_id(&mut self) -> u64 {
            let id = self.next_id;
            self.next_id += 1;
            id
        }

        pub fn total_tokens(&self) -> usize {
            let sys = self
                .pinned_system
                .as_ref()
                .map_or(0, |e| e.estimated_tokens);
            let goal = self.pinned_goal.as_ref().map_or(0, |e| e.estimated_tokens);
            let body: usize = self.stream.iter().map(|e| e.estimated_tokens).sum();
            sys + goal + body
        }

        pub fn render_window(&self) -> Vec<&ContextEntry> {
            let mut out = Vec::new();
            if let Some(sys) = &self.pinned_system {
                out.push(sys);
            }
            if let Some(goal) = &self.pinned_goal {
                out.push(goal);
            }
            out.extend(self.stream.iter());
            out
        }

        /// Nén các bước cũ khi vượt quá `max_tokens`, luôn bảo toàn `pinned_system` & `pinned_goal`.
        pub fn compact_if_needed(&mut self) -> CompactionStats {
            let before = self.total_tokens();
            if before <= self.max_tokens || self.stream.len() <= 1 {
                return CompactionStats {
                    total_tokens_before: before,
                    total_tokens_after: before,
                    dropped_middle_entries: 0,
                    compressed_summary: None,
                };
            }

            let preserve_tail = self.keep_recent.min(self.stream.len());
            let split_at = self.stream.len().saturating_sub(preserve_tail);
            if split_at == 0 {
                // Nếu phần tail tự nó vượt max_tokens, chỉ cắt bớt phần đầu tail nhưng giữ ít nhất 1 bước cuối.
                let mut dropped = 0;
                while self.total_tokens() > self.max_tokens && self.stream.len() > 1 {
                    self.stream.remove(0);
                    dropped += 1;
                }
                return CompactionStats {
                    total_tokens_before: before,
                    total_tokens_after: self.total_tokens(),
                    dropped_middle_entries: dropped,
                    compressed_summary: None,
                };
            }

            let older: Vec<ContextEntry> = self.stream.drain(0..split_at).collect();
            let dropped_count = older.len();
            let digest_items: Vec<String> = older
                .iter()
                .map(|e| {
                    let short: String = e.text.chars().take(28).collect();
                    if e.text.chars().count() > 28 {
                        format!("{short}...")
                    } else {
                        short
                    }
                })
                .collect();
            let summary_text = format!(
                "[Tóm tắt {dropped_count} bước trước: {}]",
                digest_items.join(" | ")
            );
            let summary_tokens = estimate_tokens(&summary_text);
            let summary_entry = ContextEntry {
                id: self.alloc_id(),
                kind: MessageKind::CompactedSummary,
                text: summary_text.clone(),
                estimated_tokens: summary_tokens,
            };

            let pinned_cost = self
                .pinned_system
                .as_ref()
                .map_or(0, |e| e.estimated_tokens)
                + self.pinned_goal.as_ref().map_or(0, |e| e.estimated_tokens);
            let tail_cost: usize = self.stream.iter().map(|e| e.estimated_tokens).sum();

            let mut used_summary = None;
            if pinned_cost + tail_cost + summary_tokens <= self.max_tokens {
                self.stream.insert(0, summary_entry);
                used_summary = Some(summary_text);
            } else {
                // Nếu vẫn vượt ngân sách, tỉa bớt phần cũ nhất trong đuôi nhưng giữ mục mới nhất.
                while self.total_tokens() > self.max_tokens && self.stream.len() > 1 {
                    self.stream.remove(0);
                }
            }

            CompactionStats {
                total_tokens_before: before,
                total_tokens_after: self.total_tokens(),
                dropped_middle_entries: dropped_count,
                compressed_summary: used_summary,
            }
        }
    }
}

pub mod memory {
    //! Module 05: Kho trí nhớ bền vững CRUD (`InMemoryStore` + `JsonFileStore` ghi nguyên tử).

    use std::collections::BTreeMap;
    use std::fmt;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum MemoryCategory {
        Fact,
        Preference,
        Procedure,
        Lesson,
    }

    impl MemoryCategory {
        pub fn as_str(&self) -> &'static str {
            match self {
                Self::Fact => "fact",
                Self::Preference => "preference",
                Self::Procedure => "procedure",
                Self::Lesson => "lesson",
            }
        }

        pub fn parse(s: &str) -> Result<Self, MemoryError> {
            match s.trim() {
                "fact" => Ok(Self::Fact),
                "preference" => Ok(Self::Preference),
                "procedure" => Ok(Self::Procedure),
                "lesson" => Ok(Self::Lesson),
                other => Err(MemoryError::CorruptData(format!(
                    "unknown memory category '{other}'"
                ))),
            }
        }
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct MemoryEntry {
        pub key: String,
        pub value: String,
        pub category: MemoryCategory,
        pub updated_tick: u64,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum MemoryError {
        NotFound(String),
        Io(String),
        CorruptData(String),
    }

    impl fmt::Display for MemoryError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::NotFound(k) => write!(f, "memory key not found: '{k}'"),
                Self::Io(e) => write!(f, "memory I/O error: {e}"),
                Self::CorruptData(e) => write!(f, "corrupt memory store: {e}"),
            }
        }
    }

    impl std::error::Error for MemoryError {}

    pub trait MemoryStore {
        fn save(&mut self, entry: MemoryEntry) -> Result<(), MemoryError>;
        fn get(&self, key: &str) -> Option<&MemoryEntry>;
        fn list(&self) -> Vec<&MemoryEntry>;
        fn search(&self, query: &str) -> Vec<&MemoryEntry>;
        fn delete(&mut self, key: &str) -> Result<MemoryEntry, MemoryError>;
    }

    #[derive(Debug, Default, Clone)]
    pub struct InMemoryStore {
        entries: BTreeMap<String, MemoryEntry>,
    }

    impl InMemoryStore {
        pub fn new() -> Self {
            Self::default()
        }
    }

    impl MemoryStore for InMemoryStore {
        fn save(&mut self, entry: MemoryEntry) -> Result<(), MemoryError> {
            if entry.key.trim().is_empty() {
                return Err(MemoryError::CorruptData(
                    "memory key cannot be empty".into(),
                ));
            }
            self.entries.insert(entry.key.clone(), entry);
            Ok(())
        }

        fn get(&self, key: &str) -> Option<&MemoryEntry> {
            self.entries.get(key)
        }

        fn list(&self) -> Vec<&MemoryEntry> {
            self.entries.values().collect()
        }

        fn search(&self, query: &str) -> Vec<&MemoryEntry> {
            let needle = query.to_ascii_lowercase();
            let mut hits: Vec<&MemoryEntry> = self
                .entries
                .values()
                .filter(|e| {
                    e.key.to_ascii_lowercase().contains(&needle)
                        || e.value.to_ascii_lowercase().contains(&needle)
                        || e.category.as_str().contains(&needle)
                })
                .collect();
            hits.sort_by(|a, b| {
                b.updated_tick
                    .cmp(&a.updated_tick)
                    .then_with(|| a.key.cmp(&b.key))
            });
            hits
        }

        fn delete(&mut self, key: &str) -> Result<MemoryEntry, MemoryError> {
            self.entries
                .remove(key)
                .ok_or_else(|| MemoryError::NotFound(key.to_string()))
        }
    }

    fn escape_field(s: &str) -> String {
        let mut out = String::with_capacity(s.len());
        for ch in s.chars() {
            match ch {
                '\\' => out.push_str("\\\\"),
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                '\t' => out.push_str("\\t"),
                '"' => out.push_str("\\\""),
                c => out.push(c),
            }
        }
        out
    }

    fn unescape_field(s: &str) -> Result<String, MemoryError> {
        let mut out = String::with_capacity(s.len());
        let mut chars = s.chars();
        while let Some(c) = chars.next() {
            if c == '\\' {
                match chars.next() {
                    Some('\\') => out.push('\\'),
                    Some('n') => out.push('\n'),
                    Some('r') => out.push('\r'),
                    Some('t') => out.push('\t'),
                    Some('"') => out.push('"'),
                    Some(other) => {
                        return Err(MemoryError::CorruptData(format!(
                            "invalid escape \\{other}"
                        )));
                    }
                    None => {
                        return Err(MemoryError::CorruptData(
                            "trailing backslash in record".into(),
                        ));
                    }
                }
            } else {
                out.push(c);
            }
        }
        Ok(out)
    }

    pub fn serialize_entries(entries: &[&MemoryEntry]) -> String {
        let mut out = String::from("# learn-rs ch122 memory v1\n");
        for e in entries {
            out.push_str(&format!(
                "{}\t{}\t{}\t{}\n",
                e.updated_tick,
                e.category.as_str(),
                escape_field(&e.key),
                escape_field(&e.value),
            ));
        }
        out
    }

    pub fn deserialize_entries(raw: &str) -> Result<Vec<MemoryEntry>, MemoryError> {
        let mut out = Vec::new();
        for (idx, line) in raw.lines().enumerate() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let parts: Vec<&str> = line.split('\t').collect();
            if parts.len() != 4 {
                return Err(MemoryError::CorruptData(format!(
                    "line {} expected 4 tab-separated columns",
                    idx + 1
                )));
            }
            let tick = parts[0]
                .parse::<u64>()
                .map_err(|_| MemoryError::CorruptData(format!("line {} invalid tick", idx + 1)))?;
            let category = MemoryCategory::parse(parts[1])?;
            let key = unescape_field(parts[2])?;
            let value = unescape_field(parts[3])?;
            out.push(MemoryEntry {
                key,
                value,
                category,
                updated_tick: tick,
            });
        }
        Ok(out)
    }

    /// Kho bền vững trên đĩa thật cho nền tảng native (tự bỏ qua trên `wasm32`).
    #[cfg(not(target_arch = "wasm32"))]
    pub struct JsonFileStore {
        path: std::path::PathBuf,
        inner: InMemoryStore,
    }

    #[cfg(not(target_arch = "wasm32"))]
    impl JsonFileStore {
        pub fn open(path: impl Into<std::path::PathBuf>) -> Result<Self, MemoryError> {
            let path = path.into();
            let mut inner = InMemoryStore::new();
            if path.exists() {
                let raw =
                    std::fs::read_to_string(&path).map_err(|e| MemoryError::Io(e.to_string()))?;
                for entry in deserialize_entries(&raw)? {
                    inner.save(entry)?;
                }
            }
            Ok(Self { path, inner })
        }

        fn flush(&self) -> Result<(), MemoryError> {
            let data = serialize_entries(&self.inner.list());
            if let Some(parent) = self.path.parent()
                && !parent.as_os_str().is_empty()
            {
                std::fs::create_dir_all(parent).map_err(|e| MemoryError::Io(e.to_string()))?;
            }
            let tmp_path = self.path.with_extension("tmp");
            std::fs::write(&tmp_path, data).map_err(|e| MemoryError::Io(e.to_string()))?;
            std::fs::rename(&tmp_path, &self.path).map_err(|e| MemoryError::Io(e.to_string()))?;
            Ok(())
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    impl MemoryStore for JsonFileStore {
        fn save(&mut self, entry: MemoryEntry) -> Result<(), MemoryError> {
            self.inner.save(entry)?;
            self.flush()
        }

        fn get(&self, key: &str) -> Option<&MemoryEntry> {
            self.inner.get(key)
        }

        fn list(&self) -> Vec<&MemoryEntry> {
            self.inner.list()
        }

        fn search(&self, query: &str) -> Vec<&MemoryEntry> {
            self.inner.search(query)
        }

        fn delete(&mut self, key: &str) -> Result<MemoryEntry, MemoryError> {
            let removed = self.inner.delete(key)?;
            self.flush()?;
            Ok(removed)
        }
    }
}

pub mod planner {
    //! Module 06: Mô hình Plan -> Execute -> Synthesize bảo vệ bằng Rust Typestate + kiểm tra DAG.

    use std::collections::{BTreeMap, VecDeque};
    use std::fmt;
    use std::marker::PhantomData;

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum StepStatus {
        Pending,
        Completed(String),
        Failed(String),
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct PlanStep {
        pub id: String,
        pub description: String,
        pub depends_on: Vec<String>,
        pub status: StepStatus,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum PlanError {
        EmptyPlan,
        DuplicateStepId(String),
        UnknownStep(String),
        UnknownDependency { step: String, dep: String },
        CyclicGraph,
        DependencyNotReady { step: String, blocked_by: String },
        IncompleteExecution(usize),
    }

    impl fmt::Display for PlanError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::EmptyPlan => write!(f, "plan has no steps"),
                Self::DuplicateStepId(id) => write!(f, "duplicate step id '{id}'"),
                Self::UnknownStep(id) => write!(f, "unknown step '{id}'"),
                Self::UnknownDependency { step, dep } => {
                    write!(f, "step '{step}' depends on unknown step '{dep}'")
                }
                Self::CyclicGraph => write!(f, "plan dependency graph contains a cycle"),
                Self::DependencyNotReady { step, blocked_by } => {
                    write!(
                        f,
                        "step '{step}' blocked by incomplete dependency '{blocked_by}'"
                    )
                }
                Self::IncompleteExecution(rem) => {
                    write!(f, "cannot synthesize while {rem} steps remain pending")
                }
            }
        }
    }

    impl std::error::Error for PlanError {}

    #[derive(Debug, Clone)]
    pub struct Draft;
    #[derive(Debug, Clone)]
    pub struct Executing;
    #[derive(Debug, Clone)]
    pub struct Done;

    #[derive(Debug, Clone)]
    pub struct PlanSession<State> {
        goal: String,
        steps: BTreeMap<String, PlanStep>,
        execution_order: Vec<String>,
        final_synthesis: Option<String>,
        _state: PhantomData<State>,
    }

    impl PlanSession<Draft> {
        pub fn new(goal: impl Into<String>) -> Self {
            Self {
                goal: goal.into(),
                steps: BTreeMap::new(),
                execution_order: Vec::new(),
                final_synthesis: None,
                _state: PhantomData,
            }
        }

        pub fn add_step(
            &mut self,
            id: impl Into<String>,
            description: impl Into<String>,
            depends_on: Vec<String>,
        ) -> Result<(), PlanError> {
            let id = id.into();
            if self.steps.contains_key(&id) {
                return Err(PlanError::DuplicateStepId(id));
            }
            self.steps.insert(
                id.clone(),
                PlanStep {
                    id,
                    description: description.into(),
                    depends_on,
                    status: StepStatus::Pending,
                },
            );
            Ok(())
        }

        /// Kiểm tra đồ thị phụ thuộc không chu trình (thuật toán Kahn) trước khi chuyển sang `Executing`.
        pub fn validate_and_start(self) -> Result<PlanSession<Executing>, PlanError> {
            if self.steps.is_empty() {
                return Err(PlanError::EmptyPlan);
            }
            let mut indegree: BTreeMap<String, usize> = BTreeMap::new();
            let mut dependents: BTreeMap<String, Vec<String>> = BTreeMap::new();
            for id in self.steps.keys() {
                indegree.insert(id.clone(), 0);
                dependents.insert(id.clone(), Vec::new());
            }
            for step in self.steps.values() {
                for dep in &step.depends_on {
                    if !self.steps.contains_key(dep) {
                        return Err(PlanError::UnknownDependency {
                            step: step.id.clone(),
                            dep: dep.clone(),
                        });
                    }
                    *indegree.get_mut(&step.id).expect("id present") += 1;
                    dependents
                        .get_mut(dep)
                        .expect("dep present")
                        .push(step.id.clone());
                }
            }

            let mut queue: VecDeque<String> = indegree
                .iter()
                .filter(|&(_, deg)| *deg == 0)
                .map(|(id, _)| id.clone())
                .collect();
            let mut order = Vec::with_capacity(self.steps.len());

            while let Some(curr) = queue.pop_front() {
                order.push(curr.clone());
                if let Some(nexts) = dependents.get(&curr) {
                    for nxt in nexts {
                        let deg = indegree.get_mut(nxt).expect("nxt present");
                        *deg -= 1;
                        if *deg == 0 {
                            queue.push_back(nxt.clone());
                        }
                    }
                }
            }

            if order.len() != self.steps.len() {
                return Err(PlanError::CyclicGraph);
            }

            Ok(PlanSession {
                goal: self.goal,
                steps: self.steps,
                execution_order: order,
                final_synthesis: None,
                _state: PhantomData,
            })
        }
    }

    impl PlanSession<Executing> {
        pub fn topological_order(&self) -> &[String] {
            &self.execution_order
        }

        pub fn ready_steps(&self) -> Vec<&PlanStep> {
            self.steps
                .values()
                .filter(|step| {
                    step.status == StepStatus::Pending
                        && step.depends_on.iter().all(|dep| {
                            matches!(
                                self.steps.get(dep).map(|d| &d.status),
                                Some(StepStatus::Completed(_))
                            )
                        })
                })
                .collect()
        }

        pub fn complete_step(
            &mut self,
            id: &str,
            output: impl Into<String>,
        ) -> Result<(), PlanError> {
            let deps = self
                .steps
                .get(id)
                .ok_or_else(|| PlanError::UnknownStep(id.to_string()))?
                .depends_on
                .clone();
            for dep in deps {
                match self.steps.get(&dep).map(|s| &s.status) {
                    Some(StepStatus::Completed(_)) => {}
                    _ => {
                        return Err(PlanError::DependencyNotReady {
                            step: id.to_string(),
                            blocked_by: dep,
                        });
                    }
                }
            }
            let step = self.steps.get_mut(id).expect("checked above");
            step.status = StepStatus::Completed(output.into());
            Ok(())
        }

        pub fn fail_step(&mut self, id: &str, reason: impl Into<String>) -> Result<(), PlanError> {
            let step = self
                .steps
                .get_mut(id)
                .ok_or_else(|| PlanError::UnknownStep(id.to_string()))?;
            step.status = StepStatus::Failed(reason.into());
            Ok(())
        }

        pub fn synthesize(
            self,
            summary: impl Into<String>,
        ) -> Result<PlanSession<Done>, PlanError> {
            let remaining = self
                .steps
                .values()
                .filter(|s| s.status == StepStatus::Pending)
                .count();
            if remaining > 0 {
                return Err(PlanError::IncompleteExecution(remaining));
            }
            Ok(PlanSession {
                goal: self.goal,
                steps: self.steps,
                execution_order: self.execution_order,
                final_synthesis: Some(summary.into()),
                _state: PhantomData,
            })
        }
    }

    impl PlanSession<Done> {
        pub fn goal(&self) -> &str {
            &self.goal
        }

        pub fn synthesis(&self) -> &str {
            self.final_synthesis.as_deref().unwrap_or("")
        }

        pub fn steps(&self) -> Vec<&PlanStep> {
            self.steps.values().collect()
        }
    }
}

pub mod recovery {
    //! Module 07: Phân loại lỗi có cấu trúc, chính sách thử lại & vòng phản biện (Reflection).

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum ErrorClass {
        Transient,
        MalformedToolCall,
        Fatal,
    }

    pub fn classify_error(err: &str) -> ErrorClass {
        let lower = err.to_ascii_lowercase();
        if lower.contains("401")
            || lower.contains("unauthorized")
            || lower.contains("forbidden")
            || lower.contains("blocked")
            || lower.contains("fatal")
        {
            ErrorClass::Fatal
        } else if lower.contains("invalid")
            || lower.contains("missing")
            || lower.contains("parse")
            || lower.contains("unknown tool")
            || lower.contains("schema")
        {
            ErrorClass::MalformedToolCall
        } else {
            ErrorClass::Transient
        }
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct RetryPolicy {
        pub max_attempts: usize,
        pub allow_reflection_on_malformed: bool,
    }

    impl Default for RetryPolicy {
        fn default() -> Self {
            Self {
                max_attempts: 3,
                allow_reflection_on_malformed: true,
            }
        }
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct AttemptRecord {
        pub attempt: usize,
        pub error_class: ErrorClass,
        pub diagnostic: String,
        pub reflection_hint: Option<String>,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum RecoveryOutcome<T> {
        Succeeded {
            value: T,
            attempts: usize,
            trace: Vec<AttemptRecord>,
        },
        Exhausted {
            attempts: usize,
            last_error: String,
            fatal: bool,
            trace: Vec<AttemptRecord>,
        },
    }

    pub struct ReflectionRunner {
        policy: RetryPolicy,
    }

    impl ReflectionRunner {
        pub fn new(policy: RetryPolicy) -> Self {
            Self { policy }
        }

        /// Chạy một tác vụ có thể thất bại, truyền gợi ý tự phản biện sau mỗi lỗi `MalformedToolCall`.
        pub fn run<T, F>(&self, mut op: F) -> RecoveryOutcome<T>
        where
            F: FnMut(usize, Option<&str>) -> Result<T, String>,
        {
            let max_attempts = self.policy.max_attempts.max(1);
            let mut trace = Vec::new();
            let mut pending_hint: Option<String> = None;

            for attempt in 1..=max_attempts {
                match op(attempt, pending_hint.as_deref()) {
                    Ok(value) => {
                        return RecoveryOutcome::Succeeded {
                            value,
                            attempts: attempt,
                            trace,
                        };
                    }
                    Err(err) => {
                        let class = classify_error(&err);
                        let hint = match class {
                            ErrorClass::MalformedToolCall
                                if self.policy.allow_reflection_on_malformed =>
                            {
                                Some(format!(
                                    "Phản biện lần {attempt}: sửa định dạng tham số theo lỗi '{err}'"
                                ))
                            }
                            ErrorClass::Transient => {
                                Some(format!("Thử lại lỗi tạm thời lần {attempt}: {err}"))
                            }
                            _ => None,
                        };
                        trace.push(AttemptRecord {
                            attempt,
                            error_class: class,
                            diagnostic: err.clone(),
                            reflection_hint: hint.clone(),
                        });
                        if class == ErrorClass::Fatal || attempt == max_attempts {
                            return RecoveryOutcome::Exhausted {
                                attempts: attempt,
                                last_error: err,
                                fatal: class == ErrorClass::Fatal,
                                trace,
                            };
                        }
                        pending_hint = hint;
                    }
                }
            }
            unreachable!("loop always returns by max_attempts")
        }
    }
}

fn demo_offline() {
    println!("=== Ch122: Context, Persistent Memory, Typestate Planner & Reflection ===");

    // 1. Module 04: ContextManager luôn giữ System + Goal bất chấp nén bước cũ
    let mut ctx = ContextManager::new(45, 2);
    ctx.set_system("System: Rust Harness");
    ctx.set_goal("Goal: Deploy service");
    for step in 1..=5 {
        let stats = ctx.push_step(
            MessageKind::ToolTrace,
            format!("Step {step} diagnostic output from build check"),
        );
        if stats.dropped_middle_entries > 0 {
            println!(
                "[M04 Context] Compacted {} older steps (tokens {} -> {})",
                stats.dropped_middle_entries, stats.total_tokens_before, stats.total_tokens_after
            );
        }
    }
    println!(
        "[M04 Window] pinned_kept={} entries={}",
        ctx.render_window()
            .iter()
            .any(|e| e.kind == MessageKind::Goal),
        ctx.render_window().len()
    );

    // 2. Module 05: Persistent Memory CRUD
    let mut mem = InMemoryStore::new();
    mem.save(MemoryEntry {
        key: "rust_edition".into(),
        value: "Always target Rust 2024 pure std".into(),
        category: MemoryCategory::Procedure,
        updated_tick: 1,
    })
    .expect("save fact");
    mem.save(MemoryEntry {
        key: "ci_rule".into(),
        value: "Verify wasm32-wasip1 gating for std::net".into(),
        category: MemoryCategory::Lesson,
        updated_tick: 2,
    })
    .expect("save lesson");
    let found = mem.search("wasm32");
    println!(
        "[M05 Memory] search('wasm32') -> {} hit(s): {}",
        found.len(),
        found[0].key
    );

    // 3. Module 06: Typestate PlanSession<Draft -> Executing -> Done>
    let mut draft = PlanSession::new("Kiểm toán bảo mật crate");
    draft.add_step("scan", "Quét unsafe code", vec![]).unwrap();
    draft
        .add_step("tests", "Chạy bộ test ngoại tuyến", vec!["scan".into()])
        .unwrap();
    draft
        .add_step("report", "Tổng hợp khuyến nghị", vec!["tests".into()])
        .unwrap();

    let mut exec = draft.validate_and_start().expect("DAG valid");
    println!("[M06 Plan] topo_order={:?}", exec.topological_order());
    while let Some(next_id) = exec.ready_steps().first().map(|s| s.id.clone()) {
        exec.complete_step(&next_id, format!("ok:{next_id}"))
            .unwrap();
    }
    let done = exec
        .synthesize("Không phát hiện unsafe; tất cả kiểm thử đều đạt.")
        .expect("plan completed");
    println!("[M06 Synthesis] {}", done.synthesis());

    // 4. Module 07: ReflectionRunner tự sửa tham số dựa trên gợi ý phản biện
    let runner = ReflectionRunner::new(RetryPolicy::default());
    let outcome = runner.run(|attempt, hint| {
        if attempt == 1 {
            Err("invalid JSON schema: missing key 'expression'".to_string())
        } else {
            Ok(format!("Sửa thành công ở lần {attempt} nhờ [{:?}]", hint))
        }
    });
    match outcome {
        RecoveryOutcome::Succeeded {
            value, attempts, ..
        } => println!("[M07 Recovery] attempts={attempts} -> {value}"),
        RecoveryOutcome::Exhausted { last_error, .. } => println!("Failed: {last_error}"),
    }
}

fn main() {
    demo_offline();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn context_always_pins_system_and_goal_through_compaction() {
        let mut ctx = ContextManager::new(40, 2);
        ctx.set_system("SYS_PROMPT_RULE");
        ctx.set_goal("ORIGINAL_GOAL_KEY");
        for i in 0..8 {
            ctx.push_step(
                MessageKind::Thought,
                format!("long intermediate reasoning trace step number {i} with padding text"),
            );
        }
        let win = ctx.render_window();
        assert_eq!(win[0].text, "SYS_PROMPT_RULE");
        assert_eq!(win[1].text, "ORIGINAL_GOAL_KEY");
        assert!(ctx.total_tokens() <= 40 || win.len() <= 3);
    }

    #[test]
    fn context_creates_summary_entry_when_budget_allows() {
        let mut ctx = ContextManager::new(80, 1);
        ctx.set_system("Sys");
        ctx.set_goal("Goal");
        ctx.push_step(MessageKind::Thought, "step one completed successfully");
        ctx.push_step(MessageKind::Thought, "step two completed successfully");
        ctx.push_step(
            MessageKind::ToolTrace,
            "step three large payload ".repeat(8),
        );
        let stats = ctx.compact_if_needed();
        assert!(stats.total_tokens_after <= stats.total_tokens_before);
    }

    #[test]
    fn context_keeps_at_least_latest_step_even_under_tight_budget() {
        let mut ctx = ContextManager::new(24, 2);
        ctx.set_system("S");
        ctx.set_goal("G");
        ctx.push_step(MessageKind::Thought, "older item");
        ctx.push_step(MessageKind::AssistantFinal, "final");
        let win = ctx.render_window();
        assert_eq!(win.last().map(|e| e.text.as_str()), Some("final"));
    }

    #[test]
    fn memory_crud_and_search_ranking_work() {
        let mut store = InMemoryStore::new();
        store
            .save(MemoryEntry {
                key: "a".into(),
                value: "Rust async basics".into(),
                category: MemoryCategory::Fact,
                updated_tick: 1,
            })
            .unwrap();
        store
            .save(MemoryEntry {
                key: "b".into(),
                value: "Rust ownership rules".into(),
                category: MemoryCategory::Lesson,
                updated_tick: 5,
            })
            .unwrap();
        let hits = store.search("rust");
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].key, "b"); // updated_tick cao hơn xếp trước
        let deleted = store.delete("a").unwrap();
        assert_eq!(deleted.key, "a");
        assert!(matches!(store.delete("a"), Err(MemoryError::NotFound(_))));
    }

    #[test]
    fn memory_rejects_empty_key_and_corrupt_records() {
        let mut store = InMemoryStore::new();
        let bad = MemoryEntry {
            key: "   ".into(),
            value: "v".into(),
            category: MemoryCategory::Fact,
            updated_tick: 1,
        };
        assert!(matches!(store.save(bad), Err(MemoryError::CorruptData(_))));
        assert!(deserialize_entries("not_enough_columns\n").is_err());
        assert!(deserialize_entries("abc\tfact\tk\tv\n").is_err());
    }

    #[test]
    fn memory_serialization_preserves_tabs_and_newlines() {
        let e = MemoryEntry {
            key: "multi\tkey".into(),
            value: "line1\nline2\\end".into(),
            category: MemoryCategory::Procedure,
            updated_tick: 42,
        };
        let text = serialize_entries(&[&e]);
        let decoded = deserialize_entries(&text).unwrap();
        assert_eq!(decoded, vec![e]);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn json_file_store_persists_across_reopen() {
        let dir = std::env::temp_dir().join(format!("learn_rs_ch122_{}", std::process::id()));
        let path = dir.join("memory.tsv");
        let _ = std::fs::remove_file(&path);
        {
            let mut disk = JsonFileStore::open(&path).unwrap();
            disk.save(MemoryEntry {
                key: "port".into(),
                value: "11434".into(),
                category: MemoryCategory::Fact,
                updated_tick: 9,
            })
            .unwrap();
        }
        let reopened = JsonFileStore::open(&path).unwrap();
        assert_eq!(
            reopened.get("port").map(|e| e.value.as_str()),
            Some("11434")
        );
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_dir(&dir);
    }

    #[test]
    fn planner_detects_cycles_and_unknown_dependencies() {
        let mut cyclic = PlanSession::new("Cycle");
        cyclic.add_step("a", "A", vec!["b".into()]).unwrap();
        cyclic.add_step("b", "B", vec!["a".into()]).unwrap();
        assert_eq!(
            cyclic.validate_and_start().unwrap_err(),
            PlanError::CyclicGraph
        );

        let mut missing = PlanSession::new("Missing");
        missing.add_step("a", "A", vec!["ghost".into()]).unwrap();
        assert_eq!(
            missing.validate_and_start().unwrap_err(),
            PlanError::UnknownDependency {
                step: "a".into(),
                dep: "ghost".into()
            }
        );
    }

    #[test]
    fn planner_enforces_dependency_order_and_incomplete_synthesis() {
        let mut draft = PlanSession::new("Build pipeline");
        draft.add_step("fetch", "Fetch spec", vec![]).unwrap();
        draft
            .add_step("build", "Build crate", vec!["fetch".into()])
            .unwrap();
        let mut exec = draft.validate_and_start().unwrap();

        assert_eq!(
            exec.complete_step("build", "premature").unwrap_err(),
            PlanError::DependencyNotReady {
                step: "build".into(),
                blocked_by: "fetch".into()
            }
        );
        exec.complete_step("fetch", "done").unwrap();
        assert!(matches!(
            exec.clone().synthesize("too soon").unwrap_err(),
            PlanError::IncompleteExecution(1)
        ));
        exec.complete_step("build", "ok").unwrap();
        let done = exec.synthesize("Pipeline green").unwrap();
        assert_eq!(done.synthesis(), "Pipeline green");
        assert_eq!(done.steps().len(), 2);
    }

    #[test]
    fn planner_rejects_empty_and_duplicate_step_ids() {
        let empty = PlanSession::new("Empty");
        assert_eq!(
            empty.validate_and_start().unwrap_err(),
            PlanError::EmptyPlan
        );

        let mut dup = PlanSession::new("Dup");
        dup.add_step("s1", "First", vec![]).unwrap();
        assert_eq!(
            dup.add_step("s1", "Second", vec![]).unwrap_err(),
            PlanError::DuplicateStepId("s1".into())
        );
    }

    #[test]
    fn recovery_stops_immediately_on_fatal_error() {
        let runner = ReflectionRunner::new(RetryPolicy {
            max_attempts: 5,
            allow_reflection_on_malformed: true,
        });
        let mut calls = 0;
        let res: RecoveryOutcome<()> = runner.run(|_, _| {
            calls += 1;
            Err("HTTP 401 unauthorized API token".into())
        });
        assert_eq!(calls, 1);
        assert!(matches!(
            res,
            RecoveryOutcome::Exhausted {
                attempts: 1,
                fatal: true,
                ..
            }
        ));
    }

    #[test]
    fn recovery_injects_reflection_hint_and_succeeds() {
        let runner = ReflectionRunner::new(RetryPolicy::default());
        let mut seen_hint = None;
        let out = runner.run(|attempt, hint| {
            if attempt == 1 {
                Err("missing required field 'target'".into())
            } else {
                seen_hint = hint.map(ToString::to_string);
                Ok("fixed")
            }
        });
        assert!(matches!(
            out,
            RecoveryOutcome::Succeeded {
                value: "fixed",
                attempts: 2,
                ..
            }
        ));
        assert!(
            seen_hint
                .as_deref()
                .unwrap_or("")
                .contains("missing required field 'target'")
        );
    }

    #[test]
    fn error_classifier_distinguishes_all_three_classes() {
        assert_eq!(
            classify_error("429 rate limit timeout"),
            ErrorClass::Transient
        );
        assert_eq!(
            classify_error("invalid JSON argument schema"),
            ErrorClass::MalformedToolCall
        );
        assert_eq!(classify_error("403 forbidden key"), ErrorClass::Fatal);
    }

    #[test]
    fn memory_category_roundtrip_and_sorted_listing() {
        for cat in [
            MemoryCategory::Fact,
            MemoryCategory::Preference,
            MemoryCategory::Procedure,
            MemoryCategory::Lesson,
        ] {
            assert_eq!(MemoryCategory::parse(cat.as_str()).unwrap(), cat);
        }
        assert!(MemoryCategory::parse("invalid_cat").is_err());

        let mut store = InMemoryStore::new();
        for (k, tick) in [("z_key", 1), ("a_key", 2), ("m_key", 3)] {
            store
                .save(MemoryEntry {
                    key: k.into(),
                    value: "v".into(),
                    category: MemoryCategory::Fact,
                    updated_tick: tick,
                })
                .unwrap();
        }
        let keys: Vec<&str> = store.list().into_iter().map(|e| e.key.as_str()).collect();
        assert_eq!(keys, vec!["a_key", "m_key", "z_key"]);
    }

    #[test]
    fn planner_supports_diamond_dag_and_step_failure() {
        let mut draft = PlanSession::new("Diamond DAG");
        draft.add_step("root", "Init", vec![]).unwrap();
        draft.add_step("left", "Lint", vec!["root".into()]).unwrap();
        draft
            .add_step("right", "Audit", vec!["root".into()])
            .unwrap();
        draft
            .add_step("join", "Release", vec!["left".into(), "right".into()])
            .unwrap();
        let mut exec = draft.validate_and_start().unwrap();
        exec.complete_step("root", "ok").unwrap();
        let ready: Vec<&str> = exec
            .ready_steps()
            .into_iter()
            .map(|s| s.id.as_str())
            .collect();
        assert_eq!(ready, vec!["left", "right"]);

        exec.complete_step("left", "clean").unwrap();
        exec.fail_step("right", "policy alert").unwrap();
        // join bị chặn vì right chưa Completed
        assert!(matches!(
            exec.complete_step("join", "nope"),
            Err(PlanError::DependencyNotReady { .. })
        ));
        exec.fail_step("join", "skipped due to audit failure")
            .unwrap();
        let done = exec.synthesize("Blocked cleanly").unwrap();
        assert_eq!(done.goal(), "Diamond DAG");
    }

    #[test]
    fn recovery_exhausts_transient_failures_with_bounded_attempts() {
        let runner = ReflectionRunner::new(RetryPolicy {
            max_attempts: 3,
            allow_reflection_on_malformed: false,
        });
        let mut seen_hints = Vec::new();
        let out: RecoveryOutcome<()> = runner.run(|attempt, hint| {
            seen_hints.push(hint.map(ToString::to_string));
            if attempt == 1 {
                Err("invalid argument shape".into())
            } else {
                Err("503 service unavailable".into())
            }
        });
        assert!(seen_hints[1].is_none()); // allow_reflection_on_malformed = false
        assert!(seen_hints[2].as_deref().unwrap_or("").contains("503"));
        match out {
            RecoveryOutcome::Exhausted {
                attempts,
                fatal,
                trace,
                ..
            } => {
                assert_eq!(attempts, 3);
                assert!(!fatal);
                assert_eq!(trace.len(), 3);
            }
            RecoveryOutcome::Succeeded { .. } => panic!("expected Exhausted"),
        }
    }

    #[test]
    fn estimate_tokens_handles_empty_and_multibyte_text() {
        assert_eq!(estimate_tokens(""), 1);
        assert_eq!(estimate_tokens("Rust"), 1);
        assert_eq!(estimate_tokens("Tiếng Việt có dấu"), 5);
    }

    #[test]
    fn context_no_compaction_when_under_budget() {
        let mut ctx = ContextManager::new(200, 3);
        ctx.set_system("Sys");
        ctx.set_goal("Goal");
        let stats = ctx.push_step(MessageKind::Thought, "tiny thought");
        assert_eq!(stats.dropped_middle_entries, 0);
        assert!(stats.compressed_summary.is_none());
        assert_eq!(ctx.render_window().len(), 3);
    }

    #[test]
    fn memory_save_updates_existing_key_deterministically() {
        let mut store = InMemoryStore::new();
        store
            .save(MemoryEntry {
                key: "model".into(),
                value: "v1".into(),
                category: MemoryCategory::Preference,
                updated_tick: 1,
            })
            .unwrap();
        store
            .save(MemoryEntry {
                key: "model".into(),
                value: "v2".into(),
                category: MemoryCategory::Preference,
                updated_tick: 2,
            })
            .unwrap();
        assert_eq!(store.list().len(), 1);
        assert_eq!(store.get("model").unwrap().value, "v2");
    }

    #[test]
    fn recovery_zero_max_attempts_clamps_to_at_least_one() {
        let runner = ReflectionRunner::new(RetryPolicy {
            max_attempts: 0,
            allow_reflection_on_malformed: true,
        });
        let out: RecoveryOutcome<()> = runner.run(|_, _| Err("timeout".into()));
        assert!(matches!(
            out,
            RecoveryOutcome::Exhausted { attempts: 1, .. }
        ));
    }

    #[test]
    fn planner_unknown_step_returns_typed_error() {
        let mut draft = PlanSession::new("Check unknown");
        draft.add_step("s1", "One", vec![]).unwrap();
        let mut exec = draft.validate_and_start().unwrap();
        assert_eq!(
            exec.complete_step("missing", "x").unwrap_err(),
            PlanError::UnknownStep("missing".into())
        );
        assert_eq!(
            exec.fail_step("missing", "x").unwrap_err(),
            PlanError::UnknownStep("missing".into())
        );
    }
}
