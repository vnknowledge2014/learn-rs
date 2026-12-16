#![forbid(unsafe_code)]

//! Chương 09: Cấu trúc dữ liệu tự tạo (Classic Struct, Tuple Struct/Newtype, Unit Struct ZST),
//! bố cục bộ nhớ (`#[repr(C)]` vs `#[repr(Rust)]`, `offset_of!`), khối `impl` (`&self`, `&mut self`,
//! `self`), hàm liên kết, đóng gói bất biến và phân rã sở hữu từng phần (Partial Move).

use std::mem::{align_of, offset_of, size_of};

/// Unit-like Struct (Zero-Sized Type — 0 byte lúc chạy): tem chứng thực bảo mật cho thao tác tất toán.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SecurityAttestation;

impl SecurityAttestation {
    /// Tạo tem chứng thực mới với chi phí 0 byte trên Stack và Heap.
    pub const fn issue() -> Self {
        Self
    }

    /// Nhãn phiên bản chuẩn hóa gắn vào biên lai tất toán.
    pub const fn tag(&self) -> &'static str {
        "E-LEDGER-ATTESTED-V2"
    }
}

/// Tuple Struct biểu diễn tọa độ GPS `(vĩ_độ, kinh_độ)` có kiểm chứng miền hợp lệ.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GpsCoord(pub f64, pub f64);

impl GpsCoord {
    /// Hàm liên kết khởi tạo tọa độ GPS hợp lệ: vĩ độ `[-90, 90]`, kinh độ `[-180, 180]`.
    pub fn new(lat: f64, lon: f64) -> Result<Self, String> {
        if !lat.is_finite() || !(-90.0..=90.0).contains(&lat) {
            return Err(format!("vĩ độ không hợp lệ: {lat}"));
        }
        if !lon.is_finite() || !(-180.0..=180.0).contains(&lon) {
            return Err(format!("kinh độ không hợp lệ: {lon}"));
        }
        Ok(Self(lat, lon))
    }

    /// Trả về vĩ độ (trường `.0`).
    pub const fn latitude(&self) -> f64 {
        self.0
    }

    /// Trả về kinh độ (trường `.1`).
    pub const fn longitude(&self) -> f64 {
        self.1
    }

    /// Tính khoảng cách Manhattan theo độ giữa hai chi nhánh.
    pub fn manhattan_deg_distance(&self, other: &Self) -> f64 {
        (self.0 - other.0).abs() + (self.1 - other.1).abs()
    }

    /// Giải cấu trúc thành tuple nguyên thủy `(f64, f64)`.
    pub const fn to_tuple(self) -> (f64, f64) {
        (self.0, self.1)
    }
}

/// Newtype Tuple Struct biểu diễn tiền tệ nguyên `VND` (`u64`), tách biệt hoàn toàn khỏi số nguyên trần
/// và loại bỏ sai số làm tròn của dấu phẩy động `f64`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Vnd(pub u64);

impl Vnd {
    /// Hằng số liên kết biểu diễn 0 VND.
    pub const ZERO: Self = Self(0);

    /// Hàm liên kết tạo giá trị tiền tệ từ `u64`.
    pub const fn new(amount: u64) -> Self {
        Self(amount)
    }

    /// Lấy giá trị số nguyên thô bên trong.
    pub const fn amount(&self) -> u64 {
        self.0
    }

    /// Kiểm tra số tiền bằng 0.
    pub const fn is_zero(&self) -> bool {
        self.0 == 0
    }

    /// Cộng tiền tệ có kiểm tra tràn số `u64`.
    pub fn checked_add(self, rhs: Self) -> Option<Self> {
        self.0.checked_add(rhs.0).map(Self)
    }

    /// Trừ tiền tệ có kiểm tra số dư không âm.
    pub fn checked_sub(self, rhs: Self) -> Option<Self> {
        self.0.checked_sub(rhs.0).map(Self)
    }
}

