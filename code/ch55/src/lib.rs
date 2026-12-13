#![forbid(unsafe_code)]

//! Chương 55 — Kim tự tháp Kiểm thử: Unit, Integration, E2E, TDD, BDD, Property & Doctest.
//!
//! Kiến trúc tách rạch ròi:
//! - **Lõi miền thuần túy** (`Cart`, `Coupon`, `CartError`) kiểm thử ở tầng Unit + Property + Doctest.
//! - **Ranh giới phụ thuộc qua `trait`** (`PaymentGateway`, `InventoryStore`, `OrderRepository`, `IdGenerator`)
//!   cho phép hoán đổi giữa cài đặt giả lập trong unit test (`Stub`, `Spy`, `Mock`) và bản in-memory (`Fake`)
//!   ở tầng Integration / E2E mà không dùng I/O mạng hay `sleep`.
//! - **Bộ sinh tất định & thu nhỏ phản ví dụ** (`Generator`, `shrink_u64`, `check_u64_property`) minh họa
//!   kiểm thử theo tính chất thuần thư viện chuẩn.

use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

// ============================================================================
// PHẦN 1: MIỀN NGHIỆP VỤ THUẦN TÚY (TDD & BẤT BIẾN KIỂU)
// ============================================================================

/// Một dòng mặt hàng trong giỏ hàng.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CartLine {
    pub name: String,
    pub unit_price: u64,
    pub quantity: u32,
}

/// Lỗi nghiệp vụ có cấu trúc khi thao tác trên [`Cart`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CartError {
    EmptyItemName,
    ZeroQuantity,
    ZeroUnitPrice,
    PriceMismatch {
        name: String,
        existing: u64,
        attempted: u64,
    },
    QuantityOverflow,
    TotalOverflow,
    NotFound,
}

impl fmt::Display for CartError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyItemName => write!(f, "Tên mặt hàng không được để trống"),
            Self::ZeroQuantity => write!(f, "Số lượng mặt hàng phải lớn hơn 0"),
            Self::ZeroUnitPrice => write!(f, "Đơn giá mặt hàng phải lớn hơn 0"),
            Self::PriceMismatch {
                name,
                existing,
                attempted,
            } => write!(
                f,
                "Mặt hàng '{name}' đang có đơn giá {existing}, không khớp với {attempted}"
            ),
            Self::QuantityOverflow => write!(f, "Tổng số lượng mặt hàng vượt giới hạn u32"),
            Self::TotalOverflow => write!(f, "Tổng giá trị giỏ hàng vượt giới hạn u64"),
            Self::NotFound => write!(f, "Không tìm thấy mặt hàng trong giỏ"),
        }
    }
}

impl Error for CartError {}

/// Chính sách mã giảm giá miền thuần túy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Coupon {
    Percentage(u32),
    FixedAmount(u64),
    ThresholdPercentage { min_total: u64, percent: u32 },
}

/// Giỏ hàng bảo toàn bất biến tổng tiền và tính nhất quán đơn giá theo tên.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Cart {
    items: Vec<CartLine>,
}

impl Cart {
    /// Tạo giỏ hàng rỗng.
    pub fn new() -> Self {
        Self { items: Vec::new() }
    }

