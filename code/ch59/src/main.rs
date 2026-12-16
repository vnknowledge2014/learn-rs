#![forbid(unsafe_code)]

//! Chương 59 — Thiết kế hệ thống mở rộng (`ch59`).
//!
//! Kiến trúc 5 mô-đun thuần `std` mô phỏng các mẫu mở rộng theo chiều ngang chuẩn sản xuất:
//! - [`error`]: Kiểu lỗi miền tường minh [`ScalingError`] cài đặt `Display` và `std::error::Error`.
//! - [`clock`]: Trừu tượng hóa đồng hồ đơn điệu [`Clock`] và [`FakeClock`] (khóa không chặn qua `AtomicU64`)
//!   cho phép kiểm thử tất định không phụ thuộc thời gian thực.
//! - [`lb`]: Cân bằng tải qua giao ước [`BalancingStrategy`] với [`RoundRobin`] bỏ qua máy lỗi,
//!   [`LeastConnections`], [`SmoothWeightedRoundRobin`] (kiểu Nginx SWRR) và [`PowerOfTwoChoices`] (P2C).
//! - [`consistent_hash`]: Hàm băm [`fnv1a_64`], bộ trộn tuyết lở [`splitmix64`], [`hash_key`],
//!   cùng [`ConsistentHashRing`] hỗ trợ nút ảo, chống va chạm vị trí vòng và chọn bản sao [`find_replicas`].
//! - [`rate_limit`]: [`TokenBucket`] số nguyên vi lượng (`u128`) chống trôi dấu chấm động và miễn nhiễm
//!   nhảy lùi đồng hồ, cùng [`SlidingWindowLog`] (`VecDeque<u64>`) triệt tiêu bùng phát ranh giới cửa sổ.
//! - [`backpressure`]: Hàng đợi giới hạn [`BoundedQueue`] với hai chính sách [`OverflowPolicy::RejectNewest`]
//!   và [`OverflowPolicy::DropOldest`], công thức định luật Little, và cổng điều phối [`ScalingGateway`].

pub use crate::backpressure::{
    AdmissionOutcome, BoundedQueue, OverflowPolicy, QueueStats, RouteDecision, ScalingGateway,
    SendResult, littles_law_concurrency, max_sustainable_rps,
};
pub use crate::clock::{Clock, FakeClock};
pub use crate::consistent_hash::{ConsistentHashRing, fnv1a_64, hash_key, splitmix64};
pub use crate::error::ScalingError;
pub use crate::lb::{
    BalancingStrategy, LeastConnections, PowerOfTwoChoices, RoundRobin, Server,
    SmoothWeightedRoundRobin,
};
pub use crate::rate_limit::{RateDecision, SlidingWindowLog, TokenBucket};

pub mod error {
    use std::fmt::{self, Display};

    /// Tập lỗi có cấu trúc cho cân bằng tải, vòng băm, giới hạn tần suất và áp lực ngược.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum ScalingError {
        /// Tham số cấu hình không hợp lệ (ví dụ dung lượng bằng 0 hoặc tốc độ âm).
        InvalidConfig(&'static str),
        /// Không còn máy chủ khỏe mạnh nào để điều phối.
        EmptyCluster,
        /// Máy chủ đã tồn tại trên vòng băm.
        DuplicateServer(String),
        /// Không tìm thấy máy chủ được yêu cầu trên vòng băm.
        ServerNotFound(String),
        /// Vượt giới hạn tần suất yêu cầu; trả về thời gian chờ tối thiểu (ms).
        RateLimited { retry_after_ms: u64 },
        /// Hệ thống đang quá tải (hàng đợi đầy), thực thi xả tải (tương đương HTTP 503).
        Overloaded { pending: usize, capacity: usize },
    }

    impl Display for ScalingError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::InvalidConfig(msg) => write!(f, "cấu hình không hợp lệ: {msg}"),
                Self::EmptyCluster => write!(f, "cụm không có máy chủ khỏe mạnh nào"),
                Self::DuplicateServer(name) => write!(f, "máy chủ '{name}' đã tồn tại trên vòng"),
                Self::ServerNotFound(name) => write!(f, "không tìm thấy máy chủ '{name}'"),
                Self::RateLimited { retry_after_ms } => {
                    write!(f, "vượt giới hạn tần suất, thử lại sau {retry_after_ms} ms")
                }
                Self::Overloaded { pending, capacity } => {
                    write!(f, "hệ thống quá tải ({pending}/{capacity} tác vụ đang chờ)")
                }
            }
        }
    }

    impl std::error::Error for ScalingError {}
}

pub mod clock {
    use std::sync::atomic::{AtomicU64, Ordering};

    /// Giao ước cung cấp dấu thời gian đơn điệu (mili-giây) phục vụ kiểm thử tất định.
    pub trait Clock {
        /// Trả về thời điểm hiện tại tính bằng mili-giây.
        fn now_ms(&self) -> u64;
    }

    /// Đồng hồ giả lập dựa trên `AtomicU64` — an toàn chia sẻ (`Sync`) không cần `Mutex`.
    #[derive(Debug, Default)]
    pub struct FakeClock {
        now_ms: AtomicU64,
    }

    impl FakeClock {
        /// Khởi tạo đồng hồ giả lập tại mốc `initial_ms`.
        pub fn new(initial_ms: u64) -> Self {
            Self {
                now_ms: AtomicU64::new(initial_ms),
            }
        }

        /// Tua thời gian tiến thêm `delta_ms` mili-giây (bão hòa tại `u64::MAX`).
        pub fn advance_ms(&self, delta_ms: u64) -> u64 {
            let mut cur = self.now_ms.load(Ordering::SeqCst);
            loop {
                let next = cur.saturating_add(delta_ms);
                match self.now_ms.compare_exchange_weak(
                    cur,
                    next,
                    Ordering::SeqCst,
                    Ordering::SeqCst,
                ) {
                    Ok(_) => return next,
                    Err(actual) => cur = actual,
                }
            }
        }

        /// Đặt lại mốc thời gian tuyệt đối (hỗ trợ mô phỏng nhảy đồng hồ NTP).
        pub fn set_ms(&self, timestamp_ms: u64) {
            self.now_ms.store(timestamp_ms, Ordering::SeqCst);
        }
    }

    impl Clock for FakeClock {
        fn now_ms(&self) -> u64 {
            self.now_ms.load(Ordering::SeqCst)
        }
    }
}

pub mod lb {
    use std::collections::HashMap;

