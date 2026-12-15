# Chương 07: Vay mượn & Tham chiếu: Chia sẻ an toàn tuyệt đối (Borrowing & References: Sharing Safely)

## Giới thiệu & Mục tiêu học tập

Trong báo cáo an toàn bộ nhớ dài hạn của Microsoft Security Response Center (MSRC) và dự án Chromium, khoảng 70% lỗ hổng bảo mật mức nghiêm trọng đều bắt nguồn từ lỗi truy cập vùng nhớ không còn hợp lệ. Một kịch bản kinh điển xuất hiện lặp đi lặp lại trong hàng loạt máy chủ C/C++ suốt nhiều thập kỷ: một hàm lấy con trỏ hoặc bộ lặp trỏ vào bên trong bộ đệm động (`std::vector` hay `std::string`), rồi một hàm khác vô tình đẩy thêm phần tử làm bộ đệm phải **tái cấp phát Heap** (*heap reallocation*). Vùng nhớ cũ bị giải phóng ngay lập tức, nhưng con trỏ đọc kia vẫn giữ nguyên địa chỉ cũ — tạo ra lỗ hổng **Dùng sau khi giải phóng (*Use-After-Free*)** hoặc làm lộ dữ liệu nhạy cảm ngay trên luồng sản xuất.

Ở phía ngược lại, các hệ thống đa luồng thiếu kỷ luật chia sẻ lại rơi vào **Xung đột dữ liệu (*Data Race*)**: một luồng đang dở tay cập nhật độ dài hoặc thay đổi cấu trúc vùng nhớ, trong khi luồng khác đồng thời đọc ngay phần dữ liệu bán thành phẩm đó. Ngay cả trên một luồng đơn tại ranh giới xử lý văn bản tiếng Việt, việc cắt lát chuỗi tùy tiện theo chỉ số byte thô `&s[..n]` mà bỏ qua ranh giới ký tự UTF-8 nhiều byte có thể khiến dịch vụ dừng đột ngột (*panic*) giữa ca trực.

Ở [Chương 06](./chuong_06.md), bạn đã thấy Quyền sở hữu (*Ownership*) chặn đứng lỗi giải phóng hai lần nhờ cơ chế di chuyển (*Move*), nhưng cái giá phải trả là sự bất tiện khi liên tục chuyển biến vào hàm rồi đóng gói Tuple trả ngược về. Chương 07 kết nối trực tiếp mô hình bộ nhớ Stack/Heap từ [Chương 01](./chuong_01.md) và [Chương 05](./chuong_05.md) để giới thiệu cơ chế **Vay mượn (*Borrowing*)** và **Tham chiếu (*References*)**, chuẩn bị bước đệm trực diện cho **Vòng đời (*Lifetimes*)** ở [Chương 08](./chuong_08.md) và tra cứu thống nhất tại [GLOSSARY.md](./GLOSSARY.md).

Mục tiêu học tập của chương này:
- Phân biệt tham chiếu bất biến (`&T`) với tham chiếu khả biến (`&mut T`) khi mượn dữ liệu không mất quyền sở hữu.
- Áp dụng nguyên tắc Độc quyền truy cập (*Aliasing XOR Mutability*) để triệt tiêu Xung đột dữ liệu ngay lúc biên dịch.
- Theo dõi vòng đời phép mượn theo cơ chế Vòng đời không từ vựng (*Non-Lexical Lifetimes*) trên đồ thị luồng điều khiển.
- Giải thích toán tử giải tham chiếu `*`, *Auto-deref*, *Deref coercion*, *Reborrowing* và tách mượn bằng `split_at_mut`.
- Trích xuất lát cắt chuỗi `&str` và mảng `&[T]` an toàn ranh giới UTF-8 mà không cấp phát thêm Heap.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Trước khi soi xuống từng byte địa chỉ RAM hay phân tích mô hình quyền của trình kiểm tra mượn (*borrow checker*), hãy gắn toàn bộ quy luật vay mượn của Rust vào ba tình huống rất quen thuộc trong đời sống hàng ngày:

```text
┌───────────────────────────────────────────────────────────────────────────────────┐
│                   HÌNH TƯỢNG ĐỜI SỐNG VỀ VAY MƯỢN TRONG RUST                      │
├───────────────────────────────────────────────────────────────────────────────────┤
│  PHÒNG ĐỌC THƯ VIỆN MỞ  │   THỢ SỬA XE ĐỘC QUYỀN GARA   │  VỪA ĐỌC VỪA SỬA: CẤM!  │
│    (Tham chiếu `&T`)    │    (Tham chiếu `&mut T`)      │  (Triệt tiêu Data Race) │
│                         │                               │                         │
│ - Một cuốn sách gốc đặt │ - Xe đưa vào gara tháo máy    │ - Không thể để thợ vừa  │
│   giữa bàn tra cứu      │ - Chỉ ĐÚNG 1 thợ cầm cờ-lê    │   tháo xích phanh       │
│ - 10 hoặc 100 độc giả   │   can thiệp vào lốc máy       │ - Lại có người trèo lên │
│   ngồi đọc cùng một lúc │ - Chủ xe và bạn bè đứng ngoài │   vặn ga chạy thử       │
│ - Không ai được cầm bút │   chờ, không sờ vào đồng hồ   │ - Va chạm lập tức gây   │
│   xé hay gạch xóa trang │   hay đổi vị trí phụ tùng     │   tai nạn dữ liệu!      │
└─────────────────────────┴───────────────────────────────┴─────────────────────────┘
```

### 1. Cuốn sách tra cứu trong phòng đọc mở (Tham chiếu đọc `&T`)
Giả sử thư viện đặt một cuốn từ điển kỹ thuật quý giá ở giữa chiếc bàn lớn. Mười hay một trăm sinh viên hoàn toàn có thể quây quanh bàn, cùng mở mắt đọc trang sách đó tại cùng một thời điểm mà không hề giẫm chân lên nhau. Điều kiện duy nhất để sự cộng tác đó an toàn tuyệt đối là **quy ước chỉ đọc**: không một độc giả nào được phép cầm bút xóa dòng, xé trang hay đánh tráo số trang trong lúc những người khác đang nhìn vào cùng cuốn sách đó. Khi rời bàn đọc, bạn không mang cuốn sách về nhà làm tài sản riêng — chủ sở hữu thực sự vẫn là thư viện.

### 2. Người thợ sửa xe độc quyền trong khoang gara (Tham chiếu sửa `&mut T`)
Khi chiếc xe máy cần đại tu động cơ, bạn đưa xe cho đúng một người thợ trưởng trong khoang sửa chữa. Trong khoảng thời gian người thợ đang tháo rời bộ chế hòa khí hoặc chỉnh khe hở xupap, nguyên tắc an toàn lao động buộc mọi người khác phải đứng ngoài vòng dây: không có người thợ thứ hai cùng thò mỏ lết siết ngược con ốc đó, và cũng không có khách hàng nào ngồi lên nhìn công-tơ-mét hay bật khóa điện thử đề. Quyền thay đổi trạng thái đòi hỏi sự **độc quyền tuyệt đối** cho tới khi ca sửa chữa khép lại.

### 3. Quy tắc sống còn: Không bao giờ vừa đọc vừa sửa đồng thời
Hãy tưởng tượng thảm họa nếu khoang sửa xe cho phép một người đang xả dầu phanh còn người kia vừa đề máy phóng ra đường chạy thử: thông tin người lái nhìn thấy trên bảng đồng hồ không còn khớp với trạng thái cơ khí thật bên dưới. Trong lập trình hệ thống, đó chính là nguyên nhân khiến người đọc nhìn thấy một vùng nhớ đang bị sửa dở dang, hoặc tồi tệ hơn là nhìn vào một căn nhà vừa bị phá dỡ để xây lại ở khu đất khác. Rust đúc kết toàn bộ kỷ luật này thành một quy tắc duy nhất tại thời điểm biên dịch: **hễ đã có người giữ quyền sửa thì không ai khác được quyền đọc hay sửa; hễ đang có người giữ quyền đọc thì không ai được phép sửa**.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Giải thoát khỏi "Án chuyển sở hữu" & Giải phẫu Phần cứng của Tham chiếu

Ở cuối [Chương 06](./chuong_06.md), để đo độ dài một `String` mà không làm biến gốc bị vô hiệu hóa sau lời gọi hàm, bạn buộc phải viết một hàm nhận trọn quyền sở hữu rồi gói cả chuỗi lẫn độ dài vào một Tuple để trả ngược về cho nơi gọi: `fn calculate_length(s: String) -> (String, usize)`. Cách viết này bộc lộ hai vấn đề nghiêm trọng khi xây dựng phần mềm thật: thứ nhất, chữ ký hàm trở nên cồng kềnh mỗi khi hàm cần đọc ba hoặc bốn cấu trúc dữ liệu; thứ hai, nếu hàm chỉ cần nhìn lướt một trường dữ liệu nhỏ trong một `struct` lớn, việc di chuyển toàn bộ cấu trúc qua lại hai khung ngăn xếp gây nhiễu thiết kế API.

Cơ chế **Vay mượn (*Borrowing*)** giải quyết bài toán này bằng khái niệm **Tham chiếu (*Reference*)**, ký hiệu bằng toán tử `&`. Thay vì chuyển giao quyền sở hữu cuốn sổ đỏ, người gọi chỉ tạo ra một tham chiếu trỏ tới vị trí bộ nhớ đang tồn tại và giao tham chiếu đó cho hàm được gọi mượn dùng tạm thời. Khi hàm kết thúc và khung ngăn xếp của nó bị thu hồi, biến tham chiếu biến mất theo đúng cơ chế Stack, còn chủ sở hữu ban đầu chưa từng đánh mất tài sản trên Heap nên vẫn giữ nguyên quyền điều khiển và trách nhiệm giải phóng (`Drop`) khi ra khỏi tầm vực.

