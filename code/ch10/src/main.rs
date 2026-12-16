#![forbid(unsafe_code)]

//! Chương 10: Kiểu liệt kê (Algebraic Sum Types), `Option<T>`, Tối ưu Con trỏ Rỗng (NPO),
//! và Bộ công cụ So khớp Mẫu (`match`, `if let`, `let ... else`, `while let`, `matches!`).

use std::mem::{align_of, size_of};
use std::num::NonZeroU64;

/// Cấp độ vận chuyển (C-like Enum — các biến thể không mang payload).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShippingTier {
    Standard,
    Express,
    SameDay,
}

impl ShippingTier {
    /// Cước phí cơ sở (VND) theo từng hạng giao hàng.
    pub const fn base_fee_vnd(self) -> u64 {
        match self {
            Self::Standard => 25_000,
            Self::Express => 45_000,
            Self::SameDay => 80_000,
        }
    }

    /// Cam kết thời gian giao hàng tối đa (giờ).
    pub const fn sla_hours(self) -> u8 {
        match self {
            Self::Standard => 72,
            Self::Express => 24,
            Self::SameDay => 4,
        }
    }

    /// Mã rút gọn dùng cho biên bản điều phối.
    pub const fn code(self) -> &'static str {
        match self {
            Self::Standard => "STD",
            Self::Express => "EXP",
            Self::SameDay => "SMD",
        }
    }
}

/// Kênh thanh toán minh họa enum pha trộn biến thể struct, tuple và `Option` lồng nhau.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaymentChannel {
    Cod {
        max_cash_vnd: u64,
    },
    BankTransfer(String),
    EWallet {
        provider: String,
        promo_code: Option<String>,
    },
}

impl PaymentChannel {
    /// Tạo kênh ví điện tử có kiểm chứng tên nhà cung cấp không rỗng.
    pub fn ewallet(provider: String, promo_code: Option<String>) -> Option<Self> {
        if provider.trim().is_empty() {
            return None;
        }
        Some(Self::EWallet {
            provider,
            promo_code,
        })
    }

    /// Trả về mã khuyến mãi đang gắn với ví điện tử (nếu có) bằng mượn không sao chép.
    pub fn promo_code(&self) -> Option<&str> {
        match self {
            Self::EWallet { promo_code, .. } => promo_code.as_deref(),
            Self::Cod { .. } | Self::BankTransfer(_) => None,
        }
    }

    /// Thu hồi (tiêu thụ một lần) mã khuyến mãi bên trong ví bằng `Option::take()`.
    pub fn claim_promo(&mut self) -> Option<String> {
        if let Self::EWallet { promo_code, .. } = self {
            promo_code.take()
        } else {
            None
        }
    }

    /// Mô tả ngắn gọn kênh thanh toán hiện hành.
    pub fn summary(&self) -> String {
        match self {
            Self::Cod { max_cash_vnd } => {
                format!("COD (tối đa {max_cash_vnd} VND)")
            }
            Self::BankTransfer(reference) => {
                format!("Chuyển khoản [{reference}]")
            }
            Self::EWallet {
                provider,
                promo_code: Some(code),
            } => format!("Ví {provider} (mã ưu đãi {code})"),
            Self::EWallet {
                provider,
                promo_code: None,
            } => format!("Ví {provider} (không mã ưu đãi)"),
        }
    }
}

/// Lý do hủy đơn minh họa mẫu khoảng (`..=`), mẫu gộp (`|`) và ràng buộc (`@`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CancelReason {
    CustomerChangedMind,
    OutOfStock { sku: String },
    FraudFlagged { risk_score: u8 },
    PaymentExpired,
}

impl CancelReason {
    /// Phân tầng mức độ nghiêm trọng của lý do hủy đơn.
    pub const fn severity_band(&self) -> &'static str {
        match self {
            Self::FraudFlagged {
                risk_score: 80..=100,
            } => "CRITICAL",
            Self::FraudFlagged {
                risk_score: 40..=79,
            } => "HIGH",
            Self::FraudFlagged { .. } | Self::OutOfStock { .. } => "MEDIUM",
            Self::CustomerChangedMind | Self::PaymentExpired => "LOW",
        }
    }

    /// Sinh ghi chú kiểm toán chi tiết sử dụng ràng buộc `@` để vừa kiểm tra vừa giữ giá trị.
    pub fn audit_note(&self) -> String {
        match self {
            Self::FraudFlagged {
                risk_score: score @ 80..=100,
            } => format!("Gian lận nguy cấp (điểm rủi ro {score}/100) — cần thu hồi ngay"),
            Self::FraudFlagged {
                risk_score: score @ 40..=79,
            } => format!("Cảnh báo rủi ro cao (điểm {score}/100) — tạm giữ xác minh"),
            Self::FraudFlagged { risk_score } => {
                format!("Rủi ro thấp (điểm {risk_score}/100)")
            }
            Self::OutOfStock { sku } => format!("Hết tồn kho cho mã SKU '{sku}'"),
            Self::CustomerChangedMind => "Khách hàng chủ động hủy trước khi xuất kho".to_string(),
            Self::PaymentExpired => "Hết thời hạn thanh toán tự động".to_string(),
        }
    }
}

/// Trạng thái vòng đời đơn hàng: Kiểu Tổng (Sum Type) loại bỏ mọi tổ hợp cờ boolean vô nghĩa.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OrderStatus {
    AwaitingPayment {
        amount_vnd: u64,
        channel: PaymentChannel,
    },
    Packing {
        warehouse: String,
        tier: ShippingTier,
    },
    InTransit {
        tracking_code: String,
        driver_name: String,
        eta_hours: u8,
    },
    Delivered {
        recipient: String,
        received_at: String,
        rating: Option<u8>,
    },
    Cancelled(CancelReason),
}

