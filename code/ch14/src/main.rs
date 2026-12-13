#![forbid(unsafe_code)]

//! Chương 14: Ghép hàm (`compose`, `compose_ref`, `compose_mut`, `compose_result`),
//! Curry hóa (`curry2`, `uncurry2`), Áp dụng từng phần (`partial_first`, `partial_second`),
//! Bộ kết hợp nền tảng (`identity`, `constant`, `flip_args`, `tap`) và
//! Tiêm phụ thuộc thuần hàm qua Hệ thống Chuẩn hóa & Kiểm duyệt Bình luận.

use std::collections::BTreeMap;
use std::fmt;
use std::mem::{size_of, size_of_val};
use std::rc::Rc;

// ============================================================================
// PHẦN 1: BỘ CÔNG CỤ GHÉP HÀM & BỘ KẾT HỢP NỀN TẢNG
// ============================================================================

/// Ghép 2 hàm thuần `Fn`: `(A -> B)` và `(B -> C)` thành `(A -> C)`.
/// Phép toán `g ∘ f` trong toán học được viết theo thứ tự dòng chảy dữ liệu `f` trước, `g` sau.
pub fn compose<A, B, C>(f: impl Fn(A) -> B, g: impl Fn(B) -> C) -> impl Fn(A) -> C {
    move |x| g(f(x))
}

/// Ghép 3 hàm liên tiếp `(A -> B -> C -> D)`.
pub fn compose3<A, B, C, D>(
    f: impl Fn(A) -> B,
    g: impl Fn(B) -> C,
    h: impl Fn(C) -> D,
) -> impl Fn(A) -> D {
    move |x| h(g(f(x)))
}

/// Ghép 4 hàm liên tiếp `(A -> B -> C -> D -> E)`.
pub fn compose4<A, B, C, D, E>(
    f: impl Fn(A) -> B,
    g: impl Fn(B) -> C,
    h: impl Fn(C) -> D,
    k: impl Fn(D) -> E,
) -> impl Fn(A) -> E {
    move |x| k(h(g(f(x))))
}

/// Ghép hàm nhận tham chiếu mượn có vòng đời bất kỳ (Higher-Ranked Trait Bound - HRTB).
/// Khắc phục hiện tượng `compose<A, ...>` bị ghim cứng vào một lifetime `'a` duy nhất khi `A = &'a str`.
pub fn compose_ref<T: ?Sized, B, C>(
    f: impl for<'a> Fn(&'a T) -> B,
    g: impl Fn(B) -> C,
) -> impl for<'a> Fn(&'a T) -> C {
    move |x| g(f(x))
}

/// Ghép 3 giai đoạn bắt đầu từ lát cắt mượn `&T` với vòng đời bất kỳ.
pub fn compose3_ref<T: ?Sized, B, C, D>(
    f: impl for<'a> Fn(&'a T) -> B,
    g: impl Fn(B) -> C,
    h: impl Fn(C) -> D,
) -> impl for<'a> Fn(&'a T) -> D {
    move |x| h(g(f(x)))
}

/// Ghép 2 closure có trạng thái nội bộ (`FnMut`), cho phép tích lũy đếm hoặc ghi log qua mỗi lần gọi.
pub fn compose_mut<A, B, C>(
    mut f: impl FnMut(A) -> B,
    mut g: impl FnMut(B) -> C,
) -> impl FnMut(A) -> C {
    move |x| g(f(x))
}

/// Ghép 2 closure tiêu thụ tài nguyên một lần (`FnOnce`).
pub fn compose_once<A, B, C>(
    f: impl FnOnce(A) -> B,
    g: impl FnOnce(B) -> C,
) -> impl FnOnce(A) -> C {
    move |x| g(f(x))
}

/// Ghép Kleisli cho các bước có thể thất bại (`A -> Result<B, E>` rồi `B -> Result<C, E>`).
/// Ngắn mạch ngay ở lỗi đầu tiên mà không gọi hàm phía sau.
pub fn compose_result<A, B, C, E>(
    f: impl Fn(A) -> Result<B, E>,
    g: impl Fn(B) -> Result<C, E>,
) -> impl Fn(A) -> Result<C, E> {
    move |x| f(x).and_then(&g)
}

/// Ghép chuỗi hàm cấu hình lúc chạy bằng phân phối động (`Vec<Box<dyn Fn(T) -> T>>`).
/// Đổi 1 lần cấp phát Heap + tra bảng `vtable` lấy khả năng bật/tắt công đoạn động theo cấu hình.
pub fn compose_chain<T>(stages: Vec<Box<dyn Fn(T) -> T>>) -> impl Fn(T) -> T {
    move |initial| stages.iter().fold(initial, |acc, stage| stage(acc))
}

