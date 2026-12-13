#![forbid(unsafe_code)]

//! Chương 49: Động cơ bất đồng bộ Tokio Runtime, Vòng lặp sự kiện & Cơ chế Epoll.
//!
//! Crate này hiện thực hóa trọn vẹn bốn trụ cột của động cơ bất đồng bộ hiện đại
//! bằng **100% Rust 2024 thuần `std`** (`#![forbid(unsafe_code)]`, `0` mã thừa không dùng,
//! thực thi tất định ngoại tuyến không `thread::sleep`):
//! - [`resource_model`]: Phân tích bài toán C10K/C1M, chi phí bộ nhớ OS Thread vs Task
//!   máy trạng thái, lỗi miền [`RuntimeError`] và ngân sách cộng tác [`CoopBudget`].
//! - [`reactor`]: Bộ đa dồn kênh [`EpollReactor`] mô phỏng `epoll_ctl` / `epoll_wait`
//!   (hỗ trợ `LevelTriggered` và `EdgeTriggered`), bộ đệm socket, chống trùng lặp
//!   `will_wake` và hàng đợi hẹn giờ tất định gắn [`VirtualClock`].
//! - [`futures`]: Các máy trạng thái lười biếng thuần túy ([`AsyncTimerFuture`],
//!   [`CompositeAsyncTask`], [`AsyncSocketReadFuture`], [`CooperativeCounterTask`],
//!   [`JoinTwo`], [`SelectTwo`]) minh họa hợp đồng `Future`, `Pin` và hủy bỏ an toàn qua `Drop`.
//! - [`runtime`]: Bộ chạy [`MiniTokioRuntime`] (`spawn`, [`JoinHandle`], cờ chống xếp
//!   hàng lặp `AtomicBool`), bộ đánh thức luồng [`ThreadWaker`] (`park`/`unpark`), và bộ
//!   lập lịch cắp việc đa nhân [`WorkStealingScheduler`] (LIFO slot, global interval, FIFO steal).

pub mod resource_model {
    use std::fmt::{self, Display};

    /// Lỗi miền của động cơ bất đồng bộ, bộ phản ứng epoll và bộ lập lịch.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum RuntimeError {
        InvalidConfig(&'static str),
        DuplicateToken(u64),
        UnknownToken(u64),
        WouldBlock,
        TaskCancelled,
        ClockOverflow,
        PoisonedLock,
    }

    impl Display for RuntimeError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::InvalidConfig(msg) => write!(f, "cấu hình runtime không hợp lệ: {msg}"),
                Self::DuplicateToken(id) => write!(f, "token epoll đã tồn tại: {id}"),
                Self::UnknownToken(id) => write!(f, "không tìm thấy token epoll: {id}"),
                Self::WouldBlock => write!(f, "bộ đệm chưa có dữ liệu sẵn sàng (WouldBlock)"),
                Self::TaskCancelled => write!(f, "tác vụ đã bị hủy trước khi hoàn tất"),
                Self::ClockOverflow => write!(f, "tràn đồng hồ ảo khi cộng thời gian"),
                Self::PoisonedLock => write!(f, "mutex nội bộ bị nhiễm độc (poisoned)"),
            }
        }
    }

    impl std::error::Error for RuntimeError {}

    /// Thông số đầu vào để so sánh mô hình luồng OS truyền thống và mô hình Task bất đồng bộ.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct WorkloadCapacitySpec {
        pub target_connections: usize,
        pub os_virtual_stack_bytes: usize,
        pub os_committed_ram_per_thread_bytes: usize,
        pub task_state_machine_bytes: usize,
        pub runtime_task_header_bytes: usize,
        pub available_ram_bytes: usize,
    }

    /// Báo cáo đối chiếu dung lượng bộ nhớ và khả năng đáp ứng C10K/C1M.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct CapacityComparison {
        pub target_connections: usize,
        pub os_total_virtual_bytes: usize,
        pub os_total_committed_bytes: usize,
        pub async_total_bytes: usize,
        pub memory_saving_ratio: usize,
        pub os_fits_physical_ram: bool,
        pub async_fits_physical_ram: bool,
    }

    impl WorkloadCapacitySpec {
        /// Tính toán chi phí bộ nhớ dự kiến giữa `1 OS Thread = 1 Kết nối` và `1 Async Task = 1 Kết nối`.
        pub fn evaluate(&self) -> Result<CapacityComparison, RuntimeError> {
            if self.target_connections == 0 {
                return Err(RuntimeError::InvalidConfig("số kết nối mục tiêu phải > 0"));
            }
            if self.os_virtual_stack_bytes == 0
                || self.os_committed_ram_per_thread_bytes == 0
                || self.task_state_machine_bytes == 0
                || self.available_ram_bytes == 0
            {
                return Err(RuntimeError::InvalidConfig(
                    "kích thước bộ nhớ cấu hình phải lớn hơn 0",
                ));
            }

            let per_task = self
                .task_state_machine_bytes
                .saturating_add(self.runtime_task_header_bytes);
            let os_total_virtual_bytes = self
                .target_connections
                .saturating_mul(self.os_virtual_stack_bytes);
            let os_total_committed_bytes = self
                .target_connections
                .saturating_mul(self.os_committed_ram_per_thread_bytes);
            let async_total_bytes = self.target_connections.saturating_mul(per_task);
            let memory_saving_ratio = os_total_committed_bytes / async_total_bytes.max(1);

            Ok(CapacityComparison {
                target_connections: self.target_connections,
                os_total_virtual_bytes,
                os_total_committed_bytes,
                async_total_bytes,
                memory_saving_ratio,
                os_fits_physical_ram: os_total_committed_bytes <= self.available_ram_bytes,
                async_fits_physical_ram: async_total_bytes <= self.available_ram_bytes,
            })
        }
    }

    /// Ngân sách đa nhiệm cộng tác (Cooperative Preemption Budget) giống `tokio::task::coop`.
    ///
    /// Ngăn một `Future` luôn trả `Poll::Ready` chiếm dụng vòng lặp mãi mãi và làm đói
    /// các tác vụ đồng cấp đang nằm trên cùng luồng executor.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct CoopBudget {
        max_per_turn: usize,
        remaining: usize,
        yields_triggered: usize,
    }

    impl CoopBudget {
        /// Hằng số mặc định của Tokio (`128` đơn vị thao tác mỗi lượt thăm dò).
        pub const TOKIO_DEFAULT_BUDGET: usize = 128;

        pub fn new(max_per_turn: usize) -> Result<Self, RuntimeError> {
            if max_per_turn == 0 {
                return Err(RuntimeError::InvalidConfig(
                    "ngân sách cộng tác mỗi lượt phải >= 1",
                ));
            }
            Ok(Self {
                max_per_turn,
                remaining: max_per_turn,
                yields_triggered: 0,
            })
        }

        pub fn tokio_default() -> Self {
            Self {
                max_per_turn: Self::TOKIO_DEFAULT_BUDGET,
                remaining: Self::TOKIO_DEFAULT_BUDGET,
                yields_triggered: 0,
            }
        }

        /// Tiêu thụ 1 đơn vị ngân sách. Trả về `false` nếu đã cạn và cần tự động nhường CPU.
        pub fn consume(&mut self) -> bool {
            if self.remaining == 0 {
                self.yields_triggered += 1;
                return false;
            }
            self.remaining -= 1;
            true
        }

        /// Nạp lại ngân sách sau khi đã nhường quyền cho vòng lặp sự kiện.
        pub fn reset(&mut self) {
            self.remaining = self.max_per_turn;
        }

        pub fn remaining(&self) -> usize {
            self.remaining
        }

        pub fn yields_triggered(&self) -> usize {
            self.yields_triggered
        }
    }
}

pub mod reactor {
    use std::collections::{BTreeMap, VecDeque};
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::{Arc, Mutex};
    use std::task::Waker;

    use crate::resource_model::RuntimeError;

    /// Giao ước đồng hồ trừu tượng để kiểm thử tất định không phụ thuộc `thread::sleep`.
    pub trait Clock: Send + Sync {
        fn now_ms(&self) -> u64;
    }

    /// Đồng hồ ảo đơn điệu (`AtomicU64`) điều khiển chính xác từng mili-giây.
    #[derive(Debug)]
    pub struct VirtualClock {
        now_ms: AtomicU64,
    }

    impl VirtualClock {
        pub fn new(initial_ms: u64) -> Self {
            Self {
                now_ms: AtomicU64::new(initial_ms),
            }
        }

        pub fn advance_by(&self, delta_ms: u64) -> Result<u64, RuntimeError> {
            let mut cur = self.now_ms.load(Ordering::Acquire);
            loop {
                let next = cur
                    .checked_add(delta_ms)
                    .ok_or(RuntimeError::ClockOverflow)?;
                match self.now_ms.compare_exchange_weak(
                    cur,
                    next,
                    Ordering::AcqRel,
                    Ordering::Acquire,
                ) {
                    Ok(_) => return Ok(next),
                    Err(observed) => cur = observed,
                }
            }
        }

        pub fn advance_to(&self, target_ms: u64) -> u64 {
            let prev = self.now_ms.fetch_max(target_ms, Ordering::AcqRel);
            prev.max(target_ms)
        }
    }

    impl Clock for VirtualClock {
        fn now_ms(&self) -> u64 {
            self.now_ms.load(Ordering::Acquire)
        }
    }

    /// Mã định danh bộ mô tả sự kiện I/O trong bảng `epoll`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
    pub struct EventToken(pub u64);

