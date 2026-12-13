#![forbid(unsafe_code)]

//! Chương 48: Kiến trúc hệ thống — Từ Khối đơn (Monolith) đến Vi dịch vụ (Microservices)
//! phân tán hiệu năng cao.
//!
//! Crate này mô hình hóa bốn trụ cột kỹ nghệ bằng Rust 2024 thuần `std`:
//! - [`architecture_model`]: Phân tích ngữ cảnh giới hạn (`BoundedContextSpec`), chi phí
//!   tuần tự hóa (`WireCodec`), ngân sách độ trễ (`LatencyBudget`), khuếch đại độ trễ đuôi
//!   và kinh tế học mật độ cụm máy chủ (`ClusterNodeSpec` / `RuntimeProfile`).
//! - [`resilience`]: Đồng hồ trừu tượng (`Clock` / `VirtualClock` / `MonotonicClock`),
//!   máy trạng thái ngắt mạch (`CircuitBreaker`) và vách ngăn không khóa (`BulkheadGate`).
//! - [`domain_contracts`]: Hợp đồng ranh giới miền `UserService` cho phép hoán đổi
//!   liền mạch giữa `InMemoryUserService` (Modular Monolith) và `RemoteRpcUserProxy`
//!   (Microservices) mà không sửa mã gọi.
//! - [`coordinator`]: Bộ điều phối `OrderCoordinatorService` kết hợp `BulkheadGate`,
//!   `CircuitBreaker` (không giữ `Mutex` qua lời gọi dịch vụ) và chính sách dữ liệu cũ.

pub mod architecture_model {
    use std::fmt::{self, Display};

    /// Ba hình thái tiến hóa kiến trúc phần mềm cốt lõi.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum ArchitectureMode {
        ClassicMonolith,
        ModularMonolith,
        Microservices,
    }

    impl ArchitectureMode {
        /// Tên hiển thị súc tích cho báo cáo kiến trúc.
        pub fn label(self) -> &'static str {
            match self {
                Self::ClassicMonolith => "Classic Monolith",
                Self::ModularMonolith => "Modular Monolith",
                Self::Microservices => "Distributed Microservices",
            }
        }
    }

    impl Display for ArchitectureMode {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str(self.label())
        }
    }

    /// Định dạng đóng gói và tuần tự hóa dữ liệu tại ranh giới giữa hai dịch vụ.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum WireCodec {
        /// Gọi hàm trực tiếp trong cùng tiến trình: mượn/di chuyển trên RAM, 0 byte mạng.
        InMemoryZeroCopy,
        /// Giao thức nhị phân gọn nhẹ kiểu Protobuf / MessagePack.
        ProtobufBinary,
        /// Văn bản JSON UTF-8 dễ đọc nhưng tốn băng thông và CPU phân tích cú pháp.
        JsonText,
    }

    impl WireCodec {
        /// Tổng kích thước gói tin trên dây (byte) sau khi cộng khung gói và nhãn trường.
        pub fn wire_bytes(self, payload_bytes: usize) -> usize {
            match self {
                Self::InMemoryZeroCopy => 0,
                Self::ProtobufBinary => payload_bytes.saturating_add(8),
                Self::JsonText => payload_bytes.saturating_mul(2).saturating_add(48),
            }
        }

        /// Chi phí CPU ước lượng (nano-giây) để đóng gói ở bên gửi và giải mã ở bên nhận.
        pub fn encode_decode_ns(self, payload_bytes: usize) -> u64 {
            match self {
                Self::InMemoryZeroCopy => 0,
                Self::ProtobufBinary => 4_000_u64.saturating_add((payload_bytes as u64) * 12),
                Self::JsonText => 18_000_u64.saturating_add((payload_bytes as u64) * 55),
            }
        }
    }

    /// Lỗi miền trong tính toán ngân sách độ trễ, quy hoạch cụm và đánh giá kiến trúc.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum ArchitectureError {
        InvalidCapacitySpec(&'static str),
        InvalidLatencyBudget,
        LatencyBudgetExceeded {
            hop: String,
            required_ns: u64,
            remaining_ns: u64,
        },
    }

    impl Display for ArchitectureError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::InvalidCapacitySpec(msg) => write!(f, "thông số cụm không hợp lệ: {msg}"),
                Self::InvalidLatencyBudget => {
                    write!(f, "ngân sách độ trễ tổng phải lớn hơn 0 nano-giây")
                }
                Self::LatencyBudgetExceeded {
                    hop,
                    required_ns,
                    remaining_ns,
                } => write!(
                    f,
                    "vượt ngân sách SLA tại chặng '{hop}': cần {required_ns} ns nhưng chỉ còn {remaining_ns} ns"
                ),
            }
        }
    }

    impl std::error::Error for ArchitectureError {}

    /// Mô tả chi phí của một chặng gọi dịch vụ trong chuỗi xử lý yêu cầu.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct ServiceHopSpec {
        pub name: String,
        pub compute_ns: u64,
        pub payload_bytes: usize,
        pub codec: WireCodec,
        pub network_rtt_ns: u64,
    }

    impl ServiceHopSpec {
        /// Khởi tạo thông số một chặng dịch vụ.
        pub fn new(
            name: impl Into<String>,
            compute_ns: u64,
            payload_bytes: usize,
            codec: WireCodec,
            network_rtt_ns: u64,
        ) -> Self {
            Self {
                name: name.into(),
                compute_ns,
                payload_bytes,
                codec,
                network_rtt_ns,
            }
        }

        /// Tổng thời gian tiêu tốn của riêng chặng này (tính toán + tuần tự hóa + RTT mạng).
        pub fn total_hop_ns(&self) -> u64 {
            self.compute_ns
                .saturating_add(self.codec.encode_decode_ns(self.payload_bytes))
                .saturating_add(self.network_rtt_ns)
        }
    }

    /// Bộ theo dõi ngân sách độ trễ (Deadline Propagation) xuyên suốt nhiều chặng gọi dịch vụ.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct LatencyBudget {
        total_budget_ns: u64,
        consumed_ns: u64,
        total_wire_bytes: usize,
        hops_executed: Vec<String>,
    }

    impl LatencyBudget {
        /// Tạo ngân sách độ trễ mới; từ chối giá trị 0 ngay lúc khởi tạo.
        pub fn new(total_budget_ns: u64) -> Result<Self, ArchitectureError> {
            if total_budget_ns == 0 {
                return Err(ArchitectureError::InvalidLatencyBudget);
            }
            Ok(Self {
                total_budget_ns,
                consumed_ns: 0,
                total_wire_bytes: 0,
                hops_executed: Vec::new(),
            })
        }

        /// Tiêu thụ một chặng dịch vụ. Nếu vượt ngân sách còn lại, trả lỗi ngay và giữ
        /// nguyên trạng thái cũ (không cộng dở dang).
        pub fn consume_hop(&mut self, hop: &ServiceHopSpec) -> Result<u64, ArchitectureError> {
            let required_ns = hop.total_hop_ns();
            let remaining = self.remaining_ns();
            if required_ns > remaining {
                return Err(ArchitectureError::LatencyBudgetExceeded {
                    hop: hop.name.clone(),
                    required_ns,
                    remaining_ns: remaining,
                });
            }
            self.consumed_ns = self.consumed_ns.saturating_add(required_ns);
            self.total_wire_bytes = self
                .total_wire_bytes
                .saturating_add(hop.codec.wire_bytes(hop.payload_bytes));
            self.hops_executed.push(hop.name.clone());
            Ok(self.remaining_ns())
        }

        /// Thời gian ngân sách còn lại (nano-giây).
        pub fn remaining_ns(&self) -> u64 {
            self.total_budget_ns.saturating_sub(self.consumed_ns)
        }

        /// Tổng thời gian đã tiêu thụ (nano-giây).
        pub fn consumed_ns(&self) -> u64 {
            self.consumed_ns
        }

        /// Tổng lưu lượng mạng tuần tự hóa qua các chặng (byte).
        pub fn total_wire_bytes(&self) -> usize {
            self.total_wire_bytes
        }

        /// Danh sách các chặng đã hoàn thành hợp lệ trong ngân sách.
        pub fn hops_executed(&self) -> &[String] {
            &self.hops_executed
        }
    }

    /// Tính xác suất một yêu cầu phân tán gặp chậm đuôi khi đi qua `hop_count` dịch vụ độc lập,
    /// với mỗi dịch vụ có xác suất chậm đuôi đơn lẻ là `single_hop_slow_prob`.
    ///
    /// Công thức: `1 - (1 - p)^k`.
    pub fn tail_amplification_probability(single_hop_slow_prob: f64, hop_count: usize) -> f64 {
        if hop_count == 0 || single_hop_slow_prob <= 0.0 {
            return 0.0;
        }
        if single_hop_slow_prob >= 1.0 {
            return 1.0;
        }
        let fast_all = (1.0 - single_hop_slow_prob).powi(hop_count.min(i32::MAX as usize) as i32);
        (1.0 - fast_all).clamp(0.0, 1.0)
    }

    /// Hồ sơ tài nguyên đặc trưng của một công nghệ triển khai vi dịch vụ.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct RuntimeProfile {
        pub name: &'static str,
        pub rss_mib: u64,
        pub cold_start_ms: u64,
        pub gc_pause_p99_ms: u64,
        pub rps_per_pod: u64,
    }

    impl RuntimeProfile {
        /// Hồ sơ dịch vụ Rust biên dịch mã máy tĩnh (không GC, RSS thấp).
        pub fn rust_native() -> Self {
            Self {
                name: "Rust 2024 Native",
                rss_mib: 14,
                cold_start_ms: 4,
                gc_pause_p99_ms: 0,
                rps_per_pod: 12_000,
            }
        }

        /// Hồ sơ dịch vụ JVM truyền thống (Spring Boot trên HotSpot GC mặc định).
        pub fn jvm_spring() -> Self {
            Self {
                name: "JVM Spring Boot",
                rss_mib: 512,
                cold_start_ms: 8_500,
                gc_pause_p99_ms: 45,
                rps_per_pod: 3_000,
            }
        }

        /// Hồ sơ dịch vụ Node.js đơn luồng V8.
        pub fn nodejs_express() -> Self {
            Self {
                name: "Node.js Express",
                rss_mib: 256,
                cold_start_ms: 1_800,
                gc_pause_p99_ms: 25,
                rps_per_pod: 2_000,
            }
        }
    }

    /// Thông số nút máy chủ Kubernetes để hoạch định dung lượng cụm.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct ClusterNodeSpec {
        pub node_ram_mib: u64,
        pub system_reserve_mib: u64,
        pub per_pod_overhead_mib: u64,
        pub target_rps: u64,
    }

    /// Báo cáo hoạch định hạ tầng và chi phí RAM khi chạy cùng tải mục tiêu.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct ClusterSizingReport {
        pub runtime_name: &'static str,
        pub pods_per_node: u64,
        pub pods_needed: u64,
        pub nodes_needed: u64,
        pub total_ram_mib: u64,
        pub cold_start_ms: u64,
        pub effective_p99_ms: u64,
    }

    impl ClusterNodeSpec {
        /// Tính số pod trên mỗi nút, số nút cần thuê và độ trễ đuôi dự kiến cho một `RuntimeProfile`.
        pub fn plan_cluster(
            &self,
            profile: &RuntimeProfile,
        ) -> Result<ClusterSizingReport, ArchitectureError> {
            if self.node_ram_mib <= self.system_reserve_mib {
                return Err(ArchitectureError::InvalidCapacitySpec(
                    "RAM của nút phải lớn hơn phần dự trữ hệ điều hành",
                ));
            }
            if profile.rss_mib == 0 || profile.rps_per_pod == 0 {
                return Err(ArchitectureError::InvalidCapacitySpec(
                    "RSS và thông lượng mỗi pod phải lớn hơn 0",
                ));
            }
            let usable_ram = self.node_ram_mib - self.system_reserve_mib;
            let footprint_per_pod = profile.rss_mib.saturating_add(self.per_pod_overhead_mib);
            let pods_per_node = usable_ram / footprint_per_pod;
            if pods_per_node == 0 {
                return Err(ArchitectureError::InvalidCapacitySpec(
                    "một nút không chứa nổi dù chỉ 1 pod với cấu hình RAM hiện tại",
                ));
            }
            let pods_needed = if self.target_rps == 0 {
                1
            } else {
                self.target_rps.div_ceil(profile.rps_per_pod)
            };
            let nodes_needed = pods_needed.div_ceil(pods_per_node);
            let total_ram_mib = pods_needed.saturating_mul(footprint_per_pod);
            // Giả định thời gian xử lý lõi là 2 ms cộng thêm jitter GC tại p99.
            let effective_p99_ms = 2_u64.saturating_add(profile.gc_pause_p99_ms);

            Ok(ClusterSizingReport {
                runtime_name: profile.name,
                pods_per_node,
                pods_needed,
                nodes_needed,
                total_ram_mib,
                cold_start_ms: profile.cold_start_ms,
                effective_p99_ms,
            })
        }
    }

    /// Bộ tiêu chí định lượng giúp thẩm định thời điểm tách Modular Monolith sang Microservices.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct BoundedContextSpec {
        pub team_count: usize,
        pub daily_active_users: u64,
        pub shared_db_tables: usize,
        pub independent_scale_factor: u32,
        pub sync_hop_fanout: usize,
    }

    /// Khuyến nghị kiến trúc kèm lý giải kỹ thuật rõ ràng.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct ArchitectureDecision {
        pub recommended: ArchitectureMode,
        pub rationale: String,
    }

    impl BoundedContextSpec {
        /// Đánh giá dựa trên định luật Conway, mức độ dính chặt dữ liệu và chi phí mạng.
        pub fn recommend_architecture(&self) -> ArchitectureDecision {
            if self.team_count <= 2 && self.daily_active_users < 50_000 {
                return ArchitectureDecision {
                    recommended: ArchitectureMode::ModularMonolith,
                    rationale: format!(
                        "Đội ngũ nhỏ ({} đội, {} DAU): giữ Modular Monolith để tránh gánh nặng CI/CD và truy vết phân tán",
                        self.team_count, self.daily_active_users
                    ),
                };
            }
            if self.shared_db_tables > 0 {
                return ArchitectureDecision {
                    recommended: ArchitectureMode::ModularMonolith,
                    rationale: format!(
                        "Còn {} bảng CSDL dùng chung: tách tiến trình lúc này sẽ tạo Distributed Monolith; cần tách schema trước",
                        self.shared_db_tables
                    ),
                };
            }
            if self.sync_hop_fanout >= 8 && self.independent_scale_factor < 4 {
                return ArchitectureDecision {
                    recommended: ArchitectureMode::ModularMonolith,
                    rationale: format!(
                        "Chuỗi gọi đồng bộ quá sâu ({} chặng) trong khi chênh lệch tải thấp ({}x): giữ trong RAM để bảo vệ SLA đuôi",
                        self.sync_hop_fanout, self.independent_scale_factor
                    ),
                };
            }
            if self.team_count >= 4 || self.independent_scale_factor >= 5 {
                return ArchitectureDecision {
                    recommended: ArchitectureMode::Microservices,
                    rationale: format!(
                        "Ranh giới dữ liệu sạch ({} đội độc lập, hệ số tải lệch {}x): tách Microservices mang lại lợi ích mở rộng rõ rệt",
                        self.team_count, self.independent_scale_factor
                    ),
                };
            }
            ArchitectureDecision {
                recommended: ArchitectureMode::ModularMonolith,
                rationale: "Chưa xuất hiện điểm nghẽn tổ chức hoặc chênh lệch tải cực đoan: tiếp tục tối ưu Modular Monolith".to_string(),
            }
        }
    }
}

