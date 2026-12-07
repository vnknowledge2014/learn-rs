#![forbid(unsafe_code)]

//! # Chương 120 — Capstone III: Xưởng Tác Tử Lập Trình Hàm End-to-End (`Functional Agentic Studio`)
//!
//! Crate tổng hợp toàn diện **Chủ đề 30 (`ch113`–`ch119`)** bằng **Rust 2024 thuần `std`**,
//! không phụ thuộc ngoài, không mạng/đĩa thật, tất định 100% qua `BTreeMap`/`BTreeSet`/`VirtualClock`.
//!
//! Hợp nhất 7 kiến trúc vào một **Lõi Thuần Hàm (`step(StudioState, StudioEvent) -> (StudioState, Vec<StudioEffect>)`)**
//! và **Vỏ Mệnh Lệnh (`MockStudioShell`)** chạy kịch bản ra mắt sản phẩm web đầu-cuối:
//! 1. **OpenCode (`ch113`)**: CQRS `EventLog` Free Monoid, đại số `Policy` (`Allow < Ask < Deny`) &
//!    diễn giải trừu tượng `ReachableSet`, kho Merkle bóng `SnapshotStore` & `RevertSession` hai pha.
//! 2. **Oh-My-OpenCode (`ch114`)**: Bộ định tuyến mô hình theo danh mục (`ModelGate` + `Provenance`),
//!    cổng lũy đẳng `PromptAsyncGate`, Typestate `PlanWork`/`BoulderState`/`GoalLoopState`.
//! 3. **OpenDesign (`ch119`)**: Trình biên dịch `TOKEN_SCHEMA` 4 tầng (`<= 2 --accent`),
//!    đồ thị cảnh Figma IR `Rc<DesignNode>` & Auto-Layout 2 lượt, Huet `NodeZipper`, Hội đồng `CritiqueJuryState` (`>= 8.0`).
//! 4. **Oh-My-Pi (`ch117`)**: Hashline v2 `[path#4HEX]` nguyên tử, TTSR ngắt giữa luồng & hoàn tác phẫu thuật,
//!    trộn lớp phủ CoW `WorkspaceOverlay` 3 chiều.
//! 5. **OpenSEO (`ch118`)**: Bộ tách HTML không DOM một lượt (`AuditReport` Commutative Monoid),
//!    đồ thị `SiteGraph` bắt chu trình không đầu/liên kết gãy, và cổng GEO `NullableSum` Share-of-Voice.
//! 6. **Pi (`ch116`)**: Cây phiên JSONL v3 chỉ-thêm `SessionTree` (nhánh + LCA), hàng đợi kép `Steering`/`FollowUp`,
//!    kết xuất TUI vi sai `diff_screen` (`apply_term_ops(prev, diff) == next`).
//! 7. **OpenCode Rune (`ch115`)**: Hạt nhân 4 pha Kahn `StudioKernel` (`Ingest -> Derive -> React -> Persist`),
//!    bộ bảo vệ phản hồi quá hạn `Attempt`/`Seq`, và thẻ UI sinh `rune-parts` + `fold_outline`.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::fmt;
use std::marker::PhantomData;
use std::rc::Rc;

// ============================================================================
// 0. NỀN TẢNG TẤT ĐỊNH, ĐẠI SỐ MONOID, HÀM BĂM & LỖI THỐNG NHẤT
// ============================================================================

/// Đồng hồ ảo tất định tính bằng mili-giây, thay thế hoàn toàn đồng hồ hệ thống.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VirtualClock {
    now_ms: u64,
}

impl VirtualClock {
    /// Tạo đồng hồ ảo tại mốc `start_ms`.
    pub const fn new(start_ms: u64) -> Self {
        Self { now_ms: start_ms }
    }

    /// Đọc mốc thời gian ảo hiện tại (mili-giây).
    pub const fn now_ms(self) -> u64 {
        self.now_ms
    }

    /// Tịnh tiến đồng hồ thêm `delta_ms` mili-giây.
    pub fn advance(&mut self, delta_ms: u64) {
        self.now_ms = self.now_ms.saturating_add(delta_ms);
    }
}

/// Giao ước Vị nhóm (Monoid): phần tử đơn vị `empty` và phép ghép kết hợp `combine`.
pub trait Monoid: Sized + Eq {
    /// Phần tử đơn vị sao cho `empty().combine(x) == x` và `x.combine(&empty()) == x`.
    fn empty() -> Self;
    /// Phép ghép hai ngôi đóng kín có tính kết hợp.
    fn combine(&self, other: &Self) -> Self;
}

/// Gấp một dãy phần tử thỏa `Monoid` từ trái sang phải.
pub fn fold_monoid<M: Monoid>(items: impl IntoIterator<Item = M>) -> M {
    items
        .into_iter()
        .fold(M::empty(), |acc, item| acc.combine(&item))
}

const XXH32_PRIME1: u32 = 0x9E37_79B1;
const XXH32_PRIME2: u32 = 0x85EB_CA77;
const XXH32_PRIME3: u32 = 0xC2B2_AE3D;
const XXH32_PRIME4: u32 = 0x27D4_EB2F;
const XXH32_PRIME5: u32 = 0x1656_67B1;

/// Hàm băm XXH32 chuẩn thuần `std` dùng cho Hashline v2 `[path#4HEX]`.
pub fn xxh32(input: &[u8], seed: u32) -> u32 {
    let mut h32: u32 = if input.len() >= 16 {
        let mut v1 = seed.wrapping_add(XXH32_PRIME1).wrapping_add(XXH32_PRIME2);
        let mut v2 = seed.wrapping_add(XXH32_PRIME2);
        let mut v3 = seed;
        let mut v4 = seed.wrapping_sub(XXH32_PRIME1);
        for chunk in input.as_chunks::<16>().0 {
            let r = |v: u32, off: usize| {
                let k = u32::from_le_bytes([
                    chunk[off],
                    chunk[off + 1],
                    chunk[off + 2],
                    chunk[off + 3],
                ]);
                v.wrapping_add(k.wrapping_mul(XXH32_PRIME2))
                    .rotate_left(13)
                    .wrapping_mul(XXH32_PRIME1)
            };
            v1 = r(v1, 0);
            v2 = r(v2, 4);
            v3 = r(v3, 8);
            v4 = r(v4, 12);
        }
        v1.rotate_left(1)
            .wrapping_add(v2.rotate_left(7))
            .wrapping_add(v3.rotate_left(12))
            .wrapping_add(v4.rotate_left(18))
    } else {
        seed.wrapping_add(XXH32_PRIME5)
    };
    h32 = h32.wrapping_add(input.len() as u32);
    let mut i = (input.len() / 16) * 16;
    while i + 4 <= input.len() {
        let k = u32::from_le_bytes([input[i], input[i + 1], input[i + 2], input[i + 3]]);
        h32 = h32
            .wrapping_add(k.wrapping_mul(XXH32_PRIME3))
            .rotate_left(17)
            .wrapping_mul(XXH32_PRIME4);
        i += 4;
    }
    while i < input.len() {
        h32 = h32
            .wrapping_add(u32::from(input[i]).wrapping_mul(XXH32_PRIME5))
            .rotate_left(11)
            .wrapping_mul(XXH32_PRIME1);
        i += 1;
    }
    h32 ^= h32 >> 15;
    h32 = h32.wrapping_mul(XXH32_PRIME2);
    h32 ^= h32 >> 13;
    h32 = h32.wrapping_mul(XXH32_PRIME3);
    h32 ^ (h32 >> 16)
}

/// Hàm băm SHA-256 chuẩn FIPS 180-4 thuần `std` cho cây Merkle và chữ ký đầu ra.
pub fn sha256_hex(bytes: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut state: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (bytes.len() as u64).wrapping_mul(8);
    let mut padded = bytes.to_vec();
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in padded.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for (i, word) in w.iter_mut().take(16).enumerate() {
            let off = i * 4;
            *word =
                u32::from_be_bytes([chunk[off], chunk[off + 1], chunk[off + 2], chunk[off + 3]]);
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
                .wrapping_add(K[i])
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
        let vals = [a, b, c, d, e, f, g, h];
        for (slot, delta) in state.iter_mut().zip(vals) {
            *slot = slot.wrapping_add(delta);
        }
    }
    let mut hex = String::with_capacity(64);
    for word in state {
        for byte in word.to_be_bytes() {
            use std::fmt::Write;
            let _ = write!(&mut hex, "{byte:02x}");
        }
    }
    hex
}

fn push_lp(buf: &mut String, field: &str) {
    use std::fmt::Write;
    let _ = write!(buf, "{}:{field};", field.len());
}

/// Thoát ký tự đặc biệt HTML để chống XSS khi kết xuất.
pub fn escape_html(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 8);
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// Thoát chuỗi JSON tất định thuần `std`.
pub fn escape_json(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 8);
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                use std::fmt::Write;
                let _ = write!(&mut out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out
}

/// Lỗi có kiểu thống nhất cho toàn bộ lõi `Functional Agentic Studio`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StudioError {
    PolicyDenied { action: String, resource: String },
    RevertSnapshotMissing(String),
    RoutingGateRefused(String),
    PlanValidation(String),
    TokenLintFailed(Vec<String>),
    ZipperPatchFailed(String),
    HashlineFailed(String),
    SessionTreeInvalid(String),
    KernelTopoCycle(String),
    CardBudgetExceeded(String),
}

impl fmt::Display for StudioError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PolicyDenied { action, resource } => {
                write!(
                    f,
                    "chính sách từ chối hành động '{action}' trên '{resource}'"
                )
            }
            Self::RevertSnapshotMissing(h) => write!(f, "không tìm thấy ảnh chụp Merkle '{h}'"),
            Self::RoutingGateRefused(msg) => write!(f, "cổng mô hình từ chối: {msg}"),
            Self::PlanValidation(msg) => write!(f, "lỗi kế hoạch Typestate: {msg}"),
            Self::TokenLintFailed(errs) => write!(f, "lỗi token: {}", errs.join("; ")),
            Self::ZipperPatchFailed(msg) => write!(f, "lỗi vá Huet Zipper: {msg}"),
            Self::HashlineFailed(msg) => write!(f, "lỗi Hashline v2: {msg}"),
            Self::SessionTreeInvalid(msg) => write!(f, "lỗi SessionTree JSONL v3: {msg}"),
            Self::KernelTopoCycle(msg) => write!(f, "lỗi đồ thị Kahn Kernel: {msg}"),
            Self::CardBudgetExceeded(msg) => write!(f, "vượt ngân sách thẻ UI: {msg}"),
        }
    }
}

impl Error for StudioError {}

// ============================================================================
// 1. OPENCODE (CH113): CQRS EVENTLOG MONOID, POLICY LATTICE & MERKLE REVERT
// ============================================================================

/// Nhật ký sự kiện chỉ-thêm bất biến (`EventLog<E>`) tạo thành Vị nhóm tự do (Free Monoid).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventLog<E>(Vec<E>);

impl<E> Default for EventLog<E> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<E: Clone + Eq> Monoid for EventLog<E> {
    fn empty() -> Self {
        Self(Vec::new())
    }

    fn combine(&self, other: &Self) -> Self {
        let mut merged = Vec::with_capacity(self.0.len() + other.0.len());
        merged.extend(self.0.iter().cloned());
        merged.extend(other.0.iter().cloned());
        Self(merged)
    }
}

impl<E> EventLog<E> {
    /// Tạo nhật ký chỉ chứa một sự kiện đơn.
    pub fn single(event: E) -> Self {
        Self(vec![event])
    }

    /// Trả về nhật ký mới có gắn thêm `event` ở cuối (thuần hàm).
    pub fn append(&self, event: E) -> Self
    where
        E: Clone,
    {
        let mut next = self.0.clone();
        next.push(event);
        Self(next)
    }

    /// Lát cắt các sự kiện đã ghi nhận.
    pub fn events(&self) -> &[E] {
        &self.0
    }

    /// Số lượng sự kiện trong nhật ký.
    pub fn len(&self) -> usize {
        self.0.len()
    }

    /// Kiểm tra nhật ký rỗng.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// Phân loại sự kiện bền vững cho CQRS Projection của Studio.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DurableEventKind {
    ProjectInitialized { accent_hex: String },
    ModelRouted { category: String, model: String },
    DesignShipped { round: u32, composite_milli: u64 },
    TtsrRolledBack { rule_name: String },
    HashlineCommitted { path: String, tree_hash: String },
    RevertedTo { tree_hash: String },
    LaunchApproved { health_score: u8 },
}

/// Sự kiện bền vững kèm số thứ tự và dấu thời gian ảo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DurableStudioEvent {
    pub seq: u64,
    pub timestamp_ms: u64,
    pub kind: DurableEventKind,
}

/// Hình chiếu đọc CQRS dựng hoàn toàn bằng cách phát lại `EventLog<DurableStudioEvent>`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StudioProjection {
    pub event_count: usize,
    pub latest_model: Option<String>,
    pub shipped_round: Option<u32>,
    pub ttsr_rollbacks: usize,
    pub committed_trees: Vec<String>,
    pub revert_count: usize,
    pub launched: bool,
}

impl StudioProjection {
    /// Dựng lại toàn bộ trạng thái đọc từ nhật ký sự kiện bất biến (CQRS fold).
    pub fn replay(log: &EventLog<DurableStudioEvent>) -> Self {
        let mut proj = Self {
            event_count: log.len(),
            ..Self::default()
        };
        for ev in log.events() {
            match &ev.kind {
                DurableEventKind::ProjectInitialized { .. } => {}
                DurableEventKind::ModelRouted { model, .. } => {
                    proj.latest_model = Some(model.clone());
                }
                DurableEventKind::DesignShipped { round, .. } => {
                    proj.shipped_round = Some(*round);
                }
                DurableEventKind::TtsrRolledBack { .. } => {
                    proj.ttsr_rollbacks += 1;
                }
                DurableEventKind::HashlineCommitted { tree_hash, .. } => {
                    proj.committed_trees.push(tree_hash.clone());
                }
                DurableEventKind::RevertedTo { .. } => {
                    proj.revert_count += 1;
                }
                DurableEventKind::LaunchApproved { .. } => {
                    proj.launched = true;
                }
            }
        }
        proj
    }
}

/// Hiệu ứng phân quyền theo thứ tự toàn phần `Allow < Ask < Deny`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PermEffect {
    Allow = 0,
    Ask = 1,
    Deny = 2,
}

impl PermEffect {
    /// Phép nối dàn (Lattice join): `Deny > Ask > Allow`.
    pub const fn join(self, other: Self) -> Self {
        if (self as u8) >= (other as u8) {
            self
        } else {
            other
        }
    }
}

/// Luật phân quyền đơn lẻ trên cặp `(action, resource)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PermRule {
    pub action: String,
    pub resource: String,
    pub effect: PermEffect,
}

impl PermRule {
    /// Tạo luật phân quyền mới.
    pub fn new(action: impl Into<String>, resource: impl Into<String>, effect: PermEffect) -> Self {
        Self {
            action: action.into(),
            resource: resource.into(),
            effect,
        }
    }
}

/// Khớp mẫu wildcard `*` và `?` kiểu glob tất định.
pub fn wildcard_match(input: &str, pattern: &str) -> bool {
    let inp: Vec<char> = input.replace('\\', "/").chars().collect();
    let pat: Vec<char> = pattern.replace('\\', "/").chars().collect();
    let n = inp.len();
    let m = pat.len();
    let mut prev = vec![false; n + 1];
    let mut curr = vec![false; n + 1];
    prev[0] = true;
    for &pc in pat.iter().take(m) {
        curr.fill(false);
        if pc == '*' {
            let mut seen = false;
            for i in 0..=n {
                if prev[i] {
                    seen = true;
                }
                curr[i] = seen;
            }
        } else {
            for i in 1..=n {
                if prev[i - 1] && (pc == '?' || pc == inp[i - 1]) {
                    curr[i] = true;
                }
            }
        }
        std::mem::swap(&mut prev, &mut curr);
    }
    prev[n]
}

fn is_universal_pattern(pattern: &str) -> bool {
    !pattern.is_empty() && pattern.bytes().all(|b| b == b'*')
}

/// Tập bitmask xấp xỉ trên (sound over-approximation) các `PermEffect` có thể đạt được.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReachableSet(u8);

impl ReachableSet {
    const fn bit(effect: PermEffect) -> u8 {
        match effect {
            PermEffect::Allow => 1 << 0,
            PermEffect::Ask => 1 << 1,
            PermEffect::Deny => 1 << 2,
        }
    }

    /// Tập đơn phần tử `{effect}`.
    pub const fn singleton(effect: PermEffect) -> Self {
        Self(Self::bit(effect))
    }

    /// Thêm hiệu ứng vào tập.
    pub const fn with(self, effect: PermEffect) -> Self {
        Self(self.0 | Self::bit(effect))
    }

    /// Loại bỏ hiệu ứng khỏi tập.
    pub const fn without(self, effect: PermEffect) -> Self {
        Self(self.0 & !Self::bit(effect))
    }

    /// Hợp hai tập bitmask.
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// Kiểm tra `effect` có thuộc tập xấp xỉ không.
    pub const fn contains(self, effect: PermEffect) -> bool {
        (self.0 & Self::bit(effect)) != 0
    }
}

/// Cây đại số chính sách `Policy` tách biệt `Override` (last-match-wins) và `Fallback` (chỉ giải quyết `Ask`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Policy {
    Rules(Vec<PermRule>),
    Override {
        base: Box<Policy>,
        next: Vec<PermRule>,
    },
    Fallback {
        base: Box<Policy>,
        secondary: Box<Policy>,
    },
}

impl Policy {
    /// Tạo chính sách từ danh sách luật.
    pub fn from_rules(rules: Vec<PermRule>) -> Self {
        Self::Rules(rules)
    }

    /// Chính sách mặc định an toàn cho Studio: cho phép sửa trang web, hỏi khi deploy, cấm đụng `.env`/bí mật.
    pub fn studio_default() -> Self {
        Self::from_rules(vec![
            PermRule::new("edit", "*", PermEffect::Allow),
            PermRule::new("edit", "*.env*", PermEffect::Deny),
            PermRule::new("edit", "*secret*", PermEffect::Deny),
            PermRule::new("deploy", "*", PermEffect::Ask),
        ])
    }

    /// Ghi đè `next` lên trên `self`.
    pub fn override_with(self, next: Vec<PermRule>) -> Self {
        Self::Override {
            base: Box::new(self),
            next,
        }
    }

    /// Bổ sung chính sách dự phòng chỉ áp dụng khi nhánh chính trả `Ask`.
    pub fn fallback_to(self, secondary: Self) -> Self {
        Self::Fallback {
            base: Box::new(self),
            secondary: Box::new(secondary),
        }
    }

    fn evaluate_rule(&self, action: &str, resource: &str) -> Option<PermEffect> {
        match self {
            Self::Rules(rules) => rules
                .iter()
                .rev()
                .find(|r| {
                    wildcard_match(action, &r.action) && wildcard_match(resource, &r.resource)
                })
                .map(|r| r.effect),
            Self::Override { base, next } => next
                .iter()
                .rev()
                .find(|r| {
                    wildcard_match(action, &r.action) && wildcard_match(resource, &r.resource)
                })
                .map(|r| r.effect)
                .or_else(|| base.evaluate_rule(action, resource)),
            Self::Fallback { base, secondary } => {
                let primary = base.evaluate_rule(action, resource);
                if let Some(eff) = primary
                    && eff != PermEffect::Ask
                {
                    return Some(eff);
                }
                secondary.evaluate_rule(action, resource).or(primary)
            }
        }
    }

    /// Định giá cụ thể cho cặp `(action, resource)` (mặc định trả `Ask`).
    pub fn evaluate(&self, action: &str, resource: &str) -> PermEffect {
        self.evaluate_rule(action, resource)
            .unwrap_or(PermEffect::Ask)
    }

    /// Định giá tập tài nguyên theo dàn nối `Deny > Ask > Allow`.
    pub fn evaluate_all(&self, action: &str, resources: &[&str]) -> PermEffect {
        resources.iter().fold(PermEffect::Allow, |acc, r| {
            acc.join(self.evaluate(action, r))
        })
    }

    /// Diễn giải trừu tượng an toàn: mọi `evaluate(action, r)` đều nằm trong tập trả về.
    pub fn reachable_effects(&self, action: &str) -> ReachableSet {
        let fold_rules = |initial: ReachableSet, rules: &[PermRule]| {
            rules.iter().fold(initial, |acc, rule| {
                if !wildcard_match(action, &rule.action) {
                    return acc;
                }
                if is_universal_pattern(&rule.resource) {
                    ReachableSet::singleton(rule.effect)
                } else {
                    acc.with(rule.effect)
                }
            })
        };
        match self {
            Self::Rules(rules) => fold_rules(ReachableSet::singleton(PermEffect::Ask), rules),
            Self::Override { base, next } => fold_rules(base.reachable_effects(action), next),
            Self::Fallback { base, secondary } => {
                let b = base.reachable_effects(action);
                if !b.contains(PermEffect::Ask) {
                    return b;
                }
                b.without(PermEffect::Ask)
                    .union(secondary.reachable_effects(action))
            }
        }
    }
}

/// Mã băm SHA-256 nội dung tệp trong kho Merkle.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BlobHash(pub String);

impl BlobHash {
    /// Tính mã băm SHA-256 của nội dung byte.
    pub fn from_content(bytes: &[u8]) -> Self {
        Self(sha256_hex(bytes))
    }
}

/// Mã băm SHA-256 cây thư mục Merkle.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TreeHash(pub String);

/// Kho cây Merkle bóng cô lập hoàn toàn khỏi hệ thống tệp thật.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SnapshotStore {
    blobs: BTreeMap<BlobHash, String>,
    trees: BTreeMap<TreeHash, BTreeMap<String, BlobHash>>,
}

impl SnapshotStore {
    /// Khởi tạo kho ảnh chụp Merkle rỗng.
    pub fn new() -> Self {
        Self::default()
    }

    /// Chụp ảnh toàn bộ VFS thành một `TreeHash` đóng khung độ dài.
    pub fn capture(&mut self, files: &BTreeMap<String, String>) -> TreeHash {
        let mut entries = BTreeMap::new();
        let mut buf = String::new();
        for (path, content) in files {
            let blob = BlobHash::from_content(content.as_bytes());
            self.blobs
                .entry(blob.clone())
                .or_insert_with(|| content.clone());
            push_lp(&mut buf, path);
            push_lp(&mut buf, &blob.0);
            entries.insert(path.clone(), blob);
        }
        let hash = TreeHash(sha256_hex(buf.as_bytes()));
        self.trees.entry(hash.clone()).or_insert(entries);
        hash
    }

    /// Khôi phục nguyên trạng VFS từ một `TreeHash` đã lưu.
    pub fn restore(&self, tree: &TreeHash) -> Option<BTreeMap<String, String>> {
        let entries = self.trees.get(tree)?;
        let mut out = BTreeMap::new();
        for (path, blob) in entries {
            let content = self.blobs.get(blob)?;
            out.insert(path.clone(), content.clone());
        }
        Some(out)
    }

    /// Liệt kê các đường dẫn thay đổi giữa hai cây `from` và `to`.
    pub fn changed_files(&self, from: &TreeHash, to: &TreeHash) -> Vec<String> {
        let empty = BTreeMap::new();
        let m1 = self.trees.get(from).unwrap_or(&empty);
        let m2 = self.trees.get(to).unwrap_or(&empty);
        let keys: BTreeSet<&String> = m1.keys().chain(m2.keys()).collect();
        keys.into_iter()
            .filter(|k| m1.get(*k) != m2.get(*k))
            .cloned()
            .collect()
    }
}

/// Pha Typestate chưa dàn dựng hoàn tác.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RevertIdle;

/// Pha Typestate đã dàn dựng hoàn tác, có thể `.clear()` để hủy hoàn tác hoặc `.commit()` để chốt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RevertStaged;

/// Máy trạng thái Typestate hoàn tác hai pha bảo đảm `clear(stage(vfs)) == vfs`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RevertSession<S> {
    original_snapshot: Option<TreeHash>,
    target_snapshot: Option<TreeHash>,
    _state: PhantomData<S>,
}

impl Default for RevertSession<RevertIdle> {
    fn default() -> Self {
        Self::new()
    }
}

impl RevertSession<RevertIdle> {
    /// Khởi tạo phiên hoàn tác nhàn rỗi.
    pub fn new() -> Self {
        Self {
            original_snapshot: None,
            target_snapshot: None,
            _state: PhantomData,
        }
    }

    /// Pha 1: lưu `original_snapshot` và khôi phục tạm VFS về `target_tree`.
    pub fn stage(
        self,
        store: &mut SnapshotStore,
        current_vfs: &BTreeMap<String, String>,
        target_tree: &TreeHash,
    ) -> Result<(RevertSession<RevertStaged>, BTreeMap<String, String>), StudioError> {
        let original = store.capture(current_vfs);
        let restored = store
            .restore(target_tree)
            .ok_or_else(|| StudioError::RevertSnapshotMissing(target_tree.0.clone()))?;
        Ok((
            RevertSession {
                original_snapshot: Some(original),
                target_snapshot: Some(target_tree.clone()),
                _state: PhantomData,
            },
            restored,
        ))
    }
}

impl RevertSession<RevertStaged> {
    /// Hủy bỏ dàn dựng và trả về đúng VFS gốc ban đầu (`clear(stage(vfs)) == vfs`).
    pub fn clear(self, store: &SnapshotStore) -> Result<BTreeMap<String, String>, StudioError> {
        let orig = self
            .original_snapshot
            .ok_or_else(|| StudioError::RevertSnapshotMissing("missing".to_string()))?;
        store
            .restore(&orig)
            .ok_or(StudioError::RevertSnapshotMissing(orig.0))
    }

    /// Pha 2: chốt hoàn tác sang `target_snapshot`.
    pub fn commit(self) -> TreeHash {
        self.target_snapshot
            .expect("RevertStaged luôn giữ target_snapshot")
    }
}

// ============================================================================
// 2. OH-MY-OPENCODE (CH114): CATEGORY ROUTER, IDEMPOTENT GATE, PLANWORK/BOULDER/GOAL
// ============================================================================

/// Danh mục công việc định tuyến mô hình trong Studio.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TaskCategory {
    Architecture,
    VisualCraft,
    SeoAudit,
    QuickEdit,
}

/// Nguồn gốc quyết định mô hình để truy vết và kiểm toán.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provenance {
    Override,
    CategoryDefault,
    ProviderFallback,
    SystemDefault,
}

/// Cổng mô hình nghiêm ngặt: cấm thoát khỏi tập mô hình/nhà cung cấp cho phép.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModelGate {
    pub requires_providers: Vec<String>,
    pub requires_models: Vec<String>,
    pub disabled_providers: BTreeSet<String>,
}

impl ModelGate {
    /// Cổng mở cho phép mọi mô hình sẵn có.
    pub fn ungated() -> Self {
        Self::default()
    }

    /// Cổng nghiêm ngặt chỉ cho phép các tên mô hình chỉ định.
    pub fn strict(models: &[&str]) -> Self {
        Self {
            requires_providers: Vec::new(),
            requires_models: models.iter().map(|s| (*s).to_string()).collect(),
            disabled_providers: BTreeSet::new(),
        }
    }

    fn allows(&self, model_id: &str) -> bool {
        let (provider, model) = model_id.split_once('/').unwrap_or(("", model_id));
        if self.disabled_providers.contains(provider) {
            return false;
        }
        if !self.requires_providers.is_empty()
            && !self.requires_providers.iter().any(|p| p == provider)
        {
            return false;
        }
        if !self.requires_models.is_empty() && !self.requires_models.iter().any(|m| m == model) {
            return false;
        }
        true
    }
}

/// Yêu cầu định tuyến mô hình thuần hàm không I/O.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelRequest {
    pub category: TaskCategory,
    pub override_model: Option<String>,
    pub category_defaults: BTreeMap<TaskCategory, String>,
    pub fallback_chain: Vec<String>,
    pub system_default: Option<String>,
    pub gate: ModelGate,
    pub available_models: BTreeSet<String>,
}

/// Kết quả định tuyến kèm nguồn gốc (`Provenance`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelDecision {
    pub model: String,
    pub provenance: Provenance,
    pub attempted: Vec<String>,
}

/// Phân giải mô hình qua 4 tầng (`Override -> CategoryDefault -> ProviderFallback -> SystemDefault`) kèm `ModelGate`.
pub fn resolve_model(req: &ModelRequest) -> Result<ModelDecision, StudioError> {
    let mut attempted = Vec::new();
    let mut try_candidate = |candidate: &str| -> bool {
        attempted.push(candidate.to_string());
        req.available_models.contains(candidate) && req.gate.allows(candidate)
    };

    if let Some(m) = &req.override_model
        && try_candidate(m)
    {
        return Ok(ModelDecision {
            model: m.clone(),
            provenance: Provenance::Override,
            attempted,
        });
    }
    if let Some(m) = req.category_defaults.get(&req.category)
        && try_candidate(m)
    {
        return Ok(ModelDecision {
            model: m.clone(),
            provenance: Provenance::CategoryDefault,
            attempted,
        });
    }
    for m in &req.fallback_chain {
        if try_candidate(m) {
            return Ok(ModelDecision {
                model: m.clone(),
                provenance: Provenance::ProviderFallback,
                attempted,
            });
        }
    }
    if let Some(m) = &req.system_default
        && try_candidate(m)
    {
        return Ok(ModelDecision {
            model: m.clone(),
            provenance: Provenance::SystemDefault,
            attempted,
        });
    }
    Err(StudioError::RoutingGateRefused(format!(
        "không tìm được mô hình hợp lệ cho {:?}; đã thử: {}",
        req.category,
        attempted.join(", ")
    )))
}

