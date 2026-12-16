#![forbid(unsafe_code)]

//! Chương 52: Tầng lưu trữ đệm phân tán Redis & Hàng đợi thông điệp
//! (Distributed Caching with Redis & Message Queuing).
//!
//! Crate này hiện thực hóa kiến trúc bộ đệm phân tán kiểu Redis và hàng đợi thông
//! điệp tin cậy bằng **100% Rust 2024 thuần `std`** với bốn mô-đun tách biệt:
//! - [`clock`]: Đồng hồ trừu tượng (`Clock`), đồng hồ ảo tất định (`VirtualClock`)
//!   và đồng hồ đơn điệu (`MonotonicClock`) giúp kiểm thử biên TTL / Lease tại `0 ms`.
//! - [`resp_codec`]: Bộ mã hóa và giải mã khung giao thức RESP2 có kiểm tra biên
//!   an toàn, chống tràn độ sâu và hỗ trợ đọc pipeline nhiều lệnh liên tiếp.
//! - [`cache`]: Động cơ đệm `SafeCacheEngine` tích hợp cấu trúc `ArenaLruStore`
//!   $O(1)$ không `unsafe`, `TtlPolicy` kèm Jitter chống Cache Avalanche, `BloomFilter`
//!   và `NegativeSentinel` chống Cache Penetration, khóa nạp `Single-Flight` chống
//!   Cache Stampede cùng cả ba mô thức Cache-Aside, Write-Through và Write-Behind.
//! - [`queue`]: Hàng đợi `ReliableMessageQueue` giới hạn dung lượng (back-pressure),
//!   triệt tiêu trùng lặp theo khóa lũy đẳng (idempotency), cơ chế thuê bao thời hạn
//!   (visibility timeout / lease), `ack`/`nack`, và hàng đợi thư chết (DLQ).

pub mod clock {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::Instant;

    /// Giao ước trừu tượng hóa nguồn thời gian mili-giây cho tầng Cache và Queue.
    pub trait Clock: Send + Sync {
        /// Trả về dấu thời gian đơn điệu hiện tại tính bằng mili-giây.
        fn now_ms(&self) -> u64;
    }

    /// Đồng hồ ảo tất định phục vụ mô phỏng và kiểm thử biên chính xác từng mili-giây.
    #[derive(Debug)]
    pub struct VirtualClock {
        now_ms: AtomicU64,
    }

    impl VirtualClock {
        /// Khởi tạo đồng hồ ảo tại mốc `initial_ms`.
        pub fn new(initial_ms: u64) -> Self {
            Self {
                now_ms: AtomicU64::new(initial_ms),
            }
        }

        /// Tua thời gian tiến thêm `delta_ms` mili-giây và trả về mốc mới.
        pub fn advance(&self, delta_ms: u64) -> u64 {
            let prev = self.now_ms.fetch_add(delta_ms, Ordering::SeqCst);
            prev.saturating_add(delta_ms)
        }

        /// Đặt đồng hồ ảo về một mốc tuyệt đối mới.
        pub fn set(&self, new_ms: u64) {
            self.now_ms.store(new_ms, Ordering::SeqCst);
        }
    }

    impl Clock for VirtualClock {
        fn now_ms(&self) -> u64 {
            self.now_ms.load(Ordering::SeqCst)
        }
    }

    /// Đồng hồ thời gian thực dựa trên `std::time::Instant` cho môi trường chạy thật.
    #[derive(Debug)]
    pub struct MonotonicClock {
        epoch: Instant,
    }

    impl MonotonicClock {
        /// Khởi tạo đồng hồ lấy mốc gốc tại thời điểm gọi `new`.
        pub fn new() -> Self {
            Self {
                epoch: Instant::now(),
            }
        }
    }

    impl Default for MonotonicClock {
        fn default() -> Self {
            Self::new()
        }
    }

    impl Clock for MonotonicClock {
        fn now_ms(&self) -> u64 {
            self.epoch.elapsed().as_millis() as u64
        }
    }
}

pub mod resp_codec {
    use std::fmt::{self, Display};

    /// Độ sâu lồng nhau tối đa cho kiểu Array trong RESP2 nhằm chặn tấn công tràn ngăn xếp.
    pub const MAX_RESP_DEPTH: usize = 16;
    /// Kích thước tải trọng tối đa cho mỗi Bulk String (16 MiB) nhằm chặn cấp phát OOM.
    pub const MAX_BULK_LEN: usize = 16 * 1024 * 1024;

    /// Các khung dữ liệu chuẩn của giao thức Redis Serialization Protocol v2 (RESP2).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum RespValue {
        SimpleString(String),
        Error(String),
        Integer(i64),
        BulkString(Option<Vec<u8>>),
        Array(Option<Vec<RespValue>>),
    }

    impl RespValue {
        /// Tạo nhanh một khung Bulk String từ chuỗi UTF-8.
        pub fn bulk(text: impl AsRef<[u8]>) -> Self {
            Self::BulkString(Some(text.as_ref().to_vec()))
        }

        /// Tạo một lệnh Redis chuẩn dưới dạng mảng các Bulk String (ví dụ `SET k v`).
        pub fn command(parts: &[&str]) -> Self {
            Self::Array(Some(parts.iter().map(|p| Self::bulk(*p)).collect()))
        }
    }

    /// Lỗi giải mã khung dây RESP2 từ luồng byte không tin cậy.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum RespError {
        Incomplete,
        InvalidPrefix(u8),
        InvalidInteger(String),
        InvalidLength(i64),
        InvalidUtf8,
        MissingCrlf,
        NestingTooDeep,
        LengthLimitExceeded(usize),
    }

    impl Display for RespError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::Incomplete => write!(f, "khung RESP2 chưa hoàn chỉnh"),
                Self::InvalidPrefix(b) => write!(f, "tiền tố RESP2 không hợp lệ: 0x{b:02x}"),
                Self::InvalidInteger(s) => write!(f, "giá trị số nguyên RESP2 không hợp lệ: '{s}'"),
                Self::InvalidLength(n) => write!(f, "độ dài RESP2 không hợp lệ: {n}"),
                Self::InvalidUtf8 => write!(f, "chuỗi RESP2 không phải UTF-8 hợp lệ"),
                Self::MissingCrlf => write!(f, "thiếu dấu kết thúc CRLF trong khung RESP2"),
                Self::NestingTooDeep => {
                    write!(f, "mảng RESP2 lồng nhau vượt quá {MAX_RESP_DEPTH} tầng")
                }
                Self::LengthLimitExceeded(n) => {
                    write!(f, "kích thước khung {n} byte vượt giới hạn")
                }
            }
        }
    }

    impl std::error::Error for RespError {}

    /// Tuần tự hóa một giá trị [`RespValue`] thành luồng byte RESP2.
    pub fn encode(value: &RespValue) -> Vec<u8> {
        let mut out = Vec::with_capacity(64);
        encode_into(value, &mut out);
        out
    }

    /// Tuần tự hóa nhiều lệnh liên tiếp vào cùng một bộ đệm TCP (Redis Pipelining).
    pub fn encode_pipeline(commands: &[RespValue]) -> Vec<u8> {
        let mut out = Vec::with_capacity(commands.len().saturating_mul(32));
        for cmd in commands {
            encode_into(cmd, &mut out);
        }
        out
    }

    fn encode_into(value: &RespValue, out: &mut Vec<u8>) {
        match value {
            RespValue::SimpleString(s) => {
                out.push(b'+');
                out.extend_from_slice(s.as_bytes());
                out.extend_from_slice(b"\r\n");
            }
            RespValue::Error(msg) => {
                out.push(b'-');
                out.extend_from_slice(msg.as_bytes());
                out.extend_from_slice(b"\r\n");
            }
            RespValue::Integer(n) => {
                out.push(b':');
                out.extend_from_slice(n.to_string().as_bytes());
                out.extend_from_slice(b"\r\n");
            }
            RespValue::BulkString(None) => {
                out.extend_from_slice(b"$-1\r\n");
            }
            RespValue::BulkString(Some(bytes)) => {
                out.push(b'$');
                out.extend_from_slice(bytes.len().to_string().as_bytes());
                out.extend_from_slice(b"\r\n");
                out.extend_from_slice(bytes);
                out.extend_from_slice(b"\r\n");
            }
            RespValue::Array(None) => {
                out.extend_from_slice(b"*-1\r\n");
            }
            RespValue::Array(Some(items)) => {
                out.push(b'*');
                out.extend_from_slice(items.len().to_string().as_bytes());
                out.extend_from_slice(b"\r\n");
                for item in items {
                    encode_into(item, out);
                }
            }
        }
    }

    /// Giải mã đúng một khung RESP2 từ đầu lát cắt `input`, trả về `(giá_trị, số_byte_đã_đọc)`.
    pub fn decode_one(input: &[u8]) -> Result<(RespValue, usize), RespError> {
        decode_at(input, 0, 0)
    }

    /// Giải mã toàn bộ các khung liên tiếp trong bộ đệm pipelining.
    pub fn decode_pipeline(input: &[u8]) -> Result<Vec<RespValue>, RespError> {
        let mut cursor = 0;
        let mut frames = Vec::new();
        while cursor < input.len() {
            let (frame, consumed) = decode_at(input, cursor, 0)?;
            frames.push(frame);
            cursor = cursor.saturating_add(consumed);
        }
        Ok(frames)
    }

    fn find_crlf(input: &[u8], start: usize) -> Option<usize> {
        let mut i = start;
        while i + 1 < input.len() {
            if input[i] == b'\r' && input[i + 1] == b'\n' {
                return Some(i);
            }
            i += 1;
        }
        None
    }

    fn parse_line_str(input: &[u8], start: usize) -> Result<(&str, usize), RespError> {
        let end = find_crlf(input, start).ok_or(RespError::Incomplete)?;
        let line = std::str::from_utf8(&input[start..end]).map_err(|_| RespError::InvalidUtf8)?;
        Ok((line, end + 2))
    }

    fn parse_i64(input: &[u8], start: usize) -> Result<(i64, usize), RespError> {
        let (line, next) = parse_line_str(input, start)?;
        let num = line
            .parse::<i64>()
            .map_err(|_| RespError::InvalidInteger(line.to_string()))?;
        Ok((num, next))
    }

    fn decode_at(
        input: &[u8],
        start: usize,
        depth: usize,
    ) -> Result<(RespValue, usize), RespError> {
        if depth > MAX_RESP_DEPTH {
            return Err(RespError::NestingTooDeep);
        }
        let prefix = *input.get(start).ok_or(RespError::Incomplete)?;
        let body_start = start + 1;
        match prefix {
            b'+' => {
                let (s, next) = parse_line_str(input, body_start)?;
                Ok((RespValue::SimpleString(s.to_string()), next - start))
            }
            b'-' => {
                let (s, next) = parse_line_str(input, body_start)?;
                Ok((RespValue::Error(s.to_string()), next - start))
            }
            b':' => {
                let (n, next) = parse_i64(input, body_start)?;
                Ok((RespValue::Integer(n), next - start))
            }
            b'$' => {
                let (len, data_start) = parse_i64(input, body_start)?;
                if len == -1 {
                    return Ok((RespValue::BulkString(None), data_start - start));
                }
                if len < -1 {
                    return Err(RespError::InvalidLength(len));
                }
                let byte_len = usize::try_from(len).map_err(|_| RespError::InvalidLength(len))?;
                if byte_len > MAX_BULK_LEN {
                    return Err(RespError::LengthLimitExceeded(byte_len));
                }
                let data_end = data_start
                    .checked_add(byte_len)
                    .ok_or(RespError::LengthLimitExceeded(byte_len))?;
                let frame_end = data_end
                    .checked_add(2)
                    .ok_or(RespError::LengthLimitExceeded(byte_len))?;
                if frame_end > input.len() {
                    return Err(RespError::Incomplete);
                }
                if &input[data_end..frame_end] != b"\r\n" {
                    return Err(RespError::MissingCrlf);
                }
                let payload = input[data_start..data_end].to_vec();
                Ok((RespValue::BulkString(Some(payload)), frame_end - start))
            }
            b'*' => {
                let (len, mut cursor) = parse_i64(input, body_start)?;
                if len == -1 {
                    return Ok((RespValue::Array(None), cursor - start));
                }
                if len < -1 {
                    return Err(RespError::InvalidLength(len));
                }
                let count = usize::try_from(len).map_err(|_| RespError::InvalidLength(len))?;
                let remaining_bytes = input.len().saturating_sub(cursor);
                let mut items = Vec::with_capacity(count.min(remaining_bytes));
                for _ in 0..count {
                    let (item, consumed) = decode_at(input, cursor, depth + 1)?;
                    items.push(item);
                    cursor = cursor.saturating_add(consumed);
                }
                Ok((RespValue::Array(Some(items)), cursor - start))
            }
            other => Err(RespError::InvalidPrefix(other)),
        }
    }
}