pub mod resilience {
    use crate::domain_contracts::ServiceError;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
    use std::time::Instant;

    /// Giao ước trừu tượng hóa đồng hồ đo thời gian tính bằng mili-giây.
    ///
    /// Tách rời nguồn thời gian giúp kiểm thử toàn bộ chuyển trạng thái của Circuit Breaker
    /// hoàn toàn tất định mà không phụ thuộc `std::thread::sleep`.
    pub trait Clock: Send + Sync {
        fn now_ms(&self) -> u64;
    }

    /// Đồng hồ ảo tất định dùng cho kiểm thử đơn vị và mô phỏng ngoại tuyến.
    #[derive(Debug)]
    pub struct VirtualClock {
        now_ms: AtomicU64,
    }

    impl VirtualClock {
        /// Khởi tạo đồng hồ ảo tại mốc thời gian `initial_ms`.
        pub fn new(initial_ms: u64) -> Self {
            Self {
                now_ms: AtomicU64::new(initial_ms),
            }
        }

        /// Tua nhanh thời gian ảo thêm `delta_ms` mili-giây và trả về mốc mới.
        pub fn advance(&self, delta_ms: u64) -> u64 {
            self.now_ms
                .fetch_add(delta_ms, Ordering::SeqCst)
                .saturating_add(delta_ms)
        }

        /// Đặt lại mốc thời gian tuyệt đối.
        pub fn set(&self, ms: u64) {
            self.now_ms.store(ms, Ordering::SeqCst);
        }
    }

    impl Clock for VirtualClock {
        fn now_ms(&self) -> u64 {
            self.now_ms.load(Ordering::SeqCst)
        }
    }

    /// Đồng hồ đơn điệu thực tế dựa trên `std::time::Instant` cho môi trường chạy thật.
    #[derive(Debug)]
    pub struct MonotonicClock {
        epoch: Instant,
    }

    impl MonotonicClock {
        /// Tạo đồng hồ đơn điệu lấy mốc gốc tại thời điểm khởi tạo.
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

    /// Ba trạng thái chuẩn của mẫu thiết kế Ngắt mạch tự động (Circuit Breaker).
    #[derive(Debug, PartialEq, Eq, Clone, Copy)]
    pub enum CircuitState {
        /// Mạch đóng: lưu lượng đi qua bình thường.
        Closed,
        /// Mạch mở: từ chối nhanh mọi yêu cầu mới để bảo vệ hệ thống.
        Open,
        /// Mạch nửa mở: chỉ cho số lượng thăm dò giới hạn đi qua kiểm tra hồi phục.
        HalfOpen,
    }

