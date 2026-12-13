#![forbid(unsafe_code)]

//! Chương 21: Siêu lập trình Khai báo (`macro_rules!`) & Bộ khớp Cú pháp.
//!
//! Bộ công cụ thực chiến thuần `std` minh họa sức mạnh sinh mã lúc biên dịch:
//! - Chụp vị trí mã nguồn (`here!`) bằng macro tích hợp `file!`, `line!`, `column!`, `module_path!`.
//! - Khởi tạo bộ sưu tập tối ưu dung lượng (`hash_map!`, `btree_map!`) với lặp `$(...)+` và `$(,)?`.
//! - Kiểm toán biến/biểu thức đánh giá một lần (`audit_var!`, `inspect_var!`) bằng `ident`, `expr`, `stringify!`.
//! - Đo thời gian khối lệnh & theo dõi lời gọi (`measure_block!`, `measure_time!`, `call_traced!`) dùng `block`, `path`.
//! - Định tuyến mẫu & theo dõi tuần tự câu lệnh (`route_match!`, `trace_stmts!`) dùng `pat`, `stmt`.
//! - Sinh mã không boilerplate (`define_bounded_num!`, `define_status_codes!`, `define_config_spec!`) dùng `vis`, `ident`, `ty`, `literal`.

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::time::Instant;

// ============================================================================
// 1. MÔ HÌNH DỮ LIỆU CHẨN ĐOÁN & LỖI BIÊN MIỀN
// ============================================================================

/// Vị trí mã nguồn được chụp ngay tại thời điểm biên dịch ở nơi gọi macro.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceLocation {
    pub file: &'static str,
    pub line: u32,
    pub column: u32,
    pub module_path: &'static str,
}

impl fmt::Display for SourceLocation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}:{}:{} ({})",
            self.file, self.line, self.column, self.module_path
        )
    }
}

/// Bản ghi kiểm toán biến hoặc biểu thức được tạo ra với đánh giá một lần duy nhất.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VarAudit {
    pub label: String,
    pub expr_source: &'static str,
    pub debug_value: String,
    pub location: SourceLocation,
}

impl VarAudit {
    /// Định dạng bản ghi kiểm toán thành một dòng nhật ký chuẩn để lớp vỏ xuất ra.
    pub fn format_line(&self) -> String {
        format!(
            "[KIỂM TOÁN: {}] `{}` = {} (tại {})",
            self.label, self.expr_source, self.debug_value, self.location
        )
    }
}

/// Báo cáo đo thời gian thực thi khối lệnh hoặc lời gọi hàm theo đường dẫn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimingReport<T> {
    pub label: String,
    pub value: T,
    pub elapsed_nanos: u128,
    pub location: SourceLocation,
}

impl<T> TimingReport<T> {
    /// Tạo chuỗi tóm tắt thời gian thực thi tại vị trí gọi macro.
    pub fn summary(&self) -> String {
        format!(
            "[ĐO LƯỜNG] `{}` hoàn thành trong {} ns (tại {})",
            self.label, self.elapsed_nanos, self.location
        )
    }
}

/// Lỗi vượt ngưỡng khi khởi tạo kiểu số bọc có kiểm chứng miền giá trị.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoundError {
    pub type_name: &'static str,
    pub value_str: String,
    pub min_str: &'static str,
    pub max_str: &'static str,
}

impl fmt::Display for BoundError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Giá trị `{}` nằm ngoài miền hợp lệ [{}..={}] của kiểu {}",
            self.value_str, self.min_str, self.max_str, self.type_name
        )
    }
}

impl std::error::Error for BoundError {}

// ============================================================================
// 2. CÁC MACRO TIỆN ÍCH CỐT LÕI: VỊ TRÍ, BỘ SƯU TẬP, KIỂM TOÁN, ĐO LƯỜNG
// ============================================================================

