# Chương 15: Hàm ẩn danh: Các chế độ bắt giữ giá trị Fn, FnMut, FnOnce (Closures & Capturing Traits: Fn, FnMut, FnOnce)

## Giới thiệu & Mục tiêu học tập

Trong kỹ nghệ phần mềm hiệu năng cao, cơ chế **hàm gọi lại (*callback*)** và **hàm ẩn danh (*lambda / closure*)** thường xuyên là tâm điểm của hai thái cực sự cố trái ngược nhau. Ở cực thứ nhất, các hệ thống viết bằng C và C++ truyền thống truyền con trỏ hàm kèm `void*` hoặc dùng biểu thức lambda bắt giữ theo tham chiếu `[&]` trong C++. Chỉ cần một hàm vô tình trả về lambda có chứa tham chiếu tới biến cục bộ trên Ngăn xếp (*Stack*), hoặc đẩy tác vụ đó sang một luồng nền thực thi sau khi khung hàm đã thu hồi, chương trình lập tức rơi vào lỗi **Sử dụng sau khi giải phóng (*Use-After-Free — UAF*)** hoặc tranh chấp dữ liệu (*data race*). Ngay cả khi chuyển sang `std::function` của C++, bạn vẫn phải gánh chi phí nhảy con trỏ ảo, đồng thời đối mặt với ranh giới **Tối ưu hóa Bộ đệm Nhỏ (*Small Buffer Optimization — SBO*)** khoảng `16` đến `32` byte: hễ số biến bắt giữ vượt quá ngưỡng đó, `std::function` âm thầm cấp phát bộ nhớ trên Heap ngay giữa đường chạy nóng của máy chủ.

Ở cực đối diện, các ngôn ngữ có bộ thu gom rác (*Garbage Collector — GC*) như Python, JavaScript hay Go tránh được lỗi lơ lửng con trỏ bằng cách mặc định đẩy các biến bị bắt giữ lên Vùng nhớ tự do (*Heap*) để GC dọn dẹp lúc chạy. Tuy nhiên, cái giá phải trả là áp lực cấp phát Heap ẩn, khó kiểm soát đột biến trạng thái chia sẻ, và nổi tiếng nhất là **cái bẫy gắn kết muộn biến vòng lặp (*loop-variable late binding*)** trong Python hoặc Go trước phiên bản 1.22: nhiều closure sinh ra trong cùng một vòng lặp `for` lại cùng trỏ vào chung một ô biến duy nhất, khiến tất cả cùng đọc nhầm giá trị ở vòng lặp cuối cùng. Kế thừa nền tảng Ngăn xếp và Heap ở [Chương 05](./chuong_05.md), quy tắc sở hữu ở [Chương 06](./chuong_06.md), vay mượn ở [Chương 07](./chuong_07.md), vòng đời `'a` ở [Chương 08](./chuong_08.md), trait và phân phối tĩnh/động ở [Chương 12](./chuong_12.md) cùng tư duy hàm thuần túy và ghép hàm ở [Chương 13](./chuong_13.md) và [Chương 14](./chuong_14.md), **Rust 2024** giải quyết dứt điểm cả hai cực sự cố trên thông qua **cấu trúc dữ liệu vô danh không chi phí** và bộ ba trait **`Fn`**, **`FnMut`**, **`FnOnce`** — mở đường trực tiếp cho đường ống bộ lặp ở [Chương 16](./chuong_16.md), hàm bậc cao ở [Chương 17](./chuong_17.md), con trỏ thông minh ở [Chương 27](./chuong_27.md) và lập trình song song an toàn. Bạn có thể tra cứu toàn bộ thuật ngữ Việt–Anh chuẩn hóa tại [GLOSSARY.md](./GLOSSARY.md).

Mục tiêu học tập của chương này:
- Phân tích bản chất struct vô danh của closure và bố cục bộ nhớ ZST, Stack và Fat Pointer.
- Phân biệt hai trục độc lập: thân closure quyết định Fn, FnMut, FnOnce và move quyết định sở hữu.
- Vận dụng Bắt giữ Tách rời Trường trên struct nhằm mượn và di chuyển từng trường riêng biệt.
- Thiết kế hàm bậc cao nhận closure qua con trỏ `fn`, generic, `impl Fn` và `Box<dyn Fn*>`.
- Chẩn đoán chính xác các lỗi E0525, E0373, E0382, E0507 và bẫy vòng đời NLL quanh FnMut.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Để nắm bắt chính xác sự khác biệt giữa **`Fn`**, **`FnMut`**, **`FnOnce`** và vai trò của từ khóa **`move`**, hãy hình dung bạn là quản lý một trung tâm điều hành hệ thống thanh toán và bạn giao việc cho **ba người trợ lý bỏ túi** với ba tấm thẻ quyền hạn khác nhau, kết hợp với chiếc **vali đóng gói (`move`)**:

```text
┌──────────────────────────────────────────────────────────────────────────────────┐
│            MÔ HÌNH ĐỜI SỐNG: BA TRỢ LÝ BỎ TÚI (Fn, FnMut, FnOnce) & VALI move    │
├──────────────────────────────────────────────────────────────────────────────────┤
│    TRỢ LÝ 1: THẺ VÀNG   │      TRỢ LÝ 2: THẺ XANH       │   TRỢ LÝ 3: THẺ ĐỎ     │
│          (Fn)           │           (FnMut)             │       (FnOnce)         │
│                         │                               │                        │
│ - Chỉ nhìn bảng số liệu │ - Cầm bút ghi thêm nhật ký    │ - Niêm phong cả thẻ    │
│   và đọc báo cáo (&T)   │   vào sổ công tác (&mut T)    │   khóa két sắt (T)     │
│ - Không sửa, không xóa  │ - Trạng thái sổ thay đổi sau  │ - Chuyển phát đi nơi   │
│   bất kỳ dữ liệu nào    │   mỗi lần gọi vào phòng       │   khác và tiêu hủy     │
│ - Có thể gọi đọc lặp    │ - Có thể gọi ghi thêm nhiều   │ - Chỉ kích hoạt được   │
│   1.000 lần vẫn nguyên  │   lần liên tiếp tuần tự       │   ĐÚNG 1 LẦN DUY NHẤT  │
└─────────────────────────┴───────────────────────────────┴────────────────────────┘
│  QUY TẮC CHIẾC VALI `move`: Quét đồ vào vali riêng của trợ lý TRƯỚC KHI chạy!    │
│  -> Trợ lý giữ luôn món đồ trong vali (kể cả khi bạn rời văn phòng), nhưng thẻ   │
│     Vàng/Xanh/Đỏ vẫn phụ thuộc vào VIỆC HỌ LÀM bên trong: chỉ đọc trong vali     │
│     vẫn giữ nguyên Thẻ Vàng (`Fn`)!                                              │
└──────────────────────────────────────────────────────────────────────────────────┘
```

- **Trợ lý Thẻ Vàng (`Fn` — Chỉ đọc môi trường)**: Người trợ lý này bước vào phòng điều hành, chỉ đứng quan sát màn hình trạng thái máy chủ hoặc đọc tên cụm máy chủ dán trên bảng thông báo (`&String`). Họ không chỉnh sửa bất kỳ con số nào và cũng không mang bất cứ thứ gì ra khỏi phòng. Vì căn phòng luôn nguyên vẹn sau mỗi lần kiểm tra, bạn có thể bấm chuông gọi người trợ lý này làm việc lặp đi lặp lại vô số lần, thậm chí gọi đồng thời từ nhiều nơi nếu dữ liệu bên dưới cho phép chia sẻ.
- **Trợ lý Thẻ Xanh (`FnMut` — Đọc và sửa đổi trạng thái)**: Người trợ lý này được cấp một cây bút chỉnh sửa (`&mut Vec<String>` hoặc `&mut usize`). Mỗi khi bạn kích hoạt họ, họ cộng dồn thêm lưu lượng hoặc ghi thêm một dòng nhật ký mới vào cuốn sổ đang mở trên bàn. Trạng thái cuốn sổ sau lần gọi thứ hai sẽ khác lần gọi thứ nhất, nhưng bản thân cuốn sổ vẫn còn nằm trên bàn để bạn gọi họ làm tiếp ở lần thứ ba và thứ tư. Chính vì có tác dụng thay đổi cuốn sổ nội bộ, bạn bắt buộc phải đánh dấu biến giữ người trợ lý này là khả biến (`mut`) và không thể để hai trợ lý Thẻ Xanh cùng giằng giật một cuốn sổ tại cùng thời điểm.
- **Trợ lý Thẻ Đỏ (`FnOnce` — Tiêu thụ tài nguyên một lần)**: Người trợ lý này cầm kéo cắt và phong bì niêm phong. Nhiệm vụ của họ là lấy chiếc thẻ khóa bảo mật dùng một lần (`OneTimeToken`), bẻ khóa xác nhận thu hồi và tiêu hủy nó vĩnh viễn (`consume(self)`). Một khi chiếc thẻ đã bị tiêu thụ ở lần gọi đầu tiên, thực thể đó không còn tồn tại trên đời nữa; gọi lại người trợ lý Thẻ Đỏ lần thứ hai là hành động vô nghĩa mà trình biên dịch sẽ chặn đứng ngay lập tức.
- **Sự khác biệt giữa Thẻ quyền hạn và Chiếc Vali `move`**: Rất nhiều người mới học Rust lầm tưởng rằng cứ gắn `move` thì closure biến thành `FnOnce`. Thực tế hoàn toàn tách bạch. Từ khóa `move` chỉ quyết định **ai giữ quyền sở hữu món đồ trước khi nhiệm vụ bắt đầu**: bạn bỏ hẳn biển tên máy chủ vào vali cho Trợ lý mang theo sang phòng khác hoặc lên tàu đi công tác (luồng CPU khác hoặc trả closure ra ngoài hàm). Khi đến nơi, nếu Trợ lý chỉ mở vali ra **nhìn lại** biển tên đó rồi đọc to lên mà không sửa, không vứt bỏ, Trợ lý vẫn đeo **Thẻ Vàng (`Fn`)** và bạn vẫn gọi họ bao nhiêu lần tùy thích! Còn nếu hồ sơ trên bàn có ba ngăn kéo tách biệt (*Disjoint Field Capture* trong Rust 2024), một trợ lý chỉ mở ngăn số 1 để ghi chép thì ngăn số 2 và ngăn số 3 vẫn hoàn toàn rảnh rang cho đồng nghiệp khác đọc hoặc đóng gói đem đi.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Cú pháp Closure, Suy luận Kiểu Khóa Một Lần & Giới hạn Đa hình