    /// Thông tin trạng thái của một máy chủ đích sau bộ cân bằng tải.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Server {
        /// Tên định danh duy nhất của máy chủ (ví dụ `"web-1"`).
        pub name: String,
        /// Số kết nối đang mở hiện tại tại máy chủ.
        pub active_connections: u32,
        /// Trọng số năng lực xử lý (máy mạnh có trọng số lớn hơn).
        pub weight: u32,
        /// Trạng thái sức khỏe do bộ kiểm tra nền cập nhật.
        pub healthy: bool,
    }

    impl Server {
        /// Tạo máy chủ mới ở trạng thái khỏe mạnh mặc định.
        pub fn new(name: impl Into<String>, active_connections: u32, weight: u32) -> Self {
            Self {
                name: name.into(),
                active_connections,
                weight,
                healthy: true,
            }
        }

        /// Thiết lập trạng thái sức khỏe theo mẫu builder.
        pub fn with_healthy(mut self, healthy: bool) -> Self {
            self.healthy = healthy;
            self
        }
    }

    /// Giao ước lựa chọn máy chủ đích. Vòng đời `'a` gắn kết quả trả về với lát cắt `servers`
    /// thay vì mượn `&mut self`.
    pub trait BalancingStrategy {
        /// Chọn một máy chủ khỏe mạnh từ danh sách `servers`.
        fn pick<'a>(&mut self, servers: &'a [Server]) -> Option<&'a Server>;
    }

    /// Xoay vòng (Round-Robin) không cấp phát bộ nhớ phụ, bỏ qua máy chủ không khỏe mạnh.
    #[derive(Debug, Default)]
    pub struct RoundRobin {
        cursor: usize,
    }

    impl RoundRobin {
        /// Tạo chiến lược xoay vòng mới.
        pub fn new() -> Self {
            Self::default()
        }
    }

    impl BalancingStrategy for RoundRobin {
        fn pick<'a>(&mut self, servers: &'a [Server]) -> Option<&'a Server> {
            let healthy_count = servers.iter().filter(|s| s.healthy).count();
            if healthy_count == 0 {
                return None;
            }
            let target = self.cursor % healthy_count;
            self.cursor = self.cursor.wrapping_add(1);
            servers.iter().filter(|s| s.healthy).nth(target)
        }
    }

    /// Ít kết nối nhất (Least-Connections): chọn máy khỏe mạnh đang giữ ít kết nối nhất.
    #[derive(Debug, Default)]
    pub struct LeastConnections;

    impl BalancingStrategy for LeastConnections {
        fn pick<'a>(&mut self, servers: &'a [Server]) -> Option<&'a Server> {
            servers
                .iter()
                .filter(|s| s.healthy)
                .min_by_key(|s| s.active_connections)
        }
    }

    /// Xoay vòng có trọng số mượt (Smooth Weighted Round-Robin — thuật toán của Nginx).
    ///
    /// Thay vì dồn liên tiếp lượt của máy mạnh (`a, b, b, b, c`), SWRR xen kẽ đều
    /// (`b, a, b, c, b`) giúp giảm đột biến tải tức thời trên máy đích.
    #[derive(Debug, Default)]
    pub struct SmoothWeightedRoundRobin {
        current_weights: HashMap<String, i64>,
        fallback_cursor: usize,
    }

    impl SmoothWeightedRoundRobin {
        /// Tạo bộ cân bằng xoay vòng trọng số mượt mới.
        pub fn new() -> Self {
            Self::default()
        }
    }

    impl BalancingStrategy for SmoothWeightedRoundRobin {
        fn pick<'a>(&mut self, servers: &'a [Server]) -> Option<&'a Server> {
            let mut total_weight: i64 = 0;
            let mut best_idx: Option<usize> = None;
            let mut best_weight: i64 = i64::MIN;
            let mut healthy_count: usize = 0;

            for (idx, server) in servers.iter().enumerate() {
                if !server.healthy {
                    continue;
                }
                healthy_count += 1;
                let effective = server.weight as i64;
                total_weight += effective;
                let cw = self.current_weights.entry(server.name.clone()).or_insert(0);
                *cw += effective;
                if *cw > best_weight {
                    best_weight = *cw;
                    best_idx = Some(idx);
                }
            }

            if healthy_count == 0 {
                return None;
            }

            // Nếu mọi máy khỏe đều có trọng số 0, lùi về xoay vòng đều để tránh bỏ đói máy sau.
            if total_weight == 0 {
                let target = self.fallback_cursor % healthy_count;
                self.fallback_cursor = self.fallback_cursor.wrapping_add(1);
                return servers.iter().filter(|s| s.healthy).nth(target);
            }

            let chosen = best_idx?;
            if let Some(cw) = self.current_weights.get_mut(&servers[chosen].name) {
                *cw -= total_weight;
            }
            Some(&servers[chosen])
        }
    }

    /// Lựa chọn hai máy chủ ngẫu nhiên (Power of Two Choices — P2C).
    ///
    /// Thay vì quét toàn bộ $O(N)$ hoặc chọn ngẫu nhiên thuần túy, P2C bốc tối đa 2 ứng viên
    /// khỏe mạnh với độ phức tạp $O(1)$ theo bộ sinh giả ngẫu nhiên tất định SplitMix64 và chọn
    /// máy có ít kết nối hoạt động hơn.
    #[derive(Debug)]
    pub struct PowerOfTwoChoices {
        state: u64,
    }

    impl PowerOfTwoChoices {
        /// Khởi tạo bộ cân bằng P2C với hạt giống tất định `seed`.
        pub fn new(seed: u64) -> Self {
            Self {
                state: if seed == 0 {
                    0x9e37_79b9_7f4a_7c15
                } else {
                    seed
                },
            }
        }

        fn next_u64(&mut self) -> u64 {
            self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
            crate::consistent_hash::splitmix64(self.state)
        }
    }

    impl BalancingStrategy for PowerOfTwoChoices {
        fn pick<'a>(&mut self, servers: &'a [Server]) -> Option<&'a Server> {
            let healthy_indices: Vec<usize> = servers
                .iter()
                .enumerate()
                .filter_map(|(i, s)| s.healthy.then_some(i))
                .collect();
            let n = healthy_indices.len();
            if n == 0 {
                return None;
            }
            if n == 1 {
                return Some(&servers[healthy_indices[0]]);
            }
            let a_pos = (self.next_u64() as usize) % n;
            let mut b_pos = (self.next_u64() as usize) % (n - 1);
            if b_pos >= a_pos {
                b_pos += 1;
            }
            let first = &servers[healthy_indices[a_pos]];
            let second = &servers[healthy_indices[b_pos]];
            if first.active_connections <= second.active_connections {
                Some(first)
            } else {
                Some(second)
            }
        }
    }
}

pub mod consistent_hash {
    use crate::error::ScalingError;
    use std::collections::{BTreeMap, HashMap, HashSet};

