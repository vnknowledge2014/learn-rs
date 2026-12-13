#![forbid(unsafe_code)]

//! Chương 56 — Kỹ nghệ Ngữ cảnh, Bộ khung, Vòng lặp và Đồ thị cho Tác tử AI
//! (Context, Harness, Loop & Graph Engineering).
//!
//! Toàn bộ crate chạy 100% ngoại tuyến bằng Rust 2024 thuần `std`: mô hình ngôn ngữ
//! được trừu tượng hóa qua trait [`Brain`] và thay bằng các *test double* tất định
//! (Chương 55) để kiểm chứng mọi bất biến về ngân sách ngữ cảnh, hợp đồng công cụ,
//! bốn cơ chế phanh vòng lặp và truy xuất đồ thị tri thức nhiều bước.

pub mod context {
    use std::cmp::Ordering;
    use std::fmt::{self, Display};

    /// Ước lượng số token nhận thức UTF-8: ASCII lấy 4 byte/token,
    /// ký tự đa byte (tiếng Việt có dấu, emoji) lấy 2 byte/token bảo thủ.
    pub fn estimate_tokens(text: &str) -> usize {
        if text.is_empty() {
            return 0;
        }
        let mut ascii_bytes = 0usize;
        let mut non_ascii_bytes = 0usize;
        for &b in text.as_bytes() {
            if b < 0x80 {
                ascii_bytes += 1;
            } else {
                non_ascii_bytes += 1;
            }
        }
        ascii_bytes.div_ceil(4) + non_ascii_bytes.div_ceil(2)
    }

    /// Lỗi xác thực hoặc vi phạm ngân sách trong tầng Kỹ nghệ Ngữ cảnh.
    #[derive(Debug, Clone, PartialEq)]
    pub enum ContextError {
        EmptyLabel,
        InvalidRelevance(f64),
        InvalidWindowBudget {
            model_limit: usize,
            output_reserve: usize,
        },
        PinnedExceedsBudget {
            pinned_tokens: usize,
            budget: usize,
        },
    }

    impl Display for ContextError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::EmptyLabel => write!(f, "nhãn của mẩu ngữ cảnh không được rỗng"),
                Self::InvalidRelevance(score) => {
                    write!(f, "điểm liên quan {score} phải nằm trong đoạn [0.0, 1.0]")
                }
                Self::InvalidWindowBudget {
                    model_limit,
                    output_reserve,
                } => write!(
                    f,
                    "ngân sách cửa sổ không hợp lệ: model_limit={model_limit}, output_reserve={output_reserve}"
                ),
                Self::PinnedExceedsBudget {
                    pinned_tokens,
                    budget,
                } => write!(
                    f,
                    "các mẩu ghim cứng ({pinned_tokens} token) đã vượt trần ngân sách ({budget} token)"
                ),
            }
        }
    }

    impl std::error::Error for ContextError {}

    /// Ngân sách cửa sổ ngữ cảnh bảo vệ vùng dự trữ cho câu trả lời đầu ra.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct WindowBudget {
        pub model_limit: usize,
        pub output_reserve: usize,
    }

    impl WindowBudget {
        pub fn new(model_limit: usize, output_reserve: usize) -> Result<Self, ContextError> {
            if output_reserve == 0 || output_reserve >= model_limit {
                return Err(ContextError::InvalidWindowBudget {
                    model_limit,
                    output_reserve,
                });
            }
            Ok(Self {
                model_limit,
                output_reserve,
            })
        }

        pub fn available_input(&self) -> usize {
            self.model_limit - self.output_reserve
        }
    }

    /// Chiến lược giải bài toán xếp ba lô ngữ cảnh.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum PackingStrategy {
        /// Tham lam theo mật độ giá trị `relevance / token`: nhanh $O(N \log N)$, có thể bỏ lỡ tối ưu cục bộ.
        GreedyDensity,
        /// Quy hoạch động 0/1 Knapsack trên ngân sách còn lại: tối đa hóa tổng điểm liên quan.
        OptimalKnapsackDp,
    }

    /// Chiến lược sắp xếp vị trí các mẩu ngữ cảnh đã chọn.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum PackingOrder {
        /// Đẩy các mẩu quan trọng ra hai đầu để chống suy giảm chú ý "Lost in the Middle" (RAG đơn lượt).
        LostInMiddle,
        /// Sắp xếp ổn định theo nhãn để bảo toàn tiền tố bộ đệm KV-Cache (hội thoại đa lượt).
        PrefixStable,
    }

    /// Một mẩu ngữ cảnh có thể nạp vào cửa sổ của mô hình.
    #[derive(Debug, Clone, PartialEq)]
    pub struct ContextChunk {
        pub label: String,
        pub content: String,
        pub token: usize,
        /// Điểm liên quan tới truy vấn hiện tại (0.0 – 1.0).
        pub relevance: f64,
        /// Ghim cứng: luôn nạp bất kể độ liên quan (ví dụ: quy tắc an toàn).
        pub pinned: bool,
    }

    impl ContextChunk {
        pub fn new(
            label: impl Into<String>,
            content: impl Into<String>,
            token: usize,
            relevance: f64,
        ) -> Self {
            Self {
                label: label.into(),
                content: content.into(),
                token,
                relevance,
                pinned: false,
            }
        }

        pub fn pinned(
            label: impl Into<String>,
            content: impl Into<String>,
            token: usize,
            relevance: f64,
        ) -> Self {
            Self {
                label: label.into(),
                content: content.into(),
                token,
                relevance,
                pinned: true,
            }
        }

        pub fn value_density(&self) -> f64 {
            self.relevance / self.token.max(1) as f64
        }

        pub fn validate(&self) -> Result<(), ContextError> {
            if self.label.trim().is_empty() {
                return Err(ContextError::EmptyLabel);
            }
            if !self.relevance.is_finite() || !(0.0..=1.0).contains(&self.relevance) {
                return Err(ContextError::InvalidRelevance(self.relevance));
            }
            Ok(())
        }
    }

    /// Kết quả sau khi cắt gọt và sắp xếp theo ngân sách.
    #[derive(Debug, Clone, PartialEq)]
    pub struct ContextPack {
        pub chunks: Vec<ContextChunk>,
        pub total_tokens: usize,
        pub dropped_count: usize,
    }

    impl ContextPack {
        pub fn total_relevance(&self) -> f64 {
            self.chunks.iter().map(|c| c.relevance).sum()
        }

        pub fn labels(&self) -> Vec<&str> {
            self.chunks.iter().map(|c| c.label.as_str()).collect()
        }
    }

    /// Chống hiện tượng "Lost in the Middle": mô hình nhớ tốt phần đầu và phần cuối,
    /// hay quên phần giữa. Đẩy các mẩu điểm cao nhất xen kẽ ra hai đầu.
    pub fn lost_in_middle_order(mut chunks: Vec<ContextChunk>) -> Vec<ContextChunk> {
        chunks.sort_by(|a, b| {
            b.relevance
                .partial_cmp(&a.relevance)
                .unwrap_or(Ordering::Equal)
                .then_with(|| a.label.cmp(&b.label))
        });
        let mut first = Vec::with_capacity(chunks.len().div_ceil(2));
        let mut last = Vec::with_capacity(chunks.len() / 2);
        for (i, chunk) in chunks.into_iter().enumerate() {
            if i % 2 == 0 {
                first.push(chunk);
            } else {
                last.push(chunk);
            }
        }
        last.reverse();
        first.extend(last);
        first
    }

    /// Sắp xếp ổn định theo thứ tự từ điển của `label` để giữ tiền tố cố định cho KV-Cache.
    pub fn prefix_stable_order(mut chunks: Vec<ContextChunk>) -> Vec<ContextChunk> {
        chunks.sort_by(|a, b| a.label.cmp(&b.label));
        chunks
    }

    fn select_greedy(mut optional: Vec<ContextChunk>, remaining: usize) -> Vec<ContextChunk> {
        optional.sort_by(|a, b| {
            b.value_density()
                .partial_cmp(&a.value_density())
                .unwrap_or(Ordering::Equal)
                .then_with(|| a.label.cmp(&b.label))
        });
        let mut used = 0usize;
        let mut picked = Vec::new();
        for chunk in optional {
            if let Some(next) = used.checked_add(chunk.token)
                && next <= remaining
            {
                used = next;
                picked.push(chunk);
            }
        }
        picked
    }

    fn select_knapsack_dp(mut optional: Vec<ContextChunk>, remaining: usize) -> Vec<ContextChunk> {
        // Sắp xếp cố định trước để phá hòa tất định khi có hai tập con cùng điểm liên quan.
        optional.sort_by(|a, b| a.label.cmp(&b.label));
        let candidates: Vec<(usize, ContextChunk)> = optional
            .into_iter()
            .enumerate()
            .filter(|(_, c)| c.token <= remaining)
            .collect();
        let n = candidates.len();
        if n == 0 {
            return Vec::new();
        }

        // Chuẩn hóa dung lượng nếu ngân sách rất lớn để bảng DP luôn gọn trong RAM.
        const MAX_DP_SLOTS: usize = 4096;
        let scale = if remaining > MAX_DP_SLOTS {
            remaining.div_ceil(MAX_DP_SLOTS)
        } else {
            1
        };
        let cap = remaining / scale;
        let mut dp = vec![0u64; cap + 1];
        let mut take = vec![vec![false; cap + 1]; n];

        for (i, (_, chunk)) in candidates.iter().enumerate() {
            let weight = if scale == 1 {
                chunk.token
            } else {
                chunk.token.div_ceil(scale)
            };
            if weight > cap {
                continue;
            }
            let value = (chunk.relevance.clamp(0.0, 1.0) * 10_000.0).round() as u64;
            for w in (weight..=cap).rev() {
                let candidate_val = dp[w - weight].saturating_add(value);
                if candidate_val > dp[w] {
                    dp[w] = candidate_val;
                    take[i][w] = true;
                }
            }
        }

        let mut picked = Vec::new();
        let mut w = cap;
        for (i, (_, chunk)) in candidates.into_iter().enumerate().rev() {
            let weight = if scale == 1 {
                chunk.token
            } else {
                chunk.token.div_ceil(scale)
            };
            if weight <= w && take[i][w] {
                w -= weight;
                picked.push(chunk);
            }
        }
        picked.reverse();
        picked
    }

    /// CONTEXT ENGINEERING: chọn tập con ngữ cảnh tốt nhất trong ngân sách token
    /// theo chiến lược tham lam mật độ giá trị và sắp xếp chống "Lost in the Middle".
    pub fn pack_context(mut chunks: Vec<ContextChunk>, budget: usize) -> ContextPack {
        let original_count = chunks.len();
        let (pinned, optional): (Vec<_>, Vec<_>) = chunks.drain(..).partition(|m| m.pinned);
        let pinned_tokens = pinned
            .iter()
            .fold(0usize, |acc, m| acc.saturating_add(m.token));
        let remaining = budget.saturating_sub(pinned_tokens);

        let picked = if pinned_tokens <= budget {
            select_greedy(optional, remaining)
        } else {
            Vec::new()
        };
        let picked_tokens: usize = picked.iter().map(|m| m.token).sum();

        let mut ordered = pinned;
        ordered.extend(lost_in_middle_order(picked));
        ContextPack {
            total_tokens: pinned_tokens.saturating_add(picked_tokens),
            dropped_count: original_count - ordered.len(),
            chunks: ordered,
        }
    }

    /// Phiên bản nghiêm ngặt có kiểm chứng hợp đồng đầu vào, chọn chiến lược xếp ba lô
    /// (tham lam hoặc quy hoạch động chính xác) và thứ tự bố trí đầu ra.
    pub fn try_pack_context(
        mut chunks: Vec<ContextChunk>,
        budget: usize,
        strategy: PackingStrategy,
        order: PackingOrder,
    ) -> Result<ContextPack, ContextError> {
        for chunk in &chunks {
            chunk.validate()?;
        }
        let original_count = chunks.len();
        let (mut pinned, optional): (Vec<_>, Vec<_>) = chunks.drain(..).partition(|m| m.pinned);
        pinned.sort_by(|a, b| a.label.cmp(&b.label));

        let mut pinned_tokens = 0usize;
        for m in &pinned {
            pinned_tokens =
                pinned_tokens
                    .checked_add(m.token)
                    .ok_or(ContextError::PinnedExceedsBudget {
                        pinned_tokens: usize::MAX,
                        budget,
                    })?;
        }
        if pinned_tokens > budget {
            return Err(ContextError::PinnedExceedsBudget {
                pinned_tokens,
                budget,
            });
        }

        let remaining = budget - pinned_tokens;
        let picked = match strategy {
            PackingStrategy::GreedyDensity => select_greedy(optional, remaining),
            PackingStrategy::OptimalKnapsackDp => select_knapsack_dp(optional, remaining),
        };
        let picked_tokens: usize = picked.iter().map(|m| m.token).sum();

        let arranged = match order {
            PackingOrder::LostInMiddle => lost_in_middle_order(picked),
            PackingOrder::PrefixStable => prefix_stable_order(picked),
        };

        let mut ordered = pinned;
        ordered.extend(arranged);
        Ok(ContextPack {
            total_tokens: pinned_tokens + picked_tokens,
            dropped_count: original_count - ordered.len(),
            chunks: ordered,
        })
    }
}

