# Chương 22: Tính vệ sinh trong Macro, Mẫu lặp lại & Các trường hợp biên (Macro Hygiene, Repetition Patterns & Edge Cases)

## Giới thiệu & Mục tiêu học tập

Trong suốt lịch sử lập trình hệ thống bằng C và C++, tiền xử lý văn bản `#define` vừa là công cụ giảm lặp mã không thể thiếu, vừa là nguồn gốc của hàng loạt sự cố âm thầm khó truy vết bậc nhất. Tài liệu chuẩn an toàn *CERT C (`PRE31-C`, `PRE00-C`)* và mã nguồn nhân *Linux* đều ghi nhận hai căn bệnh kinh điển của macro thay thế chuỗi thô: **đánh giá lặp đối số có tác dụng phụ** và **xung đột bắt giữ biến ngầm**. Khi một kỹ sư viết `#define MAX(a, b) ((a) > (b) ? (a) : (b))` để chọn kích thước bộ đệm mạng, lời gọi `MAX(pop_packet(), min_len)` sẽ thực thi `pop_packet()` hai lần liên tiếp — đánh mất một gói tin hoặc làm lệch con trỏ đọc ngay trên đường chạy nóng. Tệ hơn nữa, một macro hoán đổi giá trị `#define SWAP(a, b) { int tmp = a; a = b; b = tmp; }` hoàn toàn vô hại trong bài kiểm thử đơn giản, nhưng sụp đổ âm thầm ngay khi người gọi truyền vào một biến tình cờ trùng tên là `tmp`: biểu thức `tmp = tmp` tự ghi đè lên chính nó và xóa sạch dữ liệu thật. Để vá lỗ hổng đó trong nhân Linux, các lập trình viên hệ thống buộc phải phát minh những thủ thuật chắp vá như ghép tên biến bằng `__COUNTER__` qua `__UNIQUE_ID(...)` kết hợp phần mở rộng `({ ... })` của GCC.

Bước sang hệ sinh thái Rust quy mô sản xuất, trình biên dịch giải quyết triệt để hai căn bệnh trên nhờ cơ chế **Tính vệ sinh (*Macro Hygiene*)**, nhưng đồng thời đặt ra những bài toán kỹ thuật sâu hơn ở tầng công nghiệp. Khi xuất bản các thư viện siêu lập trình lớn như `serde`, `tokio::select!`, `tracing` hay `bitflags`, nhiều tác giả vấp phải ba bức tường thực chiến: (1) macro xuất khẩu với `#[macro_export]` gọi một kiểu dữ liệu hay hàm nội bộ như `HashMap` hoặc `MetricSink` mà không gắn tiền tố crate gốc, khiến mọi crate khách hàng báo lỗi không tìm thấy tên hoặc bị bóng mờ (*shadow*) bởi một kiểu trùng tên tại nơi gọi; (2) những **Bộ nhai thẻ bài (*TT Muncher*)** đệ quy nuốt từng thẻ đơn lẻ một trong các DSL lớn chạm trần mặc định `#![recursion_limit = "128"]` và kích hoạt **độ phức tạp biên dịch bậc hai $O(N^2)$** do phải sao chép lại toàn bộ phần đuôi thẻ bài ở mỗi tầng; và (3) việc truyền một mảnh biểu thức đã phân tích sang macro kế tiếp làm mất khả năng khớp mẫu thô do bọc nút AST mờ.

Kế thừa nền tảng bộ nhớ Ngăn xếp/Heap từ [Chương 05](./chuong_05.md), quy tắc sở hữu ở [Chương 06](./chuong_06.md), đóng gói mô-đun và crate ở [Chương 09](./chuong_09.md) và [Chương 12](./chuong_12.md), ngữ nghĩa `closure` từ [Chương 15](./chuong_15.md), độ phức tạp thuật toán từ [Chương 25](./chuong_25.md), và nền tảng `macro_rules!` cùng bộ chỉ định cú pháp từ [Chương 21](./chuong_21.md), chương này đi thẳng vào giải phẫu cơ chế bên trong bộ mở rộng macro của `rustc` — mở đường trực tiếp cho Macro thủ tục (`syn`, `quote`) tại [Chương 23](./chuong_23.md) và [Chương 24](./chuong_24.md). Toàn bộ thuật ngữ chuyên ngành Việt–Anh được chuẩn hóa đồng bộ với [GLOSSARY.md](./GLOSSARY.md).

Mục tiêu học tập của chương này:
- Giải thích cơ chế *SyntaxContext* cô lập biến cục bộ và ranh giới bất đối xứng của tính vệ sinh.
- Sử dụng tiền tố crate gốc và đường dẫn tuyệt đối để xuất bản macro an toàn giữa nhiều crate.
- Làm chủ bộ toán tử lặp `*`, `+`, `?`, lặp lồng nhau và lặp khóa-khớp song song.
- Tính số lượng biểu thức lúc biên dịch mà không kích hoạt tác dụng phụ lúc chạy.
- Triển khai Bộ nhai thẻ bài kết hợp quy tắc nội bộ `@` và tích lũy đẩy xuống.
- Khắc phục bẫy tái phân tích mảnh AST mờ, quy tắc tập theo sau và tràn giới hạn đệ quy.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Hãy hình dung toàn bộ bộ máy mở rộng `macro_rules!` của trình biên dịch Rust như một **nhà máy sản xuất vi mạch phòng sạch tự động**, vận hành trên ba nguyên tắc vật lý nghiêm ngặt để bảo đảm không một tạp chất nào lọt ra sản phẩm cuối cùng:

```text
┌───────────────────────────────────────────────────────────────────────────────────────────┐
│     HÌNH TƯỢNG ĐỜI SỐNG: PHÒNG SẠCH VÔ TRÙNG · ĐÀN XẾP ĐỒNG BỘ · BĂNG CHUYỀN THEO LÔ      │
├───────────────────────────────────────────────────────────────────────────────────────────┤
│ 1. PHÒNG SẠCH ÁP SUẤT ÂM     │ 2. ĐÀN XẾP ACCORDION        │ 3. BĂNG CHUYỀN CHIA LÔ 8     │
│    (Macro Hygiene & $crate)  │    (Repetition Algebra)     │    (Chunked TT Muncher)      │
│                              │                             │                              │
│  Ngoài hành lang (Caller):   │  • Ép sát = 0 nếp   (*)     │  Thay vì bốc từng con ốc     │
│   [Khay `temp_value = 999`]  │  • Ít nhất 1 nếp    (+)     │  một (128 lần = kẹt dây      │
│        ║ (Cửa kính cách ly)  │  • Nắp khóa cuối    (?)     │  chuyền, tốn O(N^2) công):   │
│  Trong phòng sạch (Macro):   │                             │                              │
│   [Khay `temp_value = 20`]   │  Hai hàng phím song song:   │  • Cánh tay robot gắp LÔ 8   │
│                              │   [GET, POST]  <=>  [1, 2]  │    thẻ bài mỗi nhịp, bỏ vào  │
│  • Biến cục bộ được đóng dấu │   Nếu lệch nhịp -> TỪ CHỐI  │    giỏ gom đẩy xuống `[acc]` │
│    màu riêng theo phòng!     │   ngay trước lúc sản xuất!  │  • Đến trạm `@finish` mới    │
│  • Muốn lấy khay ngoài hành  │                             │    đúc trọn khối hoàn chỉnh  │
│    lang -> phải đưa tận tay  │  Ma trận lồng nhau: mỗi hộp │    thay vì xuất bán thành    │
│    qua cửa chuyển (`ident`)! │  con co giãn độc lập bên    │    phẩm dang dở!             │
│  • Phụ tùng nội bộ luôn ghi  │  trong dãy hộp mẹ!          │                              │
│    địa chỉ kho gốc `$crate`! │                             │                              │
└──────────────────────────────┴─────────────────────────────┴──────────────────────────────┘
```

1. **Phòng sạch áp suất âm và dấu màu (*Macro Hygiene* & *SyntaxContext*)**: Hãy tưởng tượng đội ngũ phẫu thuật trong phòng mổ vô trùng dùng một chiếc khay thép ghi nhãn `"temp_value"`. Ngay bên ngoài hành lang, y tá trực ban cũng đang để một tập hồ sơ trên chiếc khay ghi nhãn `"temp_value"`. Trong thế giới C/C++, bức tường ngăn giữa hai phòng không hề tồn tại: khi bác sĩ nói *"đổ dung dịch vào `temp_value`"*, y tá ngoài hành lang bị đổ ướt hết bệnh án! Trái lại, Rust đóng lên mỗi thẻ bài nguồn một **con dấu ngữ cảnh vô hình** (*SyntaxContext*): chiếc khay `"temp_value"` được tạo ra bên trong phòng sạch mang dấu màu của phòng sạch (`#C1`), còn chiếc khay của người gọi mang dấu màu hành lang (`#C0`). Hai thực thể có mặt chữ giống hệt nhau nhưng trình phân giải tên của `rustc` nhìn chúng như hai tọa độ tách biệt tuyệt đối. Tuy nhiên, nếu một kiến trúc sư dùng macro để xây **một căn phòng mới công khai** (tức khai báo `struct`, `fn` hoặc truyền tên qua mảnh `ident`), tên gọi mới đó được phép đi qua cửa chuyển vật tư ra hành lang để người dùng bên ngoài nhìn thấy và sử dụng trực tiếp. Đồng thời, bất cứ khi nào macro cần gọi một công cụ chuyên dụng trong kho riêng của thư viện gốc, nó không thể hô chung chung *"lấy cho tôi cái kìm `record_probe`"* (vì phòng của người gọi có thể đang dùng một chiếc kìm giả cùng tên), mà phải ghi rõ địa chỉ kho xuất phát qua **biến crate gốc (\$crate)**.

2. **Chiếc đàn xếp Accordion và khóa đồng bộ (*Repetition Patterns*)**: Đàn xếp có thể khép kín hoàn toàn (`*` — không phần tử), bắt buộc kéo ít nhất một nếp (`+` — không rỗng), hoặc có thêm một khóa phụ ở đầu cuối chỉ gắn hoặc không gắn (`?` — tùy chọn). Khi ghép hai hàng phím song song trong cùng một lần bấm, độ dài của hai hàng phím phải khớp nhau tuyệt đối từng nốt một (*zip-lockstep*): nếu hàng nút bên trái có `3` nốt mà hàng nút bên phải chỉ có `2` nốt, chiếc đàn lập tức báo lỗi kẹt cơ khí trước khi phát ra âm thanh đầu tiên. Và với những bảng dữ liệu hai chiều, bạn lồng các nếp gấp nhỏ nằm gọn bên trong từng nếp gấp lớn, rồi kiểm chứng tính vuông vắn ngay lúc đóng gói vào vùng nhớ phẳng.

3. **Băng chuyền gọt theo lô kèm giỏ gom (*Chunked TT Muncher* & *Push-down Accumulator*)**: Nhiều bài toán không thể biểu diễn bằng một lượt co giãn đàn xếp đồng nhất — ví dụ một chuỗi đường ống biến đổi dữ liệu có các toán tử hỗn hợp `filter(> 0) |> map(* 2) |> take(3)`. Lúc này ta cần một băng chuyền đệ quy gọi là **Bộ nhai thẻ bài (*TT Muncher*)**: ở mỗi nhịp, đầu đọc cắt lấy một công đoạn ở đầu băng chuyền, bỏ kết quả trung gian vào một chiếc **giỏ gom (*push-down accumulator*)** rồi chuyển phần đuôi còn lại sang nhịp kế tiếp. Nếu đầu đọc chỉ gắp đúng `1` thẻ bài mỗi nhịp, băng chuyền có `160` thẻ sẽ phải chạy `160` trạm nối tiếp và chạm ngay giới hạn an toàn `128` trạm của nhà máy, đồng thời sao chép lại toàn bộ dây chuyền tốn kém theo bậc hai. Bí quyết công nghiệp là thiết kế tay gắp theo lô `8` thẻ bài mỗi nhịp và chỉ đúc ra khối Rust hoàn chỉnh tại trạm cuối `@finish` khi mọi công đoạn đã nằm gọn trong giỏ gom.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Bản chất Tính vệ sinh (*Macro Hygiene*), `SyntaxContext` và Tính Bất đối xứng

Để hiểu tại sao `macro_rules!` không bao giờ rơi vào bẫy xung đột biến cục bộ như tiền xử lý C, ta phải quan sát dữ liệu mà giai đoạn phân tích từ vựng (*Lexer*) và mở rộng macro (*Macro Expansion*) của `rustc` thực sự lưu giữ. Trong đầu óc lập trình viên, định danh `temp_value` chỉ là một chuỗi ký tự ASCII dài `10` byte. Trong bộ nhớ nội bộ của `rustc`, mỗi định danh (`Ident`) luôn là một **cặp giá trị hai thành phần**:

```text
Ident = (Symbol: "temp_value", Span { lo, hi, ctxt: SyntaxContext })
```