    /// Hàm băm FNV-1a 64-bit nguyên bản (chưa có bộ trộn bit cuối).
    ///
    /// Khi các chuỗi gần giống nhau (ví dụ `"A#0"`, `"A#1"`), kết quả FNV-1a có xu hướng
    /// nằm gần nhau trên vòng băm nếu thiếu bước trộn tuyết lở.
    pub fn fnv1a_64(key: &str) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in key.bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
        h
    }

    /// Bộ trộn bit cuối SplitMix64 giúp đạt hiệu ứng tuyết lở (Strict Avalanche Criterion):
    /// đảo 1 bit đầu vào làm thay đổi xấp xỉ một nửa số bit đầu ra.
    pub fn splitmix64(mut x: u64) -> u64 {
        x ^= x >> 30;
        x = x.wrapping_mul(0xbf58_476d_1ce4_e5b9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94d0_49bb_1331_11eb);
        x ^= x >> 31;
        x
    }

    /// Hàm băm chuẩn hóa cho vòng băm nhất quán: kết hợp FNV-1a và SplitMix64.
    pub fn hash_key(key: &str) -> u64 {
        splitmix64(fnv1a_64(key))
    }

    /// Vòng băm nhất quán kèm nút ảo (virtual nodes) và chỉ mục kép chống va chạm.
    #[derive(Debug, Clone)]
    pub struct ConsistentHashRing {
        ring: BTreeMap<u64, String>,
        nodes: BTreeMap<String, Vec<u64>>,
        virtual_nodes: u32,
    }

    impl ConsistentHashRing {
        /// Tạo vòng băm mới với `virtual_nodes` nút ảo cho mỗi máy chủ vật lý.
        pub fn new(virtual_nodes: u32) -> Result<Self, ScalingError> {
            if virtual_nodes == 0 {
                return Err(ScalingError::InvalidConfig("số nút ảo phải lớn hơn 0"));
            }
            Ok(Self {
                ring: BTreeMap::new(),
                nodes: BTreeMap::new(),
                virtual_nodes,
            })
        }

        /// Thêm một máy chủ vật lý mới lên vòng cùng toàn bộ các nút ảo của nó.
        pub fn add_server(&mut self, name: &str) -> Result<(), ScalingError> {
            if name.trim().is_empty() {
                return Err(ScalingError::InvalidConfig("tên máy chủ không được rỗng"));
            }
            if self.nodes.contains_key(name) {
                return Err(ScalingError::DuplicateServer(name.to_string()));
            }
            let mut positions = Vec::with_capacity(self.virtual_nodes as usize);
            for i in 0..self.virtual_nodes {
                let mut token = hash_key(&format!("{name}#{i}"));
                // Dò tuyến tính khi đụng độ hiếm gặp để mỗi nút ảo giữ một vị trí riêng biệt.
                while self.ring.contains_key(&token) {
                    token = token.wrapping_add(1);
                }
                self.ring.insert(token, name.to_string());
                positions.push(token);
            }
            self.nodes.insert(name.to_string(), positions);
            Ok(())
        }

        /// Gỡ một máy chủ khỏi vòng trong $O(V \log(MV))$ nhờ chỉ mục `nodes`.
        pub fn remove_server(&mut self, name: &str) -> Result<(), ScalingError> {
            let Some(positions) = self.nodes.remove(name) else {
                return Err(ScalingError::ServerNotFound(name.to_string()));
            };
            for token in positions {
                self.ring.remove(&token);
            }
            Ok(())
        }

        /// Tìm máy chủ vật lý chịu trách nhiệm chính cho `key` theo chiều kim đồng hồ.
        pub fn find_server(&self, key: &str) -> Option<&str> {
            if self.ring.is_empty() {
                return None;
            }
            let h = hash_key(key);
            self.ring
                .range(h..)
                .next()
                .or_else(|| self.ring.iter().next())
                .map(|(_, v)| v.as_str())
        }

        /// Tìm tối đa `count` máy chủ vật lý **khác nhau** theo chiều kim đồng hồ để nhân bản dữ liệu.
        ///
        /// Luôn bỏ qua các nút ảo kế tiếp thuộc cùng một máy vật lý nhằm bảo toàn miền cô lập lỗi.
        pub fn find_replicas(&self, key: &str, count: usize) -> Vec<&str> {
            if self.ring.is_empty() || count == 0 {
                return Vec::new();
            }
            let target = count.min(self.nodes.len());
            let mut seen: HashSet<&str> = HashSet::with_capacity(target);
            let mut replicas = Vec::with_capacity(target);
            let h = hash_key(key);

            for (_, server) in self.ring.range(h..).chain(self.ring.iter()) {
                let name = server.as_str();
                if seen.insert(name) {
                    replicas.push(name);
                    if replicas.len() == target {
                        break;
                    }
                }
            }
            replicas
        }

        /// Số lượng máy chủ vật lý hiện có trên vòng.
        pub fn server_count(&self) -> usize {
            self.nodes.len()
        }

        /// Tổng số nút ảo đang hiện diện trên vòng.
        pub fn vnode_count(&self) -> usize {
            self.ring.len()
        }

        /// Danh sách tên máy chủ vật lý đang đăng ký (đã sắp xếp).
        pub fn servers(&self) -> Vec<&str> {
            self.nodes.keys().map(|s| s.as_str()).collect()
        }

        /// Thống kê phân bố tải của một tập khóa trên các máy chủ hiện hành.
        pub fn distribution_stats(&self, keys: &[&str]) -> HashMap<String, usize> {
            let mut counts: HashMap<String, usize> =
                self.nodes.keys().map(|k| (k.clone(), 0)).collect();
            for &k in keys {
                if let Some(server) = self.find_server(k) {
                    *counts.entry(server.to_string()).or_insert(0) += 1;
                }
            }
            counts
        }
    }
}

pub mod rate_limit {
    use crate::error::ScalingError;
    use std::collections::VecDeque;

    const MICROS_PER_TOKEN: u128 = 1_000_000;

    /// Kết quả kiểm tra giới hạn tần suất theo kiểu tường minh.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum RateDecision {
        /// Được phép đi tiếp, kèm số token hoặc suất còn lại.
        Allowed { remaining: u64 },
        /// Bị từ chối; gợi ý thời gian tối thiểu (ms) để thử lại.
        Denied { retry_after_ms: u64 },
    }

    impl RateDecision {
        /// Trả về `true` nếu yêu cầu được phép đi qua.
        pub fn is_allowed(self) -> bool {
            matches!(self, Self::Allowed { .. })
        }
    }

    /// Xô token (Token Bucket) tính bằng số nguyên vi lượng `u128`.
    ///
    /// Dùng `1 token = 1_000_000 micro-tokens` giúp triệt tiêu sai số làm tròn dấu chấm động
    /// và dùng `saturating_sub` trên dấu thời gian để miễn nhiễm khi đồng hồ hệ thống nhảy lùi.
    #[derive(Debug, Clone)]
    pub struct TokenBucket {
        capacity_micros: u128,
        tokens_micros: u128,
        refill_per_sec: u64,
        last_refill_ms: u64,
    }

    impl TokenBucket {
        /// Tạo xô token với sức chứa tối đa `capacity` (token) và tốc độ nạp `refill_per_sec` (token/giây).
        pub fn new(
            capacity: u64,
            refill_per_sec: u64,
            initial_ms: u64,
        ) -> Result<Self, ScalingError> {
            if capacity == 0 || refill_per_sec == 0 {
                return Err(ScalingError::InvalidConfig(
                    "capacity và refill_per_sec phải lớn hơn 0",
                ));
            }
            let capacity_micros = (capacity as u128) * MICROS_PER_TOKEN;
            Ok(Self {
                capacity_micros,
                tokens_micros: capacity_micros,
                refill_per_sec,
                last_refill_ms: initial_ms,
            })
        }

        fn refill(&mut self, now_ms: u64) {
            if now_ms <= self.last_refill_ms {
                // Đồng hồ lùi (NTP skew) hoặc chưa tiến: giữ nguyên trạng thái, không rút token.
                return;
            }
            let elapsed_ms = (now_ms - self.last_refill_ms) as u128;
            // 1 token/s = 1_000 micro-tokens/ms
            let added = elapsed_ms.saturating_mul((self.refill_per_sec as u128) * 1_000);
            self.tokens_micros = self
                .tokens_micros
                .saturating_add(added)
                .min(self.capacity_micros);
            self.last_refill_ms = now_ms;
        }

        /// Thử tiêu thụ `cost` token tại thời điểm `now_ms`.
        pub fn try_acquire_n(
            &mut self,
            cost: u64,
            now_ms: u64,
        ) -> Result<RateDecision, ScalingError> {
            if cost == 0 {
                return Err(ScalingError::InvalidConfig("chi phí token phải lớn hơn 0"));
            }
            let cost_micros = (cost as u128) * MICROS_PER_TOKEN;
            if cost_micros > self.capacity_micros {
                return Err(ScalingError::InvalidConfig(
                    "chi phí một lần vượt quá dung lượng xô",
                ));
            }

            self.refill(now_ms);
            if self.tokens_micros >= cost_micros {
                self.tokens_micros -= cost_micros;
                Ok(RateDecision::Allowed {
                    remaining: (self.tokens_micros / MICROS_PER_TOKEN) as u64,
                })
            } else {
                let deficit = cost_micros - self.tokens_micros;
                let rate_per_ms = (self.refill_per_sec as u128) * 1_000;
                let retry_after_ms = deficit.div_ceil(rate_per_ms) as u64;
                Ok(RateDecision::Denied { retry_after_ms })
            }
        }

        /// Thử tiêu thụ 1 token tại thời điểm `now_ms`.
        pub fn try_acquire(&mut self, now_ms: u64) -> RateDecision {
            self.try_acquire_n(1, now_ms)
                .expect("cost=1 luôn hợp lệ với capacity >= 1")
        }

        /// Số token nguyên còn lại trong xô (sau khi tính nạp tại `now_ms` nhưng không tiêu thụ).
        pub fn available_tokens_at(&mut self, now_ms: u64) -> u64 {
            self.refill(now_ms);
            (self.tokens_micros / MICROS_PER_TOKEN) as u64
        }
    }

    /// Bộ giới hạn cửa sổ trượt chính xác bằng nhật ký dấu thời gian (`VecDeque<u64>`).
    ///
    /// Không giống cửa sổ cố định (có thể lọt gấp đôi hạn mức tại ranh giới giây),
    /// `SlidingWindowLog` bảo đảm trong bất kỳ khoảng dài `window_ms` nào cũng chỉ có
    /// tối đa `limit` yêu cầu được chấp nhận.
    #[derive(Debug, Clone)]
    pub struct SlidingWindowLog {
        timestamps_ms: VecDeque<u64>,
        limit: usize,
        window_ms: u64,
    }

    impl SlidingWindowLog {
        /// Khởi tạo bộ đếm cửa sổ trượt với tối đa `limit` yêu cầu trong `window_ms` mili-giây.
        pub fn new(limit: usize, window_ms: u64) -> Result<Self, ScalingError> {
            if limit == 0 || window_ms == 0 {
                return Err(ScalingError::InvalidConfig(
                    "limit và window_ms phải lớn hơn 0",
                ));
            }
            Ok(Self {
                timestamps_ms: VecDeque::with_capacity(limit),
                limit,
                window_ms,
            })
        }

        fn evict_expired(&mut self, now_ms: u64) {
            while let Some(&oldest) = self.timestamps_ms.front() {
                // Viết dạng cộng/saturating_add để không bao giờ tràn dưới khi now_ms < window_ms.
                if oldest.saturating_add(self.window_ms) <= now_ms {
                    self.timestamps_ms.pop_front();
                } else {
                    break;
                }
            }
        }

        /// Kiểm tra và ghi nhận một yêu cầu tại mốc thời gian `now_ms`.
        pub fn try_acquire(&mut self, now_ms: u64) -> RateDecision {
            self.evict_expired(now_ms);
            if self.timestamps_ms.len() < self.limit {
                self.timestamps_ms.push_back(now_ms);
                RateDecision::Allowed {
                    remaining: (self.limit - self.timestamps_ms.len()) as u64,
                }
            } else {
                let oldest = *self.timestamps_ms.front().expect("hàng đợi không rỗng");
                let retry_after_ms = oldest.saturating_add(self.window_ms).saturating_sub(now_ms);
                RateDecision::Denied { retry_after_ms }
            }
        }

        /// Số yêu cầu đang nằm trong cửa sổ trượt tại `now_ms`.
        pub fn active_in_window(&mut self, now_ms: u64) -> usize {
            self.evict_expired(now_ms);
            self.timestamps_ms.len()
        }
    }
}