Dưới góc nhìn phần cứng và biểu diễn nhị phân trong RAM, một tham chiếu trong Rust khác biệt căn bản với con trỏ thô trong C hay C++ ở các thuộc tính đảm bảo tại thời điểm biên dịch:

```text
STACK (Khung hàm gọi & Khung hàm con)                    HEAP (Vùng nhớ sở hữu)
┌──────────────────────────────────────────┐             ┌─────────────────────────────┐
│ Biến gốc `owned: String` (3 word)        │             │ [ R u s t   2 0 2 4 | ... ] │
│   ptr: 0x6000_0200_1000  ────────────────┼────────────►│   ↑ len=9, cap=16           │
│   len: 9                                 │             └─────────────────────────────┘
│   cap: 16                                │                         ▲
├──────────────────────────────────────────┤                         │
│ Tham chiếu mỏng `r_str: &String` (1 word)│                         │
│   addr: 0x7ffe_ef00_0400 (→ `owned`)     │                         │
├──────────────────────────────────────────┤                         │
│ Tham chiếu béo `s_slice: &str` (2 word)  │                         │
│   ptr: 0x6000_0200_1005  ────────────────┼─────────────────────────┘ (trỏ vào byte 5)
│   len: 4                                 │ (lát cắt "2024": 4 byte)
└──────────────────────────────────────────┘
```

Mọi tham chiếu trong **Rust an toàn (*Safe Rust*)** đều mang hai hình thái kích thước tùy thuộc vào kiểu dữ liệu mà nó trỏ tới (`Pointee Type`):

1. **Con trỏ mỏng (*Thin Pointer* — `1 * size_of::<usize>()`)**: Khi trỏ tới một kiểu có kích thước cố định lúc biên dịch (`Sized`), chẳng hạn `&i32`, `&mut i32`, `&bool` hay `&String`, tham chiếu chỉ chiếm đúng **1 word CPU** (`8` byte trên kiến trúc 64-bit x86-64/ARM64 hoặc `4` byte trên kiến trúc 32-bit như WebAssembly `wasm32`). Trên thực tế, con trỏ này chỉ lưu duy nhất một địa chỉ bộ nhớ trỏ thẳng tới ô đầu tiên của dữ liệu gốc.
2. **Con trỏ béo (*Fat Pointer* — `2 * size_of::<usize>()`)**: Khi trỏ tới một **kiểu không xác định kích thước lúc biên dịch (*Unsized / Dynamically Sized Type — DST*)** như chuỗi trần `str` hoặc lát cắt mảng `[T]`, chỉ riêng địa chỉ bắt đầu là chưa đủ để biết dữ liệu kéo dài bao nhiêu byte. Vì thế, Rust tự động đóng gói hai thành phần liên tiếp trên Stack: **địa chỉ bắt đầu (`ptr`)** và **độ dài (`len`)**, tổng cộng chiếm `16` byte trên máy 64-bit (`8` byte trên `wasm32`). Chú ý rằng cả `&str` lẫn `&mut [u8]` đều có kích thước chính xác bằng `2` word và **không hề có trường `capacity`** vì người đi mượn không có quyền tự ý cấp phát mở rộng vùng nhớ Heap của chủ sở hữu.
3. **Tối ưu hóa Con trỏ Rỗng (*Null Pointer Optimization — NPO*)**: Trong C/C++, bất kỳ con trỏ nào cũng có thể mang giá trị `0x0` (`NULL`), buộc mọi hàm nhận con trỏ đều phải kiểm tra `if (ptr == NULL)` lúc chạy hoặc đối mặt nguy cơ sập tiến trình *Segmentation Fault*. Ngược lại, Rust quy định một **bất biến cứng (*soundness invariant*)**: mọi tham chiếu `&T` và `&mut T` trong Safe Rust **tuyệt đối không bao giờ được phép mang giá trị `0x0` (null)**, luôn phải **căn chỉnh đúng bội số bộ nhớ (*aligned*)**, và **luôn phải trỏ tới một giá trị đã khởi tạo còn sống**. Chính vì địa chỉ `0x0` không bao giờ hợp lệ cho một tham chiếu, trình biên dịch tận dụng ngay giá trị `0x0` đó để biểu diễn nhánh `None` của kiểu `Option<&T>`! Kết quả là `size_of::<Option<&i32>>()` bằng đúng `size_of::<&i32>()` (`8` byte trên 64-bit) — bạn có cơ chế biểu diễn "có thể vắng mặt" an toàn kiểu mà tốn **0 byte phụ trội**.

Trong những tình huống đặc biệt ở tầng hệ điều hành hoặc giao tiếp FFI với C cần thao tác địa chỉ có thể null hoặc chưa kiểm chứng, Rust vẫn cung cấp *con trỏ thô* `*const T` và `*mut T`, nhưng mọi thao tác giải tham chiếu lên chúng bắt buộc phải đặt bên trong khối `unsafe` (nội dung chuyên sâu của [Chương 39](./chuong_39.md)). Toàn bộ chương này và phần lớn mã ứng dụng Rust thực chiến đều chạy hoàn toàn trong Safe Rust (`#![forbid(unsafe_code)]`).

### 2. Nguyên lý *Aliasing XOR Mutability* & Mô hình Quyền *Aquascope* (`R / W / O`)

Nếu chỉ xét quy tắc *"không có con trỏ lơ lửng"*, nhiều người mới học thường lầm tưởng rằng quy tắc mượn khắt khe của Rust chỉ sinh ra để phục vụ lập trình đa luồng. Đó là một hiểu lầm phổ biến. Thực tế, **ngay cả trên một chương trình chạy hoàn toàn tuần tự trên đúng một luồng CPU duy nhất**, sự kết hợp giữa **Định danh trùng lắp (*Aliasing* — có nhiều đường truy cập tới cùng một vùng nhớ)** và **Khả biến (*Mutability* — cho phép ghi sửa vùng nhớ đó)** đã đủ sức gây ra ba thảm họa hỏng bộ nhớ kinh điển.

Nguyên tắc nền tảng của Trình kiểm tra mượn (*Borrow Checker*) mang tên **Độc quyền truy cập (*Aliasing XOR Mutability*)**: đối với bất kỳ vùng nhớ nào tại một thời điểm thực thi, hoặc bạn cho phép tồn tại **đồng thời nhiều đường đọc bất biến (`&T`)** không thể sửa dữ liệu, **HOẶC** bạn chỉ cho phép tồn tại **duy nhất một đường truy cập khả biến (`&mut T`)** hoàn toàn độc quyền — tuyệt đối không bao giờ tồn tại cả hai trạng thái cùng lúc (`XOR` logic).

Để nhìn thấu tại sao nguyên tắc này lại cần thiết ngay cả trên **đơn luồng**, hãy xét ba lỗi chí mạng bị *Aliasing XOR Mutability* chặn đứng ngay lúc biên dịch:

1. **Vô hiệu hóa con trỏ do tái cấp phát Heap (*Reallocation Invalidation*)**: Hãy xem điều gì xảy ra nếu Rust cho phép giữ một tham chiếu đọc `reader = &list[..]` hoặc `first = &vec[0]` xuyên qua một lệnh ghi `list.push_str(...)` hoặc `vec.push(...)`:

```text
TRƯỚC LỆNH GHI (list đang đầy sức chứa cap = 8):
  Stack: list = { ptr: 0xAAA, len: 8, cap: 8 }     ──► Heap [0xAAA]: "Táo, Cam" (ĐẦY CHỖ)
         reader: &str = { ptr: 0xAAA, len: 8 }     ──► (Đang giữ địa chỉ cũ 0xAAA!)

KHI GỌI list.push_str(", Xoài") -> Vượt quá cap = 8 -> TÁI CẤP PHÁT HEAP:
  1. Allocator xin khối mới lớn hơn tại địa chỉ 0xBBB (cap = 16).
  2. CPU chép 8 byte từ 0xAAA sang 0xBBB, rồi ghi thêm ", Xoài".
  3. Allocator GIẢI PHÓNG (free) khối cũ tại 0xAAA!

SAU LỆNH GHI (Nếu Borrow Checker không chặn):
  Stack: list = { ptr: 0xBBB, len: 14, cap: 16 }   ──► Heap [0xBBB]: "Táo, Cam, Xoài"
         reader: &str = { ptr: 0xAAA, len: 8 }     ──► Heap [0xAAA]: ĐÃ GIẢI PHÓNG (RÁC / UAF!)
```

Nếu bạn tiếp tục dùng `reader` sau dòng `push_str`, chương trình sẽ đọc thẳng vào khối bộ nhớ `0xAAA` vừa bị trả lại cho hệ điều hành — chính xác là lỗ hổng **Use-After-Free**. Nhờ quy tắc *Aliasing XOR Mutability*, vì `list.push_str` đòi hỏi quyền mượn sửa `&mut list` trong khi `reader` vẫn đang giữ quyền mượn đọc `&list` còn hiệu lực, `rustc` chặn đứng ngay lập tức bằng mã lỗi `E0502`.

2. **Vô hiệu hóa bộ lặp giữa vòng lặp (*Iterator Invalidation*)**: Một lỗi phổ biến trong Java (`ConcurrentModificationException`) hay C++ (hành vi bất định — *Undefined Behavior*) là vừa duyệt `for item in &items` vừa gọi `items.push(new_item)` ở bên trong thân vòng lặp. Trong Rust, vòng lặp `for item in &items` giữ một tham chiếu bất biến `&items` kéo dài suốt toàn bộ vòng lặp, nên mọi nỗ lực gọi `items.push(...)` bên trong thân vòng lặp đều bị từ chối ngay lúc biên dịch.