    /// Hai chế độ kích hoạt kinh điển của `epoll` trên nhân Linux.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum TriggerMode {
        /// Kích hoạt theo mức (`EPOLLLT`): cứ còn dữ liệu trong đệm là `epoll_wait` còn báo.
        LevelTriggered,
        /// Kích hoạt theo sườn (`EPOLLET`): chỉ báo một lần khi trạng thái chuyển từ rỗng sang có.
        EdgeTriggered,
    }

    /// Các sự kiện I/O đăng ký theo dõi trên một ổ cắm (socket).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Interest {
        pub readable: bool,
        pub writable: bool,
    }

    impl Interest {
        pub const READABLE: Self = Self {
            readable: true,
            writable: false,
        };
        pub const WRITABLE: Self = Self {
            readable: false,
            writable: true,
        };
        pub const BOTH: Self = Self {
            readable: true,
            writable: true,
        };
    }

    /// Sự kiện sẵn sàng do `epoll_wait` trả về cho bộ điều phối.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct IoEvent {
        pub token: EventToken,
        pub readable: bool,
        pub writable: bool,
    }

    /// Thẻ đăng ký hẹn giờ để có thể hủy bỏ an toàn trong `Drop`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct TimerRegistration {
        pub id: u64,
        pub deadline_ms: u64,
    }

    /// Chỉ số vận hành của bộ phản ứng `EpollReactor`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub struct ReactorStats {
        pub epoll_ctl_add: usize,
        pub epoll_ctl_mod: usize,
        pub epoll_ctl_del: usize,
        pub epoll_wait_calls: usize,
        pub events_delivered: usize,
        pub timers_scheduled: usize,
        pub timers_fired: usize,
        pub timers_cancelled: usize,
        pub waker_notifications: usize,
        pub waker_dedup_skipped: usize,
    }

    struct SocketEntry {
        interest: Interest,
        mode: TriggerMode,
        rx_buffer: VecDeque<u8>,
        edge_read_armed: bool,
        edge_write_armed: bool,
        writable: bool,
        read_waker: Option<Waker>,
        write_waker: Option<Waker>,
    }

    struct ReactorState {
        sockets: BTreeMap<EventToken, SocketEntry>,
        timers: BTreeMap<(u64, u64), Waker>,
        next_timer_id: u64,
        stats: ReactorStats,
    }

    /// Bộ phản ứng mô phỏng nhân Linux `epoll` kết hợp hàng đợi hẹn giờ tất định.
    ///
    /// Bất biến khóa quan trọng: mọi lệnh gọi `Waker::wake()` luôn được thực thi **sau khi
    /// đã giải phóng `MutexGuard`**, loại bỏ hoàn toàn nguy cơ deadlock nếu `Waker` gọi
    /// ngược lại vào `EpollReactor`.
    pub struct EpollReactor {
        clock: Arc<VirtualClock>,
        state: Mutex<ReactorState>,
    }

    impl EpollReactor {
        pub fn new(initial_ms: u64) -> Arc<Self> {
            Arc::new(Self {
                clock: Arc::new(VirtualClock::new(initial_ms)),
                state: Mutex::new(ReactorState {
                    sockets: BTreeMap::new(),
                    timers: BTreeMap::new(),
                    next_timer_id: 1,
                    stats: ReactorStats::default(),
                }),
            })
        }

        pub fn now_ms(&self) -> u64 {
            self.clock.now_ms()
        }

        pub fn clock(&self) -> &Arc<VirtualClock> {
            &self.clock
        }

        /// Tương đương `epoll_ctl(EPOLL_CTL_ADD)`: đăng ký một socket mới vào bảng theo dõi.
        pub fn epoll_ctl_add(
            &self,
            token: EventToken,
            interest: Interest,
            mode: TriggerMode,
        ) -> Result<(), RuntimeError> {
            let mut st = self.state.lock().map_err(|_| RuntimeError::PoisonedLock)?;
            if st.sockets.contains_key(&token) {
                return Err(RuntimeError::DuplicateToken(token.0));
            }
            st.sockets.insert(
                token,
                SocketEntry {
                    interest,
                    mode,
                    rx_buffer: VecDeque::new(),
                    edge_read_armed: false,
                    edge_write_armed: interest.writable,
                    writable: true,
                    read_waker: None,
                    write_waker: None,
                },
            );
            st.stats.epoll_ctl_add += 1;
            Ok(())
        }

        /// Tương đương `epoll_ctl(EPOLL_CTL_MOD)`: đổi cờ quan tâm/chế độ kích hoạt và nạp lại
        /// sườn (`re-arm`) nếu bộ đệm đang có sẵn dữ liệu.
        pub fn epoll_ctl_mod(
            &self,
            token: EventToken,
            interest: Interest,
            mode: TriggerMode,
        ) -> Result<(), RuntimeError> {
            let mut st = self.state.lock().map_err(|_| RuntimeError::PoisonedLock)?;
            let entry = st
                .sockets
                .get_mut(&token)
                .ok_or(RuntimeError::UnknownToken(token.0))?;
            entry.interest = interest;
            entry.mode = mode;
            if interest.readable && !entry.rx_buffer.is_empty() {
                entry.edge_read_armed = true;
            }
            if interest.writable && entry.writable {
                entry.edge_write_armed = true;
            }
            st.stats.epoll_ctl_mod += 1;
            Ok(())
        }

        /// Tương đương `epoll_ctl(EPOLL_CTL_DEL)`: gỡ bỏ socket khỏi bảng theo dõi.
        pub fn epoll_ctl_del(&self, token: EventToken) -> Result<(), RuntimeError> {
            let mut st = self.state.lock().map_err(|_| RuntimeError::PoisonedLock)?;
            if st.sockets.remove(&token).is_none() {
                return Err(RuntimeError::UnknownToken(token.0));
            }
            st.stats.epoll_ctl_del += 1;
            Ok(())
        }

        /// Mô phỏng card mạng / nhân Linux đẩy gói tin vào bộ đệm nhận (`sk_buff`) của socket.
        pub fn push_kernel_rx(&self, token: EventToken, data: &[u8]) -> Result<(), RuntimeError> {
            let wake_target = {
                let mut st = self.state.lock().map_err(|_| RuntimeError::PoisonedLock)?;
                let entry = st
                    .sockets
                    .get_mut(&token)
                    .ok_or(RuntimeError::UnknownToken(token.0))?;
                entry.rx_buffer.extend(data.iter().copied());
                let waker_to_fire = if !data.is_empty() && entry.interest.readable {
                    entry.edge_read_armed = true;
                    entry.read_waker.take()
                } else {
                    None
                };
                if waker_to_fire.is_some() {
                    st.stats.waker_notifications += 1;
                }
                waker_to_fire
            }; // MutexGuard được nhả hoàn toàn ở đây!

            if let Some(waker) = wake_target {
                waker.wake();
            }
            Ok(())
        }

        /// Cập nhật trạng thái sẵn sàng ghi của bộ đệm gửi socket.
        pub fn set_writable(&self, token: EventToken, writable: bool) -> Result<(), RuntimeError> {
            let wake_target = {
                let mut st = self.state.lock().map_err(|_| RuntimeError::PoisonedLock)?;
                let entry = st
                    .sockets
                    .get_mut(&token)
                    .ok_or(RuntimeError::UnknownToken(token.0))?;
                let rising_edge = !entry.writable && writable;
                entry.writable = writable;
                let waker_to_fire = if rising_edge && entry.interest.writable {
                    entry.edge_write_armed = true;
                    entry.write_waker.take()
                } else {
                    None
                };
                if waker_to_fire.is_some() {
                    st.stats.waker_notifications += 1;
                }
                waker_to_fire
            };

            if let Some(waker) = wake_target {
                waker.wake();
            }
            Ok(())
        }

        /// Đọc không chặn (`O_NONBLOCK`) tối đa `max_bytes`.
        ///
        /// Nếu đệm trống, đăng ký `Waker` (chống trùng bằng `will_wake`) và trả `WouldBlock`.
        pub fn try_read(
            &self,
            token: EventToken,
            max_bytes: usize,
            waker: Option<&Waker>,
        ) -> Result<Vec<u8>, RuntimeError> {
            if max_bytes == 0 {
                return Err(RuntimeError::InvalidConfig("max_bytes đọc phải >= 1"));
            }
            let mut st = self.state.lock().map_err(|_| RuntimeError::PoisonedLock)?;
            let mut dedup_hit = false;
            let result = {
                let entry = st
                    .sockets
                    .get_mut(&token)
                    .ok_or(RuntimeError::UnknownToken(token.0))?;
                if entry.rx_buffer.is_empty() {
                    if let Some(new_waker) = waker {
                        match &mut entry.read_waker {
                            Some(existing) if existing.will_wake(new_waker) => {
                                dedup_hit = true;
                            }
                            slot => {
                                *slot = Some(new_waker.clone());
                            }
                        }
                    }
                    Err(RuntimeError::WouldBlock)
                } else {
                    let take = max_bytes.min(entry.rx_buffer.len());
                    let out: Vec<u8> = entry.rx_buffer.drain(..take).collect();
                    Ok(out)
                }
            };
            if dedup_hit {
                st.stats.waker_dedup_skipped += 1;
            }
            result
        }

        /// Rút cạn toàn bộ bộ đệm nhận cho tới khi gặp `WouldBlock` — quy tắc bắt buộc của `EPOLLET`.
        pub fn drain_until_would_block(
            &self,
            token: EventToken,
            chunk_size: usize,
        ) -> Result<Vec<u8>, RuntimeError> {
            let mut acc = Vec::new();
            loop {
                match self.try_read(token, chunk_size, None) {
                    Ok(chunk) => acc.extend_from_slice(&chunk),
                    Err(RuntimeError::WouldBlock) => return Ok(acc),
                    Err(other) => return Err(other),
                }
            }
        }

        /// Tương đương `epoll_wait`: trả về tối đa `max_events` sự kiện sẵn sàng.
        ///
        /// Với `EdgeTriggered`, mỗi sự kiện chỉ được phát đúng một lần và xóa cờ `edge_*_armed`
        /// ngay khi giao cho người gọi — nếu người gọi đọc dở rồi quay lại `epoll_wait`,
        /// hệ thống sẽ không báo lại cho tới khi có gói tin mới đến!
        pub fn epoll_wait(&self, max_events: usize) -> Vec<IoEvent> {
            let mut ready = Vec::new();
            let mut wakers_to_notify = Vec::new();

            if let Ok(mut st) = self.state.lock() {
                st.stats.epoll_wait_calls += 1;
                for (&token, entry) in &mut st.sockets {
                    if ready.len() >= max_events {
                        break;
                    }
                    let (can_read, can_write) = match entry.mode {
                        TriggerMode::LevelTriggered => (
                            entry.interest.readable && !entry.rx_buffer.is_empty(),
                            entry.interest.writable && entry.writable,
                        ),
                        TriggerMode::EdgeTriggered => {
                            let r = entry.interest.readable && entry.edge_read_armed;
                            let w = entry.interest.writable && entry.edge_write_armed;
                            if r {
                                entry.edge_read_armed = false;
                            }
                            if w {
                                entry.edge_write_armed = false;
                            }
                            (r, w)
                        }
                    };
                    if can_read || can_write {
                        ready.push(IoEvent {
                            token,
                            readable: can_read,
                            writable: can_write,
                        });
                        if can_read && let Some(w) = entry.read_waker.take() {
                            wakers_to_notify.push(w);
                        }
                        if can_write && let Some(w) = entry.write_waker.take() {
                            wakers_to_notify.push(w);
                        }
                    }
                }
                st.stats.events_delivered += ready.len();
                st.stats.waker_notifications += wakers_to_notify.len();
            }

            for w in wakers_to_notify {
                w.wake();
            }
            ready
        }

        /// Đăng ký hoặc cập nhật một bộ hẹn giờ trong hàng đợi `BTreeMap<(deadline_ms, id), Waker>`.
        pub fn register_timer(
            &self,
            deadline_ms: u64,
            existing: Option<TimerRegistration>,
            waker: &Waker,
        ) -> TimerRegistration {
            let mut st = self.state.lock().expect("reactor mutex không poisoned");
            if let Some(reg) = existing {
                if reg.deadline_ms == deadline_ms {
                    if let Some(slot) = st.timers.get_mut(&(reg.deadline_ms, reg.id)) {
                        if slot.will_wake(waker) {
                            st.stats.waker_dedup_skipped += 1;
                        } else {
                            *slot = waker.clone();
                        }
                        return reg;
                    }
                } else {
                    st.timers.remove(&(reg.deadline_ms, reg.id));
                }
            }
            let id = st.next_timer_id;
            st.next_timer_id += 1;
            st.timers.insert((deadline_ms, id), waker.clone());
            st.stats.timers_scheduled += 1;
            TimerRegistration { id, deadline_ms }
        }

        /// Hủy bộ hẹn giờ khi `Future` bị `drop` trước hạn.
        pub fn cancel_timer(&self, reg: TimerRegistration) -> bool {
            let mut st = self.state.lock().expect("reactor mutex không poisoned");
            if st.timers.remove(&(reg.deadline_ms, reg.id)).is_some() {
                st.stats.timers_cancelled += 1;
                true
            } else {
                false
            }
        }

        /// Tua đồng hồ ảo thêm `delta_ms` và đánh thức toàn bộ bộ hẹn giờ đã tới hạn.
        pub fn advance_clock_by(&self, delta_ms: u64) -> Result<usize, RuntimeError> {
            let now = self.clock.advance_by(delta_ms)?;
            Ok(self.fire_due_timers(now))
        }

        /// Nhảy thẳng tới mốc hẹn giờ kế tiếp (0 `thread::sleep`), trả về `Some(new_now_ms)` nếu có.
        pub fn advance_clock_to_next_timer(&self) -> Option<u64> {
            let next_deadline = {
                let st = self.state.lock().expect("reactor mutex không poisoned");
                st.timers.keys().next().map(|(d, _)| *d)
            }?;
            let now = self.clock.advance_to(next_deadline);
            self.fire_due_timers(now);
            Some(now)
        }

        fn fire_due_timers(&self, now_ms: u64) -> usize {
            let due_wakers = {
                let mut st = self.state.lock().expect("reactor mutex không poisoned");
                let due_keys: Vec<(u64, u64)> = st
                    .timers
                    .range(..=(now_ms, u64::MAX))
                    .map(|(k, _)| *k)
                    .collect();
                let mut wakers = Vec::with_capacity(due_keys.len());
                for k in due_keys {
                    if let Some(w) = st.timers.remove(&k) {
                        wakers.push(w);
                    }
                }
                st.stats.timers_fired += wakers.len();
                st.stats.waker_notifications += wakers.len();
                wakers
            }; // Nhả khóa reactor trước khi wake()!

            let count = due_wakers.len();
            for w in due_wakers {
                w.wake();
            }
            count
        }

        pub fn pending_timer_count(&self) -> usize {
            self.state
                .lock()
                .expect("reactor mutex không poisoned")
                .timers
                .len()
        }

        pub fn stats(&self) -> ReactorStats {
            self.state
                .lock()
                .expect("reactor mutex không poisoned")
                .stats
        }
    }
}

