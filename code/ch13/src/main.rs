#![forbid(unsafe_code)]

//! Chương 13: Lập trình hàm là gì? Bất biến, Minh bạch tham chiếu và Hàm toàn phần.
//!
//! Hệ thống Xử lý Hóa đơn & Sổ cái Bán lẻ Bất biến minh họa:
//! - So sánh Lập trình Mệnh lệnh (`mut` tích lũy) vs Đường ống Khai báo (`Iterator`).
//! - Tính Bất biến mặc định (`&[Item]` bất khả xâm phạm) & Lõi Thuần Hàm / Vỏ Mệnh Lệnh.
//! - Minh bạch Tham chiếu (`const fn`, `#[must_use]`, suy luận bằng đẳng thức).
//! - Hàm Toàn phần vs Hàm Bộ phận qua hai con đường:
//!   1. Mở rộng đầu ra (`Option`, `Result`, `checked_*`, kiểm tra ranh giới UTF-8).
//!   2. Thu hẹp đầu vào (`DiscountPct`, `NonZeroU32`).

use std::fmt::{self, Display};
use std::num::NonZeroU32;

/// Ngưỡng thành tiền tối thiểu (đơn vị: đồng) để một dòng hàng được đưa vào báo cáo doanh thu.
pub const MIN_LINE_TOTAL: u64 = 50_000;

/// Bằng chứng Minh bạch Tham chiếu lúc biên dịch (`CTFE`):
/// `rustc` tính trực tiếp `45_000 * 2 = 90_000` vào vùng hằng `.rodata` với 0 chi phí lúc chạy.
pub const COMPILETIME_SAMPLE_SUBTOTAL: Option<u64> = checked_subtotal(45_000, 2);

/// Lỗi nghiệp vụ và lỗi số học phát sinh trong quá trình tổng hợp hóa đơn toàn phần.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BillingError {
    DiscountOutOfRange(u8),
    ArithmeticOverflow { sku: String },
    DivisionByZero,
    EmptyLabel,
    InvalidUtf8Boundary { requested: usize, len: usize },
}

impl Display for BillingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DiscountOutOfRange(pct) => {
                write!(f, "tỷ lệ giảm giá {pct}% vượt quá giới hạn 0..=100")
            }
            Self::ArithmeticOverflow { sku } => {
                write!(f, "tràn số học u64 khi xử lý mã hàng '{sku}'")
            }
            Self::DivisionByZero => write!(f, "không thể chia hóa đơn cho 0 người"),
            Self::EmptyLabel => write!(f, "nhãn hoặc tên mặt hàng không được để trống"),
            Self::InvalidUtf8Boundary { requested, len } => write!(
                f,
                "vị trí cắt {requested} không hợp lệ cho chuỗi độ dài {len} byte (rơi giữa ký tự UTF-8 hoặc vượt biên)"
            ),
        }
    }
}

impl std::error::Error for BillingError {}

/// Phân hạng giá trị dòng hàng theo phong cách biểu thức `match` vét cạn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LineTier {
    Micro,
    Standard,
    Priority,
    Enterprise,
}

impl Display for LineTier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::Micro => "Nhỏ (<20k)",
            Self::Standard => "Tiêu chuẩn (20k..50k)",
            Self::Priority => "Ưu tiên (50k..150k)",
            Self::Enterprise => "Doanh nghiệp (>=150k)",
        };
        write!(f, "{label}")
    }
}

/// Kiểu bọc thu hẹp miền đầu vào cho phần trăm giảm giá: luôn nằm trong `0..=100`.
/// Nhờ kiểm chứng một lần ở cổng vào, mọi phép tính dùng `DiscountPct` đều trở thành hàm toàn phần.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct DiscountPct(u8);

impl DiscountPct {
    /// Hàm khởi tạo có kiểm chứng (*Smart Constructor*): từ chối giá trị vượt quá `100`.
    pub fn new(percent: u8) -> Result<Self, BillingError> {
        if percent > 100 {
            return Err(BillingError::DiscountOutOfRange(percent));
        }
        Ok(Self(percent))
    }

