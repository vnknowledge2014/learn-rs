#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::error::Error;
use std::fmt;
use std::io::{self, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpStream};
use std::str::FromStr;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::{Duration, Instant};

/// Giới hạn tối đa số luồng quét đồng thời mặc định nhằm bảo vệ hạn mức File Descriptor (`ulimit -n`).
/// Trên macOS mặc định `ulimit -n` là 256, trên Linux thường là 1024.
pub const MAX_WORKERS_CAP: usize = 256;

/// Kích thước đọc tối đa cho banner (tính bằng byte) để ngăn tấn công tràn bộ nhớ từ tarpit server.
pub const MAX_BANNER_BYTES: usize = 256;

/// Các lỗi có thể xảy ra khi phân tích cấu hình hoặc thực thi quét cổng.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ScanError {
    InvalidIp { input: String },
    InvalidPortSpec { token: String },
    ZeroPortNotAllowed,
    ReversedPortRange { start: u16, end: u16 },
    EmptyPortList,
    ZeroTimeout,
    ZeroWorkers,
    ZeroRateLimit,
}

impl fmt::Display for ScanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidIp { input } => write!(f, "địa chỉ IP không hợp lệ: '{input}'"),
            Self::InvalidPortSpec { token } => {
                write!(f, "đặc tả cổng không hợp lệ: '{token}'")
            }
            Self::ZeroPortNotAllowed => {
                write!(
                    f,
                    "cổng 0 được hệ điều hành dành riêng, không hợp lệ để quét"
                )
            }
            Self::ReversedPortRange { start, end } => {
                write!(f, "dải cổng đảo ngược không hợp lệ: {start}-{end}")
            }
            Self::EmptyPortList => write!(f, "danh sách cổng cần quét không được rỗng"),
            Self::ZeroTimeout => write!(f, "thời gian chờ (timeout) phải lớn hơn 0 ms"),
            Self::ZeroWorkers => write!(f, "số luồng công nhân (worker_count) phải lớn hơn 0"),
            Self::ZeroRateLimit => write!(f, "tốc độ giới hạn (packets/sec) phải lớn hơn 0"),
        }
    }
}

impl Error for ScanError {}

/// Danh sách cổng đã được phân tích, kiểm chứng hợp lệ, loại bỏ trùng lặp và sắp xếp tăng dần.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortList {
    ports: Vec<u16>,
}

impl PortList {
    /// Phân tích chuỗi đặc tả cổng dạng `"22,80,443,8000-8010"`.
    pub fn parse(spec: &str) -> Result<Self, ScanError> {
        let trimmed = spec.trim();
        if trimmed.is_empty() {
            return Err(ScanError::EmptyPortList);
        }

        let mut unique = BTreeSet::new();
        for raw_token in trimmed.split(',') {
            let token = raw_token.trim();
            if token.is_empty() {
                return Err(ScanError::InvalidPortSpec {
                    token: raw_token.to_string(),
                });
            }

            if let Some((left, right)) = token.split_once('-') {
                let start = left
                    .trim()
                    .parse::<u16>()
                    .map_err(|_| ScanError::InvalidPortSpec {
                        token: token.to_string(),
                    })?;
                let end = right
                    .trim()
                    .parse::<u16>()
                    .map_err(|_| ScanError::InvalidPortSpec {
                        token: token.to_string(),
                    })?;
                if start == 0 || end == 0 {
                    return Err(ScanError::ZeroPortNotAllowed);
                }
                if start > end {
                    return Err(ScanError::ReversedPortRange { start, end });
                }
                for p in start..=end {
                    unique.insert(p);
                }
            } else {
                let port = token
                    .parse::<u16>()
                    .map_err(|_| ScanError::InvalidPortSpec {
                        token: token.to_string(),
                    })?;
                if port == 0 {
                    return Err(ScanError::ZeroPortNotAllowed);
                }
                unique.insert(port);
            }
        }

        if unique.is_empty() {
            return Err(ScanError::EmptyPortList);
        }

        Ok(Self {
            ports: unique.into_iter().collect(),
        })
    }

    /// Tạo danh sách cổng liên tục từ `start..=end` (không bao gồm cổng 0).
    pub fn from_range(start: u16, end: u16) -> Result<Self, ScanError> {
        if start == 0 || end == 0 {
            return Err(ScanError::ZeroPortNotAllowed);
        }
        if start > end {
            return Err(ScanError::ReversedPortRange { start, end });
        }
        Ok(Self {
            ports: (start..=end).collect(),
        })
    }

    /// Tạo danh sách cổng từ một lát cắt số hiệu cổng bất kỳ (loại bỏ trùng lặp).
    pub fn from_ports(ports: &[u16]) -> Result<Self, ScanError> {
        if ports.is_empty() {
            return Err(ScanError::EmptyPortList);
        }
        let mut unique = BTreeSet::new();
        for &p in ports {
            if p == 0 {
                return Err(ScanError::ZeroPortNotAllowed);
            }
            unique.insert(p);
        }
        Ok(Self {
            ports: unique.into_iter().collect(),
        })
    }

    /// Lát cắt các cổng đã sắp xếp tăng dần.
    pub fn as_slice(&self) -> &[u16] {
        &self.ports
    }

    /// Tổng số cổng duy nhất trong danh sách.
    pub fn len(&self) -> usize {
        self.ports.len()
    }

    /// Kiểm tra danh sách có rỗng hay không.
    pub fn is_empty(&self) -> bool {
        self.ports.is_empty()
    }
}

/// Bộ sinh số giả ngẫu nhiên SplitMix64 tất định 100%, không cần phụ thuộc ngoài.
#[derive(Debug, Clone)]
pub struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    /// Khởi tạo bộ sinh từ hạt giống `seed`.
    pub const fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    /// Sinh giá trị 64-bit kế tiếp.
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
}

/// Thứ tự phát gói dò cổng trên dây mạng.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanOrder {
    /// Quét tuần tự theo thứ tự tăng dần.
    Sequential,
    /// Xáo trộn tất định Fisher–Yates theo `seed` để tránh kích hoạt luật phát hiện quét tuần tự trên IDS.
    Shuffled { seed: u64 },
}

