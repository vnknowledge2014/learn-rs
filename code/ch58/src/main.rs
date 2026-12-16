#![forbid(unsafe_code)]

//! Chương 58 — Kỹ nghệ Dữ liệu & Phân tích bằng Rust (`ch58`).
//!
//! Mini-DataFrame dạng cột thuần `std` mô phỏng kiến trúc lõi của Apache Arrow & Polars:
//! - [`error`]: Kiểu lỗi miền tường minh [`DataError`] cài đặt `Display` và `Error`.
//! - [`bitmap`]: Bản đồ bit hợp lệ [`ValidityBitmap`] đóng gói 64 hàng trên mỗi `u64` (LSB-first).
//! - [`columnar`]: Lưu trữ cột liên tục [`NumericColumn`] (`Vec<f64>` + bitmap),
//!   [`TextColumn`] (vùng đệm UTF-8 phẳng `offsets + bytes`), nén từ điển [`DictionaryColumn`],
//!   bảng [`Table`] cùng khung nhìn không cấp phát [`RowView`].
//! - [`etl`]: Trích xuất CSV chuẩn RFC 4180 có cách ly dòng lỗi ([`QuarantinedRow`]) và suy luận kiểu.
//! - [`agg`]: Tổng hợp `GROUP BY` dựa trên vị nhóm tích [`StatsMonoid`] hỗ trợ gộp phân mảnh.
//! - [`timeseries`]: Trung bình trượt `slice::windows`, luồng O(1) [`StreamingMovingAverage`],
//!   EMA, và phát hiện bất thường bền vững bằng Trung vị + MAD vs bẫy che lấp Z-score.
//! - [`join`]: Phép nối băm [`hash_join`] (`inner_join`, `left_join`) không cấp phát chuỗi khóa phụ
//!   với ngữ nghĩa `NULL` theo chuẩn SQL.

pub use crate::agg::{GroupResult, StatsMonoid, chunked_monoid_reduce};
pub use crate::bitmap::ValidityBitmap;
pub use crate::columnar::{
    Column, ColumnType, DictionaryColumn, NumericColumn, RowView, Table, TextColumn, Value,
};
pub use crate::error::DataError;
pub use crate::etl::{ExtractReport, QuarantinedRow, extract_csv, infer_value, split_csv_line};
pub use crate::join::{JoinKind, hash_join, inner_join, left_join};
pub use crate::timeseries::{
    StreamingMovingAverage, detect_anomalies_mad, detect_anomalies_zscore,
    exponential_moving_average, median, moving_average,
};

pub mod error {
    use std::fmt::{self, Display};

    /// Tập lỗi có cấu trúc cho toàn bộ đường ống ETL, DataFrame dạng cột, chuỗi thời gian và Join.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum DataError {
        /// Dữ liệu CSV đầu vào rỗng hoặc thiếu dòng tiêu đề.
        EmptyInput,
        /// Lược đồ bảng không hợp lệ (rỗng, tên cột rỗng hoặc trùng lặp).
        InvalidSchema(&'static str),
        /// Không tìm thấy cột theo tên được yêu cầu.
        ColumnNotFound(String),
        /// Kiểu dữ liệu cột không khớp với phép toán hoặc dữ liệu chèn vào.
        TypeMismatch {
            column: String,
            expected: &'static str,
            found: &'static str,
        },
        /// Số lượng ô trong hàng không khớp số cột của bảng.
        RowWidthMismatch { expected: usize, found: usize },
        /// Chiều dài cột mới không khớp số hàng hiện có của bảng.
        RowLengthMismatch {
            column: String,
            expected: usize,
            found: usize,
        },
        /// Lỗi cú pháp ở dòng CSV (ví dụ dấu ngoặc kép chưa đóng).
        CsvParseError { line: usize, message: &'static str },
        /// Tham số thuật toán không hợp lệ (ví dụ cửa sổ bằng 0 hoặc alpha ngoài (0, 1]).
        InvalidParameter(&'static str),
    }

    impl Display for DataError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::EmptyInput => write!(f, "dữ liệu đầu vào rỗng"),
                Self::InvalidSchema(msg) => write!(f, "lược đồ bảng không hợp lệ: {msg}"),
                Self::ColumnNotFound(col) => write!(f, "không tìm thấy cột '{col}'"),
                Self::TypeMismatch {
                    column,
                    expected,
                    found,
                } => write!(
                    f,
                    "sai kiểu dữ liệu ở cột '{column}': mong đợi {expected}, nhận {found}"
                ),
                Self::RowWidthMismatch { expected, found } => write!(
                    f,
                    "số ô trong hàng ({found}) không khớp số cột ({expected})"
                ),
                Self::RowLengthMismatch {
                    column,
                    expected,
                    found,
                } => write!(
                    f,
                    "độ dài cột '{column}' ({found}) khác số hàng bảng ({expected})"
                ),
                Self::CsvParseError { line, message } => {
                    write!(f, "lỗi phân tích CSV tại dòng {line}: {message}")
                }
                Self::InvalidParameter(msg) => write!(f, "tham số không hợp lệ: {msg}"),
            }
        }
    }

    impl std::error::Error for DataError {}
}

pub mod bitmap {
    /// Bản đồ bit hợp lệ kiểu Apache Arrow: bit `1` = hợp lệ, bit `0` = Null.
    /// Đóng gói 64 hàng vào một từ `u64` theo thứ tự LSB-first.
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct ValidityBitmap {
        words: Vec<u64>,
        len: usize,
        null_count: usize,
    }

    impl ValidityBitmap {
        /// Tạo bitmap rỗng.
        pub fn new() -> Self {
            Self::default()
        }

        /// Cấp phát trước dung lượng cho `rows` phần tử.
        pub fn with_capacity(rows: usize) -> Self {
            let word_cap = rows.div_ceil(64);
            Self {
                words: Vec::with_capacity(word_cap),
                len: 0,
                null_count: 0,
            }
        }

        /// Đẩy thêm trạng thái hợp lệ cho một hàng mới.
        pub fn push(&mut self, valid: bool) {
            let word_idx = self.len / 64;
            let bit_idx = self.len % 64;
            if word_idx == self.words.len() {
                self.words.push(0);
            }
            if valid {
                self.words[word_idx] |= 1u64 << bit_idx;
            } else {
                self.null_count += 1;
            }
            self.len += 1;
        }

        /// Kiểm tra phần tử tại `idx` có hợp lệ (khác Null) hay không.
        pub fn is_valid(&self, idx: usize) -> bool {
            if idx >= self.len {
                return false;
            }
            let word = self.words[idx / 64];
            ((word >> (idx % 64)) & 1) == 1
        }

        /// Cập nhật trạng thái hợp lệ tại vị trí `idx`.
        pub fn set_valid(&mut self, idx: usize, valid: bool) {
            if idx >= self.len {
                return;
            }
            let was_valid = self.is_valid(idx);
            if was_valid == valid {
                return;
            }
            let mask = 1u64 << (idx % 64);
            if valid {
                self.words[idx / 64] |= mask;
                self.null_count -= 1;
            } else {
                self.words[idx / 64] &= !mask;
                self.null_count += 1;
            }
        }

        /// Số phần tử (hàng) được theo dõi.
        pub fn len(&self) -> usize {
            self.len
        }

        /// Trả về `true` nếu bitmap chưa có hàng nào.
        pub fn is_empty(&self) -> bool {
            self.len == 0
        }

        /// Số lượng phần tử `Null`.
        pub fn null_count(&self) -> usize {
            self.null_count
        }

        /// Có chứa ít nhất một `Null` hay không (dùng để chọn nhánh nhanh không mặt nạ).
        pub fn has_nulls(&self) -> bool {
            self.null_count > 0
        }

        /// Tổng dung lượng vùng đệm `words` trên Heap (tính bằng byte).
        pub fn heap_bytes(&self) -> usize {
            self.words.len() * std::mem::size_of::<u64>()
        }

        /// Trích xuất bitmap mới theo danh sách chỉ số hàng (phục vụ filter, sort, join).
        pub fn gather(&self, indices: &[usize]) -> Self {
            let mut out = Self::with_capacity(indices.len());
            for &idx in indices {
                out.push(self.is_valid(idx));
            }
            out
        }
    }
}

pub mod columnar {
    use std::collections::HashMap;

    use crate::bitmap::ValidityBitmap;
    use crate::error::DataError;

