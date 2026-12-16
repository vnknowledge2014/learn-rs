#![forbid(unsafe_code)]

//! Chương 18: Cấu trúc đại số & Luật — Nửa nhóm, Vị nhóm, Nhóm & Kiểm chứng bằng Tính chất.
//!
//! Minh họa kiến trúc đại số thuần `std` theo Rust 2024:
//! - Phân cấp trait: `Semigroup` (kết hợp), `Monoid` (+ phần tử đơn vị), `Group` (+ nghịch đảo).
//! - Newtype `#[repr(transparent)]` giải quyết xung đột đa nghĩa (`E0119`) và quy tắc mồ côi (`E0117`):
//!   `Sum`, `Product`, `Max`, `Min`, `All`, `Any`, `First`, `Last`, `Dual`, `OrderedF64`.
//! - Đại số ghép hợp: vị nhóm tích `(A, B, C, D)`, vị nhóm lồng `BTreeMap<K, V>`,
//!   nửa nhóm không có đơn vị `NonEmptyVec<T>`, `Ordering::then`, và phép chia trung bình chuẩn `MeanSketch`.
//! - Đường ống MapReduce một lượt & song song hóa an toàn (`fold_map`, `combine_tree`, `aggregate_sharded`).
//! - Kiểm chứng luật bằng kiểm thử theo tính chất (Property-Based Testing) kèm bộ thu nhỏ phản ví dụ (Shrinking),
//!   đồng cấu vị nhóm (`verify_homomorphism`), và luật Setoid (`f64::NAN` vs `OrderedF64`).

pub mod algebra {
    use std::cmp::Ordering;
    use std::collections::BTreeMap;
    use std::hash::{Hash, Hasher};

    /// Nửa nhóm (Semigroup): phép gộp đóng kín `compose(self, other) -> Self`
    /// bắt buộc tuân **Luật Kết hợp**: `(a ⊕ b) ⊕ c == a ⊕ (b ⊕ c)`.
    ///
    /// Nhận `self` theo giá trị để tái sử dụng bộ đệm Heap (như `String`, `Vec`) với chi phí bằng không.
    pub trait Semigroup {
        fn compose(self, other: Self) -> Self;
    }

    /// Vị nhóm (Monoid): nửa nhóm có thêm **Phần tử Đơn vị** `empty()`
    /// thỏa mãn `e ⊕ a == a == a ⊕ e`.
    pub trait Monoid: Semigroup + Sized {
        fn empty() -> Self;
    }

    /// Nhóm (Group): vị nhóm mà mọi phần tử đều có **Phần tử Nghịch đảo** `invert()`
    /// thỏa mãn `a ⊕ a⁻¹ == e == a⁻¹ ⊕ a`.
    pub trait Group: Monoid {
        fn invert(self) -> Self;
    }

    /// Hàm gộp tổng quát cho mọi Vị nhóm.
    pub fn combine_all<M: Monoid>(list: impl IntoIterator<Item = M>) -> M {
        list.into_iter().fold(M::empty(), |acc, x| acc.compose(x))
    }

    /// Ánh xạ từng phần tử miền dữ liệu sang Vị nhóm rồi gộp trong một lượt duyệt duy nhất (MapReduce).
    pub fn fold_map<T, M: Monoid>(
        items: impl IntoIterator<Item = T>,
        mut map_fn: impl FnMut(T) -> M,
    ) -> M {
        items
            .into_iter()
            .fold(M::empty(), |acc, item| acc.compose(map_fn(item)))
    }

    /// Gộp theo cây nhị phân cân bằng với độ sâu `O(log N)` thay vì gấp tuần tự `O(N)`.
    /// Chỉ hợp lệ khi `M` thỏa mãn Luật Kết hợp và Luật Đơn vị.
    pub fn combine_tree<M: Monoid + Clone>(slice: &[M]) -> M {
        match slice {
            [] => M::empty(),
            [single] => single.clone(),
            _ => {
                let mid = slice.len() / 2;
                let left = combine_tree(&slice[..mid]);
                let right = combine_tree(&slice[mid..]);
                left.compose(right)
            }
        }
    }

    /// Gộp cho Nửa nhóm thuần túy (không cần phần tử đơn vị): trả `None` nếu luồng rỗng.
    pub fn combine_non_empty<S: Semigroup>(items: impl IntoIterator<Item = S>) -> Option<S> {
        items.into_iter().reduce(|acc, x| acc.compose(x))
    }

    // ------------------------------------------------------------------------
    // Các kiểu dữ liệu chuẩn là Nửa nhóm / Vị nhóm
    // ------------------------------------------------------------------------

    impl Semigroup for String {
        fn compose(mut self, other: Self) -> Self {
            self.push_str(&other);
            self
        }
    }

    impl Monoid for String {
        fn empty() -> Self {
            String::new()
        }
    }

    impl<T> Semigroup for Vec<T> {
        fn compose(mut self, mut other: Self) -> Self {
            self.append(&mut other);
            self
        }
    }

    impl<T> Monoid for Vec<T> {
        fn empty() -> Self {
            Vec::new()
        }
    }

    impl Semigroup for Ordering {
        fn compose(self, other: Self) -> Self {
            self.then(other)
        }
    }

    impl Monoid for Ordering {
        fn empty() -> Self {
            Ordering::Equal
        }
    }

    impl<K: Ord, V: Semigroup> Semigroup for BTreeMap<K, V> {
        fn compose(mut self, other: Self) -> Self {
            for (k, v) in other {
                if let Some(existing) = self.remove(&k) {
                    self.insert(k, existing.compose(v));
                } else {
                    self.insert(k, v);
                }
            }
            self
        }
    }

    impl<K: Ord, V: Semigroup> Monoid for BTreeMap<K, V> {
        fn empty() -> Self {
            BTreeMap::new()
        }
    }

    // ------------------------------------------------------------------------
    // Vị nhóm tích trên Tuple (A, B), (A, B, C), (A, B, C, D)
    // ------------------------------------------------------------------------

    impl<A: Semigroup, B: Semigroup> Semigroup for (A, B) {
        fn compose(self, other: Self) -> Self {
            (self.0.compose(other.0), self.1.compose(other.1))
        }
    }

    impl<A: Monoid, B: Monoid> Monoid for (A, B) {
        fn empty() -> Self {
            (A::empty(), B::empty())
        }
    }

    impl<A: Semigroup, B: Semigroup, C: Semigroup> Semigroup for (A, B, C) {
        fn compose(self, other: Self) -> Self {
            (
                self.0.compose(other.0),
                self.1.compose(other.1),
                self.2.compose(other.2),
            )
        }
    }

    impl<A: Monoid, B: Monoid, C: Monoid> Monoid for (A, B, C) {
        fn empty() -> Self {
            (A::empty(), B::empty(), C::empty())
        }
    }

    impl<A: Semigroup, B: Semigroup, C: Semigroup, D: Semigroup> Semigroup for (A, B, C, D) {
        fn compose(self, other: Self) -> Self {
            (
                self.0.compose(other.0),
                self.1.compose(other.1),
                self.2.compose(other.2),
                self.3.compose(other.3),
            )
        }
    }

    impl<A: Monoid, B: Monoid, C: Monoid, D: Monoid> Monoid for (A, B, C, D) {
        fn empty() -> Self {
            (A::empty(), B::empty(), C::empty(), D::empty())
        }
    }

    // ------------------------------------------------------------------------
    // Kiểu bọc Newtype (`#[repr(transparent)]`) phân tách đa nghĩa đại số
    // ------------------------------------------------------------------------

