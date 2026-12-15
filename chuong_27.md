# Chương 27: Danh sách liên kết & Con trỏ thông minh: Box, Rc, RefCell (Linked Lists & Smart Pointers: Box, Rc, RefCell)

## Giới thiệu & Mục tiêu học tập

Trong giáo trình cấu trúc dữ liệu truyền thống bằng C hoặc C++, **Danh sách liên kết (*Linked List*)** thường là bài tập nhập môn ngay sau mảng tĩnh ([Chương 26](./chuong_26.md)). Thế nhưng trong thế giới Rust, chính cấu trúc tưởng chừng đơn giản này lại nổi tiếng là bài kiểm tra khắc nghiệt nhất đối với người mới học — đến mức cộng đồng lập trình Rust viết riêng cả một cuốn sách kinh điển mang tên *"Learn Rust With Entirely Too Many Linked Lists"* chỉ để giải phẫu từng lớp vấn đề của nó.

Sự thật kỹ thuật đằng sau nghịch lý ấy không nằm ở việc Rust làm khó lập trình viên, mà nằm ở **những lỗ hổng bộ nhớ ẩn sâu trong danh sách liên kết C/C++** suốt nhiều thập kỷ. Trong các hàng đợi nhân hệ điều hành (như `list_head` của Linux), bộ phân giải gói tin mạng, hay cây DOM của trình duyệt viết bằng C/C++, một nút thường được trỏ tới đồng thời bởi nhiều con trỏ trần: con trỏ `head`, con trỏ `tail`, con trỏ `prev`/`next`, hoặc con trỏ tạm đang giữ trong một vòng lặp. Chỉ cần một hàm ở nhánh khác gọi `free(node)` sớm hơn dự kiến trong khi một con trỏ khác vẫn còn lưu địa chỉ cũ, hệ thống lập tức hứng chịu lỗ hổng **Sử dụng sau khi giải phóng (*Use-After-Free — CWE-416*)** hoặc **Giải phóng kép (*Double Free — CWE-415*)** ([Chương 38](./chuong_38.md)) — hai trong số những nguyên nhân hàng đầu gây leo thang đặc quyền và thực thi mã từ xa trong lịch sử an ninh mạng.

Ở thái cực ngược lại, ngay cả trong ngôn ngữ an toàn bộ nhớ, một chi tiết tưởng như vô hại vẫn có thể đánh sập hệ thống đang chạy thật: vào tháng 5 năm 2015, ngay trước thềm ra mắt Rust 1.0, cộng đồng phát hiện sự cố lịch sử mang tên **Leakpocalypse** liên quan tới `std::thread::scoped` và vòng tham chiếu của con trỏ đếm `Rc`. Sự kiện đó khẳng định một ranh giới sống còn của kỹ thuật hệ thống: **An toàn bộ nhớ (*Memory Safety*)** đảm bảo không có con trỏ lơ lửng hay ghi đè vùng nhớ đã hủy, nhưng rò rỉ bộ nhớ từ chu trình tham chiếu mạnh hoặc `std::mem::forget` vẫn hoàn toàn có thể xảy ra trong Safe Rust nếu kiến trúc sư không kiểm soát chặt đồ thị sở hữu ([Chương 06](./chuong_06.md), [Chương 39](./chuong_39.md)). Chưa hết, một danh sách liên kết hàng triệu nút dùng hàm hủy đệ quy mặc định của trình biên dịch còn có thể làm **tràn ngăn xếp (*Stack Overflow*)** ngay khi biến ra khỏi tầm vực!

Kế thừa trực tiếp nền tảng về phân cấp bộ nhớ đệm CPU và Ngăn xếp/Heap từ [Chương 01](./chuong_01.md) và [Chương 05](./chuong_05.md), quy tắc Sở hữu và Di chuyển ở [Chương 06](./chuong_06.md), Vay mượn và Vòng đời ở [Chương 07](./chuong_07.md)–[Chương 08](./chuong_08.md), cơ chế `Drop` và chặn *Partial Move* ở [Chương 09](./chuong_09.md), kiểu đệ quy ở [Chương 10](./chuong_10.md), đặc tính hàm bất biến chia sẻ cấu trúc ở [Chương 13](./chuong_13.md), tính chất `!Send`/`!Sync` ở [Chương 15](./chuong_15.md), bộ lặp ở [Chương 16](./chuong_16.md), và lưu trữ vùng nhớ liền kề ở [Chương 26](./chuong_26.md), chương này đưa bạn làm chủ toàn bộ hệ sinh thái **Con trỏ thông minh (*Smart Pointers*)** của **Rust 2024** (`Box<T>`, `Rc<T>`, `Weak<T>`, `Cell<T>`, `RefCell<T>`, `Cow<'a, T>`). Kiến thức tại đây mở đường trực tiếp cho `VecDeque` và hàng đợi ở [Chương 28](./chuong_28.md), cấu trúc cây nhị phân ở [Chương 29](./chuong_29.md), đồng thời đa luồng với `Arc<Mutex<T>>`, và mô hình đấu trường chỉ số ECS ở [Chương 68](./chuong_68.md). Toàn bộ thuật ngữ đối chiếu Việt–Anh được chuẩn hóa trong [GLOSSARY.md](./GLOSSARY.md).

Mục tiêu học tập của chương này:
- Giải thích vì sao kiểu tự tham chiếu có kích thước vô hạn và cách `Box<T>` neo địa chỉ trên ngăn xếp.
- Phân biệt sở hữu độc quyền của `Box<T>`, đồng sở hữu `Rc<T>`, và khả biến nội tại của `Cell<T>`/`RefCell<T>`.
- Thao tác `Option::take` và `Drop` lặp nhằm hoán đổi con trỏ an toàn mà không làm tràn ngăn xếp.
- Thiết kế cấu trúc bất biến chia sẻ đuôi bằng `Rc<T>` và tối ưu hóa cấp phát bằng `Cow<'_, str>`.
- Ngăn chặn rò rỉ chu trình trong danh sách liên kết đôi bằng `Weak<T>` kết hợp `RefCell<T>`.
- Đánh giá đánh đổi bộ nhớ đệm giữa `Box`, `Rc<RefCell>`, con trỏ thô và `ArenaList` trên `Vec`.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Để cảm nhận chính xác sự khác biệt giữa danh sách liên kết và vùng nhớ liền kề đã học ở [Chương 26](./chuong_26.md), cũng như vai trò riêng biệt của từng loại con trỏ thông minh trong thư viện chuẩn Rust, hãy quan sát hai mô hình đời thực dưới đây:

```text
┌──────────────────────────────────────────────────────────────────────────────────────┐
│        HÌNH TƯỢNG ĐỜI SỐNG: MẬT THƯ RẢI RÁC & BỘ CÔNG CỤ QUẢN LÝ CHÌA KHÓA           │
├──────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                      │
│ [1. DANH SÁCH LIÊN KẾT: CHUỖI PHONG BÌ TRUY TÌM KHO BÁU]                             │
│   ┌───────────────┐      ┌───────────────┐      ┌───────────────┐      ┌───────────┐ │
│   │ Phong bì #1   │      │ Phong bì #2   │      │ Phong bì #3   │      │   None    │ │
│   │ Dữ liệu: 10   │────► │ Dữ liệu: 20   │────► │ Dữ liệu: 30   │────► │ (Kết thúc │ │
│   │ "Tới cầu thang│      │ "Tới ghế đá"  │      │ "Hết đường"   │      │  chuỗi)   │ │
│   └───────────────┘      └───────────────┘      └───────────────┘      └───────────┘ │
│   · Thêm đầu chuỗi: chỉ cần viết Phong bì #0 trỏ tới Phong bì #1 (không dời các tờ). │
│   · Tìm tờ thứ 100: bắt buộc đọc lần lượt từ tờ #1 qua 99 tờ phía trước -> O(N).     │
│                                                                                      │
│ [2. NĂM CÔNG CỤ QUẢN LÝ QUYỀN SỞ HỮU TRONG RUST 2024]                                │
│                                                                                      │
│   · Box<T>      : Hộp két sắt ĐỘC QUYỀN — chỉ 1 người giữ chìa; mất người -> hủy két.│
│   · Rc<T>       : Căn hộ ĐỒNG SỞ HỮU — gắn cảm biến đếm số chìa khóa chính (`strong`)│
│                   đang lưu hành; chỉ dọn dẹp phòng khi người cuối trả chìa (= 0).    │
│   · Weak<T>     : Thẻ khách tham quan (`weak`) — gõ cửa xem nhà còn người ở không;   │
│                   không tính vào số chủ nhà -> KHÔNG BAO GIỜ giữ căn hộ kẹt mãi mãi! │
│   · RefCell<T>  : Bác bảo vệ trực cửa lúc chạy — kiểm thẻ: nhiều người vào ĐỌC chung │
│                   hoặc CHỈ 1 người vào SỬA; chen ngang lúc có người khác -> báo động!│
│   · Cow<'_, T>  : Bản sao chép lười — ai đọc nguyên bản thì xem trực tiếp (0 giấy);  │
│                   chỉ khi nào thực sự cần sửa câu chữ mới đi photo một bản mới!      │
└──────────────────────────────────────────────────────────────────────────────────────┘
```

### 1. Chuỗi phong bì mật thư so với Dãy tủ khóa phòng Gym

Nếu mảng và `Vec<T>` ở [Chương 26](./chuong_26.md) giống như một dãy tủ khóa đánh số liên tiếp từ `0` đến `N - 1` gắn sát nhau trên một bức tường dài, nơi bạn bước thẳng tới tủ số `75` chỉ trong một nhịp chân ($O(1)$), thì **danh sách liên kết (*linked list*)** giống như trò chơi truy tìm kho báu bằng phong bì mật thư. Phong bì thứ nhất giấu ở gốc cây và chỉ chứa tọa độ của phong bì thứ hai nằm dưới cầu thang; phong bì thứ hai lại chỉ ra ghế đá công viên; phong bì cuối cùng ghi dấu kết thúc (`None`).

Cách tổ chức rời rạc này mang lại một siêu năng lực và hai cái giá vật lý đắt đỏ:
- **Siêu năng lực chèn/gỡ ở vị trí đã nắm tay ($O(1)$)**: Khi muốn nhét thêm một phong bì mới lên đầu hành trình, bạn không cần dời bất kỳ chiếc tủ nào trên bức tường. Bạn chỉ cần tạo một phong bì mới, ghi địa chỉ của phong bì đầu cũ vào phần chỉ dẫn `next`, rồi cập nhật biến `head` trỏ vào phong bì mới.
- **Cái giá thứ nhất — mất truy cập ngẫu nhiên ($O(N)$)**: Vì phong bì nằm rải rác khắp khu phố (các địa chỉ phân mảnh trên Heap), bạn không thể tính công thức `địa_chỉ_gốc + 75 * kích_thước` như mảng để nhảy thẳng tới phần tử thứ 75. Bạn buộc phải đi bộ qua từng phong bì một.
- **Cái giá thứ hai — trượt bộ nhớ đệm phần cứng (*CPU Cache Miss*)**: Trên vi xử lý hiện đại, việc đọc tuần tự một dãy tủ liền kề cho phép bộ nạp trước phần cứng (*hardware prefetcher*) kéo sẵn dữ liệu từ RAM vào bộ nhớ đệm L1 chỉ trong 1–4 chu kỳ xung nhịp. Ngược lại, đuổi theo từng địa chỉ rải rác của danh sách liên kết (*pointer chasing*) khiến CPU thường xuyên phải chờ nạp từng dòng bộ nhớ đệm mới từ RAM chính, làm chậm vòng lặp gấp nhiều lần dù độ phức tạp lý thuyết vẫn là $O(N)$.

### 2. Vì sao C/C++ vẽ mũi tên hai chiều dễ dàng còn Rust yêu cầu đúng "chìa khóa"?

Trong ngôn ngữ C, mỗi phong bì chỉ chứa một địa chỉ số nguyên thô (`Node* prev`, `Node* next`). Bạn muốn phong bì 2 trỏ ngược lại phong bì 1 bao nhiêu mũi tên tùy ý, trình biên dịch C đều gật đầu cho qua — nhưng đổi lại, nó **không có bất kỳ bảo đảm nào** về việc ai chịu trách nhiệm giải phóng phong bì nào và khi nào mũi tên kia trở thành địa chỉ rác trỏ vào vùng nhớ đã bị xóa.