    /// Thêm mặt hàng vào giỏ với bảo đảm an toàn lỗi mạnh (không đổi trạng thái khi lỗi).
    pub fn add(&mut self, name: &str, unit_price: u64, quantity: u32) -> Result<(), CartError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(CartError::EmptyItemName);
        }
        if unit_price == 0 {
            return Err(CartError::ZeroUnitPrice);
        }
        if quantity == 0 {
            return Err(CartError::ZeroQuantity);
        }

        let added_amount = unit_price
            .checked_mul(u64::from(quantity))
            .ok_or(CartError::TotalOverflow)?;
        let current_total = self.total();
        if current_total.checked_add(added_amount).is_none() {
            return Err(CartError::TotalOverflow);
        }

        if let Some(line) = self.find_line_mut(trimmed) {
            if line.unit_price != unit_price {
                return Err(CartError::PriceMismatch {
                    name: trimmed.to_string(),
                    existing: line.unit_price,
                    attempted: unit_price,
                });
            }
            line.quantity = line
                .quantity
                .checked_add(quantity)
                .ok_or(CartError::QuantityOverflow)?;
        } else {
            self.items.push(CartLine {
                name: trimmed.to_string(),
                unit_price,
                quantity,
            });
        }
        Ok(())
    }

    fn find_line_mut(&mut self, name: &str) -> Option<&mut CartLine> {
        self.items.iter_mut().find(|line| line.name == name)
    }

    /// Tổng tiền theo đơn vị nhỏ nhất (đồng), không dùng số thực dấu phẩy động.
    ///
    /// # Ví dụ (Doctest — được `cargo test --doc` biên dịch và chạy thật)
    /// ```
    /// use ch55::Cart;
    ///
    /// let mut cart = Cart::new();
    /// cart.add("Sách", 45_000, 2).unwrap();
    /// cart.add("Bút", 5_000, 3).unwrap();
    /// assert_eq!(cart.total(), 105_000);
    /// ```
    pub fn total(&self) -> u64 {
        self.items
            .iter()
            .map(|line| line.unit_price * u64::from(line.quantity))
            .sum()
    }

    /// Tổng số lượng đơn vị sản phẩm trên tất cả các dòng.
    pub fn total_quantity(&self) -> u64 {
        self.items.iter().map(|line| u64::from(line.quantity)).sum()
    }

    /// Số dòng mặt hàng phân biệt trong giỏ.
    pub fn line_count(&self) -> usize {
        self.items.len()
    }

    /// Kiểm tra giỏ hàng có đang trống hay không.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Trả về lát cắt bất biến của các dòng mặt hàng hiện có.
    pub fn lines(&self) -> &[CartLine] {
        &self.items
    }

    /// Áp mức giảm giá phần trăm (ghim tối đa ở `100%`, không bao giờ tràn số trung gian).
    ///
    /// # Ví dụ
    /// ```
    /// use ch55::Cart;
    ///
    /// let mut cart = Cart::new();
    /// cart.add("Bàn phím", 1_000_000, 1).unwrap();
    /// assert_eq!(cart.after_discount(15), 850_000);
    /// assert_eq!(cart.after_discount(150), 0);
    /// ```
    pub fn after_discount(&self, percent: u32) -> u64 {
        let total = self.total();
        let pct = u64::from(percent.min(100));
        let discount = (total / 100) * pct + ((total % 100) * pct) / 100;
        total - discount
    }

    /// Tính số tiền phải trả sau khi áp dụng một [`Coupon`].
    pub fn after_coupon(&self, coupon: Coupon) -> u64 {
        match coupon {
            Coupon::Percentage(pct) => self.after_discount(pct),
            Coupon::FixedAmount(off) => self.total().saturating_sub(off),
            Coupon::ThresholdPercentage { min_total, percent } => {
                if self.total() >= min_total {
                    self.after_discount(percent)
                } else {
                    self.total()
                }
            }
        }
    }
}

// ============================================================================
// PHẦN 2: RANH GIỚI PHỤ THUỘC QUA TRAIT & HÀM THANH TOÁN ĐƠN GIẢN
// ============================================================================

/// Giao ước cổng thanh toán — cho phép hoán đổi giữa cổng thật và Test Double.
pub trait PaymentGateway {
    fn debit(&self, amount: u64) -> Result<String, String>;
}

/// Cổng thanh toán mô phỏng mặc định (offline, tất định).
pub struct RealGateway;

impl PaymentGateway for RealGateway {
    fn debit(&self, amount: u64) -> Result<String, String> {
        Ok(format!("TXN-REAL-{amount}"))
    }
}

/// Thanh toán giỏ hàng qua bất kỳ triển khai [`PaymentGateway`] nào.
pub fn checkout(
    cart: &Cart,
    gateway: &dyn PaymentGateway,
    discount: u32,
) -> Result<String, String> {
    let amount = cart.after_discount(discount);
    if amount == 0 {
        return Err("Giỏ rỗng hoặc miễn phí, không cần thanh toán".to_string());
    }
    gateway.debit(amount)
}

// ============================================================================
// PHẦN 3: HỆ THỐNG ĐẶT HÀNG ĐA CỔNG CHO INTEGRATION & E2E TEST
// ============================================================================

/// Lỗi khi thao tác giữ hoặc hoàn kho.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InventoryError {
    ZeroQuantity,
    OutOfStock {
        item: String,
        requested: u32,
        available: u32,
    },
}

impl fmt::Display for InventoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroQuantity => write!(f, "Số lượng giữ kho phải lớn hơn 0"),
            Self::OutOfStock {
                item,
                requested,
                available,
            } => write!(
                f,
                "Không đủ tồn kho cho '{item}': cần {requested}, còn {available}"
            ),
        }
    }
}

impl Error for InventoryError {}

/// Giao ước kho hàng.
pub trait InventoryStore {
    fn available(&self, item: &str) -> u32;
    fn reserve(&self, item: &str, qty: u32) -> Result<(), InventoryError>;
    fn release(&self, item: &str, qty: u32);
}

/// Giao ước kho lưu trữ biên lai đơn hàng.
pub trait OrderRepository {
    fn save(&self, receipt: &OrderReceipt) -> Result<(), String>;
    fn get(&self, order_id: &str) -> Option<OrderReceipt>;
    fn count(&self) -> usize;
}

/// Giao ước cấp mã đơn hàng tất định.
pub trait IdGenerator {
    fn next_id(&self) -> String;
}

/// Biên lai đơn hàng sau khi đặt hàng thành công.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrderReceipt {
    pub order_id: String,
    pub subtotal: u64,
    pub charged_amount: u64,
    pub discount_percent: u32,
    pub tx_id: String,
    pub line_count: usize,
}

/// Lỗi có cấu trúc của quy trình đặt hàng đa bước.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckoutError {
    EmptyCart,
    ZeroChargeableAmount,
    Inventory(InventoryError),
    PaymentFailed(String),
    RepositoryFailed(String),
}