Trong Rust, một hàm thông thường khai báo bằng từ khóa `fn` luôn đóng vai trò giao diện công khai hoặc hàm độc lập, do đó trình biên dịch bắt buộc bạn ghi rõ kiểu dữ liệu của mọi tham số đầu vào lẫn kiểu trả về. Ngược lại, **closure** (`|tham_so| bieu_thuc`) được sinh ra cho các đoạn xử lý cục bộ gắn liền với ngữ cảnh xung quanh, vì thế bộ suy luận kiểu (*type inference*) của `rustc` làm thay gần như toàn bộ phần chú thích:

```rust
fn main() {
    // 1. Hàm thông thường: bắt buộc ghi tường minh toàn bộ chữ ký
    fn add_one_fn(x: i32) -> i32 {
        x + 1
    }

    // 2. Closure chú thích đầy đủ: hợp lệ khi muốn khóa rõ ranh giới kiểu
    let add_one_annotated = |x: i32| -> i32 { x + 1 };

    // 3. Closure rút gọn: rustc suy luận từ biểu thức trả về và lời gọi đầu tiên
    let add_one_inferred = |x| x + 1;
    let first_use = add_one_inferred(41);

    assert_eq!(add_one_fn(41), 42);
    assert_eq!(add_one_annotated(41), 42);
    assert_eq!(first_use, 42);
}
```

Điểm kỹ thuật quan trọng cần khắc cốt ghi tâm là **cơ chế suy luận kiểu khóa một lần (*single-type lock-in*)**. Khác với một hàm tổng quát `fn identity<T>(x: T) -> T` có thể được đơn hình hóa cho cả `i32` lẫn `&str`, một closure như `let identity = |x| x;` **không phải** là một hàm đa hình tổng quát theo kiểu tham số `<T>`. Ngay khi dòng mã đầu tiên gọi `identity(10_i32)`, trình suy luận kiểu lập tức chốt cứng kiểu tham số và kiểu trả về của closure đó là `i32 -> i32`. Nếu ngay dòng tiếp theo bạn truyền vào `"Rust"`, trình biên dịch lập tức dừng lại với lỗi **`E0308: mismatched types`** (`expected integer, found &str`) bởi vì bản thân biến `identity` chỉ đại diện cho **duy nhất một kiểu cụ thể**. Hơn nữa, mỗi biểu thức closure bạn gõ ra trong mã nguồn được trình biên dịch cấp cho **một kiểu dữ liệu ẩn danh độc nhất vô nhị** — ngay cả hai closure viết giống hệt từng ký tự `let f = |x: i32| x + 1;` và `let g = |x: i32| x + 1;` vẫn mang hai kiểu hoàn toàn khác nhau trong hệ thống kiểu của Rust!

---

### 2. Giải phẫu Bên Dưới Nắp Ca-pô: Struct Môi trường Vô danh & Bố cục Bộ nhớ ABI

Khi bạn viết một closure đọc biến từ ngữ cảnh bên ngoài, trình biên dịch `rustc` thực hiện một phép biến đổi hoàn toàn tĩnh tại bước hạ tầng biểu diễn trung gian (**HIR/MIR**): nó tự động sinh ra một `struct` vô danh (ví dụ ký hiệu nội bộ `{closure#0}`) và tự động triển khai một hoặc nhiều trait trong bộ ba `FnOnce`, `FnMut`, `Fn` lên `struct` đó. Không có phép thuật động nào lúc chạy, không có bảng băm tra cứu biến theo tên như Python hay JavaScript, và không có cấp phát Heap ẩn trừ phi chính bạn chủ động bọc closure vào `Box::new(...)`.

Hãy quan sát bản mô phỏng khái niệm mã nguồn mà trình biên dịch tự sinh ra khi bạn viết một closure chỉ đọc chuỗi `gateway_name`:

```rust,ignore
// [MÃ MÔ PHỎNG KHÁI NIỆM — KHÔNG PHẢI MÃ RUST ỔN ĐỊNH]
// Mã gốc bạn viết:
//   let gateway_name = String::from("Gateway-01");
//   let inspect = || println!("Host: {}", gateway_name);

struct __ClosureEnv0<'a> {
    gateway_name: &'a String,
}

impl<'a> FnOnce<()> for __ClosureEnv0<'a> {
    type Output = ();
    extern "rust-call" fn call_once(self, _args: ()) -> Self::Output {
        self.call(())
    }
}

impl<'a> FnMut<()> for __ClosureEnv0<'a> {
    extern "rust-call" fn call_mut(&mut self, args: ()) -> Self::Output {
        self.call(args)
    }
}

impl<'a> Fn<()> for __ClosureEnv0<'a> {
    extern "rust-call" fn call(&self, _args: ()) -> Self::Output {
        println!("Host: {}", *self.gateway_name);
    }
}
```

> **Lưu ý quan trọng về chuẩn Rust ổn định**: Ba phương thức `call`, `call_mut`, `call_once` và giao diện gọi nhị phân `extern "rust-call"` trong mô phỏng trên đều thuộc các cờ thử nghiệm nội bộ (`unboxed_closures`, `fn_traits`). Trên trình biên dịch Rust bản ổn định, người dùng không được phép tự viết `impl Fn for MyStruct` — cố tình gõ sẽ nhận lỗi `E0658`. Chỉ duy nhất trình biên dịch `rustc` mới được phép tổng hợp các khối `impl` này cho closure.

Sơ đồ bố cục bộ nhớ kiểu **Aquascope / ABI Layout** trên kiến trúc `64-bit` dưới đây phơi bày toàn bộ sự thật vật lý của bốn dạng closure phổ biến nhất trong Rust 2024:

```text
BỐ CỤC BỘ NHỚ ABI TRÊN KIẾN TRÚC 64-BIT (1 word = 8 byte)

[A] Closure KHÔNG bắt giữ môi trường: `let f = |x: i64| x + 1;`
    Stack: [ 0 byte! ]  -> Kiểu có kích thước bằng 0 (Zero-Sized Type — ZST)
    Code (.text): chỉ là một hàm tĩnh được LLVM nội tuyến (inline) hoàn toàn.
    Khi ép sang con trỏ hàm `let p: fn(i64) -> i64 = f;`:
    Stack: ┌────────────────────────┐
           │ code_ptr: 0x0001_04a0  ┼──► Lệnh máy trong phân vùng `.text` (8 byte)
           └────────────────────────┘

[B] Closure mượn đọc/sửa: `let g = || gateway_name.len();`
    Stack (__ClosureEnv1, 8 byte):             Stack bên ngoài (`gateway_name`, 24 byte)
    ┌────────────────────────┐                 ┌──────────────────────────────┐
    │ ptr: 0x7ffee_0800      ┼────────────────►│ ptr ──► Heap: "Gateway-01"   │
    └────────────────────────┘                 │ len: 10 | cap: 10            │
                                               └──────────────────────────────┘
    (Chú ý: Không cấp phát Heap mới! Chỉ giữ đúng 1 tham chiếu `&'a String` = 8 byte.)

[C] Closure sở hữu `move`: `let h = move || owned_token.len();`
    Stack (__ClosureEnv2, 24 byte — lưu TRỰC TIẾP String bên trong closure!):
    ┌──────────────────────────────────────────┐
    │ owned_token.ptr: 0x6000_0300_1000 ───────┼──► Heap: "Owned-Token"
    │ owned_token.len: 11 | cap: 11            │
    └──────────────────────────────────────────┘
    (`owned_token` ở ngoài đã mất quyền sở hữu; closure dọn sạch Heap khi chính nó Drop!)

[D] Đối tượng Trait động: `let boxed: Box<dyn Fn()> = Box::new(h);`
    Stack Fat Pointer (16 byte)                Heap (dữ liệu thực của closure)
    ┌────────────────────────┐                 ┌──────────────────────────────┐
    │ data_ptr:   0x6000_a0  ┼────────────────►│ __ClosureEnv2 (24 byte)      │
    ├────────────────────────┤                 └──────────────────────────────┘
    │ vtable_ptr: 0x1080_40  ┼───► Bảng ảo `.rodata` cho `(__ClosureEnv2 as Fn())`:
    └────────────────────────┘     ┌──────────────────────────────────────────┐
                                   │ drop_in_place | size: 24 | align: 8      │
                                   │ FnOnce::call_once | FnMut::call_mut      │
                                   │ Fn::call                                 │
                                   └──────────────────────────────────────────┘
```

Nhìn vào bốn bố cục trên, bạn lý giải được ngay tại sao Rust đạt **Trừu tượng hóa không chi phí (*Zero-Cost Abstraction*)**: ở trường hợp `[A]`, kích thước struct là `0` byte và lời gọi biến mất sau bước nội tuyến của LLVM; ở `[B]`, closure chỉ tốn đúng `8` byte cho mỗi biến nó mượn; ở `[C]`, biến sở hữu được dời thẳng vào phần thân closure trên Stack mà không cần tạo thêm vỏ bọc Heap nào; và ở `[D]`, chi phí Fat Pointer `16` byte cùng bảng ảo `vtable` chỉ xuất hiện khi chính bạn chủ ý bọc closure vào `&dyn` hoặc `Box<dyn ...>` (khớp hoàn toàn với cơ chế `dyn Trait` đã phân tích ở [Chương 12](./chuong_12.md)).

---

### 3. Hai Trục Độc Lập: Thân Closure (`Fn` / `FnMut` / `FnOnce`), Phân cấp Trait & Bắt giữ Tách rời Trường

Một trong những ngộ nhận lớn nhất khi học closure là gộp chung **cách biến được đưa vào closure** với **những gì thân closure làm bên trong**. Thực tế, trình biên dịch đánh giá một closure trên **hai trục hoàn toàn độc lập**:

1. **Trục 1 — Thân closure làm gì với biến đã bắt giữ?** Trục này quyết định closure tự động cài đặt tập con nào trong bộ ba trait `FnOnce`, `FnMut`, `Fn`.
2. **Trục 2 — Biến bên ngoài đi vào struct closure bằng cách nào?** Trục này quyết định trường dữ liệu trong struct ẩn danh là `&T`, `&mut T` hay `T` theo giá trị — chịu ảnh hưởng của cả thân closure lẫn từ khóa `move`.

#### Trục 1: Phân cấp kế thừa Supertrait (`Fn : FnMut : FnOnce`)

Trong thư viện chuẩn `core::ops`, ba trait closure tạo thành một chuỗi kế thừa tuyến tính chặt chẽ (ký hiệu `A: B` nghĩa là mọi kiểu cài `A` bắt buộc phải cài cả `B`):

```text
       FnOnce<Args>  (Nhận `self` theo giá trị -> gọi tối đa 1 lần, tiêu thụ struct closure)
            ▲
            │  Mọi FnMut đều tự động là FnOnce (Supertrait)
            │
       FnMut<Args>   (Nhận `&mut self` -> cho phép sửa các trường đã bắt giữ, gọi nhiều lần)
            ▲
            │  Mọi Fn đều tự động là FnMut (Supertrait)
            │
         Fn<Args>    (Nhận `&self` -> chỉ đọc các trường đã bắt giữ, gọi lặp vô hạn)