/// Yêu cầu phát lời nhắc qua cổng lũy đẳng `PromptAsyncGate`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PromptGateRequest {
    pub session_id: String,
    pub source: String,
    pub prompt_body: String,
    pub is_continuation: bool,
    pub post_dispatch_hold_ms: u64,
    pub semantic_dedupe_hold_ms: u64,
}

/// Kết quả xử lý của `PromptAsyncGate`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GateDispatchOutcome {
    Dispatched { token: u64, dedupe_key: String },
    SkippedReserved { reserved_by: String },
    SkippedSessionBusy,
    SkippedSemanticDedupe { coalesced_by: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct GateReservation {
    source: String,
    expires_at_ms: u64,
}

/// Cổng phát lời nhắc lũy đẳng bảo đảm chuỗi yêu cầu đồng thời chỉ phát `<= 1` lệnh.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PromptAsyncGate {
    reservations: BTreeMap<String, GateReservation>,
    recent_dedupes: BTreeMap<(String, String), (String, u64)>,
    busy_sessions: BTreeSet<String>,
    next_token: u64,
}

impl PromptAsyncGate {
    /// Tạo cổng lũy đẳng mới.
    pub fn new() -> Self {
        Self {
            next_token: 1,
            ..Self::default()
        }
    }

    /// Đánh dấu phiên đang bận.
    pub fn mark_busy(&mut self, session_id: &str) {
        self.busy_sessions.insert(session_id.to_string());
    }

    /// Đánh dấu phiên đã rỗi.
    pub fn mark_idle(&mut self, session_id: &str) {
        self.busy_sessions.remove(session_id);
    }

    fn dedupe_key(req: &PromptGateRequest) -> String {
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

    /// Thử phát lời nhắc: loại trùng đặt chỗ, phiên bận và gộp ngữ nghĩa.
    pub fn try_dispatch(&mut self, req: PromptGateRequest, now_ms: u64) -> GateDispatchOutcome {
        self.reservations.retain(|_, r| r.expires_at_ms > now_ms);
        self.recent_dedupes.retain(|_, (_, exp)| *exp > now_ms);

        if let Some(existing) = self.reservations.get(&req.session_id) {
            return GateDispatchOutcome::SkippedReserved {
                reserved_by: existing.source.clone(),
            };
        }
        if self.busy_sessions.contains(&req.session_id) {
            return GateDispatchOutcome::SkippedSessionBusy;
        }
        let key = Self::dedupe_key(&req);
        if let Some((src, _)) = self
            .recent_dedupes
            .get(&(req.session_id.clone(), key.clone()))
        {
            return GateDispatchOutcome::SkippedSemanticDedupe {
                coalesced_by: src.clone(),
            };
        }
        let token = self.next_token;
        self.next_token += 1;
        if req.semantic_dedupe_hold_ms > 0 {
            self.recent_dedupes.insert(
                (req.session_id.clone(), key.clone()),
                (
                    req.source.clone(),
                    now_ms.saturating_add(req.semantic_dedupe_hold_ms),
                ),
            );
        }
        if req.post_dispatch_hold_ms > 0 {
            self.reservations.insert(
                req.session_id,
                GateReservation {
                    source: req.source,
                    expires_at_ms: now_ms.saturating_add(req.post_dispatch_hold_ms),
                },
            );
        }
        GateDispatchOutcome::Dispatched {
            token,
            dedupe_key: key,
        }
    }
}

/// Nhãn trạng thái Typestate cho `PlanWork`: bản nháp chưa duyệt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanDraft;
/// Nhãn trạng thái Typestate cho `PlanWork`: đã qua hội đồng Momus duyệt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanApproved;
/// Nhãn trạng thái Typestate cho `PlanWork`: đang thực thi Boulder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanExecuting;
/// Nhãn trạng thái Typestate cho `PlanWork`: đã hoàn tất hợp lệ.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanCompleted;

/// Một đầu mục công việc trong kế hoạch ra mắt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanStepItem {
    pub id: String,
    pub title: String,
    pub category: TaskCategory,
    pub completed: bool,
}

/// Đánh giá kiểm duyệt Momus bắt buộc có đồ thị phụ thuộc, sóng song song và tiêu chí QA.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MomusReview {
    pub has_dependency_graph: bool,
    pub has_parallel_waves: bool,
    pub has_qa_criteria: bool,
    pub notes: String,
}

/// Máy trạng thái Typestate `PlanWork<S>` bảo đảm kế hoạch chưa qua Momus không thể vào thực thi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlanWork<S> {
    pub plan_name: String,
    pub steps: Vec<PlanStepItem>,
    pub work_id: Option<String>,
    pub completed_at_ms: Option<u64>,
    _phase: PhantomData<S>,
}

impl PlanWork<PlanDraft> {
    /// Tạo kế hoạch nháp mới.
    pub fn new(plan_name: &str, steps: Vec<PlanStepItem>) -> Self {
        Self {
            plan_name: plan_name.to_string(),
            steps,
            work_id: None,
            completed_at_ms: None,
            _phase: PhantomData,
        }
    }

    /// Kiểm duyệt kế hoạch qua Momus để chuyển sang `PlanApproved`.
    pub fn approve_with_momus(
        self,
        review: MomusReview,
    ) -> Result<PlanWork<PlanApproved>, StudioError> {
        if self.steps.is_empty()
            || !review.has_dependency_graph
            || !review.has_parallel_waves
            || !review.has_qa_criteria
        {
            return Err(StudioError::PlanValidation(format!(
                "Momus từ chối '{}': {}",
                self.plan_name, review.notes
            )));
        }
        Ok(PlanWork {
            plan_name: self.plan_name,
            steps: self.steps,
            work_id: None,
            completed_at_ms: None,
            _phase: PhantomData,
        })
    }
}

impl PlanWork<PlanApproved> {
    /// Bắt đầu thực thi kế hoạch đã duyệt (`PlanExecuting`).
    pub fn start_boulder(self, work_id: &str) -> PlanWork<PlanExecuting> {
        PlanWork {
            plan_name: self.plan_name,
            steps: self.steps,
            work_id: Some(work_id.to_string()),
            completed_at_ms: None,
            _phase: PhantomData,
        }
    }
}

impl PlanWork<PlanExecuting> {
    /// Đánh dấu một đầu mục trong kế hoạch đã hoàn tất.
    pub fn complete_step(&mut self, step_id: &str) -> Result<(), StudioError> {
        let item = self
            .steps
            .iter_mut()
            .find(|s| s.id == step_id)
            .ok_or_else(|| StudioError::PlanValidation(format!("không tìm thấy bước {step_id}")))?;
        item.completed = true;
        Ok(())
    }

    /// Chốt hoàn tất kế hoạch sau cổng cuối cùng (`PlanCompleted`).
    pub fn finalize(
        self,
        final_gate_approved: bool,
        now_ms: u64,
    ) -> Result<PlanWork<PlanCompleted>, StudioError> {
        let remaining = self.steps.iter().filter(|s| !s.completed).count();
        if remaining > 0 {
            return Err(StudioError::PlanValidation(format!(
                "còn {remaining} bước chưa hoàn tất"
            )));
        }
        if !final_gate_approved {
            return Err(StudioError::PlanValidation(
                "thiếu phê duyệt cổng cuối".to_string(),
            ));
        }
        Ok(PlanWork {
            plan_name: self.plan_name,
            steps: self.steps,
            work_id: self.work_id,
            completed_at_ms: Some(now_ms),
            _phase: PhantomData,
        })
    }
}

/// Trạng thái công việc Boulder bền vững.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoulderWorkStatus {
    Active,
    Paused,
    Completed,
}

/// Hồ sơ một đầu việc trong `BoulderState`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoulderWork {
    pub work_id: String,
    pub status: BoulderWorkStatus,
    pub updated_at_ms: u64,
}

/// Kho trạng thái Boulder theo dõi tiến độ và hạ cấp việc treo.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BoulderState {
    pub active_work_id: Option<String>,
    pub works: BTreeMap<String, BoulderWork>,
}

impl BoulderState {
    /// Hạ cấp các đầu việc `Active` bất động quá `threshold_ms` sang `Paused`.
    pub fn reconcile_stale_works(&mut self, now_ms: u64, threshold_ms: u64) -> Vec<String> {
        let mut paused = Vec::new();
        for (id, w) in &mut self.works {
            if w.status == BoulderWorkStatus::Active
                && now_ms.saturating_sub(w.updated_at_ms) >= threshold_ms
            {
                w.status = BoulderWorkStatus::Paused;
                paused.push(id.clone());
            }
        }
        paused
    }
}

/// Kết quả mỗi vòng của bộ tiếp tục `GoalLoopState`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GoalStepOutcome {
    Continue,
    Completed,
    StoppedStagnated,
    StoppedMaxIterations,
}

/// Vòng lặp tiếp tục `Goal` chịu sự kiểm chứng của Oracle và trần trì trệ.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoalLoopState {
    pub iteration: u32,
    pub max_iterations: u32,
    pub stagnation_count: u32,
    pub max_stagnation: u32,
    pub oracle_verified: bool,
    pub active: bool,
}

impl GoalLoopState {
    /// Tạo trạng thái vòng lặp `Goal`.
    pub fn new(max_iterations: u32, max_stagnation: u32) -> Self {
        Self {
            iteration: 0,
            max_iterations,
            stagnation_count: 0,
            max_stagnation,
            oracle_verified: false,
            active: true,
        }
    }

    /// Đánh giá một nhịp idle của tác tử theo tiến độ thực tế và phán quyết Oracle.
    pub fn advance_on_idle(&mut self, made_progress: bool, oracle_ok: bool) -> GoalStepOutcome {
        if oracle_ok {
            self.oracle_verified = true;
            self.active = false;
            return GoalStepOutcome::Completed;
        }
        self.iteration += 1;
        if made_progress {
            self.stagnation_count = 0;
        } else {
            self.stagnation_count += 1;
        }
        if self.stagnation_count >= self.max_stagnation {
            self.active = false;
            return GoalStepOutcome::StoppedStagnated;
        }
        if self.iteration >= self.max_iterations {
            self.active = false;
            return GoalStepOutcome::StoppedMaxIterations;
        }
        GoalStepOutcome::Continue
    }
}

// ============================================================================
// 3. OPENDESIGN (CH119): TOKEN_SCHEMA 4 TẦNG, FIGMA IR, HUET ZIPPER & JURY
// ============================================================================

/// Bốn tầng ngữ nghĩa của Design Token trong `TOKEN_SCHEMA` (cộng `CExtension` cho thương hiệu).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TokenLayer {
    A1Identity,
    A1Structure,
    A2Fallback,
    BSlotAlias,
    CExtension,
}

/// Đặc tả một token chuẩn trong hợp đồng `TOKEN_SCHEMA`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TokenSpec {
    pub name: &'static str,
    pub layer: TokenLayer,
    pub fallback: Option<&'static str>,
    pub alias_to: Option<&'static str>,
}

/// Hợp đồng Design Token 4 tầng chuẩn hóa dùng chung cho toàn Studio.
pub const TOKEN_SCHEMA: &[TokenSpec] = &[
    TokenSpec {
        name: "--bg",
        layer: TokenLayer::A1Identity,
        fallback: None,
        alias_to: None,
    },
    TokenSpec {
        name: "--fg",
        layer: TokenLayer::A1Identity,
        fallback: None,
        alias_to: None,
    },
    TokenSpec {
        name: "--accent",
        layer: TokenLayer::A1Identity,
        fallback: None,
        alias_to: None,
    },
    TokenSpec {
        name: "--font-sans",
        layer: TokenLayer::A1Identity,
        fallback: None,
        alias_to: None,
    },
    TokenSpec {
        name: "--space-md",
        layer: TokenLayer::A1Structure,
        fallback: None,
        alias_to: None,
    },
    TokenSpec {
        name: "--radius-md",
        layer: TokenLayer::A1Structure,
        fallback: None,
        alias_to: None,
    },
    TokenSpec {
        name: "--container-max",
        layer: TokenLayer::A1Structure,
        fallback: None,
        alias_to: None,
    },
    TokenSpec {
        name: "--surface",
        layer: TokenLayer::A2Fallback,
        fallback: Some("#ffffff"),
        alias_to: None,
    },
    TokenSpec {
        name: "--fg-2",
        layer: TokenLayer::A2Fallback,
        fallback: Some("#475569"),
        alias_to: None,
    },
    TokenSpec {
        name: "--border",
        layer: TokenLayer::A2Fallback,
        fallback: Some("#e2e8f0"),
        alias_to: None,
    },
    TokenSpec {
        name: "--card-bg",
        layer: TokenLayer::BSlotAlias,
        fallback: None,
        alias_to: Some("var(--surface)"),
    },
    TokenSpec {
        name: "--meta",
        layer: TokenLayer::BSlotAlias,
        fallback: None,
        alias_to: Some("var(--fg-2)"),
    },
];

/// Kết quả kiểm toán tập Design Token và giới hạn `<= 2 --accent`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenLintReport {
    pub ok: bool,
    pub accent_usage_count: usize,
    pub errors: Vec<String>,
}

/// Tập liên kết Design Token đã biên dịch từ màu hạt giống (`Seed`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenSet {
    pub bindings: BTreeMap<String, (TokenLayer, String)>,
    pub c_allowlist: BTreeSet<String>,
}

impl TokenSet {
    /// Biên dịch bảng token 4 tầng tất định từ màu nhấn chủ đạo và chế độ sáng/tối.
    pub fn from_seed(accent_hex: &str, dark: bool) -> Self {
        let mut bindings = BTreeMap::new();
        let (bg, fg, surface, fg2, border) = if dark {
            ("#0f172a", "#f8fafc", "#1e293b", "#cbd5e1", "#334155")
        } else {
            ("#f8fafc", "#0f172a", "#ffffff", "#475569", "#e2e8f0")
        };
        let values = [
            ("--bg", bg),
            ("--fg", fg),
            ("--accent", accent_hex),
            ("--font-sans", "Inter, system-ui, sans-serif"),
            ("--space-md", "16px"),
            ("--radius-md", "8px"),
            ("--container-max", "960px"),
            ("--surface", surface),
            ("--fg-2", fg2),
            ("--border", border),
            ("--card-bg", "var(--surface)"),
            ("--meta", "var(--fg-2)"),
        ];
        for spec in TOKEN_SCHEMA {
            let val = values
                .iter()
                .find(|(k, _)| *k == spec.name)
                .map(|(_, v)| *v)
                .or(spec.alias_to)
                .or(spec.fallback)
                .unwrap_or("#000000");
            bindings.insert(spec.name.to_string(), (spec.layer, val.to_string()));
        }
        Self {
            bindings,
            c_allowlist: BTreeSet::from(["--hero-glow".to_string()]),
        }
    }

    /// Trích các tham chiếu `var(--...)` trong một biểu thức CSS.
    pub fn extract_var_refs(expr: &str) -> Vec<String> {
        let mut out = Vec::new();
        let mut rest = expr;
        while let Some(idx) = rest.find("var(") {
            let after = &rest[idx + 4..];
            if let Some(end) = after.find(')') {
                let inner = after[..end].trim();
                let name = inner.split(',').next().unwrap_or("").trim();
                if name.starts_with("--") {
                    out.push(name.to_string());
                }
                rest = &after[end + 1..];
            } else {
                break;
            }
        }
        out
    }

    /// Phát hiện chu trình tham chiếu `var(--*)` bằng DFS 3 màu (0 = chưa thăm, 1 = đang thăm, 2 = xong).
    pub fn detect_var_cycles(&self) -> Vec<String> {
        fn dfs(
            node: &str,
            bindings: &BTreeMap<String, (TokenLayer, String)>,
            state: &mut BTreeMap<String, u8>,
            cycles: &mut Vec<String>,
        ) {
            state.insert(node.to_string(), 1);
            if let Some((_, val)) = bindings.get(node) {
                for dep in TokenSet::extract_var_refs(val) {
                    match state.get(&dep).copied().unwrap_or(0) {
                        1 => cycles.push(format!("chu trình var(): {node} -> {dep}")),
                        0 if bindings.contains_key(&dep) => dfs(&dep, bindings, state, cycles),
                        _ => {}
                    }
                }
            }
            state.insert(node.to_string(), 2);
        }
        let mut state: BTreeMap<String, u8> =
            self.bindings.keys().map(|k| (k.clone(), 0)).collect();
        let mut cycles = Vec::new();
        for k in self.bindings.keys() {
            if state.get(k).copied().unwrap_or(0) == 0 {
                dfs(k, &self.bindings, &mut state, &mut cycles);
            }
        }
        cycles
    }

    /// Kiểm chứng đủ `TOKEN_SCHEMA`, allowlist tầng C, không chu trình `var()` và `<= 2 --accent`.
    pub fn validate(&self, html_opt: Option<&str>) -> TokenLintReport {
        let mut errors = Vec::new();
        for spec in TOKEN_SCHEMA {
            if !self.bindings.contains_key(spec.name) {
                errors.push(format!("thiếu token bắt buộc '{}'", spec.name));
            }
        }
        for (name, (layer, val)) in &self.bindings {
            if *layer == TokenLayer::CExtension && !self.c_allowlist.contains(name) {
                errors.push(format!("token tầng C '{name}' ngoài allowlist"));
            }
            for dep in Self::extract_var_refs(val) {
                if !self.bindings.contains_key(&dep) {
                    errors.push(format!(
                        "token '{name}' tham chiếu biến chưa khai báo '{dep}'"
                    ));
                }
            }
        }
        errors.extend(self.detect_var_cycles());

        let accent_usage_count = html_opt.map_or(0, |html| html.matches("var(--accent)").count());
        if accent_usage_count > 2 {
            errors.push(format!(
                "vượt ngân sách màu nhấn: dùng var(--accent) {accent_usage_count} lần (tối đa 2)"
            ));
        }
        TokenLintReport {
            ok: errors.is_empty(),
            accent_usage_count,
            errors,
        }
    }

    /// Kết xuất khối `:root { ... }` tất định theo thứ tự `BTreeMap`.
    pub fn emit_css(&self) -> String {
        let mut out = String::from(":root {\n");
        for (k, (_, v)) in &self.bindings {
            out.push_str(&format!("  {k}: {v};\n"));
        }
        out.push_str("}\n");
        out
    }
}

/// Hướng sắp xếp Auto-Layout của khung thiết kế.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlexDir {
    Vertical,
    Horizontal,
}

/// Kiểu dáng gắn với mỗi nút trên cây cảnh `DesignNode`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeStyle {
    pub color: Option<String>,
    pub background: Option<String>,
    pub font_size: u32,
}

impl Default for NodeStyle {
    fn default() -> Self {
        Self {
            color: Some("var(--fg)".to_string()),
            background: None,
            font_size: 16,
        }
    }
}

/// Cây cảnh Figma Capture IR bất biến với chia sẻ cấu trúc `Rc<DesignNode>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DesignNode {
    Frame {
        id: String,
        name: String,
        dir: FlexDir,
        gap: u32,
        padding: u32,
        style: NodeStyle,
        children: Vec<Rc<DesignNode>>,
    },
    Text {
        id: String,
        content: String,
        style: NodeStyle,
    },
    Rect {
        id: String,
        width: u32,
        height: u32,
        style: NodeStyle,
    },
}

impl DesignNode {
    /// Định danh duy nhất của nút cảnh.
    pub fn id(&self) -> &str {
        match self {
            Self::Frame { id, .. } | Self::Text { id, .. } | Self::Rect { id, .. } => id,
        }
    }

    /// Lát cắt các nút con trực tiếp.
    pub fn children(&self) -> &[Rc<DesignNode>] {
        match self {
            Self::Frame { children, .. } => children,
            Self::Text { .. } | Self::Rect { .. } => &[],
        }
    }
}

/// Phép gấp tổng quát (Catamorphism) trên cây `Rc<DesignNode>`.
pub fn fold_design_node<R>(node: &Rc<DesignNode>, alg: &dyn Fn(&DesignNode, Vec<R>) -> R) -> R {
    let children_res = node
        .children()
        .iter()
        .map(|c| fold_design_node(c, alg))
        .collect();
    alg(node.as_ref(), children_res)
}

/// Hộp tọa độ đã giải Auto-Layout gồm cả tọa độ tuyệt đối (`abs`) và tọa độ tương đối theo cha (`rel`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutBox {
    pub id: String,
    pub abs_x: u32,
    pub abs_y: u32,
    pub rel_x: u32,
    pub rel_y: u32,
    pub width: u32,
    pub height: u32,
    pub children: Vec<LayoutBox>,
}

#[derive(Debug, Clone)]
struct MeasuredNode {
    width: u32,
    height: u32,
    children: Vec<MeasuredNode>,
}

fn measure_subtree(node: &Rc<DesignNode>) -> MeasuredNode {
    fold_design_node(node, &|n, kids: Vec<MeasuredNode>| match n {
        DesignNode::Text { content, style, .. } => MeasuredNode {
            width: ((content.chars().count() as u32).max(4) * (style.font_size / 2).max(6))
                .min(880),
            height: style.font_size + 12,
            children: Vec::new(),
        },
        DesignNode::Rect { width, height, .. } => MeasuredNode {
            width: *width,
            height: *height,
            children: Vec::new(),
        },
        DesignNode::Frame {
            dir, gap, padding, ..
        } => {
            let mut w = 0u32;
            let mut h = 0u32;
            for (idx, k) in kids.iter().enumerate() {
                let g = if idx > 0 { *gap } else { 0 };
                match dir {
                    FlexDir::Vertical => {
                        w = w.max(k.width);
                        h += k.height + g;
                    }
                    FlexDir::Horizontal => {
                        w += k.width + g;
                        h = h.max(k.height);
                    }
                }
            }
            MeasuredNode {
                width: w + padding * 2,
                height: h + padding * 2,
                children: kids,
            }
        }
    })
}

fn allocate_layout(
    node: &Rc<DesignNode>,
    measured: &MeasuredNode,
    parent_abs_x: u32,
    parent_abs_y: u32,
    rel_x: u32,
    rel_y: u32,
) -> LayoutBox {
    let abs_x = parent_abs_x + rel_x;
    let abs_y = parent_abs_y + rel_y;
    let mut children_boxes = Vec::new();
    if let DesignNode::Frame {
        dir, gap, padding, ..
    } = node.as_ref()
    {
        let mut cursor_x = *padding;
        let mut cursor_y = *padding;
        for (child, m_child) in node.children().iter().zip(&measured.children) {
            children_boxes.push(allocate_layout(
                child, m_child, abs_x, abs_y, cursor_x, cursor_y,
            ));
            match dir {
                FlexDir::Vertical => cursor_y += m_child.height + *gap,
                FlexDir::Horizontal => cursor_x += m_child.width + *gap,
            }
        }
    }
    LayoutBox {
        id: node.id().to_string(),
        abs_x,
        abs_y,
        rel_x,
        rel_y,
        width: measured.width,
        height: measured.height,
        children: children_boxes,
    }
}

/// Giải Auto-Layout 2 lượt: Lượt 1 đo nội tại từ dưới lên; Lượt 2 phân bổ tọa độ `abs`/`rel` từ trên xuống.
pub fn solve_layout(root: &Rc<DesignNode>) -> LayoutBox {
    let measured = measure_subtree(root);
    allocate_layout(root, &measured, 0, 0, 0, 0)
}

/// Kết xuất Figma Capture IR JSON v1 từ cây cảnh và hộp bố cục đã giải.
pub fn emit_figma_ir_json(layout: &LayoutBox, node: &Rc<DesignNode>) -> String {
    let kind = match node.as_ref() {
        DesignNode::Frame { .. } => "FRAME",
        DesignNode::Text { .. } => "TEXT",
        DesignNode::Rect { .. } => "RECTANGLE",
    };
    let children_json: Vec<String> = node
        .children()
        .iter()
        .zip(&layout.children)
        .map(|(cn, cl)| emit_figma_ir_json(cl, cn))
        .collect();
    format!(
        "{{\"version\":1,\"id\":\"{}\",\"type\":\"{kind}\",\"abs\":[{},{}],\"rel\":[{},{}],\"size\":[{},{}],\"children\":[{}]}}",
        escape_json(node.id()),
        layout.abs_x,
        layout.abs_y,
        layout.rel_x,
        layout.rel_y,
        layout.width,
        layout.height,
        children_json.join(",")
    )
}

/// Biên dịch cây cảnh `DesignNode` và `TokenSet` thành HTML5 ngữ nghĩa sẵn sàng kiểm toán SEO.
pub fn render_design_html(
    node: &Rc<DesignNode>,
    tokens: &TokenSet,
    page_title: &str,
    meta_desc: Option<&str>,
    canonical_url: &str,
    links: &[(&str, &str)],
) -> String {
    let body_inner = fold_design_node(node, &|n, kids: Vec<String>| match n {
        DesignNode::Text { id, content, style } => {
            let color = style.color.as_deref().unwrap_or("var(--fg)");
            if id == "hero-title" {
                format!(
                    "<h1 data-od-id=\"{}\" style=\"color:{color}\">{}</h1>",
                    escape_html(id),
                    escape_html(content)
                )
            } else {
                format!(
                    "<p data-od-id=\"{}\" style=\"color:{color}\">{}</p>",
                    escape_html(id),
                    escape_html(content)
                )
            }
        }
        DesignNode::Rect {
            id, width, height, ..
        } => format!(
            "<div data-od-id=\"{}\" data-rect=\"{width}x{height}\"></div>",
            escape_html(id)
        ),
        DesignNode::Frame { id, style, .. } => {
            let bg = style.background.as_deref().unwrap_or("var(--surface)");
            format!(
                "<section data-od-id=\"{}\" style=\"background:{bg}\">{}</section>",
                escape_html(id),
                kids.join("")
            )
        }
    });
    let meta_tag = meta_desc.map_or_else(String::new, |d| {
        format!(
            "  <meta name=\"description\" content=\"{}\">\n",
            escape_html(d)
        )
    });
    let nav_links: String = links
        .iter()
        .map(|(href, label)| {
            format!(
                "<a href=\"{}\">{}</a>",
                escape_html(href),
                escape_html(label)
            )
        })
        .collect::<Vec<_>>()
        .join(" ");
    format!(
        "<!doctype html>\n<html lang=\"en\">\n<head>\n  <meta charset=\"utf-8\">\n  <title>{}</title>\n{meta_tag}  <link rel=\"canonical\" href=\"{}\">\n  <style>\n{}  </style>\n</head>\n<body>\n  <main>{body_inner}</main>\n  <nav>{nav_links}</nav>\n</body>\n</html>\n",
        escape_html(page_title),
        escape_html(canonical_url),
        tokens.emit_css()
    )
}

/// Dựng cây cảnh trang đích sản phẩm Aurora Studio mặc định.
pub fn sample_product_scene() -> Rc<DesignNode> {
    Rc::new(DesignNode::Frame {
        id: "hero-root".to_string(),
        name: "HeroSection".to_string(),
        dir: FlexDir::Vertical,
        gap: 16,
        padding: 24,
        style: NodeStyle {
            color: Some("var(--fg)".to_string()),
            background: Some("var(--surface)".to_string()),
            font_size: 16,
        },
        children: vec![
            Rc::new(DesignNode::Text {
                id: "hero-title".to_string(),
                content: "Aurora Studio — Functional Agentic Workflows".to_string(),
                style: NodeStyle {
                    color: Some("var(--fg)".to_string()),
                    background: None,
                    font_size: 32,
                },
            }),
            Rc::new(DesignNode::Text {
                id: "hero-subtitle".to_string(),
                content: "Deterministic Rust 2024 agent harness for design, code edits, and SEO verification.".to_string(),
                style: NodeStyle {
                    color: Some("var(--fg-2)".to_string()),
                    background: None,
                    font_size: 16,
                },
            }),
            Rc::new(DesignNode::Frame {
                id: "hero-cta-row".to_string(),
                name: "CtaRow".to_string(),
                dir: FlexDir::Horizontal,
                gap: 12,
                padding: 8,
                style: NodeStyle::default(),
                children: vec![
                    Rc::new(DesignNode::Text {
                        id: "cta-primary".to_string(),
                        content: "Launch Workspace".to_string(),
                        style: NodeStyle {
                            color: Some("var(--accent)".to_string()),
                            background: None,
                            font_size: 18,
                        },
                    }),
                    Rc::new(DesignNode::Rect {
                        id: "hero-badge".to_string(),
                        width: 120,
                        height: 36,
                        style: NodeStyle::default(),
                    }),
                ],
            }),
        ],
    })
}

/// Mẩu bánh mì ngữ cảnh cha khi đi xuống bằng Huet Tree Zipper.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrameCrumb {
    pub id: String,
    pub name: String,
    pub dir: FlexDir,
    pub gap: u32,
    pub padding: u32,
    pub style: NodeStyle,
    pub left: Vec<Rc<DesignNode>>,
    pub right: Vec<Rc<DesignNode>>,
}

/// Con trỏ cây hai chiều Huet `NodeZipper` trên cây bất biến `Rc<DesignNode>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeZipper {
    pub focus: Rc<DesignNode>,
    pub crumbs: Vec<FrameCrumb>,
}

impl NodeZipper {
    /// Mở Zipper tại nút gốc.
    pub fn from_root(root: Rc<DesignNode>) -> Self {
        Self {
            focus: root,
            crumbs: Vec::new(),
        }
    }

