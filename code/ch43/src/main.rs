#![forbid(unsafe_code)]

//! Chương 43: Tư Duy Vibe Coding — Kiến Trúc Hợp Đồng Giao Ước (Contract-First Architecture).
//!
//! Hệ thống minh họa mô hình hợp tác giữa Tổng Đạo Diễn Kiến Trúc (System Architect) và
//! trợ lý AI sinh mã:
//! - Tầng 1 (Kiến trúc sư): Đóng gói bất biến miền qua Newtype (`Money`, `AccountId`,
//!   `IdempotencyKey`), kiểu tổng (`OrderStatus`, `PaymentError`) và giao ước (`PaymentGateway`).
//! - Tầng 2 (Điều phối & Thực thi): `LedgerBankingGateway` và `OrderProcessor<'a, G>`
//!   vận hành hoàn toàn tất định, ngoại tuyến, kiểm soát quyền sở hữu & mượn độc quyền.
//! - Tầng 3 (Kiểm định ngữ nghĩa): `verify_gateway_contract` chứng minh rằng trình biên dịch
//!   `rustc` chặn sai lệch cấu trúc, còn bộ kiểm định bất biến mới bắt được ảo giác logic của AI.

use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

/// Đơn vị tiền tệ được hỗ trợ trong hệ thống thanh toán.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Currency {
    Usd,
    Vnd,
    Eur,
}

impl Currency {
    /// Mã chuẩn ISO-4217 ngắn gọn.
    pub const fn code(self) -> &'static str {
        match self {
            Self::Usd => "USD",
            Self::Vnd => "VND",
            Self::Eur => "EUR",
        }
    }

    /// Tên đơn vị nhỏ nhất (minor unit) dùng cho biểu diễn số nguyên.
    pub const fn minor_unit_label(self) -> &'static str {
        match self {
            Self::Usd => "cent",
            Self::Vnd => "đồng",
            Self::Eur => "cent",
        }
    }
}

impl fmt::Display for Currency {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

/// Giá trị tiền tệ bất biến biểu diễn bằng số nguyên đơn vị nhỏ nhất (`u64`)
/// để triệt tiêu sai số làm tròn dấu phẩy động IEEE 754 `f64`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Money {
    amount_minor: u64,
    currency: Currency,
}

impl Money {
    /// Khởi tạo giá trị tiền tệ (cho phép bằng `0` đối với số dư tài khoản hoặc phí).
    pub const fn new(amount_minor: u64, currency: Currency) -> Self {
        Self {
            amount_minor,
            currency,
        }
    }

    /// Smart constructor bắt buộc số tiền dương (`> 0`) cho giá trị đơn hàng.
    pub fn positive(amount_minor: u64, currency: Currency) -> Result<Self, PaymentError> {
        if amount_minor == 0 {
            return Err(PaymentError::InvalidAmount {
                amount_minor,
                reason: "số tiền giao dịch phải lớn hơn 0",
            });
        }
        Ok(Self {
            amount_minor,
            currency,
        })
    }

    /// Trả về số nguyên đơn vị nhỏ nhất.
    pub const fn amount_minor(self) -> u64 {
        self.amount_minor
    }

    /// Trả về loại tiền tệ đi kèm.
    pub const fn currency(self) -> Currency {
        self.currency
    }

    /// Cộng hai khoản tiền cùng đơn vị tiền tệ với kiểm tra tràn số.
    pub fn checked_add(self, rhs: Self) -> Result<Self, PaymentError> {
        if self.currency != rhs.currency {
            return Err(PaymentError::CurrencyMismatch {
                expected: self.currency,
                actual: rhs.currency,
            });
        }
        self.amount_minor
            .checked_add(rhs.amount_minor)
            .map(|amount_minor| Self {
                amount_minor,
                currency: self.currency,
            })
            .ok_or(PaymentError::ArithmeticOverflow)
    }

    /// Trừ hai khoản tiền cùng đơn vị tiền tệ với kiểm tra số dư.
    pub fn checked_sub(self, rhs: Self) -> Result<Self, PaymentError> {
        if self.currency != rhs.currency {
            return Err(PaymentError::CurrencyMismatch {
                expected: self.currency,
                actual: rhs.currency,
            });
        }
        if self.amount_minor < rhs.amount_minor {
            return Err(PaymentError::InsufficientFunds {
                available: self.amount_minor,
                required: rhs.amount_minor,
                currency: self.currency,
            });
        }
        Ok(Self {
            amount_minor: self.amount_minor - rhs.amount_minor,
            currency: self.currency,
        })
    }

    /// Tính phí giao dịch theo điểm cơ bản (basis points: `100 bps = 1%`, tối đa `10_000 bps`).
    /// Tính trung gian trên `u128` và làm tròn half-up để không bị tràn hay rơi mất đơn vị.
    pub fn apply_fee_bps(self, fee_bps: u16) -> Result<Self, PaymentError> {
        if fee_bps > 10_000 {
            return Err(PaymentError::InvalidFeeRate { fee_bps });
        }
        if fee_bps == 0 || self.amount_minor == 0 {
            return Ok(Self::new(0, self.currency));
        }
        let numerator = u128::from(self.amount_minor) * u128::from(fee_bps) + 5_000;
        let fee_u128 = numerator / 10_000;
        let fee_u64 = u64::try_from(fee_u128).map_err(|_| PaymentError::ArithmeticOverflow)?;
        Ok(Self::new(fee_u64, self.currency))
    }
}

impl fmt::Display for Money {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} {} ({})",
            self.amount_minor,
            self.currency.minor_unit_label(),
            self.currency.code()
        )
    }
}

/// Minh họa sự trôi sai số IEEE 754 `f64` khi AI tính cộng dồn bằng số thực:
/// trả về `(f64_total_dollars, truncated_cents, exact_cents)` để chứng minh việc cộng
/// lặp `f64` rồi cắt/so sánh bằng nhau làm rơi mất 1 cent thật.
pub fn simulate_f64_vs_integer_cents(unit_price_cents: u32, unit_count: u32) -> (f64, u64, u64) {
    let unit_dollars = f64::from(unit_price_cents) / 100.0;
    let mut f64_total_dollars = 0.0_f64;
    for _ in 0..unit_count {
        f64_total_dollars += unit_dollars;
    }
    let truncated_cents = (f64_total_dollars * 100.0) as u64;
    let exact_cents = u64::from(unit_price_cents) * u64::from(unit_count);
    (f64_total_dollars, truncated_cents, exact_cents)
}

/// Newtype bảo chứng mã tài khoản đã được kiểm chứng ở biên hệ thống ("Parse, Don't Validate").
/// Trường bên trong ở chế độ riêng tư để ngăn mọi đường vòng tạo mã rỗng hay chứa ký tự lạ.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct AccountId(String);

impl AccountId {
    /// Phân tích và chuẩn hóa mã tài khoản: dài `3..=32`, chỉ gồm chữ/số ASCII, `-` hoặc `_`.
    pub fn parse(raw: &str) -> Result<Self, PaymentError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(PaymentError::InvalidAccount(
                "mã tài khoản không được để trống".to_string(),
            ));
        }
        if !(3..=32).contains(&trimmed.len()) {
            return Err(PaymentError::InvalidAccount(format!(
                "độ dài mã tài khoản '{}' phải từ 3 đến 32 ký tự",
                trimmed
            )));
        }
        if !trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        {
            return Err(PaymentError::InvalidAccount(format!(
                "mã tài khoản '{}' chứa ký tự không hợp lệ",
                trimmed
            )));
        }
        Ok(Self(trimmed.to_string()))
    }

    /// Mượn lát cắt `&str` không cấp phát bộ nhớ mới.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for AccountId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Newtype cho khóa lũy đẳng (Idempotency Key) chống trừ tiền hai lần khi thử lại giao dịch.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct IdempotencyKey(String);

impl IdempotencyKey {
    /// Kiểm chứng khóa lũy đẳng: độ dài `4..=64`, không chứa khoảng trắng.
    pub fn parse(raw: &str) -> Result<Self, PaymentError> {
        let trimmed = raw.trim();
        if !(4..=64).contains(&trimmed.len()) {
            return Err(PaymentError::InvalidIdempotencyKey(format!(
                "khóa lũy đẳng '{}' phải dài 4..=64 ký tự",
                trimmed
            )));
        }
        if !trimmed.bytes().all(|b| b.is_ascii_graphic()) {
            return Err(PaymentError::InvalidIdempotencyKey(format!(
                "khóa lũy đẳng '{}' không được chứa khoảng trắng hay ký tự điều khiển",
                trimmed
            )));
        }
        Ok(Self(trimmed.to_string()))
    }

