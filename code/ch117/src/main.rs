//! # Chương 117: Xây Dựng Oh-My-Pi Từ Đầu (`mini-omp`)
//!
//! Cài đặt clean-room 100% thuần `std` Rust 2024 (không phụ thuộc ngoài, `#![forbid(unsafe_code)]`,
//! không I/O đĩa/mạng thật, tất định 100% qua `BTreeMap`/`BTreeSet` & đồng hồ ảo) chưng cất
//! tầng mở rộng native Rust & các rào chắn sản xuất của `can1357/oh-my-pi`
//! (`v19.4.6` tại commit `fd4503d9cf0441b001e047d5f5cea82f0f493e33`):
//!
//! - **Bước 1:** Hashline v2 DSL thuần Rust (`[path#4HEX]`, `PUT`/`CUT`/`N*`/`@register`/`REM`/`MV`,
//!   `seen_lines`, `NOOP_HARD_LIMIT = 3`, `Clipboard` giao dịch, `BlockResolver`,
//!   `relocate_lines` Myers/LCS & kiểm tra boundary-echo) — đối chiếu trực diện với Hashline v1 (`ch114`).
//! - **Bước 2:** TTSR 3 tầng (`ConditionTraits`, `StreamMatcher` theo dòng, AST pre-tool,
//!   `judge_rules` ngưỡng `0.7`, scope/`repeat_gap`, `rollback_and_inject` bảo toàn user turn & sống qua compaction).
//! - **Bước 3:** `InternalUrlRouter` & VFS `scheme://` (`conflict://`, `agent://`, `skill://`, `memory://`, `pr://`).
//! - **Bước 4:** Sửa AST hai pha nguyên tử (`ast_edit` preview -> `resolve` / `reject`).
//! - **Bước 5:** Cô lập CoW `WorkspaceOverlay` (trộn 3 chiều & phát hiện xung đột), `Workpool` & `YieldSchema`.
//! - **Bước 6:** `AdvisorWatcher` hai mô hình (tách delta giữ prefix cache, rào chắn rò rỉ bí mật, rollback khi lỗi).
//! - **Bước 7:** `StablePrefix`, `LiveSteeringChannel`, `SpeculativeCoordinator` & `MockOmpHost`.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::fmt;
use std::str::FromStr;

// ============================================================================
// 0. NỀN TẢNG TẤT ĐỊNH: XXH32, FNV-64, VIRTUAL CLOCK, JSON & IN-MEMORY VFS
// ============================================================================

const XXH32_PRIME1: u32 = 0x9E37_79B1;
const XXH32_PRIME2: u32 = 0x85EB_CA77;
const XXH32_PRIME3: u32 = 0xC2B2_AE3D;
const XXH32_PRIME4: u32 = 0x27D4_EB2F;
const XXH32_PRIME5: u32 = 0x1656_67B1;

/// Bộ băm XXH32 dạng streaming thuần `std` (khớp chuẩn XXH32 với seed tùy chọn).
#[derive(Debug, Clone)]
pub struct Xxh32 {
    seed: u32,
    total_len: u64,
    v1: u32,
    v2: u32,
    v3: u32,
    v4: u32,
    mem: [u8; 16],
    mem_len: usize,
}

impl Xxh32 {
    /// Khởi tạo bộ băm XXH32 với `seed`.
    pub const fn new(seed: u32) -> Self {
        Self {
            seed,
            total_len: 0,
            v1: seed.wrapping_add(XXH32_PRIME1).wrapping_add(XXH32_PRIME2),
            v2: seed.wrapping_add(XXH32_PRIME2),
            v3: seed,
            v4: seed.wrapping_sub(XXH32_PRIME1),
            mem: [0; 16],
            mem_len: 0,
        }
    }

    #[inline]
    const fn round(acc: u32, input: u32) -> u32 {
        acc.wrapping_add(input.wrapping_mul(XXH32_PRIME2))
            .rotate_left(13)
            .wrapping_mul(XXH32_PRIME1)
    }

    #[inline]
    fn read_u32_le(slice: &[u8]) -> u32 {
        u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]])
    }

    /// Nạp thêm một lát cắt byte vào bộ băm mà không cấp phát bộ nhớ phụ.
    pub fn update(&mut self, input: &[u8]) {
        if input.is_empty() {
            return;
        }
        self.total_len += input.len() as u64;
        let mut idx = 0;

        if self.mem_len + input.len() < 16 {
            self.mem[self.mem_len..self.mem_len + input.len()].copy_from_slice(input);
            self.mem_len += input.len();
            return;
        }

        if self.mem_len > 0 {
            let fill = 16 - self.mem_len;
            self.mem[self.mem_len..16].copy_from_slice(&input[..fill]);
            let block = self.mem;
            self.v1 = Self::round(self.v1, Self::read_u32_le(&block[0..4]));
            self.v2 = Self::round(self.v2, Self::read_u32_le(&block[4..8]));
            self.v3 = Self::round(self.v3, Self::read_u32_le(&block[8..12]));
            self.v4 = Self::round(self.v4, Self::read_u32_le(&block[12..16]));
            idx += fill;
            self.mem_len = 0;
        }

        while idx + 16 <= input.len() {
            self.v1 = Self::round(self.v1, Self::read_u32_le(&input[idx..idx + 4]));
            self.v2 = Self::round(self.v2, Self::read_u32_le(&input[idx + 4..idx + 8]));
            self.v3 = Self::round(self.v3, Self::read_u32_le(&input[idx + 8..idx + 12]));
            self.v4 = Self::round(self.v4, Self::read_u32_le(&input[idx + 12..idx + 16]));
            idx += 16;
        }

        let rem = input.len() - idx;
        if rem > 0 {
            self.mem[..rem].copy_from_slice(&input[idx..]);
            self.mem_len = rem;
        }
    }

    /// Kết xuất giá trị băm 32-bit cuối cùng.
    pub fn digest(&self) -> u32 {
        let mut h = if self.total_len >= 16 {
            self.v1
                .rotate_left(1)
                .wrapping_add(self.v2.rotate_left(7))
                .wrapping_add(self.v3.rotate_left(12))
                .wrapping_add(self.v4.rotate_left(18))
        } else {
            self.seed.wrapping_add(XXH32_PRIME5)
        };
        h = h.wrapping_add(self.total_len as u32);

        let mut i = 0;
        while i + 4 <= self.mem_len {
            let lane = Self::read_u32_le(&self.mem[i..i + 4]);
            h = h
                .wrapping_add(lane.wrapping_mul(XXH32_PRIME3))
                .rotate_left(17)
                .wrapping_mul(XXH32_PRIME4);
            i += 4;
        }
        while i < self.mem_len {
            h = h
                .wrapping_add((self.mem[i] as u32).wrapping_mul(XXH32_PRIME5))
                .rotate_left(11)
                .wrapping_mul(XXH32_PRIME1);
            i += 1;
        }

        h ^= h >> 15;
        h = h.wrapping_mul(XXH32_PRIME2);
        h ^= h >> 13;
        h = h.wrapping_mul(XXH32_PRIME3);
        h ^ (h >> 16)
    }
}

/// Băm FNV-1a 64-bit tất định dùng cho khóa payload và vân tay nội dung.
pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

/// Đồng hồ ảo tất định thay thế hoàn toàn `SystemTime`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VirtualClock {
    now_ms: u64,
}

impl VirtualClock {
    /// Khởi tạo đồng hồ ảo tại mốc `start_ms`.
    pub const fn new(start_ms: u64) -> Self {
        Self { now_ms: start_ms }
    }

    /// Đọc mốc thời gian hiện tại theo mili-giây.
    pub const fn now_ms(&self) -> u64 {
        self.now_ms
    }

    /// Tiến đồng hồ thêm `delta_ms` mili-giây.
    pub const fn advance(&mut self, delta_ms: u64) -> u64 {
        self.now_ms = self.now_ms.saturating_add(delta_ms);
        self.now_ms
    }
}

/// Giao ước đọc tệp thuần túy không phụ thuộc đĩa thật.
pub trait FileView {
    /// Đọc toàn bộ văn bản UTF-8 theo đường dẫn chuẩn hóa.
    fn read_text(&self, path: &str) -> Option<&str>;
    /// Kiểm tra đường dẫn có tồn tại trong VFS không.
    fn contains(&self, path: &str) -> bool {
        self.read_text(path).is_some()
    }
}

/// Hệ thống tệp ảo trong bộ nhớ dùng `BTreeMap` bảo đảm thứ tự tất định.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InMemoryVfs {
    files: BTreeMap<String, String>,
}

impl InMemoryVfs {
    /// Tạo VFS rỗng.
    pub fn new() -> Self {
        Self::default()
    }

    /// Ghi hoặc tạo mới một tệp trong VFS (chuẩn hóa `\r\n` thành `\n`).
    pub fn write_file(&mut self, path: impl Into<String>, content: impl AsRef<str>) {
        let normalized = content.as_ref().replace("\r\n", "\n");
        self.files.insert(path.into(), normalized);
    }

    /// Đọc nội dung tệp nếu có.
    pub fn get(&self, path: &str) -> Option<&str> {
        self.files.get(path).map(String::as_str)
    }

    /// Xóa một tệp khỏi VFS, trả về nội dung cũ nếu tồn tại.
    pub fn remove_file(&mut self, path: &str) -> Option<String> {
        self.files.remove(path)
    }

    /// Di chuyển / đổi tên một tệp trong VFS.
    pub fn move_file(&mut self, from: &str, to: &str) -> Result<(), String> {
        if from == to {
            return Ok(());
        }
        if self.files.contains_key(to) {
            return Err(format!("đích '{to}' đã tồn tại"));
        }
        let body = self
            .files
            .remove(from)
            .ok_or_else(|| format!("không tìm thấy tệp nguồn '{from}'"))?;
        self.files.insert(to.to_string(), body);
        Ok(())
    }

    /// Trả về bản đồ tệp chỉ đọc (thứ tự từ điển cố định).
    pub fn files(&self) -> &BTreeMap<String, String> {
        &self.files
    }

    /// Tính vân tay 64-bit toàn bộ VFS để kiểm chứng tính tất định khi replay.
    pub fn digest(&self) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for (path, body) in &self.files {
            h ^= fnv1a_64(path.as_bytes());
            h = h.rotate_left(7) ^ fnv1a_64(body.as_bytes());
        }
        h
    }
}

impl FileView for InMemoryVfs {
    fn read_text(&self, path: &str) -> Option<&str> {
        self.get(path)
    }
}

/// Giá trị JSON tối giản, thuần `std`, dùng `BTreeMap` để khóa luôn sắp thứ tự tất định.
#[derive(Debug, Clone, PartialEq)]
pub enum JsonValue {
    /// Giá trị rỗng `null`.
    Null,
    /// Giá trị luận lý.
    Bool(bool),
    /// Số nguyên 64-bit.
    Int(i64),
    /// Số thực dấu phẩy động (bắt buộc hữu hạn khi chuyển sang JSON chính tắc).
    Float(f64),
    /// Chuỗi UTF-8.
    Str(String),
    /// Mảng giá trị JSON.
    Array(Vec<JsonValue>),
    /// Đối tượng JSON với khóa sắp xếp theo thứ tự từ điển.
    Object(BTreeMap<String, JsonValue>),
}

/// Lỗi khi chuẩn hóa JSON chính tắc.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CanonicalJsonError {
    /// Số thực là `NaN` hoặc `Infinity`.
    NonFiniteNumber,
}

impl fmt::Display for CanonicalJsonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NonFiniteNumber => f.write_str("số không hữu hạn không hợp lệ trong JSON"),
        }
    }
}

impl Error for CanonicalJsonError {}

fn write_json_escaped(s: &str, out: &mut String) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// Chuỗi hóa `JsonValue` thành JSON chính tắc (khóa sắp xếp từ điển, từ chối NaN/Inf).
pub fn canonical_json(value: &JsonValue) -> Result<String, CanonicalJsonError> {
    fn write_inner(val: &JsonValue, out: &mut String) -> Result<(), CanonicalJsonError> {
        match val {
            JsonValue::Null => out.push_str("null"),
            JsonValue::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            JsonValue::Int(n) => out.push_str(&n.to_string()),
            JsonValue::Float(x) => {
                if !x.is_finite() {
                    return Err(CanonicalJsonError::NonFiniteNumber);
                }
                let normalized = if *x == 0.0 { 0.0 } else { *x };
                out.push_str(&normalized.to_string());
            }
            JsonValue::Str(s) => write_json_escaped(s, out),
            JsonValue::Array(items) => {
                out.push('[');
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    write_inner(item, out)?;
                }
                out.push(']');
            }
            JsonValue::Object(map) => {
                out.push('{');
                for (i, (k, v)) in map.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    write_json_escaped(k, out);
                    out.push(':');
                    write_inner(v, out)?;
                }
                out.push('}');
            }
        }
        Ok(())
    }
    let mut out = String::new();
    write_inner(value, &mut out)?;
    Ok(out)
}

// ============================================================================
// BƯỚC 1: NATIVE RUST HASHLINE V2 DSL (`crates/edit`)
// ============================================================================
//
// Đối chiếu trực diện với Hashline v1 (Chương 114, `LINE#ID`):
// - Hashline v1 (`ch114`) gắn thẻ 8-bit `LINE#ID` cho TỪNG dòng qua `HASHLINE_DICT`
//   256 từ; dễ đụng độ 8-bit trên các dòng trống liên tiếp, tốn nhiều token để lặp
//   nhãn dòng, không có khái niệm khối cấu trúc, thanh ghi cắt/dán hay phục hồi
//   theo diff.
// - Hashline v2 (`ch117`, port thuần `std` từ `can1357/oh-my-pi/crates/edit`) nâng lên
//   thẻ ảnh chụp 16-bit toàn tệp `[path#4HEX]` bằng streaming `Xxh32`, cú pháp patch
//   `PUT`/`CUT`/`REM`/`MV`, khối cú pháp `N*`, thanh ghi giao dịch `@reg`,
//   provenance `seen_lines`, `NOOP_HARD_LIMIT = 3`, kiểm tra boundary-echo và khôi
//   phục neo cũ an toàn bằng Myers/LCS `relocate_lines`.

/// Giới hạn số lần lặp bản vá không tạo thay đổi trước khi chặn vòng lặp mô hình.
pub const NOOP_HARD_LIMIT: u32 = 3;

/// Thẻ băm nội dung tệp 16-bit (hiển thị 4 ký tự hex viết hoa, ví dụ `A1B2`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SnapshotTag(pub u16);

impl fmt::Display for SnapshotTag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04X}", self.0)
    }
}

impl FromStr for SnapshotTag {
    type Err = ParseError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if s.len() != 4 || !s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'A'..=b'F')) {
            return Err(ParseError::new(
                0,
                format!("thẻ snapshot '{s}' phải gồm đúng 4 chữ số hex viết hoa"),
            ));
        }
        let val = u16::from_str_radix(s, 16)
            .map_err(|_| ParseError::new(0, format!("thẻ snapshot '{s}' không hợp lệ")))?;
        Ok(Self(val))
    }
}

/// Tính thẻ băm `[path#4HEX]` một lượt streaming, bỏ qua `' '`, `'\t'`, `'\r'` cuối mỗi dòng
/// mà không tạo bản sao chuẩn hóa trung gian (`crates/edit/src/store.rs`).
pub fn compute_file_tag(text: &str) -> SnapshotTag {
    let bytes = text.as_bytes();
    let mut hasher = Xxh32::new(0);
    let mut run_start = 0usize;
    let mut line_start = 0usize;
    for segment in text.split_inclusive('\n') {
        let line = segment.strip_suffix('\n').unwrap_or(segment);
        let kept = line.trim_end_matches([' ', '\t', '\r']).len();
        if kept < line.len() {
            hasher.update(&bytes[run_start..line_start + kept]);
            run_start = line_start + line.len();
        }
        line_start += segment.len();
    }
    hasher.update(&bytes[run_start..]);
    SnapshotTag((hasher.digest() & 0xffff) as u16)
}

/// Định dạng tiêu đề phần tệp chuẩn `[path#4HEX]`.
pub fn format_file_header(path: &str, tag: SnapshotTag) -> String {
    format!("[{path}#{tag}]")
}

/// Định vị vị trí chỉnh sửa trong tệp văn bản (đánh số dòng từ 1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Locator {
    /// Thay thế khoảng dòng đóng `[start..=end]` (`N.=M`).
    Range { start: u32, end: u32 },
    /// Khối cú pháp bắt đầu tại dòng `opener` (`N*`).
    Block { opener: u32 },
    /// Chèn vào khe ngay trước dòng `N` (`<N`).
    GapBefore(u32),
    /// Chèn vào khe ngay sau dòng `N` (`>N`).
    GapAfter(u32),
    /// Chèn vào khe ngay sau khối mở tại `N` (`>N*`).
    GapAfterBlock(u32),
    /// Chèn vào cuối tệp (`>$`).
    Eof,
}

/// Một phép toán mức hunk trong DSL Hashline v2.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HashlineOp {
    /// Ghi các dòng thân `+...` vào `target`.
    PutLines { target: Locator, body: Vec<String> },
    /// Dán nội dung từ thanh ghi ẩn danh hoặc thanh ghi đặt tên `@reg`.
    PutRegister {
        target: Locator,
        register: Option<String>,
    },
    /// Cắt vùng chọn vào thanh ghi (ẩn danh hoặc `@reg`) rồi xóa khỏi tệp.
    Cut {
        target: Locator,
        register: Option<String>,
    },
    /// Xóa tệp (`REM`).
    RemoveFile,
    /// Di chuyển / đổi tên tệp (`MV <dest>`).
    MoveFile { dest: String },
}

/// Một phần bản vá cho duy nhất một tệp kèm thẻ ảnh chụp kỳ vọng.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilePatch {
    pub path: String,
    pub expected_tag: SnapshotTag,
    pub hunks: Vec<HashlineOp>,
}

/// Toàn bộ gói bản vá đa tệp đã phân tích từ DSL Hashline v2.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Patch {
    pub files: Vec<FilePatch>,
}

/// Lỗi cú pháp khi phân tích DSL Hashline v2.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub line: usize,
    pub message: String,
}

impl ParseError {
    /// Tạo lỗi phân tích tại dòng `line`.
    pub fn new(line: usize, message: impl Into<String>) -> Self {
        Self {
            line,
            message: message.into(),
        }
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "lỗi cú pháp Hashline tại dòng {}: {}",
            self.line, self.message
        )
    }
}

impl Error for ParseError {}

fn parse_line_num(raw: &str, line_idx: usize) -> Result<u32, ParseError> {
    let n: u32 = raw
        .parse()
        .map_err(|_| ParseError::new(line_idx, format!("số dòng không hợp lệ: '{raw}'")))?;
    if n == 0 {
        return Err(ParseError::new(line_idx, "số dòng phải >= 1"));
    }
    Ok(n)
}

fn validate_register_name(name: &str, line_idx: usize) -> Result<String, ParseError> {
    if name.is_empty()
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
    {
        return Err(ParseError::new(
            line_idx,
            format!("tên thanh ghi '@{name}' chỉ được chứa [A-Za-z0-9_-]"),
        ));
    }
    Ok(name.to_string())
}

fn parse_locator_token(token: &str, line_idx: usize) -> Result<Locator, ParseError> {
    if token == ">$" {
        return Ok(Locator::Eof);
    }
    if let Some(rest) = token.strip_prefix('<') {
        return Ok(Locator::GapBefore(parse_line_num(rest, line_idx)?));
    }
    if let Some(rest) = token.strip_prefix('>') {
        if let Some(num) = rest.strip_suffix('*') {
            return Ok(Locator::GapAfterBlock(parse_line_num(num, line_idx)?));
        }
        return Ok(Locator::GapAfter(parse_line_num(rest, line_idx)?));
    }
    if let Some(num) = token.strip_suffix('*') {
        return Ok(Locator::Block {
            opener: parse_line_num(num, line_idx)?,
        });
    }
    if let Some((a, b)) = token.split_once(".=") {
        let start = parse_line_num(a, line_idx)?;
        let end = parse_line_num(b, line_idx)?;
        if start > end {
            return Err(ParseError::new(
                line_idx,
                format!("khoảng dòng nghịch đảo {start}.={end}"),
            ));
        }
        return Ok(Locator::Range { start, end });
    }
    Err(ParseError::new(
        line_idx,
        format!("định vị không hợp lệ: '{token}'"),
    ))
}

fn parse_file_header(
    line: &str,
    line_idx: usize,
) -> Result<Option<(String, SnapshotTag)>, ParseError> {
    let trimmed = line.trim();
    if !trimmed.starts_with('[') || !trimmed.ends_with(']') {
        return Ok(None);
    }
    let inner = &trimmed[1..trimmed.len() - 1];
    let Some((path, raw_tag)) = inner.rsplit_once('#') else {
        return Err(ParseError::new(
            line_idx,
            "tiêu đề tệp phải có dạng `[path#4HEX]`",
        ));
    };
    if path.is_empty() || path.contains(']') {
        return Err(ParseError::new(line_idx, "đường dẫn tiêu đề không hợp lệ"));
    }
    let tag = SnapshotTag::from_str(raw_tag).map_err(|e| ParseError::new(line_idx, e.message))?;
    Ok(Some((path.to_string(), tag)))
}

/// Phân tích văn bản Hashline v2 DSL thành `Patch` có kiểu chặt chẽ.
pub fn parse_hashline(input: &str) -> Result<Patch, ParseError> {
    let raw_lines: Vec<&str> = input.split('\n').collect();
    let mut files: Vec<FilePatch> = Vec::new();
    let mut cur: Option<FilePatch> = None;
    let mut i = 0usize;

    while i < raw_lines.len() {
        let line_no = i + 1;
        let line = raw_lines[i].strip_suffix('\r').unwrap_or(raw_lines[i]);
        let trimmed = line.trim();

        if trimmed.is_empty() || trimmed == "*** Begin Patch" || trimmed == "*** End Patch" {
            i += 1;
            continue;
        }

        if let Some((path, tag)) = parse_file_header(trimmed, line_no)? {
            if let Some(prev) = cur.take() {
                if prev.hunks.is_empty() {
                    return Err(ParseError::new(
                        line_no,
                        format!("phần tệp '{}' không có hunk nào", prev.path),
                    ));
                }
                files.push(prev);
            }
            cur = Some(FilePatch {
                path,
                expected_tag: tag,
                hunks: Vec::new(),
            });
            i += 1;
            continue;
        }

        let target_file = cur.as_mut().ok_or_else(|| {
            ParseError::new(line_no, "hunk xuất hiện trước tiêu đề `[path#4HEX]`")
        })?;

        if trimmed == "REM" {
            target_file.hunks.push(HashlineOp::RemoveFile);
            i += 1;
            continue;
        }
        if let Some(dest) = trimmed.strip_prefix("MV ") {
            let dest = dest.trim();
            if dest.is_empty() {
                return Err(ParseError::new(line_no, "lệnh MV thiếu đường dẫn đích"));
            }
            target_file.hunks.push(HashlineOp::MoveFile {
                dest: dest.to_string(),
            });
            i += 1;
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("CUT ") {
            let rest = rest.trim();
            let (loc_tok, reg) = match rest.split_once(" @") {
                Some((l, r)) => (l.trim(), Some(validate_register_name(r.trim(), line_no)?)),
                None => (rest, None),
            };
            let target = parse_locator_token(loc_tok, line_no)?;
            match target {
                Locator::Range { .. } | Locator::Block { .. } => {
                    target_file.hunks.push(HashlineOp::Cut {
                        target,
                        register: reg,
                    });
                }
                _ => {
                    return Err(ParseError::new(
                        line_no,
                        "CUT chỉ nhận khoảng `N.=M` hoặc khối `N*`",
                    ));
                }
            }
            i += 1;
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("PUT ") {
            let rest = rest.trim();
            let next_is_body = raw_lines
                .get(i + 1)
                .map(|r| r.strip_suffix('\r').unwrap_or(r))
                .is_some_and(|r| r.starts_with('+'));
            // `PUT <loc>:` luôn nhận thân `+...`; `PUT >$` nhận thân nếu dòng sau bắt đầu bằng `+`,
            // ngược lại trở thành dán thanh ghi ẩn danh vào cuối tệp.
            let has_body_block = rest.ends_with(':') || (rest == ">$" && next_is_body);
            if has_body_block {
                let loc_tok = rest.strip_suffix(':').unwrap_or(rest).trim();
                let target = parse_locator_token(loc_tok, line_no)?;
                i += 1;
                let mut body = Vec::new();
                while i < raw_lines.len() {
                    let row = raw_lines[i].strip_suffix('\r').unwrap_or(raw_lines[i]);
                    if let Some(added) = row.strip_prefix('+') {
                        body.push(added.to_string());
                        i += 1;
                    } else {
                        break;
                    }
                }
                if body.is_empty() {
                    return Err(ParseError::new(
                        line_no,
                        "hunk PUT có thân phải chứa ít nhất một dòng bắt đầu bằng `+`",
                    ));
                }
                target_file
                    .hunks
                    .push(HashlineOp::PutLines { target, body });
                continue;
            }

            // Dạng dán thanh ghi: `PUT <loc> @reg` hoặc `PUT <loc>` (thanh ghi ẩn danh).
            let (loc_tok, reg) = match rest.split_once(" @") {
                Some((l, r)) => (l.trim(), Some(validate_register_name(r.trim(), line_no)?)),
                None => (rest, None),
            };
            let target = parse_locator_token(loc_tok, line_no)?;
            target_file.hunks.push(HashlineOp::PutRegister {
                target,
                register: reg,
            });
            i += 1;
            continue;
        }

        return Err(ParseError::new(
            line_no,
            format!("lệnh Hashline không nhận diện được: '{trimmed}'"),
        ));
    }

    if let Some(last) = cur.take() {
        if last.hunks.is_empty() {
            return Err(ParseError::new(
                raw_lines.len(),
                format!("phần tệp '{}' không có hunk nào", last.path),
            ));
        }
        files.push(last);
    }

    if files.is_empty() {
        return Err(ParseError::new(1, "bản vá không chứa phần tệp nào"));
    }

    Ok(Patch { files })
}

/// Bộ nhớ thanh ghi giao dịch dùng cho `CUT` và `PUT @reg`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Clipboard {
    /// Thanh ghi ẩn danh mới nhất trong một lô.
    pub lines: Option<Vec<String>>,
    /// Các thanh ghi đặt tên `@reg` bảo toàn giữa các lô thành công.
    pub named: BTreeMap<String, Vec<String>>,
    /// Hàng đợi cắt ẩn danh chưa tiêu thụ.
    pub pending_anon_cuts: Option<Vec<String>>,
}

impl Clipboard {
    /// Bắt đầu một lô mới chỉ mang theo các thanh ghi có tên.
    pub fn start_batch(&self) -> Self {
        Self {
            lines: None,
            named: self.named.clone(),
            pending_anon_cuts: None,
        }
    }

    /// Tạo bản sao cô lập cho bước staging (thất bại không làm rò rỉ thanh ghi).
    pub fn fork(&self) -> Self {
        self.clone()
    }

    /// Hợp nhất các thanh ghi từ giao dịch staging đã thành công.
    pub fn commit_from(&mut self, fork: &Self) {
        self.named.extend(fork.named.clone());
        self.lines = fork.lines.clone();
    }
}

/// Khoảng dòng 1-based đóng `[start..=end]` của một khối cú pháp.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockSpan {
    pub start: u32,
    pub end: u32,
}

