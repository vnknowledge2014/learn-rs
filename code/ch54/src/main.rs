#![forbid(unsafe_code)]

//! Chương 54 — Đại dự án tốt nghiệp: Động cơ Xử lý Đơn hàng Phân tán
//! (`DistributedOrderEngine` + `OrderGateway`).
//!
//! Hợp nhất các nguyên lý hệ thống phân tán và Rust 2024 thuần `std`:
//! - [`error`]: Kiểu lỗi miền tường minh [`OrderError`] cài đặt `Display` và `Error`.
//! - [`model`]: Máy trạng thái hữu hạn [`OrderStatus`], [`OrderRequest`],
//!   [`OrderEntity`], báo cáo phục hồi [`RecoveryReport`] và nén [`CompactionReport`].
//! - [`payment`]: Cổng giao ước [`PaymentGateway`] tách rời I/O thanh toán khỏi khóa,
//!   kèm [`MockPaymentGateway`] tất định hỗ trợ tiêm lỗi và chặn luồng kiểm thử.
//! - [`inventory`]: Kho hàng an toàn đa luồng [`InventoryManager`] hỗ trợ đặt giữ
//!   và hoàn trả nhiều đơn vị hàng có kiểm tra tràn số.
//! - [`wal`]: Đóng khung bản ghi WAL bảo vệ bởi tổng kiểm tra IEEE 802.3 CRC32
//!   ([`crc32_ieee`]), chặn tiêm ký tự phân cách, hỗ trợ dọn dẹp RAII [`WalCleanupGuard`].
//! - [`engine`]: Động cơ [`DistributedOrderEngine`] với khóa lũy đẳng 3 trạng thái
//!   và kiểm tra xung đột tải trọng, bảo vệ RAII tự hoàn tác, thứ tự khóa bất biến
//!   `orders -> wal_file`, phục hồi đuôi rách vs từ chối hỏng bit giữa tệp, giao dịch
//!   bù trừ `cancel_order` kèm hộp thư chờ hoàn tiền (`PendingRefund`), và nén WAL
//!   nguyên tử `compact_wal`.
//! - [`pipeline`]: Cổng Actor [`OrderGateway`] dùng `mpsc::sync_channel` có giới hạn
//!   tạo áp lực ngược (`MailboxFull`), phong bì hồi âm một lần và tắt êm ái xả hàng đợi.

pub mod error {
    use std::fmt::{self, Display};

    use crate::model::OrderStatus;

    /// Các lỗi nghiệp vụ, đồng thời, áp lực ngược và lưu trữ trong động cơ đơn hàng.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum OrderError {
        /// Dữ liệu đầu vào không hợp lệ hoặc chứa ký tự có thể tiêm vào WAL.
        InvalidInput(&'static str),
        /// Yêu cầu có cùng khóa lũy đẳng đang được xử lý đồng thời ở luồng khác.
        IdempotencyInProgress,
        /// Cùng khóa lũy đẳng nhưng tham số đơn hàng khác với đơn đã hoàn tất.
        IdempotencyMismatch { key: String, existing_order_id: u64 },
        /// Mã đơn hàng đã tồn tại với một khóa lũy đẳng khác.
        OrderAlreadyExists(u64),
        /// Không tìm thấy mã đơn hàng trong hệ thống.
        OrderNotFound(u64),
        /// Vi phạm máy trạng thái vòng đời đơn hàng.
        InvalidTransition {
            order_id: u64,
            from: OrderStatus,
            to: OrderStatus,
        },
        /// Tồn kho không đủ số lượng yêu cầu.
        OutOfStock {
            item_id: u32,
            requested: u32,
            available: u32,
        },
        /// Cổng thanh toán từ chối giao dịch.
        PaymentDeclined(&'static str),
        /// Lỗi ghi bền vững xuống tệp nhật ký WAL.
        Persistence(&'static str),
        /// Hộp thư cổng Actor đã đầy (áp lực ngược).
        MailboxFull,
        /// Cổng Actor đã đóng và ngừng tiếp nhận yêu cầu mới.
        EngineClosed,
    }

    impl Display for OrderError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::InvalidInput(msg) => write!(f, "đầu vào không hợp lệ: {msg}"),
                Self::IdempotencyInProgress => {
                    write!(f, "yêu cầu cùng khóa lũy đẳng đang được xử lý")
                }
                Self::IdempotencyMismatch {
                    key,
                    existing_order_id,
                } => write!(
                    f,
                    "xung đột tải trọng cho khóa lũy đẳng '{key}' (đã gắn với đơn #{existing_order_id})"
                ),
                Self::OrderAlreadyExists(id) => write!(f, "mã đơn hàng #{id} đã tồn tại"),
                Self::OrderNotFound(id) => write!(f, "không tìm thấy đơn hàng #{id}"),
                Self::InvalidTransition { order_id, from, to } => write!(
                    f,
                    "chuyển trạng thái bất hợp pháp cho đơn #{order_id}: {} -> {}",
                    from.as_str(),
                    to.as_str()
                ),
                Self::OutOfStock {
                    item_id,
                    requested,
                    available,
                } => write!(
                    f,
                    "sản phẩm #{item_id} không đủ tồn kho (yêu cầu {requested}, còn {available})"
                ),
                Self::PaymentDeclined(reason) => write!(f, "thanh toán bị từ chối: {reason}"),
                Self::Persistence(msg) => write!(f, "lỗi lưu trữ WAL: {msg}"),
                Self::MailboxFull => write!(f, "hàng đợi cổng đơn hàng đã đầy (backpressure)"),
                Self::EngineClosed => write!(f, "cổng xử lý đơn hàng đã đóng"),
            }
        }
    }

    impl std::error::Error for OrderError {}
}

pub mod model {
    use std::str::FromStr;

    use crate::error::OrderError;

    /// Độ dài tối đa của khóa chống trùng lặp (Idempotency Key).
    pub const MAX_IDEMPOTENCY_KEY_LEN: usize = 64;
    /// Số lượng sản phẩm tối đa trên một đơn hàng để chặn đầu vào bất thường.
    pub const MAX_ORDER_QUANTITY: u32 = 10_000;
    /// Giới hạn byte tối đa cho mỗi dòng bản ghi WAL khi phục hồi.
    pub const MAX_WAL_LINE_BYTES: usize = 1024;

    /// Các trạng thái vòng đời của một Đơn hàng trong hệ thống phân tán.
    #[derive(Debug, PartialEq, Eq, Clone, Copy)]
    pub enum OrderStatus {
        Pending,
        Validated,
        Paid,
        Fulfilled,
        Cancelled,
    }

    impl OrderStatus {
        /// Biểu diễn chuỗi chuẩn trong tệp nhật ký WAL.
        pub fn as_str(&self) -> &'static str {
            match self {
                Self::Pending => "PENDING",
                Self::Validated => "VALIDATED",
                Self::Paid => "PAID",
                Self::Fulfilled => "FULFILLED",
                Self::Cancelled => "CANCELLED",
            }
        }

        /// Trạng thái này có đang giữ hàng tồn kho thực tế hay không.
        pub fn holds_stock(&self) -> bool {
            matches!(self, Self::Validated | Self::Paid | Self::Fulfilled)
        }

        /// Kiểm tra quy tắc chuyển trạng thái hợp lệ của Máy Trạng Thái (FSM).
        pub fn can_transition_to(self, next: Self) -> bool {
            matches!(
                (self, next),
                (Self::Pending, Self::Validated | Self::Cancelled)
                    | (Self::Validated, Self::Paid | Self::Cancelled)
                    | (Self::Paid, Self::Fulfilled | Self::Cancelled)
            )
        }
    }

    impl FromStr for OrderStatus {
        type Err = ();

        fn from_str(s: &str) -> Result<Self, ()> {
            match s {
                "PENDING" => Ok(Self::Pending),
                "VALIDATED" => Ok(Self::Validated),
                "PAID" => Ok(Self::Paid),
                "FULFILLED" => Ok(Self::Fulfilled),
                "CANCELLED" => Ok(Self::Cancelled),
                _ => Err(()),
            }
        }
    }

    /// Yêu cầu đặt đơn hàng đầu vào từ tầng API hoặc hàng đợi.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct OrderRequest {
        pub idempotency_key: String,
        pub order_id: u64,
        pub customer_id: u64,
        pub item_id: u32,
        pub quantity: u32,
        pub amount_cents: u64,
    }

    impl OrderRequest {
        /// Khởi tạo nhanh một yêu cầu đặt đơn hàng.
        pub fn new(
            idempotency_key: impl Into<String>,
            order_id: u64,
            customer_id: u64,
            item_id: u32,
            quantity: u32,
            amount_cents: u64,
        ) -> Self {
            Self {
                idempotency_key: idempotency_key.into(),
                order_id,
                customer_id,
                item_id,
                quantity,
                amount_cents,
            }
        }

        /// Kiểm tra toàn bộ bất biến đầu vào và chặn tiêm ký tự phân cách/điều khiển vào WAL.
        pub fn validate(&self) -> Result<(), OrderError> {
            if self.order_id == 0 {
                return Err(OrderError::InvalidInput("order_id phải lớn hơn 0"));
            }
            if self.customer_id == 0 {
                return Err(OrderError::InvalidInput("customer_id phải lớn hơn 0"));
            }
            if self.item_id == 0 {
                return Err(OrderError::InvalidInput("item_id phải lớn hơn 0"));
            }
            if self.quantity == 0 || self.quantity > MAX_ORDER_QUANTITY {
                return Err(OrderError::InvalidInput(
                    "quantity phải nằm trong khoảng 1..=10_000",
                ));
            }
            if self.amount_cents == 0 {
                return Err(OrderError::InvalidInput("amount_cents phải lớn hơn 0"));
            }
            validate_idempotency_key(&self.idempotency_key)
        }

        /// Đối chiếu tải trọng yêu cầu với đơn hàng đã hoàn tất để phát hiện tái dùng sai khóa.
        pub fn matches_order(&self, existing: &OrderEntity) -> bool {
            existing.order_id == self.order_id
                && existing.customer_id == self.customer_id
                && existing.item_id == self.item_id
                && existing.quantity == self.quantity
                && existing.amount_cents == self.amount_cents
        }
    }

    /// Kiểm tra khóa chống trùng lặp: không rỗng, dài `<= 64` byte và không chứa `|` hay ký tự điều khiển.
    pub fn validate_idempotency_key(key: &str) -> Result<(), OrderError> {
        if key.is_empty()
            || key.len() > MAX_IDEMPOTENCY_KEY_LEN
            || key.chars().any(|c| c == '|' || c.is_control())
        {
            return Err(OrderError::InvalidInput(
                "khóa Idempotency không hợp lệ (rỗng, quá dài hoặc chứa ký tự điều khiển/`|`)",
            ));
        }
        Ok(())
    }

    /// Thực thể đơn hàng đầy đủ được lưu trong RAM và nối đuôi xuống WAL.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct OrderEntity {
        pub order_id: u64,
        pub customer_id: u64,
        pub item_id: u32,
        pub quantity: u32,
        pub amount_cents: u64,
        pub payment_tx_id: u64,
        pub status: OrderStatus,
        pub idempotency_key: String,
    }

    /// Báo cáo kết quả phục hồi WAL khi khởi động động cơ.
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct RecoveryReport {
        pub recovered_orders: usize,
        pub wal_events_replayed: usize,
        pub truncated_tail_bytes: u64,
    }

    /// Báo cáo kết quả nén gộp tệp WAL nguyên tử.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct CompactionReport {
        pub before_records: usize,
        pub after_records: usize,
        pub before_bytes: u64,
        pub after_bytes: u64,
    }

    /// Ảnh chụp chỉ số vận hành tại một thời điểm của động cơ đơn hàng.
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct EngineMetrics {
        pub total_orders: usize,
        pub paid_orders: usize,
        pub fulfilled_orders: usize,
        pub cancelled_orders: usize,
        pub idempotent_hits: u64,
        pub idempotent_conflicts: u64,
        pub wal_appends: u64,
        pub pending_refunds: usize,
    }
}

