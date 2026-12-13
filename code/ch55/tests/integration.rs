#![forbid(unsafe_code)]

//! KIỂM THỬ TÍCH HỢP & E2E MÔ PHỎNG (Integration & Simulated End-to-End Tests).
//! Tệp trong thư mục `tests/` được biên dịch thành MỘT CRATE RIÊNG, chỉ nhìn thấy
//! API CÔNG KHAI của `ch55` — đúng như một người dùng thật. Đây là ranh giới
//! cốt lõi phân biệt với unit test (nằm trong `src/`, thấy được hàm riêng tư).

use ch55::{
    Cart, CartError, CheckoutError, Coupon, Generator, InMemoryInventory, InMemoryOrderRepo,
    InventoryError, InventoryStore, OrderRepository, OrderService, PaymentGateway, RealGateway,
    SequenceIdGen, check_u64_property, checkout,
};

/// Cổng giả cấp module test tích hợp (không truy cập được nội bộ crate `ch55`).
struct FakeGateway;
impl PaymentGateway for FakeGateway {
    fn debit(&self, amount: u64) -> Result<String, String> {
        Ok(format!("INTEGRATION-{amount}"))
    }
}

struct RejectGateway;
impl PaymentGateway for RejectGateway {
    fn debit(&self, _amount: u64) -> Result<String, String> {
        Err("Ngân hàng từ chối giao dịch".to_string())
    }
}

#[test]
fn full_purchase_flow_via_public_api() {
    // Dựng giỏ, cộng dồn, giảm giá, thanh toán — toàn bộ qua API công khai
    let mut cart = Cart::new();
    cart.add("Màn hình", 5_000_000, 1).unwrap();
    cart.add("Cáp", 150_000, 2).unwrap();
    cart.add("Màn hình", 5_000_000, 1).unwrap(); // gộp dòng

    assert_eq!(cart.line_count(), 2);
    assert_eq!(cart.total(), 10_300_000);

    let id = checkout(&cart, &FakeGateway, 10).unwrap();
    assert_eq!(id, "INTEGRATION-9270000"); // 10.300.000 - 10%
}

#[test]
fn invariant_holds_across_operations() {
    let mut cart = Cart::new();
    for i in 0..20 {
        cart.add(&format!("SP{}", i % 5), 1_000, 1).unwrap(); // 5 tên, mỗi tên 4 lần
    }
    assert_eq!(cart.line_count(), 5, "20 lần thêm 5 tên -> đúng 5 dòng");
    assert_eq!(cart.total_quantity(), 20);
    assert_eq!(cart.total(), 20_000);
}

#[test]
fn price_mismatch_through_public_api_preserves_cart_state() {
    let mut cart = Cart::new();
    cart.add("SSD", 1_500_000, 1).unwrap();
    let err = cart.add("SSD", 1_200_000, 2).unwrap_err();
    assert!(matches!(err, CartError::PriceMismatch { .. }));
    assert_eq!(cart.total(), 1_500_000);
}

#[test]
fn order_service_end_to_end_pipeline_with_fakes_conserves_inventory() {
    let inv = InMemoryInventory::with_items(&[("Laptop", 10), ("Chuột", 20)]);
    let initial_total = inv.total_units();
    let repo = InMemoryOrderRepo::new();
    let ids = SequenceIdGen::new("E2E", 100);
    let service = OrderService::new(&inv, &RealGateway, &repo, &ids);

    // Đơn 1: thành công
    let mut c1 = Cart::new();
    c1.add("Laptop", 20_000_000, 2).unwrap();
    c1.add("Chuột", 500_000, 3).unwrap();
    let r1 = service.place_order(&c1, 10).unwrap();
    assert_eq!(r1.order_id, "E2E-0100");
    assert_eq!(r1.subtotal, 41_500_000);
    assert_eq!(r1.charged_amount, 37_350_000);

    // Đơn 2: thành công
    let mut c2 = Cart::new();
    c2.add("Chuột", 500_000, 5).unwrap();
    let r2 = service.place_order(&c2, 0).unwrap();
    assert_eq!(r2.order_id, "E2E-0101");

    // Kiểm chứng trạng thái cuối cùng across all layers
    assert_eq!(repo.count(), 2);
    assert_eq!(repo.get("E2E-0100"), Some(r1));
    assert_eq!(repo.get("E2E-0101"), Some(r2));
    assert_eq!(inv.available("Laptop"), 8);
    assert_eq!(inv.available("Chuột"), 12);
    let sold_units = 2 + 3 + 5;
    assert_eq!(inv.total_units() + sold_units, initial_total);
}

#[test]
fn multi_line_partial_out_of_stock_leaves_inventory_untouched() {
    let inv = InMemoryInventory::with_items(&[("Laptop", 5), ("RAM", 1)]);
    let repo = InMemoryOrderRepo::new();
    let ids = SequenceIdGen::new("ORD", 1);
    let service = OrderService::new(&inv, &FakeGateway, &repo, &ids);

    let mut cart = Cart::new();
    cart.add("Laptop", 15_000_000, 3).unwrap();
    cart.add("RAM", 1_200_000, 2).unwrap(); // vượt tồn kho 1

    let err = service.place_order(&cart, 0).unwrap_err();
    assert!(matches!(
        err,
        CheckoutError::Inventory(InventoryError::OutOfStock { .. })
    ));
    assert_eq!(inv.available("Laptop"), 5);
    assert_eq!(inv.available("RAM"), 1);
    assert_eq!(repo.count(), 0);
}

#[test]
fn payment_failure_compensates_inventory_and_skips_repository() {
    let inv = InMemoryInventory::with_items(&[("Tai nghe", 4)]);
    let repo = InMemoryOrderRepo::new();
    let ids = SequenceIdGen::new("ORD", 1);
    let service = OrderService::new(&inv, &RejectGateway, &repo, &ids);

    let mut cart = Cart::new();
    cart.add("Tai nghe", 800_000, 2).unwrap();

    let err = service.place_order(&cart, 10).unwrap_err();
    assert_eq!(
        err,
        CheckoutError::PaymentFailed("Ngân hàng từ chối giao dịch".to_string())
    );
    assert_eq!(inv.available("Tai nghe"), 4);
    assert_eq!(repo.count(), 0);
}

#[test]
fn coupon_and_property_harness_via_public_api() {
    let mut cart = Cart::new();
    cart.add("Bàn phím", 1_000_000, 1).unwrap();
    assert_eq!(
        cart.after_coupon(Coupon::ThresholdPercentage {
            min_total: 900_000,
            percent: 20,
        }),
        800_000
    );

    // Kiểm tra harness thu nhỏ phản ví dụ thông qua API công khai
    let mut rng = Generator::new(1234);
    let failure =
        check_u64_property(500, |_| rng.range_u64(500, 100_000), |pct| pct <= 100).unwrap_err();
    assert_eq!(failure.shrunk, 101);
}