    /// Kiểu dữ liệu tĩnh ở cấp độ cột.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum ColumnType {
        Number,
        Text,
    }

    impl ColumnType {
        pub fn label(self) -> &'static str {
            match self {
                Self::Number => "Number",
                Self::Text => "Text",
            }
        }
    }

    /// Giá trị ô ở ranh giới cấp hàng (trao đổi dữ liệu, vị từ lọc và kết quả tra cứu).
    #[derive(Debug, Clone, PartialEq)]
    pub enum Value {
        Number(f64),
        Text(String),
        Null,
    }

    impl Value {
        pub fn as_number(&self) -> Option<f64> {
            match self {
                Self::Number(x) => Some(*x),
                _ => None,
            }
        }

        pub fn as_str(&self) -> Option<&str> {
            match self {
                Self::Text(s) => Some(s),
                _ => None,
            }
        }

        pub fn is_null(&self) -> bool {
            matches!(self, Self::Null)
        }

        pub fn type_label(&self) -> &'static str {
            match self {
                Self::Number(_) => "Number",
                Self::Text(_) => "Text",
                Self::Null => "Null",
            }
        }
    }

    /// Cột số thực liên tục kiểu Arrow: mảng `f64` phẳng + bản đồ bit hợp lệ.
    ///
    /// Các ô `Null` luôn giữ giá trị lính canh `0.0` trong `values`, tuyệt đối không chứa `NaN`.
    #[derive(Debug, Clone, PartialEq, Default)]
    pub struct NumericColumn {
        values: Vec<f64>,
        valid: ValidityBitmap,
    }

    impl NumericColumn {
        pub fn new() -> Self {
            Self::default()
        }

        pub fn with_capacity(cap: usize) -> Self {
            Self {
                values: Vec::with_capacity(cap),
                valid: ValidityBitmap::with_capacity(cap),
            }
        }

        /// Đẩy một giá trị số vào cột. Mọi giá trị không hữu hạn (`NaN`, `±inf`) đều hóa thành `Null`.
        pub fn push(&mut self, value: Option<f64>) {
            match value {
                Some(v) if v.is_finite() => {
                    self.values.push(v);
                    self.valid.push(true);
                }
                _ => {
                    self.values.push(0.0);
                    self.valid.push(false);
                }
            }
        }

        pub fn len(&self) -> usize {
            self.values.len()
        }

        pub fn is_empty(&self) -> bool {
            self.values.is_empty()
        }

        pub fn null_count(&self) -> usize {
            self.valid.null_count()
        }

        pub fn get(&self, idx: usize) -> Option<f64> {
            self.valid.is_valid(idx).then(|| self.values[idx])
        }

        /// Lát cắt thô toàn bộ bộ đệm số thực liên tiếp trên Heap (8 byte/phần tử).
        pub fn raw_values(&self) -> &[f64] {
            &self.values
        }

        /// Truy cập bitmap hợp lệ bên dưới.
        pub fn validity(&self) -> &ValidityBitmap {
            &self.valid
        }

        /// Điền giá trị hữu hạn cho mọi ô `Null`, trả về số ô đã được điền.
        pub fn fill_null(&mut self, replacement: f64) -> Result<usize, DataError> {
            if !replacement.is_finite() {
                return Err(DataError::InvalidParameter(
                    "giá trị điền thiếu phải là số hữu hạn",
                ));
            }
            if !self.valid.has_nulls() {
                return Ok(0);
            }
            let mut filled = 0usize;
            for i in 0..self.values.len() {
                if !self.valid.is_valid(i) {
                    self.values[i] = replacement;
                    self.valid.set_valid(i, true);
                    filled += 1;
                }
            }
            Ok(filled)
        }

        /// Tính tổng cột với nhánh nhanh cộng dồn 4 làn song song (ILP/SIMD-friendly)
        /// khi cột không có `Null`.
        pub fn sum(&self) -> f64 {
            if !self.valid.has_nulls() {
                return Self::sum_4lane(&self.values);
            }
            let mut total = 0.0;
            for (i, &v) in self.values.iter().enumerate() {
                if self.valid.is_valid(i) {
                    total += v;
                }
            }
            total
        }

        /// Cộng dồn 4 thanh ghi độc lập để phá chuỗi phụ thuộc dữ liệu của phép cộng số thực.
        fn sum_4lane(slice: &[f64]) -> f64 {
            let mut lanes = [0.0f64; 4];
            let (chunks, remainder) = slice.as_chunks::<4>();
            for chunk in chunks {
                lanes[0] += chunk[0];
                lanes[1] += chunk[1];
                lanes[2] += chunk[2];
                lanes[3] += chunk[3];
            }
            let mut tail = 0.0;
            for &x in remainder {
                tail += x;
            }
            (lanes[0] + lanes[1]) + (lanes[2] + lanes[3]) + tail
        }

        pub fn heap_bytes(&self) -> usize {
            self.values.len() * std::mem::size_of::<f64>() + self.valid.heap_bytes()
        }

        pub fn gather(&self, indices: &[usize]) -> Self {
            let mut out = Self::with_capacity(indices.len());
            for &idx in indices {
                out.push(self.get(idx));
            }
            out
        }
    }

    /// Cột chuỗi kiểu Arrow (`offsets + contiguous UTF-8 byte buffer + ValidityBitmap`).
    ///
    /// Toàn bộ chuỗi nằm trong đúng 1 vùng đệm `bytes` liên tục thay vì cấp phát rời rạc từng `String`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct TextColumn {
        offsets: Vec<usize>,
        bytes: Vec<u8>,
        valid: ValidityBitmap,
    }

    impl Default for TextColumn {
        fn default() -> Self {
            Self::new()
        }
    }

    impl TextColumn {
        pub fn new() -> Self {
            Self {
                offsets: vec![0],
                bytes: Vec::new(),
                valid: ValidityBitmap::new(),
            }
        }

        pub fn with_capacity(rows: usize, avg_str_bytes: usize) -> Self {
            let mut offsets = Vec::with_capacity(rows + 1);
            offsets.push(0);
            Self {
                offsets,
                bytes: Vec::with_capacity(rows * avg_str_bytes),
                valid: ValidityBitmap::with_capacity(rows),
            }
        }

        pub fn push(&mut self, value: Option<&str>) {
            match value {
                Some(s) => {
                    self.bytes.extend_from_slice(s.as_bytes());
                    self.valid.push(true);
                }
                None => {
                    self.valid.push(false);
                }
            }
            self.offsets.push(self.bytes.len());
        }

        pub fn len(&self) -> usize {
            self.valid.len()
        }

        pub fn is_empty(&self) -> bool {
            self.valid.is_empty()
        }

        pub fn null_count(&self) -> usize {
            self.valid.null_count()
        }

        /// Trả về lát cắt `&str` không sao chép (*zero-copy slice*) từ bộ đệm liên tiếp.
        pub fn get(&self, idx: usize) -> Option<&str> {
            if !self.valid.is_valid(idx) {
                return None;
            }
            let start = self.offsets[idx];
            let end = self.offsets[idx + 1];
            std::str::from_utf8(&self.bytes[start..end]).ok()
        }

        pub fn heap_bytes(&self) -> usize {
            self.offsets.len() * std::mem::size_of::<usize>()
                + self.bytes.len()
                + self.valid.heap_bytes()
        }

        pub fn gather(&self, indices: &[usize]) -> Self {
            let mut out = Self::with_capacity(indices.len(), 8);
            for &idx in indices {
                out.push(self.get(idx));
            }
            out
        }
    }

    /// Cột mã hóa từ điển (*Dictionary Encoding*) cho cột văn bản ít giá trị phân biệt.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct DictionaryColumn {
        dictionary: Vec<String>,
        codes: Vec<u32>,
        valid: ValidityBitmap,
    }

    impl DictionaryColumn {
        /// Nén một [`TextColumn`] thành từ điển các chuỗi duy nhất + mảng chỉ số `u32`.
        pub fn from_text_column(col: &TextColumn) -> Self {
            let mut dictionary = Vec::new();
            let mut lookup: HashMap<&str, u32> = HashMap::new();
            let mut codes = Vec::with_capacity(col.len());
            let mut valid = ValidityBitmap::with_capacity(col.len());

            for i in 0..col.len() {
                match col.get(i) {
                    Some(s) => {
                        let code = match lookup.get(s) {
                            Some(&c) => c,
                            None => {
                                let c = dictionary.len() as u32;
                                dictionary.push(s.to_string());
                                lookup.insert(s, c);
                                c
                            }
                        };
                        codes.push(code);
                        valid.push(true);
                    }
                    None => {
                        codes.push(0);
                        valid.push(false);
                    }
                }
            }
            Self {
                dictionary,
                codes,
                valid,
            }
        }

        pub fn get(&self, idx: usize) -> Option<&str> {
            self.valid
                .is_valid(idx)
                .then(|| self.dictionary[self.codes[idx] as usize].as_str())
        }

        pub fn len(&self) -> usize {
            self.codes.len()
        }

        pub fn is_empty(&self) -> bool {
            self.codes.is_empty()
        }

        pub fn unique_count(&self) -> usize {
            self.dictionary.len()
        }

        pub fn heap_bytes(&self) -> usize {
            let dict_bytes: usize = self
                .dictionary
                .iter()
                .map(|s| std::mem::size_of::<String>() + s.len())
                .sum();
            dict_bytes + self.codes.len() * std::mem::size_of::<u32>() + self.valid.heap_bytes()
        }
    }

    /// Cột định kiểu đồng nhất nằm bên trong [`Table`].
    #[derive(Debug, Clone, PartialEq)]
    pub enum Column {
        Number(NumericColumn),
        Text(TextColumn),
    }

    impl Column {
        pub fn empty(col_type: ColumnType) -> Self {
            match col_type {
                ColumnType::Number => Self::Number(NumericColumn::new()),
                ColumnType::Text => Self::Text(TextColumn::new()),
            }
        }

        pub fn col_type(&self) -> ColumnType {
            match self {
                Self::Number(_) => ColumnType::Number,
                Self::Text(_) => ColumnType::Text,
            }
        }

        pub fn len(&self) -> usize {
            match self {
                Self::Number(c) => c.len(),
                Self::Text(c) => c.len(),
            }
        }

        pub fn is_empty(&self) -> bool {
            self.len() == 0
        }

        pub fn null_count(&self) -> usize {
            match self {
                Self::Number(c) => c.null_count(),
                Self::Text(c) => c.null_count(),
            }
        }

        pub fn get(&self, idx: usize) -> Value {
            match self {
                Self::Number(c) => c.get(idx).map_or(Value::Null, Value::Number),
                Self::Text(c) => c
                    .get(idx)
                    .map_or(Value::Null, |s| Value::Text(s.to_string())),
            }
        }

        pub fn push_value(&mut self, column_name: &str, value: Value) -> Result<(), DataError> {
            match (self, value) {
                (Self::Number(c), Value::Number(n)) => {
                    c.push(Some(n));
                    Ok(())
                }
                (Self::Number(c), Value::Null) => {
                    c.push(None);
                    Ok(())
                }
                (Self::Text(c), Value::Text(s)) => {
                    c.push(Some(&s));
                    Ok(())
                }
                (Self::Text(c), Value::Null) => {
                    c.push(None);
                    Ok(())
                }
                (col, other) => Err(DataError::TypeMismatch {
                    column: column_name.to_string(),
                    expected: col.col_type().label(),
                    found: other.type_label(),
                }),
            }
        }

        pub fn gather(&self, indices: &[usize]) -> Self {
            match self {
                Self::Number(c) => Self::Number(c.gather(indices)),
                Self::Text(c) => Self::Text(c.gather(indices)),
            }
        }

        pub fn heap_bytes(&self) -> usize {
            match self {
                Self::Number(c) => c.heap_bytes(),
                Self::Text(c) => c.heap_bytes(),
            }
        }
    }

    /// Khung nhìn chỉ đọc vào một hàng của [`Table`] mà không cấp phát `HashMap` trung gian.
    #[derive(Debug, Clone, Copy)]
    pub struct RowView<'a> {
        table: &'a Table,
        row: usize,
    }

    impl<'a> RowView<'a> {
        pub fn row_index(&self) -> usize {
            self.row
        }

        pub fn number(&self, column: &str) -> Option<f64> {
            let idx = self.table.column_index(column)?;
            match &self.table.columns[idx] {
                Column::Number(col) => col.get(self.row),
                Column::Text(_) => None,
            }
        }

        pub fn text(&self, column: &str) -> Option<&'a str> {
            let idx = self.table.column_index(column)?;
            match &self.table.columns[idx] {
                Column::Text(col) => col.get(self.row),
                Column::Number(_) => None,
            }
        }

        pub fn value(&self, column: &str) -> Option<Value> {
            self.table.get(self.row, column)
        }
    }

    /// Bảng dữ liệu dạng cột: mỗi cột nằm trong một vùng đệm định kiểu liên tiếp.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Table {
        pub column_names: Vec<String>,
        name_to_idx: HashMap<String, usize>,
        pub columns: Vec<Column>,
    }

    impl Table {
        /// Khởi tạo bảng rỗng theo lược đồ `[(tên_cột, kiểu)]`.
        pub fn new(schema: &[(&str, ColumnType)]) -> Result<Self, DataError> {
            if schema.is_empty() {
                return Err(DataError::InvalidSchema("bảng phải có ít nhất một cột"));
            }
            let mut column_names = Vec::with_capacity(schema.len());
            let mut name_to_idx = HashMap::with_capacity(schema.len());
            let mut columns = Vec::with_capacity(schema.len());
            for (idx, &(raw_name, col_type)) in schema.iter().enumerate() {
                let name = raw_name.trim();
                if name.is_empty() {
                    return Err(DataError::InvalidSchema("tên cột không được rỗng"));
                }
                if name_to_idx.insert(name.to_string(), idx).is_some() {
                    return Err(DataError::InvalidSchema("tên cột bị trùng lặp"));
                }
                column_names.push(name.to_string());
                columns.push(Column::empty(col_type));
            }
            Ok(Self {
                column_names,
                name_to_idx,
                columns,
            })
        }

        /// Xây dựng bảng từ tập tên cột và vector cột có sẵn (kiểm tra đồng bộ độ dài).
        pub fn from_columns(names: Vec<String>, columns: Vec<Column>) -> Result<Self, DataError> {
            if names.is_empty() || names.len() != columns.len() {
                return Err(DataError::InvalidSchema(
                    "số tên cột phải dương và bằng số cột",
                ));
            }
            let expected_len = columns[0].len();
            let mut name_to_idx = HashMap::with_capacity(names.len());
            for (idx, (name, col)) in names.iter().zip(columns.iter()).enumerate() {
                let trimmed = name.trim();
                if trimmed.is_empty() {
                    return Err(DataError::InvalidSchema("tên cột không được rỗng"));
                }
                if name_to_idx.insert(trimmed.to_string(), idx).is_some() {
                    return Err(DataError::InvalidSchema("tên cột bị trùng lặp"));
                }
                if col.len() != expected_len {
                    return Err(DataError::RowLengthMismatch {
                        column: name.clone(),
                        expected: expected_len,
                        found: col.len(),
                    });
                }
            }
            Ok(Self {
                column_names: names,
                name_to_idx,
                columns,
            })
        }

        pub fn column_index(&self, name: &str) -> Option<usize> {
            self.name_to_idx.get(name).copied()
        }

        pub fn column(&self, name: &str) -> Option<&Column> {
            self.column_index(name).map(|idx| &self.columns[idx])
        }

        pub fn num_rows(&self) -> usize {
            self.columns.first().map_or(0, Column::len)
        }

        pub fn num_cols(&self) -> usize {
            self.columns.len()
        }

        pub fn total_heap_bytes(&self) -> usize {
            self.columns.iter().map(Column::heap_bytes).sum()
        }

        /// Thêm một hàng nguyên tử: kiểm tra toàn bộ độ rộng và kiểu trước khi đẩy vào các cột.
        pub fn add_row(&mut self, row: Vec<Value>) -> Result<(), DataError> {
            if row.len() != self.columns.len() {
                return Err(DataError::RowWidthMismatch {
                    expected: self.columns.len(),
                    found: row.len(),
                });
            }
            for (i, val) in row.iter().enumerate() {
                let expected = self.columns[i].col_type();
                let compatible = matches!(
                    (expected, val),
                    (_, Value::Null)
                        | (ColumnType::Number, Value::Number(_))
                        | (ColumnType::Text, Value::Text(_))
                );
                if !compatible {
                    return Err(DataError::TypeMismatch {
                        column: self.column_names[i].clone(),
                        expected: expected.label(),
                        found: val.type_label(),
                    });
                }
            }
            for (i, val) in row.into_iter().enumerate() {
                self.columns[i].push_value(&self.column_names[i], val)?;
            }
            Ok(())
        }

        pub fn get(&self, row: usize, column: &str) -> Option<Value> {
            let col_idx = self.column_index(column)?;
            if row >= self.num_rows() {
                return None;
            }
            Some(self.columns[col_idx].get(row))
        }

        pub fn row_view(&self, row: usize) -> Option<RowView<'_>> {
            (row < self.num_rows()).then_some(RowView { table: self, row })
        }

        /// Phép chiếu cột (*Column Projection*): chỉ sao chép đúng các cột cần phân tích.
        pub fn project(&self, names: &[&str]) -> Result<Table, DataError> {
            if names.is_empty() {
                return Err(DataError::InvalidSchema(
                    "danh sách cột chiếu không được rỗng",
                ));
            }
            let mut out_names = Vec::with_capacity(names.len());
            let mut out_cols = Vec::with_capacity(names.len());
            for &name in names {
                let idx = self
                    .column_index(name)
                    .ok_or_else(|| DataError::ColumnNotFound(name.to_string()))?;
                out_names.push(self.column_names[idx].clone());
                out_cols.push(self.columns[idx].clone());
            }
            Table::from_columns(out_names, out_cols)
        }

        /// Lọc hàng theo vị từ không cấp phát trên [`RowView`], sau đó gom từng cột liên tục.
        pub fn filter(&self, keep: impl Fn(&RowView<'_>) -> bool) -> Table {
            let matching_rows: Vec<usize> = (0..self.num_rows())
                .filter(|&row| keep(&RowView { table: self, row }))
                .collect();
            let out_cols = self
                .columns
                .iter()
                .map(|col| col.gather(&matching_rows))
                .collect();
            Table {
                column_names: self.column_names.clone(),
                name_to_idx: self.name_to_idx.clone(),
                columns: out_cols,
            }
        }

        /// Thêm cột số dẫn xuất tính từ [`RowView`] mà không xung đột mượn `E0502`.
        pub fn add_derived_number(
            &mut self,
            name: &str,
            compute: impl Fn(&RowView<'_>) -> Option<f64>,
        ) -> Result<(), DataError> {
            let trimmed = name.trim();
            if trimmed.is_empty() {
                return Err(DataError::InvalidSchema("tên cột dẫn xuất không được rỗng"));
            }
            if self.name_to_idx.contains_key(trimmed) {
                return Err(DataError::InvalidSchema("tên cột dẫn xuất đã tồn tại"));
            }
            let mut derived = NumericColumn::with_capacity(self.num_rows());
            for row in 0..self.num_rows() {
                derived.push(compute(&RowView { table: self, row }));
            }
            let new_idx = self.column_names.len();
            self.column_names.push(trimmed.to_string());
            self.name_to_idx.insert(trimmed.to_string(), new_idx);
            self.columns.push(Column::Number(derived));
            Ok(())
        }

        /// Điền giá trị thiếu trong một cột số, trả về số ô đã được điền.
        pub fn fill_missing(&mut self, column: &str, value: f64) -> Result<usize, DataError> {
            let idx = self
                .column_index(column)
                .ok_or_else(|| DataError::ColumnNotFound(column.to_string()))?;
            match &mut self.columns[idx] {
                Column::Number(num_col) => num_col.fill_null(value),
                Column::Text(_) => Err(DataError::TypeMismatch {
                    column: column.to_string(),
                    expected: "Number",
                    found: "Text",
                }),
            }
        }

        /// Sắp xếp bảng theo cột số bằng `f64::total_cmp`; `Null` luôn đứng cuối.
        pub fn sort_by_number(&self, column: &str, descending: bool) -> Result<Table, DataError> {
            let idx = self
                .column_index(column)
                .ok_or_else(|| DataError::ColumnNotFound(column.to_string()))?;
            let num_col = match &self.columns[idx] {
                Column::Number(c) => c,
                Column::Text(_) => {
                    return Err(DataError::TypeMismatch {
                        column: column.to_string(),
                        expected: "Number",
                        found: "Text",
                    });
                }
            };
            let mut order: Vec<usize> = (0..self.num_rows()).collect();
            order.sort_by(|&a, &b| match (num_col.get(a), num_col.get(b)) {
                (Some(va), Some(vb)) => {
                    if descending {
                        vb.total_cmp(&va).then_with(|| a.cmp(&b))
                    } else {
                        va.total_cmp(&vb).then_with(|| a.cmp(&b))
                    }
                }
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => a.cmp(&b),
            });
            let out_cols = self.columns.iter().map(|c| c.gather(&order)).collect();
            Ok(Table {
                column_names: self.column_names.clone(),
                name_to_idx: self.name_to_idx.clone(),
                columns: out_cols,
            })
        }
    }
}

