# Chương 17: Hàm bậc cao & Mẫu thiết kế lập trình hàm trong Rust (Higher-Order Functions & Functional Design Patterns)

## Giới thiệu & Mục tiêu học tập

Trong lịch sử kỹ nghệ phần mềm hệ thống, hai nhóm sự cố nghiêm trọng và dai dẳng nhất thường nảy sinh tại ranh giới điều phối luồng xử lý và đóng gói hành vi dùng chung. Ở thái cực thứ nhất, việc kiểm tra điều kiện và xử lý lỗi bằng các khối rẽ nhánh lồng nhau sâu nhiều tầng — thường gọi là **"Kim tự tháp tử thần" (*Pyramid of Doom*)** — tạo ra những lỗ hổng bảo mật thảm khốc mà ngay cả các đội ngũ kỹ sư hàng đầu cũng bỏ sót khi rà soát mã nguồn. Sự cố kinh điển **`goto fail;`** trong thư viện Secure Transport của Apple vào tháng 2 năm 2014 (CVE-2014-1266) là bài học đắt giá: giữa hàng loạt câu lệnh `if` và `goto` kiểm tra lỗi lồng nhau trong hàm xác thực chữ ký TLS, một dòng `goto fail;` bị lặp lại ngoài ý muốn nằm bên ngoài khối ngoặc nhọn đã khiến luồng thực thi nhảy thẳng qua bước kiểm tra chữ ký RSA và trả về trạng thái hợp lệ cho chứng thư giả mạo. Trong mã nguồn hiện đại, dù ngôn ngữ có loại bỏ `goto`, những tháp `match` hoặc `if let` lồng năm sáu tầng vẫn khiến nhánh thất bại dễ bị nuốt im lặng, trộn lẫn logic nghiệp vụ với mã điều khiển rẽ nhánh và làm tê liệt khả năng tái cấu trúc an toàn.

Ở thái cực đối diện, khi các kiến trúc sư phần mềm tìm cách tách biệt các mối quan tâm cắt ngang (*cross-cutting concerns*) như đo thời gian, ghi nhật ký kiểm toán, thử lại khi nghẽn mạng hay lắp ghép bộ quy tắc kiểm duyệt động, cách tiếp cận hướng đối tượng cổ điển hoặc truyền hàm gọi lại (*callback*) thiếu kiểm soát lại mở ra một hố sâu khác về hiệu năng và quản lý vòng đời. Trong Java, C# hoặc các khung web dùng bộ thu gom rác, mỗi lớp bọc *Decorator* hay chiến lược *Strategy* thường đòi hỏi tạo thêm một giao diện (*interface*) và cấp phát đối tượng mới trên Vùng nhớ tự do (*Heap*), buộc CPU phải nhảy gián tiếp qua bảng phương thức ảo trên từng yêu cầu ở đường chạy nóng (*hot path*). Trong C++, `std::function` phải trả chi phí kiểm tra ngưỡng bộ đệm nhỏ (*Small Buffer Optimization — SBO*) và âm thầm cấp phát Heap hễ môi trường bắt giữ vượt kích thước, còn con trỏ hàm C kèm `void*` thì đánh mất hoàn toàn an toàn kiểu lúc biên dịch. Kết hợp với một sai lầm phổ biến khác là truyền biểu thức dự phòng háo hức (*eager*) vào những hàm đáng lẽ phải nhận hàm trì hoãn lười biếng (*lazy* — chẳng hạn viết `unwrap_or(query_database())` khiến truy vấn cơ sở dữ liệu vẫn chạy mỗi lần bộ nhớ đệm trúng đích), hệ thống nhanh chóng rơi vào bão cấp phát bộ nhớ và nghẽn cổ chai tài nguyên dưới tải cao.

Kế thừa nền tảng Ngăn xếp và Vùng nhớ tự do từ [Chương 05](./chuong_05.md), quy tắc sở hữu và vay mượn tại [Chương 06](./chuong_06.md) và [Chương 07](./chuong_07.md), vòng đời tham chiếu tại [Chương 08](./chuong_08.md), xử lý lỗi với `Option`/`Result` và toán tử `?` tại [Chương 10](./chuong_10.md) và [Chương 11](./chuong_11.md), kiến trúc Trait cùng phân phối tĩnh/động tại [Chương 12](./chuong_12.md), tư duy hàm thuần túy và phép ghép hàm tại [Chương 13](./chuong_13.md) và [Chương 14](./chuong_14.md), bộ ba giao ước bắt giữ môi trường `Fn`/`FnMut`/`FnOnce` tại [Chương 15](./chuong_15.md) cùng bộ lặp lười biếng tại [Chương 16](./chuong_16.md), chương này hợp nhất toàn bộ mảnh ghép đó thông qua **Hàm bậc cao (*Higher-Order Functions — HOFs*)** và **Mẫu thiết kế lập trình hàm** theo chuẩn **Rust 2024**. Bạn sẽ nắm trọn từ bố cục bộ nhớ của con trỏ hàm so với closure tĩnh và đối tượng trait động, quy tắc bắt giữ vòng đời `use<...>` mới của Rust 2024 khi viết xưởng chế tạo hàm, đến cách dựng các mẫu *Decorator*, *Factory*, *Strategy*, *Middleware* cùng **Lập trình Hai đường ray (*Railway-Oriented Programming*)** — mở đường trực tiếp cho cấu trúc đại số ở [Chương 18](./chuong_18.md), đơn nguyên ở [Chương 19](./chuong_19.md), mô hình hóa kiểu miền ở [Chương 20](./chuong_20.md) và tầng *middleware* máy chủ web ở [Chương 61](./chuong_61.md). Tra cứu bảng thuật ngữ Việt–Anh chuẩn hóa tại [GLOSSARY.md](./GLOSSARY.md).

Mục tiêu học tập của chương này:
- Phân biệt mục hàm, con trỏ hàm `fn` và bộ giao ước closure trong hàm bậc cao.
- Thiết kế hàm trả về closure bằng phân phối tĩnh `impl Fn` và quy tắc `use<>` Rust 2024.
- Sử dụng phân phối động `Box<dyn Fn>` cho nhánh điều kiện và tập quy tắc dị chủng.
- Xóa bỏ kim tự tháp lồng ghép bằng bộ kết hợp `map`, `and_then`, `filter` và `or_else`.
- Vận dụng mô hình hai đường ray để tách biệt xử lý thành công, lỗi và dự phòng.
- Cài đặt các mẫu Decorator, Factory, Strategy và Middleware theo kiến trúc lõi thuần túy.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Để cảm nhận trực quan lý do hàm bậc cao và chuỗi bộ kết hợp giải quyết dứt điểm cả hai thái cực phức tạp nói trên, hãy đặt hai hệ thống vận hành ngoài đời thực cạnh nhau: một **nhà máy lắp ráp cánh tay robot tháo lắp nhanh** và một **hệ thống đường sắt hai ray có ghi tự động**.

```text
┌──────────────────────────────────────────────────────────────────────────────────┐
│      HÌNH TƯỢNG ĐỜI SỐNG: XƯỞNG ROBOT (HOF) & ĐƯỜNG SẮT HAI RAY (COMBINATORS)    │
├────────────────────────────────────────┬─────────────────────────────────────────┤
│   XƯỞNG LẮP RÁP CÁNH TAY ROBOT (HOF)   │   ĐƯỜNG SẮT HAI RAY (COMBINATORS / ROP) │
│                                        │                                         │
│  Khung chuyền cố định (Hàm bậc cao)    │  Đoàn tàu chạy trên RAY THÀNH CÔNG:     │
│  ┌──────────────────────────────────┐  │                                         │
│  │  Cảm biến ─► [ Ổ CẮM ] ─► Đóng   │  │  ══●══════════●══════════●═════════► Ok │
│  └─────────────────▲────────────────┘  │     │ ↘        │ ↘        │ ↘           │
│                    │                   │     ▼  ↘ (lệch)▼  ↘       ▼  ↘          │
│     Gắn mô-đun hành vi từ ngoài vào:   │  ──────────────────────────────────► Err│
│     • Đầu Hàn      (closure A)         │        RAY THẤT BẠI (Ngắn mạch tự động) │
│     • Đầu Phun Sơn (closure B)         │                                         │
│                                        │  • Mỗi trạm kiểm tra là một ghi rẽ ray. │
│  Xưởng sinh đầu chuyên dụng (Factory): │  • Nếu trạm 1 bẻ ghi xuống ray dưới:    │
│  • 1 khuôn cố định -> `impl Fn`        │    Trạm 2 và Trạm 3 KHÔNG CHẠY NỮA!     │
│  • Nhiều khuôn khác nhau theo công tắc │  • Chỉ trạm cứu hộ (`or_else`) mới bẻ   │
│    bật/tắt lúc chạy -> `Box<dyn Fn>`   │    ngược đoàn tàu lên ray trên trở lại. │
└────────────────────────────────────────┴─────────────────────────────────────────┘
```

### 1. Khung chuyền lắp cánh tay robot và Xưởng chế tạo đầu công cụ (Hàm bậc cao)

Trong sản xuất công nghiệp, không ai xây mười nhà máy riêng biệt chỉ vì mỗi sản phẩm cần một mũi khoan, đầu hàn hay vòi phun sơn khác nhau. Kỹ sư chỉ xây **một khung băng chuyền tổng quát** chịu trách nhiệm cấp nguồn, đồng bộ nhịp chuyển động, đếm sản lượng và đo thời gian chu kỳ; tại trung tâm khung chuyền là một ổ cắm chuẩn để lắp **đầu công cụ** từ bên ngoài đưa vào. Trong Rust, hàm bậc cao chính là khung băng chuyền đó: nó giữ nguyên quy trình bao quanh (đo thời gian như `measure_exec_time`, thử lại khi lỗi như `with_retry`, hoặc ghi dấu kiểm toán như `with_audit_trail`) và giao phần công việc biến đổi cốt lõi cho hàm hoặc closure được truyền vào qua tham số.

Ở chiều ngược lại, thay vì để công nhân đứng trước máy tiện phải tự chỉnh lại từng thông số kích thước cho từng lần gia công, một **hàm xưởng (*Factory*)** đóng gói sẵn cấu hình ban đầu (như độ dài tối thiểu–tối đa hay danh sách từ cấm) vào bên trong một chiếc đầu công cụ hoàn chỉnh rồi trao cho bạn sử dụng lặp đi lặp lại. Nếu xưởng chỉ chế tạo đúng một chủng loại đầu công cụ với thông số khác nhau, Rust đúc khít nó trên Ngăn xếp bằng `impl Fn(...)` với chi phí trừu tượng bằng không. Chỉ khi xưởng phải trả về hai cơ chế hoàn toàn khác nhau tùy theo công tắc lúc chạy, hoặc khi bạn cần xếp nhiều loại đầu công cụ dị chủng lên cùng một giá đỡ `Vec`, lúc đó bạn mới đặt mỗi đầu công cụ vào một chiếc hộp đồng chuẩn `Box<dyn Fn(...)>`.

### 2. Tuyến đường sắt hai ray và Ghi tàu tự động (Combinators & ROP)

Trong lối viết mệnh lệnh truyền thống với `match` và `if let` lồng nhau, bạn buộc phải cử một nhân viên gác ghi đứng ở từng ngã rẽ để kiểm tra thủ công: *"Nếu bước một ổn thì mở cửa bước hai, nếu bước hai ổn thì mở cửa bước ba, còn bất kỳ chỗ nào hỏng thì tự viết tay đường rẽ thoát lỗi"*. Khi đường ống dài sáu bước, mã nguồn nghiêng chéo sang phải thành kim tự tháp khó đọc và rất dễ sót một nhánh thoát.

Mô hình **Lập trình Hai đường ray (*Railway-Oriented Programming*)** loại bỏ hoàn toàn kim tự tháp đó bằng cách hình dung mọi dữ liệu đi qua hệ thống trên hai đường ray song song: **ray trên mang giá trị thành công (`Some` / `Ok`)** và **ray dưới mang tín hiệu vắng mặt hoặc lỗi (`None` / `Err`)**. Các bộ kết hợp như `map`, `filter`, `and_then`, `inspect`, `map_err` và `or_else` chính là những bộ ghi đường sắt chuẩn hóa. Chỉ cần một trạm bẻ ghi đẩy đoàn tàu xuống ray thất bại, mọi trạm xử lý thành công ở phía sau đều tự động bị bỏ qua (ngắn mạch — *short-circuiting*) mà không tốn thêm bất kỳ câu lệnh rẽ nhánh thủ công nào từ phía bạn.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Hàm là Công dân Hạng nhất: Mục Hàm, Con trỏ Hàm `fn`, Giao ước `Fn*` & HRTB

Một ngôn ngữ coi hàm là **công dân hạng nhất (*first-class citizens*)** khi hàm có thể được truyền vào như đối số, trả về như giá trị kết quả và lưu trữ bên trong biến hoặc cấu trúc dữ liệu. Tuy nhiên, nếu quan sát xuống tầng biểu diễn nhị phân và hệ thống kiểu của Rust 2024, khái niệm *"truyền một hàm"* thực chất tách thành **ba dạng thực thể hoàn toàn khác nhau** về kích thước bộ nhớ, khả năng bắt giữ ngữ cảnh và cơ chế sinh mã máy của LLVM.