    /// Cấu hình đã kiểm chứng của `CircuitBreaker` (áp dụng Smart Constructor).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct CircuitBreakerConfig {
        pub failure_threshold: usize,
        pub cooldown_ms: u64,
        pub half_open_max_probes: usize,
    }

    impl CircuitBreakerConfig {
        /// Tạo cấu hình hợp lệ; từ chối ngưỡng lỗi bằng 0 hoặc số thăm dò nửa mở bằng 0.
        pub fn new(
            failure_threshold: usize,
            cooldown_ms: u64,
            half_open_max_probes: usize,
        ) -> Result<Self, ServiceError> {
            if failure_threshold == 0 {
                return Err(ServiceError::InvalidConfig(
                    "failure_threshold phải lớn hơn 0",
                ));
            }
            if half_open_max_probes == 0 {
                return Err(ServiceError::InvalidConfig(
                    "half_open_max_probes phải lớn hơn 0",
                ));
            }
            Ok(Self {
                failure_threshold,
                cooldown_ms,
                half_open_max_probes,
            })
        }
    }

    /// Thống kê vận hành của bộ ngắt mạch phục vụ quan sát (Observability).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct BreakerMetrics {
        pub allowed: u64,
        pub rejected: u64,
        pub trips: u64,
        pub consecutive_failures: usize,
    }

    /// Máy trạng thái Ngắt mạch chống sập lan truyền (Cascading Failure Protection).
    #[derive(Debug)]
    pub struct CircuitBreaker {
        config: CircuitBreakerConfig,
        state: CircuitState,
        consecutive_failures: usize,
        opened_at_ms: Option<u64>,
        probes_in_flight: usize,
        allowed: u64,
        rejected: u64,
        trips: u64,
    }

    impl CircuitBreaker {
        /// Khởi tạo bộ ngắt mạch ở trạng thái `Closed`.
        pub fn new(config: CircuitBreakerConfig) -> Self {
            Self {
                config,
                state: CircuitState::Closed,
                consecutive_failures: 0,
                opened_at_ms: None,
                probes_in_flight: 0,
                allowed: 0,
                rejected: 0,
                trips: 0,
            }
        }

        /// Đọc trạng thái hiện tại của mạch.
        pub fn state(&self) -> CircuitState {
            self.state
        }

        /// Trả về ảnh chụp chỉ số vận hành hiện tại.
        pub fn metrics(&self) -> BreakerMetrics {
            BreakerMetrics {
                allowed: self.allowed,
                rejected: self.rejected,
                trips: self.trips,
                consecutive_failures: self.consecutive_failures,
            }
        }

        /// Xét quyền đi qua tại mốc thời gian `now_ms`.
        ///
        /// Lưu ý: hàm này chạy rất nhanh và KHÔNG gọi mạng; caller phải nhả `Mutex`
        /// ngay sau khi nhận kết quả `bool`.
        pub fn allow_request(&mut self, now_ms: u64) -> bool {
            match self.state {
                CircuitState::Closed => {
                    self.allowed += 1;
                    true
                }
                CircuitState::Open => {
                    let opened_at = self.opened_at_ms.unwrap_or(now_ms);
                    if now_ms.saturating_sub(opened_at) >= self.config.cooldown_ms {
                        self.state = CircuitState::HalfOpen;
                        self.probes_in_flight = 1;
                        self.allowed += 1;
                        true
                    } else {
                        self.rejected += 1;
                        false
                    }
                }
                CircuitState::HalfOpen => {
                    if self.probes_in_flight < self.config.half_open_max_probes {
                        self.probes_in_flight += 1;
                        self.allowed += 1;
                        true
                    } else {
                        self.rejected += 1;
                        false
                    }
                }
            }
        }

        /// Ghi nhận phản hồi lành mạnh từ dịch vụ đích (kể cả lỗi nghiệp vụ như `NotFound`).
        pub fn record_success(&mut self) {
            self.state = CircuitState::Closed;
            self.consecutive_failures = 0;
            self.opened_at_ms = None;
            self.probes_in_flight = 0;
        }

        /// Ghi nhận sự cố hạ tầng (mất kết nối, quá thời gian chờ) tại mốc `now_ms`.
        pub fn record_failure(&mut self, now_ms: u64) {
            self.consecutive_failures = self.consecutive_failures.saturating_add(1);
            self.probes_in_flight = self.probes_in_flight.saturating_sub(1);

            if self.state == CircuitState::HalfOpen
                || self.consecutive_failures >= self.config.failure_threshold
            {
                if self.state != CircuitState::Open {
                    self.trips = self.trips.saturating_add(1);
                }
                self.state = CircuitState::Open;
                self.opened_at_ms = Some(now_ms);
                self.probes_in_flight = 0;
            }
        }
    }

    /// Vách ngăn giới hạn đồng thời (Bulkhead) không khóa dựa trên `AtomicUsize` + RAII.
    #[derive(Debug, Clone)]
    pub struct BulkheadGate {
        available: Arc<AtomicUsize>,
        max_inflight: usize,
    }

    /// Chứng từ giữ chỗ đồng thời; tự động trả slot qua `Drop` dù hàm trả lỗi hay hoảng loạn.
    #[derive(Debug)]
    pub struct GateGuard {
        available: Arc<AtomicUsize>,
    }

    impl Drop for GateGuard {
        fn drop(&mut self) {
            self.available.fetch_add(1, Ordering::Release);
        }
    }

    impl BulkheadGate {
        /// Tạo vách ngăn mới với giới hạn `max_inflight > 0`.
        pub fn new(max_inflight: usize) -> Result<Self, ServiceError> {
            if max_inflight == 0 {
                return Err(ServiceError::InvalidConfig(
                    "max_inflight của Bulkhead phải lớn hơn 0",
                ));
            }
            Ok(Self {
                available: Arc::new(AtomicUsize::new(max_inflight)),
                max_inflight,
            })
        }

        /// Cố gắng giành một slot thực thi đồng thời bằng vòng lặp CAS không khóa.
        pub fn try_enter(&self) -> Option<GateGuard> {
            loop {
                let current = self.available.load(Ordering::Acquire);
                if current == 0 {
                    return None;
                }
                if self
                    .available
                    .compare_exchange_weak(
                        current,
                        current - 1,
                        Ordering::AcqRel,
                        Ordering::Relaxed,
                    )
                    .is_ok()
                {
                    return Some(GateGuard {
                        available: Arc::clone(&self.available),
                    });
                }
            }
        }

        /// Tổng sức chứa tối đa của vách ngăn.
        pub fn max_inflight(&self) -> usize {
            self.max_inflight
        }

        /// Số slot đang rảnh sẵn sàng phục vụ.
        pub fn available_slots(&self) -> usize {
            self.available.load(Ordering::Acquire)
        }

        /// Số yêu cầu đang chạy đồng thời bên trong vách ngăn.
        pub fn in_flight(&self) -> usize {
            self.max_inflight.saturating_sub(self.available_slots())
        }
    }
}

pub mod domain_contracts {
    use crate::architecture_model::WireCodec;
    use std::collections::HashMap;
    use std::fmt::{self, Display};
    use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
    use std::sync::{Arc, RwLock};

