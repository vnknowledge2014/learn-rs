#![forbid(unsafe_code)]

//! Chương 64 — Hệ điều hành từ bên trong (`ch64`).
//!
//! Kiến trúc 5 mô-đun thuần `std` mô phỏng các cơ chế lõi của nhân hệ điều hành
//! hoàn toàn tất định và có thể kiểm chứng ngoại tuyến:
//! - [`error`]: Kiểu lỗi miền tường minh [`OsError`] cài đặt `Display` và `std::error::Error`.
//! - [`pcb`]: Khối điều khiển tiến trình [`Process`], máy trạng thái 5 bước [`ProcessState`],
//!   chỉ số tổng hợp [`ScheduleResult`] và [`summarize_schedule`].
//! - [`scheduler`]: Năm bộ lập lịch CPU gồm [`schedule_fcfs`], [`schedule_sjf`],
//!   [`schedule_srtf`], [`schedule_round_robin`] (và [`try_schedule_round_robin`]),
//!   cùng Hàng đợi Phản hồi Nhiều mức [`schedule_mlfq`] với [`MlfqConfig`] chống đói.
//! - [`paging`]: Dịch địa chỉ ảo MMU ([`PagePermissions`], [`PageTable`], [`TlbCache`],
//!   [`SimulatedMmu`]) và bốn thuật toán thay trang ([`fifo_replace`], [`lru_replace`],
//!   [`clock_replace`], [`optimal_replacement`]) kèm kiểm chứng nghịch lý Bélády.
//! - [`deadlock`]: Phát hiện bế tắc trên đồ thị chờ [`WaitForGraph`] (DFS 3 màu),
//!   kiểm tra thứ tự khóa toàn cục [`LockOrderChecker`], và Thuật toán Chủ nhà băng
//!   ([`BankerState`], [`safe_state`]).

pub use crate::deadlock::{BankerState, LockOrderChecker, WaitForGraph, safe_state};
pub use crate::error::OsError;
pub use crate::paging::{
    AccessKind, MmuConfig, MmuStats, PagePermissions, PageTable, PageTableEntry, ReplacementResult,
    SimulatedMmu, TlbCache, TranslationOutcome, clock_replace, fifo_replace, lru_replace,
    optimal_replacement, try_clock_replace, try_fifo_replace, try_lru_replace,
    try_optimal_replacement,
};
pub use crate::pcb::{Process, ProcessState, ScheduleResult, summarize_schedule};
pub use crate::scheduler::{
    MlfqConfig, schedule_fcfs, schedule_mlfq, schedule_round_robin, schedule_sjf, schedule_srtf,
    try_schedule_round_robin,
};

pub mod error {
    use std::fmt::{self, Display};

    /// Tập lỗi có cấu trúc cho bộ lập lịch CPU, quản lý bộ nhớ ảo và kiểm soát bế tắc.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum OsError {
        /// Tham số cấu hình không hợp lệ (ví dụ lượng tử bằng 0 hoặc kích thước trang sai).
        InvalidConfig(&'static str),
        /// Tập tiến trình đầu vào không hợp lệ.
        InvalidProcess { pid: u32, reason: &'static str },
        /// Trang ảo chưa được ánh xạ hoặc chưa nạp vào RAM (lỗi trang).
        PageFaultUnmapped { virtual_page: u64 },
        /// Vi phạm quyền bảo vệ trang phần cứng (`R` / `W` / `X`).
        PermissionDenied {
            virtual_page: u64,
            required: &'static str,
        },
        /// Luồng vi phạm thứ tự khóa toàn cục (nguy cơ bế tắc AB-BA).
        LockOrderViolation {
            thread_id: u32,
            held_lock: u32,
            requested_lock: u32,
        },
        /// Phát hiện chu trình chờ đợi (bế tắc thực sự).
        DeadlockDetected { cycle: Vec<u32> },
        /// Yêu cầu tài nguyên đẩy hệ thống vào trạng thái không an toàn theo Banker.
        UnsafeState { reason: &'static str },
    }

    impl Display for OsError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::InvalidConfig(msg) => write!(f, "cấu hình hệ điều hành không hợp lệ: {msg}"),
                Self::InvalidProcess { pid, reason } => {
                    write!(f, "tiến trình PID {pid} không hợp lệ: {reason}")
                }
                Self::PageFaultUnmapped { virtual_page } => {
                    write!(f, "lỗi trang (page fault) tại trang ảo {virtual_page}")
                }
                Self::PermissionDenied {
                    virtual_page,
                    required,
                } => write!(
                    f,
                    "vi phạm quyền bảo vệ trang {virtual_page}: thiếu quyền {required}"
                ),
                Self::LockOrderViolation {
                    thread_id,
                    held_lock,
                    requested_lock,
                } => write!(
                    f,
                    "luồng {thread_id} vi phạm thứ tự khóa: đang giữ khóa #{held_lock} lại xin khóa #{requested_lock}"
                ),
                Self::DeadlockDetected { cycle } => {
                    write!(f, "phát hiện chu trình bế tắc: {cycle:?}")
                }
                Self::UnsafeState { reason } => {
                    write!(f, "trạng thái phân bổ tài nguyên không an toàn: {reason}")
                }
            }
        }
    }

    impl std::error::Error for OsError {}
}

pub mod pcb {
    use crate::error::OsError;

    /// Năm trạng thái kinh điển trong vòng đời tiến trình bên trong nhân hệ điều hành.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum ProcessState {
        /// Vừa được cấp phát PCB, chưa vào hàng đợi sẵn sàng.
        New,
        /// Nằm trong hàng đợi sẵn sàng, chờ bộ lập lịch cấp CPU.
        Ready,
        /// Đang thực thi trực tiếp trên một lõi CPU.
        Running,
        /// Tự nguyện nhả CPU để chờ sự kiện I/O (đọc đĩa, socket mạng).
        Waiting,
        /// Đã hoàn tất thực thi, chờ thu hồi tài nguyên.
        Finished,
    }

    /// Khối điều khiển tiến trình (Process Control Block — PCB) thu gọn.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Process {
        pub pid: u32,
        pub name: String,
        pub arrives_at: u64,
        pub time_needed: u64,
        pub remaining: u64,
        pub priority: u8,
        pub state: ProcessState,
        pub start: Option<u64>,
        pub end: Option<u64>,
    }

    impl Process {
        /// Tạo mới một PCB sẵn sàng mô phỏng lập lịch.
        pub fn new(pid: u32, name: &str, arrives_at: u64, burst: u64, priority: u8) -> Self {
            Self {
                pid,
                name: name.to_string(),
                arrives_at,
                time_needed: burst,
                remaining: burst,
                priority,
                state: ProcessState::New,
                start: None,
                end: None,
            }
        }

        /// Khởi tạo PCB có kiểm tra hợp lệ (`burst > 0`, tên không rỗng).
        pub fn try_new(
            pid: u32,
            name: &str,
            arrives_at: u64,
            burst: u64,
            priority: u8,
        ) -> Result<Self, OsError> {
            if burst == 0 {
                return Err(OsError::InvalidProcess {
                    pid,
                    reason: "thời gian CPU cần thiết (burst) phải lớn hơn 0",
                });
            }
            if name.trim().is_empty() {
                return Err(OsError::InvalidProcess {
                    pid,
                    reason: "tên tiến trình không được để trống",
                });
            }
            Ok(Self::new(pid, name, arrives_at, burst, priority))
        }

        /// Kiểm tra một bước chuyển trạng thái có hợp lệ theo máy trạng thái 5 bước hay không.
        pub fn can_transition(from: ProcessState, to: ProcessState) -> bool {
            matches!(
                (from, to),
                (ProcessState::New, ProcessState::Ready)
                    | (ProcessState::Ready, ProcessState::Running)
                    | (ProcessState::Running, ProcessState::Ready)
                    | (ProcessState::Running, ProcessState::Waiting)
                    | (ProcessState::Waiting, ProcessState::Ready)
                    | (ProcessState::Running, ProcessState::Finished)
            )
        }

        /// Thực hiện chuyển trạng thái có kiểm chứng bất biến.
        pub fn transition_to(&mut self, next: ProcessState) -> Result<(), OsError> {
            if !Self::can_transition(self.state, next) {
                return Err(OsError::InvalidProcess {
                    pid: self.pid,
                    reason: "chuyển trạng thái PCB không hợp lệ",
                });
            }
            self.state = next;
            Ok(())
        }

        /// Thời gian quay vòng (turnaround time) = thời điểm kết thúc - thời điểm đến.
        pub fn turnaround_time(&self) -> Option<u64> {
            self.end.map(|end| end - self.arrives_at)
        }

        /// Thời gian chờ (waiting time) = thời gian quay vòng - thời gian thực sự chạy CPU.
        pub fn waiting_time(&self) -> Option<u64> {
            self.turnaround_time().map(|t| t - self.time_needed)
        }

        /// Thời gian đáp ứng (response time) = lần đầu nhận CPU - thời điểm đến.
        pub fn response_time(&self) -> Option<u64> {
            self.start.map(|s| s - self.arrives_at)
        }
    }

    /// Kết quả mô phỏng một phiên lập lịch CPU tất định.
    #[derive(Debug, Clone, PartialEq)]
    pub struct ScheduleResult {
        /// Chuỗi từng nhịp CPU bận: `(mốc_thời_gian, pid_đang_chạy)`.
        pub timeline: Vec<(u64, u32)>,
        /// Trạng thái cuối cùng của toàn bộ các tiến trình.
        pub processes: Vec<Process>,
        /// Thời gian chờ trung bình.
        pub avg_wait: f64,
        /// Thời gian quay vòng trung bình.
        pub mean_turnaround: f64,
        /// Thời gian đáp ứng lần đầu trung bình.
        pub avg_response: f64,
        /// Số lần đổi tiến trình trên CPU (không tính các nhịp liên tiếp của cùng 1 PID).
        pub context_switches: usize,
        /// Tổng số nhịp CPU ngồi rảnh vì chưa có tiến trình sẵn sàng.
        pub idle_ticks: u64,
        /// Tỷ lệ sử dụng CPU trong `[0.0, 1.0]`.
        pub cpu_utilization: f64,
    }

    /// Tổng hợp các chỉ số hiệu năng và công bằng từ vết chạy `timeline`.
    pub fn summarize_schedule(
        procs: Vec<Process>,
        timeline: Vec<(u64, u32)>,
        idle_ticks: u64,
    ) -> ScheduleResult {
        if procs.is_empty() {
            return ScheduleResult {
                timeline,
                processes: procs,
                avg_wait: 0.0,
                mean_turnaround: 0.0,
                avg_response: 0.0,
                context_switches: 0,
                idle_ticks,
                cpu_utilization: 0.0,
            };
        }

        let n = procs.len() as f64;
        let total_wait: u64 = procs.iter().filter_map(|p| p.waiting_time()).sum();
        let total_turnaround: u64 = procs.iter().filter_map(|p| p.turnaround_time()).sum();
        let total_response: u64 = procs.iter().filter_map(|p| p.response_time()).sum();

        let mut context_switches = 0usize;
        let mut prev_pid: Option<u32> = None;
        for &(_, pid) in &timeline {
            if let Some(prev) = prev_pid
                && prev != pid
            {
                context_switches += 1;
            }
            prev_pid = Some(pid);
        }

        let busy_ticks = timeline.len() as u64;
        let total_span = busy_ticks.saturating_add(idle_ticks);
        let cpu_utilization = if total_span == 0 {
            0.0
        } else {
            busy_ticks as f64 / total_span as f64
        };

        ScheduleResult {
            timeline,
            processes: procs,
            avg_wait: total_wait as f64 / n,
            mean_turnaround: total_turnaround as f64 / n,
            avg_response: total_response as f64 / n,
            context_switches,
            idle_ticks,
            cpu_utilization,
        }
    }
}

