//! Chương 130: Unified GAP Gateway, Progressive Discovery & System-1 Non-Generative Routing.
//! Chuyển thể clean-room từ GraphProtocol (GAP v1.4.0, Apache-2.0) sang Rust 2024 thuần `std`,
//! `#![forbid(unsafe_code)]`, 0 crate ngoài, chạy tất định ngoại tuyến và sẵn sàng `wasm32-wasip1`.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

// ============================================================================
// 0. SHA-256 thuần std — Băm bất biến cho Snapshot & Cache Keys
// ============================================================================

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

const SHA256_H0: [u32; 8] = [
    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
];

/// Tính SHA-256 thuần `std` (FIPS 180-4) để đóng dấu phiên bản schema và khóa cache.
pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut state = SHA256_H0;
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = data.to_vec();
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in padded.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for (i, word) in chunk.as_chunks::<4>().0.iter().enumerate() {
            w[i] = u32::from_be_bytes(*word);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut h] = state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = h
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);

            h = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }

        let delta = [a, b, c, d, e, f, g, h];
        for (slot, add) in state.iter_mut().zip(delta) {
            *slot = slot.wrapping_add(add);
        }
    }

    let mut out = [0u8; 32];
    for (dst, word) in out.as_chunks_mut::<4>().0.iter_mut().zip(state) {
        *dst = word.to_be_bytes();
    }
    out
}

/// Chuyển mảng 32 byte thành chuỗi hex thường 64 ký tự.
pub fn to_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut s = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        s.push(HEX[(b >> 4) as usize] as char);
        s.push(HEX[(b & 0x0f) as usize] as char);
    }
    s
}

// ============================================================================
// 1. Unified GAP Capability Graph — Hợp nhất Schema Tool / API / CLI
// ============================================================================

/// Nguồn gốc năng lực trong đồ thị GAP hợp nhất.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CapabilityKind {
    Query,
    Mutation,
    Subscription,
    CliAdapter,
}

/// Kiểu dữ liệu trường tham số trong đặc tả thao tác.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldType {
    Str,
    Int,
    Bool,
    JsonObject,
}

/// Mô tả một trường dữ liệu đầu vào.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchemaField {
    pub name: String,
    pub field_type: FieldType,
    pub required: bool,
    pub pii: bool,
}

impl SchemaField {
    /// Tạo đặc tả trường chuẩn.
    pub fn new(name: &str, field_type: FieldType, required: bool, pii: bool) -> Self {
        Self {
            name: name.to_string(),
            field_type,
            required,
            pii,
        }
    }
}

/// Giá trị đầu vào được kiểm kiểu trước khi thực thi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArgValue {
    Str(String),
    Int(i64),
    Bool(bool),
    JsonObject(BTreeMap<String, String>),
}

impl ArgValue {
    /// Kiểm tra kiểu giá trị có khớp khai báo schema hay không.
    pub fn matches_type(&self, expected: FieldType) -> bool {
        matches!(
            (self, expected),
            (Self::Str(_), FieldType::Str)
                | (Self::Int(_), FieldType::Int)
                | (Self::Bool(_), FieldType::Bool)
                | (Self::JsonObject(_), FieldType::JsonObject)
        )
    }
}

/// Định nghĩa một thao tác (operation / tool) trong Unified GAP Gateway.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperationSpec {
    pub id: String,
    pub namespace: String,
    pub kind: CapabilityKind,
    pub summary: String,
    pub tags: Vec<String>,
    pub fields: Vec<SchemaField>,
    pub estimated_direct_tokens: usize,
}

impl OperationSpec {
    /// Xây dựng bản tóm tắt gọn nhẹ để phục vụ `gap.describe` khi cần.
    pub fn estimated_full_schema_tokens(&self) -> usize {
        if self.estimated_direct_tokens > 0 {
            self.estimated_direct_tokens
        } else {
            // Ước lượng bảo thủ: 80 token khung + 28 token mỗi trường.
            80 + self.fields.len() * 28
        }
    }
}

/// Lỗi kiểm định hoặc định tuyến schema GAP.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SchemaError {
    DuplicateOperation(String),
    UnknownOperation(String),
    MissingRequiredField { op: String, field: String },
    TypeMismatch { op: String, field: String },
    UnknownField { op: String, field: String },
    SnapshotNotFound(u64),
}

/// Kho đăng ký năng lực đã kiểm định kiểu.
#[derive(Debug, Clone, Default)]
pub struct SchemaCatalog {
    ops: BTreeMap<String, OperationSpec>,
}

impl SchemaCatalog {
    /// Tạo catalog rỗng.
    pub fn new() -> Self {
        Self::default()
    }

    /// Đăng ký một operation mới, từ chối nếu trùng ID.
    pub fn register(&mut self, spec: OperationSpec) -> Result<(), SchemaError> {
        if self.ops.contains_key(&spec.id) {
            return Err(SchemaError::DuplicateOperation(spec.id));
        }
        self.ops.insert(spec.id.clone(), spec);
        Ok(())
    }

    /// Truy xuất đặc tả theo ID.
    pub fn get(&self, id: &str) -> Option<&OperationSpec> {
        self.ops.get(id)
    }

    /// Số lượng thao tác đang có.
    pub fn len(&self) -> usize {
        self.ops.len()
    }

    /// Kiểm tra catalog rỗng.
    pub fn is_empty(&self) -> bool {
        self.ops.is_empty()
    }

    /// Xác thực danh sách tham số đầu vào trước khi gọi backend (fail-closed).
    pub fn validate_args(
        &self,
        op_id: &str,
        args: &BTreeMap<String, ArgValue>,
    ) -> Result<(), SchemaError> {
        let spec = self
            .ops
            .get(op_id)
            .ok_or_else(|| SchemaError::UnknownOperation(op_id.to_string()))?;

        for field in &spec.fields {
            match args.get(&field.name) {
                None if field.required => {
                    return Err(SchemaError::MissingRequiredField {
                        op: spec.id.clone(),
                        field: field.name.clone(),
                    });
                }
                Some(val) if !val.matches_type(field.field_type) => {
                    return Err(SchemaError::TypeMismatch {
                        op: spec.id.clone(),
                        field: field.name.clone(),
                    });
                }
                _ => {}
            }
        }

        for k in args.keys() {
            if !spec.fields.iter().any(|f| &f.name == k) {
                return Err(SchemaError::UnknownField {
                    op: spec.id.clone(),
                    field: k.clone(),
                });
            }
        }
        Ok(())
    }

    /// Tính hàm băm SHA-256 tất định cho toàn bộ catalog (bất kể thứ tự đăng ký).
    pub fn canonical_digest(&self) -> String {
        let mut buf = String::new();
        for (id, spec) in &self.ops {
            buf.push_str(id);
            buf.push('|');
            buf.push_str(&spec.namespace);
            buf.push('|');
            buf.push_str(&spec.summary);
            for f in &spec.fields {
                buf.push(';');
                buf.push_str(&f.name);
                buf.push(':');
                buf.push_str(if f.required { "1" } else { "0" });
                buf.push_str(if f.pii { "p" } else { "n" });
            }
            buf.push('\n');
        }
        to_hex(&sha256(buf.as_bytes()))
    }
}

// ============================================================================
// 2. SnapshotRegistry — Bất biến & Atomic Generation Rollback
// ============================================================================

/// Bản chụp bất biến của schema ở một thế hệ cụ thể.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchemaSnapshot {
    pub generation: u64,
    pub digest: String,
    pub ops: BTreeMap<String, OperationSpec>,
}

/// Quản lý các thế hệ snapshot nguyên tử: đọc không khóa lẫn rollback tức thì.
#[derive(Debug)]
pub struct SnapshotRegistry {
    next_gen: u64,
    active_gen: u64,
    history: BTreeMap<u64, Arc<SchemaSnapshot>>,
}

impl SnapshotRegistry {
    /// Khởi tạo registry từ catalog thế hệ đầu tiên (generation = 1).
    pub fn new(initial: &SchemaCatalog) -> Self {
        let snap = Arc::new(SchemaSnapshot {
            generation: 1,
            digest: initial.canonical_digest(),
            ops: initial.ops.clone(),
        });
        let mut history = BTreeMap::new();
        history.insert(1, snap);
        Self {
            next_gen: 2,
            active_gen: 1,
            history,
        }
    }

