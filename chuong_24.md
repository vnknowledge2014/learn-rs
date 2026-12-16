# Chương 24: Chế tạo Macro: Custom Derive, Thuộc tính và Macro dạng hàm (Custom Derive, Attribute & Function-like Macros)

## Giới thiệu & Mục tiêu học tập

Trong các hệ thống tài chính và dịch vụ hạ tầng quy mô lớn, ba nhóm sự cố vận hành dai dẳng nhất hiếm khi bắt nguồn từ thuật toán phức tạp, mà thường nảy sinh từ những đoạn mã lặp lại nhàm chán nơi kỷ luật thủ công của con người bị xói mòn theo thời gian. Sự cố thứ nhất là **rò rỉ dữ liệu nhạy cảm qua nhật ký**: một kỹ sư bổ sung trường `pin_code` hay `session_secret` vào một `struct` cấu hình người dùng rồi quên cập nhật hàm xuất nhật ký thủ công (hoặc dùng nhầm `#[derive(Debug)]`), khiến mật khẩu hoặc khóa phiên trôi thẳng vào hệ thống thu thập log tập trung dưới dạng văn bản thuần. Sự cố thứ hai là **lỗ hổng vượt quyền tại ranh giới hàm xử lý**: khi hệ thống mở rộng thêm hàng chục điểm cuối quản trị, chỉ cần một hàm mới quên dán đoạn kiểm tra vai trò ở dòng đầu tiên — hoặc một câu lệnh `return` sớm vô tình nhảy qua lớp ghi nhận kiểm toán phía cuối — toàn bộ tuyến phòng thủ bảo mật lập tức hở sườn. Sự cố thứ ba mang dáng dấp của **lệch pha cấu hình lúc chạy** (gợi nhớ bài học đắt giá từ sự cố mất 440 triệu USD của Knight Capital Group năm 2012 liên quan đến cờ cấu hình cũ và cấu hình thiếu kiểm chứng ở [Chương 20](./chuong_20.md)): một tệp cấu hình khai báo trùng khóa khiến dòng sau âm thầm ghi đè dòng trước, hoặc đặt cổng mạng vượt giới hạn `65535` nhưng lỗi chỉ bùng phát lúc nửa đêm khi dịch vụ khởi động lại trên máy chủ thật.

Ở [Chương 21](./chuong_21.md) và [Chương 22](./chuong_22.md), bạn đã làm chủ `macro_rules!` và hiểu cơ chế vệ sinh tên biến cũng như mô hình khớp mẫu theo thẻ bài. Sang [Chương 23](./chuong_23.md), bạn đã bước qua ngưỡng cửa của siêu lập trình thủ tục (*procedural metaprogramming*): tách mã sinh mã vào một `crate` riêng mang cờ `proc-macro = true`, dùng `syn` để bóc tách Cây cú pháp trừu tượng (*Abstract Syntax Tree — AST*) thành `DeriveInput`, và dùng `quote!` để dập khuôn mã Rust mới. Tuy nhiên, hiểu riêng lẻ cách đọc một `struct` mới chỉ là một phần ba bức tranh. Trong hệ sinh thái Rust công nghiệp — từ `serde`, `tokio`, `sqlx` cho tới `thiserror` và `clap` — sức mạnh thực sự đến từ sự phối hợp nhịp nhàng của **Bộ ba Macro Thủ tục (*The Trinity of Procedural Macros*)**: **Custom Derive (`#[derive(...)]`)**, **Attribute-like Macro (`#[attr(...)]`)** và **Function-like Macro (`name!(...)`)**.

Chương này đưa bạn đi xuyên suốt kiến trúc nội bộ của trình biên dịch `rustc` khi nạp và chạy bộ ba macro thủ tục trên nền tảng kiến thức từ [Chương 12](./chuong_12.md) (trait, generic và không gian mô-đun) cùng [Chương 20](./chuong_20.md) (mô hình hóa bất biến). Bạn sẽ thấy chính xác ranh giới giữa máy biên dịch (*Host*) và máy đích (*Target*), lý do tồn tại của cầu nối `proc_macro` và `proc_macro2`, cách bảo toàn vị trí mã nguồn (*Span*) để báo lỗi đỏ đúng dòng sai, nghệ thuật thiết kế thuộc tính bổ trợ (*Helper Attributes*) chống gõ nhầm và chống xung đột, cách bọc hàm an toàn trước cạm bẫy `return` sớm hay `?`, và cách tự viết bộ phân tích `syn::parse::Parse` cho một ngôn ngữ đặc thù miền (*DSL*) bắt lỗi ngay lúc biên dịch. Những kỹ năng này cũng đặt nền móng trực tiếp cho tư duy hiệu năng và cấu trúc dữ liệu ở [Chương 25](./chuong_25.md) trở đi; tra cứu toàn bộ thuật ngữ Việt–Anh tại [GLOSSARY.md](./GLOSSARY.md).

Mục tiêu học tập của chương này:
- Phân biệt chữ ký hàm, quyền sửa mã gốc và phạm vi của ba loại macro thủ tục.
- Theo dõi vòng đời TokenStream, Span và cơ chế mở rộng macro trong trình biên dịch rustc.
- Thiết kế Custom Derive cùng thuộc tính bổ trợ parse_nested_meta và giữ vững generics với split_for_impl.
- Xây dựng Attribute Macro biến đổi hàm, kiểm tra chữ ký và bọc thân hàm an toàn.
- Tự viết bộ phân tích cú pháp Parse cho Function-like DSL để kiểm lỗi lúc biên dịch.
- Áp dụng vệ sinh tên, đường dẫn tuyệt đối, eprintln! và cargo expand để gỡ lỗi macro.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Hãy hình dung quy trình vận hành của một **trung tâm kiểm định hải quan và thanh toán quốc tế**, nơi ba công cụ chuyên biệt đảm nhiệm ba loại can thiệp hoàn toàn khác nhau lên hàng hóa và chứng từ:

```text
┌────────────────────────────────────────────────────────────────────────────────────┐
│           HÌNH TƯỢNG ĐỜI SỐNG: BỘ BA MACRO THỦ TỤC TRONG QUẢN LÝ CHẤT LƯỢNG        │
├────────────────────────────────────────────────────────────────────────────────────┤
│    CON DẤU KIỂM DỊCH     │     TEM CẢM BIẾN NHIỆT ĐỘ     │     MÁY DỊCH NGOẠI TỆ   │
│      (Custom Derive)     │     (Attribute-like Macro)    │     (Function-like)     │
│                          │                               │                         │
│ - Đóng dấu lên vỏ thùng  │ - Dán tem điện tử lên cửa     │ - Đút vào máy một tờ    │
│   hàng nông sản xuất     │   kho lạnh bảo quản vắc-xin   │   phiếu ngoại tệ hoặc   │
│   khẩu nguyên kiện       │ - Tem tự đo quyền mở cửa,     │   cú pháp quy ước riêng │
│ - Thùng hàng gốc giữ     │   ghi nhật ký mọi lượt ra vào │ - Máy kiểm tra tiền giả │
│   nguyên vẹn 100%, không │ - Toàn bộ quy trình vận hành  │   cùng mệnh giá hợp lệ  │
│   hề bị tháo dỡ hay sửa  │   cũ bị BỌC bên trong lớp vỏ  │   ngay lập tức          │
│ - Thùng được cấp thêm    │   kiểm soát mới               │ - Nếu đạt chuẩn, xuất   │
│   bộ hồ sơ thông quan!   │ - Hoặc viết lại hoàn toàn!    │   ra nội tệ chuẩn mực!  │
│ -> CHỈ SINH THÊM TRAIT   │ -> BIẾN ĐỔI / BỌC MÃ GỐC      │ -> DỊCH CÚ PHÁP DSL MỚI │
└──────────────────────────┴───────────────────────────────┴─────────────────────────┘
```

- **Con dấu kiểm dịch giống Custom Derive (`#[derive(SecurityAudit)]`)**: Khi một lô hàng được đóng kiện sẵn (`struct BankAccount`), nhân viên hải quan không được phép đập vỡ thùng hàng để rút bớt linh kiện bên trong. Họ chỉ quan sát nhãn dán trên từng ngăn hàng — ngăn nào ghi công khai (`Plain`), ngăn nào chỉ in bốn chữ số cuối (`#[audit(mask_last4)]`), ngăn nào che hoàn toàn (`#[audit(sensitive)]`), ngăn nào miễn kiểm kê (`#[audit(skip)]`) — rồi đóng con dấu đỏ cấp thêm một tập hồ sơ pháp lý mới (`impl SecurityAudit for BankAccount`). Định nghĩa `struct` ban đầu của bạn vẫn tồn tại nguyên vẹn từng trường và từng kiểu dữ liệu.
- **Tem cảm biến nhiệt độ giống Attribute-like Macro (`#[require_role("admin")]`)**: Khi dán chiếc tem thông minh lên cửa phòng kho (`pub fn safe_transfer(...)`), chiếc tem này đứng ra làm người gác cổng trước khi cánh cửa kịp mở. Nó giữ lại chiếc chìa khóa cửa phòng, tự viết lại quy trình mở cửa thành hai bước: đầu tiên quét thẻ vai trò của người đứng trước cửa; nếu không nằm trong danh sách cho phép thì từ chối ngay tại chỗ; chỉ khi thẻ hợp lệ mới thực thi quy trình bên trong căn phòng cũ. Thậm chí, nếu cần, một Attribute Macro có toàn quyền viết lại hoàn toàn chữ ký hoặc thay thế toàn bộ hàm gốc bằng một hàm hoàn toàn khác.
- **Máy đổi ngoại tệ giống Function-like Macro (`config! { ... }`)**: Bạn không bắt buộc phải truyền vào cấu trúc khai báo chuẩn của ngôn ngữ Rust như `struct` hay `fn`. Bạn có thể thiết kế một khuôn mẫu ký hiệu hoàn toàn mới như `PORT = 8443 in 1..=65535;`, đưa qua khe máy kiểm định `config! { ... }`. Cỗ máy phân tích từng ký hiệu ngay tại quầy biên dịch: chỉ cần viết sai quy tắc chữ hoa, trùng tên tham số hay nhập cổng `70000` vượt ngưỡng `65535`, máy lập tức nhả lại biên lai báo lỗi đỏ ngay tại ký tự sai; khi mọi tham số đều hợp lệ, máy biến đổi toàn bộ ngôn ngữ riêng đó thành cấu trúc `BTreeMap<&'static str, i64>` thuần chuẩn Rust để chạy ở tốc độ gốc.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Kiến trúc Trình biên dịch: Biên giới Host–Target, Cầu nối `proc_macro`–`proc_macro2` & Vòng đời Mở rộng AST

Để thiết kế macro thủ tục không rơi vào trạng thái "đoán mò khi gặp lỗi lạ", bạn phải nắm vững bức tranh vật lý về cách `rustc` nạp và thực thi mã nguồn của một crate `proc-macro = true`. Khác với `macro_rules!` vốn là các quy tắc thay thế cây thẻ bài được chính bộ diễn giải nội tại của `rustc` chạy trực tiếp, **mỗi macro thủ tục là một chương trình Rust đã biên dịch thành mã máy gốc**.

Khi workspace của bạn chứa hai crate — ví dụ `ch24_macros` (`[lib] proc-macro = true`) và `ch24` (crate ứng dụng nhị phân) — Cargo và `rustc` chia tiến trình dựng phần mềm thành hai thế giới tách biệt:

```text
KIẾN TRÚC HOST-VS-TARGET & VÒNG ĐỜI MỞ RỘNG PROCEDURAL MACRO TRONG `rustc`

┌─────────────────────────────────── PHA 1: HOST BUILD (MÁY PHÁT TRIỂN) ───────────────────────────────────┐
│  ch24_macros/src/lib.rs ──► rustc (target = HOST, vd x86_64-linux / aarch64-darwin)                      │
│  (+ syn, quote, proc-macro2)     ──► Biên dịch thành thư viện động: libch24_macros.dylib / .so / .dll    │
└─────────────────────────────────────────────────────┬────────────────────────────────────────────────────┘
                                                      │ dlopen() nạp vào tiến trình `rustc`
                                                      ▼
┌──────────────────────────── PHA 2: TARGET BUILD (BIÊN DỊCH CRATE ỨNG DỤNG `ch24`) ───────────────────────┐
│  ch24/src/main.rs                                                                                        │
│    │                                                                                                     │
│    ▼  [1. Lexer & Parser]                                                                                │
│  Dòng văn bản ──► Cây TokenTree (Group, Ident, Punct, Literal) kèm Span (tệp, dòng, cột)                 │
│    │                                                                                                     │
│    ▼  [2. Macro Expansion Loop — lặp đến khi hết macro chưa mở rộng]                                     │
│  Gặp #[derive(SecurityAudit)] / #[require_role(...)] / config! { ... }                                   │
│    ├──► rustc đóng gói proc_macro::TokenStream gửi qua cầu nối ABI nội bộ sang libch24_macros            │
│    ├──► libch24_macros chuyển proc_macro::TokenStream ──► proc_macro2::TokenStream (vào syn/quote)       │
│    ├──► Hàm Rust của bạn chạy ở TỐC ĐỘ GỐC trên CPU Host (kiểm tra AST, HashSet, miền giá trị...)        │
│    └──► Trả về proc_macro::TokenStream mới (hoặc compile_error!(...) giữ nguyên Span gốc)                │
│    │                                                                                                     │
│    ▼  [3. Name Resolution & HIR] ──► Phân giải tên đường dẫn ::std::..., trait, generic                  │
│    ▼  [4. Type Check & Borrow Check (MIR)] ──► Kiểm tra kiểu, R/W/O và tính an toàn bộ nhớ               │
│    ▼  [5. Codegen LLVM] ──► Sinh mã nhị phân cho TARGET (có thể khác Host, vd wasm32 / arm64-linux)      │
└──────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

Sơ đồ kiến trúc này giải thích đồng thời bốn quy luật tưởng chừng khó hiểu của Rust:

1. **Vì sao không thể viết macro thủ tục ngay trong `main.rs`?** Nếu `ch24/src/main.rs` vừa định nghĩa hàm `#[proc_macro]` vừa gọi hàm đó, `rustc` rơi vào nghịch lý con gà và quả trứng: để biên dịch `main.rs`, trình biên dịch phải gọi hàm macro đó trước, nhưng để gọi hàm macro đó thì nó đã phải biên dịch xong `main.rs` rồi! Việc ép buộc tách macro thủ tục sang một crate thư viện riêng đánh dấu `proc-macro = true` phá vỡ vòng lặp này và minh bạch hóa ranh giới bảo mật ngay trong `Cargo.toml` — vì mã chạy lúc biên dịch có quyền thực thi mã máy tùy ý trên máy lập trình viên hoặc máy chủ CI.
2. **Biên giới kiến trúc Host và Target khi biên dịch chéo (*Cross-compilation*)**: Giả sử bạn ngồi trên máy macOS chip Apple Silicon (`aarch64-apple-darwin`) nhưng biên dịch một ứng dụng nhúng cho vi điều khiển ARM Cortex-M (`thumbv7em-none-eabihf`) hay WebAssembly (`wasm32-wasip1`). Crate ứng dụng được biên dịch cho máy đích *Target*, nhưng crate `ch24_macros` bắt buộc phải được biên dịch thành mã máy gốc của máy phát triển *Host* để `rustc` nạp bằng `dlopen()`. Đó cũng là lý do một crate `proc-macro` luôn liên kết được với `std` của máy Host ngay cả khi crate ứng dụng chạy ở môi trường `#![no_std]` không có bộ cấp phát Heap!
3. **Vì sao tồn tại `proc_macro2` song song với `proc_macro`?** Thư viện lõi `proc_macro` được gắn thẳng với `rustc` và giao tiếp thông qua một biến lưu trữ cục bộ theo luồng (*thread-local bridge*) chỉ được khởi tạo khi `rustc` đang mở rộng macro. Nếu bạn gọi bất kỳ API nào của `proc_macro` (như `"struct A;".parse::<proc_macro::TokenStream>()`) bên trong một bài kiểm thử `#[test]` thông thường hay trong một chương trình nhị phân, chương trình biên dịch bình thường nhưng **panic ngay lúc chạy** với thông báo *"procedural macro API is used outside of a procedural macro"*. Thư viện `proc_macro2` cung cấp một lớp bọc tương thích: khi chạy bên trong macro thật của `rustc`, nó ủy quyền trực tiếp cho `proc_macro` để giữ nguyên vẹn mọi thông tin `Span` của trình biên dịch; khi chạy bên ngoài `rustc` (trong `cargo test`, trình phân tích tĩnh hoặc công cụ kiểm tra mã), nó tự động chuyển sang cài đặt dự phòng bằng Rust thuần túy (*fallback implementation*). Nhờ vậy, khi bạn tách logic sinh mã của `ch24_macros` thành các hàm thuần nhận và trả `proc_macro2::TokenStream` (như `expand_security_audit`, `expand_require_role`, `expand_config`), bạn có thể viết hàng loạt bài kiểm thử `#[test]` ngay bên trong `ch24_macros/src/lib.rs`!
4. **Macro mở rộng trước bước kiểm tra kiểu và phân giải tên**: Tại Giai đoạn 2, `syn` không hề biết `String` hay `SecretKeyMaterial` là kiểu dữ liệu gì, kích thước bao nhiêu byte, hay có cài `Display` hay không. Mọi thứ mà `syn` nhìn thấy chỉ là một chuỗi các định danh (`Ident`), dấu câu (`Punct`), hằng số (`Literal`) và nhóm ngoặc (`Group`). Kiểm tra kiểu, suy luận vòng đời và vay mượn chỉ diễn ra ở Giai đoạn 3 và 4 **sau khi** mọi macro đã mở rộng xong thành mã Rust phẳng.

