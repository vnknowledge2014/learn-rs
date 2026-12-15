# Chương 14: Ghép hàm, Curry hóa và Áp dụng từng phần (Function Composition, Currying & Partial Application)

## Giới thiệu & Mục tiêu học tập

Trong kỹ nghệ phần mềm thực tế, hai nhóm sự cố âm thầm nhưng dai dẳng bậc nhất thường xảy ra tại ranh giới lắp ghép các bước xử lý dữ liệu và truyền cấu hình hệ thống. Ở cực thứ nhất, nhiều đường ống lọc văn bản hoặc chuẩn hóa đầu vào web gặp lỗi **đảo ngược thứ tự xử lý** (*check-after-transform*): lập trình viên viết hai hàm trông đều nhận `String` và trả `String` hoặc `bool`, nhưng lại vô tình đặt bước che từ cấm (`censor`) hoặc chuẩn hóa chuỗi *trước* bước kiểm tra an toàn (`check_clean`). Vì hai hàm khớp kiểu bề mặt, chương trình vẫn biên dịch hoặc chạy trơn tru, thế nhưng từ khóa độc hại đã bị biến dạng hoặc che thành dấu sao trước khi bộ phân loại kịp nhìn thấy — khiến nhật ký kiểm duyệt ghi nhận sai lệch là `"HỢP LỆ"` trong khi dữ liệu gốc thực chất vi phạm chính sách. Chỉ một sai lầm về tính **không giao hoán của phép ghép hàm** đã phá vỡ toàn bộ bất biến nghiệp vụ mà trình kiểm kiểu thông thường không thể tự phát hiện nếu các bước không được tách biệt và lắp ghép rõ ràng.

Ở cực đối diện, các dịch vụ xử lý đơn hàng, gửi thư điện tử hay ghi nhật ký trong nhiều mã nguồn truyền thống thường để hàm nghiệp vụ tự đọc `std::env::var`, đồng hồ hệ thống, hoặc biến toàn cục ngay bên trong thân hàm. Hậu quả là chữ ký hàm che giấu hoàn toàn phụ thuộc thực sự của nó: chỉ cần chạy `cargo test` song song trên nhiều luồng với các biến môi trường khác nhau, các bài kiểm thử lập tức giẫm chân lên nhau (race condition trên môi trường tiến trình) hoặc vô tình gọi ra mạng thật. Trong khi đó, nếu giải quyết bài toán ghép hàm và curry hóa theo cách của Python (`functools.partial`), JavaScript (`a => b => ...`) hay `std::function` trong C++, mỗi tầng lồng hàm lại có nguy cơ cấp phát khung bộ nhớ trên Heap, làm phân mảnh con trỏ và ngăn cản bộ tối ưu hóa hợp nhất vòng lặp. Kế thừa nền tảng biểu diễn Stack và Heap ở [Chương 05](./chuong_05.md), quy tắc sở hữu ở [Chương 06](./chuong_06.md), vay mượn và vòng đời ở [Chương 07](./chuong_07.md) và [Chương 08](./chuong_08.md), xử lý lỗi `Result` ở [Chương 11](./chuong_11.md), kiến trúc Trait và Generics ở [Chương 12](./chuong_12.md) cùng trụ cột minh bạch tham chiếu tại [Chương 13](./chuong_13.md), chương này xây dựng trụ cột thứ hai của lập trình hàm: **Phép ghép hàm**, **Curry hóa** và **Áp dụng từng phần** theo chuẩn **Rust 2024** — đóng gói mọi công đoạn thành kiểu struct vô danh không chi phí trên Stack, sẵn sàng mở đường cho Closures ở [Chương 15](./chuong_15.md), đường ống `Iterator` ở [Chương 16](./chuong_16.md), hàm bậc cao ở [Chương 17](./chuong_17.md), đại số phạm trù ở [Chương 18](./chuong_18.md) và [Chương 19](./chuong_19.md), cũng như mô hình hóa miền ở [Chương 20](./chuong_20.md). Bạn có thể tra cứu đầy đủ bảng thuật ngữ Việt–Anh tại [GLOSSARY.md](./GLOSSARY.md).

Mục tiêu học tập của chương này:
- Đọc hợp đồng chữ ký hàm, thiết kế phép ghép hàm thuần và kiểm chứng luật phạm trù.
- Phân tích bố cục ngăn xếp không chi phí của `compose` tĩnh so với con trỏ béo `Box<dyn Fn>`.
- Xử lý vòng đời tham chiếu bằng HRTB `compose_ref` và ghép nhánh lỗi với `compose_result`.
- Triển khai curry hóa, giải curry, áp dụng từng phần và tiêm phụ thuộc không cần framework giả lập.
- Vận dụng bốn bộ kết hợp nền tảng và chọn lọc lối viết point-free rõ ràng.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Hãy hình dung toàn bộ kiến trúc xử lý dữ liệu của chương này thông qua hai hệ thống vật lý cực kỳ quen thuộc trong đời sống hằng ngày: một dây chuyền **ống lọc nước lắp ren nối tiếp** có lắp thêm van ngắt tự động và mắt kính quan sát, cùng một chiếc **máy pha cà phê đã khóa sẵn núm vặn** cho khách quen.

```text
┌────────────────────────────────────────────────────────────────────────────────────────┐
│     HÌNH TƯỢNG ĐỜI SỐNG: ỐNG NƯỚC LẮP REN (COMPOSE) & MÁY PHA CÀ PHÊ (PARTIAL)         │
├──────────────────────────────────────────┬─────────────────────────────────────────────┤
│    GHÉP HÀM = LẮP REN ỐNG NƯỚC + VAN     │    CURRY & PARTIAL = MÁY PHA KHÓA NÚM       │
│                                          │                                             │
│  Ống A→B          Van/Mắt   Ống B→C      │  Máy gốc 3 núm vặn cùng lúc:                │
│ ┌────────┐        ┌───┐    ┌────────┐    │    pha(loại_hạt, độ_đường, cỡ_ly)           │
│ │ Nước   │─ren B─►│tap│───►│ Nước   │    │                                             │
│ │ giếng  │        └───┘    │ đã lọc │    │  Quán quen CÀI SẴN 2 núm trước khi bán:     │
│ │ → lọc  │ (khớp kiểu B!)  │ → đun  │    │  ┌───────────────────────────────────────┐  │
│ └────────┘                 └────────┘    │  │ 1. loại_hạt = "Robusta"  [ĐÃ KHÓA]    │  │
│      ▼ VẶN KHỚP REN & KIỂM TRA ▼         │  │ 2. độ_đường = "Ít"       [ĐÃ KHÓA]    │  │
│ ┌───────────────────────────────────┐    │  │ 3. cỡ_ly    = ??? (chờ khách gọi)     │  │
│ │  Ống ghép duy nhất: giếng → sôi   │    │  └───────────────────────────────────────┘  │
│ └───────────────────────────────────┘    │                                             │
│  • Sai cỡ ren (khí ≠ nước) -> `rustc`    │  Khách chỉ hô đúng 1 chữ: "LY LỚN!"         │
│    chặn ngay lúc thiết kế (E0631).       │  -> Thực chất đang TIÊM CẤU HÌNH sẵn vào    │
│  • Ngược thứ tự (đun rồi mới lọc) ->     │     hàm mà không cần máy phải tự đi tìm!    │
│    nước vẫn chín nhưng cặn bẩn vẫn còn!  │                                             │
└──────────────────────────────────────────┴─────────────────────────────────────────────┘
```

### 1. Ống nước lắp ren, mắt kính quan sát và van an toàn (Phép ghép hàm)

Trong hệ thống cấp nước gia đình, bạn có hai đoạn ống chức năng tách rời:
- Đoạn ống thứ nhất nhận đầu vào là **nước giếng thô** (`A`) và cho ra **nước đã lọc cặn** (`B`).
- Đoạn ống thứ hai nhận đầu vào là **nước đã lọc cặn** (`B`) và cho ra **nước đun sôi tiệt trùng** (`C`).

Khi vặn ren hai đoạn ống này lại với nhau, bạn thu được **một đoạn ống hợp nhất** từ `A -> C`. Điểm cốt lõi của phép ghép là **tính bao đóng (closure of composition)**: người sử dụng đầu vòi cuối cùng không cần quan tâm bên trong ống có hai đoạn, ba đoạn hay mười đoạn; với họ, toàn bộ dây chuyền chỉ là một phép biến đổi duy nhất nhận `A` và trả `C`. Nếu muốn kiểm tra độ trong của nước ngay giữa dây chuyền mà không làm biến đổi dòng chảy, bạn gắn thêm một **mắt kính quan sát** (`tap`); nếu đoạn ống đầu phát hiện nước nhiễm phèn nặng, **van một chiều** (`compose_result`) tự động khóa dòng chảy ngay tại chỗ thay vì đẩy nước bẩn sang nồi đun phía sau.

Điều kiện bắt buộc để vặn khớp hai đoạn ống nằm ở **kích thước ren**: đầu ra của đoạn trước phải đồng nhất với đầu vào của đoạn sau. Nếu đoạn thứ nhất nhả ra nước lỏng (`usize`) trong khi đoạn thứ hai đòi đầu vào là chuỗi ký tự (`String`), trình biên dịch `rustc` đóng vai trò kỹ sư kiểm định sẽ chặn bản vẽ ngay lập tức bằng mã lỗi `E0631`. Tuy nhiên, cỡ ren chỉ bảo đảm hai ống *lắp được vào nhau*, chứ không tự bảo đảm *thứ tự lắp đúng logic nghiệp vụ*: nếu cả hai ống đều có đầu vào và đầu ra là nước (`String -> String`), việc lắp ống "đun sôi trước rồi mới lọc bùn" vẫn khớp ren hoàn toàn, nhưng chất lượng nước đầu ra sẽ sai hoàn toàn so với "lọc bùn trước rồi mới đun sôi".

### 2. Máy pha cà phê cài sẵn công thức (Curry hóa & Áp dụng từng phần)

Một chiếc máy pha cà phê chuyên nghiệp có ba núm điều chỉnh: *loại hạt*, *độ đường* và *cỡ ly*. Nếu mỗi khách hàng quen bước vào đều phải đọc lại đủ cả ba thông số, thao tác trở nên rườm rà và dễ nhầm lẫn. Người pha chế khôn ngoan sẽ tạo sẵn các cấu hình chuyên biệt: vặn cứng hai núm đầu tiên thành `"Robusta"` và `"Ít đường"`, rồi đóng khung thành một nút bấm riêng dán nhãn "Cà phê của anh Nam". Từ lúc đó, mỗi lần phục vụ chỉ cần một tham số duy nhất còn lại là *cỡ ly*.

Trong lập trình hệ thống, hành động **tách hàm nhiều tham số thành chuỗi hàm một tham số** là **Curry hóa (Currying)**, còn hành động **khóa cứng trước một hoặc vài tham số cấu hình/tài nguyên để tạo ra hàm chuyên dụng gọn hơn** là **Áp dụng từng phần (Partial Application)**. Kỹ thuật tưởng chừng đơn giản này lại chính là xương sống của **Tiêm phụ thuộc (Dependency Injection)** trong Rust thuần hàm: thay vì để hàm nghiệp vụ tự mò mẫm đọc biến môi trường hay mở kết nối mạng, ta truyền bộ ghi nhật ký hoặc danh sách cấu hình vào hàm nhà máy để khóa chặt chúng bên trong giá trị trả về.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Đọc Chữ ký Hàm như Hợp đồng & *Parametricity*

Trước khi ghép nối các hàm thành hệ thống lớn, kỹ sư Rust phải rèn kỹ năng đọc **chữ ký hàm (function signature)** như đọc một bản hợp đồng toán học khép kín. Khi kết hợp với quy tắc **hàm thuần túy** và **tính minh bạch tham chiếu** từ [Chương 13](./chuong_13.md), chữ ký hàm trong một hệ thống kiểu tĩnh mạnh như Rust tiết lộ gần như toàn bộ hành vi khả dĩ của hàm đó — một tính chất lý thuyết nổi tiếng gọi là **Parametricity** (thường được Philip Wadler tóm tắt qua bài báo kinh điển *Theorems for Free!*).