pub mod cache {
    use crate::clock::Clock;
    use std::collections::{HashMap, VecDeque};
    use std::fmt::{self, Display};
    use std::hash::Hash;
    use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex, MutexGuard};

    /// Lỗi vận hành của tầng bộ đệm phân tán.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum CacheError {
        InvalidConfig(&'static str),
        EmptyKey,
        BackendUnavailable,
        LockPoisoned,
    }

    impl Display for CacheError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::InvalidConfig(msg) => write!(f, "cấu hình bộ đệm không hợp lệ: {msg}"),
                Self::EmptyKey => write!(f, "khóa bộ đệm không được để trống"),
                Self::BackendUnavailable => write!(f, "cơ sở dữ liệu nguồn tạm thời mất khả dụng"),
                Self::LockPoisoned => write!(f, "khóa đồng bộ Mutex bị nhiễm độc"),
            }
        }
    }

    impl std::error::Error for CacheError {}

    /// Nguồn gốc của dữ liệu trả về từ [`SafeCacheEngine::get_or_load`].
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum CacheSource {
        /// Trúng bộ đệm trên RAM ngay ở đường dẫn nhanh.
        MemoryHit,
        /// Trúng giá trị đánh dấu rỗng đã đệm sẵn (chống Cache Penetration).
        NegativeHit,
        /// Bị chặn ngay bởi Bloom Filter do khóa chắc chắn không tồn tại.
        BloomRejected,
        /// Luồng dẫn đầu duy nhất được phép truy vấn nguồn khi xảy ra Cache Miss.
        SingleFlightLeader,
        /// Luồng theo sau xếp hàng gộp kết quả từ luồng dẫn đầu mà không chạm DB.
        SingleFlightCoalesced,
    }

    /// Kết quả đọc qua chiến lược Cache-Aside bảo vệ đa tầng.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct CacheReadResult<V> {
        pub value: Option<V>,
        pub source: CacheSource,
    }

    /// Giá trị lưu trong bộ đệm hỗ trợ cả dữ liệu dương tính và đánh dấu âm tính.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum CachedValue<V> {
        Positive(V),
        NegativeSentinel,
    }

    /// Hàm băm FNV-1a 64-bit tất định không phụ thuộc hạt giống ngẫu nhiên mỗi tiến trình.
    pub fn fnv1a_64(bytes: &[u8]) -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        for &b in bytes {
            hash ^= u64::from(b);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
        hash
    }

    /// Hàm trộn bit SplitMix64 dùng cho double hashing và phân tán TTL Jitter.
    pub fn splitmix64(mut x: u64) -> u64 {
        x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = x;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// Chính sách thời gian sống (TTL) có Jitter chống Cache Avalanche và TTL ngắn cho khóa rỗng.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct TtlPolicy {
        pub base_ttl_ms: u64,
        pub jitter_ms: u64,
        pub negative_ttl_ms: u64,
    }

    impl TtlPolicy {
        /// Khởi tạo chính sách TTL hợp lệ; từ chối giá trị 0 làm mất tác dụng bộ đệm.
        pub fn new(
            base_ttl_ms: u64,
            jitter_ms: u64,
            negative_ttl_ms: u64,
        ) -> Result<Self, CacheError> {
            if base_ttl_ms == 0 {
                return Err(CacheError::InvalidConfig("base_ttl_ms phải lớn hơn 0"));
            }
            if negative_ttl_ms == 0 {
                return Err(CacheError::InvalidConfig("negative_ttl_ms phải lớn hơn 0"));
            }
            Ok(Self {
                base_ttl_ms,
                jitter_ms,
                negative_ttl_ms,
            })
        }

        /// Tính TTL thực tế kèm độ lệch tất định theo khóa để rải đều thời điểm hết hạn.
        pub fn effective_ttl_ms(&self, key_seed: u64) -> u64 {
            if self.jitter_ms == 0 {
                return self.base_ttl_ms;
            }
            let mixed = splitmix64(key_seed);
            let offset = mixed % (self.jitter_ms.saturating_add(1));
            self.base_ttl_ms.saturating_add(offset)
        }
    }

    /// Giới hạn bit tối đa của Bloom Filter (64M bit = 8 MiB) để chặn cấp phát quá cỡ.
    pub const MAX_BLOOM_BITS: usize = 64 * 1024 * 1024;

    /// Bộ lọc xác suất Bloom Filter đóng gói bằng mảng bit `Vec<u64>` theo phương pháp
    /// băm kép Kirsch–Mitzenmacher: bảo đảm 0% âm tính giả (false negative).
    #[derive(Debug, Clone)]
    pub struct BloomFilter {
        words: Vec<u64>,
        bit_count: usize,
        hash_count: usize,
        inserted: usize,
    }

    impl BloomFilter {
        /// Tạo Bloom Filter với số bit `bit_count` và số hàm băm `hash_count` chỉ định trước.
        pub fn new(bit_count: usize, hash_count: usize) -> Result<Self, CacheError> {
            if bit_count == 0 || bit_count > MAX_BLOOM_BITS {
                return Err(CacheError::InvalidConfig(
                    "bit_count phải nằm trong khoảng 1..=MAX_BLOOM_BITS",
                ));
            }
            if hash_count == 0 {
                return Err(CacheError::InvalidConfig("hash_count phải lớn hơn 0"));
            }
            let word_len = bit_count.div_ceil(64);
            Ok(Self {
                words: vec![0u64; word_len],
                bit_count,
                hash_count,
                inserted: 0,
            })
        }

        /// Tính kích thước tối ưu $m$ và số hàm băm $k$ từ số phần tử kỳ vọng $n$ và tỷ lệ
        /// dương tính giả mục tiêu $p \in (0, 1)$.
        pub fn optimal(
            expected_items: usize,
            false_positive_rate: f64,
        ) -> Result<Self, CacheError> {
            if expected_items == 0 {
                return Err(CacheError::InvalidConfig("expected_items phải lớn hơn 0"));
            }
            if !(false_positive_rate > 0.0 && false_positive_rate < 1.0) {
                return Err(CacheError::InvalidConfig(
                    "false_positive_rate phải nằm trong khoảng mở (0.0, 1.0)",
                ));
            }
            let n = expected_items as f64;
            let ln2 = std::f64::consts::LN_2;
            let m_float = -(n * false_positive_rate.ln()) / (ln2 * ln2);
            if !m_float.is_finite() || m_float > (MAX_BLOOM_BITS as f64) {
                return Err(CacheError::InvalidConfig(
                    "kích thước Bloom Filter vượt quá giới hạn bộ nhớ cho phép",
                ));
            }
            let bit_count = (m_float.ceil() as usize).max(64);
            let k_float = (bit_count as f64 / n) * ln2;
            let hash_count = (k_float.round() as usize).clamp(1, 32);
            Self::new(bit_count, hash_count)
        }

        /// Ghi nhận một khóa hợp lệ vào mảng bit.
        pub fn insert(&mut self, key: &[u8]) {
            let (h1, h2) = self.pair_hashes(key);
            let m = self.bit_count as u64;
            for i in 0..self.hash_count {
                let idx = (h1.wrapping_add((i as u64).wrapping_mul(h2)) % m) as usize;
                self.words[idx / 64] |= 1u64 << (idx % 64);
            }
            self.inserted += 1;
        }

        /// Kiểm tra một khóa có *khả năng* tồn tại hay *chắc chắn không tồn tại* (`false`).
        pub fn might_contain(&self, key: &[u8]) -> bool {
            let (h1, h2) = self.pair_hashes(key);
            let m = self.bit_count as u64;
            for i in 0..self.hash_count {
                let idx = (h1.wrapping_add((i as u64).wrapping_mul(h2)) % m) as usize;
                if (self.words[idx / 64] & (1u64 << (idx % 64))) == 0 {
                    return false;
                }
            }
            true
        }

        /// Trả về tổng số bit của bộ lọc.
        pub fn bit_count(&self) -> usize {
            self.bit_count
        }

        /// Trả về số hàm băm độc lập $k$ đang dùng.
        pub fn hash_count(&self) -> usize {
            self.hash_count
        }

        /// Số phần tử đã nạp vào bộ lọc.
        pub fn inserted_count(&self) -> usize {
            self.inserted
        }

        /// Ước lượng lý thuyết xác suất dương tính giả tại mật độ hiện tại.
        pub fn estimated_fp_rate(&self) -> f64 {
            let k = self.hash_count as f64;
            let n = self.inserted as f64;
            let m = self.bit_count as f64;
            (1.0 - (-k * n / m).exp()).powf(k)
        }

        fn pair_hashes(&self, key: &[u8]) -> (u64, u64) {
            let h1 = fnv1a_64(key);
            let h2 = splitmix64(h1 ^ 0xa076_1d64_78bd_642f) | 1;
            (h1, h2)
        }
    }

    #[derive(Debug, Clone)]
    struct ArenaNode<K, V> {
        key: K,
        value: V,
        expires_at_ms: u64,
        prev: Option<usize>,
        next: Option<usize>,
    }

    /// Kết quả nội bộ khi tra cứu một mục trong [`ArenaLruStore`].
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum StoreLookup<V> {
        Hit(V),
        Expired,
        Miss,
    }

    /// Bộ lưu trữ LRU kết hợp hết hạn TTL đạt độ phức tạp $O(1)$ cho mọi thao tác
    /// `get`, `insert` và đào thải LRU mà **không dùng một dòng `unsafe` nào** nhờ danh
    /// sách liên kết đôi dựa trên chỉ số mảng (`Arena Index Doubly-Linked List`).
    #[derive(Debug)]
    pub struct ArenaLruStore<K, V> {
        capacity: usize,
        nodes: Vec<Option<ArenaNode<K, V>>>,
        free_slots: Vec<usize>,
        index: HashMap<K, usize>,
        head: Option<usize>,
        tail: Option<usize>,
    }

    impl<K: Hash + Eq + Clone, V: Clone> ArenaLruStore<K, V> {
        /// Khởi tạo bộ lưu trữ với dung lượng tối đa `capacity > 0`.
        pub fn new(capacity: usize) -> Result<Self, CacheError> {
            if capacity == 0 {
                return Err(CacheError::InvalidConfig("capacity phải lớn hơn 0"));
            }
            Ok(Self {
                capacity,
                nodes: Vec::with_capacity(capacity.min(1024)),
                free_slots: Vec::new(),
                index: HashMap::with_capacity(capacity.min(1024)),
                head: None,
                tail: None,
            })
        }

        /// Tra cứu khóa tại mốc `now_ms`. Nếu còn hạn: đẩy lên đầu MRU trong $O(1)$.
        /// Nếu quá hạn (`now_ms >= expires_at_ms`): dọn khỏi bộ nhớ và báo `Expired`.
        pub fn get(&mut self, key: &K, now_ms: u64) -> StoreLookup<V> {
            let Some(&idx) = self.index.get(key) else {
                return StoreLookup::Miss;
            };
            let expired = self.nodes[idx]
                .as_ref()
                .map(|node| now_ms >= node.expires_at_ms)
                .unwrap_or(true);
            if expired {
                self.remove_slot(idx);
                return StoreLookup::Expired;
            }
            self.move_to_front(idx);
            let value = self.nodes[idx]
                .as_ref()
                .expect("slot hợp lệ trong index")
                .value
                .clone();
            StoreLookup::Hit(value)
        }

        /// Chèn hoặc cập nhật khóa kèm thời điểm hết hạn `expires_at_ms`.
        /// Nếu đầy dung lượng, đào thải nút đuôi LRU trong $O(1)$ và trả về `(K, V)` bị loại.
        pub fn insert(&mut self, key: K, value: V, expires_at_ms: u64) -> Option<(K, V)> {
            if let Some(&idx) = self.index.get(&key) {
                if let Some(node) = self.nodes[idx].as_mut() {
                    node.value = value;
                    node.expires_at_ms = expires_at_ms;
                }
                self.move_to_front(idx);
                return None;
            }

            let mut evicted = None;
            if self.index.len() >= self.capacity
                && let Some(lru_idx) = self.tail
            {
                evicted = self.remove_slot(lru_idx);
            }

            let new_node = ArenaNode {
                key: key.clone(),
                value,
                expires_at_ms,
                prev: None,
                next: None,
            };
            let idx = if let Some(reused) = self.free_slots.pop() {
                self.nodes[reused] = Some(new_node);
                reused
            } else {
                let next_idx = self.nodes.len();
                self.nodes.push(Some(new_node));
                next_idx
            };

            self.index.insert(key, idx);
            self.attach_front(idx);
            evicted
        }

        /// Xóa tường minh một khóa khỏi bộ đệm.
        pub fn remove(&mut self, key: &K) -> Option<V> {
            let idx = *self.index.get(key)?;
            self.remove_slot(idx).map(|(_, v)| v)
        }

        /// Quét chủ động toàn bộ các mục đã quá hạn tại thời điểm `now_ms`.
        pub fn purge_expired(&mut self, now_ms: u64) -> usize {
            let mut expired_indices = Vec::new();
            let mut cursor = self.head;
            while let Some(idx) = cursor {
                if let Some(node) = self.nodes[idx].as_ref() {
                    if now_ms >= node.expires_at_ms {
                        expired_indices.push(idx);
                    }
                    cursor = node.next;
                } else {
                    break;
                }
            }
            let count = expired_indices.len();
            for idx in expired_indices {
                self.remove_slot(idx);
            }
            count
        }

        /// Số lượng mục đang sống trong bộ nhớ đệm.
        pub fn len(&self) -> usize {
            self.index.len()
        }

        /// Trả về `true` nếu bộ đệm đang rỗng.
        pub fn is_empty(&self) -> bool {
            self.index.is_empty()
        }

        /// Dung lượng tối đa cho phép.
        pub fn capacity(&self) -> usize {
            self.capacity
        }

        /// Số lượng ô nhớ Arena từng cấp phát (dùng kiểm chứng tái sử dụng ô nhớ trống).
        pub fn allocated_slots(&self) -> usize {
            self.nodes.len()
        }

        /// Liệt kê thứ tự khóa từ mới dùng nhất (MRU) tới ít dùng nhất (LRU).
        pub fn lru_order_keys(&self) -> Vec<K> {
            let mut keys = Vec::with_capacity(self.index.len());
            let mut cursor = self.head;
            while let Some(idx) = cursor {
                if let Some(node) = self.nodes[idx].as_ref() {
                    keys.push(node.key.clone());
                    cursor = node.next;
                } else {
                    break;
                }
            }
            keys
        }

        fn detach(&mut self, idx: usize) {
            let (prev, next) = {
                let node = self.nodes[idx].as_ref().expect("slot tồn tại để detach");
                (node.prev, node.next)
            };
            if let Some(p) = prev {
                if let Some(p_node) = self.nodes[p].as_mut() {
                    p_node.next = next;
                }
            } else {
                self.head = next;
            }
            if let Some(n) = next {
                if let Some(n_node) = self.nodes[n].as_mut() {
                    n_node.prev = prev;
                }
            } else {
                self.tail = prev;
            }
            if let Some(node) = self.nodes[idx].as_mut() {
                node.prev = None;
                node.next = None;
            }
        }

        fn attach_front(&mut self, idx: usize) {
            let old_head = self.head;
            if let Some(node) = self.nodes[idx].as_mut() {
                node.prev = None;
                node.next = old_head;
            }
            if let Some(h) = old_head {
                if let Some(h_node) = self.nodes[h].as_mut() {
                    h_node.prev = Some(idx);
                }
            } else {
                self.tail = Some(idx);
            }
            self.head = Some(idx);
        }

        fn move_to_front(&mut self, idx: usize) {
            if self.head == Some(idx) {
                return;
            }
            self.detach(idx);
            self.attach_front(idx);
        }

        fn remove_slot(&mut self, idx: usize) -> Option<(K, V)> {
            self.detach(idx);
            let node = self.nodes[idx].take()?;
            self.index.remove(&node.key);
            self.free_slots.push(idx);
            Some((node.key, node.value))
        }
    }

    /// Giao ước kho lưu trữ nguồn (Database) phục vụ Cache-Aside, Write-Through và Write-Behind.
    pub trait BackingStore<K, V>: Send + Sync {
        /// Đọc bản ghi theo khóa từ nguồn dữ liệu chính.
        fn load(&self, key: &K) -> Result<Option<V>, CacheError>;
        /// Ghi một bản ghi xuống nguồn dữ liệu chính.
        fn save(&self, key: &K, value: &V) -> Result<(), CacheError>;
        /// Ghi theo lô nhiều bản ghi cho đường dẫn Write-Behind.
        fn save_batch(&self, items: &[(K, V)]) -> Result<usize, CacheError> {
            for (k, v) in items {
                self.save(k, v)?;
            }
            Ok(items.len())
        }
    }

    /// Kho dữ liệu chính giả lập trên RAM hỗ trợ mô phỏng sập mạng và đếm số truy vấn.
    #[derive(Debug)]
    pub struct InMemoryBackingStore<K, V> {
        rows: Mutex<HashMap<K, V>>,
        down: AtomicBool,
        load_calls: AtomicU64,
        save_calls: AtomicU64,
        batch_calls: AtomicU64,
    }

    impl<K: Hash + Eq + Clone, V: Clone> InMemoryBackingStore<K, V> {
        /// Tạo kho dữ liệu nguồn rỗng.
        pub fn new() -> Self {
            Self {
                rows: Mutex::new(HashMap::new()),
                down: AtomicBool::new(false),
                load_calls: AtomicU64::new(0),
                save_calls: AtomicU64::new(0),
                batch_calls: AtomicU64::new(0),
            }
        }

        /// Chèn trực tiếp bản ghi khởi tạo vào kho dữ liệu chính.
        pub fn seed(&self, key: K, value: V) {
            if let Ok(mut guard) = self.rows.lock() {
                guard.insert(key, value);
            }
        }

        /// Bật hoặc tắt trạng thái mất kết nối của kho dữ liệu chính.
        pub fn set_down(&self, is_down: bool) {
            self.down.store(is_down, Ordering::SeqCst);
        }

        /// Tổng số lần truy vấn đọc thực sự chạm vào kho dữ liệu.
        pub fn load_calls(&self) -> u64 {
            self.load_calls.load(Ordering::SeqCst)
        }

        /// Tổng số lần ghi đơn lẻ xuống kho dữ liệu.
        pub fn save_calls(&self) -> u64 {
            self.save_calls.load(Ordering::SeqCst)
        }

        /// Tổng số lượt xả lô `save_batch` đã gọi vào kho dữ liệu.
        pub fn batch_calls(&self) -> u64 {
            self.batch_calls.load(Ordering::SeqCst)
        }

        /// Đọc giá trị hiện lưu trong kho dữ liệu nguồn (phục vụ kiểm tra).
        pub fn read_raw(&self, key: &K) -> Option<V> {
            self.rows.lock().ok().and_then(|g| g.get(key).cloned())
        }
    }

    impl<K: Hash + Eq + Clone, V: Clone> Default for InMemoryBackingStore<K, V> {
        fn default() -> Self {
            Self::new()
        }
    }

    impl<K: Hash + Eq + Clone + Send + Sync, V: Clone + Send + Sync> BackingStore<K, V>
        for InMemoryBackingStore<K, V>
    {
        fn load(&self, key: &K) -> Result<Option<V>, CacheError> {
            self.load_calls.fetch_add(1, Ordering::SeqCst);
            if self.down.load(Ordering::SeqCst) {
                return Err(CacheError::BackendUnavailable);
            }
            let guard = self.rows.lock().map_err(|_| CacheError::LockPoisoned)?;
            Ok(guard.get(key).cloned())
        }

        fn save(&self, key: &K, value: &V) -> Result<(), CacheError> {
            self.save_calls.fetch_add(1, Ordering::SeqCst);
            if self.down.load(Ordering::SeqCst) {
                return Err(CacheError::BackendUnavailable);
            }
            let mut guard = self.rows.lock().map_err(|_| CacheError::LockPoisoned)?;
            guard.insert(key.clone(), value.clone());
            Ok(())
        }

        fn save_batch(&self, items: &[(K, V)]) -> Result<usize, CacheError> {
            self.batch_calls.fetch_add(1, Ordering::SeqCst);
            if self.down.load(Ordering::SeqCst) {
                return Err(CacheError::BackendUnavailable);
            }
            let mut guard = self.rows.lock().map_err(|_| CacheError::LockPoisoned)?;
            for (k, v) in items {
                guard.insert(k.clone(), v.clone());
            }
            Ok(items.len())
        }
    }

    /// Bộ đếm thống kê vận hành cho [`SafeCacheEngine`].
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
    pub struct CacheMetrics {
        pub hits: u64,
        pub negative_hits: u64,
        pub misses: u64,
        pub bloom_rejected: u64,
        pub single_flight_leaders: u64,
        pub single_flight_coalesced: u64,
        pub evictions: u64,
        pub expired_purged: u64,
        pub write_throughs: u64,
        pub write_behind_queued: u64,
        pub write_behind_flushed: u64,
        pub invalidations: u64,
    }

    /// Cấu hình khởi tạo cho [`SafeCacheEngine`].
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct CacheConfig {
        pub capacity: usize,
        pub ttl_policy: TtlPolicy,
        pub use_bloom_filter: bool,
        pub bloom_expected_items: usize,
        pub bloom_fp_rate: f64,
        pub write_behind_batch_size: usize,
    }

    impl CacheConfig {
        /// Tạo cấu hình mặc định an toàn kèm kiểm tra giới hạn đầu vào.
        pub fn new(
            capacity: usize,
            ttl_policy: TtlPolicy,
            use_bloom_filter: bool,
            bloom_expected_items: usize,
            bloom_fp_rate: f64,
            write_behind_batch_size: usize,
        ) -> Result<Self, CacheError> {
            if capacity == 0 {
                return Err(CacheError::InvalidConfig("capacity phải lớn hơn 0"));
            }
            if write_behind_batch_size == 0 {
                return Err(CacheError::InvalidConfig(
                    "write_behind_batch_size phải lớn hơn 0",
                ));
            }
            if use_bloom_filter {
                let _ = BloomFilter::optimal(bloom_expected_items, bloom_fp_rate)?;
            }
            Ok(Self {
                capacity,
                ttl_policy,
                use_bloom_filter,
                bloom_expected_items,
                bloom_fp_rate,
                write_behind_batch_size,
            })
        }
    }

    #[derive(Debug, Default)]
    struct FlightEntry {
        lock: Mutex<()>,
        waiters: AtomicUsize,
    }

    struct FlightLeaderGuard<'a, K: Hash + Eq> {
        in_flight: &'a Mutex<HashMap<K, Arc<FlightEntry>>>,
        key: K,
        entry: Arc<FlightEntry>,
        _lock_guard: MutexGuard<'a, ()>,
    }

    impl<K: Hash + Eq> Drop for FlightLeaderGuard<'_, K> {
        fn drop(&mut self) {
            if let Ok(mut map) = self.in_flight.lock()
                && let Some(current) = map.get(&self.key)
                && Arc::ptr_eq(current, &self.entry)
            {
                map.remove(&self.key);
            }
        }
    }

    #[derive(Debug)]
    struct WriteBehindBuffer<K, V> {
        order: VecDeque<K>,
        pending: HashMap<K, V>,
    }

    impl<K: Hash + Eq + Clone, V> Default for WriteBehindBuffer<K, V> {
        fn default() -> Self {
            Self {
                order: VecDeque::new(),
                pending: HashMap::new(),
            }
        }
    }

    impl<K: Hash + Eq + Clone, V> WriteBehindBuffer<K, V> {
        fn enqueue(&mut self, key: K, value: V) {
            if !self.pending.contains_key(&key) {
                self.order.push_back(key.clone());
            }
            self.pending.insert(key, value);
        }

        fn drain_batch(&mut self, max_items: usize) -> Vec<(K, V)> {
            let mut batch = Vec::with_capacity(max_items.min(self.order.len()));
            while batch.len() < max_items {
                let Some(k) = self.order.pop_front() else {
                    break;
                };
                if let Some(v) = self.pending.remove(&k) {
                    batch.push((k, v));
                }
            }
            batch
        }

        fn restore_failed_batch(&mut self, items: Vec<(K, V)>) {
            for (k, v) in items.into_iter().rev() {
                if !self.pending.contains_key(&k) {
                    self.order.push_front(k.clone());
                    self.pending.insert(k, v);
                }
            }
        }
    }

    /// Động cơ bộ đệm an toàn đa luồng kết hợp LRU $O(1)$, TTL Jitter, Bloom Filter,
    /// Negative Sentinel, khóa nạp Single-Flight và ba mô thức đồng bộ hóa lưu trữ.
    pub struct SafeCacheEngine<K, V> {
        config: CacheConfig,
        clock: Arc<dyn Clock>,
        storage: Mutex<ArenaLruStore<K, CachedValue<V>>>,
        in_flight: Mutex<HashMap<K, Arc<FlightEntry>>>,
        bloom: Option<Mutex<BloomFilter>>,
        write_behind_buf: Mutex<WriteBehindBuffer<K, V>>,
        metrics: Mutex<CacheMetrics>,
    }

    impl<K, V> SafeCacheEngine<K, V>
    where
        K: Hash + Eq + Clone + AsRef<[u8]> + Send + Sync,
        V: Clone + Send + Sync,
    {
        /// Khởi tạo bộ đệm phân tán mô phỏng theo cấu hình và đồng hồ chỉ định.
        pub fn new(config: CacheConfig, clock: Arc<dyn Clock>) -> Result<Self, CacheError> {
            let store = ArenaLruStore::new(config.capacity)?;
            let bloom = if config.use_bloom_filter {
                Some(Mutex::new(BloomFilter::optimal(
                    config.bloom_expected_items,
                    config.bloom_fp_rate,
                )?))
            } else {
                None
            };
            Ok(Self {
                config,
                clock,
                storage: Mutex::new(store),
                in_flight: Mutex::new(HashMap::new()),
                bloom,
                write_behind_buf: Mutex::new(WriteBehindBuffer::default()),
                metrics: Mutex::new(CacheMetrics::default()),
            })
        }

        /// Đăng ký một khóa tồn tại hợp lệ vào Bloom Filter (khi tạo mới bản ghi).
        pub fn register_known_key(&self, key: &K) -> Result<(), CacheError> {
            validate_non_empty_key(key)?;
            if let Some(bloom) = &self.bloom {
                let mut guard = bloom.lock().map_err(|_| CacheError::LockPoisoned)?;
                guard.insert(key.as_ref());
            }
            Ok(())
        }

        /// Nạp sẵn một bản ghi vào cả kho dữ liệu nguồn và Bloom Filter.
        pub fn seed_store_and_bloom(
            &self,
            store: &dyn BackingStore<K, V>,
            key: K,
            value: V,
        ) -> Result<(), CacheError> {
            validate_non_empty_key(&key)?;
            store.save(&key, &value)?;
            self.register_known_key(&key)?;
            Ok(())
        }

        /// Ghi trực tiếp vào bộ đệm với TTL kèm Jitter được suy ra từ chính sách.
        pub fn set(&self, key: K, value: V) -> Result<(), CacheError> {
            validate_non_empty_key(&key)?;
            self.register_known_key(&key)?;
            let ttl_ms = self
                .config
                .ttl_policy
                .effective_ttl_ms(fnv1a_64(key.as_ref()));
            let expires_at = self.clock.now_ms().saturating_add(ttl_ms);
            let evicted = {
                let mut store = self.storage.lock().map_err(|_| CacheError::LockPoisoned)?;
                store.insert(key, CachedValue::Positive(value), expires_at)
            };
            if evicted.is_some() {
                let mut m = self.metrics.lock().map_err(|_| CacheError::LockPoisoned)?;
                m.evictions += 1;
            }
            Ok(())
        }

        /// Đọc trực tiếp từ RAM mà không kích hoạt truy vấn nguồn.
        pub fn get(&self, key: &K) -> Result<Option<CachedValue<V>>, CacheError> {
            validate_non_empty_key(key)?;
            let now_ms = self.clock.now_ms();
            let lookup = {
                let mut store = self.storage.lock().map_err(|_| CacheError::LockPoisoned)?;
                store.get(key, now_ms)
            };
            let mut m = self.metrics.lock().map_err(|_| CacheError::LockPoisoned)?;
            match lookup {
                StoreLookup::Hit(CachedValue::Positive(v)) => {
                    m.hits += 1;
                    Ok(Some(CachedValue::Positive(v)))
                }
                StoreLookup::Hit(CachedValue::NegativeSentinel) => {
                    m.negative_hits += 1;
                    Ok(Some(CachedValue::NegativeSentinel))
                }
                StoreLookup::Expired => {
                    m.expired_purged += 1;
                    m.misses += 1;
                    Ok(None)
                }
                StoreLookup::Miss => {
                    m.misses += 1;
                    Ok(None)
                }
            }
        }

        /// Thực thi mô thức Cache-Aside kèm toàn bộ ba lá chắn:
        /// Bloom Filter -> Double-Checked Single-Flight -> Negative Sentinel + TTL Jitter.
        pub fn get_or_load<F>(&self, key: &K, loader: F) -> Result<CacheReadResult<V>, CacheError>
        where
            F: FnOnce(&K) -> Result<Option<V>, CacheError>,
        {
            validate_non_empty_key(key)?;

            // Bước 1: Đường dẫn nhanh kiểm tra RAM (nhả khóa `storage` ngay cuối block).
            if let Some(cached) = self.get(key)? {
                return match cached {
                    CachedValue::Positive(v) => Ok(CacheReadResult {
                        value: Some(v),
                        source: CacheSource::MemoryHit,
                    }),
                    CachedValue::NegativeSentinel => Ok(CacheReadResult {
                        value: None,
                        source: CacheSource::NegativeHit,
                    }),
                };
            }

            // Bước 2: Lá chắn Bloom Filter chặn tức thì các khóa chắc chắn không tồn tại.
            if let Some(bloom) = &self.bloom {
                let might_exist = {
                    let guard = bloom.lock().map_err(|_| CacheError::LockPoisoned)?;
                    guard.might_contain(key.as_ref())
                };
                if !might_exist {
                    let mut m = self.metrics.lock().map_err(|_| CacheError::LockPoisoned)?;
                    m.bloom_rejected += 1;
                    return Ok(CacheReadResult {
                        value: None,
                        source: CacheSource::BloomRejected,
                    });
                }
            }

            // Bước 3: Điều phối Single-Flight bảo đảm chỉ đúng 1 luồng truy vấn cho mỗi khóa.
            let mut loader_opt = Some(loader);
            loop {
                let entry = {
                    let mut map = self
                        .in_flight
                        .lock()
                        .map_err(|_| CacheError::LockPoisoned)?;
                    Arc::clone(map.entry(key.clone()).or_default())
                };
                entry.waiters.fetch_add(1, Ordering::AcqRel);
                let lock_guard = entry.lock.lock().map_err(|_| CacheError::LockPoisoned)?;
                let _flight_guard = FlightLeaderGuard {
                    in_flight: &self.in_flight,
                    key: key.clone(),
                    entry: Arc::clone(&entry),
                    _lock_guard: lock_guard,
                };

                // Bước 4 (Double-checked): Trong lúc chờ khóa, luồng dẫn đầu có thể đã nạp xong.
                let now_ms = self.clock.now_ms();
                let recheck = {
                    let mut store = self.storage.lock().map_err(|_| CacheError::LockPoisoned)?;
                    store.get(key, now_ms)
                };
                match recheck {
                    StoreLookup::Hit(CachedValue::Positive(v)) => {
                        let mut m = self.metrics.lock().map_err(|_| CacheError::LockPoisoned)?;
                        m.single_flight_coalesced += 1;
                        return Ok(CacheReadResult {
                            value: Some(v),
                            source: CacheSource::SingleFlightCoalesced,
                        });
                    }
                    StoreLookup::Hit(CachedValue::NegativeSentinel) => {
                        let mut m = self.metrics.lock().map_err(|_| CacheError::LockPoisoned)?;
                        m.single_flight_coalesced += 1;
                        m.negative_hits += 1;
                        return Ok(CacheReadResult {
                            value: None,
                            source: CacheSource::NegativeHit,
                        });
                    }
                    StoreLookup::Expired => {
                        let mut m = self.metrics.lock().map_err(|_| CacheError::LockPoisoned)?;
                        m.expired_purged += 1;
                    }
                    StoreLookup::Miss => {}
                }

                // Nếu luồng dẫn đầu vừa kết thúc với một cấu hình TTL = 0 hoặc bị đào thải ngay,
                // chỉ luồng vẫn còn closure `loader_opt` mới được gọi nguồn.
                if let Some(loader_fn) = loader_opt.take() {
                    let loaded = loader_fn(key)?;
                    let now_after = self.clock.now_ms();
                    let (entry_val, ttl_ms, result_val) = match loaded {
                        Some(v) => {
                            let ttl = self
                                .config
                                .ttl_policy
                                .effective_ttl_ms(fnv1a_64(key.as_ref()));
                            (CachedValue::Positive(v.clone()), ttl, Some(v))
                        }
                        None => (
                            CachedValue::NegativeSentinel,
                            self.config.ttl_policy.negative_ttl_ms,
                            None,
                        ),
                    };
                    let evicted = {
                        let mut store =
                            self.storage.lock().map_err(|_| CacheError::LockPoisoned)?;
                        store.insert(key.clone(), entry_val, now_after.saturating_add(ttl_ms))
                    };
                    let mut m = self.metrics.lock().map_err(|_| CacheError::LockPoisoned)?;
                    m.single_flight_leaders += 1;
                    if evicted.is_some() {
                        m.evictions += 1;
                    }
                    return Ok(CacheReadResult {
                        value: result_val,
                        source: CacheSource::SingleFlightLeader,
                    });
                }
            }
        }

        /// Tiện ích Cache-Aside đọc trực tiếp qua [`BackingStore`].
        pub fn get_aside_from_store(
            &self,
            key: &K,
            store: &dyn BackingStore<K, V>,
        ) -> Result<CacheReadResult<V>, CacheError> {
            self.get_or_load(key, |k| store.load(k))
        }

        /// Mô thức Write-Through: ghi đồng bộ xuống nguồn trước rồi mới cập nhật RAM.
        pub fn write_through(
            &self,
            store: &dyn BackingStore<K, V>,
            key: K,
            value: V,
        ) -> Result<(), CacheError> {
            validate_non_empty_key(&key)?;
            store.save(&key, &value)?;
            self.set(key, value)?;
            let mut m = self.metrics.lock().map_err(|_| CacheError::LockPoisoned)?;
            m.write_throughs += 1;
            Ok(())
        }

        /// Mô thức Write-Behind: ghi ngay vào RAM và đưa vào hàng đợi gộp lô ghi nền.
        pub fn write_behind(&self, key: K, value: V) -> Result<(), CacheError> {
            validate_non_empty_key(&key)?;
            self.set(key.clone(), value.clone())?;
            {
                let mut wb = self
                    .write_behind_buf
                    .lock()
                    .map_err(|_| CacheError::LockPoisoned)?;
                wb.enqueue(key, value);
            }
            let mut m = self.metrics.lock().map_err(|_| CacheError::LockPoisoned)?;
            m.write_behind_queued += 1;
            Ok(())
        }

        /// Xả tối đa `write_behind_batch_size` bản ghi bẩn xuống [`BackingStore`].
        /// Khóa hàng đợi được giải phóng hoàn toàn trước khi gọi I/O nguồn; nếu ghi lỗi,
        /// các khóa chưa có bản ghi mới hơn sẽ được khôi phục lại đầu hàng đợi.
        pub fn flush_write_behind(
            &self,
            store: &dyn BackingStore<K, V>,
        ) -> Result<usize, CacheError> {
            let batch = {
                let mut wb = self
                    .write_behind_buf
                    .lock()
                    .map_err(|_| CacheError::LockPoisoned)?;
                wb.drain_batch(self.config.write_behind_batch_size)
            };
            if batch.is_empty() {
                return Ok(0);
            }
            match store.save_batch(&batch) {
                Ok(flushed) => {
                    let mut m = self.metrics.lock().map_err(|_| CacheError::LockPoisoned)?;
                    m.write_behind_flushed += flushed as u64;
                    Ok(flushed)
                }
                Err(err) => {
                    let mut wb = self
                        .write_behind_buf
                        .lock()
                        .map_err(|_| CacheError::LockPoisoned)?;
                    wb.restore_failed_batch(batch);
                    Err(err)
                }
            }
        }

        /// Hủy hiệu lực một khóa khỏi bộ đệm RAM.
        pub fn invalidate(&self, key: &K) -> Result<bool, CacheError> {
            validate_non_empty_key(key)?;
            let removed = {
                let mut store = self.storage.lock().map_err(|_| CacheError::LockPoisoned)?;
                store.remove(key).is_some()
            };
            if removed {
                let mut m = self.metrics.lock().map_err(|_| CacheError::LockPoisoned)?;
                m.invalidations += 1;
            }
            Ok(removed)
        }

        /// Quét chủ động các mục đã quá hạn trong RAM theo mốc đồng hồ hiện tại.
        pub fn purge_expired(&self) -> Result<usize, CacheError> {
            let now_ms = self.clock.now_ms();
            let purged = {
                let mut store = self.storage.lock().map_err(|_| CacheError::LockPoisoned)?;
                store.purge_expired(now_ms)
            };
            if purged > 0 {
                let mut m = self.metrics.lock().map_err(|_| CacheError::LockPoisoned)?;
                m.expired_purged += purged as u64;
            }
            Ok(purged)
        }

        /// Số lượng khóa đang lưu trong RAM.
        pub fn len(&self) -> usize {
            self.storage.lock().map(|g| g.len()).unwrap_or(0)
        }

        /// Trả về `true` nếu bộ đệm RAM đang rỗng.
        pub fn is_empty(&self) -> bool {
            self.len() == 0
        }

        /// Số bản ghi bẩn đang chờ xả ở hàng đợi Write-Behind.
        pub fn pending_write_behind_len(&self) -> usize {
            self.write_behind_buf
                .lock()
                .map(|g| g.pending.len())
                .unwrap_or(0)
        }

        /// Tổng số luồng đang xếp hàng trên một khóa Single-Flight cụ thể.
        pub fn in_flight_waiters(&self, key: &K) -> usize {
            self.in_flight
                .lock()
                .ok()
                .and_then(|map| map.get(key).map(|e| e.waiters.load(Ordering::Acquire)))
                .unwrap_or(0)
        }

        /// Bản chụp thống kê vận hành hiện tại của động cơ đệm.
        pub fn metrics(&self) -> CacheMetrics {
            self.metrics.lock().map(|g| *g).unwrap_or_default()
        }
    }

    fn validate_non_empty_key<K: AsRef<[u8]>>(key: &K) -> Result<(), CacheError> {
        if key.as_ref().is_empty() {
            return Err(CacheError::EmptyKey);
        }
        Ok(())
    }
}