pub mod etl {
    use crate::columnar::{Column, NumericColumn, Table, TextColumn, Value};
    use crate::error::DataError;

    /// Bản ghi dòng bị cách ly thay vì làm sập cả đường ống ETL.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct QuarantinedRow {
        pub line_number: usize,
        pub raw: String,
        pub reason: &'static str,
    }

    /// Báo cáo kiểm toán giai đoạn Extract.
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct ExtractReport {
        pub total_data_lines: usize,
        pub accepted_rows: usize,
        pub skipped_blank: usize,
        pub quarantined: Vec<QuarantinedRow>,
    }

    /// Phân tích một dòng CSV hỗ trợ trường đặt trong ngoặc kép (`"TP.HCM, Q1"`) và thoát `""`.
    pub fn split_csv_line(line: &str) -> Result<Vec<String>, &'static str> {
        let mut fields = Vec::new();
        let mut current = String::new();
        let mut chars = line.chars().peekable();
        let mut in_quotes = false;
        let mut at_field_start = true;

        while let Some(ch) = chars.next() {
            if in_quotes {
                if ch == '"' {
                    if chars.peek() == Some(&'"') {
                        chars.next();
                        current.push('"');
                    } else {
                        in_quotes = false;
                    }
                } else {
                    current.push(ch);
                }
            } else if ch == '"' && at_field_start {
                in_quotes = true;
                at_field_start = false;
            } else if ch == ',' {
                fields.push(current.trim().to_string());
                current.clear();
                at_field_start = true;
            } else if ch == ' ' && at_field_start {
                // Bỏ qua khoảng trắng dẫn đầu trước dấu ngoặc kép hoặc nội dung ô.
            } else {
                current.push(ch);
                at_field_start = false;
            }
        }
        if in_quotes {
            return Err("dấu ngoặc kép chưa đóng");
        }
        fields.push(current.trim().to_string());
        Ok(fields)
    }

    /// Suy kiểu một ô văn bản thô; các dấu hiệu thiếu (`""`, `NA`, `null`, `NaN`, `inf`) hóa `Value::Null`.
    pub fn infer_value(cell: &str) -> Value {
        let t = cell.trim();
        if t.is_empty()
            || t.eq_ignore_ascii_case("NA")
            || t.eq_ignore_ascii_case("N/A")
            || t.eq_ignore_ascii_case("null")
        {
            Value::Null
        } else if let Ok(n) = t.parse::<f64>() {
            if n.is_finite() {
                Value::Number(n)
            } else {
                Value::Null
            }
        } else {
            Value::Text(t.to_string())
        }
    }

    /// EXTRACT: phân tích CSV thành [`Table`] dạng cột + báo cáo cách ly [`ExtractReport`].
    pub fn extract_csv(lines: &[&str]) -> Result<(Table, ExtractReport), DataError> {
        let mut it = lines.iter().enumerate();
        let (_, header) = it.next().ok_or(DataError::EmptyInput)?;
        let header_cells = split_csv_line(header).map_err(|msg| DataError::CsvParseError {
            line: 1,
            message: msg,
        })?;
        let col_count = header_cells.len();
        if col_count == 0 || header_cells.iter().any(|c| c.is_empty()) {
            return Err(DataError::InvalidSchema(
                "tiêu đề CSV rỗng hoặc có tên cột trống",
            ));
        }

        let mut report = ExtractReport::default();
        let mut parsed_rows: Vec<Vec<Value>> = Vec::new();
        let mut col_has_text = vec![false; col_count];

        for (idx, &raw_line) in it {
            let line_number = idx + 1;
            if raw_line.trim().is_empty() {
                report.skipped_blank += 1;
                continue;
            }
            report.total_data_lines += 1;
            let cells = match split_csv_line(raw_line) {
                Ok(c) => c,
                Err(reason) => {
                    report.quarantined.push(QuarantinedRow {
                        line_number,
                        raw: raw_line.to_string(),
                        reason,
                    });
                    continue;
                }
            };
            if cells.len() != col_count {
                report.quarantined.push(QuarantinedRow {
                    line_number,
                    raw: raw_line.to_string(),
                    reason: "lệch số cột so với tiêu đề",
                });
                continue;
            }
            let values: Vec<Value> = cells
                .into_iter()
                .enumerate()
                .map(|(col_i, cell)| {
                    let v = infer_value(&cell);
                    if matches!(v, Value::Text(_)) {
                        col_has_text[col_i] = true;
                    }
                    v
                })
                .collect();
            parsed_rows.push(values);
        }

        report.accepted_rows = parsed_rows.len();
        let mut columns = Vec::with_capacity(col_count);
        for (col_i, &is_text) in col_has_text.iter().enumerate() {
            if is_text {
                let mut col = TextColumn::with_capacity(parsed_rows.len(), 12);
                for row in &parsed_rows {
                    match &row[col_i] {
                        Value::Text(s) => col.push(Some(s)),
                        Value::Number(n) => col.push(Some(&n.to_string())),
                        Value::Null => col.push(None),
                    }
                }
                columns.push(Column::Text(col));
            } else {
                let mut col = NumericColumn::with_capacity(parsed_rows.len());
                for row in &parsed_rows {
                    match row[col_i] {
                        Value::Number(n) => col.push(Some(n)),
                        _ => col.push(None),
                    }
                }
                columns.push(Column::Number(col));
            }
        }

        let table = Table::from_columns(header_cells, columns)?;
        Ok((table, report))
    }
}