    /// Đi xuống con thứ `index`.
    pub fn go_down(&self, index: usize) -> Result<Self, StudioError> {
        match self.focus.as_ref() {
            DesignNode::Frame {
                id,
                name,
                dir,
                gap,
                padding,
                style,
                children,
            } => {
                if index >= children.len() {
                    return Err(StudioError::ZipperPatchFailed(format!(
                        "chỉ số {index} vượt quá {} của {id}",
                        children.len()
                    )));
                }
                let mut crumbs = self.crumbs.clone();
                crumbs.push(FrameCrumb {
                    id: id.clone(),
                    name: name.clone(),
                    dir: *dir,
                    gap: *gap,
                    padding: *padding,
                    style: style.clone(),
                    left: children[..index].to_vec(),
                    right: children[index + 1..].to_vec(),
                });
                Ok(Self {
                    focus: Rc::clone(&children[index]),
                    crumbs,
                })
            }
            _ => Err(StudioError::ZipperPatchFailed(format!(
                "nút lá '{}' không có con",
                self.focus.id()
            ))),
        }
    }

    /// Đi ngược lên cha một bậc bằng `Rc::clone` các nhánh anh chị em không đổi.
    pub fn go_up(&self) -> Result<Self, StudioError> {
        let mut crumbs = self.crumbs.clone();
        let c = crumbs
            .pop()
            .ok_or_else(|| StudioError::ZipperPatchFailed("đang ở gốc".to_string()))?;
        let mut children = Vec::with_capacity(c.left.len() + 1 + c.right.len());
        children.extend(c.left);
        children.push(Rc::clone(&self.focus));
        children.extend(c.right);
        Ok(Self {
            focus: Rc::new(DesignNode::Frame {
                id: c.id,
                name: c.name,
                dir: c.dir,
                gap: c.gap,
                padding: c.padding,
                style: c.style,
                children,
            }),
            crumbs,
        })
    }

    /// Đóng Zipper ngược về gốc: `to_root(focus_path(doc, p)) == doc`.
    pub fn to_root(&self) -> Rc<DesignNode> {
        let mut cur = self.clone();
        while let Ok(up) = cur.go_up() {
            cur = up;
        }
        cur.focus
    }

    /// Hội tụ theo đường dẫn `"root"` hoặc `"path-0-1-2"`.
    pub fn focus_path(root: Rc<DesignNode>, path: &str) -> Result<Self, StudioError> {
        if path == "root" {
            return Ok(Self::from_root(root));
        }
        let rest = path
            .strip_prefix("path-")
            .ok_or_else(|| StudioError::ZipperPatchFailed(format!("đường dẫn sai: {path}")))?;
        let mut z = Self::from_root(root);
        for seg in rest.split('-') {
            let idx = seg
                .parse::<usize>()
                .map_err(|_| StudioError::ZipperPatchFailed(format!("chỉ số sai: {seg}")))?;
            z = z.go_down(idx)?;
        }
        Ok(z)
    }

    /// Hội tụ theo `id` phần tử.
    pub fn focus_by_id(root: Rc<DesignNode>, target_id: &str) -> Result<Self, StudioError> {
        fn search(z: NodeZipper, target_id: &str) -> Option<NodeZipper> {
            if z.focus.id() == target_id {
                return Some(z);
            }
            for i in 0..z.focus.children().len() {
                if let Ok(down) = z.go_down(i)
                    && let Some(found) = search(down, target_id)
                {
                    return Some(found);
                }
            }
            None
        }
        search(Self::from_root(root), target_id)
            .ok_or_else(|| StudioError::ZipperPatchFailed(format!("không thấy nút '{target_id}'")))
    }

    /// Thay thế nút đang hội tụ và giữ nguyên breadcrumb.
    pub fn replace_focus(&self, new_focus: Rc<DesignNode>) -> Self {
        Self {
            focus: new_focus,
            crumbs: self.crumbs.clone(),
        }
    }

    /// Xóa nút đang hội tụ, từ chối xóa gốc hoặc con duy nhất còn lại của gốc.
    pub fn remove_focus(&self) -> Result<Rc<DesignNode>, StudioError> {
        if self.crumbs.is_empty() {
            return Err(StudioError::ZipperPatchFailed(
                "cấm xóa nút gốc".to_string(),
            ));
        }
        let mut crumbs = self.crumbs.clone();
        let parent = crumbs
            .pop()
            .ok_or_else(|| StudioError::ZipperPatchFailed("cấm xóa nút gốc".to_string()))?;
        if crumbs.is_empty() && parent.left.is_empty() && parent.right.is_empty() {
            return Err(StudioError::ZipperPatchFailed(
                "cấm xóa phần tử con cuối cùng của gốc".to_string(),
            ));
        }
        let mut children = Vec::with_capacity(parent.left.len() + parent.right.len());
        children.extend(parent.left);
        children.extend(parent.right);
        let next_parent = Rc::new(DesignNode::Frame {
            id: parent.id,
            name: parent.name,
            dir: parent.dir,
            gap: parent.gap,
            padding: parent.padding,
            style: parent.style,
            children,
        });
        Ok(Self {
            focus: next_parent,
            crumbs,
        }
        .to_root())
    }
}

/// Các phép vá trực tiếp trên cây cảnh qua `NodeZipper`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DesignPatch {
    SetText {
        id: String,
        text: String,
    },
    SetStyle {
        id: String,
        color: Option<String>,
        background: Option<String>,
    },
    RemoveNode {
        id: String,
    },
}

/// Áp dụng bản vá `DesignPatch` trực tiếp bằng Huet `NodeZipper` mà không cần gọi LLM.
pub fn apply_design_patch(
    root: &Rc<DesignNode>,
    patch: &DesignPatch,
) -> Result<Rc<DesignNode>, StudioError> {
    match patch {
        DesignPatch::SetText { id, text } => {
            let z = NodeZipper::focus_by_id(Rc::clone(root), id)?;
            match z.focus.as_ref() {
                DesignNode::Text { id, style, .. } => {
                    let next = Rc::new(DesignNode::Text {
                        id: id.clone(),
                        content: text.clone(),
                        style: style.clone(),
                    });
                    Ok(z.replace_focus(next).to_root())
                }
                _ => Err(StudioError::ZipperPatchFailed(format!(
                    "nút '{id}' không phải Text để sửa văn bản trực tiếp"
                ))),
            }
        }
        DesignPatch::SetStyle {
            id,
            color,
            background,
        } => {
            let z = NodeZipper::focus_by_id(Rc::clone(root), id)?;
            let mut next_node = (*z.focus).clone();
            let style = match &mut next_node {
                DesignNode::Frame { style, .. }
                | DesignNode::Text { style, .. }
                | DesignNode::Rect { style, .. } => style,
            };
            if let Some(c) = color {
                style.color = Some(c.clone());
            }
            if let Some(bg) = background {
                style.background = Some(bg.clone());
            }
            Ok(z.replace_focus(Rc::new(next_node)).to_root())
        }
        DesignPatch::RemoveNode { id } => {
            let z = NodeZipper::focus_by_id(Rc::clone(root), id)?;
            z.remove_focus()
        }
    }
}

/// Vai trò giám khảo trong Hội đồng Critique Theater.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PanelistRole {
    Designer,
    Critic,
    Brand,
    A11y,
    Copy,
}

impl PanelistRole {
    const fn weight(self) -> f64 {
        match self {
            Self::Designer => 0.0,
            Self::Critic => 0.4,
            Self::Brand => 0.2,
            Self::A11y => 0.2,
            Self::Copy => 0.2,
        }
    }
}

/// Pha của Hội đồng Critique Theater (pha kết thúc `Shipped` có tính dính).
#[derive(Debug, Clone, PartialEq)]
pub enum CritiquePhase {
    Idle,
    Running {
        run_id: String,
        active_round: u32,
    },
    Shipped {
        run_id: String,
        round: u32,
        composite: f64,
    },
    Rejected {
        run_id: String,
        round: u32,
        composite: f64,
        must_fixes: Vec<String>,
    },
}

/// Xô lưu trữ kết quả độc lập theo từng vòng chấm điểm (`BTreeMap<u32, RoundRecord>`).
#[derive(Debug, Clone, PartialEq)]
pub struct RoundRecord {
    pub round: u32,
    pub scores: BTreeMap<PanelistRole, f64>,
    pub must_fixes: Vec<String>,
    pub composite: f64,
}

/// Trạng thái Hội đồng Thẩm định Thiết kế Critique Theater (`score >= 8.0` mới cho Ship).
#[derive(Debug, Clone, PartialEq)]
pub struct CritiqueJuryState {
    pub phase: CritiquePhase,
    pub rounds: BTreeMap<u32, RoundRecord>,
    pub threshold: f64,
}

impl CritiqueJuryState {
    /// Tạo trạng thái Hội đồng mặc định với ngưỡng phát hành `8.0`.
    pub fn new(threshold: f64) -> Self {
        Self {
            phase: CritiquePhase::Idle,
            rounds: BTreeMap::new(),
            threshold,
        }
    }
}

/// Tính điểm tổng hợp có trọng số cho các giám khảo có mặt.
pub fn compute_composite_score(scores: &BTreeMap<PanelistRole, f64>) -> f64 {
    let total_w: f64 = scores.keys().map(|r| r.weight()).sum();
    if total_w < 1e-9 {
        return 0.0;
    }
    scores.iter().map(|(r, s)| (r.weight() / total_w) * s).sum()
}

/// Bộ giảm thuần hàm cho Critique Jury: cô lập từng vòng trong `BTreeMap` và khóa dính `Shipped`.
pub fn reduce_critique_round(
    mut state: CritiqueJuryState,
    run_id: &str,
    round: u32,
    scores: BTreeMap<PanelistRole, f64>,
    must_fixes: Vec<String>,
) -> CritiqueJuryState {
    if matches!(state.phase, CritiquePhase::Shipped { .. }) {
        return state;
    }
    let composite = compute_composite_score(&scores);
    state.rounds.insert(
        round,
        RoundRecord {
            round,
            scores,
            must_fixes: must_fixes.clone(),
            composite,
        },
    );
    if composite >= state.threshold - 1e-9 && must_fixes.is_empty() {
        state.phase = CritiquePhase::Shipped {
            run_id: run_id.to_string(),
            round,
            composite,
        };
    } else {
        state.phase = CritiquePhase::Rejected {
            run_id: run_id.to_string(),
            round,
            composite,
            must_fixes,
        };
    }
    state
}

// ============================================================================
// 4. OH-MY-PI (CH117): HASHLINE V2, TTSR ROLLBACK & COW WORKSPACE OVERLAY
// ============================================================================

/// Thẻ băm nội dung 16-bit `[path#4HEX]` cho Hashline v2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SnapshotTag(pub u16);

impl fmt::Display for SnapshotTag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04X}", self.0)
    }
}

/// Tính thẻ băm streaming bỏ qua `' '`, `'\t'`, `'\r'` cuối mỗi dòng.
pub fn compute_file_tag(text: &str) -> SnapshotTag {
    let mut normalized = String::with_capacity(text.len());
    for seg in text.split_inclusive('\n') {
        if let Some(body) = seg.strip_suffix('\n') {
            normalized.push_str(body.trim_end_matches([' ', '\t', '\r']));
            normalized.push('\n');
        } else {
            normalized.push_str(seg.trim_end_matches([' ', '\t', '\r']));
        }
    }
    SnapshotTag((xxh32(normalized.as_bytes(), 0) & 0xFFFF) as u16)
}

/// Định dạng tiêu đề tệp chuẩn `[path#4HEX]`.
pub fn format_file_header(path: &str, tag: SnapshotTag) -> String {
    format!("[{path}#{tag}]")
}

/// Vị trí đích của một hunk Hashline v2 (đánh số dòng từ 1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HashLocator {
    Range { start: usize, end: usize },
    GapAfter(usize),
    Eof,
}

/// Các phép toán chỉnh sửa mức hunk của Hashline v2.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HashlineOp {
    PutLines {
        target: HashLocator,
        body: Vec<String>,
    },
    Cut {
        target: HashLocator,
        register: Option<String>,
    },
    PutRegister {
        target: HashLocator,
        register: Option<String>,
    },
}

/// Bản vá cho một tệp kèm thẻ băm kỳ vọng `[path#4HEX]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HashFilePatch {
    pub path: String,
    pub expected_tag: SnapshotTag,
    pub hunks: Vec<HashlineOp>,
}

fn parse_hash_locator(tok: &str) -> Result<HashLocator, StudioError> {
    if tok == ">$" {
        return Ok(HashLocator::Eof);
    }
    if let Some(rest) = tok.strip_prefix('>') {
        let line = rest
            .parse::<usize>()
            .map_err(|_| StudioError::HashlineFailed(format!("định vị sai: {tok}")))?;
        return Ok(HashLocator::GapAfter(line));
    }
    if let Some((a, b)) = tok.split_once(".=") {
        let start = a
            .parse::<usize>()
            .map_err(|_| StudioError::HashlineFailed(format!("số dòng sai: {a}")))?;
        let end = b
            .parse::<usize>()
            .map_err(|_| StudioError::HashlineFailed(format!("số dòng sai: {b}")))?;
        if start == 0 || start > end {
            return Err(StudioError::HashlineFailed(format!(
                "khoảng dòng không hợp lệ {start}.={end}"
            )));
        }
        return Ok(HashLocator::Range { start, end });
    }
    Err(StudioError::HashlineFailed(format!(
        "định vị Hashline không hợp lệ: '{tok}'"
    )))
}

/// Phân tích văn bản Hashline v2 DSL (`[path#4HEX]`, `PUT`, `CUT`, `@register`).
pub fn parse_hashline_v2(dsl: &str) -> Result<Vec<HashFilePatch>, StudioError> {
    let raw_lines: Vec<&str> = dsl.lines().collect();
    let mut files = Vec::new();
    let mut cur: Option<HashFilePatch> = None;
    let mut i = 0usize;
    while i < raw_lines.len() {
        let trimmed = raw_lines[i].trim();
        if trimmed.is_empty() {
            i += 1;
            continue;
        }
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            if let Some(prev) = cur.take() {
                files.push(prev);
            }
            let inner = &trimmed[1..trimmed.len() - 1];
            let (path, hex) = inner.rsplit_once('#').ok_or_else(|| {
                StudioError::HashlineFailed(format!("thiếu #4HEX ở tiêu đề '{trimmed}'"))
            })?;
            if hex.len() != 4 {
                return Err(StudioError::HashlineFailed(format!(
                    "thẻ '{hex}' phải đúng 4 ký tự hex"
                )));
            }
            let val = u16::from_str_radix(hex, 16).map_err(|_| {
                StudioError::HashlineFailed(format!("thẻ hex không hợp lệ: '{hex}'"))
            })?;
            cur = Some(HashFilePatch {
                path: path.to_string(),
                expected_tag: SnapshotTag(val),
                hunks: Vec::new(),
            });
            i += 1;
            continue;
        }
        let fp = cur.as_mut().ok_or_else(|| {
            StudioError::HashlineFailed("gặp lệnh hunk trước tiêu đề [path#4HEX]".to_string())
        })?;
        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        match parts.as_slice() {
            ["PUT", loc_tok] => {
                let target = parse_hash_locator(loc_tok)?;
                let mut body = Vec::new();
                i += 1;
                while i < raw_lines.len() {
                    if let Some(plus_line) = raw_lines[i].strip_prefix('+') {
                        body.push(plus_line.to_string());
                        i += 1;
                    } else {
                        break;
                    }
                }
                fp.hunks.push(HashlineOp::PutLines { target, body });
                continue;
            }
            ["PUT", loc_tok, reg] if reg.starts_with('@') => {
                let target = parse_hash_locator(loc_tok)?;
                fp.hunks.push(HashlineOp::PutRegister {
                    target,
                    register: Some(reg[1..].to_string()),
                });
            }
            ["CUT", loc_tok] => {
                let target = parse_hash_locator(loc_tok)?;
                fp.hunks.push(HashlineOp::Cut {
                    target,
                    register: None,
                });
            }
            ["CUT", loc_tok, reg] if reg.starts_with('@') => {
                let target = parse_hash_locator(loc_tok)?;
                fp.hunks.push(HashlineOp::Cut {
                    target,
                    register: Some(reg[1..].to_string()),
                });
            }
            _ => {
                return Err(StudioError::HashlineFailed(format!(
                    "lệnh Hashline không nhận diện được: '{trimmed}'"
                )));
            }
        }
        i += 1;
    }
    if let Some(last) = cur {
        files.push(last);
    }
    if files.is_empty() {
        return Err(StudioError::HashlineFailed("bản vá rỗng".to_string()));
    }
    Ok(files)
}

/// Áp dụng nguyên tử các bản vá Hashline v2 lên VFS (kiểm chứng `seen_tags`, thẻ `[path#4HEX]`,
/// giải quyết `@register` từ dòng gốc và vá đa hunk theo thứ tự từ dưới lên).
pub fn apply_hashline_v2(
    vfs: &BTreeMap<String, String>,
    patches: &[HashFilePatch],
    seen_tags: &BTreeMap<String, SnapshotTag>,
) -> Result<BTreeMap<String, String>, StudioError> {
    let mut next_vfs = vfs.clone();
    let mut registers: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut anon_reg: Vec<String> = Vec::new();

    for fp in patches {
        let Some(seen) = seen_tags.get(&fp.path) else {
            return Err(StudioError::HashlineFailed(format!(
                "chưa từng đọc tệp '{}' (vi phạm seen_tags)",
                fp.path
            )));
        };
        let original = next_vfs.get(&fp.path).ok_or_else(|| {
            StudioError::HashlineFailed(format!("không tìm thấy tệp '{}'", fp.path))
        })?;
        let live_tag = compute_file_tag(original);
        if live_tag != fp.expected_tag || *seen != fp.expected_tag {
            return Err(StudioError::HashlineFailed(format!(
                "thẻ snapshot lỗi thời cho '{}': kỳ vọng {}, hiện tại {}",
                fp.path, fp.expected_tag, live_tag
            )));
        }
        let had_trailing_nl = original.ends_with('\n');
        let mut lines: Vec<String> = original.lines().map(str::to_string).collect();
        let mut concrete_ops: Vec<(usize, usize, Vec<String>)> = Vec::new();

        for op in &fp.hunks {
            match op {
                HashlineOp::Cut { target, register } => {
                    let HashLocator::Range { start, end } = target else {
                        return Err(StudioError::HashlineFailed(
                            "CUT yêu cầu khoảng dòng N.=M".to_string(),
                        ));
                    };
                    if *end > lines.len() {
                        return Err(StudioError::HashlineFailed(
                            "khoảng dòng vượt cuối tệp".to_string(),
                        ));
                    }
                    let cut = lines[(*start - 1)..*end].to_vec();
                    if let Some(name) = register {
                        registers.insert(name.clone(), cut);
                    } else {
                        anon_reg = cut;
                    }
                    concrete_ops.push((*start - 1, *end, Vec::new()));
                }
                HashlineOp::PutLines { target, body } => {
                    concrete_ops.push(resolve_put_span(lines.len(), target, body.clone())?);
                }
                HashlineOp::PutRegister { target, register } => {
                    let body = match register {
                        Some(name) => registers.get(name).cloned().ok_or_else(|| {
                            StudioError::HashlineFailed(format!("thiếu thanh ghi @{name}"))
                        })?,
                        None => anon_reg.clone(),
                    };
                    concrete_ops.push(resolve_put_span(lines.len(), target, body)?);
                }
            }
        }
        concrete_ops.sort_by_key(|(s, e, _)| (*s, *e));
        for w in concrete_ops.windows(2) {
            let (s0, e0, _) = &w[0];
            let (s1, e1, _) = &w[1];
            let overlaps = if s0 == e0 && s1 == e1 {
                s0 == s1
            } else {
                s1 < e0
            };
            if overlaps {
                return Err(StudioError::HashlineFailed(
                    "hai hunk trong cùng tệp chồng lấn dòng".to_string(),
                ));
            }
        }
        for (start, end, body) in concrete_ops.into_iter().rev() {
            lines.splice(start..end, body);
        }
        let mut updated = lines.join("\n");
        if had_trailing_nl && !updated.is_empty() {
            updated.push('\n');
        }
        next_vfs.insert(fp.path.clone(), updated);
    }
    Ok(next_vfs)
}

fn resolve_put_span(
    line_count: usize,
    target: &HashLocator,
    body: Vec<String>,
) -> Result<(usize, usize, Vec<String>), StudioError> {
    match target {
        HashLocator::Range { start, end } => {
            if *end > line_count {
                return Err(StudioError::HashlineFailed(
                    "khoảng PUT vượt cuối tệp".to_string(),
                ));
            }
            Ok((*start - 1, *end, body))
        }
        HashLocator::GapAfter(n) => {
            if *n > line_count {
                return Err(StudioError::HashlineFailed(
                    "vị trí >N vượt cuối tệp".to_string(),
                ));
            }
            Ok((*n, *n, body))
        }
        HashLocator::Eof => Ok((line_count, line_count, body)),
    }
}

/// Luật TTSR giám sát giữa luồng token (`Time-Tested Rules`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TtsrRule {
    pub name: String,
    pub literal_pattern: String,
    pub reminder: String,
    pub interrupt: bool,
}

/// Bản ghi hội thoại phục vụ kiểm chứng hoàn tác phẫu thuật TTSR (`discard` rollback).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TtsrTranscriptMsg {
    User {
        id: String,
        text: String,
        queued_live: bool,
    },
    Assistant {
        id: String,
        text: String,
        tool_call_ids: Vec<String>,
        aborted_empty: bool,
    },
    ToolResult {
        call_id: String,
        output: String,
    },
    TtsrInjection {
        rules: Vec<String>,
        reminder: String,
    },
}

/// Trạng thái bộ đệm luồng TTSR.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TtsrGuardState {
    pub buffer: String,
    pub injected_rules: BTreeSet<String>,
}

/// Nạp delta vào bộ đệm TTSR; nếu khớp luật chưa từng tiêm sẽ kích hoạt ngắt giữa luồng.
pub fn feed_ttsr_stream(
    guard: &mut TtsrGuardState,
    rules: &[TtsrRule],
    delta: &str,
) -> Option<TtsrRule> {
    guard.buffer.push_str(delta);
    for rule in rules {
        if guard.injected_rules.contains(&rule.name) {
            continue;
        }
        if guard.buffer.contains(&rule.literal_pattern) {
            guard.injected_rules.insert(rule.name.clone());
            return Some(rule.clone());
        }
    }
    None
}

/// Hoàn tác phẫu thuật TTSR (`discard` rollback): xóa CHỈ lượt Assistant vi phạm,
/// các `ToolResult` mồ côi thuộc về nó, và lượt `aborted_empty` nối đuôi, đồng thời
/// bảo toàn nguyên vẹn mọi lượt `User` đang chờ trong hàng đợi và chèn nhắc nhở `TtsrInjection`.
pub fn ttsr_discard_rollback(
    transcript: &[TtsrTranscriptMsg],
    interrupted_idx: usize,
    injection: TtsrTranscriptMsg,
) -> Vec<TtsrTranscriptMsg> {
    let mut dropped_calls = BTreeSet::new();
    if let Some(TtsrTranscriptMsg::Assistant { tool_call_ids, .. }) =
        transcript.get(interrupted_idx)
    {
        for id in tool_call_ids {
            dropped_calls.insert(id.clone());
        }
    }
    let mut out = Vec::with_capacity(transcript.len() + 1);
    for (idx, msg) in transcript.iter().enumerate() {
        if idx == interrupted_idx {
            continue;
        }
        match msg {
            TtsrTranscriptMsg::ToolResult { call_id, .. } if dropped_calls.contains(call_id) => {
                continue;
            }
            TtsrTranscriptMsg::Assistant {
                text,
                tool_call_ids,
                aborted_empty,
                ..
            } if idx > interrupted_idx
                && *aborted_empty
                && text.trim().is_empty()
                && tool_call_ids.is_empty() =>
            {
                continue;
            }
            _ => out.push(msg.clone()),
        }
    }
    out.push(injection);
    out
}

/// Lớp phủ Copy-on-Write (CoW) cô lập thay đổi của từng worker trên nền `base` chỉ đọc.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceOverlay {
    base: BTreeMap<String, String>,
    upper: BTreeMap<String, Option<String>>,
}

impl WorkspaceOverlay {
    /// Tạo lớp phủ CoW mới từ bản đồ `base` bất biến.
    pub fn new(base: BTreeMap<String, String>) -> Self {
        Self {
            base,
            upper: BTreeMap::new(),
        }
    }

    /// Đọc tệp theo thứ tự `upper -> base`.
    pub fn read(&self, path: &str) -> Option<&str> {
        match self.upper.get(path) {
            Some(Some(v)) => Some(v.as_str()),
            Some(None) => None,
            None => self.base.get(path).map(String::as_str),
        }
    }

    /// Ghi hoặc tạo mới tệp vào lớp `upper` mà không chạm tới `base`.
    pub fn write(&mut self, path: impl Into<String>, content: impl Into<String>) {
        self.upper.insert(path.into(), Some(content.into()));
    }

    /// Đánh dấu xóa tệp bằng tombstone `None` tại `upper`.
    pub fn delete(&mut self, path: impl Into<String>) {
        self.upper.insert(path.into(), None);
    }

    /// Truy cập ảnh chụp `base` bất biến.
    pub fn base(&self) -> &BTreeMap<String, String> {
        &self.base
    }

    /// Xuất delta của worker để trộn 3 chiều.
    pub fn into_delta(self, worker_id: impl Into<String>) -> WorkerDelta {
        WorkerDelta {
            worker_id: worker_id.into(),
            upper: self.upper,
        }
    }
}

/// Delta thay đổi phát sinh từ một worker song song.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkerDelta {
    pub worker_id: String,
    pub upper: BTreeMap<String, Option<String>>,
}

/// Xung đột phát hiện khi trộn nhiều lớp phủ CoW.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeConflict {
    pub path: String,
    pub base: String,
    pub ours: String,
    pub theirs: String,
}

/// Kết quả trộn 3 chiều tất định từ các `WorkerDelta`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverlayMergeOutcome {
    pub merged: BTreeMap<String, String>,
    pub conflicts: Vec<MergeConflict>,
    pub clean: bool,
}

fn line_hunks(base: &str, modified: &str) -> Vec<(usize, usize, Vec<String>)> {
    let b: Vec<&str> = base.lines().collect();
    let m: Vec<&str> = modified.lines().collect();
    let mut prefix = 0usize;
    while prefix < b.len() && prefix < m.len() && b[prefix] == m[prefix] {
        prefix += 1;
    }
    let mut suffix = 0usize;
    while suffix + prefix < b.len()
        && suffix + prefix < m.len()
        && b[b.len() - 1 - suffix] == m[m.len() - 1 - suffix]
    {
        suffix += 1;
    }
    if prefix + suffix == b.len() && prefix + suffix == m.len() {
        return Vec::new();
    }
    let end_b = b.len() - suffix;
    let end_m = m.len() - suffix;
    vec![(
        prefix,
        end_b,
        m[prefix..end_m].iter().map(|s| (*s).to_string()).collect(),
    )]
}

/// Trộn 3 chiều các delta từ nhiều worker song song: giao hoán trên tệp rời nhau,
/// tự gộp các dòng không chồng lấn, và báo `MergeConflict` khi đụng cùng vùng dòng.
pub fn merge_workspace_overlays(
    base: &BTreeMap<String, String>,
    deltas: &[WorkerDelta],
) -> OverlayMergeOutcome {
    let mut sorted: Vec<&WorkerDelta> = deltas.iter().collect();
    sorted.sort_by(|a, b| a.worker_id.cmp(&b.worker_id));
    let mut per_path: BTreeMap<String, Vec<&Option<String>>> = BTreeMap::new();
    for d in sorted {
        for (p, v) in &d.upper {
            per_path.entry(p.clone()).or_default().push(v);
        }
    }

    let mut merged = base.clone();
    let mut conflicts = Vec::new();
    for (path, changes) in per_path {
        if changes.len() == 1 || changes.iter().all(|c| *c == changes[0]) {
            match changes[0] {
                Some(txt) => {
                    merged.insert(path, txt.clone());
                }
                None => {
                    merged.remove(&path);
                }
            }
            continue;
        }
        let base_txt = base.get(&path).map(String::as_str).unwrap_or("");
        let has_delete = changes.iter().any(|c| c.is_none());
        if has_delete || changes.len() > 2 {
            conflicts.push(MergeConflict {
                path,
                base: base_txt.to_string(),
                ours: changes[0]
                    .clone()
                    .unwrap_or_else(|| "<deleted>".to_string()),
                theirs: changes[1]
                    .clone()
                    .unwrap_or_else(|| "<deleted>".to_string()),
            });
            continue;
        }
        let ours = changes[0].as_deref().unwrap_or("");
        let theirs = changes[1].as_deref().unwrap_or("");
        let mut hunks = line_hunks(base_txt, ours);
        hunks.extend(line_hunks(base_txt, theirs));
        hunks.sort_by_key(|h| (h.0, h.1));
        let has_overlap = hunks.windows(2).any(|w| {
            let (s0, e0, _) = &w[0];
            let (s1, _, _) = &w[1];
            if s0 == e0 { s0 == s1 } else { s1 < e0 }
        });
        if has_overlap {
            conflicts.push(MergeConflict {
                path,
                base: base_txt.to_string(),
                ours: ours.to_string(),
                theirs: theirs.to_string(),
            });
            continue;
        }
        let mut lines: Vec<String> = base_txt.lines().map(str::to_string).collect();
        for (s, e, rep) in hunks.into_iter().rev() {
            lines.splice(s..e, rep);
        }
        let mut out = lines.join("\n");
        if base_txt.ends_with('\n') && !out.is_empty() {
            out.push('\n');
        }
        merged.insert(path, out);
    }
    let clean = conflicts.is_empty();
    OverlayMergeOutcome {
        merged,
        conflicts,
        clean,
    }
}

// ============================================================================
// 5. OPENSEO (CH118): ZERO-DOM AUDIT MONOID, SITEGRAPH & GEO NULLABLESUM GATE
// ============================================================================

/// Mức độ nghiêm trọng của phát hiện kiểm toán SEO.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum IssueSeverity {
    Critical,
    Warning,
    Info,
}