Dạng thứ nhất là **Mục hàm (*Function Item*)**. Khi bạn khai báo `fn double_i32(x: i32) -> i32 { x * 2 }`, tên định danh `double_i32` không phải là một con trỏ `8` byte mà mang một kiểu duy nhất có kích thước bằng **không byte (*Zero-Sized Type — ZST*)** được trình biên dịch gắn chết với đúng địa chỉ mã máy của hàm đó. Khi truyền trực tiếp `double_i32` vào một hàm bậc cao generic `apply_generic(double_i32, 10)`, trình biên dịch biết chính xác hàm đích tại thời điểm biên dịch và cho phép LLVM **nội tuyến hóa (*inline*)** toàn bộ phép nhân `x * 2` ngay tại chỗ gọi mà không cần tạo lệnh nhảy hàm hay lưu con trỏ nào trên Ngăn xếp.

Dạng thứ hai là **Con trỏ hàm thuần túy (`fn(i32) -> i32`)**. Chữ `fn` viết thường biểu thị một địa chỉ bộ nhớ trỏ thẳng tới phân vùng mã lệnh `.text` trên tiến trình, chiếm đúng `1` từ máy (`8` byte trên hệ `64-bit` và `4` byte trên hệ `32-bit`). Hai hàm độc lập khác nhau như `double_i32` và `add_five` có hai kiểu Mục hàm khác nhau, nhưng cả hai đều có thể **ép kiểu ngầm (*coerce*)** về cùng một kiểu Con trỏ hàm `fn(i32) -> i32` để xếp chung vào một `Vec<fn(i32) -> i32>` hoặc truyền qua ranh giới giao tiếp ngôn ngữ C (*FFI* ở [Chương 39](./chuong_39.md)). Giới hạn sống còn của `fn(...)` là **tuyệt đối không thể bắt giữ bất kỳ biến nào từ môi trường xung quanh**, vì con trỏ hàm C thuần túy chỉ có một địa chỉ mã lệnh và không có nơi nào cất giữ con trỏ dữ liệu đi kèm. Bất kỳ closure nào không bắt giữ biến ngoài (như `|x: i32| x * 3`) cũng được ép kiểu tự động sang `fn(i32) -> i32`; trái lại, hễ closure chạm vào dù chỉ một biến cục bộ (như `|x| x + offset`), trình biên dịch sẽ chặn phép ép sang `fn(...)` bằng mã lỗi `E0308`.

Dạng thứ ba là **Ràng buộc Trait Closure (`Fn`, `FnMut`, `FnOnce`)** — đã được giải phẫu chi tiết hai trục độc lập ở [Chương 15](./chuong_15.md). Khi một hàm bậc cao nhận tham số tổng quát `F: Fn(i32) -> i32` (hoặc `impl Fn(i32) -> i32`), nó mở cửa đón nhận **cả ba đối tượng**: mục hàm `fn`, con trỏ hàm `fn(...)`, và closure bắt giữ môi trường. Bởi vì mỗi closure cụ thể tự động cài đặt trait tương ứng trên `struct` vô danh chứa các biến bắt giữ của nó, hàm bậc cao sẽ được đơn hình hóa riêng cho từng kiểu closure với chi phí thực thi tối ưu.

```text
BỐ CỤC BỘ NHỚ ABI: MỤC HÀM vs CON TRỎ HÀM vs CLOSURE TĨNH vs ĐỐI TƯỢNG TRAIT ĐỘNG (64-BIT)

[A] Mục hàm (Function Item): `let item = double_i32;`
    Stack: [ 0 byte! (ZST) ]  ──(địa chỉ cố định tại compile-time)──► .text: double_i32
    • Ép sang con trỏ hàm `let p: fn(i32) -> i32 = double_i32;`:
    Stack: ┌────────────────────────┐
           │ code_ptr: 0x0001_0420  ┼────────────────────────────────► .text: double_i32
           └────────────────────────┘  (8 byte; KHÔNG chứa môi trường biến ngoài!)

[B] Hàm bậc cao tĩnh: `fn apply_generic<F: Fn(i32) -> i32>(action: F, val: i32)`
    Với `let factor = 3; let f = move |x| x * factor;`:
    Stack của `f` (4 byte cho `i32`!)          Đơn hình hóa + LLVM Inlining:
    ┌────────────────────────┐                 Không cấp phát Heap, không vtable!
    │ factor: 3 (i32)        │ ─────────────►  Biến thành lệnh `imul` trực tiếp!
    └────────────────────────┘

[C] Đối tượng Trait động: `let b: Box<dyn Fn(&str) -> String> = Box::new(move |s| ...);`
    Stack Fat Pointer (16 byte)                Heap (struct môi trường của closure)
    ┌────────────────────────┐                 ┌──────────────────────────────────┐
    │ data_ptr:   0x6000_b0  ┼────────────────►│ Các biến được closure bắt giữ    │
    ├────────────────────────┤                 └──────────────────────────────────┘
    │ vtable_ptr: 0x1090_10  ┼───► Bảng ảo `.rodata`:
    └────────────────────────┘     ┌────────────────────────────────────────────────┐
                                   │ drop_in_place | size | align                   │
                                   │ FnOnce::call_once | FnMut::call_mut | Fn::call │
                                   └────────────────────────────────────────────────┘
```

#### Sức mạnh ẩn sau tham chiếu trong HOF: Ràng buộc Bậc cao (*Higher-Ranked Trait Bounds — HRTB*)

Khi viết các hàm bậc cao xử lý chuỗi như `pub fn validate_profile(profile: &RawProfile, check_name: &impl Fn(&str) -> bool, ...)` trong `code/ch17/src/main.rs`, hãy dừng lại quan sát một phép màu thầm lặng của hệ thống kiểu. Bên trong `validate_profile`, ta thực hiện `profile.username.as_deref().map(str::trim).filter(|s| check_name(s))` — tức là tạo ra một lát cắt `&str` tạm thời có vòng đời rất ngắn chỉ tồn tại bên trong thân hàm `validate_profile`, hoàn toàn không xuất hiện trong chữ ký tham số của `validate_profile`. Tại sao `check_name` lại chấp nhận được mọi tham chiếu `&'local str` có vòng đời cục bộ đó?

Câu trả lời nằm ở **Ràng buộc Trait Bậc cao (*Higher-Ranked Trait Bounds — HRTB*)** ký hiệu bằng `for<'a>` (đã chạm nhẹ tại [Chương 14](./chuong_14.md)). Trong Rust, bất cứ khi nào bạn viết một tham chiếu ẩn vòng đời bên trong trait `Fn*` — chẳng hạn `&impl Fn(&str) -> bool` — trình biên dịch tự động mở rộng chữ ký đó thành:

```rust
pub fn accept_any_str_checker<F>(check: &F, raw: &str) -> bool
where
    F: for<'a> Fn(&'a str) -> bool,
{
    let trimmed = raw.trim();
    check(trimmed)
}
```

Lượng từ phổ quát `for<'a>` tuyên bố rằng hàm `check` **bắt buộc phải hoạt động với mọi vòng đời `'a` bất kỳ** do người gọi tự quyết định tại từng điểm gọi. Giả sử bạn lỡ viết sai thành `fn bad_checker<'a, F: Fn(&'a str) -> bool>(check: &F, raw: &str)` với `'a` nằm ở danh sách tham số tổng quát ngoài cùng của hàm: lúc đó `'a` bị chốt cứng bởi *người gọi* hàm `bad_checker` bên ngoài (có thể là `'static`), nên thân hàm `bad_checker` sẽ bị từ chối khi cố truyền một biến cục bộ `local_string.as_str()` vào `check` vì vòng đời cục bộ ngắn hơn `'a`. Nhớ quy tắc vàng: với các hàm bậc cao nhận vị từ hay bộ lọc mượn tham chiếu, luôn bỏ qua tên vòng đời để tận dụng **`Fn(&str) -> ...`** (`for<'a>` ngầm định), và chỉ ghi tường minh `for<'a>` khi closure có cả tham số và giá trị trả về gắn liền chung một vòng đời (như `for<'a> Fn(&'a str) -> &'a str`).

---

### 2. Xưởng Chế tạo Closure: Phân phối Tĩnh (`-> impl Fn`), Quy tắc `use<...>` Rust 2024 & Phân phối Động (`-> Box<dyn Fn>`)

Khi viết một hàm bình thường nhận hàm khác làm tham số, bạn có tên kiểu cụ thể hoặc tham số generic `<F>`. Nhưng khi bạn muốn viết một **hàm đóng vai trò xưởng sản xuất (*Factory*) trả về một closure mới** — ví dụ `make_multiplier(3)` hay `make_banned_word_filter(vec!["admin"])` — bạn lập tức gặp một thách thức đặc trưng của Rust: **mỗi closure mang một kiểu ẩn danh mà lập trình viên không thể gọi tên bằng cú pháp tường minh**. Giải quyết bài toán trả về closure xoay quanh hai lựa chọn kiến trúc: phân phối tĩnh qua `-> impl Fn(...)` và phân phối động qua `-> Box<dyn Fn(...)>`.

#### Phân phối tĩnh với `-> impl Fn(...)` (*Return-Position Impl Trait — RPIT*)

Khi tất cả các đường trả về bên trong hàm xưởng cùng sinh ra **duy nhất một biểu thức closure cụ thể**, bạn khai báo kiểu trả về là `-> impl Fn(...) -> ...`. Trình biên dịch `rustc` vẫn giữ nguyên kiểu `struct` vô danh cụ thể của closure đó ở phía sau lớp mặt nạ mờ đục (*opaque type*), nhờ vậy kích thước của giá trị trả về được biết chính xác lúc biên dịch, nằm gọn trên Ngăn xếp không qua Heap, và được LLVM nội tuyến hóa trực tiếp tại nơi sử dụng.

```rust
pub fn make_length_checker(min: usize, max: usize) -> impl Fn(&str) -> bool {
    move |text: &str| {
        let length = text.trim().chars().count();
        length >= min && length <= max
    }
}
```

Ở đây có hai điểm cốt lõi phải lưu ý. Thứ nhất, từ khóa **`move`** là bắt buộc gần như tuyệt đối khi trả closure ra khỏi hàm. Nếu thiếu `move`, closure sẽ tự động chọn chế độ mượn nhẹ nhất là giữ `&min` và `&max` trỏ ngược vào khung Ngăn xếp của `make_length_checker` — khung bộ nhớ chắc chắn bị hủy ngay khi hàm kết thúc, gây lỗi **`E0373`** (*closure may outlive the current function*). Thứ hai, như bạn đã nắm ở [Chương 15](./chuong_15.md), từ khóa `move` trên `make_banned_word_filter(banned_words: Vec<&'static str>)` chuyển quyền sở hữu danh sách `banned_words` vào `struct` của closure, nhưng thân closure bên trong chỉ gọi `.iter()` để đọc không sửa đổi, nên closure trả về **vẫn đạt giao ước cao nhất `impl Fn(&str) -> bool`** và có thể gọi lặp vô hạn lần.

#### Bước ngoặt quan trọng trong Rust 2024: Quy tắc Bắt giữ Vòng đời `impl Trait` & Cú pháp `+ use<...>`

Một thay đổi lớn của **Rust 2024 Edition** mà mọi kỹ sư thiết kế hàm xưởng trả về `impl Fn(...)` buộc phải làm chủ là **quy tắc bắt giữ vòng đời mặc định của RPIT** (*Lifetime Capture Rules 2024*). Trong Rust 2021, chữ ký `fn make_owned_prefix_checker(prefix: &str) -> impl Fn(&str) -> bool` mặc định **không** bắt giữ vòng đời ẩn của `prefix` vào kiểu trả về mờ đục (trừ khi bạn ghi thêm `+ '_`). Nhưng quy tắc đó tạo ra sự bất nhất khi lập trình viên thực sự muốn closure mượn `prefix` lại phải thêm chú thích rườm rà. Kể từ **Rust 2024**, trình biên dịch áp dụng quy tắc đồng nhất: **mọi kiểu trả về `-> impl Trait` mặc định bắt giữ TẤT CẢ tham số kiểu và vòng đời nằm trong phạm vi chữ ký hàm**, trừ phi bạn chỉ định danh sách bắt giữ chính xác bằng cú pháp **`+ use<...>`**!

Hãy xem hệ quả thực tế của thay đổi này trên hai hàm xưởng nằm trong `factories` của `code/ch17/src/main.rs`:

1. **Khi closure thực sự mượn tham số `'a`**: Ở `make_prefix_checker<'a>(prefix: &'a str) -> impl Fn(&str) -> bool + use<'a>`, closure bên trong chỉ giữ con trỏ tham chiếu `&'a str` mà không cấp phát `String`. Ghi `+ use<'a>` khẳng định tường minh với cả người đọc lẫn trình biên dịch rằng closure trả về chỉ sống không vượt quá vùng sống `'a` của `prefix`.
2. **Khi hàm xưởng nhận `&str` chỉ để sao chép thành dữ liệu sở hữu độc lập**: Ở `make_owned_prefix_checker(prefix: &str) -> impl Fn(&str) -> bool + use<>`, ta gọi `let owned = prefix.to_string();` trước khi `move` chuỗi `owned` vào closure. Bản thân closure hoàn toàn độc lập với chuỗi nguồn `prefix`! Nếu quên `+ use<>` trong Rust 2024, trình biên dịch vẫn mặc định buộc vòng đời của closure trả về dính chặt với `prefix`, khiến đoạn mã tạo closure từ một biến `String` tạm thời bên trong khối `{ let tmp = ...; make_owned_prefix_checker(&tmp) }` lập tức bị chặn với lỗi **`E0597: tmp does not live long enough`** kèm gợi ý sử dụng `+ use<>`! Cú pháp `+ use<>` (danh sách bắt giữ rỗng) giải phóng hoàn toàn closure khỏi mọi vòng đời đầu vào của hàm xưởng.

#### Phân phối động với `-> Box<dyn Fn(...)>` và tập quy tắc dị chủng

Phân phối tĩnh `impl Fn` gặp giới hạn cứng ở hai kịch bản kiến trúc phổ biến:
1. **Hàm xưởng trả về nhiều closure khác nhau qua nhánh rẽ điều kiện**: Mỗi biểu thức closure có một kiểu duy nhất không tương thích với nhau (`no two closures, even if identical, have the same type`). Do đó, một hàm như `make_case_converter(uppercase: bool)` nếu trả `|s| s.to_uppercase()` ở nhánh `if` và `|s| s.to_lowercase()` ở nhánh `else` sẽ vấp lỗi **`E0308`**. Lưu ý một ngoại lệ tinh tế: nếu cả hai nhánh đều **không bắt giữ biến môi trường nào**, `rustc` vẫn có thể ép chung cả hai về con trỏ hàm `fn(&str) -> String`, nhưng hễ ít nhất một nhánh có bắt giữ biến cục bộ thì ép sang `fn` bất khả thi và chỉ còn cách dùng đối tượng trait động.
2. **Lưu trữ nhiều closure dị chủng trong cùng một cấu trúc dữ liệu**: Một trường của `struct` (như `PolicyRule`) hay một danh sách động (như `Vec<PolicyRule>`) đòi hỏi mọi phần tử phải có **cùng một kích thước và cùng một kiểu tĩnh** lúc biên dịch. Bạn không thể đặt `Vec<impl Fn(...)>` (gây lỗi **`E0562`**) hay nhét hai closure bắt giữ các biến khác nhau vào `Vec`.

Giải pháp chuẩn mực là **xóa kiểu (*type erasure*)** qua con trỏ thông minh `Box<dyn Fn(...)>`: bọc mỗi closure cụ thể lên Vùng nhớ tự do và thu về một con trỏ béo `16` byte (`data_ptr` + `vtable_ptr`) có kích thước cố định và kiểu đồng nhất. Tương tự lưu ý về vòng đời ở [Chương 12](./chuong_12.md), hãy nhớ rằng kiểu `Box<dyn Fn(...)>` đứng một mình thực chất là viết tắt của **`Box<dyn Fn(...) + 'static>`**! Nếu một đối tượng trait động cần giữ tham chiếu mượn `'a` thay vì dữ liệu sở hữu hoàn toàn, chữ ký hàm phải viết tường minh `Box<dyn Fn(...) + 'a>`.

Bảng dưới đây đối chiếu toàn bộ không gian đánh đổi giữa bốn cơ chế truyền và trả về hàm trong Rust 2024:

| Cơ chế chữ ký | Kích thước Stack (`64-bit`) | Bắt giữ môi trường? | Trộn nhiều closure khác nhau? | Chi phí lúc chạy & Quyền tối ưu LLVM |
|---|---|---|---|---|
| **Mục hàm `fn foo`** | `0` byte (`ZST`) | Không | Không (chỉ 1 hàm duy nhất) | Bằng không; nội tuyến trực tiếp `100%` |
| **Con trỏ hàm `fn(A) -> B`** | `8` byte | Không | Có (`Vec<fn(A) -> B>`) | `1` lần nhảy gián tiếp; không cấp phát Heap; tương thích C FFI |
| **Generic / `impl Fn(A) -> B`** | `size_of::<F>()` | Có (`&T`, `&mut T`, `T`) | Không (mỗi closure là 1 kiểu tĩnh) | Đơn hình hóa + nội tuyến hoàn toàn; chú ý `+ use<...>` trong Rust 2024 |
| **Trait Object `Box<dyn Fn(A) -> B>`** | `16` byte + Heap | Có (mặc định `'static`) | Có (`Vec<Box<dyn Fn...>>`) | Cấp phát Heap + truy cập vtable + khó dự đoán rẽ nhánh; chặn nội tuyến |

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Quan sát bốn đoạn mã sau dưới trình biên dịch **Rust 2024** và dự đoán đoạn nào biên dịch thành công, đoạn nào bị chặn kèm lý do chính xác:

```rust,ignore
fn build_a(step: i32) -> fn(i32) -> i32 {
    move |x| x + step
}

fn build_b(flag: bool) -> fn(i32) -> i32 {
    if flag { |x| x + 1 } else { |x| x * 2 }
}

fn build_c(prefix: &str) -> impl Fn(&str) -> bool {
    let owned = prefix.to_string();
    move |s| s.starts_with(&owned)
}
fn use_c() -> bool {
    let checker = {
        let temp = String::from("vip_");
        build_c(&temp)
    };
    checker("vip_an")
}

fn build_d<'a>(prefix: &'a str) -> Box<dyn Fn(&str) -> bool> {
    Box::new(move |s| s.starts_with(prefix))
}
```

- **Phân tích**:
  - **`build_a` BỊ CHẶN (`E0308`)**: Closure `move |x| x + step` bắt giữ biến `step` vào môi trường nội bộ nên không thể ép kiểu sang con trỏ hàm C thuần túy `fn(i32) -> i32`. Phải đổi kiểu trả về thành `impl Fn(i32) -> i32`.
  - **`build_b` BIÊN DỊCH THÀNH CÔNG**: Tuy hai nhánh `if` và `else` chứa hai closure khác nhau, cả hai đều **không bắt giữ bất kỳ biến ngoài nào**, nên trình biên dịch ép kiểu ngầm được cả hai nhánh về cùng một kiểu con trỏ hàm `fn(i32) -> i32` (`8` byte) mà không cần `Box`.
  - **`use_c` BỊ CHẶN (`E0597`) TRONG RUST 2024**: Vì Rust 2024 mặc định cho `impl Fn(&str) -> bool` ở `build_c` bắt giữ vòng đời ẩn của tham số `prefix`, trình kiểm tra mượn tin rằng `checker` vẫn đang mượn `temp` và từ chối khi `temp` bị hủy ở cuối khối `{ ... }`. Khắc phục bằng cách ghi tường minh `-> impl Fn(&str) -> bool + use<>` ở chữ ký `build_c`.
  - **`build_d` BỊ CHẶN (lỗi vòng đời `'a` không sống bằng `'static`)**: Kiểu `Box<dyn Fn(...)>` mặc định ẩn kèm ràng buộc `+ 'static`. Vì closure bên trong giữ tham chiếu `&'a str`, chữ ký trả về buộc phải viết rõ `Box<dyn Fn(&str) -> bool + 'a>`.
</details>

---

### 3. Các Mẫu Thiết kế Lập trình hàm trong Rust Thuần: Factory, Strategy & Decorator / Middleware

Nhiều lập trình viên chuyển từ Java, C# hoặc C++ sang Rust thường băn khoăn khi thấy sách giáo khoa hướng đối tượng (*Gang of Four — GoF*) liệt kê hàng loạt mẫu thiết kế kinh điển như *Strategy*, *Decorator*, *Template Method*, *Command* hay *Factory* kèm sơ đồ lớp kế thừa nhiều tầng. Trong lập trình hàm với Rust, gần như toàn bộ bộ khung kế thừa đó tan biến tự nhiên thành **Hàm bậc cao kết hợp Trait Closure**: dữ liệu nằm gọn trong `struct`/`enum` bất biến, còn hành vi hoán đổi được truyền thẳng dưới dạng hàm hoặc closure.

#### Mẫu 1: Factory Pattern — Xưởng cấu hình tham số thành hành vi

Thay vì tạo các lớp `LengthValidator implements Validator` và `BannedWordValidator implements Validator`, bạn viết các hàm nhà máy như `make_length_checker(min, max)` hay `make_banned_word_filter(words)` trả về `impl Fn(&str) -> bool` (hoặc `Box<dyn Fn>` khi cần rẽ nhánh động như `make_case_converter`). Hơn thế nữa, nhờ các hàm bậc cao ghép vị từ như `compose_predicates(first, second)` và `negate_predicate(pred)`, bạn xây dựng được một **ngôn ngữ lắp ghép quy tắc (*combinator DSL*)** hoàn toàn tĩnh, không cấp phát Heap, nơi mỗi phép ghép `compose_predicates(a, b)` lại sinh ra một `impl Fn(&str) -> bool` mới có cùng kích thước tổng bằng tổng kích thước hai vị từ thành phần trên Ngăn xếp.

#### Mẫu 2: Strategy Pattern — Hoán đổi thuật toán Tĩnh vs Động

Mẫu **Chiến lược (*Strategy*)** giải quyết bài toán tách khung thuật toán khỏi bước quyết định biến thiên:
- **Chiến lược Tĩnh (`<F: Fn(...)>` / `&impl Fn(...)`)**: Như `validate_profile(profile, check_name, check_banned_words)`, người gọi truyền hai chiến lược kiểm tra từ bên ngoài vào. Mỗi tổ hợp chiến lược được trình biên dịch sinh ra một phiên bản hàm chuyên biệt tối ưu tối đa, không tốn truy vấn bảng ảo.
- **Chiến lược Động (`PolicyRegistry` chứa `Vec<PolicyRule>`)**: Khi số lượng quy tắc kiểm tra thay đổi lúc chạy (chẳng hạn nạp thêm quy tắc từ cấu hình người thuê hoặc bật/tắt chính sách theo môi trường), `PolicyRule` gói mỗi chiến lược dị chủng vào `Box<dyn Fn(&str) -> Result<(), &'static str>>`. Đáng chú ý, trên cùng một sổ quy tắc `PolicyRegistry`, hàm bậc cao cung cấp hai chế độ thực thi đối lập chỉ bằng hai dòng iterator: `check_fail_fast` dùng `.iter().try_for_each(...)` để **dừng ngay ở lỗi đầu tiên**, còn `check_all` dùng `.iter().filter_map(...)` để **thu thập toàn bộ danh sách lỗi** phục vụ biểu mẫu người dùng.

#### Mẫu 3: Decorator / Middleware Pattern — Bọc quan tâm cắt ngang & Lõi thuần túy

Mẫu **Trang trí (*Decorator*)** hoặc **Phần mềm trung gian (*Middleware*)** bọc một hành động cốt lõi `action` bằng các công đoạn trước (*before*) và sau (*after*) mà không chạm một dòng mã nào vào logic bên trong của `action`. Đây chính là nền tảng trực tiếp cho hệ thống *middleware* của khung web Axum (`TraceLayer`, `from_fn`) mà bạn sẽ xây dựng ở [Chương 61](./chuong_61.md).

Trong `decorators` của `code/ch17/src/main.rs`, bốn hàm bậc cao minh họa trọn vẹn phổ thiết kế của mẫu này:
1. **`measure_exec_time<F: FnOnce() -> T>(task_name, action)`**: Đóng vai trò **Vỏ mệnh lệnh (*Imperative Shell*)** đọc đồng hồ hệ thống `Instant::now()` trước và sau khi chạy `action()`, giữ nguyên giá trị trả về kiểu tổng quát `T` (kể cả kiểu di chuyển quyền sở hữu như `String` hay `Result`) mà hàm bên trong trả ra. Vì nó đụng tới đồng hồ thực và luồng xuất chuẩn `stdout`, bản thân nó có tác dụng phụ chính đáng và được tách khỏi lõi nghiệp vụ thuần túy.
2. **`with_audit_trail(task, &mut log, action)`**: Ghi nhận dấu vết thành công hoặc thông điệp lỗi vào một `Vec<AuditEntry>` tất định ngoại tuyến, hoàn toàn không phụ thuộc đồng hồ hệ thống, giúp kiểm thử tự động xác nhận chính xác mọi trạng thái kiểm toán.
3. **`with_retry<Op: FnMut(usize) -> Result<T, E>>` & `with_fallback<F, G>`**: Lưu ý cách chọn giới hạn trait tối thiểu (*minimal bound*) rất tinh tế ở đây! `with_retry` bắt buộc dùng **`FnMut(usize)`** vì closure có thể được gọi lại `1..=max_attempts` lần (và cho phép người dùng đếm lượt gọi ở ngoài như `attempts_seen = attempt`), đồng thời trả về `RetryError::ZeroAttempts` thay vì hoảng loạn nếu `max_attempts == 0`. Ngược lại, `with_fallback` chỉ gọi `primary` một lần và gọi `fallback` tối đa một lần (lười biếng qua `.or_else(fallback)`), nên nó chỉ đòi hỏi **`FnOnce`** cho phép cả hai closure di chuyển tài nguyên sở hữu một lần.
4. **`apply_with_hooks(req, before, handler, after)`**: Khái quát hóa trọn vẹn vòng đời một yêu cầu qua ba pha tách biệt rõ quyền sở hữu trên dòng thời gian:

```text
LUỒNG THỰC THI & QUYỀN SỞ HỮU TRONG KHUÔN MẪU MIDDLEWARE: `apply_with_hooks`

  req: Req (Sở hữu bởi `apply_with_hooks`)
   │
   ├─► Pha 1: `before(&req)`       ── Mượn ĐỌC `&Req` (ghi log, kiểm tra header; KHÔNG thể hủy `req`!)
   │
   ├─► Pha 2: `let res = handler(req)` ── DI CHUYỂN `Req` vào `handler` (`FnOnce(Req) -> Res`), sinh ra `res: Res`
   │                                       (`req` đã hết vòng đời tại đây — `after` không thể đọc nhầm `req`!)
   ├─► Pha 3: `after(&res)`        ── Mượn ĐỌC `&Res` (ghi mã phản hồi, thống kê độ dài `Res`)
   │
   └─► Trả về `res: Res` nguyên vẹn cho bên gọi!
```

Chú ý một điểm cực kỳ sắc bén ở **lớp kiểm tra mượn khi dùng ba closure cạnh nhau** (mà `test_23` trong `code/ch17/src/main.rs` trực tiếp kiểm chứng): nếu trong cùng một lời gọi `apply_with_hooks(req, before, handler, after)`, cả ba closure `before`, `handler`, `after` đều cố bắt giữ `&mut trace` để ghi chung một nhật ký, trình biên dịch lập tức báo lỗi **`E0499`** vì không cho phép ba mượn khả biến `&mut trace` cùng tồn tại đồng thời trong một biểu thức gọi hàm! Trong thực tế, mỗi *hook* đọc/ghi một đích tách biệt, hoặc gửi sự kiện qua kênh không đồng bộ, hoặc chia sẻ khả biến nội tại có kiểm soát đơn luồng bằng `RefCell` ([Chương 27](./chuong_27.md)) khi cần thu thập nhật ký kiểm thử chung.

---

### 4. Phá vỡ "Kim tự tháp tử thần" với Bộ kết hợp (`Option` & `Result` Combinators)

Khi dữ liệu đi vào từ biểu mẫu người dùng, biến môi trường hay gói tin mạng, hầu hết các trường đều có khả năng vắng mặt (`Option<T>`) hoặc sai định dạng (`Result<T, E>`). Nếu viết theo thói quen mệnh lệnh bằng `match` hoặc `if let` lồng nhau cho từng bước cắt khoảng trắng, kiểm tra rỗng, phân tích số và đối chiếu miền giá trị, mã nguồn phình to theo chiều ngang tạo thành "Kim tự tháp tử thần":

```rust
// ❌ CÁCH VIẾT CỒNG KỀNH (Pyramid of Doom — lồng 4 tầng):
fn parse_age_imperative(input: Option<&str>) -> Option<u32> {
    match input {
        Some(s) => {
            let trimmed = s.trim();
            if !trimmed.is_empty() {
                match trimmed.parse::<u32>() {
                    Ok(age) => {
                        if (16..=100).contains(&age) {
                            Some(age)
                        } else {
                            None
                        }
                    }
                    Err(_) => None,
                }
            } else {
                None
            }
        }
        None => None,
    }
}
```

Với phong cách **đường ống bộ kết hợp (*Combinator Pipeline*)**, toàn bộ khối `22` dòng lồng ghép trên thu gọn lại thành một luồng đọc từ trên xuống dưới chỉ còn `5` dòng trong hàm `profile::parse_age`:

```rust
pub fn parse_age_clean(input: Option<&str>, min: u32, max: u32) -> Option<u32> {
    input
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .and_then(|s| s.parse::<u32>().ok())
        .filter(|&age| (min..=max).contains(&age))
}
```

Để làm chủ hoàn toàn nhóm bộ kết hợp trên `Option<T>` và `Result<T, E>`, kỹ sư Rust cần nắm chắc **bốn quy tắc phân biệt tinh tế** dưới đây:

1. **Quy tắc "Giá trị trần vs Chiếc hộp mới" (`map` vs `and_then`)**:
   - Nếu hàm biến đổi của bạn **không thể thất bại** (nhận giá trị trần `A` và luôn trả về giá trị trần `B`, như `str::trim` biến `&str -> &str` hay `str::to_lowercase` biến `&str -> String`), hãy dùng **`.map(f)`**. Nó giữ nguyên vỏ hộp: `Some(a)` thành `Some(b)`, còn `None` giữ nguyên `None` (chính là *Hàm tử — Functor* ở [Chương 19](./chuong_19.md)).
   - Nếu hàm biến đổi của bạn **có thể thất bại** (nhận giá trị trần `A` và trả về một chiếc hộp mới `Option<B>` hoặc `Result<B, E>`, như `s.parse::<u32>().ok()`), bắt buộc dùng **`.and_then(f)`** (trong thế giới lập trình hàm gọi là phép **`bind`** của *Đơn nguyên — Monad*). Nếu bạn gõ nhầm `.map(|s| s.parse::<u32>().ok())`, kết quả trả về sẽ biến thành kiểu hộp lồng hộp `Option<Option<u32>>` (trình biên dịch báo `E0308` ngay tại đầu ra). Trường hợp đã lỡ có `Option<Option<T>>`, `.flatten()` gộp hai tầng vỏ hộp thành một — tương đương hoàn toàn đẳng thức `x.map(f).flatten() == x.and_then(f)` (được `test_24` trong `code/ch17/src/main.rs` chứng minh tự động).
2. **Bảo vệ tham chiếu không sao chép thừa với `.as_deref()` và `.as_ref()`**:
   Khi làm việc với `&RawProfile` (đầu vào là tham chiếu mượn chứa `username: Option<String>`), gọi thẳng `profile.username.map(...)` sẽ cố *di chuyển* trường `Option<String>` ra khỏi `&RawProfile` và kích hoạt lỗi **`E0507`**. Phương thức **`.as_ref()`** biến `&Option<String>` thành `Option<&String>`, còn **`.as_deref()`** tiến thêm một bước hoàn hảo hơn nữa: biến `&Option<String>` thành `Option<&str>` (nhờ cơ chế `Deref<Target = str>`), cho phép bạn đưa thẳng vào `str::trim` mà không tốn một byte cấp phát Heap nào cho tới tận bước cuối cùng mới cần chuyển sang `String` sở hữu!
3. **Bẫy hiệu năng háo hức vs lười biếng (`ok_or` vs `ok_or_else`, `unwrap_or` vs `unwrap_or_else`)**:
   Đây là lỗi tinh vi thường gặp nhất khi nối `Option` sang `Result`. Phương thức `opt.ok_or(err_val)` nhận một **giá trị `err_val: E` đã được tính sẵn**; nghĩa là nếu bạn viết `opt.ok_or(ProfileError::InvalidAge { raw: s.to_string(), reason: "..." })` hay `opt.ok_or(format!("Thiếu trường {field}"))`, CPU vẫn thực hiện `.to_string()` hoặc `format!()` cấp phát bộ nhớ trên Heap ở **100% các trường hợp hợp lệ (`Some`)** rồi ném bỏ chuỗi lỗi đó ngay lập tức! Hãy chỉ dùng `.ok_or(...)` / `.unwrap_or(...)` cho hằng số rẻ tiền như `&'static str`, số nguyên hoặc variant `enum` không cấp phát (như `ProfileError::MissingField("email")`), còn hễ biểu thức tạo lỗi hay dự phòng có cấp phát Heap, định dạng chuỗi hoặc tính toán tốn kém, **luôn dùng `.ok_or_else(|| ...)` và `.unwrap_or_else(|| ...)`** để truyền vào một closure `FnOnce` chỉ thực thi khi thực sự rẽ nhánh lỗi.
4. **Cầu nối sang Chương 20 (`validate_profile` và giới hạn của kiểu thô)**:
   Hãy quan sát bước kiểm tra email trong `validate_profile` (`code/ch17/src/main.rs`): sau khi lọc `.filter(|s| s.contains('@') && s.contains('.'))` và chuẩn hóa `.map(str::to_lowercase)`, hàm vẫn trả trường `email` dưới dạng một **`String` trần** trong `ValidProfile`. Thiết kế đó đã sạch sẽ hơn nhiều so với tháp `match` lồng nhau, nhưng vẫn mang một điểm yếu kiến trúc mà [Chương 20](./chuong_20.md) sẽ giải quyết triệt để: khi `ValidProfile.email` rời khỏi `validate_profile` dưới dạng `String`, trình biên dịch không có cách nào biết chuỗi đó đã từng đi qua bộ kiểm tra hay chưa — đó chính là lúc ta nâng cấp từ *"xác thực trả kiểu trần"* sang **Kiểu bọc (*Newtype*) & Hàm khởi tạo có kiểm chứng (*Smart Constructor*)**.

| Bộ kết hợp | Chữ ký khái niệm trên `Option` / `Result` | Vai trò trên đường ống | Ghi chú thực chiến |
|---|---|---|---|
| **`.map(f)`** | `F<A>, (A -> B) -> F<B>` | Biến đổi giá trị trên ray thành công | Dùng cho hàm toàn phần không thể lỗi (`str::trim`) |
| **`.and_then(f)`** | `F<A>, (A -> F<B>) -> F<B>` | Nối bước kế tiếp có thể thất bại (`bind`) | Ngắn mạch tức thì nếu trước đó đã là `None`/`Err` |
| **`.filter(p)`** | `Option<A>, (&A -> bool) -> Option<A>` | Chuyển `Some(a)` thành `None` nếu vi phạm `p` | Chỉ có trên `Option`; trên `Result` kết hợp với `and_then` |
| **`.as_deref()`** | `&Option<String> -> Option<&str>` | Mượn lát cắt bên trong `Option` không di chuyển | Tránh lỗi `E0507` và tránh `.clone()` sớm giữa đường ống |
| **`.ok_or(e)` / `.ok_or_else(f)`** | `Option<A> -> Result<A, E>` | Chuyển từ không có lý do (`None`) sang lỗi có cấu trúc (`Err`) | Dùng `ok_or_else` khi tạo `E` có cấp phát Heap (`String`) |
| **`.inspect(f)`** | `F<A>, (&A -> ()) -> F<A>` | Quan sát hoặc ghi nhật ký trên đường thành công | Không làm thay đổi kiểu hay giá trị đi qua |
| **`.map_err(f)`** | `Result<A, E1>, (E1 -> E2) -> Result<A, E2>` | Chuyển đổi kiểu lỗi tầng dưới lên lỗi tầng nghiệp vụ | Tương đương `map` trên đường ray thất bại (*Bifunctor*) |
| **`.or_else(f)`** | `Result<A, E>, (E -> Result<A, E2>) -> Result<A, E2>` | Thử phục hồi từ lỗi về lại ray thành công | Chỉ chạy khi trước đó là `Err` (lười biếng `FnOnce`) |

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Xem ba đoạn mã thao tác `Option` / `Result` dưới đây và xác định vấn đề kỹ thuật ẩn giấu trong mỗi đoạn:

```rust,ignore
// Đoạn (1):
fn parse_port_len(raw: Option<&str>) -> Option<usize> {
    raw.map(|s| s.trim().parse::<u16>().ok().map(|p| p as usize))
}

// Đoạn (2):
fn get_host(env_val: Option<&str>) -> Result<String, String> {
    env_val
        .map(str::to_string)
        .ok_or(format!("Lỗi lúc tải cấu hình từ biến môi trường HOST"))
}

// Đoạn (3):
fn extract_upper(name: &Option<String>) -> Option<String> {
    name.map(|s| s.trim().to_uppercase())
}
```

- **Phân tích**:
  - **Đoạn `(1)` BỊ LỖI KIỂU (`E0308`: `expected Option<usize>, found Option<Option<usize>>`)**: Vì `s.trim().parse::<u16>().ok()` trả về `Option<u16>`, việc dùng `.map(...)` ở vòng ngoài biến kiểu toàn cục thành hộp lồng hộp `Option<Option<usize>>`. Cách sửa đúng chuẩn là dùng `.and_then(|s| s.trim().parse::<u16>().ok()).map(|p| p as usize)`.
  - **Đoạn `(2)` BIÊN DỊCH ĐƯỢC NHƯNG MẤT HIỆU NĂNG (Bẫy đánh giá háo hức)**: Cả khi `env_val` là `Some("api.vn")`, biểu thức `format!("Lỗi lúc tải...")` bên trong `.ok_or(...)` vẫn chạy và cấp phát một `String` trên Heap rồi vứt bỏ ngay lập tức! Sửa đúng chuẩn: `.ok_or_else(|| String::from("Lỗi lúc tải cấu hình từ biến môi trường HOST"))`.
  - **Đoạn `(3)` BỊ CHẶN (`E0507`: cannot move out of `*name` which is behind a shared reference)**: Tham số `name` có kiểu `&Option<String>`. Gọi trực tiếp `name.map(...)` đòi lấy `self` theo giá trị (`Option<String>`) nên cố di chuyển quyền sở hữu ra khỏi tham chiếu mượn. Sửa đúng chuẩn: thêm `.as_deref()` thành `name.as_deref().map(|s| s.trim().to_uppercase())`.
