#![forbid(unsafe_code)]

//! Chương 22: Tính vệ sinh trong Macro, Mẫu lặp lại & Các trường hợp biên.
//!
//! Hệ thống minh họa thực chiến thuần `std` (Rust 2024):
//! - `hygiene`: Cách ly `SyntaxContext`, sửa lỗi đánh giá kép của macro C, bất đối xứng
//!   giữa biến cục bộ và `$name:ident`, và giải quyết đường dẫn đa crate bằng `$crate::`.
//! - `repetitions`: Đại số lặp `*`, `+`, `?`, ma trận phẳng liền kề `Matrix<T>`, bảng định tuyến
//!   đồng bộ khóa-khớp `route_table!`, và đếm biểu thức không đánh giá lúc chạy (`count_exprs!`).
//! - `muncher`: Bộ nhai thẻ bài (TT Muncher), quy tắc nội bộ `@munch`/`@finish` với tích lũy
//!   đẩy xuống (`pipeline_ir!`), bộ đếm chia lô 8 thẻ tránh ngưỡng đệ quy, và bẫy gói AST `NtExpr`.

// ============================================================================
// PHẦN 1: TÍNH VỆ SINH NGỮ CẢNH, ĐƯỜNG DẪN `$crate::` & ĐÁNH GIÁ MỘT LẦN
// ============================================================================

pub mod hygiene {
    /// Một bản ghi đo lường tất định được thu thập qua macro có vệ sinh.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct AuditRecord {
        pub seq: u64,
        pub label: &'static str,
        pub value: i64,
    }

    /// Bộ thu thập telemetry ngoại tuyến tất định dùng để kiểm chứng macro `$crate::`.
    #[derive(Debug, Default, Clone, PartialEq, Eq)]
    pub struct MetricSink {
        next_seq: u64,
        records: Vec<AuditRecord>,
    }

    impl MetricSink {
        /// Tạo bộ thu thập rỗng mới.
        pub fn new() -> Self {
            Self::default()
        }

        /// Danh sách bản ghi đã thu thập theo thứ tự thời gian.
        pub fn records(&self) -> &[AuditRecord] {
            &self.records
        }

        /// Số lượng bản ghi đã ghi nhận.
        pub fn len(&self) -> usize {
            self.records.len()
        }

        /// Kiểm tra bộ thu thập có rỗng hay không.
        pub fn is_empty(&self) -> bool {
            self.records.is_empty()
        }
    }

    /// Hàm trợ giúp nội bộ được gọi qua `$crate::hygiene::record_probe` từ macro xuất bản.
    pub fn record_probe(sink: &mut MetricSink, label: &'static str, value: i64) -> i64 {
        sink.next_seq += 1;
        sink.records.push(AuditRecord {
            seq: sink.next_seq,
            label,
            value,
        });
        value
    }
}

/// Macro cơ bản chứng minh tính vệ sinh của biến cục bộ `temp_value`.
///
/// Biến `temp_value` bên trong macro mang `SyntaxContext` của nơi định nghĩa,
/// hoàn toàn tách biệt với biến `temp_value` tại nơi gọi.
#[macro_export]
macro_rules! internal_calc {
    ($input:expr $(,)?) => {{
        let temp_value = $input * 2;
        temp_value + 5
    }};
}

/// Đánh giá `$expr_val` ĐÚNG MỘT LẦN và ghi nhận vào `MetricSink` qua đường dẫn `$crate::`.
///
/// Nhờ `$crate::hygiene::record_probe`, macro vẫn chạy chính xác ngay cả khi mô-đun
/// người gọi không `use` hàm `record_probe` hoặc tự định nghĩa một `record_probe` khác tên.
#[macro_export]
macro_rules! audited_eval {
    ($sink:expr, $label:expr, $expr_val:expr $(,)?) => {{
        let sink_ref: &mut $crate::hygiene::MetricSink = $sink;
        let evaluated: i64 = $expr_val;
        $crate::hygiene::record_probe(sink_ref, $label, evaluated)
    }};
}

/// Tìm giá trị lớn hơn của hai biểu thức mà mỗi biểu thức chỉ được tính ĐÚNG MỘT LẦN.
///
/// Khắc phục hai lỗi kinh điển của `#define MAX(a, b)` trong C/C++:
/// 1. Đánh giá lặp biểu thức có tác dụng phụ (`i++`, `pop()`).
/// 2. Đụng độ biến tạm `lhs`/`rhs` tại nơi gọi.
#[macro_export]
macro_rules! safe_max {
    ($lhs:expr, $rhs:expr $(,)?) => {{
        let lhs = $lhs;
        let rhs = $rhs;
        if lhs >= rhs { lhs } else { rhs }
    }};
}