Rust không từ chối danh sách liên kết; Rust buộc bạn phải **nói rõ bản chất sở hữu của từng mũi tên**:
- Nếu mỗi phong bì chỉ có **một chủ sở hữu duy nhất** từ đầu xuống cuối, hãy dùng chiếc két sắt độc quyền `Box<T>`.
- Nếu một phần đuôi của chuỗi mật thư cần được **nhiều nhánh lịch sử cùng chia sẻ bất biến** mà không sao chép, hãy dùng hợp đồng đồng sở hữu đếm chìa khóa `Rc<T>`.
- Nếu một cấu trúc hai chiều hoặc đồ thị bắt buộc hai nút phải cùng nhìn thấy nhau và **cập nhật liên kết qua tham chiếu chung**, hãy kết hợp `Rc<RefCell<T>>` (đặt bác bảo vệ kiểm tra quyền đọc-ghi lúc chạy) cùng thẻ khách `Weak<T>` cho mũi tên quay ngược để tránh tình trạng hai người giữ chìa khóa của nhau mãi mãi khiến căn hộ không bao giờ được dọn dẹp.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Kích thước Đệ quy (`E0072`), Bố cục Vật lý `Box<T>` & Tối ưu hóa Khe trống (*Niche Optimization*)

Trình biên dịch `rustc` phải biết **chính xác đến từng byte** kích thước của mọi kiểu dữ liệu cục bộ trước khi phát sinh mã máy tạo khung ngăn xếp (*Stack Frame* — [Chương 05](./chuong_05.md)). Nếu bạn cố tình định nghĩa trực tiếp một nút danh sách liên kết chứa chính nó như ở [Chương 10](./chuong_10.md):

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH E0072:
struct BrokenNode {
    value: i32,
    next: Option<BrokenNode>, // Lỗi biên dịch E0072: đệ quy vô tận!
}
```

Khi tính kích thước `BrokenNode`, trình biên dịch thiết lập phương trình:
$$\text{size}(\text{BrokenNode}) = \text{size}(\text{i32}) + \text{size}(\text{Option}\langle\text{BrokenNode}\rangle) \ge 4 + \text{size}(\text{BrokenNode}) = \infty$$

Vì không thể cấp phát một khung ngăn xếp có dung lượng vô tận, `rustc` chặn đứng ngay lập tức tại bước kiểm tra kiểu bằng mã lỗi **`E0072: recursive type 'BrokenNode' has infinite size`**. Cách cắt đứt vòng lặp kích thước kinh điển là chèn một lớp **gián tiếp (*indirection*)** có kích thước cố định bằng **`Box<T>`**:

```text
BỐ CỤC VẬT LÝ TRONG RAM: `BrokenNode` VS `Option<Box<Node<i32>>>` (KIẾN TRÚC 64-BIT)

[A] ĐỆ QUY TRỰC TIẾP (E0072 — BỊ CHẶN):
    Stack: ┌────────────────────────────────────────────────────────┐
           │ value (4B) │ Option<BrokenNode { value (4B) │ ... ∞ }> │
           └────────────────────────────────────────────────────────┘

[B] BỌC GIÁN TIẾP BẰNG `Box<T>` + TỐI ƯU HÓA KHE TRỐNG (NICHE OPTIMIZATION):
    Stack (`list: LinkedList<i32>`):             Heap (Cấp phát động từng nút rời):
    ┌──────────────────┬──────────────┐          ┌──────────────────────────────────┐
    │ head (8 bytes)   │ length (8 B) │ ───────► │ value: 30 (4B)│ next: 0x7f..a080 │
    │ = 0x7f..a040     │ = 2          │          │ + 4B padding  │ (8 bytes)        │
    └──────────────────┴──────────────┘          └───────────────┴─────────┬────────┘
                                                                           │
                                                 ┌─────────────────▼─────────────────┐
                                                 │ value: 10 (4B)│ next: 0x00..0000  │
                                                 │ + 4B padding  │ (= Option::None!) │
                                                 └───────────────────────────────────┘

    ĐẶC ĐIỂM MẪU BIT (NICHE OPTIMIZATION):
    · `Box<T>` bên trong bọc `NonNull<T>`: địa chỉ `0x0000_0000_0000_0000` (NULL) BẤT HỢP PHÁP.
    · `rustc` tận dụng đúng khe bit `0x0` đó để mã hóa `Option::None`!
    · Hệ quả: `size_of::<Box<Node<i32>>>() == 8 bytes`
               `size_of::<Option<Box<Node<i32>>>>() == 8 bytes` (0 byte thẻ phân biệt enum!)
```

Sơ đồ vật lý trên phơi bày ba tính chất tối quan trọng của `Box<T>` trong Rust 2024:

1. **Chi phí bằng không (*Zero-Cost Abstraction*) tuyệt đối**: Trên máy 64-bit, một biến `Box<T>` trên Stack chỉ chiếm đúng **8 byte** (bằng một `usize` chứa địa chỉ đầu khối bộ nhớ trên Heap), bất kể `T` nặng 4 byte hay 40 megabyte. Nhờ **tối ưu hóa khe trống (*niche optimization*)** mà `rustc` áp dụng cho mọi `enum` có một biến thể rỗng và một biến thể chứa con trỏ khác rỗng (`NonNull<T>`), `Option<Box<Node<T>>>` **không tốn thêm một byte thẻ (*discriminant*) nào** — kích thước của nó vẫn đúng bằng 8 byte, tương đồng 100% ở mức mã máy với một con trỏ `Node*` có thể mang giá trị `NULL` trong ngôn ngữ C, nhưng được trình biên dịch bảo chứng không bao giờ giải tham chiếu nhầm `NULL`!
2. **Sở hữu độc quyền (*Unique Ownership*) và `Send` + `Sync`**: Khác với `Rc<T>`, mỗi `Box<T>` đại diện cho một chủ sở hữu duy nhất đối với vùng Heap nó quản lý. Do không có đồng sở hữu bí mật, việc di chuyển (`move`) một `Box<T>` từ hàm này sang hàm khác hay sang luồng CPU khác (`Send` khi `T: Send`) chỉ đơn giản là **chép 8 byte địa chỉ con trỏ** mà hoàn toàn không sao chép dữ liệu trên Heap.
3. **Ba cơ chế nền tảng `Deref`, `DerefMut` và `Drop`**: `Box<T>` triển khai cả hai trait `Deref` và `DerefMut` ([Chương 12](./chuong_12.md)), cho phép bạn gọi trực tiếp phương thức của `T` lên `Box<T>` thông qua cơ chế **ép kiểu giải tham chiếu tự động (*Deref Coercion*)** và dùng toán tử `*` để giải tham chiếu tường minh. Khi `Box<T>` ra khỏi phạm vi sống, trait `Drop` của nó chạy theo đúng hai bước: trước tiên gọi hàm hủy `Drop` của giá trị `T` bên trong (nếu có), sau đó trả lại vùng nhớ Heap về trình cấp phát hệ thống (*allocator*).

---

### 2. Thao tác Danh sách Liên kết Đơn với `Box<T>`, Vết Quyền Aquascope `[R W O]` & `Option::take()`

Khi đã đặt `Option<Box<Node<T>>>` vào bên trong cấu trúc `LinkedList<T>`, rào cản tiếp theo khiến phần lớn lập trình viên mới chạm trán ngay lỗi biên dịch **`E0507`** và **`E0509`** là thao tác cắt ghép con trỏ qua `&mut self`.

Giả sử bạn viết hàm `pop_front(&mut self) -> Option<T>` và thử viết tự nhiên theo phản xạ từ các ngôn ngữ khác: `let old_head = self.head;`. Tại sao trình biên dịch từ chối thẳng thừng? Hãy theo dõi **vết quyền Aquascope `[R W O]`** (*Read — Write — Own*) qua từng câu lệnh của phương thức `push_front`, `pop_front`, và đặc biệt là bộ lặp khả biến `IterMut::next`:

```text
VẾT QUYỀN AQUASCOPE [R W O]: VÌ SAO `*head` BỊ CHẶN CÒN `Option::take()` HỢP LỆ?

[1] CỐ DI CHUYỂN TRỰC TIẾP QUA `&mut self` (LỖI E0507):
    fn bad_pop(&mut self) -> Option<T> {
        let old = self.head;  // ❌ LỖI!
    }
    Giải thích quyền:
      `self` có kiểu `&mut LinkedList<T>` -> hàm chỉ MƯỢN GHI [ R W - ], KHÔNG CÓ QUYỀN SỞ HỮU [ O ]!
      Nếu cho phép lấy `self.head` ra mà không đặt thứ gì hợp lệ thế chỗ ngay lập tức,
      ô nhớ `self.head` sẽ rơi vào trạng thái RÁC CHƯA KHỞI TẠO!
      Khi hàm kết thúc (hoặc panic giữa chừng), người gọi Drop `LinkedList` sẽ đọc nhầm rác -> Double Free!

[2] HOÁN ĐỔI NGUYÊN TỬ BẰNG `Option::take()` TRONG `pop_front(&mut self)`:
    Trạng thái ban đầu: `self.head` = Some(Box(Node_A { 30, next: Some(Box(Node_B)) }))
    Bước 1: `self.head.take()` (bên trong `std::mem::replace(&mut self.head, None)`):
            · Chép `Some(Box(Node_A))` ra biến cục bộ `old_head` mang quyền [ R W O ].
            · Ghi đè ngay `None` (0x0) vào `self.head` trong CÙNG MỘT THAO TÁC -> `self.head` LUÔN HỢP LỆ!
    Bước 2: `self.head = old_head.next;`
            · Di chuyển `Some(Box(Node_B))` từ `old_head.next` về `self.head`.
            · `old_head` mất quyền trên trường `next`, nhưng `old_head.value` vẫn còn [ R W O ].
            · (Lưu ý: `Box<Node<T>>` KHÔNG tự định nghĩa Drop phức tạp trên trường `next` nên Rust cho
              phép Partial Move `old_head.next` và `old_head.value`! Riêng bản thân `LinkedList` tự viết
              `impl Drop` nên mọi thao tác di chuyển từng trường từ `self` đều bị E0509 ngăn cấm!)
    Bước 3: Trả `old_head.value` ra ngoài; vỏ hộp `Box` rỗng còn lại của `Node_A` được giải phóng Heap.

[3] TÁCH MƯỢN KHẢ BIẾN TRONG `IterMut::next` BẰNG `self.next.take()`:
    `struct IterMut<'a, T> { next: Option<&'a mut Node<T>> }`
    Vì `&'a mut Node<T>` KHÔNG phải `Copy` (khác `&'a Node<T>` trong `Iter` vốn là `Copy`!),
    gọi `self.next.map(...)` sẽ cố mượn `&mut self.next` kèm trả về tham chiếu sống `'a`.
    Giải pháp chuẩn Rust 2024:
      `self.next.take().map(|node| { self.next = node.next.as_deref_mut(); &mut node.value })`
    · `self.next.take()` lấy quyền sở hữu tạm thời đối với `&'a mut Node<T>` (để lại `None`).
    · Trình kiểm tra mượn thấy rõ hai trường `node.value` và `node.next` HOÀN TOÀN TÁCH BIỆT (*disjoint*):
      - `node.next.as_deref_mut()` ghi vào `self.next` (tiếp tục chuỗi phía sau).
      - `&mut node.value` trả ra cho người gọi giữ trọn vẹn vòng đời `'a`.
    -> Hai tham chiếu khả biến trỏ vào hai phần tử KHÁC NHAU trong danh sách, 0% unsafe!
```

Điểm tinh tế ở bước 2 đáng được nhấn mạnh thêm một lần nữa để nối kết trực tiếp với [Chương 09](./chuong_09.md): tại sao `old_head.next` và `old_head.value` có thể bị tách rời khỏi `Box<Node<T>>` (*partial move*), trong khi bạn **không thể** làm điều tương tự với `list.head` của `LinkedList<T>`? Câu trả lời nằm ở định nghĩa `impl<T> Drop for LinkedList<T>`: một cấu trúc có `Drop` tùy chỉnh **bắt buộc phải toàn vẹn mọi trường** khi hàm `drop(&mut self)` được gọi (vi phạm sẽ dính ngay lỗi **`E0509: cannot move out of type '...', which implements the Drop trait`**). Riêng `Box<T>` được trình biên dịch đánh dấu đặc biệt trong ngôn ngữ (`#[lang = "owned_box"]`) để cho phép giải cấu trúc (*move out*) từng phần giá trị bên trong bằng phép giải tham chiếu `*old_head`, và phần vỏ bộ nhớ Heap còn lại của `Box` được giải phóng mà không gọi lại hàm hủy lên những trường đã bị lấy đi.