pub mod scheduler {
    use std::collections::VecDeque;

    use crate::error::OsError;
    use crate::pcb::{Process, ProcessState, ScheduleResult, summarize_schedule};

    /// FCFS (First-Come First-Served): ai đến trước chạy trước, chạy tới khi xong.
    ///
    /// Nhược điểm kinh điển: *hiệu ứng đoàn xe* (convoy effect) khi một tiến trình
    /// dài chiếm CPU chặn hàng loạt tiến trình ngắn phía sau.
    pub fn schedule_fcfs(mut procs: Vec<Process>) -> ScheduleResult {
        procs.sort_by_key(|p| (p.arrives_at, p.pid));
        let mut clock = 0u64;
        let mut idle_ticks = 0u64;
        let mut timeline = Vec::new();

        for p in procs.iter_mut() {
            if clock < p.arrives_at {
                idle_ticks += p.arrives_at - clock;
                clock = p.arrives_at;
            }
            p.state = ProcessState::Running;
            p.start = Some(clock);
            for _ in 0..p.time_needed {
                timeline.push((clock, p.pid));
                clock += 1;
            }
            p.remaining = 0;
            p.end = Some(clock);
            p.state = ProcessState::Finished;
        }
        summarize_schedule(procs, timeline, idle_ticks)
    }

    /// SJF không tiếm quyền (Shortest Job First): luôn chọn việc ngắn nhất đã sẵn sàng.
    ///
    /// Tối ưu thời gian chờ trung bình khi mọi việc cùng đến, nhưng có thể gây đói
    /// (starvation) cho tiến trình dài nếu việc ngắn liên tục tới.
    pub fn schedule_sjf(mut procs: Vec<Process>) -> ScheduleResult {
        let n = procs.len();
        let mut done = 0;
        let mut clock = 0u64;
        let mut idle_ticks = 0u64;
        let mut timeline = Vec::new();
        let mut finished = vec![false; n];

        while done < n {
            let pick = (0..n)
                .filter(|&i| !finished[i] && procs[i].arrives_at <= clock)
                .min_by_key(|&i| (procs[i].time_needed, procs[i].arrives_at, procs[i].pid));

            match pick {
                Some(i) => {
                    procs[i].state = ProcessState::Running;
                    procs[i].start = Some(clock);
                    for _ in 0..procs[i].time_needed {
                        timeline.push((clock, procs[i].pid));
                        clock += 1;
                    }
                    procs[i].remaining = 0;
                    procs[i].end = Some(clock);
                    procs[i].state = ProcessState::Finished;
                    finished[i] = true;
                    done += 1;
                }
                None => {
                    // Nhảy thẳng tới mốc đến gần nhất để tránh vòng lặp lãng phí khi rảnh dài.
                    let next_arrival = (0..n)
                        .filter(|&i| !finished[i])
                        .map(|i| procs[i].arrives_at)
                        .min()
                        .unwrap_or(clock);
                    if next_arrival > clock {
                        idle_ticks += next_arrival - clock;
                        clock = next_arrival;
                    }
                }
            }
        }
        summarize_schedule(procs, timeline, idle_ticks)
    }

    /// SRTF (Shortest Remaining Time First): biến thể có tiếm quyền của SJF.
    ///
    /// Tại mỗi nhịp thời gian, chọn tiến trình đã đến có `remaining` nhỏ nhất; nếu
    /// có tiến trình ngắn hơn vừa đến, tiến trình đang chạy bị đẩy về `Ready`.
    pub fn schedule_srtf(mut procs: Vec<Process>) -> ScheduleResult {
        let n = procs.len();
        let mut clock = 0u64;
        let mut idle_ticks = 0u64;
        let mut timeline = Vec::new();
        let mut done = 0;
        let mut last_idx: Option<usize> = None;

        while done < n {
            let pick = (0..n)
                .filter(|&i| procs[i].remaining > 0 && procs[i].arrives_at <= clock)
                .min_by_key(|&i| (procs[i].remaining, procs[i].arrives_at, procs[i].pid));

            match pick {
                Some(i) => {
                    if let Some(prev) = last_idx
                        && prev != i
                        && procs[prev].remaining > 0
                    {
                        procs[prev].state = ProcessState::Ready;
                    }
                    if procs[i].start.is_none() {
                        procs[i].start = Some(clock);
                    }
                    procs[i].state = ProcessState::Running;
                    timeline.push((clock, procs[i].pid));
                    procs[i].remaining -= 1;
                    clock += 1;
                    if procs[i].remaining == 0 {
                        procs[i].end = Some(clock);
                        procs[i].state = ProcessState::Finished;
                        done += 1;
                    }
                    last_idx = Some(i);
                }
                None => {
                    last_idx = None;
                    let next_arrival = (0..n)
                        .filter(|&i| procs[i].remaining > 0)
                        .map(|i| procs[i].arrives_at)
                        .min()
                        .unwrap_or(clock);
                    if next_arrival > clock {
                        idle_ticks += next_arrival - clock;
                        clock = next_arrival;
                    }
                }
            }
        }
        summarize_schedule(procs, timeline, idle_ticks)
    }

    /// Round-Robin có kiểm tra lỗi `quantum == 0`.
    ///
    /// Quy ước kinh điển: tiến trình mới đến tại thời điểm `t` được xếp vào cuối hàng
    /// đợi trước khi tiến trình vừa hết lượng tử ở mốc `t` quay vòng lại cuối hàng.
    pub fn try_schedule_round_robin(
        mut procs: Vec<Process>,
        quantum: u64,
    ) -> Result<ScheduleResult, OsError> {
        if quantum == 0 {
            return Err(OsError::InvalidConfig(
                "lượng tử thời gian (quantum) phải lớn hơn 0",
            ));
        }

        let n = procs.len();
        let mut clock = 0u64;
        let mut idle_ticks = 0u64;
        let mut timeline = Vec::new();
        let mut queue: VecDeque<usize> = VecDeque::new();
        let mut admitted = vec![false; n];
        let mut done = 0;

        let admit = |clock: u64,
                     queue: &mut VecDeque<usize>,
                     admitted: &mut [bool],
                     procs: &mut [Process]| {
            let mut arrived: Vec<usize> = (0..procs.len())
                .filter(|&i| !admitted[i] && procs[i].arrives_at <= clock)
                .collect();
            arrived.sort_by_key(|&i| (procs[i].arrives_at, procs[i].pid));
            for i in arrived {
                admitted[i] = true;
                procs[i].state = ProcessState::Ready;
                queue.push_back(i);
            }
        };

        admit(clock, &mut queue, &mut admitted, &mut procs);

        while done < n {
            match queue.pop_front() {
                Some(i) => {
                    if procs[i].start.is_none() {
                        procs[i].start = Some(clock);
                    }
                    procs[i].state = ProcessState::Running;
                    let run = quantum.min(procs[i].remaining);
                    for _ in 0..run {
                        timeline.push((clock, procs[i].pid));
                        clock += 1;
                        admit(clock, &mut queue, &mut admitted, &mut procs);
                    }
                    procs[i].remaining -= run;
                    if procs[i].remaining == 0 {
                        procs[i].end = Some(clock);
                        procs[i].state = ProcessState::Finished;
                        done += 1;
                    } else {
                        procs[i].state = ProcessState::Ready;
                        queue.push_back(i);
                    }
                }
                None => {
                    let next_arrival = (0..n)
                        .filter(|&i| !admitted[i])
                        .map(|i| procs[i].arrives_at)
                        .min()
                        .unwrap_or(clock);
                    if next_arrival > clock {
                        idle_ticks += next_arrival - clock;
                        clock = next_arrival;
                    }
                    admit(clock, &mut queue, &mut admitted, &mut procs);
                }
            }
        }
        Ok(summarize_schedule(procs, timeline, idle_ticks))
    }