/// Extension Trait cho phép xâu chuỗi hàm theo chiều đọc từ trái sang phải (`.then(...)`).
pub trait PipelineExt<A, B>: Fn(A) -> B + Sized {
    /// Nối thêm bước `next: B -> C` sau bước hiện tại `A -> B`.
    fn then<C, G>(self, next: G) -> impl Fn(A) -> C
    where
        G: Fn(B) -> C,
    {
        move |x| next(self(x))
    }
}

impl<F, A, B> PipelineExt<A, B> for F where F: Fn(A) -> B {}

/// Extension Trait hỗ trợ `.then_ref(...)` cho hàm nhận tham chiếu `&'a T` với mọi vòng đời `'a`.
pub trait RefPipelineExt<T: ?Sized, B>: for<'a> Fn(&'a T) -> B + Sized {
    /// Nối thêm bước `next: B -> C` sau hàm nhận `&T` tổng quát theo mọi `'a`.
    fn then_ref<C, G>(self, next: G) -> impl for<'a> Fn(&'a T) -> C
    where
        G: Fn(B) -> C,
    {
        move |x| next(self(x))
    }
}

impl<F, T: ?Sized, B> RefPipelineExt<T, B> for F where F: for<'a> Fn(&'a T) -> B {}

/// Bộ kết hợp `identity` (I combinator): phần tử đơn vị của phép ghép hàm.
pub fn identity<T>(x: T) -> T {
    x
}

/// Bộ kết hợp `const` (K combinator): nuốt tham số, luôn trả về giá trị đã khóa sẵn.
pub fn constant<A: Clone, B>(value: A) -> impl Fn(B) -> A {
    move |_ignored| value.clone()
}

/// Bộ kết hợp `flip` (C combinator): đảo thứ tự hai tham số của một hàm hai ngôi.
pub fn flip_args<A, B, C>(f: impl Fn(A, B) -> C) -> impl Fn(B, A) -> C {
    move |b, a| f(a, b)
}

/// Bộ kết hợp `tap`: cho phép quan sát giá trị trung gian đi qua đường ống mà không làm thay đổi dữ liệu.
pub fn tap<T, F>(mut observer: F) -> impl FnMut(T) -> T
where
    F: FnMut(&T),
{
    move |value| {
        observer(&value);
        value
    }
}

// ============================================================================
// PHẦN 2: CURRY HÓA, GIẢI CURRY & ÁP DỤNG TỪNG PHẦN
// ============================================================================

/// Áp dụng từng phần tham số thứ nhất (không cấp phát Heap, zero-cost trên Stack).
pub fn partial_first<A: Clone, B, C>(f: impl Fn(A, B) -> C, first: A) -> impl Fn(B) -> C {
    move |second| f(first.clone(), second)
}

/// Áp dụng từng phần tham số thứ hai (không cấp phát Heap, zero-cost trên Stack).
pub fn partial_second<A, B: Clone, C>(f: impl Fn(A, B) -> C, second: B) -> impl Fn(A) -> C {
    move |first| f(first, second.clone())
}

/// Curry hóa hàm hai ngôi tổng quát `(A, B) -> C` thành `A -> Box<dyn Fn(B) -> C>`.
/// Vì Rust chưa hỗ trợ `impl Trait` lồng nhau (`E0562`), dùng `Rc` chia sẻ `f` và `Box<dyn Fn>` cho hàm trong.
pub fn curry2<A: Clone + 'static, B: 'static, C: 'static>(
    f: impl Fn(A, B) -> C + 'static,
) -> impl Fn(A) -> Box<dyn Fn(B) -> C> {
    let shared = Rc::new(f);
    move |a: A| {
        let f_ref = Rc::clone(&shared);
        Box::new(move |b: B| f_ref(a.clone(), b))
    }
}

/// Giải curry (Uncurry): biến hàm trả về hàm `A -> (B -> C)` trở lại dạng hai tham số `(A, B) -> C`.
pub fn uncurry2<A, B, C, G>(f: impl Fn(A) -> G) -> impl Fn(A, B) -> C
where
    G: Fn(B) -> C,
{
    move |a, b| f(a)(b)
}

// ============================================================================
// PHẦN 3: CÁC ĐOẠN ỐNG THUẦN TÚY CHUẨN HÓA BÌNH LUẬN
// ============================================================================

/// Cắt bỏ khoảng trắng thừa ở hai đầu.
pub fn trim_whitespace(s: &str) -> String {
    s.trim().to_string()
}

/// Loại bỏ ký tự điều khiển nguy hiểm (`\0`, `\x07`...), đồng thời quy chuẩn `\t`/`\r`/`\n` thành khoảng trắng.
pub fn strip_control_chars(s: String) -> String {
    s.chars()
        .filter_map(|c| {
            if c == '\t' || c == '\r' || c == '\n' {
                Some(' ')
            } else if c.is_control() {
                None
            } else {
                Some(c)
            }
        })
        .collect()
}

/// Thu gọn nhiều khoảng trắng liên tiếp thành một khoảng trắng duy nhất.
pub fn collapse_whitespace(s: String) -> String {
    s.split_whitespace().collect::<Vec<&str>>().join(" ")
}