Cũng nhờ `Option::take()`, thuật toán **đảo ngược danh sách tại chỗ (*in-place reversal*)** `LinkedList::reverse(&mut self)` trong `code/ch27/src/main.rs` đạt độ phức tạp thời gian $O(N)$ và không gian $O(1)$ mà không cần cấp phát thêm bất kỳ nút Heap mới nào: vòng lặp `while let Some(mut node) = current` chỉ luân phiên nhấc con trỏ `node.next.take()` ra biến tạm `next`, gắn `node.next = prev`, rồi tịnh tiến `prev = Some(node)` và `current = next`. Không một con trỏ nào bị nhân đôi; tại mọi thời điểm trong suốt vòng lặp, mọi nút đều chỉ có đúng **một chủ sở hữu duy nhất**.

---

### 3. Thảm họa Tràn Ngăn xếp của `Drop` Đệ quy & Giải pháp Vòng lặp Tuần tự

Nhiều lập trình viên cho rằng một khi `LinkedList<T>` đã biên dịch sạch sẽ với `Option<Box<Node<T>>>`, mọi vấn đề an toàn đã được giải quyết. Thực tế, có một quả bom nổ chậm ẩn ngay trong đoạn mã hủy mặc định mà trình biên dịch `rustc` tự sinh ra nếu bạn không tự viết `impl Drop`.

Khi không viết `impl Drop`, trình biên dịch sinh mã hủy đệ quy theo cấu trúc trường: để hủy `LinkedList`, nó gọi `drop` lên `self.head`; để hủy `Option<Box<Node<T>>>`, nó gọi `drop` lên `Box<Node<T>>`; để hủy `Box<Node<T>>`, đầu tiên nó phải gọi `drop` lên `Node<T>` (tức trường `value` và trường `next`) **trước** khi giải phóng khối Heap của `Node` đó, và chỉ sau khi lời gọi đệ quy cho `node.next` quay trở về thì khung ngăn xếp hiện tại mới được thu hồi!

```text
TRÀN NGĂN XẾP KHI `Drop` MẶC ĐỊNH VS GIẢI PHÓNG TUẦN TỰ O(1) STACK

[A] `Drop` ĐỆ QUY MẶC ĐỊNH (N = 1.000.000 NÚT -> SẬP CHƯƠNG TRÌNH!):
    Stack (Giới hạn hệ điều hành thường chỉ 2 MiB - 8 MiB):
    ┌─────────────────────────────────────────┐
    │ Frame #1: drop_in_place(Node #1)        │ ~48 bytes
    │   └─► Frame #2: drop_in_place(Node #2)  │ ~48 bytes
    │         └─► Frame #3: ...               │
    │               ...                       │
    │               └─► Frame #180.000        │ ──► VƯỢT 8 MiB -> STACK OVERFLOW (SIGSEGV)!
    └─────────────────────────────────────────┘
    (Chú ý: KHÔNG có tối ưu hóa gọi đuôi TCO ở đây vì hàm hủy phải gọi `free(Box)` SAU khi
     hàm hủy của `node.next` hoàn tất!)

[B] `impl Drop` TUẦN TỰ TRONG `code/ch27/src/main.rs` (0(1) STACK CHO MỌI N!):
    fn clear(&mut self) {
        let mut current = self.head.take();
        while let Some(mut node) = current {
            current = node.next.take();
            // Lúc này `node.next` đã là `None`!
            // Hết vòng lặp: `node` bị hủy ngay TẠI ĐÂY -> chỉ tốn 1 Frame duy nhất (~48 bytes)!
        }
    }
```

Quan sát thật kỹ dòng `current = node.next.take();` trong vòng lặp `while let`: bí quyết triệt tiêu đệ quy nằm ở việc **cắt đứt liên kết `next` thành `None` trước khi `node` kết thúc vòng đời ở cuối thân vòng lặp**. Khi `node` bị hủy ở dấu ngoặc nhọn đóng `}`, trình biên dịch kiểm tra `node.next`, thấy giá trị `None` nên lập tức dừng lại mà không thực hiện bất kỳ lời gọi đệ quy nào sâu hơn, giải phóng ngay ô Heap của `node`, rồi vòng lặp quay lại xử lý nút tiếp theo đang nằm trong `current`. Nhờ đó, bộ nhớ ngăn xếp tiêu thụ luôn cố định ở mức $O(1)$ — dù danh sách chứa 10 phần tử hay 10.000.000 phần tử (được kiểm chứng trực tiếp qua bài test 1.000.000 nút trong `code/ch27/src/main.rs`).

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Hãy trả lời ba câu hỏi chẩn đoán nhanh dưới đây trước khi đọc tiếp phần đồng sở hữu:

1. Trên máy tính 64-bit, kích thước bộ nhớ (`std::mem::size_of`) của `Option<Box<[u8; 4096]>>` trên Stack là bao nhiêu byte, và tại sao không cần thêm byte thẻ phân biệt `Some`/`None`?
2. Nếu xóa khối `impl<T> Drop for LinkedList<T>` trong `code/ch27/src/main.rs`, liệu một hàm `pop_front` có còn bị lỗi `E0509` nếu bạn viết lại bằng cách lấy riêng một trường từ `self` hay không — và điều gì xảy ra với bài kiểm thử `1_000_000` nút?
3. Trong `IterMut::next`, tại sao viết `self.next.map(|node| { self.next = node.next.as_deref_mut(); &mut node.value })` (bỏ `.take()`) lại thất bại về mặt biên dịch?

- **Phân tích**:
  1. Kích thước trên Stack đúng bằng **8 byte** (kích thước của một `usize` chứa địa chỉ trỏ tới mảng `[u8; 4096]` nằm trên Heap). Nhờ `Box` giữ bên trong con trỏ `NonNull` không bao giờ nhận giá trị toàn bit `0`, trình biên dịch áp dụng **tối ưu hóa khe trống (*niche optimization*)** để gán biến thể `None` vào đúng mẫu bit `0x0`, hoàn toàn triệt tiêu thẻ `tag` của `enum Option`.
  2. Nếu bỏ `impl Drop`, `LinkedList` sẽ dùng cơ chế hủy mặc định nên không còn bị lỗi `E0509` (tuy nhiên vẫn bị **`E0507`** khi cố di chuyển từ `&mut self` nếu không dùng `.take()`!). Quan trọng hơn, ngay khi danh sách 1.000.000 nút ra khỏi phạm vi sống, hàm hủy đệ quy mặc định sẽ mở hàng trăm nghìn khung ngăn xếp lồng nhau và **đánh sập tiến trình bằng Stack Overflow**.
  3. Khác với tham chiếu đọc `&'a Node<T>` vốn cài đặt `Copy`, tham chiếu khả biến `&'a mut Node<T>` là duy nhất và **không phải `Copy`**. Khi gọi `.map(...)` trên `self.next` mà không `.take()`, phép mượn bị giữ lại trong `self.next` xung đột trực tiếp với lệnh gán lại `self.next = ...` bên trong closure. Thao tác `self.next.take()` nhấc hẳn `&'a mut Node<T>` ra làm giá trị sở hữu cục bộ, để lại `None`, rồi cho phép chia rời `node.value` và `node.next` thành hai tham chiếu khả biến không giao nhau.
</details>

---

### 4. Đồng sở hữu `Rc<T>`, Chia sẻ Cấu trúc (`PersistentList`), `Weak<T>` & Bài học *Leakpocalypse*

`Box<T>` giải quyết hoàn hảo bài toán cấu trúc cây phân cấp hoặc danh sách liên kết đơn khi mọi nút chỉ có duy nhất một chủ. Nhưng trong lập trình hệ thống và lập trình hàm ([Chương 13](./chuong_13.md)), có ít nhất ba tình huống thực tế mà mô hình một chủ duy nhất bị bẻ gãy:
- **Chia sẻ cấu trúc bất biến (*Structural Sharing*)**: Hàng chục phiên bản của một hàng đợi giao dịch hoặc lịch sử *Undo/Redo* cần dùng chung một phần đuôi giống hệt nhau trên Heap mà không sao chép tốn kém.
- **Đồ thị & Danh sách có nhiều đường dẫn tới cùng một nút**: Trong danh sách liên kết đôi có con trỏ `head` và `tail`, khi danh sách chỉ còn 1 nút duy nhất, cả `head` lẫn `tail` đều phải cùng trỏ vào nút đó; khi danh sách có 2 nút trở lên, nút B vừa được `A.next` trỏ tới vừa được `C.prev` trỏ ngược lại.
- **Cấu trúc quan sát (*Observer* / Cây có liên kết cha)**: Các nút con cần tham chiếu ngược lên nút cha hoặc các thành phần giao diện UI cùng đọc một trạng thái cấu hình dùng chung trên cùng một luồng.

Lúc này chúng ta bước sang **`Rc<T>` (*Reference Counted*)** — con trỏ thông minh thực hiện **đồng sở hữu lúc chạy (*runtime shared ownership*)** trong phạm vi **đơn luồng**.

```text
BỐ CỤC HEAP CỦA `Rc<T>`, CHIA SẺ CẤU TRÚC & BÀI TOÁN CHU TRÌNH `Weak<T>`

[A] KHỐI ĐIỀU KHIỂN HEAP (`RcBox<T>`) TRONG RAM:
    Con trỏ trên Stack (`8 B`)         Vùng cấp phát Heap duy nhất cho mỗi `Rc::new`:
    ┌──────────────────────┐           ┌────────────┬────────────┬─────────────────┐
    │ ptr ─────────────────┼─────────► │ strong: 3  │ weak: 1    │ value: T        │
    └──────────────────────┘           └────────────┴────────────┴─────────────────┘
    · `Rc::clone(&a)`: CHỈ sao chép 8B con trỏ và tăng `strong += 1` trong O(1)!
      (KHÔNG cần `T: Clone`, KHÔNG sao chép dữ liệu T!)
    · Khi `strong` giảm về `0`: giá trị `T` bị gọi `Drop` NGAY LẬP TỨC!
    · Khối vỏ `RcBox` chỉ giải phóng khỏi Heap hoàn toàn khi CẢ `strong == 0` VÀ `weak == 0`.
    · Thuộc tính đa luồng: `Rc<T>` là `!Send` và `!Sync` (bộ đếm không dùng atomic ->
      lỗi E0277 nếu đưa sang luồng khác; đa luồng phải dùng `std::sync::Arc<T>`!).

[B] CHIA SẺ CẤU TRÚC TRONG `PersistentList<T>` (`code/ch27/src/main.rs`):
    v2 = v1.prepend("bật TLS")         ──► ["bật TLS"] ──┐
                                                         ▼
    v1 = v0.prepend("khởi tạo").prepend("tải cấu hình") ──► ["tải cấu hình"] ──► ["khởi tạo"] ──► None
                                                         ▲
    v3 = v1.prepend("chế độ kiểm thử") ──► ["kiểm thử"] ─┘
    · `strong_count` tại nút `"tải cấu hình"` = 3 (v1, v2.next, v3.next)!
    · Khi thả `v2`: nút `"bật TLS"` có `strong = 1` -> bị hủy; `"tải cấu hình"` giảm xuống 2 -> CÒN SỐNG!

[C] CHU TRÌNH SỞ HỮU (`Rc` <-> `Rc`) GÂY RÒ RỈ VS PHÁ VỠ CHU TRÌNH BẰNG `Weak<T>`:
    ❌ CHU TRÌNH MẠNH (Leakpocalypse!):
       Biến `a`, `b` trên Stack bị `drop()` hết, nhưng:
       [Node A: strong=1] ──peer(Rc)──► [Node B: strong=1]
              ▲                                 │
              └──────────peer(Rc)───────────────┘
       -> `strong` không bao giờ về 0 -> VĨNH VIỄN KHÔNG CHẠY `Drop`, rò rỉ tới khi tắt tiến trình!

    ✅ PHÁ CHU TRÌNH BẰNG `Weak<T>` (`Rc::downgrade` / `Weak::upgrade`):
       [Node A: strong=1, weak=1] ──next(Rc)──► [Node B: strong=1, weak=0]
              ▲                                        │
              └──────────────prev(Weak)────────────────┘
       -> Khi `head` thả Node A: `A.strong` 1 -> 0 -> hủy A -> thả `A.next` -> `B.strong` 1 -> 0 -> hủy B!
```