pub mod payment {
    use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

    /// Giao ước cổng thanh toán bên ngoài (Dependency Inversion Port).
    ///
    /// Động cơ tuyệt đối không giữ bất kỳ khóa `Mutex` nào khi gọi các phương thức của trait này.
    pub trait PaymentGateway: Send + Sync {
        /// Trừ tiền đơn hàng và trả về mã giao dịch dương (`payment_tx_id`).
        fn charge(
            &self,
            order_id: u64,
            customer_id: u64,
            amount_cents: u64,
        ) -> Result<u64, &'static str>;

        /// Hoàn tiền giao dịch đã thanh toán khi thực hiện bù trừ hủy đơn.
        fn refund(
            &self,
            order_id: u64,
            payment_tx_id: u64,
            amount_cents: u64,
        ) -> Result<(), &'static str>;
    }

    /// Cổng thanh toán mô phỏng tất định, không mạng và an toàn đa luồng.
    #[derive(Debug)]
    pub struct MockPaymentGateway {
        next_tx_id: AtomicU64,
        charges_count: AtomicU64,
        refunds_count: AtomicU64,
        fail_charges: AtomicBool,
        fail_refunds: AtomicBool,
    }

    impl Default for MockPaymentGateway {
        fn default() -> Self {
            Self::new()
        }
    }

    impl MockPaymentGateway {
        /// Khởi tạo cổng thanh toán mặc định ở trạng thái hoạt động bình thường.
        pub fn new() -> Self {
            Self {
                next_tx_id: AtomicU64::new(1),
                charges_count: AtomicU64::new(0),
                refunds_count: AtomicU64::new(0),
                fail_charges: AtomicBool::new(false),
                fail_refunds: AtomicBool::new(false),
            }
        }

        /// Bật/tắt chế độ mô phỏng từ chối thu tiền.
        pub fn set_fail_charges(&self, fail: bool) {
            self.fail_charges.store(fail, Ordering::SeqCst);
        }

        /// Bật/tắt chế độ mô phỏng lỗi tạm thời khi hoàn tiền.
        pub fn set_fail_refunds(&self, fail: bool) {
            self.fail_refunds.store(fail, Ordering::SeqCst);
        }

        /// Số lần trừ tiền thành công đã thực thi.
        pub fn charges_count(&self) -> u64 {
            self.charges_count.load(Ordering::SeqCst)
        }

        /// Số lần hoàn tiền thành công đã thực thi.
        pub fn refunds_count(&self) -> u64 {
            self.refunds_count.load(Ordering::SeqCst)
        }
    }

    impl PaymentGateway for MockPaymentGateway {
        fn charge(
            &self,
            _order_id: u64,
            _customer_id: u64,
            _amount_cents: u64,
        ) -> Result<u64, &'static str> {
            if self.fail_charges.load(Ordering::SeqCst) {
                return Err("ngân hàng phát hành thẻ từ chối giao dịch");
            }
            let tx_id = self.next_tx_id.fetch_add(1, Ordering::SeqCst);
            self.charges_count.fetch_add(1, Ordering::SeqCst);
            Ok(tx_id)
        }

        fn refund(
            &self,
            _order_id: u64,
            _payment_tx_id: u64,
            _amount_cents: u64,
        ) -> Result<(), &'static str> {
            if self.fail_refunds.load(Ordering::SeqCst) {
                return Err("cổng hoàn tiền tạm thời quá tải");
            }
            self.refunds_count.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }
    }
}

pub mod inventory {
    use std::collections::HashMap;
    use std::sync::Mutex;

    use crate::error::OrderError;

    /// Kho hàng an toàn đa luồng (Thread-Safe Inventory Store).
    pub struct InventoryManager {
        stock: Mutex<HashMap<u32, u32>>,
    }

    impl Default for InventoryManager {
        fn default() -> Self {
            Self::new()
        }
    }

    impl InventoryManager {
        /// Kho mặc định cho bài minh họa: sản phẩm `#101` có `10` chiếc, `#102` có `2` chiếc.
        pub fn new() -> Self {
            Self::with_stock(&[(101, 10), (102, 2)])
        }

        /// Khởi tạo kho với bảng tồn kho ban đầu chỉ định.
        pub fn with_stock(items: &[(u32, u32)]) -> Self {
            Self {
                stock: Mutex::new(items.iter().copied().collect()),
            }
        }

        /// Tạm giữ nguyên tử `quantity` đơn vị của sản phẩm `item_id`.
        pub fn reserve(&self, item_id: u32, quantity: u32) -> Result<(), OrderError> {
            if quantity == 0 {
                return Err(OrderError::InvalidInput("số lượng giữ kho phải > 0"));
            }
            let mut guard = self.stock.lock().unwrap();
            match guard.get_mut(&item_id) {
                Some(slot) if *slot >= quantity => {
                    *slot -= quantity;
                    Ok(())
                }
                other => {
                    let available = other.map_or(0, |v| *v);
                    Err(OrderError::OutOfStock {
                        item_id,
                        requested: quantity,
                        available,
                    })
                }
            }
        }

        /// Hoàn trả `quantity` đơn vị sản phẩm về kho (khi hủy đơn hoặc hoàn tác lỗi).
        pub fn release(&self, item_id: u32, quantity: u32) {
            if quantity == 0 {
                return;
            }
            let mut guard = self.stock.lock().unwrap();
            let entry = guard.entry(item_id).or_insert(0);
            *entry = entry.saturating_add(quantity);
        }

        /// Đọc số lượng tồn kho khả dụng hiện tại của sản phẩm `item_id`.
        pub fn get_available_stock(&self, item_id: u32) -> u32 {
            self.stock
                .lock()
                .unwrap()
                .get(&item_id)
                .copied()
                .unwrap_or(0)
        }
    }
}

pub mod wal {
    use std::ffi::OsString;
    use std::fs::{self, File};
    use std::io;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};

    use crate::model::{OrderEntity, OrderStatus};

    static TEMP_SEQ: AtomicU64 = AtomicU64::new(0);

    const fn build_crc32_table() -> [u32; 256] {
        let mut table = [0u32; 256];
        let mut i = 0usize;
        while i < 256 {
            let mut crc = i as u32;
            let mut bit = 0;
            while bit < 8 {
                crc = if crc & 1 != 0 {
                    (crc >> 1) ^ 0xEDB8_8320
                } else {
                    crc >> 1
                };
                bit += 1;
            }
            table[i] = crc;
            i += 1;
        }
        table
    }

    const CRC32_TABLE: [u32; 256] = build_crc32_table();

    /// Tính tổng kiểm tra CRC32 chuẩn IEEE 802.3 (đa thức phản xạ `0xEDB88320`).
    pub fn crc32_ieee(data: &[u8]) -> u32 {
        let mut crc = 0xFFFF_FFFFu32;
        for &b in data {
            let idx = ((crc ^ u32::from(b)) & 0xFF) as usize;
            crc = (crc >> 8) ^ CRC32_TABLE[idx];
        }
        !crc
    }

    /// Đóng gói một bản ghi đơn hàng thành dòng WAL có tổng kiểm tra CRC32:
    /// `order_id|customer_id|item_id|quantity|amount_cents|payment_tx_id|STATUS|idempotency_key|crc32_hex\n`.
    pub fn encode_wal_line(order: &OrderEntity) -> String {
        let payload = format!(
            "{}|{}|{}|{}|{}|{}|{}|{}",
            order.order_id,
            order.customer_id,
            order.item_id,
            order.quantity,
            order.amount_cents,
            order.payment_tx_id,
            order.status.as_str(),
            order.idempotency_key
        );
        let crc = crc32_ieee(payload.as_bytes());
        format!("{payload}|{crc:08x}\n")
    }

    /// Giải mã và kiểm chứng tính toàn vẹn CRC32 của một dòng WAL hoàn chỉnh (không gồm `\n`).
    pub fn decode_wal_line(line: &str) -> io::Result<OrderEntity> {
        let (payload, crc_hex) = line.rsplit_once('|').ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "thiếu trường CRC32 ở cuối dòng WAL",
            )
        })?;
        if crc_hex.len() != 8 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "độ dài mã hex CRC32 không đúng 8 ký tự",
            ));
        }
        let expected_crc = u32::from_str_radix(crc_hex, 16).map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                "mã CRC32 không phải hệ thập lục phân",
            )
        })?;
        let actual_crc = crc32_ieee(payload.as_bytes());
        if actual_crc != expected_crc {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!(
                    "sai lệch CRC32 dòng WAL: kỳ vọng 0x{expected_crc:08x}, thực tế 0x{actual_crc:08x}"
                ),
            ));
        }

        let parts: Vec<&str> = payload.split('|').collect();
        if parts.len() != 8 || parts[7].is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "cấu trúc dòng WAL không đủ 8 trường dữ liệu",
            ));
        }
        let invalid = |msg: &'static str| io::Error::new(io::ErrorKind::InvalidData, msg);
        let order_id: u64 = parts[0].parse().map_err(|_| invalid("order_id WAL lỗi"))?;
        let customer_id: u64 = parts[1]
            .parse()
            .map_err(|_| invalid("customer_id WAL lỗi"))?;
        let item_id: u32 = parts[2].parse().map_err(|_| invalid("item_id WAL lỗi"))?;
        let quantity: u32 = parts[3].parse().map_err(|_| invalid("quantity WAL lỗi"))?;
        let amount_cents: u64 = parts[4]
            .parse()
            .map_err(|_| invalid("amount_cents WAL lỗi"))?;
        let payment_tx_id: u64 = parts[5]
            .parse()
            .map_err(|_| invalid("payment_tx_id WAL lỗi"))?;
        let status: OrderStatus = parts[6].parse().map_err(|_| invalid("status WAL lỗi"))?;
        if order_id == 0 || customer_id == 0 || item_id == 0 || quantity == 0 || amount_cents == 0 {
            return Err(invalid("trường định danh hoặc số lượng/số tiền WAL bằng 0"));
        }

        Ok(OrderEntity {
            order_id,
            customer_id,
            item_id,
            quantity,
            amount_cents,
            payment_tx_id,
            status,
            idempotency_key: parts[7].to_string(),
        })
    }

    /// Tạo đường dẫn tệp tạm phục vụ nén nguyên tử nằm cùng thư mục với tệp WAL gốc.
    pub fn sibling_compact_path(wal_path: &Path) -> PathBuf {
        let mut s = OsString::from(wal_path.as_os_str());
        s.push(".compact.tmp");
        PathBuf::from(s)
    }

    /// Đồng bộ thư mục cha trên Unix để thao tác `fs::rename` bền vững sau mất điện.
    #[cfg(unix)]
    pub fn sync_parent_dir(path: &Path) -> io::Result<()> {
        let parent = match path.parent() {
            Some(p) if !p.as_os_str().is_empty() => p,
            _ => Path::new("."),
        };
        let dir = File::open(parent)?;
        dir.sync_all()
    }

    /// Phiên bản không tác dụng trên Windows (nơi không mở thư mục bằng `File::open`).
    #[cfg(not(unix))]
    pub fn sync_parent_dir(_path: &Path) -> io::Result<()> {
        Ok(())
    }

    /// Tạo đường dẫn tệp WAL duy nhất theo PID và bộ đếm nguyên tử để chạy kiểm thử song song.
    pub fn unique_temp_wal_path(tag: &str) -> PathBuf {
        let seq = TEMP_SEQ.fetch_add(1, Ordering::Relaxed);
        std::env::temp_dir().join(format!(
            "learn_rs_ch54_{}_{}_{}.wal",
            std::process::id(),
            seq,
            tag
        ))
    }

    /// Bảo vệ RAII tự động dọn sạch tệp `.wal` và `.wal.compact.tmp` khi ra khỏi phạm vi.
    pub struct WalCleanupGuard {
        path: PathBuf,
    }

    impl WalCleanupGuard {
        /// Tạo bộ bảo vệ dọn dẹp cho đường dẫn `path`.
        pub fn new(path: PathBuf) -> Self {
            let _ = fs::remove_file(&path);
            let _ = fs::remove_file(sibling_compact_path(&path));
            Self { path }
        }

        /// Trả về đường dẫn tệp WAL đang được quản lý.
        pub fn path(&self) -> &Path {
            &self.path
        }
    }

    impl Drop for WalCleanupGuard {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.path);
            let _ = fs::remove_file(sibling_compact_path(&self.path));
        }
    }
}