impl fmt::Display for CheckoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyCart => write!(f, "Không thể đặt hàng với giỏ rỗng"),
            Self::ZeroChargeableAmount => {
                write!(f, "Số tiền cần thanh toán bằng 0 sau giảm giá")
            }
            Self::Inventory(err) => write!(f, "Lỗi kho hàng: {err}"),
            Self::PaymentFailed(msg) => write!(f, "Thanh toán thất bại: {msg}"),
            Self::RepositoryFailed(msg) => write!(f, "Lưu đơn hàng thất bại: {msg}"),
        }
    }
}

impl Error for CheckoutError {}

/// Kho hàng giả lập trong bộ nhớ (Fake) dùng `Mutex<BTreeMap>` an toàn luồng và tất định.
#[derive(Debug, Default)]
pub struct InMemoryInventory {
    stock: Mutex<BTreeMap<String, u32>>,
}

impl InMemoryInventory {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_items(entries: &[(&str, u32)]) -> Self {
        let mut map = BTreeMap::new();
        for &(name, qty) in entries {
            map.insert(name.to_string(), qty);
        }
        Self {
            stock: Mutex::new(map),
        }
    }

    pub fn set_stock(&self, item: &str, qty: u32) {
        let mut guard = self.stock.lock().expect("khóa kho hàng không bị nhiễm độc");
        guard.insert(item.to_string(), qty);
    }

    pub fn total_units(&self) -> u64 {
        let guard = self.stock.lock().expect("khóa kho hàng không bị nhiễm độc");
        guard.values().map(|&q| u64::from(q)).sum()
    }
}

impl InventoryStore for InMemoryInventory {
    fn available(&self, item: &str) -> u32 {
        let guard = self.stock.lock().expect("khóa kho hàng không bị nhiễm độc");
        guard.get(item).copied().unwrap_or(0)
    }

    fn reserve(&self, item: &str, qty: u32) -> Result<(), InventoryError> {
        if qty == 0 {
            return Err(InventoryError::ZeroQuantity);
        }
        let mut guard = self.stock.lock().expect("khóa kho hàng không bị nhiễm độc");
        let avail = guard.get(item).copied().unwrap_or(0);
        if avail < qty {
            return Err(InventoryError::OutOfStock {
                item: item.to_string(),
                requested: qty,
                available: avail,
            });
        }
        guard.insert(item.to_string(), avail - qty);
        Ok(())
    }

    fn release(&self, item: &str, qty: u32) {
        if qty == 0 {
            return;
        }
        let mut guard = self.stock.lock().expect("khóa kho hàng không bị nhiễm độc");
        let entry = guard.entry(item.to_string()).or_insert(0);
        *entry = entry.saturating_add(qty);
    }
}

/// Kho lưu trữ biên lai giả lập (Fake) trong RAM.
#[derive(Debug, Default)]
pub struct InMemoryOrderRepo {
    orders: Mutex<BTreeMap<String, OrderReceipt>>,
}

impl InMemoryOrderRepo {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn all(&self) -> Vec<OrderReceipt> {
        let guard = self.orders.lock().expect("khóa repo không bị nhiễm độc");
        guard.values().cloned().collect()
    }
}

impl OrderRepository for InMemoryOrderRepo {
    fn save(&self, receipt: &OrderReceipt) -> Result<(), String> {
        let mut guard = self.orders.lock().expect("khóa repo không bị nhiễm độc");
        guard.insert(receipt.order_id.clone(), receipt.clone());
        Ok(())
    }

    fn get(&self, order_id: &str) -> Option<OrderReceipt> {
        let guard = self.orders.lock().expect("khóa repo không bị nhiễm độc");
        guard.get(order_id).cloned()
    }

    fn count(&self) -> usize {
        let guard = self.orders.lock().expect("khóa repo không bị nhiễm độc");
        guard.len()
    }
}

/// Bộ cấp mã đơn hàng tuần tự tất định (thay cho UUID ngẫu nhiên trong kiểm thử).
pub struct SequenceIdGen {
    prefix: String,
    next: AtomicU64,
}

impl SequenceIdGen {
    pub fn new(prefix: &str, start: u64) -> Self {
        Self {
            prefix: prefix.to_string(),
            next: AtomicU64::new(start),
        }
    }
}

impl IdGenerator for SequenceIdGen {
    fn next_id(&self) -> String {
        let seq = self.next.fetch_add(1, Ordering::Relaxed);
        format!("{}-{seq:04}", self.prefix)
    }
}

/// Dịch vụ điều phối đặt hàng kết nối giỏ hàng, kho, cổng thanh toán, bộ sinh mã và lưu trữ.
pub struct OrderService<'a> {
    inventory: &'a dyn InventoryStore,
    gateway: &'a dyn PaymentGateway,
    repo: &'a dyn OrderRepository,
    ids: &'a dyn IdGenerator,
}

impl<'a> OrderService<'a> {
    pub fn new(
        inventory: &'a dyn InventoryStore,
        gateway: &'a dyn PaymentGateway,
        repo: &'a dyn OrderRepository,
        ids: &'a dyn IdGenerator,
    ) -> Self {
        Self {
            inventory,
            gateway,
            repo,
            ids,
        }
    }