/// Sắp xếp hoặc xáo trộn danh sách cổng theo chiến lược đã chọn.
pub fn order_ports(ports: &[u16], order: ScanOrder) -> Vec<u16> {
    let mut out = ports.to_vec();
    if let ScanOrder::Shuffled { seed } = order
        && out.len() > 1
    {
        let mut rng = SplitMix64::new(seed);
        for i in (1..out.len()).rev() {
            let j = (rng.next_u64() as usize) % (i + 1);
            out.swap(i, j);
        }
    }
    out
}

/// Trạng thái thực tế của một cổng TCP dựa trên kết quả bắt tay ba bước.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PortState {
    /// Máy chủ trả về `SYN-ACK` và bắt tay ba bước hoàn tất.
    Open,
    /// Máy chủ trả về `RST` ngay lập tức (`ConnectionRefused`) — không có tường lửa chặn.
    Closed,
    /// Không nhận được phản hồi trước khi hết `timeout` (`TimedOut`/`WouldBlock`) — nghi có tường lửa `DROP`.
    Filtered,
    /// Lỗi định tuyến, không tới được máy chủ hoặc thiếu quyền kết nối.
    Unreachable,
}

impl PortState {
    /// Nhãn ngắn gọn phục vụ hiển thị báo cáo.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Open => "OPEN",
            Self::Closed => "CLOSED",
            Self::Filtered => "FILTERED",
            Self::Unreachable => "UNREACHABLE",
        }
    }
}

/// Phân loại mã lỗi I/O của hệ điều hành khi `TcpStream::connect_timeout` thất bại.
pub const fn classify_connect_error(kind: io::ErrorKind) -> PortState {
    match kind {
        io::ErrorKind::ConnectionRefused => PortState::Closed,
        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock => PortState::Filtered,
        _ => PortState::Unreachable,
    }
}

/// Chế độ thu thập banner sau khi cổng mở.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BannerMode {
    /// Không gửi hay đọc dữ liệu ứng dụng — chỉ kiểm tra bắt tay TCP rồi đóng ngay.
    Disabled,
    /// Chỉ đọc thụ động lời chào do máy chủ gửi trước (SSH, FTP, SMTP).
    PassiveOnly,
    /// Chủ động gửi `HEAD / HTTP/1.0` trước rồi đọc phản hồi.
    ActiveHttpHead,
    /// Thử đọc thụ động nhanh trước; nếu máy chủ im lặng thì gửi `HEAD / HTTP/1.0` khều phản hồi.
    PassiveThenHttp,
}

/// Kết quả kiểm tra chi tiết cho một cổng TCP.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortResult {
    pub port: u16,
    pub state: PortState,
    pub service_hint: &'static str,
    pub banner: Option<String>,
    pub latency_us: u64,
}

/// Phỏng đoán dịch vụ phổ biến dựa trên số hiệu cổng IANA.
pub const fn guess_service_name(port: u16) -> &'static str {
    match port {
        21 => "FTP (File Transfer Protocol)",
        22 => "SSH (Secure Shell)",
        23 => "Telnet (Unencrypted Text)",
        25 | 587 => "SMTP (Mail Transfer)",
        53 => "DNS (Domain Name System)",
        80 | 8000 | 8080 => "HTTP (Hypertext Transfer)",
        110 | 995 => "POP3 (Post Office Protocol)",
        143 | 993 => "IMAP (Internet Message Access)",
        443 | 8443 => "HTTPS (HTTP Secure)",
        445 => "SMB (Server Message Block)",
        1433 => "MSSQL Database Server",
        3306 => "MySQL Database Server",
        3389 => "RDP (Remote Desktop)",
        5432 => "PostgreSQL Database Server",
        6379 => "Redis In-Memory Store",
        9200 => "Elasticsearch HTTP API",
        27017 => "MongoDB Database Server",
        _ => "Custom / Unknown",
    }
}

/// Tinh chỉnh tên dịch vụ dựa trên banner thực tế (phát hiện dịch vụ chạy lệch cổng chuẩn).
pub fn refine_service_from_banner(port: u16, banner: Option<&str>) -> &'static str {
    if let Some(text) = banner {
        let upper = text.to_ascii_uppercase();
        if upper.starts_with("SSH-") {
            return "SSH (Banner Confirmed)";
        }
        if upper.contains("HTTP/1.") || upper.contains("HTTP/2") {
            return "HTTP (Banner Confirmed)";
        }
        if upper.starts_with("220 ") && upper.contains("FTP") {
            return "FTP (Banner Confirmed)";
        }
        if upper.starts_with("220 ") && upper.contains("SMTP") {
            return "SMTP (Banner Confirmed)";
        }
        if upper.starts_with("+PONG") || upper.starts_with("-NOAUTH") {
            return "Redis (Banner Confirmed)";
        }
    }
    guess_service_name(port)
}