Thành phần thứ nhất (`Symbol`) là tên chữ được nội trú hóa (*interned string*) để so sánh nhanh bằng chỉ số nguyên. Thành phần thứ hai nằm trong `Span` là **`SyntaxContext`** — một mã định danh đại diện cho chuỗi các lần mở rộng macro (*expansion trace / marks*) đã sinh ra thẻ bài đó. Trước khi bước vào giai đoạn **Phân giải Tên (*Name Resolution*)** và **Hạ bậc HIR**, bộ mở rộng macro chạy vòng lặp điểm bất động (*fixed-point expansion*) theo sơ đồ sau:

```text
BẢN ĐỒ PHÂN GIẢI TÊN VỚI SYNTAXCONTEXT & TÍNH BẤT ĐỐI XỨNG CỦA MACRO_RULES!

Mã nguồn người gọi (Call-Site — ngữ cảnh #C0):
  let temp_value#C0 = 7777;
  let calc_val#C0   = internal_calc!(10);
  let mut score#C0  = 40;
  bump_ident!(score#C0, 2);

          │  Bước 1: Mở rộng `internal_calc!(10)` sinh dấu ngữ cảnh #C1
          ▼
  {
      let temp_value#C1 = 10 * 2;   // Biến cục bộ trong macro: gắn nhãn #C1 (Def-Site!)
      temp_value#C1 + 5             // Đọc `temp_value#C1` -> cùng #C1 -> giá trị 20 + 5 = 25
  }
  // Ngoài khối: lệnh `assert_eq!(temp_value#C0, 7777)` tìm thấy biến #C0 -> KHÔNG BỊ ĐÈ!

          │  Bước 2: Mở rộng `bump_ident!(score#C0, 2)` — TRUYỀN ĐỊNH DANH QUA `ident`
          ▼
  {
      let step#C2 = 2;              // `step` viết bên trong macro -> gắn nhãn #C2 (cách ly!)
      score#C0 += step#C2;          // `score` từ ngoài vào vẫn mang #C0 -> chạm ĐÚNG biến caller!
      score#C0
  }

  BỐ CỤC NGĂN XẾP (STACK FRAME CỦA `main` SAU KHI NỘI TUYẾN):
  ┌───────────────────────────┬─────────────────────────┬─────────────────────────┐
  │ temp_value#C0: i32 = 7777 │ temp_value#C1: i32 = 20 │ score#C0: i32 = 42      │
  └───────────────────────────┴─────────────────────────┴─────────────────────────┘
   (Hai ô nhớ độc lập hoàn toàn trên Stack — 0 xung đột dù trùng tên `temp_value`!)

  QUY TẮC BẤT ĐỐI XỨNG (MIXED-SITE HYGIENE TRONG MACRO_RULES!):
  ┌────────────────────────────┬──────────────────────┬────────────────────────────────────────┐
  │ Thực thể sinh trong macro  │ Ngữ cảnh áp dụng     │ Hệ quả thực tế                         │
  ├────────────────────────────┼──────────────────────┼────────────────────────────────────────┤
  │ Biến `let x`, nhãn `'lbl`  │ Def-site (#C1)       │ Cách ly tuyệt đối với biến trùng tên ở │
  │                            │                      │ nơi gọi; không đọc trộm biến nơi gọi!  │
  ├────────────────────────────┼──────────────────────┼────────────────────────────────────────┤
  │ Mảnh truyền vào `$v:ident` │ Giữ nguyên #C0       │ Mang theo ngữ cảnh gốc của người gọi   │
  │                            │ (Call-site gốc)      │ -> đọc/ghi trực tiếp vào biến nơi gọi! │
  ├────────────────────────────┼──────────────────────┼────────────────────────────────────────┤
  │ Định nghĩa `struct`, `fn`, │ Theo phạm vi nơi gọi │ Thoát ra phạm vi người gọi nếu mở rộng │
  │ `enum`, `trait`, `impl`    │ (Transparent items)  │ ở tầm item (`define_typed_counter!`)!  │
  └────────────────────────────┴──────────────────────┴────────────────────────────────────────┘
```

Nhìn vào sơ đồ trên, ta thấy rõ **hai hệ quả kiến trúc sống còn**:

Thứ nhất, **cái bẫy đánh giá kép (*double-evaluation*) và thứ tự ưu tiên toán tử của macro C bị xóa sổ hoàn toàn nhờ kết hợp mảnh `expr` và biến cục bộ vệ sinh**. Trong C, `#define MAX(a, b) ((a) > (b) ? (a) : (b))` chép nguyên văn đoạn văn bản của `a` và `b` vào cả điều kiện so sánh lẫn hai nhánh trả về. Nếu đối số thứ nhất là biểu thức có tác dụng phụ như `next_packet()` hoặc `i++`, hàm bị gọi **hai lần** ở nhánh thắng. Trong Rust, định nghĩa `safe_max!` ở [code/ch22/src/main.rs](./code/ch22/src/main.rs) bắt từng đối số qua mảnh biểu thức (`expr`), gán một lần duy nhất vào hai biến vệ sinh `let lhs = ...; let rhs = ...;` bên trong khối biểu thức `{{ ... }}`, rồi mới so sánh `if lhs >= rhs { lhs } else { rhs }`. Vì mỗi biểu thức đầu vào chỉ xuất hiện đúng một lần ở vế phải lệnh `let`, tác dụng phụ luôn thực thi **chính xác một lần**; vì `expr` được bọc như một nút AST hoàn chỉnh nên phép toán `1 + 2 * 3` không bao giờ bị đảo thứ tự ưu tiên khi ghép vào ngữ cảnh xung quanh; và vì `lhs`, `rhs` mang nhãn ngữ cảnh `#C1` của macro, người gọi vẫn có thể có biến tên `lhs` và `rhs` ngay tại dòng gọi mà không hề bị che khuất hay thay đổi giá trị.

Thứ hai, **tính vệ sinh của `macro_rules!` là bất đối xứng (*mixed-site hygiene*), không phải vệ sinh toàn phần (*def-site* tuyệt đối)**:
- **Các liên kết cục bộ (`let`, tham số closure, nhãn vòng lặp `'loop_a`) được vệ sinh hóa**: Nếu một macro tự ý viết `secret_key + 1` mà không nhận `secret_key` qua tham số, dù tại nơi gọi có khai báo `let secret_key = 42;`, trình biên dịch `rustc` lập tức chặn lại với mã lỗi `E0425` kèm dòng gợi ý sắc bén: *"an identifier with the same name exists, but is not accessible due to macro hygiene"*. Nói cách khác, Rust chủ đích **cấm** loại macro *"anaphoric"* đọc lén biến cục bộ của người gọi như trong Lisp hay C; muốn đọc hoặc sửa biến của người gọi, tác giả macro **bắt buộc** phải yêu cầu người gọi truyền tường minh tên biến đó qua mảnh `ident` (như `bump_ident!(score, 15)`).
- **Các định nghĩa mục cấp mô-đun (`struct`, `enum`, `trait`, `fn`, trường của `struct`, tên phương thức trong `impl`) lại KHÔNG bị cách ly khỏi người gọi**: Chính nhờ quy tắc này mà một macro như `define_typed_counter!(pub SessionPacketCounter)` mới có thể định nghĩa một kiểu `struct SessionPacketCounter` kèm các phương thức `new`, `bump`, `value`, `updates` để mã nguồn bên ngoài gọi được ngay, trong khi các biến tạm `next_val` và `next_count` nằm bên trong thân hàm `bump` vẫn giữ nhãn `#C1` vô trùng tuyệt đối! Tuy nhiên, mặt trái của tính bất đối xứng này là nếu bạn viết một macro tạo ra một `struct Helper` mang tên **cố định** ngay ở nơi gọi hai lần trong cùng một mô-đun, lần gọi thứ hai sẽ va chạm lỗi trùng tên định nghĩa (`E0428`) trừ phi bạn bọc toàn bộ `struct Helper` và mã sinh ra vào một khối `{ ... }` cục bộ hoặc một mô-đun ẩn có tên truyền vào từ người gọi.

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Quan sát đoạn mã dưới đây (giả sử đặt trong một hàm `main` bình thường) và dự đoán chính xác kết quả biên dịch hoặc giá trị in ra tại các điểm `(1)`, `(2)`, `(3)`:

```rust,ignore
macro_rules! probe_hygiene {
    ($ext:ident) => {{
        let inner = 10;
        let shadow_target = 999;
        $ext += inner;
        shadow_target
    }};
}

macro_rules! sneaky_read {
    () => {
        shadow_target + 1
    };
}

fn demo() {
    let mut counter = 5;
    let shadow_target = 100;
    let ret = probe_hygiene!(counter); // (1)
    println!("{counter} {shadow_target} {ret}"); // (2)
    let bad = sneaky_read!(); // (3)
}
```

- **Phân tích**:
  - **Tại `(1)` và `(2)`**: `probe_hygiene!(counter)` biên dịch thành công và in ra `15 100 999`. Biến `counter` được truyền qua mảnh `ident` nên giữ nguyên ngữ cảnh của hàm `demo`, cho phép macro cộng thêm `inner` (`10`) để cập nhật `counter` từ `5` lên `15`. Ngược lại, `shadow_target` viết trực tiếp bên trong thân macro mang `SyntaxContext` của macro, hoàn toàn tách biệt với `let shadow_target = 100` ở hàm `demo`, nên biến ngoài vẫn giữ nguyên `100` còn giá trị trả về `ret` là `999`.
  - **Tại `(3)`**: Trình biên dịch báo lỗi **`E0425: cannot find value 'shadow_target' in this scope`** kèm gợi ý do tính vệ sinh macro. Mặc dù `shadow_target = 100` tồn tại ngay trên dòng trước đó trong `demo`, định danh `shadow_target` bên trong `sneaky_read!` mang ngữ cảnh định nghĩa của macro nên không thể nhìn thấy biến cục bộ ở nơi gọi.
</details>

---

### 2. Xuất bản Macro Đa Crate, Đường dẫn Tuyệt đối & Bí mật của \$crate

Một trong những cú sốc lớn nhất khi lập trình viên chuyển từ viết `macro_rules!` dùng thử trong `main.rs` sang đóng gói macro vào thư viện (`lib.rs`) để các crate khác sử dụng là lỗi biến mất kiểu dữ liệu và hàm trợ giúp (*name resolution leakage*).

Lý do cốt lõi nằm ở chỗ: **tính vệ sinh trong Rust bảo vệ tên biến cục bộ, nhưng đường dẫn mô-đun tương đối lại phụ thuộc vào cấu trúc phạm vi tại nơi định nghĩa hoặc nơi gọi**. Xét một macro trong crate `ch22` gọi trực tiếp `MetricSink` hay `record_probe(sink, label, val)` hoặc `HashMap::new()`:
- Nếu caller nằm trong một mô-đun khác không `use crate::hygiene::record_probe;` hoặc không `use std::collections::HashMap;`, bản mở rộng macro tại điểm gọi sẽ không tìm thấy tên `record_probe` hay `HashMap` (`E0425` / `E0433`).
- Nguy hiểm hơn nữa là **tấn công bóng mờ (*namespace shadowing*)**: giả sử người gọi viết một `struct MetricSink;` hoặc một hàm `fn record_probe() {}` giả ngay trong phạm vi cục bộ trước khi gọi macro `audited_eval!`. Nếu thân macro viết tên trần `record_probe(...)`, lời gọi sẽ bị chuyển hướng nhầm vào hàm giả của người gọi hoặc báo lỗi sai số tham số!

Giải pháp chuẩn công nghiệp trong Rust 2024 gồm **ba quy tắc vàng**:

| Thành phần cần tham chiếu trong macro xuất bản | Cách viết sai (`❌`) | Cách viết chuẩn (`✅`) | Cơ chế giải quyết của `rustc` |
|---|---|---|---|
| Kiểu / hàm thuộc **chính crate định nghĩa macro** | `record_probe(...)` hoặc `crate::hygiene::record_probe(...)` | **\$crate::hygiene::record_probe(...)** | Biến siêu đặc biệt **\$crate** tự động mở rộng thành `crate` khi gọi trong cùng crate, và thành `::ten_crate` khi gọi từ crate bên ngoài! |
| Kiểu / macro thuộc **thư viện chuẩn `std` / `core`** | `Vec::new()`, `HashMap::new()`, `vec![...]` | `::std::vec::Vec::new()`, `::std::collections::HashMap::new()`, `::std::vec![...]` | Dấu `::` đứng đầu neo đường dẫn thẳng về gốc toàn cục (*extern prelude*), không bao giờ bị `struct Vec;` cục bộ của người gọi che khuất! |
| Mục hỗ trợ riêng của macro (**bẫy `pub`**) | Hàm `fn record_probe` để private rồi gọi qua \$crate | Đánh dấu **`pub fn record_probe`** (có thể kèm `#[doc(hidden)]` nếu không phải API chính thức) | Macro mở rộng ngay tại crate người gọi; nếu hàm trợ giúp là private, crate ngoài không có quyền gọi dù dùng **\$crate**! |

Cần hiểu rõ thêm một đặc thù phạm vi nữa của `macro_rules!`: **quy tắc tầm nhìn theo thứ tự văn bản (*textual scoping*) so với `#[macro_export]`**. Khác với `fn` hay `struct` có thể khai báo ở cuối tệp và được gọi ở đầu tệp (*order-independent*), một `macro_rules!` thông thường không có thuộc tính xuất khẩu chỉ tồn tại từ dòng khai báo trở xuống và biến mất khi ra khỏi mô-đun con đóng kín. Để xuất bản một macro dùng được xuyên suốt toàn bộ crate hoặc ra bên ngoài thư viện:
1. **Dùng nội bộ trong cùng crate**: Đặt macro trước điểm dùng ở gốc crate, hoặc dùng `pub(crate) use ten_macro;` ngay trong mô-đun con để tái xuất lên tầm crate giống hệt như các hàm bình thường (thay thế hoàn toàn thuộc tính `#[macro_use]` kiểu cũ của Rust 2015).
2. **Xuất khẩu công khai cho crate khác (`#[macro_export]`)**: Thuộc tính `#[macro_export]` luôn **nâng (*hoist*)** macro lên ngay **gốc của crate** bất kể bạn viết khối `macro_rules!` đó sâu bên trong mô-đun con nào. Vì vậy, mọi crate khách hàng đều truy cập nó qua `use my_crate::ten_macro;` (hoặc đường dẫn `my_crate::ten_macro!`), và mọi tham chiếu nội bộ bên trong macro đó đều bắt buộc đi qua **\$crate::** và `::std::...`. Hãy chú ý một chi tiết tinh tế ở `Result`, `Option`, `Ok`, `Err`, `Some`, `None`: mặc dù các tên này nằm trong *prelude*, một người gọi vẫn có thể định nghĩa `struct Ok;` ở cục bộ; trong thư viện cấp sản xuất (như `serde` hay `thiserror`), tác giả thường viết đầy đủ `::std::result::Result::Ok(...)` hoặc `::core::option::Option::Some(...)` để đạt mức vô trùng cao nhất.

---

### 3. Đại số Mẫu lặp lại: `*`, `+`, `?`, Lặp Lồng nhau, Lặp Khóa-Khớp & Đếm không Đánh giá

Mỗi khối lặp trong `macro_rules!` tuân theo cấu trúc ngữ pháp bốn phần nghiêm ngặt:

```text
   ┌──── Mở nhóm lặp
   │   ┌──── Khuôn mẫu bắt giữ (chứa một hoặc nhiều metavariable)
   │   │               ┌──── Đóng nhóm lặp
   │   │               │ ┌──── Dấu phân cách tùy chọn (chỉ một thẻ, vd `,` hoặc `;` — KHÔNG dùng với `?`)
   │   │               │ │ ┌──── Toán tử lặp: `*` (0..∞), `+` (1..∞), hoặc `?` (0..1)
   ▼   ▼               ▼ ▼ ▼
   $( $key:expr => $val:expr ) , *
```

Ba toán tử lặp mang ba hợp đồng kiểm chứng khác nhau ngay tại thời điểm phân tích cú pháp macro:
- **Toán tử `*` (0 hoặc nhiều lần)**: Chấp nhận tập rỗng `()`, một phần tử, hoặc nhiều phần tử. Rất linh hoạt nhưng đòi hỏi vế mở rộng phải hợp lệ ngay cả khi danh sách rỗng (ví dụ `::std::vec![]` hay **0 \$( + \$x )\***). Lưu ý bẫy kinh điển của mẫu **0 \$( + \$x )\***: hạt giống `0` mặc định mang kiểu nguyên `{integer}` nên ghim cứng kiểu trả về, khiến macro cộng dồn số thực `f64` rơi vào lỗi `E0277`. Giải pháp thuần đại số kiểu từ [Chương 18](./chuong_18.md) là tách nhánh rỗng hoặc dựa vào `Default::default()` / đầu vào kiểu rõ ràng.
- **Toán tử `+` (1 hoặc nhiều lần)**: Ép **bất biến không rỗng (*non-empty invariant*)** ngay lúc biên dịch. Với macro `non_empty_vec!`, truyền `non_empty_vec![]` sẽ bị `rustc` chặn đứng ngay lập tức thay vì để lọt một `Vec` rỗng ra lúc chạy.
- **Toán tử `?` (0 hoặc 1 lần — tùy chọn)**: Điểm cực kỳ quan trọng mà nhiều tài liệu bỏ sót là **toán tử `?` không bao giờ được phép đi kèm dấu phân cách bên ngoài ngoặc**! Viết **\$( \$auth ),?** là **lỗi cú pháp** (`error: the '?' macro repetition operator does not take a separator`). Dấu `,` tùy chọn ở cuối danh sách luôn phải đặt **vào bên trong cặp ngoặc** thành **\$(,)?** khi đứng sau một vòng lặp `*` hoặc `+` (ví dụ **\$( \$item:expr ),\* \$(,)?**), hoặc đặt ngay sau biến tùy chọn bên trong nhóm `?` như **\$( \$auth, )?**.

#### Quy tắc Độ sâu Lặp & Bẫy Lệch Khóa-Khớp (*Repetition Depth & Zip-Lockstep*)

Trình biên dịch theo dõi **độ sâu lặp (*repetition depth*)** của từng metavariable ở vế trái và đối chiếu nghiêm ngặt với vế phải:
1. **Không được thả trôi biến lặp**: Mọi metavariable bắt bên trong một vòng lặp độ sâu $d$ bắt buộc phải được bung ra bên trong số lượng vòng lặp ít nhất bằng $d$ ở vế phải. Nếu viết **\$( \$x:expr ),\*** ở vế trái nhưng lại dùng trần **\$x** bên ngoài vòng lặp ở vế phải, trình biên dịch lập tức dừng với thông báo: `error: variable 'x' is still repeating at this depth`.
2. **Cho phép phát quảng bá (*broadcast*) biến nông vào vòng sâu**: Ngược lại, một biến đơn lẻ cấp 0 (như **\$prefix:expr**) hoặc cấp 1 hoàn toàn có thể đặt bên trong một vòng lặp lồng sâu hơn để áp dụng cùng một tiền tố lên mọi phần tử con.
3. **Lặp Khóa-Khớp Song song (*Lockstep / Zip Repetition*)**: Khi đặt hai biến lặp cùng cấp đến từ **hai nhóm lặp độc lập** ở vế trái vào **chung một nhóm lặp** ở vế phải — ví dụ `zip_pairs!` nhận hai mảng **[\$( \$k:expr ),\*]** và **[\$( \$v:expr ),\*]** rồi bung thành vector chứa các cặp **(\$k, \$v)** lặp theo toán tử `*` — `rustc` tự động ghép từng cặp phần tử thứ $i$ lại với nhau và kiểm tra độ dài bằng nhau ngay lúc mở rộng! Nếu bên trái có `3` khóa và bên phải chỉ có `2` giá trị, trình biên dịch từ chối ngay tại biên dịch với thông báo chính xác tới từng con số: `error: meta-variable 'k' repeats 3 times, but 'v' repeats 2 times`.
4. **Đặt tùy chọn `?` bên trong vòng lặp `*` mà không dùng `let mut` thừa**: Khi viết DSL bảng định tuyến `route_table!`, mỗi dòng có một trường tùy chọn `auth` dạng **\$( , auth: \$auth:expr )?** lồng bên trong vòng lặp `;` + `*` bên ngoài. Thay vì tạo một biến khả biến `auth_flag = false` rồi gán lại trong khối tùy chọn **\$( auth_flag = \$auth; )?** dễ phát sinh cảnh báo `unused_assignments` khi trường `auth` được điền sẵn, kỹ thuật sạch chuẩn Rust 2024 là bung nhóm tùy chọn đó vào một lát cắt tĩnh một-hoặc-không phần tử: khai báo `let opts: &[bool] = &[` kèm **\$( \$auth, )?** `];` rồi đọc `opts.first().copied().unwrap_or(false)`. Không hề có biến khả biến dư thừa, `rustc` vẫn ép kiểm tra kiểu của **\$auth** là `bool`, và không phát sinh cảnh báo dù bật `-D warnings`.

#### Lặp Lồng nhau, Ma trận Phẳng Liền kề & Bộ đếm Không Đánh giá Lúc chạy

Mẫu lặp lồng nhau hai cấp **\$( [ \$( \$item:expr ),\* \$(,)? ] ),\* \$(,)?** thường được dùng trong sách nhập môn để dựng `Vec<Vec<T>>` (`matrix!`). Tuy nhiên, dưới góc nhìn kỹ nghệ hệ thống và bộ nhớ đệm CPU ([Chương 26](./chuong_26.md)), `Vec<Vec<T>>` có hai nhược điểm lớn: mỗi hàng là một lần cấp phát Heap riêng lẻ dẫn tới truy cập con trỏ rời rạc (*pointer chasing* / trượt bộ nhớ đệm L1), và không có gì đảm bảo các hàng có cùng độ dài (ma trận răng cưa). Trong crate `ch22`, macro `dense_matrix!` kết hợp mẫu lặp lồng nhau hai cấp với `Matrix::from_rows` để kiểm chứng bất biến hình chữ nhật và gộp toàn bộ phần tử thành **một vùng nhớ Heap phẳng liền kề (*row-major*)**:

```text
SO SÁNH BỐ CỤC BỘ NHỚ HEAP: `matrix!` (`Vec<Vec<i32>>`) VS `dense_matrix!` (`Matrix<i32>`)

[A] `matrix![[1, 2, 3], [4, 5, 6]]` — Nhiều vùng nhớ Heap rời rạc + không kiểm hình chữ nhật:
    Stack (24B): [ptr_outer | len=2 | cap=2]
                      │
                      ▼
    Heap Outer:  [ Vec_row0 (24B) ───► Heap Row 0: [ 1 | 2 | 3 ]
                   Vec_row1 (24B) ───► Heap Row 1: [ 4 | 5 | 6 ] ]  (3 lần malloc/free!)

[B] `dense_matrix![[1, 2, 3], [4, 5, 6]]` — Một vùng nhớ phẳng liền kề (Cache-friendly):
    Stack (40B): [ rows=2 | cols=3 | ptr | len=6 | cap=6 ]
                                      │
                                      ▼
    Heap Flat:   [ 1 | 2 | 3 | 4 | 5 | 6 ]   (Chỉ 1 vùng nhớ liên tiếp cho mọi phần tử!)
                 ▲           ▲
                 row 0       row 1  (công thức địa chỉ: `row * cols + col`)

[C] ĐẾM SỐ LƯỢNG BIỂU THỨC KHÔNG ĐÁNH GIÁ (`count_exprs!(f(), f(), f())`):
    Mở rộng: <[usize]>::len(&[
        { let _ = || { let _ = f(); }; 1usize },   // Closure CHỈ KIỂM KIỂU, KHÔNG BAO GIỜ GỌI!
        { let _ = || { let _ = f(); }; 1usize },   // -> f() thực thi ĐÚNG 0 LẦN lúc chạy!
        { let _ = || { let _ = f(); }; 1usize },   // -> LLVM gập mảng hằng thành số nguyên `3`!
    ])
```

Hãy quan sát kỹ cơ chế đếm tại `[C]` ở trên. Trong `non_empty_vec!`, để cấp phát trước đúng dung lượng `Vec::with_capacity(cap)` mà không phải đẩy phần tử thừa hay cấp phát lại nhiều lần trên Heap, ta cần biết trước số lượng đối số `N` **trước khi** khởi tạo `Vec`. Nhưng nếu macro tự tăng biến đếm bằng cách tiêu thụ từng phần tử lặp **\$item** rồi mới `out.push(...)` phía sau thì từng biểu thức **\$item** bị **tiêu thụ hoặc đánh giá hai lần** (lần 1 khi đếm, lần 2 khi đẩy vào vector). Kỹ thuật kinh điển **`count_exprs!`** giải quyết triệt để vấn đề này bằng cách nhốt từng biểu thức **\$e** vào bên trong thân của một `closure` ẩn danh trả về `1usize` mà không bao giờ được gọi:
- Giai đoạn kiểm tra kiểu và trình kiểm tra mượn (*borrow checker*) vẫn duyệt toàn bộ **\$e** như bình thường để bắt lỗi cú pháp hoặc sai kiểu ngay tại chỗ.
- Vì closure không bao giờ được gọi (`()`) và các phần tử đều biến thành hằng `1usize`, bộ tối ưu LLVM loại bỏ hoàn toàn closure rỗng và thu gọn `<[usize]>::len(&[1usize, 1usize, 1usize])` thành đúng hằng số `3` ngay trong mã máy, với **0 lần thực thi tác dụng phụ** của **\$e**!
- Trong khi đó, nếu bạn cần đếm ngay trong ngữ cảnh hằng số biên dịch thuần túy (`const N: usize = ...;`) nơi closure không nắm giữ được biến cục bộ động, macro `count_tts!` dùng quy tắc nội bộ `@one` biến mỗi thẻ `tt` thành `1usize` rồi tính `.len()` của mảng.

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Hãy trả lời ba câu hỏi kỹ thuật sau về lặp trong `macro_rules!`:

1. Tại sao biểu thức đếm `let cap = count_exprs!(tick(), tick(), tick());` cho kết quả `cap == 3` trong khi biến đếm số lần gọi bên trong `tick()` vẫn giữ nguyên bằng `0`? Điều gì xảy ra nếu ta đặt `const N: usize = count_tts!(a (b c) [d e f]);` — giá trị `N` bằng `6` hay bằng `3`?
2. Trong macro `route_table!`, tại sao viết **\$( , auth: \$auth:expr )?** (dấu `,` đứng trong ngoặc) thì hợp lệ, còn viết **\$( auth: \$auth:expr ),?** (dấu `,` đứng ngoài ngoặc trước `?`) lại bị `rustc` từ chối?
3. Điều gì xảy ra khi gọi `zip_pairs!([10, 20, 30] => ["a", "b"])`? Lỗi xuất hiện lúc biên dịch hay lúc chạy?

- **Phân tích**:
  - **Câu 1**: `count_exprs!` bọc mỗi biểu thức `tick()` bên trong một closure không bao giờ được gọi rồi gán phần tử thành `1usize`. Do đó hàm `tick()` chỉ bị phân tích ngữ nghĩa và kiểm tra mượn lúc biên dịch chứ không chạy lúc thực thi, nên số lần gọi vẫn bằng `0` và mảng có độ dài `3`. Với `const N: usize = count_tts!(a (b c) [d e f]);`, giá trị của **`N` bằng `3`** (không phải `6`!), vì trong bộ phân tích thẻ bài của Rust, mọi cặp ngoặc đóng mở hoàn chỉnh `(...)`, `[...]`, `{...}` cùng toàn bộ nội dung bên trong đều được gom thành **duy nhất một Token Tree (`tt`)**!
  - **Câu 2**: Ngữ pháp `macro_rules!` chỉ cho phép ký tự ngăn cách giữa các lần lặp đối với toán tử lặp nhiều lần (`*` và `+`). Toán tử `?` biểu diễn sự xuất hiện tối đa `1` lần nên khái niệm "ngăn cách giữa các lần lặp" vô nghĩa; do đó dấu phẩy đứng trước hoặc đi kèm phần tử tùy chọn phải nằm bên trong cặp ngoặc **\$( ... )?**.
  - **Câu 3**: Lỗi xuất hiện **ngay lúc biên dịch** trong giai đoạn mở rộng macro: `error: meta-variable 'k' repeats 3 times, but 'v' repeats 2 times`.
</details>

---

### 4. Bộ nhai thẻ bài (*TT Muncher*), Quy tắc Nội bộ `@` & Bộ tích lũy Đẩy xuống

Khi ngôn ngữ đặc thù (DSL) có cấu trúc không đồng nhất — ví dụ các bước đường ống `filter(> 0) |> map(* 2) |> map(+ 1) |> take(3)` hoặc chuỗi phép toán tính từ trái sang phải `eval_chain!(10, +, 5, *, 2, -, 6)` — một mẫu lặp đơn thuần không đủ sức rẽ nhánh theo từng từ khóa ở mỗi bước. Ta cần tới mẫu thiết kế mạnh nhất của macro khai báo: **Bộ nhai thẻ bài (*TT Muncher*)**.

Một TT Muncher vận hành theo nguyên lý đệ quy cấu trúc giống hệt thao tác tách `head :: tail` trong lập trình hàm:
1. Nhánh đầu vào công khai đẩy toàn bộ dòng thẻ bài thô vào bộ đệ quy.
2. Ở mỗi tầng đệ quy, các nhánh kiểm tra xem **tiền tố đầu vào** khớp với cú pháp nào (chẳng hạn mẫu `filter(> ...)` theo sau bởi `|>` và phần đuôi **\$(\$rest:tt)+**), tách lấy phần tiền tố đó để xử lý, và gọi đệ quy lại chính mình với phần đuôi **\$(\$rest)+**.
3. **Thứ tự các nhánh quyết định tính đúng đắn**: Các nhánh cụ thể (chứa từ khóa như `filter`, `map`, `take` hoặc toán tử `+`, `-`, `*`, `/`) luôn phải đứng **trước** nhánh bắt tổng quát (**\$tokens:tt**), vì `macro_rules!` thử các nhánh tuần tự từ trên xuống dưới và chọn nhánh đầu tiên khớp được.

#### Vì sao phải dùng Quy tắc Nội bộ `@` và Bộ tích lũy Đẩy xuống (*Push-Down Accumulation*)?

Nhiều lập trình viên mới thử viết TT Muncher để sinh mã chứa danh sách phần tử hoặc thân `struct` thường vấp phải một giới hạn bất di bất dịch của Rust: **mỗi lần mở rộng macro bắt buộc phải cho ra một phần tử AST hoàn chỉnh (một biểu thức trọn vẹn, một câu lệnh trọn vẹn, một mục `item` trọn vẹn)**. Một macro **không thể** mở rộng ở bước 1 thành nửa đầu `vec![ Stage::FilterGt(0),` rồi để bước 2 sinh tiếp nửa sau `Stage::MapMul(2) ]` — dấu ngoặc mở `[` không có ngoặc đóng `]` cân bằng sẽ bị từ chối ngay lập tức!

Để vượt qua bức tường đó, cộng đồng Rust sử dụng cặp kỹ thuật chuẩn mực **Quy tắc Nội bộ (`@tag`) + Bộ tích lũy Đẩy xuống (*Push-Down Accumulator*)**:

```text
LUỒNG THỰC THI `pipeline_ir!(filter(> 0) |> map(* 2) |> take(3))`

Bước 0 (Nhánh công khai):
  Input:  filter(> 0) |> map(* 2) |> take(3)
  Đẩy vào: @munch [ ] ; filter(> 0) |> map(* 2) |> take(3)
                   ▲
                   └── Giỏ gom tích lũy đẩy xuống (Push-down accumulator) ban đầu rỗng!

Bước 1 (Khớp `filter(> $v:expr) |> $($rest:tt)+`):
  Giỏ gom: [ Stage::FilterGt(0) ]
  Đuôi:    map(* 2) |> take(3)
  Gọi:     $crate::pipeline_ir!(@munch [ Stage::FilterGt(0) ] ; map(* 2) |> take(3))

Bước 2 (Khớp `map(* $v:expr) |> $($rest:tt)+`):
  Giỏ gom: [ Stage::FilterGt(0), Stage::MapMul(2) ]
  Đuôi:    take(3)
  Gọi:     $crate::pipeline_ir!(@munch [ Stage::FilterGt(0), Stage::MapMul(2) ] ; take(3))

Bước 3 (Khớp nhánh cuối `take($n:expr)` — không còn `|>` phía sau):
  Giỏ gom: [ Stage::FilterGt(0), Stage::MapMul(2), Stage::Take(3) ]
  Gọi:     $crate::pipeline_ir!(@finish [ Stage::FilterGt(0), Stage::MapMul(2), Stage::Take(3) ])

Bước 4 (Nhánh `@finish` — ĐÚC TOÀN BỘ BIỂU THỨC HOÀN CHỈNH TRONG MỘT LẦN):
  Sinh mã: Pipeline::new(::std::vec![ Stage::FilterGt(0), Stage::MapMul(2), Stage::Take(3) ])
```

Nhìn vào quy trình bốn bước trên, bạn thấy hai lợi ích lớn lao:
- **Không bao giờ rò rỉ macro phụ ra không gian tên người dùng**: Thay vì phải xuất khẩu thêm hai macro phụ tên `pipeline_ir_munch!` và `pipeline_ir_finish!` kèm `#[doc(hidden)]`, ta gom mọi bước nội bộ vào ngay bên trong `pipeline_ir!` bằng các nhãn giả `@munch`, `@finish` (do `@` là thẻ không thể vô tình xuất hiện như một từ khóa DSL thông thường ở đầu lời gọi người dùng, và các nhánh `@...` được đặt trước nhánh bắt tổng quát). Do mọi lời gọi đệ quy đều gọi ngược lại **\$crate::pipeline_ir!(@munch ...)**, người dùng ở crate khác chỉ cần `use ch22::pipeline_ir;` là chạy hoàn hảo mà không lo lỗi thiếu macro phụ (*thay thế triệt để nhu cầu dùng thuộc tính cũ `#[macro_use]` hay `#[local_inner_macros]`*).
- **Chú ý bẫy mất dấu phân cách trong phần đuôi \$(\$rest:tt)\***: Khi viết bộ nhai cho chuỗi cách nhau bằng dấu phẩy như `eval_checked!(10, +, 5, *, 2)`, nếu nhánh đệ quy viết mẫu **\$(, \$rest:tt)\*** rồi chuyển tiếp **\$(\$rest)\*** (quên dấu phẩy), trình biên dịch sẽ tách phần đuôi thành mảng thẻ rồi ghép lại **không có dấu phẩy** (`+, 5` biến thành `+ 5`) khiến tầng đệ quy kế tiếp gãy cú pháp! Cách viết sạch và an toàn nhất là dùng nhóm tùy chọn có đuôi nguyên vẹn — dấu phẩy kết hợp nhóm **\$(\$rest:tt)+** bọc trong **\$( ... )?** — để giữ nguyên 100% toàn bộ phần thẻ bài phía sau mà không tháo rời hay đánh mất bất kỳ dấu phẩy nào ở tầng con!

#### Độ phức tạp Biên dịch Bậc hai $O(N^2)$ & Kỹ thuật Chia lô (`Chunked TT Muncher`)

Dù TT Muncher rất quyền năng, nó mang một chi phí ẩn thường làm nghẽn thời gian biên dịch của các dự án Rust lớn ([Chương 25](./chuong_25.md)):

```text
CHI PHÍ MỞ RỘNG MACRO: NHAI 1 THẺ/NHỊP [O(N^2)] VS CHIA LÔ 8 THẺ/NHỊP [O(N^2 / 8) & GIẢM 8x TẦNG]

[A] TT Muncher 1 thẻ / nhịp (cho N = 160 thẻ bài):
    Tầng 1  : giữ 159 thẻ ở `$rest` ──► sao chép 159 thẻ
    Tầng 2  : giữ 158 thẻ ở `$rest` ──► sao chép 158 thẻ
    ...
    Tầng 128: CHẠM TRẦN `#![recursion_limit = "128"]` ──► BIÊN DỊCH THẤT BẠI!
    Tổng số thẻ sao chép nếu nới giới hạn = 159 + 158 + ... + 1 = N(N-1)/2 = O(N^2)!

[B] Chunked TT Muncher chia lô 8 thẻ (`count_tts_chunked!` trong `ch22`):
    Nhánh 1: ($t1..$t8 $($rest)*) => 8 + count_tts_chunked!($($rest)*)
    Nhánh 2: ($t1..$t4 $($rest)*) => 4 + count_tts_chunked!($($rest)*)
    Nhánh 3: ($t1 $t2  $($rest)*) => 2 + count_tts_chunked!($($rest)*)
    Nhánh 4: ($t1      $($rest)*) => 1 + count_tts_chunked!($($rest)*)
    -> Với N = 160 thẻ bài: chỉ cần ĐÚNG 160 / 8 = 20 tầng đệ quy (< 128 rất xa!)
    -> Tốc độ mở rộng tăng ~8 lần và KHÔNG cần sửa `#![recursion_limit]`!
```

Cần lưu ý nguyên tắc thực dụng: thêm `#![recursion_limit = "512"]` ở đầu tệp gốc crate (`main.rs` hoặc `lib.rs`) chỉ là biện pháp chữa triệu chứng. Nếu một DSL cần xử lý hàng nghìn thẻ bài với quy tắc lồng ghép sâu, hãy áp dụng **chia lô cố định (chunking 4/8/16 thẻ)**, dùng **nhóm lặp \$(\$t:tt)\*** (chỉ tốn $O(N)$ tuyến tính vì trình mở rộng quét một lượt) bất cứ khi nào không cần phân nhánh giữa chừng, hoặc chuyển hẳn sang **Macro thủ tục** ở [Chương 23](./chuong_23.md) nơi bạn viết vòng lặp `for` thuần Rust trong $O(N)$ thực sự.

---

### 5. Các Trường hợp Biên Cú pháp (*Edge Cases*): Tập Theo sau, Bẫy AST Mờ (`NtExpr`) & Thứ tự Mở rộng Ngoài-Vào-Trong

Sau khi nắm vững hygiene, repetition và TT muncher, ba trường hợp biên sau đây phân biệt rõ lập trình viên sử dụng macro thông thường với kỹ sư thiết kế macro cấp thư viện:

#### Trường hợp biên A: Quy tắc Tập Theo sau (*Follow-Set Ambiguity Rules — RFC 550*)

Tại sao `rustc` cấm bạn đặt ký hiệu `|>` hoặc một `ident` đứng ngay sau mảnh **:expr**, nhưng lại cho phép đặt `,` hoặc đặt **:expr** nằm gọn bên trong cặp ngoặc `filter(> ...)`?
Lý do nằm ở **tính ổn định ngữ pháp dài hạn của Rust**. Khi Rust bổ sung cú pháp mới trong các phiên bản sau (ví dụ một toán tử trung tố mới hay từ khóa ngữ cảnh mới), một biểu thức `expr` có thể kéo dài qua thẻ bài kế tiếp nếu phía sau `expr` không phải là ranh giới phân tách rõ ràng. Để tránh tình trạng mã macro cũ bỗng dưng thay đổi cách phân tích khi trình biên dịch nâng cấp, Rust quy định tập thẻ bài được phép đứng **ngay sau** mỗi bộ chỉ định (*follow-set*):
- Sau **`:expr`** và **`:stmt`**: Chỉ được theo sau bởi `=>`, `,`, hoặc `;` (hoặc kết thúc nhóm ngoặc `)`, `]`, `}`).
- Sau **`:ty`** và **`:path`**: Được phép theo sau bởi `{`, `[`, `=>`, `,`, `>`, `=`, `:`, `;`, `|`, `as`, hoặc `where`.
- Sau **`:pat`**: Trước bản Rust 2021 chỉ cho phép `=>`, `,`, `=`, `|`, `if`, `in`; từ Rust 2021+ bổ sung hỗ trợ phân biệt `pat` mới (`pat_param` vs `pat`) để tương thích mẫu `|` hàng đầu.
- Sau **`:ident`**, **`:lifetime`**, và **`:tt`**: Cho phép **mọi thẻ bài bất kỳ** theo sau!

Đây chính là lý do trong crate `ch22`, để sử dụng toán tử đường ống đẹp mắt `|>` giữa các bước của `pipeline_ir!`, ta đặt biểu thức **\$v:expr** vào bên trong cặp ngoặc tròn của mẫu `filter(> ...)` — cặp ngoặc đóng `)` kết thúc biểu thức ngay lập tức, giải phóng hoàn toàn tập theo sau để đặt `|>` thoải mái phía sau dấu `)`.

#### Trường hợp biên B: Bẫy Bọc Mờ Mảnh AST (`NtExpr` vs `tt` Re-parsing)

Đây là trường hợp biên tinh vi nhất trong `macro_rules!`: **Một khi một dãy thẻ bài đã được bắt giữ bằng bộ chỉ định cú pháp cấp cao (như `:expr`, `:ty`, `:stmt`, `:pat`, `:item`, `:block`, `:path`), `rustc` đóng gói toàn bộ kết quả phân tích đó thành một thẻ bài không kết thúc mờ (*opaque non-terminal token* — chẳng hạn `NtExpr`)**. Nếu bạn chuyển tiếp biến siêu hình đó sang một macro thứ hai, macro thứ hai **không thể nhìn xuyên vào bên trong** để khớp các thẻ con hay hằng số nguyên bản nữa!

```text
GIẢI PHẪU BẪY TÁI PHÂN TÍCH MẢNH AST (`forward_as_tt!` VS `forward_as_expr!`)

[1] Gọi `forward_as_tt!(42)`:
    Đầu vào: TokenTree::Literal(42)
      │  (`$t:tt` GIỮ NGUYÊN THẺ THÔ — KHÔNG BỌC AST)
      ▼
    Chuyển tới `classify_token!(TokenTree::Literal(42))`:
      • Nhánh 1: `(+)`   -> không khớp
      • Nhánh 2: `(42)`  -> KHỚP CHÍNH XÁC! ──► Trả về `"forty_two_lit"`

[2] Gọi `forward_as_expr!(42)`:
    Đầu vào: TokenTree::Literal(42)
      │  (`$e:expr` PHÂN TÍCH & BỌC VÀO HỘP KÍN `NtExpr(Literal(42))`)
      ▼
    Chuyển tới `classify_token!(NtExpr(42))`:
      • Nhánh 1: `(+)`   -> hộp kín `NtExpr` ≠ thẻ `+` -> TRƯỢT!
      • Nhánh 2: `(42)`  -> hộp kín `NtExpr` ≠ thẻ `42` -> TRƯỢT!
      • Nhánh 3: `($other:tt)` -> một `NtExpr` vẫn là 1 `tt` tổng quát -> KHỚP! ──► Trả về `"other_tt"`!
```

Hệ quả thực chiến: Khi xây dựng một chuỗi macro phối hợp (ví dụ macro mặt tiền `wrapper!` chuyển tiếp tham số sang một TT Muncher bên dưới để bóc tách từ khóa hoặc ký hiệu toán tử), **hãy truyền qua `:tt` ở mọi trạm trung gian** và chỉ bắt bằng `:expr` / `:ty` ở tầng tiêu thụ cuối cùng khi sinh mã Rust thật sự. Ngoại lệ duy nhất giữ lại khả năng khớp lại là `:ident`, `:lifetime`, và `:tt`.

#### Trường hợp biên C: Thứ tự Mở rộng Ngoài-Vào-Trong (*Outside-In Macro Expansion*)

Với hàm thông thường `f(g(x))`, đối số bên trong `g(x)` luôn chạy **trước** rồi mới truyền kết quả vào `f`. Với macro, trật tự bị **đảo ngược hoàn toàn — mở rộng từ ngoài vào trong**: macro bao ngoài nhận toàn bộ văn bản lời gọi của macro bên trong dưới dạng thẻ bài thô trước khi macro bên trong kịp mở rộng! Do đó:
- `stringify!(concat!("a", "b"))` không trả về `"ab"`, mà trả về nguyên văn `"concat!(\"a\", \"b\")"`, vì `stringify!` là macro tích hợp mở rộng ở lớp ngoài trước và chuyển thẳng dòng thẻ chưa bung thành chuỗi.
- Ngược lại, các macro tích hợp đặc biệt như `concat!`, `env!`, `include_str!` có cơ chế mở rộng lồng nhau riêng (*eager expansion*) chỉ đối với những hằng chuỗi sinh từ một số macro built-in nhất định — còn với `macro_rules!` do người dùng tự viết, mọi macro con truyền vào qua `:expr` hay `:tt` đều chưa được mở rộng tại thời điểm macro cha khớp mẫu.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Dự đoán kết quả biên dịch hoặc giá trị trả về của ba tình huống trường hợp biên dưới đây:

```rust,ignore
macro_rules! is_zero { (0) => { true }; ($x:tt) => { false }; }
macro_rules! wrap_expr { ($e:expr) => { is_zero!($e) }; }

macro_rules! split_pair { ($a:expr => $b:expr) => { ($a, $b) }; }
macro_rules! bad_pair { ($a:expr -> $b:expr) => { ($a, $b) }; }

macro_rules! two { () => { "2" }; }
```

1. Biểu thức `wrap_expr!(0)` trả về `true` hay `false`?
2. Giữa `split_pair!` và `bad_pair!`, macro nào biên dịch hợp lệ và macro nào bị từ chối?
3. Biểu thức `stringify!(two!())` trả về `"\"2\""` hay `"two!()"`?

- **Phân tích**:
  - **Câu 1**: Trả về **`false`**. Khi `wrap_expr!(0)` bắt đối số bằng mảnh **:expr**, số `0` bị bọc thành nút AST mờ `NtExpr(0)`. Khi truyền vào `is_zero!`, nhánh `(0)` đòi hỏi thẻ hằng nguyên bản `0` nên bị trượt, và `NtExpr(0)` rơi xuống nhánh bắt tổng quát của `is_zero!` (nhánh nhận mảnh `:tt`) để trả về `false`. Nếu đổi `wrap_expr!` sang nhận `:tt` thì kết quả mới là `true`.
  - **Câu 2**: **`split_pair!` hợp lệ**, còn **`bad_pair!` bị từ chối ngay khi định nghĩa macro** vì thẻ `->` (gồm `-` và `>`) không nằm trong tập theo sau (*follow-set*) được phép sau mảnh `:expr` (chỉ có `=>`, `,`, `;` là hợp lệ).
  - **Câu 3**: Trả về **`"two!()"`**. Do macro mở rộng theo thứ tự ngoài-vào-trong, `stringify!` chạy trước và biến toàn bộ thẻ bài thô bên trong nó (`two`, `!`, `()`) thành chuỗi chữ ngay lập tức trước khi `two!` có cơ hội mở rộng.
</details>

---

### 6. Đối chiếu Liên Ngôn Ngữ (`C/C++` vs `Python/JS/Go` vs `Rust 2024`) & Chuẩn mực *Effective Rust*

Bảng dưới đây đối chiếu trực tiếp cơ chế vệ sinh, lặp lại và mở rộng lúc biên dịch giữa **C/C++**, nhóm **Python / JavaScript / Go** và **Rust 2024**:

| Tiêu chí kỹ thuật | `C / C++` | `Python / JavaScript / Go` | `Rust 2024` |
|---|---|---|---|
| **Tính vệ sinh tên biến (*Hygiene*)** | C `#define` là thay thế văn bản mù hoàn toàn (0% vệ sinh), dễ đè biến `tmp`; C++ phải tránh bằng hàm `inline` / `template` hoặc hack `__UNIQUE_ID` | Python/JS không có macro biên dịch (dùng hàm động/closure nên có lexical scope); Go không có macro, dùng `go generate` sinh mã trước | **Mixed-site hygiene** qua `SyntaxContext`: tự động cách ly biến cục bộ `let` và nhãn vòng lặp, đồng thời cho phép `ident` và item công khai hiển thị đúng ngữ cảnh |
| **An toàn đối số & Thứ tự ưu tiên** | Dễ đánh giá kép (`MAX(i++, j)`) và vỡ thứ tự toán tử (`SQR(1+2)` -> `1+2*1+2`) nếu thiếu ngoặc và extension GCC `typeof` | Đánh giá đối số theo giá trị trước khi vào hàm lúc chạy; tốn chi phí gọi hàm hoặc không sinh được cú pháp mới | Bắt qua mảnh `expr` giữ trọn cây biểu thức an toàn thứ tự; gán `let v = ...;` một lần đảm bảo thực thi **đúng 1 lần** với **0** chi phí trừu tượng |
| **Lặp lại & Tạo DSL lúc biên dịch** | C dùng X-Macros thô sơ hoặc `VA_ARGS` giới hạn; C++ dùng *variadic templates* và fold expressions nhưng không biến đổi cú pháp tự do | Python dùng *decorator*/metaclass lúc chạy; JS phải dùng công cụ ngoài như Babel AST plugin; Go dựa vào `text/template` + `go generate` | Hỗ trợ nguyên bản đại số lặp `*`, `+`, `?`, lặp lồng nhau đa cấp, lặp khóa-khớp song song và TT Muncher tạo DSL ngay trong `rustc` |
| **Phân giải đường dẫn liên mô-đun** | Phụ thuộc `#include` và thứ tự nạp header toàn cục dễ xung đột tên | Python/JS tra cứu không gian tên lúc chạy hoặc đóng gói bundler; Go gắn chặt gói qua `import` | Dùng tiền tố **\$crate::** và đường dẫn gốc **`::std::`** bảo đảm macro xuất bản không bao giờ bị bóng mờ bởi kiểu trùng tên tại nơi gọi |
| **Độ phức tạp & Kiểm soát giới hạn** | C++ *template recursion* có ngưỡng `-ftemplate-depth` và dễ sinh lỗi dài hàng trang | Không có tầng mở rộng macro lúc biên dịch (trừ công cụ ngoài) | Ngưỡng mặc định `#![recursion_limit = "128"]`; kiểm soát chi phí bậc hai $O(N^2)$ bằng chunking hoặc chuyển sang proc macro ([Chương 23](./chuong_23.md)) |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Đánh giá lặp biểu thức đầu vào bên trong macro điều kiện hoặc định dạng**:
   - ❌ **Đối mẫu**: Viết thẳng điều kiện lặp lại hai lần cùng một tham số biểu thức (`if a >= b { a } else { b }` thay trực tiếp trên token đầu vào) khiến biểu thức có tác dụng phụ (như `queue.pop()`, đếm gói tin) chạy **hai lần** ở nhánh thắng, gây sai lệch trạng thái hệ thống.
   - ✅ **Chuẩn mực**: Luôn gán mỗi đối số `:expr` vào một biến cục bộ vệ sinh đúng một lần (`let lhs = ...; let rhs = ...;`) rồi mới thực hiện nhánh rẽ hoặc phép toán trên hai biến đó.
2. **Dùng tên trần (`HashMap`, `Vec`, tên hàm nội bộ) trong macro `#[macro_export]`**:
   - ❌ **Đối mẫu**: Viết `let mut s = MetricSink::new();` hoặc `record_probe(...)` bên trong macro xuất bản, khiến người gọi ở crate khác bị lỗi `E0433` hoặc bị ghi đè nếu người gọi lỡ có một kiểu cùng tên.
   - ✅ **Chuẩn mực**: Luôn định vị mọi mục của thư viện mình bằng tiền tố **\$crate::module::Item** và mọi mục thư viện chuẩn bằng đường dẫn neo gốc **`::std::...`** (hoặc **`::core::...`**).
3. **Xuất khẩu công khai hàng loạt macro phụ trợ nội bộ**:
   - ❌ **Đối mẫu**: Định nghĩa `#[macro_export] #[doc(hidden)] macro_rules! __my_dsl_step_1` làm phình không gian tên crate và bắt buộc người dùng nhập ẩn các macro phụ.
   - ✅ **Chuẩn mực**: Gom toàn bộ các bước phân tích đệ quy vào chung một macro duy nhất bằng **nhánh nội bộ `@munch` / `@finish`** gọi lại qua **\$crate::ten_macro!(@munch ...)** kết hợp **bộ tích lũy đẩy xuống dạng danh sách `[ ... ]`**.
4. **Cứ chạm trần đệ quy là tăng vọt `#![recursion_limit = "4096"]` cho TT Muncher 1 thẻ**:
   - ❌ **Đối mẫu**: Giữ TT Muncher gặm đúng `1` thẻ mỗi nhịp rồi nâng ngưỡng đệ quy lên hàng nghìn tầng, khiến `rustc` tốn thời gian $O(N^2)$ và bộ nhớ khổng lồ mỗi khi biên dịch tăng dần.
   - ✅ **Chuẩn mực**: Ưu tiên nhóm lặp tuyến tính qua mảnh `:tt` với toán tử `*` khi không cần phân nhánh giữa chừng; nếu bắt buộc dùng TT Muncher, hãy **chia lô 4–8 thẻ** ở các nhánh đầu tiên (`count_tts_chunked!`) hoặc nâng cấp sang Macro thủ tục ([Chương 23](./chuong_23.md)) cho DSL cỡ lớn.
5. **Chuyển tiếp `:expr` vào một macro khớp mẫu khác và đặt dấu tùy chọn sai vị trí**:
   - ❌ **Đối mẫu**: Bắt đầu vào qua `:expr` rồi chuyển tiếp sang một macro khác để khớp hằng số `42` hay toán tử `+`, hoặc viết dấu phân cách nằm bên ngoài nhóm `?` gây lỗi phân tích lặp.
   - ✅ **Chuẩn mực**: Giữ thẻ thô ở mọi lớp trung gian bằng `:tt` (hoặc đặt `:expr` trong nhóm `(...)` để mở rộng tập theo sau), và luôn đưa dấu phẩy tùy chọn vào bên trong **\$(,)?** hoặc **\$( \$auth, )?**.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Hãy tự chạy tuần tự 5 thí nghiệm độc lập dưới đây để quan sát trực diện từng cơ chế cốt lõi — từ `SyntaxContext`, đường dẫn **\$crate::**, bộ đếm không đánh giá, bộ tích lũy đẩy xuống cho tới bẫy `NtExpr` và kỹ thuật chia lô — trước khi khảo sát kiến trúc đầy đủ của crate `ch22`:

### Thí nghiệm 1: `SyntaxContext`, Sửa Đánh giá Kép & Bất đối xứng `ident` vs Biến cục bộ

```rust
macro_rules! safe_max_lab {
    ($a:expr, $b:expr $(,)?) => {{
        let lhs = $a;
        let rhs = $b;
        if lhs >= rhs { lhs } else { rhs }
    }};
}

macro_rules! make_gauge {
    ($name:ident) => {
        struct $name {
            val: i64,
        }
        impl $name {
            fn new(v: i64) -> Self {
                Self { val: v }
            }
            fn add_capped(&mut self, delta: i64, cap: i64) -> i64 {
                let candidate = self.val + delta;
                self.val = if candidate > cap { cap } else { candidate };
                self.val
            }
        }
    };
}

fn main() {
    // 1. Biến `lhs`, `rhs`, `candidate` tại nơi gọi không hề va chạm với biến bên trong macro
    let lhs = 999;
    let rhs = 888;
    let candidate = -500;
    let mut hits = 0usize;
    let mut next_sample = || {
        hits += 1;
        42
    };

    let best = safe_max_lab!(next_sample(), 10 + 5);
    assert_eq!(best, 42);
    assert_eq!(hits, 1); // Chỉ đánh giá ĐÚNG 1 LẦN, không bị đánh giá kép như macro C!
    assert_eq!((lhs, rhs, candidate), (999, 888, -500));

    // 2. Bất đối xứng hygiene: `struct CpuGauge` thoát ra phạm vi gọi để sử dụng trực tiếp
    make_gauge!(CpuGauge);
    let mut g = CpuGauge::new(70);
    assert_eq!(g.add_capped(50, 100), 100);
    println!("Thí nghiệm 1 đạt chuẩn: best={best}, hits={hits}, gauge={}", g.val);
}
```

### Thí nghiệm 2: Bảo vệ Đường dẫn Đa Phạm vi bằng \$crate:: và `::std::` dưới Bóng mờ (*Shadowing*)

```rust
pub mod engine_core {
    pub fn normalize(raw: i64) -> i64 {
        raw.clamp(0, 100)
    }
}

#[macro_export]
macro_rules! safe_normalize_map {
    ( $( $k:expr => $v:expr ),* $(,)? ) => {{
        let mut out = ::std::collections::BTreeMap::new();
        $(
            out.insert($k, $crate::engine_core::normalize($v));
        )*
        out
    }};
}

mod shadowed_caller {
    // Người gọi vô tình định nghĩa các tên trùng hệt `BTreeMap` và `normalize`!
    struct BTreeMap;
    fn normalize(_x: i64) -> i64 {
        -999
    }

    pub fn run_test() {
        let _keep_unused = (BTreeMap, normalize(0));
        let scores = super::safe_normalize_map! {
            "cpu" => 150,
            "mem" => -10,
            "disk" => 65,
        };
        assert_eq!(scores.get("cpu"), Some(&100));
        assert_eq!(scores.get("mem"), Some(&0));
        assert_eq!(scores.get("disk"), Some(&65));
    }
}

fn main() {
    shadowed_caller::run_test();
    println!("Thí nghiệm 2 đạt chuẩn: `$crate::` và `::std::` miễn nhiễm hoàn toàn trước shadowing!");
}
```

### Thí nghiệm 3: Đại số Lặp `*`, `+`, `?`, Lặp Khóa-Khớp & Đếm Không Đánh giá

```rust
macro_rules! count_zero_eval {
    ($( $e:expr ),* $(,)?) => {
        <[usize]>::len(&[ $( { let _ = || { let _ = $e; }; 1usize } ),* ])
    };
}

macro_rules! build_policy_list {
    ($( $name:literal => weight: $w:expr $( , critical: $crit:expr )? );+ $(;)?) => {{
        let cap = count_zero_eval!($( $w ),+);
        let mut policies = Vec::with_capacity(cap);
        $(
            let flags: &[bool] = &[ $( $crit, )? ];
            let is_critical = flags.first().copied().unwrap_or(false);
            policies.push(($name, $w, is_critical));
        )+
        policies
    }};
}

macro_rules! lockstep_zip {
    ([ $( $a:expr ),* $(,)? ] , [ $( $b:expr ),* $(,)? ]) => {
        vec![ $( ($a, $b) ),* ]
    };
}

fn main() {
    // 1. Đếm không đánh giá: đóng vai trò tính capacity trước mà không chạy closure
    let mut counter = 0;
    let mut bump = || {
        counter += 1;
        10
    };
    let n = count_zero_eval!(bump(), bump(), bump(),);
    assert_eq!(n, 3);
    assert_eq!(counter, 0);

    // 2. Toán tử `+` ép ít nhất 1 mục + `?` tùy chọn không cần `let mut`
    let list = build_policy_list! {
        "auth"  => weight: 10, critical: true;
        "cache" => weight: 4;
    };
    assert_eq!(list, vec![("auth", 10, true), ("cache", 4, false)]);

    // 3. Lặp khóa-khớp song song
    let paired = lockstep_zip!([100, 200], ["OK", "CREATED"]);
    assert_eq!(paired, vec![(100, "OK"), (200, "CREATED")]);
    println!("Thí nghiệm 3 đạt chuẩn: count={n}, calls={counter}, policies={list:?}");
}
```

### Thí nghiệm 4: TT Muncher với Quy tắc Nội bộ `@` & Bộ tích lũy Đẩy xuống

```rust
#[derive(Debug, PartialEq)]
enum Op {
    Add(i32),
    Scale(i32),
    ClampMax(i32),
}

macro_rules! compile_ops {
    () => { Vec::<Op>::new() };
    (@emit [ $($acc:expr),* ]) => {
        vec![ $($acc),* ]
    };
    (@munch [ $($acc:expr),* ] ; add($v:expr) -> $($rest:tt)+) => {
        compile_ops!(@munch [ $($acc,)* Op::Add($v) ] ; $($rest)+)
    };
    (@munch [ $($acc:expr),* ] ; add($v:expr)) => {
        compile_ops!(@emit [ $($acc,)* Op::Add($v) ])
    };
    (@munch [ $($acc:expr),* ] ; scale($v:expr) -> $($rest:tt)+) => {
        compile_ops!(@munch [ $($acc,)* Op::Scale($v) ] ; $($rest)+)
    };
    (@munch [ $($acc:expr),* ] ; scale($v:expr)) => {
        compile_ops!(@emit [ $($acc,)* Op::Scale($v) ])
    };
    (@munch [ $($acc:expr),* ] ; clamp($v:expr) -> $($rest:tt)+) => {
        compile_ops!(@munch [ $($acc,)* Op::ClampMax($v) ] ; $($rest)+)
    };
    (@munch [ $($acc:expr),* ] ; clamp($v:expr)) => {
        compile_ops!(@emit [ $($acc,)* Op::ClampMax($v) ])
    };
    ( $($tokens:tt)+ ) => {
        compile_ops!(@munch [] ; $($tokens)+)
    };
}

fn main() {
    let ops = compile_ops!(add(5) -> scale(3) -> clamp(20));
    assert_eq!(ops, vec![Op::Add(5), Op::Scale(3), Op::ClampMax(20)]);

    let mut acc = 4;
    for op in &ops {
        acc = match *op {
            Op::Add(v) => acc + v,
            Op::Scale(k) => acc * k,
            Op::ClampMax(m) => acc.min(m),
        };
    }
    assert_eq!(acc, 20); // (4 + 5) * 3 = 27 -> clamp(20) = 20
    println!("Thí nghiệm 4 đạt chuẩn: ops={ops:?}, result={acc}");
}
```

### Thí nghiệm 5: Bẫy Nút AST Mờ (`NtExpr` vs `tt`), Thứ tự Mở rộng & Chia lô 8 Thẻ

```rust
macro_rules! detect_literal {
    (42) => { "raw_42" };
    ($other:tt) => { "opaque_or_other" };
}

macro_rules! pass_tt {
    ($t:tt) => { detect_literal!($t) };
}

macro_rules! pass_expr {
    ($e:expr) => { detect_literal!($e) };
}

macro_rules! chunked_8 {
    () => { 0usize };
    ($a:tt $b:tt $c:tt $d:tt $e:tt $f:tt $g:tt $h:tt $($rest:tt)*) => {
        8usize + chunked_8!($($rest)*)
    };
    ($a:tt $b:tt $c:tt $d:tt $($rest:tt)*) => {
        4usize + chunked_8!($($rest)*)
    };
    ($a:tt $b:tt $($rest:tt)*) => {
        2usize + chunked_8!($($rest)*)
    };
    ($a:tt $($rest:tt)*) => {
        1usize + chunked_8!($($rest)*)
    };
}

fn main() {
    // 1. `:tt` giữ thẻ thô, `:expr` bọc thành NtExpr mờ không khớp lại được hằng 42
    assert_eq!(pass_tt!(42), "raw_42");
    assert_eq!(pass_expr!(42), "opaque_or_other");

    // 2. Mở rộng ngoài-vào-trong: stringify! nuốt nguyên văn lời gọi concat!
    assert_eq!(stringify!(concat!("a", "b")), "concat!(\"a\", \"b\")");

    // 3. Nhóm ngoặc đóng mở chỉ tính là 1 `tt`, chia lô 8 thẻ đếm nhanh 25 thẻ trong 4 bước
    let n = chunked_8!(
        x x x x x x x x
        x x x x x x x x
        x x x x x x x x
        (grouped 1 2 3)
    );
    assert_eq!(n, 25);
    println!("Thí nghiệm 5 đạt chuẩn: tt={}, expr={}, chunked={n}", pass_tt!(42), pass_expr!(42));
}
```

> **Crate thực hành hoàn chỉnh (`code/ch22/src/main.rs`)**: Dự án chạy tất định ngoại tuyến thuần `std` (Rust 2024) với `#![forbid(unsafe_code)]`, `0` thuộc tính `#[allow(dead_code)]`, phân tách ba mô-đun (`hygiene`, `repetitions`, `muncher`), `14` macro xuất bản và **23 unit tests** kiểm chứng cả bất biến bộ nhớ phẳng, độ sâu lặp, chia lô đệ quy lẫn bẫy nút AST mờ. Chạy `cd code && cargo run -p ch22` và `cd code && cargo test -p ch22` để kiểm chứng toàn bộ.

### Giải phẫu Kiến trúc Crate `ch22` & Bất biến Cần Kiểm chứng

Toàn bộ mã nguồn trong [code/ch22/src/main.rs](./code/ch22/src/main.rs) được tổ chức thành ba mô-đun chuyên biệt cùng các macro xuất bản tại gốc crate:

1. **Mô-đun `hygiene` & các macro vệ sinh (`internal_calc!`, `audited_eval!`, `safe_max!`, `define_typed_counter!`, `bump_ident!`)**:
   - Đóng gói `AuditRecord`, `MetricSink` và hàm `record_probe` dùng để kiểm chứng macro đa crate tất định không phụ thuộc đồng hồ hệ thống.
   - `audited_eval!` dùng **\$crate::hygiene::MetricSink** và **\$crate::hygiene::record_probe** để vượt qua kịch bản người gọi tự định nghĩa một `struct MetricSink;` và `fn record_probe() {}` giả làm bóng mờ tên cục bộ (`hygiene_audited_eval_resolves_crate_paths_even_when_shadowed`), đồng thời đảm bảo biểu thức đầu vào chỉ thực thi đúng một lần (`hygiene_audited_eval_single_evaluation_and_sink_record`).
   - `safe_max!` loại bỏ triệt để đánh giá kép và đụng độ biến tạm `lhs`/`rhs` (`hygiene_safe_max_evaluates_each_argument_strictly_once`, `hygiene_safe_max_preserves_operator_precedence_and_caller_locals`).
   - `define_typed_counter!` và `bump_ident!` minh họa ranh giới bất đối xứng của tính vệ sinh giữa tên kiểu thoát ra phạm vi gọi, biến cục bộ bên trong phương thức giữ kín, và biến caller chỉ sửa được khi truyền tường minh qua `ident` (`hygiene_asymmetry_ident_creates_accessible_struct_with_isolated_internals`, `hygiene_explicit_ident_opt_in_reads_and_updates_caller_binding`).
2. **Mô-đun `repetitions` & các macro lặp (`matrix!`, `dense_matrix!`, `non_empty_vec!`, `count_exprs!`, `count_tts!`, `zip_pairs!`, `route_table!`)**:
   - Cung cấp cấu trúc `Matrix<T>` lưu trữ phẳng liên tiếp (*row-major*) kèm kiểu lỗi `MatrixError` (`EmptyMatrix`, `EmptyRow`, `RaggedRow`, `OutOfBounds`), phương thức `from_rows`, `get`, `try_get`, `row`, `transpose` và `map`.
   - Kiểm chứng tính vuông vắn của lưới 2D (`repetitions_dense_matrix_builds_contiguous_row_major_layout`, `repetitions_dense_matrix_rejects_empty_and_ragged_rows`, `repetitions_dense_matrix_transpose_and_map_invariants`), đảm bảo bất biến không rỗng qua `+` (`repetitions_non_empty_vec_requires_at_least_one_and_preserves_order`) và đếm biểu thức không tác dụng phụ (`repetitions_count_exprs_counts_at_compile_time_without_evaluating`).
   - Dựng bảng định tuyến HTTP bất biến `RouteTable` + `HttpMethod` + `RouteEntry` bằng `route_table!` kiểm tra phương thức ngay lúc biên dịch qua nhánh `@method` và hỗ trợ trường tùy chọn `auth` qua **\$( , auth: \$auth:expr )?** mà không tạo biến khả biến thừa (`repetitions_route_table_handles_optional_auth_flag`), cùng phép ghép khóa-khớp song song `zip_pairs!` (`repetitions_zip_pairs_matches_equal_length_sequences`).
3. **Mô-đun `muncher` & bộ máy TT Muncher (`eval_chain!`, `eval_checked!`, `pipeline_ir!`, `count_tts_chunked!`, `classify_token!`, `forward_as_tt!`, `forward_as_expr!`)**:
   - Bên cạnh `eval_chain!` tính từ trái sang phải (`muncher_eval_chain_is_strictly_left_to_right`), `eval_checked!` sử dụng quy tắc nội bộ `@step` và giữ nguyên phần đuôi dấu phẩy qua nhóm tùy chọn để phát hiện chính xác `EvalError::Overflow` và `EvalError::DivisionByZero` (`muncher_eval_checked_detects_overflow_and_div_by_zero`).
   - `pipeline_ir!` biên dịch DSL đường ống `filter(> v) |> map(* k) |> take(n)` thành `Pipeline` gồm các `Stage` bằng cặp nhánh nội bộ `@munch`/`@finish` và bộ tích lũy đẩy xuống, vượt qua quy tắc *follow-set* nhờ bọc biểu thức trong cặp ngoặc `(...)` (`muncher_pipeline_ir_compiles_and_executes_stages`, `muncher_pipeline_ir_handles_empty_and_single_stage`, `muncher_pipeline_ir_truncates_safely_when_take_exceeds_length`).
   - `count_tts_chunked!` gặm 8 thẻ một nhịp giúp đếm trọn `160` thẻ bài chỉ trong `20` tầng đệ quy dưới ngưỡng mặc định `128` (`muncher_chunked_tt_counter_handles_160_tokens_under_default_limit`), trong khi cặp `forward_as_tt!` vs `forward_as_expr!` và `const` `count_tts!` kiểm chứng trực diện sự khác biệt giữa thẻ thô `tt`, nhóm ngoặc đóng mở và nút AST mờ `NtExpr` (`edge_case_ast_expr_fragment_is_opaque_to_downstream_matchers`, `edge_case_nested_group_delimiters_and_const_count_tts`).

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Các lỗi liên quan tới macro trong `rustc` chia làm **hai pha riêng biệt**: các lỗi giải quyết tên/kiểu (`E0425`, `E0433`, `E0423`, `E0277`, `E0308`) phát sinh trên mã đã mở rộng, và các lỗi cấu trúc mở rộng (không mang mã `E0xxx`) phát sinh ngay khi bộ phân tích macro khớp mẫu:

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục nhanh |
|---|---|---|---|
| **E0425** | `cannot find value 'secret_key' in this scope` (kèm gợi ý `not accessible due to macro hygiene`) | Biến viết trần bên trong thân macro mang `SyntaxContext` của nơi định nghĩa nên bị cô lập, không thể đọc biến cục bộ cùng tên ở nơi gọi. | Yêu cầu người gọi truyền tường minh biến vào qua mảnh `ident`, hoặc tách phần dữ liệu cần thiết thành tham số biểu thức `expr`. |
| **E0433** | `cannot find type 'HashMap' in this scope` (hoặc `use of undeclared crate or module`) | Macro xuất bản tham chiếu kiểu thư viện chuẩn hoặc hàm trợ giúp nội bộ bằng tên rút gọn thay vì đường dẫn neo gốc. | Dùng **\$crate::module::Item** cho mục nội bộ crate mình và `::std::...` (hoặc `::core::...`) cho mục thư viện chuẩn. |
| **E0423** | `cannot find function 'unprefixed_map' in this scope` (`a macro named ... exists in another namespace`) | Gọi macro giống như gọi hàm bình thường nhưng thiếu dấu chấm than `!` (hoặc quên dấu ngoặc đúng kiểu). | Thêm dấu `!` ngay sau tên macro: `unprefixed_map!()`. |
| **E0277** | `cannot add 'f64' to '{integer}'` | Dùng hạt giống số nguyên `0` trong phép lặp **0 \$( + \$x )\*** làm kiểu trái bị ghim cứng vào `{integer}`, từ chối danh sách số thực `f64`. | Tách riêng nhánh 1 phần tử trở lên (**\$first:expr \$(, \$rest:expr)\***) để lấy phần tử đầu làm khởi điểm, hoặc dùng `Default::default()`. |
| **E0308** | `expected 'i32', found '()'` | Thân macro kết thúc bằng dấu chấm phẩy `;` bên trong khối `{{ ... }}` khiến biểu thức bung ra có kiểu đơn vị `()` thay vì giá trị trả về. | Bỏ dấu `;` ở biểu thức cuối cùng bên trong `{{ ... }}`, hoặc đặt rõ tên biến trả về ở dòng cuối khối. |
| **Pha mở rộng** (không mã) | `variable 'x' is still repeating at this depth` / `meta-variable 'k' repeats 3 times, but 'v' repeats 2 times` / `not allowed after 'expr' fragments` / `recursion limit reached` | Thả trôi biến lặp ra ngoài nhóm bung lặp; lệch độ dài khi lặp khóa-khớp song song; đặt thẻ sai *follow-set* sau `:expr`; hoặc TT Muncher vượt quá `128` tầng đệ quy. | Bọc biến lặp vào khối lặp tương ứng; cân bằng độ dài hai vế; dùng `,`/`;`/`=>` hoặc bọc `(...)` quanh `:expr`; và chia lô 4–8 thẻ mỗi bước đệ quy. |

### Chẩn đoán Thực tế từ `rustc`: Năm Mã Lỗi `E0xxx` & Lỗi Pha Mở rộng Macro

Đoạn mã cố ý gây lỗi dưới đây hội tụ đồng thời cả năm mã `E0425`, `E0433`, `E0423`, `E0277`, `E0308`:

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (minh họa 5 mã lỗi E0xxx với macro):
macro_rules! capture_secret {
    () => {
        secret_key + 1
    };
}

macro_rules! unprefixed_map {
    () => {
        HashMap::<&str, i32>::new()
    };
}

macro_rules! pinned_sum {
    ($( $x:expr ),*) => {
        0 $( + $x )*
    };
}

macro_rules! unit_instead_of_i32 {
    ($v:expr) => {{
        let _tmp = $v;
    }};
}

pub fn trigger_e0_errors() {
    let secret_key = 42;
    let _ = capture_secret!();
    let _ = unprefixed_map!();
    let _ = unprefixed_map();
    let _ = pinned_sum!(1.5_f64, 2.5_f64);
    let _x: i32 = unit_instead_of_i32!(10);
}
```

Đầu ra chẩn đoán thực tế từ `rustc` (Rust 2024):

```text
error[E0425]: cannot find value `secret_key` in this scope
  --> <anon>:3:9
   |
 1 | macro_rules! capture_secret {
 2 |     () => {
 3 |         secret_key + 1
   |         ^^^^^^^^^^ not found in this scope
...
27 |     let _ = capture_secret!();
   |             ----------------- in this macro invocation
   |
help: an identifier with the same name exists, but is not accessible due to macro hygiene
  --> <anon>:26:9
   |
26 |     let secret_key = 42;
   |         ^^^^^^^^^^

error[E0433]: cannot find type `HashMap` in this scope
  --> <anon>:9:9
   |
 7 | macro_rules! unprefixed_map {
 8 |     () => {
 9 |         HashMap::<&str, i32>::new()
   |         ^^^^^^^ use of undeclared type `HashMap`
...
28 |     let _ = unprefixed_map!();
   |             ----------------- in this macro invocation
   |
help: consider importing this struct
   |
 1 + use std::collections::HashMap;
   |

error[E0423]: cannot find function `unprefixed_map` in this scope
  --> <anon>:29:13
   |
29 |     let _ = unprefixed_map();
   |             ^^^^^^^^^^^^^^ not found in this scope
   |
   = note: a macro named `unprefixed_map` exists in another namespace
help: use `!` to invoke the macro
   |
29 |     let _ = unprefixed_map!();
   |                           +

error[E0277]: cannot add `f64` to `{integer}`
   --> <anon>:15:14
    |
 13 | / macro_rules! pinned_sum {
 14 | |     ($( $x:expr ),*) => {
 15 | |         0 $( + $x )*
    | |         -    ^ no implementation for `{integer} + f64`
 16 | |     };
 17 | | }
    | |_- this error originates in the macro `pinned_sum`
...
 30 |       let _ = pinned_sum!(1.5_f64, 2.5_f64);
    |               ----------------------------- in this macro invocation

error[E0308]: mismatched types
  --> <anon>:20:19
   |
 19 |   macro_rules! unit_instead_of_i32 {
 20 |       ($v:expr) => {{
    |  ___________________^
 21 | |         let _tmp = $v;
 22 | |     }};
    | |_____^ expected `i32`, found `()`
...
 31 |       let _x: i32 = unit_instead_of_i32!(10);
    |                     ------------------------ in this macro invocation
```

Bên cạnh nhóm mã `E0xxx` trên, ba lỗi pha mở rộng macro kinh điển (sai độ sâu lặp, lệch khóa-khớp song song và sai *follow-set* sau `:expr`) cũng hiển thị thông báo trực tiếp rất rõ ràng khi biên dịch:

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI PHA MỞ RỘNG MACRO:
macro_rules! still_repeating {
    ($( $x:expr ),*) => { println!("{}", $x); };
}
macro_rules! zip_mismatch {
    ([$( $k:expr ),*] => [$( $v:expr ),*]) => { vec![ $( ($k, $v) ),* ] };
}
macro_rules! bad_follow {
    ($e:expr $tag:ident) => { ($e, stringify!($tag)) };
}
```

```text
error: `$e:expr` is followed by `$tag:ident`, which is not allowed for `expr` fragments
  = note: allowed there are: `=>`, `,` or `;`

error: variable `x` is still repeating at this depth
 --> <anon>:2:39
  |
2 |     ($( $x:expr ),*) => { println!("{}", $x); };
  |                                          ^^

error: meta-variable `k` repeats 3 times, but `v` repeats 2 times
 --> <anon>:5:54
  |
5 |     ([$( $k:expr ),*] => [$( $v:expr ),*]) => { vec![ $( ($k, $v) ),* ] };
  |                                                       ^^^^^^^^^^^^
```

Phiên bản đã sửa chuẩn mực Rust 2024 khắc phục trọn vẹn cả nhóm `E0xxx` lẫn nhóm lỗi mở rộng:

```rust
use std::collections::HashMap;

macro_rules! read_explicit_ident {
    ($var:ident) => {
        $var + 1
    };
}

macro_rules! prefixed_map {
    () => {
        ::std::collections::HashMap::<&str, i32>::new()
    };
}

macro_rules! typed_sum {
    ($first:expr $(, $rest:expr)* $(,)?) => {
        $first $( + $rest )*
    };
}

macro_rules! value_from_block {
    ($v:expr) => {{
        let tmp = $v;
        tmp
    }};
}

fn main() {
    let secret_key = 42;
    assert_eq!(read_explicit_ident!(secret_key), 43);

    let map: HashMap<&str, i32> = prefixed_map!();
    assert!(map.is_empty());

    assert_eq!(typed_sum!(1.5_f64, 2.5_f64,), 4.0_f64);
    assert_eq!(typed_sum!(10i32, 20, 30), 60);
    assert_eq!(value_from_block!(10), 10);
}
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ
1. **Vệ sinh Ngữ cảnh (*SyntaxContext*) & Bất đối xứng**: Biến cục bộ `let` và nhãn vòng lặp bên trong `macro_rules!` được cô lập theo nơi định nghĩa, chặn đứng xung đột tên và hỗ trợ đánh giá đúng một lần (`safe_max!`); ngược lại, tên mục (`struct`, `fn`) và tham số `ident` mang ngữ cảnh gọi để giao tiếp với mã người dùng.
2. **Xuất bản Đa Crate Vô trùng**: Mọi macro có `#[macro_export]` đều bị nâng lên gốc crate; luôn dùng tiền tố crate gốc cho hàm/kiểu nội bộ và `::std::...` cho kiểu thư viện chuẩn để miễn nhiễm trước việc người gọi bóng mờ (*shadow*) tên trùng.
3. **Đại số Lặp `*`, `+`, `?` & Đếm Không Đánh giá**: Toán tử `+` ép bất biến không rỗng; dấu phân cách của `?` phải nằm bên trong ngoặc (**\$(,)?** hoặc **\$( \$auth, )?**); các biến lặp song song phải khớp số lượng (*zip-lockstep*); và closure không gọi bên trong `count_exprs!` giúp tính dung lượng trước lúc chạy với 0 lần thực thi tác dụng phụ.
4. **TT Muncher Quy mô Công nghiệp**: Kết hợp quy tắc nội bộ `@munch`/`@finish` cùng bộ tích lũy đẩy xuống `[ ... ]` cho phép sinh khối AST trọn vẹn mà không rò rỉ macro phụ; chia lô 4–8 thẻ mỗi tầng đệ quy cắt giảm độ sâu và chi phí sao chép bậc hai $O(N^2)$ dưới ngưỡng mặc định `128`.
5. **Trường hợp Biên Cú pháp**: Mảnh `:expr` tuân thủ *follow-set* (`=>`, `,`, `;` hoặc dấu đóng ngoặc); sau khi bắt qua `:expr`/`:ty`/`:pat`, nút AST trở thành hộp kín mờ không thể khớp lại từ khóa hay hằng số ở macro sau trừ khi truyền bằng `:tt`; và mọi macro luôn mở rộng theo thứ tự ngoài-vào-trong.

> **Bước tiếp theo**: Ở [Chương 23](./chuong_23.md) và [Chương 24](./chuong_24.md), bạn sẽ vượt qua hoàn toàn rào cản đệ quy bậc hai và nút AST mờ của `macro_rules!` bằng cách dùng **`syn`** và **`quote`** để phân tích trực tiếp trường của `struct`/`enum` và sinh mã bằng vòng lặp Rust thuần túy ở thời điểm biên dịch.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Tổng đa kiểu không ghim `0` & Kẹp giá trị một lần `clamp_once!`)**:
   - Viết macro `sum_typed!` nhận ít nhất 1 biểu thức (`+`), hỗ trợ dấu phẩy cuối tùy chọn, dùng phần tử đầu tiên làm hạt giống để cộng được cho cả `i32`, `f64` lẫn `u64` (không bị lỗi `E0277` ghim kiểu `0`).
   - Viết macro `clamp_once!(val, low, high)` kẹp giá trị vào đoạn `[low, high]` sao cho cả ba biểu thức `val`, `low`, `high` chỉ được đánh giá **đúng một lần** và không va chạm với biến `val`, `low`, `high` tại nơi gọi.
2. **Bài tập 2 (Trung bình — Lặp khóa-khớp + Cấp phát trước bằng `count_exprs_local!`)**:
   - Viết macro `build_header_map!` nhận cấu trúc lặp lồng nhau dạng `KEY => VALUE` (trong đó `VALUE` có thể kèm nhãn độ ưu tiên tùy chọn `, prio: expr`), sử dụng kỹ thuật đếm không đánh giá lúc chạy để gọi `Vec::with_capacity(...)` trước khi chèn phần tử, và không sử dụng biến `mut` tạm cho trường tùy chọn. Kiểm chứng bằng một closure đếm số lần gọi để chứng minh phần đếm không thực thi biểu thức đầu vào.
3. **Bài tập 3 (Nâng cao — Tích hợp API `ch22`: Bộ định tuyến Giám sát `MetricSink` + `dense_matrix!` + `pipeline_ir!`)**:
   - Tạo mô-đun `mod batch_orchestrator` tích hợp trực tiếp với các mô-đun `hygiene`, `repetitions`, `muncher` và các macro xuất bản trong [code/ch22/src/main.rs](./code/ch22/src/main.rs):
     - Viết macro cục bộ `audit_stage_batch!` nhận `&mut hygiene::MetricSink`, một tên nhãn chuỗi và một danh sách biểu thức (`+`); đánh giá từng biểu thức đúng một lần qua `audited_eval!` và trả về tổng tích lũy kiểu `i64`.
     - Viết hàm `run_batch_audit(sink: &mut hygiene::MetricSink, raw_rows: Vec<Vec<i64>>) -> Result<(i64, Vec<i64>), repetitions::MatrixError>` dựng ma trận phẳng `repetitions::Matrix::from_rows`, nhân đôi ma trận qua `.map(...)`, lấy hàng đầu tiên để chạy qua `pipeline_ir!(filter(> 0) |> map(* 2) |> take(3))`, và ghi nhận giá trị lớn nhất của ma trận chuyển vị bằng `safe_max!` thông qua `audited_eval!`.

---

### Gợi ý & Lời giải

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Với `sum_typed!`, bắt phần tử đầu riêng biệt (**\$first:expr \$(, \$rest:expr)\* \$(,)?**) rồi bung **\$first \$( + \$rest )\***. Với `clamp_once!`, gán cả ba biểu thức vào ba biến cục bộ bên trong `{{ ... }}` trước khi so sánh `if v < lo { lo } else if v > hi { hi } else { v }`.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
macro_rules! sum_typed {
    ($first:expr $(, $rest:expr)* $(,)?) => {
        $first $( + $rest )*
    };
}

macro_rules! clamp_once {
    ($val:expr, $low:expr, $high:expr $(,)?) => {{
        let v = $val;
        let lo = $low;
        let hi = $high;
        if v < lo {
            lo
        } else if v > hi {
            hi
        } else {
            v
        }
    }};
}

fn main() {
    // Dùng chung cho nhiều kiểu số khác nhau không bị lỗi E0277
    assert_eq!(sum_typed!(10i32, 20, 30,), 60);
    assert!((sum_typed!(1.25_f64, 2.75_f64, 0.5_f64) - 4.5_f64).abs() < 1e-9);

    // Kiểm chứng đánh giá đúng 1 lần và không đụng biến cục bộ `v`, `lo`, `hi`
    let v = 999;
    let lo = -999;
    let hi = 777;
    let mut calls = 0usize;
    let mut next_val = || {
        calls += 1;
        150
    };
    let clamped = clamp_once!(next_val(), 0, 100,);
    assert_eq!(clamped, 100);
    assert_eq!(calls, 1);
    assert_eq!((v, lo, hi), (999, -999, 777));
    println!("Bài tập 1 thành công: clamped={clamped}, calls={calls}");
}
```
</details>

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Định nghĩa `count_headers!` dùng mảng gồm các closure không gọi trả về `1usize` rồi lấy `.len()`. Trong `build_header_map!`, dùng nhóm lặp `+` cho các dòng cách nhau bằng `;`, trường tùy chọn **\$( , prio: \$p:expr )?**, và đọc tùy chọn bằng lát cắt tham chiếu kiểu `&[bool]`/`&[u8]` (không dùng biến `mut` phụ).
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
macro_rules! count_headers {
    ($( $e:expr ),* $(,)?) => {
        <[usize]>::len(&[ $( { let _ = || { let _ = $e; }; 1usize } ),* ])
    };
}

macro_rules! build_header_map {
    ($( $key:expr => $val:expr $( , prio: $prio:expr )? );+ $(;)?) => {{
        let cap = count_headers!($( $key ),+);
        let mut out: ::std::vec::Vec<(&'static str, &'static str, u8)> =
            ::std::vec::Vec::with_capacity(cap);
        $(
            let opt_prio: &[u8] = &[ $( $prio, )? ];
            let prio = opt_prio.first().copied().unwrap_or(1);
            out.push(($key, $val, prio));
        )+
        out
    }};
}

fn main() {
    let mut evals = 0usize;
    let mut make_key = || -> &'static str {
        evals += 1;
        "x-request-id"
    };

    let headers = build_header_map! {
        make_key() => "req-001", prio: 10;
        "x-trace"  => "abc-xyz";
    };
    assert_eq!(evals, 1); // count_headers! không hề gọi make_key(), chỉ push() gọi 1 lần!
    assert!(headers.capacity() >= 2);
    assert_eq!(
        headers,
        vec![("x-request-id", "req-001", 10), ("x-trace", "abc-xyz", 1)]
    );
    println!("Bài tập 2 thành công: headers={headers:?}");
}
```
</details>

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Trong `mod batch_orchestrator`, nhập `use super::hygiene::MetricSink;` và `use super::repetitions::{Matrix, MatrixError};`. Các macro `#[macro_export]` của `ch22` (`audited_eval!`, `safe_max!`, `pipeline_ir!`, `dense_matrix!`, `count_tts_chunked!`) đã nằm sẵn ở gốc crate nên gọi trực tiếp hoặc qua `super::...` đều hợp lệ. Nhớ kiểm chứng ma trận rỗng/răng cưa bằng `Matrix::from_rows` và chạy đường ống `pipeline_ir!` trên hàng đầu tiên.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
mod batch_orchestrator {
    use super::hygiene::MetricSink;
    use super::repetitions::{Matrix, MatrixError};
    use super::{audited_eval, dense_matrix, pipeline_ir, safe_max};

    macro_rules! audit_stage_batch {
        ($sink:expr, $label:expr, $( $item:expr ),+ $(,)?) => {{
            let mut total: i64 = 0;
            $(
                total += audited_eval!($sink, $label, $item);
            )+
            total
        }};
    }

    pub fn run_batch_audit(
        sink: &mut MetricSink,
        raw_rows: Vec<Vec<i64>>,
    ) -> Result<(i64, Vec<i64>), MatrixError> {
        let matrix = Matrix::from_rows(raw_rows)?;
        let scaled = matrix.map(|v| v * 2);
        let transposed = scaled.transpose();

        let first_corner = *transposed.try_get(0, 0)?;
        let last_corner = *transposed.try_get(transposed.rows() - 1, transposed.cols() - 1)?;
        let peak_corner = safe_max!(first_corner, last_corner);

        let audit_sum = audit_stage_batch!(sink, "corner_probe", peak_corner, first_corner);
        let pipe = pipeline_ir!(
            filter(> 0)
            |> map(* 2)
            |> take(3)
        );
        let first_row = matrix.row(0).unwrap_or(&[]);
        let pipeline_out = pipe.run(first_row);
        Ok((audit_sum, pipeline_out))
    }

    pub fn verify_dense_macro_integration() {
        let m = dense_matrix![[-3, 4, 5, 9,], [10, 20, 30, 40],].unwrap();
        let mut sink = MetricSink::new();
        let rows = (0..m.rows())
            .filter_map(|r| m.row(r).map(|s| s.to_vec()))
            .collect();
        let (audit_sum, pipe_out) = run_batch_audit(&mut sink, rows).unwrap();
        assert_eq!(sink.len(), 2);
        assert_eq!(audit_sum, 80 + (-6)); // last_corner=80, first_corner=-6 -> peak=80 -> 80 + (-6)
        assert_eq!(pipe_out, vec![8, 10, 18]);

        let ragged_err = run_batch_audit(&mut sink, vec![vec![1, 2], vec![3]]);
        assert_eq!(
            ragged_err,
            Err(MatrixError::RaggedRow {
                row: 1,
                expected_cols: 2,
                actual_cols: 1,
            })
        );
    }
}

fn main() {
    batch_orchestrator::verify_dense_macro_integration();
    println!("Bài tập 3 thành công: tích hợp đầy đủ API ch22!");
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Lukas Wirth — *The Little Book of Rust Macros* (<https://veykril.github.io/tlborm/>): macro khai báo, TT muncher & Macro Hygiene.
2. Eugene Kohlbecker, Daniel P. Friedman, Matthias Felleisen & Bruce Duba — *Hygienic Macro Expansion* (ACM LFP, 1986).
3. David Tolnay — *`syn`, `quote` & `proc_macro2` Architecture* (<https://docs.rs/syn/>) & *The Rust Reference: Procedural Macros*.