    /// Hàm tiện ích Round-Robin giữ chữ ký trực tiếp (yêu cầu `quantum > 0`).
    pub fn schedule_round_robin(procs: Vec<Process>, quantum: u64) -> ScheduleResult {
        try_schedule_round_robin(procs, quantum)
            .expect("quantum của schedule_round_robin phải lớn hơn 0")
    }

    /// Cấu hình cho bộ lập lịch Hàng đợi Phản hồi Nhiều mức (MLFQ).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct MlfqConfig {
        /// Lượng tử thời gian cho từng tầng ưu tiên, từ tầng cao nhất (`0`) xuống thấp nhất.
        pub quantums: Vec<u64>,
        /// Chu kỳ nâng toàn bộ tiến trình về tầng ưu tiên cao nhất để chống đói.
        pub boost_interval: u64,
    }

    impl MlfqConfig {
        /// Tạo cấu hình MLFQ mặc định 3 tầng (`[2, 4, 8]`, nâng ưu tiên mỗi `20` nhịp).
        pub fn standard() -> Self {
            Self {
                quantums: vec![2, 4, 8],
                boost_interval: 20,
            }
        }
    }

    /// Lập lịch Hàng đợi Phản hồi Nhiều mức (Multi-Level Feedback Queue — MLFQ).
    ///
    /// - Tiến trình mới vào hàng ưu tiên cao nhất (`0`).
    /// - Dùng hết lượng tử tại tầng `L` sẽ bị hạ xuống tầng `L + 1` (tới tầng đáy).
    /// - Định kỳ mỗi `boost_interval` nhịp chạy, tất cả tiến trình chưa xong được kéo
    ///   lên lại tầng `0` để triệt tiêu tình trạng đói tài nguyên.
    pub fn schedule_mlfq(
        mut procs: Vec<Process>,
        config: &MlfqConfig,
    ) -> Result<ScheduleResult, OsError> {
        if config.quantums.is_empty() || config.quantums.contains(&0) {
            return Err(OsError::InvalidConfig(
                "MLFQ cần ít nhất một tầng với lượng tử > 0",
            ));
        }
        if config.boost_interval == 0 {
            return Err(OsError::InvalidConfig(
                "chu kỳ priority boost của MLFQ phải lớn hơn 0",
            ));
        }

        let n = procs.len();
        let num_levels = config.quantums.len();
        let mut queues: Vec<VecDeque<usize>> = vec![VecDeque::new(); num_levels];
        let mut level = vec![0usize; n];
        let mut slice_used = vec![0u64; n];
        let mut admitted = vec![false; n];
        let mut clock = 0u64;
        let mut idle_ticks = 0u64;
        let mut timeline = Vec::new();
        let mut done = 0usize;
        let mut active: Option<usize> = None;
        let mut ticks_since_boost = 0u64;

        let admit_ready = |clock: u64,
                           queues: &mut [VecDeque<usize>],
                           admitted: &mut [bool],
                           procs: &mut [Process]| {
            let mut arrived: Vec<usize> = (0..procs.len())
                .filter(|&i| !admitted[i] && procs[i].arrives_at <= clock)
                .collect();
            arrived.sort_by_key(|&i| (procs[i].arrives_at, procs[i].pid));
            for i in arrived {
                admitted[i] = true;
                procs[i].state = ProcessState::Ready;
                queues[0].push_back(i);
            }
        };

        admit_ready(clock, &mut queues, &mut admitted, &mut procs);

        while done < n {
            // Priority Boost định kỳ: kéo mọi tiến trình chưa xong về tầng 0.
            if ticks_since_boost >= config.boost_interval {
                ticks_since_boost = 0;
                if let Some(cur) = active.take()
                    && procs[cur].remaining > 0
                {
                    procs[cur].state = ProcessState::Ready;
                    queues[level[cur]].push_back(cur);
                }
                let mut boosted = Vec::new();
                for q in &mut queues {
                    while let Some(idx) = q.pop_front() {
                        boosted.push(idx);
                    }
                }
                boosted.sort_by_key(|&i| procs[i].pid);
                for idx in boosted {
                    level[idx] = 0;
                    slice_used[idx] = 0;
                    queues[0].push_back(idx);
                }
            }

            // Kiểm tra xem có tầng cao hơn đang chờ không (tiếm quyền nếu có).
            let highest_ready = queues.iter().position(|q| !q.is_empty());
            if let Some(cur) = active
                && let Some(hi) = highest_ready
                && hi < level[cur]
            {
                procs[cur].state = ProcessState::Ready;
                queues[level[cur]].push_back(cur);
                active = None;
            }

            if active.is_none()
                && let Some(hi) = queues.iter().position(|q| !q.is_empty())
            {
                active = queues[hi].pop_front();
            }

            match active {
                Some(i) => {
                    if procs[i].start.is_none() {
                        procs[i].start = Some(clock);
                    }
                    procs[i].state = ProcessState::Running;
                    timeline.push((clock, procs[i].pid));
                    procs[i].remaining -= 1;
                    slice_used[i] += 1;
                    clock += 1;
                    ticks_since_boost += 1;

                    admit_ready(clock, &mut queues, &mut admitted, &mut procs);

                    if procs[i].remaining == 0 {
                        procs[i].end = Some(clock);
                        procs[i].state = ProcessState::Finished;
                        done += 1;
                        active = None;
                    } else if slice_used[i] >= config.quantums[level[i]] {
                        // Hết lượng tử tầng hiện tại: hạ bậc xuống tầng kế tiếp.
                        slice_used[i] = 0;
                        if level[i] + 1 < num_levels {
                            level[i] += 1;
                        }
                        procs[i].state = ProcessState::Ready;
                        queues[level[i]].push_back(i);
                        active = None;
                    }
                }
                None => {
                    let next_arrival = (0..n)
                        .filter(|&i| !admitted[i])
                        .map(|i| procs[i].arrives_at)
                        .min()
                        .unwrap_or(clock);
                    if next_arrival > clock {
                        idle_ticks += next_arrival - clock;
                        clock = next_arrival;
                    }
                    admit_ready(clock, &mut queues, &mut admitted, &mut procs);
                }
            }
        }

        Ok(summarize_schedule(procs, timeline, idle_ticks))
    }
}

pub mod paging {
    use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

    use crate::error::OsError;

