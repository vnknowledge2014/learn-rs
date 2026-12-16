# Chương 21: Khái niệm Siêu lập trình: Khi code tự động viết code (Declarative Macros: macro_rules! & Syntax Matchers)

## Giới thiệu & Mục tiêu học tập

Trong suốt hàng chục năm phát triển phần mềm hệ thống bằng C và C++, một dòng tiền xử lý tưởng như vô hại lại trở thành thủ phạm đứng sau vô số lỗi nghiêm trọng được ghi nhận trong chuẩn bảo mật **CERT C (`PRE31-C`)** và lịch sử bảo trì hạt nhân Linux: `#define MAX(a, b) ((a) > (b) ? (a) : (b))` hoặc `#define SQUARE(x) x * x`. Vì bộ tiền xử lý của C chỉ thực hiện thao tác tìm-và-thay-thế chuỗi văn bản thuần túy trước khi trình biên dịch kịp hiểu cấu trúc ngữ pháp, câu lệnh `SQUARE(1 + 2)` bị viết lại mù quáng thành `1 + 2 * 1 + 2 = 5` thay vì `9`. Tệ hơn nữa, một lệnh gọi `MAX(read_mmio_reg(), threshold)` hoặc `MAX(index++, buffer_len)` trong mã nhúng hay trình điều khiển thiết bị sẽ **kích hoạt biểu thức đầu vào hai lần** mỗi khi vế điều kiện đúng — làm sai lệch thanh ghi phần cứng hoặc trượt quá giới hạn bộ đệm ngay trong lúc chạy thực tế. Khi các kỹ sư cố gắng bọc macro bằng tiện ích mở rộng khối lệnh và khai báo biến tạm tên `_tmp`, những macro lồng nhau lại vướng vào lỗi **chiếm đoạt biến (*variable capture*)**: biến tạm ở tầng trong âm thầm che khuất hoặc ghi đè biến trùng tên ở tầng ngoài.

Ở một mặt trận khác của kỹ thuật phần mềm hiện đại, căn bệnh **lệch pha mã lặp (*boilerplate drift*)** xuất hiện ngay khi bạn thiết kế các hệ thống an toàn kiểu dữ liệu như ở [Chương 20](./chuong_20.md). Giả sử dịch vụ cổng mạng của bạn cần hai mươi kiểu số bọc có kiểm chứng biên (như cổng dịch vụ `1024..=65535`, số luồng làm việc `1..=256`, hạn mức thử lại `0..=10`) kèm triển khai đồng bộ cho `Display`, `TryFrom`, `#[repr(transparent)]`, cộng thêm một bảng tra cứu vài chục mã trạng thái giao thức ánh xạ hai chiều giữa mã số nguyên, biến thể `enum` và chuỗi mô tả. Nếu sao chép thủ công hàng trăm dòng mã gần như giống hệt nhau đó, chỉ cần một kỹ sư cập nhật tên biến thể mới mà quên bổ sung vào hàm ánh xạ ngược hay chuỗi định dạng nhật ký là hệ thống lập tức phát sinh sai lệch âm thầm.

Đó chính là lý do **Siêu lập trình (*Metaprogramming*)** tồn tại trong Rust — và vũ khí nền tảng đầu tiên mở màn cho Chủ đề 4 là **Macro khai báo (`macro_rules!`)** cùng hệ thống **Bộ khớp cú pháp (*Syntax Matchers*)**. Khác với `#define` thô sơ của C/C++, `macro_rules!` là một bộ phận chính thức bên trong trình biên dịch `rustc`: nó thao tác trực tiếp trên các thẻ bài cú pháp có cấu trúc (*Token Trees*) và cây cú pháp trừu tượng (*Abstract Syntax Tree — AST*), hoàn tất việc sinh mã **trước** khi bộ kiểm tra kiểu và bộ kiểm tra mượn (*Borrow Checker*) tiến hành thẩm định toàn bộ mã vừa được mở rộng. Chương này kế thừa trực tiếp tư duy mô hình hóa kiểu bọc từ [Chương 20](./chuong_20.md), nối mạch kiến thức phần cứng và đường ống biên dịch từ [Chương 01](./chuong_01.md) đến [Chương 12](./chuong_12.md), đồng thời đặt viên gạch nền tảng trước khi bạn đi sâu vào tính vệ sinh ngữ cảnh cú pháp và mẫu lặp đệ quy ở [Chương 22](./chuong_22.md), macro thủ tục phân tích AST bằng `syn` và `quote` ở [Chương 23](./chuong_23.md)–[Chương 24](./chuong_24.md), cũng như kỹ thuật kiểm chứng mã sinh tự động ở [Chương 55](./chuong_55.md). Bạn có thể tra cứu nhất quán mọi thuật ngữ Việt–Anh của chủ đề này trong [GLOSSARY.md](./GLOSSARY.md).

Mục tiêu học tập của chương này:
- Phân biệt siêu lập trình lúc biên dịch với hàm thực thi lúc chạy về tham số và chi phí.
- Giải phẫu vị trí mở rộng macro trong đường ống rustc trước pha kiểm tra kiểu và sở hữu.
- Sử dụng chính xác mười bộ chỉ định cú pháp cùng quy tắc tập theo sau chống nhập nhằng.
- Thiết kế macro an toàn với khối biểu thức, đánh giá một lần và tính vệ sinh biến.
- Khai thác các macro nội tại và công cụ cargo expand để kiểm toán mã sinh tự động.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Để nắm bắt chính xác điều gì xảy ra bên trong máy tính khi một hàm chạy đối đầu với một macro mở rộng, hãy hình dung hai dây chuyền sản xuất công nghiệp dưới đây:

```text
┌───────────────────────────────────────────────────────────────────────────────────────┐
│        HÌNH TƯỢNG ĐỜI SỐNG: THỢ THỦ CÔNG (fn) VS MÁY DẬP KHUÔN CÓ KHÓA (macro)        │
├───────────────────────────────────────────────────────────────────────────────────────┤
│ 1. HÀM THÔNG THƯỜNG (`fn`)                │ 2. MACRO KHAI BÁO (`macro_rules!`)        │
│    "Người thợ lắp ráp lúc có đơn"         │    "Máy dập khuôn cơ khí trước giờ mở"    │
│                                           │                                           │
│ · Khi hệ thống đang chạy (Runtime):       │ · Trước khi giao hàng (Compile-time):     │
│   Mỗi lần có yêu cầu, CPU phải chuẩn bị   │   Máy dập đọc khuôn mẫu `macro_rules!`,   │
│   khung ngăn xếp (Stack frame), truyền    │   ghép các mảnh cú pháp khớp khuôn, dập   │
│   đúng số lượng và đúng kiểu tham số      │   thẳng ra mã nguồn Rust hoàn chỉnh!      │
│   cố định đã ký kết từ trước.             │ · Khi chạy thật: không còn dấu vết lời    │
│ · Thợ chỉ nhìn thấy GIÁ TRỊ trong hộp,    │   gọi macro; chỉ còn mã máy tối ưu nhất   │
│   không biết người gọi đã gõ tên biến gì. │   sau khi đã qua Borrow Checker kiểm tra. │
├───────────────────────────────────────────────────────────────────────────────────────┤
│ 3. BẢN MẪU ĐIỀN TỪ CÓ KHÓA HÌNH HỌC ("Mad Libs" Kiểm soát bởi Trình biên dịch)        │
│                                                                                       │
│   C `#define`:  Cắt dán băng keo mù quáng -> Dễ rách toán tử, kẹt biến trùng tên!     │
│   Rust macro:   Mỗi ô trống mang "chốt khóa hình học" (Syntax Designator):            │
│                 [expr] chỉ nhận biểu thức | [ident] chỉ nhận tên | [ty] chỉ nhận kiểu │
│                 [block] chỉ nhận khối `{}` | [literal] chỉ nhận hằng số nguyên bản    │
└───────────────────────────────────────────────────────────────────────────────────────┘
```

### 1. Người thợ lắp ráp lúc chạy (*Runtime*) vs Máy dập khuôn lúc biên dịch (*Compile-time*)

Một hàm thông thường (`fn`) giống như người thợ lắp ráp ngồi chờ sẵn trong xưởng khi tiệm đã mở cửa đón khách. Mỗi khi có cuộc gọi tới trong lúc chạy (*runtime*), CPU phải thiết lập khung ngăn xếp (hoặc thực hiện nội tuyến *inlining* ở tầng tối ưu hóa sau cùng), đặt các tham số vào thanh ghi theo đúng hợp đồng kiểu tĩnh và số lượng tham số bất di bất dịch. Quan trọng nhất, người thợ chỉ nhận được **giá trị nhị phân đã tính xong** nằm trên tay mình: nếu bạn truyền vào kết quả của phép tính `average_score + 1.25`, hàm hoàn toàn không có cách nào biết bạn đã viết tên biến `average_score` hay biểu thức `average_score + 1.25` trong tệp mã nguồn.

Ngược lại, một macro `macro_rules!` giống như chiếc máy dập khuôn công nghiệp vận hành hoàn toàn ở hậu trường **trước khi phần mềm ra lò (*compile-time*)**. Bạn nạp cho máy một bản vẽ khuôn gồm hai vế: vế trái là **mặt nạ tiếp nhận cú pháp** và vế phải là **bản mẫu sinh mã nguồn**. Lúc biên dịch, máy dập đọc các thẻ mã bạn viết tại vị trí gọi macro, kiểm tra xem chúng có khớp với ổ khóa của khuôn hay không, rồi dập thẳng ra đoạn mã Rust hợp lệ (có thể là một biểu thức, một chuỗi lệnh, hay thậm chí toàn bộ định nghĩa `struct` kèm các khối `impl` mới tinh). Khi tệp nhị phân thực thi chạy trên CPU thật, chiếc máy dập khuôn đã ngừng hoạt động từ lâu; toàn bộ mã do nó sinh ra hòa làm một với mã bạn tự gõ tay và được LLVM tối ưu hóa ngang bằng nhau.

### 2. Trò chơi điền từ có khóa hình học — Vì sao Rust không giống cắt dán văn bản?

Hãy liên tưởng đến trò chơi điền từ vào chỗ trống (*Mad Libs*), nhưng nâng cấp bằng hệ thống ổ khóa hình học thông minh. Nếu bộ tiền xử lý `#define` của ngôn ngữ C hoạt động như một người cắt báo bằng kéo rồi dán chữ một cách máy móc — bạn viết gì ở đầu vào thì nó dán nguyên văn chuỗi ký tự đó vào chỗ trống, mặc kệ dấu cộng bị nhân chen ngang — thì hệ thống khuôn của `macro_rules!` lại gán cho mỗi ô trống một **bộ chỉ định cú pháp (*syntax designator*)**.

Ô trống gắn nhãn `ident` chỉ chịu mở khóa cho một tên định danh sạch sẽ (như `ServicePort`), từ chối phũ phàng nếu bạn nhét `1 + 2` vào đó. Ô trống gắn nhãn `ty` chỉ chấp nhận một kiểu dữ liệu hợp lệ (như `u16` hoặc `Vec<String>`). Ô trống gắn nhãn `expr` gom trọn vẹn một biểu thức thành một cụm nguyên tử có đóng gói ranh giới rõ ràng trong cây cú pháp, khiến các toán tử xung quanh ở vế phải **không bao giờ có thể phá vỡ thứ tự ưu tiên** của biểu thức vừa truyền vào. Chính cơ chế khớp khóa theo đơn vị cấu trúc ngữ pháp này giúp siêu lập trình trong Rust vừa mềm dẻo để sáng tạo ngôn ngữ đặc thù miền (*DSL*), vừa chặt chẽ để giữ nguyên lời hứa an toàn tuyệt đối của ngôn ngữ.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Bản chất Siêu lập trình & Vị trí của Macro trong Đường ống Biên dịch `rustc`