/// Lệnh chuyển đổi trạng thái hợp lệ gửi vào máy trạng thái `OrderStatus`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OrderCommand {
    ConfirmPayment {
        warehouse: String,
        tier: ShippingTier,
    },
    Dispatch {
        tracking_code: String,
        driver_name: String,
        eta_hours: u8,
    },
    CompleteDelivery {
        recipient: String,
        received_at: String,
        rating: Option<u8>,
    },
    RateDelivery(u8),
    Cancel(CancelReason),
}

impl OrderCommand {
    /// Tên pha lệnh dùng trong thông báo từ chối.
    pub const fn name(&self) -> &'static str {
        match self {
            Self::ConfirmPayment { .. } => "ConfirmPayment",
            Self::Dispatch { .. } => "Dispatch",
            Self::CompleteDelivery { .. } => "CompleteDelivery",
            Self::RateDelivery(_) => "RateDelivery",
            Self::Cancel(_) => "Cancel",
        }
    }
}

/// Kết quả chuyển đổi trạng thái bảo toàn quyền sở hữu khi bị từ chối.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransitionResult {
    Moved(OrderStatus),
    Rejected { status: OrderStatus, reason: String },
}

impl OrderStatus {
    /// Smart constructor bảo đảm đơn hàng mới luôn có số tiền dương.
    pub fn new_order(amount_vnd: u64, channel: PaymentChannel) -> Option<Self> {
        if amount_vnd == 0 {
            return None;
        }
        Some(Self::AwaitingPayment {
            amount_vnd,
            channel,
        })
    }

    /// Tên pha hiện tại của đơn hàng.
    pub const fn phase_name(&self) -> &'static str {
        match self {
            Self::AwaitingPayment { .. } => "Chờ thanh toán",
            Self::Packing { .. } => "Đang đóng gói",
            Self::InTransit { .. } => "Đang vận chuyển",
            Self::Delivered { .. } => "Đã giao thành công",
            Self::Cancelled(_) => "Đã hủy",
        }
    }

    /// Kiểm tra đơn đã chạm trạng thái kết thúc hay chưa bằng macro `matches!`.
    pub const fn is_terminal(&self) -> bool {
        matches!(self, Self::Delivered { .. } | Self::Cancelled(_))
    }

    /// Trích xuất mã vận đơn (chỉ tồn tại ở pha `InTransit`).
    pub fn tracking_code(&self) -> Option<&str> {
        if let Self::InTransit { tracking_code, .. } = self {
            Some(tracking_code.as_str())
        } else {
            None
        }
    }

    /// Trích xuất điểm đánh giá sao (1..=5) nếu đơn đã giao và khách có chấm điểm.
    pub const fn delivery_rating(&self) -> Option<u8> {
        if let Self::Delivered { rating, .. } = self {
            *rating
        } else {
            None
        }
    }

    /// Phân loại mức độ khẩn cấp theo `eta_hours` của đơn đang vận chuyển.
    pub const fn eta_urgency(&self) -> Option<&'static str> {
        match self {
            Self::InTransit {
                eta_hours: 0..=4, ..
            } => Some("HỎA TỐC"),
            Self::InTransit {
                eta_hours: 5..=24, ..
            } => Some("TRONG NGÀY"),
            Self::InTransit { .. } => Some("TIÊU CHUẨN"),
            Self::AwaitingPayment { .. }
            | Self::Packing { .. }
            | Self::Delivered { .. }
            | Self::Cancelled(_) => None,
        }
    }

    /// Tính cước vận chuyển áp dụng ở pha `Packing` hoặc `InTransit`.
    pub const fn shipping_fee_vnd(&self) -> Option<u64> {
        match self {
            Self::Packing { tier, .. } => Some(tier.base_fee_vnd()),
            Self::InTransit { eta_hours, .. } if *eta_hours <= 4 => {
                Some(ShippingTier::SameDay.base_fee_vnd())
            }
            Self::InTransit { eta_hours, .. } if *eta_hours <= 24 => {
                Some(ShippingTier::Express.base_fee_vnd())
            }
            Self::InTransit { .. } => Some(ShippingTier::Standard.base_fee_vnd()),
            Self::AwaitingPayment { .. } | Self::Delivered { .. } | Self::Cancelled(_) => None,
        }
    }

    /// Mô tả chi tiết trạng thái đơn bằng `match` vét cạn.
    pub fn describe(&self) -> String {
        match self {
            Self::AwaitingPayment {
                amount_vnd,
                channel,
            } => format!(
                "[CHỜ THANH TOÁN] {} VND qua {}",
                amount_vnd,
                channel.summary()
            ),
            Self::Packing { warehouse, tier } => format!(
                "[ĐÓNG GÓI] Kho '{warehouse}' | Hạng {} (SLA {}h)",
                tier.code(),
                tier.sla_hours()
            ),
            Self::InTransit {
                tracking_code,
                driver_name,
                eta_hours,
            } => {
                format!("[VẬN CHUYỂN] Mã {tracking_code} | Tài xế {driver_name} | ETA {eta_hours}h")
            }
            Self::Delivered {
                recipient,
                received_at,
                rating: Some(stars),
            } => format!("[ĐÃ GIAO] Người nhận {recipient} lúc {received_at} | {stars}/5 sao"),
            Self::Delivered {
                recipient,
                received_at,
                rating: None,
            } => format!("[ĐÃ GIAO] Người nhận {recipient} lúc {received_at} | chưa đánh giá"),
            Self::Cancelled(reason) => {
                format!(
                    "[ĐÃ HỦY - {}] {}",
                    reason.severity_band(),
                    reason.audit_note()
                )
            }
        }
    }

    /// Chuyển đổi trạng thái theo máy trạng thái đại số `(OrderStatus, OrderCommand)`.
    pub fn apply(self, cmd: OrderCommand) -> TransitionResult {
        match (self, cmd) {
            (
                Self::AwaitingPayment {
                    amount_vnd,
                    channel,
                },
                OrderCommand::ConfirmPayment { warehouse, tier },
            ) => {
                if warehouse.trim().is_empty() {
                    return TransitionResult::Rejected {
                        status: Self::AwaitingPayment {
                            amount_vnd,
                            channel,
                        },
                        reason: "tên kho đóng gói không được để trống".to_string(),
                    };
                }
                TransitionResult::Moved(Self::Packing { warehouse, tier })
            }
            (
                Self::Packing { warehouse, tier },
                OrderCommand::Dispatch {
                    tracking_code,
                    driver_name,
                    eta_hours,
                },
            ) => {
                if tracking_code.trim().is_empty()
                    || driver_name.trim().is_empty()
                    || eta_hours == 0
                {
                    return TransitionResult::Rejected {
                        status: Self::Packing { warehouse, tier },
                        reason: "mã vận đơn, tên tài xế phải hợp lệ và ETA > 0".to_string(),
                    };
                }
                TransitionResult::Moved(Self::InTransit {
                    tracking_code,
                    driver_name,
                    eta_hours,
                })
            }
            (
                Self::InTransit {
                    tracking_code,
                    driver_name,
                    eta_hours,
                },
                OrderCommand::CompleteDelivery {
                    recipient,
                    received_at,
                    rating,
                },
            ) => {
                if recipient.trim().is_empty() || received_at.trim().is_empty() {
                    return TransitionResult::Rejected {
                        status: Self::InTransit {
                            tracking_code,
                            driver_name,
                            eta_hours,
                        },
                        reason: "người nhận và thời điểm giao không được để trống".to_string(),
                    };
                }
                if matches!(rating, Some(stars) if !(1..=5).contains(&stars)) {
                    return TransitionResult::Rejected {
                        status: Self::InTransit {
                            tracking_code,
                            driver_name,
                            eta_hours,
                        },
                        reason: "điểm đánh giá ban đầu phải nằm trong khoảng 1..=5".to_string(),
                    };
                }
                TransitionResult::Moved(Self::Delivered {
                    recipient,
                    received_at,
                    rating,
                })
            }
            (
                Self::Delivered {
                    recipient,
                    received_at,
                    rating,
                },
                OrderCommand::RateDelivery(stars),
            ) => {
                if !(1..=5).contains(&stars) {
                    return TransitionResult::Rejected {
                        status: Self::Delivered {
                            recipient,
                            received_at,
                            rating,
                        },
                        reason: format!("điểm đánh giá {stars} nằm ngoài khoảng 1..=5"),
                    };
                }
                TransitionResult::Moved(Self::Delivered {
                    recipient,
                    received_at,
                    rating: Some(stars),
                })
            }
            (Self::AwaitingPayment { .. } | Self::Packing { .. }, OrderCommand::Cancel(reason)) => {
                TransitionResult::Moved(Self::Cancelled(reason))
            }
            (
                Self::InTransit { .. },
                OrderCommand::Cancel(reason @ CancelReason::FraudFlagged { risk_score }),
            ) if risk_score >= 80 => TransitionResult::Moved(Self::Cancelled(reason)),
            (
                Self::InTransit {
                    tracking_code,
                    driver_name,
                    eta_hours,
                },
                OrderCommand::Cancel(reason),
            ) => TransitionResult::Rejected {
                status: Self::InTransit {
                    tracking_code,
                    driver_name,
                    eta_hours,
                },
                reason: format!(
                    "đơn đang giao chỉ được thu hồi khẩn với rủi ro >= 80 (hiện là {})",
                    reason.severity_band()
                ),
            },
            (status @ (Self::Delivered { .. } | Self::Cancelled(_)), cmd) => {
                TransitionResult::Rejected {
                    reason: format!(
                        "trạng thái kết thúc '{}' không tiếp nhận lệnh '{}'",
                        status.phase_name(),
                        cmd.name()
                    ),
                    status,
                }
            }
            (status, cmd) => TransitionResult::Rejected {
                reason: format!(
                    "không thể áp dụng lệnh '{}' khi đơn ở trạng thái '{}'",
                    cmd.name(),
                    status.phase_name()
                ),
                status,
            },
        }
    }
}