#### Cấu trúc bốn biến thể của `TokenTree` và cơ chế `Span`

Mọi `TokenStream` — dù ở dạng `proc_macro` hay `proc_macro2` — thực chất không phải là một chuỗi `String` phẳng, mà là một luồng các **Cây thẻ bài (`TokenTree`)** gồm đúng bốn biến thể:
- **`Group`**: Một cặp dấu đóng mở (`(...)`, `[...]`, hoặc `{...}`) chứa bên trong một `TokenStream` con. Chính cấu trúc cây lồng nhau này giúp bộ phân tích không bao giờ phải tự đếm ngoặc nhọn đóng mở bằng tay và miễn nhiễm lỗi cắt nhầm ngoặc bên trong chuỗi ký tự.
- **`Ident`**: Một định danh hợp lệ trong Rust (tên biến, tên kiểu, từ khóa như `fn`, `struct`, `in`).
- **`Punct`**: Một ký tự dấu câu đơn lẻ (`=`, `;`, `:`, `,`, `-`, `.`) kèm cờ `Spacing` (`Joint` nếu dính liền với dấu câu tiếp theo như `..=` hay `::`, hoặc `Alone` nếu đứng tách rời).
- **`Literal`**: Một hằng số nguyên bản như `"admin"`, `8443`, `0x10`, `1_000`, `true` (lưu ý: số âm `-5` trong luồng token được tách thành hai token là `Punct('-')` đứng trước `Literal('5')`!).

Mỗi token trong bốn loại trên đều mang theo một **`Span`** — thẻ tọa độ trỏ ngược về tệp nguồn, dòng và cột nơi người dùng gõ token đó. Khi `syn::Error::new_spanned(&key, ...)` tạo ra một lời gọi `compile_error!("...")` rồi gắn `Span` của `key` lên token của nó, `rustc` ở bước kiểm tra tiếp theo sẽ dùng chính tọa độ `Span` đó để vẽ dấu mũ gạch chân màu đỏ chính xác bên dưới từ khóa bị gõ sai trong tệp nguồn của người dùng thay vì chỉ vào dòng `#[derive(...)]` chung chung.

---

### 2. Giải phẫu Bộ ba Macro Thủ tục: Chữ ký, Quyền hạn & Không gian Tên (*Namespaces*)

Ba loại macro thủ tục trong Rust khác nhau rành mạch ở điểm kích hoạt, dữ liệu đầu vào, số lần mã gốc xuất hiện trong đầu ra và quyền biến đổi đối tượng mục tiêu:

| Đặc điểm kỹ thuật | Custom Derive Macro | Attribute-like Macro | Function-like Macro |
|---|---|---|---|
| **Cú pháp người dùng gọi** | `#[derive(SecurityAudit)]` | `#[require_role("admin")]` | `config! { PORT = 8443; }` |
| **Thuộc tính khai báo** | `#[proc_macro_derive(Name, attributes(...))]` | `#[proc_macro_attribute]` | `#[proc_macro]` |
| **Chữ ký hàm bắt buộc** | `fn(TokenStream) -> TokenStream` | `fn(TokenStream, TokenStream) -> TokenStream` | `fn(TokenStream) -> TokenStream` |
| **Dữ liệu đầu vào nhận được** | Toàn bộ định nghĩa `struct` / `enum` / `union` | `attr`: phần bên trong ngoặc `(...)`; `item`: toàn bộ mục gắn thuộc tính | Bất kỳ luồng token cân bằng ngoặc nào nằm trong cặp ngoặc gọi |
| **Số phận mã gốc ban đầu** | **Giữ nguyên 100%!** Đầu ra của macro chỉ được **nối thêm** vào sau kiểu dữ liệu gốc | **Bị thay thế hoàn toàn!** `rustc` gỡ bỏ cả thuộc tính lẫn `item` gốc rồi thay bằng `TokenStream` macro trả về | **Bị thay thế hoàn toàn!** Lời gọi macro được thay bằng `TokenStream` trả về |
| **Thuộc tính bổ trợ phụ** | Hỗ trợ khai báo `attributes(...)` trên trường/biến thể | Không cần cơ chế này (có thể tự đọc và xóa các thuộc tính con trên `item`) | Không áp dụng (tự do định nghĩa ngữ pháp bên trong dấu ngoặc) |
| **Vị trí gắn hợp lệ** | Chỉ gắn được trên `struct`, `enum`, `union` | Gắn trên `fn`, `impl`, `struct`, `enum`, `mod`, `trait`, `use`... | Vị trí biểu thức, câu lệnh, kiểu, mẫu, hoặc cấp mô-đun (*item*) |

Một câu hỏi kỹ thuật cực kỳ quan trọng: **Tại sao ta có thể vừa viết `pub trait SecurityAudit` vừa viết `use ch24_macros::SecurityAudit;` để gọi `#[derive(SecurityAudit)]` trong cùng một tệp `ch24/src/main.rs` mà không bị trình biên dịch báo lỗi trùng tên `E0255`?**

Câu trả lời nằm ở hệ thống **Ba Không gian Tên độc lập (*Namespaces*)** của Rust:
1. **Không gian Kiểu (*Type Namespace*)**: Chứa `struct`, `enum`, `union`, `trait`, `type` alias và `mod`.
2. **Không gian Giá trị (*Value Namespace*)**: Chứa hàm `fn`, biến cục bộ `let`, hằng số `const`, `static` và hàm dựng biến thể tuple.
3. **Không gian Macro (*Macro Namespace*)**: Chứa `macro_rules!`, derive macro, attribute macro và function-like macro.

Nhờ tách biệt ba không gian này, `trait SecurityAudit` sống trong Không gian Kiểu, còn `#[proc_macro_derive(SecurityAudit)]` sống trong Không gian Macro — giống hệt cách thư viện chuẩn định nghĩa đồng thời `pub trait Debug` và derive macro `Debug`! Tuy nhiên, cũng cần ghi nhớ quy tắc thép của `proc-macro = true`: **một crate macro thủ tục tuyệt đối không được phép xuất khẩu bất kỳ `pub trait`, `pub struct` hay `pub fn` thông thường nào**. Nếu cố viết `pub trait SecurityAudit` bên trong `ch24_macros/src/lib.rs`, `rustc` sẽ từ chối ngay với thông báo `proc-macro crate cannot export any items other than functions tagged with #[proc_macro]`. Do đó, các thư viện sản xuất trong hệ sinh thái Rust luôn dùng mô hình **Crate Mặt tiền (*Facade Crate*)**:
- Crate `my_lib_macros` (`proc-macro = true`) giữ toàn bộ macro thủ tục và sinh mã tham chiếu tới đường dẫn tuyệt đối `::my_lib::SecurityAudit`.
- Crate `my_lib` (crate thư viện thường) định nghĩa `pub trait SecurityAudit` và **tái xuất (*re-export*)** `pub use my_lib_macros::SecurityAudit;`. Người dùng cuối chỉ cần khai báo `my_lib` trong `Cargo.toml` và viết `use my_lib::SecurityAudit;` là nhận được cả trait lẫn derive macro cùng một lúc! Trong bài học hai crate của Chương 24 (`ch24_macros` và `ch24`), `ch24` đóng vai trò người định nghĩa `trait SecurityAudit`, vì thế mã sinh ra giữ tên trait `SecurityAudit` không kèm đường dẫn gốc crate để tránh lỗi phân giải khi `ch24` tự dùng chính macro của mình.

---

### 3. Custom Derive (`#[proc_macro_derive]`), Thuộc tính Bổ trợ (`parse_nested_meta`), Generics & Ràng buộc Trait

Khi `#[derive(SecurityAudit)]` được gắn lên một `struct`, trình biên dịch `rustc` **chỉ cho phép macro sinh thêm mã mới** (như khối `impl SecurityAudit for ...`), tuyệt đối không cho phép chỉnh sửa các trường hay thuộc tính của `struct` gốc. Thế nhưng thực tế luôn đòi hỏi lập trình viên đánh dấu ngữ nghĩa riêng cho từng trường dữ liệu: trường nào được in công khai, trường nào chỉ lộ bốn ký tự cuối (`mask_last4`), trường nào che toàn bộ (`sensitive`), trường nào bỏ qua (`skip`), và trường nào cần đổi nhãn hiển thị (`rename = "..."`).

Đó là lý do tham số `attributes(audit)` trong `#[proc_macro_derive(SecurityAudit, attributes(audit))]` ra đời. Thuộc tính `audit` được gọi là **Thuộc tính Bổ trợ (*Helper Attribute*)** — thuộc loại thuộc tính trơ (*inert attribute*) do macro đăng ký. Nó có hai đặc tính kỹ thuật cốt lõi:
1. Nếu thiếu `attributes(audit)` trong khai báo `#[proc_macro_derive]`, `rustc` không nhận ra `#[audit(...)]` và ném lỗi `cannot find attribute 'audit' in this scope` ngay khi kiểm tra cú pháp.
2. Khác với thuộc tính kích hoạt macro bị tiêu thụ, các thuộc tính bổ trợ `#[audit(...)]` vẫn nằm lại bên trong `field.attrs` của `DeriveInput` được truyền vào macro — và nhiệm vụ của tác giả macro là **đọc sạch, kiểm chứng nghiêm ngặt và báo lỗi nếu người dùng gõ sai**.

#### Xử lý đồng nhất mọi hình thái `struct` bằng `syn::Fields::members()`

Một sai lầm rất phổ biến khi viết Custom Derive là chỉ xử lý `Fields::Named` (struct có tên trường) rồi từ chối hoặc hoảng loạn trên Tuple Struct (`struct ApiToken(String, u32)`) và Unit Struct (`struct UnitPing;`). Thư viện `syn` cung cấp một cơ chế trừu tượng cực kỳ tinh gọn: phương thức `fields.members()` trả về một bộ lặp sinh ra kiểu `syn::Member`:
- Với `Fields::Named`: trả về `Member::Named(ident)` — nội suy `#member` trong `quote!` sinh ra `self.account_number`.
- Với `Fields::Unnamed`: trả về `Member::Unnamed(index)` với kiểu `syn::Index` — nội suy `#member` trong `quote!` sinh ra `self.0` (chỉ số nguyên **không hậu tố kiểu**, tránh lỗi cú pháp `self.0usize` nếu lỡ nội suy thẳng kiểu `usize`!).
- Với `Fields::Unit`: bộ lặp trả về `0` phần tử — tự động sinh ra `::std::vec![]` mà không cần viết nhánh `if/else` đặc biệt nào!

Nhờ ghép cặp `data_struct.fields.iter().zip(data_struct.fields.members())` trong `ch24_macros/src/lib.rs`, một vòng lặp duy nhất xử lý đồng nhất cả ba loại `struct`, đồng thời vẫn từ chối dứt khoát `Data::Enum` và `Data::Union` bằng `syn::Error::new_spanned(name, ...)`.

#### Kiểm chứng nghiêm ngặt `parse_nested_meta` thay vì âm thầm ghi đè

Trong `syn` (v2/v3), phương thức `attr.parse_nested_meta(|meta| ...)` là chuẩn mực hiện đại thay thế cách duyệt cây `Meta` cũ. Khi duyệt các thuộc tính `#[audit(...)]` trên một trường:
- Gặp `#[allow(...)]` hay `#[doc = "..."]` của hệ thống khác: bỏ qua ngay (`if !attr.path().is_ident("audit") { continue; }`).
- Gặp `#[audit(sensitive)]`, `#[audit(mask_last4)]`, `#[audit(skip)]`: hàm `assign_unique_mode` kiểm tra xem trường đó đã được gán chế độ nào trước đó chưa. Nếu lập trình viên lỡ viết `#[audit(sensitive, skip)]` (hoặc gắn hai dòng `#[audit(sensitive)]` và `#[audit(mask_last4)]` trên cùng một trường), thay vì âm thầm để dòng sau đè dòng trước tạo thành lỗ hổng kiểm toán, macro lập tức từ chối lúc biên dịch!
- Gặp `#[audit(rename = "chu_tai_khoan")]`: gọi `meta.value()?.parse::<LitStr>()?` để tiêu thụ dấu `=` và phân tích chuỗi nhãn; từ chối nếu chuỗi rỗng, nếu `rename` lặp lại hai lần, hoặc nếu kết hợp vô nghĩa `#[audit(skip, rename = "...")]`.
- Kiểm tra trùng nhãn đầu ra: tập `seen_labels: HashSet<String>` bắt ngay trường hợp hai trường khác nhau sau khi `rename` lại cho ra cùng một nhãn kiểm toán (ví dụ một trường tên `x` và một trường khác gắn `#[audit(rename = "x")]`).

#### Giải phẫu kỹ thuật `#[audit(mask_last4)]` và bất biến kiểu của `SecretKeyMaterial`

Khi chế độ `MaskLast4` sinh mã trích bốn ký tự cuối:
```text
raw = "Nguyễn"  (UTF-8: 9 byte, nhưng chỉ có count = 6 ký tự Unicode `char`)
raw.chars().count() = 6 > 4  ──►  skip(6 - 4 = 2)  ──►  "uyễn"  ──►  "****uyễn"
raw = "ABCD"    (count = 4 <= 4)                    ──►  "****"  (không để lộ độ dài hay ký tự!)
```
Bằng cách đếm trên bộ lặp ký tự `chars().count()` và dùng chuỗi che cố định `"****"` thay vì lặp số dấu sao theo độ dài chuỗi gốc, mã sinh ra vừa **miễn nhiễm lỗi cắt nhầm biên UTF-8** (không bao giờ `panic!` trên tiếng Việt có dấu), vừa không vô tình rò rỉ độ dài chính xác của mật khẩu hay mã thẻ ngắn!

Đặc biệt hơn nữa, hãy quan sát tác động của hệ thống sinh mã theo nhánh trong `ch24_macros/src/lib.rs`:
- Nhánh `Plain` và `MaskLast4` sinh ra lời gọi `::std::string::ToString::to_string(&self.#member)`, do đó đòi hỏi kiểu của trường đó phải cài đặt `std::fmt::Display`.
- Nhánh `Sensitive` chỉ sinh ra `::std::string::String::from("***ĐÃ ẨN***")`, và nhánh `Skip` không sinh ra bất kỳ dòng mã nào chạm tới `self.#member`.
- Hệ quả bảo mật cực đẹp: kiểu `SecretKeyMaterial([u8; 4])` trong `ch24` **cố ý không cài `Debug` lẫn `Display`** để ngăn chặn tuyệt đối việc lập trình viên vô tình in khóa mật mã bằng `{:?}` hay `{}` ở bất cứ đâu trong dự án — nhưng `VaultSession` chứa `SecretKeyMaterial` vẫn `#[derive(SecurityAudit)]` xanh mượt nhờ gắn `#[audit(sensitive)]` và `#[audit(skip)]`!

#### Bảo toàn `Generics` và `Lifetimes` với `split_for_impl()`

Khi người dùng viết `#[derive(SecurityAudit)] struct AuditEnvelope<T: fmt::Display>` hay `struct BorrowedEvent<'a>`, nếu bạn chỉ viết `impl SecurityAudit for #name`, trình biên dịch sẽ báo lỗi thiếu tham số generic. Gọi `let (impl_generics, ty_generics, where_clause) = ast.generics.split_for_impl();` tách chính xác phần khai báo tham số tại `impl` (kèm cả ràng buộc mặc định và không kèm giá trị mặc định của tham số type), phần tham số kiểu gắn sau `#name` (đã lược bỏ trait bound), và mệnh đề `where` đặt cuối dòng tiêu đề `impl`:

```rust
use quote::quote;

fn emit_impl(ast: &syn::DeriveInput) -> proc_macro2::TokenStream {
    let name = &ast.ident;
    let (impl_generics, ty_generics, where_clause) = ast.generics.split_for_impl();
    quote! {
        impl #impl_generics SecurityAudit for #name #ty_generics #where_clause {
            // ...
        }
    }
}
```

Đoạn mã trên tạo ra cấu trúc chính xác: `impl<'a, T: fmt::Display> SecurityAudit for AuditEnvelope<'a, T> where ...`. Một câu hỏi nâng cao thường gặp: *Có nên tự động chèn thêm ràng buộc `T: Display` vào mọi tham số kiểu `T` bên trong `ast.generics` không?* Các thư viện như `serde` hay chuẩn `#[derive(Debug)]` từng làm vậy (hàm `add_trait_bounds`), nhưng cách đó có một nhược điểm kinh điển: nếu `struct Wrapper<T> { id: u64, #[audit(skip)] _marker: PhantomData<T> }` không dùng `T` để xuất chuỗi mà macro lại tự ý thêm `T: Display`, thì `Wrapper<NonDisplayType>` sẽ bị từ chối oan! Giữ nguyên `split_for_impl()` tôn trọng hoàn toàn ràng buộc tác giả struct khai báo, và khi một trường `Plain` thực sự thiếu `Display`, `rustc` sẽ báo `E0277` trỏ đúng vào trường đó.

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Giả sử bạn định nghĩa hai cấu trúc dữ liệu sau trong crate dùng macro `ch24_macros`:

```rust,ignore
struct RawKey([u8; 32]); // Không cài Debug và không cài Display

#[derive(SecurityAudit)]
struct KeyVault<'a, T> {
    owner: &'a str,
    #[audit(sensitive)]
    secret: RawKey,
    payload: T,
}
```

1. Khi biên dịch `KeyVault<'_, RawKey>`, trình biên dịch có báo lỗi ở trường `secret` không? Nó có báo lỗi ở trường `payload` không? Nếu có, mã lỗi nào xuất hiện và ở giai đoạn nào của `rustc`?
2. Nếu lập trình viên sửa dòng `#[audit(sensitive)]` thành `#[audit(sensitive, skip)]`, lỗi biên dịch xảy ra ở giai đoạn nào — Giai đoạn 2 (Macro Expansion) hay Giai đoạn 4 (Type Check)?

- **Phân tích**:
  1. Trường `secret: RawKey` gắn `#[audit(sensitive)]` **không bao giờ gây lỗi**, vì macro chỉ sinh chuỗi hằng `"***ĐÃ ẨN***"` mà không hề chạm tới `self.secret` hay gọi `ToString::to_string`. Ngược lại, khi sử dụng `KeyVault<'_, RawKey>` (hoặc ngay tại `impl<T> SecurityAudit for KeyVault<'_, T>` vì `T` không có ràng buộc `Display`), trình biên dịch sẽ báo lỗi **`E0277: 'T' doesn't implement 'std::fmt::Display'`** (kéo theo `ToString`) tại **Giai đoạn 4 (Type Check / Trait Solving)** vì nhánh `Plain` sinh ra `ToString::to_string(&self.payload)` trên một `T` không ràng buộc `Display`. Để dùng được cho mọi `T: Display`, tác giả chỉ cần viết `struct KeyVault<'a, T: std::fmt::Display>`.
  2. Khi viết `#[audit(sensitive, skip)]`, lỗi xảy ra ngay tại **Giai đoạn 2 (Macro Expansion)**! Hàm `parse_field_audit` bên trong `ch24_macros` bắt được xung đột trong `parse_nested_meta` và trả về `compile_error!("chỉ được chọn một chế độ kiểm toán cho mỗi trường...")` gắn đúng `Span` của `skip`, chặn biên dịch ngay trước khi phân giải tên hay kiểm tra kiểu kịp chạy.
</details>

---

### 4. Attribute-like Macro (`#[proc_macro_attribute]`): Phân tách `attr` vs `item`, Bọc Hàm (*Decorator*) & Bẫy `return` sớm / `async` / `?`

Khác với Custom Derive chỉ đứng bên lề thêm trait mới, **Attribute-like Macro** nhận vào hai dòng thẻ bài tách biệt — `(attr: TokenStream, item: TokenStream) -> TokenStream` — và nắm quyền tái thiết kế hoàn toàn đối tượng nằm bên dưới nó.

Điểm dễ nhầm lẫn đầu tiên là ranh giới giữa `attr` và `item`:
- Giả sử người dùng viết `#[require_role("admin", "owner")]` ngay phía trên `pub fn safe_transfer(...) -> Result<...> { ... }`.
- `rustc` cắt bỏ chính thuộc tính `#[require_role(...)]` khỏi hàm gốc.
- Tham số `attr` chỉ nhận phần nằm **bên trong ngoặc tròn** của thuộc tính: `"admin", "owner"` (nếu người dùng viết `#[my_attr]` không có ngoặc, `attr` là một `TokenStream` rỗng!).
- Tham số `item` nhận toàn bộ các thuộc tính khác còn lại trên hàm (như `#[inline]`, `/// doc comment`), tầm vực `pub`, chữ ký `fn ...` và khối thân `{ ... }`.

Một câu hỏi thực tế ngay lập tức xuất hiện: **Tại sao lại có lúc `#[proc_macro_attribute]` dùng `Punctuated::<LitStr, Token![,]>::parse_terminated`, có lúc dùng `syn::meta::parser`?**
- Khi tham số thuộc tính là một danh sách thuần các chuỗi vai trò cùng kiểu (`"admin", "owner",`), `Punctuated::<LitStr, Token![,]>::parse_terminated` cho phép hỗ trợ cả dấu phẩy dư cuối dòng (*trailing comma*) một cách tự nhiên.
- Khi thuộc tính mang cấu trúc cặp khóa–giá trị hỗn hợp như `#[route(GET, path = "/users", timeout = 30)]`, hàm tiện ích `syn::meta::parser` hỗ trợ phân tích tương tự `parse_nested_meta` (lưu ý: riêng đối với `attr` của `#[proc_macro_attribute]`, `rustc` không truyền `Span` của cặp ngoặc ngoài `[...]` vào macro nên `meta.error` đôi khi chỉ vào token bên trong thay vì cả cặp ngoặc).

#### Phân tích hai chiến lược biến đổi thân hàm: Tiền kiểm (*Pre-guard*) vs Bọc Closure (*Decorator*)

Khi viết một attribute macro chèn logic xung quanh thân hàm `#original`, bạn đứng trước hai lựa chọn thiết kế cốt lõi, và chọn sai một trong hai sẽ gây ra lỗi biên dịch hoặc lỗ hổng logic âm thầm:

```text
SO SÁNH LUỒNG ĐIỀU KHIỂN: PRE-GUARD TRỰC TIẾP VS BỌC CLOSURE `(|| #original)()`

[Trường hợp A: Pre-Guard (như `#[require_role("admin")]`) — KHÔNG cần hành động Hậu kiểm]
  fn safe_transfer(..., role: &str) -> Result<String, &'static str> {
      if !["admin"].contains(&role) { return Err("Từ chối..."); }  ◄── Chặn ngay tại cổng!
      // Thân gốc `#original` giữ NGUYÊN ở cấp hàm ngoài:
      //  ✓ `return`, toán tử `?`, `async fn` (.await), `-> impl Trait` hoạt động 100%!
      //  ✓ Không tạo closure mới nên không gặp lỗi suy luận kiểu E0282 khi dùng `?`!
  }

