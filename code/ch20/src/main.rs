#![forbid(unsafe_code)]

//! Chương 20: Mô hình hóa nghiệp vụ bằng kiểu — Quy trình Tiếp nhận Đơn hàng.
//!
//! Kiến trúc Lõi Thuần túy — Vỏ Mệnh lệnh (Functional Core, Imperative Shell):
//! - `domain`: Kiểu bọc (`#[repr(transparent)]`) + hàm khởi tạo có kiểm chứng + kiểu tổng.
//! - `workflow`: Máy trạng thái Typestate niêm phong (`Sealed`) + `PhantomData<S>` + lõi thuần túy.
//! - `boundary`: Kiểu truyền tải (`OrderDto`) + cổng công chứng `TryFrom` tích lũy toàn bộ lỗi.
//! - `shell`: Vỏ mệnh lệnh mỏng thực thi I/O (`println!`) từ danh sách `DomainEvent` thuần túy.

use std::convert::TryFrom;

// ============================================================================
// PHẦN 1: MÔ-ĐUN MIỀN NGHIỆP VỤ (PHÒNG CÔNG CHỨNG DỮ LIỆU)
// Đặt trong `mod domain` để tính riêng tư của trường chỉ bị phá vỡ tại cổng `parse`.
// ============================================================================
pub mod domain {
    use std::fmt;