    /// Mượn lát cắt khóa lũy đẳng.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for IdempotencyKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Mã giao dịch xác thực do cổng thanh toán cấp phát sau khi ghi nhận bút toán thành công.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct TransactionId(String);

impl TransactionId {
    /// Tạo mã giao dịch hợp lệ từ chuỗi khác rỗng.
    pub fn parse(raw: &str) -> Result<Self, PaymentError> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(PaymentError::InvalidOrder(
                "mã giao dịch không được rỗng".to_string(),
            ));
        }
        Ok(Self(trimmed.to_string()))
    }

    /// Mượn chuỗi định danh giao dịch.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for TransactionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Hệ thống phân loại lỗi tường minh thay cho chuỗi thô, cho phép phân biệt lỗi tạm thời
/// (có thể thử lại) với lỗi bất biến nghiệp vụ (tuyệt đối không thử lại mù quáng).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaymentError {
    InvalidAccount(String),
    InvalidOrder(String),
    InvalidAmount {
        amount_minor: u64,
        reason: &'static str,
    },
    InvalidIdempotencyKey(String),
    InvalidFeeRate {
        fee_bps: u16,
    },
    CurrencyMismatch {
        expected: Currency,
        actual: Currency,
    },
    InsufficientFunds {
        available: u64,
        required: u64,
        currency: Currency,
    },
    DuplicateIdempotency {
        key: String,
        existing_tx: String,
    },
    InvalidStateTransition {
        order_id: u64,
        current_phase: &'static str,
    },
    ArithmeticOverflow,
    NetworkTimeout {
        gateway: String,
        timeout_ms: u32,
    },
    CardExpired {
        year: u16,
        month: u8,
    },
}

impl PaymentError {
    /// Chỉ những lỗi hạ tầng tạm thời mới cho phép thử lại an toàn bằng cùng khóa lũy đẳng.
    pub const fn is_retryable(&self) -> bool {
        matches!(self, Self::NetworkTimeout { .. })
    }

    /// Nhãn phân nhóm lỗi phục vụ giám sát và kiểm toán.
    pub const fn error_class(&self) -> &'static str {
        match self {
            Self::InvalidAccount(_)
            | Self::InvalidOrder(_)
            | Self::InvalidAmount { .. }
            | Self::InvalidIdempotencyKey(_)
            | Self::InvalidFeeRate { .. } => "VALIDATION",
            Self::CurrencyMismatch { .. } | Self::InsufficientFunds { .. } => "BUSINESS_RULE",
            Self::DuplicateIdempotency { .. } | Self::InvalidStateTransition { .. } => {
                "STATE_INVARIANT"
            }
            Self::ArithmeticOverflow => "NUMERIC_SAFETY",
            Self::NetworkTimeout { .. } => "TRANSIENT_INFRA",
            Self::CardExpired { .. } => "CREDENTIAL_EXPIRED",
        }
    }
}

impl fmt::Display for PaymentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidAccount(msg) => write!(f, "tài khoản không hợp lệ: {msg}"),
            Self::InvalidOrder(msg) => write!(f, "đơn hàng không hợp lệ: {msg}"),
            Self::InvalidAmount {
                amount_minor,
                reason,
            } => write!(f, "số tiền {amount_minor} không hợp lệ: {reason}"),
            Self::InvalidIdempotencyKey(msg) => write!(f, "khóa lũy đẳng không hợp lệ: {msg}"),
            Self::InvalidFeeRate { fee_bps } => {
                write!(f, "tỷ lệ phí {fee_bps} bps vượt quá ngưỡng 10_000 bps")
            }
            Self::CurrencyMismatch { expected, actual } => {
                write!(f, "sai đơn vị tiền tệ: cần {expected}, nhận {actual}")
            }
            Self::InsufficientFunds {
                available,
                required,
                currency,
            } => write!(
                f,
                "không đủ số dư ({currency}): có {available}, cần {required}"
            ),
            Self::DuplicateIdempotency { key, existing_tx } => write!(
                f,
                "khóa lũy đẳng '{key}' bị dùng lại cho giao dịch khác (giao dịch cũ: {existing_tx})"
            ),
            Self::InvalidStateTransition {
                order_id,
                current_phase,
            } => write!(
                f,
                "không thể chuyển pha đơn hàng #{order_id} từ trạng thái '{current_phase}'"
            ),
            Self::ArithmeticOverflow => f.write_str("tràn số học khi tính tổng thanh toán"),
            Self::NetworkTimeout {
                gateway,
                timeout_ms,
            } => write!(f, "quá thời gian chờ cổng '{gateway}' ({timeout_ms} ms)"),
            Self::CardExpired { year, month } => {
                write!(f, "thẻ thanh toán đã hết hạn ({month:02}/{year})")
            }
        }
    }
}

impl Error for PaymentError {}

/// Máy trạng thái vòng đời đơn hàng: kiểu tổng (Sum Type) loại bỏ tổ hợp cờ boolean vô nghĩa.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OrderStatus {
    Created,
    Paid {
        transaction_id: TransactionId,
        total_debited: Money,
        idempotency_key: IdempotencyKey,
        attempts: u32,
    },
    Failed {
        error: PaymentError,
        retryable: bool,
        attempts: u32,
    },
}

impl OrderStatus {
    /// Tên pha nghiệp vụ hiện tại của đơn hàng.
    pub const fn phase_name(&self) -> &'static str {
        match self {
            Self::Created => "Created",
            Self::Paid { .. } => "Paid",
            Self::Failed {
                retryable: true, ..
            } => "Failed(Retryable)",
            Self::Failed {
                retryable: false, ..
            } => "Failed(Terminal)",
        }
    }

    /// Đơn đã chạm trạng thái kết thúc (không được phép thanh toán lại) hay chưa.
    pub const fn is_terminal(&self) -> bool {
        matches!(
            self,
            Self::Paid { .. }
                | Self::Failed {
                    retryable: false,
                    ..
                }
        )
    }

    /// Số lần đã thử thanh toán trên đơn hàng này.
    pub const fn attempts(&self) -> u32 {
        match self {
            Self::Created => 0,
            Self::Paid { attempts, .. } | Self::Failed { attempts, .. } => *attempts,
        }
    }
}

/// Thực thể đơn hàng được bảo vệ bất biến bằng trường riêng tư:
/// không thể nhảy thẳng sang `Paid` nếu chưa đi qua hợp đồng `OrderProcessor::checkout`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Order {
    id: u64,
    customer_name: String,
    amount: Money,
    status: OrderStatus,
    checkout_attempts: u32,
}

impl Order {
    /// Khởi tạo đơn hàng hợp lệ: `id > 0`, tên khách khác rỗng, số tiền dương.
    pub fn try_new(id: u64, customer_name: &str, amount: Money) -> Result<Self, PaymentError> {
        if id == 0 {
            return Err(PaymentError::InvalidOrder(
                "mã đơn hàng phải lớn hơn 0".to_string(),
            ));
        }
        let trimmed_name = customer_name.trim();
        if trimmed_name.is_empty() {
            return Err(PaymentError::InvalidOrder(
                "tên khách hàng không được để trống".to_string(),
            ));
        }
        if amount.amount_minor() == 0 {
            return Err(PaymentError::InvalidAmount {
                amount_minor: 0,
                reason: "giá trị đơn hàng phải lớn hơn 0",
            });
        }
        Ok(Self {
            id,
            customer_name: trimmed_name.to_string(),
            amount,
            status: OrderStatus::Created,
            checkout_attempts: 0,
        })
    }

    pub const fn id(&self) -> u64 {
        self.id
    }

    pub fn customer_name(&self) -> &str {
        &self.customer_name
    }

    pub const fn amount(&self) -> Money {
        self.amount
    }

    pub const fn status(&self) -> &OrderStatus {
        &self.status
    }

    pub const fn checkout_attempts(&self) -> u32 {
        self.checkout_attempts
    }
}

