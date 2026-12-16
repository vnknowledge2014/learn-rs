#![forbid(unsafe_code)]

//! Chương 50: Mô hình Actor & Giao tiếp hộp thư đa luồng qua Channel
//! (`mpsc` / `sync_channel` / `oneshot` ReplyEnvelope / Supervision).
//!
//! Crate này minh họa kiến trúc Actor chuẩn sản xuất bằng Rust 2024 thuần `std`:
//! - [`envelope`]: Phong bì hồi âm một lần (`ReplySender<T>` tiêu thụ `self` theo
//!   ngữ nghĩa ái lực), `ReplyReceiver<T>` hỗ trợ timeout, và lỗi miền [`ActorError`].
//! - [`bank_actor`]: Thực thể `BankAccountActor` cô lập trạng thái sổ cái không dùng
//!   `Mutex`, hỗ trợ hộp thư không giới hạn (`mpsc::channel`) lẫn có giới hạn tạo
//!   áp lực ngược (`mpsc::sync_channel`), chuyển khoản liên actor không chặn qua
//!   chuyển tiếp tiếp nối (*continuation forwarding*) kèm hoàn tác khi đích đầy/đóng,
//!   và xả sạch hộp thư khi tắt êm ái (*graceful drain*).
//! - [`deadlock_lab`]: Tái hiện bế tắc vòng tròn khi actor chặn `recv()` trong vòng lặp,
//!   đối chiếu với mô hình chuyển tiếp tiếp nối theo DAG không bao giờ bế tắc.
//! - [`supervisor`]: Bộ giám sát kiểu Erlang/OTP *"Let It Crash"* bắt sự cố `panic!`
//!   qua `PanicSentinel` (`Drop` khi tháo ngăn xếp) và `JoinHandle::join()`, kèm
//!   ngân sách khởi động lại giới hạn (`RestartPolicy`).

pub mod envelope {
    use std::fmt::{self, Display};
    use std::sync::mpsc::{self, Receiver, RecvError, RecvTimeoutError, SyncSender, TryRecvError};
    use std::time::Duration;

    /// Các lỗi giao tiếp, áp lực ngược, nghiệp vụ và vòng đời trong hệ thống Actor.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum ActorError {
        InvalidConfig(&'static str),
        InvalidAmount(&'static str),
        MailboxFull,
        MailboxClosed,
        ReplyDropped,
        Timeout,
        InsufficientFunds { available: u64, requested: u64 },
        IntegerOverflow,
        TargetUnavailable(&'static str),
        RestartBudgetExhausted { max_restarts: usize },
    }

    impl Display for ActorError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::InvalidConfig(msg) => write!(f, "cấu hình actor không hợp lệ: {msg}"),
                Self::InvalidAmount(msg) => write!(f, "số tiền không hợp lệ: {msg}"),
                Self::MailboxFull => write!(f, "hộp thư actor đã đầy (backpressure)"),
                Self::MailboxClosed => write!(f, "hộp thư actor đã đóng"),
                Self::ReplyDropped => {
                    write!(f, "phong bì hồi âm bị hủy trước khi actor trả lời")
                }
                Self::Timeout => write!(f, "hết thời gian chờ phản hồi từ actor"),
                Self::InsufficientFunds {
                    available,
                    requested,
                } => write!(
                    f,
                    "số dư không đủ: hiện có {available}đ nhưng yêu cầu {requested}đ"
                ),
                Self::IntegerOverflow => write!(f, "tràn số nguyên khi cập nhật số dư"),
                Self::TargetUnavailable(msg) => write!(f, "tài khoản đích không khả dụng: {msg}"),
                Self::RestartBudgetExhausted { max_restarts } => write!(
                    f,
                    "vượt ngân sách khởi động lại tối đa ({max_restarts} lần)"
                ),
            }
        }
    }

    impl std::error::Error for ActorError {}

    /// Đầu gửi phong bì hồi âm một lần (`oneshot` mô phỏng bằng `sync_channel(1)`).
    ///
    /// Phương thức [`ReplySender::send`] nhận `self` theo giá trị (Move), ép buộc
    /// ở thời điểm biên dịch rằng mỗi yêu cầu chỉ nhận được **tối đa một** phản hồi.
    #[derive(Debug)]
    pub struct ReplySender<T> {
        tx: SyncSender<T>,
    }

    impl<T> ReplySender<T> {
        /// Gửi phản hồi duy nhất và tiêu thụ phong bì (`self`).
        /// Sử dụng `sync_channel(1)` nên không bao giờ chặn luồng Actor khi gửi trả lời.
        pub fn send(self, value: T) -> Result<(), T> {
            self.tx.send(value).map_err(|err| err.0)
        }
    }

    /// Đầu nhận phản hồi tương ứng của [`ReplySender<T>`].
    #[derive(Debug)]
    pub struct ReplyReceiver<T> {
        rx: Receiver<T>,
    }

    impl<T> ReplyReceiver<T> {
        /// Chờ nhận kết quả duy nhất từ Actor.
        pub fn recv(self) -> Result<T, ActorError> {
            self.rx.recv().map_err(|RecvError| ActorError::ReplyDropped)
        }

        /// Chờ nhận kết quả kèm thời hạn tối đa để tránh treo vô hạn.
        pub fn recv_timeout(self, timeout: Duration) -> Result<T, ActorError> {
            self.rx.recv_timeout(timeout).map_err(|err| match err {
                RecvTimeoutError::Timeout => ActorError::Timeout,
                RecvTimeoutError::Disconnected => ActorError::ReplyDropped,
            })
        }

        /// Kiểm tra không chặn xem phản hồi đã về tới phong bì hay chưa.
        pub fn try_recv(&self) -> Result<Option<T>, ActorError> {
            match self.rx.try_recv() {
                Ok(val) => Ok(Some(val)),
                Err(TryRecvError::Empty) => Ok(None),
                Err(TryRecvError::Disconnected) => Err(ActorError::ReplyDropped),
            }
        }
    }

    /// Tạo một cặp phong bì hồi âm dùng một lần bằng thuần `std` (`sync_channel(1)`).
    pub fn oneshot_pair<T>() -> (ReplySender<T>, ReplyReceiver<T>) {
        let (tx, rx) = mpsc::sync_channel(1);
        (ReplySender { tx }, ReplyReceiver { rx })
    }
}

pub mod bank_actor {
    use std::sync::mpsc::{self, Receiver, Sender, SyncSender, TrySendError};
    use std::thread;
    use std::time::Duration;

    use crate::envelope::{ActorError, ReplySender, oneshot_pair};