/// Lỗi phân giải khối cú pháp `N*`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockError {
    pub opener: u32,
    pub message: String,
    pub hint_next_block: Option<u32>,
    pub hint_enclosing: Option<BlockSpan>,
}

impl fmt::Display for BlockError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "không phân giải được khối tại dòng {}: {}",
            self.opener, self.message
        )
    }
}

impl Error for BlockError {}

/// Giao ước thuần túy phân giải neo khối `N*` thành khoảng dòng cụ thể.
pub trait BlockResolver {
    /// Phân giải khối mở tại dòng `opener` (1-indexed).
    fn resolve_block(&self, lines: &[&str], opener: u32) -> Result<BlockSpan, BlockError>;
}

/// Bộ phân giải khối dựa trên dấu ngoặc `{ ... }` (kèm `///` & `#[...]` liền trên) hoặc thụt lề.
#[derive(Debug, Clone, Default)]
pub struct BraceIndentBlockResolver;

impl BraceIndentBlockResolver {
    fn is_attached_prefix(line: &str) -> bool {
        let t = line.trim_start();
        t.starts_with("///") || t.starts_with("//!") || t.starts_with("#[") || t.starts_with('@')
    }

    fn count_braces_outside_quotes(line: &str) -> (i32, i32) {
        let bytes = line.as_bytes();
        let mut opens = 0i32;
        let mut closes = 0i32;
        let mut i = 0;
        let mut in_str = false;
        while i < bytes.len() {
            let b = bytes[i];
            if !in_str && b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
                break;
            }
            if b == b'\\' && in_str {
                i += 2;
                continue;
            }
            if b == b'"' {
                in_str = !in_str;
            } else if !in_str {
                if b == b'{' {
                    opens += 1;
                } else if b == b'}' {
                    closes += 1;
                }
            }
            i += 1;
        }
        (opens, closes)
    }

    fn indent_width(line: &str) -> usize {
        line.bytes()
            .take_while(|b| *b == b' ' || *b == b'\t')
            .count()
    }

    fn is_block_opener_line(line: &str) -> bool {
        let t = line.trim();
        t.contains('{') || (t.ends_with(':') && !t.starts_with('#'))
    }

    fn find_next_block(&self, lines: &[&str], from_line: u32) -> Option<u32> {
        let start_idx = from_line as usize;
        (start_idx..lines.len())
            .find(|&idx| Self::is_block_opener_line(lines[idx]))
            .map(|idx| idx as u32 + 1)
    }

    fn find_enclosing_block(&self, lines: &[&str], target_line: u32) -> Option<BlockSpan> {
        for cand in (1..target_line).rev() {
            if Self::is_block_opener_line(lines[(cand - 1) as usize])
                && let Ok(span) = self.resolve_block(lines, cand)
                && span.start <= target_line
                && target_line <= span.end
            {
                return Some(span);
            }
        }
        None
    }
}

impl BlockResolver for BraceIndentBlockResolver {
    fn resolve_block(&self, lines: &[&str], opener: u32) -> Result<BlockSpan, BlockError> {
        if opener == 0 || (opener as usize) > lines.len() {
            return Err(BlockError {
                opener,
                message: "dòng neo nằm ngoài phạm vi tệp".to_string(),
                hint_next_block: None,
                hint_enclosing: None,
            });
        }
        let opener_idx = (opener - 1) as usize;
        let opener_line = lines[opener_idx];

        let mut start_idx = opener_idx;
        while start_idx > 0 && Self::is_attached_prefix(lines[start_idx - 1]) {
            start_idx -= 1;
        }

        // Nhánh 1: khối ngoặc nhọn `{ ... }`.
        let (o0, c0) = Self::count_braces_outside_quotes(opener_line);
        if o0 > 0 {
            let mut depth = o0 - c0;
            if depth <= 0 {
                return Ok(BlockSpan {
                    start: start_idx as u32 + 1,
                    end: opener,
                });
            }
            for (idx, line) in lines.iter().enumerate().skip(opener_idx + 1) {
                let (o, c) = Self::count_braces_outside_quotes(line);
                depth += o - c;
                if depth <= 0 {
                    return Ok(BlockSpan {
                        start: start_idx as u32 + 1,
                        end: idx as u32 + 1,
                    });
                }
            }
            return Err(BlockError {
                opener,
                message: "không tìm thấy dấu `}` đóng khối".to_string(),
                hint_next_block: None,
                hint_enclosing: None,
            });
        }

        // Nhánh 2: khối theo thụt lề kết thúc bằng `:` (Python / YAML).
        let trimmed = opener_line.trim();
        if trimmed.ends_with(':') && !trimmed.starts_with('#') {
            let base_indent = Self::indent_width(opener_line);
            let mut end_idx = opener_idx;
            for (idx, line) in lines.iter().enumerate().skip(opener_idx + 1) {
                if line.trim().is_empty() {
                    continue;
                }
                if Self::indent_width(line) > base_indent {
                    end_idx = idx;
                } else {
                    break;
                }
            }
            if end_idx > opener_idx {
                return Ok(BlockSpan {
                    start: start_idx as u32 + 1,
                    end: end_idx as u32 + 1,
                });
            }
        }

        Err(BlockError {
            opener,
            message: "dòng không mở khối `{...}` hay khối thụt lề".to_string(),
            hint_next_block: self.find_next_block(lines, opener),
            hint_enclosing: self.find_enclosing_block(lines, opener),
        })
    }
}

/// Kiểm tra cú pháp ngoặc cơ bản (`()`, `[]`, `{}`) có cân bằng sạch sẽ không.
pub fn parses_cleanly(text: &str) -> bool {
    let mut stack = Vec::new();
    for line in text.split('\n') {
        let bytes = line.as_bytes();
        let mut i = 0;
        let mut in_str = false;
        while i < bytes.len() {
            let b = bytes[i];
            if !in_str && b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
                break;
            }
            if b == b'\\' && in_str {
                i += 2;
                continue;
            }
            if b == b'"' {
                in_str = !in_str;
            } else if !in_str {
                match b {
                    b'(' | b'[' | b'{' => stack.push(b),
                    b')' if stack.pop() != Some(b'(') => return false,
                    b']' if stack.pop() != Some(b'[') => return false,
                    b'}' if stack.pop() != Some(b'{') => return false,
                    _ => {}
                }
            }
            i += 1;
        }
    }
    stack.is_empty()
}

/// Một ảnh chụp toàn tệp tại thời điểm mô hình đã đọc tệp.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    pub path: String,
    pub text: String,
    pub tag: SnapshotTag,
    /// Tập các số dòng mô hình đã thực sự nhìn thấy (`None` = toàn bộ tệp).
    pub seen_lines: Option<BTreeSet<u32>>,
}

/// Provenance giữ lại sau khi một phiên bản cũ bị đuổi khỏi bộ nhớ đệm LRU.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetiredProvenance {
    pub path: String,
    pub text_hash: u64,
    pub seen_ranges: Vec<(u32, u32)>,
}

fn compress_seen_ranges(set: &BTreeSet<u32>) -> Vec<(u32, u32)> {
    let mut out: Vec<(u32, u32)> = Vec::new();
    for &line in set {
        if let Some(last) = out.last_mut()
            && line == last.1 + 1
        {
            last.1 = line;
            continue;
        }
        out.push((line, line));
    }
    out
}

/// Kho lưu ảnh chụp phiên bản, provenance `seen_lines`, thanh ghi `Clipboard` và bộ đếm no-op.
#[derive(Debug, Clone)]
pub struct EditSnapshotStore {
    histories: BTreeMap<String, Vec<Snapshot>>,
    retired: VecDeque<RetiredProvenance>,
    clipboard: Clipboard,
    noop: BTreeMap<String, (u64, u32)>,
    max_versions_per_path: usize,
    max_retired: usize,
}

impl Default for EditSnapshotStore {
    fn default() -> Self {
        Self::with_limits(4, 64)
    }
}

impl EditSnapshotStore {
    /// Khởi tạo `EditSnapshotStore` với giới hạn lưu giữ mặc định.
    pub fn new() -> Self {
        Self::default()
    }

    /// Khởi tạo kho với số phiên bản tối đa mỗi tệp và số provenance giữ lại khi evict.
    pub fn with_limits(max_versions_per_path: usize, max_retired: usize) -> Self {
        Self {
            histories: BTreeMap::new(),
            retired: VecDeque::new(),
            clipboard: Clipboard::default(),
            noop: BTreeMap::new(),
            max_versions_per_path: max_versions_per_path.max(1),
            max_retired,
        }
    }

    /// Truy cập thanh ghi `Clipboard` hiện tại.
    pub fn clipboard(&self) -> &Clipboard {
        &self.clipboard
    }

    /// Ghi nhận một lần đọc tệp kèm tập `seen_lines` và trả về `SnapshotTag` 4-hex.
    pub fn record_snapshot(
        &mut self,
        path: impl Into<String>,
        text: impl AsRef<str>,
        seen_lines: Option<BTreeSet<u32>>,
    ) -> SnapshotTag {
        let path = path.into();
        let normalized = text.as_ref().replace("\r\n", "\n");
        let tag = compute_file_tag(&normalized);
        let text_hash = fnv1a_64(normalized.as_bytes());

        // Phục hồi các dòng đã thấy trước đây nếu văn bản khớp một phiên bản từng bị evict.
        let merged_seen = match seen_lines {
            Some(mut set) => {
                for r in &self.retired {
                    if r.path == path && r.text_hash == text_hash {
                        for &(lo, hi) in &r.seen_ranges {
                            for n in lo..=hi {
                                set.insert(n);
                            }
                        }
                    }
                }
                Some(set)
            }
            None => None,
        };

        let versions = self.histories.entry(path.clone()).or_default();
        if let Some(existing) = versions
            .iter_mut()
            .find(|s| s.tag == tag && s.text == normalized)
        {
            match (&mut existing.seen_lines, merged_seen) {
                (Some(cur), Some(add)) => cur.extend(add),
                (Some(_), None) => existing.seen_lines = None,
                (None, _) => {}
            }
            return tag;
        }

        versions.push(Snapshot {
            path: path.clone(),
            text: normalized,
            tag,
            seen_lines: merged_seen,
        });

        while versions.len() > self.max_versions_per_path {
            let evicted = versions.remove(0);
            if let Some(seen) = evicted.seen_lines {
                if self.retired.len() >= self.max_retired && self.max_retired > 0 {
                    self.retired.pop_front();
                }
                if self.max_retired > 0 {
                    self.retired.push_back(RetiredProvenance {
                        path: evicted.path,
                        text_hash: fnv1a_64(evicted.text.as_bytes()),
                        seen_ranges: compress_seen_ranges(&seen),
                    });
                }
            }
        }
        tag
    }

    /// Tìm ảnh chụp khớp cặp `(path, tag)` mới nhất trong kho.
    pub fn find_by_tag(&self, path: &str, tag: SnapshotTag) -> Option<&Snapshot> {
        self.histories
            .get(path)
            .and_then(|vers| vers.iter().rev().find(|s| s.tag == tag))
    }

    /// Ghi nhận hoặc đặt lại bộ đếm no-op theo `(path, payload)`.
    /// Trả `Err(EditError::NoopLimitExceeded)` khi đạt ngưỡng `NOOP_HARD_LIMIT = 3`.
    pub fn record_noop(&mut self, path: &str, payload: &str) -> Result<u32, EditError> {
        let key_hash = fnv1a_64(payload.as_bytes());
        let entry = self.noop.entry(path.to_string()).or_insert((key_hash, 0));
        if entry.0 == key_hash {
            entry.1 += 1;
        } else {
            *entry = (key_hash, 1);
        }
        if entry.1 >= NOOP_HARD_LIMIT {
            return Err(EditError::NoopLimitExceeded {
                path: path.to_string(),
                count: entry.1,
            });
        }
        Ok(entry.1)
    }

    /// Xóa bộ đếm no-op khi có thay đổi thực sự.
    pub fn clear_noop(&mut self, path: &str) {
        self.noop.remove(path);
    }

    /// Cập nhật thanh ghi từ bản sao staging đã cam kết.
    pub fn commit_clipboard(&mut self, fork: &Clipboard) {
        self.clipboard.commit_from(fork);
    }
}

/// Kiểm tra provenance `seen_lines`: từ chối chỉnh sửa chạm vào dòng mô hình chưa từng đọc.
pub fn enforce_seen_lines(snapshot: &Snapshot, anchors: &[u32]) -> Result<(), EditError> {
    let Some(seen) = &snapshot.seen_lines else {
        return Ok(());
    };
    let unseen: Vec<u32> = anchors
        .iter()
        .copied()
        .filter(|line| *line > 0 && !seen.contains(line))
        .collect();
    if !unseen.is_empty() {
        return Err(EditError::UnseenLines {
            path: snapshot.path.clone(),
            lines: unseen,
        });
    }
    Ok(())
}

/// Vị trí một dòng số ở bản `previous` sau khi đối chiếu sang bản `current`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Relocation {
    /// Dòng không bị sửa và dời chính xác sang số dòng mới này.
    Exact(u32),
    /// Dòng nằm trong vùng bị viết lại; đây là ước lượng gần nhất.
    Changed(u32),
    /// Dòng đã bị xóa hoàn toàn không còn nội dung thay thế.
    Removed(u32),
}

/// Một đoạn các dòng không đổi liên tiếp giữa bản cũ và bản mới.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnchangedRun {
    pub old: u32,
    pub new: u32,
    pub count: u32,
}

/// Trích các đoạn không đổi theo thứ tự tăng dần bằng LCS thuần `std` (thu gọn tiền/hậu tố).
pub fn compute_unchanged_runs(previous: &str, current: &str) -> (Vec<UnchangedRun>, u32) {
    let prev_lines: Vec<&str> = if previous.is_empty() {
        Vec::new()
    } else {
        previous.split('\n').collect()
    };
    let curr_lines: Vec<&str> = if current.is_empty() {
        Vec::new()
    } else {
        current.split('\n').collect()
    };
    let n = prev_lines.len();
    let m = curr_lines.len();

    let mut prefix = 0usize;
    while prefix < n && prefix < m && prev_lines[prefix] == curr_lines[prefix] {
        prefix += 1;
    }

    let mut suffix = 0usize;
    while prefix + suffix < n
        && prefix + suffix < m
        && prev_lines[n - 1 - suffix] == curr_lines[m - 1 - suffix]
    {
        suffix += 1;
    }

    let mut runs: Vec<UnchangedRun> = Vec::new();
    if prefix > 0 {
        runs.push(UnchangedRun {
            old: 1,
            new: 1,
            count: prefix as u32,
        });
    }

    let mid_n = n - prefix - suffix;
    let mid_m = m - prefix - suffix;
    if mid_n > 0 && mid_m > 0 {
        // LCS DP trên phần lõi khác biệt ở giữa.
        let mut dp = vec![vec![0usize; mid_m + 1]; mid_n + 1];
        for i in (0..mid_n).rev() {
            for j in (0..mid_m).rev() {
                if prev_lines[prefix + i] == curr_lines[prefix + j] {
                    dp[i][j] = dp[i + 1][j + 1] + 1;
                } else {
                    dp[i][j] = dp[i + 1][j].max(dp[i][j + 1]);
                }
            }
        }
        let mut i = 0usize;
        let mut j = 0usize;
        while i < mid_n && j < mid_m {
            if prev_lines[prefix + i] == curr_lines[prefix + j] {
                let old_line = (prefix + i + 1) as u32;
                let new_line = (prefix + j + 1) as u32;
                if let Some(last) = runs.last_mut()
                    && last.old + last.count == old_line
                    && last.new + last.count == new_line
                {
                    last.count += 1;
                } else {
                    runs.push(UnchangedRun {
                        old: old_line,
                        new: new_line,
                        count: 1,
                    });
                }
                i += 1;
                j += 1;
            } else if dp[i + 1][j] >= dp[i][j + 1] {
                i += 1;
            } else {
                j += 1;
            }
        }
    }

    if suffix > 0 {
        let old_start = (n - suffix + 1) as u32;
        let new_start = (m - suffix + 1) as u32;
        if let Some(last) = runs.last_mut()
            && last.old + last.count == old_start
            && last.new + last.count == new_start
        {
            last.count += suffix as u32;
        } else {
            runs.push(UnchangedRun {
                old: old_start,
                new: new_start,
                count: suffix as u32,
            });
        }
    }

    (runs, m as u32)
}

/// Dời tập các neo dòng từ bản `previous` sang bản `current` (`Exact` / `Changed` / `Removed`).
pub fn relocate_lines(previous: &str, current: &str, lines: &[u32]) -> Vec<Relocation> {
    let (runs, line_count) = compute_unchanged_runs(previous, current);
    let line_count_i = i64::from(line_count);
    lines
        .iter()
        .map(|&line| {
            if line == 0 {
                return Relocation::Exact(0);
            }
            let index = runs.partition_point(|run| run.old + run.count <= line);
            let next = runs.get(index);
            if let Some(run) = next
                && run.old <= line
            {
                return Relocation::Exact(run.new + (line - run.old));
            }
            let above = index.checked_sub(1).map(|i| &runs[i]);
            let nearest = match (above, next) {
                (Some(above_r), Some(below_r))
                    if line - (above_r.old + above_r.count - 1) > below_r.old - line =>
                {
                    below_r
                }
                (Some(r), _) | (None, Some(r)) => r,
                (None, None) => return Relocation::Changed(line),
            };
            let offset = i64::from(nearest.new) - i64::from(nearest.old);
            let lo = above.map_or(1, |r| i64::from(r.new + r.count));
            let hi = next.map_or(line_count_i, |r| i64::from(r.new) - 1);
            let removed = lo > hi;
            let (lo, hi) = if removed { (hi, lo) } else { (lo, hi) };
            let estimate = (i64::from(line) + offset)
                .clamp(lo, hi)
                .clamp(1, line_count_i.max(1));
            let estimate_u32 = u32::try_from(estimate).unwrap_or(u32::MAX);
            if removed {
                Relocation::Removed(estimate_u32)
            } else {
                Relocation::Changed(estimate_u32)
            }
        })
        .collect()
}

/// Kiểm tra hiện tượng boundary-echo: phần thân thay thế `PUT N.=M:` vô tình chép lại
/// dòng đứng ngay trên `N` hoặc ngay dưới `M` nhưng lại bỏ sót các dòng bên trong khoảng.
pub fn check_boundary_echo(
    lines: &[&str],
    start: u32,
    end: u32,
    payload: &[String],
) -> Result<(), EditError> {
    if start == 0 || end < start || (end as usize) > lines.len() || payload.is_empty() {
        return Ok(());
    }
    let range_len = (end - start + 1) as usize;
    let has_content = |s: &str| {
        s.bytes()
            .any(|b| !matches!(b, b' ' | b'\t' | b'\r' | b'\n'))
    };

    // Đếm số dòng đầu của payload lặp lại y nguyên các dòng ngay phía trên `start`.
    let max_above = payload.len().min((start - 1) as usize);
    let mut leading = 0usize;
    for cnt in (1..=max_above).rev() {
        let src_start = (start as usize) - 1 - cnt;
        let cand = &payload[..cnt];
        if cand
            .iter()
            .zip(&lines[src_start..src_start + cnt])
            .all(|(a, b)| a == b)
            && cand.iter().any(|l| has_content(l))
        {
            // Nếu đầu payload trùng ngay chính dòng đầu của khoảng đang thay, đó không phải echo.
            let lands_on_start = cand
                .iter()
                .zip(&lines[(start - 1) as usize..])
                .all(|(a, b)| a == b);
            if !lands_on_start {
                leading = cnt;
            }
            break;
        }
    }

    // Đếm số dòng cuối của payload lặp lại y nguyên các dòng ngay phía dưới `end`.
    let max_below = payload.len().min(lines.len().saturating_sub(end as usize));
    let mut trailing = 0usize;
    for cnt in (1..=max_below).rev() {
        let cand = &payload[payload.len() - cnt..];
        let src = &lines[end as usize..end as usize + cnt];
        if cand.iter().zip(src).all(|(a, b)| a == b) && cand.iter().any(|l| has_content(l)) {
            let lands_on_end = (end as usize) >= cnt
                && cand
                    .iter()
                    .zip(&lines[(end as usize - cnt)..end as usize])
                    .all(|(a, b)| a == b);
            if !lands_on_end {
                trailing = cnt;
            }
            break;
        }
    }

    if (leading > 0 || trailing > 0) && payload.len().saturating_sub(leading + trailing) < range_len
    {
        return Err(EditError::AmbiguousBoundaryEcho {
            start,
            end,
            leading_echo: leading,
            trailing_echo: trailing,
        });
    }
    Ok(())
}

/// Lỗi khi thực thi hoặc staging bản vá Hashline v2.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EditError {
    /// Không tìm thấy tệp đích.
    FileNotFound(String),
    /// Thẻ ảnh chụp `[path#4HEX]` cũ và không tìm thấy ảnh chụp gốc để phục hồi.
    StaleSnapshotMissing {
        path: String,
        expected: SnapshotTag,
        actual: SnapshotTag,
    },
    /// Thẻ ảnh chụp cũ và các dòng neo đã bị sửa/xóa trước đó.
    StaleTargetModified {
        path: String,
        anchor: u32,
        relocation: Relocation,
    },
    /// Chạm vào dòng mô hình chưa từng đọc (`seen_lines`).
    UnseenLines { path: String, lines: Vec<u32> },
    /// Lỗi phân giải khối cú pháp `N*`.
    Block(BlockError),
    /// Thiếu thanh ghi `@reg` hoặc thanh ghi ẩn danh.
    MissingRegister(Option<String>),
    /// Dòng/khoảng vượt quá kích thước tệp hoặc hai hunk chồng lấn lên cùng khoảng dòng.
    InvalidTargetRange { path: String, detail: String },
    /// Thân `PUT` vọng lại dòng biên ngoài khoảng gây mơ hồ.
    AmbiguousBoundaryEcho {
        start: u32,
        end: u32,
        leading_echo: usize,
        trailing_echo: usize,
    },
    /// Mô hình lặp lại bản vá no-op vượt ngưỡng `NOOP_HARD_LIMIT = 3`.
    NoopLimitExceeded { path: String, count: u32 },
    /// Lỗi thực thi thao tác tệp (ví dụ `MV` tới đích đã tồn tại).
    FileOpFailed(String),
}

impl fmt::Display for EditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FileNotFound(p) => write!(f, "không tìm thấy tệp '{p}'"),
            Self::StaleSnapshotMissing {
                path,
                expected,
                actual,
            } => write!(
                f,
                "thẻ snapshot tệp '{path}' không khớp (kỳ vọng #{expected}, thực tế #{actual}) và không có bản lưu để phục hồi"
            ),
            Self::StaleTargetModified {
                path,
                anchor,
                relocation,
            } => write!(
                f,
                "tệp '{path}' đã đổi tại vùng neo dòng {anchor} ({relocation:?}); từ chối ghi đè"
            ),
            Self::UnseenLines { path, lines } => write!(
                f,
                "tệp '{path}' từ chối sửa các dòng chưa từng đọc: {lines:?}"
            ),
            Self::Block(e) => write!(f, "{e}"),
            Self::MissingRegister(Some(r)) => write!(f, "thanh ghi '@{r}' rỗng"),
            Self::MissingRegister(None) => write!(f, "thanh ghi ẩn danh rỗng"),
            Self::InvalidTargetRange { path, detail } => {
                write!(f, "dải dòng không hợp lệ ở '{path}': {detail}")
            }
            Self::AmbiguousBoundaryEcho {
                start,
                end,
                leading_echo,
                trailing_echo,
            } => write!(
                f,
                "phát hiện lặp dòng biên quanh {start}.={end} (trên={leading_echo}, dưới={trailing_echo})"
            ),
            Self::NoopLimitExceeded { path, count } => write!(
                f,
                "chặn vòng lặp no-op lặp lại {count} lần (giới hạn {NOOP_HARD_LIMIT}) trên '{path}'"
            ),
            Self::FileOpFailed(msg) => write!(f, "thao tác tệp thất bại: {msg}"),
        }
    }
}

impl Error for EditError {}

/// Tệp kết quả sau staging (chưa chạm tới VFS/đĩa).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StagedFileOp {
    /// Cập nhật toàn văn mới cho `path`.
    Write {
        path: String,
        new_text: String,
        new_tag: SnapshotTag,
        parses_clean: bool,
    },
    /// Xóa tệp (`REM`).
    Remove { path: String },
    /// Di chuyển / đổi tên tệp (`MV`).
    Move { from: String, to: String },
}

/// Gói thay đổi thuần túy sẵn sàng ghi nguyên tử vào VFS.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StagedPatch {
    pub ops: Vec<StagedFileOp>,
    pub next_clipboard: Clipboard,
    pub warnings: Vec<String>,
    pub is_noop: bool,
}

#[derive(Debug, Clone)]
enum ConcreteOp {
    /// Thay thế nửa mở 0-indexed `[lo..hi)` trong `lines_owned`; `lo == hi` là chèn vào khe.
    Splice {
        lo: usize,
        hi: usize,
        replacement: Vec<String>,
        order: usize,
    },
}

impl ConcreteOp {
    fn sort_key(&self) -> (usize, usize, usize) {
        match self {
            Self::Splice { lo, hi, order, .. } => (*lo, *hi, *order),
        }
    }
}

fn collect_anchors(op: &HashlineOp) -> Vec<u32> {
    let loc_anchors = |loc: &Locator| -> Vec<u32> {
        match loc {
            Locator::Range { start, end } => (*start..=*end).collect(),
            Locator::Block { opener } | Locator::GapAfterBlock(opener) => vec![*opener],
            Locator::GapBefore(n) | Locator::GapAfter(n) => vec![*n],
            Locator::Eof => Vec::new(),
        }
    };
    match op {
        HashlineOp::PutLines { target, .. }
        | HashlineOp::PutRegister { target, .. }
        | HashlineOp::Cut { target, .. } => loc_anchors(target),
        HashlineOp::RemoveFile | HashlineOp::MoveFile { .. } => Vec::new(),
    }
}

fn remap_locator(loc: &Locator, map: &BTreeMap<u32, u32>) -> Locator {
    let m = |n: u32| *map.get(&n).unwrap_or(&n);
    match loc {
        Locator::Range { start, end } => Locator::Range {
            start: m(*start),
            end: m(*end),
        },
        Locator::Block { opener } => Locator::Block { opener: m(*opener) },
        Locator::GapBefore(n) => Locator::GapBefore(m(*n)),
        Locator::GapAfter(n) => Locator::GapAfter(m(*n)),
        Locator::GapAfterBlock(n) => Locator::GapAfterBlock(m(*n)),
        Locator::Eof => Locator::Eof,
    }
}

fn remap_op(op: &HashlineOp, map: &BTreeMap<u32, u32>) -> HashlineOp {
    match op {
        HashlineOp::PutLines { target, body } => HashlineOp::PutLines {
            target: remap_locator(target, map),
            body: body.clone(),
        },
        HashlineOp::PutRegister { target, register } => HashlineOp::PutRegister {
            target: remap_locator(target, map),
            register: register.clone(),
        },
        HashlineOp::Cut { target, register } => HashlineOp::Cut {
            target: remap_locator(target, map),
            register: register.clone(),
        },
        HashlineOp::RemoveFile => HashlineOp::RemoveFile,
        HashlineOp::MoveFile { dest } => HashlineOp::MoveFile { dest: dest.clone() },
    }
}