    /// Toàn bộ lỗi nghiệp vụ có cấu trúc của miền tiếp nhận đơn hàng.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum DomainError {
        InvalidOrderId(String),
        InvalidEmail(String),
        InvalidProductName(String),
        InvalidQuantity(String),
        InvalidMoney(String),
        InvalidPaymentDetails(String),
        InvalidTrackingCode(String),
        InvalidCancelReason(String),
        EmptyOrder,
        OrderTooLarge { line_count: usize, max: usize },
        InsufficientPayment { expected: Money, provided: Money },
    }

    impl fmt::Display for DomainError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::InvalidOrderId(msg) => write!(f, "Mã đơn không hợp lệ: {msg}"),
                Self::InvalidEmail(msg) => write!(f, "Email không hợp lệ: {msg}"),
                Self::InvalidProductName(msg) => write!(f, "Tên sản phẩm không hợp lệ: {msg}"),
                Self::InvalidQuantity(msg) => write!(f, "Số lượng không hợp lệ: {msg}"),
                Self::InvalidMoney(msg) => write!(f, "Giá trị tiền tệ không hợp lệ: {msg}"),
                Self::InvalidPaymentDetails(msg) => {
                    write!(f, "Thông tin thanh toán không hợp lệ: {msg}")
                }
                Self::InvalidTrackingCode(msg) => write!(f, "Mã vận đơn không hợp lệ: {msg}"),
                Self::InvalidCancelReason(msg) => write!(f, "Lý do hủy đơn không hợp lệ: {msg}"),
                Self::EmptyOrder => write!(f, "Đơn hàng phải có ít nhất 1 dòng hàng"),
                Self::OrderTooLarge { line_count, max } => {
                    write!(f, "Đơn có {line_count} dòng, vượt giới hạn {max} dòng")
                }
                Self::InsufficientPayment { expected, provided } => {
                    write!(
                        f,
                        "Số tiền thanh toán ({provided}) nhỏ hơn tổng phải trả ({expected})"
                    )
                }
            }
        }
    }

    impl std::error::Error for DomainError {}

    // ------------------------------------------------------------------------
    // KIỂU BỌC 1: OrderId — mã định danh đơn hàng (3..=32 ký tự ASCII an toàn)
    // ------------------------------------------------------------------------
    #[repr(transparent)]
    #[derive(Debug, Clone, PartialEq, Eq, Hash)]
    pub struct OrderId(String);

    impl OrderId {
        pub const MIN_LEN: usize = 3;
        pub const MAX_LEN: usize = 32;

        pub fn parse(raw: &str) -> Result<Self, DomainError> {
            let trimmed = raw.trim();
            if trimmed.len() < Self::MIN_LEN || trimmed.len() > Self::MAX_LEN {
                return Err(DomainError::InvalidOrderId(format!(
                    "độ dài {} nằm ngoài khoảng {}..={}",
                    trimmed.len(),
                    Self::MIN_LEN,
                    Self::MAX_LEN
                )));
            }
            if !trimmed
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            {
                return Err(DomainError::InvalidOrderId(format!(
                    "'{trimmed}' chứa ký tự ngoài [A-Za-z0-9_-]"
                )));
            }
            Ok(Self(trimmed.to_string()))
        }

        pub fn as_str(&self) -> &str {
            &self.0
        }
    }

    impl fmt::Display for OrderId {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str(&self.0)
        }
    }

    // ------------------------------------------------------------------------
    // KIỂU BỌC 2: Email — chuẩn hóa chữ thường, kiểm tra cấu trúc cục bộ & miền
    // ------------------------------------------------------------------------
    #[repr(transparent)]
    #[derive(Debug, Clone, PartialEq, Eq, Hash)]
    pub struct Email(String);

    impl Email {
        pub fn parse(raw: &str) -> Result<Self, DomainError> {
            let normalized = raw.trim().to_lowercase();
            if normalized.is_empty() || normalized.chars().any(|c| c.is_whitespace()) {
                return Err(DomainError::InvalidEmail(format!(
                    "'{normalized}' rỗng hoặc chứa khoảng trắng"
                )));
            }

            let mut parts = normalized.split('@');
            let local = parts.next().unwrap_or("");
            let domain = parts.next().unwrap_or("");
            if parts.next().is_some() || local.is_empty() || domain.is_empty() {
                return Err(DomainError::InvalidEmail(normalized));
            }

            let labels: Vec<&str> = domain.split('.').collect();
            if labels.len() < 2 || labels.iter().any(|lbl| lbl.is_empty()) {
                return Err(DomainError::InvalidEmail(normalized));
            }

            Ok(Self(normalized))
        }

        pub fn as_str(&self) -> &str {
            &self.0
        }
    }

    impl fmt::Display for Email {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str(&self.0)
        }
    }

    // ------------------------------------------------------------------------
    // KIỂU BỌC 3: ProductName — đếm ký tự Unicode (`chars().count()`), không đếm byte
    // ------------------------------------------------------------------------
    #[repr(transparent)]
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct ProductName(String);

    impl ProductName {
        pub const MAX_CHARS: usize = 50;

        pub fn parse(raw: &str) -> Result<Self, DomainError> {
            let trimmed = raw.trim();
            if trimmed.chars().any(|c| c.is_control()) {
                return Err(DomainError::InvalidProductName(
                    "chứa ký tự điều khiển không hợp lệ".to_string(),
                ));
            }
            let char_count = trimmed.chars().count();
            if char_count == 0 {
                Err(DomainError::InvalidProductName("chuỗi rỗng".to_string()))
            } else if char_count > Self::MAX_CHARS {
                Err(DomainError::InvalidProductName(format!(
                    "dài {char_count} ký tự, tối đa {}",
                    Self::MAX_CHARS
                )))
            } else {
                Ok(Self(trimmed.to_string()))
            }
        }

        pub fn as_str(&self) -> &str {
            &self.0
        }
    }

    impl fmt::Display for ProductName {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str(&self.0)
        }
    }

    // ------------------------------------------------------------------------
    // KIỂU BỌC 4: Quantity — số nguyên dương trong miền 1..=1000 (`Copy`, 4 byte)
    // ------------------------------------------------------------------------
    #[repr(transparent)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
    pub struct Quantity(u32);

    impl Quantity {
        pub const MIN: u32 = 1;
        pub const MAX: u32 = 1_000;

        pub fn parse(n: u32) -> Result<Self, DomainError> {
            if n < Self::MIN {
                Err(DomainError::InvalidQuantity("phải lớn hơn 0".to_string()))
            } else if n > Self::MAX {
                Err(DomainError::InvalidQuantity(format!(
                    "{n} vượt quá {}",
                    Self::MAX
                )))
            } else {
                Ok(Self(n))
            }
        }

        pub const fn value(self) -> u32 {
            self.0
        }
    }

    impl fmt::Display for Quantity {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "{}", self.0)
        }
    }

    // ------------------------------------------------------------------------
    // KIỂU BỌC 5: Money — tính bằng đơn vị nhỏ nhất (đồng), số học chống tràn `u64`
    // ------------------------------------------------------------------------
    #[repr(transparent)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
    pub struct Money(u64);

    impl Money {
        pub const ZERO: Money = Money(0);

        pub const fn vnd(n: u64) -> Self {
            Self(n)
        }

        pub const fn value(self) -> u64 {
            self.0
        }

        pub fn checked_add(self, other: Money) -> Result<Money, DomainError> {
            self.0.checked_add(other.0).map(Money).ok_or_else(|| {
                DomainError::InvalidMoney(format!("tràn cộng {} + {}", self.0, other.0))
            })
        }

        pub fn checked_sub(self, other: Money) -> Result<Money, DomainError> {
            self.0.checked_sub(other.0).map(Money).ok_or_else(|| {
                DomainError::InvalidMoney(format!("âm tiền khi trừ {} - {}", self.0, other.0))
            })
        }

        pub fn checked_mul(self, factor: u32) -> Result<Money, DomainError> {
            self.0
                .checked_mul(u64::from(factor))
                .map(Money)
                .ok_or_else(|| {
                    DomainError::InvalidMoney(format!("tràn nhân {} * {factor}", self.0))
                })
        }
    }

    impl fmt::Display for Money {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "{} đ", self.0)
        }
    }

    // ------------------------------------------------------------------------
    // KIỂU BỌC 6 & 7: TransactionId & CardLastFour — chứng thực phương thức trả
    // ------------------------------------------------------------------------
    #[repr(transparent)]
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct TransactionId(String);

    impl TransactionId {
        pub fn parse(raw: &str) -> Result<Self, DomainError> {
            let trimmed = raw.trim();
            if trimmed.len() < 4 || trimmed.len() > 40 {
                return Err(DomainError::InvalidPaymentDetails(format!(
                    "mã giao dịch '{trimmed}' phải dài 4..=40 ký tự"
                )));
            }
            if !trimmed
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
            {
                return Err(DomainError::InvalidPaymentDetails(format!(
                    "mã giao dịch '{trimmed}' chứa ký tự không hợp lệ"
                )));
            }
            Ok(Self(trimmed.to_string()))
        }

        pub fn as_str(&self) -> &str {
            &self.0
        }
    }

    impl fmt::Display for TransactionId {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str(&self.0)
        }
    }

    /// 4 chữ số cuối thẻ ngân hàng: kích thước cố định 4 byte trên Stack (`Copy`), 0 Heap.
    #[repr(transparent)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct CardLastFour([u8; 4]);

    impl CardLastFour {
        pub fn parse(raw: &str) -> Result<Self, DomainError> {
            let trimmed = raw.trim();
            let bytes = trimmed.as_bytes();
            if bytes.len() != 4 || !bytes.iter().all(|b| b.is_ascii_digit()) {
                return Err(DomainError::InvalidPaymentDetails(format!(
                    "4 số cuối thẻ '{trimmed}' phải gồm đúng 4 chữ số ASCII"
                )));
            }
            Ok(Self([bytes[0], bytes[1], bytes[2], bytes[3]]))
        }

        pub fn as_str(&self) -> &str {
            // Bất biến khởi tạo bảo đảm mọi byte đều nằm trong '0'..='9' (UTF-8 hợp lệ).
            std::str::from_utf8(&self.0).unwrap_or("0000")
        }
    }

    impl fmt::Display for CardLastFour {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str(self.as_str())
        }
    }

    // ------------------------------------------------------------------------
    // KIỂU BỌC 8 & 9: TrackingCode & CancelReason
    // ------------------------------------------------------------------------
    #[repr(transparent)]
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct TrackingCode(String);

    impl TrackingCode {
        pub fn parse(raw: &str) -> Result<Self, DomainError> {
            let normalized = raw.trim().to_uppercase();
            if normalized.len() < 4 || normalized.len() > 32 {
                return Err(DomainError::InvalidTrackingCode(format!(
                    "mã vận đơn '{normalized}' phải dài 4..=32 ký tự"
                )));
            }
            if !normalized
                .bytes()
                .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'-')
            {
                return Err(DomainError::InvalidTrackingCode(format!(
                    "mã vận đơn '{normalized}' chỉ được chứa A-Z, 0-9 và '-'"
                )));
            }
            Ok(Self(normalized))
        }

        pub fn as_str(&self) -> &str {
            &self.0
        }
    }

    impl fmt::Display for TrackingCode {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str(&self.0)
        }
    }

    #[repr(transparent)]
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct CancelReason(String);

    impl CancelReason {
        pub fn parse(raw: &str) -> Result<Self, DomainError> {
            let trimmed = raw.trim();
            let count = trimmed.chars().count();
            if !(3..=120).contains(&count) {
                return Err(DomainError::InvalidCancelReason(format!(
                    "độ dài {count} nằm ngoài khoảng 3..=120 ký tự"
                )));
            }
            Ok(Self(trimmed.to_string()))
        }

        pub fn as_str(&self) -> &str {
            &self.0
        }
    }

    impl fmt::Display for CancelReason {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str(&self.0)
        }
    }

    // ------------------------------------------------------------------------
    // KIỂU TỔNG: PaymentMethod — loại bỏ hoàn toàn tổ hợp vô nghĩa
    // ------------------------------------------------------------------------
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum PaymentMethod {
        Cash,
        Transfer { transaction_id: TransactionId },
        Card { last_four: CardLastFour },
    }

    impl fmt::Display for PaymentMethod {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::Cash => write!(f, "Tiền mặt"),
                Self::Transfer { transaction_id } => {
                    write!(f, "Chuyển khoản ({transaction_id})")
                }
                Self::Card { last_four } => write!(f, "Thẻ ****{last_four}"),
            }
        }
    }

    // ------------------------------------------------------------------------
    // KIỂU TÍCH ĐÃ CÔNG CHỨNG: OrderLine
    // Lưu sẵn `line_total` sau kiểm tra nhân để đọc thành tiền không bao giờ tràn.
    // ------------------------------------------------------------------------
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct OrderLine {
        name: ProductName,
        quantity: Quantity,
        unit_price: Money,
        line_total: Money,
    }

    impl OrderLine {
        pub fn new(
            name: ProductName,
            quantity: Quantity,
            unit_price: Money,
        ) -> Result<Self, DomainError> {
            let line_total = unit_price.checked_mul(quantity.value())?;
            Ok(Self {
                name,
                quantity,
                unit_price,
                line_total,
            })
        }

        pub fn name(&self) -> &ProductName {
            &self.name
        }

        pub fn quantity(&self) -> Quantity {
            self.quantity
        }

        pub fn unit_price(&self) -> Money {
            self.unit_price
        }

        pub fn line_total(&self) -> Money {
            self.line_total
        }
    }
}