pub mod graph {
    use crate::context::{ContextChunk, estimate_tokens};
    use std::collections::{HashMap, HashSet, VecDeque};

    /// Một nút tri thức kèm đường dẫn quan hệ khi truy xuất nhiều bước.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct GraphHit {
        pub entity: String,
        pub description: String,
        pub hop: usize,
        pub path: Vec<String>,
    }

    /// Đồ thị tri thức có hướng gắn nhãn: nền tảng của GraphRAG để trả lời
    /// các truy vấn bắc cầu qua nhiều thực thể liên kết.
    #[derive(Debug, Clone)]
    pub struct KnowledgeGraph {
        edge: HashMap<String, Vec<(String, String)>>,
        reverse_edge: HashMap<String, Vec<(String, String)>>,
        description: HashMap<String, String>,
    }

    impl Default for KnowledgeGraph {
        fn default() -> Self {
            Self::new()
        }
    }

    impl KnowledgeGraph {
        pub fn new() -> Self {
            Self {
                edge: HashMap::new(),
                reverse_edge: HashMap::new(),
                description: HashMap::new(),
            }
        }

        pub fn add_entity(&mut self, name: &str, description: &str) {
            self.description
                .insert(name.to_string(), description.to_string());
            self.edge.entry(name.to_string()).or_default();
            self.reverse_edge.entry(name.to_string()).or_default();
        }

        pub fn add_relation(&mut self, from: &str, label: &str, target: &str) {
            self.edge
                .entry(from.to_string())
                .or_default()
                .push((label.to_string(), target.to_string()));
            self.edge.entry(target.to_string()).or_default();
            self.reverse_edge
                .entry(target.to_string())
                .or_default()
                .push((label.to_string(), from.to_string()));
            self.reverse_edge.entry(from.to_string()).or_default();
        }

        pub fn entity_count(&self) -> usize {
            self.description.len()
        }

        pub fn relation_count(&self) -> usize {
            self.edge.values().map(Vec::len).sum()
        }

        /// Truy xuất nhiều bước dạng văn bản phẳng (giới hạn `depth`, chống chu trình bằng `HashSet`).
        pub fn spread_retrieve(&self, start: &str, depth: usize) -> Vec<String> {
            if !self.edge.contains_key(start) && !self.description.contains_key(start) {
                return Vec::new();
            }
            let mut results = Vec::new();
            let mut visited: HashSet<String> = HashSet::new();
            let mut queue: VecDeque<(String, usize)> = VecDeque::new();

            queue.push_back((start.to_string(), 0));
            visited.insert(start.to_string());

            while let Some((node, dist)) = queue.pop_front() {
                if let Some(desc) = self.description.get(&node) {
                    results.push(format!("{node}: {desc}"));
                }
                if dist >= depth {
                    continue;
                }
                if let Some(neighbors) = self.edge.get(&node) {
                    let mut sorted = neighbors.clone();
                    sorted.sort();
                    for (label, target) in sorted {
                        if visited.insert(target.clone()) {
                            results.push(format!("  ({node} --{label}--> {target})"));
                            queue.push_back((target, dist + 1));
                        }
                    }
                }
            }
            results
        }

        /// Truy xuất có cấu trúc kèm giới hạn độ sâu `max_depth` và trần số nút `max_nodes`
        /// để ngăn bùng nổ ngữ cảnh trên đồ thị dày đặc.
        pub fn spread_retrieve_hits(
            &self,
            start: &str,
            max_depth: usize,
            max_nodes: usize,
        ) -> Vec<GraphHit> {
            if max_nodes == 0
                || (!self.edge.contains_key(start) && !self.description.contains_key(start))
            {
                return Vec::new();
            }
            let mut hits = Vec::new();
            let mut visited: HashSet<String> = HashSet::new();
            let mut queue: VecDeque<(String, usize, Vec<String>)> = VecDeque::new();

            visited.insert(start.to_string());
            queue.push_back((start.to_string(), 0, Vec::new()));

            while let Some((node, hop, path)) = queue.pop_front() {
                let desc = self
                    .description
                    .get(&node)
                    .cloned()
                    .unwrap_or_else(|| "(chưa có mô tả)".to_string());
                hits.push(GraphHit {
                    entity: node.clone(),
                    description: desc,
                    hop,
                    path: path.clone(),
                });
                if hits.len() >= max_nodes || hop >= max_depth {
                    continue;
                }
                if let Some(neighbors) = self.edge.get(&node) {
                    let mut sorted = neighbors.clone();
                    sorted.sort();
                    for (label, target) in sorted {
                        if visited.len() + queue.len() >= max_nodes
                            && hits.len() + queue.len() >= max_nodes
                        {
                            break;
                        }
                        if visited.insert(target.clone()) {
                            let mut next_path = path.clone();
                            next_path.push(format!("{node} --{label}--> {target}"));
                            queue.push_back((target, hop + 1, next_path));
                        }
                    }
                }
            }
            hits
        }

        /// Chuyển đổi kết quả truy xuất đồ thị thành danh sách [`ContextChunk`]
        /// với độ liên quan suy giảm theo khoảng cách bước nhảy để nạp thẳng vào `pack_context`.
        pub fn retrieve_as_context_chunks(
            &self,
            start: &str,
            max_depth: usize,
            max_nodes: usize,
            base_relevance: f64,
        ) -> Vec<ContextChunk> {
            let base = base_relevance.clamp(0.0, 1.0);
            self.spread_retrieve_hits(start, max_depth, max_nodes)
                .into_iter()
                .map(|hit| {
                    let content = if hit.path.is_empty() {
                        format!("{}: {}", hit.entity, hit.description)
                    } else {
                        format!(
                            "{}: {} [qua {}]",
                            hit.entity,
                            hit.description,
                            hit.path.join(" ; ")
                        )
                    };
                    let tokens = estimate_tokens(&content).max(1);
                    let relevance = (base / (hit.hop as f64 + 1.0)).clamp(0.0, 1.0);
                    ContextChunk::new(format!("graph:{}", hit.entity), content, tokens, relevance)
                })
                .collect()
        }

        /// Tìm đường đi quan hệ ngắn nhất (tất định) giữa hai thực thể `from` và `to`.
        pub fn shortest_path(&self, from: &str, to: &str) -> Option<Vec<(String, String, String)>> {
            if !self.edge.contains_key(from) && !self.description.contains_key(from) {
                return None;
            }
            if from == to {
                return Some(Vec::new());
            }
            let mut visited: HashSet<String> = HashSet::new();
            let mut parent: HashMap<String, (String, String)> = HashMap::new();
            let mut queue: VecDeque<String> = VecDeque::new();

            visited.insert(from.to_string());
            queue.push_back(from.to_string());

            while let Some(node) = queue.pop_front() {
                if let Some(neighbors) = self.edge.get(&node) {
                    let mut sorted = neighbors.clone();
                    sorted.sort();
                    for (label, target) in sorted {
                        if visited.insert(target.clone()) {
                            parent.insert(target.clone(), (node.clone(), label));
                            if target == to {
                                let mut path = Vec::new();
                                let mut cur = to.to_string();
                                while let Some((prev, rel)) = parent.get(&cur) {
                                    path.push((prev.clone(), rel.clone(), cur.clone()));
                                    cur = prev.clone();
                                }
                                path.reverse();
                                return Some(path);
                            }
                            queue.push_back(target);
                        }
                    }
                }
            }
            None
        }

        /// Truy xuất lan tỏa ngược: tìm tất cả thực thể phụ thuộc gián tiếp vào `target`
        /// trong phạm vi `max_depth` bước (ví dụ: nhà cung cấp ngừng -> đơn hàng nào bị ảnh hưởng).
        pub fn reverse_impact(&self, target: &str, max_depth: usize) -> Vec<String> {
            if !self.reverse_edge.contains_key(target) && !self.description.contains_key(target) {
                return Vec::new();
            }
            let mut impacted = Vec::new();
            let mut visited: HashSet<String> = HashSet::new();
            let mut queue: VecDeque<(String, usize)> = VecDeque::new();

            visited.insert(target.to_string());
            queue.push_back((target.to_string(), 0));

            while let Some((node, dist)) = queue.pop_front() {
                if dist > 0 {
                    impacted.push(node.clone());
                }
                if dist >= max_depth {
                    continue;
                }
                if let Some(parents) = self.reverse_edge.get(&node) {
                    let mut sorted = parents.clone();
                    sorted.sort();
                    for (_label, src) in sorted {
                        if visited.insert(src.clone()) {
                            queue.push_back((src, dist + 1));
                        }
                    }
                }
            }
            impacted
        }
    }
}