/// Viết hoa chữ cái đầu tiên của câu (an toàn với tiếng Việt có dấu Unicode).
pub fn capitalize_first(s: String) -> String {
    let mut chars = s.chars();
    match chars.next() {
        None => String::new(),
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
    }
}

/// Dạng thông thường: nhận đủ 2 tham số cùng lúc để cắt gọn theo số ký tự Unicode.
pub fn truncate(limit: usize, s: &str) -> String {
    if s.chars().count() <= limit {
        s.to_string()
    } else {
        let header: String = s.chars().take(limit).collect();
        format!("{header}…")
    }
}

/// Dạng đã curry hóa: khóa trước `limit`, sinh ra một hàm chuyên dụng.
pub fn truncate_curried(limit: usize) -> impl Fn(&str) -> String {
    move |s: &str| truncate(limit, s)
}

// ============================================================================
// PHẦN 4: NHÀ MÁY SINH BỘ LỌC, BỘ CHE & KIỂM CHỨNG THẤT BẠI ĐƯỢC
// ============================================================================

/// Lỗi phát sinh khi kiểm chứng bình luận ở các công đoạn có thể thất bại.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModerationError {
    EmptyComment,
    ExceedsMaxLength { len: usize, max: usize },
}

impl fmt::Display for ModerationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyComment => write!(f, "bình luận rỗng sau khi chuẩn hóa"),
            Self::ExceedsMaxLength { len, max } => {
                write!(f, "bình luận dài {len} ký tự, vượt giới hạn {max}")
            }
        }
    }
}

impl std::error::Error for ModerationError {}

/// Công đoạn thuần có thể thất bại: từ chối chuỗi rỗng sau chuẩn hóa.
pub fn require_non_empty(s: String) -> Result<String, ModerationError> {
    if s.is_empty() {
        Err(ModerationError::EmptyComment)
    } else {
        Ok(s)
    }
}

/// Nhà máy sinh công đoạn kiểm tra độ dài tối đa (theo số ký tự `char`).
pub fn make_max_length_check(
    max_chars: usize,
) -> impl Fn(String) -> Result<String, ModerationError> {
    move |s: String| {
        let len = s.chars().count();
        if len > max_chars {
            Err(ModerationError::ExceedsMaxLength {
                len,
                max: max_chars,
            })
        } else {
            Ok(s)
        }
    }
}

/// Hạ một ký tự về chữ thường (giữ tương ứng 1-1 độ dài mảng `char` để che đúng chỉ mục).
fn lower_char(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

/// Nhà máy sinh bộ lọc từ cấm: khóa sẵn danh sách từ, trả về một vị từ (`&str -> bool`).
pub fn make_ban_filter(banned_words: Vec<String>) -> impl Fn(&str) -> bool {
    let normalized_words: Vec<Vec<char>> = banned_words
        .into_iter()
        .map(|w| w.chars().map(lower_char).collect())
        .filter(|w: &Vec<char>| !w.is_empty())
        .collect();
    move |text: &str| {
        let lower_text: Vec<char> = text.chars().map(lower_char).collect();
        !normalized_words.iter().any(|word| {
            lower_text
                .windows(word.len())
                .any(|window| window == word.as_slice())
        })
    }
}

/// Nhà máy sinh bộ che từ cấm bằng dấu sao (`*`).
/// Không phân biệt hoa/thường — khớp hoàn toàn với `make_ban_filter`.
pub fn make_censor(banned_words: Vec<String>) -> impl Fn(String) -> String {
    let banned: Vec<Vec<char>> = banned_words
        .into_iter()
        .map(|word| word.chars().map(lower_char).collect())
        .filter(|word: &Vec<char>| !word.is_empty())
        .collect();
    move |text: String| {
        let original: Vec<char> = text.chars().collect();
        let lower: Vec<char> = original.iter().copied().map(lower_char).collect();
        debug_assert_eq!(original.len(), lower.len());
        let mut masked = original;
        for word in &banned {
            for start in 0..lower.len() {
                if start + word.len() <= lower.len() && lower[start..].starts_with(word) {
                    masked[start..start + word.len()].fill('*');
                }
            }
        }
        masked.into_iter().collect()
    }
}

// ============================================================================
// PHẦN 5: TIÊM PHỤ THUỘC, ĐỘNG CƠ KIỂM DUYỆT & ĐO BỐ CỤC CLOSURE
// ============================================================================

/// Bản ghi nhật ký kiểm duyệt (thay cho việc ghi ra tệp hoặc mạng thật).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogRecord {
    pub comment_id: u32,
    pub verdict: String,
}

/// Kết quả kiểm duyệt đầy đủ từ bộ kiểm duyệt nghiêm ngặt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModerationOutcome {
    pub comment_id: u32,
    pub cleaned_text: String,
    pub was_censored: bool,
}