// ============================================================================
// PHẦN 2: TYPESTATE NIÊM PHONG & LÕI THUẦN TÚY (FUNCTIONAL CORE)
// ============================================================================
pub mod workflow {
    use super::domain::{
        CancelReason, DomainError, Email, Money, OrderId, OrderLine, PaymentMethod, TrackingCode,
    };
    use std::marker::PhantomData;

    /// Mẫu niêm phong (`Sealed Trait`): ngăn mã bên ngoài chế ra trạng thái giả cho `Order<S>`.
    mod sealed {
        pub trait Sealed {}
    }

    pub trait OrderState: sealed::Sealed {}

    /// Giao ước năng lực: chỉ các trạng thái chưa thu tiền mới được phép hủy trực tiếp.
    pub trait Cancellable: OrderState {}

    /// 5 thẻ trạng thái 0 byte (`ZST`). Chúng biến mất hoàn toàn sau khi biên dịch.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Draft;
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Validated;
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Paid;
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Delivered;
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Cancelled;

    impl sealed::Sealed for Draft {}
    impl sealed::Sealed for Validated {}
    impl sealed::Sealed for Paid {}
    impl sealed::Sealed for Delivered {}
    impl sealed::Sealed for Cancelled {}

    impl OrderState for Draft {}
    impl OrderState for Validated {}
    impl OrderState for Paid {}
    impl OrderState for Delivered {}
    impl OrderState for Cancelled {}

    impl Cancellable for Draft {}
    impl Cancellable for Validated {}

    pub const MAX_LINES: usize = 20;
    pub const FREE_SHIPPING_THRESHOLD: Money = Money::vnd(500_000);
    pub const STANDARD_SHIPPING_FEE: Money = Money::vnd(30_000);

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Invoice {
        pub subtotal: Money,
        pub discount: Money,
        pub shipping: Money,
        pub total_payable: Money,
    }