</details>

---

### 5. Lập trình Hai đường ray (*Railway-Oriented Programming — ROP*) & Bốn Hình dạng Hàm

Mô hình **Lập trình Hai đường ray (*Railway-Oriented Programming — ROP*)**, được Scott Wlaschin hệ thống hóa trong *Domain Modeling Made Functional*, hợp nhất toàn bộ các bộ kết hợp `Option`/`Result` ở trên thành một bản đồ điều phối trực quan duy nhất. Thay vì nghĩ về hàm như một điểm dừng đơn lẻ có nhiều câu lệnh `return` sớm rải rác, bạn nối các hàm lại thành hai đường ray song song: đường ray trên dành cho chuỗi giá trị hợp lệ `Ok(T)`, và đường ray dưới dành cho mọi lỗi `Err(E)`.

Trong thực tế lập trình, các hàm bạn đang có sẵn trong mã nguồn không bao giờ tự nhiên có cùng chữ ký `A -> Result<B, E>` để khớp ren với nhau ngay lập tức. ROP phân toàn bộ hàm thành **bốn hình dạng cơ bản** và gán cho mỗi hình dạng đúng một bộ điều hợp để đặt lên đường ray đôi:

| Hình dạng hàm | Chữ ký gốc | Ví dụ thực tế | Công cụ nâng lên Đường ray Đôi |
|---|---|---|---|
| **1. Hàm ghi tàu (*Switch*)** | `A -> Result<B, E>` | `read_port_value`, `parse_port` | **`.and_then(f)`** — giữ nguyên trên ray trên nếu `Ok`, bẻ ghi xuống ray dưới nếu `Err` |
| **2. Hàm một ray (*One-track*)** | `A -> B` | `s.trim().to_string()` | **`.map(f)`** — chỉ biến đổi dữ liệu trên ray trên; bỏ qua hoàn toàn nếu tàu đang ở ray dưới |
| **3. Hàm cụt (*Dead-end*)** | `&A -> ()` | Ghi nhật ký `audit_log.push(...)` | **`.inspect(f)`** — thực thi quan sát bên đường ray trên rồi trả nguyên giá trị đi tiếp |
| **4. Hàm có thể hoảng loạn (*Panicking*)** | `A -> B` (có `unwrap`/`panic!`) | Hàm thư viện cũ hoặc chia `0` | Bọc ranh giới bằng kiểm tra tiền điều kiện trả `Result`, hoặc ở ranh giới hệ thống dùng `std::panic::catch_unwind` + `.map_err(...)` |

Ngoài bốn công cụ trên đường ray thành công, đường ray thất bại phía dưới sở hữu hai thiết bị điều khiển đối xứng cực kỳ quan trọng:
- **`.map_err(f)`**: Hoạt động giống hệt `.map(f)` nhưng chạy **trên ray dưới** (`E1 -> E2`), dùng để nâng cấp lỗi kỹ thuật cấp thấp (như `String` hay `ParseIntError`) lên lỗi nghiệp vụ tầng trên (như `ConfigError::InvalidPort`). Đây chính là khía cạnh thứ hai của **Hàm tử hai ngôi (*Bifunctor*)** mà bạn sẽ khái quát hóa ở [Chương 19](./chuong_19.md).
- **`.or_else(f)`**: Đóng vai trò **ghi cứu hộ** bẻ ngược đoàn tàu từ ray thất bại quay trở lại ray thành công (`E -> Result<A, E2>`), chẳng hạn khi phân tích giá trị cổng bị lỗi định dạng thì chuyển sang dùng cổng dự phòng `8080`, nhưng nếu thiếu hoàn toàn khóa cấu hình bắt buộc (`MissingPortKey`) thì vẫn giữ nguyên ở ray lỗi!

Sơ đồ dưới đây theo dõi chính xác trạng thái di chuyển trên từng đoạn ray của hàm `profile::load_endpoint_config(raw, audit_log)` trong `code/ch17/src/main.rs` qua ba đầu vào tiêu biểu:

```text
TRẠNG THÁI CHẠY TRÊN ĐƯỜNG RAY ĐÔI: `profile::load_endpoint_config(raw, audit_log)`

  Đầu vào          read_port_value    .map(trim)   .and_then(parse_port)   .inspect(...)   .map_err(...)     .or_else(phục hồi)
  ───────          ───────────────    ──────────   ─────────────────────   ─────────────   ─────────────     ──────────────────
  (1) "port= 8443 " ──► Ok(" 8443 ") ──► Ok("8443") ──► Ok(8443) ──────────► [log: 8443] ──► (bỏ qua) ──────► (bỏ qua) ──► Ok(8443, fallback=false)

  (2) "port=0"      ──► Ok("0") ───────► Ok("0") ────┐
                                                     ▼ (bẻ ghi lỗi: "cổng > 0")
                                                    Err(...) ──────────────► (bỏ qua) ────► Err(InvalidPort) ─► [log: 8080] ─► Ok(8080, fallback=true)

  (3) "host=x"      ──► Err("thiếu khóa port") ─────────────────────────────────────────────────────────────► Err(MissingPortKey) ──► Err(MissingPortKey)
                        (đoàn tàu xuống ray dưới ngay từ bước 1: BỎ QUA trim, parse_port, inspect!)
```

Quan sát luồng `(2)` và `(3)` giúp lý giải một quy luật cốt lõi của ROP: **tính ngắn mạch lan truyền đến tận bước xử lý lỗi phù hợp tiếp theo**. Ở luồng `(3)`, khi `read_port_value` trả `Err`, cả `trim`, `parse_port` và `inspect` đều không được gọi; chỉ `map_err` (chuyển thành `MissingPortKey`) và `or_else` (kiểm tra khớp nhánh rồi quyết định trả tiếp `Err(MissingPortKey)`) mới nhận quyền kiểm soát. Khác với câu lệnh `try/catch` ẩn luồng nhảy trong Python/Java hay toán tử `?` vốn luôn thoát hàm ngay lập tức khi gặp lỗi, chuỗi combinators cho phép bạn **chuyển đổi, quan sát và phục hồi cục bộ ngay giữa đường ống** trên một biểu thức phẳng duy nhất.

Cũng cần nhận diện rõ **ranh giới của chuỗi `Result` tuyến tính**: mọi chuỗi `.and_then()` hay toán tử `?` đều mang bản chất **dừng ở lỗi đầu tiên (*fail-fast*)** (đặc trưng của *Đơn nguyên — Monad*). Khi kiểm tra toàn bộ biểu mẫu đăng ký tài khoản hoặc kiểm toán nhiều quy tắc độc lập cùng lúc, đôi khi bạn muốn báo cho người dùng **tất cả các trường sai trong một lần** thay vì bắt họ sửa từng trường qua năm lần bấm gửi. Đó là lý do `PolicyRegistry` tách riêng hai hàm `check_fail_fast` và `check_all` — và đó cũng là động cơ mở ra cấu trúc *Hàm tử áp dụng (Applicative Functor)* kết hợp với *Vị nhóm (Monoid)* tích lũy danh sách lỗi ở [Chương 18](./chuong_18.md) và [Chương 19](./chuong_19.md).

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Giả sử ta chạy hàm `profile::load_endpoint_config(raw, &mut audit_log)` trên lần lượt ba chuỗi đầu vào sau. Hãy dự đoán **giá trị trả về** và **nội dung chính xác của `audit_log`** cho từng trường hợp:

1. `raw = "port=abc"`
2. `raw = "port= 9090 "`
3. `raw = "timeout=30"`

- **Phân tích**:
  - **Trường hợp 1 (`"port=abc"`)**: `read_port_value` trả `Ok("abc")`, `.map(trim)` giữ `Ok("abc")`, nhưng `parse_port` thất bại và bẻ ghi sang `Err("invalid digit found in string")`. Vì đã ở ray dưới, bước `.inspect(...)` bị bỏ qua (không ghi `"Cổng hợp lệ"`!). Sau đó `.map_err` đổi sang `ConfigError::InvalidPort(...)`, và `.or_else` bắt đúng nhánh `InvalidPort` để ghi một dòng `"Dự phòng cổng 8080 thay cho lỗi (...)"` vào `audit_log` rồi trả về `Ok(EndpointConfig { port: 8080, used_fallback: true })`.
  - **Trường hợp 2 (`"port= 9090 "`)**: Đi trọn vẹn ray trên, `.inspect` ghi đúng một dòng `"Cổng hợp lệ: 9090"` vào `audit_log`, bỏ qua `.map_err` và `.or_else`, trả về `Ok(EndpointConfig { port: 9090, used_fallback: false })`.
  - **Trường hợp 3 (`"timeout=30"`)**: `read_port_value` bẻ ghi ngay từ đầu với `Err("thiếu khóa port")`. `audit_log` **hoàn toàn rỗng (`[]`)** vì không bước `.inspect` hay nhánh phục hồi `InvalidPort` nào chạy; `.map_err` đổi thành `ConfigError::MissingPortKey` và `.or_else` trả nguyên `Err(ConfigError::MissingPortKey)`.
</details>

---

### 6. Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

Bảng dưới đây đối chiếu trực diện kiến trúc Hàm bậc cao và Mẫu thiết kế lập trình hàm của **Rust 2024** với **C/C++** và nhóm ngôn ngữ dùng bộ thu gom rác (**Python / JavaScript / Go**):

| Khía cạnh thiết kế | `C / C++` | `Python / JavaScript / Go` | `Rust 2024` |
|---|---|---|---|
| **Truyền hàm làm tham số** | C: con trỏ hàm + `void*` mất an toàn kiểu. C++: template `F` (khó đọc lỗi) hoặc `std::function` (chi phí vtable + Heap khi vượt SBO) | JS/Python: truyền đối tượng hàm cấp Heap; Go: `func(...)` cấp Heap khi bắt giữ biến cục bộ | **`F: Fn*` / `impl Fn*`** đơn hình hóa không chi phí; **`fn(...)`** `8` byte chỉ cho hàm không bắt giữ |
| **Trả về hàm từ Factory** | C không hỗ trợ closure; C++ trả `auto` lambda dễ dính dangling `[&]`, hoặc phải bọc `std::function` | Closure tự động đẩy biến bắt giữ lên Heap nhờ GC; kéo theo áp lực bộ nhớ và độ trễ gom rác | **`-> impl Fn + use<...>`** (tĩnh trên Stack, kiểm chứng vòng đời) hoặc **`Box<dyn Fn>`** (động có chủ đích) |
| **Mẫu Decorator / Strategy / Middleware** | OOP kế thừa + con trỏ ảo (`virtual`) tốn cấp phát Heap và phân mảnh cache | Lớp bọc động (Python `@decorator` hàm bọc runtime, JS/Go hàm lồng cấp Heap) | **HOF bọc `FnOnce`/`FnMut`** không cần lớp thừa kế; **`Vec<Box<dyn Fn>>`** khi cần trộn chiến lược dị chủng |
| **Đường ống lỗi & Giá trị vắng** | C: `goto cleanup` dễ sai; C++: ngoại lệ ẩn luồng thoát hoặc `std::expected` (C++23) | Python `try/except`, JS `?.` / `Promise.then`, Go `if err != nil` lặp đi lặp lại theo kiểu kim tự tháp | **`Option`/`Result` combinators + `?` + ROP**: ngắn mạch phẳng phiu, an toàn kiểu tuyệt đối |
| **Độ tin cậy vòng đời & Đa luồng** | C/C++ tự chịu trách nhiệm tuổi thọ tham chiếu; sai sót dẫn tới *Use-After-Free* / *data race* | GC giữ vùng nhớ sống trên Heap, nhưng dễ đột biến trạng thái chia sẻ ngầm qua closure | **Borrow Checker + HRTB + `Send`/`Sync`**: chặn dangling & race conditions ngay lúc biên dịch |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Đánh giá háo hức giá trị lỗi hoặc dự phòng (`ok_or` / `unwrap_or` với biểu thức tốn kém)**:
   - ❌ **Đối mẫu**: Viết `opt.ok_or(format!("Thiếu dữ liệu cho {field}"))` hoặc `cache.get(key).unwrap_or(fetch_from_disk(key))`. Vì đối số được tính trước khi gọi hàm, Rust thực thi cấp phát chuỗi hay truy vấn đĩa ở **mọi lần chạy** dù giá trị là `Some(...)`.
   - ✅ **Chuẩn mực**: Dùng **`.ok_or_else(|| ...)`**, **`.unwrap_or_else(|| ...)`** và **`.or_else(|e| ...)`** nhận closure `FnOnce` hễ biểu thức nhánh lỗi cần cấp phát `String`, `format!`, hay gọi hàm tốn chi phí. Chỉ dùng biến thể không có `_else` cho hằng số đơn giản hoặc `enum` không cấp phát.