    /// Cờ phân quyền phần cứng của một trang nhớ ảo (R / W / X).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct PagePermissions {
        pub read: bool,
        pub write: bool,
        pub execute: bool,
    }

    impl PagePermissions {
        /// Trang mã lệnh chỉ đọc + thực thi (`R-X`), tuân thủ W^X.
        pub const fn code() -> Self {
            Self {
                read: true,
                write: false,
                execute: true,
            }
        }

        /// Trang dữ liệu đọc/ghi không thực thi (`RW-`), tuân thủ W^X.
        pub const fn data() -> Self {
            Self {
                read: true,
                write: true,
                execute: false,
            }
        }

        /// Trang hằng số chỉ đọc (`R--`).
        pub const fn read_only() -> Self {
            Self {
                read: true,
                write: false,
                execute: false,
            }
        }

        /// Kiểm tra chính sách bảo mật phần cứng W^X (không đồng thời vừa ghi vừa thực thi).
        pub const fn is_wx_compliant(&self) -> bool {
            !(self.write && self.execute)
        }

        fn allows(&self, access: AccessKind) -> bool {
            match access {
                AccessKind::Read => self.read,
                AccessKind::Write => self.write,
                AccessKind::Execute => self.execute,
            }
        }
    }

    /// Loại thao tác CPU phát sinh tới MMU.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum AccessKind {
        Read,
        Write,
        Execute,
    }

    /// Mục bảng trang (Page Table Entry — PTE).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct PageTableEntry {
        pub frame: u64,
        pub present: bool,
        pub permissions: PagePermissions,
        pub referenced: bool,
        pub dirty: bool,
    }

    /// Bảng trang ánh xạ số hiệu trang ảo (VPN) sang khung nhớ vật lý (PFN).
    #[derive(Debug, Clone, Default)]
    pub struct PageTable {
        entries: BTreeMap<u64, PageTableEntry>,
    }

    impl PageTable {
        pub fn new() -> Self {
            Self::default()
        }

        /// Ánh xạ một trang ảo vào khung vật lý kèm quyền phần cứng.
        pub fn map_page(
            &mut self,
            virtual_page: u64,
            frame: u64,
            present: bool,
            permissions: PagePermissions,
        ) {
            self.entries.insert(
                virtual_page,
                PageTableEntry {
                    frame,
                    present,
                    permissions,
                    referenced: false,
                    dirty: false,
                },
            );
        }

        /// Lấy tham chiếu bất biến tới mục bảng trang.
        pub fn get(&self, virtual_page: u64) -> Option<&PageTableEntry> {
            self.entries.get(&virtual_page)
        }

        /// Lấy tham chiếu khả biến tới mục bảng trang.
        pub fn get_mut(&mut self, virtual_page: u64) -> Option<&mut PageTableEntry> {
            self.entries.get_mut(&virtual_page)
        }
    }

    /// Bộ đệm dịch địa chỉ TLB (Translation Lookaside Buffer) dùng chính sách LRU.
    #[derive(Debug, Clone)]
    pub struct TlbCache {
        capacity: usize,
        order: VecDeque<u64>,
        entries: HashMap<u64, (u64, PagePermissions)>,
    }

    impl TlbCache {
        /// Khởi tạo TLB với sức chứa `capacity > 0`.
        pub fn new(capacity: usize) -> Result<Self, OsError> {
            if capacity == 0 {
                return Err(OsError::InvalidConfig("dung lượng TLB phải lớn hơn 0"));
            }
            Ok(Self {
                capacity,
                order: VecDeque::with_capacity(capacity),
                entries: HashMap::with_capacity(capacity),
            })
        }

        /// Tra cứu VPN trong TLB; nếu trúng thì đưa VPN lên cuối hàng đợi LRU.
        pub fn lookup(&mut self, virtual_page: u64) -> Option<(u64, PagePermissions)> {
            let val = self.entries.get(&virtual_page).copied()?;
            if let Some(pos) = self.order.iter().position(|&p| p == virtual_page) {
                self.order.remove(pos);
            }
            self.order.push_back(virtual_page);
            Some(val)
        }

        /// Nạp bản dịch mới vào TLB, đẩy mục ít dùng nhất nếu đầy.
        pub fn insert(&mut self, virtual_page: u64, frame: u64, permissions: PagePermissions) {
            if self.entries.contains_key(&virtual_page) {
                if let Some(pos) = self.order.iter().position(|&p| p == virtual_page) {
                    self.order.remove(pos);
                }
            } else if self.order.len() >= self.capacity
                && let Some(evicted) = self.order.pop_front()
            {
                self.entries.remove(&evicted);
            }
            self.order.push_back(virtual_page);
            self.entries.insert(virtual_page, (frame, permissions));
        }

        /// Vô hiệu hóa một trang đơn lẻ trong TLB (TLB shootdown cục bộ).
        pub fn invalidate(&mut self, virtual_page: u64) {
            self.entries.remove(&virtual_page);
            if let Some(pos) = self.order.iter().position(|&p| p == virtual_page) {
                self.order.remove(pos);
            }
        }

        /// Xóa sạch TLB khi chuyển ngữ cảnh giữa hai tiến trình khác bảng trang.
        pub fn flush(&mut self) {
            self.order.clear();
            self.entries.clear();
        }
    }

    /// Tham số phần cứng cho bộ mô phỏng MMU.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct MmuConfig {
        pub page_size: u64,
        pub tlb_capacity: usize,
        pub tlb_hit_ns: u64,
        pub page_walk_ns: u64,
        pub page_fault_ns: u64,
    }

    impl MmuConfig {
        /// Cấu hình chuẩn trang 4 KiB, TLB 4 mục, độ trễ tương xứng phần cứng thực tế.
        pub fn standard() -> Self {
            Self {
                page_size: 4096,
                tlb_capacity: 4,
                tlb_hit_ns: 1,
                page_walk_ns: 100,
                page_fault_ns: 100_000,
            }
        }
    }

    /// Kết quả dịch một địa chỉ ảo sang địa chỉ vật lý.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct TranslationOutcome {
        pub virtual_page: u64,
        pub offset: u64,
        pub frame: u64,
        pub physical_addr: u64,
        pub tlb_hit: bool,
        pub latency_ns: u64,
    }

    /// Thống kê hoạt động của MMU và TLB.
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
    pub struct MmuStats {
        pub tlb_hits: u64,
        pub tlb_misses: u64,
        pub page_faults: u64,
        pub permission_faults: u64,
        pub total_latency_ns: u64,
    }

    /// Bộ quản lý bộ nhớ ảo mô phỏng (MMU + TLB + Bảng trang).
    #[derive(Debug, Clone)]
    pub struct SimulatedMmu {
        config: MmuConfig,
        page_table: PageTable,
        tlb: TlbCache,
        stats: MmuStats,
    }

    impl SimulatedMmu {
        /// Khởi tạo MMU, kiểm tra `page_size` là lũy thừa của 2.
        pub fn new(config: MmuConfig) -> Result<Self, OsError> {
            if config.page_size == 0 || !config.page_size.is_power_of_two() {
                return Err(OsError::InvalidConfig(
                    "kích thước trang nhớ phải là lũy thừa dương của 2 (ví dụ 4096)",
                ));
            }
            let tlb = TlbCache::new(config.tlb_capacity)?;
            Ok(Self {
                config,
                page_table: PageTable::new(),
                tlb,
                stats: MmuStats::default(),
            })
        }

        /// Ánh xạ trang ảo vào khung vật lý trong bảng trang hiện hành.
        pub fn map_page(
            &mut self,
            virtual_page: u64,
            frame: u64,
            present: bool,
            permissions: PagePermissions,
        ) {
            self.page_table
                .map_page(virtual_page, frame, present, permissions);
            self.tlb.invalidate(virtual_page);
        }

        /// Dịch địa chỉ ảo, kiểm tra quyền R/W/X và cập nhật TLB + thống kê độ trễ.
        pub fn translate(
            &mut self,
            virtual_addr: u64,
            access: AccessKind,
        ) -> Result<TranslationOutcome, OsError> {
            let vpn = virtual_addr / self.config.page_size;
            let offset = virtual_addr & (self.config.page_size - 1);

            if let Some((frame, perms)) = self.tlb.lookup(vpn) {
                if !perms.allows(access) {
                    self.stats.permission_faults += 1;
                    return Err(OsError::PermissionDenied {
                        virtual_page: vpn,
                        required: access_label(access),
                    });
                }
                if let Some(entry) = self.page_table.get_mut(vpn) {
                    entry.referenced = true;
                    if access == AccessKind::Write {
                        entry.dirty = true;
                    }
                }
                self.stats.tlb_hits += 1;
                self.stats.total_latency_ns += self.config.tlb_hit_ns;
                return Ok(TranslationOutcome {
                    virtual_page: vpn,
                    offset,
                    frame,
                    physical_addr: frame * self.config.page_size + offset,
                    tlb_hit: true,
                    latency_ns: self.config.tlb_hit_ns,
                });
            }

            // TLB trượt: đi bộ qua bảng trang trong RAM.
            self.stats.tlb_misses += 1;
            let entry = match self.page_table.get_mut(vpn) {
                Some(e) if e.present => e,
                _ => {
                    self.stats.page_faults += 1;
                    self.stats.total_latency_ns += self.config.page_fault_ns;
                    return Err(OsError::PageFaultUnmapped { virtual_page: vpn });
                }
            };

            if !entry.permissions.allows(access) {
                self.stats.permission_faults += 1;
                return Err(OsError::PermissionDenied {
                    virtual_page: vpn,
                    required: access_label(access),
                });
            }

            entry.referenced = true;
            if access == AccessKind::Write {
                entry.dirty = true;
            }
            let frame = entry.frame;
            let perms = entry.permissions;
            self.tlb.insert(vpn, frame, perms);

            self.stats.total_latency_ns += self.config.page_walk_ns;
            Ok(TranslationOutcome {
                virtual_page: vpn,
                offset,
                frame,
                physical_addr: frame * self.config.page_size + offset,
                tlb_hit: false,
                latency_ns: self.config.page_walk_ns,
            })
        }

        /// Mô phỏng chi phí gián tiếp khi chuyển ngữ cảnh: xóa TLB của tiến trình cũ.
        pub fn on_context_switch(&mut self) {
            self.tlb.flush();
        }

        pub fn stats(&self) -> MmuStats {
            self.stats
        }

        pub fn page_entry(&self, virtual_page: u64) -> Option<&PageTableEntry> {
            self.page_table.get(virtual_page)
        }
    }

    fn access_label(access: AccessKind) -> &'static str {
        match access {
            AccessKind::Read => "Read",
            AccessKind::Write => "Write",
            AccessKind::Execute => "Execute",
        }
    }

    /// Kết quả mô phỏng một thuật toán thay trang.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct ReplacementResult {
        pub page_faults: usize,
        pub page_hits: usize,
        pub evictions: usize,
        pub frame_history: Vec<Vec<u64>>,
    }

    impl ReplacementResult {
        /// Tỷ lệ trúng trang (page hit ratio) trong `[0.0, 1.0]`.
        pub fn hit_ratio(&self) -> f64 {
            let total = self.page_hits + self.page_faults;
            if total == 0 {
                0.0
            } else {
                self.page_hits as f64 / total as f64
            }
        }
    }

    /// FIFO (có kiểm tra `num_frames > 0`): trang vào trước bị đuổi trước.
    pub fn try_fifo_replace(refs: &[u64], num_frames: usize) -> Result<ReplacementResult, OsError> {
        if num_frames == 0 {
            return Err(OsError::InvalidConfig("số khung nhớ phải lớn hơn 0"));
        }
        let mut frames: VecDeque<u64> = VecDeque::with_capacity(num_frames);
        let mut resident: HashSet<u64> = HashSet::with_capacity(num_frames);
        let mut faults = 0usize;
        let mut hits = 0usize;
        let mut evictions = 0usize;
        let mut history = Vec::with_capacity(refs.len());

        for &t in refs {
            if resident.contains(&t) {
                hits += 1;
            } else {
                faults += 1;
                if frames.len() == num_frames
                    && let Some(old) = frames.pop_front()
                {
                    resident.remove(&old);
                    evictions += 1;
                }
                frames.push_back(t);
                resident.insert(t);
            }
            history.push(frames.iter().copied().collect());
        }

        Ok(ReplacementResult {
            page_faults: faults,
            page_hits: hits,
            evictions,
            frame_history: history,
        })
    }

    /// Hàm tiện ích FIFO giữ chữ ký trực tiếp (yêu cầu `num_frames > 0`).
    pub fn fifo_replace(refs: &[u64], num_frames: usize) -> ReplacementResult {
        try_fifo_replace(refs, num_frames).expect("num_frames phải lớn hơn 0")
    }

    /// LRU (Least Recently Used) có kiểm tra `num_frames > 0`.
    ///
    /// Thuộc lớp thuật toán ngăn xếp (stack algorithm): miễn nhiễm nghịch lý Bélády.
    pub fn try_lru_replace(refs: &[u64], num_frames: usize) -> Result<ReplacementResult, OsError> {
        if num_frames == 0 {
            return Err(OsError::InvalidConfig("số khung nhớ phải lớn hơn 0"));
        }
        let mut frames: Vec<u64> = Vec::with_capacity(num_frames);
        let mut last_used: HashMap<u64, usize> = HashMap::with_capacity(num_frames);
        let mut faults = 0usize;
        let mut hits = 0usize;
        let mut evictions = 0usize;
        let mut history = Vec::with_capacity(refs.len());

        for (timestamp, &t) in refs.iter().enumerate() {
            if frames.contains(&t) {
                hits += 1;
            } else {
                faults += 1;
                if frames.len() == num_frames {
                    let victim = frames
                        .iter()
                        .copied()
                        .min_by_key(|p| *last_used.get(p).unwrap_or(&0))
                        .expect("khung nhớ khác rỗng vì num_frames > 0");
                    frames.retain(|&p| p != victim);
                    last_used.remove(&victim);
                    evictions += 1;
                }
                frames.push(t);
            }
            last_used.insert(t, timestamp);
            history.push(frames.clone());
        }

        Ok(ReplacementResult {
            page_faults: faults,
            page_hits: hits,
            evictions,
            frame_history: history,
        })
    }

    /// Hàm tiện ích LRU giữ chữ ký trực tiếp (yêu cầu `num_frames > 0`).
    pub fn lru_replace(refs: &[u64], num_frames: usize) -> ReplacementResult {
        try_lru_replace(refs, num_frames).expect("num_frames phải lớn hơn 0")
    }

    /// Thuật toán Clock (Cơ hội thứ hai / Second-Chance): xấp xỉ LRU chỉ bằng 1 bit/khung.
    pub fn try_clock_replace(
        refs: &[u64],
        num_frames: usize,
    ) -> Result<ReplacementResult, OsError> {
        if num_frames == 0 {
            return Err(OsError::InvalidConfig("số khung nhớ phải lớn hơn 0"));
        }
        let mut frames: Vec<(u64, bool)> = Vec::with_capacity(num_frames);
        let mut hand = 0usize;
        let mut faults = 0usize;
        let mut hits = 0usize;
        let mut evictions = 0usize;
        let mut history = Vec::with_capacity(refs.len());

        for &t in refs {
            match frames.iter().position(|&(p, _)| p == t) {
                Some(idx) => {
                    hits += 1;
                    frames[idx].1 = true;
                }
                None => {
                    faults += 1;
                    if frames.len() < num_frames {
                        frames.push((t, true));
                    } else {
                        while frames[hand].1 {
                            frames[hand].1 = false;
                            hand = (hand + 1) % num_frames;
                        }
                        frames[hand] = (t, true);
                        hand = (hand + 1) % num_frames;
                        evictions += 1;
                    }
                }
            }
            history.push(frames.iter().map(|&(p, _)| p).collect());
        }

        Ok(ReplacementResult {
            page_faults: faults,
            page_hits: hits,
            evictions,
            frame_history: history,
        })
    }

    /// Hàm tiện ích Clock giữ chữ ký trực tiếp (yêu cầu `num_frames > 0`).
    pub fn clock_replace(refs: &[u64], num_frames: usize) -> ReplacementResult {
        try_clock_replace(refs, num_frames).expect("num_frames phải lớn hơn 0")
    }

    /// Thuật toán Tối ưu (OPT / Bélády): đuổi trang được dùng xa nhất trong tương lai.
    pub fn try_optimal_replacement(
        refs: &[u64],
        num_frames: usize,
    ) -> Result<ReplacementResult, OsError> {
        if num_frames == 0 {
            return Err(OsError::InvalidConfig("số khung nhớ phải lớn hơn 0"));
        }
        let mut frames: Vec<u64> = Vec::with_capacity(num_frames);
        let mut faults = 0usize;
        let mut hits = 0usize;
        let mut evictions = 0usize;
        let mut history = Vec::with_capacity(refs.len());

        for (i, &t) in refs.iter().enumerate() {
            if frames.contains(&t) {
                hits += 1;
            } else {
                faults += 1;
                if frames.len() == num_frames {
                    let victim = frames
                        .iter()
                        .copied()
                        .max_by_key(|p| {
                            refs[i + 1..]
                                .iter()
                                .position(|x| x == p)
                                .unwrap_or(usize::MAX)
                        })
                        .expect("khung nhớ khác rỗng vì num_frames > 0");
                    frames.retain(|&p| p != victim);
                    evictions += 1;
                }
                frames.push(t);
            }
            history.push(frames.clone());
        }

        Ok(ReplacementResult {
            page_faults: faults,
            page_hits: hits,
            evictions,
            frame_history: history,
        })
    }

    /// Hàm tiện ích OPT giữ chữ ký trực tiếp (yêu cầu `num_frames > 0`).
    pub fn optimal_replacement(refs: &[u64], num_frames: usize) -> ReplacementResult {
        try_optimal_replacement(refs, num_frames).expect("num_frames phải lớn hơn 0")
    }
}