/// Chụp `SourceLocation` ngay tại điểm gọi bằng `file!`, `line!`, `column!`, `module_path!`.
macro_rules! here {
    () => {
        SourceLocation {
            file: file!(),
            line: line!(),
            column: column!(),
            module_path: module_path!(),
        }
    };
}

/// Tạo `HashMap` bằng cú pháp `key => value`, hỗ trợ rỗng, dấu phẩy cuối và cấp phát trước đúng dung lượng.
macro_rules! hash_map {
    () => {
        ::std::collections::HashMap::new()
    };
    ( $( $key:expr => $value:expr ),+ $(,)? ) => {{
        // Dùng `stringify!($key)` để đếm số phần tử lúc biên dịch mà KHÔNG đánh giá hay di chuyển `$key`.
        let cap = [ $( { let _ = stringify!($key); } ),+ ].len();
        let mut map = ::std::collections::HashMap::with_capacity(cap);
        $(
            map.insert($key, $value);
        )+
        map
    }};
}

/// Tạo `BTreeMap` có thứ tự khóa tất định bằng cú pháp `key => value`, hỗ trợ rỗng và dấu phẩy cuối.
macro_rules! btree_map {
    () => {
        ::std::collections::BTreeMap::new()
    };
    ( $( $key:expr => $value:expr ),+ $(,)? ) => {{
        let mut map = ::std::collections::BTreeMap::new();
        $(
            map.insert($key, $value);
        )+
        map
    }};
}

/// Kiểm toán biến (`ident`) hoặc biểu thức (`expr`) thành dữ liệu `VarAudit` thuần túy, chỉ đánh giá một lần.
macro_rules! audit_var {
    ( $var:ident ) => {{
        let value_ref = &$var;
        VarAudit {
            label: ::std::string::String::from("ident"),
            expr_source: stringify!($var),
            debug_value: ::std::format!("{:?}", value_ref),
            location: here!(),
        }
    }};
    ( $label:expr, $expression:expr ) => {{
        let label_owned = ::std::string::String::from($label);
        let value_ref = &($expression);
        VarAudit {
            label: label_owned,
            expr_source: stringify!($expression),
            debug_value: ::std::format!("{:?}", value_ref),
            location: here!(),
        }
    }};
}

/// Soi sáng biến/biểu thức ra stdout thông qua `audit_var!` và trả về `VarAudit`.
macro_rules! inspect_var {
    ( $var:ident ) => {{
        let audit = audit_var!($var);
        println!("{}", audit.format_line());
        audit
    }};
    ( $label:expr, $expression:expr ) => {{
        let audit = audit_var!($label, $expression);
        println!("{}", audit.format_line());
        audit
    }};
}

/// Đo thời gian thực thi của một khối `$body:block` và trả về `TimingReport<T>` chứa kết quả.
macro_rules! measure_block {
    ( $name:expr, $body:block ) => {{
        let label_owned = ::std::string::String::from($name);
        let loc = here!();
        let start = ::std::time::Instant::now();
        let value = $body;
        let elapsed_nanos = start.elapsed().as_nanos();
        TimingReport {
            label: label_owned,
            value,
            elapsed_nanos,
            location: loc,
        }
    }};
}

/// Đo và in thời gian thực thi của khối `$body:block`, trả về trực tiếp giá trị của khối.
macro_rules! measure_time {
    ( $name:expr, $body:block ) => {{
        let report = measure_block!($name, $body);
        println!(">>> {}", report.summary());
        report.value
    }};
}

/// Gọi hàm theo đường dẫn `$func:path` với danh sách đối số sau dấu `=>` và đo thời gian thành `TimingReport`.
macro_rules! call_traced {
    ( $func:path ) => {{
        let loc = here!();
        let start = ::std::time::Instant::now();
        let value = $func();
        let elapsed_nanos = start.elapsed().as_nanos();
        TimingReport {
            label: ::std::string::String::from(stringify!($func)),
            value,
            elapsed_nanos,
            location: loc,
        }
    }};
    ( $func:path => $( $arg:expr ),* $(,)? ) => {{
        let loc = here!();
        let start = ::std::time::Instant::now();
        let value = $func( $( $arg ),* );
        let elapsed_nanos = start.elapsed().as_nanos();
        TimingReport {
            label: ::std::string::String::from(stringify!($func)),
            value,
            elapsed_nanos,
            location: loc,
        }
    }};
}