    /// Phần tử đơn vị của phép giảm giá (`0%` giữ nguyên giá gốc).
    #[must_use]
    pub const fn zero() -> Self {
        Self(0)
    }

    /// Truy xuất giá trị phần trăm đã được bảo chứng trong `0..=100`.
    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}

impl TryFrom<u8> for DiscountPct {
    type Error = BillingError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

/// Một dòng mặt hàng trong giỏ hàng hoặc hóa đơn bán lẻ.
/// Tiền tệ dùng `u64` (đơn vị đồng) thay cho số thực dấu phẩy động để bảo toàn tính chính xác.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub sku: String,
    pub product_name: String,
    pub unit_price: u64,
    pub quantity: u32,
    pub is_paid: bool,
}

/// Tổng hợp số lượng mặt hàng theo từng phân hạng giá trị.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TierSummary {
    pub micro: usize,
    pub standard: usize,
    pub priority: usize,
    pub enterprise: usize,
}

/// Báo cáo hóa đơn hoàn chỉnh sinh ra từ lõi thuần túy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvoiceReport {
    pub gross_qualifying_total: u64,
    pub net_after_discount: u64,
    pub qualifying_names: Vec<String>,
    pub paid_items_count: usize,
    pub unpaid_items_count: usize,
    pub below_threshold_count: usize,
    pub tier_summary: TierSummary,
}

// ============================================================================
// HÀM THUẦN TÚY, MINH BẠCH THAM CHIẾU (`const fn`, `#[must_use]`) & HÀM TOÀN PHẦN
// ============================================================================

/// Hàm thuần túy & toàn phần (mở rộng đầu ra `Option<u64>`):
/// tính thành tiền có kiểm tra tràn số `u64`, có thể đánh giá ngay lúc biên dịch (`const fn`).
#[must_use]
pub const fn checked_subtotal(unit_price: u64, quantity: u32) -> Option<u64> {
    unit_price.checked_mul(quantity as u64)
}

/// Hàm thuần túy tính thành tiền bão hòa cho đường ống hiển thị nhanh (không bao giờ `panic!`).
#[must_use]
pub const fn subtotal(item: &Item) -> u64 {
    item.unit_price.saturating_mul(item.quantity as u64)
}

/// Hàm thuần túy tính giá sau giảm giá theo tỷ lệ `0..=100` (giá trị `>= 100` được kẹp về `0`).
/// Tính toán trung gian trên `u128` giúp loại bỏ hoàn toàn nguy cơ tràn số kể cả ở `u64::MAX`.
#[must_use]
pub const fn apply_discount(base_price: u64, discount_percent: u64) -> u64 {
    if discount_percent >= 100 {
        0
    } else {
        let factor = 100_u128 - discount_percent as u128;
        ((base_price as u128 * factor) / 100) as u64
    }
}

/// Hàm toàn phần bằng cách **Thu hẹp Đầu vào** (`DiscountPct`):
/// đầu vào đã bảo chứng `<= 100` nên không cần trả về `Result` và không bao giờ lỗi.
#[must_use]
pub const fn apply_discount_exact(base_price: u64, discount: DiscountPct) -> u64 {
    let factor = 100_u128 - discount.get() as u128;
    ((base_price as u128 * factor) / 100) as u64
}

/// Hàm toàn phần bằng cách **Mở rộng Đầu ra** (`Result`):
/// kiểm tra `discount_percent <= 100` ngay tại biên hàm.
pub fn apply_discount_checked(base_price: u64, discount_percent: u8) -> Result<u64, BillingError> {
    let pct = DiscountPct::new(discount_percent)?;
    Ok(apply_discount_exact(base_price, pct))
}

/// Hàm toàn phần chia hóa đơn cho nhiều người bằng **Thu hẹp Đầu vào** (`NonZeroU32`):
/// trạng thái chia cho `0` hoàn toàn không thể biểu diễn được trong hệ thống kiểu.
#[must_use]
pub const fn split_bill_total(total: u64, people: NonZeroU32) -> (u64, u64) {
    let divisor = people.get() as u64;
    (total / divisor, total % divisor)
}