| Chữ ký hàm trong Rust | Không gian hành vi hợp lệ (khi thuần túy, không `panic!`) | Ý nghĩa thực chiến khi ghép đường ống |
|---|---|---|
| `fn f<T>(x: T) -> T` | **Chỉ có đúng một cách cài đặt duy nhất**: trả về chính `x` (`identity`). | Vì `T` hoàn toàn mờ đục (không có trait bound như `Clone` hay `Default`), hàm không thể tạo giá trị `T` mới, không thể đọc trường của `T`, chỉ có thể chuyển tiếp nguyên vẹn `x`. |
| `fn f<T>(x: T) -> usize` | Không thể phụ thuộc vào *nội dung dữ liệu* bên trong `x`; chỉ trả về hằng số hoặc kích thước kiểu `std::mem::size_of::<T>()`. | Nhận biết ngay đây là phép đo siêu dữ liệu kiểu hoặc hàm hằng, an toàn tuyệt đối trước lỗi dữ liệu đầu vào. |
| `fn f(x: &str) -> String` | Miền giá trị cụ thể cho phép cắt, chuẩn hóa, đổi hoa/thường hoặc tạo chuỗi mới từ lát cắt mượn bất kỳ. | Khai báo rõ hàm **chỉ đọc** bản mượn `&str` (không đoạt quyền sở hữu) và cấp phát một `String` mới độc lập làm đầu ra. |
| `fn f(x: String) -> Result<String, ModerationError>` | Chữ ký tự thú nhận hàm **có thể thất bại** ở một số giá trị biên (rỗng, quá dài) và đòi hỏi `x` theo quyền sở hữu. | Bắt buộc dùng phép ghép lan truyền lỗi (`compose_result`) thay vì `compose` thông thường nếu không muốn đánh mất kiểm soát lỗi. |
| `fn f(x: i32) -> impl Fn(i32) -> i32` | Hàm bậc cao đóng gói `x` vào một kiểu closure vô danh bất biến có thể gọi nhiều lần. | Là công thức chuẩn của hàm đã **curry hóa** hoặc **áp dụng từng phần** không cấp phát Heap. |

Điểm giá trị nhất của Parametricity là khả năng thu hẹp không gian sai sót: càng ít giả định về kiểu đầu vào và đầu ra (càng tổng quát với `<A, B, C>`), số cách cài đặt sai mà vẫn vượt qua được `rustc` càng tiến về không. Khi viết `pub fn compose<A, B, C>(f: impl Fn(A) -> B, g: impl Fn(B) -> C) -> impl Fn(A) -> C`, vì không có bất kỳ ràng buộc nào trên `A`, `B` hay `C`, chính bạn cũng không thể vô tình sửa đổi, nhân bản hay ghi log giá trị `x` ở giữa `f` và `g` — con đường duy nhất hợp kiểu để đi từ `A` sang `C` chính là gọi `g(f(x))`.

---

### 2. Phép ghép Hàm (`compose`, `compose3`, `compose4`) & Ba Tính chất Phạm trù

Trong ký hiệu toán học chuẩn, cho hai ánh xạ `f: A -> B` và `g: B -> C`, phép ghép ký hiệu là `g ∘ f: A -> C` (đọc là *"g sau f"*), định nghĩa bởi đẳng thức `(g ∘ f)(x) = g(f(x))`. Khi chuyển sang API của Rust, một quyết định thiết kế rất thực dụng là thứ tự tham số: viết `compose(f, g)` đặt **`f` đứng trước và `g` đứng sau** theo chiều dữ liệu chảy từ trái sang phải (giống luồng đọc tự nhiên `x -> f -> g`), trong khi thân hàm vẫn thực thi đúng biểu thức toán học `g(f(x))`:

```rust
pub fn compose<A, B, C>(f: impl Fn(A) -> B, g: impl Fn(B) -> C) -> impl Fn(A) -> C {
    move |x| g(f(x))
}
```

Để hỗ trợ đường ống dài hơn mà không phải lồng nhiều cặp ngoặc `compose(compose(f, g), h)`, ta mở rộng thành `compose3` và `compose4`, hoặc sử dụng **Extension Trait** `PipelineExt` với phương thức `.then(...)` để xâu chuỗi trực tiếp dạng `f.then(g).then(h)` tự nhiên như cách bạn gọi phương thức trên `Iterator` ở [Chương 16](./chuong_16.md).

Mọi hệ thống ghép hàm đúng đắn đều phải thỏa mãn ba tính chất nền tảng sau (trong đó hai tính chất đầu chính là tiên đề của một **Phạm trù — Category** mà chúng ta sẽ khai thác sâu tại [Chương 18](./chuong_18.md) và [Chương 19](./chuong_19.md)):

1. **Luật kết hợp (Associativity)**: `h ∘ (g ∘ f) == (h ∘ g) ∘ f`.
   Dù bạn nhóm cặp ống `(trim_whitespace ∘ collapse_whitespace)` trước rồi mới ghép `capitalize_first`, hay nhóm `(collapse_whitespace ∘ capitalize_first)` trước rồi gắn sau `trim_whitespace`, kết quả đầu ra trên mọi đầu vào đều giống hệt nhau. Tính kết hợp là điều kiện tiên quyết để tái cấu trúc (*refactoring*) an toàn: bạn có thể tách một đoạn ống 5 bước thành hai mô-đun con 2 bước và 3 bước mà không làm thay đổi một bit kết quả nào.
2. **Phần tử đơn vị (Identity Element)**: tồn tại hàm `identity<T>(x: T) -> T` sao cho `compose(identity, f) == f` và `compose(f, identity) == f`.
   Vai trò của `identity` tương đương số `0` trong phép cộng hoặc số `1` trong phép nhân: khi một cấu hình đường ống cần một bước tùy chọn (ví dụ không áp dụng biến đổi nào ở chế độ thử nghiệm), truyền `identity` giữ nguyên kiểu dữ liệu và hợp đồng đầu cuối mà không cần viết nhánh `if/else` đặc biệt.
3. **Tính KHÔNG giao hoán (Non-commutativity)**: nói chung `compose(f, g) != compose(g, f)`.
   Ngay cả khi cả hai hàm có cùng miền `String -> String` (gọi là các *tự đồng cấu — endomorphism*), việc đảo thứ tự hai bước gần như luôn cho kết quả khác nhau. Trong kiểm duyệt bình luận, nếu bạn chạy `censor` rồi mới chạy `check_clean`, mọi từ cấm đều đã bị thay bằng `****` nên `check_clean` trả về `true` giả tạo! Tương tự, trong chuẩn hóa văn bản, chạy `capitalize_first` trước `trim_whitespace` trên chuỗi `"  rust"` sẽ viết hoa ký tự `' '` (vẫn là khoảng trắng) rồi mới cắt khoảng trắng, làm kết quả là `"rust"` thay vì `"Rust"`!

#### Liên hệ với Luật Functor & Tối ưu Gộp Vòng lặp (*Loop Fusion*)

Mỗi khi bạn viết hai lần `.map()` liên tiếp trên một bộ lặp trong Rust:

```rust
let out: Vec<String> = raw_comments
    .iter()
    .map(trim_whitespace)
    .map(collapse_whitespace)
    .collect();
```

bạn đang áp dụng trực tiếp **Luật ghép của Functor (Functor Composition Law)**:
`iter.map(f).map(g) ≡ iter.map(compose(f, g))`.
Thay vì duyệt qua toàn bộ danh sách để tạo một `Vec<String>` trung gian sau bước `f`, rồi lại cấp phát và duyệt danh sách lần thứ hai cho bước `g` như các ngôn ngữ dùng mảng háo hức (*eager array mapping* trong JS hoặc Python list comprehension lồng nhau), trình biên dịch Rust và LLVM nhìn thấu qua kiểu lười biếng `Map<Map<Iter, F>, G>` và **hợp nhất (fuse)** hai hàm thuần `f` và `g` thành **đúng một vòng lặp duy nhất** xử lý từng phần tử từ đầu tới cuối trong thanh ghi CPU.

---

### 3. Giải phẫu Bộ nhớ & Trình biên dịch: *Zero-Cost* `impl Fn`, `ZST` `fn` Item, vs `Box<dyn Fn>`

Vì sao ghép hàm trong Rust được xem là **trừu tượng hóa không chi phí (*Zero-Cost Abstraction*)** trong khi ở Python, JavaScript hay thậm chí `std::function` của C++ lại tiềm ẩn chi phí cấp phát động và nhảy gián tiếp? Câu trả lời nằm hoàn toàn ở cách `rustc` biểu diễn hàm và closure trong tầng **MIR (*Mid-level Intermediate Representation*)** trước khi chuyển cho LLVM sinh mã máy.

Khi bạn khai báo một hàm thông thường như `pub fn trim_whitespace(s: &str) -> String`, bản thân hàm đó mang một kiểu duy nhất không thể gọi tên gọi là **kiểu mục hàm (*function item type*)** (ví dụ `fn(&str) -> String {trim_whitespace}`). Vì mọi thông tin về địa chỉ hàm đã cố định trong bảng ký hiệu lúc biên dịch và hàm không mang theo bất kỳ biến môi trường nào, kích thước của giá trị `trim_whitespace` trong bộ nhớ bằng **`0` byte — một Kiểu Kích thước Không (*Zero-Sized Type — ZST*)**! Chỉ khi bạn ép kiểu nó thành con trỏ hàm tường minh `let fp: fn(&str) -> String = trim_whitespace;`, giá trị đó mới tốn `1` từ máy (`8` byte trên hệ thống `64-bit`) để giữ địa chỉ mã máy.

Bây giờ hãy quan sát bố cục Stack và Heap khi ta dùng `compose3`, `truncate_curried`, con trỏ hàm `fn(...)` và chuỗi động `Box<dyn Fn(...)>` trên hệ thống `64-bit`:

```text
ĐỐI CHIẾU BỐ CỤC BỘ NHỚ STACK / HEAP / .rodata CỦA CÁC KỸ THUẬT GHÉP & CURRY (64-BIT)

[A] `let p = compose3(trim_whitespace, collapse_whitespace, capitalize_first);`
    Kiểu sinh ra ở MIR: struct Compose3Closure<F, G, H> { f: ZST, g: ZST, h: ZST }
    Stack: [ 0 byte! ]   Heap: [ 0 byte! ]
    Mã máy LLVM sinh ra cho `p(raw)`:
      -> Nội tuyến (inline) thẳng cả 3 hàm vào nơi gọi! KHÔNG có CALL gián tiếp!

[B] `let cut = truncate_curried(16);`  (Áp dụng từng phần bắt giữ `limit: usize`)
    Kiểu sinh ra ở MIR: struct TruncateClosure { limit: usize }
    Stack: ┌──────────────┐   Heap: [ 0 byte! ]
           │ limit: 16    │ (8 bytes = 1 * size_of::<usize>())
           └──────────────┘
    Mã máy: gọi trực tiếp `truncate(self.limit, s)` (hoặc inline thẳng), 0 cấp phát Heap!

[C] `let fp: fn(&str) -> String = trim_whitespace;`  (Con trỏ hàm thuần)
    Stack: ┌──────────────┐   Heap: [ 0 byte! ]
           │ 0x1004_a820  │ (8 bytes = 1 * size_of::<usize>())
           └──────────────┘
    Mã máy: nhảy gián tiếp `CALL rax` (khó inline trừ khi trình tối ưu chứng minh hằng số).

[D] `let dyn_pipe = compose_chain(vec![Box::new(collapse_whitespace), Box::new(capitalize_first)]);`
    Stack: `Vec` header (24 bytes) ──► Heap buffer chứa các Fat Pointer (16 bytes mỗi phần tử)
    Mỗi `Box<dyn Fn>`:
      ┌──────────────────┐       Heap (nếu closure có trạng thái; ZST không cần alloc thực)
      │ data_ptr         │ ─────► ┌────────────────────────────┐
      ├──────────────────┤        │ trạng thái bị bắt (nếu có) │
      │ vtable_ptr       │ ──┐    └────────────────────────────┘
      └──────────────────┘   │    Bảng `.rodata` Vtable cho `(Closure as Fn)`:
                             └──► │ drop_in_place | size | align | FnOnce::call_once | Fn::call │
    Mã máy: duyệt vòng lặp qua slice `Box<dyn Fn>`, mỗi bước nạp `vtable_ptr` -> `CALL [rax + offset]`.
```

