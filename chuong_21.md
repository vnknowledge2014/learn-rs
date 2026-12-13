# Chương 21: Khái niệm Siêu lập trình: Khi code tự động viết code (Declarative Macros: macro_rules! & Syntax Matchers)

## Giới thiệu & Mục tiêu học tập

Chào mừng bạn bước vào **Chủ đề 4: Siêu lập trình (Meta Programming)** — cảnh giới đỉnh cao của nghệ thuật lập trình trong Rust! Cho đến lúc này, bạn đã quen thuộc với việc viết mã nguồn để ra lệnh cho máy tính xử lý các con số, chuỗi ký tự, cấu trúc dữ liệu và các giao ước trait. Tất cả những thao tác đó đều xoay quanh việc: **Code xử lý Dữ liệu (Code processes Data)**.

Tuy nhiên, có bao giờ bạn tự hỏi:
- *Làm sao macro `println!("Xin chào {}", name)` có thể nhận số lượng tham số tùy ý (1 tham số, 3 tham số hay 10 tham số đều được), trong khi hàm thông thường `fn` trong Rust luôn bắt buộc số lượng tham số cố định?*
- *Làm sao macro `vec![1, 2, 3]` có thể tự động tạo ra một `Vec` đã được nạp sẵn các giá trị ban đầu chỉ bằng một dòng lệnh ngắn ngủi?*
- *Liệu chúng ta có thể viết ra những đoạn mã có khả năng... **tự động viết ra mã nguồn khác** để giải phóng lập trình viên khỏi hàng trăm dòng code lặp đi lặp lại nhàm chán (boilerplate code)?*

Câu trả lời nằm ở **Siêu lập trình (Metaprogramming)** và vũ khí cốt lõi đầu tiên của nó: **Macro khai báo (`macro_rules!`)**. Trong Rust, macro không phải là công cụ tìm-và-thay-thế chuỗi thô sơ như tiền xử lý `#define` của C/C++ (vốn rất dễ gây lỗi thứ tự ưu tiên toán tử, tính lặp đối số và xung đột tên biến). Macro trong Rust là một phần chính thức của trình biên dịch `rustc`, hoạt động trực tiếp trên các thẻ bài cú pháp (syntax tokens) và cây cú pháp trừu tượng (AST), đảm bảo an toàn tuyệt đối về mặt kiểu dữ liệu và bộ nhớ.

Mục tiêu học tập của chương này:
- Hiểu rõ bản chất **Siêu lập trình (Metaprogramming)**: Viết mã nguồn để sinh ra mã nguồn tại thời điểm biên dịch (Compile-time).
- Phân biệt sự khác nhau cốt lõi giữa **Hàm (`fn`)** thực thi lúc chạy (Runtime) và **Macro (`!`)** mở rộng lúc biên dịch (Compile-time).
- Nhận biết hai phân loại Macro lớn trong Rust: **Macro khai báo (`macro_rules!`)** và **Macro thủ tục (Procedural Macros)**.
- Làm chủ cú pháp định nghĩa `macro_rules!` và các **Bộ khớp cú pháp (Syntax Matchers / Designators)** (viết kèm tiền tố đô la \$): `expr`, `ident`, `ty`, `stmt`, `path`, `block`, `literal`.
- Sử dụng các macro tích hợp sẵn hỗ trợ gỡ lỗi: `stringify!`, `file!`, `line!`.
- Biết cách dùng công cụ `cargo expand` để soi tận mắt đoạn mã máy tính thực sự nhìn thấy sau khi macro bung ra.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Hãy cùng giải mã khái niệm Siêu lập trình qua hai hình ảnh vô cùng sinh động trong đời thực:

```
┌──────────────────────────────────────────────────────────────────────────────────┐
│              HÌNH TƯỢNG ĐỜI SỐNG: NGƯỜI THỢ THỦ CÔNG VS MÁY IN KHUÔN ĐÚC         │
├────────────────────────────────────────┬─────────────────────────────────────────┤
│        HÀM THÔNG THƯỜNG (FN)           │          MACRO TRONG RUST (!)           │
│     "Người thợ làm bánh thủ công"      │      "Chiếc máy dập khuôn tự động"      │
│                                        │                                         │
│ - Ngồi trực tiếp tại quầy lúc nửa đêm  │ - Trước khi mở cửa tiệm (Compile-time): │
│ - Khi có khách gọi món (Runtime):      │   Chiếc máy dập tự động dập sẵn 1.000   │
│   Mới bắt đầu đập trứng, nhào bột,     │   vỏ bánh hoàn hảo y như đúc!           │
│   nướng bánh thủ công từng chiếc một.  │ - Khi khách đến mua lúc nửa đêm:        │
│ - Tốn công sức và thời gian lúc chạy!  │   Chỉ việc lấy trao tay ngay lập tức!   │
│                                        │ - Tốc độ ánh sáng, không trễ 1 giây nào!│
└────────────────────────────────────────┴─────────────────────────────────────────┘
```

### 1. Thợ làm bánh thủ công vs Máy dập khuôn công nghiệp
- **Hàm thông thường (`fn`)**: Giống như người thợ làm bánh thủ công ngồi trực trong tiệm bánh:
  - Khi chương trình đang chạy trên máy chủ (`Runtime`), có yêu cầu gửi tới, CPU mới bắt đầu nhảy vào hàm, thực hiện tuần tự từng phép tính, tiêu tốn xung nhịp CPU và chiếm dụng ngăn xếp bộ nhớ (Stack).
- **Macro (`macro_rules!`)**: Giống như chiếc máy dập khuôn cơ khí được lập trình sẵn trước giờ mở cửa:
  - Tại thời điểm biên dịch (`Compile-time`), chiếc máy dập đọc bản vẽ thiết kế của bạn và **dập sẵn toàn bộ mã nguồn cần thiết ra văn bản**.
  - Khi chương trình thực sự chạy, toàn bộ mã đó đã được biên dịch thành mã máy tối ưu hóa cao nhất. Không có chi phí gọi hàm, không có độ trễ lúc chạy!

### 2. Trò chơi Điền từ vào chỗ trống (Mad Libs)
Hãy nhớ lại trò chơi điền từ vào chỗ trống thời thơ ấu:
- Bạn có một câu chuyện mẫu: *"Hôm nay, bạn `[TÊN]` đã đi đến `[ĐỊA_DANH]` để mua `[SỐ_LƯỢNG]` quả `[TRÁI_CÂY]`."*
- Các ô vuông `[TÊN]`, `[ĐỊA_DANH]`, `[SỐ_LƯỢNG]` chính là các **Bộ khớp cú pháp (Matchers)** trong Macro của Rust!
- Khi bạn điền từ vào:
  - Điền: An, Chợ Bến Thành, 5, Xoài.
  - Macro lập tức ráp nối thành một câu hoàn chỉnh: *"Hôm nay, bạn An đã đi đến Chợ Bến Thành để mua 5 quả Xoài."*

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Vòng đời Biên dịch: Macro diễn ra ở đâu trong `rustc`?

Để hiểu tại sao Macro lại có sức mạnh phi thường, hãy nhìn vào quy trình làm việc của trình biên dịch `rustc`:

```
Mã nguồn thô (.rs)
      │
      ▼
[1. Bộ phân tích từ vựng (Lexer)] ──► Biến văn bản thành dòng Thẻ bài (TokenStream)
      │
      ▼
[2. Bộ phân tích cú pháp (Parser)] ──► Dựng Cây cú pháp trừu tượng (AST)
      │
      ▼
[3. Mở rộng Macro (Macro Expansion)] ◄─── MACRO HOẠT ĐỘNG TẠI ĐÂY!
      │                                   (Bung code mới ngay trên AST,
      │                                    trước khi kiểm tra kiểu)
      ▼
[4. Kiểm tra kiểu & Vay mượn (Type & Borrow Checker)] ──► Kiểm tra quyền sở hữu (ownership)
      │
      ▼
[5. Trình sinh mã LLVM] ──► Tệp thực thi nhị phân (.exe / ELF)
```