/// Phân loại lỗi kiểm toán SEO kỹ thuật.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditIssueType {
    MissingTitle,
    MissingMetaDescription,
    MissingH1,
    ThinContent,
    MissingCanonical,
    BrokenInternalLink,
    RedirectChain,
    RedirectLoop,
    OrphanPage,
    DuplicateTitle,
    TooManyAccents,
}

impl AuditIssueType {
    /// Trả về cặp `(IssueSeverity, điểm phạt)` cố định cho mỗi loại lỗi.
    pub const fn severity_and_penalty(self) -> (IssueSeverity, u32) {
        match self {
            Self::MissingTitle | Self::BrokenInternalLink | Self::RedirectLoop => {
                (IssueSeverity::Critical, 20)
            }
            Self::MissingMetaDescription
            | Self::MissingH1
            | Self::RedirectChain
            | Self::DuplicateTitle
            | Self::TooManyAccents => (IssueSeverity::Warning, 10),
            Self::ThinContent | Self::MissingCanonical | Self::OrphanPage => {
                (IssueSeverity::Info, 5)
            }
        }
    }
}

/// Một phát hiện SEO đã chuẩn hóa khóa khử trùng lặp.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct AuditFinding {
    pub severity: IssueSeverity,
    pub issue_type: AuditIssueType,
    pub page_url: String,
    pub dedupe_key: String,
    pub message: String,
}

impl AuditFinding {
    /// Tạo phát hiện SEO gắn mức độ nghiêm trọng tự động theo loại lỗi.
    pub fn new(
        issue_type: AuditIssueType,
        page_url: impl Into<String>,
        dedupe_key: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        let (severity, _) = issue_type.severity_and_penalty();
        Self {
            severity,
            issue_type,
            page_url: page_url.into(),
            dedupe_key: dedupe_key.into(),
            message: message.into(),
        }
    }
}

/// Báo cáo kiểm toán SEO tạo thành **Vị nhóm giao hoán lũy đẳng** trên `BTreeSet<AuditFinding>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditReport {
    findings: BTreeSet<AuditFinding>,
    critical: usize,
    warning: usize,
    info: usize,
    penalty: u32,
}

impl AuditReport {
    /// Xây dựng báo cáo từ một chuỗi phát hiện (tự khử trùng lặp và đồng bộ bộ đếm).
    pub fn from_findings(iter: impl IntoIterator<Item = AuditFinding>) -> Self {
        let findings: BTreeSet<AuditFinding> = iter.into_iter().collect();
        let mut critical = 0usize;
        let mut warning = 0usize;
        let mut info = 0usize;
        let mut penalty = 0u32;
        for f in &findings {
            let (sev, pen) = f.issue_type.severity_and_penalty();
            match sev {
                IssueSeverity::Critical => critical += 1,
                IssueSeverity::Warning => warning += 1,
                IssueSeverity::Info => info += 1,
            }
            penalty = penalty.saturating_add(pen);
        }
        Self {
            findings,
            critical,
            warning,
            info,
            penalty,
        }
    }

    /// Tập phát hiện duy nhất đã sắp thứ tự tất định.
    pub fn findings(&self) -> &BTreeSet<AuditFinding> {
        &self.findings
    }

    /// Số phát hiện nghiêm trọng (`Critical`).
    pub const fn critical_count(&self) -> usize {
        self.critical
    }

    /// Số phát hiện cảnh báo (`Warning`).
    pub const fn warning_count(&self) -> usize {
        self.warning
    }

    /// Số phát hiện thông tin (`Info`).
    pub const fn info_count(&self) -> usize {
        self.info
    }

    /// Điểm sức khỏe SEO `0..=100`.
    pub const fn health_score(&self) -> u8 {
        let clamped = if self.penalty > 100 {
            100
        } else {
            self.penalty
        };
        100u8 - clamped as u8
    }
}

impl Monoid for AuditReport {
    fn empty() -> Self {
        Self::from_findings(std::iter::empty())
    }

    fn combine(&self, other: &Self) -> Self {
        Self::from_findings(self.findings.union(&other.findings).cloned())
    }
}

/// Dữ liệu trích xuất một lượt không DOM từ một trang HTML.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamingPageFacts {
    pub url: String,
    pub title: String,
    pub meta_description: String,
    pub h1_count: usize,
    pub word_count: usize,
    pub canonical_url: Option<String>,
    pub internal_links: BTreeSet<String>,
    pub is_indexable: bool,
    pub status_code: u16,
    pub redirect_target: Option<String>,
    pub waf_blocked: bool,
    pub accent_var_count: usize,
}

fn attr_value(tag_inner: &str, attr: &str) -> Option<String> {
    let lower = tag_inner.to_ascii_lowercase();
    let needle = format!("{attr}=");
    let mut search_from = 0usize;
    let pos = loop {
        let rel = lower[search_from..].find(&needle)?;
        let abs = search_from + rel;
        let boundary_ok = abs == 0 || lower.as_bytes()[abs - 1].is_ascii_whitespace();
        if boundary_ok {
            break abs;
        }
        search_from = abs + needle.len();
    };
    let after = &tag_inner[pos + needle.len()..];
    let q = after.as_bytes().first().copied()?;
    if q == b'"' || q == b'\'' {
        let rest = &after[1..];
        let end = rest.find(q as char)?;
        Some(rest[..end].to_string())
    } else {
        None
    }
}

fn origin_of(url: &str) -> &str {
    if let Some(scheme_end) = url.find("://") {
        let after = &url[scheme_end + 3..];
        let host_len = after.find('/').unwrap_or(after.len());
        &url[..scheme_end + 3 + host_len]
    } else {
        ""
    }
}

fn resolve_internal_href(base_url: &str, href: &str) -> Option<String> {
    if href.starts_with('/') {
        Some(format!("{}{href}", origin_of(base_url)))
    } else if origin_of(href) == origin_of(base_url) && !origin_of(base_url).is_empty() {
        Some(href.to_string())
    } else {
        None
    }
}

/// Bộ tách HTML 0-DOM một lượt (`O(1)` bộ đếm độ sâu): bỏ `<svg><title>`, `<noscript>`, `<script>`, `<style>`.
pub fn stream_analyze_html(url: &str, html: &str) -> StreamingPageFacts {
    let mut facts = StreamingPageFacts {
        url: url.to_string(),
        title: String::new(),
        meta_description: String::new(),
        h1_count: 0,
        word_count: 0,
        canonical_url: None,
        internal_links: BTreeSet::new(),
        is_indexable: true,
        status_code: 200,
        redirect_target: None,
        waf_blocked: false,
        accent_var_count: html.matches("var(--accent)").count(),
    };
    let mut suppress_depth = 0usize;
    let mut in_title = false;
    let mut in_body = false;
    let mut title_buf = String::new();
    let mut body_text = String::new();

    let mut pos = 0usize;
    while pos < html.len() {
        if let Some(lt) = html[pos..].find('<') {
            let text_chunk = &html[pos..pos + lt];
            if suppress_depth == 0 {
                if in_title {
                    title_buf.push_str(text_chunk);
                } else if in_body {
                    body_text.push_str(text_chunk);
                    body_text.push(' ');
                }
            }
            let tag_start = pos + lt;
            let Some(gt_rel) = html[tag_start..].find('>') else {
                break;
            };
            let raw_tag = &html[tag_start + 1..tag_start + gt_rel];
            let trimmed = raw_tag.trim();
            let lower = trimmed.to_ascii_lowercase();
            let is_close = lower.starts_with('/');
            let tag_name = lower
                .trim_start_matches('/')
                .split(|c: char| c.is_whitespace() || c == '/')
                .next()
                .unwrap_or("");
            match tag_name {
                "svg" | "noscript" | "script" | "style" => {
                    if is_close {
                        suppress_depth = suppress_depth.saturating_sub(1);
                    } else if !lower.ends_with('/') {
                        suppress_depth += 1;
                    }
                }
                "title" if suppress_depth == 0 => {
                    if is_close {
                        in_title = false;
                        if facts.title.is_empty() {
                            facts.title = title_buf.trim().to_string();
                        }
                    } else {
                        in_title = true;
                        title_buf.clear();
                    }
                }
                "body" => in_body = !is_close,
                "h1" if !is_close && suppress_depth == 0 => facts.h1_count += 1,
                "meta" if !is_close && suppress_depth == 0 => {
                    if let Some(name) = attr_value(trimmed, "name") {
                        let content = attr_value(trimmed, "content").unwrap_or_default();
                        if name.eq_ignore_ascii_case("description") {
                            facts.meta_description = content;
                        } else if name.eq_ignore_ascii_case("robots")
                            && content.to_ascii_lowercase().contains("noindex")
                        {
                            facts.is_indexable = false;
                        }
                    }
                }
                "link" if !is_close && suppress_depth == 0 => {
                    if let Some(rel) = attr_value(trimmed, "rel")
                        && rel.eq_ignore_ascii_case("canonical")
                    {
                        facts.canonical_url = attr_value(trimmed, "href");
                    }
                }
                "a" if !is_close && suppress_depth == 0 => {
                    if let Some(href) = attr_value(trimmed, "href")
                        && let Some(resolved) = resolve_internal_href(url, &href)
                    {
                        facts.internal_links.insert(resolved);
                    }
                }
                _ => {}
            }
            pos = tag_start + gt_rel + 1;
        } else {
            if suppress_depth == 0 && in_body {
                body_text.push_str(&html[pos..]);
            }
            break;
        }
    }
    facts.word_count = body_text.split_whitespace().count();
    facts
}

/// Kiểm toán một trang dựa trên `StreamingPageFacts`.
pub fn audit_page_facts(facts: &StreamingPageFacts) -> AuditReport {
    if facts.status_code != 200 || facts.waf_blocked {
        return AuditReport::empty();
    }
    let mut out = Vec::new();
    if facts.title.trim().is_empty() {
        out.push(AuditFinding::new(
            AuditIssueType::MissingTitle,
            &facts.url,
            "title",
            "Trang thiếu thẻ <title>",
        ));
    }
    if facts.meta_description.trim().is_empty() {
        out.push(AuditFinding::new(
            AuditIssueType::MissingMetaDescription,
            &facts.url,
            "meta-desc",
            "Trang thiếu thẻ meta description",
        ));
    }
    if facts.h1_count == 0 {
        out.push(AuditFinding::new(
            AuditIssueType::MissingH1,
            &facts.url,
            "h1",
            "Trang thiếu tiêu đề <h1>",
        ));
    }
    if facts.canonical_url.is_none() {
        out.push(AuditFinding::new(
            AuditIssueType::MissingCanonical,
            &facts.url,
            "canonical",
            "Trang thiếu link rel=canonical",
        ));
    }
    if facts.word_count < 12 {
        out.push(AuditFinding::new(
            AuditIssueType::ThinContent,
            &facts.url,
            "thin",
            format!("Nội dung quá mỏng ({} từ)", facts.word_count),
        ));
    }
    if facts.accent_var_count > 2 {
        out.push(AuditFinding::new(
            AuditIssueType::TooManyAccents,
            &facts.url,
            "accent",
            format!("Dùng var(--accent) {} lần (>2)", facts.accent_var_count),
        ));
    }
    AuditReport::from_findings(out)
}

/// Đồ thị liên kết toàn trang web dùng cho OpenSEO (`SiteGraph`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SiteGraph {
    pub pages: BTreeMap<String, StreamingPageFacts>,
    pub crawl_complete: bool,
    pub link_graph_complete: bool,
}

impl SiteGraph {
    /// Phát hiện chuỗi redirect (lượt 1 từ bậc vào 0) và chu trình không đầu `a <-> b` (lượt 2).
    pub fn find_redirect_chains_and_loops(&self) -> AuditReport {
        let mut redirects: BTreeMap<&str, &str> = BTreeMap::new();
        for (url, page) in &self.pages {
            if (300..400).contains(&page.status_code)
                && let Some(target) = &page.redirect_target
            {
                redirects.insert(url.as_str(), target.as_str());
            }
        }
        let targets: BTreeSet<&str> = redirects.values().copied().collect();
        let mut walked: BTreeSet<&str> = BTreeSet::new();
        let mut findings = Vec::new();

        for (&head, &first) in &redirects {
            if targets.contains(head) {
                continue;
            }
            walked.insert(head);
            let mut seen = BTreeSet::from([head]);
            let mut hops = vec![head];
            let mut cur = Some(first);
            let mut is_loop = false;
            while let Some(c) = cur {
                if seen.contains(c) {
                    hops.push(c);
                    is_loop = true;
                    break;
                }
                hops.push(c);
                seen.insert(c);
                if redirects.contains_key(c) {
                    walked.insert(c);
                }
                cur = redirects.get(c).copied();
            }
            if is_loop {
                findings.push(AuditFinding::new(
                    AuditIssueType::RedirectLoop,
                    head,
                    head,
                    format!("Vòng lặp chuyển hướng: {}", hops.join(" -> ")),
                ));
            } else if hops.len() > 2 {
                findings.push(AuditFinding::new(
                    AuditIssueType::RedirectChain,
                    head,
                    head,
                    format!("Chuỗi chuyển hướng: {}", hops.join(" -> ")),
                ));
            }
        }

        for &url in redirects.keys() {
            if walked.contains(url) {
                continue;
            }
            let mut cycle = Vec::new();
            let mut cur = Some(url);
            while let Some(node) = cur
                && !walked.contains(node)
            {
                walked.insert(node);
                cycle.push(node);
                cur = redirects.get(node).copied();
            }
            cycle.push(url);
            findings.push(AuditFinding::new(
                AuditIssueType::RedirectLoop,
                url,
                url,
                format!("Chu trình chuyển hướng không đầu: {}", cycle.join(" -> ")),
            ));
        }
        AuditReport::from_findings(findings)
    }

    /// Phát hiện liên kết nội bộ trỏ tới trang `4xx`/`5xx`, bỏ qua trang `waf_blocked` (`403`).
    pub fn find_broken_internal_links(&self) -> AuditReport {
        let mut findings = Vec::new();
        for (src, page) in &self.pages {
            for target in &page.internal_links {
                if let Some(dest) = self.pages.get(target)
                    && dest.status_code >= 400
                    && !dest.waf_blocked
                {
                    findings.push(AuditFinding::new(
                        AuditIssueType::BrokenInternalLink,
                        src,
                        target,
                        format!("Liên kết nội bộ gãy ({}): {target}", dest.status_code),
                    ));
                }
            }
        }
        AuditReport::from_findings(findings)
    }

    /// Phát hiện trang mồ côi không có liên kết trỏ tới, chỉ chạy khi crawl & link graph hoàn tất.
    pub fn find_orphan_pages(&self, root_url: &str) -> AuditReport {
        if !(self.crawl_complete && self.link_graph_complete) {
            return AuditReport::empty();
        }
        let mut in_linked: BTreeSet<&str> = BTreeSet::new();
        for page in self.pages.values() {
            for target in &page.internal_links {
                in_linked.insert(target.as_str());
            }
        }
        let mut findings = Vec::new();
        for (url, page) in &self.pages {
            if url != root_url
                && page.status_code == 200
                && page.is_indexable
                && !in_linked.contains(url.as_str())
            {
                findings.push(AuditFinding::new(
                    AuditIssueType::OrphanPage,
                    url,
                    url,
                    "Trang mồ côi không có liên kết nội bộ trỏ tới",
                ));
            }
        }
        AuditReport::from_findings(findings)
    }

    /// Phát hiện tiêu đề trùng lặp giữa các trang indexable.
    pub fn find_duplicate_titles(&self) -> AuditReport {
        let mut by_title: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for (url, page) in &self.pages {
            if page.status_code == 200 && page.is_indexable && !page.title.is_empty() {
                by_title
                    .entry(page.title.as_str())
                    .or_default()
                    .push(url.as_str());
            }
        }
        let mut findings = Vec::new();
        for (title, urls) in by_title {
            if urls.len() >= 2 {
                for u in urls {
                    findings.push(AuditFinding::new(
                        AuditIssueType::DuplicateTitle,
                        u,
                        title,
                        format!("Tiêu đề trùng lặp: {title}"),
                    ));
                }
            }
        }
        AuditReport::from_findings(findings)
    }

    /// Chạy toàn bộ kiểm toán từng trang và kiểm toán đồ thị bằng phép gấp `AuditReport` Monoid.
    pub fn analyze_all(&self, root_url: &str) -> AuditReport {
        let page_reports = fold_monoid(self.pages.values().map(audit_page_facts));
        fold_monoid([
            page_reports,
            self.find_redirect_chains_and_loops(),
            self.find_broken_internal_links(),
            self.find_orphan_pages(root_url),
            self.find_duplicate_titles(),
        ])
    }
}

/// Vị nhóm `NullableSum` phân biệt `None` (không đo được) với `Some(0)` (đo được bằng 0).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NullableSum(pub Option<u64>);

impl Monoid for NullableSum {
    fn empty() -> Self {
        Self(None)
    }

    fn combine(&self, other: &Self) -> Self {
        match (self.0, other.0) {
            (None, r) => Self(r),
            (l, None) => Self(l),
            (Some(a), Some(b)) => Self(Some(a.saturating_add(b))),
        }
    }
}

/// Dữ liệu lượt nhắc thương hiệu thu thập từ một nền tảng AI (GEO).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GeoBrandOutcome {
    pub platform: String,
    pub brand_mentions: BTreeMap<String, Option<u64>>,
}

/// Báo cáo Thị phần Tiếng nói (Share of Voice) hợp nhất theo `NullableSum`.
#[derive(Debug, Clone, PartialEq)]
pub struct GeoShareReport {
    pub denominator: u64,
    pub target_mentions: Option<u64>,
    pub target_sov_pct: Option<f64>,
    pub per_brand: BTreeMap<String, (Option<u64>, Option<f64>)>,
}

/// Tính GEO Share of Voice giữ rạch ròi `None` (loại khỏi mẫu số) và `Some(0)` (`0.0%`).
pub fn compute_geo_share_of_voice(
    outcomes: &[GeoBrandOutcome],
    target_brand: &str,
    competitors: &[&str],
) -> GeoShareReport {
    let mut sums: BTreeMap<String, NullableSum> = BTreeMap::new();
    sums.insert(target_brand.to_string(), NullableSum::empty());
    for &c in competitors {
        sums.insert(c.to_string(), NullableSum::empty());
    }
    for outcome in outcomes {
        for (brand, mentions) in &outcome.brand_mentions {
            if let Some(cur) = sums.get_mut(brand) {
                *cur = cur.combine(&NullableSum(*mentions));
            }
        }
    }
    let denominator = fold_monoid(sums.values().copied()).0.unwrap_or(0);
    let mut per_brand = BTreeMap::new();
    for (brand, sum) in &sums {
        let pct = match sum.0 {
            Some(m) if denominator > 0 => Some((m as f64 / denominator as f64) * 100.0),
            Some(_) => Some(0.0),
            None => None,
        };
        per_brand.insert(brand.clone(), (sum.0, pct));
    }
    let (target_mentions, target_sov_pct) =
        per_brand.get(target_brand).copied().unwrap_or((None, None));
    GeoShareReport {
        denominator,
        target_mentions,
        target_sov_pct,
        per_brand,
    }
}

/// Ngưỡng cổng kiểm soát SEO + GEO trước khi cho phép phát hành sản phẩm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PreShipSeoGeoGate {
    pub min_health_score: u8,
    pub max_critical: usize,
    pub min_sov_pct: f64,
}

/// Phán quyết cổng tiền phát hành SEO/GEO.
#[derive(Debug, Clone, PartialEq)]
pub enum SeoGeoVerdict {
    Passed {
        health_score: u8,
        sov_pct: f64,
    },
    Blocked {
        reasons: Vec<String>,
        report: AuditReport,
        sov: GeoShareReport,
    },
}

/// Đánh giá toàn diện cổng SEO + GEO trước khi phát hành.
pub fn evaluate_seo_geo_gate(
    graph: &SiteGraph,
    root_url: &str,
    geo: &GeoShareReport,
    gate: &PreShipSeoGeoGate,
) -> SeoGeoVerdict {
    let report = graph.analyze_all(root_url);
    let mut reasons = Vec::new();
    if report.health_score() < gate.min_health_score {
        reasons.push(format!(
            "điểm SEO {} < ngưỡng {}",
            report.health_score(),
            gate.min_health_score
        ));
    }
    if report.critical_count() > gate.max_critical {
        reasons.push(format!(
            "còn {} lỗi nghiêm trọng (> {})",
            report.critical_count(),
            gate.max_critical
        ));
    }
    let sov_pct = geo.target_sov_pct.unwrap_or(0.0);
    if geo.target_sov_pct.is_none() || sov_pct + 1e-9 < gate.min_sov_pct {
        reasons.push(format!(
            "GEO Share-of-Voice {:.1}% < ngưỡng {:.1}%",
            sov_pct, gate.min_sov_pct
        ));
    }
    if reasons.is_empty() {
        SeoGeoVerdict::Passed {
            health_score: report.health_score(),
            sov_pct,
        }
    } else {
        SeoGeoVerdict::Blocked {
            reasons,
            report,
            sov: geo.clone(),
        }
    }
}

// ============================================================================
// 6. PI (CH116): SESSIONTREE JSONL V3, DUAL-QUEUE STEERING/FOLLOWUP & DIFF TUI
// ============================================================================

/// Định danh duy nhất của một nút trong cây phiên JSONL v3.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EntryId(pub String);

/// Nội dung một bản ghi trong cây phiên chỉ-thêm JSONL v3.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionPayload {
    UserPrompt(String),
    AssistantNote(String),
    ToolSummary { tool: String, detail: String },
    BranchSummary { from_id: EntryId, summary: String },
}

/// Một bản ghi đơn lẻ trong `SessionTree` kèm liên kết cha `parent_id`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionEntry {
    pub id: EntryId,
    pub parent_id: Option<EntryId>,
    pub timestamp_ms: u64,
    pub payload: SessionPayload,
}

/// Cây phiên bất biến chỉ-thêm JSONL v3 với con trỏ lá `leaf` và phân giải LCA.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionTree {
    pub session_id: String,
    entries: Vec<SessionEntry>,
    by_id: BTreeMap<EntryId, usize>,
    leaf: Option<EntryId>,
}

impl SessionTree {
    /// Tạo cây phiên trống gắn định danh `session_id`.
    pub fn new(session_id: impl Into<String>) -> Self {
        Self {
            session_id: session_id.into(),
            entries: Vec::new(),
            by_id: BTreeMap::new(),
            leaf: None,
        }
    }

    /// Con trỏ lá hiện hành (`leaf`).
    pub fn leaf(&self) -> Option<&EntryId> {
        self.leaf.as_ref()
    }

    /// Toàn bộ bản ghi theo thứ tự ghi vào nhật ký.
    pub fn entries(&self) -> &[SessionEntry] {
        &self.entries
    }

    /// Thêm bản ghi mới gắn với `parent_id = self.leaf` và dịch chuyển `leaf` (thuần hàm).
    pub fn append(
        &self,
        id: EntryId,
        timestamp_ms: u64,
        payload: SessionPayload,
    ) -> Result<Self, StudioError> {
        if self.by_id.contains_key(&id) {
            return Err(StudioError::SessionTreeInvalid(format!(
                "trùng EntryId '{}'",
                id.0
            )));
        }
        let mut next = self.clone();
        let entry = SessionEntry {
            id: id.clone(),
            parent_id: next.leaf.clone(),
            timestamp_ms,
            payload,
        };
        let idx = next.entries.len();
        next.by_id.insert(id.clone(), idx);
        next.entries.push(entry);
        next.leaf = Some(id);
        Ok(next)
    }

    /// Di chuyển con trỏ `leaf` tới một nút sẵn có để rẽ nhánh mà không sửa quá khứ.
    pub fn branch(&self, target_id: &EntryId) -> Result<Self, StudioError> {
        if !self.by_id.contains_key(target_id) {
            return Err(StudioError::SessionTreeInvalid(format!(
                "không thấy EntryId '{}'",
                target_id.0
            )));
        }
        let mut next = self.clone();
        next.leaf = Some(target_id.clone());
        Ok(next)
    }

    /// Rẽ nhánh tới `target_id` và gắn kèm nút `BranchSummary` của nhánh vừa rời bỏ.
    pub fn branch_with_summary(
        &self,
        target_id: Option<&EntryId>,
        new_id: EntryId,
        timestamp_ms: u64,
        summary: String,
    ) -> Result<Self, StudioError> {
        let from_id = self
            .leaf
            .clone()
            .unwrap_or_else(|| EntryId("root".to_string()));
        let mut moved = match target_id {
            Some(tid) => self.branch(tid)?,
            None => {
                let mut cloned = self.clone();
                cloned.leaf = None;
                cloned
            }
        };
        moved = moved.append(
            new_id,
            timestamp_ms,
            SessionPayload::BranchSummary { from_id, summary },
        )?;
        Ok(moved)
    }

    /// Đường đi từ gốc tới `target`.
    pub fn path_to(&self, target: &EntryId) -> Vec<&SessionEntry> {
        let mut path = Vec::new();
        let mut cur = self.by_id.get(target).and_then(|&i| self.entries.get(i));
        while let Some(e) = cur {
            path.push(e);
            cur = e
                .parent_id
                .as_ref()
                .and_then(|pid| self.by_id.get(pid))
                .and_then(|&i| self.entries.get(i));
        }
        path.reverse();
        path
    }

    /// Đường đi hiện hành từ gốc tới `self.leaf`.
    pub fn active_path(&self) -> Vec<&SessionEntry> {
        match &self.leaf {
            Some(id) => self.path_to(id),
            None => Vec::new(),
        }
    }

    /// Tìm tổ tiên chung gần nhất (Lowest Common Ancestor — LCA) của hai nút `a` và `b`.
    pub fn common_ancestor(&self, a: &EntryId, b: &EntryId) -> Option<EntryId> {
        let pa = self.path_to(a);
        let pb = self.path_to(b);
        let mut lca = None;
        for (ea, eb) in pa.iter().zip(pb.iter()) {
            if ea.id == eb.id {
                lca = Some(ea.id.clone());
            } else {
                break;
            }
        }
        lca
    }

    /// Chuỗi hóa cây phiên thành định dạng JSONL v3 (`"version":3`) tất định.
    pub fn to_jsonl(&self) -> String {
        let mut out = format!(
            "{{\"type\":\"header\",\"version\":3,\"session_id\":\"{}\"}}\n",
            escape_json(&self.session_id)
        );
        for e in &self.entries {
            let parent = match &e.parent_id {
                Some(p) => format!("\"{}\"", escape_json(&p.0)),
                None => "null".to_string(),
            };
            let (kind, a, b) = match &e.payload {
                SessionPayload::UserPrompt(t) => ("user", t.as_str(), ""),
                SessionPayload::AssistantNote(t) => ("assistant", t.as_str(), ""),
                SessionPayload::ToolSummary { tool, detail } => {
                    ("tool", tool.as_str(), detail.as_str())
                }
                SessionPayload::BranchSummary { from_id, summary } => {
                    ("branch_summary", from_id.0.as_str(), summary.as_str())
                }
            };
            out.push_str(&format!(
                "{{\"type\":\"entry\",\"id\":\"{}\",\"parent\":{parent},\"ts\":{},\"kind\":\"{kind}\",\"a\":\"{}\",\"b\":\"{}\"}}\n",
                escape_json(&e.id.0),
                e.timestamp_ms,
                escape_json(a),
                escape_json(b)
            ));
        }
        out
    }

    /// Phục hồi `SessionTree` từ chuỗi JSONL v3.
    pub fn from_jsonl(jsonl: &str) -> Result<Self, StudioError> {
        fn extract_str_field(line: &str, key: &str) -> Option<String> {
            let pat = format!("\"{key}\":\"");
            let start = line.find(&pat)? + pat.len();
            let mut out = String::new();
            let mut chars = line[start..].chars();
            while let Some(c) = chars.next() {
                match c {
                    '"' => return Some(out),
                    '\\' => match chars.next()? {
                        '"' => out.push('"'),
                        '\\' => out.push('\\'),
                        'n' => out.push('\n'),
                        'r' => out.push('\r'),
                        't' => out.push('\t'),
                        other => out.push(other),
                    },
                    other => out.push(other),
                }
            }
            None
        }
        fn extract_u64_field(line: &str, key: &str) -> Option<u64> {
            let pat = format!("\"{key}\":");
            let start = line.find(&pat)? + pat.len();
            let digits: String = line[start..]
                .chars()
                .take_while(|c| c.is_ascii_digit())
                .collect();
            digits.parse().ok()
        }

        let mut lines = jsonl.lines().filter(|l| !l.trim().is_empty());
        let header_line = lines.next().ok_or_else(|| {
            StudioError::SessionTreeInvalid("JSONL thiếu dòng header v3".to_string())
        })?;
        let version = extract_u64_field(header_line, "version").unwrap_or(0);
        if version != 3 {
            return Err(StudioError::SessionTreeInvalid(format!(
                "phiên bản JSONL phải là 3, nhận {version}"
            )));
        }
        let session_id = extract_str_field(header_line, "session_id").ok_or_else(|| {
            StudioError::SessionTreeInvalid("header thiếu session_id".to_string())
        })?;
        let mut tree = Self::new(session_id);
        for line in lines {
            let id =
                EntryId(extract_str_field(line, "id").ok_or_else(|| {
                    StudioError::SessionTreeInvalid("entry thiếu id".to_string())
                })?);
            let parent_id = if line.contains("\"parent\":null") {
                None
            } else {
                extract_str_field(line, "parent").map(EntryId)
            };
            let ts = extract_u64_field(line, "ts").unwrap_or(0);
            let kind = extract_str_field(line, "kind").unwrap_or_default();
            let a = extract_str_field(line, "a").unwrap_or_default();
            let b = extract_str_field(line, "b").unwrap_or_default();
            let payload = match kind.as_str() {
                "user" => SessionPayload::UserPrompt(a),
                "assistant" => SessionPayload::AssistantNote(a),
                "tool" => SessionPayload::ToolSummary { tool: a, detail: b },
                "branch_summary" => SessionPayload::BranchSummary {
                    from_id: EntryId(a),
                    summary: b,
                },
                other => {
                    return Err(StudioError::SessionTreeInvalid(format!(
                        "loại entry không hợp lệ: {other}"
                    )));
                }
            };
            let idx = tree.entries.len();
            tree.by_id.insert(id.clone(), idx);
            tree.leaf = Some(id.clone());
            tree.entries.push(SessionEntry {
                id,
                parent_id,
                timestamp_ms: ts,
                payload,
            });
        }
        Ok(tree)
    }
}