    /// Phân hạng tài khoản người dùng trong miền nghiệp vụ.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum AccountTier {
        Standard,
        Premium,
    }

    /// Dữ liệu người dùng trao đổi qua ranh giới dịch vụ.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct UserProfile {
        pub user_id: u64,
        pub username: String,
        pub email: String,
        pub tier: AccountTier,
    }

    /// Đánh dấu độ tươi dữ liệu khi hệ thống sử dụng suy giảm duyên dáng (Fallback Cache).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum DataFreshness {
        AuthoritativeLive,
        StaleFallbackCache,
    }

    /// Bản ghi đơn hàng kết quả sau khi điều phối liên miền.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct OrderRecord {
        pub order_id: u64,
        pub user_id: u64,
        pub item_name: String,
        pub price_cents: u64,
        pub user_source: DataFreshness,
    }

    /// Phân loại lỗi dịch vụ rạch ròi giữa lỗi nghiệp vụ và sự cố hạ tầng.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum ServiceError {
        NotFound,
        ValidationFailed(&'static str),
        Unavailable,
        Timeout { elapsed_ns: u64, budget_ns: u64 },
        CircuitOpen,
        BulkheadFull,
        InvalidConfig(&'static str),
    }

    impl ServiceError {
        /// Trả về `true` CHỈ với sự cố hạ tầng thật (mất dịch vụ hoặc quá hạn thời gian),
        /// tuyệt đối loại trừ lỗi nghiệp vụ như `NotFound` hay `ValidationFailed`.
        pub fn is_infrastructure_failure(&self) -> bool {
            matches!(self, Self::Unavailable | Self::Timeout { .. })
        }
    }

    impl Display for ServiceError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::NotFound => write!(f, "không tìm thấy tài nguyên người dùng"),
                Self::ValidationFailed(msg) => write!(f, "dữ liệu đầu vào không hợp lệ: {msg}"),
                Self::Unavailable => write!(f, "dịch vụ đích tạm thời mất khả dụng"),
                Self::Timeout {
                    elapsed_ns,
                    budget_ns,
                } => write!(
                    f,
                    "quá hạn gọi dịch vụ: tốn {elapsed_ns} ns vượt ngưỡng {budget_ns} ns"
                ),
                Self::CircuitOpen => {
                    write!(f, "ngắt mạch đang OPEN, từ chối nhanh để bảo vệ hệ thống")
                }
                Self::BulkheadFull => write!(f, "vách ngăn Bulkhead đã đầy sức chứa đồng thời"),
                Self::InvalidConfig(msg) => write!(f, "cấu hình dịch vụ không hợp lệ: {msg}"),
            }
        }
    }

    impl std::error::Error for ServiceError {}

    /// Giao ước ranh giới miền (Bounded Context Contract) cho dịch vụ người dùng.
    ///
    /// Ràng buộc `Send + Sync` cho phép chia sẻ đa luồng qua `Arc<dyn UserService>`.
    pub trait UserService: Send + Sync {
        fn get_user(&self, user_id: u64) -> Result<UserProfile, ServiceError>;
    }

    /// Hiện thực hóa chạy nội bộ trong RAM (Modular Monolith).
    pub struct InMemoryUserService {
        users: RwLock<HashMap<u64, UserProfile>>,
        down: AtomicBool,
        call_count: AtomicU64,
    }

    impl Default for InMemoryUserService {
        fn default() -> Self {
            Self::new()
        }
    }

    impl InMemoryUserService {
        /// Khởi tạo kho người dùng mẫu với dữ liệu ban đầu tất định.
        pub fn new() -> Self {
            let mut users = HashMap::new();
            users.insert(
                1,
                UserProfile {
                    user_id: 1,
                    username: "nguyen_van_a".to_string(),
                    email: "a@masterclass.vn".to_string(),
                    tier: AccountTier::Premium,
                },
            );
            users.insert(
                2,
                UserProfile {
                    user_id: 2,
                    username: "tran_thi_b".to_string(),
                    email: "b@masterclass.vn".to_string(),
                    tier: AccountTier::Standard,
                },
            );
            Self {
                users: RwLock::new(users),
                down: AtomicBool::new(false),
                call_count: AtomicU64::new(0),
            }
        }

        /// Đăng ký hoặc cập nhật hồ sơ người dùng.
        pub fn register_user(&self, profile: UserProfile) {
            let mut guard = self.users.write().expect("r/w lock không bị poisoned");
            guard.insert(profile.user_id, profile);
        }

        /// Bật/tắt chế độ mô phỏng sập dịch vụ.
        pub fn set_down(&self, down: bool) {
            self.down.store(down, Ordering::SeqCst);
        }

        /// Đọc tổng số cuộc gọi thực tế đã chạm tới dịch vụ này.
        pub fn call_count(&self) -> u64 {
            self.call_count.load(Ordering::SeqCst)
        }
    }

    impl UserService for InMemoryUserService {
        fn get_user(&self, user_id: u64) -> Result<UserProfile, ServiceError> {
            self.call_count.fetch_add(1, Ordering::SeqCst);
            if self.down.load(Ordering::SeqCst) {
                return Err(ServiceError::Unavailable);
            }
            let guard = self.users.read().expect("r/w lock không bị poisoned");
            guard.get(&user_id).cloned().ok_or(ServiceError::NotFound)
        }
    }

    /// Bộ chuyển tiếp RPC mô phỏng (Microservices Adapter) bọc quanh cùng giao ước `UserService`.
    ///
    /// Minh họa cách nâng cấp từ Modular Monolith sang Microservices mà không cần chạm vào mã
    /// điều phối của `OrderCoordinatorService`.
    pub struct RemoteRpcUserProxy {
        backend: Arc<dyn UserService>,
        codec: WireCodec,
        network_rtt_ns: u64,
        timeout_ns: u64,
        payload_bytes: usize,
        last_wire_bytes: AtomicUsize,
    }

    impl RemoteRpcUserProxy {
        /// Khởi tạo proxy RPC với thông số tuần tự hóa, độ trễ mạng và ngưỡng timeout.
        pub fn new(
            backend: Arc<dyn UserService>,
            codec: WireCodec,
            network_rtt_ns: u64,
            timeout_ns: u64,
            payload_bytes: usize,
        ) -> Result<Self, ServiceError> {
            if timeout_ns == 0 {
                return Err(ServiceError::InvalidConfig("timeout_ns phải lớn hơn 0"));
            }
            Ok(Self {
                backend,
                codec,
                network_rtt_ns,
                timeout_ns,
                payload_bytes,
                last_wire_bytes: AtomicUsize::new(0),
            })
        }

        /// Kích thước gói tin (byte) đã tuần tự hóa ở lần gọi gần nhất.
        pub fn last_wire_bytes(&self) -> usize {
            self.last_wire_bytes.load(Ordering::SeqCst)
        }
    }

    impl UserService for RemoteRpcUserProxy {
        fn get_user(&self, user_id: u64) -> Result<UserProfile, ServiceError> {
            let wire_bytes = self.codec.wire_bytes(self.payload_bytes);
            self.last_wire_bytes.store(wire_bytes, Ordering::SeqCst);
            let total_ns = self
                .codec
                .encode_decode_ns(self.payload_bytes)
                .saturating_add(self.network_rtt_ns);
            if total_ns > self.timeout_ns {
                return Err(ServiceError::Timeout {
                    elapsed_ns: total_ns,
                    budget_ns: self.timeout_ns,
                });
            }
            self.backend.get_user(user_id)
        }
    }
}

