#![forbid(unsafe_code)]

//! Chương 51: Dịch vụ REST & gRPC thông lượng cao với Axum & Tonic.
//!
//! Crate này hiện thực hóa kiến trúc Cổng lai (Hybrid API Gateway) bằng 100% Rust 2024
//! thuần `std`, nối liền bốn tầng kỹ nghệ thực chiến:
//! - [`wire`]: Bộ mã hóa/giải mã định dạng dây Protocol Buffers (Varint LEB128, ZigZag,
//!   bỏ qua trường lạ, kiểm biên chống OOM/panic), đóng khung gRPC 5-byte và bộ phân tích JSON.
//! - [`http_extractor`]: Định tuyến kiểu tĩnh, tách `RequestParts` (`FromRequestParts`) khỏi
//!   `HttpRequest` tiêu thụ thân (`FromRequest`), phân biệt HTTP `400/415/422/404/405` và `IntoResponse`.
//! - [`tower_layer`]: Chuỗi phần mềm trung gian `Service` / `Layer` (Metrics, RateLimit,
//!   ConcurrencyLimit bằng CAS + RAII `Drop`, Deadline) dùng đồng hồ trừu tượng tất định.
//! - [`http2_grpc`]: Bộ đa dồn kênh HTTP/2 xen kẽ khung nhị phân, kiểm soát cửa sổ luồng,
//!   giới hạn luồng đồng thời và ước lượng nghẽn đầu hàng HTTP/1.1 vs HTTP/2 + TCP.
//! - [`gateway`]: Cổng lai `HybridGateway` chuyển tiếp REST/JSON ngoài biên thành gRPC/Protobuf nội bộ.

use std::sync::Arc;

pub mod wire {
    use std::fmt::{self, Display};

    /// Ngưỡng an toàn tối đa cho một khung gRPC/Protobuf (4 MiB) nhằm chặn tấn công cạn kiệt bộ nhớ.
    pub const MAX_FRAME_BYTES: usize = 4 * 1024 * 1024;

    /// Kiểu dây (Wire Type) theo đặc tả nhị phân chính thức của Protocol Buffers.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    #[repr(u8)]
    pub enum WireType {
        Varint = 0,
        Fixed64 = 1,
        LengthDelimited = 2,
        Fixed32 = 5,
    }

    impl WireType {
        /// Chuyển đổi 3 bit thấp của khóa trường thành `WireType` hợp lệ.
        pub fn from_u8(raw: u8) -> Result<Self, DecodeError> {
            match raw {
                0 => Ok(Self::Varint),
                1 => Ok(Self::Fixed64),
                2 => Ok(Self::LengthDelimited),
                5 => Ok(Self::Fixed32),
                other => Err(DecodeError::UnsupportedWireType(other)),
            }
        }
    }

