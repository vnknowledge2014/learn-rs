#![forbid(unsafe_code)]

//! Chương 17: Hàm bậc cao & Mẫu thiết kế lập trình hàm trong Rust 2024.
//!
//! Kiến trúc 3 mô-đun thuần `std`:
//! - `factories`: Con trỏ hàm `fn` vs `impl Fn` (kèm quy tắc `use<...>` của Rust 2024)
//!   vs phân phối động `Box<dyn Fn>` và sổ đăng ký chính sách dị chủng `PolicyRegistry`.
//! - `profile`: Đường ống kết hợp (`Option`/`Result` combinators) phá vỡ "Kim tự tháp
//!   tử thần" cùng Lập trình Hai đường ray (Railway-Oriented Programming).
//! - `decorators`: Mẫu Decorator / Middleware (`measure_exec_time`, `with_audit_trail`,
//!   `with_retry`, `with_fallback`, `apply_with_hooks`) tách lõi thuần túy khỏi vỏ đo lường.

pub mod factories {
    /// Áp dụng một con trỏ hàm thuần túy `fn(i32) -> i32` (kích thước `8` byte trên 64-bit,
    /// không thể bắt giữ biến môi trường).
    pub fn apply_fn_ptr(pointer: fn(i32) -> i32, value: i32) -> i32 {
        pointer(value)
    }

    /// Áp dụng hàm bậc cao tổng quát nhận `F: Fn(i32) -> i32` (chấp nhận cả `fn` lẫn closure
    /// bắt giữ môi trường, được đơn hình hóa tĩnh không chi phí).
    pub fn apply_generic<F: Fn(i32) -> i32>(action: F, value: i32) -> i32 {
        action(value)
    }

    /// Xưởng phân phối tĩnh (`-> impl Fn`): đóng gói `factor` bằng `move` thành một kiểu
    /// closure duy nhất trên Stack.
    pub fn make_multiplier(factor: i32) -> impl Fn(i32) -> i32 {
        move |x| x * factor
    }

    /// Tạo closure kiểm tra độ dài chuỗi theo số ký tự Unicode (`chars().count()`) sau `.trim()`.
    pub fn make_length_checker(min: usize, max: usize) -> impl Fn(&str) -> bool {
        move |text: &str| {
            let length = text.trim().chars().count();
            length >= min && length <= max
        }
    }

    /// Tạo closure kiểm tra từ cấm không phân biệt hoa/thường; dùng `move` chuyển sở hữu
    /// `Vec<&'static str>` vào closure nhưng thân chỉ đọc nên vẫn đạt chuẩn `Fn`.
    pub fn make_banned_word_filter(banned_words: Vec<&'static str>) -> impl Fn(&str) -> bool {
        move |text: &str| {
            let lowercase = text.to_lowercase();
            !banned_words.iter().any(|&word| lowercase.contains(word))
        }
    }

