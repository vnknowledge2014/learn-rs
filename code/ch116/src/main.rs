//! # Chương 116: Xây Dựng Pi Từ Đầu — Tối Giản 4 Công Cụ, Chuyển Ngữ Cảnh Đa Nhà Cung Cấp, Cây Phiên JSONL & Bộ Kết Xuất TUI Vi Sai
//!
//! Cài đặt clean-room hoàn toàn thuần `std` Rust 2024 (không phụ thuộc ngoài, không I/O thật,
//! tất định 100%) chưng cất kiến trúc cốt lõi của `earendil-works/pi` (`v1.8.0` tại commit
//! `38884a82562f5dade0a86ba838e3c6c32c440462`) theo mô hình Lõi Thuần Hàm / Vỏ Mệnh Lệnh.

#![forbid(unsafe_code)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::ops::ControlFlow;

// ============================================================================
// 0. TIỆN ÍCH JSON THUẦN STD (DÙNG CHO TOOL ARGS & SESSION JSONL V3)
// ============================================================================

/// Giá trị JSON tối giản, thuần `std` và tất định (`BTreeMap` giữ thứ tự khóa).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JsonValue {
    /// Giá trị `null`.
    Null,
    /// Giá trị luận lý `bool`.
    Bool(bool),
    /// Số nguyên có dấu 64-bit.
    Int(i64),
    /// Chuỗi UTF-8.
    Str(String),
    /// Mảng các phần tử JSON.
    Array(Vec<JsonValue>),
    /// Đối tượng khóa-giá trị có thứ tự từ điển cố định.
    Object(BTreeMap<String, JsonValue>),
}

impl JsonValue {
    /// Chuỗi hóa giá trị JSON theo định dạng rút gọn, khóa sắp xếp tất định.
    pub fn to_json_string(&self) -> String {
        let mut out = String::new();
        self.write_json(&mut out);
        out
    }

    fn write_json(&self, out: &mut String) {
        match self {
            Self::Null => out.push_str("null"),
            Self::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            Self::Int(n) => out.push_str(&n.to_string()),
            Self::Str(s) => write_escaped_json_str(s, out),
            Self::Array(items) => {
                out.push('[');
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    item.write_json(out);
                }
                out.push(']');
            }
            Self::Object(map) => {
                out.push('{');
                for (i, (k, v)) in map.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    write_escaped_json_str(k, out);
                    out.push(':');
                    v.write_json(out);
                }
                out.push('}');
            }
        }
    }

    /// Trả về chuỗi nếu là `JsonValue::Str`.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Str(s) => Some(s.as_str()),
            _ => None,
        }
    }

    /// Trả về `i64` nếu là `JsonValue::Int`.
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Self::Int(n) => Some(*n),
            _ => None,
        }
    }

    /// Trả về `bool` nếu là `JsonValue::Bool`.
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(b) => Some(*b),
            _ => None,
        }
    }

    /// Trả về lát cắt mảng nếu là `JsonValue::Array`.
    pub fn as_array(&self) -> Option<&[JsonValue]> {
        match self {
            Self::Array(items) => Some(items.as_slice()),
            _ => None,
        }
    }

    /// Trả về bảng khóa-giá trị nếu là `JsonValue::Object`.
    pub fn as_object(&self) -> Option<&BTreeMap<String, JsonValue>> {
        match self {
            Self::Object(map) => Some(map),
            _ => None,
        }
    }

    /// Lấy trường theo khóa trên đối tượng JSON.
    pub fn get(&self, key: &str) -> Option<&JsonValue> {
        self.as_object()?.get(key)
    }
}

fn write_escaped_json_str(s: &str, out: &mut String) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// Phân tích chuỗi JSON thuần `std` thành `JsonValue`.
pub fn parse_json(input: &str) -> Result<JsonValue, String> {
    let mut parser = JsonParser {
        bytes: input.as_bytes(),
        pos: 0,
    };
    parser.skip_ws();
    let val = parser.parse_value()?;
    parser.skip_ws();
    if parser.pos != parser.bytes.len() {
        return Err(format!("ký tự thừa ở vị trí byte {}", parser.pos));
    }
    Ok(val)
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn next(&mut self) -> Option<u8> {
        let b = self.peek()?;
        self.pos += 1;
        Some(b)
    }

    fn parse_value(&mut self) -> Result<JsonValue, String> {
        self.skip_ws();
        match self.peek() {
            Some(b'n') => self.expect_bytes(b"null").map(|_| JsonValue::Null),
            Some(b't') => self.expect_bytes(b"true").map(|_| JsonValue::Bool(true)),
            Some(b'f') => self.expect_bytes(b"false").map(|_| JsonValue::Bool(false)),
            Some(b'"') => self.parse_string().map(JsonValue::Str),
            Some(b'[') => self.parse_array(),
            Some(b'{') => self.parse_object(),
            Some(b'-') | Some(b'0'..=b'9') => self.parse_int(),
            Some(b) => Err(format!(
                "token JSON không hợp lệ `{}` tại {}",
                b as char, self.pos
            )),
            None => Err("JSON kết thúc bất ngờ".to_string()),
        }
    }

    fn expect_bytes(&mut self, expected: &[u8]) -> Result<(), String> {
        if self.bytes[self.pos..].starts_with(expected) {
            self.pos += expected.len();
            Ok(())
        } else {
            Err(format!(
                "mong đợi `{}` tại {}",
                String::from_utf8_lossy(expected),
                self.pos
            ))
        }
    }

    fn parse_int(&mut self) -> Result<JsonValue, String> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        let digit_start = self.pos;
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.pos += 1;
        }
        if self.pos == digit_start {
            return Err(format!("số JSON không hợp lệ tại {start}"));
        }
        let slice = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| "UTF-8 không hợp lệ".to_string())?;
        let n = slice
            .parse::<i64>()
            .map_err(|e| format!("tràn số nguyên JSON `{slice}`: {e}"))?;
        Ok(JsonValue::Int(n))
    }

    fn parse_string(&mut self) -> Result<String, String> {
        if self.next() != Some(b'"') {
            return Err("thiếu dấu mở ngoặc kép".to_string());
        }
        let mut out = String::new();
        while let Some(b) = self.peek() {
            if b == b'"' {
                self.pos += 1;
                return Ok(out);
            }
            if b == b'\\' {
                self.pos += 1;
                let esc = self
                    .next()
                    .ok_or_else(|| "chuỗi escape chưa đóng".to_string())?;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    b'u' => {
                        if self.pos + 4 > self.bytes.len() {
                            return Err("mã \\uXXXX bị cắt".to_string());
                        }
                        let hex = std::str::from_utf8(&self.bytes[self.pos..self.pos + 4])
                            .map_err(|_| "hex \\uXXXX không hợp lệ".to_string())?;
                        let code = u32::from_str_radix(hex, 16)
                            .map_err(|_| format!("hex không hợp lệ `{hex}`"))?;
                        let ch = char::from_u32(code)
                            .ok_or_else(|| format!("mã Unicode không hợp lệ {code:#x}"))?;
                        out.push(ch);
                        self.pos += 4;
                    }
                    other => return Err(format!("ký tự escape không hỗ trợ \\{}", other as char)),
                }
            } else {
                let s = std::str::from_utf8(&self.bytes[self.pos..])
                    .map_err(|_| "chuỗi JSON không phải UTF-8".to_string())?;
                let ch = s.chars().next().ok_or_else(|| "chuỗi rỗng".to_string())?;
                out.push(ch);
                self.pos += ch.len_utf8();
            }
        }
        Err("chuỗi JSON thiếu dấu đóng `\"`".to_string())
    }

    fn parse_array(&mut self) -> Result<JsonValue, String> {
        self.next();
        self.skip_ws();
        let mut items = Vec::new();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(JsonValue::Array(items));
        }
        loop {
            items.push(self.parse_value()?);
            self.skip_ws();
            match self.next() {
                Some(b',') => {}
                Some(b']') => return Ok(JsonValue::Array(items)),
                _ => return Err(format!("mong đợi `,` hoặc `]` tại {}", self.pos)),
            }
        }
    }

    fn parse_object(&mut self) -> Result<JsonValue, String> {
        self.next();
        self.skip_ws();
        let mut map = BTreeMap::new();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsonValue::Object(map));
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.skip_ws();
            if self.next() != Some(b':') {
                return Err(format!("thiếu `:` sau khóa `{key}`"));
            }
            let val = self.parse_value()?;
            map.insert(key, val);
            self.skip_ws();
            match self.next() {
                Some(b',') => {}
                Some(b'}') => return Ok(JsonValue::Object(map)),
                _ => return Err(format!("mong đợi `,` hoặc `}}` tại {}", self.pos)),
            }
        }
    }
}

// ============================================================================
// BƯỚC 1 (`pi-ai` CORE): FIFO HAI NGĂN XẾP, MEALY STREAM FOLD, SYSTEM MONOID
// & CHUYỂN ĐỔI ĐA NHÀ CUNG CẤP 2 LƯỢT
// ============================================================================

/// Hàng đợi FIFO độ phức tạp khấu hao O(1) bằng hai ngăn xếp `incoming` / `outgoing`.
/// Mô phỏng trực tiếp `FifoQueue<T>` trong `packages/ai/src/utils/event-stream.ts`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FifoQueue<T> {
    incoming: Vec<T>,
    outgoing: Vec<T>,
}

impl<T> Default for FifoQueue<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> FifoQueue<T> {
    /// Tạo hàng đợi rỗng.
    pub fn new() -> Self {
        Self {
            incoming: Vec::new(),
            outgoing: Vec::new(),
        }
    }

    /// Tổng số phần tử đang nằm trong hai ngăn xếp.
    pub fn len(&self) -> usize {
        self.incoming.len() + self.outgoing.len()
    }

    /// Kiểm tra hàng đợi có rỗng không.
    pub fn is_empty(&self) -> bool {
        self.incoming.is_empty() && self.outgoing.is_empty()
    }

    /// Đẩy phần tử vào cuối hàng đợi (`O(1)`).
    pub fn enqueue(&mut self, value: T) {
        self.incoming.push(value);
    }

    /// Lấy phần tử ở đầu hàng đợi (`O(1)` khấu hao; chỉ đảo ngăn xếp khi `outgoing` cạn).
    pub fn dequeue(&mut self) -> Option<T> {
        if self.outgoing.is_empty() {
            while let Some(item) = self.incoming.pop() {
                self.outgoing.push(item);
            }
        }
        self.outgoing.pop()
    }

    /// Xem phần tử đầu hàng mà không làm thay đổi cấu trúc.
    pub fn peek(&self) -> Option<&T> {
        self.outgoing.last().or_else(|| self.incoming.first())
    }
}

impl<T: Clone> FifoQueue<T> {
    /// Phiên bản thuần hàm: trả về hàng đợi mới sau khi thêm phần tử.
    pub fn enqueue_pure(&self, value: T) -> Self {
        let mut next = self.clone();
        next.enqueue(value);
        next
    }

    /// Phiên bản thuần hàm: tách phần tử đầu và trả về `(Option<T>, Self)`.
    pub fn dequeue_pure(&self) -> (Option<T>, Self) {
        let mut next = self.clone();
        let item = next.dequeue();
        (item, next)
    }

    /// Gom toàn bộ phần tử theo đúng thứ tự FIFO thành `Vec<T>`.
    pub fn to_vec_fifo(&self) -> Vec<T> {
        let mut out = Vec::with_capacity(self.len());
        out.extend(self.outgoing.iter().rev().cloned());
        out.extend(self.incoming.iter().cloned());
        out
    }
}

/// Định danh mô hình thực thi của một lượt sinh câu trả lời.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelRef {
    /// Tên nhà cung cấp (ví dụ `"anthropic"`, `"openai"`).
    pub provider: String,
    /// Giao thức truyền tải (ví dụ `"anthropic-messages"`, `"openai-responses"`).
    pub api: String,
    /// Tên mô hình cụ thể (ví dụ `"claude-sonnet-4"`, `"gpt-5.2"`).
    pub id: String,
}

/// Mức hỗ trợ thay đổi công cụ trên wire của từng nhà cung cấp (`transcript.ts`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TranscriptToolSupport {
    /// Chỉ đọc danh sách công cụ ở trường top-level của request.
    None,
    /// Cho phép thêm công cụ giữa hội thoại nhưng không gỡ/sửa in-place.
    Additions,
    /// Cho phép khai báo/cập nhật công cụ trực tiếp tại chỗ qua các `SystemMessage`.
    Changes,
}

/// Đặc tả khả năng của mô hình đích khi chuyển ngữ cảnh đa nhà cung cấp.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelSpec {
    /// Định danh mô hình đích.
    pub model: ModelRef,
    /// Mô hình có nhận đầu vào hình ảnh hay không.
    pub supports_images: bool,
    /// Mô hình có chấp nhận `SystemMessage` chèn giữa hội thoại hay không.
    pub supports_mid_convo_system: bool,
    /// Năng lực biểu diễn thay đổi công cụ theo `resolve_transcript_tools`.
    pub tool_support: TranscriptToolSupport,
    /// API có từ chối ảnh nằm trong `ToolResult` báo lỗi hay không (Anthropic/Bedrock Claude).
    pub splits_error_tool_images: bool,
    /// Kích thước cửa sổ ngữ cảnh tối đa tính theo token.
    pub context_window: u64,
}

/// Lý do dừng của một phản hồi trợ lý.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopReason {
    /// Mô hình kết thúc tự nhiên.
    Stop,
    /// Chạm giới hạn token đầu ra (cảnh báo tham số tool call có thể bị cắt cụt).
    Length,
    /// Mô hình phát ra một hoặc nhiều lời gọi công cụ.
    ToolUse,
    /// Lỗi từ nhà cung cấp.
    Error,
    /// Bị hủy giữa chừng.
    Aborted,
}

/// Thống kê token tuân theo luật Vị nhóm (Monoid).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Usage {
    /// Token đầu vào mới.
    pub input: u64,
    /// Token đầu ra sinh ra.
    pub output: u64,
    /// Token đọc từ bộ nhớ đệm tiền tố.
    pub cache_read: u64,
    /// Token ghi vào bộ nhớ đệm tiền tố.
    pub cache_write: u64,
}

impl Usage {
    /// Phần tử đơn vị của Vị nhóm `Usage`.
    pub const ZERO: Self = Self {
        input: 0,
        output: 0,
        cache_read: 0,
        cache_write: 0,
    };

    /// Tổng số token ngữ cảnh của lượt gọi.
    pub const fn total_tokens(self) -> u64 {
        self.input + self.output + self.cache_read + self.cache_write
    }

    /// Phép hợp Vị nhóm kết hợp có tính kết hợp.
    pub const fn combine(self, other: Self) -> Self {
        Self {
            input: self.input + other.input,
            output: self.output + other.output,
            cache_read: self.cache_read + other.cache_read,
            cache_write: self.cache_write + other.cache_write,
        }
    }
}

/// Khai báo chuẩn hóa của một công cụ mà mô hình được phép gọi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolDecl {
    /// Tên công cụ duy nhất (ví dụ `"read"`, `"edit"`).
    pub name: String,
    /// Mô tả ngắn gọn hành vi công cụ.
    pub description: String,
    /// Lược đồ JSON tham số đầu vào.
    pub schema_json: String,
}

impl ToolDecl {
    /// Biểu diễn chuẩn hóa để so sánh đẳng thức theo nội dung (`declarationsEqual`).
    pub fn canonical_json(&self) -> String {
        let mut obj = BTreeMap::new();
        obj.insert("name".to_string(), JsonValue::Str(self.name.clone()));
        obj.insert(
            "description".to_string(),
            JsonValue::Str(self.description.clone()),
        );
        let parsed_schema = parse_json(&self.schema_json)
            .unwrap_or_else(|_| JsonValue::Str(self.schema_json.clone()));
        obj.insert("parameters".to_string(), parsed_schema);
        JsonValue::Object(obj).to_json_string()
    }

    /// Kiểm tra hai khai báo công cụ có trùng khớp tuyệt đối về giao diện với mô hình không.
    pub fn declarations_equal(&self, other: &Self) -> bool {
        self.canonical_json() == other.canonical_json()
    }
}

/// Sai phân công cụ giữa hai trạng thái (`getToolStateChanges`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ToolDelta {
    /// Các công cụ mới thêm hoặc thay đổi định nghĩa.
    pub added: Vec<ToolDecl>,
    /// Tên các công cụ bị gỡ hoặc chuẩn bị thay định nghĩa.
    pub removed: Vec<String>,
}

/// Khối nội dung đóng kín trong các tin nhắn hội thoại (ADT).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContentBlock {
    /// Văn bản thường, có thể kèm chữ ký nội bộ của mô hình gốc.
    Text {
        /// Nội dung văn bản.
        text: String,
        /// Chữ ký văn bản (bị tước khi sang mô hình khác).
        text_signature: Option<String>,
    },
    /// Khối suy luận nội tâm (chỉ được phép giữ khi cùng mô hình gốc).
    Thinking {
        /// Nội dung lập luận.
        thinking: String,
        /// Chữ ký xác thực khối suy luận.
        thinking_signature: Option<String>,
        /// Đánh dấu khối đã mã hóa/ẩn từ nhà cung cấp (giữ lại khi replay cùng mô hình).
        redacted: bool,
    },
    /// Khối hình ảnh base64 kèm MIME type.
    Image {
        /// Dữ liệu ảnh mã hóa chuỗi.
        data: String,
        /// Kiểu MIME (ví dụ `"image/png"`).
        mime_type: String,
    },
    /// Lời gọi công cụ do trợ lý phát ra.
    ToolCall {
        /// Mã định danh lời gọi công cụ.
        id: String,
        /// Tên công cụ.
        name: String,
        /// Chuỗi JSON chứa đối số.
        args_json: String,
        /// Chữ ký suy luận gắn kèm lời gọi công cụ (tước khi đổi mô hình).
        thought_signature: Option<String>,
    },
}

impl ContentBlock {
    /// Khởi tạo khối văn bản thuần không kèm chữ ký.
    pub fn text(s: impl Into<String>) -> Self {
        Self::Text {
            text: s.into(),
            text_signature: None,
        }
    }
}

/// Thông điệp hệ thống mang trạng thái delta (nội dung, sections và công cụ).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SystemMessage {
    /// Văn bản bổ sung hoặc forced prompt.
    pub content: String,
    /// Bản vá từng mục XML (`Some(v)` ghi đè, `None` xóa mục).
    pub sections: BTreeMap<String, Option<String>>,
    /// Công cụ được thêm mới tại thời điểm thông điệp này.
    pub tools_added: Vec<ToolDecl>,
    /// Tên công cụ bị gỡ bỏ tại thời điểm thông điệp này.
    pub tools_removed: Vec<String>,
    /// Dấu thời gian logic.
    pub timestamp: u64,
}

impl SystemMessage {
    /// Chuyển `SystemMessage` thành chuỗi prompt hoàn chỉnh sau khi ghép `content` và `sections`.
    pub fn render_text(&self) -> String {
        let mut parts = Vec::new();
        if !self.content.is_empty() {
            parts.push(self.content.clone());
        }
        if let Some(Some(preamble)) = self.sections.get("preamble")
            && !preamble.is_empty()
        {
            parts.push(preamble.clone());
        }
        for (name, val) in &self.sections {
            if name == "preamble" {
                continue;
            }
            if let Some(body) = val
                && !body.is_empty()
            {
                parts.push(body.clone());
            }
        }
        parts.join("\n\n")
    }
}

/// Thông điệp người dùng.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserMessage {
    /// Danh sách khối nội dung (`Text`, `Image`).
    pub content: Vec<ContentBlock>,
    /// Dấu thời gian logic.
    pub timestamp: u64,
}

/// Phản hồi hoàn chỉnh hoặc bán phần từ mô hình.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssistantMessage {
    /// Các khối đầu ra (`Thinking`, `Text`, `ToolCall`).
    pub content: Vec<ContentBlock>,
    /// Mô hình đã sinh ra thông điệp này.
    pub model: ModelRef,
    /// Lý do kết thúc lượt.
    pub stop_reason: StopReason,
    /// Thống kê tiêu thụ token.
    pub usage: Usage,
    /// Thông báo lỗi (nếu `stop_reason == Error | Aborted`).
    pub error_message: Option<String>,
    /// Dấu thời gian logic.
    pub timestamp: u64,
}

/// Kết quả thực thi một lời gọi công cụ trả về cho mô hình.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolResultMessage {
    /// Khớp với `ToolCall::id`.
    pub tool_call_id: String,
    /// Tên công cụ đã gọi.
    pub tool_name: String,
    /// Nội dung trả về (`Text`, `Image`).
    pub content: Vec<ContentBlock>,
    /// Có phải kết quả báo lỗi không.
    pub is_error: bool,
    /// Dấu thời gian logic.
    pub timestamp: u64,
}

/// Thông điệp chuẩn gửi qua ranh giới nhà cung cấp LLM (`packages/ai`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    /// Thông điệp hệ thống / delta.
    System(SystemMessage),
    /// Thông điệp người dùng.
    User(UserMessage),
    /// Thông điệp trợ lý.
    Assistant(AssistantMessage),
    /// Kết quả công cụ.
    ToolResult(ToolResultMessage),
}

impl Message {
    /// Tên vai trò chuẩn trên biên bản LLM.
    pub fn role_name(&self) -> &'static str {
        match self {
            Self::System(_) => "system",
            Self::User(_) => "user",
            Self::Assistant(_) => "assistant",
            Self::ToolResult(_) => "toolResult",
        }
    }
}

/// Thông điệp ở tầng vòng lặp tác tử (`pi-agent-core`), cho phép mở rộng ngoài LLM.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentMessage {
    /// Thông điệp LLM lõi.
    Llm(Message),
    /// Thông điệp tùy biến từ extension tham gia ngữ cảnh.
    Custom {
        /// Loại thông điệp mở rộng.
        custom_type: String,
        /// Nội dung văn bản hoặc ảnh.
        content: Vec<ContentBlock>,
        /// Cờ hiển thị TUI.
        display: bool,
        /// Dấu thời gian logic.
        timestamp: u64,
    },
    /// Bản tóm tắt nhánh khi điều hướng `/tree`.
    BranchSummary {
        /// Nội dung tóm tắt Markdown.
        summary: String,
        /// Nút lá cũ bị rời bỏ.
        from_id: String,
        /// Dấu thời gian logic.
        timestamp: u64,
    },
    /// Bản tóm tắt nén ngữ cảnh khi vượt ngưỡng cửa sổ.
    CompactionSummary {
        /// Nội dung tóm tắt cấu trúc.
        summary: String,
        /// Số token trước khi nén.
        tokens_before: u64,
        /// Dấu thời gian logic.
        timestamp: u64,
    },
    /// Kết quả chạy shell trực tiếp của người dùng.
    BashExecution {
        /// Lệnh đã chạy.
        command: String,
        /// Kết xuất thu được.
        output: String,
        /// Mã thoát.
        exit_code: i32,
        /// Nếu `true`, bị bỏ qua khi chuyển sang ngữ cảnh LLM.
        exclude_from_context: bool,
        /// Dấu thời gian logic.
        timestamp: u64,
    },
}

impl AgentMessage {
    /// Tạo `AgentMessage::Llm(Message::User(...))` ngắn gọn từ chuỗi văn bản.
    pub fn user_text(text: impl Into<String>, timestamp: u64) -> Self {
        Self::Llm(Message::User(UserMessage {
            content: vec![ContentBlock::text(text)],
            timestamp,
        }))
    }

    /// Trả về `true` nếu thông điệp là `System`.
    pub fn is_system(&self) -> bool {
        matches!(self, Self::Llm(Message::System(_)))
    }
}

/// Chỉ chuyển đổi `AgentMessage[] -> Message[]` tại đúng ranh giới gọi nhà cung cấp.
pub fn convert_to_llm(messages: &[AgentMessage]) -> Vec<Message> {
    let mut out = Vec::new();
    for msg in messages {
        match msg {
            AgentMessage::Llm(m) => out.push(m.clone()),
            AgentMessage::Custom {
                content, timestamp, ..
            } => out.push(Message::User(UserMessage {
                content: content.clone(),
                timestamp: *timestamp,
            })),
            AgentMessage::BranchSummary {
                summary, timestamp, ..
            } => out.push(Message::User(UserMessage {
                content: vec![ContentBlock::text(summary.clone())],
                timestamp: *timestamp,
            })),
            AgentMessage::CompactionSummary {
                summary, timestamp, ..
            } => out.push(Message::User(UserMessage {
                content: vec![ContentBlock::text(summary.clone())],
                timestamp: *timestamp,
            })),
            AgentMessage::BashExecution {
                command,
                output,
                exit_code,
                exclude_from_context,
                timestamp,
            } => {
                if !exclude_from_context {
                    out.push(Message::User(UserMessage {
                        content: vec![ContentBlock::text(format!(
                            "$ {command}\n(exit {exit_code})\n{output}"
                        ))],
                        timestamp: *timestamp,
                    }));
                }
            }
        }
    }
    out
}

/// Sự kiện streaming từ nhà cung cấp LLM.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamEvent {
    /// Bắt đầu một phản hồi trợ lý mới.
    Start {
        /// Mô hình đang phát trực tiếp.
        model: ModelRef,
        /// Dấu thời gian logic.
        timestamp: u64,
    },
    /// Mở khối suy luận nội tâm.
    ThinkingStart,
    /// Mảnh nội dung suy luận.
    ThinkingDelta(String),
    /// Đóng khối suy luận kèm chữ ký tùy chọn.
    ThinkingEnd {
        /// Chữ ký suy luận (nếu nhà cung cấp trả về).
        signature: Option<String>,
        /// Khối suy luận đã bị che/mã hóa.
        redacted: bool,
    },
    /// Mở khối văn bản hiển thị.
    TextStart,
    /// Mảnh văn bản hiển thị.
    TextDelta(String),
    /// Đóng khối văn bản.
    TextEnd,
    /// Mở một lời gọi công cụ tại chỉ số `index`.
    ToolCallStart {
        /// Vị trí tuần tự của lời gọi công cụ.
        index: usize,
        /// Mã định danh lời gọi công cụ.
        id: String,
        /// Tên công cụ.
        name: String,
    },
    /// Mảnh JSON đối số cho công cụ tại `index`.
    ToolCallArgsDelta {
        /// Vị trí công cụ.
        index: usize,
        /// Mảnh chuỗi JSON nối tiếp.
        json_fragment: String,
    },
    /// Đóng lời gọi công cụ tại `index`.
    ToolCallEnd {
        /// Vị trí công cụ đã hoàn tất.
        index: usize,
    },
    /// Hoàn tất stream thành công hoặc chạm giới hạn token/gọi công cụ.
    Done {
        /// Lý do dừng chuẩn.
        stop_reason: StopReason,
        /// Thống kê token lượt này.
        usage: Usage,
    },
    /// Lỗi hoặc hủy giữa chừng.
    Error {
        /// Mô tả lỗi.
        message: String,
        /// `true` nếu người dùng chủ động hủy.
        aborted: bool,
    },
}

/// Bộ đệm bán phần cho một lời gọi công cụ đang streaming.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PartialToolCall {
    /// Mã định danh lời gọi công cụ.
    pub id: String,
    /// Tên công cụ.
    pub name: String,
    /// Chuỗi JSON tích lũy từng mảnh.
    pub args_buf: String,
    /// Đã nhận sự kiện đóng lời gọi công cụ chưa.
    pub closed: bool,
}

/// Bộ tích lũy Mealy Machine cho một phản hồi trợ lý đang stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartialAssistant {
    /// Mô hình phát sự kiện.
    pub model: ModelRef,
    /// Dấu thời gian bắt đầu.
    pub timestamp: u64,
    thinking_open: bool,
    thinking_buf: String,
    text_open: bool,
    text_buf: String,
    tool_calls: BTreeMap<usize, PartialToolCall>,
    completed_blocks: Vec<ContentBlock>,
    /// Đã chạm trạng thái kết thúc hay chưa.
    pub finished: bool,
}

impl Default for PartialAssistant {
    fn default() -> Self {
        Self::new(
            ModelRef {
                provider: "unknown".to_string(),
                api: "unknown".to_string(),
                id: "unknown".to_string(),
            },
            0,
        )
    }
}

impl PartialAssistant {
    /// Khởi tạo bộ tích lũy stream rỗng.
    pub fn new(model: ModelRef, timestamp: u64) -> Self {
        Self {
            model,
            timestamp,
            thinking_open: false,
            thinking_buf: String::new(),
            text_open: false,
            text_buf: String::new(),
            tool_calls: BTreeMap::new(),
            completed_blocks: Vec::new(),
            finished: false,
        }
    }

    /// Đọc văn bản hiện đã tích lũy đến thời điểm hiện tại.
    pub fn current_text(&self) -> &str {
        &self.text_buf
    }
}

/// Đầu ra chuyển trạng thái của máy Mealy `reduce_stream_event`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamTransition {
    /// Stream bắt đầu.
    Started,
    /// Có mảnh suy luận mới.
    ThinkingAppended(String),
    /// Có mảnh văn bản mới.
    TextAppended(String),
    /// Một lời gọi công cụ vừa mở.
    ToolCallStarted {
        /// ID lời gọi.
        id: String,
        /// Tên công cụ.
        name: String,
    },
    /// Đã nhận mảnh JSON đối số cho công cụ.
    ToolArgsAppended {
        /// Chỉ số lời gọi.
        index: usize,
    },
    /// Một lời gọi công cụ vừa đóng xong.
    ToolCallCompleted {
        /// ID lời gọi hoàn tất.
        id: String,
    },
    /// Không phát sinh thay đổi đáng kể (ví dụ sự kiện sau khi kết thúc).
    NoOp,
    /// Kết thúc stream hợp lệ.
    Completed(AssistantMessage),
    /// Kết thúc stream với lỗi hoặc hủy.
    Failed(AssistantMessage),
}

fn flush_open_buffers(acc: &mut PartialAssistant, stop_reason: StopReason) {
    if acc.thinking_open {
        let thinking = std::mem::take(&mut acc.thinking_buf);
        if !thinking.is_empty() {
            acc.completed_blocks.push(ContentBlock::Thinking {
                thinking,
                thinking_signature: None,
                redacted: false,
            });
        }
        acc.thinking_open = false;
    }
    if acc.text_open {
        let text = std::mem::take(&mut acc.text_buf);
        if !text.is_empty() {
            acc.completed_blocks.push(ContentBlock::Text {
                text,
                text_signature: None,
            });
        }
        acc.text_open = false;
    }
    let indices: Vec<usize> = acc.tool_calls.keys().copied().collect();
    for idx in indices {
        if let Some(tc) = acc.tool_calls.remove(&idx)
            && (!tc.closed || stop_reason == StopReason::Length)
        {
            acc.completed_blocks.push(ContentBlock::ToolCall {
                id: tc.id,
                name: tc.name,
                args_json: tc.args_buf,
                thought_signature: None,
            });
        }
    }
}

/// Hàm chuyển trạng thái Mealy thuần túy: `(PartialAssistant, StreamEvent) -> (PartialAssistant, StreamTransition)`.
pub fn reduce_stream_event(
    mut acc: PartialAssistant,
    ev: StreamEvent,
) -> (PartialAssistant, StreamTransition) {
    if acc.finished {
        return (acc, StreamTransition::NoOp);
    }
    match ev {
        StreamEvent::Start { model, timestamp } => {
            acc.model = model;
            acc.timestamp = timestamp;
            (acc, StreamTransition::Started)
        }
        StreamEvent::ThinkingStart => {
            acc.thinking_open = true;
            acc.thinking_buf.clear();
            (acc, StreamTransition::NoOp)
        }
        StreamEvent::ThinkingDelta(delta) => {
            acc.thinking_open = true;
            acc.thinking_buf.push_str(&delta);
            (acc, StreamTransition::ThinkingAppended(delta))
        }
        StreamEvent::ThinkingEnd {
            signature,
            redacted,
        } => {
            let thinking = std::mem::take(&mut acc.thinking_buf);
            acc.thinking_open = false;
            acc.completed_blocks.push(ContentBlock::Thinking {
                thinking,
                thinking_signature: signature,
                redacted,
            });
            (acc, StreamTransition::NoOp)
        }
        StreamEvent::TextStart => {
            acc.text_open = true;
            acc.text_buf.clear();
            (acc, StreamTransition::NoOp)
        }
        StreamEvent::TextDelta(delta) => {
            acc.text_open = true;
            acc.text_buf.push_str(&delta);
            (acc, StreamTransition::TextAppended(delta))
        }
        StreamEvent::TextEnd => {
            let text = std::mem::take(&mut acc.text_buf);
            acc.text_open = false;
            acc.completed_blocks.push(ContentBlock::Text {
                text,
                text_signature: None,
            });
            (acc, StreamTransition::NoOp)
        }
        StreamEvent::ToolCallStart { index, id, name } => {
            acc.tool_calls.insert(
                index,
                PartialToolCall {
                    id: id.clone(),
                    name: name.clone(),
                    args_buf: String::new(),
                    closed: false,
                },
            );
            (acc, StreamTransition::ToolCallStarted { id, name })
        }
        StreamEvent::ToolCallArgsDelta {
            index,
            json_fragment,
        } => {
            if let Some(tc) = acc.tool_calls.get_mut(&index) {
                tc.args_buf.push_str(&json_fragment);
            }
            (acc, StreamTransition::ToolArgsAppended { index })
        }
        StreamEvent::ToolCallEnd { index } => {
            if let Some(mut tc) = acc.tool_calls.remove(&index) {
                tc.closed = true;
                let id = tc.id.clone();
                acc.completed_blocks.push(ContentBlock::ToolCall {
                    id: tc.id,
                    name: tc.name,
                    args_json: tc.args_buf,
                    thought_signature: None,
                });
                (acc, StreamTransition::ToolCallCompleted { id })
            } else {
                (acc, StreamTransition::NoOp)
            }
        }
        StreamEvent::Done { stop_reason, usage } => {
            flush_open_buffers(&mut acc, stop_reason);
            acc.finished = true;
            let msg = AssistantMessage {
                content: acc.completed_blocks.clone(),
                model: acc.model.clone(),
                stop_reason,
                usage,
                error_message: None,
                timestamp: acc.timestamp,
            };
            (acc, StreamTransition::Completed(msg))
        }
        StreamEvent::Error { message, aborted } => {
            let stop_reason = if aborted {
                StopReason::Aborted
            } else {
                StopReason::Error
            };
            flush_open_buffers(&mut acc, stop_reason);
            acc.finished = true;
            let msg = AssistantMessage {
                content: acc.completed_blocks.clone(),
                model: acc.model.clone(),
                stop_reason,
                usage: Usage::ZERO,
                error_message: Some(message),
                timestamp: acc.timestamp,
            };
            (acc, StreamTransition::Failed(msg))
        }
    }
}