/// Kiểm tra toàn bộ bản vá trên `FileView` + `EditSnapshotStore` + `BlockResolver`
/// mà không ghi bất kỳ byte nào lên hệ thống tệp.
pub fn stage_patch(
    patch: &Patch,
    fs: &dyn FileView,
    store: &EditSnapshotStore,
    block_resolver: &dyn BlockResolver,
) -> Result<StagedPatch, EditError> {
    let mut work_clipboard = store.clipboard().fork();
    let mut staged_ops = Vec::new();
    let mut warnings = Vec::new();
    let mut all_noop = true;

    for fp in &patch.files {
        let current_text = fs
            .read_text(&fp.path)
            .ok_or_else(|| EditError::FileNotFound(fp.path.clone()))?;
        let current_tag = compute_file_tag(current_text);
        let mut active_hunks = fp.hunks.clone();

        if current_tag != fp.expected_tag {
            let Some(prev_snap) = store.find_by_tag(&fp.path, fp.expected_tag) else {
                return Err(EditError::StaleSnapshotMissing {
                    path: fp.path.clone(),
                    expected: fp.expected_tag,
                    actual: current_tag,
                });
            };
            let mut anchors: Vec<u32> = active_hunks.iter().flat_map(collect_anchors).collect();
            anchors.sort_unstable();
            anchors.dedup();
            if let Some(snap_match) = Some(prev_snap) {
                enforce_seen_lines(snap_match, &anchors)?;
            }
            let relocs = relocate_lines(&prev_snap.text, current_text, &anchors);
            let mut anchor_map = BTreeMap::new();
            for (&orig, reloc) in anchors.iter().zip(relocs.iter()) {
                match *reloc {
                    Relocation::Exact(mapped) => {
                        anchor_map.insert(orig, mapped);
                    }
                    other => {
                        return Err(EditError::StaleTargetModified {
                            path: fp.path.clone(),
                            anchor: orig,
                            relocation: other,
                        });
                    }
                }
            }
            // Kiểm tra lân cận ngữ cảnh cho các dòng trùng lặp để tránh dời nhầm sang dòng khác.
            let prev_lines: Vec<&str> = prev_snap.text.split('\n').collect();
            let curr_lines: Vec<&str> = current_text.split('\n').collect();
            let mut prev_counts: BTreeMap<&str, usize> = BTreeMap::new();
            for &l in &prev_lines {
                *prev_counts.entry(l).or_insert(0) += 1;
            }
            let full_map: BTreeMap<u32, u32> =
                compute_unchanged_runs(&prev_snap.text, current_text)
                    .0
                    .into_iter()
                    .flat_map(|r| (0..r.count).map(move |off| (r.old + off, r.new + off)))
                    .collect();
            for (&orig, &mapped) in &anchor_map {
                let p_line = prev_lines.get((orig - 1) as usize).copied().unwrap_or("");
                let c_line = curr_lines.get((mapped - 1) as usize).copied().unwrap_or("");
                if p_line != c_line {
                    return Err(EditError::StaleTargetModified {
                        path: fp.path.clone(),
                        anchor: orig,
                        relocation: Relocation::Changed(mapped),
                    });
                }
                if prev_counts.get(p_line).copied().unwrap_or(0) > 1 {
                    let offset = i64::from(mapped) - i64::from(orig);
                    let prev_nb_ok = orig > 1
                        && full_map
                            .get(&(orig - 1))
                            .is_some_and(|&m| i64::from(m) == i64::from(orig - 1) + offset);
                    let next_nb_ok = (orig as usize) < prev_lines.len()
                        && full_map
                            .get(&(orig + 1))
                            .is_some_and(|&m| i64::from(m) == i64::from(orig + 1) + offset);
                    if !prev_nb_ok && !next_nb_ok {
                        return Err(EditError::StaleTargetModified {
                            path: fp.path.clone(),
                            anchor: orig,
                            relocation: Relocation::Changed(mapped),
                        });
                    }
                }
            }
            active_hunks = active_hunks
                .iter()
                .map(|op| remap_op(op, &anchor_map))
                .collect();
            warnings.push(format!(
                "phục hồi stale-tag trên '{}' (#{} -> #{}) cho {} neo",
                fp.path,
                fp.expected_tag,
                current_tag,
                anchor_map.len()
            ));
        } else if let Some(snap) = store.find_by_tag(&fp.path, current_tag) {
            let anchors: Vec<u32> = active_hunks.iter().flat_map(collect_anchors).collect();
            enforce_seen_lines(snap, &anchors)?;
        }

        // Xử lý lệnh cấp tệp (`REM` / `MV`) nếu có.
        if active_hunks.len() == 1 {
            match &active_hunks[0] {
                HashlineOp::RemoveFile => {
                    all_noop = false;
                    staged_ops.push(StagedFileOp::Remove {
                        path: fp.path.clone(),
                    });
                    continue;
                }
                HashlineOp::MoveFile { dest } => {
                    if fs.contains(dest) {
                        return Err(EditError::FileOpFailed(format!(
                            "đích di chuyển '{dest}' đã tồn tại"
                        )));
                    }
                    all_noop = false;
                    staged_ops.push(StagedFileOp::Move {
                        from: fp.path.clone(),
                        to: dest.clone(),
                    });
                    continue;
                }
                _ => {}
            }
        }

        let had_trailing_nl = current_text.ends_with('\n');
        let mut lines_owned: Vec<String> = if current_text.is_empty() {
            Vec::new()
        } else {
            let trimmed = current_text.strip_suffix('\n').unwrap_or(current_text);
            trimmed.split('\n').map(str::to_string).collect()
        };
        let line_refs: Vec<&str> = lines_owned.iter().map(String::as_str).collect();
        let line_count = line_refs.len();

        let mut concrete_ops: Vec<ConcreteOp> = Vec::new();
        for (order, hunk) in active_hunks.iter().enumerate() {
            match hunk {
                HashlineOp::RemoveFile | HashlineOp::MoveFile { .. } => {
                    return Err(EditError::InvalidTargetRange {
                        path: fp.path.clone(),
                        detail: "REM/MV không được trộn cùng các hunk sửa dòng".to_string(),
                    });
                }
                HashlineOp::Cut { target, register } => {
                    let (start, end) = match target {
                        Locator::Range { start, end } => (*start as usize, *end as usize),
                        Locator::Block { opener } => {
                            let span = block_resolver
                                .resolve_block(&line_refs, *opener)
                                .map_err(EditError::Block)?;
                            (span.start as usize, span.end as usize)
                        }
                        _ => {
                            return Err(EditError::InvalidTargetRange {
                                path: fp.path.clone(),
                                detail: "CUT chỉ hỗ trợ dải dòng hoặc khối".to_string(),
                            });
                        }
                    };
                    if start == 0 || end > line_count || start > end {
                        return Err(EditError::InvalidTargetRange {
                            path: fp.path.clone(),
                            detail: format!("dải cắt {start}..={end} vượt quá {line_count} dòng"),
                        });
                    }
                    let captured: Vec<String> = lines_owned[start - 1..end].to_vec();
                    match register {
                        Some(reg) => {
                            work_clipboard.named.insert(reg.clone(), captured);
                        }
                        None => {
                            work_clipboard.lines = Some(captured);
                        }
                    }
                    concrete_ops.push(ConcreteOp::Splice {
                        lo: start - 1,
                        hi: end,
                        replacement: Vec::new(),
                        order,
                    });
                }
                HashlineOp::PutLines { target, body } => {
                    concrete_ops.push(lower_put(
                        &fp.path,
                        &line_refs,
                        line_count,
                        target,
                        body.clone(),
                        order,
                        block_resolver,
                    )?);
                }
                HashlineOp::PutRegister { target, register } => {
                    let captured = match register {
                        Some(reg) => work_clipboard
                            .named
                            .get(reg)
                            .cloned()
                            .ok_or_else(|| EditError::MissingRegister(Some(reg.clone())))?,
                        None => work_clipboard
                            .lines
                            .clone()
                            .ok_or(EditError::MissingRegister(None))?,
                    };
                    concrete_ops.push(lower_put(
                        &fp.path,
                        &line_refs,
                        line_count,
                        target,
                        captured,
                        order,
                        block_resolver,
                    )?);
                }
            }
        }

        // Sắp xếp theo nửa mở `[lo..hi)`, kiểm tra chồng lấn đại số, rồi áp từ dưới lên.
        concrete_ops.sort_by_key(ConcreteOp::sort_key);
        let mut prev_nonempty: Option<(usize, usize)> = None;
        for op in &concrete_ops {
            let ConcreteOp::Splice { lo, hi, .. } = *op;
            if let Some((p_lo, p_hi)) = prev_nonempty {
                let conflict = if lo < hi {
                    lo < p_hi
                } else {
                    p_lo < lo && lo < p_hi
                };
                if conflict {
                    return Err(EditError::InvalidTargetRange {
                        path: fp.path.clone(),
                        detail: format!("hai hunk chồng lấn quanh chỉ số dòng {}", lo + 1),
                    });
                }
            }
            if lo < hi {
                prev_nonempty = Some((lo, hi));
            }
        }

        for op in concrete_ops.into_iter().rev() {
            let ConcreteOp::Splice {
                lo,
                hi,
                replacement,
                ..
            } = op;
            let safe_lo = lo.min(lines_owned.len());
            let safe_hi = hi.min(lines_owned.len());
            lines_owned.splice(safe_lo..safe_hi, replacement);
        }

        let mut new_text = lines_owned.join("\n");
        if had_trailing_nl && !lines_owned.is_empty() {
            new_text.push('\n');
        }

        if new_text != current_text {
            all_noop = false;
        }
        let parses_clean = parses_cleanly(&new_text);
        if !parses_clean {
            warnings.push(format!(
                "cảnh báo cú pháp: ngoặc chưa cân bằng sau khi sửa '{}'",
                fp.path
            ));
        }
        let new_tag = compute_file_tag(&new_text);
        staged_ops.push(StagedFileOp::Write {
            path: fp.path.clone(),
            new_text,
            new_tag,
            parses_clean,
        });
    }

    Ok(StagedPatch {
        ops: staged_ops,
        next_clipboard: work_clipboard,
        warnings,
        is_noop: all_noop,
    })
}

fn lower_put(
    path: &str,
    line_refs: &[&str],
    line_count: usize,
    target: &Locator,
    body: Vec<String>,
    order: usize,
    block_resolver: &dyn BlockResolver,
) -> Result<ConcreteOp, EditError> {
    match target {
        Locator::Range { start, end } => {
            if *start == 0 || (*end as usize) > line_count {
                return Err(EditError::InvalidTargetRange {
                    path: path.to_string(),
                    detail: format!("khoảng {start}.={end} vượt quá {line_count} dòng"),
                });
            }
            check_boundary_echo(line_refs, *start, *end, &body)?;
            Ok(ConcreteOp::Splice {
                lo: (*start as usize) - 1,
                hi: *end as usize,
                replacement: body,
                order,
            })
        }
        Locator::Block { opener } => {
            let span = block_resolver
                .resolve_block(line_refs, *opener)
                .map_err(EditError::Block)?;
            check_boundary_echo(line_refs, span.start, span.end, &body)?;
            Ok(ConcreteOp::Splice {
                lo: (span.start as usize) - 1,
                hi: span.end as usize,
                replacement: body,
                order,
            })
        }
        Locator::GapBefore(n) => {
            if *n == 0 || (*n as usize) > line_count {
                return Err(EditError::InvalidTargetRange {
                    path: path.to_string(),
                    detail: format!("khe trước dòng {n} vượt quá {line_count} dòng"),
                });
            }
            let idx = (*n as usize) - 1;
            Ok(ConcreteOp::Splice {
                lo: idx,
                hi: idx,
                replacement: body,
                order,
            })
        }
        Locator::GapAfter(n) => {
            if *n == 0 || (*n as usize) > line_count {
                return Err(EditError::InvalidTargetRange {
                    path: path.to_string(),
                    detail: format!("khe sau dòng {n} vượt quá {line_count} dòng"),
                });
            }
            let idx = *n as usize;
            Ok(ConcreteOp::Splice {
                lo: idx,
                hi: idx,
                replacement: body,
                order,
            })
        }
        Locator::GapAfterBlock(n) => {
            let span = block_resolver
                .resolve_block(line_refs, *n)
                .map_err(EditError::Block)?;
            let idx = span.end as usize;
            Ok(ConcreteOp::Splice {
                lo: idx,
                hi: idx,
                replacement: body,
                order,
            })
        }
        Locator::Eof => Ok(ConcreteOp::Splice {
            lo: line_count,
            hi: line_count,
            replacement: body,
            order,
        }),
    }
}

/// Ghi nguyên tử toàn bộ `StagedPatch` vào `InMemoryVfs` và cập nhật `EditSnapshotStore`.
pub fn commit_staged_patch(
    vfs: &mut InMemoryVfs,
    store: &mut EditSnapshotStore,
    raw_patch: &str,
    staged: StagedPatch,
) -> Result<(), EditError> {
    if staged.is_noop {
        for op in &staged.ops {
            if let StagedFileOp::Write { path, .. } = op {
                store.record_noop(path, raw_patch)?;
            }
        }
        return Ok(());
    }
    for op in staged.ops {
        match op {
            StagedFileOp::Write { path, new_text, .. } => {
                store.clear_noop(&path);
                vfs.write_file(&path, &new_text);
                store.record_snapshot(path, &new_text, None);
            }
            StagedFileOp::Remove { path } => {
                store.clear_noop(&path);
                vfs.remove_file(&path);
            }
            StagedFileOp::Move { from, to } => {
                store.clear_noop(&from);
                vfs.move_file(&from, &to).map_err(EditError::FileOpFailed)?;
                if let Some(body) = vfs.get(&to) {
                    let body_owned = body.to_string();
                    store.record_snapshot(to, &body_owned, None);
                }
            }
        }
    }
    store.commit_clipboard(&staged.next_clipboard);
    Ok(())
}

// ============================================================================
// BƯỚC 2: TTSR 3 TẦNG — TIME-TRAVELING STREAM RULES & PHẪU THUẬT ROLLBACK
// ============================================================================

/// Ngưỡng xác suất mặc định cho quy tắc tầng 3 có người chấm (`JUDGED_RULE_THRESHOLD`).
pub const JUDGED_RULE_THRESHOLD: f64 = 0.7;
/// Khoảng nghỉ lặp mặc định giữa hai lần tiêm cùng một quy tắc (`repeatGap`).
pub const DEFAULT_REPEAT_GAP: u32 = 10;
/// Mức tăng trưởng hình học trước khi quét lại toàn bộ vùng đệm cho mẫu liên dòng.
pub const FULL_RESCAN_GROWTH: f64 = 0.25;
/// Luôn quét toàn bộ nếu vùng đệm nhỏ hơn ngưỡng byte này.
pub const FULL_RESCAN_ALWAYS_BELOW: usize = 4096;

/// Thuộc tính tĩnh của một điều kiện TTSR cho phép tối ưu hóa bộ khớp dòng chảy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConditionTraits {
    /// An toàn khi chỉ xét hậu tố bắt đầu từ đầu một dòng (`^` đầu văn bản / lookbehind = false).
    pub slice_safe: bool,
    /// Mọi khớp đều nằm gọn trong một dòng duy nhất (không chứa `\n`, `\s`, `\W`, `\D`, `(?s)`).
    pub line_local: bool,
    /// Thêm ký tự về cuối không bao giờ hủy kết quả đã khớp (không có `$`, `\b`, `\B`, `(?!`).
    pub monotonic: bool,
}

/// Phân tích tĩnh một chuỗi mẫu biểu thức để suy ra `ConditionTraits` (`analyzeCondition`).
pub fn analyze_condition(pattern: &str) -> ConditionTraits {
    if pattern.is_empty() || pattern.contains("(?<") || pattern.contains("\\A") {
        return ConditionTraits {
            slice_safe: false,
            line_local: false,
            monotonic: false,
        };
    }

    let bytes = pattern.as_bytes();
    let mut slice_safe = !pattern.contains("(?s)");
    let mut line_local = slice_safe;
    let mut monotonic = !pattern.contains("(?!");

    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'\\' && i + 1 < bytes.len() {
            let next = bytes[i + 1];
            match next {
                b'n' | b'r' | b's' | b'W' | b'D' => {
                    line_local = false;
                }
                b'b' | b'B' | b'z' | b'Z' => {
                    monotonic = false;
                }
                _ => {}
            }
            i += 2;
            continue;
        }
        if b == b'^' && i == 0 && !pattern.starts_with("(?m)") {
            slice_safe = false;
            line_local = false;
        }
        if b == b'$' {
            monotonic = false;
        }
        i += 1;
    }

    ConditionTraits {
        slice_safe,
        line_local,
        monotonic,
    }
}

/// Nguồn phát sinh chunk dòng chảy được kiểm tra.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamSource {
    Text,
    Thinking,
    Tool {
        name: String,
        file_path: Option<String>,
    },
}

/// Phạm vi áp dụng của một luật TTSR (`export/ttsr-scope.ts`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RuleScope {
    /// Kiểm tra trên luồng văn bản trả lời.
    Text,
    /// Kiểm tra trên luồng suy luận `thinking`.
    Thinking,
    /// Kiểm tra đối với lệnh gọi công cụ (có thể lọc tên công cụ & hậu tố đường dẫn).
    Tool {
        tool_name: Option<String>,
        path_suffix: Option<String>,
    },
}

impl RuleScope {
    /// Kiểm tra luật có áp dụng cho ngữ cảnh dòng chảy `ctx` hay không.
    pub fn matches(&self, ctx: &TtsrMatchContext) -> bool {
        match (self, &ctx.source) {
            (Self::Text, StreamSource::Text) => true,
            (Self::Thinking, StreamSource::Thinking) => true,
            (
                Self::Tool {
                    tool_name,
                    path_suffix,
                },
                StreamSource::Tool { name, file_path },
            ) => {
                let name_ok = tool_name.as_ref().is_none_or(|t| t == name);
                let path_ok = path_suffix.as_ref().is_none_or(|suf| {
                    file_path
                        .as_ref()
                        .is_some_and(|p| p.ends_with(suf.as_str()))
                });
                name_ok && path_ok
            }
            _ => false,
        }
    }
}

/// Ngữ cảnh dòng chảy gắn cho mỗi chunk đi qua TTSR.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TtsrMatchContext {
    pub stream_key: String,
    pub source: StreamSource,
}

/// Chế độ xử lý lịch sử khi ngắt giữa dòng (`discard` vs `keep`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContextMode {
    Discard,
    Keep,
}

/// Chính sách lặp lại nhắc luật (`once` hoặc khoảng nghỉ theo số lượt).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepeatPolicy {
    Once,
    CooldownTurns(u32),
}

/// Ba tầng luật TTSR trong Oh-My-Pi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TtsrRuleKind {
    /// Tầng 1: Mẫu chuỗi/ký tự tuyến tính đánh giá trực tiếp trên luồng delta.
    StreamPattern {
        literal_or_prefix: String,
        traits: ConditionTraits,
    },
    /// Tầng 2: Mẫu cấu trúc AST đánh giá một lần sau khi chốt tham số `edit`/`write`.
    AstPattern { pattern: String },
    /// Tầng 3: Luật phán quyết câu hỏi bất đồng bộ theo lô sau khi kết thúc thông điệp.
    Judged {
        question: String,
        prefilter_keyword: Option<String>,
    },
}

/// Một định nghĩa luật TTSR hoàn chỉnh.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TtsrRule {
    pub name: String,
    pub scope: RuleScope,
    pub kind: TtsrRuleKind,
    pub interrupt: bool,
    pub repeat: RepeatPolicy,
    pub reminder: String,
}

/// Bản ghi một lần khớp luật TTSR.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleMatch {
    pub rule_name: String,
    pub reminder: String,
    pub excerpt: String,
    pub tier: u8,
}

/// Kết quả quyết định của TTSR sau mỗi delta hoặc kiểm tra kết thúc.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TtsrDecision {
    /// Không phát hiện vi phạm.
    Allow,
    /// Vi phạm không ngắt (hoặc tầng 3), gửi cảnh báo sau khi lượt xong.
    DeferNotice(Vec<RuleMatch>),
    /// Vi phạm luật ngắt: dừng luồng, quay ngược thời gian và tiêm lời nhắc.
    InterruptAndRollback {
        rules: Vec<RuleMatch>,
        excerpt: String,
    },
}

/// Trạng thái vùng đệm cho một `stream_key`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StreamBufferState {
    pub buffer: String,
    pub settled_line_end: usize,
    pub last_rescan_len: usize,
    pub full_rescan_count: u32,
    pub line_local_scans: u32,
}

/// Trạng thái bền vững của `TtsrManager` (theo dõi cả lịch sử tiêm sống qua compaction).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TtsrState {
    pub context_mode: ContextMode,
    pub current_turn: u32,
    pub last_injected_turn: BTreeMap<String, u32>,
    pub streams: BTreeMap<String, StreamBufferState>,
    pub compaction_surviving_records: Vec<TtsrInjectionRecord>,
}

impl Default for TtsrState {
    fn default() -> Self {
        Self::new(ContextMode::Discard)
    }
}

impl TtsrState {
    /// Tạo trạng thái TTSR mới.
    pub fn new(context_mode: ContextMode) -> Self {
        Self {
            context_mode,
            current_turn: 0,
            last_injected_turn: BTreeMap::new(),
            streams: BTreeMap::new(),
            compaction_surviving_records: Vec::new(),
        }
    }

    /// Kiểm tra xem luật `rule` có được phép kích hoạt ở lượt hiện tại không.
    pub fn is_rule_eligible(&self, rule: &TtsrRule) -> bool {
        let Some(&last_turn) = self.last_injected_turn.get(&rule.name) else {
            return true;
        };
        match rule.repeat {
            RepeatPolicy::Once => false,
            RepeatPolicy::CooldownTurns(gap) => self.current_turn.saturating_sub(last_turn) >= gap,
        }
    }

    /// Đánh dấu các luật vừa tiêm ở lượt `retry_turn` và lưu bản ghi sống qua compaction.
    pub fn record_injection(&mut self, rule_names: Vec<String>, retry_turn: u32) {
        for name in &rule_names {
            self.last_injected_turn.insert(name.clone(), retry_turn);
        }
        self.compaction_surviving_records.push(TtsrInjectionRecord {
            rule_names,
            turn: retry_turn,
        });
    }
}

/// Bản ghi tiêm luật lưu trong nhật ký phiên để tồn tại sau khi compaction nén ngữ cảnh.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TtsrInjectionRecord {
    pub rule_names: Vec<String>,
    pub turn: u32,
}

fn find_literal_in_haystack(haystack: &str, needle: &str) -> Option<String> {
    if needle.is_empty() {
        return None;
    }
    if let Some(pos) = haystack.find(needle) {
        let line_start = haystack[..pos].rfind('\n').map_or(0, |p| p + 1);
        let line_end = haystack[pos..]
            .find('\n')
            .map_or(haystack.len(), |p| pos + p);
        return Some(haystack[line_start..line_end].to_string());
    }
    None
}

/// Tầng 1 TTSR: nạp delta mới vào bộ đệm theo `stream_key`, tối ưu cho luật `line_local`
/// và kiểm tra lại theo tốc độ tăng trưởng hình học cho luật liên dòng (`feed_ttsr_delta`).
pub fn feed_ttsr_delta(
    mut state: TtsrState,
    rules: &[TtsrRule],
    ctx: &TtsrMatchContext,
    delta: &str,
    is_final: bool,
) -> (TtsrState, TtsrDecision) {
    let mut entry = state.streams.remove(&ctx.stream_key).unwrap_or_default();
    entry.buffer.push_str(delta);

    let need_rescan = is_final
        || entry.buffer.len() < FULL_RESCAN_ALWAYS_BELOW
        || ((entry.buffer.len() - entry.last_rescan_len) as f64)
            >= (entry.last_rescan_len.max(1) as f64) * FULL_RESCAN_GROWTH;

    let mut interrupt_matches = Vec::new();
    let mut deferred_matches = Vec::new();

    for rule in rules {
        if !rule.scope.matches(ctx) || !state.is_rule_eligible(rule) {
            continue;
        }
        let TtsrRuleKind::StreamPattern {
            literal_or_prefix,
            traits,
        } = &rule.kind
        else {
            continue;
        };

        let excerpt_opt = if traits.line_local {
            entry.line_local_scans += 1;
            let active_slice = &entry.buffer[entry.settled_line_end..];
            if traits.monotonic || is_final {
                find_literal_in_haystack(active_slice, literal_or_prefix)
            } else {
                None
            }
        } else if need_rescan {
            entry.full_rescan_count += 1;
            find_literal_in_haystack(&entry.buffer, literal_or_prefix)
        } else {
            None
        };

        if let Some(excerpt) = excerpt_opt {
            let m = RuleMatch {
                rule_name: rule.name.clone(),
                reminder: rule.reminder.clone(),
                excerpt,
                tier: 1,
            };
            if rule.interrupt {
                interrupt_matches.push(m);
            } else {
                deferred_matches.push(m);
            }
        }
    }

    if need_rescan {
        entry.last_rescan_len = entry.buffer.len();
    }
    if let Some(last_nl) = entry.buffer.rfind('\n') {
        entry.settled_line_end = last_nl + 1;
    }

    let decision = if !interrupt_matches.is_empty() {
        let excerpt = interrupt_matches[0].excerpt.clone();
        TtsrDecision::InterruptAndRollback {
            rules: interrupt_matches,
            excerpt,
        }
    } else if !deferred_matches.is_empty() && is_final {
        TtsrDecision::DeferNotice(deferred_matches)
    } else {
        TtsrDecision::Allow
    };

    state.streams.insert(ctx.stream_key.clone(), entry);
    (state, decision)
}

/// Khớp mẫu AST đơn giản với placeholder `$X` hoặc `$$$` trên một đoạn mã đã hoàn tất.
pub fn match_ast_pattern(pattern: &str, code: &str) -> Option<String> {
    if let Some((before, after)) = pattern.split_once("$X") {
        if let Some(start) = code.find(before) {
            let tail = &code[start + before.len()..];
            if after.is_empty() {
                return Some(code[start..].lines().next().unwrap_or("").to_string());
            }
            if let Some(end_rel) = tail.find(after) {
                let matched_len = before.len() + end_rel + after.len();
                return Some(code[start..start + matched_len].to_string());
            }
        }
        None
    } else if let Some(prefix) = pattern.strip_suffix("$$$") {
        find_literal_in_haystack(code, prefix.trim())
    } else {
        find_literal_in_haystack(code, pattern)
    }
}

