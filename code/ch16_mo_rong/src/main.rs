#![forbid(unsafe_code)]

//! Chương 16 (Mở rộng): Bộ công cụ Đường ống Iterator Đầy đủ của Rust 2024.
//!
//! Bao phủ toàn bộ bộ điều hợp (adapters), hàm tiêu thụ (consumers), bộ ba trait
//! `IntoIterator` / `FromIterator` / `Extend`, sự khác biệt giữa tính kết hợp và
//! tính giao hoán qua `fold` vs `rfold`, `peekable`, `try_fold`, `scan`, `partition`,
//! cùng các trait mở rộng `DoubleEndedIterator`, `ExactSizeIterator` và `FusedIterator`.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::{self, Display};
use std::iter::FusedIterator;

// ============================================================================
// PHẦN 1: TỰ CÀI ĐẶT ITERATOR MỘT CHIỀU & HAI CHIỀU
// ============================================================================

/// Bộ đếm ngược một chiều: chỉ cài duy nhất `next()` trên `Iterator`
/// (kèm `FusedIterator`) để minh họa việc mở khóa hàng chục phương thức miễn phí.
///
/// Lưu ý thiết kế: cố ý KHÔNG cài `DoubleEndedIterator` cho `Countdown` để
/// phân biệt rõ lý do `.rev()` / `.rfold()` đòi hỏi iterator hai đầu.
#[derive(Debug, Clone)]
pub struct Countdown {
    current: u32,
}

impl Countdown {
    /// Tạo bộ đếm ngược từ `start` về `1`.
    pub fn new(start: u32) -> Self {
        Self { current: start }
    }
}

impl Iterator for Countdown {
    type Item = u32;

    fn next(&mut self) -> Option<Self::Item> {
        if self.current == 0 {
            None
        } else {
            let value = self.current;
            self.current -= 1;
            Some(value)
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let rem = self.current as usize;
        (rem, Some(rem))
    }
}

impl ExactSizeIterator for Countdown {
    fn len(&self) -> usize {
        self.current as usize
    }
}

impl FusedIterator for Countdown {}

/// Dải đếm hai đầu `start..=end` hỗ trợ đầy đủ `DoubleEndedIterator`,
/// `ExactSizeIterator` và `FusedIterator` để chạy trực tiếp `.rev()` và `.rfold()`.
#[derive(Debug, Clone)]
pub struct DualRange {
    front: u32,
    back: u32,
    done: bool,
}

impl DualRange {
    /// Tạo dải đóng `[start, end]`. Nếu `start > end`, iterator rỗng.
    pub fn new(start: u32, end: u32) -> Self {
        Self {
            front: start,
            back: end,
            done: start > end,
        }
    }
}

impl Iterator for DualRange {
    type Item = u32;

    fn next(&mut self) -> Option<Self::Item> {
        if self.done {
            return None;
        }
        let value = self.front;
        if self.front == self.back {
            self.done = true;
        } else {
            self.front += 1;
        }
        Some(value)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let rem = self.len();
        (rem, Some(rem))
    }
}

impl DoubleEndedIterator for DualRange {
    fn next_back(&mut self) -> Option<Self::Item> {
        if self.done {
            return None;
        }
        let value = self.back;
        if self.front == self.back {
            self.done = true;
        } else {
            self.back -= 1;
        }
        Some(value)
    }
}

impl ExactSizeIterator for DualRange {
    fn len(&self) -> usize {
        if self.done {
            0
        } else {
            (self.back - self.front) as usize + 1
        }
    }
}

impl FusedIterator for DualRange {}

// ============================================================================
// PHẦN 2: BỘ BA TRAIT HẬU TRƯỜNG (IntoIterator, FromIterator, Extend)
// ============================================================================

/// Giỏ hàng minh họa một kiểu tự định nghĩa cư xử tự nhiên như `Vec`:
/// hỗ trợ `for x in cart`, `for x in &cart`, `for x in &mut cart`,
/// `collect::<Cart>()` và `cart.extend(...)`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Cart {
    items: Vec<String>,
}