pub mod harness {
    use crate::graph::KnowledgeGraph;
    use std::collections::HashMap;
    use std::fmt::{self, Display};
    use std::sync::Mutex;

    /// Kết quả thực thi một công cụ: luôn phân biệt thành công và lỗi có ngữ nghĩa
    /// để tác tử tự sửa ở lượt sau thay vì làm `panic!` tiến trình.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum ToolResult {
        Finished(String),
        Failed(String),
    }

    impl ToolResult {
        pub fn is_finished(&self) -> bool {
            matches!(self, Self::Finished(_))
        }

        pub fn message(&self) -> &str {
            match self {
                Self::Finished(s) | Self::Failed(s) => s.as_str(),
            }
        }
    }

    /// Lỗi cấu hình khi đăng ký công cụ hoặc thiết lập giới hạn bộ khung.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum HarnessError {
        EmptyToolName,
        DuplicateToolName(String),
        ZeroOutputCap,
    }

    impl Display for HarnessError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::EmptyToolName => write!(f, "tên công cụ không được để trống"),
                Self::DuplicateToolName(name) => {
                    write!(f, "công cụ {name:?} đã được đăng ký trước đó")
                }
                Self::ZeroOutputCap => write!(f, "giới hạn ký tự đầu ra phải lớn hơn 0"),
            }
        }
    }

    impl std::error::Error for HarnessError {}

    /// Hợp đồng công cụ mà tác tử được phép gọi (tương thích `dyn Tool`).
    pub trait Tool {
        fn name(&self) -> &str;
        fn description(&self) -> &str;
        fn run(&self, param: &str) -> ToolResult;

        fn is_read_only(&self) -> bool {
            true
        }

        fn param_hint(&self) -> &str {
            "<text>"
        }
    }

    /// Công cụ cộng số nguyên an toàn chống tràn `i64`.
    pub struct CalculatorTool;

    impl Tool for CalculatorTool {
        fn name(&self) -> &str {
            "sum_all"
        }

        fn description(&self) -> &str {
            "Cộng các số nguyên cách nhau bởi dấu phẩy. Ví dụ: \"3,4,5\""
        }

        fn param_hint(&self) -> &str {
            "n1,n2,..."
        }

        fn run(&self, param: &str) -> ToolResult {
            let trimmed = param.trim();
            if trimmed.is_empty() {
                return ToolResult::Failed("Tham số rỗng; cần ít nhất một số nguyên".to_string());
            }
            let mut sum: i64 = 0;
            for part in trimmed.split(',') {
                let token = part.trim();
                let n = match token.parse::<i64>() {
                    Ok(n) => n,
                    Err(_) => return ToolResult::Failed(format!("{token:?} không phải số")),
                };
                sum = match sum.checked_add(n) {
                    Some(s) => s,
                    None => return ToolResult::Failed("Tổng bị tràn số i64".to_string()),
                };
            }
            ToolResult::Finished(sum.to_string())
        }
    }

    /// Công cụ tra cứu từ khóa trong kho tri thức nội bộ.
    pub struct LookupTool {
        pub store: HashMap<String, String>,
    }

    impl Tool for LookupTool {
        fn name(&self) -> &str {
            "lookup"
        }

        fn description(&self) -> &str {
            "Tra cứu định nghĩa một thuật ngữ trong kho tri thức."
        }

        fn param_hint(&self) -> &str {
            "<term>"
        }

        fn run(&self, param: &str) -> ToolResult {
            let key = param.trim();
            match self.store.get(key) {
                Some(v) => ToolResult::Finished(v.clone()),
                None => ToolResult::Failed(format!("Không tìm thấy {key:?}")),
            }
        }
    }

    /// Công cụ truy vấn đồ thị tri thức nhiều bước bên trong vòng lặp tác tử.
    pub struct GraphQueryTool {
        pub graph: KnowledgeGraph,
        pub default_depth: usize,
        pub max_nodes: usize,
    }

    impl Tool for GraphQueryTool {
        fn name(&self) -> &str {
            "graph_query"
        }

        fn description(&self) -> &str {
            "Truy xuất lan tỏa nhiều bước trên đồ thị tri thức. Cú pháp: \"Entity\" hoặc \"Entity@depth\"."
        }

        fn param_hint(&self) -> &str {
            "Entity[@depth]"
        }

        fn run(&self, param: &str) -> ToolResult {
            let trimmed = param.trim();
            if trimmed.is_empty() {
                return ToolResult::Failed("Cần chỉ định tên thực thể bắt đầu".to_string());
            }
            let (entity, depth) = match trimmed.split_once('@') {
                Some((e, d)) => match d.trim().parse::<usize>() {
                    Ok(parsed) => (e.trim(), parsed.min(6)),
                    Err(_) => {
                        return ToolResult::Failed(format!(
                            "Độ sâu {d:?} không hợp lệ; dùng số nguyên không âm"
                        ));
                    }
                },
                None => (trimmed, self.default_depth),
            };
            let hits = self
                .graph
                .spread_retrieve_hits(entity, depth, self.max_nodes.max(1));
            if hits.is_empty() {
                return ToolResult::Failed(format!(
                    "Không tìm thấy thực thể {entity:?} trong đồ thị"
                ));
            }
            let lines: Vec<String> = hits
                .into_iter()
                .map(|h| {
                    if h.path.is_empty() {
                        format!("[hop {}] {}: {}", h.hop, h.entity, h.description)
                    } else {
                        format!(
                            "[hop {}] {}: {} ({})",
                            h.hop,
                            h.entity,
                            h.description,
                            h.path.join(" -> ")
                        )
                    }
                })
                .collect();
            ToolResult::Finished(lines.join("\n"))
        }
    }

    /// Công cụ mô phỏng ghi nhật ký kiểm toán có tác dụng phụ (`is_read_only = false`),
    /// dùng để kiểm chứng rào chắn chính sách chỉ-đọc của `Harness`.
    pub struct AuditNoteTool {
        entries: Mutex<Vec<String>>,
    }

    impl Default for AuditNoteTool {
        fn default() -> Self {
            Self::new()
        }
    }

    impl AuditNoteTool {
        pub fn new() -> Self {
            Self {
                entries: Mutex::new(Vec::new()),
            }
        }

        pub fn snapshot(&self) -> Vec<String> {
            self.entries.lock().map(|g| g.clone()).unwrap_or_default()
        }
    }

    impl Tool for AuditNoteTool {
        fn name(&self) -> &str {
            "append_audit"
        }

        fn description(&self) -> &str {
            "Ghi một dòng ghi chú kiểm toán vào sổ sự kiện."
        }

        fn is_read_only(&self) -> bool {
            false
        }

        fn param_hint(&self) -> &str {
            "<note>"
        }

        fn run(&self, param: &str) -> ToolResult {
            let trimmed = param.trim();
            if trimmed.is_empty() {
                return ToolResult::Failed("Nội dung ghi chú kiểm toán rỗng".to_string());
            }
            match self.entries.lock() {
                Ok(mut guard) => {
                    guard.push(trimmed.to_string());
                    ToolResult::Finished(format!("Đã ghi mục #{}", guard.len()))
                }
                Err(_) => ToolResult::Failed("Sổ ghi chú kiểm toán bị nhiễm độc khóa".to_string()),
            }
        }
    }

    fn truncate_utf8_chars(text: &str, max_chars: usize) -> String {
        if max_chars == usize::MAX || text.chars().count() <= max_chars {
            return text.to_string();
        }
        let byte_end = text
            .char_indices()
            .nth(max_chars)
            .map(|(idx, _)| idx)
            .unwrap_or(text.len());
        format!("{}...[TRUNCATED]", &text[..byte_end])
    }

    /// Bộ khung (harness) giữ danh sách trắng công cụ, ép ranh giới quyền chỉ-đọc,
    /// giới hạn độ dài đầu ra và áp đặt ngân sách lượt/token.
    pub struct Harness {
        tools: Vec<Box<dyn Tool>>,
        pub max_calls: usize,
        max_tokens: usize,
        max_output_chars: usize,
        read_only_only: bool,
    }

    impl Harness {
        pub fn new(max_calls: usize) -> Self {
            Self {
                tools: Vec::new(),
                max_calls,
                max_tokens: usize::MAX,
                max_output_chars: usize::MAX,
                read_only_only: false,
            }
        }

        pub fn with_token_budget(mut self, max_tokens: usize) -> Self {
            self.max_tokens = max_tokens;
            self
        }

        pub fn with_output_char_cap(mut self, max_chars: usize) -> Result<Self, HarnessError> {
            if max_chars == 0 {
                return Err(HarnessError::ZeroOutputCap);
            }
            self.max_output_chars = max_chars;
            Ok(self)
        }

        pub fn with_read_only_policy(mut self, read_only_only: bool) -> Self {
            self.read_only_only = read_only_only;
            self
        }

        pub fn register(mut self, tool: Box<dyn Tool>) -> Self {
            let name = tool.name().trim();
            if !name.is_empty() && !self.tools.iter().any(|t| t.name() == name) {
                self.tools.push(tool);
            }
            self
        }

        pub fn register_checked(&mut self, tool: Box<dyn Tool>) -> Result<(), HarnessError> {
            let name = tool.name().trim().to_string();
            if name.is_empty() {
                return Err(HarnessError::EmptyToolName);
            }
            if self.tools.iter().any(|t| t.name() == name) {
                return Err(HarnessError::DuplicateToolName(name));
            }
            self.tools.push(tool);
            Ok(())
        }

        pub fn allows(&self, name: &str) -> bool {
            self.tools.iter().any(|t| t.name() == name)
        }

        pub fn tool_count(&self) -> usize {
            self.tools.len()
        }

        pub fn max_tokens(&self) -> usize {
            self.max_tokens
        }

        pub fn max_output_chars(&self) -> usize {
            self.max_output_chars
        }

        pub fn is_read_only_only(&self) -> bool {
            self.read_only_only
        }

        /// Bản mô tả công cụ để nhét vào ngữ cảnh — giao diện tác tử nhìn thấy.
        pub fn tool_catalog(&self) -> String {
            self.tools
                .iter()
                .map(|t| format!("- {}: {}", t.name(), t.description()))
                .collect::<Vec<_>>()
                .join("\n")
        }

        /// Danh mục chi tiết kèm quyền chỉ-đọc `[RO]` / ghi `[RW]` và gợi ý tham số.
        pub fn tool_catalog_detailed(&self) -> String {
            self.tools
                .iter()
                .map(|t| {
                    let mode = if t.is_read_only() { "RO" } else { "RW" };
                    format!(
                        "- {} [{}] ({}): {}",
                        t.name(),
                        mode,
                        t.param_hint(),
                        t.description()
                    )
                })
                .collect::<Vec<_>>()
                .join("\n")
        }

        /// Thực thi công cụ theo danh sách trắng, ép chính sách chỉ-đọc và cắt đầu ra an toàn UTF-8.
        pub fn call(&self, name: &str, param: &str) -> ToolResult {
            let Some(tool) = self.tools.iter().find(|t| t.name() == name) else {
                return ToolResult::Failed(format!(
                    "Công cụ {name:?} không tồn tại trong bộ khung"
                ));
            };
            if self.read_only_only && !tool.is_read_only() {
                return ToolResult::Failed(format!(
                    "Công cụ ghi {name:?} bị chặn bởi chính sách chỉ-đọc"
                ));
            }
            match tool.run(param) {
                ToolResult::Finished(out) => {
                    ToolResult::Finished(truncate_utf8_chars(&out, self.max_output_chars))
                }
                ToolResult::Failed(err) => {
                    ToolResult::Failed(truncate_utf8_chars(&err, self.max_output_chars))
                }
            }
        }
    }
}

