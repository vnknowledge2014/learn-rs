#![forbid(unsafe_code)]

//! # Chương 113 — Xây dựng OpenCode từ đầu bằng Rust 2024 thuần `std` & Lập trình hàm
//!
//! Mô phỏng kiến trúc lõi thuần hàm (Functional Core / Imperative Shell) của
//! `anomalyco/opencode` v2.4.5 (`5bfde9dd9d878d58e1921a57044bc732f9a81b49`):
//! - Step 1: Định danh bọc (Branded Newtypes), ADT thông điệp/phần tử, Typestate `ToolCall`,
//!   và Vị nhóm giao hoán `UsageRecord` / `PicoDollars`.
//! - Step 2: Nhật ký sự kiện bất biến `EventLog<DurableEvent>` (Free Monoid), CQRS fold
//!   `SessionProjection`, phân tách bền/tạm và đại số ranh giới hộp thư `reach`.
//! - Step 3: Đại số chính sách `Policy` (`Rules`/`Override`/`Fallback`), dàn nối `PermEffect`
//!   (`Allow < Ask < Deny`), diễn giải trừu tượng `ReachableSet`, wildcard và `ShellScanner` đóng an toàn.
//! - Step 4: Hệ thống plugin tự ăn mình (dogfooded): `TransformRegistry<S>` (`Endo<S>` Monoid)
//!   với nạp nóng diff tiền tố + hoàn tác khi lỗi, đường ống Kleisli `HookChain` và 7 tác tử tích hợp.
//! - Step 5: Kho cây Merkle bóng cô lập `TreeStore` và Typestate hoàn tác hai pha `RevertSession`.
//! - Step 6: Bộ công cụ định kiểu, chính sách `model_tools`, thuật toán `edit` 3 tầng + LCS giữ CRLF/LF,
//!   bộ vá đa hunk `patch` nguyên tử và cắt đầu ra an toàn UTF-8 `ToolOutputTruncator`.
//! - Step 7: Kinh tế học ngữ cảnh, tính trước nền ấm cache và cắt tỉa lũy tiến 5 mức + chuỗi thu nhỏ.
//! - Step 8: Lõi thuần hàm `step(CoreState, InputEvent) -> (CoreState, Vec<Effect>)`,
//!   bộ điều phối gộp chuông cửa `RunCoordinator`, claim ghi trước, phục hồi sau sập và 5 rào chắn vòng lặp.
//! - Step 9: Ranh giới lệnh/truy vấn Client-Server, cô lập theo `LocationRef` và `EventFeed` SSE hữu hạn.
//! - Step 10: Vỏ mệnh lệnh tất định `MockRuntime`, kịch bản `main()` và bộ kiểm thử luật đại số.

// Khởi đầu từ các cấu trúc kiểu & đại số miền (không phụ thuộc crate ngoài)

// ============================================================================
// STEP 1: ĐỊNH DANH BỌC, ADT DỮ LIỆU, TYPESTATE TOOLCALL & VỊ NHÓM USAGE
// ============================================================================

pub mod domain {
    use std::collections::BTreeMap;
    use std::error::Error;
    use std::fmt;
    use std::marker::PhantomData;

    /// Hàm băm SHA-256 chuẩn FIPS 180-4 (thuần `std`) dùng cho Merkle tree và băm đối số.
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
                *word = u32::from_be_bytes([
                    chunk[off],
                    chunk[off + 1],
                    chunk[off + 2],
                    chunk[off + 3],
                ]);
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

    /// Đóng khung độ dài (`<len>:<field>;`) trước khi băm để chống va chạm ranh giới trường.
    pub fn push_lp(buf: &mut String, field: &str) {
        use std::fmt::Write;
        let _ = write!(buf, "{}:{field};", field.len());
    }

    /// Giao ước Vị nhóm (Monoid): có phần tử đơn vị và phép gộp có tính kết hợp.
    pub trait Monoid: Sized {
        /// Phần tử đơn vị (identity).
        fn empty() -> Self;
        /// Phép gộp hai ngôi đóng kín có tính kết hợp.
        fn combine(&self, other: &Self) -> Self;
    }

    /// Gấp một lát cắt các phần tử `Monoid` về một giá trị duy nhất.
    pub fn fold_monoid<M: Monoid>(items: &[M]) -> M {
        items.iter().fold(M::empty(), |acc, item| acc.combine(item))
    }

    /// Lỗi khởi tạo kiểu bọc ở biên miền (Parse, Don't Validate).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum DomainError {
        /// Định danh rỗng hoặc chỉ chứa khoảng trắng.
        EmptyId(&'static str),
        /// Định danh chứa ký tự không hợp lệ (khoảng trắng, `/` hoặc ký tự điều khiển).
        InvalidIdChar(&'static str),
        /// Mã băm hex không đúng chuẩn 64 ký tự hex thường.
        InvalidHex(&'static str),
        /// Đường dẫn vị trí làm việc (`LocationRef`) rỗng hoặc không hợp lệ.
        InvalidLocation(String),
    }

    impl fmt::Display for DomainError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::EmptyId(kind) => write!(f, "định danh {kind} không được rỗng"),
                Self::InvalidIdChar(kind) => write!(f, "định danh {kind} chứa ký tự cấm"),
                Self::InvalidHex(kind) => write!(f, "mã băm {kind} phải gồm đúng 64 ký tự hex"),
                Self::InvalidLocation(raw) => write!(f, "đường dẫn Location không hợp lệ: {raw}"),
            }
        }
    }

    impl Error for DomainError {}

    fn validate_token_id(kind: &'static str, raw: &str) -> Result<String, DomainError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(DomainError::EmptyId(kind));
        }
        if !trimmed
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        {
            return Err(DomainError::InvalidIdChar(kind));
        }
        Ok(trimmed.to_string())
    }

    fn validate_sha256_hex(kind: &'static str, raw: &str) -> Result<String, DomainError> {
        let s = raw.trim().to_ascii_lowercase();
        if s.len() != 64 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(DomainError::InvalidHex(kind));
        }
        Ok(s)
    }

    /// Định danh phiên làm việc được chứng nhận ở biên hệ thống.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct SessionId(String);

    impl SessionId {
        /// Phân tích và đóng dấu hợp lệ cho `SessionId`.
        pub fn parse(raw: &str) -> Result<Self, DomainError> {
            validate_token_id("SessionId", raw).map(Self)
        }

        /// Truy xuất chuỗi định danh bất biến.
        pub fn as_str(&self) -> &str {
            &self.0
        }
    }

    impl fmt::Display for SessionId {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str(&self.0)
        }
    }

    /// Định danh thông điệp phiên làm việc.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct MessageId(String);

    impl MessageId {
        /// Phân tích và đóng dấu hợp lệ cho `MessageId`.
        pub fn parse(raw: &str) -> Result<Self, DomainError> {
            validate_token_id("MessageId", raw).map(Self)
        }

        /// Truy xuất chuỗi định danh.
        pub fn as_str(&self) -> &str {
            &self.0
        }
    }

    impl fmt::Display for MessageId {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str(&self.0)
        }
    }

    /// Định danh một lời gọi công cụ trong thông điệp trợ lý.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct CallId(String);

    impl CallId {
        /// Phân tích và đóng dấu hợp lệ cho `CallId`.
        pub fn parse(raw: &str) -> Result<Self, DomainError> {
            validate_token_id("CallId", raw).map(Self)
        }

        /// Truy xuất chuỗi định danh.
        pub fn as_str(&self) -> &str {
            &self.0
        }
    }

    impl fmt::Display for CallId {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str(&self.0)
        }
    }

    /// Mã băm nội dung tệp bất biến (Blob SHA-256).
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct BlobHash(String);

    impl BlobHash {
        /// Tính trực tiếp mã băm nội dung từ bytes.
        pub fn from_content(bytes: &[u8]) -> Self {
            Self(sha256_hex(bytes))
        }

        /// Phân tích mã băm hex 64 ký tự đã có.
        pub fn parse_hex(raw: &str) -> Result<Self, DomainError> {
            validate_sha256_hex("BlobHash", raw).map(Self)
        }

        /// Chuỗi hex SHA-256.
        pub fn as_str(&self) -> &str {
            &self.0
        }
    }

    impl fmt::Display for BlobHash {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str(&self.0)
        }
    }

    /// Mã băm ảnh chụp cây thư mục bóng (`TreeHash` SHA-256).
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct TreeHash(String);

    impl TreeHash {
        /// Dựng `TreeHash` từ mã hex 64 ký tự đã tính.
        pub fn from_raw_hex(raw: &str) -> Result<Self, DomainError> {
            validate_sha256_hex("TreeHash", raw).map(Self)
        }

        /// Ảnh chụp rỗng chuẩn hóa.
        pub fn empty_tree() -> Self {
            Self(sha256_hex(b"opencode:empty_tree"))
        }

        /// Chuỗi hex SHA-256.
        pub fn as_str(&self) -> &str {
            &self.0
        }
    }

    impl fmt::Display for TreeHash {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str(&self.0)
        }
    }

    /// Đường dẫn thư mục làm việc chuẩn hóa để cô lập dịch vụ theo Location.
    #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct LocationRef(String);

    impl LocationRef {
        /// Chuẩn hóa dấu phân tách `\` thành `/` và loại bỏ `/` thừa ở cuối.
        pub fn parse(raw: &str) -> Result<Self, DomainError> {
            let replaced = raw.trim().replace('\\', "/");
            let normalized = if replaced == "/" {
                replaced
            } else {
                replaced.trim_end_matches('/').to_string()
            };
            if normalized.is_empty() {
                return Err(DomainError::InvalidLocation(raw.to_string()));
            }
            Ok(Self(normalized))
        }

        /// Chuỗi đường dẫn chuẩn hóa.
        pub fn as_str(&self) -> &str {
            &self.0
        }
    }

    impl fmt::Display for LocationRef {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str(&self.0)
        }
    }

    /// Đơn vị tiền tệ số nguyên không trôi sai số dấu phẩy động (`1 USD = 10^12 PicoDollars`).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
    pub struct PicoDollars(pub u128);

    impl PicoDollars {
        /// Số pico-đô trong 1 USD.
        pub const ONE_USD: u128 = 1_000_000_000_000;
        /// Giá trị không đồng.
        pub const ZERO: Self = Self(0);

        /// Cộng có bão hòa tránh tràn số học.
        pub const fn saturating_add(self, other: Self) -> Self {
            Self(self.0.saturating_add(other.0))
        }

        /// Đổi sang micro-đô (phần triệu USD) phục vụ hiển thị tóm tắt.
        pub const fn as_micros(self) -> u128 {
            self.0 / 1_000_000
        }
    }

    impl fmt::Display for PicoDollars {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let whole = self.0 / Self::ONE_USD;
            let frac = (self.0 % Self::ONE_USD) / 1_000_000;
            write!(f, "USD {whole}.{frac:06}")
        }
    }

    /// 5 bộ đếm token của một lượt suy luận OpenCode v2.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub struct TokenUsage {
        /// Token đầu vào không qua cache.
        pub input: u64,
        /// Token sinh ra.
        pub output: u64,
        /// Token lập luận (reasoning/thinking).
        pub reasoning: u64,
        /// Token đọc trúng prompt cache.
        pub cache_read: u64,
        /// Token ghi mới vào prompt cache.
        pub cache_write: u64,
    }

    impl TokenUsage {
        /// Bộ đếm toàn không.
        pub const ZERO: Self = Self {
            input: 0,
            output: 0,
            reasoning: 0,
            cache_read: 0,
            cache_write: 0,
        };

        /// Tổng token ngữ cảnh đã dùng.
        pub const fn total(&self) -> u64 {
            self.input
                .saturating_add(self.output)
                .saturating_add(self.reasoning)
                .saturating_add(self.cache_read)
                .saturating_add(self.cache_write)
        }

        /// Hợp nhất cộng tuyến tính hai bộ đếm token.
        pub const fn combine(&self, other: &Self) -> Self {
            Self {
                input: self.input.saturating_add(other.input),
                output: self.output.saturating_add(other.output),
                reasoning: self.reasoning.saturating_add(other.reasoning),
                cache_read: self.cache_read.saturating_add(other.cache_read),
                cache_write: self.cache_write.saturating_add(other.cache_write),
            }
        }
    }

    /// Biểu giá theo mỗi 1 triệu token (tính bằng `PicoDollars`) của mô hình.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct ModelCostRates {
        /// Đơn giá cho 1M input token.
        pub input_per_m: u128,
        /// Đơn giá cho 1M output token.
        pub output_per_m: u128,
        /// Đơn giá cho 1M reasoning token.
        pub reasoning_per_m: u128,
        /// Đơn giá cho 1M cache-read token.
        pub cache_read_per_m: u128,
        /// Đơn giá cho 1M cache-write token.
        pub cache_write_per_m: u128,
    }

    /// Sổ cái sử dụng token + chi phí tạo thành một Vị nhóm giao hoán (Commutative Monoid).
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub struct UsageRecord {
        /// 5 bộ đếm token.
        pub tokens: TokenUsage,
        /// Tổng chi phí số nguyên.
        pub cost: PicoDollars,
    }

    impl UsageRecord {
        /// Phần tử đơn vị rỗng.
        pub const ZERO: Self = Self {
            tokens: TokenUsage::ZERO,
            cost: PicoDollars::ZERO,
        };

        /// Tính `UsageRecord` chính xác từ token và bảng đơn giá theo 1M token.
        pub const fn from_tokens(tokens: TokenUsage, rates: &ModelCostRates) -> Self {
            let cost_pico = (tokens.input as u128) * (rates.input_per_m / 1_000_000)
                + (tokens.output as u128) * (rates.output_per_m / 1_000_000)
                + (tokens.reasoning as u128) * (rates.reasoning_per_m / 1_000_000)
                + (tokens.cache_read as u128) * (rates.cache_read_per_m / 1_000_000)
                + (tokens.cache_write as u128) * (rates.cache_write_per_m / 1_000_000);
            Self {
                tokens,
                cost: PicoDollars(cost_pico),
            }
        }
    }

    impl Monoid for UsageRecord {
        fn empty() -> Self {
            Self::ZERO
        }

        fn combine(&self, other: &Self) -> Self {
            Self {
                tokens: self.tokens.combine(&other.tokens),
                cost: self.cost.saturating_add(other.cost),
            }
        }
    }

    // ------------------------------------------------------------------------
    // TYPESTATE TOOLCALL: Streaming -> Running -> Settled
    // ------------------------------------------------------------------------

    /// Trạng thái đang nhận các mảnh JSON đầu vào của lời gọi công cụ.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Streaming;

    /// Trạng thái công cụ đang chạy (có thể lưu `durable_data` để bàn giao khi server khởi động lại).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Running;

    /// Trạng thái công cụ đã khép lại (hoàn tất hoặc lỗi), đủ điều kiện đưa vào ngữ cảnh LLM.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Settled;

    /// Kết quả sau khi một `ToolCall<Running>` đã khép lại.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum ToolOutcome {
        /// Công cụ chạy thành công.
        Completed {
            /// Nội dung trả về (có thể đã được cắt bớt).
            content: String,
            /// Có bị cắt và tràn ra tệp spill hay không.
            truncated: bool,
        },
        /// Công cụ thất bại có hoặc không thể sửa ở lượt kế tiếp.
        Error {
            /// Mô tả lỗi.
            error: String,
            /// Có cho phép mô hình tự sửa và tiếp tục lượt hay không.
            recoverable: bool,
        },
    }

    /// Máy trạng thái zero-cost Typestate cho một lời gọi công cụ (`ToolState`).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct ToolCall<S> {
        call_id: CallId,
        tool_name: String,
        raw_input: String,
        durable_data: Option<String>,
        metadata: BTreeMap<String, String>,
        outcome: Option<ToolOutcome>,
        _state: PhantomData<S>,
    }

    impl<S> ToolCall<S> {
        /// Định danh cuộc gọi.
        pub fn call_id(&self) -> &CallId {
            &self.call_id
        }

        /// Tên công cụ.
        pub fn tool_name(&self) -> &str {
            &self.tool_name
        }

        /// Chuỗi JSON tham số thô đã gom được.
        pub fn raw_input(&self) -> &str {
            &self.raw_input
        }

        /// Dữ liệu bàn giao bền vững (ví dụ ticket tiến trình daemon) khi chuyển giao tiến trình.
        pub fn durable_data(&self) -> Option<&str> {
            self.durable_data.as_deref()
        }
    }

    impl ToolCall<Streaming> {
        /// Mở một lời gọi công cụ mới ở pha streaming tham số.
        pub fn start(call_id: CallId, tool_name: impl Into<String>) -> Self {
            Self {
                call_id,
                tool_name: tool_name.into(),
                raw_input: String::new(),
                durable_data: None,
                metadata: BTreeMap::new(),
                outcome: None,
                _state: PhantomData,
            }
        }

        /// Nối thêm một mảnh JSON đầu vào theo lối thuần hàm.
        pub fn append_delta(&self, delta: &str) -> Self {
            let mut raw = self.raw_input.clone();
            raw.push_str(delta);
            Self {
                call_id: self.call_id.clone(),
                tool_name: self.tool_name.clone(),
                raw_input: raw,
                durable_data: self.durable_data.clone(),
                metadata: self.metadata.clone(),
                outcome: None,
                _state: PhantomData,
            }
        }

        /// Chốt JSON đầu vào và chuyển sang pha `Running`.
        pub fn finish_input(self, durable_data: Option<String>) -> ToolCall<Running> {
            ToolCall {
                call_id: self.call_id,
                tool_name: self.tool_name,
                raw_input: self.raw_input,
                durable_data,
                metadata: self.metadata,
                outcome: None,
                _state: PhantomData,
            }
        }
    }

    impl ToolCall<Running> {
        /// Gắn hoặc cập nhật dữ liệu bàn giao bền vững cho tác vụ chạy dài.
        pub fn with_durable_data(mut self, data: String) -> Self {
            self.durable_data = Some(data);
            self
        }

        /// Kết thúc công cụ thành công, chuyển sang `Settled`.
        pub fn complete(
            self,
            content: String,
            truncated: bool,
            metadata: BTreeMap<String, String>,
        ) -> ToolCall<Settled> {
            ToolCall {
                call_id: self.call_id,
                tool_name: self.tool_name,
                raw_input: self.raw_input,
                durable_data: self.durable_data,
                metadata,
                outcome: Some(ToolOutcome::Completed { content, truncated }),
                _state: PhantomData,
            }
        }

        /// Kết thúc công cụ bằng lỗi, chuyển sang `Settled`.
        pub fn fail(self, error: String, recoverable: bool) -> ToolCall<Settled> {
            ToolCall {
                call_id: self.call_id,
                tool_name: self.tool_name,
                raw_input: self.raw_input,
                durable_data: self.durable_data,
                metadata: self.metadata,
                outcome: Some(ToolOutcome::Error { error, recoverable }),
                _state: PhantomData,
            }
        }
    }

    impl ToolCall<Settled> {
        /// Lấy kết quả khép lại (bảo đảm tồn tại ở kiểu `Settled`).
        pub fn outcome(&self) -> &ToolOutcome {
            self.outcome
                .as_ref()
                .expect("bất biến Typestate: ToolCall<Settled> luôn có outcome")
        }

        /// Metadata đính kèm kết quả.
        pub fn metadata(&self) -> &BTreeMap<String, String> {
            &self.metadata
        }

        /// Kiểm tra có phải kết quả lỗi không.
        pub fn is_error(&self) -> bool {
            matches!(self.outcome(), ToolOutcome::Error { .. })
        }
    }

    /// Bao bọc tổng các pha vòng đời công cụ để lưu trong `AssistantPart`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum ToolPartState {
        /// Đang nhận đầu vào JSON.
        Streaming(ToolCall<Streaming>),
        /// Đang thực thi.
        Running(ToolCall<Running>),
        /// Đã hoàn tất hoặc lỗi.
        Settled(ToolCall<Settled>),
    }

    impl ToolPartState {
        /// Định danh cuộc gọi bất kể pha.
        pub fn call_id(&self) -> &CallId {
            match self {
                Self::Streaming(c) => c.call_id(),
                Self::Running(c) => c.call_id(),
                Self::Settled(c) => c.call_id(),
            }
        }

        /// Chỉ trích xuất công cụ đã khép lại để dựng prompt LLM, ngăn công cụ dở dang lọt vào lịch sử.
        pub fn settled(&self) -> Option<&ToolCall<Settled>> {
            match self {
                Self::Settled(c) => Some(c),
                Self::Streaming(_) | Self::Running(_) => None,
            }
        }
    }

    /// Các thành phần nội dung chuẩn hóa của một thông điệp trợ lý (`session_part`).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum AssistantPart {
        /// Đoạn văn bản trả lời người dùng.
        Text {
            /// Nội dung văn bản.
            text: String,
            /// Có phải định dạng gốc từ provider không.
            native: bool,
        },
        /// Đoạn suy luận nội tâm (có thể kèm chữ ký mật mã).
        Reasoning {
            /// Nội dung lập luận.
            text: String,
            /// Chữ ký xác thực của nhà cung cấp nếu có.
            signature: Option<String>,
        },
        /// Phần gọi công cụ gắn máy trạng thái Typestate.
        Tool(ToolPartState),
    }

    /// Lý do kết thúc bước sinh của LLM.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum FinishReason {
        /// Trả lời xong tự nhiên.
        Stop,
        /// Kết thúc để chờ thực thi công cụ.
        ToolCalls,
        /// Chạm ngưỡng token đầu ra tối đa.
        Length,
        /// Bị bộ lọc nội dung chặn.
        ContentFilter,
        /// Lỗi từ nhà cung cấp.
        Error,
        /// Không rõ nguyên nhân.
        Unknown,
    }

    /// Trạng thái của thông điệp nén ngữ cảnh (`compaction`).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum CompactionStatus {
        /// Đang nén.
        Running,
        /// Đã nén xong.
        Completed,
        /// Nén thất bại.
        Failed(String),
    }

    /// Kết cục khi phiên chuyển về trạng thái nhàn rỗi (`idle`).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum IdleOutcome {
        /// Hoàn tất bình thường.
        Succeeded,
        /// Dừng do lỗi không hồi phục.
        Failed(String),
        /// Người dùng chủ động ngắt.
        Interrupted(String),
    }

    /// Cặp ảnh chụp cây thư mục đầu và cuối một bước thực thi trợ lý.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct StepSnapshot {
        /// Cây Merkle trước khi bước chạy (làm điểm khôi phục cho `Revert`).
        pub start_tree: TreeHash,
        /// Cây Merkle sau khi bước kết thúc.
        pub end_tree: Option<TreeHash>,
        /// Danh sách tệp bị biến đổi trong bước.
        pub changed_files: Vec<String>,
    }

    /// Đúng 11 biến thể thông điệp phiên của OpenCode v2 (`packages/schema/src/session-message.ts`).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum SessionMessage {
        /// Tin nhắn đầu vào từ người dùng.
        User {
            /// ID thông điệp.
            id: MessageId,
            /// Thứ tự đơn điệu trong phiên.
            seq: u64,
            /// Nội dung chữ.
            text: String,
            /// Tệp đính kèm.
            files: Vec<String>,
            /// Kỹ năng kích hoạt.
            skills: Vec<String>,
        },
        /// Tin nhắn phản hồi của tác tử trợ lý.
        Assistant {
            /// ID thông điệp.
            id: MessageId,
            /// Thứ tự đơn điệu trong phiên.
            seq: u64,
            /// Tác tử xử lý.
            agent: String,
            /// Mô hình sử dụng.
            model: String,
            /// Các phần nội dung theo thứ tự.
            parts: Vec<AssistantPart>,
            /// Lý do kết thúc bước (None nếu đang bay).
            finish: Option<FinishReason>,
            /// Mức dùng token & chi phí của bước.
            usage: UsageRecord,
            /// Ảnh chụp cây thư mục của bước.
            snapshot: Option<StepSnapshot>,
        },
        /// Tin nhắn tổng hợp do hệ thống/hook/subagent bơm vào.
        Synthetic {
            /// ID thông điệp.
            id: MessageId,
            /// Thứ tự đơn điệu.
            seq: u64,
            /// Nội dung văn bản.
            text: String,
            /// Mô tả nguồn sinh (vd. báo cáo tác tử con hoặc thông báo khôi phục).
            description: String,
        },
        /// Chỉ dẫn hệ thống động.
        System {
            /// ID thông điệp.
            id: MessageId,
            /// Thứ tự đơn điệu.
            seq: u64,
            /// Nội dung chỉ dẫn.
            text: String,
        },
        /// Kết quả kích hoạt một kỹ năng.
        Skill {
            /// ID thông điệp.
            id: MessageId,
            /// Thứ tự đơn điệu.
            seq: u64,
            /// Tên kỹ năng.
            name: String,
            /// Nội dung nạp từ `SKILL.md`.
            content: String,
        },
        /// Dấu vết chạy shell trực tiếp từ người dùng hoặc công cụ.
        Shell {
            /// ID thông điệp.
            id: MessageId,
            /// Thứ tự đơn điệu.
            seq: u64,
            /// Lệnh chạy.
            command: String,
            /// Đầu ra thu được.
            output: Option<String>,
            /// Mã thoát tiến trình (None nếu còn chạy dở).
            exit_code: Option<i32>,
        },
        /// Điểm kiểm tra nén ngữ cảnh.
        Compaction {
            /// ID thông điệp.
            id: MessageId,
            /// Thứ tự đơn điệu.
            seq: u64,
            /// Trạng thái nén.
            status: CompactionStatus,
            /// Tóm tắt 7 mục.
            summary: String,
            /// ID tin nhắn neo giữ lại nguyên văn phía sau.
            keep_id: Option<MessageId>,
            /// Phần ngữ cảnh gần nhất được giữ nguyên văn.
            recent_text: String,
        },
        /// Đánh dấu phiên về trạng thái nhàn rỗi.
        Idle {
            /// ID thông điệp.
            id: MessageId,
            /// Thứ tự đơn điệu.
            seq: u64,
            /// Kết cục.
            outcome: IdleOutcome,
        },
        /// Sự kiện chuyển tác tử chủ trì phiên.
        AgentSwitched {
            /// ID thông điệp.
            id: MessageId,
            /// Thứ tự đơn điệu.
            seq: u64,
            /// Tác tử cũ.
            from: String,
            /// Tác tử mới.
            to: String,
        },
        /// Sự kiện chuyển mô hình suy luận.
        ModelSwitched {
            /// ID thông điệp.
            id: MessageId,
            /// Thứ tự đơn điệu.
            seq: u64,
            /// Mô hình cũ.
            from: String,
            /// Mô hình mới.
            to: String,
        },
        /// Sự kiện di chuyển phiên sang thư mục Location khác.
        LocationSwitched {
            /// ID thông điệp.
            id: MessageId,
            /// Thứ tự đơn điệu.
            seq: u64,
            /// Vị trí cũ.
            from: LocationRef,
            /// Vị trí mới.
            to: LocationRef,
        },
    }

    impl SessionMessage {
        /// Lấy ID thông điệp.
        pub fn id(&self) -> &MessageId {
            match self {
                Self::User { id, .. }
                | Self::Assistant { id, .. }
                | Self::Synthetic { id, .. }
                | Self::System { id, .. }
                | Self::Skill { id, .. }
                | Self::Shell { id, .. }
                | Self::Compaction { id, .. }
                | Self::Idle { id, .. }
                | Self::AgentSwitched { id, .. }
                | Self::ModelSwitched { id, .. }
                | Self::LocationSwitched { id, .. } => id,
            }
        }

        /// Lấy số thứ tự `seq` đơn điệu của thông điệp trong phiên.
        pub fn seq(&self) -> u64 {
            match self {
                Self::User { seq, .. }
                | Self::Assistant { seq, .. }
                | Self::Synthetic { seq, .. }
                | Self::System { seq, .. }
                | Self::Skill { seq, .. }
                | Self::Shell { seq, .. }
                | Self::Compaction { seq, .. }
                | Self::Idle { seq, .. }
                | Self::AgentSwitched { seq, .. }
                | Self::ModelSwitched { seq, .. }
                | Self::LocationSwitched { seq, .. } => *seq,
            }
        }

        /// Quy tắc `projectFork`: chỉ sao chép lịch sử đã khép lại, bỏ qua các dòng đang chạy dở.
        pub fn is_settled_for_fork(&self) -> bool {
            match self {
                Self::Assistant { finish, .. } => finish.is_some(),
                Self::Shell { exit_code, .. } => exit_code.is_some(),
                Self::Compaction { status, .. } => {
                    matches!(status, CompactionStatus::Completed)
                }
                _ => true,
            }
        }

        /// Trích xuất danh sách `ToolCall<Settled>` đã khép lại (bảo đảm an toàn kiểu cho prompt LLM).
        pub fn settled_tools(&self) -> Vec<&ToolCall<Settled>> {
            match self {
                Self::Assistant { parts, .. } => parts
                    .iter()
                    .filter_map(|p| match p {
                        AssistantPart::Tool(state) => state.settled(),
                        AssistantPart::Text { .. } | AssistantPart::Reasoning { .. } => None,
                    })
                    .collect(),
                _ => Vec::new(),
            }
        }
    }
}

// ============================================================================
// STEP 2: NHẬT KÝ SỰ KIỆN FREE MONOID, CHIẾU TRẠNG THÁI CQRS & ĐẠI SỐ INBOX
// ============================================================================

pub mod event_log {
    use super::domain::{
        AssistantPart, CallId, CompactionStatus, FinishReason, IdleOutcome, LocationRef, MessageId,
        Monoid, SessionId, SessionMessage, StepSnapshot, ToolCall, ToolPartState, TreeHash,
        UsageRecord,
    };
    use std::collections::BTreeMap;

    /// Chế độ giao vào hộp thư: xen giữa lượt (`Steer`) hay xếp hàng chờ lượt sau (`Queue`).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Delivery {
        /// Chiếm quyền ưu tiên ở ranh giới bước tiếp theo ngay trong lượt đang chạy.
        Steer,
        /// Xếp hàng, chỉ được nâng cấp khi phiên ở ranh giới nhàn rỗi hoặc mới bắt đầu.
        Queue,
    }

    /// Phân loại mục việc chờ trong `session_inbox`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum InboxKind {
        /// Prompt từ người dùng.
        User {
            /// Nội dung văn bản.
            text: String,
            /// Tệp đính kèm.
            files: Vec<String>,
        },
        /// Thông điệp tổng hợp (tác tử con hoặc hook nhàn rỗi).
        Synthetic {
            /// Nội dung văn bản.
            text: String,
            /// Mô tả nguồn gốc.
            description: String,
        },
        /// Lệnh nén ngữ cảnh `/compact`.
        Compaction {
            /// Có phải kích hoạt thủ công không.
            manual: bool,
        },
        /// Lệnh di chuyển phiên sang thư mục Location khác.
        Move {
            /// Thư mục đích.
            target: LocationRef,
        },
    }

    impl InboxKind {
        /// Nhãn định loại bất biến dùng cho kiểm tra xung đột vòng đời (idempotency).
        pub fn discriminant(&self) -> &'static str {
            match self {
                Self::User { .. } => "user",
                Self::Synthetic { .. } => "synthetic",
                Self::Compaction { .. } => "compaction",
                Self::Move { .. } => "move",
            }
        }

        /// Kiểm tra mục việc có phải là lệnh điều khiển (`Compaction` / `Move`) không.
        pub fn is_control(&self) -> bool {
            matches!(self, Self::Compaction { .. } | Self::Move { .. })
        }
    }

    /// Một mục công việc chưa tiêu thụ nằm trong `session_inbox`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct InboxItem {
        /// ID thông điệp tương ứng (cũng là khóa lũy đẳng tiếp nhận).
        pub id: MessageId,
        /// Phiên sở hữu.
        pub session_id: SessionId,
        /// Loại công việc.
        pub kind: InboxKind,
        /// Cơ chế giao (`Steer` hay `Queue`).
        pub delivery: Delivery,
        /// Số thứ tự khi ghi nhận vào hộp thư.
        pub enqueued_seq: u64,
    }

    /// Vị trí của vòng lặp `SessionRunner` khi xét tiêu thụ hộp thư.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Position {
        /// Chạy phiên mới hoàn toàn.
        Fresh {
            /// Có ép chạy bước ngay cả khi hộp thư trống không.
            forced: bool,
        },
        /// Đang tiếp tục giữa chừng tại bước `step`.
        Continue {
            /// Chỉ số bước hiện tại.
            step: usize,
        },
        /// Vừa xong một lượt và chuẩn bị chuyển sang nhàn rỗi.
        BetweenTurns,
    }

    /// Phạm vi được phép nâng cấp từ hàng đợi.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Promotable {
        /// Cho phép lấy cả prompt đang xếp hàng khi nhàn rỗi.
        Input,
        /// Chỉ cho phép dứt điểm ý định lái hướng (`steer`) và mục điều khiển.
        Steer,
    }

    /// Tầm với của ranh giới bước vào hộp thư phiên.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Reach {
        /// Chỉ nhận các mục `Steer`.
        Steer,
        /// Nhận các mục `Steer`, cộng thêm tối đa 1 mục điều khiển (`Compaction`/`Move`) ở đầu hàng đợi.
        Control,
        /// Nhận `Steer`, và nếu không có steer thì lấy tối đa 1 mục bất kỳ ở đầu hàng đợi.
        Input,
    }

    /// Hàm đại số `reach(at, entering, promotable)` khớp `packages/core/src/session/runner/index.ts`.
    pub fn reach(at: Position, entering: bool, promotable: Promotable) -> Reach {
        match at {
            Position::Continue { .. } => {
                if entering {
                    Reach::Control
                } else {
                    Reach::Steer
                }
            }
            Position::Fresh { .. } | Position::BetweenTurns => match promotable {
                Promotable::Steer => Reach::Control,
                Promotable::Input => Reach::Input,
            },
        }
    }

    /// Các biến cố bền vững được ghi vào nhật ký sự kiện và chiếu giao dịch vào SQLite.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum DurableEventKind {
        /// Tạo phiên mới.
        SessionCreated {
            /// Vị trí làm việc ban đầu.
            location: LocationRef,
            /// Tác tử mặc định.
            agent: String,
            /// Mô hình mặc định.
            model: String,
        },
        /// Đổi tiêu đề phiên.
        SessionRenamed {
            /// Tiêu đề mới (thường 3-5 từ).
            title: String,
        },
        /// Di chuyển phiên sang Location khác.
        SessionMoved {
            /// Thư mục mới.
            to: LocationRef,
        },
        /// Chọn tác tử mới.
        AgentSelected {
            /// Mã tác tử.
            agent: String,
        },
        /// Chọn mô hình mới.
        ModelSelected {
            /// Mã mô hình.
            model: String,
        },
        /// Nạp mục việc vào hộp thư chờ.
        InboxEnqueued {
            /// Mục việc.
            item: InboxItem,
        },
        /// Giao mục việc từ hộp thư thành thông điệp hiển thị trong lịch sử.
        InboxDelivered {
            /// ID mục việc.
            item_id: MessageId,
            /// Thứ tự thông điệp được gán.
            assigned_seq: u64,
        },
        /// Hủy mục việc trong hộp thư.
        InboxCancelled {
            /// ID mục việc.
            item_id: MessageId,
        },
        /// Đóng dấu ghi trước quyền chạy phiên (`time_suspended`).
        ExecutionStarted {
            /// Mốc thời gian ảo lúc giữ claim.
            claimed_at_ms: u64,
        },
        /// Tăng biến đếm số lần phục hồi sau sự cố.
        ResumeAttemptIncremented {
            /// Giá trị bộ đếm mới.
            attempts: u32,
        },
        /// Khép lại quyền chạy khi về nhàn rỗi hoặc thất bại kết thúc.
        ExecutionSettled {
            /// ID thông điệp `Idle`.
            msg_id: MessageId,
            /// Kết cục cuối cùng.
            outcome: IdleOutcome,
        },
        /// Bắt đầu một bước suy luận LLM mới.
        StepStarted {
            /// ID thông điệp trợ lý.
            msg_id: MessageId,
            /// Tác tử chạy bước.
            agent: String,
            /// Mô hình chạy bước.
            model: String,
            /// Cây ảnh chụp đầu bước.
            start_tree: TreeHash,
        },
        /// Ghi nhận phần văn bản trợ lý hoàn chỉnh.
        TextEnded {
            /// ID thông điệp trợ lý.
            msg_id: MessageId,
            /// Vị trí phần trong thông điệp.
            ordinal: usize,
            /// Nội dung văn bản.
            text: String,
            /// Cờ native.
            native: bool,
        },
        /// Ghi nhận phần suy luận hoàn chỉnh.
        ReasoningEnded {
            /// ID thông điệp trợ lý.
            msg_id: MessageId,
            /// Vị trí phần.
            ordinal: usize,
            /// Nội dung suy luận.
            text: String,
            /// Chữ ký xác thực.
            signature: Option<String>,
        },
        /// Bắt đầu nhận đầu vào một lời gọi công cụ.
        ToolInputStarted {
            /// ID thông điệp trợ lý.
            msg_id: MessageId,
            /// Vị trí phần.
            ordinal: usize,
            /// ID cuộc gọi công cụ.
            call_id: CallId,
            /// Tên công cụ.
            tool: String,
        },
        /// Chốt JSON đầu vào và chuyển công cụ sang đang chạy.
        ToolInputEnded {
            /// ID thông điệp trợ lý.
            msg_id: MessageId,
            /// ID cuộc gọi.
            call_id: CallId,
            /// JSON đầu vào.
            raw_input: String,
            /// Dữ liệu bàn giao bền vững (vd. PTY ticket).
            durable_data: Option<String>,
        },
        /// Công cụ hoàn thành thành công.
        ToolSucceeded {
            /// ID thông điệp trợ lý.
            msg_id: MessageId,
            /// ID cuộc gọi.
            call_id: CallId,
            /// Đầu ra công cụ (đã qua cắt ngọn).
            content: String,
            /// Cờ đánh dấu có bị cắt.
            truncated: bool,
            /// Siêu dữ liệu bổ sung.
            metadata: BTreeMap<String, String>,
        },
        /// Công cụ kết thúc với lỗi.
        ToolFailed {
            /// ID thông điệp trợ lý.
            msg_id: MessageId,
            /// ID cuộc gọi.
            call_id: CallId,
            /// Thông báo lỗi.
            error: String,
            /// Cho phép LLM tiếp tục sửa sai không.
            recoverable: bool,
        },
        /// Kết thúc bước suy luận với lý do dừng, usage và ảnh chụp cuối bước.
        StepEnded {
            /// ID thông điệp trợ lý.
            msg_id: MessageId,
            /// Lý do kết thúc.
            finish: FinishReason,
            /// Mức dùng token & chi phí của bước.
            usage: UsageRecord,
            /// Ảnh chụp cuối bước.
            end_tree: Option<TreeHash>,
            /// Danh sách tệp đã đổi.
            changed_files: Vec<String>,
        },
        /// Ghi nhận thông điệp tổng hợp (báo cáo subagent, thông báo khôi phục...).
        SyntheticRecorded {
            /// ID thông điệp.
            msg_id: MessageId,
            /// Nội dung.
            text: String,
            /// Mô tả.
            description: String,
        },
        /// Bắt đầu phiên nén ngữ cảnh.
        CompactionStarted {
            /// ID thông điệp compaction.
            msg_id: MessageId,
        },
        /// Kết thúc nén ngữ cảnh thành công.
        CompactionEnded {
            /// ID thông điệp compaction.
            msg_id: MessageId,
            /// Tóm tắt 7 mục.
            summary: String,
            /// ID neo giữ nguyên văn.
            keep_id: Option<MessageId>,
            /// Đoạn giữ nguyên văn.
            recent_text: String,
        },
        /// Nén ngữ cảnh thất bại.
        CompactionFailed {
            /// ID thông điệp compaction.
            msg_id: MessageId,
            /// Nguyên nhân lỗi.
            error: String,
        },
        /// Đặt trạng thái hoàn tác hai pha (`Staged`).
        RevertStaged {
            /// Thông điệp mục tiêu quay lui.
            message_id: MessageId,
            /// Ảnh chụp gốc trước khi hoàn tác.
            original_snapshot: TreeHash,
            /// Danh sách tệp bị tác động.
            files: Vec<String>,
        },
        /// Hủy hoàn tác (`Clear` / Unrevert).
        RevertCleared,
        /// Chốt hoàn tác và cắt lịch sử sau thông điệp mục tiêu.
        RevertCommitted {
            /// Thông điệp giữ lại sau cùng.
            to_message: MessageId,
        },
        /// Ghi nhận chi phí bổ sung (ví dụ tác vụ nền / compaction).
        UsageRecorded {
            /// Mức dùng token & chi phí.
            usage: UsageRecord,
        },
    }

    /// Bao thư sự kiện bền vững có thứ tự đơn điệu trên từng phiên.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct DurableEvent {
        /// Số thứ tự đơn điệu toàn cục trong phiên.
        pub seq: u64,
        /// Định danh tập hợp phiên.
        pub aggregate_id: SessionId,
        /// Mốc thời gian ảo tạo sự kiện.
        pub created_ms: u64,
        /// Nội dung sự kiện.
        pub kind: DurableEventKind,
    }

    /// Các sự kiện tạm thời phát thẳng lên Bus/SSE, KHÔNG bao giờ ghi vào `EventLog`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum EphemeralEvent {
        /// Mảnh chữ đang stream từ LLM.
        TextDelta {
            /// Phiên.
            session_id: SessionId,
            /// Thông điệp.
            msg_id: MessageId,
            /// Mảnh chữ.
            delta: String,
        },
        /// Mảnh suy luận đang stream.
        ReasoningDelta {
            /// Phiên.
            session_id: SessionId,
            /// Thông điệp.
            msg_id: MessageId,
            /// Mảnh chữ.
            delta: String,
        },
        /// Mảnh JSON đầu vào công cụ đang stream.
        ToolInputDelta {
            /// Phiên.
            session_id: SessionId,
            /// Cuộc gọi công cụ.
            call_id: CallId,
            /// Mảnh JSON.
            delta: String,
        },
        /// Tiến độ công cụ chạy dài.
        ToolProgress {
            /// Phiên.
            session_id: SessionId,
            /// Cuộc gọi công cụ.
            call_id: CallId,
            /// Thông tin tiến độ.
            detail: String,
        },
        /// Yêu cầu người dùng cấp quyền.
        PermissionAsked {
            /// Phiên.
            session_id: SessionId,
            /// ID yêu cầu cấp quyền.
            request_id: String,
            /// Hành động.
            action: String,
            /// Tài nguyên.
            resource: String,
        },
        /// Mảnh chữ từ tiến trình nén ngữ cảnh.
        CompactionDelta {
            /// Phiên.
            session_id: SessionId,
            /// Mảnh chữ.
            delta: String,
        },
        /// Cập nhật trực tiếp token/chi phí đang chạy.
        UsageUpdated {
            /// Phiên.
            session_id: SessionId,
            /// Số liệu tạm.
            usage: UsageRecord,
        },
    }

    /// Nhật ký sự kiện chỉ nối thêm — là Vị nhóm Tự do (Free Monoid) trên danh sách sự kiện.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct EventLog<E> {
        events: Vec<E>,
    }

    impl<E> Default for EventLog<E> {
        fn default() -> Self {
            Self { events: Vec::new() }
        }
    }

    impl<E: Clone> Monoid for EventLog<E> {
        fn empty() -> Self {
            Self { events: Vec::new() }
        }

        fn combine(&self, other: &Self) -> Self {
            self.concat(other)
        }
    }

    impl<E: Clone> EventLog<E> {
        /// Nhật ký rỗng.
        pub fn new() -> Self {
            Self::empty()
        }

        /// Nhật ký chứa đúng một sự kiện.
        pub fn single(event: E) -> Self {
            Self {
                events: vec![event],
            }
        }

        /// Trả về nhật ký mới đã nối thêm 1 sự kiện ở cuối (bất biến).
        pub fn append(&self, event: E) -> Self {
            let mut next = self.events.clone();
            next.push(event);
            Self { events: next }
        }

        /// Nối hai nhật ký bất biến.
        pub fn concat(&self, other: &Self) -> Self {
            let mut next = Vec::with_capacity(self.events.len() + other.events.len());
            next.extend_from_slice(&self.events);
            next.extend_from_slice(&other.events);
            Self { events: next }
        }

        /// Xem lát cắt các sự kiện bất biến.
        pub fn events(&self) -> &[E] {
            &self.events
        }

        /// Độ dài nhật ký.
        pub fn len(&self) -> usize {
            self.events.len()
        }

        /// Kiểm tra rỗng.
        pub fn is_empty(&self) -> bool {
            self.events.is_empty()
        }
    }

    /// Trạng thái đang dàn dựng hoàn tác lưu trên hình chiếu phiên.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct RevertRecord {
        /// Thông điệp mục tiêu.
        pub message_id: MessageId,
        /// Ảnh chụp cây gốc trước khi stage revert.
        pub original_snapshot: TreeHash,
        /// Các tệp chịu tác động.
        pub files: Vec<String>,
    }

    /// Kết quả tiếp nhận vào hộp thư theo nguyên tắc lũy đẳng.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum AdmissionOutcome {
        /// Chấp nhận mới và ghi vào `session_inbox`.
        Admitted,
        /// Đã tồn tại cùng `(session_id, id, kind)` nên bỏ qua an toàn.
        Deduplicated,
    }

    /// Lỗi xung đột khi dùng lại `MessageId` cho phiên hoặc loại khác.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum InboxError {
        /// Trùng `MessageId` nhưng khác `session_id` hoặc khác loại (`kind`).
        LifecycleConflict(MessageId),
    }

    /// Hình chiếu trạng thái đọc CQRS được gấp thuần hàm từ `EventLog<DurableEvent>`.
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct SessionProjection {
        /// ID phiên.
        pub session_id: Option<SessionId>,
        /// Thư mục Location hiện hành.
        pub location: Option<LocationRef>,
        /// Tiêu đề phiên.
        pub title: String,
        /// Tác tử hiện tại.
        pub agent: String,
        /// Mô hình hiện tại.
        pub model: String,
        /// Danh sách thông điệp đã hiện thực hóa (sắp xếp theo `seq`).
        pub messages: Vec<SessionMessage>,
        /// Hàng đợi công việc chưa tiêu thụ (`session_inbox`).
        pub inbox: Vec<InboxItem>,
        /// Tổng chi phí và token tích lũy của phiên.
        pub total_usage: UsageRecord,
        /// Mốc thời gian giữ claim chạy (`time_suspended`).
        pub claimed_at_ms: Option<u64>,
        /// Số lần phục hồi liên tiếp của lượt hiện hành.
        pub resume_attempts: u32,
        /// Trạng thái revert đang stage nếu có.
        pub revert: Option<RevertRecord>,
        /// Bộ đếm tuần tự thông điệp kế tiếp.
        pub next_msg_seq: u64,
        /// Số thứ tự sự kiện cuối cùng đã chiếu.
        pub last_event_seq: u64,
    }

    fn update_tool_in_message(
        messages: &mut [SessionMessage],
        msg_id: &MessageId,
        call_id: &CallId,
        f: impl FnOnce(ToolPartState) -> ToolPartState,
    ) {
        if let Some(SessionMessage::Assistant { parts, .. }) =
            messages.iter_mut().find(|m| m.id() == msg_id)
        {
            for part in parts.iter_mut() {
                if let AssistantPart::Tool(state) = part
                    && state.call_id() == call_id
                {
                    let prev = std::mem::replace(
                        state,
                        ToolPartState::Streaming(ToolCall::start(call_id.clone(), "")),
                    );
                    *state = f(prev);
                    break;
                }
            }
        }
    }

    impl SessionProjection {
        /// Phép chuyển trạng thái toàn phần thuần túy cho một `DurableEvent` (`SessionProjector`).
        pub fn apply(&self, event: &DurableEvent) -> Self {
            let mut next = self.clone();
            next.last_event_seq = event.seq;
            match &event.kind {
                DurableEventKind::SessionCreated {
                    location,
                    agent,
                    model,
                } => {
                    next.session_id = Some(event.aggregate_id.clone());
                    next.location = Some(location.clone());
                    next.agent = agent.clone();
                    next.model = model.clone();
                    next.title = "New Session".to_string();
                }
                DurableEventKind::SessionRenamed { title } => {
                    next.title = title.clone();
                }
                DurableEventKind::SessionMoved { to } => {
                    let from = next.location.clone().unwrap_or_else(|| to.clone());
                    next.location = Some(to.clone());
                    let seq = next.next_msg_seq + 1;
                    next.next_msg_seq = seq;
                    let id = MessageId::parse(&format!("msg_move_{}", event.seq))
                        .unwrap_or_else(|_| MessageId::parse("msg_move").expect("id hợp lệ"));
                    next.messages.push(SessionMessage::LocationSwitched {
                        id,
                        seq,
                        from,
                        to: to.clone(),
                    });
                }
                DurableEventKind::AgentSelected { agent } => {
                    let from = next.agent.clone();
                    next.agent = agent.clone();
                    let seq = next.next_msg_seq + 1;
                    next.next_msg_seq = seq;
                    let id = MessageId::parse(&format!("msg_agent_{}", event.seq))
                        .unwrap_or_else(|_| MessageId::parse("msg_agent").expect("id hợp lệ"));
                    next.messages.push(SessionMessage::AgentSwitched {
                        id,
                        seq,
                        from,
                        to: agent.clone(),
                    });
                }
                DurableEventKind::ModelSelected { model } => {
                    let from = next.model.clone();
                    next.model = model.clone();
                    let seq = next.next_msg_seq + 1;
                    next.next_msg_seq = seq;
                    let id = MessageId::parse(&format!("msg_model_{}", event.seq))
                        .unwrap_or_else(|_| MessageId::parse("msg_model").expect("id hợp lệ"));
                    next.messages.push(SessionMessage::ModelSwitched {
                        id,
                        seq,
                        from,
                        to: model.clone(),
                    });
                }
                DurableEventKind::InboxEnqueued { item } => {
                    if matches!(next.check_admission(item), Ok(AdmissionOutcome::Admitted)) {
                        next.inbox.push(item.clone());
                    }
                }
                DurableEventKind::InboxDelivered {
                    item_id,
                    assigned_seq,
                } => {
                    if let Some(pos) = next.inbox.iter().position(|i| &i.id == item_id) {
                        let item = next.inbox.remove(pos);
                        if *assigned_seq > next.next_msg_seq {
                            next.next_msg_seq = *assigned_seq;
                        }
                        match item.kind {
                            InboxKind::User { text, files } => {
                                next.messages.push(SessionMessage::User {
                                    id: item.id,
                                    seq: *assigned_seq,
                                    text,
                                    files,
                                    skills: Vec::new(),
                                });
                            }
                            InboxKind::Synthetic { text, description } => {
                                next.messages.push(SessionMessage::Synthetic {
                                    id: item.id,
                                    seq: *assigned_seq,
                                    text,
                                    description,
                                });
                            }
                            InboxKind::Compaction { .. } => {
                                next.messages.push(SessionMessage::Compaction {
                                    id: item.id,
                                    seq: *assigned_seq,
                                    status: CompactionStatus::Running,
                                    summary: String::new(),
                                    keep_id: None,
                                    recent_text: String::new(),
                                });
                            }
                            InboxKind::Move { target } => {
                                let from = next.location.clone().unwrap_or_else(|| target.clone());
                                next.location = Some(target.clone());
                                next.messages.push(SessionMessage::LocationSwitched {
                                    id: item.id,
                                    seq: *assigned_seq,
                                    from,
                                    to: target,
                                });
                            }
                        }
                    }
                }
                DurableEventKind::InboxCancelled { item_id } => {
                    next.inbox.retain(|i| &i.id != item_id);
                }
                DurableEventKind::ExecutionStarted { claimed_at_ms } => {
                    next.claimed_at_ms = Some(*claimed_at_ms);
                }
                DurableEventKind::ResumeAttemptIncremented { attempts } => {
                    next.resume_attempts = *attempts;
                }
                DurableEventKind::ExecutionSettled { msg_id, outcome } => {
                    next.claimed_at_ms = None;
                    next.resume_attempts = 0;
                    let seq = next.next_msg_seq + 1;
                    next.next_msg_seq = seq;
                    next.messages.push(SessionMessage::Idle {
                        id: msg_id.clone(),
                        seq,
                        outcome: outcome.clone(),
                    });
                }
                DurableEventKind::StepStarted {
                    msg_id,
                    agent,
                    model,
                    start_tree,
                } => {
                    let seq = next.next_msg_seq + 1;
                    next.next_msg_seq = seq;
                    next.messages.push(SessionMessage::Assistant {
                        id: msg_id.clone(),
                        seq,
                        agent: agent.clone(),
                        model: model.clone(),
                        parts: Vec::new(),
                        finish: None,
                        usage: UsageRecord::ZERO,
                        snapshot: Some(StepSnapshot {
                            start_tree: start_tree.clone(),
                            end_tree: None,
                            changed_files: Vec::new(),
                        }),
                    });
                }
                DurableEventKind::TextEnded {
                    msg_id,
                    ordinal,
                    text,
                    native,
                } => {
                    if let Some(SessionMessage::Assistant { parts, .. }) =
                        next.messages.iter_mut().find(|m| m.id() == msg_id)
                    {
                        let part = AssistantPart::Text {
                            text: text.clone(),
                            native: *native,
                        };
                        if *ordinal < parts.len() {
                            parts[*ordinal] = part;
                        } else {
                            parts.push(part);
                        }
                    }
                }
                DurableEventKind::ReasoningEnded {
                    msg_id,
                    ordinal,
                    text,
                    signature,
                } => {
                    if let Some(SessionMessage::Assistant { parts, .. }) =
                        next.messages.iter_mut().find(|m| m.id() == msg_id)
                    {
                        let part = AssistantPart::Reasoning {
                            text: text.clone(),
                            signature: signature.clone(),
                        };
                        if *ordinal < parts.len() {
                            parts[*ordinal] = part;
                        } else {
                            parts.push(part);
                        }
                    }
                }
                DurableEventKind::ToolInputStarted {
                    msg_id,
                    ordinal,
                    call_id,
                    tool,
                } => {
                    if let Some(SessionMessage::Assistant { parts, .. }) =
                        next.messages.iter_mut().find(|m| m.id() == msg_id)
                    {
                        let part = AssistantPart::Tool(ToolPartState::Streaming(ToolCall::start(
                            call_id.clone(),
                            tool.clone(),
                        )));
                        if *ordinal < parts.len() {
                            parts[*ordinal] = part;
                        } else {
                            parts.push(part);
                        }
                    }
                }
                DurableEventKind::ToolInputEnded {
                    msg_id,
                    call_id,
                    raw_input,
                    durable_data,
                } => {
                    update_tool_in_message(
                        &mut next.messages,
                        msg_id,
                        call_id,
                        |state| match state {
                            ToolPartState::Streaming(c) => {
                                let filled = c.append_delta(raw_input);
                                ToolPartState::Running(filled.finish_input(durable_data.clone()))
                            }
                            other => other,
                        },
                    );
                }
                DurableEventKind::ToolSucceeded {
                    msg_id,
                    call_id,
                    content,
                    truncated,
                    metadata,
                } => {
                    update_tool_in_message(
                        &mut next.messages,
                        msg_id,
                        call_id,
                        |state| match state {
                            ToolPartState::Running(c) => ToolPartState::Settled(c.complete(
                                content.clone(),
                                *truncated,
                                metadata.clone(),
                            )),
                            ToolPartState::Streaming(c) => {
                                ToolPartState::Settled(c.finish_input(None).complete(
                                    content.clone(),
                                    *truncated,
                                    metadata.clone(),
                                ))
                            }
                            other => other,
                        },
                    );
                }
                DurableEventKind::ToolFailed {
                    msg_id,
                    call_id,
                    error,
                    recoverable,
                } => {
                    update_tool_in_message(
                        &mut next.messages,
                        msg_id,
                        call_id,
                        |state| match state {
                            ToolPartState::Running(c) => {
                                ToolPartState::Settled(c.fail(error.clone(), *recoverable))
                            }
                            ToolPartState::Streaming(c) => ToolPartState::Settled(
                                c.finish_input(None).fail(error.clone(), *recoverable),
                            ),
                            other => other,
                        },
                    );
                }
                DurableEventKind::StepEnded {
                    msg_id,
                    finish,
                    usage,
                    end_tree,
                    changed_files,
                } => {
                    next.total_usage = next.total_usage.combine(usage);
                    if let Some(SessionMessage::Assistant {
                        finish: slot_finish,
                        usage: slot_usage,
                        snapshot,
                        ..
                    }) = next.messages.iter_mut().find(|m| m.id() == msg_id)
                    {
                        *slot_finish = Some(*finish);
                        *slot_usage = *usage;
                        if let Some(snap) = snapshot.as_mut() {
                            snap.end_tree = end_tree.clone();
                            snap.changed_files = changed_files.clone();
                        }
                    }
                }
                DurableEventKind::SyntheticRecorded {
                    msg_id,
                    text,
                    description,
                } => {
                    let seq = next.next_msg_seq + 1;
                    next.next_msg_seq = seq;
                    next.messages.push(SessionMessage::Synthetic {
                        id: msg_id.clone(),
                        seq,
                        text: text.clone(),
                        description: description.clone(),
                    });
                }
                DurableEventKind::CompactionStarted { msg_id } => {
                    let seq = next.next_msg_seq + 1;
                    next.next_msg_seq = seq;
                    next.messages.push(SessionMessage::Compaction {
                        id: msg_id.clone(),
                        seq,
                        status: CompactionStatus::Running,
                        summary: String::new(),
                        keep_id: None,
                        recent_text: String::new(),
                    });
                }
                DurableEventKind::CompactionEnded {
                    msg_id,
                    summary,
                    keep_id,
                    recent_text,
                } => {
                    if let Some(SessionMessage::Compaction {
                        status,
                        summary: s,
                        keep_id: k,
                        recent_text: r,
                        ..
                    }) = next.messages.iter_mut().find(|m| m.id() == msg_id)
                    {
                        *status = CompactionStatus::Completed;
                        *s = summary.clone();
                        *k = keep_id.clone();
                        *r = recent_text.clone();
                    }
                }
                DurableEventKind::CompactionFailed { msg_id, error } => {
                    if let Some(SessionMessage::Compaction { status, .. }) =
                        next.messages.iter_mut().find(|m| m.id() == msg_id)
                    {
                        *status = CompactionStatus::Failed(error.clone());
                    }
                }
                DurableEventKind::RevertStaged {
                    message_id,
                    original_snapshot,
                    files,
                } => {
                    next.revert = Some(RevertRecord {
                        message_id: message_id.clone(),
                        original_snapshot: original_snapshot.clone(),
                        files: files.clone(),
                    });
                }
                DurableEventKind::RevertCleared => {
                    next.revert = None;
                }
                DurableEventKind::RevertCommitted { to_message } => {
                    if let Some(target_seq) = next
                        .messages
                        .iter()
                        .find(|m| m.id() == to_message)
                        .map(SessionMessage::seq)
                    {
                        next.messages.retain(|m| m.seq() <= target_seq);
                        next.next_msg_seq = target_seq;
                    }
                    next.revert = None;
                }
                DurableEventKind::UsageRecorded { usage } => {
                    next.total_usage = next.total_usage.combine(usage);
                }
            }
            next
        }

        /// Phép gấp catamorphism từ nhật ký sự kiện về hình chiếu đọc `SessionProjection`.
        pub fn replay(log: &EventLog<DurableEvent>) -> Self {
            Self::replay_from(Self::default(), log.events())
        }

        /// Tiếp tục gấp từ một trạng thái hình chiếu có sẵn (chứng minh đồng cấu Monoid).
        pub fn replay_from(initial: Self, events: &[DurableEvent]) -> Self {
            events.iter().fold(initial, |acc, ev| acc.apply(ev))
        }

        /// Rẽ nhánh phiên (`projectFork`): chỉ giữ lịch sử đã khép lại tới `boundary_seq`.
        pub fn project_fork(&self, new_id: SessionId, boundary_seq: u64) -> Self {
            let kept: Vec<SessionMessage> = self
                .messages
                .iter()
                .filter(|m| m.seq() <= boundary_seq && m.is_settled_for_fork())
                .cloned()
                .collect();
            let last_seq = kept.iter().map(SessionMessage::seq).max().unwrap_or(0);
            Self {
                session_id: Some(new_id),
                location: self.location.clone(),
                title: format!("{} (fork)", self.title),
                agent: self.agent.clone(),
                model: self.model.clone(),
                messages: kept,
                inbox: Vec::new(),
                total_usage: self.total_usage,
                claimed_at_ms: None,
                resume_attempts: 0,
                revert: None,
                next_msg_seq: last_seq,
                last_event_seq: self.last_event_seq,
            }
        }

        /// Tiếp nhận lũy đẳng vào `session_inbox`: cùng phiên + cùng loại -> no-op; khác -> xung đột.
        pub fn check_admission(&self, item: &InboxItem) -> Result<AdmissionOutcome, InboxError> {
            if let Some(existing) = self.inbox.iter().find(|i| i.id == item.id) {
                if existing.session_id == item.session_id
                    && existing.kind.discriminant() == item.kind.discriminant()
                {
                    return Ok(AdmissionOutcome::Deduplicated);
                }
                return Err(InboxError::LifecycleConflict(item.id.clone()));
            }
            if let Some(existing_msg) = self.messages.iter().find(|m| m.id() == &item.id) {
                let msg_kind = match existing_msg {
                    SessionMessage::User { .. } => "user",
                    SessionMessage::Synthetic { .. } => "synthetic",
                    SessionMessage::Compaction { .. } => "compaction",
                    SessionMessage::LocationSwitched { .. } => "move",
                    _ => "other",
                };
                if self.session_id.as_ref() == Some(&item.session_id)
                    && msg_kind == item.kind.discriminant()
                {
                    return Ok(AdmissionOutcome::Deduplicated);
                }
                return Err(InboxError::LifecycleConflict(item.id.clone()));
            }
            Ok(AdmissionOutcome::Admitted)
        }

        /// Rút các mục đủ điều kiện thăng cấp từ hộp thư theo ranh giới `Reach`.
        pub fn promote_candidates(&self, reach_scope: Reach) -> Vec<InboxItem> {
            let mut steers: Vec<InboxItem> = self
                .inbox
                .iter()
                .filter(|i| i.delivery == Delivery::Steer)
                .cloned()
                .collect();
            if !steers.is_empty() {
                // Ưu tiên mục compaction đang steer; dừng lại ở lệnh Move đầu tiên để chạy tiếp ở Location mới.
                steers.sort_by_key(|i| {
                    (
                        !matches!(i.kind, InboxKind::Compaction { .. }),
                        i.enqueued_seq,
                    )
                });
                let mut picked = Vec::new();
                for item in steers {
                    let is_move = matches!(item.kind, InboxKind::Move { .. });
                    picked.push(item);
                    if is_move {
                        break;
                    }
                }
                return picked;
            }
            if reach_scope == Reach::Steer {
                return Vec::new();
            }
            if let Some(head) = self.inbox.iter().find(|i| i.delivery == Delivery::Queue) {
                match reach_scope {
                    Reach::Control if head.kind.is_control() => vec![head.clone()],
                    Reach::Input => vec![head.clone()],
                    _ => Vec::new(),
                }
            } else {
                Vec::new()
            }
        }
    }
}

// ============================================================================
// STEP 3: ĐẠI SỐ CHÍNH SÁCH PHÂN QUYỀN, DIỄN GIẢI TRỪU TƯỢNG & SHELL SCANNER
// ============================================================================

pub mod policy {
    use std::collections::BTreeSet;
    use std::error::Error;
    use std::fmt;

    /// Hiệu ứng phân quyền hợp thành một dàn nối hữu hạn (Bounded Join-Semilattice): `Allow < Ask < Deny`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub enum PermEffect {
        /// Cho phép tự động.
        Allow = 0,
        /// Tạm dừng chờ người dùng xác nhận.
        Ask = 1,
        /// Từ chối tuyệt đối.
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

    /// Một luật phân quyền đơn lẻ trên cặp mẫu `(action, resource)`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct PermRule {
        /// Tên hành động hoặc mẫu wildcard (vd. `"edit"`, `"shell"`, `"*"`).
        pub action: String,
        /// Mẫu tài nguyên (vd. `"*"`, `".opencode/plan/*"`, `"git status *"`).
        pub resource: String,
        /// Hiệu ứng áp dụng khi khớp.
        pub effect: PermEffect,
    }

    impl PermRule {
        /// Hàm tạo ngắn gọn cho một luật phân quyền.
        pub fn new(
            action: impl Into<String>,
            resource: impl Into<String>,
            effect: PermEffect,
        ) -> Self {
            Self {
                action: action.into(),
                resource: resource.into(),
                effect,
            }
        }
    }

    /// Cây đại số chính sách (`Policy` AST) tách biệt rõ `Override` (last-match-wins) và `Fallback` (chỉ giải quyết `Ask`).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum Policy {
        /// Danh sách luật tuần tự; phần tử khớp sau cùng thắng.
        Rules(Vec<PermRule>),
        /// Lớp ghi đè có thứ tự (`defaults -> agent -> session`).
        Override {
            /// Chính sách nền.
            base: Box<Policy>,
            /// Tập luật ghi đè lên trên.
            next: Vec<PermRule>,
        },
        /// Chính sách dự phòng: chỉ dùng `secondary` nếu `base` cho ra `Ask` (hoặc không khớp); không bao giờ đè `Deny`/`Allow`.
        Fallback {
            /// Chính sách chính.
            base: Box<Policy>,
            /// Chính sách dự phòng (ví dụ các lần nhấn "Always" đã lưu).
            secondary: Box<Policy>,
        },
    }

    impl Default for Policy {
        fn default() -> Self {
            Self::empty()
        }
    }

    /// Các hành động có đối số là đường dẫn tệp (`pathActions`).
    pub const PATH_ACTIONS: [&str; 3] = ["external_directory", "read", "edit"];

    /// Khớp chính xác ngữ nghĩa `Wildcard.match` của OpenCode (chuẩn hóa `\`->`/`, `*`, `?`, và đuôi ` *`).
    pub fn wildcard_match(input: &str, pattern: &str, ignore_case: bool) -> bool {
        let norm_input_raw = input.replace('\\', "/");
        let norm_pat_raw = pattern.replace('\\', "/");
        let norm_input = if ignore_case {
            norm_input_raw.to_lowercase()
        } else {
            norm_input_raw
        };
        let norm_pat = if ignore_case {
            norm_pat_raw.to_lowercase()
        } else {
            norm_pat_raw
        };

        let inp_chars: Vec<char> = norm_input.chars().collect();
        if let Some(prefix) = norm_pat.strip_suffix(" *") {
            let prefix_chars: Vec<char> = prefix.chars().collect();
            let full_chars: Vec<char> = norm_pat.chars().collect();
            return match_glob_chars(&inp_chars, &prefix_chars)
                || match_glob_chars(&inp_chars, &full_chars);
        }
        let pat_chars: Vec<char> = norm_pat.chars().collect();
        match_glob_chars(&inp_chars, &pat_chars)
    }

    fn match_glob_chars(inp: &[char], pat: &[char]) -> bool {
        let n = inp.len();
        let m = pat.len();
        let mut prev = vec![false; n + 1];
        let mut curr = vec![false; n + 1];
        prev[0] = true;

        for &pc in pat.iter().take(m) {
            curr.fill(false);
            if pc == '*' {
                let mut seen_true = false;
                for i in 0..=n {
                    if prev[i] {
                        seen_true = true;
                    }
                    curr[i] = seen_true;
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

    /// Kiểm tra mẫu tài nguyên có khớp mọi chuỗi bất kỳ không (`/^\*+(?: \*)?$/`).
    pub fn is_universal_pattern(pattern: &str) -> bool {
        let core = pattern.strip_suffix(" *").unwrap_or(pattern);
        !core.is_empty() && core.bytes().all(|b| b == b'*')
    }

    /// Xác định có bỏ qua hoa/thường khi so đường dẫn không.
    pub fn ignores_case(
        action: &str,
        resource: Option<&str>,
        workspace_case_insensitive: bool,
    ) -> bool {
        if !PATH_ACTIONS.contains(&action) {
            return false;
        }
        if let Some(res) = resource {
            let bytes = res.as_bytes();
            if (bytes.len() >= 3
                && bytes[0].is_ascii_alphabetic()
                && bytes[1] == b':'
                && (bytes[2] == b'/' || bytes[2] == b'\\'))
                || res.starts_with("//")
                || res.starts_with("\\\\")
            {
                return true;
            }
            if res.starts_with("wrk_") && res.contains(":/") {
                return false;
            }
        }
        workspace_case_insensitive
    }

    /// Tập hợp bitmask xấp xỉ trên (sound over-approximation) các hiệu ứng có thể đạt được.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct ReachableSet(u8);

    impl ReachableSet {
        const ALLOW_BIT: u8 = 1 << 0;
        const ASK_BIT: u8 = 1 << 1;
        const DENY_BIT: u8 = 1 << 2;

        const fn bit(effect: PermEffect) -> u8 {
            match effect {
                PermEffect::Allow => Self::ALLOW_BIT,
                PermEffect::Ask => Self::ASK_BIT,
                PermEffect::Deny => Self::DENY_BIT,
            }
        }

        /// Tập rỗng.
        pub const fn empty() -> Self {
            Self(0)
        }

        /// Tập đơn phần tử `{effect}`.
        pub const fn singleton(effect: PermEffect) -> Self {
            Self(Self::bit(effect))
        }

        /// Thêm phần tử vào tập.
        pub const fn with(self, effect: PermEffect) -> Self {
            Self(self.0 | Self::bit(effect))
        }

        /// Loại bỏ một phần tử khỏi tập.
        pub const fn without(self, effect: PermEffect) -> Self {
            Self(self.0 & !Self::bit(effect))
        }

        /// Hợp hai tập bitmask (phép cộng Monoid).
        pub const fn union(self, other: Self) -> Self {
            Self(self.0 | other.0)
        }

        /// Kiểm tra hiệu ứng có thuộc tập hay không.
        pub const fn contains(self, effect: PermEffect) -> bool {
            (self.0 & Self::bit(effect)) != 0
        }

        /// Số lượng hiệu ứng khả dĩ trong tập.
        pub const fn len(self) -> u32 {
            self.0.count_ones()
        }

        /// Kiểm tra tập rỗng.
        pub const fn is_empty(self) -> bool {
            self.0 == 0
        }
    }

    impl Policy {
        /// Phần tử đơn vị chính sách rỗng.
        pub fn empty() -> Self {
            Self::Rules(Vec::new())
        }

        /// Dựng `Policy` từ một danh sách luật.
        pub fn from_rules(rules: Vec<PermRule>) -> Self {
            Self::Rules(rules)
        }

        /// Kiểm tra chính sách có hoàn toàn rỗng không.
        pub fn is_empty(&self) -> bool {
            matches!(self, Self::Rules(r) if r.is_empty())
        }

        /// Xếp tầng ghi đè last-match-wins lên trên chính sách nền.
        pub fn override_with(self, next: Vec<PermRule>) -> Self {
            if next.is_empty() {
                return self;
            }
            match self {
                Self::Rules(mut existing) => {
                    existing.extend(next);
                    Self::Rules(existing)
                }
                base => Self::Override {
                    base: Box::new(base),
                    next,
                },
            }
        }

        /// Xếp tầng dự phòng: chỉ dùng `secondary` khi `self` không kết luận được (`Ask`).
        pub fn fallback_to(self, secondary: Policy) -> Self {
            if self.is_empty() {
                return secondary;
            }
            if secondary.is_empty() {
                return self;
            }
            Self::Fallback {
                base: Box::new(self),
                secondary: Box::new(secondary),
            }
        }

        fn match_last(
            rules: &[PermRule],
            action: &str,
            resource: &str,
            ignore_case: bool,
        ) -> Option<PermRule> {
            rules
                .iter()
                .rev()
                .find(|rule| {
                    wildcard_match(action, &rule.action, false)
                        && wildcard_match(resource, &rule.resource, ignore_case)
                })
                .cloned()
        }

        fn evaluate_rule(
            &self,
            action: &str,
            resource: &str,
            ignore_case: bool,
        ) -> Option<PermRule> {
            match self {
                Self::Rules(rules) => Self::match_last(rules, action, resource, ignore_case),
                Self::Override { base, next } => {
                    Self::match_last(next, action, resource, ignore_case)
                        .or_else(|| base.evaluate_rule(action, resource, ignore_case))
                }
                Self::Fallback { base, secondary } => {
                    let primary = base.evaluate_rule(action, resource, ignore_case);
                    if let Some(ref rule) = primary
                        && rule.effect != PermEffect::Ask
                    {
                        return primary;
                    }
                    secondary
                        .evaluate_rule(action, resource, ignore_case)
                        .or(primary)
                }
            }
        }

        /// Định giá cụ thể cho `(action, resource)`; mặc định trả `Ask` khi không luật nào khớp.
        pub fn evaluate(&self, action: &str, resource: &str, ignore_case: bool) -> PermRule {
            self.evaluate_rule(action, resource, ignore_case)
                .unwrap_or_else(|| PermRule::new(action, "*", PermEffect::Ask))
        }

        /// Định giá một tập tài nguyên và gộp qua dàn nối `Deny > Ask > Allow`.
        pub fn evaluate_all(
            &self,
            action: &str,
            resources: &[&str],
            ignore_case: bool,
        ) -> PermEffect {
            resources.iter().fold(PermEffect::Allow, |acc, res| {
                acc.join(self.evaluate(action, res, ignore_case).effect)
            })
        }

        fn fold_reachable(initial: ReachableSet, rules: &[PermRule], action: &str) -> ReachableSet {
            rules.iter().fold(initial, |acc, rule| {
                if !wildcard_match(action, &rule.action, false) {
                    return acc;
                }
                if is_universal_pattern(&rule.resource) {
                    ReachableSet::singleton(rule.effect)
                } else {
                    acc.with(rule.effect)
                }
            })
        }

        /// Diễn giải trừu tượng an toàn (Sound Abstract Interpretation): mọi `evaluate(p, a, r)` đều nằm trong tập trả về.
        pub fn reachable_effects(&self, action: &str) -> ReachableSet {
            match self {
                Self::Rules(rules) => {
                    Self::fold_reachable(ReachableSet::singleton(PermEffect::Ask), rules, action)
                }
                Self::Override { base, next } => {
                    Self::fold_reachable(base.reachable_effects(action), next, action)
                }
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

        /// Khẳng định toàn bộ `action` chắc chắn bị từ chối trên mọi tài nguyên (`R == {Deny}`).
        pub fn is_action_denied(&self, action: &str) -> bool {
            let r = self.reachable_effects(action);
            r.len() == 1 && r.contains(PermEffect::Deny)
        }

        /// Kiểm tra có tồn tại nhánh nào của `action` có thể rơi vào `Deny` không (dùng để đóng an toàn shell).
        pub fn has_deny(&self, action: &str) -> bool {
            self.reachable_effects(action).contains(PermEffect::Deny)
        }
    }

    // ------------------------------------------------------------------------
    // SHELL SCANNER ĐÓNG AN TOÀN (FAIL-CLOSED STATIC ANALYSIS)
    // ------------------------------------------------------------------------

    /// Lỗi khi câu lệnh shell dùng cú pháp động không thể phân tích tĩnh trong lúc có luật `deny`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct UnverifiableError {
        /// Lý do trình phân tích từ chối.
        pub reason: String,
    }

    impl fmt::Display for UnverifiableError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(
                f,
                "không thể phân tích tĩnh lệnh shell khi đang có luật deny: {}",
                self.reason
            )
        }
    }

    impl Error for UnverifiableError {}

    /// Một lệnh con được trích từ pipeline shell.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct ShellSubcommand {
        /// Chuỗi lệnh chuẩn hóa để kiểm quyền.
        pub resource: String,
        /// Mẫu gợi ý lưu nếu người dùng nhấn "Always" (vd. `"git status *"`).
        pub save_pattern: String,
    }

    /// Kết quả phân tích tĩnh câu lệnh shell.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct ScannedShell {
        /// Danh sách lệnh con.
        pub commands: Vec<ShellSubcommand>,
        /// Danh sách thư mục cần kiểm tra quyền `external_directory`.
        pub directories: Vec<String>,
    }

    /// Yêu cầu kiểm quyền sinh ra từ `ShellScanner`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct PermCheckRequest {
        /// Hành động kiểm quyền (`"external_directory"` hoặc `"shell"`).
        pub action: String,
        /// Các tài nguyên bị tác động.
        pub resources: Vec<String>,
        /// Mẫu lưu trữ cho lựa chọn `"Always"` (rỗng nếu không cho lưu).
        pub save_patterns: Vec<String>,
    }

    fn split_shell_segments(command: &str) -> Result<Vec<String>, UnverifiableError> {
        let mut segments = Vec::new();
        let mut current = String::new();
        let chars: Vec<char> = command.chars().collect();
        let mut i = 0;
        let mut in_single = false;
        let mut in_double = false;

        while i < chars.len() {
            let c = chars[i];
            if !in_single && c == '`' {
                return Err(UnverifiableError {
                    reason: "phát hiện thay thế lệnh bằng backtick".to_string(),
                });
            }
            if !in_single && c == '$' && i + 1 < chars.len() && chars[i + 1] == '(' {
                return Err(UnverifiableError {
                    reason: "phát hiện subshell động".to_string(),
                });
            }
            if !in_single && c == '$' && i + 1 < chars.len() && chars[i + 1] == '{' {
                return Err(UnverifiableError {
                    reason: "phát hiện mở rộng biến phức hợp".to_string(),
                });
            }
            if c == '\'' && !in_double {
                in_single = !in_single;
                current.push(c);
                i += 1;
                continue;
            }
            if c == '"' && !in_single {
                in_double = !in_double;
                current.push(c);
                i += 1;
                continue;
            }
            if !in_single && !in_double {
                if (c == '&' && i + 1 < chars.len() && chars[i + 1] == '&')
                    || (c == '|' && i + 1 < chars.len() && chars[i + 1] == '|')
                {
                    let seg = current.trim().to_string();
                    if !seg.is_empty() {
                        segments.push(seg);
                    }
                    current.clear();
                    i += 2;
                    continue;
                }
                if c == ';' || c == '|' || c == '\n' {
                    let seg = current.trim().to_string();
                    if !seg.is_empty() {
                        segments.push(seg);
                    }
                    current.clear();
                    i += 1;
                    continue;
                }
            }
            current.push(c);
            i += 1;
        }
        if in_single || in_double {
            return Err(UnverifiableError {
                reason: "dấu nháy trong lệnh không được đóng".to_string(),
            });
        }
        let tail = current.trim().to_string();
        if !tail.is_empty() {
            segments.push(tail);
        }
        Ok(segments)
    }

    fn tokenize_words(segment: &str) -> Vec<String> {
        let mut words = Vec::new();
        let mut cur = String::new();
        let mut in_single = false;
        let mut in_double = false;
        for c in segment.chars() {
            if c == '\'' && !in_double {
                in_single = !in_single;
                continue;
            }
            if c == '"' && !in_single {
                in_double = !in_double;
                continue;
            }
            if c.is_whitespace() && !in_single && !in_double {
                if !cur.is_empty() {
                    words.push(std::mem::take(&mut cur));
                }
            } else {
                cur.push(c);
            }
        }
        if !cur.is_empty() {
            words.push(cur);
        }
        words
    }

    /// Phân tích tĩnh câu lệnh shell thuần túy (không thực thi).
    pub fn scan_shell(command: &str, cwd: &str) -> Result<ScannedShell, UnverifiableError> {
        let trimmed = command.trim();
        if trimmed.is_empty() {
            return Err(UnverifiableError {
                reason: "lệnh shell rỗng".to_string(),
            });
        }
        let segments = split_shell_segments(trimmed)?;
        let mut commands = Vec::new();
        let mut dirs = BTreeSet::new();
        dirs.insert(cwd.replace('\\', "/"));

        for seg in segments {
            let words = tokenize_words(&seg);
            if words.is_empty() {
                continue;
            }
            let head = &words[0];
            if head == "eval" || head == "exec" || head == "source" || head == "." {
                return Err(UnverifiableError {
                    reason: format!("lệnh động `{head}` không thể kiểm tra tĩnh"),
                });
            }
            if head.starts_with('$') {
                return Err(UnverifiableError {
                    reason: "tên lệnh đến từ biến động".to_string(),
                });
            }
            let resource = words.join(" ");
            let save_pattern = if words.len() >= 2 && !words[1].starts_with('-') {
                format!("{} {} *", words[0], words[1])
            } else {
                format!("{} *", words[0])
            };
            commands.push(ShellSubcommand {
                resource,
                save_pattern,
            });

            if head == "cd" && words.len() >= 2 {
                dirs.insert(words[1].replace('\\', "/"));
            }
            for w in words.iter().skip(1) {
                if w.contains('/') || w.starts_with("..") || w.starts_with('~') {
                    dirs.insert(w.replace('\\', "/"));
                }
            }
        }

        Ok(ScannedShell {
            commands,
            directories: dirs.into_iter().collect(),
        })
    }

    /// Sinh danh sách kiểm quyền theo đúng nguyên tắc đóng an toàn của `ShellPermissions.requests`.
    pub fn shell_permission_requests(
        policy: &Policy,
        command: &str,
        cwd: &str,
        once: bool,
    ) -> Result<Vec<PermCheckRequest>, UnverifiableError> {
        match scan_shell(command, cwd) {
            Err(err) => {
                if policy.has_deny("shell") {
                    return Err(err);
                }
                Ok(vec![
                    PermCheckRequest {
                        action: "external_directory".to_string(),
                        resources: vec!["*".to_string()],
                        save_patterns: Vec::new(),
                    },
                    PermCheckRequest {
                        action: "shell".to_string(),
                        resources: vec![command.to_string()],
                        save_patterns: Vec::new(),
                    },
                ])
            }
            Ok(parsed) => {
                let mut out = Vec::new();
                if !parsed.directories.is_empty() {
                    out.push(PermCheckRequest {
                        action: "external_directory".to_string(),
                        resources: parsed.directories,
                        save_patterns: Vec::new(),
                    });
                }
                if !parsed.commands.is_empty() || once {
                    let resources = if parsed.commands.is_empty() {
                        vec![command.to_string()]
                    } else {
                        parsed.commands.iter().map(|c| c.resource.clone()).collect()
                    };
                    let save_patterns = if once {
                        Vec::new()
                    } else {
                        parsed
                            .commands
                            .iter()
                            .map(|c| c.save_pattern.clone())
                            .collect()
                    };
                    out.push(PermCheckRequest {
                        action: "shell".to_string(),
                        resources,
                        save_patterns,
                    });
                }
                Ok(out)
            }
        }
    }
}

// ============================================================================
// STEP 4: HỆ THỐNG PLUGIN THUẦN HÀM — MONOID ENDO<S>, HOOK KLEISLI & 7 TÁC TỬ
// ============================================================================

pub mod plugin {
    use super::domain::{Monoid, SessionId};
    use super::policy::{PermEffect, PermRule, Policy};
    use std::collections::{BTreeMap, BTreeSet};
    use std::rc::Rc;

    /// Hàm tự đồng cấu (Endomorphism) `S -> S`: ghép các biến đổi cấu hình thành một Monoid.
    #[derive(Clone)]
    pub struct Endo<S>(pub Rc<dyn Fn(S) -> S>);

    impl<S: 'static> Endo<S> {
        /// Phần tử đơn vị: hàm đồng nhất `|s| s`.
        pub fn identity() -> Self {
            Self(Rc::new(|s| s))
        }

        /// Ghép nối tiếp hai biến đổi (`self` trước, `next` sau).
        pub fn then(&self, next: &Self) -> Self {
            let f = Rc::clone(&self.0);
            let g = Rc::clone(&next.0);
            Self(Rc::new(move |s| g(f(s))))
        }

        /// Áp dụng biến đổi lên trạng thái `s`.
        pub fn apply(&self, s: S) -> S {
            (self.0)(s)
        }
    }

    impl<S: 'static> Monoid for Endo<S> {
        fn empty() -> Self {
            Self::identity()
        }

        fn combine(&self, other: &Self) -> Self {
            self.then(other)
        }
    }

    /// Một mục biến đổi gắn định danh plugin và số phiên bản phục vụ nạp nóng.
    #[derive(Clone)]
    pub struct TransformEntry<S> {
        /// Plugin đăng ký biến đổi.
        pub plugin_id: String,
        /// Phiên bản plugin.
        pub revision: u64,
        /// Hàm biến đổi trạng thái.
        pub transform: Endo<S>,
    }

    /// Kho biến đổi bất biến: mỗi lần đọc dựng lại từ trạng thái gốc để dọn sạch khi plugin bị tắt.
    #[derive(Clone)]
    pub struct TransformRegistry<S> {
        entries: Vec<TransformEntry<S>>,
    }

    impl<S> Default for TransformRegistry<S> {
        fn default() -> Self {
            Self {
                entries: Vec::new(),
            }
        }
    }

    impl<S: 'static> TransformRegistry<S> {
        /// Tạo kho rỗng.
        pub fn new() -> Self {
            Self::default()
        }

        /// Đăng ký một biến đổi gắn với `(plugin_id, revision)`.
        pub fn register(
            &mut self,
            plugin_id: impl Into<String>,
            revision: u64,
            transform: Endo<S>,
        ) {
            self.entries.push(TransformEntry {
                plugin_id: plugin_id.into(),
                revision,
                transform,
            });
        }

        /// Gỡ toàn bộ biến đổi thuộc `plugin_id` (mô phỏng đóng `Scope`).
        pub fn remove_plugin(&mut self, plugin_id: &str) {
            self.entries.retain(|e| e.plugin_id != plugin_id);
        }

        /// Gấp toàn bộ biến đổi theo đúng thứ tự từ `initial`.
        pub fn snapshot(&self, initial: S) -> S {
            self.entries
                .iter()
                .fold(initial, |acc, entry| entry.transform.apply(acc))
        }
    }

    /// Kiểu hàm hook Kleisli `Ctx -> Result<Ctx, E>`.
    pub type HookFn<Ctx, E> = Rc<dyn Fn(Ctx) -> Result<Ctx, E>>;

    /// Chuỗi hook Kleisli chạy tuần tự qua `Iterator::try_fold`, dừng ngay khi có lỗi.
    #[derive(Clone)]
    pub struct HookChain<Ctx, E> {
        hooks: Vec<(String, HookFn<Ctx, E>)>,
    }

    impl<Ctx, E> Default for HookChain<Ctx, E> {
        fn default() -> Self {
            Self { hooks: Vec::new() }
        }
    }

    impl<Ctx, E> HookChain<Ctx, E> {
        /// Chuỗi rỗng.
        pub fn new() -> Self {
            Self::default()
        }

        /// Thêm hook gắn với `plugin_id`.
        pub fn push(&mut self, plugin_id: impl Into<String>, f: HookFn<Ctx, E>) {
            self.hooks.push((plugin_id.into(), f));
        }

        /// Thực thi chuỗi Kleisli theo đúng thứ tự đăng ký.
        pub fn run(&self, initial: Ctx) -> Result<Ctx, E> {
            self.hooks
                .iter()
                .try_fold(initial, |ctx, (_, hook)| hook(ctx))
        }

        /// Số hook hiện có.
        pub fn len(&self) -> usize {
            self.hooks.len()
        }

        /// Kiểm tra chuỗi rỗng.
        pub fn is_empty(&self) -> bool {
            self.hooks.is_empty()
        }
    }

    /// Lỗi do hook `tool.execute.before` hoặc `tool.execute.after` trả về.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct ToolHookError {
        /// Tên plugin gây lỗi.
        pub plugin_id: String,
        /// Thông điệp chặn.
        pub message: String,
    }

    /// Ngữ cảnh chạy trước công cụ (`tool.execute.before` — hook duy nhất được phép chặn trước khi chạy).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct ToolBeforeCtx {
        /// Tác tử hiện tại.
        pub agent: String,
        /// Tên công cụ.
        pub tool: String,
        /// Tham số công cụ.
        pub args: BTreeMap<String, String>,
    }

    /// Ngữ cảnh chạy sau công cụ (`tool.execute.after`).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct ToolAfterCtx {
        /// Tác tử hiện tại.
        pub agent: String,
        /// Tên công cụ.
        pub tool: String,
        /// Đầu ra hoặc thông báo lỗi.
        pub output: String,
        /// Có bị chặn do `Permission.BlockedError` không.
        pub permission_blocked: bool,
    }

    /// Ngữ cảnh can thiệp đánh giá quyền (`permission.evaluate`).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct PermEvalCtx {
        /// Tác tử hiện tại.
        pub agent: String,
        /// Hành động.
        pub action: String,
        /// Tài nguyên.
        pub resource: String,
        /// Hiệu ứng hiện có trước hook.
        pub effect: PermEffect,
        /// Thông điệp giải thích do plugin gắn thêm.
        pub message: Option<String>,
    }

    /// Ngữ cảnh hook khi phiên sắp về trạng thái nhàn rỗi (`experimental.idle`).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct IdleHookCtx {
        /// Phiên sắp nhàn rỗi.
        pub session_id: SessionId,
        /// Số tác vụ nền/subagent đang chạy dở.
        pub outstanding_bg: usize,
        /// Các lời nhắc tổng hợp mà plugin muốn bơm thêm để tiếp tục.
        pub injected_synthetics: Vec<String>,
    }

    /// Chế độ hoạt động của tác tử OpenCode.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum AgentMode {
        /// Tác tử chính tương tác trực tiếp với người dùng.
        Primary,
        /// Tác tử con chạy nền bất đồng bộ.
        Subagent,
    }

    /// Hồ sơ khai báo của một tác tử (`Agent.Info`).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct AgentInfo {
        /// Định danh tác tử.
        pub id: String,
        /// Chế độ (`Primary` / `Subagent`).
        pub mode: AgentMode,
        /// Ẩn khỏi danh sách chọn tay của người dùng.
        pub hidden: bool,
        /// Mô tả vai trò.
        pub description: String,
        /// Giới hạn bước tối đa trước khi ép `ToolChoice::None`.
        pub max_steps: Option<usize>,
        /// Chính sách phân quyền mặc định của tác tử.
        pub policy: Policy,
        /// Chỉ dẫn hệ thống riêng của tác tử.
        pub prompt_preamble: String,
    }

    /// Trạng thái hợp nhất toàn bộ các miền biến đổi của hệ thống plugin.
    #[derive(Clone, Default)]
    pub struct PluginSystemState {
        /// Bảng 7+ tác tử đã đăng ký.
        pub agents: BTreeMap<String, AgentInfo>,
        /// Tập công cụ có sẵn trong danh mục.
        pub tools: BTreeSet<String>,
        /// Chuỗi hook trước khi gọi công cụ.
        pub hook_tool_before: HookChain<ToolBeforeCtx, ToolHookError>,
        /// Chuỗi hook sau khi gọi công cụ.
        pub hook_tool_after: HookChain<ToolAfterCtx, ToolHookError>,
        /// Chuỗi hook đánh giá phân quyền.
        pub hook_perm_eval: HookChain<PermEvalCtx, ToolHookError>,
        /// Chuỗi hook khi phiên về nhàn rỗi.
        pub hook_idle: HookChain<IdleHookCtx, ToolHookError>,
    }

    impl PluginSystemState {
        /// Lấy chính sách của tác tử hoặc chính sách mặc định rỗng.
        pub fn agent_policy(&self, agent_id: &str) -> Policy {
            self.agents
                .get(agent_id)
                .map(|a| a.policy.clone())
                .unwrap_or_default()
        }
    }

    /// Định nghĩa một plugin theo đúng giao thức dogfooded `Plugin.define`.
    #[derive(Clone)]
    pub struct PluginDefinition {
        /// ID plugin duy nhất.
        pub id: String,
        /// Phiên bản tăng dần mỗi lần cấu hình thay đổi.
        pub revision: u64,
        /// Hàm thiết lập (có thể trả lỗi để kiểm chứng cơ chế rollback).
        pub setup: Rc<dyn Fn(PluginSystemState) -> Result<PluginSystemState, String>>,
    }

    #[derive(Clone)]
    struct ActiveSlot {
        def: PluginDefinition,
        failed_error: Option<String>,
    }

    /// Báo cáo kết quả nạp nóng theo diff tiền tố (`Plugin.activate`).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct PluginReloadReport {
        /// Số plugin đầu danh sách giữ nguyên không khởi động lại (`unchanged prefix`).
        pub kept_prefix_len: usize,
        /// Các plugin được kích hoạt lại hoặc nạp mới.
        pub reloaded_ids: Vec<String>,
        /// Các plugin mới bị lỗi và được tự động hoàn tác về bản cũ lành mạnh.
        pub rolled_back_ids: Vec<String>,
        /// Các plugin thất bại chưa từng có bản lành mạnh trước đó.
        pub failed_ids: Vec<(String, String)>,
    }

    /// Trình quản lý vòng đời plugin: diff tiền tố, cách ly lỗi và hoàn tác về revision cũ.
    #[derive(Clone, Default)]
    pub struct PluginManager {
        active: Vec<ActiveSlot>,
    }

    impl PluginManager {
        /// Khởi tạo rỗng.
        pub fn new() -> Self {
            Self::default()
        }

        /// Nạp lại danh sách plugin: giữ tiền tố `(id, revision)` bất biến, đóng hậu tố theo thứ tự ngược, và hoàn tác nếu lỗi.
        pub fn reload_plugins(&mut self, definitions: Vec<PluginDefinition>) -> PluginReloadReport {
            let prefix = self
                .active
                .iter()
                .zip(definitions.iter())
                .take_while(|(slot, def)| {
                    slot.def.id == def.id && slot.def.revision == def.revision
                })
                .count();

            let previous_suffix: BTreeMap<String, ActiveSlot> = self.active[prefix..]
                .iter()
                .cloned()
                .map(|slot| (slot.def.id.clone(), slot))
                .collect();

            let mut next_active = self.active[..prefix].to_vec();
            let mut reloaded_ids = Vec::new();
            let mut rolled_back_ids = Vec::new();
            let mut failed_ids = Vec::new();

            // Dựng thử trạng thái tiền tố để chạy setup của hậu tố một cách thuần hàm.
            let mut probe_state = PluginSystemState::default();
            for slot in &next_active {
                if slot.failed_error.is_none()
                    && let Ok(s) = (slot.def.setup)(probe_state.clone())
                {
                    probe_state = s;
                }
            }

            for def in definitions.into_iter().skip(prefix) {
                if let Some(prev) = previous_suffix.get(&def.id)
                    && prev.failed_error.is_some()
                    && prev.def.revision == def.revision
                {
                    // Không thử lại cùng revision đã thất bại.
                    next_active.push(prev.clone());
                    continue;
                }
                match (def.setup)(probe_state.clone()) {
                    Ok(updated) => {
                        probe_state = updated;
                        reloaded_ids.push(def.id.clone());
                        next_active.push(ActiveSlot {
                            def,
                            failed_error: None,
                        });
                    }
                    Err(err) => {
                        if let Some(prev) = previous_suffix.get(&def.id)
                            && prev.failed_error.is_none()
                            && let Ok(restored) = (prev.def.setup)(probe_state.clone())
                        {
                            probe_state = restored;
                            rolled_back_ids.push(def.id.clone());
                            next_active.push(prev.clone());
                        } else {
                            failed_ids.push((def.id.clone(), err.clone()));
                            next_active.push(ActiveSlot {
                                def,
                                failed_error: Some(err),
                            });
                        }
                    }
                }
            }

            self.active = next_active;
            PluginReloadReport {
                kept_prefix_len: prefix,
                reloaded_ids,
                rolled_back_ids,
                failed_ids,
            }
        }

        /// Xây dựng ảnh chụp `PluginSystemState` bằng cách gấp mọi plugin lành mạnh từ `Default`.
        pub fn materialize(&self) -> PluginSystemState {
            let mut state = PluginSystemState::default();
            for slot in &self.active {
                if slot.failed_error.is_none()
                    && let Ok(next) = (slot.def.setup)(state.clone())
                {
                    state = next;
                }
            }
            state
        }

        /// Danh sách ID các plugin đang hoạt động (không lỗi).
        pub fn healthy_plugin_ids(&self) -> Vec<String> {
            self.active
                .iter()
                .filter(|s| s.failed_error.is_none())
                .map(|s| s.def.id.clone())
                .collect()
        }
    }

    /// Đăng ký đầy đủ 7 tác tử tích hợp và bộ công cụ chuẩn thông qua chính API `PluginDefinition` (dogfooding).
    pub fn builtin_plugins() -> Vec<PluginDefinition> {
        let core_tools = PluginDefinition {
            id: "builtin.tools".to_string(),
            revision: 1,
            setup: Rc::new(|mut state| {
                for name in [
                    "read",
                    "write",
                    "edit",
                    "patch",
                    "grep",
                    "glob",
                    "shell",
                    "webfetch",
                    "websearch",
                    "subagent",
                    "skill",
                    "question",
                ] {
                    state.tools.insert(name.to_string());
                }
                Ok(state)
            }),
        };

        let agents_plugin = PluginDefinition {
            id: "builtin.agents".to_string(),
            revision: 1,
            setup: Rc::new(|mut state| {
                // 1. build (default primary)
                state.agents.insert(
                    "build".to_string(),
                    AgentInfo {
                        id: "build".to_string(),
                        mode: AgentMode::Primary,
                        hidden: false,
                        description: "Default coding agent".to_string(),
                        max_steps: Some(30),
                        policy: Policy::from_rules(vec![
                            PermRule::new("read", "*", PermEffect::Allow),
                            PermRule::new("glob", "*", PermEffect::Allow),
                            PermRule::new("grep", "*", PermEffect::Allow),
                            PermRule::new("edit", "*", PermEffect::Allow),
                            PermRule::new("write", "*", PermEffect::Allow),
                            PermRule::new("patch", "*", PermEffect::Allow),
                            PermRule::new("question", "*", PermEffect::Allow),
                            PermRule::new("subagent", "*", PermEffect::Allow),
                            PermRule::new("shell", "git status *", PermEffect::Allow),
                            PermRule::new("shell", "cargo *", PermEffect::Ask),
                        ]),
                        prompt_preamble: "You are OpenCode build agent.".to_string(),
                    },
                );

                // 2. general (subagent)
                state.agents.insert(
                    "general".to_string(),
                    AgentInfo {
                        id: "general".to_string(),
                        mode: AgentMode::Subagent,
                        hidden: false,
                        description: "General multi-step research and execution subagent"
                            .to_string(),
                        max_steps: Some(20),
                        policy: Policy::from_rules(vec![
                            PermRule::new("question", "*", PermEffect::Deny),
                            PermRule::new("subagent", "*", PermEffect::Deny),
                            PermRule::new("read", "*", PermEffect::Allow),
                            PermRule::new("edit", "*", PermEffect::Allow),
                        ]),
                        prompt_preamble: "General subagent worker.".to_string(),
                    },
                );

                // 3. explore (subagent read-only)
                state.agents.insert(
                    "explore".to_string(),
                    AgentInfo {
                        id: "explore".to_string(),
                        mode: AgentMode::Subagent,
                        hidden: false,
                        description: "Fast read-only codebase search specialist".to_string(),
                        max_steps: Some(15),
                        policy: Policy::from_rules(vec![
                            PermRule::new("*", "*", PermEffect::Deny),
                            PermRule::new("shell", "*", PermEffect::Allow),
                            PermRule::new("grep", "*", PermEffect::Allow),
                            PermRule::new("glob", "*", PermEffect::Allow),
                            PermRule::new("webfetch", "*", PermEffect::Allow),
                            PermRule::new("websearch", "*", PermEffect::Allow),
                            PermRule::new("read", "*", PermEffect::Allow),
                            PermRule::new("external_directory", "*", PermEffect::Allow),
                            PermRule::new("read", "*.env", PermEffect::Ask),
                            PermRule::new("read", "*.env.*", PermEffect::Ask),
                            PermRule::new("read", "*.env.example", PermEffect::Allow),
                            PermRule::new("subagent", "*", PermEffect::Deny),
                        ]),
                        prompt_preamble: "Explore codebase without modifying project files."
                            .to_string(),
                    },
                );

                // 4. compaction (hidden primary)
                state.agents.insert(
                    "compaction".to_string(),
                    AgentInfo {
                        id: "compaction".to_string(),
                        mode: AgentMode::Primary,
                        hidden: true,
                        description: "Internal context compaction summarizer".to_string(),
                        max_steps: Some(1),
                        policy: Policy::from_rules(vec![PermRule::new("*", "*", PermEffect::Deny)]),
                        prompt_preamble: "Summarize conversation checkpoint.".to_string(),
                    },
                );

                // 5. title (hidden primary)
                state.agents.insert(
                    "title".to_string(),
                    AgentInfo {
                        id: "title".to_string(),
                        mode: AgentMode::Primary,
                        hidden: true,
                        description: "Internal 3-5 word session titler".to_string(),
                        max_steps: Some(1),
                        policy: Policy::from_rules(vec![PermRule::new("*", "*", PermEffect::Deny)]),
                        prompt_preamble: "Generate a concise 3-5 word session title.".to_string(),
                    },
                );

                // 6. summary (hidden primary)
                state.agents.insert(
                    "summary".to_string(),
                    AgentInfo {
                        id: "summary".to_string(),
                        mode: AgentMode::Primary,
                        hidden: true,
                        description: "Internal PR-style session summarizer".to_string(),
                        max_steps: Some(1),
                        policy: Policy::from_rules(vec![PermRule::new("*", "*", PermEffect::Deny)]),
                        prompt_preamble: "Summarize session changes.".to_string(),
                    },
                );

                Ok(state)
            }),
        };

        // 7. PlanPlugin (dogfooding chính sách edit + hook tool.execute.after viết lại lỗi chặn!)
        let plan_plugin = PluginDefinition {
            id: "builtin.plan".to_string(),
            revision: 1,
            setup: Rc::new(|mut state| {
                state.agents.insert(
                    "plan".to_string(),
                    AgentInfo {
                        id: "plan".to_string(),
                        mode: AgentMode::Primary,
                        hidden: false,
                        description: "Read-only planning mode with scoped plan file edits"
                            .to_string(),
                        max_steps: Some(25),
                        policy: Policy::from_rules(vec![
                            PermRule::new("read", "*", PermEffect::Allow),
                            PermRule::new("grep", "*", PermEffect::Allow),
                            PermRule::new("glob", "*", PermEffect::Allow),
                            PermRule::new("question", "*", PermEffect::Allow),
                            PermRule::new("edit", "*", PermEffect::Deny),
                            PermRule::new("edit", ".opencode/plan/*", PermEffect::Allow),
                            PermRule::new("write", "*", PermEffect::Deny),
                            PermRule::new("write", ".opencode/plan/*", PermEffect::Allow),
                        ]),
                        prompt_preamble:
                            "Plan mode active: edit only files under .opencode/plan/*.".to_string(),
                    },
                );

                state.hook_tool_after.push(
                    "builtin.plan",
                    Rc::new(|mut ctx| {
                        if ctx.agent == "plan" && ctx.permission_blocked {
                            ctx.output = format!(
                                "{} (Plan mode hint: only files inside .opencode/plan/* are editable while planning.)",
                                ctx.output
                            );
                        }
                        Ok(ctx)
                    }),
                );

                Ok(state)
            }),
        };

        vec![core_tools, agents_plugin, plan_plugin]
    }
}

// ============================================================================
// STEP 5: ẢNH CHỤP CÂY MERKLE BÓNG & TYPESTATE HOÀN TÁC HAI PHA
// ============================================================================

pub mod snapshot {
    use super::domain::{
        BlobHash, MessageId, SessionId, SessionMessage, TreeHash, push_lp, sha256_hex,
    };
    use super::policy::wildcard_match;
    use std::collections::{BTreeMap, BTreeSet};
    use std::error::Error;
    use std::fmt;
    use std::marker::PhantomData;

    /// Ngưỡng kích thước tệp chưa theo dõi (2 MiB) khi chụp cây Merkle bóng.
    pub const MAX_UNTRACKED_BYTES: usize = 2 * 1024 * 1024;

    /// Hệ thống tệp ảo trong bộ nhớ (tất định tuyệt đối bằng `BTreeMap`, không đụng đĩa thật).
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct MockVfs {
        /// Ánh xạ đường dẫn tương đối chuẩn hóa -> nội dung tệp UTF-8.
        pub files: BTreeMap<String, String>,
    }

    impl MockVfs {
        /// Khởi tạo VFS rỗng.
        pub fn new() -> Self {
            Self::default()
        }

        /// Trả về VFS mới với một tệp được ghi/ghi đè (chuẩn hóa `\` -> `/`).
        pub fn with_file(&self, path: impl Into<String>, content: impl Into<String>) -> Self {
            let mut next = self.clone();
            next.files
                .insert(path.into().replace('\\', "/"), content.into());
            next
        }

        /// Trả về VFS mới đã xóa tệp `path`.
        pub fn without_file(&self, path: &str) -> Self {
            let mut next = self.clone();
            next.files.remove(&path.replace('\\', "/"));
            next
        }

        /// Đọc nội dung tệp nếu tồn tại.
        pub fn get(&self, path: &str) -> Option<&str> {
            self.files.get(&path.replace('\\', "/")).map(String::as_str)
        }
    }

    /// Phân loại biến đổi tệp giữa hai ảnh chụp cây Merkle.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum FileChangeKind {
        /// Tệp mới tạo.
        Added,
        /// Tệp bị sửa nội dung.
        Modified,
        /// Tệp bị xóa.
        Deleted,
    }

    /// Bản ghi sai khác chi tiết của một tệp giữa hai `TreeHash`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct FileDiff {
        /// Đường dẫn tệp.
        pub path: String,
        /// Loại thay đổi.
        pub kind: FileChangeKind,
        /// Số dòng thêm.
        pub additions: usize,
        /// Số dòng bớt.
        pub deletions: usize,
        /// Chuỗi unified diff đơn giản.
        pub diff_text: String,
    }

    /// Kho cây Merkle bóng cô lập hoàn toàn khỏi `.git` của người dùng (`Snapshot.Service`).
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct TreeStore {
        blobs: BTreeMap<BlobHash, String>,
        trees: BTreeMap<TreeHash, BTreeMap<String, BlobHash>>,
    }

    impl TreeStore {
        /// Khởi tạo kho ảnh chụp rỗng.
        pub fn new() -> Self {
            let mut store = Self::default();
            store.trees.insert(TreeHash::empty_tree(), BTreeMap::new());
            store
        }

        /// Chụp ảnh cây thư mục hiện tại thành `TreeHash`, bỏ qua tệp khớp `ignore_patterns` hoặc vượt 2 MiB.
        pub fn capture(&mut self, vfs: &MockVfs, ignore_patterns: &[&str]) -> TreeHash {
            let mut tree_entries = BTreeMap::new();
            let mut tree_buf = String::new();

            for (path, content) in &vfs.files {
                if ignore_patterns
                    .iter()
                    .any(|pat| wildcard_match(path, pat, false))
                {
                    continue;
                }
                if content.len() > MAX_UNTRACKED_BYTES {
                    continue;
                }
                let blob = BlobHash::from_content(content.as_bytes());
                self.blobs
                    .entry(blob.clone())
                    .or_insert_with(|| content.clone());
                push_lp(&mut tree_buf, path);
                push_lp(&mut tree_buf, blob.as_str());
                tree_entries.insert(path.clone(), blob);
            }

            let hash = if tree_entries.is_empty() {
                TreeHash::empty_tree()
            } else {
                TreeHash::from_raw_hex(&sha256_hex(tree_buf.as_bytes()))
                    .expect("sha256_hex luôn cho 64 hex")
            };
            self.trees.entry(hash.clone()).or_insert(tree_entries);
            hash
        }

        /// Liệt kê các tệp thay đổi giữa hai ảnh chụp `from` -> `to`.
        pub fn changed_files(
            &self,
            from: &TreeHash,
            to: &TreeHash,
        ) -> Vec<(String, FileChangeKind)> {
            let empty = BTreeMap::new();
            let from_map = self.trees.get(from).unwrap_or(&empty);
            let to_map = self.trees.get(to).unwrap_or(&empty);
            let mut all_paths: BTreeSet<&String> = from_map.keys().collect();
            all_paths.extend(to_map.keys());

            let mut out = Vec::new();
            for path in all_paths {
                match (from_map.get(path), to_map.get(path)) {
                    (None, Some(_)) => out.push((path.clone(), FileChangeKind::Added)),
                    (Some(_), None) => out.push((path.clone(), FileChangeKind::Deleted)),
                    (Some(a), Some(b)) if a != b => {
                        out.push((path.clone(), FileChangeKind::Modified));
                    }
                    _ => {}
                }
            }
            out
        }

        /// Sinh báo cáo diff giữa hai `TreeHash` (tùy chọn lọc theo danh sách đường dẫn).
        pub fn unified_diff(
            &self,
            from: &TreeHash,
            to: &TreeHash,
            paths_filter: Option<&[String]>,
        ) -> Vec<FileDiff> {
            let empty = BTreeMap::new();
            let from_map = self.trees.get(from).unwrap_or(&empty);
            let to_map = self.trees.get(to).unwrap_or(&empty);
            let filter_set: Option<BTreeSet<&str>> =
                paths_filter.map(|list| list.iter().map(String::as_str).collect());

            self.changed_files(from, to)
                .into_iter()
                .filter(|(p, _)| {
                    filter_set
                        .as_ref()
                        .is_none_or(|set| set.contains(p.as_str()))
                })
                .map(|(path, kind)| {
                    let old_text = from_map
                        .get(&path)
                        .and_then(|h| self.blobs.get(h))
                        .map(String::as_str)
                        .unwrap_or("");
                    let new_text = to_map
                        .get(&path)
                        .and_then(|h| self.blobs.get(h))
                        .map(String::as_str)
                        .unwrap_or("");
                    let old_lines: Vec<&str> = if old_text.is_empty() {
                        Vec::new()
                    } else {
                        old_text.lines().collect()
                    };
                    let new_lines: Vec<&str> = if new_text.is_empty() {
                        Vec::new()
                    } else {
                        new_text.lines().collect()
                    };
                    let old_set: BTreeSet<&str> = old_lines.iter().copied().collect();
                    let new_set: BTreeSet<&str> = new_lines.iter().copied().collect();
                    let deletions = old_lines.iter().filter(|l| !new_set.contains(*l)).count();
                    let additions = new_lines.iter().filter(|l| !old_set.contains(*l)).count();
                    let mut diff_text = format!("--- a/{path}\n+++ b/{path}\n");
                    for l in &old_lines {
                        if !new_set.contains(*l) {
                            diff_text.push_str(&format!("-{l}\n"));
                        }
                    }
                    for l in &new_lines {
                        if !old_set.contains(*l) {
                            diff_text.push_str(&format!("+{l}\n"));
                        }
                    }
                    FileDiff {
                        path,
                        kind,
                        additions,
                        deletions,
                        diff_text,
                    }
                })
                .collect()
        }

        /// Khôi phục chọn lọc từng tệp về đúng `TreeHash` chỉ định; xóa tệp nếu tệp đó vắng mặt ở cây đích.
        pub fn restore(&self, vfs: &MockVfs, targets: &BTreeMap<String, TreeHash>) -> MockVfs {
            let mut next = vfs.clone();
            for (path, tree_hash) in targets {
                if let Some(tree) = self.trees.get(tree_hash) {
                    if let Some(blob_hash) = tree.get(path) {
                        if let Some(content) = self.blobs.get(blob_hash) {
                            next.files.insert(path.clone(), content.clone());
                        }
                    } else {
                        next.files.remove(path);
                    }
                }
            }
            next
        }

        /// Đóng gói giữ lại đúng các cây được biết (`git pack-objects` thay cho `git gc --prune` mù quáng).
        pub fn pack_retained(&mut self, keep_trees: &BTreeSet<TreeHash>) -> usize {
            let empty_hash = TreeHash::empty_tree();
            self.trees
                .retain(|hash, _| hash == &empty_hash || keep_trees.contains(hash));
            let live_blobs: BTreeSet<BlobHash> = self
                .trees
                .values()
                .flat_map(|tree| tree.values().cloned())
                .collect();
            self.blobs.retain(|hash, _| live_blobs.contains(hash));
            self.trees.len() + self.blobs.len()
        }

        /// Số lượng cây đã lưu.
        pub fn tree_count(&self) -> usize {
            self.trees.len()
        }
    }

    // ------------------------------------------------------------------------
    // TYPESTATE HOÀN TÁC HAI PHA: RevertIdle -> RevertStaged -> Clear | Commit
    // ------------------------------------------------------------------------

    /// Trạng thái chưa dàn dựng hoàn tác.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct RevertIdle;

    /// Trạng thái đã dàn dựng hoàn tác trên đĩa ảo, có thể `.clear()` để phục hồi nguyên trạng hoặc `.commit()`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct RevertStaged;

    /// Lỗi dàn dựng hoàn tác.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum RevertError {
        /// Không tìm thấy thông điệp mốc hoàn tác trong lịch sử phiên.
        MessageNotFound(MessageId),
    }

    impl fmt::Display for RevertError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::MessageNotFound(id) => write!(f, "không tìm thấy thông điệp mốc {id}"),
            }
        }
    }

    impl Error for RevertError {}

    /// Bản tóm tắt kết quả sau pha `stage`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct RevertDiffSummary {
        /// Thông điệp mốc.
        pub message_id: MessageId,
        /// Cây gốc trước khi stage (dùng để unrevert).
        pub original_snapshot: TreeHash,
        /// Các diff phát sinh sau khi khôi phục.
        pub diffs: Vec<FileDiff>,
    }

    /// Máy trạng thái Typestate điều khiển hoàn tác hai pha của OpenCode (`SessionRevert`).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct RevertSession<S> {
        session_id: SessionId,
        original_snapshot: Option<TreeHash>,
        target_message_id: Option<MessageId>,
        staged_files: Vec<String>,
        _state: PhantomData<S>,
    }

    impl<S> RevertSession<S> {
        /// Định danh phiên.
        pub fn session_id(&self) -> &SessionId {
            &self.session_id
        }
    }

    impl RevertSession<RevertIdle> {
        /// Tạo phiên hoàn tác ở trạng thái nhàn rỗi.
        pub fn new(session_id: SessionId) -> Self {
            Self {
                session_id,
                original_snapshot: None,
                target_message_id: None,
                staged_files: Vec::new(),
                _state: PhantomData,
            }
        }

        /// Tính bản đồ `(tệp -> start_tree sớm nhất)` cho mọi bước `Assistant` có `seq > boundary_seq`.
        pub fn plan_earliest_trees(
            messages: &[SessionMessage],
            target_msg_id: &MessageId,
        ) -> Result<BTreeMap<String, TreeHash>, RevertError> {
            let boundary_seq = messages
                .iter()
                .find(|m| m.id() == target_msg_id)
                .map(SessionMessage::seq)
                .ok_or_else(|| RevertError::MessageNotFound(target_msg_id.clone()))?;

            let mut assistants: Vec<&SessionMessage> = messages
                .iter()
                .filter(|m| matches!(m, SessionMessage::Assistant { .. }) && m.seq() > boundary_seq)
                .collect();
            assistants.sort_by_key(|m| m.seq());

            let mut file_to_earliest_tree = BTreeMap::new();
            for msg in assistants {
                if let SessionMessage::Assistant {
                    snapshot: Some(snap),
                    ..
                } = msg
                {
                    for file in &snap.changed_files {
                        file_to_earliest_tree
                            .entry(file.clone())
                            .or_insert_with(|| snap.start_tree.clone());
                    }
                }
            }
            Ok(file_to_earliest_tree)
        }

        /// Dàn dựng hoàn tác về mốc `target_msg_id`, lưu lại `original_snapshot` để bảo toàn khả năng hủy hoàn tác.
        pub fn stage(
            self,
            store: &mut TreeStore,
            vfs: &MockVfs,
            messages: &[SessionMessage],
            target_msg_id: &MessageId,
        ) -> Result<(RevertSession<RevertStaged>, MockVfs, RevertDiffSummary), RevertError>
        {
            let original = store.capture(vfs, &[]);
            let plan = Self::plan_earliest_trees(messages, target_msg_id)?;
            let restored_vfs = store.restore(vfs, &plan);
            let after_tree = store.capture(&restored_vfs, &[]);
            let staged_files: Vec<String> = plan.keys().cloned().collect();
            let diffs = store.unified_diff(&original, &after_tree, Some(&staged_files));

            let summary = RevertDiffSummary {
                message_id: target_msg_id.clone(),
                original_snapshot: original.clone(),
                diffs,
            };
            let staged = RevertSession {
                session_id: self.session_id,
                original_snapshot: Some(original),
                target_message_id: Some(target_msg_id.clone()),
                staged_files,
                _state: PhantomData,
            };
            Ok((staged, restored_vfs, summary))
        }
    }

    impl RevertSession<RevertStaged> {
        /// Ảnh chụp gốc lưu trước khi hoàn tác.
        pub fn original_snapshot(&self) -> &TreeHash {
            self.original_snapshot
                .as_ref()
                .expect("bất biến Typestate: RevertStaged luôn có original_snapshot")
        }

        /// Danh sách tệp đang nằm trong vùng dàn dựng hoàn tác.
        pub fn staged_files(&self) -> &[String] {
            &self.staged_files
        }

        /// Dàn dựng lại sang một mốc `target_msg_id` khác: khôi phục các tệp cũ về `original` trước khi áp mốc mới.
        pub fn re_stage(
            self,
            store: &mut TreeStore,
            vfs: &MockVfs,
            messages: &[SessionMessage],
            target_msg_id: &MessageId,
        ) -> Result<(RevertSession<RevertStaged>, MockVfs, RevertDiffSummary), RevertError>
        {
            let original = self.original_snapshot().clone();
            let plan = RevertSession::<RevertIdle>::plan_earliest_trees(messages, target_msg_id)?;

            let mut restore_map = BTreeMap::new();
            for prev_file in &self.staged_files {
                restore_map.insert(prev_file.clone(), original.clone());
            }
            for (file, tree) in &plan {
                restore_map.insert(file.clone(), tree.clone());
            }

            let restored_vfs = store.restore(vfs, &restore_map);
            let after_tree = store.capture(&restored_vfs, &[]);
            let staged_files: Vec<String> = plan.keys().cloned().collect();
            let diffs = store.unified_diff(&original, &after_tree, Some(&staged_files));

            let summary = RevertDiffSummary {
                message_id: target_msg_id.clone(),
                original_snapshot: original.clone(),
                diffs,
            };
            let next = RevertSession {
                session_id: self.session_id,
                original_snapshot: Some(original),
                target_message_id: Some(target_msg_id.clone()),
                staged_files,
                _state: PhantomData,
            };
            Ok((next, restored_vfs, summary))
        }

        /// Hủy hoàn tác (`clear` / unrevert): khôi phục chính xác mọi tệp về `original_snapshot`.
        pub fn clear(
            self,
            store: &TreeStore,
            vfs: &MockVfs,
        ) -> (RevertSession<RevertIdle>, MockVfs) {
            let original = self.original_snapshot().clone();
            let restore_map: BTreeMap<String, TreeHash> = self
                .staged_files
                .iter()
                .map(|f| (f.clone(), original.clone()))
                .collect();
            let restored_vfs = store.restore(vfs, &restore_map);
            let idle = RevertSession {
                session_id: self.session_id,
                original_snapshot: None,
                target_message_id: None,
                staged_files: Vec::new(),
                _state: PhantomData,
            };
            (idle, restored_vfs)
        }

        /// Chốt hoàn tác (`commit`): cắt lịch sử các thông điệp phía sau mốc hoàn tác.
        pub fn commit(
            self,
            messages: &[SessionMessage],
        ) -> (RevertSession<RevertIdle>, Vec<SessionMessage>, MessageId) {
            let target_id = self
                .target_message_id
                .expect("bất biến Typestate: RevertStaged luôn có target_message_id");
            let boundary_seq = messages
                .iter()
                .find(|m| m.id() == &target_id)
                .map(SessionMessage::seq)
                .unwrap_or(0);
            let truncated: Vec<SessionMessage> = messages
                .iter()
                .filter(|m| m.seq() <= boundary_seq)
                .cloned()
                .collect();
            let idle = RevertSession {
                session_id: self.session_id,
                original_snapshot: None,
                target_message_id: None,
                staged_files: Vec::new(),
                _state: PhantomData,
            };
            (idle, truncated, target_id)
        }
    }
}

// ============================================================================
// STEP 6: BỘ CÔNG CỤ ĐỊNH KIỂU, CHÍNH SÁCH MÔ HÌNH, EDIT 3 TẦNG + LCS & TRUNCATE
// ============================================================================

pub mod tools {
    use super::domain::{ModelCostRates, SessionId};
    use super::policy::Policy;
    use super::snapshot::MockVfs;
    use std::collections::{BTreeMap, BTreeSet};
    use std::error::Error;
    use std::fmt;

    /// Giới hạn số dòng mặc định trước khi cắt ngọn đầu ra công cụ.
    pub const DEFAULT_MAX_LINES: usize = 2_000;
    /// Giới hạn số byte mặc định (50 KiB) trước khi tràn ra đĩa.
    pub const DEFAULT_MAX_BYTES: usize = 50 * 1024;

    /// Đặc tả năng lực mô hình từ danh mục `models.dev`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct ModelSpec {
        /// ID nội bộ trong cấu hình.
        pub id: String,
        /// Định danh gốc phía nhà cung cấp.
        pub model_id: String,
        /// Kích thước cửa sổ ngữ cảnh (token).
        pub context_window: usize,
        /// Giới hạn token đầu ra tối đa.
        pub max_output: usize,
        /// Mô hình có hỗ trợ nén gốc phía provider không.
        pub native_compaction: bool,
        /// Biểu giá token tính bằng `PicoDollars`.
        pub cost_rates: ModelCostRates,
    }

    /// Kết quả phân định công cụ hiển thị cho một lượt suy luận (`ModelTools`).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct ToolVisibility {
        /// Các công cụ được đưa vào yêu cầu LLM.
        pub visible: BTreeSet<String>,
        /// Các công cụ bị ẩn theo chính sách mô hình/chế độ/phân quyền.
        pub hidden: BTreeSet<String>,
    }

    /// Kiểm tra mô hình thuộc dòng GPT-5+ (dùng `patch` thay cho `edit` + `write`).
    pub fn uses_patch_for_model(model: &ModelSpec) -> bool {
        let id = model.id.to_ascii_lowercase();
        let mid = model.model_id.to_ascii_lowercase();
        (id.contains("gpt-") || mid.contains("gpt-"))
            && !id.contains("oss")
            && !mid.contains("oss")
            && !id.contains("gpt-4")
            && !mid.contains("gpt-4")
    }

    /// Chính sách lọc công cụ theo mô hình, `full_code_mode`, `websearch` và `is_action_denied` (`modelTools`).
    pub fn model_tools(
        model: Option<&ModelSpec>,
        catalog: &BTreeSet<String>,
        websearch: bool,
        full_code_mode: bool,
        policy: &Policy,
    ) -> ToolVisibility {
        let mut hidden = BTreeSet::new();
        if !websearch {
            hidden.insert("websearch".to_string());
        }
        if full_code_mode {
            for name in ["glob", "grep", "webfetch"] {
                hidden.insert(name.to_string());
            }
        }
        if let Some(m) = model {
            let to_hide: &[&str] = if uses_patch_for_model(m) {
                &["edit", "write"]
            } else {
                &["patch"]
            };
            for name in to_hide {
                hidden.insert((*name).to_string());
            }
        }
        for name in catalog {
            if policy.is_action_denied(name) {
                hidden.insert(name.clone());
            }
        }

        let visible = catalog
            .iter()
            .filter(|name| !hidden.contains(*name))
            .cloned()
            .collect();
        ToolVisibility { visible, hidden }
    }

    // ------------------------------------------------------------------------
    // ĐỘNG CƠ EDIT 3 TẦNG + LCS ALIGN_LINES GIỮ NGUYÊN CRLF / LF
    // ------------------------------------------------------------------------

    /// Tầng khớp đã tìm thấy chuỗi thay thế.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum MatchTier {
        /// Tầng 1: khớp chính xác từng ký tự trên khung nhìn LF.
        Exact,
        /// Tầng 2: khớp sau khi chuẩn hóa dấu ngoặc cong, gạch nối và khoảng trắng Unicode.
        UnicodeNormalized,
        /// Tầng 3: khớp theo từng dòng sau khi cắt khoảng trắng cuối dòng.
        TrailingWhitespaceTrimmed,
    }

    /// Kết quả thành công của `edit_file_text`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct EditResult {
        /// Nội dung tệp mới (bảo toàn CRLF/LF cục bộ ở những dòng không đổi).
        pub content: String,
        /// Tầng khớp đã dùng.
        pub tier: MatchTier,
        /// Số vị trí đã thay thế.
        pub match_count: usize,
    }

    /// Lỗi khi sửa tệp bằng `edit`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum EditError {
        /// Không tìm thấy `old_string` (kèm gợi ý dòng gần nhất nếu có).
        NotFound {
            /// Gợi ý định vị lại cho mô hình.
            hint: Option<String>,
        },
        /// Tìm thấy nhiều hơn 1 vị trí khi `replace_all == false`.
        AmbiguousMatch {
            /// Số lần xuất hiện.
            count: usize,
        },
        /// `old_string` trùng `new_string`.
        NoChange,
    }

    impl fmt::Display for EditError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::NotFound { hint: Some(h) } => write!(f, "không tìm thấy oldString.\n{h}"),
                Self::NotFound { hint: None } => write!(f, "không tìm thấy oldString trong tệp"),
                Self::AmbiguousMatch { count } => {
                    write!(
                        f,
                        "oldString khớp {count} lần, cần ngữ cảnh dài hơn hoặc replace_all=true"
                    )
                }
                Self::NoChange => write!(f, "oldString và newString giống hệt nhau"),
            }
        }
    }

    impl Error for EditError {}

    /// Chuẩn hóa đơn ký tự 1-đổi-1 (bảo toàn độ dài tính bằng `char`) cho dấu nháy thông minh, gạch nối và khoảng trắng Unicode.
    pub fn normalize_char(c: char) -> char {
        match c {
            '‘' | '’' | '‚' | '‛' => '\'',
            '“' | '”' | '„' | '‟' => '"',
            '‐' | '‑' | '‒' | '–' | '—' | '―' | '−' => '-',
            '\u{00A0}' | '\u{2002}'..='\u{200A}' | '\u{202F}' | '\u{205F}' | '\u{3000}' => ' ',
            other => other,
        }
    }

    /// Chuẩn hóa toàn chuỗi theo `normalize_char`.
    pub fn normalize_for_match(s: &str) -> String {
        s.chars().map(normalize_char).collect()
    }

    /// Tính ánh xạ từng dòng của `after` về chỉ số dòng tương ứng của `before` bằng LCS DP (`alignLines`).
    pub fn align_lines(before: &[String], after: &[String]) -> Vec<Option<usize>> {
        let n = before.len();
        let m = after.len();
        let width = m + 1;
        let mut dp = vec![0u32; (n + 1) * width];

        for i in (0..n).rev() {
            for j in (0..m).rev() {
                dp[i * width + j] = if before[i] == after[j] {
                    dp[(i + 1) * width + j + 1] + 1
                } else {
                    dp[(i + 1) * width + j].max(dp[i * width + j + 1])
                };
            }
        }

        let mut result = vec![None; m];
        let mut gap_before = Vec::new();
        let mut gap_after = Vec::new();

        let flush = |result: &mut [Option<usize>], gb: &mut Vec<usize>, ga: &mut Vec<usize>| {
            for (k, &j_idx) in ga.iter().enumerate() {
                result[j_idx] = gb.get(k).copied();
            }
            gb.clear();
            ga.clear();
        };

        let mut i = 0;
        let mut j = 0;
        while i < n && j < m {
            if before[i] == after[j] {
                flush(&mut result, &mut gap_before, &mut gap_after);
                result[j] = Some(i);
                i += 1;
                j += 1;
            } else if dp[(i + 1) * width + j] >= dp[i * width + j + 1] {
                gap_before.push(i);
                i += 1;
            } else {
                gap_after.push(j);
                j += 1;
            }
        }
        while i < n {
            gap_before.push(i);
            i += 1;
        }
        while j < m {
            gap_after.push(j);
            j += 1;
        }
        flush(&mut result, &mut gap_before, &mut gap_after);
        result
    }

    fn dominant_line_ending(text: &str, fallback: &str) -> &'static str {
        let crlf_count = text.matches("\r\n").count();
        let lf_total = text.matches('\n').count();
        let pure_lf = lf_total.saturating_sub(crlf_count);
        if crlf_count == pure_lf {
            if fallback == "\r\n" { "\r\n" } else { "\n" }
        } else if crlf_count > pure_lf {
            "\r\n"
        } else {
            "\n"
        }
    }

    fn with_region_endings(region: &str, replacement_lf: &str, fallback: &str) -> String {
        let mut before_lines = Vec::new();
        let mut endings = Vec::new();
        let bytes = region.as_bytes();
        let mut start = 0;
        let mut idx = 0;
        while idx < bytes.len() {
            if bytes[idx] == b'\r' && idx + 1 < bytes.len() && bytes[idx + 1] == b'\n' {
                before_lines.push(region[start..idx].to_string());
                endings.push("\r\n");
                idx += 2;
                start = idx;
            } else if bytes[idx] == b'\n' {
                before_lines.push(region[start..idx].to_string());
                endings.push("\n");
                idx += 1;
                start = idx;
            } else {
                idx += 1;
            }
        }
        before_lines.push(region[start..].to_string());

        let after_lines: Vec<String> = replacement_lf.split('\n').map(str::to_string).collect();
        let norm_key = |s: &String| normalize_for_match(s.trim_end());
        let before_keys: Vec<String> = before_lines.iter().map(norm_key).collect();
        let after_keys: Vec<String> = after_lines.iter().map(norm_key).collect();
        let mapped = align_lines(&before_keys, &after_keys);

        let mut out = String::new();
        for (k, line) in after_lines.iter().enumerate() {
            out.push_str(line);
            if k + 1 < after_lines.len() {
                let end = mapped[k]
                    .and_then(|b_idx| endings.get(b_idx).copied())
                    .unwrap_or(fallback);
                out.push_str(end);
            }
        }
        out
    }

    fn build_lf_view(source: &str) -> (Vec<char>, Vec<usize>) {
        let mut chars = Vec::new();
        let mut raw_starts = Vec::new();
        let mut iter = source.char_indices().peekable();
        while let Some((byte_idx, c)) = iter.next() {
            if c == '\r' && iter.peek().is_some_and(|&(_, nc)| nc == '\n') {
                let _ = iter.next();
                chars.push('\n');
                raw_starts.push(byte_idx);
            } else {
                chars.push(c);
                raw_starts.push(byte_idx);
            }
        }
        raw_starts.push(source.len());
        (chars, raw_starts)
    }

    fn find_char_subslice(haystack: &[char], needle: &[char]) -> Vec<(usize, usize)> {
        if needle.is_empty() || needle.len() > haystack.len() {
            return Vec::new();
        }
        let mut matches = Vec::new();
        let mut i = 0;
        while i + needle.len() <= haystack.len() {
            if &haystack[i..i + needle.len()] == needle {
                matches.push((i, i + needle.len()));
                i += needle.len();
            } else {
                i += 1;
            }
        }
        matches
    }

    fn find_line_occurrences_chars(view_chars: &[char], search_lf: &str) -> Vec<(usize, usize)> {
        let trailing_nl = search_lf.ends_with('\n');
        let mut expected: Vec<&str> = search_lf.split('\n').collect();
        if trailing_nl {
            expected.pop();
        }
        if expected.is_empty() {
            return Vec::new();
        }
        let expected_norm: Vec<String> = expected
            .iter()
            .map(|l| normalize_for_match(l.trim_end()))
            .collect();

        // Tách view_chars thành từng dòng kèm khoảng char (start, content_end, full_end, has_nl)
        struct ViewLine {
            start: usize,
            content_end: usize,
            full_end: usize,
            has_nl: bool,
            norm_trimmed: String,
        }
        let mut lines = Vec::new();
        let mut line_start = 0;
        for (idx, &ch) in view_chars.iter().enumerate() {
            if ch == '\n' {
                let raw_line: String = view_chars[line_start..idx].iter().collect();
                lines.push(ViewLine {
                    start: line_start,
                    content_end: idx,
                    full_end: idx + 1,
                    has_nl: true,
                    norm_trimmed: normalize_for_match(raw_line.trim_end()),
                });
                line_start = idx + 1;
            }
        }
        if line_start < view_chars.len() {
            let raw_line: String = view_chars[line_start..].iter().collect();
            lines.push(ViewLine {
                start: line_start,
                content_end: view_chars.len(),
                full_end: view_chars.len(),
                has_nl: false,
                norm_trimmed: normalize_for_match(raw_line.trim_end()),
            });
        }

        let mut candidates = Vec::new();
        for start_idx in 0..lines.len() {
            if start_idx + expected_norm.len() > lines.len() {
                break;
            }
            let slice = &lines[start_idx..start_idx + expected_norm.len()];
            let all_match = slice
                .iter()
                .zip(expected_norm.iter())
                .all(|(vl, exp)| &vl.norm_trimmed == exp);
            if !all_match {
                continue;
            }
            let last = &slice[slice.len() - 1];
            if trailing_nl && !last.has_nl {
                continue;
            }
            let end_c = if trailing_nl {
                last.full_end
            } else {
                last.content_end
            };
            candidates.push((slice[0].start, end_c));
        }

        let mut non_overlapping: Vec<(usize, usize)> = Vec::new();
        for cand in candidates {
            if non_overlapping
                .iter()
                .any(|&(s, e)| e > cand.0 && s < cand.1)
            {
                continue;
            }
            non_overlapping.push(cand);
        }
        non_overlapping
    }

    fn build_miss_hint(source: &str, old_lf: &str, new_lf: &str) -> Option<String> {
        let view = source.replace("\r\n", "\n");
        if new_lf.trim().len() >= 20
            && normalize_for_match(&view).contains(&normalize_for_match(new_lf))
        {
            return Some(
                "newString is already in the file, so this edit may already be applied."
                    .to_string(),
            );
        }
        let collapse_ws = |s: &str| -> String {
            normalize_for_match(s)
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        };
        let has_alnum = |s: &str| s.chars().any(char::is_alphanumeric);
        let file_lines: Vec<&str> = view.split('\n').collect();
        let search_lines: Vec<&str> = old_lf.split('\n').collect();

        let mut positions: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        for (idx, line) in file_lines.iter().enumerate() {
            let key = collapse_ws(line);
            if has_alnum(&key) {
                positions.entry(key).or_default().push(idx);
            }
        }

        let mut votes: BTreeMap<isize, usize> = BTreeMap::new();
        let mut wanted = 0usize;
        for (offset, line) in search_lines.iter().enumerate() {
            let key = collapse_ws(line);
            if !has_alnum(&key) {
                continue;
            }
            wanted += 1;
            if let Some(idxs) = positions.get(&key) {
                for &idx in idxs {
                    let candidate_start = idx as isize - offset as isize;
                    *votes.entry(candidate_start).or_insert(0) += 1;
                }
            }
        }

        let (best_start, best_count) = votes
            .into_iter()
            .max_by_key(|&(_, count)| count)
            .unwrap_or((0, 0));
        if best_count == 0 || best_count * 2 < wanted {
            return None;
        }
        let from = best_start.max(0) as usize;
        let to = (from + search_lines.len())
            .min(file_lines.len())
            .min(from + 12);
        let mut out = String::from("The closest lines in the file:\n");
        for (idx, line) in file_lines[from..to].iter().enumerate() {
            out.push_str(&format!("{}: {}\n", from + idx + 1, line));
        }
        Some(out.trim_end().to_string())
    }

    /// Thực thi tìm-thay thế 3 tầng theo đúng chuẩn OpenCode `EditTool`, bảo toàn UTF-8 đa byte và CRLF/LF hỗn hợp.
    pub fn edit_file_text(
        source: &str,
        old_string: &str,
        new_string: &str,
        replace_all: bool,
    ) -> Result<EditResult, EditError> {
        if old_string == new_string {
            return Err(EditError::NoChange);
        }
        let search_lf = old_string.replace("\r\n", "\n");
        let replacement_lf = new_string.replace("\r\n", "\n");
        let file_ending = dominant_line_ending(source, "\n");
        let (view_chars, raw_starts) = build_lf_view(source);

        let search_chars: Vec<char> = search_lf.chars().collect();
        let exact = find_char_subslice(&view_chars, &search_chars);
        let (tier, char_matches) = if !exact.is_empty() {
            (MatchTier::Exact, exact)
        } else {
            let norm_view: Vec<char> = view_chars.iter().copied().map(normalize_char).collect();
            let norm_search: Vec<char> = search_chars.iter().copied().map(normalize_char).collect();
            let unicode = find_char_subslice(&norm_view, &norm_search);
            if !unicode.is_empty() {
                (MatchTier::UnicodeNormalized, unicode)
            } else {
                let trailing = find_line_occurrences_chars(&view_chars, &search_lf);
                (MatchTier::TrailingWhitespaceTrimmed, trailing)
            }
        };

        if char_matches.is_empty() {
            return Err(EditError::NotFound {
                hint: build_miss_hint(source, &search_lf, &replacement_lf),
            });
        }
        if !replace_all && char_matches.len() > 1 {
            return Err(EditError::AmbiguousMatch {
                count: char_matches.len(),
            });
        }

        let byte_matches: Vec<(usize, usize)> = char_matches
            .into_iter()
            .map(|(cs, ce)| (raw_starts[cs], raw_starts[ce]))
            .collect();

        let mut out = String::with_capacity(source.len());
        let mut cursor = 0;
        let match_count = byte_matches.len();
        for (b_start, b_end) in byte_matches {
            out.push_str(&source[cursor..b_start]);
            let region = &source[b_start..b_end];
            let fallback = dominant_line_ending(region, file_ending);
            out.push_str(&with_region_endings(region, &replacement_lf, fallback));
            cursor = b_end;
        }
        out.push_str(&source[cursor..]);

        Ok(EditResult {
            content: out,
            tier,
            match_count,
        })
    }

    // ------------------------------------------------------------------------
    // MULTI-HUNK PATCH PARSER & ATOMIC VALIDATOR (DÀNH CHO GPT-5+)
    // ------------------------------------------------------------------------

    /// Một hunk vá trong `*** Update File:`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct PatchHunk {
        /// Các dòng trước khi thay (` ` hoặc `-`).
        pub old_lines: Vec<String>,
        /// Các dòng sau khi thay (` ` hoặc `+`).
        pub new_lines: Vec<String>,
    }

    /// Các phép toán trong gói vá `*** Begin Patch` của OpenCode.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum PatchOp {
        /// Thêm tệp mới.
        Add {
            /// Đường dẫn.
            path: String,
            /// Nội dung ban đầu.
            content: String,
        },
        /// Xóa tệp hiện có.
        Delete {
            /// Đường dẫn.
            path: String,
        },
        /// Cập nhật (và tùy chọn đổi tên) một tệp qua các hunk.
        Update {
            /// Đường dẫn gốc.
            path: String,
            /// Đường dẫn mới nếu có `*** Move to:`.
            move_to: Option<String>,
            /// Danh sách các hunk.
            hunks: Vec<PatchHunk>,
        },
    }

    /// Lỗi phân tích hoặc kiểm định nguyên tử `apply_patch`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum PatchError {
        /// Thiếu khung `*** Begin Patch` / `*** End Patch` hoặc sai cú pháp.
        Syntax(String),
        /// Tệp không tồn tại khi cập nhật/xóa hoặc đã tồn tại khi thêm.
        TargetConflict(String),
        /// Một hunk không khớp duy nhất trên tệp đích (toàn bộ patch bị hủy, không đổi file nào).
        HunkMismatch {
            /// Đường dẫn tệp bị lỗi.
            path: String,
            /// Thứ tự hunk.
            hunk_index: usize,
        },
    }

    impl fmt::Display for PatchError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::Syntax(msg) => write!(f, "lỗi cú pháp patch: {msg}"),
                Self::TargetConflict(msg) => write!(f, "xung đột đường dẫn patch: {msg}"),
                Self::HunkMismatch { path, hunk_index } => {
                    write!(f, "hunk #{hunk_index} không khớp trong tệp {path}")
                }
            }
        }
    }

    impl Error for PatchError {}

    /// Phân tích văn bản định dạng `*** Begin Patch ... *** End Patch`.
    pub fn parse_patch(text: &str) -> Result<Vec<PatchOp>, PatchError> {
        let lines: Vec<&str> = text.lines().collect();
        if lines.first().copied() != Some("*** Begin Patch") {
            return Err(PatchError::Syntax("thiếu `*** Begin Patch`".to_string()));
        }
        let end_idx = lines
            .iter()
            .rposition(|&l| l == "*** End Patch")
            .ok_or_else(|| PatchError::Syntax("thiếu `*** End Patch`".to_string()))?;

        let mut ops = Vec::new();
        let mut i = 1;
        while i < end_idx {
            let line = lines[i];
            if let Some(path) = line.strip_prefix("*** Add File: ") {
                i += 1;
                let mut content_lines = Vec::new();
                while i < end_idx && !lines[i].starts_with("*** ") {
                    let body = lines[i].strip_prefix('+').ok_or_else(|| {
                        PatchError::Syntax(format!(
                            "dòng Add File phải bắt đầu bằng `+`: {}",
                            lines[i]
                        ))
                    })?;
                    content_lines.push(body);
                    i += 1;
                }
                ops.push(PatchOp::Add {
                    path: path.trim().replace('\\', "/"),
                    content: content_lines.join("\n"),
                });
            } else if let Some(path) = line.strip_prefix("*** Delete File: ") {
                i += 1;
                ops.push(PatchOp::Delete {
                    path: path.trim().replace('\\', "/"),
                });
            } else if let Some(path) = line.strip_prefix("*** Update File: ") {
                i += 1;
                let move_to = if i < end_idx && lines[i].starts_with("*** Move to: ") {
                    let target = lines[i]
                        .strip_prefix("*** Move to: ")
                        .unwrap_or("")
                        .trim()
                        .replace('\\', "/");
                    i += 1;
                    Some(target)
                } else {
                    None
                };
                let mut hunks = Vec::new();
                while i < end_idx && !lines[i].starts_with("*** ") {
                    if lines[i].starts_with("@@") {
                        i += 1;
                        let mut old_lines = Vec::new();
                        let mut new_lines = Vec::new();
                        while i < end_idx
                            && !lines[i].starts_with("@@")
                            && !lines[i].starts_with("*** ")
                        {
                            let hline = lines[i];
                            if let Some(rest) = hline.strip_prefix(' ') {
                                old_lines.push(rest.to_string());
                                new_lines.push(rest.to_string());
                            } else if let Some(rest) = hline.strip_prefix('-') {
                                old_lines.push(rest.to_string());
                            } else if let Some(rest) = hline.strip_prefix('+') {
                                new_lines.push(rest.to_string());
                            } else {
                                return Err(PatchError::Syntax(format!(
                                    "dòng hunk phải bắt đầu bằng ` `, `-` hoặc `+`: {hline}"
                                )));
                            }
                            i += 1;
                        }
                        hunks.push(PatchHunk {
                            old_lines,
                            new_lines,
                        });
                    } else {
                        return Err(PatchError::Syntax(format!(
                            "kỳ vọng tiêu đề `@@` trong Update File, gặp: {}",
                            lines[i]
                        )));
                    }
                }
                if hunks.is_empty() {
                    return Err(PatchError::Syntax(format!(
                        "Update File `{path}` không có hunk nào"
                    )));
                }
                ops.push(PatchOp::Update {
                    path: path.trim().replace('\\', "/"),
                    move_to,
                    hunks,
                });
            } else {
                return Err(PatchError::Syntax(format!("tiêu đề không hợp lệ: {line}")));
            }
        }
        Ok(ops)
    }

    /// Tiền kiểm tra mọi hunk trên bản sao VFS trước khi cam kết nguyên tử (tất cả đạt hoặc không đổi tệp nào).
    pub fn apply_patch(
        vfs: &MockVfs,
        patch_text: &str,
    ) -> Result<(MockVfs, Vec<String>), PatchError> {
        let ops = parse_patch(patch_text)?;
        let mut staged_vfs = vfs.clone();
        let mut touched = Vec::new();

        for op in ops {
            match op {
                PatchOp::Add { path, content } => {
                    if staged_vfs.files.contains_key(&path) {
                        return Err(PatchError::TargetConflict(format!(
                            "tệp `{path}` đã tồn tại"
                        )));
                    }
                    staged_vfs.files.insert(path.clone(), content);
                    touched.push(path);
                }
                PatchOp::Delete { path } => {
                    if staged_vfs.files.remove(&path).is_none() {
                        return Err(PatchError::TargetConflict(format!(
                            "không tìm thấy tệp để xóa: `{path}`"
                        )));
                    }
                    touched.push(path);
                }
                PatchOp::Update {
                    path,
                    move_to,
                    hunks,
                } => {
                    let mut current = staged_vfs.files.get(&path).cloned().ok_or_else(|| {
                        PatchError::TargetConflict(format!("không tìm thấy tệp `{path}`"))
                    })?;
                    for (h_idx, hunk) in hunks.iter().enumerate() {
                        let old_str = hunk.old_lines.join("\n");
                        let new_str = hunk.new_lines.join("\n");
                        let res =
                            edit_file_text(&current, &old_str, &new_str, false).map_err(|_| {
                                PatchError::HunkMismatch {
                                    path: path.clone(),
                                    hunk_index: h_idx,
                                }
                            })?;
                        current = res.content;
                    }
                    if let Some(dest) = move_to {
                        staged_vfs.files.remove(&path);
                        staged_vfs.files.insert(dest.clone(), current);
                        touched.push(path);
                        touched.push(dest);
                    } else {
                        staged_vfs.files.insert(path.clone(), current);
                        touched.push(path);
                    }
                }
            }
        }
        Ok((staged_vfs, touched))
    }

    // ------------------------------------------------------------------------
    // CẮT NGỌN ĐẦU RA CÔNG CỤ AN TOÀN UTF-8 & SPILL EFFECT
    // ------------------------------------------------------------------------

    /// Dữ liệu yêu cầu ghi tệp tràn ra ngoài vùng nhớ cho `ToolOutput`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct SpillPayload {
        /// Đường dẫn tệp lưu toàn văn đầu ra.
        pub path: String,
        /// Toàn bộ nội dung gốc chưa bị cắt.
        pub full_text: String,
    }

    /// Đầu ra công cụ sau khi đi qua cổng giới hạn dòng/byte (`ToolOutput.truncate`).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct TruncatedOutput {
        /// Chuỗi hiển thị cho mô hình.
        pub text: String,
        /// Đánh dấu có bị cắt không.
        pub truncated: bool,
        /// Tổng số dòng gốc.
        pub total_lines: usize,
        /// Số dòng còn lại trong bản xem trước.
        pub shown_lines: usize,
        /// Payload tràn ra đĩa nếu bị cắt.
        pub spill: Option<SpillPayload>,
    }

    fn count_lines(text: &str) -> usize {
        if text.is_empty() {
            0
        } else {
            text.bytes().filter(|&b| b == b'\n').count() + 1
        }
    }

    fn byte_offset_after_lines(text: &str, max_lines: usize) -> usize {
        if max_lines == 0 {
            return 0;
        }
        let mut lines = 0usize;
        for (idx, b) in text.bytes().enumerate() {
            if b == b'\n' {
                lines += 1;
                if lines == max_lines {
                    return idx + 1;
                }
            }
        }
        text.len()
    }

    fn safe_utf8_prefix_end(text: &str, max_bytes: usize) -> usize {
        if max_bytes >= text.len() {
            return text.len();
        }
        let mut end = max_bytes;
        while end > 0 && !text.is_char_boundary(end) {
            end -= 1;
        }
        end
    }

    /// Cắt đầu ra công cụ ở ranh giới ký tự UTF-8 an toàn theo `min(max_lines, max_bytes)` và phát `SpillPayload`.
    pub fn truncate_tool_output(
        text: &str,
        max_lines: usize,
        max_bytes: usize,
        spill_path: &str,
    ) -> TruncatedOutput {
        let total_lines = count_lines(text);
        if total_lines <= max_lines && text.len() <= max_bytes {
            return TruncatedOutput {
                text: text.to_string(),
                truncated: false,
                total_lines,
                shown_lines: total_lines,
                spill: None,
            };
        }

        let end =
            byte_offset_after_lines(text, max_lines).min(safe_utf8_prefix_end(text, max_bytes));
        let prefix = &text[..end];
        let shown = prefix
            .strip_suffix("\r\n")
            .or_else(|| prefix.strip_suffix('\n'))
            .unwrap_or(prefix);
        let shown_lines = count_lines(prefix);
        let last_line_cut = shown_lines > 0
            && shown.len() < text.len()
            && !text[shown.len()..].starts_with('\n')
            && !text[shown.len()..].starts_with("\r\n");

        let note = if last_line_cut {
            format!(
                "\n\n[showing lines 1-{shown_lines} of {total_lines} (line {shown_lines} truncated at byte limit); full output saved to {spill_path}]"
            )
        } else {
            format!(
                "\n\n[showing lines 1-{shown_lines} of {total_lines}; full output saved to {spill_path}]"
            )
        };

        TruncatedOutput {
            text: format!("{shown}{note}"),
            truncated: true,
            total_lines,
            shown_lines,
            spill: Some(SpillPayload {
                path: spill_path.to_string(),
                full_text: text.to_string(),
            }),
        }
    }

    // ------------------------------------------------------------------------
    // ĐẶC TẢ CÔNG CỤ ĐỊNH KIỂU (TYPED TOOL SPECS) & BỘ THỰC THI THUẦN
    // ------------------------------------------------------------------------

    /// Đặc tả công cụ định kiểu chặt chẽ cho bộ thực thi mô phỏng.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum ToolSpec {
        /// Đọc tệp theo khoảng dòng.
        Read {
            /// Đường dẫn tệp.
            path: String,
            /// Dòng bắt đầu (từ 1).
            offset: usize,
            /// Số dòng tối đa.
            limit: usize,
        },
        /// Tạo hoặc ghi đè tệp.
        Write {
            /// Đường dẫn tệp.
            path: String,
            /// Nội dung mới.
            content: String,
        },
        /// Tìm và thay thế chính xác 3 tầng.
        Edit {
            /// Đường dẫn tệp.
            path: String,
            /// Chuỗi cũ cần thay.
            old_string: String,
            /// Chuỗi mới.
            new_string: String,
            /// Có thay toàn bộ không.
            replace_all: bool,
        },
        /// Gói vá nhiều tệp nguyên tử.
        Patch {
            /// Nội dung `*** Begin Patch ... *** End Patch`.
            patch_text: String,
        },
        /// Tìm chuỗi trong tệp trên VFS.
        Grep {
            /// Chuỗi cần tìm.
            pattern: String,
        },
        /// Tìm đường dẫn tệp theo mẫu wildcard.
        Glob {
            /// Mẫu glob.
            pattern: String,
        },
        /// Thực thi lệnh shell mô phỏng.
        Shell {
            /// Lệnh shell.
            command: String,
            /// Thư mục làm việc.
            cwd: String,
        },
        /// Gọi tác tử con chạy nền bất đồng bộ.
        Subagent {
            /// Nếu có `target_session`, gửi tiếp vào phiên con hiện tại; nếu None, tạo phiên con mới.
            target_session: Option<SessionId>,
            /// Tác tử con (vd. `"explore"`, `"general"`).
            agent: String,
            /// Yêu cầu gửi cho tác tử con.
            prompt: String,
        },
        /// Nạp kỹ năng từ danh mục giả lập.
        Skill {
            /// Tên kỹ năng.
            name: String,
        },
    }

    impl ToolSpec {
        /// Tên hành động quyền tương ứng (`action`).
        pub fn action_name(&self) -> &'static str {
            match self {
                Self::Read { .. } => "read",
                Self::Write { .. } => "write",
                Self::Edit { .. } => "edit",
                Self::Patch { .. } => "patch",
                Self::Grep { .. } => "grep",
                Self::Glob { .. } => "glob",
                Self::Shell { .. } => "shell",
                Self::Subagent { .. } => "subagent",
                Self::Skill { .. } => "skill",
            }
        }

        /// Tài nguyên chính gửi vào bộ kiểm tra phân quyền.
        pub fn primary_resource(&self) -> String {
            match self {
                Self::Read { path, .. } | Self::Write { path, .. } | Self::Edit { path, .. } => {
                    path.clone()
                }
                Self::Patch { .. } => "*".to_string(),
                Self::Grep { pattern } => pattern.clone(),
                Self::Glob { pattern } => pattern.clone(),
                Self::Shell { command, .. } => command.clone(),
                Self::Subagent { agent, .. } => agent.clone(),
                Self::Skill { name } => name.clone(),
            }
        }
    }

    /// Thực thi các công cụ tác động VFS thuần túy, trả về `(VfsMới, KếtQuả, CácTệpThayĐổi)`.
    pub fn apply_tool_on_vfs(
        vfs: &MockVfs,
        spec: &ToolSpec,
        shell_outputs: &BTreeMap<String, String>,
        skills: &BTreeMap<String, String>,
    ) -> Result<(MockVfs, String, Vec<String>), String> {
        match spec {
            ToolSpec::Read {
                path,
                offset,
                limit,
            } => {
                let text = vfs
                    .get(path)
                    .ok_or_else(|| format!("không tìm thấy tệp `{path}`"))?;
                let lines: Vec<&str> = text.lines().collect();
                let start = offset.saturating_sub(1).min(lines.len());
                let end = (start + *limit).min(lines.len());
                let formatted = lines[start..end]
                    .iter()
                    .enumerate()
                    .map(|(i, l)| format!("{}: {l}", start + i + 1))
                    .collect::<Vec<_>>()
                    .join("\n");
                Ok((vfs.clone(), formatted, Vec::new()))
            }
            ToolSpec::Write { path, content } => {
                let next = vfs.with_file(path, content);
                Ok((
                    next,
                    format!("wrote {} bytes to {path}", content.len()),
                    vec![path.replace('\\', "/")],
                ))
            }
            ToolSpec::Edit {
                path,
                old_string,
                new_string,
                replace_all,
            } => {
                let source = vfs
                    .get(path)
                    .ok_or_else(|| format!("không tìm thấy tệp `{path}`"))?;
                let edited = edit_file_text(source, old_string, new_string, *replace_all)
                    .map_err(|e| e.to_string())?;
                let norm = path.replace('\\', "/");
                let next = vfs.with_file(&norm, edited.content);
                Ok((
                    next,
                    format!(
                        "edited {norm} via {:?} ({} match)",
                        edited.tier, edited.match_count
                    ),
                    vec![norm],
                ))
            }
            ToolSpec::Patch { patch_text } => {
                let (next, touched) = apply_patch(vfs, patch_text).map_err(|e| e.to_string())?;
                Ok((
                    next,
                    format!("patched {} file(s): {}", touched.len(), touched.join(", ")),
                    touched,
                ))
            }
            ToolSpec::Grep { pattern } => {
                let mut hits = Vec::new();
                for (path, content) in &vfs.files {
                    for (idx, line) in content.lines().enumerate() {
                        if line.contains(pattern) {
                            hits.push(format!("{path}:{}: {line}", idx + 1));
                        }
                    }
                }
                Ok((vfs.clone(), hits.join("\n"), Vec::new()))
            }
            ToolSpec::Glob { pattern } => {
                let hits: Vec<String> = vfs
                    .files
                    .keys()
                    .filter(|p| super::policy::wildcard_match(p, pattern, false))
                    .cloned()
                    .collect();
                Ok((vfs.clone(), hits.join("\n"), Vec::new()))
            }
            ToolSpec::Shell { command, .. } => {
                let out = shell_outputs
                    .get(command)
                    .cloned()
                    .unwrap_or_else(|| format!("[mock shell] executed `{command}` ok"));
                Ok((vfs.clone(), out, Vec::new()))
            }
            ToolSpec::Skill { name } => {
                let body = skills
                    .get(name)
                    .cloned()
                    .ok_or_else(|| format!("không tìm thấy skill `{name}`"))?;
                Ok((vfs.clone(), body, Vec::new()))
            }
            ToolSpec::Subagent { agent, .. } => Err(format!(
                "subagent `{agent}` phải chạy bất đồng bộ qua Core Coordinator"
            )),
        }
    }
}

// ============================================================================
// STEP 7: KINH TẾ HỌC NGỮ CẢNH, TÍNH TRƯỚC NỀN & NÉN LŨY TIẾN 5 MỨC
// ============================================================================

pub mod compaction {
    use super::domain::{AssistantPart, MessageId, SessionMessage, ToolOutcome, ToolPartState};

    /// Phần trăm cửa sổ giữ trống mặc định (15%) trước khi kích hoạt nén tự động.
    pub const RESERVE_SHARE_PCT: usize = 15;
    /// Số token giữ trống tối thiểu (16.000 token).
    pub const RESERVE_MIN: usize = 16_000;
    /// Ngưỡng kích hoạt tính toán tóm tắt nền trước khi chạm trần (60.000 token).
    pub const PRECOMPUTE_LEAD: usize = 60_000;
    /// Tuổi thọ mặc định của prompt cache (5 phút = 300.000 ms).
    pub const CACHE_LIFETIME_MS: u64 = 300_000;
    /// Biên an toàn còn lại tối thiểu của cache trước khi chạy tác vụ nền (30 giây).
    pub const CACHE_MARGIN_MS: u64 = 30_000;
    /// Tỷ lệ tối đa (40%) mà phần đuôi giữ nguyên văn được phép chiếm khi hoán đổi tóm tắt tính trước.
    pub const PRECOMPUTED_TAIL_SHARE_PCT: usize = 40;
    /// Số lần lỗi tóm tắt nền tối đa trước khi ngừng thử cho tới lần nén tiếp theo.
    pub const PRECOMPUTE_MAX_FAILURES: u32 = 2;
    /// Số token hội thoại gần nhất được giữ nguyên văn mặc định (`keep = 15_000`).
    pub const DEFAULT_KEEP_TOKENS: usize = 15_000;
    /// Số ký tự đầu + cuối giữ lại khi cắt ngắn ở mức `OutputsClipped`.
    pub const TRANSCRIPT_CLIP: usize = 2_000;
    /// Lịch thu nhỏ mục tiêu (theo %) sau mỗi lỗi `context-overflow` hoặc `payload-too-large`.
    pub const SHRINK_STEPS: [usize; 4] = [85, 70, 50, 35];

    /// Ước lượng nhanh số token của văn bản UTF-8 (`~4` ký tự/token).
    pub fn estimate_tokens(text: &str) -> usize {
        if text.is_empty() {
            0
        } else {
            text.chars().count().div_ceil(4)
        }
    }

    /// Kích thước prompt kết hợp số đo thực tế từ nhà cung cấp và phần ước lượng thêm sau đó.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub struct PromptEstimate {
        /// Token thực đo do phản hồi trợ lý gần nhất báo về (`input + cache_read + cache_write`).
        pub measured: usize,
        /// Token ước lượng bổ sung từ các thông điệp phát sinh sau phản hồi đó.
        pub estimated: usize,
    }

    impl PromptEstimate {
        /// Tổng kích thước ước tính gửi tới mô hình.
        pub const fn total(&self) -> usize {
            self.measured.saturating_add(self.estimated)
        }
    }

    /// Tính trần ngữ cảnh kích hoạt nén tự động (`window - max(16k, 15% * window)`).
    pub fn calculate_ceiling(context_window: usize, reserve_override: Option<usize>) -> usize {
        let reserve = reserve_override
            .unwrap_or_else(|| (context_window * RESERVE_SHARE_PCT / 100).max(RESERVE_MIN));
        context_window.saturating_sub(reserve)
    }

    fn message_text_for_estimate(msg: &SessionMessage) -> String {
        match msg {
            SessionMessage::User { text, .. }
            | SessionMessage::Synthetic { text, .. }
            | SessionMessage::System { text, .. } => text.clone(),
            SessionMessage::Skill { content, .. } => content.clone(),
            SessionMessage::Shell {
                command, output, ..
            } => format!("{command}\n{}", output.as_deref().unwrap_or("")),
            SessionMessage::Compaction {
                summary,
                recent_text,
                ..
            } => format!("{summary}\n{recent_text}"),
            SessionMessage::Assistant { parts, .. } => parts
                .iter()
                .filter_map(|p| match p {
                    AssistantPart::Text { text, .. } => Some(text.clone()),
                    AssistantPart::Reasoning { text, .. } => Some(text.clone()),
                    AssistantPart::Tool(ToolPartState::Settled(c)) => {
                        let out = match c.outcome() {
                            ToolOutcome::Completed { content, .. } => content.as_str(),
                            ToolOutcome::Error { error, .. } => error.as_str(),
                        };
                        Some(format!("{}({}) -> {}", c.tool_name(), c.raw_input(), out))
                    }
                    _ => None,
                })
                .collect::<Vec<_>>()
                .join("\n"),
            _ => String::new(),
        }
    }

    /// Ước lượng `PromptEstimate` từ lịch sử tin nhắn đã nạp của phiên.
    pub fn estimate_prompt(messages: &[SessionMessage]) -> PromptEstimate {
        let mut measured = 0usize;
        let mut measured_idx = None;
        for (idx, msg) in messages.iter().enumerate().rev() {
            if let SessionMessage::Assistant { usage, .. } = msg {
                let prompt =
                    usage.tokens.input + usage.tokens.cache_read + usage.tokens.cache_write;
                if prompt > 0 {
                    measured = (prompt as usize).saturating_add(usage.tokens.output as usize);
                    measured_idx = Some(idx);
                    break;
                }
            }
        }
        let start = measured_idx.map_or(0, |i| i + 1);
        let estimated: usize = messages[start..]
            .iter()
            .map(|m| estimate_tokens(&message_text_for_estimate(m)))
            .sum();
        PromptEstimate {
            measured,
            estimated,
        }
    }

    /// Kiểm tra điều kiện khởi chạy tóm tắt nền đầu cơ (chỉ chạy khi prompt cache còn ấm!).
    pub fn should_precompute(
        total_tokens: usize,
        ceiling: usize,
        cache_age_ms: u64,
        cache_ttl_ms: u64,
        failures: u32,
    ) -> bool {
        if failures >= PRECOMPUTE_MAX_FAILURES {
            return false;
        }
        if total_tokens.saturating_add(PRECOMPUTE_LEAD) < ceiling {
            return false;
        }
        cache_age_ms.saturating_add(CACHE_MARGIN_MS) <= cache_ttl_ms
    }

    /// Bản tóm tắt đã tính trước ở nền chờ hoán đổi tức thì khi tới hạn nén.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct PrecomputedSummary {
        /// ID thông điệp đầu tiên của phiên tại thời điểm tính trước (để phát hiện lịch sử bị reset).
        pub first_id: Option<MessageId>,
        /// ID thông điệp bắt đầu phần đuôi giữ nguyên văn.
        pub keep_id: MessageId,
        /// Văn bản tóm tắt 7 mục.
        pub summary_text: String,
        /// Số lần tính nền thất bại trước đó.
        pub failures: u32,
    }

    /// Kiểm tra xem có thể hoán đổi `PrecomputedSummary` hay phải tính lại từ đầu.
    pub fn can_swap_precomputed(
        held: &PrecomputedSummary,
        messages: &[SessionMessage],
        budget: usize,
    ) -> Option<String> {
        let first_id = messages.first().map(|m| m.id().clone());
        if held.first_id != first_id {
            return None;
        }
        let keep_idx = messages.iter().position(|m| m.id() == &held.keep_id)?;
        let tail_text = messages[keep_idx..]
            .iter()
            .map(message_text_for_estimate)
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("\n\n");
        let tail_tok = estimate_tokens(&tail_text);
        let tail_limit = budget * PRECOMPUTED_TAIL_SHARE_PCT / 100;
        if tail_tok <= tail_limit {
            Some(tail_text)
        } else {
            None
        }
    }

    // ------------------------------------------------------------------------
    // CẮT TỈA LŨY TIẾN 5 MỨC (PROGRESSIVE PRUNING) & LỊCH THU NHỎ SHRINK_STEPS
    // ------------------------------------------------------------------------

    /// 5 mức rút gọn tăng dần trên từng lượt trao đổi (`exchange`) từ cũ tới mới.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
    pub enum PruneLevel {
        /// Mức 0: giữ nguyên toàn bộ văn bản và I/O công cụ.
        Whole = 0,
        /// Mức 1: cắt ngắn I/O công cụ và tin nhắn dài còn đầu + cuối.
        OutputsClipped = 1,
        /// Mức 2: xóa hẳn đầu ra công cụ, chỉ giữ đầu vào đã cắt.
        OutputsRemoved = 2,
        /// Mức 3: chỉ giữ văn bản người dùng đã cắt ngắn.
        UserOnly = 3,
        /// Mức 4: lược bỏ hoàn toàn (trừ lượt trao đổi mới nhất luôn được bảo vệ).
        Omitted = 4,
    }

    /// Kết quả làm phẳng và cắt tỉa biên bản khi nén gặp tràn ngữ cảnh.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct PrunedTranscript {
        /// Văn bản biên bản gộp gửi lại cho mô hình tóm tắt.
        pub text: String,
        /// Số lượt trao đổi cũ bị lược bỏ hoàn toàn.
        pub omitted_exchanges: usize,
        /// Mức cắt tỉa cuối cùng của từng lượt trao đổi theo thứ tự thời gian.
        pub exchange_levels: Vec<PruneLevel>,
        /// Số token ước lượng của văn bản đầu ra.
        pub estimated_tokens: usize,
    }

    fn clip_utf8_head_tail(s: &str, keep_each: usize) -> String {
        let total_chars = s.chars().count();
        if total_chars <= keep_each * 2 + 20 {
            return s.to_string();
        }
        let head: String = s.chars().take(keep_each).collect();
        let tail: String = s.chars().skip(total_chars - keep_each).collect();
        let omitted_chars = total_chars - keep_each * 2;
        format!("{head}\n...[truncated {omitted_chars} chars]...\n{tail}")
    }

    fn render_message_at_level(
        msg: &SessionMessage,
        level: PruneLevel,
        clip_chars: usize,
    ) -> String {
        match level {
            PruneLevel::Omitted => String::new(),
            PruneLevel::UserOnly => match msg {
                SessionMessage::User { text, .. } => {
                    format!("User: {}", clip_utf8_head_tail(text, clip_chars))
                }
                _ => String::new(),
            },
            PruneLevel::OutputsRemoved => match msg {
                SessionMessage::User { text, .. } => {
                    format!("User: {}", clip_utf8_head_tail(text, clip_chars))
                }
                SessionMessage::Synthetic { text, .. } => {
                    format!("SystemNotice: {}", clip_utf8_head_tail(text, clip_chars))
                }
                SessionMessage::Assistant { parts, .. } => parts
                    .iter()
                    .filter_map(|p| match p {
                        AssistantPart::Text { text, .. } => Some(format!(
                            "Assistant: {}",
                            clip_utf8_head_tail(text, clip_chars)
                        )),
                        AssistantPart::Tool(ToolPartState::Settled(c)) => Some(format!(
                            "ToolCall {}({})",
                            c.tool_name(),
                            clip_utf8_head_tail(c.raw_input(), clip_chars)
                        )),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
                    .join("\n"),
                _ => String::new(),
            },
            PruneLevel::OutputsClipped => match msg {
                SessionMessage::User { text, .. } => {
                    format!("User: {}", clip_utf8_head_tail(text, clip_chars))
                }
                SessionMessage::Synthetic { text, .. } => {
                    format!("SystemNotice: {}", clip_utf8_head_tail(text, clip_chars))
                }
                SessionMessage::Assistant { parts, .. } => parts
                    .iter()
                    .filter_map(|p| match p {
                        AssistantPart::Text { text, .. } => Some(format!("Assistant: {text}")),
                        AssistantPart::Tool(ToolPartState::Settled(c)) => {
                            let out = match c.outcome() {
                                ToolOutcome::Completed { content, .. } => {
                                    clip_utf8_head_tail(content, clip_chars)
                                }
                                ToolOutcome::Error { error, .. } => format!("ERROR: {error}"),
                            };
                            Some(format!(
                                "ToolCall {}({}) => {}",
                                c.tool_name(),
                                clip_utf8_head_tail(c.raw_input(), clip_chars),
                                out
                            ))
                        }
                        _ => None,
                    })
                    .collect::<Vec<_>>()
                    .join("\n"),
                _ => String::new(),
            },
            PruneLevel::Whole => match msg {
                SessionMessage::User { text, .. } => format!("User: {text}"),
                SessionMessage::Synthetic { text, .. } => format!("SystemNotice: {text}"),
                SessionMessage::Assistant { parts, .. } => parts
                    .iter()
                    .filter_map(|p| match p {
                        AssistantPart::Text { text, .. } => Some(format!("Assistant: {text}")),
                        AssistantPart::Tool(ToolPartState::Settled(c)) => {
                            let out = match c.outcome() {
                                ToolOutcome::Completed { content, .. } => content.clone(),
                                ToolOutcome::Error { error, .. } => format!("ERROR: {error}"),
                            };
                            Some(format!(
                                "ToolCall {}({}) => {}",
                                c.tool_name(),
                                c.raw_input(),
                                out
                            ))
                        }
                        _ => None,
                    })
                    .collect::<Vec<_>>()
                    .join("\n"),
                _ => String::new(),
            },
        }
    }

    /// Thực thi thuật toán `flattenAndDropOldest` của OpenCode v2:
    /// rút gọn từ trao đổi cũ nhất qua 5 mức và **không bao giờ bỏ trống trao đổi mới nhất**.
    pub fn flatten_and_drop_oldest(
        messages: &[SessionMessage],
        system_tokens: usize,
        target_tokens: usize,
        clip_chars: usize,
    ) -> Option<PrunedTranscript> {
        let start_idx = messages
            .iter()
            .rposition(|m| {
                matches!(
                    m,
                    SessionMessage::Compaction {
                        status: super::domain::CompactionStatus::Completed,
                        ..
                    }
                )
            })
            .map_or(0, |i| i + 1);

        let mut exchanges: Vec<Vec<&SessionMessage>> = Vec::new();
        for msg in &messages[start_idx..] {
            if matches!(msg, SessionMessage::Idle { .. }) {
                continue;
            }
            if matches!(msg, SessionMessage::User { .. }) || exchanges.is_empty() {
                exchanges.push(vec![msg]);
            } else if let Some(last) = exchanges.last_mut() {
                last.push(msg);
            }
        }
        if exchanges.is_empty() {
            return None;
        }

        let all_levels = [
            PruneLevel::Whole,
            PruneLevel::OutputsClipped,
            PruneLevel::OutputsRemoved,
            PruneLevel::UserOnly,
            PruneLevel::Omitted,
        ];

        let rendered: Vec<[String; 5]> = exchanges
            .iter()
            .map(|group| {
                let mut arr: [String; 5] = Default::default();
                for (l_idx, &lvl) in all_levels.iter().enumerate() {
                    arr[l_idx] = group
                        .iter()
                        .map(|m| render_message_at_level(m, lvl, clip_chars))
                        .filter(|s| !s.is_empty())
                        .collect::<Vec<_>>()
                        .join("\n");
                }
                arr
            })
            .filter(|renders| !renders[0].is_empty())
            .collect();

        if rendered.is_empty() {
            return None;
        }

        let max_note_tokens =
            estimate_tokens(&format!("[{} older exchanges omitted]\n\n", rendered.len()));
        let room = target_tokens
            .saturating_sub(system_tokens)
            .saturating_sub(max_note_tokens);

        let size = |s: &str| {
            if s.is_empty() {
                0
            } else {
                estimate_tokens(s).saturating_add(1)
            }
        };

        let mut levels = vec![PruneLevel::Whole; rendered.len()];
        let mut total: usize = rendered.iter().map(|r| size(&r[0])).sum();
        let newest = rendered.len() - 1;

        for &lvl in &all_levels[1..] {
            let lvl_idx = lvl as usize;
            for idx in 0..rendered.len() {
                if total <= room {
                    break;
                }
                // Lượt trao đổi mới nhất có thể bị thu gọn nhưng tuyệt đối không bị xóa trắng!
                if idx == newest && rendered[idx][lvl_idx].is_empty() {
                    continue;
                }
                let prev_idx = levels[idx] as usize;
                total = total + size(&rendered[idx][lvl_idx]) - size(&rendered[idx][prev_idx]);
                levels[idx] = lvl;
            }
        }

        if total > room {
            return None;
        }

        let omitted_exchanges = levels
            .iter()
            .enumerate()
            .filter(|&(idx, &lvl)| rendered[idx][lvl as usize].is_empty())
            .count();

        let note = match omitted_exchanges {
            0 => String::new(),
            1 => "[1 older exchange omitted]\n\n".to_string(),
            n => format!("[{n} older exchanges omitted]\n\n"),
        };
        let body = rendered
            .iter()
            .enumerate()
            .map(|(idx, r)| r[levels[idx] as usize].as_str())
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join("\n\n");
        let text = format!("{note}{body}");
        let estimated_tokens = estimate_tokens(&text);

        Some(PrunedTranscript {
            text,
            omitted_exchanges,
            exchange_levels: levels,
            estimated_tokens,
        })
    }

    /// Trả về ngưỡng token mục tiêu cho lần thử thu gọn `attempt_idx` theo `SHRINK_STEPS`.
    pub fn shrink_target(initial_tokens: usize, attempt_idx: usize) -> Option<usize> {
        SHRINK_STEPS
            .get(attempt_idx)
            .map(|pct| (initial_tokens * pct / 100).max(1))
    }
}

// ============================================================================
// STEP 8: LÕI THUẦN HÀM `step(CoreState, InputEvent) -> (CoreState, Vec<Effect>)`
// ============================================================================

pub mod coordinator {
    use super::compaction;
    use super::domain::{
        AssistantPart, CallId, FinishReason, IdleOutcome, LocationRef, MessageId, SessionId,
        SessionMessage, TreeHash, UsageRecord, sha256_hex,
    };
    use super::event_log::{
        AdmissionOutcome, Delivery, DurableEvent, DurableEventKind, EphemeralEvent, EventLog,
        InboxItem, InboxKind, Position, Promotable, SessionProjection, reach,
    };
    use super::plugin::{IdleHookCtx, PluginSystemState, ToolAfterCtx, ToolBeforeCtx};
    use super::policy::{PermEffect, PermRule, Policy, ignores_case, shell_permission_requests};
    use super::tools::{ModelSpec, ToolSpec, model_tools};
    use std::collections::{BTreeMap, BTreeSet};

    /// Số lần phục hồi tối đa sau sập server cho một lượt chưa kết thúc (`DEFAULT_MAX_ATTEMPTS = 10`).
    pub const MAX_RESUME_ATTEMPTS: u32 = 10;
    /// Độ sâu đệ quy tác tử con mặc định tối đa (`experimental.subagent_depth`).
    pub const DEFAULT_MAX_SUBAGENT_DEPTH: u32 = 3;
    /// Chuỗi chỉ dẫn khi chạm trần số bước tối đa (đính kèm `toolChoice: "none"`).
    pub const MAX_STEPS_PROMPT: &str =
        "CRITICAL - MAXIMUM STEPS REACHED. Summarize your current progress and stop calling tools.";
    /// Lời nhắc tiếp nối khi phản hồi bị cắt bởi `FinishReason::Length`.
    pub const CONTINUE_AFTER_OUTPUT_LIMIT: &str =
        "Your previous response hit the output token limit. Continue from where you left off.";
    /// Lời nhắc tiếp nối sau khi máy chủ khởi động lại giữa lượt.
    pub const CONTINUE_AFTER_SERVER_RESTART: &str = "The server restarted while you were working. Continue from where you left off without repeating completed work.";

    /// Bộ dò vòng lặp v1↔v2 thuần hàm (`DoomLoopDetector`): phát hiện `threshold` cuộc gọi giống hệt liên tiếp.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct DoomLoopDetector {
        /// Ngưỡng số lần lặp liên tiếp (mặc định 3).
        pub threshold: usize,
    }

    impl Default for DoomLoopDetector {
        fn default() -> Self {
            Self { threshold: 3 }
        }
    }

    impl DoomLoopDetector {
        /// Tính chữ ký bất biến cho cặp `(tool_name, sha256(canonical_args))`.
        pub fn signature(tool_name: &str, raw_input: &str) -> (String, String) {
            (tool_name.to_string(), sha256_hex(raw_input.as_bytes()))
        }

        /// Trả về `true` nếu `threshold` cuộc gọi gần nhất trong chuỗi trùng khít nhau.
        pub fn is_doom_loop(&self, recent: &[(String, String)]) -> bool {
            if self.threshold < 2 || recent.len() < self.threshold {
                return false;
            }
            let tail = &recent[recent.len() - self.threshold..];
            let first = &tail[0];
            tail.iter().all(|sig| sig == first)
        }
    }

    /// Tín hiệu chuông cửa chờ (`pendingWake`): `Input` luôn bao trùm `Steer`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum PendingWake {
        /// Cần xử lý steer.
        Steer,
        /// Cần xét cả hàng đợi đầu vào mới (`Input` subsumes `Steer`).
        Input,
    }

    impl PendingWake {
        /// Phép gộp chuông cửa có tính giao hoán: `Input` luôn thắng `Steer`.
        pub const fn merge(self, other: Self) -> Self {
            match (self, other) {
                (Self::Input, _) | (_, Self::Input) => Self::Input,
                (Self::Steer, Self::Steer) => Self::Steer,
            }
        }

        /// Chuyển đổi thành `Promotable`.
        pub const fn into_promotable(self) -> Promotable {
            match self {
                Self::Steer => Promotable::Steer,
                Self::Input => Promotable::Input,
            }
        }
    }

    /// Lý do ngắt phiên đang chạy.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum StopIntent {
        /// Người dùng chủ động dừng hoặc từ chối quyền.
        User,
        /// Máy chủ tắt êm (giữ nguyên write-ahead claim để boot tiếp nhận).
        Shutdown,
    }

    /// Phản hồi của người dùng trước một lời nhắc cấp quyền (`PermissionAsked`).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum PermissionReply {
        /// Chấp thuận một lần cho cuộc gọi này.
        Once,
        /// Chấp thuận và lưu mẫu quy tắc lâu dài vào `Fallback` của Location.
        Always {
            /// Mẫu tài nguyên cần lưu.
            pattern: String,
        },
        /// Từ chối: có `feedback` sẽ trả `CorrectedError` để LLM sửa; không có sẽ ngắt cả bước!
        Reject {
            /// Hướng dẫn sửa sai tùy chọn.
            feedback: Option<String>,
        },
    }

    /// Yêu cầu cấp quyền đang treo chờ người dùng phản hồi.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct PendingPermission {
        /// ID yêu cầu cấp quyền.
        pub request_id: String,
        /// Phiên liên quan.
        pub session_id: SessionId,
        /// Thông điệp trợ lý.
        pub msg_id: MessageId,
        /// Cuộc gọi công cụ bị tạm dừng.
        pub call_id: CallId,
        /// Hành động (vd. `"edit"`, `"shell"`, `"doom_loop"`).
        pub action: String,
        /// Danh sách tài nguyên bị chạm.
        pub resources: Vec<String>,
        /// Mẫu gợi ý cho `"Always"`.
        pub save_patterns: Vec<String>,
        /// Đặc tả công cụ để tiếp tục chạy khi được duyệt.
        pub spec: ToolSpec,
    }

    /// Trạng thái một lượt thực thi đang sở hữu phiên trong `RunCoordinator`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct ExecutionSlot {
        /// Phạm vi thăng cấp hộp thư của lượt hiện tại.
        pub scope: Promotable,
        /// Chuông cửa rung trong lúc đang rút (`pendingWake`).
        pub pending_wake: Option<PendingWake>,
        /// Đang trong tiến trình ngắt.
        pub stopping: bool,
        /// Bộ đếm bước trong lượt hiện tại (reset về 0 khi có user prompt mới).
        pub current_step: usize,
        /// Thông điệp trợ lý đang chạy dở.
        pub active_msg_id: Option<MessageId>,
        /// Các công cụ đang chờ kết quả thực thi.
        pub pending_tools: BTreeSet<CallId>,
        /// Các yêu cầu cấp quyền đang chờ người dùng trả lời.
        pub pending_permissions: BTreeMap<String, PendingPermission>,
        /// Đang chờ ảnh chụp cuối bước để đóng `StepEnded`.
        pub awaiting_end_snapshot: bool,
        /// Kết quả kết thúc bước tạm giữ trong lúc chờ công cụ & ảnh chụp.
        pub step_finish: Option<FinishReason>,
        /// Mức sử dụng của bước hiện tại.
        pub step_usage: UsageRecord,
        /// Các tệp đã sửa trong bước hiện tại.
        pub step_changed_files: Vec<String>,
        /// Đang chờ nén ngữ cảnh hoàn tất.
        pub awaiting_compaction_id: Option<MessageId>,
    }

    impl ExecutionSlot {
        fn new(scope: Promotable) -> Self {
            Self {
                scope,
                pending_wake: None,
                stopping: false,
                current_step: 0,
                active_msg_id: None,
                pending_tools: BTreeSet::new(),
                pending_permissions: BTreeMap::new(),
                awaiting_end_snapshot: false,
                step_finish: None,
                step_usage: UsageRecord::ZERO,
                step_changed_files: Vec::new(),
                awaiting_compaction_id: None,
            }
        }
    }

    /// Trạng thái điều phối đầy đủ của một phiên đơn lẻ.
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct SessionRuntimeState {
        /// Nhật ký sự kiện bền vững (chỉ nối thêm).
        pub log: EventLog<DurableEvent>,
        /// Hình chiếu đọc CQRS luôn đồng bộ với `log`.
        pub projection: SessionProjection,
        /// Chủ sở hữu thực thi hiện tại (một fiber logic/session tại một thời điểm).
        pub execution: Option<ExecutionSlot>,
        /// Độ sâu phân cấp subagent (`0` cho phiên gốc).
        pub subagent_depth: u32,
        /// Chuỗi chữ ký `(tool, sha256(args))` phục vụ `DoomLoopDetector`.
        pub recent_tool_signatures: Vec<(String, String)>,
        /// Bộ đếm lần thử thu gọn khi tràn ngữ cảnh (`SHRINK_STEPS`).
        pub overflow_shrink_attempt: usize,
        /// Cờ tắt toàn bộ `glob`/`grep`/`webfetch` khi chạy Code Mode đầy đủ.
        pub full_code_mode: bool,
    }

    /// Trạng thái toàn cục thuần hàm của Lõi Tác Tử OpenCode (`CoreState`).
    #[derive(Clone)]
    pub struct CoreState {
        /// Danh sách phiên theo ID.
        pub sessions: BTreeMap<SessionId, SessionRuntimeState>,
        /// Các quy tắc `"Always"` đã lưu theo từng `LocationRef`.
        pub saved_policies: BTreeMap<LocationRef, Policy>,
        /// Ánh xạ `child_session -> (parent_session, parent_call_id)` cho báo cáo subagent.
        pub subagent_parents: BTreeMap<SessionId, (SessionId, CallId)>,
        /// Trạng thái plugin đã vật chất hóa (7 tác tử, danh mục công cụ, đường ống hook).
        pub plugins: PluginSystemState,
        /// Danh mục mô hình có sẵn.
        pub models: BTreeMap<String, ModelSpec>,
        /// Bộ đếm số thứ tự sự kiện trên từng phiên.
        pub next_event_seq: BTreeMap<SessionId, u64>,
        /// Bộ đếm tất định sinh ID nội bộ (`msg_...`, `req_...`).
        pub id_counter: u64,
        /// Trần độ sâu subagent.
        pub max_subagent_depth: u32,
        /// Ngưỡng phát hiện doom loop.
        pub doom_threshold: usize,
    }

    impl CoreState {
        /// Tạo trạng thái lõi với plugin và danh mục mô hình cho trước.
        pub fn new(plugins: PluginSystemState, models: BTreeMap<String, ModelSpec>) -> Self {
            Self {
                sessions: BTreeMap::new(),
                saved_policies: BTreeMap::new(),
                subagent_parents: BTreeMap::new(),
                plugins,
                models,
                next_event_seq: BTreeMap::new(),
                id_counter: 1,
                max_subagent_depth: DEFAULT_MAX_SUBAGENT_DEPTH,
                doom_threshold: 3,
            }
        }

        fn alloc_id(&mut self, prefix: &str) -> String {
            let id = format!("{prefix}_{:04}", self.id_counter);
            self.id_counter += 1;
            id
        }

        fn emit_durable(
            &mut self,
            session_id: &SessionId,
            now_ms: u64,
            kind: DurableEventKind,
            effects: &mut Vec<Effect>,
        ) {
            let seq_slot = self.next_event_seq.entry(session_id.clone()).or_insert(0);
            *seq_slot += 1;
            let event = DurableEvent {
                seq: *seq_slot,
                aggregate_id: session_id.clone(),
                created_ms: now_ms,
                kind,
            };
            let sess = self.sessions.entry(session_id.clone()).or_default();
            sess.log = sess.log.append(event.clone());
            sess.projection = sess.projection.apply(&event);
            effects.push(Effect::PersistEvent(event));
        }
    }

    /// Các sự kiện đầu vào đi vào Lõi Thuần Hàm `step(CoreState, InputEvent)`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum InputEvent {
        /// Khởi tạo phiên mới.
        CreateSession {
            /// ID phiên.
            session_id: SessionId,
            /// Thư mục làm việc.
            location: LocationRef,
            /// Tác tử mặc định (vd. `"build"`).
            agent: String,
            /// Mô hình mặc định.
            model: String,
            /// Đồng hồ ảo.
            now_ms: u64,
        },
        /// Đẩy một prompt/lệnh vào `session_inbox` và rung chuông cửa nếu cần.
        EnqueuePrompt {
            /// Phiên đích.
            session_id: SessionId,
            /// ID thông điệp (lũy đẳng).
            msg_id: MessageId,
            /// Loại công việc.
            kind: InboxKind,
            /// Cơ chế giao (`Steer` hay `Queue`).
            delivery: Delivery,
            /// Có tự động đánh thức thực thi không (`false` nếu chỉ xếp hàng trước).
            wake: bool,
            /// Đồng hồ ảo.
            now_ms: u64,
        },
        /// Đánh thức thực thi bằng chuông cửa.
        WakeSession {
            /// Phiên đích.
            session_id: SessionId,
            /// Phạm vi thăng cấp.
            scope: Promotable,
            /// Đồng hồ ảo.
            now_ms: u64,
        },
        /// Vỏ mệnh lệnh trả về kết quả chụp ảnh Merkle đầu hoặc cuối bước.
        SnapshotCaptured {
            /// Phiên.
            session_id: SessionId,
            /// Thông điệp trợ lý.
            msg_id: MessageId,
            /// `true` = `start_tree`, `false` = `end_tree`.
            is_start: bool,
            /// Cây vừa chụp.
            tree: TreeHash,
            /// Danh sách tệp đổi so với `start_tree` (khi `is_start == false`).
            changed_files: Vec<String>,
            /// Đồng hồ ảo.
            now_ms: u64,
        },
        /// Phản hồi hoàn chỉnh của một bước LLM (văn bản, suy luận, danh sách tool calls, usage).
        LlmStepFinished {
            /// Phiên.
            session_id: SessionId,
            /// Thông điệp trợ lý.
            msg_id: MessageId,
            /// Văn bản trả lời.
            text: String,
            /// Suy luận tùy chọn.
            reasoning: Option<String>,
            /// Danh sách lời gọi công cụ `(call_id, tool_name, spec, raw_json)`.
            tool_calls: Vec<(CallId, String, ToolSpec, String)>,
            /// Lý do kết thúc.
            finish: FinishReason,
            /// Token & chi phí.
            usage: UsageRecord,
            /// Đồng hồ ảo.
            now_ms: u64,
        },
        /// Nhà cung cấp báo lỗi tràn ngữ cảnh (`context-overflow`).
        LlmContextOverflow {
            /// Phiên.
            session_id: SessionId,
            /// Thông điệp trợ lý bị tràn.
            msg_id: MessageId,
            /// Số token ước lượng của yêu cầu vừa bị từ chối.
            estimated_tokens: usize,
            /// Đồng hồ ảo.
            now_ms: u64,
        },
        /// Kết quả thực thi một công cụ từ vỏ mệnh lệnh.
        ToolExecuted {
            /// Phiên.
            session_id: SessionId,
            /// Thông điệp trợ lý.
            msg_id: MessageId,
            /// Cuộc gọi công cụ.
            call_id: CallId,
            /// Thành công hay lỗi.
            ok: bool,
            /// Nội dung trả về (hoặc thông báo lỗi).
            output: String,
            /// Có bị cắt ngọn không.
            truncated: bool,
            /// Đường dẫn spill nếu bị cắt.
            spill_path: Option<String>,
            /// Nội dung gốc đầy đủ cần spill ra đĩa.
            spill_full_text: Option<String>,
            /// Tệp bị sửa bởi công cụ.
            touched_files: Vec<String>,
            /// Siêu dữ liệu bổ sung.
            metadata: BTreeMap<String, String>,
            /// Đồng hồ ảo.
            now_ms: u64,
        },
        /// Người dùng trả lời lời nhắc phân quyền.
        PermissionResolved {
            /// Phiên.
            session_id: SessionId,
            /// ID yêu cầu cấp quyền.
            request_id: String,
            /// Phán quyết.
            reply: PermissionReply,
            /// Đồng hồ ảo.
            now_ms: u64,
        },
        /// Quá trình nén ngữ cảnh hoàn tất hoặc thất bại.
        CompactionFinished {
            /// Phiên.
            session_id: SessionId,
            /// Thành công hay thất bại.
            ok: bool,
            /// Nội dung tóm tắt 7 mục.
            summary: String,
            /// ID giữ nguyên văn.
            keep_id: Option<MessageId>,
            /// Văn bản gần đây giữ nguyên văn.
            recent_text: String,
            /// Thông báo lỗi nếu thất bại.
            error: Option<String>,
            /// Đồng hồ ảo.
            now_ms: u64,
        },
        /// Tác tử con hoàn thành công việc và gửi báo cáo về phiên cha.
        SubagentCompleted {
            /// ID phiên con.
            child_session: SessionId,
            /// Tóm tắt kết quả cuối của phiên con.
            summary: String,
            /// Đồng hồ ảo.
            now_ms: u64,
        },
        /// Chủ động ngắt phiên đang chạy (người dùng nhấn Ctrl+C hoặc shutdown).
        InterruptSession {
            /// Phiên cần ngắt.
            session_id: SessionId,
            /// Ý định ngắt.
            reason: StopIntent,
            /// Đồng hồ ảo.
            now_ms: u64,
        },
        /// Máy chủ tắt êm: ngắt các execution cục bộ nhưng **giữ nguyên write-ahead claim**.
        ServerShutdown {
            /// Đồng hồ ảo.
            now_ms: u64,
        },
        /// Quét phục hồi các phiên mồ côi vẫn còn giữ claim sau khi khởi động lại.
        BootRecover {
            /// Đồng hồ ảo.
            now_ms: u64,
        },
        /// Chuyển đổi tác tử hiện tại của phiên.
        SwitchAgent {
            /// Phiên.
            session_id: SessionId,
            /// Tác tử mới.
            agent: String,
            /// Đồng hồ ảo.
            now_ms: u64,
        },
    }

    /// Tập hiệu ứng khai báo (Effect Algebra) mà Lõi Thuần Hàm phát ra cho Vỏ Mệnh Lệnh thực thi.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum Effect {
        /// Ghi sự kiện bền vững vào kho nhật ký.
        PersistEvent(DurableEvent),
        /// Phát sự kiện tạm thời lên Bus/SSE.
        EmitBus(EphemeralEvent),
        /// Chụp cây Merkle đầu hoặc cuối bước.
        CaptureSnapshot {
            /// Phiên.
            session_id: SessionId,
            /// Thông điệp trợ lý.
            msg_id: MessageId,
            /// `true` = đầu bước, `false` = cuối bước.
            is_start: bool,
        },
        /// Gọi LLM stream cho một bước đơn lẻ (`reload-per-step`, không giữ đệ quy ẩn).
        StartLlmStep {
            /// Phiên.
            session_id: SessionId,
            /// Thông điệp trợ lý.
            msg_id: MessageId,
            /// Mô hình chạy bước.
            model: String,
            /// Số bước hiện tại.
            step_num: usize,
            /// Cờ `toolChoice: "none"` khi chạm `max_steps` (vẫn giữ danh sách tools).
            tool_choice_none: bool,
            /// Danh sách công cụ hiển thị theo `model_tools` + `is_action_denied`.
            visible_tools: BTreeSet<String>,
            /// Số lượng thông điệp lịch sử nạp lại từ hình chiếu.
            prompt_messages: usize,
        },
        /// Đưa ra yêu cầu hỏi ý kiến người dùng.
        RequestPermission(PendingPermission),
        /// Thực thi một công cụ ngoài biên VFS/Shell.
        ExecuteTool {
            /// Phiên.
            session_id: SessionId,
            /// Thông điệp trợ lý.
            msg_id: MessageId,
            /// ID cuộc gọi.
            call_id: CallId,
            /// Đặc tả công cụ.
            spec: ToolSpec,
        },
        /// Ghi phần đầu ra vượt ngưỡng dòng/byte ra tệp spill.
        SpillToolOutput {
            /// Đường dẫn spill.
            path: String,
            /// Toàn văn đầu ra.
            full_text: String,
        },
        /// Khởi tạo phiên tác tử con bất đồng bộ ở nền.
        SpawnSubagent {
            /// Phiên cha.
            parent_session: SessionId,
            /// Phiên con mới tạo.
            child_session: SessionId,
            /// Thư mục làm việc kế thừa.
            location: LocationRef,
            /// Tên tác tử con.
            agent: String,
            /// Lời nhắc giao việc.
            prompt: String,
            /// Độ sâu phân cấp mới.
            depth: u32,
        },
        /// Gửi thẻ báo cáo `<background-result kind="subagent">` về phiên cha.
        DeliverSubagentReport {
            /// Phiên cha.
            parent_session: SessionId,
            /// Phiên con.
            child_session: SessionId,
            /// Nội dung XML báo cáo.
            report_xml: String,
        },
        /// Khởi chạy nén ngữ cảnh.
        StartCompaction {
            /// Phiên.
            session_id: SessionId,
            /// Có phải lệnh thủ công `/compact` không.
            manual: bool,
            /// Ngân sách token mục tiêu.
            target_tokens: usize,
        },
        /// Sinh tiêu đề 3-5 từ bất đồng bộ cho phiên mới.
        GenerateTitle {
            /// Phiên.
            session_id: SessionId,
        },
        /// Hủy bước và các công cụ anh em đang chạy dở.
        CancelActiveStep {
            /// Phiên.
            session_id: SessionId,
            /// Lý do hủy.
            reason: String,
        },
    }

    fn effective_policy(state: &CoreState, session_id: &SessionId) -> Policy {
        let Some(sess) = state.sessions.get(session_id) else {
            return Policy::empty();
        };
        let agent_pol = state.plugins.agent_policy(&sess.projection.agent);
        let saved = sess
            .projection
            .location
            .as_ref()
            .and_then(|loc| state.saved_policies.get(loc))
            .cloned()
            .unwrap_or_default();
        agent_pol.fallback_to(saved)
    }

    fn begin_step(
        state: &mut CoreState,
        session_id: &SessionId,
        now_ms: u64,
        effects: &mut Vec<Effect>,
    ) {
        let Some(sess) = state.sessions.get(session_id) else {
            return;
        };
        let agent_id = sess.projection.agent.clone();
        let model_id = sess.projection.model.clone();
        let full_code_mode = sess.full_code_mode;
        let msg_count = sess.projection.messages.len();

        let agent_info = state.plugins.agents.get(&agent_id).cloned();
        let max_steps = agent_info.as_ref().and_then(|a| a.max_steps);
        let policy = effective_policy(state, session_id);

        let model_spec = state.models.get(&model_id);
        let visibility = model_tools(
            model_spec,
            &state.plugins.tools,
            true,
            full_code_mode,
            &policy,
        );

        let msg_id_raw = state.alloc_id("msg_ast");
        let msg_id = MessageId::parse(&msg_id_raw).expect("id tự sinh luôn hợp lệ");

        let step_num = {
            let slot = state
                .sessions
                .get_mut(session_id)
                .and_then(|s| s.execution.as_mut());
            let Some(slot) = slot else {
                return;
            };
            slot.current_step += 1;
            slot.active_msg_id = Some(msg_id.clone());
            slot.pending_tools.clear();
            slot.pending_permissions.clear();
            slot.awaiting_end_snapshot = false;
            slot.step_finish = None;
            slot.step_usage = UsageRecord::ZERO;
            slot.step_changed_files.clear();
            slot.current_step
        };

        let tool_choice_none = max_steps.is_some_and(|limit| step_num >= limit);

        state.emit_durable(
            session_id,
            now_ms,
            DurableEventKind::StepStarted {
                msg_id: msg_id.clone(),
                agent: agent_id,
                model: model_id.clone(),
                start_tree: TreeHash::empty_tree(),
            },
            effects,
        );
        effects.push(Effect::CaptureSnapshot {
            session_id: session_id.clone(),
            msg_id: msg_id.clone(),
            is_start: true,
        });
        effects.push(Effect::StartLlmStep {
            session_id: session_id.clone(),
            msg_id,
            model: model_id,
            step_num,
            tool_choice_none,
            visible_tools: visibility.visible,
            prompt_messages: msg_count,
        });
    }

    fn advance_to_step(
        state: &mut CoreState,
        session_id: &SessionId,
        pos: Position,
        entering: bool,
        now_ms: u64,
        effects: &mut Vec<Effect>,
    ) {
        let Some(promotable) = state
            .sessions
            .get(session_id)
            .and_then(|s| s.execution.as_ref())
            .map(|ex| ex.scope)
        else {
            return;
        };

        let scope = reach(pos, entering, promotable);
        let candidates = state
            .sessions
            .get(session_id)
            .map(|s| s.projection.promote_candidates(scope))
            .unwrap_or_default();

        if !candidates.is_empty() {
            let mut started_user_turn = false;
            let mut started_compaction: Option<(MessageId, bool)> = None;
            let mut moved_location = false;

            for item in candidates {
                let assigned_seq = state
                    .sessions
                    .get(session_id)
                    .map(|s| s.projection.next_msg_seq + 1)
                    .unwrap_or(1);
                match &item.kind {
                    InboxKind::User { .. } => started_user_turn = true,
                    InboxKind::Compaction { manual } => {
                        started_compaction = Some((item.id.clone(), *manual));
                    }
                    InboxKind::Move { .. } => moved_location = true,
                    InboxKind::Synthetic { .. } => {}
                }
                state.emit_durable(
                    session_id,
                    now_ms,
                    DurableEventKind::InboxDelivered {
                        item_id: item.id,
                        assigned_seq,
                    },
                    effects,
                );
            }

            if started_user_turn {
                let title_is_default = state
                    .sessions
                    .get(session_id)
                    .is_some_and(|s| s.projection.title == "New Session");
                if let Some(slot) = state
                    .sessions
                    .get_mut(session_id)
                    .and_then(|s| s.execution.as_mut())
                {
                    slot.current_step = 0;
                }
                if title_is_default {
                    effects.push(Effect::GenerateTitle {
                        session_id: session_id.clone(),
                    });
                }
            }

            if let Some((comp_id, manual)) = started_compaction {
                if let Some(slot) = state
                    .sessions
                    .get_mut(session_id)
                    .and_then(|s| s.execution.as_mut())
                {
                    slot.awaiting_compaction_id = Some(comp_id);
                }
                let ceiling = state
                    .sessions
                    .get(session_id)
                    .and_then(|s| state.models.get(&s.projection.model))
                    .map(|m| compaction::calculate_ceiling(m.context_window, None))
                    .unwrap_or(100_000);
                effects.push(Effect::StartCompaction {
                    session_id: session_id.clone(),
                    manual,
                    target_tokens: ceiling,
                });
                return;
            }

            if moved_location {
                // Sau khi Move, quay lại vòng drain tại Location mới.
                advance_to_step(
                    state,
                    session_id,
                    Position::BetweenTurns,
                    false,
                    now_ms,
                    effects,
                );
                return;
            }

            begin_step(state, session_id, now_ms, effects);
            return;
        }

        // Không có mục hộp thư phù hợp: kiểm tra xem chuông cửa có rung trong lúc đang rút không.
        let pending_wake = state
            .sessions
            .get_mut(session_id)
            .and_then(|s| s.execution.as_mut())
            .and_then(|ex| ex.pending_wake.take());
        if let Some(wake) = pending_wake {
            if let Some(ex) = state
                .sessions
                .get_mut(session_id)
                .and_then(|s| s.execution.as_mut())
            {
                ex.scope = wake.into_promotable();
            }
            advance_to_step(
                state,
                session_id,
                Position::BetweenTurns,
                false,
                now_ms,
                effects,
            );
            return;
        }

        if matches!(
            pos,
            Position::Fresh { forced: true } | Position::Continue { .. }
        ) {
            begin_step(state, session_id, now_ms, effects);
            return;
        }

        // Trước khi chuyển về nhàn rỗi, chạy hook `experimental.idle`.
        let outstanding_bg = state
            .subagent_parents
            .iter()
            .filter(|(child, (parent, _))| {
                parent == session_id
                    && state
                        .sessions
                        .get(*child)
                        .is_some_and(|c| c.execution.is_some())
            })
            .count();
        let idle_ctx = IdleHookCtx {
            session_id: session_id.clone(),
            outstanding_bg,
            injected_synthetics: Vec::new(),
        };
        if let Ok(after_idle) = state.plugins.hook_idle.run(idle_ctx)
            && !after_idle.injected_synthetics.is_empty()
        {
            for text in after_idle.injected_synthetics {
                let msg_id = MessageId::parse(&state.alloc_id("msg_syn")).expect("id hợp lệ");
                state.emit_durable(
                    session_id,
                    now_ms,
                    DurableEventKind::SyntheticRecorded {
                        msg_id,
                        text,
                        description: "experimental.idle hook".to_string(),
                    },
                    effects,
                );
            }
            begin_step(state, session_id, now_ms, effects);
            return;
        }

        settle_session_idle(state, session_id, IdleOutcome::Succeeded, now_ms, effects);
    }

    fn settle_session_idle(
        state: &mut CoreState,
        session_id: &SessionId,
        outcome: IdleOutcome,
        now_ms: u64,
        effects: &mut Vec<Effect>,
    ) {
        if let Some(sess) = state.sessions.get_mut(session_id) {
            sess.execution = None;
        }
        let msg_id = MessageId::parse(&state.alloc_id("msg_idle")).expect("id hợp lệ");
        state.emit_durable(
            session_id,
            now_ms,
            DurableEventKind::ExecutionSettled {
                msg_id,
                outcome: outcome.clone(),
            },
            effects,
        );

        // Nếu phiên này là subagent, đẩy báo cáo tổng hợp về hộp thư của phiên cha.
        if let Some((parent_id, call_id)) = state.subagent_parents.get(session_id).cloned() {
            let last_text = state
                .sessions
                .get(session_id)
                .and_then(|s| {
                    s.projection.messages.iter().rev().find_map(|m| {
                        if let SessionMessage::Assistant { parts, .. } = m {
                            let joined: String = parts
                                .iter()
                                .filter_map(|p| match p {
                                    AssistantPart::Text { text, .. } => Some(text.as_str()),
                                    _ => None,
                                })
                                .collect::<Vec<_>>()
                                .join("\n");
                            if joined.is_empty() {
                                None
                            } else {
                                Some(joined)
                            }
                        } else {
                            None
                        }
                    })
                })
                .unwrap_or_else(|| format!("Subagent finished with {:?}", outcome));
            let report_xml = format!(
                "<background-result kind=\"subagent\" session=\"{}\" call=\"{}\">\n{}\n</background-result>",
                session_id, call_id, last_text
            );
            effects.push(Effect::DeliverSubagentReport {
                parent_session: parent_id,
                child_session: session_id.clone(),
                report_xml,
            });
        }
    }

    struct ToolCallDispatch {
        call_id: CallId,
        tool_name: String,
        spec: ToolSpec,
        raw_input: String,
        tool_choice_none: bool,
        now_ms: u64,
    }

    fn dispatch_tool_call(
        state: &mut CoreState,
        session_id: &SessionId,
        msg_id: &MessageId,
        call: ToolCallDispatch,
        effects: &mut Vec<Effect>,
    ) {
        let ToolCallDispatch {
            call_id,
            tool_name,
            spec,
            raw_input,
            tool_choice_none,
            now_ms,
        } = call;
        if tool_choice_none {
            state.emit_durable(
                session_id,
                now_ms,
                DurableEventKind::ToolFailed {
                    msg_id: msg_id.clone(),
                    call_id,
                    error: "Tools are disabled after the maximum agent steps".to_string(),
                    recoverable: false,
                },
                effects,
            );
            return;
        }

        let agent_id = state
            .sessions
            .get(session_id)
            .map(|s| s.projection.agent.clone())
            .unwrap_or_default();

        // 1. Chạy hook Kleisli `tool.execute.before`.
        let before_ctx = ToolBeforeCtx {
            agent: agent_id.clone(),
            tool: tool_name.clone(),
            args: BTreeMap::from([("raw".to_string(), raw_input.clone())]),
        };
        if let Err(err) = state.plugins.hook_tool_before.run(before_ctx) {
            state.emit_durable(
                session_id,
                now_ms,
                DurableEventKind::ToolFailed {
                    msg_id: msg_id.clone(),
                    call_id,
                    error: err.message,
                    recoverable: true,
                },
                effects,
            );
            return;
        }

        // 2. Cập nhật bộ dò vòng lặp v1↔v2 `DoomLoopDetector`.
        let sig = DoomLoopDetector::signature(&tool_name, &raw_input);
        let is_doom = if let Some(sess) = state.sessions.get_mut(session_id) {
            sess.recent_tool_signatures.push(sig);
            DoomLoopDetector {
                threshold: state.doom_threshold,
            }
            .is_doom_loop(&sess.recent_tool_signatures)
        } else {
            false
        };

        let policy = effective_policy(state, session_id);
        let location_str = state
            .sessions
            .get(session_id)
            .and_then(|s| s.projection.location.as_ref())
            .map(|l| l.as_str().to_string())
            .unwrap_or_else(|| "/workspace".to_string());

        // 3. Nếu là `Shell`, quét tĩnh đóng an toàn `ShellScanner`.
        let mut perm_action = spec.action_name().to_string();
        let mut perm_resources = vec![spec.primary_resource()];
        let mut save_patterns = Vec::new();
        if let ToolSpec::Shell { command, cwd } = &spec {
            let workdir = if cwd.is_empty() {
                location_str.as_str()
            } else {
                cwd.as_str()
            };
            match shell_permission_requests(&policy, command, workdir, false) {
                Err(unverifiable) => {
                    state.emit_durable(
                        session_id,
                        now_ms,
                        DurableEventKind::ToolFailed {
                            msg_id: msg_id.clone(),
                            call_id,
                            error: unverifiable.to_string(),
                            recoverable: true,
                        },
                        effects,
                    );
                    return;
                }
                Ok(reqs) => {
                    if let Some(shell_req) = reqs.iter().find(|r| r.action == "shell") {
                        perm_resources = shell_req.resources.clone();
                        save_patterns = shell_req.save_patterns.clone();
                    }
                }
            }
        }

        let effect_verdict = if is_doom {
            perm_action = "doom_loop".to_string();
            PermEffect::Ask
        } else {
            let res_refs: Vec<&str> = perm_resources.iter().map(String::as_str).collect();
            let ic = ignores_case(
                &perm_action,
                perm_resources.first().map(String::as_str),
                false,
            );
            policy.evaluate_all(&perm_action, &res_refs, ic)
        };

        match effect_verdict {
            PermEffect::Deny => {
                let raw_err = format!(
                    "Permission denied for `{}` on {}",
                    perm_action,
                    perm_resources.join(", ")
                );
                let after = state
                    .plugins
                    .hook_tool_after
                    .run(ToolAfterCtx {
                        agent: agent_id,
                        tool: tool_name,
                        output: raw_err.clone(),
                        permission_blocked: true,
                    })
                    .map(|c| c.output)
                    .unwrap_or(raw_err);
                state.emit_durable(
                    session_id,
                    now_ms,
                    DurableEventKind::ToolFailed {
                        msg_id: msg_id.clone(),
                        call_id,
                        error: after,
                        recoverable: true,
                    },
                    effects,
                );
            }
            PermEffect::Ask => {
                let req_id = state.alloc_id("perm");
                let pending = PendingPermission {
                    request_id: req_id.clone(),
                    session_id: session_id.clone(),
                    msg_id: msg_id.clone(),
                    call_id: call_id.clone(),
                    action: perm_action.clone(),
                    resources: perm_resources.clone(),
                    save_patterns,
                    spec,
                };
                if let Some(slot) = state
                    .sessions
                    .get_mut(session_id)
                    .and_then(|s| s.execution.as_mut())
                {
                    slot.pending_tools.insert(call_id);
                    slot.pending_permissions
                        .insert(req_id.clone(), pending.clone());
                }
                effects.push(Effect::EmitBus(EphemeralEvent::PermissionAsked {
                    session_id: session_id.clone(),
                    request_id: req_id,
                    action: perm_action,
                    resource: perm_resources.join(", "),
                }));
                effects.push(Effect::RequestPermission(pending));
            }
            PermEffect::Allow => {
                execute_allowed_tool(state, session_id, msg_id, call_id, spec, now_ms, effects);
            }
        }
    }

    fn execute_allowed_tool(
        state: &mut CoreState,
        session_id: &SessionId,
        msg_id: &MessageId,
        call_id: CallId,
        spec: ToolSpec,
        now_ms: u64,
        effects: &mut Vec<Effect>,
    ) {
        if let ToolSpec::Subagent {
            target_session,
            agent,
            prompt,
        } = spec
        {
            let parent_depth = state
                .sessions
                .get(session_id)
                .map(|s| s.subagent_depth)
                .unwrap_or(0);
            let next_depth = parent_depth + 1;
            if next_depth > state.max_subagent_depth {
                state.emit_durable(
                    session_id,
                    now_ms,
                    DurableEventKind::ToolFailed {
                        msg_id: msg_id.clone(),
                        call_id,
                        error: format!(
                            "Subagent depth limit ({}) reached",
                            state.max_subagent_depth
                        ),
                        recoverable: true,
                    },
                    effects,
                );
                return;
            }
            let child_id = target_session.unwrap_or_else(|| {
                let raw = state.alloc_id("ses_sub");
                SessionId::parse(&raw).expect("id hợp lệ")
            });
            let location = state
                .sessions
                .get(session_id)
                .and_then(|s| s.projection.location.clone())
                .unwrap_or_else(|| LocationRef::parse("/workspace").expect("loc hợp lệ"));
            let model = state
                .sessions
                .get(session_id)
                .map(|s| s.projection.model.clone())
                .unwrap_or_else(|| "claude-sonnet-4".to_string());

            state
                .subagent_parents
                .insert(child_id.clone(), (session_id.clone(), call_id.clone()));
            if !state.sessions.contains_key(&child_id) {
                state.emit_durable(
                    &child_id,
                    now_ms,
                    DurableEventKind::SessionCreated {
                        location: location.clone(),
                        agent: agent.clone(),
                        model,
                    },
                    effects,
                );
                if let Some(child_sess) = state.sessions.get_mut(&child_id) {
                    child_sess.subagent_depth = next_depth;
                }
            }

            effects.push(Effect::SpawnSubagent {
                parent_session: session_id.clone(),
                child_session: child_id.clone(),
                location,
                agent,
                prompt,
                depth: next_depth,
            });
            state.emit_durable(
                session_id,
                now_ms,
                DurableEventKind::ToolSucceeded {
                    msg_id: msg_id.clone(),
                    call_id,
                    content: format!("{{\"sessionID\":\"{child_id}\",\"status\":\"running\"}}"),
                    truncated: false,
                    metadata: BTreeMap::from([("subagent_id".to_string(), child_id.to_string())]),
                },
                effects,
            );
            return;
        }

        if let Some(slot) = state
            .sessions
            .get_mut(session_id)
            .and_then(|s| s.execution.as_mut())
        {
            slot.pending_tools.insert(call_id.clone());
        }
        effects.push(Effect::ExecuteTool {
            session_id: session_id.clone(),
            msg_id: msg_id.clone(),
            call_id,
            spec,
        });
    }

    fn maybe_finish_step_after_tools(
        state: &mut CoreState,
        session_id: &SessionId,
        msg_id: &MessageId,
        effects: &mut Vec<Effect>,
    ) {
        let ready = state
            .sessions
            .get_mut(session_id)
            .and_then(|s| s.execution.as_mut())
            .is_some_and(|slot| {
                slot.active_msg_id.as_ref() == Some(msg_id)
                    && slot.step_finish.is_some()
                    && slot.pending_tools.is_empty()
                    && slot.pending_permissions.is_empty()
                    && !slot.awaiting_end_snapshot
            });
        if ready {
            if let Some(slot) = state
                .sessions
                .get_mut(session_id)
                .and_then(|s| s.execution.as_mut())
            {
                slot.awaiting_end_snapshot = true;
            }
            effects.push(Effect::CaptureSnapshot {
                session_id: session_id.clone(),
                msg_id: msg_id.clone(),
                is_start: false,
            });
        }
    }

    fn check_output_limit_streak(
        projection: &SessionProjection,
        current_finish: FinishReason,
    ) -> bool {
        if current_finish != FinishReason::Length {
            return false;
        }
        let mut recent: Vec<Option<FinishReason>> = projection
            .messages
            .iter()
            .rev()
            .filter_map(|m| match m {
                SessionMessage::User { .. } => Some(None),
                SessionMessage::Assistant { finish, .. } => Some(*finish),
                _ => None,
            })
            .take(3)
            .collect();
        if recent.len() < 3 {
            // Cần ít nhất 2 bước Assistant(Length) ngay trước + bước hiện tại = 3.
            // Lưu ý: lúc LlmStepFinished, StepEnded chưa push finish của bước hiện tại lên projection.
            recent = projection
                .messages
                .iter()
                .rev()
                .filter_map(|m| match m {
                    SessionMessage::User { .. } => Some(None),
                    SessionMessage::Assistant { finish, .. } => Some(*finish),
                    _ => None,
                })
                .take(2)
                .collect();
            return recent.len() == 2 && recent.iter().all(|f| *f == Some(FinishReason::Length));
        }
        false
    }

    /// Hàm chuyển trạng thái thuần hàm cốt lõi của toàn bộ OpenCode:
    /// `(CoreState, InputEvent) -> (CoreState, Vec<Effect>)`.
    pub fn step(mut state: CoreState, event: InputEvent) -> (CoreState, Vec<Effect>) {
        let mut effects = Vec::new();
        match event {
            InputEvent::CreateSession {
                session_id,
                location,
                agent,
                model,
                now_ms,
            } => {
                state.emit_durable(
                    &session_id,
                    now_ms,
                    DurableEventKind::SessionCreated {
                        location,
                        agent,
                        model,
                    },
                    &mut effects,
                );
            }
            InputEvent::EnqueuePrompt {
                session_id,
                msg_id,
                kind,
                delivery,
                wake,
                now_ms,
            } => {
                let enqueued_seq = state.next_event_seq.get(&session_id).copied().unwrap_or(0) + 1;
                let item = InboxItem {
                    id: msg_id,
                    session_id: session_id.clone(),
                    kind,
                    delivery,
                    enqueued_seq,
                };
                let check = state
                    .sessions
                    .get(&session_id)
                    .map(|s| s.projection.check_admission(&item))
                    .unwrap_or(Ok(AdmissionOutcome::Admitted));
                match check {
                    Ok(AdmissionOutcome::Admitted) => {
                        state.emit_durable(
                            &session_id,
                            now_ms,
                            DurableEventKind::InboxEnqueued { item },
                            &mut effects,
                        );
                        if wake {
                            let scope = match delivery {
                                Delivery::Steer => Promotable::Steer,
                                Delivery::Queue => Promotable::Input,
                            };
                            let (next_state, wake_eff) = step(
                                state,
                                InputEvent::WakeSession {
                                    session_id,
                                    scope,
                                    now_ms,
                                },
                            );
                            state = next_state;
                            effects.extend(wake_eff);
                        }
                    }
                    Ok(AdmissionOutcome::Deduplicated) | Err(_) => {}
                }
            }
            InputEvent::WakeSession {
                session_id,
                scope,
                now_ms,
            } => {
                if let Some(slot) = state
                    .sessions
                    .get_mut(&session_id)
                    .and_then(|s| s.execution.as_mut())
                {
                    let pw = match scope {
                        Promotable::Input => PendingWake::Input,
                        Promotable::Steer => PendingWake::Steer,
                    };
                    slot.pending_wake =
                        Some(slot.pending_wake.map_or(pw, |existing| existing.merge(pw)));
                    return (state, effects);
                }
                if let Some(sess) = state.sessions.get_mut(&session_id) {
                    sess.execution = Some(ExecutionSlot::new(scope));
                } else {
                    return (state, effects);
                }
                state.emit_durable(
                    &session_id,
                    now_ms,
                    DurableEventKind::ExecutionStarted {
                        claimed_at_ms: now_ms,
                    },
                    &mut effects,
                );
                advance_to_step(
                    &mut state,
                    &session_id,
                    Position::Fresh { forced: false },
                    true,
                    now_ms,
                    &mut effects,
                );
            }
            InputEvent::SnapshotCaptured {
                session_id,
                msg_id,
                is_start,
                tree,
                changed_files,
                now_ms,
            } => {
                if is_start {
                    if let Some(sess) = state.sessions.get_mut(&session_id)
                        && let Some(SessionMessage::Assistant {
                            snapshot: Some(snap),
                            ..
                        }) = sess
                            .projection
                            .messages
                            .iter_mut()
                            .find(|m| m.id() == &msg_id)
                    {
                        snap.start_tree = tree;
                    }
                } else {
                    let finish_opt = state
                        .sessions
                        .get(&session_id)
                        .and_then(|s| s.execution.as_ref())
                        .and_then(|ex| {
                            if ex.active_msg_id.as_ref() == Some(&msg_id) {
                                Some((ex.step_finish, ex.step_usage, ex.current_step, ex.stopping))
                            } else {
                                None
                            }
                        });
                    if let Some((Some(finish), usage, current_step, stopping)) = finish_opt {
                        state.emit_durable(
                            &session_id,
                            now_ms,
                            DurableEventKind::StepEnded {
                                msg_id: msg_id.clone(),
                                finish,
                                usage,
                                end_tree: Some(tree),
                                changed_files,
                            },
                            &mut effects,
                        );
                        if stopping {
                            return (state, effects);
                        }
                        if finish == FinishReason::Length {
                            let is_streak = state.sessions.get(&session_id).is_some_and(|s| {
                                // Đã có StepEnded của bước hiện tại, kiểm tra 3 bước Assistant liên tiếp FinishReason::Length.
                                let recent: Vec<Option<FinishReason>> = s
                                    .projection
                                    .messages
                                    .iter()
                                    .rev()
                                    .filter_map(|m| match m {
                                        SessionMessage::User { .. } => Some(None),
                                        SessionMessage::Assistant { finish, .. } => Some(*finish),
                                        _ => None,
                                    })
                                    .take(3)
                                    .collect();
                                recent.len() == 3
                                    && recent.iter().all(|f| *f == Some(FinishReason::Length))
                            });
                            if is_streak {
                                settle_session_idle(
                                    &mut state,
                                    &session_id,
                                    IdleOutcome::Failed(
                                        "Response still truncated after two output token limit continuations"
                                            .to_string(),
                                    ),
                                    now_ms,
                                    &mut effects,
                                );
                                return (state, effects);
                            }
                            let syn_id =
                                MessageId::parse(&state.alloc_id("msg_syn")).expect("id hợp lệ");
                            state.emit_durable(
                                &session_id,
                                now_ms,
                                DurableEventKind::SyntheticRecorded {
                                    msg_id: syn_id,
                                    text: CONTINUE_AFTER_OUTPUT_LIMIT.to_string(),
                                    description: "output-limit continuation".to_string(),
                                },
                                &mut effects,
                            );
                            advance_to_step(
                                &mut state,
                                &session_id,
                                Position::Continue { step: current_step },
                                false,
                                now_ms,
                                &mut effects,
                            );
                            return (state, effects);
                        }

                        let has_tools_or_steer = finish == FinishReason::ToolCalls
                            || state.sessions.get(&session_id).is_some_and(|s| {
                                s.projection
                                    .inbox
                                    .iter()
                                    .any(|i| i.delivery == Delivery::Steer)
                            });
                        let next_pos = if has_tools_or_steer {
                            Position::Continue { step: current_step }
                        } else {
                            Position::BetweenTurns
                        };
                        advance_to_step(
                            &mut state,
                            &session_id,
                            next_pos,
                            false,
                            now_ms,
                            &mut effects,
                        );
                    }
                }
            }
            InputEvent::LlmStepFinished {
                session_id,
                msg_id,
                text,
                reasoning,
                tool_calls,
                finish,
                usage,
                now_ms,
            } => {
                let Some(slot_info) = state
                    .sessions
                    .get(&session_id)
                    .and_then(|s| s.execution.as_ref())
                    .map(|ex| (ex.current_step, ex.stopping))
                else {
                    return (state, effects);
                };
                if slot_info.1 {
                    return (state, effects);
                }

                // Kiểm tra sớm chuỗi 3 bước Length liên tiếp trước khi phát tiếp.
                let streak_hit = state
                    .sessions
                    .get(&session_id)
                    .is_some_and(|s| check_output_limit_streak(&s.projection, finish));

                let mut ordinal = 0usize;
                if let Some(r_text) = reasoning {
                    state.emit_durable(
                        &session_id,
                        now_ms,
                        DurableEventKind::ReasoningEnded {
                            msg_id: msg_id.clone(),
                            ordinal,
                            text: r_text,
                            signature: None,
                        },
                        &mut effects,
                    );
                    ordinal += 1;
                }
                if !text.is_empty() {
                    state.emit_durable(
                        &session_id,
                        now_ms,
                        DurableEventKind::TextEnded {
                            msg_id: msg_id.clone(),
                            ordinal,
                            text,
                            native: true,
                        },
                        &mut effects,
                    );
                    ordinal += 1;
                }

                if streak_hit {
                    state.emit_durable(
                        &session_id,
                        now_ms,
                        DurableEventKind::StepEnded {
                            msg_id,
                            finish,
                            usage,
                            end_tree: None,
                            changed_files: Vec::new(),
                        },
                        &mut effects,
                    );
                    settle_session_idle(
                        &mut state,
                        &session_id,
                        IdleOutcome::Failed(
                            "Response still truncated after two output token limit continuations"
                                .to_string(),
                        ),
                        now_ms,
                        &mut effects,
                    );
                    return (state, effects);
                }

                let agent_id = state
                    .sessions
                    .get(&session_id)
                    .map(|s| s.projection.agent.clone())
                    .unwrap_or_default();
                let max_steps = state
                    .plugins
                    .agents
                    .get(&agent_id)
                    .and_then(|a| a.max_steps);
                let tool_choice_none = max_steps.is_some_and(|limit| slot_info.0 >= limit);

                if let Some(slot) = state
                    .sessions
                    .get_mut(&session_id)
                    .and_then(|s| s.execution.as_mut())
                {
                    slot.step_finish = Some(finish);
                    slot.step_usage = usage;
                }
                effects.push(Effect::EmitBus(EphemeralEvent::UsageUpdated {
                    session_id: session_id.clone(),
                    usage,
                }));

                for (call_id, tool_name, spec, raw_input) in tool_calls {
                    state.emit_durable(
                        &session_id,
                        now_ms,
                        DurableEventKind::ToolInputStarted {
                            msg_id: msg_id.clone(),
                            ordinal,
                            call_id: call_id.clone(),
                            tool: tool_name.clone(),
                        },
                        &mut effects,
                    );
                    ordinal += 1;
                    state.emit_durable(
                        &session_id,
                        now_ms,
                        DurableEventKind::ToolInputEnded {
                            msg_id: msg_id.clone(),
                            call_id: call_id.clone(),
                            raw_input: raw_input.clone(),
                            durable_data: None,
                        },
                        &mut effects,
                    );
                    dispatch_tool_call(
                        &mut state,
                        &session_id,
                        &msg_id,
                        ToolCallDispatch {
                            call_id,
                            tool_name,
                            spec,
                            raw_input,
                            tool_choice_none,
                            now_ms,
                        },
                        &mut effects,
                    );
                }

                maybe_finish_step_after_tools(&mut state, &session_id, &msg_id, &mut effects);
            }
            InputEvent::LlmContextOverflow {
                session_id,
                msg_id: _,
                estimated_tokens,
                now_ms,
            } => {
                let comp_id = MessageId::parse(&state.alloc_id("msg_cmp")).expect("id hợp lệ");
                let attempt = state
                    .sessions
                    .get_mut(&session_id)
                    .map(|s| {
                        let a = s.overflow_shrink_attempt;
                        s.overflow_shrink_attempt += 1;
                        a
                    })
                    .unwrap_or(0);
                let Some(target) = compaction::shrink_target(estimated_tokens, attempt) else {
                    settle_session_idle(
                        &mut state,
                        &session_id,
                        IdleOutcome::Failed(
                            "Compaction overflow shrink attempts exhausted".to_string(),
                        ),
                        now_ms,
                        &mut effects,
                    );
                    return (state, effects);
                };
                if let Some(slot) = state
                    .sessions
                    .get_mut(&session_id)
                    .and_then(|s| s.execution.as_mut())
                {
                    slot.awaiting_compaction_id = Some(comp_id.clone());
                }
                state.emit_durable(
                    &session_id,
                    now_ms,
                    DurableEventKind::CompactionStarted { msg_id: comp_id },
                    &mut effects,
                );
                effects.push(Effect::StartCompaction {
                    session_id,
                    manual: false,
                    target_tokens: target,
                });
            }
            InputEvent::ToolExecuted {
                session_id,
                msg_id,
                call_id,
                ok,
                output,
                truncated,
                spill_path,
                spill_full_text,
                touched_files,
                metadata,
                now_ms,
            } => {
                if let (Some(path), Some(full_text)) = (spill_path, spill_full_text) {
                    effects.push(Effect::SpillToolOutput { path, full_text });
                }
                if let Some(slot) = state
                    .sessions
                    .get_mut(&session_id)
                    .and_then(|s| s.execution.as_mut())
                {
                    slot.pending_tools.remove(&call_id);
                    for f in touched_files {
                        if !slot.step_changed_files.contains(&f) {
                            slot.step_changed_files.push(f);
                        }
                    }
                }
                if ok {
                    state.emit_durable(
                        &session_id,
                        now_ms,
                        DurableEventKind::ToolSucceeded {
                            msg_id: msg_id.clone(),
                            call_id,
                            content: output,
                            truncated,
                            metadata,
                        },
                        &mut effects,
                    );
                } else {
                    state.emit_durable(
                        &session_id,
                        now_ms,
                        DurableEventKind::ToolFailed {
                            msg_id: msg_id.clone(),
                            call_id,
                            error: output,
                            recoverable: true,
                        },
                        &mut effects,
                    );
                }
                maybe_finish_step_after_tools(&mut state, &session_id, &msg_id, &mut effects);
            }
            InputEvent::PermissionResolved {
                session_id,
                request_id,
                reply,
                now_ms,
            } => {
                let pending = state
                    .sessions
                    .get_mut(&session_id)
                    .and_then(|s| s.execution.as_mut())
                    .and_then(|ex| ex.pending_permissions.remove(&request_id));
                let Some(perm) = pending else {
                    return (state, effects);
                };

                match reply {
                    PermissionReply::Once => {
                        execute_allowed_tool(
                            &mut state,
                            &session_id,
                            &perm.msg_id,
                            perm.call_id,
                            perm.spec,
                            now_ms,
                            &mut effects,
                        );
                    }
                    PermissionReply::Always { pattern } => {
                        if let Some(loc) = state
                            .sessions
                            .get(&session_id)
                            .and_then(|s| s.projection.location.clone())
                        {
                            let entry = state.saved_policies.entry(loc).or_default();
                            *entry = std::mem::take(entry).override_with(vec![PermRule::new(
                                perm.action,
                                pattern,
                                PermEffect::Allow,
                            )]);
                        }
                        execute_allowed_tool(
                            &mut state,
                            &session_id,
                            &perm.msg_id,
                            perm.call_id,
                            perm.spec,
                            now_ms,
                            &mut effects,
                        );
                    }
                    PermissionReply::Reject {
                        feedback: Some(msg),
                    } => {
                        if let Some(slot) = state
                            .sessions
                            .get_mut(&session_id)
                            .and_then(|s| s.execution.as_mut())
                        {
                            slot.pending_tools.remove(&perm.call_id);
                        }
                        state.emit_durable(
                            &session_id,
                            now_ms,
                            DurableEventKind::ToolFailed {
                                msg_id: perm.msg_id.clone(),
                                call_id: perm.call_id,
                                error: format!("Permission rejected with correction: {msg}"),
                                recoverable: true,
                            },
                            &mut effects,
                        );
                        maybe_finish_step_after_tools(
                            &mut state,
                            &session_id,
                            &perm.msg_id,
                            &mut effects,
                        );
                    }
                    PermissionReply::Reject { feedback: None } => {
                        // Từ chối trơn -> hủy hợp tác toàn bộ bước, thất bại các công cụ dở dang và giải phóng claim.
                        let active_calls: Vec<CallId> = state
                            .sessions
                            .get_mut(&session_id)
                            .and_then(|s| s.execution.as_mut())
                            .map(|ex| {
                                ex.stopping = true;
                                ex.pending_permissions.clear();
                                ex.pending_tools.iter().cloned().collect()
                            })
                            .unwrap_or_default();
                        for cid in active_calls {
                            state.emit_durable(
                                &session_id,
                                now_ms,
                                DurableEventKind::ToolFailed {
                                    msg_id: perm.msg_id.clone(),
                                    call_id: cid,
                                    error: "Declined by user".to_string(),
                                    recoverable: false,
                                },
                                &mut effects,
                            );
                        }
                        effects.push(Effect::CancelActiveStep {
                            session_id: session_id.clone(),
                            reason: "user declined permission".to_string(),
                        });
                        settle_session_idle(
                            &mut state,
                            &session_id,
                            IdleOutcome::Interrupted("user declined permission".to_string()),
                            now_ms,
                            &mut effects,
                        );
                    }
                }
            }
            InputEvent::CompactionFinished {
                session_id,
                ok,
                summary,
                keep_id,
                recent_text,
                error,
                now_ms,
            } => {
                let comp_id = state
                    .sessions
                    .get_mut(&session_id)
                    .and_then(|s| s.execution.as_mut())
                    .and_then(|ex| ex.awaiting_compaction_id.take());
                let Some(comp_id) = comp_id else {
                    return (state, effects);
                };
                if ok {
                    if let Some(s) = state.sessions.get_mut(&session_id) {
                        s.overflow_shrink_attempt = 0;
                    }
                    state.emit_durable(
                        &session_id,
                        now_ms,
                        DurableEventKind::CompactionEnded {
                            msg_id: comp_id,
                            summary,
                            keep_id,
                            recent_text,
                        },
                        &mut effects,
                    );
                    begin_step(&mut state, &session_id, now_ms, &mut effects);
                } else {
                    state.emit_durable(
                        &session_id,
                        now_ms,
                        DurableEventKind::CompactionFailed {
                            msg_id: comp_id,
                            error: error.unwrap_or_else(|| "compaction failed".to_string()),
                        },
                        &mut effects,
                    );
                    settle_session_idle(
                        &mut state,
                        &session_id,
                        IdleOutcome::Failed("compaction failed".to_string()),
                        now_ms,
                        &mut effects,
                    );
                }
            }
            InputEvent::SubagentCompleted {
                child_session,
                summary,
                now_ms,
            } => {
                let Some((parent_id, call_id)) =
                    state.subagent_parents.get(&child_session).cloned()
                else {
                    return (state, effects);
                };
                let report = format!(
                    "<background-result kind=\"subagent\" session=\"{child_session}\" call=\"{call_id}\">\n{summary}\n</background-result>"
                );
                let msg_id = MessageId::parse(&state.alloc_id("msg_bg")).expect("id hợp lệ");
                let (next_state, effs) = step(
                    state,
                    InputEvent::EnqueuePrompt {
                        session_id: parent_id,
                        msg_id,
                        kind: InboxKind::Synthetic {
                            text: report,
                            description: format!("subagent {child_session} report"),
                        },
                        delivery: Delivery::Queue,
                        wake: true,
                        now_ms,
                    },
                );
                state = next_state;
                effects.extend(effs);
            }
            InputEvent::InterruptSession {
                session_id,
                reason,
                now_ms,
            } => {
                if let Some(slot) = state
                    .sessions
                    .get_mut(&session_id)
                    .and_then(|s| s.execution.as_mut())
                {
                    slot.stopping = true;
                    slot.pending_wake = None;
                } else {
                    return (state, effects);
                }
                effects.push(Effect::CancelActiveStep {
                    session_id: session_id.clone(),
                    reason: match reason {
                        StopIntent::User => "user interrupt".to_string(),
                        StopIntent::Shutdown => "server shutdown".to_string(),
                    },
                });
                match reason {
                    StopIntent::User => {
                        settle_session_idle(
                            &mut state,
                            &session_id,
                            IdleOutcome::Interrupted("user".to_string()),
                            now_ms,
                            &mut effects,
                        );
                    }
                    StopIntent::Shutdown => {
                        // Tắt êm bảo toàn `claimed_at_ms` trong projection và chỉ hạ execution cục bộ!
                        if let Some(s) = state.sessions.get_mut(&session_id) {
                            s.execution = None;
                        }
                    }
                }
            }
            InputEvent::ServerShutdown { now_ms } => {
                let active_ids: Vec<SessionId> = state
                    .sessions
                    .iter()
                    .filter(|(_, s)| s.execution.is_some())
                    .map(|(id, _)| id.clone())
                    .collect();
                for sid in active_ids {
                    let (next_state, effs) = step(
                        state,
                        InputEvent::InterruptSession {
                            session_id: sid,
                            reason: StopIntent::Shutdown,
                            now_ms,
                        },
                    );
                    state = next_state;
                    effects.extend(effs);
                }
            }
            InputEvent::BootRecover { now_ms } => {
                let claimed_ids: Vec<SessionId> = state
                    .sessions
                    .iter()
                    .filter(|(_, s)| s.projection.claimed_at_ms.is_some() && s.execution.is_none())
                    .map(|(id, _)| id.clone())
                    .collect();

                for sid in claimed_ids {
                    let current_attempts = state
                        .sessions
                        .get(&sid)
                        .map(|s| s.projection.resume_attempts)
                        .unwrap_or(0);
                    if current_attempts >= MAX_RESUME_ATTEMPTS {
                        settle_session_idle(
                            &mut state,
                            &sid,
                            IdleOutcome::Failed(
                                "Execution was interrupted repeatedly and will not be resumed automatically."
                                    .to_string(),
                            ),
                            now_ms,
                            &mut effects,
                        );
                        continue;
                    }
                    state.emit_durable(
                        &sid,
                        now_ms,
                        DurableEventKind::ResumeAttemptIncremented {
                            attempts: current_attempts + 1,
                        },
                        &mut effects,
                    );
                    // Khép lại các lời gọi công cụ còn treo dở trước khi sập bằng lỗi có thể hồi phục.
                    let dangling_tools: Vec<(MessageId, CallId)> = state
                        .sessions
                        .get(&sid)
                        .map(|s| {
                            s.projection
                                .messages
                                .iter()
                                .flat_map(|m| match m {
                                    SessionMessage::Assistant { id, parts, .. } => parts
                                        .iter()
                                        .filter_map(|p| match p {
                                            AssistantPart::Tool(st) if st.settled().is_none() => {
                                                Some((id.clone(), st.call_id().clone()))
                                            }
                                            _ => None,
                                        })
                                        .collect::<Vec<_>>(),
                                    _ => Vec::new(),
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    for (mid, cid) in dangling_tools {
                        state.emit_durable(
                            &sid,
                            now_ms,
                            DurableEventKind::ToolFailed {
                                msg_id: mid,
                                call_id: cid,
                                error: "Interrupted by server restart".to_string(),
                                recoverable: true,
                            },
                            &mut effects,
                        );
                    }
                    let syn_id = MessageId::parse(&state.alloc_id("msg_rec")).expect("id hợp lệ");
                    state.emit_durable(
                        &sid,
                        now_ms,
                        DurableEventKind::SyntheticRecorded {
                            msg_id: syn_id,
                            text: CONTINUE_AFTER_SERVER_RESTART.to_string(),
                            description: "server restart recovery".to_string(),
                        },
                        &mut effects,
                    );
                    if let Some(sess) = state.sessions.get_mut(&sid) {
                        sess.execution = Some(ExecutionSlot::new(Promotable::Input));
                    }
                    advance_to_step(
                        &mut state,
                        &sid,
                        Position::Fresh { forced: true },
                        true,
                        now_ms,
                        &mut effects,
                    );
                }
            }
            InputEvent::SwitchAgent {
                session_id,
                agent,
                now_ms,
            } => {
                if state.plugins.agents.contains_key(&agent) {
                    state.emit_durable(
                        &session_id,
                        now_ms,
                        DurableEventKind::AgentSelected { agent },
                        &mut effects,
                    );
                }
            }
        }
        (state, effects)
    }
}

// ============================================================================
// STEP 9: RANH GIỚI CLIENT/SERVER, CÔ LẬP LOCATION & SSE EVENTFEED HỮU HẠN
// ============================================================================

pub mod protocol {
    use super::coordinator::{CoreState, InputEvent, PermissionReply, StopIntent};
    use super::domain::{LocationRef, MessageId, SessionId, SessionMessage, UsageRecord};
    use super::event_log::{Delivery, InboxKind};
    use super::policy::Policy;
    use super::tools::model_tools;
    use std::collections::{BTreeMap, BTreeSet, VecDeque};
    use std::error::Error;
    use std::fmt;

    /// Dung lượng hàng đợi mặc định mỗi thuê bao SSE (`EventFeed.SubscriberCapacity = 4_096`).
    pub const SUBSCRIBER_CAPACITY: usize = 4_096;
    /// Chu kỳ phát nhịp tim SSE `: heartbeat\n\n` (15 giây = 15.000 ms).
    pub const HEARTBEAT_INTERVAL_MS: u64 = 15_000;

    /// Các lệnh ghi (CQRS Write Command) từ client gửi lên server qua `HttpApi`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum Command {
        /// Tạo phiên mới trong một `LocationRef`.
        CreateSession {
            /// ID phiên.
            session_id: SessionId,
            /// Thư mục làm việc.
            location: LocationRef,
            /// Tác tử mặc định.
            agent: String,
            /// Mô hình mặc định.
            model: String,
        },
        /// Gửi prompt vào hộp thư phiên.
        Prompt {
            /// ID phiên.
            session_id: SessionId,
            /// ID thông điệp.
            msg_id: MessageId,
            /// Nội dung chữ.
            text: String,
            /// Chế độ giao (`Steer` hay `Queue`).
            delivery: Delivery,
        },
        /// Trả lời yêu cầu phân quyền.
        ReplyPermission {
            /// ID phiên.
            session_id: SessionId,
            /// ID yêu cầu.
            request_id: String,
            /// Phản hồi.
            reply: PermissionReply,
        },
        /// Ngắt phiên.
        Interrupt {
            /// ID phiên.
            session_id: SessionId,
        },
        /// Đổi tác tử đang hoạt động.
        SwitchAgent {
            /// ID phiên.
            session_id: SessionId,
            /// Tác tử đích.
            agent: String,
        },
    }

    /// Chuyển đổi `Command` sang `InputEvent` của Lõi Thuần Hàm.
    pub fn command_to_input(cmd: Command, now_ms: u64) -> InputEvent {
        match cmd {
            Command::CreateSession {
                session_id,
                location,
                agent,
                model,
            } => InputEvent::CreateSession {
                session_id,
                location,
                agent,
                model,
                now_ms,
            },
            Command::Prompt {
                session_id,
                msg_id,
                text,
                delivery,
            } => InputEvent::EnqueuePrompt {
                session_id,
                msg_id,
                kind: InboxKind::User {
                    text,
                    files: Vec::new(),
                },
                delivery,
                wake: true,
                now_ms,
            },
            Command::ReplyPermission {
                session_id,
                request_id,
                reply,
            } => InputEvent::PermissionResolved {
                session_id,
                request_id,
                reply,
                now_ms,
            },
            Command::Interrupt { session_id } => InputEvent::InterruptSession {
                session_id,
                reason: StopIntent::User,
                now_ms,
            },
            Command::SwitchAgent { session_id, agent } => InputEvent::SwitchAgent {
                session_id,
                agent,
                now_ms,
            },
        }
    }

    /// Các truy vấn đọc (CQRS Read Query) bắt buộc kèm `LocationRef` để cô lập đa thuê bao.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum Query {
        /// Lấy tóm tắt trạng thái phiên.
        GetSession {
            /// ID phiên.
            session_id: SessionId,
            /// Location trên header `x-opencode-directory` / query.
            location: LocationRef,
        },
        /// Liệt kê thông điệp hiển thị của phiên.
        ListMessages {
            /// ID phiên.
            session_id: SessionId,
            /// Location xác thực.
            location: LocationRef,
        },
        /// Truy vấn tổng hợp sử dụng token & `PicoDollars`.
        GetUsage {
            /// ID phiên.
            session_id: SessionId,
            /// Location xác thực.
            location: LocationRef,
        },
        /// Liệt kê công cụ hiển thị với mô hình & chính sách hiện hành.
        ListVisibleTools {
            /// ID phiên.
            session_id: SessionId,
            /// Location xác thực.
            location: LocationRef,
            /// Cờ chế độ Code Mode đầy đủ.
            full_code_mode: bool,
        },
    }

    /// DTO tóm tắt phiên trả về cho client (tách khỏi nội tại `CoreState`).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct SessionSummaryDto {
        /// ID phiên.
        pub id: SessionId,
        /// Location hiện tại.
        pub location: LocationRef,
        /// Tiêu đề.
        pub title: String,
        /// Tác tử hiện tại.
        pub agent: String,
        /// Mô hình hiện tại.
        pub model: String,
        /// Tổng thông điệp đã chiếu.
        pub message_count: usize,
        /// Có đang giữ claim thực thi không.
        pub is_claimed: bool,
    }

    /// Kết quả truy vấn đọc trả về cho client.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum QueryResponse {
        /// Tóm tắt phiên.
        SessionSummary(SessionSummaryDto),
        /// Danh sách ID + loại thông điệp.
        Messages(Vec<String>),
        /// Tổng chi phí & token.
        Usage(UsageRecord),
        /// Tập công cụ hiển thị cho mô hình.
        VisibleTools(BTreeSet<String>),
    }

    /// Lỗi ranh giới giao thức / cô lập Location.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum ProtocolError {
        /// Không tìm thấy phiên.
        SessionNotFound(SessionId),
        /// Phiên thuộc Location khác — chặn rò rỉ xuyên dự án.
        LocationMismatch {
            /// Location yêu cầu.
            requested: LocationRef,
            /// Location sở hữu thực tế.
            actual: LocationRef,
        },
    }

    impl fmt::Display for ProtocolError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::SessionNotFound(id) => write!(f, "không tìm thấy phiên {id}"),
                Self::LocationMismatch { requested, actual } => {
                    write!(
                        f,
                        "cô lập Location: yêu cầu `{requested}` nhưng phiên thuộc `{actual}`"
                    )
                }
            }
        }
    }

    impl Error for ProtocolError {}

    /// Xử lý truy vấn đọc CQRS kèm kiểm tra ranh giới `LocationRef`.
    pub fn handle_query(state: &CoreState, query: Query) -> Result<QueryResponse, ProtocolError> {
        let (sid, req_loc) = match &query {
            Query::GetSession {
                session_id,
                location,
            }
            | Query::ListMessages {
                session_id,
                location,
            }
            | Query::GetUsage {
                session_id,
                location,
            }
            | Query::ListVisibleTools {
                session_id,
                location,
                ..
            } => (session_id, location),
        };
        let sess = state
            .sessions
            .get(sid)
            .ok_or_else(|| ProtocolError::SessionNotFound(sid.clone()))?;
        let actual_loc = sess
            .projection
            .location
            .clone()
            .unwrap_or_else(|| req_loc.clone());
        if &actual_loc != req_loc {
            return Err(ProtocolError::LocationMismatch {
                requested: req_loc.clone(),
                actual: actual_loc,
            });
        }

        match query {
            Query::GetSession { .. } => Ok(QueryResponse::SessionSummary(SessionSummaryDto {
                id: sid.clone(),
                location: actual_loc,
                title: sess.projection.title.clone(),
                agent: sess.projection.agent.clone(),
                model: sess.projection.model.clone(),
                message_count: sess.projection.messages.len(),
                is_claimed: sess.projection.claimed_at_ms.is_some(),
            })),
            Query::ListMessages { .. } => {
                let items = sess
                    .projection
                    .messages
                    .iter()
                    .map(|m| {
                        let kind = match m {
                            SessionMessage::User { .. } => "user",
                            SessionMessage::Assistant { .. } => "assistant",
                            SessionMessage::Synthetic { .. } => "synthetic",
                            SessionMessage::System { .. } => "system",
                            SessionMessage::Skill { .. } => "skill",
                            SessionMessage::Shell { .. } => "shell",
                            SessionMessage::Compaction { .. } => "compaction",
                            SessionMessage::Idle { .. } => "idle",
                            SessionMessage::AgentSwitched { .. } => "agent-switched",
                            SessionMessage::ModelSwitched { .. } => "model-switched",
                            SessionMessage::LocationSwitched { .. } => "location-switched",
                        };
                        format!("{}:{kind}:{}", m.seq(), m.id())
                    })
                    .collect();
                Ok(QueryResponse::Messages(items))
            }
            Query::GetUsage { .. } => Ok(QueryResponse::Usage(sess.projection.total_usage)),
            Query::ListVisibleTools { full_code_mode, .. } => {
                let agent_pol = state.plugins.agent_policy(&sess.projection.agent);
                let saved = state
                    .saved_policies
                    .get(&actual_loc)
                    .cloned()
                    .unwrap_or_else(Policy::empty);
                let combined = agent_pol.fallback_to(saved);
                let vis = model_tools(
                    state.models.get(&sess.projection.model),
                    &state.plugins.tools,
                    true,
                    full_code_mode,
                    &combined,
                );
                Ok(QueryResponse::VisibleTools(vis.visible))
            }
        }
    }

    // ------------------------------------------------------------------------
    // LUỒNG SSE EVENTFEED CÓ GIỚI HẠN DUNG LƯỢNG & BACKPRESSURE DROP
    // ------------------------------------------------------------------------

    /// Sự kiện công khai phát trên `Bus` tới các thuê bao SSE.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct PublicBusEvent {
        /// Số thứ tự phát.
        pub id: u64,
        /// Location phát sinh sự kiện.
        pub location: LocationRef,
        /// Location thứ hai (dùng khi `session.moved` cần giao tới cả Location cũ và mới).
        pub also_location: Option<LocationRef>,
        /// Tên loại sự kiện (vd. `"session.text.delta"`, `"session.step.ended"`).
        pub event_type: String,
        /// Tải trọng JSON rút gọn.
        pub payload_json: String,
    }

    /// Lỗi tràn bộ đệm thuê bao chậm (`EventFeed.SubscriberOverflow`).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum EventFeedError {
        /// Thuê bao vượt ngưỡng `capacity` nên bị ngắt để bảo vệ hệ thống.
        SubscriberOverflow {
            /// ID luồng thuê bao.
            subscriber_id: String,
            /// Dung lượng tối đa.
            capacity: usize,
        },
        /// Không tìm thấy thuê bao.
        UnknownSubscriber(String),
    }

    impl fmt::Display for EventFeedError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::SubscriberOverflow {
                    subscriber_id,
                    capacity,
                } => write!(
                    f,
                    "thuê bao SSE `{subscriber_id}` bị ngắt vì tràn bộ đệm {capacity}"
                ),
                Self::UnknownSubscriber(id) => write!(f, "không thấy thuê bao `{id}`"),
            }
        }
    }

    impl Error for EventFeedError {}

    #[derive(Debug, Clone)]
    struct SubscriberQueue {
        capacity: usize,
        location_filter: Option<LocationRef>,
        type_filter: Option<BTreeSet<String>>,
        buffer: VecDeque<String>,
        overflowed: bool,
    }

    /// Bộ ghép kênh SSE giới hạn bộ nhớ theo từng thuê bao (`EventFeed.Service`).
    #[derive(Debug, Clone, Default)]
    pub struct EventFeed {
        subscribers: BTreeMap<String, SubscriberQueue>,
        last_heartbeat_ms: u64,
    }

    impl EventFeed {
        /// Tạo mới.
        pub fn new() -> Self {
            Self::default()
        }

        /// Đóng gói khung SSE chuẩn `data: <json>\n\n`.
        pub fn frame_event(ev: &PublicBusEvent) -> String {
            format!(
                "data: {{\"id\":{},\"type\":\"{}\",\"location\":\"{}\",\"payload\":{}}}\n\n",
                ev.id, ev.event_type, ev.location, ev.payload_json
            )
        }

        /// Mở luồng thuê bao mới: đẩy ngay sự kiện bắt tay `server.connected` kèm UUID luồng.
        pub fn subscribe(
            &mut self,
            stream_id: impl Into<String>,
            capacity: usize,
            location_filter: Option<LocationRef>,
            type_filter: Option<BTreeSet<String>>,
        ) {
            let id = stream_id.into();
            let mut buffer = VecDeque::new();
            buffer.push_back(format!(
                "data: {{\"type\":\"server.connected\",\"stream_id\":\"{id}\"}}\n\n"
            ));
            self.subscribers.insert(
                id,
                SubscriberQueue {
                    capacity: capacity.max(1),
                    location_filter,
                    type_filter,
                    buffer,
                    overflowed: false,
                },
            );
        }

        /// Đẩy sự kiện tới các thuê bao phù hợp; thuê bao đầy bị đánh dấu `overflowed` mà không chặn thuê bao khác!
        pub fn publish(&mut self, ev: &PublicBusEvent) {
            let encoded = Self::frame_event(ev);
            for sub in self.subscribers.values_mut() {
                if sub.overflowed {
                    continue;
                }
                if let Some(ref loc) = sub.location_filter {
                    let matches_loc = &ev.location == loc
                        || ev.also_location.as_ref().is_some_and(|alt| alt == loc);
                    if !matches_loc {
                        continue;
                    }
                }
                if let Some(ref types) = sub.type_filter
                    && !types.contains(&ev.event_type)
                {
                    continue;
                }
                if sub.buffer.len() >= sub.capacity {
                    sub.overflowed = true;
                    sub.buffer.clear();
                } else {
                    sub.buffer.push_back(encoded.clone());
                }
            }
        }

        /// Chèn nhịp tim `: heartbeat\n\n` nếu đã qua đủ 15 giây ảo (`HEARTBEAT_INTERVAL_MS`).
        pub fn tick_heartbeat(&mut self, now_ms: u64) -> bool {
            if now_ms.saturating_sub(self.last_heartbeat_ms) < HEARTBEAT_INTERVAL_MS {
                return false;
            }
            self.last_heartbeat_ms = now_ms;
            for sub in self.subscribers.values_mut() {
                if sub.overflowed {
                    continue;
                }
                if sub.buffer.len() >= sub.capacity {
                    sub.overflowed = true;
                    sub.buffer.clear();
                } else {
                    sub.buffer.push_back(": heartbeat\n\n".to_string());
                }
            }
            true
        }

        /// Rút toàn bộ khung SSE chờ đọc của một thuê bao (trả `SubscriberOverflow` nếu đã tràn).
        pub fn drain_frames(&mut self, stream_id: &str) -> Result<Vec<String>, EventFeedError> {
            let sub = self
                .subscribers
                .get_mut(stream_id)
                .ok_or_else(|| EventFeedError::UnknownSubscriber(stream_id.to_string()))?;
            if sub.overflowed {
                let cap = sub.capacity;
                self.subscribers.remove(stream_id);
                return Err(EventFeedError::SubscriberOverflow {
                    subscriber_id: stream_id.to_string(),
                    capacity: cap,
                });
            }
            Ok(sub.buffer.drain(..).collect())
        }

        /// Số thuê bao còn khỏe mạnh (chưa tràn).
        pub fn active_subscriber_count(&self) -> usize {
            self.subscribers.values().filter(|s| !s.overflowed).count()
        }
    }
}

// ============================================================================
// STEP 10: VỎ MỆNH LỆNH TẤT ĐỊNH (`MockRuntime`), KỊCH BẢN & BỘ KIỂM THỬ LUẬT FP
// ============================================================================

pub mod runtime {
    use super::compaction::{self, SHRINK_STEPS};
    use super::coordinator::{CoreState, Effect, InputEvent, PermissionReply, step};
    use super::domain::{
        CallId, FinishReason, LocationRef, ModelCostRates, PicoDollars, SessionId, SessionMessage,
        TokenUsage, UsageRecord,
    };
    use super::event_log::{DurableEventKind, EphemeralEvent};
    use super::plugin::{PluginManager, builtin_plugins};
    use super::protocol::{EventFeed, PublicBusEvent, SUBSCRIBER_CAPACITY};
    use super::snapshot::{MockVfs, TreeStore};
    use super::tools::{
        DEFAULT_MAX_BYTES, DEFAULT_MAX_LINES, ModelSpec, ToolSpec, apply_tool_on_vfs,
        truncate_tool_output,
    };
    use std::collections::{BTreeMap, VecDeque};

    /// Kịch bản phản hồi LLM giả lập theo từng `(session_id, step_num)`.
    #[derive(Debug, Clone)]
    pub enum MockLlmScript {
        /// Phản hồi bình thường kèm danh sách công cụ cần gọi.
        Respond {
            /// Đoạn suy luận tùy chọn.
            reasoning: Option<String>,
            /// Văn bản trả lời.
            text: String,
            /// Danh sách cuộc gọi công cụ.
            tool_calls: Vec<(CallId, ToolSpec, String)>,
            /// Lý do dừng.
            finish: FinishReason,
            /// Số lượng token của bước.
            tokens: TokenUsage,
        },
        /// Giả lập lỗi tràn ngữ cảnh từ nhà cung cấp (`context-overflow`).
        Overflow {
            /// Kích thước ước tính bị từ chối.
            estimated_tokens: usize,
        },
    }

    /// Bộ thực thi vỏ mệnh lệnh tất định 100% offline cho Lõi Thuần Hàm `step()`.
    pub struct MockRuntime {
        /// Trạng thái lõi hiện hành.
        pub state: CoreState,
        /// Hệ thống tệp ảo theo từng `LocationRef`.
        pub vfs_by_location: BTreeMap<LocationRef, MockVfs>,
        /// Kho cây Merkle bóng cô lập theo từng `LocationRef`.
        pub tree_stores: BTreeMap<LocationRef, TreeStore>,
        /// Bộ phát sự kiện SSE hữu hạn.
        pub event_feed: EventFeed,
        /// Kho lưu các đầu ra công cụ vượt ngưỡng (`SpillToolOutput`).
        pub spilled_outputs: BTreeMap<String, String>,
        /// Đồng hồ ảo đơn điệu (ms).
        pub clock_ms: u64,
        /// Bộ đếm sự kiện bus công khai.
        pub bus_seq: u64,
        /// Kịch bản phản hồi LLM theo `(session_id, step_num)`.
        pub llm_scripts: BTreeMap<(SessionId, usize), MockLlmScript>,
        /// Phản hồi cấp quyền tự động theo key `"action:resource"` hoặc `"*"`.
        pub scripted_permissions: BTreeMap<String, PermissionReply>,
        /// Kịch bản nén ngữ cảnh theo `SessionId` (hỗ trợ mô phỏng lỗi overflow để kích hoạt `SHRINK_STEPS`).
        pub compaction_scripts: BTreeMap<SessionId, Vec<Result<String, String>>>,
        /// Kịch bản đầu ra shell.
        pub shell_outputs: BTreeMap<String, String>,
        /// Kho kỹ năng giả lập.
        pub skills: BTreeMap<String, String>,
        /// Kịch bản phản hồi của subagent khi được khởi chạy.
        pub subagent_summaries: BTreeMap<String, String>,
        /// Giới hạn cắt đầu ra công cụ (dễ thu nhỏ trong test).
        pub tool_max_lines: usize,
        /// Giới hạn byte đầu ra công cụ.
        pub tool_max_bytes: usize,
    }

    impl MockRuntime {
        /// Tạo runtime chuẩn với 7 tác tử tích hợp và danh mục mô hình mẫu.
        pub fn new(initial_loc: LocationRef, initial_vfs: MockVfs) -> Self {
            let mut pm = PluginManager::new();
            let _ = pm.reload_plugins(builtin_plugins());
            let plugins = pm.materialize();

            let claude = ModelSpec {
                id: "claude-sonnet-4".to_string(),
                model_id: "claude-sonnet-4-20250514".to_string(),
                context_window: 200_000,
                max_output: 16_000,
                native_compaction: false,
                cost_rates: ModelCostRates {
                    input_per_m: 3 * PicoDollars::ONE_USD,
                    output_per_m: 15 * PicoDollars::ONE_USD,
                    reasoning_per_m: 15 * PicoDollars::ONE_USD,
                    cache_read_per_m: 300_000_000_000,
                    cache_write_per_m: 3_750_000_000_000,
                },
            };
            let gpt5 = ModelSpec {
                id: "gpt-5.2".to_string(),
                model_id: "gpt-5.2-codex".to_string(),
                context_window: 256_000,
                max_output: 32_000,
                native_compaction: true,
                cost_rates: claude.cost_rates,
            };

            let models = BTreeMap::from([(claude.id.clone(), claude), (gpt5.id.clone(), gpt5)]);

            let mut vfs_by_location = BTreeMap::new();
            vfs_by_location.insert(initial_loc.clone(), initial_vfs);
            let mut tree_stores = BTreeMap::new();
            tree_stores.insert(initial_loc, TreeStore::new());

            let mut event_feed = EventFeed::new();
            event_feed.subscribe("default-sse", SUBSCRIBER_CAPACITY, None, None);

            Self {
                state: CoreState::new(plugins, models),
                vfs_by_location,
                tree_stores,
                event_feed,
                spilled_outputs: BTreeMap::new(),
                clock_ms: 1_700_000_000_000,
                bus_seq: 0,
                llm_scripts: BTreeMap::new(),
                scripted_permissions: BTreeMap::new(),
                compaction_scripts: BTreeMap::new(),
                shell_outputs: BTreeMap::new(),
                skills: BTreeMap::new(),
                subagent_summaries: BTreeMap::new(),
                tool_max_lines: DEFAULT_MAX_LINES,
                tool_max_bytes: DEFAULT_MAX_BYTES,
            }
        }

        fn session_location(&self, session_id: &SessionId) -> LocationRef {
            self.state
                .sessions
                .get(session_id)
                .and_then(|s| s.projection.location.clone())
                .unwrap_or_else(|| LocationRef::parse("/workspace").expect("loc hợp lệ"))
        }

        fn emit_public_event(
            &mut self,
            location: LocationRef,
            also_location: Option<LocationRef>,
            event_type: &str,
            payload_json: String,
        ) {
            self.bus_seq += 1;
            self.event_feed.publish(&PublicBusEvent {
                id: self.bus_seq,
                location,
                also_location,
                event_type: event_type.to_string(),
                payload_json,
            });
        }

        /// Gửi một sự kiện đầu vào vào lõi và chạy hết vòng phản hồi hiệu ứng một cách tất định.
        pub fn dispatch(&mut self, initial: InputEvent) {
            let mut queue: VecDeque<InputEvent> = VecDeque::from([initial]);
            let mut safety_guard = 0usize;

            while let Some(ev) = queue.pop_front() {
                safety_guard += 1;
                if safety_guard > 2_000 {
                    break;
                }
                self.clock_ms += 10;
                let taken = std::mem::replace(
                    &mut self.state,
                    CoreState::new(Default::default(), BTreeMap::new()),
                );
                let (next_state, effects) = step(taken, ev);
                self.state = next_state;

                for eff in effects {
                    self.execute_effect(eff, &mut queue);
                }
            }
        }

        fn execute_effect(&mut self, eff: Effect, queue: &mut VecDeque<InputEvent>) {
            let now = self.clock_ms;
            match eff {
                Effect::PersistEvent(durable) => {
                    let loc = self.session_location(&durable.aggregate_id);
                    let (ev_name, also_loc) = match &durable.kind {
                        DurableEventKind::SessionCreated { .. } => ("session.created", None),
                        DurableEventKind::SessionMoved { to } => {
                            ("session.moved", Some(to.clone()))
                        }
                        DurableEventKind::StepStarted { .. } => ("session.step.started", None),
                        DurableEventKind::StepEnded { .. } => ("session.step.ended", None),
                        DurableEventKind::ToolSucceeded { .. } => ("session.tool.success", None),
                        DurableEventKind::ToolFailed { .. } => ("session.tool.failed", None),
                        DurableEventKind::ExecutionSettled { .. } => ("session.idle", None),
                        _ => ("session.durable", None),
                    };
                    self.emit_public_event(
                        loc,
                        also_loc,
                        ev_name,
                        format!(
                            "{{\"seq\":{},\"session\":\"{}\"}}",
                            durable.seq, durable.aggregate_id
                        ),
                    );
                }
                Effect::EmitBus(eph) => {
                    let (sid, ev_type) = match &eph {
                        EphemeralEvent::TextDelta { session_id, .. } => {
                            (session_id, "session.text.delta")
                        }
                        EphemeralEvent::ReasoningDelta { session_id, .. } => {
                            (session_id, "session.reasoning.delta")
                        }
                        EphemeralEvent::ToolInputDelta { session_id, .. } => {
                            (session_id, "session.tool.input.delta")
                        }
                        EphemeralEvent::ToolProgress { session_id, .. } => {
                            (session_id, "session.tool.progress")
                        }
                        EphemeralEvent::PermissionAsked { session_id, .. } => {
                            (session_id, "permission.asked")
                        }
                        EphemeralEvent::CompactionDelta { session_id, .. } => {
                            (session_id, "session.compaction.delta")
                        }
                        EphemeralEvent::UsageUpdated { session_id, .. } => {
                            (session_id, "session.usage.updated")
                        }
                    };
                    let loc = self.session_location(sid);
                    self.emit_public_event(
                        loc,
                        None,
                        ev_type,
                        format!("{{\"session\":\"{sid}\"}}"),
                    );
                }
                Effect::CaptureSnapshot {
                    session_id,
                    msg_id,
                    is_start,
                } => {
                    let loc = self.session_location(&session_id);
                    let vfs = self.vfs_by_location.get(&loc).cloned().unwrap_or_default();
                    let store = self.tree_stores.entry(loc).or_default();
                    let tree = store.capture(&vfs, &[".git/**", "target/**"]);

                    let changed_files = if is_start {
                        Vec::new()
                    } else {
                        self.state
                            .sessions
                            .get(&session_id)
                            .and_then(|s| s.execution.as_ref())
                            .map(|ex| ex.step_changed_files.clone())
                            .unwrap_or_default()
                    };

                    queue.push_back(InputEvent::SnapshotCaptured {
                        session_id,
                        msg_id,
                        is_start,
                        tree,
                        changed_files,
                        now_ms: now + 1,
                    });
                }
                Effect::StartLlmStep {
                    session_id,
                    msg_id,
                    model,
                    step_num,
                    ..
                } => {
                    let rates = self
                        .state
                        .models
                        .get(&model)
                        .map(|m| m.cost_rates)
                        .unwrap_or(ModelCostRates {
                            input_per_m: 3 * PicoDollars::ONE_USD,
                            output_per_m: 15 * PicoDollars::ONE_USD,
                            reasoning_per_m: 15 * PicoDollars::ONE_USD,
                            cache_read_per_m: 300_000_000_000,
                            cache_write_per_m: 3_750_000_000_000,
                        });
                    let script = self
                        .llm_scripts
                        .get(&(session_id.clone(), step_num))
                        .cloned()
                        .unwrap_or(MockLlmScript::Respond {
                            reasoning: None,
                            text: format!("Completed step {step_num} for {session_id}"),
                            tool_calls: Vec::new(),
                            finish: FinishReason::Stop,
                            tokens: TokenUsage {
                                input: 200,
                                output: 40,
                                reasoning: 0,
                                cache_read: 100,
                                cache_write: 0,
                            },
                        });
                    match script {
                        MockLlmScript::Overflow { estimated_tokens } => {
                            queue.push_back(InputEvent::LlmContextOverflow {
                                session_id,
                                msg_id,
                                estimated_tokens,
                                now_ms: now + 2,
                            });
                        }
                        MockLlmScript::Respond {
                            reasoning,
                            text,
                            tool_calls,
                            finish,
                            tokens,
                        } => {
                            let formatted_calls = tool_calls
                                .into_iter()
                                .map(|(cid, spec, raw)| {
                                    let name = spec.action_name().to_string();
                                    (cid, name, spec, raw)
                                })
                                .collect();
                            queue.push_back(InputEvent::LlmStepFinished {
                                session_id,
                                msg_id,
                                text,
                                reasoning,
                                tool_calls: formatted_calls,
                                finish,
                                usage: UsageRecord::from_tokens(tokens, &rates),
                                now_ms: now + 2,
                            });
                        }
                    }
                }
                Effect::ExecuteTool {
                    session_id,
                    msg_id,
                    call_id,
                    spec,
                } => {
                    let loc = self.session_location(&session_id);
                    let vfs = self.vfs_by_location.get(&loc).cloned().unwrap_or_default();
                    let spill_path = format!(".opencode/tool-output/tool_{call_id}");
                    match apply_tool_on_vfs(&vfs, &spec, &self.shell_outputs, &self.skills) {
                        Ok((next_vfs, raw_out, touched)) => {
                            self.vfs_by_location.insert(loc, next_vfs);
                            let trunc = truncate_tool_output(
                                &raw_out,
                                self.tool_max_lines,
                                self.tool_max_bytes,
                                &spill_path,
                            );
                            let (sp_path, sp_full) = match trunc.spill {
                                Some(s) => (Some(s.path), Some(s.full_text)),
                                None => (None, None),
                            };
                            queue.push_back(InputEvent::ToolExecuted {
                                session_id,
                                msg_id,
                                call_id,
                                ok: true,
                                output: trunc.text,
                                truncated: trunc.truncated,
                                spill_path: sp_path,
                                spill_full_text: sp_full,
                                touched_files: touched,
                                metadata: BTreeMap::new(),
                                now_ms: now + 3,
                            });
                        }
                        Err(err_msg) => {
                            queue.push_back(InputEvent::ToolExecuted {
                                session_id,
                                msg_id,
                                call_id,
                                ok: false,
                                output: err_msg,
                                truncated: false,
                                spill_path: None,
                                spill_full_text: None,
                                touched_files: Vec::new(),
                                metadata: BTreeMap::new(),
                                now_ms: now + 3,
                            });
                        }
                    }
                }
                Effect::SpillToolOutput { path, full_text } => {
                    self.spilled_outputs.insert(path, full_text);
                }
                Effect::RequestPermission(perm) => {
                    let specific_key = format!(
                        "{}:{}",
                        perm.action,
                        perm.resources.first().map(String::as_str).unwrap_or("*")
                    );
                    if let Some(reply) = self
                        .scripted_permissions
                        .get(&specific_key)
                        .or_else(|| self.scripted_permissions.get(&perm.action))
                        .or_else(|| self.scripted_permissions.get("*"))
                        .cloned()
                    {
                        queue.push_back(InputEvent::PermissionResolved {
                            session_id: perm.session_id,
                            request_id: perm.request_id,
                            reply,
                            now_ms: now + 3,
                        });
                    }
                }
                Effect::SpawnSubagent {
                    child_session,
                    agent,
                    prompt,
                    ..
                } => {
                    if let Some(summary) = self.subagent_summaries.get(&agent).cloned() {
                        queue.push_back(InputEvent::SubagentCompleted {
                            child_session,
                            summary: format!("{summary} (task: {prompt})"),
                            now_ms: now + 4,
                        });
                    }
                }
                Effect::DeliverSubagentReport { .. } => {}
                Effect::StartCompaction {
                    session_id,
                    manual: _,
                    target_tokens,
                } => {
                    let msgs = self
                        .state
                        .sessions
                        .get(&session_id)
                        .map(|s| s.projection.messages.clone())
                        .unwrap_or_default();
                    let script = self.compaction_scripts.get_mut(&session_id).and_then(|v| {
                        if v.is_empty() {
                            None
                        } else {
                            Some(v.remove(0))
                        }
                    });
                    match script {
                        Some(Err(_overflow_err)) => {
                            // Thử thu gọn qua `flatten_and_drop_oldest` & `SHRINK_STEPS`!
                            let mut succeeded_pruned = None;
                            for attempt_idx in 0..SHRINK_STEPS.len() {
                                if let Some(goal) =
                                    compaction::shrink_target(target_tokens, attempt_idx)
                                    && let Some(pruned) =
                                        compaction::flatten_and_drop_oldest(&msgs, 50, goal, 120)
                                {
                                    succeeded_pruned = Some((goal, pruned));
                                    break;
                                }
                            }
                            if let Some((goal, pruned)) = succeeded_pruned {
                                let keep_id = msgs
                                    .iter()
                                    .rev()
                                    .find(|m| matches!(m, SessionMessage::User { .. }))
                                    .map(|m| m.id().clone());
                                queue.push_back(InputEvent::CompactionFinished {
                                    session_id,
                                    ok: true,
                                    summary: format!(
                                        "## Objective\nCompacted to <= {goal} tokens (omitted {} exchanges)\n{}",
                                        pruned.omitted_exchanges, pruned.text
                                    ),
                                    keep_id,
                                    recent_text: String::new(),
                                    error: None,
                                    now_ms: now + 5,
                                });
                            } else {
                                queue.push_back(InputEvent::CompactionFinished {
                                    session_id,
                                    ok: false,
                                    summary: String::new(),
                                    keep_id: None,
                                    recent_text: String::new(),
                                    error: Some(
                                        "Unable to shrink transcript within budget".to_string(),
                                    ),
                                    now_ms: now + 5,
                                });
                            }
                        }
                        Some(Ok(summary)) => {
                            let keep_id = msgs.last().map(|m| m.id().clone());
                            queue.push_back(InputEvent::CompactionFinished {
                                session_id,
                                ok: true,
                                summary,
                                keep_id,
                                recent_text: "recent tail".to_string(),
                                error: None,
                                now_ms: now + 5,
                            });
                        }
                        None => {
                            let keep_id = msgs.last().map(|m| m.id().clone());
                            queue.push_back(InputEvent::CompactionFinished {
                                session_id,
                                ok: true,
                                summary: "## Objective\nAuto-compacted checkpoint".to_string(),
                                keep_id,
                                recent_text: String::new(),
                                error: None,
                                now_ms: now + 5,
                            });
                        }
                    }
                }
                Effect::GenerateTitle { session_id } => {
                    if let Some(sess) = self.state.sessions.get_mut(&session_id) {
                        sess.projection.title = "OpenCode Core Implementation".to_string();
                    }
                }
                Effect::CancelActiveStep { session_id, .. } => {
                    let loc = self.session_location(&session_id);
                    self.emit_public_event(
                        loc,
                        None,
                        "session.execution.interrupted",
                        format!("{{\"session\":\"{session_id}\"}}"),
                    );
                }
            }
        }
    }
}

// ============================================================================
// HÀM MAIN: 6 KỊCH BẢN CHẠY END-TO-END TẤT ĐỊNH (ZERO MẠNG / ZERO ĐĨA THẬT)
// ============================================================================

fn main() {
    use coordinator::PermissionReply;
    use domain::{CallId, LocationRef, MessageId, SessionId, SessionMessage, TokenUsage};
    use event_log::{Delivery, InboxKind};
    use plugin::{PluginManager, builtin_plugins};
    use policy::{PermEffect, PermRule, Policy, wildcard_match};
    use protocol::{Query, QueryResponse, handle_query};
    use runtime::{MockLlmScript, MockRuntime};
    use snapshot::{MockVfs, RevertSession};
    use tools::ToolSpec;

    let loc = LocationRef::parse("/workspace/demo-app").expect("location hợp lệ");
    let vfs0 = MockVfs::new()
        .with_file(
            "src/lib.rs",
            "pub fn greet() -> &'static str {\r\n    “hello”\r\n}\r\n",
        )
        .with_file(".opencode/plan/roadmap.md", "# Draft Plan\n");

    let mut rt = MockRuntime::new(loc.clone(), vfs0);

    // Kịch bản 1: Build coding session — Tier 2 Unicode normalize + giữ CRLF + Snapshot + Usage
    let ses1 = SessionId::parse("ses_build_01").expect("id hợp lệ");
    rt.llm_scripts.insert(
        (ses1.clone(), 1),
        MockLlmScript::Respond {
            reasoning: Some("Normalize smart quotes and return hi".to_string()),
            text: "Editing src/lib.rs now.".to_string(),
            tool_calls: vec![(
                CallId::parse("call_edit_1").expect("id"),
                ToolSpec::Edit {
                    path: "src/lib.rs".to_string(),
                    old_string: "    \"hello\"\n".to_string(),
                    new_string: "    \"xin chào\"\n".to_string(),
                    replace_all: false,
                },
                "{\"path\":\"src/lib.rs\"}".to_string(),
            )],
            finish: domain::FinishReason::ToolCalls,
            tokens: TokenUsage {
                input: 1_200,
                output: 120,
                reasoning: 40,
                cache_read: 800,
                cache_write: 0,
            },
        },
    );
    rt.llm_scripts.insert(
        (ses1.clone(), 2),
        MockLlmScript::Respond {
            reasoning: None,
            text: "Updated src/lib.rs cleanly while preserving CRLF.".to_string(),
            tool_calls: Vec::new(),
            finish: domain::FinishReason::Stop,
            tokens: TokenUsage {
                input: 400,
                output: 50,
                reasoning: 0,
                cache_read: 1_200,
                cache_write: 0,
            },
        },
    );

    rt.dispatch(coordinator::InputEvent::CreateSession {
        session_id: ses1.clone(),
        location: loc.clone(),
        agent: "build".to_string(),
        model: "claude-sonnet-4".to_string(),
        now_ms: 100,
    });
    rt.dispatch(coordinator::InputEvent::EnqueuePrompt {
        session_id: ses1.clone(),
        msg_id: MessageId::parse("msg_u1").expect("id"),
        kind: InboxKind::User {
            text: "Update greet() in src/lib.rs".to_string(),
            files: vec!["src/lib.rs".to_string()],
        },
        delivery: Delivery::Queue,
        wake: true,
        now_ms: 110,
    });

    let lib_after = rt.vfs_by_location[&loc].get("src/lib.rs").unwrap_or("");
    let crlf_kept = lib_after.contains("\r\n");
    let usage = match handle_query(
        &rt.state,
        Query::GetUsage {
            session_id: ses1.clone(),
            location: loc.clone(),
        },
    )
    .expect("query hợp lệ")
    {
        QueryResponse::Usage(u) => u,
        _ => unreachable!(),
    };

    // Kịch bản 2: Plan Mode — chặn edit src/lib.rs kèm gợi ý từ hook, cho phép .opencode/plan/*
    let ses2 = SessionId::parse("ses_plan_02").expect("id");
    rt.llm_scripts.insert(
        (ses2.clone(), 1),
        MockLlmScript::Respond {
            reasoning: None,
            text: "Trying edit in plan mode.".to_string(),
            tool_calls: vec![(
                CallId::parse("call_plan_deny").expect("id"),
                ToolSpec::Edit {
                    path: "src/lib.rs".to_string(),
                    old_string: "xin chào".to_string(),
                    new_string: "blocked".to_string(),
                    replace_all: false,
                },
                "{}".to_string(),
            )],
            finish: domain::FinishReason::ToolCalls,
            tokens: TokenUsage::ZERO,
        },
    );
    rt.dispatch(coordinator::InputEvent::CreateSession {
        session_id: ses2.clone(),
        location: loc.clone(),
        agent: "plan".to_string(),
        model: "claude-sonnet-4".to_string(),
        now_ms: 200,
    });
    rt.dispatch(coordinator::InputEvent::EnqueuePrompt {
        session_id: ses2.clone(),
        msg_id: MessageId::parse("msg_u2").expect("id"),
        kind: InboxKind::User {
            text: "Plan next refactor".to_string(),
            files: Vec::new(),
        },
        delivery: Delivery::Queue,
        wake: true,
        now_ms: 210,
    });
    let plan_pol = rt.state.plugins.agent_policy("plan");
    let plan_blocks_src = plan_pol.evaluate("edit", "src/lib.rs", false).effect == PermEffect::Deny;
    let plan_allows_plan_dir = plan_pol
        .evaluate("edit", ".opencode/plan/roadmap.md", false)
        .effect
        == PermEffect::Allow;

    // Kịch bản 3: Async Subagent + 2-Phase Merkle Snapshot Revert & Clear
    let mut pm = PluginManager::new();
    let reload_rep = pm.reload_plugins(builtin_plugins());
    let agent_count = pm.materialize().agents.len();

    let s1_msgs = rt.state.sessions[&ses1].projection.messages.clone();
    let vfs_before_revert = rt.vfs_by_location[&loc].clone();
    let store = rt.tree_stores.get_mut(&loc).expect("tree store tồn tại");
    let revert_idle = RevertSession::new(ses1.clone());
    let u1_id = MessageId::parse("msg_u1").expect("id");
    let (revert_staged, vfs_reverted, revert_summary) = revert_idle
        .stage(store, &vfs_before_revert, &s1_msgs, &u1_id)
        .expect("stage hợp lệ");
    let (_, vfs_cleared) = revert_staged.clear(store, &vfs_reverted);
    let round_trip_exact = vfs_cleared == vfs_before_revert;

    // Kịch bản 4: Compaction 5-Level Progressive Pruning
    let msgs_for_prune = vec![
        SessionMessage::User {
            id: MessageId::parse("p_u1").expect("id"),
            seq: 1,
            text: "First big question ".repeat(80),
            files: Vec::new(),
            skills: Vec::new(),
        },
        SessionMessage::User {
            id: MessageId::parse("p_u2").expect("id"),
            seq: 2,
            text: "Latest active task".to_string(),
            files: Vec::new(),
            skills: Vec::new(),
        },
    ];
    let pruned = compaction::flatten_and_drop_oldest(&msgs_for_prune, 0, 20, 12)
        .expect("nén được về ngưỡng mục tiêu");

    // Kịch bản 5 & 6: Shutdown giữa bước + BootRecover & SSE EventFeed
    let ses_crash = SessionId::parse("ses_crash_05").expect("id");
    let (s_init, _) = coordinator::step(
        std::mem::replace(
            &mut rt.state,
            coordinator::CoreState::new(Default::default(), std::collections::BTreeMap::new()),
        ),
        coordinator::InputEvent::CreateSession {
            session_id: ses_crash.clone(),
            location: loc.clone(),
            agent: "build".to_string(),
            model: "gpt-5.2".to_string(),
            now_ms: 500,
        },
    );
    let (s_run, _) = coordinator::step(
        s_init,
        coordinator::InputEvent::EnqueuePrompt {
            session_id: ses_crash.clone(),
            msg_id: MessageId::parse("msg_crash").expect("id"),
            kind: InboxKind::User {
                text: "run check".to_string(),
                files: Vec::new(),
            },
            delivery: Delivery::Queue,
            wake: true,
            now_ms: 510,
        },
    );
    let (s_down, _) = coordinator::step(
        s_run,
        coordinator::InputEvent::ServerShutdown { now_ms: 520 },
    );
    let claim_preserved = s_down.sessions[&ses_crash]
        .projection
        .claimed_at_ms
        .is_some();
    rt.state = s_down;
    rt.dispatch(coordinator::InputEvent::BootRecover { now_ms: 530 });
    let recovered_idle = matches!(
        rt.state.sessions[&ses_crash].projection.messages.last(),
        Some(SessionMessage::Idle {
            outcome: domain::IdleOutcome::Succeeded,
            ..
        })
    );
    rt.scripted_permissions.insert(
        "shell:cargo test".to_string(),
        PermissionReply::Reject { feedback: None },
    );
    // Kiểm chứng Abstract Interpretation & Wildcard
    let demo_pol = Policy::from_rules(vec![PermRule::new(
        "shell",
        "git status *",
        PermEffect::Allow,
    )]);
    let git_bare_ok = wildcard_match("git status", "git status *", false);
    let sse_frames = rt
        .event_feed
        .drain_frames("default-sse")
        .unwrap_or_default();

    println!("OpenCode Pure Rust 2024 Core — Deterministic MockRuntime");
    println!(
        "1. Build session: crlf_preserved={}, total_tokens={}, cost={}, plugins={} (kept_prefix={})",
        crlf_kept,
        usage.tokens.total(),
        usage.cost,
        agent_count,
        reload_rep.kept_prefix_len
    );
    println!(
        "2. Plan mode policy: blocks_src={}, allows_plan_dir={}, wildcard_trailing_star={}",
        plan_blocks_src, plan_allows_plan_dir, git_bare_ok
    );
    println!(
        "3. Merkle revert: diffs={}, round_trip_clear_equals_original={}",
        revert_summary.diffs.len(),
        round_trip_exact
    );
    println!(
        "4. Progressive prune: omitted_exchanges={}, levels={:?}",
        pruned.omitted_exchanges, pruned.exchange_levels
    );
    println!(
        "5. Crash recovery: claim_preserved={}, recovered_idle={}",
        claim_preserved, recovered_idle
    );
    println!(
        "6. SSE EventFeed & Policy: emitted_frames={}, shell_ask={:?}",
        sse_frames.len(),
        demo_pol.evaluate("shell", "cargo check", false).effect
    );
}

// ============================================================================
// BỘ KIỂM THỬ ĐƠN VỊ (LUẬT ĐẠI SỐ, TYPESTATE, SOUNDNESS & TẤT ĐỊNH)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::compaction::{
        self, CACHE_LIFETIME_MS, PruneLevel, SHRINK_STEPS, calculate_ceiling, can_swap_precomputed,
        flatten_and_drop_oldest, should_precompute, shrink_target,
    };
    use super::coordinator::{
        DoomLoopDetector, InputEvent, MAX_RESUME_ATTEMPTS, PendingWake, PermissionReply, step,
    };
    use super::domain::{
        AssistantPart, BlobHash, CallId, CompactionStatus, DomainError, FinishReason, IdleOutcome,
        LocationRef, MessageId, ModelCostRates, Monoid, PicoDollars, SessionId, SessionMessage,
        StepSnapshot, TokenUsage, ToolCall, ToolOutcome, ToolPartState, TreeHash, UsageRecord,
        fold_monoid, sha256_hex,
    };
    use super::event_log::{
        AdmissionOutcome, Delivery, DurableEvent, DurableEventKind, EventLog, InboxError,
        InboxItem, InboxKind, Position, Promotable, Reach, SessionProjection, reach,
    };
    use super::plugin::{
        AgentMode, Endo, HookChain, PluginDefinition, PluginManager, PluginSystemState,
        ToolBeforeCtx, ToolHookError, TransformRegistry, builtin_plugins,
    };
    use super::policy::{
        PermEffect, PermRule, Policy, ignores_case, is_universal_pattern,
        shell_permission_requests, wildcard_match,
    };
    use super::protocol::{
        Command, EventFeed, EventFeedError, HEARTBEAT_INTERVAL_MS, ProtocolError, PublicBusEvent,
        Query, QueryResponse, command_to_input, handle_query,
    };
    use super::runtime::{MockLlmScript, MockRuntime};
    use super::snapshot::{FileChangeKind, MAX_UNTRACKED_BYTES, MockVfs, RevertSession, TreeStore};
    use super::tools::{
        EditError, MatchTier, ModelSpec, PatchError, ToolSpec, apply_patch, edit_file_text,
        model_tools, truncate_tool_output,
    };
    use std::collections::{BTreeMap, BTreeSet};
    use std::mem::size_of;
    use std::rc::Rc;

    fn sample_rates() -> ModelCostRates {
        ModelCostRates {
            input_per_m: 3 * PicoDollars::ONE_USD,
            output_per_m: 15 * PicoDollars::ONE_USD,
            reasoning_per_m: 15 * PicoDollars::ONE_USD,
            cache_read_per_m: 300_000_000_000,
            cache_write_per_m: 3_750_000_000_000,
        }
    }

    #[test]
    fn test_01_branded_newtype_validation() {
        assert_eq!(
            SessionId::parse("   "),
            Err(DomainError::EmptyId("SessionId"))
        );
        assert_eq!(
            SessionId::parse("ses/bad"),
            Err(DomainError::InvalidIdChar("SessionId"))
        );
        assert!(MessageId::parse("msg_01").is_ok());
        assert!(CallId::parse("call-02").is_ok());
        assert!(BlobHash::parse_hex("abcd").is_err());
        assert!(TreeHash::from_raw_hex(&"a".repeat(64)).is_ok());

        let loc = LocationRef::parse(r"C:\repo\app\").expect("location hợp lệ");
        assert_eq!(loc.as_str(), "C:/repo/app");
        assert!(LocationRef::parse("   ").is_err());
    }

    #[test]
    fn test_02_usage_commutative_monoid_laws() {
        let r = sample_rates();
        let u1 = UsageRecord::from_tokens(
            TokenUsage {
                input: 1_000,
                output: 200,
                reasoning: 50,
                cache_read: 400,
                cache_write: 100,
            },
            &r,
        );
        let u2 = UsageRecord::from_tokens(
            TokenUsage {
                input: 500,
                output: 100,
                reasoning: 0,
                cache_read: 2_000,
                cache_write: 0,
            },
            &r,
        );
        let u3 = UsageRecord::from_tokens(
            TokenUsage {
                input: 250,
                output: 75,
                reasoning: 25,
                cache_read: 0,
                cache_write: 50,
            },
            &r,
        );

        // Identity trái & phải
        assert_eq!(UsageRecord::empty().combine(&u1), u1);
        assert_eq!(u1.combine(&UsageRecord::empty()), u1);
        // Kết hợp (associativity)
        assert_eq!(u1.combine(&u2).combine(&u3), u1.combine(&u2.combine(&u3)));
        // Giao hoán (commutativity)
        assert_eq!(u1.combine(&u2), u2.combine(&u1));
        assert_eq!(fold_monoid(&[u1, u2, u3]), u3.combine(&u2).combine(&u1));
        assert!(u1.cost.as_micros() > 0);
        assert!(format!("{}", u1.cost).starts_with("USD "));
    }

    #[test]
    fn test_03_tool_call_typestate_lifecycle() {
        assert_eq!(
            size_of::<ToolCall<super::domain::Streaming>>(),
            size_of::<ToolCall<super::domain::Settled>>()
        );
        let cid = CallId::parse("call_1").expect("id");
        let streaming = ToolCall::start(cid.clone(), "shell")
            .append_delta("{\"command\":")
            .append_delta("\"ls\"}");
        assert_eq!(streaming.raw_input(), "{\"command\":\"ls\"}");

        let running = streaming
            .finish_input(Some("pty_ticket_99".to_string()))
            .with_durable_data("pty_ticket_100".to_string());
        assert_eq!(running.durable_data(), Some("pty_ticket_100"));

        let settled = running.complete("ok".to_string(), false, BTreeMap::new());
        assert!(!settled.is_error());
        assert!(matches!(
            settled.outcome(),
            ToolOutcome::Completed { content, truncated: false } if content == "ok"
        ));

        // Chỉ phần Settled mới xuất hiện qua .settled()
        let active_part = ToolPartState::Running(ToolCall::start(cid, "read").finish_input(None));
        assert!(active_part.settled().is_none());
        let done_part = ToolPartState::Settled(settled);
        assert!(done_part.settled().is_some());
    }

    #[test]
    fn test_04_session_message_11_variants_and_fork_filtering() {
        let ses = SessionId::parse("ses_orig").expect("id");
        let loc1 = LocationRef::parse("/a").expect("loc");
        let loc2 = LocationRef::parse("/b").expect("loc");
        let settled_ast = SessionMessage::Assistant {
            id: MessageId::parse("m2").expect("id"),
            seq: 2,
            agent: "build".to_string(),
            model: "claude".to_string(),
            parts: vec![AssistantPart::Text {
                text: "done".to_string(),
                native: true,
            }],
            finish: Some(FinishReason::Stop),
            usage: UsageRecord::ZERO,
            snapshot: Some(StepSnapshot {
                start_tree: TreeHash::empty_tree(),
                end_tree: None,
                changed_files: Vec::new(),
            }),
        };
        let inflight_ast = SessionMessage::Assistant {
            id: MessageId::parse("m3").expect("id"),
            seq: 3,
            agent: "build".to_string(),
            model: "claude".to_string(),
            parts: Vec::new(),
            finish: None,
            usage: UsageRecord::ZERO,
            snapshot: None,
        };
        let running_shell = SessionMessage::Shell {
            id: MessageId::parse("m4").expect("id"),
            seq: 4,
            command: "sleep 10".to_string(),
            output: None,
            exit_code: None,
        };
        let running_comp = SessionMessage::Compaction {
            id: MessageId::parse("m5").expect("id"),
            seq: 5,
            status: CompactionStatus::Running,
            summary: String::new(),
            keep_id: None,
            recent_text: String::new(),
        };

        let proj = SessionProjection {
            session_id: Some(ses),
            location: Some(loc1.clone()),
            title: "Main".to_string(),
            agent: "build".to_string(),
            model: "claude".to_string(),
            messages: vec![
                SessionMessage::User {
                    id: MessageId::parse("m1").expect("id"),
                    seq: 1,
                    text: "hi".to_string(),
                    files: Vec::new(),
                    skills: Vec::new(),
                },
                settled_ast,
                inflight_ast,
                running_shell,
                running_comp,
                SessionMessage::LocationSwitched {
                    id: MessageId::parse("m6").expect("id"),
                    seq: 6,
                    from: loc1,
                    to: loc2,
                },
            ],
            ..SessionProjection::default()
        };

        let forked = proj.project_fork(SessionId::parse("ses_fork").expect("id"), 5);
        // m1 và m2 giữ lại; m3, m4, m5 đang bay bị loại; m6 > boundary_seq bị loại!
        assert_eq!(forked.messages.len(), 2);
        assert_eq!(forked.messages[0].seq(), 1);
        assert_eq!(forked.messages[1].seq(), 2);
        assert!(forked.claimed_at_ms.is_none());
        assert!(forked.inbox.is_empty());
    }

    #[test]
    fn test_05_event_log_free_monoid_and_fold_homomorphism() {
        let sid = SessionId::parse("ses_log").expect("id");
        let loc = LocationRef::parse("/repo").expect("loc");
        let e1 = DurableEvent {
            seq: 1,
            aggregate_id: sid.clone(),
            created_ms: 10,
            kind: DurableEventKind::SessionCreated {
                location: loc,
                agent: "build".to_string(),
                model: "claude".to_string(),
            },
        };
        let e2 = DurableEvent {
            seq: 2,
            aggregate_id: sid.clone(),
            created_ms: 20,
            kind: DurableEventKind::SessionRenamed {
                title: "Refactor Policy".to_string(),
            },
        };
        let e3 = DurableEvent {
            seq: 3,
            aggregate_id: sid,
            created_ms: 30,
            kind: DurableEventKind::AgentSelected {
                agent: "plan".to_string(),
            },
        };

        let log_a = EventLog::single(e1).append(e2);
        let log_b = EventLog::single(e3);
        let combined = log_a.combine(&log_b);

        assert_eq!(EventLog::empty().combine(&log_a), log_a);
        assert_eq!(log_a.combine(&EventLog::empty()), log_a);
        // Luật đồng cấu phép gấp (Fold homomorphism): fold(a ++ b) == fold(b, fold(a))
        let lhs = SessionProjection::replay(&combined);
        let rhs = SessionProjection::replay_from(SessionProjection::replay(&log_a), log_b.events());
        assert_eq!(lhs, rhs);
        assert_eq!(lhs.title, "Refactor Policy");
        assert_eq!(lhs.agent, "plan");
    }

    #[test]
    fn test_06_inbox_reach_boundary_algebra() {
        assert_eq!(
            reach(Position::Continue { step: 2 }, false, Promotable::Input),
            Reach::Steer
        );
        assert_eq!(
            reach(Position::Continue { step: 2 }, true, Promotable::Input),
            Reach::Control
        );
        assert_eq!(
            reach(Position::Fresh { forced: false }, true, Promotable::Steer),
            Reach::Control
        );
        assert_eq!(
            reach(Position::BetweenTurns, false, Promotable::Input),
            Reach::Input
        );
    }

    #[test]
    fn test_07_inbox_promotion_steer_priority_and_move_stop() {
        let sid = SessionId::parse("ses_inbox").expect("id");
        let loc_new = LocationRef::parse("/workspace/new").expect("loc");
        let proj = SessionProjection {
            session_id: Some(sid.clone()),
            inbox: vec![
                InboxItem {
                    id: MessageId::parse("q1").expect("id"),
                    session_id: sid.clone(),
                    kind: InboxKind::User {
                        text: "queued prompt".to_string(),
                        files: Vec::new(),
                    },
                    delivery: Delivery::Queue,
                    enqueued_seq: 1,
                },
                InboxItem {
                    id: MessageId::parse("s_move").expect("id"),
                    session_id: sid.clone(),
                    kind: InboxKind::Move { target: loc_new },
                    delivery: Delivery::Steer,
                    enqueued_seq: 2,
                },
                InboxItem {
                    id: MessageId::parse("s_after").expect("id"),
                    session_id: sid.clone(),
                    kind: InboxKind::User {
                        text: "after move".to_string(),
                        files: Vec::new(),
                    },
                    delivery: Delivery::Steer,
                    enqueued_seq: 3,
                },
                InboxItem {
                    id: MessageId::parse("s_comp").expect("id"),
                    session_id: sid,
                    kind: InboxKind::Compaction { manual: true },
                    delivery: Delivery::Steer,
                    enqueued_seq: 4,
                },
            ],
            ..SessionProjection::default()
        };

        // Đang có steer -> ưu tiên compaction trước, dừng ngay tại s_move, không lấy s_after hay q1!
        let picked = proj.promote_candidates(Reach::Input);
        assert_eq!(picked.len(), 2);
        assert_eq!(picked[0].id.as_str(), "s_comp");
        assert_eq!(picked[1].id.as_str(), "s_move");
    }

    #[test]
    fn test_08_inbox_idempotent_admission_and_lifecycle_conflict() {
        let sid1 = SessionId::parse("ses_a").expect("id");
        let sid2 = SessionId::parse("ses_b").expect("id");
        let mid = MessageId::parse("msg_same").expect("id");

        let item = InboxItem {
            id: mid.clone(),
            session_id: sid1.clone(),
            kind: InboxKind::User {
                text: "hello".to_string(),
                files: Vec::new(),
            },
            delivery: Delivery::Queue,
            enqueued_seq: 1,
        };
        let proj = SessionProjection {
            session_id: Some(sid1.clone()),
            inbox: vec![item.clone()],
            ..SessionProjection::default()
        };

        assert_eq!(
            proj.check_admission(&item),
            Ok(AdmissionOutcome::Deduplicated)
        );

        let diff_kind = InboxItem {
            id: mid.clone(),
            session_id: sid1,
            kind: InboxKind::Compaction { manual: true },
            delivery: Delivery::Queue,
            enqueued_seq: 2,
        };
        assert_eq!(
            proj.check_admission(&diff_kind),
            Err(InboxError::LifecycleConflict(mid.clone()))
        );

        let diff_ses = InboxItem {
            id: mid.clone(),
            session_id: sid2,
            kind: InboxKind::User {
                text: "hello".to_string(),
                files: Vec::new(),
            },
            delivery: Delivery::Queue,
            enqueued_seq: 2,
        };
        assert_eq!(
            proj.check_admission(&diff_ses),
            Err(InboxError::LifecycleConflict(mid))
        );
    }

    #[test]
    fn test_09_perm_effect_lattice_laws() {
        let all = [PermEffect::Allow, PermEffect::Ask, PermEffect::Deny];
        for &a in &all {
            assert_eq!(a.join(PermEffect::Allow), a); // Allow là phần tử đáy (identity)
            assert_eq!(a.join(a), a); // lũy đẳng
            for &b in &all {
                assert_eq!(a.join(b), b.join(a)); // giao hoán
                for &c in &all {
                    assert_eq!(a.join(b).join(c), a.join(b.join(c))); // kết hợp
                }
            }
        }
    }

    #[test]
    fn test_10_policy_override_vs_fallback_semantics() {
        let base = Policy::from_rules(vec![
            PermRule::new("edit", "secret/*", PermEffect::Deny),
            PermRule::new("edit", "docs/*", PermEffect::Ask),
            PermRule::new("read", "*", PermEffect::Allow),
        ]);
        let saved = Policy::from_rules(vec![
            PermRule::new("edit", "*", PermEffect::Allow),
            PermRule::new("read", "*", PermEffect::Deny),
        ]);
        let combined = base.fallback_to(saved);

        // Fallback chỉ giải quyết Ask -> Allow; KHÔNG BAO GIỜ đè Deny hay Allow của base!
        assert_eq!(
            combined.evaluate("edit", "secret/key", false).effect,
            PermEffect::Deny
        );
        assert_eq!(
            combined.evaluate("edit", "docs/a.md", false).effect,
            PermEffect::Allow
        );
        assert_eq!(
            combined.evaluate("read", "foo.rs", false).effect,
            PermEffect::Allow
        );

        // Override (last-match-wins) có thể đè Deny trước đó
        let overridden =
            combined.override_with(vec![PermRule::new("edit", "secret/*", PermEffect::Allow)]);
        assert_eq!(
            overridden.evaluate("edit", "secret/key", false).effect,
            PermEffect::Allow
        );
    }

    #[test]
    fn test_11_wildcard_matching_and_trailing_space_star() {
        assert!(wildcard_match("git status", "git status *", false));
        assert!(wildcard_match("git status --short", "git status *", false));
        assert!(!wildcard_match("git statusx", "git status *", false));
        assert!(wildcard_match(r"src\main.rs", "src/*.rs", false));
        assert!(wildcard_match("a.env", "*.env", false));
        assert!(!wildcard_match("a.env", "*.env", false) ^ true);
        assert!(wildcard_match("SRC/MAIN.RS", "src/main.rs", true));
        assert!(ignores_case("edit", Some("C:\\repo\\a.rs"), false));
        assert!(!ignores_case("edit", Some("wrk_1:/repo/a.rs"), false));
    }

    #[test]
    fn test_12_abstract_interpretation_soundness_theorem() {
        let p1 = Policy::from_rules(vec![
            PermRule::new("edit", "*", PermEffect::Deny),
            PermRule::new("edit", ".opencode/plan/*", PermEffect::Allow),
            PermRule::new("shell", "git status *", PermEffect::Allow),
        ]);
        let p2 = Policy::from_rules(vec![
            PermRule::new("shell", "*", PermEffect::Allow),
            PermRule::new("edit", "tmp/*", PermEffect::Ask),
        ]);
        let policies = [
            p1.clone(),
            p1.clone().fallback_to(p2.clone()),
            p1.override_with(vec![PermRule::new("shell", "rm *", PermEffect::Deny)]),
        ];
        let actions = ["edit", "shell", "read", "unknown"];
        let resources = [
            ".opencode/plan/a.md",
            "src/main.rs",
            "tmp/x",
            "git status",
            "git status -s",
            "rm -rf /",
        ];

        // Định lý Soundness: ∀(p, a, r). reachable_effects(p, a).contains(evaluate(p, a, r).effect)
        for p in &policies {
            for &a in &actions {
                let reach_set = p.reachable_effects(a);
                for &r in &resources {
                    let concrete = p.evaluate(a, r, false).effect;
                    assert!(
                        reach_set.contains(concrete),
                        "vi phạm soundness cho action={a}, resource={r}"
                    );
                }
            }
        }
        assert!(is_universal_pattern("*"));
        assert!(is_universal_pattern("* *"));
        assert!(!is_universal_pattern("git *"));
    }

    #[test]
    fn test_13_is_action_denied_and_has_deny_semantics() {
        let plan_pol = Policy::from_rules(vec![
            PermRule::new("edit", "*", PermEffect::Deny),
            PermRule::new("edit", ".opencode/plan/*", PermEffect::Allow),
            PermRule::new("subagent", "*", PermEffect::Deny),
        ]);
        assert!(plan_pol.has_deny("edit"));
        assert!(!plan_pol.is_action_denied("edit"));
        assert!(plan_pol.is_action_denied("subagent"));
    }

    #[test]
    fn test_14_shell_scanner_fail_closed_with_deny_rule() {
        let pol_with_deny =
            Policy::from_rules(vec![PermRule::new("shell", "rm *", PermEffect::Deny)]);
        let pol_no_deny =
            Policy::from_rules(vec![PermRule::new("shell", "git *", PermEffect::Allow)]);

        for dynamic_cmd in [
            "eval \"rm -rf /\"",
            "echo $(whoami)",
            "echo `id`",
            "$CMD arg1",
            "echo \"unclosed",
        ] {
            assert!(
                shell_permission_requests(&pol_with_deny, dynamic_cmd, "/repo", false).is_err(),
                "phải đóng an toàn với `{dynamic_cmd}`"
            );
            let fallback_reqs =
                shell_permission_requests(&pol_no_deny, dynamic_cmd, "/repo", false)
                    .expect("không có deny nên rơi về hỏi người dùng");
            assert_eq!(fallback_reqs[0].resources, vec!["*".to_string()]);
            assert!(fallback_reqs[1].save_patterns.is_empty());
        }
    }

    #[test]
    fn test_15_shell_scanner_extracts_subcommands_and_dirs() {
        let pol = Policy::empty();
        let reqs = shell_permission_requests(
            &pol,
            "cd ../other && git status --short | head -n 5",
            "/repo/app",
            false,
        )
        .expect("lệnh tĩnh hợp lệ");
        assert_eq!(reqs[0].action, "external_directory");
        assert!(reqs[0].resources.contains(&"../other".to_string()));
        assert_eq!(reqs[1].action, "shell");
        assert_eq!(reqs[1].resources.len(), 3);
        assert_eq!(reqs[1].save_patterns[1], "git status *");
    }

    #[test]
    fn test_16_endo_monoid_and_transform_registry_removal() {
        let id = Endo::<i32>::identity();
        let add2 = Endo(Rc::new(|x: i32| x + 2));
        let mul3 = Endo(Rc::new(|x: i32| x * 3));

        assert_eq!(id.then(&add2).apply(5), 7);
        assert_eq!(add2.then(&id).apply(5), 7);
        assert_eq!(add2.then(&mul3).apply(5), 21); // (5+2)*3

        let mut reg = TransformRegistry::new();
        reg.register(
            "core",
            1,
            Endo(Rc::new(|mut m: BTreeMap<String, String>| {
                m.insert("search".to_string(), "builtin".to_string());
                m
            })),
        );
        reg.register(
            "custom",
            1,
            Endo(Rc::new(|mut m: BTreeMap<String, String>| {
                m.insert("search".to_string(), "custom_override".to_string());
                m
            })),
        );
        assert_eq!(reg.snapshot(BTreeMap::new())["search"], "custom_override");
        reg.remove_plugin("custom");
        assert_eq!(reg.snapshot(BTreeMap::new())["search"], "builtin");
    }

    #[test]
    fn test_17_plugin_hot_reload_prefix_diff_and_rollback() {
        let mut mgr = PluginManager::new();
        let p1 = PluginDefinition {
            id: "p1".to_string(),
            revision: 1,
            setup: Rc::new(|mut s: PluginSystemState| {
                s.tools.insert("tool_a".to_string());
                Ok(s)
            }),
        };
        let p2_v1 = PluginDefinition {
            id: "p2".to_string(),
            revision: 1,
            setup: Rc::new(|mut s: PluginSystemState| {
                s.tools.insert("tool_b_v1".to_string());
                Ok(s)
            }),
        };
        let r1 = mgr.reload_plugins(vec![p1.clone(), p2_v1]);
        assert_eq!(r1.kept_prefix_len, 0);
        assert_eq!(r1.reloaded_ids, vec!["p1", "p2"]);

        // Nạp lại p2 với bản v2 bị lỗi -> p1 giữ nguyên prefix (1), p2 hoàn tác về v1 lành mạnh!
        let p2_v2_bad = PluginDefinition {
            id: "p2".to_string(),
            revision: 2,
            setup: Rc::new(|_| Err("boom".to_string())),
        };
        let r2 = mgr.reload_plugins(vec![p1, p2_v2_bad]);
        assert_eq!(r2.kept_prefix_len, 1);
        assert_eq!(r2.rolled_back_ids, vec!["p2"]);
        assert!(mgr.materialize().tools.contains("tool_b_v1"));
        assert_eq!(mgr.healthy_plugin_ids(), vec!["p1", "p2"]);
    }

    #[test]
    fn test_18_kleisli_hook_chain_short_circuit_and_plan_hook() {
        let mut chain: HookChain<ToolBeforeCtx, ToolHookError> = HookChain::new();
        chain.push(
            "guard_a",
            Rc::new(|ctx| {
                if ctx.tool == "shell" {
                    Err(ToolHookError {
                        plugin_id: "guard_a".to_string(),
                        message: "blocked shell".to_string(),
                    })
                } else {
                    Ok(ctx)
                }
            }),
        );
        chain.push(
            "guard_b",
            Rc::new(|mut ctx| {
                ctx.args.insert("ran_b".to_string(), "1".to_string());
                Ok(ctx)
            }),
        );
        let err = chain
            .run(ToolBeforeCtx {
                agent: "build".to_string(),
                tool: "shell".to_string(),
                args: BTreeMap::new(),
            })
            .unwrap_err();
        assert_eq!(err.plugin_id, "guard_a");

        // Kiểm tra hook của PlanPlugin viết lại lỗi chặn edit
        let mut mgr = PluginManager::new();
        let _ = mgr.reload_plugins(builtin_plugins());
        let state = mgr.materialize();
        let after = state
            .hook_tool_after
            .run(super::plugin::ToolAfterCtx {
                agent: "plan".to_string(),
                tool: "edit".to_string(),
                output: "Blocked".to_string(),
                permission_blocked: true,
            })
            .expect("hook không lỗi");
        assert!(after.output.contains(".opencode/plan/*"));
    }

    #[test]
    fn test_19_builtin_7_agents_and_explore_env_policy() {
        let mut mgr = PluginManager::new();
        let _ = mgr.reload_plugins(builtin_plugins());
        let state = mgr.materialize();
        for id in [
            "build",
            "plan",
            "general",
            "explore",
            "compaction",
            "title",
            "summary",
        ] {
            assert!(state.agents.contains_key(id), "thiếu tác tử {id}");
        }
        assert_eq!(state.agents["explore"].mode, AgentMode::Subagent);
        assert!(state.agents["compaction"].hidden);

        let explore_pol = &state.agents["explore"].policy;
        assert_eq!(
            explore_pol.evaluate("read", ".env", false).effect,
            PermEffect::Ask
        );
        assert_eq!(
            explore_pol
                .evaluate("read", ".env.production", false)
                .effect,
            PermEffect::Ask
        );
        assert_eq!(
            explore_pol.evaluate("read", ".env.example", false).effect,
            PermEffect::Allow
        );
        assert_eq!(
            explore_pol.evaluate("edit", "src/main.rs", false).effect,
            PermEffect::Deny
        );
    }

    #[test]
    fn test_20_tree_store_capture_ignore_and_pack_retained() {
        let mut store = TreeStore::new();
        let huge = "x".repeat(MAX_UNTRACKED_BYTES + 10);
        let vfs = MockVfs::new()
            .with_file("src/a.rs", "fn a() {}")
            .with_file("target/debug/bin", "binary")
            .with_file("big.bin", huge);
        let t1 = store.capture(&vfs, &["target/**"]);
        let vfs2 = vfs
            .with_file("src/a.rs", "fn a() { 1 }")
            .with_file("new.txt", "hi");
        let t2 = store.capture(&vfs2, &["target/**"]);

        let changes = store.changed_files(&t1, &t2);
        assert_eq!(
            changes,
            vec![
                ("new.txt".to_string(), FileChangeKind::Added),
                ("src/a.rs".to_string(), FileChangeKind::Modified),
            ]
        );
        let kept = BTreeSet::from([t2]);
        let retained_objs = store.pack_retained(&kept);
        assert!(retained_objs >= 2);
        assert_eq!(store.tree_count(), 2); // empty_tree + t2
    }

    #[test]
    fn test_21_revert_typestate_round_trip_clear_equals_original() {
        let mut store = TreeStore::new();
        let vfs0 = MockVfs::new()
            .with_file("a.rs", "v1\n")
            .with_file("del_me.rs", "gone soon\n");
        let t_start = store.capture(&vfs0, &[]);

        // Bước Assistant tạo temp.rs, sửa a.rs và xóa del_me.rs
        let vfs_after = vfs0
            .with_file("a.rs", "v2\n")
            .with_file("temp.rs", "created\n")
            .without_file("del_me.rs");
        let t_end = store.capture(&vfs_after, &[]);

        let msgs = vec![
            SessionMessage::User {
                id: MessageId::parse("u1").expect("id"),
                seq: 1,
                text: "refactor".to_string(),
                files: Vec::new(),
                skills: Vec::new(),
            },
            SessionMessage::Assistant {
                id: MessageId::parse("a1").expect("id"),
                seq: 2,
                agent: "build".to_string(),
                model: "claude".to_string(),
                parts: Vec::new(),
                finish: Some(FinishReason::Stop),
                usage: UsageRecord::ZERO,
                snapshot: Some(StepSnapshot {
                    start_tree: t_start,
                    end_tree: Some(t_end),
                    changed_files: vec![
                        "a.rs".to_string(),
                        "temp.rs".to_string(),
                        "del_me.rs".to_string(),
                    ],
                }),
            },
        ];

        let ses_id = SessionId::parse("ses_rev").expect("id");
        let idle = RevertSession::new(ses_id);
        let (staged, reverted, _summary) = idle
            .stage(
                &mut store,
                &vfs_after,
                &msgs,
                &MessageId::parse("u1").expect("id"),
            )
            .expect("stage ok");
        assert_eq!(reverted, vfs0);

        // Định luật đại số: clear(stage(vfs)) == vfs từng byte!
        let (_idle_again, restored) = staged.clear(&store, &reverted);
        assert_eq!(restored, vfs_after);
    }

    #[test]
    fn test_22_revert_earliest_start_tree_re_stage_and_commit() {
        let mut store = TreeStore::new();
        let vfs0 = MockVfs::new().with_file("f.rs", "step0");
        let t0 = store.capture(&vfs0, &[]);
        let vfs1 = vfs0.with_file("f.rs", "step1");
        let t1 = store.capture(&vfs1, &[]);
        let vfs2 = vfs1.with_file("f.rs", "step2");
        let t2 = store.capture(&vfs2, &[]);

        let u1 = MessageId::parse("u1").expect("id");
        let a1 = MessageId::parse("a1").expect("id");
        let a2 = MessageId::parse("a2").expect("id");

        let msgs = vec![
            SessionMessage::User {
                id: u1.clone(),
                seq: 1,
                text: "1".to_string(),
                files: Vec::new(),
                skills: Vec::new(),
            },
            SessionMessage::Assistant {
                id: a1.clone(),
                seq: 2,
                agent: "build".to_string(),
                model: "claude".to_string(),
                parts: Vec::new(),
                finish: Some(FinishReason::Stop),
                usage: UsageRecord::ZERO,
                snapshot: Some(StepSnapshot {
                    start_tree: t0,
                    end_tree: Some(t1.clone()),
                    changed_files: vec!["f.rs".to_string()],
                }),
            },
            SessionMessage::Assistant {
                id: a2,
                seq: 3,
                agent: "build".to_string(),
                model: "claude".to_string(),
                parts: Vec::new(),
                finish: Some(FinishReason::Stop),
                usage: UsageRecord::ZERO,
                snapshot: Some(StepSnapshot {
                    start_tree: t1,
                    end_tree: Some(t2),
                    changed_files: vec!["f.rs".to_string()],
                }),
            },
        ];

        // Phải chọn start_tree SỚM NHẤT (t0) cho f.rs!
        let idle = RevertSession::new(SessionId::parse("ses_r2").expect("id"));
        let (staged, rev1, _) = idle.stage(&mut store, &vfs2, &msgs, &u1).expect("ok");
        assert_eq!(rev1.get("f.rs"), Some("step0"));

        // re_stage sang mốc a1 chỉ quay về step1, vẫn giữ original == vfs2
        let (staged2, rev2, _) = staged.re_stage(&mut store, &rev1, &msgs, &a1).expect("ok");
        assert_eq!(rev2.get("f.rs"), Some("step1"));
        let (_, kept, committed_to) = staged2.commit(&msgs);
        assert_eq!(committed_to, a1);
        assert_eq!(kept.len(), 2);
    }

    #[test]
    fn test_23_model_tools_gpt5_patch_vs_edit_and_denied_hiding() {
        let catalog = BTreeSet::from([
            "read".to_string(),
            "write".to_string(),
            "edit".to_string(),
            "patch".to_string(),
            "glob".to_string(),
            "grep".to_string(),
            "webfetch".to_string(),
            "websearch".to_string(),
        ]);
        let gpt5 = ModelSpec {
            id: "gpt-5.2".to_string(),
            model_id: "gpt-5.2".to_string(),
            context_window: 256_000,
            max_output: 32_000,
            native_compaction: true,
            cost_rates: sample_rates(),
        };
        let gpt4 = ModelSpec {
            id: "gpt-4o".to_string(),
            model_id: "gpt-4o".to_string(),
            context_window: 128_000,
            max_output: 16_000,
            native_compaction: false,
            cost_rates: sample_rates(),
        };
        let pol = Policy::from_rules(vec![PermRule::new("read", "*", PermEffect::Deny)]);

        let vis5 = model_tools(Some(&gpt5), &catalog, false, true, &pol);
        assert!(vis5.visible.contains("patch"));
        assert!(!vis5.visible.contains("edit"));
        assert!(!vis5.visible.contains("write"));
        assert!(!vis5.visible.contains("glob"));
        assert!(!vis5.visible.contains("websearch"));
        assert!(!vis5.visible.contains("read"));

        let vis4 = model_tools(Some(&gpt4), &catalog, true, false, &Policy::empty());
        assert!(vis4.visible.contains("edit"));
        assert!(vis4.visible.contains("write"));
        assert!(!vis4.visible.contains("patch"));
    }

    #[test]
    fn test_24_edit_3_tier_matching_and_utf8_vietnamese() {
        // Tier 2: dấu nháy cong & gạch ngang Unicode kết hợp chữ tiếng Việt đa byte
        let src = "let s = “Xin chào — thế giới”;\n";
        let res = edit_file_text(
            src,
            "let s = \"Xin chào - thế giới\";",
            "let s = \"Tạm biệt — Việt Nam\";",
            false,
        )
        .expect("tier 2 match thành công");
        assert_eq!(res.tier, MatchTier::UnicodeNormalized);
        assert_eq!(res.content, "let s = \"Tạm biệt — Việt Nam\";\n");

        // Tier 3: khớp theo dòng cắt khoảng trắng cuối dòng
        let src_ws = "fn demo() {   \n    let x = 1;  \n}\n";
        let res3 = edit_file_text(
            src_ws,
            "fn demo() {\n    let x = 1;\n}\n",
            "fn demo() {\n    let x = 2;\n}\n",
            false,
        )
        .expect("tier 3 match thành công");
        assert_eq!(res3.tier, MatchTier::TrailingWhitespaceTrimmed);
        assert!(res3.content.contains("let x = 2;"));
    }

    #[test]
    fn test_25_edit_lcs_align_lines_preserves_mixed_crlf_lf() {
        let src = "line1\r\nline2\nline3\r\nline4\r\n";
        let res = edit_file_text(
            src,
            "line1\nline2\nline3\n",
            "line1\nline2_changed\nline3\n",
            false,
        )
        .expect("edit thành công");
        // line1 giữ \r\n, line2_changed thay chỗ line2 giữ \n, line3 giữ \r\n!
        assert_eq!(res.content, "line1\r\nline2_changed\nline3\r\nline4\r\n");
    }

    #[test]
    fn test_26_edit_miss_hint_and_ambiguous_error() {
        assert_eq!(
            edit_file_text("abc", "abc", "abc", false),
            Err(EditError::NoChange)
        );
        assert_eq!(
            edit_file_text("x\nx\n", "x", "y", false),
            Err(EditError::AmbiguousMatch { count: 2 })
        );
        let src = "fn alpha() {\n    let value = 42;\n    println!(\"{value}\");\n}\n";
        let err = edit_file_text(
            src,
            "fn alpha() {\n    let value = 99;\n    println!(\"{value}\");\n}\n",
            "fn beta() {}",
            false,
        )
        .unwrap_err();
        match err {
            EditError::NotFound { hint: Some(h) } => assert!(h.contains("closest lines")),
            other => panic!("kỳ vọng NotFound có hint, gặp {other:?}"),
        }
    }

    #[test]
    fn test_27_patch_multi_file_atomic_prevalidation_rollback() {
        let vfs = MockVfs::new()
            .with_file("a.rs", "fn a() { 1 }\n")
            .with_file("b.rs", "fn b() { 2 }\n");

        // Hunk thứ 2 trên b.rs bị sai -> không sửa cả a.rs lẫn b.rs!
        let bad_patch = "*** Begin Patch\n*** Update File: a.rs\n@@\n-fn a() { 1 }\n+fn a() { 10 }\n*** Update File: b.rs\n@@\n-fn b() { 999 }\n+fn b() { 20 }\n*** End Patch\n";
        let err = apply_patch(&vfs, bad_patch).unwrap_err();
        assert!(matches!(err, PatchError::HunkMismatch { .. }));

        let good_patch = "*** Begin Patch\n*** Update File: a.rs\n*** Move to: a_new.rs\n@@\n-fn a() { 1 }\n+fn a() { 10 }\n*** Add File: c.rs\n+pub const C: u8 = 3;\n*** Delete File: b.rs\n*** End Patch\n";
        let (next, touched) = apply_patch(&vfs, good_patch).expect("patch hợp lệ");
        assert!(next.get("a.rs").is_none());
        assert_eq!(next.get("a_new.rs"), Some("fn a() { 10 }\n"));
        assert_eq!(next.get("c.rs"), Some("pub const C: u8 = 3;"));
        assert!(next.get("b.rs").is_none());
        assert_eq!(touched.len(), 4);
    }

    #[test]
    fn test_28_tool_output_truncate_utf8_safe_and_spill() {
        let vn = "tiếng Việt có dấu ế ệ ộ ".repeat(10);
        // Chọn ngưỡng byte nằm chính giữa một ký tự đa byte để thử thách an toàn UTF-8
        let res = truncate_tool_output(&vn, 100, 25, ".opencode/tool-output/tool_1");
        assert!(res.truncated);
        assert!(res.spill.is_some());
        assert!(
            res.text
                .contains("full output saved to .opencode/tool-output/tool_1")
        );
        assert_eq!(res.spill.expect("spill").full_text, vn);
    }

    #[test]
    fn test_29_compaction_budget_and_cache_warm_precompute() {
        assert_eq!(calculate_ceiling(200_000, None), 170_000); // 15% = 30_000 >= 16_000
        assert_eq!(calculate_ceiling(60_000, None), 44_000); // 15% = 9_000 < 16_000 -> 16_000

        // Cache ấm (age=100s <= 300s - 30s) & trong khoảng lead 60k -> chạy nền
        assert!(should_precompute(
            115_000,
            170_000,
            100_000,
            CACHE_LIFETIME_MS,
            0
        ));
        // Cache sắp hết hạn (age=280s) -> không chạy nền để tránh trả 1x cache miss!
        assert!(!should_precompute(
            115_000,
            170_000,
            280_000,
            CACHE_LIFETIME_MS,
            0
        ));
        // Quá 2 lỗi liên tiếp -> dừng
        assert!(!should_precompute(
            115_000,
            170_000,
            100_000,
            CACHE_LIFETIME_MS,
            2
        ));
    }

    #[test]
    fn test_30_compaction_precompute_swap_vs_stale_tail() {
        let m1 = MessageId::parse("m1").expect("id");
        let m2 = MessageId::parse("m2").expect("id");
        let msgs = vec![
            SessionMessage::User {
                id: m1.clone(),
                seq: 1,
                text: "old".to_string(),
                files: Vec::new(),
                skills: Vec::new(),
            },
            SessionMessage::User {
                id: m2.clone(),
                seq: 2,
                text: "short tail".to_string(),
                files: Vec::new(),
                skills: Vec::new(),
            },
        ];
        let held = compaction::PrecomputedSummary {
            first_id: Some(m1),
            keep_id: m2.clone(),
            summary_text: "sum".to_string(),
            failures: 0,
        };
        assert!(can_swap_precomputed(&held, &msgs, 100).is_some());

        // Đuôi quá dài (> 40% của 20) -> từ chối swap
        let msgs_long = vec![
            msgs[0].clone(),
            SessionMessage::User {
                id: m2,
                seq: 2,
                text: "very long tail text ".repeat(20),
                files: Vec::new(),
                skills: Vec::new(),
            },
        ];
        assert!(can_swap_precomputed(&held, &msgs_long, 20).is_none());
    }

    #[test]
    fn test_31_compaction_5_level_progressive_pruning_protects_newest() {
        let msgs = vec![
            SessionMessage::User {
                id: MessageId::parse("u1").expect("id"),
                seq: 1,
                text: "Old turn ".repeat(30),
                files: Vec::new(),
                skills: Vec::new(),
            },
            SessionMessage::User {
                id: MessageId::parse("u2").expect("id"),
                seq: 2,
                text: "Middle turn ".repeat(20),
                files: Vec::new(),
                skills: Vec::new(),
            },
            SessionMessage::User {
                id: MessageId::parse("u3").expect("id"),
                seq: 3,
                text: "Newest crucial prompt".to_string(),
                files: Vec::new(),
                skills: Vec::new(),
            },
        ];
        let pruned = flatten_and_drop_oldest(&msgs, 0, 28, 10).expect("nén được");
        assert!(pruned.omitted_exchanges >= 1);
        assert_ne!(
            *pruned.exchange_levels.last().expect("non-empty"),
            PruneLevel::Omitted
        );
        assert!(pruned.text.contains("Newest crucial prompt"));
    }

    #[test]
    fn test_32_compaction_shrink_steps_cascade_exhaustion() {
        assert_eq!(SHRINK_STEPS, [85, 70, 50, 35]);
        assert_eq!(shrink_target(100_000, 0), Some(85_000));
        assert_eq!(shrink_target(100_000, 1), Some(70_000));
        assert_eq!(shrink_target(100_000, 2), Some(50_000));
        assert_eq!(shrink_target(100_000, 3), Some(35_000));
        assert_eq!(shrink_target(100_000, 4), None);
    }

    #[test]
    fn test_33_coordinator_doorbell_coalescing_input_subsumes_steer() {
        assert_eq!(
            PendingWake::Steer.merge(PendingWake::Input),
            PendingWake::Input
        );
        assert_eq!(
            PendingWake::Input.merge(PendingWake::Steer),
            PendingWake::Input
        );

        let loc = LocationRef::parse("/app").expect("loc");
        let mut rt = MockRuntime::new(loc.clone(), MockVfs::new());
        let sid = SessionId::parse("ses_doorbell").expect("id");
        let (s1, _) = step(
            rt.state,
            InputEvent::CreateSession {
                session_id: sid.clone(),
                location: loc,
                agent: "build".to_string(),
                model: "claude-sonnet-4".to_string(),
                now_ms: 1,
            },
        );
        let (s2, _) = step(
            s1,
            InputEvent::EnqueuePrompt {
                session_id: sid.clone(),
                msg_id: MessageId::parse("u_doorbell").expect("id"),
                kind: InboxKind::User {
                    text: "start step".to_string(),
                    files: Vec::new(),
                },
                delivery: Delivery::Queue,
                wake: true,
                now_ms: 2,
            },
        );
        let (s3, eff_steer) = step(
            s2,
            InputEvent::WakeSession {
                session_id: sid.clone(),
                scope: Promotable::Steer,
                now_ms: 3,
            },
        );
        // Không sinh execution mới khi đã có execution đang hoạt động!
        assert!(eff_steer.is_empty());
        assert_eq!(
            s3.sessions[&sid]
                .execution
                .as_ref()
                .expect("slot")
                .pending_wake,
            Some(PendingWake::Steer)
        );
        let (s4, _) = step(
            s3,
            InputEvent::WakeSession {
                session_id: sid.clone(),
                scope: Promotable::Input,
                now_ms: 4,
            },
        );
        assert_eq!(
            s4.sessions[&sid]
                .execution
                .as_ref()
                .expect("slot")
                .pending_wake,
            Some(PendingWake::Input)
        );
        rt.state = s4;
    }

    #[test]
    fn test_34_loop_breaker_1_max_steps_keeps_schemas_tool_choice_none() {
        let loc = LocationRef::parse("/app").expect("loc");
        let mut rt = MockRuntime::new(loc.clone(), MockVfs::new());
        if let Some(build) = rt.state.plugins.agents.get_mut("build") {
            build.max_steps = Some(1);
        }
        let sid = SessionId::parse("ses_max").expect("id");
        let (s1, _) = step(
            rt.state,
            InputEvent::CreateSession {
                session_id: sid.clone(),
                location: loc,
                agent: "build".to_string(),
                model: "claude-sonnet-4".to_string(),
                now_ms: 1,
            },
        );
        let (s2, effs) = step(
            s1,
            InputEvent::EnqueuePrompt {
                session_id: sid,
                msg_id: MessageId::parse("u_max").expect("id"),
                kind: InboxKind::User {
                    text: "go".to_string(),
                    files: Vec::new(),
                },
                delivery: Delivery::Queue,
                wake: true,
                now_ms: 2,
            },
        );
        let llm_req = effs.iter().find_map(|e| match e {
            super::coordinator::Effect::StartLlmStep {
                tool_choice_none,
                visible_tools,
                ..
            } => Some((*tool_choice_none, visible_tools.clone())),
            _ => None,
        });
        let (tc_none, tools) = llm_req.expect("có StartLlmStep");
        assert!(tc_none);
        assert!(
            !tools.is_empty(),
            "vẫn phải giữ danh sách tools để giữ KV-cache"
        );
        rt.state = s2;
    }

    #[test]
    fn test_35_loop_breaker_2_output_limit_3_streak_and_user_reset() {
        let loc = LocationRef::parse("/app").expect("loc");
        let mut rt = MockRuntime::new(loc.clone(), MockVfs::new());
        let sid = SessionId::parse("ses_len").expect("id");
        for step_num in 1..=3 {
            rt.llm_scripts.insert(
                (sid.clone(), step_num),
                MockLlmScript::Respond {
                    reasoning: None,
                    text: format!("cut {step_num}"),
                    tool_calls: Vec::new(),
                    finish: FinishReason::Length,
                    tokens: TokenUsage::ZERO,
                },
            );
        }
        rt.dispatch(InputEvent::CreateSession {
            session_id: sid.clone(),
            location: loc,
            agent: "build".to_string(),
            model: "claude-sonnet-4".to_string(),
            now_ms: 1,
        });
        rt.dispatch(InputEvent::EnqueuePrompt {
            session_id: sid.clone(),
            msg_id: MessageId::parse("u_len").expect("id"),
            kind: InboxKind::User {
                text: "write huge output".to_string(),
                files: Vec::new(),
            },
            delivery: Delivery::Queue,
            wake: true,
            now_ms: 2,
        });
        let last = rt.state.sessions[&sid]
            .projection
            .messages
            .last()
            .expect("idle");
        assert!(matches!(
            last,
            SessionMessage::Idle {
                outcome: IdleOutcome::Failed(msg),
                ..
            } if msg.contains("output token limit")
        ));

        // Đảm bảo thông điệp User xen giữa sẽ đặt lại bộ đếm streak Length
        let loc2 = LocationRef::parse("/app2").expect("loc");
        let mut rt2 = MockRuntime::new(loc2.clone(), MockVfs::new());
        let sid2 = SessionId::parse("ses_len_reset").expect("id");
        rt2.llm_scripts.insert(
            (sid2.clone(), 1),
            MockLlmScript::Respond {
                reasoning: None,
                text: "cut 1".to_string(),
                tool_calls: Vec::new(),
                finish: FinishReason::Length,
                tokens: TokenUsage::ZERO,
            },
        );
        rt2.llm_scripts.insert(
            (sid2.clone(), 2),
            MockLlmScript::Respond {
                reasoning: None,
                text: "ok 2".to_string(),
                tool_calls: Vec::new(),
                finish: FinishReason::Stop,
                tokens: TokenUsage::ZERO,
            },
        );
        rt2.dispatch(InputEvent::CreateSession {
            session_id: sid2.clone(),
            location: loc2,
            agent: "build".to_string(),
            model: "claude-sonnet-4".to_string(),
            now_ms: 1,
        });
        rt2.dispatch(InputEvent::EnqueuePrompt {
            session_id: sid2.clone(),
            msg_id: MessageId::parse("u_rst1").expect("id"),
            kind: InboxKind::User {
                text: "go".to_string(),
                files: Vec::new(),
            },
            delivery: Delivery::Queue,
            wake: true,
            now_ms: 2,
        });
        assert!(matches!(
            rt2.state.sessions[&sid2].projection.messages.last(),
            Some(SessionMessage::Idle {
                outcome: IdleOutcome::Succeeded,
                ..
            })
        ));
    }

    #[test]
    fn test_36_loop_breaker_3_crash_shutdown_recovery_and_max_attempts_10() {
        let loc = LocationRef::parse("/app").expect("loc");
        let mut rt = MockRuntime::new(loc.clone(), MockVfs::new());
        let sid = SessionId::parse("ses_boot").expect("id");

        let (s1, _) = step(
            rt.state,
            InputEvent::CreateSession {
                session_id: sid.clone(),
                location: loc,
                agent: "build".to_string(),
                model: "claude-sonnet-4".to_string(),
                now_ms: 1,
            },
        );
        let (s2, _) = step(
            s1,
            InputEvent::EnqueuePrompt {
                session_id: sid.clone(),
                msg_id: MessageId::parse("u_crash").expect("id"),
                kind: InboxKind::User {
                    text: "work".to_string(),
                    files: Vec::new(),
                },
                delivery: Delivery::Queue,
                wake: true,
                now_ms: 2,
            },
        );
        // Shutdown bảo toàn write-ahead claim (`claimed_at_ms.is_some()`)!
        let (mut s_down, _) = step(s2, InputEvent::ServerShutdown { now_ms: 3 });
        assert!(s_down.sessions[&sid].projection.claimed_at_ms.is_some());
        assert!(s_down.sessions[&sid].execution.is_none());

        // Khi `resume_attempts == MAX_RESUME_ATTEMPTS` (10), BootRecover phải kết liễu thay vì crash-loop!
        s_down
            .sessions
            .get_mut(&sid)
            .expect("session")
            .projection
            .resume_attempts = MAX_RESUME_ATTEMPTS;
        let (s_exhausted, _) = step(s_down, InputEvent::BootRecover { now_ms: 4 });
        assert!(
            s_exhausted.sessions[&sid]
                .projection
                .claimed_at_ms
                .is_none()
        );
        assert!(matches!(
            s_exhausted.sessions[&sid].projection.messages.last(),
            Some(SessionMessage::Idle {
                outcome: IdleOutcome::Failed(_),
                ..
            })
        ));
        rt.state = s_exhausted;
    }

    #[test]
    fn test_37_loop_breaker_4_subagent_depth_limit() {
        let loc = LocationRef::parse("/app").expect("loc");
        let mut rt = MockRuntime::new(loc.clone(), MockVfs::new());
        rt.state.max_subagent_depth = 1;
        let sid = SessionId::parse("ses_depth").expect("id");
        rt.dispatch(InputEvent::CreateSession {
            session_id: sid.clone(),
            location: loc,
            agent: "build".to_string(),
            model: "claude-sonnet-4".to_string(),
            now_ms: 1,
        });
        rt.state.sessions.get_mut(&sid).expect("s").subagent_depth = 1;
        rt.llm_scripts.insert(
            (sid.clone(), 1),
            MockLlmScript::Respond {
                reasoning: None,
                text: "spawn".to_string(),
                tool_calls: vec![(
                    CallId::parse("c_sub").expect("id"),
                    ToolSpec::Subagent {
                        target_session: None,
                        agent: "explore".to_string(),
                        prompt: "nested".to_string(),
                    },
                    "{}".to_string(),
                )],
                finish: FinishReason::ToolCalls,
                tokens: TokenUsage::ZERO,
            },
        );
        rt.dispatch(InputEvent::EnqueuePrompt {
            session_id: sid.clone(),
            msg_id: MessageId::parse("u_depth").expect("id"),
            kind: InboxKind::User {
                text: "spawn".to_string(),
                files: Vec::new(),
            },
            delivery: Delivery::Queue,
            wake: true,
            now_ms: 2,
        });
        let tools = rt.state.sessions[&sid]
            .projection
            .messages
            .iter()
            .flat_map(SessionMessage::settled_tools)
            .collect::<Vec<_>>();
        assert!(tools[0].is_error());
    }

    #[test]
    fn test_38_loop_breaker_5_doom_loop_detector() {
        let det = DoomLoopDetector::default();
        let sig = DoomLoopDetector::signature("read", "{\"path\":\"a.rs\"}");
        assert!(!det.is_doom_loop(&[sig.clone(), sig.clone()]));
        assert!(det.is_doom_loop(&[sig.clone(), sig.clone(), sig]));

        // Xác minh qua lõi: lần lặp thứ 3 tự nâng lên cổng `doom_loop` (Ask)
        let loc = LocationRef::parse("/app").expect("loc");
        let mut rt = MockRuntime::new(loc.clone(), MockVfs::new().with_file("a.rs", "hi"));
        let sid = SessionId::parse("ses_doom").expect("id");
        rt.llm_scripts.insert(
            (sid.clone(), 1),
            MockLlmScript::Respond {
                reasoning: None,
                text: "repeat".to_string(),
                tool_calls: (1..=3)
                    .map(|i| {
                        (
                            CallId::parse(&format!("c_{i}")).expect("id"),
                            ToolSpec::Read {
                                path: "a.rs".to_string(),
                                offset: 1,
                                limit: 5,
                            },
                            "{\"path\":\"a.rs\"}".to_string(),
                        )
                    })
                    .collect(),
                finish: FinishReason::ToolCalls,
                tokens: TokenUsage::ZERO,
            },
        );
        rt.scripted_permissions
            .insert("doom_loop".to_string(), PermissionReply::Once);
        rt.dispatch(InputEvent::CreateSession {
            session_id: sid.clone(),
            location: loc,
            agent: "build".to_string(),
            model: "claude-sonnet-4".to_string(),
            now_ms: 1,
        });
        rt.dispatch(InputEvent::EnqueuePrompt {
            session_id: sid.clone(),
            msg_id: MessageId::parse("u_doom").expect("id"),
            kind: InboxKind::User {
                text: "go".to_string(),
                files: Vec::new(),
            },
            delivery: Delivery::Queue,
            wake: true,
            now_ms: 2,
        });
        let asked = rt
            .event_feed
            .drain_frames("default-sse")
            .expect("frames")
            .iter()
            .any(|f| f.contains("permission.asked"));
        assert!(asked);
    }

    #[test]
    fn test_39_permission_reply_once_always_correct_and_decline() {
        let loc = LocationRef::parse("/app").expect("loc");
        let mut rt = MockRuntime::new(loc.clone(), MockVfs::new());
        let sid = SessionId::parse("ses_perm").expect("id");
        rt.llm_scripts.insert(
            (sid.clone(), 1),
            MockLlmScript::Respond {
                reasoning: None,
                text: "run cargo".to_string(),
                tool_calls: vec![(
                    CallId::parse("c_sh").expect("id"),
                    ToolSpec::Shell {
                        command: "cargo test".to_string(),
                        cwd: "/app".to_string(),
                    },
                    "{}".to_string(),
                )],
                finish: FinishReason::ToolCalls,
                tokens: TokenUsage::ZERO,
            },
        );
        // Reject có feedback -> CorrectedError (tiếp tục lượt cho LLM sửa)
        rt.scripted_permissions.insert(
            "shell:cargo test".to_string(),
            PermissionReply::Reject {
                feedback: Some("run cargo check instead".to_string()),
            },
        );
        rt.dispatch(InputEvent::CreateSession {
            session_id: sid.clone(),
            location: loc.clone(),
            agent: "build".to_string(),
            model: "claude-sonnet-4".to_string(),
            now_ms: 1,
        });
        rt.dispatch(InputEvent::EnqueuePrompt {
            session_id: sid.clone(),
            msg_id: MessageId::parse("u_p1").expect("id"),
            kind: InboxKind::User {
                text: "test".to_string(),
                files: Vec::new(),
            },
            delivery: Delivery::Queue,
            wake: true,
            now_ms: 2,
        });
        assert!(matches!(
            rt.state.sessions[&sid].projection.messages.last(),
            Some(SessionMessage::Idle {
                outcome: IdleOutcome::Succeeded,
                ..
            })
        ));

        // Reject trơn (feedback=None) -> hủy hợp tác và nhả claim
        let mut rt2 = MockRuntime::new(loc.clone(), MockVfs::new());
        let sid2 = SessionId::parse("ses_decl").expect("id");
        rt2.llm_scripts.insert(
            (sid2.clone(), 1),
            MockLlmScript::Respond {
                reasoning: None,
                text: "run cargo".to_string(),
                tool_calls: vec![(
                    CallId::parse("c_sh2").expect("id"),
                    ToolSpec::Shell {
                        command: "cargo test".to_string(),
                        cwd: "/app".to_string(),
                    },
                    "{}".to_string(),
                )],
                finish: FinishReason::ToolCalls,
                tokens: TokenUsage::ZERO,
            },
        );
        rt2.scripted_permissions.insert(
            "shell:cargo test".to_string(),
            PermissionReply::Reject { feedback: None },
        );
        rt2.dispatch(InputEvent::CreateSession {
            session_id: sid2.clone(),
            location: loc,
            agent: "build".to_string(),
            model: "claude-sonnet-4".to_string(),
            now_ms: 1,
        });
        rt2.dispatch(InputEvent::EnqueuePrompt {
            session_id: sid2.clone(),
            msg_id: MessageId::parse("u_p2").expect("id"),
            kind: InboxKind::User {
                text: "test".to_string(),
                files: Vec::new(),
            },
            delivery: Delivery::Queue,
            wake: true,
            now_ms: 2,
        });
        assert!(matches!(
            rt2.state.sessions[&sid2].projection.messages.last(),
            Some(SessionMessage::Idle {
                outcome: IdleOutcome::Interrupted(_),
                ..
            })
        ));
    }

    #[test]
    fn test_40_subagent_async_spawn_and_background_result_wake() {
        let loc = LocationRef::parse("/app").expect("loc");
        let mut rt = MockRuntime::new(loc.clone(), MockVfs::new());
        rt.subagent_summaries
            .insert("explore".to_string(), "Found 3 modules in src/".to_string());
        let sid = SessionId::parse("ses_parent").expect("id");
        rt.llm_scripts.insert(
            (sid.clone(), 1),
            MockLlmScript::Respond {
                reasoning: None,
                text: "Delegating explore".to_string(),
                tool_calls: vec![(
                    CallId::parse("c_sub").expect("id"),
                    ToolSpec::Subagent {
                        target_session: None,
                        agent: "explore".to_string(),
                        prompt: "scan src".to_string(),
                    },
                    "{}".to_string(),
                )],
                finish: FinishReason::ToolCalls,
                tokens: TokenUsage::ZERO,
            },
        );
        rt.dispatch(InputEvent::CreateSession {
            session_id: sid.clone(),
            location: loc,
            agent: "build".to_string(),
            model: "claude-sonnet-4".to_string(),
            now_ms: 1,
        });
        rt.dispatch(InputEvent::EnqueuePrompt {
            session_id: sid.clone(),
            msg_id: MessageId::parse("u_par").expect("id"),
            kind: InboxKind::User {
                text: "explore".to_string(),
                files: Vec::new(),
            },
            delivery: Delivery::Queue,
            wake: true,
            now_ms: 2,
        });
        let has_bg = rt.state.sessions[&sid].projection.messages.iter().any(|m| {
            matches!(m, SessionMessage::Synthetic { text, .. } if text.contains("<background-result kind=\"subagent\""))
        });
        assert!(has_bg);
    }

    #[test]
    fn test_41_protocol_query_location_isolation_and_command_boundary() {
        let loc_a = LocationRef::parse("/proj/a").expect("loc");
        let loc_b = LocationRef::parse("/proj/b").expect("loc");
        let mut rt = MockRuntime::new(loc_a.clone(), MockVfs::new());
        let sid = SessionId::parse("ses_iso").expect("id");

        rt.dispatch(command_to_input(
            Command::CreateSession {
                session_id: sid.clone(),
                location: loc_a.clone(),
                agent: "build".to_string(),
                model: "gpt-5.2".to_string(),
            },
            10,
        ));
        rt.dispatch(command_to_input(
            Command::SwitchAgent {
                session_id: sid.clone(),
                agent: "plan".to_string(),
            },
            11,
        ));

        // Truy vấn từ Location B phải bị từ chối!
        let err = handle_query(
            &rt.state,
            Query::GetSession {
                session_id: sid.clone(),
                location: loc_b,
            },
        )
        .unwrap_err();
        assert!(matches!(err, ProtocolError::LocationMismatch { .. }));

        let summary = match handle_query(
            &rt.state,
            Query::GetSession {
                session_id: sid.clone(),
                location: loc_a.clone(),
            },
        )
        .expect("ok")
        {
            QueryResponse::SessionSummary(s) => s,
            _ => unreachable!(),
        };
        assert_eq!(summary.agent, "plan");

        let vis = match handle_query(
            &rt.state,
            Query::ListVisibleTools {
                session_id: sid,
                location: loc_a,
                full_code_mode: true,
            },
        )
        .expect("ok")
        {
            QueryResponse::VisibleTools(v) => v,
            _ => unreachable!(),
        };
        assert!(vis.contains("patch"));
        assert!(!vis.contains("glob"));
    }

    #[test]
    fn test_42_sse_event_feed_overflow_eviction_heartbeat_and_move() {
        let loc1 = LocationRef::parse("/one").expect("loc");
        let loc2 = LocationRef::parse("/two").expect("loc");
        let mut feed = EventFeed::new();
        feed.subscribe("slow", 2, Some(loc1.clone()), None);
        feed.subscribe("healthy", 16, Some(loc2.clone()), None);

        // Bơm sự kiện move vào cả loc1 và loc2, rồi làm tràn `slow`
        for seq in 1..=3 {
            feed.publish(&PublicBusEvent {
                id: seq,
                location: loc1.clone(),
                also_location: Some(loc2.clone()),
                event_type: "session.moved".to_string(),
                payload_json: "{}".to_string(),
            });
        }
        assert!(matches!(
            feed.drain_frames("slow"),
            Err(EventFeedError::SubscriberOverflow { capacity: 2, .. })
        ));
        assert!(feed.tick_heartbeat(HEARTBEAT_INTERVAL_MS));
        let healthy_frames = feed
            .drain_frames("healthy")
            .expect("thuê bao khỏe bình thường");
        assert!(healthy_frames[0].contains("server.connected"));
        assert!(healthy_frames.iter().any(|f| f.contains("session.moved")));
        assert_eq!(
            healthy_frames.last().map(String::as_str),
            Some(": heartbeat\n\n")
        );
        assert_eq!(feed.active_subscriber_count(), 1);
    }

    #[test]
    fn test_43_mock_runtime_compaction_overflow_shrink_e2e() {
        let loc = LocationRef::parse("/app").expect("loc");
        let mut rt = MockRuntime::new(loc.clone(), MockVfs::new());
        let sid = SessionId::parse("ses_ovf").expect("id");

        rt.llm_scripts.insert(
            (sid.clone(), 1),
            MockLlmScript::Overflow {
                estimated_tokens: 400,
            },
        );
        rt.llm_scripts.insert(
            (sid.clone(), 2),
            MockLlmScript::Respond {
                reasoning: None,
                text: "Resumed cleanly after shrink compaction".to_string(),
                tool_calls: Vec::new(),
                finish: FinishReason::Stop,
                tokens: TokenUsage::ZERO,
            },
        );
        // Lần nén 1 báo tràn -> buộc runtime kích hoạt `flatten_and_drop_oldest` qua `SHRINK_STEPS`!
        rt.compaction_scripts
            .insert(sid.clone(), vec![Err("context-overflow".to_string())]);

        rt.dispatch(InputEvent::CreateSession {
            session_id: sid.clone(),
            location: loc,
            agent: "build".to_string(),
            model: "claude-sonnet-4".to_string(),
            now_ms: 1,
        });
        rt.dispatch(InputEvent::EnqueuePrompt {
            session_id: sid.clone(),
            msg_id: MessageId::parse("u_ovf").expect("id"),
            kind: InboxKind::User {
                text: "Big task ".repeat(10),
                files: Vec::new(),
            },
            delivery: Delivery::Queue,
            wake: true,
            now_ms: 2,
        });
        let has_completed_comp = rt.state.sessions[&sid].projection.messages.iter().any(|m| {
            matches!(
                m,
                SessionMessage::Compaction {
                    status: CompactionStatus::Completed,
                    summary,
                    ..
                } if summary.contains("Compacted to <=")
            )
        });
        assert!(has_completed_comp);
    }

    #[test]
    fn test_44_mock_runtime_deterministic_replay_identical() {
        let run_once = || {
            let loc = LocationRef::parse("/det").expect("loc");
            let vfs = MockVfs::new().with_file("main.rs", "fn main() {}\n");
            let mut rt = MockRuntime::new(loc.clone(), vfs);
            let sid = SessionId::parse("ses_det").expect("id");
            rt.llm_scripts.insert(
                (sid.clone(), 1),
                MockLlmScript::Respond {
                    reasoning: Some("plan edit".to_string()),
                    text: "editing".to_string(),
                    tool_calls: vec![(
                        CallId::parse("c1").expect("id"),
                        ToolSpec::Edit {
                            path: "main.rs".to_string(),
                            old_string: "fn main() {}".to_string(),
                            new_string: "fn main() { println!(\"ok\"); }".to_string(),
                            replace_all: false,
                        },
                        "{}".to_string(),
                    )],
                    finish: FinishReason::ToolCalls,
                    tokens: TokenUsage {
                        input: 500,
                        output: 80,
                        reasoning: 20,
                        cache_read: 0,
                        cache_write: 100,
                    },
                },
            );
            rt.dispatch(InputEvent::CreateSession {
                session_id: sid.clone(),
                location: loc.clone(),
                agent: "build".to_string(),
                model: "claude-sonnet-4".to_string(),
                now_ms: 100,
            });
            rt.dispatch(InputEvent::EnqueuePrompt {
                session_id: sid.clone(),
                msg_id: MessageId::parse("u1").expect("id"),
                kind: InboxKind::User {
                    text: "print ok".to_string(),
                    files: Vec::new(),
                },
                delivery: Delivery::Queue,
                wake: true,
                now_ms: 110,
            });
            let tree = rt
                .tree_stores
                .get_mut(&loc)
                .expect("store")
                .capture(&rt.vfs_by_location[&loc], &[]);
            (
                rt.state.sessions[&sid].log.clone(),
                rt.state.sessions[&sid].projection.clone(),
                tree,
                rt.event_feed.drain_frames("default-sse").expect("sse"),
                sha256_hex(
                    rt.vfs_by_location[&loc]
                        .get("main.rs")
                        .expect("file")
                        .as_bytes(),
                ),
            )
        };

        assert_eq!(run_once(), run_once());
    }

    #[test]
    fn test_45_boot_recover_resumes_dangling_tool_and_increments_attempts() {
        let loc = LocationRef::parse("/app").expect("loc");
        let mut rt = MockRuntime::new(loc.clone(), MockVfs::new().with_file("a.rs", "x"));
        let sid = SessionId::parse("ses_rec_ok").expect("id");

        let (s1, _) = step(
            std::mem::replace(
                &mut rt.state,
                super::coordinator::CoreState::new(Default::default(), BTreeMap::new()),
            ),
            InputEvent::CreateSession {
                session_id: sid.clone(),
                location: loc,
                agent: "build".to_string(),
                model: "claude-sonnet-4".to_string(),
                now_ms: 1,
            },
        );
        let (s2, _) = step(
            s1,
            InputEvent::EnqueuePrompt {
                session_id: sid.clone(),
                msg_id: MessageId::parse("u_rec").expect("id"),
                kind: InboxKind::User {
                    text: "edit".to_string(),
                    files: Vec::new(),
                },
                delivery: Delivery::Queue,
                wake: true,
                now_ms: 2,
            },
        );
        let ast_id = s2.sessions[&sid]
            .execution
            .as_ref()
            .expect("slot")
            .active_msg_id
            .clone()
            .expect("msg");
        // Giả lập đang treo ở một tool call khi nhận ServerShutdown
        let (s3, _) = step(
            s2,
            InputEvent::LlmStepFinished {
                session_id: sid.clone(),
                msg_id: ast_id,
                text: "reading".to_string(),
                reasoning: None,
                tool_calls: vec![(
                    CallId::parse("c_hang").expect("id"),
                    "read".to_string(),
                    ToolSpec::Read {
                        path: "a.rs".to_string(),
                        offset: 1,
                        limit: 5,
                    },
                    "{}".to_string(),
                )],
                finish: FinishReason::ToolCalls,
                usage: UsageRecord::ZERO,
                now_ms: 3,
            },
        );
        let (s_down, _) = step(s3, InputEvent::ServerShutdown { now_ms: 4 });
        assert!(s_down.sessions[&sid].projection.claimed_at_ms.is_some());

        // BootRecover tích cực: khép tool treo bằng lỗi hồi phục, bơm notice khởi động lại, tăng attempts lên 1 và chạy tiếp tới hoàn tất!
        rt.state = s_down;
        rt.dispatch(InputEvent::BootRecover { now_ms: 5 });
        let msgs = &rt.state.sessions[&sid].projection.messages;
        assert!(msgs.iter().any(|m| {
            matches!(m, SessionMessage::Synthetic { text, .. } if text.contains("server restarted"))
        }));
        assert!(matches!(
            msgs.last(),
            Some(SessionMessage::Idle {
                outcome: IdleOutcome::Succeeded,
                ..
            })
        ));
        // Sau khi kết thúc sạch, claim và resume_attempts được đặt lại về 0!
        assert!(rt.state.sessions[&sid].projection.claimed_at_ms.is_none());
        assert_eq!(rt.state.sessions[&sid].projection.resume_attempts, 0);
    }
}