impl Cart {
    /// Tạo giỏ hàng từ danh sách tên sản phẩm ban đầu.
    pub fn new(items: Vec<String>) -> Self {
        Self { items }
    }

    /// Trả về lát cắt các mặt hàng trong giỏ.
    pub fn items(&self) -> &[String] {
        &self.items
    }
}

impl IntoIterator for Cart {
    type Item = String;
    type IntoIter = std::vec::IntoIter<String>;

    fn into_iter(self) -> Self::IntoIter {
        self.items.into_iter()
    }
}

impl<'a> IntoIterator for &'a Cart {
    type Item = &'a String;
    type IntoIter = std::slice::Iter<'a, String>;

    fn into_iter(self) -> Self::IntoIter {
        self.items.iter()
    }
}

impl<'a> IntoIterator for &'a mut Cart {
    type Item = &'a mut String;
    type IntoIter = std::slice::IterMut<'a, String>;

    fn into_iter(self) -> Self::IntoIter {
        self.items.iter_mut()
    }
}

impl FromIterator<String> for Cart {
    fn from_iter<I: IntoIterator<Item = String>>(iter: I) -> Self {
        Self {
            items: iter.into_iter().collect(),
        }
    }
}

impl Extend<String> for Cart {
    fn extend<I: IntoIterator<Item = String>>(&mut self, iter: I) {
        self.items.extend(iter);
    }
}

// ============================================================================
// PHẦN 3: MIỀN DỮ LIỆU & ĐƯỜNG ỐNG PHÂN TÍCH GIAO DỊCH
// ============================================================================

/// Lỗi phân tích bản ghi giao dịch thô.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TradeError {
    WrongColumnCount(String),
    EmptyField(&'static str),
    InvalidAmount(String),
}

impl Display for TradeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WrongColumnCount(raw) => write!(f, "sai số cột trong dòng '{raw}'"),
            Self::EmptyField(field) => write!(f, "trường '{field}' bị trống"),
            Self::InvalidAmount(raw) => write!(f, "số tiền không hợp lệ: '{raw}'"),
        }
    }
}

impl std::error::Error for TradeError {}

/// Bản ghi giao dịch đã làm sạch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trade {
    pub id: String,
    pub region: String,
    pub amount: u64,
}

/// Phân tích nghiêm ngặt một dòng `"MÃ | KHU_VỰC | SỐ_TIỀN"`, giữ nguyên nguyên nhân lỗi.
pub fn parse_trade_strict(line: &str) -> Result<Trade, TradeError> {
    let mut parts = line.split('|').map(str::trim);
    let id = parts
        .next()
        .ok_or_else(|| TradeError::WrongColumnCount(line.to_string()))?;
    let region = parts
        .next()
        .ok_or_else(|| TradeError::WrongColumnCount(line.to_string()))?;
    let amount_raw = parts
        .next()
        .ok_or_else(|| TradeError::WrongColumnCount(line.to_string()))?;
    if parts.next().is_some() {
        return Err(TradeError::WrongColumnCount(line.to_string()));
    }
    if id.is_empty() {
        return Err(TradeError::EmptyField("id"));
    }
    if region.is_empty() {
        return Err(TradeError::EmptyField("region"));
    }
    let amount = amount_raw
        .parse::<u64>()
        .map_err(|_| TradeError::InvalidAmount(amount_raw.to_string()))?;

    Ok(Trade {
        id: id.to_string(),
        region: region.to_string(),
        amount,
    })
}

/// Phân tích khoan dung phục vụ `filter_map`: trả `None` nếu dòng hỏng.
pub fn parse_trade(line: &str) -> Option<Trade> {
    parse_trade_strict(line).ok()
}

/// Nạp khoan dung bằng `filter_map`, bỏ qua dòng lỗi.
pub fn ingest_lenient<'a, I>(lines: I) -> Vec<Trade>
where
    I: IntoIterator<Item = &'a str>,
{
    lines.into_iter().filter_map(parse_trade).collect()
}