    /// Công bố bản chụp mới và kích hoạt nguyên tử.
    pub fn publish(&mut self, catalog: &SchemaCatalog) -> Arc<SchemaSnapshot> {
        let gen_id = self.next_gen;
        self.next_gen += 1;
        let snap = Arc::new(SchemaSnapshot {
            generation: gen_id,
            digest: catalog.canonical_digest(),
            ops: catalog.ops.clone(),
        });
        self.history.insert(gen_id, Arc::clone(&snap));
        self.active_gen = gen_id;
        snap
    }

    /// Lấy handle snapshot đang hoạt động (an toàn khi đồng thời giữ bản cũ).
    pub fn active(&self) -> Arc<SchemaSnapshot> {
        Arc::clone(&self.history[&self.active_gen])
    }

    /// Ghim một thế hệ cũ cho phiên đang chạy giữa chừng.
    pub fn pin(&self, generation: u64) -> Result<Arc<SchemaSnapshot>, SchemaError> {
        self.history
            .get(&generation)
            .map(Arc::clone)
            .ok_or(SchemaError::SnapshotNotFound(generation))
    }

    /// Rollback tức thì về một thế hệ đã lưu mà không đánh mất lịch sử.
    pub fn rollback(&mut self, target_generation: u64) -> Result<Arc<SchemaSnapshot>, SchemaError> {
        let snap = self.pin(target_generation)?;
        self.active_gen = target_generation;
        Ok(snap)
    }

    /// Số lượng thế hệ đã lưu.
    pub fn history_len(&self) -> usize {
        self.history.len()
    }
}

// ============================================================================
// 3. Progressive Discovery (651 Static Tokens) + ADR-017 Crossover Analysis
// ============================================================================

/// Hằng số token hệ thống của 3 công cụ tìm kiếm lũy tiến GAP v1.4.0:
/// `gap.discover`, `gap.describe`, `gap.invoke` — bất biến theo N = 10..1,000.
pub const PROGRESSIVE_STATIC_PROMPT_TOKENS: usize = 651;

/// Bản ghi gọn nhẹ trả về trong bước `gap.discover`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveryHit {
    pub id: String,
    pub namespace: String,
    pub kind: CapabilityKind,
    pub summary: String,
    pub score: u32,
}

/// Trang kết quả tìm kiếm phân trang bằng con trỏ tất định.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveryPage {
    pub total_matches: usize,
    pub hits: Vec<DiscoveryHit>,
    pub next_cursor: Option<usize>,
    pub static_prompt_tokens: usize,
}

/// Báo cáo so sánh chi phí token giữa Direct-MCP (nhồi toàn bộ schema) và Progressive GAP.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrossoverReport {
    pub tool_count: usize,
    pub direct_upfront_tokens: usize,
    pub gap_static_tokens: usize,
    pub gap_full_turn_tokens: usize,
    pub direct_wins_cached_small: bool,
    pub token_savings_pct: i32,
}

/// Bộ chỉ mục Progressive Discovery tách bước tìm kiếm khỏi bước tải schema đầy đủ.
#[derive(Debug, Clone)]
pub struct ProgressiveDirectory {
    snapshot: Arc<SchemaSnapshot>,
}

impl ProgressiveDirectory {
    /// Tạo thư mục khám phá gắn chặt với một `SchemaSnapshot` bất biến.
    pub fn from_snapshot(snapshot: Arc<SchemaSnapshot>) -> Self {
        Self { snapshot }
    }

    /// Bước 1: `gap.discover` — chấm điểm từ khóa trên ID, namespace, summary và tag.
    pub fn discover(&self, query: &str, cursor: usize, limit: usize) -> DiscoveryPage {
        let terms: Vec<String> = query
            .split(|c: char| !c.is_alphanumeric() && c != '_' && c != '-')
            .filter(|s| !s.is_empty())
            .map(|s| s.to_ascii_lowercase())
            .collect();

        let mut scored: Vec<DiscoveryHit> = Vec::new();
        for spec in self.snapshot.ops.values() {
            let mut score = 0u32;
            if terms.is_empty() {
                score = 1;
            } else {
                let id_l = spec.id.to_ascii_lowercase();
                let ns_l = spec.namespace.to_ascii_lowercase();
                let sum_l = spec.summary.to_ascii_lowercase();
                for t in &terms {
                    if id_l.contains(t) {
                        score += 5;
                    }
                    if ns_l.contains(t) {
                        score += 3;
                    }
                    if spec
                        .tags
                        .iter()
                        .any(|tag| tag.to_ascii_lowercase().contains(t))
                    {
                        score += 3;
                    }
                    if sum_l.contains(t) {
                        score += 2;
                    }
                }
            }
            if score > 0 {
                scored.push(DiscoveryHit {
                    id: spec.id.clone(),
                    namespace: spec.namespace.clone(),
                    kind: spec.kind,
                    summary: spec.summary.clone(),
                    score,
                });
            }
        }

        // Thứ tự tất định: điểm cao trước, sau đó theo bảng chữ cái ID.
        scored.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.id.cmp(&b.id)));
        let total_matches = scored.len();
        let effective_limit = limit.clamp(1, 512);
        let page_hits: Vec<DiscoveryHit> = scored
            .into_iter()
            .skip(cursor)
            .take(effective_limit)
            .collect();
        let consumed = cursor.saturating_add(page_hits.len());
        let next_cursor = if consumed < total_matches {
            Some(consumed)
        } else {
            None
        };

        DiscoveryPage {
            total_matches,
            hits: page_hits,
            next_cursor,
            static_prompt_tokens: PROGRESSIVE_STATIC_PROMPT_TOKENS,
        }
    }

    /// Bước 2: `gap.describe` — chỉ tải đặc tả chi tiết cho đúng thao tác cần gọi.
    pub fn describe(&self, op_id: &str) -> Result<&OperationSpec, SchemaError> {
        self.snapshot
            .ops
            .get(op_id)
            .ok_or_else(|| SchemaError::UnknownOperation(op_id.to_string()))
    }

    /// Phân tích điểm hòa vốn ADR-017: minh bạch trường hợp Direct-MCP thắng khi N nhỏ và có cache.
    pub fn measure_crossover(&self, describe_count: usize, prompt_cached: bool) -> CrossoverReport {
        let tool_count = self.snapshot.ops.len();
        let direct_upfront_tokens: usize = self
            .snapshot
            .ops
            .values()
            .map(OperationSpec::estimated_full_schema_tokens)
            .sum();

        // GAP chỉ gửi khung 651 token + kết quả khám phá (~4,041 token cho lượt tìm + gọi đầu).
        let per_describe_tokens = 140 * describe_count;
        let gap_full_turn_tokens = PROGRESSIVE_STATIC_PROMPT_TOKENS + 4041 + per_describe_tokens;

        // Direct-MCP tiết kiệm vòng lặp discover khi số tool nhỏ (<= 50) và prompt prefix được cache.
        let effective_direct = if prompt_cached {
            // KV prompt cache giảm chi phí tái truyền tiền tố ~75% cho danh sách nhỏ ổn định.
            (direct_upfront_tokens / 4).max(1)
        } else {
            direct_upfront_tokens
        };
        let direct_wins_cached_small = prompt_cached && effective_direct < gap_full_turn_tokens;

        let savings_pct = if direct_upfront_tokens == 0 {
            0
        } else {
            let diff = direct_upfront_tokens as isize - gap_full_turn_tokens as isize;
            ((diff * 100) / direct_upfront_tokens as isize) as i32
        };

        CrossoverReport {
            tool_count,
            direct_upfront_tokens,
            gap_static_tokens: PROGRESSIVE_STATIC_PROMPT_TOKENS,
            gap_full_turn_tokens,
            direct_wins_cached_small,
            token_savings_pct: savings_pct,
        }
    }
}

// ============================================================================
// 4. DataLoaderBatcher (INV-18) — Chống truy vấn N+1 trong đồ thị phụ thuộc
// ============================================================================

/// Thống kê thực thi gom nhóm của `DataLoaderBatcher`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct BatchStats {
    pub requested_keys: usize,
    pub unique_keys_dispatched: usize,
    pub backend_calls: usize,
    pub dedup_saved: usize,
}

/// Bộ gom nhóm khóa theo lô có khử trùng lặp và giới hạn `max_batch_size` (INV-18).
pub struct DataLoaderBatcher<K, V> {
    max_batch_size: usize,
    cache: HashMap<K, Result<V, String>>,
    last_stats: BatchStats,
}