/// Kết quả gấp một luồng `StreamEvent` qua `fold_stream`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamFoldOutcome {
    /// Stream hoàn tất hợp lệ.
    Completed(AssistantMessage),
    /// Stream lỗi hoặc bị hủy.
    Failed(AssistantMessage),
}

/// Gấp một luồng `StreamEvent` qua `FifoQueue` và `reduce_stream_event`.
pub fn fold_stream(events: Vec<StreamEvent>) -> (Vec<StreamTransition>, StreamFoldOutcome) {
    let mut queue = FifoQueue::new();
    for ev in events {
        queue.enqueue(ev);
    }
    let mut acc = PartialAssistant::default();
    let mut transitions = Vec::new();
    let mut final_msg = None;
    while let Some(ev) = queue.dequeue() {
        let (next_acc, tr) = reduce_stream_event(acc, ev);
        acc = next_acc;
        match &tr {
            StreamTransition::Completed(m) => {
                final_msg = Some(StreamFoldOutcome::Completed(m.clone()))
            }
            StreamTransition::Failed(m) => final_msg = Some(StreamFoldOutcome::Failed(m.clone())),
            _ => {}
        }
        transitions.push(tr);
    }
    let out = final_msg.unwrap_or_else(|| {
        StreamFoldOutcome::Failed(AssistantMessage {
            content: acc.completed_blocks,
            model: acc.model,
            stop_reason: StopReason::Aborted,
            usage: Usage::ZERO,
            error_message: Some("stream kết thúc trước Done/Error".to_string()),
            timestamp: acc.timestamp,
        })
    });
    (transitions, out)
}

/// Trạng thái hệ thống tái lập từ chuỗi delta `SystemMessage` (Vị nhóm — Monoid).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SystemState {
    /// Phần nội dung văn bản gốc nối theo `\n\n`.
    pub content: String,
    /// Bản đồ từng mục XML đã áp dụng các bản vá.
    pub sections: BTreeMap<String, String>,
    /// Tập khai báo công cụ đang hoạt động theo thứ tự khóa.
    pub tools: BTreeMap<String, ToolDecl>,
    /// Dấu thời gian khởi tạo.
    pub timestamp: Option<u64>,
}

impl SystemState {
    /// Phần tử đơn vị (Identity) của Vị nhóm `SystemState`.
    pub fn empty() -> Self {
        Self::default()
    }

    /// Áp dụng một delta `SystemMessage` lên trạng thái hiện tại.
    pub fn apply_delta(&self, sys: &SystemMessage) -> Self {
        let mut next = self.clone();
        if next.timestamp.is_none() {
            next.timestamp = Some(sys.timestamp);
        }
        if !sys.content.is_empty() {
            if next.content.is_empty() {
                next.content = sys.content.clone();
            } else {
                next.content.push_str("\n\n");
                next.content.push_str(&sys.content);
            }
        }
        for (k, v) in &sys.sections {
            match v {
                Some(val) => {
                    next.sections.insert(k.clone(), val.clone());
                }
                None => {
                    next.sections.remove(k);
                }
            }
        }
        for name in &sys.tools_removed {
            next.tools.remove(name);
        }
        for tool in &sys.tools_added {
            next.tools.insert(tool.name.clone(), tool.clone());
        }
        next
    }

    /// Phép hợp Vị nhóm hai trạng thái `SystemState` (kết hợp có tính kết hợp).
    pub fn combine(&self, other: &Self) -> Self {
        let mut next = self.clone();
        if next.timestamp.is_none() {
            next.timestamp = other.timestamp;
        }
        if !other.content.is_empty() {
            if next.content.is_empty() {
                next.content = other.content.clone();
            } else {
                next.content.push_str("\n\n");
                next.content.push_str(&other.content);
            }
        }
        for (k, v) in &other.sections {
            next.sections.insert(k.clone(), v.clone());
        }
        for (k, t) in &other.tools {
            next.tools.insert(k.clone(), t.clone());
        }
        next
    }

    /// Trả về danh sách công cụ hiện hành dạng `Vec<ToolDecl>`.
    pub fn current_tools(&self) -> Vec<ToolDecl> {
        self.tools.values().cloned().collect()
    }

    /// Đóng gói thành một `SystemMessage` dẫn đầu duy nhất (`getCurrentSystemMessage`).
    pub fn to_leading_system_message(&self) -> Option<SystemMessage> {
        if self.timestamp.is_none()
            && self.tools.is_empty()
            && self.content.is_empty()
            && self.sections.is_empty()
        {
            return None;
        }
        let sections = self
            .sections
            .iter()
            .map(|(k, v)| (k.clone(), Some(v.clone())))
            .collect();
        Some(SystemMessage {
            content: self.content.clone(),
            sections,
            tools_added: self.current_tools(),
            tools_removed: Vec::new(),
            timestamp: self.timestamp.unwrap_or(0),
        })
    }
}

/// Tái lập `SystemState` bằng cách gấp toàn bộ `SystemMessage` trên biên bản `AgentMessage`.
pub fn replay_system_state(messages: &[AgentMessage]) -> SystemState {
    messages.iter().fold(SystemState::empty(), |acc, msg| {
        if let AgentMessage::Llm(Message::System(sys)) = msg {
            acc.apply_delta(sys)
        } else {
            acc
        }
    })
}

/// Tái lập `SystemState` trên biên bản LLM `Message`.
pub fn replay_system_state_llm(messages: &[Message]) -> SystemState {
    messages.iter().fold(SystemState::empty(), |acc, msg| {
        if let Message::System(sys) = msg {
            acc.apply_delta(sys)
        } else {
            acc
        }
    })
}

/// Tính sai phân tối thiểu giữa tập công cụ trước và sau (`getToolStateChanges`).
/// Đổi định nghĩa cùng tên được biểu diễn bằng cặp gỡ bỏ + thêm lại.
pub fn diff_tool_declarations(prev: &[ToolDecl], next: &[ToolDecl]) -> ToolDelta {
    let prev_map: BTreeMap<&str, &ToolDecl> = prev.iter().map(|t| (t.name.as_str(), t)).collect();
    let next_map: BTreeMap<&str, &ToolDecl> = next.iter().map(|t| (t.name.as_str(), t)).collect();

    let added = next
        .iter()
        .filter(|tool| match prev_map.get(tool.name.as_str()) {
            None => true,
            Some(old) => !old.declarations_equal(tool),
        })
        .cloned()
        .collect();

    let removed = prev
        .iter()
        .filter(|tool| match next_map.get(tool.name.as_str()) {
            None => true,
            Some(cur) => !tool.declarations_equal(cur),
        })
        .map(|t| t.name.clone())
        .collect();

    ToolDelta { added, removed }
}

/// Thu gọn mọi `SystemMessage` giữa hội thoại thành một `SystemMessage` dẫn đầu duy nhất.
pub fn collapse_system_messages(messages: &[Message]) -> Vec<Message> {
    let state = replay_system_state_llm(messages);
    let mut out = Vec::new();
    if let Some(head) = state.to_leading_system_message() {
        out.push(Message::System(head));
    }
    for msg in messages {
        if !matches!(msg, Message::System(_)) {
            out.push(msg.clone());
        }
    }
    out
}

/// Phân bổ công cụ giữa trường top-level request và delta tại chỗ (`resolveTranscriptTools`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TranscriptTools {
    /// Tập công cụ gửi ở top-level request.
    pub request_tools: Vec<ToolDecl>,
    /// Số lượng `SystemMessage` đầu đã được gộp vào `request_tools`.
    pub folded_system_messages: usize,
}

fn find_last_non_additive_tool_change(sys_msgs: &[&SystemMessage]) -> Option<usize> {
    let mut declared = BTreeSet::new();
    let mut last = None;
    for (idx, msg) in sys_msgs.iter().enumerate() {
        if !msg.tools_removed.is_empty() {
            last = Some(idx);
        }
        for tool in &msg.tools_added {
            if declared.contains(&tool.name) {
                last = Some(idx);
            }
            declared.insert(tool.name.clone());
        }
    }
    last
}

/// Tối ưu hóa việc gửi khai báo công cụ theo năng lực wire của nhà cung cấp.
pub fn resolve_transcript_tools(
    messages: &[Message],
    support: TranscriptToolSupport,
) -> TranscriptTools {
    let sys_msgs: Vec<&SystemMessage> = messages
        .iter()
        .filter_map(|m| match m {
            Message::System(s) => Some(s),
            _ => None,
        })
        .collect();

    match support {
        TranscriptToolSupport::None => TranscriptTools {
            request_tools: replay_system_state_llm(messages).current_tools(),
            folded_system_messages: sys_msgs.len(),
        },
        TranscriptToolSupport::Changes => TranscriptTools {
            request_tools: Vec::new(),
            folded_system_messages: 0,
        },
        TranscriptToolSupport::Additions => {
            let has_leading = matches!(messages.first(), Some(Message::System(_)));
            let last_non_add = find_last_non_additive_tool_change(&sys_msgs)
                .map(|i| i + 1)
                .unwrap_or(0);
            let folded = last_non_add.max(usize::from(has_leading));
            let state = sys_msgs
                .iter()
                .take(folded)
                .fold(SystemState::empty(), |acc, s| acc.apply_delta(s));
            TranscriptTools {
                request_tools: state.current_tools(),
                folded_system_messages: folded,
            }
        }
    }
}

/// Kết quả tách ảnh khỏi một `ToolResultMessage` lỗi (Anthropic / Bedrock Claude).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitErrorToolResult {
    /// Nội dung văn bản thay thế cụm ảnh bằng placeholder.
    pub content: Vec<ContentBlock>,
    /// Dòng chú thích gắn trước ảnh gửi kèm trong tin nhắn `User`.
    pub caption: String,
    /// Danh sách `(data, mime_type)` các ảnh đã tách.
    pub images: Vec<(String, String)>,
}

const NON_VISION_USER_IMAGE_PLACEHOLDER: &str = "(image omitted: model does not support images)";
const NON_VISION_TOOL_IMAGE_PLACEHOLDER: &str =
    "(tool image omitted: model does not support images)";
const ERROR_TOOL_IMAGE_PLACEHOLDER: &str = "(image attached after the tool results)";

fn replace_images_with_placeholder(
    content: &[ContentBlock],
    placeholder: &str,
) -> Vec<ContentBlock> {
    let mut result = Vec::new();
    let mut prev_was_placeholder = false;
    for block in content {
        match block {
            ContentBlock::Image { .. } => {
                if !prev_was_placeholder {
                    result.push(ContentBlock::text(placeholder));
                }
                prev_was_placeholder = true;
            }
            ContentBlock::Text { text, .. } => {
                result.push(block.clone());
                prev_was_placeholder = text == placeholder;
            }
            other => {
                result.push(other.clone());
                prev_was_placeholder = false;
            }
        }
    }
    result
}

/// Tách ảnh ra khỏi `ToolResultMessage` có `is_error == true`.
pub fn split_error_tool_result_images(msg: &ToolResultMessage) -> Option<SplitErrorToolResult> {
    if !msg.is_error {
        return None;
    }
    let images: Vec<(String, String)> = msg
        .content
        .iter()
        .filter_map(|b| match b {
            ContentBlock::Image { data, mime_type } => Some((data.clone(), mime_type.clone())),
            _ => None,
        })
        .collect();
    if images.is_empty() {
        return None;
    }
    Some(SplitErrorToolResult {
        content: replace_images_with_placeholder(&msg.content, ERROR_TOOL_IMAGE_PLACEHOLDER),
        caption: format!(
            "Images from the error result of tool call {} ({}):",
            msg.tool_call_id, msg.tool_name
        ),
        images,
    })
}

/// Kiểm tra mã định danh tool call hợp lệ với Anthropic (`^[a-zA-Z0-9_-]{1,64}$`).
pub fn is_valid_anthropic_tool_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

/// Chuẩn hóa mã công cụ ngoại lai (ví dụ ID 450 ký tự chứa `|` của OpenAI Responses)
/// về dạng tương thích Anthropic `^[a-zA-Z0-9_-]{1,64}$` một cách tất định.
pub fn normalize_anthropic_tool_id(id: &str) -> String {
    if is_valid_anthropic_tool_id(id) {
        return id.to_string();
    }
    let sanitized: String = id
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b == b'_' || b == b'-' {
                b as char
            } else {
                '_'
            }
        })
        .collect();
    if sanitized.is_empty() {
        return "tool_0".to_string();
    }
    if sanitized.len() <= 64 {
        return sanitized;
    }
    // Băm FNV-1a 64-bit giữ tính duy nhất khi cắt chuỗi quá dài.
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in id.as_bytes() {
        hash ^= u64::from(*b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    let suffix = format!("_{hash:016x}");
    let prefix_len = 64 - suffix.len();
    format!("{}{}", &sanitized[..prefix_len], suffix)
}

/// Phép biến đổi tự nhiên 2 lượt thuần túy chuẩn hóa biên bản giữa các nhà cung cấp
/// (`transform-messages.ts`):
///
/// 1. **Lượt 1:** Hạ cấp ảnh với mô hình text-only, loại `Thinking` ngoại lai, tước chữ ký
///    ngoại lai, chuẩn hóa `ToolCall::id` và ánh xạ sang `ToolResult::tool_call_id`.
/// 2. **Lượt 2:** Bỏ qua lượt `Assistant` lỗi/hủy, giữ `SystemMessage` trong suốt qua tool calls,
///    tách ảnh khỏi tool result lỗi nếu cần, và đóng mọi orphan tool call bằng lỗi tổng hợp.
pub fn transform_messages_for_model(
    messages: &[Message],
    target: &ModelSpec,
    normalize_id: &dyn Fn(&str) -> String,
    synthetic_timestamp: u64,
) -> Vec<Message> {
    let mut id_map: BTreeMap<String, String> = BTreeMap::new();

    // Lượt 1: chuẩn hóa phương thức đầu vào, khối suy luận và ID công cụ.
    let mut pass1 = Vec::with_capacity(messages.len());
    for msg in messages {
        match msg {
            Message::System(_) => pass1.push(msg.clone()),
            Message::User(u) => {
                let content = if target.supports_images {
                    u.content.clone()
                } else {
                    replace_images_with_placeholder(&u.content, NON_VISION_USER_IMAGE_PLACEHOLDER)
                };
                pass1.push(Message::User(UserMessage {
                    content,
                    timestamp: u.timestamp,
                }));
            }
            Message::ToolResult(tr) => {
                let content = if target.supports_images {
                    tr.content.clone()
                } else {
                    replace_images_with_placeholder(&tr.content, NON_VISION_TOOL_IMAGE_PLACEHOLDER)
                };
                let mapped_id = id_map
                    .get(&tr.tool_call_id)
                    .cloned()
                    .unwrap_or_else(|| tr.tool_call_id.clone());
                pass1.push(Message::ToolResult(ToolResultMessage {
                    tool_call_id: mapped_id,
                    tool_name: tr.tool_name.clone(),
                    content,
                    is_error: tr.is_error,
                    timestamp: tr.timestamp,
                }));
            }
            Message::Assistant(a) => {
                let same_model = a.model == target.model;
                let mut content = Vec::with_capacity(a.content.len());
                for block in &a.content {
                    match block {
                        ContentBlock::Thinking {
                            thinking,
                            thinking_signature,
                            redacted,
                        } => {
                            if !same_model {
                                continue;
                            }
                            if *redacted
                                || thinking_signature.is_some()
                                || !thinking.trim().is_empty()
                            {
                                content.push(block.clone());
                            }
                        }
                        ContentBlock::Text {
                            text,
                            text_signature,
                        } => {
                            content.push(ContentBlock::Text {
                                text: text.clone(),
                                text_signature: if same_model {
                                    text_signature.clone()
                                } else {
                                    None
                                },
                            });
                        }
                        ContentBlock::ToolCall {
                            id,
                            name,
                            args_json,
                            thought_signature,
                        } => {
                            let new_id = if same_model {
                                id.clone()
                            } else {
                                let mapped = normalize_id(id);
                                if mapped != *id {
                                    id_map.insert(id.clone(), mapped.clone());
                                }
                                mapped
                            };
                            content.push(ContentBlock::ToolCall {
                                id: new_id,
                                name: name.clone(),
                                args_json: args_json.clone(),
                                thought_signature: if same_model {
                                    thought_signature.clone()
                                } else {
                                    None
                                },
                            });
                        }
                        ContentBlock::Image { .. } => content.push(block.clone()),
                    }
                }
                pass1.push(Message::Assistant(AssistantMessage {
                    content,
                    model: a.model.clone(),
                    stop_reason: a.stop_reason,
                    usage: a.usage,
                    error_message: a.error_message.clone(),
                    timestamp: a.timestamp,
                }));
            }
        }
    }

    // Lượt 2: vá cấu trúc, bỏ lượt lỗi/hủy, tách ảnh tool lỗi & đóng orphan tool calls.
    let mut result = Vec::new();
    let mut pending_calls: Vec<(String, String)> = Vec::new();
    let mut existing_result_ids: BTreeSet<String> = BTreeSet::new();
    let mut held_system_messages: Vec<Message> = Vec::new();
    let mut pending_error_images: Vec<(String, Vec<(String, String)>)> = Vec::new();

    let flush_pending =
        |result: &mut Vec<Message>,
         pending_calls: &mut Vec<(String, String)>,
         existing_ids: &mut BTreeSet<String>,
         held_sys: &mut Vec<Message>,
         err_imgs: &mut Vec<(String, Vec<(String, String)>)>| {
            if !pending_calls.is_empty() {
                for (tc_id, tc_name) in pending_calls.drain(..) {
                    if !existing_ids.contains(&tc_id) {
                        result.push(Message::ToolResult(ToolResultMessage {
                            tool_call_id: tc_id,
                            tool_name: tc_name,
                            content: vec![ContentBlock::text("No result provided")],
                            is_error: true,
                            timestamp: synthetic_timestamp,
                        }));
                    }
                }
                existing_ids.clear();
            }
            if !err_imgs.is_empty() {
                let mut user_blocks = Vec::new();
                for (caption, imgs) in err_imgs.drain(..) {
                    user_blocks.push(ContentBlock::text(caption));
                    for (data, mime_type) in imgs {
                        user_blocks.push(ContentBlock::Image { data, mime_type });
                    }
                }
                result.push(Message::User(UserMessage {
                    content: user_blocks,
                    timestamp: synthetic_timestamp,
                }));
            }
            result.append(held_sys);
        };

    for msg in pass1 {
        match msg {
            Message::Assistant(a) => {
                flush_pending(
                    &mut result,
                    &mut pending_calls,
                    &mut existing_result_ids,
                    &mut held_system_messages,
                    &mut pending_error_images,
                );
                if matches!(a.stop_reason, StopReason::Error | StopReason::Aborted) {
                    continue;
                }
                for block in &a.content {
                    if let ContentBlock::ToolCall { id, name, .. } = block {
                        pending_calls.push((id.clone(), name.clone()));
                    }
                }
                existing_result_ids.clear();
                result.push(Message::Assistant(a));
            }
            Message::ToolResult(mut tr) => {
                existing_result_ids.insert(tr.tool_call_id.clone());
                if target.splits_error_tool_images
                    && let Some(split) = split_error_tool_result_images(&tr)
                {
                    tr.content = split.content;
                    pending_error_images.push((split.caption, split.images));
                }
                result.push(Message::ToolResult(tr));
            }
            Message::System(_) => {
                if !pending_calls.is_empty() {
                    held_system_messages.push(msg);
                } else {
                    result.push(msg);
                }
            }
            Message::User(_) => {
                flush_pending(
                    &mut result,
                    &mut pending_calls,
                    &mut existing_result_ids,
                    &mut held_system_messages,
                    &mut pending_error_images,
                );
                result.push(msg);
            }
        }
    }

    flush_pending(
        &mut result,
        &mut pending_calls,
        &mut existing_result_ids,
        &mut held_system_messages,
        &mut pending_error_images,
    );

    if target.supports_mid_convo_system {
        result
    } else {
        collapse_system_messages(&result)
    }
}

// ============================================================================
// BƯỚC 2 (`pi-agent-core`): HÀNG ĐỢI KÉP STEERING / FOLLOW-UP & MÁY TRẠNG THÁI
// ============================================================================

/// Chế độ rút tin nhắn chờ khỏi hàng đợi (`PendingMessageQueue`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueMode {
    /// Mỗi lần chỉ rút đúng 1 thông điệp để mô hình xử lý từng bước.
    OneAtATime,
    /// Rút toàn bộ thông điệp đang chờ cùng lúc.
    All,
}

/// Hàng đợi thông điệp bất biến xây trên `FifoQueue<AgentMessage>`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingQueue {
    items: FifoQueue<AgentMessage>,
    mode: QueueMode,
}

impl PendingQueue {
    /// Tạo hàng đợi chờ mới với `QueueMode` chỉ định.
    pub fn new(mode: QueueMode) -> Self {
        Self {
            items: FifoQueue::new(),
            mode,
        }
    }

    /// Đọc chế độ rút hiện tại.
    pub const fn mode(&self) -> QueueMode {
        self.mode
    }

    /// Số lượng thông điệp đang xếp hàng.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Kiểm tra hàng đợi trống.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Đưa thông điệp mới vào cuối hàng đợi (trả về bản mới bất biến).
    pub fn enqueue(&self, msg: AgentMessage) -> Self {
        Self {
            items: self.items.enqueue_pure(msg),
            mode: self.mode,
        }
    }

    /// Xem trước các thông điệp sẽ được rút trong lần `drain` tiếp theo.
    pub fn peek(&self) -> Vec<AgentMessage> {
        let all = self.items.to_vec_fifo();
        match self.mode {
            QueueMode::OneAtATime => all.into_iter().take(1).collect(),
            QueueMode::All => all,
        }
    }

    /// Rút theo `QueueMode`, trả về `(tin nhắn đã rút, hàng đợi còn lại)`.
    pub fn drain(&self) -> (Vec<AgentMessage>, Self) {
        let mut next = self.items.clone();
        let mut drained = Vec::new();
        match self.mode {
            QueueMode::OneAtATime => {
                if let Some(first) = next.dequeue() {
                    drained.push(first);
                }
            }
            QueueMode::All => {
                while let Some(item) = next.dequeue() {
                    drained.push(item);
                }
            }
        }
        (
            drained,
            Self {
                items: next,
                mode: self.mode,
            },
        )
    }

    /// Xóa rỗng hàng đợi.
    pub fn clear(&self) -> Self {
        Self::new(self.mode)
    }
}

/// Chiến lược thực thi khi một lượt trợ lý có nhiều tool call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolExecutionMode {
    /// Chạy tuần tự từng công cụ; dừng/tiếm quyền nhanh hơn khi có `Steer`.
    Sequential,
    /// Chạy song song mọi công cụ đã chuẩn bị; trả `ToolResult` theo đúng thứ tự nguồn.
    Parallel,
}

/// Đặc tả một lời gọi công cụ chuẩn bị thực thi, giữ nguyên `source_index` gốc.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolCallSpec {
    /// Chỉ số thứ tự gốc trong thông điệp `Assistant`.
    pub source_index: usize,
    /// Mã lời gọi công cụ.
    pub id: String,
    /// Tên công cụ.
    pub name: String,
    /// Đối số JSON.
    pub args_json: String,
}

/// Kết quả hoàn thành của một công cụ (có thể đến từ vỏ thực thi theo thứ tự hoàn thành).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolCallOutcome {
    /// Chỉ số nguồn gốc trong lượt trợ lý để tái sắp xếp khi commit.
    pub source_index: usize,
    /// Mã lời gọi công cụ.
    pub tool_call_id: String,
    /// Tên công cụ.
    pub tool_name: String,
    /// Danh sách khối kết quả.
    pub content: Vec<ContentBlock>,
    /// Có phải lỗi hay không.
    pub is_error: bool,
    /// Nếu mọi công cụ trong lô đều đặt `true`, vòng lặp kết thúc không gọi LLM tiếp.
    pub terminate: bool,
}

/// Sự kiện vòng đời do `step_agent` phát ra để UI/Session theo dõi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentEvent {
    /// Bắt đầu phiên chạy tác tử.
    AgentStart,
    /// Bắt đầu một lượt mới.
    TurnStart,
    /// Bắt đầu phát/ghi một thông điệp.
    MessageStart(AgentMessage),
    /// Hoàn tất một thông điệp.
    MessageEnd(AgentMessage),
    /// Bắt đầu thực thi công cụ.
    ToolExecutionStart {
        /// ID lời gọi.
        id: String,
        /// Tên công cụ.
        name: String,
        /// Đối số JSON.
        args_json: String,
    },
    /// Hoàn tất thực thi công cụ (phát theo thứ tự hoàn thành thực tế).
    ToolExecutionEnd {
        /// ID lời gọi.
        id: String,
        /// Tên công cụ.
        name: String,
        /// Cờ lỗi.
        is_error: bool,
        /// Chuỗi tóm tắt đầu ra.
        output_preview: String,
    },
    /// Kết thúc một lượt.
    TurnEnd {
        /// Phản hồi trợ lý của lượt.
        assistant: AssistantMessage,
        /// Tập `ToolResult` của lượt theo đúng thứ tự nguồn.
        tool_results: Vec<ToolResultMessage>,
    },
    /// Kết thúc toàn bộ chu trình tác tử.
    AgentEnd {
        /// Các thông điệp mới sinh ra trong lần chạy này.
        new_messages: Vec<AgentMessage>,
    },
}

/// Pha hiện tại của máy trạng thái `AgentMachine`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentPhase {
    /// Nhàn rỗi chờ đầu vào người dùng.
    Idle,
    /// Đang đợi phản hồi từ LLM.
    WaitingForLlm,
    /// Đang thực thi công cụ của lượt hiện tại.
    ExecutingTools {
        /// Phản hồi trợ lý chứa lời gọi công cụ.
        assistant: AssistantMessage,
        /// Danh sách công cụ đang chờ kết quả.
        calls: Vec<ToolCallSpec>,
        /// Chế độ chạy.
        mode: ToolExecutionMode,
    },
    /// Đã dừng do hủy chủ động.
    Aborted,
}

/// Trạng thái thuần hàm đầy đủ của `pi-agent-core`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentMachine {
    /// Pha hiện tại.
    pub phase: AgentPhase,
    /// Toàn bộ lịch sử ngữ cảnh hiện tại.
    pub messages: Vec<AgentMessage>,
    /// Danh sách thông điệp phát sinh trong đợt chạy hiện tại.
    pub new_messages: Vec<AgentMessage>,
    /// Tập công cụ khả dụng mà runtime có thể chạy.
    pub tools: Vec<ToolDecl>,
    /// Đặc tả mô hình mục tiêu.
    pub model: ModelSpec,
    /// Hàng đợi lái hướng ưu tiên cao (ngắt/tiếm quyền giữa chừng).
    pub steering_queue: PendingQueue,
    /// Hàng đợi nối tiếp (chỉ rút khi vòng trong hoàn tất hết việc).
    pub follow_up_queue: PendingQueue,
    /// Chiến lược mặc định khi chạy nhiều tool calls.
    pub tool_execution_mode: ToolExecutionMode,
    /// Số lượt đã chạy.
    pub turn_index: usize,
    /// Đồng hồ logic tăng đơn điệu cho mỗi bước.
    pub logical_clock: u64,
}

impl AgentMachine {
    /// Tạo máy trạng thái tác tử mới ở pha `Idle`.
    pub fn new(
        model: ModelSpec,
        tools: Vec<ToolDecl>,
        tool_execution_mode: ToolExecutionMode,
        steering_mode: QueueMode,
        follow_up_mode: QueueMode,
    ) -> Self {
        Self {
            phase: AgentPhase::Idle,
            messages: Vec::new(),
            new_messages: Vec::new(),
            tools,
            model,
            steering_queue: PendingQueue::new(steering_mode),
            follow_up_queue: PendingQueue::new(follow_up_mode),
            tool_execution_mode,
            turn_index: 0,
            logical_clock: 1,
        }
    }
}

/// Đầu vào sự kiện đẩy vào máy trạng thái thuần `step_agent`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentInput {
    /// Yêu cầu khởi đầu từ người dùng.
    UserPrompt(Vec<AgentMessage>),
    /// Thông điệp lái hướng ưu tiên cao (`steering`).
    Steer(AgentMessage),
    /// Thông điệp nối tiếp (`followUp`) chỉ chạy khi tác tử chuẩn bị nghỉ.
    FollowUp(AgentMessage),
    /// Nhà cung cấp vừa trả xong một phản hồi trợ lý.
    StreamFinished(AssistantMessage),
    /// Lô kết quả công cụ hoàn tất (có thể ở thứ tự hoàn thành bất kỳ).
    ToolBatchCompleted {
        /// Kết quả từng công cụ đã chạy xong.
        outcomes: Vec<ToolCallOutcome>,
    },
    /// Lệnh hủy chu trình hiện tại.
    Abort,
}

/// Hiệu ứng lệnh mà vỏ mệnh lệnh (`MockLlm` / runner) phải thực thi thay lõi thuần.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentEffect {
    /// Phát sự kiện ra nhật ký/UI.
    EmitEvent(AgentEvent),
    /// Gọi nhà cung cấp LLM với biên bản đã chuyển đổi theo `ModelSpec`.
    CallLlm {
        /// Mô hình gọi.
        model: ModelSpec,
        /// Biên bản chuẩn bị sẵn cho mô hình đích.
        messages: Vec<Message>,
    },
    /// Yêu cầu vỏ mệnh lệnh thực thi các công cụ.
    ExecuteTools {
        /// Tuần tự hay song song.
        mode: ToolExecutionMode,
        /// Danh sách đặc tả công cụ.
        calls: Vec<ToolCallSpec>,
    },
    /// Máy trạng thái đã trở về nghỉ (`Idle`).
    Idle,
}

/// Khai báo thay đổi công cụ trước khi gửi các thông điệp chờ (`declareToolChanges`).
pub fn declare_tool_changes(
    committed: &[AgentMessage],
    tools: &[ToolDecl],
    pending: &[AgentMessage],
    timestamp: u64,
) -> Vec<AgentMessage> {
    let mut combined = Vec::with_capacity(committed.len() + pending.len());
    combined.extend_from_slice(committed);
    combined.extend_from_slice(pending);
    let current = replay_system_state(&combined).current_tools();
    let delta = diff_tool_declarations(&current, tools);
    if delta.added.is_empty() && delta.removed.is_empty() {
        return pending.to_vec();
    }
    let sys_msg = AgentMessage::Llm(Message::System(SystemMessage {
        content: String::new(),
        sections: BTreeMap::new(),
        tools_added: delta.added,
        tools_removed: delta.removed,
        timestamp,
    }));
    let insert_idx = pending
        .iter()
        .position(|m| !m.is_system())
        .unwrap_or(pending.len());
    let mut out = Vec::with_capacity(pending.len() + 1);
    out.extend_from_slice(&pending[..insert_idx]);
    out.push(sys_msg);
    out.extend_from_slice(&pending[insert_idx..]);
    out
}

fn prepare_llm_call(machine: &AgentMachine) -> AgentEffect {
    let raw = convert_to_llm(&machine.messages);
    let transformed = transform_messages_for_model(
        &raw,
        &machine.model,
        &normalize_anthropic_tool_id,
        machine.logical_clock,
    );
    AgentEffect::CallLlm {
        model: machine.model.clone(),
        messages: transformed,
    }
}