pub mod agg {
    use std::collections::HashMap;

    use crate::columnar::{Column, Table};
    use crate::error::DataError;

    /// Vị nhóm tích 4 thành phần `(count, sum, min, max)` — nền tảng đại số của `GROUP BY`.
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct StatsMonoid {
        pub count: usize,
        pub sum: f64,
        pub min: f64,
        pub max: f64,
    }

    impl StatsMonoid {
        /// Phần tử đơn vị (*identity*) cho phép gộp vị nhóm.
        pub fn identity() -> Self {
            Self {
                count: 0,
                sum: 0.0,
                min: f64::INFINITY,
                max: f64::NEG_INFINITY,
            }
        }

        /// Đưa một giá trị số đơn lẻ vào vị nhóm.
        pub fn singleton(value: f64) -> Self {
            if !value.is_finite() {
                return Self::identity();
            }
            Self {
                count: 1,
                sum: value,
                min: value,
                max: value,
            }
        }

        /// Phép gộp kết hợp (*associative combine*), mở đường cho phân mảnh và chạy song song.
        pub fn combine(&self, other: &Self) -> Self {
            if self.count == 0 {
                return *other;
            }
            if other.count == 0 {
                return *self;
            }
            Self {
                count: self.count + other.count,
                sum: self.sum + other.sum,
                min: self.min.min(other.min),
                max: self.max.max(other.max),
            }
        }

        pub fn mean(&self) -> Option<f64> {
            (self.count > 0).then(|| self.sum / self.count as f64)
        }
    }

    /// Kết quả tổng hợp cho một khóa nhóm.
    #[derive(Debug, Clone, PartialEq)]
    pub struct GroupResult {
        pub key: String,
        pub count: usize,
        pub sum: f64,
        pub mean: f64,
        pub min: f64,
        pub max: f64,
    }

    /// Minh họa gộp vị nhóm theo từng phân mảnh (Map-Reduce) cho một lát cắt số thực.
    pub fn chunked_monoid_reduce(values: &[f64], chunk_size: usize) -> StatsMonoid {
        let step = chunk_size.max(1);
        values
            .chunks(step)
            .map(|chunk| {
                chunk.iter().fold(StatsMonoid::identity(), |acc, &x| {
                    acc.combine(&StatsMonoid::singleton(x))
                })
            })
            .fold(StatsMonoid::identity(), |acc, part| acc.combine(&part))
    }