/// Biên lai quyết toán do `OrderProcessor` cấp phát khi giao dịch thành công.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettlementReceipt {
    pub order_id: u64,
    pub transaction_id: TransactionId,
    pub order_amount: Money,
    pub fee_charged: Money,
    pub total_debited: Money,
    pub idempotency_key: IdempotencyKey,
}

/// Bản ghi kiểm toán cho từng lần thử thanh toán qua `OrderProcessor`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckoutAuditEvent {
    pub sequence: u64,
    pub order_id: u64,
    pub account_id: String,
    pub idempotency_key: String,
    pub outcome: String,
}

/// Giao ước hành vi (Behavior Contract) do Kiến trúc sư Hệ thống thiết kế.
/// Mọi cổng thanh toán (mô phỏng, nội bộ hay do AI hiện thực) đều phải tuân thủ 100% hợp đồng này.
pub trait PaymentGateway {
    fn gateway_name(&self) -> &'static str;
    fn supported_currency(&self) -> Currency;
    fn fee_bps(&self) -> u16;
    fn balance_of(&self, account: &AccountId) -> Option<Money>;
    fn charge(
        &mut self,
        account: &AccountId,
        amount: Money,
        idempotency_key: &IdempotencyKey,
    ) -> Result<TransactionId, PaymentError>;
}

/// Bút toán sổ cái bất biến ghi nhận trong `LedgerBankingGateway`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LedgerEntry {
    pub seq: u64,
    pub account_id: AccountId,
    pub amount: Money,
    pub fee: Money,
    pub total_debited: Money,
    pub transaction_id: TransactionId,
    pub idempotency_key: IdempotencyKey,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct IdempotencyRecord {
    account_id: AccountId,
    amount: Money,
    transaction_id: TransactionId,
}

/// Hiện thực chuẩn mực của hợp đồng `PaymentGateway`:
/// quản lý số dư theo từng tài khoản bằng `BTreeMap` tất định, ghi sổ cái đầy đủ,
/// bảo toàn tiền tệ, thực thi lũy đẳng chuẩn xác và cho phép mô phỏng lỗi mạng nhất thời.
#[derive(Debug, Clone)]
pub struct LedgerBankingGateway {
    name: &'static str,
    currency: Currency,
    fee_bps: u16,
    accounts: BTreeMap<AccountId, Money>,
    expired_cards: BTreeMap<AccountId, (u16, u8)>,
    forced_timeouts: BTreeMap<AccountId, u32>,
    idempotency_log: BTreeMap<IdempotencyKey, IdempotencyRecord>,
    audit_trail: Vec<LedgerEntry>,
    next_tx_seq: u64,
}

impl LedgerBankingGateway {
    /// Tạo cổng thanh toán với mức phí basis points (`0..=10_000`).
    pub fn new(name: &'static str, currency: Currency, fee_bps: u16) -> Result<Self, PaymentError> {
        if fee_bps > 10_000 {
            return Err(PaymentError::InvalidFeeRate { fee_bps });
        }
        Ok(Self {
            name,
            currency,
            fee_bps,
            accounts: BTreeMap::new(),
            expired_cards: BTreeMap::new(),
            forced_timeouts: BTreeMap::new(),
            idempotency_log: BTreeMap::new(),
            audit_trail: Vec::new(),
            next_tx_seq: 1,
        })
    }

    /// Mở tài khoản mới với số dư ban đầu khớp loại tiền tệ của cổng.
    pub fn open_account(
        &mut self,
        account: AccountId,
        initial_balance: Money,
    ) -> Result<(), PaymentError> {
        if initial_balance.currency() != self.currency {
            return Err(PaymentError::CurrencyMismatch {
                expected: self.currency,
                actual: initial_balance.currency(),
            });
        }
        if self.accounts.contains_key(&account) {
            return Err(PaymentError::InvalidAccount(format!(
                "tài khoản '{}' đã tồn tại",
                account
            )));
        }
        self.accounts.insert(account, initial_balance);
        Ok(())
    }

    /// Đánh dấu thẻ gắn với tài khoản đã hết hạn để kiểm thử từ chối không cho thử lại.
    pub fn mark_card_expired(&mut self, account: &AccountId, year: u16, month: u8) {
        self.expired_cards.insert(account.clone(), (year, month));
    }

    /// Cài đặt số lần lỗi `NetworkTimeout` tất định trước khi giao dịch thành công.
    pub fn set_forced_transient_failures(&mut self, account: &AccountId, failures_remaining: u32) {
        if failures_remaining == 0 {
            self.forced_timeouts.remove(account);
        } else {
            self.forced_timeouts
                .insert(account.clone(), failures_remaining);
        }
    }

    /// Toàn bộ nhật ký bút toán đã quyết toán thành công.
    pub fn audit_trail(&self) -> &[LedgerEntry] {
        &self.audit_trail
    }

    /// Tổng số tiền (gồm gốc + phí) đã trừ qua cổng theo sổ cái kiểm toán.
    pub fn total_settled_minor(&self) -> Result<u64, PaymentError> {
        let mut total = 0_u64;
        for entry in &self.audit_trail {
            total = total
                .checked_add(entry.total_debited.amount_minor())
                .ok_or(PaymentError::ArithmeticOverflow)?;
        }
        Ok(total)
    }
}

impl PaymentGateway for LedgerBankingGateway {
    fn gateway_name(&self) -> &'static str {
        self.name
    }

    fn supported_currency(&self) -> Currency {
        self.currency
    }

    fn fee_bps(&self) -> u16 {
        self.fee_bps
    }

    fn balance_of(&self, account: &AccountId) -> Option<Money> {
        self.accounts.get(account).copied()
    }

    fn charge(
        &mut self,
        account: &AccountId,
        amount: Money,
        idempotency_key: &IdempotencyKey,
    ) -> Result<TransactionId, PaymentError> {
        if amount.currency() != self.currency {
            return Err(PaymentError::CurrencyMismatch {
                expected: self.currency,
                actual: amount.currency(),
            });
        }
        if amount.amount_minor() == 0 {
            return Err(PaymentError::InvalidAmount {
                amount_minor: 0,
                reason: "số tiền khấu trừ phải lớn hơn 0",
            });
        }

        // Kiểm tra lũy đẳng trước mọi thay đổi số dư:
        // Cùng khóa + cùng (account, amount) -> phát lại TransactionId cũ (không trừ tiền lần hai).
        // Cùng khóa + khác tham số -> từ chối bằng DuplicateIdempotency.
        if let Some(existing) = self.idempotency_log.get(idempotency_key) {
            if &existing.account_id == account && existing.amount == amount {
                return Ok(existing.transaction_id.clone());
            }
            return Err(PaymentError::DuplicateIdempotency {
                key: idempotency_key.as_str().to_string(),
                existing_tx: existing.transaction_id.as_str().to_string(),
            });
        }

        if let Some(&(year, month)) = self.expired_cards.get(account) {
            return Err(PaymentError::CardExpired { year, month });
        }

        if let Some(remaining) = self.forced_timeouts.get_mut(account)
            && *remaining > 0
        {
            *remaining -= 1;
            return Err(PaymentError::NetworkTimeout {
                gateway: self.name.to_string(),
                timeout_ms: 1_500,
            });
        }

        let current_balance = self.accounts.get(account).copied().ok_or_else(|| {
            PaymentError::InvalidAccount(format!("không tìm thấy tài khoản '{}'", account))
        })?;

        let fee = amount.apply_fee_bps(self.fee_bps)?;
        let total_debit = amount.checked_add(fee)?;
        let new_balance = current_balance.checked_sub(total_debit)?;

        let seq = self.next_tx_seq;
        self.next_tx_seq += 1;
        let tx_id = TransactionId::parse(&format!(
            "TXN-{}-{:04}-{}",
            self.currency.code(),
            seq,
            amount.amount_minor()
        ))?;

        self.accounts.insert(account.clone(), new_balance);
        self.idempotency_log.insert(
            idempotency_key.clone(),
            IdempotencyRecord {
                account_id: account.clone(),
                amount,
                transaction_id: tx_id.clone(),
            },
        );
        self.audit_trail.push(LedgerEntry {
            seq,
            account_id: account.clone(),
            amount,
            fee,
            total_debited: total_debit,
            transaction_id: tx_id.clone(),
            idempotency_key: idempotency_key.clone(),
        });

        Ok(tx_id)
    }
}