Ba chi tiết sâu sắc về `Rc<T>` và `Weak<T>` phân biệt kỹ sư hệ thống thực thụ với người mới học:

1. **Tính chất `Clone` độc lập và tính chất `!Send` + `!Sync`**: Vì `Rc::clone(&rc)` chỉ đơn thuần nhân bản con trỏ 8 byte và cộng `1` vào bộ đếm `strong`, `PersistentList<T>` trong `code/ch27/src/main.rs` có thể tự cài đặt `impl<T> Clone for PersistentList<T>` **mà không cần ràng buộc `T: Clone`**! Tuy nhiên, bộ đếm bên trong `RcBox` dùng `Cell<usize>` thay vì lệnh nguyên tử (*atomic instructions* của CPU) để tránh chi phí đồng bộ hóa bộ nhớ đệm. Nếu cho phép gửi `Rc` qua một luồng khác, hai luồng có thể thực hiện thao tác đọc-cộng-ghi đồng thời lên cùng ô nhớ `strong`, gây **tranh chấp dữ liệu (*data race*)**, rò rỉ hoặc giải phóng sớm gây *Use-After-Free*! Do đó, Rust đánh dấu `Rc<T>` là `!Send` và `!Sync` ngay từ thư viện chuẩn (`E0277`), buộc lập trình viên chọn `std::sync::Arc<T>` khi cần chia sẻ đa luồng ([Chương 40](./chuong_40.md), [Chương 50](./chuong_50.md)).
2. **Hủy tuần tự danh sách `Rc` bằng `Rc::try_unwrap`**: Đừng bao giờ nghĩ chỉ có `Box` mới bị tràn ngăn xếp khi hủy! Nếu bạn tạo một `PersistentList<u32>` dài 100.000 nút không chia sẻ nhánh, hàm hủy mặc định của `Rc<SharedNode<T>>` vẫn gọi đệ quy xuống từng `node.next` y hệt `Box` và vẫn đánh sập chương trình vì tràn ngăn xếp! Giải pháp chuẩn trong `code/ch27/src/main.rs` là kết hợp vòng lặp `while let Some(rc_node) = current` với **`Rc::try_unwrap(rc_node)`**:
   - Nếu `strong_count == 1` (chính biến hiện tại là chủ sở hữu cuối cùng của nút đó), `Rc::try_unwrap` thành công (`Ok(node)`), trả quyền sở hữu cấu trúc `SharedNode` ra ngoài, lấy `current = node.next.take()`, và giải phóng ô vỏ `RcBox` ngay trong khung lặp hiện tại.
   - Nếu `strong_count > 1` (vẫn còn phiên bản `v1` hoặc `v3` khác đang dùng chung phần đuôi đó!), `Rc::try_unwrap` trả về `Err(rc_node)` — ta **lập tức `break`** khỏi vòng lặp mà không đụng tới phần đuôi đang được chia sẻ! Vừa an toàn tuyệt đối, vừa giữ bộ nhớ ngăn xếp ở mức $O(1)$.
3. **Sự kiện *Leakpocalypse* (2015) và ranh giới An toàn Bộ nhớ**: Trước tháng 5/2015, hàm `std::thread::scoped` cũ cho phép luồng con mượn biến cục bộ trên ngăn xếp của luồng cha dựa trên giả định rằng đối tượng canh gác `JoinGuard` chắc chắn sẽ chạy `Drop` để chờ luồng con dừng trước khi khung ngăn xếp cha bị thu hồi. Cộng đồng sau đó phát hiện một lỗi logic chết người: người dùng hoàn toàn có thể nhốt `JoinGuard` vào một chu trình `Rc<RefCell<...>>` (hoặc gọi `std::mem::forget`) để **bỏ qua không bao giờ chạy `Drop`** trong Safe Rust thuần túy, khiến luồng cha thoát hàm trong khi luồng con vẫn đang truy cập vào khung ngăn xếp đã bị hủy (*Use-After-Free*)! Bài học lịch sử ấy dẫn tới việc khai tử `thread::scoped` cũ và định hình chân lý nền tảng của Rust: **`Safe Rust` ngăn chặn 100% con trỏ lơ lửng và tranh chấp dữ liệu, nhưng KHÔNG đảm bảo `Drop` luôn chạy hoặc không bao giờ rò rỉ bộ nhớ.** Khi thiết kế cấu trúc hai chiều hoặc đồ thị có vòng, trách nhiệm phá vỡ chu trình sở hữu mạnh bằng `Weak<T>` (`Rc::downgrade` và `Weak::upgrade`) thuộc về người thiết kế kiến trúc.

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Hãy phân tích hai tình huống thực chiến liên quan đến vòng đời của `Rc` và `Weak`:

1. Giả sử `v1` là một `PersistentList<DropSpy>` dài 2 nút, và `v2 = v1.prepend(spy3)` tạo thêm 1 nút phía trước dùng chung `v1`. Sau đó ta gọi `drop(v2)`. Số nút `DropSpy` bị hủy ngay lập tức là mấy, và tại nút đầu tiên của `v1` thì vòng lặp `Drop` của `v2` dừng lại như thế nào?
2. Trong mô hình `RcBox<T>` gồm `[strong | weak | value: T]`, giả sử bạn giữ một `Weak<Vec<u8>>` trỏ tới một vector nặng 100 MB, còn toàn bộ `Rc<Vec<u8>>` mạnh đã bị `drop` hết (`strong == 0`, `weak == 1`). Vùng đệm 100 MB bên trong `Vec` đã được giải phóng chưa, và bản thân khối `RcBox` đã bị trả về OS chưa?

- **Phân tích**:
  1. Chỉ có **1 nút** (`spy3`) bị hủy ngay lập tức. Khi `v2` bị hủy, ở lượt lặp đầu tiên `Rc::try_unwrap` trên nút `spy3` thành công vì `strong_count == 1`; vòng lặp lấy `node.next` (trỏ vào đầu của `v1`), hủy `spy3`, rồi sang lượt lặp thứ hai trên nút đầu của `v1`. Lúc này nút đầu của `v1` đang có `strong_count == 2` (một từ `v1` vẫn sống, một từ `current`), nên `Rc::try_unwrap` trả về `Err` và vòng lặp `break` ngay — giữ nguyên 2 nút của `v1` hoàn toàn nguyên vẹn.
  2. **Vùng đệm 100 MB của `Vec` ĐÃ được giải phóng ngay lập tức**, nhưng **vỏ khối `RcBox` trên Heap (chứa `strong=0`, `weak=1` và phần khung 24 byte chưa khởi tạo của `Vec`) VẪN CÒN NẰM TRÊN HEAP** cho đến khi biến `Weak` cuối cùng bị `drop`! Lý do: `Weak` cần phải đọc trường `strong` bên trong `RcBox` khi bạn gọi `weak.upgrade()` để biết rằng `strong == 0` mà trả về `None` an toàn thay vì đọc nhầm vùng nhớ đã thu hồi! Khi `strong` về `0`, `Rc` gọi `ptr::drop_in_place` lên `T` (giải phóng mảng 100 MB của `Vec`), nhưng chỉ gọi `dealloc` lên khối `RcBox` khi cả `strong` và `weak` cùng về `0`.
</details>

---

### 5. Khả biến Nội tại (`Cell<T>` vs `RefCell<T>`), `Ref::map`, `Cow<'a, T>` & Danh sách Liên kết Đôi An toàn

Một nghịch lý quen thuộc ngay khi dùng `Rc<T>` là: **`Rc<T>` chỉ cấp phát tham chiếu bất biến `&T`**! Vì có nhiều người cùng giữ chìa khóa trỏ tới một khối bộ nhớ, nếu `Rc<T>` cho phép hai người cùng lấy `&mut T`, phép gán đồng thời sẽ làm gãy mọi bất biến của Rust (ví dụ: người A đang duyệt phần tử trong `Vec`, người B gọi `push` làm tái cấp phát vùng nhớ mới, khiến con trỏ của người A trở thành lơ lửng ngay trên một luồng duy nhất — *iterator invalidation*).

Để vừa có thể chia sẻ một đối tượng qua nhiều `Rc`, vừa sửa đổi được nội dung bên trong nó một cách an toàn trên đơn luồng, Rust cung cấp mẫu thiết kế **Khả biến Nội tại (*Interior Mutability*)**: bọc dữ liệu bên trong `UnsafeCell<T>` (nguyên thủy duy nhất trong Rust được phép phá vỡ quy tắc bất biến từ `&self`) và đặt một lớp gác cổng an toàn tuyệt đối ở bên ngoài. Thư viện chuẩn cung cấp hai lớp gác cổng đơn luồng cho hai bài toán khác nhau:

| Tiêu chí kỹ thuật | `Cell<T>` | `RefCell<T>` |
|---|---|---|
| **Kiểu dữ liệu phù hợp** | Chủ yếu cho kiểu `Copy` nhỏ gọn (số nguyên `usize`, `bool`, enum trạng thái) hoặc thay thế toàn bộ giá trị (`replace`/`take`). | Mọi kiểu phức tạp (`Vec`, `String`, `DNode<T>`) cần mượn tham chiếu `&T` hoặc `&mut T` vào bên trong để sửa một phần. |
| **Có trả ra tham chiếu `&T` / `&mut T`?** | **Không bao giờ!** Chỉ chép giá trị ra ngoài (`.get()`) hoặc ghi đè giá trị mới vào trong (`.set()`). | **Có!** Trả ra con trỏ bảo vệ `Ref<'_, T>` (hiện thực `Deref`) và `RefMut<'_, T>` (hiện thực `DerefMut`). |
| **Cơ chế kiểm tra an toàn** | **Kiểm tra tĩnh hoàn toàn — 0 byte chi phí lúc chạy!** Vì không bao giờ giữ tham chiếu trỏ vào ruột, giá trị không bao giờ bị làm hỏng giữa chừng trên đơn luồng. | **Kiểm tra động lúc chạy (*runtime borrow flag*):** lưu thêm trường `borrow: Cell<isize>` (8 byte trên 64-bit). Sai quy tắc -> trả `Err` (`try_borrow*`) hoặc `panic!` (`borrow*`). |
| **Ứng dụng trong `ch27`** | `DropCounter` dùng `Rc<Cell<usize>>` để tăng/giảm bộ đếm sống không tốn cờ mượn, không bao giờ panic. | `DoublyLinkedList<T>` dùng `Rc<RefCell<DNode<T>>>` để sửa liên kết `prev`/`next` và giá trị đầu/cuối nút. |

Hãy soi thật kỹ vào máy trạng thái mượn động của `RefCell<T>` và cách `DoublyLinkedList<T>` trong `code/ch27/src/main.rs` kết hợp `RefCell` với `Weak` để vận hành an toàn tuyệt đối:

```text
MÁY TRẠNG THÁI `RefCell<T>` & ĐỒ THỊ `DoublyLinkedList<T>` (`Rc<RefCell<...>>` + `Weak`)

[A] MÁY TRẠNG THÁI BIẾN ĐẾM MƯỢN `borrow: Cell<isize>` BÊN TRONG `RefCell<T>`:
    ┌──────────────────────┐    borrow()     ┌───────────────────────────┐
    │ Unused (borrow = 0)  │ ──────────────► │ SharedRead (borrow = +k)  │ (k >= 1 độc giả)
    │                      │ ◄────────────── │ · Cho phép `borrow()` thêm│
    └──────────┬───────────┘   drop(Ref)     │ · Cấm `borrow_mut()`!     │
               │                             └───────────────────────────┘
               │ borrow_mut() / drop(RefMut)
               ▼
    ┌──────────────────────────────────────────────────────────────────────────────────┐
    │ ExclusiveWrite (borrow = -1)         (Đúng 1 tác giả độc quyền)                  │
    │ · Cấm MỌI `borrow()` lẫn `borrow_mut()` khác cùng lúc -> trả `Err` / `panic!`    │
    └──────────────────────────────────────────────────────────────────────────────────┘

[B] DANH SÁCH LIÊN KẾT ĐÔI `DoublyLinkedList<T>` (MỌI LIÊN KẾT ĐỀU HỢP PHÁP TRONG SAFE RUST):

    Stack (`DoublyLinkedList`):
    ┌──────────────┐              ┌────────────┐
    │ head: Some ──┼──┐           │ tail: Some ┼───┐
    └──────────────┘  │           └────────────┘   │
                      ▼                            ▼
    Heap:   ┌──────────────────┐        ┌──────────────────┐
            │ DNode A          │        │ DNode B          │
            │ strong=1, weak=1 │        │ strong=2, weak=0 │  (1 từ A.next + 1 từ tail)
            │ next: Some(Rc B) ┼──────► │ next: None       │
            │ prev: None       │ ◄─Weak─│ prev: Some(Wk A) │
            └──────────────────┘        └──────────────────┘

    ĐIỂM MẤU CHỐT KHI `pop_front` / `pop_back` ĐỂ `Rc::try_unwrap` THÀNH CÔNG:
      1. `let next = old_head.borrow_mut().next.take();`
         ──► Dấu `;` thả khóa `RefMut` ngay lập tức trước bước tiếp theo!
      2. Cập nhật `new_head.borrow_mut().prev.take()` hoặc `self.tail.take()`
         ──► Rút toàn bộ `Rc` phụ xuống -> `Rc::strong_count(&old_head)` chắc chắn bằng `1`!
      3. `Rc::try_unwrap(old_head).ok().expect(...).into_inner().value`
         ──► Lấy nguyên vẹn giá trị `T` ra ngoài với 0 lần sao chép dữ liệu (`T` không cần `Clone`)!
```