2. **Dùng `Box<dyn Fn>` mặc định hoặc `fn(...)` cứng nhắc cho mọi API hàm bậc cao**:
   - ❌ **Đối mẫu**: Định nghĩa `pub fn apply_rule(s: &str, rule: fn(&str) -> bool)` (chặn đứng mọi closure bắt giữ ngưỡng cấu hình từ ngoài) hoặc `pub fn apply_rule(s: &str, rule: Box<dyn Fn(&str) -> bool>)` (bắt người gọi cấp phát Heap và mất khả năng nội tuyến dù chỉ có một quy tắc cố định).
   - ✅ **Chuẩn mực**: Luôn mặc định **`impl Fn(...)`** hoặc **`<F: Fn*(...)>`** cho tham số và giá trị trả về đơn nhất (kèm `+ use<...>` rõ ràng ở Rust 2024 khi nhận tham chiếu đầu vào); chỉ chọn **`Box<dyn Fn(...)>`** khi hàm xưởng trả về hai kiểu closure khác nhau qua `if/else` (`make_case_converter`) hoặc khi lưu tập hợp dị chủng (`PolicyRegistry`), và chỉ dùng `fn(...)` tại ranh giới FFI hoặc bảng hàm đồng nhất siêu gọn.
3. **Giữ "Kim tự tháp tử thần" `match` lồng nhau hoặc phá vỡ tính toàn phần bằng `.unwrap()`**:
   - ❌ **Đối mẫu**: Lồng 4–5 tầng `match` / `if let` để kiểm tra lần lượt khoảng trắng, rỗng, phân tích số và miền giá trị, hoặc viết `.map(|s| s.parse::<u32>()).filter(Result::is_ok).map(Result::unwrap)` để ghép đường ống.
   - ✅ **Chuẩn mực**: Phẳng hóa toàn bộ chuỗi bằng **`.as_deref()`**, **`.map()`**, **`.filter()`**, **`.and_then()`**, **`.map_err()`**, **`.or_else()`** và **toán tử `?`** theo mô hình hai đường ray, triệt tiêu `unwrap()` hoàn toàn khỏi đường chạy nghiệp vụ.
4. **Siết quá chặt ràng buộc `Fn` khi `FnOnce` / `FnMut` là đủ, hoặc quên tách lõi thuần túy khỏi vỏ đo lường**:
   - ❌ **Đối mẫu**: Đòi `action: impl Fn() -> T` cho một *wrapper* chỉ gọi `action()` đúng một lần (cấm người gọi di chuyển `String` sở hữu ra khỏi closure), hoặc nhét `Instant::now()` và `println!` trực tiếp vào bên trong hàm xác thực nghiệp vụ thuần túy làm hỏng khả năng kiểm thử tất định.
   - ✅ **Chuẩn mực**: Áp dụng nguyên tắc đối xứng của [Chương 15](./chuong_15.md) (`FnOnce` cho gọi 1 lần như `measure_exec_time`/`with_fallback`, `FnMut` cho vòng lặp như `with_retry`, `Fn` cho gọi lặp bất biến/chia sẻ), đồng thời giữ đo lường thời gian ở vỏ bọc ngoài cùng (*Imperative Shell*) và dùng `with_audit_trail` cho kiểm toán tất định ở lõi.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Hãy tự chạy tuần tự 5 thí nghiệm độc lập dưới đây để kiểm chứng từng cơ chế từ phân biệt `fn` vs `impl Fn` vs `Box<dyn Fn>`, quy tắc `use<...>` Rust 2024, các mẫu thiết kế FP cho tới Lập trình Hai đường ray hoàn chỉnh trước khi đọc phần giải phẫu crate `ch17`.

### Thí nghiệm 1: Mục hàm (`0 B`) vs Con trỏ hàm (`8 B`) vs Closure bắt giữ (`impl Fn`) & HRTB ngầm định

```rust
use std::mem::{size_of, size_of_val};

fn doubled(x: i32) -> i32 {
    x * 2
}

// Chỉ nhận mục hàm hoặc closure KHÔNG bắt giữ biến ngoài
fn apply_fn(pointer: fn(i32) -> i32, value: i32) -> i32 {
    pointer(value)
}

// Nhận CẢ fn, closure không bắt giữ lẫn closure bắt giữ môi trường
fn apply_generic<F: Fn(i32) -> i32>(action: F, value: i32) -> i32 {
    action(value)
}

// HRTB ngầm định `for<'a> Fn(&'a str) -> bool` cho phép mượn chuỗi cục bộ tạm thời
fn check_trimmed<F>(raw: &str, pred: F) -> bool
where
    F: Fn(&str) -> bool,
{
    let local_trimmed = raw.trim();
    pred(local_trimmed)
}

fn main() {
    let fn_item = doubled;
    let fn_ptr: fn(i32) -> i32 = doubled;
    let stateless = |x: i32| x + 10;
    let factor = 3i32;
    let stateful = |x: i32| x * factor;

    assert_eq!(size_of_val(&fn_item), 0); // Function Item là ZST 0 byte
    assert_eq!(size_of_val(&fn_ptr), size_of::<usize>()); // 8 byte trên 64-bit
    assert_eq!(size_of_val(&stateful), size_of::<&i32>()); // Mượn &factor = 8 byte

    assert_eq!(apply_fn(doubled, 5), 10);
    assert_eq!(apply_fn(stateless, 5), 15); // Closure không bắt giữ ép sang fn
    assert_eq!(apply_generic(stateful, 5), 15);
    assert!(check_trimmed("  rust_2024  ", |s| s.starts_with("rust")));
    println!("Thí nghiệm 1 hoàn tất: ZST=0B, fn={}B!", size_of_val(&fn_ptr));
}
```

### Thí nghiệm 2: Xưởng Tĩnh `-> impl Fn` + Quy tắc `use<>` Rust 2024 vs Xưởng Động `-> Box<dyn Fn>` (`16 B`)

```rust
use std::mem::{size_of, size_of_val};

fn make_multiplier(factor: i32) -> impl Fn(i32) -> i32 {
    move |x| x * factor
}

// Trong Rust 2024, `+ use<>` cắt ràng buộc vòng đời khỏi `prefix: &str` vì đã clone sở hữu
fn make_owned_prefix(prefix: &str) -> impl Fn(&str) -> bool + use<> {
    let owned = prefix.to_string();
    move |s| s.starts_with(&owned)
}

// Hai nhánh if/else sinh ra 2 kiểu closure ẩn danh khác nhau -> buộc dùng Box<dyn Fn>
fn make_converter(uppercase: bool) -> Box<dyn Fn(&str) -> String> {
    if uppercase {
        Box::new(|s| s.to_uppercase())
    } else {
        Box::new(|s| s.to_lowercase())
    }
}

fn main() {
    let times_five = make_multiplier(5);
    assert_eq!(size_of_val(&times_five), size_of::<i32>()); // Chỉ 4 byte trên Stack!
    assert_eq!(times_five(8), 40);

    let has_vn = {
        let temp_prefix = String::from("vn_");
        make_owned_prefix(&temp_prefix)
    }; // `temp_prefix` đã bị hủy, nhưng `has_vn` vẫn hợp lệ nhờ `+ use<>`!
    assert!(has_vn("vn_hanoi"));

    let upper = make_converter(true);
    let lower = make_converter(false);
    assert_eq!(size_of_val(&upper), 2 * size_of::<usize>()); // Fat pointer 16 byte trên 64-bit
    assert_eq!(upper("Rust"), "RUST");
    assert_eq!(lower("Rust"), "rust");
    println!("Thí nghiệm 2 hoàn tất: tĩnh={}B, động={}B!", size_of_val(&times_five), size_of_val(&upper));
}
```

### Thí nghiệm 3: Mẫu Thiết kế FP — Decorator (`with_retry`), Strategy (`compose_predicates`) & `Vec<Box<dyn Fn>>`

```rust
fn compose_predicates<A, B>(first: A, second: B) -> impl Fn(&str) -> bool
where
    A: Fn(&str) -> bool,
    B: Fn(&str) -> bool,
{
    move |s| first(s) && second(s)
}

fn with_retry<Op, T, E>(max_attempts: usize, mut op: Op) -> Result<T, E>
where
    Op: FnMut(usize) -> Result<T, E>,
{
    assert!(max_attempts > 0);
    let mut last_err = None;
    for attempt in 1..=max_attempts {
        match op(attempt) {
            Ok(val) => return Ok(val),
            Err(err) => last_err = Some(err),
        }
    }
    Err(last_err.unwrap())
}

fn main() {
    // 1. Strategy tĩnh kết hợp
    let min_len = 4usize;
    let is_valid = compose_predicates(
        move |s| s.chars().count() >= min_len,
        |s| !s.contains(' '),
    );
    assert!(is_valid("an_le"));
    assert!(!is_valid("an le"));

    // 2. Sổ quy tắc dị chủng động (ngắn mạch với try_for_each)
    let forbidden = "admin";
    let rules: Vec<Box<dyn Fn(&str) -> Result<(), &'static str>>> = vec![
        Box::new(|s| if s.len() >= 4 { Ok(()) } else { Err("quá ngắn") }),
        Box::new(move |s| if !s.contains(forbidden) { Ok(()) } else { Err("chứa từ cấm") }),
    ];
    let check_all_fast = |s: &str| rules.iter().try_for_each(|r| r(s));
    assert_eq!(check_all_fast("ad"), Err("quá ngắn"));
    assert_eq!(check_all_fast("super_admin"), Err("chứa từ cấm"));
    assert_eq!(check_all_fast("nguyen_an"), Ok(()));

    // 3. Decorator thử lại dùng FnMut
    let mut log = Vec::new();
    let res = with_retry(3, |n| {
        log.push(n);
        if n < 2 { Err("bận") } else { Ok("XONG") }
    });
    assert_eq!(res, Ok("XONG"));
    assert_eq!(log, vec![1, 2]);
    println!("Thí nghiệm 3 hoàn tất: thử lại qua các lượt {:?} -> {:?}", log, res);
}
```

### Thí nghiệm 4: Phá vỡ Kim tự tháp Tử thần & Đẳng thức `map + flatten == and_then`

```rust
fn parse_age_idiomatic(input: Option<&str>) -> Option<u32> {
    input
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .and_then(|s| s.parse::<u32>().ok())
        .filter(|&age| age >= 18)
}

fn main() {
    assert_eq!(parse_age_idiomatic(Some(" 22 ")), Some(22));
    assert_eq!(parse_age_idiomatic(Some(" 15 ")), None);
    assert_eq!(parse_age_idiomatic(Some("   ")), None);
    assert_eq!(parse_age_idiomatic(Some("abc")), None);
    assert_eq!(parse_age_idiomatic(None), None);

    // Chứng minh trực tiếp: `map` trả Option sinh Option<Option<T>>, `flatten` thu lại như `and_then`
    let sample = Some(" 42 ");
    let nested: Option<Option<u32>> = sample.map(|s| s.trim().parse::<u32>().ok());
    let flat: Option<u32> = sample.and_then(|s| s.trim().parse::<u32>().ok());
    assert_eq!(nested.flatten(), flat);
    assert_eq!(flat, Some(42));
    println!("Thí nghiệm 4 hoàn tất: parse_age={:?}", flat);
}
```

### Thí nghiệm 5: Đường ray Đôi ROP đầy đủ (`and_then`, `map`, `inspect`, `map_err`, `or_else`) & `ok_or_else` Lười biếng

```rust
#[derive(Debug, PartialEq)]
enum ConfigError {
    MissingKey,
    BadPort(String),
}

fn read_port(raw: &str) -> Result<String, String> {
    raw.strip_prefix("port=")
        .map(str::to_string)
        .ok_or_else(|| String::from("thiếu khóa port"))
}

fn parse_port_nonzero(s: &str) -> Result<u16, String> {
    let p = s.parse::<u16>().map_err(|e| e.to_string())?;
    if p == 0 { Err(String::from("cổng bằng 0")) } else { Ok(p) }
}

fn handle_config(raw: &str, log: &mut Vec<String>) -> Result<u16, ConfigError> {
    read_port(raw)
        .map(|s| s.trim().to_string())                   // One-track: A -> B
        .and_then(|s| parse_port_nonzero(&s))            // Switch: A -> Result<B, E>
        .inspect(|p| log.push(format!("Cổng hợp lệ: {p}"))) // Dead-end: &A -> ()
        .map_err(|e| {                                   // Bifunctor: E1 -> E2
            if e.contains("thiếu") { ConfigError::MissingKey } else { ConfigError::BadPort(e) }
        })
        .or_else(|err| match err {                       // Phục hồi chọn lọc trên ray lỗi
            ConfigError::BadPort(_) => {
                log.push(String::from("Phục hồi cổng 8080"));
                Ok(8080)
            }
            ConfigError::MissingKey => Err(err),
        })
}

fn main() {
    let mut logs = Vec::new();
    assert_eq!(handle_config("port= 9000 ", &mut logs), Ok(9000));
    assert_eq!(handle_config("port=0", &mut logs), Ok(8080));
    assert_eq!(handle_config("host=db", &mut logs), Err(ConfigError::MissingKey));
    assert_eq!(logs, vec!["Cổng hợp lệ: 9000", "Phục hồi cổng 8080"]);

    // Kiểm chứng tính lười biếng của ok_or_else
    let mut err_constructed = false;
    let ok = Some(10).ok_or_else(|| {
        err_constructed = true;
        "không bao giờ chạy"
    });
    assert_eq!(ok, Ok(10));
    assert!(!err_constructed);
    println!("Thí nghiệm 5 hoàn tất: ROP logs={logs:?}");
}
```