pub mod backpressure {
    use crate::consistent_hash::ConsistentHashRing;
    use crate::error::ScalingError;
    use crate::lb::{BalancingStrategy, Server};
    use crate::rate_limit::{RateDecision, TokenBucket};
    use std::collections::{HashMap, VecDeque};

    /// Chính sách xử lý khi hàng đợi chạm trần sức chứa.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum OverflowPolicy {
        /// Từ chối ngay yêu cầu mới đến (Tail Drop — báo áp lực ngược lên nguồn).
        RejectNewest,
        /// Loại bỏ phần tử cũ nhất để nhường chỗ cho bản tin mới nhất (Head Drop — telemetry).
        DropOldest,
    }

    /// Kết quả đẩy một tác vụ vào hàng đợi có giới hạn.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum SendResult {
        /// Tác vụ được nhận vào hàng đợi bình thường.
        Accepted,
        /// Tác vụ được nhận sau khi đẩy bỏ phần tử cũ nhất (chỉ ở chế độ `DropOldest`).
        AcceptedEvictingOldest,
        /// Hàng đợi đầy; từ chối tác vụ mới để bảo toàn bộ nhớ và độ trễ.
        Rejected,
    }

    /// Số liệu quan trắc của hàng đợi giới hạn.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct QueueStats {
        pub pending: usize,
        pub capacity: usize,
        pub accepted: u64,
        pub rejected: u64,
        pub evicted: u64,
        pub peak_depth: usize,
    }

    /// Hàng đợi có giới hạn sức chứa thực thi áp lực ngược (Back-Pressure).
    #[derive(Debug)]
    pub struct BoundedQueue<T> {
        queue: VecDeque<T>,
        capacity: usize,
        policy: OverflowPolicy,
        accepted: u64,
        rejected: u64,
        evicted: u64,
        peak_depth: usize,
    }

    impl<T> BoundedQueue<T> {
        /// Tạo hàng đợi giới hạn với chính sách mặc định [`OverflowPolicy::RejectNewest`].
        pub fn new(capacity: usize) -> Result<Self, ScalingError> {
            Self::with_policy(capacity, OverflowPolicy::RejectNewest)
        }

        /// Tạo hàng đợi giới hạn với chính sách tràn chỉ định rõ.
        pub fn with_policy(capacity: usize, policy: OverflowPolicy) -> Result<Self, ScalingError> {
            if capacity == 0 {
                return Err(ScalingError::InvalidConfig(
                    "sức chứa hàng đợi phải lớn hơn 0",
                ));
            }
            Ok(Self {
                queue: VecDeque::with_capacity(capacity),
                capacity,
                policy,
                accepted: 0,
                rejected: 0,
                evicted: 0,
                peak_depth: 0,
            })
        }

        /// Gửi một tác vụ vào hàng đợi theo chính sách tràn đã cấu hình.
        pub fn send(&mut self, job: T) -> SendResult {
            if self.queue.len() >= self.capacity {
                match self.policy {
                    OverflowPolicy::RejectNewest => {
                        self.rejected += 1;
                        SendResult::Rejected
                    }
                    OverflowPolicy::DropOldest => {
                        self.queue.pop_front();
                        self.queue.push_back(job);
                        self.evicted += 1;
                        self.accepted += 1;
                        SendResult::AcceptedEvictingOldest
                    }
                }
            } else {
                self.queue.push_back(job);
                self.accepted += 1;
                if self.queue.len() > self.peak_depth {
                    self.peak_depth = self.queue.len();
                }
                SendResult::Accepted
            }
        }

        /// Lấy tác vụ tiếp theo theo thứ tự FIFO để xử lý.
        pub fn recv(&mut self) -> Option<T> {
            self.queue.pop_front()
        }

        /// Số tác vụ đang nằm chờ trong hàng đợi.
        pub fn pending(&self) -> usize {
            self.queue.len()
        }

        /// Tổng số tác vụ bị từ chối do áp lực ngược.
        pub fn rejected_count(&self) -> u64 {
            self.rejected
        }

        /// Mức chiếm dụng hiện tại của hàng đợi trong đoạn `[0.0, 1.0]`.
        pub fn utilization(&self) -> f64 {
            self.queue.len() as f64 / self.capacity as f64
        }

        /// Trả về ảnh chụp toàn bộ chỉ số vận hành của hàng đợi.
        pub fn stats(&self) -> QueueStats {
            QueueStats {
                pending: self.queue.len(),
                capacity: self.capacity,
                accepted: self.accepted,
                rejected: self.rejected,
                evicted: self.evicted,
                peak_depth: self.peak_depth,
            }
        }
    }

    /// Định luật Little ($L = \lambda \cdot W$): tính số tác vụ đồng thời trung bình đang lưu trong hệ thống.
    ///
    /// - `arrival_rate_rps`: tốc độ đến (yêu cầu/giây).
    /// - `avg_latency_ms`: thời gian lưu trú trung bình gồm thời gian chờ + xử lý (mili-giây).
    pub fn littles_law_concurrency(arrival_rate_rps: f64, avg_latency_ms: f64) -> f64 {
        arrival_rate_rps.max(0.0) * (avg_latency_ms.max(0.0) / 1000.0)
    }

    /// Tính thông lượng tối đa bền vững trước khi hàng đợi chạm ngưỡng quá tải theo công suất xử lý.
    pub fn max_sustainable_rps(workers: usize, service_time_ms: f64) -> Result<f64, ScalingError> {
        if workers == 0 || !service_time_ms.is_finite() || service_time_ms <= 0.0 {
            return Err(ScalingError::InvalidConfig(
                "workers và service_time_ms phải dương và hữu hạn",
            ));
        }
        Ok((workers as f64) * (1000.0 / service_time_ms))
    }

    /// Quyết định định tuyến sau khi yêu cầu vượt qua toàn bộ các cửa bảo vệ.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct RouteDecision {
        pub client_id: String,
        pub cache_key: String,
        pub cache_shard: String,
        pub backend_server: String,
    }

    /// Kết quả tiếp nhận đầu vào tại cổng [`ScalingGateway`].
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum AdmissionOutcome {
        Queued { pending: usize },
        RateLimited { retry_after_ms: u64 },
        LoadShed { pending: usize, capacity: usize },
    }

    #[derive(Debug, Clone)]
    struct QueuedRequest {
        client_id: String,
        cache_key: String,
    }

    /// Cổng điều phối tích hợp cả 4 mẫu: Rate Limiting -> Back-Pressure -> Consistent Hash -> Load Balancing.
    pub struct ScalingGateway {
        client_buckets: HashMap<String, TokenBucket>,
        client_capacity: u64,
        client_refill_per_sec: u64,
        queue: BoundedQueue<QueuedRequest>,
        cache_ring: ConsistentHashRing,
        balancer: Box<dyn BalancingStrategy>,
        backends: Vec<Server>,
        total_rate_limited: u64,
        total_load_shed: u64,
        total_routed: u64,
    }

    impl ScalingGateway {
        /// Khởi tạo cổng điều phối mới.
        pub fn new(
            client_capacity: u64,
            client_refill_per_sec: u64,
            queue_capacity: usize,
            cache_ring: ConsistentHashRing,
            balancer: Box<dyn BalancingStrategy>,
            backends: Vec<Server>,
        ) -> Result<Self, ScalingError> {
            if client_capacity == 0 || client_refill_per_sec == 0 {
                return Err(ScalingError::InvalidConfig(
                    "hạn mức token bucket phải dương",
                ));
            }
            if cache_ring.server_count() == 0 {
                return Err(ScalingError::EmptyCluster);
            }
            let queue = BoundedQueue::new(queue_capacity)?;
            Ok(Self {
                client_buckets: HashMap::new(),
                client_capacity,
                client_refill_per_sec,
                queue,
                cache_ring,
                balancer,
                backends,
                total_rate_limited: 0,
                total_load_shed: 0,
                total_routed: 0,
            })
        }

        /// Bước 1 & 2: Kiểm tra giới hạn tần suất theo `client_id`, sau đó đẩy vào hàng đợi áp lực ngược.
        pub fn admit(&mut self, client_id: &str, cache_key: &str, now_ms: u64) -> AdmissionOutcome {
            let cap = self.client_capacity;
            let rate = self.client_refill_per_sec;
            let bucket = self
                .client_buckets
                .entry(client_id.to_string())
                .or_insert_with(|| {
                    TokenBucket::new(cap, rate, now_ms).expect("hạn mức đã kiểm chứng dương")
                });

            if let RateDecision::Denied { retry_after_ms } = bucket.try_acquire(now_ms) {
                self.total_rate_limited += 1;
                return AdmissionOutcome::RateLimited { retry_after_ms };
            }

            let req = QueuedRequest {
                client_id: client_id.to_string(),
                cache_key: cache_key.to_string(),
            };
            match self.queue.send(req) {
                SendResult::Accepted | SendResult::AcceptedEvictingOldest => {
                    AdmissionOutcome::Queued {
                        pending: self.queue.pending(),
                    }
                }
                SendResult::Rejected => {
                    self.total_load_shed += 1;
                    let st = self.queue.stats();
                    AdmissionOutcome::LoadShed {
                        pending: st.pending,
                        capacity: st.capacity,
                    }
                }
            }
        }

        /// Bước 3 & 4: Rút tối đa `max_batch` yêu cầu từ hàng đợi để phân mảnh cache và chọn backend.
        pub fn dispatch_batch(
            &mut self,
            max_batch: usize,
        ) -> Result<Vec<RouteDecision>, ScalingError> {
            let mut routed = Vec::new();
            for _ in 0..max_batch {
                let Some(req) = self.queue.recv() else {
                    break;
                };
                let Some(backend) = self.balancer.pick(&self.backends) else {
                    // Đưa lỗi rõ ràng nếu mọi máy chủ backend đều sập.
                    return Err(ScalingError::EmptyCluster);
                };
                let cache_shard = self
                    .cache_ring
                    .find_server(&req.cache_key)
                    .ok_or(ScalingError::EmptyCluster)?
                    .to_string();
                self.total_routed += 1;
                routed.push(RouteDecision {
                    client_id: req.client_id,
                    cache_key: req.cache_key,
                    cache_shard,
                    backend_server: backend.name.clone(),
                });
            }
            Ok(routed)
        }

        /// Cập nhật trạng thái sức khỏe của một backend theo tên.
        pub fn set_backend_health(
            &mut self,
            name: &str,
            healthy: bool,
        ) -> Result<(), ScalingError> {
            let Some(srv) = self.backends.iter_mut().find(|s| s.name == name) else {
                return Err(ScalingError::ServerNotFound(name.to_string()));
            };
            srv.healthy = healthy;
            Ok(())
        }

        /// Số lượng yêu cầu bị chặn do vượt tần suất.
        pub fn total_rate_limited(&self) -> u64 {
            self.total_rate_limited
        }

        /// Số lượng yêu cầu bị xả tải do hàng đợi đầy.
        pub fn total_load_shed(&self) -> u64 {
            self.total_load_shed
        }

        /// Số lượng yêu cầu đã được điều phối thành công.
        pub fn total_routed(&self) -> u64 {
            self.total_routed
        }

        /// Độ sâu hiện tại của hàng đợi chờ xử lý.
        pub fn queue_depth(&self) -> usize {
            self.queue.pending()
        }
    }
}