/// Minh họa tính bất đối xứng của vệ sinh trong `macro_rules!`:
/// tên kiểu `$name:ident` thoát ra phạm vi người gọi để sử dụng công khai,
/// trong khi biến cục bộ `next_val` và `next_count` bên trong phương thức vẫn được cách ly.
#[macro_export]
macro_rules! define_typed_counter {
    ($vis:vis $name:ident) => {
        #[derive(Debug, Clone, PartialEq, Eq)]
        $vis struct $name {
            value: i64,
            updates: u64,
        }

        impl $name {
            /// Khởi tạo bộ đếm với giá trị ban đầu.
            pub fn new(initial: i64) -> Self {
                Self {
                    value: initial,
                    updates: 0,
                }
            }

            /// Cộng thêm lượng `delta` và tăng bộ đếm số lần cập nhật.
            pub fn bump(&mut self, delta: i64) -> i64 {
                let next_val = self.value + delta;
                let next_count = self.updates + 1;
                self.value = next_val;
                self.updates = next_count;
                self.value
            }

            /// Đọc giá trị hiện tại.
            pub fn value(&self) -> i64 {
                self.value
            }

            /// Đọc số lần đã cập nhật.
            pub fn updates(&self) -> u64 {
                self.updates
            }
        }
    };
}

/// Cho phép macro sửa đổi biến cục bộ của người gọi CHỈ KHI biến đó được truyền
/// tường minh qua mảnh `$var:ident` (không bao giờ bắt giữ ngầm kiểu anaphoric).
#[macro_export]
macro_rules! bump_ident {
    ($var:ident, $delta:expr $(,)?) => {{
        let step = $delta;
        $var += step;
        $var
    }};
}

// ============================================================================
// PHẦN 2: MẪU LẶP LẠI (`*`, `+`, `?`), MA TRẬN PHẲNG, ROUTE TABLE & ĐẾM BIỂU THỨC
// ============================================================================

pub mod repetitions {
    use std::fmt;

    /// Lỗi cấu trúc khi khởi tạo hoặc truy xuất ma trận chữ nhật `Matrix<T>`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum MatrixError {
        EmptyMatrix,
        EmptyRow {
            row: usize,
        },
        RaggedRow {
            row: usize,
            expected_cols: usize,
            actual_cols: usize,
        },
        OutOfBounds {
            row: usize,
            col: usize,
            rows: usize,
            cols: usize,
        },
    }

    impl fmt::Display for MatrixError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::EmptyMatrix => write!(f, "ma trận không được rỗng"),
                Self::EmptyRow { row } => write!(f, "hàng {row} không được rỗng"),
                Self::RaggedRow {
                    row,
                    expected_cols,
                    actual_cols,
                } => write!(
                    f,
                    "hàng {row} có {actual_cols} cột, kỳ vọng {expected_cols} cột"
                ),
                Self::OutOfBounds {
                    row,
                    col,
                    rows,
                    cols,
                } => write!(
                    f,
                    "chỉ số ({row}, {col}) vượt biên ma trận kích thước {rows}x{cols}"
                ),
            }
        }
    }

    impl std::error::Error for MatrixError {}

    /// Ma trận 2D lưu trữ liền kề trên một vùng nhớ Heap phẳng (row-major).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Matrix<T> {
        rows: usize,
        cols: usize,
        data: Vec<T>,
    }

    impl<T> Matrix<T> {
        /// Dựng ma trận từ các hàng rời rạc và kiểm chứng bất biến hình chữ nhật.
        pub fn from_rows(rows_vec: Vec<Vec<T>>) -> Result<Self, MatrixError> {
            if rows_vec.is_empty() {
                return Err(MatrixError::EmptyMatrix);
            }
            let expected_cols = rows_vec[0].len();
            if expected_cols == 0 {
                return Err(MatrixError::EmptyRow { row: 0 });
            }
            for (idx, row) in rows_vec.iter().enumerate() {
                if row.is_empty() {
                    return Err(MatrixError::EmptyRow { row: idx });
                }
                if row.len() != expected_cols {
                    return Err(MatrixError::RaggedRow {
                        row: idx,
                        expected_cols,
                        actual_cols: row.len(),
                    });
                }
            }
            let rows = rows_vec.len();
            let mut data = Vec::with_capacity(rows * expected_cols);
            for row in rows_vec {
                data.extend(row);
            }
            Ok(Self {
                rows,
                cols: expected_cols,
                data,
            })
        }

        /// Số hàng của ma trận.
        pub fn rows(&self) -> usize {
            self.rows
        }

        /// Số cột của ma trận.
        pub fn cols(&self) -> usize {
            self.cols
        }

        /// Truy cập lát cắt phẳng lưu trữ toàn bộ phần tử theo hàng.
        pub fn as_slice(&self) -> &[T] {
            &self.data
        }

        /// Truy xuất phần tử tại `(row, col)` trả về `Option`.
        pub fn get(&self, row: usize, col: usize) -> Option<&T> {
            if row < self.rows && col < self.cols {
                self.data.get(row * self.cols + col)
            } else {
                None
            }
        }

        /// Truy xuất phần tử tại `(row, col)` trả về lỗi tường minh nếu vượt biên.
        pub fn try_get(&self, row: usize, col: usize) -> Result<&T, MatrixError> {
            self.get(row, col).ok_or(MatrixError::OutOfBounds {
                row,
                col,
                rows: self.rows,
                cols: self.cols,
            })
        }

        /// Trả về lát cắt của hàng thứ `row`.
        pub fn row(&self, row: usize) -> Option<&[T]> {
            if row < self.rows {
                let start = row * self.cols;
                Some(&self.data[start..start + self.cols])
            } else {
                None
            }
        }

        /// Chuyển vị ma trận `R x C` thành `C x R`.
        pub fn transpose(&self) -> Matrix<T>
        where
            T: Clone,
        {
            let mut out = Vec::with_capacity(self.rows * self.cols);
            for c in 0..self.cols {
                for r in 0..self.rows {
                    out.push(self.data[r * self.cols + c].clone());
                }
            }
            Matrix {
                rows: self.cols,
                cols: self.rows,
                data: out,
            }
        }

        /// Ánh xạ từng phần tử tạo ma trận mới giữ nguyên kích thước.
        pub fn map<U, F>(&self, mut f: F) -> Matrix<U>
        where
            F: FnMut(&T) -> U,
        {
            let data = self.data.iter().map(&mut f).collect();
            Matrix {
                rows: self.rows,
                cols: self.cols,
                data,
            }
        }
    }

    /// Phương thức HTTP hỗ trợ trong DSL bảng định tuyến.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum HttpMethod {
        Get,
        Post,
        Put,
        Delete,
    }

    /// Một mục định tuyến trong bảng chính sách HTTP.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct RouteEntry {
        pub method: HttpMethod,
        pub path: &'static str,
        pub rate_limit: u32,
        pub requires_auth: bool,
    }

    /// Bảng định tuyến bất biến tra cứu tất định theo cặp `(HttpMethod, path)`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct RouteTable {
        entries: Vec<RouteEntry>,
    }

    impl RouteTable {
        /// Tạo bảng định tuyến từ danh sách mục đã kiểm chứng.
        pub fn new(entries: Vec<RouteEntry>) -> Self {
            Self { entries }
        }

        /// Trả về toàn bộ các mục định tuyến.
        pub fn entries(&self) -> &[RouteEntry] {
            &self.entries
        }

        /// Tra cứu mục định tuyến khớp phương thức và đường dẫn.
        pub fn lookup(&self, method: HttpMethod, path: &str) -> Option<&RouteEntry> {
            self.entries
                .iter()
                .find(|entry| entry.method == method && entry.path == path)
        }
    }
}