Sơ đồ giải phẫu này chứng minh một sự thật phần cứng đắt giá:
1. Nếu bạn ghép 10 hàm thuần không bắt trạng thái bằng `compose` hoặc `.then()`, kích thước của cả đường ống trên Stack vẫn bằng **đúng `0` byte**! Việc tách nhỏ một hàm 100 dòng thành 10 hàm 10 dòng và nối chúng bằng `compose` không hề tốn thêm một byte RAM hay một chu kỳ CPU nào so với viết gộp bằng tay.
2. Khi bạn curry hóa một hàm bằng cách bắt giữ cấu hình số (`truncate_curried(16)`), toàn bộ giá trị khóa cứng nằm gọn trong `8` byte trên Stack, không chạm vào bộ cấp phát Heap (`malloc`/allocator).
3. Chỉ khi bạn cần cấu hình danh sách công đoạn **lúc chạy** (ví dụ đọc JSON để bật/tắt tùy ý 3 bộ lọc khác nhau trong cùng một mảng `Vec`) thì bạn mới chủ động trả giá bằng `Box<dyn Fn>` (`16` byte con trỏ béo + tra `vtable` như chúng ta đã khảo sát bố cục tại [Chương 12](./chuong_12.md)).

#### Vì sao từ khóa `move` là bắt buộc khi trả về closure (`E0373`)?

Hãy theo dõi vòng đời khung ngăn xếp (*Stack Frame*) khi gọi một hàm nhà máy như `truncate_curried(limit: usize)` nếu lập trình viên **quên** từ khóa `move`:

```text
TRẠNG THÁI NGĂN XẾP KHI QUÊN `move` (LỖI E0373) vs KHI CÓ `move`

[1] SAI — viết `|s| truncate(limit, s)` (không có `move`):
    Stack Frame `truncate_curried`:         Closure trả về cho hàm gọi:
    ┌────────────────────────┐              ┌────────────────────────────┐
    │ limit: 16  (@ 0x7ff08) │◄───mượn────│ ref_to_limit: &usize       │
    └────────────────────────┘              └────────────────────────────┘
                 │ (Hàm `truncate_curried` kết thúc -> POP Stack Frame!)
                 ▼
    [VÙNG NHỚ 0x7ff08 ĐÃ BỊ HỦY / GHI ĐÈ!]  ──► `ref_to_limit` thành CON TRỎ LƠ LỬNG!
    => `rustc` CHẶN ĐỨNG ngay lúc biên dịch với `error[E0373]`: closure may outlive `limit`.

[2] ĐÚNG — viết `move |s| truncate(limit, s)`:
    Stack Frame `truncate_curried`:         Closure trả về cho hàm gọi:
    ┌────────────────────────┐   CHÉP/MOVE  ┌────────────────────────────┐
    │ limit: 16              │─────────────►│ limit: 16  (SỞ HỮU RIÊNG!) │
    └────────────────────────┘              └────────────────────────────┘
    Hàm `truncate_curried` kết thúc an toàn -> bản sao/quyền sở hữu nằm gọn trong khung của người gọi!
```

Trong các ngôn ngữ có bộ thu gom rác như JavaScript hay Python, runtime âm thầm nâng biến `limit` từ Stack lên Heap (*closure boxing*) để biến đó sống dai theo closure. Rust kiên quyết từ chối cấp phát Heap ngầm; thay vào đó, từ khóa `move` ép closure **đoạt quyền sở hữu** (hoặc sao chép bit đối với kiểu `Copy` như `usize`) mọi biến bị bắt giữ vào thẳng trường của struct closure trả về.

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Xét ba đoạn khai báo dưới đây trên kiến trúc `64-bit` (`size_of::<usize>() == 8`):

1. `let a = compose(trim_whitespace, collapse_whitespace);`
2. `let b = make_max_length_check(280);`
3. `fn broken_factory(prefix: String) -> impl Fn(&str) -> String { |s| format!("{prefix}{s}") }`

Hãy trả lời nhanh trước khi mở rộng giải thích:
- `size_of_val(&a)` và `size_of_val(&b)` lần lượt bằng bao nhiêu byte, và có bao nhiêu byte được cấp phát trên Heap khi tạo `a` và `b`?
- Đoạn `broken_factory` gặp mã lỗi biên dịch gì và sửa thế nào? Nếu sửa xong, chuyện gì xảy ra khi gọi closure trả về `2` lần liên tiếp?

**Phân tích**:
- **Kích thước & Heap của `a` và `b`**:
  - `a` ghép hai hàm mục `fn` tĩnh không bắt giữ biến nào (`ZST` `0` byte + `ZST` `0` byte), nên `size_of_val(&a) == 0` byte và **`0` byte Heap**.
  - `b` bắt giữ một giá trị `max_chars: usize` (`move`), nên `size_of_val(&b) == 8` byte trên Stack và vẫn **`0` byte Heap** (chỉ khi hàm được *gọi* và tạo `Result`/`String` mới tính theo logic thân hàm).
- **Chẩn đoán `broken_factory`**:
  - Bị chặn ngay bởi **`E0373`**: closure chỉ mượn `&prefix` trong khung Stack của `broken_factory`, nhưng lại được trả về ra ngoài hàm sau khi `prefix` bị `Drop`.
  - **Cách sửa**: thêm `move` thành `move |s| format!("{prefix}{s}")`. Vì `format!("{prefix}{s}")` chỉ mượn đọc `&prefix` (qua `Display`) chứ không tiêu thụ quyền sở hữu `prefix`, closure tạo ra vẫn triển khai đầy đủ trait **`Fn`** và gọi được vô số lần liên tiếp mà không cần `.clone()` `prefix`!
</details>

---

### 4. Đường ống `Fn` / `FnMut` / `FnOnce`, Khó khăn Vòng đời (`HRTB` `for<'a>`) & Ghép Nhánh Lỗi (`compose_result`)

Khi mang phép ghép hàm từ lý thuyết toán học thuần vào lập trình hệ thống Rust 2024, bạn sẽ lập tức va chạm ba thực tế quan trọng của hệ thống sở hữu và mượn: **ba cấp độ trait closure**, **sự ghim cứng vòng đời tham số mượn (`E0597`)**, và **tính mờ đục vòng đời giải phóng của `impl FnMut` (`E0502`)**.

#### Ba cấp độ ghép hàm: `compose` (`Fn`), `compose_mut` (`FnMut`) và `compose_once` (`FnOnce`)

Trong Rust (sẽ giải phẫu chi tiết cấu tạo struct ẩn danh ở [Chương 15](./chuong_15.md)), trait closure tạo thành chuỗi kế thừa `Fn : FnMut : FnOnce`:
- **`compose` dùng `impl Fn`**: đòi hỏi cả hai công đoạn đều không sửa trạng thái bị bắt giữ. Nhờ vậy, đường ống trả về cũng là `impl Fn`, có thể gọi đồng thời qua `&self` hoặc chia sẻ bất biến nhiều lần. Nếu bạn lỡ truyền một closure có bộ đếm `count += 1` vào `compose`, `rustc` từ chối ngay với mã lỗi **`E0525`**.
- **`compose_mut` dùng `impl FnMut`**: hạ nới ràng buộc xuống `&mut self`, cho phép ghép các công đoạn tích lũy số liệu, bộ đếm kiểm duyệt, hoặc bộ kết hợp quan sát `tap(|s| log.push(s.clone()))`. Đổi lại, biến giữ đường ống phải gắn `mut`.
- **`compose_once` dùng `impl FnOnce`**: nhận các closure tiêu thụ hẳn biến sở hữu bên trong (ví dụ di chuyển một `String` không `Copy` vào kết quả mà không `.clone()`). Đường ống kết quả chỉ gọi được **duy nhất 1 lần**.

#### Bẫy ghim cứng Vòng đời `&str` (`E0597`) và Giải pháp *Higher-Ranked Trait Bounds* (`for<'a>`)

Hãy chú ý một bẫy cực kỳ tinh tế khi ghép các hàm nhận lát cắt mượn như `trim_whitespace(&str) -> String`:

```rust,ignore
// Giả sử `compose` định nghĩa đơn giản là:
// pub fn compose<A, B, C>(f: impl Fn(A) -> B, g: impl Fn(B) -> C) -> impl Fn(A) -> C

let normalize = compose(trim_whitespace, collapse_whitespace);
{
    let s1 = String::from("  xin  chào ");
    println!("{}", normalize(&s1)); // LỖI E0597: `s1` does not live long enough!
}
let s2 = String::from("  tạm  biệt ");
println!("{}", normalize(&s2));
```

Tại sao đoạn mã tưởng hoàn toàn vô hại trên lại bị Borrow Checker chặn với **`E0597`**, trong khi viết `normalize("  xin  chào ")` lại chạy bình thường?
Nguyên nhân nằm ở tham số kiểu tổng quát `A` trong `compose<A, B, C>`: khi Rust gặp lời gọi `compose(...)`, tham số kiểu `A` **bắt buộc phải được đơn hình hóa thành một kiểu cụ thể duy nhất**, tức `&'specific str` cho một vòng đời `'specific` cố định nào đó! Với chuỗi hằng `"  xin  chào "`, vòng đời đó là `'static`, sống suốt chương trình nên mọi lần gọi đều khớp. Nhưng với biến cục bộ `s1` bị hủy ngay cuối khối `{ ... }`, trình biên dịch buộc phải kéo dài `'specific` từ dòng khai báo `s1` cho tới tận lúc biến `normalize` bị `Drop` ở cuối hàm (vì sau `s1` vẫn còn `normalize(&s2)`!) — mâu thuẫn trực tiếp với phạm vi sống ngắn ngủi của `s1`.

Lời giải chính thống của Rust là **Ràng buộc Trait Bậc cao (*Higher-Ranked Trait Bound — HRTB*)** với lượng từ **`for<'a>`**:

```rust
pub fn compose_ref<T: ?Sized, B, C>(
    f: impl for<'a> Fn(&'a T) -> B,
    g: impl Fn(B) -> C,
) -> impl for<'a> Fn(&'a T) -> C {
    move |x| g(f(x))
}
```

Ký hiệu `impl for<'a> Fn(&'a T) -> B` đọc là: *"một hàm hoạt động đúng với **mọi** vòng đời `'a` bất kỳ do người gọi đưa vào tại từng thời điểm gọi"* (thay vì bị đóng đinh vào một `'a` duy nhất lúc khởi tạo đường ống). Nhờ thêm `+ ?Sized` trên `T`, `compose_ref` và `RefPipelineExt::then_ref` chấp nhận trực tiếp kiểu DST như `str` hoặc `[u8]` thông qua `&'a str`, cho phép tái sử dụng một `normalize` duy nhất xuyên suốt hàng triệu dòng dữ liệu mượn ngắn hạn trong vòng lặp mà không cần sao chép `String` dư thừa.

#### Bẫy Vòng đời Mượn Kín trên Kiểu Trả về Mờ đục `impl FnMut` (`E0502`)

Khi một nhà máy như `make_validator` hoặc `make_strict_moderator` nhận một closure ghi nhật ký `|rec| log_book.push(rec)` (đang giữ `&mut log_book`) và trả về **`impl FnMut(...)`**, hãy nhớ rằng kiểu trả về `impl FnMut(...)` là **kiểu tồn tại mờ đục (*opaque RPIT*)**. Trình kiểm tra mượn của Rust không nhìn xuyên qua lớp vỏ mờ đục đó để biết liệu closure bên trong có cài đặt hàm hủy `Drop` đặc biệt chạm vào `&mut log_book` hay không; do vậy nó giả định an toàn rằng mượn `&mut log_book` **kéo dài tận đến khi biến `validator` bị hủy cuối tầm vực**. Nếu bạn viết `println!("{}", log_book.len());` ngay sau khi gọi `validator(...)` trong cùng một khối mà chưa giải phóng `validator`, trình biên dịch sẽ báo **`E0502`** (vừa có `&mut` ngầm giữ bởi `validator`, vừa đòi `&` từ `log_book.len()`). Cách xử lý chuẩn mực cực kỳ gọn: bọc vòng đời dùng `validator` trong một khối `{ ... }` riêng, hoặc gọi tường minh `drop(validator);` trước khi đọc `log_book`.

#### Ghép Nhánh có thể Thất bại (`compose_result` — Kleisli Composition)

Không phải mọi công đoạn trong thực tế đều là hàm toàn phần: một bình luận toàn dấu cách `"   \t\0  "` sau khi cắt sạch sẽ trở thành rỗng, hoặc một đoạn văn quá dài vượt giới hạn `max_chars` của cơ sở dữ liệu. Thay vì ném ngoại lệ hay để từng bước lồng `match` sâu nhiều tầng, ta ghép các hàm có chữ ký `A -> Result<B, E>` và `B -> Result<C, E>` qua `compose_result`:

```rust
pub fn compose_result<A, B, C, E>(
    f: impl Fn(A) -> Result<B, E>,
    g: impl Fn(B) -> Result<C, E>,
) -> impl Fn(A) -> Result<C, E> {
    move |x| f(x).and_then(&g)
}
```