/// Biên lai tất toán bất biến phát hành khi tiêu thụ `BankAccount` qua `close_account(self, ...)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettlementReceipt {
    pub account_number: String,
    pub account_owner: String,
    pub final_payout: Vnd,
    pub total_tx: u32,
    pub attestation_tag: &'static str,
    pub was_frozen: bool,
}

/// Classic Struct mô hình hóa tài khoản ngân hàng với trường đóng gói riêng tư để bảo vệ bất biến.
#[derive(Debug, Clone, PartialEq)]
pub struct BankAccount {
    account_number: String,
    account_owner: String,
    branch: GpsCoord,
    balance: Vnd,
    tx_count: u32,
    is_active: bool,
}

// Khối impl #1: Hàm liên kết khởi tạo và các phương thức truy vấn chỉ đọc (`&self`)
impl BankAccount {
    /// Mở tài khoản mới có kiểm chứng dữ liệu đầu vào (Smart Constructor).
    pub fn open_account(
        account_number: String,
        account_owner: String,
        branch: GpsCoord,
        initial_balance: Vnd,
    ) -> Result<Self, String> {
        if account_number.trim().is_empty() {
            return Err("số tài khoản không được để trống".to_string());
        }
        if account_owner.trim().is_empty() {
            return Err("tên chủ tài khoản không được để trống".to_string());
        }
        // Field Init Shorthand cho `account_number`, `account_owner`, `branch`
        Ok(Self {
            account_number,
            account_owner,
            branch,
            balance: initial_balance,
            tx_count: 0,
            is_active: true,
        })
    }

    /// Tạo tài khoản mới kế thừa thông tin chủ thẻ & chi nhánh từ `base` bằng Struct Update Syntax `..base`.
    pub fn rebase_account(
        base: Self,
        new_account_number: String,
        new_balance: Vnd,
    ) -> Result<Self, String> {
        if new_account_number.trim().is_empty() {
            return Err("số tài khoản mới không được để trống".to_string());
        }
        Ok(Self {
            account_number: new_account_number,
            balance: new_balance,
            tx_count: 0,
            is_active: true,
            ..base
        })
    }

    /// Trả về lát cắt số tài khoản (`&self` mượn đọc).
    pub fn account_number(&self) -> &str {
        &self.account_number
    }

    /// Trả về lát cắt tên chủ tài khoản (`&self` mượn đọc).
    pub fn account_owner(&self) -> &str {
        &self.account_owner
    }

    /// Trả về bản sao tọa độ chi nhánh (`GpsCoord` là `Copy`).
    pub const fn branch(&self) -> GpsCoord {
        self.branch
    }

    /// Trả về số dư hiện tại (`Vnd` là `Copy`).
    pub const fn balance(&self) -> Vnd {
        self.balance
    }

    /// Trả về số giao dịch đã thực hiện thành công.
    pub const fn tx_count(&self) -> u32 {
        self.tx_count
    }

    /// Trả về trạng thái hoạt động của tài khoản.
    pub const fn is_active(&self) -> bool {
        self.is_active
    }

    /// Định dạng một dòng tóm tắt trạng thái sổ cái.
    pub fn summary_line(&self) -> String {
        let state = if self.is_active {
            "HOẠT ĐỘNG"
        } else {
            "ĐÃ KHÓA"
        };
        format!(
            "[{}] {} | {} VND | tx={} | ({:.4}, {:.4}) | {}",
            self.account_number,
            self.account_owner,
            self.balance.amount(),
            self.tx_count,
            self.branch.latitude(),
            self.branch.longitude(),
            state
        )
    }
}