/// Hàng đợi FIFO thuần hàm dùng cho `Steering` và `FollowUp`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FifoQueue<T>(VecDeque<T>);

impl<T> Default for FifoQueue<T> {
    fn default() -> Self {
        Self(VecDeque::new())
    }
}

impl<T: Clone> FifoQueue<T> {
    /// Tạo hàng đợi rỗng.
    pub fn new() -> Self {
        Self(VecDeque::new())
    }

    /// Đẩy phần tử vào cuối hàng đợi, trả về hàng đợi mới.
    pub fn enqueue(&self, item: T) -> Self {
        let mut next = self.0.clone();
        next.push_back(item);
        Self(next)
    }

    /// Rút toàn bộ phần tử theo thứ tự FIFO.
    pub fn drain(&self) -> (Vec<T>, Self) {
        (self.0.iter().cloned().collect(), Self(VecDeque::new()))
    }

    /// Kiểm tra hàng đợi rỗng.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Số phần tử đang chờ.
    pub fn len(&self) -> usize {
        self.0.len()
    }
}

/// Pha vòng lặp tác tử của bộ giảm Dual-Queue Pi.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentTurnPhase {
    Idle,
    WaitingModel,
    ExecutingTools,
}

/// Trạng thái hàng đợi kép `Steering`/`FollowUp`: `Steering` luôn ưu tiên trước `FollowUp`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DualQueueState {
    pub phase: AgentTurnPhase,
    pub steering: FifoQueue<String>,
    pub follow_up: FifoQueue<String>,
    pub dispatched_order: Vec<(String, String)>,
}

impl Default for DualQueueState {
    fn default() -> Self {
        Self {
            phase: AgentTurnPhase::Idle,
            steering: FifoQueue::new(),
            follow_up: FifoQueue::new(),
            dispatched_order: Vec::new(),
        }
    }
}

/// Sự kiện điều khiển máy trạng thái Dual-Queue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DualQueueInput {
    Steer(String),
    FollowUp(String),
    StartTurn(String),
    ToolLoopDone,
    ModelDone,
}

/// Hàm chuyển trạng thái thuần cho hàng đợi kép `Steering` (vòng trong) / `FollowUp` (ranh giới `Idle`).
pub fn step_dual_queue(mut state: DualQueueState, input: DualQueueInput) -> DualQueueState {
    match input {
        DualQueueInput::Steer(msg) => {
            state.steering = state.steering.enqueue(msg);
        }
        DualQueueInput::FollowUp(msg) => {
            state.follow_up = state.follow_up.enqueue(msg);
        }
        DualQueueInput::StartTurn(prompt) => {
            let (steered, next_steer) = state.steering.drain();
            state.steering = next_steer;
            state.dispatched_order.push(("prompt".to_string(), prompt));
            for s in steered {
                state.dispatched_order.push(("steer".to_string(), s));
            }
            state.phase = AgentTurnPhase::ExecutingTools;
        }
        DualQueueInput::ToolLoopDone => {
            if !state.steering.is_empty() {
                let (steered, next_steer) = state.steering.drain();
                state.steering = next_steer;
                for s in steered {
                    state.dispatched_order.push(("steer".to_string(), s));
                }
                state.phase = AgentTurnPhase::WaitingModel;
            } else {
                state.phase = AgentTurnPhase::WaitingModel;
            }
        }
        DualQueueInput::ModelDone => {
            if !state.steering.is_empty() {
                let (steered, next_steer) = state.steering.drain();
                state.steering = next_steer;
                for s in steered {
                    state.dispatched_order.push(("steer".to_string(), s));
                }
                state.phase = AgentTurnPhase::WaitingModel;
            } else if !state.follow_up.is_empty() {
                let (next_q, rest) = state.follow_up.drain();
                state.follow_up = rest;
                if let Some((first, tail)) = next_q.split_first() {
                    state
                        .dispatched_order
                        .push(("follow_up".to_string(), first.clone()));
                    for rem in tail {
                        state.follow_up = state.follow_up.enqueue(rem.clone());
                    }
                    state.phase = AgentTurnPhase::WaitingModel;
                }
            } else {
                state.phase = AgentTurnPhase::Idle;
            }
        }
    }
    state
}

/// Toán tử đầu cuối thuần hàm cho trình kết xuất TUI vi sai (`diff_screen`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TermOp {
    BeginSync,
    MoveCursorRow(isize),
    CarriageReturn,
    Newline,
    ClearLine,
    WriteLine(String),
    FullRedraw(Vec<String>),
    EndSync,
}

/// Mã hóa danh sách `TermOp` thành chuỗi ANSI/DEC (`CSI ?2026h`..`CSI ?2026l`).
pub fn encode_term_ops(ops: &[TermOp]) -> String {
    let mut out = String::new();
    for op in ops {
        match op {
            TermOp::BeginSync => out.push_str("\x1b[?2026h"),
            TermOp::MoveCursorRow(d) if *d > 0 => out.push_str(&format!("\x1b[{d}B")),
            TermOp::MoveCursorRow(d) if *d < 0 => out.push_str(&format!("\x1b[{}A", -d)),
            TermOp::MoveCursorRow(_) => {}
            TermOp::CarriageReturn => out.push('\r'),
            TermOp::Newline => out.push_str("\r\n"),
            TermOp::ClearLine => out.push_str("\x1b[2K"),
            TermOp::WriteLine(s) => out.push_str(s),
            TermOp::FullRedraw(lines) => {
                out.push_str("\x1b[2J\x1b[H\x1b[3J");
                for (i, l) in lines.iter().enumerate() {
                    if i > 0 {
                        out.push_str("\r\n");
                    }
                    out.push_str(l);
                }
            }
            TermOp::EndSync => out.push_str("\x1b[?2026l"),
        }
    }
    out
}

/// So sánh hai khung hình dòng `prev` và `next` thành dãy `TermOp` tối thiểu (bảo vệ scrollback).
pub fn diff_screen(
    prev: &[String],
    next: &[String],
    viewport_top: usize,
    width_changed: bool,
) -> Vec<TermOp> {
    if prev == next {
        return Vec::new();
    }
    if width_changed || prev.is_empty() || next.is_empty() {
        return vec![
            TermOp::BeginSync,
            TermOp::FullRedraw(next.to_vec()),
            TermOp::EndSync,
        ];
    }
    let max_len = prev.len().max(next.len());
    let mut first_changed: Option<usize> = None;
    let mut last_changed = 0usize;
    for i in 0..max_len {
        let a = prev.get(i).map(String::as_str).unwrap_or("");
        let b = next.get(i).map(String::as_str).unwrap_or("");
        if a != b {
            if first_changed.is_none() {
                first_changed = Some(i);
            }
            last_changed = i;
        }
    }
    if next.len() > prev.len() {
        first_changed = Some(first_changed.map_or(prev.len(), |f| f.min(prev.len())));
        last_changed = next.len() - 1;
    }
    let Some(first) = first_changed else {
        return Vec::new();
    };
    if first < viewport_top || (first >= next.len() && next.len().saturating_sub(1) < viewport_top)
    {
        return vec![
            TermOp::BeginSync,
            TermOp::FullRedraw(next.to_vec()),
            TermOp::EndSync,
        ];
    }

    let mut ops = vec![TermOp::BeginSync];
    let mut cursor_row = prev.len() - 1;
    if first < next.len() {
        let append_start = next.len() > prev.len() && first == prev.len();
        let target_row = if append_start { first - 1 } else { first };
        let delta = target_row as isize - cursor_row as isize;
        if delta != 0 {
            ops.push(TermOp::MoveCursorRow(delta));
            cursor_row = target_row;
        }
        if append_start {
            ops.push(TermOp::Newline);
            cursor_row += 1;
        } else {
            ops.push(TermOp::CarriageReturn);
        }
        let end = last_changed.min(next.len() - 1);
        for (off, line) in next[first..=end].iter().enumerate() {
            if off > 0 {
                ops.push(TermOp::Newline);
                cursor_row += 1;
            }
            ops.push(TermOp::ClearLine);
            ops.push(TermOp::WriteLine(line.clone()));
        }
    }
    if prev.len() > next.len() {
        let end_row = next.len() - 1;
        let move_end = end_row as isize - cursor_row as isize;
        if move_end != 0 {
            ops.push(TermOp::MoveCursorRow(move_end));
            cursor_row = end_row;
        }
        for _ in 0..(prev.len() - next.len()) {
            ops.push(TermOp::Newline);
            ops.push(TermOp::ClearLine);
            cursor_row += 1;
        }
        let back = end_row as isize - cursor_row as isize;
        if back != 0 {
            ops.push(TermOp::MoveCursorRow(back));
        }
    } else {
        let end_row = next.len() - 1;
        let park = end_row as isize - cursor_row as isize;
        if park != 0 {
            ops.push(TermOp::MoveCursorRow(park));
        }
    }
    ops.push(TermOp::EndSync);
    ops
}

/// Áp dụng chuỗi `TermOp` lên khung hình `prev`, bảo đảm bất biến `apply_term_ops(prev, diff_screen(prev, next, ...)) == next`.
pub fn apply_term_ops(prev: &[String], ops: &[TermOp]) -> Vec<String> {
    let mut lines = prev.to_vec();
    let mut row = lines.len().saturating_sub(1);
    let ensure_row = |ls: &mut Vec<String>, r: usize| {
        while ls.len() <= r {
            ls.push(String::new());
        }
    };
    for op in ops {
        match op {
            TermOp::BeginSync | TermOp::CarriageReturn => {}
            TermOp::EndSync => {
                while lines.len() > row + 1 && lines.last().is_some_and(String::is_empty) {
                    lines.pop();
                }
            }
            TermOp::MoveCursorRow(d) => {
                row = (row as isize + *d).max(0) as usize;
            }
            TermOp::Newline => {
                row += 1;
                ensure_row(&mut lines, row);
            }
            TermOp::ClearLine => {
                ensure_row(&mut lines, row);
                lines[row].clear();
            }
            TermOp::WriteLine(s) => {
                ensure_row(&mut lines, row);
                lines[row] = s.clone();
            }
            TermOp::FullRedraw(new_lines) => {
                lines = new_lines.clone();
                row = lines.len().saturating_sub(1);
            }
        }
    }
    lines
}

// ============================================================================
// 7. OPENCODE RUNE (CH115): KAHN 4-PHASE STUDIOKERNEL, ATTEMPT GUARD & RUNE-PARTS
// ============================================================================

/// Bốn pha cố định của hạt nhân OpenCode Rune: `Ingest -> Derive -> React -> Persist`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KernelPhase {
    Ingest = 0,
    Derive = 1,
    React = 2,
    Persist = 3,
}

impl KernelPhase {
    /// Tất cả 4 pha theo đúng thứ tự thực thi.
    pub const ALL: [Self; 4] = [Self::Ingest, Self::Derive, Self::React, Self::Persist];
}

/// Nút mô tả cho phép sắp xếp tô-pô Kahn tất định (`BTreeSet`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopoNode {
    pub name: &'static str,
    pub after: Vec<&'static str>,
}

/// Thuật toán Kahn tất định dùng `BTreeSet` giải thứ tự phụ thuộc và bắt chu trình.
pub fn kahn_topo_sort(nodes: &[TopoNode]) -> Result<Vec<&'static str>, StudioError> {
    let mut in_deg: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut dependents: BTreeMap<&'static str, Vec<&'static str>> = BTreeMap::new();
    for n in nodes {
        if in_deg.insert(n.name, 0).is_some() {
            return Err(StudioError::KernelTopoCycle(format!(
                "trùng tên hệ thống '{}'",
                n.name
            )));
        }
        dependents.insert(n.name, Vec::new());
    }
    for n in nodes {
        for &dep in &n.after {
            if !in_deg.contains_key(dep) {
                return Err(StudioError::KernelTopoCycle(format!(
                    "hệ thống '{}' phụ thuộc vào nút không tồn tại '{dep}'",
                    n.name
                )));
            }
            *in_deg.get_mut(n.name).expect("key exists") += 1;
            dependents.get_mut(dep).expect("key exists").push(n.name);
        }
    }
    let mut ready: BTreeSet<&'static str> = in_deg
        .iter()
        .filter(|&(_, deg)| *deg == 0)
        .map(|(&name, _)| name)
        .collect();
    let mut order = Vec::with_capacity(nodes.len());
    while let Some(next) = ready.pop_first() {
        order.push(next);
        if let Some(children) = dependents.get(next) {
            for &ch in children {
                let d = in_deg.get_mut(ch).expect("key exists");
                *d -= 1;
                if *d == 0 {
                    ready.insert(ch);
                }
            }
        }
    }
    if order.len() != nodes.len() {
        return Err(StudioError::KernelTopoCycle(
            "phát hiện chu trình phụ thuộc trong StudioKernel".to_string(),
        ));
    }
    Ok(order)
}

/// Con trỏ hàm hệ thống chạy theo từng nhịp của `StudioKernel`.
pub type KernelSystemFn<S> = fn(&mut S, u64) -> bool;

/// Khai báo một hệ thống con gắn vào một `KernelPhase` và các cạnh `.after`.
pub struct KernelSystem<S> {
    pub phase: KernelPhase,
    pub name: &'static str,
    pub after: Vec<&'static str>,
    pub run: KernelSystemFn<S>,
}

/// Hạt nhân 4 pha đã giải thứ tự Kahn bất biến (`StudioKernel`).
pub struct StudioKernel<S> {
    pub phases: [Vec<KernelSystem<S>>; 4],
}

impl<S> StudioKernel<S> {
    /// Chạy tuần tự 4 pha `Ingest -> Derive -> React -> Persist`, trả về vết thực thi.
    pub fn run_tick(&self, state: &mut S, now_ms: u64) -> Vec<&'static str> {
        let mut trace = Vec::new();
        for phase in KernelPhase::ALL {
            for sys in &self.phases[phase as usize] {
                if (sys.run)(state, now_ms) {
                    trace.push(sys.name);
                }
            }
        }
        trace
    }
}

/// Biên dịch danh sách `KernelSystem<S>` thành `StudioKernel<S>` bằng sắp xếp Kahn từng pha.
pub fn build_studio_kernel<S>(
    systems: Vec<KernelSystem<S>>,
) -> Result<StudioKernel<S>, StudioError> {
    let mut by_phase: [Vec<KernelSystem<S>>; 4] = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
    for sys in systems {
        by_phase[sys.phase as usize].push(sys);
    }
    let mut sorted_phases: [Vec<KernelSystem<S>>; 4] =
        [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
    for idx in 0..4 {
        let mut map: BTreeMap<&'static str, KernelSystem<S>> = BTreeMap::new();
        let topo_nodes: Vec<TopoNode> = by_phase[idx]
            .iter()
            .map(|s| TopoNode {
                name: s.name,
                after: s.after.clone(),
            })
            .collect();
        let order = kahn_topo_sort(&topo_nodes)?;
        for s in by_phase[idx].drain(..) {
            map.insert(s.name, s);
        }
        for name in order {
            if let Some(sys) = map.remove(name) {
                sorted_phases[idx].push(sys);
            }
        }
    }
    Ok(StudioKernel {
        phases: sorted_phases,
    })
}

/// Thẻ định danh đơn điệu cho một lượt gửi bất đồng bộ (`Attempt`/`Seq`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Attempt(pub u64);

/// Bộ đếm đơn điệu phát sinh `Attempt`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SeqGenerator(u64);

impl SeqGenerator {
    /// Tạo bộ phát mới bắt đầu từ 0.
    pub const fn new() -> Self {
        Self(0)
    }

    /// Sinh thẻ `Attempt` tăng nghiêm ngặt.
    pub fn next_attempt(&mut self) -> Attempt {
        self.0 = self.0.saturating_add(1);
        Attempt(self.0)
    }
}

/// Bộ bảo vệ chống phản hồi quá hạn: chỉ chấp nhận phản hồi có `attempt == latest_issued`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AttemptGuard {
    pub seq: SeqGenerator,
    pub latest_issued: Option<Attempt>,
    pub accepted_attempts: Vec<u64>,
    pub dropped_stale: Vec<u64>,
}

impl AttemptGuard {
    /// Cấp phát một thẻ `Attempt` mới nhất.
    pub fn issue(&mut self) -> Attempt {
        let att = self.seq.next_attempt();
        self.latest_issued = Some(att);
        att
    }

    /// Kiểm tra phản hồi đến với thẻ `attempt`; từ chối và ghi nhận nếu đã lỗi thời.
    pub fn accept_reply(&mut self, attempt: Attempt) -> bool {
        if self.latest_issued == Some(attempt) {
            self.accepted_attempts.push(attempt.0);
            true
        } else {
            self.dropped_stale.push(attempt.0);
            false
        }
    }
}

/// Một nút trên cây AST `rune-parts` cho thẻ tóm tắt ra mắt sản phẩm.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UiPartNode {
    pub kind: String,
    pub key: String,
    pub text: String,
    pub tone: Option<String>,
    pub kids: Vec<UiPartNode>,
}

/// F-Algebra gấp cây `UiPartNode` (Catamorphism) sang bất kỳ đích `A` nào.
pub trait OutlineAlgebra<A> {
    fn fold_node(&self, node: &UiPartNode, kids: Vec<A>) -> A;
    fn combine_roots(&self, roots: Vec<A>) -> A;
}

/// Phép gấp tổng quát `fold_outline` trên lát cắt `UiPartNode`.
pub fn fold_outline<A>(roots: &[UiPartNode], alg: &impl OutlineAlgebra<A>) -> A {
    fn visit<A>(node: &UiPartNode, alg: &impl OutlineAlgebra<A>) -> A {
        let kids = node.kids.iter().map(|k| visit(k, alg)).collect();
        alg.fold_node(node, kids)
    }
    let mapped = roots.iter().map(|r| visit(r, alg)).collect();
    alg.combine_roots(mapped)
}

/// Đại số gấp `UiPartNode` sang HTML ngữ nghĩa `<div class="rp-ui">`.
#[derive(Debug, Clone, Copy, Default)]
pub struct HtmlCardAlgebra;

impl OutlineAlgebra<String> for HtmlCardAlgebra {
    fn fold_node(&self, node: &UiPartNode, kids: Vec<String>) -> String {
        let tone_attr = node.tone.as_deref().map_or_else(String::new, |t| {
            format!(" data-tone=\"{}\"", escape_html(t))
        });
        let key_part = if node.key.is_empty() {
            String::new()
        } else {
            format!("<b>{}</b> ", escape_html(&node.key))
        };
        let text_part = if node.text.is_empty() {
            String::new()
        } else {
            format!("<span>{}</span>", escape_html(&node.text))
        };
        format!(
            "<div class=\"rp-{}\"{tone_attr}>{key_part}{text_part}{}</div>",
            escape_html(&node.kind),
            kids.join("")
        )
    }

    fn combine_roots(&self, roots: Vec<String>) -> String {
        format!("<div class=\"rp-ui\">{}</div>", roots.join(""))
    }
}

/// Đại số gấp `UiPartNode` sang văn bản thuần dùng để đếm từ ngân sách `CARD`.
#[derive(Debug, Clone, Copy, Default)]
pub struct PlainTextAlgebra;

impl OutlineAlgebra<String> for PlainTextAlgebra {
    fn fold_node(&self, node: &UiPartNode, kids: Vec<String>) -> String {
        let mut parts = Vec::new();
        if !node.key.is_empty() {
            parts.push(node.key.clone());
        }
        if !node.text.is_empty() {
            parts.push(node.text.clone());
        }
        parts.extend(kids.into_iter().filter(|k| !k.is_empty()));
        parts.join(" ")
    }