/// Vệ sinh chuỗi banner thô: giới hạn độ dài và loại bỏ ký tự điều khiển / chuỗi thoát ANSI (`\x1b`).
pub fn sanitize_banner(raw: &[u8]) -> Option<String> {
    let capped = &raw[..raw.len().min(MAX_BANNER_BYTES)];
    let lossy = String::from_utf8_lossy(capped);
    let mut cleaned = String::with_capacity(lossy.len());
    let mut prev_space = false;

    for ch in lossy.chars() {
        if ch == '\r' || ch == '\n' || ch == '\t' || ch == ' ' {
            if !prev_space && !cleaned.is_empty() {
                cleaned.push(' ');
                prev_space = true;
            }
        } else if ch.is_control() {
            // Thay thế ESC (0x1b) và mọi ký tự điều khiển C0/C1 bằng '.' để chống ANSI injection.
            cleaned.push('.');
            prev_space = false;
        } else {
            cleaned.push(ch);
            prev_space = false;
        }
    }

    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

/// Đọc tối đa `MAX_BANNER_BYTES` byte từ `stream` với cơ chế đọc an toàn có giới hạn.
fn read_capped_banner(stream: &mut TcpStream) -> Option<String> {
    let mut buf = [0u8; MAX_BANNER_BYTES];
    match stream.read(&mut buf) {
        Ok(0) => None,
        Ok(n) => sanitize_banner(&buf[..n]),
        Err(_) => None,
    }
}

/// Thu thập banner trên kết nối TCP đã mở theo chiến lược `BannerMode`.
pub fn grab_banner(
    stream: &mut TcpStream,
    port: u16,
    timeout: Duration,
    mode: BannerMode,
) -> Option<String> {
    if mode == BannerMode::Disabled {
        return None;
    }

    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(timeout));

    let http_probe = b"HEAD / HTTP/1.0\r\nHost: localhost\r\nConnection: close\r\n\r\n";

    match mode {
        BannerMode::Disabled => None,
        BannerMode::PassiveOnly => read_capped_banner(stream),
        BannerMode::ActiveHttpHead => {
            if stream.write_all(http_probe).is_err() {
                return None;
            }
            read_capped_banner(stream)
        }
        BannerMode::PassiveThenHttp => {
            // Với các cổng HTTP quen thuộc, chủ động gửi HEAD ngay để tránh mất nửa timeout chờ vô ích.
            if matches!(port, 80 | 8000 | 8080 | 8443) {
                if stream.write_all(http_probe).is_err() {
                    return None;
                }
                return read_capped_banner(stream);
            }

            let half = (timeout / 2).max(Duration::from_millis(10));
            let _ = stream.set_read_timeout(Some(half));
            let mut buf = [0u8; MAX_BANNER_BYTES];
            match stream.read(&mut buf) {
                Ok(0) => None,
                Ok(n) => sanitize_banner(&buf[..n]),
                Err(err)
                    if matches!(
                        err.kind(),
                        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
                    ) =>
                {
                    let _ = stream.set_read_timeout(Some(timeout));
                    if stream.write_all(http_probe).is_err() {
                        return None;
                    }
                    read_capped_banner(stream)
                }
                Err(_) => None,
            }
        }
    }
}

/// Bộ giới hạn tốc độ kiểu Xô Token (Token Bucket) có thể kiểm thử tất định theo thời gian ảo.
#[derive(Debug, Clone)]
pub struct TokenBucket {
    capacity: f64,
    tokens: f64,
    refill_per_sec: f64,
    last_refill_ns: u64,
}

impl TokenBucket {
    /// Tạo `TokenBucket` với tốc độ `rate_per_sec` gói/giây và sức chứa bùng phát `burst`.
    pub fn new(rate_per_sec: u64, burst: u64) -> Result<Self, ScanError> {
        if rate_per_sec == 0 {
            return Err(ScanError::ZeroRateLimit);
        }
        let cap = burst.max(1) as f64;
        Ok(Self {
            capacity: cap,
            tokens: cap,
            refill_per_sec: rate_per_sec as f64,
            last_refill_ns: 0,
        })
    }

    /// Yêu cầu cấp 1 token tại mốc thời gian `now_ns` (nanosecond kể từ lúc khởi động bộ đếm).
    /// Trả về `Ok(())` nếu đủ token, hoặc `Err(wait_duration)` cho biết cần đợi bao lâu.
    pub fn try_acquire_at(&mut self, now_ns: u64) -> Result<(), Duration> {
        if now_ns > self.last_refill_ns {
            let elapsed_secs = (now_ns - self.last_refill_ns) as f64 / 1_000_000_000.0;
            self.tokens = (self.tokens + elapsed_secs * self.refill_per_sec).min(self.capacity);
            self.last_refill_ns = now_ns;
        }

        if self.tokens >= 1.0 {
            self.tokens -= 1.0;
            Ok(())
        } else {
            let deficit = 1.0 - self.tokens;
            let wait_secs = deficit / self.refill_per_sec;
            let wait_ns = (wait_secs * 1_000_000_000.0).ceil().max(1.0) as u64;
            Err(Duration::from_nanos(wait_ns))
        }
    }
}

/// Đợi một quyền gửi gói từ bộ điều phối đa luồng, tuyệt đối không giữ Mutex khi `thread::sleep`.
fn acquire_rate_permit(limiter: &Mutex<(TokenBucket, Instant)>) {
    loop {
        let wait_opt = {
            let mut guard = limiter.lock().unwrap_or_else(|poison| poison.into_inner());
            let (bucket, origin) = &mut *guard;
            let now_ns = origin.elapsed().as_nanos().min(u64::MAX as u128) as u64;
            bucket.try_acquire_at(now_ns).err()
        }; // MutexGuard được giải phóng NGAY TẠI ĐÂY trước khi ngủ!

        match wait_opt {
            None => return,
            Some(wait) => thread::sleep(wait),
        }
    }
}

/// Cấu hình đầy đủ cho một phiên quét cổng mạng.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanConfig {
    pub target_ip: IpAddr,
    pub ports: PortList,
    pub timeout: Duration,
    pub worker_count: usize,
    pub order: ScanOrder,
    pub banner_mode: BannerMode,
    pub rate_limit_pps: Option<u64>,
    pub include_closed_and_filtered: bool,
}

impl ScanConfig {
    /// Khởi tạo cấu hình đã được phân tích và kiểm chứng ngay tại ranh giới đầu vào.
    pub fn new(
        target_ip: &str,
        port_spec: &str,
        timeout: Duration,
        worker_count: usize,
    ) -> Result<Self, ScanError> {
        let ip = IpAddr::from_str(target_ip.trim()).map_err(|_| ScanError::InvalidIp {
            input: target_ip.to_string(),
        })?;
        let ports = PortList::parse(port_spec)?;
        if timeout.is_zero() {
            return Err(ScanError::ZeroTimeout);
        }
        if worker_count == 0 {
            return Err(ScanError::ZeroWorkers);
        }

        Ok(Self {
            target_ip: ip,
            ports,
            timeout,
            worker_count,
            order: ScanOrder::Sequential,
            banner_mode: BannerMode::Disabled,
            rate_limit_pps: None,
            include_closed_and_filtered: false,
        })
    }