    /// Chế độ hàng đợi hộp thư của Actor.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum MailboxMode {
        /// Hộp thư không giới hạn (`mpsc::channel`): người gửi không bị chặn, rủi ro OOM nếu quá tải.
        Unbounded,
        /// Hộp thư có giới hạn (`mpsc::sync_channel(cap)`): tạo áp lực ngược rõ ràng.
        Bounded(usize),
    }

    /// Ảnh chụp trạng thái sổ cái nhất quán của một Actor tại một thời điểm tuần tự.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct AccountSnapshot {
        pub account_id: String,
        pub balance: u64,
        pub processed_messages: u64,
        pub rejected_withdrawals: u64,
        pub completed_transfers_in: u64,
        pub completed_transfers_out: u64,
        pub rolled_back_transfers: u64,
    }

    /// Biên lai xác nhận chuyển khoản liên Actor thành công.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct TransferReceipt {
        pub from_id: String,
        pub to_id: String,
        pub amount: u64,
        pub target_new_balance: u64,
    }

    /// Thống kê tổng kết sau khi Actor xả sạch hộp thư và dừng vòng lặp.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct AccountStats {
        pub account_id: String,
        pub final_balance: u64,
        pub processed_messages: u64,
        pub drained_on_shutdown: u64,
    }

    /// Tập thông điệp hợp lệ mà [`BankAccountActor`] tiếp nhận qua hộp thư.
    #[derive(Debug)]
    pub enum AccountMessage {
        /// Nạp tiền một chiều (Fire-and-Forget).
        Deposit { amount: u64 },
        /// Nạp tiền kèm phong bì xác nhận số dư mới hoặc lỗi tràn số.
        DepositConfirmed {
            amount: u64,
            respond_to: ReplySender<Result<u64, ActorError>>,
        },
        /// Rút tiền kèm phong bì trả về số dư còn lại hoặc lỗi thiếu tiền.
        Withdraw {
            amount: u64,
            respond_to: ReplySender<Result<u64, ActorError>>,
        },
        /// Vấn tin số dư hiện tại.
        GetBalance { respond_to: ReplySender<u64> },
        /// Chụp toàn bộ thông số hoạt động của Actor.
        Snapshot {
            respond_to: ReplySender<AccountSnapshot>,
        },
        /// Yêu cầu chuyển khoản liên Actor không chặn:
        /// Nguồn tự trừ tiền rồi chuyển tiếp `CreditFromTransfer` kèm phong bì gốc của khách.
        TransferTo {
            amount: u64,
            target: BankAccountHandle,
            respond_to: ReplySender<Result<TransferReceipt, ActorError>>,
        },
        /// Thông điệp nội bộ gửi tới tài khoản đích kèm phong bì của khách hàng ban đầu.
        CreditFromTransfer {
            from_id: String,
            amount: u64,
            respond_to: ReplySender<Result<TransferReceipt, ActorError>>,
        },
        /// Tắt êm ái: xử lý nốt toàn bộ thông điệp đang xếp hàng trước khi thoát vòng lặp.
        DrainAndStop {
            respond_to: ReplySender<AccountStats>,
        },
    }

    #[derive(Debug, Clone)]
    enum MailboxSender {
        Unbounded(Sender<AccountMessage>),
        Bounded(SyncSender<AccountMessage>),
    }

    impl MailboxSender {
        fn send_blocking(&self, msg: AccountMessage) -> Result<(), (ActorError, AccountMessage)> {
            match self {
                Self::Unbounded(tx) => tx
                    .send(msg)
                    .map_err(|err| (ActorError::MailboxClosed, err.0)),
                Self::Bounded(tx) => tx
                    .send(msg)
                    .map_err(|err| (ActorError::MailboxClosed, err.0)),
            }
        }

        fn try_send(&self, msg: AccountMessage) -> Result<(), (ActorError, AccountMessage)> {
            match self {
                Self::Unbounded(tx) => tx
                    .send(msg)
                    .map_err(|err| (ActorError::MailboxClosed, err.0)),
                Self::Bounded(tx) => tx.try_send(msg).map_err(|err| match err {
                    TrySendError::Full(inner) => (ActorError::MailboxFull, inner),
                    TrySendError::Disconnected(inner) => (ActorError::MailboxClosed, inner),
                }),
            }
        }
    }

    /// Thực thể Actor quản lý một tài khoản ngân hàng độc lập.
    ///
    /// Toàn bộ trạng thái (`balance`, bộ đếm giao dịch) được cô lập hoàn toàn bên
    /// trong luồng sở hữu `BankAccountActor`, không dùng `Mutex` hay `RwLock`.
    pub struct BankAccountActor {
        account_id: String,
        mailbox_rx: Receiver<AccountMessage>,
        balance: u64,
        processed_messages: u64,
        rejected_withdrawals: u64,
        completed_transfers_in: u64,
        completed_transfers_out: u64,
        rolled_back_transfers: u64,
    }

    impl BankAccountActor {
        /// Khởi tạo Actor với mã tài khoản, số dư đầu kỳ và đầu nhận hộp thư.
        pub fn new(
            account_id: impl Into<String>,
            initial_balance: u64,
            mailbox_rx: Receiver<AccountMessage>,
        ) -> Self {
            Self {
                account_id: account_id.into(),
                mailbox_rx,
                balance: initial_balance,
                processed_messages: 0,
                rejected_withdrawals: 0,
                completed_transfers_in: 0,
                completed_transfers_out: 0,
                rolled_back_transfers: 0,
            }
        }

        fn apply_message(&mut self, msg: AccountMessage) -> Option<ReplySender<AccountStats>> {
            self.processed_messages += 1;
            match msg {
                AccountMessage::Deposit { amount } => {
                    if amount > 0
                        && let Some(next) = self.balance.checked_add(amount)
                    {
                        self.balance = next;
                    }
                    None
                }
                AccountMessage::DepositConfirmed { amount, respond_to } => {
                    let res = if amount == 0 {
                        Err(ActorError::InvalidAmount("số tiền nạp phải lớn hơn 0"))
                    } else if let Some(next) = self.balance.checked_add(amount) {
                        self.balance = next;
                        Ok(self.balance)
                    } else {
                        Err(ActorError::IntegerOverflow)
                    };
                    let _ = respond_to.send(res);
                    None
                }
                AccountMessage::Withdraw { amount, respond_to } => {
                    let res = if amount == 0 {
                        self.rejected_withdrawals += 1;
                        Err(ActorError::InvalidAmount("số tiền rút phải lớn hơn 0"))
                    } else if self.balance >= amount {
                        self.balance -= amount;
                        Ok(self.balance)
                    } else {
                        self.rejected_withdrawals += 1;
                        Err(ActorError::InsufficientFunds {
                            available: self.balance,
                            requested: amount,
                        })
                    };
                    let _ = respond_to.send(res);
                    None
                }
                AccountMessage::GetBalance { respond_to } => {
                    let _ = respond_to.send(self.balance);
                    None
                }
                AccountMessage::Snapshot { respond_to } => {
                    let _ = respond_to.send(AccountSnapshot {
                        account_id: self.account_id.clone(),
                        balance: self.balance,
                        processed_messages: self.processed_messages,
                        rejected_withdrawals: self.rejected_withdrawals,
                        completed_transfers_in: self.completed_transfers_in,
                        completed_transfers_out: self.completed_transfers_out,
                        rolled_back_transfers: self.rolled_back_transfers,
                    });
                    None
                }
                AccountMessage::TransferTo {
                    amount,
                    target,
                    respond_to,
                } => {
                    if amount == 0 {
                        let _ = respond_to.send(Err(ActorError::InvalidAmount(
                            "số tiền chuyển khoản phải lớn hơn 0",
                        )));
                        return None;
                    }
                    if target.account_id() == self.account_id {
                        let _ = respond_to.send(Err(ActorError::TargetUnavailable(
                            "không thể chuyển khoản sang chính tài khoản nguồn",
                        )));
                        return None;
                    }
                    if self.balance < amount {
                        self.rejected_withdrawals += 1;
                        let _ = respond_to.send(Err(ActorError::InsufficientFunds {
                            available: self.balance,
                            requested: amount,
                        }));
                        return None;
                    }

                    // Trừ tiền cục bộ trước rồi chuyển tiếp không chặn (`try_send`) kèm phong bì gốc.
                    self.balance -= amount;
                    let forwarded = AccountMessage::CreditFromTransfer {
                        from_id: self.account_id.clone(),
                        amount,
                        respond_to,
                    };
                    match target.tx.try_send(forwarded) {
                        Ok(()) => {
                            self.completed_transfers_out += 1;
                        }
                        Err((err, AccountMessage::CreditFromTransfer { respond_to, .. })) => {
                            // Lấy lại quyền sở hữu thông điệp khi gửi thất bại để hoàn tác số dư
                            // và trả lỗi trực tiếp về phong bì khách hàng.
                            self.balance += amount;
                            self.rolled_back_transfers += 1;
                            let mapped = match err {
                                ActorError::MailboxFull => ActorError::MailboxFull,
                                _ => {
                                    ActorError::TargetUnavailable("hòm thư tài khoản đích đã đóng")
                                }
                            };
                            let _ = respond_to.send(Err(mapped));
                        }
                        Err(_) => unreachable!("thông điệp chuyển tiếp luôn là CreditFromTransfer"),
                    }
                    None
                }
                AccountMessage::CreditFromTransfer {
                    from_id,
                    amount,
                    respond_to,
                } => {
                    if let Some(next) = self.balance.checked_add(amount) {
                        self.balance = next;
                        self.completed_transfers_in += 1;
                        let _ = respond_to.send(Ok(TransferReceipt {
                            from_id,
                            to_id: self.account_id.clone(),
                            amount,
                            target_new_balance: self.balance,
                        }));
                    } else {
                        let _ = respond_to.send(Err(ActorError::IntegerOverflow));
                    }
                    None
                }
                AccountMessage::DrainAndStop { respond_to } => Some(respond_to),
            }
        }

        /// Chạy vòng lặp xử lý tuần tự cho tới khi hộp thư đóng hoặc nhận `DrainAndStop`.
        pub fn run(mut self) -> AccountStats {
            let mut drained_on_shutdown = 0_u64;
            while let Ok(msg) = self.mailbox_rx.recv() {
                if let Some(shutdown_reply) = self.apply_message(msg) {
                    while let Ok(queued) = self.mailbox_rx.try_recv() {
                        drained_on_shutdown += 1;
                        let _ = self.apply_message(queued);
                    }
                    let stats = AccountStats {
                        account_id: self.account_id.clone(),
                        final_balance: self.balance,
                        processed_messages: self.processed_messages,
                        drained_on_shutdown,
                    };
                    let _ = shutdown_reply.send(stats.clone());
                    return stats;
                }
            }

            AccountStats {
                account_id: self.account_id,
                final_balance: self.balance,
                processed_messages: self.processed_messages,
                drained_on_shutdown,
            }
        }
    }

    /// Tay cầm Client an toàn đa luồng (`Clone + Send + Sync`) giao tiếp với [`BankAccountActor`].
    #[derive(Debug, Clone)]
    pub struct BankAccountHandle {
        account_id: String,
        tx: MailboxSender,
    }

    impl BankAccountHandle {
        /// Tạo cặp `(BankAccountHandle, BankAccountActor)` nhưng chưa khởi chạy luồng nền.
        pub fn create_mailbox(
            account_id: impl Into<String>,
            initial_balance: u64,
            mode: MailboxMode,
        ) -> Result<(Self, BankAccountActor), ActorError> {
            let account_id = account_id.into();
            if account_id.trim().is_empty() {
                return Err(ActorError::InvalidConfig(
                    "mã tài khoản không được để trống",
                ));
            }
            let (tx, rx) = match mode {
                MailboxMode::Unbounded => {
                    let (tx, rx) = mpsc::channel();
                    (MailboxSender::Unbounded(tx), rx)
                }
                MailboxMode::Bounded(0) => {
                    return Err(ActorError::InvalidConfig(
                        "dung lượng hộp thư giới hạn phải >= 1",
                    ));
                }
                MailboxMode::Bounded(cap) => {
                    let (tx, rx) = mpsc::sync_channel(cap);
                    (MailboxSender::Bounded(tx), rx)
                }
            };
            let handle = Self {
                account_id: account_id.clone(),
                tx,
            };
            let actor = BankAccountActor::new(account_id, initial_balance, rx);
            Ok((handle, actor))
        }

        /// Khởi tạo và chạy [`BankAccountActor`] trên một luồng hệ điều hành riêng biệt.
        pub fn spawn(
            account_id: impl Into<String>,
            initial_balance: u64,
            mode: MailboxMode,
        ) -> Result<(Self, thread::JoinHandle<AccountStats>), ActorError> {
            let (handle, actor) = Self::create_mailbox(account_id, initial_balance, mode)?;
            let join = thread::spawn(move || actor.run());
            Ok((handle, join))
        }

        /// Mã định danh bất biến của tài khoản.
        pub fn account_id(&self) -> &str {
            &self.account_id
        }

        /// Gửi lệnh nạp tiền không cần chờ phản hồi (chặn nếu hộp thư `Bounded` đang đầy).
        pub fn deposit(&self, amount: u64) -> Result<(), ActorError> {
            if amount == 0 {
                return Err(ActorError::InvalidAmount("số tiền nạp phải lớn hơn 0"));
            }
            self.tx
                .send_blocking(AccountMessage::Deposit { amount })
                .map_err(|(err, _)| err)
        }

        /// Thử đẩy lệnh nạp tiền không chặn; trả ngay `MailboxFull` khi hộp thư đầy.
        pub fn try_deposit(&self, amount: u64) -> Result<(), ActorError> {
            if amount == 0 {
                return Err(ActorError::InvalidAmount("số tiền nạp phải lớn hơn 0"));
            }
            self.tx
                .try_send(AccountMessage::Deposit { amount })
                .map_err(|(err, _)| err)
        }

        /// Nạp tiền và chờ xác nhận số dư mới qua phong bì hồi âm `oneshot`.
        pub fn deposit_confirmed(&self, amount: u64, timeout: Duration) -> Result<u64, ActorError> {
            let (resp_tx, resp_rx) = oneshot_pair();
            self.tx
                .send_blocking(AccountMessage::DepositConfirmed {
                    amount,
                    respond_to: resp_tx,
                })
                .map_err(|(err, _)| err)?;
            resp_rx.recv_timeout(timeout)?
        }

        /// Gửi yêu cầu rút tiền và chờ kết quả trả về qua phong bì hồi âm.
        pub fn withdraw(&self, amount: u64) -> Result<u64, ActorError> {
            let (resp_tx, resp_rx) = oneshot_pair();
            self.tx
                .send_blocking(AccountMessage::Withdraw {
                    amount,
                    respond_to: resp_tx,
                })
                .map_err(|(err, _)| err)?;
            resp_rx.recv()?
        }

        /// Gửi yêu cầu rút tiền kèm thời hạn tối đa (`recv_timeout`).
        pub fn withdraw_timeout(&self, amount: u64, timeout: Duration) -> Result<u64, ActorError> {
            let (resp_tx, resp_rx) = oneshot_pair();
            self.tx
                .send_blocking(AccountMessage::Withdraw {
                    amount,
                    respond_to: resp_tx,
                })
                .map_err(|(err, _)| err)?;
            resp_rx.recv_timeout(timeout)?
        }

        /// Vấn tin số dư hiện tại theo mẫu Request-Response.
        pub fn get_balance(&self) -> Result<u64, ActorError> {
            let (resp_tx, resp_rx) = oneshot_pair();
            self.tx
                .send_blocking(AccountMessage::GetBalance {
                    respond_to: resp_tx,
                })
                .map_err(|(err, _)| err)?;
            resp_rx.recv()
        }

        /// Lấy ảnh chụp đầy đủ các chỉ số hoạt động của Actor.
        pub fn snapshot(&self) -> Result<AccountSnapshot, ActorError> {
            let (resp_tx, resp_rx) = oneshot_pair();
            self.tx
                .send_blocking(AccountMessage::Snapshot {
                    respond_to: resp_tx,
                })
                .map_err(|(err, _)| err)?;
            resp_rx.recv()
        }

        /// Chuyển khoản an toàn sang Actor đích bằng cơ chế chuyển tiếp tiếp nối không chặn.
        pub fn transfer_to(
            &self,
            target: &BankAccountHandle,
            amount: u64,
            timeout: Duration,
        ) -> Result<TransferReceipt, ActorError> {
            let (resp_tx, resp_rx) = oneshot_pair();
            self.tx
                .send_blocking(AccountMessage::TransferTo {
                    amount,
                    target: target.clone(),
                    respond_to: resp_tx,
                })
                .map_err(|(err, _)| err)?;
            resp_rx.recv_timeout(timeout)?
        }

        /// Yêu cầu Actor xử lý nốt toàn bộ thư còn tồn trong hộp thư rồi dừng sạch sẽ.
        pub fn shutdown_and_drain(&self, timeout: Duration) -> Result<AccountStats, ActorError> {
            let (resp_tx, resp_rx) = oneshot_pair();
            self.tx
                .send_blocking(AccountMessage::DrainAndStop {
                    respond_to: resp_tx,
                })
                .map_err(|(err, _)| err)?;
            resp_rx.recv_timeout(timeout)
        }
    }
}