Cơ chế `.and_then(&g)` bảo đảm tính **ngắn mạch (short-circuiting)**: nếu `f(x)` trả về `Err(e)`, hàm `g` **tuyệt đối không được gọi** và lỗi `Err(e)` được trả thẳng về đầu ra. Đây chính là phép ghép mũi tên Kleisli (`>=>`) mà bạn sẽ gặp lại ở phần Đơn nguyên (*Monad*) tại [Chương 19](./chuong_19.md).

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Quan sát đoạn mã sau và dự đoán lỗi nào sẽ xuất hiện ở các vị trí đánh dấu `(1)`, `(2)`, `(3)`:

```rust,ignore
let mut audit = Vec::<String>::new();
let log_step = |s: String| -> String {
    audit.push(s.clone());
    s
};

let p1 = compose(trim_whitespace, log_step); // (1)

let mut validator = make_validator(&is_clean, &censor, |r| audit.push(r.verdict));
let _out = validator(1, "  xin chào ");
println!("Số log: {}", audit.len());         // (2)

let p2 = compose(trim_whitespace, collapse_whitespace);
{
    let tmp = String::from("  a  b ");
    let _ = p2(&tmp);                        // (3)
}
let _ = p2("  c  d ");
```

**Phân tích**:
- **Vị trí `(1)` BỊ CHẶN với `E0525`**: `log_step` thay đổi `audit` qua `audit.push(...)` nên chỉ cài đặt `FnMut`, trong khi `compose` yêu cầu `impl Fn`. Phải chuyển sang dùng `compose_mut`.
- **Vị trí `(2)` BỊ CHẶN với `E0502`**: `validator` có kiểu trả về mờ đục `impl FnMut(...)` đang nắm giữ mượn khả biến `&mut audit` cho tới tận cuối tầm vực (hoặc khi `drop(validator)` chạy). Đọc `audit.len()` khi `validator` vẫn còn sống vi phạm quy tắc *Aliasing XOR Mutability*. Chỉ cần thêm `drop(validator);` hoặc đặt `validator` trong một khối `{ ... }` riêng trước dòng `println!`.
- **Vị trí `(3)` BỊ CHẶN với `E0597`**: `compose<A, B, C>` ghim kiểu `A` thành `&'specific str` duy nhất, nên không thể chấp nhận `tmp` có vòng đời ngắn hơn biến `p2`. Đổi sang `compose_ref` dùng lượng từ HRTB `for<'a>` sẽ giải quyết triệt để.
</details>

---

### 5. Curry hóa (`curry2`, `uncurry2`) & Rào cản `E0562` của Rust 2024

Khái niệm **Curry hóa (*Currying*)** — đặt theo tên nhà toán học Haskell Curry (và công trình trước đó của Moses Schönfinkel) — phát biểu rằng mọi hàm nhận đồng thời nhiều tham số đều đẳng cấu với một chuỗi hàm lồng nhau mà mỗi bước chỉ nhận đúng **1** tham số:

$$(A \times B \to C) \;\cong\; (A \to (B \to C))$$

Trong các ngôn ngữ thuần hàm như Haskell hay OCaml, mọi hàm *mặc định* đều được curry hóa tự động ở cấp cú pháp: khi bạn viết `add a b = a + b`, nó thực chất là `add = \a -> (\b -> a + b)`. Trái lại, **Rust 2024 KHÔNG tự động curry hóa hàm**. Sự đánh đổi này là hoàn toàn có chủ đích trong thiết kế ngôn ngữ hệ thống:
1. **Hiệu năng dự đoán được**: gọi `add(a, b)` truyền thẳng cả hai đối số vào thanh ghi CPU trong một lệnh `CALL`, không tạo ra closure trung gian cho từng tham số nếu người dùng không yêu cầu.
2. **Quản trị sở hữu tường minh**: mỗi tham số trung gian bị giữ lại giữa hai lần gọi đòi hỏi trình biên dịch phải quyết định ai sở hữu hoặc mượn nó trong bao lâu (`Clone`, `move`, hay `'a`). Nếu tự động curry hóa ngầm mọi hàm, mã nguồn Rust sẽ tràn ngập lỗi vòng đời khó đoán.

Khi cần curry hóa trong Rust, bạn có hai công cụ với chi phí bộ nhớ hoàn toàn khác nhau:

1. **Curry hóa viết tay cho một hàm cụ thể (*Zero-Cost*)**:
   ```rust
   pub fn truncate_curried(limit: usize) -> impl Fn(&str) -> String {
       move |s: &str| truncate(limit, s)
   }
   ```
   Vì chỉ có **một** lớp `-> impl Fn(...)`, Rust tạo một struct closure `8` byte trên Stack giữ `limit` — hoàn toàn không cấp phát Heap.
2. **Hàm chuyển đổi tổng quát `curry2` và Rào cản `E0562`**:
   Điều gì xảy ra nếu bạn muốn viết một hàm bậc cao `curry2` tổng quát cho mọi hàm `f: (A, B) -> C`? Nếu bạn thử viết:
   ```rust,ignore
   pub fn bad_curry<A: Clone, B, C>(f: impl Fn(A, B) -> C) -> impl Fn(A) -> impl Fn(B) -> C
   ```
   trình biên dịch `rustc` sẽ từ chối ngay lập tức với mã lỗi **`E0562`: `` `impl Trait` is not allowed in the return type of `Fn` trait bounds ``**! Lý do kỹ thuật là `impl Trait` ở vị trí trả về chỉ hợp lệ tại tầng ngoài cùng của định nghĩa `fn`, chứ không được phép lồng bên trong tham số trait khác như `Fn(A) -> impl Fn(B) -> C`.
   Để `curry2` tổng quát biên dịch được trên Rust ổn định **và** cho phép gọi lớp ngoài nhiều lần để đúc ra nhiều hàm con độc lập (ví dụ `let f2 = curried(2); let f5 = curried(5);`), ta kết hợp hai kỹ thuật:
   - Dùng `std::rc::Rc::new(f)` để chia sẻ hàm gốc `f` giữa mọi closure lớp trong mà không đòi hỏi `f` phải cài `Clone` (và tránh tiêu thụ `f` ngay lần gọi đầu tiên).
   - Dùng `Box<dyn Fn(B) -> C>` làm kiểu trả về cụ thể cho lớp trong, vượt qua `E0562` và giúp mỗi hàm con giữ `Rc::clone(&shared)` cùng bản sao `a.clone()` một cách an toàn.

   Ngược lại, phép biến đổi nghịch đảo **`uncurry2`** lại hoàn toàn **không cần `Box<dyn>`** vì kiểu closure lớp trong có thể đặt thành tham số generic `<G: Fn(B) -> C>`:
   ```rust
   pub fn uncurry2<A, B, C, G>(f: impl Fn(A) -> G) -> impl Fn(A, B) -> C
   where
       G: Fn(B) -> C,
   {
       move |a, b| f(a)(b)
   }
   ```
   Chính sự bất đối xứng giữa `curry2` (phải đóng hộp `Box<dyn>` + `Rc`) và `truncate_curried` / `partial_first` (không đóng hộp, `0` Heap) giải thích vì sao cộng đồng Rust ưu tiên viết **hàm nhà máy curry hóa trực tiếp** hoặc dùng **Áp dụng từng phần** thay vì lạm dụng `curry2` tổng quát.

---

### 6. Áp dụng từng phần (`partial_first`, `partial_second`), Nhà máy Sinh hàm & Tiêm Phụ thuộc Thuần hàm

Người mới học lập trình hàm thường đánh đồng **Curry hóa** với **Áp dụng từng phần (*Partial Application*)**. Dù có quan hệ mật thiết, đây là hai phép biến đổi khác nhau về hình thức lẫn chi phí bộ nhớ trong Rust:

| Tiêu chí so sánh | Curry hóa (`Currying`) | Áp dụng từng phần (`Partial Application`) |
|---|---|---|
| **Bản chất biến đổi** | Tách hàm `n` tham số thành chuỗi `n` hàm đơn trị (`(A, B, C) -> D` thành `A -> B -> C -> D`). | Khóa sẵn `k` tham số của một hàm `n` tham số, trả về một hàm nhận `n - k` tham số còn lại. |
| **Có tính toán ngay?** | Bước chuyển đổi cấu trúc không khóa giá trị đầu vào nào (chỉ đổi hình dạng hàm). | Trực tiếp nhận và đóng gói giá trị cấu hình `first: A` vào closure trả về. |
| **Chi phí trong Rust 2024** | Hàm `curry2` tổng quát tốn `Rc` + `Box<dyn Fn>` trên Heap (trừ khi viết tay 2 tầng cho hàm cụ thể). | `partial_first` và `partial_second` dùng duy nhất một `impl Fn(...)` trên Stack — **0 byte cấp phát Heap**! |

Hai bộ kết hợp `partial_first` và `partial_second` là công cụ trực tiếp nhất để cố định nhanh đối số thứ nhất hoặc đối số thứ hai của bất kỳ hàm hai ngôi nào:

```rust
pub fn partial_first<A: Clone, B, C>(f: impl Fn(A, B) -> C, first: A) -> impl Fn(B) -> C {
    move |second| f(first.clone(), second)
}

pub fn partial_second<A, B: Clone, C>(f: impl Fn(A, B) -> C, second: B) -> impl Fn(A) -> C {
    move |first| f(first, second.clone())
}
```

#### Nhà máy Sinh hàm & Tối ưu Tính toán trước (*Pre-computation in Factories*)

Áp dụng từng phần không chỉ để rút gọn tham số; nó còn là mẫu thiết kế hiệu năng cao gọi là **Khởi tạo trước trong Nhà máy (Factory Pre-computation)**. Xét hàm `make_censor(banned_words: Vec<String>) -> impl Fn(String) -> String` trong dự án Chương 14. Nếu ta xử lý đơn giản bằng cách đưa thẳng `banned_words` vào trong closure rồi mỗi lần kiểm duyệt bình luận lại gọi `.to_lowercase()` trên từng từ cấm, chương trình sẽ lãng phí hàng triệu phép cấp phát chuỗi lặp đi lặp lại. Thay vào đó, `make_censor` thực hiện bước chuyển đổi danh sách từ cấm sang `Vec<Vec<char>>` chữ thường **đúng một lần duy nhất** ngay bên ngoài closure lúc khởi tạo nhà máy:

```rust
pub fn make_censor(banned_words: Vec<String>) -> impl Fn(String) -> String {
    // Chạy ĐÚNG 1 LẦN lúc khởi tạo nhà máy: hạ chữ thường và loại chuỗi rỗng
    let banned: Vec<Vec<char>> = banned_words
        .into_iter()
        .map(|word| word.chars().map(lower_char).collect())
        .filter(|word: &Vec<char>| !word.is_empty())
        .collect();
    move |text: String| {
        // Khi kiểm duyệt hàng ngàn bình luận: chỉ đọc trực tiếp `banned` đã chuẩn bị sẵn!
        /* ... so khớp theo cửa sổ ký tự và che dấu `*` ... */
        let original: Vec<char> = text.chars().collect();
        let lower: Vec<char> = original.iter().copied().map(lower_char).collect();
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
```

Nhờ cấu trúc đó, phần dữ liệu đã tiền xử lý thuộc hoàn toàn quyền sở hữu của closure thông qua `move`, biến closure trở thành một máy trạng thái bất biến tốc độ cao (`Fn`).

#### Tiêm phụ thuộc bằng Áp dụng từng phần (*Functional Dependency Injection*)

Hãy đặt hai cách thiết kế bộ kiểm duyệt bình luận cạnh nhau để thấy sức mạnh kiến trúc của áp dụng từng phần:

```rust,ignore
// ❌ PHỤ THUỘC ẨN: Hàm tự gọi biến môi trường hoặc ghi vào tệp toàn cục
fn validate_bad(id: u32, raw: &str) -> String {
    let words = read_banned_words_from_env_or_disk(); // Ẩn khỏi chữ ký!
    let cleaned = censor_with_words(words, raw);      // Sai thứ tự nếu không check trước!
    write_audit_to_real_database(id, "...");          // Muốn test phải dựng DB thật hoặc mock!
    cleaned
}

// ✅ TIÊM PHỤ THUỘC BẰNG ÁP DỤNG TỪNG PHẦN: Mọi năng lực lộ rõ trên chữ ký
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
        // Bất biến thứ tự: kiểm tra TRƯỚC khi che để từ cấm không bị xóa mất dấu vết!
        let verdict = if check_clean(&trimmed) {
            "HỢP LỆ"
        } else {
            "CHỨA TỪ CẤM — ĐÃ CHE"
        };
        let cleaned = sanitize(trimmed);
        log(LogRecord { comment_id: id, verdict: verdict.to_string() });
        cleaned
    }
}
```