Hai kỹ thuật lập trình đỉnh cao khác trong phần này giúp mã nguồn Rust 2024 của bạn đạt chuẩn thư viện công nghiệp:

1. **Chiếu khóa mượn bằng `Ref::map` và `RefMut::map`**: Khi người dùng gọi `dll.peek_front()`, bạn tuyệt đối **không muốn** trả ra `Ref<'_, DNode<T>>` vì như vậy sẽ làm lộ cấu trúc nội bộ `DNode` (và biến `next`/`prev`) ra bên ngoài. Thay vào đó, hàm `Ref::map(node.borrow(), |n| &n.value)` tạo ra một đối tượng bảo vệ `Ref<'_, T>` mới giữ nguyên bộ đếm mượn của `RefCell` nhưng chỉ mở cửa sổ nhìn vào duy nhất trường `value: T`! Hơn nữa, vì chữ ký `pub fn peek_front(&self) -> Option<Ref<'_, T>>` gắn vòng đời `'_` của `Ref` vào `&self` của `DoublyLinkedList`, bản thân trình biên dịch vẫn chặn tĩnh ngay tại lúc biên dịch nếu người dùng giữ `peek_front()` rồi gọi `pop_front(&mut self)`! Sự cố *panic* lúc chạy của `RefCell` chỉ xảy ra nếu nhiều chủ sở hữu `Rc<RefCell<...>>` khác nhau cùng mở khóa đồng thời trái luật.
2. **Cầu nối bất biến và hiệu năng `Cow<'a, B>` (*Clone-on-Write*)**: Khi xây dựng bộ xử lý chuỗi nhật ký hoặc hàm chuẩn hóa dữ liệu từ danh sách, một tỷ lệ lớn đầu vào (ví dụ 95–99% các dòng nhật ký sạch không chứa ký tự `\t`) hoàn toàn không cần chỉnh sửa. Nếu hàm luôn trả về `String`, hệ thống buộc phải cấp phát vùng nhớ Heap và sao chép từng dòng vô ích. Ngược lại, `enum Cow<'a, B>` (với hai biến thể `Borrowed(&'a B)` và `Owned(B::Owned)`) cho phép hàm `normalize_log_entry(input: &str) -> Cow<'_, str>` trả về **`Cow::Borrowed(input)` với `0` byte cấp phát Heap** trong nhánh sạch, và chỉ gọi `.replace(...)` tạo `Cow::Owned(...)` trong nhánh thực sự có tab. Người gọi có thể sử dụng kết quả y hệt `&str` qua `Deref`, hoặc gọi `.into_owned()` chỉ khi cần sở hữu hẳn.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Quan sát đoạn mã thao tác trực tiếp trên `Rc<RefCell<DNode<i32>>>` và hai lựa chọn kiểu bọc dưới đây rồi dự đoán kết quả:

```rust,ignore
use std::cell::RefCell;
use std::rc::Rc;

fn tricky_refcell() {
    let shared = Rc::new(RefCell::new(vec![10, 20]));
    let alias = Rc::clone(&shared);

    let first_ref = shared.borrow();
    if first_ref.len() == 2 {
        alias.borrow_mut().push(30); // Dòng X
    }
    println!("{:?}", first_ref);
}
```

1. Trình biên dịch `rustc` có chấp nhận biên dịch đoạn mã trên hay không? Khi chạy thật tới **Dòng X**, chuyện gì xảy ra và cách sửa an toàn nhất mà vẫn giữ nguyên `Rc<RefCell<...>>` là gì?
2. Trong cấu trúc `DropCounter` theo dõi một bộ đếm số nguyên `usize` tăng giảm liên tục giữa nhiều thực thể trên cùng một luồng, tại sao `Rc<Cell<usize>>` là lựa chọn tối ưu hơn `Rc<RefCell<usize>>`?

- **Phân tích**:
  1. Đoạn mã **biên dịch trơn tru 100%** vì dưới góc nhìn của trình kiểm tra mượn tĩnh, cả `.borrow()` lẫn `.borrow_mut()` đều chỉ nhận tham chiếu đọc `&RefCell`! Nhưng khi chạy tới **Dòng X**, `first_ref` vẫn đang giữ khóa đọc (`borrow == +1`) vì nó còn được in ra ở dòng cuối `println!`. Lệnh `alias.borrow_mut()` thấy trạng thái đang khác `0` nên lập tức **`panic!` với lỗi `BorrowMutError` (`already borrowed`)**. Cách sửa: đóng phạm vi sống của `first_ref` trước khi gọi `borrow_mut()` (tính độ dài `let len = shared.borrow().len();` rồi mới mở khóa ghi, hoặc dùng `alias.try_borrow_mut()` để xử lý lỗi nhẹ nhàng thay vì làm sập luồng).
  2. Vì `usize` là kiểu `Copy` nhỏ 8 byte và chỉ cần phép đọc `.get()` / ghi `.set()`, `Cell<usize>` **không cần lưu bộ đếm `borrow: isize`**, tiết kiệm 8 byte cho mỗi hộp, không tốn nhánh kiểm tra `if borrow != 0` mỗi lần cập nhật, và quan trọng nhất là **không bao giờ có thể gây `panic!` lúc chạy**.
</details>

---

### 6. Hiệu năng Phần cứng (`Cache Miss`), `ArenaList<T>` & Đối chiếu Liên Ngôn ngữ + Chuẩn mực Rust 2024

Bất kỳ kỹ sư hệ thống giàu kinh nghiệm nào cũng phải đặt một câu hỏi trước khi chọn cấu trúc dữ liệu: **"Trong thực tế, khi nào tôi thực sự nên dùng `LinkedList` hay `DoublyLinkedList`, và khi nào nó là cái bẫy hiệu năng?"**

Để thấy lý do vì sao `std::collections::LinkedList` hiếm khi thắng được `Vec` hoặc `VecDeque`, hãy đối chiếu trực tiếp cách CPU nạp dữ liệu từ thanh RAM ở hai kiến trúc lưu trữ đối nghịch:

```text
ĐỐI CHIẾU PHẦN CỨNG: CON TRỎ RẢI RÁC (`Box`/`Rc`) VS ĐẤU TRƯỜNG LIỀN KỀ (`ArenaList` TRÊN `Vec`)

[1] `Box<Node<u64>>` / `Rc<RefCell<DNode<u64>>>` (RẢI RÁC TRÊN HEAP - CACHE MISS!):
    Cấp phát 1: 0x55a0_0010 [ Node 1 (value + next) ] + 16B metadata trình cấp phát!
    Cấp phát 2: 0x55a0_4880 [ Node 2 (value + next) ]  <── Cách nhau 18 KB! Ngoài dòng Cache 64B!
    Cấp phát 3: 0x55a1_0200 [ Node 3 (value + next) ]  <── Lệch trang nhớ! CPU stalled chờ DRAM!
    · Tốn 1 lời gọi `malloc`/`free` cho MỖI phần tử thêm/bớt.
    · Mỗi nút đội thêm con trỏ `next` (+`prev`, +`strong/weak`, +`borrow`) -> phình RAM gấp 2–5 lần!

[2] `ArenaList<u64>` (`Vec<ArenaSlot<u64>>` TRONG `code/ch27/src/main.rs` - CACHE HIT!):
    Một khối bộ nhớ liền kề duy nhất trên Heap (`0x7f10_1000`):
    ┌───────────────┬───────────────┬───────────────┬───────────────┐
    │ Slot 0 (16B)  │ Slot 1 (16B)  │ Slot 2 (16B)  │ Slot 3 (16B)  │ ══► Nằm gọn trong 1 dòng
    │ val: 100      │ val: None     │ val: 300      │ Trống         │     L1 Cache Line (64B)!
    │ next: None    │ next: free    │ next: Some(0) │               │
    └───────────────┴───────────────┴───────────────┴───────────────┘
    · Đọc Slot 2 kéo sẵn luôn Slot 0, 1, 3 vào CPU L1 Cache!
    · Xóa phần tử chỉ đẩy chỉ số `usize` vào `free_head`; thêm lại không gọi trình cấp phát OS!
    · Không cần `Box`, `Rc`, `RefCell`, hay `unsafe` -> `ArenaList<T>` tự động là `Send` khi `T: Send`!
```

Bảng tổng hợp bốn hướng cài đặt cấu trúc liên kết trong hệ sinh thái Rust 2024:

| Kiến trúc | Cách biểu diễn liên kết | An toàn & Đồng thời | Độ phức tạp thực tế & Chi phí bộ nhớ | Khi nào nên chọn? |
|---|---|---|---|---|
| **`Vec<T>` / `VecDeque<T>`** | Chỉ số liền kề / Vòng đệm tròn | 100% Safe; `Send`/`Sync` | Nhanh nhất trên CPU hiện đại nhờ *spatial locality*; tốn $O(N)$ nếu chèn giữa | **Mặc định 95% bài toán**: stack, queue, danh sách tuyến tính ([Chương 26](./chuong_26.md), [Chương 28](./chuong_28.md)). |
| **`ArenaList<T>`** | Chỉ số `usize` vào `Vec<Slot>` + `free_head` | 100% Safe; `Send`/`Sync` | Rất thân thiện Cache; tái chế ô trống $O(1)$; tránh cấp phát rời | Đồ thị, cây ECS game engine ([Chương 68](./chuong_68.md)), AST trình biên dịch, hủy đồng loạt. |
| **`LinkedList<T>` / `PersistentList<T>`** | `Box<Node<T>>` hoặc `Rc<SharedNode<T>>` | 100% Safe; `Box` là `Send`, `Rc` đơn luồng | Cấp phát Heap từng nút; `Rc` chia sẻ cấu trúc đuôi bất biến $O(1)$ | Stack lồng bất biến, lịch sử rẽ nhánh không sao chép, bài toán sở hữu đệ quy. |
| **`DoublyLinkedList<T>`** (`Rc<RefCell>` + `Weak`) / `std::collections::LinkedList` | Con trỏ thông minh hai chiều hoặc `*mut Node` (`unsafe`) bọc API an toàn | An toàn tại ranh giới công khai; `std` hỗ trợ `Send`/`Sync` | `Rc<RefCell>` tốn +24–32B metadata + kiểm tra runtime; `std` bỏ qua chi phí `RefCell` nhờ `unsafe` nội bộ | Cần **nối/cắt hai danh sách $O(1)$ ở giữa** (`split_off`, `append`) hoặc giữ con trỏ nút ổn định bất chấp thêm bớt chỗ khác. |

#### Đối chiếu Liên ngôn ngữ: Quản lý Tham chiếu & Vùng nhớ Động