fn main() -> Result<(), ScalingError> {
    println!("══════════════════════════════════════════════════════════════════════════");
    println!("   CHƯƠNG 59: THIẾT KẾ HỆ THỐNG MỞ RỘNG (SCALING PATTERNS — RUST 2024)   ");
    println!("══════════════════════════════════════════════════════════════════════════");

    // 1. Cân bằng tải: Xoay vòng, Ít kết nối, Trọng số mượt Nginx & P2C
    let servers = vec![
        Server::new("web-1", 5, 1),
        Server::new("web-2", 2, 3),
        Server::new("web-3", 8, 1),
    ];
    println!("\n1. CÂN BẰNG TẢI");
    let mut rr = RoundRobin::new();
    let rr_seq: Vec<&str> = (0..5)
        .filter_map(|_| rr.pick(&servers).map(|s| s.name.as_str()))
        .collect();
    println!("   Xoay vòng (RR)        : {:?}", rr_seq);
    println!(
        "   Ít kết nối nhất (LC)  : {:?}",
        LeastConnections.pick(&servers).map(|s| &s.name)
    );
    let mut swrr = SmoothWeightedRoundRobin::new();
    let swrr_seq: Vec<&str> = (0..5)
        .filter_map(|_| swrr.pick(&servers).map(|s| s.name.as_str()))
        .collect();
    println!(
        "   Trọng số mượt (SWRR)  : {:?} (xen kẽ đều theo tỷ lệ 1:3:1)",
        swrr_seq
    );
    let mut p2c = PowerOfTwoChoices::new(42);
    let p2c_pick = p2c.pick(&servers).map(|s| s.name.as_str());
    println!("   Hai lựa chọn (P2C)    : {:?}", p2c_pick);

    // 2. Băm nhất quán + Nhân bản không trùng máy chủ vật lý
    println!("\n2. BĂM NHẤT QUÁN (150 nút ảo/máy, bộ trộn tuyết lở SplitMix64)");
    let mut ring = ConsistentHashRing::new(150)?;
    for m in ["cache-A", "cache-B", "cache-C", "cache-D"] {
        ring.add_server(m)?;
    }
    let sample_keys: Vec<String> = (0..1000).map(|i| format!("user:{i}")).collect();
    let before: Vec<String> = sample_keys
        .iter()
        .map(|k| ring.find_server(k).unwrap().to_string())
        .collect();
    ring.remove_server("cache-B")?;
    let kept = sample_keys
        .iter()
        .enumerate()
        .filter(|(i, k)| ring.find_server(k).unwrap() == before[*i])
        .count();
    println!(
        "   Bỏ cache-B khỏi 4 máy : {}/{} khóa GIỮ NGUYÊN (~{:.1}%)",
        kept,
        sample_keys.len(),
        kept as f64 / 10.0
    );
    println!(
        "   3 bản sao của user:42 : {:?}",
        ring.find_replicas("user:42", 3)
    );

    // 3. Giới hạn tần suất tất định với FakeClock
    println!(
        "\n3. GIỚI HẠN TẦN SUẤT (FakeClock tất định, TokenBucket vi lượng & SlidingWindowLog)"
    );
    let clock = FakeClock::new(1_000);
    let mut bucket = TokenBucket::new(3, 2, clock.now_ms())?;
    let mut statuses = Vec::new();
    for _ in 0..4 {
        statuses.push(bucket.try_acquire(clock.now_ms()).is_allowed());
    }
    println!("   4 yêu cầu liên tiếp tại t=1000ms : {:?}", statuses);
    clock.advance_ms(500);
    println!(
        "   Tua +500ms (tốc độ 2 token/s)     : {:?}",
        bucket.try_acquire(clock.now_ms())
    );

    let mut swl = SlidingWindowLog::new(2, 1_000)?;
    println!(
        "   Cửa sổ trượt (2/1000ms) ở t=900, 950, 1100: [{}, {}, {}]",
        swl.try_acquire(900).is_allowed(),
        swl.try_acquire(950).is_allowed(),
        swl.try_acquire(1100).is_allowed()
    );

    // 4. Back-pressure, Định luật Little & Cổng điều phối tích hợp
    println!("\n4. BACK-PRESSURE & ĐỊNH LUẬT LITTLE");
    let concurrency = littles_law_concurrency(1_000.0, 40.0);
    println!(
        "   Little's Law (1000 RPS, 40 ms)    : L = {:.1} tác vụ đồng thời",
        concurrency
    );
    let mut gateway = ScalingGateway::new(
        2,
        1,
        2,
        ring,
        Box::new(SmoothWeightedRoundRobin::new()),
        servers,
    )?;
    for idx in 1..=4 {
        let client = format!("tenant-{}", (idx % 2) + 1);
        let outcome = gateway.admit(&client, &format!("order:{idx}"), clock.now_ms());
        println!("   Tiếp nhận đơn #{idx} ({client})    : {:?}", outcome);
    }
    let dispatched = gateway.dispatch_batch(10)?;
    println!(
        "   Điều phối {} đơn qua cổng        : {:?}",
        dispatched.len(),
        dispatched
    );

    println!("\n══════════════════════════════════════════════════════════════════════════");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn three_servers() -> Vec<Server> {
        vec![
            Server::new("a", 5, 1),
            Server::new("b", 2, 3),
            Server::new("c", 8, 1),
        ]
    }

    #[test]
    fn round_robin_distributes_evenly_and_skips_unhealthy() {
        let mut servers = three_servers();
        servers[1].healthy = false; // b bị đánh dấu chết
        let mut rr = RoundRobin::new();
        let picks: Vec<&str> = (0..4)
            .map(|_| rr.pick(&servers).unwrap().name.as_str())
            .collect();
        assert_eq!(picks, vec!["a", "c", "a", "c"]);
    }

    #[test]
    fn round_robin_all_unhealthy_or_empty_returns_none() {
        let empty: Vec<Server> = Vec::new();
        let mut rr = RoundRobin::new();
        assert!(rr.pick(&empty).is_none());

        let all_dead = vec![Server::new("a", 0, 1).with_healthy(false)];
        assert!(rr.pick(&all_dead).is_none());
    }

    #[test]
    fn least_connections_picks_idlest_healthy_server() {
        let mut servers = three_servers();
        assert_eq!(LeastConnections.pick(&servers).unwrap().name, "b");
        servers[1].healthy = false;
        assert_eq!(LeastConnections.pick(&servers).unwrap().name, "a");
    }

    #[test]
    fn smooth_weighted_round_robin_interleaves_without_burst() {
        let servers = three_servers(); // trọng số a=1, b=3, c=1
        let mut swrr = SmoothWeightedRoundRobin::new();
        let seq: Vec<&str> = (0..5)
            .map(|_| swrr.pick(&servers).unwrap().name.as_str())
            .collect();
        // Nginx SWRR phải xen kẽ "b, a, b, c, b" thay vì dồn "a, b, b, b, c".
        assert_eq!(seq, vec!["b", "a", "b", "c", "b"]);
        let b_count = seq.iter().filter(|&&n| n == "b").count();
        assert_eq!(b_count, 3);
    }

    #[test]
    fn smooth_weighted_round_robin_handles_zero_weights_and_health() {
        let servers = vec![
            Server::new("x", 0, 0),
            Server::new("y", 0, 0).with_healthy(false),
            Server::new("z", 0, 0),
        ];
        let mut swrr = SmoothWeightedRoundRobin::new();
        let seq: Vec<&str> = (0..4)
            .map(|_| swrr.pick(&servers).unwrap().name.as_str())
            .collect();
        assert_eq!(seq, vec!["x", "z", "x", "z"]);
    }

    #[test]
    fn p2c_picks_less_loaded_candidate_and_skips_dead() {
        let servers = vec![
            Server::new("s0", 100, 1),
            Server::new("s1", 1, 1),
            Server::new("s2", 2, 1),
            Server::new("s3", 500, 1).with_healthy(false),
        ];
        let mut p2c = PowerOfTwoChoices::new(7);
        for _ in 0..30 {
            let picked = p2c.pick(&servers).unwrap();
            assert!(picked.healthy);
            assert_ne!(picked.name, "s3");
        }
        // Trường hợp chỉ có đúng 1 máy sống phải trả về máy đó ngay.
        let one_alive = vec![
            Server::new("dead", 0, 1).with_healthy(false),
            Server::new("alive", 42, 1),
        ];
        assert_eq!(p2c.pick(&one_alive).unwrap().name, "alive");
    }

    #[test]
    fn hash_avalanche_eliminates_sequential_clustering() {
        // Kiểm tra tính chất tuyết lở: "node#0" vs "node#1" khác 1 bit ở cuối
        // nhưng hash_key phải khác ít nhất 20/64 bit (lý thuyết ~32 bit).
        let diff_bits = (hash_key("node#0") ^ hash_key("node#1")).count_ones();
        assert!(
            diff_bits >= 20,
            "số bit đổi chỉ đạt {diff_bits}/64 — yếu hiệu ứng tuyết lở"
        );
        // Trái lại FNV-1a trần đổi rất ít bit trên chuỗi gần giống nhau.
        let raw_diff = (fnv1a_64("node#0") ^ fnv1a_64("node#1")).count_ones();
        assert!(raw_diff < diff_bits);

        let mut ring = ConsistentHashRing::new(150).unwrap();
        for m in ["A", "B", "C", "D"] {
            ring.add_server(m).unwrap();
        }
        let keys: Vec<String> = (0..2_000).map(|i| format!("key:{i}")).collect();
        let key_refs: Vec<&str> = keys.iter().map(|s| s.as_str()).collect();
        let dist = ring.distribution_stats(&key_refs);
        for (srv, cnt) in &dist {
            assert!(
                (300..=700).contains(cnt),
                "máy {srv} bị lệch tải bất thường: {cnt}/2000"
            );
        }
    }

    #[test]
    fn consistent_hash_validates_config_and_membership() {
        assert!(matches!(
            ConsistentHashRing::new(0),
            Err(ScalingError::InvalidConfig(_))
        ));
        let mut ring = ConsistentHashRing::new(50).unwrap();
        assert!(matches!(
            ring.add_server("  "),
            Err(ScalingError::InvalidConfig(_))
        ));
        ring.add_server("cache-1").unwrap();
        assert!(matches!(
            ring.add_server("cache-1"),
            Err(ScalingError::DuplicateServer(_))
        ));
        assert!(matches!(
            ring.remove_server("missing"),
            Err(ScalingError::ServerNotFound(_))
        ));
        assert_eq!(ring.vnode_count(), 50);
    }

    #[test]
    fn consistent_hash_minimizes_remapping_on_node_removal() {
        let mut ring = ConsistentHashRing::new(150).unwrap();
        for m in ["A", "B", "C", "D"] {
            ring.add_server(m).unwrap();
        }
        let keys: Vec<String> = (0..1_000).map(|i| format!("k:{i}")).collect();
        let before: std::collections::HashMap<&str, String> = keys
            .iter()
            .map(|k| (k.as_str(), ring.find_server(k).unwrap().to_string()))
            .collect();

        ring.remove_server("B").unwrap();
        assert_eq!(ring.server_count(), 3);
        assert_eq!(ring.vnode_count(), 450);

        let kept = keys
            .iter()
            .filter(|k| ring.find_server(k).unwrap() == before[k.as_str()])
            .count();
        assert!(kept > 650, "chỉ giữ {kept}/1000 khóa khi bỏ 1/4 máy");

        // Bất biến sống còn: MỌI khóa bị chuyển chỗ đều phải từng thuộc máy "B".
        for k in &keys {
            let after = ring.find_server(k).unwrap();
            if after != before[k.as_str()] {
                assert_eq!(before[k.as_str()], "B");
            }
        }
    }

    #[test]
    fn consistent_hash_minimizes_remapping_on_node_addition() {
        let mut ring = ConsistentHashRing::new(150).unwrap();
        for m in ["A", "B", "C"] {
            ring.add_server(m).unwrap();
        }
        let keys: Vec<String> = (0..1_000).map(|i| format!("session:{i}")).collect();
        let before: std::collections::HashMap<&str, String> = keys
            .iter()
            .map(|k| (k.as_str(), ring.find_server(k).unwrap().to_string()))
            .collect();

        ring.add_server("D").unwrap();

        // Bất biến thêm nút: KHÔNG khóa nào nhảy từ A sang B hoặc B sang C — chỉ nhảy sang nút mới D!
        let mut moved_to_d = 0;
        for k in &keys {
            let after = ring.find_server(k).unwrap();
            if after != before[k.as_str()] {
                assert_eq!(after, "D", "khóa {k} di chuyển sang {after} thay vì D");
                moved_to_d += 1;
            }
        }
        assert!(moved_to_d > 100 && moved_to_d < 400);
    }

    #[test]
    fn consistent_hash_replicas_returns_distinct_physical_servers() {
        let mut ring = ConsistentHashRing::new(100).unwrap();
        for m in ["node-1", "node-2", "node-3"] {
            ring.add_server(m).unwrap();
        }
        let replicas = ring.find_replicas("tenant:alpha:doc:9", 3);
        assert_eq!(replicas.len(), 3);
        let unique: std::collections::HashSet<&str> = replicas.iter().copied().collect();
        assert_eq!(
            unique.len(),
            3,
            "bản sao phải nằm trên 3 máy vật lý khác nhau"
        );

        // Yêu cầu nhiều hơn số máy vật lý thì chỉ trả tối đa số máy hiện có.
        assert_eq!(ring.find_replicas("tenant:alpha:doc:9", 10).len(), 3);
        assert!(ring.find_replicas("any", 0).is_empty());
    }

    #[test]
    fn consistent_hash_empty_ring_returns_none() {
        let ring = ConsistentHashRing::new(10).unwrap();
        assert_eq!(ring.find_server("user:1"), None);
        assert!(ring.find_replicas("user:1", 2).is_empty());
    }

    #[test]
    fn token_bucket_validates_config_and_allows_burst() {
        assert!(matches!(
            TokenBucket::new(0, 1, 0),
            Err(ScalingError::InvalidConfig(_))
        ));
        assert!(matches!(
            TokenBucket::new(5, 0, 0),
            Err(ScalingError::InvalidConfig(_))
        ));
        let mut tb = TokenBucket::new(3, 1, 100).unwrap();
        assert!(matches!(
            tb.try_acquire(100),
            RateDecision::Allowed { remaining: 2 }
        ));
        assert!(matches!(
            tb.try_acquire(100),
            RateDecision::Allowed { remaining: 1 }
        ));
        assert!(matches!(
            tb.try_acquire(100),
            RateDecision::Allowed { remaining: 0 }
        ));
        assert!(matches!(
            tb.try_acquire(100),
            RateDecision::Denied {
                retry_after_ms: 1000
            }
        ));
    }

    #[test]
    fn token_bucket_refills_precisely_and_rejects_excess_cost() {
        let mut tb = TokenBucket::new(4, 2, 0).unwrap(); // 2 token/s => 500ms/token
        assert!(matches!(
            tb.try_acquire_n(5, 0),
            Err(ScalingError::InvalidConfig(_))
        ));
        assert!(matches!(
            tb.try_acquire_n(0, 0),
            Err(ScalingError::InvalidConfig(_))
        ));
        assert!(tb.try_acquire_n(4, 0).unwrap().is_allowed());
        // Sau 250ms chỉ có 0.5 token -> chưa đủ 1 token, phải chờ thêm 250ms nữa.
        assert_eq!(
            tb.try_acquire(250),
            RateDecision::Denied {
                retry_after_ms: 250
            }
        );
        assert!(tb.try_acquire(500).is_allowed());
    }

    #[test]
    fn token_bucket_ignores_backward_clock_skew_and_caps_capacity() {
        let mut tb = TokenBucket::new(2, 10, 5_000).unwrap();
        assert!(tb.try_acquire(5_000).is_allowed()); // còn 1
        // Đồng hồ nhảy lùi về 1_000ms (NTP skew): KHÔNG được rút bớt token, vẫn còn 1!
        assert_eq!(tb.available_tokens_at(1_000), 1);
        assert!(tb.try_acquire(4_000).is_allowed()); // tiêu nốt token cuối ở mốc cũ
        // Tua rất xa nhưng dung lượng ghim chặt ở 2.
        assert_eq!(tb.available_tokens_at(10_000_000), 2);
    }

    #[test]
    fn sliding_window_log_prevents_fixed_window_boundary_burst() {
        let mut limiter = SlidingWindowLog::new(3, 1_000).unwrap();
        // 3 yêu cầu ở cuối giây đầu: t=900, 950, 990
        assert!(limiter.try_acquire(900).is_allowed());
        assert!(limiter.try_acquire(950).is_allowed());
        assert!(limiter.try_acquire(990).is_allowed());
        // Tại t=1_050 (đã sang giây mới theo cửa sổ cố định!), cửa sổ trượt [51..=1050] vẫn đủ 3 -> CHẶN!
        assert_eq!(
            limiter.try_acquire(1_050),
            RateDecision::Denied {
                retry_after_ms: 850 // 900 + 1000 - 1050
            }
        );
        // Đến t=1_900 đúng mốc 900 + 1000, yêu cầu đầu hết hạn -> CHO!
        assert!(limiter.try_acquire(1_900).is_allowed());
    }

    #[test]
    fn sliding_window_log_validates_config_and_small_timestamps() {
        assert!(matches!(
            SlidingWindowLog::new(0, 1000),
            Err(ScalingError::InvalidConfig(_))
        ));
        assert!(matches!(
            SlidingWindowLog::new(10, 0),
            Err(ScalingError::InvalidConfig(_))
        ));
        // Đảm bảo now_ms < window_ms không tràn số học u64
        let mut limiter = SlidingWindowLog::new(2, 10_000).unwrap();
        assert!(limiter.try_acquire(0).is_allowed());
        assert!(limiter.try_acquire(50).is_allowed());
        assert_eq!(limiter.active_in_window(50), 2);
        assert!(!limiter.try_acquire(100).is_allowed());
    }

    #[test]
    fn fake_clock_drives_deterministic_rate_limiting() {
        let clock = FakeClock::new(0);
        let mut bucket = TokenBucket::new(2, 1, clock.now_ms()).unwrap();
        assert!(bucket.try_acquire(clock.now_ms()).is_allowed());
        assert!(bucket.try_acquire(clock.now_ms()).is_allowed());
        assert!(!bucket.try_acquire(clock.now_ms()).is_allowed());

        clock.advance_ms(1_000);
        assert!(bucket.try_acquire(clock.now_ms()).is_allowed());
        clock.set_ms(500); // kiểm thử lùi đồng hồ
        assert_eq!(bucket.available_tokens_at(clock.now_ms()), 0);
    }

    #[test]
    fn bounded_queue_reject_newest_enforces_backpressure_and_stats() {
        let mut q = BoundedQueue::new(2).unwrap();
        assert_eq!(q.send("job-1"), SendResult::Accepted);
        assert_eq!(q.send("job-2"), SendResult::Accepted);
        assert_eq!(q.send("job-3"), SendResult::Rejected);
        assert_eq!(q.rejected_count(), 1);
        assert!((q.utilization() - 1.0).abs() < f64::EPSILON);

        let st = q.stats();
        assert_eq!(st.pending, 2);
        assert_eq!(st.peak_depth, 2);
        assert_eq!(st.accepted, 2);
        assert_eq!(st.rejected, 1);

        assert_eq!(q.recv(), Some("job-1"));
        assert_eq!(q.send("job-3"), SendResult::Accepted);
        assert_eq!(q.recv(), Some("job-2"));
        assert_eq!(q.recv(), Some("job-3"));
        assert_eq!(q.recv(), None);
    }

    #[test]
    fn bounded_queue_drop_oldest_evicts_stale_item() {
        let mut q = BoundedQueue::with_policy(2, OverflowPolicy::DropOldest).unwrap();
        assert_eq!(q.send(10), SendResult::Accepted);
        assert_eq!(q.send(20), SendResult::Accepted);
        assert_eq!(q.send(30), SendResult::AcceptedEvictingOldest);
        assert_eq!(q.stats().evicted, 1);
        assert_eq!(q.recv(), Some(20));
        assert_eq!(q.recv(), Some(30));
    }

    #[test]
    fn bounded_queue_rejects_zero_capacity() {
        let res = BoundedQueue::<i32>::new(0);
        assert!(matches!(res, Err(ScalingError::InvalidConfig(_))));
    }

    #[test]
    fn littles_law_and_sustainable_rps_match_theory() {
        // 500 RPS * 0.2s = 100 tác vụ đồng thời trung bình
        assert!((littles_law_concurrency(500.0, 200.0) - 100.0).abs() < 1e-9);
        // 4 worker, mỗi việc tốn 10ms => 400 RPS tối đa
        assert!((max_sustainable_rps(4, 10.0).unwrap() - 400.0).abs() < 1e-9);
        assert!(matches!(
            max_sustainable_rps(0, 10.0),
            Err(ScalingError::InvalidConfig(_))
        ));
        assert!(matches!(
            max_sustainable_rps(4, f64::NAN),
            Err(ScalingError::InvalidConfig(_))
        ));
    }

    #[test]
    fn scaling_gateway_coordinates_rate_limit_backpressure_and_routing() {
        let mut ring = ConsistentHashRing::new(64).unwrap();
        ring.add_server("redis-1").unwrap();
        ring.add_server("redis-2").unwrap();

        let backends = three_servers();
        let mut gw = ScalingGateway::new(
            2,
            1,
            2,
            ring,
            Box::new(SmoothWeightedRoundRobin::new()),
            backends,
        )
        .unwrap();

        // Client A gửi 3 lần ở t=0 -> 2 lần đầu vào queue (đầy queue=2), lần 3 bị RateLimited!
        assert_eq!(
            gw.admit("client-A", "k1", 0),
            AdmissionOutcome::Queued { pending: 1 }
        );
        assert_eq!(
            gw.admit("client-A", "k2", 0),
            AdmissionOutcome::Queued { pending: 2 }
        );
        assert_eq!(
            gw.admit("client-A", "k3", 0),
            AdmissionOutcome::RateLimited {
                retry_after_ms: 1000
            }
        );

        // Client B gửi khi queue đã đầy 2/2 -> vượt qua rate limit nhưng bị LoadShed do back-pressure!
        assert_eq!(
            gw.admit("client-B", "k4", 0),
            AdmissionOutcome::LoadShed {
                pending: 2,
                capacity: 2
            }
        );

        let batch = gw.dispatch_batch(5).unwrap();
        assert_eq!(batch.len(), 2);
        assert_eq!(batch[0].backend_server, "b");
        assert_eq!(batch[1].backend_server, "a");
        assert_eq!(gw.total_rate_limited(), 1);
        assert_eq!(gw.total_load_shed(), 1);
        assert_eq!(gw.total_routed(), 2);
        assert_eq!(gw.queue_depth(), 0);
    }

    #[test]
    fn scaling_gateway_reports_empty_cluster_when_all_backends_fail() {
        let mut ring = ConsistentHashRing::new(16).unwrap();
        ring.add_server("redis-1").unwrap();
        let mut gw = ScalingGateway::new(
            5,
            1,
            5,
            ring,
            Box::new(RoundRobin::new()),
            vec![Server::new("web-1", 0, 1)],
        )
        .unwrap();

        assert!(matches!(
            gw.admit("c1", "k1", 0),
            AdmissionOutcome::Queued { .. }
        ));
        gw.set_backend_health("web-1", false).unwrap();
        assert!(matches!(
            gw.dispatch_batch(1),
            Err(ScalingError::EmptyCluster)
        ));
        assert!(matches!(
            gw.set_backend_health("unknown", true),
            Err(ScalingError::ServerNotFound(_))
        ));
    }

    #[test]
    fn scaling_error_implements_display_and_std_error() {
        let err: Box<dyn std::error::Error> = Box::new(ScalingError::Overloaded {
            pending: 16,
            capacity: 16,
        });
        assert!(err.to_string().contains("16/16"));
        let rl = ScalingError::RateLimited {
            retry_after_ms: 250,
        };
        assert!(rl.to_string().contains("250 ms"));
    }
}