Với `make_validator` (và phiên bản đầy đủ `make_strict_moderator`), các phụ thuộc môi trường (`check_clean`, `sanitize`, `log`) được **khóa chặt một lần ở tầng vỏ hệ thống (Imperative Shell)** khi khởi động ứng dụng; toàn bộ phần nghiệp vụ còn lại chỉ gọi `validator(id, raw)` với chữ ký gọn nhẹ tuyệt đối. Khi chạy unit test, bạn chỉ việc truyền vào `|r| logs.push(r)` hoặc `|_| count += 1` để kiểm chứng toàn bộ hành vi một cách tất định ngoại tuyến, không cần thư viện mocking hay biến môi trường phức tạp — đây là tiền đề trực tiếp cho kiến trúc *"Lõi Thuần túy — Vỏ Mệnh lệnh"* tại [Chương 20](./chuong_20.md).

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Hãy giải đáp ba câu hỏi kiến trúc sau:
1. Trong `curry2`, tại sao ta phải bọc hàm `f` trong `Rc::new(f)` thay vì chỉ viết `move |a| Box::new(move |b| f(a.clone(), b))`?
2. Nếu một kỹ sư sơ ý đảo thứ tự 2 dòng bên trong `make_validator` thành `let cleaned = sanitize(trimmed);` rồi mới gọi `check_clean(&cleaned)`, hệ thống vẫn biên dịch xanh 100% nhưng hậu quả gì xảy ra khi chạy?
3. Khi cố định `limit = 20` cho hàm `truncate(limit: usize, s: &str) -> String`, nên chọn `curry2(truncate)(20)` hay `partial_first(truncate, 20)` / `truncate_curried(20)`? Vì sao?

**Phân tích**:
1. **Vai trò của `Rc::new(f)`**: Closure ngoài có chữ ký `impl Fn(A) -> Box<dyn Fn(B) -> C>`, nghĩa là nó phải được gọi **nhiều lần** để sinh ra nhiều closure con (ví dụ `let mul2 = curried(2); let mul5 = curried(5);`). Nếu closure ngoài chuyển quyền sở hữu duy nhất của `f` vào `Box::new(move |b| f(...))` ở lần gọi đầu tiên, lần gọi thứ hai sẽ không còn `f` — trình biên dịch lập tức chặn với `E0507`. `Rc::clone(&shared)` cấp thêm một con trỏ đếm tham chiếu (với kiểu `'static`) để nhiều closure con cùng chia sẻ an toàn một bản thể `f` trên Heap mà không bắt buộc `f: Clone`.
2. **Hậu quả đảo thứ tự kiểm tra và che**: Nếu `sanitize` (`make_censor`) chạy trước, mọi từ `"spam"` đã biến thành `"****"`. Khi `check_clean` chạy sau lên `"****"`, nó không còn thấy `"spam"` nữa và kết luận nhầm là `"HỢP LỆ"`, làm hỏng toàn bộ nhật ký kiểm duyệt dù không có lỗi biên dịch nào!
3. **Nên chọn `partial_first(truncate, 20)` hoặc `truncate_curried(20)`**: Cả hai đều đóng gói trực tiếp `20usize` vào một closure `impl Fn(&str) -> String` kích thước `8` byte trên Stack, không tốn `Rc` hay `Box<dyn Fn>` trên Heap, và đồng thời tương thích tự nhiên với `for<'a>` của `&str` mà không cần ràng buộc `'static`.
</details>

---

### 7. Lối viết *Point-free* & Tứ đại Bộ kết hợp Nền tảng (`identity`, `constant`, `flip_args`, `tap`)

#### Lối viết không nêu tham số (*Point-free Style*) và Ranh giới Đọc hiểu

Trong lập trình hàm, thuật ngữ *"point"* ám chỉ **tham số dữ liệu** của một hàm. Lối viết **point-free** mô tả phép biến đổi bằng cách ghép trực tiếp tên hàm thay vì đặt tên cho biến trung gian rồi chuyển tiếp nó:

```rust
// Pointful (nêu tham số `s` dư thừa):
let lengths: Vec<usize> = names.iter().map(|s| s.len()).collect();
let trimmed: Vec<String> = names.iter().map(|s| trim_whitespace(s)).collect();

// Point-free (truyền thẳng hàm/phương thức):
let lengths: Vec<usize> = names.iter().map(String::len).collect();
let trimmed: Vec<String> = names.iter().map(|s| s.as_str()).map(trim_whitespace).collect();
```

Công cụ `clippy` của Rust chủ động khuyến khích lối viết này qua cảnh báo `clippy::redundant_closure` mỗi khi bạn viết `|x| f(x)` thay vì `f`. Lợi ích kép là mã gọn hơn và triệt tiêu khả năng truyền nhầm biến khi có nhiều tham số gần tên nhau. Tuy nhiên, nếu áp dụng quá đà tới mức biến một biểu thức số học đơn giản như `|x, y| (x + 1) * y` thành tổ hợp chồng chéo năm sáu hàm `flip_args`, `curry2`, `compose`, mã nguồn sẽ biến thành thứ cộng đồng hay giễu cợt là *pointless style*. Nguyên tắc thực chiến của Rust 2024 rất minh bạch: **dùng point-free ở các bước nối trực tiếp `.map(String::len)`, `.then_ref(collapse_whitespace)`, và giữ closure tường minh `|x| ...` ngay khi cần diễn đạt biểu thức có nhiều hơn một thao tác**.

#### Tứ đại Bộ kết hợp Nền tảng (*Combinators*)

Trong logic tổ hợp (*Combinatory Logic*), một **bộ kết hợp (combinator)** là hàm thuần túy không chứa bất kỳ biến tự do nào bên ngoài tham số của chính nó. Chương 14 trang bị bốn bộ kết hợp thực dụng nhất:

| Bộ kết hợp | Ký hiệu gốc & Chữ ký Rust | Ý nghĩa & Lưu ý kỹ thuật Rust 2024 | Ứng dụng thực tế |
|---|---|---|---|
| **`identity`** | **I**: `fn identity<T>(x: T) -> T` (hoặc `std::convert::identity`) | Phần tử đơn vị của phép ghép hàm (`f ∘ id = id ∘ f = f`). | `raw_opts.into_iter().flat_map(identity)` lọc sạch toàn bộ `None` khỏi `Vec<Option<T>>` (cùng bản chất với `.flatten()`). |
| **`constant`** | **K**: `fn constant<A: Clone, B>(value: A) -> impl Fn(B) -> A` | Nuốt tham số `B`, luôn trả về `value`. **Bắt buộc `A: Clone`** vì closure kiểu `Fn` có thể bị gọi nhiều lần (`E0507` nếu không `.clone()`). | Điền giá trị mặc định cố định vào đường ống, thay thế callback khi tắt tính năng (`make_validator` chế độ dry-run). |
| **`flip_args`** | **C**: `fn flip_args<A, B, C>(f: impl Fn(A, B) -> C) -> impl Fn(B, A) -> C` | Đảo vị trí hai tham số; tuân luật tự nghịch đảo `flip(flip(f)) == f`. | Điều chỉnh hàm `f(a, b)` có tham số cố định nằm ở vị trí thứ hai về vị trí thứ nhất để khớp với `partial_first` hoặc hàm `fold`. |
| **`tap`** | `fn tap<T, F: FnMut(&T)>(mut observer: F) -> impl FnMut(T) -> T` | Mượn bất biến `&T` cho `observer` xem lướt qua, rồi chuyển giao nguyên vẹn giá trị `T` ra đầu ra. | Gỡ lỗi, ghi nhận dữ liệu trung gian giữa hai công đoạn trong `compose_mut` mà không bẻ gãy dòng chảy kiểu dữ liệu. |

---

### 8. Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

Bảng dưới đây đối chiếu trực diện cơ chế ghép hàm, curry hóa và áp dụng từng phần giữa **Rust 2024** với **C/C++** và nhóm ngôn ngữ động/thu gom rác **Python / JavaScript / Go**:

| Khía cạnh thiết kế | `C / C++` | `Python / JavaScript / Go` | `Rust 2024` |
|---|---|---|---|
| **Tự động Curry & Ghép hàm** | Không tự curry. C dùng con trỏ hàm không bắt trạng thái; C++ dùng lambda + `std::bind` (lỗi thời) hoặc lambda bao bọc lồng nhau. | Python (`functools.partial`), JS (`a => b => ...`) tự do tạo closure; Go phải khai báo hàm lồng tường minh `func(B) C`. | Không tự curry; dùng **`impl Fn`** cho nhà máy một tầng (`0` Heap) hoặc `Rc` + `Box<dyn Fn>` khi cần `curry2` tổng quát. |
| **Chi phí bộ nhớ Closure** | Lambda không bắt gì là `1` byte (hoặc ép thành con trỏ hàm); **`std::function`** tràn bộ đệm SBO (`~16-32B`) sẽ cấp phát Heap ngầm + gọi gián tiếp. | Mọi closure / `partial` đều là **đối tượng Heap** giữ con trỏ tham chiếu tới khung môi trường (`frame`/`heap object`) và chịu chi phí GC. | Closure tĩnh **`impl Fn` là struct vô danh trên Stack**: `ZST` (`0B`) nếu không bắt biến, giữ trực tiếp giá trị nếu có, **không cấp phát Heap**. |
| **Quản lý Vòng đời & Trạng thái** | C++ `[&]` mặc định bắt tham chiếu thô — rất dễ thành con trỏ lơ lửng (**UAF**) khi trả lambda ra khỏi hàm; `[=]` sao chép thô có thể rò rỉ `this`. | GC giữ mọi biến bị bắt sống trên Heap vô thời hạn; dễ xảy ra rò rỉ bộ nhớ hoặc sửa ngầm biến chung không lường trước. | Phân tách rạch ròi **`Fn` / `FnMut` / `FnOnce`**; thiếu `move` bị chặn ngay bởi **`E0373`**; hỗ trợ đa vòng đời qua **HRTB `for<'a>`**. |
| **Tối ưu Đường ống & *Inlining*** | Lambda cụ thể có thể *inline*, nhưng đi qua ranh giới `std::function` bị mất thông tin kiểu tĩnh nên khó nội tuyến xuyên tầng. | JS/Python chạy qua thông dịch/JIT với đa hình động; Go ít khi nội tuyến chuỗi closure nhiều tầng qua interface/func value. | Đơn hình hóa toàn chuỗi **`compose` / `map().map()`** ở tầng MIR giúp LLVM **nội tuyến 100%** và gộp thành một vòng lặp duy nhất. |
| **Tiêm phụ thuộc & Kiểm thử** | C++ hay dùng lớp ảo kế thừa (`virtual interface`) + con trỏ `std::shared_ptr`; nặng nề mã khai báo phụ thuộc. | Python/JS thường dùng *monkey-patching* hoặc *mocking library*; Go dùng `interface` nhỏ tiêm qua tham số struct/func. | Tiêm phụ thuộc trực tiếp bằng **Áp dụng từng phần** (`impl Fn` / `impl FnMut`) với chi phí bằng 0, kiểm thử tất định không cần mock framework. |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Dùng `Box<dyn Fn>` hoặc `curry2` cho mọi hàm cấu hình đơn giản**:
   - ❌ **Đối mẫu**: Bọc mọi hàm trả về closure như `truncate_curried` hay `make_max_length_check` bằng `Box<dyn Fn(...)>` một cách máy móc dù kiểu trả về hoàn toàn đồng nhất lúc biên dịch — gây ra cấp phát Heap không cần thiết và chặn *inline* qua `vtable`.
   - ✅ **Chuẩn mực**: Luôn trả về **`-> impl Fn(...)`** (hoặc `impl FnMut(...)`) cho các nhà máy và hàm áp dụng từng phần (`truncate_curried`, `partial_first`, `make_ban_filter`). Chỉ nâng lên `Vec<Box<dyn Fn>>` ở nơi thực sự cần tập hợp nhiều công đoạn dị chủng cấu hình lúc chạy như `compose_chain`.