| Khía cạnh kỹ thuật | `C / C++` (`malloc`/`free`, `unique_ptr`, `shared_ptr`) | `Python / JavaScript / Go` (Garbage Collector) | `Rust 2024` (`Box`, `Rc`, `Weak`, `RefCell`, `Cow`) |
|---|---|---|---|
| **Sở hữu độc quyền** | C: quản lý thủ công; C++: `std::unique_ptr` (nhưng vẫn dễ dùng lại sau `std::move`!) | Mọi biến đều là tham chiếu dùng chung trỏ vào Heap | **`Box<T>`**: trình biên dịch **cấm truy cập sau khi di chuyển (`E0382`)** |
| **Đồng sở hữu & Chu trình** | C++ `std::shared_ptr` + `std::weak_ptr` (bộ đếm **luôn atomic** kể cả đơn luồng!) | Bộ thu gom rác tự dò vết đồ thị (*Mark & Sweep*) xử lý được vòng tròn tự động | **`Rc<T>`** (đơn luồng không atomic) + **`Weak<T>`** phá chu trình; **`Arc<T>`** cho đa luồng |
| **Chi phí thời điểm giải phóng** | Tất định nhưng dễ sinh Use-After-Free (`CWE-416`) hoặc Double Free (`CWE-415`) | **Không tất định** (*GC pause* làm giật độ trễ thời gian thực) | **Tất định 100%** (RAII `Drop` ngay khi thoát tầm vực hoặc đếm về `0`), zero GC |
| **Quy tắc đọc/ghi chung nút** | C/C++ cho phép nhiều con trỏ đọc & ghi tự do -> dễ hỏng bộ lặp (*iterator invalidation*) | Cho phép mọi tham chiếu sửa thoải mái; đa luồng dễ race condition (trừ GIL Python) | **Tách rạch ròi**: tĩnh mặc định; hoặc động lúc chạy qua **`RefCell<T>`** (đơn luồng) / **`Mutex<T>`** |
| **Tối ưu hóa giá trị rỗng** | Con trỏ thô `nullptr` dễ quên kiểm tra gây crash `SIGSEGV` | `None` / `null` / `nil` kiểm tra lúc chạy | **`Option<Box<T>>`** dùng *niche optimization* = **8 byte**, ép kiểm tra trước khi dùng |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Dùng danh sách liên kết làm cấu trúc mặc định thay cho `Vec` / `VecDeque`**:
   - ❌ **Đối mẫu**: Dùng `LinkedList` hoặc `DoublyLinkedList` cho một hàng đợi tin nhắn hoặc danh sách điểm số thông thường chỉ vì thói quen từ môn Cấu trúc Dữ liệu C++. Hệ quả là mỗi phần tử tốn thêm cấp phát `malloc` và trượt bộ nhớ đệm CPU liên tục.
   - ✅ **Chuẩn mực**: Luôn chọn `Vec<T>` hoặc `VecDeque<T>` làm mặc định; chuyển sang `ArenaList<T>` (chỉ số `usize`) nếu cần đồ thị/xóa ở giữa thân thiện cache; chỉ dùng `Box`/`Rc<RefCell>` khi cần chia sẻ cấu trúc bất biến hoặc giữ địa chỉ nút không đổi.
2. **Tin vào `Drop` mặc định trên chuỗi `Box` hoặc `Rc` sâu**:
   - ❌ **Đối mẫu**: Khai báo `struct Node { next: Option<Box<Node>> }` rồi mặc kệ trình biên dịch tự sinh `Drop`. Chương trình chạy test 100 nút rất ổn, nhưng lên sản xuất gặp chuỗi 200.000 phần tử liền nổ sập Stack Overflow.
   - ✅ **Chuẩn mực**: Luôn tự cài đặt `impl Drop` dùng vòng lặp `while let Some(mut node) = ...` kèm `node.next.take()` (với `Box`), `Rc::try_unwrap` (với `Rc`), hoặc `while self.pop_front().is_some() {}` (với `DoublyLinkedList`).
3. **Nối vòng hai chiều bằng hai con trỏ `Rc<RefCell<...>>` mạnh**:
   - ❌ **Đối mẫu**: Đặt cả `next` lẫn `prev` đều là `Option<Rc<RefCell<DNode<T>>>>`. Hai nút kề nhau giữ `strong_count >= 1` cho nhau vĩnh viễn ngay cả khi hủy cấu trúc cha, tạo ra rò rỉ bộ nhớ âm thầm (*Leakpocalypse*).
   - ✅ **Chuẩn mực**: Phân biệt rạch ròi **hướng sở hữu chính (`Rc`)** và **hướng tham chiếu ngược (`Weak`)** — sử dụng `Rc::downgrade` và `Weak::upgrade` để chu trình không bao giờ khóa `strong_count`.
4. **Giữ khóa `Ref` / `RefMut` quá lâu hoặc dùng `RefCell` cho số đếm `Copy`**:
   - ❌ **Đối mẫu**: Bọc một số đếm `usize` trong `RefCell<usize>`, hoặc giữ biến `let guard = cell.borrow();` xuyên qua nhiều lời gọi hàm khác cùng thao tác lên `Rc<RefCell<...>>` dẫn tới `panic!` lúc chạy (`BorrowMutError`).
   - ✅ **Chuẩn mực**: Dùng `Cell<T>` cho kiểu `Copy` nhỏ gọn; thu hẹp phạm vi sống của `Ref`/`RefMut` trong một khối `{ ... }` ngắn nhất có thể; ưu tiên `try_borrow()` / `try_borrow_mut()` khi muốn xử lý xung đột êm ái không sập luồng.
5. **Luôn `.to_owned()` / `String::from()` mọi đầu vào bất chấp nhánh không thay đổi**:
   - ❌ **Đối mẫu**: Viết hàm chuẩn hóa nhận `&str` và trả về `String` cho mọi lời gọi, ép cấp phát Heap mới ngay cả khi 95% chuỗi đầu vào đã sạch hoàn toàn.
   - ✅ **Chuẩn mực**: Trả về `Cow<'_, str>` (`Cow::Borrowed` khi giữ nguyên bản gốc, `Cow::Owned` chỉ khi thực sự biến đổi dữ liệu).

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Năm thí nghiệm độc lập dưới đây giúp bạn tự chạy kiểm chứng từng cơ chế cốt lõi bằng `rustc --edition 2024` trước khi đi vào phân tích kiến trúc đầy đủ của crate `code/ch27/src/main.rs`.

### Thí nghiệm 1: Kích thước `Box<T>`, Tối ưu hóa Khe trống (`Option<Box<T>>`) & Thứ tự `Drop` LIFO

Thí nghiệm này chứng minh con trỏ `Box` và `Option<Box>` đều có kích thước đúng bằng một con trỏ máy (`usize`), và kiểm chứng thứ tự giải phóng RAII ngược chiều khởi tạo (LIFO) khi biến ra khỏi phạm vi.

```rust
use std::mem::size_of;

struct BigPayload {
    tag: &'static str,
    buffer: [u8; 2048],
}

impl Drop for BigPayload {
    fn drop(&mut self) {
        println!("Giải phóng '{}' ({} byte trên Heap)", self.tag, self.buffer.len());
    }
}

fn main() {
    assert_eq!(size_of::<BigPayload>(), 2048 + size_of::<&str>());
    assert_eq!(size_of::<Box<BigPayload>>(), size_of::<usize>());
    assert_eq!(size_of::<Option<Box<BigPayload>>>(), size_of::<usize>());

    let first = Box::new(BigPayload { tag: "gói-1", buffer: [0; 2048] });
    let second = Some(Box::new(BigPayload { tag: "gói-2", buffer: [1; 2048] }));

    // Tự động Deref qua Box để đọc trường `tag` mà không cần `(*first).tag`
    assert_eq!(first.tag, "gói-1");
    assert_eq!(second.as_ref().map(|b| b.tag), Some("gói-2"));
    // Khi kết thúc `main`: `second` bị hủy trước rồi mới tới `first` (LIFO).
}
```

### Thí nghiệm 2: Danh sách Đơn Thu gọn, Đảo ngược bằng `Option::take()` & Tách Mượn `IterMut`

Thí nghiệm này minh họa cách xây dựng chuỗi nút `Box`, đảo ngược tại chỗ không cấp phát thêm bộ nhớ bằng `Option::take()`, và duyệt sửa tại chỗ bằng bộ lặp `IterMut` an toàn 100%.

```rust
struct MiniNode<T> {
    val: T,
    next: Option<Box<MiniNode<T>>>,
}

struct MiniList<T> {
    head: Option<Box<MiniNode<T>>>,
}

struct MiniIterMut<'a, T> {
    next: Option<&'a mut MiniNode<T>>,
}

impl<'a, T> Iterator for MiniIterMut<'a, T> {
    type Item = &'a mut T;
    fn next(&mut self) -> Option<Self::Item> {
        self.next.take().map(|node| {
            self.next = node.next.as_deref_mut();
            &mut node.val
        })
    }
}

impl<T> MiniList<T> {
    fn push(&mut self, val: T) {
        self.head = Some(Box::new(MiniNode { val, next: self.head.take() }));
    }
    fn pop(&mut self) -> Option<T> {
        self.head.take().map(|n| {
            self.head = n.next;
            n.val
        })
    }
    fn reverse(&mut self) {
        let mut prev = None;
        let mut cur = self.head.take();
        while let Some(mut node) = cur {
            let next = node.next.take();
            node.next = prev;
            prev = Some(node);
            cur = next;
        }
        self.head = prev;
    }
    fn iter_mut(&mut self) -> MiniIterMut<'_, T> {
        MiniIterMut { next: self.head.as_deref_mut() }
    }
}

impl<T> Drop for MiniList<T> {
    fn drop(&mut self) {
        let mut cur = self.head.take();
        while let Some(mut node) = cur {
            cur = node.next.take();
        }
    }
}

fn main() {
    let mut list = MiniList { head: None };
    list.push(1);
    list.push(2);
    list.push(3); // [3, 2, 1]
    for v in list.iter_mut() {
        *v *= 10; // [30, 20, 10]
    }
    list.reverse(); // [10, 20, 30]
    assert_eq!(list.pop(), Some(10));
    assert_eq!(list.pop(), Some(20));
    assert_eq!(list.pop(), Some(30));
    assert_eq!(list.pop(), None);
}
```

### Thí nghiệm 3: Chia sẻ Cấu trúc Bền vững bằng `Rc<T>` & Tránh Cấp phát Thừa bằng `Cow<'_, str>`

Thí nghiệm này kết hợp hai kỹ thuật tiết kiệm bộ nhớ: dùng `Rc` chia sẻ phần đuôi bất biến giữa hai nhánh cấu hình rẽ nhánh, và dùng `Cow` để tránh cấp phát chuỗi mới khi đường dẫn cấu hình không cần chuẩn hóa.

```rust
use std::borrow::Cow;
use std::rc::Rc;

struct Layer {
    name: String,
    parent: Option<Rc<Layer>>,
}

fn sanitize_tag(raw: &str) -> Cow<'_, str> {
    if raw.contains(' ') {
        Cow::Owned(raw.replace(' ', "_"))
    } else {
        Cow::Borrowed(raw)
    }
}

fn main() {
    let clean = sanitize_tag("prod-gateway");
    let dirty = sanitize_tag("edge node 1");
    assert!(matches!(clean, Cow::Borrowed(_)));
    assert!(matches!(dirty, Cow::Owned(_)));

    let base = Rc::new(Layer { name: clean.into_owned(), parent: None });
    assert_eq!(Rc::strong_count(&base), 1);

    let branch_a = Rc::new(Layer { name: "tls-v13".into(), parent: Some(Rc::clone(&base)) });
    let branch_b = Rc::new(Layer { name: dirty.into_owned(), parent: Some(Rc::clone(&base)) });
    assert_eq!(Rc::strong_count(&base), 3);

    drop(branch_a);
    assert_eq!(Rc::strong_count(&base), 2);
    assert_eq!(branch_b.parent.as_ref().map(|p| p.name.as_str()), Some("prod-gateway"));
}
```

### Thí nghiệm 4: Khả biến Nội tại với `Cell<T>`, `RefCell<T>`, `try_borrow_mut` & `Ref::map`

Thí nghiệm này kiểm chứng cách `Cell<usize>` cập nhật tức thời không cần tham chiếu, trong khi `RefCell` kiểm tra xung đột đọc/ghi ngay tại thời điểm chạy và trả về `Err` an toàn qua `try_borrow_mut`.

```rust
use std::cell::{Cell, Ref, RefCell};
use std::rc::Rc;

struct Metrics {
    hits: Cell<usize>,
    tags: RefCell<Vec<&'static str>>,
}

impl Metrics {
    fn first_tag(&self) -> Option<Ref<'_, &'static str>> {
        let borrow = self.tags.borrow();
        if borrow.is_empty() {
            None
        } else {
            Some(Ref::map(borrow, |v| &v[0]))
        }
    }
}

fn main() {
    let m1 = Rc::new(Metrics {
        hits: Cell::new(0),
        tags: RefCell::new(vec!["auth"]),
    });
    let m2 = Rc::clone(&m1);

    m2.hits.set(m1.hits.get() + 5);
    assert_eq!(m1.hits.get(), 5);

    {
        let tag_guard = m1.first_tag().expect("phải có ít nhất 1 tag");
        assert_eq!(*tag_guard, "auth");
        // Đang có `tag_guard` đọc -> m2 xin ghi qua try_borrow_mut bị từ chối êm ái!
        assert!(m2.tags.try_borrow_mut().is_err());
    }
    // Sau khi `tag_guard` drop -> `m2` ghi thành công!
    m2.tags.try_borrow_mut().expect("đã mở khóa đọc").push("cache");
    assert_eq!(*m1.tags.borrow(), vec!["auth", "cache"]);
}
```

