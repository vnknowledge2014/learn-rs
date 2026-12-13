#![forbid(unsafe_code)]

//! Chương 121: Từ một lời gọi LLM đến vòng lặp tác tử và sổ đăng ký công cụ định kiểu.
//! Chuyển thể thuần `std` (0 crate ngoài) từ Modules 00–03 của `jiminelee/agent-harness-course` (MIT).

pub use crate::engine::{
    AgentConfig, AgentLoop, AgentOutcome, BaselineReport, StepRecord, run_baseline,
};
pub use crate::json::{JsonError, JsonValue, parse_json};
#[cfg(not(target_arch = "wasm32"))]
pub use crate::provider::OllamaTcpProvider;
pub use crate::provider::{
    LlmProvider, LlmResponse, Message, MockLlmProvider, ProviderError, Role, ToolCall, ToolSchema,
    decode_chunked_body, parse_http_response,
};
pub use crate::tools::{
    CalculatorTool, TextStatsTool, Tool, ToolError, ToolRegistry, UnitConvertTool, eval_math_expr,
};

pub mod json {
    //! Bộ phân tích và tuần tự hóa JSON RFC-8259 thuần `std`, dùng `BTreeMap` để khóa luôn tất định.

    use std::collections::BTreeMap;
    use std::fmt;

    #[derive(Debug, Clone, PartialEq)]
    pub enum JsonValue {
        Null,
        Bool(bool),
        Number(f64),
        String(String),
        Array(Vec<JsonValue>),
        Object(BTreeMap<String, JsonValue>),
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct JsonError {
        pub pos: usize,
        pub message: String,
    }

    impl fmt::Display for JsonError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "JSON error at byte {}: {}", self.pos, self.message)
        }
    }

    impl std::error::Error for JsonError {}

    impl JsonValue {
        pub fn object(entries: Vec<(&str, JsonValue)>) -> Self {
            let mut map = BTreeMap::new();
            for (k, v) in entries {
                map.insert(k.to_string(), v);
            }
            Self::Object(map)
        }

        pub fn array(items: Vec<JsonValue>) -> Self {
            Self::Array(items)
        }

        pub fn as_str(&self) -> Option<&str> {
            match self {
                Self::String(s) => Some(s.as_str()),
                _ => None,
            }
        }

        pub fn as_f64(&self) -> Option<f64> {
            match self {
                Self::Number(n) => Some(*n),
                _ => None,
            }
        }

        pub fn as_i64(&self) -> Option<i64> {
            match self {
                Self::Number(n) if n.is_finite() && n.fract() == 0.0 => {
                    if *n >= i64::MIN as f64 && *n <= i64::MAX as f64 {
                        Some(*n as i64)
                    } else {
                        None
                    }
                }
                _ => None,
            }
        }

        pub fn as_bool(&self) -> Option<bool> {
            match self {
                Self::Bool(b) => Some(*b),
                _ => None,
            }
        }

        pub fn as_array(&self) -> Option<&[JsonValue]> {
            match self {
                Self::Array(a) => Some(a.as_slice()),
                _ => None,
            }
        }

        pub fn as_object(&self) -> Option<&BTreeMap<String, JsonValue>> {
            match self {
                Self::Object(o) => Some(o),
                _ => None,
            }
        }

        pub fn get(&self, key: &str) -> Option<&JsonValue> {
            match self {
                Self::Object(map) => map.get(key),
                _ => None,
            }
        }

        pub fn get_index(&self, index: usize) -> Option<&JsonValue> {
            match self {
                Self::Array(arr) => arr.get(index),
                _ => None,
            }
        }

        pub fn to_json_string(&self) -> String {
            let mut out = String::new();
            write_compact(self, &mut out);
            out
        }
    }

    impl fmt::Display for JsonValue {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str(&self.to_json_string())
        }
    }

    pub fn escape_json_string(s: &str, out: &mut String) {
        out.push('"');
        for ch in s.chars() {
            match ch {
                '"' => out.push_str("\\\""),
                '\\' => out.push_str("\\\\"),
                '\u{08}' => out.push_str("\\b"),
                '\u{0C}' => out.push_str("\\f"),
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                '\t' => out.push_str("\\t"),
                c if (c as u32) < 0x20 => {
                    use std::fmt::Write;
                    let _ = write!(out, "\\u{:04x}", c as u32);
                }
                c => out.push(c),
            }
        }
        out.push('"');
    }

    fn write_compact(val: &JsonValue, out: &mut String) {
        match val {
            JsonValue::Null => out.push_str("null"),
            JsonValue::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            JsonValue::Number(n) => {
                if !n.is_finite() {
                    out.push_str("null");
                } else if n.fract() == 0.0 && *n >= -1e15 && *n <= 1e15 {
                    let i = *n as i64;
                    out.push_str(&i.to_string());
                } else {
                    out.push_str(&n.to_string());
                }
            }
            JsonValue::String(s) => escape_json_string(s, out),
            JsonValue::Array(arr) => {
                out.push('[');
                for (i, item) in arr.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    write_compact(item, out);
                }
                out.push(']');
            }
            JsonValue::Object(map) => {
                out.push('{');
                for (i, (k, v)) in map.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    escape_json_string(k, out);
                    out.push(':');
                    write_compact(v, out);
                }
                out.push('}');
            }
        }
    }

    pub fn parse_json(input: &str) -> Result<JsonValue, JsonError> {
        let mut p = Parser {
            bytes: input.as_bytes(),
            pos: 0,
            depth: 0,
        };
        let value = p.parse_value()?;
        p.skip_ws();
        if p.pos != p.bytes.len() {
            return Err(p.err("trailing characters after JSON value"));
        }
        Ok(value)
    }

    struct Parser<'a> {
        bytes: &'a [u8],
        pos: usize,
        depth: usize,
    }

    impl<'a> Parser<'a> {
        fn err(&self, msg: &str) -> JsonError {
            JsonError {
                pos: self.pos,
                message: msg.to_string(),
            }
        }

        fn skip_ws(&mut self) {
            while self.pos < self.bytes.len()
                && matches!(self.bytes[self.pos], b' ' | b'\t' | b'\n' | b'\r')
            {
                self.pos += 1;
            }
        }

        fn peek(&self) -> Option<u8> {
            self.bytes.get(self.pos).copied()
        }

        fn next_byte(&mut self) -> Option<u8> {
            let b = self.peek()?;
            self.pos += 1;
            Some(b)
        }

        fn parse_value(&mut self) -> Result<JsonValue, JsonError> {
            if self.depth >= 128 {
                return Err(self.err("JSON nesting depth exceeded 128"));
            }
            self.skip_ws();
            match self.peek() {
                Some(b'n') => self.parse_literal(b"null", JsonValue::Null),
                Some(b't') => self.parse_literal(b"true", JsonValue::Bool(true)),
                Some(b'f') => self.parse_literal(b"false", JsonValue::Bool(false)),
                Some(b'"') => self.parse_string().map(JsonValue::String),
                Some(b'[') => self.parse_array(),
                Some(b'{') => self.parse_object(),
                Some(b'-') | Some(b'0'..=b'9') => self.parse_number(),
                Some(b) => Err(self.err(&format!("unexpected byte '{}'", b as char))),
                None => Err(self.err("unexpected end of JSON input")),
            }
        }

        fn parse_literal(
            &mut self,
            expected: &[u8],
            val: JsonValue,
        ) -> Result<JsonValue, JsonError> {
            if self.bytes[self.pos..].starts_with(expected) {
                self.pos += expected.len();
                Ok(val)
            } else {
                Err(self.err("invalid literal"))
            }
        }

        fn parse_string(&mut self) -> Result<String, JsonError> {
            if self.next_byte() != Some(b'"') {
                return Err(self.err("expected opening quote"));
            }
            let mut out = String::new();
            while let Some(b) = self.next_byte() {
                match b {
                    b'"' => return Ok(out),
                    b'\\' => match self.next_byte() {
                        Some(b'"') => out.push('"'),
                        Some(b'\\') => out.push('\\'),
                        Some(b'/') => out.push('/'),
                        Some(b'b') => out.push('\u{08}'),
                        Some(b'f') => out.push('\u{0C}'),
                        Some(b'n') => out.push('\n'),
                        Some(b'r') => out.push('\r'),
                        Some(b't') => out.push('\t'),
                        Some(b'u') => {
                            let code = self.parse_hex4()?;
                            if (0xD800..=0xDBFF).contains(&code) {
                                if !self.bytes[self.pos..].starts_with(b"\\u") {
                                    return Err(self.err("missing low surrogate escape"));
                                }
                                self.pos += 2;
                                let low = self.parse_hex4()?;
                                if !(0xDC00..=0xDFFF).contains(&low) {
                                    return Err(self.err("invalid low surrogate"));
                                }
                                let cp = 0x10000
                                    + (((code as u32 - 0xD800) << 10) | (low as u32 - 0xDC00));
                                let ch = char::from_u32(cp)
                                    .ok_or_else(|| self.err("invalid unicode scalar"))?;
                                out.push(ch);
                            } else {
                                let ch = char::from_u32(code as u32)
                                    .ok_or_else(|| self.err("invalid unicode scalar"))?;
                                out.push(ch);
                            }
                        }
                        _ => return Err(self.err("invalid escape sequence")),
                    },
                    c if c < 0x20 => return Err(self.err("unescaped control character")),
                    first if first < 0x80 => out.push(first as char),
                    first => {
                        let start = self.pos - 1;
                        let width = utf8_char_width(first)
                            .ok_or_else(|| self.err("invalid UTF-8 lead byte"))?;
                        let end = start + width;
                        if end > self.bytes.len() {
                            return Err(self.err("truncated UTF-8 sequence"));
                        }
                        let s = std::str::from_utf8(&self.bytes[start..end])
                            .map_err(|_| self.err("invalid UTF-8 sequence"))?;
                        out.push_str(s);
                        self.pos = end;
                    }
                }
            }
            Err(self.err("unterminated JSON string"))
        }

        fn parse_hex4(&mut self) -> Result<u16, JsonError> {
            if self.pos + 4 > self.bytes.len() {
                return Err(self.err("truncated unicode escape"));
            }
            let slice = std::str::from_utf8(&self.bytes[self.pos..self.pos + 4])
                .map_err(|_| self.err("non-UTF8 unicode escape"))?;
            self.pos += 4;
            u16::from_str_radix(slice, 16).map_err(|_| self.err("invalid hex in unicode escape"))
        }

        fn parse_number(&mut self) -> Result<JsonValue, JsonError> {
            let start = self.pos;
            if self.peek() == Some(b'-') {
                self.pos += 1;
            }
            match self.peek() {
                Some(b'0') => self.pos += 1,
                Some(b'1'..=b'9') => {
                    while matches!(self.peek(), Some(b'0'..=b'9')) {
                        self.pos += 1;
                    }
                }
                _ => return Err(self.err("invalid JSON number")),
            }
            if self.peek() == Some(b'.') {
                self.pos += 1;
                if !matches!(self.peek(), Some(b'0'..=b'9')) {
                    return Err(self.err("expected digits after decimal point"));
                }
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.pos += 1;
                }
            }
            if matches!(self.peek(), Some(b'e' | b'E')) {
                self.pos += 1;
                if matches!(self.peek(), Some(b'+' | b'-')) {
                    self.pos += 1;
                }
                if !matches!(self.peek(), Some(b'0'..=b'9')) {
                    return Err(self.err("expected digits in exponent"));
                }
                while matches!(self.peek(), Some(b'0'..=b'9')) {
                    self.pos += 1;
                }
            }
            let raw = std::str::from_utf8(&self.bytes[start..self.pos])
                .map_err(|_| self.err("invalid UTF-8 in number"))?;
            let n: f64 = raw
                .parse()
                .map_err(|_| self.err("failed to parse JSON number"))?;
            if !n.is_finite() {
                return Err(self.err("non-finite JSON number"));
            }
            Ok(JsonValue::Number(n))
        }

        fn parse_array(&mut self) -> Result<JsonValue, JsonError> {
            self.depth += 1;
            self.pos += 1; // '['
            self.skip_ws();
            let mut items = Vec::new();
            if self.peek() == Some(b']') {
                self.pos += 1;
                self.depth -= 1;
                return Ok(JsonValue::Array(items));
            }
            loop {
                items.push(self.parse_value()?);
                self.skip_ws();
                match self.next_byte() {
                    Some(b',') => continue,
                    Some(b']') => {
                        self.depth -= 1;
                        return Ok(JsonValue::Array(items));
                    }
                    _ => {
                        self.depth -= 1;
                        return Err(self.err("expected ',' or ']' in array"));
                    }
                }
            }
        }

        fn parse_object(&mut self) -> Result<JsonValue, JsonError> {
            self.depth += 1;
            self.pos += 1; // '{'
            self.skip_ws();
            let mut map = BTreeMap::new();
            if self.peek() == Some(b'}') {
                self.pos += 1;
                self.depth -= 1;
                return Ok(JsonValue::Object(map));
            }
            loop {
                self.skip_ws();
                if self.peek() != Some(b'"') {
                    self.depth -= 1;
                    return Err(self.err("expected string key in object"));
                }
                let key = self.parse_string()?;
                self.skip_ws();
                if self.next_byte() != Some(b':') {
                    self.depth -= 1;
                    return Err(self.err("expected ':' after object key"));
                }
                let val = self.parse_value()?;
                map.insert(key, val);
                self.skip_ws();
                match self.next_byte() {
                    Some(b',') => continue,
                    Some(b'}') => {
                        self.depth -= 1;
                        return Ok(JsonValue::Object(map));
                    }
                    _ => {
                        self.depth -= 1;
                        return Err(self.err("expected ',' or '}' in object"));
                    }
                }
            }
        }
    }

    fn utf8_char_width(b: u8) -> Option<usize> {
        if b < 0x80 {
            Some(1)
        } else if (b & 0xE0) == 0xC0 {
            Some(2)
        } else if (b & 0xF0) == 0xE0 {
            Some(3)
        } else if (b & 0xF8) == 0xF0 {
            Some(4)
        } else {
            None
        }
    }
}