/// Một bản ghi đơn hàng trong sổ cái điều phối.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrderEntry {
    pub id: String,
    pub status: OrderStatus,
}

/// Kết quả áp dụng lệnh lên sổ cái đơn hàng.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LedgerCommandOutcome {
    NotFound,
    Applied(&'static str),
    Rejected(String),
}

/// Sổ cái quản lý tập đơn hàng với các phép tìm kiếm `Option` và `let ... else`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OrderLedger {
    entries: Vec<OrderEntry>,
}

impl OrderLedger {
    /// Khởi tạo sổ cái rỗng.
    pub fn new() -> Self {
        Self::default()
    }

    /// Số lượng đơn hàng hiện có trong sổ cái.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Kiểm tra sổ cái có đang trống hay không.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Thêm đơn hàng mới; từ chối nếu mã trống hoặc bị trùng lặp.
    pub fn insert(&mut self, id: impl Into<String>, status: OrderStatus) -> bool {
        let id = id.into();
        if id.trim().is_empty() || self.entries.iter().any(|entry| entry.id == id) {
            return false;
        }
        self.entries.push(OrderEntry { id, status });
        true
    }

    /// Tìm trạng thái đơn hàng theo mã bằng mượn đọc `Option<&OrderStatus>`.
    pub fn find(&self, id: &str) -> Option<&OrderStatus> {
        self.entries
            .iter()
            .find(|entry| entry.id == id)
            .map(|entry| &entry.status)
    }