pub mod deadlock {
    use std::collections::{BTreeMap, HashMap};

    use crate::error::OsError;

    /// Đồ thị chờ đợi (Wait-For Graph): cạnh `waiter -> holder` biểu diễn
    /// tiến trình `waiter` đang bị chặn vì chờ tài nguyên mà `holder` đang giữ.
    #[derive(Debug, Clone, Default)]
    pub struct WaitForGraph {
        edges: BTreeMap<u32, Vec<u32>>,
    }

    impl WaitForGraph {
        pub fn new() -> Self {
            Self::default()
        }

        /// Thêm cạnh chờ `waiter -> holder` (tránh lặp cạnh trùng).
        pub fn add_wait(&mut self, waiter: u32, holder: u32) {
            let list = self.edges.entry(waiter).or_default();
            if !list.contains(&holder) {
                list.push(holder);
                list.sort_unstable();
            }
        }

        /// Xóa bỏ một tiến trình khỏi đồ thị (ví dụ sau khi thu hồi để phá bế tắc).
        pub fn remove_process(&mut self, pid: u32) {
            self.edges.remove(&pid);
            for targets in self.edges.values_mut() {
                targets.retain(|&h| h != pid);
            }
        }

        /// Phát hiện bế tắc bằng thuật toán tìm chu trình DFS 3 màu (Trắng / Xám / Đen).
        pub fn has_deadlock(&self) -> Option<Vec<u32>> {
            let mut color: HashMap<u32, u8> = HashMap::new(); // 0=trắng, 1=xám, 2=đen
            let mut path: Vec<u32> = Vec::new();
            for &node in self.edges.keys() {
                if color.get(&node).copied().unwrap_or(0) == 0
                    && let Some(cycle) = self.dfs(node, &mut color, &mut path)
                {
                    return Some(cycle);
                }
            }
            None
        }

        /// Kiểm tra đồ thị và trả về `Err(OsError::DeadlockDetected)` nếu có chu trình.
        pub fn verify_deadlock_free(&self) -> Result<(), OsError> {
            if let Some(cycle) = self.has_deadlock() {
                Err(OsError::DeadlockDetected { cycle })
            } else {
                Ok(())
            }
        }

        fn dfs(
            &self,
            node: u32,
            color: &mut HashMap<u32, u8>,
            path: &mut Vec<u32>,
        ) -> Option<Vec<u32>> {
            color.insert(node, 1); // Xám: đang nằm trên ngăn xếp đệ quy
            path.push(node);
            if let Some(neighbors) = self.edges.get(&node) {
                for &next in neighbors {
                    match color.get(&next).copied().unwrap_or(0) {
                        1 => {
                            let start = path
                                .iter()
                                .position(|&x| x == next)
                                .expect("đỉnh xám phải tồn tại trên đường đi hiện tại");
                            return Some(path[start..].to_vec());
                        }
                        0 => {
                            if let Some(cycle) = self.dfs(next, color, path) {
                                return Some(cycle);
                            }
                        }
                        _ => {}
                    }
                }
            }
            path.pop();
            color.insert(node, 2); // Đen: đã thăm xong toàn bộ nhánh con
            None
        }
    }

    /// Bộ kiểm soát thứ tự khóa toàn cục nhằm phá bỏ điều kiện Coffman số 4 (Chờ vòng tròn).
    ///
    /// Mỗi mutex được gán một thứ hạng `lock_id` duy nhất. Một luồng chỉ được phép
    /// xin khóa mới có `lock_id` lớn hơn mọi khóa mà luồng đó đang giữ.
    #[derive(Debug, Clone, Default)]
    pub struct LockOrderChecker {
        held_by_thread: BTreeMap<u32, Vec<u32>>,
    }

    impl LockOrderChecker {
        pub fn new() -> Self {
            Self::default()
        }

        /// Xin khóa `lock_id` cho `thread_id`; từ chối ngay nếu vi phạm thứ tự tăng dần.
        pub fn acquire(&mut self, thread_id: u32, lock_id: u32) -> Result<(), OsError> {
            let held = self.held_by_thread.entry(thread_id).or_default();
            if let Some(&max_held) = held.iter().max()
                && lock_id <= max_held
            {
                return Err(OsError::LockOrderViolation {
                    thread_id,
                    held_lock: max_held,
                    requested_lock: lock_id,
                });
            }
            held.push(lock_id);
            Ok(())
        }

        /// Trả lại khóa `lock_id` từ `thread_id`.
        pub fn release(&mut self, thread_id: u32, lock_id: u32) -> Result<(), OsError> {
            let Some(held) = self.held_by_thread.get_mut(&thread_id) else {
                return Err(OsError::InvalidConfig(
                    "luồng chưa giữ khóa nào để giải phóng",
                ));
            };
            let Some(pos) = held.iter().rposition(|&id| id == lock_id) else {
                return Err(OsError::InvalidConfig(
                    "luồng không giữ khóa được yêu cầu trả",
                ));
            };
            held.remove(pos);
            Ok(())
        }
    }