    /// Thực thể Sản phẩm cốt lõi dùng chung giữa cổng REST/JSON và dịch vụ gRPC/Protobuf.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct ProductEntity {
        pub id: u64,
        pub name: String,
        pub price_cents: u64,
        pub in_stock: bool,
    }

    /// Dữ liệu đầu vào khi tạo sản phẩm mới qua cổng REST `POST /products`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct CreateProductPayload {
        pub name: String,
        pub price_cents: u64,
        pub in_stock: bool,
    }

    /// Lỗi giải mã gói tin nhị phân Protobuf hoặc khung thông điệp gRPC.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum DecodeError {
        Truncated,
        VarintTooLong,
        UnsupportedWireType(u8),
        InvalidUtf8,
        PayloadTooLarge { declared: usize, max: usize },
        InvalidGrpcFrame(&'static str),
        CompressionUnsupported(u8),
    }

    impl Display for DecodeError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::Truncated => write!(f, "gói tin nhị phân bị cắt cụt trước khi kết thúc"),
                Self::VarintTooLong => write!(f, "chuỗi varint vượt quá 10 byte cho kiểu 64-bit"),
                Self::UnsupportedWireType(wt) => {
                    write!(f, "kiểu dây Protobuf không được hỗ trợ: {wt}")
                }
                Self::InvalidUtf8 => write!(f, "trường chuỗi không phải UTF-8 hợp lệ"),
                Self::PayloadTooLarge { declared, max } => {
                    write!(
                        f,
                        "kích thước khai báo {declared} byte vượt trần an toàn {max} byte"
                    )
                }
                Self::InvalidGrpcFrame(reason) => write!(f, "khung gRPC không hợp lệ: {reason}"),
                Self::CompressionUnsupported(flag) => {
                    write!(f, "cờ nén gRPC {flag} chưa được hỗ trợ")
                }
            }
        }
    }

    impl std::error::Error for DecodeError {}

    /// Bộ mã hóa/giải mã nhị phân theo đúng định dạng dây của Protocol Buffers:
    /// `message Product { uint64 id = 1; uint64 price_cents = 2; bool in_stock = 3; string name = 4; }`
    pub struct ProtobufWireCodec;

    impl ProtobufWireCodec {
        /// Mã hóa số nguyên không dấu 64-bit bằng chuẩn LEB128 Varint.
        pub fn put_varint(mut n: u64, out: &mut Vec<u8>) {
            while n >= 0x80 {
                out.push(((n as u8) & 0x7F) | 0x80);
                n >>= 7;
            }
            out.push(n as u8);
        }

        /// Giải mã LEB128 Varint có kiểm tra độ dài tối đa 10 byte (64 bit) và phát hiện tràn bit.
        pub fn get_varint(bytes: &[u8], pos: &mut usize) -> Result<u64, DecodeError> {
            let mut result = 0u64;
            for (idx, shift) in (0..70).step_by(7).enumerate() {
                let byte = *bytes.get(*pos).ok_or(DecodeError::Truncated)?;
                *pos += 1;
                if idx == 9 && (byte & 0xFE) != 0 {
                    return Err(DecodeError::VarintTooLong);
                }
                result |= u64::from(byte & 0x7F) << shift;
                if (byte & 0x80) == 0 {
                    return Ok(result);
                }
            }
            Err(DecodeError::VarintTooLong)
        }

        /// Mã hóa ZigZag ánh xạ số nguyên có dấu (`sint64`) sao cho số âm nhỏ vẫn chỉ tốn 1 byte.
        pub const fn zigzag_encode(v: i64) -> u64 {
            ((v << 1) ^ (v >> 63)) as u64
        }

        /// Giải mã ZigZag khôi phục giá trị `i64` gốc từ `u64`.
        pub const fn zigzag_decode(u: u64) -> i64 {
            ((u >> 1) as i64) ^ (-((u & 1) as i64))
        }

        /// Ghi khóa trường `(field_number << 3) | wire_type` dưới dạng varint.
        pub fn put_key(field: u64, wire_type: WireType, out: &mut Vec<u8>) {
            Self::put_varint((field << 3) | u64::from(wire_type as u8), out);
        }

        /// Bỏ qua an toàn một trường chưa biết theo đúng kiểu dây nhằm bảo đảm tương thích xuôi/ngược.
        pub fn skip_field(
            bytes: &[u8],
            pos: &mut usize,
            wire_type: WireType,
        ) -> Result<(), DecodeError> {
            match wire_type {
                WireType::Varint => {
                    let _ = Self::get_varint(bytes, pos)?;
                    Ok(())
                }
                WireType::Fixed64 => {
                    let end = pos.checked_add(8).ok_or(DecodeError::Truncated)?;
                    let _ = bytes.get(*pos..end).ok_or(DecodeError::Truncated)?;
                    *pos = end;
                    Ok(())
                }
                WireType::Fixed32 => {
                    let end = pos.checked_add(4).ok_or(DecodeError::Truncated)?;
                    let _ = bytes.get(*pos..end).ok_or(DecodeError::Truncated)?;
                    *pos = end;
                    Ok(())
                }
                WireType::LengthDelimited => {
                    let declared_u64 = Self::get_varint(bytes, pos)?;
                    let declared = usize::try_from(declared_u64).map_err(|_| {
                        DecodeError::PayloadTooLarge {
                            declared: usize::MAX,
                            max: MAX_FRAME_BYTES,
                        }
                    })?;
                    if declared > MAX_FRAME_BYTES {
                        return Err(DecodeError::PayloadTooLarge {
                            declared,
                            max: MAX_FRAME_BYTES,
                        });
                    }
                    let end = pos.checked_add(declared).ok_or(DecodeError::Truncated)?;
                    let _ = bytes.get(*pos..end).ok_or(DecodeError::Truncated)?;
                    *pos = end;
                    Ok(())
                }
            }
        }

        /// Mã hóa thực thể `ProductEntity` sang chuỗi byte nhị phân Protobuf.
        pub fn encode_product(product: &ProductEntity) -> Vec<u8> {
            let mut bytes = Vec::with_capacity(24 + product.name.len());

            Self::put_key(1, WireType::Varint, &mut bytes);
            Self::put_varint(product.id, &mut bytes);

            Self::put_key(2, WireType::Varint, &mut bytes);
            Self::put_varint(product.price_cents, &mut bytes);

            Self::put_key(3, WireType::Varint, &mut bytes);
            Self::put_varint(u64::from(product.in_stock), &mut bytes);

            Self::put_key(4, WireType::LengthDelimited, &mut bytes);
            Self::put_varint(product.name.len() as u64, &mut bytes);
            bytes.extend_from_slice(product.name.as_bytes());

            bytes
        }

        /// Giải mã gói tin Protobuf thành `ProductEntity` với kiểm biên chặt chẽ, không bao giờ panic.
        pub fn decode_product(bytes: &[u8]) -> Result<ProductEntity, DecodeError> {
            if bytes.len() > MAX_FRAME_BYTES {
                return Err(DecodeError::PayloadTooLarge {
                    declared: bytes.len(),
                    max: MAX_FRAME_BYTES,
                });
            }
            let mut product = ProductEntity {
                id: 0,
                name: String::new(),
                price_cents: 0,
                in_stock: false,
            };

            let mut pos = 0;
            while pos < bytes.len() {
                let key = Self::get_varint(bytes, &mut pos)?;
                let field = key >> 3;
                let wire_type = WireType::from_u8((key & 0x7) as u8)?;

                match (field, wire_type) {
                    (1, WireType::Varint) => product.id = Self::get_varint(bytes, &mut pos)?,
                    (2, WireType::Varint) => {
                        product.price_cents = Self::get_varint(bytes, &mut pos)?;
                    }
                    (3, WireType::Varint) => {
                        product.in_stock = Self::get_varint(bytes, &mut pos)? != 0;
                    }
                    (4, WireType::LengthDelimited) => {
                        let declared_u64 = Self::get_varint(bytes, &mut pos)?;
                        let declared = usize::try_from(declared_u64).map_err(|_| {
                            DecodeError::PayloadTooLarge {
                                declared: usize::MAX,
                                max: MAX_FRAME_BYTES,
                            }
                        })?;
                        if declared > MAX_FRAME_BYTES {
                            return Err(DecodeError::PayloadTooLarge {
                                declared,
                                max: MAX_FRAME_BYTES,
                            });
                        }
                        let end = pos.checked_add(declared).ok_or(DecodeError::Truncated)?;
                        let payload = bytes.get(pos..end).ok_or(DecodeError::Truncated)?;
                        pos = end;
                        product.name = std::str::from_utf8(payload)
                            .map_err(|_| DecodeError::InvalidUtf8)?
                            .to_string();
                    }
                    _ => Self::skip_field(bytes, &mut pos, wire_type)?,
                }
            }

            Ok(product)
        }
    }

    /// Mã trạng thái chuẩn của giao thức gRPC (theo đặc tả HTTP/2 over gRPC).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    #[repr(u8)]
    pub enum GrpcStatus {
        Ok = 0,
        InvalidArgument = 3,
        DeadlineExceeded = 4,
        NotFound = 5,
        ResourceExhausted = 8,
        Internal = 13,
        Unavailable = 14,
    }

    impl GrpcStatus {
        pub const fn code(self) -> u8 {
            self as u8
        }

        pub const fn label(self) -> &'static str {
            match self {
                Self::Ok => "OK",
                Self::InvalidArgument => "INVALID_ARGUMENT",
                Self::DeadlineExceeded => "DEADLINE_EXCEEDED",
                Self::NotFound => "NOT_FOUND",
                Self::ResourceExhausted => "RESOURCE_EXHAUSTED",
                Self::Internal => "INTERNAL",
                Self::Unavailable => "UNAVAILABLE",
            }
        }

        /// Ánh xạ mã trạng thái gRPC nội bộ về mã HTTP chuẩn ở cổng biên REST.
        pub const fn to_http_status(self) -> u16 {
            match self {
                Self::Ok => 200,
                Self::InvalidArgument => 400,
                Self::DeadlineExceeded => 504,
                Self::NotFound => 404,
                Self::ResourceExhausted => 429,
                Self::Internal => 500,
                Self::Unavailable => 503,
            }
        }

        /// Ánh xạ ngược mã HTTP về mã trạng thái gRPC tương ứng.
        pub const fn from_http_status(status: u16) -> Self {
            match status {
                200..=299 => Self::Ok,
                400 | 415 | 422 => Self::InvalidArgument,
                404 => Self::NotFound,
                429 => Self::ResourceExhausted,
                503 => Self::Unavailable,
                504 => Self::DeadlineExceeded,
                _ => Self::Internal,
            }
        }
    }

    impl Display for GrpcStatus {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "gRPC {} (Code {})", self.label(), self.code())
        }
    }

    /// Khung thông điệp gRPC 5-byte tiêu chuẩn:
    /// `[Compressed-Flag: 1 byte][Message-Length (Big-Endian): 4 byte][Protobuf Payload: N byte]`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct GrpcFrame {
        pub compressed: bool,
        pub payload: Vec<u8>,
    }

    impl GrpcFrame {
        /// Đóng khung payload Protobuf thành thông điệp gRPC không nén (`Compressed-Flag = 0`).
        pub fn encode(payload: &[u8]) -> Result<Vec<u8>, DecodeError> {
            if payload.len() > MAX_FRAME_BYTES {
                return Err(DecodeError::PayloadTooLarge {
                    declared: payload.len(),
                    max: MAX_FRAME_BYTES,
                });
            }
            let len_u32 =
                u32::try_from(payload.len()).map_err(|_| DecodeError::PayloadTooLarge {
                    declared: payload.len(),
                    max: MAX_FRAME_BYTES,
                })?;
            let mut out = Vec::with_capacity(5 + payload.len());
            out.push(0);
            out.extend_from_slice(&len_u32.to_be_bytes());
            out.extend_from_slice(payload);
            Ok(out)
        }

        /// Tách khung gRPC kiểm tra đủ tiêu đề 5 byte, cờ nén và kích thước tải trọng chính xác.
        pub fn decode(frame: &[u8]) -> Result<Self, DecodeError> {
            if frame.len() < 5 {
                return Err(DecodeError::InvalidGrpcFrame("thiếu tiêu đề 5 byte"));
            }
            let compression_flag = frame[0];
            if compression_flag != 0 {
                return Err(DecodeError::CompressionUnsupported(compression_flag));
            }
            let len_bytes: [u8; 4] = frame[1..5]
                .try_into()
                .map_err(|_| DecodeError::InvalidGrpcFrame("không đọc được độ dài 4 byte"))?;
            let declared = u32::from_be_bytes(len_bytes) as usize;
            if declared > MAX_FRAME_BYTES {
                return Err(DecodeError::PayloadTooLarge {
                    declared,
                    max: MAX_FRAME_BYTES,
                });
            }
            let body = &frame[5..];
            if body.len() < declared {
                return Err(DecodeError::Truncated);
            }
            if body.len() > declared {
                return Err(DecodeError::InvalidGrpcFrame(
                    "dư byte thừa sau phần thân khung gRPC",
                ));
            }
            Ok(Self {
                compressed: false,
                payload: body.to_vec(),
            })
        }
    }

    /// Thoát ký tự đặc biệt khi tuần tự hóa chuỗi vào JSON để tránh phá cấu trúc hoặc tiêm khóa.
    pub fn json_escape(s: &str) -> String {
        let mut out = String::with_capacity(s.len());
        for c in s.chars() {
            match c {
                '"' => out.push_str("\\\""),
                '\\' => out.push_str("\\\\"),
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                '\t' => out.push_str("\\t"),
                c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
                c => out.push(c),
            }
        }
        out
    }

    /// Tuần tự hóa `ProductEntity` sang văn bản JSON.
    pub fn product_to_json(product: &ProductEntity) -> String {
        format!(
            r#"{{"id":{},"name":"{}","price_cents":{},"in_stock":{}}}"#,
            product.id,
            json_escape(&product.name),
            product.price_cents,
            product.in_stock
        )
    }

    /// Phân biệt rạch ròi lỗi cú pháp JSON (`400 Bad Request`) và lỗi kiểu/nghiệp vụ (`422`).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum JsonParseError {
        MalformedSyntax(&'static str),
        ValidationError(&'static str),
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum JsonTokenValue {
        Str(String),
        Int(u64),
        Bool(bool),
        InvalidType(&'static str),
    }

    fn skip_ws(bytes: &[u8], pos: &mut usize) {
        while let Some(&b) = bytes.get(*pos) {
            if b.is_ascii_whitespace() {
                *pos += 1;
            } else {
                break;
            }
        }
    }

    fn parse_json_string(bytes: &[u8], pos: &mut usize) -> Result<String, JsonParseError> {
        if bytes.get(*pos) != Some(&b'"') {
            return Err(JsonParseError::MalformedSyntax("thiếu dấu mở chuỗi '\"'"));
        }
        *pos += 1;
        let mut out = String::new();
        while let Some(&b) = bytes.get(*pos) {
            *pos += 1;
            match b {
                b'"' => return Ok(out),
                b'\\' => {
                    let esc = *bytes
                        .get(*pos)
                        .ok_or(JsonParseError::MalformedSyntax("chuỗi thoát bị cắt cụt"))?;
                    *pos += 1;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        _ => {
                            return Err(JsonParseError::MalformedSyntax(
                                "ký tự escape không hợp lệ",
                            ));
                        }
                    }
                }
                c if c < 0x20 => {
                    return Err(JsonParseError::MalformedSyntax(
                        "ký tự điều khiển thô không hợp lệ trong chuỗi JSON",
                    ));
                }
                _ => {
                    let start = *pos - 1;
                    if b < 0x80 {
                        out.push(b as char);
                    } else {
                        let s = std::str::from_utf8(&bytes[start..])
                            .map_err(|_| JsonParseError::MalformedSyntax("UTF-8 không hợp lệ"))?;
                        let ch = s
                            .chars()
                            .next()
                            .ok_or(JsonParseError::MalformedSyntax("UTF-8 rỗng"))?;
                        out.push(ch);
                        *pos = start + ch.len_utf8();
                    }
                }
            }
        }
        Err(JsonParseError::MalformedSyntax("thiếu dấu đóng chuỗi '\"'"))
    }

    fn parse_json_value(bytes: &[u8], pos: &mut usize) -> Result<JsonTokenValue, JsonParseError> {
        skip_ws(bytes, pos);
        let &first = bytes
            .get(*pos)
            .ok_or(JsonParseError::MalformedSyntax("thiếu giá trị JSON"))?;
        match first {
            b'"' => Ok(JsonTokenValue::Str(parse_json_string(bytes, pos)?)),
            b't' => {
                if bytes.get(*pos..*pos + 4) == Some(b"true") {
                    *pos += 4;
                    Ok(JsonTokenValue::Bool(true))
                } else {
                    Err(JsonParseError::MalformedSyntax("từ khóa không hợp lệ"))
                }
            }
            b'f' => {
                if bytes.get(*pos..*pos + 5) == Some(b"false") {
                    *pos += 5;
                    Ok(JsonTokenValue::Bool(false))
                } else {
                    Err(JsonParseError::MalformedSyntax("từ khóa không hợp lệ"))
                }
            }
            b'n' => {
                if bytes.get(*pos..*pos + 4) == Some(b"null") {
                    *pos += 4;
                    Ok(JsonTokenValue::InvalidType("null"))
                } else {
                    Err(JsonParseError::MalformedSyntax("từ khóa không hợp lệ"))
                }
            }
            b'-' => {
                *pos += 1;
                let start = *pos;
                while bytes.get(*pos).is_some_and(|b| b.is_ascii_digit()) {
                    *pos += 1;
                }
                if *pos == start {
                    return Err(JsonParseError::MalformedSyntax("số âm thiếu chữ số"));
                }
                Ok(JsonTokenValue::InvalidType("số âm"))
            }
            b'0'..=b'9' => {
                let start = *pos;
                while bytes.get(*pos).is_some_and(|b| b.is_ascii_digit()) {
                    *pos += 1;
                }
                if bytes.get(*pos) == Some(&b'.') {
                    *pos += 1;
                    let frac_start = *pos;
                    while bytes.get(*pos).is_some_and(|b| b.is_ascii_digit()) {
                        *pos += 1;
                    }
                    if *pos == frac_start {
                        return Err(JsonParseError::MalformedSyntax("số thực sai cú pháp"));
                    }
                    return Ok(JsonTokenValue::InvalidType("số thực"));
                }
                let raw = std::str::from_utf8(&bytes[start..*pos])
                    .map_err(|_| JsonParseError::MalformedSyntax("số không hợp lệ"))?;
                let num = raw
                    .parse::<u64>()
                    .map_err(|_| JsonParseError::ValidationError("giá trị số vượt phạm vi u64"))?;
                Ok(JsonTokenValue::Int(num))
            }
            _ => Err(JsonParseError::MalformedSyntax(
                "giá trị JSON không đúng định dạng",
            )),
        }
    }

    /// Phân tích JSON body thành `CreateProductPayload`, phản chiếu ranh giới `400` vs `422` của `axum::Json<T>`.
    pub fn parse_create_product_json(raw: &str) -> Result<CreateProductPayload, JsonParseError> {
        let bytes = raw.as_bytes();
        let mut pos = 0;
        skip_ws(bytes, &mut pos);
        if bytes.get(pos) != Some(&b'{') {
            return Err(JsonParseError::MalformedSyntax(
                "JSON phải là một object '{...}'",
            ));
        }
        pos += 1;
        skip_ws(bytes, &mut pos);

        let mut name: Option<String> = None;
        let mut price_cents: Option<u64> = None;
        let mut in_stock: Option<bool> = None;

        if bytes.get(pos) == Some(&b'}') {
            pos += 1;
            skip_ws(bytes, &mut pos);
            if pos != bytes.len() {
                return Err(JsonParseError::MalformedSyntax(
                    "ký tự thừa sau JSON object",
                ));
            }
            return Err(JsonParseError::ValidationError("thiếu trường 'name'"));
        }

        loop {
            skip_ws(bytes, &mut pos);
            let key = parse_json_string(bytes, &mut pos)?;
            skip_ws(bytes, &mut pos);
            if bytes.get(pos) != Some(&b':') {
                return Err(JsonParseError::MalformedSyntax(
                    "thiếu dấu ':' sau tên trường",
                ));
            }
            pos += 1;
            let val = parse_json_value(bytes, &mut pos)?;

            match key.as_str() {
                "name" => match val {
                    JsonTokenValue::Str(s) => name = Some(s),
                    _ => {
                        return Err(JsonParseError::ValidationError(
                            "trường 'name' phải là chuỗi",
                        ));
                    }
                },
                "price_cents" => match val {
                    JsonTokenValue::Int(n) => price_cents = Some(n),
                    _ => {
                        return Err(JsonParseError::ValidationError(
                            "trường 'price_cents' phải là số nguyên không âm",
                        ));
                    }
                },
                "in_stock" => match val {
                    JsonTokenValue::Bool(b) => in_stock = Some(b),
                    _ => {
                        return Err(JsonParseError::ValidationError(
                            "trường 'in_stock' phải là boolean",
                        ));
                    }
                },
                _ => {}
            }

            skip_ws(bytes, &mut pos);
            match bytes.get(pos) {
                Some(&b',') => {
                    pos += 1;
                }
                Some(&b'}') => {
                    pos += 1;
                    break;
                }
                _ => {
                    return Err(JsonParseError::MalformedSyntax(
                        "thiếu ',' hoặc '}' trong JSON object",
                    ));
                }
            }
        }

        skip_ws(bytes, &mut pos);
        if pos != bytes.len() {
            return Err(JsonParseError::MalformedSyntax(
                "ký tự thừa sau JSON object",
            ));
        }

        let name = name.ok_or(JsonParseError::ValidationError("thiếu trường 'name'"))?;
        if name.trim().is_empty() {
            return Err(JsonParseError::ValidationError(
                "tên sản phẩm không được để trống",
            ));
        }
        let price_cents = price_cents.ok_or(JsonParseError::ValidationError(
            "thiếu trường 'price_cents'",
        ))?;
        if price_cents == 0 {
            return Err(JsonParseError::ValidationError(
                "giá sản phẩm phải lớn hơn 0",
            ));
        }
        Ok(CreateProductPayload {
            name,
            price_cents,
            in_stock: in_stock.unwrap_or(true),
        })
    }
}

pub mod http_extractor {
    use std::collections::HashMap;
    use std::fmt::{self, Display};
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::{Arc, RwLock};

    use crate::wire::{
        CreateProductPayload, JsonParseError, ProductEntity, json_escape,
        parse_create_product_json, product_to_json,
    };

    /// Phương thức HTTP hỗ trợ tại cổng biên REST.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub enum HttpMethod {
        Get,
        Post,
        Put,
        Delete,
    }

    impl Display for HttpMethod {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str(match self {
                Self::Get => "GET",
                Self::Post => "POST",
                Self::Put => "PUT",
                Self::Delete => "DELETE",
            })
        }
    }

    /// Phần siêu dữ liệu (head) của yêu cầu HTTP: tách khỏi thân để cho phép mượn nhiều lần.
    /// Phản chiếu trực tiếp trait `axum::extract::FromRequestParts`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct RequestParts {
        pub method: HttpMethod,
        pub path: String,
        pub headers: HashMap<String, String>,
        pub path_params: HashMap<String, String>,
        pub client_ip: String,
    }

    impl RequestParts {
        /// Tra cứu header không phân biệt chữ hoa/thường.
        pub fn header(&self, name: &str) -> Option<&str> {
            self.headers
                .get(&name.to_ascii_lowercase())
                .map(String::as_str)
        }
    }

    /// Yêu cầu HTTP hoàn chỉnh gồm phần đầu và thân byte sở hữu (`FromRequest` tiêu thụ bằng move).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct HttpRequest {
        pub parts: RequestParts,
        pub body: Vec<u8>,
    }

    impl HttpRequest {
        pub fn new(method: HttpMethod, path: impl Into<String>) -> Self {
            Self {
                parts: RequestParts {
                    method,
                    path: path.into(),
                    headers: HashMap::new(),
                    path_params: HashMap::new(),
                    client_ip: String::from("127.0.0.1"),
                },
                body: Vec::new(),
            }
        }

        pub fn with_header(mut self, name: &str, value: impl Into<String>) -> Self {
            self.parts
                .headers
                .insert(name.to_ascii_lowercase(), value.into());
            self
        }

        pub fn with_client_ip(mut self, ip: impl Into<String>) -> Self {
            self.parts.client_ip = ip.into();
            self
        }

        pub fn with_body(mut self, body: impl Into<Vec<u8>>) -> Self {
            self.body = body.into();
            self
        }

        pub fn with_json_body(self, json: impl AsRef<str>) -> Self {
            self.with_header("content-type", "application/json")
                .with_body(json.as_ref().as_bytes().to_vec())
        }
    }

    /// Phản hồi HTTP chuẩn mực có mã trạng thái, kiểu nội dung, header bổ sung và thân JSON.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct HttpResponse {
        pub status: u16,
        pub content_type: &'static str,
        pub headers: Vec<(String, String)>,
        pub body: String,
    }

    impl HttpResponse {
        pub fn json(status: u16, body: impl Into<String>) -> Self {
            Self {
                status,
                content_type: "application/json",
                headers: Vec::new(),
                body: body.into(),
            }
        }

        pub fn with_header(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
            self.headers.push((key.into(), value.into()));
            self
        }
    }

    /// Giao ước chuyển đổi kiểu lỗi hoặc kết quả thành phản hồi HTTP (tương ứng `axum::response::IntoResponse`).
    pub trait IntoResponse {
        fn into_response(self) -> HttpResponse;
    }

    impl IntoResponse for HttpResponse {
        fn into_response(self) -> HttpResponse {
            self
        }
    }

    /// Lỗi miền của cổng REST với ánh xạ mã trạng thái HTTP đúng ngữ nghĩa.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum AppError {
        BadRequest(String),
        NotFound(String),
        MethodNotAllowed { allowed: &'static str },
        UnsupportedMediaType(&'static str),
        UnprocessableEntity(String),
        TooManyRequests { retry_after_ms: u64 },
        ServiceUnavailable(&'static str),
        GatewayTimeout(&'static str),
        Internal(String),
    }

    impl Display for AppError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::BadRequest(msg) => write!(f, "400 Bad Request: {msg}"),
                Self::NotFound(msg) => write!(f, "404 Not Found: {msg}"),
                Self::MethodNotAllowed { allowed } => {
                    write!(f, "405 Method Not Allowed (cho phép: {allowed})")
                }
                Self::UnsupportedMediaType(msg) => {
                    write!(f, "415 Unsupported Media Type: {msg}")
                }
                Self::UnprocessableEntity(msg) => write!(f, "422 Unprocessable Entity: {msg}"),
                Self::TooManyRequests { retry_after_ms } => {
                    write!(f, "429 Too Many Requests (thử lại sau {retry_after_ms} ms)")
                }
                Self::ServiceUnavailable(msg) => write!(f, "503 Service Unavailable: {msg}"),
                Self::GatewayTimeout(msg) => write!(f, "504 Gateway Timeout: {msg}"),
                Self::Internal(msg) => write!(f, "500 Internal Server Error: {msg}"),
            }
        }
    }

    impl std::error::Error for AppError {}

    impl IntoResponse for AppError {
        fn into_response(self) -> HttpResponse {
            let (status, msg) = match &self {
                Self::BadRequest(m) => (400, m.as_str()),
                Self::NotFound(m) => (404, m.as_str()),
                Self::MethodNotAllowed { .. } => {
                    (405, "phương thức HTTP không được hỗ trợ cho tuyến này")
                }
                Self::UnsupportedMediaType(m) => (415, *m),
                Self::UnprocessableEntity(m) => (422, m.as_str()),
                Self::TooManyRequests { .. } => (429, "vượt ngưỡng giới hạn tần suất yêu cầu"),
                Self::ServiceUnavailable(m) => (503, *m),
                Self::GatewayTimeout(m) => (504, *m),
                Self::Internal(m) => (500, m.as_str()),
            };
            let body = format!(r#"{{"error":"{}","status":{}}}"#, json_escape(msg), status);
            let mut resp = HttpResponse::json(status, body);
            match self {
                Self::MethodNotAllowed { allowed } => {
                    resp = resp.with_header("allow", allowed);
                }
                Self::TooManyRequests { retry_after_ms } => {
                    resp = resp.with_header("retry-after-ms", retry_after_ms.to_string());
                }
                _ => {}
            }
            resp
        }
    }

    /// Bộ trích xuất chỉ mượn `RequestParts` — có thể xuất hiện bất kỳ vị trí nào trong handler.
    pub trait FromRequestParts<S>: Sized {
        fn from_request_parts(parts: &RequestParts, state: &Arc<S>) -> Result<Self, AppError>;
    }

    /// Bộ trích xuất tiêu thụ toàn bộ `HttpRequest` (kể cả thân byte) — luôn đứng cuối danh sách tham số.
    pub trait FromRequest<S>: Sized {
        fn from_request(req: HttpRequest, state: &Arc<S>) -> Result<Self, AppError>;
    }

    /// Bộ trích xuất trạng thái dùng chung bọc trong `Arc<T>`.
    #[derive(Debug, Clone)]
    pub struct State<T>(pub T);

    impl<S> FromRequestParts<S> for State<Arc<S>> {
        fn from_request_parts(_parts: &RequestParts, state: &Arc<S>) -> Result<Self, AppError> {
            Ok(Self(Arc::clone(state)))
        }
    }

    /// Bộ trích xuất tham số động `{id}` trên URL và ép kiểu tĩnh sang `u64`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct PathU64(pub u64);

    impl<S> FromRequestParts<S> for PathU64 {
        fn from_request_parts(parts: &RequestParts, _state: &Arc<S>) -> Result<Self, AppError> {
            let raw = parts
                .path_params
                .get("id")
                .ok_or_else(|| AppError::BadRequest("thiếu tham số đường dẫn 'id'".into()))?;
            let id = raw.parse::<u64>().map_err(|_| {
                AppError::BadRequest(format!("tham số id='{raw}' không phải số u64"))
            })?;
            Ok(Self(id))
        }
    }

    /// Bộ trích xuất và xác thực thân JSON, tách rạch ròi mã lỗi `415`, `400` và `422`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct JsonBody<T>(pub T);

    impl<S> FromRequest<S> for JsonBody<CreateProductPayload> {
        fn from_request(req: HttpRequest, _state: &Arc<S>) -> Result<Self, AppError> {
            let ctype = req.parts.header("content-type").unwrap_or("");
            if !ctype.to_ascii_lowercase().starts_with("application/json") {
                return Err(AppError::UnsupportedMediaType(
                    "yêu cầu header Content-Type: application/json",
                ));
            }
            let text = std::str::from_utf8(&req.body)
                .map_err(|_| AppError::BadRequest("thân yêu cầu không phải UTF-8".into()))?;
            match parse_create_product_json(text) {
                Ok(payload) => Ok(Self(payload)),
                Err(JsonParseError::MalformedSyntax(reason)) => {
                    Err(AppError::BadRequest(reason.to_string()))
                }
                Err(JsonParseError::ValidationError(reason)) => {
                    Err(AppError::UnprocessableEntity(reason.to_string()))
                }
            }
        }
    }

    /// Trạng thái dùng chung an toàn đa luồng cho danh mục sản phẩm (`Send + Sync`).
    /// Dùng `RwLock` để nhiều luồng đọc song song; mọi khóa được nhả ngay trước bước mã hóa/gRPC.
    pub struct SharedAppState {
        catalog: RwLock<HashMap<u64, ProductEntity>>,
        next_id: AtomicU64,
    }

    impl Default for SharedAppState {
        fn default() -> Self {
            Self::new()
        }
    }

    impl SharedAppState {
        pub fn new() -> Self {
            let mut catalog = HashMap::new();
            catalog.insert(
                101,
                ProductEntity {
                    id: 101,
                    name: "Rust Masterclass Hardcover".to_string(),
                    price_cents: 550_000,
                    in_stock: true,
                },
            );
            catalog.insert(
                102,
                ProductEntity {
                    id: 102,
                    name: "Mechanical Keyboard 68-Key".to_string(),
                    price_cents: 1_200_000,
                    in_stock: false,
                },
            );
            Self {
                catalog: RwLock::new(catalog),
                next_id: AtomicU64::new(103),
            }
        }

        /// Đọc bản sao thực thể và lập tức giải phóng `RwLockReadGuard`.
        pub fn get_product(&self, id: u64) -> Option<ProductEntity> {
            let guard = self.catalog.read().expect("rwlock không bị poisoned");
            guard.get(&id).cloned()
        }

        /// Cấp phát mã sản phẩm tăng dần nguyên tử và lưu vào kho.
        pub fn insert_product(&self, payload: CreateProductPayload) -> ProductEntity {
            let id = self.next_id.fetch_add(1, Ordering::Relaxed);
            let entity = ProductEntity {
                id,
                name: payload.name,
                price_cents: payload.price_cents,
                in_stock: payload.in_stock,
            };
            let mut guard = self.catalog.write().expect("rwlock không bị poisoned");
            guard.insert(id, entity.clone());
            entity
        }

        /// Chèn hoặc ghi đè sản phẩm có ID tường minh (hữu ích cho khởi tạo & kiểm thử).
        pub fn put_product(&self, product: ProductEntity) {
            let mut guard = self.catalog.write().expect("rwlock không bị poisoned");
            guard.insert(product.id, product);
        }

        pub fn product_count(&self) -> usize {
            self.catalog.read().expect("rwlock không bị poisoned").len()
        }
    }

    /// Kết quả khớp mẫu đường dẫn kiểu Axum 0.8 (`/products/{id}`).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum RouteMatch {
        GetProduct(String),
        CreateProduct,
        PathExistsWrongMethod { allowed: &'static str },
        NoRoute,
    }

    /// Phân giải phương thức và mẫu đường dẫn, phân biệt `404` với `405 Method Not Allowed`.
    pub fn match_product_route(method: HttpMethod, path: &str) -> RouteMatch {
        let trimmed = path.trim_matches('/');
        let segments: Vec<&str> = if trimmed.is_empty() {
            Vec::new()
        } else {
            trimmed.split('/').collect()
        };

        match segments.as_slice() {
            ["products"] => match method {
                HttpMethod::Post => RouteMatch::CreateProduct,
                _ => RouteMatch::PathExistsWrongMethod { allowed: "POST" },
            },
            ["products", id_seg] => match method {
                HttpMethod::Get => RouteMatch::GetProduct((*id_seg).to_string()),
                _ => RouteMatch::PathExistsWrongMethod { allowed: "GET" },
            },
            _ => RouteMatch::NoRoute,
        }
    }

    /// Bộ định tuyến REST thuần chuẩn mực mô phỏng quy trình trích xuất & xử lý của Axum.
    pub struct TypeSafeServiceRouter {
        state: Arc<SharedAppState>,
    }

    impl TypeSafeServiceRouter {
        pub fn new(state: Arc<SharedAppState>) -> Self {
            Self { state }
        }

        /// Điều phối yêu cầu HTTP qua chuỗi: Định tuyến -> `FromRequestParts` -> `FromRequest` -> `IntoResponse`.
        pub fn handle(&self, mut req: HttpRequest) -> HttpResponse {
            match match_product_route(req.parts.method, &req.parts.path) {
                RouteMatch::GetProduct(raw_id) => {
                    req.parts.path_params.insert("id".into(), raw_id);
                    let State(state) = match State::<Arc<SharedAppState>>::from_request_parts(
                        &req.parts,
                        &self.state,
                    ) {
                        Ok(s) => s,
                        Err(e) => return e.into_response(),
                    };
                    let PathU64(id) = match PathU64::from_request_parts(&req.parts, &self.state) {
                        Ok(p) => p,
                        Err(e) => return e.into_response(),
                    };
                    match state.get_product(id) {
                        Some(prod) => HttpResponse::json(200, product_to_json(&prod)),
                        None => AppError::NotFound(format!("không tìm thấy sản phẩm #{id}"))
                            .into_response(),
                    }
                }
                RouteMatch::CreateProduct => {
                    let State(state) = match State::<Arc<SharedAppState>>::from_request_parts(
                        &req.parts,
                        &self.state,
                    ) {
                        Ok(s) => s,
                        Err(e) => return e.into_response(),
                    };
                    let JsonBody(payload) =
                        match JsonBody::<CreateProductPayload>::from_request(req, &self.state) {
                            Ok(body) => body,
                            Err(e) => return e.into_response(),
                        };
                    let created = state.insert_product(payload);
                    HttpResponse::json(201, product_to_json(&created))
                }
                RouteMatch::PathExistsWrongMethod { allowed } => {
                    AppError::MethodNotAllowed { allowed }.into_response()
                }
                RouteMatch::NoRoute => {
                    AppError::NotFound(format!("không có tuyến đường '{}'", req.parts.path))
                        .into_response()
                }
            }
        }
    }
}