impl<K, V> DataLoaderBatcher<K, V>
where
    K: Eq + std::hash::Hash + Clone + Ord,
    V: Clone,
{
    /// Khởi tạo batcher với kích thước lô tối đa (`>= 1`).
    pub fn new(max_batch_size: usize) -> Self {
        Self {
            max_batch_size: max_batch_size.max(1),
            cache: HashMap::new(),
            last_stats: BatchStats::default(),
        }
    }

    /// Thực thi danh sách khóa `keys` qua `loader` bằng cách gom khóa duy nhất thành các lô,
    /// bảo toàn thứ tự đầu ra 1-1 với `keys` và giữ lỗi cục bộ từng khóa.
    pub fn load_many<F>(&mut self, keys: &[K], mut loader: F) -> Vec<Result<V, String>>
    where
        F: FnMut(&[K]) -> Vec<(K, Result<V, String>)>,
    {
        let mut missing_set: BTreeSet<K> = BTreeSet::new();
        for k in keys {
            if !self.cache.contains_key(k) {
                missing_set.insert(k.clone());
            }
        }
        let unique_missing: Vec<K> = missing_set.into_iter().collect();
        let mut backend_calls = 0usize;

        for chunk in unique_missing.chunks(self.max_batch_size) {
            backend_calls += 1;
            let loaded = loader(chunk);
            let mut returned_map: HashMap<K, Result<V, String>> = loaded.into_iter().collect();
            for req_key in chunk {
                let outcome = returned_map
                    .remove(req_key)
                    .unwrap_or_else(|| Err("missing key in batch backend response".to_string()));
                self.cache.insert(req_key.clone(), outcome);
            }
        }

        let unique_dispatched = unique_missing.len();
        self.last_stats = BatchStats {
            requested_keys: keys.len(),
            unique_keys_dispatched: unique_dispatched,
            backend_calls,
            dedup_saved: keys.len().saturating_sub(unique_dispatched),
        };

        keys.iter()
            .map(|k| {
                self.cache
                    .get(k)
                    .cloned()
                    .unwrap_or_else(|| Err("cache lookup invariant broken".to_string()))
            })
            .collect()
    }

    /// Thống kê lần gom lô gần nhất.
    pub fn last_stats(&self) -> BatchStats {
        self.last_stats
    }

    /// Xóa cache giữa các request khác tenant/generation để giữ cô lập tuyệt đối.
    pub fn clear_cache(&mut self) {
        self.cache.clear();
    }
}

// ============================================================================
// 5. Confluent Binary Tree-Fold (FLOW-013) — Gộp kết quả không phụ thuộc chia mảnh
// ============================================================================

/// Số liệu tiến trình thực hiện phép gộp cây nhị phân kết hợp.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TreeFoldStats {
    pub leaf_count: usize,
    pub tree_depth: u32,
    pub merge_ops: usize,
}

/// Thực hiện phép gộp nhị phân cân bằng `O(log N)` tầng thay cho `fold` tuyến tính (FLOW-013).
/// Yêu cầu `merge` phải có tính kết hợp (`merge(merge(a, b), c) == merge(a, merge(b, c))`)
/// để kết quả bất biến trước mọi cách phân mảnh dữ liệu song song.
pub fn confluent_tree_fold<T, R, M, C>(
    items: &[T],
    map_leaf: M,
    merge: C,
) -> Option<(R, TreeFoldStats)>
where
    M: Fn(&T) -> R,
    C: Fn(R, R) -> R,
{
    if items.is_empty() {
        return None;
    }
    let leaf_count = items.len();
    let mut layer: Vec<R> = items.iter().map(map_leaf).collect();
    let mut depth = 0u32;
    let mut merge_ops = 0usize;

    while layer.len() > 1 {
        depth += 1;
        let mut next_layer = Vec::with_capacity(layer.len().div_ceil(2));
        let mut iter = layer.into_iter();
        while let Some(left) = iter.next() {
            if let Some(right) = iter.next() {
                next_layer.push(merge(left, right));
                merge_ops += 1;
            } else {
                next_layer.push(left);
            }
        }
        layer = next_layer;
    }

    Some((
        layer.into_iter().next()?,
        TreeFoldStats {
            leaf_count,
            tree_depth: depth,
            merge_ops,
        },
    ))
}

// ============================================================================
// 6. System-1 Non-Generative Router (`Query.gap.decide` — INV-17)
// ============================================================================

/// Một tuyến ứng cử viên cho bộ phân loại System-1 không sinh token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteCandidate {
    pub operation_id: String,
    pub canonical_phrases: Vec<String>,
    pub intent_tags: Vec<String>,
}

/// Kết quả định tuyến từ `Query.gap.decide`.
#[derive(Debug, Clone, PartialEq)]
pub enum DecisionOutcome {
    Selected {
        operation_id: String,
        confidence_bps: u16,
        margin_bps: u16,
        output_tokens: usize,
    },
    InsufficientEvidence {
        best_candidate: Option<String>,
        confidence_bps: u16,
        reason: &'static str,
        fallback_to_planner: bool,
        output_tokens: usize,
    },
}

impl DecisionOutcome {
    /// Mọi quyết định System-1 đều phải có `output_tokens == 0` (INV-17).
    pub fn output_tokens(&self) -> usize {
        match self {
            Self::Selected { output_tokens, .. } => *output_tokens,
            Self::InsufficientEvidence { output_tokens, .. } => *output_tokens,
        }
    }
}

/// Làm sạch tham số nhiệt độ hiệu chỉnh (`GAP v1.5.1` / M20):
/// chặn `NaN` và `+inf` gây fail-open trong Softmax / `CalibrationTable`.
fn sanitize_temperature(temperature: f64) -> f64 {
    if temperature.is_finite() && temperature > 0.05 {
        temperature
    } else {
        0.05
    }
}

/// Khắc phục lỗi panic `.clamp(min, max)` của `gap-route` khi `first >= 65` (`GAP v1.5.1` / M20):
/// luôn kẹp `min_fetch` không vượt quá trần `upper = 512`.
pub fn safe_fetch_limit(element_count: usize, first: usize) -> usize {
    let upper = 512usize;
    let capped_first = if first == 0 { 5 } else { first }.min(upper);
    let min_fetch = capped_first.saturating_mul(8).min(upper);
    element_count.clamp(min_fetch, upper)
}

/// Chọn tập dự đoán Conformal theo kiểu fail-closed (`GAP v1.5.1` / M20):
/// trả `Err` ngay nếu phát hiện xác suất `NaN`, `±inf`, âm, hoặc `target_mass` không hữu hạn.
pub fn conformal_select_checked<'a>(
    probs: &[f64],
    candidates: &[&'a str],
    target_mass: f64,
    max_candidates: usize,
) -> Result<Vec<&'a str>, &'static str> {
    if probs.is_empty()
        || probs.len() != candidates.len()
        || !target_mass.is_finite()
        || probs.iter().any(|p| !p.is_finite() || *p < 0.0)
    {
        return Err("non-finite probability or target_mass");
    }
    let cap = max_candidates.clamp(1, 10);
    let mut ranked: Vec<(f64, &'a str)> = probs
        .iter()
        .copied()
        .zip(candidates.iter().copied())
        .collect();
    ranked.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(b.1)));

    let clamped_target = target_mass.clamp(0.0, 1.0);
    let mut cumulative = 0.0;
    let mut selected = Vec::new();
    for (p, label) in ranked {
        if selected.len() >= cap {
            break;
        }
        selected.push(label);
        cumulative += p;
        if cumulative >= clamped_target {
            break;
        }
    }
    Ok(selected)
}

/// Bộ định tuyến System-1 không sinh chữ (calibrated logits -> softmax + abstention).
#[derive(Debug, Clone)]
pub struct System1Router {
    candidates: Vec<RouteCandidate>,
    temperature: f64,
    min_confidence_bps: u16,
    min_margin_bps: u16,
}

impl System1Router {
    /// Khởi tạo bộ phân loại với tham số nhiệt độ hiệu chỉnh (`Laya` / `SystemOne`).
    pub fn new(
        candidates: Vec<RouteCandidate>,
        temperature: f64,
        min_confidence_bps: u16,
        min_margin_bps: u16,
    ) -> Self {
        Self {
            candidates,
            temperature: sanitize_temperature(temperature),
            min_confidence_bps: min_confidence_bps.min(10_000),
            min_margin_bps: min_margin_bps.min(10_000),
        }
    }

