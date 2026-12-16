#![forbid(unsafe_code)]

//! Chương 11: Xử lý lỗi chuyên nghiệp trong Rust 2024 — `panic!` (Stack Unwinding & Boundary Isolation)
//! vs `Result<T, E>`, toán tử lan truyền lỗi `?`, cầu chuyển đổi `From::from`, chuỗi nhân quả
//! `std::error::Error::source()`, xử lý lô nguyên tử/phân tách, và tối ưu bố cục bộ nhớ `Result`.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;
use std::io::Read;
use std::mem::size_of;
use std::num::{NonZeroU8, NonZeroU64, ParseIntError};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;

/// Điểm gốc tính phí theo basis points (10_000 bps = 100%).
pub const MAX_FEE_BPS: u16 = 10_000;

/// Lỗi nghiệp vụ thanh toán tài chính được mô hình hóa tường minh bằng kiểu tổng (`enum`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaymentError {
    /// Số tiền nhập vào không hợp lệ (rỗng, không phải số nguyên dương, hoặc vượt `u64`).
    InvalidAmount(String),
    /// Tài khoản đang bị phong tỏa an ninh.
    AccountLocked,
    /// Số dư hiện tại nhỏ hơn số tiền yêu cầu rút.
    InsufficientBalance { balance: u64, requested: u64 },
    /// Giao dịch vượt hạn mức tối đa cho mỗi lần thực hiện theo cấu hình cổng thanh toán.
    ExceedsSingleLimit { limit: u64, requested: u64 },
    /// Phép cộng số dư gây tràn ngưỡng `u64::MAX`.
    OverflowBalance { current: u64, delta: u64 },
}

impl fmt::Display for PaymentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidAmount(msg) => write!(f, "Số tiền không hợp lệ: {msg}"),
            Self::AccountLocked => {
                write!(f, "Tài khoản đang bị khóa do vi phạm an ninh")
            }
            Self::InsufficientBalance { balance, requested } => {
                write!(
                    f,
                    "Số dư không đủ (Hiện có: {balance} VND, Yêu cầu rút: {requested} VND)"
                )
            }
            Self::ExceedsSingleLimit { limit, requested } => {
                write!(f, "Giao dịch {requested} VND vượt hạn mức đơn {limit} VND")
            }
            Self::OverflowBalance { current, delta } => {
                write!(f, "Tràn số dư khi cộng {delta} VND vào {current} VND")
            }
        }
    }
}

impl Error for PaymentError {}

/// Lỗi phát sinh khi nạp và kiểm chứng cấu hình cổng thanh toán từ luồng I/O.
#[derive(Debug)]
pub enum ConfigError {
    /// Lỗi I/O từ luồng đọc cấu hình (bọc nguyên `std::io::Error` để giữ `source()`).
    Io(std::io::Error),
    /// Thiếu trường cấu hình bắt buộc.
    MissingField(&'static str),
    /// Giá trị trường không phân tích được sang số nguyên (giữ nguyên `ParseIntError`).
    InvalidNumber {
        field: &'static str,
        source: ParseIntError,
    },
    /// Giá trị vi phạm miền ràng buộc nghiệp vụ.
    InvalidField { field: &'static str, detail: String },
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(_) => write!(f, "Lỗi I/O khi đọc cấu hình"),
            Self::MissingField(field) => write!(f, "Thiếu trường cấu hình bắt buộc '{field}'"),
            Self::InvalidNumber { field, .. } => {
                write!(f, "Trường '{field}' không phải số nguyên hợp lệ")
            }
            Self::InvalidField { field, detail } => {
                write!(f, "Giá trị trường '{field}' không hợp lệ: {detail}")
            }
        }
    }
}

impl Error for ConfigError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io(err) => Some(err),
            Self::InvalidNumber { source, .. } => Some(source),
            Self::MissingField(_) | Self::InvalidField { .. } => None,
        }
    }
}

impl From<std::io::Error> for ConfigError {
    fn from(err: std::io::Error) -> Self {
        Self::Io(err)
    }
}

/// Kiểu lỗi thống nhất cấp ứng dụng của cổng thanh toán, gom lỗi cấu hình, lỗi thanh toán và lỗi lô.
#[derive(Debug)]
pub enum GatewayError {
    /// Lỗi tầng nạp cấu hình.
    Config(ConfigError),
    /// Lỗi nghiệp vụ thanh toán.
    Payment(PaymentError),
    /// Tài khoản không tồn tại trong sổ cái.
    UnknownAccount(String),
    /// Hệ thống đang ở chế độ bảo trì — từ chối ghi giao dịch mới.
    MaintenanceMode,
    /// Giao dịch tại vị trí `index` trong lô thất bại, kéo theo hủy toàn bộ lô nguyên tử.
    BatchFailed {
        index: usize,
        account_id: String,
        source: PaymentError,
    },
}