    impl Table {
        /// `GROUP BY by`, tính `(count, sum, mean, min, max)` trên cột số `on` bằng [`StatsMonoid`].
        pub fn group_and_aggregate(
            &self,
            by: &str,
            on: &str,
        ) -> Result<Vec<GroupResult>, DataError> {
            let by_idx = self
                .column_index(by)
                .ok_or_else(|| DataError::ColumnNotFound(by.to_string()))?;
            let on_idx = self
                .column_index(on)
                .ok_or_else(|| DataError::ColumnNotFound(on.to_string()))?;
            let on_col = match &self.columns[on_idx] {
                Column::Number(c) => c,
                Column::Text(_) => {
                    return Err(DataError::TypeMismatch {
                        column: on.to_string(),
                        expected: "Number",
                        found: "Text",
                    });
                }
            };

            let mut acc: HashMap<String, StatsMonoid> = HashMap::new();
            for row in 0..self.num_rows() {
                let Some(val) = on_col.get(row) else {
                    continue;
                };
                let key = match &self.columns[by_idx] {
                    Column::Text(c) => c.get(row).unwrap_or("(thiếu)").to_string(),
                    Column::Number(c) => c
                        .get(row)
                        .map_or_else(|| "(thiếu)".to_string(), |n| n.to_string()),
                };
                let entry = acc.entry(key).or_insert_with(StatsMonoid::identity);
                *entry = entry.combine(&StatsMonoid::singleton(val));
            }

            let mut result: Vec<GroupResult> = acc
                .into_iter()
                .filter_map(|(key, stats)| {
                    let mean = stats.mean()?;
                    Some(GroupResult {
                        key,
                        count: stats.count,
                        sum: stats.sum,
                        mean,
                        min: stats.min,
                        max: stats.max,
                    })
                })
                .collect();
            result.sort_by(|a, b| b.sum.total_cmp(&a.sum).then_with(|| a.key.cmp(&b.key)));
            Ok(result)
        }
    }
}

pub mod timeseries {
    use crate::error::DataError;

    /// Trung bình trượt cổ điển bằng `slice::windows(w)`: độ phức tạp `O(n * w)`.
    pub fn moving_average(data: &[f64], w: usize) -> Vec<f64> {
        if w == 0 || data.len() < w {
            return Vec::new();
        }
        data.windows(w)
            .map(|window| window.iter().sum::<f64>() / w as f64)
            .collect()
    }

    /// Bộ tính trung bình trượt luồng dữ liệu với bộ nhớ `O(w)` và chi phí `O(1)` mỗi bước.
    ///
    /// Tự động đồng bộ lại tổng chạy mỗi `1024` bước để chặn tích lũy sai số làm tròn IEEE-754.
    #[derive(Debug, Clone)]
    pub struct StreamingMovingAverage {
        ring: Vec<f64>,
        head: usize,
        filled: usize,
        running_sum: f64,
        steps: usize,
    }

    impl StreamingMovingAverage {
        pub fn new(window: usize) -> Result<Self, DataError> {
            if window == 0 {
                return Err(DataError::InvalidParameter(
                    "kích thước cửa sổ trượt phải lớn hơn 0",
                ));
            }
            Ok(Self {
                ring: vec![0.0; window],
                head: 0,
                filled: 0,
                running_sum: 0.0,
                steps: 0,
            })
        }

        pub fn window_size(&self) -> usize {
            self.ring.len()
        }

        /// Đẩy một mẫu mới vào luồng; trả về `Some(avg)` ngay khi cửa sổ đã đủ `w` phần tử.
        pub fn push(&mut self, value: f64) -> Option<f64> {
            let w = self.ring.len();
            if self.filled < w {
                self.ring[self.head] = value;
                self.running_sum += value;
                self.filled += 1;
                self.head = (self.head + 1) % w;
            } else {
                let evicted = self.ring[self.head];
                self.ring[self.head] = value;
                self.running_sum += value - evicted;
                self.head = (self.head + 1) % w;
            }
            self.steps += 1;
            if self.steps.is_multiple_of(1024) && self.filled == w {
                self.running_sum = self.ring.iter().sum();
            }
            self.current_avg()
        }

        pub fn current_avg(&self) -> Option<f64> {
            (self.filled == self.ring.len()).then(|| self.running_sum / self.ring.len() as f64)
        }
    }

    /// Trung bình trượt lũy thừa (EMA) với hệ số làm mượt `alpha` trong `(0, 1]`.
    pub fn exponential_moving_average(data: &[f64], alpha: f64) -> Result<Vec<f64>, DataError> {
        if !alpha.is_finite() || alpha <= 0.0 || alpha > 1.0 {
            return Err(DataError::InvalidParameter(
                "alpha của EMA phải nằm trong khoảng (0.0, 1.0]",
            ));
        }
        if data.is_empty() {
            return Ok(Vec::new());
        }
        let mut out = Vec::with_capacity(data.len());
        let mut prev = data[0];
        out.push(prev);
        for &x in &data[1..] {
            prev = alpha * x + (1.0 - alpha) * prev;
            out.push(prev);
        }
        Ok(out)
    }

    /// Phát hiện bất thường bằng Z-score (`|x - mean| > threshold * std_dev`).
    ///
    /// Minh họa bẫy thống kê: một điểm cực đại tự làm phồng `std_dev` và có thể tự che khuất chính nó.
    pub fn detect_anomalies_zscore(data: &[f64], threshold: f64) -> Vec<usize> {
        let finite: Vec<f64> = data.iter().copied().filter(|x| x.is_finite()).collect();
        if finite.is_empty() || !threshold.is_finite() || threshold < 0.0 {
            return Vec::new();
        }
        let n = finite.len() as f64;
        let mean = finite.iter().sum::<f64>() / n;
        let variance = finite.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n;
        let std_dev = variance.sqrt();
        if std_dev == 0.0 {
            return Vec::new();
        }
        data.iter()
            .enumerate()
            .filter(|&(_, &x)| x.is_finite() && (x - mean).abs() > threshold * std_dev)
            .map(|(i, _)| i)
            .collect()
    }

    /// Tính trung vị bền vững (bỏ qua giá trị `NaN`/`±inf`), trả `None` nếu không có số hữu hạn.
    pub fn median(values: &[f64]) -> Option<f64> {
        let mut finite: Vec<f64> = values.iter().copied().filter(|x| x.is_finite()).collect();
        if finite.is_empty() {
            return None;
        }
        finite.sort_by(|a, b| a.total_cmp(b));
        let n = finite.len();
        Some(if n % 2 == 1 {
            finite[n / 2]
        } else {
            (finite[n / 2 - 1] + finite[n / 2]) / 2.0
        })
    }

    /// Phát hiện bất thường bền vững bằng **Trung vị + MAD** (*Median Absolute Deviation*).
    ///
    /// Hệ số chuẩn hóa phân phối chuẩn: `1.4826 * MAD`. Khi hơn một nửa mẫu giống hệt nhau
    /// làm `MAD == 0.0`, hàm chuyển sang ước lượng `1.253314 * MeanAD` (chuẩn Iglewicz & Hoaglin)
    /// để không bỏ lọt điểm đột biến trên nền phẳng.
    pub fn detect_anomalies_mad(data: &[f64], threshold: f64) -> Vec<usize> {
        if !threshold.is_finite() || threshold < 0.0 {
            return Vec::new();
        }
        let Some(med) = median(data) else {
            return Vec::new();
        };
        let abs_devs: Vec<f64> = data
            .iter()
            .copied()
            .filter(|x| x.is_finite())
            .map(|x| (x - med).abs())
            .collect();
        let mad = median(&abs_devs).unwrap_or(0.0);
        let scale = if mad > 0.0 {
            1.4826 * mad
        } else {
            let mean_ad = abs_devs.iter().sum::<f64>() / abs_devs.len() as f64;
            if mean_ad == 0.0 {
                return Vec::new();
            }
            1.253_314 * mean_ad
        };
        data.iter()
            .enumerate()
            .filter(|&(_, &x)| x.is_finite() && (x - med).abs() / scale > threshold)
            .map(|(i, _)| i)
            .collect()
    }
}

pub mod join {
    use std::collections::HashMap;

    use crate::columnar::{Column, NumericColumn, Table, TextColumn};
    use crate::error::DataError;