/// Đếm số lượng biểu thức ở thời điểm biên dịch mà KHÔNG thực thi chúng lúc chạy.
///
/// Bọc `$e` trong một closure không bao giờ được gọi: trình biên dịch vẫn kiểm tra
/// kiểu và tính hợp lệ của biểu thức, nhưng tác dụng phụ không hề xảy ra lúc chạy.
#[macro_export]
macro_rules! count_exprs {
    ($( $e:expr ),* $(,)?) => {
        <[usize]>::len(&[ $( { let _ = || { let _ = $e; }; 1usize } ),* ])
    };
}

/// Đếm số lượng Token Tree (`tt`) thuần túy dùng được ngay trong ngữ cảnh `const`.
///
/// Lưu ý: mỗi nhóm ngoặc `(...)`, `[...]`, `{...}` được tính là ĐÚNG MỘT thẻ `tt`.
#[macro_export]
macro_rules! count_tts {
    () => { 0usize };
    (@one $t:tt) => { 1usize };
    ($( $t:tt )+) => {
        <[usize]>::len(&[ $( $crate::count_tts!(@one $t) ),+ ])
    };
}

/// Tạo `Vec<Vec<_>>` với mẫu lặp lồng nhau hai cấp và hỗ trợ dấu phẩy cuối ở cả hai cấp.
#[macro_export]
macro_rules! matrix {
    (
        $(
            [ $( $item:expr ),* $(,)? ]
        ),*
        $(,)?
    ) => {
        ::std::vec![
            $(
                ::std::vec![ $( $item ),* ],
            )*
        ]
    };
}

/// Khởi tạo `Result<Matrix<T>, MatrixError>` lưu trữ phẳng liền kề và kiểm chứng chữ nhật.
#[macro_export]
macro_rules! dense_matrix {
    (
        $(
            [ $( $item:expr ),* $(,)? ]
        ),*
        $(,)?
    ) => {
        $crate::repetitions::Matrix::from_rows(::std::vec![
            $(
                ::std::vec![ $( $item ),* ],
            )*
        ])
    };
}

/// Khởi tạo `Vec` bắt buộc có ít nhất một phần tử (toán tử `+`) và cấp phát trước đúng dung lượng.
#[macro_export]
macro_rules! non_empty_vec {
    ( $( $item:expr ),+ $(,)? ) => {{
        let cap = $crate::count_exprs!( $( $item ),+ );
        let mut out = ::std::vec::Vec::with_capacity(cap);
        $(
            out.push($item);
        )+
        out
    }};
}

/// Ghép song song (zip-lockstep) hai dãy biểu thức có cùng độ dài thành `Vec<(K, V)>`.
///
/// Nếu số lượng phần tử hai vế khác nhau, `rustc` chặn ngay lúc biên dịch với lỗi
/// `meta-variable repeats N times, but ... repeats M times`.
#[macro_export]
macro_rules! zip_pairs {
    ( [ $( $k:expr ),* $(,)? ] => [ $( $v:expr ),* $(,)? ] ) => {
        ::std::vec![ $( ($k, $v) ),* ]
    };
}