/// Hàm toàn phần chia hóa đơn bằng **Mở rộng Đầu ra** (`Option`):
/// trả về `None` thay vì `panic!` khi `people == 0`.
#[must_use]
pub const fn split_bill_checked(total: u64, people: u32) -> Option<(u64, u64)> {
    match NonZeroU32::new(people) {
        Some(nz) => Some(split_bill_total(total, nz)),
        None => None,
    }
}

/// Hàm toàn phần phân hạng dòng hàng bằng biểu thức `match` không cần biến `mut`.
#[must_use]
pub const fn classify_line_tier(line_total: u64) -> LineTier {
    match line_total {
        0..=19_999 => LineTier::Micro,
        20_000..=49_999 => LineTier::Standard,
        50_000..=149_999 => LineTier::Priority,
        150_000..=u64::MAX => LineTier::Enterprise,
    }
}

/// Truy xuất phần tử an toàn (toàn phần): tránh sập `index out of bounds` của `items[index]`.
#[must_use]
pub fn safe_get_item(items: &[Item], index: usize) -> Option<&Item> {
    items.get(index)
}

/// Cắt tiền tố chuỗi an toàn theo ranh giới ký tự `UTF-8` (toàn phần):
/// tránh bẫy `panic!` của `&text[..max_bytes]` khi cắt ngang ký tự tiếng Việt đa byte.
pub fn safe_utf8_prefix(text: &str, max_bytes: usize) -> Result<&str, BillingError> {
    if max_bytes <= text.len() && text.is_char_boundary(max_bytes) {
        Ok(&text[..max_bytes])
    } else {
        Err(BillingError::InvalidUtf8Boundary {
            requested: max_bytes,
            len: text.len(),
        })
    }
}

/// Hàm thuần túy, tất định và **lũy đẳng** (`f(f(x)) == f(x)`):
/// chuẩn hóa tên mặt hàng hoặc họ tên bằng cách gộp khoảng trắng thừa và chuyển chữ hoa Unicode.
#[must_use]
pub fn normalize_name(full_name: &str) -> String {
    full_name
        .split_whitespace()
        .collect::<Vec<&str>>()
        .join(" ")
        .to_uppercase()
}

/// Hàm kiểm chứng tính chất **Minh bạch Tham chiếu (Referential Transparency)**:
/// gọi hàm thuần túy hai lần cho tổng giống hệt lưu giá trị trung gian rồi cộng đôi.
#[must_use]
pub fn verify_equational_equivalence(item: &Item) -> bool {
    let direct_double = subtotal(item).saturating_add(subtotal(item));
    let cached = subtotal(item);
    let substituted_double = cached.saturating_add(cached);
    direct_double == substituted_double
}

// ============================================================================
// ĐỐI CHIẾU HAI PHONG CÁCH: MỆNH LỆNH VS KHAI BÁO ĐƯỜNG ỐNG
// ============================================================================

/// CÁCH 1: Phong cách Mệnh lệnh (Imperative)
/// Dùng biến trạng thái khả biến `mut` và vòng lặp thao tác từng bước trên bộ tích lũy.
#[must_use]
pub fn process_imperative(list: &[Item]) -> (u64, Vec<String>) {
    let mut total_revenue: u64 = 0;
    let mut names: Vec<String> = Vec::new();

    for item in list {
        if item.is_paid {
            let line_total = subtotal(item);
            if line_total >= MIN_LINE_TOTAL {
                total_revenue = total_revenue.saturating_add(line_total);
                names.push(item.product_name.clone());
            }
        }
    }

    (total_revenue, names)
}