Câu hỏi căn bản nhất khi bước vào siêu lập trình là: **Trình biên dịch `rustc` thực sự nhìn thấy mã nguồn dưới dạng gì tại thời điểm nó mở rộng một lời gọi `macro_rules!`?** Nếu tưởng rằng `rustc` thay thế ký tự trực tiếp trên tệp `.rs` như một kịch bản tìm-và-thay-thế văn bản, bạn sẽ hiểu sai toàn bộ quy tắc dấu ngoặc, lỗi tập theo sau (*follow-set*) và lý do macro không thể phá vỡ bộ kiểm tra mượn.

Hãy quan sát đường ống biên dịch sáu tầng của `rustc` cùng dấu vết dữ liệu đi qua RAM khi biên dịch và khi thực thi một macro như `audit_var!` hoặc `define_bounded_num!` trong `code/ch21/src/main.rs`:

```text
LUỒNG BIÊN DỊCH TRONG `rustc` & BẢN ĐỒ DỮ LIỆU KHI MỞ RỘNG `macro_rules!`

  Tệp nguồn `.rs` (Chuỗi UTF-8 thô trên đĩa)
        │
        ▼  [1. Bộ phân tích từ vựng — Lexer]
  Luồng thẻ bài (TokenStream / Token Trees)
        │  · Không còn là văn bản tự do! Mọi cặp `()`, `[]`, `{}` BẮT BUỘC phải cân bằng.
        │  · Chú thích bị bỏ; định danh, hằng số, dấu câu được tách thành từng Token.
        ▼  [2. Bộ phân tích cú pháp — Parser]
  Cây cú pháp trừu tượng ban đầu (Initial AST)
        │  · Nhận diện định nghĩa `macro_rules! tên { ... }` và các điểm gọi `tên!(...)`.
        ▼  [3. Bộ mở rộng Macro — Macro Expansion]  ◄═══ MACRO_RULES! HOẠT ĐỘNG TẠI ĐÂY!
        │  · Khớp Token Trees theo từng nhánh từ trên xuống dưới (không quay lui giữa các fragment).
        │  · Thay thế node gọi macro trong AST bằng AST con mới sinh ra (kèm nhãn SyntaxContext).
        │  · Chạy `stringify!`, `file!`, `line!`, `column!`, `module_path!` ngay tại chỗ gọi.
        ▼  [4. Phân giải tên & Kiểm tra kiểu — Name Resolution + HIR Type Checker]
  Biểu diễn bậc cao (HIR)
        │  · Kiểm tra MỌI mã do macro sinh ra có đủ định nghĩa biến, đúng kiểu, đúng Trait không!
        │  · Nếu macro sinh mã lỗi -> báo E0308 / E0425 / E0433 ngay tại điểm gọi!
        ▼  [5. Phân tích sở hữu & Vòng đời — MIR Borrow Checker]
  Biểu diễn trung gian (MIR Control-Flow Graph)
        │  · Nếu macro nhân bản `$x:expr` không `Copy` hai lần -> BẮT LỖI E0382 (Use after move)!
        ▼  [6. Sinh mã tối ưu LLVM -> Tệp nhị phân đích (x86-64 / ARM64 / WASM)]

DẤU VẾT BỘ NHỚ TỆP THỰC THI KHI CHẠY (RUNTIME FOOTPRINT):
┌────────────────────────────────────────┬──────────────────────────────────────────────────┐
│ Vùng RODATA (Chỉ đọc, tĩnh 0 cấp phát) │ Khung Stack của hàm gọi `audit_var!(x)`          │
├────────────────────────────────────────┼──────────────────────────────────────────────────┤
│ "code/ch21/src/main.rs" (file!)        │ `SourceLocation` = 40 byte (ptr+len × 2 + u32×2) │
│ "owned"                 (stringify!)   │ `ServicePort(8080)` = 2 byte (y hệt `u16`!)      │
│ "helpers::compute..."   (stringify!)   │ 0 byte con trỏ hàm macro; 0 GC; 0 overhead!      │
└────────────────────────────────────────┴──────────────────────────────────────────────────┘
```

Sơ đồ đường ống trên giải thích đồng thời bốn tính chất hệ thống cực kỳ quan trọng của `macro_rules!`:

1. **Từ vựng có cấu trúc ngay từ Giai đoạn 1 (*Balanced Token Trees*)**: Trước khi một macro kịp nhìn thấy đối số bạn truyền vào, bộ phân tích từ vựng đã biến văn bản thành các **Cây thẻ bài (*Token Trees*)**. Mỗi cặp ngoặc tròn `(...)`, ngoặc vuông `[...]` và ngoặc nhọn `{...}` bắt buộc phải đóng mở cân xứng, và mọi chuỗi ký tự hoặc hằng ký tự phải hợp lệ về mặt từ vựng. Hệ quả trực tiếp là bạn **không thể** viết một macro nhận một dấu ngoặc mở đơn lẻ chưa đóng như `open_brace!({)` kiểu mẹo C `#define BEGIN {` — `rustc` chặn ngay từ vòng phân tích từ vựng vì vi phạm cấu trúc cây thẻ bài.
2. **Đóng gói AST giúp miễn nhiễm với lỗi ưu tiên toán tử**: Khi bạn truyền `1 + 2` vào một bộ khớp biểu thức `expr` và đưa nó vào phép nhân với `2` ở vế phải macro, ngôn ngữ C ghép chuỗi `2 * 1 + 2` cho ra `4`. Ngược lại, trong Rust ở Giai đoạn 3, đối số `1 + 2` đã được bộ phân tích cú pháp gói thành một nút biểu thức AST khép kín tương đương `(1 + 2)`. Do đó phép nhân ở mã sinh luôn được hiểu là `2 * (1 + 2) = 6` bất chấp mọi toán tử bao quanh.
3. **Không tồn tại lối tắt vượt mặt hệ thống kiểu và Borrow Checker**: Vì Giai đoạn 3 diễn ra **trước** Giai đoạn 4 (Kiểm kiểu) và Giai đoạn 5 (Kiểm tra mượn), toàn bộ mã nguồn được macro bung ra phải đi qua đúng cùng một hàng rào thẩm định nghiêm ngặt như mã viết tay. Một macro khai báo **không bao giờ** có thể tự bịa ra một thao tác truy cập bộ nhớ ngoài vùng hay né tránh lỗi sử dụng sau khi di chuyển (`E0382`).
4. **Dữ liệu tĩnh nằm gọn trong `RODATA`, chi phí điều phối lúc chạy bằng không**: Khi dùng `file!()`, `module_path!()`, hoặc `stringify!(...)` lên tên biến, trình biên dịch nhét chuỗi hằng vào phân vùng chỉ đọc `RODATA` của tệp nhị phân. Ở lúc chạy, cấu trúc `SourceLocation` chỉ giữ hai con trỏ béo `&'static str` (`16` byte mỗi cái trỏ thẳng vào `RODATA`) cùng hai số nguyên `u32` (`line` và `column`) — tổng cộng đúng `40` byte trên ngăn xếp Stack và **không tốn bất kỳ lần cấp phát Heap nào**. Tương tự, các kiểu bọc `ServicePort(u16)` do `define_bounded_num!` sinh ra mang `#[repr(transparent)]`, biên dịch xuống thanh ghi CPU với kích thước `2` byte giống hệt `u16` trần ([Chương 20](./chuong_20.md)).

> **Mặt trái kỹ thuật cần cân nhắc (*Compile-Time & Code Bloat Trade-off*)**: Mọi câu lệnh bên trong thân macro sẽ được nhân bản nguyên vẹn tại **mỗi điểm gọi** trong AST. Nếu bạn nhồi một hàm nghiệp vụ dài 150 dòng vào trong `macro_rules!` và gọi nó tại 400 vị trí khác nhau trong dự án, trình biên dịch sẽ phải kiểm kiểu và tối ưu hóa LLVM cho `60.000` dòng mã thay vì một hàm duy nhất, làm tăng thời gian biên dịch và gây phình kích thước vùng mã lệnh nhị phân (*code bloat*), dễ làm tăng tỷ lệ trượt bộ nhớ đệm lệnh **L1 Instruction Cache** trên CPU ([Chương 01](./chuong_01.md)). Quy tắc vàng: chỉ sinh phần khung tối thiểu trong macro, rồi ủy quyền phần xử lý nặng về hàm `fn` hoặc phương thức chuẩn.

---

### 2. Hàm (`fn`) vs Macro Khai báo (`macro_rules!`) vs Macro Thủ tục

Một lỗi phổ biến của người mới làm quen với siêu lập trình là thấy `macro_rules!` thú vị rồi tìm cách biến mọi tiện ích thành macro — thậm chí thay thế cả những hàm tính toán đơn giản. Để quyết định đúng công cụ kiến trúc, bạn phải nắm chắc ranh giới năng lực giữa **Hàm (`fn` / Generic)**, **Macro khai báo (`macro_rules!`)**, và **Macro thủ tục (*Procedural Macros*)**:

| Tiêu chí kỹ thuật | Hàm (`fn` & Generics) | Macro khai báo (`macro_rules!`) | Macro thủ tục (`#[derive]`, `#[attr]`, `proc!`) |
|---|---|---|---|
| **Thời điểm & Tầng xử lý** | Kiểm kiểu trước, gọi lúc chạy (hoặc LLVM inline) | Mở rộng lúc biên dịch bằng khớp mẫu Token Tree | Biên dịch thành thư viện động chạy trong `rustc` lúc biên dịch |
| **Số lượng & Kiểu tham số** | Số tham số cố định (*fixed arity*); các phần tử slice phải đồng nhất một kiểu | Số lượng tùy ý (*variadic*); nhận được đối số **khác kiểu nhau** ở mỗi vị trí | Tùy ý hoàn toàn; phân tích tự do mọi cấu trúc Rust qua crate `syn`/`quote` |
| **Truy cập văn bản nguồn gốc** | **Không thể!** Chỉ nhận giá trị đã đánh giá | Có thể chụp nguyên văn token thành `&'static str` qua `stringify!`, `file!`, `line!` | Có thể đọc tên trường `struct`, tên biến thể `enum`, thuộc tính tùy biến |
| **Sinh định nghĩa mới (`struct`, `impl`)** | **Không thể!** Chỉ trả về giá trị | Có thể sinh `struct`, `enum`, `fn`, `impl`, thậm chí lồng macro khác | Mạnh nhất: tự động soi cấu trúc `struct` có sẵn để sinh `impl Trait` (`#[derive(Debug)]`) |
| **Chi phí thiết lập & Tốc độ biên dịch** | Thấp nhất; IDE gợi ý và tái cấu trúc chính xác 100% | Zero phụ thuộc ngoài (`pure std`); tốc độ biên dịch nhanh | Đòi hỏi tạo crate `proc-macro = true` riêng; tăng thời gian biên dịch |

#### Bốn năng lực mà Hàm (`fn`) vĩnh viễn bất lực, buộc phải dùng Macro