/// DSL khai báo bảng định tuyến HTTP hỗ trợ trường tùy chọn `, auth: bool` qua `$( ... )?`.
#[macro_export]
macro_rules! route_table {
    (@method GET) => { $crate::repetitions::HttpMethod::Get };
    (@method POST) => { $crate::repetitions::HttpMethod::Post };
    (@method PUT) => { $crate::repetitions::HttpMethod::Put };
    (@method DELETE) => { $crate::repetitions::HttpMethod::Delete };
    (
        $(
            $method:ident $path:literal => limit: $limit:expr $( , auth: $auth:expr )? ;
        )*
    ) => {{
        let entries = ::std::vec![
            $(
                $crate::repetitions::RouteEntry {
                    method: $crate::route_table!(@method $method),
                    path: $path,
                    rate_limit: $limit,
                    requires_auth: {
                        let opts: &[bool] = &[ $( $auth, )? ];
                        opts.first().copied().unwrap_or(false)
                    },
                }
            ),*
        ];
        $crate::repetitions::RouteTable::new(entries)
    }};
}

// ============================================================================
// PHẦN 3: TT MUNCHER, BỘ TÍCH LŨY ĐẨY XUỐNG, CHIA LÔ 8 THẺ & BẪY MẢNH AST
// ============================================================================

pub mod muncher {
    use std::fmt;

    /// Lỗi số học khi đánh giá chuỗi phép tính bằng `eval_checked!`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum EvalError {
        Overflow,
        DivisionByZero,
    }

    impl fmt::Display for EvalError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::Overflow => write!(f, "tràn số học i64 khi đánh giá chuỗi phép tính"),
                Self::DivisionByZero => write!(f, "chia cho 0 khi đánh giá chuỗi phép tính"),
            }
        }
    }

    impl std::error::Error for EvalError {}

    /// Các bước xử lý dữ liệu trong đường ống khai báo `pipeline_ir!`.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Stage {
        FilterGt(i64),
        FilterLt(i64),
        MapAdd(i64),
        MapMul(i64),
        Take(usize),
    }

    /// Đường ống xử lý số nguyên `i64` được biên dịch từ DSL `pipeline_ir!`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Pipeline {
        stages: Vec<Stage>,
    }

    impl Pipeline {
        /// Khởi tạo đường ống từ danh sách bước đã biên dịch.
        pub fn new(stages: Vec<Stage>) -> Self {
            Self { stages }
        }

        /// Danh sách bước bên trong đường ống.
        pub fn stages(&self) -> &[Stage] {
            &self.stages
        }

        /// Thực thi tuần tự các bước trên lát cắt dữ liệu đầu vào một cách tất định.
        pub fn run(&self, input: &[i64]) -> Vec<i64> {
            let mut buf: Vec<i64> = input.to_vec();
            for stage in &self.stages {
                match *stage {
                    Stage::FilterGt(threshold) => {
                        buf.retain(|&x| x > threshold);
                    }
                    Stage::FilterLt(threshold) => {
                        buf.retain(|&x| x < threshold);
                    }
                    Stage::MapAdd(delta) => {
                        for x in &mut buf {
                            *x += delta;
                        }
                    }
                    Stage::MapMul(factor) => {
                        for x in &mut buf {
                            *x *= factor;
                        }
                    }
                    Stage::Take(limit) => {
                        buf.truncate(limit);
                    }
                }
            }
            buf
        }
    }
}

/// Bộ nhai thẻ bài (TT Muncher) tính chuỗi phép toán từ trái sang phải (không ưu tiên).
#[macro_export]
macro_rules! eval_chain {
    ($value:expr) => {
        $value
    };
    ($x:expr, +, $y:expr $(, $rest:tt)*) => {
        $crate::eval_chain!(($x + $y) $(, $rest)*)
    };
    ($x:expr, *, $y:expr $(, $rest:tt)*) => {
        $crate::eval_chain!(($x * $y) $(, $rest)*)
    };
    ($x:expr, -, $y:expr $(, $rest:tt)*) => {
        $crate::eval_chain!(($x - $y) $(, $rest)*)
    };
}

/// TT Muncher dùng quy tắc nội bộ `@step` để tính chuỗi `+`, `-`, `*`, `/` kiểm tra tràn số.
#[macro_export]
macro_rules! eval_checked {
    (@step $acc:expr ;) => {
        $acc
    };
    (@step $acc:expr ; +, $y:expr $(, $($rest:tt)+)?) => {{
        let next = $acc.and_then(|v| {
            let rhs: i64 = $y;
            v.checked_add(rhs).ok_or($crate::muncher::EvalError::Overflow)
        });
        $crate::eval_checked!(@step next ; $($($rest)+)?)
    }};
    (@step $acc:expr ; -, $y:expr $(, $($rest:tt)+)?) => {{
        let next = $acc.and_then(|v| {
            let rhs: i64 = $y;
            v.checked_sub(rhs).ok_or($crate::muncher::EvalError::Overflow)
        });
        $crate::eval_checked!(@step next ; $($($rest)+)?)
    }};
    (@step $acc:expr ; *, $y:expr $(, $($rest:tt)+)?) => {{
        let next = $acc.and_then(|v| {
            let rhs: i64 = $y;
            v.checked_mul(rhs).ok_or($crate::muncher::EvalError::Overflow)
        });
        $crate::eval_checked!(@step next ; $($($rest)+)?)
    }};
    (@step $acc:expr ; /, $y:expr $(, $($rest:tt)+)?) => {{
        let next = $acc.and_then(|v| {
            let rhs: i64 = $y;
            if rhs == 0 {
                Err($crate::muncher::EvalError::DivisionByZero)
            } else {
                v.checked_div(rhs).ok_or($crate::muncher::EvalError::Overflow)
            }
        });
        $crate::eval_checked!(@step next ; $($($rest)+)?)
    }};
    ($init:expr) => {
        Ok::<i64, $crate::muncher::EvalError>($init)
    };
    ($init:expr, $($rest:tt)+) => {{
        let acc: i64 = $init;
        $crate::eval_checked!(@step Ok::<i64, $crate::muncher::EvalError>(acc) ; $($rest)+)
    }};
}