/// Tầng 2 TTSR: đánh giá luật AST một lần tại `before_tool_call` (tránh parse lại mỗi delta).
pub fn check_ast_tool_call(
    state: &TtsrState,
    rules: &[TtsrRule],
    tool_name: &str,
    file_path: &str,
    code_digest: &str,
) -> TtsrDecision {
    let ctx = TtsrMatchContext {
        stream_key: format!("ast:{tool_name}:{file_path}"),
        source: StreamSource::Tool {
            name: tool_name.to_string(),
            file_path: Some(file_path.to_string()),
        },
    };
    let mut interrupt_matches = Vec::new();
    let mut deferred_matches = Vec::new();

    for rule in rules {
        if !rule.scope.matches(&ctx) || !state.is_rule_eligible(rule) {
            continue;
        }
        if let TtsrRuleKind::AstPattern { pattern } = &rule.kind
            && let Some(excerpt) = match_ast_pattern(pattern, code_digest)
        {
            let m = RuleMatch {
                rule_name: rule.name.clone(),
                reminder: rule.reminder.clone(),
                excerpt,
                tier: 2,
            };
            if rule.interrupt {
                interrupt_matches.push(m);
            } else {
                deferred_matches.push(m);
            }
        }
    }

    if !interrupt_matches.is_empty() {
        let excerpt = interrupt_matches[0].excerpt.clone();
        TtsrDecision::InterruptAndRollback {
            rules: interrupt_matches,
            excerpt,
        }
    } else if !deferred_matches.is_empty() {
        TtsrDecision::DeferNotice(deferred_matches)
    } else {
        TtsrDecision::Allow
    }
}

/// Giao ước mô phỏng mô hình phán quyết tầng 3 (`noul` classifier).
pub trait TtsrJudge {
    /// Trả về điểm xác suất `[0.0..=1.0]` theo khóa câu hỏi `q0`, `q1`, ...
    fn evaluate_batch(
        &self,
        subject: &str,
        content: &str,
        questions: &BTreeMap<String, String>,
    ) -> Result<BTreeMap<String, f64>, String>;
}

/// Tầng 3 TTSR: gộp mọi câu hỏi hợp lệ vào một lệnh gọi `judge` duy nhất và lọc theo ngưỡng `0.7`.
pub fn judge_rules(
    state: &TtsrState,
    rules: &[TtsrRule],
    judge: &dyn TtsrJudge,
    subject: &str,
    content: &str,
) -> Result<TtsrDecision, String> {
    let mut candidates: Vec<&TtsrRule> = Vec::new();
    let mut questions: BTreeMap<String, String> = BTreeMap::new();

    for rule in rules {
        if !state.is_rule_eligible(rule) {
            continue;
        }
        if let TtsrRuleKind::Judged {
            question,
            prefilter_keyword,
        } = &rule.kind
        {
            if let Some(kw) = prefilter_keyword
                && !content.contains(kw.as_str())
            {
                continue;
            }
            let key = format!("q{}", candidates.len());
            questions.insert(key, question.clone());
            candidates.push(rule);
        }
    }

    if candidates.is_empty() {
        return Ok(TtsrDecision::Allow);
    }

    let scores = judge.evaluate_batch(subject, content, &questions)?;
    let mut notices = Vec::new();
    for (idx, rule) in candidates.iter().enumerate() {
        let key = format!("q{idx}");
        let score = scores.get(&key).copied().unwrap_or(0.0);
        if score >= JUDGED_RULE_THRESHOLD {
            notices.push(RuleMatch {
                rule_name: rule.name.clone(),
                reminder: rule.reminder.clone(),
                excerpt: format!("{subject} (score={score:.2})"),
                tier: 3,
            });
        }
    }

    if notices.is_empty() {
        Ok(TtsrDecision::Allow)
    } else {
        Ok(TtsrDecision::DeferNotice(notices))
    }
}

/// Thông số một lệnh gọi công cụ gắn trong thông điệp trợ lý.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolCallSpec {
    pub id: String,
    pub name: String,
    pub args: JsonValue,
}

/// Thông điệp hội thoại thống nhất dùng cho TTSR rollback, Advisor và LiveSteering.
#[derive(Debug, Clone, PartialEq)]
pub enum TranscriptMsg {
    /// Thông điệp từ người dùng (có thể được đẩy vào hàng đợi giữa lúc model chạy).
    User {
        id: String,
        content: String,
        queued_live: bool,
    },
    /// Lượt trả lời từ mô hình trợ lý.
    Assistant {
        id: String,
        text: String,
        tool_calls: Vec<ToolCallSpec>,
        aborted_empty: bool,
    },
    /// Kết quả thực thi công cụ gắn với `tool_call_id`.
    ToolResult {
        tool_call_id: String,
        tool_name: String,
        output: String,
        is_error: bool,
    },
    /// Ngữ cảnh nội bộ do hook chèn sau kết quả công cụ.
    DeveloperNotice {
        attribution: String,
        content: String,
    },
    /// Thông điệp tùy chỉnh (ví dụ `ttsr-injection`).
    Custom {
        custom_type: String,
        content: String,
        rules: Vec<String>,
    },
}

/// Bộ kết hợp hoàn tác phẫu thuật (`ttsr-coordinator.ts:831-879`):
/// xóa CHỈ lượt trợ lý bị ngắt tại `interrupted_assistant_idx`, toàn bộ `ToolResult`
/// thuộc về các `tool_calls` của nó (ngăn HTTP 400 orphan), `DeveloperNotice` gắn
/// `attribution == "agent"` ngay liền sau, và mọi lượt `Assistant` rỗng bị abort về sau —
/// đồng thời **bảo toàn nguyên vẹn** các lượt `User` đang chờ trong hàng đợi!
pub fn rollback_and_inject(
    messages: &[TranscriptMsg],
    interrupted_assistant_idx: usize,
    injection: TranscriptMsg,
) -> Vec<TranscriptMsg> {
    let mut dropped_call_ids: BTreeSet<String> = BTreeSet::new();
    if let Some(TranscriptMsg::Assistant { tool_calls, .. }) =
        messages.get(interrupted_assistant_idx)
    {
        for tc in tool_calls {
            dropped_call_ids.insert(tc.id.clone());
        }
    }

    let mut out = Vec::with_capacity(messages.len() + 1);
    let mut follows_dropped_result = false;

    for (idx, msg) in messages.iter().enumerate() {
        if idx == interrupted_assistant_idx {
            follows_dropped_result = false;
            continue;
        }
        match msg {
            TranscriptMsg::ToolResult { tool_call_id, .. } => {
                if dropped_call_ids.contains(tool_call_id) {
                    follows_dropped_result = true;
                    continue;
                }
                follows_dropped_result = false;
            }
            TranscriptMsg::DeveloperNotice { attribution, .. } => {
                let is_hook_ctx = follows_dropped_result && attribution == "agent";
                follows_dropped_result = false;
                if is_hook_ctx {
                    continue;
                }
            }
            TranscriptMsg::Assistant {
                text,
                tool_calls,
                aborted_empty,
                ..
            } => {
                follows_dropped_result = false;
                if idx > interrupted_assistant_idx
                    && *aborted_empty
                    && text.is_empty()
                    && tool_calls.is_empty()
                {
                    continue;
                }
            }
            TranscriptMsg::User { .. } | TranscriptMsg::Custom { .. } => {
                follows_dropped_result = false;
            }
        }
        out.push(msg.clone());
    }

    out.push(injection);
    out
}

// ============================================================================
// BƯỚC 3: `InternalUrlRouter` & VFS `scheme://` THỐNG NHẤT
// ============================================================================

/// Địa chỉ URI nội bộ đã phân tích (`scheme://authority/path#selector`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedInternalUri {
    pub scheme: String,
    pub authority: String,
    pub path: String,
    pub selector: Option<String>,
    pub raw: String,
}

/// Lỗi khi phân tích hoặc định tuyến `scheme://`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UriError {
    MalformedUri(String),
    UnknownScheme(String),
    NotFound(String),
    ImmutableScheme(String),
    InvalidResolution(String),
}

impl fmt::Display for UriError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MalformedUri(u) => write!(f, "URI nội bộ không hợp lệ: '{u}'"),
            Self::UnknownScheme(s) => write!(f, "không có handler cho scheme '{s}://'"),
            Self::NotFound(u) => write!(f, "không tìm thấy tài nguyên '{u}'"),
            Self::ImmutableScheme(s) => write!(f, "scheme '{s}://' là chỉ đọc, không cho phép ghi"),
            Self::InvalidResolution(m) => write!(f, "xung đột không thể giải quyết: {m}"),
        }
    }
}

impl Error for UriError {}

/// Phân tích chuỗi `scheme://authority/path` thành `ParsedInternalUri`.
pub fn parse_internal_uri(raw: &str) -> Result<ParsedInternalUri, UriError> {
    let Some((scheme, rest)) = raw.split_once("://") else {
        return Err(UriError::MalformedUri(raw.to_string()));
    };
    if scheme.is_empty()
        || !scheme
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'+')
    {
        return Err(UriError::MalformedUri(raw.to_string()));
    }
    let (body, selector) = match rest.split_once('#') {
        Some((b, s)) => (b, Some(s.to_string())),
        None => (rest, None),
    };
    let (authority, path) = match body.split_once('/') {
        Some((a, p)) => (a.to_string(), p.to_string()),
        None => (body.to_string(), String::new()),
    };
    if authority.is_empty() {
        return Err(UriError::MalformedUri(raw.to_string()));
    }
    Ok(ParsedInternalUri {
        scheme: scheme.to_ascii_lowercase(),
        authority,
        path,
        selector,
        raw: raw.to_string(),
    })
}

/// Đặc tả khả năng đọc/ghi của một scheme nội bộ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SchemeSpec {
    pub immutable: bool,
    pub description: &'static str,
}

/// Tài nguyên đọc được từ VFS nội bộ.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VirtualResource {
    pub uri: String,
    pub content: String,
    pub content_type: String,
}

/// Kết quả ghi vào VFS nội bộ.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VirtualWriteOutcome {
    pub uri: String,
    pub summary: String,
}

/// Một khối xung đột hợp nhất đã đăng ký cho `conflict://`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConflictEntry {
    pub id: String,
    pub path: String,
    pub base: String,
    pub ours: String,
    pub theirs: String,
    pub resolved: Option<String>,
}

/// Dữ liệu mô tả một Pull Request ảo cho `pr://`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PullRequestRecord {
    pub id: String,
    pub title: String,
    pub author: String,
    pub diff_summary: String,
}

/// Môi trường trạng thái được `InternalUrlRouter` chia sẻ giữa 5 giao thức.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct UrlEnv {
    pub conflicts: BTreeMap<String, ConflictEntry>,
    pub agent_yields: BTreeMap<String, JsonValue>,
    pub skills: BTreeMap<String, String>,
    pub memories: BTreeMap<String, String>,
    pub pull_requests: BTreeMap<String, PullRequestRecord>,
}

/// Giao ước cho từng protocol handler trong `InternalUrlRouter`.
pub trait SchemeHandler {
    fn scheme(&self) -> &'static str;
    fn spec(&self) -> SchemeSpec;
    fn resolve(&self, uri: &ParsedInternalUri, env: &UrlEnv) -> Result<VirtualResource, UriError>;
    fn write(
        &self,
        uri: &ParsedInternalUri,
        content: &str,
        env: &mut UrlEnv,
    ) -> Result<VirtualWriteOutcome, UriError>;
}

/// Trình xử lý `conflict://<id>[/<ours|theirs|base>]` hỗ trợ đọc và giải quyết bằng `@ours`/`@theirs`/`@base`.
pub struct ConflictProtocolHandler;

impl SchemeHandler for ConflictProtocolHandler {
    fn scheme(&self) -> &'static str {
        "conflict"
    }

    fn spec(&self) -> SchemeSpec {
        SchemeSpec {
            immutable: false,
            description: "Khối xung đột 3 chiều có thể đọc từng nhánh và ghi trực tiếp",
        }
    }

    fn resolve(&self, uri: &ParsedInternalUri, env: &UrlEnv) -> Result<VirtualResource, UriError> {
        let entry = env
            .conflicts
            .get(&uri.authority)
            .ok_or_else(|| UriError::NotFound(uri.raw.clone()))?;
        let text = match uri.path.as_str() {
            "" => format!(
                "path: {}\n<<<<<<< ours\n{}\n||||||| base\n{}\n=======\n{}\n>>>>>>> theirs",
                entry.path, entry.ours, entry.base, entry.theirs
            ),
            "ours" => entry.ours.clone(),
            "theirs" => entry.theirs.clone(),
            "base" => entry.base.clone(),
            "resolved" => entry
                .resolved
                .clone()
                .ok_or_else(|| UriError::NotFound(uri.raw.clone()))?,
            other => return Err(UriError::NotFound(format!("nhánh conflict '{other}'"))),
        };
        Ok(VirtualResource {
            uri: uri.raw.clone(),
            content: text,
            content_type: "text/plain".to_string(),
        })
    }

    fn write(
        &self,
        uri: &ParsedInternalUri,
        content: &str,
        env: &mut UrlEnv,
    ) -> Result<VirtualWriteOutcome, UriError> {
        let entry = env
            .conflicts
            .get_mut(&uri.authority)
            .ok_or_else(|| UriError::NotFound(uri.raw.clone()))?;
        let chosen = match content.trim() {
            "@ours" => entry.ours.clone(),
            "@theirs" => entry.theirs.clone(),
            "@base" => entry.base.clone(),
            "" => {
                return Err(UriError::InvalidResolution(
                    "nội dung giải xung đột rỗng".to_string(),
                ));
            }
            _ => content.to_string(),
        };
        entry.resolved = Some(chosen);
        Ok(VirtualWriteOutcome {
            uri: uri.raw.clone(),
            summary: format!("đã giải xung đột '{}' trên '{}'", entry.id, entry.path),
        })
    }
}

/// Truy xuất đường dẫn chấm trong `JsonValue` (hỗ trợ `agent://<id>/findings.0.path`).
pub fn resolve_json_dot_path<'a>(value: &'a JsonValue, dot_path: &str) -> Option<&'a JsonValue> {
    if dot_path.is_empty() {
        return Some(value);
    }
    let mut cur = value;
    for seg in dot_path.split('.') {
        match cur {
            JsonValue::Object(map) => {
                cur = map.get(seg)?;
            }
            JsonValue::Array(arr) => {
                let idx: usize = seg.parse().ok()?;
                cur = arr.get(idx)?;
            }
            _ => return None,
        }
    }
    Some(cur)
}

/// Trình xử lý `agent://<worker_id>/<dot.path>` đọc kết quả có cấu trúc của subagent.
pub struct AgentProtocolHandler;

impl SchemeHandler for AgentProtocolHandler {
    fn scheme(&self) -> &'static str {
        "agent"
    }

    fn spec(&self) -> SchemeSpec {
        SchemeSpec {
            immutable: true,
            description: "Đọc kết quả JSON có cấu trúc do subagent xuất qua `yield`",
        }
    }

    fn resolve(&self, uri: &ParsedInternalUri, env: &UrlEnv) -> Result<VirtualResource, UriError> {
        let root = env
            .agent_yields
            .get(&uri.authority)
            .ok_or_else(|| UriError::NotFound(uri.raw.clone()))?;
        let target = resolve_json_dot_path(root, &uri.path)
            .ok_or_else(|| UriError::NotFound(uri.raw.clone()))?;
        let content = match target {
            JsonValue::Str(s) => s.clone(),
            other => canonical_json(other).unwrap_or_default(),
        };
        Ok(VirtualResource {
            uri: uri.raw.clone(),
            content,
            content_type: "application/json".to_string(),
        })
    }

    fn write(
        &self,
        uri: &ParsedInternalUri,
        _content: &str,
        _env: &mut UrlEnv,
    ) -> Result<VirtualWriteOutcome, UriError> {
        Err(UriError::ImmutableScheme(uri.scheme.clone()))
    }
}

/// Trình xử lý `skill://<name>` đọc hướng dẫn kỹ năng (chỉ đọc).
pub struct SkillProtocolHandler;

impl SchemeHandler for SkillProtocolHandler {
    fn scheme(&self) -> &'static str {
        "skill"
    }

    fn spec(&self) -> SchemeSpec {
        SchemeSpec {
            immutable: true,
            description: "Đọc danh mục kỹ năng SKILL.md theo yêu cầu",
        }
    }

    fn resolve(&self, uri: &ParsedInternalUri, env: &UrlEnv) -> Result<VirtualResource, UriError> {
        let key = if uri.path.is_empty() {
            uri.authority.clone()
        } else {
            format!("{}/{}", uri.authority, uri.path)
        };
        let body = env
            .skills
            .get(&key)
            .ok_or_else(|| UriError::NotFound(uri.raw.clone()))?;
        Ok(VirtualResource {
            uri: uri.raw.clone(),
            content: body.clone(),
            content_type: "text/markdown".to_string(),
        })
    }

    fn write(
        &self,
        uri: &ParsedInternalUri,
        _content: &str,
        _env: &mut UrlEnv,
    ) -> Result<VirtualWriteOutcome, UriError> {
        Err(UriError::ImmutableScheme(uri.scheme.clone()))
    }
}

/// Trình xử lý `memory://<key>` hỗ trợ đọc và ghi bộ nhớ bền vững.
pub struct MemoryProtocolHandler;

impl SchemeHandler for MemoryProtocolHandler {
    fn scheme(&self) -> &'static str {
        "memory"
    }

    fn spec(&self) -> SchemeSpec {
        SchemeSpec {
            immutable: false,
            description: "Đọc/ghi bản ghi bộ nhớ dự án",
        }
    }

    fn resolve(&self, uri: &ParsedInternalUri, env: &UrlEnv) -> Result<VirtualResource, UriError> {
        let key = if uri.path.is_empty() {
            uri.authority.clone()
        } else {
            format!("{}/{}", uri.authority, uri.path)
        };
        let val = env
            .memories
            .get(&key)
            .ok_or_else(|| UriError::NotFound(uri.raw.clone()))?;
        Ok(VirtualResource {
            uri: uri.raw.clone(),
            content: val.clone(),
            content_type: "text/plain".to_string(),
        })
    }

    fn write(
        &self,
        uri: &ParsedInternalUri,
        content: &str,
        env: &mut UrlEnv,
    ) -> Result<VirtualWriteOutcome, UriError> {
        let key = if uri.path.is_empty() {
            uri.authority.clone()
        } else {
            format!("{}/{}", uri.authority, uri.path)
        };
        env.memories.insert(key.clone(), content.to_string());
        Ok(VirtualWriteOutcome {
            uri: uri.raw.clone(),
            summary: format!("đã lưu memory://{key}"),
        })
    }
}

/// Trình xử lý `pr://<id>` đọc siêu dữ liệu Pull Request (bắt buộc chỉ đọc).
pub struct PrProtocolHandler;

impl SchemeHandler for PrProtocolHandler {
    fn scheme(&self) -> &'static str {
        "pr"
    }

    fn spec(&self) -> SchemeSpec {
        SchemeSpec {
            immutable: true,
            description: "Xem thông tin Pull Request chỉ đọc",
        }
    }

    fn resolve(&self, uri: &ParsedInternalUri, env: &UrlEnv) -> Result<VirtualResource, UriError> {
        let pr = env
            .pull_requests
            .get(&uri.authority)
            .ok_or_else(|| UriError::NotFound(uri.raw.clone()))?;
        let text = format!(
            "PR #{} — {} (@{})\n{}",
            pr.id, pr.title, pr.author, pr.diff_summary
        );
        Ok(VirtualResource {
            uri: uri.raw.clone(),
            content: text,
            content_type: "text/plain".to_string(),
        })
    }

    fn write(
        &self,
        uri: &ParsedInternalUri,
        _content: &str,
        _env: &mut UrlEnv,
    ) -> Result<VirtualWriteOutcome, UriError> {
        Err(UriError::ImmutableScheme(uri.scheme.clone()))
    }
}

/// Bộ định tuyến URL nội bộ thuần túy phân phối mọi `scheme://` tới handler đã đăng ký.
pub struct InternalUrlRouter {
    handlers: BTreeMap<String, Box<dyn SchemeHandler>>,
}

impl Default for InternalUrlRouter {
    fn default() -> Self {
        Self::with_builtin_schemes()
    }
}

impl InternalUrlRouter {
    /// Tạo router rỗng chưa đăng ký scheme.
    pub fn empty() -> Self {
        Self {
            handlers: BTreeMap::new(),
        }
    }

    /// Tạo router mặc định kèm 5 scheme (`conflict://`, `agent://`, `skill://`, `memory://`, `pr://`).
    pub fn with_builtin_schemes() -> Self {
        let mut router = Self::empty();
        router.register(Box::new(ConflictProtocolHandler));
        router.register(Box::new(AgentProtocolHandler));
        router.register(Box::new(SkillProtocolHandler));
        router.register(Box::new(MemoryProtocolHandler));
        router.register(Box::new(PrProtocolHandler));
        router
    }

    /// Đăng ký một `SchemeHandler`.
    pub fn register(&mut self, handler: Box<dyn SchemeHandler>) {
        self.handlers.insert(handler.scheme().to_string(), handler);
    }

    /// Liệt kê tên và đặc tả các scheme đang bật (thứ tự từ điển tất định).
    pub fn registered_specs(&self) -> BTreeMap<String, SchemeSpec> {
        self.handlers
            .iter()
            .map(|(k, h)| (k.clone(), h.spec()))
            .collect()
    }

    /// Đọc một URI `scheme://...`.
    pub fn read(&self, raw_uri: &str, env: &UrlEnv) -> Result<VirtualResource, UriError> {
        let parsed = parse_internal_uri(raw_uri)?;
        let handler = self
            .handlers
            .get(&parsed.scheme)
            .ok_or_else(|| UriError::UnknownScheme(parsed.scheme.clone()))?;
        handler.resolve(&parsed, env)
    }

    /// Ghi vào một URI `scheme://...` (từ chối ngay nếu scheme đánh dấu `immutable`).
    pub fn write(
        &self,
        raw_uri: &str,
        content: &str,
        env: &mut UrlEnv,
    ) -> Result<VirtualWriteOutcome, UriError> {
        let parsed = parse_internal_uri(raw_uri)?;
        let handler = self
            .handlers
            .get(&parsed.scheme)
            .ok_or_else(|| UriError::UnknownScheme(parsed.scheme.clone()))?;
        if handler.spec().immutable {
            return Err(UriError::ImmutableScheme(parsed.scheme));
        }
        handler.write(&parsed, content, env)
    }
}

// ============================================================================
// BƯỚC 4: XEM TRƯỚC & CAM KẾT NGUYÊN TỬ HAI PHA (`ast_edit` -> `resolve`/`reject`)
// ============================================================================

/// Thông báo gắn vào bản xem trước cho mô hình biết đĩa/VFS chưa hề bị sửa.
pub const PREVIEW_PENDING_NOTICE: &str = "Staged as a proposal — files NOT modified yet. To apply: resolve <reason>. To discard: reject <reason>.";

/// Quy tắc viết lại cấu trúc AST đơn giản theo placeholder `$X`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AstEditRule {
    pub pattern: String,
    pub replacement: String,
}

/// Áp quy tắc viết lại cấu trúc lên văn bản nguồn và trả về `(văn_bản_mới, số_lần_thay)`.
pub fn apply_ast_rule(source: &str, rule: &AstEditRule) -> (String, usize) {
    if rule.pattern.is_empty() {
        return (source.to_string(), 0);
    }
    if let Some((p_before, p_after)) = rule.pattern.split_once("$X") {
        let mut out = String::with_capacity(source.len());
        let mut rest = source;
        let mut count = 0usize;
        while let Some(pos) = rest.find(p_before) {
            out.push_str(&rest[..pos]);
            let after_prefix = &rest[pos + p_before.len()..];
            if p_after.is_empty() {
                let end_line = after_prefix.find('\n').unwrap_or(after_prefix.len());
                let captured = &after_prefix[..end_line];
                out.push_str(&rule.replacement.replace("$X", captured));
                rest = &after_prefix[end_line..];
                count += 1;
            } else if let Some(end_rel) = after_prefix.find(p_after) {
                let captured = &after_prefix[..end_rel];
                if captured.contains('\n') {
                    out.push_str(p_before);
                    rest = after_prefix;
                } else {
                    out.push_str(&rule.replacement.replace("$X", captured));
                    rest = &after_prefix[end_rel + p_after.len()..];
                    count += 1;
                }
            } else {
                out.push_str(p_before);
                rest = after_prefix;
            }
        }
        out.push_str(rest);
        return (out, count);
    }

    let count = source.matches(&rule.pattern).count();
    if count == 0 {
        (source.to_string(), 0)
    } else {
        (source.replace(&rule.pattern, &rule.replacement), count)
    }
}

/// Bản thay đổi đã tính sẵn cho một tệp trong `StagedAction`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StagedFileEdit {
    pub base_tag: SnapshotTag,
    pub before: String,
    pub after: String,
}

/// Một hành động viết lại đã xem trước đang chờ `resolve` hoặc `reject` (`resolve.ts`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StagedAction {
    pub id: u64,
    pub label: String,
    pub source_tool: String,
    pub edits: BTreeMap<String, StagedFileEdit>,
    pub diff_preview: String,
}

/// Báo cáo trả về từ pha `preview` (đảm bảo chưa ghi bất kỳ byte nào lên VFS).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreviewReport {
    pub action_id: u64,
    pub replacements: usize,
    pub touched_files: Vec<String>,
    pub notice: String,
    pub diff_preview: String,
}

/// Kết quả của pha `resolve` hoặc `reject`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ResolveOutcome {
    /// Đã cam kết nguyên tử toàn bộ các tệp vào VFS.
    Applied {
        action_id: u64,
        reason: String,
        applied_files: Vec<String>,
    },
    /// Đã hủy bản xem trước; không một byte nào trên VFS bị sửa.
    Discarded { action_id: u64, reason: String },
    /// Không có hành động chờ nào (hủy lúc hàng rỗng luôn lũy đẳng thành công).
    NothingPending { reason: String },
}

/// Lỗi trong giao thức Preview / Resolve hai pha.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StageError {
    AlreadyPending {
        active_id: u64,
        label: String,
    },
    NoMatchingRewrite,
    EmptyReason,
    NothingToApply,
    StaleTarget {
        path: String,
        expected: SnapshotTag,
        actual: SnapshotTag,
    },
    FileMissing(String),
}

impl fmt::Display for StageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AlreadyPending { active_id, label } => write!(
                f,
                "đang có hành động chờ #{active_id} ('{label}'); cần resolve hoặc reject trước"
            ),
            Self::NoMatchingRewrite => f.write_str("quy tắc ast_edit không khớp vị trí nào"),
            Self::EmptyReason => f.write_str("resolve/reject yêu cầu lý do một câu không rỗng"),
            Self::NothingToApply => f.write_str("không có bản xem trước nào đang chờ để resolve"),
            Self::StaleTarget {
                path,
                expected,
                actual,
            } => write!(
                f,
                "tệp '{path}' đã thay đổi sau khi preview (#{expected} -> #{actual}); giữ nguyên bản chờ để người dùng xử lý"
            ),
            Self::FileMissing(p) => write!(f, "tệp '{p}' không còn tồn tại trong VFS"),
        }
    }
}

impl Error for StageError {}

/// Hàng đợi giữ hành động `StagedAction` đang chờ phê duyệt hai pha.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StagedActionQueue {
    next_seq: u64,
    pending: Option<StagedAction>,
}

impl StagedActionQueue {
    /// Tạo hàng đợi rỗng.
    pub fn new() -> Self {
        Self::default()
    }