2. **Quên từ khóa `move` hoặc ép `.clone()` bừa bãi trong nhà máy sinh closure**:
   - ❌ **Đối mẫu**: Viết `|x| x + factor` khi trả về closure (gặp `E0373`), hoặc `.clone()` lại toàn bộ `Vec<String>` từ cấm trên *mỗi lần* kiểm duyệt một bình luận mới bên trong thân closure.
   - ✅ **Chuẩn mực**: Đặt **`move`** trước danh sách tham số closure trả về để chuyển quyền sở hữu dứt khoát; đồng thời **tiền xử lý và thu gọn cấu trúc dữ liệu một lần** ngay ở phần thân nhà máy bên ngoài closure (như `make_censor` chuyển `Vec<String>` thành `Vec<Vec<char>>` chữ thường một lần duy nhất).
3. **Ghép các công đoạn nhận `&str` qua `compose<A, B, C>` thông thường rồi vấp `E0597`**:
   - ❌ **Đối mẫu**: Dùng một hàm `compose<A, B, C>` chung chung cho các hàm xử lý lát cắt mượn (`&str`), chạy tốt với chuỗi hằng `&'static str` lúc viết ví dụ rồi sập lỗi `E0597` ngay khi áp dụng vào dữ liệu `String` cục bộ trong vòng lặp.
   - ✅ **Chuẩn mực**: Tách rõ phiên bản hỗ trợ **HRTB `for<'a>`** như `compose_ref` và `RefPipelineExt::then_ref` cho mọi đường ống khởi đầu từ tham chiếu mượn `&T`, bảo đảm đường ống tái sử dụng vô hạn qua mọi vòng đời cục bộ khác nhau.
4. **Che giấu phụ thuộc trong hàm và đặt sai thứ tự `sanitize` trước `check_clean`**:
   - ❌ **Đối mẫu**: Để hàm xử lý tự đọc `std::env::var`, đọc đồng hồ hoặc tự mở tệp log bên trong, đồng thời chạy bước biến đổi/che từ cấm trước khi phân loại trạng thái, làm sai lệch báo cáo kiểm duyệt và khiến bài test không thể chạy song song ổn định.
   - ✅ **Chuẩn mực**: Tiêm mọi phụ thuộc (`check_clean`, `sanitize`, `log: L`) qua tham số của nhà máy áp dụng từng phần (`make_validator`, `make_strict_moderator`), thực thi nghiêm ngặt bất biến **kiểm tra trên dữ liệu đã chuẩn hóa nhưng TRƯỚC khi che** (`check_clean` -> `censor`), và giới hạn vòng đời biến `impl FnMut` bằng `{ ... }` hoặc `drop(...)` trước khi đọc lại sổ nhật ký.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Trước khi khảo sát toàn bộ crate `ch14`, hãy tự chạy tuần tự 5 thí nghiệm độc lập dưới đây. Mỗi thí nghiệm cô lập một cơ chế cốt lõi của chương để bạn tự tay quan sát kết quả biên dịch và chạy thực tế.

### Thí nghiệm 1: Tự xây `compose`, `compose3` & Kiểm chứng 3 Tính chất Phạm trù

```rust
pub fn compose<A, B, C>(f: impl Fn(A) -> B, g: impl Fn(B) -> C) -> impl Fn(A) -> C {
    move |x| g(f(x))
}

pub fn compose3<A, B, C, D>(
    f: impl Fn(A) -> B,
    g: impl Fn(B) -> C,
    h: impl Fn(C) -> D,
) -> impl Fn(A) -> D {
    move |x| h(g(f(x)))
}

fn trim_ws(s: &str) -> String { s.trim().to_string() }
fn collapse_ws(s: String) -> String { s.split_whitespace().collect::<Vec<_>>().join(" ") }
fn cap_first(s: String) -> String {
    let mut cs = s.chars();
    match cs.next() {
        None => String::new(),
        Some(c) => c.to_uppercase().collect::<String>() + cs.as_str(),
    }
}

fn main() {
    let raw = "   rust    rất   gọn  ";

    // 1. Luật kết hợp: (h ∘ g) ∘ f == h ∘ (g ∘ f) == compose3(f, g, h)
    let left_assoc = compose(compose(trim_ws, collapse_ws), cap_first);
    let right_assoc = compose(trim_ws, compose(collapse_ws, cap_first));
    let flat = compose3(trim_ws, collapse_ws, cap_first);
    assert_eq!(left_assoc(raw), right_assoc(raw));
    assert_eq!(left_assoc(raw), flat(raw));

    // 2. Luật đơn vị với `std::convert::identity`
    let with_id = compose(std::convert::identity::<&str>, &flat);
    assert_eq!(with_id(raw), "Rust rất gọn");

    // 3. Không giao hoán: g ∘ f != f ∘ g
    let add_one = |x: i32| x + 1;
    let mul_two = |x: i32| x * 2;
    assert_ne!(compose(add_one, mul_two)(5), compose(mul_two, add_one)(5));
    println!("Thí nghiệm 1 OK: {:?}", flat(raw));
}
```

### Thí nghiệm 2: Đo Kích thước Stack của `ZST`, `impl Fn`, Con trỏ Hàm & `Box<dyn Fn>`

```rust
use std::mem::{size_of, size_of_val};

fn compose<A, B, C>(f: impl Fn(A) -> B, g: impl Fn(B) -> C) -> impl Fn(A) -> C {
    move |x| g(f(x))
}

fn step_trim(s: &str) -> String { s.trim().to_string() }
fn step_upper(s: String) -> String { s.to_uppercase() }

fn make_cutter(limit: usize) -> impl Fn(&str) -> String {
    move |s| s.chars().take(limit).collect()
}

fn compose_chain(stages: Vec<Box<dyn Fn(String) -> String>>) -> impl Fn(String) -> String {
    move |init| stages.iter().fold(init, |acc, f| f(acc))
}

fn main() {
    let w = size_of::<usize>();
    let static_pipe = compose(step_trim, step_upper);
    let fn_ptr: fn(&str) -> String = step_trim;
    let curried = make_cutter(5);

    assert_eq!(size_of_val(&step_trim), 0);          // fn item = ZST 0 byte!
    assert_eq!(size_of_val(&static_pipe), 0);        // compose tĩnh hai ZST = 0 byte!
    assert_eq!(size_of_val(&fn_ptr), w);             // con trỏ hàm = 1 word (8B trên 64-bit)
    assert_eq!(size_of_val(&curried), w);            // closure bắt `usize` = 1 word
    assert_eq!(size_of::<Box<dyn Fn(String) -> String>>(), 2 * w); // Fat Pointer = 2 words

    let dyn_pipe = compose_chain(vec![Box::new(step_upper), Box::new(|s| format!("[{s}]"))]);
    assert_eq!(dyn_pipe("rust".to_string()), "[RUST]");
    println!("Thí nghiệm 2 OK: ZST=0B, word={w}B, Box<dyn Fn>={}B", 2 * w);
}
```

### Thí nghiệm 3: Khắc phục Bẫy Vòng đời `&str` bằng HRTB (`compose_ref`, `.then_ref`) & `compose_result`

```rust
pub fn compose_ref<T: ?Sized, B, C>(
    f: impl for<'a> Fn(&'a T) -> B,
    g: impl Fn(B) -> C,
) -> impl for<'a> Fn(&'a T) -> C {
    move |x| g(f(x))
}

pub trait RefPipelineExt<T: ?Sized, B>: for<'a> Fn(&'a T) -> B + Sized {
    fn then_ref<C, G>(self, next: G) -> impl for<'a> Fn(&'a T) -> C
    where
        G: Fn(B) -> C,
    {
        move |x| next(self(x))
    }
}
impl<F, T: ?Sized, B> RefPipelineExt<T, B> for F where F: for<'a> Fn(&'a T) -> B {}

pub fn compose_result<A, B, C, E>(
    f: impl Fn(A) -> Result<B, E>,
    g: impl Fn(B) -> Result<C, E>,
) -> impl Fn(A) -> Result<C, E> {
    move |x| f(x).and_then(&g)
}

fn trim_ws(s: &str) -> String { s.trim().to_string() }
fn to_lower(s: String) -> String { s.to_lowercase() }

fn main() {
    // 1. Dùng một pipeline duy nhất cho các `&String` có vòng đời cục bộ tách rời:
    let pipe = trim_ws.then_ref(to_lower);
    let r1 = {
        let local1 = String::from("  XIN CHÀO ");
        pipe(&local1)
    };
    let r2 = {
        let local2 = String::from("  RUST 2024 ");
        pipe(&local2)
    };
    assert_eq!(r1, "xin chào");
    assert_eq!(r2, "rust 2024");

    // 2. Ghép công đoạn có thể thất bại với `compose_result`:
    let parse_ok = compose_result(
        |raw: &str| raw.trim().parse::<i32>().map_err(|_| "lỗi số"),
        |n: i32| if n > 0 { Ok(n * 10) } else { Err("phải dương") },
    );
    assert_eq!(parse_ok(" 7 "), Ok(70));
    assert_eq!(parse_ok("-3"), Err("phải dương"));
    println!("Thí nghiệm 3 OK: {r1} | {r2}");
}
```

### Thí nghiệm 4: Curry hóa (`curry2`), Giải Curry (`uncurry2`), Áp dụng từng phần & Tứ đại Bộ kết hợp

```rust
use std::rc::Rc;

fn curry2<A: Clone + 'static, B: 'static, C: 'static>(
    f: impl Fn(A, B) -> C + 'static,
) -> impl Fn(A) -> Box<dyn Fn(B) -> C> {
    let shared = Rc::new(f);
    move |a| {
        let f_ref = Rc::clone(&shared);
        Box::new(move |b| f_ref(a.clone(), b))
    }
}

fn uncurry2<A, B, C, G: Fn(B) -> C>(f: impl Fn(A) -> G) -> impl Fn(A, B) -> C {
    move |a, b| f(a)(b)
}

fn partial_first<A: Clone, B, C>(f: impl Fn(A, B) -> C, first: A) -> impl Fn(B) -> C {
    move |b| f(first.clone(), b)
}

fn flip_args<A, B, C>(f: impl Fn(A, B) -> C) -> impl Fn(B, A) -> C {
    move |b, a| f(a, b)
}

fn constant<A: Clone, B>(val: A) -> impl Fn(B) -> A {
    move |_| val.clone()
}

fn tap<T, F: FnMut(&T)>(mut obs: F) -> impl FnMut(T) -> T {
    move |v| { obs(&v); v }
}

fn main() {
    let format_tag = |tag: String, id: u32| format!("[{tag}] #{id}");
    let curried = curry2(format_tag);
    let warn = curried("WARN".to_string());
    let info = curried("INFO".to_string());
    assert_eq!(warn(12), "[WARN] #12");
    assert_eq!(info(99), "[INFO] #99");
    assert_eq!(uncurry2(&curried)("ERR".to_string(), 5), "[ERR] #5");

    // Kết hợp `flip_args` + `partial_first` để cố định tham số thứ hai (phép chia `x / 2`):
    let divide = |a: f64, b: f64| a / b;
    let half = partial_first(flip_args(divide), 2.0);
    assert_eq!(half(10.0), 5.0);

    let always_ok = constant::<&str, i32>("OK");
    assert_eq!(always_ok(404), "OK");

    let mut seen = Vec::new();
    let mut watcher = tap(|x: &i32| seen.push(*x));
    let v = watcher(42);
    drop(watcher); // Giải phóng mượn `&mut seen` từ kiểu mờ đục `impl FnMut`
    assert_eq!((v, seen), (42, vec![42]));
    println!("Thí nghiệm 4 OK!");
}
```

### Thí nghiệm 5: Tiêm phụ thuộc Thuần hàm qua Áp dụng từng phần & Bất biến Thứ tự

```rust
#[derive(Debug, PartialEq)]
struct LogEntry { id: u32, verdict: &'static str }

fn make_ban_filter(words: Vec<String>) -> impl Fn(&str) -> bool {
    move |s| {
        let low = s.to_lowercase();
        !words.iter().any(|w| low.contains(w.as_str()))
    }
}

fn make_validator<L: FnMut(LogEntry)>(
    is_clean: impl Fn(&str) -> bool,
    censor: impl Fn(String) -> String,
    mut log: L,
) -> impl FnMut(u32, &str) -> String {
    move |id, raw| {
        let trimmed = raw.trim().to_string();
        // Bất biến: KIỂM TRA TRƯỚC KHI CHE!
        let verdict = if is_clean(&trimmed) { "HỢP LỆ" } else { "ĐÃ CHE" };
        let cleaned = censor(trimmed);
        log(LogEntry { id, verdict });
        cleaned
    }
}

fn main() {
    let filter = make_ban_filter(vec!["spam".to_string()]);
    let censor = |s: String| s.replace("SPAM", "****").replace("spam", "****");
    let mut audit = Vec::new();
    {
        let mut validator = make_validator(filter, censor, |e| audit.push(e));
        assert_eq!(validator(1, "  Tin hay  "), "Tin hay");
        assert_eq!(validator(2, "  Quảng cáo SPAM "), "Quảng cáo ****");
    } // Kết thúc block: `validator` bị drop -> trả lại quyền truy cập `audit`
    assert_eq!(audit, vec![
        LogEntry { id: 1, verdict: "HỢP LỆ" },
        LogEntry { id: 2, verdict: "ĐÃ CHE" },
    ]);
    println!("Thí nghiệm 5 OK: {} bản ghi nhật ký", audit.len());
}
```