/// Tiêm phụ thuộc (`log`, `check_clean`, `sanitize`) vào bộ kiểm duyệt bằng áp dụng từng phần.
/// Bất biến thứ tự: `check_clean` PHẢI chạy trước `sanitize` để không che mất từ cấm trước khi phân loại.
pub fn make_validator<L>(
    check_clean: impl Fn(&str) -> bool,
    sanitize: impl Fn(String) -> String,
    mut log: L,
) -> impl FnMut(u32, &str) -> String
where
    L: FnMut(LogRecord),
{
    move |id: u32, raw: &str| {
        let trimmed = trim_whitespace(raw);
        let verdict = if check_clean(&trimmed) {
            "HỢP LỆ"
        } else {
            "CHỨA TỪ CẤM — ĐÃ CHE"
        };
        let cleaned = sanitize(trimmed);
        log(LogRecord {
            comment_id: id,
            verdict: verdict.to_string(),
        });
        cleaned
    }
}

/// Động cơ kiểm duyệt hoàn chỉnh: ghép nối chuẩn hóa (`compose3_ref` + `capitalize_first`),
/// xác thực ngắn mạch (`compose_result`), kiểm duyệt trước khi che, và tiêm nhật ký (`FnMut`).
pub fn make_strict_moderator<L>(
    max_chars: usize,
    banned_words: Vec<String>,
    mut log: L,
) -> impl FnMut(u32, &str) -> Result<ModerationOutcome, ModerationError>
where
    L: FnMut(LogRecord),
{
    let normalize = compose3_ref(trim_whitespace, strip_control_chars, collapse_whitespace)
        .then_ref(capitalize_first);
    let validate = compose_result(require_non_empty, make_max_length_check(max_chars));
    let is_clean = make_ban_filter(banned_words.clone());
    let censor = make_censor(banned_words);

    move |comment_id: u32, raw: &str| {
        let normalized = validate(normalize(raw))?;
        let clean = is_clean(&normalized);
        let cleaned_text = if clean {
            normalized
        } else {
            censor(normalized)
        };
        let verdict = if clean {
            "HỢP LỆ"
        } else {
            "CHỨA TỪ CẤM — ĐÃ CHE"
        };
        log(LogRecord {
            comment_id,
            verdict: verdict.to_string(),
        });
        Ok(ModerationOutcome {
            comment_id,
            cleaned_text,
            was_censored: !clean,
        })
    }
}

/// Kích thước bộ nhớ thực tế (byte) của các dạng hàm/closure trên Stack.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClosureLayoutMetrics {
    pub word_bytes: usize,
    pub fn_item_bytes: usize,
    pub composed_static_bytes: usize,
    pub fn_ptr_bytes: usize,
    pub curried_usize_bytes: usize,
    pub boxed_dyn_bytes: usize,
}

/// Đo trực tiếp kích thước ngăn xếp của `fn` item (ZST), `compose` tĩnh, con trỏ hàm, closure bắt `usize` và `Box<dyn Fn>`.
pub fn inspect_closure_layouts() -> ClosureLayoutMetrics {
    let static_pipe = compose3(trim_whitespace, collapse_whitespace, capitalize_first);
    let curried = truncate_curried(16);
    ClosureLayoutMetrics {
        word_bytes: size_of::<usize>(),
        fn_item_bytes: size_of_val(&trim_whitespace),
        composed_static_bytes: size_of_val(&static_pipe),
        fn_ptr_bytes: size_of::<fn(&str) -> String>(),
        curried_usize_bytes: size_of_val(&curried),
        boxed_dyn_bytes: size_of::<Box<dyn Fn(String) -> String>>(),
    }
}

// ============================================================================
// CHƯƠNG TRÌNH ĐIỀU HÀNH CHÍNH
// ============================================================================