// Khối impl #2: Các phương thức biến đổi trạng thái (`&mut self`) và kết thúc vòng đời (`self`)
impl BankAccount {
    /// Nạp tiền vào tài khoản đang hoạt động; từ chối số tiền `0`, tài khoản khóa hoặc tràn `u64`.
    pub fn deposit(&mut self, amount: Vnd) -> Result<Vnd, String> {
        if !self.is_active {
            return Err(format!("tài khoản {} đang bị khóa", self.account_number));
        }
        if amount.is_zero() {
            return Err("số tiền nạp phải lớn hơn 0 VND".to_string());
        }
        let next_balance = self
            .balance
            .checked_add(amount)
            .ok_or_else(|| "số dư vượt ngưỡng u64::MAX".to_string())?;
        let next_tx = self
            .tx_count
            .checked_add(1)
            .ok_or_else(|| "bộ đếm giao dịch vượt ngưỡng u32::MAX".to_string())?;
        self.balance = next_balance;
        self.tx_count = next_tx;
        Ok(self.balance)
    }

    /// Rút tiền từ tài khoản đang hoạt động; từ chối số tiền `0`, tài khoản khóa hoặc thiếu số dư.
    pub fn withdraw(&mut self, amount: Vnd) -> Result<Vnd, String> {
        if !self.is_active {
            return Err(format!("tài khoản {} đang bị khóa", self.account_number));
        }
        if amount.is_zero() {
            return Err("số tiền rút phải lớn hơn 0 VND".to_string());
        }
        let next_balance = self.balance.checked_sub(amount).ok_or_else(|| {
            format!(
                "số dư {} VND không đủ để rút {} VND",
                self.balance.amount(),
                amount.amount()
            )
        })?;
        let next_tx = self
            .tx_count
            .checked_add(1)
            .ok_or_else(|| "bộ đếm giao dịch vượt ngưỡng u32::MAX".to_string())?;
        self.balance = next_balance;
        self.tx_count = next_tx;
        Ok(self.balance)
    }

    /// Khóa tài khoản tạm thời; báo lỗi nếu tài khoản đã khóa sẵn.
    pub fn freeze(&mut self) -> Result<(), String> {
        if !self.is_active {
            return Err(format!(
                "tài khoản {} đã ở trạng thái khóa",
                self.account_number
            ));
        }
        self.is_active = false;
        Ok(())
    }

    /// Mở khóa tài khoản; báo lỗi nếu tài khoản đang hoạt động sẵn.
    pub fn unfreeze(&mut self) -> Result<(), String> {
        if self.is_active {
            return Err(format!(
                "tài khoản {} đang hoạt động sẵn",
                self.account_number
            ));
        }
        self.is_active = true;
        Ok(())
    }

    /// Chuyển khoản nguyên tử sang `target`: kiểm tra toàn bộ điều kiện trước khi ghi để không bao giờ
    /// để lại trạng thái nửa vời nếu phía nhận bị khóa hoặc tràn số.
    pub fn transfer_to(&mut self, target: &mut Self, amount: Vnd) -> Result<(Vnd, Vnd), String> {
        if self.account_number == target.account_number {
            return Err("không thể tự chuyển khoản vào cùng số tài khoản".to_string());
        }
        if !self.is_active {
            return Err(format!(
                "tài khoản nguồn {} đang bị khóa",
                self.account_number
            ));
        }
        if !target.is_active {
            return Err(format!(
                "tài khoản đích {} đang bị khóa",
                target.account_number
            ));
        }
        if amount.is_zero() {
            return Err("số tiền chuyển phải lớn hơn 0 VND".to_string());
        }

        let next_src = self.balance.checked_sub(amount).ok_or_else(|| {
            format!(
                "nguồn {} không đủ số dư để chuyển {} VND",
                self.account_number,
                amount.amount()
            )
        })?;
        let next_dst = target
            .balance
            .checked_add(amount)
            .ok_or_else(|| "số dư tài khoản đích vượt ngưỡng u64::MAX".to_string())?;
        let next_src_tx = self
            .tx_count
            .checked_add(1)
            .ok_or_else(|| "bộ đếm giao dịch nguồn vượt ngưỡng u32::MAX".to_string())?;
        let next_dst_tx = target
            .tx_count
            .checked_add(1)
            .ok_or_else(|| "bộ đếm giao dịch đích vượt ngưỡng u32::MAX".to_string())?;

        self.balance = next_src;
        self.tx_count = next_src_tx;
        target.balance = next_dst;
        target.tx_count = next_dst_tx;
        Ok((self.balance, target.balance))
    }