pub mod engine {
    use std::collections::HashMap;
    use std::fs::{self, File, OpenOptions};
    use std::io::{self, BufRead, BufReader, BufWriter, Write};
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::{Arc, Mutex};

    use crate::error::OrderError;
    use crate::inventory::InventoryManager;
    use crate::model::{
        CompactionReport, EngineMetrics, MAX_WAL_LINE_BYTES, OrderEntity, OrderRequest,
        OrderStatus, RecoveryReport,
    };
    use crate::payment::PaymentGateway;
    use crate::wal::{decode_wal_line, encode_wal_line, sibling_compact_path, sync_parent_dir};

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum IdempotencyState {
        InProgress,
        Completed(u64),
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    struct RefundTask {
        order_id: u64,
        payment_tx_id: u64,
        amount_cents: u64,
    }

    /// Bảo vệ RAII cho khóa đang xử lý (`InProgress`): tự gỡ khóa khi hàm thoát lỗi hoặc panic.
    struct InProgressGuard<'a> {
        keys: &'a Mutex<HashMap<String, IdempotencyState>>,
        key: Option<String>,
    }

    impl<'a> InProgressGuard<'a> {
        fn new(keys: &'a Mutex<HashMap<String, IdempotencyState>>, key: String) -> Self {
            Self {
                keys,
                key: Some(key),
            }
        }

        fn commit(mut self, order_id: u64) {
            if let Some(key) = self.key.take() {
                let mut guard = self.keys.lock().unwrap();
                guard.insert(key, IdempotencyState::Completed(order_id));
            }
        }
    }