fn main() {
    println!("============================================================");
    println!("   GHÉP HÀM, CURRY HÓA & ÁP DỤNG TỪNG PHẦN TRONG RUST 2024 ");
    println!("============================================================");

    // 1. Ghép 3 hàm nhỏ (với HRTB xử lý mọi vòng đời `&str` ngắn hạn)
    let normalize = compose3_ref(trim_whitespace, collapse_whitespace, capitalize_first);
    let raw = "   xin    chào     các bạn  ";
    println!("\n1. GHÉP HÀM & HRTB (`compose3_ref`)");
    println!("   Đầu vào thô  : {:?}", raw);
    println!("   Sau đường ống: {:?}", normalize(raw));

    // 2. Xâu chuỗi trái-sang-phải bằng `PipelineExt` / `RefPipelineExt`
    let chained = trim_whitespace
        .then_ref(strip_control_chars)
        .then_ref(collapse_whitespace)
        .then_ref(capitalize_first);
    let local_buf = String::from("  \0rust\t  rất   \n hay  ");
    println!("\n2. XÂU CHUỖI PHƯƠNG THỨC (`.then_ref`)");
    println!("   Sau chuỗi    : {:?}", chained(&local_buf));

    // 3. Kiểm chứng Luật kết hợp & Luật đơn vị
    let way_a = compose(
        compose(trim_whitespace, collapse_whitespace),
        capitalize_first,
    );
    let way_b = compose(
        trim_whitespace,
        compose(collapse_whitespace, capitalize_first),
    );
    assert_eq!(way_a(raw), way_b(raw));
    let with_identity = compose(identity::<&str>, &normalize);
    assert_eq!(with_identity(raw), normalize(raw));
    println!("\n3. LUẬT PHẠM TRÙ: h∘(g∘f) == (h∘g)∘f và id∘f == f ✓");

    // 4. Curry hóa, Giải Curry & Áp dụng từng phần
    println!("\n4. CURRY HÓA & ÁP DỤNG TỪNG PHẦN");
    let truncate_10 = truncate_curried(10);
    let truncate_25 = truncate_curried(25);
    let sentence = "Rust là ngôn ngữ lập trình hệ thống hiện đại";
    println!("   Cắt còn 10: {}", truncate_10(sentence));
    println!("   Cắt còn 25: {}", truncate_25(sentence));

    let curried_mul = curry2(|a: i64, b: i64| a * b);
    let times_3 = curried_mul(3);
    let uncurried_mul = uncurry2(&curried_mul);
    println!(
        "   curry2/uncurry2: times_3(7) = {}, uncurried(3, 7) = {}",
        times_3(7),
        uncurried_mul(3, 7)
    );

    let sub_from_100 = partial_first(|a: i64, b: i64| a - b, 100);
    let sub_5 = partial_second(|a: i64, b: i64| a - b, 5);
    println!(
        "   partial_first(100, 23) = {}, partial_second(23, 5) = {}",
        sub_from_100(23),
        sub_5(23)
    );

    // 5. Bộ kết hợp nền tảng: `flip_args`, `constant`, `tap`, `identity`
    println!("\n5. BỘ KẾT HỢP (`flip_args`, `constant`, `tap`, `identity`)");
    let divide = |a: f64, b: f64| a / b;
    let divide_flipped = flip_args(divide);
    println!("   flip(divide)(10, 2) = {}", divide_flipped(10.0, 2.0));
    let always_zero = constant::<i32, &str>(0);
    println!("   constant(0)(\"x\")    = {}", always_zero("x"));

    let mut trace_log = Vec::new();
    {
        let mut inspect_step = compose_mut(
            collapse_whitespace,
            tap(|s: &String| trace_log.push(s.clone())),
        );
        let _ = inspect_step("   một    hai  ".to_string());
    }
    println!("   tap ghi nhận trung gian: {:?}", trace_log);

    let clean_opts: Vec<i32> = vec![Some(1), None, Some(3), None, Some(5)]
        .into_iter()
        .flat_map(identity)
        .collect();
    assert_eq!(clean_opts, vec![1, 3, 5]);

    // 6. Đường ống động `compose_chain` & đo bố cục bộ nhớ
    let runtime_chain = compose_chain(vec![
        Box::new(strip_control_chars),
        Box::new(collapse_whitespace),
        Box::new(capitalize_first),
    ]);
    println!("\n6. ĐỘNG vs TĨNH & BỐ CỤC STACK");
    println!(
        "   compose_chain: {:?}",
        runtime_chain("  xin   chào ".to_string())
    );
    let metrics = inspect_closure_layouts();
    println!(
        "   fn_item={}B | compose_tĩnh={}B | fn_ptr={}B | curried(usize)={}B | Box<dyn Fn>={}B",
        metrics.fn_item_bytes,
        metrics.composed_static_bytes,
        metrics.fn_ptr_bytes,
        metrics.curried_usize_bytes,
        metrics.boxed_dyn_bytes
    );

    // 7. Tiêm phụ thuộc & Động cơ kiểm duyệt hàng loạt
    println!("\n7. TIÊM PHỤ THUỘC & ĐỘNG CƠ KIỂM DUYỆT NGHIÊM NGẶT");
    let banned_words = vec!["lừa đảo".to_string(), "spam".to_string()];
    let is_clean = make_ban_filter(banned_words.clone());
    let censor = make_censor(banned_words.clone());
    let mut log_book: Vec<LogRecord> = Vec::new();
    {
        let mut validator = make_validator(&is_clean, &censor, |rec| log_book.push(rec));
        println!(
            "   Validator #101 -> {}",
            validator(101, "  Bài viết rất hay!  ")
        );
        println!(
            "   Validator #102 -> {}",
            validator(102, "  Cẩn thận kẻo bị LỪA ĐẢO  ")
        );
    }

    let mut strict_log = Vec::new();
    let batch = [
        (201, "   rust rất   thú vị  "),
        (202, "   "),
        (203, " cảnh báo trò   SPAM lừa đảo "),
    ];
    let mut counts: BTreeMap<&'static str, usize> = BTreeMap::new();
    {
        let mut moderator = make_strict_moderator(60, banned_words, |rec| strict_log.push(rec));
        for (id, text) in batch {
            match moderator(id, text) {
                Ok(outcome) => {
                    let bucket = if outcome.was_censored {
                        "đã_che"
                    } else {
                        "sạch"
                    };
                    *counts.entry(bucket).or_insert(0) += 1;
                    println!(
                        "   #{id} -> {:?} (censored={})",
                        outcome.cleaned_text, outcome.was_censored
                    );
                }
                Err(err) => {
                    *counts.entry("từ_chối").or_insert(0) += 1;
                    println!("   #{id} -> BỊ TỪ CHỐI: {err}");
                }
            }
        }
    }
    println!("   Thống kê lô: {:?}", counts);
    println!("   Nhật ký ghi nhận: {} bản ghi", strict_log.len());
}