pub mod tower_layer {
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    use crate::http_extractor::{AppError, HttpRequest, HttpResponse, IntoResponse};

    /// Đồng hồ trừu tượng cho kiểm thử tất định không dùng `thread::sleep`.
    pub trait Clock: Send + Sync {
        fn now_ms(&self) -> u64;
    }

    /// Đồng hồ ảo điều khiển bằng tay trong đơn vị mili-giây.
    pub struct VirtualClock {
        now_ms: AtomicU64,
    }

    impl VirtualClock {
        pub fn new(initial_ms: u64) -> Self {
            Self {
                now_ms: AtomicU64::new(initial_ms),
            }
        }

        pub fn advance_ms(&self, delta_ms: u64) -> u64 {
            self.now_ms
                .fetch_add(delta_ms, Ordering::SeqCst)
                .saturating_add(delta_ms)
        }
    }

    impl Clock for VirtualClock {
        fn now_ms(&self) -> u64 {
            self.now_ms.load(Ordering::SeqCst)
        }
    }

    /// Giao ước dịch vụ lõi tương ứng `tower::Service` (phiên bản đồng bộ an toàn đa luồng).
    pub trait Service: Send + Sync {
        fn call(&self, req: HttpRequest) -> HttpResponse;
    }

    /// Giao ước bọc phần mềm trung gian tương ứng `tower::Layer` theo mô hình củ hành.
    pub trait Layer<S> {
        type Output: Service;
        fn wrap(&self, inner: S) -> Self::Output;
    }