fn preview_content(content: &[ContentBlock]) -> String {
    content
        .iter()
        .filter_map(|b| match b {
            ContentBlock::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Hàm chuyển trạng thái thuần hàm của `pi-agent-core` (`runLoop` dạng Elm/TEA):
/// - `Steering` luôn ưu tiên hơn `FollowUp`, chiếm quyền trước khi kiểm tra `FollowUp`.
/// - `FollowUp` chỉ rút khi cả tool loop lẫn `Steering` đã cạn (`Idle` boundary).
/// - Khi `StopReason::Length` kèm tool calls: từ chối toàn bộ thay vì chạy JSON bị cắt cụt.
/// - Thực thi song song phát `ToolExecutionEnd` theo thứ tự hoàn thành, nhưng ghi nhận
///   `ToolResult` vào lịch sử theo đúng `source_index` gốc của trợ lý.
pub fn step_agent(mut state: AgentMachine, input: AgentInput) -> (AgentMachine, Vec<AgentEffect>) {
    let mut effects = Vec::new();
    state.logical_clock += 1;

    match input {
        AgentInput::Steer(msg) => {
            state.steering_queue = state.steering_queue.enqueue(msg);
            (state, effects)
        }
        AgentInput::FollowUp(msg) => {
            state.follow_up_queue = state.follow_up_queue.enqueue(msg);
            (state, effects)
        }
        AgentInput::Abort => {
            state.phase = AgentPhase::Aborted;
            let new_msgs = std::mem::take(&mut state.new_messages);
            effects.push(AgentEffect::EmitEvent(AgentEvent::AgentEnd {
                new_messages: new_msgs,
            }));
            effects.push(AgentEffect::Idle);
            (state, effects)
        }
        AgentInput::UserPrompt(prompts) => {
            state.new_messages.clear();
            state.turn_index = 1;
            let (steered, next_steer) = state.steering_queue.drain();
            state.steering_queue = next_steer;

            let mut to_commit = prompts;
            to_commit.extend(steered);
            let declared = declare_tool_changes(
                &state.messages,
                &state.tools,
                &to_commit,
                state.logical_clock,
            );

            effects.push(AgentEffect::EmitEvent(AgentEvent::AgentStart));
            effects.push(AgentEffect::EmitEvent(AgentEvent::TurnStart));
            for m in &declared {
                effects.push(AgentEffect::EmitEvent(AgentEvent::MessageStart(m.clone())));
                effects.push(AgentEffect::EmitEvent(AgentEvent::MessageEnd(m.clone())));
                state.messages.push(m.clone());
                state.new_messages.push(m.clone());
            }
            state.phase = AgentPhase::WaitingForLlm;
            effects.push(prepare_llm_call(&state));
            (state, effects)
        }
        AgentInput::StreamFinished(assistant) => {
            let msg_wrapped = AgentMessage::Llm(Message::Assistant(assistant.clone()));
            effects.push(AgentEffect::EmitEvent(AgentEvent::MessageStart(
                msg_wrapped.clone(),
            )));
            effects.push(AgentEffect::EmitEvent(AgentEvent::MessageEnd(
                msg_wrapped.clone(),
            )));
            state.messages.push(msg_wrapped.clone());
            state.new_messages.push(msg_wrapped);

            if matches!(
                assistant.stop_reason,
                StopReason::Error | StopReason::Aborted
            ) {
                effects.push(AgentEffect::EmitEvent(AgentEvent::TurnEnd {
                    assistant,
                    tool_results: Vec::new(),
                }));
                let finished = std::mem::take(&mut state.new_messages);
                effects.push(AgentEffect::EmitEvent(AgentEvent::AgentEnd {
                    new_messages: finished,
                }));
                state.phase = AgentPhase::Idle;
                effects.push(AgentEffect::Idle);
                return (state, effects);
            }

            let calls: Vec<ToolCallSpec> = assistant
                .content
                .iter()
                .filter_map(|b| match b {
                    ContentBlock::ToolCall {
                        id,
                        name,
                        args_json,
                        ..
                    } => Some((id.clone(), name.clone(), args_json.clone())),
                    _ => None,
                })
                .enumerate()
                .map(|(idx, (id, name, args_json))| ToolCallSpec {
                    source_index: idx,
                    id,
                    name,
                    args_json,
                })
                .collect();

            if !calls.is_empty() {
                if assistant.stop_reason == StopReason::Length {
                    // Cấm chạy mọi tool call khi câu trả lời bị cắt cụt do chạm giới hạn token.
                    let mut tool_results = Vec::with_capacity(calls.len());
                    for call in &calls {
                        effects.push(AgentEffect::EmitEvent(AgentEvent::ToolExecutionStart {
                            id: call.id.clone(),
                            name: call.name.clone(),
                            args_json: call.args_json.clone(),
                        }));
                        let err_text = format!(
                            "Tool call \"{}\" was not executed: the response hit the output token limit, so its arguments may be truncated.",
                            call.name
                        );
                        effects.push(AgentEffect::EmitEvent(AgentEvent::ToolExecutionEnd {
                            id: call.id.clone(),
                            name: call.name.clone(),
                            is_error: true,
                            output_preview: err_text.clone(),
                        }));
                        let tr = ToolResultMessage {
                            tool_call_id: call.id.clone(),
                            tool_name: call.name.clone(),
                            content: vec![ContentBlock::text(err_text)],
                            is_error: true,
                            timestamp: state.logical_clock,
                        };
                        let tr_msg = AgentMessage::Llm(Message::ToolResult(tr.clone()));
                        effects.push(AgentEffect::EmitEvent(AgentEvent::MessageStart(
                            tr_msg.clone(),
                        )));
                        effects.push(AgentEffect::EmitEvent(AgentEvent::MessageEnd(
                            tr_msg.clone(),
                        )));
                        state.messages.push(tr_msg.clone());
                        state.new_messages.push(tr_msg);
                        tool_results.push(tr);
                    }
                    effects.push(AgentEffect::EmitEvent(AgentEvent::TurnEnd {
                        assistant,
                        tool_results,
                    }));
                    // Vòng trong tiếp tục: kiểm tra steering, sau đó gọi lại LLM.
                    continue_inner_or_outer(&mut state, &mut effects, false);
                    return (state, effects);
                }

                for call in &calls {
                    effects.push(AgentEffect::EmitEvent(AgentEvent::ToolExecutionStart {
                        id: call.id.clone(),
                        name: call.name.clone(),
                        args_json: call.args_json.clone(),
                    }));
                }
                let mode = state.tool_execution_mode;
                state.phase = AgentPhase::ExecutingTools {
                    assistant,
                    calls: calls.clone(),
                    mode,
                };
                effects.push(AgentEffect::ExecuteTools { mode, calls });
                return (state, effects);
            }

            effects.push(AgentEffect::EmitEvent(AgentEvent::TurnEnd {
                assistant,
                tool_results: Vec::new(),
            }));
            continue_inner_or_outer(&mut state, &mut effects, true);
            (state, effects)
        }
        AgentInput::ToolBatchCompleted { outcomes } => {
            let (assistant, calls) = match std::mem::replace(&mut state.phase, AgentPhase::Idle) {
                AgentPhase::ExecutingTools {
                    assistant, calls, ..
                } => (assistant, calls),
                other => {
                    state.phase = other;
                    return (state, effects);
                }
            };

            // 1. Phát `ToolExecutionEnd` theo ĐÚNG thứ tự hoàn thành thực tế.
            let mut seen_indices = BTreeSet::new();
            let mut by_source: BTreeMap<usize, ToolCallOutcome> = BTreeMap::new();
            for outcome in outcomes {
                seen_indices.insert(outcome.source_index);
                effects.push(AgentEffect::EmitEvent(AgentEvent::ToolExecutionEnd {
                    id: outcome.tool_call_id.clone(),
                    name: outcome.tool_name.clone(),
                    is_error: outcome.is_error,
                    output_preview: preview_content(&outcome.content),
                }));
                by_source.insert(outcome.source_index, outcome);
            }

            // Nếu bị steering chiếm quyền giữa lô, điền lỗi tổng hợp cho các tool chưa kịp chạy.
            for call in &calls {
                if !seen_indices.contains(&call.source_index) {
                    let skip_msg = "Skipped due to queued user steering message.".to_string();
                    effects.push(AgentEffect::EmitEvent(AgentEvent::ToolExecutionEnd {
                        id: call.id.clone(),
                        name: call.name.clone(),
                        is_error: true,
                        output_preview: skip_msg.clone(),
                    }));
                    by_source.insert(
                        call.source_index,
                        ToolCallOutcome {
                            source_index: call.source_index,
                            tool_call_id: call.id.clone(),
                            tool_name: call.name.clone(),
                            content: vec![ContentBlock::text(skip_msg)],
                            is_error: true,
                            terminate: false,
                        },
                    );
                }
            }

            // 2. Ghi nhận `ToolResult` vào lịch sử theo ĐÚNG `source_index` gốc của trợ lý.
            let all_terminate = !by_source.is_empty() && by_source.values().all(|o| o.terminate);
            let mut tool_results = Vec::with_capacity(by_source.len());
            for (_idx, outcome) in by_source {
                let tr = ToolResultMessage {
                    tool_call_id: outcome.tool_call_id,
                    tool_name: outcome.tool_name,
                    content: outcome.content,
                    is_error: outcome.is_error,
                    timestamp: state.logical_clock,
                };
                let tr_msg = AgentMessage::Llm(Message::ToolResult(tr.clone()));
                effects.push(AgentEffect::EmitEvent(AgentEvent::MessageStart(
                    tr_msg.clone(),
                )));
                effects.push(AgentEffect::EmitEvent(AgentEvent::MessageEnd(
                    tr_msg.clone(),
                )));
                state.messages.push(tr_msg.clone());
                state.new_messages.push(tr_msg);
                tool_results.push(tr);
            }

            effects.push(AgentEffect::EmitEvent(AgentEvent::TurnEnd {
                assistant,
                tool_results,
            }));
            continue_inner_or_outer(&mut state, &mut effects, all_terminate);
            (state, effects)
        }
    }
}

fn continue_inner_or_outer(
    state: &mut AgentMachine,
    effects: &mut Vec<AgentEffect>,
    batch_terminates: bool,
) {
    // Vòng trong: kiểm tra `steering_queue` trước hoặc khi công cụ vẫn tiếp tục vòng lặp.
    let (steered, next_steer) = state.steering_queue.drain();
    state.steering_queue = next_steer;
    if !steered.is_empty() || !batch_terminates {
        state.turn_index += 1;
        effects.push(AgentEffect::EmitEvent(AgentEvent::TurnStart));
        let declared =
            declare_tool_changes(&state.messages, &state.tools, &steered, state.logical_clock);
        for m in &declared {
            effects.push(AgentEffect::EmitEvent(AgentEvent::MessageStart(m.clone())));
            effects.push(AgentEffect::EmitEvent(AgentEvent::MessageEnd(m.clone())));
            state.messages.push(m.clone());
            state.new_messages.push(m.clone());
        }
        state.phase = AgentPhase::WaitingForLlm;
        effects.push(prepare_llm_call(state));
        return;
    }

    // Vòng ngoài: chỉ kiểm tra `follow_up_queue` khi vòng trong hoàn tất và không còn steering.
    let (follow_ups, next_follow) = state.follow_up_queue.drain();
    state.follow_up_queue = next_follow;
    if !follow_ups.is_empty() {
        state.turn_index += 1;
        effects.push(AgentEffect::EmitEvent(AgentEvent::TurnStart));
        let declared = declare_tool_changes(
            &state.messages,
            &state.tools,
            &follow_ups,
            state.logical_clock,
        );
        for m in &declared {
            effects.push(AgentEffect::EmitEvent(AgentEvent::MessageStart(m.clone())));
            effects.push(AgentEffect::EmitEvent(AgentEvent::MessageEnd(m.clone())));
            state.messages.push(m.clone());
            state.new_messages.push(m.clone());
        }
        state.phase = AgentPhase::WaitingForLlm;
        effects.push(prepare_llm_call(state));
        return;
    }

    let finished = std::mem::take(&mut state.new_messages);
    effects.push(AgentEffect::EmitEvent(AgentEvent::AgentEnd {
        new_messages: finished,
    }));
    state.phase = AgentPhase::Idle;
    effects.push(AgentEffect::Idle);
}

// ============================================================================
// BƯỚC 3 (`SessionTree` JSONL V3): CÂY BẤT BIẾN, CONTEXT EDIT, COMPACTION & LCA
// ============================================================================

/// Phiên bản lược đồ JSONL hiện hành của Pi (`CURRENT_SESSION_VERSION = 3`).
pub const CURRENT_SESSION_VERSION: u32 = 3;

/// Định danh nút bất biến trong `SessionTree` (Newtype).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EntryId(pub String);

impl fmt::Display for EntryId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Lỗi thao tác trên `SessionTree` và bộ mã hóa JSONL v3.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionError {
    /// Mã nút bị trùng trong nhật ký chỉ-thêm.
    DuplicateEntryId(EntryId),
    /// Không tìm thấy nút đích.
    EntryNotFound(EntryId),
    /// Mục tiêu `ContextEdit` không nằm trên nhánh đang hoạt động.
    TargetNotOnActiveBranch(EntryId),
    /// Nút mục tiêu không phải tin nhắn có thể biên tập ngữ cảnh.
    NonEditableEntry(EntryId),
    /// Dữ liệu JSONL bị hỏng hoặc thiếu phần đầu `session`.
    InvalidJsonl(String),
}

impl fmt::Display for SessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DuplicateEntryId(id) => write!(f, "trùng mã nút phiên `{id}`"),
            Self::EntryNotFound(id) => write!(f, "không tìm thấy nút phiên `{id}`"),
            Self::TargetNotOnActiveBranch(id) => {
                write!(f, "nút `{id}` không nằm trên nhánh hiện hành")
            }
            Self::NonEditableEntry(id) => write!(f, "nút `{id}` không thể biên tập ngữ cảnh"),
            Self::InvalidJsonl(msg) => write!(f, "JSONL phiên không hợp lệ: {msg}"),
        }
    }
}

impl std::error::Error for SessionError {}

/// Vị nhóm (Monoid) tích lũy thao tác tệp across compaction và branch summary.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileOps {
    /// Tập đường dẫn đã gọi công cụ `read`.
    pub read: BTreeSet<String>,
    /// Tập đường dẫn đã ghi đè bằng `write`.
    pub written: BTreeSet<String>,
    /// Tập đường dẫn đã sửa bằng `edit`.
    pub edited: BTreeSet<String>,
}

impl FileOps {
    /// Phần tử đơn vị của Vị nhóm `FileOps`.
    pub fn empty() -> Self {
        Self::default()
    }

    /// Phép hợp Vị nhóm có tính kết hợp & giao hoán trên các tập `BTreeSet`.
    pub fn combine(&self, other: &Self) -> Self {
        Self {
            read: self.read.union(&other.read).cloned().collect(),
            written: self.written.union(&other.written).cloned().collect(),
            edited: self.edited.union(&other.edited).cloned().collect(),
        }
    }

    /// Trích xuất các thao tác `read` / `write` / `edit` từ lời gọi công cụ trong `AgentMessage`.
    pub fn extract_from_message(&mut self, msg: &AgentMessage) {
        let AgentMessage::Llm(Message::Assistant(a)) = msg else {
            return;
        };
        for block in &a.content {
            if let ContentBlock::ToolCall {
                name, args_json, ..
            } = block
                && let Ok(parsed) = parse_json(args_json)
                && let Some(path) = parsed.get("path").and_then(JsonValue::as_str)
            {
                match name.as_str() {
                    "read" => {
                        self.read.insert(path.to_string());
                    }
                    "write" => {
                        self.written.insert(path.to_string());
                    }
                    "edit" => {
                        self.edited.insert(path.to_string());
                    }
                    _ => {}
                }
            }
        }
    }

    /// Tách `read_only = read \ (written U edited)` và `modified = written U edited` (tất định).
    pub fn compute_lists(&self) -> (Vec<String>, Vec<String>) {
        let modified_set: BTreeSet<String> = self.edited.union(&self.written).cloned().collect();
        let read_only: Vec<String> = self.read.difference(&modified_set).cloned().collect();
        let modified: Vec<String> = modified_set.into_iter().collect();
        (read_only, modified)
    }
}

/// Nội dung thay thế của một `ContextEdit` theo nhánh (chỉ-thêm).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ContextReplacement {
    /// Loại bỏ hoàn toàn đóng góp của nút đích khỏi ngữ cảnh mô hình.
    Omit,
    /// Thay nội dung bằng chuỗi văn bản mới.
    ReplaceText(String),
    /// Thay nội dung bằng danh sách khối mới.
    ReplaceBlocks(Vec<ContentBlock>),
}

/// Tải trọng phân biệt của từng dòng `SessionEntry` trong cây JSONL v3.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntryPayload {
    /// Thông điệp hội thoại (`user`, `assistant`, `toolResult`, `system`, `custom`...).
    Message(AgentMessage),
    /// Thay đổi mức suy luận.
    ThinkingLevelChange(String),
    /// Thay đổi nhà cung cấp/mô hình giữa phiên.
    ModelChange {
        /// Nhà cung cấp.
        provider: String,
        /// Mã mô hình.
        model_id: String,
    },
    /// Ghi nhận tiêu thụ token phụ trợ.
    UsageRecord {
        /// Nhà cung cấp.
        provider: String,
        /// Mã mô hình.
        model_id: String,
        /// Thống kê token.
        usage: Usage,
    },
    /// Điểm nén ngữ cảnh định kỳ.
    Compaction {
        /// Bản tóm tắt cấu trúc.
        summary: String,
        /// Nút sớm nhất giữ nguyên vẹn sau bản tóm tắt.
        first_kept_entry_id: EntryId,
        /// Số token trước khi nén.
        tokens_before: u64,
        /// Thống kê tệp cộng dồn.
        file_ops: FileOps,
        /// Ảnh chụp trạng thái system prompt tại điểm nén.
        system_snapshot: Option<SystemMessage>,
    },
    /// Bản tóm tắt nhánh bị bỏ lại khi chuyển nhánh bằng `/tree`.
    BranchSummary {
        /// Nút lá nhánh cũ vừa rời đi.
        from_id: EntryId,
        /// Bản tóm tắt Markdown.
        summary: String,
        /// Tập tệp đọc/sửa cộng dồn của nhánh cũ.
        file_ops: FileOps,
    },
    /// Dữ liệu riêng của extension (không gửi tới LLM).
    Custom {
        /// Loại mục.
        custom_type: String,
        /// Chuỗi dữ liệu.
        data: String,
    },
    /// Thông điệp mở rộng của extension tham gia ngữ cảnh LLM.
    CustomMessage {
        /// Loại mục.
        custom_type: String,
        /// Nội dung.
        content: String,
        /// Cờ hiển thị.
        display: bool,
    },
    /// Phép biên tập hoặc ẩn theo nhánh đối với một nút cũ hơn.
    ContextEdit {
        /// Mã nút bị sửa/ẩn trên nhánh hiện hành.
        target_id: EntryId,
        /// Nội dung thay thế hoặc ẩn (`Omit`).
        replacement: ContextReplacement,
    },
    /// Nhãn đánh dấu điều hướng trên một nút mục tiêu.
    Label {
        /// Nút được gắn nhãn.
        target_id: EntryId,
        /// Tên nhãn (`None` để xóa nhãn).
        label: Option<String>,
    },
    /// Siêu dữ liệu tên hiển thị của phiên.
    SessionInfo {
        /// Tên phiên.
        name: Option<String>,
    },
}

/// Nút nhật ký chỉ-thêm tạo nên cây `SessionTree`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionEntry {
    /// Định danh duy nhất của nút.
    pub id: EntryId,
    /// Con trỏ trỏ về nút cha (`None` là gốc).
    pub parent_id: Option<EntryId>,
    /// Dấu thời gian ISO-8601 tổng hợp.
    pub timestamp: String,
    /// Nội dung bản ghi.
    pub payload: EntryPayload,
}

/// Dòng tiêu đề phiên ở dòng 1 tệp JSONL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionHeader {
    /// Phiên bản lược đồ (mặc định `3`).
    pub version: u32,
    /// ID phiên duy nhất.
    pub id: String,
    /// Thời điểm tạo.
    pub timestamp: String,
    /// Thư mục làm việc gốc.
    pub cwd: String,
    /// Đường dẫn phiên cha nếu được rẽ nhánh từ phiên khác.
    pub parent_session: Option<String>,
}

/// Một nút đã chiếu kèm danh sách thông điệp hiển thị cho mô hình.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectedSessionEntry {
    /// Nút gốc bất biến.
    pub source_entry: SessionEntry,
    /// Thông điệp đã áp dụng `ContextEdit`.
    pub messages: Vec<AgentMessage>,
}

/// Kết quả chiếu ngữ cảnh thuần hàm trên đường dẫn từ gốc tới `leaf`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionProjection {
    /// Các nút đã chiếu.
    pub entries: Vec<ProjectedSessionEntry>,
    /// Chuỗi thông điệp phẳng sẵn sàng cho LLM.
    pub messages: Vec<AgentMessage>,
    /// Mức suy luận hiện hành trên nhánh.
    pub thinking_level: String,
    /// Nhà cung cấp và mô hình hiện hành trên nhánh.
    pub model: Option<(String, String)>,
}

/// Nút cây phòng thủ để hiển thị giao diện `/tree`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionTreeNode {
    /// Bản ghi tại nút này.
    pub entry: SessionEntry,
    /// Các nút con trực tiếp.
    pub children: Vec<SessionTreeNode>,
    /// Nhãn hiện hành nếu có.
    pub label: Option<String>,
}

/// Cây phiên bất biến chỉ-thêm cùng con trỏ `leaf` có thể dịch chuyển (Persistent Tree + Zipper Cursor).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionTree {
    header: SessionHeader,
    entries: Vec<SessionEntry>,
    by_id: BTreeMap<EntryId, usize>,
    labels_by_id: BTreeMap<EntryId, String>,
    leaf: Option<EntryId>,
}

impl SessionTree {
    /// Khởi tạo một `SessionTree` rỗng với `leaf = None`.
    pub fn new(header: SessionHeader) -> Self {
        Self {
            header,
            entries: Vec::new(),
            by_id: BTreeMap::new(),
            labels_by_id: BTreeMap::new(),
            leaf: None,
        }
    }

    /// Đọc dòng đầu phiên.
    pub fn header(&self) -> &SessionHeader {
        &self.header
    }

    /// Con trỏ lá hiện hành (`leafId`).
    pub fn leaf(&self) -> Option<&EntryId> {
        self.leaf.as_ref()
    }

    /// Toàn bộ bản ghi theo thứ tự chỉ-thêm.
    pub fn entries(&self) -> &[SessionEntry] {
        &self.entries
    }

    /// Tra cứu nút theo `EntryId` trong `O(log N)`.
    pub fn get(&self, id: &EntryId) -> Option<&SessionEntry> {
        self.by_id.get(id).and_then(|idx| self.entries.get(*idx))
    }

    /// Lấy nhãn hiện hành của một nút.
    pub fn label_of(&self, id: &EntryId) -> Option<&str> {
        self.labels_by_id.get(id).map(String::as_str)
    }

    /// Thêm bản ghi mới gắn với `parent_id = self.leaf` và dời `leaf` tới nút mới (thuần hàm).
    pub fn append(
        &self,
        id: EntryId,
        timestamp: &str,
        payload: EntryPayload,
    ) -> Result<Self, SessionError> {
        if self.by_id.contains_key(&id) {
            return Err(SessionError::DuplicateEntryId(id));
        }

        if let EntryPayload::ContextEdit { target_id, .. } = &payload {
            let target = self
                .get(target_id)
                .ok_or_else(|| SessionError::EntryNotFound(target_id.clone()))?;
            if !self.active_path().iter().any(|e| &e.id == target_id) {
                return Err(SessionError::TargetNotOnActiveBranch(target_id.clone()));
            }
            let editable = matches!(
                target.payload,
                EntryPayload::CustomMessage { .. }
                    | EntryPayload::Message(AgentMessage::Llm(
                        Message::User(_) | Message::Assistant(_) | Message::ToolResult(_)
                    ))
            );
            if !editable {
                return Err(SessionError::NonEditableEntry(target_id.clone()));
            }
        }

        if let EntryPayload::Label { target_id, .. } = &payload
            && !self.by_id.contains_key(target_id)
        {
            return Err(SessionError::EntryNotFound(target_id.clone()));
        }

        let mut next = self.clone();
        let entry = SessionEntry {
            id: id.clone(),
            parent_id: next.leaf.clone(),
            timestamp: timestamp.to_string(),
            payload: payload.clone(),
        };
        if let EntryPayload::Label { target_id, label } = &payload {
            match label {
                Some(l) if !l.is_empty() => {
                    next.labels_by_id.insert(target_id.clone(), l.clone());
                }
                _ => {
                    next.labels_by_id.remove(target_id);
                }
            }
        }
        let idx = next.entries.len();
        next.by_id.insert(id.clone(), idx);
        next.entries.push(entry);
        next.leaf = Some(id);
        Ok(next)
    }

    /// Di chuyển con trỏ `leaf` sang một nút sẵn có mà không sửa đổi lịch sử (`branch`).
    pub fn branch(&self, target_id: &EntryId) -> Result<Self, SessionError> {
        if !self.by_id.contains_key(target_id) {
            return Err(SessionError::EntryNotFound(target_id.clone()));
        }
        let mut next = self.clone();
        next.leaf = Some(target_id.clone());
        Ok(next)
    }

    /// Đặt lại con trỏ `leaf = None` để tạo nhánh mới bắt đầu từ gốc (`resetLeaf`).
    pub fn reset_leaf(&self) -> Self {
        let mut next = self.clone();
        next.leaf = None;
        next
    }

    /// Chuyển nhánh tới `target_id` và gắn kèm `BranchSummary` của nhánh vừa rời bỏ.
    pub fn branch_with_summary(
        &self,
        target_id: Option<&EntryId>,
        new_entry_id: EntryId,
        timestamp: &str,
        summary: String,
        file_ops: FileOps,
    ) -> Result<Self, SessionError> {
        if let Some(tid) = target_id
            && !self.by_id.contains_key(tid)
        {
            return Err(SessionError::EntryNotFound(tid.clone()));
        }
        let from_id = self
            .leaf
            .clone()
            .unwrap_or_else(|| EntryId("root".to_string()));
        let mut moved = self.clone();
        moved.leaf = target_id.cloned();
        moved.append(
            new_entry_id,
            timestamp,
            EntryPayload::BranchSummary {
                from_id,
                summary,
                file_ops,
            },
        )
    }

    /// Trích xuất nhánh từ gốc tới `leaf_id` thành một `SessionTree` mới cô lập (`createBranchedSession`),
    /// nối lại `parent_id` quanh các nút `Label` đã loại bỏ và gắn lại nhãn đang hiệu lực.
    pub fn create_branched_session(
        &self,
        leaf_id: &EntryId,
        new_session_id: &str,
        timestamp: &str,
    ) -> Result<Self, SessionError> {
        let path = self.path_to(leaf_id);
        if path.is_empty() {
            return Err(SessionError::EntryNotFound(leaf_id.clone()));
        }
        let mut replacement_by_label: BTreeMap<EntryId, EntryId> = BTreeMap::new();
        let mut pending_labels: Vec<EntryId> = Vec::new();
        let mut path_without_labels: Vec<SessionEntry> = Vec::new();
        let mut parent_id: Option<EntryId> = None;

        for entry in path {
            if matches!(entry.payload, EntryPayload::Label { .. }) {
                pending_labels.push(entry.id.clone());
                continue;
            }
            for lbl_id in pending_labels.drain(..) {
                replacement_by_label.insert(lbl_id, entry.id.clone());
            }
            let mut cloned = entry.clone();
            cloned.parent_id = parent_id.clone();
            if let EntryPayload::Compaction {
                ref mut first_kept_entry_id,
                ..
            } = cloned.payload
                && let Some(remapped) = replacement_by_label.get(first_kept_entry_id)
            {
                *first_kept_entry_id = remapped.clone();
            }
            parent_id = Some(cloned.id.clone());
            path_without_labels.push(cloned);
        }

        let header = SessionHeader {
            version: CURRENT_SESSION_VERSION,
            id: new_session_id.to_string(),
            timestamp: timestamp.to_string(),
            cwd: self.header.cwd.clone(),
            parent_session: Some(self.header.id.clone()),
        };
        let mut out = Self::new(header);
        let path_ids: BTreeSet<EntryId> =
            path_without_labels.iter().map(|e| e.id.clone()).collect();
        for e in path_without_labels {
            let idx = out.entries.len();
            out.by_id.insert(e.id.clone(), idx);
            out.leaf = Some(e.id.clone());
            out.entries.push(e);
        }

        let mut lbl_seq = 1usize;
        for (target_id, label) in &self.labels_by_id {
            if path_ids.contains(target_id) {
                let mut lbl_id = EntryId(format!("lbl_{lbl_seq:04}"));
                while out.by_id.contains_key(&lbl_id) {
                    lbl_seq += 1;
                    lbl_id = EntryId(format!("lbl_{lbl_seq:04}"));
                }
                lbl_seq += 1;
                out = out.append(
                    lbl_id,
                    timestamp,
                    EntryPayload::Label {
                        target_id: target_id.clone(),
                        label: Some(label.clone()),
                    },
                )?;
            }
        }
        Ok(out)
    }