    /// Đặt hàng nguyên tử logic: kiểm tra đầu vào -> giữ kho -> thu tiền -> lưu biên lai.
    /// Nếu bất kỳ bước nào sau giữ kho thất bại, toàn bộ số lượng đã giữ được hoàn trả.
    ///
    /// # Ví dụ (Doctest tích hợp qua các Fake chuẩn)
    /// ```
    /// use ch55::{
    ///     Cart, InMemoryInventory, InMemoryOrderRepo, InventoryStore,
    ///     OrderService, RealGateway, SequenceIdGen,
    /// };
    ///
    /// let mut cart = Cart::new();
    /// cart.add("Sách Rust", 200_000, 2).unwrap();
    /// let inv = InMemoryInventory::with_items(&[("Sách Rust", 5)]);
    /// let repo = InMemoryOrderRepo::new();
    /// let ids = SequenceIdGen::new("ORD", 1);
    /// let service = OrderService::new(&inv, &RealGateway, &repo, &ids);
    ///
    /// let receipt = service.place_order(&cart, 10).unwrap();
    /// assert_eq!(receipt.order_id, "ORD-0001");
    /// assert_eq!(receipt.charged_amount, 360_000);
    /// assert_eq!(inv.available("Sách Rust"), 3);
    /// ```
    pub fn place_order(
        &self,
        cart: &Cart,
        discount_percent: u32,
    ) -> Result<OrderReceipt, CheckoutError> {
        if cart.is_empty() {
            return Err(CheckoutError::EmptyCart);
        }
        let subtotal = cart.total();
        let charged_amount = cart.after_discount(discount_percent);
        if charged_amount == 0 {
            return Err(CheckoutError::ZeroChargeableAmount);
        }

        let mut reserved: Vec<(&str, u32)> = Vec::with_capacity(cart.line_count());
        for line in cart.lines() {
            if let Err(err) = self.inventory.reserve(&line.name, line.quantity) {
                rollback_inventory(self.inventory, &reserved);
                return Err(CheckoutError::Inventory(err));
            }
            reserved.push((&line.name, line.quantity));
        }

        let tx_id = match self.gateway.debit(charged_amount) {
            Ok(id) => id,
            Err(reason) => {
                rollback_inventory(self.inventory, &reserved);
                return Err(CheckoutError::PaymentFailed(reason));
            }
        };

        let receipt = OrderReceipt {
            order_id: self.ids.next_id(),
            subtotal,
            charged_amount,
            discount_percent: discount_percent.min(100),
            tx_id,
            line_count: cart.line_count(),
        };

        if let Err(reason) = self.repo.save(&receipt) {
            rollback_inventory(self.inventory, &reserved);
            return Err(CheckoutError::RepositoryFailed(reason));
        }

        Ok(receipt)
    }
}

fn rollback_inventory(inventory: &dyn InventoryStore, reserved: &[(&str, u32)]) {
    for &(item, qty) in reserved.iter().rev() {
        inventory.release(item, qty);
    }
}

// ============================================================================
// PHẦN 4: BỘ SINH DỮ LIỆU & THU NHỎ PHẢN VÍ DỤ CHO PROPERTY-BASED TESTING
// ============================================================================

/// Bộ sinh số giả ngẫu nhiên tất định (LCG 64-bit) không phụ thuộc crate ngoài.
#[derive(Debug, Clone)]
pub struct Generator(u64);

impl Generator {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.0
    }

    pub fn below(&mut self, bound: u32) -> u32 {
        if bound == 0 {
            return 0;
        }
        let step = (self.next_u64() >> 32) as u32;
        step % bound
    }

    pub fn range_u64(&mut self, min: u64, max_inclusive: u64) -> u64 {
        if max_inclusive <= min {
            return min;
        }
        let span = max_inclusive - min;
        if span == u64::MAX {
            return self.next_u64();
        }
        min + (self.next_u64() % (span + 1))
    }
}

/// Kết quả phản ví dụ sau khi thu nhỏ bằng [`shrink_u64`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PropertyFailure<T> {
    pub case_index: usize,
    pub original: T,
    pub shrunk: T,
}

/// Thu nhỏ một phản ví dụ `u64` về giá trị nhỏ nhất vẫn kích hoạt lỗi bằng tìm kiếm nhị phân.
///
/// # Ví dụ
/// ```
/// use ch55::shrink_u64;
///
/// // Giả sử hàm lỗi bất cứ khi nào x >= 42; input gốc 987_654 được thu nhỏ về đúng 42.
/// let minimal = shrink_u64(987_654, |x| x >= 42);
/// assert_eq!(minimal, 42);
/// ```
pub fn shrink_u64<F>(mut failing: u64, mut still_fails: F) -> u64
where
    F: FnMut(u64) -> bool,
{
    if failing == 0 || !still_fails(failing) {
        return failing;
    }
    if still_fails(0) {
        return 0;
    }
    let mut lo = 0u64;
    while lo + 1 < failing {
        let mid = lo + (failing - lo) / 2;
        if still_fails(mid) {
            failing = mid;
        } else {
            lo = mid;
        }
    }
    failing
}