pub mod deadlock_lab {
    use std::sync::mpsc::{self, Receiver, Sender};
    use std::thread;
    use std::time::Duration;

    use crate::envelope::{ActorError, ReplySender, oneshot_pair};

    /// Thông điệp minh họa bế tắc vòng tròn khi các Actor gọi đồng bộ lẫn nhau.
    pub enum PeerMessage {
        SetPeer(Sender<PeerMessage>),
        Ask { reply: ReplySender<u32> },
    }

    fn blocking_peer_actor(inbox: Receiver<PeerMessage>, peer_wait_cap: Duration) {
        let mut peer: Option<Sender<PeerMessage>> = None;
        while let Ok(msg) = inbox.recv() {
            match msg {
                PeerMessage::SetPeer(p) => peer = Some(p),
                PeerMessage::Ask { reply } => {
                    let (tx, rx) = oneshot_pair();
                    if let Some(p) = &peer {
                        let _ = p.send(PeerMessage::Ask { reply: tx });
                    }
                    // LỖI KIẾN TRÚC: chặn `recv_timeout` ngay bên trong vòng lặp hộp thư!
                    // X chờ Y trong khi Y chờ X -> cả hai ngừng đọc hộp thư của chính mình.
                    if let Ok(v) = rx.recv_timeout(peer_wait_cap) {
                        let _ = reply.send(v + 1);
                    }
                    // Sau khi hết hạn an toàn, thoát vòng lặp để không rò rỉ luồng OS trong test.
                    break;
                }
            }
        }
    }