    fn tokenize(text: &str) -> Vec<String> {
        text.split(|c: char| !c.is_alphanumeric() && c != '_' && c != '-')
            .filter(|s| !s.is_empty())
            .map(|s| s.to_ascii_lowercase())
            .collect()
    }

    fn raw_logit(query_tokens: &[String], cand: &RouteCandidate) -> f64 {
        if query_tokens.is_empty() {
            return 0.0;
        }
        let mut score = 0.0;
        let id_tokens = Self::tokenize(&cand.operation_id);
        let phrase_tokens: Vec<String> = cand
            .canonical_phrases
            .iter()
            .flat_map(|p| Self::tokenize(p))
            .collect();
        let tag_tokens: Vec<String> = cand
            .intent_tags
            .iter()
            .flat_map(|t| Self::tokenize(t))
            .collect();

        for qt in query_tokens {
            if id_tokens.iter().any(|x| x == qt) {
                score += 2.6;
            }
            if phrase_tokens.iter().any(|x| x == qt) {
                score += 1.9;
            }
            if tag_tokens.iter().any(|x| x == qt) {
                score += 1.5;
            }
        }
        // Phạt nhẹ độ dài chuỗi từ thừa để ưu tiên ứng cử viên khớp sát nghĩa.
        score / (query_tokens.len() as f64).sqrt()
    }

    /// Quyết định `Query.gap.decide`: hoàn toàn không sinh văn bản (`output_tokens == 0`),
    /// tự kiềm chế trả `InsufficientEvidence` để lùi về LLM planner khi độ tự tin hoặc biên còn thấp (INV-17).
    pub fn decide(&self, query: &str) -> DecisionOutcome {
        if self.candidates.is_empty() {
            return DecisionOutcome::InsufficientEvidence {
                best_candidate: None,
                confidence_bps: 0,
                reason: "no registered candidates",
                fallback_to_planner: true,
                output_tokens: 0,
            };
        }

        let query_tokens = Self::tokenize(query);
        if query_tokens.is_empty() {
            return DecisionOutcome::InsufficientEvidence {
                best_candidate: None,
                confidence_bps: 0,
                reason: "empty query signal",
                fallback_to_planner: true,
                output_tokens: 0,
            };
        }

        let raw_scores: Vec<f64> = self
            .candidates
            .iter()
            .map(|c| Self::raw_logit(&query_tokens, c))
            .collect();
        let max_raw = raw_scores.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        if max_raw <= 0.0 {
            return DecisionOutcome::InsufficientEvidence {
                best_candidate: None,
                confidence_bps: 0,
                reason: "zero semantic overlap",
                fallback_to_planner: true,
                output_tokens: 0,
            };
        }

        // Softmax có hiệu chỉnh nhiệt độ.
        let scaled: Vec<f64> = raw_scores
            .iter()
            .map(|&s| ((s - max_raw) / self.temperature).exp())
            .collect();
        let sum_exp: f64 = scaled.iter().sum();

        let mut probs: Vec<(usize, u16)> = scaled
            .iter()
            .enumerate()
            .map(|(idx, &e)| {
                let bps = ((e / sum_exp) * 10_000.0).round().clamp(0.0, 10_000.0) as u16;
                (idx, bps)
            })
            .collect();
        probs.sort_by(|a, b| {
            b.1.cmp(&a.1).then_with(|| {
                self.candidates[a.0]
                    .operation_id
                    .cmp(&self.candidates[b.0].operation_id)
            })
        });

        let (top_idx, top_bps) = probs[0];
        let second_bps = probs.get(1).map_or(0, |x| x.1);
        let margin_bps = top_bps.saturating_sub(second_bps);
        let best_id = self.candidates[top_idx].operation_id.clone();

        if top_bps < self.min_confidence_bps {
            return DecisionOutcome::InsufficientEvidence {
                best_candidate: Some(best_id),
                confidence_bps: top_bps,
                reason: "confidence below threshold",
                fallback_to_planner: true,
                output_tokens: 0,
            };
        }
        if self.candidates.len() > 1 && margin_bps < self.min_margin_bps {
            return DecisionOutcome::InsufficientEvidence {
                best_candidate: Some(best_id),
                confidence_bps: top_bps,
                reason: "ambiguous top-2 margin",
                fallback_to_planner: true,
                output_tokens: 0,
            };
        }

        DecisionOutcome::Selected {
            operation_id: best_id,
            confidence_bps: top_bps,
            margin_bps,
            output_tokens: 0,
        }
    }

    fn softmax_probs(&self, query_tokens: &[String]) -> Option<Vec<(usize, u16)>> {
        if self.candidates.is_empty() || query_tokens.is_empty() {
            return None;
        }
        let raw_scores: Vec<f64> = self
            .candidates
            .iter()
            .map(|c| Self::raw_logit(query_tokens, c))
            .collect();
        let max_raw = raw_scores.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        if max_raw <= 0.0 {
            return None;
        }
        let scaled: Vec<f64> = raw_scores
            .iter()
            .map(|&s| ((s - max_raw) / self.temperature).exp())
            .collect();
        let sum_exp: f64 = scaled.iter().sum();
        let mut probs: Vec<(usize, u16)> = scaled
            .iter()
            .enumerate()
            .map(|(idx, &e)| {
                let bps = ((e / sum_exp) * 10_000.0).round().clamp(0.0, 10_000.0) as u16;
                (idx, bps)
            })
            .collect();
        probs.sort_by(|a, b| {
            b.1.cmp(&a.1).then_with(|| {
                self.candidates[a.0]
                    .operation_id
                    .cmp(&self.candidates[b.0].operation_id)
            })
        });
        Some(probs)
    }

    /// M18 (`ADR-054`, `RTE-047..051`): định tuyến System-1 kèm tập dự đoán Conformal,
    /// ưu tiên `answer_confidence_bps` và đánh dấu `truncated`/`unbound` (không tự chặn chỉ vì `unbound`).
    pub fn decide_calibrated(
        &self,
        query: &str,
        max_len: usize,
        conformal_mass_bps: u16,
    ) -> (DecisionOutcome, AnswerCalibratedMeta) {
        let clamped_max = max_len.clamp(64, 131_072);
        let truncated = query.len() > clamped_max;
        let effective_query = if truncated {
            let mut end = clamped_max;
            while end > 0 && !query.is_char_boundary(end) {
                end -= 1;
            }
            &query[..end]
        } else {
            query
        };

        let outcome = self.decide(effective_query);
        let query_tokens = Self::tokenize(effective_query);
        let target_mass = conformal_mass_bps.clamp(1, 10_000);

        let Some(probs) = self.softmax_probs(&query_tokens) else {
            return (
                outcome,
                AnswerCalibratedMeta {
                    answer_confidence_bps: 0,
                    conformal_set: Vec::new(),
                    abstain: true,
                    unbound: true,
                    truncated,
                },
            );
        };

        let mut cumulative: u32 = 0;
        let mut conformal_set = Vec::new();
        for &(idx, bps) in &probs {
            conformal_set.push(self.candidates[idx].operation_id.clone());
            cumulative += u32::from(bps);
            if cumulative >= u32::from(target_mass) {
                break;
            }
        }

        let answer_confidence_bps = probs[0].1;
        let abstain = matches!(outcome, DecisionOutcome::InsufficientEvidence { .. });
        let unbound = conformal_set.len() > 1;

        (
            outcome,
            AnswerCalibratedMeta {
                answer_confidence_bps,
                conformal_set,
                abstain,
                unbound,
                truncated,
            },
        )
    }

    /// M18 (`DecisionQuestion::NoulWithCriteria`): câu hỏi nhị phân `{"true","false"}`
    /// trả xác suất đầy đủ `[0..=10_000]` bps và đảm bảo tuyệt đối `output_tokens == 0`.
    pub fn decide_noul(
        &self,
        query: &str,
        criteria: &NoulCriteria,
    ) -> Result<NoulDecision, &'static str> {
        criteria.validate()?;
        let query_tokens = Self::tokenize(query);
        let true_tokens = Self::tokenize(&criteria.true_criterion);
        let false_tokens = Self::tokenize(&criteria.false_criterion);

        let true_hits = query_tokens
            .iter()
            .filter(|qt| true_tokens.iter().any(|tt| tt == *qt))
            .count() as f64;
        let false_hits = query_tokens
            .iter()
            .filter(|qt| false_tokens.iter().any(|ft| ft == *qt))
            .count() as f64;