1. **Số lượng tham số biến thiên và khác kiểu (*Variadic & Heterogeneous Arguments*)**: Một hàm Rust bình thường có số lượng tham số cố định (*arity*). Bạn có thể đóng gói đối số vào lát cắt `&[T]`, nhưng mọi phần tử trong `&[T]` bắt buộc phải quy về **cùng một kiểu `T`**. Macro `println!("cổng={}, tên={}", 8080, "gateway")` hay `format!` vừa nhận số lượng tham số tùy ý từ `0` tới hàng chục, vừa ghép chung `u16` với `&str` mà không cần đóng hộp `Box<dyn Display>` trên Heap.
2. **Đọc chính văn bản mã nguồn tại điểm gọi (*Source-Level Introspection*)**: Trong hàm `fn debug_log<T: Debug>(val: T)`, tham số `val` chỉ là dữ liệu thuần túy; hàm không hề biết biểu thức bên phía người gọi là `x`, `count + 1`, hay ở dòng số mấy của tệp nào. Ngược lại, `audit_var!` kết hợp `stringify!` với `file!()`, `line!()`, `column!()` để ghi lại chính xác tên biểu thức `"tick() + 1"` cùng tọa độ `code/ch21/src/main.rs` ngay lúc biên dịch.
3. **Sinh mới hàng loạt định nghĩa (`struct`, `enum`, `impl`, `fn`)**: Hàm thông thường chỉ tính toán trên các kiểu dữ liệu đã tồn tại. Trong `code/ch21/src/main.rs`, chỉ bằng vài dòng khai báo, `define_bounded_num!` sinh mới hoàn chỉnh ba kiểu bọc `ServicePort`, `WorkerCount`, `RetryBudget` kèm `Display`, `TryFrom` và hằng số `MIN`/`MAX`; còn `define_status_codes!` sinh trọn vẹn `enum ServiceStatus` cùng bốn phương thức `const fn` tra cứu hai chiều mà không cần gõ lặp lại một nhánh `match` nào.
4. **Sáng tạo cú pháp đặc thù miền (*Embedded DSL*)**: Khi muốn viết bảng cấu hình kiểu từ điển `hash_map! { "port" => "8080", "tls" => "enabled", }` hoặc câu lệnh định tuyến `route_match!(code => { 200 | 201 => "ok", 400..=499 => "err", _ => "other" })`, hàm `fn` không cho phép bạn tự đặt dấu phân cách `=>` hay truyền mẫu khớp `pat` làm đối số.

Dẫu vậy, ranh giới giữa `macro_rules!` và **Macro thủ tục** cũng rất rõ ràng: `macro_rules!` là cỗ máy khớp mẫu từ ngoài vào trong — nó **không thể mở ruột một `struct` đã khai báo sẵn** để đếm xem `struct` đó có những trường nào nhằm tự động sinh mã hóa JSON! Muốn làm phép màu đó (như `#[derive(Debug)]` hay `#[derive(Serialize)]`), bạn cần tới Macro thủ tục phân tích `TokenStream` ở [Chương 23](./chuong_23.md) và [Chương 24](./chuong_24.md).

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Hãy phân loại bốn yêu cầu kỹ thuật dưới đây vào đúng công cụ phù hợp nhất (`fn`/Generic, `macro_rules!`, hoặc Macro thủ tục), đồng thời trả lời câu hỏi ở ý cuối:

1. Viết một tiện ích `clamp_range(val, min, max)` nhận số nguyên bất kỳ (`u16`, `usize`, `i64`) và kẹp giá trị nằm trong đoạn đóng cho trước.
2. Viết một tiện ích `check_all_ok!(res1, res2, res3, ...)` nhận số lượng tham số tùy ý thuộc nhiều kiểu `Result<T1, E>`, `Result<T2, E>` khác nhau và kiểm tra toàn bộ.
3. Tự động sinh cài đặt `impl ToJson for User` khi gắn `#[derive(ToJson)]` lên một `struct User { id: u64, name: String }` đã viết trước.
4. Giả sử một `macro_rules!` viết sai khiến đoạn mã mở rộng cố tình dùng một biến `String` hai lần sau khi đã *move* nó. Giai đoạn nào của `rustc` sẽ phát hiện và từ chối chương trình?

- **Phân tích**:
  1. **Chọn `fn` + Generic (`T: Ord`)** — hoặc dùng luôn `val.clamp(min, max)` có sẵn trong thư viện chuẩn `Ord::clamp`. Toàn bộ đầu vào đều cùng một kiểu `T`, cố định 3 tham số và chỉ thao tác trên giá trị lúc chạy; viết macro ở đây là lạm dụng gây phình mã không cần thiết.
  2. **Chọn `macro_rules!`** — vì mỗi `Result<Ti, E>` có thể mang kiểu thành công `Ti` khác nhau và số lượng đối số không cố định, một hàm Rust nhận slice `&[Result<T, E>]` không thể chứa hai kiểu `Result<u16, E>` và `Result<String, E>` cùng lúc.
  3. **Chọn Macro thủ tục (`#[derive(ToJson)]`)** — vì `macro_rules!` chỉ nhìn thấy những thẻ bài nằm *bên trong* lời gọi của chính nó; chỉ có macro thủ tục gắn lên định nghĩa `struct User` mới đọc được danh sách tên trường `id`, `name` để tự sinh từng khóa JSON. (Cách dùng `macro_rules!` vẫn làm được nếu bạn *bọc toàn bộ định nghĩa `struct`* bên trong macro như `define_config_spec!` trong `ch21`!)
  4. **Giai đoạn 5 (MIR Borrow Checker)** — Macro mở rộng ở Giai đoạn 3 chỉ ghép các Token Trees thành AST mới, hoàn toàn không kiểm tra quyền sở hữu. Sau khi AST đi qua phân giải tên và kiểm kiểu ở Giai đoạn 4, tầng MIR ở Giai đoạn 5 mới phát hiện biến đã bị *move* và chặn đứng bằng lỗi **`E0382: use of moved value`**.
</details>

---

### 3. Giải phẫu Cú pháp `macro_rules!`, Mười Bộ chỉ định Cú pháp & Quy tắc Tập Theo sau (*Follow-Set*)

Một định nghĩa `macro_rules!` có cấu trúc tương tự biểu thức `match` ở tầng cú pháp: gồm một danh sách các **nhánh quy tắc (*rules / arms*)**, mỗi nhánh có vế trái là **khuôn mẫu khớp (*matcher*)** và vế phải là **bộ phiên mã (*transcriber*)** ngăn cách nhau bởi mũi tên `=>` và kết thúc bằng dấu `;`.

```rust
macro_rules! my_tool {
    // Dấu ngoặc bọc ngoài matcher và transcriber có thể là `()`, `[]`, hoặc `{}`
    ( /* khuôn mẫu 1: matcher */ ) => {
        /* mã nguồn được sinh ra: transcriber */
    };
    ( /* khuôn mẫu 2: matcher */ ) => {
        /* mã nguồn thay thế */
    };
}
```

Khi gọi macro ở mã nguồn, người dùng có thể dùng bất kỳ cặp ngoặc cân xứng nào (`my_tool!(...)`, `my_tool![...]`, hoặc `my_tool!{...}`). Quy ước cộng đồng Rust thường dùng `(...)` cho biểu thức giống lời gọi hàm (`println!`, `inspect_var!`), `[...]` cho khởi tạo danh sách (`vec!`, `matrix!`), và `{...}` cho các khối DSL hoặc định nghĩa cấu trúc nhiều dòng (`hash_map!`, `define_status_codes!`). Riêng khi bên trong vế phải macro cần chứa nhiều câu lệnh `let` rồi mới trả về một giá trị, bạn **phải viết hai lớp ngoặc nhọn `{{ ... }}`**: cặp ngoặc `{}` ngoài cùng là khung bao *transcriber* của `macro_rules!`, còn cặp ngoặc `{}` bên trong chính là **khối biểu thức Rust (*block expression*)** được sinh ra trong mã đích.

#### Bảng tra cứu Mười Bộ chỉ định Cú pháp (*Syntax Designators*) cốt lõi trong Rust 2024

Mỗi vị trí trống trong khuôn mẫu được đặt tên dưới dạng biến mẫu (*metavariable*) bắt đầu bằng ký hiệu đô la \$ theo sau là tên định danh, dấu hai chấm `:` và tên bộ chỉ định cú pháp (*designator*):

| Bộ chỉ định | Tên tiếng Anh | Thành phần cú pháp Rust được chấp nhận | Ví dụ thực tế trong `ch21` |
|---|---|---|---|
| **`expr`** | Expression | Mọi biểu thức hợp lệ cho ra một giá trị | `1 + 2`, `service_name.len()`, `helpers::sum_series(10_000)` |
| **`ident`** | Identifier | Tên định danh đơn lẻ (tên biến, hàm, struct, từ khóa thô `r#...`) | `service_name`, `ServicePort`, `GatewaySpec` |
| **`ty`** | Type | Bất kỳ kiểu dữ liệu hợp lệ nào trong Rust | `u16`, `usize`, `&'static str`, `Vec<u8>` |
| **`stmt`** | Statement | Một câu lệnh đơn lẻ (như `let x = 1` hoặc biểu thức) | `let step1 = acc * 2`, `acc = step2` |
| **`path`** | Path | Đường dẫn định danh mô-đun hoặc kiểu (không kèm đối số gọi) | `std::cmp::max`, `helpers::compute_backoff_ms`, `String::new` |
| **`block`** | Block | Một khối mã được đóng kín bởi cặp ngoặc nhọn `{ ... }` | `{ let mut buf = String::new(); buf }` |
| **`literal`** | Literal | Hằng số nguyên bản (số, chuỗi, ký tự, byte, boolean) | `1024`, `65535`, `200`, `"Created"` |
| **`pat`** | Pattern | Một mẫu so khớp hợp lệ trong nhánh `match` hoặc `let` | `200 \| 201`, `400..=499`, `_` |
| **`vis`** | Visibility | Chỉ thị tầm vực truy cập (có thể **rỗng** cho mặc định riêng tư!) | `pub`, `pub(crate)`, `pub(super)`, hoặc không viết gì |
| **`tt`** | Token Tree | Đúng một thẻ bài đơn lẻ HOẶC một nhóm ngoặc `(...)` `[...]` `{...}` cân xứng | `+`, `=>`, `(a, b)`, `{ x + 1 }` |

*(Ngoài 10 bộ chỉ định thường dùng nhất trên, Rust còn có **`meta`** cho nội dung bên trong thuộc tính `#[...]` và **`lifetime`** cho tham số vòng đời `'a` — thường gặp hơn khi viết macro phân tích thuộc tính nâng cao. Đồng thời, trong Rust 2024, bộ chỉ định `expr` đã được cập nhật quy tắc phân tích để chấp nhận cả khối `const { ... }` mới của phiên bản 2024; khi cần giữ hành vi khớp cũ của edition 2021 thì ngôn ngữ có riêng `expr_2021`.)*

#### Cơ chế Chống Nhập nhằng (*Follow-Set Restrictions*) & Quy tắc Thứ tự Nhánh

Một câu hỏi khiến hầu hết người mới viết `macro_rules!` vấp ngã là: *"Tại sao bộ khớp này lại báo lỗi `not allowed after expr fragments` hoặc `not allowed after path fragments` ngay tại dòng định nghĩa macro, dù tôi còn chưa gọi nó lần nào?"*

Câu trả lời nằm ở **thiết kế ngữ pháp tất định nhìn trước một thẻ (*LL(1) single-token lookahead*)** của `rustc`. Trình biên dịch Rust từ chối cho phép ghép hai thành phần dễ gây nhập nhằng ngữ pháp nối tiếp nhau, nhằm đảm bảo hai bảo chứng sống còn:
1. Macro không bao giờ rơi vào tình trạng phân tích quay lui bùng nổ lũy thừa.
2. Khi Rust bổ sung cú pháp ngôn ngữ mới trong các phiên bản tương lai (ví dụ thêm toán tử mới hay biểu thức `const` trong Rust 2024), mã nguồn macro cũ của bạn sẽ không bị đổi nghĩa âm thầm.

Hãy theo dõi sơ đồ quyết định tập theo sau (*Follow-Set*) mà `rustc` áp dụng ngay khi đọc khuôn mẫu vế trái của `macro_rules!`:

```text
QUY TẮC TẬP THEO SAU (FOLLOW-SET) & THỨ TỰ KHỚP NHÁNH TRONG `macro_rules!`

  [1] Nhập nhằng sau `$e:expr` hoặc `$s:stmt`:
      ❌  ( $e:expr $i:ident )       -> LỖI ngay khi biên dịch định nghĩa macro!
          Lý do: Nếu cho phép bất kỳ chữ nào sau `expr`, khi Rust thêm toán tử hậu tố
          mới, bộ phân tích không biết nên nuốt chữ đó vào `$e` hay tách ra cho `$i`!
      ✅  Tập theo sau DUY NHẤT hợp lệ: `=>`   `,`   `;`   (hoặc đóng ngoặc `)` `]` `}`)

  [2] Nhập nhằng sau `$func:path`:
      ❌  ( $func:path ( $($arg:expr),* ) )  -> LỖI: `(` not allowed after `path`!
          Lý do: Một đường dẫn trong Rust có thể kéo dài thành kiểu hàm `Fn(i32)`!
      ✅  Đổi sang dấu phân cách hợp lệ (`=>` hoặc `,`):
          ( $func:path => $( $arg:expr ),* )  -> Hợp lệ 100% (`call_traced!` trong ch21!)

  [3] Lưu ý riêng cho `$l:literal` và `$v:vis` và `$p:pat`:
      · Sau `literal`: hợp lệ khi đặt `=>`, `,`, `;` hoặc dấu đóng ngoặc `]`, `)`, `}`.
        Vì vậy trong `define_bounded_num!`, ta viết `in [$min:literal, $max:literal]`
        (dùng `,` và `]`) thay vì đặt trực tiếp `..=` liền sau `$min:literal`.
      · `vis` có thể khớp RỖNG (khi struct ở chế độ private)! Tránh viết `$v:vis` ngay
        trước token dễ trùng với `pub`/`crate` nếu thiếu từ khóa neo như `struct`/`enum`.
      · `pat` (từ Edition 2021/2024) khớp cả mẫu `A | B` và khoảng `200..=299`; tập theo
        sau hợp lệ gồm `=>`, `,`, `=`, `|`, `if`, `:`, `in`.

  [4] Thứ tự nhánh ("First-Match & No Backtracking"):
      Khi gọi `inspect_var!(service_name)`:
        Nhánh 1: ( $var:ident )         ──► KHỚP NGAY (chỉ có 1 định danh!)
        Nhánh 2: ( $label:expr, $e:expr )
      ⚠ Nếu đảo Nhánh 2 lên trước khi có nhánh `( $e:expr )`:
        Một biến `service_name` CŨNG LÀ một biểu thức `expr` hợp lệ -> Nhánh `expr`
        sẽ nuốt chửng mọi lời gọi, khiến nhánh `ident` không bao giờ chạy tới!
```

Sơ đồ trên đồng thời giải thích một chi tiết tinh tế thứ hai chúng ta đã trực tiếp quan sát khi xây dựng macro `trace_stmts!` trong `code/ch21/src/main.rs`: sự tương tác giữa bộ khớp **`stmt`** và dấu chấm phẩy `;`. Khi bạn viết khuôn mẫu nhận danh sách câu lệnh cách nhau bởi `;` (kèm tùy chọn dấu `;` ở cuối), bộ phân tích macro gán toàn bộ câu lệnh như `let step1 = acc * 2` vào biến mẫu khớp `stmt`. Điều kỳ diệu (nhưng dễ gây bẫy) là khi `rustc` mở rộng lại một nút AST loại `stmt` ra mã đích, bản thân một câu lệnh `let` đã **mang sẵn dấu `;` kết thúc ở bên trong AST của chính nó**. Nếu bạn lại gõ thêm một dấu `;` nữa ở vế phải ngay sau biến mẫu câu lệnh đó, kết quả mở rộng sẽ sinh ra hai dấu chấm phẩy liền nhau (`let step1 = acc * 2;;`), kích hoạt cảnh báo `redundant_semicolons` của trình biên dịch! Ngược lại, nếu bạn bỏ `;` ngăn cách trong vế trái để viết lặp liên tiếp các `stmt`, thì dấu `;` kết thúc lệnh `let` ở dòng gọi lại bị bộ phân tích nuốt thành một **câu lệnh rỗng** thứ hai, làm tăng gấp đôi số lần lặp! Chính vì vậy, thiết kế chuẩn trong `trace_stmts!` là giữ `;` làm ký tự phân cách ở **vế trái** và xuất thẳng nút `stmt` mà **không viết thừa `;`** ở **vế phải**.

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Quan sát định nghĩa macro dưới đây dùng để ghi nhãn nhanh biến hoặc biểu thức, và chỉ ra **hai lỗi thiết kế** nghiêm trọng (một lỗi ngăn biên dịch ngay tại định nghĩa, một lỗi khiến nhánh `ident` bị vô hiệu hóa hoàn toàn):

```rust,ignore
macro_rules! quick_tag {
    ( $e:expr ) => {
        println!("Biểu thức: {}", stringify!($e));
    };
    ( $name:ident ) => {
        println!("Định danh thuần túy: {}", stringify!($name));
    };
    ( $fn_path:path ( $arg:expr ) ) => {
        println!("Kết quả hàm: {:?}", $fn_path($arg));
    };
}
```

- **Phân tích**:
  1. **Lỗi thứ tự nhánh (Nhánh `expr` nuốt nhánh `ident`)**: Ở lời gọi `quick_tag!(my_port)`, định danh `my_port` thỏa mãn cả hai khuôn mẫu `expr` (một biến là một biểu thức hợp lệ) lẫn `ident`. Vì `macro_rules!` thử tuần tự từ trên xuống dưới và chọn nhánh khớp đầu tiên, nhánh đầu tiên bắt biểu thức luôn thắng, làm nhánh nhận `ident` phía dưới trở thành **nhánh chết** không bao giờ được thực thi. Cách sửa: luôn đưa nhánh hẹp và đặc thù hơn (nhánh `ident`) lên **trước** nhánh tổng quát (`expr`).
  2. **Lỗi vi phạm tập theo sau của `path` ở nhánh thứ ba**: Dấu ngoặc mở `(` không nằm trong tập token được phép đứng ngay sau bộ chỉ định `path` (vì đường dẫn Rust có thể mở rộng thành cú pháp trait hàm `Fn(...)`). Trình biên dịch `rustc` sẽ từ chối ngay tại dòng định nghĩa với thông báo ``not allowed after `path` fragments``. Cách sửa: đổi ký tự ngăn cách giữa đường dẫn hàm và đối số sang dấu `=>` hoặc `,` giữa bộ khớp `path` và bộ khớp `expr`, tương tự thiết kế của `call_traced!` trong `ch21`.
</details>

---

### 4. Ba Cạm bẫy Kinh điển & Phòng thủ Chuẩn Rust: Tính vệ sinh, Đánh giá Một lần & Khối Biểu thức `{{ ... }}`

Khi đã nắm vững cú pháp so khớp, bước chuyển từ người viết macro tập sự sang kỹ sư Rust thực chiến nằm ở khả năng làm chủ ba bất biến an toàn: **Tính vệ sinh biến (*Hygiene*)**, **Đánh giá một lần duy nhất (*Single Evaluation*)**, và **Đóng gói khối biểu thức + đường dẫn tuyệt đối**.

#### Cạm bẫy 1: Tính vệ sinh cơ bản (*Lexical Macro Hygiene*) vs C `#define`

Mọi người học từ C sang Rust đều thắc mắc: *"Nếu trong `hash_map!` tôi khai báo `let mut map = ...;` và `let cap = ...;`, rồi ở ngoài hàm `main` người dùng cũng có sẵn một biến tên là `cap` hoặc `map`, liệu macro có làm hỏng biến của người dùng không?"*

Câu trả lời là **không** — nhờ cơ chế **Tính vệ sinh hỗn hợp (*Mixed-Site Lexical Hygiene*)** mà `rustc` áp dụng tự động cho các biến cục bộ trong `macro_rules!`:

```text
DẤU VẾT TÍNH VỆ SINH (HYGIENE) & QUYỀN SỞ HỮU / ĐÁNH GIÁ KHI MỞ RỘNG MACRO

[A] TÍNH VỆ SINH BIẾN CỤC BỘ (Kiểm chứng trong `test_19` của `code/ch21/src/main.rs`):

    Mã người gọi (`main` / `test_19`):        Bên trong macro `hash_map!`:
    let cap#CallSite = 999usize;             let cap#MacroSite = [...].len();
    let map#CallSite = "ngoài macro";        let mut map#MacroSite = HashMap::with_capacity(cap#MacroSite);
         │                                        │
         ▼  Gắn nhãn SyntaxContext khác nhau!     ▼
    Hai thực thể HOÀN TOÀN ĐỘC LẬP! Biến `cap#CallSite` giữ nguyên `999`, `map#CallSite` giữ nguyên `"ngoài macro"`.
    Ngược lại, nếu macro tự ý đọc `local_secret` không truyền qua tham số:
    `local_secret#MacroSite` != `local_secret#CallSite` ──► `rustc` BẮT LỖI E0425 ngay lập tức!

[B] DẤU VẾT ĐÁNH GIÁ & QUYỀN SỞ HỮU (AQUASCOPE R/W/O TRACE):

  ❌ Cách viết NGÂY THƠ lặp lại `$s:expr` hai lần:
     macro_rules! bad_dup { ($s:expr) => {{ let a = $s; let b = $s; (a, b) }}; }
     Lệnh gọi: `let text = String::from("rust"); bad_dup!(text);`
     Khai triển thực:
       let a = text;  ──► `text` [ R - O ] bị MOVE sang `a`! Quyền của `text`: [ - - - ]
       let b = text;  ──► LỖI E0382: `text` đã mất quyền sở hữu!
     Và nếu gọi `bad_dup!(counter())`: `counter()` bị GỌI HAI LẦN âm thầm!

  ✅ Cách viết CHUẨN MỰC trong `audit_var!` (`code/ch21/src/main.rs`):
     macro_rules! audit_var { ($label:expr, $e:expr) => {{ let value_ref = &($e); ... }}; }
     Lệnh gọi: `let owned = String::from("giá trị"); let a = audit_var!("x", owned);`
       `owned` [ R - O ] ──► chỉ cho `value_ref` MƯỢN ĐỌC [ R - - ] một lần duy nhất!
       Sau `audit_var!`, `owned` VẪN CÒN NGUYÊN QUYỀN SỞ HỮU [ R - O ] để dùng tiếp!
```

Tuy nhiên, bạn cần nhớ một giới hạn quan trọng của tính vệ sinh trong `macro_rules!`: **Tính vệ sinh chỉ tự động cách ly tên biến cục bộ và nhãn vòng lặp (`'label`), nhưng KHÔNG tự động bảo vệ tên hàm, tên `struct`, tên `enum` do macro sinh ra và tên các đường dẫn kiểu chưa nhập khẩu (`HashMap`)**. Nếu người gọi chưa viết `use std::collections::HashMap;` mà thân macro viết ngắn gọn `HashMap::new()`, lời gọi macro sẽ hỏng ngay với lỗi **`E0433`**. Do đó, trong mọi macro thư viện, hãy luôn viết **đường dẫn tuyệt đối bắt đầu từ gốc `::std::...`** (như `::std::collections::HashMap::with_capacity`, `::std::string::String::from`, `::std::fmt::Display`) để macro hoạt động độc lập tại mọi mô-đun gọi nó. Những trường hợp sâu hơn của tính vệ sinh như phá vỡ vệ sinh có chủ đích, tiền tố gốc crate khi xuất bản macro ra bên ngoài sẽ được đào sâu trong [Chương 22](./chuong_22.md).

#### Cạm bẫy 2: Lỗi đánh giá kép (*Double Evaluation*) & Mẹo đếm bằng `stringify!` không chạm tới giá trị