```

Dưới đây là chữ ký khái niệm trong thư viện chuẩn của ba trait này (đặt trong khối không biên dịch do chứa `extern "rust-call"`):

```rust,ignore
pub trait FnOnce<Args> {
    type Output;
    extern "rust-call" fn call_once(self, args: Args) -> Self::Output;
}

pub trait FnMut<Args>: FnOnce<Args> {
    extern "rust-call" fn call_mut(&mut self, args: Args) -> Self::Output;
}

pub trait Fn<Args>: FnMut<Args> {
    extern "rust-call" fn call(&self, args: Args) -> Self::Output;
}
```

Quan sát chữ ký nhận `self` là chìa khóa giải mã toàn bộ hệ thống:
- Mọi closure bất kỳ đều thỏa mãn **`FnOnce`**: bởi vì nếu bạn gọi được hàm nhiều lần bằng `&self` (`Fn`) hoặc `&mut self` (`FnMut`), bạn đương nhiên có thể gọi nó một lần bằng cách tiêu thụ `self`.
- Nếu thân closure **không di chuyển (move) bất kỳ biến bắt giữ nào ra ngoài** (hay tiêu thụ qua hàm nhận `self`), nó nâng cấp lên được **`FnMut`**, vì nó có thể chỉnh sửa các biến bắt giữ qua `&mut self` hết lần này đến lần khác mà struct môi trường vẫn còn nguyên vẹn.
- Nếu thân closure **không di chuyển và cũng không sửa đổi** bất kỳ biến bắt giữ nào (chỉ đọc hoặc không bắt giữ gì), nó đạt cấp cao nhất là **`Fn`** — nghĩa là cài đặt **cả ba trait** `Fn`, `FnMut`, và `FnOnce`!

Một cảnh báo kiến trúc cực kỳ quan trọng: **`Fn` KHÔNG hề đồng nghĩa với an toàn đa luồng `Send` hoặc `Sync`!** Hãy tưởng tượng một closure `Fn` chỉ đọc nhưng lại bắt giữ một con trỏ đếm tham chiếu đơn luồng `Rc<String>` (sẽ học kỹ ở [Chương 27](./chuong_27.md)). Closure đó hoàn toàn là `Fn` vì nó chỉ đọc nội dung bên trong `Rc`, nhưng do struct vô danh chứa một trường `Rc` vốn là `!Send` và `!Sync`, nên bản thân closure đó cũng là `!Send + !Sync`. Khi gửi closure sang một luồng khác, bạn luôn phải đòi hỏi thêm ràng buộc `Send` hoặc `Sync` một cách tường minh.

#### Trục 2: Tự suy luận mức bắt giữ tối thiểu & Bắt giữ Tách rời Trường (*Disjoint Field Capture*)

Khi không có từ khóa `move`, `rustc` luôn cố gắng chọn **chế độ bắt giữ nhẹ nhàng nhất** mà thân closure cần để hoạt động hợp lệ: ưu tiên mượn bất biến `&T`, rồi mới đến mượn khả biến `&mut T`, và chỉ đoạt quyền sở hữu theo giá trị `T` khi thân closure thực sự tiêu thụ biến đó (ví dụ gọi `.consume(self)` hoặc `drop(token)`).

Đặc biệt, kể từ **Rust 2021 và tiếp tục trong Rust 2024**, trình biên dịch áp dụng quy tắc **Bắt giữ Tách rời Trường (*Disjoint Field Capture* — RFC 2229)**. Trước đây ở Rust 2018, nếu thân closure chỉ chạm vào `ws.metrics_log.push(...)`, trình biên dịch vẫn bảo thủ khóa chặt toàn bộ biến `ws` ở chế độ `&mut ws`, khiến bạn không thể đọc `ws.readonly_tag` hay di chuyển `ws.secret_token` chừng nào closure đó còn sống. Trong Rust 2024, `rustc` truy vết tới tận **đường dẫn chiếu (*projection path*) chi tiết nhất của từng trường**:

```text
MINH HỌA BẮT GIỮ TÁCH RỜI TRƯỜNG TRONG RUST 2024 (Disjoint Field Capture — RFC 2229)

struct DisjointWorkspace {
    pub metrics_log: Vec<String>,     <── Closure 1 chỉ mượn `&mut ws.metrics_log`
    pub secret_token: OneTimeToken,   <── Closure 2 di chuyển độc lập `ws.secret_token` (T)
    pub readonly_tag: String,         <── Phạm vi ngoài vẫn ĐỌC được `&ws.readonly_tag`!
}

Dòng thời gian (Timeline) khi Closure 1 tồn tại song song:
  ws.metrics_log  : [======= ĐANG MƯỢN &mut bởi Closure 1 =======]
  ws.readonly_tag : [== Đọc hợp lệ bởi bên ngoài & Closure 1 ==]
  ws.secret_token : [== Không bị chạm -> ĐƯỢC PHÉP move sang Closure 2! ==]
```

Tuy nhiên, cơ chế thông minh này đi kèm **hai ngoại lệ tinh tế** mà kỹ sư Rust 2024 cần biết rõ:
1. Nếu bạn viết `move || ws.metrics_log.len()`, dù chỉ truy cập một trường, từ khóa `move` vẫn tuân theo đường dẫn chiếu: trường `metrics_log` bị di chuyển riêng lẻ vào closure (nếu `ws` không cài `Drop` tùy chỉnh), nhưng phần còn lại của `ws` vẫn có thể đọc/di chuyển nếu chưa bị dùng. Ngược lại, nếu một `struct` có cài `impl Drop` tự định nghĩa (như bạn đã học ở [Chương 09](./chuong_09.md) và [Chương 12](./chuong_12.md)), bạn không thể tách rời di chuyển từng trường làm gãy hàm hủy `Drop` — khi đó trình biên dịch buộc phải bắt giữ cả `struct` nguyên vẹn để bảo toàn `Drop::drop(&mut self)`.
2. Một tác dụng phụ ít ai để ý của Disjoint Field Capture là **thứ tự hủy (*Drop order*)**: nếu closure bắt giữ từng trường `a` và `b` thay vì toàn bộ `s`, thì giá trị `s.a` sẽ bị hủy khi *closure* hết vòng đời chứ không phải tại thời điểm phần thân cũ của `s` hết phạm vi — đây là điều hoàn toàn tự nhiên nhưng rất đáng nhớ khi trường đó nắm khóa `MutexGuard` hoặc bộ đệm tệp.

<details>
<summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Cho bốn biểu thức closure sau đây với `s = String::from("Gateway")`, `let mut count = 0usize;`, và `let mut ws = DisjointWorkspace::new("Tag", tok).unwrap();`. Hãy dự đoán bộ trait tối đa (`Fn`, `FnMut`, `FnOnce`) mà mỗi closure cài đặt và kiểm tra xem đoạn số (4) có biên dịch được trong Rust 2024 hay không:

```rust,ignore
let c1 = move || println!("Tên: {s}");                 // (1)
let mut c2 = || { let _dropped = s; };                 // (2) (giả sử s chưa bị dùng ở (1))
let mut c3 = || { count += 1; count };                 // (3)
let mut c4 = || ws.metrics_log.push("OK".to_string()); // (4)
let tok_moved = ws.secret_token;
c4();
```

- **Phân tích**:
  - **Closure `(1)` cài đặt ĐẦY ĐỦ cả `Fn`, `FnMut` và `FnOnce`**: Dù có từ khóa `move` làm `s` bị di chuyển vào bên trong struct ẩn danh của `c1`, thân closure bên trong chỉ **đọc** `&self.s` để in ra màn hình. Vì thân closure không sửa đổi và không di chuyển `s` ra khỏi chính closure, `c1` vẫn thỏa mãn `Fn` và gọi được hàng nghìn lần.
  - **Closure `(2)` CHỈ cài đặt `FnOnce` (KHÔNG cài `FnMut` hay `Fn`)**: Dù bạn không hề viết từ khóa `move`, lệnh `let _dropped = s;` bên trong thân closure đã di chuyển và tiêu thụ toàn bộ quyền sở hữu của `s` trong lần gọi đầu tiên. Ngay sau lần gọi thứ nhất, `s` không còn tồn tại trong môi trường closure nữa, nên trình biên dịch chỉ sinh `FnOnce`.
  - **Closure `(3)` cài đặt `FnMut` và `FnOnce` (KHÔNG cài `Fn`)**: Phép gán `count += 1` đòi hỏi tham chiếu khả biến `&mut count`, làm thay đổi trạng thái nội bộ sau mỗi lần gọi, do đó không thể là `Fn`.
  - **Đoạn `(4)` BIÊN DỊCH THÀNH CÔNG trong Rust 2024**: Nhờ Bắt giữ Tách rời Trường (RFC 2229), `c4` chỉ mượn duy nhất `&mut ws.metrics_log`, hoàn toàn không khóa `ws.secret_token`. Vì thế việc chuyển quyền sở hữu `ws.secret_token` sang `tok_moved` không hề xung đột với lời gọi `c4()` tiếp theo!
</details>

---

### 4. Từ khóa `move`, Trả về Closure (`-> impl Fn`), `Copy` vs Non-`Copy` & Đa luồng `thread::spawn`

Khi một closure được gọi trực tiếp ngay trong cùng hàm tạo ra nó (ví dụ truyền vào `.filter()` hoặc `exec_read()`), việc closure mượn `&T` hay `&mut T` từ khung Ngăn xếp hiện tại là tối ưu nhất. Nhưng ngay khi closure cần **sống lâu hơn khung Ngăn xếp nơi nó được tạo ra**, phép mượn cục bộ lập tức trở thành con trỏ lơ lửng tiềm tàng.

Hãy quan sát đường chạy bộ nhớ khi bạn cố gắng trả về một closure từ hàm `make_greeter` mà quên từ khóa `move`:

```text
TẠI SAO TRẢ VỀ CLOSURE KHÔNG CÓ `move` BỊ CHẶN BỞI E0373?

Bước 1: Bên trong hàm `make_greeter(name: String) -> impl Fn()`:
  Stack Frame [make_greeter]
  ┌──────────────────────────┐        Heap
  │ name (String, 24B)       ┼───────► [ " R u s t " ]
  ├──────────────────────────┤
  │ closure (không `move`):  │
  │   name_ref: &'local ─────┼──► trỏ ngược lên `name` trên Stack Frame này!
  └──────────────────────────┘

Bước 2: `make_greeter` kết thúc `}` -> thu hồi toàn bộ Stack Frame & Drop `name`!
  Heap [ " R u s t " ] đã bị giải phóng!
  Nếu trả về `closure` giữ `name_ref`:
  └──► CON TRỎ LƠ LỬNG (Use-After-Free)! `rustc` chặn ngay tại biên dịch bằng E0373!

