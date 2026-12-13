#![forbid(unsafe_code)]

//! Chương 15: Hàm ẩn danh (`Closures`), các chế độ bắt giữ môi trường (`Fn`, `FnMut`, `FnOnce`),
//! từ khóa `move`, bắt giữ tách rời trường (*Disjoint Field Capture*), ép kiểu con trỏ hàm `fn`,
//! trả về closure (`-> impl Fn`), đa luồng `Send + 'static` và điều phối động `Box<dyn Fn*>`.

/// Mô-đun 1: Kiểu miền sự kiện, lỗi điều phối, thẻ bảo mật dùng một lần (`FnOnce`)
/// và không gian làm việc minh họa bắt giữ tách rời trường (*Disjoint Field Capture*).
pub mod events {
    use std::fmt::{self, Display};

    /// Lỗi miền trong quá trình kiểm chứng sự kiện, hạn mức và điều phối closure.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum DispatchError {
        EmptyTaskName,
        BlankChannel,
        BlankSecret,
        ZeroPayload,
        ZeroRetries,
        ZeroQuota,
        MaxAttemptsExceeded { attempts: u32, last_reason: String },
    }

    impl Display for DispatchError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::EmptyTaskName => write!(f, "tên tác vụ hoặc bus không được để trống"),
                Self::BlankChannel => write!(f, "tên kênh sự kiện không được để trống"),
                Self::BlankSecret => write!(f, "mã bí mật một lần không được để trống"),
                Self::ZeroPayload => write!(f, "kích thước gói sự kiện phải lớn hơn 0 byte"),
                Self::ZeroRetries => write!(f, "số lần thử tối đa phải lớn hơn 0"),
                Self::ZeroQuota => write!(f, "hạn mức lưu lượng phải lớn hơn 0"),
                Self::MaxAttemptsExceeded {
                    attempts,
                    last_reason,
                } => write!(
                    f,
                    "thất bại sau {attempts} lần thử, lý do cuối: {last_reason}"
                ),
            }
        }
    }

    impl std::error::Error for DispatchError {}

    /// Gói sự kiện cổng thanh toán đã qua kiểm chứng bất biến.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct EventPacket {
        id: u64,
        channel: String,
        payload_bytes: usize,
    }

    impl EventPacket {
        /// Tạo gói sự kiện mới, từ chối kênh rỗng hoặc kích thước bằng 0.
        pub fn new(
            id: u64,
            channel: impl Into<String>,
            payload_bytes: usize,
        ) -> Result<Self, DispatchError> {
            let channel_owned = channel.into();
            let trimmed = channel_owned.trim();
            if trimmed.is_empty() {
                return Err(DispatchError::BlankChannel);
            }
            if payload_bytes == 0 {
                return Err(DispatchError::ZeroPayload);
            }
            Ok(Self {
                id,
                channel: trimmed.to_string(),
                payload_bytes,
            })
        }

        /// Mã định danh số nguyên của sự kiện.
        pub fn id(&self) -> u64 {
            self.id
        }

        /// Tên kênh phát sinh sự kiện (đã cắt khoảng trắng hai đầu).
        pub fn channel(&self) -> &str {
            &self.channel
        }

        /// Độ lớn dữ liệu tải tính theo byte.
        pub fn payload_bytes(&self) -> usize {
            self.payload_bytes
        }
    }

    /// Thẻ bí mật chỉ được phép tiêu thụ duy nhất một lần (không cài `Clone` hay `Copy`).
    #[derive(Debug, PartialEq, Eq)]
    pub struct OneTimeToken {
        secret: String,
        issued_at_seq: u64,
    }

    impl OneTimeToken {
        /// Phát hành thẻ bí mật một lần, từ chối chuỗi trống.
        pub fn new(secret: impl Into<String>, issued_at_seq: u64) -> Result<Self, DispatchError> {
            let raw = secret.into();
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                return Err(DispatchError::BlankSecret);
            }
            Ok(Self {
                secret: trimmed.to_string(),
                issued_at_seq,
            })
        }

        /// Số thứ tự phát hành của thẻ.
        pub fn issued_at_seq(&self) -> u64 {
            self.issued_at_seq
        }

        /// Xem bản che giấu an toàn qua tham chiếu đọc `&self` (không tiêu thụ thẻ).
        pub fn masked_preview(&self) -> String {
            let prefix: String = self.secret.chars().take(3).collect();
            format!("{prefix}***#{}", self.issued_at_seq)
        }

        /// Tiêu thụ trọn quyền sở hữu `self` và giải phóng giá trị bí mật đúng một lần.
        pub fn consume(self) -> String {
            self.secret
        }
    }

    /// Cấu trúc có các trường độc lập nhằm minh họa Bắt giữ Tách rời Trường (Rust 2021/2024).
    /// Một closure ghi vào `metrics_log` chỉ mượn `&mut self.metrics_log`,
    /// nên `readonly_tag` vẫn đọc được và `secret_token` vẫn move độc lập được.
    #[derive(Debug)]
    pub struct DisjointWorkspace {
        pub metrics_log: Vec<String>,
        pub secret_token: OneTimeToken,
        pub readonly_tag: String,
    }

    impl DisjointWorkspace {
        /// Khởi tạo không gian làm việc với nhãn đọc và thẻ bảo mật một lần.
        pub fn new(
            readonly_tag: impl Into<String>,
            secret_token: OneTimeToken,
        ) -> Result<Self, DispatchError> {
            let tag = readonly_tag.into();
            if tag.trim().is_empty() {
                return Err(DispatchError::EmptyTaskName);
            }
            Ok(Self {
                metrics_log: Vec::new(),
                secret_token,
                readonly_tag: tag.trim().to_string(),
            })
        }
    }
}