3. **Phá vỡ định dạng `enum` khi ghi đè tại chỗ**: Giả sử một biến `enum` đang ở biến thể chứa con trỏ `String`, và một tham chiếu đọc đang trỏ thẳng vào trường `String` bên trong biến thể đó. Nếu qua một bí danh khác bạn gán đè biến `enum` thành biến thể chứa số nguyên `i32`, toàn bộ byte của con trỏ `String` trên Stack bị ghi đè thành các bit số nguyên tùy ý, biến tham chiếu đọc cũ thành một con trỏ giả mạo trỏ vào vùng nhớ tùy tiện. *Aliasing XOR Mutability* dập tắt tận gốc kịch bản này vì không thể tồn tại tham chiếu đọc vào trường bên trong đồng thời với bất kỳ tham chiếu sửa nào ra bên ngoài.

Khi chuyển sang môi trường đa luồng (các chương lập trình song song về sau), chính nguyên lý này trở thành điều kiện đủ để triệt tiêu hoàn toàn **Xung đột dữ liệu (*Data Race*)**. Theo định nghĩa chuẩn của khoa học máy tính, một *Data Race* chỉ xảy ra khi hội đủ đồng thời 3 điều kiện: (a) hai hoặc nhiều luồng cùng truy cập một địa chỉ nhớ, (b) ít nhất một luồng đang ghi, và (c) thiếu cơ chế đồng bộ thứ tự. Nhờ *Aliasing XOR Mutability*, Safe Rust không bao giờ cho phép điều kiện (a) và (b) cùng xảy ra ở tầng dữ liệu thuần — tức là triệt tiêu *Data Race* bằng toán học hệ thống kiểu trước khi chương trình kịp chạy.

Để quan sát chính xác cách Borrow Checker phân tích từng dòng lệnh, phương pháp trực quan nhất (được phổ biến qua hệ thống phân tích **Aquascope** của nhóm nghiên cứu Brown University Rust Book) là gán cho mỗi biến hoặc đường dẫn bộ nhớ một bộ ba **Quyền truy cập (*Permissions*)**:
- **`R` (*Read*)**: Dữ liệu có thể được đọc qua tên biến này.
- **`W` (*Write*)**: Dữ liệu có thể bị ghi đè hoặc thay đổi nội dung qua tên biến này.
- **`O` (*Own*)**: Chủ sở hữu có thể di chuyển (*move*) giá trị đi nơi khác hoặc giải phóng (*drop*) nó.

Hãy theo dõi bảng vết quyền qua từng dòng lệnh thực thi sau đây:

```text
Dòng lệnh                               │ Quyền của `v` │ Quyền của `num` │ Quyền của `*num`
────────────────────────────────────────┼───────────────┼─────────────────┼─────────────────
let mut v = vec![10, 20, 30];           │   R   W   O   │  (chưa tồn tại) │  (chưa tồn tại)
let num = &v[2];                        │   R   -   -   │   R   -   O     │   R   -   -
  └─ Mượn đọc lấy `W` và `O` khỏi `v`!  │               │                 │
// v.push(40);  <-- CẦN quyền W trên v  │  THIẾU W -> BỊ TỪ CHỐI (E0502)! │
println!("Phần tử cuối: {num}");        │   R   -   -   │   -   -   -     │   -   -   -
  └─ Lần dùng cuối `num` -> Trả quyền!  │   R   W   O   │  (hết hiệu lực) │  (hết hiệu lực)
v.push(40);     <-- ĐÃ CÓ ĐỦ R W O      │   R   W   O   │                 │
```

Hãy quan sát thật kỹ hai bước chuyển trạng thái quyền trong sơ đồ trên:
- Ngay tại dòng `let num = &v[2];`, biến `v` lập tức **tạm mất quyền `W` (Write) và `O` (Own)** — vì nếu `v` bị sửa (`push`) hoặc bị di chuyển/hủy (`move`/`drop`), con trỏ bên trong `num` sẽ trở thành con trỏ lơ lửng! Tuy nhiên `v` **vẫn giữ quyền `R` (Read)**, nên bạn vẫn đọc `v.len()` hay tạo thêm `let num2 = &v[0];` thoải mái. Bản thân biến `num` mang quyền `R` và `O` (có thể gán `let alias = num;` vì `&T` cài `Copy`), nhưng đích trỏ `*num` chỉ có quyền `R` (không có `W`, không có `O`, nên không thể sửa `*num = 99` hay move phần tử ra khỏi `Vec`).
- Nếu thay bằng tham chiếu sửa `let slot = &mut v[2];`, thì `v` sẽ mất **tất cả ba quyền `R W O`** (không ai khác được đọc lẫn sửa `v` trong lúc `slot` còn sống!), còn `*slot` nhận cả `R` và `W` để đọc lẫn ghi đè giá trị tại vị trí số 2.

<details>
<summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Hãy xét đoạn mã sau đây và dự đoán bằng mô hình quyền `R / W / O` xem trình biên dịch `rustc` có chấp nhận hay từ chối:

```rust,ignore
let mut scores = vec![10, 20, 30];
let first_ref = &scores[0];
let second_ref = &scores[1];
println!("Đọc song song: {} và {}", *first_ref, *second_ref);
let mut_ref = &mut scores[2];
*mut_ref += 5;
println!("Sau sửa: {}", scores[2]);
```

- **Phân tích**: Đoạn mã trên **biên dịch và chạy hoàn toàn hợp lệ**!
  1. Khi tạo `first_ref` và `second_ref`, biến `scores` mất `W` và `O` nhưng vẫn giữ quyền `R`, cho phép nhiều tham chiếu đọc tồn tại song song trên cùng một `Vec`.
  2. Tại dòng `println!("Đọc song song: ...")`, cả `first_ref` lẫn `second_ref` đều kết thúc lần sử dụng cuối cùng của chúng, nên toàn bộ quyền `R W O` được hoàn trả tức thì cho `scores`.
  3. Do `scores` đã lấy lại đủ quyền `R W O`, dòng `let mut_ref = &mut scores[2];` được phép mượn độc quyền (tạm tước hết `R W O` của `scores` cho đến khi `*mut_ref += 5;` hoàn tất), rồi sau đó `scores` lấy lại quyền để in `scores[2]` bằng `35`.
</details>

### 3. Vòng đời Không từ vựng (*Non-Lexical Lifetimes — NLL*), *Two-Phase Borrows* & Phép Mượn lại (*Reborrowing*)

Trước năm 2018 (phiên bản Rust 2015), trình kiểm tra mượn sử dụng mô hình **Vòng đời theo từ vựng (*Lexical Lifetimes*)**: một tham chiếu bắt đầu khi khai báo và kéo dài quyền mượn mãi cho tới tận dấu ngoặc nhọn đóng `}` của khối bao quanh nó, bất kể lập trình viên có còn đụng tới biến tham chiếu đó ở các dòng phía dưới hay không. Hệ quả là các đoạn mã rất tự nhiên — đọc dữ liệu xong rồi cập nhật dữ liệu ngay bên dưới — đều bị báo lỗi vô lý, ép người lập trình phải chèn hàng loạt khối ngoặc nhọn `{ ... }` nhân tạo chỉ để "kết thúc sớm" phép mượn.

Từ **Rust 2018 và tiếp nối trong Rust 2024**, trình biên dịch áp dụng **Vòng đời không từ vựng (*Non-Lexical Lifetimes — NLL*)**. Thay vì gắn tuổi thọ của tham chiếu vào cặp ngoặc nhọn cú pháp, Borrow Checker xây dựng **Đồ thị luồng điều khiển (*Control-Flow Graph — CFG*)** và xác định vùng sống của mỗi phép mượn dựa trên **lần sử dụng cuối cùng (*last use*)** của tham chiếu trên từng nhánh thực thi thực tế.

```text
LUỒNG ĐIỀU KHIỂN NLL THEO NHÁNH (Control-Flow Graph Liveness):

  let mut cache = vec![10, 20, 30];
  let maybe_first = cache.first();      ◀── Phép mượn đọc `maybe_first` BẮT ĐẦU
         │
         ├─── Nhánh `if let Some(&v) = maybe_first` ───► dùng `maybe_first` xong -> TRẢ QUYỀN!
         │                                                   (có thể sửa `cache` ngay sau đây)
         └─── Nhánh `else` ───► `maybe_first` là `None`, KHÔNG dùng lại nữa -> TRẢ QUYỀN NGAY ĐẦU `else`!
                                `cache.push(99);`  ◀── HỢP LỆ! Vì trên nhánh `else`, mượn đọc đã chết!
```

Tính chất nhạy theo nhánh này của NLL cực kỳ lợi hại khi viết bộ đệm cache hoặc hàm tra cứu kiểu *"nếu tìm thấy trong bản đồ thì trả về; nếu chưa có thì chèn mới"*: chỉ cần một nhánh không còn dùng biến tham chiếu mượn đọc ở đoạn tiếp theo, nhánh đó ngay lập tức được khôi phục quyền `W` để ghi sửa mà không phải viết thêm cặp ngoặc nhọn thừa nào. (Tuy nhiên, cần lưu ý một giới hạn tinh tế của NLL hiện tại với trường hợp **trả tham chiếu trực tiếp ra khỏi hàm** trong mẫu *"tìm thấy thì return tham chiếu, không thì chèn mới"*: bộ giải NLL truyền thống gắn tham chiếu trả về vào phạm vi toàn hàm khi đi qua `return`, đó là bài toán được bộ phân tích thế hệ tiếp theo *Polonius* xử lý triệt để hơn).