pub mod queue {
    use crate::clock::Clock;
    use std::collections::{HashMap, HashSet, VecDeque};
    use std::fmt::{self, Display};
    use std::sync::{Arc, Mutex};

    /// Lỗi vận hành của hàng đợi thông điệp tin cậy.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum QueueError {
        InvalidConfig(&'static str),
        EmptyIdempotencyKey,
        QueueFull { capacity: usize, active: usize },
        MessageNotFound(u64),
        LockPoisoned,
    }

    impl Display for QueueError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::InvalidConfig(msg) => write!(f, "cấu hình hàng đợi không hợp lệ: {msg}"),
                Self::EmptyIdempotencyKey => write!(f, "idempotency_key không được để trống"),
                Self::QueueFull { capacity, active } => write!(
                    f,
                    "hàng đợi đạt trần back-pressure ({active}/{capacity}): từ chối tiếp nhận"
                ),
                Self::MessageNotFound(id) => write!(f, "không tìm thấy thông điệp đang chạy #{id}"),
                Self::LockPoisoned => write!(f, "khóa đồng bộ Mutex bị nhiễm độc"),
            }
        }
    }

    impl std::error::Error for QueueError {}

    /// Kết quả phát hành thông điệp từ phía Producer.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum PublishReceipt {
        Enqueued { message_id: u64 },
        Deduplicated,
    }

    /// Trạng thái xử lý sau một lần Ack/Nack hoặc thu hồi lease.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum DeliveryStatus {
        Pending,
        InFlight,
        Acknowledged,
        Requeued,
        DeadLettered,
    }

    /// Phong bì thông điệp mang siêu dữ liệu giao nhận, số lần thử và hạn lease.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct MessageEnvelope<T> {
        pub id: u64,
        pub idempotency_key: String,
        pub payload: T,
        pub attempts: u32,
        pub created_at_ms: u64,
        pub visible_at_ms: u64,
        pub last_error: Option<String>,
    }

    /// Bản ghi thông điệp hỏng bị cách ly sang Hàng đợi Thư chết (DLQ).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct DeadLetterRecord<T> {
        pub envelope: MessageEnvelope<T>,
        pub failure_reason: String,
        pub dead_lettered_at_ms: u64,
    }

    /// Cấu hình tham số cho [`ReliableMessageQueue`].
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct QueueConfig {
        pub capacity: usize,
        pub max_attempts: u32,
        pub visibility_timeout_ms: u64,
        pub dedup_window_size: usize,
    }

    impl QueueConfig {
        /// Kiểm chứng tính hợp lệ của toàn bộ ngưỡng giới hạn hàng đợi.
        pub fn new(
            capacity: usize,
            max_attempts: u32,
            visibility_timeout_ms: u64,
            dedup_window_size: usize,
        ) -> Result<Self, QueueError> {
            if capacity == 0 {
                return Err(QueueError::InvalidConfig("capacity phải lớn hơn 0"));
            }
            if max_attempts == 0 {
                return Err(QueueError::InvalidConfig("max_attempts phải lớn hơn 0"));
            }
            if visibility_timeout_ms == 0 {
                return Err(QueueError::InvalidConfig(
                    "visibility_timeout_ms phải lớn hơn 0",
                ));
            }
            if dedup_window_size == 0 {
                return Err(QueueError::InvalidConfig(
                    "dedup_window_size phải lớn hơn 0",
                ));
            }
            Ok(Self {
                capacity,
                max_attempts,
                visibility_timeout_ms,
                dedup_window_size,
            })
        }
    }

    /// Số liệu giám sát lưu lượng và độ tin cậy của hàng đợi.
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
    pub struct QueueMetrics {
        pub published: u64,
        pub deduplicated: u64,
        pub rejected_full: u64,
        pub delivered: u64,
        pub acked: u64,
        pub nacked: u64,
        pub leases_reclaimed: u64,
        pub dead_lettered: u64,
        pub replayed_from_dlq: u64,
    }

    struct QueueState<T> {
        next_id: u64,
        ready: VecDeque<MessageEnvelope<T>>,
        in_flight: HashMap<u64, MessageEnvelope<T>>,
        dead_letter: Vec<DeadLetterRecord<T>>,
        dedup_order: VecDeque<String>,
        dedup_set: HashSet<String>,
        metrics: QueueMetrics,
    }

    /// Hàng đợi thông điệp tin cậy an toàn đa luồng hỗ trợ Back-Pressure cứng
    /// (`ready + in_flight <= capacity`), triệt tiêu trùng lặp có giới hạn bộ nhớ,
    /// cơ chế thuê bao thời hạn (Visibility Timeout) và cách ly sang Dead-Letter Queue.
    pub struct ReliableMessageQueue<T> {
        config: QueueConfig,
        clock: Arc<dyn Clock>,
        state: Mutex<QueueState<T>>,
    }

    impl<T: Clone> ReliableMessageQueue<T> {
        /// Khởi tạo hàng đợi thông điệp kèm đồng hồ thời gian tất định.
        pub fn new(config: QueueConfig, clock: Arc<dyn Clock>) -> Result<Self, QueueError> {
            Ok(Self {
                config,
                clock,
                state: Mutex::new(QueueState {
                    next_id: 1,
                    ready: VecDeque::with_capacity(config.capacity.min(1024)),
                    in_flight: HashMap::new(),
                    dead_letter: Vec::new(),
                    dedup_order: VecDeque::with_capacity(config.dedup_window_size.min(1024)),
                    dedup_set: HashSet::new(),
                    metrics: QueueMetrics::default(),
                }),
            })
        }

        /// Đẩy thông điệp mới vào hàng đợi. Nếu `idempotency_key` đã được tiếp nhận
        /// trước đó trong cửa sổ khử trùng lặp, trả về [`PublishReceipt::Deduplicated`].
        /// Nếu hàng đợi đầy, từ chối và **không** ghi khóa vào sổ khử trùng lặp để
        /// Producer có thể thử lại hợp lệ sau khi hàng đợi vơi bớt.
        pub fn publish(
            &self,
            idempotency_key: impl Into<String>,
            payload: T,
        ) -> Result<PublishReceipt, QueueError> {
            let key = idempotency_key.into();
            if key.trim().is_empty() {
                return Err(QueueError::EmptyIdempotencyKey);
            }
            let now_ms = self.clock.now_ms();
            let mut st = self.state.lock().map_err(|_| QueueError::LockPoisoned)?;
            reclaim_expired_locked(&mut st, self.config.max_attempts, now_ms);

            if st.dedup_set.contains(&key) {
                st.metrics.deduplicated += 1;
                return Ok(PublishReceipt::Deduplicated);
            }

            let active = st.ready.len() + st.in_flight.len();
            if active >= self.config.capacity {
                st.metrics.rejected_full += 1;
                return Err(QueueError::QueueFull {
                    capacity: self.config.capacity,
                    active,
                });
            }

            if st.dedup_order.len() >= self.config.dedup_window_size
                && let Some(evicted_key) = st.dedup_order.pop_front()
            {
                st.dedup_set.remove(&evicted_key);
            }
            st.dedup_order.push_back(key.clone());
            st.dedup_set.insert(key.clone());

            let id = st.next_id;
            st.next_id += 1;
            st.ready.push_back(MessageEnvelope {
                id,
                idempotency_key: key,
                payload,
                attempts: 0,
                created_at_ms: now_ms,
                visible_at_ms: now_ms,
                last_error: None,
            });
            st.metrics.published += 1;
            Ok(PublishReceipt::Enqueued { message_id: id })
        }

        /// Consumer rút một thông điệp từ đầu hàng đợi `VecDeque` trong $O(1)$ kèm hợp
        /// đồng lease `visibility_timeout_ms`.
        pub fn poll(&self) -> Result<Option<MessageEnvelope<T>>, QueueError> {
            let now_ms = self.clock.now_ms();
            let mut st = self.state.lock().map_err(|_| QueueError::LockPoisoned)?;
            reclaim_expired_locked(&mut st, self.config.max_attempts, now_ms);

            let Some(mut msg) = st.ready.pop_front() else {
                return Ok(None);
            };
            msg.attempts += 1;
            msg.visible_at_ms = now_ms.saturating_add(self.config.visibility_timeout_ms);
            st.in_flight.insert(msg.id, msg.clone());
            st.metrics.delivered += 1;
            Ok(Some(msg))
        }

        /// Xác nhận hoàn tất xử lý thông điệp. Nếu lease đã hết hạn trước khi Ack kịp
        /// gọi tới, thao tác bị từ chối bằng `MessageNotFound` để chặn worker "xác sống".
        pub fn ack(&self, message_id: u64) -> Result<(), QueueError> {
            let now_ms = self.clock.now_ms();
            let mut st = self.state.lock().map_err(|_| QueueError::LockPoisoned)?;
            reclaim_expired_locked(&mut st, self.config.max_attempts, now_ms);

            if st.in_flight.remove(&message_id).is_some() {
                st.metrics.acked += 1;
                Ok(())
            } else {
                Err(QueueError::MessageNotFound(message_id))
            }
        }

        /// Báo xử lý thất bại: nếu số lần thử đạt `max_attempts`, chuyển thẳng sang DLQ;
        /// ngược lại đưa lại vào cuối hàng đợi `ready` để thử lại.
        pub fn nack(
            &self,
            message_id: u64,
            reason: impl Into<String>,
        ) -> Result<DeliveryStatus, QueueError> {
            let now_ms = self.clock.now_ms();
            let mut st = self.state.lock().map_err(|_| QueueError::LockPoisoned)?;
            reclaim_expired_locked(&mut st, self.config.max_attempts, now_ms);

            let Some(mut msg) = st.in_flight.remove(&message_id) else {
                return Err(QueueError::MessageNotFound(message_id));
            };
            let failure_reason = reason.into();
            msg.last_error = Some(failure_reason.clone());
            st.metrics.nacked += 1;

            if msg.attempts >= self.config.max_attempts {
                st.dead_letter.push(DeadLetterRecord {
                    envelope: msg,
                    failure_reason,
                    dead_lettered_at_ms: now_ms,
                });
                st.metrics.dead_lettered += 1;
                Ok(DeliveryStatus::DeadLettered)
            } else {
                msg.visible_at_ms = now_ms;
                st.ready.push_back(msg);
                Ok(DeliveryStatus::Requeued)
            }
        }

        /// Thu hồi chủ động mọi thông điệp `in_flight` đã quá hạn lease tại mốc hiện tại.
        pub fn reclaim_expired_leases(&self) -> Result<usize, QueueError> {
            let now_ms = self.clock.now_ms();
            let mut st = self.state.lock().map_err(|_| QueueError::LockPoisoned)?;
            Ok(reclaim_expired_locked(
                &mut st,
                self.config.max_attempts,
                now_ms,
            ))
        }

        /// Phát lại một thông điệp từ Hàng đợi Thư chết (sau khi kỹ sư đã vá lỗi) về lại
        /// hàng đợi chính với bộ đếm số lần thử được đặt lại về `0`.
        pub fn replay_dead_letter(&self, message_id: u64) -> Result<(), QueueError> {
            let now_ms = self.clock.now_ms();
            let mut st = self.state.lock().map_err(|_| QueueError::LockPoisoned)?;
            reclaim_expired_locked(&mut st, self.config.max_attempts, now_ms);

            let active = st.ready.len() + st.in_flight.len();
            if active >= self.config.capacity {
                return Err(QueueError::QueueFull {
                    capacity: self.config.capacity,
                    active,
                });
            }
            let pos = st
                .dead_letter
                .iter()
                .position(|rec| rec.envelope.id == message_id)
                .ok_or(QueueError::MessageNotFound(message_id))?;

            let mut msg = st.dead_letter.remove(pos).envelope;
            msg.attempts = 0;
            msg.visible_at_ms = now_ms;
            msg.last_error = None;
            st.ready.push_back(msg);
            st.metrics.replayed_from_dlq += 1;
            Ok(())
        }

        /// Số lượng thông điệp sẵn sàng cho Consumer rút ngay.
        pub fn ready_len(&self) -> usize {
            self.state.lock().map(|g| g.ready.len()).unwrap_or(0)
        }

        /// Số lượng thông điệp đang trong thời hạn thuê bao (chờ Ack/Nack).
        pub fn in_flight_len(&self) -> usize {
            self.state.lock().map(|g| g.in_flight.len()).unwrap_or(0)
        }

        /// Số lượng thông điệp hỏng đang nằm trong Hàng đợi Thư chết.
        pub fn dead_letter_len(&self) -> usize {
            self.state.lock().map(|g| g.dead_letter.len()).unwrap_or(0)
        }

        /// Trả về bản sao danh sách các bản ghi trong DLQ để kiểm tra/chẩn đoán.
        pub fn dead_letters(&self) -> Vec<DeadLetterRecord<T>> {
            self.state
                .lock()
                .map(|g| g.dead_letter.clone())
                .unwrap_or_default()
        }

        /// Bản chụp số liệu giám sát hiện hành của hàng đợi.
        pub fn metrics(&self) -> QueueMetrics {
            self.state.lock().map(|g| g.metrics).unwrap_or_default()
        }
    }

    fn reclaim_expired_locked<T>(st: &mut QueueState<T>, max_attempts: u32, now_ms: u64) -> usize {
        let mut expired_ids: Vec<u64> = st
            .in_flight
            .iter()
            .filter(|&(_, msg)| now_ms >= msg.visible_at_ms)
            .map(|(&id, _)| id)
            .collect();
        // Sắp xếp theo id tăng dần để bảo đảm thứ tự thu hồi tất định 100%, không phụ
        // thuộc vào hạt giống ngẫu nhiên của HashMap.
        expired_ids.sort_unstable();

        let reclaimed = expired_ids.len();
        for id in expired_ids {
            if let Some(mut msg) = st.in_flight.remove(&id) {
                st.metrics.leases_reclaimed += 1;
                if msg.attempts >= max_attempts {
                    let reason = msg
                        .last_error
                        .clone()
                        .unwrap_or_else(|| "hết hạn lease vượt quá số lần thử tối đa".to_string());
                    st.dead_letter.push(DeadLetterRecord {
                        envelope: msg,
                        failure_reason: reason,
                        dead_lettered_at_ms: now_ms,
                    });
                    st.metrics.dead_lettered += 1;
                } else {
                    msg.visible_at_ms = now_ms;
                    st.ready.push_back(msg);
                }
            }
        }
        reclaimed
    }
}