Vì Macro được mở rộng ở **Giai đoạn 3** — sau khi mã nguồn đã được dựng thành cây cú pháp, nhưng **trước** khi trình biên dịch kiểm tra kiểu dữ liệu và quyền sở hữu:
1. Macro có thể sinh ra các định nghĩa hàm mới, struct mới, hoặc cài đặt trait mới mà các dòng mã phía sau có thể sử dụng bình thường.
2. Macro không bị ràng buộc bởi kiểu dữ liệu tại thời điểm viết, cho phép bạn truyền vào tên biến, tên kiểu, hoặc cả một khối lệnh.
3. Toàn bộ mã do macro sinh ra vẫn phải bước qua bước kiểm tra nghiêm ngặt của Bộ kiểm tra mượn (Borrow Checker) ở Giai đoạn 4, đảm bảo an toàn tuyệt đối, không thể gây lỗi tràn bộ nhớ đệm (buffer) hay rò rỉ ô nhớ!

### 2. Cấu trúc Cú pháp của `macro_rules!`

Một macro khai báo được định nghĩa bằng cú pháp so khớp khuôn mẫu (Pattern Matching) tương tự như lệnh `match`:

```rust
macro_rules! my_macro {
    // Nhánh 1: So khớp với khuôn mẫu A
    ( pattern_a ) => {
        // Đoạn mã sinh ra tương ứng
    };
    // Nhánh 2: So khớp với khuôn mẫu B
    ( pattern_b ) => {
        // Đoạn mã sinh ra tương ứng
    };
}
```

### 3. Bảng tra cứu các Bộ khớp cú pháp (Syntax Designators)

Mỗi vị trí điền dữ liệu trong macro đều bắt đầu bằng dấu đô la (\$), theo sau là tên định danh và **Bộ chỉ định cú pháp (Syntax designator)**:

| Bộ chỉ định (viết kèm \$) | Tên tiếng Anh | Ý nghĩa trong cú pháp Rust | Ví dụ thực tế |
|---|---|---|---|
| **`e:expr`** | Expression | Bất kỳ biểu thức nào sinh ra giá trị | `1 + 2`, `x * 5`, `String::new()` |
| **`i:ident`** | Identifier | Tên định danh (tên biến, tên hàm, tên struct) | `quantity`, `User`, `sum_all` |
| **`t:ty`** | Type | Một kiểu dữ liệu hợp lệ trong Rust | `i32`, `String`, `Vec<u8>`, `&str` |
| **`s:stmt`** | Statement | Một câu lệnh, **không** kèm dấu `;` ở cuối | `let x = 10`, `count += 1` |
| **`p:path`** | Path | Đường dẫn định danh mô-đun hoặc kiểu dữ liệu | `std::collections::HashMap`, `crate::api` |
| **`b:block`** | Block | Một khối mã được bao bọc bởi cặp ngoặc `{}` | `{ let a = 1; a + 2 }` |
| **`lit:literal`** | Literal | Một hằng số nguyên bản | `42`, `"Xin chào"`, `true`, `'🦀'` |
| **`tt:tt`** | Token Tree | Một thẻ bài đơn lẻ hoặc một nhóm ngoặc `()` `[]` `{}` | Bất kỳ ký tự cú pháp hợp lệ nào |

### 4. Công cụ Ma thuật: `stringify!` và `cargo expand`

- **`stringify!(...)`**: Chuyển đổi trực tiếp đoạn mã nguồn thành một chuỗi ký tự `&str` ngay lúc biên dịch mà không cần tính toán giá trị của nó.
  - Ví dụ: `stringify!(1 + 1)` sẽ sinh ra chuỗi `"1 + 1"`, chứ không phải `"2"`!
- **`cargo expand`**: Công cụ dòng lệnh cài đặt qua `cargo install cargo-expand`. Nó cho phép bạn in toàn bộ mã nguồn của dự án ra màn hình sau khi tất cả các macro đã được bung ra hoàn toàn. Đây là chiếc "kính lúp soi macro" không thể thiếu của mọi lập trình viên Rust chuyên nghiệp.