/// So khớp biểu thức `$target:expr` theo các mẫu `$pattern:pat` (kể cả khoảng giá trị và toán tử `|`).
macro_rules! route_match {
    ( $target:expr => { $( $pattern:pat => $outcome:expr ),+ $(,)? } ) => {
        match $target {
            $( $pattern => $outcome, )+
        }
    };
}

/// Ghi lại mã nguồn từng câu lệnh `$step:stmt` bằng `stringify!` trước khi thực thi tuần tự.
macro_rules! trace_stmts {
    ( $log:expr => $( $step:stmt );+ $(;)? ) => {{
        let mut recorded: ::std::vec::Vec<&'static str> = ::std::vec::Vec::new();
        $(
            recorded.push(stringify!($step));
            $step
        )+
        $log.extend(recorded);
    }};
}

// ============================================================================
// 3. CÁC MACRO SINH MÃ MIỀN NGHIỆP VỤ (ZERO-BOILERPLATE CODE GENERATORS)
// ============================================================================

/// Sinh kiểu số bọc `#[repr(transparent)]` kiểm chứng biên `[min, max]` dùng `vis`, `ident`, `ty`, `literal`.
macro_rules! define_bounded_num {
    ( $vis:vis struct $name:ident ( $inner:ty ) in [$min:literal, $max:literal] ) => {
        #[repr(transparent)]
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        $vis struct $name($inner);

        impl $name {
            pub const MIN: $inner = $min;
            pub const MAX: $inner = $max;

            /// Khởi tạo giá trị sau khi kiểm chứng nằm trong `[MIN..=MAX]`.
            pub fn new(value: $inner) -> ::std::result::Result<Self, BoundError> {
                if !(Self::MIN..=Self::MAX).contains(&value) {
                    return ::std::result::Result::Err(BoundError {
                        type_name: stringify!($name),
                        value_str: ::std::format!("{value}"),
                        min_str: stringify!($min),
                        max_str: stringify!($max),
                    });
                }
                ::std::result::Result::Ok(Self(value))
            }

            /// Đọc giá trị nguyên thủy bên trong (bất biến, chi phí 0).
            pub const fn get(self) -> $inner {
                self.0
            }
        }

        impl ::std::fmt::Display for $name {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                ::std::fmt::Display::fmt(&self.0, f)
            }
        }

        impl ::std::convert::TryFrom<$inner> for $name {
            type Error = BoundError;

            fn try_from(value: $inner) -> ::std::result::Result<Self, Self::Error> {
                Self::new(value)
            }
        }
    };
}

/// Sinh `enum` mã trạng thái + bảng tra cứu `code`, `reason`, `from_code`, `is_error`, `ALL`, `Display`.
macro_rules! define_status_codes {
    (
        $vis:vis enum $enum_name:ident {
            $( $code:literal => $variant:ident ( $desc:literal ) ),+ $(,)?
        }
    ) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        $vis enum $enum_name {
            $( $variant ),+
        }

        impl $enum_name {
            pub const ALL: &'static [Self] = &[ $( Self::$variant ),+ ];

            /// Trả về mã số nguyên của trạng thái.
            pub const fn code(self) -> u16 {
                match self {
                    $( Self::$variant => $code, )+
                }
            }

            /// Trả về mô tả chuẩn hóa của trạng thái.
            pub const fn reason(self) -> &'static str {
                match self {
                    $( Self::$variant => $desc, )+
                }
            }

            /// Ánh xạ ngược từ mã số sang biến thể `enum`.
            pub const fn from_code(code: u16) -> ::std::option::Option<Self> {
                match code {
                    $( $code => ::std::option::Option::Some(Self::$variant), )+
                    _ => ::std::option::Option::None,
                }
            }

            /// Kiểm tra mã trạng thái có thuộc nhóm lỗi (`>= 400`) hay không.
            pub const fn is_error(self) -> bool {
                self.code() >= 400
            }
        }

        impl ::std::fmt::Display for $enum_name {
            fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
                write!(f, "{} {}", self.code(), self.reason())
            }
        }
    };
}