    /// Sự kiện miền thuần túy: mô tả điều đã xảy ra dưới dạng dữ liệu thay vì in trực tiếp ra I/O.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum DomainEvent {
        OrderValidated {
            order_id: OrderId,
            total_payable: Money,
        },
        OrderPaid {
            order_id: OrderId,
            amount: Money,
            method: PaymentMethod,
        },
        OrderShipped {
            order_id: OrderId,
            customer: Email,
            tracking_code: TrackingCode,
        },
        OrderCancelled {
            order_id: OrderId,
            reason: CancelReason,
        },
    }

    /// Lỗi có thể phục hồi khi chuyển trạng thái: trả lại chính `Order<S>` để không mất dữ liệu.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct TransitionError<S: OrderState> {
        pub order: Order<S>,
        pub error: DomainError,
    }

    /// Tính phí vận chuyển thuần túy: miễn phí từ 500.000 đ trở lên.
    pub fn shipping_fee(after_discount: Money) -> Money {
        if after_discount >= FREE_SHIPPING_THRESHOLD {
            Money::ZERO
        } else {
            STANDARD_SHIPPING_FEE
        }
    }

    /// Tính chiết khấu theo bậc số dòng hàng (tránh tràn trung gian khi `subtotal` sát `u64::MAX`).
    pub fn discount_for(subtotal: Money, line_count: usize) -> Money {
        let percent: u64 = if line_count >= 10 {
            10
        } else if line_count >= 5 {
            5
        } else {
            0
        };
        let v = subtotal.value();
        let whole = (v / 100) * percent;
        let rem = ((v % 100) * percent) / 100;
        Money::vnd(whole + rem)
    }

    /// Tính toàn bộ hóa đơn bằng số học kiểm tra tràn (100% thuần túy).
    pub fn calculate_invoice(lines: &[OrderLine]) -> Result<Invoice, DomainError> {
        let mut subtotal = Money::ZERO;
        for line in lines {
            subtotal = subtotal.checked_add(line.line_total())?;
        }
        let discount = discount_for(subtotal, lines.len());
        let after_discount = subtotal.checked_sub(discount)?;
        let shipping = shipping_fee(after_discount);
        let total_payable = after_discount.checked_add(shipping)?;
        Ok(Invoice {
            subtotal,
            discount,
            shipping,
            total_payable,
        })
    }

    /// Đơn hàng gắn thẻ trạng thái `S` ở cấp kiểu.
    /// `PhantomData<S>` chiếm 0 byte nên kích thước mọi trạng thái đều đồng nhất.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Order<S: OrderState> {
        id: OrderId,
        customer: Email,
        lines: Vec<OrderLine>,
        invoice: Option<Invoice>,
        payment: Option<PaymentMethod>,
        paid_amount: Option<Money>,
        tracking_code: Option<TrackingCode>,
        cancel_reason: Option<CancelReason>,
        _state: PhantomData<S>,
    }

    /// Phương thức chỉ đọc dùng chung cho mọi trạng thái.
    impl<S: OrderState> Order<S> {
        pub fn id(&self) -> &OrderId {
            &self.id
        }

        pub fn customer(&self) -> &Email {
            &self.customer
        }

        pub fn lines(&self) -> &[OrderLine] {
            &self.lines
        }

        pub fn line_count(&self) -> usize {
            self.lines.len()
        }

        pub fn try_subtotal(&self) -> Result<Money, DomainError> {
            let mut sum = Money::ZERO;
            for line in &self.lines {
                sum = sum.checked_add(line.line_total())?;
            }
            Ok(sum)
        }
    }

    /// Trạng thái NHẬP (`Draft`): duy nhất trạng thái này cho phép bổ sung dòng hàng (`add_line`).
    impl Order<Draft> {
        pub fn new(id: OrderId, customer: Email, lines: Vec<OrderLine>) -> Self {
            Self {
                id,
                customer,
                lines,
                invoice: None,
                payment: None,
                paid_amount: None,
                tracking_code: None,
                cancel_reason: None,
                _state: PhantomData,
            }
        }

        pub fn add_line(&mut self, line: OrderLine) {
            self.lines.push(line);
        }

        pub fn validate(self) -> Result<(Order<Validated>, DomainEvent), DomainError> {
            if self.lines.is_empty() {
                return Err(DomainError::EmptyOrder);
            }
            if self.lines.len() > MAX_LINES {
                return Err(DomainError::OrderTooLarge {
                    line_count: self.lines.len(),
                    max: MAX_LINES,
                });
            }
            let invoice = calculate_invoice(&self.lines)?;
            let event = DomainEvent::OrderValidated {
                order_id: self.id.clone(),
                total_payable: invoice.total_payable,
            };
            Ok((
                Order {
                    id: self.id,
                    customer: self.customer,
                    lines: self.lines,
                    invoice: Some(invoice),
                    payment: None,
                    paid_amount: None,
                    tracking_code: None,
                    cancel_reason: None,
                    _state: PhantomData,
                },
                event,
            ))
        }
    }

    /// Trạng thái ĐÃ XÁC THỰC (`Validated`): có hóa đơn bất biến, chỉ tiến sang `Paid` (hoặc hủy).
    impl Order<Validated> {
        pub fn invoice(&self) -> &Invoice {
            self.invoice
                .as_ref()
                .expect("bất biến của Order<Validated>: luôn có hóa đơn")
        }

        pub fn pay(
            self,
            method: PaymentMethod,
            tendered: Money,
        ) -> Result<(Order<Paid>, DomainEvent), Box<TransitionError<Validated>>> {
            let expected = self.invoice().total_payable;
            if tendered < expected {
                return Err(Box::new(TransitionError {
                    order: self,
                    error: DomainError::InsufficientPayment {
                        expected,
                        provided: tendered,
                    },
                }));
            }
            let event = DomainEvent::OrderPaid {
                order_id: self.id.clone(),
                amount: tendered,
                method: method.clone(),
            };
            Ok((
                Order {
                    id: self.id,
                    customer: self.customer,
                    lines: self.lines,
                    invoice: self.invoice,
                    payment: Some(method),
                    paid_amount: Some(tendered),
                    tracking_code: None,
                    cancel_reason: None,
                    _state: PhantomData,
                },
                event,
            ))
        }
    }

    /// Trạng thái ĐÃ THANH TOÁN (`Paid`): không còn `cancel()`, chỉ tiến sang `Delivered`.
    impl Order<Paid> {
        pub fn invoice(&self) -> &Invoice {
            self.invoice
                .as_ref()
                .expect("bất biến của Order<Paid>: luôn có hóa đơn")
        }

        pub fn payment_method(&self) -> &PaymentMethod {
            self.payment
                .as_ref()
                .expect("bất biến của Order<Paid>: luôn có phương thức thanh toán")
        }

        pub fn paid_amount(&self) -> Money {
            self.paid_amount
                .expect("bất biến của Order<Paid>: luôn có số tiền đã trả")
        }

        pub fn ship(self, tracking_code: TrackingCode) -> (Order<Delivered>, DomainEvent) {
            let event = DomainEvent::OrderShipped {
                order_id: self.id.clone(),
                customer: self.customer.clone(),
                tracking_code: tracking_code.clone(),
            };
            (
                Order {
                    id: self.id,
                    customer: self.customer,
                    lines: self.lines,
                    invoice: self.invoice,
                    payment: self.payment,
                    paid_amount: self.paid_amount,
                    tracking_code: Some(tracking_code),
                    cancel_reason: None,
                    _state: PhantomData,
                },
                event,
            )
        }
    }

    /// Trạng thái ĐÃ GIAO (`Delivered`): trạng thái kết thúc, chỉ đọc phục vụ kiểm toán.
    impl Order<Delivered> {
        pub fn invoice(&self) -> &Invoice {
            self.invoice
                .as_ref()
                .expect("bất biến của Order<Delivered>: luôn có hóa đơn")
        }

        pub fn payment_method(&self) -> &PaymentMethod {
            self.payment
                .as_ref()
                .expect("bất biến của Order<Delivered>: luôn có phương thức thanh toán")
        }

        pub fn tracking_code(&self) -> &TrackingCode {
            self.tracking_code
                .as_ref()
                .expect("bất biến của Order<Delivered>: luôn có mã vận đơn")
        }
    }

    /// Trạng thái có thể hủy (`Draft` và `Validated`) nhờ ràng buộc trait `Cancellable`.
    impl<S: Cancellable> Order<S> {
        pub fn cancel(self, reason: CancelReason) -> (Order<Cancelled>, DomainEvent) {
            let event = DomainEvent::OrderCancelled {
                order_id: self.id.clone(),
                reason: reason.clone(),
            };
            (
                Order {
                    id: self.id,
                    customer: self.customer,
                    lines: self.lines,
                    invoice: self.invoice,
                    payment: None,
                    paid_amount: None,
                    tracking_code: None,
                    cancel_reason: Some(reason),
                    _state: PhantomData,
                },
                event,
            )
        }
    }

    impl Order<Cancelled> {
        pub fn cancel_reason(&self) -> &CancelReason {
            self.cancel_reason
                .as_ref()
                .expect("bất biến của Order<Cancelled>: luôn có lý do hủy")
        }
    }
}