---

## Mã nguồn minh họa thực chiến (Idiomatic Runnable Rust Blueprint)

Chương trình hoàn chỉnh dưới đây xây dựng một **Bộ công cụ Siêu lập trình Tiện ích (Metaprogramming Utility Toolkit)** gồm 3 macro thực chiến:
1. `hash_map!`: Macro tạo nhanh `HashMap` theo phong cách từ điển JSON trực quan.
2. `inspect_var!`: Macro soi sáng thông tin nội bộ của biến (tên biến, giá trị, tệp tin, dòng mã).
3. `measure_time!`: Macro bọc một khối lệnh bất kỳ để đo thời gian thực thi của nó.

```rust
// Tệp: src/main.rs
// Chương trình thực chiến làm chủ macro_rules! và Bộ khớp cú pháp trong Rust

use std::collections::HashMap;
use std::time::Instant;

// ============================================================================
// 1. MACRO TẠO NHANH HASHMAP VỚI CÚ PHÁP TỪ ĐIỂN: hash_map!
// ============================================================================

/// Macro nhận vào các cặp $key => $value cách nhau bởi dấu phẩy
/// Hỗ trợ dấu phẩy tùy chọn ở cuối cùng $(,)?
macro_rules! hash_map {
    // Nhánh xử lý: $( $key:expr => $value:expr ),*
    ( $( $key:expr => $value:expr ),* $(,)? ) => {
        {
            let mut map = HashMap::new();
            $(
                map.insert($key, $value);
            )*
            map
        }
    };
}

// ============================================================================
// 2. MACRO SOI SÁNG VÀ KIỂM TOÁN BIẾN: inspect_var!
// ============================================================================

/// Macro sử dụng $i:ident và $e:expr kết hợp với stringify!, file!, line!
/// Giúp lập trình viên gỡ lỗi với thông tin vị trí mã nguồn cực kỳ chi tiết
macro_rules! inspect_var {
    ( $var:ident ) => {
        println!(
            "[KIỂM TOÁN] Biến `{}` = {:?} (Tại tệp: {}, Dòng: {})",
            stringify!($var),
            $var,
            file!(),
            line!()
        );
    };
    ( $label:expr, $expression:expr ) => {
        println!(
            "[KIỂM TOÁN: {}] Biểu thức `{}` có giá trị = {:?} (Dòng: {})",
            $label,
            stringify!($expression),
            $expression,
            line!()
        );
    };
}

// ============================================================================
// 3. MACRO ĐO THỜI GIAN KHỐI LỆNH: measure_time!
// ============================================================================

/// Macro nhận một nhãn mô tả $name:expr và một khối mã $body:block
/// Trả về trực tiếp kết quả của khối mã đó!
macro_rules! measure_time {
    ( $name:expr, $body:block ) => {{
        println!(">>> [BẮT ĐẦU ĐO] {}", $name);
        let start = Instant::now();
        let result = $body; // Thực thi khối lệnh
        let elapsed = start.elapsed();
        println!(">>> [KẾT THÚC] {} hoàn thành trong: {:?}", $name, elapsed);
        result // Trả kết quả của khối lệnh về phía người gọi
    }};
}

// ============================================================================
// CHƯƠNG TRÌNH THỰC THI CHÍNH
// ============================================================================

fn main() {
    println!("============================================================");
    println!("     BỘ CÔNG CỤ SIÊU LẬP TRÌNH: DECLARATIVE MACRO RULES     ");
    println!("============================================================");

    // ------------------------------------------------------------------------
    // TÌNH HUỐNG 1: Sử dụng macro hash_map! tạo cấu hình hệ thống
    // ------------------------------------------------------------------------
    println!("\n1. Khởi tạo Bản đồ thông số máy chủ bằng cú pháp trực quan:");
    let server_config = hash_map! {
        "port" => "8080",
        "ip_address" => "192.168.1.100",
        "environment" => "production",
        "status" => "active", // Hỗ trợ dấu phẩy ở phần tử cuối cùng!
    };

    for (key, value) in &server_config {
        println!("  - Tham số `{}`: {}", key, value);
    }

    // ------------------------------------------------------------------------
    // TÌNH HUỐNG 2: Sử dụng macro inspect_var! để soi dữ liệu
    // ------------------------------------------------------------------------
    println!("\n2. Soi sáng biến số và biểu thức bằng siêu lập trình:");
    let average_score = 8.75;
    let class_list = vec!["An", "Bình", "Cường"];

    // Gỡ lỗi biến đơn lẻ qua $ident
    inspect_var!(average_score);
    inspect_var!(class_list);

    // Gỡ lỗi biểu thức phức tạp qua $expr
    inspect_var!("Tính toán điểm cộng", average_score + 1.25);

    // ------------------------------------------------------------------------
    // TÌNH HUỐNG 3: Đo lường khối lệnh tính toán qua measure_time!
    // ------------------------------------------------------------------------
    println!("\n3. Đo lường hiệu năng của một khối thuật toán:");

    let total_accumulated = measure_time!("Tính tổng dãy 1 triệu số", {
        let mut total: u64 = 0;
        for i in 1..=1_000_000 {
            total += i;
        }
        total // Giá trị trả về từ khối block
    });

    println!("-> Kết quả tính được từ khối mã: {}", total_accumulated);

    println!("\n============================================================");
    println!("     XÁC THỰC CÁC MACRO KHAI BÁO HOÀN THÀNH AN TOÀN TUYỆT ĐỐI");
    println!("============================================================");
}

// ============================================================================
// KIỂM THỬ
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_map_accepts_trailing_comma() {
        let m = hash_map! { "a" => 1, "b" => 2, };
        assert_eq!(m.len(), 2);
        assert_eq!(m.get("b"), Some(&2));
    }

    #[test]
    fn measure_time_returns_block_value() {
        let v = measure_time!("cộng", { 40 + 2 });
        assert_eq!(v, 42);
    }
}
```

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Khi bắt đầu viết macro với `macro_rules!`, bạn sẽ gặp những lỗi biên dịch rất đặc thù của bộ phân tích cú pháp:

| Mã lỗi | Thông báo mẫu từ trình biên dịch | Nguyên nhân cốt lõi | Cách khắc phục nhanh |
|---|---|---|---|
| **E0423** | `expected function, found macro 'println'` | Bạn gọi một macro nhưng quên viết dấu chấm than `!` ở phía sau tên macro (ví dụ viết `println("...")` thay vì `println!("...")`). | Thêm dấu chấm than `!` ngay sau tên macro: `my_macro!(...)`. |
| **Lỗi cú pháp** (không có mã) | `no rules expected ','` (hoặc token khác) | Tham số bạn truyền vào khi gọi macro không khớp với bất kỳ nhánh so khớp nào đã được định nghĩa trong `macro_rules!`. | Kiểm tra lại khuôn mẫu ở vế trái: dấu ngăn cách (dấu phẩy, dấu mũi tên `=>`), kiểu dữ liệu của matcher, hoặc bổ sung thêm nhánh so khớp mới. |
| **Lỗi cú pháp** (không có mã) | lỗi phân mảnh biểu thức `expr` theo sau ngay bởi định danh `ident` (`is not allowed for expr fragments`) | Quy tắc an toàn cú pháp của Rust: Sau một biểu thức `expr`, bạn chỉ được phép đặt các ký tự phân cách an toàn như `,`, `;`, hoặc `=>`. Bạn không thể đặt ngay một định danh khác liền kề vì trình biên dịch sẽ bị nhập nhằng cú pháp. | Đặt dấu phẩy `,` hoặc dấu chấm phẩy `;` ngăn cách giữa các matcher. |
| **E0425** | `cannot find value 'x' in this scope` | Mã bên trong thân macro tham chiếu đến một biến cục bộ (vd `x`) không được truyền vào qua tham số. Vì **tính vệ sinh (hygiene)**, macro không "nhìn thấy" biến cục bộ của người gọi, kể cả khi ở chỗ gọi có biến `x`. | Đảm bảo các biến cần thiết được truyền trực tiếp vào macro qua tham số, hoặc sử dụng đường dẫn đầy đủ dạng `std::...` hoặc biến trỏ crate gốc của `macro_rules!`. |