/// Sinh cấu trúc cấu hình kèm `Default`, `FIELD_COUNT` và hàm `describe()` sử dụng `stringify!`.
macro_rules! define_config_spec {
    (
        $vis:vis struct $struct_name:ident {
            $( $field:ident : $ty:ty = $default:expr ),+ $(,)?
        }
    ) => {
        #[derive(Debug, Clone, PartialEq, Eq)]
        $vis struct $struct_name {
            $( pub $field: $ty, )+
        }

        impl $struct_name {
            pub const FIELD_COUNT: usize = [ $( { let _ = stringify!($field); } ),+ ].len();

            /// Liệt kê tên trường và biểu diễn giá trị hiện tại thành danh sách cặp.
            pub fn describe(&self) -> ::std::vec::Vec<(&'static str, ::std::string::String)> {
                vec![
                    $(
                        (stringify!($field), ::std::format!("{:?}", self.$field)),
                    )+
                ]
            }
        }

        impl ::std::default::Default for $struct_name {
            fn default() -> Self {
                Self {
                    $( $field: $default, )+
                }
            }
        }
    };
}

// ============================================================================
// 4. KHỞI TẠO CÁC KIỂU MIỀN & MÔ-ĐUN HỖ TRỢ TỪ MACRO KHAI BÁO
// ============================================================================

define_bounded_num! {
    pub struct ServicePort(u16) in [1024, 65535]
}

define_bounded_num! {
    pub struct WorkerCount(usize) in [1, 256]
}

define_bounded_num! {
    pub struct RetryBudget(u8) in [0, 10]
}

define_status_codes! {
    pub enum ServiceStatus {
        200 => Ok("OK"),
        201 => Created("Created"),
        400 => BadRequest("Bad Request"),
        404 => NotFound("Not Found"),
        429 => TooManyRequests("Too Many Requests"),
        503 => ServiceUnavailable("Service Unavailable"),
    }
}

define_config_spec! {
    pub struct GatewaySpec {
        port: ServicePort = ServicePort::new(8080).expect("8080 nằm trong [1024, 65535]"),
        workers: WorkerCount = WorkerCount::new(4).expect("4 nằm trong [1, 256]"),
        retries: RetryBudget = RetryBudget::new(3).expect("3 nằm trong [0, 10]"),
        service_tag: &'static str = "edge-gateway",
    }
}

pub mod helpers {
    /// Tính độ trễ backoff lũy thừa có trần cứng (tất định, không phụ thuộc I/O).
    pub fn compute_backoff_ms(attempt: u32, base_ms: u64, cap_ms: u64) -> u64 {
        let factor = 1u64.checked_shl(attempt.min(16)).unwrap_or(u64::MAX);
        base_ms.saturating_mul(factor).min(cap_ms)
    }

    /// Tổng dãy số nguyên `1..=n` theo công thức đóng hoặc lặp có kiểm soát.
    pub fn sum_series(n: u64) -> u64 {
        (1..=n).sum()
    }
}

// ============================================================================
// 5. CHƯƠNG TRÌNH THỰC THI CHÍNH (TẤT ĐỊNH, NGOẠI TUYẾN)
// ============================================================================