    /// Thống kê vận hành nguyên tử cho chuỗi trung gian.
    #[derive(Default)]
    pub struct ServiceMetrics {
        pub total_requests: AtomicU64,
        pub status_2xx: AtomicU64,
        pub status_4xx: AtomicU64,
        pub status_5xx: AtomicU64,
    }

    impl ServiceMetrics {
        pub fn snapshot(&self) -> (u64, u64, u64, u64) {
            (
                self.total_requests.load(Ordering::Relaxed),
                self.status_2xx.load(Ordering::Relaxed),
                self.status_4xx.load(Ordering::Relaxed),
                self.status_5xx.load(Ordering::Relaxed),
            )
        }
    }

    /// Lớp thu thập thống kê HTTP status codes ở vòng ngoài cùng.
    pub struct MetricsLayer {
        pub metrics: Arc<ServiceMetrics>,
    }

    impl MetricsLayer {
        pub fn new(metrics: Arc<ServiceMetrics>) -> Self {
            Self { metrics }
        }
    }

    pub struct MetricsService<S> {
        inner: S,
        metrics: Arc<ServiceMetrics>,
    }

    impl<S: Service> Layer<S> for MetricsLayer {
        type Output = MetricsService<S>;
        fn wrap(&self, inner: S) -> Self::Output {
            MetricsService {
                inner,
                metrics: Arc::clone(&self.metrics),
            }
        }
    }

    impl<S: Service> Service for MetricsService<S> {
        fn call(&self, req: HttpRequest) -> HttpResponse {
            let resp = self.inner.call(req);
            self.metrics.total_requests.fetch_add(1, Ordering::Relaxed);
            match resp.status {
                200..=299 => {
                    self.metrics.status_2xx.fetch_add(1, Ordering::Relaxed);
                }
                400..=499 => {
                    self.metrics.status_4xx.fetch_add(1, Ordering::Relaxed);
                }
                500..=599 => {
                    self.metrics.status_5xx.fetch_add(1, Ordering::Relaxed);
                }
                _ => {}
            }
            resp
        }
    }

    /// Lớp giới hạn tần suất theo địa chỉ IP trong cửa sổ cố định tất định (`429 Too Many Requests`).
    pub struct RateLimitLayer {
        pub limit: u32,
        pub window_ms: u64,
        pub clock: Arc<dyn Clock>,
    }

    impl RateLimitLayer {
        pub fn new(limit: u32, window_ms: u64, clock: Arc<dyn Clock>) -> Self {
            Self {
                limit,
                window_ms,
                clock,
            }
        }
    }

    pub struct RateLimitService<S> {
        inner: S,
        limit: u32,
        window_ms: u64,
        clock: Arc<dyn Clock>,
        counters: Mutex<HashMap<String, (u32, u64)>>,
    }

    impl<S: Service> Layer<S> for RateLimitLayer {
        type Output = RateLimitService<S>;
        fn wrap(&self, inner: S) -> Self::Output {
            RateLimitService {
                inner,
                limit: self.limit,
                window_ms: self.window_ms,
                clock: Arc::clone(&self.clock),
                counters: Mutex::new(HashMap::new()),
            }
        }
    }

    impl<S: Service> Service for RateLimitService<S> {
        fn call(&self, req: HttpRequest) -> HttpResponse {
            let now = self.clock.now_ms();
            let retry_after = {
                let mut map = self
                    .counters
                    .lock()
                    .expect("rate limit mutex không poisoned");
                let entry = map.entry(req.parts.client_ip.clone()).or_insert((0, now));
                if now.saturating_sub(entry.1) >= self.window_ms {
                    *entry = (0, now);
                }
                entry.0 = entry.0.saturating_add(1);
                if entry.0 > self.limit {
                    let elapsed = now.saturating_sub(entry.1);
                    Some(self.window_ms.saturating_sub(elapsed).max(1))
                } else {
                    None
                }
            };

            if let Some(retry_after_ms) = retry_after {
                return AppError::TooManyRequests { retry_after_ms }.into_response();
            }
            self.inner.call(req)
        }
    }

    /// Lớp áp lực ngược giới hạn số yêu cầu đang chạy đồng thời bằng `AtomicUsize` + RAII `Drop`.
    pub struct ConcurrencyLimitLayer {
        pub max_in_flight: usize,
    }

    impl ConcurrencyLimitLayer {
        pub fn new(max_in_flight: usize) -> Self {
            Self { max_in_flight }
        }
    }

    pub struct ConcurrencyLimitService<S> {
        inner: S,
        free_slots: Arc<AtomicUsize>,
    }

    struct PermitGuard {
        free_slots: Arc<AtomicUsize>,
    }

    impl Drop for PermitGuard {
        fn drop(&mut self) {
            self.free_slots.fetch_add(1, Ordering::Release);
        }
    }

    impl<S: Service> Layer<S> for ConcurrencyLimitLayer {
        type Output = ConcurrencyLimitService<S>;
        fn wrap(&self, inner: S) -> Self::Output {
            ConcurrencyLimitService {
                inner,
                free_slots: Arc::new(AtomicUsize::new(self.max_in_flight)),
            }
        }
    }

    impl<S: Service> ConcurrencyLimitService<S> {
        /// Thử chiếm một suất đồng thời; trả `None` nếu hệ thống đang chạm ngưỡng quá tải.
        pub fn try_acquire(&self) -> Option<impl Drop + '_> {
            loop {
                let cur = self.free_slots.load(Ordering::Acquire);
                if cur == 0 {
                    return None;
                }
                if self
                    .free_slots
                    .compare_exchange_weak(cur, cur - 1, Ordering::AcqRel, Ordering::Relaxed)
                    .is_ok()
                {
                    return Some(PermitGuard {
                        free_slots: Arc::clone(&self.free_slots),
                    });
                }
            }
        }

        pub fn available_slots(&self) -> usize {
            self.free_slots.load(Ordering::Acquire)
        }
    }

    impl<S: Service> Service for ConcurrencyLimitService<S> {
        fn call(&self, req: HttpRequest) -> HttpResponse {
            let Some(_permit) = self.try_acquire() else {
                return AppError::ServiceUnavailable("áp lực ngược: vượt quá giới hạn đồng thời")
                    .into_response();
            };
            self.inner.call(req)
        }
    }

    /// Lớp kiểm tra hạn chót (`x-deadline-ms`) nhằm cắt bỏ các yêu cầu đã quá hạn ngay tại cổng vào.
    pub struct DeadlineLayer {
        pub clock: Arc<dyn Clock>,
    }

    impl DeadlineLayer {
        pub fn new(clock: Arc<dyn Clock>) -> Self {
            Self { clock }
        }
    }

    pub struct DeadlineService<S> {
        inner: S,
        clock: Arc<dyn Clock>,
    }

    impl<S: Service> Layer<S> for DeadlineLayer {
        type Output = DeadlineService<S>;
        fn wrap(&self, inner: S) -> Self::Output {
            DeadlineService {
                inner,
                clock: Arc::clone(&self.clock),
            }
        }
    }

    impl<S: Service> Service for DeadlineService<S> {
        fn call(&self, req: HttpRequest) -> HttpResponse {
            if let Some(raw_deadline) = req.parts.header("x-deadline-ms") {
                match raw_deadline.parse::<u64>() {
                    Ok(deadline_ms) if self.clock.now_ms() > deadline_ms => {
                        return AppError::GatewayTimeout("yêu cầu đã quá hạn trước khi xử lý")
                            .into_response();
                    }
                    Ok(_) => {}
                    Err(_) => {
                        return AppError::BadRequest("header x-deadline-ms không hợp lệ".into())
                            .into_response();
                    }
                }
            }
            self.inner.call(req)
        }
    }
}

pub mod http2_grpc {
    use std::fmt::{self, Display};