> **Mã nguồn chuẩn thực hành đầy đủ (`code/ch14/src/main.rs`)**: Cài đặt hoàn chỉnh Hệ thống Chuẩn hóa & Kiểm duyệt Bình luận không dùng `unsafe` (`#![forbid(unsafe_code)]`), `0` `#[allow(dead_code)]`, hoàn toàn bằng thư viện chuẩn Rust 2024 với **22 unit tests** tất định ngoại tuyến. Chạy `cd code && cargo run -p ch14` và `cd code && cargo test -p ch14` để kiểm chứng toàn bộ.

### Giải phẫu Kiến trúc Crate `ch14` & Bất biến Cần Kiểm chứng

Crate `code/ch14/src/main.rs` hợp nhất toàn bộ lý thuyết Chương 14 thành một động cơ chuẩn hóa và kiểm duyệt bình luận thuần thư viện chuẩn, chia làm năm phần rõ ràng:

1. **Phần 1 — Bộ công cụ Ghép hàm & Bộ kết hợp Nền tảng**:
   - Cung cấp đầy đủ bộ hàm ghép tĩnh `compose`, `compose3`, `compose4`, ghép hỗ trợ đa vòng đời `compose_ref` và `compose3_ref` (dùng HRTB `for<'a>`), ghép có trạng thái `compose_mut`, ghép một lần `compose_once`, ghép lan truyền lỗi ngắn mạch `compose_result` và ghép chuỗi động lúc chạy `compose_chain` (`Vec<Box<dyn Fn>>`).
   - Định nghĩa hai Extension Trait `PipelineExt` (`.then(...)`) và `RefPipelineExt` (`.then_ref(...)`) cùng bốn bộ kết hợp nền tảng `identity`, `constant`, `flip_args`, `tap` (`test_01`..`test_12`).
2. **Phần 2 — Curry hóa, Giải Curry & Áp dụng từng phần**:
   - Đóng gói cặp `partial_first` / `partial_second` không cấp phát Heap trên Stack, cùng `curry2` (dùng `Rc` + `Box<dyn Fn>` vượt rào cản `E0562`) và `uncurry2` chứng minh đẳng cấu khép kín (`test_13`, `test_14`).
3. **Phần 3 — Các đoạn ống thuần túy chuẩn hóa bình luận**:
   - Tách nhỏ từng thao tác thành các hàm một trách nhiệm: `trim_whitespace`, `strip_control_chars` (lọc bỏ ký tự điều khiển nguy hiểm như `\0`, `\x07` và quy chuẩn `\t`, `\r`, `\n`), `collapse_whitespace`, `capitalize_first` (an toàn tiếng Việt đa byte) và cặp `truncate` / `truncate_curried` cắt chuỗi theo số `char` Unicode (`test_15`).
4. **Phần 4 — Nhà máy sinh bộ lọc, bộ che & kiểm chứng thất bại được**:
   - Mô hình hóa lỗi miền qua `ModerationError` (`EmptyComment`, `ExceedsMaxLength`), gắn với `require_non_empty` và nhà máy `make_max_length_check(max_chars)`.
   - `make_ban_filter` và `make_censor` cùng tiền xử lý danh sách từ cấm qua `lower_char` một lần lúc tạo nhà máy, bảo đảm ánh xạ chỉ số ký tự 1-1 tuyệt đối khi che chồng lấn trên tiếng Việt có dấu (`test_16`, `test_17`).
5. **Phần 5 — Tiêm phụ thuộc, Động cơ kiểm duyệt nghiêm ngặt & Đo bố cục bộ nhớ**:
   - `make_validator` và `make_strict_moderator` tiêm mọi công đoạn kiểm tra, che và ghi nhật ký `LogRecord` qua áp dụng từng phần, khóa cứng bất biến *kiểm tra trước khi che* và *ngắn mạch không ghi nhật ký khi bình luận rỗng hoặc quá dài* (`test_18`..`test_21`).
   - `inspect_closure_layouts` đo trực tiếp kích thước trên Stack của `fn` item (`0`B), `compose3` tĩnh (`0`B), con trỏ hàm (`1 * word`), closure bắt `usize` (`1 * word`) và `Box<dyn Fn>` (`2 * word`) (`test_22`).

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục nhanh |
|---|---|---|---|
| **E0373** | `closure may outlive the current function, but it borrows '...'` | Trả về một closure từ hàm nhà máy hoặc `compose`, nhưng closure lại chỉ *mượn* biến cục bộ trên Stack của hàm đó. | Thêm từ khóa **`move`** ngay trước dấu `\|...\|` để chuyển quyền sở hữu biến vào struct closure trả về. |
| **E0631** | `type mismatch in function arguments` (`expected fn(usize) -> _, found fn(String) -> _`) | "Cỡ ren không khớp" khi ghép hai hàm: kiểu đầu ra của `f` không trùng với kiểu đầu vào của `g`. | Kiểm tra lại chữ ký hai hàm; chèn bộ chuyển đổi phù hợp (`\|n\| n.to_string()`, `.as_str()`, `From::from`) hoặc đổi thứ tự ghép. |
| **E0525** | `expected a closure that implements the 'Fn' trait, but this closure only implements 'FnMut'` | Truyền một closure có sửa trạng thái bên ngoài (ghi log, tăng biến đếm) vào hàm đòi `Fn` như `compose`. | Đổi sang dùng `compose_mut` hoặc nới ràng buộc tham số thành `impl FnMut(...)` kèm đánh dấu biến giữ closure là `mut`. |
| **E0507** | `cannot move out of 'val', a captured variable in an 'Fn' closure` | Closure trả về mang giao ước `Fn` (có thể gọi nhiều lần), nhưng thân closure lại chuyển đứt quyền sở hữu biến bị bắt giữ ra ngoài. | Thêm ràng buộc `Clone` và dùng `.clone()` bên trong closure (như `constant` hoặc `partial_first`), hoặc chỉ mượn `&`. |
| **E0562** | `` `impl Trait` is not allowed in the return type of `Fn` trait bounds `` | Cố viết `impl Trait` lồng bên trong một kiểu hàm trả về khác (như `impl Fn(A) -> impl Fn(B) -> C`), hoặc gắn `impl Fn` vào trường `struct`. | Dùng `Box<dyn Fn(...)>` kết hợp `Rc` (như `curry2`), tách nhà máy cụ thể một tầng `impl Fn`, hoặc dùng tham số generic `<F: Fn(...)>` trên `struct`. |
| **E0597** | `'s1' does not live long enough ... borrow might be used here, when 'p' is dropped` | Hàm `compose<A, B, C>` ghim kiểu `A` thành một tham chiếu `&'specific str` duy nhất, không khớp với biến `String` cục bộ sống ngắn hơn `p`. | Chuyển sang hàm có ràng buộc bậc cao **HRTB `for<'a>`** như `compose_ref` hoặc `.then_ref(...)`. |
| **E0502** | `cannot borrow 'log_book' as immutable because it is also borrowed as mutable` | Closure kiểu trả về mờ đục `impl FnMut` vẫn còn giữ `&mut log_book` tới cuối tầm vực trong khi bạn đọc lại `log_book`. | Thu hẹp vòng đời của biến closure vào trong một khối `{ ... }` hoặc gọi tường minh `drop(validator);` trước khi đọc nhật ký. |
| **E0282** | `type annotations needed` | Gọi hàm generic như `identity` hoặc `constant` mà trình biên dịch chưa đủ ngữ cảnh suy luận hết mọi tham số kiểu. | Chỉ định tường minh bằng cú pháp turbofish: `identity::<&str>`, `constant::<i32, &str>(0)`. |

### Chẩn đoán Thực tế từ `rustc --edition 2024`

Đoạn mã dưới đây tổng hợp các lỗi kinh điển khi tự xây bộ công cụ ghép hàm và curry hóa:

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (minh họa E0562, E0373, E0631, E0525):
fn bad_compose<A, B, C>(f: impl Fn(A) -> B, g: impl Fn(B) -> C) -> impl Fn(A) -> C {
    |x| g(f(x)) // Quên `move` -> E0373!
}

fn bad_curry<A: Clone + 'static, B: 'static, C: 'static>(
    f: impl Fn(A, B) -> C + 'static,
) -> impl Fn(A) -> impl Fn(B) -> C { // `impl Trait` lồng nhau -> E0562!
    move |a| move |b| f(a.clone(), b)
}

fn step1(s: &str) -> usize { s.len() }
fn step2(s: String) -> String { s.to_uppercase() }

fn compose_ok<A, B, C>(f: impl Fn(A) -> B, g: impl Fn(B) -> C) -> impl Fn(A) -> C {
    move |x| g(f(x))
}

fn test_errors() {
    let _bad_pipe = compose_ok(step1, step2); // Lệch ren `usize` vs `String` -> E0631!

    let mut count = 0usize;
    let inc = |x: i32| { count += 1; x + 1 };
    let _bad_mut = compose_ok(inc, |y| y * 2); // Truyền FnMut vào Fn -> E0525!
}
```

Đầu ra chẩn đoán trích trực tiếp từ `rustc --edition 2024`:

```text
error[E0562]: `impl Trait` is not allowed in the return type of `Fn` trait bounds
 --> src/main.rs:8:20
  |
8 | ) -> impl Fn(A) -> impl Fn(B) -> C {
  |                    ^^^^^^^^^^^^^^^
  |
  = note: `impl Trait` is only allowed in arguments and return types of functions and methods

error[E0373]: closure may outlive the current function, but it borrows `g`, which is owned by the current function
 --> src/main.rs:3:5
  |
3 |     |x| g(f(x))
  |     ^^^ - `g` is borrowed here
  |     |
  |     may outlive borrowed value `g`
help: to force the closure to take ownership of `g` (and any other referenced variables), use the `move` keyword
  |
3 |     move |x| g(f(x))
  |     ++++

error[E0631]: type mismatch in function arguments
  --> src/main.rs:20:39
   |
20 |     let _bad_pipe = compose_ok(step1, step2);
   |                     ----------        ^^^^^ expected due to this
   |
   = note: expected function signature `fn(usize) -> _`
              found function signature `fn(String) -> _`

error[E0525]: expected a closure that implements the `Fn` trait, but this closure only implements `FnMut`
  --> src/main.rs:23:15
   |
23 |     let inc = |x: i32| { count += 1; x + 1 };
   |               ^^^^^^^^   ----- closure is `FnMut` because it mutates the variable `count` here
24 |     let _bad_mut = compose_ok(inc, |y| y * 2);
   |                    ---------- --- the requirement to implement `Fn` derives from here
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ
1. **Phép ghép hàm là trụ cột thứ hai của FP**: hai hàm khớp kiểu `A -> B` và `B -> C` luôn ghép được thành `A -> C`, tuân hai tiên đề phạm trù (kết hợp và đơn vị) nhưng **không giao hoán** (`g ∘ f ≠ f ∘ g`).
2. **Chi phí bằng 0 nhờ đơn hình hóa trên Stack**: ghép các hàm mục `fn` tĩnh bằng `compose` tạo struct vô danh **`0` byte (`ZST`)**; nhà máy `impl Fn` bắt cấu hình giữ dữ liệu gọn trên Stack, còn `Box<dyn Fn>` chỉ dùng khi cần đường ống cấu hình động lúc chạy.
3. **HRTB `for<'a>` và trait closure**: `compose` thông thường ghim cứng vòng đời `&str` (`E0597`) còn `compose_ref` dùng `for<'a>` để nhận mọi mượn ngắn hạn; tách `compose` (`Fn`), `compose_mut` (`FnMut`), `compose_once` (`FnOnce`) và `compose_result` (`Result`) đúng theo bản chất tác vụ.
4. **Curry hóa vs Áp dụng từng phần**: Rust không tự curry hóa như Haskell và không cho lồng `impl Fn` (`E0562`); nên ưu tiên nhà máy viết tay một tầng (`truncate_curried`) hoặc `partial_first`/`partial_second` không cấp phát Heap thay cho `curry2` (`Rc` + `Box<dyn Fn>`).
5. **Tiêm phụ thuộc & Bộ kết hợp**: truyền phụ thuộc (`check_clean`, `sanitize`, `log`) qua áp dụng từng phần để khóa cấu hình từ tầng vỏ, tiền xử lý bất biến một lần, bảo toàn thứ tự kiểm tra trước khi che, và dùng `identity`, `constant`, `flip_args`, `tap` khi giúp mã sáng sủa hơn.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Chuỗi chuẩn hóa 4 bước `compose4_steps` & Nhà máy kiểm tra khoảng `make_range_check`)**:
   Viết một hàm ghép 4 bước `compose4_steps` xử lý mã sản phẩm: cắt khoảng trắng hai đầu → viết hoa toàn bộ → thêm tiền tố `"SP-"` → cắt còn tối đa `12` ký tự Unicode (bảo đảm không cắt lỗi giữa ký tự UTF-8). Tiếp theo, viết nhà máy `make_range_check(min: i64, max: i64) -> impl Fn(i64) -> Result<i64, String>` trả về hàm kiểm chứng giá trị có nằm trong `[min, max]` hay không; dùng nó tạo hai bộ kiểm tra `check_age` (`0..=120`) và `check_score` (`0..=10`), đồng thời ghép một bộ kiểm tra chuỗi số tuổi với `compose_result`.