pub mod provider {
    //! Trừu tượng `LlmProvider`, lịch sử hội thoại, `MockLlmProvider` ngoại tuyến
    //! và `OllamaTcpProvider` gọi trực tiếp `http://127.0.0.1:11434/v1/chat/completions` bằng `TcpStream`.

    use crate::json::{JsonValue, parse_json};
    use std::collections::VecDeque;
    use std::fmt;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Role {
        System,
        User,
        Assistant,
        Tool,
    }

    impl Role {
        pub fn as_str(&self) -> &'static str {
            match self {
                Self::System => "system",
                Self::User => "user",
                Self::Assistant => "assistant",
                Self::Tool => "tool",
            }
        }
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct ToolCall {
        pub id: String,
        pub name: String,
        pub arguments: JsonValue,
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct Message {
        pub role: Role,
        pub content: String,
        pub tool_call_id: Option<String>,
        pub tool_calls: Vec<ToolCall>,
    }

    impl Message {
        pub fn system(content: impl Into<String>) -> Self {
            Self {
                role: Role::System,
                content: content.into(),
                tool_call_id: None,
                tool_calls: Vec::new(),
            }
        }

        pub fn user(content: impl Into<String>) -> Self {
            Self {
                role: Role::User,
                content: content.into(),
                tool_call_id: None,
                tool_calls: Vec::new(),
            }
        }

        pub fn assistant_text(content: impl Into<String>) -> Self {
            Self {
                role: Role::Assistant,
                content: content.into(),
                tool_call_id: None,
                tool_calls: Vec::new(),
            }
        }

        pub fn assistant_tool_calls(content: impl Into<String>, tool_calls: Vec<ToolCall>) -> Self {
            Self {
                role: Role::Assistant,
                content: content.into(),
                tool_call_id: None,
                tool_calls,
            }
        }

        pub fn tool_result(tool_call_id: impl Into<String>, content: impl Into<String>) -> Self {
            Self {
                role: Role::Tool,
                content: content.into(),
                tool_call_id: Some(tool_call_id.into()),
                tool_calls: Vec::new(),
            }
        }

        pub fn to_json(&self) -> JsonValue {
            let mut pairs = vec![
                ("role", JsonValue::String(self.role.as_str().to_string())),
                ("content", JsonValue::String(self.content.clone())),
            ];
            if let Some(id) = &self.tool_call_id {
                pairs.push(("tool_call_id", JsonValue::String(id.clone())));
            }
            if !self.tool_calls.is_empty() {
                let calls = self
                    .tool_calls
                    .iter()
                    .map(|tc| {
                        JsonValue::object(vec![
                            ("id", JsonValue::String(tc.id.clone())),
                            ("type", JsonValue::String("function".to_string())),
                            (
                                "function",
                                JsonValue::object(vec![
                                    ("name", JsonValue::String(tc.name.clone())),
                                    (
                                        "arguments",
                                        JsonValue::String(tc.arguments.to_json_string()),
                                    ),
                                ]),
                            ),
                        ])
                    })
                    .collect();
                pairs.push(("tool_calls", JsonValue::array(calls)));
            }
            JsonValue::object(pairs)
        }
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct ToolSchema {
        pub name: String,
        pub description: String,
        pub parameters: JsonValue,
    }

    impl ToolSchema {
        pub fn to_openai_json(&self) -> JsonValue {
            JsonValue::object(vec![
                ("type", JsonValue::String("function".to_string())),
                (
                    "function",
                    JsonValue::object(vec![
                        ("name", JsonValue::String(self.name.clone())),
                        ("description", JsonValue::String(self.description.clone())),
                        ("parameters", self.parameters.clone()),
                    ]),
                ),
            ])
        }
    }

    #[derive(Debug, Clone, PartialEq)]
    pub struct LlmResponse {
        pub content: Option<String>,
        pub tool_calls: Vec<ToolCall>,
        pub finish_reason: String,
    }

    impl LlmResponse {
        pub fn text(content: impl Into<String>) -> Self {
            Self {
                content: Some(content.into()),
                tool_calls: Vec::new(),
                finish_reason: "stop".to_string(),
            }
        }

        pub fn with_tool_calls(tool_calls: Vec<ToolCall>) -> Self {
            Self {
                content: None,
                tool_calls,
                finish_reason: "tool_calls".to_string(),
            }
        }
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum ProviderError {
        EmptyScript,
        InvalidResponse(String),
        Network(String),
        HttpStatus(u16, String),
    }

    impl fmt::Display for ProviderError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::EmptyScript => write!(f, "mock provider queue exhausted"),
                Self::InvalidResponse(msg) => write!(f, "invalid provider response: {msg}"),
                Self::Network(msg) => write!(f, "network error: {msg}"),
                Self::HttpStatus(code, body) => write!(f, "HTTP {code}: {body}"),
            }
        }
    }