    impl Drop for InProgressGuard<'_> {
        fn drop(&mut self) {
            let Some(key) = self.key.take() else {
                return;
            };
            let Ok(mut guard) = self.keys.lock() else {
                return;
            };
            if matches!(guard.get(&key), Some(IdempotencyState::InProgress)) {
                guard.remove(&key);
            }
        }
    }

    /// Bảo vệ RAII cho phần hàng tồn kho đã giữ: tự hoàn trả nếu thanh toán hoặc ghi WAL thất bại.
    struct StockReservationGuard<'a> {
        inventory: &'a InventoryManager,
        item_id: u32,
        quantity: u32,
        armed: bool,
    }

    impl<'a> StockReservationGuard<'a> {
        fn reserve(
            inventory: &'a InventoryManager,
            item_id: u32,
            quantity: u32,
        ) -> Result<Self, OrderError> {
            inventory.reserve(item_id, quantity)?;
            Ok(Self {
                inventory,
                item_id,
                quantity,
                armed: true,
            })
        }

        fn commit(mut self) {
            self.armed = false;
        }
    }

    impl Drop for StockReservationGuard<'_> {
        fn drop(&mut self) {
            if self.armed {
                self.inventory.release(self.item_id, self.quantity);
            }
        }
    }

    /// Động cơ Xử lý Đơn hàng Phân tán Hợp nhất (`DistributedOrderEngine`).
    ///
    /// Thứ tự khóa bất biến toàn cục (tránh deadlock tuyệt đối):
    /// 1. `idempotency_keys` (khóa lá ngắn hạn, không bao giờ giữ khi khóa `orders` hay gọi I/O).
    /// 2. `inventory` (khóa lá nội bộ trong `InventoryManager`).
    /// 3. `orders` -> `wal_file` (khi ghi bền vững hoặc nén WAL).
    /// 4. `pending_refunds` (khóa lá ngắn hạn cho hộp thư hoàn tiền bù trừ).
    ///
    /// Không bất kỳ `Mutex` nào được giữ trong lúc gọi [`PaymentGateway::charge`] hay [`PaymentGateway::refund`].
    pub struct DistributedOrderEngine {
        orders: Mutex<HashMap<u64, OrderEntity>>,
        idempotency_keys: Mutex<HashMap<String, IdempotencyState>>,
        pending_refunds: Mutex<Vec<RefundTask>>,
        inventory: Arc<InventoryManager>,
        payment_gateway: Arc<dyn PaymentGateway>,
        wal_file: Mutex<Option<File>>,
        wal_path: PathBuf,
        recovery_report: RecoveryReport,
        idempotent_hits: AtomicU64,
        idempotent_conflicts: AtomicU64,
        wal_appends: AtomicU64,
    }

    struct RecoveredWalState {
        orders: HashMap<u64, OrderEntity>,
        keys: HashMap<String, IdempotencyState>,
        report: RecoveryReport,
    }

    impl DistributedOrderEngine {
        /// Mở hoặc khởi tạo mới động cơ xử lý đơn hàng tại `wal_path`.
        ///
        /// `inventory` đại diện cho tồn kho ban đầu trước khi phát lại WAL; các đơn ở trạng thái
        /// giữ hàng (`Validated`, `Paid`, `Fulfilled`) sẽ được trừ lại một cách nguyên tử sau khi
        /// đọc xong toàn bộ WAL.
        pub fn open<P: AsRef<Path>>(
            wal_path: P,
            inventory: Arc<InventoryManager>,
            payment_gateway: Arc<dyn PaymentGateway>,
        ) -> io::Result<Self> {
            let wal_path = wal_path.as_ref().to_path_buf();
            let recovered = Self::recover_from_wal(&wal_path, &inventory)?;
            let append_file = OpenOptions::new()
                .create(true)
                .append(true)
                .open(&wal_path)?;

            Ok(Self {
                orders: Mutex::new(recovered.orders),
                idempotency_keys: Mutex::new(recovered.keys),
                pending_refunds: Mutex::new(Vec::new()),
                inventory,
                payment_gateway,
                wal_file: Mutex::new(Some(append_file)),
                wal_path,
                recovery_report: recovered.report,
                idempotent_hits: AtomicU64::new(0),
                idempotent_conflicts: AtomicU64::new(0),
                wal_appends: AtomicU64::new(0),
            })
        }

        fn recover_from_wal(
            wal_path: &Path,
            inventory: &InventoryManager,
        ) -> io::Result<RecoveredWalState> {
            let file = OpenOptions::new()
                .read(true)
                .write(true)
                .create(true)
                .truncate(false)
                .open(wal_path)?;
            let file_len = file.metadata()?.len();

            let mut orders = HashMap::new();
            let mut keys = HashMap::new();
            let mut valid_len: u64 = 0;
            let mut wal_events_replayed: usize = 0;
            let mut truncated_tail_bytes: u64 = 0;

            {
                let mut reader = BufReader::new(&file);
                let mut buf = Vec::new();
                loop {
                    buf.clear();
                    let n = reader.read_until(b'\n', &mut buf)?;
                    if n == 0 {
                        break;
                    }
                    if buf.len() > MAX_WAL_LINE_BYTES {
                        return Err(io::Error::new(
                            io::ErrorKind::InvalidData,
                            "dòng WAL vượt quá giới hạn byte cho phép",
                        ));
                    }
                    if !buf.ends_with(b"\n") {
                        truncated_tail_bytes = file_len.saturating_sub(valid_len);
                        break;
                    }
                    let trimmed = buf
                        .strip_suffix(b"\n")
                        .map(|r| r.strip_suffix(b"\r").unwrap_or(r))
                        .unwrap_or(&buf);
                    let line = std::str::from_utf8(trimmed).map_err(|_| {
                        io::Error::new(io::ErrorKind::InvalidData, "dòng WAL chứa UTF-8 lỗi")
                    })?;
                    let order = decode_wal_line(line)?;
                    keys.insert(
                        order.idempotency_key.clone(),
                        IdempotencyState::Completed(order.order_id),
                    );
                    orders.insert(order.order_id, order);
                    wal_events_replayed += 1;
                    valid_len += n as u64;
                }
            }

            if truncated_tail_bytes > 0 {
                file.set_len(valid_len)?;
                file.sync_all()?;
            }
            drop(file);

            // Kiểm tra đủ tồn kho cho mọi đơn giữ hàng trước khi trừ (bảo đảm tính nguyên tử khi lỗi).
            let mut required: HashMap<u32, u32> = HashMap::new();
            for order in orders.values().filter(|o| o.status.holds_stock()) {
                let total = required.entry(order.item_id).or_insert(0);
                *total = total.checked_add(order.quantity).ok_or_else(|| {
                    io::Error::new(io::ErrorKind::InvalidData, "tràn tổng tồn kho phục hồi")
                })?;
            }
            for (&item_id, &qty) in &required {
                if inventory.get_available_stock(item_id) < qty {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "tồn kho khởi tạo không đủ để phục hồi đơn hàng từ WAL",
                    ));
                }
            }
            for (&item_id, &qty) in &required {
                inventory.reserve(item_id, qty).map_err(|_| {
                    io::Error::new(
                        io::ErrorKind::InvalidData,
                        "không thể giữ tồn kho khi phục hồi",
                    )
                })?;
            }

            let recovered_orders = orders.len();
            Ok(RecoveredWalState {
                orders,
                keys,
                report: RecoveryReport {
                    recovered_orders,
                    wal_events_replayed,
                    truncated_tail_bytes,
                },
            })
        }

        fn append_wal_locked(&self, order: &OrderEntity) -> io::Result<()> {
            let mut wal_guard = self.wal_file.lock().unwrap();
            let file = wal_guard.as_mut().ok_or_else(|| {
                io::Error::new(io::ErrorKind::BrokenPipe, "tay cầm tệp WAL đã đóng")
            })?;
            file.write_all(encode_wal_line(order).as_bytes())?;
            file.sync_data()?;
            self.wal_appends.fetch_add(1, Ordering::Relaxed);
            Ok(())
        }

        /// Tiếp nhận và xử lý đơn hàng mới kèm chống trùng lặp, tạm giữ kho, thanh toán không khóa và ghi WAL.
        pub fn submit_order(&self, req: OrderRequest) -> Result<OrderEntity, OrderError> {
            req.validate()?;

            // 1. Giành quyền xử lý khóa lũy đẳng trong vùng khóa cực ngắn.
            enum KeyClaim {
                Existing(u64),
                Acquired,
            }
            let claim = {
                let mut keys = self.idempotency_keys.lock().unwrap();
                match keys.get(&req.idempotency_key).copied() {
                    Some(IdempotencyState::Completed(existing_id)) => {
                        KeyClaim::Existing(existing_id)
                    }
                    Some(IdempotencyState::InProgress) => {
                        return Err(OrderError::IdempotencyInProgress);
                    }
                    None => {
                        keys.insert(req.idempotency_key.clone(), IdempotencyState::InProgress);
                        KeyClaim::Acquired
                    }
                }
            };

            if let KeyClaim::Existing(existing_id) = claim {
                let existing = self
                    .orders
                    .lock()
                    .unwrap()
                    .get(&existing_id)
                    .cloned()
                    .ok_or(OrderError::OrderNotFound(existing_id))?;
                if req.matches_order(&existing) {
                    self.idempotent_hits.fetch_add(1, Ordering::Relaxed);
                    return Ok(existing);
                }
                self.idempotent_conflicts.fetch_add(1, Ordering::Relaxed);
                return Err(OrderError::IdempotencyMismatch {
                    key: req.idempotency_key,
                    existing_order_id: existing_id,
                });
            }

            // Guard RAII bảo đảm xóa khóa `InProgress` nếu có lỗi hoặc panic trước khi hoàn tất.
            let idemp_guard =
                InProgressGuard::new(&self.idempotency_keys, req.idempotency_key.clone());

            // 2. Kiểm tra nhanh mã đơn trùng trước khi trừ kho.
            if self.orders.lock().unwrap().contains_key(&req.order_id) {
                return Err(OrderError::OrderAlreadyExists(req.order_id));
            }

            // 3. Tạm giữ kho bằng bảo vệ RAII tự động hoàn kho nếu bước sau thất bại.
            let stock_guard =
                StockReservationGuard::reserve(&self.inventory, req.item_id, req.quantity)?;

            // 4. Gọi cổng thanh toán bên ngoài khi KHÔNG giữ bất kỳ Mutex nào của động cơ.
            let payment_tx_id = self
                .payment_gateway
                .charge(req.order_id, req.customer_id, req.amount_cents)
                .map_err(OrderError::PaymentDeclined)?;

            // 5. Xác nhận bền vững theo thứ tự khóa `orders -> wal_file`, ghi đĩa trước RAM.
            let order = OrderEntity {
                order_id: req.order_id,
                customer_id: req.customer_id,
                item_id: req.item_id,
                quantity: req.quantity,
                amount_cents: req.amount_cents,
                payment_tx_id,
                status: OrderStatus::Paid,
                idempotency_key: req.idempotency_key,
            };

            {
                let mut orders_guard = self.orders.lock().unwrap();
                if orders_guard.contains_key(&order.order_id) {
                    // Cạnh tranh hiếm gặp khi hai khóa khác nhau cùng nộp một `order_id`:
                    // hoàn tiền ngoài khóa sau khi thả `orders_guard` và tự hoàn kho qua `stock_guard`.
                    drop(orders_guard);
                    let _ = self.payment_gateway.refund(
                        order.order_id,
                        payment_tx_id,
                        order.amount_cents,
                    );
                    return Err(OrderError::OrderAlreadyExists(order.order_id));
                }

                if self.append_wal_locked(&order).is_err() {
                    drop(orders_guard);
                    let _ = self.payment_gateway.refund(
                        order.order_id,
                        payment_tx_id,
                        order.amount_cents,
                    );
                    return Err(OrderError::Persistence(
                        "không thể ghi và fsync dòng PAID xuống WAL",
                    ));
                }

                orders_guard.insert(order.order_id, order.clone());
                stock_guard.commit();
            }

            idemp_guard.commit(order.order_id);
            Ok(order)
        }

        /// Chuyển trạng thái đơn hàng từ `Paid` sang `Fulfilled` và ghi bền vững xuống WAL.
        pub fn fulfill_order(&self, order_id: u64) -> Result<OrderEntity, OrderError> {
            let mut orders_guard = self.orders.lock().unwrap();
            let order = orders_guard
                .get_mut(&order_id)
                .ok_or(OrderError::OrderNotFound(order_id))?;

            if !order.status.can_transition_to(OrderStatus::Fulfilled) {
                return Err(OrderError::InvalidTransition {
                    order_id,
                    from: order.status,
                    to: OrderStatus::Fulfilled,
                });
            }

            let mut updated = order.clone();
            updated.status = OrderStatus::Fulfilled;
            self.append_wal_locked(&updated).map_err(|_| {
                OrderError::Persistence("không thể ghi sự kiện FULFILLED xuống WAL")
            })?;
            *order = updated.clone();
            Ok(updated)
        }

        /// Hủy đơn hàng (giao dịch bù trừ Saga): ghi `CANCELLED` xuống WAL, hoàn trả kho
        /// và hoàn tiền qua `PaymentGateway` (đưa vào outbox nếu hoàn tiền lỗi tạm thời).
        pub fn cancel_order(&self, order_id: u64) -> Result<OrderEntity, OrderError> {
            let (cancelled, was_holding_stock, refund_task) = {
                let mut orders_guard = self.orders.lock().unwrap();
                let order = orders_guard
                    .get_mut(&order_id)
                    .ok_or(OrderError::OrderNotFound(order_id))?;

                if !order.status.can_transition_to(OrderStatus::Cancelled) {
                    return Err(OrderError::InvalidTransition {
                        order_id,
                        from: order.status,
                        to: OrderStatus::Cancelled,
                    });
                }

                let was_holding_stock = order.status.holds_stock();
                let mut updated = order.clone();
                updated.status = OrderStatus::Cancelled;
                self.append_wal_locked(&updated).map_err(|_| {
                    OrderError::Persistence("không thể ghi sự kiện CANCELLED xuống WAL")
                })?;
                *order = updated.clone();

                let task = (updated.payment_tx_id != 0).then_some(RefundTask {
                    order_id: updated.order_id,
                    payment_tx_id: updated.payment_tx_id,
                    amount_cents: updated.amount_cents,
                });
                (updated, was_holding_stock, task)
            };

            if was_holding_stock {
                self.inventory
                    .release(cancelled.item_id, cancelled.quantity);
            }

            if let Some(task) = refund_task {
                let refund_failed = self
                    .payment_gateway
                    .refund(task.order_id, task.payment_tx_id, task.amount_cents)
                    .is_err();
                if refund_failed {
                    self.pending_refunds.lock().unwrap().push(task);
                }
            }

            Ok(cancelled)
        }

        /// Thử hoàn tiền lại các yêu cầu bù trừ trong hộp thư chờ `pending_refunds`.
        pub fn retry_pending_refunds(&self) -> usize {
            let queued = {
                let mut guard = self.pending_refunds.lock().unwrap();
                std::mem::take(&mut *guard)
            };
            let mut succeeded = 0usize;
            let mut still_pending = Vec::new();
            for task in queued {
                if self
                    .payment_gateway
                    .refund(task.order_id, task.payment_tx_id, task.amount_cents)
                    .is_ok()
                {
                    succeeded += 1;
                } else {
                    still_pending.push(task);
                }
            }
            if !still_pending.is_empty() {
                self.pending_refunds.lock().unwrap().extend(still_pending);
            }
            succeeded
        }

        /// Nén gộp WAL nguyên tử: chỉ giữ trạng thái mới nhất của từng đơn hàng theo thứ tự `order_id`.
        pub fn compact_wal(&self) -> io::Result<CompactionReport> {
            let orders_guard = self.orders.lock().unwrap();
            let mut wal_guard = self.wal_file.lock().unwrap();

            let before_bytes = fs::metadata(&self.wal_path).map(|m| m.len()).unwrap_or(0);
            let before_records = count_wal_lines(&self.wal_path).unwrap_or(orders_guard.len());

            let tmp_path = sibling_compact_path(&self.wal_path);
            let _ = fs::remove_file(&tmp_path);

            let mut ids: Vec<u64> = orders_guard.keys().copied().collect();
            ids.sort_unstable();
            let after_records = ids.len();

            {
                let tmp_file = OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&tmp_path)?;
                let mut writer = BufWriter::new(tmp_file);
                for id in &ids {
                    writer.write_all(encode_wal_line(&orders_guard[id]).as_bytes())?;
                }
                writer.flush()?;
                let inner = writer.into_inner().map_err(|e| e.into_error())?;
                inner.sync_all()?;
            }

            // Đóng handle tệp cũ trước khi đổi tên để hoạt động đồng nhất trên cả Windows và Unix.
            let _ = wal_guard.take();
            if let Err(err) = fs::rename(&tmp_path, &self.wal_path) {
                let _ = fs::remove_file(&tmp_path);
                if let Ok(reopened) = OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&self.wal_path)
                {
                    *wal_guard = Some(reopened);
                }
                return Err(err);
            }
            sync_parent_dir(&self.wal_path)?;

            let reopened = OpenOptions::new()
                .create(true)
                .append(true)
                .open(&self.wal_path)?;
            let after_bytes = reopened.metadata()?.len();
            *wal_guard = Some(reopened);

            Ok(CompactionReport {
                before_records,
                after_records,
                before_bytes,
                after_bytes,
            })
        }

        /// Tra cứu bản sao một đơn hàng theo `order_id`.
        pub fn get_order(&self, order_id: u64) -> Option<OrderEntity> {
            self.orders.lock().unwrap().get(&order_id).cloned()
        }

        /// Tổng số đơn hàng hiện có trong bộ nhớ.
        pub fn total_orders(&self) -> usize {
            self.orders.lock().unwrap().len()
        }

        /// Trả về báo cáo quá trình phục hồi WAL lúc khởi động.
        pub fn recovery_report(&self) -> &RecoveryReport {
            &self.recovery_report
        }

        /// Chụp bảng chỉ số vận hành hiện tại của động cơ.
        pub fn metrics(&self) -> EngineMetrics {
            let orders = self.orders.lock().unwrap();
            let mut paid_orders = 0;
            let mut fulfilled_orders = 0;
            let mut cancelled_orders = 0;
            for order in orders.values() {
                match order.status {
                    OrderStatus::Paid => paid_orders += 1,
                    OrderStatus::Fulfilled => fulfilled_orders += 1,
                    OrderStatus::Cancelled => cancelled_orders += 1,
                    OrderStatus::Pending | OrderStatus::Validated => {}
                }
            }
            let pending_refunds = self.pending_refunds.lock().unwrap().len();
            EngineMetrics {
                total_orders: orders.len(),
                paid_orders,
                fulfilled_orders,
                cancelled_orders,
                idempotent_hits: self.idempotent_hits.load(Ordering::Relaxed),
                idempotent_conflicts: self.idempotent_conflicts.load(Ordering::Relaxed),
                wal_appends: self.wal_appends.load(Ordering::Relaxed),
                pending_refunds,
            }
        }
    }

    fn count_wal_lines(path: &Path) -> io::Result<usize> {
        let reader = BufReader::new(File::open(path)?);
        Ok(reader.lines().count())
    }
}