    /// Chứng minh hai Actor vẫn có thể bế tắc (Deadlock) khi cùng chặn chờ nhau theo vòng tròn.
    /// Trả về `true` nếu yêu cầu gốc chạm `timeout` vì X và Y đang khóa chéo hộp thư nhau.
    pub fn circular_request_deadlocks(timeout: Duration) -> bool {
        let (tx_x, rx_x) = mpsc::channel();
        let (tx_y, rx_y) = mpsc::channel();
        let safety_cap = timeout.saturating_mul(3);

        let jx = thread::spawn(move || blocking_peer_actor(rx_x, safety_cap));
        let jy = thread::spawn(move || blocking_peer_actor(rx_y, safety_cap));

        let _ = tx_x.send(PeerMessage::SetPeer(tx_y.clone()));
        let _ = tx_y.send(PeerMessage::SetPeer(tx_x.clone()));

        let (reply_tx, reply_rx) = oneshot_pair();
        let _ = tx_x.send(PeerMessage::Ask { reply: reply_tx });

        let timed_out = matches!(reply_rx.recv_timeout(timeout), Err(ActorError::Timeout));
        drop((tx_x, tx_y));
        let _ = jx.join();
        let _ = jy.join();
        timed_out
    }

    enum ChainMsg {
        Pass {
            acc: u32,
            original_reply: ReplySender<u32>,
        },
    }

    fn chain_actor(inbox: Receiver<ChainMsg>, next: Option<Sender<ChainMsg>>) {
        while let Ok(ChainMsg::Pass {
            acc,
            original_reply,
        }) = inbox.recv()
        {
            let updated = acc + 1;
            match &next {
                Some(downstream) => {
                    let _ = downstream.send(ChainMsg::Pass {
                        acc: updated,
                        original_reply,
                    });
                }
                None => {
                    let _ = original_reply.send(updated);
                }
            }
        }
    }

    /// Chuyển tiếp tiếp nối (*Continuation Passing*) theo đồ thị không vòng (DAG):
    /// không Actor nào chặn `recv()` trong vòng lặp hộp thư nên không bao giờ bế tắc.
    pub fn dag_forwarding_completes_without_blocking(
        hops: usize,
        timeout: Duration,
    ) -> Result<u32, ActorError> {
        if hops == 0 {
            return Err(ActorError::InvalidConfig("số chặng DAG phải >= 1"));
        }

        let (reply_tx, reply_rx) = oneshot_pair();
        let mut joins = Vec::with_capacity(hops);
        let mut next_sender: Option<Sender<ChainMsg>> = None;

        // Dựng ngược từ nút cuối về nút đầu để mỗi Actor chỉ giữ Sender tới nút kế tiếp.
        for _ in 0..hops {
            let (tx, rx) = mpsc::channel();
            let downstream = next_sender.take();
            joins.push(thread::spawn(move || chain_actor(rx, downstream)));
            next_sender = Some(tx);
        }

        if let Some(entry) = next_sender.take() {
            let _ = entry.send(ChainMsg::Pass {
                acc: 0,
                original_reply: reply_tx,
            });
            drop(entry);
        }

        let result = reply_rx.recv_timeout(timeout);
        for j in joins {
            let _ = j.join();
        }
        result
    }
}

pub mod supervisor {
    use std::sync::mpsc::{self, Receiver, Sender};
    use std::thread;
    use std::time::Duration;

    use crate::envelope::{ActorError, ReplySender, oneshot_pair};