    /// Trả về đường đi từ gốc tới một `EntryId` cụ thể.
    pub fn path_to(&self, target: &EntryId) -> Vec<&SessionEntry> {
        let mut path = Vec::new();
        let mut cur = self.get(target);
        while let Some(entry) = cur {
            path.push(entry);
            cur = entry.parent_id.as_ref().and_then(|pid| self.get(pid));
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

    /// Danh sách nút có tính đến `Compaction` mới nhất trên `active_path`.
    pub fn build_context_entries(&self) -> Vec<&SessionEntry> {
        let path = self.active_path();
        let Some(comp_idx) = path
            .iter()
            .rposition(|e| matches!(e.payload, EntryPayload::Compaction { .. }))
        else {
            return path;
        };
        let comp = path[comp_idx];
        let EntryPayload::Compaction {
            first_kept_entry_id,
            ..
        } = &comp.payload
        else {
            return path;
        };
        let mut out = vec![comp];
        let mut found_first_kept = false;
        for entry in &path[..comp_idx] {
            if &entry.id == first_kept_entry_id {
                found_first_kept = true;
            }
            let is_sys_msg = matches!(
                entry.payload,
                EntryPayload::Message(AgentMessage::Llm(Message::System(_)))
            );
            if found_first_kept && !is_sys_msg {
                out.push(entry);
            }
        }
        out.extend_from_slice(&path[comp_idx + 1..]);
        out
    }

    /// Chiếu thuần hàm (`catamorphism`) các bản ghi hoạt động thành ngữ cảnh mô hình:
    /// áp dụng bản `ContextEdit` mới nhất trên mỗi `target_id` và theo dõi model/thinking.
    pub fn project_context(&self) -> SessionProjection {
        let path = self.active_path();
        let mut thinking_level = "off".to_string();
        let mut model: Option<(String, String)> = None;
        for entry in &path {
            match &entry.payload {
                EntryPayload::ThinkingLevelChange(lvl) => thinking_level = lvl.clone(),
                EntryPayload::ModelChange { provider, model_id } => {
                    model = Some((provider.clone(), model_id.clone()));
                }
                EntryPayload::Message(AgentMessage::Llm(Message::Assistant(a))) => {
                    model = Some((a.model.provider.clone(), a.model.id.clone()));
                }
                _ => {}
            }
        }

        let ctx_entries = self.build_context_entries();
        let mut edits: BTreeMap<&EntryId, &ContextReplacement> = BTreeMap::new();
        for entry in &ctx_entries {
            if let EntryPayload::ContextEdit {
                target_id,
                replacement,
            } = &entry.payload
            {
                edits.insert(target_id, replacement);
            }
        }

        let mut projected = Vec::with_capacity(ctx_entries.len());
        let mut flat_messages = Vec::new();
        for (idx, source) in ctx_entries.into_iter().enumerate() {
            let messages = if matches!(source.payload, EntryPayload::Compaction { .. }) && idx > 0 {
                Vec::new()
            } else {
                project_entry_messages(source, edits.get(&source.id).copied())
            };
            flat_messages.extend(messages.iter().cloned());
            projected.push(ProjectedSessionEntry {
                source_entry: source.clone(),
                messages,
            });
        }

        SessionProjection {
            entries: projected,
            messages: flat_messages,
            thinking_level,
            model,
        }
    }

    /// Dựng cây phân cấp phòng thủ không đệ quy sâu (dùng cho `/tree`).
    pub fn get_tree(&self) -> Vec<SessionTreeNode> {
        let mut children_map: BTreeMap<Option<EntryId>, Vec<&SessionEntry>> = BTreeMap::new();
        for e in &self.entries {
            let key = match &e.parent_id {
                Some(pid) if pid != &e.id && self.by_id.contains_key(pid) => Some(pid.clone()),
                _ => None,
            };
            children_map.entry(key).or_default().push(e);
        }
        build_tree_nodes(None, &children_map, &self.labels_by_id)
    }

    /// Tìm tổ tiên chung sâu nhất (Lowest Common Ancestor — LCA) giữa `a` và `b`.
    pub fn common_ancestor(&self, a: &EntryId, b: Option<&EntryId>) -> Option<EntryId> {
        let b_id = b?;
        let path_a: BTreeSet<EntryId> = self.path_to(a).into_iter().map(|e| e.id.clone()).collect();
        let path_b = self.path_to(b_id);
        path_b
            .into_iter()
            .rev()
            .find(|entry| path_a.contains(&entry.id))
            .map(|entry| entry.id.clone())
    }

    /// Thu thập toàn bộ nút trên nhánh bị rời bỏ từ `old_leaf` ngược về LCA với `new_leaf`,
    /// trả về `(Option<LCA>, các nút theo đúng thứ tự thời gian từ cũ tới mới)`.
    pub fn abandoned_branch(
        &self,
        old_leaf: &EntryId,
        new_leaf: Option<&EntryId>,
    ) -> (Option<EntryId>, Vec<&SessionEntry>) {
        if !self.by_id.contains_key(old_leaf) {
            return (None, Vec::new());
        }
        let lca = self.common_ancestor(old_leaf, new_leaf);
        let mut collected = Vec::new();
        let mut cur = Some(old_leaf.clone());
        while let Some(id) = cur {
            if lca.as_ref() == Some(&id) {
                break;
            }
            let Some(entry) = self.get(&id) else {
                break;
            };
            collected.push(entry);
            cur = entry.parent_id.clone();
        }
        collected.reverse();
        (lca, collected)
    }

    /// Hợp Vị nhóm `FileOps` trên toàn bộ nhánh bị bỏ (kể cả `BranchSummary` lồng bên trong).
    pub fn collect_branch_file_ops(&self, abandoned: &[&SessionEntry]) -> FileOps {
        let mut acc = FileOps::empty();
        for entry in abandoned {
            match &entry.payload {
                EntryPayload::BranchSummary { file_ops, .. } => {
                    acc = acc.combine(file_ops);
                }
                EntryPayload::Message(msg) => {
                    acc.extract_from_message(msg);
                }
                _ => {}
            }
        }
        acc
    }

    /// Xuất toàn bộ cây phiên thành chuỗi JSONL v3 (dòng 1 là header, các dòng sau là entry).
    pub fn to_jsonl(&self) -> String {
        let mut lines = Vec::with_capacity(self.entries.len() + 1);
        lines.push(encode_header(&self.header).to_json_string());
        for entry in &self.entries {
            lines.push(encode_entry(entry).to_json_string());
        }
        lines.join("\n")
    }

    /// Khôi phục `SessionTree` từ JSONL kèm di trú tự động v1 -> v2 -> v3.
    pub fn from_jsonl(jsonl: &str) -> Result<Self, SessionError> {
        let mut raw_objs = Vec::new();
        for line in jsonl.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Ok(JsonValue::Object(obj)) = parse_json(trimmed) {
                raw_objs.push(obj);
            }
        }
        if raw_objs.is_empty() {
            return Err(SessionError::InvalidJsonl("tệp JSONL rỗng".to_string()));
        }

        let header_obj = &raw_objs[0];
        if header_obj.get("type").and_then(JsonValue::as_str) != Some("session") {
            return Err(SessionError::InvalidJsonl(
                "dòng đầu thiếu `type: \"session\"`".to_string(),
            ));
        }
        let version = header_obj
            .get("version")
            .and_then(JsonValue::as_i64)
            .unwrap_or(1) as u32;
        let header = SessionHeader {
            version: CURRENT_SESSION_VERSION,
            id: header_obj
                .get("id")
                .and_then(JsonValue::as_str)
                .ok_or_else(|| SessionError::InvalidJsonl("thiếu header.id".to_string()))?
                .to_string(),
            timestamp: header_obj
                .get("timestamp")
                .and_then(JsonValue::as_str)
                .unwrap_or("")
                .to_string(),
            cwd: header_obj
                .get("cwd")
                .and_then(JsonValue::as_str)
                .unwrap_or("")
                .to_string(),
            parent_session: header_obj
                .get("parentSession")
                .and_then(JsonValue::as_str)
                .map(str::to_string),
        };

        let mut tree = Self::new(header);
        let mut v1_prev_id: Option<EntryId> = None;
        let mut v1_ids: Vec<EntryId> = Vec::new();

        for (idx, obj) in raw_objs.iter().skip(1).enumerate() {
            let id = if version < 2 {
                let generated_id = EntryId(format!("v1_{:04}", idx + 1));
                v1_ids.push(generated_id.clone());
                generated_id
            } else {
                EntryId(
                    obj.get("id")
                        .and_then(JsonValue::as_str)
                        .ok_or_else(|| SessionError::InvalidJsonl("thiếu entry.id".to_string()))?
                        .to_string(),
                )
            };
            let parent_id = if version < 2 {
                v1_prev_id.clone()
            } else {
                obj.get("parentId")
                    .and_then(JsonValue::as_str)
                    .map(|s| EntryId(s.to_string()))
            };
            v1_prev_id = Some(id.clone());

            let timestamp = obj
                .get("timestamp")
                .and_then(JsonValue::as_str)
                .unwrap_or("")
                .to_string();
            let payload = decode_entry_payload(obj, version, &v1_ids)?;
            if let EntryPayload::Label { target_id, label } = &payload {
                match label {
                    Some(l) if !l.is_empty() => {
                        tree.labels_by_id.insert(target_id.clone(), l.clone());
                    }
                    _ => {
                        tree.labels_by_id.remove(target_id);
                    }
                }
            }
            let pos = tree.entries.len();
            tree.by_id.insert(id.clone(), pos);
            tree.leaf = Some(id.clone());
            tree.entries.push(SessionEntry {
                id,
                parent_id,
                timestamp,
                payload,
            });
        }
        Ok(tree)
    }
}

fn build_tree_nodes(
    parent: Option<EntryId>,
    children_map: &BTreeMap<Option<EntryId>, Vec<&SessionEntry>>,
    labels: &BTreeMap<EntryId, String>,
) -> Vec<SessionTreeNode> {
    let Some(list) = children_map.get(&parent) else {
        return Vec::new();
    };
    list.iter()
        .map(|entry| SessionTreeNode {
            entry: (*entry).clone(),
            children: build_tree_nodes(Some(entry.id.clone()), children_map, labels),
            label: labels.get(&entry.id).cloned(),
        })
        .collect()
}

fn entry_to_context_messages(entry: &SessionEntry) -> Vec<AgentMessage> {
    match &entry.payload {
        EntryPayload::Message(m) => vec![m.clone()],
        EntryPayload::CustomMessage {
            custom_type,
            content,
            display,
            ..
        } => vec![AgentMessage::Custom {
            custom_type: custom_type.clone(),
            content: vec![ContentBlock::text(content.clone())],
            display: *display,
            timestamp: 0,
        }],
        EntryPayload::BranchSummary {
            from_id, summary, ..
        } => vec![AgentMessage::BranchSummary {
            summary: summary.clone(),
            from_id: from_id.0.clone(),
            timestamp: 0,
        }],
        EntryPayload::Compaction {
            summary,
            tokens_before,
            system_snapshot,
            ..
        } => {
            let mut out = Vec::new();
            if let Some(sys) = system_snapshot {
                out.push(AgentMessage::Llm(Message::System(sys.clone())));
            }
            out.push(AgentMessage::CompactionSummary {
                summary: summary.clone(),
                tokens_before: *tokens_before,
                timestamp: 0,
            });
            out
        }
        _ => Vec::new(),
    }
}

fn project_entry_messages(
    entry: &SessionEntry,
    edit: Option<&ContextReplacement>,
) -> Vec<AgentMessage> {
    let msgs = entry_to_context_messages(entry);
    let Some(rep) = edit else {
        return msgs;
    };
    if matches!(rep, ContextReplacement::Omit) {
        return Vec::new();
    }
    let blocks = match rep {
        ContextReplacement::Omit => unreachable!(),
        ContextReplacement::ReplaceText(t) => vec![ContentBlock::text(t.clone())],
        ContextReplacement::ReplaceBlocks(b) => b.clone(),
    };
    msgs.into_iter()
        .map(|m| match m {
            AgentMessage::Llm(Message::User(mut u)) => {
                u.content = blocks.clone();
                AgentMessage::Llm(Message::User(u))
            }
            AgentMessage::Llm(Message::Assistant(mut a)) => {
                a.content = blocks.clone();
                AgentMessage::Llm(Message::Assistant(a))
            }
            AgentMessage::Llm(Message::ToolResult(mut tr)) => {
                tr.content = blocks.clone();
                AgentMessage::Llm(Message::ToolResult(tr))
            }
            AgentMessage::Custom {
                custom_type,
                display,
                timestamp,
                ..
            } => AgentMessage::Custom {
                custom_type,
                content: blocks.clone(),
                display,
                timestamp,
            },
            other => other,
        })
        .collect()
}

/// Cài đặt nén ngữ cảnh (`DEFAULT_COMPACTION_SETTINGS` trong `compaction.ts`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CompactionSettings {
    /// Bật/tắt nén tự động.
    pub enabled: bool,
    /// Số token dự phòng cho câu trả lời tiếp theo.
    pub reserve_tokens: u64,
    /// Số token gần nhất cần giữ nguyên vẹn không nén.
    pub keep_recent_tokens: u64,
}

impl Default for CompactionSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            reserve_tokens: 16_384,
            keep_recent_tokens: 20_000,
        }
    }
}

/// Kết quả tìm điểm cắt nén ngữ cảnh (`CutPointResult`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CutPointResult {
    /// Chỉ số phần tử đầu tiên được giữ lại trong `entries`.
    pub first_kept_entry_index: usize,
    /// Nếu cắt giữa một lượt (`is_split_turn`), chỉ số nút bắt đầu lượt đó.
    pub turn_start_index: Option<usize>,
    /// `true` nếu điểm cắt nằm ở lượt trợ lý giữa chừng thay vì mở đầu lượt mới.
    pub is_split_turn: bool,
}

const ESTIMATED_IMAGE_CHARS: usize = 4800;

fn estimate_blocks_chars(blocks: &[ContentBlock]) -> usize {
    blocks
        .iter()
        .map(|b| match b {
            ContentBlock::Text { text, .. } => text.len(),
            ContentBlock::Thinking { thinking, .. } => thinking.len(),
            ContentBlock::Image { .. } => ESTIMATED_IMAGE_CHARS,
            ContentBlock::ToolCall {
                name, args_json, ..
            } => name.len() + args_json.len(),
        })
        .sum()
}

/// Ước lượng bảo thủ số token của một `AgentMessage` theo phép chia `ceil(chars / 4)`.
pub fn estimate_tokens(msg: &AgentMessage) -> u64 {
    let chars = match msg {
        AgentMessage::Llm(Message::System(s)) => {
            let sec: usize = s
                .sections
                .values()
                .filter_map(|v| v.as_ref().map(String::len))
                .sum();
            let tools: usize = s
                .tools_added
                .iter()
                .map(|t| t.name.len() + t.description.len() + t.schema_json.len())
                .sum();
            s.content.len() + sec + tools
        }
        AgentMessage::Llm(Message::User(u)) => estimate_blocks_chars(&u.content),
        AgentMessage::Llm(Message::Assistant(a)) => estimate_blocks_chars(&a.content),
        AgentMessage::Llm(Message::ToolResult(tr)) => estimate_blocks_chars(&tr.content),
        AgentMessage::Custom { content, .. } => estimate_blocks_chars(content),
        AgentMessage::BranchSummary { summary, .. }
        | AgentMessage::CompactionSummary { summary, .. } => summary.len(),
        AgentMessage::BashExecution {
            command,
            output,
            exclude_from_context,
            ..
        } => {
            if *exclude_from_context {
                0
            } else {
                command.len() + output.len()
            }
        }
    };
    (chars as u64).div_ceil(4)
}

/// Kiểm tra có cần kích hoạt nén ngữ cảnh không (`contextTokens > contextWindow - reserveTokens`).
pub fn should_compact(
    context_tokens: u64,
    context_window: u64,
    settings: CompactionSettings,
) -> bool {
    settings.enabled && context_tokens > context_window.saturating_sub(settings.reserve_tokens)
}

fn is_cut_point_message(msg: &AgentMessage) -> bool {
    !matches!(
        msg,
        AgentMessage::Llm(Message::ToolResult(_)) | AgentMessage::Llm(Message::System(_))
    )
}

fn is_turn_start_message(msg: &AgentMessage) -> bool {
    !matches!(
        msg,
        AgentMessage::Llm(Message::Assistant(_))
            | AgentMessage::Llm(Message::ToolResult(_))
            | AgentMessage::Llm(Message::System(_))
    )
}

fn is_turn_start_entry(entry: &SessionEntry) -> bool {
    if matches!(entry.payload, EntryPayload::Compaction { .. }) {
        return false;
    }
    entry_to_context_messages(entry)
        .iter()
        .any(is_turn_start_message)
}

/// Tìm điểm cắt nén ngữ cảnh trong `[start_index..end_index)`:
/// - Không bao giờ cắt ngay tại `ToolResult` (phải đi liền sau `Assistant` tool call).
/// - Phát hiện `is_split_turn` khi cắt vào giữa một lượt có nhiều bước tool call.
pub fn find_cut_point(
    entries: &[SessionEntry],
    start_index: usize,
    end_index: usize,
    keep_recent_tokens: u64,
) -> CutPointResult {
    let mut cut_points = Vec::new();
    for (i, entry) in entries.iter().enumerate().take(end_index).skip(start_index) {
        if !matches!(entry.payload, EntryPayload::Compaction { .. })
            && entry_to_context_messages(entry)
                .iter()
                .any(is_cut_point_message)
        {
            cut_points.push(i);
        }
    }
    if cut_points.is_empty() {
        return CutPointResult {
            first_kept_entry_index: start_index,
            turn_start_index: None,
            is_split_turn: false,
        };
    }

    let mut accumulated = 0u64;
    let mut cut_index = cut_points[0];
    for i in (start_index..end_index).rev() {
        let entry_tokens: u64 = entry_to_context_messages(&entries[i])
            .iter()
            .map(estimate_tokens)
            .sum();
        if entry_tokens == 0 {
            continue;
        }
        accumulated += entry_tokens;
        if accumulated >= keep_recent_tokens {
            cut_index = cut_points
                .iter()
                .copied()
                .find(|&cand| cand >= i)
                .unwrap_or_else(|| *cut_points.last().unwrap_or(&i));
            break;
        }
    }

    while cut_index > start_index {
        let prev = &entries[cut_index - 1];
        if matches!(prev.payload, EntryPayload::Compaction { .. })
            || !entry_to_context_messages(prev).is_empty()
        {
            break;
        }
        cut_index -= 1;
    }

    let starts_turn = is_turn_start_entry(&entries[cut_index]);
    let turn_start_index = if starts_turn {
        None
    } else {
        (start_index..=cut_index)
            .rev()
            .find(|&i| is_turn_start_entry(&entries[i]))
    };

    CutPointResult {
        first_kept_entry_index: cut_index,
        turn_start_index,
        is_split_turn: !starts_turn && turn_start_index.is_some(),
    }
}

// ============================================================================
// BỘ MÃ HÓA/GIẢI MÃ JSONL V3 (NỘI BỘ CHO BƯỚC 3)
// ============================================================================

fn json_str<'a>(obj: &'a BTreeMap<String, JsonValue>, key: &str) -> &'a str {
    obj.get(key).and_then(JsonValue::as_str).unwrap_or("")
}

fn json_u64(obj: &BTreeMap<String, JsonValue>, key: &str) -> u64 {
    obj.get(key).and_then(JsonValue::as_i64).unwrap_or(0) as u64
}

fn put_str(obj: &mut BTreeMap<String, JsonValue>, key: &str, val: impl Into<String>) {
    obj.insert(key.to_string(), JsonValue::Str(val.into()));
}

fn encode_header(h: &SessionHeader) -> JsonValue {
    let mut obj = BTreeMap::new();
    put_str(&mut obj, "type", "session");
    obj.insert("version".to_string(), JsonValue::Int(i64::from(h.version)));
    put_str(&mut obj, "id", &h.id);
    put_str(&mut obj, "timestamp", &h.timestamp);
    put_str(&mut obj, "cwd", &h.cwd);
    if let Some(p) = &h.parent_session {
        put_str(&mut obj, "parentSession", p);
    }
    JsonValue::Object(obj)
}

fn encode_blocks(blocks: &[ContentBlock]) -> JsonValue {
    JsonValue::Array(
        blocks
            .iter()
            .map(|b| {
                let mut m = BTreeMap::new();
                match b {
                    ContentBlock::Text {
                        text,
                        text_signature,
                    } => {
                        m.insert("type".to_string(), JsonValue::Str("text".to_string()));
                        m.insert("text".to_string(), JsonValue::Str(text.clone()));
                        if let Some(sig) = text_signature {
                            m.insert("textSignature".to_string(), JsonValue::Str(sig.clone()));
                        }
                    }
                    ContentBlock::Thinking {
                        thinking,
                        thinking_signature,
                        redacted,
                    } => {
                        m.insert("type".to_string(), JsonValue::Str("thinking".to_string()));
                        m.insert("thinking".to_string(), JsonValue::Str(thinking.clone()));
                        if let Some(sig) = thinking_signature {
                            m.insert("thinkingSignature".to_string(), JsonValue::Str(sig.clone()));
                        }
                        if *redacted {
                            m.insert("redacted".to_string(), JsonValue::Bool(true));
                        }
                    }
                    ContentBlock::Image { data, mime_type } => {
                        m.insert("type".to_string(), JsonValue::Str("image".to_string()));
                        m.insert("data".to_string(), JsonValue::Str(data.clone()));
                        m.insert("mimeType".to_string(), JsonValue::Str(mime_type.clone()));
                    }
                    ContentBlock::ToolCall {
                        id,
                        name,
                        args_json,
                        thought_signature,
                    } => {
                        m.insert("type".to_string(), JsonValue::Str("toolCall".to_string()));
                        m.insert("id".to_string(), JsonValue::Str(id.clone()));
                        m.insert("name".to_string(), JsonValue::Str(name.clone()));
                        m.insert("arguments".to_string(), JsonValue::Str(args_json.clone()));
                        if let Some(sig) = thought_signature {
                            m.insert("thoughtSignature".to_string(), JsonValue::Str(sig.clone()));
                        }
                    }
                }
                JsonValue::Object(m)
            })
            .collect(),
    )
}

fn encode_usage(u: Usage) -> JsonValue {
    let mut m = BTreeMap::new();
    m.insert("input".to_string(), JsonValue::Int(u.input as i64));
    m.insert("output".to_string(), JsonValue::Int(u.output as i64));
    m.insert("cacheRead".to_string(), JsonValue::Int(u.cache_read as i64));
    m.insert(
        "cacheWrite".to_string(),
        JsonValue::Int(u.cache_write as i64),
    );
    JsonValue::Object(m)
}

fn encode_file_ops(ops: &FileOps) -> JsonValue {
    let (read_files, modified_files) = ops.compute_lists();
    let mut m = BTreeMap::new();
    m.insert(
        "readFiles".to_string(),
        JsonValue::Array(read_files.into_iter().map(JsonValue::Str).collect()),
    );
    m.insert(
        "modifiedFiles".to_string(),
        JsonValue::Array(modified_files.into_iter().map(JsonValue::Str).collect()),
    );
    JsonValue::Object(m)
}

fn encode_agent_message(msg: &AgentMessage) -> JsonValue {
    let mut m = BTreeMap::new();
    match msg {
        AgentMessage::Llm(Message::System(s)) => {
            m.insert("role".to_string(), JsonValue::Str("system".to_string()));
            m.insert("content".to_string(), JsonValue::Str(s.content.clone()));
            m.insert("timestamp".to_string(), JsonValue::Int(s.timestamp as i64));
        }
        AgentMessage::Llm(Message::User(u)) => {
            m.insert("role".to_string(), JsonValue::Str("user".to_string()));
            m.insert("content".to_string(), encode_blocks(&u.content));
            m.insert("timestamp".to_string(), JsonValue::Int(u.timestamp as i64));
        }
        AgentMessage::Llm(Message::Assistant(a)) => {
            m.insert("role".to_string(), JsonValue::Str("assistant".to_string()));
            m.insert("content".to_string(), encode_blocks(&a.content));
            m.insert(
                "provider".to_string(),
                JsonValue::Str(a.model.provider.clone()),
            );
            m.insert("api".to_string(), JsonValue::Str(a.model.api.clone()));
            m.insert("model".to_string(), JsonValue::Str(a.model.id.clone()));
            let stop = match a.stop_reason {
                StopReason::Stop => "stop",
                StopReason::Length => "length",
                StopReason::ToolUse => "toolUse",
                StopReason::Error => "error",
                StopReason::Aborted => "aborted",
            };
            m.insert("stopReason".to_string(), JsonValue::Str(stop.to_string()));
            m.insert("usage".to_string(), encode_usage(a.usage));
            if let Some(err) = &a.error_message {
                m.insert("errorMessage".to_string(), JsonValue::Str(err.clone()));
            }
            m.insert("timestamp".to_string(), JsonValue::Int(a.timestamp as i64));
        }
        AgentMessage::Llm(Message::ToolResult(tr)) => {
            m.insert("role".to_string(), JsonValue::Str("toolResult".to_string()));
            m.insert(
                "toolCallId".to_string(),
                JsonValue::Str(tr.tool_call_id.clone()),
            );
            m.insert("toolName".to_string(), JsonValue::Str(tr.tool_name.clone()));
            m.insert("content".to_string(), encode_blocks(&tr.content));
            m.insert("isError".to_string(), JsonValue::Bool(tr.is_error));
            m.insert("timestamp".to_string(), JsonValue::Int(tr.timestamp as i64));
        }
        AgentMessage::Custom {
            custom_type,
            content,
            display,
            timestamp,
        } => {
            m.insert("role".to_string(), JsonValue::Str("custom".to_string()));
            m.insert(
                "customType".to_string(),
                JsonValue::Str(custom_type.clone()),
            );
            m.insert("content".to_string(), encode_blocks(content));
            m.insert("display".to_string(), JsonValue::Bool(*display));
            m.insert("timestamp".to_string(), JsonValue::Int(*timestamp as i64));
        }
        AgentMessage::BranchSummary {
            summary,
            from_id,
            timestamp,
        } => {
            m.insert(
                "role".to_string(),
                JsonValue::Str("branchSummary".to_string()),
            );
            m.insert("summary".to_string(), JsonValue::Str(summary.clone()));
            m.insert("fromId".to_string(), JsonValue::Str(from_id.clone()));
            m.insert("timestamp".to_string(), JsonValue::Int(*timestamp as i64));
        }
        AgentMessage::CompactionSummary {
            summary,
            tokens_before,
            timestamp,
        } => {
            m.insert(
                "role".to_string(),
                JsonValue::Str("compactionSummary".to_string()),
            );
            m.insert("summary".to_string(), JsonValue::Str(summary.clone()));
            m.insert(
                "tokensBefore".to_string(),
                JsonValue::Int(*tokens_before as i64),
            );
            m.insert("timestamp".to_string(), JsonValue::Int(*timestamp as i64));
        }
        AgentMessage::BashExecution {
            command,
            output,
            exit_code,
            exclude_from_context,
            timestamp,
        } => {
            m.insert(
                "role".to_string(),
                JsonValue::Str("bashExecution".to_string()),
            );
            m.insert("command".to_string(), JsonValue::Str(command.clone()));
            m.insert("output".to_string(), JsonValue::Str(output.clone()));
            m.insert(
                "exitCode".to_string(),
                JsonValue::Int(i64::from(*exit_code)),
            );
            m.insert(
                "excludeFromContext".to_string(),
                JsonValue::Bool(*exclude_from_context),
            );
            m.insert("timestamp".to_string(), JsonValue::Int(*timestamp as i64));
        }
    }
    JsonValue::Object(m)
}

fn encode_entry(entry: &SessionEntry) -> JsonValue {
    let mut obj = BTreeMap::new();
    obj.insert("id".to_string(), JsonValue::Str(entry.id.0.clone()));
    obj.insert(
        "parentId".to_string(),
        match &entry.parent_id {
            Some(pid) => JsonValue::Str(pid.0.clone()),
            None => JsonValue::Null,
        },
    );
    obj.insert(
        "timestamp".to_string(),
        JsonValue::Str(entry.timestamp.clone()),
    );
    match &entry.payload {
        EntryPayload::Message(msg) => {
            obj.insert("type".to_string(), JsonValue::Str("message".to_string()));
            obj.insert("message".to_string(), encode_agent_message(msg));
        }
        EntryPayload::ThinkingLevelChange(lvl) => {
            obj.insert(
                "type".to_string(),
                JsonValue::Str("thinking_level_change".to_string()),
            );
            obj.insert("thinkingLevel".to_string(), JsonValue::Str(lvl.clone()));
        }
        EntryPayload::ModelChange { provider, model_id } => {
            obj.insert(
                "type".to_string(),
                JsonValue::Str("model_change".to_string()),
            );
            obj.insert("provider".to_string(), JsonValue::Str(provider.clone()));
            obj.insert("modelId".to_string(), JsonValue::Str(model_id.clone()));
        }
        EntryPayload::UsageRecord {
            provider,
            model_id,
            usage,
        } => {
            obj.insert("type".to_string(), JsonValue::Str("usage".to_string()));
            obj.insert("provider".to_string(), JsonValue::Str(provider.clone()));
            obj.insert("model".to_string(), JsonValue::Str(model_id.clone()));
            obj.insert("usage".to_string(), encode_usage(*usage));
        }
        EntryPayload::Compaction {
            summary,
            first_kept_entry_id,
            tokens_before,
            file_ops,
            ..
        } => {
            obj.insert("type".to_string(), JsonValue::Str("compaction".to_string()));
            obj.insert("summary".to_string(), JsonValue::Str(summary.clone()));
            obj.insert(
                "firstKeptEntryId".to_string(),
                JsonValue::Str(first_kept_entry_id.0.clone()),
            );
            obj.insert(
                "tokensBefore".to_string(),
                JsonValue::Int(*tokens_before as i64),
            );
            obj.insert("details".to_string(), encode_file_ops(file_ops));
        }
        EntryPayload::BranchSummary {
            from_id,
            summary,
            file_ops,
        } => {
            obj.insert(
                "type".to_string(),
                JsonValue::Str("branch_summary".to_string()),
            );
            obj.insert("fromId".to_string(), JsonValue::Str(from_id.0.clone()));
            obj.insert("summary".to_string(), JsonValue::Str(summary.clone()));
            obj.insert("details".to_string(), encode_file_ops(file_ops));
        }
        EntryPayload::Custom { custom_type, data } => {
            obj.insert("type".to_string(), JsonValue::Str("custom".to_string()));
            obj.insert(
                "customType".to_string(),
                JsonValue::Str(custom_type.clone()),
            );
            obj.insert("data".to_string(), JsonValue::Str(data.clone()));
        }
        EntryPayload::CustomMessage {
            custom_type,
            content,
            display,
        } => {
            obj.insert(
                "type".to_string(),
                JsonValue::Str("custom_message".to_string()),
            );
            obj.insert(
                "customType".to_string(),
                JsonValue::Str(custom_type.clone()),
            );
            obj.insert("content".to_string(), JsonValue::Str(content.clone()));
            obj.insert("display".to_string(), JsonValue::Bool(*display));
        }
        EntryPayload::ContextEdit {
            target_id,
            replacement,
        } => {
            obj.insert(
                "type".to_string(),
                JsonValue::Str("context_edit".to_string()),
            );
            obj.insert("targetId".to_string(), JsonValue::Str(target_id.0.clone()));
            let rep_val = match replacement {
                ContextReplacement::Omit => JsonValue::Null,
                ContextReplacement::ReplaceText(t) => {
                    let mut rm = BTreeMap::new();
                    rm.insert("content".to_string(), JsonValue::Str(t.clone()));
                    JsonValue::Object(rm)
                }
                ContextReplacement::ReplaceBlocks(blocks) => {
                    let mut rm = BTreeMap::new();
                    rm.insert("content".to_string(), encode_blocks(blocks));
                    JsonValue::Object(rm)
                }
            };
            obj.insert("replacement".to_string(), rep_val);
        }
        EntryPayload::Label { target_id, label } => {
            obj.insert("type".to_string(), JsonValue::Str("label".to_string()));
            obj.insert("targetId".to_string(), JsonValue::Str(target_id.0.clone()));
            obj.insert(
                "label".to_string(),
                match label {
                    Some(l) => JsonValue::Str(l.clone()),
                    None => JsonValue::Null,
                },
            );
        }
        EntryPayload::SessionInfo { name } => {
            obj.insert(
                "type".to_string(),
                JsonValue::Str("session_info".to_string()),
            );
            obj.insert(
                "name".to_string(),
                match name {
                    Some(n) => JsonValue::Str(n.clone()),
                    None => JsonValue::Null,
                },
            );
        }
    }
    JsonValue::Object(obj)
}

fn decode_blocks(val: &JsonValue) -> Vec<ContentBlock> {
    if let Some(s) = val.as_str() {
        return vec![ContentBlock::text(s)];
    }
    let Some(arr) = val.as_array() else {
        return Vec::new();
    };
    arr.iter()
        .filter_map(|item| match item.get("type").and_then(JsonValue::as_str) {
            Some("text") => Some(ContentBlock::Text {
                text: item
                    .get("text")
                    .and_then(JsonValue::as_str)
                    .unwrap_or("")
                    .to_string(),
                text_signature: item
                    .get("textSignature")
                    .and_then(JsonValue::as_str)
                    .map(str::to_string),
            }),
            Some("thinking") => Some(ContentBlock::Thinking {
                thinking: item
                    .get("thinking")
                    .and_then(JsonValue::as_str)
                    .unwrap_or("")
                    .to_string(),
                thinking_signature: item
                    .get("thinkingSignature")
                    .and_then(JsonValue::as_str)
                    .map(str::to_string),
                redacted: item
                    .get("redacted")
                    .and_then(JsonValue::as_bool)
                    .unwrap_or(false),
            }),
            Some("image") => Some(ContentBlock::Image {
                data: item
                    .get("data")
                    .and_then(JsonValue::as_str)
                    .unwrap_or("")
                    .to_string(),
                mime_type: item
                    .get("mimeType")
                    .and_then(JsonValue::as_str)
                    .unwrap_or("image/png")
                    .to_string(),
            }),
            Some("toolCall") => Some(ContentBlock::ToolCall {
                id: item
                    .get("id")
                    .and_then(JsonValue::as_str)
                    .unwrap_or("")
                    .to_string(),
                name: item
                    .get("name")
                    .and_then(JsonValue::as_str)
                    .unwrap_or("")
                    .to_string(),
                args_json: item
                    .get("arguments")
                    .and_then(JsonValue::as_str)
                    .unwrap_or("{}")
                    .to_string(),
                thought_signature: item
                    .get("thoughtSignature")
                    .and_then(JsonValue::as_str)
                    .map(str::to_string),
            }),
            _ => None,
        })
        .collect()
}

fn decode_usage(val: Option<&JsonValue>) -> Usage {
    let Some(obj) = val.and_then(JsonValue::as_object) else {
        return Usage::ZERO;
    };
    Usage {
        input: obj.get("input").and_then(JsonValue::as_i64).unwrap_or(0) as u64,
        output: obj.get("output").and_then(JsonValue::as_i64).unwrap_or(0) as u64,
        cache_read: obj
            .get("cacheRead")
            .and_then(JsonValue::as_i64)
            .unwrap_or(0) as u64,
        cache_write: obj
            .get("cacheWrite")
            .and_then(JsonValue::as_i64)
            .unwrap_or(0) as u64,
    }
}

fn decode_file_ops(val: Option<&JsonValue>) -> FileOps {
    let mut ops = FileOps::empty();
    let Some(obj) = val.and_then(JsonValue::as_object) else {
        return ops;
    };
    if let Some(arr) = obj.get("readFiles").and_then(JsonValue::as_array) {
        for v in arr {
            if let Some(s) = v.as_str() {
                ops.read.insert(s.to_string());
            }
        }
    }
    if let Some(arr) = obj.get("modifiedFiles").and_then(JsonValue::as_array) {
        for v in arr {
            if let Some(s) = v.as_str() {
                ops.edited.insert(s.to_string());
            }
        }
    }
    ops
}

fn decode_agent_message(val: &JsonValue, version: u32) -> Result<AgentMessage, SessionError> {
    let obj = val
        .as_object()
        .ok_or_else(|| SessionError::InvalidJsonl("message phải là object".to_string()))?;
    let mut role = obj
        .get("role")
        .and_then(JsonValue::as_str)
        .unwrap_or("user");
    if version < 3 && role == "hookMessage" {
        role = "custom";
    }
    let ts = json_u64(obj, "timestamp");
    let content_val = obj.get("content").unwrap_or(&JsonValue::Null);
    match role {
        "system" => Ok(AgentMessage::Llm(Message::System(SystemMessage {
            content: content_val.as_str().unwrap_or("").to_string(),
            sections: BTreeMap::new(),
            tools_added: Vec::new(),
            tools_removed: Vec::new(),
            timestamp: ts,
        }))),
        "user" => Ok(AgentMessage::Llm(Message::User(UserMessage {
            content: decode_blocks(content_val),
            timestamp: ts,
        }))),
        "assistant" => {
            let stop_reason = match obj.get("stopReason").and_then(JsonValue::as_str) {
                Some("length") => StopReason::Length,
                Some("toolUse") => StopReason::ToolUse,
                Some("error") => StopReason::Error,
                Some("aborted") => StopReason::Aborted,
                _ => StopReason::Stop,
            };
            Ok(AgentMessage::Llm(Message::Assistant(AssistantMessage {
                content: decode_blocks(content_val),
                model: ModelRef {
                    provider: json_str(obj, "provider").to_string(),
                    api: json_str(obj, "api").to_string(),
                    id: json_str(obj, "model").to_string(),
                },
                stop_reason,
                usage: decode_usage(obj.get("usage")),
                error_message: obj
                    .get("errorMessage")
                    .and_then(JsonValue::as_str)
                    .map(str::to_string),
                timestamp: ts,
            })))
        }
        "toolResult" => Ok(AgentMessage::Llm(Message::ToolResult(ToolResultMessage {
            tool_call_id: json_str(obj, "toolCallId").to_string(),
            tool_name: json_str(obj, "toolName").to_string(),
            content: decode_blocks(content_val),
            is_error: obj
                .get("isError")
                .and_then(JsonValue::as_bool)
                .unwrap_or(false),
            timestamp: ts,
        }))),
        "custom" => Ok(AgentMessage::Custom {
            custom_type: obj
                .get("customType")
                .and_then(JsonValue::as_str)
                .unwrap_or("custom")
                .to_string(),
            content: decode_blocks(content_val),
            display: obj
                .get("display")
                .and_then(JsonValue::as_bool)
                .unwrap_or(true),
            timestamp: ts,
        }),
        "branchSummary" => Ok(AgentMessage::BranchSummary {
            summary: json_str(obj, "summary").to_string(),
            from_id: json_str(obj, "fromId").to_string(),
            timestamp: ts,
        }),
        "compactionSummary" => Ok(AgentMessage::CompactionSummary {
            summary: json_str(obj, "summary").to_string(),
            tokens_before: json_u64(obj, "tokensBefore"),
            timestamp: ts,
        }),
        "bashExecution" => Ok(AgentMessage::BashExecution {
            command: json_str(obj, "command").to_string(),
            output: json_str(obj, "output").to_string(),
            exit_code: obj.get("exitCode").and_then(JsonValue::as_i64).unwrap_or(0) as i32,
            exclude_from_context: obj
                .get("excludeFromContext")
                .and_then(JsonValue::as_bool)
                .unwrap_or(false),
            timestamp: ts,
        }),
        other => Err(SessionError::InvalidJsonl(format!(
            "vai trò message không hỗ trợ `{other}`"
        ))),
    }
}