> **Mã nguồn chuẩn thực hành đầy đủ ([`code/ch17/src/main.rs`](./code/ch17/src/main.rs))**: Dự án thuần `std` theo chuẩn Rust 2024, khóa chặt an toàn bộ nhớ với `#![forbid(unsafe_code)]`, `0` `#[allow(dead_code)]`, tổ chức gọn thành ba mô-đun `factories`, `profile` và `decorators` kèm **24 unit tests** tất định ngoại tuyến. Chạy `cd code && cargo run -p ch17` và `cd code && cargo test -p ch17` để kiểm chứng toàn bộ.

### Giải phẫu Kiến trúc Crate `ch17` & Bất biến Cần Kiểm chứng

Crate `code/ch17/src/main.rs` tái cấu trúc bài toán xác thực hồ sơ người dùng và điều phối đường ống cấu hình thành một hệ thống mô-đun hoàn chỉnh gồm ba phần liên kết qua `pub use`:

1. **Mô-đun `factories` (Con trỏ `fn`, Nhà máy Tĩnh/Động, `use<...>` Rust 2024 & `PolicyRegistry`)**:
   - Đối chiếu trực tiếp `apply_fn_ptr` (`fn(i32) -> i32`) với `apply_generic<F: Fn(i32) -> i32>` và đo kích thước ABI thực tế (`0 B` ZST vs `8 B` con trỏ hàm vs `16 B` con trỏ béo `Box<dyn Fn>`) (`test_01`, `test_02`).
   - Cụ thể hóa bốn hàm xưởng tĩnh (`make_multiplier`, `make_length_checker` đếm theo `.chars().count()` đúng với ký tự tiếng Việt có dấu thay vì `.len()` đếm byte, `make_banned_word_filter` không phân biệt hoa thường, `make_prefix_checker` dùng `+ use<'a>` và `make_owned_prefix_checker` dùng `+ use<>` của Rust 2024), cùng xưởng động `make_case_converter` trả `Box<dyn Fn>` và bộ tổ hợp vị từ `compose_predicates`, `negate_predicate` (`test_03`..`test_08`).
   - `PolicyRule` và `PolicyRegistry` đóng gói các quy tắc dị chủng vào `Vec`, tách biệt rõ chế độ ngắn mạch `check_fail_fast` (`try_for_each`) với chế độ gom toàn bộ lỗi `check_all` (`filter_map`) — được kiểm chứng bằng bộ đếm gián điệp `Cell` chứng minh quy tắc thứ hai không hề chạy khi quy tắc thứ nhất đã lỗi (`test_09`, `test_10`).
2. **Mô-đun `profile` (Đường ống Combinators & Lập trình Hai đường ray ROP)**:
   - Bảo toàn cặp dữ liệu `RawProfile` / `ValidProfile` cùng hàm `parse_age` và `validate_profile` dùng `.as_deref()`, `.map()`, `.filter()`, `.and_then()`, `.ok_or(...)` và toán tử `?` để loại bỏ kim tự tháp lồng nhau (`test_11`..`test_14`), đồng thời đặt sẵn bàn đạp nâng cấp cho `Newtype` và `Email::parse` ở [Chương 20](./chuong_20.md).
   - Bổ sung `validate_profile_strict` với kiểu lỗi có cấu trúc `ProfileError` (`Display` + `std::error::Error`) phối hợp trực tiếp với `PolicyRegistry` (`test_15`, `test_16`).
   - `ConfigError`, `EndpointConfig`, `read_port_value`, `parse_port` và `load_endpoint_config` hiện thực hóa toàn bộ mô hình ROP 5 bước (`map`, `and_then`, `inspect`, `map_err`, `or_else`) với phục hồi chọn lọc và ghi dấu kiểm toán tất định (`test_17`, `test_18`, `test_24`).
3. **Mô-đun `decorators` (Decorator, Middleware, Retry & Fallback Lười biếng)**:
   - Duy trì hàm `measure_exec_time` ở lớp vỏ mệnh lệnh (đã được tham chiếu làm mẫu đo thời gian *middleware* tại [Chương 61](./chuong_61.md)) bảo toàn quyền sở hữu kiểu trả về `T` từ `FnOnce` (`test_19`).
   - Cung cấp ba hàm bậc cao tất định hoàn toàn ngoại tuyến: `with_audit_trail` ghi nhận `AuditEntry` chuẩn hóa (`test_20`), `with_retry` truyền chỉ số lượt thử `1..=max_attempts` vào `FnMut` và trả `RetryError::ZeroAttempts` / `Exhausted` không hoảng loạn (`test_21`), `with_fallback` trì hoãn thực thi nhánh dự phòng chỉ khi thất bại (`test_22`), và `apply_with_hooks` mô phỏng vòng đời `before(&req)` → `handler(req)` → `after(&res)` kiểm chứng thứ tự bằng `RefCell` (`test_23`).

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Khi xây dựng hàm bậc cao, nhà máy closure và đường ống combinators theo chuẩn Rust 2024, đây là năm mã lỗi kinh điển nhất từ `rustc`:

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục nhanh |
|---|---|---|---|
| **E0308** | `` `if` and `else` have incompatible types `` / `expected fn pointer, found closure` / `expected enum Option<_>` | (1) Hai nhánh `if/else` trả về hai closure có bắt giữ biến môi trường (mỗi closure là một kiểu ẩn danh riêng); (2) Truyền closure có bắt giữ biến vào nơi đòi con trỏ `fn(...)`; (3) Trả giá trị trần bên trong `.and_then(...)` thay vì `Option`/`Result`. | Bọc các nhánh vào `Box::new(...)` cùng kiểu `Box<dyn Fn(...)>`; đổi `fn(...)` thành `impl Fn(...)`; dùng `.map()` cho giá trị trần hoặc bọc `Some(...)`/`Ok(...)` trong `.and_then()`. |
| **E0746** (kèm **E0277**) | `return type cannot be a trait object without pointer indirection` | Khai báo kiểu trả về trực tiếp là `dyn Fn(...)` không có kích thước biết trước lúc biên dịch (`!Sized`). | Đổi sang `impl Fn(...)` nếu chỉ có một kiểu closure cụ thể, hoặc bọc qua con trỏ thông minh `Box<dyn Fn(...)>`. |
| **E0562** (kèm **E0658**) | `` `impl Trait` is not allowed in field types `` | Cố đặt `impl Fn(...)` làm kiểu cho trường dữ liệu của `struct`, biến `let` hay phần tử của `Vec` (trên Rust ổn định, `impl Trait` chỉ dùng ở tham số và kiểu trả về hàm/phương thức; trong `type F = impl ...` sẽ gặp **E0658**). | Dùng tham số tổng quát `<F: Fn(...)>` trên `struct`, hoặc dùng `Box<dyn Fn(...)>` khi cần chứa nhiều closure khác kiểu. |
| **E0597** | `` `tmp` does not live long enough `` (kèm ghi chú Rust 2024 RPIT capture) | Trong **Rust 2024**, hàm trả về `-> impl Fn(...)` mặc định bắt giữ toàn bộ vòng đời tham số đầu vào; nếu closure trả về đã sở hữu bản sao (`to_string()`) nhưng quên ghi `+ use<>`, biến tạm truyền vào không sống qua khối lệnh sẽ bị chặn. | Thêm **`+ use<>`** nếu closure trả về hoàn toàn độc lập với tham số đầu vào, hoặc **`+ use<'a>`** nếu thực sự mượn `'a`. |
| **E0525** | `expected a closure that implements the 'Fn' trait, but this closure only implements 'FnMut'` (hoặc `'FnOnce'`) | Hàm bậc cao yêu cầu `F: Fn(...)` nhưng closure truyền vào lại sửa biến môi trường (`FnMut`) hoặc di chuyển/tiêu thụ nó (`FnOnce`). | Nới lỏng chữ ký hàm nhận về `F: FnMut(...)` hoặc `F: FnOnce(...)` tùy số lần gọi tối đa, hoặc bỏ hành vi sửa/tiêu thụ khỏi thân closure. |

### Chẩn đoán Thực tế từ `rustc --edition 2024`: Bất đồng kiểu `E0308`, `E0746`, `E0562` & Bắt giữ Vòng đời `E0597`

Đoạn mã minh họa dưới đây gộp bốn lỗi phổ biến nhất khi viết hàm xưởng và hàm bậc cao (đánh dấu `rust,ignore` để không cản quá trình biên dịch tự động):

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (minh họa trực tiếp E0562, E0746, E0308 và E0597):
fn broken_if_else(cond: bool, step: i32) {
    let _f = if cond {
        move |x: i32| x + step
    } else {
        move |x: i32| x * step
    };
}

fn broken_dyn_return() -> dyn Fn(i32) -> i32 {
    |x| x + 1
}

struct BrokenField {
    handler: impl Fn(i32) -> i32,
}

fn make_rpit_default_capture(prefix: &str) -> impl Fn(&str) -> bool {
    let owned = prefix.to_string();
    move |s| s.starts_with(&owned)
}

fn trigger_rpit_capture() {
    let f = {
        let tmp = String::from("vn_");
        make_rpit_default_capture(&tmp)
    };
    let _ = f("vn_rust");
}
```

Đầu ra chẩn đoán nguyên bản khi chạy `rustc --edition 2024`:

```text
error[E0562]: `impl Trait` is not allowed in field types
  --> src/main.rs:14:14
   |
14 |     handler: impl Fn(i32) -> i32,
   |              ^^^^^^^^^^^^^^^^^^^
   |
   = note: `impl Trait` is only allowed in arguments and return types of functions and methods