    /// Vị nhóm & Nhóm cộng số học trên vành `Z / 2^64 Z` (không bao giờ tràn panic).
    #[repr(transparent)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct Sum(pub i64);

    impl Semigroup for Sum {
        fn compose(self, other: Self) -> Self {
            Sum(self.0.wrapping_add(other.0))
        }
    }

    impl Monoid for Sum {
        fn empty() -> Self {
            Sum(0)
        }
    }

    impl Group for Sum {
        fn invert(self) -> Self {
            Sum(self.0.wrapping_neg())
        }
    }

    /// Vị nhóm nhân số học trên vành `Z / 2^64 Z`, phần tử đơn vị là `1`.
    #[repr(transparent)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    pub struct Product(pub i64);

    impl Semigroup for Product {
        fn compose(self, other: Self) -> Self {
            Product(self.0.wrapping_mul(other.0))
        }
    }

    impl Monoid for Product {
        fn empty() -> Self {
            Product(1)
        }
    }

    /// Vị nhóm lấy cực đại, phần tử đơn vị là `i64::MIN`.
    #[repr(transparent)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
    pub struct Max(pub i64);

    impl Semigroup for Max {
        fn compose(self, other: Self) -> Self {
            Max(self.0.max(other.0))
        }
    }

    impl Monoid for Max {
        fn empty() -> Self {
            Max(i64::MIN)
        }
    }

    /// Vị nhóm lấy cực tiểu, phần tử đơn vị là `i64::MAX`.
    #[repr(transparent)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
    pub struct Min(pub i64);

    impl Semigroup for Min {
        fn compose(self, other: Self) -> Self {
            Min(self.0.min(other.0))
        }
    }

    impl Monoid for Min {
        fn empty() -> Self {
            Min(i64::MAX)
        }
    }

    /// Vị nhóm hội logic (`&&`), phần tử đơn vị là `true`.
    #[repr(transparent)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct All(pub bool);

    impl Semigroup for All {
        fn compose(self, other: Self) -> Self {
            All(self.0 && other.0)
        }
    }

    impl Monoid for All {
        fn empty() -> Self {
            All(true)
        }
    }

    /// Vị nhóm tuyển logic (`||`), phần tử đơn vị là `false`.
    #[repr(transparent)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Any(pub bool);

    impl Semigroup for Any {
        fn compose(self, other: Self) -> Self {
            Any(self.0 || other.0)
        }
    }

    impl Monoid for Any {
        fn empty() -> Self {
            Any(false)
        }
    }

    /// Vị nhóm ưu tiên giá trị `Some` đầu tiên (tương ứng `Option::or`).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct First<T>(pub Option<T>);

    impl<T> Semigroup for First<T> {
        fn compose(self, other: Self) -> Self {
            if self.0.is_some() { self } else { other }
        }
    }

    impl<T> Monoid for First<T> {
        fn empty() -> Self {
            First(None)
        }
    }

    /// Vị nhóm ưu tiên giá trị `Some` cuối cùng (hữu ích cho chuỗi ghi đè cấu hình).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Last<T>(pub Option<T>);

    impl<T> Semigroup for Last<T> {
        fn compose(self, other: Self) -> Self {
            if other.0.is_some() { other } else { self }
        }
    }

    impl<T> Monoid for Last<T> {
        fn empty() -> Self {
            Last(None)
        }
    }

    /// Vị nhóm đối ngẫu: đảo ngược thứ tự phép gộp (`Dual(a) ⊕ Dual(b) == Dual(b ⊕ a)`).
    #[repr(transparent)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Dual<T>(pub T);

    impl<T: Semigroup> Semigroup for Dual<T> {
        fn compose(self, other: Self) -> Self {
            Dual(other.0.compose(self.0))
        }
    }

    impl<T: Monoid> Monoid for Dual<T> {
        fn empty() -> Self {
            Dual(T::empty())
        }
    }

    /// Danh sách chắc chắn có ít nhất một phần tử: là **Nửa nhóm** hợp lệ nhưng
    /// **không thể** là Vị nhóm vì không tồn tại phần tử rỗng.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct NonEmptyVec<T> {
        head: T,
        tail: Vec<T>,
    }

    impl<T> NonEmptyVec<T> {
        pub fn new(head: T, tail: Vec<T>) -> Self {
            Self { head, tail }
        }

        pub fn singleton(head: T) -> Self {
            Self {
                head,
                tail: Vec::new(),
            }
        }

        pub fn from_slice(slice: &[T]) -> Option<Self>
        where
            T: Clone,
        {
            let (first, rest) = slice.split_first()?;
            Some(Self {
                head: first.clone(),
                tail: rest.to_vec(),
            })
        }

        pub fn head(&self) -> &T {
            &self.head
        }

        pub fn len(&self) -> usize {
            1 + self.tail.len()
        }

        pub fn is_empty(&self) -> bool {
            false
        }

        pub fn into_vec(self) -> Vec<T> {
            let mut out = Vec::with_capacity(1 + self.tail.len());
            out.push(self.head);
            out.extend(self.tail);
            out
        }
    }

    impl<T> Semigroup for NonEmptyVec<T> {
        fn compose(mut self, mut other: Self) -> Self {
            self.tail.push(other.head);
            self.tail.append(&mut other.tail);
            self
        }
    }

    /// Bộ phác thảo tính trung bình cộng kết hợp được: mang `(tổng i128, số lượng u64)`
    /// trong suốt quá trình MapReduce và chỉ chia ở bước kết sổ cuối cùng.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct MeanSketch {
        pub sum: i128,
        pub count: u64,
    }

    impl MeanSketch {
        pub fn singleton(value: i64) -> Self {
            Self {
                sum: i128::from(value),
                count: 1,
            }
        }

        pub fn mean(&self) -> Option<f64> {
            if self.count == 0 {
                None
            } else {
                Some(self.sum as f64 / self.count as f64)
            }
        }
    }

    impl Semigroup for MeanSketch {
        fn compose(self, other: Self) -> Self {
            Self {
                sum: self.sum + other.sum,
                count: self.count + other.count,
            }
        }
    }

    impl Monoid for MeanSketch {
        fn empty() -> Self {
            Self { sum: 0, count: 0 }
        }
    }

    /// Kiểu bọc số thực loại bỏ `NaN` và chuẩn hóa `-0.0 -> +0.0` tại ranh giới khởi tạo,
    /// nhờ đó khôi phục đủ luật Setoid (`Eq`, `Ord`, `Hash`) để làm khóa `BTreeMap`/`HashMap`.
    #[repr(transparent)]
    #[derive(Debug, Clone, Copy)]
    pub struct OrderedF64(f64);

    impl OrderedF64 {
        pub fn new(value: f64) -> Option<Self> {
            if value.is_nan() {
                None
            } else if value == 0.0 {
                Some(Self(0.0))
            } else {
                Some(Self(value))
            }
        }

        pub fn get(self) -> f64 {
            self.0
        }
    }

    impl PartialEq for OrderedF64 {
        fn eq(&self, other: &Self) -> bool {
            self.0.to_bits() == other.0.to_bits()
        }
    }

    impl Eq for OrderedF64 {}

    impl PartialOrd for OrderedF64 {
        fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
            Some(self.cmp(other))
        }
    }

    impl Ord for OrderedF64 {
        fn cmp(&self, other: &Self) -> Ordering {
            self.0.total_cmp(&other.0)
        }
    }

    impl Hash for OrderedF64 {
        fn hash<H: Hasher>(&self, state: &mut H) {
            self.0.to_bits().hash(state);
        }
    }
}