pub mod futures {
    use std::future::Future;
    use std::pin::Pin;
    use std::sync::Arc;
    use std::task::{Context, Poll};

    use crate::reactor::{EpollReactor, EventToken, TimerRegistration};
    use crate::resource_model::{CoopBudget, RuntimeError};

    /// Kết quả sau khi [`AsyncTimerFuture`] hoàn tất trên [`EpollReactor`].
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct TimerReceipt {
        pub deadline_ms: u64,
        pub completed_at_ms: u64,
        pub polls: usize,
    }

    /// Một `Future` hẹn giờ gắn trực tiếp vào [`EpollReactor`] (không tạo luồng nền, không sleep).
    ///
    /// Tuân thủ đầy đủ hai bất biến của hợp đồng `Future`:
    /// 1. Khi trả `Poll::Pending`, luôn đăng ký/cập nhật `Waker` trong `EpollReactor`.
    /// 2. Khi bị `Drop` giữa chừng (ví dụ nhánh thua trong `SelectTwo`), tự hủy đăng ký hẹn giờ.
    pub struct AsyncTimerFuture {
        reactor: Arc<EpollReactor>,
        deadline_ms: u64,
        registration: Option<TimerRegistration>,
        polled_count: usize,
        completed: bool,
    }

    impl AsyncTimerFuture {
        pub fn after(reactor: Arc<EpollReactor>, duration_ms: u64) -> Self {
            let deadline_ms = reactor.now_ms().saturating_add(duration_ms);
            Self {
                reactor,
                deadline_ms,
                registration: None,
                polled_count: 0,
                completed: false,
            }
        }
    }

    impl Future for AsyncTimerFuture {
        type Output = TimerReceipt;

        fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
            assert!(!self.completed, "AsyncTimerFuture bị poll sau khi đã Ready");
            self.polled_count += 1;
            let now = self.reactor.now_ms();
            if now >= self.deadline_ms {
                self.completed = true;
                if let Some(reg) = self.registration.take() {
                    self.reactor.cancel_timer(reg);
                }
                return Poll::Ready(TimerReceipt {
                    deadline_ms: self.deadline_ms,
                    completed_at_ms: now,
                    polls: self.polled_count,
                });
            }

            let reg = self
                .reactor
                .register_timer(self.deadline_ms, self.registration, cx.waker());
            self.registration = Some(reg);
            Poll::Pending
        }
    }

    impl Drop for AsyncTimerFuture {
        fn drop(&mut self) {
            if !self.completed
                && let Some(reg) = self.registration.take()
            {
                self.reactor.cancel_timer(reg);
            }
        }
    }

    /// Kết quả thực thi của máy trạng thái tổ hợp 2 bước tuần tự.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct CompositeOutcome {
        pub step1_polls: usize,
        pub step2_polls: usize,
        pub completed_at_ms: u64,
    }

    /// Máy trạng thái viết tay gồm 2 bước tuần tự (`Step1` -> `Step2` -> `Done`),
    /// phản chiếu chính xác `enum` mà `rustc` sinh ra cho `async { t1.await; t2.await; }`.
    pub enum CompositeAsyncTask {
        Step1 {
            timer1: AsyncTimerFuture,
            reactor: Arc<EpollReactor>,
            step2_ms: u64,
        },
        Step2 {
            timer2: AsyncTimerFuture,
            step1_polls: usize,
        },
        Done,
    }

    impl CompositeAsyncTask {
        pub fn new(reactor: Arc<EpollReactor>, step1_ms: u64, step2_ms: u64) -> Self {
            Self::Step1 {
                timer1: AsyncTimerFuture::after(Arc::clone(&reactor), step1_ms),
                reactor,
                step2_ms,
            }
        }
    }

    impl Future for CompositeAsyncTask {
        type Output = CompositeOutcome;

        fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
            loop {
                match &mut *self {
                    Self::Step1 {
                        timer1,
                        reactor,
                        step2_ms,
                    } => match Pin::new(timer1).poll(cx) {
                        Poll::Ready(receipt1) => {
                            let timer2 = AsyncTimerFuture::after(Arc::clone(reactor), *step2_ms);
                            *self = Self::Step2 {
                                timer2,
                                step1_polls: receipt1.polls,
                            };
                        }
                        Poll::Pending => return Poll::Pending,
                    },
                    Self::Step2 {
                        timer2,
                        step1_polls,
                    } => match Pin::new(timer2).poll(cx) {
                        Poll::Ready(receipt2) => {
                            let outcome = CompositeOutcome {
                                step1_polls: *step1_polls,
                                step2_polls: receipt2.polls,
                                completed_at_ms: receipt2.completed_at_ms,
                            };
                            *self = Self::Done;
                            return Poll::Ready(outcome);
                        }
                        Poll::Pending => return Poll::Pending,
                    },
                    Self::Done => panic!("CompositeAsyncTask bị poll sau khi đã Ready"),
                }
            }
        }
    }

    /// `Future` đọc gói tin không chặn từ một socket đã đăng ký trong [`EpollReactor`].
    pub struct AsyncSocketReadFuture {
        reactor: Arc<EpollReactor>,
        token: EventToken,
        max_bytes: usize,
        polls: usize,
    }

    impl AsyncSocketReadFuture {
        pub fn new(reactor: Arc<EpollReactor>, token: EventToken, max_bytes: usize) -> Self {
            Self {
                reactor,
                token,
                max_bytes,
                polls: 0,
            }
        }

        pub fn poll_attempts(&self) -> usize {
            self.polls
        }
    }

    impl Future for AsyncSocketReadFuture {
        type Output = Result<Vec<u8>, RuntimeError>;

        fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
            self.polls += 1;
            match self
                .reactor
                .try_read(self.token, self.max_bytes, Some(cx.waker()))
            {
                Ok(bytes) => Poll::Ready(Ok(bytes)),
                Err(RuntimeError::WouldBlock) => Poll::Pending,
                Err(other) => Poll::Ready(Err(other)),
            }
        }
    }

    /// `Future` nhường CPU đúng 1 lượt cho bộ điều phối (giống `tokio::task::yield_now`).
    #[derive(Default)]
    pub struct YieldOnceFuture {
        yielded: bool,
    }

    impl YieldOnceFuture {
        pub fn new() -> Self {
            Self { yielded: false }
        }
    }

    impl Future for YieldOnceFuture {
        type Output = ();

        fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
            if self.yielded {
                Poll::Ready(())
            } else {
                self.yielded = true;
                cx.waker().wake_by_ref();
                Poll::Pending
            }
        }
    }

    /// Báo cáo từ một tác vụ xử lý luồng dài có tuân thủ ngân sách cộng tác.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct CoopSummary {
        pub processed: usize,
        pub yields: usize,
    }

    /// Tác vụ xử lý `total_items` liên tục nhưng tự động trả `Poll::Pending` + re-wake
    /// mỗi khi dùng hết [`CoopBudget`], bảo đảm công bằng với tác vụ anh em.
    pub struct CooperativeCounterTask {
        remaining: usize,
        processed: usize,
        budget: CoopBudget,
    }

    impl CooperativeCounterTask {
        pub fn new(total_items: usize, max_per_turn: usize) -> Result<Self, RuntimeError> {
            Ok(Self {
                remaining: total_items,
                processed: 0,
                budget: CoopBudget::new(max_per_turn)?,
            })
        }
    }

    impl Future for CooperativeCounterTask {
        type Output = CoopSummary;

        fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
            while self.remaining > 0 {
                if !self.budget.consume() {
                    self.budget.reset();
                    cx.waker().wake_by_ref();
                    return Poll::Pending;
                }
                self.remaining -= 1;
                self.processed += 1;
            }
            Poll::Ready(CoopSummary {
                processed: self.processed,
                yields: self.budget.yields_triggered(),
            })
        }
    }

    /// Bộ ghép hai `Future` độc lập (giống `tokio::join!`): chạy xen kẽ và hoàn tất khi cả hai xong.
    pub struct JoinTwo<A: Future, B: Future> {
        fut_a: Pin<Box<A>>,
        out_a: Option<A::Output>,
        fut_b: Pin<Box<B>>,
        out_b: Option<B::Output>,
    }

    impl<A: Future, B: Future> JoinTwo<A, B> {
        pub fn new(fut_a: A, fut_b: B) -> Self {
            Self {
                fut_a: Box::pin(fut_a),
                out_a: None,
                fut_b: Box::pin(fut_b),
                out_b: None,
            }
        }
    }

    impl<A: Future, B: Future> Future for JoinTwo<A, B>
    where
        A::Output: Unpin,
        B::Output: Unpin,
    {
        type Output = (A::Output, B::Output);

        fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
            let this = self.get_mut();
            if this.out_a.is_none()
                && let Poll::Ready(v) = this.fut_a.as_mut().poll(cx)
            {
                this.out_a = Some(v);
            }
            if this.out_b.is_none()
                && let Poll::Ready(v) = this.fut_b.as_mut().poll(cx)
            {
                this.out_b = Some(v);
            }
            if this.out_a.is_some() && this.out_b.is_some() {
                Poll::Ready((this.out_a.take().unwrap(), this.out_b.take().unwrap()))
            } else {
                Poll::Pending
            }
        }
    }

    /// Nhánh thắng cuộc trong [`SelectTwo`].
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum SelectOutcome<A, B> {
        First(A),
        Second(B),
    }

    /// Đua hai `Future` (giống `tokio::select!`): đổi thứ tự thăm dò công bằng theo mỗi lượt
    /// và tự động hủy (`Drop`) nhánh thua cuộc ngay khi một nhánh trả `Poll::Ready`.
    pub struct SelectTwo<A: Future, B: Future> {
        fut_a: Pin<Box<A>>,
        fut_b: Pin<Box<B>>,
        prefer_b_first: bool,
    }

    impl<A: Future, B: Future> SelectTwo<A, B> {
        pub fn new(fut_a: A, fut_b: B) -> Self {
            Self {
                fut_a: Box::pin(fut_a),
                fut_b: Box::pin(fut_b),
                prefer_b_first: false,
            }
        }
    }

    impl<A: Future, B: Future> Future for SelectTwo<A, B> {
        type Output = SelectOutcome<A::Output, B::Output>;

        fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
            let prefer_b = self.prefer_b_first;
            self.prefer_b_first = !prefer_b;

            if !prefer_b {
                if let Poll::Ready(a) = self.fut_a.as_mut().poll(cx) {
                    return Poll::Ready(SelectOutcome::First(a));
                }
                if let Poll::Ready(b) = self.fut_b.as_mut().poll(cx) {
                    return Poll::Ready(SelectOutcome::Second(b));
                }
            } else {
                if let Poll::Ready(b) = self.fut_b.as_mut().poll(cx) {
                    return Poll::Ready(SelectOutcome::Second(b));
                }
                if let Poll::Ready(a) = self.fut_a.as_mut().poll(cx) {
                    return Poll::Ready(SelectOutcome::First(a));
                }
            }
            Poll::Pending
        }
    }
}