    /// Xưởng mượn vòng đời `'a`: khai báo tường minh `+ use<'a>` theo chuẩn Rust 2024 để
    /// giữ tham chiếu `&'a str` mà không cấp phát `String`.
    pub fn make_prefix_checker<'a>(prefix: &'a str) -> impl Fn(&str) -> bool + use<'a> {
        move |text: &str| text.starts_with(prefix)
    }

    /// Xưởng sở hữu độc lập: dùng `+ use<>` của Rust 2024 để cắt đứt ràng buộc vòng đời
    /// với tham số đầu vào `prefix: &str` nhờ đã sao chép sang `String` sở hữu.
    pub fn make_owned_prefix_checker(prefix: &str) -> impl Fn(&str) -> bool + use<> {
        let owned = prefix.to_string();
        move |text: &str| text.starts_with(&owned)
    }

    /// Xưởng phân phối động (`Box<dyn Fn>`): bắt buộc dùng khi hai nhánh `if/else` trả về
    /// hai kiểu closure ẩn danh khác nhau.
    pub fn make_case_converter(uppercase: bool) -> Box<dyn Fn(&str) -> String> {
        if uppercase {
            Box::new(|s| s.to_uppercase())
        } else {
            Box::new(|s| s.to_lowercase())
        }
    }

    /// Ghép hai vị từ `&str -> bool` thành một vị từ hợp nhất theo phép hội (`&&`).
    pub fn compose_predicates<A, B>(first: A, second: B) -> impl Fn(&str) -> bool
    where
        A: Fn(&str) -> bool,
        B: Fn(&str) -> bool,
    {
        move |text: &str| first(text) && second(text)
    }

    /// Đảo ngược kết quả của một vị từ bất kỳ.
    pub fn negate_predicate<P>(pred: P) -> impl Fn(&str) -> bool
    where
        P: Fn(&str) -> bool,
    {
        move |text: &str| !pred(text)
    }

    /// Bí danh kiểu cho hàm kiểm tra quy tắc đóng gói qua `Box<dyn Fn>`.
    pub type RuleCheckFn = Box<dyn Fn(&str) -> Result<(), &'static str>>;

    /// Một quy tắc kiểm tra đặt tên, đóng gói closure dị chủng qua `Box<dyn Fn>`.
    pub struct PolicyRule {
        name: &'static str,
        check: RuleCheckFn,
    }

    impl PolicyRule {
        /// Đóng gói một closure kiểm tra bất kỳ có vòng đời `'static` vào `PolicyRule`.
        pub fn new<F>(name: &'static str, check: F) -> Self
        where
            F: Fn(&str) -> Result<(), &'static str> + 'static,
        {
            Self {
                name,
                check: Box::new(check),
            }
        }

        /// Tên định danh của quy tắc.
        pub fn name(&self) -> &'static str {
            self.name
        }

        /// Thực thi quy tắc lên chuỗi đầu vào.
        pub fn evaluate(&self, input: &str) -> Result<(), &'static str> {
            (self.check)(input)
        }
    }

    /// Sổ đăng ký chứa nhiều quy tắc kiểm tra khác kiểu nhau trong cùng một `Vec`.
    #[derive(Default)]
    pub struct PolicyRegistry {
        rules: Vec<PolicyRule>,
    }

    impl PolicyRegistry {
        /// Tạo sổ đăng ký rỗng.
        pub fn new() -> Self {
            Self { rules: Vec::new() }
        }

        /// Thêm một quy tắc mới vào cuối chuỗi kiểm tra.
        pub fn add_rule(&mut self, rule: PolicyRule) {
            self.rules.push(rule);
        }

        /// Số lượng quy tắc đã đăng ký.
        pub fn len(&self) -> usize {
            self.rules.len()
        }

        /// Kiểm tra sổ đăng ký có rỗng hay không.
        pub fn is_empty(&self) -> bool {
            self.rules.is_empty()
        }

        /// Đánh giá ngắn mạch (`try_for_each`): dừng ngay tại quy tắc đầu tiên vi phạm.
        pub fn check_fail_fast(&self, input: &str) -> Result<(), (&'static str, &'static str)> {
            self.rules
                .iter()
                .try_for_each(|rule| rule.evaluate(input).map_err(|reason| (rule.name(), reason)))
        }

        /// Đánh giá đầy đủ mọi quy tắc và gom toàn bộ danh sách lỗi vi phạm.
        pub fn check_all(&self, input: &str) -> Vec<(&'static str, &'static str)> {
            self.rules
                .iter()
                .filter_map(|rule| {
                    rule.evaluate(input)
                        .err()
                        .map(|reason| (rule.name(), reason))
                })
                .collect()
        }
    }
}

pub mod profile {
    use std::fmt::{self, Display};

    use crate::factories::PolicyRegistry;