/// Chạy `cases` phép thử tính chất trên miền `u64` và tự động thu nhỏ khi gặp phản ví dụ đầu tiên.
pub fn check_u64_property<G, P>(
    cases: usize,
    mut gen_fn: G,
    mut prop: P,
) -> Result<(), PropertyFailure<u64>>
where
    G: FnMut(usize) -> u64,
    P: FnMut(u64) -> bool,
{
    for case_index in 0..cases {
        let input = gen_fn(case_index);
        if !prop(input) {
            let shrunk = shrink_u64(input, |candidate| !prop(candidate));
            return Err(PropertyFailure {
                case_index,
                original: input,
                shrunk,
            });
        }
    }
    Ok(())
}

// ============================================================================
// TẦNG 1 — UNIT TESTS: NHANH, BIỆT LẬP, BẮT BIÊN & BẤT BIẾN NỘI TẠI
// ============================================================================

#[cfg(test)]
mod unit_cart {
    use super::*;

    #[test]
    fn new_cart_starts_empty_and_zero() {
        let cart = Cart::new();
        assert!(cart.is_empty());
        assert_eq!(cart.line_count(), 0);
        assert_eq!(cart.total_quantity(), 0);
        assert_eq!(cart.total(), 0);
    }

    #[test]
    fn add_item_accumulates_total_and_quantity() {
        let mut cart = Cart::new();
        cart.add("Bàn phím", 450_000, 2).unwrap();
        cart.add("Chuột", 250_000, 1).unwrap();
        assert!(!cart.is_empty());
        assert_eq!(cart.line_count(), 2);
        assert_eq!(cart.total_quantity(), 3);
        assert_eq!(cart.total(), 1_150_000);
    }

    #[test]
    fn same_trimmed_name_and_price_merges_line() {
        let mut cart = Cart::new();
        cart.add("Sách", 100_000, 1).unwrap();
        cart.add("  Sách  ", 100_000, 2).unwrap();
        assert_eq!(cart.line_count(), 1);
        assert_eq!(cart.total_quantity(), 3);
        assert_eq!(cart.total(), 300_000);
    }

    #[test]
    fn same_name_with_different_price_is_rejected_without_mutation() {
        let mut cart = Cart::new();
        cart.add("Tai nghe", 500_000, 1).unwrap();
        let err = cart.add("Tai nghe", 400_000, 2).unwrap_err();
        assert_eq!(
            err,
            CartError::PriceMismatch {
                name: "Tai nghe".to_string(),
                existing: 500_000,
                attempted: 400_000,
            }
        );
        assert_eq!(cart.total_quantity(), 1);
        assert_eq!(cart.total(), 500_000);
    }

    #[test]
    fn invalid_inputs_return_typed_errors_and_preserve_state() {
        let mut cart = Cart::new();
        assert_eq!(cart.add("   ", 10_000, 1), Err(CartError::EmptyItemName));
        assert_eq!(cart.add("A", 0, 1), Err(CartError::ZeroUnitPrice));
        assert_eq!(cart.add("A", 10_000, 0), Err(CartError::ZeroQuantity));
        assert!(cart.is_empty());
    }

    #[test]
    fn quantity_overflow_is_rejected_cleanly() {
        let mut cart = Cart::new();
        cart.add("Ốc vít", 1, u32::MAX - 1).unwrap();
        assert_eq!(cart.add("Ốc vít", 1, 2), Err(CartError::QuantityOverflow));
        assert_eq!(cart.total_quantity(), u64::from(u32::MAX - 1));
    }

    #[test]
    fn total_overflow_is_rejected_before_inserting_line() {
        let mut cart = Cart::new();
        cart.add("Siêu máy chủ", u64::MAX / 2, 1).unwrap();
        let err = cart.add("Cụm GPU", (u64::MAX / 2) + 5, 1).unwrap_err();
        assert_eq!(err, CartError::TotalOverflow);
        assert_eq!(cart.line_count(), 1);
    }

    #[test]
    fn discount_clamps_above_100_and_avoids_intermediate_overflow() {
        let mut cart = Cart::new();
        cart.add("Cụm lưu trữ", u64::MAX, 1).unwrap();
        assert_eq!(cart.after_discount(0), u64::MAX);
        assert_eq!(cart.after_discount(100), 0);
        assert_eq!(cart.after_discount(250), 0);
        let expected_half = u64::MAX - ((u64::MAX / 100) * 50 + ((u64::MAX % 100) * 50) / 100);
        assert_eq!(cart.after_discount(50), expected_half);
    }

    #[test]
    fn coupon_variants_handle_thresholds_and_fixed_floor() {
        let mut cart = Cart::new();
        cart.add("Áo khoác", 400_000, 1).unwrap();
        assert_eq!(cart.after_coupon(Coupon::FixedAmount(500_000)), 0);
        assert_eq!(
            cart.after_coupon(Coupon::ThresholdPercentage {
                min_total: 500_000,
                percent: 20,
            }),
            400_000
        );
        assert_eq!(
            cart.after_coupon(Coupon::ThresholdPercentage {
                min_total: 400_000,
                percent: 25,
            }),
            300_000
        );
    }