### Phân tích lỗi thực tế "no rules expected":

```rust
// Định nghĩa macro chỉ nhận 1 biểu thức:
macro_rules! print_double {
    ( $x:expr ) => {
        println!("{}", $x * 2);
    };
}

fn broken_macro() {
    print_double!(10); // Hợp lệ!

    // LỖI: no rules expected `,`
    // print_double!(10, 20); // Sai vì macro không có nhánh nhận 2 tham số!
}

// Cách sửa chữa: Bổ sung nhánh nhận 2 tham số hoặc dùng cú pháp lặp $( ... ),*
macro_rules! print_double_fixed {
    ( $x:expr ) => { println!("{}", $x * 2); };
    ( $x:expr, $y:expr ) => { println!("{} và {}", $x * 2, $y * 2); };
}
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 4 Điểm cốt lõi cần ghi nhớ:
1. **Bản chất Siêu lập trình**: Code sinh ra code tại thời điểm biên dịch (Compile-time), không gây ra bất kỳ chi phí trễ nào lúc chạy (Zero Runtime Overhead).
2. **Sức mạnh vượt trội so với Hàm**: Macro chấp nhận số lượng tham số linh hoạt, có thể nhận cả định danh và kiểu dữ liệu, cho phép sáng tạo cú pháp mới (DSL).
3. **Bộ khớp cú pháp (Matchers)**: Sử dụng các designator chuẩn xác (`expr`, `ident`, `ty`, `block` đứng sau ký hiệu đô la \$) để định hình khung mẫu tiếp nhận mã nguồn.
4. **Vũ khí gỡ lỗi**: Khai thác sức mạnh của `stringify!`, `file!`, `line!`, và công cụ `cargo expand` để thấu suốt bản chất mã nguồn sau khi được bung ra.

### Bài tập rèn luyện tự giải:
1. **Bài tập 1 (Macro Hoán đổi Biến)**:  
   Hãy viết một macro mang tên `swap!` (nhận hai định danh biến `a:ident`, `b:ident` kèm tiền tố đô la \$) và hoán đổi giá trị của chúng cho nhau bằng một biến tạm. Viết hàm `main` kiểm tra với hai biến số nguyên `mut x = 5; mut y = 10;`.

2. **Bài tập 2 (Macro So sánh Giá trị Lớn nhất)**:  
   Viết một macro `max_of!` (nhận hai biểu thức `a:expr`, `b:expr` kèm tiền tố đô la \$) sử dụng biểu thức `if/else` để trả về giá trị lớn hơn giữa hai biểu thức. Đảm bảo kết quả của macro có thể được gán trực tiếp vào một biến bất biến: `let max = max_of!(15, 27);`.

3. **Bài tập 3 (Tư duy thiết kế Macro vs Hàm)**:  
   Khi nào bạn nên viết một hàm bình thường `fn`, và khi nào bạn thực sự bắt buộc phải dùng `macro_rules!`? Hãy liệt kê 3 trường hợp mà hàm thông thường hoàn toàn bất lực không thể giải quyết được.

---

### Gợi ý & Lời giải

<details>
<summary><b>Bài tập 1 — Gợi ý</b></summary>

Bộ khớp định danh `ident` (dạng metavariable `a`) bắt một **định danh**, nên bên trong macro bạn dùng nó như một biến bình thường. Cần một biến tạm — và biến đó do macro tự sinh, người dùng không thấy.
</details>

<details>
<summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
macro_rules! swap {
    ($a:ident, $b:ident) => {{
        // Biến tạm này chỉ tồn tại trong khối `{{ }}` của macro.
        // Nhờ TÍNH VỆ SINH, nó không bao giờ đụng biến cùng tên của người gọi.
        let tmp = $a;
        $a = $b;
        $b = tmp;
    }};
}

fn main() {
    let mut x = 5;
    let mut y = 10;
    swap!(x, y);
    assert_eq!((x, y), (10, 5));

    // Người dùng CÓ một biến tên `tmp` — macro vẫn chạy đúng.
    let mut tmp = 999;
    let mut z = 1;
    swap!(tmp, z);
    assert_eq!((tmp, z), (1, 999));

    println!("x={x} y={y} tmp={tmp} z={z}");
}
```