    /// Hồ sơ thô chưa qua kiểm chứng từ người dùng.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct RawProfile {
        pub username: Option<String>,
        pub email: Option<String>,
        pub age_text: Option<String>,
    }

    /// Hồ sơ đã làm sạch và xác thực hợp lệ.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct ValidProfile {
        pub username: String,
        pub email: String,
        pub age: u32,
    }

    /// Lỗi có cấu trúc khi xác thực hồ sơ bằng đường ống nghiêm ngặt.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum ProfileError {
        MissingField(&'static str),
        InvalidUsername {
            rule: &'static str,
            reason: &'static str,
        },
        InvalidEmail(&'static str),
        InvalidAge {
            raw: String,
            reason: &'static str,
        },
    }

    impl Display for ProfileError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::MissingField(field) => write!(f, "thiếu trường bắt buộc '{field}'"),
                Self::InvalidUsername { rule, reason } => {
                    write!(f, "tên đăng nhập vi phạm quy tắc '{rule}': {reason}")
                }
                Self::InvalidEmail(reason) => write!(f, "email không hợp lệ: {reason}"),
                Self::InvalidAge { raw, reason } => {
                    write!(f, "tuổi '{raw}' không hợp lệ: {reason}")
                }
            }
        }
    }

    impl std::error::Error for ProfileError {}

    /// Đường ống `Option` thuần túy phân tích chuỗi tuổi nằm trong khoảng `[min..=max]`.
    pub fn parse_age(input: Option<&str>, min: u32, max: u32) -> Option<u32> {
        input
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .and_then(|s| s.parse::<u32>().ok())
            .filter(|&age| (min..=max).contains(&age))
    }

    /// Đường ống xác thực phẳng phiu bằng combinators trên `Option`/`Result` và toán tử `?`.
    pub fn validate_profile(
        profile: &RawProfile,
        check_name: &impl Fn(&str) -> bool,
        check_banned_words: &impl Fn(&str) -> bool,
    ) -> Result<ValidProfile, &'static str> {
        let valid_name = profile
            .username
            .as_deref()
            .map(str::trim)
            .filter(|s| check_name(s))
            .filter(|s| check_banned_words(s))
            .map(str::to_string)
            .ok_or("Tên đăng nhập không hợp lệ hoặc chứa từ cấm!")?;

        let valid_email = profile
            .email
            .as_deref()
            .map(str::trim)
            .filter(|s| s.contains('@') && s.contains('.'))
            .map(str::to_lowercase)
            .ok_or("Địa chỉ Email sai định dạng!")?;

        let valid_age = parse_age(profile.age_text.as_deref(), 16, 100)
            .ok_or("Độ tuổi phải là số nguyên từ 16 đến 100!")?;

        Ok(ValidProfile {
            username: valid_name,
            email: valid_email,
            age: valid_age,
        })
    }

    /// Xác thực hồ sơ nghiêm ngặt kết hợp `PolicyRegistry` động và lỗi có cấu trúc `ProfileError`.
    pub fn validate_profile_strict(
        profile: &RawProfile,
        username_rules: &PolicyRegistry,
    ) -> Result<ValidProfile, ProfileError> {
        let trimmed_name = profile
            .username
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or(ProfileError::MissingField("username"))?;

        username_rules
            .check_fail_fast(trimmed_name)
            .map_err(|(rule, reason)| ProfileError::InvalidUsername { rule, reason })?;

        let valid_email = profile
            .email
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or(ProfileError::MissingField("email"))
            .and_then(|s| {
                let mut parts = s.split('@');
                let local = parts.next().unwrap_or("");
                let domain = parts.next().unwrap_or("");
                if local.is_empty()
                    || domain.is_empty()
                    || parts.next().is_some()
                    || !domain.contains('.')
                {
                    Err(ProfileError::InvalidEmail("phải có dạng local@domain.tld"))
                } else {
                    Ok(s.to_lowercase())
                }
            })?;

        let raw_age = profile
            .age_text
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or(ProfileError::MissingField("age_text"))?;

        let valid_age = raw_age
            .parse::<u32>()
            .map_err(|_| ProfileError::InvalidAge {
                raw: raw_age.to_string(),
                reason: "không phải số nguyên không dấu",
            })
            .and_then(|age| {
                if (16..=100).contains(&age) {
                    Ok(age)
                } else {
                    Err(ProfileError::InvalidAge {
                        raw: raw_age.to_string(),
                        reason: "nằm ngoài khoảng 16..=100",
                    })
                }
            })?;

        Ok(ValidProfile {
            username: trimmed_name.to_string(),
            email: valid_email,
            age: valid_age,
        })
    }

    /// Lỗi đọc cấu hình trong mô hình Lập trình Hai đường ray (ROP).
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum ConfigError {
        MissingPortKey,
        InvalidPort(String),
    }

    impl Display for ConfigError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::MissingPortKey => write!(f, "thiếu khóa cấu hình 'port='"),
                Self::InvalidPort(detail) => write!(f, "giá trị cổng không hợp lệ: {detail}"),
            }
        }
    }

    impl std::error::Error for ConfigError {}

    /// Cấu hình đầu cuối sau khi đi qua đường ray ROP.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct EndpointConfig {
        pub port: u16,
        pub used_fallback: bool,
    }

    /// Hàm ghi tàu cấp 1: trích giá trị sau tiền tố `port=`.
    pub fn read_port_value(raw: &str) -> Result<String, String> {
        raw.strip_prefix("port=")
            .map(str::to_string)
            .ok_or_else(|| String::from("thiếu khóa port"))
    }

    /// Hàm ghi tàu cấp 2: phân tích số cổng `u16` khác 0.
    pub fn parse_port(raw: &str) -> Result<u16, String> {
        let port = raw.parse::<u16>().map_err(|e| e.to_string())?;
        if port == 0 {
            Err(String::from("cổng phải lớn hơn 0"))
        } else {
            Ok(port)
        }
    }

    /// Đường ống ROP đầy đủ kết hợp 4 hình dạng hàm (`and_then`, `map`, `inspect`, `map_err`, `or_else`).
    pub fn load_endpoint_config(
        raw: &str,
        audit_log: &mut Vec<String>,
    ) -> Result<EndpointConfig, ConfigError> {
        read_port_value(raw)
            .map(|s| s.trim().to_string())
            .and_then(|s| parse_port(&s))
            .inspect(|port| audit_log.push(format!("Cổng hợp lệ: {port}")))
            .map(|port| EndpointConfig {
                port,
                used_fallback: false,
            })
            .map_err(|msg| {
                if msg.contains("thiếu khóa port") {
                    ConfigError::MissingPortKey
                } else {
                    ConfigError::InvalidPort(msg)
                }
            })
            .or_else(|err| match err {
                ConfigError::InvalidPort(detail) => {
                    audit_log.push(format!("Dự phòng cổng 8080 thay cho lỗi ({detail})"));
                    Ok(EndpointConfig {
                        port: 8080,
                        used_fallback: true,
                    })
                }
                ConfigError::MissingPortKey => Err(err),
            })
    }
}