// ============================================================================
// PHẦN 3: BIÊN HỆ THỐNG — DTO VÀ CỔNG CÔNG CHỨNG `TryFrom`
// ============================================================================
pub mod boundary {
    use super::domain::{DomainError, Email, Money, OrderId, OrderLine, ProductName, Quantity};
    use super::workflow::{Draft, Order};

    /// Kiểu truyền tải dữ liệu thô từ ngoài hệ thống (JSON/Form): phẳng, khoan dung.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct OrderLineDto {
        pub name: String,
        pub quantity: u32,
        pub unit_price: u64,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct OrderDto {
        pub id: String,
        pub email: String,
        pub lines: Vec<OrderLineDto>,
    }

    impl TryFrom<OrderDto> for Order<Draft> {
        /// Tích lũy TẤT CẢ lỗi hợp lệ hóa cùng lúc thay vì dừng sớm ở lỗi đầu tiên.
        type Error = Vec<DomainError>;

        fn try_from(dto: OrderDto) -> Result<Self, Self::Error> {
            let mut errors: Vec<DomainError> = Vec::new();

            let order_id = match OrderId::parse(&dto.id) {
                Ok(id) => Some(id),
                Err(err) => {
                    errors.push(err);
                    None
                }
            };

            let customer = match Email::parse(&dto.email) {
                Ok(email) => Some(email),
                Err(err) => {
                    errors.push(err);
                    None
                }
            };

            let mut lines = Vec::with_capacity(dto.lines.len());
            for line_dto in &dto.lines {
                let name_res = ProductName::parse(&line_dto.name);
                let qty_res = Quantity::parse(line_dto.quantity);
                match (name_res, qty_res) {
                    (Ok(name), Ok(quantity)) => {
                        match OrderLine::new(name, quantity, Money::vnd(line_dto.unit_price)) {
                            Ok(line) => lines.push(line),
                            Err(err) => errors.push(err),
                        }
                    }
                    (name_res, qty_res) => {
                        if let Err(err) = name_res {
                            errors.push(err);
                        }
                        if let Err(err) = qty_res {
                            errors.push(err);
                        }
                    }
                }
            }

            match (order_id, customer) {
                (Some(id), Some(email)) if errors.is_empty() => Ok(Order::new(id, email, lines)),
                _ => Err(errors),
            }
        }
    }
}

// ============================================================================
// PHẦN 4: VỎ MỆNH LỆNH (IMPERATIVE SHELL) — TÁC DỤNG PHỤ Ở NGOÀI RÌA
// ============================================================================
pub mod shell {
    use super::workflow::DomainEvent;

    pub fn format_event(event: &DomainEvent) -> String {
        match event {
            DomainEvent::OrderValidated {
                order_id,
                total_payable,
            } => format!("[SỰ KIỆN] Đơn {order_id} đã xác thực, cần trả {total_payable}"),
            DomainEvent::OrderPaid {
                order_id,
                amount,
                method,
            } => format!("[SỰ KIỆN] Đơn {order_id} đã thanh toán {amount} qua {method}"),
            DomainEvent::OrderShipped {
                order_id,
                customer,
                tracking_code,
            } => format!(
                "[SỰ KIỆN] Gửi email tới {customer}: đơn {order_id} đã giao vận đơn {tracking_code}"
            ),
            DomainEvent::OrderCancelled { order_id, reason } => {
                format!("[SỰ KIỆN] Đơn {order_id} đã hủy vì: {reason}")
            }
        }
    }

    pub fn dispatch_events(events: &[DomainEvent]) {
        for event in events {
            println!("   {}", format_event(event));
        }
    }
}

pub use boundary::*;
pub use domain::*;
pub use shell::*;
pub use workflow::*;