pub mod coordinator {
    use crate::domain_contracts::{
        DataFreshness, OrderRecord, ServiceError, UserProfile, UserService,
    };
    use crate::resilience::{
        BreakerMetrics, BulkheadGate, CircuitBreaker, CircuitBreakerConfig, CircuitState, Clock,
        MonotonicClock,
    };
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex, RwLock};

    /// Thống kê toàn diện các luồng đi qua `OrderCoordinatorService`.
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
    pub struct CoordinatorTelemetry {
        pub succeeded_live: u64,
        pub succeeded_stale_fallback: u64,
        pub business_rejected: u64,
        pub circuit_open_rejected: u64,
        pub bulkhead_rejected: u64,
        pub infra_failures: u64,
    }

    /// Bộ điều phối miền Đơn hàng, tích hợp cô lập Bulkhead, Ngắt mạch và Suy giảm duyên dáng.
    pub struct OrderCoordinatorService {
        user_service: Arc<dyn UserService>,
        clock: Arc<dyn Clock>,
        circuit_breaker: Mutex<CircuitBreaker>,
        bulkhead: BulkheadGate,
        profile_cache: RwLock<HashMap<u64, UserProfile>>,
        allow_stale_fallback: bool,
        telemetry: Mutex<CoordinatorTelemetry>,
    }

    impl OrderCoordinatorService {
        /// Khởi tạo bộ điều phối với đầy đủ cấu hình đồng hồ, ngắt mạch, vách ngăn và cache dự phòng.
        pub fn new(
            user_service: Arc<dyn UserService>,
            clock: Arc<dyn Clock>,
            breaker_config: CircuitBreakerConfig,
            max_inflight: usize,
            allow_stale_fallback: bool,
        ) -> Result<Self, ServiceError> {
            let bulkhead = BulkheadGate::new(max_inflight)?;
            Ok(Self {
                user_service,
                clock,
                circuit_breaker: Mutex::new(CircuitBreaker::new(breaker_config)),
                bulkhead,
                profile_cache: RwLock::new(HashMap::new()),
                allow_stale_fallback,
                telemetry: Mutex::new(CoordinatorTelemetry::default()),
            })
        }

        /// Khởi tạo nhanh với cấu hình mặc định an toàn cho sản xuất.
        pub fn with_defaults(user_service: Arc<dyn UserService>) -> Self {
            let config = CircuitBreakerConfig::new(3, 200, 1).expect("cấu hình mặc định hợp lệ");
            Self::new(
                user_service,
                Arc::new(MonotonicClock::new()),
                config,
                16,
                false,
            )
            .expect("thông số mặc định hợp lệ")
        }

        /// Trạng thái hiện tại của bộ ngắt mạch.
        pub fn breaker_state(&self) -> CircuitState {
            self.circuit_breaker
                .lock()
                .expect("mutex không bị poisoned")
                .state()
        }

        /// Ảnh chụp chỉ số vận hành của bộ ngắt mạch.
        pub fn breaker_metrics(&self) -> BreakerMetrics {
            self.circuit_breaker
                .lock()
                .expect("mutex không bị poisoned")
                .metrics()
        }

        /// Số cuộc gọi đang nằm bên trong vách ngăn Bulkhead tại thời điểm truy vấn.
        pub fn bulkhead_in_flight(&self) -> usize {
            self.bulkhead.in_flight()
        }

        /// Lấy ảnh chụp thống kê điều phối đơn hàng.
        pub fn telemetry(&self) -> CoordinatorTelemetry {
            *self.telemetry.lock().expect("mutex không bị poisoned")
        }

        /// Tạo đơn hàng mới qua các tầng bảo vệ: kiểm tra đầu vào -> Bulkhead -> Circuit Breaker -> RPC.
        pub fn create_order(
            &self,
            order_id: u64,
            user_id: u64,
            item_name: &str,
            price_cents: u64,
        ) -> Result<OrderRecord, ServiceError> {
            if item_name.trim().is_empty() || price_cents == 0 {
                self.telemetry
                    .lock()
                    .expect("mutex không bị poisoned")
                    .business_rejected += 1;
                return Err(ServiceError::ValidationFailed(
                    "tên sản phẩm không được rỗng và giá phải lớn hơn 0",
                ));
            }

            // 1. Giành slot trên vách ngăn Bulkhead; RAII GateGuard tự trả slot khi thoát hàm.
            let Some(_gate_guard) = self.bulkhead.try_enter() else {
                self.telemetry
                    .lock()
                    .expect("mutex không bị poisoned")
                    .bulkhead_rejected += 1;
                return Err(ServiceError::BulkheadFull);
            };

            // 2. Kiểm tra Circuit Breaker dưới khóa cực ngắn và NHẢ KHÓA trước khi gọi dịch vụ!
            let allowed = {
                let now_ms = self.clock.now_ms();
                let mut breaker = self
                    .circuit_breaker
                    .lock()
                    .expect("mutex không bị poisoned");
                breaker.allow_request(now_ms)
            };

            if !allowed {
                if self.allow_stale_fallback
                    && let Some(cached) = self
                        .profile_cache
                        .read()
                        .expect("r/w lock không bị poisoned")
                        .get(&user_id)
                        .cloned()
                {
                    let mut stats = self.telemetry.lock().expect("mutex không bị poisoned");
                    stats.circuit_open_rejected += 1;
                    stats.succeeded_stale_fallback += 1;
                    return Ok(OrderRecord {
                        order_id,
                        user_id: cached.user_id,
                        item_name: item_name.to_string(),
                        price_cents,
                        user_source: DataFreshness::StaleFallbackCache,
                    });
                }
                self.telemetry
                    .lock()
                    .expect("mutex không bị poisoned")
                    .circuit_open_rejected += 1;
                return Err(ServiceError::CircuitOpen);
            }

            // 3. Gọi sang dịch vụ người dùng (hoàn toàn KHÔNG giữ Mutex của Circuit Breaker).
            let call_result = self.user_service.get_user(user_id);

            // 4. Khóa lại trong tích tắc để cập nhật máy trạng thái & bộ đệm.
            match call_result {
                Ok(user) => {
                    {
                        self.circuit_breaker
                            .lock()
                            .expect("mutex không bị poisoned")
                            .record_success();
                    }
                    self.profile_cache
                        .write()
                        .expect("r/w lock không bị poisoned")
                        .insert(user.user_id, user.clone());
                    self.telemetry
                        .lock()
                        .expect("mutex không bị poisoned")
                        .succeeded_live += 1;
                    Ok(OrderRecord {
                        order_id,
                        user_id: user.user_id,
                        item_name: item_name.to_string(),
                        price_cents,
                        user_source: DataFreshness::AuthoritativeLive,
                    })
                }
                Err(err) if !err.is_infrastructure_failure() => {
                    self.circuit_breaker
                        .lock()
                        .expect("mutex không bị poisoned")
                        .record_success();
                    self.telemetry
                        .lock()
                        .expect("mutex không bị poisoned")
                        .business_rejected += 1;
                    Err(err)
                }
                Err(err) => {
                    let now_ms = self.clock.now_ms();
                    self.circuit_breaker
                        .lock()
                        .expect("mutex không bị poisoned")
                        .record_failure(now_ms);
                    self.telemetry
                        .lock()
                        .expect("mutex không bị poisoned")
                        .infra_failures += 1;
                    Err(err)
                }
            }
        }
    }
}

pub use architecture_model::{
    ArchitectureDecision, ArchitectureError, ArchitectureMode, BoundedContextSpec, ClusterNodeSpec,
    ClusterSizingReport, LatencyBudget, RuntimeProfile, ServiceHopSpec, WireCodec,
    tail_amplification_probability,
};
pub use coordinator::{CoordinatorTelemetry, OrderCoordinatorService};
pub use domain_contracts::{
    AccountTier, DataFreshness, InMemoryUserService, OrderRecord, RemoteRpcUserProxy, ServiceError,
    UserProfile, UserService,
};
pub use resilience::{
    BreakerMetrics, BulkheadGate, CircuitBreaker, CircuitBreakerConfig, CircuitState, Clock,
    GateGuard, MonotonicClock, VirtualClock,
};

use std::sync::Arc;

/// Chạy kịch bản mô phỏng toàn diện các nguyên lý Chương 48 (tất định 100%, không ngủ luồng).
pub fn run_demo() -> Result<(), Box<dyn std::error::Error>> {
    println!("==================================================================");
    println!("   CHƯƠNG 48: MONOLITH VS MICROSERVICES HIỆU NĂNG CAO BẰNG RUST   ");
    println!("==================================================================");

    // 1. Thẩm định ranh giới bối cảnh (Bounded Context)
    let startup = BoundedContextSpec {
        team_count: 1,
        daily_active_users: 500,
        shared_db_tables: 3,
        independent_scale_factor: 1,
        sync_hop_fanout: 2,
    };
    let enterprise = BoundedContextSpec {
        team_count: 8,
        daily_active_users: 2_500_000,
        shared_db_tables: 0,
        independent_scale_factor: 10,
        sync_hop_fanout: 3,
    };
    println!(
        "\n[1] Thẩm định kiến trúc:\n    - Startup: {:?} ({})\n    - Doanh nghiệp lớn: {:?} ({})",
        startup.recommend_architecture().recommended,
        startup.recommend_architecture().rationale,
        enterprise.recommend_architecture().recommended,
        enterprise.recommend_architecture().rationale
    );

    // 2. Ngân sách độ trễ & Khuếch đại độ trễ đuôi
    let mut mono_budget = LatencyBudget::new(10_000_000)?; // SLA 10 ms
    let mut micro_json_budget = LatencyBudget::new(10_000_000)?;
    for idx in 1..=6 {
        let mono_hop = ServiceHopSpec::new(
            format!("step_{idx}"),
            80_000,
            512,
            WireCodec::InMemoryZeroCopy,
            0,
        );
        mono_budget.consume_hop(&mono_hop)?;
    }
    for idx in 1..=6 {
        let rpc_hop = ServiceHopSpec::new(
            format!("rpc_{idx}"),
            80_000,
            512,
            WireCodec::JsonText,
            1_800_000,
        );
        if let Err(err) = micro_json_budget.consume_hop(&rpc_hop) {
            println!("    [!] Microservice JSON đứt SLA tại: {err}");
            break;
        }
    }
    println!(
        "\n[2] Ngân sách 10ms qua 6 bước:\n    - Modular Monolith: tiêu thụ {} ns, wire={} B, còn {} ns (hợp lệ {} chặng)\n    - Microservice JSON: dừng ở chặng thứ {}, wire={} B, xác suất chậm đuôi 6 chặng (p=0.01) = {:.2}%",
        mono_budget.consumed_ns(),
        mono_budget.total_wire_bytes(),
        mono_budget.remaining_ns(),
        mono_budget.hops_executed().len(),
        micro_json_budget.hops_executed().len(),
        micro_json_budget.total_wire_bytes(),
        tail_amplification_probability(0.01, 6) * 100.0
    );

    // 3. Kinh tế học đám mây (Pod density & RAM)
    let node = ClusterNodeSpec {
        node_ram_mib: 16_384,
        system_reserve_mib: 1_024,
        per_pod_overhead_mib: 16,
        target_rps: 24_000,
    };
    let rust_report = node.plan_cluster(&RuntimeProfile::rust_native())?;
    let jvm_report = node.plan_cluster(&RuntimeProfile::jvm_spring())?;
    let node_report = node.plan_cluster(&RuntimeProfile::nodejs_express())?;
    println!(
        "\n[3] Kinh tế học Đám mây cho 24.000 RPS:\n    - {}: {} pods ({} nodes), tổng RAM={} MiB, p99={} ms\n    - {}: {} pods ({} nodes), tổng RAM={} MiB, p99={} ms\n    - {}: {} pods ({} nodes), tổng RAM={} MiB, p99={} ms",
        rust_report.runtime_name,
        rust_report.pods_needed,
        rust_report.nodes_needed,
        rust_report.total_ram_mib,
        rust_report.effective_p99_ms,
        jvm_report.runtime_name,
        jvm_report.pods_needed,
        jvm_report.nodes_needed,
        jvm_report.total_ram_mib,
        jvm_report.effective_p99_ms,
        node_report.runtime_name,
        node_report.pods_needed,
        node_report.nodes_needed,
        node_report.total_ram_mib,
        node_report.effective_p99_ms
    );

    // 4. Đa hình Trait & Phòng vệ Ngắt mạch + Bulkhead bằng VirtualClock tất định
    let clock = Arc::new(VirtualClock::new(1_000));
    let backend = Arc::new(InMemoryUserService::new());
    backend.register_user(UserProfile {
        user_id: 3,
        username: "le_van_c".to_string(),
        email: "c@masterclass.vn".to_string(),
        tier: AccountTier::Standard,
    });
    let rpc_proxy = Arc::new(RemoteRpcUserProxy::new(
        backend.clone(),
        WireCodec::ProtobufBinary,
        400_000,
        2_000_000,
        256,
    )?);

    let cfg = CircuitBreakerConfig::new(3, 200, 1)?;
    let coordinator = OrderCoordinatorService::new(rpc_proxy.clone(), clock.clone(), cfg, 4, true)?;

    let ok_order = coordinator.create_order(101, 1, "Sách Rust Phân Tán", 450_000)?;
    assert_eq!(ok_order.user_source, DataFreshness::AuthoritativeLive);

    // Lỗi nghiệp vụ NotFound không kích hoạt ngắt mạch
    assert_eq!(
        coordinator.create_order(102, 999, "Vật phẩm", 10_000),
        Err(ServiceError::NotFound)
    );
    assert_eq!(coordinator.breaker_state(), CircuitState::Closed);

    // Dịch vụ đích sập -> 3 lỗi hạ tầng liên tiếp kích hoạt ngắt mạch Open
    backend.set_down(true);
    for id in 103..=105 {
        let _ = coordinator.create_order(id, 3, "Vật phẩm", 10_000);
    }
    assert_eq!(coordinator.breaker_state(), CircuitState::Open);

    // Khi mạch đang Open: user 1 đã nằm trong fallback cache được phục vụ StaleFallbackCache,
    // và không hề có cuộc gọi RPC nào đi tới backend!
    let calls_before = backend.call_count();
    let degraded = coordinator.create_order(106, 1, "Sách Rust", 450_000)?;
    assert_eq!(degraded.user_source, DataFreshness::StaleFallbackCache);
    assert_eq!(backend.call_count(), calls_before);

    // Tua VirtualClock hết thời gian hồi sức 200ms -> HalfOpen -> thăm dò thành công -> Closed
    backend.set_down(false);
    clock.advance(200);
    let recovered = coordinator.create_order(107, 1, "Sách Rust Bản 2", 500_000)?;
    assert_eq!(recovered.user_source, DataFreshness::AuthoritativeLive);
    assert_eq!(coordinator.breaker_state(), CircuitState::Closed);

    // Vách ngăn Bulkhead bảo đảm RAII tự trả slot
    let gate = BulkheadGate::new(2)?;
    let _g1 = gate.try_enter();
    let _g2 = gate.try_enter();
    assert!(gate.try_enter().is_none());
    assert_eq!(gate.in_flight(), gate.max_inflight());
    drop(_g1);
    assert_eq!(gate.available_slots(), 1);

    println!(
        "\n[4] Thống kê điều phối & Bulkhead:\n    - Wire RPC gần nhất: {} B | In-flight sau đóng: {} | Telemetry: {:?}\n    - Breaker metrics: {:?}",
        rpc_proxy.last_wire_bytes(),
        coordinator.bulkhead_in_flight(),
        coordinator.telemetry(),
        coordinator.breaker_metrics()
    );

    // Kiểm tra MonotonicClock & with_defaults hoạt động sạch
    let mono_clock = MonotonicClock::default();
    let _now = mono_clock.now_ms();
    let quick_orders = OrderCoordinatorService::with_defaults(backend);
    assert!(quick_orders.create_order(200, 1, "Quick", 100).is_ok());

    println!("\n==================================================================");
    println!("   XÁC NHẬN TẤT ĐỊNH: ĐA HÌNH TRAIT, NGẮT MẠCH & BULKHEAD AN TOÀN ");
    println!("==================================================================");
    Ok(())
}