    /// Chế độ phép nối băm.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum JoinKind {
        Inner,
        Left,
    }

    /// Khóa băm mượn trực tiếp từ cột mà không cấp phát `String` phụ cho từng hàng.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    enum JoinKey<'a> {
        Number(u64),
        Text(&'a str),
    }

    fn canonical_f64_bits(x: f64) -> Option<u64> {
        if !x.is_finite() {
            return None;
        }
        // Chuẩn hóa `-0.0` và `+0.0` thành cùng một mẫu bit để bảo toàn `-0.0 == 0.0`.
        Some(if x == 0.0 {
            0.0f64.to_bits()
        } else {
            x.to_bits()
        })
    }

    fn key_at<'a>(col: &'a Column, row: usize) -> Option<JoinKey<'a>> {
        match col {
            Column::Number(c) => c.get(row).and_then(canonical_f64_bits).map(JoinKey::Number),
            Column::Text(c) => c.get(row).map(JoinKey::Text),
        }
    }

    /// Phép nối băm (*Hash Join*) O(N + M) xử lý đúng ngữ nghĩa `NULL != NULL` của SQL.
    pub fn hash_join(
        left: &Table,
        right: &Table,
        key: &str,
        kind: JoinKind,
    ) -> Result<Table, DataError> {
        let left_key_idx = left
            .column_index(key)
            .ok_or_else(|| DataError::ColumnNotFound(key.to_string()))?;
        let right_key_idx = right
            .column_index(key)
            .ok_or_else(|| DataError::ColumnNotFound(key.to_string()))?;

        let left_type = left.columns[left_key_idx].col_type();
        let right_type = right.columns[right_key_idx].col_type();
        if left_type != right_type {
            return Err(DataError::TypeMismatch {
                column: key.to_string(),
                expected: left_type.label(),
                found: right_type.label(),
            });
        }

        // Pha Build: lập chỉ mục băm trên bảng phải bằng khóa mượn (0 cấp phát chuỗi khóa).
        let right_key_col = &right.columns[right_key_idx];
        let mut index: HashMap<JoinKey<'_>, Vec<usize>> = HashMap::new();
        for r_row in 0..right.num_rows() {
            if let Some(k) = key_at(right_key_col, r_row) {
                index.entry(k).or_default().push(r_row);
            }
        }

        // Pha Probe: thu thập cặp chỉ số `(left_row, Option<right_row>)` trước khi gom cột.
        let left_key_col = &left.columns[left_key_idx];
        let mut pairs: Vec<(usize, Option<usize>)> = Vec::new();
        for l_row in 0..left.num_rows() {
            let matched = key_at(left_key_col, l_row).and_then(|k| index.get(&k));
            match (matched, kind) {
                (Some(r_rows), _) => {
                    for &r_row in r_rows {
                        pairs.push((l_row, Some(r_row)));
                    }
                }
                (None, JoinKind::Inner) => {}
                (None, JoinKind::Left) => {
                    pairs.push((l_row, None));
                }
            }
        }

        // Vật chất hóa kết quả trực tiếp theo từng cột liên tục.
        let mut out_names = left.column_names.clone();
        let mut right_keep_indices = Vec::new();
        for (i, name) in right.column_names.iter().enumerate() {
            if i != right_key_idx {
                out_names.push(format!("{name}_right"));
                right_keep_indices.push(i);
            }
        }

        let left_indices: Vec<usize> = pairs.iter().map(|&(l, _)| l).collect();
        let mut out_cols: Vec<Column> = left
            .columns
            .iter()
            .map(|col| col.gather(&left_indices))
            .collect();

        for r_col_idx in right_keep_indices {
            let src = &right.columns[r_col_idx];
            let built = match src {
                Column::Number(num_col) => {
                    let mut c = NumericColumn::with_capacity(pairs.len());
                    for &(_, opt_r) in &pairs {
                        c.push(opt_r.and_then(|r| num_col.get(r)));
                    }
                    Column::Number(c)
                }
                Column::Text(txt_col) => {
                    let mut c = TextColumn::with_capacity(pairs.len(), 8);
                    for &(_, opt_r) in &pairs {
                        c.push(opt_r.and_then(|r| txt_col.get(r)));
                    }
                    Column::Text(c)
                }
            };
            out_cols.push(built);
        }

        Table::from_columns(out_names, out_cols)
    }

    pub fn inner_join(left: &Table, right: &Table, key: &str) -> Result<Table, DataError> {
        hash_join(left, right, key, JoinKind::Inner)
    }

    pub fn left_join(left: &Table, right: &Table, key: &str) -> Result<Table, DataError> {
        hash_join(left, right, key, JoinKind::Left)
    }
}

