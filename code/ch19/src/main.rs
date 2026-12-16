#![forbid(unsafe_code)]

//! Chương 19: Hàm tử (`Functor`), Hàm tử hai ngôi (`Bifunctor`), Hàm tử áp dụng (`Applicative`),
//! Kiểu duyệt được (`Traversable`), Lựa chọn dự phòng (`Alternative`) và Đơn nguyên (`Monad`).
//!
//! Hệ thống minh họa thực chiến: Cổng Tiếp nhận Đăng ký & Xử lý Đơn hàng thuần `std` (Rust 2024).
//! Tách bạch rạch ròi ba chiến lược xử lý ngữ cảnh:
//! - `algebra`: Mô phỏng HKT kiểu liên kết (`fp-core.rs`), GAT (`Rust 1.65+`), `Bifunctor`,
//!   phép ghép Kleisli và bộ kiểm chứng các định luật Functor/Monad.
//! - `validation`: Kiểu `Validation<T>` tích lũy toàn bộ lỗi theo tinh thần Applicative (`pure`, `ap`, `zip2`..`zip4`).
//! - `gateway`: So sánh đối đầu giữa đường ống ngắn mạch `?` (Monad) và tích lũy lỗi (Applicative),
//!   kết hợp `Traversable` (`collect`, `transpose`) và chuỗi dự phòng `Alternative` (`or_else`).

pub mod algebra {
    use crate::validation::Validation;

    /// Mô phỏng Kiểu bậc cao (Higher-Kinded Type — HKT) theo mẫu `fp-core.rs`.
    ///
    /// Trả lời hai câu hỏi về một kiểu bọc `Self`:
    /// 1. `Current`: Kiểu dữ liệu đang nằm bên trong ngữ cảnh (ví dụ `T` trong `Option<T>`).
    /// 2. `Target`: Kiểu của chính ngữ cảnh đó nếu thay phần ruột thành `U` (ví dụ `Option<U>`).
    pub trait HKT<U> {
        type Current;
        type Target;
    }

    impl<T, U> HKT<U> for Option<T> {
        type Current = T;
        type Target = Option<U>;
    }

    impl<T, U> HKT<U> for Vec<T> {
        type Current = T;
        type Target = Vec<U>;
    }

    impl<T, U, E> HKT<U> for Result<T, E> {
        type Current = T;
        type Target = Result<U, E>;
    }

    impl<T, U> HKT<U> for Validation<T> {
        type Current = T;
        type Target = Validation<U>;
    }

    /// Giao ước Hàm tử tổng quát dùng chung cho `Option`, `Result`, `Vec` và `Validation`.
    pub trait Functor<U>: HKT<U> {
        /// Biến đổi giá trị bên trong ngữ cảnh mà giữ nguyên hình dạng của ngữ cảnh đó.
        fn fmap<F>(self, f: F) -> Self::Target
        where
            F: FnMut(Self::Current) -> U;
    }

    impl<T, U> Functor<U> for Option<T> {
        fn fmap<F>(self, f: F) -> Option<U>
        where
            F: FnMut(T) -> U,
        {
            self.map(f)
        }
    }

    impl<T, U> Functor<U> for Vec<T> {
        fn fmap<F>(self, f: F) -> Vec<U>
        where
            F: FnMut(T) -> U,
        {
            self.into_iter().map(f).collect()
        }
    }

    impl<T, U, E> Functor<U> for Result<T, E> {
        fn fmap<F>(self, f: F) -> Result<U, E>
        where
            F: FnMut(T) -> U,
        {
            self.map(f)
        }
    }

    impl<T, U> Functor<U> for Validation<T> {
        fn fmap<F>(self, f: F) -> Validation<U>
        where
            F: FnMut(T) -> U,
        {
            Validation::fmap(self, f)
        }
    }

    /// Cách tiếp cận hiện đại bằng Generic Associated Types (GAT, ổn định từ Rust 1.65).
    ///
    /// Khác với `Functor<U>`, tham số kiểu đích `U` được gắn vào phương thức `fmap_gat` và
    /// kiểu liên kết `Rewrapped<U>` thay vì gắn vào tên trait.
    pub trait FunctorGat {
        type Inner;
        type Rewrapped<U>;

        fn fmap_gat<U, F>(self, f: F) -> Self::Rewrapped<U>
        where
            F: FnMut(Self::Inner) -> U;
    }

    impl<T> FunctorGat for Option<T> {
        type Inner = T;
        type Rewrapped<U> = Option<U>;

        fn fmap_gat<U, F>(self, f: F) -> Self::Rewrapped<U>
        where
            F: FnMut(Self::Inner) -> U,
        {
            self.map(f)
        }
    }

    impl<T> FunctorGat for Vec<T> {
        type Inner = T;
        type Rewrapped<U> = Vec<U>;

        fn fmap_gat<U, F>(self, f: F) -> Self::Rewrapped<U>
        where
            F: FnMut(Self::Inner) -> U,
        {
            self.into_iter().map(f).collect()
        }
    }

    impl<T, E> FunctorGat for Result<T, E> {
        type Inner = T;
        type Rewrapped<U> = Result<U, E>;

        fn fmap_gat<U, F>(self, f: F) -> Self::Rewrapped<U>
        where
            F: FnMut(Self::Inner) -> U,
        {
            self.map(f)
        }
    }

    /// Hàm tổng quát nhờ GAT: nhận bất kỳ ngữ cảnh `FunctorGat<Inner = i32>` nào
    /// mà không cần liệt kê `<String>` ở ràng buộc trait.
    pub fn map_and_tag_gat<C>(container: C) -> C::Rewrapped<String>
    where
        C: FunctorGat<Inner = i32>,
    {
        container.fmap_gat(|n| format!("#{n}"))
    }