Bên cạnh NLL, có hai cơ chế thầm lặng cực kỳ quan trọng giúp trải nghiệm viết mã Rust mượt mà mà nếu không hiểu bản chất bạn sẽ thấy khó lý giải:

#### Phép Mượn lại (*Implicit Reborrowing*) cho `&mut T`
Hãy tự hỏi: tại sao kiểu tham chiếu đọc `&T` cài đặt trait `Copy` (nên bạn có thể viết `let r2 = r1;` rồi dùng cả `r1` lẫn `r2`), trong khi **tham chiếu khả biến `&mut T` tuyệt đối KHÔNG cài đặt `Copy`**? Câu trả lời nằm thẳng ở quy tắc *Aliasing XOR Mutability*: nếu `&mut T` là `Copy`, lệnh `let m2 = m1;` sẽ tạo ra hai bản sao tham chiếu khả biến trỏ tới cùng một ô nhớ tồn tại song song — phá vỡ ngay lập tức cam kết độc quyền!

Vậy tại sao đoạn mã dưới đây lại biên dịch và chạy hoàn hảo?
```rust
fn increment(p: &mut i32) {
    *p += 1;
}

fn main() {
    let mut counter = 10;
    let r: &mut i32 = &mut counter;
    increment(r); // Tại sao `r` truyền vào hàm mà KHÔNG bị Move mất luôn?
    *r += 5;      // `r` vẫn dùng được ở đây!
    assert_eq!(counter, 16);
}
```
Bí mật nằm ở chỗ khi thấy bạn truyền một biến kiểu `&mut T` (`r`) vào một vị trí kỳ vọng `&mut T` (như tham số `p: &mut i32`), trình biên dịch **ngầm tự động biến đổi lời gọi `increment(r)` thành một phép mượn lại: `increment(&mut *r)`**!
- Trong suốt thời gian hàm `increment` đang chạy, quyền truy cập của `r` bị tạm đình chỉ và ủy quyền cho tham chiếu tạm thời `&mut *r`.
- Không bao giờ có hai `&mut` hoạt động song song vì `r` bị đóng băng trong lúc hàm con giữ `&mut *r`.
- Ngay khi `increment` trả về và tham chiếu tạm hết hạn theo NLL, `r` tự động lấy lại toàn bộ quyền trên `counter` để bạn viết tiếp `*r += 5;`! Ngược lại, nếu bạn cố ý gán `let r2 = r;` vào một biến mới không rõ kỳ vọng kiểu đơn thuần thì Rust sẽ thực hiện **Move** thực sự (làm `r` mất hiệu lực), chứ không tự reborrow để tránh tạo ảo giác hai bí danh đồng thời.

#### Mượn Hai Pha (*Two-Phase Borrows*)
Hãy thử quan sát biểu thức cực kỳ quen thuộc này:
```rust
fn main() {
    let mut text = String::from("Rust");
    text.push_str(&format!(" ({}B)", text.len()));
    assert_eq!(text, "Rust (4B)");
}
```
Nếu nhìn bằng quy tắc ngây thơ từ trái sang phải, biểu thức trên trông như một nghịch lý: để gọi `text.push_str(...)`, Rust phải mượn khả biến `&mut text` làm đối số `self`; nhưng ngay bên trong ngoặc tròn đối số, `text.len()` lại mượn đọc `&text`! Tại sao không bị lỗi `E0502`? Vì từ Rust 2018, các lời gọi phương thức như `text.push_str(...)` sử dụng **Mượn hai pha (*Two-Phase Borrows*)**:
1. **Pha 1 — Đặt chỗ (*Reservation*)**: Vị trí `&mut text` được đánh dấu "đặt chỗ sẽ sửa" nhưng **chưa kích hoạt quyền độc quyền**, nên biểu thức đối số vẫn được phép mượn đọc `text.len()` thoải mái (miễn là đối số không giữ tham chiếu đó sống xuyên qua bước thực thi tiếp theo).
2. **Pha 2 — Kích hoạt (*Activation*)**: Ngay sau khi tất cả đối số đã tính xong giá trị và hàm `push_str` thực sự bắt đầu chạy, phép mượn sửa `&mut text` mới chính thức kích hoạt độc quyền để ghi vào bộ đệm.

<details>
<summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Quan sát đoạn mã dưới đây: `r` là kiểu `&mut i32` (không `Copy`). Vì sao ở phiên bản A, biến `r` vẫn dùng được ở dòng kế tiếp, còn ở phiên bản B thì trình biên dịch báo lỗi `E0382: borrow of moved value: r`?

```rust,ignore
// Phiên bản A:
fn touch(x: &mut i32) { *x += 1; }
let mut v = 10;
let r = &mut v;
touch(r);
*r += 1;

// Phiên bản B:
let mut v = 10;
let r = &mut v;
let r2 = r;
*r += 1;
```

- **Phân tích**:
  - Ở **Phiên bản A**, tham số của `touch` tường minh kiểu `&mut i32`, nên trình biên dịch kích hoạt **Reborrowing ngầm (`touch(&mut *r)`)**: `r` chỉ cho mượn lại tạm thời trong lời gọi hàm `touch` rồi nhận lại quyền sau khi `touch` kết thúc.
  - Ở **Phiên bản B**, lệnh `let r2 = r;` không có ép kiểu vị trí tham số nên thực hiện **Move** quyền sở hữu tham chiếu khả biến từ `r` sang `r2`. Do `&mut i32` không `Copy` để bảo vệ tính độc quyền, biến `r` bị vô hiệu hóa ngay sau phép gán, dẫn đến `E0382` khi cố viết `*r += 1;`.
</details>

### 4. Toán tử Giải tham chiếu (`*`), *Auto-deref*, *Deref Coercion* & Mượn Trường Rời rạc (`split_at_mut`)

Khi một biến `n` có kiểu `&mut i32`, bản thân `n` trên Stack không phải là con số nguyên `500`, mà chỉ là một **thẻ địa chỉ 8 byte** trỏ tới ô nhớ chứa con số `500`. Để đi theo địa chỉ đó đọc giá trị hoặc ghi đè lên ô nhớ đích, bạn dùng **toán tử giải tham chiếu `*`** (*Dereference Operator*). Chẳng hạn, `*n = (*n).saturating_mul(2);` đọc giá trị `i32` tại địa chỉ mà `n` trỏ tới, nhân đôi rồi ghi thẳng kết quả mới vào đúng ô nhớ cũ mà không hề di chuyển hay sao chép ở tầng người gọi.

Tuy nhiên, bạn sẽ nhận ra ngay một câu hỏi thú vị: tại sao với `n: &mut i32`, bạn bắt buộc phải viết `*n += 1` (nếu viết `n += 1` sẽ báo lỗi không thể cộng số nguyên vào `&mut i32`), nhưng với `text: &mut String`, bạn chỉ cần viết `text.push_str("!")` mà không cần viết rườm rà `(*text).push_str("!")`?

Câu trả lời là **Hai cơ chế tự động hóa mạnh mẽ của Rust quanh dấu chấm `.` và chữ ký hàm**:

1. ***Auto-deref* và *Auto-ref* của toán tử gọi phương thức `.`**: Khi bạn viết `receiver.method(...)`, trình biên dịch `rustc` tự động thử hàng loạt bước giải tham chiếu (`*receiver`, `**receiver`, gọi `Deref::deref` hoặc `DerefMut::deref_mut`) và tự động thêm `&` hoặc `&mut` nếu phương thức yêu cầu `&self` hoặc `&mut self`. Nhờ vậy, dù bạn đang giữ `String`, `&String`, `&mut String` hay thậm chí `&&&String`, cú pháp gọi `.len()` hay `.is_empty()` luôn gọn gàng đồng nhất. Ngược lại, các phép toán gán hoặc toán tử số học (`+`, `*`, `=`) **không tự giải tham chiếu**, nên thao tác lên số nguyên qua `&mut i32` hay `&mut [i32]` vẫn cần dấu `*` rõ ràng (`*slot = clamped`).
2. **Ép kiểu Giải tham chiếu (*Deref Coercion*)**: Vì `String` cài đặt trait `Deref<Target = str>` và `Vec<T>` cài đặt `Deref<Target = [T]>`, trình biên dịch tự động chuyển đổi một tham chiếu `&String` thành `&str` (hoặc `&mut String` thành `&mut str`, `&Vec<T>` thành `&[T]`) mỗi khi truyền đối số vào hàm hoặc gán vào biến mang kiểu đích! Điều này mang lại lợi ích kiến trúc khổng lồ: **hãy luôn viết tham số đọc là `&str` và `&[T]` thay vì `&String` và `&Vec<T>`**. Một hàm `fn string_length(text: &str) -> usize` vừa nhận trơn tru `&my_string` (0 chi phí chuyển đổi) vừa nhận thẳng chuỗi hằng `"Xin chào"` trong phân vùng tĩnh RODATA mà không ép ai phải gọi `.to_string()` cấp phát Heap vô ích!

#### Khả năng Phân tách Trường Rời rạc (*Disjoint Field Borrows*) & Lỗ hổng Nhận thức Chỉ số Mảng (`split_at_mut`)
Một chi tiết kỹ thuật tinh tế phân biệt lập trình viên hiểu sâu Borrow Checker với người mới nằm ở cách trình biên dịch theo dõi độ mịn của "nơi lưu trữ" (*Place*):

```rust
fn main() {
    let mut pair = (String::from("Trái"), String::from("Phải"));
    let left_mut = &mut pair.0;
    let right_mut = &mut pair.1; // HỢP LỆ! `pair.0` và `pair.1` là hai trường rời rạc!
    left_mut.push_str(" [1]");
    right_mut.push_str(" [2]");
    assert_eq!(pair.0, "Trái [1]");
    assert_eq!(pair.1, "Phải [2]");
}
```