    /// Tất toán và đóng tài khoản vĩnh viễn: tiêu thụ `self` để ngăn mọi thao tác về sau (`E0382`),
    /// yêu cầu tem ZST `SecurityAttestation` và phát hành biên lai `SettlementReceipt`.
    pub fn close_account(self, attestation: SecurityAttestation) -> SettlementReceipt {
        SettlementReceipt {
            account_number: self.account_number,
            account_owner: self.account_owner,
            final_payout: self.balance,
            total_tx: self.tx_count,
            attestation_tag: attestation.tag(),
            was_frozen: !self.is_active,
        }
    }
}

/// Struct bố cục C giữ nguyên thứ tự khai báo (`flag`, `amount`, `tag`), phát sinh 14 byte đệm thừa.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NaiveReprC {
    pub flag: bool,
    pub amount: u64,
    pub tag: u8,
}

/// Struct bố cục mặc định Rust cho phép `rustc` đảo thứ tự trường để thu gọn kích thước từ 24B xuống 16B.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AutoReprRust {
    pub flag: bool,
    pub amount: u64,
    pub tag: u8,
}

/// Báo cáo đối chiếu bố cục bộ nhớ của `#[repr(C)]`, `#[repr(Rust)]` và Unit Struct ZST.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LayoutReport {
    pub repr_c_size: usize,
    pub repr_c_align: usize,
    pub repr_c_amount_offset: usize,
    pub repr_rust_size: usize,
    pub repr_rust_align: usize,
    pub repr_rust_amount_offset: usize,
    pub zst_size: usize,
    pub bytes_saved: usize,
}

/// Đo kích thước, độ căn chỉnh và offset trường thực tế lúc biên dịch bằng `std::mem`.
pub fn inspect_struct_layout() -> LayoutReport {
    let repr_c_size = size_of::<NaiveReprC>();
    let repr_rust_size = size_of::<AutoReprRust>();
    LayoutReport {
        repr_c_size,
        repr_c_align: align_of::<NaiveReprC>(),
        repr_c_amount_offset: offset_of!(NaiveReprC, amount),
        repr_rust_size,
        repr_rust_align: align_of::<AutoReprRust>(),
        repr_rust_amount_offset: offset_of!(AutoReprRust, amount),
        zst_size: size_of::<SecurityAttestation>(),
        bytes_saved: repr_c_size.saturating_sub(repr_rust_size),
    }
}

/// Minh họa Partial Move: di chuyển `account_owner` (`String`), sao chép `balance` & `branch` (`Copy`),
/// và tự động giải phóng phần còn lại (`account_number`) khi kết thúc hàm.
pub fn split_account_identity(account: BankAccount) -> (String, Vnd, GpsCoord) {
    let owner = account.account_owner;
    let balance = account.balance;
    let branch = account.branch;
    (owner, balance, branch)
}