/// Bộ điều phối đơn hàng mượn độc quyền cổng thanh toán (`&'a mut G`) qua lifetime `'a`:
/// đảm bảo một cổng chỉ có duy nhất một bộ điều phối ghi sổ tại một thời điểm.
pub struct OrderProcessor<'a, G: PaymentGateway> {
    gateway: &'a mut G,
    audit_log: Vec<CheckoutAuditEvent>,
    next_event_seq: u64,
}

impl<'a, G: PaymentGateway> OrderProcessor<'a, G> {
    /// Khởi tạo bộ điều phối gắn vào một tham chiếu mượn khả biến của cổng thanh toán.
    pub fn new(gateway: &'a mut G) -> Self {
        Self {
            gateway,
            audit_log: Vec::new(),
            next_event_seq: 1,
        }
    }

    /// Thực thi thanh toán cho đơn hàng với kiểm soát máy trạng thái và nhật ký kiểm toán.
    pub fn checkout(
        &mut self,
        order: &mut Order,
        account: &AccountId,
        idempotency_key: &IdempotencyKey,
    ) -> Result<SettlementReceipt, PaymentError> {
        if order.status.is_terminal() {
            return Err(PaymentError::InvalidStateTransition {
                order_id: order.id,
                current_phase: order.status.phase_name(),
            });
        }

        order.checkout_attempts += 1;
        let attempt_no = order.checkout_attempts;

        let fee_charged = order.amount.apply_fee_bps(self.gateway.fee_bps())?;
        let total_debited = order.amount.checked_add(fee_charged)?;

        let result = self.gateway.charge(account, order.amount, idempotency_key);

        let seq = self.next_event_seq;
        self.next_event_seq += 1;

        match result {
            Ok(tx_id) => {
                order.status = OrderStatus::Paid {
                    transaction_id: tx_id.clone(),
                    total_debited,
                    idempotency_key: idempotency_key.clone(),
                    attempts: attempt_no,
                };
                self.audit_log.push(CheckoutAuditEvent {
                    sequence: seq,
                    order_id: order.id,
                    account_id: account.as_str().to_string(),
                    idempotency_key: idempotency_key.as_str().to_string(),
                    outcome: format!("PAID:{}", tx_id.as_str()),
                });
                Ok(SettlementReceipt {
                    order_id: order.id,
                    transaction_id: tx_id,
                    order_amount: order.amount,
                    fee_charged,
                    total_debited,
                    idempotency_key: idempotency_key.clone(),
                })
            }
            Err(err) => {
                order.status = OrderStatus::Failed {
                    error: err.clone(),
                    retryable: err.is_retryable(),
                    attempts: attempt_no,
                };
                self.audit_log.push(CheckoutAuditEvent {
                    sequence: seq,
                    order_id: order.id,
                    account_id: account.as_str().to_string(),
                    idempotency_key: idempotency_key.as_str().to_string(),
                    outcome: format!("FAILED:{}:{}", err.error_class(), err),
                });
                Err(err)
            }
        }
    }

    /// Truy cập chỉ đọc nhật ký kiểm toán các lượt thanh toán.
    pub fn audit_log(&self) -> &[CheckoutAuditEvent] {
        &self.audit_log
    }

    /// Mượn chỉ đọc cổng thanh toán hiện hành.
    pub fn gateway(&self) -> &G {
        self.gateway
    }
}

/// Chế độ lỗi ngữ nghĩa thường gặp khi AI sinh mã:
/// tất cả đều biên dịch sạch dưới `rustc`, nhưng vi phạm hợp đồng nghiệp vụ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaultMode {
    Healthy,
    WrongErrorVariantOnMissingAccount,
    OffByOneExactBalanceRejected,
    ForgotToDebitBalance,
    IgnoreCurrencyMismatch,
    BrokenIdempotencyDoubleDebit,
}

/// Cổng giả lập tái hiện các "ảo giác ngữ nghĩa" mà trình biên dịch Rust không thể phát hiện,
/// dùng để chứng minh vai trò của bộ kiểm định hợp đồng (`verify_gateway_contract`).
#[derive(Debug, Clone)]
pub struct SimulatedFaultyAiGateway {
    currency: Currency,
    fee_bps: u16,
    fault_mode: FaultMode,
    accounts: BTreeMap<AccountId, Money>,
    idempotency_log: BTreeMap<IdempotencyKey, (AccountId, Money, TransactionId)>,
    next_seq: u64,
}

impl SimulatedFaultyAiGateway {
    pub fn new(
        currency: Currency,
        fee_bps: u16,
        fault_mode: FaultMode,
    ) -> Result<Self, PaymentError> {
        if fee_bps > 10_000 {
            return Err(PaymentError::InvalidFeeRate { fee_bps });
        }
        Ok(Self {
            currency,
            fee_bps,
            fault_mode,
            accounts: BTreeMap::new(),
            idempotency_log: BTreeMap::new(),
            next_seq: 1,
        })
    }

    pub fn open_account(
        &mut self,
        account: AccountId,
        initial_balance: Money,
    ) -> Result<(), PaymentError> {
        if initial_balance.currency() != self.currency {
            return Err(PaymentError::CurrencyMismatch {
                expected: self.currency,
                actual: initial_balance.currency(),
            });
        }
        self.accounts.insert(account, initial_balance);
        Ok(())
    }
}

impl PaymentGateway for SimulatedFaultyAiGateway {
    fn gateway_name(&self) -> &'static str {
        match self.fault_mode {
            FaultMode::Healthy => "AiGateway(Healthy)",
            FaultMode::WrongErrorVariantOnMissingAccount => "AiGateway(WrongErrorVariant)",
            FaultMode::OffByOneExactBalanceRejected => "AiGateway(OffByOneBoundary)",
            FaultMode::ForgotToDebitBalance => "AiGateway(ForgotToDebit)",
            FaultMode::IgnoreCurrencyMismatch => "AiGateway(IgnoreCurrency)",
            FaultMode::BrokenIdempotencyDoubleDebit => "AiGateway(DoubleDebit)",
        }
    }

    fn supported_currency(&self) -> Currency {
        self.currency
    }

    fn fee_bps(&self) -> u16 {
        self.fee_bps
    }

    fn balance_of(&self, account: &AccountId) -> Option<Money> {
        self.accounts.get(account).copied()
    }

    fn charge(
        &mut self,
        account: &AccountId,
        amount: Money,
        idempotency_key: &IdempotencyKey,
    ) -> Result<TransactionId, PaymentError> {
        if self.fault_mode != FaultMode::IgnoreCurrencyMismatch
            && amount.currency() != self.currency
        {
            return Err(PaymentError::CurrencyMismatch {
                expected: self.currency,
                actual: amount.currency(),
            });
        }

        if self.fault_mode != FaultMode::BrokenIdempotencyDoubleDebit
            && let Some((prev_acc, prev_amt, prev_tx)) = self.idempotency_log.get(idempotency_key)
        {
            if prev_acc == account && *prev_amt == amount {
                return Ok(prev_tx.clone());
            }
            return Err(PaymentError::DuplicateIdempotency {
                key: idempotency_key.as_str().to_string(),
                existing_tx: prev_tx.as_str().to_string(),
            });
        }

        let Some(&balance) = self.accounts.get(account) else {
            if self.fault_mode == FaultMode::WrongErrorVariantOnMissingAccount {
                // Ảo giác AI: trả nhầm NetworkTimeout cho tài khoản không tồn tại!
                return Err(PaymentError::NetworkTimeout {
                    gateway: "AiGateway".to_string(),
                    timeout_ms: 500,
                });
            }
            return Err(PaymentError::InvalidAccount(format!(
                "không tìm thấy '{}'",
                account
            )));
        };

        let fee = amount.apply_fee_bps(self.fee_bps)?;
        let total_minor = amount
            .amount_minor()
            .checked_add(fee.amount_minor())
            .ok_or(PaymentError::ArithmeticOverflow)?;

        let insufficient = if self.fault_mode == FaultMode::OffByOneExactBalanceRejected {
            // Ảo giác AI: dùng `<=` thay vì `<`, từ chối oan giao dịch vừa khít số dư!
            balance.amount_minor() <= total_minor
        } else {
            balance.amount_minor() < total_minor
        };

        if insufficient {
            return Err(PaymentError::InsufficientFunds {
                available: balance.amount_minor(),
                required: total_minor,
                currency: self.currency,
            });
        }

        if self.fault_mode != FaultMode::ForgotToDebitBalance {
            let remaining = balance.amount_minor() - total_minor;
            self.accounts
                .insert(account.clone(), Money::new(remaining, self.currency));
        }

        let seq = self.next_seq;
        self.next_seq += 1;
        let tx = TransactionId::parse(&format!("AI-TX-{seq:04}"))?;
        self.idempotency_log.insert(
            idempotency_key.clone(),
            (account.clone(), amount, tx.clone()),
        );
        Ok(tx)
    }
}