Quan sát lại ví dụ kinh điển ở phần mở đầu chương: nếu bạn viết một macro `max_of!` theo kiểu dịch thẳng công thức C sang Rust — kiểm tra `if a > b { a } else { b }` bằng cách thay thẳng hai biến mẫu `expr` vào ba vị trí trong thân — thì biểu thức nào lớn hơn sẽ bị **chạy hai lần**. Với `max_of!(15, 27)` thì kết quả vẫn đúng, nhưng với `max_of!(pop_next_job(), 0)` thì hàng đợi bị rút hai phần tử liên tiếp, còn với biến sở hữu `String` thì trình biên dịch báo lỗi di chuyển hai lần (`E0382`).

Luôn tuân thủ nguyên tắc: **Mỗi biểu thức đầu vào chỉ được phép xuất hiện tại đúng một vị trí thực thi lúc chạy (trừ khi nhánh rẽ loại trừ nhau hoặc mục đích là lặp lại có chủ ý như vòng lặp kiểm thử)**. Để dùng giá trị đó nhiều lần bên trong thân macro, hãy gán nó vào một biến cục bộ một lần ở đầu khối (`let a = ...; let b = ...;`), hoặc lấy tham chiếu bất biến `&(...)` gán vào `value_ref` như trong `audit_var!` của `code/ch21/src/main.rs` khi chỉ cần đọc qua `Debug` mà không muốn tước mất quyền sở hữu `String`/`Vec` từ người gọi.

Thú vị hơn nữa, hãy nhìn vào kỹ thuật cấp phát trước đúng dung lượng trong `hash_map!` của `code/ch21/src/main.rs`: muốn gọi `HashMap::with_capacity(n)` để tránh cấp phát lại nhiều lần trên Heap khi chèn nhiều cặp khóa-giá trị, ta cần biết chính xác số lượng cặp được truyền vào ngay lúc biên dịch. Nếu ta lặp qua biến biểu thức khóa hai lần bằng cách nhét biểu thức đó vào trong một mảng hay closure giả rồi lại `map.insert`, hệ thống sở hữu có thể báo lỗi di chuyển biến hai lần nếu biểu thức khóa thuộc kiểu không `Copy` như `String::from("port")`. Giải pháp tinh tế nằm ở việc chuyển thẻ bài của khóa qua `stringify!(...)` bên trong mảng đơn vị `()` (0 byte, ZST) rồi lấy `.len()`: macro nội tại `stringify!` biến thẻ bài của khóa thành chuỗi tĩnh ngay ở Giai đoạn 3 (khi mở rộng macro) **mà không tạo ra bất kỳ tham chiếu hay thao tác di chuyển nào tới giá trị lúc chạy**, giúp mảng hằng chỉ tốn `0` byte bộ nhớ ngăn xếp nhưng cho phép tính `.len()` thành hằng số biên dịch! Nhờ vậy, biểu thức khóa thực sự chỉ bị đánh giá và di chuyển **đúng một lần duy nhất** bên trong dòng `map.insert`.

#### Cạm bẫy 3: Dấu `;` chết người bên trong `{{ ... }}` và Dấu phẩy cuối tùy chọn

Khi viết một macro trả về biểu thức (như `hash_map!`, `measure_time!`, `audit_var!`), hầu hết mọi lỗi `E0308: expected T, found ()` của người mới học đều đến từ hai lý do:
- Quên cặp ngoặc lồng thứ hai `{ ... }` (khi macro sinh nhiều hơn một câu lệnh `let` thì macro bắt buộc phải bọc thành một khối biểu thức `{{ let ...; result }}` để đứng vừa ở vế phải của `let x = my_macro!(...);`).
- Vô tình đặt dấu chấm phẩy `;` sau biểu thức trả về cuối cùng bên trong `{{ ... }}`: ở [Chương 05](./chuong_05.md) chúng ta đã biết, dấu `;` biến một biểu thức trả về giá trị thành một câu lệnh trả về kiểu đơn vị `()` (*unit type*).
- Quên hỗ trợ dấu phẩy cuối (*trailing comma*): người lập trình Rust quen định dạng mã nhiều dòng có dấu phẩy ở phần tử cuối để giảm nhiễu lịch sử Git (`git diff`). Chỉ cần đặt cụm tùy chọn dấu phẩy cuối (ký hiệu đô la kết hợp `(,)?`) ngay sau mẫu lặp ở vế trái, macro lập tức chấp nhận trơn tru cả hai kiểu viết có và không có dấu phẩy cuối dòng.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Xem xét đoạn macro `count_and_insert!` dùng để khởi tạo `Vec` có cấp phát trước bộ nhớ dưới đây và dự đoán chuyện gì xảy ra khi chạy lời gọi kèm giá trị `String`:

```rust,ignore
macro_rules! prealloc_vec {
    ( $( $item:expr ),* $(,)? ) => {{
        let cap = [ $( { let _ = || { let _ = $item; }; () } ),* ].len();
        let mut v = ::std::vec::Vec::with_capacity(cap);
        $( v.push($item); )*
        v
    }};
}

fn demo() {
    let s1 = String::from("alpha");
    let v = prealloc_vec!(s1, String::from("beta"));
    assert_eq!(v.len(), 2);
}
```

- **Phân tích**:
  1. **Điều gì xảy ra?** Đoạn mã trên **KHÔNG BIÊN DỊCH ĐƯỢC** (`E0382: use of moved value: 's1'`)! Mặc dù closure không tên bên trong khối đếm không bao giờ được gọi lúc chạy, trình kiểm tra mượn (Borrow Checker ở Giai đoạn 5) vẫn phân tích thân closure và kết luận closure đó đã **bắt giữ quyền sở hữu (`FnOnce` move)** đối với biến `s1` (`String`, không phải `Copy`). Do đó đến dòng `v.push(s1)` ngay phía dưới, `s1` bị từ chối vì đã di chuyển vào closure giả ở trên! (Kỹ thuật closure chỉ an toàn cho macro chỉ đếm mà *không* sử dụng lại biến mẫu phần tử ở dưới, hoặc nếu muốn dùng lại thì phải mượn tham chiếu, nhưng mượn tham chiếu vẫn có rủi ro kích hoạt đánh giá hai lần nếu phần tử là một biểu thức gọi hàm có tác dụng phụ!)
  2. **Cách sửa triệt để**: Thay thân closure giả bằng lệnh gọi `stringify!(...)` lên biến mẫu phần tử. Vì `stringify!` hoạt động hoàn toàn ở tầng Token Tree lúc mở rộng macro (Giai đoạn 3), biểu thức phần tử không bao giờ đi vào pha kiểm tra mượn hay pha chạy lần thứ nhất ở dòng tính `cap`, mà chỉ được đánh giá và di chuyển **đúng một lần duy nhất** tại `v.push(...)`.
</details>

---

### 5. Các Macro Tích hợp Sẵn (*Compiler Intrinsics*) & Soi Mã Mở rộng với `cargo expand`

Ngoài các macro do người dùng tự viết, thư viện chuẩn Rust đi kèm một nhóm macro tích hợp thẳng vào bên trong nhân trình biên dịch `rustc` (được đánh dấu đặc biệt trong `core`/`std`) mà không thể tự viết lại bằng `macro_rules!` thuần túy vì chúng truy xuất trực tiếp siêu dữ liệu của tệp nguồn đang biên dịch:

- **`stringify!(...)`**: Biến toàn bộ chuỗi thẻ bài truyền vào thành một hằng chuỗi `&'static str` nằm trong `RODATA` mà **không tính toán giá trị** của biểu thức. Lưu ý đặc biệt: nếu truyền `stringify!(1 + 2)`, chuỗi nhận được là `"1 + 2"`, còn nếu đặt `stringify!` bên trong thân một macro bao lấy biến mẫu `var:ident`, thứ tự mở rộng ngoài-vào-trong khiến `audit_var!(service_name)` chụp đúng chuỗi `"service_name"`.
- **`concat!(...)`**: Nối các hằng số nguyên bản (`literal` như `"v"`, `1`, `true`) thành một hằng chuỗi `&'static str` duy nhất lúc biên dịch (không hỗ trợ biến runtime).
- **`file!()`, `line!()`, `column!()`, `module_path!()`**: Chụp chính xác đường dẫn tệp, số dòng, số cột (1-based) và đường dẫn mô-đun **tại vị trí gọi macro ở ngoài cùng**, không phải vị trí định nghĩa macro! Đó là lý do macro `here!()` trong `code/ch21/src/main.rs` khi gọi ở hai dòng liên tiếp trong `test_24` luôn ghi nhận được hai chỉ số `second.line > first.line` chính xác đến từng dòng.
- **`cfg!(...)` & `env!(...)` & `include_str!(...)`**: Cho phép kiểm tra điều kiện hệ điều hành/kiến trúc (`cfg!(unix)` hoặc `cfg!(target_arch = "wasm32")`) trả về `bool` lúc biên dịch, đọc biến môi trường lúc biên dịch (`env!("CARGO_PKG_VERSION")`), hoặc nhúng trọn nội dung tệp văn bản vào vùng `RODATA` của tệp thực thi (`include_str!`).

#### "Kính lúp soi AST": `cargo expand`

Khi một macro lồng nhiều lớp hoặc sinh `struct` gặp lỗi biên dịch khó hiểu, bạn rất cần nhìn tận mắt đoạn mã Rust thực sự mà `rustc` nhìn thấy sau khi Giai đoạn 3 (Macro Expansion) kết thúc. Công cụ tiêu chuẩn công nghiệp cho việc này là **`cargo expand`** (cài đặt một lần bằng `cargo install cargo-expand`; dưới lớp vỏ nó gọi `rustc -Z unpretty=expanded` trên phiên bản nightly).

Ví dụ, khi chạy `cargo expand` trên lời gọi `define_bounded_num! { pub struct ServicePort(u16) in [1024, 65535] }` trong `ch21`, bạn sẽ thấy toàn bộ những gì `rustc` thực sự gửi sang Giai đoạn 4:

```text
KẾT QUẢ KHAI TRIỂN TƯƠNG ĐƯƠNG KHI SOI BẰNG `cargo expand`:

  define_bounded_num! { pub struct ServicePort(u16) in [1024, 65535] }
        │
        ▼ (Mở rộng tại Giai đoạn 3 của `rustc`)
  #[repr(transparent)]
  #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
  pub struct ServicePort(u16);
  impl ServicePort {
      pub const MIN: u16 = 1024;
      pub const MAX: u16 = 65535;
      pub fn new(value: u16) -> ::std::result::Result<Self, BoundError> { ... }
      pub const fn get(self) -> u16 { self.0 }
  }
  impl ::std::fmt::Display for ServicePort { ... }
  impl ::std::convert::TryFrom<u16> for ServicePort { ... }
```

Nhìn trực tiếp mã đã mở rộng giúp bạn kiểm tra ngay xem các biến tạm có bị đánh giá lặp hay không, các dấu `;` thừa có xuất hiện hay không, và tại sao trình kiểm tra kiểu lại phàn nàn về một dòng sinh ra bên trong macro.

---

### 6. Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

Mỗi hệ sinh thái ngôn ngữ giải quyết bài toán tự động sinh mã theo một triết lý đánh đổi riêng về độ an toàn và tính biểu đạt:

| Khía cạnh kỹ thuật | `C / C++` (`#define` & `templates` / `constexpr`) | `Python / JavaScript / Go` | `Rust 2024` (`macro_rules!`) |
|---|---|---|---|
| **Đơn vị thao tác mở rộng** | `#define`: thay thế văn bản thô trước phân tích cú pháp; C++ template chạy trên kiểu | Python/JS: phản chiếu lúc chạy (`eval`, decorator); Go: sinh tệp `.go` rời qua `go generate` | **Token Trees & AST** ngay trong `rustc`, có cân bằng ngoặc bắt buộc |
| **An toàn ưu tiên toán tử** | `#define` **rất dễ vỡ** nếu thiếu ngoặc quanh từng tham số lẫn toàn biểu thức | Không áp dụng (hàm/decorator thao tác trên đối tượng đã phân tích) | **An toàn tuyệt đối**: mỗi `expr` đóng gói thành cụm AST nguyên tử |
| **Tính vệ sinh tên biến** | `#define` **không có vệ sinh**: biến tạm bên trong dễ đè biến ngoài (CERT `PRE00-C`) | Python/JS: scope closure tách biệt; Go: code gen tạo tên mới tường minh trong tệp | **Vệ sinh biến cục bộ tự động** qua `SyntaxContext` riêng cho điểm mở rộng |
| **Đánh giá biểu thức đầu vào** | `#define MAX(a,b)` dễ **đánh giá lặp 2 lần** gây hỏng side-effect | Tham số hàm đánh giá 1 lần (trừ macro/AST plugin bên ngoài) | `macro_rules!` cũng lặp nếu viết lặp biến mẫu `expr`, nhưng **Borrow Checker** bắt lỗi move `E0382` |
| **Kiểm chứng mã sinh ra** | Chỉ kiểm kiểu sau khi tiền xử lý xong; thông báo lỗi template C++ dài hàng trăm dòng | Python/JS phát hiện lỗi **lúc chạy** (runtime); Go kiểm biên dịch trên tệp sinh ra | Toàn bộ mã sinh qua đủ Type Check + Borrow Check, báo chính xác vị trí gọi |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Lạm dụng `macro_rules!` thay thế cho hàm thông thường hoặc generic**:
   - ❌ **Đối mẫu**: Viết macro `add_tax!` chỉ để nhân chia số nguyên (`x * 110 / 100`). Cách làm này đánh mất kiểm tra chữ ký hàm tường minh, làm phình mã máy khi gọi ở hàng trăm chỗ, và làm mờ thông báo lỗi khi truyền sai kiểu.
   - ✅ **Chuẩn mực**: Dùng hàm `fn` (kết hợp `const fn` hoặc generic `T: Trait`) cho mọi phép biến đổi giá trị thuần túy; chỉ chọn `macro_rules!` khi cần số tham số biến thiên khác kiểu, cần `stringify!`/`file!`/`line!`, cần sinh `struct`/`enum`/`impl`, hoặc cần DSL cú pháp riêng.
2. **Mở rộng trực tiếp biểu thức `expr` nhiều lần trong thân macro**:
   - ❌ **Đối mẫu**: Thay thẳng biểu thức đầu vào ở hai vế điều kiện `if ... > ...` hay vừa in vừa trả về khiến biểu thức chạy hai lần nếu có tác dụng phụ, hoặc gây lỗi `E0382` với kiểu sở hữu `String`/`Vec`.
   - ✅ **Chuẩn mực**: Luôn đánh giá mỗi biểu thức đúng một lần qua biến cục bộ (`let a = ...;`), hoặc dùng tham chiếu mượn `&(...)` khi chỉ quan sát dữ liệu, và dùng `stringify!` khi cần đếm số nhánh lặp tại thời điểm biên dịch.
3. **Quên `{{ ... }}`, quên dấu phẩy cuối hoặc bỏ trống đường dẫn kiểu thư viện chuẩn**:
   - ❌ **Đối mẫu**: Viết thân macro trả về giá trị dưới dạng `{ let m = HashMap::new(); ... m }` (thiếu một lớp `{}` khiến macro chỉ mang được 1 câu lệnh hoặc báo lỗi cú pháp khi đặt sau dấu `=`), không hỗ trợ dấu phẩy cuối, và gọi `HashMap` không có tiền tố đường dẫn.
   - ✅ **Chuẩn mực**: Bọc biểu thức nhiều câu lệnh trong `{{ ... }}`, luôn thêm nhánh tùy chọn dấu phẩy cuối sau danh sách lặp `,` để khớp phong cách Rust chuẩn, và dùng đường dẫn tuyệt đối `::std::collections::HashMap`, `::std::fmt::Display` bên trong macro.
4. **Dùng một nhánh `tt` lặp nuốt tất cả hoặc đặt nhánh `expr` đứng trước `ident`**:
   - ❌ **Đối mẫu**: Gom bừa mọi tham số vào chuỗi `tt` lặp tùy ý dù biết rõ đầu vào là kiểu `ty` hay hằng số `literal` — khiến lỗi cú pháp của người gọi chỉ lộ ra tận bên trong mã mở rộng với thông báo khó hiểu, hoặc đặt `expr` lên trước `ident` khiến nhánh `ident` thành mã chết.
   - ✅ **Chuẩn mực**: Chọn bộ chỉ định hẹp nhất mô tả đúng miền cú pháp (`vis`, `ident`, `ty`, `literal`, `pat`, `block`, `path`), tôn trọng tập theo sau hợp lệ, và xếp nhánh đặc thù (`()`, `ident`) lên trước nhánh tổng quát (`expr`).

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Năm thí nghiệm độc lập dưới đây giúp bạn tự kiểm chứng bằng `rustc --edition 2024` từng cơ chế cốt lõi của `macro_rules!` từ dễ đến nâng cao trước khi bước vào giải phẫu crate `ch21`.

### Thí nghiệm 1: Soi Văn bản Gốc & Tọa độ Biên dịch với `stringify!`, `file!`, `line!`, `column!`

Thí nghiệm này chứng minh `stringify!` trích xuất chuỗi tĩnh lúc biên dịch mà **không đánh giá** biểu thức bên trong, đồng thời `file!`/`line!`/`column!` chụp chính xác tọa độ nơi gọi macro.

```rust
macro_rules! trace_origin {
    ( $expr:expr ) => {{
        let source_text: &'static str = stringify!($expr);
        let value = $expr;
        println!(
            "[{}:{}:{}] `{}` => {:?}",
            file!(),
            line!(),
            column!(),
            source_text,
            value
        );
        (source_text, value)
    }};
}

fn main() {
    let base = 21;
    let (src_a, val_a) = trace_origin!(base * 2);
    let (src_b, val_b) = trace_origin!(1 + 2 * 3);

    assert_eq!(src_a, "base * 2");
    assert_eq!(val_a, 42);
    assert_eq!(src_b, "1 + 2 * 3");
    assert_eq!(val_b, 7);

    // Kiểm chứng stringify! hoàn toàn không thực thi mã bên trong (nếu chạy sẽ panic ngay):
    let pure_text = stringify!(panic!("không bao giờ thực thi"));
    assert!(pure_text.contains("panic!"));
}
```

### Thí nghiệm 2: Phòng chống Đánh giá Kép (*Single Evaluation*) & Giữ Quyền Sở hữu với Tham chiếu

Thí nghiệm này so sánh trực tiếp lỗi đánh giá kép khi dùng macro kiểu C với cách ràng buộc biến một lần và cách mượn tham chiếu `&(...)` để không làm *move* giá trị `String`.

```rust
macro_rules! safe_max {
    ( $a:expr, $b:expr ) => {{
        let left = $a;
        let right = $b;
        if left > right { left } else { right }
    }};
}

macro_rules! borrow_inspect {
    ( $target:expr ) => {{
        let ref_val = &($target);
        format!("{} = {:?}", stringify!($target), ref_val)
    }};
}

fn main() {
    let mut hits = 0usize;
    let mut next_num = || {
        hits += 1;
        hits * 10
    };

    // next_num() chỉ bị gọi ĐÚNG 1 LẦN (trả 10), so sánh với 5 -> kết quả 10.
    let winner = safe_max!(next_num(), 5);
    assert_eq!(winner, 10);
    assert_eq!(hits, 1);

    // Giá trị sở hữu String không bị move sau khi kiểm tra qua borrow_inspect!
    let label = String::from("ch21-macro");
    let line = borrow_inspect!(label);
    assert!(line.contains("ch21-macro"));
    assert_eq!(label.len(), 10);
    println!("{line}");
}
```

### Thí nghiệm 3: Thứ tự Nhánh (`ident` trước `expr`), Khối `{{ ... }}` & Cấp phát Trước Dung lượng

Thí nghiệm này minh họa cách tách hai nhánh ưu tiên `ident` rồi mới đến `expr`, kèm kỹ thuật đếm số cặp khóa-giá trị lúc biên dịch bằng `stringify!` để khởi tạo `HashMap::with_capacity` mà không di chuyển khóa hai lần.

```rust
use std::collections::HashMap;

macro_rules! quick_label {
    ( $id:ident ) => {
        format!("IDENT({})={:?}", stringify!($id), $id)
    };
    ( $e:expr ) => {
        format!("EXPR({})={:?}", stringify!($e), $e)
    };
}

macro_rules! fast_map {
    () => {
        HashMap::new()
    };
    ( $( $k:expr => $v:expr ),+ $(,)? ) => {{
        let cap = [ $( { let _ = stringify!($k); } ),+ ].len();
        let mut map = HashMap::with_capacity(cap);
        $( map.insert($k, $v); )+
        map
    }};
}

fn main() {
    let port = 8080;
    assert_eq!(quick_label!(port), "IDENT(port)=8080");
    assert_eq!(quick_label!(port + 1), "EXPR(port + 1)=8081");

    let key_owned = String::from("mode");
    let cfg = fast_map! {
        key_owned => "release",
        String::from("edition") => "2024",
    };
    assert_eq!(cfg.get("mode"), Some(&"release"));
    assert!(cfg.capacity() >= 2);
}
```

### Thí nghiệm 4: Sinh Mới Kiểu Bọc Kiểm chứng Biên với `vis`, `ident`, `ty`, `literal`

Thí nghiệm này minh họa cách chỉ một khối `macro_rules!` thay thế toàn bộ mã lặp khi định nghĩa kiểu bọc `#[repr(transparent)]` theo đúng kỷ luật của [Chương 20](./chuong_20.md).

```rust
use std::fmt;
use std::mem::size_of;

macro_rules! mini_bounded {
    ( $vis:vis struct $name:ident ( $inner:ty ) in [$min:literal, $max:literal] ) => {
        #[repr(transparent)]
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        $vis struct $name($inner);

        impl $name {
            pub fn new(v: $inner) -> Result<Self, String> {
                if !($min..=$max).contains(&v) {
                    return Err(format!("{}={} ngoài [{}, {}]", stringify!($name), v, $min, $max));
                }
                Ok(Self(v))
            }
            pub const fn get(self) -> $inner {
                self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                fmt::Display::fmt(&self.0, f)
            }
        }
    };
}

mini_bounded! { pub struct PoolSize(u16) in [1, 128] }

fn main() {
    assert_eq!(size_of::<PoolSize>(), size_of::<u16>());
    let pool = PoolSize::new(32).expect("32 hợp lệ");
    assert_eq!(pool.get(), 32);
    assert!(PoolSize::new(0).is_err());
    println!("PoolSize = {pool}, size_of = {} bytes", size_of::<PoolSize>());
}
```

### Thí nghiệm 5: Định tuyến Mẫu `pat`, Truy vết Câu lệnh `stmt` & Lời gọi Đường dẫn `path`

Thí nghiệm này kết hợp ba bộ chỉ định ít được chú ý hơn nhưng cực kỳ mạnh mẽ (`pat`, `stmt`, `path`) để xây dựng bộ phân loại mẫu và bộ theo dõi câu lệnh tuần tự.