fn decode_entry_payload(
    obj: &BTreeMap<String, JsonValue>,
    version: u32,
    v1_ids: &[EntryId],
) -> Result<EntryPayload, SessionError> {
    let kind = obj
        .get("type")
        .and_then(JsonValue::as_str)
        .ok_or_else(|| SessionError::InvalidJsonl("thiếu entry.type".to_string()))?;
    match kind {
        "message" => {
            let msg_val = obj
                .get("message")
                .ok_or_else(|| SessionError::InvalidJsonl("thiếu message".to_string()))?;
            Ok(EntryPayload::Message(decode_agent_message(
                msg_val, version,
            )?))
        }
        "thinking_level_change" => Ok(EntryPayload::ThinkingLevelChange(
            obj.get("thinkingLevel")
                .and_then(JsonValue::as_str)
                .unwrap_or("off")
                .to_string(),
        )),
        "model_change" => Ok(EntryPayload::ModelChange {
            provider: json_str(obj, "provider").to_string(),
            model_id: json_str(obj, "modelId").to_string(),
        }),
        "usage" => Ok(EntryPayload::UsageRecord {
            provider: json_str(obj, "provider").to_string(),
            model_id: json_str(obj, "model").to_string(),
            usage: decode_usage(obj.get("usage")),
        }),
        "compaction" => {
            let first_kept = if version < 2
                && let Some(idx) = obj.get("firstKeptEntryIndex").and_then(JsonValue::as_i64)
            {
                let pos = (idx.max(1) as usize).saturating_sub(1);
                v1_ids
                    .get(pos)
                    .cloned()
                    .unwrap_or_else(|| EntryId("v1_0001".to_string()))
            } else {
                EntryId(json_str(obj, "firstKeptEntryId").to_string())
            };
            Ok(EntryPayload::Compaction {
                summary: json_str(obj, "summary").to_string(),
                first_kept_entry_id: first_kept,
                tokens_before: json_u64(obj, "tokensBefore"),
                file_ops: decode_file_ops(obj.get("details")),
                system_snapshot: None,
            })
        }
        "branch_summary" => Ok(EntryPayload::BranchSummary {
            from_id: EntryId(json_str(obj, "fromId").to_string()),
            summary: json_str(obj, "summary").to_string(),
            file_ops: decode_file_ops(obj.get("details")),
        }),
        "custom" => Ok(EntryPayload::Custom {
            custom_type: json_str(obj, "customType").to_string(),
            data: json_str(obj, "data").to_string(),
        }),
        "custom_message" => Ok(EntryPayload::CustomMessage {
            custom_type: json_str(obj, "customType").to_string(),
            content: json_str(obj, "content").to_string(),
            display: obj
                .get("display")
                .and_then(JsonValue::as_bool)
                .unwrap_or(true),
        }),
        "context_edit" => {
            let target_id = EntryId(json_str(obj, "targetId").to_string());
            let replacement = match obj.get("replacement") {
                Some(JsonValue::Null) | None => ContextReplacement::Omit,
                Some(JsonValue::Object(rm)) => match rm.get("content") {
                    Some(JsonValue::Str(t)) => ContextReplacement::ReplaceText(t.clone()),
                    Some(v) => ContextReplacement::ReplaceBlocks(decode_blocks(v)),
                    None => ContextReplacement::Omit,
                },
                _ => ContextReplacement::Omit,
            };
            Ok(EntryPayload::ContextEdit {
                target_id,
                replacement,
            })
        }
        "label" => Ok(EntryPayload::Label {
            target_id: EntryId(json_str(obj, "targetId").to_string()),
            label: obj
                .get("label")
                .and_then(JsonValue::as_str)
                .map(str::to_string),
        }),
        "session_info" => Ok(EntryPayload::SessionInfo {
            name: obj
                .get("name")
                .and_then(JsonValue::as_str)
                .map(str::to_string),
        }),
        other => Err(SessionError::InvalidJsonl(format!(
            "loại entry không hỗ trợ `{other}`"
        ))),
    }
}

// ============================================================================
// BƯỚC 4: HỆ THỐNG 4 CÔNG CỤ TỐI GIẢN, SYSTEM PROMPT & ĐƯỜNG ỐNG CONTROLFLOW
// ============================================================================

/// Danh sách chính xác 4 công cụ cốt lõi mặc định của Pi (`createCodingTools`).
pub const CORE_TOOL_NAMES: [&str; 4] = ["read", "write", "edit", "bash"];

/// Ngưỡng dòng mặc định khi cắt đầu/đuôi kết xuất công cụ (`DEFAULT_MAX_LINES = 2000`).
pub const DEFAULT_MAX_LINES: usize = 2000;

/// Ngưỡng byte mặc định khi cắt đầu/đuôi kết xuất công cụ (`DEFAULT_MAX_BYTES = 50KB`).
pub const DEFAULT_MAX_BYTES: usize = 50 * 1024;

/// Nguyên nhân làm kết xuất bị cắt bớt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TruncationCause {
    /// Vượt giới hạn số dòng.
    Lines,
    /// Vượt giới hạn số byte UTF-8.
    Bytes,
}

/// Kết quả cắt đầu hoặc cắt đuôi kết xuất công cụ (`TruncationResult`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TruncationResult {
    /// Nội dung sau khi cắt.
    pub content: String,
    /// Có bị cắt bớt hay không.
    pub truncated: bool,
    /// Giới hạn nào bị chạm trước.
    pub truncated_by: Option<TruncationCause>,
    /// Tổng số dòng gốc.
    pub total_lines: usize,
    /// Tổng số byte gốc.
    pub total_bytes: usize,
    /// Số dòng hoàn chỉnh trong đầu ra.
    pub output_lines: usize,
    /// Số byte trong đầu ra.
    pub output_bytes: usize,
    /// Cờ báo riêng khi dòng đầu tiên đã vượt quá `max_bytes`.
    pub first_line_exceeds_limit: bool,
}

fn split_lines_for_counting(content: &str) -> Vec<&str> {
    if content.is_empty() {
        return Vec::new();
    }
    let mut lines: Vec<&str> = content.split('\n').collect();
    if content.ends_with('\n') {
        lines.pop();
    }
    lines
}

/// Cắt phần đầu nội dung (`truncateHead`): không bao giờ trả về dòng bị cắt dở giữa chừng.
pub fn truncate_head(content: &str, max_lines: usize, max_bytes: usize) -> TruncationResult {
    let total_bytes = content.len();
    let lines = split_lines_for_counting(content);
    let total_lines = lines.len();
    if total_lines <= max_lines && total_bytes <= max_bytes {
        return TruncationResult {
            content: content.to_string(),
            truncated: false,
            truncated_by: None,
            total_lines,
            total_bytes,
            output_lines: total_lines,
            output_bytes: total_bytes,
            first_line_exceeds_limit: false,
        };
    }

    if let Some(first) = lines.first()
        && first.len() > max_bytes
    {
        return TruncationResult {
            content: String::new(),
            truncated: true,
            truncated_by: Some(TruncationCause::Bytes),
            total_lines,
            total_bytes,
            output_lines: 0,
            output_bytes: 0,
            first_line_exceeds_limit: true,
        };
    }

    let mut kept = Vec::new();
    let mut used_bytes = 0usize;
    let mut truncated_by = TruncationCause::Lines;

    for (idx, line) in lines.iter().enumerate() {
        if idx >= max_lines {
            truncated_by = TruncationCause::Lines;
            break;
        }
        let add_bytes = line.len() + usize::from(idx > 0);
        if used_bytes + add_bytes > max_bytes {
            truncated_by = TruncationCause::Bytes;
            break;
        }
        kept.push(*line);
        used_bytes += add_bytes;
    }

    let out = kept.join("\n");
    let out_bytes = out.len();
    TruncationResult {
        content: out,
        truncated: true,
        truncated_by: Some(truncated_by),
        total_lines,
        total_bytes,
        output_lines: kept.len(),
        output_bytes: out_bytes,
        first_line_exceeds_limit: false,
    }
}

/// Cắt phần đuôi nội dung (`truncateTail`): giữ lại các dòng cuối mới nhất của `bash`.
pub fn truncate_tail(content: &str, max_lines: usize, max_bytes: usize) -> TruncationResult {
    let total_bytes = content.len();
    let lines = split_lines_for_counting(content);
    let total_lines = lines.len();
    if total_lines <= max_lines && total_bytes <= max_bytes {
        return TruncationResult {
            content: content.to_string(),
            truncated: false,
            truncated_by: None,
            total_lines,
            total_bytes,
            output_lines: total_lines,
            output_bytes: total_bytes,
            first_line_exceeds_limit: false,
        };
    }

    let mut kept = Vec::new();
    let mut used_bytes = 0usize;
    let mut truncated_by = TruncationCause::Lines;

    for line in lines.iter().rev() {
        if kept.len() >= max_lines {
            truncated_by = TruncationCause::Lines;
            break;
        }
        let add_bytes = line.len() + usize::from(!kept.is_empty());
        if used_bytes + add_bytes > max_bytes {
            truncated_by = TruncationCause::Bytes;
            break;
        }
        kept.push(*line);
        used_bytes += add_bytes;
    }
    kept.reverse();

    let out = kept.join("\n");
    let out_bytes = out.len();
    TruncationResult {
        content: out,
        truncated: true,
        truncated_by: Some(truncated_by),
        total_lines,
        total_bytes,
        output_lines: kept.len(),
        output_bytes: out_bytes,
        first_line_exceeds_limit: false,
    }
}

/// Kết quả thực thi lệnh shell qua trait `ToolOps`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BashExecOutput {
    /// Mã thoát tiến trình.
    pub exit_code: i32,
    /// Dữ liệu gộp stdout/stderr.
    pub output: String,
    /// Có bị hết giờ giả lập không.
    pub timed_out: bool,
}

/// Lỗi phát sinh từ 4 công cụ lõi hoặc tầng `ToolOps`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToolOpError {
    /// Không tìm thấy tệp trong VFS.
    FileNotFound(String),
    /// Nội dung tệp không phải UTF-8 hợp lệ.
    InvalidUtf8(String),
    /// Tham số JSON công cụ sai cấu trúc.
    InvalidArgs(String),
    /// Tên công cụ nằm ngoài bộ 4 công cụ lõi.
    UnknownTool(String),
    /// `oldText` rỗng.
    EmptyOldText {
        /// Đường dẫn tệp.
        path: String,
        /// Chỉ số phép sửa trong mảng `edits`.
        edit_index: usize,
    },
    /// Không tìm thấy đoạn khớp chính xác hoặc mờ.
    TextNotFound {
        /// Đường dẫn tệp.
        path: String,
        /// Chỉ số phép sửa.
        edit_index: usize,
    },
    /// Đoạn khớp xuất hiện nhiều hơn 1 lần (mơ hồ).
    DuplicateOccurrence {
        /// Đường dẫn tệp.
        path: String,
        /// Chỉ số phép sửa.
        edit_index: usize,
        /// Số lần xuất hiện.
        occurrences: usize,
    },
    /// Hai phép sửa trong cùng một lệnh `edit` chồng lấn lên nhau.
    OverlappingEdits {
        /// Đường dẫn tệp.
        path: String,
        /// Chỉ số phép sửa đứng trước.
        first_index: usize,
        /// Chỉ số phép sửa bị chồng lên.
        second_index: usize,
    },
    /// Bản thay thế tạo nội dung giống hệt bản gốc.
    NoChange(String),
    /// Lỗi thực thi lệnh shell giả lập.
    CommandFailed(String),
}

impl fmt::Display for ToolOpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FileNotFound(p) => write!(f, "không tìm thấy tệp `{p}`"),
            Self::InvalidUtf8(p) => write!(f, "tệp `{p}` không phải UTF-8 hợp lệ"),
            Self::InvalidArgs(msg) => write!(f, "tham số không hợp lệ: {msg}"),
            Self::UnknownTool(name) => write!(f, "công cụ `{name}` không nằm trong lõi 4 công cụ"),
            Self::EmptyOldText { path, edit_index } => {
                write!(f, "edits[{edit_index}].oldText rỗng trong `{path}`")
            }
            Self::TextNotFound { path, edit_index } => {
                write!(f, "không tìm thấy edits[{edit_index}] trong `{path}`")
            }
            Self::DuplicateOccurrence {
                path,
                edit_index,
                occurrences,
            } => write!(
                f,
                "tìm thấy {occurrences} lần xuất hiện edits[{edit_index}] trong `{path}`"
            ),
            Self::OverlappingEdits {
                path,
                first_index,
                second_index,
            } => write!(
                f,
                "edits[{first_index}] và edits[{second_index}] chồng lấn trong `{path}`"
            ),
            Self::NoChange(path) => write!(f, "không có thay đổi nào được tạo cho `{path}`"),
            Self::CommandFailed(msg) => write!(f, "lệnh bash thất bại: {msg}"),
        }
    }
}

impl std::error::Error for ToolOpError {}

/// Giao ước hoán đổi backend I/O cho 4 công cụ (`ReadOperations`/`WriteOperations`/`EditOperations`/`BashOperations`).
/// Cho phép chạy 100% in-memory trong sách hoặc chuyển sang SSH/VM ở production (`pi-env`).
pub trait ToolOps {
    /// Đọc toàn bộ byte của một tệp.
    fn read_file(&self, path: &str) -> Result<Vec<u8>, ToolOpError>;
    /// Ghi đè hoặc tạo mới tệp.
    fn write_file(&mut self, path: &str, content: &[u8]) -> Result<(), ToolOpError>;
    /// Chạy lệnh shell trong thư mục `cwd` với thời gian chờ tùy chọn.
    fn exec_bash(
        &mut self,
        command: &str,
        cwd: &str,
        timeout_secs: Option<u64>,
    ) -> Result<BashExecOutput, ToolOpError>;
}

/// Vỏ tệp và shell tổng hợp trong bộ nhớ (`BTreeMap`) đảm bảo tính tất định đa nền tảng.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InMemoryFsOps {
    /// Bảng tệp ảo đường dẫn -> byte thô (giữ nguyên BOM và CRLF).
    pub files: BTreeMap<String, Vec<u8>>,
    /// Kịch bản đầu ra `bash` ánh xạ theo chuỗi lệnh.
    pub bash_scripts: BTreeMap<String, BashExecOutput>,
    /// Nhật ký các lệnh `bash` đã gọi.
    pub executed_commands: Vec<(String, String, Option<u64>)>,
}

impl InMemoryFsOps {
    /// Khởi tạo VFS rỗng.
    pub fn new() -> Self {
        Self::default()
    }

    /// Nạp tệp văn bản UTF-8 vào VFS.
    pub fn insert_text(&mut self, path: impl Into<String>, content: impl AsRef<str>) {
        self.files.insert(
            normalize_vfs_path(&path.into()),
            content.as_ref().as_bytes().to_vec(),
        );
    }

    /// Đăng ký đầu ra cho một lệnh `bash` giả lập.
    pub fn register_bash(
        &mut self,
        command: impl Into<String>,
        exit_code: i32,
        output: impl Into<String>,
    ) {
        self.bash_scripts.insert(
            command.into(),
            BashExecOutput {
                exit_code,
                output: output.into(),
                timed_out: false,
            },
        );
    }

    /// Đọc tệp dưới dạng chuỗi UTF-8 để kiểm chứng trong demo và test.
    pub fn read_utf8(&self, path: &str) -> Result<String, ToolOpError> {
        let bytes = self.read_file(path)?;
        String::from_utf8(bytes).map_err(|_| ToolOpError::InvalidUtf8(path.to_string()))
    }
}

fn normalize_vfs_path(path: &str) -> String {
    let trimmed = path.trim().replace('\\', "/");
    trimmed.strip_prefix("./").unwrap_or(&trimmed).to_string()
}

impl ToolOps for InMemoryFsOps {
    fn read_file(&self, path: &str) -> Result<Vec<u8>, ToolOpError> {
        let key = normalize_vfs_path(path);
        self.files
            .get(&key)
            .cloned()
            .ok_or(ToolOpError::FileNotFound(key))
    }

    fn write_file(&mut self, path: &str, content: &[u8]) -> Result<(), ToolOpError> {
        let key = normalize_vfs_path(path);
        self.files.insert(key, content.to_vec());
        Ok(())
    }

    fn exec_bash(
        &mut self,
        command: &str,
        cwd: &str,
        timeout_secs: Option<u64>,
    ) -> Result<BashExecOutput, ToolOpError> {
        self.executed_commands
            .push((command.to_string(), cwd.to_string(), timeout_secs));
        if let Some(res) = self.bash_scripts.get(command) {
            return Ok(res.clone());
        }
        Ok(BashExecOutput {
            exit_code: 0,
            output: format!("[mock bash @ {cwd}] executed: {command}"),
            timed_out: false,
        })
    }
}

/// Tách dấu UTF-8 BOM (`\u{FEFF}`) ở đầu tệp (`splitBom`).
pub fn split_bom(raw: &str) -> (&str, &str) {
    if let Some(rest) = raw.strip_prefix('\u{FEFF}') {
        ("\u{FEFF}", rest)
    } else {
        ("", raw)
    }
}

/// Quy đổi `\r\n` và `\r` về `\n` để so khớp đồng nhất (`normalizeToLF`).
pub fn normalize_to_lf(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// Chuẩn hóa văn bản cho bước khớp mờ (`normalizeForFuzzyMatch`):
/// xóa khoảng trắng cuối dòng, đưa nháy cong/gạch ngang Unicode/dấu cách đặc biệt về ASCII.
pub fn normalize_for_fuzzy_match(text: &str) -> String {
    let lines_trimmed: Vec<String> = text
        .split('\n')
        .map(|line| line.trim_end_matches([' ', '\t']).to_string())
        .collect();
    let joined = lines_trimmed.join("\n");
    let mut out = String::with_capacity(joined.len());
    for ch in joined.chars() {
        match ch {
            '\u{2018}' | '\u{2019}' | '\u{201A}' | '\u{201B}' => out.push('\''),
            '\u{201C}' | '\u{201D}' | '\u{201E}' | '\u{201F}' => out.push('"'),
            '\u{2010}'..='\u{2015}' | '\u{2212}' => out.push('-'),
            '\u{00A0}' | '\u{2002}'..='\u{200A}' | '\u{202F}' | '\u{205F}' | '\u{3000}' => {
                out.push(' ')
            }
            c => out.push(c),
        }
    }
    out
}

/// Một phép thay thế mục tiêu trong lệnh `edit`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditItem {
    /// Đoạn văn bản gốc cần tìm (duy nhất và không chồng lấn).
    pub old_text: String,
    /// Văn bản thay thế.
    pub new_text: String,
}

/// Một phép thay thế đã định vị theo chỉ số byte trên văn bản chuẩn hóa LF.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextReplacement {
    /// Vị trí bắt đầu tính theo byte trong `base_content`.
    pub match_index: usize,
    /// Độ dài đoạn khớp theo byte.
    pub match_length: usize,
    /// Nội dung thay thế.
    pub new_text: String,
}

/// Kết quả áp dụng `edit` bảo toàn BOM và CRLF.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditApplyOutcome {
    /// Nội dung cuối cùng gồm BOM và kết thúc dòng gốc trên vùng không chạm tới.
    pub final_content: String,
    /// Số dòng đầu tiên thay đổi trong tệp mới (1-indexed).
    pub first_changed_line: Option<usize>,
    /// Diff hiển thị ngắn gọn.
    pub diff: String,
    /// Cờ cho biết có dùng khớp mờ hay không.
    pub used_fuzzy_match: bool,
}

#[derive(Debug, Clone)]
struct FuzzyMatchResult {
    found: bool,
    index: usize,
    match_length: usize,
    used_fuzzy_match: bool,
}

fn fuzzy_find_text(content: &str, old_text: &str) -> FuzzyMatchResult {
    if let Some(idx) = content.find(old_text) {
        return FuzzyMatchResult {
            found: true,
            index: idx,
            match_length: old_text.len(),
            used_fuzzy_match: false,
        };
    }
    let fuzzy_content = normalize_for_fuzzy_match(content);
    let fuzzy_old = normalize_for_fuzzy_match(old_text);
    if let Some(idx) = fuzzy_content.find(&fuzzy_old) {
        return FuzzyMatchResult {
            found: true,
            index: idx,
            match_length: fuzzy_old.len(),
            used_fuzzy_match: true,
        };
    }
    FuzzyMatchResult {
        found: false,
        index: 0,
        match_length: 0,
        used_fuzzy_match: false,
    }
}

fn count_fuzzy_occurrences(base_content: &str, old_text: &str) -> usize {
    let norm_base = normalize_for_fuzzy_match(base_content);
    let norm_old = normalize_for_fuzzy_match(old_text);
    if norm_old.is_empty() {
        return 0;
    }
    norm_base.matches(&norm_old).count()
}

#[derive(Debug, Clone, Copy)]
struct LineSpan {
    start: usize,
    end: usize,
}

fn compute_line_spans(content: &str) -> Vec<LineSpan> {
    let mut spans = Vec::new();
    let mut start = 0usize;
    for (idx, b) in content.bytes().enumerate() {
        if b == b'\n' {
            spans.push(LineSpan {
                start,
                end: idx + 1,
            });
            start = idx + 1;
        }
    }
    if start < content.len() {
        spans.push(LineSpan {
            start,
            end: content.len(),
        });
    }
    spans
}

fn apply_replacements_reverse(
    content: &str,
    reps: &[TextReplacement],
    base_offset: usize,
) -> String {
    let mut out = content.to_string();
    for rep in reps.iter().rev() {
        let local_start = rep.match_index - base_offset;
        let local_end = local_start + rep.match_length;
        out.replace_range(local_start..local_end, &rep.new_text);
    }
    out
}

fn widen_replacements_to_lines(
    original_lf: &str,
    fuzzy_base: &str,
    reps: &[TextReplacement],
) -> Result<Vec<TextReplacement>, ToolOpError> {
    let orig_lines = compute_line_spans(original_lf);
    let base_lines = compute_line_spans(fuzzy_base);
    if orig_lines.len() != base_lines.len() {
        return Err(ToolOpError::InvalidArgs(
            "không thể nới rộng khớp mờ khi số dòng lệch nhau".to_string(),
        ));
    }

    let mut groups: Vec<(usize, usize, Vec<TextReplacement>)> = Vec::new();
    for rep in reps {
        let rep_start = rep.match_index;
        let rep_end = rep.match_index + rep.match_length;
        let start_line = base_lines
            .iter()
            .position(|l| rep_start >= l.start && rep_start < l.end)
            .ok_or_else(|| ToolOpError::InvalidArgs("vị trí khớp vượt biên".to_string()))?;
        let mut end_line = start_line;
        while end_line < base_lines.len() && base_lines[end_line].end < rep_end {
            end_line += 1;
        }
        let end_line_excl = (end_line + 1).min(base_lines.len());
        if let Some(last) = groups.last_mut()
            && start_line < last.1
        {
            last.1 = last.1.max(end_line_excl);
            last.2.push(rep.clone());
        } else {
            groups.push((start_line, end_line_excl, vec![rep.clone()]));
        }
    }

    Ok(groups
        .into_iter()
        .map(|(s_line, e_line, group_reps)| {
            let base_start = base_lines[s_line].start;
            let base_end = base_lines[e_line - 1].end;
            let orig_start = orig_lines[s_line].start;
            let orig_end = orig_lines[e_line - 1].end;
            let slice = &fuzzy_base[base_start..base_end];
            TextReplacement {
                match_index: orig_start,
                match_length: orig_end - orig_start,
                new_text: apply_replacements_reverse(slice, &group_reps, base_start),
            }
        })
        .collect())
}

fn line_ending_at(content: &str, orig_offset: usize) -> &'static str {
    let rest = &content[orig_offset..];
    if let Some(lf) = rest.find('\n') {
        return if lf > 0 && rest.as_bytes()[lf - 1] == b'\r' {
            "\r\n"
        } else {
            "\n"
        };
    }
    if let Some(lf) = content[..orig_offset].rfind('\n') {
        return if lf > 0 && content.as_bytes()[lf - 1] == b'\r' {
            "\r\n"
        } else {
            "\n"
        };
    }
    if content.contains('\r') { "\r" } else { "\n" }
}

/// Áp dụng các phép thay thế khớp trên `normalize_to_lf(original)` vào thẳng `original`
/// để mọi dòng không chạm tới giữ nguyên byte kết thúc dòng gốc (CRLF / LF / CR).
pub fn apply_replacements_to_original(
    original_content: &str,
    replacements: &[TextReplacement],
) -> String {
    let orig_bytes = original_content.as_bytes();
    let mut orig_pos = 0usize;
    let mut norm_pos = 0usize;

    let mut to_original = |target_norm: usize| -> usize {
        while norm_pos < target_norm && orig_pos < orig_bytes.len() {
            if orig_pos + 1 < orig_bytes.len()
                && orig_bytes[orig_pos] == b'\r'
                && orig_bytes[orig_pos + 1] == b'\n'
            {
                orig_pos += 2;
            } else {
                orig_pos += 1;
            }
            norm_pos += 1;
        }
        orig_pos
    };

    let mut out = String::with_capacity(original_content.len());
    let mut cursor = 0usize;
    for rep in replacements {
        let start = to_original(rep.match_index);
        let unchanged = &original_content[cursor..start];
        if out.ends_with('\r') && unchanged.starts_with('\n') {
            out.push('\n');
        }
        out.push_str(unchanged);

        let ending = line_ending_at(original_content, start);
        let formatted_new = if ending == "\n" {
            rep.new_text.clone()
        } else {
            rep.new_text.replace('\n', ending)
        };
        if out.ends_with('\r') && formatted_new.starts_with('\n') {
            out.push('\n');
        }
        out.push_str(&formatted_new);

        cursor = to_original(rep.match_index + rep.match_length);
    }
    let tail = &original_content[cursor..];
    if out.ends_with('\r') && tail.starts_with('\n') {
        out.push('\n');
    }
    out.push_str(tail);
    out
}

fn generate_simple_diff(old_lf: &str, new_lf: &str) -> (String, Option<usize>) {
    let old_lines: Vec<&str> = old_lf.split('\n').collect();
    let new_lines: Vec<&str> = new_lf.split('\n').collect();
    let max_len = old_lines.len().max(new_lines.len());
    let mut out = Vec::new();
    let mut first_changed = None;
    for i in 0..max_len {
        let o = old_lines.get(i).copied();
        let n = new_lines.get(i).copied();
        if o != n {
            if first_changed.is_none() {
                first_changed = Some(i + 1);
            }
            if let Some(ol) = o {
                out.push(format!("-{} {ol}", i + 1));
            }
            if let Some(nl) = n {
                out.push(format!("+{} {nl}", i + 1));
            }
        }
    }
    (out.join("\n"), first_changed)
}

/// Thực hiện nhiều phép sửa không chồng lấn trên tệp gốc (`edit-diff.ts`), bảo toàn BOM và CRLF.
pub fn apply_edits_preserving_bom_and_crlf(
    raw_content: &str,
    edits: &[EditItem],
    path: &str,
) -> Result<EditApplyOutcome, ToolOpError> {
    if edits.is_empty() {
        return Err(ToolOpError::InvalidArgs(
            "mảng `edits` phải có ít nhất một phần tử".to_string(),
        ));
    }

    let (bom, content) = split_bom(raw_content);
    let normalized = normalize_to_lf(content);
    let norm_edits: Vec<EditItem> = edits
        .iter()
        .map(|e| EditItem {
            old_text: normalize_to_lf(&e.old_text),
            new_text: normalize_to_lf(&e.new_text),
        })
        .collect();

    for (i, e) in norm_edits.iter().enumerate() {
        if e.old_text.is_empty() {
            return Err(ToolOpError::EmptyOldText {
                path: path.to_string(),
                edit_index: i,
            });
        }
    }

    let used_fuzzy = norm_edits
        .iter()
        .any(|e| fuzzy_find_text(&normalized, &e.old_text).used_fuzzy_match);
    let base_for_match = if used_fuzzy {
        normalize_for_fuzzy_match(&normalized)
    } else {
        normalized.clone()
    };

    let mut matched: Vec<(usize, TextReplacement)> = Vec::with_capacity(norm_edits.len());
    for (i, e) in norm_edits.iter().enumerate() {
        let found = fuzzy_find_text(&base_for_match, &e.old_text);
        if !found.found {
            return Err(ToolOpError::TextNotFound {
                path: path.to_string(),
                edit_index: i,
            });
        }
        let occ = count_fuzzy_occurrences(&base_for_match, &e.old_text);
        if occ > 1 {
            return Err(ToolOpError::DuplicateOccurrence {
                path: path.to_string(),
                edit_index: i,
                occurrences: occ,
            });
        }
        matched.push((
            i,
            TextReplacement {
                match_index: found.index,
                match_length: found.match_length,
                new_text: e.new_text.clone(),
            },
        ));
    }

    matched.sort_by_key(|(_, rep)| rep.match_index);
    for pair in matched.windows(2) {
        let (idx_a, ref rep_a) = pair[0];
        let (idx_b, ref rep_b) = pair[1];
        if rep_a.match_index + rep_a.match_length > rep_b.match_index {
            return Err(ToolOpError::OverlappingEdits {
                path: path.to_string(),
                first_index: idx_a,
                second_index: idx_b,
            });
        }
    }

    let sorted_reps: Vec<TextReplacement> = matched.into_iter().map(|(_, r)| r).collect();
    let final_reps = if used_fuzzy {
        widen_replacements_to_lines(&normalized, &base_for_match, &sorted_reps)?
    } else {
        sorted_reps
    };

    let new_lf = apply_replacements_reverse(&normalized, &final_reps, 0);
    if new_lf == normalized {
        return Err(ToolOpError::NoChange(path.to_string()));
    }

    let (diff, first_changed_line) = generate_simple_diff(&normalized, &new_lf);
    let body = if content == normalized {
        new_lf
    } else {
        apply_replacements_to_original(content, &final_reps)
    };
    Ok(EditApplyOutcome {
        final_content: format!("{bom}{body}"),
        first_changed_line,
        diff,
        used_fuzzy_match: used_fuzzy,
    })
}

/// Khai báo JSON Schema của đúng 4 công cụ lõi mặc định trong Pi.
pub fn core_tool_declarations() -> Vec<ToolDecl> {
    vec![
        ToolDecl {
            name: "read".to_string(),
            description: "Read file contents with optional offset and limit".to_string(),
            schema_json: r#"{"properties":{"limit":{"type":"integer"},"offset":{"type":"integer"},"path":{"type":"string"}},"required":["path"],"type":"object"}"#.to_string(),
        },
        ToolDecl {
            name: "write".to_string(),
            description: "Create or overwrite a file".to_string(),
            schema_json: r#"{"properties":{"content":{"type":"string"},"path":{"type":"string"}},"required":["path","content"],"type":"object"}"#.to_string(),
        },
        ToolDecl {
            name: "edit".to_string(),
            description: "Make precise non-overlapping text replacements preserving BOM and CRLF".to_string(),
            schema_json: r#"{"properties":{"edits":{"type":"array"},"path":{"type":"string"}},"required":["path","edits"],"type":"object"}"#.to_string(),
        },
        ToolDecl {
            name: "bash".to_string(),
            description: "Execute shell commands (ls, rg, find, tests)".to_string(),
            schema_json: r#"{"properties":{"command":{"type":"string"},"timeout":{"type":"integer"}},"required":["command"],"type":"object"}"#.to_string(),
        },
    ]
}

/// Kết quả chuẩn hóa trả về từ bộ thực thi 4 công cụ lõi.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoreToolResult {
    /// Văn bản hiển thị trả lại mô hình.
    pub output_text: String,
    /// Siêu dữ liệu bổ trợ (diff hoặc thông số cắt bớt).
    pub details: String,
    /// Cờ báo lỗi mức ứng dụng (ví dụ lệnh bash trả về exit code != 0).
    pub is_error: bool,
}