pub mod telemetry {
    use std::collections::BTreeMap;
    use std::fmt::{self, Display};

    use crate::algebra::{
        Any, Max, MeanSketch, Min, Monoid, Semigroup, Sum, combine_tree, fold_map,
    };

    /// Lỗi miền khi khởi tạo bản ghi nhật ký hoặc chia phân mảnh.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum LogError {
        EmptyPath,
        InvalidStatus(u16),
        NegativeLatency(i64),
        ZeroShardSize,
    }

    impl Display for LogError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::EmptyPath => write!(f, "đường dẫn API không được rỗng"),
                Self::InvalidStatus(code) => {
                    write!(f, "mã trạng thái HTTP {code} nằm ngoài dải 100..=599")
                }
                Self::NegativeLatency(ms) => {
                    write!(f, "độ trễ {ms} ms không được âm")
                }
                Self::ZeroShardSize => {
                    write!(f, "kích thước phân mảnh phải lớn hơn 0")
                }
            }
        }
    }

    impl std::error::Error for LogError {}

    /// Bản ghi truy cập máy chủ từ một phân mảnh (shard).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct AccessRecord {
        pub shard_id: u8,
        pub path: String,
        pub status_code: u16,
        pub latency_ms: i64,
    }

    impl AccessRecord {
        pub fn new(
            shard_id: u8,
            path: impl Into<String>,
            status_code: u16,
            latency_ms: i64,
        ) -> Result<Self, LogError> {
            let trimmed = path.into().trim().to_string();
            if trimmed.is_empty() {
                return Err(LogError::EmptyPath);
            }
            if !(100..=599).contains(&status_code) {
                return Err(LogError::InvalidStatus(status_code));
            }
            if latency_ms < 0 {
                return Err(LogError::NegativeLatency(latency_ms));
            }
            Ok(Self {
                shard_id,
                path: trimmed,
                status_code,
                latency_ms,
            })
        }
    }

    /// Vị nhóm tích 4 thành phần thu thập 4 chỉ số trong một lượt duyệt.
    pub type Stats = (Sum, Max, Min, Any);

    /// Biến một bản ghi thành đóng góp đại số của nó vào `Stats`.
    pub fn to_stats(record: &AccessRecord) -> Stats {
        (
            Sum(record.latency_ms),
            Max(record.latency_ms),
            Min(record.latency_ms),
            Any(record.status_code >= 500),
        )
    }

    /// Chỉ số đầy đủ theo từng tuyến API, bản thân cũng là một Vị nhóm tích.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct EndpointMetrics {
        pub latency: MeanSketch,
        pub slowest_ms: Max,
        pub fastest_ms: Min,
        pub server_errors: Sum,
        pub has_5xx: Any,
    }

    impl EndpointMetrics {
        pub fn from_record(record: &AccessRecord) -> Self {
            let is_5xx = record.status_code >= 500;
            Self {
                latency: MeanSketch::singleton(record.latency_ms),
                slowest_ms: Max(record.latency_ms),
                fastest_ms: Min(record.latency_ms),
                server_errors: Sum(i64::from(is_5xx)),
                has_5xx: Any(is_5xx),
            }
        }
    }

    impl Semigroup for EndpointMetrics {
        fn compose(self, other: Self) -> Self {
            Self {
                latency: self.latency.compose(other.latency),
                slowest_ms: self.slowest_ms.compose(other.slowest_ms),
                fastest_ms: self.fastest_ms.compose(other.fastest_ms),
                server_errors: self.server_errors.compose(other.server_errors),
                has_5xx: self.has_5xx.compose(other.has_5xx),
            }
        }
    }

    impl Monoid for EndpointMetrics {
        fn empty() -> Self {
            Self {
                latency: MeanSketch::empty(),
                slowest_ms: Max::empty(),
                fastest_ms: Min::empty(),
                server_errors: Sum::empty(),
                has_5xx: Any::empty(),
            }
        }
    }

    /// Vị nhóm lồng: bảng ánh xạ tuyến đường -> chỉ số tổng hợp của tuyến đó.
    pub type ClusterReport = BTreeMap<String, EndpointMetrics>;

    pub fn to_cluster_entry(record: &AccessRecord) -> ClusterReport {
        let mut map = BTreeMap::new();
        map.insert(record.path.clone(), EndpointMetrics::from_record(record));
        map
    }

    /// Mô phỏng MapReduce phân mảnh: mỗi mảnh tính độc lập rồi ghép theo cây nhị phân.
    pub fn aggregate_sharded(
        records: &[AccessRecord],
        shard_size: usize,
    ) -> Result<Stats, LogError> {
        if shard_size == 0 {
            return Err(LogError::ZeroShardSize);
        }
        let partials: Vec<Stats> = records
            .chunks(shard_size)
            .map(|chunk| fold_map(chunk, to_stats))
            .collect();
        Ok(combine_tree(&partials))
    }

    /// Tổng hợp theo từng đường dẫn API bằng vị nhóm lồng `BTreeMap<String, EndpointMetrics>`.
    pub fn aggregate_routes_sharded(
        records: &[AccessRecord],
        shard_size: usize,
    ) -> Result<ClusterReport, LogError> {
        if shard_size == 0 {
            return Err(LogError::ZeroShardSize);
        }
        let partials: Vec<ClusterReport> = records
            .chunks(shard_size)
            .map(|chunk| fold_map(chunk, to_cluster_entry))
            .collect();
        Ok(combine_tree(&partials))
    }
}

pub mod laws {
    use std::fmt::{self, Debug, Display};

    use crate::algebra::{Group, Monoid, Semigroup};

    /// Bộ sinh số giả ngẫu nhiên đồng dư tuyến tính (LCG) chuẩn Knuth MMIX 64-bit,
    /// tất định 100% theo `seed` để mọi phản ví dụ tái lập chính xác.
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

        pub fn next_number(&mut self) -> i64 {
            ((self.next_u64() >> 33) as i64) % 1000 - 500
        }

        pub fn next_bool(&mut self) -> bool {
            (self.next_u64() >> 63) == 1
        }

        pub fn next_ascii_string(&mut self, max_len: usize) -> String {
            let len = if max_len == 0 {
                0
            } else {
                (self.next_u64() as usize) % (max_len + 1)
            };
            let mut s = String::with_capacity(len);
            for _ in 0..len {
                let ch = b'a' + (self.next_u64() % 26) as u8;
                s.push(ch as char);
            }
            s
        }
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum LawKind {
        Associativity,
        LeftIdentity,
        RightIdentity,
        Inverse,
        Commutativity,
        Homomorphism,
        Reflexivity,
    }