    /// Trả về nhãn mức khẩn cấp ETA bằng chuỗi `let ... else` thoát sớm giữ mã phẳng.
    pub fn eta_label_or_default(&self, id: &str) -> &'static str {
        let Some(status) = self.find(id) else {
            return "KHÔNG TÌM THẤY";
        };
        let Some(urgency) = status.eta_urgency() else {
            return "CHƯA VẬN CHUYỂN";
        };
        urgency
    }

    /// Áp dụng lệnh chuyển đổi trạng thái vào đơn `id` mà không cần clone dữ liệu.
    pub fn apply_command(&mut self, id: &str, cmd: OrderCommand) -> LedgerCommandOutcome {
        let Some(entry) = self.entries.iter_mut().find(|e| e.id == id) else {
            return LedgerCommandOutcome::NotFound;
        };

        let placeholder = OrderStatus::Cancelled(CancelReason::PaymentExpired);
        let current = std::mem::replace(&mut entry.status, placeholder);
        match current.apply(cmd) {
            TransitionResult::Moved(next) => {
                let phase = next.phase_name();
                entry.status = next;
                LedgerCommandOutcome::Applied(phase)
            }
            TransitionResult::Rejected { status, reason } => {
                entry.status = status;
                LedgerCommandOutcome::Rejected(reason)
            }
        }
    }

    /// Lấy toàn bộ danh sách đơn đang vận chuyển cùng mã vận đơn.
    pub fn active_trackings(&self) -> Vec<(&str, &str)> {
        let mut out = Vec::new();
        for entry in &self.entries {
            if let Some(code) = entry.status.tracking_code() {
                out.push((entry.id.as_str(), code));
            }
        }
        out
    }
}

/// Hàng đợi xử lý tuần tự các sự kiện bằng vòng lặp `while let`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DispatchQueue {
    items: Vec<(String, OrderCommand)>,
}

impl DispatchQueue {
    /// Tạo hàng đợi rỗng.
    pub fn new() -> Self {
        Self::default()
    }

    /// Đưa cặp `(order_id, cmd)` vào cuối hàng đợi.
    pub fn push(&mut self, order_id: impl Into<String>, cmd: OrderCommand) {
        self.items.push((order_id.into(), cmd));
    }

    /// Xử lý lần lượt từ đầu hàng đợi cho tới khi rỗng bằng `while let`.
    pub fn drain_onto(&mut self, ledger: &mut OrderLedger) -> Vec<(String, LedgerCommandOutcome)> {
        self.items.reverse();
        let mut outcomes = Vec::with_capacity(self.items.len());
        while let Some((order_id, cmd)) = self.items.pop() {
            let outcome = ledger.apply_command(&order_id, cmd);
            outcomes.push((order_id, outcome));
        }
        outcomes
    }
}

/// Chia đều số lượng sản phẩm vào các thùng hàng, trả về `Some((mỗi_thùng, dư))` hoặc `None` nếu `boxes == 0`.
pub fn safe_split_units(total_units: u32, boxes: u32) -> Option<(u32, u32)> {
    total_units
        .checked_div(boxes)
        .map(|per_box| (per_box, total_units % boxes))
}

/// Phân hạng khách hàng bằng mẫu khoảng `..=` và điều kiện bảo vệ `if` (match guards).
pub const fn classify_customer_tier(age: u8, has_id_card: bool, orders_count: u32) -> &'static str {
    match age {
        0..=12 => "Thiếu nhi",
        13..=17 if has_id_card => "Vị thành niên (đã xác thực CCCD)",
        13..=17 => "Vị thành niên (chưa có CCCD)",
        18..=59 if orders_count >= 10 => "Thành viên thân thiết",
        18..=59 => "Thành viên tiêu chuẩn",
        60..=u8::MAX => "Khách hàng cao tuổi ưu tiên",
    }
}

/// Giải mã mã giảm giá dạng `"VIP10"` hoặc `"SALE25"` (giới hạn 1..=80%) bằng mẫu lát cắt (slice patterns).
pub fn parse_coupon_discount(raw: &str) -> Option<u8> {
    match raw.trim().as_bytes() {
        [b'V', b'I', b'P', rest @ ..] | [b'S', b'A', b'L', b'E', rest @ ..] => {
            let digits = std::str::from_utf8(rest).ok()?;
            let pct: u8 = digits.parse().ok()?;
            match pct {
                1..=80 => Some(pct),
                0 | 81..=u8::MAX => None,
            }
        }
        _ => None,
    }
}

/// Báo cáo đo đạc kích thước bộ nhớ thực tế của Enum, `Option` và tối ưu hóa khe trống (Niche / NPO).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EnumLayoutReport {
    pub shipping_tier_size: usize,
    pub option_shipping_tier_size: usize,
    pub bool_size: usize,
    pub option_bool_size: usize,
    pub ref_order_size: usize,
    pub option_ref_order_size: usize,
    pub nonzero_u64_size: usize,
    pub option_nonzero_u64_size: usize,
    pub u64_size: usize,
    pub option_u64_size: usize,
    pub string_size: usize,
    pub option_string_size: usize,
    pub order_status_size: usize,
    pub order_status_align: usize,
}

/// Đo kích thước & độ căn chỉnh các kiểu đại số tại thời điểm biên dịch bằng `std::mem`.
pub const fn inspect_enum_layouts() -> EnumLayoutReport {
    EnumLayoutReport {
        shipping_tier_size: size_of::<ShippingTier>(),
        option_shipping_tier_size: size_of::<Option<ShippingTier>>(),
        bool_size: size_of::<bool>(),
        option_bool_size: size_of::<Option<bool>>(),
        ref_order_size: size_of::<&OrderStatus>(),
        option_ref_order_size: size_of::<Option<&OrderStatus>>(),
        nonzero_u64_size: size_of::<NonZeroU64>(),
        option_nonzero_u64_size: size_of::<Option<NonZeroU64>>(),
        u64_size: size_of::<u64>(),
        option_u64_size: size_of::<Option<u64>>(),
        string_size: size_of::<String>(),
        option_string_size: size_of::<Option<String>>(),
        order_status_size: size_of::<OrderStatus>(),
        order_status_align: align_of::<OrderStatus>(),
    }
}