/// Điều phối thực thi đúng 4 công cụ lõi (`read`, `write`, `edit`, `bash`) trên `ToolOps`.
pub fn execute_core_tool(
    ops: &mut dyn ToolOps,
    tool_name: &str,
    args_json: &str,
    cwd: &str,
) -> Result<CoreToolResult, ToolOpError> {
    let args = parse_json(args_json).map_err(ToolOpError::InvalidArgs)?;
    match tool_name {
        "read" => {
            let path = args
                .get("path")
                .and_then(JsonValue::as_str)
                .ok_or_else(|| ToolOpError::InvalidArgs("thiếu `path`".to_string()))?;
            let bytes = ops.read_file(path)?;
            let text =
                String::from_utf8(bytes).map_err(|_| ToolOpError::InvalidUtf8(path.to_string()))?;
            let offset = args
                .get("offset")
                .and_then(JsonValue::as_i64)
                .unwrap_or(1)
                .max(1) as usize;
            let limit = args
                .get("limit")
                .and_then(JsonValue::as_i64)
                .map(|n| n.max(0) as usize);
            let lines: Vec<&str> = text.split('\n').collect();
            let start_idx = offset.saturating_sub(1).min(lines.len());
            let sliced = match limit {
                Some(lim) => &lines[start_idx..lines.len().min(start_idx + lim)],
                None => &lines[start_idx..],
            };
            let selected = sliced.join("\n");
            let trunc = truncate_head(&selected, DEFAULT_MAX_LINES, DEFAULT_MAX_BYTES);
            let details = format!(
                "lines={}/{}, truncated={}",
                trunc.output_lines, trunc.total_lines, trunc.truncated
            );
            Ok(CoreToolResult {
                output_text: trunc.content,
                details,
                is_error: false,
            })
        }
        "write" => {
            let path = args
                .get("path")
                .and_then(JsonValue::as_str)
                .ok_or_else(|| ToolOpError::InvalidArgs("thiếu `path`".to_string()))?;
            let content = args
                .get("content")
                .and_then(JsonValue::as_str)
                .ok_or_else(|| ToolOpError::InvalidArgs("thiếu `content`".to_string()))?;
            ops.write_file(path, content.as_bytes())?;
            Ok(CoreToolResult {
                output_text: format!("Successfully wrote to {path}"),
                details: format!("bytes={}", content.len()),
                is_error: false,
            })
        }
        "edit" => {
            let path = args
                .get("path")
                .and_then(JsonValue::as_str)
                .ok_or_else(|| ToolOpError::InvalidArgs("thiếu `path`".to_string()))?;
            let mut edits = Vec::new();
            if let Some(arr) = args.get("edits").and_then(JsonValue::as_array) {
                for item in arr {
                    let old_t = item
                        .get("oldText")
                        .and_then(JsonValue::as_str)
                        .ok_or_else(|| ToolOpError::InvalidArgs("thiếu `oldText`".to_string()))?;
                    let new_t = item
                        .get("newText")
                        .and_then(JsonValue::as_str)
                        .ok_or_else(|| ToolOpError::InvalidArgs("thiếu `newText`".to_string()))?;
                    edits.push(EditItem {
                        old_text: old_t.to_string(),
                        new_text: new_t.to_string(),
                    });
                }
            } else if let (Some(old_t), Some(new_t)) = (
                args.get("oldText").and_then(JsonValue::as_str),
                args.get("newText").and_then(JsonValue::as_str),
            ) {
                edits.push(EditItem {
                    old_text: old_t.to_string(),
                    new_text: new_t.to_string(),
                });
            }
            let raw_bytes = ops.read_file(path)?;
            let raw = String::from_utf8(raw_bytes)
                .map_err(|_| ToolOpError::InvalidUtf8(path.to_string()))?;
            let outcome = apply_edits_preserving_bom_and_crlf(&raw, &edits, path)?;
            ops.write_file(path, outcome.final_content.as_bytes())?;
            Ok(CoreToolResult {
                output_text: format!("Successfully replaced {} block(s) in {path}.", edits.len()),
                details: format!(
                    "fuzzy={}, first_line={:?}\n{}",
                    outcome.used_fuzzy_match, outcome.first_changed_line, outcome.diff
                ),
                is_error: false,
            })
        }
        "bash" => {
            let command = args
                .get("command")
                .and_then(JsonValue::as_str)
                .ok_or_else(|| ToolOpError::InvalidArgs("thiếu `command`".to_string()))?;
            let timeout = args
                .get("timeout")
                .and_then(JsonValue::as_i64)
                .map(|t| t.max(1) as u64);
            let out = ops.exec_bash(command, cwd, timeout)?;
            if out.timed_out {
                return Err(ToolOpError::CommandFailed(format!(
                    "timeout:{}",
                    timeout.unwrap_or(0)
                )));
            }
            let trunc = truncate_tail(&out.output, DEFAULT_MAX_LINES, DEFAULT_MAX_BYTES);
            let is_err = out.exit_code != 0;
            Ok(CoreToolResult {
                output_text: trunc.content,
                details: format!("exit_code={}, truncated={}", out.exit_code, trunc.truncated),
                is_error: is_err,
            })
        }
        other => Err(ToolOpError::UnknownTool(other.to_string())),
    }
}

/// Đầu vào dựng các phần có cấu trúc của system prompt (`BuildSystemPromptOptions`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SystemPromptInput {
    /// Ghi đè lời mở đầu mặc định nếu có.
    pub custom_prompt: Option<String>,
    /// Các công cụ được chọn đưa vào prompt.
    pub selected_tools: Vec<String>,
    /// Công cụ bị ẩn khỏi khai báo trực tiếp.
    pub hidden_tools: Vec<String>,
    /// Mô tả 1 dòng cho từng công cụ.
    pub tool_snippets: BTreeMap<String, String>,
    /// Quy tắc riêng theo công cụ.
    pub tool_guidelines: BTreeMap<String, Vec<String>>,
    /// Quy tắc bổ sung toàn cục.
    pub prompt_guidelines: Vec<String>,
    /// Phụ lục cuối prompt.
    pub addendum: Option<String>,
    /// Tệp ngữ cảnh dự án `(path, content)`.
    pub context_files: Vec<(String, String)>,
    /// Danh mục kỹ năng gọn `(name, description, path)`.
    pub skills: Vec<(String, String, String)>,
    /// Thư mục làm việc hiện tại.
    pub cwd: String,
    /// Các mục XML tùy biến thêm.
    pub custom_sections: BTreeMap<String, String>,
}

fn is_valid_section_name(name: &str) -> bool {
    let mut bytes = name.bytes();
    let Some(first) = bytes.next() else {
        return false;
    };
    first.is_ascii_lowercase()
        && bytes.all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

/// Dựng bản đồ các phần có cấu trúc của system prompt (`buildSystemPromptSections`).
pub fn build_system_prompt_sections(
    input: &SystemPromptInput,
) -> Result<BTreeMap<String, String>, ToolOpError> {
    let selected = if input.selected_tools.is_empty() {
        CORE_TOOL_NAMES.iter().map(|s| (*s).to_string()).collect()
    } else {
        input.selected_tools.clone()
    };
    let declared: Vec<String> = selected
        .iter()
        .filter(|name| !input.hidden_tools.contains(name))
        .cloned()
        .collect();

    let mut sections = BTreeMap::new();
    let preamble = input.custom_prompt.clone().unwrap_or_else(|| {
        "You are a coding assistant running inside pi, a coding agent harness. Help users inspect files, run commands, and modify code.".to_string()
    });
    sections.insert("preamble".to_string(), preamble);

    if input.custom_prompt.is_none() {
        let visible_tools: Vec<String> = declared
            .iter()
            .filter_map(|name| {
                input
                    .tool_snippets
                    .get(name)
                    .map(|snip| format!("- {name}: {snip}"))
            })
            .collect();
        let tools_body = if visible_tools.is_empty() {
            "(none)\n\nAdditional tools may be available.".to_string()
        } else {
            format!(
                "{}\n\nAdditional tools may be available.",
                visible_tools.join("\n")
            )
        };
        sections.insert(
            "tools".to_string(),
            format!("<tools>\n{tools_body}\n</tools>"),
        );

        let has_bash = declared.iter().any(|t| t == "bash");
        let has_grep = declared.iter().any(|t| t == "grep");
        let has_find = declared.iter().any(|t| t == "find");
        let has_ls = declared.iter().any(|t| t == "ls");

        let mut rules = Vec::new();
        let mut seen = BTreeSet::new();
        let mut push_rule = |r: &str| {
            let trimmed = r.trim();
            if !trimmed.is_empty() && seen.insert(trimmed.to_string()) {
                rules.push(format!("- {trimmed}"));
            }
        };
        if has_bash && !has_grep && !has_find && !has_ls {
            push_rule("Use bash for file operations like ls, rg, find");
        }
        for name in &declared {
            if let Some(list) = input.tool_guidelines.get(name) {
                for r in list {
                    push_rule(r);
                }
            }
        }
        for r in &input.prompt_guidelines {
            push_rule(r);
        }
        push_rule("Be concise in your responses");
        push_rule("Show file paths clearly when working with files");
        sections.insert(
            "rules".to_string(),
            format!("<rules>\n{}\n</rules>", rules.join("\n")),
        );
    }

    if let Some(add) = &input.addendum
        && !add.is_empty()
    {
        sections.insert(
            "addendum".to_string(),
            format!("<addendum>\n{add}\n</addendum>"),
        );
    }
    if !input.context_files.is_empty() {
        let mut body = vec!["Project-specific instructions and guidelines:".to_string()];
        for (path, content) in &input.context_files {
            body.push(format!(
                "<project_instructions path=\"{path}\">\n{content}\n</project_instructions>"
            ));
        }
        sections.insert(
            "project_context".to_string(),
            format!(
                "<project_context>\n{}\n</project_context>",
                body.join("\n\n")
            ),
        );
    }
    if !input.skills.is_empty() {
        let skill_lines: Vec<String> = input
            .skills
            .iter()
            .map(|(n, d, p)| format!("<skill name=\"{n}\" path=\"{p}\">{d}</skill>"))
            .collect();
        sections.insert(
            "skills".to_string(),
            format!("<skills>\n{}\n</skills>", skill_lines.join("\n")),
        );
    }
    sections.insert(
        "cwd".to_string(),
        format!("<cwd>\n{}\n</cwd>", input.cwd.replace('\\', "/")),
    );

    for (name, body) in &input.custom_sections {
        if name == "preamble" || !is_valid_section_name(name) {
            return Err(ToolOpError::InvalidArgs(format!(
                "tên mục system prompt không hợp lệ: `{name}`"
            )));
        }
        if !body.is_empty() {
            sections.insert(name.clone(), format!("<{name}>\n{body}\n</{name}>"));
        }
    }
    Ok(sections)
}

/// Tính bản vá sai phân tối thiểu giữa hai tập mục system prompt (`diffSystemPromptSections`).
pub fn diff_system_prompt_sections(
    prev: &BTreeMap<String, String>,
    next: &BTreeMap<String, String>,
) -> Option<BTreeMap<String, Option<String>>> {
    let mut patch = BTreeMap::new();
    for (name, text) in next {
        if prev.get(name) != Some(text) {
            patch.insert(name.clone(), Some(text.clone()));
        }
    }
    for name in prev.keys() {
        if !next.contains_key(name) {
            patch.insert(name.clone(), None);
        }
    }
    if patch.is_empty() { None } else { Some(patch) }
}

/// Dữ liệu lời gọi công cụ đi qua đường ống hook `tool_call`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolCallHookInput {
    /// ID lời gọi.
    pub tool_call_id: String,
    /// Tên công cụ.
    pub tool_name: String,
    /// Chuỗi JSON đối số.
    pub args_json: String,
}

/// Phán quyết dừng sớm từ hook `tool_call`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolCallBlockVerdict {
    /// Lý do chặn lời gọi.
    pub reason: String,
    /// Cờ kết thúc luôn vòng lặp nếu toàn bộ công cụ đều dừng.
    pub terminate: bool,
}

/// Dữ liệu kết quả công cụ đi qua đường ống hook `tool_result`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolResultHookData {
    /// ID lời gọi.
    pub tool_call_id: String,
    /// Tên công cụ.
    pub tool_name: String,
    /// Nội dung trả về.
    pub content: Vec<ContentBlock>,
    /// Siêu dữ liệu bổ trợ.
    pub details: String,
    /// Cờ lỗi.
    pub is_error: bool,
}

/// Alias hàm hook `tool_call` kiểu Kleisli dựa trên `std::ops::ControlFlow`.
pub type ToolCallHook =
    Box<dyn Fn(ToolCallHookInput) -> ControlFlow<ToolCallBlockVerdict, ToolCallHookInput>>;

/// Alias hàm hook `tool_result` cho phép lọc/che bí mật trước khi gửi lại mô hình.
pub type ToolResultHook =
    Box<dyn Fn(ToolResultHookData) -> ControlFlow<ToolResultHookData, ToolResultHookData>>;

/// Alias hàm hook `context` biến đổi danh sách tin nhắn không chứa `SystemMessage`.
pub type ContextHook =
    Box<dyn Fn(Vec<AgentMessage>) -> ControlFlow<Vec<AgentMessage>, Vec<AgentMessage>>>;

/// Bộ điều phối extension (`ExtensionRunner`) ghép các hook bằng `ControlFlow`
/// và cưỡng chế bất biến `restore_system_messages`.
#[derive(Default)]
pub struct ExtensionRunner {
    tool_call_hooks: Vec<ToolCallHook>,
    tool_result_hooks: Vec<ToolResultHook>,
    context_hooks: Vec<ContextHook>,
}

impl ExtensionRunner {
    /// Tạo bộ chạy extension rỗng.
    pub fn new() -> Self {
        Self::default()
    }

    /// Đăng ký hook chặn/biến đổi trước khi gọi công cụ.
    pub fn add_tool_call_hook(&mut self, hook: ToolCallHook) {
        self.tool_call_hooks.push(hook);
    }

    /// Đăng ký hook lọc/che dữ liệu sau khi gọi công cụ.
    pub fn add_tool_result_hook(&mut self, hook: ToolResultHook) {
        self.tool_result_hooks.push(hook);
    }

    /// Đăng ký hook biến đổi ngữ cảnh hội thoại (`context`).
    pub fn add_context_hook(&mut self, hook: ContextHook) {
        self.context_hooks.push(hook);
    }

    /// Chạy chuỗi Kleisli `tool_call`: dừng ngay lập tức khi có `ControlFlow::Break`.
    pub fn run_tool_call_hooks(
        &self,
        input: ToolCallHookInput,
    ) -> ControlFlow<ToolCallBlockVerdict, ToolCallHookInput> {
        self.tool_call_hooks
            .iter()
            .try_fold(input, |cur, hook| hook(cur))
    }

    /// Chạy chuỗi `tool_result`: hợp nhất các chỉnh sửa tuần tự hoặc dừng sớm khi `Break`.
    pub fn run_tool_result_hooks(&self, data: ToolResultHookData) -> ToolResultHookData {
        match self
            .tool_result_hooks
            .iter()
            .try_fold(data, |cur, hook| hook(cur))
        {
            ControlFlow::Continue(v) | ControlFlow::Break(v) => v,
        }
    }

    /// Chạy chuỗi hook `context`: mỗi hook chỉ nhìn thấy tin nhắn phi-hệ-thống,
    /// sau đó bắt buộc đi qua `restore_system_messages` để bảo vệ prompt & tool state.
    pub fn run_context_hooks(&self, messages: Vec<AgentMessage>) -> Vec<AgentMessage> {
        let mut current = messages;
        for hook in &self.context_hooks {
            let visible: Vec<AgentMessage> =
                current.iter().filter(|m| !m.is_system()).cloned().collect();
            let returned = match hook(visible.clone()) {
                ControlFlow::Continue(msgs) | ControlFlow::Break(msgs) => msgs,
            };
            current = restore_system_messages(&current, &visible, returned);
        }
        current
    }
}

/// Bất biến bảo vệ thông điệp hệ thống của `ExtensionRunner` (`restoreSystemMessages`):
/// - Nếu hook không thay đổi phần hội thoại nhìn thấy (`returned == visible_before`), giữ nguyên
///   `original` để không làm vỡ tiền tố KV-cache của các `SystemMessage` giữa hội thoại.
/// - Nếu hook cắt tỉa hoặc sửa `returned`, tự động tái lập toàn bộ prompt & công cụ từ `original`
///   thành một `SystemMessage` dẫn đầu duy nhất rồi ghép `[head, ...returned]`.
pub fn restore_system_messages(
    original: &[AgentMessage],
    visible_before: &[AgentMessage],
    returned: Vec<AgentMessage>,
) -> Vec<AgentMessage> {
    if returned == visible_before {
        return original.to_vec();
    }
    let head = replay_system_state(original).to_leading_system_message();
    let mut out = Vec::with_capacity(returned.len() + usize::from(head.is_some()));
    if let Some(sys) = head {
        out.push(AgentMessage::Llm(Message::System(sys)));
    }
    out.extend(returned);
    out
}

// ============================================================================
// BƯỚC 5 (`pi-tui`): BỘ KẾT XUẤT KHUNG HÌNH VI SAI & AN TOÀN SCROLLBACK
// ============================================================================

/// Ký tự đánh dấu APC zero-width (`CURSOR_MARKER`) cho vị trí con trỏ phần cứng IME.
pub const CURSOR_MARKER: &str = "\x1b_pi:c\x07";

fn visible_width_without_ansi(s: &str) -> usize {
    let bytes = s.as_bytes();
    let mut i = 0usize;
    let mut cols = 0usize;
    while i < bytes.len() {
        if bytes[i] == 0x1b {
            i += 1;
            if i < bytes.len() && bytes[i] == b'[' {
                i += 1;
                while i < bytes.len() && !(0x40..=0x7e).contains(&bytes[i]) {
                    i += 1;
                }
                if i < bytes.len() {
                    i += 1;
                }
            } else if i < bytes.len() && bytes[i] == b'_' {
                i += 1;
                while i < bytes.len() && bytes[i] != 0x07 {
                    i += 1;
                }
                if i < bytes.len() {
                    i += 1;
                }
            }
            continue;
        }
        let rest = &s[i..];
        if let Some(ch) = rest.chars().next() {
            cols += 1;
            i += ch.len_utf8();
        } else {
            break;
        }
    }
    cols
}

/// Dò tìm `CURSOR_MARKER` trong vùng hiển thị cuối (`bottom height lines`),
/// tính `(row, col)` phần cứng và xóa sạch mọi marker khỏi mảng dòng kết xuất.
pub fn extract_cursor_position(lines: &mut [String], height: usize) -> Option<(usize, usize)> {
    let viewport_top = lines.len().saturating_sub(height);
    let mut found = None;
    for row in (viewport_top..lines.len()).rev() {
        if let Some(idx) = lines[row].find(CURSOR_MARKER) {
            let col = visible_width_without_ansi(&lines[row][..idx]);
            found = Some((row, col));
            break;
        }
    }
    for line in lines.iter_mut() {
        if line.contains(CURSOR_MARKER) {
            *line = line.replace(CURSOR_MARKER, "");
        }
    }
    found
}

/// Toán tử đầu cuối thuần hàm do bộ so khớp khung hình `diff_screen` sinh ra.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TermOp {
    /// Bắt đầu đồng bộ khung hình DEC (`CSI ?2026h`).
    BeginSync,
    /// Di chuyển con trỏ dọc tương đối (`> 0` xuống `CSI nB`, `< 0` lên `CSI nA`).
    MoveCursorRow(isize),
    /// Đưa con trỏ về cột 0 (`\r`).
    CarriageReturn,
    /// Xuống dòng mới (`\r\n`).
    Newline,
    /// Xóa trọn dòng hiện tại (`CSI 2K`).
    ClearLine,
    /// Ghi nội dung dòng tại vị trí hiện tại.
    WriteLine(String),
    /// Định vị con trỏ tới cột phần cứng 0-indexed (`CSI {col+1}G`).
    MoveCursorCol(usize),
    /// Bật/tắt hiển thị con trỏ phần cứng (`CSI ?25h` / `CSI ?25l`).
    ShowCursor(bool),
    /// Vẽ lại toàn bộ màn hình kèm xóa scrollback (`CSI 2J CSI H CSI 3J` + toàn bộ dòng).
    FullRedraw(Vec<String>),
    /// Kết thúc đồng bộ khung hình DEC (`CSI ?2026l`).
    EndSync,
}

/// Mã hóa danh sách `TermOp` thành chuỗi escape DEC/ANSI chuẩn xác.
pub fn encode_term_ops(ops: &[TermOp]) -> String {
    let mut out = String::new();
    for op in ops {
        match op {
            TermOp::BeginSync => out.push_str("\x1b[?2026h"),
            TermOp::MoveCursorRow(delta) if *delta > 0 => {
                out.push_str(&format!("\x1b[{delta}B"));
            }
            TermOp::MoveCursorRow(delta) if *delta < 0 => {
                out.push_str(&format!("\x1b[{}A", -delta));
            }
            TermOp::MoveCursorRow(_) => {}
            TermOp::CarriageReturn => out.push('\r'),
            TermOp::Newline => out.push_str("\r\n"),
            TermOp::ClearLine => out.push_str("\x1b[2K"),
            TermOp::WriteLine(s) => out.push_str(s),
            TermOp::MoveCursorCol(col) => out.push_str(&format!("\x1b[{}G", col + 1)),
            TermOp::ShowCursor(true) => out.push_str("\x1b[?25h"),
            TermOp::ShowCursor(false) => out.push_str("\x1b[?25l"),
            TermOp::FullRedraw(lines) => {
                out.push_str("\x1b[2J\x1b[H\x1b[3J");
                for (i, line) in lines.iter().enumerate() {
                    if i > 0 {
                        out.push_str("\r\n");
                    }
                    out.push_str(line);
                }
            }
            TermOp::EndSync => out.push_str("\x1b[?2026l"),
        }
    }
    out
}

/// Thuật toán kết xuất vi sai thuần túy (`TuiMainScreen.doRender` trong `pi-tui`):
/// - Nếu hai khung hình giống hệt nhau: trả `vec![]` (0 byte ra đầu cuối).
/// - Nếu đổi chiều rộng (`width_changed`), khung trước rỗng, khung sau rỗng, hoặc dòng đổi
///   đầu tiên nằm phía trên vùng nhìn thấy (`first_changed < viewport_top`): lùi về `FullRedraw`
///   để bảo vệ bất biến scrollback.
/// - Ngược lại: chỉ vá đoạn `[first_changed..=last_changed]` bọc trong `BeginSync`..`EndSync`.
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
    let mut last_changed: usize = 0;
    for i in 0..max_len {
        let old_line = prev.get(i).map(String::as_str).unwrap_or("");
        let new_line = next.get(i).map(String::as_str).unwrap_or("");
        if old_line != new_line {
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
        let diff_row = target_row as isize - cursor_row as isize;
        if diff_row != 0 {
            ops.push(TermOp::MoveCursorRow(diff_row));
            cursor_row = target_row;
        }
        if append_start {
            ops.push(TermOp::Newline);
            cursor_row += 1;
        } else {
            ops.push(TermOp::CarriageReturn);
        }

        let render_end = last_changed.min(next.len() - 1);
        for (offset, line) in next[first..=render_end].iter().enumerate() {
            if offset > 0 {
                ops.push(TermOp::Newline);
                cursor_row += 1;
            }
            ops.push(TermOp::ClearLine);
            ops.push(TermOp::WriteLine(line.clone()));
        }
    }

    if prev.len() > next.len() {
        let end_row = next.len() - 1;
        let move_to_end = end_row as isize - cursor_row as isize;
        if move_to_end != 0 {
            ops.push(TermOp::MoveCursorRow(move_to_end));
            cursor_row = end_row;
        }
        let extra = prev.len() - next.len();
        for _ in 0..extra {
            ops.push(TermOp::Newline);
            ops.push(TermOp::ClearLine);
            cursor_row += 1;
        }
        let move_back = end_row as isize - cursor_row as isize;
        if move_back != 0 {
            ops.push(TermOp::MoveCursorRow(move_back));
        }
    } else {
        let end_row = next.len() - 1;
        let park_delta = end_row as isize - cursor_row as isize;
        if park_delta != 0 {
            ops.push(TermOp::MoveCursorRow(park_delta));
        }
    }

    ops.push(TermOp::EndSync);
    ops
}

/// Phiên bản mở rộng của `diff_screen` có trích xuất `CURSOR_MARKER` APC và phát
/// lệnh định vị con trỏ phần cứng IME sau khi kết xuất.
pub fn diff_screen_with_cursor(
    prev: &[String],
    next: &mut [String],
    viewport_top: usize,
    height: usize,
    width_changed: bool,
) -> (Vec<TermOp>, Option<(usize, usize)>) {
    let cursor_pos = extract_cursor_position(next, height);
    let mut ops = diff_screen(prev, next, viewport_top, width_changed);
    if let Some((row, col)) = cursor_pos
        && !next.is_empty()
    {
        let end_row = next.len() - 1;
        let row_delta = row as isize - end_row as isize;
        if row_delta != 0 {
            ops.push(TermOp::MoveCursorRow(row_delta));
        }
        ops.push(TermOp::MoveCursorCol(col));
        ops.push(TermOp::ShowCursor(true));
    }
    (ops, cursor_pos)
}

// ============================================================================
// BƯỚC 6: `MockTerminal`, `MockLlm` & TRÌNH CHẠY PI TỔNG HỢP (IMPERATIVE SHELL)
// ============================================================================

/// Bộ đệm đầu cuối ảo `MockTerminal` thi hành `Vec<TermOp>` để kiểm chứng luật
/// tương đương framebuffer và đếm số dòng bẩn thực sự phải vẽ lại.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MockTerminal {
    lines: Vec<String>,
    cursor_row: usize,
    cursor_col: usize,
    cursor_visible: bool,
    sync_depth: usize,
    sync_balanced: bool,
    full_redraw_count: usize,
    scrollback_clears: usize,
    dirty_lines_written: usize,
    raw_ansi: String,
}

impl MockTerminal {
    /// Khởi tạo màn hình ảo từ trạng thái dòng trước đó (`cursor_row` đậu ở dòng cuối).
    pub fn from_lines(prev: &[String]) -> Self {
        Self {
            lines: prev.to_vec(),
            cursor_row: prev.len().saturating_sub(1),
            cursor_col: 0,
            cursor_visible: true,
            sync_depth: 0,
            sync_balanced: true,
            full_redraw_count: 0,
            scrollback_clears: 0,
            dirty_lines_written: 0,
            raw_ansi: String::new(),
        }
    }

    /// Đọc mảng dòng hiện đang hiển thị trên framebuffer ảo.
    pub fn lines(&self) -> &[String] {
        &self.lines
    }

    /// Vị trí hàng hiện hành của con trỏ phần cứng.
    pub const fn cursor_row(&self) -> usize {
        self.cursor_row
    }

    /// Vị trí cột hiện hành của con trỏ phần cứng.
    pub const fn cursor_col(&self) -> usize {
        self.cursor_col
    }

    /// Trạng thái ẩn/hiện con trỏ phần cứng.
    pub const fn cursor_visible(&self) -> bool {
        self.cursor_visible
    }

    /// Số lần kích hoạt `FullRedraw`.
    pub const fn full_redraw_count(&self) -> usize {
        self.full_redraw_count
    }

    /// Số lần xóa bộ đệm scrollback (`CSI 3J`).
    pub const fn scrollback_clears(&self) -> usize {
        self.scrollback_clears
    }

    /// Số dòng thực sự được ghi lại bằng `WriteLine`.
    pub const fn dirty_lines_written(&self) -> usize {
        self.dirty_lines_written
    }

    /// Chuỗi byte ANSI/DEC tích lũy sau khi áp dụng các `TermOp`.
    pub fn raw_ansi(&self) -> &str {
        &self.raw_ansi
    }

    /// Kiểm tra cặp đóng mở `BeginSync`/`EndSync` có cân bằng hay không.
    pub const fn is_sync_balanced(&self) -> bool {
        self.sync_balanced && self.sync_depth == 0
    }

    /// Áp dụng tuần tự một danh sách `TermOp` vào màn hình ảo.
    pub fn apply_ops(&mut self, ops: &[TermOp]) {
        self.raw_ansi.push_str(&encode_term_ops(ops));
        for op in ops {
            self.apply_one(op);
        }
    }

    fn ensure_row(&mut self, row: usize) {
        while self.lines.len() <= row {
            self.lines.push(String::new());
        }
    }

    fn apply_one(&mut self, op: &TermOp) {
        match op {
            TermOp::BeginSync => self.sync_depth += 1,
            TermOp::EndSync => {
                if self.sync_depth == 0 {
                    self.sync_balanced = false;
                } else {
                    self.sync_depth -= 1;
                }
                while self.lines.len() > self.cursor_row + 1
                    && self.lines.last().is_some_and(String::is_empty)
                {
                    self.lines.pop();
                }
            }
            TermOp::MoveCursorRow(delta) => {
                let target = (self.cursor_row as isize + *delta).max(0) as usize;
                self.cursor_row = target;
            }
            TermOp::CarriageReturn => {
                self.cursor_col = 0;
            }
            TermOp::Newline => {
                self.cursor_row += 1;
                self.cursor_col = 0;
                self.ensure_row(self.cursor_row);
            }
            TermOp::ClearLine => {
                self.ensure_row(self.cursor_row);
                self.lines[self.cursor_row].clear();
                self.cursor_col = 0;
            }
            TermOp::WriteLine(text) => {
                self.ensure_row(self.cursor_row);
                self.lines[self.cursor_row] = text.clone();
                self.cursor_col = text.len();
                self.dirty_lines_written += 1;
            }
            TermOp::MoveCursorCol(col) => {
                self.cursor_col = *col;
            }
            TermOp::ShowCursor(vis) => {
                self.cursor_visible = *vis;
            }
            TermOp::FullRedraw(new_lines) => {
                self.lines = new_lines.clone();
                self.cursor_row = self.lines.len().saturating_sub(1);
                self.cursor_col = 0;
                self.full_redraw_count += 1;
                self.scrollback_clears += 1;
            }
        }
    }
}

/// Hàm thuần kiểm chứng **Luật Tương Đương Framebuffer**:
/// `apply_ops(prev, diff_screen(prev, next, viewport_top, width_changed)) == next`.
pub fn apply_ops(prev: &[String], ops: &[TermOp]) -> Vec<String> {
    let mut term = MockTerminal::from_lines(prev);
    term.apply_ops(ops);
    term.lines().to_vec()
}

/// Nhà cung cấp LLM giả lập tất định theo kịch bản phục vụ mô phỏng offline.
#[derive(Debug, Clone)]
pub struct MockLlm {
    responses: BTreeMap<usize, AssistantMessage>,
    call_count: usize,
    observed_transcripts: Vec<Vec<Message>>,
}

impl Default for MockLlm {
    fn default() -> Self {
        Self::new()
    }
}

impl MockLlm {
    /// Tạo `MockLlm` rỗng.
    pub fn new() -> Self {
        Self {
            responses: BTreeMap::new(),
            call_count: 0,
            observed_transcripts: Vec::new(),
        }
    }

    /// Gắn câu trả lời mẫu cho lượt gọi `turn_idx` (bắt đầu từ 0).
    pub fn with_response(mut self, turn_idx: usize, msg: AssistantMessage) -> Self {
        self.responses.insert(turn_idx, msg);
        self
    }

    /// Lấy câu trả lời tiếp theo và ghi lại biên bản mà `CallLlm` đã truyền vào.
    pub fn next_response(
        &mut self,
        model: &ModelSpec,
        transcript: Vec<Message>,
    ) -> AssistantMessage {
        let idx = self.call_count;
        self.call_count += 1;
        self.observed_transcripts.push(transcript);
        self.responses
            .get(&idx)
            .cloned()
            .unwrap_or_else(|| AssistantMessage {
                content: vec![ContentBlock::text(format!("mock reply #{idx}"))],
                model: model.model.clone(),
                stop_reason: StopReason::Stop,
                usage: Usage {
                    input: 120,
                    output: 30,
                    cache_read: 64,
                    cache_write: 0,
                },
                error_message: None,
                timestamp: (idx as u64) + 100,
            })
    }

    /// Số lượt đã gọi nhà cung cấp.
    pub const fn call_count(&self) -> usize {
        self.call_count
    }

    /// Danh sách các biên bản đã chuyển đổi gửi qua ranh giới `CallLlm`.
    pub fn observed_transcripts(&self) -> &[Vec<Message>] {
        &self.observed_transcripts
    }
}

