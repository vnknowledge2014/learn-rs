# Chương 23: Macro thủ tục: syn, quote & Khám phá Cây cú pháp trừu tượng (Procedural Macros: syn, quote & AST Traversal)

## Giới thiệu & Mục tiêu học tập

Trong các hệ thống Rust quy mô công nghiệp như bộ tuần tự hóa **Serde**, trình kiểm tra truy vấn SQL lúc biên dịch **SQLx** hay bộ phân tích dòng lệnh **Clap**, hai sự cố kỹ nghệ rất điển hình luôn xuất hiện khi lập trình viên cố gắng tự động hóa mã nguồn ở quy mô lớn. Ở cực thứ nhất, việc cố nhồi logic phân tích cấu trúc dữ liệu vào macro khai báo `macro_rules!` bằng kỹ thuật nhai thẻ bài đệ quy (*TT Muncher*) ở [Chương 22](./chuong_22.md) nhanh chóng đụng trần vật lý của trình biên dịch: số bước đệ quy tăng theo bậc hai $O(n^2)$ theo số trường của `struct`, làm bùng nổ thời gian biên dịch và vấp lỗi vượt giới hạn `#![recursion_limit]` ngay khi cấu trúc nghiệp vụ vượt quá vài chục trường dữ liệu. Ở cực thứ hai, nhiều tác giả viết macro thủ tục lại nối chuỗi ký tự thô hoặc lạm dụng `.unwrap()` và `Span::call_site()` thay vì quản lý tọa độ cú pháp; hậu quả là khi một kỹ sư ở đội dịch vụ khác vô tình đặt một trường không hợp lệ tại dòng `142` của mô hình dữ liệu, thông báo lỗi của `rustc` lại chỉ ngược lên dòng `1` chứa `#[derive(...)]`, buộc cả đội phải dò từng trường thủ công giữa hàng trăm dòng khai báo.

Sự thật cốt lõi nằm ở ranh giới kiến trúc giữa hai thế hệ siêu lập trình của Rust. Macro khai báo `macro_rules!` chỉ là bộ so khớp khuôn mẫu thuần túy trên luồng thẻ bài, không thể đọc danh sách trường bên trong một `struct` bất kỳ, không thể chạy vòng lặp kiểm tra trùng lặp tên trường bằng `HashSet`, và không thể tái cấu trúc kiểu tổng quát `Generics` theo quy tắc nghiệp vụ riêng. Kết hợp nền tảng biểu diễn `struct` ở [Chương 09](./chuong_09.md), kiểu tổng `enum` ở [Chương 10](./chuong_10.md), xử lý lỗi `Result` ở [Chương 11](./chuong_11.md), giao ước `Trait` và `Generics` ở [Chương 12](./chuong_12.md), cùng cú pháp macro từ [Chương 21](./chuong_21.md) và [Chương 22](./chuong_22.md), chương này đưa bạn vào lõi kỹ thuật của **Macro thủ tục (*Procedural Macros*)**: các hàm Rust thực thụ chạy trong lòng trình biên dịch `rustc` ở pha mở rộng macro, dùng thư viện `syn` để phân tích dòng thẻ bài `TokenStream` thành cây cú pháp trừu tượng có kiểu rõ ràng, dùng thư viện `quote` để sinh mã bảo toàn tọa độ `Span`, và dùng `syn::Error::combine` để tích lũy trọn vẹn mọi lỗi cú pháp trong một lượt biên dịch trước khi bạn tiến sang bộ ba macro hoàn chỉnh ở [Chương 24](./chuong_24.md). Bạn có thể tra cứu mọi thuật ngữ Việt–Anh chuẩn hóa tại [GLOSSARY.md](./GLOSSARY.md).

Mục tiêu học tập của chương này:
- Hiểu cơ chế macro thủ tục biến đổi dòng thẻ bài thành mã nguồn lúc biên dịch.
- Giải thích lý do kỹ thuật buộc macro thủ tục nằm trong crate thư viện riêng biệt.
- Phân biệt dòng thẻ bài thô, cây nhóm ngoặc và cây cú pháp trừu tượng có kiểu.
- Phân tích cấu trúc `struct`, thuộc tính và tham số tổng quát bằng thư viện `syn`.
- Sinh mã nguồn an toàn qua macro `quote`, nội suy biến và bảo toàn vị trí `Span`.
- Tích lũy nhiều lỗi biên dịch cùng lúc bằng `syn::Error::combine` thay vì `panic`.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Hãy hình dung toàn bộ quy trình vận hành của một **macro thủ tục** giống như **dây chuyền kiểm định và dập khuôn tự động đặt bên trong một xưởng cơ khí phụ trợ độc lập**, phục vụ cho nhà máy lắp ráp chính:

```text
┌────────────────────────────────────────────────────────────────────────────────────────┐
│     HÌNH TƯỢNG ĐỜI SỐNG: DÂY CHUYỀN THẺ BÀI · KÍNH HIỂN VI SYN · MÁY DẬP QUOTE         │
├────────────────────────────────────────────────────────────────────────────────────────┤
│ 1. BĂNG CHUYỀN THẺ BÀI      │ 2. KÍNH HIỂN VI SYN        │ 3. MÁY DẬP GIỮ TỌA ĐỘ QUOTE │
│ (TokenStream / TokenTree)   │ (AST Parsing & Traversal)  │ (Code Gen & Span Tracking)  │
│                             │                            │                             │
│ Khay linh kiện đóng hộp:    │ Đặt mẫu vật lên kính hiển  │ Máy đọc bản thiết kế khuôn: │
│ • Nhãn định danh: `User`    │ vi để phân loại rõ từng    │ • Dập lặp lại cho từng      │
│ • Dấu câu liên kết: `::`    │ nhánh bộ phận có kiểu:     │   trường: `#( self.#m ),*`  │
│ • Hộp lồng nhau `{ ... }`   │   - Gốc: `DeriveInput`     │ • Đóng dấu tọa độ `Span`    │
│ • Tọa độ nguồn: `Span`      │   - Thân: `Data::Struct`   │   lên từng mối hàn sinh ra  │
│                             │   - Nhánh: `FieldsNamed`   │   để sai đâu báo đúng đó!   │
│ * Hộp đóng mở không khớp    │   - Thuộc tính: `#[doc]`   │ • Phát hiện nhiều lỗi cùng  │
│   bị chặn ngay ở cổng!      │   - Kiểu tổng quát: `<T>`  │   lúc qua `Error::combine`  │
└─────────────────────────────┴────────────────────────────┴─────────────────────────────┘
```

- **Xưởng phụ trợ biệt lập (`proc-macro = true`) giống xưởng chế tạo máy cái đặt bên ngoài dây chuyền sản xuất ô tô**: Bạn không thể dùng chính chiếc ô tô đang lắp dở trên băng chuyền để tự chế tạo ra cánh tay robot hàn thân vỏ cho chính nó. Xưởng chế tạo robot phải được xây dựng và vận hành xong hoàn toàn trước, tạo thành một mô-đun công cụ chuyên biệt chạy trên hệ điều hành tại nhà máy lắp ráp, rồi mới tiếp nhận bản vẽ khung xe để dập ra linh kiện phụ trợ. Tương tự, một crate `proc-macro = true` được `rustc` biên dịch trước thành thư viện động chạy trên máy lập trình viên, tách bạch hoàn toàn với tệp nhị phân đích cuối cùng.
- **Băng chuyền thẻ bài (`TokenStream`) không phải đống văn bản rời rạc**: Ở giai đoạn này, mã nguồn không còn là một chuỗi ký tự thô dễ cắt nhầm nửa từ hay sót dấu ngoặc như tiền xử lý của C. Bộ phân tích từ vựng đã gom từng từ khóa, định danh, hằng số và đặc biệt là từng cặp ngoặc `{...}`, `(...)`, `[...]` thành các hộp lồng nhau có trật tự gọi là `TokenTree`. Nếu một hộp mở ngoặc mà quên đóng ngoặc, băng chuyền dừng ngay ở cổng kiểm soát từ vựng trước khi macro thủ tục kịp chạm tay vào mẫu vật.
- **Kính hiển vi `syn` biến hộp thẻ bài vô hồn thành hồ sơ giải phẫu `DeriveInput`**: Nhìn bằng mắt thường qua dòng `TokenStream`, trình macro chỉ thấy hàng loạt nhãn `pub`, `struct`, `ip_address`, `:`, `String` nối tiếp nhau. Nhờ đặt mẫu vật dưới kính hiển vi `syn`, toàn bộ dòng thẻ bài lập tức được dựng thành một cây cấu trúc phân tầng tường minh: đâu là thuộc tính tài liệu `///`, đâu là mức hiển thị công khai `pub`, đâu là danh sách tham số tổng quát `<'a, T>`, và từng trường dữ liệu có định danh tên hay chỉ là vị trí thứ tự trong cấu trúc tuple.
- **Máy dập khuôn `quote` vừa nhân bản mã chuẩn, vừa gắn thẻ tọa độ `Span`**: Khi đã có hồ sơ giải phẫu từ `syn`, bạn không cần dùng kéo và hồ dán để ghép từng chuỗi văn bản dễ gãy cú pháp. Máy dập `quote!` cho phép bạn viết nguyên một bản mẫu trông giống hệt mã Rust thật, tự động nội suy các nút cây qua dấu `#` và lặp qua danh sách trường với độ phức tạp tuyến tính. Quan trọng hơn cả, mỗi chi tiết được dập ra vẫn giữ nguyên tem tọa độ `Span` trỏ ngược về đúng dòng, đúng cột nơi lập trình viên khai báo trường gốc, giúp `rustc` chỉ điểm lỗi chính xác tuyệt đối thay vì đổ lỗi chung chung.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Đường ống Biên dịch *Host vs Target*, Thư viện động & Kiến trúc Crate `proc-macro = true`

Để hiểu mọi quy tắc khắt khe của macro thủ tục trong Rust, bạn cần quan sát chính xác **thời điểm và không gian tiến trình** nơi đoạn mã macro của bạn thực sự chạy. Khác với hàm thường `fn` hay hàm tổng quát `<T>` chỉ chạy trên máy đích khi người dùng cuối khởi chạy ứng dụng, một macro thủ tục là **một chương trình nhị phân thực thụ được biên dịch và nạp trực tiếp vào tiến trình trình biên dịch `rustc`** ngay trong lúc biên dịch crate ứng dụng:

```text
LUỒNG BIÊN DỊCH HAI TẦNG: HOST MACHINE (XÂY MACRO) ──► TARGET MACHINE (BIÊN DỊCH ỨNG DỤNG)

[1] Biên dịch Crate `ch23_macros` (`proc-macro = true`) cho HOST ISA (vd: Apple M3 / x86-64 Linux)
    code/ch23_macros/src/lib.rs ──► rustc (host target) ──► libch23_macros.dylib / .so / .dll
                                                                     │
                                            Nạp động (`dlopen`) vào  │
                                            tiến trình `rustc`!      ▼
[2] Biên dịch Crate `ch23` cho TARGET ISA (có thể là ARM64, RISC-V, hay wasm32-wasip1!)
    code/ch23/src/main.rs
       │
       ├──► Lexer: Văn bản thô ──► proc_macro::TokenStream (nhóm ngoặc cân bằng)
       │
       ├──► Macro Expansion: `rustc` gọi `ch23_macros::detailed_description_derive(input)`
       │       • Chạy mã Rust thật trên CPU máy phát triển (Host)!
       │       • `syn` phân tích thành `DeriveInput`
       │       • `quote!` sinh mã `impl DetailedDescription for ...`
       │       • Trả `proc_macro::TokenStream` về lại cho `rustc`
       │
       ├──► Name Resolution & Type/Borrow Checker:
       │       Kiểm tra toàn bộ mã gốc + mã macro sinh ra (E0277, E0404, E0382...)
       │
       └──► LLVM Backend ──► Tệp nhị phân đích cho Target (`ch23`)
```

Nhìn vào sơ đồ kiến trúc hai tầng ở trên, ta giải thích trọn vẹn **ba ràng buộc bất khả kháng** mà người mới học thường thắc mắc về thiết kế của Rust:

1. **Giải quyết nghịch lý "con gà và quả trứng" (*Bootstrap Deadlock*)**: Giả sử Rust cho phép viết `#[proc_macro_derive(DetailedDescription)]` ngay bên trong tệp `src/main.rs` của crate `ch23`, rồi gắn `#[derive(DetailedDescription)]` lên một `struct` ngay bên dưới trong cùng tệp đó. Để biên dịch xong `ch23`, trình biên dịch `rustc` phải chạy hàm `detailed_description_derive`; nhưng để chạy được hàm `detailed_description_derive`, hệ điều hành buộc phải có sẵn mã máy đã biên dịch hoàn chỉnh của chính `ch23`! Vòng phụ thuộc tự thân này là bất khả thi trong một lượt biên dịch đơn. Việc tách `ch23_macros` thành một crate độc lập cắt đứt hoàn toàn vòng lặp: Cargo luôn biên dịch dứt điểm `ch23_macros` trước thành thư viện động, sau đó mới khởi chạy `rustc` cho `ch23` và nạp thư viện động đó qua cơ chế `dlopen` của hệ điều hành.
2. **Tách biệt kiến trúc máy biên dịch (*Host ISA*) và kiến trúc máy đích (*Target ISA*)**: Trong kỹ nghệ nhúng hoặc biên dịch chéo (*cross-compilation*), bạn thường ngồi trên máy trạm `x86-64` Linux hoặc Apple Silicon `aarch64` để biên dịch phần mềm cho vi điều khiển RISC-V, máy chủ ARM hay mô-đun WebAssembly (`wasm32-wasip1`). Lúc đó, phần ứng dụng `ch23` bắt buộc phải sinh mã máy cho kiến trúc đích, nhưng **macro thủ tục lại phải thực thi ngay trên CPU của máy trạm đang chạy `rustc`**! Nhờ tách riêng crate `proc-macro = true`, Cargo tự động truyền cờ mục tiêu kép: biên dịch `ch23_macros` theo kiến trúc *host* và biên dịch `ch23` theo kiến trúc *target*.
3. **Ranh giới minh bạch hóa và giới hạn xuất khẩu (*Export Restriction*)**: Vì mã trong `proc-macro = true` được thực thi tùy ý ngay tại thời điểm biên dịch — có quyền đọc biến môi trường, mở tệp cấu hình trên đĩa hoặc thậm chí thực hiện tính toán bất kỳ trên máy lập trình viên — việc bắt buộc khai báo `[lib] proc-macro = true` trong `Cargo.toml` biến quyền năng này thành thông tin hiển thị minh bạch trong cây phụ thuộc dự án. Kèm theo đó là một giới hạn rất quan trọng mà mọi lập trình viên Rust cần nắm rõ: **một crate `proc-macro = true` không thể xuất ra bất kỳ `trait`, `struct`, `enum` hay hàm thường nào cho bên ngoài sử dụng**. Nếu bạn thử khai báo `pub trait DetailedDescription` bên trong `ch23_macros/src/lib.rs`, trình biên dịch sẽ từ chối ngay lập tức bằng thông báo lỗi rằng crate kiểu `proc-macro` chỉ được phép xuất các hàm macro (`#[proc_macro]`, `#[proc_macro_derive]`, `#[proc_macro_attribute]`).

Chính giới hạn xuất khẩu này tạo ra mẫu thiết kế **Crate Mặt tiền (*Facade Crate Pattern*)** phổ biến nhất trong hệ sinh thái Rust:
- Với một cặp thư viện nhỏ gọn như dự án thực hành của chương này, `trait DetailedDescription` được định nghĩa trực tiếp ở crate ứng dụng `ch23`, còn crate `ch23_macros` chỉ chuyên trách sinh khối `impl DetailedDescription for ...`.
- Với các thư viện phát hành ra cộng đồng như `serde`, tác giả tạo hai crate tách biệt: crate `serde_derive` mang cờ `proc-macro = true` chuyên chứa macro thủ tục, còn crate mặt tiền `serde` (là thư viện thường) định nghĩa `pub trait Serialize` đồng thời **xuất lại (*re-export*)** macro từ `serde_derive` thông qua `pub use serde_derive::Serialize;`. Khi người dùng viết `use serde::Serialize;`, họ đưa đồng thời cả trait lẫn derive macro vào phạm vi sử dụng mà không cần quan tâm sự tách biệt bên dưới.

---

### 2. Giải phẫu `TokenStream`, `TokenTree`, `proc_macro` vs `proc_macro2` & Cơ chế `Span`

Trước khi dữ liệu bước qua ngưỡng cửa của thư viện `syn`, đầu vào gốc mà trình biên dịch trao cho macro thủ tục là kiểu `proc_macro::TokenStream`. Một hiểu lầm phổ biến nhất của người mới học là xem `TokenStream` như một chuỗi ký tự `String` dài ngoằng tương tự đầu vào của bộ tiền xử lý C. Thực tế hoàn toàn khác: `TokenStream` không phải văn bản thô, mà là **một chuỗi các nút cây thẻ bài có cấu trúc mang tên `TokenTree`** đã vượt qua pha phân tích từ vựng (*Lexer*) của `rustc`.

Mỗi phần tử `TokenTree` bên trong một `TokenStream` bắt buộc phải thuộc đúng **một trong bốn biến thể** sau:

| Biến thể `TokenTree` | Bản chất cấu trúc dữ liệu | Ví dụ thực tế từ `struct Device<'a>` | Thuộc tính kỹ thuật then chốt |
|---|---|---|---|
| **`Ident`** | Tên định danh hợp lệ hoặc từ khóa | `pub`, `struct`, `Device`, `r#type` | Không chứa khoảng trắng; gắn `Span`; hỗ trợ `Ident` thô (`r#...`) |
| **`Punct`** | Một ký tự dấu câu đơn lẻ | `:`, `<`, `>`, `&`, `'`, `;` | Mang cờ `Spacing::Joint` (dính liền ký tự kế như `::`, `->`) hoặc `Spacing::Alone` |
| **`Literal`** | Hằng số số học, chuỗi, ký tự, byte | `4`, `"ok"`, `'x'`, `10_u16` | Giữ nguyên hậu tố kiểu số (`0usize` khác `0` không hậu tố!) |
| **`Group`** | Một `TokenStream` con bọc trong cặp ngoặc | `{ pub host: &'a str }`, `(u8, u16)`, `[u8; 4]` | Có `Delimiter`: `Brace` (`{}`), `Parenthesis` (`()`), `Bracket` (`[]`), hoặc `None` (vô hình) |

Biến thể **`Group`** chính là điểm phân biệt then chốt giữa một dòng thẻ bài Rust và một mảng từ vựng phẳng của các ngôn ngữ truyền thống:

```text
BIỂU DIỄN CÂY NHÓM NGOẶC CỦA `pub struct Device<'a> { pub host: &'a str, flags: [u8; 4] }`

TokenStream (mức 0 — ngoài cùng)
 ├── Ident("pub")        [Span: dòng 1, cột 1..4]
 ├── Ident("struct")     [Span: dòng 1, cột 5..11]
 ├── Ident("Device")     [Span: dòng 1, cột 12..18]
 ├── Punct('<', Alone)
 ├── Punct('\'', Joint)  ──┐  ghép thành lifetime `'a` nhờ Spacing::Joint!
 ├── Ident("a")          ──┘
 ├── Punct('>', Alone)
 └── Group(Brace `{ ... }`, mức 1)
       ├── Ident("pub")
       ├── Ident("host")
       ├── Punct(':', Alone)
       ├── Punct('&', Alone)
       ├── Punct('\'', Joint) + Ident("a")
       ├── Ident("str")
       ├── Punct(',', Alone)
       ├── Ident("flags")
       ├── Punct(':', Alone)
       └── Group(Bracket `[ ... ]`, mức 2)
             ├── Ident("u8")
             ├── Punct(';', Alone)
             └── Literal("4")
```

Từ cấu trúc cây thẻ bài trên, ba hệ quả phần mềm quan trọng xuất hiện trực tiếp trong quá trình viết macro:

1. **Mọi cặp ngoặc `{...}`, `(...)`, `[...]` đều đã được cân bằng trước khi macro chạy**: Bởi vì `Group` luôn gói gọn một cặp ngoặc mở và đóng hợp lệ thành một nút cây duy nhất, macro thủ tục **không bao giờ** có thể nhận được một đoạn mã bị thiếu dấu đóng `}` hay dư dấu `)`. Hơn nữa, dù một `struct` có hàng trăm dòng khai báo bên trong cặp ngoặc `{ ... }`, ở tầng gốc (mức `0`), toàn bộ phần thân đó chỉ xuất hiện dưới dạng **một phần tử `TokenTree::Group` duy nhất**! Đó là lý do các hàm phân tích trong `syn` không bao giờ quét mù từng ký tự tìm dấu `}` đóng tương ứng, mà dùng macro như `syn::braced!` hoặc phương thức `Cursor::any_group()` để mở khóa từng cấp độ ngoặc an toàn tuyệt đối.
2. **Định danh vòng đời `'a` và toán tử kép `::`, `->` dựa vào `Spacing::Joint`**: Một định danh vòng đời `'a` không phải một `Ident` đơn lẻ, mà là một `Punct('\'', Spacing::Joint)` đi liền sát trước `Ident("a")`. Tương tự, toán tử đường dẫn `::` gồm dấu `:` thứ nhất mang cờ `Spacing::Joint` và dấu `:` thứ hai mang cờ `Spacing::Alone`. Nếu mất cờ `Joint`, `::` bị tách thành hai dấu hai chấm rời `: :`, làm gãy cú pháp ngay lập tức. Khi tự duyệt `TokenStream` thông qua `syn::buffer::Cursor`, bạn có thể thấy rõ ranh giới này qua hai phương thức tách biệt: `cursor.punct()` cố ý bỏ qua dấu `'` đứng trước định danh để nhường cho `cursor.lifetime()` nhận diện trọn vẹn `'a`.
3. **Nhóm vô hình `Delimiter::None` bảo toàn thứ tự ưu tiên biểu thức**: Khi người dùng truyền một biểu thức phức tạp như `1 + 2` vào một đối số `macro_rules!` dạng `:expr`, trình biên dịch bọc biểu thức đó trong một `Group` mang `Delimiter::None` (không in ra ngoặc tròn nhưng vẫn giữ nhóm cây riêng) để phép nhân với `3` đặt ngay bên ngoài hiểu đúng là `(1 + 2) * 3` chứ không bị bẻ thành `1 + 2 * 3`.

#### Vì sao phải có `proc_macro2` song hành cùng `proc_macro`?

Một câu hỏi kinh điển của người học Rust là: *"Thư viện chuẩn đã có sẵn `proc_macro::TokenStream`, tại sao `syn` và `quote` lại bắt buộc xoay quanh `proc_macro2::TokenStream`?"*

Câu trả lời nằm ở **sự phụ thuộc vào cầu nối nội bộ của trình biên dịch**: kiểu `proc_macro::TokenStream` thực chất chỉ là một con trỏ bọc trỏ tới vùng nhớ cục bộ luồng (*Thread-Local Storage — TLS*) nằm sâu bên trong tiến trình `rustc` đang chạy. Thư viện `proc_macro` được thiết kế riêng cho các hàm đang thực thi dưới vai trò macro thủ tục. Nếu bạn viết một hàm kiểm thử `#[test]` hay một hàm thường trong `main.rs` rồi gọi bất kỳ phép phân tích nào trên `proc_macro::TokenStream`, chương trình vẫn biên dịch qua cửa `rustc`, nhưng ngay khoảnh khắc chạy tới dòng lệnh đó sẽ lập tức **hoảng loạn (`panic!`)** với thông điệp: `procedural macro API is used outside of a procedural macro`.

Thư viện **`proc_macro2`** giải quyết triệt để rào cản này bằng kiến trúc **hai động cơ chuyển đổi tự động (*dual-backend wrapper*)**:
- Khi mã chạy **bên trong** một hàm `#[proc_macro*]` do `rustc` triệu hồi, `proc_macro2` ủy quyền trực tiếp sang API thật của `proc_macro`, bảo toàn nguyên vẹn toàn bộ thông tin `Span` và vệ sinh từ trình biên dịch.
- Khi mã chạy **bên ngoài** macro — chẳng hạn trong bộ kiểm thử đơn vị `cargo test`, trong tệp thực thi `main.rs` như `code/ch23/src/main.rs`, hoặc trong kịch bản `build.rs` — `proc_macro2` tự động chuyển sang bộ cài đặt dự phòng thuần Rust (*fallback implementation*) hoạt động hoàn toàn độc lập với `rustc`.

Nhờ kiến trúc tách lớp này, mọi thư viện phân tích cú pháp (`syn`) và sinh mã (`quote`) đều viết trên kiểu dữ liệu chung `proc_macro2::TokenStream`. Ở biên ngoài cùng của hàm `#[proc_macro_derive]`, bạn chỉ cần hai bước chuyển đổi `.into()` tốn không chi phí phức tạp: biến `proc_macro::TokenStream` đầu vào thành `proc_macro2::TokenStream`, xử lý toàn bộ logic trong các hàm thuần `proc_macro2` có thể viết `#[test]` bình thường, rồi chuyển ngược kết quả về `proc_macro::TokenStream`.

#### Cơ chế `Span` và Tính vệ sinh trong Macro thủ tục