        let norm = (query_tokens.len().max(1) as f64).sqrt();
        let diff = (true_hits - false_hits) / (norm * self.temperature);
        let prob_true = 1.0 / (1.0 + (-diff).exp());
        let prob_true_bps = (prob_true * 10_000.0).round().clamp(0.0, 10_000.0) as u16;
        let confidence_bps = prob_true_bps.max(10_000u16.saturating_sub(prob_true_bps));
        let abstain =
            (true_hits == 0.0 && false_hits == 0.0) || confidence_bps < self.min_confidence_bps;
        let conformal_set = if abstain {
            vec!["true".to_string(), "false".to_string()]
        } else if prob_true_bps >= 5_000 {
            vec!["true".to_string()]
        } else {
            vec!["false".to_string()]
        };

        Ok(NoulDecision {
            prob_true_bps,
            confidence_bps,
            output_tokens: 0,
            meta: AnswerCalibratedMeta {
                answer_confidence_bps: confidence_bps,
                conformal_set,
                abstain,
                unbound: abstain,
                truncated: false,
            },
        })
    }
}

// ============================================================================
// 6b. M18 System-1 Providers, NOUL Criteria & CalibrationTable (ADR-054, RTE-067)
// ============================================================================

/// Ba họ nhà cung cấp System-1 hiện hành + đường dẫn legacy (GAP v1.4.1 / M18).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RouterProviderFamily {
    GeminiDecisions,
    JevLts,
    LayaServe,
    ReceptronLayaLegacy,
}

impl RouterProviderFamily {
    /// Định danh chuẩn `provider:model` dùng làm khóa hủy hiệu chỉnh (`RTE-067`).
    pub fn model_id(&self, model: &str) -> String {
        let m = if model.trim().is_empty() {
            self.default_model()
        } else {
            model.trim()
        };
        match self {
            Self::GeminiDecisions => format!("gemini:{m}"),
            Self::JevLts => format!("jev:{m}"),
            Self::LayaServe => format!("laya-serve:{m}"),
            Self::ReceptronLayaLegacy => format!("receptron-laya:{m}"),
        }
    }

    /// Tên model mặc định theo M18 (`ADR-054`).
    pub fn default_model(&self) -> &'static str {
        match self {
            Self::GeminiDecisions => "gemini-decision-2",
            Self::JevLts => "jev-1.16.0",
            Self::LayaServe => "vega-u",
            Self::ReceptronLayaLegacy => "laya-legacy",
        }
    }

    /// Đường dẫn legacy cần phát cảnh báo khi chạy ở `profile = "prod"`.
    pub fn is_prod_deprecated(&self) -> bool {
        matches!(self, Self::ReceptronLayaLegacy)
    }

    /// Kiểm tra cảnh báo deprecated theo cả họ provider lẫn alias model cũ.
    pub fn warn_in_prod(&self, model: &str) -> bool {
        if self.is_prod_deprecated() {
            return true;
        }
        let lower = model.trim().to_ascii_lowercase();
        matches!(
            (self, lower.as_str()),
            (
                Self::GeminiDecisions,
                "gemini_decision_1" | "gemini-decision-1"
            ) | (Self::JevLts, "jev" | "jev-latest")
        )
    }
}

/// Tiêu chí 2 khóa bắt buộc `{"true","false"}` cho câu hỏi `NOUL` (M18).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoulCriteria {
    pub true_criterion: String,
    pub false_criterion: String,
}

impl NoulCriteria {
    pub fn new(true_criterion: impl Into<String>, false_criterion: impl Into<String>) -> Self {
        Self {
            true_criterion: true_criterion.into(),
            false_criterion: false_criterion.into(),
        }
    }

    /// Đảm bảo cả hai khóa đều khác rỗng và khác biệt về nội dung.
    pub fn validate(&self) -> Result<(), &'static str> {
        let t = self.true_criterion.trim();
        let f = self.false_criterion.trim();
        if t.is_empty() || f.is_empty() {
            return Err("noul criteria must define non-empty true and false descriptions");
        }
        if t.eq_ignore_ascii_case(f) {
            return Err("noul true and false criteria must be distinct");
        }
        Ok(())
    }
}

/// Siêu dữ liệu hiệu chỉnh Conformal đi kèm quyết định System-1 (M18).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnswerCalibratedMeta {
    pub answer_confidence_bps: u16,
    pub conformal_set: Vec<String>,
    pub abstain: bool,
    pub unbound: bool,
    pub truncated: bool,
}

/// Kết quả phán đoán nhị phân `NOUL` với `output_tokens == 0`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoulDecision {
    pub prob_true_bps: u16,
    pub confidence_bps: u16,
    pub output_tokens: usize,
    pub meta: AnswerCalibratedMeta,
}

/// Bảng nhiệt độ hiệu chỉnh khóa theo tiền tố `model_id()` (`RTE-067`).
/// Khi đổi nhà cung cấp hoặc phiên bản model, các mục cũ bị vô hiệu hóa tất định.
#[derive(Debug, Clone)]
pub struct CalibrationTable {
    active_model_id: String,
    temperature_by_model: BTreeMap<String, f64>,
    invalidations: u64,
}

impl CalibrationTable {
    pub fn new(initial_model_id: &str, temperature: f64) -> Self {
        let mut table = BTreeMap::new();
        table.insert(
            initial_model_id.to_string(),
            sanitize_temperature(temperature),
        );
        Self {
            active_model_id: initial_model_id.to_string(),
            temperature_by_model: table,
            invalidations: 0,
        }
    }

    /// Chuyển model đang hoạt động; nếu tiền tố provider/model khác thì xóa hiệu chỉnh cũ (`RTE-067`).
    pub fn switch_model(&mut self, new_model_id: &str, default_temperature: f64) -> bool {
        let old_prefix = self
            .active_model_id
            .split(':')
            .next()
            .unwrap_or(&self.active_model_id);
        let new_prefix = new_model_id.split(':').next().unwrap_or(new_model_id);

        if self.active_model_id != new_model_id {
            if old_prefix != new_prefix {
                self.temperature_by_model.clear();
            } else {
                self.temperature_by_model.remove(&self.active_model_id);
            }
            self.active_model_id = new_model_id.to_string();
            self.temperature_by_model.insert(
                self.active_model_id.clone(),
                sanitize_temperature(default_temperature),
            );
            self.invalidations += 1;
            return true;
        }
        false
    }

    pub fn active_model_id(&self) -> &str {
        &self.active_model_id
    }

    pub fn active_temperature(&self) -> Option<f64> {
        self.temperature_by_model
            .get(&self.active_model_id)
            .copied()
    }

    pub fn invalidation_count(&self) -> u64 {
        self.invalidations
    }

    pub fn contains_model(&self, model_id: &str) -> bool {
        self.temperature_by_model.contains_key(model_id)
    }
}

fn demo_catalog() -> SchemaCatalog {
    let mut cat = SchemaCatalog::new();
    let sample_ops = [
        OperationSpec {
            id: "orders.get_status".into(),
            namespace: "commerce".into(),
            kind: CapabilityKind::Query,
            summary: "Lookup fulfillment and payment state of an order".into(),
            tags: vec!["order".into(), "status".into(), "shipping".into()],
            fields: vec![SchemaField::new("order_id", FieldType::Str, true, false)],
            estimated_direct_tokens: 185,
        },
        OperationSpec {
            id: "billing.issue_refund".into(),
            namespace: "finance".into(),
            kind: CapabilityKind::Mutation,
            summary: "Issue a partial or full refund for a settled invoice".into(),
            tags: vec!["refund".into(), "invoice".into(), "billing".into()],
            fields: vec![
                SchemaField::new("invoice_id", FieldType::Str, true, false),
                SchemaField::new("amount_cents", FieldType::Int, true, false),
            ],
            estimated_direct_tokens: 220,
        },
        OperationSpec {
            id: "audit.query_events".into(),
            namespace: "security".into(),
            kind: CapabilityKind::Query,
            summary: "Filter verified audit trail receipts by actor".into(),
            tags: vec!["audit".into(), "receipt".into(), "security".into()],
            fields: vec![SchemaField::new("actor", FieldType::Str, true, true)],
            estimated_direct_tokens: 205,
        },
    ];
    for op in sample_ops {
        let _ = cat.register(op);
    }
    cat
}