fn main() {
    if let Err(err) = run_demo() {
        eprintln!("Lỗi thực thi chương trình Chương 48: {err}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_codec_models_zero_copy_vs_protobuf_vs_json() {
        let payload = 500;
        assert_eq!(WireCodec::InMemoryZeroCopy.wire_bytes(payload), 0);
        assert_eq!(WireCodec::InMemoryZeroCopy.encode_decode_ns(payload), 0);
        assert!(
            WireCodec::ProtobufBinary.wire_bytes(payload) < WireCodec::JsonText.wire_bytes(payload)
        );
        assert!(
            WireCodec::ProtobufBinary.encode_decode_ns(payload)
                < WireCodec::JsonText.encode_decode_ns(payload)
        );
    }

    #[test]
    fn latency_budget_rejects_zero_and_prevents_partial_mutation_on_overflow() {
        assert_eq!(
            LatencyBudget::new(0),
            Err(ArchitectureError::InvalidLatencyBudget)
        );
        let mut budget = LatencyBudget::new(1_000_000).unwrap();
        let hop1 = ServiceHopSpec::new("auth", 300_000, 100, WireCodec::ProtobufBinary, 200_000);
        let rem = budget.consume_hop(&hop1).unwrap();
        assert!(rem < 1_000_000);

        let before_consumed = budget.consumed_ns();
        let before_hops = budget.hops_executed().len();
        let giant_hop = ServiceHopSpec::new("report", 2_000_000, 100, WireCodec::JsonText, 500_000);
        let err = budget.consume_hop(&giant_hop).unwrap_err();
        assert!(matches!(
            err,
            ArchitectureError::LatencyBudgetExceeded { .. }
        ));
        assert_eq!(budget.consumed_ns(), before_consumed);
        assert_eq!(budget.hops_executed().len(), before_hops);
    }

    #[test]
    fn tail_amplification_grows_with_fanout() {
        assert_eq!(tail_amplification_probability(0.01, 0), 0.0);
        assert_eq!(tail_amplification_probability(0.0, 10), 0.0);
        assert_eq!(tail_amplification_probability(1.0, 5), 1.0);
        let p10 = tail_amplification_probability(0.01, 10);
        let p50 = tail_amplification_probability(0.01, 50);
        assert!((p10 - 0.0956).abs() < 0.001);
        assert!(p50 > p10 && p50 > 0.39);
    }

    #[test]
    fn cluster_sizing_proves_rust_pod_density_advantage() {
        let spec = ClusterNodeSpec {
            node_ram_mib: 16_384,
            system_reserve_mib: 1_024,
            per_pod_overhead_mib: 16,
            target_rps: 24_000,
        };
        let rust = spec.plan_cluster(&RuntimeProfile::rust_native()).unwrap();
        let jvm = spec.plan_cluster(&RuntimeProfile::jvm_spring()).unwrap();
        assert!(rust.pods_per_node > jvm.pods_per_node * 10);
        assert!(rust.total_ram_mib < jvm.total_ram_mib);
        assert_eq!(rust.effective_p99_ms, 2);
        assert!(jvm.effective_p99_ms > rust.effective_p99_ms);
    }

    #[test]
    fn cluster_sizing_rejects_invalid_capacity_specs() {
        let bad_node = ClusterNodeSpec {
            node_ram_mib: 1_024,
            system_reserve_mib: 1_024,
            per_pod_overhead_mib: 16,
            target_rps: 1_000,
        };
        assert!(matches!(
            bad_node.plan_cluster(&RuntimeProfile::rust_native()),
            Err(ArchitectureError::InvalidCapacitySpec(_))
        ));

        let tiny_node = ClusterNodeSpec {
            node_ram_mib: 512,
            system_reserve_mib: 256,
            per_pod_overhead_mib: 16,
            target_rps: 1_000,
        };
        assert!(matches!(
            tiny_node.plan_cluster(&RuntimeProfile::jvm_spring()),
            Err(ArchitectureError::InvalidCapacitySpec(_))
        ));
    }

    #[test]
    fn bounded_context_spec_enforces_monolith_first_and_detects_shared_tables() {
        let startup = BoundedContextSpec {
            team_count: 1,
            daily_active_users: 500,
            shared_db_tables: 0,
            independent_scale_factor: 1,
            sync_hop_fanout: 2,
        };
        assert_eq!(
            startup.recommend_architecture().recommended,
            ArchitectureMode::ModularMonolith
        );

        let coupled = BoundedContextSpec {
            team_count: 8,
            daily_active_users: 500_000,
            shared_db_tables: 2,
            independent_scale_factor: 10,
            sync_hop_fanout: 3,
        };
        assert_eq!(
            coupled.recommend_architecture().recommended,
            ArchitectureMode::ModularMonolith
        );

        let clean_scale = BoundedContextSpec {
            team_count: 6,
            daily_active_users: 500_000,
            shared_db_tables: 0,
            independent_scale_factor: 8,
            sync_hop_fanout: 3,
        };
        assert_eq!(
            clean_scale.recommend_architecture().recommended,
            ArchitectureMode::Microservices
        );
    }

    #[test]
    fn circuit_breaker_config_rejects_zero_thresholds() {
        assert!(matches!(
            CircuitBreakerConfig::new(0, 100, 1),
            Err(ServiceError::InvalidConfig(_))
        ));
        assert!(matches!(
            CircuitBreakerConfig::new(3, 100, 0),
            Err(ServiceError::InvalidConfig(_))
        ));
    }

    #[test]
    fn circuit_breaker_transitions_closed_open_half_open_closed_with_virtual_clock() {
        let clock = VirtualClock::new(1_000);
        let cfg = CircuitBreakerConfig::new(2, 500, 1).unwrap();
        let mut cb = CircuitBreaker::new(cfg);

        assert_eq!(cb.state(), CircuitState::Closed);
        assert!(cb.allow_request(clock.now_ms()));
        cb.record_failure(clock.now_ms());
        assert_eq!(cb.state(), CircuitState::Closed);

        assert!(cb.allow_request(clock.now_ms()));
        cb.record_failure(clock.now_ms());
        assert_eq!(cb.state(), CircuitState::Open);
        assert_eq!(cb.metrics().trips, 1);

        // Trước khi hết cooldown 500ms -> từ chối
        clock.advance(499);
        assert!(!cb.allow_request(clock.now_ms()));
        assert_eq!(cb.state(), CircuitState::Open);

        // Đúng 500ms -> chuyển HalfOpen cho đúng 1 probe
        clock.advance(1);
        assert!(cb.allow_request(clock.now_ms()));
        assert_eq!(cb.state(), CircuitState::HalfOpen);
        assert!(!cb.allow_request(clock.now_ms()));

        // Probe thành công -> quay lại Closed
        cb.record_success();
        assert_eq!(cb.state(), CircuitState::Closed);
        assert_eq!(cb.metrics().consecutive_failures, 0);
    }

    #[test]
    fn half_open_failed_probe_reopens_immediately_and_resets_cooldown() {
        let clock = VirtualClock::new(0);
        let cfg = CircuitBreakerConfig::new(3, 100, 1).unwrap();
        let mut cb = CircuitBreaker::new(cfg);

        for _ in 0..3 {
            assert!(cb.allow_request(clock.now_ms()));
            cb.record_failure(clock.now_ms());
        }
        assert_eq!(cb.state(), CircuitState::Open);

        clock.advance(100);
        assert!(cb.allow_request(clock.now_ms()));
        assert_eq!(cb.state(), CircuitState::HalfOpen);

        // Thăm dò thất bại -> mở lại mạch ngay ở mốc t=100, cần đủ cooldown mới
        cb.record_failure(clock.now_ms());
        assert_eq!(cb.state(), CircuitState::Open);

        clock.advance(99);
        assert!(!cb.allow_request(clock.now_ms()));
        clock.advance(1);
        assert!(cb.allow_request(clock.now_ms()));
    }

    #[test]
    fn bulkhead_gate_enforces_limit_and_releases_via_raii_drop() {
        assert!(matches!(
            BulkheadGate::new(0),
            Err(ServiceError::InvalidConfig(_))
        ));
        let gate = BulkheadGate::new(3).unwrap();
        let g1 = gate.try_enter().unwrap();
        let g2 = gate.try_enter().unwrap();
        let g3 = gate.try_enter().unwrap();
        assert_eq!(gate.in_flight(), 3);
        assert_eq!(gate.available_slots(), 0);
        assert!(gate.try_enter().is_none());

        drop(g2);
        assert_eq!(gate.available_slots(), 1);
        let g4 = gate.try_enter();
        assert!(g4.is_some());
        drop((g1, g3, g4));
        assert_eq!(gate.in_flight(), 0);
        assert_eq!(gate.available_slots(), 3);
    }

    #[test]
    fn bulkhead_gate_releases_slot_even_on_early_error_return() {
        let gate = BulkheadGate::new(1).unwrap();
        fn failing_step(gate: &BulkheadGate) -> Result<(), &'static str> {
            let _guard = gate.try_enter().ok_or("full")?;
            Err("simulated early error")
        }
        assert_eq!(failing_step(&gate), Err("simulated early error"));
        assert_eq!(gate.available_slots(), 1);
        assert!(gate.try_enter().is_some());
    }

    #[test]
    fn not_found_and_validation_errors_do_not_trip_circuit_breaker() {
        let clock = Arc::new(VirtualClock::new(10));
        let svc = Arc::new(InMemoryUserService::new());
        let cfg = CircuitBreakerConfig::new(2, 100, 1).unwrap();
        let orders = OrderCoordinatorService::new(svc.clone(), clock, cfg, 8, false).unwrap();

        for i in 0..10 {
            assert_eq!(
                orders.create_order(i, 999, "Item", 100),
                Err(ServiceError::NotFound)
            );
            assert!(matches!(
                orders.create_order(100 + i, 1, "  ", 100),
                Err(ServiceError::ValidationFailed(_))
            ));
            assert!(matches!(
                orders.create_order(200 + i, 1, "Book", 0),
                Err(ServiceError::ValidationFailed(_))
            ));
        }

        assert_eq!(orders.breaker_state(), CircuitState::Closed);
        assert_eq!(orders.telemetry().infra_failures, 0);
        assert_eq!(orders.telemetry().business_rejected, 30);
        assert!(orders.create_order(999, 1, "Valid", 500).is_ok());
    }

    #[test]
    fn validation_failure_does_not_hit_backend_service() {
        let svc = Arc::new(InMemoryUserService::new());
        let orders = OrderCoordinatorService::with_defaults(svc.clone());
        let before = svc.call_count();
        assert!(matches!(
            orders.create_order(1, 1, "", 100),
            Err(ServiceError::ValidationFailed(_))
        ));
        assert_eq!(svc.call_count(), before);
    }

    #[test]
    fn circuit_open_blocks_backend_calls_completely() {
        let clock = Arc::new(VirtualClock::new(0));
        let svc = Arc::new(InMemoryUserService::new());
        let cfg = CircuitBreakerConfig::new(2, 500, 1).unwrap();
        let orders = OrderCoordinatorService::new(svc.clone(), clock, cfg, 8, false).unwrap();

        svc.set_down(true);
        assert_eq!(
            orders.create_order(1, 1, "A", 10),
            Err(ServiceError::Unavailable)
        );
        assert_eq!(
            orders.create_order(2, 1, "B", 10),
            Err(ServiceError::Unavailable)
        );
        assert_eq!(orders.breaker_state(), CircuitState::Open);

        svc.set_down(false); // Ngay cả khi backend hồi phục, mạch Open vẫn chặn không gọi sang
        let calls_when_opened = svc.call_count();
        for i in 3..8 {
            assert_eq!(
                orders.create_order(i, 1, "C", 10),
                Err(ServiceError::CircuitOpen)
            );
        }
        assert_eq!(svc.call_count(), calls_when_opened);
        assert_eq!(orders.telemetry().circuit_open_rejected, 5);
    }

    #[test]
    fn stale_fallback_serves_cached_user_only_when_circuit_open_and_enabled() {
        let clock = Arc::new(VirtualClock::new(0));
        let svc = Arc::new(InMemoryUserService::new());
        let cfg = CircuitBreakerConfig::new(1, 500, 1).unwrap();
        let orders = OrderCoordinatorService::new(svc.clone(), clock, cfg, 8, true).unwrap();

        // Nạp user 1 vào cache qua một lần gọi live thành công
        let live = orders.create_order(1, 1, "Rust Book", 100).unwrap();
        assert_eq!(live.user_source, DataFreshness::AuthoritativeLive);

        // Ngắt mạch do user 2 gặp Unavailable
        svc.set_down(true);
        assert_eq!(
            orders.create_order(2, 2, "Rust Book", 100),
            Err(ServiceError::Unavailable)
        );
        assert_eq!(orders.breaker_state(), CircuitState::Open);

        // User 1 có trong cache -> phục vụ với nhãn StaleFallbackCache
        let fallback = orders.create_order(3, 1, "Rust Book", 100).unwrap();
        assert_eq!(fallback.user_source, DataFreshness::StaleFallbackCache);
        // User 2 chưa từng cache thành công -> vẫn trả CircuitOpen
        assert_eq!(
            orders.create_order(4, 2, "Rust Book", 100),
            Err(ServiceError::CircuitOpen)
        );
    }

    #[test]
    fn remote_rpc_proxy_swaps_transparently_and_enforces_timeout() {
        let clock = Arc::new(VirtualClock::new(0));
        let in_mem = Arc::new(InMemoryUserService::new());

        // Proxy có RTT 3ms > timeout 2ms -> kích hoạt Timeout và ngắt mạch
        let slow_rpc = Arc::new(
            RemoteRpcUserProxy::new(
                in_mem.clone(),
                WireCodec::JsonText,
                3_000_000,
                2_000_000,
                128,
            )
            .unwrap(),
        );
        let cfg = CircuitBreakerConfig::new(2, 100, 1).unwrap();
        let orders = OrderCoordinatorService::new(slow_rpc.clone(), clock, cfg, 4, false).unwrap();

        let err = orders.create_order(1, 1, "Book", 500).unwrap_err();
        assert!(matches!(err, ServiceError::Timeout { .. }));
        assert!(err.is_infrastructure_failure());
        assert_eq!(
            slow_rpc.last_wire_bytes(),
            WireCodec::JsonText.wire_bytes(128)
        );
        // Lỗi timeout chặn trước khi gửi sang backend
        assert_eq!(in_mem.call_count(), 0);
        // Lần thứ 2 mở mạch
        assert!(matches!(
            orders.create_order(2, 1, "Book", 500),
            Err(ServiceError::Timeout { .. })
        ));
        assert_eq!(orders.breaker_state(), CircuitState::Open);
    }

    #[test]
    fn remote_rpc_proxy_rejects_zero_timeout() {
        let in_mem = Arc::new(InMemoryUserService::new());
        assert!(matches!(
            RemoteRpcUserProxy::new(in_mem, WireCodec::ProtobufBinary, 100, 0, 64),
            Err(ServiceError::InvalidConfig(_))
        ));
    }

    #[test]
    fn coordinator_rejects_when_bulkhead_is_saturated_by_slow_inflight_call() {
        struct NestedCallService {
            coordinator: std::sync::OnceLock<Arc<OrderCoordinatorService>>,
            nested_result: std::sync::Mutex<Option<Result<OrderRecord, ServiceError>>>,
        }

        impl UserService for NestedCallService {
            fn get_user(&self, user_id: u64) -> Result<UserProfile, ServiceError> {
                if let Some(coord) = self.coordinator.get() {
                    let res = coord.create_order(999, user_id, "Nested", 50);
                    *self.nested_result.lock().unwrap() = Some(res);
                }
                Ok(UserProfile {
                    user_id,
                    username: "nested_ok".to_string(),
                    email: "n@masterclass.vn".to_string(),
                    tier: AccountTier::Standard,
                })
            }
        }

        let svc = Arc::new(NestedCallService {
            coordinator: std::sync::OnceLock::new(),
            nested_result: std::sync::Mutex::new(None),
        });
        let cfg = CircuitBreakerConfig::new(3, 100, 1).unwrap();
        let clock = Arc::new(VirtualClock::new(0));
        // Giới hạn đúng 1 cuộc gọi đồng thời: cuộc gọi lồng nhau khi cuộc gọi ngoài đang chạy phải bị chặn!
        let coord =
            Arc::new(OrderCoordinatorService::new(svc.clone(), clock, cfg, 1, false).unwrap());
        svc.coordinator.set(coord.clone()).ok();

        let outer = coord.create_order(1, 1, "Outer", 100);
        assert!(outer.is_ok());
        assert_eq!(
            svc.nested_result.lock().unwrap().take(),
            Some(Err(ServiceError::BulkheadFull))
        );
        assert_eq!(coord.telemetry().bulkhead_rejected, 1);
        assert_eq!(coord.bulkhead_in_flight(), 0);
    }

    #[test]
    fn coordinator_does_not_hold_breaker_mutex_during_service_call() {
        // Nếu create_order giữ Mutex của CircuitBreaker trong lúc gọi user_service.get_user(),
        // việc đọc breaker_state() từ bên trong get_user() sẽ gây deadlock ngay lập tức!
        struct LockInspectingService {
            coordinator: std::sync::OnceLock<Arc<OrderCoordinatorService>>,
            observed_state: std::sync::Mutex<Option<CircuitState>>,
        }

        impl UserService for LockInspectingService {
            fn get_user(&self, user_id: u64) -> Result<UserProfile, ServiceError> {
                let state = self
                    .coordinator
                    .get()
                    .expect("coordinator phải được gắn")
                    .breaker_state();
                *self.observed_state.lock().unwrap() = Some(state);
                Ok(UserProfile {
                    user_id,
                    username: "lock_free_ok".to_string(),
                    email: "lf@masterclass.vn".to_string(),
                    tier: AccountTier::Premium,
                })
            }
        }

        let svc = Arc::new(LockInspectingService {
            coordinator: std::sync::OnceLock::new(),
            observed_state: std::sync::Mutex::new(None),
        });
        let coord = Arc::new(OrderCoordinatorService::with_defaults(svc.clone()));
        svc.coordinator.set(coord.clone()).ok();

        let res = coord.create_order(1, 42, "LockCheck", 100);
        assert!(res.is_ok());
        assert_eq!(
            *svc.observed_state.lock().unwrap(),
            Some(CircuitState::Closed)
        );
    }

    #[test]
    fn multi_failure_resets_after_single_success_in_closed_state() {
        let clock = Arc::new(VirtualClock::new(0));
        let svc = Arc::new(InMemoryUserService::new());
        let cfg = CircuitBreakerConfig::new(3, 100, 1).unwrap();
        let orders = OrderCoordinatorService::new(svc.clone(), clock, cfg, 4, false).unwrap();

        svc.set_down(true);
        assert_eq!(
            orders.create_order(1, 1, "A", 10),
            Err(ServiceError::Unavailable)
        );
        assert_eq!(
            orders.create_order(2, 1, "B", 10),
            Err(ServiceError::Unavailable)
        );
        assert_eq!(orders.breaker_metrics().consecutive_failures, 2);

        // Một lần thành công phải đưa bộ đếm lỗi liên tiếp về 0
        svc.set_down(false);
        assert!(orders.create_order(3, 1, "C", 10).is_ok());
        assert_eq!(orders.breaker_metrics().consecutive_failures, 0);

        // Do đó cần đủ 3 lỗi mới nữa mới mở mạch
        svc.set_down(true);
        assert_eq!(
            orders.create_order(4, 1, "D", 10),
            Err(ServiceError::Unavailable)
        );
        assert_eq!(
            orders.create_order(5, 1, "E", 10),
            Err(ServiceError::Unavailable)
        );
        assert_eq!(orders.breaker_state(), CircuitState::Closed);
        assert_eq!(
            orders.create_order(6, 1, "F", 10),
            Err(ServiceError::Unavailable)
        );
        assert_eq!(orders.breaker_state(), CircuitState::Open);
    }

    #[test]
    fn service_error_display_and_infrastructure_classification() {
        assert!(!ServiceError::NotFound.is_infrastructure_failure());
        assert!(!ServiceError::ValidationFailed("bad").is_infrastructure_failure());
        assert!(!ServiceError::CircuitOpen.is_infrastructure_failure());
        assert!(!ServiceError::BulkheadFull.is_infrastructure_failure());
        assert!(ServiceError::Unavailable.is_infrastructure_failure());
        assert!(
            ServiceError::Timeout {
                elapsed_ns: 10,
                budget_ns: 5
            }
            .is_infrastructure_failure()
        );
        assert!(ServiceError::CircuitOpen.to_string().contains("OPEN"));
    }

    #[cfg(all(test, unix))]
    #[test]
    fn unix_concurrent_bulkhead_caps_inflight_threads_without_deadlock() {
        use std::sync::atomic::{AtomicUsize, Ordering};

        let gate = Arc::new(BulkheadGate::new(2).unwrap());
        let active = Arc::new(AtomicUsize::new(0));
        let max_seen = Arc::new(AtomicUsize::new(0));
        let admitted = Arc::new(AtomicUsize::new(0));

        std::thread::scope(|s| {
            for _ in 0..8 {
                let gate = Arc::clone(&gate);
                let active = Arc::clone(&active);
                let max_seen = Arc::clone(&max_seen);
                let admitted = Arc::clone(&admitted);
                s.spawn(move || {
                    for _ in 0..25 {
                        if let Some(_guard) = gate.try_enter() {
                            admitted.fetch_add(1, Ordering::SeqCst);
                            let now = active.fetch_add(1, Ordering::SeqCst) + 1;
                            max_seen.fetch_max(now, Ordering::SeqCst);
                            std::thread::yield_now();
                            active.fetch_sub(1, Ordering::SeqCst);
                        }
                    }
                });
            }
        });

        assert!(admitted.load(Ordering::SeqCst) > 0);
        assert!(max_seen.load(Ordering::SeqCst) <= 2);
        assert_eq!(gate.in_flight(), 0);
        assert_eq!(gate.available_slots(), 2);
    }

    #[test]
    fn half_open_max_probes_allows_configured_concurrency_and_blocks_extra() {
        let clock = VirtualClock::new(0);
        let cfg = CircuitBreakerConfig::new(1, 50, 2).unwrap();
        let mut cb = CircuitBreaker::new(cfg);

        assert!(cb.allow_request(clock.now_ms()));
        cb.record_failure(clock.now_ms());
        assert_eq!(cb.state(), CircuitState::Open);

        clock.advance(50);
        assert!(cb.allow_request(clock.now_ms())); // probe #1
        assert_eq!(cb.state(), CircuitState::HalfOpen);
        assert!(cb.allow_request(clock.now_ms())); // probe #2
        assert!(!cb.allow_request(clock.now_ms())); // probe #3 bị chặn

        cb.record_success();
        assert_eq!(cb.state(), CircuitState::Closed);
    }

    #[test]
    fn end_to_end_demo_executes_deterministically() {
        assert!(run_demo().is_ok());
    }
}