Mỗi thẻ bài (`Ident`, `Punct`, `Literal`, `Group`) đều gắn kèm một thẻ dữ liệu gọi là **`Span`** — thực chất là một chỉ số gọn nhẹ trỏ tới vùng tọa độ nguồn `(tệp, dòng bắt đầu..kết thúc, cột)` kèm theo **ngữ cảnh vệ sinh (*SyntaxContext*)**. Trong macro thủ tục, hai khái niệm `Span` thường gặp nhất là:
- **`Span::call_site()`**: Gắn vị trí trỏ vào điểm gọi macro (nơi người dùng viết `#[derive(DetailedDescription)]`), và sử dụng ngữ cảnh vệ sinh của nơi gọi. Các biến và định danh tạo ra từ `quote!` mặc định mang `Span::call_site()`. Điều này đồng nghĩa với việc **macro thủ tục không tự động cách ly biến cục bộ giống `macro_rules!`** nếu hai đoạn mã cùng dùng `call_site()` không cẩn trọng đặt tên biến tạm hoặc đường dẫn tuyệt đối `::std::...`! (Dù `Span::mixed_site()` mô phỏng mức vệ sinh hỗn hợp tương đương `macro_rules!` và `Span::def_site()` chỉ dùng cho tính năng thử nghiệm, chuẩn mực an toàn nhất trong `quote!` vẫn là dùng đường dẫn tuyệt đối `::std::format!`, `::std::string::String` cho thư viện chuẩn và tên biến nội bộ ít trùng lặp hoặc tách hẳn trong phạm vi khối hẹp).
- **`field.span()` (Span gốc từ AST người dùng)**: Khi lấy trực tiếp `Span` từ một trường hay thuộc tính trong `DeriveInput` và truyền vào `quote_spanned!` hoặc `syn::Error::new_spanned`, trình biên dịch nhận được tọa độ chính xác đến từng ký tự trên tệp mã nguồn của người dùng.

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Một lập trình viên đặt đoạn mã sau vào hàm `fn main()` của tệp `src/main.rs` (crate nhị phân thông thường) để kiểm thử trước logic macro của mình:

```rust,ignore
extern crate proc_macro;
use proc_macro::TokenStream;

fn debug_tokens() {
    let ts: TokenStream = "struct User { id: u64 }".parse().unwrap();
    println!("len = {}", ts.into_iter().count());
}
```

1. Đoạn mã trên sẽ gặp lỗi ngay lúc biên dịch (`rustc` từ chối) hay biên dịch xong rồi mới gặp sự cố lúc chạy, và vì sao?
2. Giá trị `ts.into_iter().count()` (nếu giả sử chạy được với `proc_macro2::TokenStream` trên cùng chuỗi `"struct User { id: u64 }"`) bằng bao nhiêu — `6` hay `3`? Giải thích từng phần tử.

- **Phân tích**:
  1. Đoạn mã **biên dịch thành công bình thường** (vì `extern crate proc_macro;` luôn hợp lệ trong trình biên dịch Rust và hàm không gắn `#[proc_macro*]`), nhưng ngay khi gọi `debug_tokens()` lúc chạy sẽ **panic** với thông báo `procedural macro API is used outside of a procedural macro`, vì bộ nhớ cục bộ TLS kết nối tới `rustc` không hề tồn tại khi ứng dụng nhị phân độc lập đang chạy. Cách đúng là dùng `proc_macro2::TokenStream` hoặc `syn::parse::Parser` như hàm `inspect_tokens` trong `code/ch23/src/main.rs`.
  2. Giá trị đếm ở tầng gốc bằng **`3`** (không phải `6`), gồm đúng ba `TokenTree`: `Ident("struct")`, `Ident("User")`, và **một `TokenTree::Group`** duy nhất mang dấu ngoặc `{ ... }`. Cả bốn thẻ bài `id`, `:`, `u64` đều nằm lồng bên trong `Group` đó ở tầng sâu `1`.
</details>

---

### 3. Cây cú pháp trừu tượng `syn::DeriveInput`, Phân loại `Data` / `Fields` / `Type` & Thuộc tính `#[doc]`

Khi gọi `syn::parse2::<DeriveInput>(tokens)` (hoặc `syn::parse_str::<DeriveInput>(source)` bên ngoài macro), thư viện `syn` thực hiện bộ phân tích cú pháp đệ quy hạ xuống (*recursive-descent parser*) theo đúng văn phạm ngôn ngữ Rust để chuyển dòng `TokenStream` thành một cấu trúc dữ liệu phân tầng có kiểu tường minh mang tên **`syn::DeriveInput`**.

Hãy quan sát cấu trúc giải phẫu của `DeriveInput` trong bộ nhớ khi `syn` phân tích khai báo `/// Hồ sơ nút mạng tổng quát\npub struct NodeRecord<'a, T, const N: usize> where T: Clone { ... }`:

```text
DeriveInput (nút gốc của mọi #[proc_macro_derive])
 ├── attrs: Vec<Attribute>
 │     └── [0] Attribute { style: Outer, meta: Meta::NameValue(doc = " Hồ sơ nút mạng tổng quát") }
 ├── vis:   Visibility::Public(Token![pub])
 ├── ident: Ident("NodeRecord")
 ├── generics: Generics
 │     ├── params: [LifetimeParam('a), TypeParam(T), ConstParam(const N: usize)]
 │     └── where_clause: Some(WhereClause { predicates: [T: Clone] })
 └── data: Data::Struct(DataStruct)
       ├── struct_token: Token![struct]
       └── fields: Fields::Named(FieldsNamed)  ──► hoặc Fields::Unnamed / Fields::Unit
             └── named: Punctuated<Field, Token![,]>
                   ├── Field[0] { attrs: [#[doc = " Địa chỉ IP"]], vis: Public, ident: Some("host"), ty: Type::Reference(&'a str) }
                   ├── Field[1] { attrs: [], vis: Inherited, ident: Some("tags"), ty: Type::Tuple((u16, bool)) }
                   ├── Field[2] { attrs: [], vis: Inherited, ident: Some("raw"), ty: Type::Ptr(*const u8) }
                   └── ...
```

Khi duyệt cây AST này để viết macro thủ tục đạt chuẩn công nghiệp trên phiên bản **`syn` 3.x** (những cơ chế cốt lõi của `DeriveInput` tương thích cao với `syn` 2.x, nhưng `syn::Field` ở `syn` 3.x bổ sung hai trường mới là `modifiers: FieldModifiers` và `default: Option<(Token![=], Expr)>` để đón đầu các tính năng tương lai của Rust — vì vậy luôn truy xuất trường qua tham chiếu chứ không tự dựng `Field { ... }` theo cú pháp literal), bạn phải nắm chắc **năm bất biến kỹ thuật cốt lõi** sau:

1. **Ba dạng `Data` và ba dạng `Fields` trong một `struct`**: Một `#[derive(...)]` trong Rust có thể gắn lên `struct`, `enum`, hoặc `union` — tương ứng ba biến thể của `syn::Data` (`Data::Struct`, `Data::Enum`, `Data::Union`). Nếu macro chỉ hỗ trợ `struct`, bạn bắt buộc phải kiểm tra đầy đủ các biến thể còn lại và trả về `syn::Error::new_spanned` thay vì dùng `unreachable!()` hoặc `.unwrap()`. Ngay cả bên trong `Data::Struct`, thuộc tính `fields` lại chia thành ba biến thể hoàn toàn khác biệt:
   - `Fields::Named(FieldsNamed)`: Cấu trúc có tên trường truyền thống (`struct User { id: u64 }`), nơi mỗi `Field` có `ident: Some(Ident)`.
   - `Fields::Unnamed(FieldsUnnamed)`: Cấu trúc dạng tuple (`struct PortEndpoint(String, u16)`), nơi `field.ident` luôn là **`None`**! Bất kỳ macro nào ngây thơ viết `field.ident.as_ref().unwrap()` sẽ nổ `panic!` ngay khi người dùng gắn derive lên một tuple struct.
   - `Fields::Unit`: Cấu trúc đơn vị không có ngoặc (`struct AuditMarker;`), có `0` trường dữ liệu.
2. **Thống nhất truy cập trường qua `syn::Member` và cạm bẫy `0usize`**: Khi muốn truy cập giá trị trường `self.<trường>` cho cả Named struct lẫn Tuple struct trong `quote!`, bạn không thể lấy một số nguyên `usize` (`let idx = 0usize;`) rồi nội suy `self.#idx`. Lý do là `quote::ToTokens` cho `usize` phát sinh hậu tố kiểu `Literal::usize_suffixed`, biến đoạn mã thành `self.0usize` — một lỗi cú pháp ngay lập tức! Giải pháp chuẩn của `syn` là dùng **`syn::Index`** (với `index: u32, span: Span`, xuất ra hằng số không hậu tố `0`) bọc trong `syn::Member::Unnamed(index)` cho tuple struct, và `syn::Member::Named(ident)` cho named struct. Cả hai biến thể đều triển khai `quote::ToTokens`, giúp viết chung một dòng `self.#member` sạch sẽ cho cả hai dạng struct!
3. **`syn::Type` chỉ là Cú pháp thô (*Unresolved Syntax*), chưa hề qua Kiểm kiểu**: Trong `syn`, trường `field.ty` có kiểu `syn::Type` — một `enum` gắn cờ `#[non_exhaustive]` gồm `Type::Path`, `Type::Reference`, `Type::Tuple`, `Type::Array`, `Type::Slice`, `Type::Ptr`... Vì macro chạy ở pha mở rộng AST (trước pha phân giải tên nâng cao và kiểm kiểu), `syn` **không hề biết** `String` và `std::string::String` hay một bí danh `type Text = String;` thực chất là cùng một kiểu trong bộ nhớ! Đối với `syn`, `String` là một `Type::Path` có `1` phân đoạn (`segments.len() == 1`), còn `std::string::String` là một `Type::Path` có `3` phân đoạn. Do đó, mọi kiểm tra cấp ngữ nghĩa như *"kiểu trường này có cài `Debug` hay `Serialize` không?"* không thể đoán bằng cách so chuỗi `ty == "String"` trong `syn`, mà phải giao cho trình biên dịch kiểm tra qua ràng buộc trait trong mã sinh ra!
4. **Hạ tầng Tài liệu `///` thành Thuộc tính `#[doc = "..."]`**: Trước khi gọi macro thủ tục, trình biên dịch `rustc` tự động hạ tầng (*lower*) mọi chú thích tài liệu `/// dòng mô tả` thành thuộc tính ngoài `#[doc = " dòng mô tả"]` nằm trong `ast.attrs` và `field.attrs`. Trong `syn` 3.x, bạn kiểm tra `attr.path().is_ident("doc")`, khớp `attr.meta` vào `Meta::NameValue(nv)`, rồi khớp tiếp `nv.value` vào `Expr::Lit(ExprLit { lit: Lit::Str(lit), .. })` để rút chính xác văn bản tài liệu lúc biên dịch.
5. **Bắt buộc nhánh mặc định `_ => ...` trên `syn::Type` và `syn::Expr`**: Vì ngôn ngữ Rust liên tục bổ sung cú pháp mới theo các phiên bản, cả `syn::Type` lẫn `syn::Expr` đều được đánh dấu `#[non_exhaustive]`. Mọi lệnh `match` trên chúng bắt buộc phải có nhánh dự phòng `_ => ...` (như hàm `classify_type` trong `code/ch23/src/main.rs`) để bảo đảm mã của bạn không bị gãy khi thư viện `syn` cập nhật phiên bản nhỏ.

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Giả sử một kỹ sư viết hàm kiểm tra trong derive macro như sau:

```rust,ignore
fn is_string_field(field: &syn::Field) -> bool {
    let ty_str = quote::ToTokens::to_token_stream(&field.ty).to_string();
    ty_str == "String"
}
```

Hãy chỉ ra **ba trường hợp cụ thể** mà hàm `is_string_field` trả về `false` dù trường dữ liệu ở runtime thực chất chính là `std::string::String`, và giải thích nguyên nhân ở tầng đường ống biên dịch `rustc`.

- **Phân tích**:
  1. **Đường dẫn đầy đủ hoặc bí danh nhập khẩu**: Người dùng viết `pub name: std::string::String` hoặc `pub name: alloc::string::String` (hoặc `use std::string::String as Str;` rồi khai báo `name: Str`). Với `syn`, `to_token_stream().to_string()` cho ra `"std :: string :: String"` hoặc `"Str"`, khác hẳn `"String"`.
  2. **Kiểu bí danh (*Type Alias*)**: Người dùng định nghĩa `type CustomerId = String;` rồi khai báo `id: CustomerId`.
  3. **Kiểu bọc qua tham số tổng quát (*Generic Parameter*)**: Người dùng định nghĩa `struct Boxed<T> { val: T }` và khởi tạo `Boxed<String>`. Tại thời điểm derive macro chạy trên `struct Boxed<T>`, `syn` chỉ nhìn thấy định danh cú pháp `T` chứ không biết sau này `T` sẽ được đơn hình hóa thành `String`.
  - **Nguyên nhân cốt lõi**: Macro thủ tục mở rộng trên **AST thô trước pha kiểm tra kiểu và phân giải bí danh của `rustc`**. Vì vậy macro không bao giờ nên tự đoán hành vi dựa vào tên chuỗi của kiểu; thay vào đó hãy sinh mã gọi phương thức trait (như `{:?}` của `Debug` hay `Serialize`) và để `rustc` tự giải quyết bằng hệ thống kiểu!