fn main() {
    let catalog = demo_catalog();
    let reg = SnapshotRegistry::new(&catalog);
    let dir = ProgressiveDirectory::from_snapshot(reg.active());
    let page = dir.discover("order status", 0, 5);
    println!(
        "GAP v1.4.0 Unified Gateway | digest={}... | static_tokens={} | discover_hits={}",
        &reg.active().digest[..12],
        page.static_prompt_tokens,
        page.total_matches
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build_n_catalog(n: usize, tokens_per_tool: usize) -> SchemaCatalog {
        let mut cat = SchemaCatalog::new();
        for i in 0..n {
            let ns = match i % 4 {
                0 => "commerce",
                1 => "finance",
                2 => "security",
                _ => "infra",
            };
            cat.register(OperationSpec {
                id: format!("{ns}.tool_{i:04}"),
                namespace: ns.to_string(),
                kind: if i.is_multiple_of(3) {
                    CapabilityKind::Mutation
                } else {
                    CapabilityKind::Query
                },
                summary: format!("Synthetic capability number {i} for {ns}"),
                tags: vec![ns.to_string(), format!("tag_{}", i % 10)],
                fields: vec![
                    SchemaField::new("tenant_id", FieldType::Str, true, false),
                    SchemaField::new("limit", FieldType::Int, false, false),
                ],
                estimated_direct_tokens: tokens_per_tool,
            })
            .unwrap();
        }
        cat
    }

    #[test]
    fn test_sha256_known_abc() {
        let hex = to_hex(&sha256(b"abc"));
        assert_eq!(
            hex,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn test_sha256_empty() {
        assert_eq!(
            to_hex(&sha256(b"")),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    #[test]
    fn test_catalog_register_and_duplicate_reject() {
        let mut cat = demo_catalog();
        assert_eq!(cat.len(), 3);
        let dup = cat.get("orders.get_status").unwrap().clone();
        assert_eq!(
            cat.register(dup),
            Err(SchemaError::DuplicateOperation("orders.get_status".into()))
        );
    }

    #[test]
    fn test_catalog_validate_args_success() {
        let cat = demo_catalog();
        let mut args = BTreeMap::new();
        args.insert("order_id".into(), ArgValue::Str("ORD-1".into()));
        assert_eq!(cat.validate_args("orders.get_status", &args), Ok(()));
    }

    #[test]
    fn test_catalog_validate_missing_required() {
        let cat = demo_catalog();
        let args = BTreeMap::new();
        assert_eq!(
            cat.validate_args("orders.get_status", &args),
            Err(SchemaError::MissingRequiredField {
                op: "orders.get_status".into(),
                field: "order_id".into(),
            })
        );
    }

    #[test]
    fn test_catalog_validate_type_mismatch() {
        let cat = demo_catalog();
        let mut args = BTreeMap::new();
        args.insert("order_id".into(), ArgValue::Int(42));
        assert_eq!(
            cat.validate_args("orders.get_status", &args),
            Err(SchemaError::TypeMismatch {
                op: "orders.get_status".into(),
                field: "order_id".into(),
            })
        );
    }

    #[test]
    fn test_catalog_validate_unknown_field_rejected() {
        let cat = demo_catalog();
        let mut args = BTreeMap::new();
        args.insert("order_id".into(), ArgValue::Str("ORD-1".into()));
        args.insert("bypass_flag".into(), ArgValue::Bool(true));
        assert_eq!(
            cat.validate_args("orders.get_status", &args),
            Err(SchemaError::UnknownField {
                op: "orders.get_status".into(),
                field: "bypass_flag".into(),
            })
        );
    }

    #[test]
    fn test_catalog_validate_unknown_op_rejected() {
        let cat = demo_catalog();
        assert_eq!(
            cat.validate_args("missing.op", &BTreeMap::new()),
            Err(SchemaError::UnknownOperation("missing.op".into()))
        );
    }

    #[test]
    fn test_catalog_digest_order_independent() {
        let mut c1 = SchemaCatalog::new();
        let mut c2 = SchemaCatalog::new();
        let a = OperationSpec {
            id: "a.one".into(),
            namespace: "ns".into(),
            kind: CapabilityKind::Query,
            summary: "one".into(),
            tags: vec![],
            fields: vec![],
            estimated_direct_tokens: 100,
        };
        let b = OperationSpec {
            id: "b.two".into(),
            namespace: "ns".into(),
            kind: CapabilityKind::Mutation,
            summary: "two".into(),
            tags: vec![],
            fields: vec![],
            estimated_direct_tokens: 100,
        };
        c1.register(a.clone()).unwrap();
        c1.register(b.clone()).unwrap();
        c2.register(b).unwrap();
        c2.register(a).unwrap();
        assert_eq!(c1.canonical_digest(), c2.canonical_digest());
    }

    #[test]
    fn test_snapshot_publish_pin_and_rollback() {
        let mut cat = demo_catalog();
        let mut reg = SnapshotRegistry::new(&cat);
        let gen1 = reg.active();
        assert_eq!(gen1.generation, 1);

        cat.register(OperationSpec {
            id: "inventory.check".into(),
            namespace: "commerce".into(),
            kind: CapabilityKind::Query,
            summary: "Check warehouse stock".into(),
            tags: vec![],
            fields: vec![],
            estimated_direct_tokens: 150,
        })
        .unwrap();
        let gen2 = reg.publish(&cat);
        assert_eq!(gen2.generation, 2);
        assert_eq!(reg.active().ops.len(), 4);
        assert_eq!(gen1.ops.len(), 3);

        let rolled = reg.rollback(1).unwrap();
        assert_eq!(rolled.generation, 1);
        assert_eq!(reg.active().ops.len(), 3);
        assert_eq!(reg.pin(2).unwrap().ops.len(), 4);
        assert_eq!(reg.history_len(), 2);
        assert_eq!(reg.rollback(99), Err(SchemaError::SnapshotNotFound(99)));
    }

    #[test]
    fn test_progressive_static_tokens_constant_from_10_to_1000() {
        for n in [10usize, 50, 200, 1000] {
            let cat = build_n_catalog(n, 203);
            let reg = SnapshotRegistry::new(&cat);
            let dir = ProgressiveDirectory::from_snapshot(reg.active());
            let page = dir.discover("tool", 0, 10);
            assert_eq!(page.static_prompt_tokens, 651);
        }
    }

    #[test]
    fn test_progressive_1000_tools_massive_savings() {
        let cat = build_n_catalog(1000, 203);
        let reg = SnapshotRegistry::new(&cat);
        let dir = ProgressiveDirectory::from_snapshot(reg.active());
        let report = dir.measure_crossover(1, false);
        assert_eq!(report.tool_count, 1000);
        assert_eq!(report.direct_upfront_tokens, 203_000);
        assert_eq!(report.gap_static_tokens, 651);
        assert!(!report.direct_wins_cached_small);
        assert!(report.token_savings_pct >= 97);
    }

    #[test]
    fn test_adr017_honest_crossover_cached_small_direct_wins() {
        let cat = build_n_catalog(10, 200);
        let reg = SnapshotRegistry::new(&cat);
        let dir = ProgressiveDirectory::from_snapshot(reg.active());
        let cached = dir.measure_crossover(1, true);
        assert!(cached.direct_wins_cached_small);

        let cat_50 = build_n_catalog(50, 190);
        let reg_50 = SnapshotRegistry::new(&cat_50);
        let dir_50 = ProgressiveDirectory::from_snapshot(reg_50.active());
        assert!(dir_50.measure_crossover(1, true).direct_wins_cached_small);
    }

    #[test]
    fn test_discover_pagination_and_deterministic_order() {
        let cat = build_n_catalog(25, 180);
        let reg = SnapshotRegistry::new(&cat);
        let dir = ProgressiveDirectory::from_snapshot(reg.active());
        let p1 = dir.discover("security", 0, 3);
        assert_eq!(p1.hits.len(), 3);
        assert_eq!(p1.next_cursor, Some(3));
        let p2 = dir.discover("security", 3, 10);
        assert_eq!(p1.hits.len() + p2.hits.len(), p1.total_matches);
        assert_eq!(p2.next_cursor, None);
    }

    #[test]
    fn test_describe_found_and_unknown() {
        let cat = demo_catalog();
        let reg = SnapshotRegistry::new(&cat);
        let dir = ProgressiveDirectory::from_snapshot(reg.active());
        assert_eq!(
            dir.describe("billing.issue_refund").unwrap().namespace,
            "finance"
        );
        assert_eq!(
            dir.describe("no.such.tool"),
            Err(SchemaError::UnknownOperation("no.such.tool".into()))
        );
    }

    #[test]
    fn test_dataloader_dedup_n_plus_1_and_order() {
        let mut batcher = DataLoaderBatcher::new(16);
        let keys = vec![3, 1, 3, 2, 1, 3, 2];
        let mut call_sizes = Vec::new();
        let res = batcher.load_many(&keys, |batch| {
            call_sizes.push(batch.len());
            batch.iter().map(|&k| (k, Ok(k * 10))).collect()
        });
        assert_eq!(
            res,
            vec![Ok(30), Ok(10), Ok(30), Ok(20), Ok(10), Ok(30), Ok(20)]
        );
        assert_eq!(call_sizes, vec![3]);
        assert_eq!(
            batcher.last_stats(),
            BatchStats {
                requested_keys: 7,
                unique_keys_dispatched: 3,
                backend_calls: 1,
                dedup_saved: 4,
            }
        );
    }

    #[test]
    fn test_dataloader_respects_max_batch_size() {
        let mut batcher = DataLoaderBatcher::new(2);
        let keys = vec!["k1", "k2", "k3", "k4", "k5"];
        let mut batches = 0usize;
        let out = batcher.load_many(&keys, |b| {
            assert!(b.len() <= 2);
            batches += 1;
            b.iter().map(|&k| (k, Ok(k.to_uppercase()))).collect()
        });
        assert_eq!(batches, 3);
        assert_eq!(out[4], Ok("K5".to_string()));
    }

    #[test]
    fn test_dataloader_preserves_partial_errors() {
        let mut batcher = DataLoaderBatcher::new(4);
        let keys = vec![10, 20, 30];
        let out = batcher.load_many(&keys, |b| {
            b.iter()
                .map(|&k| {
                    if k == 20 {
                        (k, Err("denied".to_string()))
                    } else {
                        (k, Ok(k))
                    }
                })
                .collect()
        });
        assert_eq!(out[0], Ok(10));
        assert_eq!(out[1], Err("denied".to_string()));
        assert_eq!(out[2], Ok(30));
    }

    #[test]
    fn test_dataloader_cache_isolation_on_clear() {
        let mut batcher = DataLoaderBatcher::new(4);
        let _ = batcher.load_many(&[1], |b| vec![(b[0], Ok(100))]);
        let r_cached = batcher.load_many(&[1], |_| panic!("should hit cache"));
        assert_eq!(r_cached, vec![Ok(100)]);
        batcher.clear_cache();
        let r_fresh = batcher.load_many(&[1], |b| vec![(b[0], Ok(200))]);
        assert_eq!(r_fresh, vec![Ok(200)]);
    }

    #[test]
    fn test_confluent_tree_fold_empty() {
        let empty: Vec<u64> = vec![];
        assert!(confluent_tree_fold(&empty, |x| *x, |a, b| a + b).is_none());
    }

    #[test]
    fn test_confluent_tree_fold_invariant_across_chunkings() {
        let items: Vec<i64> = (1..=13).collect();
        let (whole_sum, stats) = confluent_tree_fold(&items, |&x| x * x, |a, b| a + b).unwrap();
        assert_eq!(stats.leaf_count, 13);
        assert_eq!(stats.tree_depth, 4);
        assert_eq!(stats.merge_ops, 12);

        // Chia thành hai shard bất đối xứng (5 + 8) rồi fold phải cho cùng kết quả.
        let (left, _) = confluent_tree_fold(&items[..5], |&x| x * x, |a, b| a + b).unwrap();
        let (right, _) = confluent_tree_fold(&items[5..], |&x| x * x, |a, b| a + b).unwrap();
        assert_eq!(whole_sum, left + right);
    }

    #[test]
    fn test_confluent_tree_fold_depth_logarithmic() {
        let items: Vec<usize> = (0..16).collect();
        let (sum, stats) = confluent_tree_fold(&items, |&x| x, |a, b| a + b).unwrap();
        assert_eq!(sum, 120);
        assert_eq!(stats.tree_depth, 4);
        assert_eq!(stats.merge_ops, 15);
    }

    fn sample_router() -> System1Router {
        System1Router::new(
            vec![
                RouteCandidate {
                    operation_id: "orders.get_status".into(),
                    canonical_phrases: vec!["check order status shipping".into()],
                    intent_tags: vec!["order".into(), "tracking".into()],
                },
                RouteCandidate {
                    operation_id: "billing.issue_refund".into(),
                    canonical_phrases: vec!["issue refund settled invoice".into()],
                    intent_tags: vec!["refund".into(), "money".into()],
                },
                RouteCandidate {
                    operation_id: "audit.query_events".into(),
                    canonical_phrases: vec!["query verified security receipts".into()],
                    intent_tags: vec!["audit".into(), "receipt".into()],
                },
            ],
            0.35,
            6_000,
            1_500,
        )
    }

    #[test]
    fn test_system1_router_confident_selection_zero_output_tokens() {
        let router = sample_router();
        let res = router.decide("please issue refund for invoice");
        match res {
            DecisionOutcome::Selected {
                operation_id,
                confidence_bps,
                margin_bps,
                output_tokens,
            } => {
                assert_eq!(operation_id, "billing.issue_refund");
                assert!(confidence_bps >= 6_000);
                assert!(margin_bps >= 1_500);
                assert_eq!(output_tokens, 0);
            }
            other => panic!("expected Selected, got {other:?}"),
        }
    }

    #[test]
    fn test_system1_router_abstains_on_ambiguous_tie() {
        let router = System1Router::new(
            vec![
                RouteCandidate {
                    operation_id: "alpha.read".into(),
                    canonical_phrases: vec!["read user profile".into()],
                    intent_tags: vec!["profile".into()],
                },
                RouteCandidate {
                    operation_id: "beta.read".into(),
                    canonical_phrases: vec!["read user profile".into()],
                    intent_tags: vec!["profile".into()],
                },
            ],
            0.5,
            6_000,
            1_500,
        );
        let res = router.decide("read user profile");
        assert_eq!(res.output_tokens(), 0);
        match res {
            DecisionOutcome::InsufficientEvidence {
                fallback_to_planner,
                ..
            } => assert!(fallback_to_planner),
            other => panic!("expected InsufficientEvidence, got {other:?}"),
        }
    }

    #[test]
    fn test_system1_router_abstains_on_empty_or_unseen_query() {
        let router = sample_router();
        for q in ["", "   ", "completely unrelated quantum topology"] {
            let res = router.decide(q);
            assert_eq!(res.output_tokens(), 0);
            assert!(matches!(res, DecisionOutcome::InsufficientEvidence { .. }));
        }
    }

    #[test]
    fn test_system1_router_abstains_when_empty_candidates() {
        let router = System1Router::new(vec![], 0.5, 6_000, 1_500);
        assert_eq!(
            router.decide("refund invoice"),
            DecisionOutcome::InsufficientEvidence {
                best_candidate: None,
                confidence_bps: 0,
                reason: "no registered candidates",
                fallback_to_planner: true,
                output_tokens: 0,
            }
        );
    }

    #[test]
    fn test_operation_default_estimated_tokens() {
        let spec = OperationSpec {
            id: "x.y".into(),
            namespace: "x".into(),
            kind: CapabilityKind::Query,
            summary: "short".into(),
            tags: vec![],
            fields: vec![SchemaField::new("a", FieldType::Str, true, false)],
            estimated_direct_tokens: 0,
        };
        assert_eq!(spec.estimated_full_schema_tokens(), 108);
    }

    #[test]
    fn test_progressive_empty_query_lists_all_sorted() {
        let cat = demo_catalog();
        let reg = SnapshotRegistry::new(&cat);
        let dir = ProgressiveDirectory::from_snapshot(reg.active());
        let page = dir.discover("", 0, 10);
        assert_eq!(page.total_matches, 3);
        assert_eq!(page.hits[0].id, "audit.query_events");
        assert_eq!(page.hits[2].id, "orders.get_status");
    }

    #[test]
    fn test_confluent_single_item() {
        let items = vec![42i32];
        let (val, stats) = confluent_tree_fold(&items, |&x| x * 2, |a, b| a + b).unwrap();
        assert_eq!(val, 84);
        assert_eq!(stats.tree_depth, 0);
        assert_eq!(stats.merge_ops, 0);
    }

    #[test]
    fn test_dataloader_missing_backend_entry_becomes_error() {
        let mut batcher = DataLoaderBatcher::new(4);
        let out = batcher.load_many(&[1, 2], |_| vec![(1, Ok(10))]);
        assert_eq!(out[0], Ok(10));
        assert!(out[1].is_err());
    }

    #[test]
    fn test_m18_provider_model_id_prefixes_and_prod_deprecation() {
        assert_eq!(
            RouterProviderFamily::GeminiDecisions.model_id("gemini-decision-2"),
            "gemini:gemini-decision-2"
        );
        assert_eq!(RouterProviderFamily::JevLts.model_id(""), "jev:jev-1.16.0");
        assert_eq!(
            RouterProviderFamily::LayaServe.model_id("vega-u"),
            "laya-serve:vega-u"
        );
        assert_eq!(
            RouterProviderFamily::ReceptronLayaLegacy.model_id("legacy"),
            "receptron-laya:legacy"
        );
        assert!(!RouterProviderFamily::GeminiDecisions.is_prod_deprecated());
        assert!(!RouterProviderFamily::JevLts.is_prod_deprecated());
        assert!(!RouterProviderFamily::LayaServe.is_prod_deprecated());
        assert!(RouterProviderFamily::ReceptronLayaLegacy.is_prod_deprecated());
        assert!(RouterProviderFamily::GeminiDecisions.warn_in_prod("gemini_decision_1"));
        assert!(RouterProviderFamily::JevLts.warn_in_prod("jev-latest"));
        assert!(!RouterProviderFamily::LayaServe.warn_in_prod("vega-u"));
    }

    #[test]
    fn test_m18_noul_criteria_validation_rejects_empty_or_duplicate() {
        assert!(NoulCriteria::new("", "safe read").validate().is_err());
        assert!(NoulCriteria::new("refund", "   ").validate().is_err());
        assert!(NoulCriteria::new("Same", "same").validate().is_err());
        assert!(
            NoulCriteria::new("refund invoice", "check order")
                .validate()
                .is_ok()
        );
    }

    #[test]
    fn test_m18_decide_noul_zero_output_tokens_and_probability() {
        let router = sample_router();
        let criteria = NoulCriteria::new(
            "issue refund invoice payment",
            "read shipping order status tracking",
        );
        let yes = router
            .decide_noul("please issue refund for invoice", &criteria)
            .unwrap();
        assert_eq!(yes.output_tokens, 0);
        assert!(yes.prob_true_bps > 5_000);
        assert_eq!(yes.meta.answer_confidence_bps, yes.confidence_bps);

        let no = router
            .decide_noul("check shipping order tracking", &criteria)
            .unwrap();
        assert_eq!(no.output_tokens, 0);
        assert!(no.prob_true_bps < 5_000);
    }

    #[test]
    fn test_m18_decide_noul_abstains_when_no_evidence() {
        let router = sample_router();
        let criteria = NoulCriteria::new("refund money", "ship package");
        let res = router
            .decide_noul("quantum lattice eigenstate", &criteria)
            .unwrap();
        assert_eq!(res.prob_true_bps, 5_000);
        assert!(res.meta.abstain);
        assert!(res.meta.unbound);
        assert_eq!(res.meta.conformal_set, vec!["true", "false"]);
    }

    #[test]
    fn test_m18_decide_calibrated_conformal_set_and_truncation() {
        let router = sample_router();
        let long_query = format!("issue refund invoice {}", "x".repeat(120));
        let (outcome, meta) = router.decide_calibrated(&long_query, 64, 8_500);
        assert_eq!(outcome.output_tokens(), 0);
        assert!(meta.truncated);
        assert!(!meta.conformal_set.is_empty());
        assert!(meta.answer_confidence_bps > 0);
    }

    #[test]
    fn test_m18_decide_calibrated_unbound_is_informational() {
        let router = System1Router::new(
            vec![
                RouteCandidate {
                    operation_id: "a.op".into(),
                    canonical_phrases: vec!["sync alpha".into()],
                    intent_tags: vec!["sync".into()],
                },
                RouteCandidate {
                    operation_id: "b.op".into(),
                    canonical_phrases: vec!["sync beta".into()],
                    intent_tags: vec!["sync".into()],
                },
            ],
            1.2,
            4_000,
            100,
        );
        let (outcome, meta) = router.decide_calibrated("sync alpha beta", 128, 9_500);
        assert_eq!(outcome.output_tokens(), 0);
        assert!(meta.unbound);
        assert!(meta.conformal_set.len() >= 2);
    }

    #[test]
    fn test_m18_calibration_table_invalidates_on_model_switch_rte067() {
        let m1 = RouterProviderFamily::LayaServe.model_id("vega-u");
        let m2 = RouterProviderFamily::LayaServe.model_id("vega-u-r2");
        let m3 = RouterProviderFamily::GeminiDecisions.model_id("gemini-decision-2");
        let mut cal = CalibrationTable::new(&m1, 0.35);
        assert!(!cal.switch_model(&m1, 0.35));
        assert_eq!(cal.invalidation_count(), 0);

        assert!(cal.switch_model(&m2, 0.42));
        assert!(!cal.contains_model(&m1));
        assert!(cal.contains_model(&m2));
        assert_eq!(cal.active_temperature(), Some(0.42));
        assert_eq!(cal.invalidation_count(), 1);

        assert!(cal.switch_model(&m3, 0.50));
        assert!(!cal.contains_model(&m2));
        assert_eq!(cal.active_model_id(), "gemini:gemini-decision-2");
        assert_eq!(cal.invalidation_count(), 2);
    }

    #[test]
    fn test_m20_non_finite_temperature_sanitized() {
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -2.0, 0.0] {
            let mut cal = CalibrationTable::new("laya-serve:vega-u", bad);
            assert_eq!(cal.active_temperature(), Some(0.05));
            assert!(cal.switch_model("jev:jev-1.16.0", bad));
            assert_eq!(cal.active_temperature(), Some(0.05));
            let router = System1Router::new(
                vec![RouteCandidate {
                    operation_id: "orders.get_status".into(),
                    canonical_phrases: vec!["check order".into()],
                    intent_tags: vec!["order".into()],
                }],
                bad,
                5_000,
                500,
            );
            assert_eq!(router.decide("check order").output_tokens(), 0);
        }
    }

    #[test]
    fn test_m20_safe_fetch_limit_never_panics_for_first_ge_65() {
        assert_eq!(safe_fetch_limit(100, 0), 100);
        assert_eq!(safe_fetch_limit(10, 0), 40);
        assert_eq!(safe_fetch_limit(100, 65), 512);
        assert_eq!(safe_fetch_limit(2000, 100), 512);
        assert_eq!(safe_fetch_limit(10, 10_000), 512);
        assert_eq!(safe_fetch_limit(10, 1), 10);
        assert_eq!(safe_fetch_limit(4, 1), 8);
    }

    #[test]
    fn test_m20_discover_clamps_limit_and_saturates_cursor() {
        let cat = build_n_catalog(5, 180);
        let reg = SnapshotRegistry::new(&cat);
        let dir = ProgressiveDirectory::from_snapshot(reg.active());
        let page = dir.discover("", usize::MAX, usize::MAX);
        assert!(page.hits.is_empty());
        assert_eq!(page.next_cursor, None);
    }

    #[test]
    fn test_m20_conformal_select_rejects_nan_and_inf_fail_closed() {
        let cands = ["a", "b"];
        assert!(conformal_select_checked(&[f64::NAN, 0.5], &cands, 0.9, 5).is_err());
        assert!(conformal_select_checked(&[f64::INFINITY, 0.1], &cands, 0.9, 5).is_err());
        assert!(conformal_select_checked(&[-0.1, 0.9], &cands, 0.9, 5).is_err());
        assert!(conformal_select_checked(&[0.5, 0.5], &cands, f64::NAN, 5).is_err());
        assert!(conformal_select_checked(&[], &[], 0.9, 5).is_err());
        assert!(conformal_select_checked(&[0.5], &cands, 0.9, 5).is_err());
    }

    #[test]
    fn test_m20_conformal_select_valid_sorted_set() {
        let cands = ["zeta", "alpha", "beta"];
        let probs = [0.25, 0.65, 0.10];
        let set = conformal_select_checked(&probs, &cands, 0.85, 5).unwrap();
        assert_eq!(set, vec!["alpha", "zeta"]);
        let capped = conformal_select_checked(&probs, &cands, 0.99, 1).unwrap();
        assert_eq!(capped, vec!["alpha"]);
    }
}