pub mod pipeline {
    use std::sync::Arc;
    use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
    use std::thread::{self, JoinHandle};

    use crate::engine::DistributedOrderEngine;
    use crate::error::OrderError;
    use crate::model::{OrderEntity, OrderRequest};

    /// Đầu nhận phản hồi dùng một lần từ cổng Actor xử lý đơn hàng.
    #[derive(Debug)]
    pub struct OrderReply<T> {
        rx: Receiver<Result<T, OrderError>>,
    }

    impl<T> OrderReply<T> {
        /// Chờ nhận kết quả duy nhất từ luồng Actor điều phối.
        pub fn recv(self) -> Result<T, OrderError> {
            self.rx.recv().map_err(|_| OrderError::EngineClosed)?
        }
    }

    enum GatewayCommand {
        Submit {
            req: OrderRequest,
            reply: SyncSender<Result<OrderEntity, OrderError>>,
        },
        Fulfill {
            order_id: u64,
            reply: SyncSender<Result<OrderEntity, OrderError>>,
        },
        Cancel {
            order_id: u64,
            reply: SyncSender<Result<OrderEntity, OrderError>>,
        },
    }

    /// Cổng tiếp nhận đơn hàng theo mô hình Actor với hàng đợi giới hạn tạo áp lực ngược (`sync_channel`).
    pub struct OrderGateway {
        tx: Option<SyncSender<GatewayCommand>>,
        worker: Option<JoinHandle<()>>,
    }

    impl OrderGateway {
        /// Khởi tạo cổng Actor bao bọc [`DistributedOrderEngine`] với sức chứa hộp thư `mailbox_capacity`.
        pub fn spawn(
            engine: Arc<DistributedOrderEngine>,
            mailbox_capacity: usize,
        ) -> Result<Self, OrderError> {
            if mailbox_capacity == 0 {
                return Err(OrderError::InvalidInput("mailbox_capacity phải >= 1"));
            }
            let (tx, rx) = mpsc::sync_channel::<GatewayCommand>(mailbox_capacity);
            let worker = thread::spawn(move || {
                while let Ok(cmd) = rx.recv() {
                    match cmd {
                        GatewayCommand::Submit { req, reply } => {
                            let _ = reply.send(engine.submit_order(req));
                        }
                        GatewayCommand::Fulfill { order_id, reply } => {
                            let _ = reply.send(engine.fulfill_order(order_id));
                        }
                        GatewayCommand::Cancel { order_id, reply } => {
                            let _ = reply.send(engine.cancel_order(order_id));
                        }
                    }
                }
            });
            Ok(Self {
                tx: Some(tx),
                worker: Some(worker),
            })
        }

        /// Đẩy không chặn một yêu cầu vào hộp thư Actor; trả [`OrderError::MailboxFull`] nếu đầy.
        pub fn try_submit(&self, req: OrderRequest) -> Result<OrderReply<OrderEntity>, OrderError> {
            let tx = self.tx.as_ref().ok_or(OrderError::EngineClosed)?;
            let (reply_tx, reply_rx) = mpsc::sync_channel(1);
            tx.try_send(GatewayCommand::Submit {
                req,
                reply: reply_tx,
            })
            .map_err(|err| match err {
                TrySendError::Full(_) => OrderError::MailboxFull,
                TrySendError::Disconnected(_) => OrderError::EngineClosed,
            })?;
            Ok(OrderReply { rx: reply_rx })
        }

        /// Nộp đơn hàng qua cổng Actor và chờ kết quả (chịu áp lực ngược khi hộp thư đầy).
        pub fn submit(&self, req: OrderRequest) -> Result<OrderEntity, OrderError> {
            let tx = self.tx.as_ref().ok_or(OrderError::EngineClosed)?;
            let (reply_tx, reply_rx) = mpsc::sync_channel(1);
            tx.send(GatewayCommand::Submit {
                req,
                reply: reply_tx,
            })
            .map_err(|_| OrderError::EngineClosed)?;
            reply_rx.recv().map_err(|_| OrderError::EngineClosed)?
        }

        /// Gửi lệnh xuất kho đơn hàng qua cổng Actor.
        pub fn fulfill(&self, order_id: u64) -> Result<OrderEntity, OrderError> {
            let tx = self.tx.as_ref().ok_or(OrderError::EngineClosed)?;
            let (reply_tx, reply_rx) = mpsc::sync_channel(1);
            tx.send(GatewayCommand::Fulfill {
                order_id,
                reply: reply_tx,
            })
            .map_err(|_| OrderError::EngineClosed)?;
            reply_rx.recv().map_err(|_| OrderError::EngineClosed)?
        }

        /// Gửi lệnh hủy đơn (giao dịch bù trừ) qua cổng Actor.
        pub fn cancel(&self, order_id: u64) -> Result<OrderEntity, OrderError> {
            let tx = self.tx.as_ref().ok_or(OrderError::EngineClosed)?;
            let (reply_tx, reply_rx) = mpsc::sync_channel(1);
            tx.send(GatewayCommand::Cancel {
                order_id,
                reply: reply_tx,
            })
            .map_err(|_| OrderError::EngineClosed)?;
            reply_rx.recv().map_err(|_| OrderError::EngineClosed)?
        }

        /// Đóng kênh nhận mới và chờ Actor xả sạch toàn bộ lệnh đang chờ trong hộp thư.
        pub fn shutdown(mut self) -> Result<(), OrderError> {
            self.shutdown_inner()
        }

        fn shutdown_inner(&mut self) -> Result<(), OrderError> {
            drop(self.tx.take());
            if let Some(handle) = self.worker.take() {
                handle.join().map_err(|_| OrderError::EngineClosed)?;
            }
            Ok(())
        }
    }

    impl Drop for OrderGateway {
        fn drop(&mut self) {
            let _ = self.shutdown_inner();
        }
    }
}

pub use engine::DistributedOrderEngine;
pub use error::OrderError;
pub use inventory::InventoryManager;
pub use model::{
    CompactionReport, EngineMetrics, MAX_IDEMPOTENCY_KEY_LEN, MAX_ORDER_QUANTITY,
    MAX_WAL_LINE_BYTES, OrderEntity, OrderRequest, OrderStatus, RecoveryReport,
    validate_idempotency_key,
};
pub use payment::{MockPaymentGateway, PaymentGateway};
pub use pipeline::{OrderGateway, OrderReply};
pub use wal::{
    WalCleanupGuard, crc32_ieee, decode_wal_line, encode_wal_line, unique_temp_wal_path,
};

use std::io;
use std::sync::Arc;