/// Mô-đun 2: Điều phối tĩnh `Fn` / `FnMut` / `FnOnce`, nhà máy closure `-> impl Fn*`,
/// ép kiểu con trỏ hàm `fn`, đa luồng `Send + 'static` và đo bố cục ABI thực tế.
pub mod dispatcher {
    use std::mem::{size_of, size_of_val};
    use std::thread;

    use super::events::{DispatchError, EventPacket};

    /// Dấu vết thực thi chuẩn hóa sau khi chạy một tác vụ closure.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct DispatchTrace {
        pub task_name: String,
        pub invocations: usize,
        pub outputs: Vec<String>,
    }

    /// Báo cáo kích thước byte thực tế của các dạng hàm và closure trên kiến trúc hiện hành.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct ClosureLayoutMetrics {
        pub word_bytes: usize,
        pub fn_ptr_bytes: usize,
        pub non_capturing_zst_bytes: usize,
        pub single_ref_capture_bytes: usize,
        pub mut_ref_capture_bytes: usize,
        pub owned_string_capture_bytes: usize,
        pub dyn_fn_box_bytes: usize,
        pub dyn_fn_mut_box_bytes: usize,
        pub dyn_fn_once_box_bytes: usize,
    }

    fn validate_task_name(task_name: &str) -> Result<String, DispatchError> {
        let trimmed = task_name.trim();
        if trimmed.is_empty() {
            return Err(DispatchError::EmptyTaskName);
        }
        Ok(trimmed.to_string())
    }

    /// Giao ước `Fn`: chỉ mượn đọc bất biến (`&self`), gọi lặp lại an toàn 2 lần liên tiếp.
    pub fn exec_read<F>(task_name: &str, action: F) -> Result<DispatchTrace, DispatchError>
    where
        F: Fn() -> String,
    {
        let name = validate_task_name(task_name)?;
        let first = action();
        let second = action();
        Ok(DispatchTrace {
            task_name: name,
            invocations: 2,
            outputs: vec![first, second],
        })
    }

    /// Giao ước `FnMut`: cần `&mut action` vì thân closure biến đổi trạng thái đã bắt giữ.
    pub fn exec_mutate<F>(
        task_name: &str,
        mut action: F,
        iterations: usize,
    ) -> Result<DispatchTrace, DispatchError>
    where
        F: FnMut(usize) -> String,
    {
        let name = validate_task_name(task_name)?;
        let mut outputs = Vec::with_capacity(iterations);
        for step in 1..=iterations {
            outputs.push(action(step));
        }
        Ok(DispatchTrace {
            task_name: name,
            invocations: iterations,
            outputs,
        })
    }

    /// Giao ước `FnOnce`: tiêu thụ `action` theo giá trị (`self`), chỉ gọi được tối đa 1 lần.
    pub fn exec_consume<F>(task_name: &str, action: F) -> Result<DispatchTrace, DispatchError>
    where
        F: FnOnce() -> String,
    {
        let name = validate_task_name(task_name)?;
        let output = action();
        Ok(DispatchTrace {
            task_name: name,
            invocations: 1,
            outputs: vec![output],
        })
    }

    /// Thực thi tác vụ có thử lại nhiều lần: cả `operation` lẫn `on_attempt` đều là `FnMut`.
    pub fn run_with_retry<Op, Obs>(
        max_attempts: u32,
        mut operation: Op,
        mut on_attempt: Obs,
    ) -> Result<String, DispatchError>
    where
        Op: FnMut(u32) -> Result<String, String>,
        Obs: FnMut(u32, Result<&str, &str>),
    {
        if max_attempts == 0 {
            return Err(DispatchError::ZeroRetries);
        }
        let mut last_reason = String::new();
        for attempt in 1..=max_attempts {
            match operation(attempt) {
                Ok(value) => {
                    on_attempt(attempt, Ok(value.as_str()));
                    return Ok(value);
                }
                Err(reason) => {
                    on_attempt(attempt, Err(reason.as_str()));
                    last_reason = reason;
                }
            }
        }
        Err(DispatchError::MaxAttemptsExceeded {
            attempts: max_attempts,
            last_reason,
        })
    }

    /// Lọc lát cắt sự kiện không sao chép qua vị từ chỉ đọc `Fn(&EventPacket) -> bool`.
    pub fn filter_events<P>(events: &[EventPacket], predicate: P) -> Vec<&EventPacket>
    where
        P: Fn(&EventPacket) -> bool,
    {
        events.iter().filter(|pkt| predicate(pkt)).collect()
    }

    /// Gấp tích lũy danh sách sự kiện qua hàm cập nhật trạng thái `FnMut`.
    pub fn fold_batch<S, F>(events: &[EventPacket], initial: S, mut step: F) -> S
    where
        F: FnMut(S, &EventPacket) -> S,
    {
        let mut acc = initial;
        for pkt in events {
            acc = step(acc, pkt);
        }
        acc
    }

    /// Nhà máy trả về `impl Fn`: dùng `move` để đóng gói sở hữu `allowed_channel`,
    /// nhưng thân closure chỉ ĐỌC nên nó vẫn thỏa mãn hoàn toàn `Fn` (gọi được vô số lần).
    pub fn make_channel_filter(
        allowed_channel: impl Into<String>,
        min_bytes: usize,
    ) -> impl Fn(&EventPacket) -> bool {
        let target = allowed_channel.into().trim().to_string();
        move |pkt: &EventPacket| pkt.channel() == target && pkt.payload_bytes() >= min_bytes
    }

    /// Nhà máy trả về `impl FnMut`: `move` đưa biến đếm vào bên trong struct closure,
    /// thân closure trừ dần hạn mức nên bắt buộc gọi thông qua `mut`.
    pub fn make_rate_limiter(quota: usize) -> Result<impl FnMut(usize) -> bool, DispatchError> {
        if quota == 0 {
            return Err(DispatchError::ZeroQuota);
        }
        let mut remaining = quota;
        Ok(move |cost: usize| {
            if cost <= remaining {
                remaining -= cost;
                true
            } else {
                false
            }
        })
    }

    /// Nhận con trỏ hàm thuần `fn(i64) -> i64`: chỉ nhận hàm thường hoặc closure KHÔNG bắt giữ môi trường.
    pub fn apply_stateless(values: &[i64], transform: fn(i64) -> i64) -> Vec<i64> {
        values.iter().map(|&v| transform(v)).collect()
    }

    /// Chạy các tác vụ đếm ký tự trên luồng OS tách biệt để chứng minh `std::thread::spawn`
    /// đòi hỏi `FnOnce() -> T + Send + 'static` (buộc dùng `move` sở hữu `String`).
    pub fn run_parallel_lengths(inputs: Vec<String>) -> Vec<usize> {
        let handles: Vec<_> = inputs
            .into_iter()
            .map(|text| thread::spawn(move || text.chars().count()))
            .collect();

        handles
            .into_iter()
            .map(|h| h.join().expect("luồng công nhân không được panic"))
            .collect()
    }

    /// Đo trực tiếp kích thước ABI của các dạng closure và trait object trên nền tảng hiện tại.
    pub fn inspect_closure_layout() -> ClosureLayoutMetrics {
        let word_bytes = size_of::<usize>();
        let sample = String::from("Gateway-01");
        let mut counter: u64 = 0;
        let owned = String::from("Owned-Token");

        let stateless_closure = |x: i64| x + 1;
        let fn_ptr: fn(i64) -> i64 = stateless_closure;
        let ref_capture = || sample.len();
        let mut_capture = || {
            counter += 1;
            counter
        };
        let move_capture = move || owned.len();

        let non_capturing_zst_bytes = size_of_val(&stateless_closure);
        let fn_ptr_bytes = size_of_val(&fn_ptr);
        let single_ref_capture_bytes = size_of_val(&ref_capture);
        let mut_ref_capture_bytes = size_of_val(&mut_capture);
        let owned_string_capture_bytes = size_of_val(&move_capture);

        let _ = (ref_capture(), {
            let mut m = mut_capture;
            m()
        });
        let _ = move_capture();

        ClosureLayoutMetrics {
            word_bytes,
            fn_ptr_bytes,
            non_capturing_zst_bytes,
            single_ref_capture_bytes,
            mut_ref_capture_bytes,
            owned_string_capture_bytes,
            dyn_fn_box_bytes: size_of::<Box<dyn Fn()>>(),
            dyn_fn_mut_box_bytes: size_of::<Box<dyn FnMut()>>(),
            dyn_fn_once_box_bytes: size_of::<Box<dyn FnOnce()>>(),
        }
    }
}