fn main() {
    println!("============================================================");
    println!("CHƯƠNG 10 — ENUMS, OPTION<T>, NPO LAYOUT & PATTERN MATCHING");
    println!("============================================================\n");

    let layout = inspect_enum_layouts();
    println!("1) Kiểm chứng Bố cục Bộ nhớ Enum & Tối ưu Niche / NPO:");
    println!(
        "   - ShippingTier: {}B | Option<ShippingTier>: {}B (tận dụng niche tag!)",
        layout.shipping_tier_size, layout.option_shipping_tier_size
    );
    println!(
        "   - bool        : {}B | Option<bool>        : {}B (tận dụng niche 2..=255!)",
        layout.bool_size, layout.option_bool_size
    );
    println!(
        "   - &OrderStatus: {}B | Option<&OrderStatus>: {}B (Null Pointer Optimization 0x0)",
        layout.ref_order_size, layout.option_ref_order_size
    );
    println!(
        "   - NonZeroU64  : {}B | Option<NonZeroU64>  : {}B (tận dụng niche 0!)",
        layout.nonzero_u64_size, layout.option_nonzero_u64_size
    );
    println!(
        "   - u64         : {}B | Option<u64>         : {}B (không có niche -> tag + padding)",
        layout.u64_size, layout.option_u64_size
    );
    println!(
        "   - String      : {}B | Option<String>      : {}B (mượn niche từ con trỏ NonNull của Vec!)",
        layout.string_size, layout.option_string_size
    );
    println!(
        "   - OrderStatus : {}B (align={}B)\n",
        layout.order_status_size, layout.order_status_align
    );

    let mut wallet = PaymentChannel::ewallet(String::from("MoMo"), Some(String::from("VIP25")))
        .expect("ví điện tử hợp lệ");
    let claimed_code = wallet.claim_promo();
    println!(
        "2) Thu hồi mã ưu đãi bằng Option::take(): {:?} (còn lại: {:?})",
        claimed_code,
        wallet.promo_code()
    );
    if let Some(pct) = claimed_code.as_deref().and_then(parse_coupon_discount) {
        println!("   -> Mã hợp lệ: giảm {pct}%");
    }

    let mut ledger = OrderLedger::new();
    let order1 = OrderStatus::new_order(
        450_000,
        PaymentChannel::BankTransfer(String::from("VCB-20260905")),
    )
    .expect("giá trị đơn > 0");
    let order2 = OrderStatus::new_order(220_000, wallet).expect("giá trị đơn > 0");
    ledger.insert("ORD-1001", order1);
    ledger.insert("ORD-1002", order2);

    let mut queue = DispatchQueue::new();
    queue.push(
        "ORD-1001",
        OrderCommand::ConfirmPayment {
            warehouse: String::from("Kho Cầu Giấy"),
            tier: ShippingTier::SameDay,
        },
    );
    queue.push(
        "ORD-1001",
        OrderCommand::Dispatch {
            tracking_code: String::from("SPX-778899"),
            driver_name: String::from("Trần Văn Minh"),
            eta_hours: 3,
        },
    );
    queue.push(
        "ORD-1002",
        OrderCommand::Cancel(CancelReason::FraudFlagged { risk_score: 92 }),
    );

    println!("\n3) Kết quả chạy hàng đợi sự kiện (while let):");
    for (id, outcome) in queue.drain_onto(&mut ledger) {
        println!("   - {id}: {outcome:?}");
    }

    println!("\n4) Trạng thái sổ cái & tra cứu `let ... else`:");
    for id in ["ORD-1001", "ORD-1002", "ORD-9999"] {
        let eta_label = ledger.eta_label_or_default(id);
        let desc = ledger
            .find(id)
            .map(OrderStatus::describe)
            .unwrap_or_else(|| String::from("[KHÔNG TỒN TẠI]"));
        println!("   - {id} [{eta_label}]: {desc}");
    }

    println!("\n5) Chia thùng hàng an toàn & phân hạng khách hàng:");
    println!("   - 20 sản phẩm / 6 thùng: {:?}", safe_split_units(20, 6));
    println!("   - 20 sản phẩm / 0 thùng: {:?}", safe_split_units(20, 0));
    println!(
        "   - Phân hạng (16t, CCCD=true, 2 đơn): {}",
        classify_customer_tier(16, true, 2)
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_awaiting(amount: u64) -> OrderStatus {
        OrderStatus::new_order(
            amount,
            PaymentChannel::Cod {
                max_cash_vnd: 2_000_000,
            },
        )
        .unwrap()
    }

    #[test]
    fn test_01_shipping_tier_fees_slas_and_codes() {
        assert_eq!(ShippingTier::Standard.base_fee_vnd(), 25_000);
        assert_eq!(ShippingTier::Express.sla_hours(), 24);
        assert_eq!(ShippingTier::SameDay.code(), "SMD");
    }

    #[test]
    fn test_02_payment_channel_ewallet_rejects_blank_provider() {
        assert!(PaymentChannel::ewallet("  \t ".into(), None).is_none());
        let ch = PaymentChannel::ewallet("ZaloPay".into(), Some("VIP15".into())).unwrap();
        assert_eq!(ch.promo_code(), Some("VIP15"));
        assert!(ch.summary().contains("VIP15"));
    }

    #[test]
    fn test_03_payment_channel_claim_promo_uses_option_take_once() {
        let mut wallet = PaymentChannel::ewallet("MoMo".into(), Some("SALE30".into())).unwrap();
        assert_eq!(wallet.claim_promo(), Some("SALE30".to_string()));
        assert_eq!(wallet.claim_promo(), None);
        assert_eq!(wallet.promo_code(), None);

        let mut cod = PaymentChannel::Cod {
            max_cash_vnd: 500_000,
        };
        assert_eq!(cod.claim_promo(), None);
    }

    #[test]
    fn test_04_cancel_reason_severity_bands_and_at_bindings() {
        let crit = CancelReason::FraudFlagged { risk_score: 95 };
        assert_eq!(crit.severity_band(), "CRITICAL");
        assert!(crit.audit_note().contains("95/100"));

        let high = CancelReason::FraudFlagged { risk_score: 40 };
        assert_eq!(high.severity_band(), "HIGH");

        let med_fraud = CancelReason::FraudFlagged { risk_score: 39 };
        let med_oos = CancelReason::OutOfStock {
            sku: "SKU-01".into(),
        };
        assert_eq!(med_fraud.severity_band(), "MEDIUM");
        assert_eq!(med_oos.severity_band(), "MEDIUM");
        assert_eq!(CancelReason::CustomerChangedMind.severity_band(), "LOW");
    }

    #[test]
    fn test_05_new_order_rejects_zero_amount() {
        assert!(OrderStatus::new_order(0, PaymentChannel::BankTransfer("REF-1".into())).is_none());
        let order = sample_awaiting(100_000);
        assert_eq!(order.phase_name(), "Chờ thanh toán");
        assert!(!order.is_terminal());
    }

    #[test]
    fn test_06_full_happy_path_lifecycle_and_rating() {
        let order = sample_awaiting(500_000);

        let TransitionResult::Moved(packing) = order.apply(OrderCommand::ConfirmPayment {
            warehouse: "Kho HN".into(),
            tier: ShippingTier::Express,
        }) else {
            panic!("ConfirmPayment phải thành công");
        };
        assert_eq!(packing.shipping_fee_vnd(), Some(45_000));

        let TransitionResult::Moved(in_transit) = packing.apply(OrderCommand::Dispatch {
            tracking_code: "TRK-10".into(),
            driver_name: "Nam".into(),
            eta_hours: 12,
        }) else {
            panic!("Dispatch phải thành công");
        };
        assert_eq!(in_transit.tracking_code(), Some("TRK-10"));
        assert_eq!(in_transit.eta_urgency(), Some("TRONG NGÀY"));

        let TransitionResult::Moved(delivered) = in_transit.apply(OrderCommand::CompleteDelivery {
            recipient: "Lan".into(),
            received_at: "10:00".into(),
            rating: None,
        }) else {
            panic!("CompleteDelivery phải thành công");
        };
        assert!(delivered.is_terminal());
        assert_eq!(delivered.delivery_rating(), None);

        let TransitionResult::Moved(rated) = delivered.apply(OrderCommand::RateDelivery(5)) else {
            panic!("RateDelivery hợp lệ phải thành công");
        };
        assert_eq!(rated.delivery_rating(), Some(5));
        assert!(rated.describe().contains("5/5 sao"));
    }

    #[test]
    fn test_07_rejected_transition_preserves_original_status_ownership() {
        let order = sample_awaiting(150_000);
        let result = order.apply(OrderCommand::ConfirmPayment {
            warehouse: "   ".into(),
            tier: ShippingTier::Standard,
        });
        match result {
            TransitionResult::Rejected { status, reason } => {
                assert!(reason.contains("trống"));
                assert_eq!(status.phase_name(), "Chờ thanh toán");
            }
            TransitionResult::Moved(_) => panic!("kho rỗng phải bị từ chối"),
        }
    }

    #[test]
    fn test_08_cannot_dispatch_before_payment_or_with_zero_eta() {
        let awaiting = sample_awaiting(100_000);
        assert!(matches!(
            awaiting.apply(OrderCommand::Dispatch {
                tracking_code: "TRK-1".into(),
                driver_name: "A".into(),
                eta_hours: 5,
            }),
            TransitionResult::Rejected { .. }
        ));

        let packing = OrderStatus::Packing {
            warehouse: "Kho SG".into(),
            tier: ShippingTier::SameDay,
        };
        assert!(matches!(
            packing.apply(OrderCommand::Dispatch {
                tracking_code: "TRK-1".into(),
                driver_name: "A".into(),
                eta_hours: 0,
            }),
            TransitionResult::Rejected { .. }
        ));
    }

    #[test]
    fn test_09_rating_bounds_enforce_one_to_five() {
        let transit = OrderStatus::InTransit {
            tracking_code: "TRK-2".into(),
            driver_name: "B".into(),
            eta_hours: 3,
        };
        let invalid_initial = transit.apply(OrderCommand::CompleteDelivery {
            recipient: "An".into(),
            received_at: "12:00".into(),
            rating: Some(6),
        });
        let TransitionResult::Rejected { status, .. } = invalid_initial else {
            panic!("rating=6 phải bị từ chối");
        };

        let TransitionResult::Moved(delivered) = status.apply(OrderCommand::CompleteDelivery {
            recipient: "An".into(),
            received_at: "12:00".into(),
            rating: Some(1),
        }) else {
            panic!("rating=1 hợp lệ");
        };
        assert!(matches!(
            delivered.apply(OrderCommand::RateDelivery(0)),
            TransitionResult::Rejected { .. }
        ));
    }

    #[test]
    fn test_10_intransit_cancel_guard_requires_high_fraud_risk() {
        let transit = OrderStatus::InTransit {
            tracking_code: "TRK-99".into(),
            driver_name: "C".into(),
            eta_hours: 30,
        };

        // Risk 79 chưa đủ ngưỡng >= 80 -> từ chối, giữ nguyên InTransit
        let TransitionResult::Rejected { status, .. } =
            transit.apply(OrderCommand::Cancel(CancelReason::FraudFlagged {
                risk_score: 79,
            }))
        else {
            panic!("risk 79 không được hủy đơn đang vận chuyển");
        };

        // Risk 80 đạt ngưỡng -> cho phép thu hồi khẩn
        let TransitionResult::Moved(cancelled) =
            status.apply(OrderCommand::Cancel(CancelReason::FraudFlagged {
                risk_score: 80,
            }))
        else {
            panic!("risk 80 phải cho phép thu hồi khẩn");
        };
        assert!(cancelled.is_terminal());
    }

    #[test]
    fn test_11_terminal_cancelled_state_rejects_all_further_commands() {
        let cancelled = OrderStatus::Cancelled(CancelReason::PaymentExpired);
        assert!(cancelled.is_terminal());
        assert!(matches!(
            cancelled.apply(OrderCommand::ConfirmPayment {
                warehouse: "Kho".into(),
                tier: ShippingTier::Standard,
            }),
            TransitionResult::Rejected { .. }
        ));
    }

    #[test]
    fn test_12_eta_urgency_and_shipping_fee_ranges() {
        let fast = OrderStatus::InTransit {
            tracking_code: "A".into(),
            driver_name: "D".into(),
            eta_hours: 4,
        };
        let mid = OrderStatus::InTransit {
            tracking_code: "B".into(),
            driver_name: "D".into(),
            eta_hours: 24,
        };
        let slow = OrderStatus::InTransit {
            tracking_code: "C".into(),
            driver_name: "D".into(),
            eta_hours: 48,
        };

        assert_eq!(fast.eta_urgency(), Some("HỎA TỐC"));
        assert_eq!(fast.shipping_fee_vnd(), Some(80_000));
        assert_eq!(mid.eta_urgency(), Some("TRONG NGÀY"));
        assert_eq!(mid.shipping_fee_vnd(), Some(45_000));
        assert_eq!(slow.eta_urgency(), Some("TIÊU CHUẨN"));
        assert_eq!(slow.shipping_fee_vnd(), Some(25_000));
        assert_eq!(sample_awaiting(10_000).eta_urgency(), None);
        assert_eq!(sample_awaiting(10_000).shipping_fee_vnd(), None);
    }

    #[test]
    fn test_13_ledger_insert_deduplication_and_blank_id() {
        let mut ledger = OrderLedger::new();
        assert!(ledger.is_empty());
        assert!(!ledger.insert("   ", sample_awaiting(100)));
        assert!(ledger.insert("ORD-1", sample_awaiting(100)));
        assert!(!ledger.insert("ORD-1", sample_awaiting(200)));
        assert_eq!(ledger.len(), 1);
    }

    #[test]
    fn test_14_ledger_eta_label_or_default_let_else_paths() {
        let mut ledger = OrderLedger::new();
        ledger.insert("WAIT", sample_awaiting(10_000));
        ledger.insert(
            "FAST",
            OrderStatus::InTransit {
                tracking_code: "SPX-1".into(),
                driver_name: "Tài".into(),
                eta_hours: 2,
            },
        );

        assert_eq!(ledger.eta_label_or_default("MISSING"), "KHÔNG TÌM THẤY");
        assert_eq!(ledger.eta_label_or_default("WAIT"), "CHƯA VẬN CHUYỂN");
        assert_eq!(ledger.eta_label_or_default("FAST"), "HỎA TỐC");
    }

    #[test]
    fn test_15_ledger_apply_command_and_active_trackings() {
        let mut ledger = OrderLedger::new();
        assert_eq!(
            ledger.apply_command("NOPE", OrderCommand::Cancel(CancelReason::PaymentExpired)),
            LedgerCommandOutcome::NotFound
        );

        ledger.insert("ORD-1", sample_awaiting(50_000));
        assert_eq!(
            ledger.apply_command(
                "ORD-1",
                OrderCommand::ConfirmPayment {
                    warehouse: "Kho B".into(),
                    tier: ShippingTier::Standard,
                }
            ),
            LedgerCommandOutcome::Applied("Đang đóng gói")
        );
        assert_eq!(
            ledger.apply_command(
                "ORD-1",
                OrderCommand::Dispatch {
                    tracking_code: "GHTK-88".into(),
                    driver_name: "Hải".into(),
                    eta_hours: 36,
                }
            ),
            LedgerCommandOutcome::Applied("Đang vận chuyển")
        );
        assert_eq!(ledger.active_trackings(), vec![("ORD-1", "GHTK-88")]);
    }

    #[test]
    fn test_16_dispatch_queue_drains_fifo_via_while_let() {
        let mut ledger = OrderLedger::new();
        ledger.insert("ORD-A", sample_awaiting(120_000));

        let mut queue = DispatchQueue::new();
        queue.push(
            "ORD-A",
            OrderCommand::ConfirmPayment {
                warehouse: "Kho A".into(),
                tier: ShippingTier::Express,
            },
        );
        queue.push(
            "ORD-A",
            OrderCommand::Dispatch {
                tracking_code: "VN-01".into(),
                driver_name: "Kiên".into(),
                eta_hours: 10,
            },
        );
        queue.push("ORD-MISSING", OrderCommand::RateDelivery(5));

        let outcomes = queue.drain_onto(&mut ledger);
        assert_eq!(
            outcomes,
            vec![
                (
                    "ORD-A".to_string(),
                    LedgerCommandOutcome::Applied("Đang đóng gói")
                ),
                (
                    "ORD-A".to_string(),
                    LedgerCommandOutcome::Applied("Đang vận chuyển")
                ),
                ("ORD-MISSING".to_string(), LedgerCommandOutcome::NotFound),
            ]
        );
        assert_eq!(ledger.find("ORD-A").unwrap().tracking_code(), Some("VN-01"));
    }

    #[test]
    fn test_17_safe_split_units_zero_and_remainder_boundaries() {
        assert_eq!(safe_split_units(20, 0), None);
        assert_eq!(safe_split_units(0, 5), Some((0, 0)));
        assert_eq!(safe_split_units(20, 6), Some((3, 2)));
        assert_eq!(safe_split_units(u32::MAX, 1), Some((u32::MAX, 0)));
    }

    #[test]
    fn test_18_classify_customer_tier_ranges_and_guards() {
        assert_eq!(classify_customer_tier(0, false, 99), "Thiếu nhi");
        assert_eq!(classify_customer_tier(12, true, 50), "Thiếu nhi");
        assert_eq!(
            classify_customer_tier(13, true, 0),
            "Vị thành niên (đã xác thực CCCD)"
        );
        assert_eq!(
            classify_customer_tier(17, false, 15),
            "Vị thành niên (chưa có CCCD)"
        );
        assert_eq!(classify_customer_tier(18, true, 9), "Thành viên tiêu chuẩn");
        assert_eq!(
            classify_customer_tier(59, false, 10),
            "Thành viên thân thiết"
        );
        assert_eq!(
            classify_customer_tier(60, false, 0),
            "Khách hàng cao tuổi ưu tiên"
        );
        assert_eq!(
            classify_customer_tier(u8::MAX, false, 0),
            "Khách hàng cao tuổi ưu tiên"
        );
    }

    #[test]
    fn test_19_parse_coupon_discount_slice_patterns_and_bounds() {
        assert_eq!(parse_coupon_discount("  VIP10 "), Some(10));
        assert_eq!(parse_coupon_discount("SALE80"), Some(80));
        assert_eq!(parse_coupon_discount("VIP1"), Some(1));
        assert_eq!(parse_coupon_discount("VIP0"), None);
        assert_eq!(parse_coupon_discount("SALE81"), None);
        assert_eq!(parse_coupon_discount("VIP999"), None);
        assert_eq!(parse_coupon_discount("FREE10"), None);
        assert_eq!(parse_coupon_discount("VIPxx"), None);
    }

    #[test]
    fn test_20_enum_layout_niche_and_npo_optimizations() {
        let report = inspect_enum_layouts();
        assert_eq!(report.shipping_tier_size, 1);
        assert_eq!(report.option_shipping_tier_size, 1);
        assert_eq!(report.bool_size, 1);
        assert_eq!(report.option_bool_size, 1);
        assert_eq!(report.ref_order_size, report.option_ref_order_size);
        assert_eq!(report.nonzero_u64_size, 8);
        assert_eq!(report.option_nonzero_u64_size, 8);
        assert_eq!(report.u64_size, 8);
        assert_eq!(report.option_u64_size, 16);
        assert_eq!(report.string_size, report.option_string_size);
        assert!(report.order_status_size >= size_of::<String>());
        assert!(report.order_status_align >= align_of::<u64>());
    }

    #[test]
    fn test_21_nested_option_bool_still_fits_in_single_byte() {
        assert_eq!(size_of::<Option<Option<bool>>>(), 1);
        assert_eq!(size_of::<Option<Option<ShippingTier>>>(), 1);
    }

    #[test]
    fn test_22_describe_covers_all_order_variants() {
        let s1 = sample_awaiting(99_000);
        let s2 = OrderStatus::Packing {
            warehouse: "W1".into(),
            tier: ShippingTier::Standard,
        };
        let s3 = OrderStatus::InTransit {
            tracking_code: "T1".into(),
            driver_name: "D1".into(),
            eta_hours: 1,
        };
        let s4 = OrderStatus::Delivered {
            recipient: "R1".into(),
            received_at: "08:00".into(),
            rating: None,
        };
        let s5 = OrderStatus::Cancelled(CancelReason::OutOfStock { sku: "X1".into() });

        assert!(s1.describe().contains("CHỜ THANH TOÁN"));
        assert!(s2.describe().contains("Kho 'W1'"));
        assert!(s3.describe().contains("T1"));
        assert!(s4.describe().contains("chưa đánh giá"));
        assert!(s5.describe().contains("X1"));
    }

    #[test]
    fn test_23_delivered_cannot_be_cancelled_and_preserves_rating() {
        let delivered = OrderStatus::Delivered {
            recipient: "Lê Minh".into(),
            received_at: "09:15".into(),
            rating: Some(4),
        };
        let result = delivered.apply(OrderCommand::Cancel(CancelReason::CustomerChangedMind));
        match result {
            TransitionResult::Rejected { status, reason } => {
                assert!(reason.contains("kết thúc"));
                assert_eq!(status.delivery_rating(), Some(4));
            }
            TransitionResult::Moved(_) => panic!("đơn đã giao không thể hủy"),
        }
    }

    #[test]
    fn test_24_packing_cancel_and_payment_channel_summaries() {
        let cod = PaymentChannel::Cod {
            max_cash_vnd: 1_500_000,
        };
        let bank = PaymentChannel::BankTransfer("TCB-99".into());
        let wallet_no_promo = PaymentChannel::ewallet("VNPay".into(), None).unwrap();
        assert!(cod.summary().contains("1500000"));
        assert!(bank.summary().contains("TCB-99"));
        assert!(wallet_no_promo.summary().contains("không mã ưu đãi"));

        let packing = OrderStatus::Packing {
            warehouse: "Kho Đà Nẵng".into(),
            tier: ShippingTier::SameDay,
        };
        assert_eq!(packing.shipping_fee_vnd(), Some(80_000));
        let TransitionResult::Moved(cancelled) =
            packing.apply(OrderCommand::Cancel(CancelReason::OutOfStock {
                sku: "LAPTOP-01".into(),
            }))
        else {
            panic!("đang đóng gói phải hủy được khi hết hàng");
        };
        assert!(cancelled.is_terminal());
        assert!(cancelled.describe().contains("LAPTOP-01"));
    }
}