use crate::cache::{
    CacheConfig, CacheReadResult, CacheSource, InMemoryBackingStore, SafeCacheEngine, TtlPolicy,
};
use crate::clock::VirtualClock;
use crate::queue::{DeliveryStatus, PublishReceipt, QueueConfig, ReliableMessageQueue};
use crate::resp_codec::{RespValue, decode_pipeline, encode_pipeline};
use std::error::Error;
use std::sync::Arc;

/// Chạy kịch bản minh họa tổng hợp tất định cho Chương 52:
/// RESP2 pipelining, Cache-Aside + Single-Flight + Bloom Filter + Write-Behind,
/// và Hàng đợi tin cậy có Lease Timeout + Dead-Letter Queue.
pub fn run_demo() -> Result<(), Box<dyn Error>> {
    let clock = Arc::new(VirtualClock::new(1_000));

    // 1. RESP2 Pipelining: đóng gói và giải mã nhiều lệnh trên cùng 1 lát cắt TCP.
    let commands = vec![
        RespValue::command(&["SET", "user:101", "Nguyen Van An"]),
        RespValue::command(&["GET", "user:101"]),
        RespValue::BulkString(None),
    ];
    let wire = encode_pipeline(&commands);
    let decoded = decode_pipeline(&wire)?;
    assert_eq!(decoded, commands);

    // 2. SafeCacheEngine: Bloom Filter + Negative Sentinel + Single-Flight + Write-Behind.
    let ttl_policy = TtlPolicy::new(500, 100, 150)?;
    let cache_cfg = CacheConfig::new(64, ttl_policy, true, 1_000, 0.01, 4)?;
    let cache = Arc::new(SafeCacheEngine::<String, String>::new(
        cache_cfg,
        clock.clone(),
    )?);
    let db = Arc::new(InMemoryBackingStore::<String, String>::new());
    cache.seed_store_and_bloom(db.as_ref(), "user:101".to_string(), "An".to_string())?;

    let r1: CacheReadResult<String> =
        cache.get_aside_from_store(&"user:101".to_string(), db.as_ref())?;
    assert_eq!(r1.source, CacheSource::SingleFlightLeader);
    let r2 = cache.get_aside_from_store(&"user:101".to_string(), db.as_ref())?;
    assert_eq!(r2.source, CacheSource::MemoryHit);
    assert_eq!(db.load_calls(), 1);

    // Chặn Cache Penetration cho khóa giả mạo bằng Bloom Filter.
    let bogus = cache.get_aside_from_store(&"user:-99999".to_string(), db.as_ref())?;
    assert_eq!(bogus.source, CacheSource::BloomRejected);
    assert_eq!(db.load_calls(), 1);

    // Mô thức Write-Behind: gộp nhiều lần ghi nóng rồi xả 1 lô xuống CSDL.
    cache.write_behind("likes:post1".to_string(), "10".to_string())?;
    cache.write_behind("likes:post1".to_string(), "11".to_string())?;
    assert_eq!(cache.pending_write_behind_len(), 1);
    assert_eq!(cache.flush_write_behind(db.as_ref())?, 1);
    assert_eq!(
        db.read_raw(&"likes:post1".to_string()).as_deref(),
        Some("11")
    );

    // 3. ReliableMessageQueue: Idempotency + Visibility Timeout + Dead-Letter Queue.
    let q_cfg = QueueConfig::new(8, 2, 200, 64)?;
    let queue = ReliableMessageQueue::<String>::new(q_cfg, clock.clone())?;
    assert!(matches!(
        queue.publish("order-req-1", "Đơn #101".to_string())?,
        PublishReceipt::Enqueued { message_id: 1 }
    ));
    assert_eq!(
        queue.publish("order-req-1", "Đơn #101".to_string())?,
        PublishReceipt::Deduplicated
    );

    let msg1 = queue.poll()?.expect("có thông điệp sẵn sàng");
    assert_eq!(msg1.attempts, 1);
    // Worker 1 bị treo quá hạn lease 200ms -> tự động thu hồi cho Worker 2.
    clock.advance(200);
    let msg2 = queue.poll()?.expect("được phát lại sau khi hết lease");
    assert_eq!(msg2.id, msg1.id);
    assert_eq!(msg2.attempts, 2);
    // Lần 2 vẫn lỗi -> chuyển thẳng sang Dead-Letter Queue.
    assert_eq!(
        queue.nack(msg2.id, "dị dạng JSON")?,
        DeliveryStatus::DeadLettered
    );
    assert_eq!(queue.dead_letter_len(), 1);

    println!(
        "Chương 52 OK | Pipeline={}B | CacheHits={} | BloomBlocked={} | Reclaimed={} | DLQ={}",
        wire.len(),
        cache.metrics().hits,
        cache.metrics().bloom_rejected,
        queue.metrics().leases_reclaimed,
        queue.dead_letter_len(),
    );
    Ok(())
}