fn main() {
    println!("============================================================");
    println!("CHƯƠNG 09 — STRUCTS, TUPLES, ZST, MEMORY LAYOUT & METHODS");
    println!("============================================================\n");

    // 1. Đo bố cục bộ nhớ thực tế: #[repr(C)] vs #[repr(Rust)] & ZST
    let c_sample = NaiveReprC {
        flag: true,
        amount: 1_000_000,
        tag: 7,
    };
    let r_sample = AutoReprRust {
        flag: true,
        amount: 1_000_000,
        tag: 7,
    };
    let layout = inspect_struct_layout();
    println!(
        "1) Bố cục RAM (C sample tag={}, Rust sample flag={}):",
        c_sample.tag, r_sample.flag
    );
    println!(
        "   - NaiveReprC   (#[repr(C)])   : {}B (align={}, amount@+{})",
        layout.repr_c_size, layout.repr_c_align, layout.repr_c_amount_offset
    );
    println!(
        "   - AutoReprRust (#[repr(Rust)]): {}B (align={}, amount@{}, tiết kiệm {}B)",
        layout.repr_rust_size,
        layout.repr_rust_align,
        layout.repr_rust_amount_offset,
        layout.bytes_saved
    );
    println!("   - SecurityAttestation (ZST)   : {}B\n", layout.zst_size);

    // 2. Khởi tạo Tuple Struct & Unit-like Struct
    let hanoi = GpsCoord::new(21.0285, 105.8542).expect("tọa độ Hà Nội hợp lệ");
    let hcm = GpsCoord::new(10.8231, 106.6297).expect("tọa độ TP.HCM hợp lệ");
    let attestation = SecurityAttestation::issue();
    println!(
        "2) Chi nhánh Hà Nội {:?} <-> TP.HCM {:?} (Manhattan={:.4}°)",
        hanoi.to_tuple(),
        hcm.to_tuple(),
        hanoi.manhattan_deg_distance(&hcm)
    );

    // 3. Mở tài khoản và thao tác &self / &mut self / transfer_to nguyên tử
    let mut main_acc = BankAccount::open_account(
        String::from("1900-123-456"),
        String::from("Nguyễn Văn An"),
        hanoi,
        Vnd::new(1_000_000),
    )
    .expect("tài khoản hợp lệ");

    let mut partner_acc = BankAccount::open_account(
        String::from("1900-888-777"),
        String::from("Trần Thị Bình"),
        hcm,
        Vnd::new(250_000),
    )
    .expect("tài khoản đối tác hợp lệ");

    main_acc.deposit(Vnd::new(500_000)).unwrap();
    main_acc.withdraw(Vnd::new(200_000)).unwrap();
    let (src_bal, dst_bal) = main_acc
        .transfer_to(&mut partner_acc, Vnd::new(300_000))
        .expect("chuyển khoản hợp lệ");

    println!(
        "\n3) Sổ cái sau giao dịch (src={} VND, dst={} VND):",
        src_bal.amount(),
        dst_bal.amount()
    );
    println!("   {}", main_acc.summary_line());
    println!("   {}", partner_acc.summary_line());

    // 4. Struct Update Syntax (..base) & Partial Move
    let sub_acc =
        BankAccount::rebase_account(partner_acc, String::from("1900-999-000"), Vnd::new(100_000))
            .expect("tái cấu trúc tài khoản hợp lệ");
    let (extracted_owner, extracted_bal, extracted_branch) = split_account_identity(sub_acc);
    println!(
        "\n4) Partial Move tách danh tính: chủ='{}', số dư={} VND, chi nhánh=({:.2}, {:.2})",
        extracted_owner,
        extracted_bal.amount(),
        extracted_branch.latitude(),
        extracted_branch.longitude()
    );

    // 5. Tiêu thụ self khi tất toán vĩnh viễn
    let receipt = main_acc.close_account(attestation);
    println!(
        "\n5) Biên lai tất toán [{}]: chủ='{}', hoàn trả={} VND, số tx={}, xác thực={}",
        receipt.account_number,
        receipt.account_owner,
        receipt.final_payout.amount(),
        receipt.total_tx,
        receipt.attestation_tag
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hanoi() -> GpsCoord {
        GpsCoord::new(21.0285, 105.8542).unwrap()
    }

    fn hcm() -> GpsCoord {
        GpsCoord::new(10.8231, 106.6297).unwrap()
    }

    fn sample_account(num: &str, owner: &str, vnd: u64) -> BankAccount {
        BankAccount::open_account(num.to_string(), owner.to_string(), hanoi(), Vnd::new(vnd))
            .unwrap()
    }

    #[test]
    fn test_01_open_account_valid_initializes_active_and_zero_tx() {
        let acc = sample_account("ACC-01", "Nguyễn Văn An", 1_000_000);
        assert_eq!(acc.account_number(), "ACC-01");
        assert_eq!(acc.account_owner(), "Nguyễn Văn An");
        assert_eq!(acc.balance(), Vnd::new(1_000_000));
        assert_eq!(acc.tx_count(), 0);
        assert!(acc.is_active());
    }

    #[test]
    fn test_02_open_account_rejects_blank_number_or_owner() {
        assert!(BankAccount::open_account("   ".into(), "An".into(), hanoi(), Vnd::ZERO).is_err());
        assert!(
            BankAccount::open_account("001".into(), " \t ".into(), hanoi(), Vnd::ZERO).is_err()
        );
    }

    #[test]
    fn test_03_gps_coord_validates_latitude_and_longitude_bounds() {
        assert!(GpsCoord::new(90.0, 180.0).is_ok());
        assert!(GpsCoord::new(-90.0, -180.0).is_ok());
        assert!(GpsCoord::new(90.01, 0.0).is_err());
        assert!(GpsCoord::new(-90.01, 0.0).is_err());
        assert!(GpsCoord::new(0.0, 180.01).is_err());
        assert!(GpsCoord::new(0.0, -180.01).is_err());
    }

    #[test]
    fn test_04_gps_coord_rejects_nan_and_infinity() {
        assert!(GpsCoord::new(f64::NAN, 105.0).is_err());
        assert!(GpsCoord::new(21.0, f64::INFINITY).is_err());
        assert!(GpsCoord::new(f64::NEG_INFINITY, 105.0).is_err());
    }

    #[test]
    fn test_05_vnd_newtype_checked_arithmetic_and_overflow_guard() {
        let a = Vnd::new(500);
        let b = Vnd::new(200);
        assert_eq!(a.checked_add(b), Some(Vnd::new(700)));
        assert_eq!(a.checked_sub(b), Some(Vnd::new(300)));
        assert_eq!(b.checked_sub(a), None);
        assert_eq!(Vnd::new(u64::MAX).checked_add(Vnd::new(1)), None);
        assert!(Vnd::ZERO.is_zero());
    }

    #[test]
    fn test_06_deposit_updates_balance_and_increments_tx_count() {
        let mut acc = sample_account("ACC-06", "An", 1_000);
        let updated = acc.deposit(Vnd::new(500)).unwrap();
        assert_eq!(updated, Vnd::new(1_500));
        assert_eq!(acc.balance(), Vnd::new(1_500));
        assert_eq!(acc.tx_count(), 1);
    }

    #[test]
    fn test_07_deposit_rejects_zero_overflow_and_frozen_account() {
        let mut acc = sample_account("ACC-07", "An", u64::MAX - 10);
        assert!(acc.deposit(Vnd::ZERO).is_err());
        assert!(acc.deposit(Vnd::new(11)).is_err());
        assert_eq!(acc.balance(), Vnd::new(u64::MAX - 10));
        assert_eq!(acc.tx_count(), 0);

        acc.freeze().unwrap();
        assert!(acc.deposit(Vnd::new(5)).is_err());
    }

    #[test]
    fn test_08_withdraw_updates_balance_and_increments_tx_count() {
        let mut acc = sample_account("ACC-08", "An", 1_000);
        let remaining = acc.withdraw(Vnd::new(350)).unwrap();
        assert_eq!(remaining, Vnd::new(650));
        assert_eq!(acc.tx_count(), 1);
    }

    #[test]
    fn test_09_withdraw_rejects_zero_overdraw_and_frozen_account() {
        let mut acc = sample_account("ACC-09", "An", 1_000);
        assert!(acc.withdraw(Vnd::ZERO).is_err());
        assert!(acc.withdraw(Vnd::new(1_001)).is_err());
        assert_eq!(acc.balance(), Vnd::new(1_000));
        assert_eq!(acc.tx_count(), 0);

        acc.freeze().unwrap();
        assert!(acc.withdraw(Vnd::new(100)).is_err());
    }

    #[test]
    fn test_10_freeze_and_unfreeze_lifecycle_invariants() {
        let mut acc = sample_account("ACC-10", "An", 500);
        assert!(acc.unfreeze().is_err()); // đang hoạt động sẵn
        acc.freeze().unwrap();
        assert!(!acc.is_active());
        assert!(acc.freeze().is_err()); // đã khóa sẵn
        acc.unfreeze().unwrap();
        assert!(acc.is_active());
    }

    #[test]
    fn test_11_transfer_to_updates_both_accounts_atomically() {
        let mut src = sample_account("SRC-11", "An", 1_000);
        let mut dst = sample_account("DST-11", "Bình", 200);
        let (s, d) = src.transfer_to(&mut dst, Vnd::new(400)).unwrap();
        assert_eq!(s, Vnd::new(600));
        assert_eq!(d, Vnd::new(600));
        assert_eq!(src.tx_count(), 1);
        assert_eq!(dst.tx_count(), 1);
    }

    #[test]
    fn test_12_transfer_to_rejects_frozen_target_without_mutating_source() {
        let mut src = sample_account("SRC-12", "An", 1_000);
        let mut dst = sample_account("DST-12", "Bình", 200);
        dst.freeze().unwrap();

        assert!(src.transfer_to(&mut dst, Vnd::new(300)).is_err());
        // Bất biến nguyên tử: nguồn không bị trừ tiền oan!
        assert_eq!(src.balance(), Vnd::new(1_000));
        assert_eq!(src.tx_count(), 0);
        assert_eq!(dst.balance(), Vnd::new(200));
    }

    #[test]
    fn test_13_transfer_to_rejects_same_account_number_and_overflow() {
        let mut a = sample_account("SAME-ID", "An", 1_000);
        let mut b = sample_account("SAME-ID", "An Copy", 500);
        assert!(a.transfer_to(&mut b, Vnd::new(100)).is_err());

        let mut rich_dst = sample_account("RICH", "Cường", u64::MAX - 50);
        assert!(a.transfer_to(&mut rich_dst, Vnd::new(100)).is_err());
        assert_eq!(a.balance(), Vnd::new(1_000));
    }

    #[test]
    fn test_14_struct_update_syntax_creates_rebased_account_cleanly() {
        let mut base = sample_account("OLD-14", "Lê Minh", 9_000);
        base.deposit(Vnd::new(1_000)).unwrap();
        base.freeze().unwrap();

        let rebased =
            BankAccount::rebase_account(base, "NEW-14".to_string(), Vnd::new(50_000)).unwrap();
        assert_eq!(rebased.account_number(), "NEW-14");
        assert_eq!(rebased.account_owner(), "Lê Minh");
        assert_eq!(rebased.branch(), hanoi());
        assert_eq!(rebased.balance(), Vnd::new(50_000));
        assert_eq!(rebased.tx_count(), 0);
        assert!(rebased.is_active());
    }

    #[test]
    fn test_15_close_account_consumes_ownership_and_emits_receipt() {
        let mut acc = sample_account("CLOSE-15", "Phạm Lan", 2_500);
        acc.deposit(Vnd::new(500)).unwrap();
        acc.withdraw(Vnd::new(200)).unwrap();

        let receipt = acc.close_account(SecurityAttestation::issue());
        assert_eq!(receipt.account_number, "CLOSE-15");
        assert_eq!(receipt.account_owner, "Phạm Lan");
        assert_eq!(receipt.final_payout, Vnd::new(2_800));
        assert_eq!(receipt.total_tx, 2);
        assert_eq!(receipt.attestation_tag, "E-LEDGER-ATTESTED-V2");
        assert!(!receipt.was_frozen);
    }

    #[test]
    fn test_16_close_account_records_frozen_status_for_audit() {
        let mut acc = sample_account("FROZEN-16", "Hoàng Nam", 750);
        acc.freeze().unwrap();

        let receipt = acc.close_account(SecurityAttestation::issue());
        assert!(receipt.was_frozen);
        assert_eq!(receipt.final_payout, Vnd::new(750));
    }

    #[test]
    fn test_17_security_attestation_is_zero_sized_type() {
        assert_eq!(size_of::<SecurityAttestation>(), 0);
        assert_eq!(align_of::<SecurityAttestation>(), 1);
        let att = SecurityAttestation::issue();
        assert_eq!(att.tag(), "E-LEDGER-ATTESTED-V2");
    }

    #[test]
    fn test_18_repr_rust_reorders_fields_to_shrink_struct_vs_repr_c() {
        let report = inspect_struct_layout();
        assert_eq!(report.repr_c_size, 24);
        assert_eq!(report.repr_c_align, 8);
        assert_eq!(report.repr_rust_size, 16);
        assert_eq!(report.repr_rust_align, 8);
        assert_eq!(report.bytes_saved, 8);
        assert_eq!(report.zst_size, 0);
    }

    #[test]
    fn test_19_offset_of_proves_repr_c_padding_and_repr_rust_packing() {
        assert_eq!(offset_of!(NaiveReprC, flag), 0);
        assert_eq!(offset_of!(NaiveReprC, amount), 8); // 7 byte padding sau `flag`!
        assert_eq!(offset_of!(NaiveReprC, tag), 16);

        assert_eq!(offset_of!(AutoReprRust, amount) % 8, 0);
        assert!(offset_of!(AutoReprRust, flag) < size_of::<AutoReprRust>());
        assert!(offset_of!(AutoReprRust, tag) < size_of::<AutoReprRust>());

        let c_val = NaiveReprC {
            flag: false,
            amount: 99,
            tag: 3,
        };
        let r_val = AutoReprRust {
            flag: true,
            amount: 99,
            tag: 3,
        };
        assert_eq!(c_val.amount, r_val.amount);
        assert_ne!(c_val.flag, r_val.flag);
        assert_eq!(c_val.tag, r_val.tag);
    }

    #[test]
    fn test_20_partial_move_copies_copy_fields_and_moves_string() {
        let acc =
            BankAccount::open_account("PM-20".into(), "Vũ Hùng".into(), hcm(), Vnd::new(42_000))
                .unwrap();
        let (owner, bal, branch) = split_account_identity(acc);
        assert_eq!(owner, "Vũ Hùng");
        assert_eq!(bal, Vnd::new(42_000));
        assert_eq!(branch, hcm());
    }

    #[test]
    fn test_21_method_auto_ref_and_explicit_ufcs_equivalence() {
        let mut acc = sample_account("UFCS-21", "An", 1_000);
        assert_eq!(acc.balance(), BankAccount::balance(&acc));
        assert_eq!(acc.deposit(Vnd::new(250)), Ok(Vnd::new(1_250)));
        assert_eq!(
            BankAccount::withdraw(&mut acc, Vnd::new(250)),
            Ok(Vnd::new(1_000))
        );
    }

    #[test]
    fn test_22_rebase_account_rejects_blank_new_number() {
        let base = sample_account("OLD-22", "An", 1_000);
        assert!(BankAccount::rebase_account(base, "   ".into(), Vnd::ZERO).is_err());
    }

    #[test]
    fn test_23_summary_line_reflects_active_and_frozen_status() {
        let mut acc = sample_account("SUM-23", "Đỗ Mai", 300_000);
        let active_line = acc.summary_line();
        assert!(active_line.contains("HOẠT ĐỘNG"));
        assert!(active_line.contains("300000 VND"));

        acc.freeze().unwrap();
        let frozen_line = acc.summary_line();
        assert!(frozen_line.contains("ĐÃ KHÓA"));
    }

    #[test]
    fn test_24_gps_manhattan_distance_symmetry_and_zero_on_same_point() {
        let a = hanoi();
        let b = hcm();
        assert!((a.manhattan_deg_distance(&a)).abs() < 1e-12);
        let d_ab = a.manhattan_deg_distance(&b);
        let d_ba = b.manhattan_deg_distance(&a);
        assert!((d_ab - d_ba).abs() < 1e-12);
        assert!((d_ab - 10.9809).abs() < 0.001);
    }
}