    fn combine_roots(&self, roots: Vec<String>) -> String {
        roots
            .into_iter()
            .filter(|r| !r.is_empty())
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// Kiểm tra giới hạn ngân sách `CARD` (tối đa từ và độ sâu lồng khung) cho cây `rune-parts`.
pub fn check_card_budget(
    roots: &[UiPartNode],
    max_words: usize,
    max_depth: usize,
) -> Result<usize, StudioError> {
    fn depth_of(node: &UiPartNode) -> usize {
        1 + node.kids.iter().map(depth_of).max().unwrap_or(0)
    }
    let depth = roots.iter().map(depth_of).max().unwrap_or(0);
    if depth > max_depth {
        return Err(StudioError::CardBudgetExceeded(format!(
            "độ sâu {depth} > {max_depth}"
        )));
    }
    let words = fold_outline(roots, &PlainTextAlgebra)
        .split_whitespace()
        .count();
    if words > max_words {
        return Err(StudioError::CardBudgetExceeded(format!(
            "số từ {words} > {max_words}"
        )));
    }
    Ok(words)
}

// ============================================================================
// 8. LÕI THUẦN HÀM THỐNG NHẤT (`step`) & VỎ MỆNH LỆNH (`MockStudioShell`)
// ============================================================================

/// Trạng thái toàn cục thống nhất của Xưởng Tác Tử Hợp Nhất (`StudioState`).
#[derive(Debug, Clone, PartialEq)]
pub struct StudioState {
    pub clock_ms: u64,
    pub next_seq: u64,
    pub policy: Policy,
    pub event_log: EventLog<DurableStudioEvent>,
    pub snapshots: SnapshotStore,
    pub revert_base_tree: Option<TreeHash>,
    pub model_gate: ModelGate,
    pub category_defaults: BTreeMap<TaskCategory, String>,
    pub available_models: BTreeSet<String>,
    pub prompt_gate: PromptAsyncGate,
    pub boulder: BoulderState,
    pub goal_loop: GoalLoopState,
    pub tokens: TokenSet,
    pub scene: Rc<DesignNode>,
    pub critique: CritiqueJuryState,
    pub vfs: BTreeMap<String, String>,
    pub seen_tags: BTreeMap<String, SnapshotTag>,
    pub ttsr_guard: TtsrGuardState,
    pub ttsr_rules: Vec<TtsrRule>,
    pub ttsr_transcript: Vec<TtsrTranscriptMsg>,
    pub overlay_conflicts: Vec<MergeConflict>,
    pub site_graph: SiteGraph,
    pub geo_report: Option<GeoShareReport>,
    pub last_audit: AuditReport,
    pub session_tree: SessionTree,
    pub queues: DualQueueState,
    pub screen_lines: Vec<String>,
    pub attempt_guard: AttemptGuard,
    pub kernel_trace: Vec<&'static str>,
    pub launch_card: Vec<UiPartNode>,
    pub launched: bool,
    pub last_error: Option<String>,
}

impl StudioState {
    /// Khởi tạo trạng thái Studio sạch mặc định tại `clock_ms`.
    pub fn initial(clock_ms: u64) -> Self {
        let tokens = TokenSet::from_seed("#1677ff", false);
        let scene = sample_product_scene();
        let initial_html = render_design_html(
            &scene,
            &tokens,
            "Aurora Studio",
            None,
            "https://aurora.example/",
            &[("/pricing", "Pricing")],
        );
        let mut vfs = BTreeMap::new();
        vfs.insert("tokens.css".to_string(), tokens.emit_css());
        vfs.insert("index.html".to_string(), initial_html);

        let seen_tags = vfs
            .iter()
            .map(|(p, content)| (p.clone(), compute_file_tag(content)))
            .collect();

        let category_defaults = BTreeMap::from([
            (
                TaskCategory::Architecture,
                "anthropic/claude-opus-4-6".to_string(),
            ),
            (
                TaskCategory::VisualCraft,
                "anthropic/claude-sonnet-4-6".to_string(),
            ),
            (TaskCategory::SeoAudit, "openai/gpt-5.2".to_string()),
            (TaskCategory::QuickEdit, "ollama/qwen3-coder".to_string()),
        ]);
        let available_models: BTreeSet<String> = category_defaults.values().cloned().collect();

        let ttsr_rules = vec![
            TtsrRule {
                name: "no-lorem-slop".to_string(),
                literal_pattern: "lorem ipsum".to_string(),
                reminder: "Thay thế lorem ipsum bằng nội dung sản phẩm Aurora Studio thực tế."
                    .to_string(),
                interrupt: true,
            },
            TtsrRule {
                name: "no-ai-indigo".to_string(),
                literal_pattern: "#6366f1".to_string(),
                reminder: "Cấm hardcode #6366f1; dùng var(--accent) theo TOKEN_SCHEMA.".to_string(),
                interrupt: true,
            },
        ];

        Self {
            clock_ms,
            next_seq: 1,
            policy: Policy::studio_default(),
            event_log: EventLog::empty(),
            snapshots: SnapshotStore::new(),
            revert_base_tree: None,
            model_gate: ModelGate::ungated(),
            category_defaults,
            available_models,
            prompt_gate: PromptAsyncGate::new(),
            boulder: BoulderState::default(),
            goal_loop: GoalLoopState::new(5, 2),
            tokens,
            scene,
            critique: CritiqueJuryState::new(8.0),
            vfs,
            seen_tags,
            ttsr_guard: TtsrGuardState::default(),
            ttsr_rules,
            ttsr_transcript: Vec::new(),
            overlay_conflicts: Vec::new(),
            site_graph: SiteGraph::default(),
            geo_report: None,
            last_audit: AuditReport::empty(),
            session_tree: SessionTree::new("studio-launch-120"),
            queues: DualQueueState::default(),
            screen_lines: vec!["[Aurora Studio] Initializing...".to_string()],
            attempt_guard: AttemptGuard::default(),
            kernel_trace: Vec::new(),
            launch_card: Vec::new(),
            launched: false,
            last_error: None,
        }
    }

    fn record_durable(&mut self, ts: u64, kind: DurableEventKind) -> u64 {
        let seq = self.next_seq;
        self.next_seq += 1;
        let ev = DurableStudioEvent {
            seq,
            timestamp_ms: ts,
            kind,
        };
        self.event_log = self.event_log.append(ev);
        seq
    }

    fn refresh_seen_tags(&mut self) {
        self.seen_tags = self
            .vfs
            .iter()
            .map(|(p, c)| (p.clone(), compute_file_tag(c)))
            .collect();
    }
}

/// Sự kiện đầu vào điều khiển Lõi Thuần Hàm `step`.
#[derive(Debug, Clone, PartialEq)]
pub enum StudioEvent {
    InitProject {
        timestamp_ms: u64,
        accent_hex: String,
        dark: bool,
    },
    RouteCategoryTask {
        timestamp_ms: u64,
        category: TaskCategory,
        override_model: Option<String>,
        session_id: String,
        prompt_body: String,
    },
    ApplyDesignZipperPatch {
        timestamp_ms: u64,
        patch: DesignPatch,
    },
    SubmitCritiqueRound {
        timestamp_ms: u64,
        run_id: String,
        round: u32,
        scores: BTreeMap<PanelistRole, f64>,
        must_fixes: Vec<String>,
    },
    StreamDraftDelta {
        timestamp_ms: u64,
        delta: String,
    },
    ApplyHashlineEdit {
        timestamp_ms: u64,
        dsl: String,
    },
    MergeWorkerOverlays {
        timestamp_ms: u64,
        deltas: Vec<WorkerDelta>,
    },
    RunSeoGeoPreShipGate {
        timestamp_ms: u64,
        extra_pages: BTreeMap<String, StreamingPageFacts>,
        geo_outcomes: Vec<GeoBrandOutcome>,
        target_brand: String,
        competitors: Vec<String>,
        gate: PreShipSeoGeoGate,
    },
    SessionBranchWithSummary {
        timestamp_ms: u64,
        target_entry_id: Option<EntryId>,
        new_entry_id: EntryId,
        summary: String,
    },
    EnqueueQueueMsg {
        timestamp_ms: u64,
        is_steer: bool,
        text: String,
    },
    FlushQueueStep {
        timestamp_ms: u64,
        tool_loop_done: bool,
    },
    IssuePromptAttempt {
        timestamp_ms: u64,
    },
    DeliverPromptReply {
        timestamp_ms: u64,
        attempt: Attempt,
        reply: String,
    },
    RevertAndRestoreCheck {
        timestamp_ms: u64,
        target_tree: TreeHash,
        commit: bool,
    },
    TickKernelAndRender {
        timestamp_ms: u64,
        viewport_top: usize,
    },
}

/// Hiệu ứng đầu ra thuần dữ liệu phát ra từ `step` cho Vỏ Mệnh Lệnh thi hành.
#[derive(Debug, Clone, PartialEq)]
pub enum StudioEffect {
    LogDurable {
        seq: u64,
        label: String,
    },
    ModelRouted {
        category: TaskCategory,
        model: String,
        provenance: Provenance,
    },
    PromptDispatched {
        session_id: String,
        token: u64,
    },
    PromptCoalesced {
        session_id: String,
        reason: String,
    },
    TtsrAbortedAndRolledBack {
        rule_name: String,
        preserved_users: usize,
    },
    CritiqueVerdict {
        round: u32,
        composite: f64,
        shipped: bool,
    },
    SnapshotCaptured {
        tree_hash: String,
    },
    OverlayMerged {
        clean: bool,
        conflicts: usize,
    },
    SeoGeoBlocked {
        health_score: u8,
        reasons: Vec<String>,
    },
    SeoGeoPassed {
        health_score: u8,
        sov_pct: f64,
    },
    StaleReplyDropped {
        attempt: u64,
        latest: u64,
    },
    ReplyAccepted {
        attempt: u64,
        reply: String,
    },
    RenderTuiDiff {
        ops: Vec<TermOp>,
        ansi: String,
    },
    LaunchCardRendered {
        html: String,
        plain_words: usize,
    },
    ActionDeniedByPolicy {
        action: String,
        resource: String,
    },
}

/// Dựng cây UI `rune-parts` tóm tắt trạng thái ra mắt từ `StudioState`.
pub fn build_launch_summary_card(state: &StudioState) -> Vec<UiPartNode> {
    let tone = if state.launched { "ok" } else { "warn" };
    let status_text = if state.launched { "LAUNCHED" } else { "GATED" };
    vec![UiPartNode {
        kind: "box".to_string(),
        key: "AuroraLaunch".to_string(),
        text: format!(
            "Health={} Events={}",
            state.last_audit.health_score(),
            state.event_log.len()
        ),
        tone: Some(tone.to_string()),
        kids: vec![
            UiPartNode {
                kind: "kv".to_string(),
                key: "Status".to_string(),
                text: status_text.to_string(),
                tone: Some(tone.to_string()),
                kids: Vec::new(),
            },
            UiPartNode {
                kind: "kv".to_string(),
                key: "Critique".to_string(),
                text: match &state.critique.phase {
                    CritiquePhase::Shipped {
                        composite, round, ..
                    } => {
                        format!("Shipped R{round} {composite:.1}")
                    }
                    CritiquePhase::Rejected {
                        composite, round, ..
                    } => {
                        format!("Rejected R{round} {composite:.1}")
                    }
                    _ => "Pending".to_string(),
                },
                tone: None,
                kids: Vec::new(),
            },
        ],
    }]
}

fn build_studio_default_kernel() -> StudioKernel<StudioState> {
    let sys_ingest = KernelSystem {
        phase: KernelPhase::Ingest,
        name: "ingest_events",
        after: Vec::new(),
        run: |st: &mut StudioState, now_ms: u64| {
            st.clock_ms = st.clock_ms.max(now_ms);
            true
        },
    };
    let sys_derive_audit = KernelSystem {
        phase: KernelPhase::Derive,
        name: "derive_projection",
        after: Vec::new(),
        run: |st: &mut StudioState, _| {
            let _ = StudioProjection::replay(&st.event_log);
            true
        },
    };
    let sys_derive_card = KernelSystem {
        phase: KernelPhase::Derive,
        name: "derive_launch_card",
        after: vec!["derive_projection"],
        run: |st: &mut StudioState, _| {
            st.launch_card = build_launch_summary_card(st);
            true
        },
    };
    let sys_react_tui = KernelSystem {
        phase: KernelPhase::React,
        name: "react_tui_frame",
        after: Vec::new(),
        run: |st: &mut StudioState, _| {
            let plain = fold_outline(&st.launch_card, &PlainTextAlgebra);
            st.screen_lines = plain.lines().map(str::to_string).collect();
            if st.screen_lines.is_empty() {
                st.screen_lines.push("[empty]".to_string());
            }
            true
        },
    };
    let sys_persist_snap = KernelSystem {
        phase: KernelPhase::Persist,
        name: "persist_merkle",
        after: Vec::new(),
        run: |st: &mut StudioState, _| {
            let h = st.snapshots.capture(&st.vfs);
            st.revert_base_tree.get_or_insert(h);
            true
        },
    };
    build_studio_kernel(vec![
        sys_ingest,
        sys_derive_card,
        sys_derive_audit,
        sys_react_tui,
        sys_persist_snap,
    ])
    .expect("StudioKernel mặc định phải phi chu trình")
}

/// Lõi thuần hàm trung tâm của Studio: `(StudioState, StudioEvent) -> (StudioState, Vec<StudioEffect>)`.
pub fn step(mut state: StudioState, event: StudioEvent) -> (StudioState, Vec<StudioEffect>) {
    let mut effects = Vec::new();
    state.last_error = None;

    match event {
        StudioEvent::InitProject {
            timestamp_ms,
            accent_hex,
            dark,
        } => {
            state.clock_ms = timestamp_ms;
            state.tokens = TokenSet::from_seed(&accent_hex, dark);
            let html = render_design_html(
                &state.scene,
                &state.tokens,
                "Aurora Studio",
                None,
                "https://aurora.example/",
                &[("/pricing", "Pricing")],
            );
            let lint = state.tokens.validate(Some(&html));
            if !lint.ok {
                state.last_error = Some(StudioError::TokenLintFailed(lint.errors).to_string());
                return (state, effects);
            }
            state
                .vfs
                .insert("tokens.css".to_string(), state.tokens.emit_css());
            state.vfs.insert("index.html".to_string(), html);
            state.refresh_seen_tags();
            let tree = state.snapshots.capture(&state.vfs);
            state.revert_base_tree = Some(tree.clone());
            let seq = state.record_durable(
                timestamp_ms,
                DurableEventKind::ProjectInitialized { accent_hex },
            );
            effects.push(StudioEffect::SnapshotCaptured { tree_hash: tree.0 });
            effects.push(StudioEffect::LogDurable {
                seq,
                label: "init".to_string(),
            });
        }
        StudioEvent::RouteCategoryTask {
            timestamp_ms,
            category,
            override_model,
            session_id,
            prompt_body,
        } => {
            state.clock_ms = timestamp_ms;
            let req = ModelRequest {
                category,
                override_model,
                category_defaults: state.category_defaults.clone(),
                fallback_chain: vec!["openai/gpt-5.2".to_string()],
                system_default: Some("ollama/qwen3-coder".to_string()),
                gate: state.model_gate.clone(),
                available_models: state.available_models.clone(),
            };
            match resolve_model(&req) {
                Ok(decision) => {
                    let seq = state.record_durable(
                        timestamp_ms,
                        DurableEventKind::ModelRouted {
                            category: format!("{category:?}"),
                            model: decision.model.clone(),
                        },
                    );
                    effects.push(StudioEffect::ModelRouted {
                        category,
                        model: decision.model,
                        provenance: decision.provenance,
                    });
                    effects.push(StudioEffect::LogDurable {
                        seq,
                        label: "route".to_string(),
                    });
                }
                Err(e) => {
                    state.last_error = Some(e.to_string());
                    return (state, effects);
                }
            }
            let gate_req = PromptGateRequest {
                session_id: session_id.clone(),
                source: "studio-router".to_string(),
                prompt_body,
                is_continuation: false,
                post_dispatch_hold_ms: 500,
                semantic_dedupe_hold_ms: 1_000,
            };
            match state.prompt_gate.try_dispatch(gate_req, timestamp_ms) {
                GateDispatchOutcome::Dispatched { token, .. } => {
                    effects.push(StudioEffect::PromptDispatched { session_id, token });
                }
                GateDispatchOutcome::SkippedReserved { reserved_by } => {
                    effects.push(StudioEffect::PromptCoalesced {
                        session_id,
                        reason: format!("reserved:{reserved_by}"),
                    });
                }
                GateDispatchOutcome::SkippedSessionBusy => {
                    effects.push(StudioEffect::PromptCoalesced {
                        session_id,
                        reason: "busy".to_string(),
                    });
                }
                GateDispatchOutcome::SkippedSemanticDedupe { coalesced_by } => {
                    effects.push(StudioEffect::PromptCoalesced {
                        session_id,
                        reason: format!("dedupe:{coalesced_by}"),
                    });
                }
            }
        }
        StudioEvent::ApplyDesignZipperPatch {
            timestamp_ms,
            patch,
        } => {
            state.clock_ms = timestamp_ms;
            match apply_design_patch(&state.scene, &patch) {
                Ok(next_scene) => {
                    state.scene = next_scene;
                    let html = render_design_html(
                        &state.scene,
                        &state.tokens,
                        "Aurora Studio — Functional Agentic Workflows",
                        Some("Deterministic Rust 2024 functional agent studio."),
                        "https://aurora.example/",
                        &[("/pricing", "Pricing")],
                    );
                    state.vfs.insert("index.html".to_string(), html);
                    state.refresh_seen_tags();
                    let tree = state.snapshots.capture(&state.vfs);
                    effects.push(StudioEffect::SnapshotCaptured { tree_hash: tree.0 });
                }
                Err(e) => {
                    state.last_error = Some(e.to_string());
                }
            }
        }
        StudioEvent::SubmitCritiqueRound {
            timestamp_ms,
            run_id,
            round,
            scores,
            must_fixes,
        } => {
            state.clock_ms = timestamp_ms;
            state.critique =
                reduce_critique_round(state.critique, &run_id, round, scores, must_fixes);
            match &state.critique.phase {
                CritiquePhase::Shipped {
                    round: r,
                    composite,
                    ..
                } => {
                    let c = *composite;
                    let r_val = *r;
                    let seq = state.record_durable(
                        timestamp_ms,
                        DurableEventKind::DesignShipped {
                            round: r_val,
                            composite_milli: (c * 1000.0).round() as u64,
                        },
                    );
                    effects.push(StudioEffect::CritiqueVerdict {
                        round: r_val,
                        composite: c,
                        shipped: true,
                    });
                    effects.push(StudioEffect::LogDurable {
                        seq,
                        label: "critique-ship".to_string(),
                    });
                }
                CritiquePhase::Rejected {
                    round: r,
                    composite,
                    ..
                } => {
                    effects.push(StudioEffect::CritiqueVerdict {
                        round: *r,
                        composite: *composite,
                        shipped: false,
                    });
                }
                _ => {}
            }
        }
        StudioEvent::StreamDraftDelta {
            timestamp_ms,
            delta,
        } => {
            state.clock_ms = timestamp_ms;
            if let Some(triggered) =
                feed_ttsr_stream(&mut state.ttsr_guard, &state.ttsr_rules, &delta)
            {
                let broken_idx = state
                    .ttsr_transcript
                    .iter()
                    .rposition(|m| matches!(m, TtsrTranscriptMsg::Assistant { .. }));
                if let Some(idx) = broken_idx {
                    let injection = TtsrTranscriptMsg::TtsrInjection {
                        rules: vec![triggered.name.clone()],
                        reminder: triggered.reminder.clone(),
                    };
                    state.ttsr_transcript =
                        ttsr_discard_rollback(&state.ttsr_transcript, idx, injection);
                }
                let preserved_users = state
                    .ttsr_transcript
                    .iter()
                    .filter(|m| matches!(m, TtsrTranscriptMsg::User { .. }))
                    .count();
                let seq = state.record_durable(
                    timestamp_ms,
                    DurableEventKind::TtsrRolledBack {
                        rule_name: triggered.name.clone(),
                    },
                );
                effects.push(StudioEffect::TtsrAbortedAndRolledBack {
                    rule_name: triggered.name,
                    preserved_users,
                });
                effects.push(StudioEffect::LogDurable {
                    seq,
                    label: "ttsr-rollback".to_string(),
                });
            }
        }
        StudioEvent::ApplyHashlineEdit { timestamp_ms, dsl } => {
            state.clock_ms = timestamp_ms;
            match parse_hashline_v2(&dsl) {
                Ok(patches) => {
                    for fp in &patches {
                        let eff = state.policy.evaluate("edit", &fp.path);
                        if eff == PermEffect::Deny {
                            let err = StudioError::PolicyDenied {
                                action: "edit".to_string(),
                                resource: fp.path.clone(),
                            };
                            state.last_error = Some(err.to_string());
                            effects.push(StudioEffect::ActionDeniedByPolicy {
                                action: "edit".to_string(),
                                resource: fp.path.clone(),
                            });
                            return (state, effects);
                        }
                    }
                    match apply_hashline_v2(&state.vfs, &patches, &state.seen_tags) {
                        Ok(next_vfs) => {
                            state.vfs = next_vfs;
                            state.refresh_seen_tags();
                            let tree = state.snapshots.capture(&state.vfs);
                            let committed_path =
                                patches.first().map(|p| p.path.clone()).unwrap_or_default();
                            let seq = state.record_durable(
                                timestamp_ms,
                                DurableEventKind::HashlineCommitted {
                                    path: committed_path,
                                    tree_hash: tree.0.clone(),
                                },
                            );
                            effects.push(StudioEffect::SnapshotCaptured { tree_hash: tree.0 });
                            effects.push(StudioEffect::LogDurable {
                                seq,
                                label: "hashline-commit".to_string(),
                            });
                        }
                        Err(e) => {
                            state.last_error = Some(e.to_string());
                        }
                    }
                }
                Err(e) => {
                    state.last_error = Some(e.to_string());
                }
            }
        }
        StudioEvent::MergeWorkerOverlays {
            timestamp_ms,
            deltas,
        } => {
            state.clock_ms = timestamp_ms;
            let outcome = merge_workspace_overlays(&state.vfs, &deltas);
            state.overlay_conflicts = outcome.conflicts.clone();
            if outcome.clean {
                state.vfs = outcome.merged;
                state.refresh_seen_tags();
                let tree = state.snapshots.capture(&state.vfs);
                effects.push(StudioEffect::SnapshotCaptured { tree_hash: tree.0 });
            }
            effects.push(StudioEffect::OverlayMerged {
                clean: outcome.clean,
                conflicts: outcome.conflicts.len(),
            });
        }
        StudioEvent::RunSeoGeoPreShipGate {
            timestamp_ms,
            extra_pages,
            geo_outcomes,
            target_brand,
            competitors,
            gate,
        } => {
            state.clock_ms = timestamp_ms;
            let index_html = state
                .vfs
                .get("index.html")
                .map(String::as_str)
                .unwrap_or("");
            let root_facts = stream_analyze_html("https://aurora.example/", index_html);
            let mut pages = extra_pages;
            pages.insert("https://aurora.example/".to_string(), root_facts);
            let graph = SiteGraph {
                pages,
                crawl_complete: true,
                link_graph_complete: true,
            };
            let comp_refs: Vec<&str> = competitors.iter().map(String::as_str).collect();
            let sov = compute_geo_share_of_voice(&geo_outcomes, &target_brand, &comp_refs);
            state.site_graph = graph.clone();
            state.geo_report = Some(sov.clone());
            match evaluate_seo_geo_gate(&graph, "https://aurora.example/", &sov, &gate) {
                SeoGeoVerdict::Passed {
                    health_score,
                    sov_pct,
                } => {
                    state.last_audit = graph.analyze_all("https://aurora.example/");
                    state.launched = true;
                    let seq = state.record_durable(
                        timestamp_ms,
                        DurableEventKind::LaunchApproved { health_score },
                    );
                    effects.push(StudioEffect::SeoGeoPassed {
                        health_score,
                        sov_pct,
                    });
                    effects.push(StudioEffect::LogDurable {
                        seq,
                        label: "launch-approved".to_string(),
                    });
                }
                SeoGeoVerdict::Blocked {
                    reasons, report, ..
                } => {
                    state.last_audit = report.clone();
                    state.launched = false;
                    effects.push(StudioEffect::SeoGeoBlocked {
                        health_score: report.health_score(),
                        reasons,
                    });
                }
            }
        }
        StudioEvent::SessionBranchWithSummary {
            timestamp_ms,
            target_entry_id,
            new_entry_id,
            summary,
        } => {
            state.clock_ms = timestamp_ms;
            match state.session_tree.branch_with_summary(
                target_entry_id.as_ref(),
                new_entry_id,
                timestamp_ms,
                summary,
            ) {
                Ok(next_tree) => state.session_tree = next_tree,
                Err(e) => state.last_error = Some(e.to_string()),
            }
        }
        StudioEvent::EnqueueQueueMsg {
            timestamp_ms,
            is_steer,
            text,
        } => {
            state.clock_ms = timestamp_ms;
            let input = if is_steer {
                DualQueueInput::Steer(text)
            } else {
                DualQueueInput::FollowUp(text)
            };
            state.queues = step_dual_queue(state.queues, input);
        }
        StudioEvent::FlushQueueStep {
            timestamp_ms,
            tool_loop_done,
        } => {
            state.clock_ms = timestamp_ms;
            let input = if tool_loop_done {
                DualQueueInput::ToolLoopDone
            } else {
                DualQueueInput::ModelDone
            };
            state.queues = step_dual_queue(state.queues, input);
        }
        StudioEvent::IssuePromptAttempt { timestamp_ms } => {
            state.clock_ms = timestamp_ms;
            let _ = state.attempt_guard.issue();
        }
        StudioEvent::DeliverPromptReply {
            timestamp_ms,
            attempt,
            reply,
        } => {
            state.clock_ms = timestamp_ms;
            if state.attempt_guard.accept_reply(attempt) {
                effects.push(StudioEffect::ReplyAccepted {
                    attempt: attempt.0,
                    reply,
                });
            } else {
                let latest = state.attempt_guard.latest_issued.map(|a| a.0).unwrap_or(0);
                effects.push(StudioEffect::StaleReplyDropped {
                    attempt: attempt.0,
                    latest,
                });
            }
        }
        StudioEvent::RevertAndRestoreCheck {
            timestamp_ms,
            target_tree,
            commit,
        } => {
            state.clock_ms = timestamp_ms;
            let rev = RevertSession::new();
            match rev.stage(&mut state.snapshots, &state.vfs, &target_tree) {
                Ok((staged, restored)) => {
                    if commit {
                        let committed = staged.commit();
                        state.vfs = restored;
                        state.refresh_seen_tags();
                        let seq = state.record_durable(
                            timestamp_ms,
                            DurableEventKind::RevertedTo {
                                tree_hash: committed.0,
                            },
                        );
                        effects.push(StudioEffect::LogDurable {
                            seq,
                            label: "revert-commit".to_string(),
                        });
                    } else {
                        match staged.clear(&state.snapshots) {
                            Ok(orig) => state.vfs = orig,
                            Err(e) => state.last_error = Some(e.to_string()),
                        }
                    }
                }
                Err(e) => state.last_error = Some(e.to_string()),
            }
        }
        StudioEvent::TickKernelAndRender {
            timestamp_ms,
            viewport_top,
        } => {
            state.clock_ms = timestamp_ms;
            let prev_lines = state.screen_lines.clone();
            let kernel = build_studio_default_kernel();
            state.kernel_trace = kernel.run_tick(&mut state, timestamp_ms);
            let ops = diff_screen(&prev_lines, &state.screen_lines, viewport_top, false);
            let ansi = encode_term_ops(&ops);
            effects.push(StudioEffect::RenderTuiDiff { ops, ansi });
            let html = fold_outline(&state.launch_card, &HtmlCardAlgebra);
            let plain_words = check_card_budget(&state.launch_card, 150, 3).unwrap_or(0);
            effects.push(StudioEffect::LaunchCardRendered { html, plain_words });
        }
    }

    (state, effects)
}

/// Báo cáo tổng kết sau khi `MockStudioShell` chạy trọn vẹn quy trình ra mắt sản phẩm web.
#[derive(Debug, Clone, PartialEq)]
pub struct LaunchReport {
    pub plan_completed: bool,
    pub critique_shipped: bool,
    pub ttsr_rollbacks: usize,
    pub overlay_clean: bool,
    pub seo_blocked_then_passed: bool,
    pub final_health_score: u8,
    pub final_sov_pct: f64,
    pub revert_roundtrip_exact: bool,
    pub stale_attempt_dropped: bool,
    pub lca_entry_id: String,
    pub tui_equiv_ok: bool,
    pub kernel_trace: Vec<&'static str>,
    pub figma_ir_bytes: usize,
    pub html_bytes: usize,
    pub session_jsonl_bytes: usize,
    pub digest_sha256: String,
    pub final_state: StudioState,
}

/// Vỏ Mệnh Lệnh tất định chạy kịch bản ra mắt sản phẩm Aurora Studio qua tất cả 7 kiến trúc.
pub struct MockStudioShell;

impl MockStudioShell {
    /// Chạy trọn vẹn quy trình ra mắt sản phẩm 100% offline & tất định.
    pub fn run_end_to_end() -> Result<LaunchReport, StudioError> {
        let mut clock = VirtualClock::new(1_765_000_000_000);
        let mut state = StudioState::initial(clock.now_ms());

        // 1. Typestate PlanWork (ch114): Draft -> Approved -> Executing -> Completed
        let plan = PlanWork::new(
            "aurora-launch",
            vec![
                PlanStepItem {
                    id: "s1".to_string(),
                    title: "Design & Critique".to_string(),
                    category: TaskCategory::VisualCraft,
                    completed: false,
                },
                PlanStepItem {
                    id: "s2".to_string(),
                    title: "Hashline & SEO Gate".to_string(),
                    category: TaskCategory::SeoAudit,
                    completed: false,
                },
            ],
        );
        let approved = plan.approve_with_momus(MomusReview {
            has_dependency_graph: true,
            has_parallel_waves: true,
            has_qa_criteria: true,
            notes: "DAG + QA hợp lệ".to_string(),
        })?;
        let mut exec_plan = approved.start_boulder("work-120");
        state.boulder.active_work_id = Some("work-120".to_string());
        state.boulder.works.insert(
            "work-120".to_string(),
            BoulderWork {
                work_id: "work-120".to_string(),
                status: BoulderWorkStatus::Active,
                updated_at_ms: clock.now_ms(),
            },
        );
        state.boulder.works.insert(
            "work-old".to_string(),
            BoulderWork {
                work_id: "work-old".to_string(),
                status: BoulderWorkStatus::Active,
                updated_at_ms: clock.now_ms().saturating_sub(120_000),
            },
        );
        let _paused_stale = state.boulder.reconcile_stale_works(clock.now_ms(), 60_000);

        // 2. InitProject (OpenDesign Tokens + Merkle snapshot) + Category Routing & PromptAsyncGate
        clock.advance(10);
        let (s, _) = step(
            state,
            StudioEvent::InitProject {
                timestamp_ms: clock.now_ms(),
                accent_hex: "#1677ff".to_string(),
                dark: false,
            },
        );
        state = s;

        clock.advance(10);
        let (s, eff_route1) = step(
            state,
            StudioEvent::RouteCategoryTask {
                timestamp_ms: clock.now_ms(),
                category: TaskCategory::VisualCraft,
                override_model: None,
                session_id: "sess-120".to_string(),
                prompt_body: "Craft hero section for Aurora Studio".to_string(),
            },
        );
        state = s;
        assert!(
            eff_route1
                .iter()
                .any(|e| matches!(e, StudioEffect::PromptDispatched { .. }))
        );

        // Kiểm chứng PromptAsyncGate gộp yêu cầu trùng trong cùng cửa sổ thời gian
        clock.advance(5);
        let (s, eff_route2) = step(
            state,
            StudioEvent::RouteCategoryTask {
                timestamp_ms: clock.now_ms(),
                category: TaskCategory::VisualCraft,
                override_model: None,
                session_id: "sess-120".to_string(),
                prompt_body: "Craft hero section for Aurora Studio".to_string(),
            },
        );
        state = s;
        assert!(
            eff_route2
                .iter()
                .any(|e| matches!(e, StudioEffect::PromptCoalesced { .. }))
        );

        // Kiểm chứng Policy Lattice: `.env` bị từ chối tuyệt đối (`PermEffect::Deny`)
        assert_eq!(state.policy.evaluate("edit", ".env"), PermEffect::Deny);
        assert_eq!(
            state.policy.evaluate("deploy", "aurora.example"),
            PermEffect::Ask
        );
        let deny_dsl = format!("[.env#{}]\nPUT >$\n+SECRET=123", compute_file_tag(""));
        let (s, deny_eff) = step(
            state,
            StudioEvent::ApplyHashlineEdit {
                timestamp_ms: clock.now_ms(),
                dsl: deny_dsl,
            },
        );
        state = s;
        assert!(
            deny_eff
                .iter()
                .any(|e| matches!(e, StudioEffect::ActionDeniedByPolicy { .. }))
        );

        // 3. OpenDesign Critique Round 1 (< 8.0) -> Huet Zipper Patch -> Round 2 (>= 8.0 Shipped)
        clock.advance(10);
        let (s, eff_r1) = step(
            state,
            StudioEvent::SubmitCritiqueRound {
                timestamp_ms: clock.now_ms(),
                run_id: "crit-120".to_string(),
                round: 1,
                scores: BTreeMap::from([
                    (PanelistRole::Critic, 7.2),
                    (PanelistRole::Brand, 7.8),
                    (PanelistRole::A11y, 7.5),
                    (PanelistRole::Copy, 7.1),
                ]),
                must_fixes: vec!["Tăng độ rõ tiêu đề Hero".to_string()],
            },
        );
        state = s;
        assert!(
            eff_r1
                .iter()
                .any(|e| matches!(e, StudioEffect::CritiqueVerdict { shipped: false, .. }))
        );

        clock.advance(10);
        let (s, _) = step(
            state,
            StudioEvent::ApplyDesignZipperPatch {
                timestamp_ms: clock.now_ms(),
                patch: DesignPatch::SetText {
                    id: "hero-title".to_string(),
                    text: "Aurora Studio — Verified Functional Agent Harness".to_string(),
                },
            },
        );
        state = s;
        let layout_box = solve_layout(&state.scene);
        let figma_ir_json = emit_figma_ir_json(&layout_box, &state.scene);

        clock.advance(10);
        let (s, eff_r2) = step(
            state,
            StudioEvent::SubmitCritiqueRound {
                timestamp_ms: clock.now_ms(),
                run_id: "crit-120".to_string(),
                round: 2,
                scores: BTreeMap::from([
                    (PanelistRole::Critic, 9.0),
                    (PanelistRole::Brand, 8.8),
                    (PanelistRole::A11y, 9.1),
                    (PanelistRole::Copy, 8.7),
                ]),
                must_fixes: Vec::new(),
            },
        );
        state = s;
        assert!(
            eff_r2
                .iter()
                .any(|e| matches!(e, StudioEffect::CritiqueVerdict { shipped: true, .. }))
        );
        exec_plan.complete_step("s1")?;

        // 4. Oh-My-Pi TTSR live mid-stream abort + surgical discard rollback (giữ nguyên User queued)
        state.ttsr_transcript = vec![
            TtsrTranscriptMsg::User {
                id: "u1".to_string(),
                text: "Viết nội dung trang chủ Aurora Studio".to_string(),
                queued_live: false,
            },
            TtsrTranscriptMsg::Assistant {
                id: "a1-bad".to_string(),
                text: "Here is lorem ipsum".to_string(),
                tool_call_ids: vec!["tc-bad".to_string()],
                aborted_empty: false,
            },
            TtsrTranscriptMsg::ToolResult {
                call_id: "tc-bad".to_string(),
                output: "drafted".to_string(),
            },
            TtsrTranscriptMsg::User {
                id: "u-live".to_string(),
                text: "Nhớ giữ đúng tên Aurora Studio".to_string(),
                queued_live: true,
            },
        ];
        clock.advance(10);
        let (s, eff_ttsr) = step(
            state,
            StudioEvent::StreamDraftDelta {
                timestamp_ms: clock.now_ms(),
                delta: "<p>lorem ipsum placeholder</p>".to_string(),
            },
        );
        state = s;
        assert!(eff_ttsr.iter().any(|e| matches!(
            e,
            StudioEffect::TtsrAbortedAndRolledBack {
                preserved_users: 2,
                ..
            }
        )));

        // 5. Oh-My-Pi CoW WorkspaceOverlay (2 worker song song thêm trang pricing & robots.txt)
        let mut w1 = WorkspaceOverlay::new(state.vfs.clone());
        w1.write(
            "pricing.html",
            "<!doctype html><html><head><title>Pricing — Aurora Studio</title><meta name=\"description\" content=\"Transparent pricing for Aurora Studio.\"><link rel=\"canonical\" href=\"https://aurora.example/pricing\"></head><body><h1>Aurora Studio Pricing</h1><p>Start with deterministic local Rust workflows for teams and individual engineers.</p><a href=\"/\">Home</a></body></html>\n",
        );
        let mut w2 = WorkspaceOverlay::new(state.vfs.clone());
        w2.write("robots.txt", "User-agent: *\nAllow: /\n");
        clock.advance(10);
        let (s, eff_ov) = step(
            state,
            StudioEvent::MergeWorkerOverlays {
                timestamp_ms: clock.now_ms(),
                deltas: vec![
                    w1.into_delta("worker-pricing"),
                    w2.into_delta("worker-robots"),
                ],
            },
        );
        state = s;
        let overlay_clean = eff_ov
            .iter()
            .any(|e| matches!(e, StudioEffect::OverlayMerged { clean: true, .. }));

        // 6. OpenSEO + GEO Gate: Lần 1 BỊ CHẶN (thiếu meta / broken link / loop / GEO SoV thấp)
        let pricing_html = state.vfs.get("pricing.html").cloned().unwrap_or_default();
        let pricing_facts = stream_analyze_html("https://aurora.example/pricing", &pricing_html);
        let mut broken_pages = BTreeMap::from([
            (
                "https://aurora.example/pricing".to_string(),
                pricing_facts.clone(),
            ),
            (
                "https://aurora.example/missing".to_string(),
                StreamingPageFacts {
                    url: "https://aurora.example/missing".to_string(),
                    title: String::new(),
                    meta_description: String::new(),
                    h1_count: 0,
                    word_count: 0,
                    canonical_url: None,
                    internal_links: BTreeSet::new(),
                    is_indexable: true,
                    status_code: 404,
                    redirect_target: None,
                    waf_blocked: false,
                    accent_var_count: 0,
                },
            ),
            (
                "https://aurora.example/loop-a".to_string(),
                StreamingPageFacts {
                    url: "https://aurora.example/loop-a".to_string(),
                    title: String::new(),
                    meta_description: String::new(),
                    h1_count: 0,
                    word_count: 0,
                    canonical_url: None,
                    internal_links: BTreeSet::new(),
                    is_indexable: true,
                    status_code: 302,
                    redirect_target: Some("https://aurora.example/loop-b".to_string()),
                    waf_blocked: false,
                    accent_var_count: 0,
                },
            ),
            (
                "https://aurora.example/loop-b".to_string(),
                StreamingPageFacts {
                    url: "https://aurora.example/loop-b".to_string(),
                    title: String::new(),
                    meta_description: String::new(),
                    h1_count: 0,
                    word_count: 0,
                    canonical_url: None,
                    internal_links: BTreeSet::new(),
                    is_indexable: true,
                    status_code: 302,
                    redirect_target: Some("https://aurora.example/loop-a".to_string()),
                    waf_blocked: false,
                    accent_var_count: 0,
                },
            ),
        ]);
        let gate_cfg = PreShipSeoGeoGate {
            min_health_score: 90,
            max_critical: 0,
            min_sov_pct: 50.0,
        };
        let low_geo = vec![GeoBrandOutcome {
            platform: "perplexity".to_string(),
            brand_mentions: BTreeMap::from([
                ("Aurora Studio".to_string(), Some(2)),
                ("LegacyRival".to_string(), Some(10)),
            ]),
        }];
        // Cố tình chèn một liên kết gãy vào index.html bằng Hashline v2 trước lần audit 1
        let tag_before = state.seen_tags["index.html"];
        let idx_lines = state.vfs["index.html"].lines().count();
        let bad_hashline = format!(
            "[index.html#{tag_before}]\nPUT {idx_lines}.={idx_lines}\n+  <nav><a href=\"/pricing\">Pricing</a> <a href=\"/missing\">Docs</a></nav></body></html>"
        );
        clock.advance(10);
        let (s, _) = step(
            state,
            StudioEvent::ApplyHashlineEdit {
                timestamp_ms: clock.now_ms(),
                dsl: bad_hashline,
            },
        );
        state = s;
        let tree_before_fix = state.snapshots.capture(&state.vfs);

        clock.advance(10);
        let (s, eff_seo_block) = step(
            state,
            StudioEvent::RunSeoGeoPreShipGate {
                timestamp_ms: clock.now_ms(),
                extra_pages: std::mem::take(&mut broken_pages),
                geo_outcomes: low_geo,
                target_brand: "Aurora Studio".to_string(),
                competitors: vec!["LegacyRival".to_string()],
                gate: gate_cfg,
            },
        );
        state = s;
        let was_blocked = eff_seo_block
            .iter()
            .any(|e| matches!(e, StudioEffect::SeoGeoBlocked { .. }));

        // Kiểm chứng Merkle 2-phase Revert: stage -> clear khôi phục nguyên trạng VFS
        let before_revert_vfs = state.vfs.clone();
        let (s, _) = step(
            state,
            StudioEvent::RevertAndRestoreCheck {
                timestamp_ms: clock.now_ms(),
                target_tree: tree_before_fix,
                commit: false,
            },
        );
        state = s;
        let revert_roundtrip_exact = state.vfs == before_revert_vfs;

        // Sửa lỗi bằng Hashline v2 `[index.html#4HEX]` (gỡ link /missing, bổ sung nội dung chuẩn)
        let tag_fix = state.seen_tags["index.html"];
        let fix_line = state.vfs["index.html"].lines().count();
        let fix_hashline = format!(
            "[index.html#{tag_fix}]\nPUT {fix_line}.={fix_line}\n+  <p>Deterministic functional architecture across OpenCode, Pi, Rune, OpenDesign and OpenSEO pipelines.</p><nav><a href=\"/pricing\">Pricing</a></nav></body></html>"
        );
        clock.advance(10);
        let (s, _) = step(
            state,
            StudioEvent::ApplyHashlineEdit {
                timestamp_ms: clock.now_ms(),
                dsl: fix_hashline,
            },
        );
        state = s;

        let clean_pages =
            BTreeMap::from([("https://aurora.example/pricing".to_string(), pricing_facts)]);
        let high_geo = vec![GeoBrandOutcome {
            platform: "perplexity".to_string(),
            brand_mentions: BTreeMap::from([
                ("Aurora Studio".to_string(), Some(15)),
                ("LegacyRival".to_string(), Some(5)),
                ("UnmeasuredComp".to_string(), None),
            ]),
        }];
        clock.advance(10);
        let (s, eff_seo_pass) = step(
            state,
            StudioEvent::RunSeoGeoPreShipGate {
                timestamp_ms: clock.now_ms(),
                extra_pages: clean_pages,
                geo_outcomes: high_geo,
                target_brand: "Aurora Studio".to_string(),
                competitors: vec!["LegacyRival".to_string(), "UnmeasuredComp".to_string()],
                gate: gate_cfg,
            },
        );
        state = s;
        let (final_health_score, final_sov_pct) = eff_seo_pass
            .iter()
            .find_map(|e| match e {
                StudioEffect::SeoGeoPassed {
                    health_score,
                    sov_pct,
                } => Some((*health_score, *sov_pct)),
                _ => None,
            })
            .unwrap_or((0, 0.0));
        let seo_blocked_then_passed = was_blocked && state.launched;
        exec_plan.complete_step("s2")?;
        let completed_plan = exec_plan.finalize(state.launched, clock.now_ms())?;

        // 7. Pi SessionTree JSONL v3 (branch + LCA) & Dual-Queue + Rune AttemptGuard + Kernel + TUI diff
        state.session_tree = state
            .session_tree
            .append(
                EntryId("e1".to_string()),
                clock.now_ms(),
                SessionPayload::UserPrompt("Launch Aurora Studio".to_string()),
            )?
            .append(
                EntryId("e2".to_string()),
                clock.now_ms(),
                SessionPayload::AssistantNote("Critique Round 1 rejected".to_string()),
            )?
            .append(
                EntryId("e3-alt".to_string()),
                clock.now_ms(),
                SessionPayload::ToolSummary {
                    tool: "ttsr".to_string(),
                    detail: "Aborted lorem ipsum draft".to_string(),
                },
            )?;
        clock.advance(10);
        let (s, _) = step(
            state,
            StudioEvent::SessionBranchWithSummary {
                timestamp_ms: clock.now_ms(),
                target_entry_id: Some(EntryId("e2".to_string())),
                new_entry_id: EntryId("e4-ship".to_string()),
                summary: "Nhánh sửa Zipper + Hashline v2 đã vượt cổng SEO/GEO".to_string(),
            },
        );
        state = s;
        let lca_entry_id = state
            .session_tree
            .common_ancestor(
                &EntryId("e3-alt".to_string()),
                &EntryId("e4-ship".to_string()),
            )
            .map(|id| id.0)
            .unwrap_or_default();

        // Dual-Queue: FollowUp bị nhường cho Steer ở vòng tool
        let (s, _) = step(
            state,
            StudioEvent::EnqueueQueueMsg {
                timestamp_ms: clock.now_ms(),
                is_steer: false,
                text: "Generate final report".to_string(),
            },
        );
        state = s;
        let (s, _) = step(
            state,
            StudioEvent::EnqueueQueueMsg {
                timestamp_ms: clock.now_ms(),
                is_steer: true,
                text: "Verify SEO score first".to_string(),
            },
        );
        state = s;
        let (s, _) = step(
            state,
            StudioEvent::FlushQueueStep {
                timestamp_ms: clock.now_ms(),
                tool_loop_done: true,
            },
        );
        state = s;
        let (s, _) = step(
            state,
            StudioEvent::FlushQueueStep {
                timestamp_ms: clock.now_ms(),
                tool_loop_done: false,
            },
        );
        state = s;

        // Rune Attempt/Seq stale-reply guard
        let (s, _) = step(
            state,
            StudioEvent::IssuePromptAttempt {
                timestamp_ms: clock.now_ms(),
            },
        );
        state = s;
        let (s, _) = step(
            state,
            StudioEvent::IssuePromptAttempt {
                timestamp_ms: clock.now_ms(),
            },
        );
        state = s;
        let (s, eff_stale) = step(
            state,
            StudioEvent::DeliverPromptReply {
                timestamp_ms: clock.now_ms(),
                attempt: Attempt(1),
                reply: "stale".to_string(),
            },
        );
        state = s;
        let (s, _) = step(
            state,
            StudioEvent::DeliverPromptReply {
                timestamp_ms: clock.now_ms(),
                attempt: Attempt(2),
                reply: "fresh".to_string(),
            },
        );
        state = s;
        let stale_attempt_dropped = eff_stale.iter().any(|e| {
            matches!(
                e,
                StudioEffect::StaleReplyDropped {
                    attempt: 1,
                    latest: 2
                }
            )
        });

        // GoalLoop Oracle verify
        let _ = state.goal_loop.advance_on_idle(true, state.launched);

        // Chạy hạt nhân 4 pha Kahn + rune-parts card + Differential TUI
        let prev_screen = state.screen_lines.clone();
        clock.advance(10);
        let (s, eff_render) = step(
            state,
            StudioEvent::TickKernelAndRender {
                timestamp_ms: clock.now_ms(),
                viewport_top: 0,
            },
        );
        state = s;
        let tui_ops = eff_render
            .iter()
            .find_map(|e| match e {
                StudioEffect::RenderTuiDiff { ops, .. } => Some(ops.clone()),
                _ => None,
            })
            .unwrap_or_default();
        let tui_equiv_ok = apply_term_ops(&prev_screen, &tui_ops) == state.screen_lines;

        let jsonl = state.session_tree.to_jsonl();
        let html_bytes = state.vfs.get("index.html").map_or(0, String::len);
        let mut digest_input = String::new();
        push_lp(&mut digest_input, &jsonl);
        push_lp(&mut digest_input, &figma_ir_json);
        push_lp(
            &mut digest_input,
            state
                .vfs
                .get("index.html")
                .map(String::as_str)
                .unwrap_or(""),
        );
        let digest_sha256 = sha256_hex(digest_input.as_bytes());

        Ok(LaunchReport {
            plan_completed: completed_plan.completed_at_ms.is_some(),
            critique_shipped: matches!(state.critique.phase, CritiquePhase::Shipped { .. }),
            ttsr_rollbacks: StudioProjection::replay(&state.event_log).ttsr_rollbacks,
            overlay_clean,
            seo_blocked_then_passed,
            final_health_score,
            final_sov_pct,
            revert_roundtrip_exact,
            stale_attempt_dropped,
            lca_entry_id,
            tui_equiv_ok,
            kernel_trace: state.kernel_trace.clone(),
            figma_ir_bytes: figma_ir_json.len(),
            html_bytes,
            session_jsonl_bytes: jsonl.len(),
            digest_sha256,
            final_state: state,
        })
    }
}

fn main() {
    let r1 = MockStudioShell::run_end_to_end().expect("kịch bản ra mắt end-to-end phải thành công");
    let r2 = MockStudioShell::run_end_to_end().expect("replay lần 2 phải thành công");
    let replay_identical = r1.digest_sha256 == r2.digest_sha256
        && r1.final_state.vfs == r2.final_state.vfs
        && r1.final_state.event_log == r2.final_state.event_log;

    println!("Functional Agentic Studio (ch120) — 7-architecture pure std Rust 2024");
    println!(
        "plan_completed={} critique_shipped={} ttsr_rollbacks={} overlay_clean={}",
        r1.plan_completed, r1.critique_shipped, r1.ttsr_rollbacks, r1.overlay_clean
    );
    println!(
        "seo_blocked_then_passed={} health_score={} geo_sov_pct={:.1} revert_exact={}",
        r1.seo_blocked_then_passed,
        r1.final_health_score,
        r1.final_sov_pct,
        r1.revert_roundtrip_exact
    );
    println!(
        "stale_dropped={} lca={} tui_equiv={} kernel_phases={}",
        r1.stale_attempt_dropped,
        r1.lca_entry_id,
        r1.tui_equiv_ok,
        r1.kernel_trace.join("->")
    );
    println!(
        "replay_identical={} figma_ir_bytes={} html_bytes={} jsonl_bytes={} digest={}",
        replay_identical,
        r1.figma_ir_bytes,
        r1.html_bytes,
        r1.session_jsonl_bytes,
        &r1.digest_sha256[..16]
    );
}

// ============================================================================
// 9. BỘ 50 BÀI KIỂM THỬ ĐƠN VỊ (LUẬT ĐẠI SỐ, TẤT ĐỊNH & TÍCH HỢP 7 KIẾN TRÚC)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_ev(seq: u64, kind: DurableEventKind) -> DurableStudioEvent {
        DurableStudioEvent {
            seq,
            timestamp_ms: 1000 + seq,
            kind,
        }
    }