Bước 3: Giải pháp với `move || ...`:
  `name` được DI CHUYỂN thẳng vào trong struct của `closure` và trả về cùng `closure`
  lên khung Stack của hàm gọi! Heap [ " R u s t " ] tiếp tục sống an toàn 100%!
```

Từ khóa `move` cũng biểu hiện một sắc thái cực kỳ đáng chú ý giữa kiểu có **`Copy`** (như `i64`, `usize`, `bool`, tham chiếu `&T`) và kiểu **không có `Copy`** (như `String`, `Vec<T>`, `OneTimeToken`):
- **Đối với kiểu `Copy` (`usize`, `i64`)**: Khi bạn viết `let mut quota = 10usize; let mut f = move |x| ...`, từ khóa `move` thực chất **sao chép theo bit (*bitwise copy*)** giá trị `10` vào bên trong struct của closure. Điều đó có nghĩa là biến `quota` ở ngoài **vẫn giữ quyền truy cập bình thường** sau khi khai báo closure, và nếu bạn sửa `quota` ở bên ngoài sau đó thì bản sao bên trong closure hoàn toàn không bị ảnh hưởng (và ngược lại!). Đây cũng là lý do vòng lặp `for i in 0..5 { handles.push(thread::spawn(move || i)); }` trong Rust không bao giờ vấp phải lỗi gắn kết muộn như Python hay Go cũ: mỗi vòng lặp tạo một closure giữ bản sao `i` độc lập hoàn toàn.
- **Đối với kiểu không `Copy` (`String`, `OneTimeToken`)**: `move` thật sự **chuyển giao quyền sở hữu** từ biến ngoài vào trường của struct closure. Biến ngoài lập tức trở thành chưa khởi tạo (*moved*), nếu cố đọc tiếp ở bên ngoài sẽ gặp lỗi **`E0382`**. Nếu muốn cả luồng chính lẫn closure `move` đều giữ bản dữ liệu riêng, bạn chỉ việc gọi `.clone()` trước khi bước vào closure (`let tag_copy = tag.clone(); thread::spawn(move || ...)`), hoặc chia sẻ quyền sở hữu bất biến qua `Arc<T>` khi kích thước dữ liệu lớn.

Trong thư viện chuẩn, hàm khởi tạo luồng hệ điều hành `std::thread::spawn` có chữ ký:
```rust,ignore
pub fn spawn<F, T>(f: F) -> JoinHandle<T>
where
    F: FnOnce() -> T + Send + 'static,
    T: Send + 'static,
```
Chữ ký này hội tụ ba ràng buộc cực kỳ chặt: (1) `FnOnce() -> T` vì luồng chỉ chạy điểm vào của nó đúng một lần và có thể tiêu thụ sạch tài nguyên nó mang theo; (2) `Send` vì struct closure sẽ được gửi sang luồng CPU khác; và (3) `'static` vì hệ điều hành không đảm bảo luồng con sẽ kết thúc trước khung Stack của luồng cha, nên struct closure **không được chứa bất kỳ tham chiếu ngắn hạn nào** (trừ khi bạn dùng `std::thread::scope` có đảm bảo đồng bộ gia nhập trước khi khung Stack đóng lại). Nhờ vậy, chỉ với một từ khóa `move` kết hợp sở hữu dữ liệu, Rust vừa cho phép đa luồng không cần GC vừa loại trừ triệt để mọi lỗi truy cập bộ nhớ sau giải phóng.

<details>
<summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Quan sát đoạn mã sau gồm 3 tình huống về `move`, kiểu trả về `impl Fn*` và `Copy`:

```rust,ignore
fn make_counter(start: usize) -> impl FnMut() -> usize {
    let mut current = start;
    move || {
        current += 1;
        current
    }
}

fn demo() {
    let mut x: i32 = 10;
    let c_copy = move || x + 5;
    x = 99;
    println!("c_copy = {}, x = {}", c_copy(), x); // (A)

    let counter = make_counter(10);
    // println!("{}", counter());                  // (B)
}
```

- **Phân tích**:
  - **Dòng `(A)` biên dịch hoàn toàn hợp lệ và in ra `c_copy = 15, x = 99`**: Vì `i32` cài đặt trait `Copy`, nên `move` chỉ chép giá trị `10` vào bên trong `c_copy`. Lệnh `x = 99` sau đó chỉ sửa biến `x` trên Stack của `demo`, không hề ảnh hưởng tới bản sao `10` đang nằm trong struct của `c_copy`!
  - **Dòng `(B)` BỊ CHẶN với lỗi `E0596: cannot borrow 'counter' as mutable, as it is not declared as mutable`**: Hàm `make_counter` trả về kiểu mờ đục `impl FnMut() -> usize`. Vì trait `FnMut` đòi hỏi `&mut self` mỗi khi gọi, biến hứng `counter` bắt buộc phải khai báo là `let mut counter = make_counter(10);`.
</details>

---

### 5. Nhận & Lưu trữ Closure: Con trỏ `fn` vs Generics `<F>` vs `impl Fn` vs `Box<dyn Fn*>`

Khi thiết kế hàm bậc cao hoặc hệ thống điều phối sự kiện nhận callback từ bên ngoài, bạn có bốn công cụ trong Rust 2024 với sự đánh đổi rõ rệt về kích thước bộ nhớ, tốc độ thực thi và tính linh hoạt:

| Cơ chế nhận / lưu trữ | Kích thước (`64-bit`) | Bắt giữ biến ngoài? | Đa hình trong cùng `Vec`? | Ghi chú hiệu năng & thiết kế |
|---|---|---|---|---|
| **Con trỏ hàm `fn(A) -> B`** | `8` byte (`1 * usize`) | **Không** (chỉ hàm thường hoặc closure không bắt giữ gì) | **Có** (`Vec<fn(A) -> B>`) | Nhảy gián tiếp 1 con trỏ hàm; tương thích tuyệt đối với giao diện C FFI |
| **Generics `<F: Fn(A) -> B>`** | `size_of::<F>()` (`0` byte nếu ZST) | **Có** (tất cả `&T`, `&mut T`, `T`) | **Không** (mỗi closure là 1 kiểu riêng) | **Nhanh nhất**: đơn hình hóa riêng cho từng closure và nội tuyến hoàn toàn |
| **Vị trí tham số/trả về `impl Fn(...)`** | `size_of::<F>()` | **Có** | **Không** (chỉ 1 kiểu ẩn danh duy nhất khi trả về) | Cú pháp gọn cho `<F: Fn(...)>` khi không cần *turbofish*; bắt buộc cho kiểu trả về closure |
| **Trait Object `Box<dyn Fn(...) + 'a>`** | `16` byte (`2 * usize` Fat Pointer) + Heap | **Có** | **Có** (`Vec<Box<dyn Fn*>>`) | Cấp phát 1 lần lên Heap; không nội tuyến qua ranh giới `dyn`; lưu trữ được nhiều closure dị chủng |

Một chi tiết tinh tế thường bị bỏ qua là sự khác biệt giữa **Mục Hàm (*Function Item*)** và **Con trỏ Hàm (*Function Pointer*)**: nếu bạn khai báo `fn add_ten(x: i64) -> i64 { x + 10 }`, bản thân tên gọi `add_ten` mang một kiểu riêng có kích thước **`0` byte** (ZST), nó cài đặt sẵn cả `Fn`, `FnMut`, `FnOnce`, nên khi truyền thẳng `add_ten` vào `<F: Fn(i64) -> i64>` như ở [Chương 14](./chuong_14.md), trình biên dịch **nội tuyến trực tiếp** mà không cần con trỏ hàm. Chỉ khi bạn ép kiểu tường minh sang `fn(i64) -> i64` (ví dụ để nhét nhiều hàm vào chung một mảng tĩnh `Vec<fn(i64) -> i64>`) thì nó mới biến thành địa chỉ `8` byte. Và điều tuyệt vời là **bất kỳ closure nào không bắt giữ biến môi trường nào** (như `|x| x * 2`) cũng **tự động ép kiểu ngầm (*coerce*) thành con trỏ hàm `fn`**! Ngược lại, hễ closure bắt giữ dù chỉ một tham chiếu `&threshold`, trình biên dịch chặn ngay phép ép sang `fn(...)` với lỗi `E0308` vì một con trỏ hàm C thuần túy không có chỗ nào để mang theo con trỏ ngữ cảnh `data_ptr`.

#### Bí quyết gọi `Box<dyn FnOnce()>` trong Rust hiện đại

Trong những phiên bản Rust rất cũ trước năm 2019, việc gọi một `Box<dyn FnOnce()>` gặp bế tắc vì `FnOnce::call_once(self, ...)` đòi hỏi lấy `self` theo giá trị trên Stack, trong khi `dyn FnOnce()` lại có kích thước không biết trước lúc biên dịch (`!Sized`) nên không thể giải tham chiếu `*boxed` ra Stack. Ngày nay, thư viện chuẩn `alloc::boxed::Box` đã có sẵn cài đặt nội bộ `impl<A, F: FnOnce<A> + ?Sized> FnOnce<A> for Box<F>` cho phép bạn gọi trực tiếp `boxed_hook()` một cách tự nhiên: trình biên dịch tự chuyển con trỏ sở hữu `Box`, gọi `call_once` trên vùng Heap rồi giải phóng vùng nhớ của chiếc hộp ngay sau đó. Khi lưu nhiều hook một lần trong `Vec<Box<dyn FnOnce() -> String + 'a>>` như ở mô-đun `hooks::EventBus`, bạn chỉ việc dùng `self.once_hooks.drain(..)` để rút quyền sở hữu từng chiếc hộp ra khỏi `Vec` và kích hoạt chúng đúng một lần duy nhất!

#### Nguyên tắc đối xứng khi chọn Trait Bound cho API

Khi viết hàm nhận closure làm tham số, hãy luôn chọn **giao ước dễ dãi nhất mà thân hàm của bạn thực sự cần**:
- Nếu hàm của bạn chỉ gọi closure tối đa 1 lần (ví dụ `Option::unwrap_or_else(f)` hoặc `exec_consume`), hãy đòi hỏi **`F: FnOnce()`**. Nhờ phân cấp kế thừa `Fn : FnMut : FnOnce`, người dùng có thể truyền vào bất kỳ thứ gì — từ hàm thuần `Fn`, closure sửa biến `FnMut` cho tới closure tiêu thụ thẻ một lần `FnOnce`!
- Nếu hàm gọi closure nhiều lần tuần tự trong vòng lặp (như `Iterator::map`, `filter_batch`, `run_with_retry`), hãy chọn **`F: FnMut(...)`**. Bằng cách đặt ràng buộc là `FnMut` thay vì khóa cứng `Fn`, bạn vừa chạy được với các hàm đọc thuần túy, vừa cho phép người dùng truyền vào closure đếm số lần thử hoặc ghi log tích lũy! Chỉ đòi hỏi **`F: Fn(...)`** khi hàm của bạn thực sự cần chia sẻ lời gọi bất biến qua `&F` hoặc gọi song song trên nhiều luồng (`Fn + Sync`).
- Ngược lại, khi **trả về** một closure bằng `-> impl Trait`, nguyên tắc đảo ngược lại: hãy hứa hẹn giao ước mạnh nhất mà closure trả về thực sự đáp ứng (`-> impl Fn(...)` nếu chỉ đọc, thay vì hạ xuống `-> impl FnOnce(...)`) để người gọi sử dụng được closure đó linh hoạt nhất.