### Thí nghiệm 5: Phá vỡ Chu trình Hai chiều bằng `Weak<T>` (Kiểm chứng 0 Rò rỉ)

Thí nghiệm này trực quan hóa cách `Weak::upgrade` đọc được nút cha khi cha còn sống và tự động trả về `None` ngay khi gốc sở hữu mạnh bị thả, chứng minh bộ nhớ được thu hồi 100%.

```rust
use std::cell::RefCell;
use std::rc::{Rc, Weak};

struct Folder {
    name: &'static str,
    children: RefCell<Vec<Rc<Folder>>>,
    parent: RefCell<Weak<Folder>>,
}

impl Drop for Folder {
    fn drop(&mut self) {
        println!("Thu hồi thư mục '{}'", self.name);
    }
}

fn main() {
    let child_probe: Weak<Folder>;
    {
        let root = Rc::new(Folder {
            name: "root",
            children: RefCell::new(Vec::new()),
            parent: RefCell::new(Weak::new()),
        });
        let sub = Rc::new(Folder {
            name: "src",
            children: RefCell::new(Vec::new()),
            parent: RefCell::new(Rc::downgrade(&root)),
        });
        root.children.borrow_mut().push(Rc::clone(&sub));
        child_probe = Rc::downgrade(&sub);

        assert_eq!(sub.parent.borrow().upgrade().map(|p| p.name), Some("root"));
        assert_eq!(Rc::strong_count(&root), 1); // `sub.parent` là Weak nên không tăng strong!
    }
    // Cả `root` lẫn `src` đều đã tự động Drop sạch sẽ ngay tại đây!
    assert!(child_probe.upgrade().is_none());
}
```

> **Mã nguồn chuẩn thực hành đầy đủ (`code/ch27/src/main.rs`)**: Cài đặt hoàn chỉnh bộ cấu trúc dữ liệu thuần `std` không dùng mã không an toàn (`#![forbid(unsafe_code)]`, `0` `#[allow(dead_code)]`) gồm `DropCounter`/`DropSpy`, `LinkedList<T>`, `PersistentList<T>`, `DoublyLinkedList<T>`, `ArenaList<T>`, và `normalize_log_entry`, đi kèm **24 bài kiểm thử đơn vị** kiểm chứng từng bất biến sở hữu và chống tràn ngăn xếp.

---

### Giải phẫu Kiến trúc Crate `ch27` & Bất biến Cần Kiểm chứng

Crate `code/ch27/src/main.rs` được tổ chức thành năm khối chức năng gắn kết chặt chẽ với nhau, trong đó mỗi thành phần kiểm chứng một bất biến riêng biệt của hệ thống con trỏ thông minh:

1. **Bộ dò Vòng đời Không Chi phí (`DropCounter` & `DropSpy` dùng `Rc<Cell<usize>>`)**:
   - Đóng vai trò cảm biến bộ nhớ hoàn toàn tất định trong unit test: mỗi lần `spawn` hoặc `Clone::clone()` đều tăng bộ đếm `live`, còn `Drop::drop()` giảm bộ đếm đi `1`.
   - Việc tự cài đặt `impl Clone for DropSpy` (thay vì `#[derive(Clone)]`) giữ đúng bất biến tổng số thực thể sống ngay cả khi dữ liệu bị sao chép qua `to_vec_forward()` hoặc `to_vec_backward()`.
2. **Danh sách Liên kết Đơn Độc quyền (`LinkedList<T>` dùng `Option<Box<Node<T>>>`)**:
   - Đầy đủ API sản xuất: `new`, `push_front`, `pop_front`, `peek_front`, `peek_front_mut`, `len`, `is_empty`, `clear`, `reverse`, `FromIterator`, `Debug`, `PartialEq`/`Eq`, và bộ ba bộ lặp chuẩn `Iter`, `IterMut`, `IntoIter` (tái sử dụng `LinkedList::pop_front` và `Drop` lặp để tránh lặp mã hủy).
   - Các bài test `box_option_niche_optimization_keeps_pointer_size`, `linked_list_push_pop_preserves_lifo_order`, `linked_list_reverse_handles_empty_single_and_multi`, `linked_list_clear_drops_all_nodes_without_leaking`, và `linked_list_drop_one_million_nodes_without_stack_overflow` xác nhận `Option<Box>` chiếm đúng `size_of::<usize>()` và hủy an toàn 1.000.000 phần tử mà không tràn ngăn xếp.
3. **Danh sách Bền vững Chia sẻ Đuôi (`PersistentList<T>` dùng `Option<Rc<SharedNode<T>>>`)**:
   - Cho phép `prepend`, `tail`, `Clone` (không đòi hỏi `T: Clone`) chạy trong $O(1)$, đồng thời cung cấp `head_strong_count()` để quan sát trực tiếp bộ đếm tham chiếu.
   - Hàm `Drop` sử dụng `Rc::try_unwrap` kết hợp vòng lặp `while let` dừng ngay khi gặp nút dùng chung (`strong_count > 1`), được kiểm chứng qua `persistent_list_drop_only_frees_unshared_prefix_nodes` và `persistent_list_drop_deep_chain_does_not_overflow_stack` (100.000 nút).
4. **Danh sách Liên kết Đôi An toàn (`DoublyLinkedList<T>` dùng `Rc<RefCell<...>>` + `Weak`)**:
   - Cài đặt $O(1)$ cho cả hai đầu (`push_front`, `push_back`, `pop_front`, `pop_back`), bảo vệ dữ liệu trả về qua `Ref::map`/`RefMut::map` (`peek_front`, `peek_back`, `peek_front_mut`, `peek_back_mut`), và cung cấp cặp kiểm chứng đối xứng `to_vec_forward()` / `to_vec_backward()`.
   - Hai bài test `refcell_try_borrow_enforces_single_writer_multiple_readers_at_runtime` và `refcell_borrow_mut_while_borrowed_panics_deterministically` cùng cặp test `weak_reference_breaks_cycle_and_allows_immediate_drop` / `strong_rc_cycle_keeps_nodes_alive_until_cycle_is_broken` kiểm chứng rạch ròi quy tắc mượn lúc chạy và hiện tượng rò rỉ chu trình *Leakpocalypse* khi thiếu `Weak`.
5. **Đấu trường Chỉ số Liền kề (`ArenaList<T>` trên `Vec<ArenaSlot<T>>`) & `normalize_log_entry` (`Cow<'_, str>`)**:
   - Minh họa phương án thay thế thân thiện CPU cache với danh sách ô trống `free_head` tái chế chỉ số `usize` mà không phải gọi trình cấp phát OS (`arena_list_reuses_freed_slots_without_growing_vec`, `arena_list_drops_all_live_and_popped_elements_cleanly`), cùng hàm `normalize_log_entry` tối ưu hóa cấp phát với `Cow` (`cow_normalize_log_entry_avoids_allocation_without_tabs`).

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Khi làm việc với cấu trúc đệ quy và bộ con trỏ thông minh `Box`, `Rc`, `RefCell`, trình biên dịch `rustc` bảo vệ bạn bằng năm mã lỗi đặc thù cực kỳ phổ biến dưới đây:

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục nhanh |
|---|---|---|---|
| **E0072** | `recursive type 'BrokenNode' has infinite size` | Định nghĩa `struct` hoặc `enum` tự chứa chính nó trực tiếp mà không qua con trỏ gián tiếp; kích thước trên Stack tiến tới vô hạn. | Bọc trường đệ quy trong con trỏ kích thước cố định: `Option<Box<Node<T>>>` hoặc `Option<Rc<SharedNode<T>>>`. |
| **E0507** | `cannot move out of '*head_ref' which is behind a mutable reference` | Cố di chuyển một giá trị không `Copy` (như `Option<Box<T>>`) ra khỏi tham chiếu `&mut`, để lại ô nhớ trống không hợp lệ. | Dùng `head_ref.take()` (hoặc `std::mem::replace`) để thế `None` vào ngay tại thời điểm lấy giá trị ra. |
| **E0509** | `cannot move out of type 'OwnedList', which implements the Drop trait` | Thực hiện *partial move* một trường ra khỏi `struct` có cài đặt `impl Drop`; hàm `drop(&mut self)` cần cấu trúc toàn vẹn để chạy. | Dùng `.take()` trên trường kiểu `Option` từ `&mut self`, hoặc đọc qua tham chiếu `&list.head`. |
| **E0596** | `cannot borrow data in an 'Rc' as mutable` | Gọi phương thức sửa đổi `&mut self` trực tiếp qua `Rc<T>`; `Rc` chỉ cài `Deref`, không cài `DerefMut` vì dữ liệu đang đồng sở hữu. | Bọc bên trong bằng `RefCell<T>` (`Rc<RefCell<T>>`), hoặc dùng `Rc::get_mut` / `Rc::make_mut` khi chỉ có 1 chủ sở hữu. |
| **E0277** | `'Rc<Vec<i32>>' cannot be sent between threads safely` | Cố chuyển `Rc<T>` (hoặc closure bắt giữ `Rc`/`RefCell`) sang luồng khác qua `std::thread::spawn`; `Rc` cố tình là `!Send + !Sync`. | Đổi `Rc<T>` sang `Arc<T>` và `RefCell<T>` sang `Mutex<T>` hoặc `RwLock<T>` khi chia sẻ đa luồng. |

*(Lưu ý bổ sung lúc chạy: `RefCell` có thể phát sinh hoảng loạn **`BorrowError` / `BorrowMutError`** ngay tại runtime nếu bạn giữ một `Ref`/`RefMut` qua một lời gọi khác tiếp tục gọi `.borrow_mut()` lên cùng `RefCell` đó — hãy tách khối `{ ... }` hoặc dùng `.try_borrow_mut()`.)*

### Chẩn đoán Thực tế: Khi `rustc` Bắt Lỗi `E0072`, `E0507`, `E0509`, `E0596` và `E0277`

Đoạn mã đầu tiên cố tình đặt kiểu đệ quy trực tiếp khiến trình phân giải kiểu dừng ngay tại pha tính kích thước cấu trúc:

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (dùng `rust,ignore` để minh họa E0072):
struct BrokenNode {
    value: i32,
    next: Option<BrokenNode>,
}
```

Đầu ra chẩn đoán thực tế từ `rustc --edition 2024`:

```text
error[E0072]: recursive type `BrokenNode` has infinite size
 --> src/main.rs:3:1
  |