/// DSL biên dịch đường ống xử lý dữ liệu bằng quy tắc nội bộ `@munch`/`@finish`
/// kết hợp bộ tích lũy đẩy xuống (push-down accumulation `[ $($acc:expr),* ]`).
#[macro_export]
macro_rules! pipeline_ir {
    () => {
        $crate::muncher::Pipeline::new(::std::vec::Vec::new())
    };
    (@finish [ $($acc:expr),* ]) => {
        $crate::muncher::Pipeline::new(::std::vec![ $($acc),* ])
    };
    (@munch [ $($acc:expr),* ] ; filter(> $v:expr) |> $($rest:tt)+) => {
        $crate::pipeline_ir!(@munch [ $($acc,)* $crate::muncher::Stage::FilterGt($v) ] ; $($rest)+)
    };
    (@munch [ $($acc:expr),* ] ; filter(> $v:expr)) => {
        $crate::pipeline_ir!(@finish [ $($acc,)* $crate::muncher::Stage::FilterGt($v) ])
    };
    (@munch [ $($acc:expr),* ] ; filter(< $v:expr) |> $($rest:tt)+) => {
        $crate::pipeline_ir!(@munch [ $($acc,)* $crate::muncher::Stage::FilterLt($v) ] ; $($rest)+)
    };
    (@munch [ $($acc:expr),* ] ; filter(< $v:expr)) => {
        $crate::pipeline_ir!(@finish [ $($acc,)* $crate::muncher::Stage::FilterLt($v) ])
    };
    (@munch [ $($acc:expr),* ] ; map(+ $v:expr) |> $($rest:tt)+) => {
        $crate::pipeline_ir!(@munch [ $($acc,)* $crate::muncher::Stage::MapAdd($v) ] ; $($rest)+)
    };
    (@munch [ $($acc:expr),* ] ; map(+ $v:expr)) => {
        $crate::pipeline_ir!(@finish [ $($acc,)* $crate::muncher::Stage::MapAdd($v) ])
    };
    (@munch [ $($acc:expr),* ] ; map(* $v:expr) |> $($rest:tt)+) => {
        $crate::pipeline_ir!(@munch [ $($acc,)* $crate::muncher::Stage::MapMul($v) ] ; $($rest)+)
    };
    (@munch [ $($acc:expr),* ] ; map(* $v:expr)) => {
        $crate::pipeline_ir!(@finish [ $($acc,)* $crate::muncher::Stage::MapMul($v) ])
    };
    (@munch [ $($acc:expr),* ] ; take($n:expr) |> $($rest:tt)+) => {
        $crate::pipeline_ir!(@munch [ $($acc,)* $crate::muncher::Stage::Take($n) ] ; $($rest)+)
    };
    (@munch [ $($acc:expr),* ] ; take($n:expr)) => {
        $crate::pipeline_ir!(@finish [ $($acc,)* $crate::muncher::Stage::Take($n) ])
    };
    ( $($tokens:tt)+ ) => {
        $crate::pipeline_ir!(@munch [] ; $($tokens)+)
    };
}

/// Bộ đếm TT Muncher chia lô 8 thẻ một nhịp để giảm độ sâu đệ quy đi 8 lần,
/// tránh chạm giới hạn `#![recursion_limit = "128"]` và giảm sao chép bậc hai.
#[macro_export]
macro_rules! count_tts_chunked {
    () => { 0usize };
    ($t1:tt $t2:tt $t3:tt $t4:tt $t5:tt $t6:tt $t7:tt $t8:tt $($rest:tt)*) => {
        8usize + $crate::count_tts_chunked!($($rest)*)
    };
    ($t1:tt $t2:tt $t3:tt $t4:tt $($rest:tt)*) => {
        4usize + $crate::count_tts_chunked!($($rest)*)
    };
    ($t1:tt $t2:tt $($rest:tt)*) => {
        2usize + $crate::count_tts_chunked!($($rest)*)
    };
    ($t1:tt $($rest:tt)*) => {
        1usize + $crate::count_tts_chunked!($($rest)*)
    };
}

/// Phân loại thẻ bài thô: phân biệt `+`, hằng `42` và các `tt` khác.
#[macro_export]
macro_rules! classify_token {
    (+) => {
        "plus_op"
    };
    (42) => {
        "forty_two_lit"
    };
    ($other:tt) => {
        "other_tt"
    };
}

/// Chuyển tiếp dưới dạng `tt`: giữ nguyên hình thái thẻ thô cho macro sau khớp lại.
#[macro_export]
macro_rules! forward_as_tt {
    ($t:tt) => {
        $crate::classify_token!($t)
    };
}

/// Chuyển tiếp dưới dạng `expr`: trình biên dịch bọc thành nút AST mờ (`NtExpr`),
/// khiến macro đích không còn khớp được vào nhánh hằng số `42` mà rơi vào nhánh `$other:tt`.
#[macro_export]
macro_rules! forward_as_expr {
    ($e:expr) => {
        $crate::classify_token!($e)
    };
}