pub mod agent_loop {
    use crate::context::estimate_tokens;
    use crate::harness::{Harness, ToolResult};
    use std::collections::HashSet;

    /// Hành động mà bộ não tác tử trả về sau mỗi lượt quan sát.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum Action {
        CallTool { name: String, param: String },
        Answer(String),
    }

    /// Giao ước trừu tượng cho "bộ não" quyết định hành động của tác tử.
    pub trait Brain {
        fn decide(&self, task: &str, history: &[String]) -> Action;
    }

    /// Lý do dừng tường minh của vòng lặp tác tử (4 cái phanh bảo vệ).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum StopReason {
        Done,
        OutOfCalls,
        LoopDetected,
        OutOfTokens,
    }

    /// Kết quả đầu ra và nhật ký từng bước của một phiên chạy vòng lặp tác tử.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct LoopResult {
        pub answer: Option<String>,
        pub num_steps: usize,
        pub stop_reason: StopReason,
        pub log: Vec<String>,
    }

    /// Báo cáo mở rộng gồm thống kê token và số lượt gọi công cụ/lỗi.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct LoopMetrics {
        pub result: LoopResult,
        pub used_tokens: usize,
        pub tool_calls: usize,
        pub failed_calls: usize,
    }

    /// Vòng lặp tác tử kèm đầy đủ 4 cơ chế phanh:
    /// hoàn thành, ngân sách lượt gọi, phát hiện lặp y hệt, và trần ngân sách token.
    pub fn run_agent_loop_with_metrics(
        task: &str,
        brain: &dyn Brain,
        harness: &Harness,
    ) -> LoopMetrics {
        let mut history: Vec<String> = Vec::new();
        let mut seen: HashSet<String> = HashSet::new();
        let mut used_tokens = 0usize;
        let mut tool_calls = 0usize;
        let mut failed_calls = 0usize;

        for step in 1..=harness.max_calls {
            match brain.decide(task, &history) {
                Action::Answer(ans) => {
                    used_tokens = used_tokens.saturating_add(estimate_tokens(&ans));
                    history.push(format!("[{step}] TRẢ LỜI: {ans}"));
                    if used_tokens > harness.max_tokens() {
                        return LoopMetrics {
                            result: LoopResult {
                                answer: None,
                                num_steps: step,
                                stop_reason: StopReason::OutOfTokens,
                                log: history,
                            },
                            used_tokens,
                            tool_calls,
                            failed_calls,
                        };
                    }
                    return LoopMetrics {
                        result: LoopResult {
                            answer: Some(ans),
                            num_steps: step,
                            stop_reason: StopReason::Done,
                            log: history,
                        },
                        used_tokens,
                        tool_calls,
                        failed_calls,
                    };
                }
                Action::CallTool { name, param } => {
                    let call_key = format!("{name}::{param}");
                    if !seen.insert(call_key.clone()) {
                        history.push(format!("[{step}] PHÁT HIỆN LẶP: {call_key}"));
                        return LoopMetrics {
                            result: LoopResult {
                                answer: None,
                                num_steps: step,
                                stop_reason: StopReason::LoopDetected,
                                log: history,
                            },
                            used_tokens,
                            tool_calls,
                            failed_calls,
                        };
                    }

                    tool_calls += 1;
                    let result = harness.call(&name, &param);
                    let entry = match result {
                        ToolResult::Finished(v) => format!("[{step}] {name}({param}) -> {v}"),
                        ToolResult::Failed(e) => {
                            failed_calls += 1;
                            format!("[{step}] {name}({param}) -> LỖI: {e}")
                        }
                    };
                    used_tokens = used_tokens.saturating_add(estimate_tokens(
                        entry.split(" -> ").nth(1).unwrap_or(&entry),
                    ));
                    history.push(entry);

                    if used_tokens > harness.max_tokens() {
                        return LoopMetrics {
                            result: LoopResult {
                                answer: None,
                                num_steps: step,
                                stop_reason: StopReason::OutOfTokens,
                                log: history,
                            },
                            used_tokens,
                            tool_calls,
                            failed_calls,
                        };
                    }
                }
            }
        }

        LoopMetrics {
            result: LoopResult {
                answer: None,
                num_steps: harness.max_calls,
                stop_reason: StopReason::OutOfCalls,
                log: history,
            },
            used_tokens,
            tool_calls,
            failed_calls,
        }
    }

    /// API rút gọn cho vòng lặp tác tử chuẩn.
    pub fn run_agent_loop(task: &str, brain: &dyn Brain, harness: &Harness) -> LoopResult {
        run_agent_loop_with_metrics(task, brain, harness).result
    }
}