impl fmt::Display for GatewayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Config(_) => write!(f, "Lỗi cấu hình cổng thanh toán"),
            Self::Payment(_) => write!(f, "Lỗi giao dịch thanh toán"),
            Self::UnknownAccount(id) => write!(f, "Không tìm thấy tài khoản '{id}'"),
            Self::MaintenanceMode => {
                write!(f, "Cổng thanh toán đang bảo trì, tạm ngưng nhận lệnh")
            }
            Self::BatchFailed {
                index, account_id, ..
            } => {
                write!(
                    f,
                    "Lô giao dịch bị hủy tại mục #{index} (tài khoản '{account_id}')"
                )
            }
        }
    }
}

impl Error for GatewayError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Config(err) => Some(err),
            Self::Payment(err) => Some(err),
            Self::BatchFailed { source, .. } => Some(source),
            Self::UnknownAccount(_) | Self::MaintenanceMode => None,
        }
    }
}

impl From<ConfigError> for GatewayError {
    fn from(err: ConfigError) -> Self {
        Self::Config(err)
    }
}

impl From<PaymentError> for GatewayError {
    fn from(err: PaymentError) -> Self {
        Self::Payment(err)
    }
}

impl From<std::io::Error> for GatewayError {
    fn from(err: std::io::Error) -> Self {
        Self::Config(ConfigError::Io(err))
    }
}

/// Cấu hình vận hành cổng thanh toán với bất biến `max_single_tx > 0` và `daily_fee_bps <= 10_000`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GatewayConfig {
    pub max_single_tx: u64,
    pub daily_fee_bps: u16,
    pub maintenance_mode: bool,
}

impl Default for GatewayConfig {
    fn default() -> Self {
        Self::safe_default()
    }
}

impl GatewayConfig {
    /// Cấu hình dự phòng an toàn khi tệp cấu hình ngoài bị hỏng (tránh `.unwrap()` gây sập dịch vụ).
    pub const fn safe_default() -> Self {
        Self {
            max_single_tx: 50_000_000,
            daily_fee_bps: 25,
            maintenance_mode: false,
        }
    }

    /// Đọc và kiểm chứng cấu hình từ mọi nguồn cài đặt `std::io::Read` bằng toán tử `?`.
    pub fn parse_from_reader<R: Read>(mut reader: R) -> Result<Self, ConfigError> {
        let mut raw = String::new();
        reader.read_to_string(&mut raw)?;

        let mut max_single_tx: Option<u64> = None;
        let mut daily_fee_bps: Option<u16> = None;
        let mut maintenance_mode: Option<bool> = None;

        for (line_idx, raw_line) in raw.lines().enumerate() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (key, value) = line
                .split_once('=')
                .ok_or_else(|| ConfigError::InvalidField {
                    field: "syntax",
                    detail: format!("Dòng {} thiếu dấu '=': '{line}'", line_idx + 1),
                })?;
            let key = key.trim();
            let value = value.trim();

            match key {
                "max_single_tx" => {
                    let parsed =
                        value
                            .parse::<u64>()
                            .map_err(|source| ConfigError::InvalidNumber {
                                field: "max_single_tx",
                                source,
                            })?;
                    if parsed == 0 {
                        return Err(ConfigError::InvalidField {
                            field: "max_single_tx",
                            detail: String::from("hạn mức giao dịch phải lớn hơn 0"),
                        });
                    }
                    max_single_tx = Some(parsed);
                }
                "daily_fee_bps" => {
                    let parsed =
                        value
                            .parse::<u16>()
                            .map_err(|source| ConfigError::InvalidNumber {
                                field: "daily_fee_bps",
                                source,
                            })?;
                    if parsed > MAX_FEE_BPS {
                        return Err(ConfigError::InvalidField {
                            field: "daily_fee_bps",
                            detail: format!("phí {parsed} bps vượt ngưỡng {MAX_FEE_BPS} bps"),
                        });
                    }
                    daily_fee_bps = Some(parsed);
                }
                "maintenance_mode" => {
                    let parsed = match value {
                        "true" => true,
                        "false" => false,
                        _ => {
                            return Err(ConfigError::InvalidField {
                                field: "maintenance_mode",
                                detail: format!("chỉ chấp nhận true/false, nhận '{value}'"),
                            });
                        }
                    };
                    maintenance_mode = Some(parsed);
                }
                unknown => {
                    return Err(ConfigError::InvalidField {
                        field: "unknown_key",
                        detail: format!("khóa không được hỗ trợ '{unknown}'"),
                    });
                }
            }
        }

        let max_single_tx = max_single_tx.ok_or(ConfigError::MissingField("max_single_tx"))?;
        let daily_fee_bps = daily_fee_bps.ok_or(ConfigError::MissingField("daily_fee_bps"))?;
        let maintenance_mode = maintenance_mode.unwrap_or(false);