2. **Bài tập 2 (Trung bình — Đường ống HRTB `RefPipelineExt`, `tap` quan sát & `flip_args` + `partial_first`)**:
   Dùng `RefPipelineExt::then_ref` hoặc `compose_ref` (định nghĩa lại độc lập trong bài hoặc viết đầy đủ chạy standalone) để xây dựng bộ chuẩn hóa tiêu đề nhận `&str` từ các `String` có vòng đời cục bộ tách rời nhau: lấy dòng đầu tiên (`lines().next().unwrap_or("")`) → hạ chữ thường → cắt bớt còn tối đa `20` ký tự. Sau đó bọc thêm `tap` trong `compose_mut` để ghi lại độ dài các chuỗi đã chuẩn hóa vào một `Vec<usize>` (nhớ giải phóng biến closure trước khi kiểm tra `Vec`), và dùng `flip_args` + `partial_first` biến hàm `format_log(level: &str, msg: String) -> String` thành một hàm chuyên dụng gắn sẵn mức `"WARN"` (khi đối số `level` ban đầu đặt ở tham số thứ hai).
3. **Bài tập 3 (Nâng cao — Hợp nhất API `ch14`: Bộ điều phối lô `moderate_batch_with_transform`)**:
   Tích hợp trực tiếp với `code/ch14/src/main.rs` (`compose_result`, `make_strict_moderator`, `truncate_curried`, `ModerationError`, `ModerationOutcome`, `LogRecord`):
   Viết hàm `moderate_batch_with_transform` nhận vào: danh sách bình luận `items: &[(u32, &str)]`, giới hạn ký tự `max_chars: usize`, danh sách từ cấm `banned_words: Vec<String>`, một hàm hậu xử lý được tiêm vào `post_transform: impl Fn(&str) -> String` (ví dụ ghép `truncate_curried(18)`), và bộ ghi nhật ký `mut log: L` với `L: FnMut(LogRecord)`. Hàm sử dụng `make_strict_moderator` để chuẩn hóa, kiểm chứng ngắn mạch, kiểm tra từ cấm trước khi che và ghi log; với mọi kết quả `Ok(mut outcome)`, áp dụng `post_transform(&outcome.cleaned_text)` để cập nhật `cleaned_text`; cuối cùng trả về cặp `(Vec<ModerationOutcome>, Vec<(u32, ModerationError)>)` phân tách rõ bình luận đạt chuẩn và bình luận bị từ chối.

---

### Gợi ý & Lời giải

<details>
<summary><b>Bài tập 1 — Gợi ý</b></summary>

Với `compose4_steps`, trả về `move |x| k(h(g(f(x))))`. Bước cắt chuỗi tối đa 12 ký tự nên dùng `s.chars().take(12).collect::<String>()` thay vì cắt theo byte `&s[..12]`. Trong `make_range_check`, `min` và `max` là kiểu `i64: Copy` nên chỉ cần `move |value|` và kiểm tra `(min..=max).contains(&value)`.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
fn compose4_steps<A, B, C, D, E>(
    f: impl Fn(A) -> B,
    g: impl Fn(B) -> C,
    h: impl Fn(C) -> D,
    k: impl Fn(D) -> E,
) -> impl Fn(A) -> E {
    move |x| k(h(g(f(x))))
}

fn compose_fallible<A, B, C, E>(
    f: impl Fn(A) -> Result<B, E>,
    g: impl Fn(B) -> Result<C, E>,
) -> impl Fn(A) -> Result<C, E> {
    move |x| f(x).and_then(&g)
}

fn make_range_check(min: i64, max: i64) -> impl Fn(i64) -> Result<i64, String> {
    move |value: i64| {
        if (min..=max).contains(&value) {
            Ok(value)
        } else {
            Err(format!("Giá trị {value} nằm ngoài khoảng cho phép [{min}, {max}]"))
        }
    }
}

fn main() {
    let product_pipe = compose4_steps(
        |s: &str| s.trim().to_string(),
        |s: String| s.to_uppercase(),
        |s: String| format!("SP-{s}"),
        |s: String| s.chars().take(12).collect::<String>(),
    );
    assert_eq!(product_pipe("  ban phim co  "), "SP-BAN PHIM ");
    assert_eq!(product_pipe("  bàn phím cơ  "), "SP-BÀN PHÍM ");

    let check_age = make_range_check(0, 120);
    let check_score = make_range_check(0, 10);
    assert_eq!(check_age(35), Ok(35));
    assert!(check_age(500).is_err());
    assert_eq!(check_score(9), Ok(9));
    assert!(check_score(11).is_err());

    let parse_age = compose_fallible(
        |s: &str| s.trim().parse::<i64>().map_err(|_| "Không phải số nguyên".to_string()),
        check_age,
    );
    assert_eq!(parse_age(" 28 "), Ok(28));
    assert!(parse_age("150").is_err());
    assert!(parse_age("abc").is_err());
}
```
</details>

<details>
<summary><b>Bài tập 2 — Gợi ý</b></summary>

Khai báo hàm ghép HRTB `compose_title_ref` nhận `f: impl for<'a> Fn(&'a str) -> B` để giữ được tính đa hình vòng đời cho hai `String` nằm trong hai block riêng biệt. Đừng quên đặt vòng đời sử dụng biến `compose_mut` (chứa `tap`) bên trong một khối `{ ... }` hoặc gọi `drop(...)` trước khi khẳng định kết quả trên `Vec<usize>`.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
fn compose_title_ref<B, C>(
    f: impl for<'a> Fn(&'a str) -> B,
    g: impl Fn(B) -> C,
) -> impl for<'a> Fn(&'a str) -> C {
    move |x| g(f(x))
}

fn compose_mut_local<A, B, C>(
    mut f: impl FnMut(A) -> B,
    mut g: impl FnMut(B) -> C,
) -> impl FnMut(A) -> C {
    move |x| g(f(x))
}

fn tap_local<T, F: FnMut(&T)>(mut obs: F) -> impl FnMut(T) -> T {
    move |v| {
        obs(&v);
        v
    }
}

fn flip_local<A, B, C>(f: impl Fn(A, B) -> C) -> impl Fn(B, A) -> C {
    move |b, a| f(a, b)
}

fn partial_first_local<A: Clone, B, C>(f: impl Fn(A, B) -> C, a: A) -> impl Fn(B) -> C {
    move |b| f(a.clone(), b)
}

fn main() {
    let normalize_title = compose_title_ref(
        |s: &str| s.lines().next().unwrap_or("").trim().to_lowercase(),
        |s: String| s.chars().take(20).collect::<String>(),
    );

    let title_a = {
        let buf = String::from("  Tối Ưu Đường Ống Rust  \nDòng phụ");
        normalize_title(&buf)
    };
    let title_b = {
        let buf = String::from("  GHÉP HÀM VÀ CURRY HÓA TRONG THỰC TẾ  ");
        normalize_title(&buf)
    };
    assert_eq!(title_a, "tối ưu đường ống rus");
    assert_eq!(title_b, "ghép hàm và curry hó");

    let mut lengths = Vec::new();
    {
        let mut logged_pipe = compose_mut_local(
            |s: String| s.trim().to_string(),
            tap_local(|s: &String| lengths.push(s.chars().count())),
        );
        assert_eq!(logged_pipe("  Rust  ".to_string()), "Rust");
        assert_eq!(logged_pipe(" FP ".to_string()), "FP");
    }
    assert_eq!(lengths, vec![4, 2]);

    // Tham số `level` cố ý nằm ở vị trí thứ 2 để luyện `flip` + `partial_first`
    let format_msg_level = |msg: String, level: &str| format!("[{level}] {msg}");
    let warn_formatter = partial_first_local(flip_local(format_msg_level), "WARN");
    assert_eq!(warn_formatter("Quá tải hàng đợi".to_string()), "[WARN] Quá tải hàng đợi");
}
```
</details>

<details>
<summary><b>Bài tập 3 — Gợi ý</b></summary>

Gọi thẳng `make_strict_moderator(max_chars, banned_words, log)` từ crate `ch14`. Duyệt qua từng `(id, raw)` trong `items`: nếu nhận `Ok(mut outcome)`, cập nhật `outcome.cleaned_text = post_transform(&outcome.cleaned_text);` rồi đẩy vào `accepted`; nếu nhận `Err(err)`, đẩy `(id, err)` vào `rejected`. Cuối cùng gọi `drop(moderator);` để bảo đảm quyền sở hữu bộ ghi nhật ký `log` được trả sạch sẽ trước khi thoát hàm.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
pub fn moderate_batch_with_transform<L>(
    items: &[(u32, &str)],
    max_chars: usize,
    banned_words: Vec<String>,
    post_transform: impl Fn(&str) -> String,
    log: L,
) -> (Vec<ModerationOutcome>, Vec<(u32, ModerationError)>)
where
    L: FnMut(LogRecord),
{
    let mut moderator = make_strict_moderator(max_chars, banned_words, log);
    let mut accepted = Vec::new();
    let mut rejected = Vec::new();

    for &(id, raw) in items {
        match moderator(id, raw) {
            Ok(mut outcome) => {
                outcome.cleaned_text = post_transform(&outcome.cleaned_text);
                accepted.push(outcome);
            }
            Err(err) => rejected.push((id, err)),
        }
    }
    drop(moderator);
    (accepted, rejected)
}

fn main() {
    let items = [
        (1, "   bài viết   rất hay và chi tiết  "),
        (2, "   \t\0  "),
        (3, "  tránh xa   SPAM   nhé "),
        (4, "bình luận này chắc chắn quá dài so với giới hạn"),
    ];
    let banned = vec!["spam".to_string()];
    let mut audit_logs = Vec::new();

    let (ok_list, err_list) = moderate_batch_with_transform(
        &items,
        35,
        banned,
        truncate_curried(18),
        |rec| audit_logs.push(rec),
    );

    assert_eq!(ok_list.len(), 2);
    assert_eq!(ok_list[0].cleaned_text, "Bài viết rất hay v…");
    assert!(!ok_list[0].was_censored);
    assert_eq!(ok_list[1].cleaned_text, "Tránh xa **** nhé");
    assert!(ok_list[1].was_censored);

    assert_eq!(
        err_list,
        vec![
            (2, ModerationError::EmptyComment),
            (4, ModerationError::ExceedsMaxLength { len: 47, max: 35 }),
        ]
    );
    assert_eq!(audit_logs.len(), 2);
    assert_eq!(audit_logs[0].verdict, "HỢP LỆ");
    assert_eq!(audit_logs[1].verdict, "CHỨA TỪ CẤM — ĐÃ CHE");
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. John Hughes — *Why Functional Programming Matters* (The Computer Journal 32(2), 1989): tính mô-đun hóa nhờ hàm bậc cao và tính lười.
2. Paul Hudak — *Conception, Evolution, and Application of Functional Programming Languages* (ACM Computing Surveys 21(3), 1989).
3. Rust Standard Library Docs — *`std::iter::Iterator` & Closure Capturing (`Fn`, `FnMut`, `FnOnce`)* (<https://doc.rust-lang.org/std/iter/>).