```rust
macro_rules! classify_code {
    ( $val:expr => { $( $p:pat => $out:expr ),+ $(,)? } ) => {
        match $val {
            $( $p => $out, )+
        }
    };
}

macro_rules! step_audit {
    ( $log:expr => $( $s:stmt );+ $(;)? ) => {{
        let mut items: Vec<&'static str> = Vec::new();
        $(
            items.push(stringify!($s));
            $s
        )+
        $log.extend(items);
    }};
}

macro_rules! invoke_named {
    ( $f:path => $( $arg:expr ),* $(,)? ) => {
        (stringify!($f), $f( $( $arg ),* ))
    };
}

fn main() {
    let tier = classify_code!(503u16 => {
        200..=299 => "2xx",
        400..=499 => "4xx",
        500..=599 => "5xx",
        _ => "other",
    });
    assert_eq!(tier, "5xx");

    let mut log = Vec::new();
    let mut total = 0;
    step_audit!(log =>
        let x = 10;
        let y = x * 3;
        total += y;
    );
    assert_eq!(total, 30);
    assert_eq!(log, vec!["let x = 10", "let y = x * 3", "total += y"]);

    let (fn_name, best) = invoke_named!(std::cmp::max => 17, 42);
    assert_eq!(fn_name, "std::cmp::max");
    assert_eq!(best, 42);
}
```

> **Mã nguồn chuẩn thực hành đầy đủ (`code/ch21/src/main.rs`)**: Cài đặt hoàn chỉnh **Bộ công cụ Siêu lập trình Khai báo & DSL Hệ thống** không dùng mã không an toàn (`#![forbid(unsafe_code)]`), `0` `#[allow(dead_code)]`, chạy tất định ngoại tuyến thuần `std` cùng **24 unit tests** (`test_01`..`test_24`). Chạy `cd code && cargo run -p ch21` và `cd code && cargo test -p ch21` để kiểm chứng toàn bộ.

---

### Giải phẫu Kiến trúc Crate `ch21` & Bất biến Cần Kiểm chứng

Crate `code/ch21/src/main.rs` hợp nhất toàn bộ các mẫu thiết kế macro khai báo của chương vào một bộ công cụ thực tế gồm năm thành phần liên kết chặt chẽ, bảo đảm mọi bất biến về dữ liệu, quyền sở hữu và vệ sinh đều được kiểm chứng tự động bởi 24 bài kiểm thử đơn vị:

1. **Mô hình Dữ liệu Chẩn đoán & Lỗi Miền (`SourceLocation`, `VarAudit`, `TimingReport<T>`, `BoundError`)**:
   - Thay vì phụ thuộc trực tiếp vào `println!` bên trong lõi tính toán, các macro như `here!()`, `audit_var!` và `measure_block!` trả về cấu trúc dữ liệu thuần túy (`VarAudit`, `TimingReport<T>`) chứa chuỗi nguồn tĩnh `&'static str`, kết quả định dạng và tọa độ `SourceLocation` chụp qua `file!()`, `line!()`, `column!()`, `module_path!()` (`test_01`, `test_24`).
   - Lớp vỏ xuất ra màn hình (`inspect_var!`, `measure_time!`, `VarAudit::format_line`, `TimingReport::summary`) tách biệt rõ ràng phần I/O khỏi dữ liệu chẩn đoán để việc kiểm thử đơn vị diễn ra hoàn toàn tất định (`test_08`, `test_09`, `test_10`).
2. **Bộ Khởi tạo Bản đồ Thông minh (`hash_map!`, `btree_map!`)**:
   - Dùng hai nhánh tách biệt (nhánh rỗng `()` và nhánh lặp ít nhất một cặp `key => value` kèm dấu phẩy cuối tùy chọn) giúp tránh cảnh báo `unused_mut` ở trường hợp rỗng trong khi vẫn hỗ trợ dấu phẩy cuối (`test_02`, `test_03`, `test_05`).
   - Nhờ mẹo đếm độ dài mảng `()` kết hợp `stringify!` trên từng biểu thức khóa, `hash_map!` cấp phát trước đúng dung lượng qua `HashMap::with_capacity` mà không bao giờ đánh giá hay di chuyển biểu thức khóa quá một lần (`test_04`).
3. **Bộ Kiểm toán, Đo thời gian, Định tuyến & Truy vết Lệnh (`audit_var!`, `measure_block!`, `call_traced!`, `route_match!`, `trace_stmts!`)**:
   - `audit_var!` đặt nhánh `ident` lên trước nhánh `expr` và mượn giá trị qua tham chiếu bất biến `&(...)` để bảo toàn quyền sở hữu của `String`/`Vec` đồng thời bảo đảm biểu thức có tác dụng phụ chỉ chạy đúng một lượt (`test_06`, `test_07`).
   - `call_traced!` dùng dấu `=>` sau bộ chỉ định `path` để né hạn chế tập theo sau của dấu `(` (`test_11`). `route_match!` kiểm thử `pat` với toán tử `|`, khoảng `400..=499` và đánh giá biểu thức đích một lần (`test_17`, `test_21`). `trace_stmts!` khai thác `stmt` kèm `stringify!` và tích lũy cục bộ trước khi gọi `.extend(...)` để biểu thức nhật ký chỉ đánh giá một lần (`test_18`, `test_22`).
   - `test_19` kiểm chứng **Tính vệ sinh**: các biến cục bộ ở phía người gọi cố tình đặt trùng tên với các biến nội bộ bên trong các macro (`cap`, `map`, `value_ref`, `recorded`, `start`) đều được bảo toàn nguyên vẹn giá trị.
4. **Bộ Sinh mã Miền Không Lặp (`define_bounded_num!`, `define_status_codes!`, `define_config_spec!`)**:
   - Khai báo ngay trên đầu crate để sinh ba kiểu số bọc `#[repr(transparent)]` (`ServicePort`, `WorkerCount`, `RetryBudget`), `enum ServiceStatus` (`6` biến thể kèm `const fn` tra cứu hai chiều `code`, `reason`, `from_code`, `is_error`, `ALL`, `Display`), và cấu trúc `GatewaySpec` (`Default`, `FIELD_COUNT = 4`, `describe()`).
   - Các bài kiểm thử `test_12`, `test_13`, `test_14`, `test_15`, `test_16`, `test_23` xác nhận biên hợp lệ, từ chối vượt biên qua `BoundError`, bất biến kích thước ABI (`size_of::<ServicePort>() == size_of::<u16>()`), khứ hồi mã trạng thái và kiểm tra tính tất định của `helpers::compute_backoff_ms` (`test_20`).

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Khi viết và gọi `macro_rules!`, lỗi có thể phát sinh tại hai pha khác nhau: **pha phân tích khuôn mẫu macro** (báo lỗi ngữ pháp không mang mã `E0xxx`) hoặc **pha phân giải tên / kiểm kiểu / kiểm tra mượn trên mã vừa mở rộng** (mang mã `E0xxx` quen thuộc kèm dấu vết `in this macro invocation`):

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục nhanh |
|---|---|---|---|
| **E0423** | `cannot find function 'println' in this scope` (kèm chú thích macro tồn tại ở không gian tên khác) | Quên dấu chấm than `!` ở cuối tên macro khi gọi (ví dụ viết `println(...)` hoặc `hash_map(...)` như hàm thường). | Thêm dấu `!` ngay sau tên macro: `println!(...)`, `hash_map! { ... }`. |
| **E0425** | `cannot find value 'local_secret' in this scope` | Thân macro tự ý đọc một biến cục bộ ở phía người gọi mà không nhận qua tham số; **tính vệ sinh (hygiene)** chặn truy cập chéo ngữ cảnh. | Truyền biến đó vào macro qua tham số `ident` hoặc `expr`, không đọc ngầm biến cục bộ bên ngoài. |
| **E0382** | `use of moved value: 'text'` | Thân macro nhúng trực tiếp biến mẫu `expr` ở **hai chỗ trở lên** khiến giá trị không `Copy` (như `String`) bị di chuyển hai lần. | Gán vào một biến cục bộ duy nhất `let v = ...;`, hoặc mượn tham chiếu `&(...)` nếu chỉ đọc như `audit_var!`. |
| **E0433** | `cannot find type 'HashMap' in this scope` | Thân macro dùng tên rút gọn `HashMap::new()` nhưng tệp hoặc mô-đun gọi macro chưa `use std::collections::HashMap;`. | Luôn dùng đường dẫn tuyệt đối `::std::collections::HashMap::new()` ở vế phải macro. |
| **E0308** | `mismatched types: expected 'i32', found '()'` | Đặt thừa dấu chấm phẩy `;` ở dòng cuối bên trong khối biểu thức `{{ ...; }}` khiến macro trả về `()` thay vì giá trị mong đợi. | Bỏ dấu `;` ở biểu thức cuối cùng bên trong `{{ ... }}` để khối tự trả về giá trị. |
| **Lỗi bộ khớp** *(không mã)* | `` not allowed after `expr` fragments `` hoặc `no rules expected ...` | Vi phạm tập theo sau (*follow-set*) của `expr`, `path`, `stmt`, `literal`, hoặc đối số gọi không khớp khuôn mẫu nhánh nào của macro. | Chèn dấu phân cách hợp lệ (`=>`, `,`, `;`) sau `expr`/`path`, hoặc rà soát lại dấu câu của nhánh khớp. |

### Chẩn đoán Thực tế: Khi `rustc` Bắt Lỗi Hygiene (`E0425`), Đường dẫn Thiếu (`E0433`), Dấu `;` Thừa (`E0308`), Quên `!` (`E0423`), Move Kép (`E0382`) & Follow-Set

Đoạn mã dưới đây cố tình phạm bốn lỗi kinh điển ngay bên trong định nghĩa và lời gọi macro để quan sát chính xác thông điệp chẩn đoán của `rustc`:

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (dùng `rust,ignore` để minh họa E0425, E0433, E0308 và E0423):
macro_rules! bad_unit_semicolon {
    ($a:expr, $b:expr) => {{
        let sum = $a + $b;
        sum; // Lỗi: dấu `;` biến kết quả thành `()`!
    }};
}

macro_rules! unhygienic_read {
    () => {
        local_secret + 1 // Lỗi: tính vệ sinh chặn đọc ngầm biến của người gọi!
    };
}

macro_rules! bad_map {
    ($k:expr => $v:expr) => {{
        let mut m = HashMap::new(); // Lỗi nếu nơi gọi không `use std::collections::HashMap;`
        m.insert($k, $v);
        m
    }};
}