    /// Khởi tạo cấu hình từ một `PortList` có sẵn và địa chỉ `IpAddr`.
    pub fn from_parts(
        target_ip: IpAddr,
        ports: PortList,
        timeout: Duration,
        worker_count: usize,
    ) -> Result<Self, ScanError> {
        if ports.is_empty() {
            return Err(ScanError::EmptyPortList);
        }
        if timeout.is_zero() {
            return Err(ScanError::ZeroTimeout);
        }
        if worker_count == 0 {
            return Err(ScanError::ZeroWorkers);
        }

        Ok(Self {
            target_ip,
            ports,
            timeout,
            worker_count,
            order: ScanOrder::Sequential,
            banner_mode: BannerMode::Disabled,
            rate_limit_pps: None,
            include_closed_and_filtered: false,
        })
    }

    /// Thiết lập thứ tự quét (tuần tự hoặc xáo trộn tất định).
    pub fn with_order(mut self, order: ScanOrder) -> Self {
        self.order = order;
        self
    }

    /// Thiết lập chế độ thu thập banner cho các cổng mở.
    pub fn with_banner_mode(mut self, banner_mode: BannerMode) -> Self {
        self.banner_mode = banner_mode;
        self
    }

    /// Giới hạn tốc độ gửi gói (packets/second) bằng Token Bucket.
    pub fn with_rate_limit(mut self, pps: u64) -> Result<Self, ScanError> {
        if pps == 0 {
            return Err(ScanError::ZeroRateLimit);
        }
        self.rate_limit_pps = Some(pps);
        Ok(self)
    }

    /// Ghi nhận toàn bộ các cổng kể cả `Closed` và `Filtered` vào `ScanReport::results`.
    pub fn with_all_states(mut self, include_all: bool) -> Self {
        self.include_closed_and_filtered = include_all;
        self
    }

    /// Số luồng thực sự sẽ sinh ra: không vượt quá số cổng và không vượt trần `MAX_WORKERS_CAP`.
    pub fn effective_workers(&self) -> usize {
        self.worker_count
            .min(self.ports.len())
            .clamp(1, MAX_WORKERS_CAP)
    }
}

/// Thống kê tổng hợp sau khi hoàn tất phiên quét.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScanStats {
    pub total_ports: usize,
    pub open_ports: usize,
    pub closed_ports: usize,
    pub filtered_ports: usize,
    pub unreachable_ports: usize,
    pub effective_workers: usize,
    pub elapsed: Duration,
}

/// Báo cáo kết quả toàn phiên quét cổng mạng.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanReport {
    pub target_ip: IpAddr,
    pub stats: ScanStats,
    pub results: Vec<PortResult>,
}

impl ScanReport {
    /// Định dạng báo cáo tóm tắt có thứ tự tất định để in ra nhật ký hoặc kiểm định.
    pub fn format_summary(&self) -> String {
        let mut out = format!(
            "Target {} | total={} open={} closed={} filtered={} unreachable={} workers={} elapsed_ms={}\n",
            self.target_ip,
            self.stats.total_ports,
            self.stats.open_ports,
            self.stats.closed_ports,
            self.stats.filtered_ports,
            self.stats.unreachable_ports,
            self.stats.effective_workers,
            self.stats.elapsed.as_millis()
        );

        for r in &self.results {
            let banner_note = r.banner.as_deref().unwrap_or("-");
            out.push_str(&format!(
                "  port={:<5} state={:<11} service={} banner=\"{}\"\n",
                r.port,
                r.state.label(),
                r.service_hint,
                banner_note
            ));
        }
        out
    }
}

/// Dò một cổng TCP duy nhất bằng `TcpStream::connect_timeout` và giải phóng socket ngay qua RAII.
pub fn probe_tcp_connect(
    ip: IpAddr,
    port: u16,
    timeout: Duration,
    banner_mode: BannerMode,
) -> PortResult {
    let addr = SocketAddr::new(ip, port);
    let started = Instant::now();

    match TcpStream::connect_timeout(&addr, timeout) {
        Ok(mut stream) => {
            let banner = grab_banner(&mut stream, port, timeout, banner_mode);
            drop(stream); // Đóng socket ngay lập tức để trả File Descriptor cho hệ điều hành.
            let service_hint = refine_service_from_banner(port, banner.as_deref());
            PortResult {
                port,
                state: PortState::Open,
                service_hint,
                banner,
                latency_us: started.elapsed().as_micros().min(u64::MAX as u128) as u64,
            }
        }
        Err(err) => PortResult {
            port,
            state: classify_connect_error(err.kind()),
            service_hint: guess_service_name(port),
            banner: None,
            latency_us: started.elapsed().as_micros().min(u64::MAX as u128) as u64,
        },
    }
}

