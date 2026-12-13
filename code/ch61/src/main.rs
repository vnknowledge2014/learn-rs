#![forbid(unsafe_code)]
//! Chương 61 — Phát triển Backend Web theo kiến trúc Axum 0.8 (phiên bản thuần `std`).
//!
//! Mô phỏng trung thực toàn bộ cơ chế cốt lõi của Axum 0.8 mà không cần phụ thuộc mạng:
//! 1. Định tuyến theo độ đặc hiệu đoạn (`Static > {param} > {*wildcard}`), `.nest()`,
//!    `.fallback()`, tự động hỗ trợ `HEAD` cho `GET`, và `405` kèm header `Allow`.
//! 2. Bộ trích xuất kiểu tĩnh phân tách `FromRequestParts` (mượn `&RequestParts`) với
//!    `FromRequest` (tiêu thụ `Request` bằng *move* ở vị trí cuối cùng qua `ViaParts`/`ViaRequest`).
//! 3. Chia sẻ trạng thái `AppState` + `FromRef` trích xuất tiểu trạng thái, khóa ngắn `RwLock`,
//!    và phân biệt `400` / `401` / `403` / `404` / `405` / `409` / `413` / `415` / `422` / `500`.
//! 4. Kiến trúc "lõi thuần túy, vỏ mệnh lệnh" + middleware kiểu củ hành, kiểm thử ngoại tuyến.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::marker::PhantomData;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, RwLock, RwLockReadGuard, RwLockWriteGuard};

// ============================================================================
// 1. MÔ HÌNH HTTP — Method, StatusCode, Headers, RequestParts, Request, Response
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Method {
    Get,
    Head,
    Post,
    Put,
    Patch,
    Delete,
    Options,
}

impl Method {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Head => "HEAD",
            Self::Post => "POST",
            Self::Put => "PUT",
            Self::Patch => "PATCH",
            Self::Delete => "DELETE",
            Self::Options => "OPTIONS",
        }
    }
}

impl fmt::Display for Method {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct StatusCode(pub u16);

impl StatusCode {
    pub const OK: Self = Self(200);
    pub const CREATED: Self = Self(201);
    pub const NO_CONTENT: Self = Self(204);
    pub const BAD_REQUEST: Self = Self(400);
    pub const UNAUTHORIZED: Self = Self(401);
    pub const FORBIDDEN: Self = Self(403);
    pub const NOT_FOUND: Self = Self(404);
    pub const METHOD_NOT_ALLOWED: Self = Self(405);
    pub const CONFLICT: Self = Self(409);
    pub const PAYLOAD_TOO_LARGE: Self = Self(413);
    pub const UNSUPPORTED_MEDIA_TYPE: Self = Self(415);
    pub const UNPROCESSABLE_CONTENT: Self = Self(422);
    pub const INTERNAL_SERVER_ERROR: Self = Self(500);

    pub const fn as_u16(self) -> u16 {
        self.0
    }
}

impl fmt::Display for StatusCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Headers {
    inner: BTreeMap<String, String>,
}

impl Headers {
    pub fn insert(&mut self, name: &str, value: impl Into<String>) {
        self.inner.insert(name.to_ascii_lowercase(), value.into());
    }

    pub fn get(&self, name: &str) -> Option<&str> {
        self.inner
            .get(&name.to_ascii_lowercase())
            .map(String::as_str)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.inner.iter().map(|(k, v)| (k.as_str(), v.as_str()))
    }
}

#[derive(Debug, Clone)]
pub struct RequestParts {
    pub method: Method,
    pub path: String,
    pub query: Option<String>,
    pub headers: Headers,
    pub path_params: BTreeMap<String, String>,
}

#[derive(Debug, Clone)]
pub struct Request {
    pub parts: RequestParts,
    pub body: Vec<u8>,
}

impl Request {
    pub fn new(method: Method, uri: &str) -> Self {
        let (path, query) = match uri.split_once('?') {
            Some((p, q)) => (p.to_string(), Some(q.to_string())),
            None => (uri.to_string(), None),
        };
        Self {
            parts: RequestParts {
                method,
                path,
                query,
                headers: Headers::default(),
                path_params: BTreeMap::new(),
            },
            body: Vec::new(),
        }
    }

    pub fn with_header(mut self, name: &str, value: impl Into<String>) -> Self {
        self.parts.headers.insert(name, value);
        self
    }

    pub fn with_body(mut self, body: impl Into<Vec<u8>>) -> Self {
        self.body = body.into();
        self
    }

    pub fn with_json(self, json: &str) -> Self {
        self.with_header("content-type", "application/json")
            .with_body(json.as_bytes().to_vec())
    }

    pub fn with_bearer(self, token: &str) -> Self {
        self.with_header("authorization", format!("Bearer {token}"))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    pub status: StatusCode,
    pub headers: Headers,
    pub body: Vec<u8>,
}

impl Response {
    pub fn empty(status: StatusCode) -> Self {
        Self {
            status,
            headers: Headers::default(),
            body: Vec::new(),
        }
    }

    pub fn text(status: StatusCode, body: impl Into<String>) -> Self {
        let mut headers = Headers::default();
        headers.insert("content-type", "text/plain; charset=utf-8");
        Self {
            status,
            headers,
            body: body.into().into_bytes(),
        }
    }

    pub fn json_raw(status: StatusCode, json: impl Into<String>) -> Self {
        let mut headers = Headers::default();
        headers.insert("content-type", "application/json");
        Self {
            status,
            headers,
            body: json.into().into_bytes(),
        }
    }

    pub fn with_header(mut self, name: &str, value: impl Into<String>) -> Self {
        self.headers.insert(name, value);
        self
    }