/// Kết quả kiểm tra một bất biến kiến trúc trên cổng thanh toán.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvariantCheck {
    pub rule: &'static str,
    pub passed: bool,
    pub detail: String,
}

/// Báo cáo tổng hợp mức độ tuân thủ hợp đồng của một implementation `PaymentGateway`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConformanceReport {
    pub gateway_name: &'static str,
    pub checks: Vec<InvariantCheck>,
}

impl ConformanceReport {
    pub fn passed_count(&self) -> usize {
        self.checks.iter().filter(|c| c.passed).count()
    }

    pub fn failed_count(&self) -> usize {
        self.checks.iter().filter(|c| !c.passed).count()
    }

    pub fn is_compliant(&self) -> bool {
        self.checks.iter().all(|c| c.passed)
    }

    pub fn failed_rules(&self) -> Vec<&'static str> {
        self.checks
            .iter()
            .filter(|c| !c.passed)
            .map(|c| c.rule)
            .collect()
    }
}

/// Bộ kiểm định hợp đồng hành vi (Contract Conformance Suite):
/// kiểm chứng 6 bất biến ngữ nghĩa mà trình biên dịch `rustc` không thể tự kiểm tra.
pub fn verify_gateway_contract<G, F>(mut make_gateway: F) -> ConformanceReport
where
    G: PaymentGateway,
    F: FnMut(Currency, u16, &AccountId, Money) -> G,
{
    let acc = AccountId::parse("ACC-AUDIT-01").expect("tài khoản kiểm định hợp lệ");
    let missing_acc = AccountId::parse("ACC-UNKNOWN-99").expect("tài khoản lạ hợp lệ");
    let mut checks = Vec::new();

    // Bất biến 1: Biên chính xác số dư (balance == amount + fee -> phải thành công & còn 0).
    let mut gw_exact = make_gateway(Currency::Usd, 0, &acc, Money::new(10_000, Currency::Usd));
    let k1 = IdempotencyKey::parse("KEY-EXACT-01").expect("khóa hợp lệ");
    let res1 = gw_exact.charge(&acc, Money::new(10_000, Currency::Usd), &k1);
    let bal1 = gw_exact.balance_of(&acc).map(|m| m.amount_minor());
    let pass1 = res1.is_ok() && bal1 == Some(0);
    checks.push(InvariantCheck {
        rule: "exact_balance_boundary",
        passed: pass1,
        detail: format!("res={res1:?}, balance_after={bal1:?}"),
    });

    // Bất biến 2: Vượt hạn mức đúng 1 đơn vị -> phải trả InsufficientFunds và bảo toàn số dư.
    let mut gw_over = make_gateway(Currency::Usd, 0, &acc, Money::new(10_000, Currency::Usd));
    let k2 = IdempotencyKey::parse("KEY-OVER-01").expect("khóa hợp lệ");
    let res2 = gw_over.charge(&acc, Money::new(10_001, Currency::Usd), &k2);
    let bal2 = gw_over.balance_of(&acc).map(|m| m.amount_minor());
    let pass2 = matches!(
        res2,
        Err(PaymentError::InsufficientFunds {
            available: 10_000,
            required: 10_001,
            currency: Currency::Usd
        })
    ) && bal2 == Some(10_000);
    checks.push(InvariantCheck {
        rule: "insufficient_funds_rollback",
        passed: pass2,
        detail: format!("res={res2:?}, balance_after={bal2:?}"),
    });

    // Bất biến 3: Tài khoản không tồn tại -> phải báo InvalidAccount (không giả mạo NetworkTimeout).
    let mut gw_missing = make_gateway(Currency::Usd, 100, &acc, Money::new(50_000, Currency::Usd));
    let k3 = IdempotencyKey::parse("KEY-MISSING-01").expect("khóa hợp lệ");
    let res3 = gw_missing.charge(&missing_acc, Money::new(1_000, Currency::Usd), &k3);
    let pass3 = matches!(res3, Err(PaymentError::InvalidAccount(_)));
    checks.push(InvariantCheck {
        rule: "missing_account_classification",
        passed: pass3,
        detail: format!("res={res3:?}"),
    });

    // Bất biến 4: Sai loại tiền tệ -> phải báo CurrencyMismatch và giữ nguyên số dư.
    let mut gw_cur = make_gateway(Currency::Usd, 0, &acc, Money::new(20_000, Currency::Usd));
    let k4 = IdempotencyKey::parse("KEY-CURR-01").expect("khóa hợp lệ");
    let res4 = gw_cur.charge(&acc, Money::new(1_000, Currency::Vnd), &k4);
    let bal4 = gw_cur.balance_of(&acc).map(|m| m.amount_minor());
    let pass4 = matches!(
        res4,
        Err(PaymentError::CurrencyMismatch {
            expected: Currency::Usd,
            actual: Currency::Vnd
        })
    ) && bal4 == Some(20_000);
    checks.push(InvariantCheck {
        rule: "currency_isolation",
        passed: pass4,
        detail: format!("res={res4:?}, balance_after={bal4:?}"),
    });

    // Bất biến 5: Bảo toàn tiền tệ với phí 250 bps (2.5%): 10_000 + 250 = 10_250 trừ đúng vào số dư.
    let mut gw_cons = make_gateway(Currency::Usd, 250, &acc, Money::new(50_000, Currency::Usd));
    let k5 = IdempotencyKey::parse("KEY-CONS-01").expect("khóa hợp lệ");
    let res5 = gw_cons.charge(&acc, Money::new(10_000, Currency::Usd), &k5);
    let bal5 = gw_cons.balance_of(&acc).map(|m| m.amount_minor());
    let pass5 = res5.is_ok() && bal5 == Some(39_750);
    checks.push(InvariantCheck {
        rule: "conservation_of_money",
        passed: pass5,
        detail: format!("res={res5:?}, balance_after={bal5:?} (kỳ vọng 39750)"),
    });

    // Bất biến 6: Lũy đẳng — gọi lại cùng khóa & cùng số tiền không trừ lần 2; khác số tiền bị chặn.
    let mut gw_idem = make_gateway(Currency::Usd, 0, &acc, Money::new(50_000, Currency::Usd));
    let k6 = IdempotencyKey::parse("KEY-IDEM-01").expect("khóa hợp lệ");
    let tx_first = gw_idem.charge(&acc, Money::new(10_000, Currency::Usd), &k6);
    let tx_replay = gw_idem.charge(&acc, Money::new(10_000, Currency::Usd), &k6);
    let tx_conflict = gw_idem.charge(&acc, Money::new(12_000, Currency::Usd), &k6);
    let bal6 = gw_idem.balance_of(&acc).map(|m| m.amount_minor());
    let pass6 = tx_first.is_ok()
        && tx_first == tx_replay
        && matches!(tx_conflict, Err(PaymentError::DuplicateIdempotency { .. }))
        && bal6 == Some(40_000);
    checks.push(InvariantCheck {
        rule: "idempotent_replay_and_conflict",
        passed: pass6,
        detail: format!(
            "first={tx_first:?}, replay={tx_replay:?}, conflict={tx_conflict:?}, bal={bal6:?}"
        ),
    });

    ConformanceReport {
        gateway_name: gw_exact.gateway_name(),
        checks,
    }
}