pub mod brains {
    use crate::agent_loop::{Action, Brain};

    /// Bộ não giả tất định theo kịch bản định sẵn — dùng kiểm thử hồi quy ổn định 100%.
    pub struct FakeBrain {
        pub scenarios: Vec<Action>,
    }

    impl Brain for FakeBrain {
        fn decide(&self, _task: &str, history: &[String]) -> Action {
            self.scenarios
                .get(history.len())
                .cloned()
                .unwrap_or_else(|| Action::Answer("Hết kịch bản".to_string()))
        }
    }

    /// Bộ não giả thông minh biết đọc thông điệp `LỖI:` trong lịch sử để tự sửa tham số
    /// ở lượt tiếp theo — minh họa nguyên lý "trả lỗi có nội dung thay vì panic".
    pub struct SelfCorrectingBrain;

    impl Brain for SelfCorrectingBrain {
        fn decide(&self, _task: &str, history: &[String]) -> Action {
            if history.is_empty() {
                return Action::CallTool {
                    name: "sum_all".into(),
                    param: "10,bad".into(),
                };
            }
            let last = history.last().map(String::as_str).unwrap_or("");
            if last.contains("LỖI:") {
                return Action::CallTool {
                    name: "sum_all".into(),
                    param: "10,32".into(),
                };
            }
            if let Some(val) = last.split(" -> ").nth(1) {
                return Action::Answer(format!("Đã tự sửa lỗi và tính đúng tổng = {val}"));
            }
            Action::Answer("Không thể xử lý lịch sử".into())
        }
    }

    /// Bộ não giả nối GraphRAG vào vòng lặp tác tử: gọi `graph_query` rồi tổng hợp đáp án.
    pub struct GraphAssistantBrain {
        pub start_entity: String,
        pub depth: usize,
    }

    impl Brain for GraphAssistantBrain {
        fn decide(&self, task: &str, history: &[String]) -> Action {
            if history.is_empty() {
                return Action::CallTool {
                    name: "graph_query".into(),
                    param: format!("{}@{}", self.start_entity, self.depth),
                };
            }
            let observation = history.last().map(String::as_str).unwrap_or("");
            if observation.contains("Warehouse") {
                Action::Answer(format!(
                    "Nhiệm vụ ({task}) đã tìm ra điểm đích nhiều bước: Warehouse."
                ))
            } else {
                Action::Answer(format!(
                    "Không tìm thấy kho từ nút khởi đầu {} ở độ sâu {}.",
                    self.start_entity, self.depth
                ))
            }
        }
    }
}