pub mod runtime {
    use std::collections::VecDeque;
    use std::future::Future;
    use std::pin::{Pin, pin};
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex, Weak};
    use std::task::{Context, Poll, Wake, Waker};
    use std::thread::{self, Thread};

    use crate::reactor::EpollReactor;
    use crate::resource_model::RuntimeError;

    /// Thống kê thực thi của bộ chạy [`MiniTokioRuntime`].
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
    pub struct RuntimeMetrics {
        pub tasks_spawned: usize,
        pub tasks_completed: usize,
        pub total_polls: usize,
        pub waker_enqueues: usize,
        pub duplicate_wakes_suppressed: usize,
        pub epoll_wait_cycles: usize,
        pub clock_fast_forwards: usize,
    }

    struct JoinSlotState<T> {
        result: Option<Result<T, RuntimeError>>,
        waker: Option<Waker>,
    }

    struct JoinSlot<T> {
        inner: Mutex<JoinSlotState<T>>,
    }

    impl<T> JoinSlot<T> {
        fn new() -> Arc<Self> {
            Arc::new(Self {
                inner: Mutex::new(JoinSlotState {
                    result: None,
                    waker: None,
                }),
            })
        }

        fn complete(&self, value: Result<T, RuntimeError>) {
            let waker_to_wake = {
                let mut st = self.inner.lock().expect("join slot mutex không poisoned");
                if st.result.is_none() {
                    st.result = Some(value);
                }
                st.waker.take()
            }; // Nhả MutexGuard trước khi wake!
            if let Some(w) = waker_to_wake {
                w.wake();
            }
        }
    }

    /// Tay cầm chờ kết quả của một tác vụ bất đồng bộ đã `spawn` (tương tự `tokio::task::JoinHandle`).
    pub struct JoinHandle<T> {
        slot: Arc<JoinSlot<T>>,
    }

    impl<T> Future for JoinHandle<T> {
        type Output = Result<T, RuntimeError>;

        fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
            let mut st = self
                .slot
                .inner
                .lock()
                .expect("join slot mutex không poisoned");
            if let Some(res) = st.result.take() {
                Poll::Ready(res)
            } else {
                st.waker = Some(cx.waker().clone());
                Poll::Pending
            }
        }
    }

    struct JoinCancelGuard<T> {
        slot: Arc<JoinSlot<T>>,
        completed: bool,
    }

    impl<T> Drop for JoinCancelGuard<T> {
        fn drop(&mut self) {
            if !self.completed {
                self.slot.complete(Err(RuntimeError::TaskCancelled));
            }
        }
    }

    type BoxFuture = Pin<Box<dyn Future<Output = ()> + Send>>;
    type ReadyQueue = Mutex<VecDeque<Arc<TaskNode>>>;

    /// Nút tác vụ sống trên Heap, mang cờ `queued: AtomicBool` chống đẩy trùng vào hàng đợi.
    ///
    /// Cờ `queued` luôn được đặt về `false` **trước** khi gọi `poll()` để tránh bẫy
    /// *lost wakeup* nếu một luồng khác gọi `wake()` đúng trong lúc `poll()` đang chạy.
    pub struct TaskNode {
        future: Mutex<Option<BoxFuture>>,
        queued: AtomicBool,
        queue: Weak<ReadyQueue>,
        metrics: Arc<Mutex<RuntimeMetrics>>,
    }

    impl TaskNode {
        pub fn new_for_test(
            fut: BoxFuture,
            queue: &Arc<ReadyQueue>,
            metrics: Arc<Mutex<RuntimeMetrics>>,
        ) -> Arc<Self> {
            Arc::new(Self {
                future: Mutex::new(Some(fut)),
                queued: AtomicBool::new(false),
                queue: Arc::downgrade(queue),
                metrics,
            })
        }

        /// Đưa tác vụ vào hàng đợi sẵn sàng nếu chưa có mặt. Trả về `true` nếu thực sự đẩy vào.
        pub fn enqueue(self: &Arc<Self>) -> bool {
            let Some(queue_arc) = self.queue.upgrade() else {
                return false;
            };
            if self
                .queued
                .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
                .is_ok()
            {
                if let Ok(mut q) = queue_arc.lock() {
                    q.push_back(Arc::clone(self));
                }
                if let Ok(mut m) = self.metrics.lock() {
                    m.waker_enqueues += 1;
                }
                true
            } else {
                if let Ok(mut m) = self.metrics.lock() {
                    m.duplicate_wakes_suppressed += 1;
                }
                false
            }
        }

        pub fn is_queued(&self) -> bool {
            self.queued.load(Ordering::Acquire)
        }

        fn poll_once(self: &Arc<Self>) -> bool {
            // BẮT BUỘC: giải phóng cờ queued TRƯỚC khi gọi poll() để ngăn lost wakeup!
            self.queued.store(false, Ordering::Release);

            let mut fut_slot = self.future.lock().expect("task mutex không poisoned");
            let Some(mut fut) = fut_slot.take() else {
                return false;
            };
            drop(fut_slot); // Không giữ khóa khi poll!

            let waker = Waker::from(Arc::clone(self));
            let mut cx = Context::from_waker(&waker);
            match fut.as_mut().poll(&mut cx) {
                Poll::Ready(()) => true,
                Poll::Pending => {
                    let mut slot = self.future.lock().expect("task mutex không poisoned");
                    *slot = Some(fut);
                    false
                }
            }
        }
    }

    impl Wake for TaskNode {
        fn wake(self: Arc<Self>) {
            let _ = self.enqueue();
        }

        fn wake_by_ref(self: &Arc<Self>) {
            let _ = self.enqueue();
        }
    }

    /// Bộ đánh thức dựa trên luồng hệ điều hành (`Thread::unpark`), kèm bộ đếm số lần thức dậy.
    pub struct ThreadWaker {
        thread: Thread,
        wake_count: AtomicUsize,
    }

    impl ThreadWaker {
        pub fn current() -> Arc<Self> {
            Arc::new(Self {
                thread: thread::current(),
                wake_count: AtomicUsize::new(0),
            })
        }

        pub fn wake_count(&self) -> usize {
            self.wake_count.load(Ordering::Acquire)
        }
    }

    impl Wake for ThreadWaker {
        fn wake(self: Arc<Self>) {
            self.wake_count.fetch_add(1, Ordering::AcqRel);
            self.thread.unpark();
        }

        fn wake_by_ref(self: &Arc<Self>) {
            self.wake_count.fetch_add(1, Ordering::AcqRel);
            self.thread.unpark();
        }
    }

    /// Thực thi một `Future` đơn lẻ bằng cơ chế `thread::park()` thật trên OS Thread.
    ///
    /// Trả về cặp `(output, số_lần_poll)`. Khi `Future` trả `Poll::Pending`, luồng ngủ thực sự
    /// trên hệ điều hành cho tới khi `ThreadWaker` gọi `unpark()`, không quay vòng đốt CPU.
    pub fn block_on_thread_parked<F: Future>(future: F) -> (F::Output, usize) {
        let tw = ThreadWaker::current();
        let waker = Waker::from(Arc::clone(&tw));
        let mut cx = Context::from_waker(&waker);
        let mut pinned = pin!(future);

        let mut polls = 0;
        loop {
            polls += 1;
            match pinned.as_mut().poll(&mut cx) {
                Poll::Ready(out) => return (out, polls),
                Poll::Pending => thread::park(),
            }
        }
    }

    /// Động cơ bất đồng bộ đơn luồng (`current_thread` flavor) gắn liền [`EpollReactor`].
    pub struct MiniTokioRuntime {
        reactor: Arc<EpollReactor>,
        ready_queue: Arc<ReadyQueue>,
        metrics: Arc<Mutex<RuntimeMetrics>>,
    }

    impl MiniTokioRuntime {
        pub fn new(reactor: Arc<EpollReactor>) -> Self {
            Self {
                reactor,
                ready_queue: Arc::new(Mutex::new(VecDeque::new())),
                metrics: Arc::new(Mutex::new(RuntimeMetrics::default())),
            }
        }

        pub fn reactor(&self) -> &Arc<EpollReactor> {
            &self.reactor
        }

        pub fn metrics(&self) -> RuntimeMetrics {
            *self.metrics.lock().expect("metrics mutex không poisoned")
        }

        pub fn ready_queue(&self) -> &Arc<ReadyQueue> {
            &self.ready_queue
        }

        pub fn metrics_arc(&self) -> &Arc<Mutex<RuntimeMetrics>> {
            &self.metrics
        }

        /// Đưa một tác vụ mới lên Heap và xếp vào hàng đợi chạy của Runtime.
        pub fn spawn<F>(&self, fut: F) -> JoinHandle<F::Output>
        where
            F: Future + Send + 'static,
            F::Output: Send + 'static,
        {
            let slot = JoinSlot::new();
            let mut guard = JoinCancelGuard {
                slot: Arc::clone(&slot),
                completed: false,
            };
            let wrapped = async move {
                let output = fut.await;
                guard.completed = true;
                guard.slot.complete(Ok(output));
            };

            let node = Arc::new(TaskNode {
                future: Mutex::new(Some(Box::pin(wrapped))),
                queued: AtomicBool::new(false),
                queue: Arc::downgrade(&self.ready_queue),
                metrics: Arc::clone(&self.metrics),
            });
            {
                let mut m = self.metrics.lock().expect("metrics mutex không poisoned");
                m.tasks_spawned += 1;
            }
            let _ = node.enqueue();
            JoinHandle { slot }
        }

        /// Chạy toàn bộ tác vụ đang sẵn sàng và xử lý sự kiện `epoll_wait` hiện có (không tua đồng hồ).
        pub fn run_until_stalled(&self) -> usize {
            let mut polls_here = 0;
            loop {
                let next_task = {
                    let mut q = self.ready_queue.lock().expect("queue mutex không poisoned");
                    q.pop_front()
                };
                if let Some(task) = next_task {
                    polls_here += 1;
                    {
                        let mut m = self.metrics.lock().expect("metrics mutex không poisoned");
                        m.total_polls += 1;
                    }
                    if task.poll_once() {
                        let mut m = self.metrics.lock().expect("metrics mutex không poisoned");
                        m.tasks_completed += 1;
                    }
                    continue;
                }

                let events = self.reactor.epoll_wait(64);
                {
                    let mut m = self.metrics.lock().expect("metrics mutex không poisoned");
                    m.epoll_wait_cycles += 1;
                }
                if events.is_empty() && self.ready_queue.lock().unwrap().is_empty() {
                    break;
                }
            }
            polls_here
        }

        /// Thực thi tác vụ gốc `root` cùng mọi tác vụ nền đã `spawn` cho đến khi `root` xong.
        ///
        /// Tự động phối hợp giữa hàng đợi tác vụ sẵn sàng, `epoll_wait`, và tua đồng hồ ảo
        /// tới mốc hẹn giờ kế tiếp — hoàn tất tức thì, tất định 100% không bao giờ treo.
        pub fn block_on<F: Future>(&self, root: F) -> F::Output {
            let root_ready = Arc::new(AtomicBool::new(true));
            struct FlagWaker(Arc<AtomicBool>);
            impl Wake for FlagWaker {
                fn wake(self: Arc<Self>) {
                    self.0.store(true, Ordering::Release);
                }
                fn wake_by_ref(self: &Arc<Self>) {
                    self.0.store(true, Ordering::Release);
                }
            }

            let root_waker = Waker::from(Arc::new(FlagWaker(Arc::clone(&root_ready))));
            let mut root_cx = Context::from_waker(&root_waker);
            let mut pinned_root = pin!(root);

            loop {
                if root_ready.swap(false, Ordering::AcqRel) {
                    {
                        let mut m = self.metrics.lock().expect("metrics mutex không poisoned");
                        m.total_polls += 1;
                    }
                    if let Poll::Ready(val) = pinned_root.as_mut().poll(&mut root_cx) {
                        return val;
                    }
                }

                let _ = self.run_until_stalled();
                if root_ready.load(Ordering::Acquire) {
                    continue;
                }

                if self.reactor.advance_clock_to_next_timer().is_some() {
                    let mut m = self.metrics.lock().expect("metrics mutex không poisoned");
                    m.clock_fast_forwards += 1;
                    continue;
                }

                if self.ready_queue.lock().unwrap().is_empty()
                    && !root_ready.load(Ordering::Acquire)
                {
                    panic!(
                        "Deadlock: root future đang Pending nhưng không còn timer hay I/O nào chờ đánh thức"
                    );
                }
            }
        }
    }

    /// Tác vụ đơn giản trong mô phỏng bộ lập lịch cắp việc đa nhân.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct WorkItem {
        pub task_id: u64,
        pub origin_worker: usize,
    }

    struct WorkerLocalQueue {
        lifo_slot: Option<WorkItem>,
        local: VecDeque<WorkItem>,
        executed_ids: Vec<u64>,
        lifo_hits: usize,
        steals_succeeded: usize,
        global_fetches: usize,
        ticks: u64,
    }

    impl WorkerLocalQueue {
        fn new() -> Self {
            Self {
                lifo_slot: None,
                local: VecDeque::new(),
                executed_ids: Vec::new(),
                lifo_hits: 0,
                steals_succeeded: 0,
                global_fetches: 0,
                ticks: 0,
            }
        }
    }

    /// Báo cáo tổng kết sau khi bộ lập lịch cắp việc xử lý xong toàn bộ tác vụ.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct SchedulerReport {
        pub executed_per_worker: Vec<Vec<u64>>,
        pub total_executed: usize,
        pub total_steals: usize,
        pub total_lifo_hits: usize,
        pub total_global_fetches: usize,
    }

    /// Bộ lập lịch cắp việc đa nhân mô phỏng thuật toán điều phối của Tokio:
    /// - Ô nóng `lifo_slot` tăng tỷ lệ trúng bộ nhớ đệm L1/L2 cho cặp tác vụ liên thông.
    /// - Kiểm tra `global_queue` định kỳ mỗi `global_queue_interval` nhịp (Tokio mặc định `61`).
    /// - Chủ nhân lấy việc ở cuối (`pop_back` — LIFO), kẻ cắp lấy nửa đầu (`pop_front` — FIFO).
    pub struct WorkStealingScheduler {
        workers: Vec<WorkerLocalQueue>,
        global_queue: VecDeque<WorkItem>,
        global_queue_interval: u64,
    }

    impl WorkStealingScheduler {
        pub fn new(num_workers: usize, global_queue_interval: u64) -> Result<Self, RuntimeError> {
            if num_workers == 0 {
                return Err(RuntimeError::InvalidConfig("số nhân công nhân phải >= 1"));
            }
            if global_queue_interval == 0 {
                return Err(RuntimeError::InvalidConfig(
                    "chu kỳ kiểm tra hàng đợi toàn cục phải >= 1",
                ));
            }
            let workers = (0..num_workers).map(|_| WorkerLocalQueue::new()).collect();
            Ok(Self {
                workers,
                global_queue: VecDeque::new(),
                global_queue_interval,
            })
        }

        pub fn inject_global(&mut self, task_id: u64) {
            self.global_queue.push_back(WorkItem {
                task_id,
                origin_worker: usize::MAX,
            });
        }

        pub fn spawn_local(
            &mut self,
            worker_idx: usize,
            task_id: u64,
            allow_lifo: bool,
        ) -> Result<(), RuntimeError> {
            let worker = self
                .workers
                .get_mut(worker_idx)
                .ok_or(RuntimeError::InvalidConfig("chỉ số worker vượt giới hạn"))?;
            let item = WorkItem {
                task_id,
                origin_worker: worker_idx,
            };
            if allow_lifo {
                if let Some(evicted) = worker.lifo_slot.replace(item) {
                    worker.local.push_back(evicted);
                }
            } else {
                worker.local.push_back(item);
            }
            Ok(())
        }

        /// Thực hiện 1 bước điều phối trên nhân `worker_idx`.
        pub fn step_worker(&mut self, worker_idx: usize) -> Option<WorkItem> {
            let num_workers = self.workers.len();
            let interval = self.global_queue_interval;

            let chosen = {
                let w = &mut self.workers[worker_idx];
                w.ticks += 1;

                if w.ticks.is_multiple_of(interval) {
                    if let Some(g) = self.global_queue.pop_front() {
                        w.global_fetches += 1;
                        Some(g)
                    } else if let Some(item) = w.lifo_slot.take() {
                        w.lifo_hits += 1;
                        Some(item)
                    } else {
                        w.local.pop_back()
                    }
                } else if let Some(item) = w.lifo_slot.take() {
                    w.lifo_hits += 1;
                    Some(item)
                } else if let Some(item) = w.local.pop_back() {
                    Some(item)
                } else if let Some(g) = self.global_queue.pop_front() {
                    w.global_fetches += 1;
                    Some(g)
                } else {
                    None
                }
            };

            if let Some(item) = chosen {
                self.workers[worker_idx].executed_ids.push(item.task_id);
                return Some(item);
            }

            // Hàng đợi cục bộ và toàn cục đều rỗng -> đi cắp một nửa hàng đợi từ nhân bận nhất!
            let mut victim_idx = None;
            let mut max_len = 0;
            for offset in 1..num_workers {
                let peer = (worker_idx + offset) % num_workers;
                let peer_len = self.workers[peer].local.len();
                if peer_len > max_len {
                    max_len = peer_len;
                    victim_idx = Some(peer);
                }
            }

            let v_idx = victim_idx?;
            let steal_count = max_len.div_ceil(2);
            let mut stolen = VecDeque::with_capacity(steal_count);
            for _ in 0..steal_count {
                if let Some(item) = self.workers[v_idx].local.pop_front() {
                    stolen.push_back(item);
                }
            }

            let first = stolen.pop_front()?;
            let w = &mut self.workers[worker_idx];
            w.steals_succeeded += 1;
            w.local.extend(stolen);
            w.executed_ids.push(first.task_id);
            Some(first)
        }

        pub fn worker_local_len(&self, worker_idx: usize) -> usize {
            self.workers
                .get(worker_idx)
                .map(|w| w.local.len() + usize::from(w.lifo_slot.is_some()))
                .unwrap_or(0)
        }

        /// Chạy tuần tự luân phiên các nhân cho tới khi toàn bộ hàng đợi trống sạch.
        pub fn run_all_deterministic(&mut self) -> SchedulerReport {
            let n = self.workers.len();
            loop {
                let mut progressed = false;
                for i in 0..n {
                    if self.step_worker(i).is_some() {
                        progressed = true;
                    }
                }
                if !progressed {
                    break;
                }
            }

            let executed_per_worker: Vec<Vec<u64>> = self
                .workers
                .iter()
                .map(|w| w.executed_ids.clone())
                .collect();
            let total_executed = executed_per_worker.iter().map(Vec::len).sum();
            let total_steals = self.workers.iter().map(|w| w.steals_succeeded).sum();
            let total_lifo_hits = self.workers.iter().map(|w| w.lifo_hits).sum();
            let total_global_fetches = self.workers.iter().map(|w| w.global_fetches).sum();

            SchedulerReport {
                executed_per_worker,
                total_executed,
                total_steals,
                total_lifo_hits,
                total_global_fetches,
            }
        }
    }
}