    #[test]
    fn test_01_event_log_free_monoid_laws() {
        let e1 = EventLog::single(mk_ev(
            1,
            DurableEventKind::ProjectInitialized {
                accent_hex: "#1677ff".to_string(),
            },
        ));
        let e2 = EventLog::single(mk_ev(
            2,
            DurableEventKind::ModelRouted {
                category: "VisualCraft".to_string(),
                model: "anthropic/claude-sonnet-4-6".to_string(),
            },
        ));
        let e3 = EventLog::single(mk_ev(
            3,
            DurableEventKind::LaunchApproved { health_score: 100 },
        ));
        assert_eq!(EventLog::empty().combine(&e1), e1);
        assert_eq!(e1.combine(&EventLog::empty()), e1);
        assert_eq!(e1.combine(&e2).combine(&e3), e1.combine(&e2.combine(&e3)));
    }

    #[test]
    fn test_02_cqrs_studio_projection_replay() {
        let log = EventLog::empty()
            .append(mk_ev(
                1,
                DurableEventKind::ModelRouted {
                    category: "SeoAudit".to_string(),
                    model: "openai/gpt-5.2".to_string(),
                },
            ))
            .append(mk_ev(
                2,
                DurableEventKind::DesignShipped {
                    round: 2,
                    composite_milli: 8900,
                },
            ))
            .append(mk_ev(
                3,
                DurableEventKind::TtsrRolledBack {
                    rule_name: "no-lorem-slop".to_string(),
                },
            ))
            .append(mk_ev(
                4,
                DurableEventKind::HashlineCommitted {
                    path: "index.html".to_string(),
                    tree_hash: "abc123".to_string(),
                },
            ))
            .append(mk_ev(
                5,
                DurableEventKind::RevertedTo {
                    tree_hash: "abc123".to_string(),
                },
            ))
            .append(mk_ev(
                6,
                DurableEventKind::LaunchApproved { health_score: 100 },
            ));

        let p = StudioProjection::replay(&log);
        assert_eq!(p.event_count, 6);
        assert_eq!(p.latest_model.as_deref(), Some("openai/gpt-5.2"));
        assert_eq!(p.shipped_round, Some(2));
        assert_eq!(p.ttsr_rollbacks, 1);
        assert_eq!(p.committed_trees, vec!["abc123"]);
        assert_eq!(p.revert_count, 1);
        assert!(p.launched);
    }

    #[test]
    fn test_03_perm_effect_lattice_laws() {
        let all = [PermEffect::Allow, PermEffect::Ask, PermEffect::Deny];
        assert!(PermEffect::Allow < PermEffect::Ask && PermEffect::Ask < PermEffect::Deny);
        for &a in &all {
            assert_eq!(a.join(a), a);
            assert_eq!(PermEffect::Allow.join(a), a);
            assert_eq!(PermEffect::Deny.join(a), PermEffect::Deny);
            for &b in &all {
                assert_eq!(a.join(b), b.join(a));
                for &c in &all {
                    assert_eq!(a.join(b).join(c), a.join(b.join(c)));
                }
            }
        }
    }

    #[test]
    fn test_04_policy_override_and_fallback_semantics() {
        let base = Policy::from_rules(vec![
            PermRule::new("edit", "*.env", PermEffect::Deny),
            PermRule::new("edit", "index.html", PermEffect::Allow),
            PermRule::new("deploy", "*", PermEffect::Ask),
        ]);
        let secondary = Policy::from_rules(vec![
            PermRule::new("edit", "*.env", PermEffect::Allow),
            PermRule::new("deploy", "staging", PermEffect::Allow),
        ]);
        let fb = base.clone().fallback_to(secondary);
        assert_eq!(fb.evaluate("edit", ".env"), PermEffect::Deny);
        assert_eq!(fb.evaluate("edit", "index.html"), PermEffect::Allow);
        assert_eq!(fb.evaluate("deploy", "staging"), PermEffect::Allow);

        let ov = base.override_with(vec![PermRule::new("deploy", "prod", PermEffect::Deny)]);
        assert_eq!(ov.evaluate("deploy", "prod"), PermEffect::Deny);
        assert_eq!(
            ov.evaluate_all("edit", &["index.html", ".env"]),
            PermEffect::Deny
        );
    }

    #[test]
    fn test_05_reachable_set_abstract_interpretation_soundness() {
        let p = Policy::studio_default()
            .override_with(vec![PermRule::new("edit", "draft/*", PermEffect::Ask)])
            .fallback_to(Policy::from_rules(vec![PermRule::new(
                "edit",
                "draft/safe.md",
                PermEffect::Allow,
            )]));
        for action in ["edit", "deploy", "unknown"] {
            let reach = p.reachable_effects(action);
            for res in [".env", "index.html", "draft/safe.md", "draft/x.md", "prod"] {
                let actual = p.evaluate(action, res);
                assert!(
                    reach.contains(actual),
                    "soundness violated for ({action}, {res}): {actual:?} not in {reach:?}"
                );
            }
        }
    }

    #[test]
    fn test_06_merkle_snapshot_and_two_phase_revert_roundtrip() {
        let mut store = SnapshotStore::new();
        let v1 = BTreeMap::from([
            ("a.html".to_string(), "<h1>V1</h1>".to_string()),
            ("b.css".to_string(), "body{}".to_string()),
        ]);
        let t1 = store.capture(&v1);
        let v2 = BTreeMap::from([
            ("a.html".to_string(), "<h1>V2</h1>".to_string()),
            ("c.txt".to_string(), "extra".to_string()),
        ]);
        let t2 = store.capture(&v2);
        assert_eq!(
            store.changed_files(&t1, &t2),
            vec!["a.html", "b.css", "c.txt"]
        );

        let (staged, restored) = RevertSession::new().stage(&mut store, &v2, &t1).unwrap();
        assert_eq!(restored, v1);
        let un_reverted = staged.clear(&store).unwrap();
        assert_eq!(un_reverted, v2);

        let (staged2, _) = RevertSession::new().stage(&mut store, &v2, &t1).unwrap();
        assert_eq!(staged2.commit(), t1);
    }

    #[test]
    fn test_07_category_model_router_provenance_and_strict_gate() {
        let mut defaults = BTreeMap::new();
        defaults.insert(
            TaskCategory::VisualCraft,
            "anthropic/claude-sonnet-4-6".to_string(),
        );
        let avail = BTreeSet::from([
            "anthropic/claude-sonnet-4-6".to_string(),
            "openai/gpt-5.2".to_string(),
        ]);

        let ok = resolve_model(&ModelRequest {
            category: TaskCategory::VisualCraft,
            override_model: None,
            category_defaults: defaults.clone(),
            fallback_chain: vec!["openai/gpt-5.2".to_string()],
            system_default: Some("openai/gpt-5.2".to_string()),
            gate: ModelGate::ungated(),
            available_models: avail.clone(),
        })
        .unwrap();
        assert_eq!(ok.provenance, Provenance::CategoryDefault);
        assert_eq!(ok.model, "anthropic/claude-sonnet-4-6");

        let blocked = resolve_model(&ModelRequest {
            category: TaskCategory::VisualCraft,
            override_model: Some("anthropic/claude-sonnet-4-6".to_string()),
            category_defaults: defaults,
            fallback_chain: vec!["anthropic/claude-sonnet-4-6".to_string()],
            system_default: Some("openai/gpt-5.2".to_string()),
            gate: ModelGate::strict(&["gpt-5.3-codex"]),
            available_models: avail,
        });
        assert!(matches!(blocked, Err(StudioError::RoutingGateRefused(_))));
    }

    #[test]
    fn test_08_prompt_async_gate_idempotent_coalescing() {
        let mut gate = PromptAsyncGate::new();
        let req = PromptGateRequest {
            session_id: "s1".to_string(),
            source: "hook".to_string(),
            prompt_body: "Ship   Aurora   Landing".to_string(),
            is_continuation: false,
            post_dispatch_hold_ms: 100,
            semantic_dedupe_hold_ms: 500,
        };
        assert!(matches!(
            gate.try_dispatch(req.clone(), 1_000),
            GateDispatchOutcome::Dispatched { token: 1, .. }
        ));
        assert!(matches!(
            gate.try_dispatch(req.clone(), 1_050),
            GateDispatchOutcome::SkippedReserved { .. }
        ));
        let mut diff_ws = req.clone();
        diff_ws.prompt_body = "Ship Aurora Landing".to_string();
        assert!(matches!(
            gate.try_dispatch(diff_ws, 1_200),
            GateDispatchOutcome::SkippedSemanticDedupe { .. }
        ));
        gate.mark_busy("s2");
        let mut s2_req = req;
        s2_req.session_id = "s2".to_string();
        assert_eq!(
            gate.try_dispatch(s2_req, 1_300),
            GateDispatchOutcome::SkippedSessionBusy
        );
    }

    #[test]
    fn test_09_typestate_plan_work_lifecycle_and_guards() {
        let steps = vec![PlanStepItem {
            id: "a".to_string(),
            title: "Build".to_string(),
            category: TaskCategory::Architecture,
            completed: false,
        }];
        let bad = PlanWork::new("bad", steps.clone()).approve_with_momus(MomusReview {
            has_dependency_graph: false,
            has_parallel_waves: true,
            has_qa_criteria: true,
            notes: "missing dag".to_string(),
        });
        assert!(matches!(bad, Err(StudioError::PlanValidation(_))));

        let approved = PlanWork::new("good", steps)
            .approve_with_momus(MomusReview {
                has_dependency_graph: true,
                has_parallel_waves: true,
                has_qa_criteria: true,
                notes: "ok".to_string(),
            })
            .unwrap();
        let mut exec = approved.start_boulder("w1");
        exec.complete_step("a").unwrap();
        let no_gate = exec.clone().finalize(false, 2_000);
        assert!(matches!(no_gate, Err(StudioError::PlanValidation(_))));
        let done = exec.finalize(true, 2_000).unwrap();
        assert_eq!(done.completed_at_ms, Some(2_000));
    }

    #[test]
    fn test_10_boulder_reconcile_and_goal_loop_bounds() {
        let mut b = BoulderState::default();
        b.works.insert(
            "stale".to_string(),
            BoulderWork {
                work_id: "stale".to_string(),
                status: BoulderWorkStatus::Active,
                updated_at_ms: 100,
            },
        );
        b.works.insert(
            "fresh".to_string(),
            BoulderWork {
                work_id: "fresh".to_string(),
                status: BoulderWorkStatus::Active,
                updated_at_ms: 950,
            },
        );
        let paused = b.reconcile_stale_works(1_000, 500);
        assert_eq!(paused, vec!["stale".to_string()]);
        assert_eq!(b.works["stale"].status, BoulderWorkStatus::Paused);
        assert_eq!(b.works["fresh"].status, BoulderWorkStatus::Active);

        let mut g = GoalLoopState::new(3, 2);
        assert_eq!(g.advance_on_idle(false, false), GoalStepOutcome::Continue);
        assert_eq!(
            g.advance_on_idle(false, false),
            GoalStepOutcome::StoppedStagnated
        );
        let mut g2 = GoalLoopState::new(3, 3);
        assert_eq!(g2.advance_on_idle(true, true), GoalStepOutcome::Completed);
    }

    #[test]
    fn test_11_token_schema_4_layer_and_c_allowlist() {
        let mut ts = TokenSet::from_seed("#1677ff", false);
        assert!(ts.validate(None).ok);
        ts.bindings.insert(
            "--rogue-c".to_string(),
            (TokenLayer::CExtension, "#123456".to_string()),
        );
        let rep = ts.validate(None);
        assert!(!rep.ok);
        assert!(rep.errors.iter().any(|e| e.contains("ngoài allowlist")));
    }

    #[test]
    fn test_12_token_var_cycle_dfs_and_undeclared_ref() {
        let mut ts = TokenSet::from_seed("#1677ff", false);
        ts.bindings.get_mut("--fg-2").unwrap().1 = "var(--meta)".to_string();
        ts.bindings.get_mut("--meta").unwrap().1 = "var(--fg-2)".to_string();
        let rep = ts.validate(None);
        assert!(!rep.ok);
        assert!(rep.errors.iter().any(|e| e.contains("chu trình")));

        ts.bindings.get_mut("--meta").unwrap().1 = "var(--missing-var)".to_string();
        let rep2 = ts.validate(None);
        assert!(rep2.errors.iter().any(|e| e.contains("chưa khai báo")));
    }

    #[test]
    fn test_13_token_accent_budget_max_two() {
        let ts = TokenSet::from_seed("#1677ff", false);
        let ok_html = r#"<a style="color:var(--accent)">1</a><b style="color:var(--accent)">2</b>"#;
        assert!(ts.validate(Some(ok_html)).ok);
        assert_eq!(ts.validate(Some(ok_html)).accent_usage_count, 2);

        let bad_html = format!("{ok_html}<span style=\"color:var(--accent)\">3</span>");
        let rep = ts.validate(Some(&bad_html));
        assert!(!rep.ok);
        assert_eq!(rep.accent_usage_count, 3);
    }

    #[test]
    fn test_14_figma_ir_two_pass_auto_layout_and_json() {
        let scene = sample_product_scene();
        let layout = solve_layout(&scene);
        assert_eq!(layout.abs_x, 0);
        assert_eq!(layout.abs_y, 0);
        assert_eq!(layout.children[0].rel_x, 24);
        assert_eq!(layout.children[0].rel_y, 24);
        assert_eq!(
            layout.children[1].abs_y,
            layout.children[0].abs_y + layout.children[0].height + 16
        );
        let ir = emit_figma_ir_json(&layout, &scene);
        assert!(ir.contains("\"version\":1"));
        assert!(ir.contains("\"type\":\"FRAME\""));
    }

    #[test]
    fn test_15_huet_zipper_focus_and_to_root_identity() {
        let scene = sample_product_scene();
        for p in ["root", "path-0", "path-1", "path-2-0", "path-2-1"] {
            let z = NodeZipper::focus_path(Rc::clone(&scene), p).unwrap();
            assert_eq!(z.to_root(), scene);
        }
    }

    #[test]
    fn test_16_huet_zipper_patch_structural_sharing() {
        let scene = sample_product_scene();
        let patched = apply_design_patch(
            &scene,
            &DesignPatch::SetText {
                id: "hero-title".to_string(),
                text: "Aurora v2".to_string(),
            },
        )
        .unwrap();
        assert!(Rc::ptr_eq(&scene.children()[1], &patched.children()[1]));
        assert!(Rc::ptr_eq(&scene.children()[2], &patched.children()[2]));
    }

    #[test]
    fn test_17_huet_zipper_forbids_root_and_last_child_removal() {
        let scene = sample_product_scene();
        assert!(matches!(
            apply_design_patch(
                &scene,
                &DesignPatch::RemoveNode {
                    id: "hero-root".to_string()
                }
            ),
            Err(StudioError::ZipperPatchFailed(_))
        ));
        let single_child_root = Rc::new(DesignNode::Frame {
            id: "r".to_string(),
            name: "r".to_string(),
            dir: FlexDir::Vertical,
            gap: 0,
            padding: 0,
            style: NodeStyle::default(),
            children: vec![Rc::new(DesignNode::Rect {
                id: "only".to_string(),
                width: 10,
                height: 10,
                style: NodeStyle::default(),
            })],
        });
        assert!(matches!(
            apply_design_patch(
                &single_child_root,
                &DesignPatch::RemoveNode {
                    id: "only".to_string()
                }
            ),
            Err(StudioError::ZipperPatchFailed(_))
        ));
    }

    #[test]
    fn test_18_critique_composite_weights_renormalize() {
        let full = BTreeMap::from([
            (PanelistRole::Designer, 1.0),
            (PanelistRole::Critic, 8.0),
            (PanelistRole::Brand, 9.0),
            (PanelistRole::A11y, 9.0),
            (PanelistRole::Copy, 8.0),
        ]);
        let score = compute_composite_score(&full);
        assert!((score - 8.4).abs() < 1e-9);

        let partial = BTreeMap::from([(PanelistRole::Critic, 8.0), (PanelistRole::Brand, 10.0)]);
        let partial_score = compute_composite_score(&partial);
        assert!((partial_score - ((0.4 / 0.6) * 8.0 + (0.2 / 0.6) * 10.0)).abs() < 1e-9);
    }

    #[test]
    fn test_19_critique_btreemap_round_isolation() {
        let mut st = CritiqueJuryState::new(8.0);
        st = reduce_critique_round(
            st,
            "r1",
            2,
            BTreeMap::from([(PanelistRole::Critic, 7.5)]),
            vec!["fix cta".to_string()],
        );
        st = reduce_critique_round(
            st,
            "r1",
            1,
            BTreeMap::from([(PanelistRole::A11y, 9.5)]),
            Vec::new(),
        );
        assert!(!st.rounds[&2].scores.contains_key(&PanelistRole::A11y));
        assert_eq!(st.rounds[&1].scores[&PanelistRole::A11y], 9.5);
    }