        Ok(Self {
            max_single_tx,
            daily_fee_bps,
            maintenance_mode,
        })
    }

    /// Nạp cấu hình với cơ chế hạ cấp êm đẹp: nếu luồng ngoài hỏng, trả về `safe_default()` kèm cảnh báo.
    pub fn load_with_fallback<R: Read>(reader: R) -> (Self, Option<ConfigError>) {
        match Self::parse_from_reader(reader) {
            Ok(cfg) => (cfg, None),
            Err(err) => (Self::safe_default(), Some(err)),
        }
    }
}

/// Kiểm tra và phân tích chuỗi số tiền nguyên dương (đơn vị VND).
pub fn parse_amount(input: &str) -> Result<u64, PaymentError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Err(PaymentError::InvalidAmount(String::from(
            "Chuỗi số tiền không được để trống",
        )));
    }

    let amount: u64 = trimmed.parse().map_err(|_| {
        PaymentError::InvalidAmount(format!("'{trimmed}' không phải số nguyên không âm hợp lệ"))
    })?;

    if amount == 0 {
        return Err(PaymentError::InvalidAmount(String::from(
            "Số tiền phải lớn hơn 0",
        )));
    }

    Ok(amount)
}

/// Thực hiện rút tiền độc lập: kiểm tra khóa tài khoản, phân tích số tiền bằng `?` và trừ an toàn.
pub fn withdraw(
    input: &str,
    current_balance: u64,
    is_account_active: bool,
) -> Result<u64, PaymentError> {
    if !is_account_active {
        return Err(PaymentError::AccountLocked);
    }

    let amount = parse_amount(input)?;

    if amount > current_balance {
        return Err(PaymentError::InsufficientBalance {
            balance: current_balance,
            requested: amount,
        });
    }

    Ok(current_balance - amount)
}

/// Thực hiện nạp tiền an toàn chống tràn `u64`.
pub fn deposit(
    input: &str,
    current_balance: u64,
    is_account_active: bool,
) -> Result<u64, PaymentError> {
    if !is_account_active {
        return Err(PaymentError::AccountLocked);
    }

    let amount = parse_amount(input)?;
    current_balance
        .checked_add(amount)
        .ok_or(PaymentError::OverflowBalance {
            current: current_balance,
            delta: amount,
        })
}

/// Tính phí giao dịch theo bất biến nội bộ `fee_bps <= MAX_FEE_BPS`.
/// Đây là ví dụ hợp lệ cho `panic!`: bất biến này đã được `GatewayConfig` kiểm chứng ở biên ngoài;
/// nếu bị phá vỡ ở lõi trong, đó là lỗi lập trình (bug), không phải lỗi đầu vào có thể phục hồi.
pub fn compute_fee_bps_invariant(amount: u64, fee_bps: u16) -> u64 {
    assert!(
        fee_bps <= MAX_FEE_BPS,
        "Bất biến nội bộ bị phá vỡ: fee_bps ({fee_bps}) vượt {MAX_FEE_BPS}"
    );
    ((u128::from(amount) * u128::from(fee_bps)) / u128::from(MAX_FEE_BPS)) as u64
}

/// Tài khoản lưu trữ trong sổ cái cổng thanh toán.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Account {
    pub id: String,
    pub balance: u64,
    pub active: bool,
}

/// Cổng thanh toán tài chính sử dụng `BTreeMap` để bảo đảm thứ tự tất định 100%.
#[derive(Debug, Clone)]
pub struct LedgerGateway {
    config: GatewayConfig,
    accounts: BTreeMap<String, Account>,
}

/// Kết quả phân tách của xử lý lô: `(danh sách thành công, danh sách lỗi kèm chỉ số)`.
pub type PartitionedBatchOutcome = (Vec<(String, u64)>, Vec<(usize, String, GatewayError)>);

impl LedgerGateway {
    /// Khởi tạo cổng thanh toán với cấu hình đã kiểm chứng.
    pub fn new(config: GatewayConfig) -> Self {
        Self {
            config,
            accounts: BTreeMap::new(),
        }
    }

    /// Đăng ký hoặc cập nhật tài khoản vào sổ cái.
    pub fn register_account(&mut self, id: impl Into<String>, balance: u64, active: bool) {
        let id = id.into();
        self.accounts.insert(
            id.clone(),
            Account {
                id,
                balance,
                active,
            },
        );
    }

    /// Truy vấn bản sao chỉ đọc trạng thái tài khoản.
    pub fn account(&self, id: &str) -> Option<&Account> {
        self.accounts.get(id)
    }

    /// Tham chiếu cấu hình đang hoạt động.
    pub const fn config(&self) -> &GatewayConfig {
        &self.config
    }