/// Bộ chạy kịch bản tổng hợp Pi kết nối cả 6 bước (Vỏ Mệnh Lệnh tất định).
pub fn run_pi_end_to_end_summary() -> Result<String, Box<dyn std::error::Error>> {
    // 1. pi-ai: Stream Mealy fold + Claude -> OpenAI -> Text-Only handoff
    let claude_ref = ModelRef {
        provider: "anthropic".to_string(),
        api: "anthropic-messages".to_string(),
        id: "claude-sonnet-4".to_string(),
    };
    let openai_spec = ModelSpec {
        model: ModelRef {
            provider: "openai".to_string(),
            api: "openai-responses".to_string(),
            id: "gpt-5.2".to_string(),
        },
        supports_images: true,
        supports_mid_convo_system: true,
        tool_support: TranscriptToolSupport::Changes,
        splits_error_tool_images: false,
        context_window: 128_000,
    };
    let text_only_anthropic = ModelSpec {
        model: claude_ref.clone(),
        supports_images: false,
        supports_mid_convo_system: false,
        tool_support: TranscriptToolSupport::None,
        splits_error_tool_images: true,
        context_window: 200_000,
    };

    let (transitions, folded) = fold_stream(vec![
        StreamEvent::Start {
            model: claude_ref.clone(),
            timestamp: 10,
        },
        StreamEvent::ThinkingStart,
        StreamEvent::ThinkingDelta("check invariants".to_string()),
        StreamEvent::ThinkingEnd {
            signature: Some("sig_claude_1".to_string()),
            redacted: false,
        },
        StreamEvent::TextStart,
        StreamEvent::TextDelta("Reading file...".to_string()),
        StreamEvent::TextEnd,
        StreamEvent::ToolCallStart {
            index: 0,
            id: "fc_123456|call_very_long_openai_id_xyz".to_string(),
            name: "read".to_string(),
        },
        StreamEvent::ToolCallArgsDelta {
            index: 0,
            json_fragment: r#"{"path":"src/lib.rs"}"#.to_string(),
        },
        StreamEvent::ToolCallEnd { index: 0 },
        StreamEvent::Done {
            stop_reason: StopReason::ToolUse,
            usage: Usage {
                input: 300,
                output: 80,
                cache_read: 50,
                cache_write: 20,
            },
        },
    ]);
    let claude_msg = match folded {
        StreamFoldOutcome::Completed(m) => m,
        StreamFoldOutcome::Failed(e) => return Err(format!("fold failed: {e:?}").into()),
    };
    let handoff = transform_messages_for_model(
        &[
            Message::User(UserMessage {
                content: vec![
                    ContentBlock::text("inspect screenshot"),
                    ContentBlock::Image {
                        data: "AAAA".to_string(),
                        mime_type: "image/png".to_string(),
                    },
                ],
                timestamp: 1,
            }),
            Message::Assistant(claude_msg),
        ],
        &text_only_anthropic,
        &normalize_anthropic_tool_id,
        99,
    );

    // 2. pi-agent-core: Dual-Queue + Parallel completion vs source order + Mid-run steer
    let mut machine = AgentMachine::new(
        openai_spec.clone(),
        core_tool_declarations(),
        ToolExecutionMode::Parallel,
        QueueMode::OneAtATime,
        QueueMode::OneAtATime,
    );
    let mut mock_llm = MockLlm::new()
        .with_response(
            0,
            AssistantMessage {
                content: vec![
                    ContentBlock::ToolCall {
                        id: "tc_1".to_string(),
                        name: "read".to_string(),
                        args_json: r#"{"path":"src/main.rs"}"#.to_string(),
                        thought_signature: None,
                    },
                    ContentBlock::ToolCall {
                        id: "tc_2".to_string(),
                        name: "edit".to_string(),
                        args_json:
                            r#"{"path":"src/main.rs","edits":[{"oldText":"v1","newText":"v2"}]}"#
                                .to_string(),
                        thought_signature: None,
                    },
                ],
                model: openai_spec.model.clone(),
                stop_reason: StopReason::ToolUse,
                usage: Usage {
                    input: 200,
                    output: 50,
                    cache_read: 0,
                    cache_write: 0,
                },
                error_message: None,
                timestamp: 20,
            },
        )
        .with_response(
            1,
            AssistantMessage {
                content: vec![ContentBlock::text("Handled steer before follow-up")],
                model: openai_spec.model.clone(),
                stop_reason: StopReason::Stop,
                usage: Usage {
                    input: 260,
                    output: 25,
                    cache_read: 100,
                    cache_write: 0,
                },
                error_message: None,
                timestamp: 30,
            },
        );

    let (m1, eff1) = step_agent(
        machine,
        AgentInput::UserPrompt(vec![AgentMessage::user_text("update src/main.rs", 1)]),
    );
    machine = m1;
    let call0 = eff1
        .into_iter()
        .find_map(|e| match e {
            AgentEffect::CallLlm { messages, .. } => Some(messages),
            _ => None,
        })
        .ok_or("thiếu CallLlm #0")?;
    let resp0 = mock_llm.next_response(&openai_spec, call0);
    let (m2, _) = step_agent(machine, AgentInput::StreamFinished(resp0));
    let (m3, _) = step_agent(
        m2,
        AgentInput::FollowUp(AgentMessage::user_text("run tests later", 25)),
    );
    let (m4, _) = step_agent(
        m3,
        AgentInput::Steer(AgentMessage::user_text("check CRLF first!", 26)),
    );

    // Hoàn thành song song ngược thứ tự (index 1 xong trước index 0)
    let (m5, eff5) = step_agent(
        m4,
        AgentInput::ToolBatchCompleted {
            outcomes: vec![
                ToolCallOutcome {
                    source_index: 1,
                    tool_call_id: "tc_2".to_string(),
                    tool_name: "edit".to_string(),
                    content: vec![ContentBlock::text("edited")],
                    is_error: false,
                    terminate: false,
                },
                ToolCallOutcome {
                    source_index: 0,
                    tool_call_id: "tc_1".to_string(),
                    tool_name: "read".to_string(),
                    content: vec![ContentBlock::text("read ok")],
                    is_error: false,
                    terminate: false,
                },
            ],
        },
    );
    machine = m5;
    let call1 = eff5
        .iter()
        .find_map(|e| match e {
            AgentEffect::CallLlm { messages, .. } => Some(messages.clone()),
            _ => None,
        })
        .ok_or("thiếu CallLlm #1 sau steering")?;
    let resp1 = mock_llm.next_response(&openai_spec, call1);
    let (m6, eff6) = step_agent(machine, AgentInput::StreamFinished(resp1));
    let follow_call = eff6
        .into_iter()
        .find_map(|e| match e {
            AgentEffect::CallLlm { messages, .. } => Some(messages),
            _ => None,
        })
        .ok_or("thiếu CallLlm follow-up")?;
    let resp2 = mock_llm.next_response(&openai_spec, follow_call);
    let (final_machine, _) = step_agent(m6, AgentInput::StreamFinished(resp2));

    // 3. SessionTree JSONL v3 + LCA branch summary
    let tree = SessionTree::new(SessionHeader {
        version: CURRENT_SESSION_VERSION,
        id: "sess_ch116".to_string(),
        timestamp: "2026-12-07T00:00:00Z".to_string(),
        cwd: "/workspace/pi".to_string(),
        parent_session: None,
    });
    let tree = tree.append(
        EntryId("e1".to_string()),
        "2026-12-07T00:00:01Z",
        EntryPayload::Message(AgentMessage::user_text("root", 1)),
    )?;
    let tree = tree.append(
        EntryId("e2".to_string()),
        "2026-12-07T00:00:02Z",
        EntryPayload::Message(AgentMessage::Llm(Message::Assistant(AssistantMessage {
            content: vec![ContentBlock::ToolCall {
                id: "t1".to_string(),
                name: "edit".to_string(),
                args_json: r#"{"path":"src/lib.rs"}"#.to_string(),
                thought_signature: None,
            }],
            model: claude_ref,
            stop_reason: StopReason::ToolUse,
            usage: Usage::ZERO,
            error_message: None,
            timestamp: 2,
        }))),
    )?;
    let tree = tree.branch(&EntryId("e1".to_string()))?;
    let (lca, abandoned) =
        tree.abandoned_branch(&EntryId("e2".to_string()), Some(&EntryId("e1".to_string())));
    let branch_ops = tree.collect_branch_file_ops(&abandoned);
    let tree = tree.branch_with_summary(
        Some(&EntryId("e1".to_string())),
        EntryId("e3".to_string()),
        "2026-12-07T00:00:03Z",
        "Explored edit on src/lib.rs".to_string(),
        branch_ops,
    )?;
    let jsonl = tree.to_jsonl();
    let roundtrip = SessionTree::from_jsonl(&jsonl)?;

    // 4. Radical 4-Tool Core + ControlFlow Extension Hooks
    let mut fs = InMemoryFsOps::new();
    fs.insert_text("bom.txt", "\u{FEFF}line1\r\n“hello”  \r\nline3\r\n");
    fs.register_bash("cargo test", 0, "ok tests passed");
    let edit_res = execute_core_tool(
        &mut fs,
        "edit",
        r#"{"path":"bom.txt","edits":[{"oldText":"\"hello\"","newText":"\"rust\""}]}"#,
        "/workspace/pi",
    )?;
    let bash_res = execute_core_tool(
        &mut fs,
        "bash",
        r#"{"command":"cargo test"}"#,
        "/workspace/pi",
    )?;

    let mut runner = ExtensionRunner::new();
    runner.add_tool_call_hook(Box::new(|call| {
        if call.tool_name == "bash" && call.args_json.contains("rm -rf") {
            ControlFlow::Break(ToolCallBlockVerdict {
                reason: "blocked destructive command".to_string(),
                terminate: true,
            })
        } else {
            ControlFlow::Continue(call)
        }
    }));
    runner.add_tool_result_hook(Box::new(|mut res| {
        res.details.push_str(" [redacted]");
        ControlFlow::Continue(res)
    }));
    runner.add_context_hook(Box::new(|msgs| {
        ControlFlow::Continue(msgs.into_iter().take(2).collect())
    }));
    let prompt_sections = build_system_prompt_sections(&SystemPromptInput {
        cwd: "/workspace/pi".to_string(),
        ..Default::default()
    })?;
    let guarded = runner.run_context_hooks(vec![
        AgentMessage::Llm(Message::System(SystemMessage {
            content: String::new(),
            sections: prompt_sections
                .iter()
                .map(|(k, v)| (k.clone(), Some(v.clone())))
                .collect(),
            tools_added: core_tool_declarations(),
            tools_removed: Vec::new(),
            timestamp: 0,
        })),
        AgentMessage::user_text("u1", 1),
        AgentMessage::user_text("u2", 2),
        AgentMessage::user_text("u3", 3),
    ]);

    // 5. pi-tui Differential Framebuffer
    let f0 = vec![
        "header: pi v1.8.0".to_string(),
        "spinner: [|] streaming...".to_string(),
        format!("prompt: > {CURSOR_MARKER}"),
    ];
    let mut f1 = vec![
        "header: pi v1.8.0".to_string(),
        "spinner: [/] streaming...".to_string(),
        format!("prompt: > hi{CURSOR_MARKER}"),
    ];
    let mut f0_clean = f0.clone();
    let _ = extract_cursor_position(&mut f0_clean, 24);
    let (ops_spin, cursor_pos) = diff_screen_with_cursor(&f0_clean, &mut f1, 0, 24, false);
    let mut term = MockTerminal::from_lines(&f0_clean);
    term.apply_ops(&ops_spin);

    Ok(format!(
        "Pi (ch116) — clean-room pure std Rust 2024\n\
         Step 1 (pi-ai): transitions={}, handoff_msgs={}\n\
         Step 2 (pi-agent): calls={}, final_phase={:?}, turn_index={}\n\
         Step 3 (SessionTree): lca={:?}, entries={}, roundtrip_ok={}\n\
         Step 4 (4-Tools+Hooks): edit_ok={}, bash_out='{}', guarded_has_sys={}\n\
         Step 5 (pi-tui): dirty_writes={}, full_redraws={}, sync_ok={}, cursor={:?}",
        transitions.len(),
        handoff.len(),
        mock_llm.call_count(),
        final_machine.phase,
        final_machine.turn_index,
        lca,
        roundtrip.entries().len(),
        roundtrip == tree,
        !edit_res.is_error,
        bash_res.output_text,
        guarded.first().is_some_and(AgentMessage::is_system),
        term.dirty_lines_written(),
        term.full_redraw_count(),
        term.is_sync_balanced(),
        cursor_pos,
    ))
}

fn main() {
    match run_pi_end_to_end_summary() {
        Ok(report) => println!("{report}"),
        Err(e) => {
            eprintln!("Lỗi chạy Pi demo: {e}");
            std::process::exit(1);
        }
    }
}