</details>

---

### 4. Xử lý `Generics` & `split_for_impl()`, Tổng hợp Trait Bounds & Cơ chế `quote!`

Một trong những lỗi phổ biến nhất khiến macro thủ tục chạy tốt trên `struct` đơn giản nhưng gãy ngay khi áp dụng vào mã thật là **bỏ sót tham số tổng quát (*Generics*), tham số vòng đời (`'a`), hằng số tổng quát (`const N: usize`) và mệnh đề `where`**.

Xét hai cấu trúc thực tế trong `code/ch23/src/main.rs`:
1. `pub struct Pair<T: Debug> { pub left: T, pub right: T }` — struct tự khai báo ràng buộc `T: Debug`.
2. `pub struct TaggedEntry<'a, K, V> { pub namespace: &'a str, pub key: K, pub value: V }` — struct **không** gắn `: Debug` lên `K` và `V` tại định nghĩa struct (một thực hành chuẩn mực trong Rust, vì chỉ những thao tác nào cần `Debug` mới nên đòi hỏi `Debug` trên khối `impl`).

Nếu macro của bạn viết ngây thơ `impl DetailedDescription for #name { ... }`, trình biên dịch sẽ từ chối ngay vì thiếu tham số `<'a, K, V>`. Nếu macro tự gắn thô `ast.generics` vào cả hai vế `impl #generics DetailedDescription for #name #generics`, bạn lại rơi vào hai lỗi cú pháp nghiêm trọng:
- Thứ nhất, vế sau `for #name` **cấm** chứa ràng buộc kiểu hay giá trị mặc định (không thể viết `for Pair<T: Debug>` hay `for Node<T = i32>` — chỉ được viết `for Pair<T>`!).
- Thứ hai, `where_clause` không nằm bên trong cặp ngoặc nhọn `<...>` mà phải đứng tách riêng ngay trước thân `{ ... }` của khối `impl`.

Phương thức **`generics.split_for_impl()`** của `syn` giải quyết bài toán tách ba mảnh này chỉ trong một lời gọi:

```text
Từ ast.generics:  <'a: 'static, T: Clone = i32, const N: usize> where T: Send

split_for_impl() tách thành đúng 3 mảnh an toàn:
 ├── 1. impl_generics  ──► <'a: 'static, T: Clone, const N: usize>   (giữ bound, XÓA mặc định `= i32`)
 ├── 2. ty_generics    ──► <'a, T, N>                                 (chỉ tên tham số, XÓA bound & `const`)
 └── 3. where_clause   ──► Some(where T: Send)                        (đặt ngay trước `{` của `impl`)
```

#### Tổng hợp Trait Bounds (`add_debug_bounds`) & Đánh đổi Thiết kế

Tuy nhiên, `split_for_impl()` vẫn chưa đủ đối với `TaggedEntry<'a, K, V>` nếu bản thân khai báo `struct` không viết `K: Debug, V: Debug`. Bên trong thân `describe(&self)`, mã sinh ra gọi `format!("{:?}", self.key)` và `format!("{:?}", self.value)`, đòi hỏi `K: ::std::fmt::Debug` và `V: ::std::fmt::Debug`. Vì thế, trong `code/ch23_macros/src/lib.rs`, hàm `add_debug_bounds` duyệt qua `generics.params`, khớp từng `GenericParam::Type(type_param)` và đẩy thêm ràng buộc `parse_quote!(::std::fmt::Debug)` vào `type_param.bounds` (tính năng `Punctuated::push` của `syn` tự động chèn dấu `+` ngăn cách nếu tham số kiểu đã có bound sẵn!), trong khi giữ nguyên vẹn `GenericParam::Lifetime` và `GenericParam::Const`.

> **Đánh đổi kỹ nghệ cần biết**: Thêm bound `T: Debug` lên *tất cả* tham số kiểu `T` rất gọn và đủ dùng cho phần lớn cấu trúc như `Pair<T>` hay `TaggedEntry<'a, K, V>`. Tuy nhiên, giả sử một struct có trường `marker: PhantomData<T>` thì `PhantomData<T>` cài `Debug` ngay cả khi `T` *không* cài `Debug`! Khi đó, cách tiếp cận tối ưu hơn ở các thư viện lớn như `serde` là đặt ràng buộc trực tiếp lên **kiểu của từng trường** trong mệnh đề `where` (ví dụ `where FieldTy1: Debug, FieldTy2: Debug`) thay vì áp đặt lên mọi tham số `T` — một kỹ thuật nâng cao bạn có thể nhận ra ngay khi đọc mã sinh ra của `serde` bằng `cargo expand`.

#### Cơ chế Dập khuôn Tuyến tính của `quote!` & Các Bẫy Cú pháp Thường gặp

Khác với macro khai báo `macro_rules!` dùng đệ quy TT Muncher vốn dễ tốn chi phí bậc hai lúc biên dịch, macro `quote!` chuyển ma trận thẻ bài thành chuỗi lệnh nối tiếp tuyến tính thông qua trait **`quote::ToTokens`**. Khi sử dụng `quote!`, hãy khắc sâu bốn quy tắc thực chiến sau:

1. **Nội suy `#var` và lặp song song `#( ... ),*`**: Mọi biến có kiểu cài đặt `quote::ToTokens` (như `Ident`, `Type`, `Member`, `TokenStream`, `&str`, `String`, `usize`) đều có thể chèn trực tiếp bằng `#var`. Nếu nhiều danh sách nằm cùng trong một khối lặp `#( ... )*`, `quote!` duyệt đồng bộ từng cặp phần tử và **tự động dừng ngay khi danh sách ngắn nhất kết thúc** — nên lập trình viên phải bảo đảm mọi vector lặp chung có cùng độ dài!
2. **Đường dẫn tuyệt đối `::std::...` để chống đè tên**: Vì macro thủ tục không cách ly đường dẫn kiểu trong không gian gọi, nếu người dùng khai báo một kiểu riêng trùng tên `struct String;` hoặc `macro_rules! format { ... }` trong mô-đun của họ, mã sinh ra gọi `String` hoặc `format!` trần sẽ biên dịch sai hoặc thất bại. Luôn viết đường dẫn bắt đầu bằng dấu hai chấm kép như `::std::string::String` và `::std::format!`.
3. **Bẫy gọi hàm liên kết trên kiểu tổng quát (`<#ty>::method()`)**: Nếu `#field_ty` là `Vec<i32>`, đoạn mẫu `#field_ty::default()` sẽ mở rộng thành `Vec<i32>::default()`, vốn là cú pháp sai vì thiếu dấu `::` trước `<` (turbofish). Cách viết luôn đúng trong `quote!` là bọc ngoặc nhọn `<#field_ty>::default()` hoặc chỉ định rõ trait `<#field_ty as ::core::default::Default>::default()`.
4. **Không sinh biến thừa trên Unit Struct**: Khi mở rộng `struct AuditMarker;` có `0` trường, nếu macro luôn xuất ra `let mut out = ...; out`, trình biên dịch sẽ báo cảnh báo `unused_mut` cho `out` — và sẽ làm trượt CI bật cờ `-D warnings`! Giải pháp sạch nhất trong `ch23_macros` là tách nhánh rõ ràng: nếu `field_lines.is_empty()` thì trả thẳng biểu thức `::std::format!(...)` không cần `let mut out`.

---

### 5. Bảo toàn `Span` qua `quote_spanned!`, Bộ phân tích Tùy biến `Parse` & Tích lũy Đa lỗi `Error::combine`

Sự khác biệt lớn nhất giữa một macro thủ tục viết vội và một macro thủ tục đạt chuẩn sản xuất nằm ở **chất lượng thông báo lỗi** khi người dùng viết sai. Hãy so sánh dấu vết tọa độ lỗi (*Span Trace*) giữa `quote!` thông thường và `quote_spanned!`:

```text
KỊCH BẢN: Người dùng đặt một trường `lock: NonDebugHandle` (KHÔNG cài `Debug`) bên trong struct:

1 | #[derive(DetailedDescription)]     ◄── `Span::call_site()` (dòng 1)
2 | struct ServiceState {
3 |     port: u16,
4 |     lock: NonDebugHandle,          ◄── `field.span()` (dòng 4)
5 | }

[A] Nếu macro dùng `quote!` thường:
    Mọi token sinh ra (`format!`, `"{:?}"`) mang `Span::call_site()`.
    ──► Lỗi E0277 gạch chân DÒNG 1 (`#[derive(DetailedDescription)]`)!
    Nếu struct có 40 trường, người dùng phải tự mò xem trường nào thiếu `Debug`!

[B] Nếu macro dùng `quote_spanned! { field.span() => ... self.#member ... }` (`ch23_macros`):
    Lời gọi `::std::format!` và tham chiếu `self.#member` mang chính `Span` của dòng 4!
    ──► Lỗi E0277 gạch chân ĐÚNG DÒNG 4 (`lock: NonDebugHandle`)!
```

Cơ chế hoạt động của `quote_spanned! { span => ... }` rất thanh lịch: mọi thẻ bài cố định được viết bên trong khối `quote_spanned!` (như `out`, `.`, `push_str`, `::std::format!`) đều được gán tọa độ `span` truyền vào, trong khi các biến nội suy như `#member` vẫn giữ nguyên `Span` gốc của chính nút AST đó. Nhờ vậy trình biên dịch ánh xạ ngược mọi lỗi kiểu phát sinh trong mã sinh ra về đúng dòng khai báo trường bị lỗi trong mã nguồn người dùng.

#### Bộ phân tích Tùy biến `syn::parse::Parse` & Tích lũy Đa lỗi `syn::Error::combine`

Bên cạnh việc phân tích sẵn các khai báo Rust chuẩn như `DeriveInput`, nhiều bài toán siêu lập trình cần đọc một **cú pháp tùy biến gọn nhẹ** (như đặc tả cấu trúc `Name { field: Type, ... }` trong `validate_and_render_schema` của `code/ch23/src/main.rs`). Thư viện `syn` cung cấp trait **`syn::parse::Parse`** gồm đúng một phương thức `fn parse(input: ParseStream<'_>) -> syn::Result<Self>`. Bên trong `Parse`, bạn có hai công cụ mạnh mẽ:
- **`syn::braced!(content in input)`** (cùng `parenthesized!`, `bracketed!`): Tự động mở khóa một `TokenTree::Group` có cặp ngoặc tương ứng và tạo ra một `ParseStream` mới chỉ chứa các thẻ bài bên trong cặp ngoặc đó, tránh hoàn toàn lỗi đếm nhầm độ sâu ngoặc.
- **`content.parse_terminated(RawSchemaField::parse, Token![,])`**: Tự động phân tích danh sách phân cách bởi dấu phẩy, hỗ trợ tự nhiên cả trường hợp danh sách rỗng lẫn trường hợp có dấu phẩy kết thúc (*trailing comma*) đúng chuẩn Rust 2024.

Khi đã chuyển dòng thẻ bài thành cây AST tùy biến, một lỗi thiết kế phổ biến là dùng toán tử `?` để dừng ngay khi gặp trường đầu tiên vi phạm quy tắc nghiệp vụ. Nếu một bảng dữ liệu có `4` lỗi ở `4` trường khác nhau (như vừa có tên bắt đầu bằng `_`, vừa trùng tên trường, vừa dùng kiểu suy luận `_`, vừa chứa con trỏ thô `*const u8`), việc dừng sớm buộc lập trình viên phải sửa và biên dịch lại tới `4` lần liên tiếp!

Phương thức **`syn::Error::combine`** giải quyết dứt điểm trải nghiệm này theo tinh thần *Applicative error accumulation* ([Chương 19](./chuong_19.md)):
1. Khởi tạo biến tích lũy `let mut errors: Option<syn::Error> = None;`.
2. Duyệt **toàn bộ** các trường; mỗi khi phát hiện một vi phạm, tạo một `syn::Error::new_spanned(&node, msg)` gắn đúng `Span` của thẻ bài sai rồi gộp vào `errors` thông qua `existing.combine(err)`.
3. Kết thúc vòng duyệt, nếu `errors` là `Some(combined)`, macro gọi `combined.to_compile_error()` — phương thức này sẽ phát sinh **bốn lời gọi `::core::compile_error!(...)` nối tiếp nhau**, mỗi lời gọi mang chính `Span` riêng của trường tương ứng, giúp `rustc` tô đỏ **cả bốn vị trí cùng một lúc**!

Một chi tiết cài đặt rất tinh tế bên trong `syn` (xác minh trực tiếp trong mã nguồn `syn 3.0.10`) mà bạn cần lưu ý khi viết kiểm thử đơn vị: trait `Display` của `syn::Error` (tức `err.to_string()`) **chỉ in ra thông điệp lỗi đầu tiên**, chứ không nối hết tất cả các lỗi đã gộp! Để lấy danh sách toàn bộ các thông điệp lỗi sau `Error::combine` ở tầng kiểm thử hoặc CLI, bạn phải duyệt qua bộ lặp **`combined.into_iter()`**, vì `syn::Error` cài đặt `IntoIterator<Item = Error>` trả về từng lỗi thành phần riêng lẻ!

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Xem đoạn mã tích lũy lỗi trong một kiểm thử đơn vị dùng `syn`:

```rust,ignore
let mut err = syn::Error::new(span_a, "lỗi trường thứ nhất");
err.combine(syn::Error::new(span_b, "lỗi trường thứ hai"));

let msg = err.to_string();
let tokens = err.to_compile_error().to_string();
let all: Vec<String> = err.into_iter().map(|e| e.to_string()).collect();
```

1. Chuỗi `msg` chứa mấy thông điệp lỗi?
2. Chuỗi `tokens` chứa mấy lời gọi `::core::compile_error!`?
3. Độ dài `all.len()` bằng bao nhiêu?

- **Phân tích**:
  1. `msg` (`Display` của `syn::Error`) **chỉ chứa `1` thông điệp** (`"lỗi trường thứ nhất"`), vì `impl Display for syn::Error` chỉ ghi phần tử `messages[0]` để giữ định dạng ngắn gọn trên giao diện lỗi đơn của thư viện chuẩn.
  2. `tokens` (`to_compile_error()`) chứa **đúng `2` lời gọi** `::core::compile_error!` nối tiếp nhau, mỗi lời gọi giữ nguyên `span_a` và `span_b` riêng biệt để trình biên dịch báo cả hai vị trí cùng lúc.
  3. `all.len()` bằng **`2`**, bởi `IntoIterator` của `syn::Error` tách từng `ErrorMessage` nội bộ thành một giá trị `syn::Error` độc lập. Đây chính là cơ chế mà hàm `validate_and_render_schema` trong `code/ch23/src/main.rs` dùng để thu thập đủ `4` lỗi trên `BrokenSpec`.
</details>

---

### 6. Đối chiếu Liên Ngôn ngữ (`C/C++` vs `Python/JS/Go` vs `Rust 2024`) & Chuẩn mực *Effective Rust*

Cơ chế siêu lập trình dựa trên AST lúc biên dịch của Rust giải quyết một bài toán kinh điển mà mỗi hệ sinh thái ngôn ngữ lại tiếp cận theo một đánh đổi hoàn toàn khác biệt:

| Tiêu chí kỹ nghệ | `C / C++` (`#define` & Templates) | `Python / JavaScript / Go` (`Reflection` & `go generate`) | `Rust 2024` (`proc_macro` + `syn` + `quote`) |
|---|---|---|---|
| **Cấu trúc đầu vào** | C preprocessor: thay thế văn bản thô không hiểu ngoặc hay phạm vi | Python/JS: đọc thuộc tính đối tượng lúc chạy; Go: `go/ast` chạy thành công cụ ngoài sinh tệp `.go` | **`TokenStream` có cây nhóm ngoặc** + AST có kiểu `syn::DeriveInput` |
| **Chi phí lúc chạy (*Runtime*)** | Template: `0` overhead; RTTI: tốn bảng thông tin kiểu | Python/JS: tốn RAM bảng băm `__dict__` và tra cứu động chậm; Go `reflect`: cấp phát interface & boxing | **`0` byte metadata ẩn**, `0` tra cứu động — mã sinh ra nhanh như viết tay |
| **An toàn kiểu & Bộ nhớ** | Tiền xử lý C bỏ qua hệ thống kiểu; lỗi template C++ dài hàng trang | Lỗi thiếu trường hoặc sai kiểu thường chỉ nổ ngoại lệ lúc chạy | **100% mã sinh ra phải vượt qua Type Checker & Borrow Checker** của `rustc` |
| **Báo lỗi & IDE** | Lỗi trong `#define` khó lần ngược vị trí mở rộng gốc | `go generate` ghi hẳn tệp mới vào repo (dễ lệch đồng bộ với mã gốc) | **Không sinh tệp rác trên đĩa**; lỗi chỉ thẳng `Span` gốc nhờ `quote_spanned!` |
| **Chi phí biên dịch** | C++ template nặng làm tăng mạnh thời gian biên dịch | Python/JS không biên dịch; Go biên dịch nhanh nhờ tách bước `go generate` ngoài vòng build | Phải biên dịch trước crate `proc-macro = true` cùng `syn` và `quote` |

#### Chuẩn mực *Effective Rust 2024*: Đối mẫu (`❌`) vs Thực hành Chuẩn (`✅`)

1. **Làm sập trình biên dịch bằng `.unwrap()` hoặc `panic!` bên trong macro**:
   - ❌ **Đối mẫu**: Viết `let ident = field.ident.as_ref().unwrap();` hoặc `panic!("không hỗ trợ enum")` khi thấy dữ liệu không đúng ý. Khi gặp tuple struct hay `enum`, macro nổ panic giữa lúc biên dịch, xả ra thông báo `proc-macro derive panicked` trỏ vào cả dòng `#[derive(...)]` thay vì chỉ ra token sai.
   - ✅ **Chuẩn mực**: Tách phần xử lý sang hàm trả `syn::Result<proc_macro2::TokenStream>`, kiểm tra tường minh cả `Data::Struct`, `Data::Enum`, `Data::Union` lẫn `Fields::Named`, `Fields::Unnamed`, `Fields::Unit`, rồi trả lỗi qua `syn::Error::new_spanned` và `into_compile_error()`.
2. **Dùng chuỗi `format!` thô để nối mã Rust thay vì `quote!`**:
   - ❌ **Đối mẫu**: Dùng `format!("impl {} for {} {{ fn count() -> usize {{ {} }} }}", ...)` để ghép mã nguồn rồi gọi `.parse::<TokenStream>()`. Dễ sót dấu ngoặc nhọn, vỡ chuỗi khi tên trường có tiền tố thô `r#type`, mất toàn bộ `Span`, và không giữ được màu cú pháp trong IDE.
   - ✅ **Chuẩn mực**: Dùng `quote!` hoặc `quote_spanned!` kết hợp `syn::Member`, `syn::Index`, `quote::format_ident!` và đường dẫn tuyệt đối `::std::...` để sinh mã trực tiếp ở dạng `TokenStream` sạch sẽ và an toàn cú pháp.
3. **Nhồi toàn bộ logic vào `proc_macro::TokenStream` khiến không thể viết unit test**:
   - ❌ **Đối mẫu**: Viết 200 dòng phân tích AST và sinh mã nằm chết bên trong `pub fn my_derive(input: proc_macro::TokenStream) -> proc_macro::TokenStream`. Muốn kiểm tra chỉ có cách dựng dự án phụ hoặc chạy `trybuild` nặng nề, không thể viết `#[test]` nhanh gọn.
   - ✅ **Chuẩn mực**: Giữ hàm `#[proc_macro_derive]` làm lớp vỏ mỏng `3` dòng chuyển đổi sang `proc_macro2::TokenStream`, đẩy toàn bộ phân tích và sinh mã vào hàm thuần `proc_macro2` (`expand_tokens`) để kiểm thử tức thời mọi nhánh thành công, generic và lỗi biên dịch ngay trong `#[cfg(test)]`.
4. **Dùng `quote!` (mặc định `Span::call_site()`) cho phần truy cập từng trường của struct**:
   - ❌ **Đối mẫu**: Sinh `self.#field_ident` trong khối `quote!` chung khiến mọi lỗi `E0277` (trường thiếu `Debug`, `Clone`, `Serialize`) đổ dồn về dòng gắn `#[derive(...)]`.
   - ✅ **Chuẩn mực**: Dùng `quote_spanned! { entry.span => ... self.#member ... }` để gắn tọa độ `Span` của từng trường lên phép sử dụng trường đó trong mã sinh ra, giúp `rustc` gạch chân chính xác dòng trường vi phạm.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Để thấu hiểu tận gốc cơ chế mà `proc_macro2`, `syn` và `quote` vận hành bên dưới trước khi đi sâu vào hai crate thật `ch23_macros` và `ch23`, hãy tự chạy **5 thí nghiệm độc lập bằng Rust 2024 thuần thư viện chuẩn (`std`)** dưới đây. Mỗi thí nghiệm tái hiện một lát cắt cốt lõi trong đường ống macro thủ tục và đều biên dịch trực tiếp được với `rustc --edition 2024`.

### Thí nghiệm 1: Giải phẫu Luồng Thẻ bài `Lexer -> TokenTree` & Kiểm tra Cân bằng Ngoặc

Thí nghiệm này mô phỏng chính xác giai đoạn đầu của `rustc` và `proc_macro2`: biến văn bản thô thành cây `TokenTree` phân cấp gồm `Ident`, `Punct`, `Literal` và `Group` (các cặp ngoặc lồng nhau), đồng thời chứng minh lý do ngoặc không cân bằng luôn bị chặn trước khi macro thực thi.

```rust
#[derive(Debug, PartialEq, Eq)]
enum MiniToken {
    Ident(String),
    Punct(char),
    Literal(String),
    Group(char, Vec<MiniToken>),
}

fn tokenize_tree(src: &str) -> Result<Vec<MiniToken>, String> {
    let chars: Vec<char> = src.chars().collect();
    let (tokens, next_pos) = parse_group(&chars, 0, None)?;
    if next_pos != chars.len() {
        return Err("ký tự dư thừa ở cuối luồng".into());
    }
    Ok(tokens)
}

fn parse_group(chars: &[char], mut i: usize, expected_close: Option<char>) -> Result<(Vec<MiniToken>, usize), String> {
    let mut out = Vec::new();
    while i < chars.len() {
        let ch = chars[i];
        if ch.is_whitespace() {
            i += 1;
            continue;
        }
        if let Some(close) = expected_close {
            if ch == close {
                return Ok((out, i + 1));
            }
        }
        match ch {
            '{' | '(' | '[' => {
                let pair = match ch { '{' => '}', '(' => ')', _ => ']' };
                let (inner, after) = parse_group(chars, i + 1, Some(pair))?;
                out.push(MiniToken::Group(ch, inner));
                i = after;
            }
            '}' | ')' | ']' => return Err(format!("dấu đóng `{ch}` không có dấu mở tương ứng")),
            '"' => {
                let start = i;
                i += 1;
                while i < chars.len() && chars[i] != '"' {
                    i += 1;
                }
                if i >= chars.len() {
                    return Err("chuỗi ký tự không đóng ngoặc kép".into());
                }
                let lit: String = chars[start..=i].iter().collect();
                out.push(MiniToken::Literal(lit));
                i += 1;
            }
            c if c.is_ascii_alphabetic() || c == '_' => {
                let start = i;
                while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                    i += 1;
                }
                out.push(MiniToken::Ident(chars[start..i].iter().collect()));
            }
            c if c.is_ascii_digit() => {
                let start = i;
                while i < chars.len() && chars[i].is_ascii_digit() {
                    i += 1;
                }
                out.push(MiniToken::Literal(chars[start..i].iter().collect()));
            }
            c => {
                out.push(MiniToken::Punct(c));
                i += 1;
            }
        }
    }
    match expected_close {
        Some(c) => Err(format!("thiếu dấu đóng `{c}` cuối nhóm")),
        None => Ok((out, i)),
    }
}

fn main() {
    let valid = tokenize_tree("pub struct Device { port: u16, tags: [u8; 4] }").unwrap();
    // Ở tầng gốc chỉ có 4 TokenTree: `pub`, `struct`, `Device`, và 1 Group `{ ... }`!
    // Bên trong `{ ... }` có 7 TokenTree (`port`, `:`, `u16`, `,`, `tags`, `:`, và 1 Group `[u8; 4]`).
    assert_eq!(valid.len(), 4);
    assert!(matches!(&valid[3], MiniToken::Group('{', inner) if inner.len() == 7));

    let broken = tokenize_tree("struct Broken { port: u16").unwrap_err();
    assert!(broken.contains("thiếu dấu đóng `}`"));
    println!("Thí nghiệm 1 OK: {} nút gốc, lỗi ngoặc bị chặn: {}", valid.len(), broken);
}
```

### Thí nghiệm 2: Phân tích Luồng Thẻ bài thành Cây AST `DeriveInput` (`Named` vs `Tuple` vs `Unit`)

Thí nghiệm này minh họa bước chuyển tiếp từ dòng thẻ bài tuyến tính sang cây cú pháp trừu tượng có kiểu rõ ràng giống `syn::DeriveInput`, làm rõ vì sao `field.ident` phải là `Option<String>` và vì sao kiểu trường vẫn chỉ là chuỗi cú pháp chưa phân giải.