error[E0746]: return type cannot be a trait object without pointer indirection
  --> src/main.rs:9:27
   |
 9 | fn broken_dyn_return() -> dyn Fn(i32) -> i32 {
   |                           ^^^^^^^^^^^^^^^^^^ doesn't have a size known at compile-time
   |
help: consider returning an `impl Trait` instead of a `dyn Trait`
   |
 9 - fn broken_dyn_return() -> dyn Fn(i32) -> i32 {
 9 + fn broken_dyn_return() -> impl Fn(i32) -> i32 {
   |
help: alternatively, box the return type, and wrap all of the returned values in `Box::new`
   |
 9 ~ fn broken_dyn_return() -> Box<dyn Fn(i32) -> i32> {
10 ~     Box::new(|x| x + 1)
   |

error[E0308]: `if` and `else` have incompatible types
 --> src/main.rs:5:9
  |
2 |       let _f = if cond {
  |  ______________-
3 | |         move |x: i32| x + step
  | |         ---------------------- the expected closure
4 | |     } else {
5 | |         move |x: i32| x * step
  | |         ^^^^^^^^^^^^^^^^^^^^^^ expected closure, found a different closure
6 | |     };
  | |_____- `if` and `else` have incompatible types
  |
  = note: no two closures, even if identical, have the same type
  = help: consider boxing your closure and/or using it as a trait object

error[E0597]: `tmp` does not live long enough
  --> src/main.rs:25:35
   |
23 |     let f = {
   |         - borrow later stored here
24 |         let tmp = String::from("vn_");
   |             --- binding `tmp` declared here
25 |         make_rpit_default_capture(&tmp)
   |                                   ^^^^ borrowed value does not live long enough
26 |     };
   |     - `tmp` dropped here while still borrowed
   |
note: this call may capture more lifetimes than intended, because Rust 2024 has adjusted the `impl Trait` lifetime capture rules
  --> src/main.rs:25:9
   |
25 |         make_rpit_default_capture(&tmp)
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
help: use the precise capturing `use<...>` syntax to make the captures explicit
   |
17 | fn make_rpit_default_capture(prefix: &str) -> impl Fn(&str) -> bool + use<> {
   |                                                                     +++++++
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ
1. **Ba cấp độ biểu diễn hàm**: Mục hàm (`0` byte ZST) và con trỏ hàm `fn(...)` (`8` byte) không thể bắt giữ biến môi trường; ngược lại `F: Fn*` / `impl Fn*` (tự động mang HRTB `for<'a>` cho tham chiếu đầu vào) nhận được cả hàm thuần lẫn closure bắt giữ ngữ cảnh.
2. **Xưởng tĩnh `-> impl Fn + use<...>` vs Xưởng động `-> Box<dyn Fn>`**: Luôn ưu tiên `impl Fn` không cấp phát Heap cho một closure cụ thể, khai báo rõ `+ use<>` hoặc `+ use<'a>` theo quy tắc bắt giữ vòng đời của Rust 2024; chỉ chuyển sang `Box<dyn Fn>` (`16` byte con trỏ béo + vtable) khi rẽ nhánh trả nhiều closure khác kiểu hoặc lưu tập hợp dị chủng.
3. **Thay thế tầng kế thừa OOP bằng Mẫu thiết kế FP**: *Factory* trả về closure cấu hình sẵn, *Strategy* truyền hành vi tĩnh hoặc qua `PolicyRegistry`, còn *Decorator / Middleware* bọc `before` / `handler` / `after`, thử lại `FnMut`, và dự phòng `FnOnce` ở lớp vỏ ngoài cùng mà không đụng chạm lõi nghiệp vụ.
4. **Phá vỡ Kim tự tháp Tử thần**: Thay `match`/`if let` lồng nhau bằng chuỗi phẳng `.as_deref()`, `.map()`, `.filter()`, `.and_then()`, `.flatten()` và `?`; nhớ quy tắc *giá trị trần dùng `map`, hộp mới dùng `and_then`* và luôn ưu tiên `.ok_or_else()` / `.unwrap_or_else()` khi tạo giá trị dự phòng tốn chi phí.
5. **Lập trình Hai đường ray (ROP)**: Phân biệt bốn hình dạng hàm (ghi tàu `and_then`, một ray `map`, cụt `inspect`, chuyển đổi/phục hồi lỗi `map_err` & `or_else`) để mọi đường ống tự động ngắn mạch an toàn và tạo tiền đề cho đại số ở [Chương 18](./chuong_18.md), Đơn nguyên ở [Chương 19](./chuong_19.md) và Newtype ở [Chương 20](./chuong_20.md).

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Xưởng Vị từ `-> impl Fn` & Đường ống `Option` Combinators)**:
   Viết hàm xưởng `make_range_predicate(min: i32, max: i32) -> impl Fn(i32) -> bool` và hàm bậc cao `parse_valid_score(raw: Option<&str>, check: &impl Fn(i32) -> bool) -> Option<i32>`. Dùng chuỗi combinators phẳng (không dùng `match` hay `if let`) để cắt khoảng trắng, lọc chuỗi không rỗng, phân tích `i32` và kiểm tra bằng `check`, sau đó thử nghiệm với các biên hợp lệ, rỗng, chữ rác và ngoài khoảng `0..=100`.
2. **Bài tập 2 (Trung bình — Middleware `run_guarded` với ROP `.or_else()` & Chuỗi `StagePipeline` dị chủng)**:
   - Viết hàm bậc cao `run_guarded<T, E>(before: impl FnOnce(), action: impl FnOnce() -> Result<T, E>, recover: impl FnOnce(E) -> Result<T, E>) -> Result<T, E>` thực thi `before()`, chạy `action()`, và phục hồi lười biếng bằng `.or_else(recover)` khi có lỗi.
   - Xây dựng cấu trúc `StagePipeline` lưu `Vec<Box<dyn Fn(&str) -> Result<(), &'static str>>>` cùng hai phương thức `push<F: Fn(&str) -> Result<(), &'static str> + 'static>(&mut self, stage: F)` và `execute(&self, payload: &str) -> Result<(), &'static str>` chạy ngắn mạch bằng `.try_for_each(...)`.
3. **Bài tập 3 (Nâng cao — Tích hợp API `ch17`: Mô-đun `onboarding_pipeline`)**:
   Tạo một mô-đun `mod onboarding_pipeline` tích hợp trực tiếp với `factories` (`make_length_checker`, `make_banned_word_filter`, `make_owned_prefix_checker`, `PolicyRule`, `PolicyRegistry`), `profile` (`RawProfile`, `ValidProfile`, `ProfileError`, `validate_profile_strict`, `load_endpoint_config`) và `decorators` (`with_audit_trail`, `with_retry`, `with_fallback`, `apply_with_hooks`) trong `code/ch17/src/main.rs`:
   - Viết hàm `onboard_user(raw: &RawProfile, cfg_line: &str, max_retries: usize) -> Result<OnboardingReceipt, String>` nạp cấu hình cổng qua ROP (có tự phục hồi cổng `8080` khi sai số cổng), tạo `PolicyRegistry` kiểm tra độ dài `5..=16`, chặn từ cấm `"admin"`, bắt buộc tiền tố `"vn_"` (tạo qua `make_owned_prefix_checker` từ biến tạm), chạy `validate_profile_strict` bên trong `with_retry` và `with_audit_trail`, và đóng gói kết quả qua `apply_with_hooks`.

---

### Gợi ý & Lời giải

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Trong `make_range_predicate`, dùng `move |value| (min..=max).contains(&value)`. Bên trong `parse_valid_score`, xâu chuỗi `raw.map(str::trim).filter(|s| !s.is_empty()).and_then(|s| s.parse::<i32>().ok()).filter(|&n| check(n))`. Nhờ HRTB ngầm định và chuỗi combinators trên `Option`, hàm hoàn toàn không có nhánh `match` lồng nhau.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
pub fn make_range_predicate(min: i32, max: i32) -> impl Fn(i32) -> bool {
    move |value| (min..=max).contains(&value)
}

pub fn parse_valid_score(raw: Option<&str>, check: &impl Fn(i32) -> bool) -> Option<i32> {
    raw.map(str::trim)
        .filter(|s| !s.is_empty())
        .and_then(|s| s.parse::<i32>().ok())
        .filter(|&score| check(score))
}

fn main() {
    let valid_range = make_range_predicate(0, 100);
    assert_eq!(parse_valid_score(Some("  85 "), &valid_range), Some(85));
    assert_eq!(parse_valid_score(Some("0"), &valid_range), Some(0));
    assert_eq!(parse_valid_score(Some("100"), &valid_range), Some(100));
    assert_eq!(parse_valid_score(Some("-5"), &valid_range), None);
    assert_eq!(parse_valid_score(Some("101"), &valid_range), None);
    assert_eq!(parse_valid_score(Some("   "), &valid_range), None);
    assert_eq!(parse_valid_score(Some("abc"), &valid_range), None);
    assert_eq!(parse_valid_score(None, &valid_range), None);
    println!("Bài tập 1 kiểm chứng đường ống Option thành công!");
}
```
</details>

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

`run_guarded` chỉ cần 2 dòng: gọi `before();` rồi trả về `action().or_else(recover)`. Với `StagePipeline`, lưu trường `stages: Vec<Box<dyn Fn(&str) -> Result<(), &'static str>>>`, trong `execute` gọi `self.stages.iter().try_for_each(|stage| stage(payload))` để ngắn mạch ngay khi có chặng trả `Err`.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
pub fn run_guarded<T, E>(
    before: impl FnOnce(),
    action: impl FnOnce() -> Result<T, E>,
    recover: impl FnOnce(E) -> Result<T, E>,
) -> Result<T, E> {
    before();
    action().or_else(recover)
}

pub struct StagePipeline {
    stages: Vec<Box<dyn Fn(&str) -> Result<(), &'static str>>>,
}

impl StagePipeline {
    pub fn new() -> Self {
        Self { stages: Vec::new() }
    }

    pub fn push<F>(&mut self, stage: F)
    where
        F: Fn(&str) -> Result<(), &'static str> + 'static,
    {
        self.stages.push(Box::new(stage));
    }

    pub fn execute(&self, payload: &str) -> Result<(), &'static str> {
        self.stages.iter().try_for_each(|stage| stage(payload))
    }
}

fn main() {
    let mut ran_before = false;
    let mut ran_recover = false;
    let ok = run_guarded(
        || ran_before = true,
        || Ok::<_, &str>(42),
        |_| {
            ran_recover = true;
            Ok(0)
        },
    );
    assert_eq!(ok, Ok(42));
    assert!(ran_before && !ran_recover);

    let recovered: Result<i32, &str> =
        run_guarded(|| (), || Err("mất kết nối"), |_| Ok(99));
    assert_eq!(recovered, Ok(99));

    let mut pipeline = StagePipeline::new();
    let required_prefix = "vn_";
    pipeline.push(|s| if !s.trim().is_empty() { Ok(()) } else { Err("rỗng") });
    pipeline.push(move |s| {
        if s.starts_with(required_prefix) {
            Ok(())
        } else {
            Err("thiếu tiền tố vn_")
        }
    });

    assert_eq!(pipeline.execute("vn_rust"), Ok(()));
    assert_eq!(pipeline.execute(""), Err("rỗng"));
    assert_eq!(pipeline.execute("en_rust"), Err("thiếu tiền tố vn_"));
    println!("Bài tập 2 kiểm chứng run_guarded và StagePipeline thành công!");
}
```
</details>

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Trong `mod onboarding_pipeline`, nhập trực tiếp các ký hiệu từ `super::decorators`, `super::factories` và `super::profile`. Tạo `prefix_checker = make_owned_prefix_checker("vn_")` bên trong một khối con `{ ... }` để kiểm chứng `+ use<>`, bọc nó vào `PolicyRule::new`, chạy `validate_profile_strict` trong `with_retry` + `with_audit_trail`, đọc cấu hình cổng qua `load_endpoint_config`, và gắn nhãn kết quả bằng `apply_with_hooks`.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
mod onboarding_pipeline {
    use std::cell::RefCell;

    use super::decorators::{apply_with_hooks, with_audit_trail, with_retry, AuditEntry};
    use super::factories::{
        make_banned_word_filter, make_length_checker, make_owned_prefix_checker, PolicyRegistry,
        PolicyRule,
    };
    use super::profile::{
        load_endpoint_config, validate_profile_strict, EndpointConfig, RawProfile, ValidProfile,
    };

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct OnboardingReceipt {
        pub profile: ValidProfile,
        pub endpoint: EndpointConfig,
        pub audit_log: Vec<AuditEntry>,
        pub rop_log: Vec<String>,
        pub hook_trace: Vec<String>,
    }

    pub fn onboard_user(
        raw: &RawProfile,
        cfg_line: &str,
        max_retries: usize,
    ) -> Result<OnboardingReceipt, String> {
        let mut rop_log = Vec::new();
        let endpoint = load_endpoint_config(cfg_line, &mut rop_log).map_err(|e| e.to_string())?;

        // Kiểm chứng quy tắc Rust 2024 `+ use<>`: `temp` bị hủy ngay sau khối nhưng checker vẫn sống
        let prefix_rule = {
            let temp = String::from("vn_");
            make_owned_prefix_checker(&temp)
        };
        let len_rule = make_length_checker(5, 16);
        let clean_rule = make_banned_word_filter(vec!["admin", "root"]);

        let mut registry = PolicyRegistry::new();
        registry.add_rule(PolicyRule::new("length", move |s| {
            if len_rule(s) {
                Ok(())
            } else {
                Err("độ dài phải từ 5 đến 16 ký tự")
            }
        }));
        registry.add_rule(PolicyRule::new("prefix_vn", move |s| {
            if prefix_rule(s) {
                Ok(())
            } else {
                Err("phải bắt đầu bằng vn_")
            }
        }));
        registry.add_rule(PolicyRule::new("banned", move |s| {
            if clean_rule(s) {
                Ok(())
            } else {
                Err("chứa từ cấm")
            }
        }));

        let mut audit_log = Vec::new();
        let profile = with_audit_trail("onboard_profile", &mut audit_log, || {
            with_retry(max_retries, |_| validate_profile_strict(raw, &registry))
        })
        .map_err(|e| e.to_string())?;

        let hook_trace = RefCell::new(Vec::new());
        let receipt = apply_with_hooks(
            profile,
            |p| hook_trace.borrow_mut().push(format!("before:{}", p.username)),
            |p| OnboardingReceipt {
                profile: p,
                endpoint,
                audit_log,
                rop_log,
                hook_trace: Vec::new(),
            },
            |r| {
                hook_trace
                    .borrow_mut()
                    .push(format!("after:port={}", r.endpoint.port))
            },
        );

        Ok(OnboardingReceipt {
            hook_trace: hook_trace.into_inner(),
            ..receipt
        })
    }
}

fn main() {
    use profile::RawProfile;

    let valid_raw = RawProfile {
        username: Some(String::from("  vn_hoang  ")),
        email: Some(String::from("Hoang@RUST.VN")),
        age_text: Some(String::from("26")),
    };
    let ok = onboarding_pipeline::onboard_user(&valid_raw, "port=bad", 2).unwrap();
    assert_eq!(ok.profile.username, "vn_hoang");
    assert_eq!(ok.profile.email, "hoang@rust.vn");
    assert_eq!(ok.endpoint.port, 8080);
    assert!(ok.endpoint.used_fallback);
    assert_eq!(ok.audit_log.len(), 1);
    assert!(ok.audit_log[0].succeeded);
    assert_eq!(ok.hook_trace, vec!["before:vn_hoang", "after:port=8080"]);

    let bad_raw = RawProfile {
        username: Some(String::from("en_user")),
        email: Some(String::from("u@rust.vn")),
        age_text: Some(String::from("26")),
    };
    let err = onboarding_pipeline::onboard_user(&bad_raw, "port=8443", 2).unwrap_err();
    assert!(err.contains("prefix_vn"));
    println!("Tích hợp onboarding_pipeline với API ch17 thành công!");
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. John Hughes — *Why Functional Programming Matters* (The Computer Journal 32(2), 1989): tính mô-đun hóa nhờ hàm bậc cao và tính lười.
2. Paul Hudak — *Conception, Evolution, and Application of Functional Programming Languages* (ACM Computing Surveys 21(3), 1989).
3. Rust Standard Library Docs — *`std::iter::Iterator` & Closure Capturing (`Fn`, `FnMut`, `FnOnce`)* (<https://doc.rust-lang.org/std/iter/>).
