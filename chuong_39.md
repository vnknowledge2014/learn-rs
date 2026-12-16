# Chương 39: Kiểm chứng an toàn bộ nhớ Rust vs Unsafe Rust & FFI (Rust Memory Safety Verification vs Unsafe Rust & FFI)

## Giới thiệu & Mục tiêu học tập

Trong hơn ba thập kỷ thống trị của lập trình hệ thống bằng C và C++, phần lớn các lỗ hổng bảo mật nghiêm trọng nhất đều xoay quanh một bài toán tưởng như đơn giản: bảo đảm mỗi con trỏ luôn trỏ tới một vùng nhớ hợp lệ, còn sống, đúng kiểu và đúng biên giới kích thước. Các thống kê bảo mật dài hạn từ *Microsoft Security Response Center (MSRC)* và dự án trình duyệt *Chromium* cho thấy xấp xỉ **70% các lỗ hổng nghiêm trọng (CVE)** bắt nguồn từ sai sót an toàn bộ nhớ (*Memory Safety*). Một minh chứng kinh điển làm rung chuyển hạ tầng Internet toàn cầu là lỗ hổng **Heartbleed (CVE-2014-0160)** trong thư viện OpenSSL viết bằng C: chỉ vì thiếu kiểm tra khớp giữa độ dài khai báo trong gói tin mạng với độ dài dữ liệu thực tế trên Heap, máy chủ có thể đọc vượt biên tới 64 kilobyte bộ nhớ lân cận và làm rò rỉ khóa bí mật ra bên ngoài.

Thế nhưng, câu trả lời của Rust không phải là nhốt lập trình viên vào một hộp cát đóng kín hoàn toàn. Một ngôn ngữ lập trình hệ thống thực thụ bắt buộc phải giao tiếp được với thanh ghi phần cứng ánh xạ bộ nhớ (MMIO), điều khiển bộ cấp phát trang của hệ điều hành, chạy các chỉ thị vector SIMD, xây dựng cấu trúc dữ liệu không khóa (*lock-free*), và gọi trực tiếp hàng tỷ dòng mã C/C++ hiện có thông qua **Giao diện Hàm Ngoại lai (*Foreign Function Interface — FFI*)**. Chính tại giao điểm căng thẳng giữa "an toàn tuyệt đối" và "quyền kiểm soát phần cứng trần trụi", Rust đặt ra từ khóa **`unsafe`**. Khác với định kiến phổ biến rằng `unsafe` là "công tắc tắt trình biên dịch", `unsafe` thực chất là một **cơ chế đánh dấu ranh giới chứng minh**: tại những nơi bộ kiểm tra tĩnh (*Borrow Checker*) không đủ thông tin để tự chứng minh tính đúng đắn, trách nhiệm chứng minh được chuyển giao minh bạch sang tay con người thông qua các **bất biến an toàn (*Safety Invariants*)**.

Ngay cả trong lịch sử của chính Rust, bài học về ranh giới giữa an toàn bộ nhớ và vòng đời tài nguyên cũng từng trả giá bằng một sự cố nổi tiếng: **Leakpocalypse** vào tháng 5 năm 2015, ngay trước thềm phát hành Rust 1.0. Cộng đồng phát hiện hàm `std::thread::scoped` cũ dựa vào giả định rằng hàm hủy `Drop` của đối tượng giữ khóa luồng *chắc chắn* sẽ chạy trước khi biến địa phương hết tầm vực. Khi kết hợp với chu trình tham chiếu `Rc` hoặc hàm an toàn `std::mem::forget`, người dùng hoàn toàn có thể bỏ qua bước `Drop` đó bằng 100% mã Safe Rust, khiến luồng con vẫn truy cập dữ liệu ngăn xếp của luồng cha sau khi khung ngăn xếp đã bị hủy (*Use-After-Free*). Sự cố ấy đã định hình nên triết lý nền tảng của Rust hiện đại: **rò rỉ bộ nhớ là hành vi an toàn (*safe*)**, và mọi vỏ bọc `unsafe` đạt chuẩn (*sound*) tuyệt đối không được đặt sinh mạng bộ nhớ của mình vào giả định rằng `Drop` luôn luôn thực thi.

Tiếp nối trực tiếp nền tảng về Quyền sở hữu và Di chuyển ở [Chương 06](./chuong_06.md), cơ chế Vay mượn và quy tắc *Aliasing XOR Mutability* từ [Chương 07](./chuong_07.md), Thời gian sống ở [Chương 08](./chuong_08.md), bố cục bộ nhớ và byte đệm của `struct`/`enum` tại [Chương 09](./chuong_09.md) và [Chương 10](./chuong_10.md), con trỏ hàm thuần túy `fn(...)` ở [Chương 17](./chuong_17.md), Con trỏ thông minh và bài học *Leakpocalypse* từ [Chương 27](./chuong_27.md), cũng như không gian địa chỉ ảo và Tam đại hiểm họa tham nhũng bộ nhớ tại [Chương 37](./chuong_37.md)–[Chương 38](./chuong_38.md), chương này tháo rời toàn bộ cơ chế kiểm chứng bộ nhớ của Rust 2024 khi bước qua ranh giới `unsafe` và FFI. Nền tảng này là hành trang bắt buộc trước khi bạn xây dựng công cụ quét mạng đa luồng ở [Chương 40](./chuong_40.md) và bộ phân tích gói tin không sao chép, giải mã tệp nhị phân ELF/PE tại [Chương 41](./chuong_41.md). Mọi thuật ngữ Việt–Anh trong bài đều được chuẩn hóa tại [Bảng thuật ngữ](./GLOSSARY.md).

Mục tiêu học tập của chương này:
- Phân biệt kiểm chứng tĩnh của Safe Rust với nghĩa vụ chứng minh thủ công trong Unsafe Rust.
- Vận dụng đúng năm siêu năng lực của từ khóa `unsafe` trên nền tảng Rust 2024.
- Thiết kế vỏ bọc an toàn duy trì bất biến bộ nhớ qua `NonNull`, `Drop` và `Send`/`Sync`.
- Xây dựng cầu nối FFI chuẩn C bằng `extern "C"`, `#[repr(C)]`, `CString` và `catch_unwind`.
- Nhận diện Hành vi bất định và kiểm chứng quyền mượn con trỏ theo mô hình Miri.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Để cảm nhận rạch ròi sự khác biệt giữa kiểm chứng tự động của Safe Rust, không gian trách nhiệm của `unsafe`, cánh cổng hải quan FFI và vai trò của công cụ kiểm định Miri, hãy quan sát ba mô hình trực quan dưới đây:

```text
┌──────────────────────────────────────────────────────────────────────────────────────────┐
│      HÌNH TƯỢNG HÓA: TRẠM BIẾN ÁP CAO THẾ, CỬA KHẨU FFI & THANH TRA ĐỘT XUẤT MIRI        │
├──────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                          │
│ [1] VỎ BỌC AN TOÀN (SAFE ABSTRACTION WRAPPER): TỦ ĐIỆN CÔNG NGHIỆP & CÔNG TẮC DÂN DỤNG   │
│     ┌──────────────────────────────────────────────────────────────────────────────────┐ │
│     │ BÊN NGOÀI (Safe Rust): Phích cắm chuẩn, cầu dao chống giật, trẻ em chạm vẫn OK   │ │
│     ├──────────────────────────────────────────────────────────────────────────────────┤ │
│     │ CỬA KHÓA KỸ THUẬT (unsafe { ... }): Chỉ kỹ sư kiểm tra đủ điều kiện mới mở       │ │
│     │   • Lõi thanh đồng 220 kV (Raw Pointers *mut u8 / NonNull<u8> / alloc)           │ │
│     │   • Quy tắc bất biến: Mọi vỏ bọc phải kín điện TRƯỚC khi trả điều khiển ra ngoài │ │
│     └──────────────────────────────────────────────────────────────────────────────────┘ │
│                                                                                          │
│ [2] CỬA KHẨU QUỐC TẾ (FOREIGN FUNCTION INTERFACE — FFI): LUẬT RUST VS LUẬT C             │
│     Lãnh thổ Rust (Kiểm soát chặt)  ◄═════ CỬA KHẨU `extern "C"` ═════► Lãnh thổ C       │
│       • Cân đo & đóng kiện chuẩn: `#[repr(C)]`, `#[repr(i32)]`, `CString` (`\0`)       │ │
│       • Trạm kiểm tra biên giới : Kiểm tra null, kiểm tra độ dài, rào chắn panic      │  │
│                                                                                          │
│ [3] THANH TRA MẬT MIRI (STACKED BORROWS): THẺ NIÊM PHONG QUYỀN TRUY CẬP KHO HÀNG         │
│     • Chồng thẻ niêm phong trên kiện hàng: [Chủ gốc] -> [Thẻ đọc #2] -> [Thẻ sửa #3]     │
│     • Hễ chủ gốc ký xuất kho sửa hàng -> Mọi thẻ đọc cũ lập tức BỊ HỦY HIỆU LỰC!         │
│     • Nhân viên nào lén dùng thẻ cũ đã hủy -> Bị Miri bắt quả tang Undefined Behavior!   │
└──────────────────────────────────────────────────────────────────────────────────────────┘
```

- **Trạm biến áp cao thế và công tắc dân dụng (`unsafe` vs Safe Wrapper)**: Hệ thống điện trong căn hộ của bạn giống hệt **Safe Rust**: mọi ổ cắm đều được bọc nhựa cách điện, có tiếp địa và aptomat tự ngắt khi quá tải, nên người dùng phổ thông bật tắt thoải mái mà không cần hiểu định luật Ohm. Nhưng sâu bên trong trạm biến áp ngoài phố, dòng điện phải chạy qua những thanh đồng trần mang điện áp hàng trăm kilovolt (**con trỏ thô và lời gọi cấp phát bộ nhớ trần**). Từ khóa `unsafe` giống như ổ khóa cánh cửa thép dẫn vào phòng cao thế: nó không làm biến mất nguy cơ giật điện, mà buộc người mở khóa phải đeo găng tay cách điện và ký cam kết an toàn (`// SAFETY: ...`). Một khi kỹ sư đấu nối xong, đóng tủ điện, kiểm tra vỏ bọc cách điện kín kẽ rồi mới đưa ra một chiếc công tắc bật tắt đơn giản bên ngoài (**Safe Abstraction Wrapper** như `Vec<T>`, `SafeRawBuffer`), mọi người dùng Safe Rust bên ngoài lại được bảo vệ tuyệt đối.
- **Cửa khẩu hải quan quốc tế (FFI Boundary)**: Hãy xem Rust như một quốc gia có kỷ luật giao thông và tiêu chuẩn đóng gói hàng hóa cực kỳ khắt khe, còn C/C++ là quốc gia láng giềng nơi xe tải tự do chở hàng rời không gắn nhãn kiểm định. Khi hai nước giao thương qua cửa khẩu `extern "C"`, xe hàng từ Rust sang C phải đóng thùng theo kích thước thống nhất quốc tế (`#[repr(C)]`), gắn tem kết thúc chuỗi bằng byte `0` (`CString`) và tuyệt đối không mang "hành lý phát nổ" qua biên giới (chặn đứng `panic!` bằng `catch_unwind`). Ngược lại, mọi kiện hàng từ C đi vào lãnh thổ Rust phải qua máy soi X-quang tại trạm hải quan: kiểm tra con trỏ khác `null`, xác thực độ dài bộ đệm, kiểm tra mã lỗi `i32` hợp lệ thay vì tin mù quáng vào lời khai của tài xế.
- **Thanh tra mật Miri và chồng thẻ niêm phong (*Stacked Borrows*)**: Trong thế giới C, chỉ cần một con trỏ nằm trong phạm vi bộ nhớ đã cấp phát thì mọi thao tác đọc/ghi qua nó đều được coi là hợp lệ. Nhưng trình tối ưu hiện đại của Rust và LLVM đòi hỏi kỷ luật nghiêm ngặt hơn thế nhiều: tại mỗi thời điểm, quyền sử dụng ô nhớ được xếp thành một chồng thẻ niêm phong. Khi bạn phát hành thẻ đọc chung (`&T`) rồi sau đó chủ sở hữu lại thực hiện ghi đè (`&mut T`), mọi thẻ đọc cũ đang lưu hành tự động bị thu hồi giá trị pháp lý. Cố tình quét thẻ cũ sau thời điểm đó sẽ đánh lừa bộ tối ưu hóa của trình biên dịch và bị trình thông dịch Miri thổi còi ngay lập tức.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Kiểm chứng Tĩnh trong Safe Rust vs Hợp đồng Chứng minh Thủ công & Bài học *Leakpocalypse*

Để hiểu vì sao tồn tại ranh giới giữa Safe Rust và Unsafe Rust, cần nhìn thẳng vào giới hạn toán học của mọi trình phân tích tĩnh (*static analysis*). Theo định lý Rice trong khoa học máy tính, không tồn tại thuật toán tổng quát nào có thể quyết định mọi tính chất ngữ nghĩa không tầm thường của một chương trình bất kỳ tại thời điểm biên dịch. Nếu trình biên dịch Rust cố gắng *chứng minh tự động* mọi thuật toán hợp lệ, nó buộc phải hoặc là trở nên cực kỳ chậm, hoặc là từ chối quá nhiều cấu trúc dữ liệu hiệu năng cao như danh sách liên kết hai chiều xâm nhập (*intrusive doubly linked list*), mảng chia lát cắt song song, hay cây chỉ mục không khóa.

Rust giải quyết bài toán này bằng chiến lược phân chia hai tầng minh bạch:

1. **Tầng Safe Rust (Kiểm chứng Tự động Bảo thủ — Conservative Static Verification)**: Bộ kiểm tra kiểu và trình kiểm tra mượn (*Borrow Checker*) áp đặt một tập luật đủ chặt — sở hữu duy nhất, *Aliasing XOR Mutability*, kiểm tra vòng đời NLL, kiểm tra biên lát cắt lúc chạy, và suy luận tự động `Send`/`Sync`. Bất kỳ chương trình nào vượt qua được các quy tắc này đều được **bảo đảm toán học** là không bao giờ gây ra Hành vi bất định (*Undefined Behavior — UB*), với cái giá chấp nhận là trình biên dịch sẽ từ chối một số chương trình thực ra đúng nhưng khó chứng minh tĩnh.
2. **Tầng Unsafe Rust (Chứng minh Thủ công — Manual Proof Obligation)**: Khi lập trình viên cần hiện thực hóa một mẫu truy cập mà Borrow Checker không nhìn thấy sự an toàn (chẳng hạn chia một lát cắt `&mut [u8]` thành hai phần không giao nhau, hay nhận con trỏ thô từ phần cứng), họ sử dụng `unsafe` để nói với `rustc`: *"Hãy tin tôi ở đoạn mã nhỏ này; tôi đã tự chứng minh rằng mọi tiền điều kiện an toàn đều được thỏa mãn."*

Từ đây xuất hiện khái niệm quan trọng nhất của toàn bộ kỹ thuật kiểm chứng bộ nhớ Rust: **Tính Đúng đắn Toàn vẹn (*Soundness*)**. Một thư viện hoặc mô-đun chứa mã `unsafe` được gọi là **sound** khi và chỉ khi **không tồn tại bất kỳ cách sử dụng Safe Rust công khai nào** — dù với đầu vào quái dị, thứ tự gọi hàm đảo lộn, thoát sớm bằng `?`, `panic!`, hay chạy đua đa luồng — có thể kích hoạt Hành vi bất định. Ngược lại, nếu người dùng hoàn toàn không viết chữ `unsafe` nào mà vẫn làm chương trình bị *Use-After-Free*, *Data Race* hay đọc bộ nhớ chưa khởi tạo khi gọi hàm công khai của bạn, thì lỗi **soundness** đó 100% thuộc về tác giả của mã `unsafe`, không phải người gọi!

Để phân tích tính *sound*, cộng đồng kiểm chứng Rust (tiêu biểu là công trình của Ralf Jung thuộc dự án RustBelt và Miri) tách biệt rạch ròi hai tầng bất biến:

- **Bất biến Hợp lệ (*Validity Invariant*)**: Là điều kiện tối thiểu mà mọi giá trị của một kiểu dữ liệu `T` **bắt buộc phải thỏa mãn tại mọi thời điểm giá trị đó tồn tại**, ngay cả khi không ai đọc tới nó. Ví dụ: một biến `bool` chỉ được mang giá trị bit `0x00` hoặc `0x01` (nếu chứa byte `0x02` là UB tức thì); một tham chiếu `&T` hoặc `&mut T` bắt buộc phải khác `null`, căn chỉnh đúng bội số của `align_of::<T>()`, trỏ tới vùng nhớ còn sống đủ `size_of::<T>()` byte, và đối với `&mut` thì không được có bí danh chồng lấn; một giá trị `NonNull<u8>` bắt buộc khác `0`. Phá vỡ bất biến hợp lệ tạo ra **UB ngay lập tức**, không cần đợi tới câu lệnh sử dụng phía sau.
- **Bất biến An toàn (*Safety Invariant*)**: Là điều kiện do từng kiểu dữ liệu hoặc mô-đun tự đặt ra nhằm bảo vệ các khối `unsafe` bên trong, nhưng **không nhất thiết phải đúng tại từng chỉ thị máy trung gian** bên trong mô-đun đó. Ví dụ: với kiểu chuẩn `str`, dữ liệu bên trong *hợp lệ* miễn là một lát byte `&[u8]` hợp lệ (validity invariant), nhưng *bất biến an toàn* của `str` yêu cầu chuỗi byte đó phải là UTF-8 hợp lệ để phương thức `str::chars()` hoạt động đúng; với `SafeRawBuffer`, bất biến an toàn đòi hỏi `capacity == layout.size() > 0` và toàn bộ `0..capacity` byte đã được khởi tạo trước khi bất kỳ phương thức công khai nào trả về.

Một hệ quả kiến trúc sống còn chảy thẳng từ định nghĩa trên là: **ranh giới thực sự của `unsafe` là ranh giới Mô-đun (*Module Boundary*), chứ không phải cặp ngoặc nhọn `unsafe { ... }`!** Hãy hình dung một mô-đun chứa `SafeRawBuffer` hoàn hảo, nhưng hôm sau một lập trình viên thêm vào một hàm **hoàn toàn không có từ khóa `unsafe`** mang tên `pub fn set_capacity(&mut self, cap: usize) { self.capacity = cap; }`. Hàm mới này trông vô hại về mặt cú pháp Safe Rust, nhưng nó phá vỡ bất biến `capacity <= vùng nhớ cấp phát thật`, biến các khối `unsafe` ở `read_byte` và `write_byte` thành lỗ hổng đọc/ghi vượt biên ngay lập tức! Vì thế, khi kiểm toán an toàn một crate Rust, kỹ sư bảo mật không bao giờ chỉ đọc các dòng nằm trong `unsafe { ... }` — họ phải kiểm toán **toàn bộ mô-đun** có khả năng chạm vào các trường riêng tư (*private fields*) liên quan.

Cũng chính khái niệm *Soundness* này giải thích trọn vẹn sự kiện **Leakpocalypse** tháng 5/2015. Trước Rust 1.0, hàm `std::mem::forget` từng được đánh dấu là `unsafe` vì nhiều tác giả nghĩ rằng giữ một biến ra khỏi `Drop` có thể phá vỡ bất biến an toàn. Đáng tiếc, trong Safe Rust, hai con trỏ đếm `Rc<RefCell<Node>>` trỏ vòng tròn vào nhau ([Chương 27](./chuong_27.md)) có thể gây rò rỉ bộ nhớ vĩnh viễn mà không dùng tới bất kỳ từ khóa `unsafe` nào — nghĩa là **không thể ngăn người dùng Safe Rust bỏ qua hàm `Drop`**! Ngay lập tức, hàm `std::thread::scoped` cũ (vốn phát hành một `JoinGuard` tham chiếu tới biến Stack của luồng cha và kỳ vọng `Drop::drop` của `JoinGuard` sẽ buộc luồng cha đợi luồng con chạy xong) bị phát hiện là **unsound**: chỉ cần bọc `JoinGuard` vào một vòng `Rc` hoặc gọi `mem::forget(guard)`, luồng cha thoát khỏi hàm và thu hồi Stack trong khi luồng con vẫn đang chạy, tạo ra lỗ hổng *Use-After-Free* ngay trong Safe Rust! Từ bài học lịch sử đó, Rust chính thức biến `std::mem::forget` thành hàm an toàn (*safe*), và tới Rust 1.63 mới tái thiết kế mô hình luồng có phạm vi đúng đắn là `std::thread::scope(|s| ...)` — nơi chính hàm `scope` tự gọi `.join()` trước khi trả về, nên dù người dùng có `forget` mọi thứ bên trong closure, luồng cha vẫn không thể thoát trước khi luồng con kết thúc.

---

### 2. Năm Siêu năng lực của `unsafe` & Các Quy tắc Mới của Rust 2024

Khi đặt một đoạn mã vào trong khối `unsafe { ... }`, điều gì thực sự thay đổi bên trong trình biên dịch `rustc`? Câu trả lời có thể khiến bạn ngạc nhiên: **Borrow Checker vẫn kiểm tra mọi tham chiếu `&T` và `&mut T` gắt gao như cũ, hệ thống kiểu vẫn kiểm tra từng byte, và mọi quy tắc vòng đời vẫn giữ nguyên hiệu lực.** Từ khóa `unsafe` chỉ mở khóa đúng **5 hành động đặc quyền (*The 5 Unsafe Superpowers*)** duy nhất trong toàn bộ ngôn ngữ:

1. **Giải tham chiếu con trỏ thô (*Dereferencing Raw Pointers*)**: Trong Safe Rust, bạn được phép *tạo* con trỏ thô `*const T` và `*mut T` (ví dụ `&x as *const i32` hoặc `&raw mut x`), so sánh địa chỉ, hoặc kiểm tra `.is_null()` hoàn toàn bình thường vì những thao tác đó không đụng vào ô nhớ. Chỉ khi bạn **đọc hoặc ghi dữ liệu qua con trỏ thô** (`*ptr`, `ptr.read()`, `ptr.write()`, `ptr.add(n)`, `NonNull::as_ref()`), hành động đó mới buộc phải nằm trong khối `unsafe` vì `rustc` không thể chứng minh con trỏ khác `null`, không lơ lửng, đã căn chỉnh và không xung đột bí danh.
2. **Gọi hàm hoặc phương thức `unsafe` (*Calling an `unsafe fn` or `unsafe extern` function*)**: Khi một hàm mang nhãn `unsafe fn` (hoặc hàm ngoại lai khai báo trong `unsafe extern "C"`), hàm đó mang theo những **tiền điều kiện không thể kiểm tra lúc biên dịch** (chẳng hạn `slice::get_unchecked` đòi hỏi `index < len`, hay `CStr::from_ptr` đòi hỏi chuỗi kết thúc bằng byte `\0` hợp lệ). Đặt lời gọi trong `unsafe` thể hiện rằng người gọi đã kiểm chứng đủ các tiền điều kiện đó.
3. **Triển khai một `unsafe trait` (*Implementing an `unsafe trait`*)**: Một số giao ước hành vi như `Send`, `Sync`, hay `GlobalAlloc` không chỉ mô tả chữ ký phương thức, mà còn đặt ra cam kết toàn cục về an toàn bộ nhớ hoặc an toàn đa luồng mà bất kỳ mã Safe Rust nào khác đều có quyền tin cậy tuyệt đối (ví dụ `std::thread::spawn` tin rằng `T: Send` không gây *Data Race* khi gửi qua luồng khác). Để cài đặt các trait này bằng tay cho cấu trúc chứa con trỏ thô, bạn phải viết `unsafe impl`.
4. **Đọc hoặc ghi biến tĩnh khả biến (`static mut`)**: Một biến `static mut` tồn tại trên toàn bộ vòng đời `'static` của tiến trình và bất kỳ luồng nào cũng có thể chạm tới mà không có khóa bảo vệ (`Mutex`) hay thao tác nguyên tử (`Atomic*`). Vì đọc/ghi đồng thời biến toàn cục khả biến dễ tạo *Data Race* (vốn là UB), mọi truy cập tới `static mut` đều đòi hỏi `unsafe`.
5. **Truy cập các trường của một `union`**: Kiểu `union` cho phép nhiều trường có kiểu dữ liệu khác nhau nằm chồng lên chính xác cùng một vùng byte vật lý nhằm tương thích với cấu trúc C. Việc khởi tạo một trường là thao tác an toàn, nhưng **đọc** từ một trường của `union` luôn là `unsafe` vì trình biên dịch không tự theo dõi trường nào đang thực sự chứa dữ liệu hợp lệ tại thời điểm chạy.

Bước sang **Rust 2024 edition**, đội ngũ ngôn ngữ đã siết chặt bốn quy tắc an toàn cực kỳ quan trọng mà mọi kỹ sư hệ thống phải nắm chắc để mã nguồn không gặp lỗi biên dịch hoặc cảnh báo nghiêm trọng:

| Nâng cấp trong Rust 2024 | Hành vi cũ (Edition 2021 trở về trước) | Quy tắc mới chuẩn Rust 2024 | Lý do kỹ thuật cốt lõi |
|---|---|---|---|
| **`unsafe_op_in_unsafe_fn`** | Thân hàm `unsafe fn` tự động được coi như một khối `unsafe` khổng lồ ngầm định. | Cảnh báo mặc định (`warn`) khi thực hiện thao tác unsafe trực tiếp trong thân `unsafe fn`; chuẩn mực là bật `#![deny(unsafe_op_in_unsafe_fn)]` và bọc từng thao tác bằng `unsafe { ... }`. | Tách bạch *nghĩa vụ của người gọi* (chữ ký `unsafe fn`) với *phạm vi tác nghiệp nguy hiểm* bên trong thân hàm, tránh vô tình che giấu lỗi khi sửa mã an toàn xung quanh. |
| **`unsafe extern "C" { ... }`** | Khối `extern "C" { ... }` không có từ khóa `unsafe` ở bên ngoài. | **Bắt buộc** viết `unsafe extern "C" { ... }`. Hàm bên trong mặc định là `unsafe fn`, trừ khi tác giả cam đoan bằng `safe fn`. | Khai báo sai chữ ký hàm C gây hỏng ngăn xếp ABI dù bản thân khối khai báo không chạy lệnh máy nào; chữ `unsafe` nhắc nhở nghĩa vụ đối chiếu header C. |
| **`#[unsafe(no_mangle)]`** | Viết `#[no_mangle]` và `#[export_name = "..."]` như thuộc tính bình thường. | **Bắt buộc** viết `#[unsafe(no_mangle)]` và `#[unsafe(export_name = "...")]`. | Tắt *name mangling* có thể gây đụng độ ký hiệu liên kết (*linker symbol collision*) giữa hai thư viện khác nhau, dẫn tới nhảy nhầm hàm ở tầng mã máy. |
| **`static_mut_refs`** | Cảnh báo nhẹ khi viết `&MY_STATIC_MUT` hoặc `&mut MY_STATIC_MUT` (kể cả ẩn qua `+=` hoặc gọi phương thức). | **Lỗi biên dịch cứng** (*deny-by-default*) đối với việc tạo tham chiếu Rust tới `static mut`. Phải dùng `&raw const` / `&raw mut`, hoặc chuyển sang `Atomic*` / `Mutex`. | Tham chiếu `&mut` hứa hẹn tính độc quyền toàn cục suốt thời gian mượn — điều gần như bất khả thi để chứng minh với một biến toàn cục khả biến có thể bị chạm từ nhiều nơi. |

Hãy quan sát bảng đối chiếu quyền Aquascope `[R W O]` kết hợp chồng thẻ mượn dưới đây để thấy chính xác thời điểm kiểm chứng dịch chuyển từ trình biên dịch sang tay lập trình viên khi chuyển từ `&mut T` sang `*mut T`:

```text
MÃ NGUỒN RUST 2024                         KIỂM TRA TĨNH (rustc)        TRẠNG THÁI MƯỢN (Borrow Stack)
──────────────────────────────────────────┼────────────────────────────┼───────────────────────────────
let mut val: i32 = 10;                    │ val: [R W O]               │ [ #1 Unique(val) ]
let r_mut: &mut i32 = &mut val;           │ val: [- - -], r_mut: [R W] │ [ #1 Unique, #2 Unique(r_mut) ]
let p_raw: *mut i32 = &raw mut *r_mut;    │ p_raw: RawPtr (KHÔNG R/W!) │ [ #1, #2, #3 SharedRW(p_raw) ]
                                          │ ▲ Borrow Checker NGỪNG     │   ▲ Vẫn giữ nguyên #2 phía dưới
                                          │   theo dõi vòng đời `p_raw`│   cho tới khi `p_raw` bị ghi đè!
unsafe { *p_raw = 25; }                   │ Bắt buộc khối `unsafe`     │ Ghi qua #3 -> #3 vẫn sống
*r_mut = 30;                              │ Hợp lệ tĩnh trên `r_mut`   │ Ghi qua #2 -> XÓA SẠCH #3 (`p_raw`)!
// unsafe { *p_raw = 40; }                │ rustc KHÔNG BÁO LỖI!       │ [X] UB! #3 ĐÃ BỊ XÓA KHỎI STACK!
```

Nhìn vào hai dòng cuối cùng của sơ đồ trên, ta thấy điểm chết người nhất của con trỏ thô: câu lệnh `unsafe { *p_raw = 40; }` hoàn toàn vượt qua được trình biên dịch `rustc` mà không có một dòng cảnh báo nào, nhưng về mặt ngữ nghĩa bộ nhớ (và dưới con mắt của Miri), con trỏ `p_raw` đã mất hiệu lực vĩnh viễn ngay tại khoảnh khắc `*r_mut = 30;` thực thi!

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Xét hai tình huống thiết kế thư viện sau đây dưới góc độ **Soundness** và **Module Boundary**:

1. Trong một mô-đun chứa `pub struct SafeRawBuffer { ptr: NonNull<u8>, capacity: usize, layout: Layout }`, toàn bộ các hàm `with_capacity`, `write_byte`, `read_byte` đều đã được kiểm tra kỹ và bọc `unsafe` đúng chuẩn. Sau đó, một đồng nghiệp bổ sung một hàm **không có bất kỳ từ khóa `unsafe` nào**:
   ```rust,ignore
   pub fn shrink_reported_capacity(&mut self, new_cap: usize) {
       self.capacity = new_cap;
   }
   ```
   (Hàm này chỉ giảm hoặc thay đổi số nguyên `self.capacity` mà không gọi `realloc`, và lưu ý rằng `Drop` dùng `self.layout` để `dealloc`.) Nếu người dùng Safe Rust truyền `new_cap = 1_000_000` lớn hơn kích thước thật lúc cấp phát ban đầu là `8` byte, mô-đun này còn *sound* không?
2. Nếu một người dùng Safe Rust tạo ra `let buf = SafeRawBuffer::with_capacity(64).unwrap();` rồi gọi `std::mem::forget(buf);`, chương trình có bị Hành vi bất định (*Undefined Behavior*) không?

- **Phân tích**:
  1. **KHÔNG CÒN SOUND (Mất an toàn nghiêm trọng!)**: Dù hàm `shrink_reported_capacity` không chứa chữ `unsafe` nào, nó lại nằm **cùng mô-đun** với `SafeRawBuffer` nên có quyền sửa trường riêng tư `self.capacity`. Khi người dùng Safe Rust truyền `new_cap = 1_000_000`, phép kiểm tra biên `if offset >= self.capacity` ở `write_byte` và `read_byte` sẽ cho phép truy cập vượt quá `8` byte cấp phát thật trên Heap — dẫn tới **Heap Buffer Overflow** chỉ từ mã Safe Rust! Điều này chứng minh ranh giới kiểm toán của `unsafe` luôn là **toàn bộ mô-đun**, không phải từng khối `unsafe { ... }`. (Ngược lại, nếu hàm này chỉ thu nhỏ `capacity` xuống $\le$ kích thước ban đầu, thì *read/write* không tràn biên nhưng ta vẫn giữ `capacity == layout.size()` làm bất biến rõ ràng trong `ch39`, và mọi thay đổi kích thước phải đi qua `resize` kèm `realloc` đồng bộ `self.layout`).
  2. **KHÔNG BỊ UNDEFINED BEHAVIOR**: Gọi `std::mem::forget(buf)` chỉ bỏ qua không gọi `Drop::drop`, khiến `64` byte trên Heap bị rò rỉ cho tới khi tiến trình kết thúc. Không có con trỏ lơ lửng nào được giải tham chiếu, không có giải phóng kép nào xảy ra, và không bất biến hợp lệ nào bị vi phạm. Sau bài học *Leakpocalypse*, rò rỉ bộ nhớ được xếp vào hành vi **an toàn bộ nhớ (*memory-safe*)** dù là lỗi quản lý tài nguyên cần tránh.
</details>

---

### 3. Con trỏ thô, *Strict Provenance*, Số học Con trỏ & Thiết kế `SafeRawBuffer`

Một trong những ngộ nhận phổ biến nhất ở các lập trình viên chuyển từ C hay Assembly sang Rust hiện đại là quan điểm *"con trỏ chỉ là một số nguyên 64-bit lưu địa chỉ ô nhớ"*. Trên phần cứng CPU vật lý, thanh ghi chỉ chứa dãy 64 bit địa chỉ thật; nhưng ở tầng ngữ nghĩa của ngôn ngữ bậc cao và trình tối ưu hóa **LLVM**, một con trỏ mang theo một thông tin vô hình cực kỳ quan trọng gọi là **Nguồn gốc Con trỏ (*Pointer Provenance*)**.

*Provenance* gắn liền mỗi con trỏ với **đối tượng cấp phát (*allocated object*)** cụ thể mà nó sinh ra từ đó, cùng phạm vi quyền đọc/ghi mà trình kiểm tra mượn đã cấp. Tại sao trình biên dịch cần giữ khái niệm trừu tượng này? Vì để tối ưu hóa vòng lặp và loại bỏ phép nạp dư thừa từ RAM, LLVM giả định rằng hai con trỏ có *provenance* thuộc về **hai khối cấp phát độc lập** không bao giờ có thể chạm tới vùng nhớ của nhau — ngay cả khi về mặt số học địa chỉ, việc cộng quá giới hạn mảng `A` có thể tình cờ trỏ trùng vào địa chỉ bắt đầu của mảng `B` nằm kế bên trên Heap hoặc Stack!

Chính vì nguyên lý *Provenance* đó, số học con trỏ trong Unsafe Rust (`ptr.add(offset)` / `ptr.offset(count)`) bị ràng buộc bởi một quy tắc sắt đá tương ứng với lệnh `getelementptr inbounds` của LLVM:

- Con trỏ gốc và con trỏ kết quả sau khi cộng độ lệch **bắt buộc phải nằm trong cùng một khối cấp phát duy nhất** (tối đa được phép đứng ngay **1 byte sau phần tử cuối cùng** — gọi là vị trí *one-past-the-end* để làm mốc dừng vòng lặp, nhưng **tuyệt đối không được giải tham chiếu** tại vị trí cuối đó).
- Nếu bạn thực hiện `ptr.add(offset)` vượt ra ngoài biên của khối nhớ hiện tại (dù chỉ 1 byte qua mốc cuối rồi quay đầu lại, hoặc chưa hề giải tham chiếu giá trị), bản thân phép tính con trỏ bằng `.add()` đã lập tức kích hoạt **Undefined Behavior**! Khi cần tính toán địa chỉ thuần túy có nguy cơ ra ngoài biên mà không khẳng định `inbounds`, phải sử dụng `.wrapping_add(offset)` thay cho `.add(offset)`.
- Tương tự, để đọc địa chỉ số nguyên phục vụ hiển thị hoặc căn chỉnh lề mà không phá hỏng *provenance*, chuẩn **Strict Provenance** (ổn định chính thức từ Rust 1.84) cung cấp phương thức **`.addr()`** (đọc địa chỉ dạng `usize`) và **`.with_addr(new_addr)`** (tạo con trỏ mang địa chỉ mới nhưng **giữ nguyên *provenance* của con trỏ gốc**), thay thế dần thói quen ép kiểu hỗn độn `ptr as usize as *mut u8` vốn khiến trình phân tích Miri/CHERI mất dấu nguồn gốc. Trong `code/ch39/src/main.rs`, phương thức `SafeRawBuffer::raw_addr(&self)` và bước kiểm tra chồng lấn địa chỉ `ranges_overlap` tại ranh giới FFI đều sử dụng `.addr()` đúng chuẩn *Strict Provenance*.

Từ nền tảng trên, hãy phân tích cách chọn kiểu dữ liệu lõi cho một vỏ bọc an toàn như **`SafeRawBuffer`**:

1. **Tại sao chọn `NonNull<u8>` thay vì `*mut u8`?** Kiểu `std::ptr::NonNull<T>` là một lớp bọc mỏng xung quanh `*const T` mang bất biến hợp lệ "không bao giờ bằng `0`". Nhờ cam kết khác `0` đó, trình biên dịch kích hoạt **Tối ưu hóa Khe trống (*Null Pointer Optimization — NPO*)** như đã học ở [Chương 10](./chuong_10.md): một giá trị `Option<SafeRawBuffer>` chiếm đúng `24` hoặc `32` byte (bằng chính kích thước của `SafeRawBuffer`), không tốn thêm `8` byte đánh dấu cờ `Some`/`None`. Ngoài ra, `NonNull<T>` có tính **hiệp biến (*covariant*)** theo `T` (giống `&T`), trong khi `*mut T` là bất biến (*invariant*) — dù với `u8` không khác biệt về vòng đời, thói quen dùng `NonNull<T>` cho con trỏ sở hữu vùng nhớ Heap là chuẩn mực của toàn bộ thư viện chuẩn (`Box`, `Vec`, `String`).
2. **Bảo vệ tính toán `Layout` & Chuỗi `alloc` -> `write_bytes` -> `realloc` -> `dealloc`**:
   - Trình cấp phát toàn cục của Rust cấm nghiêm ngặt việc gọi `alloc(layout)` với kích thước `0` byte (gây UB!), và đòi hỏi `align` phải là lũy thừa của `2` sao cho tổng kích thước làm tròn lên bội số của `align` không vượt quá `isize::MAX`. Hàm `SafeRawBuffer::with_aligned_capacity` kiểm tra `capacity == 0` và `!align.is_power_of_two()` trước khi nhờ `Layout::from_size_align` kiểm tra tràn số học.
   - Ngay sau khi `alloc` trả về con trỏ khác `null`, bộ nhớ thu được từ hệ điều hành có thể chứa **dữ liệu rác chưa khởi tạo (*uninitialized memory*)**. Nếu trả ra ngoài một lát cắt `&[u8]` trực tiếp từ vùng nhớ chưa khởi tạo, bất kỳ phép đọc nào cũng gây **Undefined Behavior** (và lộ dữ liệu cũ của tiến trình!). Do đó, `SafeRawBuffer` gọi `std::ptr::write_bytes(ptr.as_ptr(), 0, capacity)` ngay lập tức để thiết lập bất biến an toàn *"100% byte trong `0..capacity` đều đã khởi tạo"*.
   - Khi mở rộng kích thước trong `resize(&mut self, new_capacity)`: nếu `realloc` thất bại và trả về `null`, vùng nhớ cũ trong `self.ptr` **vẫn còn nguyên vẹn và hợp lệ** — hàm lập tức trả lỗi `AllocationFailed` mà không ghi đè `self.ptr` thành `null`, bảo toàn trạng thái nhất quán và tránh rò rỉ hay giải phóng sai. Ngược lại, nếu mở rộng thành công (`new_capacity > self.capacity`), phần đuôi mới `[self.capacity .. new_capacity]` lại được điền `0` bằng `write_bytes` để giữ vững bất biến không bao giờ có byte chưa khởi tạo!
   - Khi thu hồi trong `Drop::drop`: bắt buộc truyền vào **chính xác `self.layout`** đã dùng lúc `alloc` hoặc lần `realloc` gần nhất. Nếu truyền sai kích thước hoặc sai căn lề khi gọi `dealloc`, danh sách khối trống (*free-list*) của trình cấp phát như `jemalloc`/`mimalloc` sẽ hỏng hóc nặng nề.
3. **Tại sao `raw_swap<T>` phải dùng `ptr::read` + `ptr::write` & Vì sao `Send`/`Sync` phải là `unsafe impl`?**
   - Trong `raw_swap<T>(a: *mut T, b: *mut T)`, nếu kiểu `T` là `String` (sở hữu Heap và có `Drop`), ta tuyệt đối không được viết `*a = std::ptr::read(b);`. Phép gán thông thường `=` sẽ chạy `Drop` lên giá trị cũ đang nằm ở `*a` — trong khi biến tạm `tmp` vừa lấy bản sao bit từ `a` vẫn đang sở hữu chính vùng Heap đó! Khi `tmp` ghi sang `b` và hết vòng đời, vùng Heap ấy sẽ bị **giải phóng hai lần (*Double Free*)**. Cặp `std::ptr::read` (chép bit ra mà *không* chạy `Drop`) và `std::ptr::write` (ghi đè bit vào mà *không* hủy giá trị cũ tại đích) chuyển giao quyền sở hữu sạch sẽ không gây giải phóng trùng. Đặc biệt, kiểm tra `if a == b { return; }` giúp tránh tự đọc và ghi đè trùng lặp khi chính người gọi truyền hai con trỏ trỏ cùng một địa chỉ.
   - Cuối cùng, `NonNull<u8>` cố tình tự đánh dấu `!Send` và `!Sync` (vì trình biên dịch không thể tự đoán một con trỏ thô đang được quản lý độc quyền hay chia sẻ không khóa). Sau khi chứng minh rằng `SafeRawBuffer` sở hữu độc nhất vùng Heap của nó, đọc qua `&self` và sửa đổi/giải phóng duy nhất qua `&mut self` đối với phần tử `u8: Send + Sync`, ta mới thực hiện `unsafe impl Send for SafeRawBuffer {}` và `unsafe impl Sync for SafeRawBuffer {}`.

---

### 4. Cầu nối FFI Chuẩn C ABI, Bố cục `#[repr(C)]`, Byte Đệm & Firewall `catch_unwind`

Khi vượt qua ranh giới **FFI** để kết nối với thư viện viết bằng C/C++ hoặc xuất hàm từ Rust cho Python/Go/C gọi vào, hai bên không còn chia sẻ mô hình sở hữu, kiểu tổng quát hay hệ thống xử lý lỗi của Rust nữa. Điểm chung duy nhất còn sót lại là **Giao diện Nhị phân Ứng dụng (*Application Binary Interface — ABI*)** cấp hệ điều hành và phần cứng (như *System V AMD64 ABI* trên Linux/macOS, *Win64 ABI* trên Windows, hay *AAPCS64* trên ARM64).

Quy ước `extern "C"` khóa cứng ba chi tiết vật lý tại biên giới hàm: tham số nào đi qua thanh ghi (`rdi`, `rsi`, `rdx`... hay `rcx`, `rdx`, `r8`...), tham số nào tràn xuống ngăn xếp Stack, giá trị trả về nằm ở đâu (`rax`/`xmm0`), và bên nào (người gọi hay hàm được gọi) chịu trách nhiệm dọn sạch khung ngăn xếp. Tuy nhiên, khớp quy ước gọi hàm mới chỉ là nửa đầu của bài toán — nửa khó khăn hơn nằm ở **bố cục dữ liệu trong RAM**.

#### Bố cục `#[repr(C)]`, Padding Bytes & Nguy cơ Rò rỉ Dữ liệu Chưa Khởi tạo

Mặc định (`#[repr(Rust)]`), trình biên dịch Rust được phép tự do **đảo thứ tự các trường** trong một `struct` để thu gọn khoảng trống căn lề (*padding*) và có quyền thay đổi cách sắp xếp qua từng phiên bản `rustc`. Điều đó tối ưu tuyệt vời cho mã nội bộ Rust, nhưng sẽ là thảm họa nếu bạn truyền con trỏ `&MyStruct` sang một hàm C vốn kỳ vọng các trường nằm đúng thứ tự khai báo trong tệp tiêu đề `.h`. Thuộc tính **`#[repr(C)]`** buộc Rust sắp xếp từng trường tuần tự từ trên xuống dưới theo đúng chuẩn C, chèn thêm các byte đệm sao cho mỗi trường đứng tại địa chỉ chia hết cho độ căn lề của nó, và làm tròn tổng kích thước `struct` lên bội số của độ căn lề lớn nhất.

Hãy quan sát sự khác biệt kích thước và vùng đệm giữa `PaddedHeader` và `CompactHeader` trong crate `ch39`:

```text
[1] PaddedHeader (#[repr(C)], size = 12 byte, align = 4 byte -> lãng phí 5 byte đệm!)
Byte:  0     1   2   3     4   5   6   7     8   9    10  11
    ┌─────┬─────────────┬─────────────────┬─────────┬──────────┐
    │ tag │   PADDING   │   payload_len   │  flags  │ PADDING  │
    │ u8  │  (3B rác!)  │       u32       │   u16   │(2B rác!) │
    └─────┴─────────────┴─────────────────┴─────────┴──────────┘
      ▲ offset 0          ▲ offset 4        ▲ offset 8

[2] CompactHeader (#[repr(C)], sắp xếp lớn -> nhỏ: size = 8 byte, align = 4 byte!)
Byte:  0   1   2   3     4   5     6     7
    ┌─────────────────┬─────────┬─────┬─────┐
    │   payload_len   │  flags  │ tag │ PAD │
    │       u32       │   u16   │ u8  │(1B) │
    └─────────────────┴─────────┴─────┴─────┘
      ▲ offset 0        ▲ offset 4 ▲ offset 6
```

Chi tiết bảo mật cực kỳ nguy hiểm nằm ở các ô **`PADDING`** màu xám trên hình vẽ: tiêu chuẩn ngôn ngữ C lẫn Rust **không bắt buộc trình biên dịch phải xóa các byte đệm này về `0`** khi khởi tạo hay gán cấu trúc! Những byte đệm đó giữ nguyên nội dung ngẫu nhiên còn sót lại từ biến trước đó trên Stack (có thể là một mảnh khóa phiên, con trỏ để vượt ASLR, hoặc dữ liệu nhạy cảm của yêu cầu khác), và ở tầng LLVM chúng mang trạng thái `uninit`/`undef`. Nếu bạn ép thô một tham chiếu `&PaddedHeader` thành lát byte `&[u8]` (bằng `slice::from_raw_parts` hoặc `transmute`) để gửi thẳng qua socket mạng hay tính hàm băm mật mã, bạn vừa dính **Undefined Behavior** do đọc bộ nhớ chưa khởi tạo, vừa tạo ra **lỗ hổng rò rỉ thông tin (*Information Disclosure*)** tương tự nhiều CVE nổi tiếng trong nhân Linux. Cách làm chuẩn xác duy nhất là đóng gói tường minh từng trường như hàm `pack_padded_header_le(&header) -> [u8; 7]`.

#### Cạm bẫy Enum Discriminant, `union` có Nhãn, Chuỗi C & Rào chắn `catch_unwind`

Ba điểm gãy FFI tiếp theo thường xuyên xuất hiện trong mã nguồn sản xuất thực tế:

1. **Enum `#[repr(i32)]` và giá trị discriminant lạ từ C**: Khi viết một hàm Rust được gọi từ C, tuyệt đối **không** nhận trực tiếp tham số kiểu `enum FfiStatus` nếu phía C có thể vô tình truyền vào một con số nguyên nằm ngoài tập biến thể hợp lệ (ví dụ `-999`). Trong Rust, bản thân việc tồn tại một giá trị `enum` có mã *discriminant* không khớp bất kỳ biến thể nào đã vi phạm **Bất biến Hợp lệ (*Validity Invariant*)** và gây UB tức thì — thậm chí trước khi câu lệnh `match` kịp chạy! Chiều an toàn khi nhận dữ liệu từ C là nhận `raw_code: i32` rồi giải mã có kiểm tra bằng `FfiStatus::from_code(raw_code)`. Ở chiều ngược lại, hàm Rust trả `#[repr(i32)] FfiStatus` ra ngoài C hoàn toàn hợp lệ vì Rust bảo đảm luôn xuất đúng mã `i32` hợp lệ (như `ch39_buf_new`).
2. **Chuỗi C (`CString`/`CStr`) & Quét Có Giới Hạn**: Chuỗi Rust `&str` lưu độ dài tường minh (`ptr + len`), luôn bảo đảm UTF-8 và được phép chứa byte `0` (`\0`) ở giữa. Chuỗi C `*const c_char` không lưu độ dài và lấy byte `\0` đầu tiên làm dấu kết thúc. Khi Rust gửi chuỗi sang C, `CString::new(s)` cấp phát bộ đệm có đuôi `\0` và từ chối ngay nếu chuỗi gốc có `\0` nằm giữa (ngăn lỗi cắt cụt chuỗi giả mạo!). Khi nhận con trỏ `*const c_char` từ C, việc gọi ngay `CStr::from_ptr(ptr)` sẽ quét bộ nhớ vô hạn cho tới khi gặp `\0` — nếu đối tác C quên đặt `\0`, lệnh quét sẽ tràn biên dữ liệu. Giải pháp phòng thủ là dùng hàm quét có chặn trên như `read_c_str_bounded(ptr, max_bytes)` kết hợp `CStr::from_bytes_until_nul` (ổn định từ Rust 1.69).
3. **Con trỏ Đục (*Opaque Handle*), Rào chắn Panic & Callback `extern "C" fn`**: Thay vì phơi bày cấu trúc nội bộ ra header C (nơi mã C có thể tự ý sửa trường riêng tư và phá vỡ bất biến mô-đun!), thư viện Rust chuẩn mực xuất một kiểu rỗng hoặc cấu trúc đục `OpaqueFfiBuffer` thông qua `Box::into_raw(Box::new(...))` rồi thu hồi đúng một lần qua `Box::from_raw(handle)`. Song song đó, mỗi điểm vào `#[unsafe(no_mangle)] pub unsafe extern "C" fn` phải giải quyết dứt điểm hai hiểm họa:
   - **Hiểm họa Panic xuyên biên giới ABI**: Nếu một khối mã Rust bên trong hàm `extern "C"` nổ `panic!` và cố gắng xổ cuộn ngăn xếp (*unwind*) xuyên qua khung hàm C không hiểu bảng ngoại lệ của Rust, hành vi theo chuẩn C ABI là không xác định (từ Rust 1.81 trở đi, `extern "C"` buộc `abort` tiến trình thay vì để lọt unwind — đánh sập toàn bộ ứng dụng chủ viết bằng Python/C/Java!). Do đó, mọi điểm vào FFI công khai đều nên bọc bằng `std::panic::catch_unwind` (hàm `ffi_guard` trong `ch39`) để bắt gọn mọi `panic!` và chuyển thành mã lỗi sạch sẽ `FfiStatus::Panicked`.
   - **Hiểm họa Chồng lấn Con trỏ (`OverlapDetected`)**: Nếu người dùng C truyền vào `ch39_buf_write(handle, ptr, len, offset)` mà `ptr` lại trỏ vào chính bên trong vùng nhớ Heap của `handle`, việc Rust tạo đồng thời `&mut OpaqueFfiBuffer` và lát cắt đọc `&[u8]` từ `ptr` sẽ vi phạm quy tắc độc quyền tham chiếu ngay lập tức! Kiểm tra dải địa chỉ bằng `ranges_overlap` trước khi dựng tham chiếu Rust giúp loại bỏ hoàn toàn kịch bản UB tinh vi này.

```text
KIẾN TRÚC RANH GIỚI FFI AN TOÀN TRONG `ch39`
──────────────────────────────────────────────────────────────────────────────────────────
  MÃ NGOẠI LAI (C / Python / Host)              RANH GIỚI `extern "C"`         RUST HEAP
  ────────────────────────────────              ──────────────────────         ─────────
  let mut h = NULL;
  ch39_buf_new(8, &mut h)       ───────────►  [1] ffi_guard(catch_unwind)
                                              [2] check `out_handle != null`
                                              [3] Box::into_raw()  ─────────►  OpaqueFfiBuffer
                                                                               (SafeRawBuffer)
  ch39_buf_write(h, ptr, 4, 0)  ───────────►  [1] ffi_guard + null checks
                                              [2] ranges_overlap() guard!
                                              [3] write_slice()    ─────────►  Ghi an toàn
  ch39_buf_visit(h, cb, data)   ◄── callback  Option<extern "C" fn(u8, *mut c_void) -> bool>
  ch39_buf_destroy(h)           ───────────►  Box::from_raw(h) -> Drop ─────►  dealloc() 1 lần!
```

Lưu ý chi tiết thanh lịch của `Option<extern "C" fn(u8, *mut c_void) -> bool>` trong hàm `ch39_buf_visit`: con trỏ hàm thuần túy `extern "C" fn(...)` (như đã khảo sát ở [Chương 17](./chuong_17.md)) cũng nhận được **Tối ưu hóa Khe trống (NPO)**, nên `Option<extern "C" fn(...)>` có kích thước nhị phân y hệt một con trỏ hàm C `void (*cb)(...)` thông thường — nơi giá trị `NULL` bên C tự động khớp nhánh `None` bên Rust và hàm thật khớp nhánh `Some(callback)`!

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Một lập trình viên viết hai hàm FFI dưới đây để giao tiếp với một thư viện C. Hãy tìm ra **tối thiểu ba lỗ hổng UB hoặc an toàn nghiêm trọng** tiềm ẩn trong đoạn mã này:

```rust,ignore
#[repr(C)]
pub struct Packet {
    pub kind: u8,
    pub length: u32,
}

#[repr(i32)]
pub enum CResult { Ok = 0, Err = 1 }

#[unsafe(no_mangle)]
pub unsafe extern "C" fn process_packet(pkt: *const Packet, status: CResult) -> *const u8 {
    let bytes = unsafe {
        std::slice::from_raw_parts(pkt as *const u8, std::mem::size_of::<Packet>())
    };
    if matches!(status, CResult::Err) {
        panic!("invalid status from C");
    }
    bytes.as_ptr()
}
```

- **Phân tích**: Có tới **4 lỗ hổng nghiêm trọng** ngay trong hàm ngắn ngủi này:
  1. **Nhận trực tiếp `status: CResult` từ C (`Validity Invariant UB`)**: Nếu phía C truyền `2` hoặc `-1` vào tham số `status`, ngay tại thời điểm đi vào thân hàm `process_packet`, bản thân giá trị `enum CResult` chứa discriminant bất hợp lệ đã kích hoạt Undefined Behavior trước cả khi `matches!` chạy. Luôn phải nhận `status_code: i32` và kiểm tra bằng `match` / `from_code`.
  2. **Ép `&Packet` sang lát byte `&[u8]` qua `size_of::<Packet>()` (`Uninitialized Padding UB` + Info Leak)**: `Packet` có `kind: u8` (1 byte) đứng trước `length: u32` (căn lề 4 byte), nên từ byte `1..4` là **3 byte padding chưa khởi tạo**. Đọc lát byte `bytes` chứa các byte đệm chưa khởi tạo vừa là UB, vừa có nguy cơ làm lộ dữ liệu cũ trên Stack nếu mảng byte này được gửi ra ngoài.
  3. **Thiếu kiểm tra con trỏ `pkt.is_null()`**: `std::slice::from_raw_parts(null, len)` với `len > 0` là UB ngay lập tức, kể cả khi bạn chưa đọc phần tử nào trong lát cắt!
  4. **Ném `panic!` trần qua ranh giới `extern "C"`**: Không có `catch_unwind` bảo vệ; khi `panic!` xảy ra bên trong `extern "C"`, chương trình chủ (host C/Python) sẽ bị ép sập (`abort`) tức khắc thay vì nhận về mã lỗi an toàn.
</details>

---

### 5. Hành vi Bất định (UB), Mô hình *Stacked Borrows* & Hệ sinh thái Công cụ Kiểm chứng

Tại sao một lỗi nhỏ như đọc vùng nhớ chưa khởi tạo hay tạo hai con trỏ `&mut` cùng trỏ một địa chỉ lại nguy hiểm tới mức được gọi là **Hành vi Bất định (*Undefined Behavior — UB*)** thay vì "chỉ trả về giá trị sai"? Lý do nằm ở cách trình biên dịch hiện đại **LLVM** tối ưu hóa mã nguồn: bộ tối ưu dựa vào giả định tuyệt đối rằng *UB không bao giờ tồn tại trên bất kỳ nhánh chạy hợp lệ nào*. Từ giả định đó, LLVM được phép thực hiện các phép suy luận mạnh tay:

- Nếu một nhánh lệnh bắt buộc dẫn tới giải tham chiếu con trỏ null, LLVM kết luận nhánh đó *"bất khả thi"* và có thể **xóa bỏ hoàn toàn nhánh kiểm tra `if ptr.is_null()`** nằm phía trước đó!
- Nếu hàm nhận hai tham chiếu `&mut u32`, LLVM gắn cờ `noalias` lên cả hai con trỏ trong IR trung gian, cho phép CPU nạp giá trị vào thanh ghi một lần và bỏ qua lệnh đọc lại từ RAM dù con trỏ kia vừa ghi đè ô nhớ đó.
- Do đó, UB không phải là lỗi cục bộ "hỏng đúng một ô nhớ"; nó phá hủy tính đúng đắn của các phép suy luận tối ưu hóa trên toàn bộ hàm, tạo ra hiện tượng *"lỗi du hành thời gian"* (chạy ở chế độ Debug thì bình thường, nhưng bật `--release` bỗng nhiên mất biến hoặc thực thi sai hoàn toàn).

Để biến những quy tắc bí danh (*aliasing*) trừu tượng đó thành mô hình kiểm chứng máy tính chạy được thực tế, nhóm nghiên cứu Rust đã xây dựng hai mô hình vận hành chính thức đứng sau công cụ **Miri**: **Stacked Borrows** (Ralf Jung và cộng sự, POPL 2020) và người kế nhiệm linh hoạt hơn đang được thử nghiệm là **Tree Borrows**. Trong `code/ch39/src/main.rs`, tầng 4 hiện thực một bộ mô phỏng **Stacked Borrows** thu gọn mang tên **`BorrowStackVerifier`** để giúp bạn quan sát từng bước dịch chuyển thẻ quyền (*Pointer Tag*) trên mỗi ô nhớ:

```text
THEO DÕI NGĂN XẾP MƯỢN (BORROW STACK) QUA 2 KỊCH BẢN TRONG `BorrowStackVerifier`
──────────────────────────────────────────────────────────────────────────────────────────
[KỊCH BẢN A: VI PHẠM KHI XEN KẼ THAM CHIẾU `&mut` VÀ `&` (Miri báo UB!)]
  1. new_owned()                ──► Stack: [ #1 Unique(root) ]
  2. s1 = derive_shared(#1)     ──► Stack: [ #1 Unique(root), #2 SharedRO(s1) ]
  3. access_read(#2)            ──► OK (#2 nằm trên stack, là SharedRO)
  4. access_write(#1)           ──► Ghi qua `Unique(#1)` => CẮT BỎ toàn bộ phần tử phía trên!
                                    Stack: [ #1 Unique(root) ]  (#2 SharedRO ĐÃ BỊ HỦY!)
  5. access_read(#2)            ──► ❌ LỖI `AliasViolation`! (Miri báo UB: tag #2 không còn!)

[KỊCH BẢN B: HAI CON TRỎ THÔ `*mut` CÙNG TẦNG `SharedReadWrite` (HỢP LỆ KHI KHÔNG XEN `&mut`)]
  1. new_owned()                ──► Stack: [ #1 Unique(root) ]
  2. p_base = derive_raw_mut(#1)──► Stack: [ #1 Unique, #2 SharedRW(p_base) ]
  3. p1 = derive_raw_mut(#2)    ──► Stack: [ #1 Unique, #2 SharedRW, #3 SharedRW(p1) ]
  4. p2 = derive_raw_mut(#2)    ──► Stack: [ #1 Unique, #2 SharedRW, #3 SharedRW, #4 SharedRW(p2) ]
  5. access_write(#3)           ──► Ghi qua `SharedRW(#3)`: giữ nguyên các anh em `SharedRW`!
  6. access_write(#4)           ──► Ghi qua `SharedRW(#4)`: HỢP LỆ!
  7. u = derive_unique(#4)      ──► Stack: [ ..., #4 SharedRW, #5 Unique(u) ]
  8. access_write(#3)           ──► Ghi qua #3 làm XÓA #5 Unique(u) ở phía trên!
                                    (Dùng #5 sau bước này -> ❌ LỖI `AliasViolation`!)
```

Hiểu rõ cơ chế này, một kỹ sư Rust chuyên nghiệp không bao giờ kiểm chứng mã `unsafe` chỉ bằng trực giác cá nhân hay chỉ chạy `cargo test` thông thường — bởi `cargo test` trên x86_64/ARM64 thường che giấu các lỗi đọc bộ nhớ rác, sai căn lề nhẹ, hay vi phạm bí danh *Stacked Borrows* chưa kịp bị LLVM khai thác! Thay vào đó, hệ sinh thái kiểm chứng an toàn bộ nhớ của Rust gồm **bốn lớp công cụ phối hợp chặt chẽ**:

1. **Miri (`cargo +nightly miri test`)**: Là trình thông dịch thực thi trực tiếp biểu diễn trung gian **MIR** (*Mid-level Intermediate Representation*) của `rustc`. Khác với CPU thật chỉ thấy dãy byte, mỗi ô nhớ trong Miri mang theo *siêu dữ liệu bóng* (*shadow memory*) ghi nhớ trạng thái "đã khởi tạo hay chưa", *provenance* của con trỏ, và toàn bộ Borrow Stack. Miri phát hiện gần như tức thì mọi lỗi *Use-After-Free*, tràn biên, truy cập sai căn lề, đọc giá trị chưa khởi tạo, tranh chấp dữ liệu đa luồng (*Data Race*), rò rỉ bộ nhớ, và vi phạm *Stacked Borrows* / *Tree Borrows* (`-Zmiri-tree-borrows`). Lưu ý giới hạn quan trọng: Miri chỉ mô phỏng được một tập nhỏ hàm hệ thống chuẩn (như `strlen` hoặc một số lời gọi OS cơ bản) và **không thể chạy xuyên vào mã nhị phân C bên ngoài** được biên dịch thành `.a`/`.so`.
2. **Trình dọn lỗi phần cứng & trình biên dịch (Sanitizers — ASan, MSan, TSan, UBSan)**: Khi dự án liên kết thư viện C/C++ thật qua FFI mà Miri không thông dịch được, các Sanitizer (`RUSTFLAGS="-Z sanitizer=address"` hoặc biên dịch cả phần C với `-fsanitize=address,undefined`) chèn mã kiểm tra thẳng vào mã máy đích để phát hiện lỗi tràn Heap, *Use-After-Free*, *Data Race* (TSan) và đọc bộ nhớ chưa khởi tạo (MSan) ngay ở tốc độ chạy gần nguyên bản trên ranh giới Rust–C.
3. **Kiểm thử Đột biến ngẫu nhiên & Chứng minh Hình thức (`cargo-fuzz` & Kani)**: `cargo-fuzz` (dựa trên *libFuzzer*) bơm hàng triệu chuỗi byte dị dạng mỗi giây vào các hàm FFI phân tích gói tin hoặc bộ giải mã `unsafe` để tìm ca làm crash hoặc kích hoạt Sanitizer. Tiến xa hơn một bậc, **Kani Rust Verifier** (do AWS phát triển, dựa trên bộ kiểm tra mô hình giới hạn CBMC) chuyển mã Rust thành các ràng buộc toán học SMT/SAT để **chứng minh trên toàn bộ không gian đầu vào có giới hạn** rằng không một tổ hợp đầu vào nào gây tràn chỉ số, giải tham chiếu null hay hoảng loạn.
4. **Kiểm toán Chuỗi cung ứng & Khai báo FFI (`bindgen`, `cbindgen`, `cargo-geiger`, `cargo-vet`)**: Dùng `bindgen` sinh tự động khai báo `unsafe extern "C"` từ tệp `.h` của C (và `cbindgen` theo chiều ngược lại) nhằm loại bỏ lỗi gõ nhầm kiểu dữ liệu tay; kết hợp `cargo-geiger` để thống kê tỷ lệ mã `unsafe` trong toàn bộ cây phụ thuộc và `cargo-vet` để lưu dấu kiểm duyệt bảo mật cho từng crate bên thứ ba.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Hãy đọc kỹ hai đoạn mã `unsafe` từng xuất hiện khá phổ biến trong các thư viện thực tế trước đây và giải thích chính xác vì sao **Miri sẽ báo Undefined Behavior** cho cả hai (ngay cả khi chạy bình thường trên máy cá nhân vẫn ra kết quả đúng):

```rust,ignore
// Đoạn A: Khởi tạo bộ đệm đọc dữ liệu tối ưu hiệu năng
fn alloc_uninit_slice(n: usize) -> Vec<u8> {
    let mut buf = Vec::with_capacity(n);
    unsafe { buf.set_len(n); } // Đặt len = n khi bộ nhớ Heap bên trong chưa khởi tạo!
    // Sau đó truyền `&mut buf` vào hàm bên ngoài như `reader.read(&mut buf)`
    buf
}

// Đoạn B: Tạo hai con trỏ thô và một tham chiếu `&mut` đan xen
fn stacked_borrows_trap() -> i32 {
    let mut x = 10;
    let r1 = &mut x;
    let p1 = r1 as *mut i32;
    let r2 = unsafe { &mut *p1 }; // Tạo `&mut` mới từ `p1`
    unsafe { *p1 = 20; }          // Ghi thẳng vào `p1`
    *r2                           // Đọc lại `r2`!
}
```

- **Phân tích**:
  - **Đoạn A (`Uninitialized Memory UB`)**: Ngay tại dòng `buf.set_len(n);`, phần tử `u8` tại `0..n` đang chứa dữ liệu rác chưa khởi tạo (*uninitialized*). Dù `u8` chấp nhận mọi mẫu bit từ `0..255` sau khi đã khởi tạo, bản thân trạng thái *uninitialized* (trạng thái `poison`/`undef` của LLVM) **không phải là một giá trị `u8` hợp lệ**! Khi truyền `&mut buf` (kiểu `&mut [u8]`) vào một hàm Safe Rust bất kỳ như `reader.read(&mut buf)`, hàm đọc bên trong hoàn toàn có quyền đọc hoặc kiểm tra các byte cũ trước khi ghi đè — làm kích hoạt **UB tức thì**! Cách viết đúng chuẩn Rust 2024 là dùng `&mut [MaybeUninit<u8>]` (như `Vec::spare_capacity_mut()` hoặc `BorrowedBuf`) rồi chỉ gọi `assume_init` sau khi biết chắc số byte đã được ghi đầy đủ, hoặc điền `0` bằng `vec![0u8; n]` / `write_bytes`.
  - **Đoạn B (`Stacked Borrows UB`)**: Khi tạo `r2 = &mut *p1`, một thẻ `Unique(r2)` được đẩy lên *phía trên* `SharedRW(p1)` trên borrow stack. Khi câu lệnh tiếp theo ghi qua `p1` (`*p1 = 20;`), `p1` đứng ở tầng thấp hơn nên hành động ghi đó **xóa sổ thẻ `Unique(r2)` nằm phía trên nó**. Dòng cuối cùng `*r2` cố gắng đọc thông qua thẻ `r2` đã bị vô hiệu hóa — vi phạm trực tiếp hợp đồng độc quyền của `&mut` và bị Miri dừng ngay lập tức! Để sửa đúng, phải thực hiện xong mọi thao tác qua `p1` trước khi tái mượn `r2`, hoặc dùng trực tiếp `r2` để ghi `*r2 = 20`.
</details>

---

### 6. Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

Bảng đối chiếu dưới đây đặt thiết kế an toàn bộ nhớ, `unsafe` và FFI của Rust 2024 bên cạnh hai họ ngôn ngữ chủ đạo trong công nghiệp phần mềm:

| Tiêu chí kỹ thuật | `C / C++` | `Python / JS / Go` | `Rust 2024` |
|---|---|---|---|
| **Cơ chế kiểm chứng bộ nhớ** | Gần như không kiểm chứng tĩnh vòng đời/biên; lập trình viên tự chịu trách nhiệm toàn bộ (`~70%` CVE từ lỗi bộ nhớ). | Trình thu gom rác (*GC*) lúc chạy + kiểm tra biên mảng động; loại bỏ phần lớn UAF nhưng tốn CPU/RAM và gây trễ *GC pause*. | **Kiểm chứng tĩnh lúc biên dịch (Borrow Checker)** cho toàn bộ Safe Rust; chỉ cô lập nghĩa vụ chứng minh vào mô-đun chứa `unsafe`. |
| **Truy cập phần cứng & con trỏ trần** | Mặc định ở mọi dòng mã; không có từ khóa phân vùng ranh giới an toàn và nguy hiểm. | Rất hạn chế hoặc không có; Go có gói `unsafe` nhưng thiếu kiểu tuyến tính và kiểm tra bí danh tĩnh. | **Cô lập rõ qua 5 siêu năng lực `unsafe`** + `#![deny(unsafe_op_in_unsafe_fn)]` + `#![forbid(unsafe_code)]` cho tầng nghiệp vụ. |
| **Chi phí & độ phức tạp FFI với C** | Gần như bằng `0` (gọi trực tiếp), nhưng dễ trộn lẫn quy ước sở hữu và tràn bộ đệm xuyên module. | Chi phí chuyển đổi biên giới cao (`ctypes`/`cffi`/N-API/`cgo`), phải qua lớp marshalling hoặc giữ GIL / stack switching. | **Chi phí ABI bằng `0` (`#[repr(C)]`, `unsafe extern "C"`)**, không có runtime GC cản trở, hỗ trợ NPO và `Box::into_raw`. |
| **Mô hình bí danh & Hành vi bất định** | C/C++ có *Strict Aliasing* dễ vô tình vi phạm khi ép kiểu con trỏ; thiếu kiểm chứng mượn khiến UB ẩn rất sâu. | An toàn hơn nhờ đối tượng hộp hóa (*boxed*), nhưng Go vẫn có thể dính *Data Race* làm hỏng slice/interface header. | **Aliasing XOR Mutability** tĩnh trong Safe Rust; *Stacked/Tree Borrows* rõ ràng cho con trỏ thô và `Send`/`Sync` chặn *Data Race*. |
| **Xử lý lỗi & Ngoại lệ xuyên FFI** | C dùng mã lỗi `int` / `errno`; C++ ném exception xuyên qua `extern "C"` gây *Undefined Behavior* ngay lập tức. | Bắt buộc chuyển đổi ngoại lệ tại lớp bọc binding trước khi trả về C. | Chặn tuyệt đối unwind bằng **`catch_unwind`**, trả mã lỗi `#[repr(i32)]` và dùng `Option<extern "C" fn>` cho callback. |
| **Công cụ kiểm chứng sau biên dịch** | `Valgrind`, `ASan`, `UBSan`, `TSan`, phân tích tĩnh (nhưng thiếu dữ liệu sở hữu nên nhiều cảnh báo giả). | Kiểm thử đơn vị và race detector lúc chạy (như `go test -race`). | **Miri (MIR interpreter + Stacked Borrows)**, **Kani (formal verification)**, ASan/MSan/TSan (cho phần C FFI) và `cargo-fuzz`. |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Dùng `std::mem::transmute` bừa bãi để ép kiểu con trỏ hoặc chuyển struct có padding sang `&[u8]`**:
   - ❌ **Đối mẫu**: Viết `std::mem::transmute::<*const u8, usize>(p)` hoặc ép thô `&PaddedHeader` thành `&[u8; 12]` bằng `transmute`, vừa mất *provenance*, vừa đọc phải các byte padding chưa khởi tạo gây UB và lộ dữ liệu Stack.
   - ✅ **Chuẩn mực**: Dùng **`.cast::<Target>()`** để đổi kiểu con trỏ, **`.addr()`** / **`.with_addr(...)`** (*Strict Provenance*) để thao tác địa chỉ số nguyên, và đóng gói từng trường tường minh (`to_le_bytes()`) khi tuần tự hóa cấu trúc có đệm.
2. **Giả định `Drop` luôn chạy để giữ bất biến an toàn bộ nhớ (*Lỗi Leakpocalypse*)**:
   - ❌ **Đối mẫu**: Tạo một guard giữ tham chiếu tới Stack rồi truyền công việc sang luồng nền với niềm tin "hàm hủy `Drop` sẽ đợi luồng nền xong trước khi thoát hàm" — người dùng Safe Rust chỉ cần gọi `std::mem::forget(guard)` là đánh sập bảo đảm đó.
   - ✅ **Chuẩn mực**: Thiết kế mọi vỏ bọc `unsafe` sao cho ngay cả khi bị `std::mem::forget`, hệ thống chỉ rò rỉ tài nguyên chứ **tuyệt đối không gây Use-After-Free hay Data Race** (theo mẫu `std::thread::scope` đóng khung vòng đời ở điểm bao ngoài).
3. **Tin vào dữ liệu thô nhận từ C (`enum`, con trỏ, chuỗi) mà không kiểm tra ranh giới**:
   - ❌ **Đối mẫu**: Khai báo `unsafe extern "C"` nhận thẳng `enum FfiStatus` hoặc truyền ngay con trỏ `*const c_char` từ C vào `CStr::from_ptr` và ép `#[repr(C)]` không kiểm tra `is_null()` hay độ dài tối đa.
   - ✅ **Chuẩn mực**: Luôn nhận mã nguyên thủy `i32`/`u8` rồi dùng `from_code()` kiểm tra hợp lệ; luôn kiểm tra `.is_null()`, kiểm tra chồng lấn địa chỉ (`ranges_overlap`), giới hạn độ dài chuỗi bằng `CStr::from_bytes_until_nul`, và bọc mọi `extern "C"` entrypoint bằng `catch_unwind`.
4. **Dùng `&mut T` trực tiếp lên `static mut` hoặc giữ thân `unsafe fn` không có khối `unsafe` nội bộ**:
   - ❌ **Đối mẫu**: Viết `unsafe fn foo(p: *mut u8) { *p = 1; }` không có `unsafe { ... }` bên trong và không chú thích `// SAFETY:`, hoặc lấy `&mut GLOBAL_COUNTER` trực tiếp gây lỗi `static_mut_refs` trên Rust 2024.
   - ✅ **Chuẩn mực**: Bật `#![deny(unsafe_op_in_unsafe_fn)]`, viết tài liệu `# Safety` cho mọi `pub unsafe fn`, đặt từng thao tác nguy hiểm vào khối `unsafe { ... }` nhỏ nhất kèm bình luận `// SAFETY:`, và thay thế `static mut` bằng `Atomic*` / `Mutex` (hoặc `&raw mut` có khóa đồng bộ khi cần minh họa cơ chế thô).
5. **Giải tham chiếu `&mut [u8]` chưa khởi tạo khi cấp phát bộ đệm hoặc chia mảng song song**:
   - ❌ **Đối mẫu**: Gọi `Vec::with_capacity(n)` rồi `set_len(n)` để điền dữ liệu sau, hoặc ép hai `*mut T` thành hai `&mut [u8]` cùng trỏ một vùng nhớ để tối ưu tốc độ.
   - ✅ **Chuẩn mực**: Khởi tạo bằng `write_bytes` / `MaybeUninit<u8>` trước khi tạo lát cắt `&[u8]`/`&mut [u8]`, và dùng `split_at_mut` (hoặc cặp `from_raw_parts_mut` chứng minh được hai miền chỉ số không giao nhau) để giữ nguyên tính độc quyền của từng phần.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Năm thí nghiệm độc lập dưới đây bóc tách từng trụ cột của chương, biên dịch và chạy sạch sẽ trên chuẩn Rust 2024 mà không cần thư viện ngoài:

### Thí nghiệm 1: Năm Siêu năng lực của `unsafe` trên chuẩn Rust 2024

```rust
use std::os::raw::c_char;

// Siêu năng lực #4: Biến tĩnh khả biến (Rust 2024 dùng `&raw mut` / `&raw const` thay cho `&mut`)
static mut EVENT_SEQ: u32 = 0;

// Siêu năng lực #2: Hàm ngoại lai qua `unsafe extern "C"`
unsafe extern "C" {
    fn strlen(s: *const c_char) -> usize;
}

// Siêu năng lực #3: Giao ước `unsafe trait`
unsafe trait AuditedMarker {
    fn tag(&self) -> &'static str;
}

struct VerifiedBlock(*const u8);
// SAFETY: `VerifiedBlock` chỉ kiểm tra `.is_null()` và tuyệt đối không giải tham chiếu con trỏ thô.
unsafe impl AuditedMarker for VerifiedBlock {
    fn tag(&self) -> &'static str {
        if self.0.is_null() {
            "AuditedNullBlock"
        } else {
            "AuditedBlock"
        }
    }
}

// Siêu năng lực #5: Kiểu `union` tương thích C
#[repr(C)]
union RawRegister {
    word: u32,
    bytes: [u8; 4],
}

/// # Safety
/// `ptr` phải hợp lệ, căn chỉnh cho `u32` và không có tham chiếu khác đồng thời.
unsafe fn bump_and_add(ptr: *mut u32, delta: u32) -> u32 {
    // Rust 2024 (`unsafe_op_in_unsafe_fn`): vẫn cần khối `unsafe` nội bộ tường minh!
    // SAFETY: Tiền điều kiện của hàm bảo đảm `ptr` hợp lệ để đọc và ghi.
    unsafe {
        *ptr += delta;
        *ptr
    }
}

fn main() {
    // 1 + 2: Con trỏ thô và gọi `unsafe fn`
    let mut counter = 10u32;
    let raw_ptr = &raw mut counter;
    let updated = unsafe { bump_and_add(raw_ptr, 5) };
    assert_eq!(updated, 15);

    // 2 (FFI): Gọi hàm C `strlen`
    let cstr = std::ffi::CString::new("Rust2024").unwrap();
    let len = unsafe { strlen(cstr.as_ptr()) };
    assert_eq!(len, 8);

    // 3: Sử dụng kiểu đã cài `unsafe trait`
    let blk = VerifiedBlock(std::ptr::null());
    assert_eq!(blk.tag(), "AuditedNullBlock");

    // 4: Truy cập `static mut` bằng `&raw mut` (tránh lỗi `static_mut_refs`)
    let seq_ptr = &raw mut EVENT_SEQ;
    let seq = unsafe {
        *seq_ptr += 1;
        *seq_ptr
    };
    assert_eq!(seq, 1);

    // 5: Đọc trường của `union`
    let reg = RawRegister { word: 0x0102_0304 };
    let low_bytes = unsafe { reg.bytes };
    assert_eq!(low_bytes, 0x0102_0304u32.to_ne_bytes());
    println!("Thí nghiệm 1 OK: Đủ 5 siêu năng lực unsafe chuẩn Rust 2024.");
}
```

### Thí nghiệm 2: Vỏ bọc An toàn `MicroArena` với `NonNull`, `Layout`, Khởi tạo `0` & NPO

```rust
use std::alloc::{Layout, alloc, dealloc};
use std::mem::size_of;
use std::ptr::NonNull;
use std::slice;

struct MicroArena {
    ptr: NonNull<u8>,
    layout: Layout,
}

impl MicroArena {
    fn new(size: usize) -> Option<Self> {
        let layout = Layout::from_size_align(size.max(1), 8).ok()?;
        // SAFETY: `layout.size() >= 1` và `align = 8` hợp lệ.
        let ptr = NonNull::new(unsafe { alloc(layout) })?;
        // SAFETY: Khởi tạo toàn bộ byte về 0 trước khi cấp quyền đọc `&[u8]`.
        unsafe { std::ptr::write_bytes(ptr.as_ptr(), 0, layout.size()) };
        Some(Self { ptr, layout })
    }

    fn as_mut_slice(&mut self) -> &mut [u8] {
        // SAFETY: Vùng nhớ `layout.size()` đã khởi tạo và thuộc độc quyền `&mut self`.
        unsafe { slice::from_raw_parts_mut(self.ptr.as_ptr(), self.layout.size()) }
    }
}

impl Drop for MicroArena {
    fn drop(&mut self) {
        // SAFETY: `self.ptr` được cấp phát bằng đúng `self.layout` trong `new`.
        unsafe { dealloc(self.ptr.as_ptr(), self.layout) };
    }
}

fn main() {
    // Nhờ `NonNull<u8>`, `Option<MicroArena>` tái sử dụng con trỏ 0x0 -> kích thước không đổi!
    assert_eq!(size_of::<Option<MicroArena>>(), size_of::<MicroArena>());

    let mut arena = MicroArena::new(16).unwrap();
    let buf = arena.as_mut_slice();
    assert!(buf.iter().all(|&b| b == 0));
    buf[0..4].copy_from_slice(b"SAFE");
    assert_eq!(&buf[0..4], b"SAFE");
    println!("Thí nghiệm 2 OK: NonNull + Layout + NPO ({} bytes).", size_of::<MicroArena>());
}
```

### Thí nghiệm 3: Giải phẫu `#[repr(C)]`, `offset_of!`, Padding Hazard & *Strict Provenance*

```rust
use std::mem::{align_of, offset_of, size_of};

#[repr(C)]
struct WireHeaderRaw {
    version: u8,    // offset 0 (kèm 3 byte padding từ 1..4!)
    length: u32,    // offset 4
    flags: u16,     // offset 8 (kèm 2 byte padding từ 10..12!)
}

#[repr(C)]
struct WireHeaderPacked {
    length: u32,    // offset 0
    flags: u16,     // offset 4
    version: u8,    // offset 6 (chỉ còn 1 byte padding ở offset 7)
}

fn main() {
    assert_eq!(size_of::<WireHeaderRaw>(), 12);
    assert_eq!(align_of::<WireHeaderRaw>(), 4);
    assert_eq!(offset_of!(WireHeaderRaw, version), 0);
    assert_eq!(offset_of!(WireHeaderRaw, length), 4);
    assert_eq!(offset_of!(WireHeaderRaw, flags), 8);

    // Sắp xếp lại trường từ lớn xuống nhỏ tiết kiệm 33% bộ nhớ (12B -> 8B)!
    assert_eq!(size_of::<WireHeaderPacked>(), 8);

    // Strict Provenance: thao tác căn chỉnh địa chỉ nhưng GIỮ NGUYÊN nguồn gốc con trỏ!
    let data = [10u64, 20, 30, 40];
    let base_ptr = data.as_ptr();
    let second_addr = base_ptr.addr() + size_of::<u64>();
    let second_ptr = base_ptr.with_addr(second_addr);
    // SAFETY: `second_ptr` giữ nguyên provenance của `data` và trỏ đúng phần tử `data[1]`.
    let val = unsafe { *second_ptr };
    assert_eq!(val, 20);
    println!("Thí nghiệm 3 OK: WireHeaderPacked=8B, Strict Provenance val={val}.");
}
```

### Thí nghiệm 4: Cầu nối Callback `Option<extern "C" fn>` & Rào chắn `catch_unwind`

```rust
use std::os::raw::c_void;
use std::panic::{AssertUnwindSafe, catch_unwind};

#[repr(i32)]
#[derive(Debug, PartialEq, Eq)]
enum ApiStatus {
    Ok = 0,
    NullCallback = -1,
    Panicked = -2,
}

#[unsafe(no_mangle)]
unsafe extern "C" fn apply_if_present(
    items: *const u8,
    len: usize,
    cb: Option<extern "C" fn(u8, *mut c_void)>,
    userdata: *mut c_void,
) -> ApiStatus {
    catch_unwind(AssertUnwindSafe(|| {
        let Some(func) = cb else {
            return ApiStatus::NullCallback;
        };
        if items.is_null() && len > 0 {
            return ApiStatus::NullCallback;
        }
        // SAFETY: Người gọi bảo đảm `items` có `len` byte đọc hợp lệ.
        let slice = if len == 0 { &[] } else { unsafe { std::slice::from_raw_parts(items, len) } };
        for &b in slice {
            func(b, userdata);
        }
        ApiStatus::Ok
    }))
    .unwrap_or(ApiStatus::Panicked)
}

extern "C" fn xor_acc(b: u8, ctx: *mut c_void) {
    if !ctx.is_null() {
        // SAFETY: `ctx` là `&raw mut state` trỏ tới `u8` cục bộ trên Stack.
        unsafe { *ctx.cast::<u8>() ^= b };
    }
}

fn main() {
    let payload = [0xAAu8, 0x55, 0x0F];
    let mut state = 0u8;
    let status = unsafe {
        apply_if_present(payload.as_ptr(), payload.len(), Some(xor_acc), (&raw mut state).cast())
    };
    assert_eq!(status, ApiStatus::Ok);
    assert_eq!(state, 0xAA ^ 0x55 ^ 0x0F);

    let missing = unsafe { apply_if_present(payload.as_ptr(), payload.len(), None, std::ptr::null_mut()) };
    assert_eq!(missing, ApiStatus::NullCallback);
    println!("Thí nghiệm 4 OK: Callback FFI XOR = 0x{state:02X}, bắt NULL an toàn.");
}
```

### Thí nghiệm 5: Chia Lát cắt Khả biến Rời nhau (`split_at_mut`) & Kiểm toán Quy tắc Mượn

```rust
use std::slice;

fn split_disjoint_mut(slice: &mut [i32], mid: usize) -> Option<(&mut [i32], &mut [i32])> {
    if mid > slice.len() {
        return None;
    }
    let len = slice.len();
    let ptr = slice.as_mut_ptr();
    // SAFETY: `[0..mid)` và `[mid..len)` hoàn toàn tách rời, nằm trọn trong khối đã khởi tạo.
    unsafe {
        Some((
            slice::from_raw_parts_mut(ptr, mid),
            slice::from_raw_parts_mut(ptr.add(mid), len - mid),
        ))
    }
}

fn main() {
    let mut values = [1, 2, 3, 4, 5];
    let (left, right) = split_disjoint_mut(&mut values, 2).unwrap();

    // Hai tham chiếu `&mut [i32]` cùng tồn tại và sửa đổi song song hoàn toàn hợp lệ
    // vì Miri xác nhận chúng trỏ tới hai miền địa chỉ KHÔNG GIAO NHAU!
    left[0] += 100;
    right[2] += 500;

    assert_eq!(values, [101, 2, 3, 4, 505]);
    assert!(split_disjoint_mut(&mut values, 6).is_none());
    println!("Thí nghiệm 5 OK: Chia lát cắt khả biến rời nhau an toàn -> {values:?}");
}
```

> **Mã nguồn chuẩn thực hành đầy đủ (`code/ch39/src/main.rs`)**: Hiện thực trọn vẹn hệ thống kiểm chứng và đóng gói `unsafe`/FFI chuẩn Rust 2024 (`#![deny(unsafe_op_in_unsafe_fn)]`, `0` `#[allow(dead_code)]`, hoàn toàn bằng thư viện chuẩn `std`) với bốn tầng kiến trúc phối hợp cùng **26 unit tests** tất định ngoại tuyến.

### Giải phẫu Kiến trúc Crate `ch39` & các Bất biến Thiết kế

Toàn bộ mã nguồn [`code/ch39/src/main.rs`](./code/ch39/src/main.rs) được tổ chức thành bốn tầng chịu trách nhiệm từ lớp dữ liệu ABI tới kiểm định quyền mượn kiểu Miri:

1. **Tầng 1 — Trạng thái FFI, Kiểm toán ABI & `union` có Nhãn (`FfiStatus`, `SafetyError`, `NativePoint`, `PaddedHeader`, `CompactHeader`, `TaggedFfiWord`)**:
   - `FfiStatus` (`#[repr(i32)]`) chuẩn hóa `12` mã kết quả từ `Ok = 0` đến `Panicked = -11` kèm phương thức `FfiStatus::from_code(i32) -> Option<Self>` để tuyệt đối không tạo ra `enum` mang giá trị lỗi khi nhận từ C. `SafetyError` cài đặt đầy đủ `Display`, `std::error::Error`, và ánh xạ `.status() -> FfiStatus`.
   - Bộ cấu trúc `NativePoint`, `PaddedHeader` (12 byte với 5 byte đệm), `CompactHeader` (8 byte với 1 byte đệm), các hàm kiểm toán `inspect_*_layout()` dựa trên `size_of`, `align_of`, `offset_of!`, và `pack_padded_header_le()` chứng minh bằng số liệu tại sao đóng gói tường minh an toàn hơn ép kiểu thô bộ nhớ.
   - `FfiWordUnion` (`#[repr(C)] union`) bọc kín bên trong `TaggedFfiWord` kèm thẻ `WordKind` (`#[repr(u8)]`): mọi truy cập đọc (`as_u64`, `as_i64`, `as_f64`, `as_bytes`) đều đối chiếu thẻ đang hoạt động trước khi chạm vào trường `union`.
2. **Tầng 2 — Vỏ bọc An toàn trên Con trỏ thô (`SafeRawBuffer`, `split_slice_mut_checked`, `raw_swap`, `safe_swap`)**:
   - `SafeRawBuffer` lưu `ptr: NonNull<u8>`, `capacity: usize`, và `layout: Layout` nhằm bảo toàn NPO (`size_of::<Option<SafeRawBuffer>>() == size_of::<SafeRawBuffer>()`). Mọi đường khởi tạo và mở rộng (`with_capacity`, `with_aligned_capacity`, `resize`) đều bảo đảm `capacity > 0`, `align.is_power_of_two()`, chống tràn `Layout`, khởi tạo sạch về `0` bằng `write_bytes`, và không phá hủy khối cũ khi `realloc` thất bại.
   - Hiện thực `Drop` hoàn trả đúng `self.layout`, kèm `unsafe impl Send` và `unsafe impl Sync` dựa trên quyền sở hữu độc nhất và phần tử `u8: Send + Sync`. Cung cấp thêm `split_slice_mut_checked`, `unsafe fn raw_swap<T>` (có khối `unsafe` nội bộ và kiểm tra `a == b`), và vỏ bọc an toàn `safe_swap<T>`.
3. **Tầng 3 — Cầu nối C ABI, Con trỏ Đục & Rào chắn Panic (`strlen`, `OpaqueFfiBuffer`, `FfiOwnedHandle`, `ffi_guard`, `static mut`)**:
   - Khai báo `unsafe extern "C" { fn strlen(...); }` (và `#[cfg(unix)] unsafe extern "C" { fn getpid() -> i32; }` tách biệt cho hệ POSIX), bọc an toàn qua `c_str_len_via_libc`, `make_c_string`, và `read_c_str_bounded` (dùng `CStr::from_bytes_until_nul` ngăn đọc tràn).
   - Bộ hàm xuất chuẩn C ABI (`#[unsafe(no_mangle)] pub unsafe extern "C" fn ch39_buf_new`, `ch39_buf_write`, `ch39_buf_read`, `ch39_buf_len`, `ch39_buf_visit`, `ch39_buf_destroy`) đều đi qua rào chắn `ffi_guard` (`catch_unwind`), kiểm tra con trỏ `null`, dùng `ranges_overlap` chặn bí danh tự chồng lấn, đếm phân bổ qua `OPAQUE_ALLOC_COUNTER` và tăng bộ đếm `static mut FFI_AUDIT_CALL_COUNT` an toàn dưới khóa `FFI_AUDIT_LOCK` bằng `&raw mut`. Phía gọi Rust sử dụng vỏ bọc RAII `FfiOwnedHandle` tự hủy qua `Drop`.
4. **Tầng 4 — Bộ Mô phỏng Kiểm chứng Ngăn xếp Mượn (`BorrowStackVerifier`)**:
   - Mô phỏng ngăn xếp quyền `[Unique, SharedReadOnly, SharedReadWrite]` gắn thẻ `PtrTag` cho từng tham chiếu/con trỏ phái sinh (`derive_unique`, `derive_shared`, `derive_raw_mut`, `access_read`, `access_write`). Tự động cắt tỉa các quyền bị thu hồi phía trên khi đọc/ghi ở tầng thấp hơn và báo lỗi `SafetyError::AliasViolation` tương tự cách Miri phát hiện UB trên các con trỏ thô đan xen.

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Dưới đây là `5` mã lỗi biên dịch kinh điển nhất bạn sẽ gặp khi làm việc với `unsafe`, con trỏ thô, luồng và `union` trong Rust 2024:

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **E0133** | ``call to unsafe function `raw_touch` is unsafe and requires unsafe block`` | Gọi hàm `unsafe fn`, hàm `unsafe extern "C"`, giải tham chiếu `*ptr`, đọc trường `union`, hay chạm `static mut` bên ngoài khối `unsafe { ... }` (hoặc trong thân `unsafe fn` mà bật `unsafe_op_in_unsafe_fn`). | Kiểm chứng đầy đủ tiền điều kiện an toàn, đặt thao tác trong khối `unsafe { ... }` hẹp nhất và thêm chú thích `// SAFETY: ...`. |
| **E0606** | ``casting `&i32` as `*mut i32` is invalid`` | Ép kiểu trực tiếp từ tham chiếu bất biến `&T` sang con trỏ thô khả biến `*mut T`. | Dùng `&mut x` / `&raw mut x` nếu biến thực sự khả biến; nếu chỉ để gọi API C không sửa dữ liệu, giữ `*const T` và dùng `.cast_mut()` có kiểm chứng (không bao giờ ghi vào vùng bất biến!). |
| **E0277** | `` `*const u8` cannot be sent between threads safely `` | Truyền con trỏ thô `*const T`, `*mut T` hoặc `NonNull<T>` qua ranh giới luồng (`std::thread::spawn`). Chúng cố ý cài `!Send + !Sync`. | Đóng gói con trỏ trong một `struct` sở hữu độc nhất hoặc đồng bộ bằng khóa, sau đó chứng minh an toàn luồng và viết `unsafe impl Send/Sync`. |
| **E0507** | ``cannot move out of `*p` which is behind a raw pointer`` | Di chuyển quyền sở hữu một kiểu không `Copy` (như `String`) bằng phép giải tham chiếu `*p` thông thường. | Dùng `std::ptr::read(p)` khi thực sự chuyển quyền sở hữu bit mà không chạy `Drop` tại nguồn, hoặc `(*p).clone()` nếu nguồn vẫn tiếp tục sở hữu bản gốc. |
| **E0740** | ``field must implement `Copy` or be wrapped in `ManuallyDrop<...>` to be used in a union`` | Đặt trường kiểu có `Drop` (như `String`, `Vec<T>`) trực tiếp vào một `union`; Rust không biết trường nào đang hoạt động nên không thể tự gọi `Drop`. | Bọc trường đó trong `std::mem::ManuallyDrop<T>` và tự viết logic giải phóng đúng biến thể đang hoạt động trong `impl Drop` của vỏ bọc ngoài. |

### Chẩn đoán Thực tế từ `rustc --edition 2024` Cho 5 Lỗi Kinh điển trên Unsafe & FFI

```rust,ignore
// ❌ ĐOẠN MÃ MINH HỌA 5 LỖI BIÊN DỊCH UNSAFE & FFI (dùng `rust,ignore` để không gãy CI):
use std::thread;

unsafe fn raw_touch(p: *mut u8) {
    unsafe { *p = 1; }
}

pub fn demo_e0133(p: *mut u8) {
    raw_touch(p);
}

pub fn demo_e0606(x: &i32) -> *mut i32 {
    x as *mut i32
}

pub struct RawHandle(*const u8);

pub fn demo_e0277(h: RawHandle) {
    thread::spawn(move || {
        let _ = h.0.is_null();
    });
}

pub unsafe fn demo_e0507(p: *const String) -> String {
    unsafe { *p }
}

#[repr(C)]
pub union BadFfiUnion {
    pub num: u64,
    pub text: String,
}
```

Đầu ra chẩn đoán nguyên bản thu được từ `rustc --edition 2024`:

```text
error[E0740]: field must implement `Copy` or be wrapped in `ManuallyDrop<...>` to be used in a union
  --> /tmp/ch39_diag.rs:30:5
   |
30 |     pub text: String,
   |     ^^^^^^^^^^^^^^^^
   |
   = note: union fields must not have drop side-effects, which is currently enforced via either `Copy` or `ManuallyDrop<...>`
help: wrap the field type in `ManuallyDrop<...>`
   |
30 |     pub text: std::mem::ManuallyDrop<String>,
   |               +++++++++++++++++++++++      +

error[E0606]: casting `&i32` as `*mut i32` is invalid
  --> /tmp/ch39_diag.rs:12:5
   |
12 |     x as *mut i32
   |     ^^^^^^^^^^^^^

error[E0277]: `*const u8` cannot be sent between threads safely
   --> /tmp/ch39_diag.rs:18:19
    |
 18 |       thread::spawn(move || {
    |       ------------- ^------
    |       |             |
    |  _____|_____________within this `{closure@/tmp/ch39_diag.rs:18:19: 18:26}`
    | |     |
    | |     required by a bound introduced by this call
 19 | |         let _ = h.0.is_null();
 20 | |     });
    | |_____^ `*const u8` cannot be sent between threads safely
    |
    = help: within `{closure@/tmp/ch39_diag.rs:18:19: 18:26}`, the trait `Send` is not implemented for `*const u8`
note: required because `h.0` is used within this closure
   --> /tmp/ch39_diag.rs:19:17
    |
 19 |         let _ = h.0.is_null();
    |                 ^^^
note: required by a bound in `spawn`
   --> /usr/local/Cellar/rust/1.100.1/lib/rustlib/src/rust/library/std/src/thread/functions.rs:128:8
    |
125 | pub fn spawn<F, T>(f: F) -> JoinHandle<T>
...
128 |     F: Send + 'static,
    |        ^^^^ required by this bound in `spawn`

error[E0133]: call to unsafe function `raw_touch` is unsafe and requires unsafe block
 --> /tmp/ch39_diag.rs:8:5
  |
8 |     raw_touch(p);
  |     ^^^^^^^^^^^^ call to unsafe function
  |
  = note: consult the function's documentation for information on how to avoid undefined behavior

error[E0507]: cannot move out of `*p` which is behind a raw pointer
  --> /tmp/ch39_diag.rs:24:14
   |
24 |     unsafe { *p }
   |              ^^ move occurs because `*p` has type `String`, which does not implement the `Copy` trait
   |
help: consider cloning the value if the performance cost is acceptable
   |
24 |     unsafe { (*p).clone() }
   |              +  +++++++++

error: aborting due to 5 previous errors
```

Hãy để ý thông báo `help` của `E0507`: `rustc` gợi ý *"consider cloning the value (`(*p).clone()`)"*. Đây là ví dụ rõ ràng về lúc lời khuyên máy móc cần được cân nhắc theo ngữ nghĩa: nếu `p` chỉ mượn dữ liệu của người khác thì `.clone()` là an toàn, nhưng nếu bạn đang hiện thực một hàm hoán đổi cấp thấp như `raw_swap`, ta muốn *chuyển quyền sở hữu không sao chép Heap* nên phải dùng `std::ptr::read(p)` kết hợp `std::ptr::write` để không tạo ra hai chủ sở hữu cho cùng một chuỗi. Với `E0133`, dạng sửa chuẩn mực luôn là xác minh tiền điều kiện trước khi bọc vào khối `unsafe` hẹp như mẫu dưới đây:

```rust
/// # Safety
/// Hàm mô phỏng thao tác cấp thấp cần được gọi sau khi xác nhận hoàn tất tiền điều kiện.
pub unsafe fn raw_disk_wipe() {
    println!("Thao tác cấp thấp được kiểm chứng đã chạy!");
}

pub fn e0133_correct() {
    // SAFETY: Mô phỏng thao tác cấp thấp không nhận con trỏ thô.
    unsafe {
        raw_disk_wipe();
    }
}
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ
1. **Ranh giới Kiểm chứng & *Leakpocalypse***: Safe Rust bảo đảm an toàn bộ nhớ lúc biên dịch qua hệ thống kiểu; Unsafe Rust chỉ mở khóa 5 siêu năng lực và đòi hỏi lập trình viên chứng minh tính đúng đắn trên **toàn bộ mô-đun** (*Safety* & *Validity Invariants*), đồng thời không bao giờ dựa vào giả định `Drop` luôn chạy để giữ *soundness*.
2. **Chuẩn an toàn Rust 2024**: Thân `unsafe fn` không tự động là khối `unsafe` (`unsafe_op_in_unsafe_fn`), khai báo ngoại lai phải viết `unsafe extern "C"`, xuất ký hiệu dùng `#[unsafe(no_mangle)]`, và cấm tạo tham chiếu Rust tới `static mut` (`static_mut_refs`).
3. **Vỏ bọc An toàn & *Strict Provenance***: Dùng `NonNull<u8>` (giữ NPO), kiểm tra `Layout` và khởi tạo sạch bằng `write_bytes` trước khi xuất `&[u8]`/`&mut [u8]`; dùng `.addr()`/`.with_addr()` giữ nguyên nguồn gốc con trỏ; và chỉ `unsafe impl Send/Sync` khi đã chứng minh độc quyền hoặc đồng bộ hóa.
4. **Cầu nối FFI Chuẩn C ABI**: Tuân thủ `#[repr(C)]`, không ép thô `struct` có byte đệm chưa khởi tạo sang `&[u8]`, nhận mã lỗi nguyên thủy `i32` trước khi giải mã sang `enum`, dùng `CString`/`CStr::from_bytes_until_nul`, quản lý con trỏ đục bằng `Box::into_raw`/`Box::from_raw`, và bọc mọi điểm vào `extern "C"` bằng `catch_unwind`.
5. **Triệt tiêu UB bằng Công cụ Kiểm chứng**: Dùng **Miri** để phát hiện đọc chưa khởi tạo và vi phạm bí danh *Stacked Borrows* / *Tree Borrows*; kết hợp **Sanitizers** (ASan/MSan/TSan) cho biên giới mã C, `cargo-fuzz` và **Kani** cho các thành phần trọng yếu.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Hoán đổi an toàn `SafeRawBuffer` & Đóng gói `CompactHeader` không lộ Padding)**:
   Sử dụng `SafeRawBuffer`, `CompactHeader`, và `safe_swap` của crate `ch39`:
   - Viết hàm `pub fn pack_compact_header_le(h: &CompactHeader) -> [u8; 7]` đóng gói tuần tự `payload_len` (4 byte little-endian), `flags` (2 byte little-endian), và `tag` (1 byte) thành mảng `7` byte cố định mà không đọc 1 byte đệm cuối của `CompactHeader`.
   - Viết hàm `pub fn swap_buffers_and_verify()` tạo hai `SafeRawBuffer` kích thước khác nhau (`4` byte và `8` byte), ghi `"RUST"` vào bộ đệm thứ nhất và `"SAFE_FFI"` vào bộ đệm thứ hai, dùng `safe_swap(&mut a, &mut b)` để tráo đổi hai bộ đệm (kiểm chứng `raw_swap` xử lý kiểu sở hữu Heap có `Drop` không gây giải phóng kép), rồi kiểm tra nội dung và dung lượng mới của cả hai trước khi tự hủy sạch sẽ.
2. **Bài tập 2 (Trung bình — Hàm FFI Tính Tổng Kiểm tra XOR & Kiểm tra Con trỏ Null / `catch_unwind`)**:
   Dựa trên kiến trúc cầu nối FFI của crate `ch39`, viết hàm xuất C ABI:
   ```rust,ignore
   #[unsafe(no_mangle)]
   pub unsafe extern "C" fn ch39_buf_xor_checksum(
       handle: *const OpaqueFfiBuffer,
       out_xor: *mut u8,
   ) -> FfiStatus
   ```
   Hàm phải sử dụng `ffi_guard` chống `panic!`, kiểm tra nếu `handle.is_null() || out_xor.is_null()` thì trả về `FfiStatus::NullPointer`, nếu hợp lệ thì tính phép XOR toàn bộ byte trong `(*handle).inner.as_slice()`, ghi kết quả vào `*out_xor` và trả về `FfiStatus::Ok`. Sau đó kiểm chứng cả trường hợp truyền `null` lẫn tính đúng trên `FfiOwnedHandle`.
3. **Bài tập 3 (Nâng cao — Kiểm toán Kịch bản Bí danh *Stacked Borrows* qua `BorrowStackVerifier`)**:
   Sử dụng `BorrowStackVerifier`, `BorrowPermission`, và `SafetyError` của `ch39`, viết hàm `audit_reborrow_conflict() -> (usize, SafetyError, usize)` thực hiện tuần tự:
   - Khởi tạo vùng nhớ gốc `root`, tạo một con trỏ thô gốc `raw_base = derive_raw_mut(root)` rồi rẽ nhánh thành hai con trỏ thô anh em `p1 = derive_raw_mut(raw_base)` và `p2 = derive_raw_mut(raw_base)`.
   - Ghi đan xen qua `p1` rồi qua `p2` (cả hai phải thành công), ghi nhận độ dài stack tại bước này (`stack_len_with_siblings`).
   - Tiếp tục tạo một tham chiếu độc quyền `uniq_ref = derive_unique(p2)` nằm trên cùng, rồi quay lại ghi trực tiếp vào con trỏ thô `p1` ở tầng dưới — khiến `uniq_ref` bị xóa khỏi borrow stack.
   - Gọi `access_read(uniq_ref)` để bắt lỗi `SafetyError::AliasViolation`, và trả về `(stack_len_with_siblings, err, sb.stack_snapshot().len())` để chứng minh chính xác số phần tử trên stack trước và sau khi thu hồi mượn độc quyền.

---

### Gợi ý & Lời giải

<details>
<summary><b>Bài tập 1 — Gợi ý</b></summary>

Dùng `h.payload_len.to_le_bytes()` và `h.flags.to_le_bytes()` để ghép từng byte vào `[u8; 7]`. Với `SafeRawBuffer`, chú ý rằng kiểu này **không** cài `Copy` hay `Clone` và có `Drop`, nên `safe_swap(&mut a, &mut b)` bên trong sẽ dùng `std::ptr::read` và `std::ptr::write` để tráo trọn vẹn cả `NonNull<u8>`, `capacity`, lẫn `layout` mà không kích hoạt `dealloc` giữa chừng.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
pub fn pack_compact_header_le(header: &CompactHeader) -> [u8; 7] {
    let len = header.payload_len.to_le_bytes();
    let flags = header.flags.to_le_bytes();
    [len[0], len[1], len[2], len[3], flags[0], flags[1], header.tag]
}

pub fn swap_buffers_and_verify() -> Result<(Vec<u8>, Vec<u8>), SafetyError> {
    let mut a = SafeRawBuffer::with_capacity(4)?;
    let mut b = SafeRawBuffer::with_capacity(8)?;
    a.write_slice(0, b"RUST")?;
    b.write_slice(0, b"SAFE_FFI")?;

    safe_swap(&mut a, &mut b);

    assert_eq!(a.capacity(), 8);
    assert_eq!(b.capacity(), 4);
    Ok((a.as_slice().to_vec(), b.as_slice().to_vec()))
}

fn main() {
    let hdr = CompactHeader {
        payload_len: 0x0102_0304,
        flags: 0xAABB,
        tag: 0x7F,
    };
    assert_eq!(
        pack_compact_header_le(&hdr),
        [0x04, 0x03, 0x02, 0x01, 0xBB, 0xAA, 0x7F]
    );

    let (first, second) = swap_buffers_and_verify().unwrap();
    assert_eq!(first, b"SAFE_FFI");
    assert_eq!(second, b"RUST");
    println!("Bài tập 1 OK: Đóng gói CompactHeader 7B và hoán đổi SafeRawBuffer an toàn.");
}
```
</details>

<details>
<summary><b>Bài tập 2 — Gợi ý</b></summary>

Bọc toàn bộ thân hàm bằng `ffi_guard(|| { ... })`. Kiểm tra `if handle.is_null() || out_xor.is_null() { return FfiStatus::NullPointer; }` trước khi giải tham chiếu. Dùng `(*handle).inner.as_slice().iter().fold(0u8, |acc, &b| acc ^ b)` rồi ghi vào `*out_xor` trong một khối `unsafe` riêng (vì Rust 2024 đòi khối `unsafe` bên trong `unsafe fn`).
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
/// # Safety
/// `handle` và `out_xor` phải khác null, căn chỉnh đúng và trỏ tới vùng nhớ hợp lệ.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ch39_buf_xor_checksum(
    handle: *const OpaqueFfiBuffer,
    out_xor: *mut u8,
) -> FfiStatus {
    ffi_guard(|| {
        if handle.is_null() || out_xor.is_null() {
            return FfiStatus::NullPointer;
        }
        // SAFETY: Đã kiểm tra cả `handle` và `out_xor` đều khác null và hợp lệ theo hợp đồng gọi.
        unsafe {
            let xor = (*handle)
                .inner
                .as_slice()
                .iter()
                .fold(0u8, |acc, &b| acc ^ b);
            *out_xor = xor;
        }
        FfiStatus::Ok
    })
}

fn main() {
    let mut handle = FfiOwnedHandle::new(4).unwrap();
    handle.write_at(0, &[0x12, 0x34, 0x56, 0x78]).unwrap();

    let mut checksum = 0u8;
    // SAFETY: `handle.as_raw()` và `&raw mut checksum` đều hợp lệ.
    let status = unsafe { ch39_buf_xor_checksum(handle.as_raw(), &raw mut checksum) };
    assert_eq!(status, FfiStatus::Ok);
    assert_eq!(checksum, 0x12 ^ 0x34 ^ 0x56 ^ 0x78);

    // SAFETY: Kiểm tra truyền null an toàn không gây crash.
    let err_status = unsafe { ch39_buf_xor_checksum(std::ptr::null(), &raw mut checksum) };
    assert_eq!(err_status, FfiStatus::NullPointer);
    println!("Bài tập 2 OK: XOR checksum = 0x{checksum:02X}, bắt null an toàn.");
}
```
</details>

<details>
<summary><b>Bài tập 3 — Gợi ý</b></summary>

Sau khi tạo `raw_base`, `p1`, và `p2` từ `root`, ngăn xếp sẽ có `4` mục `[Unique(root), SharedRW(raw_base), SharedRW(p1), SharedRW(p2)]`. Khi tạo thêm `uniq_ref = sb.derive_unique(p2)?`, ngăn xếp tăng lên `5` mục; sau đó `sb.access_write(p1)?` cắt bỏ mọi mục `Unique`/`SharedRO` phía trên `p1` (tức xóa `uniq_ref`) nên ngăn xếp quay lại `4` mục, và lời gọi `sb.access_read(uniq_ref)` sẽ trả về `Err(SafetyError::AliasViolation { .. })`.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
pub fn audit_reborrow_conflict() -> (usize, SafetyError, usize) {
    let (mut sb, root) = BorrowStackVerifier::new_owned();
    let raw_base = sb.derive_raw_mut(root).unwrap();
    let p1 = sb.derive_raw_mut(raw_base).unwrap();
    let p2 = sb.derive_raw_mut(raw_base).unwrap();

    sb.access_write(p1).unwrap();
    sb.access_write(p2).unwrap();
    let stack_len_with_siblings = sb.stack_snapshot().len();

    let uniq_ref = sb.derive_unique(p2).unwrap();
    assert_eq!(sb.stack_snapshot().len(), 5);

    // Ghi qua con trỏ thô `p1` ở tầng dưới làm thu hồi quyền của `uniq_ref` phía trên!
    sb.access_write(p1).unwrap();
    let err = sb.access_read(uniq_ref).unwrap_err();
    let stack_len_after = sb.stack_snapshot().len();

    (stack_len_with_siblings, err, stack_len_after)
}

fn main() {
    let (before_len, err, after_len) = audit_reborrow_conflict();
    assert_eq!(before_len, 4);
    assert_eq!(after_len, 4);
    assert!(matches!(err, SafetyError::AliasViolation { .. }));
    println!("Bài tập 3 OK: Stack {before_len} -> sau thu hồi {after_len} | Lỗi bắt được: {err}");
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Remzi H. Arpaci-Dusseau & Andrea C. Arpaci-Dusseau — *Operating Systems: Three Easy Pieces (OSTEP)*: Ch. 13–23 (Virtual Memory & Address Spaces).
2. The Rustonomicon — *Meet Safe and Unsafe Rust & Foreign Function Interface (FFI)* (<https://doc.rust-lang.org/nomicon/>).
3. Aleph One (Elias Levy) — *Smashing The Stack For Fun And Profit* (Phrack 49, 1996) & Adam Shostack — *Threat Modeling: Designing for Security* (Wiley, 2014).