    /// Hàm tử hai ngôi (`Bifunctor`): ánh xạ đồng thời cả hai vị trí của kiểu tổng/tích.
    pub trait Bifunctor<A, B, C, D> {
        type Output;

        fn bimap<F, G>(self, on_first: F, on_second: G) -> Self::Output
        where
            F: FnOnce(A) -> C,
            G: FnOnce(B) -> D;
    }

    impl<A, B, C, D> Bifunctor<A, B, C, D> for Result<A, B> {
        type Output = Result<C, D>;

        fn bimap<F, G>(self, on_first: F, on_second: G) -> Self::Output
        where
            F: FnOnce(A) -> C,
            G: FnOnce(B) -> D,
        {
            match self {
                Ok(a) => Ok(on_first(a)),
                Err(b) => Err(on_second(b)),
            }
        }
    }

    /// Phép ghép Kleisli (`>=>`) cho các hàm trả về `Option`.
    /// Ghép `f: A -> Option<B>` và `g: B -> Option<C>` thành một mũi tên `A -> Option<C>`.
    pub fn kleisli_option<A, B, C>(
        f: impl Fn(A) -> Option<B>,
        g: impl Fn(B) -> Option<C>,
    ) -> impl Fn(A) -> Option<C> {
        move |a| f(a).and_then(&g)
    }

    /// Phép ghép Kleisli (`>=>`) cho các hàm trả về `Result`.
    /// Ngắn mạch ngay tại lỗi đầu tiên ở `f` mà không thực thi `g`.
    pub fn kleisli_result<A, B, C, E>(
        f: impl Fn(A) -> Result<B, E>,
        g: impl Fn(B) -> Result<C, E>,
    ) -> impl Fn(A) -> Result<C, E> {
        move |a| f(a).and_then(&g)
    }

    /// Kiểm chứng hai luật Functor (`F1` đơn vị và `F2` ghép) trên `Option<A>`.
    #[allow(clippy::map_identity)]
    pub fn verify_functor_laws_option<A, B, C>(
        x: Option<A>,
        f: impl Fn(A) -> B + Copy,
        g: impl Fn(B) -> C + Copy,
    ) -> bool
    where
        A: Clone + PartialEq,
        C: PartialEq,
    {
        let law_identity = x.clone().map(|a| a) == x;
        let law_composition = x.clone().map(f).map(g) == x.map(|a| g(f(a)));
        law_identity && law_composition
    }

    /// Kiểm chứng ba luật Monad (`M1`, `M2`, `M3`) và đẳng thức `bind == map + flatten` trên `Option<i32>`.
    #[allow(clippy::map_flatten, clippy::bind_instead_of_map)]
    pub fn verify_monad_laws_option(
        a: i32,
        m: Option<i32>,
        f: impl Fn(i32) -> Option<i32> + Copy,
        g: impl Fn(i32) -> Option<i32> + Copy,
    ) -> bool {
        let m1_left_id = Some(a).and_then(f) == f(a);
        let m2_right_id = m.and_then(Some) == m;
        let m3_assoc = m.and_then(f).and_then(g) == m.and_then(|x| f(x).and_then(g));
        let bind_eq_map_join = m.and_then(f) == m.map(f).flatten();
        m1_left_id && m2_right_id && m3_assoc && bind_eq_map_join
    }
}