    #[test]
    fn test_20_critique_sticky_ship_gate_threshold() {
        let st = CritiqueJuryState::new(8.0);
        let not_shipped = reduce_critique_round(
            st,
            "run",
            1,
            BTreeMap::from([(PanelistRole::Critic, 9.0)]),
            vec!["1 blocker".to_string()],
        );
        assert!(matches!(not_shipped.phase, CritiquePhase::Rejected { .. }));

        let shipped = reduce_critique_round(
            not_shipped,
            "run",
            2,
            BTreeMap::from([(PanelistRole::Critic, 8.0)]),
            Vec::new(),
        );
        assert!(matches!(
            shipped.phase,
            CritiquePhase::Shipped { round: 2, .. }
        ));

        let after_late = reduce_critique_round(
            shipped.clone(),
            "run",
            3,
            BTreeMap::from([(PanelistRole::Critic, 1.0)]),
            vec!["late".to_string()],
        );
        assert_eq!(after_late.phase, shipped.phase);
    }

    #[test]
    fn test_21_hashline_v2_tag_trailing_whitespace_invariance() {
        let a = "line1\nline2\n";
        let b = "line1   \t\r\nline2  \n";
        assert_eq!(compute_file_tag(a), compute_file_tag(b));
        let hdr = format_file_header("index.html", compute_file_tag(a));
        assert!(hdr.starts_with("[index.html#") && hdr.ends_with(']') && hdr.len() == 17);
    }

    #[test]
    fn test_22_hashline_v2_seen_tags_and_stale_tag_rejection() {
        let vfs = BTreeMap::from([("a.txt".to_string(), "one\ntwo\n".to_string())]);
        let tag = compute_file_tag(&vfs["a.txt"]);
        let dsl = format!("[a.txt#{tag}]\nPUT 1.=1\n+ONE");
        let patches = parse_hashline_v2(&dsl).unwrap();

        let empty_seen = BTreeMap::new();
        assert!(matches!(
            apply_hashline_v2(&vfs, &patches, &empty_seen),
            Err(StudioError::HashlineFailed(_))
        ));

        let stale_seen =
            BTreeMap::from([("a.txt".to_string(), SnapshotTag(tag.0.wrapping_add(1)))]);
        assert!(matches!(
            apply_hashline_v2(&vfs, &patches, &stale_seen),
            Err(StudioError::HashlineFailed(_))
        ));
    }

    #[test]
    fn test_23_hashline_v2_cut_put_register_and_bottom_up_multihunk() {
        let vfs = BTreeMap::from([("a.txt".to_string(), "L1\nL2\nL3\nL4\n".to_string())]);
        let tag = compute_file_tag(&vfs["a.txt"]);
        let seen = BTreeMap::from([("a.txt".to_string(), tag)]);
        let dsl =
            format!("[a.txt#{tag}]\nCUT 2.=2 @saved\nPUT 1.=1\n+L1-A\n+L1-B\nPUT 4.=4 @saved");
        let patches = parse_hashline_v2(&dsl).unwrap();
        let next = apply_hashline_v2(&vfs, &patches, &seen).unwrap();
        assert_eq!(next["a.txt"], "L1-A\nL1-B\nL3\nL2\n");
    }

    #[test]
    fn test_24_ttsr_mid_stream_interrupt_and_once_per_rule() {
        let rules = vec![TtsrRule {
            name: "no-lorem".to_string(),
            literal_pattern: "lorem ipsum".to_string(),
            reminder: "Use real copy".to_string(),
            interrupt: true,
        }];
        let mut g = TtsrGuardState::default();
        assert!(feed_ttsr_stream(&mut g, &rules, "Hero ").is_none());
        let hit = feed_ttsr_stream(&mut g, &rules, "lorem ipsum dolor");
        assert_eq!(hit.unwrap().name, "no-lorem");
        assert!(feed_ttsr_stream(&mut g, &rules, "lorem ipsum").is_none());
    }

    #[test]
    fn test_25_ttsr_surgical_discard_preserves_queued_users() {
        let msgs = vec![
            TtsrTranscriptMsg::User {
                id: "u1".to_string(),
                text: "First".to_string(),
                queued_live: false,
            },
            TtsrTranscriptMsg::Assistant {
                id: "a-bad".to_string(),
                text: "bad".to_string(),
                tool_call_ids: vec!["tc1".to_string()],
                aborted_empty: false,
            },
            TtsrTranscriptMsg::ToolResult {
                call_id: "tc1".to_string(),
                output: "orphan".to_string(),
            },
            TtsrTranscriptMsg::Assistant {
                id: "a-empty".to_string(),
                text: String::new(),
                tool_call_ids: Vec::new(),
                aborted_empty: true,
            },
            TtsrTranscriptMsg::User {
                id: "u-live".to_string(),
                text: "Queued user msg".to_string(),
                queued_live: true,
            },
        ];
        let out = ttsr_discard_rollback(
            &msgs,
            1,
            TtsrTranscriptMsg::TtsrInjection {
                rules: vec!["no-lorem".to_string()],
                reminder: "fix".to_string(),
            },
        );
        assert!(
            out.iter()
                .any(|m| matches!(m, TtsrTranscriptMsg::User { id, .. } if id == "u1"))
        );
        assert!(out.iter().any(
            |m| matches!(m, TtsrTranscriptMsg::User { id, queued_live: true, .. } if id == "u-live")
        ));
        assert!(
            !out.iter()
                .any(|m| matches!(m, TtsrTranscriptMsg::ToolResult { .. }))
        );
        assert!(
            !out.iter()
                .any(|m| matches!(m, TtsrTranscriptMsg::Assistant { .. }))
        );
    }

    #[test]
    fn test_26_cow_workspace_overlay_base_immutability_and_tombstone() {
        let base = BTreeMap::from([("a.txt".to_string(), "base".to_string())]);
        let mut ov = WorkspaceOverlay::new(base);
        assert_eq!(ov.read("a.txt"), Some("base"));
        ov.write("a.txt", "modified");
        assert_eq!(ov.read("a.txt"), Some("modified"));
        assert_eq!(ov.base()["a.txt"], "base");
        ov.delete("a.txt");
        assert_eq!(ov.read("a.txt"), None);
        assert_eq!(ov.base()["a.txt"], "base");
    }

    #[test]
    fn test_27_cow_overlay_disjoint_commutativity_and_3way_merge() {
        let base = BTreeMap::from([("shared.txt".to_string(), "L1\nL2\nL3\nL4\n".to_string())]);
        let mut w1 = WorkspaceOverlay::new(base.clone());
        w1.write("shared.txt", "L1-edited\nL2\nL3\nL4\n");
        w1.write("only_a.txt", "A");
        let mut w2 = WorkspaceOverlay::new(base.clone());
        w2.write("shared.txt", "L1\nL2\nL3\nL4-edited\n");
        w2.write("only_b.txt", "B");

        let d1 = w1.into_delta("w1");
        let d2 = w2.into_delta("w2");
        let m12 = merge_workspace_overlays(&base, &[d1.clone(), d2.clone()]);
        let m21 = merge_workspace_overlays(&base, &[d2, d1]);
        assert!(m12.clean);
        assert_eq!(m12, m21);
        assert_eq!(m12.merged["shared.txt"], "L1-edited\nL2\nL3\nL4-edited\n");
    }

    #[test]
    fn test_28_cow_overlay_detects_overlapping_and_delete_conflicts() {
        let base = BTreeMap::from([("f.txt".to_string(), "L1\nL2\nL3\n".to_string())]);
        let mut w1 = WorkspaceOverlay::new(base.clone());
        w1.write("f.txt", "L1\nX\nL3\n");
        let mut w2 = WorkspaceOverlay::new(base.clone());
        w2.write("f.txt", "L1\nY\nL3\n");
        let out = merge_workspace_overlays(&base, &[w1.into_delta("w1"), w2.into_delta("w2")]);
        assert!(!out.clean);
        assert_eq!(out.conflicts.len(), 1);

        let mut wd1 = WorkspaceOverlay::new(base.clone());
        wd1.write("f.txt", "L1\nZ\nL3\n");
        let mut wd2 = WorkspaceOverlay::new(base.clone());
        wd2.delete("f.txt");
        let out_del =
            merge_workspace_overlays(&base, &[wd1.into_delta("w1"), wd2.into_delta("w2")]);
        assert!(!out_del.clean);
    }

    #[test]
    fn test_29_zero_dom_streaming_html_ignores_svg_title_and_scripts() {
        let html = r#"<html><head><svg><title>SVG Icon</title></svg><title>Real Page</title><noscript><p>NoJS</p></noscript><script>const x="<title>Fake</title>";</script></head><body><h1>Main</h1><p>One two three four five six seven eight nine ten eleven twelve</p></body></html>"#;
        let facts = stream_analyze_html("https://aurora.example/", html);
        assert_eq!(facts.title, "Real Page");
        assert_eq!(facts.h1_count, 1);
        assert!(facts.word_count >= 12);
    }

    #[test]
    fn test_30_streaming_html_attr_boundary_and_internal_links() {
        let html = r#"<head><meta data-name="ignored" name="description" content="Exact desc"><link rel="canonical" href="https://aurora.example/"></head><body><a href="/pricing">P</a><a href="https://other.example/">Ext</a></body>"#;
        let facts = stream_analyze_html("https://aurora.example/", html);
        assert_eq!(facts.meta_description, "Exact desc");
        assert_eq!(
            facts.canonical_url.as_deref(),
            Some("https://aurora.example/")
        );
        assert_eq!(
            facts.internal_links,
            BTreeSet::from(["https://aurora.example/pricing".to_string()])
        );
    }

    #[test]
    fn test_31_audit_report_commutative_idempotent_monoid_laws() {
        let f1 = AuditFinding::new(AuditIssueType::MissingTitle, "https://a/", "k1", "m1");
        let f2 = AuditFinding::new(AuditIssueType::MissingH1, "https://a/", "k2", "m2");
        let f3 = AuditFinding::new(AuditIssueType::ThinContent, "https://b/", "k3", "m3");
        let r1 = AuditReport::from_findings([f1.clone(), f2.clone()]);
        let r2 = AuditReport::from_findings([f2, f3]);
        let r3 = AuditReport::from_findings([f1]);

        assert_eq!(AuditReport::empty().combine(&r1), r1);
        assert_eq!(r1.combine(&AuditReport::empty()), r1);
        assert_eq!(r1.combine(&r2).combine(&r3), r1.combine(&r2.combine(&r3)));
        assert_eq!(r1.combine(&r2), r2.combine(&r1));
        assert_eq!(r1.combine(&r1), r1);
    }

    #[test]
    fn test_32_site_graph_redirect_chains_and_headless_cycles() {
        let mk_redir = |u: &str, to: &str| StreamingPageFacts {
            url: u.to_string(),
            title: String::new(),
            meta_description: String::new(),
            h1_count: 0,
            word_count: 0,
            canonical_url: None,
            internal_links: BTreeSet::new(),
            is_indexable: true,
            status_code: 301,
            redirect_target: Some(to.to_string()),
            waf_blocked: false,
            accent_var_count: 0,
        };
        let graph = SiteGraph {
            pages: BTreeMap::from([
                (
                    "https://a/c1".to_string(),
                    mk_redir("https://a/c1", "https://a/c2"),
                ),
                (
                    "https://a/c2".to_string(),
                    mk_redir("https://a/c2", "https://a/end"),
                ),
                (
                    "https://a/x".to_string(),
                    mk_redir("https://a/x", "https://a/y"),
                ),
                (
                    "https://a/y".to_string(),
                    mk_redir("https://a/y", "https://a/x"),
                ),
            ]),
            crawl_complete: true,
            link_graph_complete: true,
        };
        let rep = graph.find_redirect_chains_and_loops();
        assert_eq!(
            rep.findings()
                .iter()
                .filter(|f| f.issue_type == AuditIssueType::RedirectChain)
                .count(),
            1
        );
        assert_eq!(
            rep.findings()
                .iter()
                .filter(|f| f.issue_type == AuditIssueType::RedirectLoop)
                .count(),
            1
        );
    }

    #[test]
    fn test_33_site_graph_broken_links_excludes_waf_403() {
        let home = StreamingPageFacts {
            url: "https://a/".to_string(),
            title: "Home".to_string(),
            meta_description: "Desc".to_string(),
            h1_count: 1,
            word_count: 30,
            canonical_url: Some("https://a/".to_string()),
            internal_links: BTreeSet::from([
                "https://a/404".to_string(),
                "https://a/waf".to_string(),
            ]),
            is_indexable: true,
            status_code: 200,
            redirect_target: None,
            waf_blocked: false,
            accent_var_count: 1,
        };
        let p404 = StreamingPageFacts {
            url: "https://a/404".to_string(),
            status_code: 404,
            waf_blocked: false,
            internal_links: BTreeSet::new(),
            ..home.clone()
        };
        let pwaf = StreamingPageFacts {
            url: "https://a/waf".to_string(),
            status_code: 403,
            waf_blocked: true,
            internal_links: BTreeSet::new(),
            ..home.clone()
        };
        let g = SiteGraph {
            pages: BTreeMap::from([
                ("https://a/".to_string(), home),
                ("https://a/404".to_string(), p404),
                ("https://a/waf".to_string(), pwaf),
            ]),
            crawl_complete: true,
            link_graph_complete: true,
        };
        let broken = g.find_broken_internal_links();
        assert_eq!(broken.findings().len(), 1);
        assert!(
            broken
                .findings()
                .iter()
                .all(|f| f.dedupe_key == "https://a/404")
        );
    }

    #[test]
    fn test_34_site_graph_orphan_pages_gated_on_completeness() {
        let mk_ok = |u: &str| StreamingPageFacts {
            url: u.to_string(),
            title: u.to_string(),
            meta_description: "d".to_string(),
            h1_count: 1,
            word_count: 30,
            canonical_url: Some(u.to_string()),
            internal_links: BTreeSet::new(),
            is_indexable: true,
            status_code: 200,
            redirect_target: None,
            waf_blocked: false,
            accent_var_count: 0,
        };
        let pages = BTreeMap::from([
            ("https://a/".to_string(), mk_ok("https://a/")),
            ("https://a/orphan".to_string(), mk_ok("https://a/orphan")),
        ]);
        let incomplete = SiteGraph {
            pages: pages.clone(),
            crawl_complete: false,
            link_graph_complete: true,
        };
        assert_eq!(
            incomplete.find_orphan_pages("https://a/"),
            AuditReport::empty()
        );
        let complete = SiteGraph {
            pages,
            crawl_complete: true,
            link_graph_complete: true,
        };
        assert_eq!(complete.find_orphan_pages("https://a/").findings().len(), 1);
    }

    #[test]
    fn test_35_geo_nullable_sum_monoid_distinguishes_none_from_zero() {
        assert_eq!(
            NullableSum::empty().combine(&NullableSum(Some(0))),
            NullableSum(Some(0))
        );
        assert_eq!(
            NullableSum(Some(0)).combine(&NullableSum(None)),
            NullableSum(Some(0))
        );
        assert_eq!(
            NullableSum(Some(5)).combine(&NullableSum(Some(7))),
            NullableSum(Some(12))
        );

        let outcomes = vec![GeoBrandOutcome {
            platform: "chatgpt".to_string(),
            brand_mentions: BTreeMap::from([
                ("Aurora".to_string(), Some(15)),
                ("ZeroBrand".to_string(), Some(0)),
            ]),
        }];
        let sov = compute_geo_share_of_voice(&outcomes, "Aurora", &["ZeroBrand", "NoData"]);
        assert_eq!(sov.denominator, 15);
        assert_eq!(sov.per_brand["ZeroBrand"], (Some(0), Some(0.0)));
        assert_eq!(sov.per_brand["NoData"], (None, None));
    }

    #[test]
    fn test_36_seo_geo_pre_ship_gate_blocks_and_passes() {
        let gate = PreShipSeoGeoGate {
            min_health_score: 90,
            max_critical: 0,
            min_sov_pct: 50.0,
        };
        let bad_html = "<html><body><p>tiny</p></body></html>";
        let g_bad = SiteGraph {
            pages: BTreeMap::from([(
                "https://a/".to_string(),
                stream_analyze_html("https://a/", bad_html),
            )]),
            crawl_complete: true,
            link_graph_complete: true,
        };
        let geo_low = compute_geo_share_of_voice(
            &[GeoBrandOutcome {
                platform: "p".to_string(),
                brand_mentions: BTreeMap::from([
                    ("A".to_string(), Some(1)),
                    ("B".to_string(), Some(9)),
                ]),
            }],
            "A",
            &["B"],
        );
        assert!(matches!(
            evaluate_seo_geo_gate(&g_bad, "https://a/", &geo_low, &gate),
            SeoGeoVerdict::Blocked { .. }
        ));

        let good_html = "<html><head><title>A</title><meta name=\"description\" content=\"D\"><link rel=\"canonical\" href=\"https://a/\"></head><body><h1>A</h1><p>one two three four five six seven eight nine ten eleven twelve</p></body></html>";
        let g_ok = SiteGraph {
            pages: BTreeMap::from([(
                "https://a/".to_string(),
                stream_analyze_html("https://a/", good_html),
            )]),
            crawl_complete: true,
            link_graph_complete: true,
        };
        let geo_hi = compute_geo_share_of_voice(
            &[GeoBrandOutcome {
                platform: "p".to_string(),
                brand_mentions: BTreeMap::from([
                    ("A".to_string(), Some(9)),
                    ("B".to_string(), Some(1)),
                ]),
            }],
            "A",
            &["B"],
        );
        assert!(matches!(
            evaluate_seo_geo_gate(&g_ok, "https://a/", &geo_hi, &gate),
            SeoGeoVerdict::Passed {
                health_score: 100,
                ..
            }
        ));
    }

    #[test]
    fn test_37_session_tree_branch_with_summary_and_lca() {
        let t = SessionTree::new("s1")
            .append(
                EntryId("e1".to_string()),
                1,
                SessionPayload::UserPrompt("hi".to_string()),
            )
            .unwrap()
            .append(
                EntryId("e2".to_string()),
                2,
                SessionPayload::AssistantNote("base".to_string()),
            )
            .unwrap()
            .append(
                EntryId("e3".to_string()),
                3,
                SessionPayload::AssistantNote("old".to_string()),
            )
            .unwrap();
        let branched = t
            .branch_with_summary(
                Some(&EntryId("e2".to_string())),
                EntryId("e4".to_string()),
                4,
                "switched".to_string(),
            )
            .unwrap();
        assert_eq!(
            branched.common_ancestor(&EntryId("e3".to_string()), &EntryId("e4".to_string())),
            Some(EntryId("e2".to_string()))
        );
        assert_eq!(branched.active_path().len(), 3);
    }

    #[test]
    fn test_38_session_tree_jsonl_v3_roundtrip() {
        let t = SessionTree::new("rt-120")
            .append(
                EntryId("1".to_string()),
                10,
                SessionPayload::UserPrompt("hi".to_string()),
            )
            .unwrap()
            .append(
                EntryId("2".to_string()),
                20,
                SessionPayload::ToolSummary {
                    tool: "edit".to_string(),
                    detail: "index.html".to_string(),
                },
            )
            .unwrap();
        let jsonl = t.to_jsonl();
        assert!(jsonl.contains("\"version\":3"));
        let decoded = SessionTree::from_jsonl(&jsonl).unwrap();
        assert_eq!(decoded.session_id, t.session_id);
        assert_eq!(decoded.entries(), t.entries());
        assert_eq!(decoded.leaf(), t.leaf());
    }

    #[test]
    fn test_39_dual_queue_steering_preempts_follow_up() {
        let mut q = DualQueueState::default();
        q = step_dual_queue(q, DualQueueInput::FollowUp("later".to_string()));
        q = step_dual_queue(q, DualQueueInput::Steer("urgent".to_string()));
        q = step_dual_queue(q, DualQueueInput::ToolLoopDone);
        assert_eq!(
            q.dispatched_order,
            vec![("steer".to_string(), "urgent".to_string())]
        );
        q = step_dual_queue(q, DualQueueInput::ModelDone);
        assert_eq!(
            q.dispatched_order,
            vec![
                ("steer".to_string(), "urgent".to_string()),
                ("follow_up".to_string(), "later".to_string())
            ]
        );
        q = step_dual_queue(q, DualQueueInput::ModelDone);
        assert_eq!(q.phase, AgentTurnPhase::Idle);
    }

    #[test]
    fn test_40_diff_screen_framebuffer_equivalence_and_zero_change() {
        let prev = vec!["L0".to_string(), "L1".to_string(), "L2".to_string()];
        assert!(diff_screen(&prev, &prev, 0, false).is_empty());

        let cases = vec![
            vec!["L0".to_string(), "L1-edit".to_string(), "L2".to_string()],
            vec![
                "L0".to_string(),
                "L1".to_string(),
                "L2".to_string(),
                "L3".to_string(),
            ],
            vec!["L0".to_string()],
        ];
        for next in cases {
            let ops = diff_screen(&prev, &next, 0, false);
            assert_eq!(apply_term_ops(&prev, &ops), next);
            let ansi = encode_term_ops(&ops);
            assert!(ansi.starts_with("\x1b[?2026h") && ansi.ends_with("\x1b[?2026l"));
        }
    }

    #[test]
    fn test_41_diff_screen_scrollback_protection_and_consecutive_frames() {
        let prev = vec!["top".to_string(), "mid".to_string(), "bot".to_string()];
        let next = vec!["top-chg".to_string(), "mid".to_string(), "bot".to_string()];
        let ops = diff_screen(&prev, &next, 1, false);
        assert!(ops.iter().any(|o| matches!(o, TermOp::FullRedraw(_))));
        assert_eq!(apply_term_ops(&prev, &ops), next);

        let f1 = vec!["a".to_string(), "b".to_string(), "c".to_string()];
        let f2 = vec!["a-x".to_string(), "b".to_string(), "c".to_string()];
        let ops1 = diff_screen(&f1, &f2, 0, false);
        let after1 = apply_term_ops(&f1, &ops1);
        assert_eq!(after1, f2);
        let ops2 = diff_screen(&after1, &f1, 0, false);
        assert_eq!(apply_term_ops(&after1, &ops2), f1);
    }

    #[test]
    fn test_42_kahn_4_phase_studio_kernel_deterministic_order() {
        let mut s = StudioState::initial(100);
        let kernel = build_studio_default_kernel();
        let trace = kernel.run_tick(&mut s, 200);
        assert_eq!(
            trace,
            vec![
                "ingest_events",
                "derive_projection",
                "derive_launch_card",
                "react_tui_frame",
                "persist_merkle"
            ]
        );
    }

    #[test]
    fn test_43_kahn_topo_sort_detects_cycles_and_missing_deps() {
        let cycle = vec![
            TopoNode {
                name: "a",
                after: vec!["b"],
            },
            TopoNode {
                name: "b",
                after: vec!["a"],
            },
        ];
        assert!(matches!(
            kahn_topo_sort(&cycle),
            Err(StudioError::KernelTopoCycle(_))
        ));

        let missing = vec![TopoNode {
            name: "a",
            after: vec!["ghost"],
        }];
        assert!(matches!(
            kahn_topo_sort(&missing),
            Err(StudioError::KernelTopoCycle(_))
        ));
    }

    #[test]
    fn test_44_attempt_seq_stale_reply_guard() {
        let mut guard = AttemptGuard::default();
        let a1 = guard.issue();
        let a2 = guard.issue();
        assert!(a1 < a2);
        assert!(!guard.accept_reply(a1));
        assert!(guard.accept_reply(a2));
        assert_eq!(guard.dropped_stale, vec![1]);
        assert_eq!(guard.accepted_attempts, vec![2]);
    }

    #[test]
    fn test_45_rune_parts_fold_outline_and_budget_guard() {
        let st = StudioState::initial(100);
        let card = build_launch_summary_card(&st);
        let html = fold_outline(&card, &HtmlCardAlgebra);
        assert!(html.starts_with("<div class=\"rp-ui\">") && html.contains("AuroraLaunch"));
        assert!(check_card_budget(&card, 150, 3).is_ok());
        assert!(matches!(
            check_card_budget(&card, 2, 3),
            Err(StudioError::CardBudgetExceeded(_))
        ));
        assert!(matches!(
            check_card_budget(&card, 150, 1),
            Err(StudioError::CardBudgetExceeded(_))
        ));
    }

    #[test]
    fn test_46_step_policy_deny_blocks_env_hashline_edit() {
        let st = StudioState::initial(100);
        let dsl = format!("[.env#{}]\nPUT >$\n+LEAK=1", compute_file_tag(""));
        let (next, effs) = step(
            st,
            StudioEvent::ApplyHashlineEdit {
                timestamp_ms: 110,
                dsl,
            },
        );
        assert!(!next.vfs.contains_key(".env"));
        assert!(
            effs.iter()
                .any(|e| matches!(e, StudioEffect::ActionDeniedByPolicy { .. }))
        );
    }

    #[test]
    fn test_47_step_critique_reject_zipper_fix_then_ship() {
        let st = StudioState::initial(100);
        let (st, _) = step(
            st,
            StudioEvent::SubmitCritiqueRound {
                timestamp_ms: 110,
                run_id: "c1".to_string(),
                round: 1,
                scores: BTreeMap::from([(PanelistRole::Critic, 6.5)]),
                must_fixes: vec!["Improve title".to_string()],
            },
        );
        assert!(matches!(st.critique.phase, CritiquePhase::Rejected { .. }));
        let (st, _) = step(
            st,
            StudioEvent::ApplyDesignZipperPatch {
                timestamp_ms: 120,
                patch: DesignPatch::SetStyle {
                    id: "hero-title".to_string(),
                    color: Some("var(--fg)".to_string()),
                    background: None,
                },
            },
        );
        let (st, effs) = step(
            st,
            StudioEvent::SubmitCritiqueRound {
                timestamp_ms: 130,
                run_id: "c1".to_string(),
                round: 2,
                scores: BTreeMap::from([(PanelistRole::Critic, 8.8)]),
                must_fixes: Vec::new(),
            },
        );
        assert!(
            effs.iter()
                .any(|e| matches!(e, StudioEffect::CritiqueVerdict { shipped: true, .. }))
        );
        assert!(matches!(st.critique.phase, CritiquePhase::Shipped { .. }));
    }

    #[test]
    fn test_48_step_seo_geo_gate_blocks_then_hashline_fixes() {
        let st = StudioState::initial(100);
        let gate = PreShipSeoGeoGate {
            min_health_score: 90,
            max_critical: 0,
            min_sov_pct: 50.0,
        };
        let low_geo = vec![GeoBrandOutcome {
            platform: "p".to_string(),
            brand_mentions: BTreeMap::from([
                ("Aurora".to_string(), Some(1)),
                ("Rival".to_string(), Some(9)),
            ]),
        }];
        let (st, eff1) = step(
            st,
            StudioEvent::RunSeoGeoPreShipGate {
                timestamp_ms: 110,
                extra_pages: BTreeMap::new(),
                geo_outcomes: low_geo,
                target_brand: "Aurora".to_string(),
                competitors: vec!["Rival".to_string()],
                gate,
            },
        );
        assert!(!st.launched);
        assert!(
            eff1.iter()
                .any(|e| matches!(e, StudioEffect::SeoGeoBlocked { .. }))
        );

        let (st, _) = step(
            st,
            StudioEvent::ApplyDesignZipperPatch {
                timestamp_ms: 120,
                patch: DesignPatch::SetText {
                    id: "hero-title".to_string(),
                    text: "Aurora Studio Complete Launch Edition".to_string(),
                },
            },
        );
        let hi_geo = vec![GeoBrandOutcome {
            platform: "p".to_string(),
            brand_mentions: BTreeMap::from([
                ("Aurora".to_string(), Some(9)),
                ("Rival".to_string(), Some(1)),
            ]),
        }];
        let (st, eff2) = step(
            st,
            StudioEvent::RunSeoGeoPreShipGate {
                timestamp_ms: 130,
                extra_pages: BTreeMap::new(),
                geo_outcomes: hi_geo,
                target_brand: "Aurora".to_string(),
                competitors: vec!["Rival".to_string()],
                gate,
            },
        );
        assert!(st.launched);
        assert!(
            eff2.iter()
                .any(|e| matches!(e, StudioEffect::SeoGeoPassed { .. }))
        );
    }

    #[test]
    fn test_49_step_tick_kernel_renders_tui_diff_and_launch_card() {
        let st = StudioState::initial(100);
        let prev = st.screen_lines.clone();
        let (st, effs) = step(
            st,
            StudioEvent::TickKernelAndRender {
                timestamp_ms: 200,
                viewport_top: 0,
            },
        );
        let ops = effs
            .iter()
            .find_map(|e| match e {
                StudioEffect::RenderTuiDiff { ops, .. } => Some(ops.clone()),
                _ => None,
            })
            .unwrap();
        assert_eq!(apply_term_ops(&prev, &ops), st.screen_lines);
        assert!(effs
            .iter()
            .any(|e| matches!(e, StudioEffect::LaunchCardRendered { plain_words, .. } if *plain_words > 0)));
    }

    #[test]
    fn test_50_end_to_end_byte_identical_deterministic_replay() {
        let r1 = MockStudioShell::run_end_to_end().unwrap();
        let r2 = MockStudioShell::run_end_to_end().unwrap();
        assert_eq!(r1.digest_sha256, r2.digest_sha256);
        assert_eq!(r1.final_state.vfs, r2.final_state.vfs);
        assert_eq!(r1.final_state.event_log, r2.final_state.event_log);
        assert_eq!(
            r1.final_state.session_tree.to_jsonl(),
            r2.final_state.session_tree.to_jsonl()
        );
        assert_eq!(
            StudioProjection::replay(&r1.final_state.event_log),
            StudioProjection::replay(&r2.final_state.event_log)
        );
        assert!(r1.plan_completed && r1.critique_shipped && r1.seo_blocked_then_passed);
        assert!(r1.revert_roundtrip_exact && r1.stale_attempt_dropped && r1.tui_equiv_ok);
        assert_eq!(r1.final_health_score, 100);
        assert!((r1.final_sov_pct - 75.0).abs() < 1e-9);
    }
}