/// CÁCH 2: Phong cách Lập trình Hàm Khai báo (Declarative Pipeline)
/// Không có biến `mut` lộ ra ở tầng nghiệp vụ; dữ liệu chảy qua các bộ điều hợp bất biến.
#[must_use]
pub fn process_declarative(list: &[Item]) -> (u64, Vec<String>) {
    let total_revenue: u64 = list
        .iter()
        .filter(|item| item.is_paid)
        .map(subtotal)
        .filter(|&amount| amount >= MIN_LINE_TOTAL)
        .sum();

    let names: Vec<String> = list
        .iter()
        .filter(|item| item.is_paid && subtotal(item) >= MIN_LINE_TOTAL)
        .map(|item| item.product_name.clone())
        .collect();

    (total_revenue, names)
}

// ============================================================================
// LÕI THUẦN HÀM (FUNCTIONAL CORE): TỔNG HỢP BÁO CÁO TOÀN PHẦN KHÔNG SIDE-EFFECT
// ============================================================================

/// Tạo báo cáo hóa đơn hoàn chỉnh bằng đường ống thuần túy:
/// - Không chạm tới `I/O`, không sửa đổi `list`, không dùng `.unwrap()`.
/// - Phát hiện tràn số học ngay tại từng dòng hàng qua `checked_subtotal` và `checked_add`.
pub fn build_invoice_report(
    list: &[Item],
    discount: DiscountPct,
    min_line_total: u64,
) -> Result<InvoiceReport, BillingError> {
    struct Acc {
        gross: u64,
        names: Vec<String>,
        paid: usize,
        unpaid: usize,
        below: usize,
        tiers: TierSummary,
    }

    let init = Acc {
        gross: 0,
        names: Vec::new(),
        paid: 0,
        unpaid: 0,
        below: 0,
        tiers: TierSummary::default(),
    };

    let acc = list.iter().try_fold(init, |mut state, item| {
        if item.product_name.trim().is_empty() {
            return Err(BillingError::EmptyLabel);
        }

        let line_total = checked_subtotal(item.unit_price, item.quantity).ok_or_else(|| {
            BillingError::ArithmeticOverflow {
                sku: item.sku.clone(),
            }
        })?;

        state.tiers = match classify_line_tier(line_total) {
            LineTier::Micro => TierSummary {
                micro: state.tiers.micro + 1,
                ..state.tiers
            },
            LineTier::Standard => TierSummary {
                standard: state.tiers.standard + 1,
                ..state.tiers
            },
            LineTier::Priority => TierSummary {
                priority: state.tiers.priority + 1,
                ..state.tiers
            },
            LineTier::Enterprise => TierSummary {
                enterprise: state.tiers.enterprise + 1,
                ..state.tiers
            },
        };

        if !item.is_paid {
            state.unpaid += 1;
            return Ok(state);
        }

        state.paid += 1;
        if line_total < min_line_total {
            state.below += 1;
            return Ok(state);
        }

        state.gross = state.gross.checked_add(line_total).ok_or_else(|| {
            BillingError::ArithmeticOverflow {
                sku: item.sku.clone(),
            }
        })?;
        state.names.push(item.product_name.clone());
        Ok(state)
    })?;

    let net_after_discount = apply_discount_exact(acc.gross, discount);

    Ok(InvoiceReport {
        gross_qualifying_total: acc.gross,
        net_after_discount,
        qualifying_names: acc.names,
        paid_items_count: acc.paid,
        unpaid_items_count: acc.unpaid,
        below_threshold_count: acc.below,
        tier_summary: acc.tiers,
    })
}

/// Hàm thuần túy định dạng văn bản báo cáo — tách rời hoàn toàn khâu dựng chuỗi khỏi lệnh `println!`.
#[must_use]
pub fn format_invoice_lines(report: &InvoiceReport, people: NonZeroU32) -> Vec<String> {
    let (per_person, remainder) = split_bill_total(report.net_after_discount, people);
    vec![
        format!(
            "Tổng gộp đạt chuẩn      : {} đồng",
            report.gross_qualifying_total
        ),
        format!(
            "Tổng thực thu sau giảm  : {} đồng",
            report.net_after_discount
        ),
        format!(
            "Chia đều {} người        : {} đồng/người (dư {} đồng)",
            people.get(),
            per_person,
            remainder
        ),
        format!(
            "Thống kê dòng           : {} đã trả ({} dưới ngưỡng), {} chưa trả",
            report.paid_items_count, report.below_threshold_count, report.unpaid_items_count
        ),
        format!(
            "Phân hạng               : Micro={}, Standard={}, Priority={}, Enterprise={}",
            report.tier_summary.micro,
            report.tier_summary.standard,
            report.tier_summary.priority,
            report.tier_summary.enterprise
        ),
        format!("Mặt hàng đạt chuẩn      : {:?}", report.qualifying_names),
    ]
}