    /// Xử lý một giao dịch rút tiền có kiểm tra bảo trì, hạn mức đơn và số dư.
    pub fn process_withdrawal(
        &mut self,
        account_id: &str,
        raw_amount: &str,
    ) -> Result<u64, GatewayError> {
        if self.config.maintenance_mode {
            return Err(GatewayError::MaintenanceMode);
        }

        let acc = self
            .accounts
            .get_mut(account_id)
            .ok_or_else(|| GatewayError::UnknownAccount(account_id.to_string()))?;

        if !acc.active {
            return Err(PaymentError::AccountLocked.into());
        }

        let amount = parse_amount(raw_amount)?;
        if amount > self.config.max_single_tx {
            return Err(PaymentError::ExceedsSingleLimit {
                limit: self.config.max_single_tx,
                requested: amount,
            }
            .into());
        }

        let next_balance = withdraw(raw_amount, acc.balance, acc.active)?;
        acc.balance = next_balance;
        Ok(next_balance)
    }

    /// Xử lý lô rút tiền theo nguyên tắc All-or-Nothing: thất bại một mục thì hoàn tác cả lô.
    pub fn process_batch_all_or_nothing(
        &mut self,
        requests: &[(&str, &str)],
    ) -> Result<Vec<u64>, GatewayError> {
        if self.config.maintenance_mode {
            return Err(GatewayError::MaintenanceMode);
        }

        // Chạy thử trên bản sao tạm để giữ tính nguyên tử: có lỗi thì trạng thái thật vẫn sạch sẽ.
        let mut staging = self.accounts.clone();
        let mut outcomes = Vec::with_capacity(requests.len());

        for (index, &(account_id, raw_amount)) in requests.iter().enumerate() {
            let acc = staging
                .get_mut(account_id)
                .ok_or_else(|| GatewayError::UnknownAccount(account_id.to_string()))?;

            let amount = match parse_amount(raw_amount) {
                Ok(val) => val,
                Err(source) => {
                    return Err(GatewayError::BatchFailed {
                        index,
                        account_id: account_id.to_string(),
                        source,
                    });
                }
            };

            if amount > self.config.max_single_tx {
                return Err(GatewayError::BatchFailed {
                    index,
                    account_id: account_id.to_string(),
                    source: PaymentError::ExceedsSingleLimit {
                        limit: self.config.max_single_tx,
                        requested: amount,
                    },
                });
            }

            let next_balance = withdraw(raw_amount, acc.balance, acc.active).map_err(|source| {
                GatewayError::BatchFailed {
                    index,
                    account_id: account_id.to_string(),
                    source,
                }
            })?;
            acc.balance = next_balance;
            outcomes.push(next_balance);
        }

        self.accounts = staging;
        Ok(outcomes)
    }

    /// Xử lý lô rút tiền theo chiến lược phân tách: mục hợp lệ vẫn chạy, mục lỗi được gom báo cáo.
    pub fn process_batch_partitioned(
        &mut self,
        requests: &[(&str, &str)],
    ) -> PartitionedBatchOutcome {
        let mut successes = Vec::new();
        let mut failures = Vec::new();

        for (index, &(account_id, raw_amount)) in requests.iter().enumerate() {
            match self.process_withdrawal(account_id, raw_amount) {
                Ok(new_balance) => successes.push((account_id.to_string(), new_balance)),
                Err(err) => failures.push((index, account_id.to_string(), err)),
            }
        }

        (successes, failures)
    }
}

/// Theo dõi dấu vết RAII `Drop` khi hàm thoát sớm bằng `?` hoặc khi xổ cuộn ngăn xếp (`panic!`).
pub struct DropTracer {
    label: &'static str,
    log: Rc<RefCell<Vec<&'static str>>>,
}

impl DropTracer {
    /// Tạo lính gác RAII ghi tên mình vào `log` đúng khoảnh khắc bị `Drop`.
    pub fn new(label: &'static str, log: Rc<RefCell<Vec<&'static str>>>) -> Self {
        Self { label, log }
    }
}

impl Drop for DropTracer {
    fn drop(&mut self) {
        self.log.borrow_mut().push(self.label);
    }
}

/// Chạy một tác vụ mô phỏng có thể gặp lỗi nghiệp vụ hoặc bất ngờ `panic!`, cô lập biên an toàn.
pub fn run_isolated_step(
    should_panic: bool,
    input: &str,
    log: Rc<RefCell<Vec<&'static str>>>,
) -> Result<u64, String> {
    let outcome = catch_unwind(AssertUnwindSafe(|| {
        let _outer_guard = DropTracer::new("outer_session", Rc::clone(&log));
        let _inner_guard = DropTracer::new("inner_tx_lock", Rc::clone(&log));
        if should_panic {
            panic!("Bất biến giả lập bị phá vỡ trong worker");
        }
        parse_amount(input).map_err(|e| e.to_string())
    }));

    match outcome {
        Ok(inner_res) => inner_res,
        Err(_) => Err(String::from(
            "Worker đã panic và được cô lập qua Stack Unwinding",
        )),
    }
}