/// Động cơ quét cổng đồng thời dùng `std::thread::scope`, con trỏ `AtomicUsize` và `mpsc::sync_channel`.
pub fn execute_scan(config: &ScanConfig) -> Result<ScanReport, ScanError> {
    let limiter = match config.rate_limit_pps {
        Some(pps) => Some(Mutex::new((
            TokenBucket::new(pps, pps.clamp(1, 64))?,
            Instant::now(),
        ))),
        None => None,
    };

    let ordered_ports = order_ports(config.ports.as_slice(), config.order);
    let effective_workers = config.effective_workers();
    let started = Instant::now();

    let next_idx = AtomicUsize::new(0);
    let open_count = AtomicUsize::new(0);
    let closed_count = AtomicUsize::new(0);
    let filtered_count = AtomicUsize::new(0);
    let unreachable_count = AtomicUsize::new(0);

    // Kênh có giới hạn tạo áp lực ngược (back-pressure), kết hợp tiêu thụ đồng thời ngay trong `scope`.
    let channel_bound = (effective_workers * 4).max(16);
    let (tx, rx) = mpsc::sync_channel::<PortResult>(channel_bound);
    let mut results = Vec::new();

    thread::scope(|s| {
        for _ in 0..effective_workers {
            let worker_tx = tx.clone();
            let ports_ref = &ordered_ports;
            let idx_ref = &next_idx;
            let open_ref = &open_count;
            let closed_ref = &closed_count;
            let filtered_ref = &filtered_count;
            let unreachable_ref = &unreachable_count;
            let limiter_ref = limiter.as_ref();

            s.spawn(move || {
                loop {
                    let idx = idx_ref.fetch_add(1, Ordering::Relaxed);
                    let Some(&port) = ports_ref.get(idx) else {
                        break;
                    };

                    if let Some(lim) = limiter_ref {
                        acquire_rate_permit(lim);
                    }

                    let res = probe_tcp_connect(
                        config.target_ip,
                        port,
                        config.timeout,
                        config.banner_mode,
                    );

                    match res.state {
                        PortState::Open => {
                            open_ref.fetch_add(1, Ordering::Relaxed);
                        }
                        PortState::Closed => {
                            closed_ref.fetch_add(1, Ordering::Relaxed);
                        }
                        PortState::Filtered => {
                            filtered_ref.fetch_add(1, Ordering::Relaxed);
                        }
                        PortState::Unreachable => {
                            unreachable_ref.fetch_add(1, Ordering::Relaxed);
                        }
                    }

                    if res.state == PortState::Open || config.include_closed_and_filtered {
                        let _ = worker_tx.send(res);
                    }
                }
            });
        }

        // BẮT BUỘC tiêu hủy Sender gốc trước khi lặp `rx`, nếu không luồng chính sẽ treo vĩnh viễn!
        drop(tx);

        // Tiêu thụ `rx` NGAY BÊN TRONG `thread::scope` trước khi các luồng kết thúc
        // để tránh deadlock khi `sync_channel` đầy dung lượng!
        for item in rx {
            results.push(item);
        }
    });

    results.sort_by_key(|r| r.port);

    let stats = ScanStats {
        total_ports: ordered_ports.len(),
        open_ports: open_count.load(Ordering::Relaxed),
        closed_ports: closed_count.load(Ordering::Relaxed),
        filtered_ports: filtered_count.load(Ordering::Relaxed),
        unreachable_ports: unreachable_count.load(Ordering::Relaxed),
        effective_workers,
        elapsed: started.elapsed(),
    };

    Ok(ScanReport {
        target_ip: config.target_ip,
        stats,
        results,
    })
}