```rust
#[derive(Debug, PartialEq, Eq)]
enum MiniFields {
    Named(Vec<(String, String)>),
    Unnamed(Vec<String>),
    Unit,
}

#[derive(Debug, PartialEq, Eq)]
struct MiniDeriveInput {
    is_pub: bool,
    kind: &'static str,
    ident: String,
    fields: MiniFields,
}

fn parse_struct_ast(src: &str) -> Result<MiniDeriveInput, String> {
    let trimmed = src.trim();
    let (is_pub, rest) = match trimmed.strip_prefix("pub ") {
        Some(r) => (true, r.trim()),
        None => (false, trimmed),
    };
    let rest = rest
        .strip_prefix("struct ")
        .ok_or_else(|| String::from("chỉ hỗ trợ `struct`, không hỗ trợ `enum`/`union`"))?
        .trim();

    if let Some(brace_pos) = rest.find('{') {
        let ident = rest[..brace_pos].trim().to_string();
        let body = rest[brace_pos + 1..]
            .strip_suffix('}')
            .ok_or_else(|| String::from("thiếu `}`"))?;
        let mut named = Vec::new();
        for part in body.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            let (fname, fty) = part
                .split_once(':')
                .ok_or_else(|| format!("trường `{part}` thiếu dấu `:`"))?;
            let clean_name = fname.trim().strip_prefix("pub ").unwrap_or(fname.trim());
            named.push((clean_name.to_string(), fty.trim().to_string()));
        }
        return Ok(MiniDeriveInput { is_pub, kind: "struct", ident, fields: MiniFields::Named(named) });
    }

    if let Some(paren_pos) = rest.find('(') {
        let ident = rest[..paren_pos].trim().to_string();
        let inner = rest[paren_pos + 1..]
            .split(')')
            .next()
            .ok_or_else(|| String::from("thiếu `)`"))?;
        let types = inner
            .split(',')
            .map(|s| s.trim().strip_prefix("pub ").unwrap_or(s.trim()).to_string())
            .filter(|s| !s.is_empty())
            .collect();
        return Ok(MiniDeriveInput { is_pub, kind: "struct", ident, fields: MiniFields::Unnamed(types) });
    }

    let ident = rest.trim_end_matches(';').trim().to_string();
    Ok(MiniDeriveInput { is_pub, kind: "struct", ident, fields: MiniFields::Unit })
}

fn main() {
    let named = parse_struct_ast("pub struct Account { pub id: u64, title: std::string::String }").unwrap();
    assert_eq!(named.ident, "Account");
    assert_eq!(
        named.fields,
        MiniFields::Named(vec![
            ("id".into(), "u64".into()),
            ("title".into(), "std::string::String".into()),
        ])
    );

    let tuple = parse_struct_ast("struct Endpoint(String, u16);").unwrap();
    assert_eq!(tuple.fields, MiniFields::Unnamed(vec!["String".into(), "u16".into()]));

    let unit = parse_struct_ast("struct AuditMarker;").unwrap();
    assert_eq!(unit.fields, MiniFields::Unit);
    println!("Thí nghiệm 2 OK: Đã dựng AST cho cả 3 dạng struct.");
}
```

### Thí nghiệm 3: Sinh mã Kiểu `quote!` & Tránh Bẫy `0usize` và `unused_mut`

Thí nghiệm này mô phỏng bộ sinh mã `expand_detailed_description` trong `code/ch23_macros/src/lib.rs`, chứng minh hai chi tiết kỹ thuật tinh tế: chuẩn hóa chỉ số tuple không hậu tố (`self.0` thay vì `self.0usize`) và loại bỏ biến `let mut out` thừa khi struct có `0` trường.

```rust
#[derive(Debug)]
enum MemberKind {
    Named(String),
    Index(u32),
}

impl MemberKind {
    fn as_accessor(&self) -> String {
        match self {
            MemberKind::Named(name) => format!("self.{name}"),
            // Giống syn::Index: xuất số nguyên KHÔNG hậu tố `usize`!
            MemberKind::Index(idx) => format!("self.{idx}"),
        }
    }

    fn label(&self) -> String {
        match self {
            MemberKind::Named(name) => name.clone(),
            MemberKind::Index(idx) => idx.to_string(),
        }
    }
}

fn emit_describe_method(struct_name: &str, members: &[MemberKind]) -> String {
    if members.is_empty() {
        return format!(
            "fn describe(&self) -> String {{\n    format!(\"THỰC THỂ: [{struct_name}]\")\n}}"
        );
    }
    let mut lines = vec![format!(
        "    let mut out = format!(\"THỰC THỂ: [{struct_name}]\");"
    )];
    for m in members {
        lines.push(format!(
            "    out.push_str(&format!(\"\\n  - {}: {{:?}}\", {}));",
            m.label(),
            m.as_accessor()
        ));
    }
    lines.push("    out".into());
    format!("fn describe(&self) -> String {{\n{}\n}}", lines.join("\n"))
}

fn main() {
    let named_code = emit_describe_method("Device", &[MemberKind::Named("port".into())]);
    assert!(named_code.contains("self.port"));

    let tuple_code = emit_describe_method("Port", &[MemberKind::Index(0), MemberKind::Index(1)]);
    assert!(tuple_code.contains("self.0"));
    assert!(tuple_code.contains("self.1"));
    assert!(!tuple_code.contains("0usize"));

    let unit_code = emit_describe_method("Marker", &[]);
    assert!(!unit_code.contains("let mut out"));
    println!("Thí nghiệm 3 OK:\n{}\n---\n{}", named_code, tuple_code);
}
```

### Thí nghiệm 4: Ba Không gian Tên Độc lập & Tổng hợp Trait Bound cho Generics

Thí nghiệm này kiểm chứng hai khái niệm giúp trait `DetailedDescription` và derive macro `DetailedDescription` cùng mang một cái tên không xung đột (tách biệt không gian tên *Type*, *Value*, và *Macro*), đồng thời mô phỏng cơ chế `split_for_impl` + `add_debug_bounds` trên kiểu generic có tham số vòng đời `'a` và hằng số `const N: usize`.

```rust
trait InspectMeta {
    fn summary(&self) -> String;
}

// Macro trùng tên hoàn toàn với trait `InspectMeta` nhờ nằm ở Macro Namespace!
macro_rules! InspectMeta {
    ($ty:ident < $($lt:lifetime),* ; $($gp:ident),* >) => {
        impl<$($lt,)* $($gp: ::std::fmt::Debug),*> InspectMeta for $ty<$($lt,)* $($gp),*> {
            fn summary(&self) -> String {
                format!("Kiểu {} đã tự động gắn Debug bound cho mọi T!", stringify!($ty))
            }
        }
    };
}

// Lưu ý: struct `TaggedBox` KHÔNG cần khai báo `K: Debug, V: Debug` trên định nghĩa struct!
struct TaggedBox<'a, K, V> {
    tag: &'a str,
    key: K,
    val: V,
}

InspectMeta!(TaggedBox<'a; K, V>);

fn main() {
    let item = TaggedBox {
        tag: "sensor",
        key: 7_u32,
        val: "ok",
    };
    let text = item.summary();
    assert!(text.contains("TaggedBox"));
    println!(
        "Thí nghiệm 4 OK ({}, key={}, val={}): {}",
        item.tag, item.key, item.val, text
    );
}
```

### Thí nghiệm 5: Tích lũy Đa lỗi Gắn `Span` (Mô phỏng `syn::Error::combine`)

Thí nghiệm cuối mô phỏng chính xác mẫu `Error::combine` trong `code/ch23/src/main.rs`: kiểm định tất cả các trường của một bản ghi cấu hình trong một lượt duy nhất, tích lũy toàn bộ chẩn đoán kèm vị trí dòng/cột (`Span`) thay vì bỏ cuộc ngay tại trường lỗi đầu tiên.

```rust
use std::collections::HashSet;

#[derive(Debug, Clone, PartialEq, Eq)]
struct SpanError {
    line: usize,
    column: usize,
    message: String,
}

#[derive(Default)]
struct ErrorAccumulator {
    items: Vec<SpanError>,
}

impl ErrorAccumulator {
    fn combine(&mut self, err: SpanError) {
        self.items.push(err);
    }

    fn to_compile_errors(&self) -> Vec<String> {
        self.items
            .iter()
            .map(|e| format!("::core::compile_error!(\"[dòng {}:{}] {}\");", e.line, e.column, e.message))
            .collect()
    }
}

fn check_fields(fields: &[(&str, &str, usize, usize)]) -> Result<(), ErrorAccumulator> {
    let mut acc = ErrorAccumulator::default();
    let mut seen = HashSet::new();

    for &(name, ty, line, col) in fields {
        if name.starts_with('_') {
            acc.combine(SpanError {
                line,
                column: col,
                message: format!("tên trường `{name}` không được bắt đầu bằng `_`"),
            });
        }
        if !seen.insert(name) {
            acc.combine(SpanError {
                line,
                column: col,
                message: format!("trường `{name}` bị khai báo trùng lặp"),
            });
        }
        if ty == "_" || ty.starts_with('*') {
            acc.combine(SpanError {
                line,
                column: col + name.len() + 2,
                message: format!("kiểu `{ty}` bị cấm trong schema an toàn"),
            });
        }
    }

    if acc.items.is_empty() { Ok(()) } else { Err(acc) }
}

fn main() {
    let bad_fields = [
        ("_secret", "u8", 2, 5),
        ("port", "u16", 3, 5),
        ("port", "_", 4, 5),
        ("raw", "*const u8", 5, 5),
    ];
    let errs = check_fields(&bad_fields).unwrap_err();
    let emitted = errs.to_compile_errors();
    assert_eq!(emitted.len(), 4);
    assert!(emitted[2].contains("kiểu `_`"));
    println!("Thí nghiệm 5 OK — Tích lũy {} lỗi cùng lúc:\n{}", emitted.len(), emitted.join("\n"));
}
```

---

### Giải phẫu Kiến trúc Workspace `ch23_macros` + `ch23` & Bất biến Cần Kiểm chứng

> **Mã nguồn chuẩn thực hành đầy đủ (`code/ch23_macros/src/lib.rs` và `code/ch23/src/main.rs`)**: Cài đặt hoàn chỉnh bộ đôi crate proc-macro và ứng dụng kiểm định AST không `unsafe` (`#![forbid(unsafe_code)]`), `0` `#[allow(dead_code)]`, chạy tất định ngoại tuyến, có **8 unit tests** thuần `proc_macro2` ngay trong `ch23_macros` và **24 unit tests** trong `ch23`. Chạy `cd code && cargo run -p ch23` và `cd code && cargo test -p ch23 -p ch23_macros` để kiểm chứng toàn bộ.

Hãy quan sát cách hai crate phối hợp chặt chẽ trong workspace thực tế:

#### 1. Tệp `code/ch23_macros/Cargo.toml` và `code/ch23_macros/src/lib.rs`

```toml
[package]
name = "ch23_macros"
version = "0.1.0"
edition = "2024"

[lib]
proc-macro = true

[dependencies]
syn = "3"
quote = "1"
proc-macro2 = "1"
```

Cấu trúc xử lý bên trong `code/ch23_macros/src/lib.rs` tuân theo chuẩn mực tách lớp công nghiệp:

```rust
// Trích đoạn kiến trúc lõi trong code/ch23_macros/src/lib.rs
#[proc_macro_derive(DetailedDescription)]
pub fn detailed_description_derive(input: TokenStream) -> TokenStream {
    expand_tokens(proc_macro2::TokenStream::from(input))
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

fn expand_tokens(input: proc_macro2::TokenStream) -> syn::Result<proc_macro2::TokenStream> {
    let ast: DeriveInput = syn::parse2(input)?;
    expand_detailed_description(&ast)
}
```

Bốn bất biến quan trọng được bảo vệ ngay tại `ch23_macros`:
1. **Phân tích thống nhất ba dạng `struct` & từ chối `enum`/`union` bằng `syn::Error::new_spanned`**: Hàm `expand_detailed_description` hỗ trợ cả `Fields::Named`, `Fields::Unnamed` (sử dụng `syn::Index` để tránh `self.0usize`) lẫn `Fields::Unit`, đồng thời từ chối `Data::Enum` và `Data::Union` bằng lỗi gắn đúng tên kiểu chứ không bao giờ `panic!`.
2. **Bảo toàn tọa độ lỗi từng trường với `quote_spanned!`**: Mỗi dòng định dạng `self.#member` được đặt trong `quote_spanned! {entry.span=> ... }`, bảo đảm mọi lỗi `E0277` (chẳng hạn trường thiếu `Debug`) trỏ chính xác đến dòng khai báo trường đó.
3. **Tránh cảnh báo `unused_mut` trên Unit Struct**: Khi `field_lines.is_empty()` (`AuditMarker` hoặc `struct Empty {}`), macro phát sinh thẳng `::std::format!(...)` thay vì `let mut out = ...; out`, giữ mã sinh ra sạch 100% dưới cờ `-D warnings`.
4. **Hỗ trợ đầy đủ Generics, Lifetimes và Doc Comments**: Hàm `add_debug_bounds` bổ sung `::std::fmt::Debug` cho từng `GenericParam::Type`, giữ nguyên `'a` và `const N: usize`, rồi tách `split_for_impl()`. Hàm `extract_doc_summary` gom mọi thuộc tính `#[doc = "..."]` thành một dòng mô tả tĩnh. Nhờ chạy trên `proc_macro2::TokenStream`, toàn bộ `8` unit tests trong `ch23_macros/src/lib.rs` kiểm chứng trực tiếp mã đầu ra mà không cần cầu nối `rustc`.