fn main() -> Result<(), DataError> {
    println!("═══════════════════════════════════════════════════════════════");
    println!("   KỸ NGHỆ DỮ LIỆU DẠNG CỘT: EXTRACT → TRANSFORM → ANALYZE     ");
    println!("═══════════════════════════════════════════════════════════════");

    let csv = vec![
        "date,region,units,revenue",
        "2026-01,Hà Nội,10,1500",
        "2026-01,\"TP.HCM, Q1\",11,2200",
        "dòng hỏng thiếu cột",
        "2026-01,\"lỗi ngoặc chưa đóng,100",
        "",
        "2026-01,Hà Nội,8,800",
        "2026-02,\"TP.HCM, Q1\",5,NA",
        "2026-02,Hà Nội,12,1200",
        "2026-02,Đà Nẵng,6,600",
    ];
    let (mut table, report) = extract_csv(&csv)?;
    println!(
        "\n1. EXTRACT: {} dòng hợp lệ | {} dòng trống | {} dòng cách ly",
        report.accepted_rows,
        report.skipped_blank,
        report.quarantined.len()
    );
    for q in &report.quarantined {
        println!(
            "   [Cách ly dòng {}] {} ({})",
            q.line_number, q.reason, q.raw
        );
    }

    // Minh họa nén từ điển cho cột ít giá trị phân biệt (6 hàng vs lô 300 hàng lặp)
    if let Some(Column::Text(region_col)) = table.column("region") {
        let dict_small = DictionaryColumn::from_text_column(region_col);
        let mut large_col = TextColumn::with_capacity(300, 12);
        for i in 0..300 {
            large_col.push(region_col.get(i % region_col.len()));
        }
        let dict_large = DictionaryColumn::from_text_column(&large_col);
        println!(
            "   Nén từ điển 'region': 6 hàng ({}B -> {}B) | 300 hàng ({}B -> {}B, {} giá trị)",
            region_col.heap_bytes(),
            dict_small.heap_bytes(),
            large_col.heap_bytes(),
            dict_large.heap_bytes(),
            dict_large.unique_count()
        );
    }

    let filled = table.fill_missing("revenue", 0.0)?;
    table.add_derived_number("unit_price", |row| {
        let rev = row.number("revenue")?;
        let units = row.number("units")?;
        (units > 0.0).then_some(rev / units)
    })?;
    println!(
        "\n2. TRANSFORM: điền {filled} ô Null, thêm cột 'unit_price' (tổng Heap bảng: {}B)",
        table.total_heap_bytes()
    );

    println!("\n3. ANALYZE: GROUP BY region, tổng hợp revenue bằng StatsMonoid");
    for r in table.group_and_aggregate("region", "revenue")? {
        println!(
            "   {:<12} | {} bản ghi | tổng {:>6.0} | TB {:>6.1} | [{:.0}–{:.0}]",
            r.key, r.count, r.sum, r.mean, r.min, r.max
        );
    }
    if let Some(Column::Number(rev_col)) = table.column("revenue") {
        let monoid_total = chunked_monoid_reduce(rev_col.raw_values(), 2);
        println!(
            "   Kiểm chứng Product Monoid phân mảnh: sum={:.0}, count={}",
            monoid_total.sum, monoid_total.count
        );
    }

    let projected = table.project(&["region", "revenue"])?;
    let big = projected.filter(|row| row.number("revenue").is_some_and(|x| x > 1000.0));
    let sorted = big.sort_by_number("revenue", true)?;
    println!(
        "\n4. PROJECTION + FILTER + SORT: {} hàng doanh thu > 1000 (cao nhất: {:?})",
        sorted.num_rows(),
        sorted.row_view(0).and_then(|v| v.value("region"))
    );

    println!("\n5. CHUỖI THỜI GIAN: SMA, Streaming O(1), EMA & MAD vs Z-score");
    let series = [10.0, 10.0, 10.0, 100.0, 10.0];
    let mut stream = StreamingMovingAverage::new(3)?;
    let streamed: Vec<f64> = series.iter().filter_map(|&x| stream.push(x)).collect();
    let batch_sma = moving_average(&series, 3);
    println!("   SMA(w=3) batch={batch_sma:?} | stream={streamed:?}");
    let ema = exponential_moving_average(&series, 0.5)?;
    println!("   EMA(alpha=0.5)={ema:?}");
    println!(
        "   Trung vị={:?} | Z-score(>2σ)={:?} (bị che!) | MAD(>2)={:?}",
        median(&series),
        detect_anomalies_zscore(&series, 2.0),
        detect_anomalies_mad(&series, 2.0)
    );

    println!("\n6. HASH JOIN: ghép doanh thu với dân số (Inner vs Left Join)");
    let mut pop = Table::new(&[
        ("region", ColumnType::Text),
        ("population_m", ColumnType::Number),
    ])?;
    pop.add_row(vec![Value::Text("Hà Nội".into()), Value::Number(8.4)])?;
    pop.add_row(vec![Value::Text("TP.HCM, Q1".into()), Value::Number(0.2)])?;

    let inner = inner_join(&table, &pop, "region")?;
    let left = left_join(&table, &pop, "region")?;
    println!(
        "   Inner join: {} hàng | Left join: {} hàng (giữ cả Đà Nẵng với Null)",
        inner.num_rows(),
        left.num_rows()
    );

    // Chạm nhanh các biến thể lỗi để chứng minh thông điệp lỗi tường minh
    let sample_err = Table::new(&[])
        .err()
        .map(|e| e.to_string())
        .unwrap_or_default();
    let _ = DataError::RowLengthMismatch {
        column: "x".into(),
        expected: 1,
        found: 0,
    };
    let _ = DataError::RowWidthMismatch {
        expected: 2,
        found: 1,
    };
    println!("   Kiểm tra chẩn đoán lỗi mẫu: {sample_err}");
    println!("\n═══════════════════════════════════════════════════════════════");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_table() -> Table {
        let csv = vec![
            "region,revenue",
            "A,100",
            "B,200",
            "A,50",
            "C,NA",
            "A,30",
            "B,80",
        ];
        extract_csv(&csv).unwrap().0
    }

    #[test]
    fn test_01_validity_bitmap_crosses_word_boundary_and_tracks_null_count() {
        let mut bm = ValidityBitmap::with_capacity(130);
        for i in 0..130 {
            bm.push(i % 5 != 0);
        }
        assert_eq!(bm.len(), 130);
        assert_eq!(bm.null_count(), 26);
        assert!(bm.has_nulls());
        assert!(!bm.is_valid(0));
        assert!(bm.is_valid(1));
        assert!(!bm.is_valid(65));
        assert!(bm.is_valid(66));
        assert!(!bm.is_valid(130)); // ngoài biên

        bm.set_valid(0, true);
        assert_eq!(bm.null_count(), 25);
        bm.set_valid(1, false);
        assert_eq!(bm.null_count(), 26);

        let gathered = bm.gather(&[0, 1, 65]);
        assert_eq!(gathered.len(), 3);
        assert_eq!(gathered.null_count(), 2);
    }

    #[test]
    fn test_02_numeric_column_normalizes_nan_and_inf_to_null() {
        let mut col = NumericColumn::new();
        col.push(Some(10.0));
        col.push(Some(f64::NAN));
        col.push(Some(f64::INFINITY));
        col.push(Some(f64::NEG_INFINITY));
        col.push(None);
        col.push(Some(20.0));

        assert_eq!(col.len(), 6);
        assert_eq!(col.null_count(), 4);
        assert_eq!(col.get(0), Some(10.0));
        assert_eq!(col.get(1), None);
        assert_eq!(col.get(2), None);
        assert_eq!(col.get(3), None);
        assert_eq!(col.get(4), None);
        assert_eq!(col.get(5), Some(20.0));
        assert_eq!(col.sum(), 30.0);
    }

    #[test]
    fn test_03_numeric_column_4lane_fast_path_matches_scalar_sum() {
        let mut col = NumericColumn::with_capacity(103);
        let mut expected = 0.0;
        for i in 1..=103 {
            let v = i as f64 * 0.5;
            col.push(Some(v));
            expected += v;
        }
        assert!(!col.validity().has_nulls());
        assert!((col.sum() - expected).abs() < 1e-10);
    }

    #[test]
    fn test_04_text_column_contiguous_buffer_preserves_utf8_and_empty_vs_null() {
        let mut col = TextColumn::new();
        col.push(Some("Hà Nội"));
        col.push(Some("")); // chuỗi rỗng KHÁC Null
        col.push(None);
        col.push(Some("TP.HCM"));

        assert_eq!(col.len(), 4);
        assert_eq!(col.null_count(), 1);
        assert_eq!(col.get(0), Some("Hà Nội"));
        assert_eq!(col.get(1), Some(""));
        assert_eq!(col.get(2), None);
        assert_eq!(col.get(3), Some("TP.HCM"));
    }

    #[test]
    fn test_05_dictionary_column_compresses_repeated_strings_accurately() {
        let mut col = TextColumn::new();
        for i in 0..100 {
            if i % 10 == 0 {
                col.push(None);
            } else {
                col.push(Some(["Hà Nội", "TP.HCM", "Đà Nẵng"][i % 3]));
            }
        }
        let dict = DictionaryColumn::from_text_column(&col);
        assert_eq!(dict.len(), 100);
        assert_eq!(dict.unique_count(), 3);
        for i in 0..100 {
            assert_eq!(dict.get(i), col.get(i));
        }
        assert!(dict.heap_bytes() < col.heap_bytes());
    }

    #[test]
    fn test_06_table_schema_validation_rejects_empty_blank_and_duplicate() {
        assert!(matches!(Table::new(&[]), Err(DataError::InvalidSchema(_))));
        assert!(matches!(
            Table::new(&[(" ", ColumnType::Number)]),
            Err(DataError::InvalidSchema(_))
        ));
        assert!(matches!(
            Table::new(&[("id", ColumnType::Number), ("id", ColumnType::Text)]),
            Err(DataError::InvalidSchema(_))
        ));
    }

    #[test]
    fn test_07_table_add_row_is_atomic_on_width_and_type_error() {
        let mut t = Table::new(&[("id", ColumnType::Number), ("name", ColumnType::Text)]).unwrap();
        t.add_row(vec![Value::Number(1.0), Value::Text("An".into())])
            .unwrap();

        let width_err = t.add_row(vec![Value::Number(2.0)]).unwrap_err();
        assert!(matches!(
            width_err,
            DataError::RowWidthMismatch {
                expected: 2,
                found: 1
            }
        ));

        // Cột 0 đúng kiểu, cột 1 sai kiểu -> KHÔNG được đẩy một nửa vào cột 0!
        let type_err = t
            .add_row(vec![Value::Number(2.0), Value::Number(99.0)])
            .unwrap_err();
        assert!(matches!(type_err, DataError::TypeMismatch { .. }));
        assert_eq!(t.num_rows(), 1);
        assert_eq!(t.columns[0].len(), 1);
        assert_eq!(t.columns[1].len(), 1);
    }

    #[test]
    fn test_08_extract_csv_handles_quotes_quarantines_bad_rows_and_infers_schema() {
        let csv = vec![
            "city,revenue",
            "\"TP.HCM, Quận 1\",1500",
            "\"Hà Nội \"\"Cổ\"\"\",800",
            "chỉ_có_một_cột",
            "\"dấu ngoặc mở chưa đóng,900",
            "   ",
            "Đà Nẵng,NaN",
        ];
        let (table, report) = extract_csv(&csv).unwrap();
        assert_eq!(report.accepted_rows, 3);
        assert_eq!(report.skipped_blank, 1);
        assert_eq!(report.quarantined.len(), 2);
        assert_eq!(table.columns[0].col_type(), ColumnType::Text);
        assert_eq!(table.columns[1].col_type(), ColumnType::Number);
        assert_eq!(
            table.get(0, "city"),
            Some(Value::Text("TP.HCM, Quận 1".into()))
        );
        assert_eq!(
            table.get(1, "city"),
            Some(Value::Text("Hà Nội \"Cổ\"".into()))
        );
        assert_eq!(table.get(2, "revenue"), Some(Value::Null));
    }

    #[test]
    fn test_09_extract_csv_empty_input_returns_error() {
        assert_eq!(extract_csv(&[]).unwrap_err(), DataError::EmptyInput);
    }

    #[test]
    fn test_10_type_inference_distinguishes_nulls_numbers_and_text() {
        assert_eq!(infer_value("42"), Value::Number(42.0));
        assert_eq!(infer_value(" -2.5 "), Value::Number(-2.5));
        assert_eq!(infer_value("NaN"), Value::Null);
        assert_eq!(infer_value("inf"), Value::Null);
        assert_eq!(infer_value("NA"), Value::Null);
        assert_eq!(infer_value("N/A"), Value::Null);
        assert_eq!(infer_value("null"), Value::Null);
        assert_eq!(infer_value(""), Value::Null);
        assert_eq!(infer_value("Hà Nội"), Value::Text("Hà Nội".into()));
    }

    #[test]
    fn test_11_projection_selects_columns_and_rejects_unknown_or_duplicate() {
        let t = sample_table();
        let proj = t.project(&["revenue"]).unwrap();
        assert_eq!(proj.num_cols(), 1);
        assert_eq!(proj.num_rows(), t.num_rows());
        assert!(matches!(
            t.project(&["missing"]),
            Err(DataError::ColumnNotFound(_))
        ));
        assert!(matches!(
            t.project(&["revenue", "revenue"]),
            Err(DataError::InvalidSchema(_))
        ));
    }

    #[test]
    fn test_12_filter_and_derived_column_and_fill_missing() {
        let mut t = sample_table();
        assert_eq!(t.fill_missing("revenue", 0.0).unwrap(), 1);
        assert_eq!(t.columns[1].null_count(), 0);
        assert!(matches!(
            t.fill_missing("region", 0.0),
            Err(DataError::TypeMismatch { .. })
        ));

        t.add_derived_number("doubled", |r| r.number("revenue").map(|x| x * 2.0))
            .unwrap();
        let big = t.filter(|r| r.number("doubled").is_some_and(|x| x >= 200.0));
        assert_eq!(big.num_rows(), 2); // 100->200, 200->400
    }

    #[test]
    fn test_13_stats_monoid_satisfies_identity_and_associativity_laws() {
        let id = StatsMonoid::identity();
        let a = StatsMonoid::singleton(10.0);
        let b = StatsMonoid::singleton(25.0);
        let c = StatsMonoid::singleton(-5.0);

        assert_eq!(id.combine(&a), a);
        assert_eq!(a.combine(&id), a);
        assert_eq!(a.combine(&b).combine(&c), a.combine(&b.combine(&c)));

        let merged = chunked_monoid_reduce(&[10.0, 25.0, -5.0, f64::NAN, 30.0], 2);
        assert_eq!(merged.count, 4);
        assert_eq!(merged.sum, 60.0);
        assert_eq!(merged.min, -5.0);
        assert_eq!(merged.max, 30.0);
        assert_eq!(merged.mean(), Some(15.0));
    }

    #[test]
    fn test_14_group_by_aggregates_deterministically_and_ignores_nulls() {
        let t = sample_table();
        let r = t.group_and_aggregate("region", "revenue").unwrap();
        assert_eq!(r.len(), 2); // C chỉ có NA -> bỏ qua
        assert_eq!(r[0].key, "B"); // tổng 280 > 180
        assert_eq!(r[0].sum, 280.0);
        assert_eq!(r[1].key, "A");
        assert_eq!(r[1].count, 3);
        assert_eq!(r[1].sum, 180.0);
        assert_eq!(r[1].mean, 60.0);
        assert_eq!(r[1].min, 30.0);
        assert_eq!(r[1].max, 100.0);
    }

    #[test]
    fn test_15_group_by_rejects_missing_or_non_numeric_target_column() {
        let t = sample_table();
        assert!(matches!(
            t.group_and_aggregate("region", "region"),
            Err(DataError::TypeMismatch { .. })
        ));
        assert!(matches!(
            t.group_and_aggregate("missing", "revenue"),
            Err(DataError::ColumnNotFound(_))
        ));
    }

    #[test]
    fn test_16_moving_average_and_streaming_sma_agree() {
        let data = [1.0, 2.0, 3.0, 4.0, 10.0, 2.0];
        let batch = moving_average(&data, 3);
        let mut stream = StreamingMovingAverage::new(3).unwrap();
        assert_eq!(stream.window_size(), 3);
        let streamed: Vec<f64> = data.iter().filter_map(|&x| stream.push(x)).collect();
        assert_eq!(batch.len(), streamed.len());
        for (a, b) in batch.iter().zip(streamed.iter()) {
            assert!((a - b).abs() < 1e-12);
        }
        assert!(moving_average(&[1.0], 3).is_empty());
        assert!(moving_average(&[1.0, 2.0], 0).is_empty());
        assert!(matches!(
            StreamingMovingAverage::new(0),
            Err(DataError::InvalidParameter(_))
        ));
    }

    #[test]
    fn test_17_ema_computes_recurrence_and_validates_alpha() {
        assert!(exponential_moving_average(&[1.0], 0.0).is_err());
        assert!(exponential_moving_average(&[1.0], 1.5).is_err());
        assert!(exponential_moving_average(&[1.0], f64::NAN).is_err());
        assert!(exponential_moving_average(&[], 0.5).unwrap().is_empty());
        let ema = exponential_moving_average(&[10.0, 20.0, 30.0], 0.5).unwrap();
        assert_eq!(ema, vec![10.0, 15.0, 22.5]);
    }

    #[test]
    fn test_18_zscore_masking_trap_vs_mad_robust_detection() {
        // Ở ngưỡng 2.0, Z-score bị chính điểm 100.0 làm phồng sigma nên KHÔNG phát hiện!
        let spiked = [10.0, 10.0, 10.0, 100.0, 10.0];
        assert_eq!(detect_anomalies_zscore(&spiked, 1.5), vec![3]);
        assert!(detect_anomalies_zscore(&spiked, 2.0).is_empty());

        // MAD vẫn tóm gọn chỉ số 3 ở cả ngưỡng 2.0 lẫn 3.5!
        assert_eq!(detect_anomalies_mad(&spiked, 2.0), vec![3]);
        assert_eq!(detect_anomalies_mad(&spiked, 3.5), vec![3]);

        // Dãy có biến thiên nền nhẹ + 1 đột biến (MAD > 0)
        let noisy = [10.0, 11.0, 9.0, 10.0, 50.0, 11.0, 10.0];
        assert_eq!(detect_anomalies_mad(&noisy, 3.5), vec![4]);

        // Dãy phẳng hoàn toàn -> không có bất thường
        assert!(detect_anomalies_zscore(&[5.0, 5.0, 5.0], 2.0).is_empty());
        assert!(detect_anomalies_mad(&[5.0, 5.0, 5.0], 2.0).is_empty());
    }

    #[test]
    fn test_19_median_handles_empty_odd_even_and_ignores_nan() {
        assert_eq!(median(&[]), None);
        assert_eq!(median(&[f64::NAN]), None);
        assert_eq!(median(&[1.0, 2.0, 3.0, 4.0, 1000.0]), Some(3.0));
        assert_eq!(median(&[10.0, 2.0, 4.0, 6.0]), Some(5.0));
        assert_eq!(median(&[1.0, f64::NAN, 3.0]), Some(2.0));
    }

    #[test]
    fn test_20_inner_join_supports_one_to_many_and_drops_unmatched() {
        let mut left =
            Table::new(&[("id", ColumnType::Number), ("name", ColumnType::Text)]).unwrap();
        left.add_row(vec![Value::Number(1.0), Value::Text("An".into())])
            .unwrap();
        left.add_row(vec![Value::Number(2.0), Value::Text("Bình".into())])
            .unwrap();
        left.add_row(vec![Value::Number(3.0), Value::Text("Chi".into())])
            .unwrap();

        let mut right =
            Table::new(&[("id", ColumnType::Number), ("tag", ColumnType::Text)]).unwrap();
        right
            .add_row(vec![Value::Number(1.0), Value::Text("VIP".into())])
            .unwrap();
        right
            .add_row(vec![Value::Number(1.0), Value::Text("Sỉ".into())])
            .unwrap();
        right
            .add_row(vec![Value::Number(2.0), Value::Text("Lẻ".into())])
            .unwrap();

        let joined = inner_join(&left, &right, "id").unwrap();
        assert_eq!(joined.num_rows(), 3); // id=1 ra 2 hàng, id=2 ra 1 hàng, id=3 bị loại
        assert_eq!(joined.column_names, ["id", "name", "tag_right"]);
    }

    #[test]
    fn test_21_left_join_preserves_unmatched_left_rows_with_null_padding() {
        let mut cities =
            Table::new(&[("city", ColumnType::Text), ("region", ColumnType::Text)]).unwrap();
        cities
            .add_row(vec![
                Value::Text("Hà Nội".into()),
                Value::Text("Bắc".into()),
            ])
            .unwrap();
        cities
            .add_row(vec![
                Value::Text("Đà Nẵng".into()),
                Value::Text("Trung".into()),
            ])
            .unwrap();

        let mut pop = Table::new(&[
            ("city", ColumnType::Text),
            ("population", ColumnType::Number),
        ])
        .unwrap();
        pop.add_row(vec![Value::Text("Hà Nội".into()), Value::Number(8.4)])
            .unwrap();

        let joined = left_join(&cities, &pop, "city").unwrap();
        assert_eq!(joined.num_rows(), 2);
        assert_eq!(joined.get(0, "population_right"), Some(Value::Number(8.4)));
        assert_eq!(joined.get(1, "city"), Some(Value::Text("Đà Nẵng".into())));
        assert_eq!(joined.get(1, "population_right"), Some(Value::Null));
    }

    #[test]
    fn test_22_hash_join_never_matches_null_and_canonicalizes_negative_zero() {
        let mut left =
            Table::new(&[("id", ColumnType::Number), ("name", ColumnType::Text)]).unwrap();
        left.add_row(vec![Value::Null, Value::Text("Không mã".into())])
            .unwrap();
        left.add_row(vec![Value::Number(-0.0), Value::Text("Số âm không".into())])
            .unwrap();

        let mut right =
            Table::new(&[("id", ColumnType::Number), ("score", ColumnType::Number)]).unwrap();
        right
            .add_row(vec![Value::Null, Value::Number(99.0)])
            .unwrap();
        right
            .add_row(vec![Value::Number(0.0), Value::Number(42.0)])
            .unwrap();

        let inner = inner_join(&left, &right, "id").unwrap();
        assert_eq!(inner.num_rows(), 1); // Null != Null, nhưng -0.0 == 0.0!
        assert_eq!(inner.get(0, "score_right"), Some(Value::Number(42.0)));

        let left_j = left_join(&left, &right, "id").unwrap();
        assert_eq!(left_j.num_rows(), 2);
        assert_eq!(left_j.get(0, "score_right"), Some(Value::Null));
        assert_eq!(left_j.get(1, "score_right"), Some(Value::Number(42.0)));
    }

    #[test]
    fn test_23_hash_join_rejects_missing_key_or_type_mismatch() {
        let t_num = Table::new(&[("id", ColumnType::Number)]).unwrap();
        let t_txt = Table::new(&[("id", ColumnType::Text)]).unwrap();
        assert!(matches!(
            inner_join(&t_num, &t_txt, "id"),
            Err(DataError::TypeMismatch { .. })
        ));
        assert!(matches!(
            inner_join(&t_num, &t_num, "nope"),
            Err(DataError::ColumnNotFound(_))
        ));
    }

    #[test]
    fn test_24_sort_by_number_places_nulls_last_in_both_directions() {
        let t = sample_table(); // revenues: 100, 200, 50, Null, 30, 80
        let asc = t.sort_by_number("revenue", false).unwrap();
        assert_eq!(asc.get(0, "revenue"), Some(Value::Number(30.0)));
        assert_eq!(asc.get(4, "revenue"), Some(Value::Number(200.0)));
        assert_eq!(asc.get(5, "revenue"), Some(Value::Null));

        let desc = t.sort_by_number("revenue", true).unwrap();
        assert_eq!(desc.get(0, "revenue"), Some(Value::Number(200.0)));
        assert_eq!(desc.get(4, "revenue"), Some(Value::Number(30.0)));
        assert_eq!(desc.get(5, "revenue"), Some(Value::Null));
    }
}