fn main() {
    if let Err(err) = run_demo() {
        eprintln!("Lỗi thực thi Chương 52: {err}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::cache::*;
    use super::clock::*;
    use super::queue::*;
    use super::resp_codec::*;
    use super::run_demo;
    use std::sync::{Arc, Mutex, mpsc};

    #[test]
    fn resp2_roundtrip_all_frame_types_and_null_variants() {
        let frames = vec![
            RespValue::SimpleString("OK".to_string()),
            RespValue::Error("ERR unknown command".to_string()),
            RespValue::Integer(-42),
            RespValue::BulkString(Some(b"hello\r\nworld".to_vec())),
            RespValue::BulkString(None),
            RespValue::Array(Some(vec![
                RespValue::bulk("GET"),
                RespValue::bulk("session:99"),
            ])),
            RespValue::Array(None),
        ];

        for frame in &frames {
            let encoded = encode(frame);
            let (decoded, consumed) = decode_one(&encoded).expect("giải mã thành công");
            assert_eq!(&decoded, frame);
            assert_eq!(consumed, encoded.len());
        }
    }

    #[test]
    fn resp2_pipeline_decodes_multiple_frames_and_tracks_offsets() {
        let batch = vec![
            RespValue::command(&["SET", "k1", "v1"]),
            RespValue::command(&["INCR", "hits"]),
            RespValue::command(&["GET", "k1"]),
        ];
        let wire = encode_pipeline(&batch);
        let decoded = decode_pipeline(&wire).expect("giải mã pipeline thành công");
        assert_eq!(decoded, batch);
    }

    #[test]
    fn resp2_rejects_malformed_truncated_and_excessively_nested_frames() {
        assert_eq!(decode_one(b"$5\r\nabc"), Err(RespError::Incomplete));
        assert_eq!(decode_one(b"?foo\r\n"), Err(RespError::InvalidPrefix(b'?')));
        assert_eq!(decode_one(b"$-2\r\n"), Err(RespError::InvalidLength(-2)));
        assert_eq!(decode_one(b"$3\r\nabcXY"), Err(RespError::MissingCrlf));
        assert!(matches!(
            decode_one(b"$99999999\r\n"),
            Err(RespError::LengthLimitExceeded(_))
        ));
        assert!(matches!(
            decode_one(b":not_num\r\n"),
            Err(RespError::InvalidInteger(_))
        ));

        let mut deep = Vec::new();
        for _ in 0..=MAX_RESP_DEPTH + 1 {
            deep.extend_from_slice(b"*1\r\n");
        }
        deep.extend_from_slice(b":1\r\n");
        assert_eq!(decode_one(&deep), Err(RespError::NestingTooDeep));
    }

    #[test]
    fn arena_lru_evicts_least_recently_used_and_updates_recency_on_get() {
        let mut lru = ArenaLruStore::new(2).unwrap();
        assert!(lru.insert("a", 1, 1_000).is_none());
        assert!(lru.insert("b", 2, 1_000).is_none());
        assert_eq!(lru.lru_order_keys(), vec!["b", "a"]);

        // Truy cập "a" đẩy "a" thành MRU, biến "b" thành LRU
        assert_eq!(lru.get(&"a", 10), StoreLookup::Hit(1));
        assert_eq!(lru.lru_order_keys(), vec!["a", "b"]);

        // Chèn "c" khi đầy -> đào thải "b", giữ nguyên "a"
        let evicted = lru.insert("c", 3, 1_000);
        assert_eq!(evicted, Some(("b", 2)));
        assert_eq!(lru.lru_order_keys(), vec!["c", "a"]);
        assert_eq!(lru.get(&"b", 10), StoreLookup::Miss);
        assert_eq!(lru.get(&"a", 10), StoreLookup::Hit(1));
    }

    #[test]
    fn arena_lru_recycles_freed_slots_without_growth_or_corruption() {
        let mut lru = ArenaLruStore::new(3).unwrap();
        for i in 0..100u64 {
            lru.insert(i, i * 10, 5_000);
        }
        assert_eq!(lru.len(), 3);
        assert_eq!(lru.allocated_slots(), 3);
        assert_eq!(lru.lru_order_keys(), vec![99, 98, 97]);
        assert!(lru.remove(&98).is_some());
        assert_eq!(lru.len(), 2);
        lru.insert(100, 1_000, 5_000);
        assert_eq!(lru.allocated_slots(), 3);
        assert_eq!(lru.lru_order_keys(), vec![100, 99, 97]);
    }

    #[test]
    fn ttl_policy_rejects_zero_and_jitter_spreads_keys_deterministically() {
        assert!(TtlPolicy::new(0, 50, 10).is_err());
        assert!(TtlPolicy::new(100, 50, 0).is_err());

        let policy = TtlPolicy::new(1_000, 200, 50).unwrap();
        let mut unique_ttls = std::collections::HashSet::new();
        for i in 0..32u64 {
            let key = format!("item:{i}");
            let t = policy.effective_ttl_ms(fnv1a_64(key.as_bytes()));
            assert!((1_000..=1_200).contains(&t));
            unique_ttls.insert(t);
        }
        assert!(unique_ttls.len() > 8);
    }

    #[test]
    fn bloom_filter_has_zero_false_negatives_and_low_false_positives() {
        let mut bf = BloomFilter::optimal(500, 0.01).unwrap();
        for i in 0..500u32 {
            let key = format!("valid:{i}");
            bf.insert(key.as_bytes());
        }
        // Bất biến sống còn của Bloom Filter: 0% âm tính giả
        for i in 0..500u32 {
            let key = format!("valid:{i}");
            assert!(bf.might_contain(key.as_bytes()));
        }
        let mut false_positives = 0usize;
        for i in 10_000..11_000u32 {
            let key = format!("bogus:{i}");
            if bf.might_contain(key.as_bytes()) {
                false_positives += 1;
            }
        }
        // Tỷ lệ dương tính giả thực tế phải gần mức mục tiêu 1% (< 4% cho mẫu 1000)
        assert!(
            false_positives < 40,
            "quá nhiều dương tính giả: {false_positives}"
        );
        assert!(bf.estimated_fp_rate() < 0.03);
    }

    #[test]
    fn bloom_filter_rejects_invalid_parameters() {
        assert!(BloomFilter::new(0, 3).is_err());
        assert!(BloomFilter::new(MAX_BLOOM_BITS + 1, 3).is_err());
        assert!(BloomFilter::new(128, 0).is_err());
        assert!(BloomFilter::optimal(0, 0.01).is_err());
        assert!(BloomFilter::optimal(100, 0.0).is_err());
        assert!(BloomFilter::optimal(100, -0.1).is_err());
        assert!(BloomFilter::optimal(100, f64::NAN).is_err());
        assert!(BloomFilter::optimal(100, 1.0).is_err());
    }

    #[test]
    fn cache_aside_hits_after_miss_and_expires_at_exact_ttl_boundary() {
        let clock = Arc::new(VirtualClock::new(1_000));
        let policy = TtlPolicy::new(100, 0, 50).unwrap();
        let cfg = CacheConfig::new(16, policy, false, 16, 0.01, 4).unwrap();
        let cache = SafeCacheEngine::<String, String>::new(cfg, clock.clone()).unwrap();
        let db = InMemoryBackingStore::new();
        db.seed("user:1".to_string(), "Alice".to_string());

        let r1 = cache
            .get_aside_from_store(&"user:1".to_string(), &db)
            .unwrap();
        assert_eq!(r1.value.as_deref(), Some("Alice"));
        assert_eq!(r1.source, CacheSource::SingleFlightLeader);

        // Tại t=1099 (trước hạn 1100): vẫn Hit
        clock.advance(99);
        let r2 = cache
            .get_aside_from_store(&"user:1".to_string(), &db)
            .unwrap();
        assert_eq!(r2.source, CacheSource::MemoryHit);

        // Tại đúng mốc t=1100: hết hạn -> tự động nạp lại từ DB
        clock.advance(1);
        let r3 = cache
            .get_aside_from_store(&"user:1".to_string(), &db)
            .unwrap();
        assert_eq!(r3.source, CacheSource::SingleFlightLeader);
        assert_eq!(db.load_calls(), 2);
        assert_eq!(cache.metrics().expired_purged, 1);
    }

    #[test]
    fn negative_cache_sentinel_absorbs_repeated_missing_key_lookups() {
        let clock = Arc::new(VirtualClock::new(0));
        let policy = TtlPolicy::new(500, 0, 40).unwrap();
        let cfg = CacheConfig::new(16, policy, false, 16, 0.01, 4).unwrap();
        let cache = SafeCacheEngine::<String, String>::new(cfg, clock.clone()).unwrap();
        let db = InMemoryBackingStore::new();

        let first = cache
            .get_aside_from_store(&"user:ghost".to_string(), &db)
            .unwrap();
        assert_eq!(first.value, None);
        assert_eq!(first.source, CacheSource::SingleFlightLeader);

        for _ in 0..10 {
            let hit = cache
                .get_aside_from_store(&"user:ghost".to_string(), &db)
                .unwrap();
            assert_eq!(hit.value, None);
            assert_eq!(hit.source, CacheSource::NegativeHit);
        }
        assert_eq!(db.load_calls(), 1);

        // Hết hạn negative_ttl_ms (40 ms) -> cho phép kiểm tra lại nguồn
        clock.advance(40);
        let after = cache
            .get_aside_from_store(&"user:ghost".to_string(), &db)
            .unwrap();
        assert_eq!(after.source, CacheSource::SingleFlightLeader);
        assert_eq!(db.load_calls(), 2);
    }

    #[test]
    fn single_flight_coalesces_concurrent_followers_deterministically_without_sleep() {
        let clock = Arc::new(VirtualClock::new(0));
        let policy = TtlPolicy::new(5_000, 0, 100).unwrap();
        let cfg = CacheConfig::new(16, policy, false, 16, 0.01, 4).unwrap();
        let cache = Arc::new(SafeCacheEngine::<String, u64>::new(cfg, clock).unwrap());
        let db_calls = Arc::new(std::sync::atomic::AtomicUsize::new(0));

        let (entered_tx, entered_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let release_rx = Arc::new(Mutex::new(release_rx));

        let key = "hot:iphone".to_string();
        let results = Mutex::new(Vec::new());

        std::thread::scope(|s| {
            let c_leader = Arc::clone(&cache);
            let k_leader = key.clone();
            let calls_leader = Arc::clone(&db_calls);
            let res_ref = &results;
            let rel_ref = &release_rx;

            // Luồng dẫn đầu vào loader() và tạm dừng chờ 3 luồng sau tới xếp hàng trên khóa.
            s.spawn(move || {
                let r = c_leader
                    .get_or_load(&k_leader, |_| {
                        calls_leader.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        entered_tx.send(()).unwrap();
                        rel_ref.lock().unwrap().recv().unwrap();
                        Ok(Some(999))
                    })
                    .unwrap();
                res_ref.lock().unwrap().push(r);
            });

            entered_rx.recv().unwrap();

            // Khởi chạy 3 luồng theo sau trong lúc luồng dẫn đầu đang giữ khóa nạp.
            for _ in 0..3 {
                let c_fol = Arc::clone(&cache);
                let k_fol = key.clone();
                let calls_fol = Arc::clone(&db_calls);
                s.spawn(move || {
                    let r = c_fol
                        .get_or_load(&k_fol, |_| {
                            calls_fol.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                            Ok(Some(777))
                        })
                        .unwrap();
                    res_ref.lock().unwrap().push(r);
                });
            }

            // Đợi tất cả 3 luồng theo sau đăng ký xếp hàng chờ khóa nạp (không dùng sleep).
            while cache.in_flight_waiters(&key) < 4 {
                std::thread::yield_now();
            }
            release_tx.send(()).unwrap();
        });

        assert_eq!(db_calls.load(std::sync::atomic::Ordering::SeqCst), 1);
        let collected = results.into_inner().unwrap();
        assert_eq!(collected.len(), 4);
        assert!(collected.iter().all(|r| r.value == Some(999)));
        let metrics = cache.metrics();
        assert_eq!(metrics.single_flight_leaders, 1);
        assert_eq!(metrics.single_flight_coalesced, 3);
    }

    #[test]
    fn single_flight_cleans_up_inflight_entry_on_loader_error_allowing_retry() {
        let clock = Arc::new(VirtualClock::new(0));
        let policy = TtlPolicy::new(500, 0, 50).unwrap();
        let cfg = CacheConfig::new(16, policy, false, 16, 0.01, 4).unwrap();
        let cache = SafeCacheEngine::<String, String>::new(cfg, clock).unwrap();
        let db = InMemoryBackingStore::new();
        db.seed("k".to_string(), "ok".to_string());

        db.set_down(true);
        let err = cache
            .get_aside_from_store(&"k".to_string(), &db)
            .unwrap_err();
        assert_eq!(err, CacheError::BackendUnavailable);
        assert_eq!(cache.in_flight_waiters(&"k".to_string()), 0);

        db.set_down(false);
        let res = cache.get_aside_from_store(&"k".to_string(), &db).unwrap();
        assert_eq!(res.value.as_deref(), Some("ok"));
        assert_eq!(res.source, CacheSource::SingleFlightLeader);
    }

    #[test]
    fn write_through_persists_to_store_before_cache_and_aborts_on_store_failure() {
        let clock = Arc::new(VirtualClock::new(0));
        let policy = TtlPolicy::new(500, 0, 50).unwrap();
        let cfg = CacheConfig::new(16, policy, true, 64, 0.01, 4).unwrap();
        let cache = SafeCacheEngine::<String, String>::new(cfg, clock).unwrap();
        let db = InMemoryBackingStore::new();

        db.set_down(true);
        let err = cache
            .write_through(&db, "cfg:fee".to_string(), "15000".to_string())
            .unwrap_err();
        assert_eq!(err, CacheError::BackendUnavailable);
        assert_eq!(cache.len(), 0);

        db.set_down(false);
        cache
            .write_through(&db, "cfg:fee".to_string(), "15000".to_string())
            .unwrap();
        assert_eq!(
            db.read_raw(&"cfg:fee".to_string()).as_deref(),
            Some("15000")
        );
        assert_eq!(cache.metrics().write_throughs, 1);
        let hit = cache
            .get_aside_from_store(&"cfg:fee".to_string(), &db)
            .unwrap();
        assert_eq!(hit.source, CacheSource::MemoryHit);
    }

    #[test]
    fn write_behind_coalesces_hot_writes_and_recovers_on_transient_flush_error() {
        let clock = Arc::new(VirtualClock::new(0));
        let policy = TtlPolicy::new(500, 0, 50).unwrap();
        let cfg = CacheConfig::new(16, policy, false, 16, 0.01, 2).unwrap();
        let cache = SafeCacheEngine::<String, u64>::new(cfg, clock).unwrap();
        let db = InMemoryBackingStore::new();

        for n in 1..=5u64 {
            cache.write_behind("views:1".to_string(), n).unwrap();
        }
        cache.write_behind("views:2".to_string(), 42).unwrap();
        cache.write_behind("views:3".to_string(), 7).unwrap();
        assert_eq!(cache.pending_write_behind_len(), 3);

        db.set_down(true);
        assert_eq!(
            cache.flush_write_behind(&db),
            Err(CacheError::BackendUnavailable)
        );
        // Lô thất bại được trả lại hàng đợi đầy đủ không mất dữ liệu
        assert_eq!(cache.pending_write_behind_len(), 3);

        db.set_down(false);
        assert_eq!(cache.flush_write_behind(&db).unwrap(), 2);
        assert_eq!(cache.flush_write_behind(&db).unwrap(), 1);
        assert_eq!(cache.pending_write_behind_len(), 0);
        assert_eq!(db.read_raw(&"views:1".to_string()), Some(5));
        assert_eq!(db.read_raw(&"views:2".to_string()), Some(42));
        assert_eq!(db.read_raw(&"views:3".to_string()), Some(7));
        assert_eq!(db.batch_calls(), 3);
    }

    #[test]
    fn write_behind_recovery_does_not_clobber_newer_ram_mutation() {
        struct FailOnceThenOkStore {
            fail: std::sync::atomic::AtomicBool,
            inner: InMemoryBackingStore<String, u64>,
            on_fail_hook: Box<dyn Fn() + Send + Sync>,
        }
        impl BackingStore<String, u64> for FailOnceThenOkStore {
            fn load(&self, key: &String) -> Result<Option<u64>, CacheError> {
                self.inner.load(key)
            }
            fn save(&self, key: &String, value: &u64) -> Result<(), CacheError> {
                self.inner.save(key, value)
            }
            fn save_batch(&self, items: &[(String, u64)]) -> Result<usize, CacheError> {
                if self.fail.swap(false, std::sync::atomic::Ordering::SeqCst) {
                    (self.on_fail_hook)();
                    return Err(CacheError::BackendUnavailable);
                }
                self.inner.save_batch(items)
            }
        }

        let clock = Arc::new(VirtualClock::new(0));
        let policy = TtlPolicy::new(500, 0, 50).unwrap();
        let cfg = CacheConfig::new(16, policy, false, 16, 0.01, 4).unwrap();
        let cache = Arc::new(SafeCacheEngine::<String, u64>::new(cfg, clock).unwrap());
        cache.write_behind("counter".to_string(), 10).unwrap();

        let cache_hook = Arc::clone(&cache);
        let store = FailOnceThenOkStore {
            fail: std::sync::atomic::AtomicBool::new(true),
            inner: InMemoryBackingStore::new(),
            on_fail_hook: Box::new(move || {
                // Trong lúc flush cũ đang lỗi I/O, một luồng khác ghi đè giá trị mới = 20
                cache_hook.write_behind("counter".to_string(), 20).unwrap();
            }),
        };

        assert_eq!(
            cache.flush_write_behind(&store),
            Err(CacheError::BackendUnavailable)
        );
        assert_eq!(cache.flush_write_behind(&store).unwrap(), 1);
        assert_eq!(store.inner.read_raw(&"counter".to_string()), Some(20));
    }

    #[test]
    fn queue_config_rejects_zero_bounds() {
        assert!(QueueConfig::new(0, 3, 100, 10).is_err());
        assert!(QueueConfig::new(4, 0, 100, 10).is_err());
        assert!(QueueConfig::new(4, 3, 0, 10).is_err());
        assert!(QueueConfig::new(4, 3, 100, 0).is_err());
    }

    #[test]
    fn queue_enforces_backpressure_and_does_not_poison_idempotency_key_on_full() {
        let clock = Arc::new(VirtualClock::new(0));
        let cfg = QueueConfig::new(2, 3, 100, 16).unwrap();
        let q = ReliableMessageQueue::new(cfg, clock).unwrap();

        assert!(matches!(
            q.publish("k1", "m1"),
            Ok(PublishReceipt::Enqueued { message_id: 1 })
        ));
        assert!(matches!(
            q.publish("k2", "m2"),
            Ok(PublishReceipt::Enqueued { message_id: 2 })
        ));

        // Hàng đợi đầy -> từ chối k3 nhưng không ghi k3 vào bảng khử trùng lặp
        assert_eq!(
            q.publish("k3", "m3"),
            Err(QueueError::QueueFull {
                capacity: 2,
                active: 2
            })
        );
        // k1 đã được nhận trước đó vẫn trả Deduplicated
        assert_eq!(q.publish("k1", "m1"), Ok(PublishReceipt::Deduplicated));

        // Đọc và Ack k1 để giải phóng 1 chỗ
        let polled = q.poll().unwrap().unwrap();
        // Trong lúc msg 1 đang in-flight (chưa Ack), active vẫn là 2 -> k3 vẫn bị chặn!
        assert!(matches!(
            q.publish("k3", "m3"),
            Err(QueueError::QueueFull { .. })
        ));

        q.ack(polled.id).unwrap();
        // Sau khi Ack, k3 thử lại thành công chứ không bị nhận nhầm là Deduplicated!
        assert!(matches!(
            q.publish("k3", "m3"),
            Ok(PublishReceipt::Enqueued { message_id: 3 })
        ));
    }

    #[test]
    fn queue_deduplicates_retries_within_bounded_window_and_evicts_old_keys() {
        let clock = Arc::new(VirtualClock::new(0));
        let cfg = QueueConfig::new(16, 3, 100, 2).unwrap();
        let q = ReliableMessageQueue::new(cfg, clock).unwrap();

        q.publish("k1", 1).unwrap();
        q.publish("k2", 2).unwrap();
        assert_eq!(q.publish("k1", 1).unwrap(), PublishReceipt::Deduplicated);

        // k3 đẩy k1 ra khỏi cửa sổ khử trùng lặp kích thước 2
        q.publish("k3", 3).unwrap();
        assert_eq!(q.publish("k2", 2).unwrap(), PublishReceipt::Deduplicated);
        assert!(matches!(
            q.publish("k1", 100).unwrap(),
            PublishReceipt::Enqueued { message_id: 4 }
        ));
    }

    #[test]
    fn queue_ack_removes_inflight_and_frees_capacity_for_new_messages() {
        let clock = Arc::new(VirtualClock::new(10));
        let cfg = QueueConfig::new(1, 2, 100, 8).unwrap();
        let q = ReliableMessageQueue::new(cfg, clock).unwrap();

        q.publish("a", "payload").unwrap();
        let env = q.poll().unwrap().unwrap();
        assert_eq!(q.ready_len(), 0);
        assert_eq!(q.in_flight_len(), 1);
        q.ack(env.id).unwrap();
        assert_eq!(q.in_flight_len(), 0);
        assert_eq!(q.metrics().acked, 1);
        assert!(q.publish("b", "next").is_ok());
    }

    #[test]
    fn queue_nack_retries_up_to_max_attempts_then_moves_to_dead_letter_queue() {
        let clock = Arc::new(VirtualClock::new(0));
        let cfg = QueueConfig::new(4, 3, 100, 8).unwrap();
        let q = ReliableMessageQueue::new(cfg, clock.clone()).unwrap();

        q.publish("poison", "bad-json").unwrap();

        let a1 = q.poll().unwrap().unwrap();
        assert_eq!(a1.attempts, 1);
        assert_eq!(q.nack(a1.id, "lỗi 1").unwrap(), DeliveryStatus::Requeued);

        let a2 = q.poll().unwrap().unwrap();
        assert_eq!(a2.attempts, 2);
        assert_eq!(q.nack(a2.id, "lỗi 2").unwrap(), DeliveryStatus::Requeued);

        let a3 = q.poll().unwrap().unwrap();
        assert_eq!(a3.attempts, 3);
        assert_eq!(
            q.nack(a3.id, "lỗi vĩnh viễn").unwrap(),
            DeliveryStatus::DeadLettered
        );

        assert_eq!(q.ready_len(), 0);
        assert_eq!(q.in_flight_len(), 0);
        assert_eq!(q.dead_letter_len(), 1);
        assert_eq!(q.dead_letters()[0].failure_reason, "lỗi vĩnh viễn");
    }

    #[test]
    fn queue_visibility_timeout_reclaims_expired_leases_deterministically() {
        let clock = Arc::new(VirtualClock::new(1_000));
        let cfg = QueueConfig::new(4, 2, 250, 8).unwrap();
        let q = ReliableMessageQueue::new(cfg, clock.clone()).unwrap();

        q.publish("j1", "v1").unwrap();
        q.publish("j2", "v2").unwrap();

        let d1 = q.poll().unwrap().unwrap();
        let d2 = q.poll().unwrap().unwrap();
        assert_eq!((d1.id, d2.id), (1, 2));
        assert!(q.poll().unwrap().is_none());

        // Trước mốc 250ms (t=1249): lease còn hiệu lực
        clock.advance(249);
        assert_eq!(q.reclaim_expired_leases().unwrap(), 0);

        // Đúng mốc 250ms (t=1250): cả 2 lease hết hạn và được xếp lại đúng thứ tự id 1 -> 2
        clock.advance(1);
        assert_eq!(q.reclaim_expired_leases().unwrap(), 2);
        let r1 = q.poll().unwrap().unwrap();
        let r2 = q.poll().unwrap().unwrap();
        assert_eq!((r1.id, r1.attempts), (1, 2));
        assert_eq!((r2.id, r2.attempts), (2, 2));

        // Nếu tiếp tục quá hạn lần nữa khi đã chạm max_attempts=2 -> sang DLQ
        clock.advance(250);
        assert_eq!(q.reclaim_expired_leases().unwrap(), 2);
        assert_eq!(q.dead_letter_len(), 2);
    }

    #[test]
    fn zombie_worker_ack_fails_after_lease_expired_and_reclaimed() {
        let clock = Arc::new(VirtualClock::new(0));
        let cfg = QueueConfig::new(4, 2, 100, 8).unwrap();
        let q = ReliableMessageQueue::new(cfg, clock.clone()).unwrap();

        q.publish("job", "work").unwrap();
        let d1 = q.poll().unwrap().unwrap();

        clock.advance(100);
        // Worker 1 quay lại trễ sau khi hết lease -> Ack bị từ chối vì đã thu hồi sang ready
        assert_eq!(q.ack(d1.id), Err(QueueError::MessageNotFound(d1.id)));
        assert_eq!(q.ready_len(), 1);
    }

    #[test]
    fn dead_letter_replay_requeues_message_with_reset_attempts() {
        let clock = Arc::new(VirtualClock::new(0));
        let cfg = QueueConfig::new(4, 1, 100, 8).unwrap();
        let q = ReliableMessageQueue::new(cfg, clock).unwrap();

        q.publish("fix-me", "payload").unwrap();
        let msg = q.poll().unwrap().unwrap();
        assert_eq!(
            q.nack(msg.id, "dịch vụ hạ nguồn bảo trì").unwrap(),
            DeliveryStatus::DeadLettered
        );
        assert_eq!(q.dead_letter_len(), 1);

        q.replay_dead_letter(msg.id).unwrap();
        assert_eq!(q.dead_letter_len(), 0);
        let replayed = q.poll().unwrap().unwrap();
        assert_eq!(replayed.id, msg.id);
        assert_eq!(replayed.attempts, 1);
        assert_eq!(replayed.last_error, None);
        q.ack(replayed.id).unwrap();
        assert_eq!(q.metrics().replayed_from_dlq, 1);
    }

    #[cfg(all(test, unix))]
    #[test]
    fn unix_concurrent_cache_and_queue_stress_preserves_invariants() {
        let clock = Arc::new(VirtualClock::new(100));
        let policy = TtlPolicy::new(10_000, 500, 100).unwrap();
        let cfg = CacheConfig::new(32, policy, true, 500, 0.01, 8).unwrap();
        let cache = Arc::new(SafeCacheEngine::<String, u64>::new(cfg, clock.clone()).unwrap());
        let db = Arc::new(InMemoryBackingStore::new());
        for i in 0..40u64 {
            cache
                .seed_store_and_bloom(db.as_ref(), format!("k:{i}"), i * 100)
                .unwrap();
        }

        let q_cfg = QueueConfig::new(128, 3, 5_000, 256).unwrap();
        let queue = Arc::new(ReliableMessageQueue::<u64>::new(q_cfg, clock).unwrap());

        std::thread::scope(|s| {
            for t in 0..4u64 {
                let c = Arc::clone(&cache);
                let d = Arc::clone(&db);
                let q = Arc::clone(&queue);
                s.spawn(move || {
                    for j in 0..40u64 {
                        let key = format!("k:{j}");
                        let res = c.get_aside_from_store(&key, d.as_ref()).unwrap();
                        assert_eq!(res.value, Some(j * 100));
                        let _ = q.publish(format!("evt:{t}:{j}"), j);
                    }
                });
            }
        });

        assert!(cache.len() <= 32);
        assert_eq!(queue.ready_len(), 128);
        assert_eq!(queue.metrics().rejected_full, 32);

        let mut acked = 0usize;
        while let Some(msg) = queue.poll().unwrap() {
            queue.ack(msg.id).unwrap();
            acked += 1;
        }
        assert_eq!(acked, 128);
        assert_eq!(queue.metrics().acked, 128);
    }

    #[test]
    fn cache_invalidation_removes_entry_and_forces_reload_from_store() {
        let clock = Arc::new(VirtualClock::new(0));
        let policy = TtlPolicy::new(1_000, 0, 50).unwrap();
        let cfg = CacheConfig::new(16, policy, false, 16, 0.01, 4).unwrap();
        let cache = SafeCacheEngine::<String, String>::new(cfg, clock).unwrap();
        let db = InMemoryBackingStore::new();
        db.seed("session:1".to_string(), "token_v1".to_string());

        let first = cache
            .get_aside_from_store(&"session:1".to_string(), &db)
            .unwrap();
        assert_eq!(first.value.as_deref(), Some("token_v1"));
        assert_eq!(db.load_calls(), 1);

        // Mô phỏng đổi mật khẩu -> cập nhật DB và hủy hiệu lực cache ngay
        db.seed("session:1".to_string(), "token_v2".to_string());
        assert!(cache.invalidate(&"session:1".to_string()).unwrap());
        assert!(!cache.invalidate(&"session:1".to_string()).unwrap());
        assert_eq!(cache.metrics().invalidations, 1);

        let reloaded = cache
            .get_aside_from_store(&"session:1".to_string(), &db)
            .unwrap();
        assert_eq!(reloaded.value.as_deref(), Some("token_v2"));
        assert_eq!(reloaded.source, CacheSource::SingleFlightLeader);
        assert_eq!(db.load_calls(), 2);
    }

    #[test]
    fn active_purge_expired_sweeps_stale_entries_and_monotonic_clock_is_monotonic() {
        let mono = MonotonicClock::default();
        let t0 = mono.now_ms();
        let t1 = mono.now_ms();
        assert!(t1 >= t0);

        let clock = Arc::new(VirtualClock::new(100));
        let policy = TtlPolicy::new(50, 100, 20).unwrap();
        let cfg = CacheConfig::new(16, policy, false, 16, 0.01, 4).unwrap();
        let cache = SafeCacheEngine::<String, u32>::new(cfg, clock.clone()).unwrap();

        cache.set("k1".to_string(), 1).unwrap();
        cache.set("k2".to_string(), 2).unwrap();
        assert_eq!(cache.len(), 2);

        // Tua qua mức tối đa (50 + 100 = 150ms) để cả hai khóa đều hết hạn
        clock.advance(160);
        assert_eq!(cache.purge_expired().unwrap(), 2);
        assert!(cache.is_empty());
        assert_eq!(cache.metrics().expired_purged, 2);
    }

    #[test]
    fn end_to_end_demo_executes_deterministically() {
        assert!(run_demo().is_ok());
    }
}