    /// Loại khung HTTP/2 theo đặc tả RFC 9113 (mô phỏng các khung cốt lõi của gRPC).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum FrameKind {
        Headers,
        Data,
        Trailers,
    }

    /// Một khung nhị phân trên dây HTTP/2 mang `stream_id` (số lẻ do phía client mở).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Http2Frame {
        pub stream_id: u32,
        pub kind: FrameKind,
        pub payload_len: usize,
        pub end_stream: bool,
    }

    /// Tham số thỏa thuận trên một kết nối HTTP/2 (`SETTINGS` frame).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Http2Config {
        pub max_concurrent_streams: usize,
        pub initial_window_bytes: usize,
        pub max_frame_bytes: usize,
    }

    impl Default for Http2Config {
        fn default() -> Self {
            Self {
                max_concurrent_streams: 128,
                initial_window_bytes: 65_535,
                max_frame_bytes: 16_384,
            }
        }
    }

    /// Lỗi vận chuyển tầng HTTP/2 khi vượt ngưỡng luồng đồng thời hoặc cạn cửa sổ điều khiển luồng.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum TransportError {
        TooManyConcurrentStreams { active: usize, max: usize },
        FlowControlExhausted { needed: usize, available: usize },
        InvalidConfig(&'static str),
    }

    impl Display for TransportError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::TooManyConcurrentStreams { active, max } => {
                    write!(f, "REFUSED_STREAM: {active} luồng vượt trần {max}")
                }
                Self::FlowControlExhausted { needed, available } => {
                    write!(
                        f,
                        "cạn cửa sổ điều khiển luồng HTTP/2: cần {needed} B, còn {available} B"
                    )
                }
                Self::InvalidConfig(msg) => write!(f, "cấu hình HTTP/2 không hợp lệ: {msg}"),
            }
        }
    }

    impl std::error::Error for TransportError {}

    /// Mô tả một cuộc gọi gRPC đi ra cần dồn kênh lên kết nối HTTP/2.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct GrpcOutboundCall {
        pub method: String,
        pub frame_bytes: Vec<u8>,
    }

    /// Kết quả chia khung & xen kẽ các luồng HTTP/2 trên cùng một kết nối TCP duy nhất.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct MultiplexDispatchReport {
        pub stream_ids: Vec<u32>,
        pub frames: Vec<Http2Frame>,
        pub total_wire_bytes: usize,
        pub interleaved: bool,
    }

    /// Bộ đa dồn kênh HTTP/2 quản lý đánh số Stream ID lẻ (1, 3, 5...), cửa sổ luồng và xen kẽ khung.
    pub struct Http2Multiplexer {
        config: Http2Config,
        next_stream_id: u32,
        connection_window_bytes: usize,
    }

    impl Http2Multiplexer {
        pub fn new(config: Http2Config) -> Result<Self, TransportError> {
            if config.max_concurrent_streams == 0
                || config.max_frame_bytes == 0
                || config.initial_window_bytes == 0
            {
                return Err(TransportError::InvalidConfig(
                    "các giới hạn luồng, khung và cửa sổ phải lớn hơn 0",
                ));
            }
            let connection_window_bytes = config.initial_window_bytes;
            Ok(Self {
                config,
                next_stream_id: 1,
                connection_window_bytes,
            })
        }

        pub fn remaining_window_bytes(&self) -> usize {
            self.connection_window_bytes
        }

        /// Bổ sung tín dụng cửa sổ điều khiển luồng (`WINDOW_UPDATE`).
        pub fn replenish_window(&mut self, increment: usize) {
            self.connection_window_bytes = self.connection_window_bytes.saturating_add(increment);
        }

        /// Đóng khung và xen kẽ nhiều cuộc gọi gRPC đồng thời theo cơ chế round-robin từng khung.
        pub fn dispatch_batch(
            &mut self,
            calls: &[GrpcOutboundCall],
        ) -> Result<MultiplexDispatchReport, TransportError> {
            if calls.len() > self.config.max_concurrent_streams {
                return Err(TransportError::TooManyConcurrentStreams {
                    active: calls.len(),
                    max: self.config.max_concurrent_streams,
                });
            }
            let total_data_bytes: usize = calls.iter().map(|c| c.frame_bytes.len()).sum();
            if total_data_bytes > self.connection_window_bytes {
                return Err(TransportError::FlowControlExhausted {
                    needed: total_data_bytes,
                    available: self.connection_window_bytes,
                });
            }
            self.connection_window_bytes -= total_data_bytes;

            let mut stream_ids = Vec::with_capacity(calls.len());
            let mut queues: Vec<(u32, Vec<usize>)> = Vec::with_capacity(calls.len());
            let mut frames = Vec::new();
            let mut total_wire_bytes = 0usize;

            for call in calls {
                let sid = self.next_stream_id;
                self.next_stream_id = self.next_stream_id.saturating_add(2);
                stream_ids.push(sid);

                // Mỗi luồng mở đầu bằng khung HEADERS (giả lập nén HPACK ~24 byte)
                let hdr_len = 24 + call.method.len().min(32);
                frames.push(Http2Frame {
                    stream_id: sid,
                    kind: FrameKind::Headers,
                    payload_len: hdr_len,
                    end_stream: false,
                });
                total_wire_bytes += 9 + hdr_len;

                let mut chunks = Vec::new();
                let mut remaining = call.frame_bytes.len();
                if remaining == 0 {
                    chunks.push(0);
                } else {
                    while remaining > 0 {
                        let take = remaining.min(self.config.max_frame_bytes);
                        chunks.push(take);
                        remaining -= take;
                    }
                }
                queues.push((sid, chunks));
            }

            // Xen kẽ từng khung DATA theo vòng tròn (round-robin) để luồng nhỏ không bị luồng lớn chặn đầu
            let max_rounds = queues.iter().map(|(_, q)| q.len()).max().unwrap_or(0);
            for round in 0..max_rounds {
                for (sid, chunks) in &queues {
                    if let Some(&len) = chunks.get(round) {
                        let is_last = round + 1 == chunks.len();
                        frames.push(Http2Frame {
                            stream_id: *sid,
                            kind: FrameKind::Data,
                            payload_len: len,
                            end_stream: false,
                        });
                        total_wire_bytes += 9 + len;
                        if is_last {
                            frames.push(Http2Frame {
                                stream_id: *sid,
                                kind: FrameKind::Trailers,
                                payload_len: 16,
                                end_stream: true,
                            });
                            total_wire_bytes += 9 + 16;
                        }
                    }
                }
            }

            let data_streams: Vec<u32> = frames
                .iter()
                .filter(|f| f.kind == FrameKind::Data)
                .map(|f| f.stream_id)
                .collect();
            let interleaved = data_streams
                .windows(2)
                .enumerate()
                .any(|(i, w)| w[0] != w[1] && data_streams[i + 1..].contains(&w[0]));

            Ok(MultiplexDispatchReport {
                stream_ids,
                frames,
                total_wire_bytes,
                interleaved,
            })
        }
    }

    /// Ước lượng định lượng thời gian hoàn tất lô N yêu cầu giữa HTTP/1.1 và HTTP/2 (có/không mất gói TCP).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct ProtocolLatencyEstimate {
        pub http1_total_ns: u64,
        pub http2_clean_ns: u64,
        pub http2_loss_hol_ns: u64,
    }

    pub fn estimate_protocol_latency(
        call_durations_ns: &[u64],
        rtt_ns: u64,
        tcp_loss_retransmit_ns: u64,
        connections_http1: usize,
    ) -> ProtocolLatencyEstimate {
        if call_durations_ns.is_empty() {
            return ProtocolLatencyEstimate {
                http1_total_ns: 0,
                http2_clean_ns: 0,
                http2_loss_hol_ns: 0,
            };
        }
        let conn_count = connections_http1.max(1);
        let mut lane_totals = vec![0u64; conn_count];
        for (idx, &dur) in call_durations_ns.iter().enumerate() {
            let lane = idx % conn_count;
            lane_totals[lane] = lane_totals[lane].saturating_add(dur.saturating_add(rtt_ns));
        }
        let http1_total_ns = lane_totals.into_iter().max().unwrap_or(0);
        let max_call = call_durations_ns.iter().copied().max().unwrap_or(0);
        let http2_clean_ns = max_call.saturating_add(rtt_ns);
        let http2_loss_hol_ns = http2_clean_ns.saturating_add(tcp_loss_retransmit_ns);

        ProtocolLatencyEstimate {
            http1_total_ns,
            http2_clean_ns,
            http2_loss_hol_ns,
        }
    }
}

pub mod gateway {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    use crate::http_extractor::{
        AppError, FromRequest, FromRequestParts, HttpMethod, HttpRequest, HttpResponse,
        IntoResponse, JsonBody, PathU64, RouteMatch, SharedAppState, State, match_product_route,
    };
    use crate::http2_grpc::{GrpcOutboundCall, Http2Config, Http2Multiplexer};
    use crate::tower_layer::{
        Clock, ConcurrencyLimitLayer, DeadlineLayer, Layer, MetricsLayer, RateLimitLayer, Service,
        ServiceMetrics,
    };
    use crate::wire::{
        GrpcFrame, GrpcStatus, ProductEntity, ProtobufWireCodec, WireType, product_to_json,
    };

    /// Máy chủ gRPC nội bộ (mô phỏng Tonic service handler) giao tiếp bằng khung Protobuf nhị phân.
    pub struct ProductGrpcServer {
        state: Arc<SharedAppState>,
        clock: Arc<dyn Clock>,
    }

    impl ProductGrpcServer {
        pub fn new(state: Arc<SharedAppState>, clock: Arc<dyn Clock>) -> Self {
            Self { state, clock }
        }

        fn check_deadline(&self, deadline_ms: Option<u64>) -> Result<(), GrpcStatus> {
            if let Some(dl) = deadline_ms
                && self.clock.now_ms() > dl
            {
                return Err(GrpcStatus::DeadlineExceeded);
            }
            Ok(())
        }

        /// RPC `GetProduct(GetProductRequest { uint64 id = 1 }) -> Product`.
        pub fn get_product(
            &self,
            grpc_req: &[u8],
            deadline_ms: Option<u64>,
        ) -> Result<Vec<u8>, GrpcStatus> {
            self.check_deadline(deadline_ms)?;
            let frame = GrpcFrame::decode(grpc_req).map_err(|_| GrpcStatus::InvalidArgument)?;
            let mut pos = 0usize;
            let key = ProtobufWireCodec::get_varint(&frame.payload, &mut pos)
                .map_err(|_| GrpcStatus::InvalidArgument)?;
            if (key >> 3) != 1 || (key & 0x7) != WireType::Varint as u64 {
                return Err(GrpcStatus::InvalidArgument);
            }
            let product_id = ProtobufWireCodec::get_varint(&frame.payload, &mut pos)
                .map_err(|_| GrpcStatus::InvalidArgument)?;

            let product = self
                .state
                .get_product(product_id)
                .ok_or(GrpcStatus::NotFound)?;
            let proto_bytes = ProtobufWireCodec::encode_product(&product);
            GrpcFrame::encode(&proto_bytes).map_err(|_| GrpcStatus::Internal)
        }

        /// RPC `CreateProduct(Product) -> Product`.
        pub fn create_product(
            &self,
            grpc_req: &[u8],
            deadline_ms: Option<u64>,
        ) -> Result<Vec<u8>, GrpcStatus> {
            self.check_deadline(deadline_ms)?;
            let frame = GrpcFrame::decode(grpc_req).map_err(|_| GrpcStatus::InvalidArgument)?;
            let incoming = ProtobufWireCodec::decode_product(&frame.payload)
                .map_err(|_| GrpcStatus::InvalidArgument)?;
            if incoming.name.trim().is_empty() || incoming.price_cents == 0 {
                return Err(GrpcStatus::InvalidArgument);
            }
            let created = self
                .state
                .insert_product(crate::wire::CreateProductPayload {
                    name: incoming.name,
                    price_cents: incoming.price_cents,
                    in_stock: incoming.in_stock,
                });
            let proto_bytes = ProtobufWireCodec::encode_product(&created);
            GrpcFrame::encode(&proto_bytes).map_err(|_| GrpcStatus::Internal)
        }
    }