/// Duyệt toàn bộ chuỗi nguyên nhân (`Error::source()`) thành chuỗi chẩn đoán dễ đọc.
pub fn format_error_chain(err: &dyn Error) -> String {
    let mut parts = vec![err.to_string()];
    let mut current = err.source();
    while let Some(cause) = current {
        parts.push(cause.to_string());
        current = cause.source();
    }
    parts.join(" -> nguyên nhân: ")
}

/// Giả lập lời gọi lấy số dư dự phòng từ máy chủ từ xa (luôn lỗi để minh họa `unwrap_or` vs `unwrap_or_else`).
pub fn fetch_balance_from_server() -> Result<u64, &'static str> {
    Err("Mất kết nối máy chủ")
}

/// Báo cáo kích thước ô nhớ (`size_of`) của `Result<T, E>` và tối ưu hóa khe trống (*Niche Optimization*).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResultLayoutReport {
    pub result_unit_u8: usize,
    pub result_unit_nonzero_u8: usize,
    pub result_ref_unit: usize,
    pub result_nonzero_u64_unit: usize,
    pub result_u64_payment_err: usize,
}

/// Đo bố cục byte thực tế của `Result<T, E>` bằng `std::mem::size_of` không dùng `unsafe`.
pub const fn inspect_result_layouts() -> ResultLayoutReport {
    ResultLayoutReport {
        result_unit_u8: size_of::<Result<(), u8>>(),
        result_unit_nonzero_u8: size_of::<Result<(), NonZeroU8>>(),
        result_ref_unit: size_of::<Result<&u64, ()>>(),
        result_nonzero_u64_unit: size_of::<Result<NonZeroU64, ()>>(),
        result_u64_payment_err: size_of::<Result<u64, PaymentError>>(),
    }
}