pub mod decorators {
    use std::fmt::{self, Display};
    use std::time::Instant;

    /// Lớp vỏ mệnh lệnh đo thời gian thực thi của một hành động `FnOnce() -> T` bất kỳ
    /// và trả nguyên vẹn giá trị gốc.
    pub fn measure_exec_time<F, T>(task_name: &str, action: F) -> T
    where
        F: FnOnce() -> T,
    {
        println!(">>> [KIỂM TOÁN] Bắt đầu thực thi: {task_name}");
        let start = Instant::now();
        let result = action();
        let elapsed = start.elapsed();
        println!(">>> [KIỂM TOÁN] Hoàn thành '{task_name}' trong: {elapsed:?}");
        result
    }

    /// Bản ghi kiểm toán tất định không phụ thuộc đồng hồ hệ thống.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct AuditEntry {
        pub task: String,
        pub succeeded: bool,
        pub detail: String,
    }

    /// Decorator ghi dấu kiểm toán tất định cho một tác vụ trả về `Result<T, E>`.
    pub fn with_audit_trail<F, T, E>(
        task: &str,
        log: &mut Vec<AuditEntry>,
        action: F,
    ) -> Result<T, E>
    where
        F: FnOnce() -> Result<T, E>,
        E: Display,
    {
        let outcome = action();
        match &outcome {
            Ok(_) => log.push(AuditEntry {
                task: task.to_string(),
                succeeded: true,
                detail: String::from("OK"),
            }),
            Err(err) => log.push(AuditEntry {
                task: task.to_string(),
                succeeded: false,
                detail: err.to_string(),
            }),
        }
        outcome
    }

    /// Lỗi tổng hợp của chính sách thử lại.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub enum RetryError<E> {
        ZeroAttempts,
        Exhausted { attempts: usize, last_error: E },
    }

    impl<E: Display> Display for RetryError<E> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::ZeroAttempts => write!(f, "số lần thử tối đa phải >= 1"),
                Self::Exhausted {
                    attempts,
                    last_error,
                } => write!(f, "thất bại sau {attempts} lần thử, lỗi cuối: {last_error}"),
            }
        }
    }

    impl<E: Display + fmt::Debug> std::error::Error for RetryError<E> {}

    /// Hàm bậc cao thử lại tối đa `max_attempts` lần, truyền chỉ số lượt thử `1..=max_attempts`
    /// vào closure `FnMut` và dừng ngay ở lần thành công đầu tiên.
    pub fn with_retry<Op, T, E>(max_attempts: usize, mut op: Op) -> Result<T, RetryError<E>>
    where
        Op: FnMut(usize) -> Result<T, E>,
    {
        if max_attempts == 0 {
            return Err(RetryError::ZeroAttempts);
        }
        let mut last_error = None;
        for attempt in 1..=max_attempts {
            match op(attempt) {
                Ok(value) => return Ok(value),
                Err(err) => last_error = Some(err),
            }
        }
        Err(RetryError::Exhausted {
            attempts: max_attempts,
            last_error: last_error.expect("max_attempts >= 1 luôn chạy ít nhất một lần"),
        })
    }

    /// Hàm bậc cao dự phòng lười biếng: `fallback` chỉ chạy khi `primary` trả `Err`.
    pub fn with_fallback<F, G, T, E>(primary: F, fallback: G) -> Result<T, E>
    where
        F: FnOnce() -> Result<T, E>,
        G: FnOnce(E) -> Result<T, E>,
    {
        primary().or_else(fallback)
    }

    /// Khuôn mẫu Middleware bọc trước/sau quanh một handler sở hữu `Req -> Res`.
    pub fn apply_with_hooks<Req, Res, B, H, A>(req: Req, before: B, handler: H, after: A) -> Res
    where
        B: FnOnce(&Req),
        H: FnOnce(Req) -> Res,
        A: FnOnce(&Res),
    {
        before(&req);
        let res = handler(req);
        after(&res);
        res
    }
}

pub use decorators::*;
pub use factories::*;
pub use profile::*;

fn double_i32(x: i32) -> i32 {
    x * 2
}