    /// Cấu hình cho Cổng lai `HybridGateway`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct GatewayConfig {
        pub rate_limit_per_window: u32,
        pub rate_window_ms: u64,
        pub max_concurrent_requests: usize,
        pub http2_config: Http2Config,
    }

    impl Default for GatewayConfig {
        fn default() -> Self {
            Self {
                rate_limit_per_window: 100,
                rate_window_ms: 1_000,
                max_concurrent_requests: 64,
                http2_config: Http2Config::default(),
            }
        }
    }

    struct HybridEdgeService {
        state: Arc<SharedAppState>,
        grpc_server: Arc<ProductGrpcServer>,
        mux: Mutex<Http2Multiplexer>,
        last_grpc_payload_bytes: AtomicUsize,
        last_rest_json_bytes: AtomicUsize,
    }

    impl HybridEdgeService {
        fn parse_deadline(req: &HttpRequest) -> Option<u64> {
            req.parts
                .header("x-deadline-ms")
                .and_then(|s| s.parse::<u64>().ok())
        }

        fn dispatch_grpc_over_http2(
            &self,
            method_name: &str,
            framed_req: Vec<u8>,
            exec: impl FnOnce(&[u8]) -> Result<Vec<u8>, GrpcStatus>,
        ) -> Result<ProductEntity, AppError> {
            {
                let mut mux = self.mux.lock().expect("http2 mux mutex không poisoned");
                if mux.remaining_window_bytes() < framed_req.len() {
                    mux.replenish_window(65_535);
                }
                let call = GrpcOutboundCall {
                    method: method_name.to_string(),
                    frame_bytes: framed_req.clone(),
                };
                if let Err(err) = mux.dispatch_batch(&[call]) {
                    return Err(AppError::ServiceUnavailable(match err {
                        crate::http2_grpc::TransportError::TooManyConcurrentStreams { .. } => {
                            "kênh HTTP/2 đạt giới hạn luồng đồng thời"
                        }
                        _ => "lỗi điều khiển luồng HTTP/2",
                    }));
                }
            } // Nhả Mutex Http2Multiplexer trước khi gọi dịch vụ nội bộ!

            let framed_resp = exec(&framed_req).map_err(|status| match status {
                GrpcStatus::NotFound => {
                    AppError::NotFound("không tìm thấy thực thể qua gRPC".into())
                }
                GrpcStatus::InvalidArgument => {
                    AppError::BadRequest("tham số gRPC không hợp lệ".into())
                }
                GrpcStatus::DeadlineExceeded => AppError::GatewayTimeout("hết thời hạn RPC nội bộ"),
                GrpcStatus::ResourceExhausted => AppError::TooManyRequests {
                    retry_after_ms: 500,
                },
                GrpcStatus::Unavailable => {
                    AppError::ServiceUnavailable("dịch vụ gRPC tạm gián đoạn")
                }
                _ => AppError::Internal("lỗi nội bộ từ dịch vụ gRPC".into()),
            })?;

            let resp_frame = GrpcFrame::decode(&framed_resp)
                .map_err(|e| AppError::Internal(format!("khung phản hồi gRPC hỏng: {e}")))?;
            self.last_grpc_payload_bytes
                .store(resp_frame.payload.len(), Ordering::Relaxed);
            ProtobufWireCodec::decode_product(&resp_frame.payload)
                .map_err(|e| AppError::Internal(format!("Protobuf phản hồi hỏng: {e}")))
        }
    }

    impl Service for HybridEdgeService {
        fn call(&self, mut req: HttpRequest) -> HttpResponse {
            let deadline_ms = Self::parse_deadline(&req);
            match match_product_route(req.parts.method, &req.parts.path) {
                RouteMatch::GetProduct(raw_id) => {
                    req.parts.path_params.insert("id".into(), raw_id);
                    let State(_state) = match State::<Arc<SharedAppState>>::from_request_parts(
                        &req.parts,
                        &self.state,
                    ) {
                        Ok(s) => s,
                        Err(e) => return e.into_response(),
                    };
                    let PathU64(id) = match PathU64::from_request_parts(&req.parts, &self.state) {
                        Ok(p) => p,
                        Err(e) => return e.into_response(),
                    };

                    let mut req_proto = Vec::new();
                    ProtobufWireCodec::put_key(1, WireType::Varint, &mut req_proto);
                    ProtobufWireCodec::put_varint(id, &mut req_proto);
                    let framed_req = match GrpcFrame::encode(&req_proto) {
                        Ok(f) => f,
                        Err(e) => return AppError::Internal(e.to_string()).into_response(),
                    };

                    match self.dispatch_grpc_over_http2(
                        "/catalog.v1.ProductService/GetProduct",
                        framed_req,
                        |bytes| self.grpc_server.get_product(bytes, deadline_ms),
                    ) {
                        Ok(prod) => {
                            let json = product_to_json(&prod);
                            self.last_rest_json_bytes
                                .store(json.len(), Ordering::Relaxed);
                            HttpResponse::json(200, json)
                        }
                        Err(err) => err.into_response(),
                    }
                }
                RouteMatch::CreateProduct => {
                    let JsonBody(payload) = match JsonBody::from_request(req, &self.state) {
                        Ok(b) => b,
                        Err(e) => return e.into_response(),
                    };
                    let proto_req = ProtobufWireCodec::encode_product(&ProductEntity {
                        id: 0,
                        name: payload.name,
                        price_cents: payload.price_cents,
                        in_stock: payload.in_stock,
                    });
                    let framed_req = match GrpcFrame::encode(&proto_req) {
                        Ok(f) => f,
                        Err(e) => return AppError::Internal(e.to_string()).into_response(),
                    };

                    match self.dispatch_grpc_over_http2(
                        "/catalog.v1.ProductService/CreateProduct",
                        framed_req,
                        |bytes| self.grpc_server.create_product(bytes, deadline_ms),
                    ) {
                        Ok(created) => {
                            let json = product_to_json(&created);
                            self.last_rest_json_bytes
                                .store(json.len(), Ordering::Relaxed);
                            HttpResponse::json(201, json)
                        }
                        Err(err) => err.into_response(),
                    }
                }
                RouteMatch::PathExistsWrongMethod { allowed } => {
                    AppError::MethodNotAllowed { allowed }.into_response()
                }
                RouteMatch::NoRoute => {
                    AppError::NotFound(format!("không có tuyến đường '{}'", req.parts.path))
                        .into_response()
                }
            }
        }
    }

    /// Cổng lai hoàn chỉnh ghép: Tower Middleware Onion -> Axum Extractors -> HTTP/2 -> Tonic gRPC.
    pub struct HybridGateway {
        state: Arc<SharedAppState>,
        metrics: Arc<ServiceMetrics>,
        edge_ref: Arc<HybridEdgeService>,
        pipeline: Box<dyn Service>,
    }

    struct ArcEdgeAdapter(Arc<HybridEdgeService>);

    impl Service for ArcEdgeAdapter {
        fn call(&self, req: HttpRequest) -> HttpResponse {
            self.0.call(req)
        }
    }

    impl HybridGateway {
        pub fn new(
            state: Arc<SharedAppState>,
            clock: Arc<dyn Clock>,
            config: GatewayConfig,
        ) -> Result<Self, crate::http2_grpc::TransportError> {
            let mux = Http2Multiplexer::new(config.http2_config)?;
            let grpc_server = Arc::new(ProductGrpcServer::new(
                Arc::clone(&state),
                Arc::clone(&clock),
            ));
            let edge = Arc::new(HybridEdgeService {
                state: Arc::clone(&state),
                grpc_server,
                mux: Mutex::new(mux),
                last_grpc_payload_bytes: AtomicUsize::new(0),
                last_rest_json_bytes: AtomicUsize::new(0),
            });
            let metrics = Arc::new(ServiceMetrics::default());

            // Xếp chồng lớp Tower theo mô hình củ hành:
            // Metrics -> RateLimit -> ConcurrencyLimit -> Deadline -> HybridEdgeService
            let s0 = ArcEdgeAdapter(Arc::clone(&edge));
            let s1 = DeadlineLayer::new(Arc::clone(&clock)).wrap(s0);
            let s2 = ConcurrencyLimitLayer::new(config.max_concurrent_requests).wrap(s1);
            let s3 =
                RateLimitLayer::new(config.rate_limit_per_window, config.rate_window_ms, clock)
                    .wrap(s2);
            let s4 = MetricsLayer::new(Arc::clone(&metrics)).wrap(s3);

            Ok(Self {
                state,
                metrics,
                edge_ref: edge,
                pipeline: Box::new(s4),
            })
        }

        pub fn handle(&self, req: HttpRequest) -> HttpResponse {
            self.pipeline.call(req)
        }

        pub fn state(&self) -> Arc<SharedAppState> {
            Arc::clone(&self.state)
        }

        pub fn metrics(&self) -> Arc<ServiceMetrics> {
            Arc::clone(&self.metrics)
        }

        /// Trả về cặp `(kích_thước_json_bytes, kích_thước_protobuf_bytes)` của phản hồi thành công gần nhất.
        pub fn last_wire_sizes(&self) -> (usize, usize) {
            (
                self.edge_ref.last_rest_json_bytes.load(Ordering::Relaxed),
                self.edge_ref
                    .last_grpc_payload_bytes
                    .load(Ordering::Relaxed),
            )
        }
    }

    /// Tạo sẵn yêu cầu HTTP GET tới `/products/{id}` giúp mã thử nghiệm và bài tập ngắn gọn.
    pub fn get_product_request(id: u64, ip: &str) -> HttpRequest {
        HttpRequest::new(HttpMethod::Get, format!("/products/{id}")).with_client_ip(ip)
    }
}

pub use gateway::{GatewayConfig, HybridGateway, ProductGrpcServer, get_product_request};
pub use http_extractor::{
    AppError, FromRequest, FromRequestParts, HttpMethod, HttpRequest, HttpResponse, IntoResponse,
    JsonBody, PathU64, RequestParts, RouteMatch, SharedAppState, State, TypeSafeServiceRouter,
    match_product_route,
};
pub use http2_grpc::{
    FrameKind, GrpcOutboundCall, Http2Config, Http2Frame, Http2Multiplexer,
    MultiplexDispatchReport, ProtocolLatencyEstimate, TransportError, estimate_protocol_latency,
};
pub use tower_layer::{
    Clock, ConcurrencyLimitLayer, DeadlineLayer, Layer, MetricsLayer, RateLimitLayer, Service,
    ServiceMetrics, VirtualClock,
};
pub use wire::{
    CreateProductPayload, DecodeError, GrpcFrame, GrpcStatus, JsonParseError, MAX_FRAME_BYTES,
    ProductEntity, ProtobufWireCodec, WireType, json_escape, parse_create_product_json,
    product_to_json,
};