    impl Display for LawKind {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let label = match self {
                Self::Associativity => "Luật Kết hợp (Associativity)",
                Self::LeftIdentity => "Luật Đơn vị Trái (Left Identity)",
                Self::RightIdentity => "Luật Đơn vị Phải (Right Identity)",
                Self::Inverse => "Luật Nghịch đảo (Inverse)",
                Self::Commutativity => "Luật Giao hoán (Commutativity)",
                Self::Homomorphism => "Luật Đồng cấu (Homomorphism)",
                Self::Reflexivity => "Luật Phản xạ (Reflexivity)",
            };
            write!(f, "{label}")
        }
    }

    /// Báo cáo chi tiết khi một cài đặt trait vi phạm luật đại số.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct LawViolation<W> {
        pub type_name: String,
        pub law: LawKind,
        pub initial_witness: W,
        pub shrunk_witness: W,
        pub shrink_steps: usize,
        pub left_output: String,
        pub right_output: String,
    }

    /// Kết quả kiểm chứng luật: gói `LawViolation` trong `Box` để nhánh `Ok(())` chỉ tốn 8 byte (NPO).
    pub type LawResult<W> = Result<(), Box<LawViolation<W>>>;

    pub fn verify_associativity<M, G>(
        name: &str,
        seed: u64,
        samples: usize,
        mut make_sample: G,
    ) -> LawResult<(M, M, M)>
    where
        M: Semigroup + Clone + PartialEq + Debug,
        G: FnMut(&mut Generator) -> M,
    {
        let mut rng = Generator::new(seed);
        for _ in 0..samples {
            let a = make_sample(&mut rng);
            let b = make_sample(&mut rng);
            let c = make_sample(&mut rng);
            let left = a.clone().compose(b.clone()).compose(c.clone());
            let right = a.clone().compose(b.clone().compose(c.clone()));
            if left != right {
                let witness = (a, b, c);
                return Err(Box::new(LawViolation {
                    type_name: name.to_string(),
                    law: LawKind::Associativity,
                    initial_witness: witness.clone(),
                    shrunk_witness: witness,
                    shrink_steps: 0,
                    left_output: format!("{left:?}"),
                    right_output: format!("{right:?}"),
                }));
            }
        }
        Ok(())
    }

    pub fn verify_identity<M, G>(
        name: &str,
        seed: u64,
        samples: usize,
        mut make_sample: G,
    ) -> LawResult<M>
    where
        M: Monoid + Clone + PartialEq + Debug,
        G: FnMut(&mut Generator) -> M,
    {
        let mut rng = Generator::new(seed);
        for _ in 0..samples {
            let a = make_sample(&mut rng);
            let left_id = M::empty().compose(a.clone());
            if left_id != a {
                return Err(Box::new(LawViolation {
                    type_name: name.to_string(),
                    law: LawKind::LeftIdentity,
                    initial_witness: a.clone(),
                    shrunk_witness: a.clone(),
                    shrink_steps: 0,
                    left_output: format!("{left_id:?}"),
                    right_output: format!("{a:?}"),
                }));
            }
            let right_id = a.clone().compose(M::empty());
            if right_id != a {
                return Err(Box::new(LawViolation {
                    type_name: name.to_string(),
                    law: LawKind::RightIdentity,
                    initial_witness: a.clone(),
                    shrunk_witness: a.clone(),
                    shrink_steps: 0,
                    left_output: format!("{right_id:?}"),
                    right_output: format!("{a:?}"),
                }));
            }
        }
        Ok(())
    }

    pub fn verify_group_inverse<Gr, G>(
        name: &str,
        seed: u64,
        samples: usize,
        mut make_sample: G,
    ) -> LawResult<Gr>
    where
        Gr: Group + Clone + PartialEq + Debug,
        G: FnMut(&mut Generator) -> Gr,
    {
        let mut rng = Generator::new(seed);
        for _ in 0..samples {
            let a = make_sample(&mut rng);
            let left = a.clone().invert().compose(a.clone());
            let right = a.clone().compose(a.clone().invert());
            let empty = Gr::empty();
            if left != empty || right != empty {
                return Err(Box::new(LawViolation {
                    type_name: name.to_string(),
                    law: LawKind::Inverse,
                    initial_witness: a.clone(),
                    shrunk_witness: a,
                    shrink_steps: 0,
                    left_output: format!("({left:?}, {right:?})"),
                    right_output: format!("{empty:?}"),
                }));
            }
        }
        Ok(())
    }

    pub fn verify_commutativity<M, G>(
        name: &str,
        seed: u64,
        samples: usize,
        mut make_sample: G,
    ) -> LawResult<(M, M)>
    where
        M: Semigroup + Clone + PartialEq + Debug,
        G: FnMut(&mut Generator) -> M,
    {
        let mut rng = Generator::new(seed);
        for _ in 0..samples {
            let a = make_sample(&mut rng);
            let b = make_sample(&mut rng);
            let ab = a.clone().compose(b.clone());
            let ba = b.clone().compose(a.clone());
            if ab != ba {
                let witness = (a, b);
                return Err(Box::new(LawViolation {
                    type_name: name.to_string(),
                    law: LawKind::Commutativity,
                    initial_witness: witness.clone(),
                    shrunk_witness: witness,
                    shrink_steps: 0,
                    left_output: format!("{ab:?}"),
                    right_output: format!("{ba:?}"),
                }));
            }
        }
        Ok(())
    }

    /// Kiểm chứng đồng cấu vị nhóm `h`:
    /// 1. `h(A::empty()) == B::empty()`
    /// 2. `h(a ⊕ b) == h(a) ⊗ h(b)`
    pub fn verify_homomorphism<A, B, G, H>(
        name: &str,
        seed: u64,
        samples: usize,
        mut make_sample: G,
        mut hom: H,
    ) -> LawResult<(A, A)>
    where
        A: Monoid + Clone + Debug,
        B: Monoid + PartialEq + Debug,
        G: FnMut(&mut Generator) -> A,
        H: FnMut(A) -> B,
    {
        let mapped_empty = hom(A::empty());
        let target_empty = B::empty();
        if mapped_empty != target_empty {
            let witness = (A::empty(), A::empty());
            return Err(Box::new(LawViolation {
                type_name: name.to_string(),
                law: LawKind::Homomorphism,
                initial_witness: witness.clone(),
                shrunk_witness: witness,
                shrink_steps: 0,
                left_output: format!("{mapped_empty:?}"),
                right_output: format!("{target_empty:?}"),
            }));
        }

        let mut rng = Generator::new(seed);
        for _ in 0..samples {
            let a = make_sample(&mut rng);
            let b = make_sample(&mut rng);
            let lhs = hom(a.clone().compose(b.clone()));
            let rhs = hom(a.clone()).compose(hom(b.clone()));
            if lhs != rhs {
                let witness = (a, b);
                return Err(Box::new(LawViolation {
                    type_name: name.to_string(),
                    law: LawKind::Homomorphism,
                    initial_witness: witness.clone(),
                    shrunk_witness: witness,
                    shrink_steps: 0,
                    left_output: format!("{lhs:?}"),
                    right_output: format!("{rhs:?}"),
                }));
            }
        }
        Ok(())
    }

    /// Sinh các ứng viên nhỏ hơn tiến dần về `0` phục vụ thu nhỏ phản ví dụ (Shrinking).
    pub fn shrink_i64_toward_zero(x: i64) -> Vec<i64> {
        if x == 0 {
            return Vec::new();
        }
        let mut candidates = vec![0];
        let half = x / 2;
        if half != 0 && half != x {
            candidates.push(half);
        }
        let step_back = x - x.signum();
        if step_back != 0 && step_back != half {
            candidates.push(step_back);
        }
        candidates
    }

    /// Tìm bộ ba vi phạm luật kết hợp rồi tự động thu nhỏ (shrink) về phản ví dụ tối giản nhất.
    pub fn find_and_shrink_associativity_failure<M>(
        name: &str,
        seed: u64,
        samples: usize,
        wrap: fn(i64) -> M,
    ) -> LawResult<(i64, i64, i64)>
    where
        M: Semigroup + Clone + PartialEq + Debug,
    {
        let fails = |a: i64, b: i64, c: i64| -> Option<(M, M)> {
            let left = wrap(a).compose(wrap(b)).compose(wrap(c));
            let right = wrap(a).compose(wrap(b).compose(wrap(c)));
            if left != right {
                Some((left, right))
            } else {
                None
            }
        };

        let mut rng = Generator::new(seed);
        let mut initial = None;
        for _ in 0..samples {
            let triple = (rng.next_number(), rng.next_number(), rng.next_number());
            if fails(triple.0, triple.1, triple.2).is_some() {
                initial = Some(triple);
                break;
            }
        }

        let Some(init) = initial else {
            return Ok(());
        };

        let (mut sa, mut sb, mut sc) = init;
        let mut steps = 0usize;
        loop {
            let mut improved = false;
            for cand in shrink_i64_toward_zero(sa) {
                if fails(cand, sb, sc).is_some() {
                    sa = cand;
                    steps += 1;
                    improved = true;
                    break;
                }
            }
            if improved {
                continue;
            }
            for cand in shrink_i64_toward_zero(sb) {
                if fails(sa, cand, sc).is_some() {
                    sb = cand;
                    steps += 1;
                    improved = true;
                    break;
                }
            }
            if improved {
                continue;
            }
            for cand in shrink_i64_toward_zero(sc) {
                if fails(sa, sb, cand).is_some() {
                    sc = cand;
                    steps += 1;
                    improved = true;
                    break;
                }
            }
            if !improved {
                break;
            }
        }

        let (left, right) = fails(sa, sb, sc).expect("phản ví dụ đã thu nhỏ luôn còn sai");
        Err(Box::new(LawViolation {
            type_name: name.to_string(),
            law: LawKind::Associativity,
            initial_witness: init,
            shrunk_witness: (sa, sb, sc),
            shrink_steps: steps,
            left_output: format!("{left:?}"),
            right_output: format!("{right:?}"),
        }))
    }

    /// Kiểm chứng luật phản xạ (`x == x`) cho kiểu chỉ cài `PartialEq`.
    #[allow(clippy::eq_op)]
    pub fn check_reflexivity<T: PartialEq + Debug>(name: &str, value: &T) -> LawResult<String> {
        if value == value {
            Ok(())
        } else {
            let repr = format!("{value:?}");
            Err(Box::new(LawViolation {
                type_name: name.to_string(),
                law: LawKind::Reflexivity,
                initial_witness: repr.clone(),
                shrunk_witness: repr,
                shrink_steps: 0,
                left_output: String::from("value == value -> false"),
                right_output: String::from("kỳ vọng: true"),
            }))
        }
    }

    // ------------------------------------------------------------------------
    // Ba phản ví dụ thực chiến cố ý vi phạm luật kết hợp
    // ------------------------------------------------------------------------

    /// Phép trừ `i64`: Magma hợp lệ nhưng KHÔNG phải Semigroup.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct BrokenSub(pub i64);

    impl Semigroup for BrokenSub {
        fn compose(self, other: Self) -> Self {
            Self(self.0.wrapping_sub(other.0))
        }
    }

    /// Trung bình từng cặp `(a + b) / 2`: giao hoán nhưng KHÔNG kết hợp.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct NaiveMean(pub i64);

    impl Semigroup for NaiveMean {
        fn compose(self, other: Self) -> Self {
            Self((self.0 + other.0) / 2)
        }
    }

    /// Cộng bão hòa `saturating_add`: vi phạm luật kết hợp khi chạm biên `i64::MAX`/`i64::MIN`!
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct SaturatingSum(pub i64);

    impl Semigroup for SaturatingSum {
        fn compose(self, other: Self) -> Self {
            Self(self.0.saturating_add(other.0))
        }
    }
}