fn main() -> io::Result<()> {
    println!("=========================================================================");
    println!("   ĐẠI DỰ ÁN TỐT NGHIỆP: ĐỘNG CƠ XỬ LÝ ĐƠN HÀNG PHÂN TÁN RUST 2024       ");
    println!("=========================================================================");

    let wal_guard = WalCleanupGuard::new(unique_temp_wal_path("demo"));

    // -------------------------------------------------------------------------
    // GIAI ĐOẠN 1: CỔNG ACTOR BACKPRESSURE, LŨY ĐẲNG, BÙ TRỪ SAGA & NÉN WAL
    // -------------------------------------------------------------------------
    println!("\n[1] Khởi tạo động cơ, kho hàng và cổng Actor có giới hạn:");
    {
        let inventory = Arc::new(InventoryManager::new());
        let payment = Arc::new(MockPaymentGateway::new());
        let engine = Arc::new(DistributedOrderEngine::open(
            wal_guard.path(),
            Arc::clone(&inventory),
            Arc::clone(&payment) as Arc<dyn payment::PaymentGateway>,
        )?);
        let gateway = OrderGateway::spawn(Arc::clone(&engine), 16).unwrap();

        println!(
            "    - Tồn kho ban đầu #101: {} chiếc, #102: {} chiếc",
            inventory.get_available_stock(101),
            inventory.get_available_stock(102)
        );

        // 1. Nộp đơn #1001 qua cổng Actor
        let req1 = OrderRequest::new("CLIENT_REQ_UUID_001", 1001, 888, 101, 2, 1_500_000);
        let order1 = gateway.submit(req1.clone()).unwrap();
        assert_eq!(order1.status, OrderStatus::Paid);
        assert_eq!(inventory.get_available_stock(101), 8);
        println!(
            "    - Đơn #1001 (qty=2, tx=#{}) đã thanh toán thành công!",
            order1.payment_tx_id
        );

        // 2. Gửi lại chính xác cùng khóa lũy đẳng: trả về đơn cũ, không trừ kho/tiền lần hai
        let dup = gateway.submit(req1).unwrap();
        assert_eq!(dup, order1);
        assert_eq!(inventory.get_available_stock(101), 8);
        assert_eq!(payment.charges_count(), 1);
        println!("    - Idempotency chặn trùng lặp: vẫn chỉ thu tiền đúng 1 lần!");

        // 3. Thử tái dùng cùng khóa với số tiền khác -> IdempotencyMismatch
        let tampered = OrderRequest::new("CLIENT_REQ_UUID_001", 1001, 888, 101, 2, 999);
        assert!(gateway.submit(tampered).is_err());

        // 4. Xuất kho đơn #1001 và đặt đơn #1002 rồi hủy để minh họa giao dịch bù trừ Saga
        let fulfilled = gateway.fulfill(1001).unwrap();
        assert_eq!(fulfilled.status, OrderStatus::Fulfilled);

        let req2 = OrderRequest::new("CLIENT_REQ_UUID_002", 1002, 999, 101, 1, 750_000);
        gateway.submit(req2).unwrap();
        assert_eq!(inventory.get_available_stock(101), 7);

        let cancelled = gateway.cancel(1002).unwrap();
        assert_eq!(cancelled.status, OrderStatus::Cancelled);
        assert_eq!(inventory.get_available_stock(101), 8);
        assert_eq!(payment.refunds_count(), 1);
        println!("    - Đơn #1002 hủy thành công: hoàn kho +1 và hoàn tiền qua cổng thanh toán!");

        // 5. Đặt thêm đơn #1003 rồi chạy nén gộp WAL nguyên tử
        let req3 = OrderRequest::new("CLIENT_REQ_UUID_003", 1003, 777, 102, 1, 900_000);
        gateway.submit(req3).unwrap();
        let compact = engine.compact_wal().unwrap();
        println!(
            "    - Nén WAL nguyên tử: {} -> {} bản ghi ({} -> {} byte)",
            compact.before_records,
            compact.after_records,
            compact.before_bytes,
            compact.after_bytes
        );

        gateway.shutdown().unwrap();
    }

    // -------------------------------------------------------------------------
    // GIAI ĐOẠN 2: PHỤC HỒI SAU SỰ CỐ SẬP MÁY CHỦ (CRASH RECOVERY)
    // -------------------------------------------------------------------------
    println!("\n[2] Giả lập mất điện và khởi động lại hoàn toàn từ tệp WAL:");
    {
        let inventory = Arc::new(InventoryManager::new());
        let payment = Arc::new(MockPaymentGateway::new());
        let recovered =
            DistributedOrderEngine::open(wal_guard.path(), Arc::clone(&inventory), payment)?;
        let report = recovered.recovery_report().clone();
        println!(
            "    - Phục hồi {} đơn từ {} sự kiện WAL (cắt {} byte đuôi rách)",
            report.recovered_orders, report.wal_events_replayed, report.truncated_tail_bytes
        );

        assert_eq!(recovered.total_orders(), 3);
        assert_eq!(
            recovered.get_order(1001).unwrap().status,
            OrderStatus::Fulfilled
        );
        assert_eq!(
            recovered.get_order(1002).unwrap().status,
            OrderStatus::Cancelled
        );
        assert_eq!(recovered.get_order(1003).unwrap().status, OrderStatus::Paid);
        assert_eq!(inventory.get_available_stock(101), 8);
        assert_eq!(inventory.get_available_stock(102), 1);

        // Khóa cũ vẫn tiếp tục bảo vệ sau khi khởi động lại
        let replay = recovered
            .submit_order(OrderRequest::new(
                "CLIENT_REQ_UUID_001",
                1001,
                888,
                101,
                2,
                1_500_000,
            ))
            .unwrap();
        assert_eq!(replay.status, OrderStatus::Fulfilled);
        assert_eq!(recovered.metrics().idempotent_hits, 1);
        println!("    => Toàn bộ đơn hàng, tồn kho và khóa lũy đẳng sống sót nguyên vẹn!");
    }

    println!("\n=========================================================================");
    println!("   CHÚC MỪNG BẠN ĐÃ HOÀN THÀNH ĐẠI DỰ ÁN CHỦ ĐỀ HỆ THỐNG PHÂN TÁN!      ");
    println!("=========================================================================");
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::fs::{self, OpenOptions};
    use std::io;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex, mpsc};
    use std::thread;

    use crate::engine::DistributedOrderEngine;
    use crate::error::OrderError;
    use crate::inventory::InventoryManager;
    use crate::model::{MAX_ORDER_QUANTITY, OrderEntity, OrderRequest, OrderStatus};
    use crate::payment::{MockPaymentGateway, PaymentGateway};
    use crate::pipeline::OrderGateway;
    use crate::wal::{
        WalCleanupGuard, crc32_ieee, decode_wal_line, encode_wal_line, unique_temp_wal_path,
    };

    struct GatePaymentGateway {
        entered_tx: Mutex<Option<mpsc::Sender<()>>>,
        release_rx: Mutex<mpsc::Receiver<()>>,
        fail_charge: AtomicBool,
    }

    impl GatePaymentGateway {
        fn new() -> (Arc<Self>, mpsc::Receiver<()>, mpsc::Sender<()>) {
            let (entered_tx, entered_rx) = mpsc::channel();
            let (release_tx, release_rx) = mpsc::channel();
            let gw = Arc::new(Self {
                entered_tx: Mutex::new(Some(entered_tx)),
                release_rx: Mutex::new(release_rx),
                fail_charge: AtomicBool::new(false),
            });
            (gw, entered_rx, release_tx)
        }
    }

    impl PaymentGateway for GatePaymentGateway {
        fn charge(
            &self,
            order_id: u64,
            _customer_id: u64,
            _amount_cents: u64,
        ) -> Result<u64, &'static str> {
            if let Some(tx) = self.entered_tx.lock().unwrap().take() {
                let _ = tx.send(());
            }
            let _ = self.release_rx.lock().unwrap().recv();
            if self.fail_charge.load(Ordering::SeqCst) {
                return Err("giả lập từ chối");
            }
            Ok(order_id * 10)
        }

        fn refund(
            &self,
            _order_id: u64,
            _payment_tx_id: u64,
            _amount_cents: u64,
        ) -> Result<(), &'static str> {
            Ok(())
        }
    }

    struct PanickingPaymentGateway;

    impl PaymentGateway for PanickingPaymentGateway {
        fn charge(
            &self,
            _order_id: u64,
            _customer_id: u64,
            _amount_cents: u64,
        ) -> Result<u64, &'static str> {
            panic!("sập đột ngột tại cổng thanh toán");
        }

        fn refund(
            &self,
            _order_id: u64,
            _payment_tx_id: u64,
            _amount_cents: u64,
        ) -> Result<(), &'static str> {
            Ok(())
        }
    }

    fn open_demo_engine(
        tag: &str,
        items: &[(u32, u32)],
    ) -> (
        WalCleanupGuard,
        DistributedOrderEngine,
        Arc<InventoryManager>,
        Arc<MockPaymentGateway>,
    ) {
        let guard = WalCleanupGuard::new(unique_temp_wal_path(tag));
        let inv = Arc::new(InventoryManager::with_stock(items));
        let pay = Arc::new(MockPaymentGateway::new());
        let engine = DistributedOrderEngine::open(
            guard.path(),
            Arc::clone(&inv),
            Arc::clone(&pay) as Arc<dyn PaymentGateway>,
        )
        .unwrap();
        (guard, engine, inv, pay)
    }

    #[test]
    fn test_01_crc32_matches_ieee_standard_vector() {
        assert_eq!(crc32_ieee(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32_ieee(b""), 0x0000_0000);
    }

    #[test]
    fn test_02_wal_record_roundtrip_and_checksum_tamper_detection() {
        let entity = OrderEntity {
            order_id: 501,
            customer_id: 42,
            item_id: 101,
            quantity: 3,
            amount_cents: 299_000,
            payment_tx_id: 77,
            status: OrderStatus::Paid,
            idempotency_key: "REQ-501".to_string(),
        };
        let encoded = encode_wal_line(&entity);
        let decoded = decode_wal_line(encoded.trim_end_matches('\n')).unwrap();
        assert_eq!(decoded, entity);

        // Đảo 1 ký tự trong bản ghi -> phải bắt sai CRC32
        let tampered = flip_first_byte(encoded.trim_end_matches('\n'));
        let err = decode_wal_line(&tampered).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
    }

    fn flip_first_byte(s: &str) -> String {
        let mut v = s.as_bytes().to_vec();
        v[0] = if v[0] == b'5' { b'6' } else { b'5' };
        String::from_utf8(v).unwrap()
    }

    #[test]
    fn test_03_rejects_invalid_inputs_and_wal_injection_keys() {
        let (_g, engine, _, _) = open_demo_engine("t03", &[(101, 5)]);
        let bad_cases = [
            OrderRequest::new("K", 0, 1, 101, 1, 100),
            OrderRequest::new("K", 1, 0, 101, 1, 100),
            OrderRequest::new("K", 1, 1, 0, 1, 100),
            OrderRequest::new("K", 1, 1, 101, 0, 100),
            OrderRequest::new("K", 1, 1, 101, MAX_ORDER_QUANTITY + 1, 100),
            OrderRequest::new("K", 1, 1, 101, 1, 0),
            OrderRequest::new("", 1, 1, 101, 1, 100),
            OrderRequest::new("A".repeat(65), 1, 1, 101, 1, 100),
            OrderRequest::new("A|B", 1, 1, 101, 1, 100),
            OrderRequest::new("A\n2|1|101|1|1|1|PAID|X|00000000", 1, 1, 101, 1, 100),
            OrderRequest::new("A\0B", 1, 1, 101, 1, 100),
        ];
        for req in bad_cases {
            assert!(matches!(
                engine.submit_order(req),
                Err(OrderError::InvalidInput(_))
            ));
        }
        assert_eq!(engine.total_orders(), 0);
    }

    #[test]
    fn test_04_submit_order_happy_path_updates_inventory_wal_and_metrics() {
        let (guard, engine, inv, pay) = open_demo_engine("t04", &[(101, 5)]);
        let order = engine
            .submit_order(OrderRequest::new("K-OK", 10, 20, 101, 2, 50_000))
            .unwrap();
        assert_eq!(order.status, OrderStatus::Paid);
        assert_eq!(order.payment_tx_id, 1);
        assert_eq!(inv.get_available_stock(101), 3);
        assert_eq!(pay.charges_count(), 1);
        let m = engine.metrics();
        assert_eq!(m.total_orders, 1);
        assert_eq!(m.paid_orders, 1);
        assert_eq!(m.wal_appends, 1);
        assert!(!fs::read_to_string(guard.path()).unwrap().is_empty());
    }

    #[test]
    fn test_05_idempotent_retry_returns_existing_order_without_double_charge() {
        let (_g, engine, inv, pay) = open_demo_engine("t05", &[(101, 5)]);
        let req = OrderRequest::new("UUID-1", 10, 20, 101, 1, 100);
        let first = engine.submit_order(req.clone()).unwrap();
        let second = engine.submit_order(req).unwrap();
        assert_eq!(first, second);
        assert_eq!(inv.get_available_stock(101), 4);
        assert_eq!(pay.charges_count(), 1);
        assert_eq!(engine.metrics().idempotent_hits, 1);
    }

    #[test]
    fn test_06_idempotency_mismatch_rejects_conflicting_payload() {
        let (_g, engine, inv, pay) = open_demo_engine("t06", &[(101, 5)]);
        engine
            .submit_order(OrderRequest::new("SAME-KEY", 10, 20, 101, 1, 100))
            .unwrap();

        let err = engine
            .submit_order(OrderRequest::new("SAME-KEY", 10, 20, 101, 1, 999))
            .unwrap_err();
        assert_eq!(
            err,
            OrderError::IdempotencyMismatch {
                key: "SAME-KEY".to_string(),
                existing_order_id: 10
            }
        );
        assert_eq!(inv.get_available_stock(101), 4);
        assert_eq!(pay.charges_count(), 1);
        assert_eq!(engine.metrics().idempotent_conflicts, 1);
    }

    #[test]
    fn test_07_out_of_stock_releases_idempotency_key_for_later_retry() {
        let (_g, engine, inv, pay) = open_demo_engine("t07", &[(5, 0)]);
        let req = OrderRequest::new("RETRY-K", 1, 1, 5, 1, 100);

        assert!(matches!(
            engine.submit_order(req.clone()),
            Err(OrderError::OutOfStock {
                item_id: 5,
                requested: 1,
                available: 0
            })
        ));
        assert!(matches!(
            engine.submit_order(req.clone()),
            Err(OrderError::OutOfStock { .. })
        ));

        inv.release(5, 1);
        let order = engine.submit_order(req).unwrap();
        assert_eq!(order.status, OrderStatus::Paid);
        assert_eq!(inv.get_available_stock(5), 0);
        assert_eq!(pay.charges_count(), 1);
    }

    #[test]
    fn test_08_payment_declined_rolls_back_inventory_and_allows_retry() {
        let (_g, engine, inv, pay) = open_demo_engine("t08", &[(101, 3)]);
        pay.set_fail_charges(true);

        let req = OrderRequest::new("PAY-RETRY", 77, 1, 101, 2, 200);
        assert_eq!(
            engine.submit_order(req.clone()).unwrap_err(),
            OrderError::PaymentDeclined("ngân hàng phát hành thẻ từ chối giao dịch")
        );
        // Kho không bị giữ lại sau khi cổng thanh toán từ chối
        assert_eq!(inv.get_available_stock(101), 3);
        assert_eq!(engine.total_orders(), 0);

        pay.set_fail_charges(false);
        let ok = engine.submit_order(req).unwrap();
        assert_eq!(ok.status, OrderStatus::Paid);
        assert_eq!(inv.get_available_stock(101), 1);
    }

    #[test]
    fn test_09_duplicate_order_id_with_new_key_rolls_back_stock() {
        let (_g, engine, inv, pay) = open_demo_engine("t09", &[(101, 4)]);
        engine
            .submit_order(OrderRequest::new("K1", 500, 1, 101, 1, 100))
            .unwrap();
        let err = engine
            .submit_order(OrderRequest::new("K2", 500, 1, 101, 2, 200))
            .unwrap_err();
        assert_eq!(err, OrderError::OrderAlreadyExists(500));
        assert_eq!(inv.get_available_stock(101), 3);
        assert_eq!(pay.charges_count(), 1);
    }

    #[test]
    fn test_10_fsm_enforces_allowed_transitions_only() {
        let (_g, engine, _, _) = open_demo_engine("t10", &[(101, 5)]);
        engine
            .submit_order(OrderRequest::new("K1", 1, 1, 101, 1, 100))
            .unwrap();
        let f1 = engine.fulfill_order(1).unwrap();
        assert_eq!(f1.status, OrderStatus::Fulfilled);

        // Fulfilled là trạng thái kết thúc: không fulfill lại và không hủy được
        assert_eq!(
            engine.fulfill_order(1).unwrap_err(),
            OrderError::InvalidTransition {
                order_id: 1,
                from: OrderStatus::Fulfilled,
                to: OrderStatus::Fulfilled
            }
        );
        assert_eq!(
            engine.cancel_order(1).unwrap_err(),
            OrderError::InvalidTransition {
                order_id: 1,
                from: OrderStatus::Fulfilled,
                to: OrderStatus::Cancelled
            }
        );
        assert_eq!(
            engine.fulfill_order(999).unwrap_err(),
            OrderError::OrderNotFound(999)
        );
    }

    #[test]
    fn test_11_cancel_paid_order_logs_wal_restores_stock_and_refunds() {
        let guard = WalCleanupGuard::new(unique_temp_wal_path("t11"));
        {
            let inv = Arc::new(InventoryManager::with_stock(&[(7, 2)]));
            let pay = Arc::new(MockPaymentGateway::new());
            let engine = DistributedOrderEngine::open(
                guard.path(),
                Arc::clone(&inv),
                Arc::clone(&pay) as Arc<dyn PaymentGateway>,
            )
            .unwrap();
            engine
                .submit_order(OrderRequest::new("K", 100, 1, 7, 2, 500))
                .unwrap();
            assert_eq!(inv.get_available_stock(7), 0);

            let cancelled = engine.cancel_order(100).unwrap();
            assert_eq!(cancelled.status, OrderStatus::Cancelled);
            assert_eq!(inv.get_available_stock(7), 2);
            assert_eq!(pay.refunds_count(), 1);
            assert!(engine.cancel_order(100).is_err());
        }

        let inv = Arc::new(InventoryManager::with_stock(&[(7, 2)]));
        let engine = DistributedOrderEngine::open(
            guard.path(),
            Arc::clone(&inv),
            Arc::new(MockPaymentGateway::new()),
        )
        .unwrap();
        assert_eq!(
            engine.get_order(100).unwrap().status,
            OrderStatus::Cancelled
        );
        assert_eq!(inv.get_available_stock(7), 2);
    }

    #[test]
    fn test_12_cancel_handles_transient_refund_error_via_pending_outbox() {
        let (_g, engine, inv, pay) = open_demo_engine("t12", &[(101, 5)]);
        engine
            .submit_order(OrderRequest::new("K", 10, 1, 101, 3, 900))
            .unwrap();
        pay.set_fail_refunds(true);

        let cancelled = engine.cancel_order(10).unwrap();
        assert_eq!(cancelled.status, OrderStatus::Cancelled);
        assert_eq!(inv.get_available_stock(101), 5);
        assert_eq!(pay.refunds_count(), 0);
        assert_eq!(engine.metrics().pending_refunds, 1);

        pay.set_fail_refunds(false);
        assert_eq!(engine.retry_pending_refunds(), 1);
        assert_eq!(pay.refunds_count(), 1);
        assert_eq!(engine.metrics().pending_refunds, 0);
    }

    #[test]
    fn test_13_multi_unit_order_reserves_and_compensates_exact_quantity() {
        let (_g, engine, inv, _) = open_demo_engine("t13", &[(101, 5)]);
        engine
            .submit_order(OrderRequest::new("Q3", 1, 1, 101, 3, 300))
            .unwrap();
        assert_eq!(inv.get_available_stock(101), 2);
        assert!(matches!(
            engine.submit_order(OrderRequest::new("Q4", 2, 1, 101, 4, 400)),
            Err(OrderError::OutOfStock {
                item_id: 101,
                requested: 4,
                available: 2
            })
        ));
        assert_eq!(inv.get_available_stock(101), 2);
        engine.cancel_order(1).unwrap();
        assert_eq!(inv.get_available_stock(101), 5);
    }

    #[test]
    fn test_14_crash_recovery_replays_orders_keys_and_derives_stock() {
        let guard = WalCleanupGuard::new(unique_temp_wal_path("t14"));
        {
            let inv = Arc::new(InventoryManager::with_stock(&[(7, 5)]));
            let engine = DistributedOrderEngine::open(
                guard.path(),
                inv,
                Arc::new(MockPaymentGateway::new()),
            )
            .unwrap();
            engine
                .submit_order(OrderRequest::new("A", 1, 1, 7, 2, 10))
                .unwrap();
            engine
                .submit_order(OrderRequest::new("B", 2, 1, 7, 1, 10))
                .unwrap();
            engine
                .submit_order(OrderRequest::new("C", 3, 1, 7, 2, 10))
                .unwrap();
            engine.fulfill_order(1).unwrap();
            engine.cancel_order(3).unwrap();
        }

        let inv = Arc::new(InventoryManager::with_stock(&[(7, 5)]));
        let engine = DistributedOrderEngine::open(
            guard.path(),
            Arc::clone(&inv),
            Arc::new(MockPaymentGateway::new()),
        )
        .unwrap();
        assert_eq!(engine.recovery_report().recovered_orders, 3);
        assert_eq!(engine.recovery_report().wal_events_replayed, 5);
        assert_eq!(inv.get_available_stock(7), 2); // 5 - (2 đơn #1 + 1 đơn #2) = 2
        assert_eq!(engine.get_order(1).unwrap().status, OrderStatus::Fulfilled);
        assert_eq!(engine.get_order(2).unwrap().status, OrderStatus::Paid);
        assert_eq!(engine.get_order(3).unwrap().status, OrderStatus::Cancelled);

        // Khóa A sống sót qua khởi động lại
        let replay = engine
            .submit_order(OrderRequest::new("A", 1, 1, 7, 2, 10))
            .unwrap();
        assert_eq!(replay.status, OrderStatus::Fulfilled);
        assert_eq!(inv.get_available_stock(7), 2);
    }

    #[test]
    fn test_15_recovery_truncates_torn_tail_and_preserves_subsequent_writes() {
        let guard = WalCleanupGuard::new(unique_temp_wal_path("t15"));
        let line1 = encode_wal_line(&OrderEntity {
            order_id: 1,
            customer_id: 1,
            item_id: 7,
            quantity: 1,
            amount_cents: 10,
            payment_tx_id: 1,
            status: OrderStatus::Paid,
            idempotency_key: "A".to_string(),
        });
        let mut raw = line1.into_bytes();
        // Đuôi rách thiếu `\n` (kể cả chứa byte không phải UTF-8)
        raw.extend_from_slice(&[b'2', b'|', 0xFF, 0xFE]);
        fs::write(guard.path(), raw).unwrap();

        {
            let inv = Arc::new(InventoryManager::with_stock(&[(7, 5)]));
            let engine = DistributedOrderEngine::open(
                guard.path(),
                Arc::clone(&inv),
                Arc::new(MockPaymentGateway::new()),
            )
            .unwrap();
            assert_eq!(engine.recovery_report().truncated_tail_bytes, 4);
            assert_eq!(engine.total_orders(), 1);
            assert_eq!(inv.get_available_stock(7), 4);
            engine
                .submit_order(OrderRequest::new("C", 3, 1, 7, 1, 10))
                .unwrap();
        }

        let inv = Arc::new(InventoryManager::with_stock(&[(7, 5)]));
        let engine = DistributedOrderEngine::open(
            guard.path(),
            Arc::clone(&inv),
            Arc::new(MockPaymentGateway::new()),
        )
        .unwrap();
        assert_eq!(engine.total_orders(), 2);
        assert_eq!(inv.get_available_stock(7), 3);
    }

    #[test]
    fn test_16_recovery_rejects_mid_file_crc_corruption_without_truncating() {
        let guard = WalCleanupGuard::new(unique_temp_wal_path("t16"));
        {
            let inv = Arc::new(InventoryManager::with_stock(&[(7, 5)]));
            let engine = DistributedOrderEngine::open(
                guard.path(),
                inv,
                Arc::new(MockPaymentGateway::new()),
            )
            .unwrap();
            engine
                .submit_order(OrderRequest::new("A", 1, 1, 7, 1, 100))
                .unwrap();
            engine
                .submit_order(OrderRequest::new("B", 2, 1, 7, 1, 100))
                .unwrap();
        }
        let orig_bytes = fs::read(guard.path()).unwrap();
        let mut corrupted = orig_bytes.clone();
        // Phá hỏng 1 byte trên dòng đầu tiên (trước '\n' đầu) -> mid-file bit-rot
        corrupted[0] = if corrupted[0] == b'1' { b'9' } else { b'1' };
        fs::write(guard.path(), &corrupted).unwrap();

        let inv = Arc::new(InventoryManager::with_stock(&[(7, 5)]));
        let err =
            DistributedOrderEngine::open(guard.path(), inv, Arc::new(MockPaymentGateway::new()))
                .err()
                .unwrap();
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
        // Không tự ý cắt xóa tệp để người vận hành cứu hộ dòng #2 phía sau!
        assert_eq!(fs::read(guard.path()).unwrap().len(), orig_bytes.len());
    }

    #[test]
    fn test_17_wal_compaction_keeps_latest_state_and_survives_restart() {
        let guard = WalCleanupGuard::new(unique_temp_wal_path("t17"));
        {
            let engine = DistributedOrderEngine::open(
                guard.path(),
                Arc::new(InventoryManager::new()),
                Arc::new(MockPaymentGateway::new()),
            )
            .unwrap();
            engine
                .submit_order(OrderRequest::new("A", 1, 1, 101, 1, 100))
                .unwrap();
            engine
                .submit_order(OrderRequest::new("B", 2, 1, 101, 2, 200))
                .unwrap();
            engine.fulfill_order(1).unwrap();
            engine.cancel_order(2).unwrap();

            let rep = engine.compact_wal().unwrap();
            assert_eq!(rep.before_records, 4);
            assert_eq!(rep.after_records, 2);
            assert!(rep.after_bytes < rep.before_bytes);

            engine
                .submit_order(OrderRequest::new("C", 3, 1, 101, 1, 100))
                .unwrap();
        }

        let inv = Arc::new(InventoryManager::new());
        let engine = DistributedOrderEngine::open(
            guard.path(),
            Arc::clone(&inv),
            Arc::new(MockPaymentGateway::new()),
        )
        .unwrap();
        assert_eq!(engine.total_orders(), 3);
        assert_eq!(engine.recovery_report().wal_events_replayed, 3);
        assert_eq!(engine.get_order(1).unwrap().status, OrderStatus::Fulfilled);
        assert_eq!(engine.get_order(2).unwrap().status, OrderStatus::Cancelled);
        assert_eq!(engine.get_order(3).unwrap().status, OrderStatus::Paid);
        assert_eq!(inv.get_available_stock(101), 8); // 10 - (1 đơn #1 + 1 đơn #3)
    }

    #[test]
    fn test_18_concurrent_in_progress_key_rejects_race_then_returns_existing() {
        let guard = WalCleanupGuard::new(unique_temp_wal_path("t18"));
        let inv = Arc::new(InventoryManager::with_stock(&[(9, 10)]));
        let (gw, entered_rx, release_tx) = GatePaymentGateway::new();
        let engine =
            Arc::new(DistributedOrderEngine::open(guard.path(), Arc::clone(&inv), gw).unwrap());

        let e1 = Arc::clone(&engine);
        let t1 =
            thread::spawn(move || e1.submit_order(OrderRequest::new("RACE-K", 42, 1, 9, 1, 100)));

        // Chờ t1 chắc chắn đang đứng trong `PaymentGateway::charge`
        entered_rx.recv().unwrap();
        let race_err = engine
            .submit_order(OrderRequest::new("RACE-K", 42, 1, 9, 1, 100))
            .unwrap_err();
        assert_eq!(race_err, OrderError::IdempotencyInProgress);

        release_tx.send(()).unwrap();
        let created = t1.join().unwrap().unwrap();
        assert_eq!(created.order_id, 42);

        let retry = engine
            .submit_order(OrderRequest::new("RACE-K", 42, 1, 9, 1, 100))
            .unwrap();
        assert_eq!(retry, created);
        assert_eq!(inv.get_available_stock(9), 9);
    }

    #[test]
    fn test_19_concurrent_duplicates_reserve_and_charge_once() {
        let guard = WalCleanupGuard::new(unique_temp_wal_path("t19"));
        let inv = Arc::new(InventoryManager::with_stock(&[(9, 100)]));
        let pay = Arc::new(MockPaymentGateway::new());
        let engine = Arc::new(
            DistributedOrderEngine::open(
                guard.path(),
                Arc::clone(&inv),
                Arc::clone(&pay) as Arc<dyn PaymentGateway>,
            )
            .unwrap(),
        );

        let handles: Vec<_> = (0..16)
            .map(|_| {
                let engine = Arc::clone(&engine);
                thread::spawn(move || {
                    engine.submit_order(OrderRequest::new("SAME", 42, 1, 9, 2, 100))
                })
            })
            .collect();

        for h in handles {
            let res = h.join().unwrap();
            assert!(
                matches!(res, Ok(ref o) if o.order_id == 42)
                    || matches!(res, Err(OrderError::IdempotencyInProgress))
            );
        }
        assert_eq!(inv.get_available_stock(9), 98);
        assert_eq!(engine.total_orders(), 1);
        assert_eq!(pay.charges_count(), 1);
    }

    #[test]
    fn test_20_concurrent_scarce_stock_never_oversells() {
        let guard = WalCleanupGuard::new(unique_temp_wal_path("t20"));
        let inv = Arc::new(InventoryManager::with_stock(&[(101, 5)]));
        let pay = Arc::new(MockPaymentGateway::new());
        let engine = Arc::new(
            DistributedOrderEngine::open(
                guard.path(),
                Arc::clone(&inv),
                Arc::clone(&pay) as Arc<dyn PaymentGateway>,
            )
            .unwrap(),
        );

        let handles: Vec<_> = (1..=12u64)
            .map(|id| {
                let engine = Arc::clone(&engine);
                thread::spawn(move || {
                    engine.submit_order(OrderRequest::new(
                        format!("SCARCE-{id}"),
                        id,
                        id,
                        101,
                        1,
                        100,
                    ))
                })
            })
            .collect();

        let mut ok_count = 0usize;
        let mut oos_count = 0usize;
        for h in handles {
            match h.join().unwrap() {
                Ok(_) => ok_count += 1,
                Err(OrderError::OutOfStock { .. }) => oos_count += 1,
                Err(other) => panic!("lỗi không mong đợi: {other:?}"),
            }
        }
        assert_eq!(ok_count, 5);
        assert_eq!(oos_count, 7);
        assert_eq!(inv.get_available_stock(101), 0);
        assert_eq!(pay.charges_count(), 5);
        assert_eq!(engine.total_orders(), 5);
    }

    #[test]
    fn test_21_concurrent_submit_fulfill_and_compaction_stress() {
        let guard = WalCleanupGuard::new(unique_temp_wal_path("t21"));
        let inv = Arc::new(InventoryManager::with_stock(&[(101, 100)]));
        let engine = Arc::new(
            DistributedOrderEngine::open(
                guard.path(),
                Arc::clone(&inv),
                Arc::new(MockPaymentGateway::new()),
            )
            .unwrap(),
        );

        let mut handles = Vec::new();
        for tid in 0..4u64 {
            let e = Arc::clone(&engine);
            handles.push(thread::spawn(move || {
                for i in 1..=10u64 {
                    let id = tid * 100 + i;
                    e.submit_order(OrderRequest::new(format!("K-{id}"), id, id, 101, 1, 100))
                        .unwrap();
                    if i % 2 == 0 {
                        e.fulfill_order(id).unwrap();
                    }
                }
            }));
        }
        let ec = Arc::clone(&engine);
        handles.push(thread::spawn(move || {
            for _ in 0..3 {
                ec.compact_wal().unwrap();
            }
        }));

        for h in handles {
            h.join().unwrap();
        }
        assert_eq!(engine.total_orders(), 40);
        assert_eq!(inv.get_available_stock(101), 60);
    }

    #[test]
    fn test_22_panic_in_payment_gateway_restores_stock_without_poisoning() {
        let guard = WalCleanupGuard::new(unique_temp_wal_path("t22"));
        let inv = Arc::new(InventoryManager::with_stock(&[(101, 3)]));
        let engine = Arc::new(
            DistributedOrderEngine::open(
                guard.path(),
                Arc::clone(&inv),
                Arc::new(PanickingPaymentGateway),
            )
            .unwrap(),
        );

        let e = Arc::clone(&engine);
        let res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _ = e.submit_order(OrderRequest::new("PANIC-K", 1, 1, 101, 2, 100));
        }));
        assert!(res.is_err());

        // Cả tồn kho lẫn khóa lũy đẳng đều được thu hồi sạch qua RAII Drop; khóa động cơ không nhiễm độc!
        assert_eq!(inv.get_available_stock(101), 3);
        assert_eq!(engine.total_orders(), 0);
        let err = engine.fulfill_order(1).unwrap_err();
        assert_eq!(err, OrderError::OrderNotFound(1));
    }

    #[test]
    fn test_23_actor_gateway_backpressure_and_graceful_drain() {
        let guard = WalCleanupGuard::new(unique_temp_wal_path("t23"));
        let inv = Arc::new(InventoryManager::with_stock(&[(101, 10)]));
        let (gw, entered_rx, release_tx) = GatePaymentGateway::new();
        let engine =
            Arc::new(DistributedOrderEngine::open(guard.path(), Arc::clone(&inv), gw).unwrap());
        let gateway = OrderGateway::spawn(Arc::clone(&engine), 2).unwrap();

        // Đơn 1 được worker rút ra và dừng lại tại hàng rào thanh toán
        let r1 = gateway
            .try_submit(OrderRequest::new("G1", 1, 1, 101, 1, 100))
            .unwrap();
        entered_rx.recv().unwrap();

        // Đơn 2 và 3 lấp đầy đúng 2 khe của `sync_channel(2)`
        let r2 = gateway
            .try_submit(OrderRequest::new("G2", 2, 1, 101, 1, 100))
            .unwrap();
        let r3 = gateway
            .try_submit(OrderRequest::new("G3", 3, 1, 101, 1, 100))
            .unwrap();

        // Đơn 4 lập tức gặp áp lực ngược MailboxFull
        let r4 = gateway.try_submit(OrderRequest::new("G4", 4, 1, 101, 1, 100));
        assert!(matches!(r4, Err(OrderError::MailboxFull)));

        // Mở cổng -> 3 đơn đã nhận đều hoàn tất và tắt êm ái xả sạch hàng đợi
        release_tx.send(()).unwrap();
        release_tx.send(()).unwrap();
        release_tx.send(()).unwrap();
        assert_eq!(r1.recv().unwrap().order_id, 1);
        assert_eq!(r2.recv().unwrap().order_id, 2);
        assert_eq!(r3.recv().unwrap().order_id, 3);
        gateway.shutdown().unwrap();

        assert_eq!(engine.total_orders(), 3);
        assert_eq!(inv.get_available_stock(101), 7);
    }

    #[test]
    fn test_24_append_after_previous_wal_handles_torn_eof_newline() {
        let guard = WalCleanupGuard::new(unique_temp_wal_path("t24"));
        {
            let engine = DistributedOrderEngine::open(
                guard.path(),
                Arc::new(InventoryManager::new()),
                Arc::new(MockPaymentGateway::new()),
            )
            .unwrap();
            engine
                .submit_order(OrderRequest::new("K1", 1, 1, 101, 1, 100))
                .unwrap();
        }
        // Cắt cụt 3 byte cuối khỏi dòng 1 rồi kiểm tra phục hồi cắt sạch về 0 byte
        let len = fs::metadata(guard.path()).unwrap().len();
        {
            let f = OpenOptions::new().write(true).open(guard.path()).unwrap();
            f.set_len(len - 3).unwrap();
        }
        let inv = Arc::new(InventoryManager::new());
        let engine = DistributedOrderEngine::open(
            guard.path(),
            Arc::clone(&inv),
            Arc::new(MockPaymentGateway::new()),
        )
        .unwrap();
        assert_eq!(engine.total_orders(), 0);
        assert_eq!(engine.recovery_report().truncated_tail_bytes, len - 3);
        assert_eq!(inv.get_available_stock(101), 10);
    }

    #[cfg(all(test, unix))]
    #[test]
    fn test_25_unix_restricted_wal_permissions_and_compaction() {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

        let guard = WalCleanupGuard::new(unique_temp_wal_path("t25_unix"));
        {
            let f = OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(guard.path())
                .unwrap();
            f.sync_all().unwrap();
        }
        let mode = fs::metadata(guard.path()).unwrap().permissions().mode();
        assert_eq!(mode & 0o077, 0);

        let engine = DistributedOrderEngine::open(
            guard.path(),
            Arc::new(InventoryManager::new()),
            Arc::new(MockPaymentGateway::new()),
        )
        .unwrap();
        engine
            .submit_order(OrderRequest::new("U1", 1, 1, 101, 1, 100))
            .unwrap();
        engine.fulfill_order(1).unwrap();
        let rep = engine.compact_wal().unwrap();
        assert_eq!(rep.before_records, 2);
        assert_eq!(rep.after_records, 1);
    }
}