pub mod validation {
    /// Ngữ cảnh xác thực theo mô hình Applicative:
    /// khác với `Result`, khi thất bại `Validation` giữ lại TOÀN BỘ danh sách lỗi.
    ///
    /// Lưu ý thiết kế: `Validation` cố ý KHÔNG cài đặt `and_then` (Monad) vì
    /// bước sau phụ thuộc bước trước buộc phải ngắn mạch khi bước đầu lỗi — mâu thuẫn
    /// với ngữ nghĩa tích lũy mọi lỗi của phép `ap` / `zip`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum Validation<T> {
        Valid(T),
        Invalid(Vec<String>),
    }

    impl<T> Validation<T> {
        /// Phép `pure` / `of` của Applicative: nhấc một giá trị sạch vào ngữ cảnh `Valid`.
        pub fn pure(value: T) -> Self {
            Self::Valid(value)
        }

        /// Phép `map` của Functor: biến đổi giá trị hợp lệ mà giữ nguyên danh sách lỗi nếu có.
        pub fn fmap<U>(self, f: impl FnOnce(T) -> U) -> Validation<U> {
            match self {
                Self::Valid(x) => Validation::Valid(f(x)),
                Self::Invalid(errors) => Validation::Invalid(errors),
            }
        }

        /// Chuyển đổi một `Result<T, String>` sang `Validation<T>` để tham gia tích lũy lỗi.
        pub fn from_result(result: Result<T, String>) -> Self {
            match result {
                Ok(x) => Self::Valid(x),
                Err(e) => Self::Invalid(vec![e]),
            }
        }

        /// Chuyển ngược `Validation<T>` về `Result<T, Vec<String>>` tại ranh giới giao tiếp.
        pub fn into_result(self) -> Result<T, Vec<String>> {
            match self {
                Self::Valid(x) => Ok(x),
                Self::Invalid(errors) => Err(errors),
            }
        }

        /// Kiểm tra ngữ cảnh có đang ở trạng thái hợp lệ hay không.
        pub fn is_valid(&self) -> bool {
            matches!(self, Self::Valid(_))
        }

        /// Trả về lát cắt các thông báo lỗi (rỗng nếu đang `Valid`).
        pub fn errors(&self) -> &[String] {
            match self {
                Self::Valid(_) => &[],
                Self::Invalid(errors) => errors,
            }
        }
    }

    impl<F> Validation<F> {
        /// Phép áp dụng cốt lõi (`ap` / `<*>`) của Applicative:
        /// áp dụng một hàm đang nằm trong hộp `Validation<F>` vào một giá trị trong `Validation<A>`.
        /// Nếu cả hai đều `Invalid`, lỗi được ghép nối theo thứ tự từ trái sang phải.
        pub fn ap<A, B>(self, arg: Validation<A>) -> Validation<B>
        where
            F: FnOnce(A) -> B,
        {
            match (self, arg) {
                (Validation::Valid(f), Validation::Valid(a)) => Validation::Valid(f(a)),
                (Validation::Invalid(mut e1), Validation::Invalid(e2)) => {
                    e1.extend(e2);
                    Validation::Invalid(e1)
                }
                (Validation::Invalid(e), _) | (_, Validation::Invalid(e)) => Validation::Invalid(e),
            }
        }
    }

    /// Gộp 2 giá trị độc lập trong `Validation`. Nếu cả hai cùng hỏng, tích lũy đủ cả hai nhóm lỗi.
    pub fn zip2<A, B>(a: Validation<A>, b: Validation<B>) -> Validation<(A, B)> {
        match (a, b) {
            (Validation::Valid(x), Validation::Valid(y)) => Validation::Valid((x, y)),
            (Validation::Invalid(mut e1), Validation::Invalid(e2)) => {
                e1.extend(e2);
                Validation::Invalid(e1)
            }
            (Validation::Invalid(e), _) | (_, Validation::Invalid(e)) => Validation::Invalid(e),
        }
    }

    /// Gộp 3 giá trị độc lập xây trực tiếp trên `zip2`.
    pub fn zip3<A, B, C>(
        a: Validation<A>,
        b: Validation<B>,
        c: Validation<C>,
    ) -> Validation<(A, B, C)> {
        zip2(zip2(a, b), c).fmap(|((x, y), z)| (x, y, z))
    }

    /// Gộp 4 giá trị độc lập xây trực tiếp trên `zip2` và `zip3`.
    pub fn zip4<A, B, C, D>(
        a: Validation<A>,
        b: Validation<B>,
        c: Validation<C>,
        d: Validation<D>,
    ) -> Validation<(A, B, C, D)> {
        zip2(zip3(a, b, c), d).fmap(|((w, x, y), z)| (w, x, y, z))
    }

    /// Phép `sequence` trên `Validation`: đảo `Vec<Validation<T>>` thành `Validation<Vec<T>>`.
    /// Khác với `Result::from_iter`, hàm này quét toàn bộ danh sách để thu thập mọi lỗi.
    pub fn sequence_validations<T>(
        items: impl IntoIterator<Item = Validation<T>>,
    ) -> Validation<Vec<T>> {
        let mut values = Vec::new();
        let mut errors = Vec::new();
        for item in items {
            match item {
                Validation::Valid(v) => {
                    if errors.is_empty() {
                        values.push(v);
                    }
                }
                Validation::Invalid(errs) => {
                    errors.extend(errs);
                }
            }
        }
        if errors.is_empty() {
            Validation::Valid(values)
        } else {
            Validation::Invalid(errors)
        }
    }
}

pub mod gateway {
    use std::fmt;

    use crate::algebra::{Bifunctor, kleisli_option};
    use crate::validation::{Validation, sequence_validations, zip3};

    /// Lỗi tầng hạ tầng thấp (biến môi trường, phân giải cổng, danh mục giá).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum InfraError {
        MissingEnvKey(&'static str),
        InvalidPort(String),
        CatalogUnavailable(u32),
    }