pub use algebra::{
    All, Any, Dual, First, Group, Last, Max, MeanSketch, Min, Monoid, NonEmptyVec, OrderedF64,
    Product, Semigroup, Sum, combine_all, combine_non_empty, combine_tree, fold_map,
};
pub use laws::{
    BrokenSub, Generator, LawKind, LawResult, LawViolation, NaiveMean, SaturatingSum,
    check_reflexivity, find_and_shrink_associativity_failure, verify_associativity,
    verify_commutativity, verify_group_inverse, verify_homomorphism, verify_identity,
};
pub use telemetry::{
    AccessRecord, ClusterReport, EndpointMetrics, LogError, Stats, aggregate_routes_sharded,
    aggregate_sharded, to_cluster_entry, to_stats,
};

fn main() {
    println!("============================================================");
    println!("    CẤU TRÚC ĐẠI SỐ: NỬA NHÓM, VỊ NHÓM, NHÓM & LUẬT        ");
    println!("============================================================");

    // 1. Một hàm `combine_all` & `combine_non_empty` dùng cho mọi kiểu
    println!("\n1. HÀM GỘP VẠN NĂNG & VAI TRÒ PHẦN TỬ ĐƠN VỊ");
    println!(
        "   Tổng Sum     : {:?} (rỗng: {:?})",
        combine_all([Sum(3), Sum(8), Sum(-2), Sum(11)]),
        combine_all(Vec::<Sum>::new())
    );
    println!(
        "   Tích Product : {:?} (rỗng: {:?})",
        combine_all([Product(2), Product(3), Product(7)]),
        combine_all(Vec::<Product>::new())
    );
    println!(
        "   Nối chuỗi    : {:?}",
        combine_all(["Rust ", "2024 ", "vững chắc!"].map(String::from))
    );
    println!(
        "   Gộp danh sách: {:?}",
        combine_all([vec![1, 2], vec![3], vec![4, 5]])
    );
    println!(
        "   All / Any    : {:?} / {:?}",
        combine_all([All(true), All(false)]),
        combine_all([Any(false), Any(true)])
    );
    println!(
        "   First / Last : {:?} / {:?}",
        combine_all([First(None), First(Some("env")), First(Some("default"))]),
        combine_all([Last(Some("default")), Last(Some("file")), Last(None)])
    );
    let dual_str = combine_all(["A", "B", "C"].map(|s| Dual(String::from(s))));
    println!("   Dual<String> : {:?}", dual_str.0);

    let ne_a = NonEmptyVec::new(10, vec![20]);
    let ne_b = NonEmptyVec::singleton(30);
    let ne_merged = combine_non_empty([ne_a, ne_b]).expect("danh sách khác rỗng");
    let ne_head = *ne_merged.head();
    let ne_len = ne_merged.len();
    println!(
        "   NonEmptyVec  : head={}, len={}, vec={:?}",
        ne_head,
        ne_len,
        ne_merged.into_vec()
    );

    // 2. Nhóm cộng & Nghịch đảo delta
    println!("\n2. NHÓM (GROUP) & NGHỊCH ĐẢO HOÀN TÁC");
    let delta = Sum(45);
    println!(
        "   delta={:?}, invert={:?}, delta ⊕ delta⁻¹={:?}",
        delta,
        delta.invert(),
        delta.compose(delta.invert())
    );

    // 3. Vị nhóm tích + MapReduce phân mảnh + Vị nhóm lồng BTreeMap
    println!("\n3. MAPREDUCE MỘT LƯỢT & PHÂN MẢNH CÂY NHỊ PHÂN");
    let records = [
        AccessRecord::new(1, "/api/don-hang", 200, 42).unwrap(),
        AccessRecord::new(1, "/api/thanh-toan", 500, 1350).unwrap(),
        AccessRecord::new(2, "/api/san-pham", 200, 17).unwrap(),
        AccessRecord::new(2, "/api/kho", 404, 8).unwrap(),
        AccessRecord::new(3, "/api/don-hang", 200, 63).unwrap(),
        AccessRecord::new(3, "/api/thanh-toan", 502, 850).unwrap(),
    ];

    let seq_stats = fold_map(&records, to_stats);
    let sharded_stats = aggregate_sharded(&records, 2).unwrap();
    assert_eq!(seq_stats, sharded_stats);
    println!(
        "   Stats (tuần tự == phân mảnh): total={}ms, max={}ms, min={}ms, 5xx={}",
        sharded_stats.0.0, sharded_stats.1.0, sharded_stats.2.0, sharded_stats.3.0
    );

    let report = aggregate_routes_sharded(&records, 2).unwrap();
    for (route, m) in &report {
        println!(
            "   Tuyến {:<16} -> count={}, mean={:.1}ms, min={}ms, max={}ms, 5xx={}",
            route,
            m.latency.count,
            m.latency.mean().unwrap_or(0.0),
            m.fastest_ms.0,
            m.slowest_ms.0,
            m.server_errors.0
        );
    }

    // 4. Vị nhóm có sẵn trong std: Ordering::then
    println!("\n4. VỊ NHÓM `Ordering::then` — SẮP XẾP ĐA TIÊU CHÍ");
    let mut staff = [
        ("Kỹ thuật", 3u32, "An"),
        ("Kinh doanh", 5, "Bình"),
        ("Kỹ thuật", 5, "Cường"),
        ("Kỹ thuật", 5, "Anh"),
    ];
    staff.sort_by(|x, y| x.0.cmp(y.0).compose(y.1.cmp(&x.1)).compose(x.2.cmp(y.2)));
    for (dept, yrs, name) in staff {
        println!("   {dept:<12} {yrs} năm  {name}");
    }

    // 5. Kiểm chứng luật bằng kiểm thử theo tính chất & đồng cấu
    println!("\n5. KIỂM CHỨNG LUẬT TỰ ĐỘNG (500 MẪU MỖI LUẬT)");
    verify_associativity("Sum", 2026, 500, |r| Sum(r.next_number())).unwrap();
    verify_identity("Sum", 777, 500, |r| Sum(r.next_number())).unwrap();
    verify_group_inverse("Sum", 888, 500, |r| Sum(r.next_number())).unwrap();
    verify_commutativity("Sum", 999, 500, |r| Sum(r.next_number())).unwrap();
    verify_associativity("String", 101, 200, |r| r.next_ascii_string(8)).unwrap();
    verify_homomorphism(
        "String::len -> Sum",
        303,
        200,
        |r| r.next_ascii_string(10),
        |s| Sum(s.len() as i64),
    )
    .unwrap();
    println!("   ✓ Sum (Semigroup/Monoid/Group/Abelian), String & Homomorphism đều ĐẠT!");

    // 6. Phát hiện vi phạm & Thu nhỏ phản ví dụ (Shrinking)
    println!("\n6. BỘ THU NHỎ PHẢN VÍ DỤ (COUNTEREXAMPLE SHRINKER)");
    for res in [
        find_and_shrink_associativity_failure("BrokenSub", 42, 200, BrokenSub),
        find_and_shrink_associativity_failure("NaiveMean", 42, 200, NaiveMean),
    ] {
        if let Err(err) = res {
            println!(
                "   ✗ {} vi phạm {}: ban đầu {:?} -> thu nhỏ sau {} bước thành {:?} ({} != {})",
                err.type_name,
                err.law,
                err.initial_witness,
                err.shrink_steps,
                err.shrunk_witness,
                err.left_output,
                err.right_output
            );
        }
    }

    let boundary = [i64::MAX, 1, -1, 0, i64::MIN];
    let sat_res = verify_associativity("SaturatingSum", 7, 200, |r| {
        let idx = (r.next_u64() as usize) % boundary.len();
        SaturatingSum(boundary[idx])
    });
    if let Err(err) = sat_res {
        println!(
            "   ✗ {} vi phạm {} ở biên: {:?} ({} != {})",
            err.type_name, err.law, err.initial_witness, err.left_output, err.right_output
        );
    }

    // 7. Luật Setoid & f64::NAN vs OrderedF64
    println!("\n7. LUẬT SETOID: f64::NAN PHÁ VỠ PHẢN XẠ vs OrderedF64");
    if let Err(err) = check_reflexivity("f64", &f64::NAN) {
        println!(
            "   ✗ {} vi phạm {}: {}",
            err.type_name, err.law, err.left_output
        );
    }
    assert!(OrderedF64::new(f64::NAN).is_none());
    let zero_pos = OrderedF64::new(0.0).unwrap();
    let zero_neg = OrderedF64::new(-0.0).unwrap();
    assert_eq!(zero_pos, zero_neg);
    println!(
        "   ✓ OrderedF64 chặn NaN lúc khởi tạo, chuẩn hóa -0.0 == +0.0 ({:.1})",
        zero_neg.get()
    );
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, HashSet};
    use std::mem::{align_of, size_of};

    use super::*;

    fn sample_records() -> Vec<AccessRecord> {
        vec![
            AccessRecord::new(1, "/api/orders", 200, 42).unwrap(),
            AccessRecord::new(1, "/api/pay", 500, 1350).unwrap(),
            AccessRecord::new(2, "/api/items", 200, 17).unwrap(),
            AccessRecord::new(2, "/api/stock", 404, 8).unwrap(),
            AccessRecord::new(3, "/api/orders", 200, 63).unwrap(),
            AccessRecord::new(3, "/api/pay", 503, 650).unwrap(),
        ]
    }

    #[test]
    fn test_01_sum_obeys_semigroup_monoid_group_abelian_laws() {
        assert!(verify_associativity("Sum", 1, 500, |r| Sum(r.next_number())).is_ok());
        assert!(verify_identity("Sum", 2, 500, |r| Sum(r.next_number())).is_ok());
        assert!(verify_group_inverse("Sum", 3, 500, |r| Sum(r.next_number())).is_ok());
        assert!(verify_commutativity("Sum", 4, 500, |r| Sum(r.next_number())).is_ok());
    }

    #[test]
    fn test_02_sum_group_inverse_handles_i64_min_without_overflow_panic() {
        let min = Sum(i64::MIN);
        assert_eq!(min.compose(min.invert()), Sum::empty());
        assert_eq!(min.invert().compose(min), Sum::empty());
        let max = Sum(i64::MAX);
        assert_eq!(max.compose(max.invert()), Sum::empty());
    }

    #[test]
    fn test_03_product_obeys_monoid_and_commutativity_laws() {
        assert!(verify_associativity("Product", 11, 500, |r| Product(r.next_number())).is_ok());
        assert!(verify_identity("Product", 12, 500, |r| Product(r.next_number())).is_ok());
        assert!(verify_commutativity("Product", 13, 500, |r| Product(r.next_number())).is_ok());
        assert_eq!(combine_all(Vec::<Product>::new()), Product(1));
    }

    #[test]
    fn test_04_max_min_all_any_obey_monoid_laws() {
        assert!(verify_associativity("Max", 21, 500, |r| Max(r.next_number())).is_ok());
        assert!(verify_identity("Max", 22, 500, |r| Max(r.next_number())).is_ok());
        assert!(verify_associativity("Min", 23, 500, |r| Min(r.next_number())).is_ok());
        assert!(verify_identity("Min", 24, 500, |r| Min(r.next_number())).is_ok());
        assert!(verify_associativity("All", 25, 200, |r| All(r.next_bool())).is_ok());
        assert!(verify_identity("All", 26, 200, |r| All(r.next_bool())).is_ok());
        assert!(verify_associativity("Any", 27, 200, |r| Any(r.next_bool())).is_ok());
        assert!(verify_identity("Any", 28, 200, |r| Any(r.next_bool())).is_ok());
        assert_eq!(combine_all(Vec::<All>::new()), All(true));
        assert_eq!(combine_all(Vec::<Any>::new()), Any(false));
    }

    #[test]
    fn test_05_string_and_vec_obey_monoid_but_are_non_commutative() {
        assert!(verify_associativity("String", 31, 300, |r| r.next_ascii_string(12)).is_ok());
        assert!(verify_identity("String", 32, 300, |r| r.next_ascii_string(12)).is_ok());
        assert!(verify_commutativity("String", 33, 100, |r| r.next_ascii_string(8)).is_err());

        let v_res =
            verify_associativity("Vec", 34, 200, |r| vec![r.next_number(), r.next_number()]);
        assert!(v_res.is_ok());
        assert!(verify_identity("Vec", 35, 200, |r| vec![r.next_number()]).is_ok());
    }

    #[test]
    fn test_06_first_last_and_dual_obey_monoid_and_duality_laws() {
        let gen_opt = |r: &mut Generator| -> Option<i64> {
            if r.next_bool() {
                Some(r.next_number())
            } else {
                None
            }
        };
        assert!(verify_associativity("First", 41, 300, |r| First(gen_opt(r))).is_ok());
        assert!(verify_identity("First", 42, 300, |r| First(gen_opt(r))).is_ok());
        assert!(verify_associativity("Last", 43, 300, |r| Last(gen_opt(r))).is_ok());
        assert!(verify_identity("Last", 44, 300, |r| Last(gen_opt(r))).is_ok());

        // Kiểm chứng tính chất Dual: Dual(First) hành xử hệt Last trên mọi danh sách.
        let inputs = [None, Some("default"), Some("config"), None, Some("cli")];
        let via_dual = combine_all(inputs.map(|x| Dual(First(x)))).0.0;
        let via_last = combine_all(inputs.map(Last)).0;
        assert_eq!(via_dual, via_last);
        assert_eq!(via_last, Some("cli"));
    }

    #[test]
    fn test_07_dual_reverses_string_composition_and_preserves_laws() {
        assert!(
            verify_associativity("Dual<String>", 45, 200, |r| Dual(r.next_ascii_string(8))).is_ok()
        );
        assert!(verify_identity("Dual<String>", 46, 200, |r| Dual(r.next_ascii_string(8))).is_ok());
        let out = combine_all(["1", "2", "3"].map(|s| Dual(s.to_string())));
        assert_eq!(out.0, "321");
    }

    #[test]
    fn test_08_non_empty_vec_obeys_semigroup_without_monoid_identity() {
        assert!(
            verify_associativity("NonEmptyVec", 51, 200, |r| {
                NonEmptyVec::new(r.next_number(), vec![r.next_number()])
            })
            .is_ok()
        );
        assert_eq!(combine_non_empty(Vec::<NonEmptyVec<i64>>::new()), None);
        assert_eq!(NonEmptyVec::<i64>::from_slice(&[]), None);
        let merged = combine_non_empty([
            NonEmptyVec::from_slice(&[1, 2]).unwrap(),
            NonEmptyVec::singleton(3),
        ])
        .unwrap();
        assert!(!merged.is_empty());
        assert_eq!(merged.into_vec(), vec![1, 2, 3]);
    }

    #[test]
    fn test_09_ordering_is_a_monoid_with_equal_as_identity() {
        use std::cmp::Ordering;
        let gen_ord = |r: &mut Generator| match (r.next_u64() % 3) as u8 {
            0 => Ordering::Less,
            1 => Ordering::Equal,
            _ => Ordering::Greater,
        };
        assert!(verify_associativity("Ordering", 61, 300, gen_ord).is_ok());
        assert!(verify_identity("Ordering", 62, 300, gen_ord).is_ok());
        assert_eq!(Ordering::empty(), Ordering::Equal);
    }

    #[test]
    fn test_10_btreemap_monoid_merges_nested_semigroup_values() {
        let gen_map = |r: &mut Generator| -> BTreeMap<String, Sum> {
            let mut m: BTreeMap<String, Sum> = BTreeMap::new();
            for _ in 0..3 {
                let key = format!("/r{}", (r.next_u64() % 4));
                let val = Sum(r.next_number());
                if let Some(prev) = m.remove(&key) {
                    m.insert(key, prev.compose(val));
                } else {
                    m.insert(key, val);
                }
            }
            m
        };
        assert!(verify_associativity("BTreeMap<String, Sum>", 71, 250, gen_map).is_ok());
        assert!(verify_identity("BTreeMap<String, Sum>", 72, 250, gen_map).is_ok());
    }

    #[test]
    fn test_11_tuple_product_monoids_2_3_4_obey_laws() {
        assert!(
            verify_associativity("Tuple2", 81, 200, |r| {
                (Sum(r.next_number()), Any(r.next_bool()))
            })
            .is_ok()
        );
        assert!(
            verify_identity("Tuple3", 82, 200, |r| {
                (
                    Sum(r.next_number()),
                    Max(r.next_number()),
                    All(r.next_bool()),
                )
            })
            .is_ok()
        );
        assert!(
            verify_associativity("Tuple4", 83, 200, |r| {
                (
                    Sum(r.next_number()),
                    Max(r.next_number()),
                    Min(r.next_number()),
                    Any(r.next_bool()),
                )
            })
            .is_ok()
        );
    }

    #[test]
    fn test_12_mean_sketch_is_associative_and_safe_on_empty() {
        assert!(
            verify_associativity("MeanSketch", 91, 400, |r| {
                MeanSketch::singleton(r.next_number())
            })
            .is_ok()
        );
        assert!(
            verify_identity("MeanSketch", 92, 400, |r| {
                MeanSketch::singleton(r.next_number())
            })
            .is_ok()
        );
        assert_eq!(MeanSketch::empty().mean(), None);
        let merged = combine_tree(&[
            MeanSketch::singleton(0),
            MeanSketch::singleton(0),
            MeanSketch::singleton(12),
        ]);
        assert_eq!(merged.mean(), Some(4.0));
    }

    #[test]
    fn test_13_combine_tree_matches_sequential_combine_all_for_all_lengths() {
        let mut rng = Generator::new(555);
        for len in [0usize, 1, 2, 3, 7, 8, 15, 64, 101] {
            let data: Vec<String> = (0..len).map(|_| rng.next_ascii_string(5)).collect();
            assert_eq!(combine_tree(&data), combine_all(data.clone()));
        }
    }

    #[test]
    fn test_14_newtypes_have_zero_size_and_alignment_overhead() {
        assert_eq!(size_of::<Sum>(), size_of::<i64>());
        assert_eq!(align_of::<Sum>(), align_of::<i64>());
        assert_eq!(size_of::<Product>(), size_of::<i64>());
        assert_eq!(size_of::<Dual<Sum>>(), size_of::<i64>());
        assert_eq!(size_of::<OrderedF64>(), size_of::<f64>());
        assert_eq!(size_of::<All>(), size_of::<bool>());
    }

    #[test]
    fn test_15_access_record_validation_rejects_invalid_inputs() {
        assert_eq!(
            AccessRecord::new(1, "   ", 200, 10),
            Err(LogError::EmptyPath)
        );
        assert_eq!(
            AccessRecord::new(1, "/ok", 99, 10),
            Err(LogError::InvalidStatus(99))
        );
        assert_eq!(
            AccessRecord::new(1, "/ok", 600, 10),
            Err(LogError::InvalidStatus(600))
        );
        assert_eq!(
            AccessRecord::new(1, "/ok", 200, -1),
            Err(LogError::NegativeLatency(-1))
        );
        let ok = AccessRecord::new(2, " /api/v1 ", 201, 0).unwrap();
        assert_eq!(ok.path, "/api/v1");
    }

    #[test]
    fn test_16_sharded_stats_invariance_over_all_shard_sizes() {
        let logs = sample_records();
        let baseline = fold_map(&logs, to_stats);
        assert_eq!(baseline.0, Sum(2130));
        assert_eq!(baseline.1, Max(1350));
        assert_eq!(baseline.2, Min(8));
        assert_eq!(baseline.3, Any(true));

        for shard_size in 1..=(logs.len() + 2) {
            assert_eq!(aggregate_sharded(&logs, shard_size), Ok(baseline));
        }
        assert_eq!(aggregate_sharded(&logs, 0), Err(LogError::ZeroShardSize));
        assert_eq!(
            aggregate_sharded(&[], 3),
            Ok((Sum(0), Max(i64::MIN), Min(i64::MAX), Any(false)))
        );
    }

    #[test]
    fn test_17_sharded_cluster_report_matches_single_pass_across_shards() {
        let logs = sample_records();
        let baseline = fold_map(&logs, to_cluster_entry);
        assert_eq!(baseline.len(), 4);
        assert_eq!(
            baseline["/api/pay"].latency,
            MeanSketch {
                sum: 2000,
                count: 2
            }
        );
        assert_eq!(baseline["/api/pay"].server_errors, Sum(2));
        assert_eq!(baseline["/api/orders"].latency.mean(), Some(52.5));

        for shard_size in 1..=7 {
            assert_eq!(
                aggregate_routes_sharded(&logs, shard_size),
                Ok(baseline.clone())
            );
        }
        assert_eq!(
            aggregate_routes_sharded(&logs, 0),
            Err(LogError::ZeroShardSize)
        );
    }

    #[test]
    fn test_18_homomorphism_string_len_and_to_stats_on_concatenated_logs() {
        assert!(
            verify_homomorphism(
                "String::len -> Sum",
                111,
                300,
                |r| r.next_ascii_string(12),
                |s| Sum(s.len() as i64),
            )
            .is_ok()
        );

        let logs = sample_records();
        let (left, right) = logs.split_at(3);
        let merged_vec = left.to_vec().compose(right.to_vec());
        let h_merged = fold_map(&merged_vec, to_stats);
        let h_composed = fold_map(left, to_stats).compose(fold_map(right, to_stats));
        assert_eq!(h_merged, h_composed);
    }

    #[test]
    fn test_19_homomorphism_check_catches_non_homomorphic_map() {
        // Phép `|Sum(x)| -> Sum(x + 1)` không bảo toàn đơn vị: f(0) = 1 != 0.
        let err = verify_homomorphism(
            "BrokenOffset",
            123,
            50,
            |r| Sum(r.next_number()),
            |s| Sum(s.0 + 1),
        )
        .expect_err("hàm cộng thêm 1 phải vi phạm đồng cấu");
        assert_eq!(err.law, LawKind::Homomorphism);
    }

    #[test]
    fn test_20_broken_sub_fails_associativity_and_shrinks_counterexample() {
        let err = find_and_shrink_associativity_failure("BrokenSub", 42, 200, BrokenSub)
            .expect_err("phép trừ phải vi phạm luật kết hợp");
        assert_eq!(err.law, LawKind::Associativity);
        let (a, b, c) = err.shrunk_witness;
        assert_ne!(
            BrokenSub(a).compose(BrokenSub(b)).compose(BrokenSub(c)),
            BrokenSub(a).compose(BrokenSub(b).compose(BrokenSub(c)))
        );
        // Phản ví dụ đã thu nhỏ phải gọn hơn hoặc bằng phản ví dụ ban đầu.
        let init_norm =
            err.initial_witness.0.abs() + err.initial_witness.1.abs() + err.initial_witness.2.abs();
        let shrunk_norm = a.abs() + b.abs() + c.abs();
        assert!(shrunk_norm <= init_norm);
        assert!(shrunk_norm <= 2);
    }

    #[test]
    fn test_21_naive_mean_is_commutative_but_fails_associativity_and_shrinks() {
        assert!(verify_commutativity("NaiveMean", 77, 200, |r| NaiveMean(r.next_number())).is_ok());
        let err = find_and_shrink_associativity_failure("NaiveMean", 42, 200, NaiveMean)
            .expect_err("trung bình từng cặp phải vi phạm luật kết hợp");
        let (a, b, c) = err.shrunk_witness;
        assert_ne!(
            NaiveMean(a).compose(NaiveMean(b)).compose(NaiveMean(c)),
            NaiveMean(a).compose(NaiveMean(b).compose(NaiveMean(c)))
        );
    }

    #[test]
    fn test_22_saturating_sum_violates_associativity_at_boundaries() {
        let boundary = [i64::MAX, 1, -1, 0, i64::MIN];
        let res = verify_associativity("SaturatingSum", 7, 200, |r| {
            let idx = (r.next_u64() as usize) % boundary.len();
            SaturatingSum(boundary[idx])
        });
        assert!(res.is_err());
        // Phản ví dụ tối giản: (MAX + 1) + (-1) != MAX + (1 + (-1))
        assert_ne!(
            SaturatingSum(i64::MAX)
                .compose(SaturatingSum(1))
                .compose(SaturatingSum(-1)),
            SaturatingSum(i64::MAX).compose(SaturatingSum(1).compose(SaturatingSum(-1)))
        );
    }

    #[test]
    fn test_23_float_addition_is_not_strictly_associative() {
        let a = 1e16_f64;
        let b = -1e16_f64;
        let c = 1.0_f64;
        // (1e16 + (-1e16)) + 1.0 == 1.0, nhưng 1e16 + ((-1e16) + 1.0) == 0.0
        assert_ne!((a + b) + c, a + (b + c));
    }

    #[test]
    fn test_24_nan_breaks_reflexivity_and_ordered_f64_restores_setoid_laws() {
        let nan_err =
            check_reflexivity("f64", &f64::NAN).expect_err("f64::NAN phải vi phạm luật phản xạ");
        assert_eq!(nan_err.law, LawKind::Reflexivity);
        assert!(check_reflexivity("i64", &42i64).is_ok());
        assert_eq!(OrderedF64::new(f64::NAN), None);

        let pos_zero = OrderedF64::new(0.0).unwrap();
        let neg_zero = OrderedF64::new(-0.0).unwrap();
        assert_eq!(pos_zero, neg_zero);

        let mut set = HashSet::new();
        set.insert(pos_zero);
        assert!(set.contains(&neg_zero));

        let mut scores = [
            OrderedF64::new(3.5).unwrap(),
            OrderedF64::new(-1.2).unwrap(),
            neg_zero,
        ];
        scores.sort();
        assert_eq!(scores.map(OrderedF64::get), [-1.2, 0.0, 3.5]);
    }
}