fn main() {
    println!("=========================================================================");
    println!("   TRÌNH QUÉT CỔNG ĐA LUỒNG HIỆU NĂNG CAO (RUST 2024 PORT SCANNER)       ");
    println!("=========================================================================");

    // Dựng hai dịch vụ giả lập cục bộ trên cổng ngẫu nhiên (127.0.0.1:0) — không cần quyền root.
    let ssh_listener =
        std::net::TcpListener::bind("127.0.0.1:0").expect("không mở được cổng SSH giả lập");
    let ssh_port = ssh_listener
        .local_addr()
        .expect("lấy local_addr SSH")
        .port();

    let http_listener =
        std::net::TcpListener::bind("127.0.0.1:0").expect("không mở được cổng HTTP giả lập");
    let http_port = http_listener
        .local_addr()
        .expect("lấy local_addr HTTP")
        .port();

    // Cổng đóng tức thì để đối chiếu trạng thái Closed (RST).
    let closed_probe = std::net::TcpListener::bind("127.0.0.1:0").expect("không mở được cổng tạm");
    let closed_port = closed_probe.local_addr().expect("lấy local_addr").port();
    drop(closed_probe);

    let spec = format!("{ssh_port},{http_port},{closed_port}");
    let config = ScanConfig::new("127.0.0.1", &spec, Duration::from_millis(150), 4)
        .expect("cấu hình hợp lệ")
        .with_order(ScanOrder::Shuffled { seed: 2024 })
        .with_banner_mode(BannerMode::PassiveThenHttp)
        .with_all_states(true);

    let report = thread::scope(|s| {
        s.spawn(|| {
            if let Ok((mut conn, _)) = ssh_listener.accept() {
                let _ = conn.write_all(b"SSH-2.0-MockOpenSSH_9.6\r\n");
            }
        });

        s.spawn(|| {
            if let Ok((mut conn, _)) = http_listener.accept() {
                let _ = conn.set_read_timeout(Some(Duration::from_millis(100)));
                let mut req_buf = [0u8; 128];
                let _ = conn.read(&mut req_buf);
                let _ = conn.write_all(b"HTTP/1.0 200 OK\r\nServer: MiniRust/1.0\r\n\r\n");
            }
        });

        execute_scan(&config).expect("quét thành công")
    });

    println!("{}", report.format_summary());
    assert_eq!(report.stats.total_ports, 3);
    assert_eq!(report.stats.open_ports, 2);
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn parse_port_spec_single_and_ranges_deduplicates_and_sorts() {
        let list = PortList::parse(" 443, 22, 80-82 , 81 , 22 ").unwrap();
        assert_eq!(list.as_slice(), &[22, 80, 81, 82, 443]);
        assert_eq!(list.len(), 5);
        assert!(!list.is_empty());
    }

    #[test]
    fn parse_port_spec_rejects_empty_zero_reversed_and_garbage() {
        assert_eq!(PortList::parse("   "), Err(ScanError::EmptyPortList));
        assert_eq!(PortList::parse("0"), Err(ScanError::ZeroPortNotAllowed));
        assert_eq!(PortList::parse("0-10"), Err(ScanError::ZeroPortNotAllowed));
        assert_eq!(
            PortList::parse("100-50"),
            Err(ScanError::ReversedPortRange {
                start: 100,
                end: 50
            })
        );
        assert!(matches!(
            PortList::parse("80,,443"),
            Err(ScanError::InvalidPortSpec { .. })
        ));
        assert!(matches!(
            PortList::parse("80,abc"),
            Err(ScanError::InvalidPortSpec { .. })
        ));
        assert!(matches!(
            PortList::parse("80-"),
            Err(ScanError::InvalidPortSpec { .. })
        ));
    }

    #[test]
    fn port_list_from_range_and_from_ports_boundaries() {
        let max_range = PortList::from_range(65534, 65535).unwrap();
        assert_eq!(max_range.as_slice(), &[65534, 65535]);

        let single = PortList::from_range(80, 80).unwrap();
        assert_eq!(single.as_slice(), &[80]);

        assert_eq!(
            PortList::from_range(0, 10),
            Err(ScanError::ZeroPortNotAllowed)
        );
        assert_eq!(
            PortList::from_range(20, 10),
            Err(ScanError::ReversedPortRange { start: 20, end: 10 })
        );
        assert_eq!(PortList::from_ports(&[]), Err(ScanError::EmptyPortList));
        assert_eq!(
            PortList::from_ports(&[80, 0]),
            Err(ScanError::ZeroPortNotAllowed)
        );
        assert_eq!(
            PortList::from_ports(&[443, 80, 443]).unwrap().as_slice(),
            &[80, 443]
        );
    }

    #[test]
    fn scan_config_validation_rejects_bad_ip_zero_timeout_and_zero_workers() {
        assert!(matches!(
            ScanConfig::new("khong-phai-ip", "80", Duration::from_millis(50), 2),
            Err(ScanError::InvalidIp { .. })
        ));
        assert_eq!(
            ScanConfig::new("127.0.0.1", "80", Duration::ZERO, 2),
            Err(ScanError::ZeroTimeout)
        );
        assert_eq!(
            ScanConfig::new("127.0.0.1", "80", Duration::from_millis(50), 0),
            Err(ScanError::ZeroWorkers)
        );

        let cfg = ScanConfig::new("127.0.0.1", "80", Duration::from_millis(50), 2).unwrap();
        assert_eq!(cfg.with_rate_limit(0), Err(ScanError::ZeroRateLimit));
    }

    #[test]
    fn scan_config_accepts_ipv6_literal_and_from_parts() {
        let cfg = ScanConfig::new("::1", "80,443", Duration::from_millis(100), 2).unwrap();
        assert!(cfg.target_ip.is_ipv6());
        assert_eq!(cfg.ports.as_slice(), &[80, 443]);

        let rebuilt = ScanConfig::from_parts(
            cfg.target_ip,
            cfg.ports.clone(),
            Duration::from_millis(100),
            2,
        )
        .unwrap();
        assert_eq!(rebuilt.target_ip, cfg.target_ip);
    }

    #[test]
    fn effective_workers_clamps_to_port_count_and_max_cap() {
        let small =
            ScanConfig::new("127.0.0.1", "80,443,8080", Duration::from_millis(50), 64).unwrap();
        assert_eq!(small.effective_workers(), 3);

        let large =
            ScanConfig::new("127.0.0.1", "1-1000", Duration::from_millis(50), 10_000).unwrap();
        assert_eq!(large.effective_workers(), MAX_WORKERS_CAP);
    }

    #[test]
    fn deterministic_shuffle_preserves_multiset_and_is_reproducible() {
        let ports: Vec<u16> = (1..=32).collect();
        let a = order_ports(&ports, ScanOrder::Shuffled { seed: 99 });
        let b = order_ports(&ports, ScanOrder::Shuffled { seed: 99 });
        let c = order_ports(&ports, ScanOrder::Shuffled { seed: 100 });

        assert_eq!(a, b);
        assert_ne!(a, ports);
        assert_ne!(a, c);

        let mut sorted = a;
        sorted.sort_unstable();
        assert_eq!(sorted, ports);
    }

    #[test]
    fn splitmix64_advances_non_degenerate_sequence() {
        let mut r1 = SplitMix64::new(42);
        let mut r2 = SplitMix64::new(42);
        let seq1: Vec<u64> = (0..5).map(|_| r1.next_u64()).collect();
        let seq2: Vec<u64> = (0..5).map(|_| r2.next_u64()).collect();
        assert_eq!(seq1, seq2);
        assert_eq!(seq1.iter().collect::<BTreeSet<_>>().len(), 5);
    }

    #[test]
    fn classify_connect_error_maps_all_os_error_kinds() {
        assert_eq!(
            classify_connect_error(io::ErrorKind::ConnectionRefused),
            PortState::Closed
        );
        assert_eq!(
            classify_connect_error(io::ErrorKind::TimedOut),
            PortState::Filtered
        );
        assert_eq!(
            classify_connect_error(io::ErrorKind::WouldBlock),
            PortState::Filtered
        );
        assert_eq!(
            classify_connect_error(io::ErrorKind::PermissionDenied),
            PortState::Unreachable
        );
    }

    #[test]
    fn probe_tcp_connect_detects_open_ipv4_loopback() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let ip: IpAddr = "127.0.0.1".parse().unwrap();

        let res = probe_tcp_connect(ip, port, Duration::from_millis(200), BannerMode::Disabled);
        assert_eq!(res.port, port);
        assert_eq!(res.state, PortState::Open);
        assert!(res.banner.is_none());
    }

    #[test]
    fn probe_tcp_connect_detects_closed_port_as_connection_refused() {
        let ephemeral = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = ephemeral.local_addr().unwrap().port();
        drop(ephemeral);

        let ip: IpAddr = "127.0.0.1".parse().unwrap();
        let res = probe_tcp_connect(ip, port, Duration::from_millis(3000), BannerMode::Disabled);
        assert_eq!(res.port, port);
        assert_eq!(res.state, PortState::Closed);
    }

    #[test]
    fn probe_tcp_connect_supports_ipv6_loopback_when_available() {
        let Ok(listener) = TcpListener::bind("[::1]:0") else {
            return; // Môi trường container không bật giao diện IPv6 loopback -> bỏ qua an toàn.
        };
        let port = listener.local_addr().unwrap().port();
        let ip: IpAddr = "::1".parse().unwrap();

        let res = probe_tcp_connect(ip, port, Duration::from_millis(200), BannerMode::Disabled);
        assert_eq!(res.state, PortState::Open);
    }

    #[test]
    fn sanitize_banner_strips_ansi_escape_and_control_bytes() {
        let dirty = b"HTTP/1.1 200 OK\r\nServer:\tnginx \x1b[31mALERT\x07\r\n";
        let clean = sanitize_banner(dirty).unwrap();
        assert!(!clean.contains('\x1b'));
        assert!(!clean.contains('\x07'));
        assert!(!clean.contains('\r'));
        assert!(!clean.contains('\n'));
        assert_eq!(clean, "HTTP/1.1 200 OK Server: nginx .[31mALERT.");

        assert_eq!(sanitize_banner(b"   \r\n\t  "), None);
    }

    #[test]
    fn grab_banner_passive_mode_reads_greeting_and_refines_service() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let ip: IpAddr = "127.0.0.1".parse().unwrap();

        let res = thread::scope(|s| {
            s.spawn(|| {
                let (mut stream, _) = listener.accept().unwrap();
                stream.write_all(b"SSH-2.0-OpenSSH_9.6\r\n").unwrap();
            });
            probe_tcp_connect(
                ip,
                port,
                Duration::from_millis(200),
                BannerMode::PassiveOnly,
            )
        });

        assert_eq!(res.state, PortState::Open);
        assert_eq!(res.banner.as_deref(), Some("SSH-2.0-OpenSSH_9.6"));
        assert_eq!(res.service_hint, "SSH (Banner Confirmed)");
    }

    #[test]
    fn grab_banner_active_http_head_sends_request_and_reads_server_header() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let ip: IpAddr = "127.0.0.1".parse().unwrap();

        let res = thread::scope(|s| {
            s.spawn(|| {
                let (mut stream, _) = listener.accept().unwrap();
                let mut req = [0u8; 64];
                let n = stream.read(&mut req).unwrap();
                let req_str = String::from_utf8_lossy(&req[..n]);
                assert!(req_str.starts_with("HEAD / HTTP/1.0"));
                stream
                    .write_all(b"HTTP/1.0 200 OK\r\nServer: RustLab\r\n\r\n")
                    .unwrap();
            });
            probe_tcp_connect(
                ip,
                port,
                Duration::from_millis(300),
                BannerMode::ActiveHttpHead,
            )
        });

        assert_eq!(res.state, PortState::Open);
        assert_eq!(
            res.banner.as_deref(),
            Some("HTTP/1.0 200 OK Server: RustLab")
        );
        assert_eq!(res.service_hint, "HTTP (Banner Confirmed)");
    }

    #[test]
    fn grab_banner_caps_at_max_banner_bytes_against_tarpit_flood() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let ip: IpAddr = "127.0.0.1".parse().unwrap();

        let res = thread::scope(|s| {
            s.spawn(|| {
                let (mut stream, _) = listener.accept().unwrap();
                let flood = vec![b'A'; 4096];
                let _ = stream.write_all(&flood);
            });
            probe_tcp_connect(
                ip,
                port,
                Duration::from_millis(200),
                BannerMode::PassiveOnly,
            )
        });

        let banner = res.banner.unwrap();
        assert_eq!(banner.len(), MAX_BANNER_BYTES);
    }

    #[test]
    fn grab_banner_returns_none_on_silent_server_timeout() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let ip: IpAddr = "127.0.0.1".parse().unwrap();
        let (done_tx, done_rx) = mpsc::channel::<()>();

        let res = thread::scope(|s| {
            let listener_ref = &listener;
            s.spawn(move || {
                let (_stream, _) = listener_ref.accept().unwrap();
                let _ = done_rx.recv();
            });
            let r = probe_tcp_connect(ip, port, Duration::from_millis(30), BannerMode::PassiveOnly);
            let _ = done_tx.send(());
            r
        });

        assert_eq!(res.state, PortState::Open);
        assert_eq!(res.banner, None);
    }

    #[test]
    fn token_bucket_enforces_burst_and_virtual_refill() {
        let mut bucket = TokenBucket::new(10, 2).unwrap();
        assert_eq!(bucket.try_acquire_at(0), Ok(()));
        assert_eq!(bucket.try_acquire_at(0), Ok(()));
        // Đã hết burst -> phải đợi 100ms (0.1s để hồi 1 token ở tốc độ 10 pps).
        let wait = bucket.try_acquire_at(0).unwrap_err();
        assert_eq!(wait, Duration::from_millis(100));

        // Sau 100_000_000 ns (100ms), hồi đúng 1 token.
        assert_eq!(bucket.try_acquire_at(100_000_000), Ok(()));
        assert!(bucket.try_acquire_at(100_000_000).is_err());

        // Bỏ qua hẳn 1 giây -> token hồi đầy tới trần capacity = 2, không vượt quá burst.
        assert_eq!(bucket.try_acquire_at(1_100_000_000), Ok(()));
        assert_eq!(bucket.try_acquire_at(1_100_000_000), Ok(()));
        assert!(bucket.try_acquire_at(1_100_000_000).is_err());
    }

    #[test]
    fn token_bucket_rejects_zero_rate() {
        assert_eq!(
            TokenBucket::new(0, 5).unwrap_err(),
            ScanError::ZeroRateLimit
        );
    }

    #[test]
    fn concurrent_scan_finds_multiple_open_ports_sorted_regardless_of_shuffle() {
        let l1 = TcpListener::bind("127.0.0.1:0").unwrap();
        let l2 = TcpListener::bind("127.0.0.1:0").unwrap();
        let l3 = TcpListener::bind("127.0.0.1:0").unwrap();
        let p1 = l1.local_addr().unwrap().port();
        let p2 = l2.local_addr().unwrap().port();
        let p3 = l3.local_addr().unwrap().port();

        let ports = PortList::from_ports(&[p3, p1, p2]).unwrap();
        let cfg = ScanConfig::from_parts(
            "127.0.0.1".parse().unwrap(),
            ports,
            Duration::from_millis(200),
            8,
        )
        .unwrap()
        .with_order(ScanOrder::Shuffled { seed: 42 });

        let report = execute_scan(&cfg).unwrap();
        let found: Vec<u16> = report.results.iter().map(|r| r.port).collect();

        let mut expected = vec![p1, p2, p3];
        expected.sort_unstable();
        assert_eq!(found, expected);
        assert_eq!(report.stats.open_ports, 3);
        assert_eq!(report.stats.effective_workers, 3);
    }

    #[test]
    fn concurrent_scan_include_all_states_tracks_open_and_closed_counts() {
        let l1 = TcpListener::bind("127.0.0.1:0").unwrap();
        let open_port = l1.local_addr().unwrap().port();

        let c1 = TcpListener::bind("127.0.0.1:0").unwrap();
        let closed_port = c1.local_addr().unwrap().port();
        drop(c1);

        let ports = PortList::from_ports(&[open_port, closed_port]).unwrap();
        let cfg = ScanConfig::from_parts(
            "127.0.0.1".parse().unwrap(),
            ports,
            Duration::from_millis(3000),
            4,
        )
        .unwrap()
        .with_all_states(true);

        let report = execute_scan(&cfg).unwrap();
        assert_eq!(report.stats.total_ports, 2);
        assert_eq!(report.stats.open_ports, 1);
        assert_eq!(report.stats.closed_ports, 1);
        assert_eq!(report.results.len(), 2);

        let open_res = report.results.iter().find(|r| r.port == open_port).unwrap();
        let closed_res = report
            .results
            .iter()
            .find(|r| r.port == closed_port)
            .unwrap();
        assert_eq!(open_res.state, PortState::Open);
        assert_eq!(closed_res.state, PortState::Closed);
    }

    #[test]
    fn concurrent_scan_open_only_omits_closed_from_results_but_keeps_stats() {
        let l1 = TcpListener::bind("127.0.0.1:0").unwrap();
        let open_port = l1.local_addr().unwrap().port();

        let c1 = TcpListener::bind("127.0.0.1:0").unwrap();
        let closed_port = c1.local_addr().unwrap().port();
        drop(c1);

        let ports = PortList::from_ports(&[open_port, closed_port]).unwrap();
        let cfg = ScanConfig::from_parts(
            "127.0.0.1".parse().unwrap(),
            ports,
            Duration::from_millis(3000),
            2,
        )
        .unwrap();

        let report = execute_scan(&cfg).unwrap();
        assert_eq!(report.stats.total_ports, 2);
        assert_eq!(report.stats.open_ports, 1);
        assert_eq!(report.stats.closed_ports, 1);
        assert_eq!(report.results.len(), 1);
        assert_eq!(report.results[0].port, open_port);
    }

    #[test]
    fn guess_service_name_and_banner_refinement_cover_core_ports() {
        assert_eq!(guess_service_name(22), "SSH (Secure Shell)");
        assert_eq!(guess_service_name(443), "HTTPS (HTTP Secure)");
        assert_eq!(guess_service_name(6379), "Redis In-Memory Store");
        assert_eq!(guess_service_name(55555), "Custom / Unknown");

        assert_eq!(
            refine_service_from_banner(2222, Some("SSH-2.0-Dropbear")),
            "SSH (Banner Confirmed)"
        );
        assert_eq!(
            refine_service_from_banner(9000, Some("HTTP/1.1 404 Not Found")),
            "HTTP (Banner Confirmed)"
        );
        assert_eq!(
            refine_service_from_banner(2121, Some("220 vsFTPd 3.0.5 FTP ready")),
            "FTP (Banner Confirmed)"
        );
        assert_eq!(
            refine_service_from_banner(16379, Some("-NOAUTH Authentication required.")),
            "Redis (Banner Confirmed)"
        );
    }

    #[test]
    fn scan_report_formatter_and_error_display_are_clear() {
        let report = ScanReport {
            target_ip: "127.0.0.1".parse().unwrap(),
            stats: ScanStats {
                total_ports: 2,
                open_ports: 1,
                closed_ports: 1,
                filtered_ports: 0,
                unreachable_ports: 0,
                effective_workers: 2,
                elapsed: Duration::from_millis(12),
            },
            results: vec![PortResult {
                port: 22,
                state: PortState::Open,
                service_hint: "SSH (Banner Confirmed)",
                banner: Some("SSH-2.0-OpenSSH_9.6".to_string()),
                latency_us: 320,
            }],
        };

        let text = report.format_summary();
        assert!(text.contains("Target 127.0.0.1"));
        assert!(text.contains("open=1"));
        assert!(text.contains("port=22"));
        assert!(text.contains("SSH-2.0-OpenSSH_9.6"));
        assert!(!ScanError::ZeroTimeout.to_string().is_empty());
    }

    #[test]
    fn concurrent_scan_with_rate_limit_and_mixed_banners_succeeds() {
        let ssh_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let ssh_port = ssh_listener.local_addr().unwrap().port();
        let http_listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let http_port = http_listener.local_addr().unwrap().port();

        let ports = PortList::from_ports(&[ssh_port, http_port]).unwrap();
        let cfg = ScanConfig::from_parts(
            "127.0.0.1".parse().unwrap(),
            ports,
            Duration::from_millis(200),
            2,
        )
        .unwrap()
        .with_banner_mode(BannerMode::PassiveThenHttp)
        .with_rate_limit(5_000)
        .unwrap();

        let report = thread::scope(|s| {
            s.spawn(|| {
                let (mut conn, _) = ssh_listener.accept().unwrap();
                let _ = conn.write_all(b"SSH-2.0-TestDaemon\r\n");
            });
            s.spawn(|| {
                let (mut conn, _) = http_listener.accept().unwrap();
                let _ = conn.set_read_timeout(Some(Duration::from_millis(150)));
                let mut buf = [0u8; 128];
                let _ = conn.read(&mut buf);
                let _ = conn.write_all(b"HTTP/1.1 200 OK\r\nServer: Ch40\r\n\r\n");
            });
            execute_scan(&cfg).unwrap()
        });

        assert_eq!(report.stats.open_ports, 2);
        let ssh_res = report.results.iter().find(|r| r.port == ssh_port).unwrap();
        let http_res = report.results.iter().find(|r| r.port == http_port).unwrap();
        assert_eq!(ssh_res.banner.as_deref(), Some("SSH-2.0-TestDaemon"));
        assert_eq!(
            http_res.banner.as_deref(),
            Some("HTTP/1.1 200 OK Server: Ch40")
        );
    }

    #[test]
    fn parse_port_spec_handles_65535_upper_boundary_without_overflow() {
        let list = PortList::parse("65534-65535").unwrap();
        assert_eq!(list.as_slice(), &[65534, 65535]);
    }
}