fn broken_macros() {
    let _n: i32 = bad_unit_semicolon!(10, 20);
    let local_secret = 99;
    let _x = unhygienic_read!();
    let _m = bad_map!("a" => 1);
    println("hi");
}
```

Đầu ra chẩn đoán thực tế từ `rustc --edition 2024`:

```text
error[E0425]: cannot find value `local_secret` in this scope
  --> src/main.rs:10:9
   |
 8 | macro_rules! unhygienic_read {
 9 |     () => {
10 |         local_secret + 1
   |         ^^^^^^^^^^^^ not found in this scope
...
24 |     let _x = unhygienic_read!();
   |              ------------------ in this macro invocation
   |
help: an identifier with the same name exists, but is not accessible due to macro hygiene
  --> src/main.rs:23:9
   |
23 |     let local_secret = 99;
   |         ^^^^^^^^^^^^

error[E0433]: cannot find type `HashMap` in this scope
  --> src/main.rs:16:21
   |
14 | macro_rules! bad_map {
15 |     ($k:expr => $v:expr) => {{
16 |         let mut m = HashMap::new();
   |                     ^^^^^^^ use of undeclared type `HashMap`
...
25 |     let _m = bad_map!("a" => 1);
   |              ------------------ in this macro invocation

error[E0308]: mismatched types
  --> src/main.rs:2:28
   |
 1 |   macro_rules! bad_unit_semicolon {
 2 |       ($a:expr, $b:expr) => {{
   |  ____________________________^
 3 | |         let sum = $a + $b;
 4 | |         sum;
 5 | |     }};
   | |_____^ expected `i32`, found `()`
...
22 |       let _n: i32 = bad_unit_semicolon!(10, 20);
   |                     --------------------------- in this macro invocation

error[E0423]: cannot find function `println` in this scope
  --> src/main.rs:26:5
   |
26 |     println("hi");
   |     ^^^^^^^ not found in this scope
   |
   = note: a macro named `println` exists in another namespace
help: use `!` to invoke the macro
   |
26 |     println!("hi");
   |            +
```

Và khi sửa bốn lỗi trên nhưng viết một macro nhúng biến `expr` không `Copy` hai lần hoặc ghép sai hai bộ chỉ định đứng cạnh nhau, trình biên dịch tiếp tục chặn hai lỗi phổ biến kế tiếp:

```rust,ignore
// ❌ LỖI MOVE KÉP (E0382) VÀ VI PHẠM TẬP THEO SAU (Follow-Set):
macro_rules! bad_dup {
    ($s:expr) => {{ let first = $s; let second = $s; (first, second) }};
}
macro_rules! bad_follow {
    ($e:expr $i:ident) => { $i = $e; };
}
fn broken_move() {
    let text = String::from("rust");
    let _pair = bad_dup!(text);
}
```

Đầu ra chẩn đoán thực tế từ `rustc --edition 2024`:

```text
error[E0382]: use of moved value: `text`
  --> src/main.rs:10:26
   |
 9 |     let text = String::from("rust");
   |         ---- move occurs because `text` has type `String`, which does not implement the `Copy` trait
10 |     let _pair = bad_dup!(text);
   |                          ^^^^ value used here after move

error: `$e:expr` is followed by `$i:ident`, which is not allowed for `expr` fragments
 --> src/main.rs:6:14
  |
6 |     ($e:expr $i:ident) => { $i = $e; };
  |              ^^^^^^^^ not allowed after `expr` fragments
  |
  = note: allowed there are: `=>`, `,` or `;`
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ
1. **Siêu lập trình diễn ra trên Token Tree và AST lúc biên dịch**: Macro `macro_rules!` mở rộng code ở Giai đoạn 3 của `rustc`, trước bước kiểm kiểu và kiểm tra mượn — mang lại zero runtime overhead mà vẫn bảo đảm toàn bộ mã sinh ra an toàn tuyệt đối.
2. **Dùng đúng công cụ (`fn` vs `macro_rules!` vs Macro thủ tục)**: Chỉ dùng `macro_rules!` khi cần số tham số biến thiên khác kiểu, cần đọc văn bản gốc (`stringify!`, `file!`, `line!`), cần sinh mới `struct`/`enum`/`impl`, hoặc cần DSL cú pháp riêng; tránh macro hóa các phép tính giá trị thông thường.
3. **Làm chủ 10 bộ chỉ định cú pháp và quy tắc tập theo sau**: Phân biệt rõ `expr`, `ident`, `ty`, `stmt`, `path`, `block`, `literal`, `pat`, `vis`, `tt`; luôn xếp nhánh hẹp (`ident`) trước nhánh rộng (`expr`) và đặt dấu phân cách hợp lệ (`=>`, `,`, `;`) sau `expr` và `path`.
4. **Ba quy tắc phòng thủ khi viết thân macro**: Giữ đánh giá một lần bằng biến cục bộ hoặc tham chiếu `&(...)`, bọc khối biểu thức trong `{{ ... }}` không dấu `;` thừa ở cuối, và luôn dùng đường dẫn tuyệt đối `::std::...`.
5. **Khả năng kiểm toán mã nguồn sinh ra**: Dùng `here!()` / `stringify!` để tự chụp vết nguồn trong chương trình và tận dụng `cargo expand` để soi tận mắt đoạn mã thật sự đi qua bộ kiểm tra kiểu.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Macro Hoán đổi Biến `swap_vars!` & Kiểm chứng Tính vệ sinh với `here!`)**:
   Viết macro `swap_vars!` nhận hai định danh biến (`ident`) có `mut` rồi hoán đổi giá trị của chúng bằng một biến tạm tên `tmp` bên trong khối `{{ ... }}`. Trong `main`, kiểm chứng cả hai trường hợp: hoán đổi cặp biến bình thường `(x, y)` lẫn cặp biến mà bản thân người gọi cũng đặt tên một biến là `tmp`, đồng thời dùng `here!()` của crate `ch21` để gắn dấu vết vị trí trước khi in kết quả.

2. **Bài tập 2 (Trung bình — Macro `max_all!` Chống Đánh giá Kép & Kiểm toán bằng `audit_var!`)**:
   Viết macro `max_all!` nhận một biểu thức đầu tiên kèm một hoặc nhiều biểu thức tiếp theo cách nhau bởi dấu phẩy (có hỗ trợ dấu phẩy cuối), mở rộng bằng vòng lặp sao cho **mỗi biểu thức đầu vào chỉ được đánh giá đúng một lần duy nhất** rồi trả về giá trị lớn nhất. Kiểm chứng cả hai bài test: dùng biểu thức truyền thẳng số nguyên và dùng một closure có bộ đếm số lần gọi, sau đó kiểm toán kết quả bằng `audit_var!` của `ch21`.

3. **Bài tập 3 (Nâng cao — Thiết kế DSL `define_metric_registry!` Tích hợp Kiểu Miền của `ch21`)**:
   Thiết kế một macro khai báo mang tên `define_metric_registry!` nhận tầm vực `vis`, tên cấu trúc `ident`, và danh sách các trường theo khuôn mẫu `tên_trường : kiểu => "mô tả"`, tự động sinh ra cấu trúc đó kèm hai phương thức: `to_map(&self) -> BTreeMap<&'static str, String>` (sử dụng `btree_map!` hoặc `stringify!`) và `schema_notes() -> Vec<(&'static str, &'static str)>`. Áp dụng macro này để tạo ra cấu trúc `EdgeMetrics` chứa `port: ServicePort`, `workers: WorkerCount`, `last_status: ServiceStatus` từ `ch21`, và đo thời gian khởi tạo bảng tóm tắt bằng `measure_block!`.

---

### Gợi ý & Lời giải

<details>
<summary><b>Bài tập 1 — Gợi ý</b></summary>

Bộ chỉ định `ident` khớp chính xác tên biến, nên bên trong khối `{{ ... }}` của macro bạn chỉ việc đọc và gán lại chúng như biến bình thường thông qua `let tmp = ...;`. Nhờ tính vệ sinh, `tmp` bên trong macro không hề xung đột với biến `tmp` ở bên ngoài người gọi.
</details>

<details>
<summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
macro_rules! swap_vars {
    ( $a:ident, $b:ident ) => {{
        // Biến `tmp` này mang SyntaxContext của macro, tách biệt với `tmp` ngoài nơi gọi.
        let tmp = $a;
        $a = $b;
        $b = tmp;
    }};
}

fn main() {
    let mut x = 15;
    let mut y = 99;
    swap_vars!(x, y);
    assert_eq!((x, y), (99, 15));

    // Người gọi cũng đặt biến tên `tmp`: macro vẫn chạy đúng tuyệt đối!
    let mut tmp = String::from("trước");
    let mut other = String::from("sau");
    swap_vars!(tmp, other);
    assert_eq!(tmp, "sau");
    assert_eq!(other, "trước");

    let spot = here!();
    assert!(spot.line > 0);
    println!("Hoán đổi hoàn tất tại {spot}: x={x}, y={y}, tmp={tmp}");
}
```
</details>

<details>
<summary><b>Bài tập 2 — Gợi ý</b></summary>

Để đánh giá mỗi tham số đúng một lần, hãy gán biểu thức đầu tiên vào biến khả biến `best`, sau đó trong khối lặp `(+)` hãy gán từng phần tử kế tiếp vào biến tạm `candidate` trước khi so sánh `if candidate > best { best = candidate; }`.
</details>

<details>
<summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
macro_rules! max_all {
    ( $first:expr $(,)? ) => {
        $first
    };
    ( $first:expr, $( $rest:expr ),+ $(,)? ) => {{
        let mut best = $first;
        $(
            let candidate = $rest;
            if candidate > best {
                best = candidate;
            }
        )+
        best
    }};
}

fn main() {
    assert_eq!(max_all!(42), 42);
    assert_eq!(max_all!(12, 85, 34, 67,), 85);

    // Kiểm chứng mọi biểu thức đầu vào chỉ được đánh giá ĐÚNG 1 LẦN:
    let mut calls = 0usize;
    let mut probe = |v: i32| {
        calls += 1;
        v
    };
    let peak = max_all!(probe(10), probe(55), probe(23), probe(41));
    assert_eq!(peak, 55);
    assert_eq!(calls, 4);

    let audit = audit_var!("đỉnh lớn nhất", peak);
    assert_eq!(audit.debug_value, "55");
    println!("{}", audit.format_line());
}
```
</details>

<details>
<summary><b>Bài tập 3 — Gợi ý</b></summary>

Khuôn mẫu chuẩn cho mỗi dòng khai báo trường gồm ba phần: tên trường `ident`, dấu hai chấm `:`, kiểu `ty`, mũi tên `=>` và chuỗi mô tả `literal`. Lưu ý tập theo sau: dấu `:` theo sau `ident`, dấu `=>` nằm trong tập theo sau của `ty`, và dấu `,` nằm trong tập theo sau của `literal`. Trong `to_map`, gọi `btree_map!` hoặc điền vào `::std::collections::BTreeMap::new()` kèm `stringify!`.
</details>

<details>
<summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
macro_rules! define_metric_registry {
    (
        $vis:vis struct $name:ident {
            $( $field:ident : $ty:ty => $doc:literal ),+ $(,)?
        }
    ) => {
        #[derive(Debug, Clone)]
        $vis struct $name {
            $( pub $field: $ty, )+
        }

        impl $name {
            pub fn to_map(&self) -> ::std::collections::BTreeMap<&'static str, String> {
                btree_map! {
                    $( stringify!($field) => format!("{}", self.$field), )+
                }
            }

            pub fn schema_notes() -> Vec<(&'static str, &'static str)> {
                vec![
                    $( (stringify!($field), $doc), )+
                ]
            }
        }
    };
}

define_metric_registry! {
    pub struct EdgeMetrics {
        port: ServicePort => "Cổng lắng nghe dịch vụ (1024..=65535)",
        workers: WorkerCount => "Số luồng xử lý song song",
        last_status: ServiceStatus => "Mã trạng thái HTTP gần nhất",
    }
}

fn main() {
    let metrics = EdgeMetrics {
        port: ServicePort::new(8443).expect("8443 hợp lệ"),
        workers: WorkerCount::new(8).expect("8 hợp lệ"),
        last_status: ServiceStatus::Ok,
    };

    let report = measure_block!("Xuất sổ đăng ký EdgeMetrics", {
        metrics.to_map()
    });
    assert_eq!(report.value.get("port").map(String::as_str), Some("8443"));
    assert_eq!(report.value.get("workers").map(String::as_str), Some("8"));
    assert_eq!(
        report.value.get("last_status").map(String::as_str),
        Some("200 OK")
    );
    assert_eq!(EdgeMetrics::schema_notes().len(), 3);
    println!("{} -> {} khóa đã xuất", report.summary(), report.value.len());
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Lukas Wirth — *The Little Book of Rust Macros* (<https://veykril.github.io/tlborm/>): macro khai báo, TT muncher & Macro Hygiene.
2. Eugene Kohlbecker, Daniel P. Friedman, Matthias Felleisen & Bruce Duba — *Hygienic Macro Expansion* (ACM LFP, 1986).
3. David Tolnay — *`syn`, `quote` & `proc_macro2` Architecture* (<https://docs.rs/syn/>) & *The Rust Reference: Procedural Macros*.