Đối với `struct` hoặc `tuple`, trình biên dịch hiểu rành mạch rằng `pair.0` và `pair.1` nằm ở hai vị trí bộ nhớ tách biệt hoàn toàn, không giao nhau dù chỉ một bit. Do đó, bạn có thể đồng thời giữ `&mut pair.0` và `&mut pair.1` (miễn không dùng cả biến `pair` tổng thể cùng lúc).

Ngược lại, hãy xem điều gì xảy ra nếu `buckets` là một mảng `[10, 20, 30, 40]` và bạn thử viết:
`let left = &mut buckets[..2]; let right = &mut buckets[2..];`
Trình biên dịch lập tức chặn bằng lỗi **`E0499: cannot borrow 'buckets' as mutable more than once at a time`**! Tại sao? Bởi vì toán tử chỉ số lát cắt `buckets[range]` thực chất gọi phương thức `IndexMut::index_mut(&mut buckets, range)` — một hàm nhận `&mut` lên **toàn bộ mảng `buckets`**, và trình biên dịch nói chung không giải bài toán chứng minh đại số chỉ số lúc chạy (`buckets[i]` và `buckets[j]` có trùng nhau khi `i`, `j` là biến động hay không).

Giải pháp chuẩn mực trong Safe Rust mà chính `rustc` gợi ý thẳng trong thông báo lỗi là phương thức **`split_at_mut(mid)`**:
```rust
let mut buckets = [10, 20, 30, 40];
let (left, right) = buckets.split_at_mut(2);
left[1] -= 5;
right[0] += 5;
assert_eq!(buckets, [10, 15, 35, 40]);
```
Bên trong thư viện chuẩn `std`, `split_at_mut` kiểm tra `mid <= self.len()` rồi bọc đúng vài dòng `unsafe` đã được chứng minh an toàn toán học để tạo hai lát cắt `&mut [T]` không giao nhau từ hai nửa bộ nhớ tách biệt. Nhờ vậy, mã ứng dụng của bạn vẫn giữ vững `#![forbid(unsafe_code)]` mà vẫn thao tác đồng thời hai nửa lát cắt với tốc độ nguyên bản và 0 lần sao chép dữ liệu!

### 5. Lát cắt `&str`, Lát cắt Mảng `&[T]`, Ranh giới UTF-8 & Cổng nối sang Vòng đời

Trong lập trình hệ thống hiệu năng cao, kỹ thuật đắt giá nhất mà Vay mượn mở ra là **phân tích không sao chép (*Zero-Copy Parsing*)**. Thay vì cắt một dòng nhật ký mạng dài hàng kilobyte rồi gọi `.to_string()` cấp phát ba khối Heap mới cho `LEVEL`, `SERVICE` và `MESSAGE`, một hàm tách chuẩn Rust nhận vào `line: &str` và trả về bộ ba lát cắt `(&str, &str, &str)` trỏ thẳng vào các vùng byte tương ứng ngay bên trong `line`. Mỗi lát cắt chỉ tốn đúng `2 * size_of::<usize>()` byte trên Stack (16 byte trên 64-bit) — tổng cộng không tốn thêm một byte Heap nào và truy cập độ dài trong $O(1)$.

Tuy nhiên, khi làm việc với lát cắt chuỗi `&str` trên ngôn ngữ tự nhiên như tiếng Việt hoặc emoji, bạn bắt buộc phải nhớ một nguyên tắc phần cứng sống còn đã nhắc từ [Chương 01](./chuong_01.md): **mọi chỉ số cắt lát `[start..end]` trên `&str` đều tính theo đơn vị byte, KHÔNG PHẢI số thứ tự chữ cái Unicode!**

Hãy nhìn tận mắt bản đồ byte UTF-8 của chuỗi `"Rust an toàn"` (tổng cộng `13` byte cho `12` ký tự):

```text
Chỉ số byte:   0   1   2   3   4   5   6   7   8   9   10   11   12
Ký tự UTF-8:  'R' 'u' 's' 't' ' ' 'a' 'n' ' ' 't' 'o' [  'à'  ]  'n'
Mã byte hex:  52  75  73  74  20  61  6E  20  74  6F   C3   A0   6E
                                                       ▲    ▲
                                         Byte đầu -----┘    └----- Byte tiếp nối (không phải ranh giới ký tự!)

- &sentence[0..4]   => "Rust"     (byte 0,1,2,3 -> HỢP LỆ)
- &sentence[5..13]  => "an toàn"  (byte 5..12 inclusive -> HỢP LỆ)
- &sentence[5..10]  => "an to"    (dừng ngay trước byte 10 là đầu 'à' -> HỢP LỆ)
- &sentence[5..11]  => PANIC!     (byte 11 nằm CHÍNH GIỮA ký tự 2-byte 'à' -> BỊ CHẶN TẠI RUNTIME!)
```

Trong UTF-8, mỗi ký tự ASCII chiếm `1` byte (`0xxxxxxx`), các chữ cái tiếng Việt có dấu như `'à'`, `'é'` thường chiếm `2` đến `3` byte (`110xxxxx 10xxxxxx` hoặc `1110xxxx 10xxxxxx 10xxxxxx`), còn emoji như `'🦀'` chiếm tới `4` byte (`11110xxx ...`). Rust cam kết kiểu `&str` luôn luôn là chuỗi UTF-8 hợp lệ (`valid UTF-8 invariant`), do đó nếu một lát cắt cố cắt ngang giữa byte 10 và byte 11 của `'à'`, chuỗi kết quả sẽ chứa byte nửa vời vô nghĩa. Để giữ lời hứa an toàn dữ liệu, Rust kích hoạt `panic!` ngay lập tức nếu chỉ số cắt không nằm trên ranh giới ký tự (`!s.is_char_boundary(idx)`). Trong sản xuất thực tế, khi cần rút gọn chuỗi xem trước (*truncation*) theo ngân sách byte tối đa (ví dụ giới hạn `max_bytes = 11`), giải pháp chuẩn xác nhất là lùi tối đa `3` bước để tìm chỉ số lớn nhất thỏa `text.is_char_boundary(end)` trước khi cắt `&text[..end]` — hoàn toàn không bao giờ `panic!` và hoàn toàn không cấp phát Heap!

Cuối cùng, phép mượn dẫn ta thẳng tới câu hỏi bản lề mở đường sang [Chương 08](./chuong_08.md): **khi một hàm trả về lát cắt `&str`, lát cắt đó sống được bao lâu?**
- Nếu hàm nhận đúng một tham chiếu đầu vào và trả về một tham chiếu (`fn first_word(text: &str) -> &str`), Rust tự suy luận (*Lifetime Elision*) rằng tham chiếu trả về đang mượn trực tiếp từ vùng nhớ của `text`. Nhờ đó, Borrow Checker tại nơi gọi sẽ tự động khóa quyền sửa đổi đối với biến chuỗi gốc chừng nào lát cắt trả về vẫn còn được sử dụng!
- Ngược lại, nếu bên trong hàm bạn tạo ra một `let local = String::from("tạm");` nằm trên Stack Frame của hàm con rồi cố trả về `&local`, khi hàm kết thúc biến `local` bị `Drop` và Stack Frame bị dọn sạch — trả về tham chiếu đó sẽ tạo ra con trỏ lơ lửng, nên trình biên dịch chặn ngay bằng lỗi **`E0515: cannot return reference to local variable`**. Và khi hàm nhận **hai hoặc nhiều** tham chiếu đầu vào khác nhau rồi trả về một tham chiếu (`fn pick(a: &str, b: &str) -> &str`), trình biên dịch không thể đoán đầu ra mượn từ `a` hay `b` nên sẽ báo lỗi **`E0106: missing lifetime specifier`** — bài toán mà ký hiệu `'a` ở Chương 08 sẽ giải quyết triệt để.

<details>
<summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Giả sử bạn có chuỗi `let s = String::from("Cà phê");` (trong đó `'C'`=1B, `'à'`=2B, `' '`=1B, `'p'`=1B, `'h'`=1B, `'ê'`=2B -> tổng 8 byte). Chuyện gì xảy ra khi thực thi hai thao tác sau?
1. `let slice = &s[..2];`
2. `let prefix = safe_utf8_prefix(&s, 2);` (với `safe_utf8_prefix` lùi về `is_char_boundary`)

- **Phân tích**:
  1. Byte 0 là `'C'`, byte 1 và byte 2 thuộc về ký tự 2-byte `'à'`. Vị trí `2` nằm **chính giữa** ký tự `'à'`, không phải ranh giới ký tự (`s.is_char_boundary(2) == false`). Vì thế `&s[..2]` gây **`panic!` tại runtime** với thông báo *"byte index 2 is not a char boundary"*.
  2. Ngược lại, `safe_utf8_prefix(&s, 2)` kiểm tra `s.is_char_boundary(2)` thấy `false`, lùi xuống `end = 1`, thấy `s.is_char_boundary(1) == true` nên trả về an toàn chuỗi `"C"` với **0 lần cấp phát Heap** và **0 nguy cơ sập tiến trình**.
</details>

### 6. Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

Bảng dưới đây đặt cơ chế chia sẻ tham chiếu của Rust 2024 cạnh ba nhóm ngôn ngữ phổ biến nhất hiện nay để làm rõ các đánh đổi kỹ thuật:

| Khía cạnh kỹ thuật | `C / C++` | `Python / JavaScript / Go` | `Rust 2024` |
|---|---|---|---|
| **Cơ chế chia sẻ dữ liệu** | Con trỏ thô (`T*`) hoặc tham chiếu `T&` không kiểm tra thời gian sống | Mọi đối tượng chia sẻ ngầm qua tham chiếu Heap (hoặc con trỏ có GC theo dõi) | Tham chiếu `&T` (đọc chung) và `&mut T` (sửa độc quyền) kiểm chứng lúc biên dịch |
| **An toàn Use-After-Free** | Không bảo đảm — dễ trỏ vào Stack đã thoát hoặc Heap đã `free` | An toàn nhờ Bộ gom rác (GC) giữ vật thể sống tới khi hết tham chiếu | An toàn tuyệt đối **0 GC**: Borrow Checker ép tham chiếu phải chết trước chủ sở hữu |
| **Chống Xung đột dữ liệu (Data Race)** | Lỗi thầm lặng / Undefined Behavior (cần tự kiểm bằng Mutex & kỷ luật) | Python có GIL; JS đơn luồng event loop; Go cho phép data race nếu quên `sync` | **Chặn 100% ở lúc biên dịch** trong Safe Rust qua *Aliasing XOR Mutability* |
| **Cắt lát chuỗi không sao chép** | `std::string_view` (C++17) — có thể biến thành con trỏ lơ lửng khi `string` đổi/hủy | Python/JS tạo bản sao chuỗi mới khi slice; Go slice chung bộ đệm nhưng không bảo vệ `string`/UTF-8 lúc ghi | `&str` mang tuổi thọ gắn chặt với chuỗi gốc, kiểm tra ranh giới UTF-8 chặt chẽ |
| **Chi phí lúc chạy (Runtime)** | 0 chi phí (đổi bằng rủi ro bảo mật) | Chi phí quét GC định kỳ, phân bổ Heap và khựng nhịp (*GC pause*) | **0 chi phí runtime** — mọi kiểm tra quyền mượn đều biến mất hoàn toàn sau khi biên dịch |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Nhận `&String` hoặc `&Vec<T>` trong tham số hàm chỉ đọc**:
   - ❌ **Đối mẫu**: `fn count_bytes(s: &String) -> usize` hoặc `fn sum_all(xs: &Vec<i64>) -> i64` — tự trói hàm vào cấu trúc sở hữu Heap, buộc người gọi đang cầm chuỗi tĩnh `"abc"` hoặc mảng Stack `[1, 2, 3]` phải cấp phát `String`/`Vec` thừa thãi.
   - ✅ **Chuẩn mực**: Viết `fn count_bytes(s: &str) -> usize` và `fn sum_all(xs: &[i64]) -> i64` để tận dụng *Deref coercion*, nhận mượt cả dữ liệu tĩnh, lát cắt con lẫn `String`/`Vec`.
2. **Lạm dụng `.clone()` vô tội vạ để "dỗ" Borrow Checker**:
   - ❌ **Đối mẫu**: Cứ gặp `E0502` là gọi `let copy = list.clone();` trước khi sửa `list`, âm thầm nhân đôi toàn bộ bộ đệm Heap trong vòng lặp nóng.
   - ✅ **Chuẩn mực**: Tận dụng **NLL** bằng cách sắp xếp mọi lệnh đọc (`&`) kết thúc trước điểm ghi (`&mut`), hoặc tách dữ liệu bằng `split_at_mut` / chia trường cấu trúc rời rạc để mượn trực tiếp với chi phí `0` byte Heap.
3. **Cắt lát chuỗi văn bản theo số byte cố định**:
   - ❌ **Đối mẫu**: Viết `&msg[..100]` để rút gọn thông báo tiếng Việt, gây *panic* bất ngờ ngay trên máy chủ khi byte thứ 100 rơi vào giữa một chữ cái có dấu hoặc emoji.
   - ✅ **Chuẩn mực**: Luôn kiểm tra `is_char_boundary` (như hàm `safe_utf8_prefix`) hoặc duyệt theo `.char_indices()` / `.chars().take(n)`.
4. **Cố tạo hai lát cắt khả biến bằng phép lấy chỉ số thủ công**:
   - ❌ **Đối mẫu**: Viết `let a = &mut arr[..mid]; let b = &mut arr[mid..];` rồi chuyển sang `unsafe` vì tưởng Rust không hỗ trợ.
   - ✅ **Chuẩn mực**: Gọi `let (a, b) = arr.split_at_mut(mid);` (hoặc `.chunks_mut()`, `.iter_mut()`) hoàn toàn trong Safe Rust với `#![forbid(unsafe_code)]`.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Hãy tự chạy từng thí nghiệm nhỏ dưới đây để quan sát tận mắt cách tham chiếu, giải tham chiếu `*`, NPO, NLL, *reborrowing*, cắt lát UTF-8 và `split_at_mut` hoạt động thực tế trong Rust 2024:

### Thí nghiệm 1: Mượn đọc (`&T`), Mượn sửa (`&mut T`), Giải tham chiếu (`*`) & Hoán đổi Rời rạc

```rust
fn inspect_len(text: &str) -> usize {
    text.len()
}

fn triple_in_place(val: &mut i32) {
    *val = (*val).saturating_mul(3); // Phải dùng `*` khi đọc/ghi số nguyên qua &mut
}

fn main() {
    let label = String::from("Nhật ký hệ thống");
    let r1 = &label;
    let r2 = &label;
    assert_eq!(inspect_len(r1), inspect_len(r2)); // Nhiều độc giả dùng song song

    let mut quota = 15;
    triple_in_place(&mut quota);
    assert_eq!(quota, 45);

    let (mut a, mut b) = (100, 200);
    std::mem::swap(&mut a, &mut b); // Hai `&mut` tới hai biến tách biệt hợp lệ 100%
    assert_eq!((a, b), (200, 100));
    println!("Thí nghiệm 1 OK: len={}, quota={quota}, a={a}, b={b}", inspect_len(&label));
}
```

### Thí nghiệm 2: Giải phẫu Con trỏ Mỏng, Tối ưu NPO `Option<&T>` & Con trỏ Béo

```rust
use std::mem::{size_of, size_of_val};

fn main() {
    let w = size_of::<usize>();
    let num = 42_i32;
    let r_num: &i32 = &num;
    let opt_num: Option<&i32> = Some(r_num);
    let owned = String::from("Rust 2024");
    let slice: &str = &owned[..4];

    assert_eq!(size_of_val(&r_num), w);       // Con trỏ mỏng: 1 word
    assert_eq!(size_of_val(&opt_num), w);     // NPO: Option<&T> cũng đúng 1 word!
    assert_eq!(size_of_val(&slice), 2 * w);   // Con trỏ béo &str: ptr + len = 2 word
    assert_eq!(size_of_val(&owned), 3 * w);   // String: ptr + len + cap = 3 word
    println!("Thí nghiệm 2 OK (word={w}B): &i32={}B, Option<&i32>={}B, &str={}B, String={}B",
        size_of::<&i32>(), size_of::<Option<&i32>>(), size_of::<&str>(), size_of::<String>());
}
```

### Thí nghiệm 3: Vòng đời Không từ vựng (NLL) & Phép Mượn lại (*Reborrowing*)

```rust
fn add_bonus(score: &mut i32, bonus: i32) {
    *score += bonus;
}

fn main() {
    let mut log = String::from("v1");
    let snap_a = &log;
    let snap_b = &log;
    println!("Đọc trước sửa: {snap_a} / {snap_b}"); // Lần dùng cuối của snap_a, snap_b

    // NLL cho phép mượn sửa ngay lập tức mà không cần khối `{}` bao quanh!
    log.push_str("-patched");
    assert_eq!(log, "v1-patched");

    let mut points = 50;
    let r_points: &mut i32 = &mut points;
    add_bonus(r_points, 10); // Implicit reborrow `&mut *r_points`, không làm mất `r_points`
    *r_points += 5;          // `r_points` tiếp tục hoạt động bình thường!
    assert_eq!(points, 65);
    println!("Thí nghiệm 3 OK: log='{log}', points={points}");
}
```

### Thí nghiệm 4: Cắt lát Chuỗi Zero-Copy & Tìm Ranh giới UTF-8 Không Bao giờ `panic!`

```rust
fn safe_prefix(text: &str, max_bytes: usize) -> &str {
    let mut end = max_bytes.min(text.len());
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

fn main() {
    let sentence = String::from("Rust an toàn");
    // Byte 11 nằm giữa ký tự 2-byte 'à' (bytes 10..12) -> phải tự lùi về byte 10!
    let p11 = safe_prefix(&sentence, 11);
    let p12 = safe_prefix(&sentence, 12);
    assert_eq!(p11, "Rust an to");
    assert_eq!(p12, "Rust an toà");

    // Chứng minh zero-copy: con trỏ của lát cắt nằm trùng điểm đầu của `sentence`
    assert_eq!(p11.as_ptr() as usize, sentence.as_ptr() as usize);
    println!("Thí nghiệm 4 OK: prefix(11)='{p11}', prefix(12)='{p12}'");
}
```

### Thí nghiệm 5: Mượn Lát cắt Khả biến & Tách Đôi Rời rạc Bằng `split_at_mut`

```rust
fn clamp_and_rebalance(buckets: &mut [i32], max_cap: i32, move_amt: i32) {
    for slot in buckets.iter_mut() {
        *slot = (*slot).clamp(0, max_cap);
    }
    let mid = buckets.len() / 2;
    let (left, right) = buckets.split_at_mut(mid);
    // Cả hai `&mut [i32]` cùng tồn tại song song an toàn tuyệt đối!
    left[left.len() - 1] -= move_amt;
    right[0] += move_amt;
}

fn main() {
    let mut pools = [-10, 80, 15, 250];
    clamp_and_rebalance(&mut pools, 100, 20);
    assert_eq!(pools, [0, 60, 35, 100]);
    println!("Thí nghiệm 5 OK: pools sau điều tiết = {pools:?}");
}
```