<details>
<summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Một kỹ sư thiết kế hàm cấu hình mặc định lười biếng `get_or_init<T, F>(opt: Option<T>, fallback: F) -> T` để chỉ khởi tạo giá trị tốn kém khi `opt` là `None` (tương tự `Option::unwrap_or_else`). Giữa ba chữ ký ràng buộc: `(1) F: Fn() -> T`, `(2) F: FnMut() -> T`, và `(3) F: FnOnce() -> T`, chữ ký nào là thiết kế tối ưu nhất và tại sao? Ngoài ra, nếu truyền `let tok = String::from("abc"); get_or_init(None, move || tok)` thì chữ ký nào bị từ chối?

- **Phân tích**:
  - **Chữ ký `(3) F: FnOnce() -> T` là thiết kế tối ưu nhất**: Bên trong `get_or_init`, nhánh `None` chỉ gọi `fallback()` **tối đa đúng 1 lần** (nhánh `Some(v)` thậm chí không gọi lần nào). Do đó, đòi hỏi `FnOnce` là vừa khít với nhu cầu thực tế của hàm nhận và mở rộng cửa tối đa cho mọi loại closure của người gọi (cả `Fn`, `FnMut` lẫn `FnOnce`).
  - **Nếu dùng chữ ký `(1)` hoặc `(2)`, closure `move || tok` SẼ BỊ TỪ CHỐI với lỗi `E0525`**: Trong biểu thức `move || tok`, thân closure trả thẳng quyền sở hữu `tok` ra ngoài (`self.tok` bị di chuyển ra khỏi closure), nên closure đó **chỉ cài đặt duy nhất `FnOnce`**, không cài `FnMut` hay `Fn`. Chọn `FnOnce` cho phép người gọi di chuyển trực tiếp một giá trị sở hữu sẵn như `String` hay `Vec` vào làm giá trị dự phòng mà không cần gọi `.clone()` thừa thãi!
</details>

---

### 6. Các Bẫy Tuổi thọ & Mượn Ngầm quanh `FnMut` (NLL, `E0502`, `E0499`)

Rất nhiều lập trình viên mới làm quen với `FnMut` bị bất ngờ khi `rustc` báo lỗi mượn chéo `E0502` hoặc `E0499` ở những dòng mã trông hoàn toàn vô hại. Nguyên nhân cốt lõi nằm ở **thời điểm bắt đầu của phép mượn** trong struct vô danh:

```text
VÒNG ĐỜI MƯỢN KHẢ BIẾN (&mut) CỦA MỘT CLOSURE FnMut TRONG RUST 2024 (NLL)

  let mut total = 0;                          // total bắt đầu tồn tại
  let mut add = |x: i32| { total += x; };     // ◄── Mượn `&mut total` BẮT ĐẦU NGAY TẠI ĐÂY!
                                              //     (Nó nằm thành trường bên trong struct `add`)
  add(5);                                     // Dùng `add` lần 1 (`&mut total` vẫn khóa!)
  // println!("{total}");                     // ❌ LỖI E0502 nếu đặt ở đây vì `add` còn dùng ở dưới!
  add(10);                                    // Dùng `add` lần CUỐI CÙNG
                                              // ◄── Nhờ NLL, `&mut total` KẾT THÚC NGAY SAU DÒNG NÀY!
  println!("Tổng cuối: {total}");             // ✅ HỢP LỆ vì `add` không còn được gọi nữa!
```

Chú ý hai hệ quả trực tiếp từ biểu đồ trên:
1. **Phép mượn bắt đầu tại lúc *tạo* closure, không phải lúc *gọi* closure**: Ngay khoảnh khắc bạn viết `let mut add = |x| total += x;`, Rust đã ghi một tham chiếu `&mut total` vào bên trong trường của struct `add`. Do luật mượn độc quyền của Rust (*Aliasing XOR Mutability* từ [Chương 07](./chuong_07.md)), chừng nào `add` vẫn còn nằm trong danh sách có thể được gọi ở các dòng sau, không một lệnh nào bên ngoài được quyền đọc `&total` (`E0502`) hay tạo thêm một closure `FnMut` thứ hai cùng sửa `total` (`E0499`).
2. **NLL (*Non-Lexical Lifetimes*) tự động mở khóa sau lần dùng cuối**: Bạn không cần phải tạo khối `{ ... }` thủ công chỉ để đóng `add`. Ngay sau lời gọi cuối cùng tới `add`, bộ phân tích NLL kết luận `add` đã chết về mặt sử dụng và lập tức giải phóng khóa `&mut total` để dòng `println!("{total}")` đọc giá trị cuối cùng hoàn toàn hợp lệ. Còn trong trường hợp bắt buộc hai callback khác nhau trong cùng một cấu trúc dữ liệu (như hai nút giao diện hoặc hai hook cùng `EventBus`) đều phải ghi đè lên một bộ đếm chung khi chúng tồn tại song song, bạn có thể tách trường bằng **Disjoint Field Capture**, hoặc dùng kiểu khả biến nội tại (`Cell<usize>` / `RefCell<Vec<_>>` ở [Chương 27](./chuong_27.md)) khi dữ liệu đơn luồng cần chia sẻ sở hữu đọc-ghi động lúc chạy.

---

### 7. Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

Bảng dưới đây đối chiếu kiến trúc thiết kế closure của **Rust 2024** với **C/C++** và nhóm ngôn ngữ dùng bộ gom rác (**Python / JavaScript / Go**):

| Khía cạnh thiết kế | `C / C++` | `Python / JavaScript / Go` | `Rust 2024` |
|---|---|---|---|
| **Biểu diễn bộ nhớ & Cấp phát** | C không có closure chuẩn (dùng hàm + `void*`). C++ tạo struct lambda; nhưng `std::function` cấp phát Heap hễ vượt ngưỡng SBO (`16`–`32` byte) | Mọi biến bị bắt giữ đều bị nâng (*escape/hoist*) lên **Heap** dưới dạng hộp đối tượng do GC quản lý | **Struct vô danh trên Stack** (`0` byte nếu ZST); hoàn toàn không cấp phát Heap trừ khi chủ động `Box<dyn ...>` |
| **An toàn vòng đời biến bắt giữ** | C++ `[&]` cho phép trả về tham chiếu treo tới biến Stack đã thu hồi -> **Use-After-Free thầm lặng** | An toàn bộ nhớ nhờ GC kéo dài tuổi thọ biến trên Heap, đổi lại tốn độ trễ GC và RAM | **Borrow Checker + `'a`** chặn đứng con trỏ lơ lửng ngay lúc biên dịch bằng `E0373` / `E0597` |
| **Bắt giữ biến vòng lặp `for`** | C++ `[&]` lấy cùng biến chạy gây lỗi giống nhau; `[=]` sao chép giá trị | Python & JS (`var`) & Go `<1.22` dính bẫy **late-binding** đọc nhầm phần tử cuối vòng lặp | **An toàn tuyệt đối**: mỗi vòng lặp di chuyển hoặc sao chép `Copy` vào khung sở hữu riêng |
| **Kiểm soát sửa đổi & tiêu thụ** | C++ `mutable` lambda chỉ áp dụng lên bản sao giá trị; không phân biệt "gọi một lần" ở tầng kiểu | Tự do đột biến biến chia sẻ giữa nhiều callback mà không có ràng buộc kiểu ở chữ ký hàm | Bộ ba **`Fn` / `FnMut` / `FnOnce`** khóa chặt quyền chỉ đọc, sửa tuần tự, hoặc tiêu thụ đúng một lần |
| **Bắt giữ chi tiết cấu trúc** | C++ `[this]` hoặc `[=]` khóa/sao chép cả đối tượng hoặc bắt lẻ thủ công | Đóng gói nguyên tham chiếu đối tượng `self`/`this` vào closure | **Disjoint Field Capture (RFC 2229)**: chỉ mượn hoặc di chuyển đúng đường dẫn trường thực sự dùng |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Dùng `.unwrap_or(expensive())` thay vì `.unwrap_or_else(|| expensive())` (Đánh giá háo hức vs Lười biếng)**:
   - ❌ **Đối mẫu**: Viết `config.timeout.unwrap_or(load_default_timeout_from_disk())` hoặc `cache.unwrap_or(String::from("fallback"))`. Vì tham số của `unwrap_or` là một giá trị thuần túy chứ không phải closure, Rust buộc phải **tính toán hoặc cấp phát Heap ngay lập tức** biểu thức dự phòng ở mọi lần gọi — kể cả khi `config.timeout` đã có giá trị `Some(...)`!
   - ✅ **Chuẩn mực**: Dùng **`unwrap_or_else(|| ...)`** (hoặc `ok_or_else`, `or_insert_with`) nhận một **`FnOnce() -> T`** lười biếng bất cứ khi nào giá trị dự phòng cần gọi hàm, định dạng `format!`, cấp phát `String`/`Vec`, hoặc ghi log. Chỉ dùng `unwrap_or` cho hằng số rẻ tiền như số nguyên `0`, `false` hoặc `&'static str`.
2. **Ép buộc `F: Fn` hoặc `Box<dyn Fn>` khi `F: FnOnce` / `F: FnMut` hoặc Generic đã đủ**:
   - ❌ **Đối mẫu**: Đòi hỏi `F: Fn() -> T` cho một hàm chỉ chạy tác vụ dự phòng đúng một lần, hoặc viết `fn filter_items(items: &[i32], pred: &dyn Fn(&i32) -> bool)` chỉ để tránh viết cú pháp generic — làm người dùng không thể truyền closure `move` tiêu thụ dữ liệu ở trường hợp đầu và mất khả năng nội tuyến ở trường hợp sau.
   - ✅ **Chuẩn mực**: Áp dụng nguyên tắc đối xứng API: ưu tiên **`F: FnOnce(...)`** cho callback chạy 1 lần, **`F: FnMut(...)`** cho vòng lặp/tích lũy (`run_with_retry`, `fold_batch`), và dùng **Generics `<F>` / `impl Fn*`** làm mặc định; chỉ chuyển sang `Box<dyn Fn*>` khi cần chứa tập hợp closure khác kiểu trong cùng một `Vec` như `EventBus`.