    impl std::error::Error for ProviderError {}

    pub trait LlmProvider {
        fn chat(
            &mut self,
            messages: &[Message],
            tools: &[ToolSchema],
        ) -> Result<LlmResponse, ProviderError>;
    }

    /// Mô phỏng ngoại tuyến tất định cho kiểm thử và môi trường WASM.
    #[derive(Debug, Default)]
    pub struct MockLlmProvider {
        responses: VecDeque<LlmResponse>,
        pub recorded_requests: Vec<Vec<Message>>,
        pub recorded_tool_names: Vec<Vec<String>>,
    }

    impl MockLlmProvider {
        pub fn new(responses: Vec<LlmResponse>) -> Self {
            Self {
                responses: responses.into_iter().collect(),
                recorded_requests: Vec::new(),
                recorded_tool_names: Vec::new(),
            }
        }
    }

    impl LlmProvider for MockLlmProvider {
        fn chat(
            &mut self,
            messages: &[Message],
            tools: &[ToolSchema],
        ) -> Result<LlmResponse, ProviderError> {
            self.recorded_requests.push(messages.to_vec());
            self.recorded_tool_names
                .push(tools.iter().map(|t| t.name.clone()).collect());
            self.responses.pop_front().ok_or(ProviderError::EmptyScript)
        }
    }

    pub fn decode_chunked_body(raw: &[u8]) -> Result<Vec<u8>, ProviderError> {
        let mut idx = 0;
        let mut out = Vec::new();
        while idx < raw.len() {
            let line_end = find_crlf(&raw[idx..])
                .ok_or_else(|| ProviderError::InvalidResponse("malformed chunk size".into()))?;
            let size_line = std::str::from_utf8(&raw[idx..idx + line_end])
                .map_err(|_| ProviderError::InvalidResponse("non-utf8 chunk size".into()))?;
            let hex_part = size_line.split(';').next().unwrap_or("").trim();
            let chunk_len = usize::from_str_radix(hex_part, 16)
                .map_err(|_| ProviderError::InvalidResponse("invalid chunk hex size".into()))?;
            idx += line_end + 2;
            if chunk_len == 0 {
                return Ok(out);
            }
            if idx + chunk_len > raw.len() {
                return Err(ProviderError::InvalidResponse(
                    "truncated chunk data".into(),
                ));
            }
            out.extend_from_slice(&raw[idx..idx + chunk_len]);
            idx += chunk_len;
            if raw[idx..].starts_with(b"\r\n") {
                idx += 2;
            }
        }
        Err(ProviderError::InvalidResponse(
            "missing terminating zero chunk".into(),
        ))
    }

    fn find_crlf(slice: &[u8]) -> Option<usize> {
        slice.windows(2).position(|w| w == b"\r\n")
    }

    pub fn parse_http_response(raw: &[u8]) -> Result<(u16, String), ProviderError> {
        let header_end = raw
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .ok_or_else(|| {
                ProviderError::InvalidResponse("missing HTTP header terminator".into())
            })?;
        let head = std::str::from_utf8(&raw[..header_end])
            .map_err(|_| ProviderError::InvalidResponse("non-utf8 HTTP headers".into()))?;
        let mut lines = head.split("\r\n");
        let status_line = lines
            .next()
            .ok_or_else(|| ProviderError::InvalidResponse("missing status line".into()))?;
        let status_code: u16 = status_line
            .split_whitespace()
            .nth(1)
            .and_then(|s| s.parse().ok())
            .ok_or_else(|| ProviderError::InvalidResponse("invalid HTTP status code".into()))?;

        let mut is_chunked = false;
        for line in lines {
            if let Some((k, v)) = line.split_once(':')
                && k.trim().eq_ignore_ascii_case("transfer-encoding")
                && v.to_ascii_lowercase().contains("chunked")
            {
                is_chunked = true;
            }
        }

        let body_bytes = &raw[header_end + 4..];
        let decoded = if is_chunked {
            decode_chunked_body(body_bytes)?
        } else {
            body_bytes.to_vec()
        };
        let body = String::from_utf8(decoded)
            .map_err(|_| ProviderError::InvalidResponse("non-utf8 HTTP body".into()))?;
        Ok((status_code, body))
    }

    pub fn parse_openai_chat_completion(body: &str) -> Result<LlmResponse, ProviderError> {
        let root = parse_json(body)
            .map_err(|e| ProviderError::InvalidResponse(format!("JSON parse: {e}")))?;
        let choice = root
            .get("choices")
            .and_then(JsonValue::as_array)
            .and_then(|arr| arr.first())
            .ok_or_else(|| ProviderError::InvalidResponse("missing choices[0]".into()))?;
        let msg = choice
            .get("message")
            .ok_or_else(|| ProviderError::InvalidResponse("missing choices[0].message".into()))?;
        let finish_reason = choice
            .get("finish_reason")
            .and_then(JsonValue::as_str)
            .unwrap_or("stop")
            .to_string();
        let content = msg
            .get("content")
            .and_then(JsonValue::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);

        let mut tool_calls = Vec::new();
        if let Some(raw_calls) = msg.get("tool_calls").and_then(JsonValue::as_array) {
            for (idx, tc) in raw_calls.iter().enumerate() {
                let id = tc
                    .get("id")
                    .and_then(JsonValue::as_str)
                    .map(ToString::to_string)
                    .unwrap_or_else(|| format!("call_{idx}"));
                let func = tc.get("function").ok_or_else(|| {
                    ProviderError::InvalidResponse("missing tool_call.function".into())
                })?;
                let name = func
                    .get("name")
                    .and_then(JsonValue::as_str)
                    .ok_or_else(|| ProviderError::InvalidResponse("missing function.name".into()))?
                    .to_string();
                let arguments = match func.get("arguments") {
                    Some(JsonValue::String(s)) => {
                        parse_json(s).unwrap_or_else(|_| JsonValue::object(vec![]))
                    }
                    Some(other) => other.clone(),
                    None => JsonValue::object(vec![]),
                };
                tool_calls.push(ToolCall {
                    id,
                    name,
                    arguments,
                });
            }
        }
        Ok(LlmResponse {
            content,
            tool_calls,
            finish_reason,
        })
    }