> **Mã nguồn chuẩn thực hành đầy đủ (`code/ch07/src/main.rs`)**: Cài đặt hoàn chỉnh hệ thống mượn đọc/sửa, giải phẫu kích thước con trỏ `BorrowMemoryLayout`, thống kê và cắt lát UTF-8 `safe_utf8_prefix`, bộ phân tích bản ghi log *zero-copy* `split_log_record`, chuẩn hóa lát cắt khả biến tại chỗ `normalize_scores_in_place`, tách mượn `rebalance_halves`, quy trình NLL `nll_inspect_and_redact`, và cửa sổ trượt `sliding_window_sums` kèm **24 unit tests** dùng `#![forbid(unsafe_code)]` và `0` `#[allow(dead_code)]`.

### Giải phẫu Kiến trúc Crate `ch07` & Các Bất biến Cốt lõi

Crate [code/ch07/src/main.rs](./code/ch07/src/main.rs) kết hợp trọn vẹn toàn bộ khái niệm mượn tham chiếu vào một mô-đun xử lý văn bản và bộ đệm *zero-copy* thuần `std` (`#![forbid(unsafe_code)]`), tất định 100%:

1. **Nhóm hàm cơ bản & Giải tham chiếu (`string_length`, `add_greeting`, `double`, `scale_and_bias`, `swap_values`)**:
   - `string_length(text: &str) -> usize` sử dụng tham số `&str` thay vì `&String` để tránh cảnh báo `clippy::ptr_arg` và chấp nhận cả `&String` (qua *Deref coercion*) lẫn chuỗi tĩnh.
   - `double` và `scale_and_bias` minh họa phép giải tham chiếu tường minh ở cả vế trái lẫn vế phải (`*n = (*n).saturating_mul(2)`), kết hợp số học bão hòa (*saturating arithmetic*) để không bao giờ tràn số khi kiểm thử biên `i32::MAX`.
   - `swap_values` chứng minh hai tham chiếu khả biến `&mut a`, `&mut b` tới hai ô nhớ rời rạc hoàn toàn hợp lệ đồng thời.
2. **Giải phẫu Kích thước Stack di động (`BorrowMemoryLayout` & `inspect_borrow_layout`)**:
   - Mọi phép kiểm tra kích thước đều đối chiếu theo `word_bytes = size_of::<usize>()` (`1 * w` cho `&i32`, `&mut i32`, `Option<&i32>`; `2 * w` cho `&str` và `&mut [u8]`; `3 * w` cho `String`), bảo đảm bộ test chạy đúng bất kể trên máy tính 64-bit hay mục tiêu WebAssembly 32-bit `wasm32-wasip1`.
3. **Cắt lát UTF-8 & Phân tích Log Không Sao Chép (`utf8_byte_stats`, `safe_utf8_prefix`, `first_word`, `split_log_record`)**:
   - `safe_utf8_prefix` dùng `is_char_boundary` lùi tối đa `3` byte để bảo đảm tiền tố `&text[..end]` không bao giờ `panic!` giữa ký tự tiếng Việt hoặc emoji 4 byte.
   - `split_log_record` phân tách `"LEVEL|SERVICE|MESSAGE"` thành `Result<(&str, &str, &str), &'static str>` nhờ *Lifetime Elision*: ba lát cắt trả về trỏ trực tiếp vào vùng byte bên trong `line` gốc (được chứng minh trong `test_11` bằng cách kiểm tra địa chỉ con trỏ `as_ptr() as usize` nằm trọn trong khoảng địa chỉ của `line`) — **0 byte Heap được cấp phát**.
4. **Mượn Lát cắt Khả biến, `split_at_mut`, NLL & Cửa sổ Đọc (`normalize_scores_in_place`, `rebalance_halves`, `nll_inspect_and_redact`, `sliding_window_sums`)**:
   - `rebalance_halves` chứng minh sức mạnh của `split_at_mut`: giữ đồng thời `donor: &mut i32` ở nửa trái và `receiver: &mut i32` ở nửa phải để chuyển số dư mà không cần `unsafe` và bảo toàn bất biến tổng `left_sum + right_sum`.
   - `nll_inspect_and_redact` kết hợp hai tham chiếu đọc song song (`reader_a`, `reader_b`) để kiểm tra sự tồn tại của nhãn bí mật, rồi ngay sau lần dùng cuối của chúng thì lấy `&mut String` chỉnh sửa tại chỗ bằng `replace_range` với con trỏ bước nhảy `cursor` chống lặp vô hạn ngay cả khi `secret_tag == "[REDACTED]"`.
   - `sliding_window_sums` mượn lát cắt chỉ đọc `&[i64]` (nhận được cả `&Vec<i64>` lẫn `&[i64; N]`), dùng `windows(window)` và `checked_add` để tính tổng trượt an toàn trước tràn số.

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Dưới đây là 5 mã lỗi biên dịch kinh điển nhất của Borrow Checker mà bạn sẽ thường xuyên gặp và cần đọc thành thạo ngay từ cái nhìn đầu tiên:

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục chuẩn xác |
|---|---|---|---|
| **E0499** | `cannot borrow 'x' as mutable more than once at a time` | Tạo từ hai tham chiếu khả biến `&mut` trở lên trỏ tới cùng một biến hoặc cùng một mảng trong vùng sống chồng lấn. | Kết thúc vòng đời `&mut` thứ nhất trước khi tạo `&mut` thứ hai, hoặc dùng `split_at_mut` nếu thao tác trên hai nửa lát cắt. |
| **E0502** | `cannot borrow 'x' as mutable because it is also borrowed as immutable` | Đang giữ tham chiếu đọc `&x` còn sống (còn được dùng ở dòng dưới) mà lại yêu cầu quyền sửa `&mut x`. | Đưa toàn bộ thao tác đọc xong xuôi trước điểm sửa để NLL giải phóng `&x`, hoặc dùng giá trị sao chép nhỏ thay vì giữ `&`. |
| **E0596** | `cannot borrow 'x' as mutable, as it is not declared as mutable` | Cố tạo `&mut x` hoặc gọi phương thức `&mut self` trên một biến gốc khai báo thiếu từ khóa `mut`. | Khai báo biến gốc với `let mut x = ...;` (hoặc đổi chữ ký hàm nhận `mut x` / `&mut T`). |
| **E0507** | `cannot move out of '*r' which is behind a shared reference` | Cố chuyển quyền sở hữu một giá trị không `Copy` (như `String`) ra khỏi một tham chiếu đọc `&` hoặc `&mut`. | Chỉ mượn tiếp phần tử bên trong (`&r.field`), dùng `.clone()` nếu thực sự cần bản sở hữu mới, hoặc dùng `std::mem::take` với `&mut`. |
| **E0515** | `cannot return reference to local variable 's'` | Cố trả về `&s` trỏ tới biến cục bộ được tạo bên trong thân hàm, tạo nguy cơ con trỏ lơ lửng khi khung ngăn xếp thoát. | Trả về luôn giá trị sở hữu `String` (chuyển giao qua Move), hoặc nhận tham chiếu đầu vào để trả về lát cắt mượn từ ngoài (xem [Chương 08](./chuong_08.md)). |

### Chẩn đoán Thực tế `rustc` Khi Vi phạm `E0502` và `E0499`

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (đánh dấu `rust,ignore` để minh họa chẩn đoán):
fn borrow_conflict() {
    let mut cache = String::from("Táo, Cam");
    let reader = &cache;
    cache.push_str(", Xoài");
    println!("{reader}");
}

fn double_mut_slice() {
    let mut buckets = [10, 20, 30, 40];
    let left = &mut buckets[..2];
    let right = &mut buckets[2..];
    left[0] += right[0];
}
```

Đầu ra chẩn đoán nguyên bản từ `rustc`:

```text
error[E0502]: cannot borrow `cache` as mutable because it is also borrowed as immutable
 --> src/main.rs:4:5
  |
3 |     let reader = &cache;
  |                  ------ immutable borrow occurs here
4 |     cache.push_str(", Xoài");
  |     ^^^^^^^^^^^^^^^^^^^^^^^^ mutable borrow occurs here
5 |     println!("{reader}");
  |                ------ immutable borrow later used here

error[E0499]: cannot borrow `buckets` as mutable more than once at a time
  --> src/main.rs:11:22
   |
10 |     let left = &mut buckets[..2];
   |                     ------- first mutable borrow occurs here
11 |     let right = &mut buckets[2..];
   |                      ^^^^^^^ second mutable borrow occurs here
12 |     left[0] += right[0];
   |     ------- first borrow later used here
   |
   = help: use `.split_at_mut(position)` to obtain two mutable non-overlapping sub-slices