fn main() {
    println!("============================================================");
    println!("     CHƯƠNG 21: BỘ CÔNG CỤ SIÊU LẬP TRÌNH MACRO_RULES!      ");
    println!("============================================================");

    // 1. Tạo HashMap và BTreeMap với dấu phẩy cuối và cấp phát trước dung lượng
    let server_config: HashMap<&str, &str> = hash_map! {
        "port" => "8080",
        "environment" => "production",
        "protocol" => "http2",
    };
    let ordered_routes: BTreeMap<&str, u16> = btree_map! {
        "/health" => 200,
        "/orders" => 201,
        "/unknown" => 404,
    };
    println!(
        "\n1. Cấu hình {} khóa, tuyến BTreeMap {} mục (tuyến đầu: {:?}).",
        server_config.len(),
        ordered_routes.len(),
        ordered_routes.first_key_value()
    );

    // Kiểm tra nhánh rỗng của cả hai macro bản đồ
    let empty_hm: HashMap<&str, i32> = hash_map!();
    let empty_bm: BTreeMap<&str, i32> = btree_map!();
    assert!(empty_hm.is_empty() && empty_bm.is_empty());

    // 2. Kiểm toán biến và biểu thức (không move giá trị gốc)
    println!("\n2. Soi sáng biến và biểu thức qua stringify! + here!:");
    let service_name = String::from("auth-proxy");
    let _audit_ident = inspect_var!(service_name);
    let _audit_expr = inspect_var!("độ dài tên", service_name.len());

    // 3. Đo khối lệnh và gọi hàm theo đường dẫn `$func:path`
    println!("\n3. Đo lường khối lệnh và lời gọi hàm qua $block / $path:");
    let series_sum = measure_time!("Tổng 1..=10_000", { helpers::sum_series(10_000) });
    assert_eq!(series_sum, 50_005_000);

    let backoff_trace = call_traced!(helpers::compute_backoff_ms => 3, 50, 1_000);
    println!(
        "   -> {} => giá trị = {} ms",
        backoff_trace.summary(),
        backoff_trace.value
    );

    // 4. Các kiểu sinh tự động từ define_bounded_num!, define_status_codes!, define_config_spec!
    println!("\n4. Kiểu miền sinh bởi macro_rules! (không lặp mã nguồn):");
    let spec = GatewaySpec::default();
    println!(
        "   -> GatewaySpec ({} trường): port={}, workers={}, retries={}",
        GatewaySpec::FIELD_COUNT,
        spec.port.get(),
        spec.workers,
        spec.retries.get()
    );
    for (field, rendered) in spec.describe() {
        println!("      - {field}: {rendered}");
    }

    if let Err(err) = ServicePort::try_from(80) {
        println!("   -> Bắt lỗi biên cổng dịch vụ: {err}");
    }

    // 5. Định tuyến trạng thái bằng `$pat:pat` và ghi vết câu lệnh bằng `$stmt:stmt`
    let status = ServiceStatus::from_code(429).expect("429 phải tồn tại");
    let category = route_match!(status.code() => {
        200..=299 => "Thành công",
        400..=499 => "Lỗi phía khách",
        500..=599 => "Lỗi máy chủ",
        _ => "Khác",
    });
    println!(
        "   -> Trạng thái `{status}` thuộc nhóm `{category}` (is_error={})",
        status.is_error()
    );
    assert_eq!(ServiceStatus::ALL.len(), 6);

    let mut stmt_log: Vec<&'static str> = Vec::new();
    let mut final_budget = 10u64;
    trace_stmts!(stmt_log =>
        let base = 100u64;
        let bonus = base / 4;
        final_budget += base + bonus;
    );
    println!(
        "   -> Đã chạy {} câu lệnh có truy vết: {:?} => kết quả {}",
        stmt_log.len(),
        stmt_log,
        final_budget
    );

    // Dùng Instant trực tiếp ở mức tối thiểu nếu cần minh họa đo nhanh (đã dùng trong macro)
    let _probe = Instant::now();
    println!("\nHoàn tất kiểm chứng bộ công cụ siêu lập trình Chương 21!");
}