3. **Đặt `let x = expr; move || use(x)` lồng vào vòng lặp hoặc viết closure dư thừa `|x| foo(x)`**:
   - ❌ **Đối mẫu**: Viết `events.iter().map(|p| p.channel().to_string())` hoặc `values.into_iter().map(|x| parse_id(x))` một cách máy móc dù hàm đã khớp chữ ký hoàn toàn, hoặc dùng `.clone()` toàn bộ struct lớn trước khi `move` trong khi closure chỉ cần đọc một chuỗi nhỏ.
   - ✅ **Chuẩn mực**: Rút gọn các closure bọc 1-1 dư thừa thành **lối viết tên hàm (*point-free*)** `values.into_iter().map(parse_id)` (mục tiêu kiểm tra của `clippy::redundant_closure`); khi dùng `move`, chỉ `.clone()` đúng trường dữ liệu tối thiểu hoặc tận dụng Bắt giữ Tách rời Trường của Rust 2024 trước khi tạo closure.
4. **Dùng con trỏ hàm `fn(...)` ở API công khai thay cho `impl Fn(...)`**:
   - ❌ **Đối mẫu**: Định nghĩa `pub fn transform_all(data: &[i64], f: fn(i64) -> i64)` cho một thư viện Rust thuần túy mà không cần giao tiếp FFI. Tham số `fn(...)` chặn đứng mọi closure có bắt giữ cấu hình ngưỡng từ môi trường (`|x| x + offset`), làm mất tính linh hoạt của người gọi.
   - ✅ **Chuẩn mực**: Chỉ dùng `fn(...)` khi thực sự cần bảng hàm đồng nhất siêu gọn hoặc ranh giới FFI (`apply_stateless`), còn lại luôn mở cửa bằng **`impl Fn(i64) -> i64`** (hoặc `FnMut`) để nhận được **cả** hàm thuần `fn`, closure không bắt giữ **lẫn** closure bắt giữ ngữ cảnh.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Hãy chạy tuần tự 5 thí nghiệm độc lập dưới đây để tự tay kiểm chứng từng quy luật của closure từ phân cấp trait, kích thước ABI thực tế, bắt giữ tách rời trường cho tới bus sự kiện đa hình và đa luồng:

### Thí nghiệm 1: Phân loại Trait Tự động (`Fn`, `FnMut`, `FnOnce`) & Phân cấp Siêu Trait

```rust
fn run_fn<F: Fn() -> i32>(f: F) -> i32 {
    f() + f() // Gọi 2 lần qua `&self`: đòi hỏi `Fn`
}

fn run_fn_mut<F: FnMut() -> i32>(mut f: F) -> i32 {
    f() + f() // Gọi 2 lần qua `&mut self`: nhận được cả `Fn` lẫn `FnMut`
}

fn run_fn_once<F: FnOnce() -> String>(f: F) -> String {
    f() // Gọi tối đa 1 lần qua `self`: nhận được cả `Fn`, `FnMut` và `FnOnce`
}

fn main() {
    let base = 21;
    let pure_read = || base; // Cài đặt Fn + FnMut + FnOnce
    assert_eq!(run_fn(pure_read), 42);
    assert_eq!(run_fn_mut(pure_read), 42); // Fn tự động thỏa mãn FnMut!

    let mut acc = 10;
    let mutate_env = || {
        acc += 5;
        acc
    }; // Chỉ cài FnMut + FnOnce
    assert_eq!(run_fn_mut(mutate_env), 15 + 20);
    assert_eq!(acc, 20);

    let secret = String::from("ONE-TIME-KEY");
    let consume_env = || secret; // Trả thẳng sở hữu `secret` -> chỉ cài `FnOnce`!
    assert_eq!(run_fn_once(consume_env), "ONE-TIME-KEY");
    println!("Thí nghiệm 1 đạt chuẩn phân cấp Fn : FnMut : FnOnce!");
}
```

### Thí nghiệm 2: Đo Bố cục Bộ nhớ ABI Thực tế (`ZST 0B` vs `fn 8B` vs `&String 8B` vs `move 24B` vs `Box<dyn Fn> 16B`)

```rust
use std::mem::{size_of, size_of_val};

fn main() {
    let w = size_of::<usize>(); // 8 byte trên hệ thống 64-bit
    let host = String::from("Gateway-VN");
    let owned = String::from("Token-Owned");

    let stateless = |x: i64| x * 2;
    let fn_ptr: fn(i64) -> i64 = stateless; // Non-capturing closure ép kiểu sang `fn`
    let borrow_closure = || host.len();
    let move_closure = move || owned.len();

    assert_eq!(size_of_val(&stateless), 0); // Zero-Sized Type!
    assert_eq!(size_of_val(&fn_ptr), w);
    assert_eq!(size_of_val(&borrow_closure), w);
    assert_eq!(size_of_val(&move_closure), size_of::<String>()); // 3 * w = 24B
    assert_eq!(size_of::<Box<dyn Fn()>>(), 2 * w); // Fat Pointer = 16B

    assert_eq!(fn_ptr(21), 42);
    assert_eq!(borrow_closure(), 10);
    assert_eq!(move_closure(), 11);
    println!("ABI sizes: ZST={}B, fn={}B, &String={}B, move={}B, dyn={}B",
        size_of_val(&stateless), size_of_val(&fn_ptr),
        size_of_val(&borrow_closure), size_of_val(&move_closure), size_of::<Box<dyn Fn()>>());
}
```

### Thí nghiệm 3: `move` trên `Copy` vs Non-`Copy`, Nhà máy `-> impl FnMut`, & Bắt giữ Tách rời Trường (Rust 2024)

```rust
struct Session {
    logs: Vec<String>,
    secret: String,
    region: &'static str,
}

fn make_limiter(limit: usize) -> impl FnMut(usize) -> bool {
    let mut left = limit;
    move |cost| {
        if cost <= left {
            left -= cost;
            true
        } else {
            false
        }
    }
}

fn main() {
    // 1. `move` trên biến Copy tạo bản sao độc lập
    let mut counter = 5usize;
    let snapshot = move || counter * 10;
    counter += 100;
    assert_eq!(snapshot(), 50);
    assert_eq!(counter, 105);

    // 2. Trả về `impl FnMut`
    let mut allow = make_limiter(10);
    assert!(allow(6));
    assert!(!allow(5));
    assert!(allow(4));

    // 3. Disjoint Field Capture: chỉ mượn `&mut sess.logs`, giữ nguyên `sess.secret`
    let mut sess = Session {
        logs: Vec::new(),
        secret: String::from("KEY-99"),
        region: "HCM",
    };
    let mut append_log = |msg: &str| sess.logs.push(format!("[{}] {msg}", sess.region));
    append_log("init");

    let secret_moved = sess.secret; // Hợp lệ vì `append_log` không động vào `secret`!
    append_log("ready");
    assert_eq!(secret_moved, "KEY-99");
    assert_eq!(sess.logs, vec!["[HCM] init", "[HCM] ready"]);
    println!("Thí nghiệm 3 thành công trọn vẹn!");
}
```

### Thí nghiệm 4: Bus Điều phối Đa hình `Box<dyn Fn>`, `Box<dyn FnMut>` và Xả `Box<dyn FnOnce>` bằng `.drain(..)`

```rust
fn main() {
    let mut processed = 0usize;
    let secret = String::from("FINAL-KEY");

    let observers: Vec<Box<dyn Fn(&str) -> String>> = vec![
        Box::new(|ev| format!("AUDIT:{ev}")),
        Box::new(|ev| format!("LEN:{}", ev.len())),
    ];

    let mut mutators: Vec<Box<dyn FnMut(&str)>> = vec![
        Box::new(|ev| processed += ev.len()),
    ];

    let mut once_hooks: Vec<Box<dyn FnOnce() -> String>> = vec![
        Box::new(move || format!("REVOKE:{secret}")),
    ];

    let obs_out: Vec<String> = observers.iter().map(|f| f("PAY")).collect();
    for m in &mut mutators {
        m("PAY");
    }
    let once_out: Vec<String> = once_hooks.drain(..).map(|f| f()).collect();

    assert_eq!(obs_out, vec!["AUDIT:PAY", "LEN:3"]);
    assert_eq!(once_out, vec!["REVOKE:FINAL-KEY"]);
    assert!(once_hooks.is_empty());
    drop(mutators); // NLL tự giải phóng &mut processed ngay sau vòng lặp, có thể bỏ dòng này
    assert_eq!(processed, 3);
    println!("Thí nghiệm 4: obs={obs_out:?} | once={once_out:?} | processed={processed}");
}
```

### Thí nghiệm 5: Áp dụng Thực chiến — `unwrap_or_else`, Bộ Thử lại `FnMut` & Đa luồng `std::thread::spawn`

```rust
use std::thread;

fn retry<Op>(max_tries: u32, mut op: Op) -> Result<String, String>
where
    Op: FnMut(u32) -> Result<String, String>,
{
    let mut last_err = String::from("chưa chạy");
    for n in 1..=max_tries {
        match op(n) {
            Ok(v) => return Ok(v),
            Err(e) => last_err = e,
        }
    }
    Err(last_err)
}

fn main() {
    // 1. Lazy fallback với `unwrap_or_else` (`FnOnce`)
    let cached: Option<String> = Some(String::from("hit"));
    let mut built_fallback = false;
    let val = cached.unwrap_or_else(|| {
        built_fallback = true;
        String::from("miss")
    });
    assert_eq!(val, "hit");
    assert!(!built_fallback); // Thân closure không hề chạy khi đã có `Some`!

    // 2. Bộ thử lại ghi đếm số lần gọi bằng `FnMut`
    let mut calls = 0u32;
    let outcome = retry(3, |attempt| {
        calls += 1;
        if attempt < 3 { Err(format!("lỗi #{attempt}")) } else { Ok(String::from("OK-200")) }
    });
    assert_eq!(outcome, Ok(String::from("OK-200")));
    assert_eq!(calls, 3);

    // 3. Đẩy closure `move` sang luồng độc lập (`FnOnce + Send + 'static`)
    let payload = String::from("Hệ thống Rust");
    let handle = thread::spawn(move || payload.chars().count());
    assert_eq!(handle.join().unwrap(), 13);
    println!("Thí nghiệm 5 hoàn tất thành công!");
}
```

> **Mã nguồn chuẩn thực hành đầy đủ (`code/ch15/src/main.rs`)**: Cài đặt hoàn chỉnh Hệ thống Điều phối Sự kiện & Hook Đa hình không `unsafe` (`#![forbid(unsafe_code)]`), `0` `#[allow(dead_code)]`, chia tách sạch thành ba mô-đun `events`, `dispatcher` và `hooks` với **24 unit tests** tất định ngoại tuyến. Chạy `cd code && cargo run -p ch15` và `cd code && cargo test -p ch15` để kiểm chứng toàn bộ.