    /// Khách HTTP/1.1 thuần `std` nói chuyện trực tiếp với Ollama `/v1/chat/completions`.
    #[cfg(not(target_arch = "wasm32"))]
    pub struct OllamaTcpProvider {
        pub host_port: String,
        pub model: String,
        pub timeout_secs: u64,
    }

    #[cfg(not(target_arch = "wasm32"))]
    impl OllamaTcpProvider {
        pub fn new(model: impl Into<String>) -> Self {
            Self {
                host_port: "127.0.0.1:11434".to_string(),
                model: model.into(),
                timeout_secs: 60,
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    impl LlmProvider for OllamaTcpProvider {
        fn chat(
            &mut self,
            messages: &[Message],
            tools: &[ToolSchema],
        ) -> Result<LlmResponse, ProviderError> {
            use std::io::{Read, Write};
            use std::net::TcpStream;
            use std::time::Duration;

            let msg_json = JsonValue::array(messages.iter().map(Message::to_json).collect());
            let mut req_pairs = vec![
                ("model", JsonValue::String(self.model.clone())),
                ("stream", JsonValue::Bool(false)),
                ("messages", msg_json),
            ];
            if !tools.is_empty() {
                req_pairs.push((
                    "tools",
                    JsonValue::array(tools.iter().map(ToolSchema::to_openai_json).collect()),
                ));
            }
            let payload = JsonValue::object(req_pairs).to_json_string();

            let mut stream = TcpStream::connect(&self.host_port)
                .map_err(|e| ProviderError::Network(format!("{}: {e}", self.host_port)))?;
            let timeout = Some(Duration::from_secs(self.timeout_secs));
            let _ = stream.set_read_timeout(timeout);
            let _ = stream.set_write_timeout(timeout);

            let http_req = format!(
                "POST /v1/chat/completions HTTP/1.1\r\nHost: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                self.host_port,
                payload.len(),
                payload
            );
            stream
                .write_all(http_req.as_bytes())
                .map_err(|e| ProviderError::Network(e.to_string()))?;

            let mut raw = Vec::new();
            stream
                .read_to_end(&mut raw)
                .map_err(|e| ProviderError::Network(e.to_string()))?;
            let (status, body) = parse_http_response(&raw)?;
            if !(200..300).contains(&status) {
                return Err(ProviderError::HttpStatus(status, body));
            }
            parse_openai_chat_completion(&body)
        }
    }
}

pub mod tools {
    //! Trait `Tool`, `ToolRegistry` và 3 công cụ định kiểu thuần `std` (kèm máy tính đệ quy xuống).

    use crate::json::JsonValue;
    use crate::provider::ToolSchema;
    use std::collections::{BTreeMap, BTreeSet};
    use std::fmt;

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum ToolError {
        NotFound(String),
        InvalidArguments(String),
        ExecutionFailed(String),
    }

    impl fmt::Display for ToolError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::NotFound(name) => write!(f, "unknown tool '{name}'"),
                Self::InvalidArguments(msg) => write!(f, "invalid arguments: {msg}"),
                Self::ExecutionFailed(msg) => write!(f, "execution failed: {msg}"),
            }
        }
    }

    impl std::error::Error for ToolError {}

    pub trait Tool {
        fn schema(&self) -> ToolSchema;
        fn execute(&self, args: &JsonValue) -> Result<String, ToolError>;
    }

    #[derive(Default)]
    pub struct ToolRegistry {
        tools: BTreeMap<String, Box<dyn Tool>>,
    }

    impl ToolRegistry {
        pub fn new() -> Self {
            Self::default()
        }

        pub fn with_defaults() -> Self {
            let mut reg = Self::new();
            reg.register(CalculatorTool);
            reg.register(UnitConvertTool);
            reg.register(TextStatsTool);
            reg
        }

        pub fn register<T: Tool + 'static>(&mut self, tool: T) {
            let name = tool.schema().name;
            self.tools.insert(name, Box::new(tool));
        }

        pub fn schemas(&self) -> Vec<ToolSchema> {
            self.tools.values().map(|t| t.schema()).collect()
        }

        pub fn names(&self) -> Vec<String> {
            self.tools.keys().cloned().collect()
        }

        pub fn dispatch_result(&self, name: &str, args: &JsonValue) -> Result<String, ToolError> {
            let tool = self
                .tools
                .get(name)
                .ok_or_else(|| ToolError::NotFound(name.to_string()))?;
            tool.execute(args)
        }