    #[test]
    fn private_helper_find_line_mut_updates_existing_entry() {
        let mut cart = Cart::new();
        cart.add("SSD", 2_000_000, 1).unwrap();
        let line = cart
            .find_line_mut("SSD")
            .expect("phải tìm thấy dòng nội bộ");
        assert_eq!(line.unit_price, 2_000_000);
        assert!(cart.find_line_mut("HDD").is_none());
    }
}

// ============================================================================
// TẦNG 2 — TEST DOUBLE: DUMMY, STUB, SPY, MOCK, FAKE & HOÀN TÁC SAGA
// ============================================================================

#[cfg(test)]
mod test_doubles {
    use super::*;
    use std::cell::RefCell;

    /// DUMMY: không bao giờ được gọi; nếu gọi sẽ lập tức panic để bắt lỗi luồng thừa.
    struct DummyGateway;
    impl PaymentGateway for DummyGateway {
        fn debit(&self, _: u64) -> Result<String, String> {
            panic!("DummyGateway không được phép bị gọi");
        }
    }

    /// STUB: trả về lỗi cố định để kiểm chứng nhánh thất bại và cơ chế hoàn kho.
    struct AlwaysFailGateway(&'static str);
    impl PaymentGateway for AlwaysFailGateway {
        fn debit(&self, _: u64) -> Result<String, String> {
            Err(self.0.to_string())
        }
    }

    /// SPY: ghi nhận mọi lần gọi thông qua khả biến nội tại `RefCell`.
    struct SpyGateway {
        calls: RefCell<Vec<u64>>,
    }
    impl SpyGateway {
        fn new() -> Self {
            Self {
                calls: RefCell::new(Vec::new()),
            }
        }
        fn calls(&self) -> Vec<u64> {
            self.calls.borrow().clone()
        }
    }
    impl PaymentGateway for SpyGateway {
        fn debit(&self, amount: u64) -> Result<String, String> {
            self.calls.borrow_mut().push(amount);
            Ok(format!("TXN-SPY-{amount}"))
        }
    }

    /// MOCK: tự cài kỳ vọng và kiểm chứng nghiêm ngặt thông qua `verify()` / `Drop`.
    struct StrictExpectGateway {
        expected: Vec<u64>,
        actual: RefCell<Vec<u64>>,
        verified: bool,
    }
    impl StrictExpectGateway {
        fn expecting(expected: Vec<u64>) -> Self {
            Self {
                expected,
                actual: RefCell::new(Vec::new()),
                verified: false,
            }
        }
        fn verify(mut self) {
            assert_eq!(*self.actual.borrow(), self.expected);
            self.verified = true;
        }
    }
    impl Drop for StrictExpectGateway {
        fn drop(&mut self) {
            if !self.verified && !std::thread::panicking() {
                assert_eq!(*self.actual.borrow(), self.expected);
            }
        }
    }
    impl PaymentGateway for StrictExpectGateway {
        fn debit(&self, amount: u64) -> Result<String, String> {
            self.actual.borrow_mut().push(amount);
            Ok("TXN-MOCK".to_string())
        }
    }

    /// STUB kho lưu trữ luôn thất bại để kiểm tra hoàn trả tồn kho khi lưu đơn lỗi.
    struct FailingRepo;
    impl OrderRepository for FailingRepo {
        fn save(&self, _: &OrderReceipt) -> Result<(), String> {
            Err("Đĩa lưu trữ chỉ đọc".to_string())
        }
        fn get(&self, _: &str) -> Option<OrderReceipt> {
            None
        }
        fn count(&self) -> usize {
            0
        }
    }

    #[test]
    fn dummy_gateway_is_untouched_when_cart_empty_or_free() {
        let mut cart = Cart::new();
        assert!(checkout(&cart, &DummyGateway, 0).is_err());

        cart.add("Voucher", 100_000, 1).unwrap();
        assert!(checkout(&cart, &DummyGateway, 100).is_err());
    }

    #[test]
    fn spy_gateway_records_exact_discounted_debit_sequence() {
        let mut cart = Cart::new();
        cart.add("A", 100_000, 1).unwrap();
        let spy = SpyGateway::new();

        let tx1 = checkout(&cart, &spy, 20).unwrap();
        let tx2 = checkout(&cart, &spy, 50).unwrap();

        assert_eq!(tx1, "TXN-SPY-80000");
        assert_eq!(tx2, "TXN-SPY-50000");
        assert_eq!(spy.calls(), vec![80_000, 50_000]);
    }

    #[test]
    fn mock_gateway_verifies_exact_expectation() {
        let mut cart = Cart::new();
        cart.add("Màn hình", 2_000_000, 1).unwrap();
        let mock = StrictExpectGateway::expecting(vec![1_700_000]);

        let tx = checkout(&cart, &mock, 15).unwrap();
        assert_eq!(tx, "TXN-MOCK");
        mock.verify();
    }

    #[test]
    fn stub_payment_failure_rolls_back_all_reserved_inventory() {
        let mut cart = Cart::new();
        cart.add("CPU", 5_000_000, 1).unwrap();
        cart.add("RAM", 1_500_000, 2).unwrap();

        let inv = InMemoryInventory::with_items(&[("CPU", 4), ("RAM", 6)]);
        let repo = InMemoryOrderRepo::new();
        let ids = SequenceIdGen::new("ORD", 1);
        let stub_fail = AlwaysFailGateway("Thẻ hết hạn");
        let service = OrderService::new(&inv, &stub_fail, &repo, &ids);

        let err = service.place_order(&cart, 0).unwrap_err();
        assert_eq!(err, CheckoutError::PaymentFailed("Thẻ hết hạn".to_string()));
        assert_eq!(inv.available("CPU"), 4);
        assert_eq!(inv.available("RAM"), 6);
        assert_eq!(repo.count(), 0);
    }

    #[test]
    fn partial_out_of_stock_on_second_line_rolls_back_first_line() {
        let mut cart = Cart::new();
        cart.add("CPU", 5_000_000, 2).unwrap();
        cart.add("GPU", 10_000_000, 3).unwrap();

        let inv = InMemoryInventory::with_items(&[("CPU", 5), ("GPU", 1)]);
        let repo = InMemoryOrderRepo::new();
        let ids = SequenceIdGen::new("ORD", 1);
        let service = OrderService::new(&inv, &DummyGateway, &repo, &ids);

        let err = service.place_order(&cart, 0).unwrap_err();
        assert_eq!(
            err,
            CheckoutError::Inventory(InventoryError::OutOfStock {
                item: "GPU".to_string(),
                requested: 3,
                available: 1,
            })
        );
        assert_eq!(inv.available("CPU"), 5, "CPU phải được hoàn kho hoàn toàn");
        assert_eq!(inv.available("GPU"), 1);
        assert_eq!(repo.count(), 0);
    }

    #[test]
    fn repo_failure_rolls_back_inventory_and_returns_typed_error() {
        let mut cart = Cart::new();
        cart.add("Chuột", 300_000, 2).unwrap();

        let inv = InMemoryInventory::with_items(&[("Chuột", 5)]);
        let ids = SequenceIdGen::new("ORD", 10);
        let service = OrderService::new(&inv, &RealGateway, &FailingRepo, &ids);

        let err = service.place_order(&cart, 0).unwrap_err();
        assert_eq!(
            err,
            CheckoutError::RepositoryFailed("Đĩa lưu trữ chỉ đọc".to_string())
        );
        assert_eq!(inv.available("Chuột"), 5);
    }
}

// ============================================================================
// TẦNG 3 — PROPERTY-BASED TESTING & THU NHỎ PHẢN VÍ DỤ (SHRINKING)
// ============================================================================

#[cfg(test)]
mod property_and_shrinker {
    use super::*;