fn main() {
    println!("============================================================");
    println!("   CHƯƠNG 17: HÀM BẬC CAO & MẪU THIẾT KẾ LẬP TRÌNH HÀM     ");
    println!("============================================================");

    // 1. Con trỏ hàm `fn` vs Generic `impl Fn` & Nhà máy Tĩnh/Động
    let times_three = make_multiplier(3);
    println!(
        "1. fn_ptr(10)={}, generic_closure(10)={}",
        apply_fn_ptr(double_i32, 10),
        apply_generic(&times_three, 10)
    );

    let check_name_length = make_length_checker(4, 15);
    let check_banned_words = make_banned_word_filter(vec!["admin", "root", "lua_dao"]);
    let prefix = String::from("vn_");
    let borrowed_prefix = make_prefix_checker(&prefix);
    let owned_prefix = make_owned_prefix_checker("dev_");
    let combined_tag = compose_predicates(negate_predicate(owned_prefix), borrowed_prefix);
    println!(
        "2. Kiểm tra nhãn 'vn_an': {}, đổi chữ hoa: {}",
        combined_tag("vn_an"),
        make_case_converter(true)("rust 2024")
    );

    // 2. Đường ống xác thực hồ sơ & Sổ đăng ký chính sách dị chủng
    let raw_good = RawProfile {
        username: Some(String::from("  nguyen_an  ")),
        email: Some(String::from("An.Nguyen@EXAMPLE.COM  ")),
        age_text: Some(String::from("  22  ")),
    };
    let raw_bad = RawProfile {
        username: Some(String::from("super_admin")),
        email: Some(String::from("email_khong_hop_le")),
        age_text: Some(String::from("12")),
    };

    let result_1 = measure_exec_time("Xử lý Hồ sơ Hợp lệ", || {
        validate_profile(&raw_good, &check_name_length, &check_banned_words)
    });
    println!("3. Kết quả validate_profile(good): {result_1:?}");

    let mut registry = PolicyRegistry::new();
    let len_ok = make_length_checker(4, 15);
    let clean_ok = make_banned_word_filter(vec!["admin", "root"]);
    registry.add_rule(PolicyRule::new("do_dai", move |s| {
        if len_ok(s) {
            Ok(())
        } else {
            Err("độ dài phải từ 4 đến 15 ký tự")
        }
    }));
    registry.add_rule(PolicyRule::new("tu_cam", move |s| {
        if clean_ok(s) {
            Ok(())
        } else {
            Err("chứa từ cấm hệ thống")
        }
    }));
    println!(
        "4. PolicyRegistry ({} quy tắc, rỗng={}): fail_fast={:?}, all={:?}",
        registry.len(),
        registry.is_empty(),
        registry.check_fail_fast("ad"),
        registry.check_all("ad_admin")
    );

    let mut audit_entries = Vec::new();
    let strict_ok = with_audit_trail("strict_good", &mut audit_entries, || {
        validate_profile_strict(&raw_good, &registry)
    });
    let strict_err = with_audit_trail("strict_bad", &mut audit_entries, || {
        validate_profile_strict(&raw_bad, &registry)
    });
    println!("5. Audit strict_ok={strict_ok:?}, strict_err={strict_err:?}");
    println!("   Audit entries: {audit_entries:?}");

    // 3. Lập trình Hai đường ray (ROP), Thử lại, Dự phòng & Middleware
    let mut rop_logs = Vec::new();
    let cfg_ok = load_endpoint_config("port=8443", &mut rop_logs);
    let cfg_fb = load_endpoint_config("port=abc", &mut rop_logs);
    println!("6. ROP cfg_ok={cfg_ok:?}, cfg_fb={cfg_fb:?}, logs={rop_logs:?}");

    let mut attempts_seen = 0usize;
    let retried = with_retry(3, |attempt| {
        attempts_seen = attempt;
        if attempt < 2 {
            Err("tạm nghẽn")
        } else {
            Ok("SẴN SÀNG")
        }
    });
    let recovered: Result<&str, &str> =
        with_fallback(|| Err("kết nối chính hỏng"), |_| Ok("dùng bản sao lưu"));
    let wrapped = apply_with_hooks(
        "  ping  ",
        |req| println!("   [BEFORE] nhận '{req}'"),
        |req| req.trim().to_uppercase(),
        |res| println!("   [AFTER] trả '{res}'"),
    );
    println!(
        "7. Retry={retried:?} (attempts={attempts_seen}), Fallback={recovered:?}, Hook={wrapped}"
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{size_of, size_of_val};

    fn raw(name: &str, email: &str, age: &str) -> RawProfile {
        RawProfile {
            username: Some(name.to_string()),
            email: Some(email.to_string()),
            age_text: Some(age.to_string()),
        }
    }

    fn sample_registry() -> PolicyRegistry {
        let mut reg = PolicyRegistry::new();
        let check_len = make_length_checker(4, 15);
        let check_banned = make_banned_word_filter(vec!["admin", "root"]);
        reg.add_rule(PolicyRule::new("length", move |s| {
            if check_len(s) {
                Ok(())
            } else {
                Err("độ dài ngoài 4..=15")
            }
        }));
        reg.add_rule(PolicyRule::new("banned_words", move |s| {
            if check_banned(s) {
                Ok(())
            } else {
                Err("chứa từ cấm")
            }
        }));
        reg
    }

    #[test]
    fn test_01_fn_ptr_vs_generic_dispatch() {
        fn add_five(x: i32) -> i32 {
            x + 5
        }
        let stateless_closure = |x: i32| x * 3;
        let offset = 7;
        let capturing_closure = |x: i32| x + offset;

        assert_eq!(apply_fn_ptr(add_five, 10), 15);
        assert_eq!(apply_fn_ptr(stateless_closure, 10), 30);
        assert_eq!(apply_generic(add_five, 10), 15);
        assert_eq!(apply_generic(capturing_closure, 10), 17);
    }

    #[test]
    fn test_02_abi_layout_sizes() {
        let stateless = |x: i32| x + 1;
        let fn_ptr: fn(i32) -> i32 = stateless;
        let step = 42i64;
        let capturing = move |x: i64| x + step;
        let boxed: Box<dyn Fn(i64) -> i64> = Box::new(capturing);

        let word = size_of::<usize>();
        assert_eq!(size_of_val(&stateless), 0);
        assert_eq!(size_of_val(&fn_ptr), word);
        assert_eq!(size_of_val(&capturing), size_of::<i64>());
        assert_eq!(size_of_val(&boxed), 2 * word);
        assert_eq!(boxed(8), 50);
    }

    #[test]
    fn test_03_static_multiplier_factory() {
        let times_four = make_multiplier(4);
        let times_neg = make_multiplier(-2);
        assert_eq!(times_four(5), 20);
        assert_eq!(times_four(0), 0);
        assert_eq!(times_neg(7), -14);
    }

    #[test]
    fn test_04_length_checker_counts_unicode_chars_not_bytes() {
        let check = make_length_checker(4, 6);
        // "tiếng" dài 5 ký tự Unicode nhưng chiếm 7 byte UTF-8
        assert_eq!("tiếng".len(), 7);
        assert_eq!("tiếng".chars().count(), 5);
        assert!(check("  tiếng  "));
        assert!(!check("an"));
        assert!(!check("quá_dài_rồi"));
    }

    #[test]
    fn test_05_banned_word_filter_is_case_insensitive() {
        let filter = make_banned_word_filter(vec!["admin", "root"]);
        assert!(filter("nguyen_an"));
        assert!(!filter("Super_ADMIN"));
        assert!(!filter("rOoT_user"));
    }

    #[test]
    fn test_06_rust2024_rpit_use_capture_and_non_capture() {
        let borrowed_src = String::from("svc_");
        let borrowed_pred = make_prefix_checker(&borrowed_src);
        assert!(borrowed_pred("svc_auth"));
        assert!(!borrowed_pred("api_auth"));

        // `make_owned_prefix_checker` dùng `+ use<>` nên sống độc lập sau khi chuỗi tạm bị hủy
        let independent_pred = {
            let temporary = String::from("tmp_");
            make_owned_prefix_checker(&temporary)
        };
        assert!(independent_pred("tmp_session"));
        assert!(!independent_pred("prod_session"));
    }

    #[test]
    fn test_07_dynamic_case_converter_factory() {
        let to_upper = make_case_converter(true);
        let to_lower = make_case_converter(false);
        assert_eq!(to_upper("Rust 2024"), "RUST 2024");
        assert_eq!(to_lower("Rust 2024"), "rust 2024");
    }

    #[test]
    fn test_08_predicate_combinators_compose_and_negate() {
        let has_prefix = make_owned_prefix_checker("user_");
        let valid_len = make_length_checker(6, 12);
        let not_guest = negate_predicate(make_owned_prefix_checker("user_guest"));
        let combined = compose_predicates(compose_predicates(has_prefix, valid_len), not_guest);

        assert!(combined("user_an"));
        assert!(!combined("user_guest"));
        assert!(!combined("admin_an"));
        assert!(!combined("user_qua_dai_lam"));
    }

    #[test]
    fn test_09_policy_registry_empty_and_all_pass() {
        let empty = PolicyRegistry::new();
        assert!(empty.is_empty());
        assert_eq!(empty.len(), 0);
        assert_eq!(empty.check_fail_fast("bất kỳ"), Ok(()));
        assert!(empty.check_all("bất kỳ").is_empty());

        let reg = sample_registry();
        assert_eq!(reg.len(), 2);
        assert!(!reg.is_empty());
        assert_eq!(reg.check_fail_fast("nguyen_an"), Ok(()));
        assert!(reg.check_all("nguyen_an").is_empty());
    }

    #[test]
    fn test_10_policy_registry_fail_fast_short_circuits_second_rule() {
        use std::cell::Cell;
        use std::rc::Rc;

        let second_called = Rc::new(Cell::new(0usize));
        let second_flag = Rc::clone(&second_called);

        let mut reg = PolicyRegistry::new();
        reg.add_rule(PolicyRule::new("first_fail", |_| Err("lỗi bước 1")));
        reg.add_rule(PolicyRule::new("second_spy", move |_| {
            second_flag.set(second_flag.get() + 1);
            Err("lỗi bước 2")
        }));

        assert_eq!(
            reg.check_fail_fast("input"),
            Err(("first_fail", "lỗi bước 1"))
        );
        assert_eq!(second_called.get(), 0);

        // Ngược lại `check_all` gom đủ cả 2 lỗi
        assert_eq!(
            reg.check_all("input"),
            vec![("first_fail", "lỗi bước 1"), ("second_spy", "lỗi bước 2")]
        );
        assert_eq!(second_called.get(), 1);
    }

    #[test]
    fn test_11_parse_age_combinators_boundaries() {
        assert_eq!(parse_age(Some(" 16 "), 16, 100), Some(16));
        assert_eq!(parse_age(Some("100"), 16, 100), Some(100));
        assert_eq!(parse_age(Some("15"), 16, 100), None);
        assert_eq!(parse_age(Some("101"), 16, 100), None);
        assert_eq!(parse_age(Some("   "), 16, 100), None);
        assert_eq!(parse_age(Some("abc"), 16, 100), None);
        assert_eq!(parse_age(None, 16, 100), None);
    }

    #[test]
    fn test_12_validate_profile_normalizes_valid_input() {
        let check_name = make_length_checker(4, 15);
        let check_words = make_banned_word_filter(vec!["admin"]);
        let profile = validate_profile(
            &raw("  nguyen_an ", "An.Nguyen@EXAMPLE.COM ", " 22 "),
            &check_name,
            &check_words,
        );
        assert_eq!(
            profile,
            Ok(ValidProfile {
                username: "nguyen_an".to_string(),
                email: "an.nguyen@example.com".to_string(),
                age: 22,
            })
        );
    }

    #[test]
    fn test_13_validate_profile_short_circuits_in_order() {
        let check_name = make_length_checker(4, 15);
        let check_words = make_banned_word_filter(vec!["admin"]);

        assert_eq!(
            validate_profile(&raw("super_admin", "sai", "12"), &check_name, &check_words),
            Err("Tên đăng nhập không hợp lệ hoặc chứa từ cấm!")
        );
        assert_eq!(
            validate_profile(
                &raw("binh_le", "sai_email", "12"),
                &check_name,
                &check_words
            ),
            Err("Địa chỉ Email sai định dạng!")
        );
        assert_eq!(
            validate_profile(&raw("binh_le", "b@c.vn", "12"), &check_name, &check_words),
            Err("Độ tuổi phải là số nguyên từ 16 đến 100!")
        );
    }

    #[test]
    fn test_14_validate_profile_missing_none_fields() {
        let check_name = make_length_checker(4, 15);
        let check_words = make_banned_word_filter(vec!["admin"]);
        let missing_name = RawProfile {
            username: None,
            email: Some("a@b.vn".into()),
            age_text: Some("25".into()),
        };
        assert_eq!(
            validate_profile(&missing_name, &check_name, &check_words),
            Err("Tên đăng nhập không hợp lệ hoặc chứa từ cấm!")
        );
    }

    #[test]
    fn test_15_validate_profile_strict_structured_errors() {
        let reg = sample_registry();

        assert_eq!(
            validate_profile_strict(&raw("  ", "a@b.vn", "20"), &reg),
            Err(ProfileError::MissingField("username"))
        );
        assert_eq!(
            validate_profile_strict(&raw("root_user", "a@b.vn", "20"), &reg),
            Err(ProfileError::InvalidUsername {
                rule: "banned_words",
                reason: "chứa từ cấm",
            })
        );
        assert_eq!(
            validate_profile_strict(&raw("minh_tran", "khong_hop_le", "20"), &reg),
            Err(ProfileError::InvalidEmail("phải có dạng local@domain.tld"))
        );
        assert_eq!(
            validate_profile_strict(&raw("minh_tran", "m@v.vn", "muoi_tam"), &reg),
            Err(ProfileError::InvalidAge {
                raw: "muoi_tam".to_string(),
                reason: "không phải số nguyên không dấu",
            })
        );
        assert_eq!(
            validate_profile_strict(&raw("minh_tran", "m@v.vn", "150"), &reg),
            Err(ProfileError::InvalidAge {
                raw: "150".to_string(),
                reason: "nằm ngoài khoảng 16..=100",
            })
        );
    }

    #[test]
    fn test_16_validate_profile_strict_happy_path_and_display() {
        let reg = sample_registry();
        let ok = validate_profile_strict(&raw("  lan_anh ", " LAN@RUST.VN ", " 28 "), &reg);
        assert_eq!(
            ok,
            Ok(ValidProfile {
                username: "lan_anh".to_string(),
                email: "lan@rust.vn".to_string(),
                age: 28,
            })
        );

        let err_msg = ProfileError::MissingField("email").to_string();
        assert!(err_msg.contains("email"));
        assert!(ConfigError::MissingPortKey.to_string().contains("port="));
    }

    #[test]
    fn test_17_rop_load_endpoint_config_happy_and_inspect() {
        let mut logs = Vec::new();
        let cfg = load_endpoint_config("port= 8443 ", &mut logs);
        assert_eq!(
            cfg,
            Ok(EndpointConfig {
                port: 8443,
                used_fallback: false,
            })
        );
        assert_eq!(logs, vec!["Cổng hợp lệ: 8443"]);
    }

    #[test]
    fn test_18_rop_load_endpoint_config_fallback_and_unrecoverable_err() {
        let mut logs = Vec::new();
        let recovered = load_endpoint_config("port=0", &mut logs);
        assert_eq!(
            recovered,
            Ok(EndpointConfig {
                port: 8080,
                used_fallback: true,
            })
        );
        assert_eq!(logs.len(), 1);
        assert!(logs[0].contains("8080"));

        let mut logs_err = Vec::new();
        let missing = load_endpoint_config("host=localhost", &mut logs_err);
        assert_eq!(missing, Err(ConfigError::MissingPortKey));
        assert!(logs_err.is_empty());
    }

    #[test]
    fn test_19_measure_exec_time_preserves_fnonce_value() {
        let owned = String::from("Kết quả sở hữu");
        let out = measure_exec_time("test_fnonce", move || owned);
        assert_eq!(out, "Kết quả sở hữu");
    }

    #[test]
    fn test_20_with_audit_trail_deterministic_logging() {
        let mut log = Vec::new();
        let ok: Result<i32, &str> = with_audit_trail("bước_1", &mut log, || Ok(42));
        let err: Result<i32, &str> = with_audit_trail("bước_2", &mut log, || Err("thiếu khóa"));

        assert_eq!(ok, Ok(42));
        assert_eq!(err, Err("thiếu khóa"));
        assert_eq!(
            log,
            vec![
                AuditEntry {
                    task: "bước_1".to_string(),
                    succeeded: true,
                    detail: "OK".to_string(),
                },
                AuditEntry {
                    task: "bước_2".to_string(),
                    succeeded: false,
                    detail: "thiếu khóa".to_string(),
                },
            ]
        );
    }

    #[test]
    fn test_21_with_retry_success_and_exhaustion() {
        let mut visited = Vec::new();
        let ok = with_retry(4, |attempt| {
            visited.push(attempt);
            if attempt < 3 {
                Err("chưa sẵn sàng")
            } else {
                Ok(99)
            }
        });
        assert_eq!(ok, Ok(99));
        assert_eq!(visited, vec![1, 2, 3]);

        let fail: Result<i32, RetryError<&str>> =
            with_retry(2, |n| Err(if n == 1 { "e1" } else { "e2" }));
        assert_eq!(
            fail,
            Err(RetryError::Exhausted {
                attempts: 2,
                last_error: "e2",
            })
        );
        assert_eq!(
            with_retry::<_, i32, &str>(0, |_| Ok(1)),
            Err(RetryError::ZeroAttempts)
        );
        assert!(
            RetryError::<&str>::ZeroAttempts
                .to_string()
                .contains(">= 1")
        );
    }

    #[test]
    fn test_22_with_fallback_lazy_short_circuit() {
        let mut fallback_ran = false;
        let fast: Result<i32, &str> = with_fallback(
            || Ok(100),
            |_| {
                fallback_ran = true;
                Ok(0)
            },
        );
        assert_eq!(fast, Ok(100));
        assert!(!fallback_ran);

        let recovered: Result<i32, &str> = with_fallback(
            || Err("timeout"),
            |err| {
                fallback_ran = true;
                assert_eq!(err, "timeout");
                Ok(200)
            },
        );
        assert_eq!(recovered, Ok(200));
        assert!(fallback_ran);
    }

    #[test]
    fn test_23_apply_with_hooks_ordering_invariant() {
        use std::cell::RefCell;

        let trace = RefCell::new(Vec::new());
        let res = apply_with_hooks(
            String::from("  data  "),
            |req| trace.borrow_mut().push(format!("before:{}", req.len())),
            |req| {
                trace.borrow_mut().push(String::from("handler"));
                req.trim().to_uppercase()
            },
            |res| trace.borrow_mut().push(format!("after:{res}")),
        );
        assert_eq!(res, "DATA");
        assert_eq!(*trace.borrow(), vec!["before:8", "handler", "after:DATA"]);
    }

    #[test]
    fn test_24_combinator_map_flatten_equivalence_and_ok_or_else_laziness() {
        let raw_inputs = [Some(" 42 "), Some("abc"), None];
        for item in raw_inputs {
            let via_and_then = item.and_then(|s| s.trim().parse::<u32>().ok());
            let nested: Option<Option<u32>> = item.map(|s| s.trim().parse::<u32>().ok());
            let via_map_flatten = Option::flatten(nested);
            assert_eq!(via_and_then, via_map_flatten);
        }

        let mut error_built = false;
        let ok = Some(7).ok_or_else(|| {
            error_built = true;
            "không bao giờ chạy"
        });
        assert_eq!(ok, Ok(7));
        assert!(!error_built);
    }
}