fn main() {
    println!("=== CHƯƠNG 43: TƯ DUY VIBE CODING — KIẾN TRÚC HỢP ĐỒNG GIAO ƯỚC ===");

    // 1. Chứng minh lý do chọn số nguyên minor units thay cho f64 trong hợp đồng tài chính.
    let (f64_dollars, truncated_cents, exact_cents) = simulate_f64_vs_integer_cents(10, 1_000);
    println!(
        "[1] Cộng 1_000 lần 0.10 USD: f64={f64_dollars:.15} USD (cắt thành {truncated_cents} cents) vs exact={exact_cents} cents"
    );

    // 2. Parse, Don't Validate ở biên hệ thống.
    let acc_an = AccountId::parse("ACC-AN-888").expect("mã tài khoản hợp lệ");
    let acc_binh = AccountId::parse("ACC-BINH-999").expect("mã tài khoản hợp lệ");
    let key_1 = IdempotencyKey::parse("ORD-101-ATTEMPT-1").expect("khóa hợp lệ");
    let key_2 = IdempotencyKey::parse("ORD-102-ATTEMPT-1").expect("khóa hợp lệ");

    // 3. Dựng cổng thanh toán chuẩn mực (phí 200 bps = 2%).
    let mut gateway =
        LedgerBankingGateway::new("VietLedger-Core", Currency::Usd, 200).expect("phí hợp lệ");
    gateway
        .open_account(acc_an.clone(), Money::new(50_000, Currency::Usd))
        .expect("mở tài khoản An");
    gateway
        .open_account(acc_binh.clone(), Money::new(20_000, Currency::Usd))
        .expect("mở tài khoản Bình");
    gateway.set_forced_transient_failures(&acc_an, 1);

    let mut order_1 = Order::try_new(101, "Nguyễn Văn An", Money::new(30_000, Currency::Usd))
        .expect("đơn 101 hợp lệ");
    let mut order_2 = Order::try_new(102, "Trần Thị Bình", Money::new(40_000, Currency::Usd))
        .expect("đơn 102 hợp lệ");

    {
        let mut processor = OrderProcessor::new(&mut gateway);

        // Lần 1 gặp NetworkTimeout có thể thử lại an toàn bằng cùng IdempotencyKey.
        let attempt_1 = processor.checkout(&mut order_1, &acc_an, &key_1);
        assert!(matches!(
            attempt_1,
            Err(PaymentError::NetworkTimeout { .. })
        ));
        println!(
            "[2] Đơn #101 lần 1 tạm lỗi mạng (có thể thử lại): trạng thái = {}",
            order_1.status().phase_name()
        );

        let attempt_2 = processor.checkout(&mut order_1, &acc_an, &key_1);
        let receipt = attempt_2.expect("lần thử lại phải thành công");
        println!(
            "[3] Đơn #101 thử lại thành công: tx={}, trừ={} (gốc={}, phí={})",
            receipt.transaction_id,
            receipt.total_debited,
            receipt.order_amount,
            receipt.fee_charged
        );

        // Đơn #102 vượt số dư bị từ chối rõ ràng và không thể trừ tiền.
        let err_2 = processor
            .checkout(&mut order_2, &acc_binh, &key_2)
            .unwrap_err();
        println!("[4] Đơn #102 bị từ chối hợp lệ: {err_2}");
        println!(
            "[5] Tổng số sự kiện kiểm toán trên processor: {}",
            processor.audit_log().len()
        );
    }

    println!(
        "[6] Số dư còn lại của An: {:?}, tổng tiền đã quyết toán: {} cents",
        gateway.balance_of(&acc_an),
        gateway.total_settled_minor().expect("không tràn")
    );

    // 4. Chạy bộ kiểm định hợp đồng phát hiện ảo giác ngữ nghĩa của AI.
    let clean_report = verify_gateway_contract(|currency, fee_bps, acc, bal| {
        let mut gw = LedgerBankingGateway::new("VietLedger-Clean", currency, fee_bps)
            .expect("cấu hình hợp lệ");
        gw.open_account(acc.clone(), bal).expect("mở tài khoản");
        gw
    });
    assert!(clean_report.is_compliant());
    println!(
        "[7] Kiểm định {}: {}/{} bất biến ĐẠT",
        clean_report.gateway_name,
        clean_report.passed_count(),
        clean_report.checks.len()
    );

    let faulty_report = verify_gateway_contract(|currency, fee_bps, acc, bal| {
        let mut gw = SimulatedFaultyAiGateway::new(
            currency,
            fee_bps,
            FaultMode::OffByOneExactBalanceRejected,
        )
        .expect("cấu hình hợp lệ");
        gw.open_account(acc.clone(), bal).expect("mở tài khoản");
        gw
    });
    assert!(!faulty_report.is_compliant());
    println!(
        "[8] Kiểm định {}: phát hiện lỗi {:?}",
        faulty_report.gateway_name,
        faulty_report.failed_rules()
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mk_acc(raw: &str) -> AccountId {
        AccountId::parse(raw).expect("mã tài khoản test hợp lệ")
    }

    fn mk_key(raw: &str) -> IdempotencyKey {
        IdempotencyKey::parse(raw).expect("khóa test hợp lệ")
    }

    #[test]
    fn test_01_money_arithmetic_and_fee_bps_exact() {
        let price = Money::positive(10_005, Currency::Usd).unwrap();
        let fee = price.apply_fee_bps(250).unwrap(); // 10_005 * 250 / 10_000 = 250.125 -> 250
        assert_eq!(fee.amount_minor(), 250);
        let rounded_up = Money::new(10_020, Currency::Usd)
            .apply_fee_bps(250)
            .unwrap(); // 250.5 -> 251
        assert_eq!(rounded_up.amount_minor(), 251);
        let total = price.checked_add(fee).unwrap();
        assert_eq!(total.amount_minor(), 10_255);
    }

    #[test]
    fn test_02_f64_rounding_drift_vs_exact_money_cents() {
        let (f64_dollars, truncated_cents, exact_cents) = simulate_f64_vs_integer_cents(10, 1_000);
        assert_eq!(exact_cents, 10_000);
        assert_eq!(truncated_cents, 9_999, "cắt từ f64 làm rơi mất 1 cent");
        assert!((f64_dollars - 100.0).abs() > 0.0);
    }

    #[test]
    fn test_03_account_id_valid_parsing_and_normalization() {
        let acc = AccountId::parse("  ACC_VN-01  ").unwrap();
        assert_eq!(acc.as_str(), "ACC_VN-01");
        assert_eq!(acc.to_string(), "ACC_VN-01");
    }

    #[test]
    fn test_04_account_id_rejects_empty_short_long_and_bad_chars() {
        assert!(matches!(
            AccountId::parse("   "),
            Err(PaymentError::InvalidAccount(_))
        ));
        assert!(matches!(
            AccountId::parse("AB"),
            Err(PaymentError::InvalidAccount(_))
        ));
        assert!(matches!(
            AccountId::parse(&"A".repeat(33)),
            Err(PaymentError::InvalidAccount(_))
        ));
        assert!(matches!(
            AccountId::parse("ACC$01"),
            Err(PaymentError::InvalidAccount(_))
        ));
    }

    #[test]
    fn test_05_idempotency_key_rejects_short_whitespace_and_too_long() {
        assert!(matches!(
            IdempotencyKey::parse("abc"),
            Err(PaymentError::InvalidIdempotencyKey(_))
        ));
        assert!(matches!(
            IdempotencyKey::parse("KEY 01"),
            Err(PaymentError::InvalidIdempotencyKey(_))
        ));
        assert!(matches!(
            IdempotencyKey::parse(&"K".repeat(65)),
            Err(PaymentError::InvalidIdempotencyKey(_))
        ));
        assert_eq!(
            IdempotencyKey::parse("  KEY-0001  ").unwrap().as_str(),
            "KEY-0001"
        );
    }

    #[test]
    fn test_06_order_rejects_zero_id_empty_customer_or_zero_amount() {
        let valid_amt = Money::new(1_000, Currency::Vnd);
        assert!(matches!(
            Order::try_new(0, "An", valid_amt),
            Err(PaymentError::InvalidOrder(_))
        ));
        assert!(matches!(
            Order::try_new(1, "   ", valid_amt),
            Err(PaymentError::InvalidOrder(_))
        ));
        assert!(matches!(
            Order::try_new(1, "An", Money::new(0, Currency::Vnd)),
            Err(PaymentError::InvalidAmount {
                amount_minor: 0,
                ..
            })
        ));
        assert!(matches!(
            Money::positive(0, Currency::Eur),
            Err(PaymentError::InvalidAmount { .. })
        ));
    }

    #[test]
    fn test_07_money_checked_add_overflow_and_currency_mismatch() {
        let max_usd = Money::new(u64::MAX, Currency::Usd);
        let one_usd = Money::new(1, Currency::Usd);
        assert_eq!(
            max_usd.checked_add(one_usd),
            Err(PaymentError::ArithmeticOverflow)
        );
        let one_vnd = Money::new(1, Currency::Vnd);
        assert_eq!(
            max_usd.checked_add(one_vnd),
            Err(PaymentError::CurrencyMismatch {
                expected: Currency::Usd,
                actual: Currency::Vnd
            })
        );
        assert_eq!(
            one_usd.checked_sub(one_vnd),
            Err(PaymentError::CurrencyMismatch {
                expected: Currency::Usd,
                actual: Currency::Vnd
            })
        );
    }

    #[test]
    fn test_08_money_fee_bps_rejects_over_100_percent() {
        let amt = Money::new(10_000, Currency::Usd);
        assert_eq!(
            amt.apply_fee_bps(10_001),
            Err(PaymentError::InvalidFeeRate { fee_bps: 10_001 })
        );
        assert_eq!(
            LedgerBankingGateway::new("BadFee", Currency::Usd, 10_001).unwrap_err(),
            PaymentError::InvalidFeeRate { fee_bps: 10_001 }
        );
    }

    #[test]
    fn test_09_checkout_paid_updates_balance_status_and_receipt() {
        let acc = mk_acc("ACC-001");
        let mut gw = LedgerBankingGateway::new("Core", Currency::Usd, 100).unwrap(); // 1%
        gw.open_account(acc.clone(), Money::new(50_000, Currency::Usd))
            .unwrap();

        let mut order = Order::try_new(10, "  Minh  ", Money::new(10_000, Currency::Usd)).unwrap();
        assert_eq!(order.customer_name(), "Minh");
        assert_eq!(order.status(), &OrderStatus::Created);

        let mut proc = OrderProcessor::new(&mut gw);
        let receipt = proc.checkout(&mut order, &acc, &mk_key("K-0010")).unwrap();
        assert_eq!(receipt.order_id, 10);
        assert_eq!(receipt.order_amount.amount_minor(), 10_000);
        assert_eq!(receipt.fee_charged.amount_minor(), 100);
        assert_eq!(receipt.total_debited.amount_minor(), 10_100);
        assert!(matches!(order.status(), OrderStatus::Paid { .. }));
        assert!(order.status().is_terminal());
        assert_eq!(
            proc.gateway().balance_of(&acc).unwrap().amount_minor(),
            39_900
        );
    }

    #[test]
    fn test_10_exact_balance_including_fee_boundary_succeeds() {
        let acc = mk_acc("ACC-BOUNDARY");
        let mut gw = LedgerBankingGateway::new("Core", Currency::Eur, 500).unwrap(); // 5%
        // Order = 2_000, fee = 100 -> total = 2_100
        gw.open_account(acc.clone(), Money::new(2_100, Currency::Eur))
            .unwrap();
        let mut order = Order::try_new(20, "Linh", Money::new(2_000, Currency::Eur)).unwrap();
        let mut proc = OrderProcessor::new(&mut gw);
        let receipt = proc
            .checkout(&mut order, &acc, &mk_key("KEY-EXACT"))
            .unwrap();
        assert_eq!(receipt.total_debited.amount_minor(), 2_100);
        assert_eq!(gw.balance_of(&acc).unwrap().amount_minor(), 0);
    }

    #[test]
    fn test_11_insufficient_funds_with_fee_leaves_balance_unchanged() {
        let acc = mk_acc("ACC-LOW");
        let mut gw = LedgerBankingGateway::new("Core", Currency::Vnd, 200).unwrap(); // 2%
        // Order = 100_000, fee = 2_000 -> required = 102_000 > available = 101_999
        gw.open_account(acc.clone(), Money::new(101_999, Currency::Vnd))
            .unwrap();
        let mut order = Order::try_new(21, "Hải", Money::new(100_000, Currency::Vnd)).unwrap();
        let mut proc = OrderProcessor::new(&mut gw);
        let err = proc
            .checkout(&mut order, &acc, &mk_key("KEY-LOW-1"))
            .unwrap_err();
        assert_eq!(
            err,
            PaymentError::InsufficientFunds {
                available: 101_999,
                required: 102_000,
                currency: Currency::Vnd
            }
        );
        assert!(matches!(
            order.status(),
            OrderStatus::Failed {
                retryable: false,
                attempts: 1,
                ..
            }
        ));
        assert_eq!(gw.balance_of(&acc).unwrap().amount_minor(), 101_999);
    }

    #[test]
    fn test_12_unknown_account_returns_invalid_account_not_timeout() {
        let mut gw = LedgerBankingGateway::new("Core", Currency::Usd, 0).unwrap();
        let err = gw
            .charge(
                &mk_acc("ACC-GHOST"),
                Money::new(500, Currency::Usd),
                &mk_key("KEY-GHOST"),
            )
            .unwrap_err();
        assert!(matches!(err, PaymentError::InvalidAccount(_)));
        assert!(!err.is_retryable());
        assert_eq!(err.error_class(), "VALIDATION");
    }

    #[test]
    fn test_13_idempotent_replay_returns_same_tx_without_double_debit() {
        let acc = mk_acc("ACC-IDEM");
        let mut gw = LedgerBankingGateway::new("Core", Currency::Usd, 0).unwrap();
        gw.open_account(acc.clone(), Money::new(10_000, Currency::Usd))
            .unwrap();
        let key = mk_key("KEY-REPLAY-1");
        let tx1 = gw
            .charge(&acc, Money::new(4_000, Currency::Usd), &key)
            .unwrap();
        let tx2 = gw
            .charge(&acc, Money::new(4_000, Currency::Usd), &key)
            .unwrap();
        assert_eq!(tx1, tx2);
        assert_eq!(gw.balance_of(&acc).unwrap().amount_minor(), 6_000);
        assert_eq!(gw.audit_trail().len(), 1);
    }

    #[test]
    fn test_14_duplicate_idempotency_key_with_different_amount_rejected() {
        let acc = mk_acc("ACC-IDEM-2");
        let mut gw = LedgerBankingGateway::new("Core", Currency::Usd, 0).unwrap();
        gw.open_account(acc.clone(), Money::new(10_000, Currency::Usd))
            .unwrap();
        let key = mk_key("KEY-CONFLICT");
        let tx1 = gw
            .charge(&acc, Money::new(2_000, Currency::Usd), &key)
            .unwrap();
        let err = gw
            .charge(&acc, Money::new(3_000, Currency::Usd), &key)
            .unwrap_err();
        assert_eq!(
            err,
            PaymentError::DuplicateIdempotency {
                key: "KEY-CONFLICT".to_string(),
                existing_tx: tx1.as_str().to_string(),
            }
        );
        assert_eq!(gw.balance_of(&acc).unwrap().amount_minor(), 8_000);
    }

    #[test]
    fn test_15_retryable_network_timeout_allows_subsequent_retry_success() {
        let acc = mk_acc("ACC-RETRY");
        let mut gw = LedgerBankingGateway::new("Core", Currency::Usd, 0).unwrap();
        gw.open_account(acc.clone(), Money::new(10_000, Currency::Usd))
            .unwrap();
        gw.set_forced_transient_failures(&acc, 2);

        let mut order = Order::try_new(30, "Lan", Money::new(3_500, Currency::Usd)).unwrap();
        let key = mk_key("KEY-RETRY-30");
        let mut proc = OrderProcessor::new(&mut gw);

        let e1 = proc.checkout(&mut order, &acc, &key).unwrap_err();
        assert!(e1.is_retryable());
        assert_eq!(order.status().attempts(), 1);
        assert!(!order.status().is_terminal());

        let e2 = proc.checkout(&mut order, &acc, &key).unwrap_err();
        assert!(e2.is_retryable());
        assert_eq!(order.status().attempts(), 2);

        let receipt = proc.checkout(&mut order, &acc, &key).unwrap();
        assert_eq!(receipt.order_amount.amount_minor(), 3_500);
        assert_eq!(order.checkout_attempts(), 3);
        assert_eq!(order.status().attempts(), 3);
        assert!(order.status().is_terminal());
        assert_eq!(gw.balance_of(&acc).unwrap().amount_minor(), 6_500);
    }

    #[test]
    fn test_16_checkout_rejects_already_paid_order_without_touching_gateway() {
        let acc = mk_acc("ACC-ONCE");
        let mut gw = LedgerBankingGateway::new("Core", Currency::Usd, 0).unwrap();
        gw.open_account(acc.clone(), Money::new(10_000, Currency::Usd))
            .unwrap();
        let mut order = Order::try_new(31, "Nam", Money::new(2_500, Currency::Usd)).unwrap();
        let mut proc = OrderProcessor::new(&mut gw);

        proc.checkout(&mut order, &acc, &mk_key("KEY-31-A"))
            .unwrap();
        let err = proc
            .checkout(&mut order, &acc, &mk_key("KEY-31-B"))
            .unwrap_err();
        assert_eq!(
            err,
            PaymentError::InvalidStateTransition {
                order_id: 31,
                current_phase: "Paid"
            }
        );
        assert_eq!(proc.audit_log().len(), 1);
        assert_eq!(gw.balance_of(&acc).unwrap().amount_minor(), 7_500);
    }

    #[test]
    fn test_17_non_retryable_failure_blocks_blind_retry() {
        let acc = mk_acc("ACC-EXP");
        let mut gw = LedgerBankingGateway::new("Core", Currency::Usd, 0).unwrap();
        gw.open_account(acc.clone(), Money::new(10_000, Currency::Usd))
            .unwrap();
        gw.mark_card_expired(&acc, 2024, 11);

        let mut order = Order::try_new(32, "Hùng", Money::new(1_000, Currency::Usd)).unwrap();
        let mut proc = OrderProcessor::new(&mut gw);
        let err1 = proc
            .checkout(&mut order, &acc, &mk_key("KEY-32-A"))
            .unwrap_err();
        assert_eq!(
            err1,
            PaymentError::CardExpired {
                year: 2024,
                month: 11
            }
        );
        assert!(order.status().is_terminal());

        let err2 = proc
            .checkout(&mut order, &acc, &mk_key("KEY-32-B"))
            .unwrap_err();
        assert_eq!(
            err2,
            PaymentError::InvalidStateTransition {
                order_id: 32,
                current_phase: "Failed(Terminal)"
            }
        );
    }

    #[test]
    fn test_18_duplicate_account_registration_and_currency_mismatch_blocked() {
        let acc = mk_acc("ACC-DUP");
        let mut gw = LedgerBankingGateway::new("Core", Currency::Usd, 0).unwrap();
        gw.open_account(acc.clone(), Money::new(1_000, Currency::Usd))
            .unwrap();
        assert!(matches!(
            gw.open_account(acc.clone(), Money::new(2_000, Currency::Usd)),
            Err(PaymentError::InvalidAccount(_))
        ));
        assert!(matches!(
            gw.open_account(mk_acc("ACC-VND"), Money::new(2_000, Currency::Vnd)),
            Err(PaymentError::CurrencyMismatch {
                expected: Currency::Usd,
                actual: Currency::Vnd
            })
        ));
    }

    #[test]
    fn test_19_processor_audit_log_and_ledger_conservation_invariant() {
        let a1 = mk_acc("ACC-A1");
        let a2 = mk_acc("ACC-A2");
        let mut gw = LedgerBankingGateway::new("Core", Currency::Usd, 250).unwrap(); // 2.5%
        gw.open_account(a1.clone(), Money::new(20_000, Currency::Usd))
            .unwrap();
        gw.open_account(a2.clone(), Money::new(500, Currency::Usd))
            .unwrap();

        let mut o1 = Order::try_new(1, "A", Money::new(4_000, Currency::Usd)).unwrap();
        let mut o2 = Order::try_new(2, "B", Money::new(1_000, Currency::Usd)).unwrap();
        let mut proc = OrderProcessor::new(&mut gw);

        proc.checkout(&mut o1, &a1, &mk_key("K-A1")).unwrap();
        assert!(proc.checkout(&mut o2, &a2, &mk_key("K-A2")).is_err());

        assert_eq!(proc.audit_log().len(), 2);
        assert_eq!(proc.audit_log()[0].sequence, 1);
        assert!(proc.audit_log()[0].outcome.starts_with("PAID:"));
        assert!(
            proc.audit_log()[1]
                .outcome
                .starts_with("FAILED:BUSINESS_RULE:")
        );

        let total_settled = gw.total_settled_minor().unwrap();
        let remaining_sum =
            gw.balance_of(&a1).unwrap().amount_minor() + gw.balance_of(&a2).unwrap().amount_minor();
        assert_eq!(total_settled, 4_100);
        assert_eq!(total_settled + remaining_sum, 20_500);
    }

    #[test]
    fn test_20_conformance_suite_passes_100_percent_on_ledger_banking_gateway() {
        let report = verify_gateway_contract(|currency, fee_bps, acc, bal| {
            let mut gw = LedgerBankingGateway::new("VietLedger-Test", currency, fee_bps).unwrap();
            gw.open_account(acc.clone(), bal).unwrap();
            gw
        });
        assert!(report.is_compliant(), "báo cáo lỗi: {:?}", report.checks);
        assert_eq!(report.passed_count(), 6);
        assert_eq!(report.failed_count(), 0);
    }

    #[test]
    fn test_21_conformance_suite_catches_wrong_error_variant_hallucination() {
        let report = verify_gateway_contract(|currency, fee_bps, acc, bal| {
            let mut gw = SimulatedFaultyAiGateway::new(
                currency,
                fee_bps,
                FaultMode::WrongErrorVariantOnMissingAccount,
            )
            .unwrap();
            gw.open_account(acc.clone(), bal).unwrap();
            gw
        });
        assert!(!report.is_compliant());
        assert_eq!(
            report.failed_rules(),
            vec!["missing_account_classification"]
        );
    }

    #[test]
    fn test_22_conformance_suite_catches_off_by_one_boundary_bug() {
        let report = verify_gateway_contract(|currency, fee_bps, acc, bal| {
            let mut gw = SimulatedFaultyAiGateway::new(
                currency,
                fee_bps,
                FaultMode::OffByOneExactBalanceRejected,
            )
            .unwrap();
            gw.open_account(acc.clone(), bal).unwrap();
            gw
        });
        assert!(!report.is_compliant());
        assert_eq!(report.failed_rules(), vec!["exact_balance_boundary"]);
    }

    #[test]
    fn test_23_conformance_suite_catches_missing_debit_conservation_bug() {
        let report = verify_gateway_contract(|currency, fee_bps, acc, bal| {
            let mut gw =
                SimulatedFaultyAiGateway::new(currency, fee_bps, FaultMode::ForgotToDebitBalance)
                    .unwrap();
            gw.open_account(acc.clone(), bal).unwrap();
            gw
        });
        assert!(!report.is_compliant());
        assert_eq!(
            report.failed_rules(),
            vec![
                "exact_balance_boundary",
                "conservation_of_money",
                "idempotent_replay_and_conflict",
            ]
        );
    }

    #[test]
    fn test_24_conformance_suite_catches_ignored_currency_mismatch_bug() {
        let report = verify_gateway_contract(|currency, fee_bps, acc, bal| {
            let mut gw =
                SimulatedFaultyAiGateway::new(currency, fee_bps, FaultMode::IgnoreCurrencyMismatch)
                    .unwrap();
            gw.open_account(acc.clone(), bal).unwrap();
            gw
        });
        assert!(!report.is_compliant());
        assert_eq!(report.failed_rules(), vec!["currency_isolation"]);
    }

    #[test]
    fn test_25_conformance_suite_catches_broken_idempotency_double_debit() {
        let report = verify_gateway_contract(|currency, fee_bps, acc, bal| {
            let mut gw = SimulatedFaultyAiGateway::new(
                currency,
                fee_bps,
                FaultMode::BrokenIdempotencyDoubleDebit,
            )
            .unwrap();
            gw.open_account(acc.clone(), bal).unwrap();
            gw
        });
        assert!(!report.is_compliant());
        assert_eq!(
            report.failed_rules(),
            vec!["idempotent_replay_and_conflict"]
        );
    }
}