    impl fmt::Display for InfraError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::MissingEnvKey(key) => write!(f, "thiếu biến môi trường `{key}`"),
                Self::InvalidPort(raw) => write!(f, "cổng mạng không hợp lệ: {raw:?}"),
                Self::CatalogUnavailable(id) => write!(f, "không tra cứu được đơn hàng #{id}"),
            }
        }
    }

    impl std::error::Error for InfraError {}

    /// Lỗi miền cổng tiếp nhận sau khi đi qua ranh giới Bifunctor `map_err`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum GatewayError {
        ConfigFault(String),
        ValidationFailed(Vec<String>),
        OrderNotFound(u32),
        ArithmeticOverflow,
    }

    impl fmt::Display for GatewayError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::ConfigFault(msg) => write!(f, "lỗi cấu hình hệ thống: {msg}"),
                Self::ValidationFailed(errs) => {
                    write!(
                        f,
                        "dữ liệu không hợp lệ ({} lỗi): {}",
                        errs.len(),
                        errs.join("; ")
                    )
                }
                Self::OrderNotFound(id) => write!(f, "không tìm thấy đơn hàng #{id}"),
                Self::ArithmeticOverflow => write!(f, "tràn số học khi tính tiền đơn hàng"),
            }
        }
    }

    impl std::error::Error for GatewayError {}

    /// Kết quả phân giải cấu hình cổng theo chuỗi dự phòng Alternative (`or_else`).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct RuntimeConfig {
        pub port: u16,
        pub source: &'static str,
    }

    /// Dữ liệu thô từ biểu mẫu đăng ký bên ngoài (chưa kiểm chứng).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct RawForm {
        pub name: String,
        pub email: String,
        pub age: String,
    }

    /// Thực thể người dùng đã vượt qua cổng kiểm chứng bất biến.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct User {
        pub name: String,
        pub email: String,
        pub age: u32,
    }

    /// Kiểm chứng tên người dùng: từ 4 đến 30 ký tự Unicode sau khi cắt khoảng trắng.
    pub fn check_name(raw: &str) -> Result<String, String> {
        let s = raw.trim();
        let len = s.chars().count();
        if len < 4 {
            Err(format!("Tên {:?} quá ngắn (cần ít nhất 4 ký tự)", s))
        } else if len > 30 {
            Err("Tên quá dài (tối đa 30 ký tự)".to_string())
        } else {
            Ok(s.to_string())
        }
    }

    /// Kiểm chứng địa chỉ thư điện tử: phải có `@`, phần tên và phần tên miền chứa `.`.
    pub fn validate_email(raw: &str) -> Result<String, String> {
        let s = raw.trim().to_lowercase();
        let Some((local, domain)) = s.split_once('@') else {
            return Err(format!("Email {:?} thiếu ký tự @", s));
        };
        if local.is_empty()
            || domain.contains('@')
            || !domain.contains('.')
            || domain.starts_with('.')
            || domain.ends_with('.')
        {
            return Err(format!("Email {:?} thiếu tên miền hợp lệ", s));
        }
        Ok(s)
    }

    /// Kiểm chứng tuổi: phải là số nguyên trong đoạn `[16, 100]`.
    pub fn check_age(raw: &str) -> Result<u32, String> {
        let s = raw.trim();
        match s.parse::<u32>() {
            Err(_) => Err(format!("Tuổi {:?} không phải số nguyên", s)),
            Ok(n) if !(16..=100).contains(&n) => {
                Err(format!("Tuổi {} nằm ngoài khoảng cho phép 16-100", n))
            }
            Ok(n) => Ok(n),
        }
    }

    /// Chiến lược A (Monad): toán tử `?` ngắn mạch ngay tại lỗi đầu tiên.
    pub fn register_short_circuit(form: &RawForm) -> Result<User, String> {
        let name = check_name(&form.name)?;
        let email = validate_email(&form.email)?;
        let age = check_age(&form.age)?;
        Ok(User { name, email, age })
    }

    /// Chiến lược B (Applicative): chạy cả ba kiểm tra độc lập và tích lũy mọi lỗi.
    pub fn register_accumulate(form: &RawForm) -> Validation<User> {
        let name = Validation::from_result(check_name(&form.name));
        let email = Validation::from_result(validate_email(&form.email));
        let age = Validation::from_result(check_age(&form.age));

        zip3(name, email, age).fmap(|(name, email, age)| User { name, email, age })
    }

    /// Nạp lô đơn đăng ký theo chiến lược `Traversable` của `Result`:
    /// dừng kéo ngay ở bản ghi hỏng đầu tiên (không kiểm tra các bản ghi phía sau).
    pub fn ingest_forms_strict(forms: &[RawForm]) -> Result<Vec<User>, String> {
        forms.iter().map(register_short_circuit).collect()
    }

    /// Nạp lô đơn đăng ký theo chiến lược `Traversable` kết hợp `Applicative`:
    /// gom toàn bộ lỗi của mọi bản ghi kèm chỉ số dòng (`1-based`).
    pub fn ingest_forms_accumulate(forms: &[RawForm]) -> Validation<Vec<User>> {
        let items = forms
            .iter()
            .enumerate()
            .map(|(idx, form)| match register_accumulate(form) {
                Validation::Valid(user) => Validation::Valid(user),
                Validation::Invalid(errs) => Validation::Invalid(
                    errs.into_iter()
                        .map(|msg| format!("Đơn #{}: {msg}", idx + 1))
                        .collect(),
                ),
            });
        sequence_validations(items)
    }

    /// Bước 1 (Monad tuần tự): phân tích mã đơn hàng dạng `"ORD-8891"`.
    pub fn parse_order_id(s: &str) -> Option<u32> {
        s.strip_prefix("ORD-")?.parse::<u32>().ok()
    }

    /// Bước 2 (Monad tuần tự): tra cứu đơn giá phụ thuộc kết quả `id` từ bước 1.
    pub fn lookup_price(id: u32) -> Option<u64> {
        match id {
            8891 => Some(250_000),
            8892 => Some(1_200_000),
            _ => None,
        }
    }

    /// Bước 3 (Monad tuần tự): cộng thuế VAT 10% dùng phép toán chống tràn số.
    pub fn apply_tax(price: u64) -> Option<u64> {
        price.checked_mul(110)?.checked_div(100)
    }

    /// Tính tổng tiền bằng phép ghép Kleisli (`parse_order_id >=> lookup_price >=> apply_tax`).
    pub fn price_order_kleisli(s: &str) -> Option<u64> {
        let step12 = kleisli_option(parse_order_id, lookup_price);
        let full = kleisli_option(step12, apply_tax);
        full(s)
    }

    /// Tính tổng tiền bằng toán tử `?` (do-notation của Rust) — tương đương hoàn toàn `and_then`.
    pub fn price_order_do(s: &str) -> Option<u64> {
        let id = parse_order_id(s)?;
        let price = lookup_price(id)?;
        apply_tax(price)
    }

    /// Minh họa nối cầu `Option` -> `Result`, `Option::transpose()` và `Bifunctor`:
    /// phân tích mã đơn hàng và tùy chọn mã giảm giá (nếu truyền vào chuỗi không phải số sẽ báo lỗi).
    pub fn price_order_with_discount(
        order_code: &str,
        discount_raw: Option<&str>,
    ) -> Result<u64, GatewayError> {
        let id = parse_order_id(order_code).ok_or_else(|| {
            GatewayError::ValidationFailed(vec![format!("Mã đơn {order_code:?} không hợp lệ")])
        })?;

        let raw_price = lookup_price(id)
            .ok_or(InfraError::CatalogUnavailable(id))
            .map_err(|_| GatewayError::OrderNotFound(id))?;

        let taxed = apply_tax(raw_price).ok_or(GatewayError::ArithmeticOverflow)?;

        // Option<&str> -> Option<Result<u64, _>> --transpose--> Result<Option<u64>, _>
        let discount: Option<u64> = discount_raw
            .map(|raw| {
                raw.trim().parse::<u64>().map_err(|_| {
                    GatewayError::ValidationFailed(vec![format!("Giảm giá {raw:?} không hợp lệ")])
                })
            })
            .transpose()?;

        Ok(taxed.saturating_sub(discount.unwrap_or(0)))
    }

    /// Phân giải cổng mạng theo chuỗi `Alternative` (`env -> file -> default`)
    /// kết hợp `Option::transpose()` và `Bifunctor::bimap`.
    pub fn resolve_port_chain(
        env_port: Option<&str>,
        file_port: Option<&str>,
        default_port: u16,
    ) -> Result<RuntimeConfig, GatewayError> {
        let parse_port = |source: &'static str, raw: &str| -> Result<RuntimeConfig, InfraError> {
            let trimmed = raw.trim();
            let port = trimmed
                .parse::<u16>()
                .map_err(|_| InfraError::InvalidPort(trimmed.to_string()))?;
            if port == 0 {
                return Err(InfraError::InvalidPort(trimmed.to_string()));
            }
            Ok(RuntimeConfig { port, source })
        };

        let from_env = env_port.map(|s| parse_port("env", s)).transpose();
        let from_file = file_port.map(|s| parse_port("config_file", s)).transpose();

        let resolved: Result<RuntimeConfig, InfraError> = match from_env {
            Err(e) => Err(e),
            Ok(Some(cfg)) => Ok(cfg),
            Ok(None) => from_file.map(|opt| {
                opt.unwrap_or(RuntimeConfig {
                    port: default_port,
                    source: "default",
                })
            }),
        };

        resolved.bimap(|cfg| cfg, |err| GatewayError::ConfigFault(err.to_string()))
    }
}