// ============================================================================
// BỘ KIỂM THỬ TOÀN DIỆN (UNIT TESTS & ALGEBRAIC LAWS)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    fn sample_claude_ref() -> ModelRef {
        ModelRef {
            provider: "anthropic".to_string(),
            api: "anthropic-messages".to_string(),
            id: "claude-sonnet-4".to_string(),
        }
    }

    fn sample_openai_spec() -> ModelSpec {
        ModelSpec {
            model: ModelRef {
                provider: "openai".to_string(),
                api: "openai-responses".to_string(),
                id: "gpt-5.2".to_string(),
            },
            supports_images: true,
            supports_mid_convo_system: true,
            tool_support: TranscriptToolSupport::Changes,
            splits_error_tool_images: false,
            context_window: 128_000,
        }
    }

    fn sample_anthropic_spec(supports_images: bool) -> ModelSpec {
        ModelSpec {
            model: sample_claude_ref(),
            supports_images,
            supports_mid_convo_system: false,
            tool_support: TranscriptToolSupport::None,
            splits_error_tool_images: true,
            context_window: 200_000,
        }
    }

    #[test]
    fn test_01_fifo_queue_matches_vecdeque_interleaved() {
        let mut q = FifoQueue::new();
        let mut ref_q = VecDeque::new();
        for i in 0..40 {
            q.enqueue(i);
            ref_q.push_back(i);
            if i % 3 == 0 {
                assert_eq!(q.peek(), ref_q.front());
                assert_eq!(q.dequeue(), ref_q.pop_front());
            }
            assert_eq!(q.len(), ref_q.len());
        }
        while let Some(v) = ref_q.pop_front() {
            assert_eq!(q.dequeue(), Some(v));
        }
        assert!(q.is_empty());
        assert_eq!(q.dequeue(), None);
    }

    #[test]
    fn test_02_fifo_queue_pure_immutable() {
        let q0 = FifoQueue::new();
        let q1 = q0.enqueue_pure("a").enqueue_pure("b");
        assert!(q0.is_empty());
        assert_eq!(q1.to_vec_fifo(), vec!["a", "b"]);
        let (popped, q2) = q1.dequeue_pure();
        assert_eq!(popped, Some("a"));
        assert_eq!(q2.to_vec_fifo(), vec!["b"]);
        assert_eq!(q1.to_vec_fifo(), vec!["a", "b"]);
    }

    #[test]
    fn test_03_stream_mealy_fold_accumulates_thinking_text_and_tools() {
        let model = sample_claude_ref();
        let (tr, res) = fold_stream(vec![
            StreamEvent::Start {
                model: model.clone(),
                timestamp: 5,
            },
            StreamEvent::ThinkingStart,
            StreamEvent::ThinkingDelta("step ".to_string()),
            StreamEvent::ThinkingDelta("one".to_string()),
            StreamEvent::ThinkingEnd {
                signature: Some("sig1".to_string()),
                redacted: false,
            },
            StreamEvent::TextStart,
            StreamEvent::TextDelta("hi".to_string()),
            StreamEvent::TextEnd,
            StreamEvent::ToolCallStart {
                index: 0,
                id: "id1".to_string(),
                name: "read".to_string(),
            },
            StreamEvent::ToolCallArgsDelta {
                index: 0,
                json_fragment: "{\"path\":".to_string(),
            },
            StreamEvent::ToolCallArgsDelta {
                index: 0,
                json_fragment: "\"a.rs\"}".to_string(),
            },
            StreamEvent::ToolCallEnd { index: 0 },
            StreamEvent::Done {
                stop_reason: StopReason::ToolUse,
                usage: Usage {
                    input: 10,
                    output: 20,
                    cache_read: 5,
                    cache_write: 0,
                },
            },
        ]);
        assert!(matches!(tr.first(), Some(StreamTransition::Started)));
        let StreamFoldOutcome::Completed(msg) = res else {
            panic!("stream must complete");
        };
        assert_eq!(msg.content.len(), 3);
        assert_eq!(msg.usage.total_tokens(), 35);
    }

    #[test]
    fn test_04_stream_mealy_fold_error_ignores_trailing_events() {
        let mut acc = PartialAssistant::default();
        let (a1, _) = reduce_stream_event(
            acc,
            StreamEvent::Error {
                message: "net drop".to_string(),
                aborted: false,
            },
        );
        acc = a1;
        assert!(acc.finished);
        let (_, tr) = reduce_stream_event(acc, StreamEvent::TextDelta("ghost".to_string()));
        assert_eq!(tr, StreamTransition::NoOp);
    }

    #[test]
    fn test_05_system_state_monoid_identity_and_associativity() {
        let a = SystemState {
            content: "sys A".to_string(),
            sections: BTreeMap::from([("rules".to_string(), "r1".to_string())]),
            tools: BTreeMap::from([("read".to_string(), core_tool_declarations()[0].clone())]),
            timestamp: Some(1),
        };
        let b = SystemState {
            content: "sys B".to_string(),
            sections: BTreeMap::from([("cwd".to_string(), "/b".to_string())]),
            tools: BTreeMap::from([("write".to_string(), core_tool_declarations()[1].clone())]),
            timestamp: Some(2),
        };
        let c = SystemState {
            content: "sys C".to_string(),
            sections: BTreeMap::from([("rules".to_string(), "r2".to_string())]),
            tools: BTreeMap::from([("bash".to_string(), core_tool_declarations()[3].clone())]),
            timestamp: Some(3),
        };

        assert_eq!(SystemState::empty().combine(&a), a);
        assert_eq!(a.combine(&SystemState::empty()), a);
        assert_eq!(a.combine(&b).combine(&c), a.combine(&b.combine(&c)));
    }

    #[test]
    fn test_06_diff_tool_declarations_treats_schema_change_as_remove_and_add() {
        let t1 = ToolDecl {
            name: "read".to_string(),
            description: "v1".to_string(),
            schema_json: r#"{"b":2,"a":1}"#.to_string(),
        };
        let t1_reordered = ToolDecl {
            name: "read".to_string(),
            description: "v1".to_string(),
            schema_json: r#"{"a":1,"b":2}"#.to_string(),
        };
        assert!(t1.declarations_equal(&t1_reordered));
        let unchanged = diff_tool_declarations(std::slice::from_ref(&t1), &[t1_reordered]);
        assert!(unchanged.added.is_empty() && unchanged.removed.is_empty());

        let t1_changed = ToolDecl {
            name: "read".to_string(),
            description: "v2".to_string(),
            schema_json: r#"{"a":1}"#.to_string(),
        };
        let delta = diff_tool_declarations(&[t1], &[t1_changed]);
        assert_eq!(delta.removed, vec!["read"]);
        assert_eq!(delta.added.len(), 1);
    }

    #[test]
    fn test_07_resolve_transcript_tools_none_additions_changes() {
        let tools = core_tool_declarations();
        let m0 = Message::System(SystemMessage {
            content: "init".to_string(),
            sections: BTreeMap::new(),
            tools_added: vec![tools[0].clone(), tools[1].clone()],
            tools_removed: Vec::new(),
            timestamp: 0,
        });
        let m1 = Message::System(SystemMessage {
            content: String::new(),
            sections: BTreeMap::new(),
            tools_added: vec![tools[2].clone()],
            tools_removed: vec!["write".to_string()],
            timestamp: 1,
        });
        let m2 = Message::System(SystemMessage {
            content: String::new(),
            sections: BTreeMap::new(),
            tools_added: vec![tools[3].clone()],
            tools_removed: Vec::new(),
            timestamp: 2,
        });
        let msgs = vec![m0, m1, m2];

        let r_none = resolve_transcript_tools(&msgs, TranscriptToolSupport::None);
        assert_eq!(r_none.folded_system_messages, 3);
        assert_eq!(r_none.request_tools.len(), 3);

        let r_add = resolve_transcript_tools(&msgs, TranscriptToolSupport::Additions);
        assert_eq!(r_add.folded_system_messages, 2);
        assert_eq!(r_add.request_tools.len(), 2);

        let r_chg = resolve_transcript_tools(&msgs, TranscriptToolSupport::Changes);
        assert_eq!(r_chg.folded_system_messages, 0);
        assert!(r_chg.request_tools.is_empty());
    }

    #[test]
    fn test_08_transform_drops_foreign_thinking_and_signatures_keeps_same_model_redacted() {
        let claude = sample_claude_ref();
        let openai = sample_openai_spec();
        let msgs = vec![Message::Assistant(AssistantMessage {
            content: vec![
                ContentBlock::Thinking {
                    thinking: String::new(),
                    thinking_signature: Some("enc_sig".to_string()),
                    redacted: true,
                },
                ContentBlock::Thinking {
                    thinking: "secret reasoning".to_string(),
                    thinking_signature: Some("sig2".to_string()),
                    redacted: false,
                },
                ContentBlock::Text {
                    text: "answer".to_string(),
                    text_signature: Some("tsig".to_string()),
                },
                ContentBlock::ToolCall {
                    id: "c1".to_string(),
                    name: "read".to_string(),
                    args_json: "{}".to_string(),
                    thought_signature: Some("thought_sig".to_string()),
                },
            ],
            model: claude.clone(),
            stop_reason: StopReason::ToolUse,
            usage: Usage::ZERO,
            error_message: None,
            timestamp: 1,
        })];

        let same_out = transform_messages_for_model(
            &msgs,
            &sample_anthropic_spec(true),
            &normalize_anthropic_tool_id,
            10,
        );
        if let Message::Assistant(a) = &same_out[0] {
            assert_eq!(a.content.len(), 4);
        } else {
            panic!("expected assistant");
        }

        let cross_out =
            transform_messages_for_model(&msgs, &openai, &normalize_anthropic_tool_id, 10);
        if let Message::Assistant(a) = &cross_out[0] {
            assert!(
                !a.content
                    .iter()
                    .any(|b| matches!(b, ContentBlock::Thinking { .. }))
            );
            assert!(matches!(
                &a.content[0],
                ContentBlock::Text {
                    text_signature: None,
                    ..
                }
            ));
            assert!(matches!(
                &a.content[1],
                ContentBlock::ToolCall {
                    thought_signature: None,
                    ..
                }
            ));
        } else {
            panic!("expected assistant");
        }
    }

    #[test]
    fn test_09_transform_normalizes_long_openai_tool_id_and_remaps_tool_result() {
        let openai_ref = sample_openai_spec().model;
        let anthropic = sample_anthropic_spec(true);
        let long_id = format!("fc_123|{}", "x".repeat(420));
        let expected_id = normalize_anthropic_tool_id(&long_id);
        assert!(is_valid_anthropic_tool_id(&expected_id));

        let msgs = vec![
            Message::Assistant(AssistantMessage {
                content: vec![ContentBlock::ToolCall {
                    id: long_id.clone(),
                    name: "read".to_string(),
                    args_json: "{}".to_string(),
                    thought_signature: None,
                }],
                model: openai_ref,
                stop_reason: StopReason::ToolUse,
                usage: Usage::ZERO,
                error_message: None,
                timestamp: 1,
            }),
            Message::ToolResult(ToolResultMessage {
                tool_call_id: long_id,
                tool_name: "read".to_string(),
                content: vec![ContentBlock::text("ok")],
                is_error: false,
                timestamp: 2,
            }),
        ];

        let out = transform_messages_for_model(&msgs, &anthropic, &normalize_anthropic_tool_id, 99);
        if let (Message::Assistant(a), Message::ToolResult(tr)) = (&out[0], &out[1]) {
            if let ContentBlock::ToolCall { id, .. } = &a.content[0] {
                assert_eq!(id, &expected_id);
                assert_eq!(tr.tool_call_id, expected_id);
            } else {
                panic!("missing tool call");
            }
        } else {
            panic!("unexpected message sequence");
        }
    }

    #[test]
    fn test_10_transform_skips_error_aborted_turns_and_closes_orphan_calls_with_held_system() {
        let model = sample_openai_spec();
        let msgs = vec![
            Message::Assistant(AssistantMessage {
                content: vec![ContentBlock::ToolCall {
                    id: "orphan_1".to_string(),
                    name: "bash".to_string(),
                    args_json: "{}".to_string(),
                    thought_signature: None,
                }],
                model: model.model.clone(),
                stop_reason: StopReason::ToolUse,
                usage: Usage::ZERO,
                error_message: None,
                timestamp: 1,
            }),
            Message::System(SystemMessage {
                content: "mid-convo note".to_string(),
                sections: BTreeMap::new(),
                tools_added: Vec::new(),
                tools_removed: Vec::new(),
                timestamp: 2,
            }),
            Message::Assistant(AssistantMessage {
                content: vec![ContentBlock::text("partial crashed")],
                model: model.model.clone(),
                stop_reason: StopReason::Aborted,
                usage: Usage::ZERO,
                error_message: Some("aborted".to_string()),
                timestamp: 3,
            }),
            Message::User(UserMessage {
                content: vec![ContentBlock::text("retry")],
                timestamp: 4,
            }),
        ];

        let out = transform_messages_for_model(&msgs, &model, &normalize_anthropic_tool_id, 50);
        assert_eq!(out.len(), 4);
        assert!(matches!(out[0], Message::Assistant(_)));
        assert!(matches!(
            &out[1],
            Message::ToolResult(tr) if tr.tool_call_id == "orphan_1" && tr.is_error
        ));
        assert!(matches!(out[2], Message::System(_)));
        assert!(matches!(out[3], Message::User(_)));
    }

    #[test]
    fn test_11_transform_downgrades_images_and_splits_error_tool_result_images() {
        let text_only = sample_anthropic_spec(false);
        let vision = sample_anthropic_spec(true);
        let msgs = vec![
            Message::User(UserMessage {
                content: vec![
                    ContentBlock::Image {
                        data: "img1".to_string(),
                        mime_type: "image/png".to_string(),
                    },
                    ContentBlock::Image {
                        data: "img2".to_string(),
                        mime_type: "image/png".to_string(),
                    },
                ],
                timestamp: 1,
            }),
            Message::ToolResult(ToolResultMessage {
                tool_call_id: "tc1".to_string(),
                tool_name: "read".to_string(),
                content: vec![
                    ContentBlock::text("err"),
                    ContentBlock::Image {
                        data: "bad".to_string(),
                        mime_type: "image/jpeg".to_string(),
                    },
                ],
                is_error: true,
                timestamp: 2,
            }),
        ];

        let out_text =
            transform_messages_for_model(&msgs, &text_only, &normalize_anthropic_tool_id, 10);
        if let Message::User(u) = &out_text[0] {
            // Hai ảnh liên tiếp gộp thành đúng 1 placeholder.
            assert_eq!(u.content.len(), 1);
            assert!(matches!(
                &u.content[0],
                ContentBlock::Text { text, .. } if text == NON_VISION_USER_IMAGE_PLACEHOLDER
            ));
        }

        let out_vision =
            transform_messages_for_model(&msgs, &vision, &normalize_anthropic_tool_id, 10);
        assert_eq!(out_vision.len(), 3);
        assert!(matches!(
            &out_vision[1],
            Message::ToolResult(tr) if !tr.content.iter().any(|b| matches!(b, ContentBlock::Image { .. }))
        ));
        assert!(matches!(&out_vision[2], Message::User(u) if u.content.len() == 2));
    }

    #[test]
    fn test_12_pending_queue_one_at_a_time_vs_all() {
        let mut q1 = PendingQueue::new(QueueMode::OneAtATime);
        q1 = q1
            .enqueue(AgentMessage::user_text("m1", 1))
            .enqueue(AgentMessage::user_text("m2", 2));
        let (d1, q1_rem) = q1.drain();
        assert_eq!(d1.len(), 1);
        assert_eq!(q1_rem.len(), 1);

        let q_all = PendingQueue::new(QueueMode::All)
            .enqueue(AgentMessage::user_text("m1", 1))
            .enqueue(AgentMessage::user_text("m2", 2));
        let (d_all, q_all_rem) = q_all.drain();
        assert_eq!(d_all.len(), 2);
        assert!(q_all_rem.is_empty());
    }

    #[test]
    fn test_13_step_agent_steering_preempts_follow_up_and_skips_unrun_tools() {
        let model = sample_openai_spec();
        let machine = AgentMachine::new(
            model.clone(),
            core_tool_declarations(),
            ToolExecutionMode::Sequential,
            QueueMode::OneAtATime,
            QueueMode::OneAtATime,
        );
        let (m1, _) = step_agent(
            machine,
            AgentInput::UserPrompt(vec![AgentMessage::user_text("start", 1)]),
        );
        let assistant = AssistantMessage {
            content: vec![
                ContentBlock::ToolCall {
                    id: "c1".to_string(),
                    name: "read".to_string(),
                    args_json: "{}".to_string(),
                    thought_signature: None,
                },
                ContentBlock::ToolCall {
                    id: "c2".to_string(),
                    name: "bash".to_string(),
                    args_json: "{}".to_string(),
                    thought_signature: None,
                },
            ],
            model: model.model.clone(),
            stop_reason: StopReason::ToolUse,
            usage: Usage::ZERO,
            error_message: None,
            timestamp: 2,
        };
        let (m2, _) = step_agent(m1, AgentInput::StreamFinished(assistant));
        let (m3, _) = step_agent(
            m2,
            AgentInput::FollowUp(AgentMessage::user_text("follow later", 3)),
        );
        let (m4, _) = step_agent(
            m3,
            AgentInput::Steer(AgentMessage::user_text("steer now!", 4)),
        );

        // Chỉ c1 chạy xong thì steering chiếm quyền, bỏ c2.
        let (m5, eff5) = step_agent(
            m4,
            AgentInput::ToolBatchCompleted {
                outcomes: vec![ToolCallOutcome {
                    source_index: 0,
                    tool_call_id: "c1".to_string(),
                    tool_name: "read".to_string(),
                    content: vec![ContentBlock::text("ok")],
                    is_error: false,
                    terminate: false,
                }],
            },
        );
        assert_eq!(m5.phase, AgentPhase::WaitingForLlm);
        assert!(m5.steering_queue.is_empty());
        assert_eq!(m5.follow_up_queue.len(), 1);
        let call_msgs = eff5
            .into_iter()
            .find_map(|e| match e {
                AgentEffect::CallLlm { messages, .. } => Some(messages),
                _ => None,
            })
            .expect("must call llm with steered message");
        assert!(call_msgs.iter().any(|m| {
            match m {
                Message::User(u) => u
                    .content
                    .iter()
                    .any(|b| matches!(b, ContentBlock::Text { text, .. } if text == "steer now!")),
                _ => false,
            }
        }));
    }

    #[test]
    fn test_14_step_agent_parallel_emits_completion_order_commits_source_order() {
        let model = sample_openai_spec();
        let machine = AgentMachine::new(
            model.clone(),
            core_tool_declarations(),
            ToolExecutionMode::Parallel,
            QueueMode::OneAtATime,
            QueueMode::OneAtATime,
        );
        let (m1, _) = step_agent(
            machine,
            AgentInput::UserPrompt(vec![AgentMessage::user_text("go", 1)]),
        );
        let assistant = AssistantMessage {
            content: vec![
                ContentBlock::ToolCall {
                    id: "first".to_string(),
                    name: "read".to_string(),
                    args_json: "{}".to_string(),
                    thought_signature: None,
                },
                ContentBlock::ToolCall {
                    id: "second".to_string(),
                    name: "write".to_string(),
                    args_json: "{}".to_string(),
                    thought_signature: None,
                },
            ],
            model: model.model,
            stop_reason: StopReason::ToolUse,
            usage: Usage::ZERO,
            error_message: None,
            timestamp: 2,
        };
        let (m2, _) = step_agent(m1, AgentInput::StreamFinished(assistant));
        let (m3, eff) = step_agent(
            m2,
            AgentInput::ToolBatchCompleted {
                outcomes: vec![
                    ToolCallOutcome {
                        source_index: 1,
                        tool_call_id: "second".to_string(),
                        tool_name: "write".to_string(),
                        content: vec![ContentBlock::text("done2")],
                        is_error: false,
                        terminate: true,
                    },
                    ToolCallOutcome {
                        source_index: 0,
                        tool_call_id: "first".to_string(),
                        tool_name: "read".to_string(),
                        content: vec![ContentBlock::text("done1")],
                        is_error: false,
                        terminate: true,
                    },
                ],
            },
        );

        let end_ids: Vec<String> = eff
            .iter()
            .filter_map(|e| match e {
                AgentEffect::EmitEvent(AgentEvent::ToolExecutionEnd { id, .. }) => Some(id.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(end_ids, vec!["second", "first"]);

        let committed_ids: Vec<String> = m3
            .messages
            .iter()
            .filter_map(|m| match m {
                AgentMessage::Llm(Message::ToolResult(tr)) => Some(tr.tool_call_id.clone()),
                _ => None,
            })
            .collect();
        assert_eq!(committed_ids, vec!["first", "second"]);
        // Toàn bộ tool đều `terminate: true` => dừng mà không gọi LLM tiếp.
        assert_eq!(m3.phase, AgentPhase::Idle);
    }

    #[test]
    fn test_15_step_agent_length_stop_rejects_truncated_tool_calls() {
        let model = sample_openai_spec();
        let machine = AgentMachine::new(
            model.clone(),
            core_tool_declarations(),
            ToolExecutionMode::Parallel,
            QueueMode::OneAtATime,
            QueueMode::OneAtATime,
        );
        let (m1, _) = step_agent(
            machine,
            AgentInput::UserPrompt(vec![AgentMessage::user_text("edit", 1)]),
        );
        let truncated_assistant = AssistantMessage {
            content: vec![ContentBlock::ToolCall {
                id: "trunc_1".to_string(),
                name: "edit".to_string(),
                args_json: "{\"path\":\"a.rs\",\"edits\":[{\"oldText\":\"x".to_string(),
                thought_signature: None,
            }],
            model: model.model,
            stop_reason: StopReason::Length,
            usage: Usage::ZERO,
            error_message: None,
            timestamp: 2,
        };
        let (m2, eff) = step_agent(m1, AgentInput::StreamFinished(truncated_assistant));
        assert!(
            !eff.iter()
                .any(|e| matches!(e, AgentEffect::ExecuteTools { .. }))
        );
        assert_eq!(m2.phase, AgentPhase::WaitingForLlm);
        assert!(m2.messages.iter().any(|m| matches!(
            m,
            AgentMessage::Llm(Message::ToolResult(tr)) if tr.tool_call_id == "trunc_1" && tr.is_error
        )));
    }

    #[test]
    fn test_16_session_tree_immutable_branch_and_reset_leaf() {
        let t0 = SessionTree::new(SessionHeader {
            version: CURRENT_SESSION_VERSION,
            id: "s1".to_string(),
            timestamp: "t0".to_string(),
            cwd: "/".to_string(),
            parent_session: None,
        });
        let t1 = t0
            .append(
                EntryId("a".to_string()),
                "t1",
                EntryPayload::Message(AgentMessage::user_text("root", 1)),
            )
            .unwrap();
        let t2 = t1
            .append(
                EntryId("b".to_string()),
                "t2",
                EntryPayload::Message(AgentMessage::user_text("branch1", 2)),
            )
            .unwrap();
        let t3 = t2
            .branch(&EntryId("a".to_string()))
            .unwrap()
            .append(
                EntryId("c".to_string()),
                "t3",
                EntryPayload::Message(AgentMessage::user_text("branch2", 3)),
            )
            .unwrap();
        // t2 bất biến hoàn toàn sau khi t3 rẽ nhánh.
        assert_eq!(t2.active_path().len(), 2);
        assert_eq!(
            t3.active_path()
                .into_iter()
                .map(|e| e.id.0.as_str())
                .collect::<Vec<_>>(),
            vec!["a", "c"]
        );
        let t_reset = t3.reset_leaf();
        assert!(t_reset.leaf().is_none());
        assert!(t_reset.active_path().is_empty());
    }

    #[test]
    fn test_17_session_tree_context_edit_branch_local_and_latest_wins() {
        let t = SessionTree::new(SessionHeader {
            version: CURRENT_SESSION_VERSION,
            id: "s".to_string(),
            timestamp: "t0".to_string(),
            cwd: "/".to_string(),
            parent_session: None,
        })
        .append(
            EntryId("u1".to_string()),
            "t1",
            EntryPayload::Message(AgentMessage::user_text("old text", 1)),
        )
        .unwrap()
        .append(
            EntryId("u2".to_string()),
            "t2",
            EntryPayload::Message(AgentMessage::user_text("keep me", 2)),
        )
        .unwrap()
        .append(
            EntryId("ce1".to_string()),
            "t3",
            EntryPayload::ContextEdit {
                target_id: EntryId("u1".to_string()),
                replacement: ContextReplacement::ReplaceText("v1".to_string()),
            },
        )
        .unwrap()
        .append(
            EntryId("ce2".to_string()),
            "t4",
            EntryPayload::ContextEdit {
                target_id: EntryId("u1".to_string()),
                replacement: ContextReplacement::Omit,
            },
        )
        .unwrap();

        let proj = t.project_context();
        assert_eq!(proj.messages.len(), 1);
        assert_eq!(proj.messages[0], AgentMessage::user_text("keep me", 2));

        // Nhánh khác không có ce2 => thấy u1 bản gốc.
        let other_branch = t.branch(&EntryId("u2".to_string())).unwrap();
        assert_eq!(other_branch.project_context().messages.len(), 2);
    }

    #[test]
    fn test_18_session_tree_jsonl_v3_roundtrip_and_v1_v2_migration() {
        let t = SessionTree::new(SessionHeader {
            version: CURRENT_SESSION_VERSION,
            id: "sess_rt".to_string(),
            timestamp: "2026-12-07T00:00:00Z".to_string(),
            cwd: "/proj".to_string(),
            parent_session: None,
        })
        .append(
            EntryId("n1".to_string()),
            "2026-12-07T00:00:01Z",
            EntryPayload::ThinkingLevelChange("high".to_string()),
        )
        .unwrap()
        .append(
            EntryId("n2".to_string()),
            "2026-12-07T00:00:02Z",
            EntryPayload::ModelChange {
                provider: "openai".to_string(),
                model_id: "gpt-5.2".to_string(),
            },
        )
        .unwrap()
        .append(
            EntryId("n3".to_string()),
            "2026-12-07T00:00:03Z",
            EntryPayload::Message(AgentMessage::user_text("hello \"pi\"\nline2", 3)),
        )
        .unwrap()
        .append(
            EntryId("n4".to_string()),
            "2026-12-07T00:00:04Z",
            EntryPayload::Label {
                target_id: EntryId("n3".to_string()),
                label: Some("checkpoint-1".to_string()),
            },
        )
        .unwrap();

        let jsonl = t.to_jsonl();
        let decoded = SessionTree::from_jsonl(&jsonl).unwrap();
        assert_eq!(decoded, t);
        assert_eq!(
            decoded.label_of(&EntryId("n3".to_string())),
            Some("checkpoint-1")
        );

        // Di trú v1 -> v3
        let v1_jsonl = concat!(
            r#"{"type":"session","id":"legacy","timestamp":"2025-01-01","cwd":"/"}"#,
            "\n",
            r#"{"type":"message","timestamp":"2025-01-01","message":{"role":"hookMessage","customType":"ext","content":"hi"}}"#
        );
        let migrated = SessionTree::from_jsonl(v1_jsonl).unwrap();
        assert_eq!(migrated.header().version, CURRENT_SESSION_VERSION);
        assert!(matches!(
            &migrated.entries()[0].payload,
            EntryPayload::Message(AgentMessage::Custom { .. })
        ));
    }

    #[test]
    fn test_19_session_tree_create_branched_session_rechains_labels() {
        let t = SessionTree::new(SessionHeader {
            version: CURRENT_SESSION_VERSION,
            id: "root".to_string(),
            timestamp: "t0".to_string(),
            cwd: "/".to_string(),
            parent_session: None,
        })
        .append(
            EntryId("e1".to_string()),
            "t1",
            EntryPayload::Message(AgentMessage::user_text("u1", 1)),
        )
        .unwrap()
        .append(
            EntryId("lbl1".to_string()),
            "t2",
            EntryPayload::Label {
                target_id: EntryId("e1".to_string()),
                label: Some("bookmark".to_string()),
            },
        )
        .unwrap()
        .append(
            EntryId("e2".to_string()),
            "t3",
            EntryPayload::Message(AgentMessage::user_text("u2", 2)),
        )
        .unwrap();

        let branched = t
            .create_branched_session(&EntryId("e2".to_string()), "child_sess", "t4")
            .unwrap();
        assert_eq!(
            branched.label_of(&EntryId("e1".to_string())),
            Some("bookmark")
        );
        let e2 = branched.get(&EntryId("e2".to_string())).unwrap();
        assert_eq!(e2.parent_id, Some(EntryId("e1".to_string())));
    }

    #[test]
    fn test_20_find_cut_point_never_cuts_at_tool_result_and_detects_split_turn() {
        let model = sample_claude_ref();
        let make_msg = |id: &str, msg: AgentMessage| SessionEntry {
            id: EntryId(id.to_string()),
            parent_id: None,
            timestamp: "t".to_string(),
            payload: EntryPayload::Message(msg),
        };
        let entries = vec![
            make_msg("0", AgentMessage::user_text("start turn", 1)),
            make_msg(
                "1",
                AgentMessage::Llm(Message::Assistant(AssistantMessage {
                    content: vec![ContentBlock::ToolCall {
                        id: "tc1".to_string(),
                        name: "read".to_string(),
                        args_json: "{}".to_string(),
                        thought_signature: None,
                    }],
                    model: model.clone(),
                    stop_reason: StopReason::ToolUse,
                    usage: Usage::ZERO,
                    error_message: None,
                    timestamp: 2,
                })),
            ),
            make_msg(
                "2",
                AgentMessage::Llm(Message::ToolResult(ToolResultMessage {
                    tool_call_id: "tc1".to_string(),
                    tool_name: "read".to_string(),
                    content: vec![ContentBlock::text("A".repeat(400))],
                    is_error: false,
                    timestamp: 3,
                })),
            ),
            make_msg(
                "3",
                AgentMessage::Llm(Message::Assistant(AssistantMessage {
                    content: vec![ContentBlock::text("B".repeat(200))],
                    model,
                    stop_reason: StopReason::Stop,
                    usage: Usage::ZERO,
                    error_message: None,
                    timestamp: 4,
                })),
            ),
        ];

        // keep_recent_tokens = 120 => chạm vào entry 2 (ToolResult ~100 tokens + entry 3 ~50 tokens),
        // nhưng KHÔNG ĐƯỢC cắt tại ToolResult (index 2); phải chọn điểm cắt hợp lệ tiếp theo (index 3),
        // đồng thời nhận diện đây là split turn của user entry 0!
        let cut = find_cut_point(&entries, 0, entries.len(), 120);
        assert_ne!(cut.first_kept_entry_index, 2);
        assert_eq!(cut.first_kept_entry_index, 3);
        assert!(cut.is_split_turn);
        assert_eq!(cut.turn_start_index, Some(0));
    }

    #[test]
    fn test_21_lca_common_ancestor_abandoned_branch_and_file_ops_monoid() {
        let model = sample_claude_ref();
        let t = SessionTree::new(SessionHeader {
            version: CURRENT_SESSION_VERSION,
            id: "lca".to_string(),
            timestamp: "t".to_string(),
            cwd: "/".to_string(),
            parent_session: None,
        })
        .append(
            EntryId("root".to_string()),
            "t1",
            EntryPayload::Message(AgentMessage::user_text("init", 1)),
        )
        .unwrap()
        .append(
            EntryId("a1".to_string()),
            "t2",
            EntryPayload::Message(AgentMessage::Llm(Message::Assistant(AssistantMessage {
                content: vec![ContentBlock::ToolCall {
                    id: "c1".to_string(),
                    name: "read".to_string(),
                    args_json: r#"{"path":"src/a.rs"}"#.to_string(),
                    thought_signature: None,
                }],
                model: model.clone(),
                stop_reason: StopReason::ToolUse,
                usage: Usage::ZERO,
                error_message: None,
                timestamp: 2,
            }))),
        )
        .unwrap()
        .append(
            EntryId("a2".to_string()),
            "t3",
            EntryPayload::Message(AgentMessage::Llm(Message::Assistant(AssistantMessage {
                content: vec![ContentBlock::ToolCall {
                    id: "c2".to_string(),
                    name: "edit".to_string(),
                    args_json: r#"{"path":"src/a.rs"}"#.to_string(),
                    thought_signature: None,
                }],
                model,
                stop_reason: StopReason::ToolUse,
                usage: Usage::ZERO,
                error_message: None,
                timestamp: 3,
            }))),
        )
        .unwrap()
        .branch(&EntryId("root".to_string()))
        .unwrap()
        .append(
            EntryId("b1".to_string()),
            "t4",
            EntryPayload::Message(AgentMessage::user_text("other branch", 4)),
        )
        .unwrap();

        let (lca, abandoned) =
            t.abandoned_branch(&EntryId("a2".to_string()), Some(&EntryId("b1".to_string())));
        assert_eq!(lca, Some(EntryId("root".to_string())));
        assert_eq!(
            abandoned
                .iter()
                .map(|e| e.id.0.as_str())
                .collect::<Vec<_>>(),
            vec!["a1", "a2"]
        );

        let ops = t.collect_branch_file_ops(&abandoned);
        let (read_only, modified) = ops.compute_lists();
        // src/a.rs vừa read vừa edit => chỉ nằm trong modified!
        assert!(read_only.is_empty());
        assert_eq!(modified, vec!["src/a.rs"]);

        // Luật Vị nhóm FileOps
        let f1 = FileOps {
            read: BTreeSet::from(["r1".to_string()]),
            written: BTreeSet::new(),
            edited: BTreeSet::new(),
        };
        let f2 = FileOps {
            read: BTreeSet::new(),
            written: BTreeSet::from(["w1".to_string()]),
            edited: BTreeSet::new(),
        };
        assert_eq!(FileOps::empty().combine(&f1), f1);
        assert_eq!(f1.combine(&f2), f2.combine(&f1));
    }

    #[test]
    fn test_22_four_core_tools_bom_crlf_fuzzy_edit_and_rejections() {
        let mut fs = InMemoryFsOps::new();
        fs.insert_text(
            "win.rs",
            "\u{FEFF}fn greet() {\r\n    let s = “hello”;   \r\n}\r\n",
        );
        let res = execute_core_tool(
            &mut fs,
            "edit",
            r#"{"path":"win.rs","edits":[{"oldText":"let s = \"hello\";\n}","newText":"let s = \"pi\";\n}"}]}"#,
            "/",
        )
        .unwrap();
        assert!(!res.is_error);
        let updated = fs.read_utf8("win.rs").unwrap();
        assert!(updated.starts_with('\u{FEFF}'));
        assert!(updated.contains("let s = \"pi\";\r\n}\r\n"));

        // Chồng lấn => từ chối
        let overlap = apply_edits_preserving_bom_and_crlf(
            "abcdef",
            &[
                EditItem {
                    old_text: "abcd".to_string(),
                    new_text: "X".to_string(),
                },
                EditItem {
                    old_text: "cdef".to_string(),
                    new_text: "Y".to_string(),
                },
            ],
            "test.txt",
        );
        assert!(matches!(overlap, Err(ToolOpError::OverlappingEdits { .. })));

        // Trùng lặp => từ chối
        let dup = apply_edits_preserving_bom_and_crlf(
            "foo\nfoo\n",
            &[EditItem {
                old_text: "foo".to_string(),
                new_text: "bar".to_string(),
            }],
            "test.txt",
        );
        assert!(matches!(
            dup,
            Err(ToolOpError::DuplicateOccurrence { occurrences: 2, .. })
        ));
    }

    #[test]
    fn test_23_truncation_head_and_tail_invariants() {
        let long_line = "x".repeat(100);
        let h = truncate_head(&long_line, 2000, 50);
        assert!(h.truncated && h.first_line_exceeds_limit && h.content.is_empty());

        let many = (1..=10)
            .map(|i| format!("line-{i}"))
            .collect::<Vec<_>>()
            .join("\n");
        let t = truncate_tail(&many, 3, 1024);
        assert!(t.truncated);
        assert_eq!(t.truncated_by, Some(TruncationCause::Lines));
        assert_eq!(t.content, "line-8\nline-9\nline-10");
    }

    #[test]
    fn test_24_system_prompt_sections_and_diff_patch() {
        let mut s1 = SystemPromptInput {
            cwd: "C:\\proj\\pi".to_string(),
            selected_tools: vec!["read".to_string(), "bash".to_string()],
            ..Default::default()
        };
        s1.tool_snippets
            .insert("read".to_string(), "Read file".to_string());
        let sec1 = build_system_prompt_sections(&s1).unwrap();
        assert!(sec1["rules"].contains("Use bash for file operations like ls, rg, find"));
        assert_eq!(sec1["cwd"], "<cwd>\nC:/proj/pi\n</cwd>");

        let mut s2 = s1.clone();
        s2.addendum = Some("Strict FP".to_string());
        let sec2 = build_system_prompt_sections(&s2).unwrap();
        let patch = diff_system_prompt_sections(&sec1, &sec2).unwrap();
        assert_eq!(patch.len(), 1);
        assert!(patch.contains_key("addendum"));
    }

    #[test]
    fn test_25_extension_control_flow_and_restore_system_messages() {
        let mut runner = ExtensionRunner::new();
        runner.add_tool_call_hook(Box::new(|call| {
            if call.tool_name == "bash" {
                ControlFlow::Break(ToolCallBlockVerdict {
                    reason: "denied".to_string(),
                    terminate: true,
                })
            } else {
                ControlFlow::Continue(call)
            }
        }));
        runner.add_tool_call_hook(Box::new(|_| unreachable!("must short-circuit on Break")));
        let verdict = runner.run_tool_call_hooks(ToolCallHookInput {
            tool_call_id: "1".to_string(),
            tool_name: "bash".to_string(),
            args_json: "{}".to_string(),
        });
        assert!(matches!(verdict, ControlFlow::Break(v) if v.reason == "denied"));

        let sys1 = AgentMessage::Llm(Message::System(SystemMessage {
            content: "sys".to_string(),
            sections: BTreeMap::new(),
            tools_added: core_tool_declarations(),
            tools_removed: Vec::new(),
            timestamp: 0,
        }));
        let u1 = AgentMessage::user_text("u1", 1);
        let u2 = AgentMessage::user_text("u2", 2);
        let original = vec![sys1.clone(), u1.clone(), u2.clone()];

        // Không đổi => giữ nguyên mảng gốc
        let unchanged =
            restore_system_messages(&original, &[u1.clone(), u2.clone()], vec![u1, u2.clone()]);
        assert_eq!(unchanged, original);

        // Có cắt tỉa => tự động gắn lại SystemMessage đã replay ở đầu
        let pruned = restore_system_messages(
            &original,
            &[AgentMessage::user_text("u1", 1), u2.clone()],
            vec![u2],
        );
        assert_eq!(pruned.len(), 2);
        assert!(pruned[0].is_system());
    }

    #[test]
    fn test_26_tui_diff_screen_equivalence_law_exhaustive_cases() {
        let cases: Vec<(Vec<&str>, Vec<&str>, usize, bool)> = vec![
            (vec![], vec![], 0, false),
            (vec![], vec!["a", "b"], 0, false),
            (vec!["a", "b"], vec![], 0, false),
            (vec!["a", "b", "c"], vec!["a", "b", "c"], 0, false),
            (vec!["a", "b", "c"], vec!["a", "X", "c"], 0, false),
            (vec!["a", "b", "c"], vec!["a", "X", "c"], 2, false), // first < viewport_top => FullRedraw
            (vec!["a", "b", "c"], vec!["a", "X", "c"], 0, true),  // width_changed => FullRedraw
            (vec!["a", "b"], vec!["a", "b", "c", "d"], 0, false),
            (vec!["a", "b", "c", "d"], vec!["a", "b"], 0, false),
            (vec!["a", "b", "c"], vec!["a", ""], 0, false),
            (vec!["a", "b", "c"], vec!["a", "", ""], 0, false),
            (vec!["a", "b", "c"], vec!["a", "b", ""], 0, false),
            (vec!["h", "s1", "f"], vec!["h", "s2", "f", "g"], 1, false),
            (vec!["h", "s1", "f", "g"], vec!["h", "s2", "f"], 1, false),
        ];

        for (p, n, top, wc) in cases {
            let prev: Vec<String> = p.into_iter().map(str::to_string).collect();
            let next: Vec<String> = n.into_iter().map(str::to_string).collect();
            let ops = diff_screen(&prev, &next, top, wc);
            let rendered = apply_ops(&prev, &ops);
            assert_eq!(
                rendered, next,
                "Framebuffer equivalence failed for prev={prev:?} next={next:?} top={top} wc={wc}"
            );
        }
    }

    #[test]
    fn test_27_tui_spinner_one_line_diff_zero_full_redraw_and_sync_output() {
        let prev = vec![
            "title".to_string(),
            "spinner: [|] working".to_string(),
            "footer".to_string(),
        ];
        let next = vec![
            "title".to_string(),
            "spinner: [/] working".to_string(),
            "footer".to_string(),
        ];
        let ops = diff_screen(&prev, &next, 0, false);
        let mut term = MockTerminal::from_lines(&prev);
        term.apply_ops(&ops);
        assert_eq!(term.lines(), next.as_slice());
        assert_eq!(term.full_redraw_count(), 0);
        assert_eq!(term.dirty_lines_written(), 1);
        assert!(term.is_sync_balanced());
        assert!(term.raw_ansi().starts_with("\x1b[?2026h"));
        assert!(term.raw_ansi().ends_with("\x1b[?2026l"));
    }

    #[test]
    fn test_28_tui_scrollback_safety_forces_full_redraw_when_above_viewport() {
        let prev = vec![
            "scrollback-0".to_string(),
            "scrollback-1".to_string(),
            "visible-2".to_string(),
            "visible-3".to_string(),
        ];
        let next = vec![
            "scrollback-0-edited".to_string(),
            "scrollback-1".to_string(),
            "visible-2".to_string(),
            "visible-3".to_string(),
        ];
        let ops = diff_screen(&prev, &next, 2, false);
        let mut term = MockTerminal::from_lines(&prev);
        term.apply_ops(&ops);
        assert_eq!(term.full_redraw_count(), 1);
        assert_eq!(term.scrollback_clears(), 1);
        assert_eq!(term.lines(), next.as_slice());
    }

    #[test]
    fn test_29_tui_cursor_marker_extracted_and_stripped_from_ansi() {
        let prev = vec!["title".to_string(), "input: ".to_string()];
        let mut next = vec![
            "title".to_string(),
            format!("input: \x1b[32mabc\x1b[0m{CURSOR_MARKER}def"),
        ];
        let (ops, pos) = diff_screen_with_cursor(&prev, &mut next, 0, 24, false);
        assert_eq!(pos, Some((1, "input: abc".len())));
        assert!(!next[1].contains(CURSOR_MARKER));
        let encoded = encode_term_ops(&ops);
        assert!(!encoded.contains(CURSOR_MARKER));
        assert!(encoded.contains("\x1b[11G"));
    }

    #[test]
    fn test_30_convert_to_llm_excludes_bash_when_flagged() {
        let msgs = vec![
            AgentMessage::BashExecution {
                command: "ls".to_string(),
                output: "a".to_string(),
                exit_code: 0,
                exclude_from_context: true,
                timestamp: 1,
            },
            AgentMessage::BranchSummary {
                summary: "sum".to_string(),
                from_id: "e1".to_string(),
                timestamp: 2,
            },
        ];
        let llm = convert_to_llm(&msgs);
        assert_eq!(llm.len(), 1);
        assert_eq!(llm[0].role_name(), "user");
    }

    #[test]
    fn test_31_usage_monoid_associativity_and_identity() {
        let u1 = Usage {
            input: 10,
            output: 20,
            cache_read: 5,
            cache_write: 2,
        };
        let u2 = Usage {
            input: 3,
            output: 7,
            cache_read: 1,
            cache_write: 4,
        };
        let u3 = Usage {
            input: 8,
            output: 9,
            cache_read: 0,
            cache_write: 1,
        };
        assert_eq!(Usage::ZERO.combine(u1), u1);
        assert_eq!(u1.combine(Usage::ZERO), u1);
        assert_eq!(u1.combine(u2).combine(u3), u1.combine(u2.combine(u3)));
    }

    #[test]
    fn test_32_should_compact_boundary_conditions() {
        let s = CompactionSettings {
            enabled: true,
            reserve_tokens: 1000,
            keep_recent_tokens: 500,
        };
        assert!(!should_compact(9000, 10_000, s));
        assert!(should_compact(9001, 10_000, s));
        let disabled = CompactionSettings {
            enabled: false,
            ..s
        };
        assert!(!should_compact(9999, 10_000, disabled));
    }

    #[test]
    fn test_33_json_codec_escapes_and_roundtrips_special_chars() {
        let mut map = BTreeMap::new();
        map.insert("k\n\"1".to_string(), JsonValue::Str("v\t\\2".to_string()));
        map.insert(
            "arr".to_string(),
            JsonValue::Array(vec![
                JsonValue::Int(-42),
                JsonValue::Bool(true),
                JsonValue::Null,
            ]),
        );
        let val = JsonValue::Object(map);
        let serialized = val.to_json_string();
        let parsed = parse_json(&serialized).unwrap();
        assert_eq!(parsed, val);
    }

    #[test]
    fn test_34_session_tree_compaction_projection_drops_older_summarized_entries() {
        let t = SessionTree::new(SessionHeader {
            version: CURRENT_SESSION_VERSION,
            id: "comp".to_string(),
            timestamp: "t0".to_string(),
            cwd: "/".to_string(),
            parent_session: None,
        })
        .append(
            EntryId("e1".to_string()),
            "t1",
            EntryPayload::Message(AgentMessage::user_text("old-1", 1)),
        )
        .unwrap()
        .append(
            EntryId("e2".to_string()),
            "t2",
            EntryPayload::Message(AgentMessage::user_text("kept-2", 2)),
        )
        .unwrap()
        .append(
            EntryId("c1".to_string()),
            "t3",
            EntryPayload::Compaction {
                summary: "summary-until-e1".to_string(),
                first_kept_entry_id: EntryId("e2".to_string()),
                tokens_before: 5000,
                file_ops: FileOps::empty(),
                system_snapshot: None,
            },
        )
        .unwrap()
        .append(
            EntryId("e3".to_string()),
            "t4",
            EntryPayload::Message(AgentMessage::user_text("after-3", 3)),
        )
        .unwrap();

        let proj = t.project_context();
        assert_eq!(proj.messages.len(), 3);
        assert!(matches!(
            proj.messages[0],
            AgentMessage::CompactionSummary { .. }
        ));
        assert_eq!(proj.messages[1], AgentMessage::user_text("kept-2", 2));
        assert_eq!(proj.messages[2], AgentMessage::user_text("after-3", 3));
    }

    #[test]
    fn test_35_end_to_end_runner_succeeds_deterministically() {
        let r1 = run_pi_end_to_end_summary().unwrap();
        let r2 = run_pi_end_to_end_summary().unwrap();
        assert_eq!(r1, r2);
        assert!(r1.contains("full_redraws=0"));
        assert!(r1.contains("roundtrip_ok=true"));
        assert!(r1.contains("guarded_has_sys=true"));
    }

    #[test]
    fn test_36_custom_section_name_validation_rejects_preamble_or_uppercase() {
        let mut input = SystemPromptInput {
            cwd: "/".to_string(),
            ..Default::default()
        };
        input
            .custom_sections
            .insert("BadName".to_string(), "x".to_string());
        assert!(build_system_prompt_sections(&input).is_err());

        let mut input2 = SystemPromptInput {
            cwd: "/".to_string(),
            ..Default::default()
        };
        input2
            .custom_sections
            .insert("preamble".to_string(), "x".to_string());
        assert!(build_system_prompt_sections(&input2).is_err());
    }

    #[test]
    fn test_37_step_agent_follow_up_drains_only_after_idle_boundary() {
        let model = sample_openai_spec();
        let m0 = AgentMachine::new(
            model.clone(),
            core_tool_declarations(),
            ToolExecutionMode::Sequential,
            QueueMode::OneAtATime,
            QueueMode::OneAtATime,
        );
        let (m1, _) = step_agent(
            m0,
            AgentInput::UserPrompt(vec![AgentMessage::user_text("q1", 1)]),
        );
        let (m2, _) = step_agent(m1, AgentInput::FollowUp(AgentMessage::user_text("q2", 2)));
        let stop_msg = AssistantMessage {
            content: vec![ContentBlock::text("ans1")],
            model: model.model.clone(),
            stop_reason: StopReason::Stop,
            usage: Usage::ZERO,
            error_message: None,
            timestamp: 3,
        };
        let (m3, eff3) = step_agent(m2, AgentInput::StreamFinished(stop_msg.clone()));
        assert_eq!(m3.phase, AgentPhase::WaitingForLlm);
        assert!(m3.follow_up_queue.is_empty());
        assert!(
            eff3.iter()
                .any(|e| matches!(e, AgentEffect::CallLlm { .. }))
        );

        let (m4, eff4) = step_agent(m3, AgentInput::StreamFinished(stop_msg));
        assert_eq!(m4.phase, AgentPhase::Idle);
        assert!(eff4.iter().any(|e| matches!(e, AgentEffect::Idle)));
    }

    #[test]
    fn test_38_tui_framebuffer_equivalence_property_grid() {
        let mut seed: u64 = 0x9e37_79b9_7f4a_7c15;
        let mut next_u64 = || -> u64 {
            seed ^= seed >> 12;
            seed ^= seed << 25;
            seed ^= seed >> 27;
            seed.wrapping_mul(0x2545_f491_4f6c_dd1d)
        };
        let vocab = ["", "hdr", "line-A", "spin-/", "spin-|", "tail"];
        for _ in 0..80 {
            let plen = (next_u64() % 7) as usize;
            let nlen = (next_u64() % 7) as usize;
            let prev: Vec<String> = (0..plen)
                .map(|_| vocab[(next_u64() % vocab.len() as u64) as usize].to_string())
                .collect();
            let next: Vec<String> = (0..nlen)
                .map(|_| vocab[(next_u64() % vocab.len() as u64) as usize].to_string())
                .collect();
            let top = (next_u64() % 5) as usize;
            let wc = (next_u64() % 2) == 1;
            let ops = diff_screen(&prev, &next, top, wc);
            assert_eq!(apply_ops(&prev, &ops), next);
        }
    }

    #[test]
    fn test_39_core_tools_read_offset_limit_and_unknown_tool() {
        let mut fs = InMemoryFsOps::new();
        fs.insert_text("a.txt", "l1\nl2\nl3\nl4");
        let r = execute_core_tool(
            &mut fs,
            "read",
            r#"{"path":"a.txt","offset":2,"limit":2}"#,
            "/",
        )
        .unwrap();
        assert_eq!(r.output_text, "l2\nl3");

        let unknown = execute_core_tool(&mut fs, "grep", "{}", "/");
        assert!(matches!(unknown, Err(ToolOpError::UnknownTool(_))));
    }

    #[test]
    fn test_40_collapse_system_messages_preserves_order_of_conversation() {
        let tools = core_tool_declarations();
        let msgs = vec![
            Message::System(SystemMessage {
                content: "base".to_string(),
                sections: BTreeMap::from([("rules".to_string(), Some("r1".to_string()))]),
                tools_added: vec![tools[0].clone()],
                tools_removed: Vec::new(),
                timestamp: 1,
            }),
            Message::User(UserMessage {
                content: vec![ContentBlock::text("u1")],
                timestamp: 2,
            }),
            Message::System(SystemMessage {
                content: "extra".to_string(),
                sections: BTreeMap::from([("rules".to_string(), Some("r2".to_string()))]),
                tools_added: vec![tools[1].clone()],
                tools_removed: vec!["read".to_string()],
                timestamp: 3,
            }),
        ];
        let collapsed = collapse_system_messages(&msgs);
        assert_eq!(collapsed.len(), 2);
        if let Message::System(s) = &collapsed[0] {
            assert_eq!(s.content, "base\n\nextra");
            assert_eq!(s.sections.get("rules"), Some(&Some("r2".to_string())));
            assert_eq!(s.tools_added.len(), 1);
            assert_eq!(s.tools_added[0].name, "write");
        } else {
            panic!("expected leading system message");
        }
    }

    #[test]
    fn test_41_session_tree_get_tree_hierarchy_and_labels() {
        let t = SessionTree::new(SessionHeader {
            version: CURRENT_SESSION_VERSION,
            id: "tree".to_string(),
            timestamp: "t0".to_string(),
            cwd: "/".to_string(),
            parent_session: None,
        })
        .append(
            EntryId("r".to_string()),
            "t1",
            EntryPayload::Message(AgentMessage::user_text("root", 1)),
        )
        .unwrap()
        .append(
            EntryId("c1".to_string()),
            "t2",
            EntryPayload::Message(AgentMessage::user_text("b1", 2)),
        )
        .unwrap()
        .branch(&EntryId("r".to_string()))
        .unwrap()
        .append(
            EntryId("c2".to_string()),
            "t3",
            EntryPayload::Message(AgentMessage::user_text("b2", 3)),
        )
        .unwrap()
        .append(
            EntryId("l1".to_string()),
            "t4",
            EntryPayload::Label {
                target_id: EntryId("c2".to_string()),
                label: Some("main".to_string()),
            },
        )
        .unwrap();

        let roots = t.get_tree();
        assert_eq!(roots.len(), 1);
        assert_eq!(roots[0].children.len(), 2);
        assert_eq!(roots[0].children[1].label.as_deref(), Some("main"));
    }

    #[test]
    fn test_42_core_tools_write_bash_nonzero_and_legacy_edit_shim() {
        let mut fs = InMemoryFsOps::new();
        execute_core_tool(
            &mut fs,
            "write",
            r#"{"path":"x.txt","content":"hi v1"}"#,
            "/",
        )
        .unwrap();
        execute_core_tool(
            &mut fs,
            "edit",
            r#"{"path":"x.txt","oldText":"v1","newText":"v2"}"#,
            "/",
        )
        .unwrap();
        assert_eq!(fs.read_utf8("x.txt").unwrap(), "hi v2");

        fs.register_bash("fail-cmd", 2, "stderr boom");
        let b = execute_core_tool(&mut fs, "bash", r#"{"command":"fail-cmd"}"#, "/").unwrap();
        assert!(b.is_error);
        assert_eq!(b.output_text, "stderr boom");
    }

    #[test]
    fn test_43_extension_runner_tool_result_and_context_hooks_chain() {
        let mut runner = ExtensionRunner::new();
        runner.add_tool_result_hook(Box::new(|mut r| {
            r.details.push_str("|h1");
            ControlFlow::Continue(r)
        }));
        runner.add_tool_result_hook(Box::new(|mut r| {
            r.is_error = true;
            ControlFlow::Break(r)
        }));
        runner.add_tool_result_hook(Box::new(|_| unreachable!("must stop after Break")));
        let out = runner.run_tool_result_hooks(ToolResultHookData {
            tool_call_id: "1".to_string(),
            tool_name: "read".to_string(),
            content: vec![ContentBlock::text("data")],
            details: "ok".to_string(),
            is_error: false,
        });
        assert!(out.is_error);
        assert_eq!(out.details, "ok|h1");

        runner.add_context_hook(Box::new(|msgs| {
            ControlFlow::Continue(msgs.into_iter().rev().take(1).collect())
        }));
        let sys = AgentMessage::Llm(Message::System(SystemMessage {
            content: "sys-keep".to_string(),
            sections: BTreeMap::new(),
            tools_added: core_tool_declarations(),
            tools_removed: Vec::new(),
            timestamp: 0,
        }));
        let res = runner.run_context_hooks(vec![
            sys,
            AgentMessage::user_text("old", 1),
            AgentMessage::user_text("latest", 2),
        ]);
        assert_eq!(res.len(), 2);
        assert!(res[0].is_system());
        assert_eq!(res[1], AgentMessage::user_text("latest", 2));
    }

    #[test]
    fn test_44_declare_tool_changes_emits_delta_only_when_tools_differ() {
        let tools = core_tool_declarations();
        let initial = declare_tool_changes(&[], &tools, &[AgentMessage::user_text("hi", 1)], 10);
        assert_eq!(initial.len(), 2);
        assert!(initial[0].is_system());

        let unchanged =
            declare_tool_changes(&initial, &tools, &[AgentMessage::user_text("next", 2)], 11);
        assert_eq!(unchanged.len(), 1);
        assert!(!unchanged[0].is_system());

        let subset = vec![tools[0].clone(), tools[3].clone()];
        let removed =
            declare_tool_changes(&initial, &subset, &[AgentMessage::user_text("drop", 3)], 12);
        assert_eq!(removed.len(), 2);
        if let AgentMessage::Llm(Message::System(s)) = &removed[0] {
            assert_eq!(s.tools_removed, vec!["edit", "write"]);
        } else {
            panic!("expected system tool delta");
        }
    }

    #[test]
    fn test_45_context_edit_rejects_off_branch_and_non_editable_targets() {
        let t = SessionTree::new(SessionHeader {
            version: CURRENT_SESSION_VERSION,
            id: "err".to_string(),
            timestamp: "t0".to_string(),
            cwd: "/".to_string(),
            parent_session: None,
        })
        .append(
            EntryId("tc".to_string()),
            "t1",
            EntryPayload::ThinkingLevelChange("high".to_string()),
        )
        .unwrap()
        .append(
            EntryId("u1".to_string()),
            "t2",
            EntryPayload::Message(AgentMessage::user_text("on b1", 2)),
        )
        .unwrap();

        let non_edit = t.append(
            EntryId("ce1".to_string()),
            "t3",
            EntryPayload::ContextEdit {
                target_id: EntryId("tc".to_string()),
                replacement: ContextReplacement::Omit,
            },
        );
        assert!(matches!(non_edit, Err(SessionError::NonEditableEntry(_))));

        let b2 = t
            .branch(&EntryId("tc".to_string()))
            .unwrap()
            .append(
                EntryId("u2".to_string()),
                "t4",
                EntryPayload::Message(AgentMessage::user_text("on b2", 4)),
            )
            .unwrap();
        let off_branch = b2.append(
            EntryId("ce2".to_string()),
            "t5",
            EntryPayload::ContextEdit {
                target_id: EntryId("u1".to_string()),
                replacement: ContextReplacement::Omit,
            },
        );
        assert!(matches!(
            off_branch,
            Err(SessionError::TargetNotOnActiveBranch(_))
        ));
    }
}