// ============================================================================
// KIỂM THỬ ĐƠN VỊ (22 BÀI TEST TẤT ĐỊNH NGOẠI TUYẾN)
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_01_composition_is_associative() {
        let samples = ["  a   b ", "Xin   chào", "   rust 2024  ", ""];
        for s in samples {
            let a = compose(
                compose(trim_whitespace, collapse_whitespace),
                capitalize_first,
            );
            let b = compose(
                trim_whitespace,
                compose(collapse_whitespace, capitalize_first),
            );
            assert_eq!(a(s), b(s), "Luật kết hợp thất bại với {:?}", s);
        }
    }

    #[test]
    fn test_02_composition_is_not_commutative() {
        let add_prefix = |s: String| format!("VN-{s}");
        let to_upper = |s: String| s.to_uppercase();
        let prefix_then_upper = compose(add_prefix, to_upper);
        let upper_then_prefix = compose(to_upper, add_prefix);

        assert_eq!(prefix_then_upper("rust".to_string()), "VN-RUST");
        assert_eq!(upper_then_prefix("rust".to_string()), "VN-RUST");

        let add_exclaim = |s: String| format!("{s}!");
        let exclaim_then_upper = compose(add_exclaim, to_upper);
        let upper_then_exclaim = compose(to_upper, add_exclaim);
        assert_eq!(exclaim_then_upper("hi".to_string()), "HI!");

        let double = |x: i32| x * 2;
        let plus_one = |x: i32| x + 1;
        let f_then_g = compose(double, plus_one);
        let g_then_f = compose(plus_one, double);
        assert_ne!(f_then_g(5), g_then_f(5));
        assert_eq!(f_then_g(5), 11);
        assert_eq!(g_then_f(5), 12);
        assert_eq!(upper_then_exclaim("hi".to_string()), "HI!");
    }

    #[test]
    fn test_03_composition_has_left_and_right_identity() {
        let f = compose(trim_whitespace, capitalize_first);
        let left = compose(identity::<&str>, &f);
        let right = compose(&f, identity::<String>);
        for s in ["  xin chào ", "rust", ""] {
            assert_eq!(left(s), f(s));
            assert_eq!(right(s), f(s));
        }
    }

    #[test]
    fn test_04_compose4_equals_nested_compose3_and_compose() {
        let add_tag = |s: String| format!("[OK] {s}");
        let direct = compose4(
            trim_whitespace,
            collapse_whitespace,
            capitalize_first,
            add_tag,
        );
        let nested = compose(
            compose3(trim_whitespace, collapse_whitespace, capitalize_first),
            add_tag,
        );
        let input = "  hello    world  ";
        assert_eq!(direct(input), "[OK] Hello world");
        assert_eq!(direct(input), nested(input));
    }

    #[test]
    fn test_05_compose_ref_handles_distinct_short_lived_lifetimes() {
        let pipe_ref = compose3_ref(trim_whitespace, collapse_whitespace, capitalize_first);
        let out_a = {
            let local_a = String::from("  xin   chào  ");
            pipe_ref(&local_a)
        };
        let out_b = {
            let local_b = String::from("  tạm   biệt ");
            pipe_ref(&local_b)
        };
        assert_eq!(out_a, "Xin chào");
        assert_eq!(out_b, "Tạm biệt");
    }

    #[test]
    fn test_06_pipeline_ext_and_ref_pipeline_ext_chain_left_to_right() {
        let ref_pipe = trim_whitespace
            .then_ref(strip_control_chars)
            .then_ref(collapse_whitespace)
            .then_ref(capitalize_first);
        {
            let owned = String::from("  \x07lập\t trình   \n rust ");
            assert_eq!(ref_pipe(&owned), "Lập trình rust");
        }

        let owned_pipe = collapse_whitespace
            .then(capitalize_first)
            .then(|s: String| s.chars().count());
        assert_eq!(owned_pipe("  a   b   c  ".to_string()), 5);
    }

    #[test]
    fn test_07_compose_mut_accumulates_state_across_calls() {
        let mut calls_f = 0usize;
        let mut calls_g = 0usize;
        let f = |x: i32| {
            calls_f += 1;
            x + 10
        };
        let g = |y: i32| {
            calls_g += 1;
            y * 2
        };
        let mut combined = compose_mut(f, g);
        assert_eq!(combined(1), 22);
        assert_eq!(combined(2), 24);
        assert_eq!(combined(3), 26);
        drop(combined);
        assert_eq!(calls_f, 3);
        assert_eq!(calls_g, 3);
    }

    #[test]
    fn test_08_compose_once_consumes_non_copy_owned_capture() {
        let suffix = String::from("-DONE");
        let append = move |s: String| format!("{s}{suffix}");
        let count_bytes = |s: String| s.len();
        let once_pipe = compose_once(append, count_bytes);
        assert_eq!(once_pipe(String::from("RUST")), 9);
    }

    #[test]
    fn test_09_compose_result_short_circuits_on_first_error() {
        let parse_positive = |raw: &str| -> Result<i32, &'static str> {
            let n: i32 = raw.trim().parse().map_err(|_| "không phải số")?;
            if n <= 0 { Err("phải dương") } else { Ok(n) }
        };
        let check_even = |n: i32| -> Result<i32, &'static str> {
            if n % 2 == 0 {
                Ok(n / 2)
            } else {
                Err("phải chẵn")
            }
        };
        let pipe = compose_result(parse_positive, check_even);
        assert_eq!(pipe(" 12 "), Ok(6));
        assert_eq!(pipe("abc"), Err("không phải số"));
        assert_eq!(pipe("-4"), Err("phải dương"));
        assert_eq!(pipe("7"), Err("phải chẵn"));
    }

    #[test]
    fn test_10_compose_chain_dynamic_matches_static() {
        let dynamic_pipe = compose_chain(vec![
            Box::new(strip_control_chars),
            Box::new(collapse_whitespace),
            Box::new(capitalize_first),
        ]);
        let static_pipe = compose3(strip_control_chars, collapse_whitespace, capitalize_first);
        let input = "  \0thử\t nghiệm   \n động  ";
        assert_eq!(
            dynamic_pipe(input.to_string()),
            static_pipe(input.to_string())
        );
        assert_eq!(dynamic_pipe(input.to_string()), "Thử nghiệm động");

        let empty_chain = compose_chain::<String>(vec![]);
        assert_eq!(empty_chain("giữ nguyên".to_string()), "giữ nguyên");
    }

    #[test]
    fn test_11_tap_observes_intermediate_value_without_mutation() {
        let mut observed = Vec::new();
        let mut pipeline = compose_mut(
            collapse_whitespace,
            compose_mut(
                tap(|mid: &String| observed.push(mid.clone())),
                capitalize_first,
            ),
        );
        let result = pipeline("  viết    thử  ".to_string());
        drop(pipeline);
        assert_eq!(result, "Viết thử");
        assert_eq!(observed, vec!["viết thử".to_string()]);
    }

    #[test]
    fn test_12_constant_and_flip_args_laws() {
        let k = constant::<&str, i32>("CỐ ĐỊNH");
        assert_eq!(k(1), "CỐ ĐỊNH");
        assert_eq!(k(-999), "CỐ ĐỊNH");

        let sub = |a: i32, b: i32| a - b;
        let flipped = flip_args(sub);
        let double_flipped = flip_args(&flipped);
        assert_eq!(sub(10, 3), 7);
        assert_eq!(flipped(10, 3), -7);
        assert_eq!(double_flipped(10, 3), 7);
    }

    #[test]
    fn test_13_partial_first_and_partial_second_fix_arguments() {
        let format_pair = |prefix: String, code: u32| format!("{prefix}-{code:03}");
        let sp_tag = partial_first(format_pair, "SP".to_string());
        let code_007 = partial_second(format_pair, 7);

        assert_eq!(sp_tag(42), "SP-042");
        assert_eq!(code_007("VIP".to_string()), "VIP-007");
    }

    #[test]
    fn test_14_curry2_and_uncurry2_round_trip() {
        let weighted = |weight: i32, val: i32| weight * val + 1;
        let curried = curry2(weighted);
        let f_w2 = curried(2);
        let f_w5 = curried(5);
        assert_eq!(f_w2(10), 21);
        assert_eq!(f_w5(10), 51);

        let uncurried = uncurry2(&curried);
        assert_eq!(uncurried(2, 10), weighted(2, 10));
        assert_eq!(uncurried(5, 10), weighted(5, 10));
    }

    #[test]
    fn test_15_curried_truncate_handles_boundaries_and_vietnamese_unicode() {
        let t0 = truncate_curried(0);
        let t5 = truncate_curried(5);
        let t15 = truncate_curried(15);

        assert_eq!(t0("abc"), "…");
        assert_eq!(t0(""), "");
        assert_eq!(t5("Tiếng"), "Tiếng");
        assert_eq!(t5("Tiếng Việt"), "Tiếng…");
        assert_eq!(t15("Rust là tuyệt"), truncate(15, "Rust là tuyệt"));
    }

    #[test]
    fn test_16_generated_ban_filters_are_independent() {
        let tech_filter = make_ban_filter(vec!["spam".to_string()]);
        let finance_filter = make_ban_filter(vec!["lừa đảo".to_string(), "".to_string()]);

        assert!(tech_filter("bài viết hay"));
        assert!(!tech_filter("đây là SPAM"));
        assert!(finance_filter("đây là SPAM"));
        assert!(!finance_filter("Cảnh báo LỪA ĐẢO"));
    }

    #[test]
    fn test_17_censor_handles_case_overlap_empty_and_unicode() {
        let censor = make_censor(vec![
            "spam".to_string(),
            "spammer".to_string(),
            "lừa đảo".to_string(),
            "".to_string(),
        ]);
        assert_eq!(censor("đây là SPAM".to_string()), "đây là ****");
        assert_eq!(censor("Cấm Spammer nhé".to_string()), "Cấm ******* nhé");
        assert_eq!(censor("Lừa Đảo nè".to_string()), "******* nè");
        assert_eq!(censor("".to_string()), "");
        assert_eq!(censor("bình luận sạch".to_string()), "bình luận sạch");
    }

    #[test]
    fn test_18_validator_preserves_check_before_mask_invariant() {
        let banned = vec!["spam".to_string()];
        let is_clean = make_ban_filter(banned.clone());
        let censor = make_censor(banned);
        let mut logs = Vec::new();
        {
            let mut validator = make_validator(is_clean, censor, |r| logs.push(r));
            let cleaned = validator(7, "  tin SPAM giả  ");
            assert_eq!(cleaned, "tin **** giả");
        }
        assert_eq!(
            logs,
            vec![LogRecord {
                comment_id: 7,
                verdict: "CHỨA TỪ CẤM — ĐÃ CHE".to_string()
            }]
        );
    }

    #[test]
    fn test_19_validator_dependency_injection_swaps_sinks_cleanly() {
        let banned = vec!["lừa đảo".to_string()];
        let clean_fn = make_ban_filter(banned.clone());
        let censor_fn = make_censor(banned);

        let mut audit_count = 0usize;
        let mut counter_validator = make_validator(&clean_fn, &censor_fn, |_| audit_count += 1);
        assert_eq!(counter_validator(1, "  ok  "), "ok");
        assert_eq!(counter_validator(2, "  lừa đảo "), "*******");
        drop(counter_validator);
        assert_eq!(audit_count, 2);
    }

    #[test]
    fn test_20_strict_moderator_rejects_empty_and_oversized_comments() {
        let mut logs = Vec::new();
        let mut moderator = make_strict_moderator(10, vec!["spam".to_string()], |r| logs.push(r));

        assert_eq!(
            moderator(1, "   \t\n\0  "),
            Err(ModerationError::EmptyComment)
        );
        assert_eq!(
            moderator(2, "12345678901"),
            Err(ModerationError::ExceedsMaxLength { len: 11, max: 10 })
        );
        // Hai đầu vào lỗi đều ngắn mạch, KHÔNG ghi log kiểm duyệt
        drop(moderator);
        assert!(logs.is_empty());
    }

    #[test]
    fn test_21_strict_moderator_end_to_end_normalization_and_logging() {
        let mut logs = Vec::new();
        let banned = vec!["spam".to_string(), "lừa đảo".to_string()];
        let mut moderator = make_strict_moderator(80, banned, |r| logs.push(r));

        let ok_res = moderator(10, "   rust\t\t2024   tuyệt vời  ").unwrap();
        assert_eq!(
            ok_res,
            ModerationOutcome {
                comment_id: 10,
                cleaned_text: "Rust 2024 tuyệt vời".to_string(),
                was_censored: false,
            }
        );

        let censored_res = moderator(11, "  cẩn thận\x07   SPAM   này ").unwrap();
        assert_eq!(
            censored_res,
            ModerationOutcome {
                comment_id: 11,
                cleaned_text: "Cẩn thận **** này".to_string(),
                was_censored: true,
            }
        );

        drop(moderator);
        assert_eq!(logs.len(), 2);
        assert_eq!(logs[0].verdict, "HỢP LỆ");
        assert_eq!(logs[1].verdict, "CHỨA TỪ CẤM — ĐÃ CHE");
    }

    #[test]
    fn test_22_closure_layouts_confirm_zst_vs_fat_pointer() {
        let m = inspect_closure_layouts();
        assert_eq!(m.fn_item_bytes, 0);
        assert_eq!(m.composed_static_bytes, 0);
        assert_eq!(m.fn_ptr_bytes, m.word_bytes);
        assert_eq!(m.curried_usize_bytes, m.word_bytes);
        assert_eq!(m.boxed_dyn_bytes, 2 * m.word_bytes);
    }
}