fn main() {
    use std::marker::PhantomData;
    use std::mem::size_of;

    println!("============================================================");
    println!("   MÔ HÌNH HÓA NGHIỆP VỤ BẰNG KIỂU: NEWTYPE & TYPESTATE    ");
    println!("============================================================");

    // 1. Phòng công chứng (Smart Constructor)
    println!("\n1. PHÒNG CÔNG CHỨNG (Newtype + Smart Constructor)");
    for raw in [
        "  An.Nguyen@Example.COM ",
        "khong-co-a-cong",
        "@thieu-ten.vn",
        "a@b.",
    ] {
        match Email::parse(raw) {
            Ok(email) => println!("   {:>26} -> ✓ đóng dấu: {email}", format!("{raw:?}")),
            Err(err) => println!("   {:>26} -> ✗ từ chối: {err}", format!("{raw:?}")),
        }
    }
    println!(
        "   size_of::<Email>() = {}B (bằng đúng String = {}B), CardLastFour = {}B",
        size_of::<Email>(),
        size_of::<String>(),
        size_of::<CardLastFour>()
    );

    // 2. Cổng biên hệ thống: DTO -> Kiểu miền tích lũy mọi lỗi
    println!("\n2. CỔNG BIÊN HỆ THỐNG (DTO -> Order<Draft>)");
    let bad_dto = OrderDto {
        id: "X".to_string(),
        email: "sai-email".to_string(),
        lines: vec![
            OrderLineDto {
                name: "".to_string(),
                quantity: 0,
                unit_price: 100,
            },
            OrderLineDto {
                name: "Bàn phím cơ".to_string(),
                quantity: 2,
                unit_price: 1_200_000,
            },
        ],
    };
    if let Err(errors) = Order::<Draft>::try_from(bad_dto) {
        println!("   Từ chối đơn với {} lỗi cùng lúc:", errors.len());
        for (idx, err) in errors.iter().enumerate() {
            println!("     {}. {err}", idx + 1);
        }
    }

    // 3. Đơn hợp lệ đi qua máy trạng thái Typestate & Lõi thuần túy
    println!("\n3. MÁY TRẠNG THÁI TYPESTATE & LÕI THUẦN TÚY");
    let good_dto = OrderDto {
        id: "ORD-2026-01".to_string(),
        email: "  Khach.Hang@Shop.VN  ".to_string(),
        lines: vec![
            OrderLineDto {
                name: "Bàn phím cơ không dây".to_string(),
                quantity: 2,
                unit_price: 1_200_000,
            },
            OrderLineDto {
                name: "Chuột công thái học".to_string(),
                quantity: 1,
                unit_price: 750_000,
            },
        ],
    };

    let mut draft = Order::<Draft>::try_from(good_dto).expect("DTO mẫu hợp lệ");
    let extra_line = OrderLine::new(
        ProductName::parse("Lót chuột cỡ lớn").unwrap(),
        Quantity::parse(3).unwrap(),
        Money::vnd(150_000),
    )
    .unwrap();
    draft.add_line(extra_line);

    let mut events: Vec<DomainEvent> = Vec::new();
    println!(
        "   [Draft] id={} khách={} số dòng={} tạm tính={}",
        draft.id(),
        draft.customer(),
        draft.line_count(),
        draft.try_subtotal().unwrap()
    );

    let (validated, ev_val) = draft.validate().expect("đơn 3 dòng hợp lệ");
    events.push(ev_val);
    let inv = validated.invoice().clone();
    println!(
        "   [Validated] tạm tính={} chiết khấu={} ship={} phải trả={}",
        inv.subtotal, inv.discount, inv.shipping, inv.total_payable
    );

    // Minh họa phục hồi lỗi chuyển trạng thái (không mất đối tượng khi trả thiếu tiền)
    let card = PaymentMethod::Card {
        last_four: CardLastFour::parse("4242").unwrap(),
    };
    let underpaid = validated.pay(card, Money::vnd(100_000)).unwrap_err();
    println!("   [Phục hồi thanh toán thiếu] {}", underpaid.error);

    let transfer = PaymentMethod::Transfer {
        transaction_id: TransactionId::parse("VCB-99881234").unwrap(),
    };
    let (paid, ev_paid) = underpaid
        .order
        .pay(transfer, inv.total_payable)
        .expect("trả đủ tiền phải thành công");
    events.push(ev_paid);
    println!(
        "   [Paid] phương thức={} số tiền={} dòng đầu={}",
        paid.payment_method(),
        paid.paid_amount(),
        paid.lines()[0].name()
    );

    let tracking = TrackingCode::parse("vn-exp-77213").unwrap();
    let (delivered, ev_ship) = paid.ship(tracking);
    events.push(ev_ship);
    println!(
        "   [Delivered] hóa đơn={} thanh toán={} vận đơn={}",
        delivered.invoice().total_payable,
        delivered.payment_method(),
        delivered.tracking_code()
    );

    // 4. Nhánh hủy đơn có kiểm soát (chỉ Draft & Validated mới gọi được cancel)
    println!("\n4. NHÁNH HỦY ĐƠN & KIỂM CHỨNG ZERO-COST");
    let cash_order = Order::new(
        OrderId::parse("ORD-CANCEL-1").unwrap(),
        Email::parse("huy@shop.vn").unwrap(),
        vec![
            OrderLine::new(
                ProductName::parse("Cáp USB-C").unwrap(),
                Quantity::parse(1).unwrap(),
                Money::vnd(120_000),
            )
            .unwrap(),
        ],
    );
    let reason = CancelReason::parse("Khách đổi ý trước khi trả tiền").unwrap();
    let (cancelled, ev_cancel) = cash_order.cancel(reason);
    events.push(ev_cancel);
    println!("   [Cancelled] lý do: {}", cancelled.cancel_reason());
    println!(
        "   size_of::<Order<Draft>>() = {}B == size_of::<Order<Delivered>>() = {}B, PhantomData = {}B",
        size_of::<Order<Draft>>(),
        size_of::<Order<Delivered>>(),
        size_of::<PhantomData<Delivered>>()
    );

    // Vỏ mệnh lệnh phát toàn bộ sự kiện ra ngoài ở rìa cuối cùng
    println!("\n5. VỎ MỆNH LỆNH PHÁT SỰ KIỆN TỪ LÕI THUẦN TÚY");
    dispatch_events(&events);
}