### Giải phẫu Kiến trúc Crate `ch15` & Bất biến Cần Kiểm chứng

Crate `code/ch15/src/main.rs` đóng gói toàn bộ lý thuyết Chương 15 thành một động cơ điều phối sự kiện cổng thanh toán hoàn chỉnh gồm ba mô-đun liên kết chặt chẽ:

1. **Mô-đun `events` (Bất biến Miền, Thẻ Một Lần & Tách rời Trường)**:
   - `DispatchError` liệt kê toàn bộ trạng thái thất bại nghiệp vụ (`EmptyTaskName`, `BlankChannel`, `BlankSecret`, `ZeroPayload`, `ZeroRetries`, `ZeroQuota`, `MaxAttemptsExceeded`) kèm `Display` và `std::error::Error` (`test_24`).
   - `EventPacket` khóa các trường ở chế độ riêng tư, ép khởi tạo qua `EventPacket::new` để cắt khoảng trắng tên kênh và từ chối gói `0` byte (`test_01`).
   - `OneTimeToken` cố ý **không cài `Clone` và không cài `Copy`**: muốn xem trước an toàn chỉ đọc qua `masked_preview(&self)` (`Fn`/`FnMut`), còn giải phóng giá trị bí mật bắt buộc đi qua `consume(self)` — biến mọi closure gọi `token.consume()` thành `FnOnce` thuần túy (`test_02`).
   - `DisjointWorkspace` cung cấp ba trường độc lập (`metrics_log`, `secret_token`, `readonly_tag`) để chứng minh Bắt giữ Tách rời Trường của Rust 2024: một closure `FnMut` đẩy dữ liệu vào `metrics_log` và đọc `readonly_tag` không hề ngăn cản việc chuyển quyền sở hữu `secret_token` sang một closure `FnOnce` khác (`test_03`).
2. **Mô-đun `dispatcher` (Ba Giao ước `Fn`/`FnMut`/`FnOnce`, Nhà máy `-> impl Fn*`, Con trỏ `fn`, ABI & Đa luồng)**:
   - Bộ ba hàm nền tảng `exec_read<F: Fn()>`, `exec_mutate<F: FnMut(usize)>` và `exec_consume<F: FnOnce()>` kiểm chứng tên tác vụ hợp lệ và trả về `DispatchTrace` tất định (`test_04`..`test_09`).
   - Hai hàm `make_channel_filter` (`-> impl Fn`) và `make_rate_limiter` (`-> Result<impl FnMut, DispatchError>`) chứng minh sự tách bạch giữa `move` và trait: cùng dùng `move`, bộ lọc chỉ đọc vẫn đạt `Fn`, còn bộ giới hạn tốc độ trừ dần hạn mức đạt `FnMut` (`test_10`..`test_13`).
   - `fold_batch` và `run_with_retry` minh họa cách hai closure `FnMut` độc lập (`operation` và `on_attempt`) phối hợp trong một vòng lặp có xử lý lỗi biên (`test_14`..`test_16`).
   - `apply_stateless`, `inspect_closure_layout` và `run_parallel_lengths` xác thực lần lượt: ép kiểu closure không bắt giữ sang con trỏ `fn`, kích thước chính xác `0B / 8B / 24B / 16B` trên ABI 64-bit, và yêu cầu `Send + 'static` của `std::thread::spawn` (`test_17`..`test_19`).
3. **Mô-đun `hooks` (Bus Sự kiện Đa hình `Box<dyn Fn*>` & Vòng đời `'a`)**:
   - `EventBus<'a>` lưu trữ ba hàng đợi dị chủng riêng biệt (`Box<dyn Fn(...) + 'a>`, `Box<dyn FnMut(...) + 'a>`, `Box<dyn FnOnce(...) + 'a>`), cho phép hook vừa có thể `move` dữ liệu `'static` vừa có thể mượn thẳng biến trên Stack như `&mut byte_sum` trong phạm vi `'a` (`test_20`, `test_21`).
   - Phương thức `flush_once_hooks(&mut self)` rút quyền sở hữu các `Box<dyn FnOnce>` bằng `Vec::drain(..)` để kích hoạt đúng một lần, bảo đảm lần xả thứ hai luôn rỗng; còn `finalize(self)` tiêu thụ cả `EventBus` để xả nốt mọi hook cuối phiên và xuất `BusSummary` (`test_22`, `test_23`).

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Bảng dưới đây tổng hợp các mã lỗi `rustc` kinh điển nhất khi thao tác với Closure, Capture Traits và vòng đời `FnMut`:

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục nhanh |
|---|---|---|---|
| **E0525** | `expected a closure that implements the 'Fn' trait, but this closure only implements 'FnMut'` (hoặc `'FnOnce'`) | Hàm đích yêu cầu `F: Fn(...)` nhưng thân closure lại sửa biến môi trường (`FnMut`) hoặc tiêu thụ nó (`FnOnce`). | Nới rộng ràng buộc hàm thành `F: FnMut(...)` hoặc `F: FnOnce(...)`, hoặc ngừng sửa/tiêu thụ biến ngoài trong thân closure. |
| **E0373** | `closure may outlive the current function, but it borrows '...', which is owned by the current function` | Trả về closure (`-> impl Fn`) hoặc đẩy vào `thread::spawn` nhưng closure chỉ mượn biến cục bộ trên Stack sắp bị hủy. | Thêm từ khóa **`move`** trước tham số closure (`move || ...`) để chuyển quyền sở hữu vào bên trong closure. |
| **E0382** | `use of moved value: '...'` (hoặc `borrow of moved value`) | Đã chuyển quyền sở hữu biến vào trong một closure `move` (hoặc closure `FnOnce` đã tiêu thụ nó), sau đó vẫn cố dùng lại biến ở ngoài. | Bỏ `move` nếu chỉ cần mượn ngắn hạn, dùng `.clone()` / `Arc::clone()` trước khi `move`, hoặc tách trường trên struct. |
| **E0507** | `cannot move out of '...', a captured variable in an 'FnMut' closure` | Bên trong closure `Fn` hoặc `FnMut` (có thể chạy nhiều lần), bạn lại thực hiện hành động di chuyển/tiêu thụ (`self`) một biến đã bắt giữ. | Chỉ đọc qua tham chiếu `&`, dùng `.clone()` trước khi di chuyển, hoặc chuyển hàm gọi sang ràng buộc `FnOnce` nếu chỉ gọi 1 lần. |
| **E0596** | `cannot borrow '...' as mutable, as it is not declared as mutable` | Biến chứa một closure `FnMut` được khai báo bằng `let` thay vì `let mut`, trong khi gọi `FnMut` cần `&mut self`. | Thêm từ khóa `mut` khi gán biến giữ closure: `let mut counter = ...;`. |
| **E0502 / E0499** | `cannot borrow '...' as immutable/mutable because it is also borrowed as mutable` | Đọc biến gốc hoặc tạo closure `FnMut` thứ hai trong khi closure `FnMut` thứ nhất vẫn còn giữ mượn `&mut` và còn được gọi ở phía dưới. | Sắp xếp lại thứ tự để mọi lời gọi closure kết thúc trước khi đọc biến ngoài (tận dụng NLL), tách trường, hoặc dùng `Cell`/`RefCell`. |

### Chẩn đoán Thực tế: Lỗi Thiếu `move` (`E0373`) & Hạ cấp `FnMut` (`E0525`)

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (minh họa trực tiếp `E0373` và `E0525`):
fn make_greeter(name: String) -> impl Fn() {
    || println!("Xin chào, {name}") // Lỗi E0373: mượn `name` cục bộ khi thoát hàm!
}

fn call_twice<F: Fn()>(f: F) {
    f();
    f();
}

fn main() {
    let g = make_greeter(String::from("Rust"));
    g();

    let mut count = 0;
    let inc = || { count += 1; }; // Closure này chỉ cài `FnMut`, không cài `Fn`!
    call_twice(inc);              // Lỗi E0525!
}
```

Đầu ra chẩn đoán nguyên bản từ trình biên dịch `rustc`:

```text
error[E0373]: closure may outlive the current function, but it borrows `name`, which is owned by the current function
 --> src/main.rs:2:5
  |
2 |     || println!("Xin chào, {name}")
  |     ^^                      ---- `name` is borrowed here
  |     |
  |     may outlive borrowed value `name`
  |
note: closure is returned here
 --> src/main.rs:2:5
  |
2 |     || println!("Xin chào, {name}")
  |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
help: to force the closure to take ownership of `name` (and any other referenced variables), use the `move` keyword
  |
2 |     move || println!("Xin chào, {name}")
  |     ++++

error[E0525]: expected a closure that implements the `Fn` trait, but this closure only implements `FnMut`
  --> src/main.rs:15:15
   |
15 |     let inc = || { count += 1; };
   |               ^^   ----- closure is `FnMut` because it mutates the variable `count` here
   |               |
   |               this closure implements `FnMut`, not `Fn`
16 |     call_twice(inc);
   |     ---------- --- the requirement to implement `Fn` derives from here
   |     |
   |     required by a bound introduced by this call
   |
note: required by a bound in `call_twice`
  --> src/main.rs:5:18
   |
 5 | fn call_twice<F: Fn()>(f: F) {
   |                  ^^^^ required by this bound in `call_twice`
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ
1. **Closure là Struct Vô danh Zero-Cost**: `rustc` tổng hợp mỗi closure thành một `struct` riêng chứa các biến bắt giữ (từ `0` byte ZST nếu không bắt giữ, đến các trường `&T`, `&mut T` hoặc `T` trực tiếp trên Stack); chi phí đa hình động `16`-byte Fat Pointer chỉ phát sinh khi chủ động dùng `dyn Fn*`.
2. **Hai Trục Độc Lập**: Thân closure làm gì với biến (chỉ đọc -> `Fn`, sửa đổi -> `FnMut`, tiêu thụ -> `FnOnce`) quyết định **hợp đồng trait** theo phân cấp `Fn : FnMut : FnOnce`; còn từ khóa `move` quyết định **quyền sở hữu trước khi chạy** (không làm một closure chỉ đọc bị hạ cấp khỏi `Fn`).
3. **Bắt giữ Tách rời Trường (*Disjoint Field Capture*)**: Trong Rust 2024, closure chỉ khóa hoặc di chuyển đúng đường dẫn trường mà thân nó chạm tới, cho phép các trường độc lập khác trên cùng `struct` vẫn đọc hoặc di chuyển song song an toàn.
4. **Hợp đồng Mở rộng & Bẫy `FnMut`**: Luôn chọn ràng buộc nhẹ nhất mà hàm nhận thực sự cần (`FnOnce` cho gọi 1 lần, `FnMut` cho vòng lặp, `Fn` cho gọi bất biến/chia sẻ); lưu ý phép mượn `&mut` của `FnMut` bắt đầu lúc tạo closure và tự giải phóng sau lần gọi cuối nhờ NLL.
5. **Con trỏ `fn`, `-> impl Fn` & Đa hình `Box<dyn Fn*>`**: Closure không bắt giữ ép kiểu tự nhiên sang `fn(...)`; trả closure ra ngoài hàm hoặc đẩy vào `std::thread::spawn` bắt buộc dùng `move`; còn `Vec<Box<dyn FnOnce()>>` kích hoạt linh hoạt từng phần tử đúng 1 lần qua `.drain(..)`.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Phân loại Trait, `move` chỉ đọc & Hàm bậc cao `call_n_times`)**:
   Viết một hàm `call_n_times<F>(n: usize, action: F) -> Vec<String>` nhận `F: Fn(usize) -> String` (gọi `action(i)` với `i` từ `1..=n`). Sau đó chứng minh bằng mã nguồn rằng một closure gắn **`move`** bắt giữ một `String` tiền tố (`prefix`) nhưng thân chỉ đọc `&prefix` vẫn truyền được trơn tru vào `call_n_times` và trả về đúng kết quả.