fn main() {
    println!("====================================================================");
    println!("   CỔNG THANH TOÁN & XỬ LÝ LỖI AN TOÀN — RUST 2024 GATEWAY LAB     ");
    println!("====================================================================");

    let cfg_text = "\
        # Cấu hình cổng thanh toán mẫu\n\
        max_single_tx = 3000000\n\
        daily_fee_bps = 50\n\
        maintenance_mode = false\n";
    let (cfg, cfg_warning) = GatewayConfig::load_with_fallback(cfg_text.as_bytes());
    println!(
        "\n[1] Nạp cấu hình: max_single_tx={} VND, fee={} bps (warning={})",
        cfg.max_single_tx,
        cfg.daily_fee_bps,
        cfg_warning.is_some()
    );

    let broken_cfg = "max_single_tx = not_a_number\n";
    let (fallback_cfg, broken_err) = GatewayConfig::load_with_fallback(broken_cfg.as_bytes());
    if let Some(err) = broken_err {
        println!(
            "[2] Cấu hình hỏng -> hạ cấp an toàn về max_single_tx={} VND | Chuỗi lỗi: {}",
            fallback_cfg.max_single_tx,
            format_error_chain(&err)
        );
    }

    let mut gateway = LedgerGateway::new(cfg);
    gateway.register_account("ACC-01", 5_000_000, true);
    gateway.register_account("ACC-02", 1_000_000, true);
    gateway.register_account("ACC-LOCKED", 2_000_000, false);

    println!("\n[3] Rút tiền đơn lẻ & kiểm tra chuỗi lỗi:");
    match gateway.process_withdrawal("ACC-01", "1500000") {
        Ok(bal) => {
            let fee = compute_fee_bps_invariant(1_500_000, gateway.config().daily_fee_bps);
            println!(
                "  -> ACC-01 rút thành công, số dư mới: {bal} VND (phí tham chiếu: {fee} VND)"
            );
        }
        Err(err) => println!("  -> Thất bại: {}", format_error_chain(&err)),
    }

    if let Err(err) = gateway.process_withdrawal("ACC-LOCKED", "100000") {
        println!(
            "  -> Tài khoản khóa bị chặn êm dịu: {}",
            format_error_chain(&err)
        );
    }

    let batch = [
        ("ACC-01", "500000"),
        ("ACC-02", "2000000"), // vượt số dư 1_000_000 -> hủy cả lô nguyên tử
    ];
    println!("\n[4] Lô All-or-Nothing (bảo toàn ACC-01 nếu ACC-02 thất bại):");
    if let Err(err) = gateway.process_batch_all_or_nothing(&batch) {
        println!("  -> {}", format_error_chain(&err));
        if let Some(acc) = gateway.account("ACC-01") {
            println!("  -> ACC-01 bảo toàn số dư: {} VND", acc.balance);
        }
    }

    let (ok_list, err_list) = gateway.process_batch_partitioned(&batch);
    println!(
        "\n[5] Lô Partitioned: {} giao dịch thành công, {} thất bại",
        ok_list.len(),
        err_list.len()
    );

    let after_dep = deposit("250000", 1_000_000, true).unwrap_or(0);
    let fallback_bal = fetch_balance_from_server().unwrap_or(0);
    println!("\n[6] Nạp tiền: {after_dep} VND | Dự phòng máy chủ: {fallback_bal} VND");

    let trace_log = Rc::new(RefCell::new(Vec::new()));
    let iso_err = run_isolated_step(false, "khong_phai_so", Rc::clone(&trace_log));
    println!(
        "[7] RAII Drop sau trả lỗi sớm: err={:?}, thứ tự Drop={:?}",
        iso_err,
        trace_log.borrow()
    );

    let layout = inspect_result_layouts();
    println!(
        "[8] Bố cục bộ nhớ Result (bytes): Result<(),u8>={}, Result<(),NonZeroU8>={}, Result<&u64,()>={}, Result<NonZeroU64,()>={}, Result<u64,PaymentError>={}",
        layout.result_unit_u8,
        layout.result_unit_nonzero_u8,
        layout.result_ref_unit,
        layout.result_nonzero_u64_unit,
        layout.result_u64_payment_err
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;

    struct FailingReader;
    impl Read for FailingReader {
        fn read(&mut self, _buf: &mut [u8]) -> io::Result<usize> {
            Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "đường ống cấu hình bị ngắt",
            ))
        }
    }

    #[test]
    fn test_01_parse_amount_valid_and_trimmed_inputs() {
        assert_eq!(parse_amount("1500000"), Ok(1_500_000));
        assert_eq!(parse_amount("  42  \n"), Ok(42));
        assert_eq!(parse_amount(&u64::MAX.to_string()), Ok(u64::MAX));
    }

    #[test]
    fn test_02_parse_amount_rejects_zero_negative_empty_and_overflow() {
        assert!(matches!(
            parse_amount(""),
            Err(PaymentError::InvalidAmount(_))
        ));
        assert!(matches!(
            parse_amount("   "),
            Err(PaymentError::InvalidAmount(_))
        ));
        assert!(matches!(
            parse_amount("0"),
            Err(PaymentError::InvalidAmount(_))
        ));
        assert!(matches!(
            parse_amount("-50"),
            Err(PaymentError::InvalidAmount(_))
        ));
        assert!(matches!(
            parse_amount("18446744073709551616"),
            Err(PaymentError::InvalidAmount(_))
        ));
    }

    #[test]
    fn test_03_withdraw_happy_path_and_exact_full_balance() {
        assert_eq!(withdraw("1500000", 5_000_000, true), Ok(3_500_000));
        assert_eq!(withdraw("5000000", 5_000_000, true), Ok(0));
    }

    #[test]
    fn test_04_withdraw_rejects_locked_account_before_parsing_amount() {
        assert_eq!(
            withdraw("không phải số", 5_000_000, false),
            Err(PaymentError::AccountLocked)
        );
    }

    #[test]
    fn test_05_withdraw_rejects_insufficient_balance_with_structured_fields() {
        assert_eq!(
            withdraw("10000000", 5_000_000, true),
            Err(PaymentError::InsufficientBalance {
                balance: 5_000_000,
                requested: 10_000_000,
            })
        );
    }

    #[test]
    fn test_06_config_parse_valid_stream_and_ignores_comments() {
        let input = "\
            # Comment line\n\
            \n\
            max_single_tx = 2500000\n\
            daily_fee_bps = 120\n\
            maintenance_mode = true\n";
        let cfg = GatewayConfig::parse_from_reader(input.as_bytes()).unwrap();
        assert_eq!(
            cfg,
            GatewayConfig {
                max_single_tx: 2_500_000,
                daily_fee_bps: 120,
                maintenance_mode: true,
            }
        );
    }

    #[test]
    fn test_07_config_parse_propagates_io_error_with_source_chain() {
        let err = GatewayConfig::parse_from_reader(FailingReader).unwrap_err();
        assert!(matches!(err, ConfigError::Io(_)));
        assert!(err.source().is_some());
        assert!(format_error_chain(&err).contains("đường ống cấu hình bị ngắt"));
    }

    #[test]
    fn test_08_config_parse_rejects_missing_required_fields() {
        let missing_tx = "daily_fee_bps = 10\n";
        assert!(matches!(
            GatewayConfig::parse_from_reader(missing_tx.as_bytes()),
            Err(ConfigError::MissingField("max_single_tx"))
        ));

        let missing_fee = "max_single_tx = 1000\n";
        assert!(matches!(
            GatewayConfig::parse_from_reader(missing_fee.as_bytes()),
            Err(ConfigError::MissingField("daily_fee_bps"))
        ));
    }

    #[test]
    fn test_09_config_parse_rejects_bad_number_preserving_parse_int_source() {
        let bad_num = "max_single_tx = abc\ndaily_fee_bps = 10\n";
        let err = GatewayConfig::parse_from_reader(bad_num.as_bytes()).unwrap_err();
        assert!(matches!(
            err,
            ConfigError::InvalidNumber {
                field: "max_single_tx",
                ..
            }
        ));
        assert!(err.source().is_some());
    }

    #[test]
    fn test_10_config_parse_rejects_zero_limit_and_excessive_fee_bps() {
        let zero_limit = "max_single_tx = 0\ndaily_fee_bps = 10\n";
        assert!(matches!(
            GatewayConfig::parse_from_reader(zero_limit.as_bytes()),
            Err(ConfigError::InvalidField {
                field: "max_single_tx",
                ..
            })
        ));

        let excessive_fee = "max_single_tx = 1000\ndaily_fee_bps = 10001\n";
        assert!(matches!(
            GatewayConfig::parse_from_reader(excessive_fee.as_bytes()),
            Err(ConfigError::InvalidField {
                field: "daily_fee_bps",
                ..
            })
        ));
    }

    #[test]
    fn test_11_config_load_with_fallback_degrades_gracefully_without_panicking() {
        let (cfg, err) = GatewayConfig::load_with_fallback(FailingReader);
        assert_eq!(cfg, GatewayConfig::safe_default());
        assert!(err.is_some());
    }

    #[test]
    fn test_12_gateway_process_withdrawal_happy_path_and_updates_balance() {
        let mut gw = LedgerGateway::new(GatewayConfig::safe_default());
        gw.register_account("A1", 2_000_000, true);
        let new_bal = gw.process_withdrawal("A1", "750000").unwrap();
        assert_eq!(new_bal, 1_250_000);
        assert_eq!(gw.account("A1").unwrap().balance, 1_250_000);
    }

    #[test]
    fn test_13_gateway_rejects_unknown_account_via_ok_or_else() {
        let mut gw = LedgerGateway::new(GatewayConfig::safe_default());
        let err = gw.process_withdrawal("NO-SUCH-ACC", "100").unwrap_err();
        assert!(matches!(err, GatewayError::UnknownAccount(ref id) if id == "NO-SUCH-ACC"));
    }

    #[test]
    fn test_14_gateway_rejects_amount_exceeding_single_tx_limit_atomically() {
        let cfg = GatewayConfig {
            max_single_tx: 1_000_000,
            daily_fee_bps: 10,
            maintenance_mode: false,
        };
        let mut gw = LedgerGateway::new(cfg);
        gw.register_account("A1", 5_000_000, true);
        let err = gw.process_withdrawal("A1", "1000001").unwrap_err();
        assert!(matches!(
            err,
            GatewayError::Payment(PaymentError::ExceedsSingleLimit {
                limit: 1_000_000,
                requested: 1_000_001
            })
        ));
        assert_eq!(gw.account("A1").unwrap().balance, 5_000_000);
    }

    #[test]
    fn test_15_gateway_rejects_maintenance_mode_without_mutating_state() {
        let cfg = GatewayConfig {
            max_single_tx: 1_000_000,
            daily_fee_bps: 10,
            maintenance_mode: true,
        };
        let mut gw = LedgerGateway::new(cfg);
        gw.register_account("A1", 500_000, true);
        let err = gw.process_withdrawal("A1", "100").unwrap_err();
        assert!(matches!(err, GatewayError::MaintenanceMode));
        assert_eq!(gw.account("A1").unwrap().balance, 500_000);
    }

    #[test]
    fn test_16_batch_all_or_nothing_commits_only_when_every_item_succeeds() {
        let mut gw = LedgerGateway::new(GatewayConfig::safe_default());
        gw.register_account("A1", 1_000, true);
        gw.register_account("A2", 2_000, true);

        let outcomes = gw
            .process_batch_all_or_nothing(&[("A1", "300"), ("A2", "500"), ("A1", "200")])
            .unwrap();
        assert_eq!(outcomes, vec![700, 1_500, 500]);
        assert_eq!(gw.account("A1").unwrap().balance, 500);
        assert_eq!(gw.account("A2").unwrap().balance, 1_500);
    }

    #[test]
    fn test_17_batch_all_or_nothing_rolls_back_all_changes_on_mid_batch_error() {
        let mut gw = LedgerGateway::new(GatewayConfig::safe_default());
        gw.register_account("A1", 1_000, true);
        gw.register_account("A2", 200, true);

        let err = gw
            .process_batch_all_or_nothing(&[("A1", "400"), ("A2", "500")])
            .unwrap_err();
        assert!(matches!(
            err,
            GatewayError::BatchFailed {
                index: 1,
                ref account_id,
                source: PaymentError::InsufficientBalance {
                    balance: 200,
                    requested: 500
                }
            } if account_id == "A2"
        ));
        // Bất biến nguyên tử: A1 không bị trừ 400 dù mục #0 hợp lệ!
        assert_eq!(gw.account("A1").unwrap().balance, 1_000);
        assert_eq!(gw.account("A2").unwrap().balance, 200);
    }

    #[test]
    fn test_18_batch_partitioned_commits_valid_items_and_collects_errors() {
        let mut gw = LedgerGateway::new(GatewayConfig::safe_default());
        gw.register_account("A1", 1_000, true);
        gw.register_account("A2", 200, true);

        let (ok_list, err_list) =
            gw.process_batch_partitioned(&[("A1", "400"), ("A2", "500"), ("A1", "100")]);
        assert_eq!(
            ok_list,
            vec![(String::from("A1"), 600), (String::from("A1"), 500)]
        );
        assert_eq!(err_list.len(), 1);
        assert_eq!(err_list[0].0, 1);
        assert_eq!(err_list[0].1, "A2");
        assert_eq!(gw.account("A1").unwrap().balance, 500);
        assert_eq!(gw.account("A2").unwrap().balance, 200);
    }

    #[test]
    fn test_19_deposit_detects_u64_overflow_via_checked_add() {
        assert_eq!(deposit("100", 500, true), Ok(600));
        assert_eq!(deposit("1", 500, false), Err(PaymentError::AccountLocked));
        assert_eq!(
            deposit("1", u64::MAX, true),
            Err(PaymentError::OverflowBalance {
                current: u64::MAX,
                delta: 1
            })
        );
    }

    #[test]
    fn test_20_error_chain_formatting_walks_nested_sources() {
        let bad = "max_single_tx = xyz\ndaily_fee_bps = 10\n";
        let cfg_err = GatewayConfig::parse_from_reader(bad.as_bytes()).unwrap_err();
        let gw_err = GatewayError::from(cfg_err);
        let chain = format_error_chain(&gw_err);
        assert!(chain.contains("Lỗi cấu hình cổng thanh toán"));
        assert!(chain.contains("max_single_tx"));
        assert!(chain.contains("nguyên nhân:"));
    }

    #[test]
    fn test_21_unwrap_or_vs_unwrap_or_else_lazy_evaluation_invariant() {
        let ok_res: Result<u64, &'static str> = std::hint::black_box(Ok(999));
        let mut fallback_calls = 0usize;
        let v = ok_res.unwrap_or_else(|_| {
            fallback_calls += 1;
            0
        });
        assert_eq!(v, 999);
        assert_eq!(fallback_calls, 0);

        let err_res = fetch_balance_from_server();
        let fallback_v = err_res.unwrap_or_else(|_| {
            fallback_calls += 1;
            42
        });
        assert_eq!(fallback_v, 42);
        assert_eq!(fallback_calls, 1);
    }

    #[test]
    fn test_22_drop_tracer_runs_lifo_cleanup_on_early_question_mark_error() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let res = run_isolated_step(false, "invalid", Rc::clone(&log));
        assert!(res.is_err());
        assert_eq!(*log.borrow(), vec!["inner_tx_lock", "outer_session"]);
    }

    #[test]
    fn test_23_drop_tracer_runs_lifo_cleanup_during_panic_stack_unwinding() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let res = run_isolated_step(true, "100", Rc::clone(&log));
        assert!(res.is_err());
        // Dù panic xảy ra giữa hàm, Stack Unwinding vẫn chạy Drop theo đúng thứ tự LIFO!
        assert_eq!(*log.borrow(), vec!["inner_tx_lock", "outer_session"]);
    }

    #[test]
    #[should_panic(expected = "Bất biến nội bộ bị phá vỡ")]
    fn test_24_internal_fee_invariant_panics_on_impossible_bps() {
        let _ = compute_fee_bps_invariant(1_000_000, MAX_FEE_BPS + 1);
    }

    #[test]
    fn test_25_result_memory_layout_and_niche_optimization() {
        let report = inspect_result_layouts();
        assert_eq!(report.result_unit_u8, 2);
        assert_eq!(report.result_unit_nonzero_u8, 1);
        assert_eq!(report.result_ref_unit, size_of::<&u64>());
        assert_eq!(report.result_nonzero_u64_unit, size_of::<u64>());
        assert!(report.result_u64_payment_err >= size_of::<u64>());
    }

    #[test]
    fn test_26_gateway_error_from_conversions_cover_io_config_and_payment() {
        fn io_step() -> Result<(), GatewayError> {
            Err(io::Error::new(io::ErrorKind::TimedOut, "hết giờ").into())
        }
        fn payment_step() -> Result<u64, GatewayError> {
            let amt = parse_amount("0")?;
            Ok(amt)
        }
        assert!(matches!(
            io_step(),
            Err(GatewayError::Config(ConfigError::Io(_)))
        ));
        assert!(matches!(
            payment_step(),
            Err(GatewayError::Payment(PaymentError::InvalidAmount(_)))
        ));
    }
}