3 | struct BrokenNode {
  | ^^^^^^^^^^^^^^^^^
4 |     value: i32,
5 |     next: Option<BrokenNode>,
  |                  ---------- recursive without indirection
  |
help: insert some indirection (e.g., a `Box`, `Rc`, or `&`) to break the cycle
  |
5 |     next: Option<Box<BrokenNode>>,
  |                  ++++          +
```

Tiếp theo, khi sửa xong `E0072` nhưng phạm ba lỗi sở hữu trên tham chiếu mượn (`E0507`), *partial move* trên kiểu có `Drop` (`E0509`), và sửa đổi trực tiếp qua `Rc` (`E0596`):

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (minh họa E0507, E0509, E0596):
use std::rc::Rc;

struct OwnedList {
    head: Option<Box<i32>>,
}

impl Drop for OwnedList {
    fn drop(&mut self) {}
}

fn trigger_borrow_errors(head_ref: &mut Option<Box<i32>>, list: OwnedList, shared: Rc<Vec<i32>>) {
    let _moved = *head_ref;     // Lỗi E0507
    let _partial = list.head;   // Lỗi E0509
    shared.push(42);            // Lỗi E0596
}
```

Đầu ra chẩn đoán thực tế từ `rustc --edition 2024`:

```text
error[E0507]: cannot move out of `*head_ref` which is behind a mutable reference
  --> src/main.rs:12:18
   |
12 |     let _moved = *head_ref;
   |                  ^^^^^^^^^ move occurs because `*head_ref` has type `Option<Box<i32>>`, which does not implement the `Copy` trait
   |
help: consider removing the dereference here
   |
12 -     let _moved = *head_ref;
12 +     let _moved = head_ref;

error[E0509]: cannot move out of type `OwnedList`, which implements the `Drop` trait
  --> src/main.rs:13:20
   |
13 |     let _partial = list.head;
   |                    ^^^^^^^^^
   |                    |
   |                    cannot move out of here
   |                    move occurs because `list.head` has type `Option<Box<i32>>`, which does not implement the `Copy` trait

error[E0596]: cannot borrow data in an `Rc` as mutable
  --> src/main.rs:14:5
   |
14 |     shared.push(42);
   |     ^^^^^^ cannot borrow as mutable
   |
   = help: trait `DerefMut` is required to modify through a dereference, but it is not implemented for `Rc<Vec<i32>>`
```

Cuối cùng, nếu cố chuyển `Rc` sang một luồng hệ điều hành mới bằng `std::thread::spawn`, `rustc` lập tức bảo vệ bạn khỏi tranh chấp dữ liệu bằng mã lỗi **`E0277`**:

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (minh họa E0277):
use std::rc::Rc;

fn spawn_with_rc(shared: Rc<Vec<i32>>) {
    std::thread::spawn(move || {
        let _ = shared.len();
    });
}
```

```text
error[E0277]: `Rc<Vec<i32>>` cannot be sent between threads safely
   --> src/main.rs:5:24
    |
  5 |       std::thread::spawn(move || {
    |       ------------------ ^------
    |       |                  |
    |  _____|__________________within this `{closure@src/main.rs:5:24}`
    | |     |
    | |     required by a bound introduced by this call
  6 | |         let _ = shared.len();
  7 | |     });
    | |_____^ `Rc<Vec<i32>>` cannot be sent between threads safely
    |
    = help: within `{closure@src/main.rs:5:24}`, the trait `Send` is not implemented for `Rc<Vec<i32>>`
note: required by a bound in `spawn`
    |
    |     F: Send + 'static,
    |        ^^^^ required by this bound in `spawn`
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ
1. **Gián tiếp `Box<T>` & Tối ưu hóa khe trống**: `Box<T>` ngắt vòng kích thước đệ quy vô tận (`E0072`) bằng đúng 8 byte con trỏ trên Stack, và `Option<Box<T>>` cũng chỉ chiếm 8 byte nhờ mã hóa `None` vào khe bit `0x0`.
2. **Hoán đổi an toàn với `Option::take()` & `Drop` tuần tự**: Luôn dùng `.take()` để nhấc quyền sở hữu từ `&mut Option<...>` mà không gây `E0507`/`E0509`, đồng thời luôn viết `impl Drop` bằng vòng lặp cắt liên kết (`Box` hoặc `Rc::try_unwrap`) để giữ ngăn xếp $O(1)$.
3. **Đồng sở hữu `Rc<T>` & Chia sẻ cấu trúc**: `Rc::clone` chỉ sao chép con trỏ và tăng `strong_count` trong $O(1)$ mà không đòi hỏi `T: Clone`; `Rc` không phải `Send`/`Sync` (đa luồng phải dùng `Arc`).
4. **Khả biến nội tại & Phá chu trình với `Weak<T>`**: `Cell<T>` phù hợp cho biến `Copy` không tốn cờ kiểm tra; `RefCell<T>` kiểm tra quy tắc một tác giả hoặc nhiều độc giả tại runtime; luôn dùng `Weak<T>` cho liên kết ngược nhằm ngăn rò rỉ chu trình (*Leakpocalypse*).
5. **Nhận thức phần cứng trước khi chọn danh sách liên kết**: Ưu tiên `Vec`/`VecDeque` hoặc `ArenaList` trên `Vec` khi cần tính cục bộ bộ nhớ đệm (*cache locality*); dùng `Cow<'_, str>` để triệt tiêu cấp phát Heap trên nhánh dữ liệu không thay đổi.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Duyệt thủ công `count_manually` & Tìm kiếm `contains` trên `LinkedList<T>`)**:
   Mở rộng `LinkedList<T>` của crate `ch27` bằng hai phương thức không làm thay đổi quyền sở hữu: `pub fn count_manually(&self) -> usize` duyệt từ `self.head` qua từng `node.next` trong $O(N)$ để kiểm chứng khớp với `self.len()`, và `pub fn contains(&self, value: &T) -> bool` nằm trong khối cài đặt có điều kiện `impl<T: PartialEq> LinkedList<T>` để thoát sớm ngay khi tìm thấy phần tử khớp. Viết test kiểm chứng cả trường hợp rỗng, tồn tại, và không tồn tại.
2. **Bài tập 2 (Trung bình — Lịch sử Rẽ nhánh Giao dịch với `PersistentList<T>` & `DropCounter`)**:
   Viết hàm `simulate_branching_history()` sử dụng `PersistentList<DropSpy>` và `DropCounter` của `ch27`: tạo một lịch sử gốc `base` gồm 3 bước, rẽ hai nhánh độc lập `tx_alpha` và `tx_beta` dùng chung `base`, kiểm chứng số lượng tham chiếu `head_strong_count()` tại `base` bằng `3`, hủy `tx_alpha` để chứng minh số nút `DropSpy` còn sống chỉ giảm phần thuộc riêng `tx_alpha` trong khi phần gốc `base` vẫn được `tx_beta` giữ nguyên vẹn, rồi hủy toàn bộ về `0`.
3. **Bài tập 3 (Nâng cao — Cửa sổ Nhật ký Giới hạn Dung lượng trên `DoublyLinkedList<T>` & `Cow<'_, str>`)**:
   Thiết kế cấu trúc `BoundedAuditWindow` bọc `DoublyLinkedList<String>` với ngưỡng tối đa `max_entries: usize` (`>= 1`). Cài đặt phương thức `pub fn push_log(&mut self, raw: &str)` chuẩn hóa chuỗi qua `normalize_log_entry(raw)` của `ch27`, đẩy phần tử mới vào đầu danh sách (`push_front`) và đẩy phần tử cũ nhất quá ngưỡng ở cuối danh sách ra (`pop_back`) trong $O(1)$, kèm phương thức `pub fn snapshot(&self) -> Vec<String>` trả về danh sách từ mới nhất đến cũ nhất và kiểm chứng tính đối xứng xuôi-ngược qua unit test.

---

### Gợi ý & Lời giải

<details>
<summary><b>Bài tập 1 — Gợi ý</b></summary>

Dùng biến cục bộ `let mut current = &self.head;` để chạy vòng lặp `while let Some(node) = current` mà không di chuyển quyền sở hữu. Lưu ý tách `impl<T: PartialEq> LinkedList<T>` thành khối riêng cho `contains` để các `LinkedList<T>` với kiểu `T` không cài `PartialEq` vẫn khởi tạo và dùng `count_manually` bình thường.
</details>

<details>
<summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
impl<T> LinkedList<T> {
    /// Đếm thủ công bằng cách duyệt toàn chuỗi liên kết trong O(N).
    pub fn count_manually(&self) -> usize {
        let mut count = 0;
        let mut current = &self.head;
        while let Some(node) = current {
            count += 1;
            current = &node.next;
        }
        count
    }
}

impl<T: PartialEq> LinkedList<T> {
    /// Tìm kiếm tuyến tính trong O(N) và thoát sớm ngay khi gặp giá trị khớp.
    pub fn contains(&self, value: &T) -> bool {
        let mut current = &self.head;
        while let Some(node) = current {
            if &node.value == value {
                return true;
            }
            current = &node.next;
        }
        false
    }
}

#[test]
fn manual_count_and_contains_match_invariants() {
    let mut list = LinkedList::new();
    list.push_front("gamma");
    list.push_front("beta");
    list.push_front("alpha");

    assert_eq!(list.count_manually(), 3);
    assert_eq!(list.count_manually(), list.len());
    assert!(list.contains(&"alpha"));
    assert!(list.contains(&"gamma"));
    assert!(!list.contains(&"delta"));

    let empty: LinkedList<i32> = LinkedList::new();
    assert_eq!(empty.count_manually(), 0);
    assert!(!empty.contains(&42));
}
```
</details>

<details>
<summary><b>Bài tập 2 — Gợi ý</b></summary>

Gọi `PersistentList::new().prepend(...)` ba lần để tạo `base`, sau đó từ `base` gọi `.prepend(...)` hai lần riêng biệt cho `tx_alpha` và `tx_beta`. Kiểm tra `base.head_strong_count()` và `counter.live_count()` trước và sau khi gọi `drop(tx_alpha)`.
</details>

<details>
<summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
pub fn simulate_branching_history() -> (usize, usize, usize) {
    let counter = DropCounter::new();
    let base = PersistentList::new()
        .prepend(counter.spawn("tx-init"))
        .prepend(counter.spawn("tx-validate"))
        .prepend(counter.spawn("tx-lock"));

    let tx_alpha = base
        .prepend(counter.spawn("alpha-1"))
        .prepend(counter.spawn("alpha-2"));
    let tx_beta = base.prepend(counter.spawn("beta-1"));

    let shared_refs_before = base.head_strong_count();
    assert_eq!(shared_refs_before, 3); // base + đuôi tx_alpha + đuôi tx_beta
    assert_eq!(counter.live_count(), 6);

    drop(tx_alpha);
    let live_after_drop_alpha = counter.live_count();
    assert_eq!(live_after_drop_alpha, 4); // 2 nút nhánh alpha giải phóng; base(3) + beta(1) còn sống
    assert_eq!(base.head_strong_count(), 2);

    drop(tx_beta);
    drop(base);
    let live_end = counter.live_count();
    assert_eq!(live_end, 0);
    (shared_refs_before, live_after_drop_alpha, live_end)
}

#[test]
fn persistent_branching_history_releases_only_unshared_nodes() {
    let (refs, mid, end) = simulate_branching_history();
    assert_eq!((refs, mid, end), (3, 4, 0));
}
```
</details>

<details>
<summary><b>Bài tập 3 — Gợi ý</b></summary>

Dùng `DoublyLinkedList<String>` để đẩy log mới vào đầu bằng `push_front(normalize_log_entry(raw).into_owned())`. Nếu `self.entries.len() > self.max_entries`, gọi `self.entries.pop_back()` để loại bỏ bản ghi cũ nhất ở cuối hàng đợi trong $O(1)$.
</details>

<details>
<summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
pub struct BoundedAuditWindow {
    max_entries: usize,
    entries: DoublyLinkedList<String>,
}

impl BoundedAuditWindow {
    pub fn new(max_entries: usize) -> Self {
        assert!(max_entries >= 1, "ngưỡng cửa sổ phải >= 1");
        Self {
            max_entries,
            entries: DoublyLinkedList::new(),
        }
    }

    pub fn push_log(&mut self, raw: &str) {
        let normalized = normalize_log_entry(raw).into_owned();
        self.entries.push_front(normalized);
        if self.entries.len() > self.max_entries {
            let _evicted = self.entries.pop_back();
        }
    }

    pub fn snapshot(&self) -> Vec<String> {
        self.entries.to_vec_forward()
    }

    pub fn is_link_symmetric(&self) -> bool {
        let mut forward = self.entries.to_vec_forward();
        let backward = self.entries.to_vec_backward();
        forward.reverse();
        forward == backward
    }
}

#[test]
fn bounded_audit_window_evicts_oldest_in_o1_and_normalizes_tabs() {
    let mut win = BoundedAuditWindow::new(2);
    win.push_log("INFO\tboot");
    win.push_log("GET /health 200");
    win.push_log("ERR\ttimeout");

    assert_eq!(
        win.snapshot(),
        vec!["ERR    timeout".to_string(), "GET /health 200".to_string()]
    );
    assert!(win.is_link_symmetric());
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Thomas H. Cormen, Charles E. Leiserson, Ronald L. Rivest & Clifford Stein — *Introduction to Algorithms (CLRS)*, 4th ed. (MIT Press, 2022): Tiệm cận Big-O, Cấu trúc dữ liệu cơ bản, Bảng băm & Đồ thị.
2. Alexis Beingessner — *Learn Rust With Entirely Too Many Linked Lists* (<https://rust-unofficial.github.io/too-many-lists/>): sở hữu con trỏ thông minh `Box`, `Rc` và `RefCell`.
3. Rust Standard Library Docs — *`std::collections` (`VecDeque`, `BTreeMap`, `HashMap`)* (<https://doc.rust-lang.org/std/collections/>).