    pub fn body_str(&self) -> &str {
        std::str::from_utf8(&self.body).unwrap_or("")
    }
}

pub trait IntoResponse {
    fn into_response(self) -> Response;
}

impl IntoResponse for Response {
    fn into_response(self) -> Response {
        self
    }
}

impl IntoResponse for StatusCode {
    fn into_response(self) -> Response {
        Response::empty(self)
    }
}

impl IntoResponse for &'static str {
    fn into_response(self) -> Response {
        Response::text(StatusCode::OK, self)
    }
}

impl IntoResponse for String {
    fn into_response(self) -> Response {
        Response::text(StatusCode::OK, self)
    }
}

impl<T: IntoResponse> IntoResponse for (StatusCode, T) {
    fn into_response(self) -> Response {
        let mut res = self.1.into_response();
        res.status = self.0;
        res
    }
}

impl<T: IntoResponse, E: IntoResponse> IntoResponse for Result<T, E> {
    fn into_response(self) -> Response {
        match self {
            Ok(val) => val.into_response(),
            Err(err) => err.into_response(),
        }
    }
}

// ============================================================================
// 2. MINI-JSON THUẦN STD — phân tách lỗi cú pháp (400) & lỗi kiểu dữ liệu (422)
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JsonValue {
    Object(BTreeMap<String, JsonValue>),
    Array(Vec<JsonValue>),
    Str(String),
    Int(i64),
    Bool(bool),
    Null,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JsonError {
    Syntax(String),
    Schema(String),
}

pub fn json_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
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
    out
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            bytes: input.as_bytes(),
            pos: 0,
        }
    }

    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len()
            && matches!(self.bytes[self.pos], b' ' | b'\t' | b'\n' | b'\r')
        {
            self.pos += 1;
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.skip_ws();
        self.bytes.get(self.pos).copied()
    }

    fn parse_value(&mut self, depth: usize) -> Result<JsonValue, JsonError> {
        if depth > 32 {
            return Err(JsonError::Syntax(
                "độ lồng JSON vượt quá giới hạn 32".into(),
            ));
        }
        match self.peek() {
            Some(b'{') => self.parse_object(depth + 1),
            Some(b'[') => self.parse_array(depth + 1),
            Some(b'"') => self.parse_string().map(JsonValue::Str),
            Some(b't') => self.expect_lit(b"true", JsonValue::Bool(true)),
            Some(b'f') => self.expect_lit(b"false", JsonValue::Bool(false)),
            Some(b'n') => self.expect_lit(b"null", JsonValue::Null),
            Some(b'-') | Some(b'0'..=b'9') => self.parse_int().map(JsonValue::Int),
            Some(ch) => Err(JsonError::Syntax(format!(
                "ký tự JSON không hợp lệ '{}' tại byte {}",
                ch as char, self.pos
            ))),
            None => Err(JsonError::Syntax("thân JSON kết thúc bất ngờ".into())),
        }
    }

    fn expect_lit(&mut self, lit: &[u8], val: JsonValue) -> Result<JsonValue, JsonError> {
        if self.bytes.get(self.pos..self.pos + lit.len()) == Some(lit) {
            self.pos += lit.len();
            Ok(val)
        } else {
            Err(JsonError::Syntax(format!(
                "hằng số JSON không hợp lệ tại byte {}",
                self.pos
            )))
        }
    }

    fn parse_string(&mut self) -> Result<String, JsonError> {
        self.pos += 1; // bỏ dấu '"' mở
        let mut out = String::new();
        while self.pos < self.bytes.len() {
            let b = self.bytes[self.pos];
            if b == b'"' {
                self.pos += 1;
                return Ok(out);
            }
            if b == b'\\' {
                self.pos += 1;
                let esc = *self
                    .bytes
                    .get(self.pos)
                    .ok_or_else(|| JsonError::Syntax("chuỗi JSON thoát ký tự bị cắt cụt".into()))?;
                self.pos += 1;
                match esc {
                    b'"' => out.push('"'),
                    b'\\' => out.push('\\'),
                    b'/' => out.push('/'),
                    b'n' => out.push('\n'),
                    b'r' => out.push('\r'),
                    b't' => out.push('\t'),
                    _ => return Err(JsonError::Syntax("mã thoát JSON không được hỗ trợ".into())),
                }
                continue;
            }
            let rest = std::str::from_utf8(&self.bytes[self.pos..])
                .map_err(|_| JsonError::Syntax("chuỗi JSON chứa UTF-8 không hợp lệ".into()))?;
            let ch = rest
                .chars()
                .next()
                .ok_or_else(|| JsonError::Syntax("chuỗi JSON kết thúc sớm".into()))?;
            if (ch as u32) < 0x20 {
                return Err(JsonError::Syntax(
                    "ký tự điều khiển thô không hợp lệ trong chuỗi JSON".into(),
                ));
            }
            out.push(ch);
            self.pos += ch.len_utf8();
        }
        Err(JsonError::Syntax(
            "chuỗi JSON thiếu dấu ngoặc kép đóng".into(),
        ))
    }

    fn parse_int(&mut self) -> Result<i64, JsonError> {
        let start = self.pos;
        if self.bytes.get(self.pos) == Some(&b'-') {
            self.pos += 1;
        }
        let digits_start = self.pos;
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
            self.pos += 1;
        }
        if self.pos == digits_start {
            return Err(JsonError::Syntax("số JSON thiếu chữ số".into()));
        }
        let digits = &self.bytes[digits_start..self.pos];
        if digits.len() > 1 && digits[0] == b'0' {
            return Err(JsonError::Syntax(
                "số JSON không được có số 0 dẫn đầu".into(),
            ));
        }
        let s = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| JsonError::Syntax("số JSON không hợp lệ".into()))?;
        s.parse::<i64>()
            .map_err(|_| JsonError::Syntax(format!("số nguyên JSON '{s}' vượt phạm vi i64")))
    }

    fn parse_array(&mut self, depth: usize) -> Result<JsonValue, JsonError> {
        self.pos += 1; // bỏ '['
        let mut items = Vec::new();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(JsonValue::Array(items));
        }
        loop {
            items.push(self.parse_value(depth)?);
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(JsonValue::Array(items));
                }
                _ => return Err(JsonError::Syntax("mảng JSON thiếu ',' hoặc ']'".into())),
            }
        }
    }

    fn parse_object(&mut self, depth: usize) -> Result<JsonValue, JsonError> {
        self.pos += 1; // bỏ '{'
        let mut map = BTreeMap::new();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsonValue::Object(map));
        }
        loop {
            if self.peek() != Some(b'"') {
                return Err(JsonError::Syntax(
                    "khóa của đối tượng JSON phải là chuỗi".into(),
                ));
            }
            let key = self.parse_string()?;
            if self.peek() != Some(b':') {
                return Err(JsonError::Syntax(format!("thiếu dấu ':' sau khóa '{key}'")));
            }
            self.pos += 1;
            let val = self.parse_value(depth)?;
            map.insert(key, val);
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(JsonValue::Object(map));
                }
                _ => {
                    return Err(JsonError::Syntax(
                        "đối tượng JSON thiếu ',' hoặc '}'".into(),
                    ));
                }
            }
        }
    }
}

pub fn parse_json(input: &str) -> Result<JsonValue, JsonError> {
    let mut parser = JsonParser::new(input);
    let value = parser.parse_value(0)?;
    if parser.peek().is_some() {
        return Err(JsonError::Syntax("dữ liệu dư thừa sau giá trị JSON".into()));
    }
    Ok(value)
}

pub trait FromMiniJson: Sized {
    fn from_json(value: &JsonValue) -> Result<Self, JsonError>;
}

pub trait ToMiniJson {
    fn to_json(&self) -> String;
}

impl<T: ToMiniJson> ToMiniJson for Vec<T> {
    fn to_json(&self) -> String {
        let items: Vec<String> = self.iter().map(ToMiniJson::to_json).collect();
        format!("[{}]", items.join(","))
    }
}

pub struct JsonBody<T>(pub T);

impl<T: ToMiniJson> IntoResponse for JsonBody<T> {
    fn into_response(self) -> Response {
        Response::json_raw(StatusCode::OK, self.0.to_json())
    }
}

fn json_object(value: &JsonValue) -> Result<&BTreeMap<String, JsonValue>, JsonError> {
    match value {
        JsonValue::Object(map) => Ok(map),
        _ => Err(JsonError::Schema("payload phải là đối tượng JSON".into())),
    }
}

fn req_str(map: &BTreeMap<String, JsonValue>, field: &str) -> Result<String, JsonError> {
    match map.get(field) {
        Some(JsonValue::Str(s)) => Ok(s.clone()),
        Some(_) => Err(JsonError::Schema(format!("trường '{field}' phải là chuỗi"))),
        None => Err(JsonError::Schema(format!(
            "thiếu trường bắt buộc '{field}'"
        ))),
    }
}

fn req_u64(map: &BTreeMap<String, JsonValue>, field: &str) -> Result<u64, JsonError> {
    match map.get(field) {
        Some(JsonValue::Int(n)) if *n >= 0 => Ok(*n as u64),
        Some(JsonValue::Int(_)) => {
            Err(JsonError::Schema(format!("trường '{field}' không được âm")))
        }
        Some(_) => Err(JsonError::Schema(format!(
            "trường '{field}' phải là số nguyên không âm"
        ))),
        None => Err(JsonError::Schema(format!(
            "thiếu trường bắt buộc '{field}'"
        ))),
    }
}

fn req_u32(map: &BTreeMap<String, JsonValue>, field: &str) -> Result<u32, JsonError> {
    let val = req_u64(map, field)?;
    u32::try_from(val).map_err(|_| JsonError::Schema(format!("trường '{field}' vượt giới hạn u32")))
}

fn opt_str(map: &BTreeMap<String, JsonValue>, field: &str) -> Result<Option<String>, JsonError> {
    match map.get(field) {
        None | Some(JsonValue::Null) => Ok(None),
        Some(JsonValue::Str(s)) => Ok(Some(s.clone())),
        Some(_) => Err(JsonError::Schema(format!("trường '{field}' phải là chuỗi"))),
    }
}

fn opt_u64(map: &BTreeMap<String, JsonValue>, field: &str) -> Result<Option<u64>, JsonError> {
    match map.get(field) {
        None | Some(JsonValue::Null) => Ok(None),
        Some(JsonValue::Int(n)) if *n >= 0 => Ok(Some(*n as u64)),
        Some(_) => Err(JsonError::Schema(format!(
            "trường '{field}' phải là số nguyên không âm"
        ))),
    }
}

fn opt_u32(map: &BTreeMap<String, JsonValue>, field: &str) -> Result<Option<u32>, JsonError> {
    match opt_u64(map, field)? {
        None => Ok(None),
        Some(v) => u32::try_from(v)
            .map(Some)
            .map_err(|_| JsonError::Schema(format!("trường '{field}' vượt giới hạn u32"))),
    }
}

// ============================================================================
// 3. MÔ HÌNH DỮ LIỆU & KIỂU LỖI NGỮ NGHĨA (AppError + IntoResponse)
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Product {
    pub id: u64,
    pub sku: String,
    pub name: String,
    pub price: u64,
    pub stock: u32,
    pub version: u64,
}