/// Mô-đun 3: Bus sự kiện đa hình quản lý đồng thời `Box<dyn Fn>`, `Box<dyn FnMut>` và `Box<dyn FnOnce>`.
pub mod hooks {
    use super::events::{DispatchError, EventPacket};

    /// Báo cáo tổng kết sau khi hoàn tất phiên hoạt động của `EventBus`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct BusSummary {
        pub bus_name: String,
        pub observer_runs: usize,
        pub mutator_count: usize,
        pub once_hooks_flushed: usize,
        pub commit_reports: Vec<String>,
    }

    type ObserverHook<'a> = Box<dyn Fn(&EventPacket) -> String + 'a>;
    type MutatorHook<'a> = Box<dyn FnMut(&EventPacket) + 'a>;
    type OnceHook<'a> = Box<dyn FnOnce() -> String + 'a>;

    /// Trạm điều phối sự kiện dị chủng hỗ trợ 3 vòng đời callback (`Fn`, `FnMut`, `FnOnce`).
    /// Tham số vòng đời `'a` cho phép hook mượn trực tiếp biến trên Stack khi cần.
    pub struct EventBus<'a> {
        name: String,
        observers: Vec<ObserverHook<'a>>,
        mutators: Vec<MutatorHook<'a>>,
        once_hooks: Vec<OnceHook<'a>>,
        observer_runs: usize,
    }

    impl<'a> EventBus<'a> {
        /// Khởi tạo bus mới, từ chối tên rỗng.
        pub fn new(name: impl Into<String>) -> Result<Self, DispatchError> {
            let owned = name.into();
            let trimmed = owned.trim();
            if trimmed.is_empty() {
                return Err(DispatchError::EmptyTaskName);
            }
            Ok(Self {
                name: trimmed.to_string(),
                observers: Vec::new(),
                mutators: Vec::new(),
                once_hooks: Vec::new(),
                observer_runs: 0,
            })
        }

        /// Tên bus sự kiện.
        pub fn name(&self) -> &str {
            &self.name
        }

        /// Số lượng hook đang chờ ở từng tầng: `(observers, mutators, once_hooks)`.
        pub fn counts(&self) -> (usize, usize, usize) {
            (
                self.observers.len(),
                self.mutators.len(),
                self.once_hooks.len(),
            )
        }

        /// Đăng ký bộ quan sát chỉ đọc (`Fn`).
        pub fn register_observer<F>(&mut self, observer: F)
        where
            F: Fn(&EventPacket) -> String + 'a,
        {
            self.observers.push(Box::new(observer));
        }

        /// Đăng ký bộ cập nhật trạng thái (`FnMut`).
        pub fn register_mutator<F>(&mut self, mutator: F)
        where
            F: FnMut(&EventPacket) + 'a,
        {
            self.mutators.push(Box::new(mutator));
        }

        /// Đăng ký hook tiêu thụ một lần (`FnOnce`), ví dụ thu hồi thẻ phiên khi đóng cổng.
        pub fn register_once_hook<F>(&mut self, hook: F)
        where
            F: FnOnce() -> String + 'a,
        {
            self.once_hooks.push(Box::new(hook));
        }

        /// Phát một gói sự kiện qua toàn bộ `observers` và `mutators`.
        pub fn emit(&mut self, packet: &EventPacket) -> Vec<String> {
            let mut logs = Vec::with_capacity(self.observers.len());
            for obs in &self.observers {
                logs.push(obs(packet));
                self.observer_runs += 1;
            }
            for mutator in &mut self.mutators {
                mutator(packet);
            }
            logs
        }

        /// Xả và kích hoạt toàn bộ hook một lần (`FnOnce`) đang chờ bằng `Vec::drain(..)`.
        pub fn flush_once_hooks(&mut self) -> Vec<String> {
            self.once_hooks.drain(..).map(|hook| hook()).collect()
        }

        /// Kết thúc vòng đời bus, xả mọi hook `FnOnce` còn lại và trả báo cáo tổng hợp.
        pub fn finalize(mut self) -> BusSummary {
            let commit_reports = self.flush_once_hooks();
            BusSummary {
                bus_name: self.name,
                observer_runs: self.observer_runs,
                mutator_count: self.mutators.len(),
                once_hooks_flushed: commit_reports.len(),
                commit_reports,
            }
        }
    }
}