fn main() {
    println!("==================================================================");
    println!("   DỊCH VỤ THÔNG LƯỢNG CAO: AXUM REST & TONIC GRPC TỐI ƯU RUST    ");
    println!("==================================================================");

    let state = Arc::new(SharedAppState::new());
    let clock = Arc::new(VirtualClock::new(1_000));
    let gateway = HybridGateway::new(Arc::clone(&state), clock, GatewayConfig::default())
        .expect("cấu hình HTTP/2 mặc định hợp lệ");

    // 1. Gọi GET qua cổng lai: REST ngoài biên -> gRPC/Protobuf qua HTTP/2 nội bộ
    let get_resp = gateway.handle(get_product_request(101, "10.0.0.1"));
    let (json_bytes, proto_bytes) = gateway.last_wire_sizes();
    let savings = (1.0 - (proto_bytes as f64 / json_bytes.max(1) as f64)) * 100.0;
    println!(
        "\n[1] Cổng lai GET /products/101 -> HTTP {}",
        get_resp.status
    );
    println!(
        "    - REST JSON   : {} ({} bytes)",
        get_resp.body, json_bytes
    );
    println!(
        "    - Protobuf    : {} bytes (tiết kiệm {:.1}%)",
        proto_bytes, savings
    );

    // 2. Tạo mới qua POST /products với kiểm tra Content-Type + JSON extractor
    let post_req = HttpRequest::new(HttpMethod::Post, "/products")
        .with_client_ip("10.0.0.2")
        .with_json_body(r#"{"name":"Tonic gRPC Guide","price_cents":420000,"in_stock":true}"#);
    let post_resp = gateway.handle(post_req);
    println!("\n[2] Cổng lai POST /products -> HTTP {}", post_resp.status);
    println!("    - Phản hồi    : {}", post_resp.body);

    // 3. Kiểm chứng TypeSafeServiceRouter trực tiếp + Wire Codec giải mã ngược & ZigZag
    let router = TypeSafeServiceRouter::new(Arc::clone(&state));
    let direct_get = router.handle(get_product_request(103, "10.0.0.2"));
    assert_eq!(direct_get.status, 200);
    let zz = ProtobufWireCodec::zigzag_encode(-1);
    assert_eq!(ProtobufWireCodec::zigzag_decode(zz), -1);

    let prod_101 = state.get_product(101).expect("sản phẩm 101 tồn tại");
    let raw_proto = ProtobufWireCodec::encode_product(&prod_101);
    let framed = GrpcFrame::encode(&raw_proto).expect("đóng khung gRPC hợp lệ");
    let unframed = GrpcFrame::decode(&framed).expect("tách khung gRPC hợp lệ");
    let decoded = ProtobufWireCodec::decode_product(&unframed.payload).expect("giải mã thành công");
    assert_eq!(decoded, prod_101);
    println!(
        "\n[3] Kiểm chứng gRPC Frame ({} B) & Protobuf roundtrip: id={}, ZigZag(-1)->{}",
        framed.len(),
        decoded.id,
        zz
    );

    // 4. Mô phỏng đa dồn kênh HTTP/2 xen kẽ khung & định lượng HOL blocking
    let mut mux = Http2Multiplexer::new(Http2Config {
        max_concurrent_streams: 8,
        initial_window_bytes: 65_535,
        max_frame_bytes: 16,
    })
    .expect("cấu hình hợp lệ");
    let report = mux
        .dispatch_batch(&[
            GrpcOutboundCall {
                method: "/catalog.v1.ProductService/GetProduct".into(),
                frame_bytes: vec![0xAA; 48],
            },
            GrpcOutboundCall {
                method: "/catalog.v1.ProductService/ListHot".into(),
                frame_bytes: vec![0xBB; 32],
            },
        ])
        .expect("dồn kênh thành công");
    let est = estimate_protocol_latency(
        &[1_500_000, 300_000, 300_000, 300_000],
        500_000,
        4_000_000,
        1,
    );
    println!(
        "\n[4] HTTP/2 Multiplexing: streams={:?}, frames={}, interleaved={}",
        report.stream_ids,
        report.frames.len(),
        report.interleaved
    );
    println!(
        "    - Ước lượng 4 RPC (ns): HTTP/1.1={} | HTTP/2 sạch={} | HTTP/2 mất gói TCP={}",
        est.http1_total_ns, est.http2_clean_ns, est.http2_loss_hol_ns
    );
    println!(
        "    - Ánh xạ lỗi mẫu: {} -> HTTP {}",
        GrpcStatus::NotFound,
        GrpcStatus::NotFound.to_http_status()
    );
    println!("    - Thống kê Gateway: {:?}", gateway.metrics().snapshot());
    println!("\n==================================================================");
    println!("   XÁC NHẬN: MÔ HÌNH HYBRID AXUM & TONIC SẴN SÀNG VẬN HÀNH!     ");
    println!("==================================================================");
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::http_extractor::{AppError, IntoResponse};
    use crate::http2_grpc::{FrameKind, TransportError};
    use crate::tower_layer::{ConcurrencyLimitLayer, Layer, RateLimitLayer};
    use crate::wire::{DecodeError, MAX_FRAME_BYTES, WireType};

    fn sample_product(name: &str) -> ProductEntity {
        ProductEntity {
            id: 150,
            name: name.to_string(),
            price_cents: 550_000,
            in_stock: true,
        }
    }

    #[test]
    fn t01_varint_matches_official_protobuf_vector() {
        let bytes = ProtobufWireCodec::encode_product(&sample_product("ab"));
        assert_eq!(&bytes[..3], &[0x08, 0x96, 0x01]);
        assert_eq!(&bytes[bytes.len() - 4..], &[0x22, 0x02, b'a', b'b']);

        let mut zero = Vec::new();
        ProtobufWireCodec::put_varint(0, &mut zero);
        assert_eq!(zero, [0x00]);

        let mut max = Vec::new();
        ProtobufWireCodec::put_varint(u64::MAX, &mut max);
        assert_eq!(max.len(), 10);
        let mut pos = 0;
        assert_eq!(ProtobufWireCodec::get_varint(&max, &mut pos), Ok(u64::MAX));
    }

    #[test]
    fn t02_zigzag_keeps_small_negatives_compact_and_roundtrips_extremes() {
        assert_eq!(ProtobufWireCodec::zigzag_encode(0), 0);
        assert_eq!(ProtobufWireCodec::zigzag_encode(-1), 1);
        assert_eq!(ProtobufWireCodec::zigzag_encode(1), 2);
        assert_eq!(ProtobufWireCodec::zigzag_encode(-2), 3);

        for val in [0i64, -1, 1, -2, 42, -1_000_000, i64::MIN, i64::MAX] {
            let encoded = ProtobufWireCodec::zigzag_encode(val);
            let mut buf = Vec::new();
            ProtobufWireCodec::put_varint(encoded, &mut buf);
            if (-64..=63).contains(&val) {
                assert_eq!(buf.len(), 1);
            }
            let mut pos = 0;
            let raw = ProtobufWireCodec::get_varint(&buf, &mut pos).unwrap();
            assert_eq!(ProtobufWireCodec::zigzag_decode(raw), val);
        }
    }

    #[test]
    fn t03_protobuf_roundtrip_handles_utf8_empty_and_long_names() {
        for name in ["", "Bàn phím cơ tiếng Việt", &"x".repeat(350)] {
            let p = sample_product(name);
            let bytes = ProtobufWireCodec::encode_product(&p);
            assert_eq!(ProtobufWireCodec::decode_product(&bytes), Ok(p));
        }
    }

    #[test]
    fn t04_protobuf_decoder_skips_unknown_fields_of_all_wire_types() {
        let mut wire = ProtobufWireCodec::encode_product(&sample_product("Alpha"));
        // Thêm trường lạ #9 (Fixed64), #10 (Fixed32), #11 (Varint), #12 (LengthDelimited)
        ProtobufWireCodec::put_key(9, WireType::Fixed64, &mut wire);
        wire.extend_from_slice(&0x1122_3344_5566_7788u64.to_le_bytes());
        ProtobufWireCodec::put_key(10, WireType::Fixed32, &mut wire);
        wire.extend_from_slice(&0xAABB_CCDDu32.to_le_bytes());
        ProtobufWireCodec::put_key(11, WireType::Varint, &mut wire);
        ProtobufWireCodec::put_varint(999_999, &mut wire);
        ProtobufWireCodec::put_key(12, WireType::LengthDelimited, &mut wire);
        ProtobufWireCodec::put_varint(4, &mut wire);
        wire.extend_from_slice(b"meta");

        let decoded = ProtobufWireCodec::decode_product(&wire).unwrap();
        assert_eq!(decoded, sample_product("Alpha"));
    }

    #[test]
    fn t05_protobuf_decoder_rejects_corrupted_truncated_and_oversized_inputs() {
        let bytes = ProtobufWireCodec::encode_product(&sample_product("hello"));
        for cut in 0..bytes.len() {
            // Mọi tiền tố đều phải kết thúc an toàn (không bao giờ panic)
            let _ = ProtobufWireCodec::decode_product(&bytes[..cut]);
        }
        // Tin nhắn rỗng hợp lệ theo chuẩn Protobuf (giá trị mặc định)
        assert_eq!(
            ProtobufWireCodec::decode_product(&[]),
            Ok(ProductEntity {
                id: 0,
                name: String::new(),
                price_cents: 0,
                in_stock: false,
            })
        );
        // Cắt giữa chừng varint (bytes[..2]) hoặc giữa chuỗi (bytes[..len-1]) -> Truncated
        assert_eq!(
            ProtobufWireCodec::decode_product(&bytes[..2]),
            Err(DecodeError::Truncated)
        );
        assert_eq!(
            ProtobufWireCodec::decode_product(&bytes[..bytes.len() - 1]),
            Err(DecodeError::Truncated)
        );
        // Varint quá 10 byte
        let overlong = [0x80u8; 11];
        let mut pos = 0;
        assert_eq!(
            ProtobufWireCodec::get_varint(&overlong, &mut pos),
            Err(DecodeError::VarintTooLong)
        );
        // Byte thứ 10 có bit vượt quá 64-bit
        let overflow_64 = [0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, 0x02];
        assert_eq!(
            ProtobufWireCodec::get_varint(&overflow_64, &mut 0),
            Err(DecodeError::VarintTooLong)
        );
        // Wire type không hỗ trợ (3 = StartGroup deprecated)
        assert_eq!(
            ProtobufWireCodec::decode_product(&[0x0B]),
            Err(DecodeError::UnsupportedWireType(3))
        );
        // UTF-8 lỗi tại trường 4
        let bad_utf8 = [0x22, 0x02, 0xFF, 0xFE];
        assert_eq!(
            ProtobufWireCodec::decode_product(&bad_utf8),
            Err(DecodeError::InvalidUtf8)
        );
        // Độ dài khai báo giả khổng lồ (chống OOM)
        let mut crafted = Vec::new();
        ProtobufWireCodec::put_key(4, WireType::LengthDelimited, &mut crafted);
        ProtobufWireCodec::put_varint((MAX_FRAME_BYTES as u64) + 1, &mut crafted);
        assert_eq!(
            ProtobufWireCodec::decode_product(&crafted),
            Err(DecodeError::PayloadTooLarge {
                declared: MAX_FRAME_BYTES + 1,
                max: MAX_FRAME_BYTES,
            })
        );
    }

    #[test]
    fn t06_grpc_frame_encode_decode_and_boundaries() {
        let payload = ProtobufWireCodec::encode_product(&sample_product("Switch"));
        let framed = GrpcFrame::encode(&payload).unwrap();
        assert_eq!(framed[0], 0);
        assert_eq!(
            u32::from_be_bytes(framed[1..5].try_into().unwrap()) as usize,
            payload.len()
        );
        assert_eq!(
            GrpcFrame::decode(&framed),
            Ok(GrpcFrame {
                compressed: false,
                payload
            })
        );

        assert!(matches!(
            GrpcFrame::decode(&framed[..4]),
            Err(DecodeError::InvalidGrpcFrame(_))
        ));
        assert_eq!(
            GrpcFrame::decode(&[1, 0, 0, 0, 0]),
            Err(DecodeError::CompressionUnsupported(1))
        );
        assert_eq!(
            GrpcFrame::decode(&framed[..framed.len() - 1]),
            Err(DecodeError::Truncated)
        );
        let mut trailing = framed.clone();
        trailing.push(0xFF);
        assert!(matches!(
            GrpcFrame::decode(&trailing),
            Err(DecodeError::InvalidGrpcFrame(_))
        ));
    }

    #[test]
    fn t07_json_extractor_distinguishes_415_400_and_422() {
        let state = Arc::new(SharedAppState::new());
        let router = TypeSafeServiceRouter::new(state);

        // Thiếu Content-Type -> 415
        let no_ctype = HttpRequest::new(HttpMethod::Post, "/products")
            .with_body(br#"{"name":"A","price_cents":100}"#.to_vec());
        assert_eq!(router.handle(no_ctype).status, 415);

        // Cú pháp JSON hỏng -> 400
        let bad_syntax = HttpRequest::new(HttpMethod::Post, "/products")
            .with_json_body(r#"{"name":"A", "price_cents": }"#);
        assert_eq!(router.handle(bad_syntax).status, 400);

        // JSON hợp lệ nhưng sai kiểu trường price_cents -> 422
        let wrong_type = HttpRequest::new(HttpMethod::Post, "/products")
            .with_json_body(r#"{"name":"A","price_cents":"free"}"#);
        assert_eq!(router.handle(wrong_type).status, 422);

        // JSON hợp lệ nhưng thiếu trường bắt buộc hoặc giá bằng 0 -> 422
        let zero_price = HttpRequest::new(HttpMethod::Post, "/products")
            .with_json_body(r#"{"name":"A","price_cents":0}"#);
        assert_eq!(router.handle(zero_price).status, 422);
    }

    #[test]
    fn t08_json_escaping_and_unicode_roundtrip_via_router() {
        let state = Arc::new(SharedAppState::new());
        state.put_product(ProductEntity {
            id: 7,
            name: "Sách \"Rust\"\nTập 1".to_string(),
            price_cents: 199_000,
            in_stock: true,
        });
        let router = TypeSafeServiceRouter::new(state);
        let resp = router.handle(get_product_request(7, "1.1.1.1"));
        assert_eq!(resp.status, 200);
        assert!(resp.body.contains(r#""name":"Sách \"Rust\"\nTập 1""#));
    }

    #[test]
    fn t09_router_handles_201_200_400_404_and_405_semantics() {
        let state = Arc::new(SharedAppState::new());
        let router = TypeSafeServiceRouter::new(Arc::clone(&state));

        let create = HttpRequest::new(HttpMethod::Post, "/products")
            .with_json_body(r#"{"name":"Keycap PBT","price_cents":350000,"in_stock":false}"#);
        let created_resp = router.handle(create);
        assert_eq!(created_resp.status, 201);
        assert!(created_resp.body.contains(r#""id":103"#));

        let fetched = router.handle(get_product_request(103, "10.0.0.1"));
        assert_eq!(fetched.status, 200);

        let bad_id = router.handle(HttpRequest::new(HttpMethod::Get, "/products/not_a_num"));
        assert_eq!(bad_id.status, 400);

        let missing = router.handle(get_product_request(999, "10.0.0.1"));
        assert_eq!(missing.status, 404);

        let wrong_method = router.handle(HttpRequest::new(HttpMethod::Delete, "/products/101"));
        assert_eq!(wrong_method.status, 405);
        assert!(
            wrong_method
                .headers
                .contains(&("allow".into(), "GET".into()))
        );
    }

    #[test]
    fn t10_grpc_and_http_status_mapping_is_consistent() {
        let pairs = [
            (GrpcStatus::Ok, 200),
            (GrpcStatus::InvalidArgument, 400),
            (GrpcStatus::NotFound, 404),
            (GrpcStatus::ResourceExhausted, 429),
            (GrpcStatus::Unavailable, 503),
            (GrpcStatus::DeadlineExceeded, 504),
            (GrpcStatus::Internal, 500),
        ];
        for (grpc, http) in pairs {
            assert_eq!(grpc.to_http_status(), http);
            assert_eq!(GrpcStatus::from_http_status(http), grpc);
        }
        assert_eq!(AppError::NotFound("x".into()).into_response().status, 404);
    }

    #[test]
    fn t11_rate_limit_layer_enforces_limit_resets_window_and_isolates_ips() {
        struct EchoOk;
        impl Service for EchoOk {
            fn call(&self, _req: HttpRequest) -> HttpResponse {
                HttpResponse::json(200, r#"{"ok":true}"#)
            }
        }

        let clock = Arc::new(VirtualClock::new(10_000));
        let svc = RateLimitLayer::new(
            3,
            1_000,
            Arc::clone(&clock) as Arc<dyn crate::tower_layer::Clock>,
        )
        .wrap(EchoOk);

        for _ in 0..3 {
            assert_eq!(svc.call(get_product_request(1, "1.1.1.1")).status, 200);
        }
        let blocked = svc.call(get_product_request(1, "1.1.1.1"));
        assert_eq!(blocked.status, 429);
        // IP khác không bị ảnh hưởng
        assert_eq!(svc.call(get_product_request(1, "8.8.8.8")).status, 200);

        // Chưa qua cửa sổ 1000ms vẫn chặn
        clock.advance_ms(999);
        assert_eq!(svc.call(get_product_request(1, "1.1.1.1")).status, 429);

        // Đủ 1000ms -> reset cửa sổ
        clock.advance_ms(1);
        assert_eq!(svc.call(get_product_request(1, "1.1.1.1")).status, 200);
    }

    #[test]
    fn t12_concurrency_limit_layer_releases_raii_permit_on_drop_and_blocks_excess() {
        struct AlwaysErr;
        impl Service for AlwaysErr {
            fn call(&self, _req: HttpRequest) -> HttpResponse {
                AppError::Internal("simulated".into()).into_response()
            }
        }

        let svc = ConcurrencyLimitLayer::new(2).wrap(AlwaysErr);
        assert_eq!(svc.available_slots(), 2);

        let g1 = svc.try_acquire().expect("suất 1");
        let g2 = svc.try_acquire().expect("suất 2");
        assert_eq!(svc.available_slots(), 0);
        assert_eq!(svc.call(get_product_request(101, "1.2.3.4")).status, 503);

        drop((g1, g2));
        assert_eq!(svc.available_slots(), 2);

        // Kể cả inner handler trả lỗi 500, suất đồng thời vẫn được hoàn trả nhờ Drop
        let err_resp = svc.call(get_product_request(101, "1.2.3.4"));
        assert_eq!(err_resp.status, 500);
        assert_eq!(svc.available_slots(), 2);
    }

    #[test]
    fn t13_http2_multiplexer_assigns_odd_streams_and_interleaves_frames() {
        let mut mux = Http2Multiplexer::new(Http2Config {
            max_concurrent_streams: 4,
            initial_window_bytes: 1_024,
            max_frame_bytes: 10,
        })
        .unwrap();

        let calls = [
            GrpcOutboundCall {
                method: "/p/A".into(),
                frame_bytes: vec![1; 25], // 3 khung DATA: 10, 10, 5
            },
            GrpcOutboundCall {
                method: "/p/B".into(),
                frame_bytes: vec![2; 15], // 2 khung DATA: 10, 5
            },
        ];
        let report = mux.dispatch_batch(&calls).unwrap();
        assert_eq!(report.stream_ids, vec![1, 3]);
        assert!(report.interleaved);

        // Kiểm tra Stream 3 hoàn tất (Trailers end_stream=true) trước khung cuối của Stream 1!
        let end_s3 = report
            .frames
            .iter()
            .position(|f| f.stream_id == 3 && f.end_stream)
            .unwrap();
        let end_s1 = report
            .frames
            .iter()
            .position(|f| f.stream_id == 1 && f.end_stream)
            .unwrap();
        assert!(end_s3 < end_s1);
        assert!(
            report
                .frames
                .iter()
                .filter(|f| f.kind == FrameKind::Data)
                .all(|f| f.payload_len <= 10)
        );
    }

    #[test]
    fn t14_http2_enforces_max_concurrent_streams_and_flow_control_window() {
        let mut mux = Http2Multiplexer::new(Http2Config {
            max_concurrent_streams: 2,
            initial_window_bytes: 50,
            max_frame_bytes: 16,
        })
        .unwrap();

        let three_calls = [
            GrpcOutboundCall {
                method: "/m".into(),
                frame_bytes: vec![0; 5],
            },
            GrpcOutboundCall {
                method: "/m".into(),
                frame_bytes: vec![0; 5],
            },
            GrpcOutboundCall {
                method: "/m".into(),
                frame_bytes: vec![0; 5],
            },
        ];
        assert_eq!(
            mux.dispatch_batch(&three_calls),
            Err(TransportError::TooManyConcurrentStreams { active: 3, max: 2 })
        );

        let too_large = [GrpcOutboundCall {
            method: "/m".into(),
            frame_bytes: vec![0; 51],
        }];
        assert_eq!(
            mux.dispatch_batch(&too_large),
            Err(TransportError::FlowControlExhausted {
                needed: 51,
                available: 50,
            })
        );

        mux.replenish_window(10);
        assert!(mux.dispatch_batch(&too_large).is_ok());
        assert_eq!(mux.remaining_window_bytes(), 9);
    }

    #[test]
    fn t15_http2_beats_http1_without_loss_but_suffers_tcp_hol_on_packet_loss() {
        let calls = [1_000_000, 100_000, 100_000, 100_000];
        let est = estimate_protocol_latency(&calls, 500_000, 5_000_000, 1);
        assert_eq!(est.http1_total_ns, 3_300_000);
        assert_eq!(est.http2_clean_ns, 1_500_000);
        assert_eq!(est.http2_loss_hol_ns, 6_500_000);
        assert!(est.http2_clean_ns < est.http1_total_ns);
        assert!(est.http2_loss_hol_ns > est.http1_total_ns);
    }

    #[test]
    fn t16_hybrid_gateway_bridges_rest_to_grpc_and_measures_wire_savings() {
        let state = Arc::new(SharedAppState::new());
        let clock = Arc::new(VirtualClock::new(100));
        let gw = HybridGateway::new(state, clock, GatewayConfig::default()).unwrap();

        let resp = gw.handle(get_product_request(101, "192.168.1.10"));
        assert_eq!(resp.status, 200);
        assert!(resp.body.contains("Rust Masterclass Hardcover"));

        let (json_len, proto_len) = gw.last_wire_sizes();
        assert!(proto_len > 0 && proto_len < json_len);
        assert_eq!(gw.metrics().snapshot(), (1, 1, 0, 0));
    }

    #[test]
    fn t17_hybrid_gateway_post_creates_product_over_grpc_and_reads_via_rest() {
        let state = Arc::new(SharedAppState::new());
        let clock = Arc::new(VirtualClock::new(0));
        let gw = HybridGateway::new(state, clock, GatewayConfig::default()).unwrap();

        let post = HttpRequest::new(HttpMethod::Post, "/products")
            .with_client_ip("10.1.1.1")
            .with_json_body(r#"{"name":"Axum Router Book","price_cents":320000,"in_stock":true}"#);
        let created = gw.handle(post);
        assert_eq!(created.status, 201);
        assert!(created.body.contains(r#""id":103"#));

        let fetched = gw.handle(get_product_request(103, "10.1.1.1"));
        assert_eq!(fetched.status, 200);
        assert!(fetched.body.contains("Axum Router Book"));
    }

    #[test]
    fn t18_hybrid_gateway_enforces_deadline_and_propagates_404_429_405() {
        let state = Arc::new(SharedAppState::new());
        let clock = Arc::new(VirtualClock::new(500));
        let cfg = GatewayConfig {
            rate_limit_per_window: 3,
            rate_window_ms: 1_000,
            max_concurrent_requests: 4,
            http2_config: Http2Config::default(),
        };
        let gw = HybridGateway::new(
            state,
            Arc::clone(&clock) as Arc<dyn crate::tower_layer::Clock>,
            cfg,
        )
        .unwrap();

        // Hết hạn deadline trước khi vào tầng gRPC -> 504
        let expired = get_product_request(101, "10.0.0.5").with_header("x-deadline-ms", "499");
        assert_eq!(gw.handle(expired).status, 504);

        // Sản phẩm không tồn tại qua gRPC NOT_FOUND -> HTTP 404
        assert_eq!(gw.handle(get_product_request(888, "10.0.0.5")).status, 404);

        // Sai method trên route hợp lệ -> 405
        let wrong = HttpRequest::new(HttpMethod::Put, "/products/101").with_client_ip("10.0.0.5");
        assert_eq!(gw.handle(wrong).status, 405);

        // Yêu cầu thứ 4 cùng IP trong cửa sổ 1000ms -> 429 Too Many Requests
        let rate_limited = gw.handle(get_product_request(101, "10.0.0.5"));
        assert_eq!(rate_limited.status, 429);
        assert_eq!(gw.metrics().snapshot(), (4, 0, 3, 1));
    }

    #[test]
    fn t19_shared_state_and_gateway_handle_multithreaded_requests_safely() {
        let state = Arc::new(SharedAppState::new());
        let clock = Arc::new(VirtualClock::new(1_000));
        let gw = Arc::new(HybridGateway::new(state, clock, GatewayConfig::default()).unwrap());

        let mut handles = Vec::new();
        for tid in 0..4u64 {
            let gw_cloned = Arc::clone(&gw);
            handles.push(std::thread::spawn(move || {
                for j in 0..10u64 {
                    let ip = format!("10.2.{tid}.{j}");
                    let post = HttpRequest::new(HttpMethod::Post, "/products")
                        .with_client_ip(ip.clone())
                        .with_json_body(format!(
                            r#"{{"name":"Item-{tid}-{j}","price_cents":1000,"in_stock":true}}"#
                        ));
                    assert_eq!(gw_cloned.handle(post).status, 201);
                    assert_eq!(gw_cloned.handle(get_product_request(101, &ip)).status, 200);
                }
            }));
        }
        for h in handles {
            h.join().unwrap();
        }
        assert_eq!(gw.state().product_count(), 42);
        assert_eq!(gw.metrics().snapshot(), (80, 80, 0, 0));
    }

    #[test]
    fn t20_grpc_server_rejects_malformed_frames_and_invalid_arguments() {
        let state = Arc::new(SharedAppState::new());
        let clock = Arc::new(VirtualClock::new(2_000));
        let server = crate::gateway::ProductGrpcServer::new(state, clock);

        assert_eq!(
            server.get_product(&[0, 0, 0], None),
            Err(GrpcStatus::InvalidArgument)
        );
        let empty_frame = GrpcFrame::encode(&[]).unwrap();
        assert_eq!(
            server.get_product(&empty_frame, None),
            Err(GrpcStatus::InvalidArgument)
        );

        // Tạo sản phẩm giá = 0 bị từ chối bằng INVALID_ARGUMENT
        let bad_proto = ProtobufWireCodec::encode_product(&ProductEntity {
            id: 0,
            name: "Bad".into(),
            price_cents: 0,
            in_stock: true,
        });
        let bad_frame = GrpcFrame::encode(&bad_proto).unwrap();
        assert_eq!(
            server.create_product(&bad_frame, None),
            Err(GrpcStatus::InvalidArgument)
        );
        assert_eq!(
            server.create_product(&bad_frame, Some(1_999)),
            Err(GrpcStatus::DeadlineExceeded)
        );
    }

    #[test]
    fn t21_http2_config_rejects_zero_bounds() {
        assert!(matches!(
            Http2Multiplexer::new(Http2Config {
                max_concurrent_streams: 0,
                ..Http2Config::default()
            }),
            Err(TransportError::InvalidConfig(_))
        ));
        assert!(matches!(
            Http2Multiplexer::new(Http2Config {
                max_frame_bytes: 0,
                ..Http2Config::default()
            }),
            Err(TransportError::InvalidConfig(_))
        ));
    }

    #[test]
    fn t22_deadline_layer_rejects_expired_and_invalid_headers() {
        use crate::tower_layer::{Clock, DeadlineLayer, Service};

        struct Echo;
        impl Service for Echo {
            fn call(&self, _req: HttpRequest) -> HttpResponse {
                HttpResponse::json(200, r#"{"ok":true}"#)
            }
        }

        let clock = Arc::new(VirtualClock::new(1_000));
        let svc = DeadlineLayer::new(Arc::clone(&clock) as Arc<dyn Clock>).wrap(Echo);

        // Chưa quá hạn -> cho qua
        let valid = get_product_request(1, "1.1.1.1").with_header("x-deadline-ms", "1000");
        assert_eq!(svc.call(valid).status, 200);

        // Quá hạn -> 504 Gateway Timeout
        clock.advance_ms(1);
        let expired = get_product_request(1, "1.1.1.1").with_header("x-deadline-ms", "1000");
        assert_eq!(svc.call(expired).status, 504);

        // Header sai định dạng số -> 400 Bad Request
        let bad_hdr = get_product_request(1, "1.1.1.1").with_header("x-deadline-ms", "abc");
        assert_eq!(svc.call(bad_hdr).status, 400);
    }

    #[test]
    fn t23_json_parser_handles_escapes_trailing_junk_and_empty_object() {
        use crate::wire::{JsonParseError, parse_create_product_json};

        // Escape hợp lệ + dấu cách + cặp khóa bất kỳ thứ tự
        let parsed = parse_create_product_json(
            r#" { "in_stock" : false , "price_cents" : 99000 , "name" : "Bàn \"Pro\"\tV2" } "#,
        )
        .unwrap();
        assert_eq!(parsed.name, "Bàn \"Pro\"\tV2");
        assert_eq!(parsed.price_cents, 99_000);
        assert!(!parsed.in_stock);

        // Đối tượng rỗng hợp lệ về cú pháp nhưng thiếu trường -> ValidationError (422)
        assert!(matches!(
            parse_create_product_json("{}"),
            Err(JsonParseError::ValidationError(_))
        ));

        // Ký tự rác theo sau object -> MalformedSyntax (400)
        assert!(matches!(
            parse_create_product_json(r#"{"name":"A","price_cents":10} trailing"#),
            Err(JsonParseError::MalformedSyntax(_))
        ));
    }

    #[test]
    fn t24_display_impls_and_empty_latency_estimate_work_cleanly() {
        assert_eq!(HttpMethod::Get.to_string(), "GET");
        assert!(DecodeError::Truncated.to_string().contains("cắt cụt"));
        assert!(GrpcStatus::NotFound.to_string().contains("NOT_FOUND"));
        assert!(
            AppError::ServiceUnavailable("busy")
                .to_string()
                .contains("503")
        );
        assert!(
            TransportError::InvalidConfig("bad")
                .to_string()
                .contains("không hợp lệ")
        );

        let empty = estimate_protocol_latency(&[], 500_000, 1_000_000, 4);
        assert_eq!(
            (
                empty.http1_total_ns,
                empty.http2_clean_ns,
                empty.http2_loss_hol_ns
            ),
            (0, 0, 0)
        );
    }
}