2. **Bài tập 2 (Trung bình — Nhà máy `-> impl FnMut`, Mượn NLL & Hàng đợi `Box<dyn FnOnce>`)**:
   - Viết hàm `make_running_average() -> impl FnMut(f64) -> f64` dùng `move` đóng gói trạng thái tổng tích lũy và số lượng mẫu để mỗi lần gọi với một số mới sẽ trả về giá trị trung bình cộng cập nhật.
   - Viết cấu trúc `OneShotQueue` bọc `Vec<Box<dyn FnOnce() -> String>>` có hai phương thức `push<F: FnOnce() -> String + 'static>(&mut self, job: F)` và `execute_all(&mut self) -> Vec<String>` dùng `.drain(..)` thực thi và xóa sạch hàng đợi trong một lần xả duy nhất.
3. **Bài tập 3 (Nâng cao — Tích hợp API `ch15`: `DisjointWorkspace`, `dispatcher` & `EventBus`)**:
   Viết một mô-đun `mod custom_gateway` tích hợp trực tiếp với `events`, `dispatcher` và `hooks` trong `code/ch15/src/main.rs`:
   - Tạo một `DisjointWorkspace` với thẻ `OneTimeToken::new("GATE-900", 12)` và chuỗi gói `EventPacket` gồm các kênh `"card"` và `"bank"`.
   - Lọc riêng các gói thuộc kênh `"card"` có kích thước `>= 128` byte bằng nhà máy `dispatcher::make_channel_filter` và `dispatcher::filter_events`.
   - Dùng một closure `FnMut` thông qua `dispatcher::exec_mutate` để ghi nhật ký trực tiếp vào `workspace.metrics_log`, sau đó tách riêng `workspace.secret_token` đưa vào `hooks::EventBus::register_once_hook`, kết hợp một `register_observer` (`Fn`) và một `register_mutator` (`FnMut`) đếm số gói phát đi, rồi gọi `finalize()` và kiểm chứng toàn bộ số liệu trên `BusSummary`.

---

### Gợi ý & Lời giải

<details>
<summary><b>Bài tập 1 — Gợi ý</b></summary>

Dùng `(1..=n).map(|i| action(i)).collect()` (hoặc `action` trực tiếp nếu nhận `usize`) bên trong `call_n_times`. Khi tạo closure `move |i| format!("{prefix}#{i}")`, dù `prefix` bị di chuyển vào closure, thân closure chỉ mượn đọc `&prefix` nên nó vẫn tự động cài đặt `Fn(usize) -> String`.
</details>

<details>
<summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
fn call_n_times<F>(n: usize, action: F) -> Vec<String>
where
    F: Fn(usize) -> String,
{
    (1..=n).map(action).collect()
}

fn main() {
    let prefix = String::from("MSG");
    // Dùng `move` lấy quyền sở hữu `prefix`, nhưng thân chỉ ĐỌC -> vẫn đạt chuẩn `Fn`!
    let formatter = move |idx: usize| format!("{prefix}-{idx:02}");

    let out = call_n_times(3, formatter);
    assert_eq!(out, vec!["MSG-01", "MSG-02", "MSG-03"]);
    println!("Kết quả Fn + move: {out:?}");
}

#[test]
fn test_sol1_move_read_only_implements_fn() {
    let tag = String::from("NODE");
    let res = call_n_times(2, move |i| format!("{tag}:{i}"));
    assert_eq!(res, vec!["NODE:1", "NODE:2"]);
}
```
</details>

<details>
<summary><b>Bài tập 2 — Gợi ý</b></summary>

Trong `make_running_average`, khai báo `let mut sum = 0.0; let mut count = 0usize;` rồi trả về `move |x: f64| { sum += x; count += 1; sum / count as f64 }`. Với `OneShotQueue`, dùng `self.jobs.drain(..).map(|job| job()).collect()` trong `execute_all`.
</details>

<details>
<summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
fn make_running_average() -> impl FnMut(f64) -> f64 {
    let mut sum = 0.0_f64;
    let mut count = 0usize;
    move |value: f64| {
        sum += value;
        count += 1;
        sum / count as f64
    }
}

struct OneShotQueue {
    jobs: Vec<Box<dyn FnOnce() -> String>>,
}

impl OneShotQueue {
    fn new() -> Self {
        Self { jobs: Vec::new() }
    }

    fn push<F>(&mut self, job: F)
    where
        F: FnOnce() -> String + 'static,
    {
        self.jobs.push(Box::new(job));
    }

    fn execute_all(&mut self) -> Vec<String> {
        self.jobs.drain(..).map(|job| job()).collect()
    }
}

fn main() {
    let mut avg = make_running_average();
    assert!((avg(10.0) - 10.0).abs() < 1e-9);
    assert!((avg(20.0) - 15.0).abs() < 1e-9);
    assert!((avg(30.0) - 20.0).abs() < 1e-9);

    let token_a = String::from("ALPHA");
    let token_b = String::from("BETA");
    let mut queue = OneShotQueue::new();
    queue.push(move || format!("done:{token_a}"));
    queue.push(move || format!("done:{token_b}"));

    assert_eq!(queue.execute_all(), vec!["done:ALPHA", "done:BETA"]);
    assert!(queue.execute_all().is_empty());
    println!("Trung bình tích lũy và OneShotQueue hoạt động chính xác!");
}

#[test]
fn test_sol2_running_avg_and_oneshot_queue() {
    let mut avg = make_running_average();
    assert!((avg(4.0) - 4.0).abs() < 1e-9);
    assert!((avg(8.0) - 6.0).abs() < 1e-9);

    let mut q = OneShotQueue::new();
    let s = String::from("KEY");
    q.push(move || s);
    assert_eq!(q.execute_all(), vec!["KEY"]);
    assert!(q.execute_all().is_empty());
}
```
</details>

<details>
<summary><b>Bài tập 3 — Gợi ý</b></summary>

Nhập các mô-đun `events::{DisjointWorkspace, EventPacket, OneTimeToken}`, `dispatcher::{exec_mutate, filter_events, make_channel_filter}` và `hooks::{BusSummary, EventBus}` từ `super::*`. Ghi vào `ws.metrics_log` bằng `exec_mutate`, sau đó di chuyển riêng `ws.secret_token` vào `bus.register_once_hook(move || token.consume())`.
</details>

<details>
<summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
mod custom_gateway {
    use super::dispatcher::{exec_mutate, filter_events, make_channel_filter};
    use super::events::{DisjointWorkspace, DispatchError, EventPacket, OneTimeToken};
    use super::hooks::{BusSummary, EventBus};

    pub fn run_gateway_scenario() -> Result<(Vec<String>, usize, BusSummary), DispatchError> {
        let token = OneTimeToken::new("GATE-900", 12)?;
        let mut ws = DisjointWorkspace::new("VN-Card-Cluster", token)?;

        let packets = vec![
            EventPacket::new(1, "card", 64)?,
            EventPacket::new(2, "card", 256)?,
            EventPacket::new(3, "bank", 512)?,
            EventPacket::new(4, "card", 128)?,
        ];

        let card_filter = make_channel_filter("card", 128);
        let matched = filter_events(&packets, card_filter);
        assert_eq!(matched.len(), 2);

        exec_mutate(
            "audit_card_batch",
            |step| {
                let pkt = matched[step - 1];
                let entry = format!("{}:id={}", ws.readonly_tag, pkt.id());
                ws.metrics_log.push(entry.clone());
                entry
            },
            matched.len(),
        )?;

        let mut dispatched_count = 0usize;
        let token_for_close = ws.secret_token;
        let summary = {
            let mut bus = EventBus::new("Card-Pipeline")?;
            bus.register_observer(|pkt| format!("CARD#{}({}B)", pkt.id(), pkt.payload_bytes()));
            bus.register_mutator(|_| {
                dispatched_count += 1;
            });
            bus.register_once_hook(move || format!("CLOSED:{}", token_for_close.consume()));

            for pkt in &matched {
                let logs = bus.emit(pkt);
                assert_eq!(logs.len(), 1);
            }
            bus.finalize()
        };

        Ok((ws.metrics_log, dispatched_count, summary))
    }
}

fn main() {
    let (metrics, count, summary) = custom_gateway::run_gateway_scenario().unwrap();
    assert_eq!(
        metrics,
        vec!["VN-Card-Cluster:id=2", "VN-Card-Cluster:id=4"]
    );
    assert_eq!(count, 2);
    assert_eq!(summary.observer_runs, 2);
    assert_eq!(summary.once_hooks_flushed, 1);
    assert_eq!(summary.commit_reports, vec!["CLOSED:GATE-900"]);
    println!("Tích hợp gateway_scenario thành công: {} sự kiện!", count);
}

#[test]
fn test_sol3_custom_gateway_integration() {
    let (metrics, count, summary) = custom_gateway::run_gateway_scenario().unwrap();
    assert_eq!(metrics.len(), 2);
    assert_eq!(count, 2);
    assert_eq!(summary.bus_name, "Card-Pipeline");
    assert_eq!(summary.commit_reports, vec!["CLOSED:GATE-900"]);
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. John Hughes — *Why Functional Programming Matters* (The Computer Journal 32(2), 1989): tính mô-đun hóa nhờ hàm bậc cao và tính lười.
2. Paul Hudak — *Conception, Evolution, and Application of Functional Programming Languages* (ACM Computing Surveys 21(3), 1989).
3. Rust Standard Library Docs — *`std::iter::Iterator` & Closure Capturing (`Fn`, `FnMut`, `FnOnce`)* (<https://doc.rust-lang.org/std/iter/>).