/// Nạp nghiêm ngặt bằng `collect::<Result<Vec<Trade>, TradeError>>()`.
pub fn ingest_strict<'a, I>(lines: I) -> Result<Vec<Trade>, TradeError>
where
    I: IntoIterator<Item = &'a str>,
{
    lines.into_iter().map(parse_trade_strict).collect()
}

/// Tổng hợp doanh thu theo khu vực qua `fold` + `BTreeMap::entry` cho thứ tự tất định.
pub fn revenue_by_region(trades: &[Trade]) -> BTreeMap<String, u64> {
    trades.iter().fold(BTreeMap::new(), |mut acc, trade| {
        *acc.entry(trade.region.clone()).or_insert(0) += trade.amount;
        acc
    })
}

/// Tính tổng doanh thu lũy kế ở từng bước bằng `scan`.
pub fn cumulative_amounts(trades: &[Trade]) -> Vec<u64> {
    trades
        .iter()
        .scan(0u64, |running, trade| {
            *running += trade.amount;
            Some(*running)
        })
        .collect()
}

/// Gom các lần xuất hiện liên tiếp giống nhau bằng `peekable()` mà không tiêu thụ quá phần tử biên.
pub fn compress_consecutive_runs<'a, I>(items: I) -> Vec<(&'a str, usize)>
where
    I: IntoIterator<Item = &'a str>,
{
    let mut iter = items.into_iter().peekable();
    let mut runs = Vec::new();
    while let Some(current) = iter.next() {
        let mut count = 1usize;
        while iter.peek() == Some(&current) {
            iter.next();
            count += 1;
        }
        runs.push((current, count));
    }
    runs
}

/// Đối chiếu `fold` (trái) và `rfold` (phải) cho phép cộng, nối chuỗi và trung bình.
#[allow(clippy::unnecessary_fold)]
pub fn fold_vs_rfold_demo(values: &[i32]) -> ((i32, i32), (String, String), (i32, i32)) {
    // 1. Cộng: kết hợp + giao hoán -> hai chiều giống nhau
    let add_left = values.iter().fold(0, |a, b| a + b);
    let add_right = values.iter().rfold(0, |a, b| a + b);

    // 2. Nối chuỗi: kết hợp nhưng KHÔNG giao hoán -> hai chiều khác nhau
    let concat_left = values.iter().fold(String::new(), |a, b| a + &b.to_string());
    let concat_right = values
        .iter()
        .rfold(String::new(), |a, b| a + &b.to_string());

    // 3. Lấy trung bình: giao hoán nhưng KHÔNG kết hợp -> fold và rfold lệch nhau!
    let avg_left = values
        .iter()
        .copied()
        .reduce(|a, b| (a + b) / 2)
        .unwrap_or(0);
    let avg_right = values
        .iter()
        .copied()
        .rfold(None, |acc, x| {
            Some(match acc {
                None => x,
                Some(prev) => (prev + x) / 2,
            })
        })
        .unwrap_or(0);

    (
        (add_left, add_right),
        (concat_left, concat_right),
        (avg_left, avg_right),
    )
}

fn raw_data() -> Vec<&'static str> {
    vec![
        "GD-001 | Hà Nội       | 1250000",
        "GD-002 | TP.HCM       | 890000",
        "dòng hỏng không có dấu gạch",
        "GD-003 | Đà Nẵng      | 450000",
        "GD-004 | Hà Nội       | không phải số",
        "GD-005 | TP.HCM       | 2100000",
        "GD-006 | Hà Nội       | 320000",
        "       |              | 999",
        "GD-007 | Cần Thơ      | 780000",
    ]
}