use dispatcher::{
    apply_stateless, exec_consume, exec_mutate, exec_read, filter_events, fold_batch,
    inspect_closure_layout, make_channel_filter, make_rate_limiter, run_parallel_lengths,
    run_with_retry,
};
use events::{DisjointWorkspace, DispatchError, EventPacket, OneTimeToken};
use hooks::EventBus;

fn main() {
    println!("============================================================");
    println!("CHƯƠNG 15 — CLOSURES & CÁC CHẾ ĐỘ BẮT GIỮ FN, FNMUT, FNONCE");
    println!("============================================================\n");

    // 1. Giao ước Fn: chỉ mượn đọc bất biến & gọi lặp lại an toàn
    let gateway_name = String::from("Gateway-Payment-01");
    let read_trace = exec_read("Kiểm tra định kỳ", || {
        format!("Trạng thái {gateway_name}: OK")
    })
    .expect("tên tác vụ hợp lệ");
    println!(
        "1) Fn trace [{}]: {} lần -> {:?}",
        read_trace.task_name, read_trace.invocations, read_trace.outputs
    );
    println!("   Biến gốc ngoài scope vẫn nguyên vẹn: {gateway_name}");

    // 2. Giao ước FnMut: tích lũy trạng thái & Bắt giữ Tách rời Trường (Disjoint Capture)
    let token = OneTimeToken::new("SEC-XYZ-9988", 42).expect("token hợp lệ");
    let mut workspace = DisjointWorkspace::new("Prod-Cluster-VN", token).expect("workspace hợp lệ");
    println!(
        "2) Thẻ dự phòng (xem trước không tiêu thụ): {} (seq={})",
        workspace.secret_token.masked_preview(),
        workspace.secret_token.issued_at_seq()
    );

    let mutate_trace = exec_mutate(
        "Ghi nhận lưu lượng tách trường",
        |round| {
            // Chỉ mượn &mut workspace.metrics_log, KHÔNG khóa toàn bộ `workspace`!
            workspace
                .metrics_log
                .push(format!("Đợt #{round} @ {}", workspace.readonly_tag));
            format!("đã ghi đợt #{round}")
        },
        3,
    )
    .expect("tên tác vụ hợp lệ");
    println!(
        "   FnMut ({} lần): {:?} | nhật ký = {:?}",
        mutate_trace.invocations, mutate_trace.outputs, workspace.metrics_log
    );

    // 3. Giao ước FnOnce: tiêu thụ trọn vẹn `workspace.secret_token` sau khi đã tách trường!
    let token_moved = workspace.secret_token;
    let consume_trace = exec_consume("Thu hồi phiên bảo mật", move || {
        let raw = token_moved.consume();
        format!("Đã thu hồi thẻ [{raw}]")
    })
    .expect("tên tác vụ hợp lệ");
    println!("3) FnOnce trace: {:?}", consume_trace.outputs);

    // 4. Nhà máy closure `-> impl Fn` & `-> impl FnMut`, lọc lát cắt và gấp lô sự kiện
    let packets = vec![
        EventPacket::new(101, "payment", 512).unwrap(),
        EventPacket::new(102, "audit", 128).unwrap(),
        EventPacket::new(103, "payment", 1024).unwrap(),
    ];
    let pay_filter = make_channel_filter("payment", 256);
    let selected = filter_events(&packets, &pay_filter);
    let total_bytes = fold_batch(&packets, 0usize, |acc, pkt| acc + pkt.payload_bytes());
    let mut limiter = make_rate_limiter(1_500).expect("hạn mức dương");
    let first_ok = limiter(1_024);
    let second_ok = limiter(512);
    println!(
        "4) Lọc payment>=256B: {} gói (id đầu={}) | tổng={}B | rate_limit=({}, {})",
        selected.len(),
        selected[0].id(),
        total_bytes,
        first_ok,
        second_ok
    );

    // 5. Thử lại có giám sát `FnMut`, ép kiểu `fn` pointer & đa luồng `move`
    let mut attempt_history = Vec::new();
    let retry_ok = run_with_retry(
        3,
        |attempt| {
            if attempt < 3 {
                Err(format!("tạm nghẽn lần {attempt}"))
            } else {
                Ok(String::from("ACK-200"))
            }
        },
        |attempt, outcome| {
            attempt_history.push(format!("#{attempt}:{outcome:?}"));
        },
    )
    .expect("thử lại thành công ở lần 3");
    let doubled = apply_stateless(&[10, 20, 30], |x| x * 2);
    let parallel_lens = run_parallel_lengths(vec!["Rust".into(), "Closure".into()]);
    println!(
        "5) Retry={retry_ok} {:?} | fn ptr={doubled:?} | threads={parallel_lens:?}",
        attempt_history
    );

    // 6. Bus sự kiện đa hình `Box<dyn Fn>`, `Box<dyn FnMut>`, `Box<dyn FnOnce>`
    let mut byte_sum: usize = 0;
    let bus_summary = {
        let mut bus = EventBus::new("Core-Gateway-Bus").expect("tên bus hợp lệ");
        bus.register_observer(|pkt| {
            format!(
                "[OBS] #{} -> {} ({}B)",
                pkt.id(),
                pkt.channel(),
                pkt.payload_bytes()
            )
        });
        bus.register_mutator(|pkt| {
            byte_sum += pkt.payload_bytes();
        });
        let closing_token = OneTimeToken::new("FINAL-FLUSH-777", 99).unwrap();
        bus.register_once_hook(move || format!("Xả khóa cuối: {}", closing_token.consume()));
        let (obs_n, mut_n, once_n) = bus.counts();
        let emitted = bus.emit(&packets[0]);
        println!(
            "6) Bus '{}' ({obs_n}/{mut_n}/{once_n}) emit -> {:?}",
            bus.name(),
            emitted
        );
        bus.finalize()
    };
    println!(
        "   Bus finalize: runs={}, mutators={}, once_flushed={}, sum={}B, reports={:?}",
        bus_summary.observer_runs,
        bus_summary.mutator_count,
        bus_summary.once_hooks_flushed,
        byte_sum,
        bus_summary.commit_reports
    );

    // 7. Đo bố cục ABI thực tế & minh họa hiển thị lỗi miền
    let layout = inspect_closure_layout();
    let sample_err = DispatchError::MaxAttemptsExceeded {
        attempts: 3,
        last_reason: "timeout".to_string(),
    };
    println!(
        "7) ABI Layout (word={}B): fn_ptr={}B | ZST={}B | &ref={}B | &mut={}B | move String={}B | Box<dyn Fn*>={}/{}/{}B",
        layout.word_bytes,
        layout.fn_ptr_bytes,
        layout.non_capturing_zst_bytes,
        layout.single_ref_capture_bytes,
        layout.mut_ref_capture_bytes,
        layout.owned_string_capture_bytes,
        layout.dyn_fn_box_bytes,
        layout.dyn_fn_mut_box_bytes,
        layout.dyn_fn_once_box_bytes
    );
    println!("   Mẫu Display DispatchError: {sample_err}");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_packets() -> Vec<EventPacket> {
        vec![
            EventPacket::new(1, "payment", 128).unwrap(),
            EventPacket::new(2, "auth", 64).unwrap(),
            EventPacket::new(3, "payment", 512).unwrap(),
            EventPacket::new(4, "audit", 256).unwrap(),
        ]
    }

    #[test]
    fn test_01_event_packet_validates_channel_and_zero_payload() {
        let ok = EventPacket::new(10, "  payment  ", 256).unwrap();
        assert_eq!(ok.id(), 10);
        assert_eq!(ok.channel(), "payment");
        assert_eq!(ok.payload_bytes(), 256);

        assert_eq!(
            EventPacket::new(11, "   \t ", 100),
            Err(DispatchError::BlankChannel)
        );
        assert_eq!(
            EventPacket::new(12, "auth", 0),
            Err(DispatchError::ZeroPayload)
        );
    }

    #[test]
    fn test_02_one_time_token_preview_and_consume() {
        assert_eq!(OneTimeToken::new("   ", 1), Err(DispatchError::BlankSecret));
        let tok = OneTimeToken::new("  ABC-999  ", 7).unwrap();
        assert_eq!(tok.issued_at_seq(), 7);
        assert_eq!(tok.masked_preview(), "ABC***#7");
        assert_eq!(tok.consume(), "ABC-999");
    }

    #[test]
    fn test_03_disjoint_workspace_rejects_blank_tag_and_captures_independently() {
        let bad_tok = OneTimeToken::new("K-1", 1).unwrap();
        assert!(matches!(
            DisjointWorkspace::new("  ", bad_tok),
            Err(DispatchError::EmptyTaskName)
        ));

        let tok = OneTimeToken::new("SECRET-42", 9).unwrap();
        let mut ws = DisjointWorkspace::new("Cluster-A", tok).unwrap();

        // Closure 1 chỉ mượn `&mut ws.metrics_log` và `&ws.readonly_tag`,
        // KHÔNG động vào `ws.secret_token` nhờ Disjoint Field Capture (Rust 2021/2024).
        let mut append_metric = |code: &str| {
            ws.metrics_log.push(format!("{}:{code}", ws.readonly_tag));
        };
        append_metric("OK");

        // `ws.secret_token` vẫn có thể bị move độc lập!
        let moved_token = ws.secret_token;
        let consume_once = move || moved_token.consume();

        // Thậm chí `append_metric` vẫn gọi tiếp được khi không chạm vào `secret_token`!
        append_metric("DONE");

        assert_eq!(consume_once(), "SECRET-42");
        assert_eq!(ws.metrics_log, vec!["Cluster-A:OK", "Cluster-A:DONE"]);
    }

    #[test]
    fn test_04_exec_read_calls_fn_twice_without_consuming_environment() {
        let host = String::from("gw-01");
        let trace = exec_read("  health_check  ", || format!("ping:{host}")).unwrap();
        assert_eq!(trace.task_name, "health_check");
        assert_eq!(trace.invocations, 2);
        assert_eq!(trace.outputs, vec!["ping:gw-01", "ping:gw-01"]);
        // Biến gốc vẫn đọc được sau khi closure chạy xong
        assert_eq!(host, "gw-01");
    }

    #[test]
    fn test_05_exec_read_rejects_blank_task_name() {
        assert_eq!(
            exec_read(" \n ", || String::from("ok")),
            Err(DispatchError::EmptyTaskName)
        );
    }

    #[test]
    fn test_06_exec_mutate_accumulates_state_across_iterations() {
        let mut sum = 0usize;
        let trace = exec_mutate(
            "traffic",
            |step| {
                sum += step * 10;
                format!("step={step},sum={sum}")
            },
            3,
        )
        .unwrap();
        assert_eq!(trace.invocations, 3);
        assert_eq!(
            trace.outputs,
            vec!["step=1,sum=10", "step=2,sum=30", "step=3,sum=60"]
        );
        assert_eq!(sum, 60);
    }

    #[test]
    fn test_07_exec_mutate_handles_zero_iterations_and_rejects_empty_name() {
        let mut touched = false;
        let zero = exec_mutate(
            "noop",
            |_| {
                touched = true;
                String::new()
            },
            0,
        )
        .unwrap();
        assert_eq!(zero.invocations, 0);
        assert!(zero.outputs.is_empty());
        assert!(!touched);

        assert_eq!(
            exec_mutate("", |_| String::new(), 2),
            Err(DispatchError::EmptyTaskName)
        );
    }

    #[test]
    fn test_08_exec_consume_invokes_fn_once_and_drops_owned_token() {
        let tok = OneTimeToken::new("ONESHOT-77", 5).unwrap();
        let trace = exec_consume("revoke", move || tok.consume()).unwrap();
        assert_eq!(trace.invocations, 1);
        assert_eq!(trace.outputs, vec!["ONESHOT-77"]);
    }

    #[test]
    fn test_09_exec_consume_rejects_blank_name() {
        assert_eq!(
            exec_consume("  ", || String::from("x")),
            Err(DispatchError::EmptyTaskName)
        );
    }

    #[test]
    fn test_10_move_closure_only_reading_owned_string_still_implements_fn() {
        let prefix = String::from("VN-");
        // Bắt giữ bằng `move`, nhưng thân closure chỉ ĐỌC `&prefix` -> vẫn cài đặt `Fn`!
        let reader = move || format!("{prefix}OK");
        let trace = exec_read("moved_fn", reader).unwrap();
        assert_eq!(trace.outputs, vec!["VN-OK", "VN-OK"]);
    }

    #[test]
    fn test_11_move_on_copy_type_creates_independent_snapshot() {
        let mut base = 100i64;
        let read_copied = move || base;
        base += 50; // Chỉ sửa bản gốc ngoài closure; bản bên trong closure vẫn là 100!
        assert_eq!(read_copied(), 100);
        assert_eq!(base, 150);
    }

    #[test]
    fn test_12_make_channel_filter_returns_reusable_impl_fn() {
        let pkts = sample_packets();
        let filter = make_channel_filter("  payment ", 200);
        let matched_a = filter_events(&pkts, &filter);
        let matched_b = filter_events(&pkts, &filter);
        assert_eq!(matched_a.len(), 1);
        assert_eq!(matched_a[0].id(), 3);
        assert_eq!(matched_a, matched_b);
    }

    #[test]
    fn test_13_make_rate_limiter_returns_stateful_impl_fn_mut() {
        assert!(matches!(
            make_rate_limiter(0),
            Err(DispatchError::ZeroQuota)
        ));

        let mut limiter = make_rate_limiter(10).unwrap();
        assert!(limiter(6));
        assert!(!limiter(5)); // còn 4 < 5 -> từ chối nhưng không trừ sai
        assert!(limiter(4));
        assert!(!limiter(1));
    }

    #[test]
    fn test_14_fold_batch_computes_custom_aggregate() {
        let pkts = sample_packets();
        let (count, bytes) = fold_batch(&pkts, (0usize, 0usize), |(c, b), pkt| {
            (c + 1, b + pkt.payload_bytes())
        });
        assert_eq!(count, 4);
        assert_eq!(bytes, 128 + 64 + 512 + 256);
    }

    #[test]
    fn test_15_run_with_retry_succeeds_after_transient_failures() {
        let mut attempts_seen = Vec::new();
        let mut calls = 0u32;
        let res = run_with_retry(
            4,
            |attempt| {
                calls += 1;
                if attempt < 3 {
                    Err(format!("err-{attempt}"))
                } else {
                    Ok(format!("done-{attempt}"))
                }
            },
            |attempt, status| {
                attempts_seen.push((attempt, status.is_ok()));
            },
        );
        assert_eq!(res, Ok(String::from("done-3")));
        assert_eq!(calls, 3);
        assert_eq!(attempts_seen, vec![(1, false), (2, false), (3, true)]);
    }

    #[test]
    fn test_16_run_with_retry_errors_on_zero_or_exhaustion() {
        assert_eq!(
            run_with_retry(0, |_| Ok(String::new()), |_, _| {}),
            Err(DispatchError::ZeroRetries)
        );
        let exhausted = run_with_retry(2, |n| Err(format!("timeout-{n}")), |_, _| {});
        assert_eq!(
            exhausted,
            Err(DispatchError::MaxAttemptsExceeded {
                attempts: 2,
                last_reason: String::from("timeout-2"),
            })
        );
    }

    #[test]
    fn test_17_non_capturing_closure_coerces_to_fn_pointer() {
        fn add_ten(x: i64) -> i64 {
            x + 10
        }
        let from_closure = apply_stateless(&[1, 2, 3], |x| x * 3);
        let from_fn_item = apply_stateless(&[1, 2, 3], add_ten);
        assert_eq!(from_closure, vec![3, 6, 9]);
        assert_eq!(from_fn_item, vec![11, 12, 13]);
    }

    #[test]
    fn test_18_inspect_closure_layout_proves_zst_and_fat_pointer_widths() {
        let m = inspect_closure_layout();
        assert_eq!(m.non_capturing_zst_bytes, 0);
        assert_eq!(m.fn_ptr_bytes, m.word_bytes);
        assert_eq!(m.single_ref_capture_bytes, m.word_bytes);
        assert_eq!(m.mut_ref_capture_bytes, m.word_bytes);
        assert_eq!(m.owned_string_capture_bytes, std::mem::size_of::<String>());
        assert_eq!(m.dyn_fn_box_bytes, m.word_bytes * 2);
        assert_eq!(m.dyn_fn_mut_box_bytes, m.word_bytes * 2);
        assert_eq!(m.dyn_fn_once_box_bytes, m.word_bytes * 2);
    }

    #[test]
    fn test_19_run_parallel_lengths_uses_send_static_move_closures() {
        let inputs = vec![
            String::from("Rust"),
            String::from("Tiếng Việt"),
            String::new(),
        ];
        assert_eq!(run_parallel_lengths(inputs), vec![4, 10, 0]);
    }

    #[test]
    fn test_20_event_bus_rejects_blank_name_and_tracks_counts() {
        assert!(matches!(
            EventBus::new("   "),
            Err(DispatchError::EmptyTaskName)
        ));
        let mut bus = EventBus::new("  MainBus ").unwrap();
        assert_eq!(bus.name(), "MainBus");
        assert_eq!(bus.counts(), (0, 0, 0));
        bus.register_observer(|p| p.channel().to_string());
        bus.register_mutator(|_| {});
        bus.register_once_hook(|| String::from("bye"));
        assert_eq!(bus.counts(), (1, 1, 1));
    }

    #[test]
    fn test_21_event_bus_dispatches_fn_observers_and_fn_mut_stack_borrows() {
        let pkts = sample_packets();
        let mut total_bytes = 0usize;
        let mut payment_ids = Vec::new();
        let logs = {
            let mut bus = EventBus::new("Telemetry").unwrap();
            bus.register_observer(|p| format!("id={}", p.id()));
            bus.register_mutator(|p| {
                total_bytes += p.payload_bytes();
            });
            bus.register_mutator(|p| {
                if p.channel() == "payment" {
                    payment_ids.push(p.id());
                }
            });
            let mut collected = Vec::new();
            for pkt in &pkts {
                collected.extend(bus.emit(pkt));
            }
            collected
        };
        assert_eq!(logs, vec!["id=1", "id=2", "id=3", "id=4"]);
        assert_eq!(total_bytes, 960);
        assert_eq!(payment_ids, vec![1, 3]);
    }

    #[test]
    fn test_22_event_bus_flush_once_hooks_drains_and_runs_only_once() {
        let tok_a = OneTimeToken::new("T-1", 1).unwrap();
        let tok_b = OneTimeToken::new("T-2", 2).unwrap();
        let mut bus = EventBus::new("OneShotBus").unwrap();
        bus.register_once_hook(move || tok_a.consume());
        bus.register_once_hook(move || tok_b.consume());
        assert_eq!(bus.counts().2, 2);

        let first_flush = bus.flush_once_hooks();
        assert_eq!(first_flush, vec!["T-1", "T-2"]);
        assert_eq!(bus.counts().2, 0);

        let second_flush = bus.flush_once_hooks();
        assert!(second_flush.is_empty());
    }

    #[test]
    fn test_23_event_bus_finalize_flushes_remaining_once_hooks_and_summarizes() {
        let pkt = EventPacket::new(77, "payment", 300).unwrap();
        let tok = OneTimeToken::new("COMMIT-77", 77).unwrap();
        let mut bus = EventBus::new("ClosingBus").unwrap();
        bus.register_observer(|p| p.channel().to_string());
        bus.register_observer(|p| p.payload_bytes().to_string());
        bus.register_mutator(|_| {});
        bus.register_once_hook(move || tok.consume());

        let emitted = bus.emit(&pkt);
        assert_eq!(emitted, vec!["payment", "300"]);

        let summary = bus.finalize();
        assert_eq!(summary.bus_name, "ClosingBus");
        assert_eq!(summary.observer_runs, 2);
        assert_eq!(summary.mutator_count, 1);
        assert_eq!(summary.once_hooks_flushed, 1);
        assert_eq!(summary.commit_reports, vec!["COMMIT-77"]);
    }

    #[test]
    fn test_24_dispatch_error_display_messages_are_clear_and_non_empty() {
        let variants = [
            DispatchError::EmptyTaskName,
            DispatchError::BlankChannel,
            DispatchError::BlankSecret,
            DispatchError::ZeroPayload,
            DispatchError::ZeroRetries,
            DispatchError::ZeroQuota,
            DispatchError::MaxAttemptsExceeded {
                attempts: 5,
                last_reason: String::from("broken pipe"),
            },
        ];
        for err in variants {
            let text = err.to_string();
            assert!(!text.trim().is_empty());
        }
    }
}