pub use algebra::{
    Bifunctor, Functor, FunctorGat, HKT, kleisli_option, kleisli_result, map_and_tag_gat,
    verify_functor_laws_option, verify_monad_laws_option,
};
pub use gateway::{
    GatewayError, InfraError, RawForm, RuntimeConfig, User, apply_tax, check_age, check_name,
    ingest_forms_accumulate, ingest_forms_strict, lookup_price, parse_order_id, price_order_do,
    price_order_kleisli, price_order_with_discount, register_accumulate, register_short_circuit,
    resolve_port_chain, validate_email,
};
pub use validation::{Validation, sequence_validations, zip2, zip3, zip4};

fn main() {
    println!("==================================================================");
    println!("   CHƯƠNG 19: FUNCTOR, APPLICATIVE, TRAVERSABLE & MONAD (RUST)    ");
    println!("==================================================================");

    // 1. Functor & Quyền sở hữu (.as_ref() giữ lại Option gốc)
    println!("\n1. FUNCTOR & .as_ref() GIỮ QUYỀN SỞ HỮU");
    let label: Option<String> = Some("Kho-HCM-01".to_string());
    let length = label.as_deref().map(str::len);
    println!("   label={label:?}, độ dài qua .as_deref().map={length:?}");

    // 2. HKT (fp-core.rs) & GAT (Rust 1.65+)
    println!("\n2. HKT MÔ PHỎNG vs GAT HIỆN ĐẠI");
    println!("   HKT Option : {:?}", Some(5i32).fmap(|x| x + 1));
    println!("   HKT Vec    : {:?}", vec![1i32, 2, 3].fmap(|x| x * 10));
    let res_ok: Result<i32, String> = Ok(7);
    println!("   HKT Result : {:?}", res_ok.fmap(|x| x - 7));
    println!("   GAT chung  : {:?}", map_and_tag_gat(Some(42)));
    println!("   GAT Vec    : {:?}", map_and_tag_gat(vec![10, 20]));

    // 3. Bifunctor & Chuyển tầng lỗi
    println!("\n3. BIFUNCTOR — HAI CHÂN CỦA RESULT");
    let raw_infra: Result<u16, InfraError> = Err(InfraError::InvalidPort("abc".into()));
    let mapped = raw_infra.bimap(u32::from, |e| GatewayError::ConfigFault(e.to_string()));
    println!("   Bimap Err  : {mapped:?}");

    // 4. Monad: and_then, Kleisli & `?`
    println!("\n4. ĐƠN NGUYÊN — and_then, KLEISLI & TOÁN TỬ ?");
    for id in ["ORD-8891", "ORD-9999", "SAI-DINH-DANG"] {
        println!(
            "   {id:>14} -> and_then={:?}, kleisli={:?}, ?={:?}",
            parse_order_id(id)
                .and_then(lookup_price)
                .and_then(apply_tax),
            price_order_kleisli(id),
            price_order_do(id),
        );
    }

    // 5. Ba luật Monad & Hai luật Functor
    println!("\n5. KIỂM CHỨNG LUẬT ĐẠI SỐ");
    assert!(verify_functor_laws_option(Some(10), |a| a + 3, |b| b * 2));
    assert!(verify_monad_laws_option(
        5,
        Some(5),
        |n| Some(n + 1),
        |n| if n % 2 == 0 { Some(n / 2) } else { None }
    ));
    println!("   Functor (F1, F2) & Monad (M1, M2, M3) trên Option: ĐẠT ✓");

    // 6. Traversable & Alternative
    println!("\n6. TRAVERSABLE (collect / transpose) & ALTERNATIVE (or_else)");
    let strict_nums: Result<Vec<i32>, _> = ["10", "20", "30"]
        .iter()
        .map(|s| s.parse::<i32>())
        .collect();
    let cfg = resolve_port_chain(None, Some("8080"), 3000);
    let with_discount = price_order_with_discount("ORD-8891", Some("25000"));
    println!("   Traversable OK : {strict_nums:?}");
    println!("   Alternative Cfg: {cfg:?}");
    println!("   Discount Total : {with_discount:?}");

    // 7. Đối chiếu Monad ngắn mạch vs Applicative tích lũy lỗi
    println!("\n7. NGẮN MẠCH (Monad ?) vs TÍCH LŨY LỖI (Applicative Validation)");
    let bad_form = RawForm {
        name: "An".into(),
        email: "an-tai-gmail".into(),
        age: "mười tám".into(),
    };
    println!(
        "   [A] Monad `?`     : {:?}",
        register_short_circuit(&bad_form)
    );
    println!(
        "   [B] Validation    : {:?}",
        register_accumulate(&bad_form)
    );
    println!(
        "   [C] Batch 2 đơn   : {:?}",
        ingest_forms_accumulate(&[
            bad_form.clone(),
            RawForm {
                name: "Nguyễn Văn An".into(),
                email: "An@Example.COM".into(),
                age: "28".into(),
            }
        ])
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::size_of;
    use std::num::NonZeroU32;

    #[test]
    #[allow(clippy::map_identity)]
    fn functor_identity_law_holds_for_option_result_vec() {
        for x in [Some(1i32), Some(-7), None] {
            assert_eq!(x.map(|a| a), x);
        }
        let ok: Result<i32, &str> = Ok(42);
        let err: Result<i32, &str> = Err("err");
        assert_eq!(ok.map(|a| a), ok);
        assert_eq!(err.map(|a| a), err);

        let v = vec![10, 20, 30];
        assert_eq!(v.clone().fmap(|a| a), v);
    }

    #[test]
    fn functor_composition_law_holds_for_option_result_vec() {
        let f = |a: i32| a + 3;
        let g = |a: i32| a * 2;
        for x in [Some(0i32), Some(10), Some(-4), None] {
            assert!(verify_functor_laws_option(x, f, g));
        }
        let v = vec![1, 2, 3];
        assert_eq!(v.clone().fmap(f).fmap(g), v.fmap(|a| g(f(a))));
    }

    #[test]
    fn hkt_generic_functor_works_for_four_types() {
        assert_eq!(Some(5i32).fmap(|x| x + 1), Some(6));
        assert_eq!(vec![1i32, 2, 3].fmap(|x| x * 10), vec![10, 20, 30]);
        let r: Result<i32, String> = Ok(7);
        assert_eq!(r.fmap(|x| x - 7), Ok(0));
        assert_eq!(
            Validation::pure(9i32).fmap(|x| x * 2),
            Validation::Valid(18)
        );
    }

    #[test]
    fn gat_functor_lifts_polymorphic_function() {
        assert_eq!(map_and_tag_gat(Some(7)), Some("#7".to_string()));
        assert_eq!(map_and_tag_gat(None::<i32>), None);
        assert_eq!(
            map_and_tag_gat(vec![1, 2]),
            vec!["#1".to_string(), "#2".to_string()]
        );
        let res: Result<i32, &str> = Err("lỗi");
        assert_eq!(map_and_tag_gat(res), Err("lỗi"));
    }

    #[test]
    fn bifunctor_bimap_and_map_err_preserve_laws() {
        let ok: Result<i32, InfraError> = Ok(10);
        let err: Result<i32, InfraError> = Err(InfraError::MissingEnvKey("APP_PORT"));

        assert_eq!(
            ok.bimap(|x| x * 2, |e| GatewayError::ConfigFault(e.to_string())),
            Ok(20)
        );
        assert_eq!(
            err.bimap(|x| x * 2, |e| GatewayError::ConfigFault(e.to_string())),
            Err(GatewayError::ConfigFault(
                "thiếu biến môi trường `APP_PORT`".into()
            ))
        );
    }

    #[test]
    fn validation_functor_maps_valid_and_preserves_errors() {
        let valid = Validation::pure(10).fmap(|x| x + 5);
        assert_eq!(valid, Validation::Valid(15));

        let invalid: Validation<i32> = Validation::Invalid(vec!["lỗi A".into(), "lỗi B".into()]);
        let mapped = invalid.fmap(|x| x + 5);
        assert_eq!(mapped.errors(), &["lỗi A".to_string(), "lỗi B".to_string()]);
    }

    #[test]
    fn applicative_identity_and_homomorphism_laws() {
        let id = |x: i32| x;
        assert_eq!(
            Validation::pure(id).ap(Validation::pure(42)),
            Validation::Valid(42)
        );

        let err: Validation<i32> = Validation::Invalid(vec!["e1".into()]);
        assert_eq!(Validation::pure(id).ap(err.clone()), err);

        // Homomorphism: pure(f).ap(pure(x)) == pure(f(x))
        let f = |x: i32| x * 3 + 1;
        assert_eq!(
            Validation::pure(f).ap(Validation::pure(5)),
            Validation::pure(f(5))
        );

        // Tích lũy lỗi từ cả nhánh hàm lẫn nhánh đối số
        let bad_fn: Validation<fn(i32) -> i32> = Validation::Invalid(vec!["thiếu hàm".into()]);
        let bad_arg: Validation<i32> = Validation::Invalid(vec!["thiếu tham số".into()]);
        assert_eq!(
            bad_fn.ap(bad_arg),
            Validation::Invalid(vec!["thiếu hàm".into(), "thiếu tham số".into()])
        );
    }

    #[test]
    fn applicative_collects_all_three_errors() {
        let form = RawForm {
            name: "An".into(),
            email: "khong-co-a-cong".into(),
            age: "abc".into(),
        };
        match register_accumulate(&form) {
            Validation::Invalid(errors) => {
                assert_eq!(errors.len(), 3, "Phải gom đủ 3 lỗi, nhận được {:?}", errors)
            }
            Validation::Valid(_) => panic!("Đơn hỏng mà lại được chấp nhận!"),
        }
    }

    #[test]
    fn applicative_partial_failures_preserve_order() {
        let two_bad = RawForm {
            name: "Minh Anh".into(),
            email: "user@nodot".into(),
            age: "15".into(),
        };
        let res = register_accumulate(&two_bad);
        assert!(!res.is_valid());
        assert_eq!(res.errors().len(), 2);
        assert!(res.errors()[0].contains("tên miền"));
        assert!(res.errors()[1].contains("16-100"));
    }

    #[test]
    fn monad_reports_only_first_error() {
        let form = RawForm {
            name: "An".into(),
            email: "khong-co-a-cong".into(),
            age: "abc".into(),
        };
        let err = register_short_circuit(&form).unwrap_err();
        assert!(
            err.contains("quá ngắn"),
            "Phải là lỗi ĐẦU TIÊN, nhận: {err}"
        );
    }

    #[test]
    fn valid_order_passes_both_strategies() {
        let form = RawForm {
            name: "Nguyễn Văn An".into(),
            email: " An.Nguyen@Example.COM ".into(),
            age: " 28 ".into(),
        };
        let expected = User {
            name: "Nguyễn Văn An".to_string(),
            email: "an.nguyen@example.com".to_string(),
            age: 28,
        };
        assert_eq!(register_short_circuit(&form), Ok(expected.clone()));
        assert_eq!(register_accumulate(&form), Validation::Valid(expected));
    }

    #[test]
    fn form_boundary_conditions_unicode_length_and_age_limits() {
        // Tên 4 ký tự Unicode ("Bình" = 4 chars, nhiều hơn 4 bytes UTF-8) phải ĐẠT
        let min_ok = RawForm {
            name: "Bình".into(),
            email: "a@b.vn".into(),
            age: "16".into(),
        };
        assert!(register_short_circuit(&min_ok).is_ok());

        let max_name = "A".repeat(30);
        let max_ok = RawForm {
            name: max_name,
            email: "ok@domain.org".into(),
            age: "100".into(),
        };
        assert!(register_short_circuit(&max_ok).is_ok());

        // Vượt biên tên 31 ký tự, email sai dạng ".@." hoặc có hai '@', tuổi 101
        let over_max = RawForm {
            name: "A".repeat(31),
            email: "a@.com".into(),
            age: "101".into(),
        };
        let errs = register_accumulate(&over_max).into_result().unwrap_err();
        assert_eq!(errs.len(), 3);
        assert!(validate_email("user.name@nodot").is_err());
        assert!(validate_email("a@b@c.com").is_err());
        assert!(validate_email("@domain.com").is_err());
    }

    #[test]
    #[allow(clippy::bind_instead_of_map)]
    fn monad_left_and_right_identity_option_and_result() {
        let f = |n: i32| if n > 0 { Some(n * 2) } else { None };
        for a in [-3i32, 0, 5, 100] {
            assert_eq!(Some(a).and_then(f), f(a));
        }
        for m in [Some(1i32), None] {
            assert_eq!(m.and_then(Some), m);
        }

        let rf = |n: i32| if n > 0 { Ok(n * 2) } else { Err("âm") };
        assert_eq!(Ok::<i32, &str>(5).and_then(rf), rf(5));
        assert_eq!(Ok::<i32, &str>(5).and_then(Ok), Ok(5));
        assert_eq!(Err::<i32, &str>("e").and_then(Ok), Err("e"));
    }

    #[test]
    fn monad_associativity_option_and_result() {
        let f = |n: i32| if n >= 0 { Some(n + 1) } else { None };
        let g = |n: i32| if n % 2 == 0 { Some(n / 2) } else { None };
        for m in [Some(-5i32), Some(0), Some(3), Some(8), None] {
            assert!(verify_monad_laws_option(3, m, f, g));
        }

        let rf = |n: i32| if n >= 0 { Ok(n + 1) } else { Err("âm") };
        let rg = |n: i32| if n % 2 == 0 { Ok(n / 2) } else { Err("lẻ") };
        for m in [Ok(-1), Ok(0), Ok(3), Err("sẵn")] {
            assert_eq!(
                m.and_then(rf).and_then(rg),
                m.and_then(|x| rf(x).and_then(rg))
            );
        }
    }

    #[test]
    #[allow(clippy::map_flatten)]
    fn bind_equals_map_then_flatten_for_option_and_result() {
        let f = |n: i32| if n > 0 { Some(n * 10) } else { None };
        for x in [Some(4i32), Some(-1), None] {
            assert_eq!(x.and_then(f), x.map(f).flatten());
        }

        let rf = |n: i32| {
            if n > 0 {
                Ok(n * 10)
            } else {
                Err("không dương")
            }
        };
        for r in [Ok(4i32), Ok(-1), Err("gốc")] {
            assert_eq!(r.and_then(rf), r.map(rf).flatten());
        }
    }

    #[test]
    fn kleisli_composition_matches_and_then_and_do_notation() {
        for code in [
            "ORD-8891", "ORD-8892", "ORD-9999", "BAD-8891", "ORD-abc", "",
        ] {
            let direct = parse_order_id(code)
                .and_then(lookup_price)
                .and_then(apply_tax);
            assert_eq!(price_order_kleisli(code), direct);
            assert_eq!(price_order_do(code), direct);
        }
        assert_eq!(price_order_do("ORD-8891"), Some(275_000));

        // Kiểm chứng kleisli_result ngắn mạch đúng ở bước đầu
        let step1 = |s: &str| s.parse::<i32>().map_err(|_| "lỗi parse");
        let step2 = |n: i32| {
            if n > 0 {
                Ok(100 / n)
            } else {
                Err("lỗi chia 0")
            }
        };
        let composed = kleisli_result(step1, step2);
        assert_eq!(composed("5"), Ok(20));
        assert_eq!(composed("0"), Err("lỗi chia 0"));
        assert_eq!(composed("x"), Err("lỗi parse"));
    }

    #[test]
    fn apply_tax_checked_arithmetic_prevents_overflow() {
        assert_eq!(apply_tax(0), Some(0));
        assert_eq!(apply_tax(1_000), Some(1_100));
        assert_eq!(apply_tax(u64::MAX), None);
    }

    #[test]
    fn traversable_collect_result_and_option_short_circuit() {
        let good: Result<Vec<i32>, _> = ["1", "2", "3"].iter().map(|s| s.parse::<i32>()).collect();
        assert_eq!(good, Ok(vec![1, 2, 3]));

        // Ngắn mạch: phần tử thứ 2 lỗi khiến phần tử thứ 3 không được chạm tới
        let mut visited = 0usize;
        let bad: Result<Vec<i32>, _> = ["1", "x", "3"]
            .iter()
            .map(|s| {
                visited += 1;
                s.parse::<i32>()
            })
            .collect();
        assert!(bad.is_err());
        assert_eq!(
            visited, 2,
            "Traversable Result phải dừng ngay tại phần tử lỗi thứ 2"
        );

        let with_none: Option<Vec<i32>> = vec![Some(1), None].into_iter().collect();
        assert_eq!(with_none, None);
    }

    #[test]
    fn traversable_transpose_option_result_both_directions() {
        let some_ok: Option<Result<i32, &str>> = Some(Ok(9));
        assert_eq!(some_ok.transpose(), Ok(Some(9)));

        let some_err: Option<Result<i32, &str>> = Some(Err("sai"));
        assert_eq!(some_err.transpose(), Err("sai"));

        let none_res: Option<Result<i32, &str>> = None;
        assert_eq!(none_res.transpose(), Ok(None));

        let ok_none: Result<Option<i32>, &str> = Ok(None);
        assert_eq!(ok_none.transpose(), None);

        assert_eq!(
            price_order_with_discount("ORD-8891", Some("25000")),
            Ok(250_000)
        );
        assert_eq!(price_order_with_discount("ORD-8891", None), Ok(275_000));
        assert!(matches!(
            price_order_with_discount("ORD-8891", Some("abc")),
            Err(GatewayError::ValidationFailed(_))
        ));
        assert_eq!(
            price_order_with_discount("ORD-9999", None),
            Err(GatewayError::OrderNotFound(9999))
        );
    }

    #[test]
    fn batch_ingest_strict_vs_accumulate_contrast() {
        let forms = vec![
            RawForm {
                name: "An".into(),
                email: "bad".into(),
                age: "x".into(),
            },
            RawForm {
                name: "Bình Minh".into(),
                email: "b@c.vn".into(),
                age: "22".into(),
            },
            RawForm {
                name: "Lan".into(),
                email: "ok@d.vn".into(),
                age: "12".into(),
            },
        ];
        // Traversable Result dừng ngay ở Đơn #1
        assert!(ingest_forms_strict(&forms).is_err());

        // Applicative Validation gom 3 lỗi ở Đơn #1 + 2 lỗi ở Đơn #3 = 5 lỗi
        let batch_val = ingest_forms_accumulate(&forms);
        assert!(!batch_val.is_valid());
        assert_eq!(batch_val.errors().len(), 5);
        assert!(batch_val.errors()[0].starts_with("Đơn #1:"));
        assert!(batch_val.errors()[3].starts_with("Đơn #3:"));
    }

    #[test]
    fn alternative_lazy_fallback_resolves_priority_and_invalid_env() {
        assert_eq!(
            resolve_port_chain(Some("9000"), Some("8080"), 3000),
            Ok(RuntimeConfig {
                port: 9000,
                source: "env"
            })
        );
        assert_eq!(
            resolve_port_chain(None, Some(" 8080 "), 3000),
            Ok(RuntimeConfig {
                port: 8080,
                source: "config_file"
            })
        );
        assert_eq!(
            resolve_port_chain(None, None, 3000),
            Ok(RuntimeConfig {
                port: 3000,
                source: "default"
            })
        );
        // Nếu biến môi trường tồn tại nhưng sai định dạng -> phải báo lỗi (không âm thầm rơi về default)
        assert!(matches!(
            resolve_port_chain(Some("0"), Some("8080"), 3000),
            Err(GatewayError::ConfigFault(_))
        ));
    }

    #[test]
    fn as_ref_and_as_deref_avoid_moving_option_string() {
        let raw_opt: Option<String> = Some("rust-2024".to_string());
        let len_opt = raw_opt.as_ref().map(|s| s.len());
        let upper_opt = raw_opt.as_deref().map(str::to_ascii_uppercase);
        assert_eq!(len_opt, Some(9));
        assert_eq!(upper_opt, Some("RUST-2024".to_string()));
        // `raw_opt` vẫn còn nguyên quyền sở hữu!
        assert_eq!(raw_opt.as_deref(), Some("rust-2024"));
    }

    #[test]
    fn npo_and_option_stack_layout_sizes() {
        // Null Pointer Optimization: Option<&User> và Option<NonZeroU32> có chi phí thẻ 0 byte!
        assert_eq!(size_of::<Option<&User>>(), size_of::<&User>());
        assert_eq!(size_of::<Option<NonZeroU32>>(), size_of::<NonZeroU32>());
        assert_eq!(size_of::<Option<String>>(), size_of::<String>());
        // Với i32 (không có mẫu bit cấm), Option<i32> cần thêm thẻ phân biệt -> 8 bytes
        assert_eq!(size_of::<Option<i32>>(), 8);
    }

    #[test]
    fn zero_cost_kleisli_closure_stack_footprint() {
        let pipeline = kleisli_option(parse_order_id, lookup_price);
        // Function items là ZST (0 byte), nên closure ghép chúng cũng là ZST (0 byte trên Stack)!
        assert_eq!(size_of_val(&pipeline), 0);
        assert_eq!(pipeline("ORD-8892"), Some(1_200_000));
    }
}