use std::collections::HashMap;

pub use agent_loop::{
    Action, Brain, LoopMetrics, LoopResult, StopReason, run_agent_loop, run_agent_loop_with_metrics,
};
pub use brains::{FakeBrain, GraphAssistantBrain, SelfCorrectingBrain};
pub use context::{
    ContextChunk, ContextError, ContextPack, PackingOrder, PackingStrategy, WindowBudget,
    estimate_tokens, lost_in_middle_order, pack_context, prefix_stable_order, try_pack_context,
};
pub use graph::{GraphHit, KnowledgeGraph};
pub use harness::{
    AuditNoteTool, CalculatorTool, GraphQueryTool, Harness, HarnessError, LookupTool, Tool,
    ToolResult,
};

fn build_demo_graph() -> KnowledgeGraph {
    let mut g = KnowledgeGraph::new();
    g.add_entity("Order", "Đơn hàng của khách");
    g.add_entity("Customer", "Người mua");
    g.add_entity("Payment", "Giao dịch trừ tiền");
    g.add_entity("Shipment", "Phiếu giao hàng");
    g.add_entity("Warehouse", "Kho hàng vật lý");
    g.add_entity("SupplierX", "Nhà cung cấp linh kiện X");
    g.add_relation("Order", "belongs_to", "Customer");
    g.add_relation("Order", "paid_by", "Payment");
    g.add_relation("Order", "creates", "Shipment");
    g.add_relation("Shipment", "ships_from", "Warehouse");
    g.add_relation("Warehouse", "supplied_by", "SupplierX");
    g
}