#### 2. Tệp `code/ch23/Cargo.toml` và `code/ch23/src/main.rs`

```toml
[package]
name = "ch23"
version = "0.1.0"
edition = "2024"

[dependencies]
ch23_macros = { path = "../ch23_macros" }
syn = "3"
quote = "1"
```

Lưu ý chi tiết phụ thuộc rất đáng chú ý: tệp `code/ch23/Cargo.toml` chỉ khai báo `ch23_macros`, `syn` và `quote` (không phụ thuộc trực tiếp vào `proc-macro2`). Dù vậy, mô-đun `syn::buffer::Cursor` và `syn::parse::Parser` cho phép `ch23` phân tích sâu mọi cấu trúc thẻ bài lẫn AST:
1. **Phần 1 (`DetailedDescription` & 5 kiểu dữ liệu thật)**: Gồm `NetworkDevice` (named struct có doc comment), `Pair<T: Debug>` (generic giữ nguyên bound sẵn), `TaggedEntry<'a, K, V>` (chứng minh macro tự thêm bound `Debug` mà struct gốc không cần ghi và vẫn bảo toàn `'a`), `PortEndpoint(String, u16)` (tuple struct dùng `syn::Index`) và `AuditMarker` (unit struct `0` trường).
2. **Phần 2 (`inspect_tokens` & `TokenStats`)**: Dùng `syn::parse::Parser::parse_str` kết hợp `syn::buffer::Cursor` (`any_group`, `ident`, `literal`, `punct`, `lifetime`) để đo đếm số lượng nhóm ngoặc, độ sâu lồng nhau tối đa và phân loại mọi thẻ bài lá trước khi dựng cây AST.
3. **Phần 3 (`inspect_ast`, `classify_type`, `AstSummary`)**: Trích xuất toàn bộ mức hiển thị `Visibility::Public`, doc comment, `GenericSummary` (tách riêng `lifetimes`, `type_params`, `const_params`, `has_where_clause`) và `TypeShape` (`Path`, `Reference`, `Tuple`, `Array`, `Slice`, `Pointer`, `Other`).
4. **Phần 4 (`validate_and_render_schema`)**: Cài đặt bộ phân tích tùy biến `syn::parse::Parse` cho cấu trúc `Name { field: Type, ... }` thông qua `syn::braced!` và `Punctuated::parse_terminated`, tích lũy toàn bộ lỗi (tên bắt đầu bằng `_`, khai báo trùng tên bằng `HashSet<&Ident>`, kiểu cấm `_` hoặc con trỏ thô) bằng `syn::Error::combine`, rồi sinh ngược `pub struct` bằng `quote!` và kiểm định khứ hồi lại qua `syn::parse2::<DeriveInput>`. Toàn bộ `24` unit tests trong `ch23` phủ trọn mọi tình huống chuẩn, biên rỗng, dấu phẩy cuối, tuple/unit struct, đa lỗi và cú pháp sai.

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Khi lập trình và gỡ lỗi Macro thủ tục trong Rust 2024, bạn sẽ thường xuyên bắt gặp sáu nhóm chẩn đoán biên dịch và lỗi cấu hình đặc thù dưới đây:

| Mã lỗi / Nhóm lỗi | Thông báo mẫu từ trình biên dịch | Nguyên nhân cốt lõi | Cách khắc phục nhanh |
|---|---|---|---|
| **E0277** | `the trait bound 'NotTokens: quote::ToTokens' is not satisfied` (hoặc `... does not implement Debug`) | Biến nội suy `#var` trong `quote!` không cài `ToTokens` (vd `FieldSpec` tự tạo), hoặc trường struct thiếu `Debug` tại mã sinh ra. | Đảm bảo biến đưa vào `#var` là nút `syn`, `Ident`, `Member`, `TokenStream` hoặc chuỗi/số nguyên thủy; gắn `quote_spanned!` để chỉ thẳng dòng trường thiếu `Debug`. |
| **E0404** | ``expected trait, found derive macro `DetailedDescription` `` | Mã macro sinh ra `impl DetailedDescription for ...` (không đường dẫn), nhưng ở mô-đun gọi chỉ nhập derive macro mà chưa đưa `trait DetailedDescription` vào phạm vi. | Đưa trait vào phạm vi bằng `use crate::DetailedDescription;` hoặc đóng gói qua crate mặt tiền dùng đường dẫn tuyệt đối `::my_crate::DetailedDescription`. |
| **E0412** / **E0433** | `cannot find type 'String' in this scope` / `failed to resolve: use of undeclared crate or module` | Bên trong `quote!`, tác giả viết `String`, `Vec`, `format!` trần thay vì đường dẫn tuyệt đối; hoặc người dùng gọi macro từ mô-đun không nhập prelude chuẩn. | Luôn viết đường dẫn tuyệt đối bắt đầu từ gốc `::std::string::String`, `::std::format!`, `::core::fmt::Debug` trong khối `quote!`. |
| **E0599** | `no method named 'span' found for struct 'syn::Field' in the current scope` | Gọi `field.span()` để truyền vào `quote_spanned!` hoặc `syn::Error::new` nhưng chưa nhập trait mở rộng `Spanned` của `syn`. | Bổ sung `use syn::spanned::Spanned;` ở đầu tệp macro. |
| **E0308** | `mismatched types: expected 'proc_macro::TokenStream', found 'proc_macro2::TokenStream'` | Trả thẳng kết quả của `quote!` hoặc `Error::into_compile_error()` ra khỏi hàm `#[proc_macro_derive]` mà quên chuyển đổi qua ranh giới `proc_macro`. | Gọi `.into()` ở dòng cuối hàm `#[proc_macro_derive]` (hoặc `TokenStream::from(expanded)`). |
| **Lỗi cấu hình / Panic** (không có mã) | `the #[proc_macro_derive] attribute is only usable with crates of the proc-macro crate type` / `procedural macro API is used outside of a procedural macro` | Đặt macro thủ tục ngay trong `main.rs`/`lib.rs` thường, hoặc chạy `proc_macro::TokenStream` trong unit test / ứng dụng thường. | Tách macro sang crate có `[lib] proc-macro = true`; chạy logic phân tích/kiểm thử bằng `proc_macro2::TokenStream` và `syn`. |

### Chẩn đoán Thực tế: Lỗi `E0308` Sai Kiểu `TokenStream`, `E0277` Thiếu `ToTokens` & `E0404` Nhầm Namespace

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (dùng `rust,ignore` để minh hoạ):
use proc_macro::TokenStream;
use quote::quote;

struct CustomMeta {
    label: &'static str,
}

#[proc_macro_derive(Demo)]
pub fn demo_derive(input: TokenStream) -> TokenStream {
    let meta = CustomMeta { label: "v1" };
    // E0277: `CustomMeta` không cài `quote::ToTokens`!
    // E0308: `quote!` trả về `proc_macro2::TokenStream`, không khớp chữ ký `proc_macro::TokenStream`!
    quote! {
        const VERSION: &str = #meta;
    }
}
```

Đầu ra chẩn đoán tiêu biểu từ `rustc`:

```text
error[E0277]: the trait bound `CustomMeta: ToTokens` is not satisfied
  --> src/lib.rs:13:31
   |
13 |         const VERSION: &str = #meta;
   |                               ^^^^^ the trait `ToTokens` is not implemented for `CustomMeta`
   |
   = help: the trait `ToTokens` is implemented for `&str`, `String`, `syn::Ident`, `proc_macro2::TokenStream`, ...
   = note: required for `CustomMeta` to be interpolated inside `quote!`

error[E0308]: mismatched types
  --> src/lib.rs:12:5
   |
9  | pub fn demo_derive(input: TokenStream) -> TokenStream {
   |                                           ----------- expected `proc_macro::TokenStream` because of return type
...
12 | /     quote! {
13 | |         const VERSION: &str = #meta;
14 | |     }
   | |_____^ expected `proc_macro::TokenStream`, found `proc_macro2::TokenStream`
   |
help: call `Into::into` on this expression to convert `proc_macro2::TokenStream` into `proc_macro::TokenStream`
   |
14 |     }.into()
   |      +++++++
```

Và nếu ở crate người dùng, bạn chỉ nhập macro `use ch23_macros::DetailedDescription;` mà quên khai báo hoặc đưa `trait DetailedDescription` vào tầm vực, `rustc` lập tức chặn lại ở mã sinh ra với `E0404`:

```text
error[E0404]: expected trait, found derive macro `DetailedDescription`
 --> src/main.rs:5:10
  |
5 | #[derive(DetailedDescription)]
  |          ^^^^^^^^^^^^^^^^^^^ not a trait
  |
help: a trait with a similar name exists, consider importing it into scope
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ

1. **Macro thủ tục là chương trình biên dịch nạp động trên Host**: Nhận `proc_macro::TokenStream` và trả về `proc_macro::TokenStream`, chạy ở giữa pha phân tích cú pháp và kiểm tra kiểu trên máy biên dịch (Host), bắt buộc nằm trong crate thư viện có `[lib] proc-macro = true` và không thể xuất ra trait hay hàm thường.
2. **Tách lõi `proc_macro2` để kiểm thử độc lập**: `proc_macro::TokenStream` gắn liền với cầu nối nội bộ của `rustc` nên sẽ panic nếu chạy trong `main.rs` hay `#[test]`; mọi phân tích `syn` và sinh mã `quote` nên đặt trong hàm thuần `proc_macro2::TokenStream` để đạt độ phủ unit test cao.
3. **`syn` bóc tách luồng thẻ bài thành cây AST có kiểu (`DeriveInput`)**: Luôn xử lý đủ ba biến thể `Data` (`Struct`, `Enum`, `Union`) và ba biến thể `Fields` (`Named`, `Unnamed`, `Unit`), dùng `syn::Member` + `syn::Index` để truy cập cả trường có tên lẫn tuple struct mà không vướng lỗi `self.0usize`, và nhớ `syn::Type` chỉ mang cú pháp thô trước pha kiểm kiểu.
4. **Hỗ trợ Generics trọn vẹn bằng `split_for_impl()` & `quote_spanned!`**: Tách `(impl_generics, ty_generics, where_clause)`, bổ sung bound cần thiết lên `GenericParam::Type` khi macro phát sinh ràng buộc mới, dùng đường dẫn tuyệt đối `::std::...`, và gắn `quote_spanned! { field.span() => ... }` để giữ tọa độ báo lỗi chính xác.
5. **Báo lỗi có tâm với `syn::Error::new_spanned` và `Error::combine`**: Tuyệt đối không dùng `.unwrap()` hoặc `panic!` trên dữ liệu đầu vào của người dùng; tích lũy mọi lỗi trường vào một `syn::Error` bằng `combine` và xuất qua `into_compile_error()` (lưu ý `Display` chỉ in lỗi đầu tiên, còn `into_iter()` trả về toàn bộ lỗi).

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Bộ đếm Độ sâu Nhóm Ngoặc & Phát hiện Lỗi Mở/Đóng `TokenTree`)**:
   Viết bằng Rust thuần `std` cấu trúc `enum TokenNode` (`Atom(String)` và `Group(char, Vec<TokenNode>)`) và hàm `parse_token_nodes(src: &str) -> Result<(Vec<TokenNode>, usize), String>` trả về cây thẻ bài và độ sâu lồng ngoặc tối đa. Yêu cầu bắt buộc từ chối mọi cặp ngoặc lệch loại (như `( [ ) ]`) hoặc ngoặc mở chưa đóng kèm thông báo lỗi tiếng Việt rõ ràng.
2. **Bài tập 2 (Trung bình — Bộ sinh mã `impl ToJson` Thuần `std` cho Cả `Named` lẫn `Tuple` Struct)**:
   Dựa trên mô hình `StructKind` và `Member` trong `code/ch23/src/main.rs` và `code/ch23_macros/src/lib.rs`, viết hàm `generate_to_json(type_name: &str, kind: AstKind) -> Result<String, String>` nhận khai báo mô tả `Named` (các cặp `(tên_trường, kiểu)`), `Tuple` (danh sách kiểu — sinh truy cập không hậu tố `self.0`, `self.1`), `Unit` (`"{}"`), và từ chối `Enum` bằng thông báo lỗi rõ ràng (không `panic!`). Lưu ý xử lý trường kiểu chuỗi cần dấu nháy còn kiểu số thì không, và giữ nguyên `<T>` nếu struct có tham số tổng quát.