    /// Trạng thái hệ thống cho Thuật toán Chủ nhà băng (Dijkstra's Banker's Algorithm).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct BankerState {
        max: Vec<Vec<u64>>,
        allocated: Vec<Vec<u64>>,
        available: Vec<u64>,
    }

    impl BankerState {
        /// Khởi tạo và xác thực tính nhất quán của ma trận `max`, `allocated` và vector `available`.
        pub fn new(
            max: Vec<Vec<u64>>,
            allocated: Vec<Vec<u64>>,
            available: Vec<u64>,
        ) -> Result<Self, OsError> {
            if max.len() != allocated.len() {
                return Err(OsError::InvalidConfig(
                    "số tiến trình trong max và allocated phải bằng nhau",
                ));
            }
            let m = available.len();
            for (max_row, alloc_row) in max.iter().zip(&allocated) {
                if max_row.len() != m || alloc_row.len() != m {
                    return Err(OsError::InvalidConfig(
                        "số loại tài nguyên ở từng hàng phải khớp với vector available",
                    ));
                }
                for (&alloc_val, &max_val) in alloc_row.iter().zip(max_row) {
                    if alloc_val > max_val {
                        return Err(OsError::InvalidConfig(
                            "tài nguyên đã cấp (allocated) không được vượt quá nhu cầu tối đa (max)",
                        ));
                    }
                }
            }
            Ok(Self {
                max,
                allocated,
                available,
            })
        }

        /// Tìm một thứ tự hoàn thành an toàn cho tất cả tiến trình, hoặc `None` nếu không an toàn.
        pub fn safe_sequence(&self) -> Option<Vec<usize>> {
            let n = self.max.len();
            let m = self.available.len();
            let mut work = self.available.clone();
            let mut finish = vec![false; n];
            let mut order = Vec::with_capacity(n);

            for _ in 0..n {
                let i = (0..n).find(|&i| {
                    !finish[i] && (0..m).all(|j| self.max[i][j] - self.allocated[i][j] <= work[j])
                })?;
                for (w, &alloc) in work.iter_mut().zip(&self.allocated[i]) {
                    *w = w.saturating_add(alloc);
                }
                finish[i] = true;
                order.push(i);
            }
            Some(order)
        }

        /// Thẩm định yêu cầu cấp thêm tài nguyên của tiến trình `pid_idx`.
        ///
        /// Nếu cấp phát đẩy hệ thống sang trạng thái không an toàn, hoàn tác toàn bộ và trả lỗi.
        pub fn request_resources(
            &mut self,
            pid_idx: usize,
            request: &[u64],
        ) -> Result<Vec<usize>, OsError> {
            if pid_idx >= self.max.len() || request.len() != self.available.len() {
                return Err(OsError::InvalidConfig(
                    "chỉ số tiến trình hoặc độ dài request sai",
                ));
            }
            for (j, &req) in request.iter().enumerate() {
                let need = self.max[pid_idx][j] - self.allocated[pid_idx][j];
                if req > need {
                    return Err(OsError::UnsafeState {
                        reason: "yêu cầu vượt quá nhu cầu tối đa đã khai báo",
                    });
                }
                if req > self.available[j] {
                    return Err(OsError::UnsafeState {
                        reason: "tài nguyên khả dụng hiện tại không đủ",
                    });
                }
            }

            // Cấp phát thử nghiệm
            for (j, &req) in request.iter().enumerate() {
                self.available[j] -= req;
                self.allocated[pid_idx][j] += req;
            }

            if let Some(seq) = self.safe_sequence() {
                Ok(seq)
            } else {
                // Hoàn tác để giữ hệ thống ở trạng thái an toàn trước đó
                for (j, &req) in request.iter().enumerate() {
                    self.available[j] += req;
                    self.allocated[pid_idx][j] -= req;
                }
                Err(OsError::UnsafeState {
                    reason: "cấp phát sẽ đẩy hệ thống vào trạng thái không an toàn (nguy cơ bế tắc)",
                })
            }
        }
    }

    /// Kiểm tra nhanh trạng thái an toàn theo Thuật toán Chủ nhà băng.
    pub fn safe_state(
        max: &[Vec<u64>],
        allocated: &[Vec<u64>],
        available: &[u64],
    ) -> Result<Option<Vec<usize>>, OsError> {
        let state = BankerState::new(max.to_vec(), allocated.to_vec(), available.to_vec())?;
        Ok(state.safe_sequence())
    }
}