fn main() {
    println!("═══════════════════════════════════════════════════════════════");
    println!("   KỸ NGHỆ NGỮ CẢNH · BỘ KHUNG · VÒNG LẶP · ĐỒ THỊ TRI THỨC    ");
    println!("═══════════════════════════════════════════════════════════════");

    // ---- 1. CONTEXT ENGINEERING ----
    println!("\n1. KỸ NGHỆ NGỮ CẢNH — đối chiếu Tham lam vs Quy hoạch động");
    let window = WindowBudget::new(4_096, 1_024).expect("ngân sách cửa sổ hợp lệ");
    println!(
        "   Cửa sổ mô hình {} tok, dự trữ đầu ra {} tok -> khả dụng {} tok",
        window.model_limit,
        window.output_reserve,
        window.available_input()
    );

    let chunks = vec![
        ContextChunk::pinned("safety_rules", "Không tiết lộ khóa bí mật", 50, 0.3),
        ContextChunk::new("doc_A", "Tài liệu thiết kế chính", 800, 0.90),
        ContextChunk::new("doc_B", "Ghi chú ngắn", 200, 0.85),
        ContextChunk::new("doc_C", "Nhật ký quá khổ", 2000, 0.95),
        ContextChunk::new("old_chat_history", "Hội thoại cũ", 900, 0.10),
    ];
    let greedy_pack = pack_context(chunks.clone(), 1000);
    let dp_pack = try_pack_context(
        chunks,
        1000,
        PackingStrategy::OptimalKnapsackDp,
        PackingOrder::PrefixStable,
    )
    .expect("dữ liệu hợp lệ");
    println!(
        "   [Tham lam] Dùng {} / 1000 token, tổng lq = {:.2}, nhãn = {:?}",
        greedy_pack.total_tokens,
        greedy_pack.total_relevance(),
        greedy_pack.labels()
    );
    println!(
        "   [DP 0/1  ] Dùng {} / 1000 token, tổng lq = {:.2}, nhãn = {:?}",
        dp_pack.total_tokens,
        dp_pack.total_relevance(),
        dp_pack.labels()
    );

    // ---- 2 & 3. HARNESS + LOOP ----
    println!("\n2-3. BỘ KHUNG & VÒNG LẶP TÁC TỬ");
    let mut store = HashMap::new();
    store.insert(
        "Rust".to_string(),
        "Ngôn ngữ hệ thống an toàn bộ nhớ".to_string(),
    );
    let graph = build_demo_graph();
    let audit_tool = AuditNoteTool::new();
    let _ = audit_tool.run("Khởi tạo phiên demo");

    let mut harness = Harness::new(5)
        .with_token_budget(500)
        .with_output_char_cap(400)
        .expect("cap > 0")
        .with_read_only_policy(true)
        .register(Box::new(CalculatorTool))
        .register(Box::new(LookupTool { store }))
        .register(Box::new(GraphQueryTool {
            graph: graph.clone(),
            default_depth: 2,
            max_nodes: 16,
        }));
    harness
        .register_checked(Box::new(audit_tool))
        .expect("tên công cụ chưa trùng");

    println!("   Danh mục công cụ:\n{}", harness.tool_catalog_detailed());

    let brain = FakeBrain {
        scenarios: vec![
            Action::CallTool {
                name: "lookup".into(),
                param: "Rust".into(),
            },
            Action::CallTool {
                name: "sum_all".into(),
                param: "10,20,12".into(),
            },
            Action::Answer("Rust là ngôn ngữ hệ thống; tổng là 42.".into()),
        ],
    };
    let metrics = run_agent_loop_with_metrics("Tra cứu Rust rồi cộng 10+20+12", &brain, &harness);
    for d in &metrics.result.log {
        println!("   {d}");
    }
    println!(
        "   Dừng: {:?} sau {} bước | {} token đã ghi",
        metrics.result.stop_reason, metrics.result.num_steps, metrics.used_tokens
    );

    // Tác tử tự sửa lỗi nhờ thông điệp ToolResult::Failed có ý nghĩa
    let self_fix = run_agent_loop("Tính tổng an toàn", &SelfCorrectingBrain, &harness);
    println!(
        "   [Tự sửa lỗi] {:?} -> {:?}",
        self_fix.stop_reason, self_fix.answer
    );

    // Tác tử kẹt gọi lặp
    let stuck_brain = FakeBrain {
        scenarios: vec![
            Action::CallTool {
                name: "lookup".into(),
                param: "X".into(),
            },
            Action::CallTool {
                name: "lookup".into(),
                param: "X".into(),
            },
        ],
    };
    let result2 = run_agent_loop("nhiệm vụ hỏng", &stuck_brain, &harness);
    println!(
        "   [Tác tử kẹt] dừng vì: {:?} sau {} bước",
        result2.stop_reason, result2.num_steps
    );

    // ---- 4. GRAPH ENGINEERING + TÍCH HỢP VÒNG LẶP ----
    println!("\n4. ĐỒ THỊ TRI THỨC & TÁC TỬ GRAPHRAG");
    for line in graph.spread_retrieve("Order", 2) {
        println!("   {line}");
    }
    let path = graph.shortest_path("Order", "Warehouse");
    println!("   Đường ngắn nhất Order -> Warehouse: {:?}", path);
    println!(
        "   Ảnh hưởng ngược từ SupplierX: {:?}",
        graph.reverse_impact("SupplierX", 3)
    );

    let graph_chunks = graph.retrieve_as_context_chunks("Order", 2, 10, 0.9);
    let graph_pack = pack_context(graph_chunks, 200);
    println!(
        "   Đóng gói GraphRAG vào ngữ cảnh: {} / 200 token ({:?})",
        graph_pack.total_tokens,
        graph_pack.labels()
    );

    let graph_agent = GraphAssistantBrain {
        start_entity: "Order".into(),
        depth: 2,
    };
    let g_res = run_agent_loop("Tìm kho xuất của đơn Order", &graph_agent, &harness);
    println!("   [Tác tử đồ thị] {:?}", g_res.answer);

    println!("\n═══════════════════════════════════════════════════════════════");
    println!("  NGỮ CẢNH LÀ TÀI NGUYÊN · VÒNG LẶP PHẢI CÓ PHANH · CÔNG CỤ LÀ HỢP ĐỒNG ");
    println!("═══════════════════════════════════════════════════════════════");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chunk(label: &str, token: usize, relevance: f64, pinned: bool) -> ContextChunk {
        ContextChunk {
            label: label.into(),
            content: "x".into(),
            token,
            relevance,
            pinned,
        }
    }

    #[test]
    fn t01_utf8_aware_token_estimator_distinguishes_ascii_and_vietnamese() {
        assert_eq!(estimate_tokens(""), 0);
        // 8 byte ASCII -> div_ceil(4) = 2 token
        assert_eq!(estimate_tokens("Rust2024"), 2);
        // 4 chữ 'ệ' = 12 byte non-ASCII -> div_ceil(2) = 6 token (gấp đôi 12/4)
        assert_eq!(estimate_tokens("ệệệệ"), 6);
    }

    #[test]
    fn t02_window_budget_reserves_output_and_rejects_invalid_bounds() {
        assert_eq!(
            WindowBudget::new(1000, 0),
            Err(ContextError::InvalidWindowBudget {
                model_limit: 1000,
                output_reserve: 0
            })
        );
        assert_eq!(
            WindowBudget::new(1000, 1000),
            Err(ContextError::InvalidWindowBudget {
                model_limit: 1000,
                output_reserve: 1000
            })
        );
        let budget = WindowBudget::new(8192, 2048).unwrap();
        assert_eq!(budget.available_input(), 6144);
    }

    #[test]
    fn t03_context_never_exceeds_budget_and_prevents_overflow() {
        let list = vec![
            chunk("a", 400, 0.9, false),
            chunk("b", 400, 0.8, false),
            chunk("c", 400, 0.7, false),
            chunk("huge", usize::MAX, 1.0, false),
        ];
        let g = pack_context(list, 1000);
        assert!(g.total_tokens <= 1000);
        assert_eq!(g.chunks.len(), 2);
        assert_eq!(g.dropped_count, 2);
    }

    #[test]
    fn t04_pinned_items_stay_at_front_even_with_low_relevance() {
        let list = vec![
            chunk("rules", 10, 0.05, true),
            chunk("a", 10, 0.9, false),
            chunk("b", 10, 0.8, false),
            chunk("c", 10, 0.5, false),
        ];
        let pack = pack_context(list, 100);
        assert_eq!(pack.chunks[0].label, "rules");
        assert_eq!(pack.chunks[1].label, "a");
        assert_eq!(pack.chunks.last().unwrap().label, "b");
    }

    #[test]
    fn t05_ranks_by_value_density_not_raw_score() {
        let list = vec![
            chunk("large", 900, 0.9, false),
            chunk("small", 90, 0.5, false),
        ];
        let g = pack_context(list, 500);
        assert_eq!(g.labels(), vec!["small"]);
    }

    #[test]
    fn t06_optimal_knapsack_dp_beats_greedy_density_when_budget_fits_large_chunk() {
        // Greedy chọn doc_B (mật độ 0.85/200) -> 0.85; DP chọn doc_A (800 tok) -> 0.90!
        let list = vec![
            chunk("safety", 50, 0.30, true),
            chunk("doc_A", 800, 0.90, false),
            chunk("doc_B", 200, 0.85, false),
        ];
        let greedy = try_pack_context(
            list.clone(),
            1000,
            PackingStrategy::GreedyDensity,
            PackingOrder::PrefixStable,
        )
        .unwrap();
        let dp = try_pack_context(
            list,
            1000,
            PackingStrategy::OptimalKnapsackDp,
            PackingOrder::PrefixStable,
        )
        .unwrap();
        assert_eq!(greedy.labels(), vec!["safety", "doc_B"]);
        assert_eq!(dp.labels(), vec!["safety", "doc_A"]);
        assert!(dp.total_relevance() > greedy.total_relevance());
    }

    #[test]
    fn t07_try_pack_context_rejects_invalid_chunks_and_oversized_pins() {
        let empty = vec![chunk(" ", 10, 0.5, false)];
        assert_eq!(
            try_pack_context(
                empty,
                100,
                PackingStrategy::GreedyDensity,
                PackingOrder::LostInMiddle
            ),
            Err(ContextError::EmptyLabel)
        );

        let nan_rel = vec![chunk("ok", 10, f64::NAN, false)];
        assert!(matches!(
            try_pack_context(
                nan_rel,
                100,
                PackingStrategy::GreedyDensity,
                PackingOrder::LostInMiddle
            ),
            Err(ContextError::InvalidRelevance(_))
        ));

        let too_big_pin = vec![chunk("sys", 120, 1.0, true)];
        assert_eq!(
            try_pack_context(
                too_big_pin,
                100,
                PackingStrategy::GreedyDensity,
                PackingOrder::PrefixStable
            ),
            Err(ContextError::PinnedExceedsBudget {
                pinned_tokens: 120,
                budget: 100
            })
        );
    }

    #[test]
    fn t08_lost_in_middle_vs_prefix_stable_ordering() {
        let list = vec![
            chunk("c_mid", 1, 0.5, false),
            chunk("a_top", 1, 0.9, false),
            chunk("b_sec", 1, 0.8, false),
        ];
        let u_shape = lost_in_middle_order(list.clone());
        assert_eq!(u_shape[0].label, "a_top");
        assert_eq!(u_shape[1].label, "c_mid");
        assert_eq!(u_shape[2].label, "b_sec");

        let stable = prefix_stable_order(list);
        assert_eq!(stable[0].label, "a_top");
        assert_eq!(stable[1].label, "b_sec");
        assert_eq!(stable[2].label, "c_mid");
    }

    #[test]
    fn t09_calculator_tool_handles_negatives_empty_invalid_and_overflow() {
        let tool = CalculatorTool;
        assert_eq!(tool.run("1, -2, 3"), ToolResult::Finished("2".into()));
        assert!(matches!(tool.run("   "), ToolResult::Failed(_)));
        assert!(matches!(tool.run("1,x"), ToolResult::Failed(_)));
        let overflow_input = format!("{},1", i64::MAX);
        assert!(matches!(tool.run(&overflow_input), ToolResult::Failed(_)));
    }

    #[test]
    fn t10_lookup_tool_trims_whitespace_and_reports_missing_keys() {
        let mut store = HashMap::new();
        store.insert("ownership".into(), "quyền sở hữu".into());
        let tool = LookupTool { store };
        assert_eq!(
            tool.run("  ownership "),
            ToolResult::Finished("quyền sở hữu".into())
        );
        assert!(!tool.run("missing").is_finished());
    }

    #[test]
    fn t11_harness_enforces_whitelist_and_checked_registration() {
        let mut harness = Harness::new(3).register(Box::new(CalculatorTool));
        assert!(harness.allows("sum_all"));
        assert!(!harness.allows("format_disk"));
        assert_eq!(harness.tool_count(), 1);
        assert!(matches!(
            harness.call("format_disk", "/"),
            ToolResult::Failed(_)
        ));
        assert_eq!(
            harness.register_checked(Box::new(CalculatorTool)),
            Err(HarnessError::DuplicateToolName("sum_all".into()))
        );
    }

    #[test]
    fn t12_harness_read_only_policy_blocks_mutating_tools() {
        let audit = AuditNoteTool::new();
        assert!(!audit.is_read_only());
        let mut harness_ro = Harness::new(3).with_read_only_policy(true);
        harness_ro.register_checked(Box::new(audit)).unwrap();
        let blocked = harness_ro.call("append_audit", "delete prod");
        assert!(matches!(blocked, ToolResult::Failed(ref msg) if msg.contains("chỉ-đọc")));

        let audit_rw = AuditNoteTool::new();
        let harness_rw = Harness::new(3).register(Box::new(audit_rw));
        assert_eq!(
            harness_rw.call("append_audit", "hợp lệ"),
            ToolResult::Finished("Đã ghi mục #1".into())
        );
    }

    #[test]
    fn t13_harness_truncates_huge_tool_output_on_utf8_char_boundary() {
        assert_eq!(
            Harness::new(1).with_output_char_cap(0).err(),
            Some(HarnessError::ZeroOutputCap)
        );
        let mut store = HashMap::new();
        store.insert("vn".into(), "Tiếng Việt có dấu rất dài".into());
        let harness = Harness::new(2)
            .with_output_char_cap(10)
            .unwrap()
            .register(Box::new(LookupTool { store }));
        let res = harness.call("lookup", "vn");
        assert_eq!(res, ToolResult::Finished("Tiếng Việt...[TRUNCATED]".into()));
    }

    #[test]
    fn t14_loop_stops_on_completion_with_accurate_metrics() {
        let harness = Harness::new(5).register(Box::new(CalculatorTool));
        let brain = FakeBrain {
            scenarios: vec![
                Action::CallTool {
                    name: "sum_all".into(),
                    param: "40,2".into(),
                },
                Action::Answer("42".into()),
            ],
        };
        let m = run_agent_loop_with_metrics("nv", &brain, &harness);
        assert_eq!(m.result.stop_reason, StopReason::Done);
        assert_eq!(m.result.answer.as_deref(), Some("42"));
        assert_eq!(m.result.num_steps, 2);
        assert_eq!(m.tool_calls, 1);
        assert_eq!(m.failed_calls, 0);
        assert!(m.used_tokens >= 2);
    }

    #[test]
    fn t15_loop_stops_when_out_of_calls_including_zero_budget() {
        let zero_harness = Harness::new(0).register(Box::new(CalculatorTool));
        let brain = FakeBrain {
            scenarios: vec![Action::Answer("42".into())],
        };
        let zero_res = run_agent_loop("nv", &brain, &zero_harness);
        assert_eq!(zero_res.stop_reason, StopReason::OutOfCalls);
        assert_eq!(zero_res.num_steps, 0);

        let harness = Harness::new(3).register(Box::new(CalculatorTool));
        let endless = FakeBrain {
            scenarios: (1..=6)
                .map(|i| Action::CallTool {
                    name: "sum_all".into(),
                    param: i.to_string(),
                })
                .collect(),
        };
        let res = run_agent_loop("nv", &endless, &harness);
        assert_eq!(res.stop_reason, StopReason::OutOfCalls);
        assert_eq!(res.num_steps, 3);
    }

    #[test]
    fn t16_loop_detects_stuck_agent_early() {
        let harness = Harness::new(50).register(Box::new(CalculatorTool));
        let stuck = FakeBrain {
            scenarios: vec![
                Action::CallTool {
                    name: "sum_all".into(),
                    param: "1".into(),
                },
                Action::CallTool {
                    name: "sum_all".into(),
                    param: "1".into(),
                },
            ],
        };
        let res = run_agent_loop("nv", &stuck, &harness);
        assert_eq!(res.stop_reason, StopReason::LoopDetected);
        assert_eq!(res.num_steps, 2);
    }

    #[test]
    fn t17_loop_stops_on_token_budget_brake_for_bulky_tool_outputs() {
        let mut store = HashMap::new();
        store.insert("a".into(), "x".repeat(400)); // 100 token
        store.insert("b".into(), "y".repeat(400)); // 100 token
        let harness = Harness::new(10)
            .with_token_budget(150)
            .register(Box::new(LookupTool { store }));
        let brain = FakeBrain {
            scenarios: vec![
                Action::CallTool {
                    name: "lookup".into(),
                    param: "a".into(),
                },
                Action::CallTool {
                    name: "lookup".into(),
                    param: "b".into(),
                },
                Action::Answer("không kịp tới đây".into()),
            ],
        };
        let m = run_agent_loop_with_metrics("nv", &brain, &harness);
        assert_eq!(m.result.stop_reason, StopReason::OutOfTokens);
        assert_eq!(m.result.num_steps, 2);
        assert_eq!(m.used_tokens, 200);
        assert_eq!(m.result.answer, None);
    }

    #[test]
    fn t18_self_correcting_brain_recovers_from_tool_failure() {
        let harness = Harness::new(5).register(Box::new(CalculatorTool));
        let m = run_agent_loop_with_metrics("cộng số", &SelfCorrectingBrain, &harness);
        assert_eq!(m.result.stop_reason, StopReason::Done);
        assert_eq!(m.failed_calls, 1);
        assert_eq!(m.tool_calls, 2);
        assert!(m.result.answer.unwrap().contains("42"));
    }

    #[test]
    fn t19_graph_retrieval_respects_depth_and_unknown_start() {
        let mut g = KnowledgeGraph::new();
        g.add_entity("A", "a");
        g.add_entity("B", "b");
        g.add_entity("C", "c");
        g.add_entity("D", "d");
        g.add_relation("A", "r1", "B");
        g.add_relation("B", "r2", "C");
        g.add_relation("C", "r3", "D");

        assert!(g.spread_retrieve("UNKNOWN", 3).is_empty());
        assert_eq!(g.spread_retrieve("A", 0), vec!["A: a"]);

        let depth1 = g.spread_retrieve("A", 1);
        assert!(depth1.iter().any(|s| s.starts_with("B:")));
        assert!(!depth1.iter().any(|s| s.starts_with("C:")));

        let depth2 = g.spread_retrieve("A", 2);
        assert!(depth2.iter().any(|s| s.starts_with("C:")));
        assert!(!depth2.iter().any(|s| s.starts_with("D:")));
    }

    #[test]
    fn t20_graph_walk_terminates_deterministically_on_cycles() {
        let mut g = KnowledgeGraph::new();
        g.add_entity("A", "a");
        g.add_entity("B", "b");
        g.add_relation("A", "r", "B");
        g.add_relation("B", "r", "A");
        let r1 = g.spread_retrieve("A", 10);
        let r2 = g.spread_retrieve("A", 10);
        assert_eq!(r1, r2);
        assert!(r1.len() < 10);
    }

    #[test]
    fn t21_graph_hits_enforce_max_nodes_and_preserve_provenance_paths() {
        let g = build_demo_graph();
        assert_eq!(g.entity_count(), 6);
        assert_eq!(g.relation_count(), 5);

        let limited = g.spread_retrieve_hits("Order", 3, 2);
        assert_eq!(limited.len(), 2);

        let hits = g.spread_retrieve_hits("Order", 2, 10);
        let wh = hits.iter().find(|h| h.entity == "Warehouse").unwrap();
        assert_eq!(wh.hop, 2);
        assert_eq!(
            wh.path,
            vec![
                "Order --creates--> Shipment",
                "Shipment --ships_from--> Warehouse"
            ]
        );
    }

    #[test]
    fn t22_graph_shortest_path_and_reverse_impact_trace_multi_hop() {
        let g = build_demo_graph();
        assert_eq!(g.shortest_path("Order", "Order"), Some(vec![]));
        assert_eq!(g.shortest_path("Customer", "Warehouse"), None);
        assert_eq!(
            g.shortest_path("Order", "Warehouse"),
            Some(vec![
                ("Order".into(), "creates".into(), "Shipment".into()),
                ("Shipment".into(), "ships_from".into(), "Warehouse".into()),
            ])
        );
        let impacted = g.reverse_impact("SupplierX", 3);
        assert_eq!(impacted, vec!["Warehouse", "Shipment", "Order"]);
    }

    #[test]
    fn t23_graph_chunks_integrate_cleanly_with_context_packer() {
        let g = build_demo_graph();
        let mut chunks = g.retrieve_as_context_chunks("Order", 2, 10, 0.9);
        chunks.push(ContextChunk::pinned("policy", "Không lộ PII", 8, 0.1));
        let pack = try_pack_context(
            chunks,
            500,
            PackingStrategy::OptimalKnapsackDp,
            PackingOrder::LostInMiddle,
        )
        .unwrap();
        assert_eq!(pack.chunks[0].label, "policy");
        assert!(pack.chunks.iter().any(|c| c.label == "graph:Warehouse"));
    }

    #[test]
    fn t24_graph_query_tool_powers_end_to_end_agent_loop() {
        let g = build_demo_graph();
        let harness = Harness::new(4).register(Box::new(GraphQueryTool {
            graph: g,
            default_depth: 1,
            max_nodes: 16,
        }));
        let brain = GraphAssistantBrain {
            start_entity: "Order".into(),
            depth: 2,
        };
        let res = run_agent_loop("Kho nào xuất đơn Order?", &brain, &harness);
        assert_eq!(res.stop_reason, StopReason::Done);
        assert!(res.answer.unwrap().contains("Warehouse"));

        // Kiểm tra cú pháp depth không hợp lệ trả về ToolResult::Failed
        assert!(!harness.call("graph_query", "Order@abc").is_finished());
        assert!(!harness.call("graph_query", "   ").is_finished());
    }
}