pub use crate::futures::{
    AsyncSocketReadFuture, AsyncTimerFuture, CompositeAsyncTask, CompositeOutcome, CoopSummary,
    CooperativeCounterTask, JoinTwo, SelectOutcome, SelectTwo, TimerReceipt, YieldOnceFuture,
};
pub use crate::reactor::{
    Clock, EpollReactor, EventToken, Interest, IoEvent, ReactorStats, TimerRegistration,
    TriggerMode, VirtualClock,
};
pub use crate::resource_model::{
    CapacityComparison, CoopBudget, RuntimeError, WorkloadCapacitySpec,
};
pub use crate::runtime::{
    JoinHandle, MiniTokioRuntime, RuntimeMetrics, SchedulerReport, TaskNode, ThreadWaker, WorkItem,
    WorkStealingScheduler, block_on_thread_parked,
};

use std::sync::Arc;

/// Kịch bản trình diễn đầu-cuối kiểm chứng toàn bộ kiến trúc Chương 49 một cách tất định.
pub fn run_demo() -> Result<(), RuntimeError> {
    println!("=========================================================================");
    println!("  CHƯƠNG 49: ĐỘNG CƠ BẤT ĐỒNG BỘ TOKIO, EPOLL & WORK-STEALING RUNTIME  ");
    println!("=========================================================================");

    // 1. Phân tích bài toán C100K (100,000 kết nối đồng thời)
    let task_size = std::mem::size_of::<CompositeAsyncTask>();
    let cap = WorkloadCapacitySpec {
        target_connections: 100_000,
        os_virtual_stack_bytes: 2 * 1024 * 1024,
        os_committed_ram_per_thread_bytes: 64 * 1024,
        task_state_machine_bytes: task_size,
        runtime_task_header_bytes: 128,
        available_ram_bytes: 256 * 1024 * 1024,
    }
    .evaluate()?;
    println!(
        "\n[1] C100K Memory Model: OS Thread committed = {} MiB (fit={}) | Async Tasks = {} MiB (fit={}, tiết kiệm {}x) | CompositeAsyncTask = {} B",
        cap.os_total_committed_bytes / (1024 * 1024),
        cap.os_fits_physical_ram,
        cap.async_total_bytes / (1024 * 1024),
        cap.async_fits_physical_ram,
        cap.memory_saving_ratio,
        task_size
    );

    // 2. Mô phỏng Epoll Level-Triggered vs Edge-Triggered và AsyncSocketReadFuture
    let reactor = EpollReactor::new(1_000);
    let sock_et = EventToken(10);
    reactor.epoll_ctl_add(sock_et, Interest::READABLE, TriggerMode::EdgeTriggered)?;
    reactor.push_kernel_rx(sock_et, b"HELLO_EPOLL_ET")?;
    let ev1 = reactor.epoll_wait(8);
    let partial = reactor.try_read(sock_et, 5, None)?;
    let ev2 = reactor.epoll_wait(8); // Edge-triggered: không báo lại dù vẫn còn 9 byte!
    let rest = reactor.drain_until_would_block(sock_et, 4)?;
    println!(
        "[2] Epoll Edge-Triggered: lần wait #1 = {} sự kiện, đọc dở {:?}, wait #2 = {} sự kiện (đã xóa sườn), rút cạn phần dư = {:?}",
        ev1.len(),
        String::from_utf8_lossy(&partial),
        ev2.len(),
        String::from_utf8_lossy(&rest)
    );

    // 3. MiniTokioRuntime chạy đồng thời spawn, JoinTwo, SelectTwo hủy timer, và CoopBudget
    let rt = MiniTokioRuntime::new(Arc::clone(&reactor));
    let sock_io = EventToken(20);
    reactor.epoll_ctl_add(sock_io, Interest::READABLE, TriggerMode::EdgeTriggered)?;

    let r_sender = Arc::clone(&reactor);
    let producer = rt.spawn(async move {
        let _ = AsyncTimerFuture::after(Arc::clone(&r_sender), 25).await;
        r_sender
            .push_kernel_rx(sock_io, b"PONG_FROM_KERNEL")
            .expect("đẩy gói tin vào socket hợp lệ");
    });

    let consumer = rt.spawn(AsyncSocketReadFuture::new(
        Arc::clone(&reactor),
        sock_io,
        64,
    ));
    let coop = rt.spawn(CooperativeCounterTask::new(300, 128)?);

    let root_result = rt.block_on(async {
        let seq = CompositeAsyncTask::new(Arc::clone(&reactor), 30, 40).await;
        let raced = SelectTwo::new(
            AsyncTimerFuture::after(Arc::clone(&reactor), 15),
            AsyncTimerFuture::after(Arc::clone(&reactor), 9_999),
        )
        .await;
        let joined = JoinTwo::new(
            AsyncTimerFuture::after(Arc::clone(&reactor), 10),
            AsyncTimerFuture::after(Arc::clone(&reactor), 20),
        )
        .await;
        let _ = producer.await;
        let pkt = consumer.await.expect("consumer không bị hủy");
        let coop_sum = coop.await.expect("coop task xong");
        (seq, raced, joined, pkt, coop_sum)
    });

    let m = rt.metrics();
    let rs = reactor.stats();
    println!(
        "[3] MiniTokioRuntime: Composite xong @ {} ms | Join xong @ {} ms | Socket đọc {:?} | Coop yields={} | Timers cancelled={} | Polls={}",
        root_result.0.completed_at_ms,
        root_result.2.1.completed_at_ms,
        String::from_utf8_lossy(&root_result.3.unwrap()),
        root_result.4.yields,
        rs.timers_cancelled,
        m.total_polls
    );

    // 4. WorkStealingScheduler cân bằng tải từ 1 nhân quá tải sang 4 nhân
    let mut sched = WorkStealingScheduler::new(4, 61)?;
    for id in 1..=12 {
        sched.spawn_local(0, id, false)?;
    }
    sched.inject_global(999);
    let report = sched.run_all_deterministic();
    println!(
        "[4] Work-Stealing (4 workers): tổng đã chạy = {} tác vụ | số lần cắp việc = {} | phân bổ = {:?}",
        report.total_executed,
        report.total_steals,
        report
            .executed_per_worker
            .iter()
            .map(Vec::len)
            .collect::<Vec<_>>()
    );

    Ok(())
}