    /// Kiểm tra có bản xem trước nào đang chờ `resolve`/`reject` không.
    pub fn is_pending(&self) -> bool {
        self.pending.is_some()
    }

    /// Xem thông tin hành động đang chờ (nếu có).
    pub fn peek(&self) -> Option<&StagedAction> {
        self.pending.as_ref()
    }

    /// Cảnh báo `SoftToolRequirement` khi mô hình gọi công cụ khác lúc đang có preview treo.
    pub fn build_unsatisfied_notice(&self, attempted_tool: &str) -> Option<String> {
        self.pending.as_ref().map(|a| {
            format!(
                "Hành động '{}' (từ {}) đang chờ `resolve` hoặc `reject`; không thể chạy '{}' trước khi xử lý.",
                a.label, a.source_tool, attempted_tool
            )
        })
    }
}

fn render_simple_diff(path: &str, before: &str, after: &str) -> String {
    let mut out = format!("--- a/{path}\n+++ b/{path}\n");
    let b_lines: Vec<&str> = before.split('\n').collect();
    let a_lines: Vec<&str> = after.split('\n').collect();
    let max_len = b_lines.len().max(a_lines.len());
    for i in 0..max_len {
        match (b_lines.get(i), a_lines.get(i)) {
            (Some(b), Some(a)) if b == a => {}
            (Some(b), Some(a)) => {
                out.push_str(&format!("-{b}\n+{a}\n"));
            }
            (Some(b), None) => out.push_str(&format!("-{b}\n")),
            (None, Some(a)) => out.push_str(&format!("+{a}\n")),
            (None, None) => {}
        }
    }
    out
}

/// Pha 1 (`ast_edit` preview): tính diff thuần túy trên VFS và đăng ký `StagedAction`
/// mà không làm thay đổi bất kỳ tệp nào trong `vfs`.
pub fn preview_ast_edit(
    queue: &mut StagedActionQueue,
    vfs: &InMemoryVfs,
    paths: &[&str],
    rule: &AstEditRule,
    label: impl Into<String>,
) -> Result<PreviewReport, StageError> {
    if let Some(active) = &queue.pending {
        return Err(StageError::AlreadyPending {
            active_id: active.id,
            label: active.label.clone(),
        });
    }

    let mut edits = BTreeMap::new();
    let mut total_replacements = 0usize;
    let mut diff_preview = String::new();

    for &path in paths {
        let before = vfs
            .get(path)
            .ok_or_else(|| StageError::FileMissing(path.to_string()))?;
        let (after, count) = apply_ast_rule(before, rule);
        if count > 0 && after != before {
            total_replacements += count;
            diff_preview.push_str(&render_simple_diff(path, before, &after));
            edits.insert(
                path.to_string(),
                StagedFileEdit {
                    base_tag: compute_file_tag(before),
                    before: before.to_string(),
                    after,
                },
            );
        }
    }

    if edits.is_empty() {
        return Err(StageError::NoMatchingRewrite);
    }

    let id = queue.next_seq;
    queue.next_seq += 1;
    let touched_files: Vec<String> = edits.keys().cloned().collect();
    let label = label.into();
    queue.pending = Some(StagedAction {
        id,
        label,
        source_tool: "ast_edit".to_string(),
        edits,
        diff_preview: diff_preview.clone(),
    });

    Ok(PreviewReport {
        action_id: id,
        replacements: total_replacements,
        touched_files,
        notice: PREVIEW_PENDING_NOTICE.to_string(),
        diff_preview,
    })
}

/// Pha 2a (`resolve`): kiểm tra lại mọi thẻ `base_tag`, rồi cam kết toàn bộ thay đổi nguyên tử;
/// nếu bất kỳ tệp nào đã trôi phiên bản (`StaleTarget`), giữ nguyên `pending` và không ghi một byte nào.
pub fn resolve_staged_action(
    queue: &mut StagedActionQueue,
    vfs: &mut InMemoryVfs,
    reason: &str,
) -> Result<ResolveOutcome, StageError> {
    let reason = reason.trim();
    if reason.is_empty() {
        return Err(StageError::EmptyReason);
    }
    let Some(action) = queue.pending.as_ref() else {
        return Err(StageError::NothingToApply);
    };

    // Kiểm tra trước toàn bộ để bảo đảm 0 ghi nửa vời (all-or-nothing atomicity).
    for (path, edit) in &action.edits {
        let live = vfs
            .get(path)
            .ok_or_else(|| StageError::FileMissing(path.clone()))?;
        let live_tag = compute_file_tag(live);
        if live_tag != edit.base_tag {
            return Err(StageError::StaleTarget {
                path: path.clone(),
                expected: edit.base_tag,
                actual: live_tag,
            });
        }
    }

    let action = queue.pending.take().ok_or(StageError::NothingToApply)?;
    let mut applied_files = Vec::with_capacity(action.edits.len());
    for (path, edit) in action.edits {
        vfs.write_file(&path, &edit.after);
        applied_files.push(path);
    }

    Ok(ResolveOutcome::Applied {
        action_id: action.id,
        reason: reason.to_string(),
        applied_files,
    })
}

/// Pha 2b (`reject`): hủy bản xem trước mà không sửa VFS; gọi khi hàng rỗng vẫn thành công lũy đẳng.
pub fn reject_staged_action(
    queue: &mut StagedActionQueue,
    reason: &str,
) -> Result<ResolveOutcome, StageError> {
    let reason = reason.trim();
    if reason.is_empty() {
        return Err(StageError::EmptyReason);
    }
    match queue.pending.take() {
        Some(action) => Ok(ResolveOutcome::Discarded {
            action_id: action.id,
            reason: reason.to_string(),
        }),
        None => Ok(ResolveOutcome::NothingPending {
            reason: reason.to_string(),
        }),
    }
}

// ============================================================================
// BƯỚC 5: CÔ LẬP COW `WorkspaceOverlay`, `Workpool` & `YieldSchema`
// ============================================================================

/// Lớp phủ Copy-on-Write bất biến nền (`crates/iso`, `task/ovnfs.ts`):
/// giữ ảnh chụp `base` nguyên vẹn và chỉ ghi delta/tombstone vào `upper`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceOverlay {
    base: BTreeMap<String, String>,
    upper: BTreeMap<String, Option<String>>,
}

impl WorkspaceOverlay {
    /// Khởi tạo lớp phủ CoW trên ảnh chụp `base` chỉ đọc.
    pub fn new(base: BTreeMap<String, String>) -> Self {
        Self {
            base,
            upper: BTreeMap::new(),
        }
    }

    /// Đọc tệp theo thứ tự ưu tiên `upper -> base` (tombstone `None` ẩn tệp ở `base`).
    pub fn read(&self, path: &str) -> Option<&str> {
        match self.upper.get(path) {
            Some(Some(modified)) => Some(modified.as_str()),
            Some(None) => None,
            None => self.base.get(path).map(String::as_str),
        }
    }

    /// Ghi hoặc tạo mới tệp vào lớp `upper` mà không bao giờ đụng tới `base`.
    pub fn write(&mut self, path: impl Into<String>, content: impl AsRef<str>) {
        let normalized = content.as_ref().replace("\r\n", "\n");
        self.upper.insert(path.into(), Some(normalized));
    }

    /// Xóa tệp bằng cách đặt tombstone `None` tại `upper`.
    pub fn delete(&mut self, path: impl Into<String>) {
        self.upper.insert(path.into(), None);
    }

    /// Đọc bản đồ `base` bất biến để kiểm chứng không có tác dụng phụ lên gốc.
    pub fn base(&self) -> &BTreeMap<String, String> {
        &self.base
    }

    /// Các đường dẫn đã thay đổi trong `upper`.
    pub fn changed_paths(&self) -> Vec<String> {
        self.upper.keys().cloned().collect()
    }

    /// Hợp nhất `base` + `upper` thành một cây tệp đầy đủ cục bộ cho worker.
    pub fn materialize(&self) -> BTreeMap<String, String> {
        let mut out = self.base.clone();
        for (path, entry) in &self.upper {
            match entry {
                Some(text) => {
                    out.insert(path.clone(), text.clone());
                }
                None => {
                    out.remove(path);
                }
            }
        }
        out
    }

    /// Xuất delta của worker phục vụ trộn 3 chiều.
    pub fn into_delta(self, worker_id: impl Into<String>) -> WorkerDelta {
        WorkerDelta {
            worker_id: worker_id.into(),
            upper: self.upper,
        }
    }
}

/// Tập các thay đổi cục bộ do một subagent tạo ra trong workspace cô lập.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkerDelta {
    pub worker_id: String,
    pub upper: BTreeMap<String, Option<String>>,
}

/// Kết quả trộn CoW 3 chiều tất định.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeOutcome {
    pub merged: BTreeMap<String, String>,
    pub conflicts: Vec<ConflictEntry>,
    pub clean: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct LineHunk {
    worker_id: String,
    start_1based: u32,
    end_1based: u32,
    replacement: Vec<String>,
}

fn extract_line_hunks(base: &str, modified: &str, worker_id: &str) -> Vec<LineHunk> {
    let base_lines: Vec<&str> = if base.is_empty() {
        Vec::new()
    } else {
        base.split('\n').collect()
    };
    let mod_lines: Vec<&str> = if modified.is_empty() {
        Vec::new()
    } else {
        modified.split('\n').collect()
    };
    let (runs, _) = compute_unchanged_runs(base, modified);

    let mut hunks = Vec::new();
    let mut old_cursor = 1u32;
    let mut new_cursor = 1u32;

    for run in runs {
        if run.old > old_cursor || run.new > new_cursor {
            let b_start = old_cursor;
            let b_end = run.old - 1;
            let m_start = (new_cursor - 1) as usize;
            let m_end = (run.new - 1) as usize;
            hunks.push(LineHunk {
                worker_id: worker_id.to_string(),
                start_1based: b_start,
                end_1based: b_end,
                replacement: mod_lines[m_start..m_end]
                    .iter()
                    .map(|s| (*s).to_string())
                    .collect(),
            });
        }
        old_cursor = run.old + run.count;
        new_cursor = run.new + run.count;
    }

    let total_old = base_lines.len() as u32;
    let total_new = mod_lines.len();
    if old_cursor <= total_old || (new_cursor as usize) <= total_new {
        let m_start = (new_cursor - 1) as usize;
        hunks.push(LineHunk {
            worker_id: worker_id.to_string(),
            start_1based: old_cursor,
            end_1based: total_old,
            replacement: mod_lines[m_start..]
                .iter()
                .map(|s| (*s).to_string())
                .collect(),
        });
    }
    hunks
}

fn try_three_way_line_merge(
    base: &str,
    entries: &[(&str, &str)],
) -> Result<String, (String, String)> {
    let mut all_hunks: Vec<LineHunk> = Vec::new();
    for &(worker, modified) in entries {
        all_hunks.extend(extract_line_hunks(base, modified, worker));
    }
    all_hunks.sort_by_key(|h| (h.start_1based, h.end_1based, h.worker_id.clone()));

    let mut deduped: Vec<LineHunk> = Vec::new();
    for h in all_hunks {
        if let Some(prev) = deduped.last() {
            if prev.start_1based == h.start_1based
                && prev.end_1based == h.end_1based
                && prev.replacement == h.replacement
            {
                // Hai worker sửa giống hệt nhau: hội tụ sạch.
                continue;
            }
            let overlap = if prev.start_1based <= prev.end_1based && h.start_1based <= h.end_1based
            {
                h.start_1based <= prev.end_1based
            } else {
                h.start_1based == prev.start_1based && h.end_1based == prev.end_1based
            };
            if overlap {
                let ours = entries[0].1.to_string();
                let theirs = entries[1].1.to_string();
                return Err((ours, theirs));
            }
        }
        deduped.push(h);
    }

    let mut lines: Vec<String> = if base.is_empty() {
        Vec::new()
    } else {
        base.split('\n').map(str::to_string).collect()
    };
    for h in deduped.into_iter().rev() {
        if h.start_1based <= h.end_1based {
            lines.splice(
                (h.start_1based as usize - 1)..(h.end_1based as usize),
                h.replacement,
            );
        } else {
            let idx = (h.start_1based as usize - 1).min(lines.len());
            lines.splice(idx..idx, h.replacement);
        }
    }
    Ok(lines.join("\n"))
}

/// Trộn nhiều delta CoW về `base` một cách tất định:
/// - Các tệp rời nhau giao hoán hoàn toàn (`merge([a, b]) == merge([b, a])`).
/// - Hai worker sửa cùng tệp ở các vùng dòng không giao nhau được trộn 3 chiều tự động.
/// - Vùng dòng chồng lấn hoặc sửa-vs-xóa phát sinh `ConflictEntry` (đưa được vào `conflict://`).
pub fn merge_overlays(base: &BTreeMap<String, String>, deltas: &[WorkerDelta]) -> MergeOutcome {
    let mut sorted_deltas: Vec<&WorkerDelta> = deltas.iter().collect();
    sorted_deltas.sort_by(|a, b| a.worker_id.cmp(&b.worker_id));

    let mut per_path: BTreeMap<String, Vec<(&str, &Option<String>)>> = BTreeMap::new();
    for d in sorted_deltas {
        for (path, change) in &d.upper {
            per_path
                .entry(path.clone())
                .or_default()
                .push((d.worker_id.as_str(), change));
        }
    }

    let mut merged = base.clone();
    let mut conflicts = Vec::new();

    for (path, changes) in per_path {
        if changes.len() == 1 {
            match changes[0].1 {
                Some(text) => {
                    merged.insert(path, text.clone());
                }
                None => {
                    merged.remove(&path);
                }
            }
            continue;
        }

        // Kiểm tra trường hợp mọi worker tạo ra cùng một kết quả.
        let first = changes[0].1;
        if changes.iter().all(|(_, val)| *val == first) {
            match first {
                Some(text) => {
                    merged.insert(path, text.clone());
                }
                None => {
                    merged.remove(&path);
                }
            }
            continue;
        }

        let base_text = base.get(&path).map(String::as_str).unwrap_or("");
        let has_delete = changes.iter().any(|(_, val)| val.is_none());
        if has_delete || changes.len() > 2 {
            let ours = changes[0]
                .1
                .clone()
                .unwrap_or_else(|| "<deleted>".to_string());
            let theirs = changes[1]
                .1
                .clone()
                .unwrap_or_else(|| "<deleted>".to_string());
            let cid = (conflicts.len() + 1).to_string();
            conflicts.push(ConflictEntry {
                id: cid,
                path,
                base: base_text.to_string(),
                ours,
                theirs,
                resolved: None,
            });
            continue;
        }

        let pair: Vec<(&str, &str)> = changes
            .iter()
            .filter_map(|(w, opt)| opt.as_deref().map(|s| (*w, s)))
            .collect();
        match try_three_way_line_merge(base_text, &pair) {
            Ok(combined) => {
                merged.insert(path, combined);
            }
            Err((ours, theirs)) => {
                let cid = (conflicts.len() + 1).to_string();
                conflicts.push(ConflictEntry {
                    id: cid,
                    path,
                    base: base_text.to_string(),
                    ours,
                    theirs,
                    resolved: None,
                });
            }
        }
    }

    let clean = conflicts.is_empty();
    MergeOutcome {
        merged,
        conflicts,
        clean,
    }
}

/// Kiểu dữ liệu hợp lệ trong hợp đồng `YieldSchema` của subagent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum YieldType {
    Str,
    Int,
    Bool,
    Array(Box<YieldType>),
    Object(BTreeMap<String, YieldFieldSpec>),
}

/// Đặc tả một trường trong đối tượng `yield` có cấu trúc.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YieldFieldSpec {
    pub kind: YieldType,
    pub required: bool,
}

/// Lược đồ kiểm chứng kết quả đầu ra có cấu trúc của subagent (`task/structured-subagent.ts`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YieldSchema {
    pub fields: BTreeMap<String, YieldFieldSpec>,
}

/// Lỗi vi phạm hợp đồng `YieldSchema`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SchemaError {
    pub path: String,
    pub message: String,
}

impl fmt::Display for SchemaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "lỗi YieldSchema tại '{}': {}", self.path, self.message)
    }
}

impl Error for SchemaError {}

fn check_yield_type(path: &str, ty: &YieldType, value: &JsonValue) -> Result<(), SchemaError> {
    match (ty, value) {
        (YieldType::Str, JsonValue::Str(_))
        | (YieldType::Int, JsonValue::Int(_))
        | (YieldType::Bool, JsonValue::Bool(_)) => Ok(()),
        (YieldType::Array(elem_ty), JsonValue::Array(items)) => {
            for (idx, item) in items.iter().enumerate() {
                check_yield_type(&format!("{path}.{idx}"), elem_ty, item)?;
            }
            Ok(())
        }
        (YieldType::Object(spec_map), JsonValue::Object(obj)) => {
            validate_object_against_specs(path, spec_map, obj)
        }
        _ => Err(SchemaError {
            path: path.to_string(),
            message: format!("kiểu không khớp đặc tả {ty:?}"),
        }),
    }
}

fn validate_object_against_specs(
    prefix: &str,
    specs: &BTreeMap<String, YieldFieldSpec>,
    obj: &BTreeMap<String, JsonValue>,
) -> Result<(), SchemaError> {
    for (field, spec) in specs {
        let field_path = if prefix.is_empty() {
            field.clone()
        } else {
            format!("{prefix}.{field}")
        };
        match obj.get(field) {
            Some(val) => check_yield_type(&field_path, &spec.kind, val)?,
            None if spec.required => {
                return Err(SchemaError {
                    path: field_path,
                    message: "thiếu trường bắt buộc".to_string(),
                });
            }
            None => {}
        }
    }
    Ok(())
}

/// Kiểm chứng giá trị `JsonValue` đối chiếu với `YieldSchema`.
pub fn validate_yield_value(schema: &YieldSchema, value: &JsonValue) -> Result<(), SchemaError> {
    let JsonValue::Object(obj) = value else {
        return Err(SchemaError {
            path: "<root>".to_string(),
            message: "yield có cấu trúc phải là JSON Object".to_string(),
        });
    };
    validate_object_against_specs("", &schema.fields, obj)
}

/// Trạng thái một đơn vị công việc trong `Workpool`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PoolItemStatus {
    Queued,
    Running,
    Completed,
    Failed,
}

/// Một mục công việc trong hàng đợi `Workpool` (`task/workpool.ts`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkPoolItem {
    pub id: String,
    pub seq: u64,
    pub prompt: String,
    pub worker_id: Option<String>,
    pub status: PoolItemStatus,
}

/// Trạng thái của một subagent giữ sống trong `Workpool`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PoolAgentState {
    Idle,
    Running,
}

/// Một worker thuộc bể điều phối `Workpool`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkPoolAgent {
    pub id: String,
    pub state: PoolAgentState,
    pub turns: u32,
}

/// Ảnh chụp trạng thái không tiêu thụ từ `Workpool::peek` / `status`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkPoolStatus {
    pub name: String,
    pub concurrency_limit: usize,
    pub queued: usize,
    pub running: usize,
    pub completed: usize,
    pub failed: usize,
}

/// Bể điều phối subagent song song có giới hạn đồng thời tất định (`WorkPool`).
#[derive(Debug, Clone)]
pub struct Workpool {
    name: String,
    concurrency_limit: usize,
    next_seq: u64,
    agents: Vec<WorkPoolAgent>,
    items: Vec<WorkPoolItem>,
    deltas: Vec<WorkerDelta>,
    yields: BTreeMap<String, JsonValue>,
}

impl Workpool {
    /// Khởi tạo `Workpool` với tên và giới hạn số worker đồng thời `>= 1`.
    pub fn new(name: impl Into<String>, concurrency_limit: usize) -> Self {
        let limit = concurrency_limit.max(1);
        let agents = (1..=limit)
            .map(|i| WorkPoolAgent {
                id: format!("worker-{i}"),
                state: PoolAgentState::Idle,
                turns: 0,
            })
            .collect();
        Self {
            name: name.into(),
            concurrency_limit: limit,
            next_seq: 1,
            agents,
            items: Vec::new(),
            deltas: Vec::new(),
            yields: BTreeMap::new(),
        }
    }

    /// Đưa thêm một tác vụ mới vào hàng đợi của pool.
    pub fn enqueue(&mut self, id: impl Into<String>, prompt: impl Into<String>) -> u64 {
        let seq = self.next_seq;
        self.next_seq += 1;
        self.items.push(WorkPoolItem {
            id: id.into(),
            seq,
            prompt: prompt.into(),
            worker_id: None,
            status: PoolItemStatus::Queued,
        });
        seq
    }

    /// Phân phối các mục đang đợi cho các worker đang rảnh trong ngưỡng `concurrency_limit`.
    pub fn dispatch_ready(&mut self) -> Vec<(String, String)> {
        let mut assigned = Vec::new();
        for agent in &mut self.agents {
            if agent.state != PoolAgentState::Idle {
                continue;
            }
            if let Some(item) = self
                .items
                .iter_mut()
                .find(|it| it.status == PoolItemStatus::Queued)
            {
                item.status = PoolItemStatus::Running;
                item.worker_id = Some(agent.id.clone());
                agent.state = PoolAgentState::Running;
                agent.turns += 1;
                assigned.push((agent.id.clone(), item.id.clone()));
            }
        }
        assigned
    }

    /// Hoàn tất một mục công việc kèm kiểm chứng `YieldSchema` và thu nhận `WorkerDelta` CoW.
    pub fn complete_item(
        &mut self,
        item_id: &str,
        yield_val: JsonValue,
        schema: &YieldSchema,
        overlay: WorkspaceOverlay,
    ) -> Result<(), SchemaError> {
        let Some(item) = self.items.iter_mut().find(|it| it.id == item_id) else {
            return Err(SchemaError {
                path: item_id.to_string(),
                message: "không tìm thấy mục trong workpool".to_string(),
            });
        };
        let worker_id = item
            .worker_id
            .clone()
            .unwrap_or_else(|| "worker-unknown".to_string());
        if let Err(err) = validate_yield_value(schema, &yield_val) {
            item.status = PoolItemStatus::Failed;
            if let Some(a) = self.agents.iter_mut().find(|ag| ag.id == worker_id) {
                a.state = PoolAgentState::Idle;
            }
            return Err(err);
        }
        item.status = PoolItemStatus::Completed;
        if let Some(a) = self.agents.iter_mut().find(|ag| ag.id == worker_id) {
            a.state = PoolAgentState::Idle;
        }
        self.yields.insert(worker_id.clone(), yield_val);
        self.deltas.push(overlay.into_delta(worker_id));
        Ok(())
    }

    /// Tổng hợp trạng thái hiện tại của pool.
    pub fn status(&self) -> WorkPoolStatus {
        let mut queued = 0;
        let mut running = 0;
        let mut completed = 0;
        let mut failed = 0;
        for it in &self.items {
            match it.status {
                PoolItemStatus::Queued => queued += 1,
                PoolItemStatus::Running => running += 1,
                PoolItemStatus::Completed => completed += 1,
                PoolItemStatus::Failed => failed += 1,
            }
        }
        WorkPoolStatus {
            name: self.name.clone(),
            concurrency_limit: self.concurrency_limit,
            queued,
            running,
            completed,
            failed,
        }
    }

    /// Xem toàn bộ danh sách mục công việc không làm thay đổi trạng thái.
    pub fn peek(&self) -> &[WorkPoolItem] {
        &self.items
    }

    /// Lấy các delta đã thu từ các worker hoàn tất.
    pub fn deltas(&self) -> &[WorkerDelta] {
        &self.deltas
    }

    /// Lấy kết quả `yield` có cấu trúc theo `worker_id` (nạp vào `UrlEnv::agent_yields`).
    pub fn yields(&self) -> &BTreeMap<String, JsonValue> {
        &self.yields
    }
}

// ============================================================================
// BƯỚC 6: `AdvisorWatcher` HAI MÔ HÌNH, TÁCH DELTA & RÀO CHẮN BÍ MẬT
// ============================================================================

/// Mức độ nghiêm trọng của ghi chú từ mô hình cố vấn (`advisor/`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AdvisorSeverity {
    /// Gợi ý nhẹ không chặn luồng.
    Aside,
    /// Quan ngại kiến trúc hoặc thiếu kiểm thử cần lưu ý.
    Concern,
    /// Chặn luồng vì vi phạm an toàn hoặc sai hướng nghiêm trọng.
    Blocker,
}

/// Một ghi chú phản hồi từ `AdvisorWatcher`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdvisorNote {
    pub severity: AdvisorSeverity,
    pub message: String,
    pub turn: u32,
}

/// Bộ che bí mật cho ngữ cảnh gửi sang mô hình cố vấn (`secrets/message-transform.ts`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SecretObfuscator {
    exact_secrets: BTreeSet<String>,
    prefixes: Vec<String>,
}

impl SecretObfuscator {
    /// Tạo bộ che rỗng.
    pub fn new() -> Self {
        Self::default()
    }

    /// Đăng ký một bí mật chính xác hoặc tiền tố khóa (ví dụ `"sk-secret-"`).
    pub fn with_secret(mut self, secret: impl Into<String>) -> Self {
        self.exact_secrets.insert(secret.into());
        self
    }

    /// Đăng ký một tiền tố token bí mật (che tới hết token liền mạch).
    pub fn with_prefix(mut self, prefix: impl Into<String>) -> Self {
        self.prefixes.push(prefix.into());
        self
    }

    /// Thay thế toàn bộ bí mật khớp trong `text` bằng `[REDACTED]`.
    pub fn obfuscate(&self, text: &str) -> String {
        let mut out = text.to_string();
        for secret in &self.exact_secrets {
            if !secret.is_empty() {
                out = out.replace(secret.as_str(), "[REDACTED]");
            }
        }
        for prefix in &self.prefixes {
            if prefix.is_empty() {
                continue;
            }
            let mut rebuilt = String::with_capacity(out.len());
            let mut rest = out.as_str();
            while let Some(pos) = rest.find(prefix.as_str()) {
                rebuilt.push_str(&rest[..pos]);
                let after = &rest[pos..];
                let tok_end = after
                    .find(|c: char| c.is_whitespace() || matches!(c, '"' | '\'' | ',' | ')' | ']'))
                    .unwrap_or(after.len());
                rebuilt.push_str("[REDACTED]");
                rest = &after[tok_end..];
            }
            rebuilt.push_str(rest);
            out = rebuilt;
        }
        out
    }
}

fn format_msg_for_advisor(msg: &TranscriptMsg) -> Option<String> {
    match msg {
        TranscriptMsg::User { content, .. } if !content.trim().is_empty() => {
            Some(format!("User: {content}"))
        }
        TranscriptMsg::Assistant {
            text, tool_calls, ..
        } => {
            let mut parts = Vec::new();
            if !text.trim().is_empty() {
                parts.push(format!("Assistant: {text}"));
            }
            for tc in tool_calls {
                let args = canonical_json(&tc.args).unwrap_or_default();
                parts.push(format!("ToolCall({}): {}", tc.name, args));
            }
            if parts.is_empty() {
                None
            } else {
                Some(parts.join("\n"))
            }
        }
        TranscriptMsg::ToolResult {
            tool_name,
            output,
            is_error,
            ..
        } => Some(format!("ToolResult({tool_name}, err={is_error}): {output}")),
        TranscriptMsg::DeveloperNotice { content, .. } if !content.trim().is_empty() => {
            Some(format!("Notice: {content}"))
        }
        TranscriptMsg::Custom {
            custom_type,
            content,
            ..
        } if !content.trim().is_empty() => Some(format!("Custom({custom_type}): {content}")),
        _ => None,
    }
}