    /// Chính sách giới hạn số lần khởi động lại của Supervisor theo tinh thần Erlang/OTP.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct RestartPolicy {
        pub max_restarts: usize,
    }

    impl RestartPolicy {
        /// Tạo chính sách giám sát với số lần khởi động lại cho phép.
        pub fn new(max_restarts: usize) -> Result<Self, ActorError> {
            if max_restarts == 0 {
                return Err(ActorError::InvalidConfig(
                    "max_restarts của supervisor phải >= 1",
                ));
            }
            Ok(Self { max_restarts })
        }
    }

    /// Ảnh chụp trạng thái bộ giám sát Supervisor.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct SupervisorStats {
        pub active_generation: u64,
        pub total_restarts: usize,
        pub total_jobs_processed: u64,
        pub exhausted: bool,
    }

    enum WorkerMsg {
        ApplyDelta {
            delta: i64,
            respond_to: ReplySender<Result<i64, ActorError>>,
        },
        CrashNow(&'static str),
    }

    enum SupervisorCmd {
        ApplyDelta {
            delta: i64,
            respond_to: ReplySender<Result<i64, ActorError>>,
        },
        InjectFault {
            reason: &'static str,
            respond_to: ReplySender<Result<SupervisorStats, ActorError>>,
        },
        AwaitGeneration {
            min_generation: u64,
            respond_to: ReplySender<Result<SupervisorStats, ActorError>>,
        },
        GetStats {
            respond_to: ReplySender<SupervisorStats>,
        },
        WorkerExited {
            generation: u64,
            clean: bool,
        },
        Shutdown {
            respond_to: ReplySender<SupervisorStats>,
        },
    }

    /// RAII Sentinel phát tín hiệu ngay khi luồng Worker hoảng loạn (`panic!`) tháo ngăn xếp.
    struct PanicSentinel {
        generation: u64,
        notify_tx: Sender<SupervisorCmd>,
        clean_exit: bool,
    }

    impl Drop for PanicSentinel {
        fn drop(&mut self) {
            let _ = self.notify_tx.send(SupervisorCmd::WorkerExited {
                generation: self.generation,
                clean: self.clean_exit,
            });
        }
    }

    fn worker_loop(
        generation: u64,
        mut state: i64,
        inbox: Receiver<WorkerMsg>,
        notify_tx: Sender<SupervisorCmd>,
    ) {
        let mut sentinel = PanicSentinel {
            generation,
            notify_tx,
            clean_exit: false,
        };

        while let Ok(msg) = inbox.recv() {
            match msg {
                WorkerMsg::ApplyDelta { delta, respond_to } => {
                    let next = state
                        .checked_add(delta)
                        .expect("tràn số học trạng thái worker");
                    // Bất biến nghiệp vụ: trạng thái âm kích hoạt "Let It Crash" để Supervisor dựng lại!
                    assert!(
                        next >= 0,
                        "trạng thái worker âm ({next}) — để Actor sập có kiểm soát!"
                    );
                    state = next;
                    let _ = respond_to.send(Ok(state));
                }
                WorkerMsg::CrashNow(reason) => {
                    panic!("worker thế hệ #{generation} cố ý sập: {reason}");
                }
            }
        }

        sentinel.clean_exit = true;
    }

    struct ActiveWorker {
        generation: u64,
        tx: Option<Sender<WorkerMsg>>,
        join: thread::JoinHandle<()>,
    }

    fn spawn_worker(
        generation: u64,
        initial_state: i64,
        notify_tx: Sender<SupervisorCmd>,
    ) -> ActiveWorker {
        let (tx, rx) = mpsc::channel();
        let join = thread::spawn(move || worker_loop(generation, initial_state, rx, notify_tx));
        ActiveWorker {
            generation,
            tx: Some(tx),
            join,
        }
    }

    struct SupervisorActor {
        initial_state: i64,
        policy: RestartPolicy,
        inbox: Receiver<SupervisorCmd>,
        self_tx: Sender<SupervisorCmd>,
        active: Option<ActiveWorker>,
        generation: u64,
        total_restarts: usize,
        total_jobs_processed: u64,
        exhausted: bool,
        pending_fault_waiters: Vec<ReplySender<Result<SupervisorStats, ActorError>>>,
        generation_waiters: Vec<(u64, ReplySender<Result<SupervisorStats, ActorError>>)>,
    }

    impl SupervisorActor {
        fn snapshot(&self) -> SupervisorStats {
            SupervisorStats {
                active_generation: self.generation,
                total_restarts: self.total_restarts,
                total_jobs_processed: self.total_jobs_processed,
                exhausted: self.exhausted,
            }
        }

        fn notify_waiters(&mut self) {
            let stats = self.snapshot();
            for waiter in self.pending_fault_waiters.drain(..) {
                if self.exhausted {
                    let _ = waiter.send(Err(ActorError::RestartBudgetExhausted {
                        max_restarts: self.policy.max_restarts,
                    }));
                } else {
                    let _ = waiter.send(Ok(stats.clone()));
                }
            }

            let mut remaining = Vec::new();
            for (min_gen, waiter) in self.generation_waiters.drain(..) {
                if self.exhausted {
                    let _ = waiter.send(Err(ActorError::RestartBudgetExhausted {
                        max_restarts: self.policy.max_restarts,
                    }));
                } else if self.generation >= min_gen {
                    let _ = waiter.send(Ok(stats.clone()));
                } else {
                    remaining.push((min_gen, waiter));
                }
            }
            self.generation_waiters = remaining;
        }

        fn run(mut self) -> SupervisorStats {
            while let Ok(cmd) = self.inbox.recv() {
                match cmd {
                    SupervisorCmd::ApplyDelta { delta, respond_to } => {
                        if self.exhausted {
                            let _ = respond_to.send(Err(ActorError::RestartBudgetExhausted {
                                max_restarts: self.policy.max_restarts,
                            }));
                            continue;
                        }
                        if let Some(worker) = &self.active
                            && let Some(tx) = &worker.tx
                        {
                            self.total_jobs_processed += 1;
                            if let Err(err) = tx.send(WorkerMsg::ApplyDelta { delta, respond_to }) {
                                let WorkerMsg::ApplyDelta { respond_to, .. } = err.0 else {
                                    unreachable!();
                                };
                                let _ = respond_to.send(Err(ActorError::ReplyDropped));
                            }
                        } else {
                            let _ = respond_to.send(Err(ActorError::MailboxClosed));
                        }
                    }
                    SupervisorCmd::InjectFault { reason, respond_to } => {
                        if self.exhausted {
                            let _ = respond_to.send(Err(ActorError::RestartBudgetExhausted {
                                max_restarts: self.policy.max_restarts,
                            }));
                            continue;
                        }
                        if let Some(worker) = &self.active
                            && let Some(tx) = &worker.tx
                        {
                            self.pending_fault_waiters.push(respond_to);
                            let _ = tx.send(WorkerMsg::CrashNow(reason));
                        } else {
                            let _ = respond_to.send(Err(ActorError::MailboxClosed));
                        }
                    }
                    SupervisorCmd::AwaitGeneration {
                        min_generation,
                        respond_to,
                    } => {
                        if self.exhausted {
                            let _ = respond_to.send(Err(ActorError::RestartBudgetExhausted {
                                max_restarts: self.policy.max_restarts,
                            }));
                        } else if self.generation >= min_generation {
                            let _ = respond_to.send(Ok(self.snapshot()));
                        } else {
                            self.generation_waiters.push((min_generation, respond_to));
                        }
                    }
                    SupervisorCmd::GetStats { respond_to } => {
                        let _ = respond_to.send(self.snapshot());
                    }
                    SupervisorCmd::WorkerExited { generation, clean } => {
                        let matches_active = self
                            .active
                            .as_ref()
                            .is_some_and(|w| w.generation == generation);
                        if !matches_active {
                            continue;
                        }
                        if let Some(mut dead) = self.active.take() {
                            drop(dead.tx.take());
                            let panicked = dead.join.join().is_err() || !clean;
                            if panicked {
                                if self.total_restarts < self.policy.max_restarts {
                                    self.total_restarts += 1;
                                    self.generation += 1;
                                    self.active = Some(spawn_worker(
                                        self.generation,
                                        self.initial_state,
                                        self.self_tx.clone(),
                                    ));
                                } else {
                                    self.exhausted = true;
                                }
                                self.notify_waiters();
                            }
                        }
                    }
                    SupervisorCmd::Shutdown { respond_to } => {
                        if let Some(mut worker) = self.active.take() {
                            drop(worker.tx.take());
                            let _ = worker.join.join();
                        }
                        let stats = self.snapshot();
                        let _ = respond_to.send(stats.clone());
                        return stats;
                    }
                }
            }

            if let Some(mut worker) = self.active.take() {
                drop(worker.tx.take());
                let _ = worker.join.join();
            }
            self.snapshot()
        }
    }

    /// Tay cầm giao tiếp với Actor Giám sát kiểu Erlang/OTP.
    #[derive(Debug, Clone)]
    pub struct SupervisorHandle {
        tx: Sender<SupervisorCmd>,
    }

    impl SupervisorHandle {
        /// Khởi tạo bộ giám sát và thế hệ Worker đầu tiên (`active_generation = 1`).
        pub fn spawn(
            initial_state: i64,
            policy: RestartPolicy,
        ) -> Result<(Self, thread::JoinHandle<SupervisorStats>), ActorError> {
            if initial_state < 0 {
                return Err(ActorError::InvalidConfig(
                    "trạng thái khởi tạo worker phải >= 0",
                ));
            }
            let (tx, rx) = mpsc::channel();
            let worker = spawn_worker(1, initial_state, tx.clone());
            let sup = SupervisorActor {
                initial_state,
                policy,
                inbox: rx,
                self_tx: tx.clone(),
                active: Some(worker),
                generation: 1,
                total_restarts: 0,
                total_jobs_processed: 0,
                exhausted: false,
                pending_fault_waiters: Vec::new(),
                generation_waiters: Vec::new(),
            };
            let join = thread::spawn(move || sup.run());
            Ok((Self { tx }, join))
        }

        /// Gửi tác vụ cập nhật trạng thái tới Worker hiện hành.
        /// Nếu tác vụ làm Worker hoảng loạn, caller nhận `ReplyDropped` thay vì bị sập lây.
        pub fn apply(&self, delta: i64, timeout: Duration) -> Result<i64, ActorError> {
            let (resp_tx, resp_rx) = oneshot_pair();
            self.tx
                .send(SupervisorCmd::ApplyDelta {
                    delta,
                    respond_to: resp_tx,
                })
                .map_err(|_| ActorError::MailboxClosed)?;
            resp_rx.recv_timeout(timeout)?
        }

        /// Cố ý gây sập Worker hiện tại và chờ phản ứng khởi động lại của Supervisor.
        pub fn inject_fault_and_wait_restart(
            &self,
            reason: &'static str,
            timeout: Duration,
        ) -> Result<SupervisorStats, ActorError> {
            let (resp_tx, resp_rx) = oneshot_pair();
            self.tx
                .send(SupervisorCmd::InjectFault {
                    reason,
                    respond_to: resp_tx,
                })
                .map_err(|_| ActorError::MailboxClosed)?;
            resp_rx.recv_timeout(timeout)?
        }

        /// Chờ phản ứng theo sự kiện (không polling) cho tới khi đạt thế hệ `min_generation`.
        pub fn await_generation(
            &self,
            min_generation: u64,
            timeout: Duration,
        ) -> Result<SupervisorStats, ActorError> {
            let (resp_tx, resp_rx) = oneshot_pair();
            self.tx
                .send(SupervisorCmd::AwaitGeneration {
                    min_generation,
                    respond_to: resp_tx,
                })
                .map_err(|_| ActorError::MailboxClosed)?;
            resp_rx.recv_timeout(timeout)?
        }

        /// Vấn tin thống kê hiện tại của Supervisor.
        pub fn stats(&self, timeout: Duration) -> Result<SupervisorStats, ActorError> {
            let (resp_tx, resp_rx) = oneshot_pair();
            self.tx
                .send(SupervisorCmd::GetStats {
                    respond_to: resp_tx,
                })
                .map_err(|_| ActorError::MailboxClosed)?;
            resp_rx.recv_timeout(timeout)
        }

        /// Đóng Worker đang chạy và tắt Supervisor một cách trật tự.
        pub fn shutdown(self, timeout: Duration) -> Result<SupervisorStats, ActorError> {
            let (resp_tx, resp_rx) = oneshot_pair();
            self.tx
                .send(SupervisorCmd::Shutdown {
                    respond_to: resp_tx,
                })
                .map_err(|_| ActorError::MailboxClosed)?;
            resp_rx.recv_timeout(timeout)
        }
    }
}