fn main() {
    if let Err(err) = run_demo() {
        eprintln!("Lỗi động cơ bất đồng bộ ch49: {err}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};
    use std::task::{Context, Poll, Wake, Waker};

    struct CountingWaker(AtomicUsize);
    impl Wake for CountingWaker {
        fn wake(self: Arc<Self>) {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }

    #[test]
    fn capacity_model_rejects_zero_inputs_and_computes_savings() {
        let bad = WorkloadCapacitySpec {
            target_connections: 0,
            os_virtual_stack_bytes: 2 * 1024 * 1024,
            os_committed_ram_per_thread_bytes: 64 * 1024,
            task_state_machine_bytes: 256,
            runtime_task_header_bytes: 128,
            available_ram_bytes: 1024 * 1024,
        };
        assert!(matches!(
            bad.evaluate(),
            Err(RuntimeError::InvalidConfig(_))
        ));

        let c100k = WorkloadCapacitySpec {
            target_connections: 100_000,
            os_virtual_stack_bytes: 2 * 1024 * 1024,
            os_committed_ram_per_thread_bytes: 64 * 1024,
            task_state_machine_bytes: 256,
            runtime_task_header_bytes: 128,
            available_ram_bytes: 256 * 1024 * 1024,
        }
        .evaluate()
        .unwrap();
        assert!(!c100k.os_fits_physical_ram);
        assert!(c100k.async_fits_physical_ram);
        assert!(c100k.memory_saving_ratio > 100);
    }

    #[test]
    fn coop_budget_rejects_zero_and_triggers_yield_on_exhaustion() {
        assert!(matches!(
            CoopBudget::new(0),
            Err(RuntimeError::InvalidConfig(_))
        ));
        let mut b = CoopBudget::new(3).unwrap();
        assert!(b.consume());
        assert!(b.consume());
        assert!(b.consume());
        assert!(!b.consume());
        assert_eq!(b.yields_triggered(), 1);
        b.reset();
        assert_eq!(b.remaining(), 3);
        assert!(b.consume());
    }

    #[test]
    fn virtual_clock_advances_monotonically_and_rejects_overflow() {
        let clock = VirtualClock::new(100);
        assert_eq!(clock.advance_by(50).unwrap(), 150);
        assert_eq!(clock.advance_to(120), 150);
        assert_eq!(clock.advance_to(200), 200);
        assert_eq!(clock.advance_by(u64::MAX), Err(RuntimeError::ClockOverflow));
    }

    #[test]
    fn epoll_ctl_add_mod_del_lifecycle_and_error_bounds() {
        let reactor = EpollReactor::new(0);
        let tok = EventToken(7);

        reactor
            .epoll_ctl_add(tok, Interest::READABLE, TriggerMode::EdgeTriggered)
            .unwrap();
        assert_eq!(
            reactor.epoll_ctl_add(tok, Interest::READABLE, TriggerMode::EdgeTriggered),
            Err(RuntimeError::DuplicateToken(7))
        );

        reactor
            .epoll_ctl_mod(tok, Interest::BOTH, TriggerMode::LevelTriggered)
            .unwrap();
        reactor.epoll_ctl_del(tok).unwrap();
        assert_eq!(
            reactor.epoll_ctl_del(tok),
            Err(RuntimeError::UnknownToken(7))
        );
        assert_eq!(
            reactor.epoll_ctl_mod(tok, Interest::READABLE, TriggerMode::LevelTriggered),
            Err(RuntimeError::UnknownToken(7))
        );
    }

    #[test]
    fn epoll_level_triggered_keeps_firing_until_buffer_drained() {
        let reactor = EpollReactor::new(0);
        let tok = EventToken(1);
        reactor
            .epoll_ctl_add(tok, Interest::READABLE, TriggerMode::LevelTriggered)
            .unwrap();
        reactor.push_kernel_rx(tok, b"ABCDEF").unwrap();

        let e1 = reactor.epoll_wait(8);
        assert_eq!(e1.len(), 1);
        assert_eq!(reactor.try_read(tok, 2, None).unwrap(), b"AB");

        // LevelTriggered: vẫn còn "CDEF" -> epoll_wait tiếp tục báo!
        let e2 = reactor.epoll_wait(8);
        assert_eq!(e2.len(), 1);

        assert_eq!(reactor.drain_until_would_block(tok, 4).unwrap(), b"CDEF");
        assert!(reactor.epoll_wait(8).is_empty());
    }

    #[test]
    fn epoll_edge_triggered_starvation_vs_drain_until_would_block() {
        let reactor = EpollReactor::new(0);
        let tok = EventToken(2);
        reactor
            .epoll_ctl_add(tok, Interest::READABLE, TriggerMode::EdgeTriggered)
            .unwrap();
        reactor.push_kernel_rx(tok, b"12345678").unwrap();

        assert_eq!(reactor.epoll_wait(8).len(), 1);
        // Lỗi kinh điển với EPOLLET: chỉ đọc 3 byte rồi quay lại epoll_wait!
        assert_eq!(reactor.try_read(tok, 3, None).unwrap(), b"123");
        assert!(
            reactor.epoll_wait(8).is_empty(),
            "EdgeTriggered không phát lại dù còn 5 byte nếu chưa có sườn mới!"
        );

        // Phải rút cạn tới WouldBlock để không bỏ sót dữ liệu
        assert_eq!(reactor.drain_until_would_block(tok, 2).unwrap(), b"45678");
        assert_eq!(
            reactor.try_read(tok, 2, None),
            Err(RuntimeError::WouldBlock)
        );

        // Gói mới đến tạo sườn mới -> báo lại đúng 1 lần
        reactor.push_kernel_rx(tok, b"90").unwrap();
        assert_eq!(reactor.epoll_wait(8).len(), 1);
    }

    #[test]
    fn epoll_ctl_mod_rearms_edge_when_data_buffered() {
        let reactor = EpollReactor::new(0);
        let tok = EventToken(3);
        reactor
            .epoll_ctl_add(tok, Interest::READABLE, TriggerMode::EdgeTriggered)
            .unwrap();
        reactor.push_kernel_rx(tok, b"DATA").unwrap();
        assert_eq!(reactor.epoll_wait(4).len(), 1);
        assert!(reactor.epoll_wait(4).is_empty());

        // EPOLL_CTL_MOD nạp lại sườn nếu đệm vẫn đang có dữ liệu
        reactor
            .epoll_ctl_mod(tok, Interest::READABLE, TriggerMode::EdgeTriggered)
            .unwrap();
        assert_eq!(reactor.epoll_wait(4).len(), 1);
    }

    #[test]
    fn reactor_drops_mutex_before_invoking_waker_preventing_deadlock() {
        struct ReentrantReactorWaker {
            reactor: Arc<EpollReactor>,
            observed_now_ms: Mutex<Option<u64>>,
        }
        impl Wake for ReentrantReactorWaker {
            fn wake(self: Arc<Self>) {
                // Nếu reactor vẫn đang giữ Mutex khi gọi wake(), lời gọi now_ms/stats sẽ deadlock!
                let stats = self.reactor.stats();
                let _ = stats.waker_notifications;
                *self.observed_now_ms.lock().unwrap() = Some(self.reactor.now_ms());
            }
        }

        let reactor = EpollReactor::new(42);
        let tok = EventToken(9);
        reactor
            .epoll_ctl_add(tok, Interest::READABLE, TriggerMode::EdgeTriggered)
            .unwrap();

        let reentrant = Arc::new(ReentrantReactorWaker {
            reactor: Arc::clone(&reactor),
            observed_now_ms: Mutex::new(None),
        });
        let waker = Waker::from(Arc::clone(&reentrant));
        assert_eq!(
            reactor.try_read(tok, 8, Some(&waker)),
            Err(RuntimeError::WouldBlock)
        );

        reactor.push_kernel_rx(tok, b"WAKE").unwrap();
        assert_eq!(*reentrant.observed_now_ms.lock().unwrap(), Some(42));
    }

    #[test]
    fn reactor_deduplicates_identical_wakers_via_will_wake() {
        let reactor = EpollReactor::new(0);
        let tok = EventToken(11);
        reactor
            .epoll_ctl_add(tok, Interest::READABLE, TriggerMode::EdgeTriggered)
            .unwrap();

        let counter = Arc::new(CountingWaker(AtomicUsize::new(0)));
        let waker = Waker::from(Arc::clone(&counter));
        assert_eq!(
            reactor.try_read(tok, 8, Some(&waker)),
            Err(RuntimeError::WouldBlock)
        );
        assert_eq!(
            reactor.try_read(tok, 8, Some(&waker)),
            Err(RuntimeError::WouldBlock)
        );
        assert_eq!(reactor.stats().waker_dedup_skipped, 1);

        let fut = AsyncTimerFuture::after(Arc::clone(&reactor), 50);
        let mut cx = Context::from_waker(&waker);
        let mut pinned = std::pin::pin!(fut);
        assert!(pinned.as_mut().poll(&mut cx).is_pending());
        assert!(pinned.as_mut().poll(&mut cx).is_pending());
        assert_eq!(reactor.stats().waker_dedup_skipped, 2);
    }

    #[test]
    fn async_timer_future_wakes_and_reports_exact_virtual_time() {
        let reactor = EpollReactor::new(1_000);
        let counter = Arc::new(CountingWaker(AtomicUsize::new(0)));
        let waker = Waker::from(Arc::clone(&counter));
        let mut cx = Context::from_waker(&waker);

        let mut timer = AsyncTimerFuture::after(Arc::clone(&reactor), 50);
        assert!(std::pin::Pin::new(&mut timer).poll(&mut cx).is_pending());
        assert_eq!(reactor.pending_timer_count(), 1);

        // Chưa tới 1_050ms -> không đánh thức
        assert_eq!(reactor.advance_clock_by(49).unwrap(), 0);
        assert_eq!(counter.0.load(Ordering::SeqCst), 0);

        // Đúng 1_050ms -> đánh thức ngay
        assert_eq!(reactor.advance_clock_by(1).unwrap(), 1);
        assert_eq!(counter.0.load(Ordering::SeqCst), 1);

        match std::pin::Pin::new(&mut timer).poll(&mut cx) {
            Poll::Ready(receipt) => {
                assert_eq!(receipt.deadline_ms, 1_050);
                assert_eq!(receipt.completed_at_ms, 1_050);
                assert_eq!(receipt.polls, 2);
            }
            Poll::Pending => panic!("timer phải Ready sau khi vượt deadline"),
        }
    }

    #[test]
    fn dropped_timer_in_select_cancels_reactor_registration() {
        let reactor = EpollReactor::new(0);
        let rt = MiniTokioRuntime::new(Arc::clone(&reactor));

        let winner = rt.block_on(SelectTwo::new(
            AsyncTimerFuture::after(Arc::clone(&reactor), 10),
            AsyncTimerFuture::after(Arc::clone(&reactor), 5_000),
        ));

        match winner {
            SelectOutcome::First(receipt) => assert_eq!(receipt.completed_at_ms, 10),
            SelectOutcome::Second(_) => panic!("nhánh 10ms phải thắng nhánh 5000ms"),
        }
        // Nhánh thua 5000ms đã bị Drop -> tự hủy timer khỏi reactor
        assert_eq!(reactor.pending_timer_count(), 0);
        assert_eq!(reactor.stats().timers_cancelled, 1);
    }

    #[test]
    #[should_panic(expected = "CompositeAsyncTask bị poll sau khi đã Ready")]
    fn composite_task_runs_steps_sequentially_and_panics_after_done() {
        let reactor = EpollReactor::new(0);
        let rt = MiniTokioRuntime::new(Arc::clone(&reactor));
        let mut task = CompositeAsyncTask::new(Arc::clone(&reactor), 30, 40);

        let outcome = rt.block_on(&mut task);
        assert_eq!(outcome.completed_at_ms, 70);
        assert_eq!(outcome.step1_polls, 2);
        assert_eq!(outcome.step2_polls, 2);

        // Poll lại sau khi Done phải panic đúng hợp đồng Future
        let waker = Waker::from(Arc::new(CountingWaker(AtomicUsize::new(0))));
        let mut cx = Context::from_waker(&waker);
        let _ = std::pin::Pin::new(&mut task).poll(&mut cx);
    }

    #[test]
    fn async_socket_read_future_wakes_on_kernel_packet_arrival() {
        let reactor = EpollReactor::new(0);
        let tok = EventToken(55);
        reactor
            .epoll_ctl_add(tok, Interest::READABLE, TriggerMode::EdgeTriggered)
            .unwrap();
        let rt = MiniTokioRuntime::new(Arc::clone(&reactor));

        let read_handle = rt.spawn(AsyncSocketReadFuture::new(Arc::clone(&reactor), tok, 32));
        // Lần chạy đầu: socket chưa có dữ liệu -> treo Pending & đăng ký waker
        rt.run_until_stalled();
        assert_eq!(rt.metrics().tasks_completed, 0);

        // Đẩy gói tin vào kernel -> tự đánh thức consumer!
        reactor.push_kernel_rx(tok, b"TOKIO_RX_OK").unwrap();
        let bytes = rt.block_on(read_handle).unwrap().unwrap();
        assert_eq!(bytes, b"TOKIO_RX_OK");
        assert_eq!(rt.metrics().tasks_completed, 1);
    }

    #[test]
    fn join_two_overlaps_timers_in_max_duration_not_sum() {
        let reactor = EpollReactor::new(100);
        let rt = MiniTokioRuntime::new(Arc::clone(&reactor));

        let (a, b) = rt.block_on(JoinTwo::new(
            AsyncTimerFuture::after(Arc::clone(&reactor), 30),
            AsyncTimerFuture::after(Arc::clone(&reactor), 70),
        ));
        assert_eq!(a.completed_at_ms, 130);
        assert_eq!(b.completed_at_ms, 170);
        // Nếu chạy tuần tự sẽ là 200ms, nhờ join! song song thời gian chỉ là 100 + max(30, 70) = 170ms!
        assert_eq!(reactor.now_ms(), 170);
    }

    #[test]
    fn select_two_fairly_picks_winner_and_cancels_loser() {
        let reactor = EpollReactor::new(0);
        let rt = MiniTokioRuntime::new(Arc::clone(&reactor));

        // Cả 2 cùng Ready ngay lập tức: lượt poll đầu kiểm nhánh A, nhưng dùng Join/Select trực tiếp
        let mut sel = SelectTwo::new(async { 11u32 }, async { 22u32 });
        let res = rt.block_on(&mut sel);
        assert_eq!(res, SelectOutcome::First(11));

        // Đảm bảo prefer_b_first đổi luân phiên ở SelectTwo khi cả hai Pending ban đầu
        let mut sel_pending = SelectTwo::new(YieldOnceFuture::new(), async { 99u32 });
        assert_eq!(rt.block_on(&mut sel_pending), SelectOutcome::Second(99));
    }

    #[test]
    fn cooperative_counter_yields_and_prevents_sibling_starvation() {
        let reactor = EpollReactor::new(0);
        let rt = MiniTokioRuntime::new(Arc::clone(&reactor));
        let trace = Arc::new(Mutex::new(Vec::new()));

        let t1 = Arc::clone(&trace);
        let heavy = rt.spawn(async move {
            t1.lock().unwrap().push("heavy_start");
            let summary = CooperativeCounterTask::new(10, 4).unwrap().await;
            t1.lock().unwrap().push("heavy_end");
            summary
        });

        let t2 = Arc::clone(&trace);
        let sibling = rt.spawn(async move {
            t2.lock().unwrap().push("sibling_ran_between_yields");
        });

        let (summary, ()) =
            rt.block_on(async move { (heavy.await.unwrap(), sibling.await.unwrap()) });
        assert_eq!(summary.processed, 10);
        assert_eq!(summary.yields, 2); // 10 items với budget 4 -> yield ở item 4 và item 8!

        let log = trace.lock().unwrap();
        let pos_sibling = log
            .iter()
            .position(|&s| s == "sibling_ran_between_yields")
            .unwrap();
        let pos_heavy_end = log.iter().position(|&s| s == "heavy_end").unwrap();
        assert!(
            pos_sibling < pos_heavy_end,
            "tác vụ anh em phải được chạy xen kẽ trước khi heavy kết thúc: {log:?}"
        );
    }

    #[test]
    fn runtime_spawn_and_join_handle_deliver_typed_outputs() {
        let reactor = EpollReactor::new(0);
        let rt = MiniTokioRuntime::new(Arc::clone(&reactor));

        let h1 = rt.spawn(async { 21 * 2 });
        let h2 = rt.spawn(async { "rust-2024".to_string() });

        let (num, text) = rt.block_on(async move { (h1.await.unwrap(), h2.await.unwrap()) });
        assert_eq!(num, 42);
        assert_eq!(text, "rust-2024");
    }

    #[test]
    fn task_node_deduplicates_multiple_wakes_before_poll() {
        let queue = Arc::new(Mutex::new(VecDeque::new()));
        let metrics = Arc::new(Mutex::new(RuntimeMetrics::default()));
        let node = TaskNode::new_for_test(Box::pin(async {}), &queue, Arc::clone(&metrics));

        let waker = Waker::from(Arc::clone(&node));
        // Đánh thức 5 lần liên tiếp trước khi executor kịp lấy ra khỏi hàng đợi
        for _ in 0..5 {
            waker.wake_by_ref();
        }

        assert_eq!(queue.lock().unwrap().len(), 1);
        let m = *metrics.lock().unwrap();
        assert_eq!(m.waker_enqueues, 1);
        assert_eq!(m.duplicate_wakes_suppressed, 4);
    }

    #[test]
    fn task_node_clears_queued_before_poll_avoiding_lost_wakeup() {
        use std::future::Future;
        use std::pin::Pin;

        struct SelfWakeOnce(bool);
        impl Future for SelfWakeOnce {
            type Output = ();
            fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
                if self.0 {
                    Poll::Ready(())
                } else {
                    self.0 = true;
                    // Gọi wake ngay BÊN TRONG poll()! Nếu queued chưa xóa trước poll(),
                    // wake() này sẽ bị bỏ qua -> lost wakeup vĩnh viễn!
                    cx.waker().wake_by_ref();
                    Poll::Pending
                }
            }
        }

        let reactor = EpollReactor::new(0);
        let rt = MiniTokioRuntime::new(reactor);
        let h = rt.spawn(SelfWakeOnce(false));
        assert_eq!(rt.block_on(h), Ok(()));
        assert_eq!(rt.metrics().waker_enqueues, 2);
        assert_eq!(rt.metrics().duplicate_wakes_suppressed, 0);
    }

    #[test]
    fn join_handle_reports_task_cancelled_when_runtime_dropped_early() {
        let reactor = EpollReactor::new(0);
        let handle = {
            let rt = MiniTokioRuntime::new(Arc::clone(&reactor));
            rt.spawn(async { 123u32 })
            // `rt` bị drop trước khi kịp chạy `ready_queue` -> JoinCancelGuard báo TaskCancelled!
        };

        let probe_rt = MiniTokioRuntime::new(reactor);
        assert_eq!(probe_rt.block_on(handle), Err(RuntimeError::TaskCancelled));
    }

    #[test]
    fn work_stealing_scheduler_rejects_invalid_config() {
        assert!(matches!(
            WorkStealingScheduler::new(0, 61),
            Err(RuntimeError::InvalidConfig(_))
        ));
        assert!(matches!(
            WorkStealingScheduler::new(4, 0),
            Err(RuntimeError::InvalidConfig(_))
        ));
    }

    #[test]
    fn work_stealing_scheduler_steals_half_queue_from_busy_worker() {
        let mut sched = WorkStealingScheduler::new(3, 61).unwrap();
        // Chất 8 tác vụ vào riêng worker 0 (allow_lifo = false)
        for id in 1..=8 {
            sched.spawn_local(0, id, false).unwrap();
        }
        assert_eq!(sched.worker_local_len(0), 8);
        assert_eq!(sched.worker_local_len(1), 0);

        // Worker 0 lấy 1 tác vụ từ cuối (LIFO -> id 8), còn 7 tác vụ [1..=7]
        let w0 = sched.step_worker(0).unwrap();
        assert_eq!(w0.task_id, 8);

        // Worker 1 đang rỗi -> cắp ceil(7/2) = 4 tác vụ từ ĐẦU (FIFO) của worker 0: [1, 2, 3, 4],
        // thực thi ngay id 1 và giữ [2, 3, 4] vào hàng đợi cục bộ của mình!
        let w1 = sched.step_worker(1).unwrap();
        assert_eq!(w1.task_id, 1);
        assert_eq!(sched.worker_local_len(0), 3); // còn [5, 6, 7]
        assert_eq!(sched.worker_local_len(1), 3); // còn [2, 3, 4]

        let report = sched.run_all_deterministic();
        assert_eq!(report.total_executed, 8);
        assert!(report.total_steals >= 1);
    }

    #[test]
    fn work_stealing_scheduler_respects_global_queue_interval_and_lifo_eviction() {
        let mut sched = WorkStealingScheduler::new(1, 2).unwrap();
        sched.inject_global(999);
        sched.spawn_local(0, 10, true).unwrap();
        sched.spawn_local(0, 20, true).unwrap(); // Đẩy 10 từ lifo_slot xuống local queue!

        // Nhịp 1: lấy lifo_slot (20)
        assert_eq!(sched.step_worker(0).unwrap().task_id, 20);
        // Nhịp 2 (ticks % 2 == 0): ưu tiên kiểm global_queue trước -> lấy 999 tránh đói tác vụ!
        assert_eq!(sched.step_worker(0).unwrap().task_id, 999);
        // Nhịp 3: quay lại local queue -> lấy 10
        assert_eq!(sched.step_worker(0).unwrap().task_id, 10);

        let report = sched.run_all_deterministic();
        assert_eq!(report.total_lifo_hits, 1);
        assert_eq!(report.total_global_fetches, 1);
        assert_eq!(report.executed_per_worker[0], vec![20, 999, 10]);
    }

    #[cfg(all(test, unix))]
    #[test]
    fn thread_waker_parks_and_wakes_cross_thread_without_spinning() {
        use std::future::Future;
        use std::pin::Pin;
        use std::sync::Condvar;

        struct CrossThreadReady {
            ready: Arc<(Mutex<bool>, Condvar)>,
            waker_slot: Arc<Mutex<Option<Waker>>>,
            polled: bool,
        }

        impl Future for CrossThreadReady {
            type Output = &'static str;
            fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
                let is_ready = *self.ready.0.lock().unwrap();
                if is_ready {
                    return Poll::Ready("unparked_cleanly");
                }
                if !self.polled {
                    self.polled = true;
                    *self.waker_slot.lock().unwrap() = Some(cx.waker().clone());
                    self.ready.1.notify_one();
                }
                Poll::Pending
            }
        }

        let ready = Arc::new((Mutex::new(false), Condvar::new()));
        let waker_slot: Arc<Mutex<Option<Waker>>> = Arc::new(Mutex::new(None));

        let r_bg = Arc::clone(&ready);
        let w_bg = Arc::clone(&waker_slot);

        let (out, polls) = std::thread::scope(|s| {
            s.spawn(move || {
                // Chờ cho tới khi Future thật sự đã bị poll Pending & gửi Waker sang
                let mut guard = w_bg.lock().unwrap();
                while guard.is_none() {
                    let (g, _) = r_bg
                        .1
                        .wait_timeout(guard, std::time::Duration::from_millis(50))
                        .unwrap();
                    guard = g;
                }
                let waker = guard.take().unwrap();
                drop(guard);
                *r_bg.0.lock().unwrap() = true;
                waker.wake();
            });

            block_on_thread_parked(CrossThreadReady {
                ready: Arc::clone(&ready),
                waker_slot: Arc::clone(&waker_slot),
                polled: false,
            })
        });

        assert_eq!(out, "unparked_cleanly");
        assert!((2..=3).contains(&polls), "polls = {polls}");
    }

    #[cfg(all(test, unix))]
    #[test]
    fn concurrent_socket_rx_and_runtime_wake_stress_unix() {
        let reactor = EpollReactor::new(0);
        let rt = MiniTokioRuntime::new(Arc::clone(&reactor));

        let mut handles = Vec::new();
        for i in 0..8_u64 {
            let tok = EventToken(100 + i);
            reactor
                .epoll_ctl_add(tok, Interest::READABLE, TriggerMode::EdgeTriggered)
                .unwrap();
            handles.push(rt.spawn(AsyncSocketReadFuture::new(Arc::clone(&reactor), tok, 16)));
        }

        // Poll lần 1 cho cả 8 socket đăng ký Waker vào EpollReactor
        rt.run_until_stalled();
        assert_eq!(rt.metrics().tasks_completed, 0);

        // 8 luồng OS đồng thời đẩy gói tin vào kernel rx buffer
        std::thread::scope(|s| {
            for i in 0..8_u64 {
                let r = Arc::clone(&reactor);
                s.spawn(move || {
                    r.push_kernel_rx(EventToken(100 + i), format!("MSG_{i}").as_bytes())
                        .unwrap();
                });
            }
        });

        let results = rt.block_on(async move {
            let mut out = Vec::new();
            for h in handles {
                out.push(h.await.unwrap().unwrap());
            }
            out
        });

        for (i, data) in results.iter().enumerate() {
            assert_eq!(data, format!("MSG_{i}").as_bytes());
        }
        assert_eq!(rt.metrics().tasks_completed, 8);
    }

    #[test]
    fn epoll_writable_edge_and_runtime_accessors_work() {
        let reactor = EpollReactor::new(50);
        assert_eq!(reactor.clock().now_ms(), 50);

        let tok = EventToken(33);
        reactor
            .epoll_ctl_add(tok, Interest::WRITABLE, TriggerMode::EdgeTriggered)
            .unwrap();
        assert_eq!(reactor.epoll_wait(4).len(), 1);
        assert!(reactor.epoll_wait(4).is_empty());

        reactor.set_writable(tok, false).unwrap();
        reactor.set_writable(tok, true).unwrap();
        let events = reactor.epoll_wait(4);
        assert_eq!(events.len(), 1);
        assert!(events[0].writable);

        let rt = MiniTokioRuntime::new(Arc::clone(&reactor));
        assert_eq!(rt.reactor().now_ms(), 50);

        let mut sock_fut = AsyncSocketReadFuture::new(Arc::clone(&reactor), tok, 8);
        assert_eq!(sock_fut.poll_attempts(), 0);
        let tw = ThreadWaker::current();
        let waker = Waker::from(Arc::clone(&tw));
        let mut cx = Context::from_waker(&waker);
        assert!(std::pin::Pin::new(&mut sock_fut).poll(&mut cx).is_pending());
        assert_eq!(sock_fut.poll_attempts(), 1);
        waker.wake_by_ref();
        assert_eq!(tw.wake_count(), 1);

        let node = TaskNode::new_for_test(
            Box::pin(async {}),
            rt.ready_queue(),
            Arc::clone(rt.metrics_arc()),
        );
        assert!(!node.is_queued());
        assert!(node.enqueue());
        assert!(node.is_queued());
    }

    #[test]
    fn end_to_end_demo_executes_deterministically() {
        assert!(run_demo().is_ok());
    }
}