        /// Điều phối an toàn cho vòng lặp LLM: biến mọi lỗi thành thông điệp phản hồi thay vì panic.
        pub fn dispatch(&self, name: &str, args: &JsonValue) -> String {
            match self.dispatch_result(name, args) {
                Ok(output) => output,
                Err(err) => format!("Error [tool={name}]: {err}"),
            }
        }
    }

    /// Bộ phân tích biểu thức số học đệ quy xuống (+, -, *, /, %, ngoặc đơn) an toàn không dùng eval.
    pub fn eval_math_expr(expr: &str) -> Result<f64, ToolError> {
        let mut parser = MathParser {
            bytes: expr.as_bytes(),
            pos: 0,
            depth: 0,
        };
        let val = parser.parse_expr()?;
        parser.skip_ws();
        if parser.pos != parser.bytes.len() {
            return Err(ToolError::InvalidArguments(format!(
                "unexpected token '{}' at offset {}",
                parser.bytes[parser.pos] as char, parser.pos
            )));
        }
        if !val.is_finite() {
            return Err(ToolError::ExecutionFailed("result is non-finite".into()));
        }
        Ok(val)
    }

    struct MathParser<'a> {
        bytes: &'a [u8],
        pos: usize,
        depth: usize,
    }

    impl<'a> MathParser<'a> {
        fn skip_ws(&mut self) {
            while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
                self.pos += 1;
            }
        }

        fn peek(&self) -> Option<u8> {
            self.bytes.get(self.pos).copied()
        }

        fn parse_expr(&mut self) -> Result<f64, ToolError> {
            let mut lhs = self.parse_term()?;
            loop {
                self.skip_ws();
                match self.peek() {
                    Some(b'+') => {
                        self.pos += 1;
                        lhs += self.parse_term()?;
                    }
                    Some(b'-') => {
                        self.pos += 1;
                        lhs -= self.parse_term()?;
                    }
                    _ => return Ok(lhs),
                }
            }
        }

        fn parse_term(&mut self) -> Result<f64, ToolError> {
            let mut lhs = self.parse_factor()?;
            loop {
                self.skip_ws();
                match self.peek() {
                    Some(b'*') => {
                        self.pos += 1;
                        lhs *= self.parse_factor()?;
                    }
                    Some(b'/') => {
                        self.pos += 1;
                        let rhs = self.parse_factor()?;
                        if rhs == 0.0 {
                            return Err(ToolError::ExecutionFailed("division by zero".into()));
                        }
                        lhs /= rhs;
                    }
                    Some(b'%') => {
                        self.pos += 1;
                        let rhs = self.parse_factor()?;
                        if rhs == 0.0 {
                            return Err(ToolError::ExecutionFailed("modulo by zero".into()));
                        }
                        lhs %= rhs;
                    }
                    _ => return Ok(lhs),
                }
            }
        }

        fn parse_factor(&mut self) -> Result<f64, ToolError> {
            if self.depth >= 64 {
                return Err(ToolError::InvalidArguments(
                    "parenthesis nesting depth exceeded 64".into(),
                ));
            }
            self.skip_ws();
            match self.peek() {
                Some(b'+') => {
                    self.pos += 1;
                    self.parse_factor()
                }
                Some(b'-') => {
                    self.pos += 1;
                    Ok(-self.parse_factor()?)
                }
                Some(b'(') => {
                    self.pos += 1;
                    self.depth += 1;
                    let inner = self.parse_expr()?;
                    self.depth -= 1;
                    self.skip_ws();
                    if self.peek() != Some(b')') {
                        return Err(ToolError::InvalidArguments("missing closing ')'".into()));
                    }
                    self.pos += 1;
                    Ok(inner)
                }
                Some(b'0'..=b'9') | Some(b'.') => {
                    let start = self.pos;
                    let mut seen_dot = false;
                    while let Some(b) = self.peek() {
                        if b.is_ascii_digit() {
                            self.pos += 1;
                        } else if b == b'.' && !seen_dot {
                            seen_dot = true;
                            self.pos += 1;
                        } else {
                            break;
                        }
                    }
                    let slice = std::str::from_utf8(&self.bytes[start..self.pos])
                        .map_err(|_| ToolError::InvalidArguments("non-utf8 number".into()))?;
                    slice.parse::<f64>().map_err(|_| {
                        ToolError::InvalidArguments(format!("invalid number '{slice}'"))
                    })
                }
                Some(b) => Err(ToolError::InvalidArguments(format!(
                    "unexpected character '{}' in expression",
                    b as char
                ))),
                None => Err(ToolError::InvalidArguments(
                    "unexpected end of expression".into(),
                )),
            }
        }
    }

    pub struct CalculatorTool;

    impl Tool for CalculatorTool {
        fn schema(&self) -> ToolSchema {
            ToolSchema {
                name: "calculator".to_string(),
                description:
                    "Evaluate an arithmetic expression safely (+, -, *, /, %, parentheses)."
                        .to_string(),
                parameters: JsonValue::object(vec![
                    ("type", JsonValue::String("object".into())),
                    (
                        "properties",
                        JsonValue::object(vec![(
                            "expression",
                            JsonValue::object(vec![
                                ("type", JsonValue::String("string".into())),
                                (
                                    "description",
                                    JsonValue::String(
                                        "Arithmetic expression, e.g. (128 * 3) + 4".into(),
                                    ),
                                ),
                            ]),
                        )]),
                    ),
                    (
                        "required",
                        JsonValue::array(vec![JsonValue::String("expression".into())]),
                    ),
                ]),
            }
        }

        fn execute(&self, args: &JsonValue) -> Result<String, ToolError> {
            let expr = args
                .get("expression")
                .and_then(JsonValue::as_str)
                .ok_or_else(|| ToolError::InvalidArguments("missing string 'expression'".into()))?;
            let result = eval_math_expr(expr)?;
            if result.fract() == 0.0 && result.abs() <= 1e15 {
                Ok(format!("{}", result as i64))
            } else {
                Ok(format!("{result:.6}")
                    .trim_end_matches('0')
                    .trim_end_matches('.')
                    .to_string())
            }
        }
    }

    pub struct UnitConvertTool;

    impl UnitConvertTool {
        fn convert_value(val: f64, from: &str, to: &str) -> Result<f64, ToolError> {
            let f = from.to_ascii_lowercase();
            let t = to.to_ascii_lowercase();
            if f == t {
                return Ok(val);
            }
            // Nhiệt độ dùng chuyển đổi tuyến tính thay vì nhân hệ số đơn thuần.
            if matches!(f.as_str(), "c" | "f" | "k") && matches!(t.as_str(), "c" | "f" | "k") {
                let celsius = match f.as_str() {
                    "c" => val,
                    "f" => (val - 32.0) * 5.0 / 9.0,
                    "k" => val - 273.15,
                    _ => unreachable!(),
                };
                return Ok(match t.as_str() {
                    "c" => celsius,
                    "f" => celsius * 9.0 / 5.0 + 32.0,
                    "k" => celsius + 273.15,
                    _ => unreachable!(),
                });
            }

            const FACTORS: &[(&str, &str, f64)] = &[
                ("length", "mm", 0.001),
                ("length", "cm", 0.01),
                ("length", "m", 1.0),
                ("length", "km", 1000.0),
                ("length", "ft", 0.3048),
                ("length", "mi", 1609.344),
                ("mass", "g", 0.001),
                ("mass", "kg", 1.0),
                ("mass", "lb", 0.45359237),
                ("data", "b", 1.0),
                ("data", "kb", 1024.0),
                ("data", "mb", 1024.0 * 1024.0),
                ("data", "gb", 1024.0 * 1024.0 * 1024.0),
            ];
            let find_unit = |u: &str| -> Option<(&'static str, f64)> {
                FACTORS
                    .iter()
                    .find(|&&(_, name, _)| name == u)
                    .map(|&(cat, _, factor)| (cat, factor))
            };
            match (find_unit(&f), find_unit(&t)) {
                (Some((cat_a, fa)), Some((cat_b, fb))) if cat_a == cat_b => Ok(val * fa / fb),
                _ => Err(ToolError::InvalidArguments(format!(
                    "incompatible or unsupported units '{from}' -> '{to}'"
                ))),
            }
        }
    }

    impl Tool for UnitConvertTool {
        fn schema(&self) -> ToolSchema {
            ToolSchema {
                name: "unit_convert".to_string(),
                description: "Convert numeric values across length, mass, temperature (c/f/k), or data (b/kb/mb/gb)."
                    .to_string(),
                parameters: JsonValue::object(vec![
                    ("type", JsonValue::String("object".into())),
                    (
                        "properties",
                        JsonValue::object(vec![
                            ("value", JsonValue::object(vec![("type", JsonValue::String("number".into()))])),
                            ("from", JsonValue::object(vec![("type", JsonValue::String("string".into()))])),
                            ("to", JsonValue::object(vec![("type", JsonValue::String("string".into()))])),
                        ]),
                    ),
                    (
                        "required",
                        JsonValue::array(vec![
                            JsonValue::String("value".into()),
                            JsonValue::String("from".into()),
                            JsonValue::String("to".into()),
                        ]),
                    ),
                ]),
            }
        }

        fn execute(&self, args: &JsonValue) -> Result<String, ToolError> {
            let value = args
                .get("value")
                .and_then(JsonValue::as_f64)
                .ok_or_else(|| ToolError::InvalidArguments("missing numeric 'value'".into()))?;
            let from = args
                .get("from")
                .and_then(JsonValue::as_str)
                .ok_or_else(|| ToolError::InvalidArguments("missing string 'from'".into()))?;
            let to = args
                .get("to")
                .and_then(JsonValue::as_str)
                .ok_or_else(|| ToolError::InvalidArguments("missing string 'to'".into()))?;
            let out = Self::convert_value(value, from, to)?;
            if out.fract() == 0.0 && out.abs() <= 1e15 {
                Ok(format!("{} {}", out as i64, to))
            } else {
                Ok(format!("{out:.4} {to}"))
            }
        }
    }

    pub struct TextStatsTool;

    impl Tool for TextStatsTool {
        fn schema(&self) -> ToolSchema {
            ToolSchema {
                name: "text_stats".to_string(),
                description:
                    "Compute word count, character count, line count, and unique normalized words."
                        .to_string(),
                parameters: JsonValue::object(vec![
                    ("type", JsonValue::String("object".into())),
                    (
                        "properties",
                        JsonValue::object(vec![(
                            "text",
                            JsonValue::object(vec![("type", JsonValue::String("string".into()))]),
                        )]),
                    ),
                    (
                        "required",
                        JsonValue::array(vec![JsonValue::String("text".into())]),
                    ),
                ]),
            }
        }

        fn execute(&self, args: &JsonValue) -> Result<String, ToolError> {
            let text = args
                .get("text")
                .and_then(JsonValue::as_str)
                .ok_or_else(|| ToolError::InvalidArguments("missing string 'text'".into()))?;
            let words: Vec<&str> = text.split_whitespace().collect();
            let unique: BTreeSet<String> = words.iter().map(|w| w.to_ascii_lowercase()).collect();
            let lines = if text.is_empty() {
                0
            } else {
                text.lines().count()
            };
            Ok(JsonValue::object(vec![
                ("words", JsonValue::Number(words.len() as f64)),
                ("unique_words", JsonValue::Number(unique.len() as f64)),
                ("chars", JsonValue::Number(text.chars().count() as f64)),
                ("lines", JsonValue::Number(lines as f64)),
            ])
            .to_json_string())
        }
    }
}