/// Tách delta thành nhiều thông điệp riêng lẻ cho từng nguồn để bảo toàn prompt prefix cache
/// của mô hình cố vấn (`advisor/delta-split.ts`), đồng thời cưỡng chế bất biến che bí mật:
/// nếu việc tách chunk khiến chuỗi che bí mật khác với khi che trên toàn khối (`fullText`),
/// trả `None` để hủy phát hành thay vì rò rỉ bí mật vắt qua ranh giới chunk!
pub fn render_advisor_delta_chunks(
    delta: &[TranscriptMsg],
    obfuscator: &SecretObfuscator,
    wip: bool,
) -> Option<Vec<String>> {
    let mut chunks: Vec<String> = delta.iter().filter_map(format_msg_for_advisor).collect();
    if chunks.is_empty() {
        return None;
    }

    let full_text = chunks.join("\n");
    let obfuscated_full = obfuscator.obfuscate(&full_text);
    let individually: Vec<String> = chunks.iter().map(|c| obfuscator.obfuscate(c)).collect();
    if obfuscated_full != individually.join("\n") {
        return None;
    }

    chunks = individually;
    chunks[0] = format!("### Session update\n\n{}", chunks[0]);
    if wip {
        let last = chunks.last_mut()?;
        last.push_str("\n\n---\n\n[in progress — more steps follow]");
    }
    Some(chunks)
}

/// Giao ước mô phỏng mô hình cố vấn độc lập thứ hai.
pub trait AdvisorModel {
    /// Đánh giá các chunk đã che bí mật; trả `Ok(Some((mức, lời_khuyên)))`, `Ok(None)` nếu sạch, hoặc `Err`.
    fn review(&self, chunks: &[String]) -> Result<Option<(AdvisorSeverity, String)>, String>;
}

/// Kết quả quan sát một lượt của `AdvisorWatcher`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdvisorTurnOutcome {
    Clean,
    Noted(AdvisorNote),
    DuplicateSuppressed,
    RedactionAborted,
    RolledBackOnError {
        error: String,
        retained_notes: usize,
    },
}

/// Bộ giám sát cố vấn hai mô hình có loop-guard, emission-guard & rollback sạch khi lỗi.
#[derive(Debug, Clone)]
pub struct AdvisorWatcher {
    notes: Vec<AdvisorNote>,
    consecutive_failures: u32,
    max_consecutive_failures: u32,
    last_note_fingerprint: Option<u64>,
}

impl Default for AdvisorWatcher {
    fn default() -> Self {
        Self::new(3)
    }
}

impl AdvisorWatcher {
    /// Khởi tạo `AdvisorWatcher` với ngưỡng lỗi liên tiếp tối đa trước khi ngắt.
    pub fn new(max_consecutive_failures: u32) -> Self {
        Self {
            notes: Vec::new(),
            consecutive_failures: 0,
            max_consecutive_failures: max_consecutive_failures.max(1),
            last_note_fingerprint: None,
        }
    }

    /// Quan sát lượt mới: tách delta, kiểm tra che bí mật, gọi mô hình cố vấn và rollback nếu lỗi.
    pub fn observe_turn(
        &mut self,
        delta: &[TranscriptMsg],
        model: &dyn AdvisorModel,
        obfuscator: &SecretObfuscator,
        wip: bool,
        turn: u32,
    ) -> AdvisorTurnOutcome {
        let checkpoint_notes_len = self.notes.len();
        let checkpoint_fp = self.last_note_fingerprint;

        let Some(chunks) = render_advisor_delta_chunks(delta, obfuscator, wip) else {
            self.notes.truncate(checkpoint_notes_len);
            self.last_note_fingerprint = checkpoint_fp;
            return AdvisorTurnOutcome::RedactionAborted;
        };

        if self.consecutive_failures >= self.max_consecutive_failures {
            return AdvisorTurnOutcome::RolledBackOnError {
                error: "advisor watchdog đang mở cầu dao do lỗi liên tiếp".to_string(),
                retained_notes: self.notes.len(),
            };
        }

        match model.review(&chunks) {
            Ok(None) => {
                self.consecutive_failures = 0;
                AdvisorTurnOutcome::Clean
            }
            Ok(Some((severity, message))) => {
                self.consecutive_failures = 0;
                let fp = fnv1a_64(message.as_bytes());
                if self.last_note_fingerprint == Some(fp) {
                    return AdvisorTurnOutcome::DuplicateSuppressed;
                }
                let note = AdvisorNote {
                    severity,
                    message,
                    turn,
                };
                self.last_note_fingerprint = Some(fp);
                self.notes.push(note.clone());
                AdvisorTurnOutcome::Noted(note)
            }
            Err(error) => {
                // Rollback sạch mọi trạng thái tạm thời mà không làm hỏng bản ghi chính.
                self.notes.truncate(checkpoint_notes_len);
                self.last_note_fingerprint = checkpoint_fp;
                self.consecutive_failures += 1;
                AdvisorTurnOutcome::RolledBackOnError {
                    error,
                    retained_notes: self.notes.len(),
                }
            }
        }
    }

    /// Danh sách các ghi chú đã cam kết thành công.
    pub fn notes(&self) -> &[AdvisorNote] {
        &self.notes
    }

    /// Số lần lỗi liên tiếp hiện tại của cố vấn.
    pub const fn consecutive_failures(&self) -> u32 {
        self.consecutive_failures
    }
}

// ============================================================================
// BƯỚC 7: `StablePrefix`, `LiveSteeringChannel`, `SpeculativeCoordinator` & `MockOmpHost`
// ============================================================================

/// Khai báo công cụ gắn thứ tự trình bày cố định (`builtin-names.ts`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolDecl {
    pub name: String,
    pub description: String,
    pub schema_json: String,
    pub presentation_order: u32,
}

/// Tiền tố bất biến đóng băng system prompt + danh sách công cụ đã chuẩn hóa thứ tự
/// (`append-only-context.ts`) nhằm tối đa hóa tỉ lệ trúng KV-cache phía nhà cung cấp.
#[derive(Debug, Clone, Default)]
pub struct StablePrefix {
    fingerprint: Option<u64>,
    version: u32,
    last_prompt_segments: Vec<String>,
    canonical_tool_keys: Vec<String>,
    canonical_tool_names: Vec<String>,
}

impl StablePrefix {
    /// Tạo `StablePrefix` chưa dựng.
    pub fn new() -> Self {
        Self::default()
    }

    /// Dựng hoặc đối chiếu fast-path; trả về `true` nếu tiền tố thực sự đổi (cache miss),
    /// trả về `false` nếu khớp hoàn toàn tiền tố đã đóng băng (cache hit).
    pub fn build(&mut self, system_segments: &[String], tools: &[ToolDecl]) -> bool {
        let mut sorted_tools: Vec<&ToolDecl> = tools.iter().collect();
        sorted_tools.sort_by(|a, b| {
            (a.presentation_order, a.name.as_str()).cmp(&(b.presentation_order, b.name.as_str()))
        });
        let tool_keys: Vec<String> = sorted_tools
            .iter()
            .map(|t| format!("{}\0{}\0{}", t.name, t.description, t.schema_json))
            .collect();

        if self.fingerprint.is_some()
            && self.last_prompt_segments == system_segments
            && self.canonical_tool_keys == tool_keys
        {
            return false;
        }

        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for seg in system_segments {
            h ^= fnv1a_64(seg.as_bytes());
            h = h.rotate_left(9);
        }
        for k in &tool_keys {
            h ^= fnv1a_64(k.as_bytes());
            h = h.rotate_left(13);
        }
        self.fingerprint = Some(h);
        self.version += 1;
        self.last_prompt_segments = system_segments.to_vec();
        self.canonical_tool_keys = tool_keys;
        self.canonical_tool_names = sorted_tools.iter().map(|t| t.name.clone()).collect();
        true
    }

    /// Vô hiệu hóa tiền tố đã đóng băng (ví dụ khi nối thêm máy chủ MCP mới).
    pub fn invalidate(&mut self) {
        self.fingerprint = None;
    }

    /// Vân tay 64-bit hiện tại của tiền tố.
    pub const fn fingerprint(&self) -> Option<u64> {
        self.fingerprint
    }

    /// Phiên bản tiền tố tăng đơn điệu mỗi lần build miss.
    pub const fn version(&self) -> u32 {
        self.version
    }

    /// Danh sách tên công cụ theo đúng thứ tự chính tắc đã sắp xếp.
    pub fn canonical_tool_names(&self) -> &[String] {
        &self.canonical_tool_names
    }
}

/// Kết quả yêu cầu chèn live-steering giữa chừng dòng phản hồi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LiveClaimOutcome {
    /// Hàng rỗng không có thông điệp mới.
    Empty,
    /// Đã có phần tử bị hoãn (`deferred`), từ chối nhận live để bảo toàn thứ tự FIFO.
    BlockedByDeferred,
    /// Nhà cung cấp chấp nhận đưa ngay vào lượt đang stream (`accepted`).
    AcceptedLive(String),
    /// Chuyển sang hàng hoãn để bơm tại biên lượt tiếp theo (`deferred`).
    DeferredToBoundary(String),
}

/// Kênh điều hướng trực tiếp giữa luồng (`live-steering.ts`):
/// cưỡng chế bất biến thứ tự: một khi đã có thông điệp bị đưa vào `deferred`, mọi thông
/// điệp đến sau tuyệt đối không được nhảy cóc vào `accepted` trước phần tử đang đợi.
#[derive(Debug, Clone, Default)]
pub struct LiveSteeringChannel {
    queue: VecDeque<TranscriptMsg>,
    accepted: Vec<TranscriptMsg>,
    deferred: Vec<TranscriptMsg>,
}

impl LiveSteeringChannel {
    /// Tạo kênh điều hướng trống.
    pub fn new() -> Self {
        Self::default()
    }

    /// Đưa thông điệp steering từ người dùng vào hàng đợi.
    pub fn enqueue(&mut self, msg: TranscriptMsg) {
        self.queue.push_back(msg);
    }

    /// Chỉ được phép đánh thức/bơm live khi chưa có phần tử nào nằm ở `deferred`.
    pub fn can_accept_live(&self) -> bool {
        self.deferred.is_empty()
    }

    /// Cố gắng giao một thông điệp cho lượt phản hồi đang phát.
    pub fn try_claim_live(&mut self, provider_accepts: bool) -> LiveClaimOutcome {
        if !self.deferred.is_empty() {
            return LiveClaimOutcome::BlockedByDeferred;
        }
        let Some(msg) = self.queue.pop_front() else {
            return LiveClaimOutcome::Empty;
        };
        let label = match &msg {
            TranscriptMsg::User { id, .. } => id.clone(),
            _ => "non-user".to_string(),
        };
        let is_user = matches!(msg, TranscriptMsg::User { .. });
        if provider_accepts && is_user {
            self.accepted.push(msg);
            LiveClaimOutcome::AcceptedLive(label)
        } else {
            self.deferred.push(msg);
            LiveClaimOutcome::DeferredToBoundary(label)
        }
    }

    /// Kết xuất tất cả thông điệp sau khi lượt kết thúc: `accepted`, rồi `deferred`, rồi phần còn lại trong `queue`.
    pub fn drain_ordered(&mut self) -> Vec<TranscriptMsg> {
        let mut out =
            Vec::with_capacity(self.accepted.len() + self.deferred.len() + self.queue.len());
        out.append(&mut self.accepted);
        out.append(&mut self.deferred);
        while let Some(rest) = self.queue.pop_front() {
            out.push(rest);
        }
        out
    }

    /// Xem các thông điệp đã vào `accepted`.
    pub fn accepted(&self) -> &[TranscriptMsg] {
        &self.accepted
    }

    /// Xem các thông điệp đang chờ ở `deferred`.
    pub fn deferred(&self) -> &[TranscriptMsg] {
        &self.deferred
    }
}

/// Trạng thái một phiên thực thi suy đoán theo luồng (`speculative-execution.ts`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpeculativeStatus {
    Pending,
    Committed,
    Discarded,
}

/// Phiên đọc suy đoán mở sớm khi tham số tool call đang truyền dở.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpeculativeSession {
    pub tool_call_id: String,
    pub tool_name: String,
    pub planned_canonical_args: String,
    pub cached_output: String,
    pub status: SpeculativeStatus,
}

/// Quyết định đối soát sau khi hook/biến đổi tham số kết thúc.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReconcileDecision {
    Committed {
        tool_call_id: String,
        cached_output: String,
    },
    Discarded {
        tool_call_id: String,
        reason: String,
    },
}

/// Bộ điều phối thực thi suy đoán cho các thao tác chỉ đọc an toàn (`SpeculativeOperationCoordinator`).
#[derive(Debug, Clone, Default)]
pub struct SpeculativeCoordinator {
    sessions: BTreeMap<String, SpeculativeSession>,
}

impl SpeculativeCoordinator {
    /// Tạo bộ điều phối trống.
    pub fn new() -> Self {
        Self::default()
    }

    /// Mở một phiên suy đoán chỉ đọc với `planned_args` đã được chuẩn hóa `canonical_json`.
    pub fn launch_speculative(
        &mut self,
        tool_call_id: impl Into<String>,
        tool_name: impl Into<String>,
        planned_args: &JsonValue,
        read_fn: impl FnOnce(&JsonValue) -> String,
    ) -> Result<(), CanonicalJsonError> {
        let id = tool_call_id.into();
        if self.sessions.contains_key(&id) {
            return Ok(());
        }
        let planned_canonical_args = canonical_json(planned_args)?;
        let cached_output = read_fn(planned_args);
        self.sessions.insert(
            id.clone(),
            SpeculativeSession {
                tool_call_id: id,
                tool_name: tool_name.into(),
                planned_canonical_args,
                cached_output,
                status: SpeculativeStatus::Pending,
            },
        );
        Ok(())
    }

    /// Đối soát với tập lệnh gọi công cụ cuối cùng bằng `canonical_json`:
    /// chỉ commit kết quả cached khi tham số cuối khớp từng byte chính tắc; nếu hook sửa hoặc
    /// xóa lệnh gọi, hủy phiên suy đoán để vòng thực thi chuẩn chạy lại an toàn.
    pub fn reconcile_final_calls(
        &mut self,
        final_calls: &BTreeMap<String, JsonValue>,
    ) -> Result<Vec<ReconcileDecision>, CanonicalJsonError> {
        let mut decisions = Vec::new();
        for (id, session) in &mut self.sessions {
            let Some(final_args) = final_calls.get(id) else {
                session.status = SpeculativeStatus::Discarded;
                decisions.push(ReconcileDecision::Discarded {
                    tool_call_id: id.clone(),
                    reason: "final tool call missing".to_string(),
                });
                continue;
            };
            let final_canon = canonical_json(final_args)?;
            if final_canon == session.planned_canonical_args {
                session.status = SpeculativeStatus::Committed;
                decisions.push(ReconcileDecision::Committed {
                    tool_call_id: id.clone(),
                    cached_output: session.cached_output.clone(),
                });
            } else {
                session.status = SpeculativeStatus::Discarded;
                decisions.push(ReconcileDecision::Discarded {
                    tool_call_id: id.clone(),
                    reason: "final arguments diverged from speculative plan".to_string(),
                });
            }
        }
        Ok(decisions)
    }

    /// Số phiên suy đoán đang theo dõi.
    pub fn sessions_count(&self) -> usize {
        self.sessions.len()
    }

    /// Lấy thông tin một phiên suy đoán theo `tool_call_id`.
    pub fn get_session(&self, id: &str) -> Option<&SpeculativeSession> {
        self.sessions.get(id)
    }
}

/// Bộ máy chủ giả lập tích hợp đủ cả 7 phân hệ Oh-My-Pi thuần `std` để chạy trình diễn tất định.
pub struct MockOmpHost {
    pub clock: VirtualClock,
    pub vfs: InMemoryVfs,
    pub store: EditSnapshotStore,
    pub url_env: UrlEnv,
    pub router: InternalUrlRouter,
    pub staged_queue: StagedActionQueue,
    pub ttsr_state: TtsrState,
    pub advisor: AdvisorWatcher,
    pub stable_prefix: StablePrefix,
    pub steering: LiveSteeringChannel,
    pub speculative: SpeculativeCoordinator,
}

impl Default for MockOmpHost {
    fn default() -> Self {
        Self::new(1_765_000_000_000)
    }
}

impl MockOmpHost {
    /// Khởi tạo `MockOmpHost` tại thời điểm ảo `start_ms`.
    pub fn new(start_ms: u64) -> Self {
        Self {
            clock: VirtualClock::new(start_ms),
            vfs: InMemoryVfs::new(),
            store: EditSnapshotStore::new(),
            url_env: UrlEnv::default(),
            router: InternalUrlRouter::with_builtin_schemes(),
            staged_queue: StagedActionQueue::new(),
            ttsr_state: TtsrState::new(ContextMode::Discard),
            advisor: AdvisorWatcher::new(3),
            stable_prefix: StablePrefix::new(),
            steering: LiveSteeringChannel::new(),
            speculative: SpeculativeCoordinator::new(),
        }
    }
}

struct MockDeterministicJudge;
impl TtsrJudge for MockDeterministicJudge {
    fn evaluate_batch(
        &self,
        _subject: &str,
        content: &str,
        questions: &BTreeMap<String, String>,
    ) -> Result<BTreeMap<String, f64>, String> {
        let mut out = BTreeMap::new();
        for key in questions.keys() {
            let score = if content.contains("TODO(sec)") {
                0.85
            } else {
                0.2
            };
            out.insert(key.clone(), score);
        }
        Ok(out)
    }
}

struct MockDeterministicAdvisor;
impl AdvisorModel for MockDeterministicAdvisor {
    fn review(&self, chunks: &[String]) -> Result<Option<(AdvisorSeverity, String)>, String> {
        if chunks.iter().any(|c| c.contains("Arc::<str>")) {
            Ok(Some((
                AdvisorSeverity::Aside,
                "Giữ nguyên tối ưu hóa không cấp phát lặp với Arc::<str>".to_string(),
            )))
        } else {
            Ok(Some((
                AdvisorSeverity::Concern,
                "Bổ sung test bao phủ đường dẫn lỗi".to_string(),
            )))
        }
    }
}

/// Báo cáo chạy mô phỏng tích hợp toàn bộ 7 bước.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SimulationReport {
    pub hashline_recovered: bool,
    pub ttsr_rolled_back_len: usize,
    pub ttsr_user_preserved: bool,
    pub pr_write_blocked: bool,
    pub staged_preview_clean: bool,
    pub cow_merge_clean: bool,
    pub conflict_resolved: bool,
    pub advisor_notes: usize,
    pub prefix_cache_hit: bool,
    pub speculative_committed: usize,
    pub final_vfs_digest: u64,
    pub finished_at_ms: u64,
}

/// Chạy kịch bản tích hợp 7 bước từ đầu đến cuối hoàn toàn offline và tất định.
pub fn run_full_simulation(start_ms: u64) -> SimulationReport {
    let mut host = MockOmpHost::new(start_ms);

    // 1. Hashline v2: đọc, chỉnh bằng PUT/CUT/@reg/N*, rồi phục hồi stale tag.
    let initial_lib = "fn greet() {\n    let s = Box::leak(\"hi\".to_string().into_boxed_str());\n    println!(\"{s}\");\n}\n\nfn helper() -> i32 {\n    42\n}\n";
    let initial_notes = "// notes\n";
    host.vfs.write_file("src/lib.rs", initial_lib);
    host.vfs.write_file("NOTES.md", initial_notes);
    let tag_lib = host.store.record_snapshot("src/lib.rs", initial_lib, None);
    let tag_notes = host.store.record_snapshot("NOTES.md", initial_notes, None);

    let patch_src = format!(
        "[src/lib.rs#{tag_lib}]\nCUT 6* @helper_fn\n[NOTES.md#{tag_notes}]\nPUT >$ @helper_fn\nPUT >$\n+moved"
    );
    let parsed = parse_hashline(&patch_src).expect("patch hợp lệ");
    let staged = stage_patch(&parsed, &host.vfs, &host.store, &BraceIndentBlockResolver)
        .expect("stage hợp lệ");
    commit_staged_patch(&mut host.vfs, &mut host.store, &patch_src, staged).expect("commit hợp lệ");

    // Tạo một bản vá dùng tag cũ `tag_lib` sau khi file đã bị chèn comment ở đầu -> tự phục hồi dòng!
    let live_before_stale = host.vfs.get("src/lib.rs").expect("có file").to_string();
    let shifted = format!("// header\n{live_before_stale}");
    host.vfs.write_file("src/lib.rs", &shifted);
    let stale_tag = compute_file_tag(&live_before_stale);
    host.store
        .record_snapshot("src/lib.rs", &live_before_stale, None);
    let stale_patch_str = format!("[src/lib.rs#{stale_tag}]\nPUT 3.=3:\n+    println!(\"ok\");");
    let stale_parsed = parse_hashline(&stale_patch_str).expect("parse stale");
    let recovered = stage_patch(
        &stale_parsed,
        &host.vfs,
        &host.store,
        &BraceIndentBlockResolver,
    )
    .expect("relocate_lines phải phục hồi an toàn");
    let hashline_recovered = !recovered.warnings.is_empty();
    commit_staged_patch(&mut host.vfs, &mut host.store, &stale_patch_str, recovered)
        .expect("commit stale recovery");

    // 2. TTSR 3 tầng + rollback bảo toàn user turn + compaction-surviving record.
    let rules = vec![
        TtsrRule {
            name: "no-box-leak".to_string(),
            scope: RuleScope::Text,
            kind: TtsrRuleKind::StreamPattern {
                literal_or_prefix: "Box::leak".to_string(),
                traits: analyze_condition("Box::leak"),
            },
            interrupt: true,
            repeat: RepeatPolicy::Once,
            reminder: "Dùng Arc::<str> thay cho Box::leak".to_string(),
        },
        TtsrRule {
            name: "todo-sec-audit".to_string(),
            scope: RuleScope::Text,
            kind: TtsrRuleKind::Judged {
                question: "Mã có chứa TODO bảo mật chưa xử lý không?".to_string(),
                prefilter_keyword: Some("TODO".to_string()),
            },
            interrupt: false,
            repeat: RepeatPolicy::Once,
            reminder: "Rà soát TODO(sec)".to_string(),
        },
    ];
    let ttsr_ctx = TtsrMatchContext {
        stream_key: "msg-1".to_string(),
        source: StreamSource::Text,
    };
    let (s1, dec1) = feed_ttsr_delta(
        host.ttsr_state,
        &rules,
        &ttsr_ctx,
        "let x = Box::leak(\"demo\".into());\n",
        false,
    );
    host.ttsr_state = s1;
    let transcript = vec![
        TranscriptMsg::User {
            id: "u1".to_string(),
            content: "Sửa lib.rs".to_string(),
            queued_live: false,
        },
        TranscriptMsg::Assistant {
            id: "a1".to_string(),
            text: "Box::leak".to_string(),
            tool_calls: vec![ToolCallSpec {
                id: "tc1".to_string(),
                name: "read".to_string(),
                args: JsonValue::Null,
            }],
            aborted_empty: false,
        },
        TranscriptMsg::ToolResult {
            tool_call_id: "tc1".to_string(),
            tool_name: "read".to_string(),
            output: "ok".to_string(),
            is_error: false,
        },
        TranscriptMsg::DeveloperNotice {
            attribution: "agent".to_string(),
            content: "hook".to_string(),
        },
        TranscriptMsg::User {
            id: "u2".to_string(),
            content: "Nhớ giữ format!".to_string(),
            queued_live: true,
        },
    ];
    let mut rolled_back = transcript.clone();
    if let TtsrDecision::InterruptAndRollback { rules: hit, .. } = dec1 {
        let names: Vec<String> = hit.iter().map(|r| r.rule_name.clone()).collect();
        host.ttsr_state.record_injection(names.clone(), 2);
        rolled_back = rollback_and_inject(
            &transcript,
            1,
            TranscriptMsg::Custom {
                custom_type: "ttsr-injection".to_string(),
                content: "Tránh Box::leak".to_string(),
                rules: names,
            },
        );
    }
    let ttsr_user_preserved = rolled_back
        .iter()
        .any(|m| matches!(m, TranscriptMsg::User { id, .. } if id == "u2"));
    let _judge_dec = judge_rules(
        &host.ttsr_state,
        &rules,
        &MockDeterministicJudge,
        "reply",
        "TODO(sec): kiểm tra khóa",
    )
    .expect("judge OK");

    // 3. InternalUrlRouter & 4. Staged Preview/Resolve.
    host.url_env
        .skills
        .insert("rust-fp".to_string(), "# Rust FP Skill".to_string());
    host.url_env.pull_requests.insert(
        "42".to_string(),
        PullRequestRecord {
            id: "42".to_string(),
            title: "Hashline v2".to_string(),
            author: "omp".to_string(),
            diff_summary: "+200 -10".to_string(),
        },
    );
    let pr_write_blocked = matches!(
        host.router.write("pr://42", "tamper", &mut host.url_env),
        Err(UriError::ImmutableScheme(_))
    );
    host.router
        .write("memory://note1", "Arc::<str> preferred", &mut host.url_env)
        .expect("ghi memory OK");

    let ast_rule = AstEditRule {
        pattern: "Box::leak($X)".to_string(),
        replacement: "Arc::<str>::from($X)".to_string(),
    };
    let digest_before = host.vfs.digest();
    let _prev = preview_ast_edit(
        &mut host.staged_queue,
        &host.vfs,
        &["src/lib.rs"],
        &ast_rule,
        "Thay Box::leak bằng Arc::<str>::from",
    )
    .expect("preview OK");
    let staged_preview_clean = host.vfs.digest() == digest_before && host.staged_queue.is_pending();
    resolve_staged_action(&mut host.staged_queue, &mut host.vfs, "Tuân thủ TTSR")
        .expect("resolve OK");

    // 5. CoW WorkspaceOverlay + Workpool + YieldSchema.
    let mut base_tree = BTreeMap::new();
    base_tree.insert("a.rs".to_string(), "line1\nline2\nline3".to_string());
    base_tree.insert("b.rs".to_string(), "b1".to_string());

    let mut ov1 = WorkspaceOverlay::new(base_tree.clone());
    ov1.write("a.rs", "line1-w1\nline2\nline3");
    let mut ov2 = WorkspaceOverlay::new(base_tree.clone());
    ov2.write("b.rs", "b1-w2");
    let merge_ok = merge_overlays(&base_tree, &[ov1.into_delta("w1"), ov2.into_delta("w2")]);
    let cow_merge_clean = merge_ok.clean;

    let mut ov_c1 = WorkspaceOverlay::new(base_tree.clone());
    ov_c1.write("a.rs", "line1-c1\nline2\nline3");
    let mut ov_c2 = WorkspaceOverlay::new(base_tree.clone());
    ov_c2.write("a.rs", "line1-c2\nline2\nline3");
    let merge_conf = merge_overlays(
        &base_tree,
        &[ov_c1.into_delta("c1"), ov_c2.into_delta("c2")],
    );
    for c in merge_conf.conflicts {
        host.url_env.conflicts.insert(c.id.clone(), c);
    }
    host.router
        .write("conflict://1", "@theirs", &mut host.url_env)
        .expect("giải xung đột qua conflict://");
    let conflict_resolved = host
        .router
        .read("conflict://1/resolved", &host.url_env)
        .is_ok();

    let mut pool = Workpool::new("audit-pool", 2);
    pool.enqueue("job-1", "inspect src/lib.rs");
    let _assigned = pool.dispatch_ready();
    let schema = YieldSchema {
        fields: BTreeMap::from([(
            "summary".to_string(),
            YieldFieldSpec {
                kind: YieldType::Str,
                required: true,
            },
        )]),
    };
    let mut yield_map = BTreeMap::new();
    yield_map.insert("summary".to_string(), JsonValue::Str("clean".to_string()));
    let mut w_ov = WorkspaceOverlay::new(base_tree);
    w_ov.write("c.rs", "// audited");
    pool.complete_item("job-1", JsonValue::Object(yield_map), &schema, w_ov)
        .expect("yield hợp lệ");
    for (wid, y) in pool.yields() {
        host.url_env.agent_yields.insert(wid.clone(), y.clone());
    }

    // 6. AdvisorWatcher & 7. StablePrefix / LiveSteeringChannel / SpeculativeCoordinator.
    let obf = SecretObfuscator::new().with_prefix("sk-secret-");
    let advisor_delta = vec![TranscriptMsg::Assistant {
        id: "a2".to_string(),
        text: "Đã chuyển sang Arc::<str>::from".to_string(),
        tool_calls: Vec::new(),
        aborted_empty: false,
    }];
    let _adv_out =
        host.advisor
            .observe_turn(&advisor_delta, &MockDeterministicAdvisor, &obf, false, 3);

    let sys = vec!["Bạn là Oh-My-Pi".to_string()];
    let tools = vec![
        ToolDecl {
            name: "edit".to_string(),
            description: "Hashline v2".to_string(),
            schema_json: "{}".to_string(),
            presentation_order: 2,
        },
        ToolDecl {
            name: "read".to_string(),
            description: "Đọc tệp".to_string(),
            schema_json: "{}".to_string(),
            presentation_order: 1,
        },
    ];
    let _miss = host.stable_prefix.build(&sys, &tools);
    let prefix_cache_hit = !host.stable_prefix.build(&sys, &tools);

    host.steering.enqueue(TranscriptMsg::User {
        id: "steer-1".to_string(),
        content: "Ưu tiên test".to_string(),
        queued_live: true,
    });
    let _claim = host.steering.try_claim_live(true);

    let mut arg_map = BTreeMap::new();
    arg_map.insert("path".to_string(), JsonValue::Str("src/lib.rs".to_string()));
    let planned = JsonValue::Object(arg_map);
    host.speculative
        .launch_speculative("sp-1", "read", &planned, |_| "cached-lib".to_string())
        .expect("speculative launch");
    let final_calls = BTreeMap::from([("sp-1".to_string(), planned)]);
    let rec = host
        .speculative
        .reconcile_final_calls(&final_calls)
        .expect("reconcile");
    let speculative_committed = rec
        .iter()
        .filter(|d| matches!(d, ReconcileDecision::Committed { .. }))
        .count();

    host.clock.advance(250);

    SimulationReport {
        hashline_recovered,
        ttsr_rolled_back_len: rolled_back.len(),
        ttsr_user_preserved,
        pr_write_blocked,
        staged_preview_clean,
        cow_merge_clean,
        conflict_resolved,
        advisor_notes: host.advisor.notes().len(),
        prefix_cache_hit,
        speculative_committed,
        final_vfs_digest: host.vfs.digest(),
        finished_at_ms: host.clock.now_ms(),
    }
}