// ============================================================================
// 6. BỘ KIỂM THỬ ĐƠN VỊ (>= 20 UNIT TESTS)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{align_of, size_of};

    #[test]
    fn test_01_here_captures_compile_time_location() {
        let loc = here!();
        assert!(!loc.file.is_empty());
        assert!(loc.line > 0);
        assert!(loc.column > 0);
        assert!(loc.module_path.contains("tests"));
        assert!(loc.to_string().contains(&loc.line.to_string()));
    }

    #[test]
    fn test_02_hash_map_empty_and_type_inference() {
        let m: HashMap<&str, i32> = hash_map!();
        assert!(m.is_empty());
        let m2: HashMap<u32, &str> = hash_map! {};
        assert!(m2.is_empty());
    }

    #[test]
    fn test_03_hash_map_entries_and_trailing_comma() {
        let m = hash_map! {
            "host" => "127.0.0.1",
            "port" => "9000",
            "tls" => "enabled",
        };
        assert_eq!(m.len(), 3);
        assert_eq!(m.get("port"), Some(&"9000"));
        assert_eq!(m.get("tls"), Some(&"enabled"));
    }

    #[test]
    fn test_04_hash_map_evaluates_keys_and_values_once() {
        let mut key_calls = 0usize;
        let mut val_calls = 0usize;
        let mut next_key = || {
            key_calls += 1;
            key_calls
        };
        let mut next_val = || {
            val_calls += 1;
            val_calls * 10
        };
        let m = hash_map! {
            next_key() => next_val(),
            next_key() => next_val(),
        };
        assert_eq!(key_calls, 2);
        assert_eq!(val_calls, 2);
        assert_eq!(m.get(&1), Some(&10));
        assert_eq!(m.get(&2), Some(&20));
    }

    #[test]
    fn test_05_btree_map_preserves_sorted_order() {
        let m = btree_map! {
            30 => "thirty",
            10 => "ten",
            20 => "twenty",
        };
        let keys: Vec<i32> = m.keys().copied().collect();
        assert_eq!(keys, vec![10, 20, 30]);
        let empty: BTreeMap<i32, i32> = btree_map!();
        assert!(empty.is_empty());
    }

    #[test]
    fn test_06_audit_var_ident_does_not_move_owned_value() {
        let owned = String::from("giá trị sở hữu");
        let audit = audit_var!(owned);
        assert_eq!(audit.label, "ident");
        assert_eq!(audit.expr_source, "owned");
        assert_eq!(audit.debug_value, "\"giá trị sở hữu\"");
        assert!(audit.format_line().contains("owned"));
        // `owned` vẫn dùng được sau khi audit!
        assert_eq!(owned.len(), "giá trị sở hữu".len());
    }

    #[test]
    fn test_07_audit_var_expr_evaluates_side_effect_once() {
        let mut hits = 0usize;
        let mut tick = || {
            hits += 1;
            hits * 7
        };
        let audit = audit_var!("đo một lần", tick() + 1);
        assert_eq!(hits, 1);
        assert_eq!(audit.label, "đo một lần");
        assert_eq!(audit.expr_source, "tick() + 1");
        assert_eq!(audit.debug_value, "8");
    }

    #[test]
    fn test_08_inspect_var_returns_complete_audit_record() {
        let items = vec![10, 20, 30];
        let a1 = inspect_var!(items);
        let a2 = inspect_var!("tổng độ dài", items.len() * 2);
        assert_eq!(a1.expr_source, "items");
        assert_eq!(a2.debug_value, "6");
        assert_eq!(items.len(), 3);
    }

    #[test]
    fn test_09_measure_block_preserves_non_copy_return_and_timing() {
        let report = measure_block!("nối chuỗi", {
            let mut buf = String::from("rust-");
            buf.push_str("2024");
            buf
        });
        assert_eq!(report.label, "nối chuỗi");
        assert_eq!(report.value, "rust-2024");
        assert!(report.location.line > 0);
        assert!(report.summary().contains("nối chuỗi"));
    }

    #[test]
    fn test_10_measure_time_executes_block_once_and_returns_value() {
        let mut runs = 0;
        let val = measure_time!("đếm một lượt", {
            runs += 1;
            40 + 2
        });
        assert_eq!(runs, 1);
        assert_eq!(val, 42);
    }

    #[test]
    fn test_11_call_traced_invokes_path_with_and_without_args() {
        let r1 = call_traced!(helpers::compute_backoff_ms => 2, 100, 500);
        assert_eq!(r1.label, "helpers::compute_backoff_ms");
        assert_eq!(r1.value, 400);

        let r2 = call_traced!(std::cmp::max => 15, 99);
        assert_eq!(r2.label, "std::cmp::max");
        assert_eq!(r2.value, 99);

        let r3 = call_traced!(String::new);
        assert_eq!(r3.value, "");
    }

    #[test]
    fn test_12_bounded_num_accepts_exact_boundaries() {
        assert_eq!(ServicePort::new(1024).unwrap().get(), 1024);
        assert_eq!(ServicePort::new(65535).unwrap().get(), 65535);
        assert_eq!(WorkerCount::new(1).unwrap().get(), 1);
        assert_eq!(WorkerCount::new(256).unwrap().get(), 256);
        assert_eq!(RetryBudget::new(0).unwrap().get(), 0);
        assert_eq!(RetryBudget::new(10).unwrap().get(), 10);
    }

    #[test]
    fn test_13_bounded_num_rejects_out_of_range_with_rich_error() {
        let low_err = ServicePort::new(1023).unwrap_err();
        assert_eq!(low_err.type_name, "ServicePort");
        assert_eq!(low_err.value_str, "1023");
        assert_eq!(low_err.min_str, "1024");
        assert_eq!(low_err.max_str, "65535");
        assert!(low_err.to_string().contains("[1024..=65535]"));

        assert!(WorkerCount::new(0).is_err());
        assert!(WorkerCount::new(257).is_err());
        assert!(RetryBudget::try_from(11).is_err());
    }

    #[test]
    fn test_14_bounded_num_transparent_abi_invariants() {
        assert_eq!(size_of::<ServicePort>(), size_of::<u16>());
        assert_eq!(align_of::<ServicePort>(), align_of::<u16>());
        assert_eq!(size_of::<WorkerCount>(), size_of::<usize>());
        assert_eq!(size_of::<RetryBudget>(), size_of::<u8>());
    }

    #[test]
    fn test_15_status_codes_roundtrip_and_display() {
        for &status in ServiceStatus::ALL {
            let code = status.code();
            assert_eq!(ServiceStatus::from_code(code), Some(status));
            assert!(status.to_string().contains(&code.to_string()));
            assert!(status.to_string().contains(status.reason()));
        }
        assert_eq!(ServiceStatus::from_code(999), None);
        assert!(!ServiceStatus::Ok.is_error());
        assert!(!ServiceStatus::Created.is_error());
        assert!(ServiceStatus::BadRequest.is_error());
        assert!(ServiceStatus::ServiceUnavailable.is_error());
    }

    #[test]
    fn test_16_config_spec_default_field_count_and_describe() {
        let spec = GatewaySpec::default();
        assert_eq!(GatewaySpec::FIELD_COUNT, 4);
        assert_eq!(spec.port.get(), 8080);
        assert_eq!(spec.workers.get(), 4);
        assert_eq!(spec.retries.get(), 3);
        assert_eq!(spec.service_tag, "edge-gateway");

        let desc = spec.describe();
        assert_eq!(desc.len(), 4);
        assert_eq!(desc[0].0, "port");
        assert_eq!(desc[1].0, "workers");
        assert_eq!(desc[2].0, "retries");
        assert_eq!(desc[3].0, "service_tag");
        assert!(desc[3].1.contains("edge-gateway"));
    }

    #[test]
    fn test_17_route_match_supports_ranges_ors_and_fallback() {
        let classify = |code: u16| -> &'static str {
            route_match!(code => {
                200 | 201 => "success",
                400..=499 => "client_err",
                500..=599 => "server_err",
                _ => "unknown",
            })
        };
        assert_eq!(classify(200), "success");
        assert_eq!(classify(201), "success");
        assert_eq!(classify(404), "client_err");
        assert_eq!(classify(503), "server_err");
        assert_eq!(classify(302), "unknown");
    }

    #[test]
    fn test_18_trace_stmts_executes_sequentially_and_records_source() {
        let mut log: Vec<&'static str> = Vec::new();
        let mut acc = 10;
        trace_stmts!(log =>
            let step1 = acc * 2;
            let step2 = step1 + 5;
            acc = step2;
        );
        assert_eq!(acc, 25);
        assert_eq!(log.len(), 3);
        assert_eq!(log[0], "let step1 = acc * 2");
        assert_eq!(log[1], "let step2 = step1 + 5");
        assert_eq!(log[2], "acc = step2");
    }

    #[test]
    fn test_19_macro_hygiene_protects_caller_locals() {
        // Đặt tên biến ở phía người gọi trùng hệt biến nội bộ trong các macro!
        let cap = 999usize;
        let map = "ngoài macro";
        let value_ref = "không bị đụng";
        let recorded = 42u8;
        let start = "thời điểm gốc";

        let built = hash_map! { "k" => 1 };
        let audit = audit_var!(cap);
        let sum = measure_time!("tính", { 3 + 4 });
        let mut log = Vec::new();
        trace_stmts!(log => let _x = 1;);

        assert_eq!(built.get("k"), Some(&1));
        assert_eq!(audit.debug_value, "999");
        assert_eq!(sum, 7);
        assert_eq!(cap, 999);
        assert_eq!(map, "ngoài macro");
        assert_eq!(value_ref, "không bị đụng");
        assert_eq!(recorded, 42);
        assert_eq!(start, "thời điểm gốc");
    }

    #[test]
    fn test_20_backoff_helper_is_deterministic_and_bounded() {
        assert_eq!(helpers::compute_backoff_ms(0, 50, 1_000), 50);
        assert_eq!(helpers::compute_backoff_ms(3, 50, 1_000), 400);
        assert_eq!(helpers::compute_backoff_ms(10, 50, 1_000), 1_000);
        assert_eq!(helpers::compute_backoff_ms(100, 50, 1_000), 1_000);
    }

    #[test]
    fn test_21_route_match_evaluates_target_expression_once() {
        let mut eval_count = 0usize;
        let mut next_code = || {
            eval_count += 1;
            404u16
        };
        let res = route_match!(next_code() => {
            200 => "ok",
            404 => "missing",
            _ => "other",
        });
        assert_eq!(eval_count, 1);
        assert_eq!(res, "missing");
    }

    #[test]
    fn test_22_trace_stmts_evaluates_log_target_once() {
        fn select_log<'a>(
            hits: &mut usize,
            buf: &'a mut Vec<&'static str>,
        ) -> &'a mut Vec<&'static str> {
            *hits += 1;
            buf
        }
        let mut log_target_hits = 0usize;
        let mut buf: Vec<&'static str> = Vec::new();
        trace_stmts!(select_log(&mut log_target_hits, &mut buf) =>
            let a = 1;
            let b = a + 2;
            let _ = b;
        );
        assert_eq!(log_target_hits, 1);
        assert_eq!(buf.len(), 3);
    }

    #[test]
    fn test_23_bounded_num_supports_ordering_and_map_keys() {
        let p1 = ServicePort::new(8080).unwrap();
        let p2 = ServicePort::new(9090).unwrap();
        assert!(p1 < p2);

        let port_roles = hash_map! {
            p1 => "http",
            p2 => "metrics",
        };
        assert_eq!(
            port_roles.get(&ServicePort::new(8080).unwrap()),
            Some(&"http")
        );
    }

    #[test]
    fn test_24_here_tracks_distinct_source_lines() {
        let first = here!();
        let second = here!();
        assert_eq!(first.file, second.file);
        assert!(second.line > first.line);
    }
}