```

Hãy đọc cấu trúc ba điểm neo mà `rustc` luôn vẽ ra cho bạn: (1) dòng nơi phép mượn đầu tiên **bắt đầu**, (2) dòng nơi phép mượn xung đột **xảy ra**, và (3) dòng nơi phép mượn đầu tiên **được dùng lại về sau** (chính dòng thứ ba này kéo vùng sống NLL của phép mượn đầu tiên trùm qua dòng thứ hai!). Nếu bạn cắt đứt sự phụ thuộc bằng cách dời lần sử dụng ở dòng 5 lên trước dòng 4, hoặc đổi phép cắt lát thành `split_at_mut` đúng như dòng gợi ý `help:` của trình biên dịch, cả hai lỗi biến mất ngay lập tức.

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ
1. **Vay mượn giữ nguyên quyền sở hữu**: `&T` (đọc) và `&mut T` (sửa) truyền quyền truy cập tạm thời qua con trỏ được kiểm chứng an toàn, chấm dứt sự cồng kềnh của việc trả ngược Tuple.
2. ***Aliasing XOR Mutability* bảo vệ cả đơn luồng lẫn đa luồng**: Hoặc nhiều `&T`, hoặc duy nhất một `&mut T` — triệt tiêu cả *Use-After-Free* do tái cấp phát Heap lẫn *Data Race*.
3. **NLL & *Reborrowing* giúp mã tự nhiên**: Phép mượn hết hiệu lực ngay tại lần dùng cuối theo luồng điều khiển (NLL), còn truyền `r: &mut T` vào hàm sẽ tự thực hiện *reborrow* `&mut *r` mà không đánh mất `r`.
4. **Ưu tiên `&str` / `&[T]` & lưu ý ranh giới UTF-8**: *Deref coercion* biến `&String` / `&Vec<T>` thành lát cắt `ptr | len` không cấp phát Heap; luôn kiểm tra `is_char_boundary` trước khi cắt byte trên văn bản tiếng Việt.
5. **Tách mượn lát cắt bằng `split_at_mut`**: Khi cần sửa hai phần tử hay hai vùng khác nhau của cùng một mảng/slice cùng lúc trong Safe Rust, dùng `split_at_mut` thay cho hai phép cắt `&mut` trực tiếp.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Mượn sửa tại chỗ & Lát cắt UTF-8 An toàn)**:
   Viết hai hàm: `add_wish(message: &mut String)` nối trực tiếp chuỗi `", chúc bạn học tốt Rust!"` vào chuỗi gốc (sửa tại chỗ mà không cướp quyền sở hữu), và `preview_utf8(text: &str, max_bytes: usize) -> &str` sử dụng `safe_utf8_prefix` của crate `ch07` để cắt tiền tố hiển thị an toàn không gây `panic!` trên chuỗi tiếng Việt. Kiểm chứng kết quả trong `main()`.

2. **Bài tập 2 (Trung bình — Kiểm toán Borrow Checker `E0502` & Đường ống Log NLL)**:
   Quan sát đoạn mã gây lỗi biên dịch `E0502` dưới đây:
   ```rust,ignore
   let mut list = String::from("Táo, Cam");
   let reader = &list;
   list.push_str(", Xoài");
   println!("Danh sách quả: {reader}");
   ```
   Hãy giải thích chuỗi sự kiện NLL gây xung đột, sau đó viết hàm `audit_and_append_fruit(list: &mut String, extra: &str, secret_tag: &str) -> (usize, usize)` tận dụng quy tắc NLL (hoàn tất đọc trước khi ghi, kết hợp gọi `nll_inspect_and_redact` từ `ch07`) để đọc độ dài ban đầu, che dấu thẻ bí mật nếu có, và nối thêm `extra` mà không tạo bất kỳ bản `.clone()` dư thừa nào.

3. **Bài tập 3 (Nâng cao — Tách mượn Khả biến hai Chỉ số Bất kỳ bằng `split_at_mut` Không Dùng `unsafe`)**:
   Trong `ch07`, hàm `rebalance_halves` chuyển số dư cố định qua ranh giới chính giữa lát cắt. Hãy nâng cấp thành hàm tổng quát `transfer_between_indices(buckets: &mut [i32], from_idx: usize, to_idx: usize, amount: i32) -> Result<(), &'static str>` sử dụng `split_at_mut` để giữ đồng thời hai tham chiếu `&mut i32` tới hai vị trí **bất kỳ** `from_idx != to_idx` (kể cả khi `from_idx > to_idx` lẫn `from_idx < to_idx`) mà không dùng `unsafe` và không kích hoạt `E0499`. Kiểm tra đủ biên chỉ số, `from_idx == to_idx`, `amount < 0`, số dư không đủ, tràn số `checked_add`, và kiểm thử bảo toàn tổng mảng.

---

### Gợi ý & Lời giải

<details>
<summary><b>Bài tập 1 — Gợi ý</b></summary>

`add_wish` nhận `message: &mut String` và gọi `message.push_str(...)`. `preview_utf8` có thể ủy quyền trực tiếp cho `safe_utf8_prefix(text, max_bytes)` đang có sẵn trong module cha của `ch07` để bảo đảm dừng đúng ranh giới UTF-8.
</details>

<details>
<summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
fn add_wish(message: &mut String) {
    message.push_str(", chúc bạn học tốt Rust!");
}

fn preview_utf8(text: &str, max_bytes: usize) -> &str {
    safe_utf8_prefix(text, max_bytes)
}

fn main() {
    let mut msg = String::from("Chào bạn");
    add_wish(&mut msg);
    assert_eq!(msg, "Chào bạn, chúc bạn học tốt Rust!");

    // Byte 9 nằm ngay giữa ký tự 3-byte 'ạ' (bytes 7..10) trong "bạn", tự động lùi sạch về "Chào b"
    let snippet = preview_utf8(&msg, 9);
    assert_eq!(snippet, "Chào b");
    println!("Thông điệp đầy đủ: '{msg}' | Xem trước an toàn: '{snippet}'");
}
```
</details>

<details>
<summary><b>Bài tập 2 — Gợi ý</b></summary>

Lỗi `E0502` xảy ra vì `reader = &list` vẫn còn sống qua lệnh `list.push_str(...)` để đợi `println!` phía dưới dùng lại. Hãy hoàn tất mọi phép đọc `&list` trước điểm gọi `list.push_str(extra)`, rồi gọi `nll_inspect_and_redact(list, secret_tag)` để sửa tại chỗ theo đúng chuẩn NLL.
</details>

<details>
<summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
fn audit_and_append_fruit(
    list: &mut String,
    extra: &str,
    secret_tag: &str,
) -> (usize, usize) {
    // Pha 1: Hoàn tất mượn đọc trước khi bất kỳ thao tác ghi nào diễn ra
    let initial_bytes = string_length(list);
    let _snap: &str = list.as_str();
    // Kết thúc lần dùng cuối của các tham chiếu đọc tại đây -> NLL trả quyền W ngay lập tức!

    // Pha 2: Mượn sửa nối thêm phần tử mới và che thẻ bí mật nếu tồn tại
    list.push_str(extra);
    let (_, _, final_bytes) = nll_inspect_and_redact(list, secret_tag);
    (initial_bytes, final_bytes)
}

fn main() {
    let mut list = String::from("Táo, Cam");
    let reader = &list;
    assert_eq!(reader, "Táo, Cam"); // Đọc xong hoàn toàn trước khi sửa!

    let (before, after) = audit_and_append_fruit(&mut list, ", Xoài, TOKEN", "TOKEN");
    assert_eq!(before, 9);
    assert_eq!(list, "Táo, Cam, Xoài, [REDACTED]");
    assert_eq!(after, list.len());
    println!("Cập nhật hợp lệ qua NLL: {before}B -> {after}B | '{list}'");
}
```
</details>

<details>
<summary><b>Bài tập 3 — Gợi ý</b></summary>

So sánh `from_idx` và `to_idx`: chọn điểm chia `split_pos = from_idx.min(to_idx) + 1`, gọi `let (left, right) = buckets.split_at_mut(split_pos);`. Khi đó phần tử có chỉ số nhỏ nằm trong `left[small]` và phần tử có chỉ số lớn nằm trong `right[large - split_pos]`. Cả hai `&mut i32` thu được hoàn toàn rời rạc để kiểm tra và cập nhật cùng lúc.
</details>

<details>
<summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
fn transfer_between_indices(
    buckets: &mut [i32],
    from_idx: usize,
    to_idx: usize,
    amount: i32,
) -> Result<(), &'static str> {
    if from_idx >= buckets.len() || to_idx >= buckets.len() {
        return Err("chỉ số ngăn vượt quá giới hạn lát cắt");
    }
    if from_idx == to_idx {
        return Err("không thể chuyển trong cùng một ngăn");
    }
    if amount < 0 {
        return Err("số lượng chuyển không được âm");
    }

    let split_pos = from_idx.min(to_idx) + 1;
    let (left, right) = buckets.split_at_mut(split_pos);

    let (donor, receiver) = if from_idx < to_idx {
        (&mut left[from_idx], &mut right[to_idx - split_pos])
    } else {
        (&mut right[from_idx - split_pos], &mut left[to_idx])
    };

    if *donor < amount {
        return Err("ngăn nguồn không đủ số dư");
    }
    let next_receiver = receiver
        .checked_add(amount)
        .ok_or("tràn số nguyên i32 ở ngăn nhận")?;
    *donor -= amount;
    *receiver = next_receiver;
    Ok(())
}

fn main() {
    let mut pools = [40, 10, 85, 25];
    let sum_before: i32 = pools.iter().sum();

    // Chuyển xuôi: index 2 -> index 0
    transfer_between_indices(&mut pools, 2, 0, 35).unwrap();
    // Chuyển ngược: index 0 -> index 3
    transfer_between_indices(&mut pools, 0, 3, 15).unwrap();

    assert_eq!(pools, [60, 10, 50, 40]);
    assert_eq!(pools.iter().sum::<i32>(), sum_before);
    assert!(transfer_between_indices(&mut pools, 1, 1, 5).is_err());
    assert!(transfer_between_indices(&mut pools, 1, 2, 999).is_err());
    println!("Chuyển rời rạc an toàn không dùng unsafe: {pools:?}");
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Steve Klabnik & Carol Nichols — *The Rust Programming Language* (Ch. 4 & Ch. 10.3: Ownership, Borrowing & Lifetimes).
2. Will Crichton & Shriram Krishnamurthi — *Rust Book Experiment (Brown University)* (<https://rust-book.cs.brown.edu/>): mô hình quyền đọc/ghi/sở hữu.
3. Nicholas Matsakis & Felix Klock — *RFC 2094: Non-Lexical Lifetimes (NLL)* (<https://rust-lang.github.io/rfcs/2094-nll.html>).