    #[test]
    fn prop_discount_is_monotone_and_bounded() {
        let mut rng = Generator::new(2026);
        for _ in 0..1_500 {
            let mut cart = Cart::new();
            let count = rng.below(5) + 1;
            for i in 0..count {
                let price = u64::from(rng.below(100_000) + 1);
                let qty = rng.below(5) + 1;
                cart.add(&format!("SP-{i}"), price, qty).unwrap();
            }
            let p_low = rng.below(101);
            let p_high = p_low + rng.below(50);
            let a_low = cart.after_discount(p_low);
            let a_high = cart.after_discount(p_high);
            assert!(a_low <= cart.total());
            assert!(a_high <= a_low, "giảm giá cao hơn không được làm tăng tiền");
        }
    }

    #[test]
    fn prop_zero_discount_identity_and_sum_of_parts() {
        let mut rng = Generator::new(99);
        for _ in 0..1_000 {
            let p1 = u64::from(rng.below(50_000) + 1);
            let q1 = rng.below(10) + 1;
            let p2 = u64::from(rng.below(50_000) + 1);
            let q2 = rng.below(10) + 1;

            let mut cart = Cart::new();
            cart.add("A", p1, q1).unwrap();
            cart.add("B", p2, q2).unwrap();

            assert_eq!(cart.total(), p1 * u64::from(q1) + p2 * u64::from(q2));
            assert_eq!(cart.after_discount(0), cart.total());
            assert_eq!(cart.after_discount(100), 0);
        }
    }