pub use bank_actor::{
    AccountMessage, AccountSnapshot, AccountStats, BankAccountActor, BankAccountHandle,
    MailboxMode, TransferReceipt,
};
pub use deadlock_lab::{circular_request_deadlocks, dag_forwarding_completes_without_blocking};
pub use envelope::{ActorError, ReplyReceiver, ReplySender, oneshot_pair};
pub use supervisor::{RestartPolicy, SupervisorHandle, SupervisorStats};

use std::thread;
use std::time::Duration;

/// Chạy kịch bản minh họa toàn diện các cơ chế Actor của Chương 50 (tất định 100%).
pub fn run_demo() -> Result<(), Box<dyn std::error::Error>> {
    println!("==================================================================");
    println!("   CHƯƠNG 50: MÔ HÌNH ACTOR & GIAO TIẾP HỘP THƯ ĐA LUỒNG RUST    ");
    println!("==================================================================");

    let timeout = Duration::from_secs(2);

    // 1. Khởi tạo cặp Actor tài khoản ngân hàng (Bounded mailbox tạo áp lực ngược)
    let (alice, alice_join) = BankAccountHandle::spawn("ALICE", 100_000, MailboxMode::Bounded(16))?;
    let (bob, bob_join) = BankAccountHandle::spawn("BOB", 250_000, MailboxMode::Unbounded)?;

    let alice_after_dep = alice.deposit_confirmed(250_000, timeout)?;
    assert_eq!(alice_after_dep, 350_000);
    println!("\n[1] ALICE nạp xác nhận 250_000đ -> số dư = {alice_after_dep}đ");

    // Kiểm tra non-blocking try_recv trên phong bì oneshot trước khi sử dụng
    let (probe_tx, probe_rx) = oneshot_pair::<u64>();
    assert_eq!(probe_rx.try_recv()?, None);
    let _ = probe_tx.send(42);
    assert_eq!(probe_rx.try_recv()?, Some(42));

    // 2. Nhiều luồng rút tiền đồng thời trên ALICE mà không dùng Mutex nào
    let mut workers = Vec::new();
    for _ in 0..3 {
        let h = alice.clone();
        workers.push(thread::spawn(move || h.withdraw_timeout(150_000, timeout)));
    }
    let mut ok_count = 0;
    for w in workers {
        if w.join().expect("luồng rút tiền không panic").is_ok() {
            ok_count += 1;
        }
    }
    assert_eq!(ok_count, 2);
    assert_eq!(alice.get_balance()?, 50_000);
    println!("[2] 3 luồng đồng thời rút 150_000đ trên ALICE: {ok_count} thành công, còn 50_000đ");

    // 3. Chuyển khoản không chặn qua chuyển tiếp tiếp nối (Continuation Passing)
    let receipt = bob.transfer_to(&alice, 100_000, timeout)?;
    assert_eq!(receipt.target_new_balance, 150_000);
    let alice_snap = alice.snapshot()?;
    let bob_snap = bob.snapshot()?;
    assert_eq!(alice_snap.balance + bob_snap.balance, 300_000);
    println!(
        "[3] BOB chuyển 100_000đ -> ALICE không chặn: ALICE={}đ, BOB={}đ",
        alice_snap.balance, bob_snap.balance
    );

    // 4. Chứng minh áp lực ngược trên hộp thư Bounded(1) trước khi Actor khởi chạy
    let (bounded_tx, bounded_actor) =
        BankAccountHandle::create_mailbox("BUFFER", 0, MailboxMode::Bounded(1))?;
    bounded_tx.try_deposit(10)?;
    assert_eq!(bounded_tx.try_deposit(20), Err(ActorError::MailboxFull));
    let bounded_join = thread::spawn(move || bounded_actor.run());
    drop(bounded_tx);
    let bounded_stats = bounded_join.join().expect("bounded actor hoàn tất");
    assert_eq!(bounded_stats.final_balance, 10);
    println!(
        "[4] Hộp thư Bounded(1) đẩy trả MailboxFull tức thì, giữ số dư cuối = {}đ",
        bounded_stats.final_balance
    );

    // 5. Xả hộp thư êm ái (Graceful Drain) và đóng các Actor tài khoản
    let alice_stats = alice.shutdown_and_drain(timeout)?;
    let bob_stats = bob.shutdown_and_drain(timeout)?;
    assert_eq!(alice_join.join().expect("join ALICE"), alice_stats);
    assert_eq!(bob_join.join().expect("join BOB"), bob_stats);

    // 6. Chứng minh Actor vẫn có thể Deadlock nếu chặn vòng tròn & cách sửa bằng DAG
    let deadlocked = circular_request_deadlocks(Duration::from_millis(40));
    assert!(deadlocked);
    let dag_total = dag_forwarding_completes_without_blocking(5, timeout)?;
    assert_eq!(dag_total, 5);
    println!(
        "[5] Deadlock vòng tròn tái hiện={deadlocked} | Chuỗi tiếp nối DAG 5 chặng={dag_total}"
    );

    // 7. Giám sát "Let It Crash" kiểu Erlang/OTP
    let policy = RestartPolicy::new(2)?;
    let (sup, sup_join) = SupervisorHandle::spawn(100, policy)?;
    assert_eq!(sup.apply(50, timeout)?, 150);
    let after_crash = sup.inject_fault_and_wait_restart("lỗi giả lập", timeout)?;
    assert_eq!(after_crash.active_generation, 2);
    assert_eq!(after_crash.total_restarts, 1);
    assert_eq!(sup.apply(25, timeout)?, 125);
    let sup_stats = sup.shutdown(timeout)?;
    assert_eq!(sup_join.join().expect("join supervisor"), sup_stats);
    println!(
        "[6] Supervisor phục hồi thế hệ #{}, restarts={}, jobs={}",
        sup_stats.active_generation, sup_stats.total_restarts, sup_stats.total_jobs_processed
    );

    println!("\n==================================================================");
    println!("   HOÀN TẤT KIỂM CHỨNG: KHÔNG MUTEX NGHIỆP VỤ, KHÔNG RÒ RỈ LUỒNG  ");
    println!("==================================================================");
    Ok(())
}