fn main() {
    let r1 = run_full_simulation(1_765_000_000_000);
    let r2 = run_full_simulation(1_765_000_000_000);
    let replay_identical = r1 == r2;

    println!("mini-omp (ch117) — Mô phỏng clean-room Oh-My-Pi thuần std Rust 2024");
    println!(
        "hashline-v2: stale_recovered={} | ttsr: rolled_back_len={} user_preserved={}",
        r1.hashline_recovered, r1.ttsr_rolled_back_len, r1.ttsr_user_preserved
    );
    println!(
        "vfs-urls: pr_write_blocked={} conflict_resolved={} | staged_preview_clean={}",
        r1.pr_write_blocked, r1.conflict_resolved, r1.staged_preview_clean
    );
    println!(
        "cow-pool: merge_clean={} | advisor_notes={} | prefix_cache_hit={} spec_committed={}",
        r1.cow_merge_clean, r1.advisor_notes, r1.prefix_cache_hit, r1.speculative_committed
    );
    println!(
        "determinism: replay_identical={} vfs_digest={:016x} finished_at_ms={}",
        replay_identical, r1.final_vfs_digest, r1.finished_at_ms
    );
}

// ============================================================================
// 8. MA TRẬN 50 BÀI KIỂM THỬ ĐƠN VỊ (CHỨNG MINH ĐẠI SỐ & BẤT BIẾN HỆ THỐNG)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_store_with(
        path: &str,
        text: &str,
        seen: Option<BTreeSet<u32>>,
    ) -> (InMemoryVfs, EditSnapshotStore, SnapshotTag) {
        let mut vfs = InMemoryVfs::new();
        vfs.write_file(path, text);
        let mut store = EditSnapshotStore::new();
        let tag = store.record_snapshot(path, text, seen);
        (vfs, store, tag)
    }

    #[test]
    fn test_01_xxh32_and_compute_file_tag_whitespace_invariance() {
        let mut h = Xxh32::new(0);
        h.update(b"hello world");
        assert_eq!(h.digest(), 0xCEBB_6622);

        let clean = "fn a() {}\nfn b() {}\n";
        let noisy = "fn a() {}   \t\r\nfn b() {}  \n";
        assert_eq!(compute_file_tag(clean), compute_file_tag(noisy));
    }

    #[test]
    fn test_02_snapshot_tag_roundtrip_and_invalid_hex() {
        let tag = SnapshotTag::from_str("A1F9").expect("hex hợp lệ");
        assert_eq!(tag.to_string(), "A1F9");
        assert!(SnapshotTag::from_str("a1f9").is_err());
        assert!(SnapshotTag::from_str("A1F").is_err());
        assert!(SnapshotTag::from_str("ZZZZ").is_err());
    }

    #[test]
    fn test_03_parse_all_hashline_locators_and_file_ops() {
        let dsl = "\
*** Begin Patch
[a.rs#12AB]
PUT 1.=2:
+x
PUT 3*:
+fn z() {}
PUT <1:
+head
PUT >2:
+mid
PUT >3*:
+tail
PUT >$
+eof
CUT 4.=5 @reg_1
PUT <6 @reg_1
[b.rs#00FF]
REM
[c.rs#CAFE]
MV d.rs
*** End Patch";
        let patch = parse_hashline(dsl).expect("DSL chuẩn");
        assert_eq!(patch.files.len(), 3);
        assert_eq!(patch.files[0].hunks.len(), 8);
        assert_eq!(patch.files[1].hunks, vec![HashlineOp::RemoveFile]);
        assert_eq!(
            patch.files[2].hunks,
            vec![HashlineOp::MoveFile {
                dest: "d.rs".to_string()
            }]
        );
    }

    #[test]
    fn test_04_parse_rejects_inverted_range_and_empty_body() {
        assert!(parse_hashline("[a.rs#ABCD]\nPUT 5.=2:\n+x").is_err());
        assert!(parse_hashline("[a.rs#ABCD]\nPUT 1.=2:\n").is_err());
        assert!(parse_hashline("PUT 1.=1:\n+x").is_err());
        assert!(parse_hashline("[a.rs#ABCD]\nCUT 1.=2 @bad!").is_err());
    }

    #[test]
    fn test_05_anonymous_cut_and_paste_eof() {
        let text = "line1\nline2\nline3\n";
        let (mut vfs, mut store, tag) = mk_store_with("f.txt", text, None);
        let patch_str = format!("[f.txt#{tag}]\nCUT 1.=1\nPUT >$");
        let parsed = parse_hashline(&patch_str).expect("parse ok");
        let staged =
            stage_patch(&parsed, &vfs, &store, &BraceIndentBlockResolver).expect("stage ok");
        commit_staged_patch(&mut vfs, &mut store, &patch_str, staged).expect("commit ok");
        assert_eq!(vfs.get("f.txt"), Some("line2\nline3\nline1\n"));
    }

    #[test]
    fn test_06_clipboard_transactional_rollback_on_later_error() {
        let mut vfs = InMemoryVfs::new();
        vfs.write_file("a.rs", "one\ntwo\n");
        let mut store = EditSnapshotStore::new();
        let tag_a = store.record_snapshot("a.rs", "one\ntwo\n", None);

        // File thứ hai không tồn tại -> stage_patch thất bại -> @saved không được rò rỉ vào store!
        let bad = format!("[a.rs#{tag_a}]\nCUT 1.=1 @saved\n[missing.rs#0000]\nPUT >$ @saved");
        let parsed = parse_hashline(&bad).expect("parse ok");
        let err = stage_patch(&parsed, &vfs, &store, &BraceIndentBlockResolver).unwrap_err();
        assert!(matches!(err, EditError::FileNotFound(_)));
        assert!(!store.clipboard().named.contains_key("saved"));
        assert_eq!(vfs.get("a.rs"), Some("one\ntwo\n"));
    }

    #[test]
    fn test_07_block_resolver_brace_with_doc_comments_and_attrs() {
        let code = [
            "/// Tài liệu",
            "#[inline]",
            "fn demo() {",
            "    let a = \"}\";",
            "    if true {",
            "        println!(\"{a}\");",
            "    }",
            "}",
            "fn next() {}",
        ];
        let span = BraceIndentBlockResolver
            .resolve_block(&code, 3)
            .expect("resolve block");
        assert_eq!(span, BlockSpan { start: 1, end: 8 });
    }

    #[test]
    fn test_08_block_resolver_python_indent_and_failure_hints() {
        let py = [
            "def outer():",
            "    x = 1",
            "    return x",
            "",
            "def second():",
            "    pass",
        ];
        let span = BraceIndentBlockResolver
            .resolve_block(&py, 1)
            .expect("indent block");
        assert_eq!(span, BlockSpan { start: 1, end: 3 });

        let err = BraceIndentBlockResolver
            .resolve_block(&py, 2)
            .expect_err("dòng 2 không mở khối");
        assert_eq!(err.hint_enclosing, Some(BlockSpan { start: 1, end: 3 }));
        assert_eq!(err.hint_next_block, Some(5));
    }

    #[test]
    fn test_09_seen_lines_provenance_guard_and_retired_restoration() {
        let text = "l1\nl2\nl3\nl4\nl5\n";
        let mut vfs = InMemoryVfs::new();
        vfs.write_file("s.rs", text);
        let mut store = EditSnapshotStore::with_limits(1, 8);
        let seen_12 = BTreeSet::from([1, 2]);
        let tag = store.record_snapshot("s.rs", text, Some(seen_12));

        // Chạm vào dòng 4 chưa từng đọc -> từ chối!
        let bad_patch = parse_hashline(&format!("[s.rs#{tag}]\nPUT 4.=4:\n+hack")).expect("parse");
        let err = stage_patch(&bad_patch, &vfs, &store, &BraceIndentBlockResolver).unwrap_err();
        assert!(matches!(err, EditError::UnseenLines { ref lines, .. } if lines == &[4]));

        // Đẩy phiên bản khác để evict bản đầu sang RetiredProvenance.
        store.record_snapshot("s.rs", "other\n", None);
        // Đọc lại bản đầu với chỉ dòng 4 -> phải khôi phục cả 1, 2 từ retired provenance!
        let tag_again = store.record_snapshot("s.rs", text, Some(BTreeSet::from([4])));
        assert_eq!(tag_again, tag);
        let snap = store.find_by_tag("s.rs", tag).expect("có snap");
        let seen = snap.seen_lines.as_ref().expect("có seen");
        assert!(seen.contains(&1) && seen.contains(&2) && seen.contains(&4));
    }

    #[test]
    fn test_10_noop_hard_limit_blocks_on_third_repeat() {
        let text = "alpha\nbeta\n";
        let (mut vfs, mut store, tag) = mk_store_with("n.txt", text, None);
        let raw = format!("[n.txt#{tag}]\nPUT 1.=1:\n+alpha");
        let parsed = parse_hashline(&raw).expect("parse");

        for attempt in 1..=2 {
            let s = stage_patch(&parsed, &vfs, &store, &BraceIndentBlockResolver).expect("stage");
            assert!(s.is_noop);
            commit_staged_patch(&mut vfs, &mut store, &raw, s)
                .unwrap_or_else(|_| panic!("attempt {attempt} must not trip hard limit yet"));
        }
        let s3 = stage_patch(&parsed, &vfs, &store, &BraceIndentBlockResolver).expect("stage 3");
        let err = commit_staged_patch(&mut vfs, &mut store, &raw, s3).unwrap_err();
        assert!(matches!(
            err,
            EditError::NoopLimitExceeded {
                count: NOOP_HARD_LIMIT,
                ..
            }
        ));
    }

    #[test]
    fn test_11_relocate_lines_exact_changed_removed_classification() {
        let prev = "a\nb\nc\nd\ne";
        let curr = "x\na\nb_mod\nc\ne";
        let relocs = relocate_lines(prev, curr, &[1, 2, 3, 4, 5]);
        assert_eq!(relocs[0], Relocation::Exact(2));
        assert!(matches!(relocs[1], Relocation::Changed(_)));
        assert_eq!(relocs[2], Relocation::Exact(4));
        assert!(matches!(relocs[3], Relocation::Removed(_)));
        assert_eq!(relocs[4], Relocation::Exact(5));
    }

    #[test]
    fn test_12_stale_tag_recovery_succeeds_when_anchored_lines_exact() {
        let old_text = "fn f1() {}\nfn f2() {\n    let x = 1;\n}\n";
        let new_text = "// inserted\n// header\nfn f1() {}\nfn f2() {\n    let x = 1;\n}\n";
        let mut vfs = InMemoryVfs::new();
        vfs.write_file("r.rs", new_text);
        let mut store = EditSnapshotStore::new();
        let old_tag = store.record_snapshot("r.rs", old_text, None);

        let patch_old = parse_hashline(&format!("[r.rs#{old_tag}]\nPUT 3.=3:\n+    let x = 2;"))
            .expect("parse");
        let staged = stage_patch(&patch_old, &vfs, &store, &BraceIndentBlockResolver)
            .expect("dòng 3 cũ dời sang dòng 5 mới khớp chính xác");
        assert_eq!(staged.warnings.len(), 1);
        match &staged.ops[0] {
            StagedFileOp::Write { new_text, .. } => {
                assert!(new_text.contains("let x = 2;"));
                assert!(new_text.starts_with("// inserted\n// header\n"));
            }
            _ => panic!("expected Write"),
        }
    }

    #[test]
    fn test_13_stale_tag_recovery_rejects_when_target_changed_or_context_lost() {
        let old_text = "line1\ntarget\nline3\n";
        let new_text = "line1\ntarget_modified\nline3\n";
        let mut vfs = InMemoryVfs::new();
        vfs.write_file("m.rs", new_text);
        let mut store = EditSnapshotStore::new();
        let old_tag = store.record_snapshot("m.rs", old_text, None);

        let patch =
            parse_hashline(&format!("[m.rs#{old_tag}]\nPUT 2.=2:\n+updated")).expect("parse");
        let err = stage_patch(&patch, &vfs, &store, &BraceIndentBlockResolver).unwrap_err();
        assert!(matches!(
            err,
            EditError::StaleTargetModified { anchor: 2, .. }
        ));
    }

    #[test]
    fn test_14_boundary_echo_rejects_leading_and_trailing_echo() {
        let text = "ctx_above\nold_1\nold_2\nctx_below\n";
        let (vfs, store, tag) = mk_store_with("e.rs", text, None);
        // Echo dòng trên `ctx_above` và bỏ sót `old_2` -> từ chối!
        let bad =
            parse_hashline(&format!("[e.rs#{tag}]\nPUT 2.=3:\n+ctx_above\n+new_1")).expect("parse");
        let err = stage_patch(&bad, &vfs, &store, &BraceIndentBlockResolver).unwrap_err();
        assert!(matches!(
            err,
            EditError::AmbiguousBoundaryEcho {
                leading_echo: 1,
                ..
            }
        ));

        // Echo dòng dưới `ctx_below` -> từ chối!
        let bad_trail =
            parse_hashline(&format!("[e.rs#{tag}]\nPUT 2.=3:\n+new_1\n+ctx_below")).expect("parse");
        let err2 = stage_patch(&bad_trail, &vfs, &store, &BraceIndentBlockResolver).unwrap_err();
        assert!(matches!(
            err2,
            EditError::AmbiguousBoundaryEcho {
                trailing_echo: 1,
                ..
            }
        ));
    }

    #[test]
    fn test_15_overlapping_hunks_rejected_atomically_zero_partial_writes() {
        let text = "1\n2\n3\n4\n";
        let (vfs, store, tag) = mk_store_with("o.rs", text, None);
        let patch =
            parse_hashline(&format!("[o.rs#{tag}]\nPUT 1.=3:\n+x\nPUT 2.=4:\n+y")).expect("parse");
        let err = stage_patch(&patch, &vfs, &store, &BraceIndentBlockResolver).unwrap_err();
        assert!(matches!(err, EditError::InvalidTargetRange { .. }));
        assert_eq!(vfs.get("o.rs"), Some(text));
    }

    #[test]
    fn test_16_half_open_gap_after_and_range_adjacent_compose_cleanly() {
        let text = "a\nb\nc\n";
        let (mut vfs, mut store, tag) = mk_store_with("h.rs", text, None);
        let raw = format!("[h.rs#{tag}]\nPUT 1.=2:\n+X\nPUT >2:\n+AFTER_2");
        let patch = parse_hashline(&raw).expect("parse");
        let staged = stage_patch(&patch, &vfs, &store, &BraceIndentBlockResolver).expect("stage");
        commit_staged_patch(&mut vfs, &mut store, &raw, staged).expect("commit");
        assert_eq!(vfs.get("h.rs"), Some("X\nAFTER_2\nc\n"));
    }

    #[test]
    fn test_17_condition_traits_static_classification() {
        assert_eq!(
            analyze_condition("Box::leak"),
            ConditionTraits {
                slice_safe: true,
                line_local: true,
                monotonic: true,
            }
        );
        let cross = analyze_condition("foo\\s+bar");
        assert!(cross.slice_safe && !cross.line_local && cross.monotonic);

        let end_anchor = analyze_condition("secret$");
        assert!(!end_anchor.monotonic);

        let lookbehind = analyze_condition("(?<=a)b");
        assert!(!lookbehind.slice_safe && !lookbehind.line_local && !lookbehind.monotonic);
    }

    #[test]
    fn test_18_incremental_line_local_vs_geometric_rescan() {
        let rules = vec![
            TtsrRule {
                name: "local".to_string(),
                scope: RuleScope::Text,
                kind: TtsrRuleKind::StreamPattern {
                    literal_or_prefix: "FORBIDDEN".to_string(),
                    traits: analyze_condition("FORBIDDEN"),
                },
                interrupt: true,
                repeat: RepeatPolicy::Once,
                reminder: "no".to_string(),
            },
            TtsrRule {
                name: "multiline".to_string(),
                scope: RuleScope::Text,
                kind: TtsrRuleKind::StreamPattern {
                    literal_or_prefix: "a\nb".to_string(),
                    traits: analyze_condition("a\\nb"),
                },
                interrupt: false,
                repeat: RepeatPolicy::Once,
                reminder: "ml".to_string(),
            },
        ];
        let ctx = TtsrMatchContext {
            stream_key: "s1".to_string(),
            source: StreamSource::Text,
        };
        let s0 = TtsrState::new(ContextMode::Discard);
        let (s1, d1) = feed_ttsr_delta(s0, &rules, &ctx, "clean line\n", false);
        assert_eq!(d1, TtsrDecision::Allow);
        let buf = s1.streams.get("s1").expect("stream");
        assert_eq!(buf.settled_line_end, "clean line\n".len());

        let (s2, d2) = feed_ttsr_delta(s1, &rules, &ctx, "hit FORBIDDEN token", false);
        assert!(matches!(d2, TtsrDecision::InterruptAndRollback { .. }));
        assert_eq!(s2.streams.get("s1").unwrap().line_local_scans, 2);
    }

    #[test]
    fn test_19_scope_filtering_and_repeat_gap_cooldown() {
        let rule = TtsrRule {
            name: "rust-only".to_string(),
            scope: RuleScope::Tool {
                tool_name: Some("write".to_string()),
                path_suffix: Some(".rs".to_string()),
            },
            kind: TtsrRuleKind::StreamPattern {
                literal_or_prefix: "unwrap()".to_string(),
                traits: analyze_condition("unwrap()"),
            },
            interrupt: true,
            repeat: RepeatPolicy::CooldownTurns(DEFAULT_REPEAT_GAP),
            reminder: "Dùng expect hoặc ?".to_string(),
        };
        let md_ctx = TtsrMatchContext {
            stream_key: "t1".to_string(),
            source: StreamSource::Tool {
                name: "write".to_string(),
                file_path: Some("README.md".to_string()),
            },
        };
        assert!(!rule.scope.matches(&md_ctx));

        let rs_ctx = TtsrMatchContext {
            stream_key: "t2".to_string(),
            source: StreamSource::Tool {
                name: "write".to_string(),
                file_path: Some("src/main.rs".to_string()),
            },
        };
        assert!(rule.scope.matches(&rs_ctx));

        let mut st = TtsrState::new(ContextMode::Discard);
        st.current_turn = 1;
        assert!(st.is_rule_eligible(&rule));
        st.record_injection(vec!["rust-only".to_string()], 1);
        st.current_turn = 5;
        assert!(!st.is_rule_eligible(&rule));
        st.current_turn = 11;
        assert!(st.is_rule_eligible(&rule));
    }

    #[test]
    fn test_20_ast_pre_tool_hook_tier2() {
        let rules = vec![TtsrRule {
            name: "no-mem-leak".to_string(),
            scope: RuleScope::Tool {
                tool_name: Some("edit".to_string()),
                path_suffix: Some(".rs".to_string()),
            },
            kind: TtsrRuleKind::AstPattern {
                pattern: "Box::leak($X)".to_string(),
            },
            interrupt: true,
            repeat: RepeatPolicy::Once,
            reminder: "Không rò rỉ bộ nhớ tĩnh".to_string(),
        }];
        let st = TtsrState::new(ContextMode::Discard);
        let dec = check_ast_tool_call(&st, &rules, "edit", "src/app.rs", "let p = Box::leak(v);");
        assert!(matches!(dec, TtsrDecision::InterruptAndRollback { .. }));
        let ok = check_ast_tool_call(&st, &rules, "edit", "src/app.rs", "let p = Arc::new(v);");
        assert_eq!(ok, TtsrDecision::Allow);
    }

    #[test]
    fn test_21_batched_judge_tier3_threshold_0_7() {
        struct TableJudge;
        impl TtsrJudge for TableJudge {
            fn evaluate_batch(
                &self,
                _subject: &str,
                _content: &str,
                questions: &BTreeMap<String, String>,
            ) -> Result<BTreeMap<String, f64>, String> {
                assert_eq!(questions.len(), 2);
                Ok(BTreeMap::from([
                    ("q0".to_string(), 0.69),
                    ("q1".to_string(), 0.70),
                ]))
            }
        }
        let rules = vec![
            TtsrRule {
                name: "below-threshold".to_string(),
                scope: RuleScope::Text,
                kind: TtsrRuleKind::Judged {
                    question: "Q0?".to_string(),
                    prefilter_keyword: None,
                },
                interrupt: false,
                repeat: RepeatPolicy::Once,
                reminder: "r0".to_string(),
            },
            TtsrRule {
                name: "at-threshold".to_string(),
                scope: RuleScope::Text,
                kind: TtsrRuleKind::Judged {
                    question: "Q1?".to_string(),
                    prefilter_keyword: None,
                },
                interrupt: false,
                repeat: RepeatPolicy::Once,
                reminder: "r1".to_string(),
            },
        ];
        let st = TtsrState::new(ContextMode::Discard);
        let dec = judge_rules(&st, &rules, &TableJudge, "reply", "code").expect("ok");
        match dec {
            TtsrDecision::DeferNotice(list) => {
                assert_eq!(list.len(), 1);
                assert_eq!(list[0].rule_name, "at-threshold");
            }
            _ => panic!("expected DeferNotice"),
        }
    }

    #[test]
    fn test_22_rollback_and_inject_surgical_discard_preserves_user_turns() {
        let msgs = vec![
            TranscriptMsg::User {
                id: "u0".to_string(),
                content: "Lệnh trước".to_string(),
                queued_live: false,
            },
            TranscriptMsg::Assistant {
                id: "a0".to_string(),
                text: "ok".to_string(),
                tool_calls: vec![ToolCallSpec {
                    id: "old_tc".to_string(),
                    name: "read".to_string(),
                    args: JsonValue::Null,
                }],
                aborted_empty: false,
            },
            TranscriptMsg::ToolResult {
                tool_call_id: "old_tc".to_string(),
                tool_name: "read".to_string(),
                output: "kept".to_string(),
                is_error: false,
            },
            TranscriptMsg::Assistant {
                id: "a_bad".to_string(),
                text: "Box::leak".to_string(),
                tool_calls: vec![ToolCallSpec {
                    id: "bad_tc".to_string(),
                    name: "edit".to_string(),
                    args: JsonValue::Null,
                }],
                aborted_empty: false,
            },
            TranscriptMsg::ToolResult {
                tool_call_id: "bad_tc".to_string(),
                tool_name: "edit".to_string(),
                output: "orphan_risk".to_string(),
                is_error: false,
            },
            TranscriptMsg::DeveloperNotice {
                attribution: "agent".to_string(),
                content: "post-tool hook".to_string(),
            },
            TranscriptMsg::User {
                id: "u_queued".to_string(),
                content: "Follow-up từ user".to_string(),
                queued_live: true,
            },
            TranscriptMsg::Assistant {
                id: "a_aborted".to_string(),
                text: String::new(),
                tool_calls: Vec::new(),
                aborted_empty: true,
            },
        ];

        let inj = TranscriptMsg::Custom {
            custom_type: "ttsr-injection".to_string(),
            content: "Đừng dùng Box::leak".to_string(),
            rules: vec!["no-box-leak".to_string()],
        };
        let rolled = rollback_and_inject(&msgs, 3, inj);
        // Phải còn u0, a0, old_tc result, u_queued và injection (= 5 phần tử).
        assert_eq!(rolled.len(), 5);
        assert!(rolled.iter().any(|m| matches!(m, TranscriptMsg::ToolResult { tool_call_id, .. } if tool_call_id == "old_tc")));
        assert!(!rolled.iter().any(|m| matches!(m, TranscriptMsg::ToolResult { tool_call_id, .. } if tool_call_id == "bad_tc")));
        assert!(
            !rolled
                .iter()
                .any(|m| matches!(m, TranscriptMsg::DeveloperNotice { .. }))
        );
        assert!(
            rolled
                .iter()
                .any(|m| matches!(m, TranscriptMsg::User { id, .. } if id == "u_queued"))
        );
        assert!(
            matches!(rolled.last(), Some(TranscriptMsg::Custom { custom_type, .. }) if custom_type == "ttsr-injection")
        );
    }

    #[test]
    fn test_23_compaction_surviving_ttsr_injection_record() {
        let mut st = TtsrState::new(ContextMode::Discard);
        let once_rule = TtsrRule {
            name: "once-rule".to_string(),
            scope: RuleScope::Text,
            kind: TtsrRuleKind::StreamPattern {
                literal_or_prefix: "bad".to_string(),
                traits: analyze_condition("bad"),
            },
            interrupt: true,
            repeat: RepeatPolicy::Once,
            reminder: "rem".to_string(),
        };
        st.record_injection(vec!["once-rule".to_string()], 3);
        assert_eq!(st.compaction_surviving_records.len(), 1);
        // Dù tin nhắn cũ đã bị compaction cắt bỏ, bản ghi trong TtsrState vẫn chặn tiêm lại `Once`.
        assert!(!st.is_rule_eligible(&once_rule));
    }

    #[test]
    fn test_24_non_interrupting_rule_defers_until_final() {
        let rules = vec![TtsrRule {
            name: "soft-warn".to_string(),
            scope: RuleScope::Text,
            kind: TtsrRuleKind::StreamPattern {
                literal_or_prefix: "clone()".to_string(),
                traits: analyze_condition("clone()"),
            },
            interrupt: false,
            repeat: RepeatPolicy::Once,
            reminder: "Cân nhắc vay mượn".to_string(),
        }];
        let ctx = TtsrMatchContext {
            stream_key: "k".to_string(),
            source: StreamSource::Text,
        };
        let (s1, d1) = feed_ttsr_delta(TtsrState::default(), &rules, &ctx, "x.clone()", false);
        assert_eq!(d1, TtsrDecision::Allow);
        let (_s2, d2) = feed_ttsr_delta(s1, &rules, &ctx, ";", true);
        assert!(matches!(d2, TtsrDecision::DeferNotice(_)));
    }

    #[test]
    fn test_25_ast_edit_pattern_matching_with_capture() {
        let (out, cnt) = apply_ast_rule(
            "let a = Box::leak(foo);\nlet b = Box::leak(bar);",
            &AstEditRule {
                pattern: "Box::leak($X)".to_string(),
                replacement: "Arc::<str>::from($X)".to_string(),
            },
        );
        assert_eq!(cnt, 2);
        assert_eq!(
            out,
            "let a = Arc::<str>::from(foo);\nlet b = Arc::<str>::from(bar);"
        );
    }

    #[test]
    fn test_26_router_conflict_read_and_write_resolution() {
        let router = InternalUrlRouter::with_builtin_schemes();
        let mut env = UrlEnv::default();
        env.conflicts.insert(
            "1".to_string(),
            ConflictEntry {
                id: "1".to_string(),
                path: "src/lib.rs".to_string(),
                base: "base".to_string(),
                ours: "ours".to_string(),
                theirs: "theirs".to_string(),
                resolved: None,
            },
        );
        assert_eq!(
            router.read("conflict://1/ours", &env).unwrap().content,
            "ours"
        );
        assert_eq!(
            router.read("conflict://1/base", &env).unwrap().content,
            "base"
        );
        router.write("conflict://1", "@theirs", &mut env).unwrap();
        assert_eq!(
            router.read("conflict://1/resolved", &env).unwrap().content,
            "theirs"
        );
    }

    #[test]
    fn test_27_router_agent_dot_path_yield_lookup() {
        let router = InternalUrlRouter::with_builtin_schemes();
        let mut env = UrlEnv::default();
        let item = JsonValue::Object(BTreeMap::from([(
            "path".to_string(),
            JsonValue::Str("src/auth.rs".to_string()),
        )]));
        env.agent_yields.insert(
            "worker-1".to_string(),
            JsonValue::Object(BTreeMap::from([(
                "findings".to_string(),
                JsonValue::Array(vec![item]),
            )])),
        );
        let res = router
            .read("agent://worker-1/findings.0.path", &env)
            .expect("agent URI ok");
        assert_eq!(res.content, "src/auth.rs");
    }

    #[test]
    fn test_28_router_skill_and_memory_read_write() {
        let router = InternalUrlRouter::with_builtin_schemes();
        let mut env = UrlEnv::default();
        env.skills
            .insert("hashline".to_string(), "Dùng PUT/CUT".to_string());
        assert_eq!(
            router.read("skill://hashline", &env).unwrap().content,
            "Dùng PUT/CUT"
        );
        assert!(matches!(
            router.write("skill://hashline", "hack", &mut env),
            Err(UriError::ImmutableScheme(_))
        ));
        router
            .write("memory://arch/core", "FP pure", &mut env)
            .unwrap();
        assert_eq!(
            router.read("memory://arch/core", &env).unwrap().content,
            "FP pure"
        );
    }

    #[test]
    fn test_29_router_pr_read_and_immutable_write_rejection() {
        let router = InternalUrlRouter::with_builtin_schemes();
        let mut env = UrlEnv::default();
        env.pull_requests.insert(
            "99".to_string(),
            PullRequestRecord {
                id: "99".to_string(),
                title: "Add TTSR".to_string(),
                author: "can".to_string(),
                diff_summary: "+10 -2".to_string(),
            },
        );
        let pr = router.read("pr://99", &env).unwrap();
        assert!(pr.content.contains("Add TTSR"));
        assert!(matches!(
            router.write("pr://99", "overwrite", &mut env),
            Err(UriError::ImmutableScheme(_))
        ));
    }

    #[test]
    fn test_30_router_malformed_and_unknown_scheme_errors() {
        let router = InternalUrlRouter::with_builtin_schemes();
        let env = UrlEnv::default();
        assert!(matches!(
            router.read("not-a-uri", &env),
            Err(UriError::MalformedUri(_))
        ));
        assert!(matches!(
            router.read("ftp://host/file", &env),
            Err(UriError::UnknownScheme(_))
        ));
    }

    #[test]
    fn test_31_ast_edit_preview_leaves_vfs_untouched() {
        let mut vfs = InMemoryVfs::new();
        vfs.write_file("src/a.rs", "fn a() { x.unwrap(); }");
        let before_digest = vfs.digest();
        let mut q = StagedActionQueue::new();
        let report = preview_ast_edit(
            &mut q,
            &vfs,
            &["src/a.rs"],
            &AstEditRule {
                pattern: ".unwrap()".to_string(),
                replacement: ".expect(\"checked\")".to_string(),
            },
            "Loại unwrap",
        )
        .expect("preview ok");
        assert_eq!(report.replacements, 1);
        assert_eq!(report.notice, PREVIEW_PENDING_NOTICE);
        assert_eq!(vfs.digest(), before_digest);
        assert!(q.is_pending());
    }

    #[test]
    fn test_32_resolve_commits_multi_file_atomically() {
        let mut vfs = InMemoryVfs::new();
        vfs.write_file("a.rs", "let a = x.unwrap();");
        vfs.write_file("b.rs", "let b = y.unwrap();");
        let mut q = StagedActionQueue::new();
        preview_ast_edit(
            &mut q,
            &vfs,
            &["a.rs", "b.rs"],
            &AstEditRule {
                pattern: ".unwrap()".to_string(),
                replacement: "?".to_string(),
            },
            "Propagate errors",
        )
        .unwrap();
        let out = resolve_staged_action(&mut q, &mut vfs, "Đã kiểm tra hàm trả Result").unwrap();
        assert!(matches!(out, ResolveOutcome::Applied { .. }));
        assert!(!q.is_pending());
        assert_eq!(vfs.get("a.rs"), Some("let a = x?;"));
        assert_eq!(vfs.get("b.rs"), Some("let b = y?;"));
    }

    #[test]
    fn test_33_resolve_stale_target_aborts_atomically_and_retains_pending() {
        let mut vfs = InMemoryVfs::new();
        vfs.write_file("a.rs", "let a = x.unwrap();");
        vfs.write_file("b.rs", "let b = y.unwrap();");
        let mut q = StagedActionQueue::new();
        preview_ast_edit(
            &mut q,
            &vfs,
            &["a.rs", "b.rs"],
            &AstEditRule {
                pattern: ".unwrap()".to_string(),
                replacement: "?".to_string(),
            },
            "Multi",
        )
        .unwrap();

        // Làm trôi chỉ một tệp b.rs sau preview -> a.rs cũng không được phép ghi!
        vfs.write_file("b.rs", "let b = z.unwrap();");
        let err = resolve_staged_action(&mut q, &mut vfs, "Apply").unwrap_err();
        assert!(matches!(err, StageError::StaleTarget { ref path, .. } if path == "b.rs"));
        assert_eq!(vfs.get("a.rs"), Some("let a = x.unwrap();"));
        assert!(q.is_pending());
    }

    #[test]
    fn test_34_reject_discards_without_vfs_mutation_and_empty_reject_idempotent() {
        let mut vfs = InMemoryVfs::new();
        vfs.write_file("a.rs", "x.unwrap()");
        let before = vfs.digest();
        let mut q = StagedActionQueue::new();
        preview_ast_edit(
            &mut q,
            &vfs,
            &["a.rs"],
            &AstEditRule {
                pattern: ".unwrap()".to_string(),
                replacement: "?".to_string(),
            },
            "Test reject",
        )
        .unwrap();
        let d = reject_staged_action(&mut q, "Không cần nữa").unwrap();
        assert!(matches!(d, ResolveOutcome::Discarded { .. }));
        assert_eq!(vfs.digest(), before);
        let d2 = reject_staged_action(&mut q, "Gọi lại").unwrap();
        assert!(matches!(d2, ResolveOutcome::NothingPending { .. }));
    }

    #[test]
    fn test_35_already_pending_blocks_second_preview_and_unsatisfied_notice() {
        let mut vfs = InMemoryVfs::new();
        vfs.write_file("a.rs", "x.unwrap()");
        let mut q = StagedActionQueue::new();
        preview_ast_edit(
            &mut q,
            &vfs,
            &["a.rs"],
            &AstEditRule {
                pattern: ".unwrap()".to_string(),
                replacement: "?".to_string(),
            },
            "First",
        )
        .unwrap();
        assert!(q.build_unsatisfied_notice("bash").is_some());
        let err = preview_ast_edit(
            &mut q,
            &vfs,
            &["a.rs"],
            &AstEditRule {
                pattern: ".unwrap()".to_string(),
                replacement: "!".to_string(),
            },
            "Second",
        )
        .unwrap_err();
        assert!(matches!(err, StageError::AlreadyPending { .. }));
    }

    #[test]
    fn test_36_cow_overlay_base_immutability_and_tombstone_delete() {
        let base = BTreeMap::from([
            ("a.txt".to_string(), "base-a".to_string()),
            ("b.txt".to_string(), "base-b".to_string()),
        ]);
        let mut ov = WorkspaceOverlay::new(base.clone());
        ov.write("a.txt", "upper-a");
        ov.delete("b.txt");
        ov.write("c.txt", "new-c");

        assert_eq!(ov.base(), &base);
        assert_eq!(ov.read("a.txt"), Some("upper-a"));
        assert_eq!(ov.read("b.txt"), None);
        assert_eq!(ov.read("c.txt"), Some("new-c"));
        let mat = ov.materialize();
        assert!(!mat.contains_key("b.txt"));
        assert_eq!(mat.get("c.txt").map(String::as_str), Some("new-c"));
    }

    #[test]
    fn test_37_cow_disjoint_merge_commutativity_law() {
        let base = BTreeMap::from([
            ("a.rs".to_string(), "a0".to_string()),
            ("b.rs".to_string(), "b0".to_string()),
        ]);
        let mut ov1 = WorkspaceOverlay::new(base.clone());
        ov1.write("a.rs", "a1");
        let mut ov2 = WorkspaceOverlay::new(base.clone());
        ov2.write("b.rs", "b1");

        let d1 = ov1.into_delta("w1");
        let d2 = ov2.into_delta("w2");
        let m12 = merge_overlays(&base, &[d1.clone(), d2.clone()]);
        let m21 = merge_overlays(&base, &[d2, d1]);
        assert!(m12.clean);
        assert_eq!(m12, m21);
    }

    #[test]
    fn test_38_cow_three_way_non_overlapping_line_merge_and_overlap_conflict() {
        let base = BTreeMap::from([("f.rs".to_string(), "L1\nL2\nL3\nL4".to_string())]);
        let mut ov_top = WorkspaceOverlay::new(base.clone());
        ov_top.write("f.rs", "L1_top\nL2\nL3\nL4");
        let mut ov_bot = WorkspaceOverlay::new(base.clone());
        ov_bot.write("f.rs", "L1\nL2\nL3\nL4_bot");

        let clean = merge_overlays(&base, &[ov_top.into_delta("w1"), ov_bot.into_delta("w2")]);
        assert!(clean.clean);
        assert_eq!(
            clean.merged.get("f.rs").map(String::as_str),
            Some("L1_top\nL2\nL3\nL4_bot")
        );

        let mut ov_x = WorkspaceOverlay::new(base.clone());
        ov_x.write("f.rs", "L1\nX\nL3\nL4");
        let mut ov_y = WorkspaceOverlay::new(base.clone());
        ov_y.write("f.rs", "L1\nY\nL3\nL4");
        let clash = merge_overlays(&base, &[ov_x.into_delta("w1"), ov_y.into_delta("w2")]);
        assert!(!clash.clean);
        assert_eq!(clash.conflicts.len(), 1);
    }

    #[test]
    fn test_39_cow_edit_vs_delete_raises_conflict_compatible_with_router() {
        let base = BTreeMap::from([("del.rs".to_string(), "keep".to_string())]);
        let mut ov_edit = WorkspaceOverlay::new(base.clone());
        ov_edit.write("del.rs", "edited");
        let mut ov_del = WorkspaceOverlay::new(base.clone());
        ov_del.delete("del.rs");

        let res = merge_overlays(&base, &[ov_edit.into_delta("w1"), ov_del.into_delta("w2")]);
        assert!(!res.clean);
        let mut env = UrlEnv::default();
        for c in res.conflicts {
            env.conflicts.insert(c.id.clone(), c);
        }
        let router = InternalUrlRouter::with_builtin_schemes();
        router.write("conflict://1", "@ours", &mut env).unwrap();
        assert_eq!(
            router.read("conflict://1/resolved", &env).unwrap().content,
            "edited"
        );
    }

    #[test]
    fn test_40_workpool_concurrency_bound_and_deterministic_dispatch() {
        let mut pool = Workpool::new("p", 2);
        pool.enqueue("i1", "task 1");
        pool.enqueue("i2", "task 2");
        pool.enqueue("i3", "task 3");
        let assigned = pool.dispatch_ready();
        assert_eq!(assigned.len(), 2);
        assert_eq!(pool.status().running, 2);
        assert_eq!(pool.status().queued, 1);

        let schema = YieldSchema {
            fields: BTreeMap::from([(
                "ok".to_string(),
                YieldFieldSpec {
                    kind: YieldType::Bool,
                    required: true,
                },
            )]),
        };
        let ov = WorkspaceOverlay::new(BTreeMap::new());
        pool.complete_item(
            "i1",
            JsonValue::Object(BTreeMap::from([("ok".to_string(), JsonValue::Bool(true))])),
            &schema,
            ov,
        )
        .unwrap();
        let next = pool.dispatch_ready();
        assert_eq!(next, vec![("worker-1".to_string(), "i3".to_string())]);
        assert_eq!(pool.deltas().len(), 1);
    }

    #[test]
    fn test_41_yield_schema_validation_accepts_valid_and_rejects_missing_or_wrong_type() {
        let schema = YieldSchema {
            fields: BTreeMap::from([
                (
                    "count".to_string(),
                    YieldFieldSpec {
                        kind: YieldType::Int,
                        required: true,
                    },
                ),
                (
                    "tags".to_string(),
                    YieldFieldSpec {
                        kind: YieldType::Array(Box::new(YieldType::Str)),
                        required: false,
                    },
                ),
            ]),
        };
        let valid = JsonValue::Object(BTreeMap::from([
            ("count".to_string(), JsonValue::Int(3)),
            (
                "tags".to_string(),
                JsonValue::Array(vec![JsonValue::Str("sec".to_string())]),
            ),
        ]));
        assert!(validate_yield_value(&schema, &valid).is_ok());

        let missing = JsonValue::Object(BTreeMap::new());
        assert!(validate_yield_value(&schema, &missing).is_err());

        let wrong = JsonValue::Object(BTreeMap::from([(
            "count".to_string(),
            JsonValue::Str("three".to_string()),
        )]));
        assert!(validate_yield_value(&schema, &wrong).is_err());
    }

    #[test]
    fn test_42_advisor_delta_split_prefix_heading_and_wip_marker() {
        let delta = vec![
            TranscriptMsg::User {
                id: "u1".to_string(),
                content: "Check module".to_string(),
                queued_live: false,
            },
            TranscriptMsg::Assistant {
                id: "a1".to_string(),
                text: "Done".to_string(),
                tool_calls: Vec::new(),
                aborted_empty: false,
            },
        ];
        let obf = SecretObfuscator::new();
        let chunks = render_advisor_delta_chunks(&delta, &obf, true).expect("chunks ok");
        assert_eq!(chunks.len(), 2);
        assert!(chunks[0].starts_with("### Session update\n\n"));
        assert!(!chunks[0].contains("[in progress"));
        assert!(chunks[1].ends_with("[in progress — more steps follow]"));
    }

    #[test]
    fn test_43_advisor_secret_obfuscation_boundary_guard() {
        // Bí mật vắt ngang qua 2 tin nhắn (nửa đầu ở msg 1, nối `\n`, nửa sau ở msg 2):
        // che toàn khối tìm thấy bí mật, che từng chunk thì KHÔNG -> rào chắn phải trả None!
        let obf = SecretObfuscator::new().with_secret("TOP\nUser: SECRET");
        let delta = vec![
            TranscriptMsg::User {
                id: "u1".to_string(),
                content: "key=TOP".to_string(),
                queued_live: false,
            },
            TranscriptMsg::User {
                id: "u2".to_string(),
                content: "SECRET".to_string(),
                queued_live: false,
            },
        ];
        assert!(render_advisor_delta_chunks(&delta, &obf, false).is_none());

        struct StubModel;
        impl AdvisorModel for StubModel {
            fn review(&self, _: &[String]) -> Result<Option<(AdvisorSeverity, String)>, String> {
                Ok(Some((
                    AdvisorSeverity::Blocker,
                    "should not run".to_string(),
                )))
            }
        }
        let mut watcher = AdvisorWatcher::new(3);
        let out = watcher.observe_turn(&delta, &StubModel, &obf, false, 1);
        assert_eq!(out, AdvisorTurnOutcome::RedactionAborted);
        assert!(watcher.notes().is_empty());
    }

    #[test]
    fn test_44_advisor_severity_notes_and_duplicate_suppression() {
        struct BlockerModel;
        impl AdvisorModel for BlockerModel {
            fn review(&self, _: &[String]) -> Result<Option<(AdvisorSeverity, String)>, String> {
                Ok(Some((
                    AdvisorSeverity::Blocker,
                    "Thiếu kiểm tra chữ ký".to_string(),
                )))
            }
        }
        let delta = vec![TranscriptMsg::Assistant {
            id: "a1".to_string(),
            text: "patch".to_string(),
            tool_calls: Vec::new(),
            aborted_empty: false,
        }];
        let mut w = AdvisorWatcher::new(3);
        let obf = SecretObfuscator::new();
        let o1 = w.observe_turn(&delta, &BlockerModel, &obf, false, 1);
        assert!(
            matches!(o1, AdvisorTurnOutcome::Noted(ref n) if n.severity == AdvisorSeverity::Blocker)
        );
        let o2 = w.observe_turn(&delta, &BlockerModel, &obf, false, 2);
        assert_eq!(o2, AdvisorTurnOutcome::DuplicateSuppressed);
        assert_eq!(w.notes().len(), 1);
    }

    #[test]
    fn test_45_advisor_failure_rollback_and_watchdog_breaker() {
        struct FailingModel;
        impl AdvisorModel for FailingModel {
            fn review(&self, _: &[String]) -> Result<Option<(AdvisorSeverity, String)>, String> {
                Err("timeout".to_string())
            }
        }
        let delta = vec![TranscriptMsg::User {
            id: "u".to_string(),
            content: "hi".to_string(),
            queued_live: false,
        }];
        let mut w = AdvisorWatcher::new(2);
        let obf = SecretObfuscator::new();
        assert!(matches!(
            w.observe_turn(&delta, &FailingModel, &obf, false, 1),
            AdvisorTurnOutcome::RolledBackOnError {
                retained_notes: 0,
                ..
            }
        ));
        assert_eq!(w.consecutive_failures(), 1);
        let _ = w.observe_turn(&delta, &FailingModel, &obf, false, 2);
        assert_eq!(w.consecutive_failures(), 2);
        // Lần 3 ngắt ngay tại cầu dao (`consecutive_failures` vẫn giữ 2).
        let out3 = w.observe_turn(&delta, &FailingModel, &obf, false, 3);
        assert!(matches!(out3, AdvisorTurnOutcome::RolledBackOnError { .. }));
        assert_eq!(w.consecutive_failures(), 2);
    }

    #[test]
    fn test_46_stable_prefix_canonical_tool_order_and_cache_hit_miss() {
        let sys = vec!["sys".to_string()];
        let t_read = ToolDecl {
            name: "read".to_string(),
            description: "r".to_string(),
            schema_json: "{}".to_string(),
            presentation_order: 1,
        };
        let t_edit = ToolDecl {
            name: "edit".to_string(),
            description: "e".to_string(),
            schema_json: "{}".to_string(),
            presentation_order: 2,
        };
        let mut p1 = StablePrefix::new();
        assert!(p1.build(&sys, &[t_edit.clone(), t_read.clone()]));
        assert_eq!(p1.canonical_tool_names(), &["read", "edit"]);
        // Cùng công cụ đưa vào đúng hoặc đảo thứ tự đều cache hit vì đã chuẩn hóa chính tắc!
        assert!(!p1.build(&sys, &[t_read.clone(), t_edit.clone()]));
        let fp1 = p1.fingerprint();

        p1.invalidate();
        assert!(p1.build(&sys, &[t_read, t_edit]));
        assert_eq!(p1.fingerprint(), fp1);
        assert_eq!(p1.version(), 2);
    }

    #[test]
    fn test_47_live_steering_accepted_deferred_ordering_invariant() {
        let mut ch = LiveSteeringChannel::new();
        let u = |id: &str| TranscriptMsg::User {
            id: id.to_string(),
            content: id.to_string(),
            queued_live: true,
        };
        ch.enqueue(u("m1"));
        ch.enqueue(u("m2"));
        ch.enqueue(u("m3"));

        assert_eq!(
            ch.try_claim_live(true),
            LiveClaimOutcome::AcceptedLive("m1".to_string())
        );
        assert!(ch.can_accept_live());
        assert_eq!(
            ch.try_claim_live(false),
            LiveClaimOutcome::DeferredToBoundary("m2".to_string())
        );
        // Bất biến cốt lõi: sau khi m2 bị hoãn, m3 KHÔNG ĐƯỢC phép nhảy cóc vào `accepted`!
        assert!(!ch.can_accept_live());
        assert_eq!(ch.try_claim_live(true), LiveClaimOutcome::BlockedByDeferred);

        assert_eq!(ch.accepted().len(), 1);
        assert_eq!(ch.deferred().len(), 1);
        let ordered = ch.drain_ordered();
        let ids: Vec<String> = ordered
            .into_iter()
            .filter_map(|m| match m {
                TranscriptMsg::User { id, .. } => Some(id),
                _ => None,
            })
            .collect();
        assert_eq!(ids, vec!["m1", "m2", "m3"]);
    }

    #[test]
    fn test_48_canonical_json_sorts_keys_and_rejects_non_finite_floats() {
        let mut map_a = BTreeMap::new();
        map_a.insert("z".to_string(), JsonValue::Int(1));
        map_a.insert("a".to_string(), JsonValue::Float(-0.0));
        let canon = canonical_json(&JsonValue::Object(map_a)).expect("canon");
        assert_eq!(canon, r#"{"a":0,"z":1}"#);

        assert_eq!(
            canonical_json(&JsonValue::Float(f64::NAN)),
            Err(CanonicalJsonError::NonFiniteNumber)
        );
        assert_eq!(
            canonical_json(&JsonValue::Float(f64::INFINITY)),
            Err(CanonicalJsonError::NonFiniteNumber)
        );
    }

    #[test]
    fn test_49_speculative_coordinator_commits_identical_and_discards_diverged() {
        let mut coord = SpeculativeCoordinator::new();
        let args_a = JsonValue::Object(BTreeMap::from([(
            "path".to_string(),
            JsonValue::Str("a.rs".to_string()),
        )]));
        let args_b = JsonValue::Object(BTreeMap::from([(
            "path".to_string(),
            JsonValue::Str("b.rs".to_string()),
        )]));
        coord
            .launch_speculative("c1", "read", &args_a, |_| "A".to_string())
            .unwrap();
        coord
            .launch_speculative("c2", "read", &args_b, |_| "B".to_string())
            .unwrap();
        coord
            .launch_speculative("c3", "read", &args_a, |_| "C".to_string())
            .unwrap();
        assert_eq!(coord.sessions_count(), 3);

        // c1 giữ nguyên tham số, c2 bị hook sửa tham số, c3 bị hook xóa khỏi danh sách gọi cuối.
        let mut final_calls = BTreeMap::new();
        final_calls.insert("c1".to_string(), args_a);
        final_calls.insert(
            "c2".to_string(),
            JsonValue::Object(BTreeMap::from([(
                "path".to_string(),
                JsonValue::Str("b_mutated.rs".to_string()),
            )])),
        );
        let decs = coord.reconcile_final_calls(&final_calls).unwrap();
        assert_eq!(
            decs,
            vec![
                ReconcileDecision::Committed {
                    tool_call_id: "c1".to_string(),
                    cached_output: "A".to_string(),
                },
                ReconcileDecision::Discarded {
                    tool_call_id: "c2".to_string(),
                    reason: "final arguments diverged from speculative plan".to_string(),
                },
                ReconcileDecision::Discarded {
                    tool_call_id: "c3".to_string(),
                    reason: "final tool call missing".to_string(),
                },
            ]
        );
        assert_eq!(
            coord.get_session("c1").unwrap().status,
            SpeculativeStatus::Committed
        );
        assert_eq!(
            coord.get_session("c2").unwrap().status,
            SpeculativeStatus::Discarded
        );
    }

    #[test]
    fn test_50_full_omp_simulation_replay_bit_identical() {
        let r1 = run_full_simulation(1_765_000_000_000);
        let r2 = run_full_simulation(1_765_000_000_000);
        assert_eq!(r1, r2);
        assert!(r1.hashline_recovered);
        assert!(r1.ttsr_user_preserved);
        assert!(r1.pr_write_blocked);
        assert!(r1.staged_preview_clean);
        assert!(r1.cow_merge_clean);
        assert!(r1.conflict_resolved);
        assert!(r1.prefix_cache_hit);
        assert_eq!(r1.speculative_committed, 1);
    }
}