pub mod engine {
    //! So sánh Baseline không vòng lặp (Module 00) với Vòng lặp Tác tử + Registry (Modules 01–03).

    use crate::provider::{LlmProvider, Message, ProviderError};
    use crate::tools::ToolRegistry;

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct BaselineReport {
        pub answer: String,
        pub had_tool_calls: bool,
        pub steps: usize,
    }

    /// Module 00: Gọi LLM đúng 1 lần, không cung cấp công cụ và không có vòng lặp tự sửa.
    pub fn run_baseline<P: LlmProvider>(
        provider: &mut P,
        system_prompt: &str,
        task: &str,
    ) -> Result<BaselineReport, ProviderError> {
        let msgs = vec![Message::system(system_prompt), Message::user(task)];
        let resp = provider.chat(&msgs, &[])?;
        let answer = resp
            .content
            .unwrap_or_else(|| "(không có câu trả lời trực tiếp)".to_string());
        Ok(BaselineReport {
            answer,
            had_tool_calls: !resp.tool_calls.is_empty(),
            steps: 1,
        })
    }

    #[derive(Debug, Clone)]
    pub struct AgentConfig {
        pub system_prompt: String,
        pub max_steps: usize,
    }

    impl Default for AgentConfig {
        fn default() -> Self {
            Self {
                system_prompt: "You are a precise engineering assistant. Use registered tools for math and unit conversion."
                    .to_string(),
                max_steps: 8,
            }
        }
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct StepRecord {
        pub step: usize,
        pub tool_calls: Vec<String>,
        pub tool_outputs: Vec<String>,
    }

    #[derive(Debug, Clone, PartialEq)]
    pub enum AgentOutcome {
        Completed {
            final_answer: String,
            steps_taken: usize,
            history: Vec<Message>,
            trace: Vec<StepRecord>,
        },
        MaxStepsExceeded {
            steps_taken: usize,
            history: Vec<Message>,
            last_message: String,
        },
    }

    pub struct AgentLoop<'a, P: LlmProvider> {
        provider: &'a mut P,
        registry: &'a ToolRegistry,
        config: AgentConfig,
    }

    impl<'a, P: LlmProvider> AgentLoop<'a, P> {
        pub fn new(provider: &'a mut P, registry: &'a ToolRegistry, config: AgentConfig) -> Self {
            Self {
                provider,
                registry,
                config,
            }
        }

        pub fn run(&mut self, user_task: &str) -> Result<AgentOutcome, ProviderError> {
            let mut history = vec![
                Message::system(&self.config.system_prompt),
                Message::user(user_task),
            ];
            let mut trace = Vec::new();
            let schemas = self.registry.schemas();
            let mut last_message = String::new();

            for step in 1..=self.config.max_steps {
                let resp = self.provider.chat(&history, &schemas)?;
                if resp.tool_calls.is_empty() {
                    let answer = resp.content.unwrap_or_default();
                    history.push(Message::assistant_text(&answer));
                    return Ok(AgentOutcome::Completed {
                        final_answer: answer,
                        steps_taken: step,
                        history,
                        trace,
                    });
                }

                let note = resp.content.clone().unwrap_or_default();
                if !note.is_empty() {
                    last_message = note.clone();
                }
                history.push(Message::assistant_tool_calls(note, resp.tool_calls.clone()));

                let mut step_calls = Vec::new();
                let mut step_outputs = Vec::new();
                for call in &resp.tool_calls {
                    let output = self.registry.dispatch(&call.name, &call.arguments);
                    step_calls.push(format!("{}({})", call.name, call.arguments));
                    step_outputs.push(output.clone());
                    history.push(Message::tool_result(&call.id, output));
                }
                trace.push(StepRecord {
                    step,
                    tool_calls: step_calls,
                    tool_outputs: step_outputs,
                });
            }

            Ok(AgentOutcome::MaxStepsExceeded {
                steps_taken: self.config.max_steps,
                history,
                last_message,
            })
        }
    }
}