fn sample_cart() -> Vec<Item> {
    vec![
        Item {
            sku: String::from("SP-01"),
            product_name: String::from("Sổ tay Lập trình Rust"),
            unit_price: 45_000,
            quantity: 2,
            is_paid: true, // Thành tiền = 90.000 (Priority, đạt chuẩn >= 50.000)
        },
        Item {
            sku: String::from("SP-02"),
            product_name: String::from("Bút bi kỹ thuật"),
            unit_price: 15_000,
            quantity: 1,
            is_paid: true, // Thành tiền = 15.000 (Micro, bị loại do < 50.000)
        },
        Item {
            sku: String::from("SP-03"),
            product_name: String::from("Bàn phím cơ không dây"),
            unit_price: 180_000,
            quantity: 1,
            is_paid: false, // Thành tiền = 180.000 (Enterprise, chưa thanh toán)
        },
        Item {
            sku: String::from("SP-04"),
            product_name: String::from("Chuột công thái học"),
            unit_price: 75_000,
            quantity: 1,
            is_paid: true, // Thành tiền = 75.000 (Priority, đạt chuẩn >= 50.000)
        },
    ]
}

// ============================================================================
// VỎ MỆNH LỆNH (IMPERATIVE SHELL): ĐIỂM DUY NHẤT THỰC HIỆN I/O RA MÀN HÌNH
// ============================================================================