fn main() {
    println!("══════════════════════════════════════════════════════════════════════");
    println!("   CHƯƠNG 64: HỆ ĐIỀU HÀNH TỪ BÊN TRONG — LẬP LỊCH, BỘ NHỚ ẢO, BẾ TẮC  ");
    println!("══════════════════════════════════════════════════════════════════════");

    let mut demo_pcb = Process::try_new(99, "init", 0, 1, 0).expect("PCB hợp lệ");
    demo_pcb
        .transition_to(ProcessState::Ready)
        .expect("New -> Ready");
    demo_pcb
        .transition_to(ProcessState::Running)
        .expect("Ready -> Running");
    demo_pcb
        .transition_to(ProcessState::Waiting)
        .expect("Running -> Waiting");
    demo_pcb
        .transition_to(ProcessState::Ready)
        .expect("Waiting -> Ready");
    demo_pcb
        .transition_to(ProcessState::Running)
        .expect("Ready -> Running");
    demo_pcb
        .transition_to(ProcessState::Finished)
        .expect("Running -> Finished");
    println!(
        "\n0. Vòng đời PCB [{}]: kết thúc tại trạng thái {:?}",
        demo_pcb.name, demo_pcb.state
    );

    let make_processes = || {
        vec![
            Process::new(1, "video-render", 0, 10, 2),
            Process::new(2, "ui-click", 1, 2, 1),
            Process::new(3, "lsp-check", 2, 4, 1),
            Process::new(4, "backup-sync", 3, 6, 3),
        ]
    };

    println!("\n1. LẬP LỊCH CPU — so sánh 5 thuật toán trên cùng tập tiến trình");
    let mlfq = schedule_mlfq(make_processes(), &MlfqConfig::standard()).expect("MLFQ hợp lệ");
    for (name, result) in [
        ("FCFS       ", schedule_fcfs(make_processes())),
        ("SJF        ", schedule_sjf(make_processes())),
        ("SRTF       ", schedule_srtf(make_processes())),
        ("Round-Robin", schedule_round_robin(make_processes(), 3)),
        ("MLFQ       ", mlfq),
    ] {
        println!(
            "   {} | chờ TB = {:>5.2} | đáp ứng TB = {:>5.2} | quay vòng TB = {:>5.2} | CS = {}",
            name,
            result.avg_wait,
            result.avg_response,
            result.mean_turnaround,
            result.context_switches
        );
    }

    println!("\n2. BỘ NHỚ ẢO — MMU, TLB VÀ QUYỀN BẢO VỆ TRANG (W^X)");
    let mut mmu = SimulatedMmu::new(MmuConfig::standard()).expect("cấu hình MMU hợp lệ");
    mmu.map_page(0x0010, 42, true, PagePermissions::code());
    mmu.map_page(0x0020, 77, true, PagePermissions::data());
    assert!(PagePermissions::code().is_wx_compliant());
    assert!(PagePermissions::read_only().is_wx_compliant());

    let first = mmu
        .translate(0x0010 * 4096 + 0x234, AccessKind::Execute)
        .expect("trang mã cho phép Execute");
    let second = mmu
        .translate(0x0010 * 4096 + 0x240, AccessKind::Read)
        .expect("lần 2 trúng TLB");
    let wx_blocked = mmu.translate(0x0010 * 4096, AccessKind::Write);
    println!(
        "   Lần 1: tlb_hit={}, pa=0x{:X}, latency={}ns | Lần 2: tlb_hit={}, latency={}ns",
        first.tlb_hit, first.physical_addr, first.latency_ns, second.tlb_hit, second.latency_ns
    );
    println!(
        "   Ghi vào trang mã (.text) bị phần cứng chặn: {:?}",
        wx_blocked.unwrap_err()
    );
    mmu.on_context_switch();
    let after_switch = mmu
        .translate(0x0020 * 4096, AccessKind::Write)
        .expect("trang dữ liệu ghi được");
    println!(
        "   Sau chuyển ngữ cảnh (flush TLB): tlb_hit={}, dirty={}",
        after_switch.tlb_hit,
        mmu.page_entry(0x0020).expect("tồn tại").dirty
    );
    println!("   Thống kê MMU: {:?}", mmu.stats());

    println!("\n3. THAY TRANG & NGHỊCH LÝ BÉLÁDY");
    let refs = [
        7u64, 0, 1, 2, 0, 3, 0, 4, 2, 3, 0, 3, 2, 1, 2, 0, 1, 7, 0, 1,
    ];
    for (name, res) in [
        ("FIFO ", fifo_replace(&refs, 3)),
        ("Clock", clock_replace(&refs, 3)),
        ("LRU  ", lru_replace(&refs, 3)),
        ("OPT  ", optimal_replacement(&refs, 3)),
    ] {
        println!(
            "   {} | {} lỗi trang | hit_ratio = {:.1}%",
            name,
            res.page_faults,
            res.hit_ratio() * 100.0
        );
    }
    let belady = [1u64, 2, 3, 4, 1, 2, 5, 1, 2, 3, 4, 5];
    println!(
        "   Bélády trên FIFO: 3 khung = {} lỗi -> 4 khung = {} lỗi (TĂNG!)",
        fifo_replace(&belady, 3).page_faults,
        fifo_replace(&belady, 4).page_faults
    );
    println!(
        "   LRU miễn nhiễm  : 3 khung = {} lỗi -> 4 khung = {} lỗi",
        lru_replace(&belady, 3).page_faults,
        lru_replace(&belady, 4).page_faults
    );

    println!("\n4. BẾ TẮC — PHÁT HIỆN, THỨ TỰ KHÓA & CHỦ NHÀ BĂNG");
    let mut wfg = WaitForGraph::new();
    wfg.add_wait(1, 2);
    wfg.add_wait(2, 3);
    wfg.add_wait(3, 1);
    println!(
        "   WaitForGraph P1->P2->P3->P1: {:?}",
        wfg.verify_deadlock_free().unwrap_err()
    );
    wfg.remove_process(3);
    println!(
        "   Sau thu hồi P3: an toàn = {}",
        wfg.verify_deadlock_free().is_ok()
    );

    let mut locks = LockOrderChecker::new();
    locks.acquire(1, 10).expect("khóa #10");
    locks.acquire(1, 20).expect("khóa #20");
    let inversion = locks.acquire(1, 5);
    println!(
        "   Thứ tự khóa ngược (#20 -> #5): {:?}",
        inversion.unwrap_err()
    );
    locks.release(1, 20).expect("nhả #20");
    locks.release(1, 10).expect("nhả #10");

    let max = vec![
        vec![7, 5, 3],
        vec![3, 2, 2],
        vec![9, 0, 2],
        vec![2, 2, 2],
        vec![4, 3, 3],
    ];
    let alloc = vec![
        vec![0, 1, 0],
        vec![2, 0, 0],
        vec![3, 0, 2],
        vec![2, 1, 1],
        vec![0, 0, 2],
    ];
    let safe_seq = safe_state(&max, &alloc, &[3, 3, 2]).expect("ma trận hợp lệ");
    println!("   Chuỗi an toàn Banker: {:?}", safe_seq);
    let mut banker = BankerState::new(max, alloc, vec![3, 3, 2]).expect("hợp lệ");
    let after_req = banker.request_resources(1, &[1, 0, 2]);
    println!("   Yêu cầu P1 xin [1, 0, 2]: {:?}", after_req);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_workload() -> Vec<Process> {
        vec![
            Process::new(1, "A", 0, 5, 1),
            Process::new(2, "B", 1, 3, 2),
            Process::new(3, "C", 2, 1, 3),
        ]
    }

    #[test]
    fn process_try_new_validates_burst_and_name() {
        assert!(matches!(
            Process::try_new(1, "ok", 0, 0, 1),
            Err(OsError::InvalidProcess { pid: 1, .. })
        ));
        assert!(matches!(
            Process::try_new(2, "   ", 0, 4, 1),
            Err(OsError::InvalidProcess { pid: 2, .. })
        ));
        let p = Process::try_new(3, "worker", 5, 10, 2).unwrap();
        assert_eq!(p.remaining, 10);
        assert_eq!(p.state, ProcessState::New);
    }

    #[test]
    fn process_state_transitions_enforce_five_state_machine() {
        let mut p = Process::new(10, "io-task", 0, 4, 1);
        assert!(p.transition_to(ProcessState::Finished).is_err());
        assert!(p.transition_to(ProcessState::Ready).is_ok());
        assert!(p.transition_to(ProcessState::Running).is_ok());
        assert!(p.transition_to(ProcessState::Waiting).is_ok());
        assert!(p.transition_to(ProcessState::Finished).is_err());
        assert!(p.transition_to(ProcessState::Ready).is_ok());
        assert!(p.transition_to(ProcessState::Running).is_ok());
        assert!(p.transition_to(ProcessState::Finished).is_ok());
    }

    #[test]
    fn fcfs_runs_in_arrival_order_and_computes_metrics() {
        let result = schedule_fcfs(sample_workload());
        assert_eq!(result.processes[0].end, Some(5));
        assert_eq!(result.processes[1].end, Some(8));
        assert_eq!(result.processes[2].end, Some(9));
        assert_eq!(result.timeline.len(), 9);
        assert_eq!(result.context_switches, 2);
        assert_eq!(result.idle_ticks, 0);
        assert!((result.cpu_utilization - 1.0).abs() < 1e-9);
    }

    #[test]
    fn fcfs_handles_empty_workload_and_idle_gap() {
        let empty = schedule_fcfs(Vec::new());
        assert_eq!(empty.timeline.len(), 0);
        assert_eq!(empty.avg_wait, 0.0);
        assert_eq!(empty.cpu_utilization, 0.0);

        let gapped = schedule_fcfs(vec![
            Process::new(1, "early", 2, 3, 1),
            Process::new(2, "late", 10, 2, 1),
        ]);
        assert_eq!(gapped.idle_ticks, 7); // 0..2 và 5..10
        assert_eq!(gapped.timeline.len(), 5);
        assert!((gapped.cpu_utilization - (5.0 / 12.0)).abs() < 1e-9);
    }

    #[test]
    fn sjf_beats_fcfs_on_average_wait() {
        let f = schedule_fcfs(sample_workload());
        let s = schedule_sjf(sample_workload());
        assert!(s.avg_wait <= f.avg_wait);
        assert_eq!(s.timeline.len(), 9);
    }

    #[test]
    fn sjf_jumps_over_huge_arrival_gap_cleanly() {
        let procs = vec![
            Process::new(1, "long-wait", 1_000_000_000, 3, 1),
            Process::new(2, "second", 1_000_000_001, 2, 1),
        ];
        let res = schedule_sjf(procs);
        assert_eq!(res.idle_ticks, 1_000_000_000);
        assert_eq!(res.timeline.len(), 5);
    }

    #[test]
    fn srtf_preempts_and_never_waits_longer_than_sjf() {
        let procs = || {
            vec![
                Process::new(1, "long", 0, 8, 1),
                Process::new(2, "short-1", 1, 4, 1),
                Process::new(3, "short-2", 2, 2, 1),
            ]
        };
        let srtf = schedule_srtf(procs());
        let sjf = schedule_sjf(procs());
        assert!(srtf.avg_wait <= sjf.avg_wait);
        assert!(srtf.avg_response <= sjf.avg_response);
        assert_eq!(srtf.timeline.len(), 14);
        assert!(srtf.context_switches > sjf.context_switches);
    }

    #[test]
    fn round_robin_rejects_zero_quantum() {
        let res = try_schedule_round_robin(sample_workload(), 0);
        assert!(matches!(res, Err(OsError::InvalidConfig(_))));
    }

    #[test]
    fn round_robin_starves_nobody_and_preserves_total_burst() {
        let result = schedule_round_robin(sample_workload(), 2);
        assert!(result.processes.iter().all(|p| p.end.is_some()));
        assert!(result.processes.iter().all(|p| p.remaining == 0));
        assert!(
            result
                .processes
                .iter()
                .all(|p| p.state == ProcessState::Finished)
        );
        assert_eq!(result.timeline.len(), 9);
    }

    #[test]
    fn round_robin_context_switches_drop_when_quantum_grows() {
        let workload = || {
            vec![
                Process::new(1, "p1", 0, 10, 1),
                Process::new(2, "p2", 0, 10, 1),
                Process::new(3, "p3", 0, 10, 1),
            ]
        };
        let rr_small = schedule_round_robin(workload(), 1);
        let rr_large = schedule_round_robin(workload(), 10);
        assert!(rr_small.context_switches > rr_large.context_switches);
        assert_eq!(rr_large.context_switches, 2);
    }

    #[test]
    fn mlfq_favors_short_interactive_jobs_over_long_batch() {
        let workload = vec![
            Process::new(1, "batch", 0, 20, 2),
            Process::new(2, "interactive", 2, 2, 1),
        ];
        let res = schedule_mlfq(workload, &MlfqConfig::standard()).unwrap();
        let interactive = res.processes.iter().find(|p| p.pid == 2).unwrap();
        // Việc ngắn 2 nhịp đến ở t=2 phải xong cực sớm ở hàng 0
        assert!(interactive.turnaround_time().unwrap() <= 3);
        assert_eq!(res.timeline.len(), 22);
    }

    #[test]
    fn mlfq_priority_boost_prevents_starvation() {
        let mut procs = vec![Process::new(1, "old-batch", 0, 8, 1)];
        for i in 0..10 {
            procs.push(Process::new(10 + i, "burst", 1 + i as u64, 2, 1));
        }
        let cfg = MlfqConfig {
            quantums: vec![1, 2, 4],
            boost_interval: 10,
        };
        let res = schedule_mlfq(procs, &cfg).unwrap();
        assert!(res.processes.iter().all(|p| p.end.is_some()));
        assert_eq!(res.timeline.len(), 28);
    }

    #[test]
    fn mlfq_rejects_invalid_config() {
        let bad_q = MlfqConfig {
            quantums: vec![2, 0],
            boost_interval: 10,
        };
        assert!(matches!(
            schedule_mlfq(sample_workload(), &bad_q),
            Err(OsError::InvalidConfig(_))
        ));

        let bad_boost = MlfqConfig {
            quantums: vec![2, 4],
            boost_interval: 0,
        };
        assert!(matches!(
            schedule_mlfq(sample_workload(), &bad_boost),
            Err(OsError::InvalidConfig(_))
        ));
    }

    #[test]
    fn mmu_translates_virtual_to_physical_and_hits_tlb() {
        let mut mmu = SimulatedMmu::new(MmuConfig::standard()).unwrap();
        mmu.map_page(5, 100, true, PagePermissions::data());

        let r1 = mmu.translate(5 * 4096 + 0x123, AccessKind::Read).unwrap();
        assert!(!r1.tlb_hit);
        assert_eq!(r1.physical_addr, 100 * 4096 + 0x123);
        assert_eq!(r1.latency_ns, 100);

        let r2 = mmu.translate(5 * 4096 + 0x200, AccessKind::Write).unwrap();
        assert!(r2.tlb_hit);
        assert_eq!(r2.physical_addr, 100 * 4096 + 0x200);
        assert_eq!(r2.latency_ns, 1);
        assert!(mmu.page_entry(5).unwrap().dirty);
    }

    #[test]
    fn mmu_enforces_wx_and_unmapped_page_faults() {
        let mut mmu = SimulatedMmu::new(MmuConfig::standard()).unwrap();
        mmu.map_page(1, 10, true, PagePermissions::code());
        mmu.map_page(2, 20, false, PagePermissions::data());

        assert!(PagePermissions::code().is_wx_compliant());
        assert!(PagePermissions::data().is_wx_compliant());
        assert!(
            !PagePermissions {
                read: true,
                write: true,
                execute: true
            }
            .is_wx_compliant()
        );

        let deny = mmu.translate(4096, AccessKind::Write);
        assert!(matches!(
            deny,
            Err(OsError::PermissionDenied {
                virtual_page: 1,
                required: "Write"
            })
        ));

        let fault = mmu.translate(2 * 4096, AccessKind::Read);
        assert!(matches!(
            fault,
            Err(OsError::PageFaultUnmapped { virtual_page: 2 })
        ));
        assert_eq!(mmu.stats().page_faults, 1);
    }

    #[test]
    fn mmu_context_switch_flushes_tlb() {
        let mut mmu = SimulatedMmu::new(MmuConfig::standard()).unwrap();
        mmu.map_page(3, 50, true, PagePermissions::read_only());
        assert!(!mmu.translate(3 * 4096, AccessKind::Read).unwrap().tlb_hit);
        assert!(mmu.translate(3 * 4096, AccessKind::Read).unwrap().tlb_hit);

        mmu.on_context_switch();
        assert!(!mmu.translate(3 * 4096, AccessKind::Read).unwrap().tlb_hit);
    }

    #[test]
    fn mmu_rejects_invalid_page_size_or_zero_tlb() {
        let mut cfg = MmuConfig::standard();
        cfg.page_size = 3000;
        assert!(matches!(
            SimulatedMmu::new(cfg),
            Err(OsError::InvalidConfig(_))
        ));

        cfg.page_size = 4096;
        cfg.tlb_capacity = 0;
        assert!(matches!(
            SimulatedMmu::new(cfg),
            Err(OsError::InvalidConfig(_))
        ));
    }

    #[test]
    fn paging_rejects_zero_frames() {
        assert!(matches!(
            try_fifo_replace(&[1, 2], 0),
            Err(OsError::InvalidConfig(_))
        ));
        assert!(matches!(
            try_lru_replace(&[1, 2], 0),
            Err(OsError::InvalidConfig(_))
        ));
        assert!(matches!(
            try_clock_replace(&[1, 2], 0),
            Err(OsError::InvalidConfig(_))
        ));
        assert!(matches!(
            try_optimal_replacement(&[1, 2], 0),
            Err(OsError::InvalidConfig(_))
        ));
    }

    #[test]
    fn optimal_replacement_is_a_lower_bound() {
        let refs = [
            7u64, 0, 1, 2, 0, 3, 0, 4, 2, 3, 0, 3, 2, 1, 2, 0, 1, 7, 0, 1,
        ];
        let opt = optimal_replacement(&refs, 3).page_faults;
        let lru = lru_replace(&refs, 3).page_faults;
        let clock = clock_replace(&refs, 3).page_faults;
        let fifo = fifo_replace(&refs, 3).page_faults;
        assert!(opt <= lru);
        assert!(opt <= clock);
        assert!(opt <= fifo);
    }

    #[test]
    fn belady_anomaly_is_real_for_fifo() {
        let refs = [1u64, 2, 3, 4, 1, 2, 5, 1, 2, 3, 4, 5];
        let three = fifo_replace(&refs, 3).page_faults;
        let four = fifo_replace(&refs, 4).page_faults;
        assert_eq!(three, 9);
        assert_eq!(four, 10);
        assert!(four > three);
    }

    #[test]
    fn lru_is_immune_to_belady() {
        let refs = [1u64, 2, 3, 4, 1, 2, 5, 1, 2, 3, 4, 5];
        let three = lru_replace(&refs, 3).page_faults;
        let four = lru_replace(&refs, 4).page_faults;
        assert!(four <= three);
    }

    #[test]
    fn clock_replacement_second_chance_works_and_never_loops() {
        let refs = [
            7u64, 0, 1, 2, 0, 3, 0, 4, 2, 3, 0, 3, 2, 1, 2, 0, 1, 7, 0, 1,
        ];
        let clock = clock_replace(&refs, 3);
        assert_eq!(clock.page_faults + clock.page_hits, refs.len());
        assert!(clock.hit_ratio() > 0.0);

        // Trường hợp mọi trang đều có bit tham chiếu = 1: vòng Clock quét đúng 1 vòng rồi đuổi
        let all_ref = [1u64, 2, 3, 1, 2, 3, 4];
        let res = clock_replace(&all_ref, 3);
        assert_eq!(res.page_faults, 4);
        assert_eq!(res.evictions, 1);
    }

    #[test]
    fn enough_frames_means_only_compulsory_faults() {
        let refs = [1u64, 2, 3, 1, 2, 3, 1, 2, 3];
        assert_eq!(lru_replace(&refs, 5).page_faults, 3);
        assert_eq!(fifo_replace(&refs, 5).page_faults, 3);
        assert_eq!(clock_replace(&refs, 5).page_faults, 3);
        assert_eq!(optimal_replacement(&refs, 5).page_faults, 3);
    }

    #[test]
    fn wait_for_graph_detects_cycle_and_self_loop() {
        let mut g = WaitForGraph::new();
        g.add_wait(1, 2);
        g.add_wait(2, 3);
        g.add_wait(3, 1);
        let cycle = g.has_deadlock().expect("phải có chu trình");
        assert_eq!(cycle, vec![1, 2, 3]);
        assert!(matches!(
            g.verify_deadlock_free(),
            Err(OsError::DeadlockDetected { .. })
        ));

        let mut self_loop = WaitForGraph::new();
        self_loop.add_wait(7, 7);
        assert_eq!(self_loop.has_deadlock(), Some(vec![7]));
    }

    #[test]
    fn wait_for_graph_acyclic_and_removal_clears_deadlock() {
        let mut g = WaitForGraph::new();
        g.add_wait(1, 2);
        g.add_wait(2, 3);
        g.add_wait(1, 3);
        assert_eq!(g.has_deadlock(), None);
        assert!(g.verify_deadlock_free().is_ok());

        g.add_wait(3, 1);
        assert!(g.has_deadlock().is_some());
        g.remove_process(3);
        assert!(g.verify_deadlock_free().is_ok());
    }

    #[test]
    fn lock_order_checker_allows_ascending_and_blocks_inversion() {
        let mut checker = LockOrderChecker::new();
        assert!(checker.acquire(1, 10).is_ok());
        assert!(checker.acquire(1, 20).is_ok());
        assert!(matches!(
            checker.acquire(1, 15),
            Err(OsError::LockOrderViolation {
                thread_id: 1,
                held_lock: 20,
                requested_lock: 15
            })
        ));
        assert!(checker.acquire(2, 10).is_ok());
        assert!(checker.release(1, 20).is_ok());
        assert!(checker.release(1, 10).is_ok());
        assert!(checker.acquire(1, 5).is_ok());
    }

    #[test]
    fn banker_classic_example_is_safe_and_detects_unsafe() {
        let max = vec![
            vec![7, 5, 3],
            vec![3, 2, 2],
            vec![9, 0, 2],
            vec![2, 2, 2],
            vec![4, 3, 3],
        ];
        let alloc = vec![
            vec![0, 1, 0],
            vec![2, 0, 0],
            vec![3, 0, 2],
            vec![2, 1, 1],
            vec![0, 0, 2],
        ];
        assert_eq!(
            safe_state(&max, &alloc, &[3, 3, 2]).unwrap(),
            Some(vec![1, 3, 0, 2, 4])
        );
        assert_eq!(safe_state(&max, &alloc, &[0, 0, 0]).unwrap(), None);
    }

    #[test]
    fn banker_request_rolls_back_on_unsafe_state() {
        let max = vec![
            vec![7, 5, 3],
            vec![3, 2, 2],
            vec![9, 0, 2],
            vec![2, 2, 2],
            vec![4, 3, 3],
        ];
        let alloc = vec![
            vec![0, 1, 0],
            vec![2, 0, 0],
            vec![3, 0, 2],
            vec![2, 1, 1],
            vec![0, 0, 2],
        ];
        let mut banker = BankerState::new(max, alloc, vec![3, 3, 2]).unwrap();
        // Yêu cầu hợp lệ P1 xin (1, 0, 2) -> vẫn an toàn
        assert!(banker.request_resources(1, &[1, 0, 2]).is_ok());

        // Yêu cầu làm cạn tài nguyên mà chưa đủ cho bất kỳ ai xong -> hoàn tác
        let denied = banker.request_resources(0, &[0, 2, 0]);
        assert!(matches!(denied, Err(OsError::UnsafeState { .. })));
        // Trạng thái trước đó vẫn nguyên vẹn, chuỗi an toàn còn nguyên
        assert!(banker.safe_sequence().is_some());
    }

    #[test]
    fn banker_rejects_invalid_matrix_dimensions() {
        assert!(matches!(
            BankerState::new(vec![vec![1, 1]], vec![vec![0, 0], vec![0, 0]], vec![1, 1]),
            Err(OsError::InvalidConfig(_))
        ));
        assert!(matches!(
            BankerState::new(vec![vec![1, 1]], vec![vec![2, 0]], vec![1, 1]),
            Err(OsError::InvalidConfig(_))
        ));
    }
}