fn demo_offline() {
    println!("=== Ch121: Baseline vs Typed Agent Loop & Tool Registry (Pure std) ===");
    let task = "Tính tổng RAM theo MB cho 4 worker mỗi worker 1.5 GB, rồi kiểm tra thống kê chuỗi kết quả.";

    // Module 00: Baseline một lần gọi, không công cụ.
    let mut baseline_mock = MockLlmProvider::new(vec![LlmResponse::text(
        "Ước lượng thô khoảng 6000 MB (không có công cụ để xác minh chính xác theo bội 1024).",
    )]);
    let base =
        run_baseline(&mut baseline_mock, "Helpful assistant", task).expect("baseline must succeed");
    println!("[M00 Baseline | steps={}] {}", base.steps, base.answer);

    // Modules 01-03: Vòng lặp tác tử đa bước với ToolRegistry định kiểu + xử lý lỗi công cụ lạ.
    let registry = ToolRegistry::with_defaults();
    let mut agent_mock = MockLlmProvider::new(vec![
        // Lượt 1: Mô hình thử gọi 1 công cụ không tồn tại và 1 phép tính thật để kiểm chứng hồi phục lỗi
        LlmResponse::with_tool_calls(vec![
            ToolCall {
                id: "call_1".into(),
                name: "nonexistent_tool".into(),
                arguments: JsonValue::object(vec![]),
            },
            ToolCall {
                id: "call_2".into(),
                name: "calculator".into(),
                arguments: JsonValue::object(vec![(
                    "expression",
                    JsonValue::String("4 * 1.5".into()),
                )]),
            },
        ]),
        // Lượt 2: Đổi 6 GB -> MB và đếm thống kê báo cáo ngắn
        LlmResponse::with_tool_calls(vec![
            ToolCall {
                id: "call_3".into(),
                name: "unit_convert".into(),
                arguments: JsonValue::object(vec![
                    ("value", JsonValue::Number(6.0)),
                    ("from", JsonValue::String("gb".into())),
                    ("to", JsonValue::String("mb".into())),
                ]),
            },
            ToolCall {
                id: "call_4".into(),
                name: "text_stats".into(),
                arguments: JsonValue::object(vec![(
                    "text",
                    JsonValue::String("4 workers require 6144 MB total RAM".into()),
                )]),
            },
        ]),
        // Lượt 3: Tổng hợp câu trả lời cuối
        LlmResponse::text(
            "Tổng dung lượng: 4 * 1.5 GB = 6 GB = 6144 MB (đã bỏ qua tool lỗi và dùng ToolRegistry chuẩn).",
        ),
    ]);

    let mut loop_engine = AgentLoop::new(&mut agent_mock, &registry, AgentConfig::default());
    match loop_engine.run(task).expect("agent loop must complete") {
        AgentOutcome::Completed {
            final_answer,
            steps_taken,
            trace,
            ..
        } => {
            println!("[M01-M03 AgentLoop | steps={steps_taken}]");
            for item in &trace {
                for (call, out) in item.tool_calls.iter().zip(item.tool_outputs.iter()) {
                    println!("  step {} -> {} => {}", item.step, call, out);
                }
            }
            println!("  final  -> {final_answer}");
        }
        AgentOutcome::MaxStepsExceeded { steps_taken, .. } => {
            println!("Agent hit max_steps={steps_taken}");
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    #[cfg(not(target_arch = "wasm32"))]
    if args.get(1).map(String::as_str) == Some("--ollama") {
        let model = args.get(2).map(String::as_str).unwrap_or("gemma4:e4b");
        let task = args
            .get(3)
            .map(String::as_str)
            .unwrap_or("Calculate (24 * 7) + 12 using calculator, then answer briefly.");
        let registry = ToolRegistry::with_defaults();
        let mut provider = OllamaTcpProvider::new(model);
        let mut loop_engine = AgentLoop::new(&mut provider, &registry, AgentConfig::default());
        match loop_engine.run(task) {
            Ok(AgentOutcome::Completed {
                final_answer,
                steps_taken,
                ..
            }) => println!("[Ollama {model} | steps={steps_taken}] {final_answer}"),
            Ok(AgentOutcome::MaxStepsExceeded { steps_taken, .. }) => {
                println!("Exceeded max_steps={steps_taken}")
            }
            Err(err) => eprintln!("Ollama provider error: {err}"),
        }
        return;
    }
    let _ = args;
    demo_offline();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::parse_openai_chat_completion;

    #[test]
    fn json_parses_primitives_arrays_and_nested_objects() {
        let raw =
            r#"{"ok":true,"n":-42.5,"empty":null,"arr":[1,2,"ba"],"nested":{"k":"v\n\"q\""}}"#;
        let v = parse_json(raw).expect("valid json");
        assert_eq!(v.get("ok").and_then(JsonValue::as_bool), Some(true));
        assert_eq!(v.get("n").and_then(JsonValue::as_f64), Some(-42.5));
        assert_eq!(v.get("empty"), Some(&JsonValue::Null));
        assert_eq!(
            v.get("arr")
                .and_then(|a| a.get_index(2))
                .and_then(JsonValue::as_str),
            Some("ba")
        );
        assert_eq!(
            v.get("nested")
                .and_then(|o| o.get("k"))
                .and_then(JsonValue::as_str),
            Some("v\n\"q\"")
        );
    }

    #[test]
    fn json_parses_unicode_surrogate_pair_and_deterministic_roundtrip() {
        let v = parse_json(r#"{"z":1,"a":"\uD83E\uDD80"}"#).expect("surrogate json");
        assert_eq!(v.get("a").and_then(JsonValue::as_str), Some("🦀"));
        assert_eq!(v.to_json_string(), r#"{"a":"🦀","z":1}"#);
        let back = parse_json(&v.to_json_string()).expect("roundtrip");
        assert_eq!(back, v);
    }

    #[test]
    fn json_rejects_trailing_garbage_and_depth_bomb() {
        assert!(parse_json("{\"a\":1} trailing").is_err());
        assert!(parse_json("{\"a\":01}").is_err());
        let deep = "[".repeat(140) + &"]".repeat(140);
        assert!(parse_json(&deep).is_err());
    }

    #[test]
    fn math_parser_respects_precedence_and_parentheses() {
        assert_eq!(eval_math_expr("2 + 3 * 4").unwrap(), 14.0);
        assert_eq!(eval_math_expr("(2 + 3) * 4").unwrap(), 20.0);
        assert_eq!(eval_math_expr("-5 + (12 / 3) % 3").unwrap(), -4.0);
        assert_eq!(eval_math_expr("((10.5 - 0.5) * 2) / 5").unwrap(), 4.0);
    }

    #[test]
    fn math_parser_guards_division_by_zero_and_deep_parens() {
        let div_err = eval_math_expr("10 / (3 - 3)").unwrap_err();
        assert!(matches!(div_err, ToolError::ExecutionFailed(_)));
        let deep = "(".repeat(70) + "1" + &")".repeat(70);
        assert!(matches!(
            eval_math_expr(&deep),
            Err(ToolError::InvalidArguments(_))
        ));
    }

    #[test]
    fn calculator_tool_formats_integers_cleanly() {
        let tool = CalculatorTool;
        let out = tool
            .execute(&JsonValue::object(vec![(
                "expression",
                JsonValue::String("(16 * 8) - 28".into()),
            )]))
            .unwrap();
        assert_eq!(out, "100");
    }

    #[test]
    fn unit_convert_tool_handles_temp_and_data_scales() {
        let tool = UnitConvertTool;
        let boiling = tool
            .execute(&JsonValue::object(vec![
                ("value", JsonValue::Number(100.0)),
                ("from", JsonValue::String("c".into())),
                ("to", JsonValue::String("f".into())),
            ]))
            .unwrap();
        assert_eq!(boiling, "212 f");

        let mem = tool
            .execute(&JsonValue::object(vec![
                ("value", JsonValue::Number(2.0)),
                ("from", JsonValue::String("gb".into())),
                ("to", JsonValue::String("mb".into())),
            ]))
            .unwrap();
        assert_eq!(mem, "2048 mb");

        assert!(
            tool.execute(&JsonValue::object(vec![
                ("value", JsonValue::Number(1.0)),
                ("from", JsonValue::String("kg".into())),
                ("to", JsonValue::String("km".into())),
            ]))
            .is_err()
        );
    }

    #[test]
    fn text_stats_tool_counts_unique_words_and_lines() {
        let tool = TextStatsTool;
        let raw = tool
            .execute(&JsonValue::object(vec![(
                "text",
                JsonValue::String("Rust fast\nrust safe".into()),
            )]))
            .unwrap();
        let parsed = parse_json(&raw).unwrap();
        assert_eq!(parsed.get("words").and_then(JsonValue::as_i64), Some(4));
        assert_eq!(
            parsed.get("unique_words").and_then(JsonValue::as_i64),
            Some(3)
        );
        assert_eq!(parsed.get("lines").and_then(JsonValue::as_i64), Some(2));
    }

    #[test]
    fn registry_dispatch_never_panics_on_unknown_tool() {
        let reg = ToolRegistry::with_defaults();
        assert_eq!(
            reg.names(),
            vec!["calculator", "text_stats", "unit_convert"]
        );
        let msg = reg.dispatch("rm_rf", &JsonValue::Null);
        assert!(msg.contains("Error [tool=rm_rf]"));
        assert!(msg.contains("unknown tool"));
    }

    #[test]
    fn baseline_makes_single_call_with_no_tool_schemas() {
        let mut mock = MockLlmProvider::new(vec![LlmResponse::text("direct reply")]);
        let rep = run_baseline(&mut mock, "sys", "hello").unwrap();
        assert_eq!(rep.steps, 1);
        assert!(!rep.had_tool_calls);
        assert_eq!(rep.answer, "direct reply");
        assert!(mock.recorded_tool_names[0].is_empty());
    }

    #[test]
    fn agent_loop_executes_multi_turn_tools_and_preserves_call_ids() {
        let reg = ToolRegistry::with_defaults();
        let mut mock = MockLlmProvider::new(vec![
            LlmResponse::with_tool_calls(vec![ToolCall {
                id: "tc_alpha".into(),
                name: "calculator".into(),
                arguments: JsonValue::object(vec![(
                    "expression",
                    JsonValue::String("21 * 2".into()),
                )]),
            }]),
            LlmResponse::text("Answer is 42."),
        ]);
        let mut agent = AgentLoop::new(&mut mock, &reg, AgentConfig::default());
        let outcome = agent.run("what is 21*2?").unwrap();
        match outcome {
            AgentOutcome::Completed {
                final_answer,
                steps_taken,
                history,
                trace,
            } => {
                assert_eq!(steps_taken, 2);
                assert_eq!(final_answer, "Answer is 42.");
                assert_eq!(trace.len(), 1);
                assert_eq!(trace[0].tool_outputs, vec!["42"]);
                let tool_msg = history
                    .iter()
                    .find(|m| m.role == Role::Tool)
                    .expect("tool result recorded");
                assert_eq!(tool_msg.tool_call_id.as_deref(), Some("tc_alpha"));
                assert_eq!(tool_msg.content, "42");
            }
            _ => panic!("expected Completed"),
        }
    }

    #[test]
    fn agent_loop_recovers_after_bad_tool_arguments() {
        let reg = ToolRegistry::with_defaults();
        let mut mock = MockLlmProvider::new(vec![
            LlmResponse::with_tool_calls(vec![ToolCall {
                id: "bad_1".into(),
                name: "calculator".into(),
                arguments: JsonValue::object(vec![("wrong_key", JsonValue::Number(1.0))]),
            }]),
            LlmResponse::with_tool_calls(vec![ToolCall {
                id: "good_2".into(),
                name: "calculator".into(),
                arguments: JsonValue::object(vec![(
                    "expression",
                    JsonValue::String("7 + 8".into()),
                )]),
            }]),
            LlmResponse::text("Recovered: 15"),
        ]);
        let mut agent = AgentLoop::new(&mut mock, &reg, AgentConfig::default());
        let outcome = agent.run("7+8").unwrap();
        assert!(matches!(
            outcome,
            AgentOutcome::Completed { steps_taken: 3, .. }
        ));
        let second_req = &mock.recorded_requests[1];
        assert!(
            second_req
                .iter()
                .any(|m| m.role == Role::Tool && m.content.contains("missing string 'expression'"))
        );
    }

    #[test]
    fn agent_loop_stops_safely_when_max_steps_exceeded() {
        let reg = ToolRegistry::with_defaults();
        let spin = ToolCall {
            id: "spin".into(),
            name: "calculator".into(),
            arguments: JsonValue::object(vec![("expression", JsonValue::String("1+1".into()))]),
        };
        let mut mock = MockLlmProvider::new(vec![
            LlmResponse::with_tool_calls(vec![spin.clone()]),
            LlmResponse::with_tool_calls(vec![spin]),
        ]);
        let cfg = AgentConfig {
            max_steps: 2,
            ..AgentConfig::default()
        };
        let mut agent = AgentLoop::new(&mut mock, &reg, cfg);
        let out = agent.run("loop forever").unwrap();
        assert!(matches!(
            out,
            AgentOutcome::MaxStepsExceeded { steps_taken: 2, .. }
        ));
    }

    #[test]
    fn http_chunked_and_openai_completion_parsers_work_offline() {
        let p1 = r#"{"choices":[{"finish_reason":"stop","#;
        let p2 = r#""message":{"role":"assistant","content":"hello","tool_calls":[]}}]}"#;
        let chunked = format!(
            "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n{:x}\r\n{}\r\n{:x}\r\n{}\r\n0\r\n\r\n",
            p1.len(),
            p1,
            p2.len(),
            p2
        );
        let (code, body) = parse_http_response(chunked.as_bytes()).unwrap();
        assert_eq!(code, 200);
        let parsed = parse_openai_chat_completion(&body).unwrap();
        assert_eq!(parsed.content.as_deref(), Some("hello"));
        assert!(parsed.tool_calls.is_empty());

        let tool_json = r#"{"choices":[{"finish_reason":"tool_calls","message":{"role":"assistant","content":"","tool_calls":[{"id":"c1","type":"function","function":{"name":"calculator","arguments":"{\"expression\":\"5*5\"}"}}]}}]}"#;
        let parsed_tc = parse_openai_chat_completion(tool_json).unwrap();
        assert_eq!(parsed_tc.tool_calls.len(), 1);
        assert_eq!(parsed_tc.tool_calls[0].name, "calculator");
        assert_eq!(
            parsed_tc.tool_calls[0]
                .arguments
                .get("expression")
                .and_then(JsonValue::as_str),
            Some("5*5")
        );
    }

    #[test]
    fn custom_tool_can_be_registered_dynamically() {
        struct EchoUpper;
        impl Tool for EchoUpper {
            fn schema(&self) -> ToolSchema {
                ToolSchema {
                    name: "echo_upper".into(),
                    description: "Uppercase input".into(),
                    parameters: JsonValue::object(vec![]),
                }
            }
            fn execute(&self, args: &JsonValue) -> Result<String, ToolError> {
                let s = args.get("text").and_then(JsonValue::as_str).unwrap_or("");
                Ok(s.to_uppercase())
            }
        }
        let mut reg = ToolRegistry::with_defaults();
        reg.register(EchoUpper);
        let out = reg.dispatch(
            "echo_upper",
            &JsonValue::object(vec![("text", JsonValue::String("rust".into()))]),
        );
        assert_eq!(out, "RUST");
    }

    #[test]
    fn json_handles_scientific_numbers_escapes_and_utf8() {
        let s = r#"{"sci":1.5e2,"neg":-2e-1,"esc":"a\tb\u0041","vn":"Tiếng Việt"}"#;
        let v = parse_json(s).unwrap();
        assert_eq!(v.get("sci").and_then(JsonValue::as_f64), Some(150.0));
        assert!((v.get("neg").and_then(JsonValue::as_f64).unwrap() - (-0.2)).abs() < 1e-9);
        assert_eq!(v.get("esc").and_then(JsonValue::as_str), Some("a\tbA"));
        assert_eq!(v.get("vn").and_then(JsonValue::as_str), Some("Tiếng Việt"));
    }

    #[test]
    fn message_and_tool_schema_serialize_to_openai_shape() {
        let msg = Message::assistant_tool_calls(
            "",
            vec![ToolCall {
                id: "call_9".into(),
                name: "calculator".into(),
                arguments: JsonValue::object(vec![("expression", JsonValue::String("1+2".into()))]),
            }],
        );
        let json = msg.to_json();
        assert_eq!(
            json.get("role").and_then(JsonValue::as_str),
            Some("assistant")
        );
        let tc0 = json.get("tool_calls").and_then(|a| a.get_index(0)).unwrap();
        assert_eq!(tc0.get("id").and_then(JsonValue::as_str), Some("call_9"));
        assert_eq!(
            tc0.get("function")
                .and_then(|f| f.get("name"))
                .and_then(JsonValue::as_str),
            Some("calculator")
        );

        let schema = CalculatorTool.schema().to_openai_json();
        assert_eq!(
            schema.get("type").and_then(JsonValue::as_str),
            Some("function")
        );
        assert_eq!(
            schema
                .get("function")
                .and_then(|f| f.get("name"))
                .and_then(JsonValue::as_str),
            Some("calculator")
        );
    }

    #[test]
    fn unit_convert_supports_length_mass_and_kelvin() {
        let tool = UnitConvertTool;
        let kel = tool
            .execute(&JsonValue::object(vec![
                ("value", JsonValue::Number(0.0)),
                ("from", JsonValue::String("c".into())),
                ("to", JsonValue::String("k".into())),
            ]))
            .unwrap();
        assert_eq!(kel, "273.1500 k");

        let km = tool
            .execute(&JsonValue::object(vec![
                ("value", JsonValue::Number(1.0)),
                ("from", JsonValue::String("mi".into())),
                ("to", JsonValue::String("km".into())),
            ]))
            .unwrap();
        assert_eq!(km, "1.6093 km");
    }

    #[test]
    fn math_parser_rejects_unbalanced_parens_and_modulo_zero() {
        assert!(matches!(
            eval_math_expr("(2 + 3"),
            Err(ToolError::InvalidArguments(_))
        ));
        assert!(matches!(
            eval_math_expr("10 % 0"),
            Err(ToolError::ExecutionFailed(_))
        ));
        assert!(matches!(
            eval_math_expr("2 + * 3"),
            Err(ToolError::InvalidArguments(_))
        ));
    }

    #[test]
    fn http_response_parser_handles_content_length_and_errors() {
        let raw = b"HTTP/1.1 404 Not Found\r\nContent-Length: 9\r\n\r\nnot found";
        let (code, body) = parse_http_response(raw).unwrap();
        assert_eq!(code, 404);
        assert_eq!(body, "not found");
        assert!(parse_http_response(b"GARBAGE").is_err());
    }

    #[test]
    fn multi_tool_single_turn_runs_all_tools_in_order() {
        let reg = ToolRegistry::with_defaults();
        let mut mock = MockLlmProvider::new(vec![
            LlmResponse::with_tool_calls(vec![
                ToolCall {
                    id: "c1".into(),
                    name: "calculator".into(),
                    arguments: JsonValue::object(vec![(
                        "expression",
                        JsonValue::String("3*4".into()),
                    )]),
                },
                ToolCall {
                    id: "c2".into(),
                    name: "unit_convert".into(),
                    arguments: JsonValue::object(vec![
                        ("value", JsonValue::Number(1.0)),
                        ("from", JsonValue::String("kb".into())),
                        ("to", JsonValue::String("b".into())),
                    ]),
                },
            ]),
            LlmResponse::text("done"),
        ]);
        let mut loop_engine = AgentLoop::new(&mut mock, &reg, AgentConfig::default());
        let out = loop_engine.run("run two").unwrap();
        match out {
            AgentOutcome::Completed { trace, .. } => {
                assert_eq!(trace[0].tool_outputs, vec!["12", "1024 b"]);
            }
            _ => panic!("expected Completed"),
        }
    }

    #[test]
    fn mock_provider_empty_queue_returns_typed_error() {
        let reg = ToolRegistry::with_defaults();
        let mut mock = MockLlmProvider::new(vec![]);
        let mut agent = AgentLoop::new(&mut mock, &reg, AgentConfig::default());
        assert_eq!(agent.run("hi").unwrap_err(), ProviderError::EmptyScript);
    }
}