fn main() {
    println!("============================================================");
    println!("  CHƯƠNG 13: BẤT BIẾN, MINH BẠCH THAM CHIẾU & HÀM TOÀN PHẦN");
    println!("============================================================");

    let cart = sample_cart();
    let (revenue_imp, names_imp) = process_imperative(&cart);
    let (revenue_dec, names_dec) = process_declarative(&cart);
    assert_eq!((revenue_imp, &names_imp), (revenue_dec, &names_dec));

    println!("Tổng số mặt hàng đầu vào : {}", cart.len());
    println!(
        "CTFE hằng số biên dịch   : {:?}",
        COMPILETIME_SAMPLE_SUBTOTAL
    );
    println!("Kết quả Mệnh lệnh        : {revenue_imp} đồng | {names_imp:?}");
    println!("Kết quả Khai báo         : {revenue_dec} đồng | {names_dec:?}");

    let discount = DiscountPct::new(10).expect("10% luôn nằm trong 0..=100");
    let report = build_invoice_report(&cart, discount, MIN_LINE_TOTAL)
        .expect("giỏ hàng mẫu hợp lệ không tràn số");
    let three_people = NonZeroU32::new(3).expect("3 khác 0");

    println!("\n[Báo cáo từ Lõi Thuần Hàm]:");
    for line in format_invoice_lines(&report, three_people) {
        println!("- {line}");
    }

    if let Some(first) = safe_get_item(&cart, 0) {
        println!(
            "\nChuẩn hóa tên đầu tiên   : {} (lũy đẳng={})",
            normalize_name(&format!("  {}  ", first.product_name)),
            normalize_name(&normalize_name(&first.product_name))
                == normalize_name(&first.product_name)
        );
        if let Ok(prefix) = safe_utf8_prefix(&first.product_name, 4) {
            println!("Tiền tố UTF-8 an toàn    : '{prefix}'");
        }
    }
    println!("============================================================");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(sku: &str, name: &str, unit_price: u64, quantity: u32, is_paid: bool) -> Item {
        Item {
            sku: sku.to_string(),
            product_name: name.to_string(),
            unit_price,
            quantity,
            is_paid,
        }
    }

    #[test]
    fn test_01_imperative_and_declarative_agree_on_sample_cart() {
        let cart = sample_cart();
        let expected = (
            165_000,
            vec![
                String::from("Sổ tay Lập trình Rust"),
                String::from("Chuột công thái học"),
            ],
        );
        assert_eq!(process_imperative(&cart), expected);
        assert_eq!(process_declarative(&cart), expected);
    }

    #[test]
    fn test_02_both_pipelines_handle_empty_and_all_unpaid_carts() {
        let empty: Vec<Item> = Vec::new();
        assert_eq!(process_imperative(&empty), (0, Vec::new()));
        assert_eq!(process_declarative(&empty), (0, Vec::new()));

        let unpaid_only = vec![item("U-1", "Món chưa trả", 200_000, 2, false)];
        assert_eq!(process_imperative(&unpaid_only), (0, Vec::new()));
        assert_eq!(process_declarative(&unpaid_only), (0, Vec::new()));
    }

    #[test]
    fn test_03_declarative_preserves_input_slice_immutability() {
        let original = sample_cart();
        let snapshot = original.clone();
        let _ = process_declarative(&original);
        let _ = build_invoice_report(&original, DiscountPct::new(20).unwrap(), MIN_LINE_TOTAL);
        assert_eq!(original, snapshot);
    }

    #[test]
    fn test_04_checked_subtotal_handles_valid_zero_and_overflow() {
        assert_eq!(checked_subtotal(45_000, 2), Some(90_000));
        assert_eq!(checked_subtotal(u64::MAX, 0), Some(0));
        assert_eq!(checked_subtotal(u64::MAX, 1), Some(u64::MAX));
        assert_eq!(checked_subtotal(u64::MAX, 2), None);
    }

    #[test]
    fn test_05_compile_time_const_fn_subtotal_matches_runtime() {
        let cart = sample_cart();
        assert_eq!(COMPILETIME_SAMPLE_SUBTOTAL, Some(90_000));
        assert_eq!(
            COMPILETIME_SAMPLE_SUBTOTAL,
            checked_subtotal(cart[0].unit_price, cart[0].quantity)
        );
    }

    #[test]
    fn test_06_saturated_subtotal_is_total_at_u64_max() {
        let huge = item("BIG-1", "Máy chủ", u64::MAX, 3, true);
        assert_eq!(subtotal(&huge), u64::MAX);
    }

    #[test]
    fn test_07_apply_discount_exact_and_clamped_no_overflow_at_u64_max() {
        assert_eq!(apply_discount(165_000, 10), 148_500);
        assert_eq!(apply_discount(165_000, 0), 165_000);
        assert_eq!(apply_discount(165_000, 150), 0);

        let ten_pct = DiscountPct::new(10).unwrap();
        assert_eq!(apply_discount_exact(165_000, ten_pct), 148_500);
        let max_ten_pct = apply_discount_exact(u64::MAX, ten_pct);
        assert_eq!(max_ten_pct, ((u64::MAX as u128 * 90) / 100) as u64);
    }

    #[test]
    fn test_08_discount_pct_smart_constructor_enforces_zero_to_hundred() {
        assert_eq!(DiscountPct::new(0).unwrap().get(), 0);
        assert_eq!(DiscountPct::try_from(100).unwrap().get(), 100);
        assert_eq!(
            DiscountPct::new(101),
            Err(BillingError::DiscountOutOfRange(101))
        );
        assert_eq!(
            DiscountPct::try_from(255),
            Err(BillingError::DiscountOutOfRange(255))
        );
    }

    #[test]
    fn test_09_apply_discount_checked_rejects_out_of_range_and_accepts_boundaries() {
        assert_eq!(apply_discount_checked(200_000, 25), Ok(150_000));
        assert_eq!(apply_discount_checked(200_000, 100), Ok(0));
        assert_eq!(
            apply_discount_checked(200_000, 101),
            Err(BillingError::DiscountOutOfRange(101))
        );
    }

    #[test]
    fn test_10_split_bill_total_with_nonzero_u32_never_panics() {
        let three = NonZeroU32::new(3).unwrap();
        assert_eq!(split_bill_total(148_500, three), (49_500, 0));
        assert_eq!(split_bill_total(100_000, three), (33_333, 1));
        assert_eq!(split_bill_total(0, NonZeroU32::new(1).unwrap()), (0, 0));
        assert_eq!(
            split_bill_total(10, NonZeroU32::new(u32::MAX).unwrap()),
            (0, 10)
        );
    }

    #[test]
    fn test_11_split_bill_checked_returns_none_for_zero_divisor() {
        assert_eq!(split_bill_checked(100_000, 0), None);
        assert_eq!(split_bill_checked(100_000, 4), Some((25_000, 0)));
    }

    #[test]
    fn test_12_safe_get_item_total_indexing_boundaries() {
        let cart = sample_cart();
        assert_eq!(
            safe_get_item(&cart, 0).map(|it| it.sku.as_str()),
            Some("SP-01")
        );
        assert_eq!(
            safe_get_item(&cart, cart.len() - 1).map(|it| it.sku.as_str()),
            Some("SP-04")
        );
        assert_eq!(safe_get_item(&cart, cart.len()), None);
        assert_eq!(safe_get_item(&cart, usize::MAX), None);
    }

    #[test]
    fn test_13_safe_utf8_prefix_prevents_multibyte_panic() {
        let text = "Sổ tay Rust"; // 'S' (1B) + 'ổ' (3B: byte 1..4) + ' ' (1B)
        assert_eq!(safe_utf8_prefix(text, 0), Ok(""));
        assert_eq!(safe_utf8_prefix(text, 1), Ok("S"));
        assert_eq!(safe_utf8_prefix(text, 4), Ok("Sổ"));
        assert_eq!(
            safe_utf8_prefix(text, 2),
            Err(BillingError::InvalidUtf8Boundary {
                requested: 2,
                len: text.len()
            })
        );
        assert_eq!(
            safe_utf8_prefix(text, 999),
            Err(BillingError::InvalidUtf8Boundary {
                requested: 999,
                len: text.len()
            })
        );
    }

    #[test]
    fn test_14_normalize_name_is_pure_deterministic_and_idempotent() {
        let raw = "   nguyễn   văn\t an   ";
        let once = normalize_name(raw);
        let twice = normalize_name(&once);
        let third = normalize_name(raw);

        assert_eq!(once, "NGUYỄN VĂN AN");
        assert_eq!(once, twice);
        assert_eq!(once, third);
        assert_eq!(raw, "   nguyễn   văn\t an   ");
    }

    #[test]
    fn test_15_classify_line_tier_expression_oriented_boundaries() {
        assert_eq!(classify_line_tier(0), LineTier::Micro);
        assert_eq!(classify_line_tier(19_999), LineTier::Micro);
        assert_eq!(classify_line_tier(20_000), LineTier::Standard);
        assert_eq!(classify_line_tier(49_999), LineTier::Standard);
        assert_eq!(classify_line_tier(50_000), LineTier::Priority);
        assert_eq!(classify_line_tier(149_999), LineTier::Priority);
        assert_eq!(classify_line_tier(150_000), LineTier::Enterprise);
        assert_eq!(classify_line_tier(u64::MAX), LineTier::Enterprise);
    }

    #[test]
    fn test_16_build_invoice_report_aggregates_counts_tiers_and_net() {
        let cart = sample_cart();
        let report =
            build_invoice_report(&cart, DiscountPct::new(10).unwrap(), MIN_LINE_TOTAL).unwrap();
        assert_eq!(report.gross_qualifying_total, 165_000);
        assert_eq!(report.net_after_discount, 148_500);
        assert_eq!(
            report.qualifying_names,
            vec!["Sổ tay Lập trình Rust", "Chuột công thái học"]
        );
        assert_eq!(report.paid_items_count, 3);
        assert_eq!(report.unpaid_items_count, 1);
        assert_eq!(report.below_threshold_count, 1);
        assert_eq!(
            report.tier_summary,
            TierSummary {
                micro: 1,
                standard: 0,
                priority: 2,
                enterprise: 1,
            }
        );
    }

    #[test]
    fn test_17_build_invoice_report_detects_line_overflow_without_panicking() {
        let overflow_cart = vec![item("OV-1", "Hàng siêu đắt", u64::MAX, 2, true)];
        let err =
            build_invoice_report(&overflow_cart, DiscountPct::zero(), MIN_LINE_TOTAL).unwrap_err();
        assert_eq!(
            err,
            BillingError::ArithmeticOverflow {
                sku: "OV-1".to_string()
            }
        );
    }

    #[test]
    fn test_18_build_invoice_report_detects_running_sum_overflow_without_panicking() {
        let sum_overflow_cart = vec![
            item("S-1", "Lô 1", u64::MAX - 10, 1, true),
            item("S-2", "Lô 2", 60_000, 1, true),
        ];
        let err = build_invoice_report(&sum_overflow_cart, DiscountPct::zero(), MIN_LINE_TOTAL)
            .unwrap_err();
        assert_eq!(
            err,
            BillingError::ArithmeticOverflow {
                sku: "S-2".to_string()
            }
        );
    }

    #[test]
    fn test_19_build_invoice_report_rejects_empty_product_label() {
        let bad_cart = vec![item("BAD-1", "   \t ", 50_000, 1, true)];
        assert_eq!(
            build_invoice_report(&bad_cart, DiscountPct::zero(), MIN_LINE_TOTAL),
            Err(BillingError::EmptyLabel)
        );
    }

    #[test]
    fn test_20_referential_transparency_equational_substitution_holds() {
        for it in &sample_cart() {
            assert!(verify_equational_equivalence(it));
        }
        let max_it = item("MAX", "Max", u64::MAX, 1, true);
        assert!(verify_equational_equivalence(&max_it));
    }

    #[test]
    fn test_21_format_invoice_lines_pure_core_separates_io_from_logic() {
        let report = build_invoice_report(
            &sample_cart(),
            DiscountPct::new(10).unwrap(),
            MIN_LINE_TOTAL,
        )
        .unwrap();
        let lines = format_invoice_lines(&report, NonZeroU32::new(3).unwrap());
        assert_eq!(lines.len(), 6);
        assert!(lines[0].contains("165000 đồng"));
        assert!(lines[1].contains("148500 đồng"));
        assert!(lines[2].contains("49500 đồng/người (dư 0 đồng)"));
    }

    #[test]
    fn test_22_process_declarative_boundary_at_exact_min_line_total() {
        let items = vec![
            item("EX-1", "Dưới ngưỡng 1đ", MIN_LINE_TOTAL - 1, 1, true),
            item("EX-2", "Đúng ngưỡng", MIN_LINE_TOTAL, 1, true),
        ];
        let (rev, names) = process_declarative(&items);
        assert_eq!(rev, MIN_LINE_TOTAL);
        assert_eq!(names, vec!["Đúng ngưỡng".to_string()]);
        assert_eq!(process_imperative(&items), (rev, names));
    }

    #[test]
    fn test_23_zero_discount_pct_preserves_gross_total_identity() {
        for gross in [0_u64, 1, 50_000, 999_999, u64::MAX] {
            assert_eq!(apply_discount_exact(gross, DiscountPct::zero()), gross);
        }
    }

    #[test]
    fn test_24_billing_error_and_tier_display_messages_are_descriptive() {
        assert!(BillingError::DivisionByZero.to_string().contains("0 người"));
        assert!(
            BillingError::DiscountOutOfRange(120)
                .to_string()
                .contains("120%")
        );
        assert!(LineTier::Enterprise.to_string().contains(">=150k"));
        assert!(LineTier::Micro.to_string().contains("<20k"));
    }
}