// ============================================================================
// CHƯƠNG TRÌNH THỰC THI CHÍNH
// ============================================================================

define_typed_counter!(pub SessionPacketCounter);

fn main() {
    println!("============================================================");
    println!(" CHƯƠNG 22: HYGIENE, MẪU LẶP LẠI & TRƯỜNG HỢP BIÊN MACRO   ");
    println!("============================================================");

    // 1. Vệ sinh biến cục bộ, đánh giá một lần & đường dẫn `$crate::`
    let temp_value = 7777;
    let calc_val = internal_calc!(10);
    assert_eq!(temp_value, 7777);
    assert_eq!(calc_val, 25);

    let mut sink = hygiene::MetricSink::new();
    let mut side_effects = 0;
    let recorded = audited_eval!(&mut sink, "latency_us", {
        side_effects += 1;
        120 + 35
    });
    assert_eq!(recorded, 155);
    assert_eq!(side_effects, 1);

    let lhs = 100;
    let rhs = 200;
    let peak = safe_max!(10 + 5, 3 * 6);
    assert_eq!((lhs, rhs, peak), (100, 200, 18));

    let mut counter = SessionPacketCounter::new(10);
    counter.bump(5);
    let mut local_score = 40;
    bump_ident!(local_score, 2);
    println!(
        "1. Hygiene & $crate: calc={calc_val}, audited={recorded}, max={peak}, counter={}, ident={local_score}",
        counter.value()
    );

    // 2. Mẫu lặp lại: Matrix phẳng, RouteTable và đếm compile-time
    let grid = dense_matrix![[10, 20, 30,], [40, 50, 60],].expect("ma trận hợp lệ");
    let transposed = grid.transpose();
    assert_eq!(transposed.rows(), 3);
    assert_eq!(transposed.cols(), 2);

    let routes = route_table! {
        GET  "/health"    => limit: 1000;
        POST "/v1/orders" => limit: 120, auth: true;
    };
    assert_eq!(routes.entries().len(), 2);

    let items = non_empty_vec![1, 2, 3,];
    let expr_count = count_exprs!(10, 20, 30,);
    let pairs = zip_pairs!([1, 2] => ["GET", "POST"]);
    println!(
        "2. Repetitions: grid={}x{}, routes={}, items={}, expr_count={}, pairs={:?}",
        grid.rows(),
        grid.cols(),
        routes.entries().len(),
        items.len(),
        expr_count,
        pairs
    );

    // 3. TT Muncher, Push-down Accumulator & Edge Cases
    let chain = eval_chain!(10, +, 5, *, 2, -, 6);
    let checked = eval_checked!(100, /, 4, +, 17);
    let pipe = pipeline_ir!(
        filter(> 0)
        |> map(* 2)
        |> map(+ 1)
        |> take(3)
    );
    let out = pipe.run(&[-5, 2, 0, 7, 9, 11]);
    assert_eq!(chain, 24);
    assert_eq!(checked, Ok(42));
    assert_eq!(out, vec![5, 15, 19]);

    let tt_kind = forward_as_tt!(42);
    let expr_kind = forward_as_expr!(42);
    println!(
        "3. TT Muncher & Edge Cases: chain={chain}, checked={checked:?}, pipe={out:?}, tt={tt_kind}, expr={expr_kind}"
    );
}