[Trường hợp B: Post-Hook / Timing / Audit Commit — BẮT BUỘC xử lý sau khi thân hàm chạy xong]
  ❌ NẾU DÁN THẲNG `#original` RỒI VIẾT LOG PHÍA DƯỚI:
     #original                                   // Nếu thân hàm có `if bad { return Err(...); }`
     audit_commit("xong");                       // ──► BỊ NHẢY CÓC HOÀN TOÀN KHI RETURN SỚM!

  ✅ BỌC THÂN GỐC TRONG CLOSURE (hoặc hàm nội bộ) ĐỂ CÔ LẬP `return`:
     let result = (|| #original)();              // `return` bên trong chỉ thoát khỏi closure!
     audit_commit("xong", &result);              // ──► LUÔN CHẠY 100% DÙ THÂN HÀM RETURN SỚM!
     result
```

Nhìn vào sơ đồ trên, bạn thấy rõ lý do `ch24_macros::require_role` lựa chọn **Chiến lược A (Pre-Guard trực tiếp)** và kiểm tra ba điều kiện tiên quyết ngay lúc biên dịch:
1. Danh sách vai trò không được rỗng, không chứa chuỗi trắng, và **không được khai báo trùng lặp** (tránh rác mã hoặc cấu hình nhầm).
2. Hàm được gắn không phải `const fn` (vì thao tác kiểm tra slice không khả dụng trong ngữ cảnh hằng số ổn định), **không trả về `()`** (`ReturnType::Default`, bảo đảm hàm có kênh trả về lỗi `Result`), và **bắt buộc có tham số mang định danh `role`** trong `func.sig.inputs`.
3. Đặc biệt tinh tế: khối chèn thêm ở đầu hàm **không khai báo bất kỳ tên biến hay `const` cục bộ nào** (`if ![ #( #role_lits ),* ].contains(&role) { ... }`). Vì token sinh từ `parse_quote!` mặc định mang ngữ cảnh tại điểm gọi (`Span::call_site()`), nếu macro tự ý sinh `let allowed = ...;`, biến `allowed` đó sẽ làm che khuất hoặc đụng độ với biến cùng tên `allowed` bên trong hàm của người dùng! Không sinh biến tạm nào triệt tiêu hoàn toàn nguy cơ ô nhiễm tầm vực hàm gốc.
4. Cuối cùng, thông điệp từ chối truy cập được ghép ngay lúc biên dịch bằng `::core::concat!("Từ chối truy cập `", #fn_name, "`: vai trò không được phép")`. Giá trị trả về mang kiểu `&'static str` tĩnh nằm trong phân đoạn dữ liệu chỉ đọc `.rodata`, cấp phát bằng `0` byte trên Heap, và dùng `::core::convert::From::from(...)` để tương thích đồng thời với `Result<T, &'static str>`, `Result<T, String>`, lẫn kiểu lỗi nghiệp vụ tự định nghĩa `PolicyError`!

Hơn nữa, vì `ItemFn` và `ImplItemFn` (khi không dùng `default fn`) chia sẻ cùng cấu trúc `attrs + vis + sig + block`, `#[require_role]` hoạt động trơn tru trên cả hàm tự do (`safe_transfer`) lẫn phương thức gắn `&self` bên trong khối `impl` (`SecurityGateway::unlock_port`) mà không cần mã đặc biệt cho phương thức!

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Xét một attribute macro `#[measure_audit]` muốn ghi lại trạng thái thành công/thất bại **sau khi** hàm thực thi xong. Một kỹ sư viết nhanh đoạn sinh mã dưới đây:

```rust,ignore
let original = &func.block;
*func.block = parse_quote! {{
    let started = true;
    #original
    record_audit_completed(started);
}};
```

1. Chuyện gì sẽ xảy ra với mã trên nếu hàm người dùng viết bên dưới `#[measure_audit]` là `fn process(x: i32) -> Result<i32, &'static str> { if x < 0 { return Err("âm"); } Ok(x * 2) }`? (Xét cả hai khía cạnh: có biên dịch được không, và `record_audit_completed` có chạy không?)
2. Nếu kỹ sư sửa lại thành `let res = (|| #original)(); record_audit_completed(started); res`, tình huống nào vẫn có thể khiến closure `(|| #original)()` gặp rắc rối biên dịch mà Pre-Guard không gặp?

- **Phân tích**:
  1. Đoạn mã **thậm chí không biên dịch được** trong `process`! Lý do: biểu thức cuối cùng trong `#original` là `Ok(x * 2)` trả về `Result<...>`, ngay phía sau lại có thêm câu lệnh `record_audit_completed(started);` kết thúc bằng dấu `;` khiến cả khối mới trả về `()` (`E0308: expected Result<i32, &str>, found ()`)! Kể cả khi người dùng viết hàm trả về `()`, nếu gặp `if x < 0 { return; }` sớm bên trong `#original`, lệnh `return` sẽ thoát thẳng khỏi hàm ngoài và **bỏ qua hoàn toàn `record_audit_completed`**!
  2. Khi bọc bằng `(|| #original)()`, `return` sớm và giá trị trả về được cô lập sạch sẽ, nhưng closure không mang chữ ký trả về tường minh và không phải `async`: (a) nếu `#original` dùng toán tử `?` biến đổi nhiều kiểu lỗi qua `From`, trình suy luận kiểu của closure đôi khi báo `E0282: type annotations needed` trừ khi ép kiểu trả về `(|| -> _ { ... })()` hoặc dùng `#output`; (b) nếu hàm ngoài là `async fn` có `.await` bên trong `#original`, closure đồng bộ thông thường sẽ báo `E0728: '.await' is only allowed inside 'async' functions and blocks` (phải bọc trong `async move #original .await`)!
</details>

---

### 5. Function-like Macro (`#[proc_macro]`): Thiết kế DSL, Trait `syn::parse::Parse`, Kiểm chứng Tĩnh & Chẩn đoán `Span`

Trong ba loại macro thủ tục, **Function-like Macro** là cánh cửa mở ra toàn bộ nghệ thuật thiết kế **Ngôn ngữ Đặc thù Miền (*Domain-Specific Language — DSL*)** nhúng ngay trong mã Rust. Đầu vào của nó là một luồng token tùy ý bên trong `my_macro!(...)`, `my_macro![...]` hoặc `my_macro!{...}` (chỉ cần các cặp ngoặc bên trong cân bằng hợp lệ theo quy tắc từ vựng của Rust).

Nhiều lập trình viên từng hỏi: *Tại sao không dùng `macro_rules!` cho `config! { TIMEOUT_SECS = 30; PORT = 8443; }` cho nhẹ?* Thử đối chiếu ba giới hạn mà `macro_rules!` bất lực hoàn toàn:
1. **Kiểm tra tên khóa trùng lặp trên toàn khối**: Trong `config!`, nếu dòng 1 viết `PORT = 80;` và dòng 15 viết lại `PORT = 443;`, `macro_rules!` chỉ biết mở rộng từng dòng thành `map.insert("PORT", 80); ... map.insert("PORT", 443);` — âm thầm ghi đè lúc chạy! Ngược lại, `#[proc_macro] pub fn config` nắm trong tay toàn bộ bộ nhớ Rust lúc biên dịch (`HashSet<String>`), ghi nhớ mọi khóa đã gặp và đánh lỗi đỏ ngay vào dòng `PORT` bị lặp!
2. **Kiểm tra quy ước đặt tên từng ký tự**: `macro_rules!` không thể bóc chuỗi của một bộ khớp định danh (ký hiệu \$ đi kèm `key:ident`) để kiểm tra xem tất cả ký tự chữ cái có viết hoa theo chuẩn `SCREAMING_SNAKE_CASE` hay có dấu gạch dưới kép `__` hay không. Trong proc-macro, chỉ một lệnh `key.to_string()` và phép duyệt `.chars()` kiểm chứng tức thì lúc biên dịch.
3. **Tính toán số học và kiểm chứng miền giá trị tĩnh (`in min..=max`)**: Trong phiên bản nâng cấp của `ch24_macros`, dòng DSL `PORT = 8443 in 1..=65535;` cho phép bạn khai báo luôn bất biến hợp lệ ngay cạnh cấu hình. Bộ phân tích đọc giá trị `8443` và khoảng `1..=65535` (kể cả số âm `-5 in -60..=60`, số thập lục phân `0x10`, hay dấu phân cách `1_000`), kiểm tra `min <= max` và `(min..=max).contains(&number)` ngay trong `rustc`, rồi sinh ra mã cuối cùng gọn sạch không mang theo phần `in min..=max` thừa thãi xuống lúc chạy!

#### Tự viết bộ phân tích cú pháp bằng `syn::parse::Parse` và `ParseStream`

Khi xây dựng một DSL riêng không phải cú pháp Rust chuẩn (`DeriveInput` hay `ItemFn`), ta cài đặt trait `syn::parse::Parse` cho cấu trúc dữ liệu đại diện ngôn ngữ đó:

```text
LUỒNG PHÂN TÍCH TỪNG TOKEN CỦA `ConfigInput::parse(input: ParseStream)`

Đầu vào:   CLOCK_SKEW_OFFSET   =   -   5   in   -   60   ..=   60   ;
               │               │   └───┬─┘  │    └──┬─┘   │    └┬┘  │
               ▼               ▼       ▼    ▼       ▼     ▼     ▼   ▼
             Ident          Token![=]  │  Token!    │   Token!  │  Token![;]
             ("CLOCK_...")             │   [in]     │   [..=]   │
                                       ▼            ▼           ▼
                                  SignedInt    SignedInt   SignedInt
                                (neg: Some,   (neg: Some, (neg: None,
                                 lit: 5)       lit: 60)    lit: 60)
```

Lưu ý ba kỹ thuật then chốt trong cài đặt `Parse` của `ch24_macros`:
- **Số nguyên có dấu (`SignedInt`)**: Vì bộ phân tích từ vựng Rust tách `-5` thành hai token rời `Token![-]` và `LitInt("5")`, gọi trực tiếp `input.parse::<LitInt>()` sẽ thất bại ngay khi gặp số âm! Tách thành `struct SignedInt { neg: Option<Token![-]>, lit: LitInt }` rồi ghép chuỗi `"-5"` để `.parse::<i64>()` xử lý hoàn hảo mọi số âm lẫn giá trị biên cực trị `i64::MIN` (`-9223372036854775808`) — thứ mà nếu parse `5` thành `i64` dương rồi lấy dấu `-` sẽ bị tràn số ở `i64::MIN`!
- **Nhìn trước không tiêu thụ (`input.peek`)**: Để mệnh đề `in min..=max` mang tính tùy chọn, bộ phân tích gọi `if input.peek(Token![in])` để dòm trước token tiếp theo. Nếu đúng là từ khóa `in`, nó mới tiêu thụ cụm `in <min> ..= <max>`; nếu không (tức là gặp ngay dấu `;`), nó bỏ qua êm đẹp mà không làm mất token.
- **Không sinh biến khả biến thừa trong mã đầu ra**: Nếu dùng `let mut map = BTreeMap::new();`, trường hợp người dùng viết `config! {}` rỗng sẽ kích hoạt cảnh báo `unused_mut` ở crate ứng dụng. Bằng cách rẽ nhánh rỗng thành `BTreeMap::<&'static str, i64>::new()` và nhánh có phần tử thành `BTreeMap::from([ #( (#name, #number) ),* ])`, mọi trường hợp đều sạch bóng cảnh báo biên dịch và giữ nguyên thứ tự từ điển tất định của `BTreeMap`.

---

### 6. Vệ sinh (*Hygiene*), Đường dẫn Tuyệt đối, Gỡ lỗi (`eprintln!`, `extra-traits`, `cargo expand`) & Kiểm thử Không Panic

Nếu ở [Chương 22](./chuong_22.md) bạn thấy `macro_rules!` tự động "nhuộm màu" vệ sinh cho các biến cục bộ `let x = ...` để chống va chạm với mã bên ngoài, thì khi bước sang **Procedural Macros**, quy tắc này thay đổi một điểm cực kỳ nguy hiểm: **độ vệ sinh của một token sinh ra trong proc-macro phụ thuộc hoàn toàn vào `Span` gắn trên token đó!**

Trong `quote!`:
- Mặc định mọi token tĩnh viết bên trong `quote! { ... }` và `parse_quote! { ... }` đều mang **`Span::call_site()`** — nghĩa là trình biên dịch coi những định danh đó **như thể do chính người dùng gõ tay tại vị trí gọi macro**!
- Nếu trong `quote!` bạn viết `let temp = 1;` rồi chèn vào khối lệnh của người dùng (hoặc viết `use std::collections::BTreeMap;`), nó có thể **trùng tên hoặc che khuất** biến/kiểu cùng tên ở điểm gọi! (Ngược lại, `Span::mixed_site()` mô phỏng mức độ vệ sinh của `macro_rules!`: biến cục bộ được cô lập, còn tên hàm/struct bên ngoài vẫn phân giải từ điểm gọi.)
- Thêm vào đó, **từ khóa \$crate không tồn tại trong proc-macro**. Một lập trình viên lơ đãng viết `quote! { Vec<(&'static str, String)> }` hay `quote! { Err(...) }` thay vì `::std::vec::Vec<(&'static str, ::std::string::String)>` và `::core::result::Result::Err(...)` sẽ phá hỏng code của bất kỳ người dùng nào vô tình có `struct String;` hoặc `type Result<T> = Option<T>;` trong mô-đun của họ!

Hãy theo dõi sơ đồ vết tầm vực và phân giải đường dẫn dưới đây để thấy rõ cơ chế bảo vệ của đường dẫn tuyệt đối:

```text
VẾT PHÂN GIẢI TÊN (NAME RESOLUTION TRACE) KHI MÔ-ĐUN GỌI CHE KHUẤT `String` VÀ `Result`

mod client_module {
    pub struct String;                             // Người dùng định nghĩa kiểu `String` riêng!
    pub type Result<T> = Option<T>;                // Che khuất `std::result::Result`!

    // [1] Macro kém vệ sinh sinh mã đường dẫn tương đối:
    //     fn audit_fields(&self) -> Vec<(&'static str, String)>
    //                                                    ▲
    //     Trình biên dịch phân giải `String` ────────────┘──► Trỏ nhầm tới `client_module::String`!
    //                                                         ──► LỖI BIÊN DỊCH E0308 / E0277!

    // [2] Macro chuẩn mực (như `ch24_macros`) sinh ĐƯỜNG DẪN TUYỆT ĐỐI bắt đầu bằng `::`:
    //     fn audit_fields(&self) -> ::std::vec::Vec<(&'static str, ::std::string::String)>
    //                               ▲                             ▲
    //     Dấu `::` đầu đường dẫn ───┴─────────────────────────────┴──► Buộc rustc tra từ gốc Crate Root,
    //                                                                   bỏ qua hoàn toàn mọi shadowing cục bộ!
}
```

#### Bốn kỹ thuật gỡ lỗi và kiểm thử macro thủ tục chuẩn công nghiệp

1. **In cây AST trực tiếp lúc biên dịch với `eprintln!` và `extra-traits`**: Khi viết proc-macro mới, bạn thường muốn thấy tận mắt cấu trúc `DeriveInput` hoặc `ItemFn` mà `syn` vừa phân tích. Vì proc-macro chạy ngay trong quá trình `cargo build`, một câu lệnh `eprintln!("AST = {ast:#?}");` sẽ in cây AST thẳng ra luồng lỗi chuẩn `stderr` trên Terminal. **Lưu ý sống còn**: mặc định `syn` tắt trait `Debug` trên các nút AST để tiết kiệm thời gian biên dịch cho người dùng cuối; nếu thiếu feature `extra-traits` trong `Cargo.toml` (`syn = { version = "3", features = ["full", "extra-traits"] }` chỉ bật khi gỡ lỗi), câu lệnh `{ast:#?}` sẽ báo `E0277: 'DeriveInput' doesn't implement 'Debug'`. Hãy nhớ gỡ `extra-traits` trước khi phát hành thư viện!
2. **Soi mã Rust thực sự sau khi bung bằng `cargo expand`**: Khi mã sinh ra bị `rustc` báo lỗi kiểu khó hiểu, hãy cài công cụ `cargo-expand` (`cargo install cargo-expand`) và chạy `cargo expand -p ch24` (hoặc `cargo expand --bin ch24 tests`). Công cụ này gọi thẳng bước mở rộng macro của `rustc` và in toàn bộ mã nguồn sau khi bung các derive, attribute và DSL thành Rust thuần — giúp bạn đọc trực diện từng dấu `;`, từng đường dẫn `::std::...` và từng khối `impl` như mã viết tay.
3. **Tuyệt đối không `.unwrap()` trong mã macro — luôn dùng `syn::Error` + `into_compile_error()`**: Một `.unwrap()` khi phân tích AST sai sẽ làm toàn bộ tiến trình macro hoảng loạn (*proc-macro panicked*), vứt bỏ hoàn toàn thông tin `Span` chi tiết và làm IDE mất khả năng tô đỏ chính xác. Thay vào đó, tách lõi sinh mã trả về `syn::Result<proc_macro2::TokenStream>` và chuyển lỗi ở lớp vỏ bằng `.unwrap_or_else(syn::Error::into_compile_error)`.
4. **Kiểm thử hai tầng (Expansion Unit Tests + Integration/Compile-Fail Tests)**:
   - **Tầng 1 (ngay trong `ch24_macros/src/lib.rs`)**: Các hàm thuần `expand_*` thao tác trên `proc_macro2::TokenStream` cho phép chạy hàng chục bài test trực tiếp bằng `cargo test -p ch24_macros` mà không chạm `proc_macro`, kiểm chứng cả chuỗi mã sinh ra lẫn từng thông báo `syn::Error` khi gặp đầu vào lỗi.
   - **Tầng 2 (trong `ch24/src/main.rs` và `trybuild`)**: Kiểm thử hành vi lúc chạy của mã được sinh ra trên đa dạng kiểu (`named struct`, `tuple struct`, `unit struct`, `generic`, `lifetime`, phương thức `&self`), và trong các crate lớn có thể kết hợp crate `trybuild` để chạy tự động các bài test kỳ vọng **phải báo lỗi biên dịch đúng như thiết kế** (*compile-fail UI tests*).

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Một tác giả viết macro `#[proc_macro]` sinh ra biểu thức khởi tạo cấu hình bên trong một khối mã của người dùng như sau:

```rust,ignore
quote! {{
    let mut cfg = BTreeMap::new();
    cfg.insert(#key, #val);
    Ok(cfg)
}}
```

Người dùng gọi macro này trong một mô-đun có chứa `type Result<T> = std::result::Result<T, MyAppError>;`, `struct BTreeMap;` và một biến cục bộ `let cfg = 42;` ở phía trên lời gọi macro. Hãy chỉ ra **tất cả các vấn đề vệ sinh và phân giải tên** có thể phát sinh trong đoạn `quote!` trên và cách sửa chuẩn xác.

- **Phân tích**:
  1. **`BTreeMap` không có đường dẫn tuyệt đối**: `rustc` sẽ phân giải `BTreeMap` thành `struct BTreeMap;` cục bộ của mô-đun người dùng và báo `E0599: no function or associated item named 'new' found for struct 'BTreeMap'`. Phải viết `::std::collections::BTreeMap::new()`.
  2. **`Ok` dựa vào prelude ngầm định**: Nếu người dùng che khuất `Ok` hoặc `Result` bằng định nghĩa riêng (như `fn Ok()` hoặc `enum Result { ... }`), `Ok(cfg)` sẽ bị lỗi kiểu `E0308` hoặc `E0425`. Phải viết `::core::result::Result::Ok(...)`.
  3. **`let mut cfg` tạo biến trùng tên với `let cfg = 42;` ở bên ngoài (Shadowing do `Span::call_site()`)**: Dù trong trường hợp khối `{ ... }` biến `cfg` cục bộ không phá hủy biến `cfg` ngoài sau khi đóng khối, nhưng nếu biểu thức `#val` do người dùng truyền vào lại tham chiếu tới biến `cfg` bên ngoài (`TIMEOUT = cfg;`), biến `let mut cfg` khai báo trước sẽ che khuất biến `cfg` của người dùng hoặc gây lỗi mượn/kiểu! Giải pháp tốt nhất là tránh biến tạm khi có thể (dùng `::std::collections::BTreeMap::from([(#key, #val)])`) hoặc tách phần tính giá trị `#val` trước khi khởi tạo biến nội bộ.
</details>

---

### 7. Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

| Khía cạnh thiết kế | `C / C++` | `Python / JavaScript / Go` | `Rust 2024` |
|---|---|---|---|
| **Cơ chế mở rộng mã nguồn** | Tiền xử lý văn bản `#define` mù cú pháp; C++ thêm `template` và `constexpr` (khó thao tác trực tiếp trên tên trường struct) | Python: `@decorator` lúc chạy & metaclass; JS/TS: Babel/SWC plugin ngoài trình biên dịch; Go: `go generate` chạy script sinh tệp `.go` rời | **Proc Macro tích hợp trực tiếp trong `rustc`**: nhận `TokenStream` cây cú pháp đầy đủ, sinh mã trước khi kiểm kiểu |
| **Chi phí thời gian chạy** | Macro C bằng `0` chi phí chạy nhưng dễ hỏng ưu tiên toán tử và lặp đối số | Python `@decorator` bọc thêm một hàm gọi động (*runtime wrapper*) tốn chi phí mỗi lần gọi; kiểm tra quyền chỉ lỗi lúc chạy | **Chi phí `0` cho cấu trúc bọc thêm**: toàn bộ code kiểm tra, ánh xạ trường và `BTreeMap` đã biên dịch phẳng thành mã máy |
| **An toàn kiểu & Vệ sinh tên** | `#define` không có vệ sinh tên, dễ va chạm biến và nuốt lỗi ngầm | Lỗi tên hàm/kiểu trong code sinh từ script `go generate` hoặc chuỗi Python thường chỉ lộ ở bước sau | Mọi token sinh ra đều đi qua **Type Checker & Borrow Checker**; đường dẫn `::std::...` chống che khuất 100% |
| **Chẩn đoán lỗi khi gõ sai DSL** | Lỗi C++ template hoặc `#define` trải dài hàng trăm dòng khó lần dấu vết gốc | Lỗi cú pháp DSL trong chuỗi SQL/Config chỉ phát hiện lúc runtime hoặc qua linter ngoài | **`Span` gốc gắn trên `syn::Error`**: gạch chân đỏ chính xác ký tự sai ngay trong IDE và `cargo check` |
| **Khả năng kiểm chứng lúc biên dịch** | `static_assert` kiểm tra biểu thức hằng, không duyệt được cấu trúc trường struct | Gần như mọi kiểm tra trùng khóa, tên trường hay ràng buộc DSL đều dời xuống lúc chạy (*runtime*) | Kiểm tra tên `SCREAMING_SNAKE_CASE`, trùng khóa, xung đột thuộc tính và miền `in min..=max` ngay trong `rustc` |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Hoảng loạn với `.unwrap()` hoặc `.expect()` bên trong hàm proc-macro**:
   - ❌ **Đối mẫu**: Gọi `syn::parse2::<DeriveInput>(input).unwrap()` hoặc `.unwrap()` khi đọc literal, khiến trình biên dịch văng `proc-macro panicked` và trỏ lỗi chung chung vào toàn bộ khối macro.
   - ✅ **Chuẩn mực**: Tách lõi sinh mã trả về `syn::Result<proc_macro2::TokenStream>`, dùng `syn::Error::new` / `syn::Error::new_spanned` gắn đúng `Span` token sai, và chuyển đổi ở cổng macro bằng `.unwrap_or_else(syn::Error::into_compile_error)`.
2. **Âm thầm bỏ qua hoặc ghi đè thuộc tính bổ trợ sai/trùng lặp**:
   - ❌ **Đối mẫu**: Viết `if meta.path.is_ident("skip") { mode = Skip; } else { Ok(()) }` (bỏ qua thuộc tính lạ như `#[audit(sensitiv)]` hoặc cho `#[audit(sensitive, skip)]` âm thầm đè nhau).
   - ✅ **Chuẩn mực**: Trả `Err(meta.error(...))` cho mọi khóa không nhận diện được, phát hiện xung đột giữa các chế độ trên cùng một trường, và chặn trùng nhãn đầu ra bằng `HashSet`.
3. **Sinh đường dẫn tương đối (`String`, `Vec`, `Result`) trong `quote!`**:
   - ❌ **Đối mẫu**: Viết `quote! { fn f() -> Vec<String> { ... } }` khiến macro gãy ngay khi người dùng chưa `use` hoặc có kiểu trùng tên cục bộ.
   - ✅ **Chuẩn mực**: Dùng đường dẫn tuyệt đối bắt đầu từ gốc crate chuẩn: `::std::vec::Vec`, `::std::string::String`, `::std::string::ToString::to_string`, `::core::result::Result::Err`, `::core::concat!`.
4. **Đánh mất ràng buộc Generic/Lifetime hoặc ép ràng buộc mù quáng**:
   - ❌ **Đối mẫu**: Sinh `impl SecurityAudit for #name` (quên `<'a, T>`) hoặc ép `T: Display` lên cả tham số kiểu chỉ nằm trong trường `#[audit(skip)]`.
   - ✅ **Chuẩn mực**: Luôn gọi `ast.generics.split_for_impl()` để giữ trọn vẹn `<'a, T>`, danh sách đối số kiểu và mệnh đề `where`, và chỉ chạm tới `self.#member` ở những nhánh thực sự cần xuất giá trị.
5. **Lạm dụng Macro cho bài toán giải quyết gọn bằng Hàm hoặc Generics**:
   - ❌ **Đối mẫu**: Viết proc-macro chỉ để tính toán chuỗi hay bọc hàm lặp đơn giản mà một hàm generic `fn with_audit<T, F>(f: F)` hoặc `trait` thông thường đã xử lý sạch sẽ (khiến IDE mất gợi ý mã, chậm biên dịch vì kéo `syn`/`quote`, và mất khả năng tổ hợp hàm).
   - ✅ **Chuẩn mực**: Chỉ chế tạo proc-macro khi thực sự cần **nội soi cấu trúc trường AST lúc biên dịch** (`Derive`), **biến đổi/kiểm tra chữ ký khai báo sẵn** (`Attribute`), hoặc **phân tích DSL tĩnh ngoài ngữ pháp Rust chuẩn** (`Function-like`).

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Năm thí nghiệm độc lập dưới đây chạy hoàn toàn bằng thư viện chuẩn `std` (`rustc --edition 2024`) — không cần thiết lập workspace ngoài — giúp bạn tự kiểm chứng từng cơ chế cốt lõi bên dưới bộ ba macro thủ tục trước khi đọc toàn bộ hai crate thật `ch24_macros` và `ch24`.

### Thí nghiệm 1: Giải phẫu Dòng Thẻ bài (`TokenTree`, `Group`, `Span`) trong Pure `std`

Thí nghiệm này mô phỏng cách bộ phân tích từ vựng của `rustc` biến mã nguồn văn bản thô thành cây `TokenTree` (chứa `Ident`, `Punct`, `Literal`, và `Group` lồng nhau) kèm tọa độ `Span { line, col }` trước khi gửi vào macro thủ tục:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Span {
    line: usize,
    col: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Delimiter {
    Brace,
    Paren,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum TokenTree {
    Ident(String, Span),
    Punct(char, Span),
    Literal(String, Span),
    Group(Delimiter, Vec<TokenTree>, Span),
}

fn tokenize_expr(src: &str) -> Result<Vec<TokenTree>, String> {
    let mut stack: Vec<(Delimiter, Span, Vec<TokenTree>)> = Vec::new();
    let mut current: Vec<TokenTree> = Vec::new();
    let mut chars = src.char_indices().peekable();
    let mut line = 1usize;
    let mut line_start = 0usize;

    while let Some((idx, ch)) = chars.next() {
        let span = Span {
            line,
            col: idx - line_start + 1,
        };
        if ch == '\n' {
            line += 1;
            line_start = idx + 1;
            continue;
        }
        if ch.is_whitespace() {
            continue;
        }
        match ch {
            '{' | '(' => {
                let delim = if ch == '{' {
                    Delimiter::Brace
                } else {
                    Delimiter::Paren
                };
                let saved = std::mem::take(&mut current);
                stack.push((delim, span, saved));
            }
            '}' | ')' => {
                let expected = if ch == '}' {
                    Delimiter::Brace
                } else {
                    Delimiter::Paren
                };
                let (open_delim, open_span, mut parent) =
                    stack.pop().ok_or_else(|| format!("Dư dấu đóng '{ch}' tại {}:{}", span.line, span.col))?;
                if open_delim != expected {
                    return Err(format!("Lệch ngoặc tại {}:{}", span.line, span.col));
                }
                parent.push(TokenTree::Group(open_delim, current, open_span));
                current = parent;
            }
            '"' => {
                let mut lit = String::new();
                let mut closed = false;
                for (_, inner) in chars.by_ref() {
                    if inner == '"' {
                        closed = true;
                        break;
                    }
                    lit.push(inner);
                }
                if !closed {
                    return Err(format!("Chuỗi chưa đóng tại {}:{}", span.line, span.col));
                }
                current.push(TokenTree::Literal(lit, span));
            }
            c if c.is_ascii_alphabetic() || c == '_' => {
                let mut ident = String::from(c);
                while let Some(&(_, next_c)) = chars.peek() {
                    if next_c.is_ascii_alphanumeric() || next_c == '_' {
                        ident.push(next_c);
                        chars.next();
                    } else {
                        break;
                    }
                }
                current.push(TokenTree::Ident(ident, span));
            }
            c if c.is_ascii_digit() => {
                let mut num = String::from(c);
                while let Some(&(_, next_c)) = chars.peek() {
                    if next_c.is_ascii_digit() || next_c == '_' {
                        num.push(next_c);
                        chars.next();
                    } else {
                        break;
                    }
                }
                current.push(TokenTree::Literal(num, span));
            }
            '=' | ';' | '-' | '.' | ',' => current.push(TokenTree::Punct(ch, span)),
            other => return Err(format!("Ký tự lạ '{other}'")),
        }
    }

    if let Some((_, open_span, _)) = stack.pop() {
        return Err(format!("Ngoặc mở chưa đóng tại {}:{}", open_span.line, open_span.col));
    }
    Ok(current)
}

fn main() {
    let trees = tokenize_expr("config { PORT = 8443; OFFSET = -5; }").unwrap();
    assert_eq!(trees.len(), 2);
    assert!(matches!(&trees[0], TokenTree::Ident(name, Span { line: 1, col: 1 }) if name == "config"));

    if let TokenTree::Group(Delimiter::Brace, inner, _) = &trees[1] {
        // Chú ý: `-5` tách thành hai token Punct('-') và Literal("5")!
        assert!(matches!(&inner[6], TokenTree::Punct('-', _)));
        assert!(matches!(&inner[7], TokenTree::Literal(v, _) if v == "5"));
    } else {
        panic!("Phải là Group ngoặc nhọn");
    }

    assert!(tokenize_expr("config { PORT = 80;").is_err());
    println!("Thí nghiệm 1: Cây TokenTree giữ nguyên cấu trúc lồng nhau và Span chính xác!");
}
```

### Thí nghiệm 2: Soi Tận Mắt Mã Mở Rộng của `#[derive(SecurityAudit)]`

Đây chính là mã Rust thuần mà `ch24_macros::security_audit_derive` sinh ra bằng `quote!` cho struct đặt tên (kèm `mask_last4`, `rename`, `sensitive`, `skip`), kiểu bí mật không cài `Display`, tuple struct và struct generic:

```rust
use std::fmt;

pub trait SecurityAudit {
    fn audit_fields(&self) -> Vec<(&'static str, String)>;
    fn entity_kind() -> &'static str;
}

pub struct SecretBlob([u8; 4]); // Cố ý KHÔNG cài Debug và Display

pub struct VaultAccount<T: fmt::Display> {
    pub card_number: String,    // giả lập #[audit(mask_last4)]
    pub owner_name: String,     // giả lập #[audit(rename = "chu_so_huu")]
    pub secret_key: SecretBlob, // giả lập #[audit(sensitive)]
    pub note: String,           // giả lập #[audit(skip)]
    pub metadata: T,            // giữ nguyên generic T: fmt::Display qua split_for_impl()
}

// Mã giống 100% những gì `expand_security_audit` sinh ra trong `ch24_macros`:
impl<T: fmt::Display> SecurityAudit for VaultAccount<T> {
    fn audit_fields(&self) -> ::std::vec::Vec<(&'static str, ::std::string::String)> {
        ::std::vec![
            ("card_number", {
                let raw = ::std::string::ToString::to_string(&self.card_number);
                let count = raw.chars().count();
                let mut out = ::std::string::String::from("****");
                if count > 4 {
                    out.extend(raw.chars().skip(count - 4));
                }
                out
            }),
            ("chu_so_huu", ::std::string::ToString::to_string(&self.owner_name)),
            ("secret_key", ::std::string::String::from("***ĐÃ ẨN***")),
        ]
    }

    fn entity_kind() -> &'static str {
        ::core::stringify!(VaultAccount)
    }
}

pub struct ApiToken(pub String, pub u32);

impl SecurityAudit for ApiToken {
    fn audit_fields(&self) -> ::std::vec::Vec<(&'static str, ::std::string::String)> {
        ::std::vec![
            ("token_mask", {
                let raw = ::std::string::ToString::to_string(&self.0);
                let count = raw.chars().count();
                let mut out = ::std::string::String::from("****");
                if count > 4 {
                    out.extend(raw.chars().skip(count - 4));
                }
                out
            }),
            ("1", ::std::string::ToString::to_string(&self.1)),
        ]
    }

    fn entity_kind() -> &'static str {
        ::core::stringify!(ApiToken)
    }
}

fn main() {
    let acc = VaultAccount {
        card_number: String::from("4111-2222-3333-9876"),
        owner_name: String::from("Trần Bình"),
        secret_key: SecretBlob([0xAA, 0xBB, 0xCC, 0xDD]),
        note: String::from("không bao giờ xuất log"),
        metadata: 2026_u16,
    };
    assert_eq!(
        acc.audit_fields(),
        vec![
            ("card_number", String::from("****9876")),
            ("chu_so_huu", String::from("Trần Bình")),
            ("secret_key", String::from("***ĐÃ ẨN***")),
        ]
    );
    let _ = acc.secret_key.0;
    let _ = acc.note;
    assert_eq!(acc.metadata, 2026);
    assert_eq!(VaultAccount::<u16>::entity_kind(), "VaultAccount");

    let tok = ApiToken(String::from("tok_9911"), 300);
    assert_eq!(
        tok.audit_fields(),
        vec![
            ("token_mask", String::from("****9911")),
            ("1", String::from("300")),
        ]
    );
    println!("Thí nghiệm 2: Custom Derive mở rộng sạch sẽ cho struct, tuple và generic!");
}
```

### Thí nghiệm 3: Bẫy `return` Sớm trong Attribute Macro — Dán Thẳng vs Bọc Closure `(|| ... )()`

Thí nghiệm này kiểm chứng trực tiếp lý do khi attribute macro cần **hậu kiểm hoặc ghi nhật ký sau khi hàm kết thúc**, bạn phải cô lập thân hàm bằng closure `(|| #original)()`, còn khi chỉ cần **tiền kiểm trước cổng** (`#[require_role]`), giữ nguyên `#original` lại ưu việt hơn:

```rust
// [A] Nếu macro chỉ dán code sau thân hàm mà KHÔNG bọc closure:
fn broken_post_audit_simulation(amount: i64, log: &mut Vec<&'static str>) -> Result<i64, &'static str> {
    log.push("START");
    if amount <= 0 {
        return Err("Số tiền âm"); // Thoát hàm sớm -> bỏ sót dòng "END" bên dưới!
    }
    let res = Ok(amount * 2);
    log.push("END");
    res
}

// [B] Bọc phần thân gốc trong closure `(|| { ... })()` (kỹ thuật của Attribute Decorator):
fn closure_wrapped_decorator(amount: i64, log: &mut Vec<&'static str>) -> Result<i64, &'static str> {
    log.push("START");
    let result = (|| {
        if amount <= 0 {
            return Err("Số tiền âm"); // Chỉ thoát khỏi closure, KHÔNG thoát khỏi hàm ngoài!
        }
        Ok(amount * 2)
    })();
    log.push("END"); // Luôn chạy 100% dù thân gốc `return` sớm!
    result
}

// [C] Pre-Guard thuần túy (như `#[require_role]`): chặn trước, giữ nguyên `?` và `return` cho thân gốc:
fn pre_guard_role_check(role: &str, amount: i64) -> Result<i64, &'static str> {
    if !["admin", "owner"].contains(&role) {
        return Err("Từ chối truy cập");
    }
    if amount <= 0 {
        return Err("Số tiền phải dương");
    }
    Ok(amount)
}

fn main() {
    let mut broken_log = Vec::new();
    assert!(broken_post_audit_simulation(-10, &mut broken_log).is_err());
    assert_eq!(broken_log, vec!["START"]); // MẤT DẤU "END"!

    let mut wrapped_log = Vec::new();
    assert!(closure_wrapped_decorator(-10, &mut wrapped_log).is_err());
    assert_eq!(wrapped_log, vec!["START", "END"]); // ĐỦ CẢ "START" VÀ "END"!

    assert_eq!(pre_guard_role_check("guest", 100), Err("Từ chối truy cập"));
    assert_eq!(pre_guard_role_check("admin", -5), Err("Số tiền phải dương"));
    assert_eq!(pre_guard_role_check("owner", 500), Ok(500));
    println!("Thí nghiệm 3: Đã chứng minh vai trò của bọc closure và Pre-Guard!");
}
```

### Thí nghiệm 4: Mô phỏng Bộ Phân tích `Parse` & Kiểm chứng Biên dịch cho DSL `config!`

Đoạn mã dưới đây tái hiện chính xác thuật toán kiểm chứng lúc biên dịch của `config!` trong `ch24_macros`: bắt lỗi tên không chuẩn `SCREAMING_SNAKE_CASE`, phát hiện trùng khóa, kiểm tra khoảng `in min..=max` (kể cả số âm), và sinh cấu trúc `BTreeMap` tất định:

```rust
use std::collections::{BTreeMap, HashSet};

#[derive(Debug, PartialEq, Eq)]
struct DslError {
    line: usize,
    token: String,
    message: String,
}

fn validate_key(key: &str, line: usize) -> Result<(), DslError> {
    let ok = !key.is_empty()
        && key.chars().any(|c| c.is_ascii_uppercase())
        && !key.chars().any(|c| c.is_ascii_lowercase())
        && !key.starts_with('_')
        && !key.ends_with('_')
        && !key.contains("__");
    if !ok {
        return Err(DslError {
            line,
            token: key.to_string(),
            message: format!("khóa phải tuân thủ SCREAMING_SNAKE_CASE: `{key}`"),
        });
    }
    Ok(())
}

fn compile_config_dsl(src: &str) -> Result<BTreeMap<String, i64>, DslError> {
    let mut seen = HashSet::new();
    let mut out = BTreeMap::new();

    for (idx, raw_line) in src.lines().enumerate() {
        let line_no = idx + 1;
        let stmt = raw_line.trim();
        if stmt.is_empty() {
            continue;
        }
        let stmt = stmt.strip_suffix(';').ok_or_else(|| DslError {
            line: line_no,
            token: stmt.to_string(),
            message: String::from("thiếu dấu `;` cuối dòng"),
        })?;
        let (left, right) = stmt.split_once('=').ok_or_else(|| DslError {
            line: line_no,
            token: stmt.to_string(),
            message: String::from("thiếu dấu `=`"),
        })?;
        let key = left.trim();
        validate_key(key, line_no)?;
        if !seen.insert(key.to_string()) {
            return Err(DslError {
                line: line_no,
                token: key.to_string(),
                message: format!("khóa `{key}` bị khai báo trùng lặp"),
            });
        }

        let rhs = right.trim();
        let (val_str, bounds) = if let Some((v, range_str)) = rhs.split_once(" in ") {
            let (min_s, max_s) = range_str.trim().split_once("..=").ok_or_else(|| DslError {
                line: line_no,
                token: range_str.to_string(),
                message: String::from("khoảng phải có dạng `min..=max`"),
            })?;
            let min: i64 = min_s.trim().parse().map_err(|_| DslError {
                line: line_no,
                token: min_s.to_string(),
                message: String::from("cận dưới không phải i64"),
            })?;
            let max: i64 = max_s.trim().parse().map_err(|_| DslError {
                line: line_no,
                token: max_s.to_string(),
                message: String::from("cận trên không phải i64"),
            })?;
            if min > max {
                return Err(DslError {
                    line: line_no,
                    token: range_str.to_string(),
                    message: format!("khoảng không hợp lệ: {min} > {max}"),
                });
            }
            (v.trim(), Some((min, max)))
        } else {
            (rhs, None)
        };

        let val: i64 = val_str.replace('_', "").parse().map_err(|_| DslError {
            line: line_no,
            token: val_str.to_string(),
            message: String::from("giá trị không hợp lệ cho i64"),
        })?;
        if let Some((min, max)) = bounds {
            if !(min..=max).contains(&val) {
                return Err(DslError {
                    line: line_no,
                    token: val_str.to_string(),
                    message: format!("giá trị `{key}` = {val} nằm ngoài {min}..={max}"),
                });
            }
        }
        out.insert(key.to_string(), val);
    }
    Ok(out)
}

fn main() {
    let ok = compile_config_dsl(
        "PORT = 8443 in 1..=65535;\nOFFSET = -5 in -60..=60;\nLIMIT = 1_000;",
    )
    .unwrap();
    assert_eq!(ok["PORT"], 8443);
    assert_eq!(ok["OFFSET"], -5);
    assert_eq!(ok["LIMIT"], 1_000);

    let err_dup = compile_config_dsl("PORT = 80;\nPORT = 443;").unwrap_err();
    assert_eq!(err_dup.line, 2);
    assert!(err_dup.message.contains("trùng lặp"));

    let err_range = compile_config_dsl("PORT = 70000 in 1..=65535;").unwrap_err();
    assert_eq!(err_range.token, "70000");
    assert!(err_range.message.contains("nằm ngoài"));

    assert!(compile_config_dsl("timeout = 10;").is_err());
    println!("Thí nghiệm 4: Bộ phân tích DSL bắt toàn bộ lỗi trước lúc chạy!");
}
```

### Thí nghiệm 5: Che khuất Tên (`Shadowing`) vs Đường dẫn Tuyệt đối `::std::...`

Thí nghiệm này chứng minh bằng trình biên dịch thật điều gì xảy ra khi mã gọi macro tự định nghĩa `struct String;`, `struct Vec;`, và `type Result<T> = Option<T>;` ngay trong mô-đun — và cách đường dẫn tuyệt đối mà `ch24_macros` sinh ra giúp macro miễn nhiễm 100%:

```rust
mod shadowed_scope {
    // Người dùng vô tình (hoặc cố ý) đặt tên kiểu trùng với thư viện chuẩn!
    #[derive(Debug, PartialEq)]
    pub struct String;

    #[derive(Debug, PartialEq)]
    pub struct Vec;

    pub type Result<T> = ::core::option::Option<T>;

    pub trait SecurityAudit {
        fn audit_fields(&self) -> ::std::vec::Vec<(&'static str, ::std::string::String)>;
    }

    pub struct Session {
        pub id: u64,
    }

    // ✅ Mã chuẩn vệ sinh từ `quote!`: mọi kiểu chuẩn đều bắt đầu bằng `::`
    impl SecurityAudit for Session {
        fn audit_fields(&self) -> ::std::vec::Vec<(&'static str, ::std::string::String)> {
            ::std::vec![("id", ::std::string::ToString::to_string(&self.id))]
        }
    }

    pub fn guarded_action(role: &str) -> ::core::result::Result<&'static str, &'static str> {
        if !["admin"].contains(&role) {
            return ::core::result::Result::Err(::core::convert::From::from("Từ chối"));
        }
        ::core::result::Result::Ok("Thành công")
    }

    // Dùng cả 3 định danh che khuất để chứng minh chúng thực sự tồn tại trong scope này
    pub fn prove_shadowing() -> (String, Vec, Result<u8>) {
        (String, Vec, Some(1))
    }
}

fn main() {
    use shadowed_scope::{SecurityAudit, Session, guarded_action, prove_shadowing};

    let (s, v, opt) = prove_shadowing();
    assert_eq!(opt, Some(1));
    let _ = (s, v);

    let sess = Session { id: 77 };
    assert_eq!(sess.audit_fields(), vec![("id", std::string::String::from("77"))]);
    assert_eq!(guarded_action("admin"), Ok("Thành công"));
    assert_eq!(guarded_action("guest"), Err("Từ chối"));
    println!("Thí nghiệm 5: Đường dẫn tuyệt đối ::std:: và ::core:: miễn nhiễm shadowing 100%!");
}
```

---

## Kiến trúc Workspace Hai Crate & Mã nguồn Thực chiến

Dự án hoàn chỉnh cho Chương 24 gồm hai crate nằm trong workspace `code/`:
- **`code/ch24_macros`** (`proc-macro = true`): cài đặt đủ Bộ ba Macro Thủ tục dựa trên `syn` + `quote` + `proc-macro2`, tách lõi phân tích và sinh mã vào các hàm thuần `expand_*` để tự kiểm thử AST và chẩn đoán lỗi bằng `11` unit tests.
- **`code/ch24`** (crate nhị phân ứng dụng): định nghĩa `trait SecurityAudit`, kiểu lỗi `PolicyError`, điều phối cả ba macro trong một hệ thống kiểm toán & phân quyền xác định chạy ngoại tuyến, kèm `21` unit tests kiểm chứng từ trường hợp chuẩn cho tới biên UTF-8, `SecretKeyMaterial` không cài `Display`, tuple/unit/generic/lifetime struct, chặn tác dụng phụ trước thân hàm, và cấu hình rỗng/`i64::MIN`.

**Bước 1 — Crate macro.** Tệp `code/ch24_macros/Cargo.toml`:

```toml
[package]
name = "ch24_macros"
version = "0.1.0"
edition = "2024"

[lib]
proc-macro = true

[dependencies]
# "full" để phân tích được cả hàm (ItemFn) cho macro thuộc tính
syn = { version = "3", features = ["full"] }
quote = "1"
proc-macro2 = "1"
```

Tệp `code/ch24_macros/src/lib.rs`:

```rust
#![forbid(unsafe_code)]

//! Crate macro thủ tục của Chương 24 — Bộ ba Procedural Macros trong Rust 2024:
//!
//! 1. `#[derive(SecurityAudit)]` + thuộc tính bổ trợ `#[audit(...)]` (Custom Derive)
//!    Hỗ trợ `sensitive`, `mask_last4`, `skip`, `rename = "..."`, struct đặt tên,
//!    tuple struct, unit struct và generic/lifetime qua `split_for_impl()`.
//! 2. `#[require_role("admin", ...)]` (Attribute-like Macro)
//!    Kiểm tra tính hợp lệ của danh sách vai trò và chữ ký hàm lúc biên dịch,
//!    đồng thời chèn lớp kiểm soát quyền truy cập ở đầu thân hàm.
//! 3. `config! { KEY = 123 in 1..=100; ... }` (Function-like Macro)
//!    Phân tích DSL cấu hình bằng `syn::parse::Parse`, kiểm tra khóa `SCREAMING_SNAKE_CASE`,
//!    chống trùng lặp, kiểm tra miền giá trị `in min..=max` lúc biên dịch và sinh
//!    `BTreeMap<&'static str, i64>` tất định.

use std::collections::HashSet;

use proc_macro::TokenStream;
use quote::quote;
use syn::meta::ParseNestedMeta;
use syn::parse::{Parse, ParseStream, Parser};
use syn::punctuated::Punctuated;
use syn::{
    Data, DeriveInput, FnArg, Ident, ItemFn, LitInt, LitStr, Member, Pat, ReturnType, Token,
    parse_quote,
};

// ============================================================================
// 1. CUSTOM DERIVE: #[derive(SecurityAudit)] VỚI HELPER ATTRIBUTE #[audit(...)]
// ============================================================================

/// Chế độ xuất giá trị cho một trường trong nhật ký kiểm toán.
#[derive(Clone, Copy, PartialEq, Eq)]
enum FieldMode {
    /// Xuất nguyên giá trị thông qua `ToString`.
    Plain,
    /// `#[audit(sensitive)]` — giữ tên trường nhưng che toàn bộ giá trị.
    Sensitive,
    /// `#[audit(mask_last4)]` — che phần đầu, chỉ giữ tối đa 4 ký tự cuối an toàn UTF-8.
    MaskLast4,
    /// `#[audit(skip)]` — loại hẳn trường khỏi kết quả kiểm toán.
    Skip,
}

struct FieldAuditConfig {
    mode: FieldMode,
    rename: Option<LitStr>,
}

fn assign_unique_mode(
    slot: &mut Option<FieldMode>,
    next: FieldMode,
    meta: &ParseNestedMeta<'_>,
) -> syn::Result<()> {
    if slot.is_some() {
        return Err(meta.error(
            "chỉ được chọn một chế độ kiểm toán cho mỗi trường (`sensitive`, `mask_last4` hoặc `skip`)",
        ));
    }
    *slot = Some(next);
    Ok(())
}

/// Đọc và kiểm chứng mọi thuộc tính `#[audit(...)]` gắn trên một trường của struct.
/// Mọi tuỳ chọn lạ, rỗng hoặc xung đột đều phải báo lỗi biên dịch tường minh.
fn parse_field_audit(field: &syn::Field) -> syn::Result<FieldAuditConfig> {
    let mut mode: Option<FieldMode> = None;
    let mut rename: Option<LitStr> = None;

    for attr in &field.attrs {
        if !attr.path().is_ident("audit") {
            continue;
        }
        attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("sensitive") {
                assign_unique_mode(&mut mode, FieldMode::Sensitive, &meta)
            } else if meta.path.is_ident("mask_last4") {
                assign_unique_mode(&mut mode, FieldMode::MaskLast4, &meta)
            } else if meta.path.is_ident("skip") {
                assign_unique_mode(&mut mode, FieldMode::Skip, &meta)
            } else if meta.path.is_ident("rename") {
                if rename.is_some() {
                    return Err(meta.error(
                        "thuộc tính `rename` bị khai báo trùng lặp trên cùng một trường",
                    ));
                }
                let label: LitStr = meta.value()?.parse()?;
                if label.value().trim().is_empty() {
                    return Err(syn::Error::new_spanned(
                        &label,
                        "nhãn `rename` không được để rỗng",
                    ));
                }
                rename = Some(label);
                Ok(())
            } else {
                Err(meta.error(
                    "tuỳ chọn không hợp lệ; chỉ chấp nhận `sensitive`, `mask_last4`, `skip` hoặc `rename = \"...\"`",
                ))
            }
        })?;
    }

    let resolved_mode = mode.unwrap_or(FieldMode::Plain);
    if resolved_mode == FieldMode::Skip {
        if let Some(label) = &rename {
            return Err(syn::Error::new_spanned(
                label,
                "không thể kết hợp `skip` và `rename` trên cùng một trường",
            ));
        }
    }

    Ok(FieldAuditConfig {
        mode: resolved_mode,
        rename,
    })
}

/// `attributes(audit)` đăng ký thuộc tính bổ trợ để `rustc` chấp nhận `#[audit(...)]`
/// trên các trường của struct khi người dùng gắn `#[derive(SecurityAudit)]`.
#[proc_macro_derive(SecurityAudit, attributes(audit))]
pub fn security_audit_derive(input: TokenStream) -> TokenStream {
    expand_security_audit(input.into())
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

fn expand_security_audit(input: proc_macro2::TokenStream) -> syn::Result<proc_macro2::TokenStream> {
    let ast: DeriveInput = syn::parse2(input)?;
    let name = &ast.ident;
    let data_struct = match &ast.data {
        Data::Struct(s) => s,
        _ => {
            return Err(syn::Error::new_spanned(
                name,
                "SecurityAudit chỉ hỗ trợ `struct`, không hỗ trợ `enum` hoặc `union`",
            ));
        }
    };

    let mut entries = Vec::new();
    let mut seen_labels = HashSet::new();

    for (field, member) in data_struct.fields.iter().zip(data_struct.fields.members()) {
        let cfg = parse_field_audit(field)?;
        if cfg.mode == FieldMode::Skip {
            continue;
        }

        let label = match &cfg.rename {
            Some(custom) => custom.value(),
            None => match &member {
                Member::Named(ident) => ident.to_string(),
                Member::Unnamed(index) => index.index.to_string(),
            },
        };

        if !seen_labels.insert(label.clone()) {
            return Err(match &cfg.rename {
                Some(custom) => syn::Error::new_spanned(
                    custom,
                    format!("nhãn trường kiểm toán `{label}` bị trùng lặp"),
                ),
                None => syn::Error::new_spanned(
                    &member,
                    format!("nhãn trường kiểm toán `{label}` bị trùng lặp"),
                ),
            });
        }

        let token = match cfg.mode {
            FieldMode::Plain => quote! {
                (#label, ::std::string::ToString::to_string(&self.#member))
            },
            FieldMode::Sensitive => quote! {
                (#label, ::std::string::String::from("***ĐÃ ẨN***"))
            },
            FieldMode::MaskLast4 => quote! {
                (#label, {
                    let raw = ::std::string::ToString::to_string(&self.#member);
                    let count = raw.chars().count();
                    let mut out = ::std::string::String::from("****");
                    if count > 4 {
                        out.extend(raw.chars().skip(count - 4));
                    }
                    out
                })
            },
            FieldMode::Skip => unreachable!("đã lọc bỏ FieldMode::Skip ở trên"),
        };
        entries.push(token);
    }

    let (impl_generics, ty_generics, where_clause) = ast.generics.split_for_impl();
    Ok(quote! {
        impl #impl_generics SecurityAudit for #name #ty_generics #where_clause {
            fn audit_fields(&self) -> ::std::vec::Vec<(&'static str, ::std::string::String)> {
                ::std::vec![ #( #entries ),* ]
            }

            fn entity_kind() -> &'static str {
                ::core::stringify!(#name)
            }
        }
    })
}

// ============================================================================
// 2. ATTRIBUTE-LIKE: #[require_role("admin", "owner")]
// ============================================================================

/// Bọc một hàm hoặc phương thức: chèn kiểm tra phân quyền vai trò vào đầu thân hàm.
///
/// Quy ước: hàm được gắn phải nhận tham số `role: &str`, không phải `const fn`,
/// và trả về `Result<_, E>` với `E: From<&'static str>`.
#[proc_macro_attribute]
pub fn require_role(attr: TokenStream, item: TokenStream) -> TokenStream {
    expand_require_role(attr.into(), item.into())
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

fn expand_require_role(
    attr: proc_macro2::TokenStream,
    item: proc_macro2::TokenStream,
) -> syn::Result<proc_macro2::TokenStream> {
    let roles = Punctuated::<LitStr, Token![,]>::parse_terminated.parse2(attr)?;
    let mut func: ItemFn = syn::parse2(item)?;

    if roles.is_empty() {
        return Err(syn::Error::new_spanned(
            &func.sig.ident,
            "require_role cần ít nhất một vai trò, vd #[require_role(\"admin\")]",
        ));
    }

    let mut seen_roles = HashSet::new();
    let mut role_lits = Vec::with_capacity(roles.len());
    for role_lit in &roles {
        let val = role_lit.value();
        if val.trim().is_empty() {
            return Err(syn::Error::new_spanned(
                role_lit,
                "tên vai trò trong #[require_role] không được rỗng",
            ));
        }
        if !seen_roles.insert(val) {
            return Err(syn::Error::new_spanned(
                role_lit,
                "vai trò trong #[require_role] bị khai báo trùng lặp",
            ));
        }
        role_lits.push(role_lit);
    }

    if let Some(constness) = &func.sig.constness {
        return Err(syn::Error::new_spanned(
            constness,
            "#[require_role] không hỗ trợ `const fn`",
        ));
    }

    if matches!(func.sig.output, ReturnType::Default) {
        return Err(syn::Error::new_spanned(
            &func.sig,
            "hàm dùng #[require_role] phải trả về Result<_, E> (không hỗ trợ trả về `()`)",
        ));
    }

    let has_role_arg = func.sig.inputs.iter().any(|arg| match arg {
        FnArg::Typed(pt) => matches!(&*pt.pat, Pat::Ident(p) if p.ident == "role"),
        FnArg::Receiver(_) => false,
    });
    if !has_role_arg {
        return Err(syn::Error::new_spanned(
            &func.sig,
            "hàm dùng #[require_role] phải có tham số `role: &str`",
        ));
    }

    let fn_name = func.sig.ident.to_string();
    let original = &func.block;

    // Không khai báo biến cục bộ mới để tránh đụng độ với mã bên trong `#original`.
    let new_block: syn::Block = parse_quote! {{
        if ![ #( #role_lits ),* ].contains(&role) {
            return ::core::result::Result::Err(::core::convert::From::from(
                ::core::concat!("Từ chối truy cập `", #fn_name, "`: vai trò không được phép"),
            ));
        }
        #original
    }};
    *func.block = new_block;

    Ok(quote!(#func))
}

// ============================================================================
// 3. FUNCTION-LIKE: config! { TIMEOUT = 30 in 1..=300; PORT = 8443; }
// ============================================================================

struct SignedInt {
    neg: Option<Token![-]>,
    lit: LitInt,
}

impl Parse for SignedInt {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let neg: Option<Token![-]> = input.parse()?;
        let lit: LitInt = input.parse()?;
        Ok(Self { neg, lit })
    }
}

impl SignedInt {
    fn to_i64(&self) -> syn::Result<i64> {
        let suffix = self.lit.suffix();
        if !suffix.is_empty() && suffix != "i64" {
            return Err(syn::Error::new(
                self.lit.span(),
                format!("chỉ hỗ trợ số nguyên `i64` hoặc không hậu tố, gặp `{suffix}`"),
            ));
        }
        let digits = self.lit.base10_digits();
        let text = if self.neg.is_some() {
            format!("-{digits}")
        } else {
            digits.to_string()
        };
        text.parse::<i64>().map_err(|err| {
            syn::Error::new(self.lit.span(), format!("giá trị `i64` không hợp lệ: {err}"))
        })
    }
}

struct ConfigEntry {
    key: Ident,
    value: SignedInt,
    range: Option<(SignedInt, SignedInt)>,
}

struct ConfigInput {
    entries: Vec<ConfigEntry>,
}

impl Parse for ConfigInput {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let mut entries = Vec::new();
        while !input.is_empty() {
            let key: Ident = input.parse()?;
            input.parse::<Token![=]>()?;
            let value: SignedInt = input.parse()?;
            let range = if input.peek(Token![in]) {
                input.parse::<Token![in]>()?;
                let min: SignedInt = input.parse()?;
                input.parse::<Token![..=]>()?;
                let max: SignedInt = input.parse()?;
                Some((min, max))
            } else {
                None
            };
            input.parse::<Token![;]>()?;
            entries.push(ConfigEntry { key, value, range });
        }
        Ok(ConfigInput { entries })
    }
}

fn validate_screaming_snake_key(key: &Ident) -> syn::Result<String> {
    let name = key.to_string();
    let has_upper = name.chars().any(|c| c.is_ascii_uppercase());
    let has_lower = name.chars().any(|c| c.is_ascii_lowercase());
    let bad_underscore = name.starts_with('_') || name.ends_with('_') || name.contains("__");
    if !has_upper || has_lower || bad_underscore {
        return Err(syn::Error::new_spanned(
            key,
            format!("khóa cấu hình phải tuân thủ SCREAMING_SNAKE_CASE: `{name}`"),
        ));
    }
    Ok(name)
}

/// Dựng `BTreeMap<&'static str, i64>` từ DSL và kiểm chứng toàn bộ ràng buộc lúc biên dịch:
/// chuẩn tên `SCREAMING_SNAKE_CASE`, không trùng khóa, giá trị vừa `i64` và thỏa `in min..=max`.
#[proc_macro]
pub fn config(input: TokenStream) -> TokenStream {
    expand_config(input.into())
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

fn expand_config(input: proc_macro2::TokenStream) -> syn::Result<proc_macro2::TokenStream> {
    let parsed: ConfigInput = syn::parse2(input)?;
    let mut seen = HashSet::new();
    let mut pairs = Vec::with_capacity(parsed.entries.len());

    for ConfigEntry { key, value, range } in &parsed.entries {
        let name = validate_screaming_snake_key(key)?;
        if !seen.insert(name.clone()) {
            return Err(syn::Error::new_spanned(
                key,
                format!("khóa cấu hình `{name}` bị khai báo hai lần"),
            ));
        }

        let number = value.to_i64()?;
        if let Some((min_tok, max_tok)) = range {
            let min = min_tok.to_i64()?;
            let max = max_tok.to_i64()?;
            if min > max {
                return Err(syn::Error::new(
                    min_tok.lit.span(),
                    format!("khoảng kiểm chứng của `{name}` không hợp lệ: {min} > {max}"),
                ));
            }
            if !(min..=max).contains(&number) {
                return Err(syn::Error::new(
                    value.lit.span(),
                    format!(
                        "giá trị `{name}` = {number} nằm ngoài khoảng cho phép {min}..={max}"
                    ),
                ));
            }
        }

        pairs.push(quote! { (#name, #number) });
    }

    if pairs.is_empty() {
        Ok(quote! { ::std::collections::BTreeMap::<&'static str, i64>::new() })
    } else {
        Ok(quote! { ::std::collections::BTreeMap::from([ #( #pairs ),* ]) })
    }
}
```

**Bước 2 — Crate ứng dụng sử dụng macro.** Tệp `code/ch24/Cargo.toml`:

```toml
[package]
name = "ch24"
version = "0.1.0"
edition = "2024"

[dependencies]
# Crate macro thủ tục do chính chương này viết (proc-macro = true)
ch24_macros = { path = "../ch24_macros" }
```

Tệp `code/ch24/src/main.rs` (phần lõi triển khai và hàm điều phối):

```rust
#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fmt;

use ch24_macros::{SecurityAudit, config, require_role};

pub trait SecurityAudit {
    fn audit_fields(&self) -> Vec<(&'static str, String)>;
    fn entity_kind() -> &'static str;

    fn format_audit_line(&self) -> String {
        let pairs: Vec<String> = self
            .audit_fields()
            .into_iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect();
        format!("[{}] {}", Self::entity_kind(), pairs.join(", "))
    }
}

#[derive(SecurityAudit)]
pub struct BankAccount {
    #[audit(mask_last4)]
    pub account_number: String,
    #[audit(rename = "chu_tai_khoan")]
    pub account_owner: String,
    #[audit(sensitive)]
    pub pin_code: String,
    #[audit(skip)]
    pub internal_note: String,
}

pub struct SecretKeyMaterial([u8; 4]);

impl SecretKeyMaterial {
    pub const fn new(bytes: [u8; 4]) -> Self {
        Self(bytes)
    }

    pub const fn byte_len(&self) -> usize {
        self.0.len()
    }
}

#[derive(SecurityAudit)]
pub struct VaultSession {
    pub session_id: String,
    #[audit(sensitive)]
    pub master_key: SecretKeyMaterial,
    #[audit(skip)]
    pub ephemeral_scratch: SecretKeyMaterial,
}

#[derive(SecurityAudit)]
pub struct ApiToken(
    #[audit(mask_last4)]
    #[audit(rename = "token_mask")]
    pub String,
    pub u32,
);

#[derive(SecurityAudit)]
pub struct UnitPing;

#[derive(SecurityAudit)]
pub struct AuditEnvelope<T: fmt::Display> {
    pub trace_id: String,
    pub payload: T,
    #[audit(skip)]
    pub internal_tag: &'static str,
}

#[derive(SecurityAudit)]
pub struct BorrowedEvent<'a> {
    pub actor: &'a str,
    #[audit(sensitive)]
    pub auth_header: &'a str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicyError {
    pub message: String,
}

impl From<&'static str> for PolicyError {
    fn from(message: &'static str) -> Self {
        Self {
            message: message.to_string(),
        }
    }
}

impl fmt::Display for PolicyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for PolicyError {}

#[derive(Debug, Clone, PartialEq, Eq, SecurityAudit)]
pub struct TransferReceipt {
    pub tx_id: String,
    pub amount_vnd: u64,
    #[audit(rename = "approver_role")]
    pub approved_by: String,
}

#[require_role("admin", "owner")]
pub fn safe_transfer(
    sender: &str,
    recipient: &str,
    amount_vnd: u64,
    role: &str,
) -> Result<String, &'static str> {
    if sender.trim().is_empty() || recipient.trim().is_empty() {
        return Err("Tài khoản gửi và nhận không được rỗng");
    }
    if amount_vnd == 0 {
        return Err("Số tiền chuyển phải lớn hơn 0");
    }
    let _ = role;
    let transaction_id = "GD-99882233";
    Ok(format!(
        "Chuyển {amount_vnd} VND từ {sender} tới {recipient} thành công (Mã: {transaction_id})"
    ))
}

#[require_role("security_officer", "admin")]
pub fn rotate_vault_key(key_id: &str, role: &str) -> Result<TransferReceipt, PolicyError> {
    if key_id.trim().is_empty() {
        return Err(PolicyError::from("Mã khóa không được để trống"));
    }
    Ok(TransferReceipt {
        tx_id: format!("ROTATE-{key_id}"),
        amount_vnd: 0,
        approved_by: role.to_string(),
    })
}

pub struct SecurityGateway {
    pub gateway_id: String,
}

impl SecurityGateway {
    #[require_role("operator", "admin")]
    pub fn unlock_port(&self, port: u16, role: &str) -> Result<String, PolicyError> {
        if port == 0 {
            return Err(PolicyError::from("Cổng mạng 0 không hợp lệ"));
        }
        Ok(format!(
            "Gateway {} đã mở cổng {} theo lệnh của {}",
            self.gateway_id, port, role
        ))
    }
}

pub fn load_config() -> BTreeMap<&'static str, i64> {
    config! {
        TIMEOUT_SECS = 30 in 1..=300;
        MAX_RETRY = 3 in 0..=10;
        PORT = 8443 in 1..=65535;
        CLOCK_SKEW_OFFSET = -5 in -60..=60;
        MAX_TRANSFER_VND = 50_000_000 in 1_000..=1_000_000_000;
    }
}

pub fn evaluate_transfer_policy(
    account: &BankAccount,
    role: &str,
    amount_vnd: u64,
    cfg: &BTreeMap<&'static str, i64>,
) -> Result<(String, String), PolicyError> {
    let max_allowed = u64::try_from(cfg.get("MAX_TRANSFER_VND").copied().unwrap_or(0))
        .map_err(|_| PolicyError::from("Cấu hình MAX_TRANSFER_VND không hợp lệ"))?;
    if amount_vnd > max_allowed {
        return Err(PolicyError {
            message: format!("Vượt hạn mức giao dịch tối đa: {amount_vnd} > {max_allowed}"),
        });
    }
    let receipt = safe_transfer(&account.account_owner, "KhoBạc-01", amount_vnd, role)
        .map_err(PolicyError::from)?;
    Ok((receipt, account.format_audit_line()))
}
```

### Giải phẫu Kiến trúc Crate `ch24` & `ch24_macros` và Bất biến Cần Kiểm chứng

Bản thiết kế hai crate trên vận hành theo bốn lớp bất biến khép kín:

1. **Tách biệt ranh giới Biên dịch (`ch24_macros`) và Thực thi (`ch24`) với `#![forbid(unsafe_code)]`**:
   - Toàn bộ crate macro lẫn crate ứng dụng đều tuyệt đối không sử dụng `unsafe` và có `0` thuộc tính `#[allow(dead_code)]`.
   - `ch24_macros` tách mọi macro thành hai tầng: cổng `#[proc_macro*]` cực mỏng chỉ đổi kiểu `proc_macro::TokenStream` sang `proc_macro2::TokenStream`, còn toàn bộ phân tích AST và sinh mã nằm trong `expand_security_audit`, `expand_require_role`, `expand_config`. Nhờ đó `11` bài kiểm thử đơn vị trong `ch24_macros` kiểm chứng trực tiếp cả kết quả mở rộng lẫn các trường hợp từ chối sai cú pháp/sai bất biến ngay khi chạy `cargo test -p ch24_macros`.
2. **Bảo toàn thuộc tính, hình thái `struct` và giới hạn kiểu trong `SecurityAudit`**:
   - Thông qua `syn::Fields::members()`, một đường dẫn sinh mã duy nhất bao phủ cả struct đặt tên (`BankAccount`), tuple struct (`ApiToken`), unit struct (`UnitPing`), struct generic (`AuditEnvelope<T>`) và struct mang vòng đời (`BorrowedEvent<'a>`).
   - Bất biến bảo mật cốt lõi: không bao giờ lộ giá trị gốc của trường `sensitive`, `mask_last4` hoặc `skip` trong chuỗi `audit_fields()` (được kiểm chứng trên `BankAccount`, `CustomerMaskSample` tiếng Việt UTF-8, `VaultAllSkipped` và `VaultSession` mang khóa `SecretKeyMaterial` không cài `Debug`/`Display`).
   - Bất biến chống gõ nhầm: mọi xung đột (`#[audit(sensitive, skip)]`, `#[audit(skip, rename = "...")]`), nhãn rỗng, trùng nhãn đầu ra hoặc dùng trên `enum`/`union` đều bị chặn ở Giai đoạn 2 bằng `syn::Error`.
3. **Kiểm soát cổng RBAC không rò rỉ tác dụng phụ trong `#[require_role]`**:
   - Hàm được gắn bảo toàn nguyên vẹn thuộc tính ngoài (`#[inline]`), kiểu lỗi tùy biến `PolicyError` (qua `From<&'static str>`), phương thức `&self` trên `SecurityGateway`, và giữ nguyên biến `role` cho phần thân nghiệp vụ.
   - Bất biến tiên quyết: `count_authorized_call` chứng minh rằng khi `role` không hợp lệ, `#[require_role]` trả về `Err` trước khi dòng mã nghiệp vụ đầu tiên kịp chạy (`calls` vẫn bằng `0`).
4. **Xác thực cấu hình tĩnh trong `config!` và phối hợp đường ống**:
   - `config!` kiểm chứng định danh `SCREAMING_SNAKE_CASE`, chống trùng khóa, hỗ trợ số có dấu (kể cả `i64::MIN`), thập lục phân (`0x10`), dấu gạch dưới (`1_000`), kiểm tra miền `in min..=max`, và xử lý khối rỗng `config! {}` sạch sẽ thành `BTreeMap::<&'static str, i64>::new()`.
   - Hàm `evaluate_transfer_policy` phối hợp cả ba macro thành một quy trình thực thi ngoại tuyến tất định; `21` unit tests trong `code/ch24/src/main.rs` (cộng `11` unit tests trong `code/ch24_macros/src/lib.rs`, tổng cộng `32` bài kiểm thử) kiểm chứng toàn bộ đường đi thành công, ranh giới và từ chối lỗi.

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

| Mã lỗi / Chẩn đoán | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục chuẩn |
|---|---|---|---|
| **E0405** | `cannot find trait 'SecurityAudit' in this scope` | Mã do `#[derive(SecurityAudit)]` sinh ra viết `impl SecurityAudit for ...` không kèm đường dẫn, nhưng tệp gọi macro chưa `use` trait đó vào phạm vi. | Đưa trait vào phạm vi bằng `use ...::SecurityAudit;`, hoặc theo kiến trúc Facade Crate để macro sinh đường dẫn tuyệt đối `::my_lib::SecurityAudit`. |
| **E0404** | ``expected trait, found derive macro `SecurityAudit` `` | Bạn chỉ nhập derive macro từ `ch24_macros` (`use ch24_macros::SecurityAudit;`) mà quên chưa định nghĩa hoặc chưa `use` trait `SecurityAudit` cùng tên trong Không gian Kiểu. | Khai báo hoặc nhập đủ cả `trait SecurityAudit` lẫn derive macro `SecurityAudit` (hoặc tái xuất cả hai từ cùng một facade crate). |
| **E0277** | ``the trait bound `RawKey: Display` is not satisfied`` (hoặc `'NotTokens: ToTokens' is not satisfied`) | Hai biến thể phổ biến: (1) trường `Plain` không cài `Display` khi gọi `ToString::to_string`; (2) trong `quote! { #var }`, biến `#var` chưa cài `quote::ToTokens`; (3) in `{ast:#?}` khi thiếu feature `extra-traits` trên `syn`. | (1) Gắn `#[audit(sensitive)]` / `#[audit(skip)]` hoặc thêm bound `T: Display`; (2) đưa kiểu AST hoặc nguyên thủy hỗ trợ `ToTokens`; (3) bật `features = ["extra-traits"]` tạm thời khi gỡ lỗi. |
| **E0433** | ``failed to resolve: use of undeclared crate or module `std` `` | Đường dẫn tuyệt đối như `::std::string::String` bị gõ sai chính tả hoặc dùng trong crate `#![no_std]` mà không thông qua `::core` / `::alloc`. | Kiểm tra chính xác phân cấp `::core::...`, `::alloc::...`, `::std::...` tùy theo môi trường mục tiêu của crate ứng dụng. |
| **E0308** | `mismatched types` (expected `Result<..., E>`, found `()`) | Trong `#[proc_macro_attribute]`, khối mã chèn thêm câu lệnh phía sau `#original` làm thay đổi kiểu trả về cuối khối, hoặc `#[require_role]` đặt trên hàm trả kiểu không khớp `From<&'static str>`. | Với hậu kiểm, bọc `#original` trong `(|| #original)()` rồi trả lại kết quả; kiểm tra kiểu lỗi `E` có cài `From<&'static str>`. |
| **Lỗi cấu hình & thuộc tính** | `cannot find attribute 'audit' in this scope` / `attribute proc macro has incorrect signature` / `proc-macro derive panicked` | Quên `attributes(audit)` trong `#[proc_macro_derive]`; hàm `#[proc_macro_attribute]` nhận 1 `TokenStream` thay vì 2; hoặc gọi `.unwrap()` trong macro thay vì trả `syn::Error`. | Đăng ký `attributes(audit)`, dùng đúng chữ ký `(attr: TokenStream, item: TokenStream)`, và luôn chuyển lỗi qua `syn::Error::into_compile_error()`. |

### Chẩn đoán Thực tế cho Các Lỗi Biên dịch Kinh điển

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (dùng `rust,ignore` để minh họa):
use ch24_macros::{SecurityAudit, config, require_role};

#[derive(SecurityAudit)]
struct BadAccount {
    #[audit(sensitive, skip)] // (1) Xung đột chế độ -> lỗi ngay Giai đoạn 2 tại `skip`
    pin: String,
    #[audit(sensitiv)]        // (2) Gõ sai thuộc tính bổ trợ -> lỗi tại `sensitiv`
    token: String,
}

#[require_role("admin")]
fn missing_role_param(user: &str) -> Result<(), &'static str> { // (3) Thiếu tham số `role`
    Ok(())
}

fn bad_dsl() {
    let _cfg = config! {
        PORT = 8080;
        PORT = 70000 in 1..=65535; // (4) Khóa `PORT` trùng lặp!
        timeout = 30;              // (5) Không đúng chuẩn SCREAMING_SNAKE_CASE!
    };
}
```

Đầu ra chẩn đoán theo định dạng chuẩn của `rustc --edition 2024`:

```text
error: chỉ được chọn một chế độ kiểm toán cho mỗi trường (`sensitive`, `mask_last4` hoặc `skip`)
 --> src/main.rs:6:24
  |
6 |     #[audit(sensitive, skip)]
  |                        ^^^^

error: tuỳ chọn không hợp lệ; chỉ chấp nhận `sensitive`, `mask_last4`, `skip` hoặc `rename = "..."`
 --> src/main.rs:8:13
  |
8 |     #[audit(sensitiv)]
  |             ^^^^^^^^

error: hàm dùng #[require_role] phải có tham số `role: &str`
  --> src/main.rs:13:1
   |
13 | fn missing_role_param(user: &str) -> Result<(), &'static str> {
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

error: khóa cấu hình `PORT` bị khai báo hai lần
  --> src/main.rs:20:9
   |
20 |         PORT = 70000 in 1..=65535;
   |         ^^^^

error: khóa cấu hình phải tuân thủ SCREAMING_SNAKE_CASE: `timeout`
  --> src/main.rs:21:9
   |
21 |         timeout = 30;
   |         ^^^^^^^
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ

1. **Kiến trúc Host–Target và cầu nối `proc_macro2`**: Macro thủ tục được biên dịch thành thư viện động cho máy phát triển *Host* và chạy ở Giai đoạn 2 của `rustc` trước khi kiểm tra kiểu; tách logic mở rộng thành các hàm `expand_*` trên `proc_macro2::TokenStream` cho phép kiểm thử đơn vị toàn diện mà không bị panic bởi cầu nối `proc_macro`.
2. **Bộ ba Macro Thủ tục đúng vai trò**: `Custom Derive` chỉ bổ sung cài đặt trait mà giữ nguyên định nghĩa kiểu gốc; `Attribute-like` nhận `(attr, item)` để biến đổi hoặc bọc thân đối tượng; `Function-like` nhận token tự do để hiện thực hóa DSL kiểm chứng tĩnh lúc biên dịch.
3. **Thuộc tính Bổ trợ nghiêm ngặt & Bảo toàn Generics**: Luôn đăng ký `attributes(...)` trên `#[proc_macro_derive]`, đọc bằng `parse_nested_meta`, từ chối mọi khóa lạ hoặc xung đột thay vì âm thầm ghi đè, xử lý đồng nhất `Named`/`Unnamed`/`Unit` qua `fields.members()`, và dùng `ast.generics.split_for_impl()`.
4. **Bọc hàm an toàn trong Attribute Macro**: Phân biệt rõ Pre-Guard (đặt trước `#original` để bảo toàn `?`, `async`, `-> impl Trait`) và Post-Decorator (bọc `(|| #original)()` để tránh câu lệnh `return` sớm nhảy cóc qua lớp hậu kiểm), đồng thời hạn chế tạo biến cục bộ gây đụng độ tầm vực.
5. **Vệ sinh đường dẫn tuyệt đối & Báo lỗi giữ `Span`**: Trong `quote!`, luôn dùng `::std::...` và `::core::...` thay vì đường dẫn tương đối hay từ khóa \$crate; tuyệt đối không `.unwrap()` trong macro, mà chuyển toàn bộ lỗi qua `syn::Error::new_spanned` kết hợp `into_compile_error()`.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Mở rộng mô hình `SecurityAudit` & Mặt nạ `mask_last4` UTF-8)**:
   Viết trait `SecurityAuditLite` cùng hàm trợ giúp `mask_last4_utf8(raw: &str) -> String` (nếu `<= 4` ký tự trả về `"****"`, ngược lại trả `"****"` nối 4 ký tự cuối), sau đó cài đặt thủ công mã mà `#[derive(SecurityAudit)]` sinh ra cho:
   - Một struct đặt tên `CustomerRecord<'a>` mang vòng đời `'a` (có đủ trường `Plain`, `mask_last4`, `sensitive`, `skip`, `rename`).
   - Một struct bọc generic `AuditBox<T: std::fmt::Display>` và một kiểu `OpaquePin([u8; 4])` không cài `Debug`/`Display` được đánh dấu `sensitive`.
   Viết kiểm chứng đầy đủ trong `fn main()`.

2. **Bài tập 2 (Trung bình — Bộ Phân tích `Parse` & Kiểm chứng Tĩnh cho DSL `route_table!`)**:
   Mô phỏng cách viết `syn::parse::Parse` cho một Function-like Macro định tuyến HTTP với cú pháp từng dòng dạng `GET /orders => handler_name rate=100 in 1..=5000;` (hỗ trợ các phương thức `GET`, `POST`, `DELETE`). Bộ phân tích phải kiểm chứng lúc biên dịch (trả về lỗi mang vị trí dòng & token sai):
   - Phương thức HTTP chỉ nằm trong tập `{GET, POST, DELETE}`; đường dẫn bắt đầu bằng `'/'`;
   - Không được khai báo trùng cặp `(Method, Path)` trên toàn bảng định tuyến;
   - Tên hàm xử lý phải tuân thủ `snake_case` hợp lệ;
   - Giới hạn `rate` phải là số `u32` thỏa khoảng `in min..=max`.
   Chứng minh cả ca hợp lệ lẫn 4 ca lỗi bằng `assert!` trong `fn main()`.

3. **Bài tập 3 (Nâng cao — Đường ống Hợp nhất RBAC Decorator, Cô lập `return` sớm & Đường dẫn An toàn)**:
   Xây dựng một mô phỏng hoàn chỉnh cơ chế mở rộng của `#[require_role]` kết hợp `#[audit_post]` và `SecurityAudit` theo đúng kiến trúc của `ch24`:
   - Định nghĩa `PolicyCheckError` cài `From<&'static str>`, cấu trúc `AuditLogEntry` lưu dấu vết thực thi (`action`, `role`, `allowed`, `outcome_tag`), và hàm `with_role_and_audit(allowed_roles: &[&str], role: &str, action: &'static str, trail: &mut Vec<AuditLogEntry>, body: F) -> Result<T, PolicyCheckError>` dùng cơ chế bọc closure để cô lập `return` sớm bên trong `body`.
   - Cài đặt dịch vụ `TransferEngine` và `BankAuditRecord` (với mặt nạ `mask_last4` + `sensitive` + `skip`), kiểm chứng đồng thời: (a) vai trò bị từ chối tuyệt đối không làm biến đổi số dư hay kích hoạt `body` nhưng vẫn có dấu vết từ chối; (b) lỗi nghiệp vụ bên trong `body` vẫn hoàn tất ghi nhận `AuditLogEntry`; (c) nhật ký xuất ra không bao giờ chứa giá trị thô của trường `sensitive` hay `skip`.

---

### Gợi ý & Lời giải

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Để tránh lỗi cắt nhầm ký tự UTF-8 tiếng Việt nhiều byte, hãy dùng `.chars().count()` và `.chars().skip(count - 4)` thay vì chia lát cắt theo byte `&s[s.len() - 4..]`. Đối với `CustomerRecord<'a>` và `AuditBox<T: std::fmt::Display>`, chú ý khai báo `'a` và `T: std::fmt::Display` ở khối `impl<...>` tương tự đầu ra của `ast.generics.split_for_impl()`.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
use std::fmt;

pub trait SecurityAuditLite {
    fn audit_fields(&self) -> Vec<(&'static str, String)>;
    fn entity_kind() -> &'static str;
}

pub fn mask_last4_utf8(raw: &str) -> String {
    let count = raw.chars().count();
    let mut out = String::from("****");
    if count > 4 {
        out.extend(raw.chars().skip(count - 4));
    }
    out
}

pub struct OpaquePin([u8; 4]);

impl OpaquePin {
    pub const fn new(bytes: [u8; 4]) -> Self {
        Self(bytes)
    }

    pub const fn len(&self) -> usize {
        self.0.len()
    }
}

pub struct CustomerRecord<'a> {
    pub customer_id: &'a str,
    pub phone: &'a str,       // giả lập #[audit(mask_last4)] + #[audit(rename = "so_dien_thoai")]
    pub pin: OpaquePin,       // giả lập #[audit(sensitive)]
    pub internal_note: &'a str, // giả lập #[audit(skip)]
}

impl<'a> SecurityAuditLite for CustomerRecord<'a> {
    fn audit_fields(&self) -> ::std::vec::Vec<(&'static str, ::std::string::String)> {
        ::std::vec![
            ("customer_id", ::std::string::ToString::to_string(&self.customer_id)),
            ("so_dien_thoai", mask_last4_utf8(self.phone)),
            ("pin", ::std::string::String::from("***ĐÃ ẨN***")),
        ]
    }

    fn entity_kind() -> &'static str {
        ::core::stringify!(CustomerRecord)
    }
}

pub struct AuditBox<T: fmt::Display> {
    pub label: String,
    pub payload: T,
}

impl<T: fmt::Display> SecurityAuditLite for AuditBox<T> {
    fn audit_fields(&self) -> ::std::vec::Vec<(&'static str, ::std::string::String)> {
        ::std::vec![
            ("label", ::std::string::ToString::to_string(&self.label)),
            ("payload", ::std::string::ToString::to_string(&self.payload)),
        ]
    }

    fn entity_kind() -> &'static str {
        ::core::stringify!(AuditBox)
    }
}

fn main() {
    assert_eq!(mask_last4_utf8(""), "****");
    assert_eq!(mask_last4_utf8("1234"), "****");
    assert_eq!(mask_last4_utf8("Nguyễn"), "****uyễn");
    assert_eq!(mask_last4_utf8("0912345678"), "****5678");

    let rec = CustomerRecord {
        customer_id: "CUS-01",
        phone: "0912345678",
        pin: OpaquePin::new([1, 2, 3, 4]),
        internal_note: "VIP",
    };
    assert_eq!(rec.pin.len(), 4);
    assert_eq!(rec.internal_note, "VIP");
    assert_eq!(CustomerRecord::entity_kind(), "CustomerRecord");
    assert_eq!(
        rec.audit_fields(),
        vec![
            ("customer_id", String::from("CUS-01")),
            ("so_dien_thoai", String::from("****5678")),
            ("pin", String::from("***ĐÃ ẨN***")),
        ]
    );

    let boxed = AuditBox {
        label: String::from("retry_limit"),
        payload: 5_u32,
    };
    assert_eq!(AuditBox::<u32>::entity_kind(), "AuditBox");
    assert_eq!(
        boxed.audit_fields(),
        vec![
            ("label", String::from("retry_limit")),
            ("payload", String::from("5")),
        ]
    );
    println!("Bài tập 1: Kiểm chứng SecurityAuditLite thành công!");
}
```
</details>

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Hãy tách từng dòng DSL (bỏ dấu `;` cuối dòng), chia hai vế qua `" => "`, vế trái tách phương thức và đường dẫn, vế phải tách tên hàm cùng phần `" rate="` và khoảng `" in min..=max"`. Lưu `(method, path)` vào `HashSet<(String, String)>` để phát hiện tuyến trùng lặp và dùng `u32::from_str` để phát hiện lỗi miền ngay khi phân tích.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
use std::collections::{BTreeMap, HashSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HttpMethod {
    Get,
    Post,
    Delete,
}

impl HttpMethod {
    fn parse(raw: &str, line: usize) -> Result<Self, RouteCompileError> {
        match raw {
            "GET" => Ok(Self::Get),
            "POST" => Ok(Self::Post),
            "DELETE" => Ok(Self::Delete),
            _ => Err(RouteCompileError {
                line,
                token: raw.to_string(),
                message: format!("phương thức HTTP không hỗ trợ: `{raw}`"),
            }),
        }
    }

    fn as_str(&self) -> &'static str {
        match self {
            Self::Get => "GET",
            Self::Post => "POST",
            Self::Delete => "DELETE",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteSpec {
    pub method: HttpMethod,
    pub path: String,
    pub handler: String,
    pub rate_limit: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteCompileError {
    pub line: usize,
    pub token: String,
    pub message: String,
}

fn is_valid_snake_case(ident: &str) -> bool {
    !ident.is_empty()
        && !ident.starts_with('_')
        && !ident.ends_with('_')
        && !ident.contains("__")
        && ident.chars().next().is_some_and(|c| c.is_ascii_lowercase())
        && ident
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

pub fn compile_route_table(src: &str) -> Result<BTreeMap<(String, String), RouteSpec>, RouteCompileError> {
    let mut seen = HashSet::new();
    let mut routes = BTreeMap::new();

    for (idx, raw) in src.lines().enumerate() {
        let line = idx + 1;
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let body = trimmed.strip_suffix(';').ok_or_else(|| RouteCompileError {
            line,
            token: trimmed.to_string(),
            message: String::from("thiếu dấu `;` cuối khai báo tuyến"),
        })?;
        let (lhs, rhs) = body.split_once("=>").ok_or_else(|| RouteCompileError {
            line,
            token: body.to_string(),
            message: String::from("thiếu toán tử `=>`"),
        })?;

        let lhs_parts: Vec<&str> = lhs.split_whitespace().collect();
        if lhs_parts.len() != 2 {
            return Err(RouteCompileError {
                line,
                token: lhs.trim().to_string(),
                message: String::from("vế trái phải có dạng `<METHOD> <PATH>`"),
            });
        }
        let method = HttpMethod::parse(lhs_parts[0], line)?;
        let path = lhs_parts[1];
        if !path.starts_with('/') {
            return Err(RouteCompileError {
                line,
                token: path.to_string(),
                message: String::from("đường dẫn phải bắt đầu bằng `/`"),
            });
        }

        let key = (method.as_str().to_string(), path.to_string());
        if !seen.insert(key.clone()) {
            return Err(RouteCompileError {
                line,
                token: format!("{} {}", method.as_str(), path),
                message: String::from("tuyến đường bị khai báo trùng lặp"),
            });
        }

        let (handler_part, rate_part) = rhs.split_once("rate=").ok_or_else(|| RouteCompileError {
            line,
            token: rhs.trim().to_string(),
            message: String::from("thiếu mệnh đề `rate=<n> in <min>..=<max>`"),
        })?;
        let handler = handler_part.trim();
        if !is_valid_snake_case(handler) {
            return Err(RouteCompileError {
                line,
                token: handler.to_string(),
                message: format!("tên handler phải tuân thủ snake_case: `{handler}`"),
            });
        }

        let (val_str, range_str) = rate_part.split_once(" in ").ok_or_else(|| RouteCompileError {
            line,
            token: rate_part.trim().to_string(),
            message: String::from("thiếu khoảng kiểm chứng `in min..=max`"),
        })?;
        let rate: u32 = val_str.trim().parse().map_err(|_| RouteCompileError {
            line,
            token: val_str.trim().to_string(),
            message: String::from("giá trị `rate` không phải số nguyên u32"),
        })?;
        let (min_s, max_s) = range_str.trim().split_once("..=").ok_or_else(|| RouteCompileError {
            line,
            token: range_str.trim().to_string(),
            message: String::from("khoảng phải có dạng `min..=max`"),
        })?;
        let min: u32 = min_s.trim().parse().map_err(|_| RouteCompileError {
            line,
            token: min_s.trim().to_string(),
            message: String::from("cận dưới không phải u32"),
        })?;
        let max: u32 = max_s.trim().parse().map_err(|_| RouteCompileError {
            line,
            token: max_s.trim().to_string(),
            message: String::from("cận trên không phải u32"),
        })?;
        if min > max || !(min..=max).contains(&rate) {
            return Err(RouteCompileError {
                line,
                token: val_str.trim().to_string(),
                message: format!("giá trị rate={rate} không thỏa khoảng {min}..={max}"),
            });
        }

        routes.insert(
            key,
            RouteSpec {
                method,
                path: path.to_string(),
                handler: handler.to_string(),
                rate_limit: rate,
            },
        );
    }

    Ok(routes)
}

fn main() {
    let table = compile_route_table(
        "GET /orders => list_orders rate=200 in 1..=1000;\nPOST /orders => create_order rate=50 in 1..=200;",
    )
    .unwrap();
    assert_eq!(table.len(), 2);
    assert_eq!(table[&(String::from("POST"), String::from("/orders"))].rate_limit, 50);

    assert!(compile_route_table("PATCH /orders => edit_order rate=10 in 1..=50;").is_err());
    assert!(
        compile_route_table(
            "GET /orders => a rate=10 in 1..=50;\nGET /orders => b rate=20 in 1..=50;"
        )
        .is_err()
    );
    assert!(compile_route_table("GET /orders => BadName rate=10 in 1..=50;").is_err());
    assert!(compile_route_table("GET /orders => ok_name rate=9000 in 1..=500;").is_err());
    println!("Bài tập 2: Bộ phân tích route_table! kiểm chứng xong 5 kịch bản!");
}
```
</details>

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Trong `with_role_and_audit`, kiểm tra `allowed_roles.contains(&role)` **trước** khi gọi `body()` — nếu từ chối thì ghi một `AuditLogEntry { allowed: false, outcome_tag: "DENIED", .. }` rồi trả `Err` ngay. Khi vai trò hợp lệ, thực thi `let res = body();` rồi dựa vào `res.is_ok()` để đẩy `"OK"` hoặc `"FAILED"` vào `trail` trước khi trả `res`, bảo đảm mọi nhánh `return` sớm bên trong `body` đều được ghi nhận đầy đủ.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicyCheckError {
    pub message: String,
}

impl From<&'static str> for PolicyCheckError {
    fn from(message: &'static str) -> Self {
        Self {
            message: message.to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditLogEntry {
    pub action: &'static str,
    pub role: String,
    pub allowed: bool,
    pub outcome_tag: &'static str,
}

pub fn with_role_and_audit<T, F>(
    allowed_roles: &[&str],
    role: &str,
    action: &'static str,
    trail: &mut Vec<AuditLogEntry>,
    body: F,
) -> Result<T, PolicyCheckError>
where
    F: FnOnce() -> Result<T, PolicyCheckError>,
{
    if !allowed_roles.contains(&role) {
        trail.push(AuditLogEntry {
            action,
            role: role.to_string(),
            allowed: false,
            outcome_tag: "DENIED",
        });
        return Err(PolicyCheckError::from("Từ chối truy cập: vai trò không hợp lệ"));
    }

    let result = body();
    trail.push(AuditLogEntry {
        action,
        role: role.to_string(),
        allowed: true,
        outcome_tag: if result.is_ok() { "OK" } else { "FAILED" },
    });
    result
}

pub struct BankAuditRecord {
    pub account_no: String,
    pub pin_secret: String,
    pub internal_flag: String,
}

impl BankAuditRecord {
    pub fn safe_summary(&self) -> Vec<(&'static str, String)> {
        let count = self.account_no.chars().count();
        let mut masked = String::from("****");
        if count > 4 {
            masked.extend(self.account_no.chars().skip(count - 4));
        }
        vec![
            ("account_no", masked),
            ("pin_secret", String::from("***ĐÃ ẨN***")),
        ]
    }
}

pub struct TransferEngine {
    pub balance_vnd: u64,
}

impl TransferEngine {
    pub fn execute_transfer(
        &mut self,
        record: &BankAuditRecord,
        amount_vnd: u64,
        role: &str,
        trail: &mut Vec<AuditLogEntry>,
    ) -> Result<Vec<(&'static str, String)>, PolicyCheckError> {
        with_role_and_audit(&["admin", "owner"], role, "execute_transfer", trail, || {
            if amount_vnd == 0 {
                return Err(PolicyCheckError::from("Số tiền chuyển phải > 0"));
            }
            if amount_vnd > self.balance_vnd {
                return Err(PolicyCheckError::from("Số dư không đủ"));
            }
            self.balance_vnd -= amount_vnd;
            Ok(record.safe_summary())
        })
    }
}

fn main() {
    let mut engine = TransferEngine {
        balance_vnd: 1_000_000,
    };
    let record = BankAuditRecord {
        account_no: String::from("9704-1111-2222-8899"),
        pin_secret: String::from("Secret999"),
        internal_flag: String::from("VIP_ONLY"),
    };
    let mut trail = Vec::new();

    // 1. Vai trò trái phép -> bị chặn trước khi chạm vào `balance_vnd`
    let denied = engine.execute_transfer(&record, 200_000, "guest", &mut trail);
    assert!(denied.is_err());
    assert_eq!(engine.balance_vnd, 1_000_000);

    // 2. Vai trò hợp lệ nhưng lỗi nghiệp vụ (return sớm) -> trail vẫn ghi `FAILED`
    let failed = engine.execute_transfer(&record, 5_000_000, "admin", &mut trail);
    assert!(failed.is_err());
    assert_eq!(engine.balance_vnd, 1_000_000);

    // 3. Thành công -> trừ tiền và xuất nhật ký đã ẩn pin + bỏ internal_flag
    let ok = engine
        .execute_transfer(&record, 400_000, "owner", &mut trail)
        .unwrap();
    assert_eq!(engine.balance_vnd, 600_000);
    assert_eq!(
        ok,
        vec![
            ("account_no", String::from("****8899")),
            ("pin_secret", String::from("***ĐÃ ẨN***")),
        ]
    );
    assert!(ok.iter().all(|(_, v)| !v.contains("Secret999") && !v.contains("VIP_ONLY")));
    assert_eq!(record.pin_secret, "Secret999");
    assert_eq!(record.internal_flag, "VIP_ONLY");

    assert_eq!(
        trail,
        vec![
            AuditLogEntry {
                action: "execute_transfer",
                role: String::from("guest"),
                allowed: false,
                outcome_tag: "DENIED",
            },
            AuditLogEntry {
                action: "execute_transfer",
                role: String::from("admin"),
                allowed: true,
                outcome_tag: "FAILED",
            },
            AuditLogEntry {
                action: "execute_transfer",
                role: String::from("owner"),
                allowed: true,
                outcome_tag: "OK",
            },
        ]
    );
    println!("Bài tập 3: Hoàn tất kiểm chứng RBAC + Audit Decorator!");
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Lukas Wirth — *The Little Book of Rust Macros* (<https://veykril.github.io/tlborm/>): macro khai báo, TT muncher & Macro Hygiene.
2. Eugene Kohlbecker, Daniel P. Friedman, Matthias Felleisen & Bruce Duba — *Hygienic Macro Expansion* (ACM LFP, 1986).
3. David Tolnay — *`syn`, `quote` & `proc_macro2` Architecture* (<https://docs.rs/syn/>) & *The Rust Reference: Procedural Macros*.