impl ToMiniJson for Product {
    fn to_json(&self) -> String {
        format!(
            "{{\"id\":{},\"sku\":\"{}\",\"name\":\"{}\",\"price\":{},\"stock\":{},\"version\":{}}}",
            self.id,
            json_escape(&self.sku),
            json_escape(&self.name),
            self.price,
            self.stock,
            self.version
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewProduct {
    pub sku: String,
    pub name: String,
    pub price: u64,
    pub stock: u32,
}

impl FromMiniJson for NewProduct {
    fn from_json(value: &JsonValue) -> Result<Self, JsonError> {
        let map = json_object(value)?;
        Ok(Self {
            sku: req_str(map, "sku")?,
            name: req_str(map, "name")?,
            price: req_u64(map, "price")?,
            stock: req_u32(map, "stock")?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateProduct {
    pub sku: String,
    pub name: String,
    pub price: u64,
    pub stock: u32,
    pub expected_version: Option<u64>,
}

impl FromMiniJson for UpdateProduct {
    fn from_json(value: &JsonValue) -> Result<Self, JsonError> {
        let map = json_object(value)?;
        Ok(Self {
            sku: req_str(map, "sku")?,
            name: req_str(map, "name")?,
            price: req_u64(map, "price")?,
            stock: req_u32(map, "stock")?,
            expected_version: opt_u64(map, "expected_version")?,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatchProduct {
    pub name: Option<String>,
    pub price: Option<u64>,
    pub stock: Option<u32>,
}

impl FromMiniJson for PatchProduct {
    fn from_json(value: &JsonValue) -> Result<Self, JsonError> {
        let map = json_object(value)?;
        Ok(Self {
            name: opt_str(map, "name")?,
            price: opt_u64(map, "price")?,
            stock: opt_u32(map, "stock")?,
        })
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ProductQuery {
    pub q: Option<String>,
    pub min_price: Option<u64>,
    pub max_price: Option<u64>,
    pub in_stock: Option<bool>,
    pub limit: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogStats {
    pub total_products: usize,
    pub total_stock: u64,
    pub total_requests: u64,
    pub next_id: u64,
}

impl ToMiniJson for CatalogStats {
    fn to_json(&self) -> String {
        format!(
            "{{\"total_products\":{},\"total_stock\":{},\"total_requests\":{},\"next_id\":{}}}",
            self.total_products, self.total_stock, self.total_requests, self.next_id
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HealthStatus {
    pub status: &'static str,
    pub service: &'static str,
}

impl ToMiniJson for HealthStatus {
    fn to_json(&self) -> String {
        format!(
            "{{\"status\":\"{}\",\"service\":\"{}\"}}",
            json_escape(self.status),
            json_escape(self.service)
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AppError {
    BadRequest(String),
    Unauthorized(String),
    Forbidden(String),
    NotFound(String),
    MethodNotAllowed(String),
    Conflict(String),
    PayloadTooLarge(String),
    UnsupportedMediaType(String),
    Validation(String),
    Internal(String),
}

impl AppError {
    pub const fn status_and_code(&self) -> (StatusCode, &'static str) {
        match self {
            Self::BadRequest(_) => (StatusCode::BAD_REQUEST, "BAD_REQUEST"),
            Self::Unauthorized(_) => (StatusCode::UNAUTHORIZED, "UNAUTHORIZED"),
            Self::Forbidden(_) => (StatusCode::FORBIDDEN, "FORBIDDEN"),
            Self::NotFound(_) => (StatusCode::NOT_FOUND, "NOT_FOUND"),
            Self::MethodNotAllowed(_) => (StatusCode::METHOD_NOT_ALLOWED, "METHOD_NOT_ALLOWED"),
            Self::Conflict(_) => (StatusCode::CONFLICT, "CONFLICT"),
            Self::PayloadTooLarge(_) => (StatusCode::PAYLOAD_TOO_LARGE, "PAYLOAD_TOO_LARGE"),
            Self::UnsupportedMediaType(_) => {
                (StatusCode::UNSUPPORTED_MEDIA_TYPE, "UNSUPPORTED_MEDIA_TYPE")
            }
            Self::Validation(_) => (StatusCode::UNPROCESSABLE_CONTENT, "VALIDATION_ERROR"),
            Self::Internal(_) => (StatusCode::INTERNAL_SERVER_ERROR, "INTERNAL_ERROR"),
        }
    }

    pub fn message(&self) -> &str {
        match self {
            Self::BadRequest(m)
            | Self::Unauthorized(m)
            | Self::Forbidden(m)
            | Self::NotFound(m)
            | Self::MethodNotAllowed(m)
            | Self::Conflict(m)
            | Self::PayloadTooLarge(m)
            | Self::UnsupportedMediaType(m)
            | Self::Validation(m)
            | Self::Internal(m) => m,
        }
    }
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, code) = self.status_and_code();
        let body = format!(
            "{{\"error\":\"{}\",\"message\":\"{}\"}}",
            code,
            json_escape(self.message())
        );
        Response::json_raw(status, body)
    }
}

// ============================================================================
// 4. HỆ THỐNG BỘ TRÍCH XUẤT KIỂU TĨNH — FromRequestParts vs FromRequest + FromRef
// ============================================================================

pub trait FromRef<T> {
    fn from_ref(input: &T) -> Self;
}

impl<T: Clone> FromRef<T> for T {
    fn from_ref(input: &T) -> Self {
        input.clone()
    }
}

pub struct ViaParts;
pub struct ViaRequest;

pub trait FromRequestParts<S>: Sized {
    type Rejection: IntoResponse;
    fn from_request_parts(parts: &RequestParts, state: &S) -> Result<Self, Self::Rejection>;
}

pub trait FromRequest<S, M = ViaRequest>: Sized {
    type Rejection: IntoResponse;
    fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection>;
}

impl<S, T: FromRequestParts<S>> FromRequest<S, ViaParts> for T {
    type Rejection = T::Rejection;

    fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        T::from_request_parts(&req.parts, state)
    }
}

pub struct State<S>(pub S);

impl<Outer, Sub> FromRequestParts<Outer> for State<Sub>
where
    Sub: FromRef<Outer>,
{
    type Rejection = AppError;

    fn from_request_parts(_parts: &RequestParts, state: &Outer) -> Result<Self, Self::Rejection> {
        Ok(Self(Sub::from_ref(state)))
    }
}

pub trait FromPathParams: Sized {
    fn from_path_params(params: &BTreeMap<String, String>) -> Result<Self, AppError>;
}

impl FromPathParams for u64 {
    fn from_path_params(params: &BTreeMap<String, String>) -> Result<Self, AppError> {
        let raw = params
            .values()
            .next()
            .ok_or_else(|| AppError::BadRequest("thiếu tham số đường dẫn dạng số".into()))?;
        raw.parse::<u64>().map_err(|_| {
            AppError::BadRequest(format!(
                "tham số đường dẫn '{raw}' không phải số nguyên u64"
            ))
        })
    }
}

impl FromPathParams for String {
    fn from_path_params(params: &BTreeMap<String, String>) -> Result<Self, AppError> {
        params
            .values()
            .next()
            .cloned()
            .ok_or_else(|| AppError::BadRequest("thiếu tham số đường dẫn".into()))
    }
}

pub struct Path<T>(pub T);

impl<S, T: FromPathParams> FromRequestParts<S> for Path<T> {
    type Rejection = AppError;

    fn from_request_parts(parts: &RequestParts, _state: &S) -> Result<Self, Self::Rejection> {
        T::from_path_params(&parts.path_params).map(Self)
    }
}

fn percent_decode(raw: &str) -> Result<String, AppError> {
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' => {
                let h1 = bytes.get(i + 1).copied();
                let h2 = bytes.get(i + 2).copied();
                let (Some(a), Some(b)) = (h1, h2) else {
                    return Err(AppError::BadRequest(
                        "chuỗi phần trăm URL bị cắt cụt".into(),
                    ));
                };
                let hex = [a, b];
                let hex_str = std::str::from_utf8(&hex)
                    .map_err(|_| AppError::BadRequest("mã phần trăm URL không hợp lệ".into()))?;
                let byte = u8::from_str_radix(hex_str, 16)
                    .map_err(|_| AppError::BadRequest("ký tự hex URL không hợp lệ".into()))?;
                out.push(byte);
                i += 3;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8(out)
        .map_err(|_| AppError::BadRequest("tham số truy vấn không phải UTF-8 hợp lệ".into()))
}

pub trait FromQueryPairs: Sized {
    fn from_query(raw_query: Option<&str>) -> Result<Self, AppError>;
}

impl FromQueryPairs for ProductQuery {
    fn from_query(raw_query: Option<&str>) -> Result<Self, AppError> {
        let mut q_out = Self::default();
        let Some(query) = raw_query else {
            return Ok(q_out);
        };
        if query.is_empty() {
            return Ok(q_out);
        }
        for pair in query.split('&') {
            if pair.is_empty() {
                continue;
            }
            let (k_raw, v_raw) = pair.split_once('=').ok_or_else(|| {
                AppError::BadRequest(format!("cặp truy vấn '{pair}' thiếu dấu '='"))
            })?;
            let key = percent_decode(k_raw)?;
            let val = percent_decode(v_raw)?;
            match key.as_str() {
                "q" => q_out.q = Some(val),
                "min_price" => {
                    q_out.min_price =
                        Some(val.parse::<u64>().map_err(|_| {
                            AppError::BadRequest("min_price phải là số nguyên".into())
                        })?);
                }
                "max_price" => {
                    q_out.max_price =
                        Some(val.parse::<u64>().map_err(|_| {
                            AppError::BadRequest("max_price phải là số nguyên".into())
                        })?);
                }
                "in_stock" => {
                    q_out.in_stock = Some(val.parse::<bool>().map_err(|_| {
                        AppError::BadRequest("in_stock phải là true hoặc false".into())
                    })?);
                }
                "limit" => {
                    q_out.limit = Some(val.parse::<usize>().map_err(|_| {
                        AppError::BadRequest("limit phải là số nguyên không âm".into())
                    })?);
                }
                _ => {}
            }
        }
        Ok(q_out)
    }
}

pub struct Query<T>(pub T);

impl<S, T: FromQueryPairs> FromRequestParts<S> for Query<T> {
    type Rejection = AppError;

    fn from_request_parts(parts: &RequestParts, _state: &S) -> Result<Self, Self::Rejection> {
        T::from_query(parts.query.as_deref()).map(Self)
    }
}

pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

pub struct BearerAdmin;

impl<S> FromRequestParts<S> for BearerAdmin
where
    ServiceConfig: FromRef<S>,
{
    type Rejection = AppError;

    fn from_request_parts(parts: &RequestParts, state: &S) -> Result<Self, Self::Rejection> {
        let cfg = ServiceConfig::from_ref(state);
        let raw = parts
            .headers
            .get("authorization")
            .ok_or_else(|| AppError::Unauthorized("thiếu header Authorization".into()))?;
        let token = raw.strip_prefix("Bearer ").ok_or_else(|| {
            AppError::Unauthorized("header Authorization phải dùng chuẩn Bearer".into())
        })?;
        if !constant_time_eq(token.as_bytes(), cfg.admin_token.as_bytes()) {
            return Err(AppError::Forbidden("token quản trị không hợp lệ".into()));
        }
        Ok(Self)
    }
}

/// Bộ trích xuất tiêu thụ toàn bộ `Request` (chỉ được phép đứng CUỐI danh sách tham số).
pub struct JsonPayload<T>(pub T);

impl<S, T> FromRequest<S, ViaRequest> for JsonPayload<T>
where
    T: FromMiniJson,
    ServiceConfig: FromRef<S>,
{
    type Rejection = AppError;

    fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        let cfg = ServiceConfig::from_ref(state);
        let ct = req.parts.headers.get("content-type").unwrap_or("");
        let ct_lower = ct.to_ascii_lowercase();
        let is_json = ct_lower == "application/json" || ct_lower.starts_with("application/json;");
        if !is_json {
            return Err(AppError::UnsupportedMediaType(
                "yêu cầu phải có Content-Type: application/json".into(),
            ));
        }
        if req.body.len() > cfg.max_body_bytes {
            return Err(AppError::PayloadTooLarge(format!(
                "thân yêu cầu {} byte vượt giới hạn {} byte",
                req.body.len(),
                cfg.max_body_bytes
            )));
        }
        let text = std::str::from_utf8(&req.body)
            .map_err(|_| AppError::BadRequest("thân JSON không phải UTF-8 hợp lệ".into()))?;
        let raw = parse_json(text).map_err(|e| match e {
            JsonError::Syntax(msg) => AppError::BadRequest(msg),
            JsonError::Schema(msg) => AppError::Validation(msg),
        })?;
        let typed = T::from_json(&raw).map_err(|e| match e {
            JsonError::Syntax(msg) => AppError::BadRequest(msg),
            JsonError::Schema(msg) => AppError::Validation(msg),
        })?;
        Ok(Self(typed))
    }
}

// ============================================================================
// 5. BỘ ĐỊNH TUYẾN KIỂU AXUM 0.8 — Segment Specificity, Nesting, Fallback, Allow
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Segment {
    Static(String),
    Param(String),
    Wildcard(String),
}

impl Segment {
    fn parse(raw: &str) -> Result<Self, RouterError> {
        if let Some(inner) = raw.strip_prefix('{').and_then(|s| s.strip_suffix('}')) {
            if let Some(wild) = inner.strip_prefix('*') {
                if wild.is_empty() {
                    return Err(RouterError::InvalidPattern(
                        "wildcard {*ten} thiếu tên".into(),
                    ));
                }
                return Ok(Self::Wildcard(wild.to_string()));
            }
            if inner.is_empty() {
                return Err(RouterError::InvalidPattern(
                    "tham số {ten} thiếu tên".into(),
                ));
            }
            Ok(Self::Param(inner.to_string()))
        } else if raw.contains('{') || raw.contains('}') {
            Err(RouterError::InvalidPattern(format!(
                "đoạn đường dẫn '{raw}' có ngoặc nhọn không khớp"
            )))
        } else {
            Ok(Self::Static(raw.to_string()))
        }
    }

    fn structural_eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Static(a), Self::Static(b)) => a == b,
            (Self::Param(_), Self::Param(_)) | (Self::Wildcard(_), Self::Wildcard(_)) => true,
            _ => false,
        }
    }

    const fn priority(&self) -> u8 {
        match self {
            Self::Static(_) => 3,
            Self::Param(_) => 2,
            Self::Wildcard(_) => 1,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RouterError {
    InvalidPattern(String),
    Conflict(String),
}

impl fmt::Display for RouterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPattern(m) => write!(f, "Mẫu tuyến không hợp lệ: {m}"),
            Self::Conflict(m) => write!(f, "Xung đột tuyến: {m}"),
        }
    }
}

pub type BoxedHandler<S> = Arc<dyn Fn(Request, &S) -> Response + Send + Sync>;

pub trait EndpointHandler<T, S>: Clone + Send + Sync + 'static {
    fn call(&self, req: Request, state: &S) -> Response;
}

impl<F, R, S> EndpointHandler<(), S> for F
where
    F: Fn() -> R + Clone + Send + Sync + 'static,
    R: IntoResponse,
{
    fn call(&self, _req: Request, _state: &S) -> Response {
        (self)().into_response()
    }
}

impl<F, R, S, M, E1> EndpointHandler<(M, E1), S> for F
where
    F: Fn(E1) -> R + Clone + Send + Sync + 'static,
    E1: FromRequest<S, M>,
    R: IntoResponse,
{
    fn call(&self, req: Request, state: &S) -> Response {
        match E1::from_request(req, state) {
            Ok(e1) => (self)(e1).into_response(),
            Err(rej) => rej.into_response(),
        }
    }
}

impl<F, R, S, M, E1, E2> EndpointHandler<(M, E1, E2), S> for F
where
    F: Fn(E1, E2) -> R + Clone + Send + Sync + 'static,
    E1: FromRequestParts<S>,
    E2: FromRequest<S, M>,
    R: IntoResponse,
{
    fn call(&self, req: Request, state: &S) -> Response {
        let e1 = match E1::from_request_parts(&req.parts, state) {
            Ok(v) => v,
            Err(rej) => return rej.into_response(),
        };
        match E2::from_request(req, state) {
            Ok(e2) => (self)(e1, e2).into_response(),
            Err(rej) => rej.into_response(),
        }
    }
}

impl<F, R, S, M, E1, E2, E3> EndpointHandler<(M, E1, E2, E3), S> for F
where
    F: Fn(E1, E2, E3) -> R + Clone + Send + Sync + 'static,
    E1: FromRequestParts<S>,
    E2: FromRequestParts<S>,
    E3: FromRequest<S, M>,
    R: IntoResponse,
{
    fn call(&self, req: Request, state: &S) -> Response {
        let e1 = match E1::from_request_parts(&req.parts, state) {
            Ok(v) => v,
            Err(rej) => return rej.into_response(),
        };
        let e2 = match E2::from_request_parts(&req.parts, state) {
            Ok(v) => v,
            Err(rej) => return rej.into_response(),
        };
        match E3::from_request(req, state) {
            Ok(e3) => (self)(e1, e2, e3).into_response(),
            Err(rej) => rej.into_response(),
        }
    }
}

pub struct MethodRouter<S> {
    handlers: BTreeMap<Method, BoxedHandler<S>>,
    _marker: PhantomData<fn(&S)>,
}

impl<S: 'static> Default for MethodRouter<S> {
    fn default() -> Self {
        Self::new()
    }
}

impl<S: 'static> MethodRouter<S> {
    pub fn new() -> Self {
        Self {
            handlers: BTreeMap::new(),
            _marker: PhantomData,
        }
    }

    pub fn on<H, T>(mut self, method: Method, handler: H) -> Self
    where
        H: EndpointHandler<T, S>,
        T: 'static,
    {
        let boxed: BoxedHandler<S> = Arc::new(move |req, state| handler.call(req, state));
        self.handlers.insert(method, boxed);
        self
    }

    pub fn get<H, T>(self, handler: H) -> Self
    where
        H: EndpointHandler<T, S>,
        T: 'static,
    {
        self.on(Method::Get, handler)
    }

    pub fn post<H, T>(self, handler: H) -> Self
    where
        H: EndpointHandler<T, S>,
        T: 'static,
    {
        self.on(Method::Post, handler)
    }

    pub fn put<H, T>(self, handler: H) -> Self
    where
        H: EndpointHandler<T, S>,
        T: 'static,
    {
        self.on(Method::Put, handler)
    }

    pub fn patch<H, T>(self, handler: H) -> Self
    where
        H: EndpointHandler<T, S>,
        T: 'static,
    {
        self.on(Method::Patch, handler)
    }

    pub fn delete<H, T>(self, handler: H) -> Self
    where
        H: EndpointHandler<T, S>,
        T: 'static,
    {
        self.on(Method::Delete, handler)
    }
}

pub fn get<S: 'static, H, T>(handler: H) -> MethodRouter<S>
where
    H: EndpointHandler<T, S>,
    T: 'static,
{
    MethodRouter::new().get(handler)
}

pub fn post<S: 'static, H, T>(handler: H) -> MethodRouter<S>
where
    H: EndpointHandler<T, S>,
    T: 'static,
{
    MethodRouter::new().post(handler)
}

struct RouteEntry<S> {
    raw_pattern: String,
    segments: Vec<Segment>,
    methods: BTreeMap<Method, BoxedHandler<S>>,
}

pub type MiddlewareLayer<S> =
    Arc<dyn Fn(Request, &S, &dyn Fn(Request, &S) -> Response) -> Response + Send + Sync>;

pub struct Router<S> {
    routes: Vec<RouteEntry<S>>,
    fallback: Option<BoxedHandler<S>>,
    layers: Vec<MiddlewareLayer<S>>,
}

impl<S: 'static> Default for Router<S> {
    fn default() -> Self {
        Self::new()
    }
}

fn parse_segments(pattern: &str) -> Result<Vec<Segment>, RouterError> {
    let trimmed = pattern.trim_matches('/');
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let parts: Vec<&str> = trimmed.split('/').collect();
    let mut out = Vec::with_capacity(parts.len());
    for (idx, part) in parts.iter().enumerate() {
        let seg = Segment::parse(part)?;
        if matches!(seg, Segment::Wildcard(_)) && idx + 1 != parts.len() {
            return Err(RouterError::InvalidPattern(
                "wildcard {*rest} chỉ được đứng ở đoạn cuối cùng".into(),
            ));
        }
        out.push(seg);
    }
    Ok(out)
}

fn match_segments(
    pattern: &[Segment],
    actual: &[&str],
) -> Option<(Vec<u8>, BTreeMap<String, String>)> {
    let mut params = BTreeMap::new();
    let mut score = Vec::with_capacity(pattern.len());

    for (idx, seg) in pattern.iter().enumerate() {
        match seg {
            Segment::Static(expected) => {
                let act = *actual.get(idx)?;
                if act != expected {
                    return None;
                }
                score.push(seg.priority());
            }
            Segment::Param(name) => {
                let act = *actual.get(idx)?;
                params.insert(name.clone(), act.to_string());
                score.push(seg.priority());
            }
            Segment::Wildcard(name) => {
                if idx >= actual.len() {
                    return None;
                }
                params.insert(name.clone(), actual[idx..].join("/"));
                score.push(seg.priority());
                return Some((score, params));
            }
        }
    }

    if actual.len() == pattern.len() {
        Some((score, params))
    } else {
        None
    }
}

impl<S: 'static> Router<S> {
    pub fn new() -> Self {
        Self {
            routes: Vec::new(),
            fallback: None,
            layers: Vec::new(),
        }
    }

    pub fn try_route(
        mut self,
        pattern: &str,
        method_router: MethodRouter<S>,
    ) -> Result<Self, RouterError> {
        let segments = parse_segments(pattern)?;
        if let Some(existing) = self.routes.iter_mut().find(|r| {
            r.segments.len() == segments.len()
                && r.segments
                    .iter()
                    .zip(segments.iter())
                    .all(|(a, b)| a.structural_eq(b))
        }) {
            for (method, handler) in method_router.handlers {
                if existing.methods.contains_key(&method) {
                    return Err(RouterError::Conflict(format!(
                        "phương thức {method} trên '{pattern}' trùng với tuyến '{}'",
                        existing.raw_pattern
                    )));
                }
                existing.methods.insert(method, handler);
            }
            return Ok(self);
        }

        self.routes.push(RouteEntry {
            raw_pattern: pattern.to_string(),
            segments,
            methods: method_router.handlers,
        });
        Ok(self)
    }

    pub fn route(self, pattern: &str, method_router: MethodRouter<S>) -> Self {
        self.try_route(pattern, method_router)
            .unwrap_or_else(|e| panic!("{e}"))
    }

    pub fn nest(mut self, prefix: &str, child: Router<S>) -> Self {
        let norm_prefix = prefix.trim_matches('/');
        assert!(!norm_prefix.is_empty(), "không thể nest tại '/' gốc");
        for entry in child.routes {
            let sub = entry.raw_pattern.trim_matches('/');
            let full = if sub.is_empty() {
                format!("/{norm_prefix}")
            } else {
                format!("/{norm_prefix}/{sub}")
            };
            let mut mr = MethodRouter::new();
            mr.handlers = entry.methods;
            self = self.route(&full, mr);
        }
        self
    }

    pub fn fallback<H, T>(mut self, handler: H) -> Self
    where
        H: EndpointHandler<T, S>,
        T: 'static,
    {
        self.fallback = Some(Arc::new(move |req, state| handler.call(req, state)));
        self
    }

    pub fn layer(mut self, mw: MiddlewareLayer<S>) -> Self {
        self.layers.push(mw);
        self
    }

    pub fn with_state(self, state: S) -> BoundApp<S> {
        BoundApp {
            router: self,
            state,
        }
    }

    pub fn handle(&self, req: Request, state: &S) -> Response {
        self.run_layers(0, req, state)
    }

    fn run_layers(&self, idx: usize, req: Request, state: &S) -> Response {
        if let Some(layer) = self.layers.get(idx) {
            let next =
                |next_req: Request, next_state: &S| self.run_layers(idx + 1, next_req, next_state);
            layer(req, state, &next)
        } else {
            self.dispatch(req, state)
        }
    }

    fn dispatch(&self, mut req: Request, state: &S) -> Response {
        let trimmed = req.parts.path.trim_matches('/');
        let actual: Vec<&str> = if trimmed.is_empty() {
            Vec::new()
        } else {
            trimmed.split('/').collect()
        };

        type RouteMatch<'a, T> = (Vec<u8>, &'a RouteEntry<T>, BTreeMap<String, String>);
        let mut best: Option<RouteMatch<'_, S>> = None;
        for entry in &self.routes {
            if let Some((score, params)) = match_segments(&entry.segments, &actual) {
                let replace = match &best {
                    None => true,
                    Some((best_score, _, _)) => score > *best_score,
                };
                if replace {
                    best = Some((score, entry, params));
                }
            }
        }

        let Some((_, matched, params)) = best else {
            return match &self.fallback {
                Some(fb) => fb(req, state),
                None => AppError::NotFound("tuyến API không tồn tại".into()).into_response(),
            };
        };

        req.parts.path_params = params;
        if let Some(handler) = matched.methods.get(&req.parts.method) {
            return handler(req, state);
        }
        // Tự động ánh xạ HEAD -> GET và xóa thân phản hồi theo chuẩn HTTP/Axum.
        if req.parts.method == Method::Head
            && let Some(get_handler) = matched.methods.get(&Method::Get)
        {
            let mut res = get_handler(req, state);
            res.body.clear();
            return res;
        }

        let mut allowed: BTreeSet<&'static str> =
            matched.methods.keys().map(|m| m.as_str()).collect();
        if matched.methods.contains_key(&Method::Get) {
            allowed.insert("HEAD");
        }
        let allow_header: Vec<&str> = allowed.into_iter().collect();
        AppError::MethodNotAllowed("phương thức HTTP không được phép trên tuyến này".into())
            .into_response()
            .with_header("allow", allow_header.join(","))
    }
}

pub struct BoundApp<S> {
    router: Router<S>,
    state: S,
}

impl<S: 'static> BoundApp<S> {
    pub fn handle(&self, req: Request) -> Response {
        self.router.handle(req, &self.state)
    }

    pub fn state(&self) -> &S {
        &self.state
    }
}

// ============================================================================
// 6. TRẠNG THÁI CHIA SẺ & LÕI NGHIỆP VỤ THUẦN (AppState + RwLock + Optimistic Version)
// ============================================================================

#[derive(Debug, Clone)]
pub struct ServiceConfig {
    pub admin_token: String,
    pub max_body_bytes: usize,
}

impl Default for ServiceConfig {
    fn default() -> Self {
        Self {
            admin_token: "dev-admin-secret".into(),
            max_body_bytes: 16 * 1024,
        }
    }
}

#[derive(Debug, Default)]
pub struct CatalogStore {
    products: BTreeMap<u64, Product>,
    sku_index: BTreeMap<String, u64>,
    next_id: u64,
}

#[derive(Debug, Clone, Default)]
pub struct CatalogHandle(pub Arc<RwLock<CatalogStore>>);

#[derive(Debug, Default)]
pub struct RequestMetrics {
    pub total_requests: AtomicU64,
}

#[derive(Debug, Clone, Default)]
pub struct MetricsHandle(pub Arc<RequestMetrics>);

#[derive(Debug, Clone, Default)]
pub struct AppState {
    pub catalog: CatalogHandle,
    pub config: ServiceConfig,
    pub metrics: MetricsHandle,
}

impl FromRef<AppState> for CatalogHandle {
    fn from_ref(input: &AppState) -> Self {
        input.catalog.clone()
    }
}

impl FromRef<AppState> for ServiceConfig {
    fn from_ref(input: &AppState) -> Self {
        input.config.clone()
    }
}

impl FromRef<AppState> for MetricsHandle {
    fn from_ref(input: &AppState) -> Self {
        input.metrics.clone()
    }
}

fn validate_product_fields(sku: &str, name: &str, price: u64) -> Result<(), AppError> {
    if sku.trim().is_empty() || sku.len() > 32 {
        return Err(AppError::Validation(
            "SKU phải dài từ 1 đến 32 ký tự".into(),
        ));
    }
    if name.trim().is_empty() || name.chars().count() > 120 {
        return Err(AppError::Validation(
            "tên sản phẩm phải dài từ 1 đến 120 ký tự".into(),
        ));
    }
    if price == 0 || price > 1_000_000_000 {
        return Err(AppError::Validation(
            "giá phải nằm trong khoảng 1..=1_000_000_000".into(),
        ));
    }
    Ok(())
}

impl CatalogHandle {
    fn read_guard(&self) -> Result<RwLockReadGuard<'_, CatalogStore>, AppError> {
        self.0
            .read()
            .map_err(|_| AppError::Internal("khóa đọc kho dữ liệu bị nhiễm độc".into()))
    }

    fn write_guard(&self) -> Result<RwLockWriteGuard<'_, CatalogStore>, AppError> {
        self.0
            .write()
            .map_err(|_| AppError::Internal("khóa ghi kho dữ liệu bị nhiễm độc".into()))
    }

    pub fn list(&self, query: &ProductQuery) -> Result<Vec<Product>, AppError> {
        if let (Some(min), Some(max)) = (query.min_price, query.max_price)
            && min > max
        {
            return Err(AppError::BadRequest(
                "min_price không được lớn hơn max_price".into(),
            ));
        }
        let keyword = query.q.as_deref().map(str::to_lowercase);
        // Sao chép ảnh chụp nhanh ra ngoài trước khi nhả RwLockReadGuard.
        let mut items: Vec<Product> = {
            let store = self.read_guard()?;
            store
                .products
                .values()
                .filter(|p| {
                    if let Some(kw) = &keyword
                        && !p.name.to_lowercase().contains(kw)
                        && !p.sku.to_lowercase().contains(kw)
                    {
                        return false;
                    }
                    if let Some(min) = query.min_price
                        && p.price < min
                    {
                        return false;
                    }
                    if let Some(max) = query.max_price
                        && p.price > max
                    {
                        return false;
                    }
                    if let Some(true) = query.in_stock
                        && p.stock == 0
                    {
                        return false;
                    }
                    if let Some(false) = query.in_stock
                        && p.stock > 0
                    {
                        return false;
                    }
                    true
                })
                .cloned()
                .collect()
        };
        if let Some(limit) = query.limit {
            items.truncate(limit);
        }
        Ok(items)
    }

    pub fn featured(&self) -> Result<Vec<Product>, AppError> {
        let store = self.read_guard()?;
        Ok(store
            .products
            .values()
            .filter(|p| p.stock > 0)
            .take(3)
            .cloned()
            .collect())
    }

    pub fn get(&self, id: u64) -> Result<Product, AppError> {
        let store = self.read_guard()?;
        store
            .products
            .get(&id)
            .cloned()
            .ok_or_else(|| AppError::NotFound(format!("không tìm thấy sản phẩm #{id}")))
    }

    pub fn create(&self, input: NewProduct) -> Result<Product, AppError> {
        validate_product_fields(&input.sku, &input.name, input.price)?;
        let sku_key = input.sku.trim().to_ascii_uppercase();
        let mut store = self.write_guard()?;
        if store.sku_index.contains_key(&sku_key) {
            return Err(AppError::Conflict(format!("SKU '{sku_key}' đã tồn tại")));
        }
        store.next_id += 1;
        let id = store.next_id;
        let product = Product {
            id,
            sku: sku_key.clone(),
            name: input.name.trim().to_string(),
            price: input.price,
            stock: input.stock,
            version: 1,
        };
        store.sku_index.insert(sku_key, id);
        store.products.insert(id, product.clone());
        Ok(product)
    }

    pub fn update(&self, id: u64, input: UpdateProduct) -> Result<Product, AppError> {
        validate_product_fields(&input.sku, &input.name, input.price)?;
        let new_sku = input.sku.trim().to_ascii_uppercase();
        let mut store = self.write_guard()?;
        if let Some(&owner_id) = store.sku_index.get(&new_sku)
            && owner_id != id
        {
            return Err(AppError::Conflict(format!(
                "SKU '{new_sku}' đang thuộc sản phẩm khác"
            )));
        }
        let existing = store
            .products
            .get(&id)
            .ok_or_else(|| AppError::NotFound(format!("không tìm thấy sản phẩm #{id}")))?
            .clone();
        if let Some(expected) = input.expected_version
            && expected != existing.version
        {
            return Err(AppError::Conflict(format!(
                "xung đột phiên bản: kỳ vọng {expected}, hiện tại là {}",
                existing.version
            )));
        }
        store.sku_index.remove(&existing.sku);
        store.sku_index.insert(new_sku.clone(), id);
        let updated = Product {
            id,
            sku: new_sku,
            name: input.name.trim().to_string(),
            price: input.price,
            stock: input.stock,
            version: existing.version + 1,
        };
        store.products.insert(id, updated.clone());
        Ok(updated)
    }

    pub fn patch(&self, id: u64, input: PatchProduct) -> Result<Product, AppError> {
        let mut store = self.write_guard()?;
        let existing = store
            .products
            .get_mut(&id)
            .ok_or_else(|| AppError::NotFound(format!("không tìm thấy sản phẩm #{id}")))?;
        let next_name = input.name.unwrap_or_else(|| existing.name.clone());
        let next_price = input.price.unwrap_or(existing.price);
        let next_stock = input.stock.unwrap_or(existing.stock);
        validate_product_fields(&existing.sku, &next_name, next_price)?;
        existing.name = next_name.trim().to_string();
        existing.price = next_price;
        existing.stock = next_stock;
        existing.version += 1;
        Ok(existing.clone())
    }

    pub fn delete(&self, id: u64) -> Result<(), AppError> {
        let mut store = self.write_guard()?;
        let removed = store
            .products
            .remove(&id)
            .ok_or_else(|| AppError::NotFound(format!("không tìm thấy sản phẩm #{id}")))?;
        store.sku_index.remove(&removed.sku);
        Ok(())
    }

    pub fn summary(&self) -> Result<(usize, u64, u64), AppError> {
        let store = self.read_guard()?;
        let total_products = store.products.len();
        let total_stock: u64 = store.products.values().map(|p| u64::from(p.stock)).sum();
        Ok((total_products, total_stock, store.next_id))
    }
}

// ============================================================================
// 7. VỎ HTTP MỎNG (Handlers) + MIDDLEWARE + ĐĂNG KÝ ROUTER
// ============================================================================

pub fn health_check() -> JsonBody<HealthStatus> {
    JsonBody(HealthStatus {
        status: "ok",
        service: "ch61-pure-std",
    })
}

pub fn list_products(
    State(catalog): State<CatalogHandle>,
    Query(query): Query<ProductQuery>,
) -> Result<JsonBody<Vec<Product>>, AppError> {
    catalog.list(&query).map(JsonBody)
}

pub fn featured_products(
    State(catalog): State<CatalogHandle>,
) -> Result<JsonBody<Vec<Product>>, AppError> {
    catalog.featured().map(JsonBody)
}

pub fn get_product(
    State(catalog): State<CatalogHandle>,
    Path(id): Path<u64>,
) -> Result<JsonBody<Product>, AppError> {
    catalog.get(id).map(JsonBody)
}

pub fn create_product(
    State(catalog): State<CatalogHandle>,
    JsonPayload(input): JsonPayload<NewProduct>,
) -> Result<(StatusCode, Response), AppError> {
    let created = catalog.create(input)?;
    let res = Response::json_raw(StatusCode::CREATED, created.to_json())
        .with_header("location", format!("/products/{}", created.id));
    Ok((StatusCode::CREATED, res))
}

pub fn update_product(
    State(catalog): State<CatalogHandle>,
    Path(id): Path<u64>,
    JsonPayload(input): JsonPayload<UpdateProduct>,
) -> Result<JsonBody<Product>, AppError> {
    catalog.update(id, input).map(JsonBody)
}

pub fn patch_product(
    State(catalog): State<CatalogHandle>,
    Path(id): Path<u64>,
    JsonPayload(input): JsonPayload<PatchProduct>,
) -> Result<JsonBody<Product>, AppError> {
    catalog.patch(id, input).map(JsonBody)
}

pub fn delete_product(
    State(catalog): State<CatalogHandle>,
    Path(id): Path<u64>,
) -> Result<StatusCode, AppError> {
    catalog.delete(id)?;
    Ok(StatusCode::NO_CONTENT)
}

pub fn static_asset_stub(Path(rest): Path<String>) -> Response {
    Response::text(StatusCode::OK, format!("asset:{rest}"))
}

pub fn admin_stats(
    _admin: BearerAdmin,
    State(catalog): State<CatalogHandle>,
    State(metrics): State<MetricsHandle>,
) -> Result<JsonBody<CatalogStats>, AppError> {
    let (total_products, total_stock, next_id) = catalog.summary()?;
    Ok(JsonBody(CatalogStats {
        total_products,
        total_stock,
        total_requests: metrics.0.total_requests.load(Ordering::Relaxed),
        next_id,
    }))
}

fn not_found_fallback() -> AppError {
    AppError::NotFound("tuyến API không tồn tại".into())
}

pub fn request_id_middleware() -> MiddlewareLayer<AppState> {
    Arc::new(|req, state, next| {
        let seq = state
            .metrics
            .0
            .total_requests
            .fetch_add(1, Ordering::Relaxed)
            + 1;
        let res = next(req, state);
        res.with_header("x-request-id", format!("req-{seq}"))
    })
}

pub fn build_router() -> Router<AppState> {
    let admin_router = Router::new().route("/stats", get(admin_stats));

    Router::new()
        .route("/health", get(health_check))
        .route("/products", get(list_products).post(create_product))
        .route("/products/featured", get(featured_products))
        .route(
            "/products/{id}",
            get(get_product)
                .put(update_product)
                .patch(patch_product)
                .delete(delete_product),
        )
        .route("/files/{*rest}", get(static_asset_stub))
        .nest("/admin", admin_router)
        .fallback(not_found_fallback)
        .layer(request_id_middleware())
}

pub fn build_app(state: AppState) -> BoundApp<AppState> {
    build_router().with_state(state)
}

fn main() {
    println!("══════════════════════════════════════════════════════════════════");
    println!("  CHƯƠNG 61: KIẾN TRÚC BACKEND WEB AXUM 0.8 (LÕI THUẦN STD)     ");
    println!("══════════════════════════════════════════════════════════════════");

    let app = build_app(AppState::default());

    let cases = vec![
        Request::new(Method::Get, "/health"),
        Request::new(Method::Post, "/products")
            .with_json(r#"{"sku":"KB-01","name":"Bàn phím cơ","price":1200000,"stock":10}"#),
        Request::new(Method::Post, "/products")
            .with_json(r#"{"sku":"MS-02","name":"Chuột không dây","price":350000,"stock":25}"#),
        Request::new(Method::Get, "/products?min_price=300000&limit=5"),
        Request::new(Method::Get, "/products/featured"),
        Request::new(Method::Get, "/products/1"),
        Request::new(Method::Head, "/products/1"),
        Request::new(Method::Get, "/products/99"),
        Request::new(Method::Get, "/products/abc"),
        Request::new(Method::Post, "/products").with_body(b"plain".to_vec()),
        Request::new(Method::Post, "/products").with_json("{broken:"),
        Request::new(Method::Post, "/products")
            .with_json(r#"{"sku":"ER-1","name":"X","price":"free","stock":1}"#),
        Request::new(Method::Options, "/products/1"),
        Request::new(Method::Get, "/files/docs/rust/axum.md"),
        Request::new(Method::Get, "/admin/stats"),
        Request::new(Method::Get, "/admin/stats").with_bearer("wrong-token"),
        Request::new(Method::Get, "/admin/stats").with_bearer("dev-admin-secret"),
        Request::new(Method::Delete, "/products/2"),
    ];

    for req in cases {
        let method = req.parts.method;
        let path = req.parts.path.clone();
        let res = app.handle(req);
        let req_id = res.headers.get("x-request-id").unwrap_or("-");
        println!(
            "  [{req_id:<6}] {:<7} {:<24} -> {} {}",
            method.as_str(),
            path,
            res.status,
            res.body_str()
        );
    }
}

// ============================================================================
// 8. KIỂM THỬ ĐƠN VỊ TOÀN DIỆN (24 unit tests ngoại tuyến, tất định)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn test_app() -> BoundApp<AppState> {
        build_app(AppState::default())
    }

    fn post_product(
        app: &BoundApp<AppState>,
        sku: &str,
        name: &str,
        price: u64,
        stock: u32,
    ) -> Response {
        let payload =
            format!(r#"{{"sku":"{sku}","name":"{name}","price":{price},"stock":{stock}}}"#);
        app.handle(Request::new(Method::Post, "/products").with_json(&payload))
    }

    #[test]
    fn t01_health_check_and_request_id_header() {
        let app = test_app();
        let res = app.handle(Request::new(Method::Get, "/health"));
        assert_eq!(res.status, StatusCode::OK);
        assert_eq!(res.headers.get("x-request-id"), Some("req-1"));
        assert!(res.body_str().contains("\"status\":\"ok\""));
    }

    #[test]
    fn t02_create_and_get_product_happy_path() {
        let app = test_app();
        let created = post_product(&app, "bk-01", "Sách Rust", 450_000, 12);
        assert_eq!(created.status, StatusCode::CREATED);
        assert_eq!(created.headers.get("location"), Some("/products/1"));
        assert!(created.body_str().contains("\"sku\":\"BK-01\""));

        let fetched = app.handle(Request::new(Method::Get, "/products/1"));
        assert_eq!(fetched.status, StatusCode::OK);
        assert!(fetched.body_str().contains("\"name\":\"Sách Rust\""));
        assert!(fetched.body_str().contains("\"version\":1"));
    }

    #[test]
    fn t03_list_products_sorted_and_filtered_by_query() {
        let app = test_app();
        post_product(&app, "P1", "Bàn phím", 1_200_000, 5);
        post_product(&app, "P2", "Chuột", 350_000, 0);
        post_product(&app, "P3", "Lót chuột", 150_000, 10);

        let res = app.handle(Request::new(
            Method::Get,
            "/products?q=chu%E1%BB%99t&min_price=100000&max_price=400000&in_stock=true",
        ));
        assert_eq!(res.status, StatusCode::OK);
        assert!(res.body_str().contains("\"sku\":\"P3\""));
        assert!(!res.body_str().contains("\"sku\":\"P2\""));

        let limited = app.handle(Request::new(Method::Get, "/products?limit=2"));
        assert_eq!(limited.status, StatusCode::OK);
        assert!(limited.body_str().contains("\"sku\":\"P1\""));
        assert!(limited.body_str().contains("\"sku\":\"P2\""));
        assert!(!limited.body_str().contains("\"sku\":\"P3\""));
    }

    #[test]
    fn t04_malformed_query_or_inverted_price_range_returns_400() {
        let app = test_app();
        let bad_num = app.handle(Request::new(Method::Get, "/products?min_price=abc"));
        assert_eq!(bad_num.status, StatusCode::BAD_REQUEST);

        let bad_range = app.handle(Request::new(
            Method::Get,
            "/products?min_price=500&max_price=100",
        ));
        assert_eq!(bad_range.status, StatusCode::BAD_REQUEST);
    }

    #[test]
    fn t05_head_request_delegates_to_get_with_empty_body() {
        let app = test_app();
        post_product(&app, "H1", "Tai nghe", 900_000, 4);
        let head = app.handle(Request::new(Method::Head, "/products/1"));
        assert_eq!(head.status, StatusCode::OK);
        assert!(head.body.is_empty());
        assert_eq!(head.headers.get("content-type"), Some("application/json"));
    }

    #[test]
    fn t06_static_route_beats_dynamic_param_regardless_of_order() {
        let r: Router<AppState> = Router::new()
            .route("/products/{id}", get(get_product))
            .route("/products/featured", get(featured_products));
        let app = r.with_state(AppState::default());
        let seeded = post_product(&build_app(app.state().clone()), "F1", "Loa", 500_000, 3);
        assert_eq!(seeded.status, StatusCode::CREATED);
        let res = app.handle(Request::new(Method::Get, "/products/featured"));
        assert_eq!(res.status, StatusCode::OK);
        assert!(res.body_str().starts_with('['));
    }

    #[test]
    fn t07_wildcard_catch_all_captures_nested_segments() {
        let app = test_app();
        let res = app.handle(Request::new(Method::Get, "/files/assets/css/app.css"));
        assert_eq!(res.status, StatusCode::OK);
        assert_eq!(res.body_str(), "asset:assets/css/app.css");
    }

    #[test]
    fn t08_unknown_route_hits_json_fallback_404() {
        let app = test_app();
        let res = app.handle(Request::new(Method::Get, "/unknown/endpoint"));
        assert_eq!(res.status, StatusCode::NOT_FOUND);
        assert!(res.body_str().contains("\"error\":\"NOT_FOUND\""));
    }

    #[test]
    fn t09_wrong_method_returns_405_with_sorted_allow_header() {
        let app = test_app();
        let res = app.handle(Request::new(Method::Post, "/products/1"));
        assert_eq!(res.status, StatusCode::METHOD_NOT_ALLOWED);
        assert_eq!(res.headers.get("allow"), Some("DELETE,GET,HEAD,PATCH,PUT"));
    }

    #[test]
    fn t10_route_conflict_detection_rejects_duplicate_param_shape() {
        let res = Router::<AppState>::new()
            .route("/products/{id}", get(get_product))
            .try_route("/products/{product_id}", get(get_product));
        assert!(matches!(res, Err(RouterError::Conflict(_))));
    }

    #[test]
    fn t11_wildcard_not_at_end_is_rejected() {
        let res = Router::<AppState>::new().try_route("/files/{*rest}/raw", get(static_asset_stub));
        assert!(matches!(res, Err(RouterError::InvalidPattern(_))));
    }

    #[test]
    fn t12_non_numeric_path_param_returns_400() {
        let app = test_app();
        let res = app.handle(Request::new(Method::Get, "/products/not-a-number"));
        assert_eq!(res.status, StatusCode::BAD_REQUEST);
        assert!(res.body_str().contains("\"error\":\"BAD_REQUEST\""));
    }

    #[test]
    fn t13_missing_or_wrong_content_type_returns_415() {
        let app = test_app();
        let res = app.handle(
            Request::new(Method::Post, "/products")
                .with_body(br#"{"sku":"A","name":"B","price":10,"stock":1}"#.to_vec()),
        );
        assert_eq!(res.status, StatusCode::UNSUPPORTED_MEDIA_TYPE);
    }

    #[test]
    fn t14_oversized_payload_returns_413() {
        let state = AppState {
            config: ServiceConfig {
                admin_token: "sec".into(),
                max_body_bytes: 32,
            },
            ..AppState::default()
        };
        let app = build_app(state);
        let big = format!(
            r#"{{"sku":"BIG","name":"{}","price":10,"stock":1}}"#,
            "x".repeat(64)
        );
        let res = app.handle(Request::new(Method::Post, "/products").with_json(&big));
        assert_eq!(res.status, StatusCode::PAYLOAD_TOO_LARGE);
    }

    #[test]
    fn t15_malformed_json_syntax_returns_400() {
        let app = test_app();
        let res = app.handle(Request::new(Method::Post, "/products").with_json("{name:"));
        assert_eq!(res.status, StatusCode::BAD_REQUEST);
    }

    #[test]
    fn t16_wrong_json_schema_or_missing_field_returns_422() {
        let app = test_app();
        let wrong_type = app.handle(
            Request::new(Method::Post, "/products")
                .with_json(r#"{"sku":"A","name":"B","price":"abc","stock":1}"#),
        );
        assert_eq!(wrong_type.status, StatusCode::UNPROCESSABLE_CONTENT);

        let missing = app.handle(
            Request::new(Method::Post, "/products")
                .with_json(r#"{"sku":"A","price":100,"stock":1}"#),
        );
        assert_eq!(missing.status, StatusCode::UNPROCESSABLE_CONTENT);
    }

    #[test]
    fn t17_business_validation_rejects_empty_name_or_zero_price_with_422() {
        let app = test_app();
        let empty_name = post_product(&app, "S1", "   ", 100, 1);
        assert_eq!(empty_name.status, StatusCode::UNPROCESSABLE_CONTENT);

        let zero_price = post_product(&app, "S2", "Hợp lệ", 0, 1);
        assert_eq!(zero_price.status, StatusCode::UNPROCESSABLE_CONTENT);
    }

    #[test]
    fn t18_duplicate_sku_returns_409_conflict() {
        let app = test_app();
        assert_eq!(
            post_product(&app, "sku-9", "A", 10, 1).status,
            StatusCode::CREATED
        );
        let dup = post_product(&app, "SKU-9", "B", 20, 2);
        assert_eq!(dup.status, StatusCode::CONFLICT);
    }

    #[test]
    fn t19_put_update_optimistic_version_and_stale_conflict() {
        let app = test_app();
        post_product(&app, "U1", "Cũ", 100, 2);

        let ok =
            app.handle(Request::new(Method::Put, "/products/1").with_json(
                r#"{"sku":"U1","name":"Mới","price":200,"stock":5,"expected_version":1}"#,
            ));
        assert_eq!(ok.status, StatusCode::OK);
        assert!(ok.body_str().contains("\"version\":2"));

        let stale = app.handle(Request::new(Method::Put, "/products/1").with_json(
            r#"{"sku":"U1","name":"Ghi đè","price":300,"stock":6,"expected_version":1}"#,
        ));
        assert_eq!(stale.status, StatusCode::CONFLICT);
    }

    #[test]
    fn t20_patch_partial_update_preserves_unspecified_fields() {
        let app = test_app();
        post_product(&app, "PT1", "Màn hình", 3_000_000, 8);
        let patched = app
            .handle(Request::new(Method::Patch, "/products/1").with_json(r#"{"price":2800000}"#));
        assert_eq!(patched.status, StatusCode::OK);
        assert!(patched.body_str().contains("\"name\":\"Màn hình\""));
        assert!(patched.body_str().contains("\"price\":2800000"));
        assert!(patched.body_str().contains("\"stock\":8"));
        assert!(patched.body_str().contains("\"version\":2"));
    }

    #[test]
    fn t21_delete_product_returns_204_then_404_on_repeat() {
        let app = test_app();
        post_product(&app, "D1", "Cáp", 50_000, 3);
        let del1 = app.handle(Request::new(Method::Delete, "/products/1"));
        assert_eq!(del1.status, StatusCode::NO_CONTENT);
        assert!(del1.body.is_empty());

        let del2 = app.handle(Request::new(Method::Delete, "/products/1"));
        assert_eq!(del2.status, StatusCode::NOT_FOUND);
    }

    #[test]
    fn t22_nested_admin_stats_enforces_401_403_and_200() {
        let app = test_app();
        post_product(&app, "A1", "SSD", 1_500_000, 7);

        let no_hdr = app.handle(Request::new(Method::Get, "/admin/stats"));
        assert_eq!(no_hdr.status, StatusCode::UNAUTHORIZED);

        let wrong_scheme = app.handle(
            Request::new(Method::Get, "/admin/stats").with_header("authorization", "Basic abc"),
        );
        assert_eq!(wrong_scheme.status, StatusCode::UNAUTHORIZED);

        let bad_token = app.handle(Request::new(Method::Get, "/admin/stats").with_bearer("bad"));
        assert_eq!(bad_token.status, StatusCode::FORBIDDEN);

        let ok =
            app.handle(Request::new(Method::Get, "/admin/stats").with_bearer("dev-admin-secret"));
        assert_eq!(ok.status, StatusCode::OK);
        assert!(ok.body_str().contains("\"total_products\":1"));
        assert!(ok.body_str().contains("\"total_stock\":7"));
        assert!(ok.body_str().contains("\"total_requests\":5"));
    }

    #[test]
    fn t23_json_escape_handles_quotes_and_newlines() {
        let app = test_app();
        let res = app.handle(
            Request::new(Method::Post, "/products")
                .with_json(r#"{"sku":"ESC-1","name":"Loa \"Pro\"\nGen 2","price":500,"stock":1}"#),
        );
        assert_eq!(res.status, StatusCode::CREATED);
        assert!(res.body_str().contains(r#"Loa \"Pro\"\nGen 2"#));
    }

    #[test]
    fn t24_concurrent_threads_create_unique_ids_without_race() {
        let app = Arc::new(test_app());
        let mut handles = Vec::new();
        for t in 0..4u64 {
            let shared = Arc::clone(&app);
            handles.push(std::thread::spawn(move || {
                for j in 0..5u64 {
                    let payload = format!(
                        r#"{{"sku":"T{t}-{j}","name":"Item {t}-{j}","price":100,"stock":1}}"#
                    );
                    let res =
                        shared.handle(Request::new(Method::Post, "/products").with_json(&payload));
                    assert_eq!(res.status, StatusCode::CREATED);
                }
            }));
        }
        for h in handles {
            h.join().unwrap();
        }
        let list = app.handle(Request::new(Method::Get, "/products"));
        assert_eq!(list.status, StatusCode::OK);
        let stats =
            app.handle(Request::new(Method::Get, "/admin/stats").with_bearer("dev-admin-secret"));
        assert!(stats.body_str().contains("\"total_products\":20"));
        assert!(stats.body_str().contains("\"next_id\":20"));
    }
}