Bài này tồn tại để chỉ ra **tính vệ sinh (hygiene)**: biến `tmp` bên trong macro và biến `tmp` của người gọi là hai thứ khác nhau, dù trùng tên. Trong C, cùng đoạn macro này sẽ hỏng — đó là lý do lập trình viên C phải đặt tên kiểu `__tmp_swap_internal`.
</details>

<details>
<summary><b>Bài tập 2 — Gợi ý</b></summary>

Bộ khớp biểu thức `expr` (dạng metavariable `a`) bắt một **biểu thức**. Macro phải trả về giá trị nên dùng `{{ }}` (khối biểu thức), và nhớ gán biểu thức vào biến trước khi so sánh — nếu không nó bị *tính hai lần*.
</details>

<details>
<summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
macro_rules! max_of {
    ($a:expr, $b:expr) => {{
        // Gán ra biến TRƯỚC khi so sánh. Nếu viết thẳng
        //     if $a > $b { $a } else { $b }
        // thì $a bị tính HAI lần — với `max_of!(counter(), 3)` là gọi counter() hai lượt.
        let a = $a;
        let b = $b;
        if a > b { a } else { b }
    }};
}

fn main() {
    let max = max_of!(15, 27);
    assert_eq!(max, 27);

    // Kiểm chứng: biểu thức chỉ được tính MỘT lần.
    let mut calls = 0;
    let mut counter = || { calls += 1; 7 };
    let _ = max_of!(counter(), 3);
    assert_eq!(calls, 1, "biểu thức phải chỉ tính một lần");

    println!("max = {max}");
}
```

Lỗi "tính nhiều lần" là cái bẫy kinh điển của macro. Nó vô hại với `max_of!(15, 27)` nhưng thành thảm hoạ với `max_of!(queue.pop_front().unwrap_or(0), 0)`.
</details>

<details>
<summary><b>Bài tập 3 — Gợi ý</b></summary>

Nghĩ tới ba thứ hàm **không thể** làm: nhận số tham số tuỳ ý, nhìn thấy mã nguồn của tham số, và sinh ra định nghĩa mới.
</details>

<details>
<summary><b>Bài tập 3 — Lời giải</b></summary>

Ba trường hợp hàm bất lực:

**1. Số lượng tham số tuỳ ý.** `println!("{} {}", a, b)` và `println!("{}", a)` là cùng một macro. Hàm Rust có **arity cố định** — muốn hỗ trợ 1..N tham số phải viết N hàm, hoặc ép người dùng đóng gói vào `Vec`/tuple (và khi đó mọi phần tử phải cùng kiểu).

**2. Cần chính VĂN BẢN của tham số.** `assert!(a == b)` khi thất bại in ra chính *văn bản biểu thức*: `assertion failed: a == b`. Hàm chỉ nhận được giá trị — nó không có cách nào biết người gọi đã viết gì. Tương tự `dbg!(x * 2)` in ra được `x * 2 = 14`. (Riêng `assert_eq!` từ Rust 1.73 chỉ in ``assertion `left == right` failed`` kèm hai giá trị, không in văn bản biểu thức.)

**3. Sinh ra định nghĩa mới.** Macro có thể mở rộng thành `struct`, `impl`, `fn` — những thứ hàm không tạo được vì hàm chạy *sau khi* biên dịch đã xong. Đây là cơ sở của `#[derive(Debug)]`: nó viết hộ bạn một khối `impl`.

**Ngoài ra**, macro chạy trước kiểm tra kiểu nên nhận được đối số **khác kiểu nhau** ở cùng vị trí: `vec![1, 2, 3]` và `vec!["a", "b"]` dùng chung một macro mà không cần generic.
</details>