fn main() {
    println!("============================================================");
    println!("        BỘ CÔNG CỤ ITERATOR ĐẦY ĐỦ CỦA RUST 2024           ");
    println!("============================================================");

    let raw = raw_data();
    println!("\nDữ liệu thô: {} dòng (có cả dòng hỏng)", raw.len());

    // 1. filter_map vs strict collect
    let trades = ingest_lenient(raw.iter().copied());
    println!(
        "\n1. filter_map: {} dòng hợp lệ / {} dòng thô",
        trades.len(),
        raw.len()
    );
    for g in trades.iter().take(3) {
        println!("   {:?}", g);
    }

    // 2. any / all / find / position (ngắn mạch)
    println!("\n2. any / all / find / position (ngắn mạch)");
    println!(
        "   Có giao dịch > 2 triệu?       : {}",
        trades.iter().any(|g| g.amount > 2_000_000)
    );
    println!(
        "   Mọi giao dịch > 100 nghìn?    : {}",
        trades.iter().all(|g| g.amount > 100_000)
    );
    println!(
        "   Giao dịch đầu ở Đà Nẵng       : {:?}",
        trades.iter().find(|g| g.region == "Đà Nẵng").map(|g| &g.id)
    );
    println!(
        "   Vị trí đầu ở TP.HCM           : {:?}",
        trades.iter().position(|g| g.region == "TP.HCM")
    );

    // 3. min_by_key / max_by_key & partition
    println!("\n3. min_by_key / max_by_key & partition");
    println!(
        "   Nhỏ nhất: {:?} | Lớn nhất: {:?}",
        trades
            .iter()
            .min_by_key(|g| g.amount)
            .map(|g| (&g.id, g.amount)),
        trades
            .iter()
            .max_by_key(|g| g.amount)
            .map(|g| (&g.id, g.amount))
    );
    let (large, small): (Vec<&Trade>, Vec<&Trade>) =
        trades.iter().partition(|g| g.amount >= 800_000);
    println!(
        "   partition: {} đơn lớn, {} đơn nhỏ",
        large.len(),
        small.len()
    );

    // 4. fold / reduce / try_fold
    println!("\n4. fold / reduce / try_fold");
    let sum_reduce: Option<u64> = trades.iter().map(|g| g.amount).reduce(|a, b| a + b);
    let safe: Option<u64> = trades.iter().try_fold(0u64, |a, g| a.checked_add(g.amount));
    let overflowed: Option<u64> = [u64::MAX, 1]
        .iter()
        .try_fold(0u64, |a, b| a.checked_add(*b));
    println!("   reduce={sum_reduce:?}, try_fold={safe:?}, overflow={overflowed:?}");

    // 5. scan & peekable
    println!("\n5. scan & peekable");
    let cumulative = cumulative_amounts(&trades);
    println!("   scan (lũy kế): {cumulative:?}");
    let runs = compress_consecutive_runs(["HN", "HN", "HCM", "ĐN", "ĐN", "ĐN"]);
    println!("   peekable (nén chuỗi liên tiếp): {runs:?}");

    // 6. take_while / skip_while vs filter
    let numbers = [1, 3, 5, 4, 7, 9];
    let tw: Vec<i32> = numbers.iter().copied().take_while(|x| x % 2 == 1).collect();
    let sw: Vec<i32> = numbers.iter().copied().skip_while(|x| x % 2 == 1).collect();
    println!("\n6. take_while={tw:?}, skip_while={sw:?}");

    // 7. zip / unzip / chain / rev / step_by
    let ids: Vec<&str> = trades.iter().map(|g| g.id.as_str()).collect();
    let amounts: Vec<u64> = trades.iter().map(|g| g.amount).collect();
    let (ids_back, amounts_back): (Vec<&str>, Vec<u64>) =
        ids.iter().copied().zip(amounts.iter().copied()).unzip();
    let dual_rev: Vec<u32> = DualRange::new(1, 5).rev().collect();
    let stepped: Vec<i32> = (0..10).step_by(3).collect();
    println!(
        "\n7. unzip=({}, {}), DualRange.rev={dual_rev:?}, step_by(3)={stepped:?}",
        ids_back.len(),
        amounts_back.len()
    );

    // 8. flat_map / flatten
    let words: Vec<&str> = ["Rust rất nhanh", "và an toàn"]
        .iter()
        .flat_map(|s| s.split_whitespace())
        .collect();
    let clean_opts: Vec<i32> = [Some(1), None, Some(3)].into_iter().flatten().collect();
    println!("\n8. flat_map={words:?}, flatten(Option)={clean_opts:?}");

    // 9. collect nhiều kiểu đích & tổng hợp khu vực
    let unique_regions: HashSet<&str> = trades.iter().map(|g| g.region.as_str()).collect();
    let lookup: HashMap<&str, u64> = trades.iter().map(|g| (g.id.as_str(), g.amount)).collect();
    let by_region = revenue_by_region(&trades);
    println!(
        "\n9. HashSet len={}, GD-003={:?}, by_region={by_region:?}",
        unique_regions.len(),
        lookup.get("GD-003")
    );

    // 10. fold vs rfold
    let ((al, ar), (cl, cr), (vl, vr)) = fold_vs_rfold_demo(&[10, 3, 2]);
    println!(
        "\n10. fold vs rfold: cộng=({al},{ar}), chuỗi=({cl:?},{cr:?}), trung_bình=({vl},{vr})"
    );

    // 11. Countdown, Cart & Extend
    let cd_sum: u32 = Countdown::new(100).filter(|x| x % 7 == 0).sum();
    let mut cart: Cart = ["Bàn phím", "Chuột"]
        .into_iter()
        .map(String::from)
        .collect();
    cart.extend(["Màn hình".to_string()]);
    println!(
        "\n11. Countdown sum(mod 7)={cd_sum}, Cart={:?}",
        cart.items()
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_01_parse_trade_strict_reports_specific_errors() {
        assert_eq!(
            parse_trade_strict("GD-01 | Hà Nội | 500"),
            Ok(Trade {
                id: "GD-01".into(),
                region: "Hà Nội".into(),
                amount: 500
            })
        );
        assert!(matches!(
            parse_trade_strict("thiếu_cột"),
            Err(TradeError::WrongColumnCount(_))
        ));
        assert!(matches!(
            parse_trade_strict("A | B | 1 | DƯ"),
            Err(TradeError::WrongColumnCount(_))
        ));
        assert_eq!(
            parse_trade_strict("  | Hà Nội | 500"),
            Err(TradeError::EmptyField("id"))
        );
        assert_eq!(
            parse_trade_strict("GD-01 |   | 500"),
            Err(TradeError::EmptyField("region"))
        );
        assert_eq!(
            parse_trade_strict("GD-01 | Hà Nội | abc"),
            Err(TradeError::InvalidAmount("abc".into()))
        );
    }

    #[test]
    fn test_02_ingest_lenient_skips_bad_lines() {
        let trades = ingest_lenient(raw_data());
        assert_eq!(trades.len(), 6);
        assert_eq!(trades[0].id, "GD-001");
        assert_eq!(trades[5].id, "GD-007");
    }

    #[test]
    fn test_03_ingest_strict_traversable_fails_on_first_error() {
        let good = ["GD-1 | HN | 100", "GD-2 | HCM | 200"];
        assert_eq!(ingest_strict(good).unwrap().len(), 2);

        let bad = ["GD-1 | HN | 100", "DÒNG_SAI", "GD-3 | HN | x"];
        assert!(matches!(
            ingest_strict(bad),
            Err(TradeError::WrongColumnCount(_))
        ));
    }

    #[test]
    fn test_04_short_circuit_queries_any_all_find_position() {
        let trades = ingest_lenient(raw_data());
        assert!(trades.iter().any(|g| g.amount > 2_000_000));
        assert!(trades.iter().all(|g| g.amount > 100_000));
        assert_eq!(
            trades
                .iter()
                .find(|g| g.region == "Đà Nẵng")
                .map(|g| g.id.as_str()),
            Some("GD-003")
        );
        assert_eq!(trades.iter().position(|g| g.region == "TP.HCM"), Some(1));
        assert_eq!(trades.iter().position(|g| g.region == "Huế"), None);
    }

    #[test]
    fn test_05_min_by_key_and_max_by_key() {
        let trades = ingest_lenient(raw_data());
        assert_eq!(
            trades
                .iter()
                .min_by_key(|g| g.amount)
                .map(|g| g.id.as_str()),
            Some("GD-006")
        );
        assert_eq!(
            trades
                .iter()
                .max_by_key(|g| g.amount)
                .map(|g| g.id.as_str()),
            Some("GD-005")
        );
        let empty: Vec<Trade> = Vec::new();
        assert_eq!(empty.iter().min_by_key(|g| g.amount), None);
    }

    #[test]
    fn test_06_partition_splits_into_two_groups_in_one_pass() {
        let (evens, odds): (Vec<i32>, Vec<i32>) = (1..8).partition(|x| x % 2 == 0);
        assert_eq!(evens, vec![2, 4, 6]);
        assert_eq!(odds, vec![1, 3, 5, 7]);
    }

    #[test]
    #[allow(clippy::unnecessary_fold)]
    fn test_07_reduce_vs_fold_on_empty_and_non_empty() {
        let empty: Vec<u64> = Vec::new();
        assert_eq!(empty.iter().copied().reduce(|a, b| a + b), None);
        assert_eq!(empty.iter().copied().fold(0u64, |a, b| a + b), 0);
        assert_eq!([4u64, 5, 6].into_iter().reduce(|a, b| a + b), Some(15));
    }

    #[test]
    fn test_08_try_fold_stops_immediately_on_overflow() {
        use std::cell::Cell;
        let seen = Cell::new(0usize);
        let items = [u64::MAX - 5, 10, 1, 2];
        let result: Option<u64> = items
            .iter()
            .inspect(|_| seen.set(seen.get() + 1))
            .try_fold(0u64, |a, b| a.checked_add(*b));
        assert_eq!(result, None);
        assert_eq!(seen.get(), 2, "try_fold phải dừng ngay ở phần tử gây tràn");
    }

    #[test]
    fn test_09_scan_emits_running_cumulative_totals() {
        let trades = ingest_lenient(["A | HN | 100", "B | HN | 250", "C | HN | 50"]);
        assert_eq!(cumulative_amounts(&trades), vec![100, 350, 400]);

        // scan cũng có thể dừng sớm nếu closure trả None
        let capped: Vec<i32> = [2, 3, 10, 4]
            .into_iter()
            .scan(0, |acc, x| {
                *acc += x;
                if *acc > 10 { None } else { Some(*acc) }
            })
            .collect();
        assert_eq!(capped, vec![2, 5]);
    }

    #[test]
    fn test_10_peekable_compresses_runs_without_losing_boundary_item() {
        assert_eq!(
            compress_consecutive_runs(["A", "A", "B", "C", "C", "C", "A"]),
            vec![("A", 2), ("B", 1), ("C", 3), ("A", 1)]
        );
        assert_eq!(
            compress_consecutive_runs(std::iter::empty::<&str>()),
            vec![]
        );
    }

    #[test]
    fn test_11_take_while_and_skip_while_differ_from_filter() {
        let numbers = [1, 3, 5, 4, 7, 9];
        let tw: Vec<i32> = numbers.iter().copied().take_while(|x| x % 2 == 1).collect();
        let sw: Vec<i32> = numbers.iter().copied().skip_while(|x| x % 2 == 1).collect();
        let ft: Vec<i32> = numbers.iter().copied().filter(|x| x % 2 == 1).collect();
        assert_eq!(tw, vec![1, 3, 5]);
        assert_eq!(sw, vec![4, 7, 9]);
        assert_eq!(ft, vec![1, 3, 5, 7, 9]);
    }

    #[test]
    fn test_12_zip_unzip_chain_and_step_by() {
        let a = ["x", "y", "z"];
        let b = [10, 20];
        let zipped: Vec<(&str, i32)> = a.into_iter().zip(b).collect();
        assert_eq!(zipped, vec![("x", 10), ("y", 20)]);

        let (keys, vals): (Vec<&str>, Vec<i32>) = zipped.into_iter().unzip();
        assert_eq!(keys, vec!["x", "y"]);
        assert_eq!(vals, vec![10, 20]);

        let chained: Vec<i32> = (1..3).chain(10..12).collect();
        assert_eq!(chained, vec![1, 2, 10, 11]);

        let stepped: Vec<i32> = (0..10).step_by(3).collect();
        assert_eq!(stepped, vec![0, 3, 6, 9]);
    }

    #[test]
    fn test_13_flat_map_and_flatten_handle_nested_and_option() {
        let words: Vec<&str> = ["Rust nhanh", "và an toàn"]
            .into_iter()
            .flat_map(str::split_whitespace)
            .collect();
        assert_eq!(words, vec!["Rust", "nhanh", "và", "an", "toàn"]);

        let nested = vec![vec![1, 2], vec![], vec![3, 4]];
        assert_eq!(
            nested.into_iter().flatten().collect::<Vec<_>>(),
            vec![1, 2, 3, 4]
        );

        let opts = [Some(10), None, Some(30)];
        assert_eq!(opts.into_iter().flatten().collect::<Vec<_>>(), vec![10, 30]);
    }

    #[test]
    fn test_14_collect_targets_vec_string_hashset_hashmap_and_result() {
        let v: Vec<i32> = (1..4).collect();
        assert_eq!(v, vec![1, 2, 3]);

        let s: String = ['R', 'u', 's', 't'].into_iter().collect();
        assert_eq!(s, "Rust");

        let set: HashSet<i32> = [1, 2, 2, 3].into_iter().collect();
        assert_eq!(set.len(), 3);

        let map: HashMap<&str, i32> = [("a", 1), ("b", 2)].into_iter().collect();
        assert_eq!(map.get("b"), Some(&2));

        let ok_res: Result<Vec<i32>, _> = ["1", "2"].iter().map(|s| s.parse::<i32>()).collect();
        let err_res: Result<Vec<i32>, _> =
            ["1", "bad", "3"].iter().map(|s| s.parse::<i32>()).collect();
        assert_eq!(ok_res, Ok(vec![1, 2]));
        assert!(err_res.is_err());
    }

    #[test]
    fn test_15_revenue_by_region_aggregates_accurately() {
        let trades = ingest_lenient(raw_data());
        let by_region = revenue_by_region(&trades);
        assert_eq!(by_region.get("Hà Nội"), Some(&1_570_000));
        assert_eq!(by_region.get("TP.HCM"), Some(&2_990_000));
        assert_eq!(by_region.get("Cần Thơ"), Some(&780_000));
        assert_eq!(by_region.get("Đà Nẵng"), Some(&450_000));
    }

    #[test]
    fn test_16_fold_vs_rfold_associativity_and_commutativity() {
        let ((al, ar), (cl, cr), (vl, vr)) = fold_vs_rfold_demo(&[10, 3, 2]);
        // Cộng: kết hợp + giao hoán -> bằng nhau
        assert_eq!(al, 15);
        assert_eq!(ar, 15);
        // Nối chuỗi: kết hợp, không giao hoán -> khác nhau
        assert_eq!(cl, "1032");
        assert_eq!(cr, "2310");
        // Trung bình `(a+b)/2`: giao hoán, KHÔNG kết hợp -> fold=4 ((10+3)/2=6, (6+2)/2=4), rfold=6 ((2+3)/2=2, (2+10)/2=6)
        assert_ne!(vl, vr);
        assert_eq!(vl, 4);
        assert_eq!(vr, 6);
    }

    #[test]
    fn test_17_countdown_exact_size_and_fused() {
        let mut cd = Countdown::new(3);
        assert_eq!(cd.len(), 3);
        assert_eq!(cd.size_hint(), (3, Some(3)));
        assert_eq!(cd.next(), Some(3));
        assert_eq!(cd.len(), 2);
        assert_eq!(cd.collect::<Vec<_>>(), vec![2, 1]);

        let mut empty = Countdown::new(0);
        assert_eq!(empty.len(), 0);
        assert_eq!(empty.next(), None);
        assert_eq!(empty.next(), None);
    }

    #[test]
    fn test_18_dual_range_supports_double_ended_rev_and_rfold() {
        assert_eq!(
            DualRange::new(1, 4).rev().collect::<Vec<_>>(),
            vec![4, 3, 2, 1]
        );
        assert!(DualRange::new(5, 2).next().is_none());

        let mut d = DualRange::new(10, 13);
        assert_eq!(d.len(), 4);
        assert_eq!(d.next(), Some(10));
        assert_eq!(d.next_back(), Some(13));
        assert_eq!(d.len(), 2);
        assert_eq!(d.next_back(), Some(12));
        assert_eq!(d.next(), Some(11));
        assert_eq!(d.next(), None);
        assert_eq!(d.next_back(), None);
    }

    #[test]
    fn test_19_cart_supports_all_three_into_iter_modes_from_iter_and_extend() {
        let mut cart: Cart = ["A".to_string(), "B".to_string()].into_iter().collect();
        cart.extend(["C".to_string()]);
        assert_eq!(cart.items(), &["A", "B", "C"]);

        for item in &mut cart {
            item.push('!');
        }
        let borrowed: Vec<&str> = (&cart).into_iter().map(String::as_str).collect();
        assert_eq!(borrowed, vec!["A!", "B!", "C!"]);

        let owned: Vec<String> = cart.into_iter().collect();
        assert_eq!(owned, vec!["A!", "B!", "C!"]);
    }

    #[test]
    fn test_20_extend_appends_to_existing_vec_without_reallocating_new_vec() {
        let mut v = Vec::with_capacity(6);
        v.extend([1, 2]);
        let ptr_before = v.as_ptr();
        v.extend(3..6);
        assert_eq!(v, vec![1, 2, 3, 4, 5]);
        assert_eq!(v.as_ptr(), ptr_before);
    }

    #[test]
    fn test_21_chain_and_zip_preserve_laziness() {
        use std::cell::Cell;
        let pulls = Cell::new(0usize);
        let first = [1, 2].into_iter().inspect(|_| pulls.set(pulls.get() + 1));
        let second = [3, 4].into_iter().inspect(|_| pulls.set(pulls.get() + 1));
        let combined = first.chain(second);
        assert_eq!(pulls.get(), 0);
        assert_eq!(combined.take(3).collect::<Vec<_>>(), vec![1, 2, 3]);
        assert_eq!(pulls.get(), 3);
    }

    #[test]
    fn test_22_iterator_collect_to_option_short_circuits_on_none() {
        let ok: Option<Vec<i32>> = [Some(1), Some(2), Some(3)].into_iter().collect();
        let none: Option<Vec<i32>> = [Some(1), None, Some(3)].into_iter().collect();
        assert_eq!(ok, Some(vec![1, 2, 3]));
        assert_eq!(none, None);
    }

    #[test]
    fn test_23_copied_and_cloned_convert_ref_iterators() {
        let nums = [10, 20, 30];
        let sum: i32 = nums.iter().copied().sum();
        assert_eq!(sum, 60);

        let names = ["An".to_string(), "Bình".to_string()];
        let owned: Vec<String> = names.to_vec();
        assert_eq!(owned, names);
    }

    #[test]
    fn test_24_end_to_end_trade_error_display_and_pipeline() {
        let err = parse_trade_strict("GD-9 | HN | xyz").unwrap_err();
        assert!(err.to_string().contains("số tiền không hợp lệ"));

        let trades = ingest_lenient(raw_data());
        let total: u64 = trades.iter().map(|t| t.amount).sum();
        assert_eq!(total, 5_790_000);
        assert_eq!(cumulative_amounts(&trades).last().copied(), Some(total));
    }
}