    #[test]
    fn prop_inventory_is_conserved_under_random_success_and_failures() {
        use std::cell::RefCell;

        struct SeededFlakyGateway(RefCell<Generator>);
        impl PaymentGateway for SeededFlakyGateway {
            fn debit(&self, amount: u64) -> Result<String, String> {
                if self.0.borrow_mut().below(4) == 0 {
                    Err("Nghẽn mạng mô phỏng".to_string())
                } else {
                    Ok(format!("TX-{amount}"))
                }
            }
        }

        let initial_a = 120u32;
        let initial_b = 90u32;
        let inv = InMemoryInventory::with_items(&[("A", initial_a), ("B", initial_b)]);
        let repo = InMemoryOrderRepo::new();
        let ids = SequenceIdGen::new("PROP", 1);
        let gateway = SeededFlakyGateway(RefCell::new(Generator::new(777)));
        let service = OrderService::new(&inv, &gateway, &repo, &ids);

        let mut rng = Generator::new(42);
        let mut sold_a = 0u64;
        let mut sold_b = 0u64;

        for _ in 0..300 {
            let mut cart = Cart::new();
            let qa = rng.below(5) + 1;
            let qb = rng.below(4) + 1;
            cart.add("A", 10_000, qa).unwrap();
            if rng.below(2) == 0 {
                cart.add("B", 20_000, qb).unwrap();
            }
            let disc = rng.below(30);
            if service.place_order(&cart, disc).is_ok() {
                sold_a += u64::from(qa);
                if cart.line_count() == 2 {
                    sold_b += u64::from(qb);
                }
            }
            assert_eq!(u64::from(inv.available("A")) + sold_a, u64::from(initial_a));
            assert_eq!(u64::from(inv.available("B")) + sold_b, u64::from(initial_b));
        }
    }

    #[test]
    fn shrink_u64_finds_exact_minimal_boundary() {
        let mut rng = Generator::new(555);
        let failure =
            check_u64_property(200, |_| rng.range_u64(500, 1_000_000), |x| x < 42).unwrap_err();
        assert!(failure.original >= 500);
        assert_eq!(failure.shrunk, 42);
        assert_eq!(shrink_u64(123, |_| true), 0);
        assert_eq!(shrink_u64(10, |x| x > 100), 10);
    }
}

// ============================================================================
// TẦNG 4 — BDD: KỊCH BẢN GIVEN / WHEN / THEN BẰNG NGÔN NGỮ NGHIỆP VỤ
// ============================================================================

#[cfg(test)]
mod bdd_scenarios {
    use super::*;

    #[test]
    fn given_vip_cart_when_checkout_with_15_percent_then_saves_receipt_and_updates_stock() {
        // GIVEN — một giỏ hàng trị giá 1.000.000đ và tồn kho 3 chiếc tai nghe
        let mut cart = Cart::new();
        cart.add("Tai nghe", 1_000_000, 1).unwrap();
        let inv = InMemoryInventory::with_items(&[("Tai nghe", 3)]);
        let repo = InMemoryOrderRepo::new();
        let ids = SequenceIdGen::new("VIP", 1);
        let service = OrderService::new(&inv, &RealGateway, &repo, &ids);

        // WHEN — khách VIP (giảm 15%) đặt hàng
        let receipt = service.place_order(&cart, 15).unwrap();

        // THEN — thu đúng 850.000đ, tồn kho còn 2 và biên lai được lưu bền vững
        assert_eq!(receipt.charged_amount, 850_000);
        assert_eq!(receipt.subtotal, 1_000_000);
        assert_eq!(inv.available("Tai nghe"), 2);
        assert_eq!(repo.get(&receipt.order_id), Some(receipt));
    }

    #[test]
    fn given_missing_second_item_when_placing_order_then_first_item_is_released() {
        // GIVEN — giỏ có 2 món nhưng món thứ hai hết hàng
        let mut cart = Cart::new();
        cart.add("Bàn", 2_000_000, 1).unwrap();
        cart.add("Ghế", 1_000_000, 2).unwrap();
        let inv = InMemoryInventory::with_items(&[("Bàn", 5), ("Ghế", 1)]);
        let repo = InMemoryOrderRepo::new();
        let ids = SequenceIdGen::new("ORD", 1);
        let service = OrderService::new(&inv, &RealGateway, &repo, &ids);

        // WHEN — đặt hàng
        let result = service.place_order(&cart, 0);

        // THEN — trả lỗi OutOfStock cho Ghế và Bàn vẫn nguyên vẹn 5 chiếc
        assert!(matches!(
            result,
            Err(CheckoutError::Inventory(InventoryError::OutOfStock { .. }))
        ));
        assert_eq!(inv.available("Bàn"), 5);
        assert_eq!(inv.available("Ghế"), 1);
        assert_eq!(repo.count(), 0);
    }

    #[test]
    fn given_empty_cart_when_placing_order_then_no_order_is_created() {
        // GIVEN — một giỏ hàng rỗng
        let cart = Cart::new();
        let inv = InMemoryInventory::with_items(&[("Sách", 10)]);
        let repo = InMemoryOrderRepo::new();
        let ids = SequenceIdGen::new("ORD", 1);
        let service = OrderService::new(&inv, &RealGateway, &repo, &ids);

        // WHEN — cố gắng đặt hàng
        let result = service.place_order(&cart, 0);

        // THEN — bị từ chối bằng EmptyCart và không chạm kho hay kho lưu trữ
        assert_eq!(result, Err(CheckoutError::EmptyCart));
        assert_eq!(inv.available("Sách"), 10);
        assert_eq!(repo.count(), 0);
    }
}