// ============================================================================
// BỘ KIỂM THỬ ĐƠN VỊ (23 TESTS)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::hygiene::{AuditRecord, MetricSink};
    use super::muncher::{EvalError, Stage};
    use super::repetitions::{HttpMethod, Matrix, MatrixError};

    #[test]
    fn hygiene_isolates_local_temp_value_from_caller() {
        let temp_value = 999;
        let result = internal_calc!(10);
        assert_eq!(result, 25);
        assert_eq!(temp_value, 999);
    }

    #[test]
    fn hygiene_safe_max_evaluates_each_argument_strictly_once() {
        let mut lhs_calls = 0usize;
        let mut rhs_calls = 0usize;
        let mut next_lhs = || {
            lhs_calls += 1;
            42
        };
        let mut next_rhs = || {
            rhs_calls += 1;
            19
        };
        let max_val = safe_max!(next_lhs(), next_rhs());
        assert_eq!(max_val, 42);
        assert_eq!(lhs_calls, 1);
        assert_eq!(rhs_calls, 1);
    }

    #[test]
    fn hygiene_safe_max_preserves_operator_precedence_and_caller_locals() {
        let lhs = -1;
        let rhs = -2;
        let best = safe_max!(1 + 2 * 3, (1 + 2) * 3,);
        assert_eq!(best, 9);
        assert_eq!((lhs, rhs), (-1, -2));
    }

    #[test]
    fn hygiene_audited_eval_resolves_crate_paths_even_when_shadowed() {
        // Bóng mờ (shadow) tên hàm và kiểu trong phạm vi cục bộ người gọi:
        // nếu macro không dùng `$crate::hygiene::...` thì lệnh gọi dưới đây sẽ thất bại!
        struct MetricSink;
        fn record_probe() {}
        let _local_shadow = MetricSink;
        record_probe();

        let mut real_sink = super::hygiene::MetricSink::new();
        let evaluated = "không xung đột tên biến evaluated";
        let sink_ref = 123;
        let v = audited_eval!(&mut real_sink, "db_read", 88);
        assert_eq!(v, 88);
        assert_eq!(evaluated, "không xung đột tên biến evaluated");
        assert_eq!(sink_ref, 123);
        assert_eq!(real_sink.len(), 1);
    }

    #[test]
    fn hygiene_audited_eval_single_evaluation_and_sink_record() {
        let mut sink = MetricSink::new();
        let mut calls = 0;
        let val = audited_eval!(&mut sink, "cache_hit", {
            calls += 1;
            21 * 2
        });
        assert_eq!(val, 42);
        assert_eq!(calls, 1);
        assert!(!sink.is_empty());
        assert_eq!(
            sink.records(),
            &[AuditRecord {
                seq: 1,
                label: "cache_hit",
                value: 42,
            }]
        );
    }

    #[test]
    fn hygiene_asymmetry_ident_creates_accessible_struct_with_isolated_internals() {
        define_typed_counter!(LocalJobCounter);
        let next_val = 500;
        let mut job = LocalJobCounter::new(10);
        assert_eq!(job.bump(7), 17);
        assert_eq!(job.bump(-3), 14);
        assert_eq!(job.value(), 14);
        assert_eq!(job.updates(), 2);
        assert_eq!(next_val, 500);
    }

    #[test]
    fn hygiene_explicit_ident_opt_in_reads_and_updates_caller_binding() {
        let mut score = 10;
        let step = 999;
        let updated = bump_ident!(score, 15);
        assert_eq!(updated, 25);
        assert_eq!(score, 25);
        assert_eq!(step, 999);
    }

    #[test]
    fn repetitions_matrix_supports_empty_single_and_trailing_commas() {
        let empty: Vec<Vec<i32>> = matrix![];
        assert!(empty.is_empty());

        let single = matrix![[7,]];
        assert_eq!(single, vec![vec![7]]);

        let grid = matrix![[1, 2,], [3, 4,],];
        assert_eq!(grid, vec![vec![1, 2], vec![3, 4]]);
    }

    #[test]
    fn repetitions_dense_matrix_builds_contiguous_row_major_layout() {
        let m = dense_matrix![[1, 2, 3,], [4, 5, 6],].unwrap();
        assert_eq!(m.rows(), 2);
        assert_eq!(m.cols(), 3);
        assert_eq!(m.as_slice(), &[1, 2, 3, 4, 5, 6]);
        assert_eq!(m.row(1), Some(&[4, 5, 6][..]));
        assert_eq!(m.get(1, 2), Some(&6));
        assert_eq!(m.get(2, 0), None);
    }

    #[test]
    fn repetitions_dense_matrix_rejects_empty_and_ragged_rows() {
        let empty: Result<Matrix<i32>, MatrixError> = dense_matrix![];
        assert_eq!(empty, Err(MatrixError::EmptyMatrix));

        let empty_first: Result<Matrix<i32>, MatrixError> = dense_matrix![[]];
        assert_eq!(empty_first, Err(MatrixError::EmptyRow { row: 0 }));

        let ragged = dense_matrix![[1, 2], [3]];
        assert_eq!(
            ragged,
            Err(MatrixError::RaggedRow {
                row: 1,
                expected_cols: 2,
                actual_cols: 1,
            })
        );

        let valid = dense_matrix![[10, 20]].unwrap();
        assert_eq!(
            valid.try_get(1, 0),
            Err(MatrixError::OutOfBounds {
                row: 1,
                col: 0,
                rows: 1,
                cols: 2,
            })
        );
    }

    #[test]
    fn repetitions_dense_matrix_transpose_and_map_invariants() {
        let m = dense_matrix![[1, 2, 3], [4, 5, 6]].unwrap();
        let t = m.transpose();
        assert_eq!(t.rows(), 3);
        assert_eq!(t.cols(), 2);
        assert_eq!(t.as_slice(), &[1, 4, 2, 5, 3, 6]);
        assert_eq!(t.transpose(), m);

        let doubled = m.map(|x| x * 10);
        assert_eq!(doubled.as_slice(), &[10, 20, 30, 40, 50, 60]);
    }

    #[test]
    fn repetitions_non_empty_vec_requires_at_least_one_and_preserves_order() {
        let single = non_empty_vec!["only"];
        assert_eq!(single, vec!["only"]);

        let multi = non_empty_vec![10, 20, 30,];
        assert_eq!(multi, vec![10, 20, 30]);
        assert!(multi.capacity() >= 3);
    }

    #[test]
    fn repetitions_count_exprs_counts_at_compile_time_without_evaluating() {
        assert_eq!(count_exprs!(), 0);
        let mut calls = 0usize;
        let mut tick = || {
            calls += 1;
            99
        };
        let n = count_exprs!(tick(), tick(), tick(), tick(),);
        assert_eq!(n, 4);
        assert_eq!(calls, 0);
    }

    #[test]
    fn repetitions_route_table_handles_optional_auth_flag() {
        let tbl = route_table! {
            GET    "/ping"      => limit: 5000;
            POST   "/login"     => limit: 30, auth: false;
            PUT    "/users/:id" => limit: 60, auth: true;
            DELETE "/users/:id" => limit: 10, auth: true;
        };
        assert_eq!(tbl.entries().len(), 4);
        let get_ping = tbl.lookup(HttpMethod::Get, "/ping").unwrap();
        assert!(!get_ping.requires_auth);
        assert_eq!(get_ping.rate_limit, 5000);

        let del_user = tbl.lookup(HttpMethod::Delete, "/users/:id").unwrap();
        assert!(del_user.requires_auth);
        assert_eq!(del_user.rate_limit, 10);
        assert!(tbl.lookup(HttpMethod::Post, "/missing").is_none());
    }

    #[test]
    fn repetitions_zip_pairs_matches_equal_length_sequences() {
        let empty: Vec<(i32, &str)> = zip_pairs!([] => []);
        assert!(empty.is_empty());

        let zipped = zip_pairs!([1, 2, 3,] => ["a", "b", "c",]);
        assert_eq!(zipped, vec![(1, "a"), (2, "b"), (3, "c")]);
    }

    #[test]
    fn muncher_eval_chain_is_strictly_left_to_right() {
        assert_eq!(eval_chain!(2, +, 3, *, 4), 20);
        assert_eq!(eval_chain!(10, -, 3, -, 2), 5);
        assert_eq!(eval_chain!(7), 7);
    }

    #[test]
    fn muncher_eval_checked_detects_overflow_and_div_by_zero() {
        assert_eq!(eval_checked!(42), Ok(42));
        assert_eq!(eval_checked!(20, +, 22, *, 2, -, 4, /, 2), Ok(40));
        assert_eq!(eval_checked!(i64::MAX, +, 1), Err(EvalError::Overflow));
        assert_eq!(
            eval_checked!(10, +, 5, /, 0, *, 2),
            Err(EvalError::DivisionByZero)
        );
        assert_eq!(eval_checked!(i64::MIN, /, -1), Err(EvalError::Overflow));
    }

    #[test]
    fn muncher_pipeline_ir_compiles_and_executes_stages() {
        let p = pipeline_ir!(
            filter(> 0)
            |> filter(< 10)
            |> map(* 3)
            |> map(+ 2)
            |> take(2)
        );
        assert_eq!(
            p.stages(),
            &[
                Stage::FilterGt(0),
                Stage::FilterLt(10),
                Stage::MapMul(3),
                Stage::MapAdd(2),
                Stage::Take(2),
            ]
        );
        assert_eq!(p.run(&[-4, 0, 2, 12, 5, 8]), vec![8, 17]);
    }

    #[test]
    fn muncher_pipeline_ir_handles_empty_and_single_stage() {
        let empty = pipeline_ir!();
        assert!(empty.stages().is_empty());
        assert_eq!(empty.run(&[1, 2, 3]), vec![1, 2, 3]);

        let single = pipeline_ir!(take(2));
        assert_eq!(single.run(&[10, 20, 30]), vec![10, 20]);
    }

    #[test]
    fn muncher_pipeline_ir_truncates_safely_when_take_exceeds_length() {
        let p = pipeline_ir!(filter(> 100) |> take(50));
        assert_eq!(p.run(&[10, 200, 300]), vec![200, 300]);
        assert!(p.run(&[1, 2, 3]).is_empty());
    }

    #[test]
    fn muncher_chunked_tt_counter_handles_160_tokens_under_default_limit() {
        assert_eq!(count_tts_chunked!(), 0);
        assert_eq!(count_tts_chunked!(a), 1);
        assert_eq!(count_tts_chunked!(a b c d e f g), 7);
        assert_eq!(count_tts_chunked!(a b c d e f g h), 8);
        assert_eq!(count_tts_chunked!(a b c d e f g h i), 9);

        // 160 thẻ bài: một TT Muncher 1-thẻ/bước sẽ VỠ giới hạn mặc định 128 của rustc,
        // nhưng bộ đếm chia lô 8 thẻ chỉ cần 20 tầng đệ quy.
        let total = count_tts_chunked!(
            t t t t t t t t t t t t t t t t t t t t
            t t t t t t t t t t t t t t t t t t t t
            t t t t t t t t t t t t t t t t t t t t
            t t t t t t t t t t t t t t t t t t t t
            t t t t t t t t t t t t t t t t t t t t
            t t t t t t t t t t t t t t t t t t t t
            t t t t t t t t t t t t t t t t t t t t
            t t t t t t t t t t t t t t t t t t t t
        );
        assert_eq!(total, 160);
    }

    #[test]
    fn edge_case_ast_expr_fragment_is_opaque_to_downstream_matchers() {
        // `tt` giữ nguyên dạng thẻ bài thô -> khớp nhánh `+` và `42`
        assert_eq!(forward_as_tt!(+), "plus_op");
        assert_eq!(forward_as_tt!(42), "forty_two_lit");
        assert_eq!(forward_as_tt!(abc), "other_tt");

        // `expr` bị bọc vào nút AST mờ `NtExpr` -> KHÔNG thể khớp lại nhánh hằng `42`
        assert_eq!(forward_as_expr!(42), "other_tt");
    }

    #[test]
    fn edge_case_nested_group_delimiters_and_const_count_tts() {
        const GROUPED_COUNT: usize = count_tts!(a (b c d) [e f] { g h i });
        assert_eq!(GROUPED_COUNT, 4);
        assert_eq!(count_tts!(), 0);
        assert_eq!(count_tts!(single), 1);
    }
}