fn main() {
    if let Err(err) = run_demo() {
        eprintln!("Lỗi chạy minh họa Chương 50: {err}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEST_TIMEOUT: Duration = Duration::from_secs(2);

    #[test]
    fn oneshot_pair_delivers_single_reply_and_consumes_sender() {
        let (tx, rx) = oneshot_pair::<String>();
        assert_eq!(rx.try_recv(), Ok(None));
        assert_eq!(tx.send("xác nhận".to_string()), Ok(()));
        assert_eq!(rx.recv(), Ok("xác nhận".to_string()));
    }

    #[test]
    fn oneshot_reply_dropped_when_sender_drops_without_sending() {
        let (tx, rx) = oneshot_pair::<u64>();
        drop(tx);
        assert_eq!(rx.recv(), Err(ActorError::ReplyDropped));
    }

    #[test]
    fn oneshot_recv_timeout_reports_timeout_when_empty() {
        let (_tx, rx) = oneshot_pair::<u64>();
        assert_eq!(
            rx.recv_timeout(Duration::from_millis(15)),
            Err(ActorError::Timeout)
        );
    }

    #[test]
    fn actor_spawn_rejects_empty_id_and_zero_bounded_capacity() {
        assert_eq!(
            BankAccountHandle::spawn("   ", 0, MailboxMode::Unbounded).unwrap_err(),
            ActorError::InvalidConfig("mã tài khoản không được để trống")
        );
        assert_eq!(
            BankAccountHandle::spawn("ACC1", 0, MailboxMode::Bounded(0)).unwrap_err(),
            ActorError::InvalidConfig("dung lượng hộp thư giới hạn phải >= 1")
        );
    }

    #[test]
    fn deposit_and_get_balance_maintain_exact_sequential_state() {
        let (handle, join) =
            BankAccountHandle::spawn("ACC_SEQ", 1_000, MailboxMode::Unbounded).unwrap();
        handle.deposit(500).unwrap();
        let updated = handle.deposit_confirmed(250, TEST_TIMEOUT).unwrap();
        assert_eq!(updated, 1_750);
        assert_eq!(handle.get_balance().unwrap(), 1_750);
        drop(handle);
        let stats = join.join().unwrap();
        assert_eq!(stats.final_balance, 1_750);
    }

    #[test]
    fn rejects_zero_amount_and_detects_integer_overflow_safely() {
        let (handle, join) =
            BankAccountHandle::spawn("ACC_OVF", u64::MAX - 10, MailboxMode::Unbounded).unwrap();
        assert!(matches!(
            handle.deposit(0),
            Err(ActorError::InvalidAmount(_))
        ));
        assert!(matches!(
            handle.withdraw(0),
            Err(ActorError::InvalidAmount(_))
        ));
        assert_eq!(
            handle.deposit_confirmed(20, TEST_TIMEOUT),
            Err(ActorError::IntegerOverflow)
        );
        assert_eq!(handle.get_balance().unwrap(), u64::MAX - 10);
        drop(handle);
        join.join().unwrap();
    }

    #[test]
    fn concurrent_withdrawals_never_overdraw() {
        let (handle, join) =
            BankAccountHandle::spawn("ACC_CONC", 1_000, MailboxMode::Unbounded).unwrap();
        let threads: Vec<_> = (0..20)
            .map(|_| {
                let h = handle.clone();
                thread::spawn(move || h.withdraw(100).is_ok())
            })
            .collect();
        let ok = threads
            .into_iter()
            .map(|t| t.join().unwrap())
            .filter(|&ok| ok)
            .count();
        assert_eq!(ok, 10);
        assert_eq!(handle.get_balance().unwrap(), 0);
        let snap = handle.snapshot().unwrap();
        assert_eq!(snap.rejected_withdrawals, 10);
        drop(handle);
        join.join().unwrap();
    }

    #[test]
    fn bounded_mailbox_applies_backpressure_with_try_deposit() {
        let (handle, actor) =
            BankAccountHandle::create_mailbox("BOUNDED", 0, MailboxMode::Bounded(2)).unwrap();
        assert_eq!(handle.try_deposit(100), Ok(()));
        assert_eq!(handle.try_deposit(200), Ok(()));
        // Lần thứ 3 khi Actor chưa rút thư phải trả về MailboxFull ngay lập tức.
        assert_eq!(handle.try_deposit(300), Err(ActorError::MailboxFull));

        let join = thread::spawn(move || actor.run());
        assert_eq!(handle.get_balance().unwrap(), 300);
        drop(handle);
        let stats = join.join().unwrap();
        assert_eq!(stats.final_balance, 300);
    }

    #[test]
    fn transfer_to_completes_atomically_across_two_actors() {
        let (a, ja) = BankAccountHandle::spawn("A", 500, MailboxMode::Unbounded).unwrap();
        let (b, jb) = BankAccountHandle::spawn("B", 100, MailboxMode::Unbounded).unwrap();

        let receipt = a.transfer_to(&b, 180, TEST_TIMEOUT).unwrap();
        assert_eq!(
            receipt,
            TransferReceipt {
                from_id: "A".to_string(),
                to_id: "B".to_string(),
                amount: 180,
                target_new_balance: 280,
            }
        );
        assert_eq!(a.get_balance().unwrap(), 320);
        assert_eq!(b.get_balance().unwrap(), 280);

        drop((a, b));
        ja.join().unwrap();
        jb.join().unwrap();
    }

    #[test]
    fn transfer_to_rejects_insufficient_funds_and_self_transfer() {
        let (a, ja) = BankAccountHandle::spawn("A", 50, MailboxMode::Unbounded).unwrap();
        let (b, jb) = BankAccountHandle::spawn("B", 0, MailboxMode::Unbounded).unwrap();

        assert_eq!(
            a.transfer_to(&b, 100, TEST_TIMEOUT),
            Err(ActorError::InsufficientFunds {
                available: 50,
                requested: 100
            })
        );
        assert!(matches!(
            a.transfer_to(&a, 10, TEST_TIMEOUT),
            Err(ActorError::TargetUnavailable(_))
        ));
        assert_eq!(a.get_balance().unwrap(), 50);
        assert_eq!(b.get_balance().unwrap(), 0);

        drop((a, b));
        ja.join().unwrap();
        jb.join().unwrap();
    }

    #[test]
    fn transfer_to_rolls_back_source_balance_when_target_mailbox_closed() {
        let (a, ja) = BankAccountHandle::spawn("A", 500, MailboxMode::Unbounded).unwrap();
        let (b, jb) = BankAccountHandle::spawn("B", 100, MailboxMode::Unbounded).unwrap();
        let _ = b.shutdown_and_drain(TEST_TIMEOUT).unwrap();
        jb.join().unwrap();

        let err = a.transfer_to(&b, 200, TEST_TIMEOUT).unwrap_err();
        assert!(matches!(err, ActorError::TargetUnavailable(_)));
        let snap = a.snapshot().unwrap();
        assert_eq!(snap.balance, 500);
        assert_eq!(snap.rolled_back_transfers, 1);

        drop(a);
        ja.join().unwrap();
    }

    #[test]
    fn transfer_to_rolls_back_source_balance_when_target_mailbox_full() {
        let (a, ja) = BankAccountHandle::spawn("A", 400, MailboxMode::Unbounded).unwrap();
        let (b, b_actor) =
            BankAccountHandle::create_mailbox("B_FULL", 0, MailboxMode::Bounded(1)).unwrap();
        b.try_deposit(50).unwrap(); // Lấp đầy duy nhất 1 ô trống trong hộp thư B

        let err = a.transfer_to(&b, 150, TEST_TIMEOUT).unwrap_err();
        assert_eq!(err, ActorError::MailboxFull);
        assert_eq!(a.snapshot().unwrap().balance, 400);
        assert_eq!(a.snapshot().unwrap().rolled_back_transfers, 1);

        // Khi B bắt đầu xử lý, số dư của B vẫn bảo toàn 50 ban đầu
        let jb = thread::spawn(move || b_actor.run());
        assert_eq!(b.get_balance().unwrap(), 50);
        drop((a, b));
        ja.join().unwrap();
        jb.join().unwrap();
    }

    #[test]
    fn concurrent_bidirectional_transfers_preserve_total_money_and_never_deadlock() {
        let (a, ja) = BankAccountHandle::spawn("A", 1_000, MailboxMode::Unbounded).unwrap();
        let (b, jb) = BankAccountHandle::spawn("B", 1_000, MailboxMode::Unbounded).unwrap();

        std::thread::scope(|s| {
            for i in 0..8 {
                let ha = a.clone();
                let hb = b.clone();
                s.spawn(move || {
                    for _ in 0..10 {
                        if i % 2 == 0 {
                            let _ = ha.transfer_to(&hb, 25, TEST_TIMEOUT);
                        } else {
                            let _ = hb.transfer_to(&ha, 25, TEST_TIMEOUT);
                        }
                    }
                });
            }
        });

        let total = a.get_balance().unwrap() + b.get_balance().unwrap();
        assert_eq!(total, 2_000);
        drop((a, b));
        ja.join().unwrap();
        jb.join().unwrap();
    }

    #[test]
    fn graceful_shutdown_drains_all_buffered_messages_before_stopping() {
        let (handle, actor) =
            BankAccountHandle::create_mailbox("DRAIN", 0, MailboxMode::Bounded(8)).unwrap();
        handle.try_deposit(10).unwrap();
        handle.try_deposit(20).unwrap();
        handle.try_deposit(30).unwrap();

        let join = thread::spawn(move || actor.run());
        let stats = handle.shutdown_and_drain(TEST_TIMEOUT).unwrap();
        assert_eq!(stats.final_balance, 60);
        assert_eq!(join.join().unwrap(), stats);
        drop(handle);
    }

    #[test]
    fn drain_and_stop_processes_trailing_messages_queued_behind_shutdown() {
        let (tx, rx) = std::sync::mpsc::channel();
        let (stop_tx, stop_rx) = oneshot_pair();
        tx.send(AccountMessage::Deposit { amount: 10 }).unwrap();
        tx.send(AccountMessage::DrainAndStop {
            respond_to: stop_tx,
        })
        .unwrap();
        tx.send(AccountMessage::Deposit { amount: 25 }).unwrap();
        tx.send(AccountMessage::Deposit { amount: 15 }).unwrap();

        let join = thread::spawn(move || BankAccountActor::new("DRAIN_TRAILING", 0, rx).run());
        let stats = stop_rx.recv_timeout(TEST_TIMEOUT).unwrap();
        assert_eq!(stats.final_balance, 50);
        assert_eq!(stats.drained_on_shutdown, 2);
        assert_eq!(stats.processed_messages, 4);
        assert_eq!(join.join().unwrap(), stats);
    }

    #[test]
    fn withdraw_rejects_insufficient_funds_without_altering_balance() {
        let (handle, join) =
            BankAccountHandle::spawn("ACC_LOW", 120, MailboxMode::Unbounded).unwrap();
        assert_eq!(
            handle.withdraw_timeout(200, TEST_TIMEOUT),
            Err(ActorError::InsufficientFunds {
                available: 120,
                requested: 200
            })
        );
        assert_eq!(handle.get_balance().unwrap(), 120);
        let snap = handle.snapshot().unwrap();
        assert_eq!(snap.rejected_withdrawals, 1);
        drop(handle);
        join.join().unwrap();
    }

    #[test]
    fn sending_after_actor_shutdown_returns_mailbox_closed() {
        let (handle, join) =
            BankAccountHandle::spawn("CLOSED", 100, MailboxMode::Unbounded).unwrap();
        let _ = handle.shutdown_and_drain(TEST_TIMEOUT).unwrap();
        join.join().unwrap();

        assert_eq!(handle.deposit(10), Err(ActorError::MailboxClosed));
        assert_eq!(handle.try_deposit(10), Err(ActorError::MailboxClosed));
        assert_eq!(handle.get_balance(), Err(ActorError::MailboxClosed));
    }

    #[test]
    fn circular_synchronous_requests_deadlock() {
        assert!(circular_request_deadlocks(Duration::from_millis(60)));
    }

    #[test]
    fn dag_forwarding_completes_linear_chain_without_blocking() {
        assert_eq!(
            dag_forwarding_completes_without_blocking(1, TEST_TIMEOUT),
            Ok(1)
        );
        assert_eq!(
            dag_forwarding_completes_without_blocking(6, TEST_TIMEOUT),
            Ok(6)
        );
    }

    #[test]
    fn dag_forwarding_rejects_zero_hops() {
        assert!(matches!(
            dag_forwarding_completes_without_blocking(0, TEST_TIMEOUT),
            Err(ActorError::InvalidConfig(_))
        ));
    }

    #[test]
    fn supervisor_rejects_invalid_initial_config() {
        assert!(matches!(
            RestartPolicy::new(0),
            Err(ActorError::InvalidConfig(_))
        ));
        let policy = RestartPolicy::new(2).unwrap();
        assert!(matches!(
            SupervisorHandle::spawn(-1, policy),
            Err(ActorError::InvalidConfig(_))
        ));
    }

    #[test]
    fn supervisor_handles_normal_jobs_in_generation_one() {
        let policy = RestartPolicy::new(2).unwrap();
        let (sup, join) = SupervisorHandle::spawn(100, policy).unwrap();
        assert_eq!(sup.apply(50, TEST_TIMEOUT), Ok(150));
        assert_eq!(sup.apply(-20, TEST_TIMEOUT), Ok(130));
        let stats = sup.stats(TEST_TIMEOUT).unwrap();
        assert_eq!(stats.active_generation, 1);
        assert_eq!(stats.total_restarts, 0);
        assert_eq!(stats.total_jobs_processed, 2);
        let final_stats = sup.shutdown(TEST_TIMEOUT).unwrap();
        assert_eq!(join.join().unwrap(), final_stats);
    }

    #[test]
    fn supervisor_recovers_from_spontaneous_panic_and_resets_state() {
        let policy = RestartPolicy::new(3).unwrap();
        let (sup, join) = SupervisorHandle::spawn(100, policy).unwrap();
        assert_eq!(sup.apply(50, TEST_TIMEOUT), Ok(150));

        // Đẩy trạng thái về âm -> Worker tự panic theo "Let It Crash", caller nhận ReplyDropped
        assert_eq!(sup.apply(-999, TEST_TIMEOUT), Err(ActorError::ReplyDropped));

        // Chờ phản ứng theo sự kiện (không polling) sang thế hệ #2 có trạng thái sạch 100
        let recovered = sup.await_generation(2, TEST_TIMEOUT).unwrap();
        assert_eq!(recovered.active_generation, 2);
        assert_eq!(recovered.total_restarts, 1);
        assert!(!recovered.exhausted);
        assert_eq!(sup.apply(25, TEST_TIMEOUT), Ok(125));

        let final_stats = sup.shutdown(TEST_TIMEOUT).unwrap();
        assert_eq!(join.join().unwrap(), final_stats);
    }

    #[test]
    fn supervisor_exhausts_restart_budget_after_repeated_crashes() {
        let policy = RestartPolicy::new(2).unwrap();
        let (sup, join) = SupervisorHandle::spawn(10, policy).unwrap();

        let s1 = sup
            .inject_fault_and_wait_restart("sự cố #1", TEST_TIMEOUT)
            .unwrap();
        assert_eq!(s1.active_generation, 2);
        assert_eq!(s1.total_restarts, 1);

        let s2 = sup
            .inject_fault_and_wait_restart("sự cố #2", TEST_TIMEOUT)
            .unwrap();
        assert_eq!(s2.active_generation, 3);
        assert_eq!(s2.total_restarts, 2);

        // Lần sập thứ 3 vượt quá max_restarts = 2 -> báo cạn kiệt ngân sách!
        let err = sup
            .inject_fault_and_wait_restart("sự cố #3", TEST_TIMEOUT)
            .unwrap_err();
        assert_eq!(err, ActorError::RestartBudgetExhausted { max_restarts: 2 });
        assert_eq!(
            sup.apply(1, TEST_TIMEOUT),
            Err(ActorError::RestartBudgetExhausted { max_restarts: 2 })
        );

        let final_stats = sup.shutdown(TEST_TIMEOUT).unwrap();
        assert!(final_stats.exhausted);
        assert_eq!(join.join().unwrap(), final_stats);
    }

    #[cfg(all(test, unix))]
    #[test]
    fn unix_high_fanin_mpsc_threads_preserve_conservation_invariant() {
        let (a, ja) = BankAccountHandle::spawn("UNIX_A", 10_000, MailboxMode::Unbounded).unwrap();
        let (b, jb) = BankAccountHandle::spawn("UNIX_B", 10_000, MailboxMode::Unbounded).unwrap();

        thread::scope(|s| {
            for t_idx in 0..8 {
                let ha = a.clone();
                let hb = b.clone();
                s.spawn(move || {
                    for step in 0..25 {
                        if (t_idx + step) % 2 == 0 {
                            let _ = ha.transfer_to(&hb, 15, TEST_TIMEOUT);
                        } else {
                            let _ = hb.transfer_to(&ha, 15, TEST_TIMEOUT);
                        }
                    }
                });
            }
        });

        let snap_a = a.snapshot().unwrap();
        let snap_b = b.snapshot().unwrap();
        assert_eq!(snap_a.balance + snap_b.balance, 20_000);
        assert_eq!(
            snap_a.completed_transfers_out,
            snap_b.completed_transfers_in
        );
        assert_eq!(
            snap_b.completed_transfers_out,
            snap_a.completed_transfers_in
        );
        drop((a, b));
        ja.join().unwrap();
        jb.join().unwrap();
    }

    #[test]
    fn end_to_end_demo_executes_deterministically() {
        assert!(run_demo().is_ok());
    }
}