3. **Bài tập 3 (Nâng cao — Bộ phân tích Schema + Tích lũy Đa lỗi Kiểu `syn::Error::combine`)**:
   Cài đặt bộ phân tích văn bản thuần `std` mô phỏng đầy đủ quy trình `validate_and_render_schema` của `code/ch23/src/main.rs`: phân tích chuỗi dạng `"TenStruct { truong_a: KieuA, truong_b: KieuB, }"` (hỗ trợ dấu phẩy cuối và thân rỗng), tách từng trường, kiểm tra đồng thời ba bất biến: (a) tên trường hợp lệ không bắt đầu bằng `_` và không chứa ký tự trống, (b) không trùng lặp tên trường, (c) cấm kiểu `_` hoặc con trỏ thô `*const`/`*mut`. Tất cả lỗi phải được gom vào `DiagnosticBag` (tương đương `syn::Error::combine`) và trả về đầy đủ trong một lần chạy duy nhất; nếu hợp lệ thì sinh khối `pub struct TenStruct { ... }`.

---

### Gợi ý & Lời giải

<details>
<summary><b>Bài tập 1 — Gợi ý</b></summary>

Duyệt chuỗi bằng con trỏ chỉ số `&[u8]` hoặc `Vec<char>`, giữ một ngăn xếp đệ quy qua hàm trợ giúp `parse_block(chars, &mut pos, expected_close)`. Mỗi lần đi sâu vào `'('`, `'['`, hoặc `'{'`, cập nhật `depth = 1 + child_depth`; nếu gặp ký tự đóng không khớp `expected_close`, trả về `Err(...)` ngay lập tức.
</details>

<details>
<summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
#[derive(Debug, PartialEq, Eq)]
enum TokenNode {
    Atom(String),
    Group(char, Vec<TokenNode>),
}

fn matching_close(open: char) -> char {
    match open {
        '(' => ')',
        '[' => ']',
        '{' => '}',
        _ => '\0',
    }
}

fn parse_block(
    chars: &[char],
    pos: &mut usize,
    expected_close: Option<char>,
) -> Result<(Vec<TokenNode>, usize), String> {
    let mut nodes = Vec::new();
    let mut max_depth = 0;

    while *pos < chars.len() {
        let ch = chars[*pos];
        if ch.is_whitespace() {
            *pos += 1;
            continue;
        }
        if let Some(close) = expected_close
            && ch == close
        {
            *pos += 1;
            return Ok((nodes, max_depth));
        }
        match ch {
            '(' | '[' | '{' => {
                *pos += 1;
                let close = matching_close(ch);
                let (inner, child_depth) = parse_block(chars, pos, Some(close))?;
                let current_depth = 1 + child_depth;
                if current_depth > max_depth {
                    max_depth = current_depth;
                }
                nodes.push(TokenNode::Group(ch, inner));
            }
            ')' | ']' | '}' => {
                return Err(format!("gặp dấu đóng `{ch}` không khớp tại vị trí {}", *pos));
            }
            _ => {
                let start = *pos;
                if ch.is_ascii_alphanumeric() || ch == '_' {
                    while *pos < chars.len()
                        && (chars[*pos].is_ascii_alphanumeric() || chars[*pos] == '_')
                    {
                        *pos += 1;
                    }
                } else {
                    *pos += 1;
                }
                let atom: String = chars[start..*pos].iter().collect();
                nodes.push(TokenNode::Atom(atom));
            }
        }
    }

    match expected_close {
        Some(close) => Err(format!("thiếu dấu đóng `{close}` ở cuối luồng")),
        None => Ok((nodes, max_depth)),
    }
}

fn parse_token_nodes(src: &str) -> Result<(Vec<TokenNode>, usize), String> {
    let chars: Vec<char> = src.chars().collect();
    let mut pos = 0;
    parse_block(&chars, &mut pos, None)
}

fn main() {
    let (tree, depth) = parse_token_nodes("struct S { data: Vec<(u8, [u16; 2])> }").unwrap();
    assert_eq!(depth, 3); // `{ ... }` -> `( ... )` -> `[ ... ]`
    assert_eq!(tree.len(), 3); // `struct`, `S`, và 1 Group `{ ... }`

    let mismatched = parse_token_nodes("fn f(x: [u8)] {}").unwrap_err();
    assert!(mismatched.contains("không khớp"));

    let unclosed = parse_token_nodes("struct Incomplete { a: u8").unwrap_err();
    assert!(unclosed.contains("thiếu dấu đóng `}`"));

    println!("Bài tập 1 kiểm chứng xong: độ sâu tối đa = {depth}");
}
```
</details>

<details>
<summary><b>Bài tập 2 — Gợi ý</b></summary>

Với `Tuple`, ánh xạ chỉ số `0..types.len()` sang truy cập `self.0`, `self.1` (tương đương `syn::Index`) và dùng khóa chuỗi `"0"`, `"1"`. Không bao giờ nối chuỗi theo kiểu `self.0usize`. Với `Enum`, trả về `Err(...)` thay vì `panic!`.
</details>

<details>
<summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
#[derive(Debug, Clone)]
enum AstKind {
    Named(Vec<(String, String)>),
    Tuple(Vec<String>),
    Unit,
    Enum,
}

fn generate_to_json(
    type_name: &str,
    generics: Option<&str>,
    kind: AstKind,
) -> Result<String, String> {
    let (impl_gen, ty_gen) = match generics {
        Some(g) => (format!("<{g}: ::std::fmt::Debug>"), format!("<{g}>")),
        None => (String::new(), String::new()),
    };

    let body = match kind {
        AstKind::Enum => {
            return Err(format!("ToJson chỉ hỗ trợ struct, không hỗ trợ enum `{type_name}`"));
        }
        AstKind::Unit => String::from("String::from(\"{}\")"),
        AstKind::Named(fields) => {
            if fields.is_empty() {
                String::from("String::from(\"{}\")")
            } else {
                let entries: Vec<String> = fields
                    .iter()
                    .map(|(name, ty)| {
                        let fmt_expr = if ty == "String" || ty == "&str" {
                            format!("format!(\"\\\"{name}\\\": \\\"{{}}\\\"\", self.{name})")
                        } else {
                            format!("format!(\"\\\"{name}\\\": {{:?}}\", self.{name})")
                        };
                        fmt_expr
                    })
                    .collect();
                format!(
                    "let parts = vec![{}];\n        format!(\"{{{{{{}}}}}}\", parts.join(\", \"))",
                    entries.join(", ")
                )
            }
        }
        AstKind::Tuple(types) => {
            if types.is_empty() {
                String::from("String::from(\"[]\")")
            } else {
                let entries: Vec<String> = types
                    .iter()
                    .enumerate()
                    .map(|(idx, ty)| {
                        if ty == "String" || ty == "&str" {
                            format!("format!(\"\\\"{{}}\\\"\", self.{idx})")
                        } else {
                            format!("format!(\"{{:?}}\", self.{idx})")
                        }
                    })
                    .collect();
                format!(
                    "let parts = vec![{}];\n        format!(\"[{{}}]\", parts.join(\", \"))",
                    entries.join(", ")
                )
            }
        }
    };

    Ok(format!(
        "impl{impl_gen} ToJson for {type_name}{ty_gen} {{\n    fn to_json(&self) -> String {{\n        {body}\n    }}\n}}"
    ))
}

fn main() {
    let named = generate_to_json(
        "Pair",
        Some("T"),
        AstKind::Named(vec![("left".into(), "T".into()), ("right".into(), "T".into())]),
    )
    .unwrap();
    assert!(named.contains("impl<T: ::std::fmt::Debug> ToJson for Pair<T>"));
    assert!(named.contains("self.left"));

    let tuple = generate_to_json(
        "Point",
        None,
        AstKind::Tuple(vec!["f32".into(), "f32".into()]),
    )
    .unwrap();
    assert!(tuple.contains("self.0"));
    assert!(tuple.contains("self.1"));
    assert!(!tuple.contains("0usize"));

    let unit = generate_to_json("Marker", None, AstKind::Unit).unwrap();
    assert!(unit.contains("\"{}\""));

    let err = generate_to_json("Color", None, AstKind::Enum).unwrap_err();
    assert!(err.contains("không hỗ trợ enum"));

    println!("Bài tập 2 kiểm chứng xong:\n{named}\n---\n{tuple}");
}
```
</details>

<details>
<summary><b>Bài tập 3 — Gợi ý</b></summary>

Tách hai pha rành mạch giống `validate_and_render_schema` trong `code/ch23/src/main.rs`: Pha 1 phân tích cú pháp ngoặc `{ ... }` và dấu `:`, `,`; Pha 2 lặp qua tất cả trường và gọi `bag.combine(...)` cho mỗi vi phạm thay vì `return Err(...)` sớm, bảo đảm phát hiện đồng thời tên `_`, trùng tên và kiểu cấm.
</details>

<details>
<summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
use std::collections::HashSet;

#[derive(Debug, Default, PartialEq, Eq)]
struct DiagnosticBag {
    errors: Vec<String>,
}

impl DiagnosticBag {
    fn combine(&mut self, msg: String) {
        self.errors.push(msg);
    }

    fn is_empty(&self) -> bool {
        self.errors.is_empty()
    }
}

fn is_valid_ident(s: &str) -> bool {
    let mut chars = s.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    (first.is_ascii_alphabetic() || first == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn validate_and_emit_schema(source: &str) -> Result<String, Vec<String>> {
    let trimmed = source.trim();
    let open = trimmed
        .find('{')
        .ok_or_else(|| vec![String::from("thiếu dấu `{` mở thân schema")])?;
    let struct_name = trimmed[..open].trim();
    if !is_valid_ident(struct_name) || struct_name.starts_with('_') {
        return Err(vec![format!("tên struct `{struct_name}` không hợp lệ")]);
    }
    let body = trimmed[open + 1..]
        .strip_suffix('}')
        .ok_or_else(|| vec![String::from("thiếu dấu `}` đóng thân schema")])?;

    let mut parsed_fields = Vec::new();
    for raw_entry in body.split(',') {
        let entry = raw_entry.trim();
        if entry.is_empty() {
            continue; // Hỗ trợ trailing comma và thân rỗng `{}`
        }
        let (fname, fty) = entry
            .split_once(':')
            .ok_or_else(|| vec![format!("trường `{entry}` thiếu dấu `:`")])?;
        parsed_fields.push((fname.trim(), fty.trim()));
    }

    let mut bag = DiagnosticBag::default();
    let mut seen = HashSet::new();

    for (idx, &(fname, fty)) in parsed_fields.iter().enumerate() {
        let pos = idx + 1;
        if !is_valid_ident(fname) {
            bag.combine(format!("trường #{pos} `{fname}` không phải định danh hợp lệ"));
        } else if fname.starts_with('_') {
            bag.combine(format!("trường #{pos} `{fname}` không được bắt đầu bằng `_`"));
        }
        if !seen.insert(fname) {
            bag.combine(format!("trường #{pos} `{fname}` bị khai báo trùng lặp"));
        }
        if fty == "_" || fty.starts_with('*') {
            bag.combine(format!("trường #{pos} dùng kiểu bị cấm `{fty}`"));
        }
    }

    if !bag.is_empty() {
        return Err(bag.errors);
    }

    let lines: Vec<String> = parsed_fields
        .iter()
        .map(|(n, t)| format!("    pub {n}: {t},"))
        .collect();
    if lines.is_empty() {
        Ok(format!("pub struct {struct_name} {{}}"))
    } else {
        Ok(format!("pub struct {struct_name} {{\n{}\n}}", lines.join("\n")))
    }
}

fn main() {
    let ok = validate_and_emit_schema("DeviceSpec { host: String, port: u16, }").unwrap();
    assert!(ok.contains("pub struct DeviceSpec"));
    assert!(ok.contains("pub port: u16,"));

    let empty = validate_and_emit_schema("EmptySpec {}").unwrap();
    assert_eq!(empty, "pub struct EmptySpec {}");

    let errs = validate_and_emit_schema(
        "BadSpec { _id: u8, port: u16, port: _, ptr: *const u8 }",
    )
    .unwrap_err();
    assert_eq!(errs.len(), 4);
    assert!(errs[0].contains("_id"));
    assert!(errs[1].contains("trùng lặp"));
    assert!(errs[2].contains("`_`"));
    assert!(errs[3].contains("*const u8"));

    println!("Bài tập 3 kiểm chứng xong — Đã tích lũy đủ {} lỗi:\n{:?}", errs.len(), errs);
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Lukas Wirth — *The Little Book of Rust Macros* (<https://veykril.github.io/tlborm/>): macro khai báo, TT muncher & Macro Hygiene.
2. Eugene Kohlbecker, Daniel P. Friedman, Matthias Felleisen & Bruce Duba — *Hygienic Macro Expansion* (ACM LFP, 1986).
3. David Tolnay — *`syn`, `quote` & `proc_macro2` Architecture* (<https://docs.rs/syn/>) & *The Rust Reference: Procedural Macros*.