// ============================================================================
// KIỂM THỬ ĐƠN VỊ (25 UNIT TESTS — TẤT ĐỊNH, NGOẠI TUYẾN)
// ============================================================================
#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{align_of, size_of};

    fn sample_line(name: &str, qty: u32, price: u64) -> OrderLine {
        OrderLine::new(
            ProductName::parse(name).unwrap(),
            Quantity::parse(qty).unwrap(),
            Money::vnd(price),
        )
        .unwrap()
    }

    fn sample_draft(lines: Vec<OrderLine>) -> Order<Draft> {
        Order::new(
            OrderId::parse("ORD-TEST-01").unwrap(),
            Email::parse("khach@shop.vn").unwrap(),
            lines,
        )
    }

    #[test]
    fn test_01_order_id_accepts_valid_and_trims() {
        let id = OrderId::parse("  ORD_2026-01 ").unwrap();
        assert_eq!(id.as_str(), "ORD_2026-01");
        assert_eq!(id.to_string(), "ORD_2026-01");
    }

    #[test]
    fn test_02_order_id_rejects_bad_length_and_chars() {
        assert!(matches!(
            OrderId::parse("AB"),
            Err(DomainError::InvalidOrderId(_))
        ));
        assert!(matches!(
            OrderId::parse(&"A".repeat(33)),
            Err(DomainError::InvalidOrderId(_))
        ));
        assert!(matches!(
            OrderId::parse("ORD 01"),
            Err(DomainError::InvalidOrderId(_))
        ));
    }

    #[test]
    fn test_03_email_normalizes_and_accepts_valid() {
        let e = Email::parse("  An.Nguyen@Example.COM ").unwrap();
        assert_eq!(e.as_str(), "an.nguyen@example.com");
    }

    #[test]
    fn test_04_email_rejects_malformed_addresses() {
        for bad in [
            "",
            "   ",
            "khong-co-a-cong",
            "@thieu-ten.vn",
            "a@b@c.vn",
            "a@khongcocham",
            "a@.vn",
            "a@shop.",
            "a b@shop.vn",
        ] {
            assert!(Email::parse(bad).is_err(), "phải từ chối {bad:?}");
        }
    }

    #[test]
    fn test_05_product_name_counts_unicode_chars_not_bytes() {
        let ok_50 = "ế".repeat(50);
        assert!(ok_50.len() > 50);
        assert_eq!(ProductName::parse(&ok_50).unwrap().as_str(), ok_50);
        let too_long = "ế".repeat(51);
        assert!(ProductName::parse(&too_long).is_err());
    }

    #[test]
    fn test_06_product_name_rejects_empty_and_control_chars() {
        assert!(ProductName::parse("   ").is_err());
        assert!(ProductName::parse("Bàn phím\nđộc").is_err());
    }

    #[test]
    fn test_07_quantity_enforces_inclusive_bounds() {
        assert!(Quantity::parse(0).is_err());
        assert_eq!(Quantity::parse(1).unwrap().value(), 1);
        assert_eq!(Quantity::parse(1000).unwrap().value(), 1000);
        assert!(Quantity::parse(1001).is_err());
    }

    #[test]
    fn test_08_money_checked_arithmetic_prevents_overflow_and_underflow() {
        assert_eq!(
            Money::vnd(100).checked_add(Money::vnd(250)),
            Ok(Money::vnd(350))
        );
        assert!(Money::vnd(u64::MAX).checked_add(Money::vnd(1)).is_err());
        assert_eq!(
            Money::vnd(500).checked_sub(Money::vnd(200)),
            Ok(Money::vnd(300))
        );
        assert!(Money::vnd(100).checked_sub(Money::vnd(101)).is_err());
        assert!(Money::vnd(u64::MAX).checked_mul(2).is_err());
    }

    #[test]
    fn test_09_payment_details_enforce_invariants() {
        let tx = TransactionId::parse(" VCB-2026_88 ").unwrap();
        assert_eq!(tx.as_str(), "VCB-2026_88");
        assert!(TransactionId::parse("123").is_err());
        assert!(TransactionId::parse("VCB 1234").is_err());

        let card = CardLastFour::parse(" 0042 ").unwrap();
        assert_eq!(card.as_str(), "0042");
        assert!(CardLastFour::parse("123").is_err());
        assert!(CardLastFour::parse("12a4").is_err());
    }

    #[test]
    fn test_10_tracking_code_and_cancel_reason_enforce_invariants() {
        let code = TrackingCode::parse(" vn-exp-009 ").unwrap();
        assert_eq!(code.as_str(), "VN-EXP-009");
        assert!(TrackingCode::parse("V1").is_err());
        assert!(TrackingCode::parse("VN 009").is_err());

        let reason = CancelReason::parse("  Đổi địa chỉ giao hàng ").unwrap();
        assert_eq!(reason.as_str(), "Đổi địa chỉ giao hàng");
        assert!(CancelReason::parse("ab").is_err());
        assert!(CancelReason::parse(&"x".repeat(121)).is_err());
    }

    #[test]
    fn test_11_order_line_rejects_multiplication_overflow() {
        let res = OrderLine::new(
            ProductName::parse("Siêu máy chủ").unwrap(),
            Quantity::parse(2).unwrap(),
            Money::vnd(u64::MAX),
        );
        assert!(matches!(res, Err(DomainError::InvalidMoney(_))));
    }

    #[test]
    fn test_12_repr_transparent_and_layout_invariants() {
        assert_eq!(size_of::<OrderId>(), size_of::<String>());
        assert_eq!(align_of::<OrderId>(), align_of::<String>());
        assert_eq!(size_of::<Email>(), size_of::<String>());
        assert_eq!(size_of::<Quantity>(), size_of::<u32>());
        assert_eq!(size_of::<Money>(), size_of::<u64>());
        assert_eq!(size_of::<CardLastFour>(), 4);
    }

    #[test]
    fn test_13_typestate_phantom_data_is_zero_sized() {
        assert_eq!(size_of::<Draft>(), 0);
        assert_eq!(size_of::<Validated>(), 0);
        assert_eq!(size_of::<Paid>(), 0);
        assert_eq!(size_of::<Delivered>(), 0);
        assert_eq!(size_of::<Cancelled>(), 0);
        assert_eq!(size_of::<Order<Draft>>(), size_of::<Order<Delivered>>());
        assert_eq!(size_of::<Order<Validated>>(), size_of::<Order<Cancelled>>());
    }

    #[test]
    fn test_14_dto_accumulates_all_errors_across_header_and_lines() {
        let dto = OrderDto {
            id: "X".to_string(),
            email: "sai".to_string(),
            lines: vec![
                OrderLineDto {
                    name: "".to_string(),
                    quantity: 0,
                    unit_price: 100,
                },
                OrderLineDto {
                    name: "Hợp lệ".to_string(),
                    quantity: 2,
                    unit_price: u64::MAX,
                },
            ],
        };
        let errors = Order::<Draft>::try_from(dto).unwrap_err();
        assert_eq!(errors.len(), 5, "phải gom đủ 5 lỗi, nhận được {errors:?}");
    }

    #[test]
    fn test_15_dto_success_normalizes_values() {
        let dto = OrderDto {
            id: "  ORD-900  ".to_string(),
            email: "  USER@Shop.VN ".to_string(),
            lines: vec![OrderLineDto {
                name: "  Bàn phím  ".to_string(),
                quantity: 3,
                unit_price: 100_000,
            }],
        };
        let draft = Order::<Draft>::try_from(dto).unwrap();
        assert_eq!(draft.id().as_str(), "ORD-900");
        assert_eq!(draft.customer().as_str(), "user@shop.vn");
        assert_eq!(draft.line_count(), 1);
        assert_eq!(draft.try_subtotal(), Ok(Money::vnd(300_000)));
    }

    #[test]
    fn test_16_draft_allows_adding_lines_before_validation() {
        let mut draft = sample_draft(vec![sample_line("Bàn phím", 1, 200_000)]);
        assert_eq!(draft.line_count(), 1);
        draft.add_line(sample_line("Chuột", 2, 100_000));
        assert_eq!(draft.line_count(), 2);
        assert_eq!(draft.try_subtotal(), Ok(Money::vnd(400_000)));
    }

    #[test]
    fn test_17_validate_rejects_empty_and_oversized_orders() {
        let empty = sample_draft(vec![]);
        assert_eq!(empty.validate().unwrap_err(), DomainError::EmptyOrder);

        let lines = (0..=MAX_LINES)
            .map(|i| sample_line(&format!("Món {i}"), 1, 10_000))
            .collect();
        let big = sample_draft(lines);
        assert_eq!(
            big.validate().unwrap_err(),
            DomainError::OrderTooLarge {
                line_count: MAX_LINES + 1,
                max: MAX_LINES,
            }
        );
    }

    #[test]
    fn test_18_validate_detects_invoice_subtotal_overflow() {
        let lines = vec![
            sample_line("Hàng A", 1, u64::MAX),
            sample_line("Hàng B", 1, 1),
        ];
        let draft = sample_draft(lines);
        assert!(matches!(
            draft.validate(),
            Err(DomainError::InvalidMoney(_))
        ));
    }

    #[test]
    fn test_19_shipping_fee_threshold_boundary() {
        assert_eq!(shipping_fee(Money::vnd(499_999)), Money::vnd(30_000));
        assert_eq!(shipping_fee(Money::vnd(500_000)), Money::ZERO);
    }

    #[test]
    fn test_20_discount_tiers_and_large_subtotal_no_overflow() {
        assert_eq!(discount_for(Money::vnd(1_000_000), 4), Money::ZERO);
        assert_eq!(discount_for(Money::vnd(1_000_000), 5), Money::vnd(50_000));
        assert_eq!(discount_for(Money::vnd(1_000_000), 10), Money::vnd(100_000));
        // Không tràn ngay cả khi subtotal = u64::MAX
        let huge = discount_for(Money::vnd(u64::MAX), 10);
        assert_eq!(huge, Money::vnd(u64::MAX / 10));
    }

    #[test]
    fn test_21_invoice_calculation_for_5_lines_below_free_shipping() {
        let lines: Vec<OrderLine> = (0..5)
            .map(|i| sample_line(&format!("SP-{i}"), 1, 100_000))
            .collect();
        let inv = calculate_invoice(&lines).unwrap();
        // subtotal = 500_000; 5 dòng => giảm 5% = 25_000; sau giảm = 475_000 < 500_000 => ship 30_000
        assert_eq!(inv.subtotal, Money::vnd(500_000));
        assert_eq!(inv.discount, Money::vnd(25_000));
        assert_eq!(inv.shipping, Money::vnd(30_000));
        assert_eq!(inv.total_payable, Money::vnd(505_000));
    }

    #[test]
    fn test_22_pay_rejects_underpayment_and_preserves_validated_order() {
        let draft = sample_draft(vec![sample_line("Bàn phím", 1, 250_000)]);
        let (validated, _) = draft.validate().unwrap();
        let expected = validated.invoice().total_payable; // 250_000 + 30_000 = 280_000

        let err = validated
            .pay(PaymentMethod::Cash, Money::vnd(200_000))
            .unwrap_err();
        assert_eq!(
            err.error,
            DomainError::InsufficientPayment {
                expected,
                provided: Money::vnd(200_000),
            }
        );
        // Đối tượng vẫn còn nguyên để thử thanh toán lại!
        let (paid, _) = err.order.pay(PaymentMethod::Cash, expected).unwrap();
        assert_eq!(paid.paid_amount(), expected);
    }

    #[test]
    fn test_23_full_typestate_lifecycle_produces_pure_domain_events() {
        let draft = sample_draft(vec![
            sample_line("Màn hình", 1, 3_000_000),
            sample_line("Giá treo", 1, 500_000),
        ]);
        let (validated, ev1) = draft.validate().unwrap();
        let payable = validated.invoice().total_payable;
        assert_eq!(payable, Money::vnd(3_500_000));

        let method = PaymentMethod::Card {
            last_four: CardLastFour::parse("8888").unwrap(),
        };
        let (paid, ev2) = validated.pay(method.clone(), payable).unwrap();
        let (delivered, ev3) = paid.ship(TrackingCode::parse("GHN-12345").unwrap());

        assert_eq!(delivered.payment_method(), &method);
        assert_eq!(delivered.tracking_code().as_str(), "GHN-12345");
        assert!(matches!(ev1, DomainEvent::OrderValidated { .. }));
        assert!(matches!(ev2, DomainEvent::OrderPaid { .. }));
        assert!(matches!(ev3, DomainEvent::OrderShipped { .. }));
    }

    #[test]
    fn test_24_cancellable_works_for_draft_and_validated() {
        let r1 = CancelReason::parse("Hết hàng kho").unwrap();
        let (c1, ev1) = sample_draft(vec![]).cancel(r1.clone());
        assert_eq!(c1.cancel_reason(), &r1);
        assert!(matches!(ev1, DomainEvent::OrderCancelled { .. }));

        let (validated, _) = sample_draft(vec![sample_line("Tai nghe", 1, 600_000)])
            .validate()
            .unwrap();
        let r2 = CancelReason::parse("Khách đổi phương án").unwrap();
        let (c2, ev2) = validated.cancel(r2.clone());
        assert_eq!(c2.cancel_reason(), &r2);
        assert!(matches!(ev2, DomainEvent::OrderCancelled { .. }));
    }

    #[test]
    fn test_25_shell_format_event_formats_all_variants() {
        let oid = OrderId::parse("ORD-001").unwrap();
        let email = Email::parse("a@b.vn").unwrap();
        let evs = [
            DomainEvent::OrderValidated {
                order_id: oid.clone(),
                total_payable: Money::vnd(100_000),
            },
            DomainEvent::OrderPaid {
                order_id: oid.clone(),
                amount: Money::vnd(100_000),
                method: PaymentMethod::Cash,
            },
            DomainEvent::OrderShipped {
                order_id: oid.clone(),
                customer: email,
                tracking_code: TrackingCode::parse("SHIP-99").unwrap(),
            },
            DomainEvent::OrderCancelled {
                order_id: oid,
                reason: CancelReason::parse("Hủy kiểm thử").unwrap(),
            },
        ];
        let rendered: Vec<String> = evs.iter().map(shell::format_event).collect();
        assert!(rendered[0].contains("100000 đ"));
        assert!(rendered[1].contains("Tiền mặt"));
        assert!(rendered[2].contains("a@b.vn"));
        assert!(rendered[2].contains("SHIP-99"));
        assert!(rendered[3].contains("Hủy kiểm thử"));
    }
}
