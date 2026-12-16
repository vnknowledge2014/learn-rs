# Chương 29: Cây, Cây nhị phân tìm kiếm & Duyệt đệ quy an toàn (Trees, Binary Search Trees & Safe Recursive Traversals)

## Giới thiệu & Mục tiêu học tập

Trong sản xuất phần mềm quy mô lớn, những sự cố gây sập dịch vụ âm thầm và khó lường nhất thường xuất phát từ chính các cấu trúc phân cấp tưởng chừng vô hại. Hầu hết trình phân tích cú pháp, bộ lọc quy tắc nghiệp vụ, chỉ mục tìm kiếm trong bộ nhớ và hệ thống định tuyến cây DOM đều dựa vào **cấu trúc Cây (*Trees*)** và **đệ quy (*Recursion*)** với giả định ngầm rằng chiều sâu của cây luôn giữ ở mức lô-ga-rít $O(\log N)$. Thế nhưng, khi dữ liệu đầu vào bị kẻ tấn công cố ý lồng sâu hàng chục nghìn tầng ngoặc, hoặc khi một lô dữ liệu đã sắp xếp sẵn theo khóa thời gian được nạp tuần tự vào một **Cây nhị phân tìm kiếm (*Binary Search Tree — BST*)** thô không tự cân bằng, hình dạng cây sụp đổ hoàn toàn thành một chuỗi tuyến tính thẳng đuột có chiều cao $N$. Lúc này, không chỉ tốc độ tra cứu rơi thẳng từ $O(\log N)$ xuống $O(N)$, mà cả những hàm duyệt cây đệ quy lẫn **hàm hủy `Drop` đệ quy do trình biên dịch tự sinh** đều mở hàng chục nghìn khung ngăn xếp chồng lên nhau cho tới khi chạm trang bảo vệ bộ nhớ (*guard page* ở [Chương 05](./chuong_05.md)), khiến tiến trình bị nhân hệ điều hành chấm dứt tức thì bằng lỗi **Tràn ngăn xếp (*Stack Overflow*)** mà không kịp trả về bất kỳ giá trị `Result` nào.

Ở lớp rủi ro thứ hai nằm tại tầng bộ nhớ của các ngôn ngữ quản lý thủ công như C và C++, việc chỉnh sửa cây nhị phân — đặc biệt là thao tác **xóa nút có hai con (*Hibbard Deletion*)** hoặc cắt nối cây con — buộc lập trình viên phải tự tay đảo lại hàng loạt con trỏ trần `parent`, `left`, `right` rồi gọi `free()`. Chỉ một nhánh điều kiện bỏ quên cập nhật con trỏ cha hoặc giải phóng nhầm nút kế nhiệm trước khi sao chép dữ liệu sẽ để lại lỗ hổng **Sử dụng sau khi giải phóng (*Use-After-Free — CWE-416*)** hoặc **Giải phóng kép (*Double Free — CWE-415*)** ([Chương 38](./chuong_38.md)). Ngược lại, trong ngôn ngữ an toàn bộ nhớ như **Rust 2024**, hệ thống sở hữu độc quyền kết hợp con trỏ thông minh `Box<T>`, hoán đổi nguyên tử `Option::take()`, `std::mem::replace`, và quy tắc vòng đời `'a` giúp bạn cài đặt trọn vẹn cả cây tìm kiếm nhị phân lẫn cây cú pháp trừu tượng với `0%` mã `unsafe`, đồng thời triệt tiêu tận gốc thảm họa tràn ngăn xếp bằng **hàm hủy lặp** và **ngăn xếp tường minh trên Heap**.

Kế thừa trực tiếp kiến thức về bộ nhớ Ngăn xếp và Heap ở [Chương 05](./chuong_05.md), quy tắc Sở hữu, Vay mượn và Vòng đời tại [Chương 06](./chuong_06.md)–[Chương 08](./chuong_08.md), kiểu đệ quy trong [Chương 10](./chuong_10.md), xử lý lỗi `Result` ở [Chương 11](./chuong_11.md), bộ lặp `Iterator` và phép gấp `fold` ở [Chương 16](./chuong_16.md), cấu trúc đại số Monoid và Functor ở [Chương 18](./chuong_18.md)–[Chương 19](./chuong_19.md), phân tích Big-O ở [Chương 25](./chuong_25.md), con trỏ thông minh `Box<T>` cùng hàm hủy lặp ở [Chương 27](./chuong_27.md), và hàng đợi hai đầu `VecDeque` ở [Chương 28](./chuong_28.md), chương này đưa bạn làm chủ kiến trúc cây an toàn trong Rust 2024. Nền tảng tại đây mở đường trực tiếp cho đồ thị tổng quát ở [Chương 30](./chuong_30.md) và các chỉ mục đĩa cứng `B-Tree` / `B+ Tree` trong [Chương 33](./chuong_33.md) (tra cứu thuật ngữ Việt–Anh thống nhất tại [GLOSSARY.md](./GLOSSARY.md)).

Mục tiêu học tập của chương này:
- Phân biệt gốc, nút trong, nút lá, bậc, độ sâu và chiều cao trong cấu trúc cây phân cấp.
- Giải phẫu bố cục 8 byte của `Option<Box<TreeNode<T>>>` nhờ tối ưu hóa khe trống và sở hữu một chiều.
- Cài đặt tìm kiếm, chèn, truy vấn khoảng và xóa ba trường hợp trên cây nhị phân tìm kiếm an toàn.
- Thực thi bốn phép duyệt tiền, trung, hậu, theo tầng và phép gấp cây bằng vòng đời tham chiếu chuẩn xác.
- Ngăn chặn tràn ngăn xếp khi cây suy biến bằng hàm hủy lặp, ngăn xếp tường minh và giới hạn độ sâu.
- Đánh giá lý do sản xuất chọn `BTreeMap` hoặc cây tự cân bằng thay cho cây nhị phân tìm kiếm thô.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Trước khi giải phẫu từng byte con trỏ trên thanh RAM và các quy tắc kiểm tra vòng đời của trình biên dịch `rustc`, hãy quan sát hai mô hình đời sống dưới đây để nắm chắc linh hồn của cấu trúc Cây tổng quát và Cây nhị phân tìm kiếm:

```text
┌──────────────────────────────────────────────────────────────────────────────────────────┐
│           HÌNH TƯỢNG ĐỜI SỐNG: CÂY PHÂN CẤP SỞ HỮU & TỦ HỒ SƠ PHÂN LOẠI BST              │
├──────────────────────────────────────────────┬───────────────────────────────────────────┤
│ 1. CÂY THƯ MỤC & SỞ HỮU MỘT CHIỀU            │ 2. TỦ HỒ SƠ THƯ VIỆN THEO BẤT BIẾN BST    │
│                                              │                                           │
│            [Thư mục Gốc: /app]               │               [Ngăn #50]                  │
│                     │                        │             (Cận: -∞ .. +∞)               │
│          ┌──────────┴──────────┐             │          /                  \             │
│          ▼                     ▼             │     (< 50)                (> 50)          │
│      [src/ (Nhánh)]       [Cargo.toml]       │        ▼                    ▼             │
│          │                  (Nút Lá)         │   [Ngăn #30]            [Ngăn #70]        │
│     ┌────┴────┐                              │  (-∞ .. 50)            (50 .. +∞)         │
│     ▼         ▼                              │   /        \            /        \        │
│ [main.rs] [tree.rs]                          │ [20]      [40]        [60]      [80]      │
│  (Nút Lá)  (Nút Lá)                          │(-∞..30) (30..50)    (50..70)  (70..+∞)    │
│                                              │                                           │
│ · Mọi nút con chỉ có ĐÚNG MỘT cha (không     │ · Nhánh phải của 30 KHÔNG chỉ lớn hơn 30, │
│   chu trình, không chia sẻ vòng tròn!).      │   mà BẮT BUỘC phải nhỏ hơn tổ tiên 50!    │
└──────────────────────────────────────────────┴───────────────────────────────────────────┘
```

### 1. Cây thư mục và phả hệ — Mô hình sở hữu tự nhiên nhất của Rust

Ở [Chương 27](./chuong_27.md), khi thiết kế danh sách liên kết đôi hai chiều, ta phải nhờ tới hợp đồng đồng sở hữu `Rc<RefCell<...>>` kèm `Weak<T>` vì một nút vừa bị nút đứng trước trỏ tới, vừa bị nút đứng sau trỏ ngược lại. Cấu trúc **Cây phân cấp có gốc (*Rooted Tree*)** hoàn toàn khác biệt về mặt hình học lẫn quyền sở hữu:

- **Nút gốc (*Root*)** là điểm khởi nguồn cao nhất của toàn cấu trúc (như thư mục `/app` hay cụ tổ của dòng họ). Trong biểu diễn chuẩn, nút gốc là nút duy nhất không có nút cha nào trỏ tới nó.
- **Nút trong (*Internal Node*)** là những điểm phân nhánh trung gian (như thư mục `src/` vừa thuộc quyền quản lý của `/app`, vừa làm chủ hai tệp `main.rs` và `tree.rs`).
- **Nút lá (*Leaf Node*)** nằm ở tận cùng của các nhánh, không sở hữu thêm bất kỳ cây con nào (`left == None && right == None`), giống như các tệp tin cụ thể nằm ở đáy thư mục hay thế hệ con cháu cuối cùng chưa sinh nhánh mới.
- **Đồ thị liên thông không chu trình (*Directed Acyclic Graph — DAG* dạng cây)**: Một tệp tin không thể đồng thời là thư mục cha chứa chính thư mục gốc đang chứa nó. Nhờ dòng chảy sở hữu luôn đi **một chiều từ trên xuống dưới**, mỗi nút trên Heap có **đúng một chủ sở hữu duy nhất** (chính là nút cha phía trên hoặc biến gốc của cây). Khi thư mục cha bị xóa (`Drop`), toàn bộ thư mục con và tệp lá thuộc nhánh đó tự động được giải phóng sạch sẽ theo đúng thứ tự phân cấp mà không cần bộ đếm tham chiếu `Rc` hay khóa kiểm tra động `RefCell`.

### 2. Tủ hồ sơ thông minh BST — Vì sao phải nhớ "hành lang cận trên, cận dưới"?

Hãy hình dung một kho lưu trữ bệnh án gắn biển chỉ dẫn theo quy tắc nhị phân tại mỗi ngã rẽ:

- Ngã rẽ đầu tiên đặt ở **hồ sơ `#50`**. Mọi hồ sơ mang mã nhỏ hơn `50` được chuyển sang cánh tủ bên trái; mọi hồ sơ lớn hơn `50` sang cánh tủ bên phải.
- Khi bạn bước vào cánh trái và gặp **ngã rẽ `#30`**, cánh cửa bên phải của ngăn `30` không được phép chứa bừa mọi số lớn hơn `30` (ví dụ số `55`!). Lý do rất đơn giản: vì bạn đã rẽ trái ở cổng `#50`, **toàn bộ cánh tủ này chỉ dành riêng cho dải mã số từ $-\infty$ đến $50$**. Ngăn bên phải của `#30` thực chất bị kẹp giữa hai rào chắn: phải lớn hơn `30`, nhưng đồng thời bắt buộc phải nhỏ hơn `50` (tức dải `(30, 50)`).

Quy tắc "hành lang giới hạn từ mọi tổ tiên" đó chính là sự khác biệt giữa một lập trình viên chỉ thuộc lòng định nghĩa bề mặt và một kỹ sư hiểu sâu bản chất toán học của Cây nhị phân tìm kiếm. Nếu chỉ so sánh cục bộ với cha trực tiếp mà quên rào chắn tổ tiên, một giá trị `55` chui nhầm vào nhánh phải của `30` vẫn thỏa mãn `55 > 30`, nhưng khi tìm kiếm từ gốc `50`, bộ tìm thấy `55 > 50` nên rẽ phải sang `70` và vĩnh viễn bỏ lỡ hồ sơ `55`!

Và cũng từ hình ảnh tủ hồ sơ ấy, ta nhìn thấy ngay điểm yếu chí tử của BST thô: nếu ngày đầu thư viện nhập đúng dãy hồ sơ đã đánh số sẵn `[10, 20, 30, 40, 50, 60, 70]`, mỗi hồ sơ mới luôn lớn hơn tất cả hồ sơ cũ nên liên tục rẽ sang cửa phải. Thay vì tạo ra một hệ thống ngã rẽ tỏa rộng để cắt đôi không gian tìm kiếm sau mỗi bước chân, toàn bộ tủ hồ sơ biến thành **một hành lang thẳng tắp một chiều dài 7 cánh cửa**. Lúc đó, muốn tìm hồ sơ số `70`, người thủ thư phải mở lần lượt tất cả 7 cánh cửa từ đầu đến cuối — mọi lợi thế tìm kiếm nhị phân tan biến hoàn toàn.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Bố cục Vật lý `TreeNode<T>`, Lỗi `E0072` & Tối ưu hóa Khe trống (*Niche Optimization*)

Khi chuyển bản vẽ cây nhị phân thành kiểu dữ liệu Rust, câu hỏi đầu tiên hiện ra tại tầng biên dịch là kích thước vùng nhớ. Nếu một lập trình viên thử định nghĩa nút cây tự chứa trực tiếp hai nút con theo kiểu giá trị thuần túy:

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH E0072:
pub struct BrokenTreeNode<T> {
    pub value: T,
    pub left: Option<BrokenTreeNode<T>>,
    pub right: Option<BrokenTreeNode<T>>,
}
```

Trình biên dịch `rustc` phải biết kích thước tĩnh đến từng byte của mọi kiểu cục bộ để cấp phát đúng số byte trên khung ngăn xếp (*Stack Frame*, [Chương 05](./chuong_05.md)). Khi giải phương trình kích thước của `BrokenTreeNode<T>`, trình biên dịch thu được bất đẳng thức đệ quy vô tận:

$$\text{size}(\text{BrokenTreeNode}\langle T \rangle) \ge \text{size}(T) + 2 \times \text{size}(\text{BrokenTreeNode}\langle T \rangle) = \infty$$

Ngay lập tức `rustc` dừng biên dịch ở pha kiểm tra kiểu với mã lỗi **`E0072: recursive type 'BrokenTreeNode' has infinite size`**. Cách ngắt vòng lặp kích thước chuẩn mực trong Rust là chèn một lớp **gián tiếp (*indirection*)** cố định kích thước bằng con trỏ thông minh sở hữu độc quyền `Box<T>` đã khảo sát ở [Chương 10](./chuong_10.md) và [Chương 27](./chuong_27.md):

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeNode<T> {
    pub value: T,
    pub left: Option<Box<TreeNode<T>>>,
    pub right: Option<Box<TreeNode<T>>>,
}
```

Hãy quan sát cách dữ liệu thực sự nằm trên bộ nhớ Ngăn xếp (*Stack*) và Vùng nhớ tự do (*Heap*) trên máy tính kiến trúc `64-bit` đối với một `BinarySearchTree<i32>` gồm ba nút `[50, 30, 70]`:

```text
BỐ CỤC VẬT LÝ TRÊN KIẾN TRÚC 64-BIT: `BinarySearchTree<i32>` & TỐI ƯU HÓA KHE TRỐNG (NPO)

[A] TRÊN NGĂN XẾP (`bst: BinarySearchTree<i32>` — tổng cộng đúng 16 bytes):
    ┌─────────────────────────────────────────────┐
    │ root: 0x7f10_0040    │ size: 3              │
    │ (Option<Box<..>> 8B) │ (usize 8B)           │
    └──────────┬───────────┴──────────────────────┘
               │
               ▼
[B] TRÊN HEAP (Mỗi `Box<TreeNode<i32>>` là một khối cấp phát riêng 24 bytes):
    Địa chỉ 0x7f10_0040 [Nút Gốc 50]:
    ┌──────────────────────────────────────────────────────────────────────┐
    │ value: 50   │ padding  │ left: 0x7f10_0080    │ right: 0x7f10_00c0   │
    │ (i32: 4B)   │ (4B)     │ (8B -> Nút 30)       │ (8B -> Nút 70)       │
    └─────────────┴──────────┴──────────┬───────────┴──────────┬───────────┘
                                        │                      │
                 ┌──────────────────────┘                      └──────────────────────┐
                 ▼                                                                    ▼
    Địa chỉ 0x7f10_0080 [Nút Lá 30]:                     Địa chỉ 0x7f10_00c0 [Nút Lá 70]:
    ┌──────────┬─────┬──────────────┬──────────────┐     ┌──────────┬─────┬──────────────┬───────────────┐
    │ val: 30  │ pad │ left: 0x0000 │ right: 0x0000│     │ val: 70  │ pad │ left: 0x0000 │ right: 0x0000 │
    │ (4B)     │(4B) │ (= None!)    │ (= None!)    │     │ (4B)     │(4B) │ (= None!)    │ (= None!)     │
    └──────────┴─────┴──────────────┴──────────────┘     └──────────┴─────┴──────────────┴───────────────┘

    ĐẶC ĐIỂM MÃ HÓA BIT (NULL POINTER OPTIMIZATION - NPO):
    · Bên trong `Box<T>` là con trỏ `NonNull<T>`: mẫu bit `0x0000_0000_0000_0000` bị cấm tuyệt đối.
    · `rustc` tái sử dụng chính khe trống `0x0` để biểu diễn `Option::None` -> `size_of::<Option<Box<TreeNode<T>>>>() == 8 bytes`!
    · Lưu ý căn chỉnh bộ nhớ (alignment): vì `Box` yêu cầu căn chỉnh 8-byte, `TreeNode<i32>` chèn 4 byte đệm
      sau `value: i32` (hoặc trình biên dịch tự sắp lại thứ tự trường với `#[repr(Rust)]` mặc định) -> tổng 24 bytes/nút.
```

Sơ đồ vật lý trên phơi bày ba quyết định thiết kế quan trọng của Rust 2024:

1. **Chi phí không gian con trỏ bằng đúng C (`8 bytes` trên 64-bit)**: Trong C, một nút cây nhị phân lưu `TreeNode* left` và `TreeNode* right` có thể nhận `NULL`. Trong Rust, `Option<Box<TreeNode<T>>>` **không hề tốn thêm 1 byte hay 8 byte thẻ phân biệt enum** nhờ cơ chế **Tối ưu hóa khe trống (*Null Pointer Optimization — NPO*)**. Khi biên dịch xuống mã máy, `None` chính xác là giá trị số nguyên `0x0`, còn `Some(ptr)` chính là địa chỉ khác `0` trỏ lên Heap — hoàn toàn giống C về hiệu năng bộ nhớ, nhưng được trình kiểm tra kiểu ép buộc bạn xử lý trường hợp `None` qua `match` hoặc `if let` trước khi giải tham chiếu.
2. **Đặt ràng buộc `T: Ord` ở `impl`, không đặt lên định nghĩa `struct`**: Hãy chú ý sự khác biệt tinh tế giữa `pub struct BinarySearchTree<T: Ord>` (cách viết hạn chế cũ) và `pub struct BinarySearchTree<T>` (chuẩn mực Rust 2024 trong `code/ch29/src/main.rs`). Khi bạn không trói buộc `: Ord` ngay trên tên `struct`, các phương thức chỉ đếm kích thước (`len`, `is_empty`), giải phóng bộ nhớ (`impl<T> Drop`), hay duyệt theo cấu trúc (`height`, `in_order_walk`, `fold_in_order`) đều hoạt động được cho **mọi kiểu `T` bất kỳ**, đồng thời giúp người dùng đọc định nghĩa struct sạch sẽ hơn nhiều. Ràng buộc `T: Ord` chỉ cần đặt tại khối `impl<T: Ord> BinarySearchTree<T>` chứa các phép toán so sánh khóa (`insert`, `get`, `remove`, `range`, `is_valid_bst`).
3. **Quy ước đo chiều cao cây (*Height* vs *Depth*)**: Trong khoa học máy tính tồn tại hai quy ước chiều cao lệch nhau 1 đơn vị (tính theo số *cạnh* hay số *nút*). Để nhất quán tuyệt đối trong toàn bộ giáo trình và khớp với `code/ch29/src/main.rs`:
   - **Độ sâu (*Depth*)** của gốc là `0` (số cạnh đi từ gốc tới nút đó), hoặc khi nói tới độ sâu đệ quy khung gọi thì tầng gốc là `1`.
   - **Chiều cao (*Height*)** của cây là **số tầng nút tối đa từ gốc tới lá xa nhất**: cây rỗng có `height() == 0`, cây chỉ có 1 nút gốc duy nhất có `height() == 1`, cây nhị phân đầy 7 nút `[50, 30, 70, 20, 40, 60, 80]` có `height() == 3`, và cây suy biến gồm $N$ nút lệch một bên có `height() == N`.

---

### 2. Bất biến Toàn cục của BST, Chèn/Tìm kiếm & Vết Quyền Aquascope `[R W O]`

Một Cây nhị phân (*Binary Tree*) chỉ đòi hỏi mỗi nút có tối đa hai cây con `left` và `right`. Để trở thành **Cây nhị phân tìm kiếm (*Binary Search Tree — BST*)**, mọi nút $u$ trong cây bắt buộc phải thỏa mãn **Bất biến Thứ tự Toàn cục (*Global BST Invariant*)**:
- Mọi khóa $x$ nằm trong toàn bộ cây con bên trái của $u$ đều thỏa $x < u.\text{value}$.
- Mọi khóa $y$ nằm trong toàn bộ cây con bên phải của $u$ đều thỏa $y > u.\text{value}$.
- Trong bản cài đặt tập hợp khóa duy nhất (`BinarySearchTree<T>` của `ch29`), giá trị trùng lặp bị từ chối khi chèn (`insert` trả về `false`, tương đồng ngữ nghĩa `std::collections::BTreeSet::insert`).

Tại sao ta nhấn mạnh chữ **"Toàn cục"**? Rất nhiều lập trình viên mới khi viết hàm kiểm tra tính hợp lệ `is_valid_bst()` mắc phải một cái bẫy kinh điển: họ chỉ kiểm tra điều kiện cục bộ `node.left.value < node.value && node.value < node.right.value` tại mỗi nút. Xét ví dụ gốc là `20`, con trái là `10`, và con phải của `10` lại là `25`:
- Tại `10`: `25 > 10` (thỏa mãn điều kiện cục bộ!).
- Tại `20`: con trái trực tiếp là `10 < 20` (cũng thỏa mãn điều kiện cục bộ!).
- Nhưng `25` nằm bên trái của gốc `20` mà `25 > 20` — **bất biến BST đã bị phá vỡ hoàn toàn!**

Vì vậy, hàm `BinarySearchTree::is_valid_bst(&self)` trong `code/ch29/src/main.rs` bắt buộc phải **lan truyền cặp cận biên `(min_bound, max_bound)`** xuống dọc theo mọi đường đi: khi rẽ sang con trái của nút `node`, ta thu hẹp cận trên thành `Some(&node.value)`; khi rẽ sang con phải, ta nâng cận dưới thành `Some(&node.value)`. Một nút chỉ hợp lệ khi khóa của nó nằm nghiêm ngặt bên trong khoảng mở `(min_bound, max_bound)` và tổng số nút đếm được khớp đúng bằng `self.size`.

Bây giờ, hãy quan sát quá trình chèn (`insert`) và chỉnh sửa cây qua **lăng kính quyền truy cập Aquascope `[R W O]`** (*Read — Write — Own*) đã học ở [Chương 06](./chuong_06.md)–[Chương 07](./chuong_07.md) để hiểu cách trình kiểm tra mượn (*Borrow Checker*) lý luận trên con trỏ cây khả biến `&mut Option<Box<TreeNode<T>>>`:

```text
VẾT QUYỀN AQUASCOPE [R W O] KHI CHÈN & TÁCH MƯỢN TRÊN CÂY NHỊ PHÂN

[1] DUYỆT CON TRỎ KHẢ BIẾN KHÔNG CẦN ĐỆ QUY TRONG `insert(&mut self, value: T)`:
    let mut slot: &mut Option<Box<TreeNode<T>>> = &mut self.root;
    · Khi bước sang vòng lặp:
      `let ord = slot.as_ref().map(|node| value.cmp(&node.value));`
      └─► Mượn đọc tạm `&Option<...>` chỉ tồn tại trong biểu thức `.map(...)` rồi CHẤM DỨT NGAY!
          Giá trị trả về `Ordering` có kiểu `Copy`, KHÔNG giữ bất kỳ tham chiếu nào tới `slot`!
    · Nhờ NLL (Non-Lexical Lifetimes), `slot` lấy lại trọn quyền [ R W - ] ngay sau dấu chấm phẩy!
    · Khi rẽ trái: `if let Some(node) = slot { slot = &mut node.left; }`
      └─► Quyền [ R W - ] chuyển dịch (reborrow) xuống trường `node.left`,
          trong khi toàn bộ phần còn lại của cây tạm thời bị khóa mọi truy cập khác qua `self`.
    · Khi gặp `None`: `*slot = Some(Box::new(TreeNode::new(value)));` -> ghi trực tiếp vào ô nhớ đích!

[2] TÁCH MƯỢN HAI NHÁNH ĐỘC LẬP (DISJOINT STRUCT FIELD BORROWS):
    Cho `node: &mut TreeNode<T>`:
    let left_mut  = &mut node.left;   // mượn ghi phần trường `left`  [ R W - ]
    let right_mut = &mut node.right;  // mượn ghi phần trường `right` [ R W - ] -> ✅ HOÀN TOÀN HỢP LỆ!
    Lý do: Rust theo dõi quyền sở hữu tới TỪNG TRƯỜNG TÁCH BIỆT của struct;
          cây con trái và cây con phải không bao giờ giao nhau trên bộ nhớ Heap!

[3] MƯỢN CHIA SẺ KHÓA QUYỀN GHI (`E0502`):
    let found: Option<&i32> = tree.get(&50); // `tree` mất quyền [W], chỉ còn [R - -]
    tree.insert(60);                         // ❌ LỖI E0502! `insert` đòi `tree: [R W -]`
    println!("{found:?}");                   // nhưng `found` vẫn đang mượn vào Heap của `tree`!
```

Chú ý cơ chế tuyệt đẹp ở mục `[1]` của sơ đồ trên! Nếu bạn thử viết ngây thơ bằng `while let Some(node) = slot` rồi trong thân vòng lặp lại kiểm tra điều kiện và gán `slot = &mut node.left` hoặc rời vòng lặp để ghi `*slot = ...`, trình kiểm tra mượn hiện tại của `rustc` (trước khi Polonius hoàn thiện hoàn toàn) rất dễ từ chối vì `node` mượn `slot` xuyên qua ranh giới nhánh điều khiển. Kỹ thuật **`slot.as_ref().map(|node| value.cmp(&node.value))`** tách rạch ròi pha **đọc để quyết định hướng đi** (sinh ra một `Ordering` độc lập không mang lifetime) khỏi pha **tịnh tiến con trỏ khả biến `slot`** — vừa đạt `0%` khung ngăn xếp đệ quy (nên chèn `100.000` khóa tăng dần cũng không tràn ngăn xếp cuộc gọi), vừa giữ `0%` mã `unsafe` và không dùng bất kỳ lệnh `.unwrap()` nào!

Cũng nhờ cấu trúc thứ tự của BST, thao tác **truy vấn khoảng đóng `range(&low, &high)`** cắt tỉa toàn bộ các nhánh vô ích thay vì phải quét toàn cây $O(N)$:
- Chỉ rẽ xuống cây con trái nếu `&current.value > low` (nếu khóa hiện tại đã nhỏ hơn hoặc bằng `low`, toàn bộ cây con trái chắc chắn nhỏ hơn hẳn `low` nên ta vứt bỏ cả nửa cây đó ngay lập tức!).
- Thu thập `&current.value` nếu `low <= &current.value && &current.value <= high`.
- Chỉ rẽ xuống cây con phải nếu `&current.value < high` (nếu khóa hiện tại đã lớn hơn hoặc bằng `high`, toàn bộ cây con phải chắc chắn nằm ngoài biên trên!).
Nhờ hai nhát cắt tỉa này, độ phức tạp của `range` chỉ còn $O(h + K)$, trong đó $h$ là chiều cao cây và $K$ là số khóa thực sự rơi vào đoạn `[low, high]`.

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Hãy trả lời ba câu hỏi chẩn đoán kỹ thuật sau trước khi chuyển sang thuật toán xóa nút:

1. Trên máy tính `64-bit`, kích thước (`std::mem::size_of`) của `Option<Box<TreeNode<String>>>` trên Stack là bao nhiêu byte? Con số này có tăng thêm nếu `String` bên trong giữ một đoạn văn dài `1 MB` hay không?
2. Trong một hàm nhận `node: &mut TreeNode<i32>`, bạn viết hai dòng `let l = &mut node.left; let r = &mut node.right;`, sau đó dùng cả `l` và `r`. Trình biên dịch có báo lỗi `E0499` không? Còn nếu viết `let l = &mut node.left; node.touch();` (với `fn touch(&mut self)`) thì sao?
3. Xét cây nhị phân có gốc là `50`, con trái là `30`, con phải của `30` là `55`. Tại sao một hàm kiểm tra ngây thơ chỉ xét `left < root < right` tại mỗi nút lại báo cây này "hợp lệ", và đường đi tìm kiếm số `55` sẽ gặp lỗi gì?

- **Phân tích**:
  1. Kích thước trên Stack vẫn luôn đúng bằng **8 byte** (1 con trỏ `usize`), hoàn toàn độc lập với kiểu `T` hay độ dài dữ liệu trên Heap! `Option<Box<...>>` dùng Tối ưu hóa Khe trống (NPO) để mã hóa `None` thành `0x0`, còn toàn bộ `TreeNode<String>` nằm bên kia địa chỉ Heap.
  2. Hai dòng `let l = &mut node.left; let r = &mut node.right;` **biên dịch hoàn toàn hợp lệ** vì trình kiểm tra mượn hiểu `node.left` và `node.right` là hai trường cấu trúc tách biệt (*disjoint fields*), không thể trỏ trùng vùng nhớ của nhau. Ngược lại, gọi `node.touch()` đòi mượn `&mut *node` (toàn bộ struct, bao trùm cả `node.left`), xung đột trực tiếp với `l` đang còn hiệu lực nên bị chặn ngay bằng mã lỗi **`E0499`**.
  3. Tại nút `30`, `55 > 30` là đúng cục bộ; tại nút `50`, `30 < 50` cũng đúng cục bộ — nhưng toàn cục thì `55` vi phạm cận trên `50` truyền từ gốc xuống nhánh trái! Khi gọi `contains_key(&55)`, phép so sánh tại gốc thấy `55 > 50` nên rẽ sang cánh phải và trả về `false` dù `55` đang nằm lù lù bên cánh trái!
</details>

---

### 3. Thuật toán Xóa Ba Trường hợp (*Hibbard Deletion*) Không Dùng `Clone` hay `unsafe`

Nếu tìm kiếm và chèn vào BST chỉ đòi hỏi bước đi một chiều từ gốc xuống đáy, thì **xóa một khóa (`remove(&mut self, value: &T) -> Option<T>`)** mới là bài kiểm tra bản lĩnh thực sự đối với quyền sở hữu bộ nhớ. Trong C/C++, thao tác này nổi tiếng dễ sinh lỗi *dangling pointer* khi nối nhầm con trỏ cha-con hoặc *double free* nút kế nhiệm. Trong Rust, nhiều lập trình viên thường né tránh bằng cách đòi thêm ràng buộc `T: Clone` để sao chép giá trị thay vì di chuyển sở hữu thực sự.

Trong `code/ch29/src/main.rs`, phương thức `remove` giải quyết trọn vẹn thuật toán xóa kinh điển **Hibbard Deletion** chỉ với **ràng buộc tối thiểu `T: Ord` (không đòi hỏi `T: Clone`, không đòi hỏi `T: Copy`, `0% unsafe`)**, nhờ kết hợp bộ đôi `Option::take()` và `std::mem::replace()`.

Hãy theo dõi biến đổi con trỏ và quyền sở hữu `[R W O]` cho cả **ba trường hợp** khi đã định vị được liên kết mục tiêu `slot: &mut Option<Box<TreeNode<T>>>` chứa nút cần xóa `boxed`:

```text
MÔ PHỎNG XÓA HIBBARD TRÊN `slot: &mut Option<Box<TreeNode<T>>>` (0% CLONE, 0% UNSAFE)

[TRƯỜNG HỢP 1 — NÚT LÁ]: `left: None, right: None` (Ví dụ xóa 20 khỏi 30)
  Trước:  30.left ──► Some(Box { val: 20, L: None, R: None })
  Bước 1: `let boxed = slot.take()?;`   -> `30.left` thành `None`; `boxed` mang quyền [R W O]!
  Bước 2: `*slot = None; return boxed.value;` (Partial move `value` khỏi `Box`, giải phóng vỏ Box 20!)

[TRƯỜNG HỢP 2 — MỘT CON]: Chỉ có `left` HOẶC chỉ có `right` (Ví dụ xóa 30 chỉ còn con phải 40)
  Trước:  50.left ──► Some(Box { val: 30, L: None, R: Some(Box(40)) })
  Bước 1: `let mut boxed = slot.take()?;`
  Bước 2: `*slot = boxed.right.take();` -> Nối thẳng `50.left` trỏ tới `Box(40)`!
  Bước 3: Trả `boxed.value` (giá trị `30`) ra ngoài; vỏ Box rỗng của 30 được hủy ngay!

[TRƯỜNG HỢP 3 — HAI CON]: Có cả `left` VÀ `right` (Ví dụ xóa gốc 50 khỏi cây mẫu)
  Trước:          [50] ◄── `slot`
                 /    \
              [30]    [70]
             /   \    /   \
           [20] [40] [60] [80]
                       \
                       [65]  (Nút kế nhiệm 60 có thể có cây con PHẢI 65!)

  Bước 1: Nhấc `boxed` (= 50) ra khỏi `slot`: `let mut boxed = slot.take()?;`
  Bước 2: Tìm & RÚT HẲN nút nhỏ nhất của cây con phải (`take_min(&mut boxed.right)`):
          · Đi theo nhánh `.left` tới khi `node.left.is_none()` -> dừng tại nút `60`!
          · Nhấc `60` bằng `take()`, và ĐÔN cây con phải của `60` (`65`) lên thế chỗ vào `70.left`!
          · Kết quả: `70.left` = `Some(Box(65))`; `successor` = `Box(60)` mang quyền [R W O]!
  Bước 3: Tráo giá trị nguyên tử KHÔNG CẦN `Clone`:
          `let old_value = mem::replace(&mut boxed.value, successor.value);`
          · `boxed.value` nhận giá trị `60` (chuyển sở hữu từ `successor` vào `boxed`!).
          · `old_value` nhận giá trị `50` (để trả về cho người gọi!).
          · Nút vỏ `successor` (đã trống `value` và `left/right` đều `None`) bị giải phóng khỏi Heap.
  Bước 4: Đặt lại `*slot = Some(boxed);` -> Cây mới gốc là `60`, giữ nguyên 100% bất biến BST!
```

Hai chi tiết kỹ thuật tinh tế trong Trường hợp 2 và Trường hợp 3 giải thích vì sao Rust vượt trội C/C++ về độ an toàn cấu trúc:

1. **Di chuyển từng phần (*Partial Move*) hợp lệ trên `Box<TreeNode<T>>`**: Bạn có nhớ quy tắc ở [Chương 27](./chuong_27.md) rằng bình thường một struct có `impl Drop` (như `BinarySearchTree<T>`) sẽ chặn mọi thao tác rút một trường ra ngoài bằng lỗi **`E0509`**? Ở đây, ta đặt `impl Drop` trên `BinarySearchTree<T>`, chứ **không đặt `impl Drop` trên `TreeNode<T>`**! Hơn nữa, `Box<T>` là kiểu được trình biên dịch đánh dấu đặc biệt (`#[lang = "owned_box"]`) nên cho phép **giải cấu trúc một phần**: sau khi `boxed.left.take()` hoặc `boxed.right.take()` đã chuyển nhánh con về `*slot`, ta có thể trả thẳng `boxed.value` ra khỏi hàm mà trình biên dịch chỉ giải phóng phần vỏ Heap 24 byte của `Box` chứ **không gọi `Drop` lên `boxed.value` thêm lần nào nữa**!
2. **Trường hợp biên nút kế nhiệm là con phải trực tiếp (`right.left == None`)**: Một lỗi lập trình kinh điển khi viết xóa 2 con là giả định nút kế nhiệm *luôn* nằm ở con trái của một nút nào đó bên phải (`parent.left`). Thế nhưng nếu nút cần xóa là `30` có con phải là `40`, và `40` lại có `left: None, right: Some(45)`, thì **bản thân `40` chính là nút nhỏ nhất của nhánh phải** — liên kết cần đôn `45` lên chính là `boxed.right`, chứ không phải trường `.left` của một nút trung gian! Bằng cách cho hàm `take_min` nhận tham số `mut slot: &mut Option<Box<TreeNode<T>>>` khởi đầu ngay tại `&mut boxed.right`, vòng lặp `while` sẽ thực hiện `0` lượt nếu `right.left.is_none()`, rút chính `40` ra bằng `slot.take()`, và gắn `45` trực tiếp vào `boxed.right` trong một dòng `*slot = min_node.right.take()` duy nhất — xử lý đồng nhất cả trường hợp sát gốc lẫn trường hợp nằm sâu hàng chục tầng!

Cũng cần ghi nhận một sự thật toán học nổi tiếng về thuật toán xóa Hibbard: nếu bạn thực hiện hàng triệu chu kỳ **chèn ngẫu nhiên xen kẽ xóa bằng nút kế nhiệm bên phải** trên một cây BST thô không cân bằng, sự bất đối xứng khi luôn ưu tiên rút nút ở nhánh phải sẽ dần dần đẩy chiều cao cây từ $O(\log N)$ lệch lên khoảng $\Theta(\sqrt{N})$! Đó là thêm một lý do thực tiễn khiến các hệ thống sản xuất chuyển sang dùng cây tự cân bằng (AVL, Red-Black) hoặc `BTreeMap`.

---

### 4. Bốn Phép duyệt Cây, Thời gian sống (`'a`) & Bộ lặp Lười (`BstIter<'a, T>`)

Tùy thuộc mục tiêu bài toán — cần lấy danh sách có thứ tự, sao chép hình dạng cây, thu hồi bộ nhớ từ dưới lên hay quét theo khoảng cách từ gốc — ta có bốn chiến lược duyệt cây chuẩn mực:

| Phép duyệt | Thứ tự thăm | Cấu trúc phụ trợ | Ứng dụng điển hình trong kỹ nghệ hệ thống |
|---|---|---|---|
| **Tiền thứ tự (*Pre-order*)** | **Gốc $\rightarrow$ Trái $\rightarrow$ Phải** | Call Stack hoặc `Vec` | Lưu trữ/tuần tự hóa hình dạng cây ra đĩa (*serialize*), tạo bản sao chính xác cấu trúc cây, in biểu thức tiền tố (S-expression), tạo đường dẫn tệp từ gốc thư mục xuống lá. |
| **Trung thứ tự (*In-order*)** | **Trái $\rightarrow$ Gốc $\rightarrow$ Phải** | Call Stack hoặc `Vec` | Trên **BST**, luôn xuất dãy khóa **tăng dần ngặt** (chứng minh bằng quy nạp cấu trúc); xuất biểu thức trung tố (*infix*) của cây AST. |
| **Hậu thứ tự (*Post-order*)** | **Trái $\rightarrow$ Phải $\rightarrow$ Gốc** | Call Stack hoặc `Vec` | Tính tổng dung lượng thư mục (phải cộng xong toàn bộ thư mục con mới tính được thư mục cha), sinh mã **RPN** (*Reverse Polish Notation*) cho máy ảo ngăn xếp ([Chương 28](./chuong_28.md)), giải phóng bộ nhớ từ lá lên gốc. |
| **Theo tầng (*Level-order / BFS*)** | **Tầng $1 \rightarrow 2 \rightarrow 3 \dots$** | Hàng đợi `VecDeque` | Tính chiều cao cây lặp an toàn Stack, tìm nút gần gốc nhất, hiển thị sơ đồ phân cấp theo từng cấp độ. |

#### Giải mã quy tắc vòng đời `'a` trong hàm duyệt đệ quy thu thập tham chiếu

Khi viết hàm duyệt cây đệ quy thu thập mảng tham chiếu `Vec<&T>` trong Rust, có một lỗi vòng đời cực kỳ phổ biến khiến rất nhiều người bối rối khi mới đọc thông báo của `rustc`:

```rust,ignore
// ❌ ĐOẠN MÃ BỊ TRÌNH BIÊN DỊCH CHẶN: "lifetime may not live long enough"
pub fn collect_broken<T>(node: &Option<Box<TreeNode<T>>>, out: &mut Vec<&T>) {
    if let Some(current) = node {
        collect_broken(&current.left, out);
        out.push(&current.value); // <-- LỖI! Không khớp vòng đời '1 và '2!
        collect_broken(&current.right, out);
    }
}
```

Tại sao đoạn mã nhìn hoàn toàn tự nhiên này lại bị `rustc` từ chối? Hãy áp dụng **quy tắc suy luận ngầm vòng đời (*Lifetime Elision Rules*)** từ [Chương 08](./chuong_08.md):
1. Khi hàm có **hai tham số tham chiếu** mà không ghi nhãn `'a`, trình biên dịch mặc định gán cho chúng hai vòng đời ẩn hoàn toàn độc lập: `node: &'1 Option<...>` và `out: &mut Vec<&'2 T>` (thậm chí cụ thể là `&'3 mut Vec<&'2 T>`).
2. Vì `out` là **tham chiếu khả biến** trỏ tới `Vec<&'2 T>`, trong lý thuyết hệ thống kiểu (*Type Theory*), kiểu `&mut T` là **bất biến (*invariant*)** đối với kiểu phần tử bên trong nó (`&'2 T`). Điều đó nghĩa là bạn **không được phép** tự ý thu hẹp hay mở rộng `'1` sang `'2` nếu hai vòng đời đó không được ràng buộc với nhau (`'1: '2`), bởi vì kẻ gọi có thể truyền một `out` tồn tại lâu hơn cả cái cây `node`, để rồi sau khi cây bị hủy, `out` vẫn giữ những con trỏ lơ lửng trỏ vào nút đã chết!
3. Cách sửa chuẩn mực trong `code/ch29/src/main.rs` là gắn **cùng một nhãn vòng đời `'a`** lên cả cây đầu vào lẫn các phần tử bên trong vector đầu ra:

```rust
fn collect_in_order<'a, T>(node: &'a Option<Box<TreeNode<T>>>, out: &mut Vec<&'a T>) {
    if let Some(current) = node {
        collect_in_order(&current.left, out);
        out.push(&current.value);
        collect_in_order(&current.right, out);
    }
}
```

Bằng một nhãn `'a` duy nhất, bạn ký với trình biên dịch bản hợp đồng rõ ràng: *"Mọi tham chiếu `&'a T` được đẩy vào `out` đều sống tối đa bằng chính cây `node` đầu vào — và chừng nào `out` còn giữ chúng, người gọi không được phép sửa hoặc hủy cây!"*

#### Từ Duyệt Háo hức (`Vec<&T>`) sang Bộ lặp Lười biếng (`BstIter<'a, T>`)

Phương thức `in_order_walk(&self) -> Vec<&T>` rất trực quan, nhưng nó có hai nhược điểm trong hệ thống lớn:
1. Nếu cây chứa `1.000.000` khóa và bạn chỉ muốn lấy `3` khóa nhỏ nhất (`take(3)`), `in_order_walk()` vẫn phải duyệt hết toàn cây và cấp phát một `Vec` chứa đủ `1.000.000` con trỏ (`8 MB` trên Heap!).
2. Nếu cây bị suy biến sâu `100.000` tầng, hàm đệ quy `collect_in_order` sẽ mở `100.000` khung ngăn xếp và gây **Stack Overflow**!

Giải pháp chuẩn mực của Rust 2024 là cài đặt **`BstIter<'a, T>`** (`tree.iter()` và `IntoIterator for &'a BinarySearchTree<T>`). Thay vì đệ quy ẩn trên Call Stack hay cấp phát `Vec<&T>` cho toàn bộ `N` nút, `BstIter` mô phỏng lại chính xác hành trình đi xuống nhánh trái bằng một **ngăn xếp con trỏ mượn tường minh `stack: Vec<&'a TreeNode<T>>`** chỉ giữ tối đa $O(h)$ phần tử:
- Khi khởi tạo `iter()`, hàm `push_left_spine` trượt dọc theo mép trái từ gốc xuống nút nhỏ nhất, đẩy các nút đi qua vào `stack`.
- Mỗi lần gọi `.next()`: rút nút trên đỉnh `stack.pop()`, đẩy dọc mép trái của cây con phải (`node.right`) vào `stack`, rồi trả về `Some(&node.value)`.
- Nhờ **đánh giá lười biếng (*lazy evaluation*, [Chương 16](./chuong_16.md))**, `tree.iter().take(3)` chỉ chạy đúng 3 bước, tiêu tốn đúng $O(h)$ con trỏ tạm trên Heap và không bao giờ đụng tới khung ngăn xếp đệ quy!

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Hãy kiểm tra mức độ thông hiểu của bạn về các phép duyệt cây và vòng đời tham chiếu:

1. Nếu bạn muốn xuất dữ liệu của một `BinarySearchTree<i32>` ra tệp tin để ngày mai đọc lại và **tái dựng nguyên vẹn 100% đúng hình dạng cấu trúc cây ban đầu** (không chỉ tập hợp phần tử mà cả vị trí cha-con từng nhánh), bạn nên ghi ra theo thứ tự **In-order** hay **Pre-order**? Tại sao?
2. Xét `BstIter<'a, T>` với ngăn xếp `stack: Vec<&'a TreeNode<T>>`. Nếu cây cân bằng hoàn hảo chứa $N = 1.048.575$ ($2^{20} - 1$) nút, kích thước tối đa của `stack` trong suốt quá trình duyệt toàn cây là bao nhiêu con trỏ (tương ứng bao nhiêu byte trên Heap ở hệ 64-bit)?
3. Tại sao trong `BinarySearchTree<T>`, chữ ký `pub fn in_order_walk(&self) -> Vec<&T>` lại **không cần** viết rõ `'a`, trong khi hàm phụ trợ nội bộ `fn collect_in_order<'a>(node: &'a Option<...>, out: &mut Vec<&'a T>)` thì **bắt buộc** phải viết rõ `'a`?

- **Phân tích**:
  1. Bắt buộc phải dùng **Pre-order** (hoặc Level-order)! Nếu bạn lưu In-order `[20, 30, 40, 50, 60, 70, 80]` rồi đọc lại từ đầu để `insert`, cây sẽ suy biến thành một chuỗi lệch phải chiều cao 7 thay vì cây cân bằng ban đầu. Ngược lại, ghi theo **Pre-order** `[50, 30, 20, 40, 70, 60, 80]` luôn đặt **nút gốc lên đầu tiên** trước toàn bộ hai cây con; khi đọc lại và gọi `insert()` lần lượt đúng dãy đó, cây tái dựng lại 100% y hệt cấu trúc gốc (thậm chí không cần đánh dấu `None` cho BST nếu không trùng khóa!).
  2. Chiều cao cây cân bằng $2^{20} - 1$ nút là $h = 20$. Tại mọi thời điểm, `stack` chỉ chứa đường đi từ gốc tới một nút và tối đa các nút chưa thăm trên nhánh trái, nên độ dài `stack` bị chặn chặt bởi $h = 20$ con trỏ, tức chỉ **`20 * 8 = 160 bytes`** — so với `8 MB` nếu gom toàn bộ `Vec<&T>`!
  3. Theo quy tắc Lifetime Elision thứ ba của Rust: khi phương thức có tham số `&self`, trình biên dịch **tự động gán vòng đời của `&self` cho kiểu trả về `Vec<&'_ T>`** vì chỉ có một nguồn mượn duy nhất đi ra kết quả. Trái lại, hàm tự do `collect_in_order` trả về `()` và đẩy tham chiếu vào bên trong một **tham chiếu khả biến `&mut Vec<...>`** (tham số thứ hai), nên `rustc` không thể tự suy diễn `'1` và `'2` là một — buộc ta phải hợp nhất bằng `'a`.
</details>

---

### 5. Phép Gấp Cây (`fold` Catamorphism) & Cây Ngoài BST (`ExprNode`, `FsEntry`)

Ở [Chương 16](./chuong_16.md), bạn đã thấy `Iterator::fold` cô đặc một luồng dữ liệu tuyến tính thành một giá trị duy nhất. Trong thế giới lập trình hàm ([Chương 18](./chuong_18.md) và [Chương 19](./chuong_19.md)), ý tưởng "gấp" tổng quát hơn thế rất nhiều: **bất kỳ cấu trúc dữ liệu đại số đệ quy nào đều có phép gấp (*Catamorphism*) tương ứng**, và cây là đại diện kinh điển của lớp trừu tượng **Foldable**.

Trong `code/ch29/src/main.rs`, `TreeNode<T>` cung cấp cả `fold_in_order` lẫn `fold_post_order`:

```rust
impl<T> TreeNode<T> {
    pub fn fold_in_order<A, F>(&self, init: A, f: &mut F) -> A
    where
        F: FnMut(A, &T) -> A,
    {
        let mut acc = init;
        if let Some(left) = &self.left {
            acc = left.fold_in_order(acc, f);
        }
        acc = f(acc, &self.value);
        if let Some(right) = &self.right {
            acc = right.fold_in_order(acc, f);
        }
        acc
    }
}
```

Hãy để ý hai cải tiến quan trọng của chữ ký trên so với kiểu nhập môn:
1. **Truyền `&T` thay vì đòi `T: Copy`**: Nếu closure nhận `(A, T)`, bạn sẽ bất lực không thể gấp một cây `BinarySearchTree<String>` hoặc `BinarySearchTree<Order>` nếu không nhân bản toàn bộ dữ liệu. Nhận `(A, &T)` giúp `fold` áp dụng được cho **mọi kiểu `T` không `Copy`, không `Clone`** với `0` byte sao chép.
2. **Dùng `&mut F` với `FnMut`**: Truyền một tham chiếu khả biến `&mut F` vào các lời gọi đệ quy cho phép cùng một biến `closure` đi xuyên qua cả nhánh trái lẫn nhánh phải mà không đòi `F: Copy` hay làm bùng nổ kích thước mã sinh (*monomorphization recursion limit*) — nếu viết `f: impl FnMut(...)` truyền theo giá trị, lời gọi đệ quy sẽ gặp lỗi biên dịch truyền kiểu vô tận khi bao đóng `&mut f` tự bọc nhiều lớp!

Từ một hàm `fold` duy nhất, hàng loạt phép tính vốn phải viết rời rạc nay tự sinh ra chỉ trong một dòng: tính tổng (`|a, &x| a + x`), đếm nút (`|a, _| a + 1`), nối chuỗi CSV tăng dần (`|mut s, x| { ... }`), hay kiểm tra vị từ toàn cục (`all`/`any`).

#### Cây không chỉ có BST: Cây Cú pháp Trừu tượng (`ExprNode`) & Hệ thống Tệp (`FsEntry`)

Rất nhiều kỹ sư nhầm tưởng "Cây trong lập trình = BST". Thực tế trong trình biên dịch `rustc`, trình duyệt web, và hệ điều hành, phần lớn cấu trúc cây là **Cây biểu thức (*AST*)** hoặc **Cây phân nhánh tùy ý (*N-ary / Rose Tree*)** không sắp thứ tự khóa:

1. **Cây cú pháp biểu thức (`ExprNode` trong `code/ch29/src/main.rs`)**:
   Biểu thức `((10 + 5) * (8 - 2))` được phân tích thành một cây nhị phân nơi lá là các hằng số `Literal(i64)` còn nút trong là phép toán `Binary { op, left, right }`. Điểm kỳ diệu là **ba phép duyệt kinh điển tương ứng trực tiếp với ba ký pháp toán học nổi tiếng**:
   - **Pre-order** $\rightarrow$ `(* (+ 10 5) (- 8 2))` (Ký pháp Ba Lan tiền tố / Lisp S-expression).
   - **In-order** $\rightarrow$ `((10 + 5) * (8 - 2))` (Ký pháp trung tố quen thuộc với con người).
   - **Post-order** $\rightarrow$ `["10", "5", "+", "8", "2", "-", "*"]` (Ký pháp Nghịch đảo Ba Lan **RPN** chạy thẳng trên máy ảo ngăn xếp ở [Chương 28](./chuong_28.md)!).
   Đồng thời, phương thức `ExprNode::eval(&self, max_depth: usize)` chứng minh cách viết **đệ quy an toàn trong sản xuất**: luôn truyền biến đếm `depth` tăng dần qua từng tầng và chặn cứng bằng `if depth > max_depth { return Err(ExprError::DepthExceeded { max_depth }); }`, kết hợp `checked_add`/`sub`/`mul`/`div` để biến cả lỗ hổng tràn ngăn xếp lẫn tràn số nguyên hay chia cho `0` thành kiểu lỗi `Result` tường minh!
2. **Cây thư mục hệ thống tệp (`FsEntry`)**:
   Mỗi thư mục `Dir { name, children: Vec<FsEntry> }` chứa số lượng nhánh con tùy ý (không cố định 2 con như cây nhị phân!). Để tính tổng dung lượng thư mục `total_bytes(&self)`, ta **bắt buộc phải duyệt Hậu thứ tự**: cộng dồn dung lượng mọi tệp và thư mục con xong rồi mới trả tổng về cho thư mục cha. Ngược lại, để tìm danh sách đường dẫn đầy đủ `"learn-rs/src/main.rs"` theo phần mở rộng `.rs`, ta **bắt buộc phải duyệt Tiền thứ tự**: truyền chuỗi tiền tố `prefix` từ cha xuống con trước khi thăm lá!

---

### 6. Cây Suy biến, Quả bom Ngăn xếp khi `Drop`, Phần cứng Cache & Cầu nối tới `BTreeMap`

Bây giờ hãy đối diện với bóng tối nguy hiểm nhất của Cây nhị phân tìm kiếm thô — nơi kiến thức về phần cứng CPU và ngăn xếp hệ điều hành quyết định sự sống còn của một dịch vụ thật.

#### Hiện tượng Cây Suy biến & Quả bom Tràn Ngăn xếp từ `Drop` Mặc định

Giả sử bạn nạp dãy khóa tăng dần `[0, 1, 2, ..., 99_999]` vào một `BinarySearchTree<i32>`. Do mọi khóa mới đều lớn hơn tất cả khóa trước đó, mỗi bước `insert` luôn rẽ sang nhánh `.right`. Chiếc cây mất hoàn toàn cấu trúc tán rộng và thoái hóa thành **một chuỗi lệch phải dài đúng `100.000` tầng** ($h = N$).

Điều gì xảy ra nếu bạn tin tưởng dùng **`#[derive]` hoặc cơ chế `Drop` mặc định do trình biên dịch sinh ra** trên một cây lệch 100.000 tầng khi biến `tree` ra khỏi phạm vi sống?

```text
TRÀN NGĂN XẾP KHI `Drop` MẶC ĐỊNH VS `impl Drop` TUẦN TỰ TRONG `code/ch29/src/main.rs`

[A] `Drop` ĐỆ QUY MẶC ĐỊNH CỦA TRÌNH BIÊN DỊCH (N = 100.000 NÚT LỆCH PHẢI -> SẬP TIẾN TRÌNH!):
    Stack luồng (giới hạn OS thường chỉ 2 MiB - 8 MiB):
    ┌──────────────────────────────────────────────────────────┐
    │ Frame #1: drop_in_place(TreeNode #0)                     │ ~96 bytes
    │   └─► Frame #2: drop_in_place(TreeNode #1)               │ ~96 bytes
    │         └─► Frame #3: drop_in_place(TreeNode #2)         │ ~96 bytes
    │               ...                                        │
    │               └─► Frame #80.000 ──► CHẠM GUARD PAGE!     │ ──► STACK OVERFLOW (SIGSEGV)!
    └──────────────────────────────────────────────────────────┘
    (Chú ý: Không thể áp dụng TCO — Tail Call Optimization — bởi vì `Box` BẮT BUỘC phải
     gọi `dealloc(ptr_cha)` SAU KHI lời gọi đệ quy `drop(node.right)` quay trở về!)

[B] `impl Drop` BẰNG NGĂN XẾP HEAP TƯỜNG MINH TRONG `ch29` (O(1) CALL STACK CHO MỌI N!):
    fn dismantle_iteratively<T>(root: Option<Box<TreeNode<T>>>) {
        let Some(first) = root else { return; };
        let mut stack = vec![first];
        while let Some(mut node) = stack.pop() {
            if let Some(left) = node.left.take() { stack.push(left); }
            if let Some(right) = node.right.take() { stack.push(right); }
            // Hết khối lặp: cả `left` lẫn `right` đều là `None`!
            // `node` bị hủy TẠI ĐÂY -> CHỈ TỐN ĐÚNG 1 KHUNG STACK DUY NHẤT!
        }
    }
```

Bí mật ở phần `[B]` nối trực tiếp với kỹ thuật hủy lặp ở [Chương 27](./chuong_27.md), nhưng được nâng cấp lên xử lý **hai nhánh con** (`left` và `right`) bằng một `Vec<Box<TreeNode<T>>>` trên Heap:
- Ta dùng `self.root.take()` để nhấc quyền sở hữu gốc cây ra khỏi `self`.
- Trong mỗi vòng lặp `while let Some(mut node) = stack.pop()`, ta dùng `.take()` để cắt cả `node.left` và `node.right` đẩy lên `stack` (nếu là `Some`).
- Khi `node` kết thúc phạm vi sống ở dấu ngoặc nhọn đóng `}`, trình biên dịch thấy cả hai trường `left` và `right` của nó đều là `None` nên **không phát sinh bất kỳ lời gọi đệ quy nào nữa**, giải phóng ngay khối nhớ 24 byte của `node` tại chỗ!
- Nhờ thế, dù cây có suy biến dài `100.000` hay `1.000.000` nút (đã kiểm chứng qua bài test `sorted_insert_degenerates_and_deep_chain_drop_never_overflows_stack` trong `code/ch29/src/main.rs`), hàm `Drop` và `clear()` luôn giữ mức tiêu thụ **ngăn xếp cuộc gọi cố định $O(1)$**! Tương tự, các phương thức đọc `height()`, `in_order_iterative()`, `iter()`, và `is_valid_bst()` trong crate `ch29` đều chuyển sang vòng lặp dùng `Vec` hoặc `VecDeque` trên Heap để miễn nhiễm hoàn toàn trước dữ liệu đầu vào cực đoan.

#### Thực tế Phần cứng CPU: Vì sao `std::collections::BTreeMap` đánh bại BST Con trỏ?

Ngay cả khi cây BST của bạn cân bằng hoàn hảo (chẳng hạn dựng bằng `BinarySearchTree::from_sorted_slice()` cho cây chiều cao tối thiểu $\lceil \log_2(N+1) \rceil$, hoặc dùng các cấu trúc tự cân bằng như cây **AVL** và cây **Đỏ-Đen *Red-Black Tree*** trong C++ `std::map`), BST nhị phân vẫn vấp phải một rào cản vật lý tàn khốc trên phần cứng CPU hiện đại: **Trượt bộ nhớ đệm (*CPU Cache Miss*) do rượt đuổi con trỏ (*Pointer Chasing*)**!

Hãy tưởng tượng một cây BST cân bằng chứa `1.000.000` phần tử (`height` $\approx 20$). Mỗi `TreeNode<i32>` chỉ nặng 24 byte, nhưng lại được cấp phát rời rạc ở một địa chỉ Heap khác nhau qua trình cấp phát hệ thống (*allocator*). Trên một dòng bộ nhớ đệm L1/L2 rộng **64 byte**, mỗi lần CPU nhảy theo `node.left` hoặc `node.right` sang một địa chỉ ngẫu nhiên trên RAM chính, CPU phải chờ khoảng **60 đến 100 nano-giây** chỉ để nạp một nút đơn độc chứa **duy nhất 1 khóa**! Hơn thế nữa, phần lớn của 64 byte vừa nạp về bị bỏ phí hoặc lẫn thông tin của các vùng Heap không liên quan, cộng thêm chi phí siêu dữ liệu cấp phát (*allocator header*) cho 1.000.000 khối `Box` nhỏ lẻ.

Đây chính là lý do thư viện chuẩn Rust **không cung cấp `BinarySearchTree` công khai**, mà chọn **`std::collections::BTreeMap` và `BTreeSet`** làm cấu trúc từ điển có thứ tự chuẩn mực:
- Thay vì mỗi nút chỉ chứa **1 khóa** và **2 con trỏ**, mỗi nút bên trong `BTreeMap` của Rust là một khối mảng liền kề chứa tới **11 khóa và 12 con trỏ con** (bậc $B = 6$, vừa vặn tối ưu cho kích thước dòng cache CPU!).
- Một phép nạp cache line lúc này mang về hàng loạt khóa nằm sát cạnh nhau trên RAM, cho phép CPU so sánh tìm kiếm nhị phân hoặc tuyến tính ngay trên thanh ghi L1 siêu nhanh, đồng thời giảm chiều cao cây từ `20` tầng xuống chỉ còn khoảng `6` tầng (giảm gấp 3 lần số lần nhảy con trỏ xuyên RAM!) và giảm số lượt gọi trình cấp phát Heap tới gần **10 lần**!
- Về mặt bất biến cân bằng, B-Tree không cho phép cây suy biến vì nó lớn lên bằng cách **tách nút đầy và đẩy khóa giữa lên trên**, giữ mọi nút lá ở cùng một độ sâu tuyệt đối — cơ chế bạn sẽ mổ xẻ tận gốc ở tầng lưu trữ đĩa cứng trong [Chương 33](./chuong_33.md).

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Hãy trả lời ba câu hỏi tổng hợp kiến trúc dưới đây:

1. Tại sao trình biên dịch Rust không thể tự áp dụng Tối ưu hóa Gọi Đuôi (*Tail Call Optimization — TCO*) cho hàm `Drop` đệ quy mặc định của `struct TreeNode<T>`?
2. Khi bạn đã có sẵn một mảng 1.000.000 phần tử đã sắp xếp tăng dần trong bộ nhớ và chỉ cần tra cứu tĩnh (không thêm/xóa nữa), phương án nào nhanh hơn và ít tốn RAM nhất: (a) gọi `insert` từng phần tử vào `BinarySearchTree`, (b) gọi `BinarySearchTree::from_sorted_slice`, hay (c) giữ nguyên `Vec<T>` và dùng `slice.binary_search()`?
3. Trong `ExprNode::eval(&self, max_depth: usize)`, tại sao việc kiểm tra độ sâu `depth > max_depth` trước khi đệ quy sang `left` và `right` lại an toàn hơn hẳn việc để hàm đệ quy tự chạy hết rồi mới bắt lỗi?

- **Phân tích**:
  1. Một lời gọi hàm chỉ được coi là gọi đuôi (*tail call*) khi đó là **thao tác cuối cùng tuyệt đối** của hàm hiện tại. Trong hàm hủy `Drop` của `Box<TreeNode<T>>`, trình biên dịch buộc phải: (1) gọi đệ quy `drop_in_place` lên `left`, (2) gọi đệ quy `drop_in_place` lên `right`, và **(3) CUỐI CÙNG mới gọi hàm giải phóng bộ nhớ `dealloc` trả khối Heap của chính nút cha về allocator**! Vì còn bước `dealloc` đứng sau, không có lời gọi đệ quy nào nằm ở vị trí đuôi — mọi khung ngăn xếp buộc phải nằm chờ cho tới khi toàn bộ cây con kết thúc.
  2. Phương án **(c) giữ nguyên `Vec<T>` liền kề và gọi `.binary_search()`** (đã học ở [Chương 26](./chuong_26.md)) thắng tuyệt đối! Nó tốn `0` byte con trỏ `left`/`right`, `0` chi phí cấp phát từng nút rời, giữ `100%` dữ liệu liên tục trên dòng bộ nhớ đệm L1/L2 và đạt $O(\log N)$ thực tế nhanh hơn BST con trỏ hàng chục lần. Nếu cần vừa thêm/xóa động vừa giữ thứ tự, chọn `BTreeMap`/`BTreeSet`. `from_sorted_slice` (`O(N)` dựng cây cân bằng) đứng thứ hai và vượt xa phương án (a) vốn biến thành `O(N^2)` thảm họa!
  3. Tràn ngăn xếp (*Stack Overflow*) trong Rust **không kích hoạt cơ chế bắt lỗi `Result` hay `catch_unwind` một cách đáng tin cậy**: khi con trỏ ngăn xếp vượt quá giới hạn vùng stack và chạm vào *guard page* phần cứng, nhân hệ điều hành bắn thẳng tín hiệu lỗi bộ nhớ chết tiến trình ngay lập tức. Giới hạn `max_depth` chủ động chặn trước khi chạm ngưỡng đó và biến sự cố sập dịch vụ thành lỗi `Err(ExprError::DepthExceeded)` hoàn toàn kiểm soát được.
</details>

---

## Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (Cross-Language & Effective Rust)

Bảng dưới đây đối chiếu cách thiết kế cây phân cấp và BST trong **Rust 2024** với hai nhóm ngôn ngữ công nghiệp phổ biến để thấy rõ sự đánh đổi giữa kiểm soát phần cứng, chi phí bộ nhớ và bảo chứng an toàn:

| Tiêu chí kỹ thuật | `C / C++` | `Python / JS / Go` | `Rust 2024` |
|---|---|---|---|
| **Biểu diễn liên kết nút cây** | Con trỏ thô `Node* left, *right` (`8B`), dễ quên khởi tạo `NULL` | Con trỏ tham chiếu đối tượng + GC header (tốn thêm `16–48B`/nút, phân tán Heap) | **`Option<Box<TreeNode<T>>>`** đúng **`8B`** nhờ NPO (`0x0` = `None`), bắt buộc khớp mẫu an toàn |
| **An toàn khi xóa nút 2 con (*Hibbard Deletion*)** | Tự đổi con trỏ và gọi `free()` thủ công; dễ sót nhánh gây *UAF* / *Double Free* | GC dọn nút mồ côi an toàn nhưng phụ thuộc tạm dừng quét rác (*GC pause*) | **`Option::take()` + `std::mem::replace`**: chuyển sở hữu `0% clone`, `0% unsafe`, 0 rò rỉ |
| **Hủy cây suy biến 100.000+ tầng** | Hàm hủy đệ quy / `delete` đệ quy gây **Stack Overflow** tức thì | Python đụng `RecursionError` ở ~1000 tầng; Go tự mở rộng *segmented/contiguous stack* | Mặc định cũng đệ quy; giải quyết dứt điểm bằng **`impl Drop` dùng `Vec` lặp trên Heap** ($O(1)$ call stack) |
| **Quyền tham chiếu khi sửa cây trong khi duyệt** | Cho phép giữ `const T&` trỏ vào nút rồi gọi `erase()` làm lơ lửng âm thầm (*UB*) | Tham chiếu giữ đối tượng sống qua GC, nhưng dễ gặp lỗi logic trạng thái cũ | **Chặn lỗi `E0502` lúc biên dịch**: không thể giữ `&T` từ `get()` xuyên qua `insert()`/`remove()` |
| **Cây tìm kiếm chuẩn của hệ sinh thái** | `std::map` / `std::set` (thường cài bằng **Red-Black Tree** — tốn `3` con trỏ/nút) | Không có sẵn trong stdlib (`dict`/`Map` là Hash Table; Go có `slices`, thiếu `BTree`) | **`std::collections::BTreeMap` / `BTreeSet`** (B-Tree thân thiện L1 cache, không suy biến) |

### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Gắn ràng buộc `: Ord` thẳng lên định nghĩa `struct BinarySearchTree<T: Ord>`**:
   - ❌ **Đối mẫu**: Khai báo `pub struct BinarySearchTree<T: Ord>` khiến ngay cả `new()`, `len()`, `is_empty()` và đặc biệt là `impl<T: Ord> Drop` bị ép ràng buộc không cần thiết.
   - ✅ **Chuẩn mực**: Để `pub struct BinarySearchTree<T>` tự do, chỉ đặt `impl<T: Ord> BinarySearchTree<T>` cho các phương thức cần so sánh thứ tự khóa (chúng ta vẫn giữ nguyên quy ước này trong `code/ch29/src/main.rs`).
2. **Dùng `Drop` mặc định hoặc duyệt đệ quy không giới hạn cho dữ liệu ngoài**:
   - ❌ **Đối mẫu**: Tự sinh `#[derive]` hoặc bỏ qua `impl Drop` cho cây động, rồi dùng đệ quy trần không giới hạn độ sâu khi phân tích AST hay nạp chuỗi dữ liệu từ người dùng, tạo kẽ hở sập tiến trình vì Stack Overflow.
   - ✅ **Chuẩn mực**: Luôn viết `impl<T> Drop` theo vòng lặp `Vec + .take()` để hủy cây $O(1)$ khung ngăn xếp, dùng `Vec`/`VecDeque` lặp (`iter()`, `in_order_iterative()`, `height()`) cho dữ liệu có nguy cơ suy biến, hoặc kiểm soát chặt bằng tham số `max_depth` như `ExprNode::eval()`.
3. **Bọc mọi nút cây trong `Rc<RefCell<TreeNode<T>>>` theo thói quen**:
   - ❌ **Đối mẫu**: Mang tư duy Python/Java sang Rust bằng cách bọc mọi cây đơn giản vào `Rc<RefCell<...>>`, gánh thêm chi phí bộ đếm tham chiếu, khóa kiểm tra mượn lúc chạy (`BorrowError`), nguy cơ `Rc` vòng lặp rò rỉ RAM và mất tính chất `Send`/`Sync`.
   - ✅ **Chuẩn mực**: Dùng **`Option<Box<TreeNode<T>>>`** cho mọi cây sở hữu từ trên xuống dưới (nhanh hơn, $8$ byte con trỏ, tự động `Send + Sync` khi `T: Send + Sync`). Chỉ dùng `Rc`/`Weak` khi thiết kế thực sự cần chia sẻ nhánh hoặc liên kết ngược lên cha.
4. **Ép ràng buộc `T: Clone` trong hàm xóa hoặc tái cân bằng cây**:
   - ❌ **Đối mẫu**: Khi xóa nút 2 con, viết `node.value = successor.value.clone()` làm mất khả năng dùng cây với kiểu chỉ cho phép di chuyển (*move-only*) hoặc tốn cấp phát Heap lặp lại với `String`/`Vec`.
   - ✅ **Chuẩn mực**: Rút sở hữu nút kế nhiệm bằng `Option::take()` và hoán đổi bằng `std::mem::replace(&mut node.value, successor.value)` — chi phí `O(1)` di chuyển con trỏ, không cần `T: Clone`.
5. **Tự viết BST không cân bằng cho bài toán từ điển có thứ tự trong sản xuất**:
   - ❌ **Đối mẫu**: Đưa BST thô vào hệ thống thực tế lưu chỉ mục người dùng hoặc nhật ký thời gian thực, để chuỗi khóa tăng dần làm sụp hiệu năng về $O(N)$ và trượt L1 cache liên tục.
   - ✅ **Chuẩn mực**: Dùng **`std::collections::BTreeMap` / `BTreeSet`** cho dữ liệu biến đổi động có thứ tự, hoặc `Vec` sắp sẵn kèm `binary_search` cho tập dữ liệu tĩnh; chỉ tự viết cây `Box<TreeNode<T>>` khi xây AST chuyên biệt, cây quyết định hoặc học thuật.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Hãy tự tay chạy năm thí nghiệm độc lập dưới đây. Tất cả các chương trình đều viết theo chuẩn **Rust 2024** thuần thư viện chuẩn (`std`), không cảnh báo biên dịch và kiểm chứng trực tiếp từng cơ chế vừa phân tích:

### Thí nghiệm 1: Đo Tối ưu hóa Khe trống (`8B`), Lỗi Kiểm tra BST Cục bộ & Bất biến Toàn cục

```rust
use std::mem::size_of;

struct TreeNode<T> {
    value: T,
    left: Option<Box<TreeNode<T>>>,
    right: Option<Box<TreeNode<T>>>,
}

impl<T> TreeNode<T> {
    fn leaf(value: T) -> Box<Self> {
        Box::new(Self { value, left: None, right: None })
    }
}

// ❌ Kiểm tra cục bộ: bỏ sót vi phạm tổ tiên (ví dụ 25 nằm ở nhánh trái của 20)
fn is_valid_naive_local<T: Ord>(node: &Option<Box<TreeNode<T>>>) -> bool {
    let Some(n) = node else { return true };
    let left_ok = n.left.as_ref().is_none_or(|l| l.value < n.value);
    let right_ok = n.right.as_ref().is_none_or(|r| r.value > n.value);
    left_ok && right_ok && is_valid_naive_local(&n.left) && is_valid_naive_local(&n.right)
}

// ✅ Kiểm tra toàn cục: truyền hành lang cận (min, max) xuyên suốt mọi tầng
fn is_valid_global<'a, T: Ord>(
    node: &'a Option<Box<TreeNode<T>>>,
    min: Option<&'a T>,
    max: Option<&'a T>,
) -> bool {
    let Some(n) = node else { return true };
    if min.is_some_and(|lo| &n.value <= lo) || max.is_some_and(|hi| &n.value >= hi) {
        return false;
    }
    is_valid_global(&n.left, min, Some(&n.value))
        && is_valid_global(&n.right, Some(&n.value), max)
}

fn main() {
    assert_eq!(size_of::<Option<Box<TreeNode<i32>>>>(), 8);
    assert_eq!(size_of::<Option<Box<TreeNode<String>>>>(), 8);
    assert_eq!(size_of::<TreeNode<i32>>(), 24);

    // Dựng cây bẫy: gốc 20 -> trái 10 -> phải của 10 là 25 (SAI toàn cục!)
    let mut left = TreeNode::leaf(10);
    left.right = Some(TreeNode::leaf(25));
    let root = Some(Box::new(TreeNode {
        value: 20,
        left: Some(left),
        right: None,
    }));

    assert!(is_valid_naive_local(&root));  // Hàm ngây thơ bị đánh lừa!
    assert!(!is_valid_global(&root, None, None)); // Kiểm tra toàn cục bắt gọn ngay!
    println!("Thí nghiệm 1 thành công: NPO = 8 bytes và đã bắt được vi phạm bất biến BST.");
}
```

### Thí nghiệm 2: Xóa Ba Trường hợp (*Hibbard Deletion*) Không Dùng `Clone` trên Kiểu `String`

```rust
use std::cmp::Ordering;
use std::mem;

struct Node<T> {
    value: T,
    left: Option<Box<Node<T>>>,
    right: Option<Box<Node<T>>>,
}

fn insert<T: Ord>(slot: &mut Option<Box<Node<T>>>, value: T) {
    let mut cur = slot;
    while let Some(ord) = cur.as_ref().map(|n| value.cmp(&n.value)) {
        match ord {
            Ordering::Less => cur = &mut cur.as_mut().unwrap().left,
            Ordering::Greater => cur = &mut cur.as_mut().unwrap().right,
            Ordering::Equal => return,
        }
    }
    *cur = Some(Box::new(Node { value, left: None, right: None }));
}

fn take_min<T>(mut slot: &mut Option<Box<Node<T>>>) -> Box<Node<T>> {
    while slot.as_ref().is_some_and(|n| n.left.is_some()) {
        if let Some(n) = slot {
            slot = &mut n.left;
        }
    }
    let mut min_node = slot.take().expect("nhánh phải không rỗng");
    *slot = min_node.right.take(); // Đôn con phải (nếu có) lên thay chỗ
    min_node
}

fn remove<T: Ord>(mut slot: &mut Option<Box<Node<T>>>, key: &T) -> Option<T> {
    while let Some(ord) = slot.as_ref().map(|n| key.cmp(&n.value)) {
        match ord {
            Ordering::Less => slot = &mut slot.as_mut()?.left,
            Ordering::Greater => slot = &mut slot.as_mut()?.right,
            Ordering::Equal => {
                let mut boxed = slot.take()?;
                return Some(match (boxed.left.is_some(), boxed.right.is_some()) {
                    (false, false) => boxed.value,
                    (true, false) => { *slot = boxed.left.take(); boxed.value }
                    (false, true) => { *slot = boxed.right.take(); boxed.value }
                    (true, true) => {
                        let succ = take_min(&mut boxed.right);
                        let old = mem::replace(&mut boxed.value, succ.value);
                        *slot = Some(boxed);
                        old
                    }
                });
            }
        }
    }
    None
}

fn in_order<'a, T>(node: &'a Option<Box<Node<T>>>, out: &mut Vec<&'a str>)
where
    T: AsRef<str>,
{
    if let Some(n) = node {
        in_order(&n.left, out);
        out.push(n.value.as_ref());
        in_order(&n.right, out);
    }
}

fn main() {
    let mut root = None;
    for k in ["mango", "apple", "pear", "banana", "peach", "plum", "orange"] {
        insert(&mut root, k.to_string());
    }
    // Xóa nút gốc "mango" (có 2 con, kế nhiệm là "orange" nằm sâu bên phải!)
    assert_eq!(remove(&mut root, &"mango".to_string()).as_deref(), Some("mango"));
    let mut sorted = Vec::new();
    in_order(&root, &mut sorted);
    assert_eq!(sorted, vec!["apple", "banana", "orange", "peach", "pear", "plum"]);
    println!("Thí nghiệm 2 thành công: Xóa 2 con không Clone -> {sorted:?}");
}
```

### Thí nghiệm 3: Bốn Phép duyệt, Vòng đời `'a` & Bộ lặp Lười `Vec<&'a Node<T>>`

```rust
use std::collections::VecDeque;

struct Node<T> {
    value: T,
    left: Option<Box<Node<T>>>,
    right: Option<Box<Node<T>>>,
}

impl<T> Node<T> {
    fn new(value: T, left: Option<Box<Self>>, right: Option<Box<Self>>) -> Option<Box<Self>> {
        Some(Box::new(Self { value, left, right }))
    }
}

// Ràng buộc cùng vòng đời `'a` giữa cây và vector kết quả tham chiếu
fn collect_pre<'a, T>(n: &'a Option<Box<Node<T>>>, out: &mut Vec<&'a T>) {
    if let Some(c) = n {
        out.push(&c.value);
        collect_pre(&c.left, out);
        collect_pre(&c.right, out);
    }
}

fn collect_post<'a, T>(n: &'a Option<Box<Node<T>>>, out: &mut Vec<&'a T>) {
    if let Some(c) = n {
        collect_post(&c.left, out);
        collect_post(&c.right, out);
        out.push(&c.value);
    }
}

fn collect_bfs<'a, T>(root: &'a Option<Box<Node<T>>>) -> Vec<&'a T> {
    let mut out = Vec::new();
    let mut q = VecDeque::new();
    if let Some(r) = root.as_deref() {
        q.push_back(r);
    }
    while let Some(n) = q.pop_front() {
        out.push(&n.value);
        if let Some(l) = n.left.as_deref() { q.push_back(l); }
        if let Some(r) = n.right.as_deref() { q.push_back(r); }
    }
    out
}

fn main() {
    let root = Node::new(
        50,
        Node::new(30, Node::new(20, None, None), Node::new(40, None, None)),
        Node::new(70, Node::new(60, None, None), Node::new(80, None, None)),
    );
    let (mut pre, mut post) = (Vec::new(), Vec::new());
    collect_pre(&root, &mut pre);
    collect_post(&root, &mut post);
    let bfs = collect_bfs(&root);

    assert_eq!(pre, vec![&50, &30, &20, &40, &70, &60, &80]);
    assert_eq!(post, vec![&20, &40, &30, &60, &80, &70, &50]);
    assert_eq!(bfs, vec![&50, &30, &70, &20, &40, &60, &80]);
    println!("Thí nghiệm 3 thành công: Pre={pre:?}, Post={post:?}, BFS={bfs:?}");
}
```

### Thí nghiệm 4: Gấp Cây (`fold` Catamorphism) & Cây Biểu thức AST An toàn Độ sâu

```rust
enum Expr {
    Num(i64),
    Add(Box<Expr>, Box<Expr>),
    Mul(Box<Expr>, Box<Expr>),
}

impl Expr {
    fn fold_post<A>(&self, f_num: &impl Fn(i64) -> A, f_bin: &impl Fn(char, A, A) -> A) -> A {
        match self {
            Self::Num(v) => f_num(*v),
            Self::Add(l, r) => f_bin('+', l.fold_post(f_num, f_bin), r.fold_post(f_num, f_bin)),
            Self::Mul(l, r) => f_bin('*', l.fold_post(f_num, f_bin), r.fold_post(f_num, f_bin)),
        }
    }

    fn eval_bounded(&self, depth: usize, max_depth: usize) -> Result<i64, &'static str> {
        if depth > max_depth {
            return Err("vượt giới hạn độ sâu AST");
        }
        match self {
            Self::Num(v) => Ok(*v),
            Self::Add(l, r) => l
                .eval_bounded(depth + 1, max_depth)?
                .checked_add(r.eval_bounded(depth + 1, max_depth)?)
                .ok_or("tràn số cộng"),
            Self::Mul(l, r) => l
                .eval_bounded(depth + 1, max_depth)?
                .checked_mul(r.eval_bounded(depth + 1, max_depth)?)
                .ok_or("tràn số nhân"),
        }
    }
}

fn main() {
    let ast = Expr::Mul(
        Box::new(Expr::Add(Box::new(Expr::Num(3)), Box::new(Expr::Num(4)))),
        Box::new(Expr::Num(5)),
    );
    let rpn = ast.fold_post(&|v| v.to_string(), &|op, l, r| format!("{l} {r} {op}"));
    assert_eq!(rpn, "3 4 + 5 *");
    assert_eq!(ast.eval_bounded(1, 5), Ok(35));
    assert_eq!(ast.eval_bounded(1, 2), Err("vượt giới hạn độ sâu AST"));
    println!("Thí nghiệm 4 thành công: RPN='{rpn}', kết quả={:?}", ast.eval_bounded(1, 5));
}
```

### Thí nghiệm 5: So sánh Cây Cân bằng vs Suy biến 100.000 Tầng & Hủy Lặp An toàn Ngăn xếp

```rust
struct Node<T> {
    value: T,
    left: Option<Box<Node<T>>>,
    right: Option<Box<Node<T>>>,
}

struct SafeTree<T>(Option<Box<Node<T>>>);

impl<T> Drop for SafeTree<T> {
    fn drop(&mut self) {
        let mut stack = Vec::new();
        if let Some(r) = self.0.take() {
            stack.push(r);
        }
        while let Some(mut n) = stack.pop() {
            if let Some(l) = n.left.take() { stack.push(l); }
            if let Some(r) = n.right.take() { stack.push(r); }
        }
    }
}

fn build_balanced(sorted: &[i32]) -> Option<Box<Node<i32>>> {
    if sorted.is_empty() { return None; }
    let mid = sorted.len() / 2;
    Some(Box::new(Node {
        value: sorted[mid],
        left: build_balanced(&sorted[..mid]),
        right: build_balanced(&sorted[mid + 1..]),
    }))
}

fn height_iter<T>(root: &Option<Box<Node<T>>>) -> usize {
    let mut stack: Vec<(&Node<T>, usize)> = root.as_deref().map(|r| vec![(r, 1)]).unwrap_or_default();
    let mut best = 0;
    while let Some((n, d)) = stack.pop() {
        best = best.max(d);
        if let Some(l) = n.left.as_deref() { stack.push((l, d + 1)); }
        if let Some(r) = n.right.as_deref() { stack.push((r, d + 1)); }
    }
    best
}

fn main() {
    let balanced = SafeTree(build_balanced(&(0..15).collect::<Vec<_>>()));
    assert_eq!(height_iter(&balanced.0), 4);

    // Dựng cây suy biến 100.000 nút lệch phải -> Drop hoàn toàn trong O(1) Call Stack!
    let mut chain = None;
    for x in (0..100_000).rev() {
        chain = Some(Box::new(Node { value: x, left: None, right: chain }));
    }
    let skewed = SafeTree(chain);
    assert_eq!(height_iter(&skewed.0), 100_000);
    drop(skewed);
    println!("Thí nghiệm 5 thành công: Hủy sạch cây suy biến 100.000 tầng không Stack Overflow.");
}
```

> **Mã nguồn chuẩn thực hành đầy đủ ([code/ch29/src/main.rs](./code/ch29/src/main.rs))**: Cài đặt hoàn chỉnh bộ cấu trúc cây thuần `std` không dùng mã không an toàn (`#![forbid(unsafe_code)]`, `0` cảnh báo biên dịch, `0` `#[allow(dead_code)]`) kèm **23 bài kiểm thử đơn vị** tất định chạy ngoại tuyến.

### Giải phẫu Kiến trúc Crate `ch29` & Bất biến Kỹ thuật

Để kết nối chặt chẽ toàn bộ lý thuyết của chương thành một hệ thống kiểm chứng được, crate `code/ch29/src/main.rs` được chia thành ba phân hệ chính:

1. **Tầng Nút & Cây Nhị phân Tìm kiếm An toàn (`TreeNode<T>`, `BinarySearchTree<T>`, `BstIter<'a, T>`, `BstError`)**:
   - `TreeNode<T>` phơi bày các trường `value`, `left`, `right` cùng hai phép gấp đệ quy `fold_in_order` và `fold_post_order` hoạt động trên tham chiếu `&T` (không đòi hỏi `T: Copy`).
   - `BinarySearchTree<T>` đặt hàm hủy lặp `dismantle_iteratively` bên trong `impl<T> Drop` và tái sử dụng cho `clear()`, bảo đảm giải phóng an toàn mọi cây suy biến sâu 100.000 tầng ở mức $O(1)$ khung ngăn xếp.
   - Các phương thức đọc (`height`, `in_order_iterative`, `level_order_walk`, `iter`, `is_valid_bst`) dùng cấu trúc phụ trợ tường minh trên Heap (`Vec`/`VecDeque`), trong khi `in_order_walk`, `pre_order_walk`, `post_order_walk` minh họa trọn vẹn mẫu đệ quy có nhãn vòng đời `'a`.
   - Phần ghi ở `impl<T: Ord>` gồm `insert` lặp, `from_sorted_slice` trả `Result<Self, BstError>`, `remove` 3 trường hợp Hibbard dùng `Option::take()` + `std::mem::replace` không cần `T: Clone`, truy vấn khoảng cắt tỉa `range(&low, &high)`, `kth_smallest`, `first`/`last`, `FromIterator`, và bộ kiểm chứng bất biến toàn cục `is_valid_bst()` (đã xác nhận sạch bóng rò rỉ bằng cảm biến `TrackedKey` dùng `Rc<Cell<usize>>`).
2. **Tầng Cây Cú pháp Biểu thức (`ExprOp`, `ExprNode`, `ExprError`)**:
   - Minh họa ba phép duyệt ngoài phạm vi BST (`to_prefix`, `to_infix`, `to_rpn`) cùng định giá đệ quy có tường lửa độ sâu `eval(max_depth)` chặn đứng Stack Overflow, chia cho `0`, và tràn số nguyên 64-bit.
3. **Tầng Cây Thư mục Hệ thống Tệp (`FsEntry`)**:
   - Minh họa cây phân nhánh tùy ý (`Vec<FsEntry>`) với hai chiều duyệt đối lập: Hậu thứ tự (`total_bytes` tổng hợp kích thước từ lá lên gốc) và Tiền thứ tự (`find_by_extension` dựng đường dẫn từ gốc xuống lá).

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Khi tự tay viết các thao tác đệ quy và cắt ghép con trỏ cây bằng `Box<TreeNode<T>>` trong Rust 2024, bạn sẽ thường xuyên gặp năm lỗi kinh điển sau của trình biên dịch `rustc`:

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **E0072** | `recursive type 'BrokenTreeNode' has infinite size` | Khai báo trường `left: Option<BrokenTreeNode<T>>` trực tiếp không có con trỏ gián tiếp; kích thước kiểu trên Stack tăng tới vô hạn. | Bọc trường đệ quy qua `Box<T>`: `left: Option<Box<TreeNode<T>>>` (`8` byte nhờ NPO). |
| **E0277** | `the trait bound 'Coord: Ord' is not satisfied` | Đưa một `struct` (hoặc số thực `f64` chứa `NaN`) chưa cài đặt `Ord` vào cây `BinarySearchTree<T>`. | Bổ sung `#[derive(PartialEq, Eq, PartialOrd, Ord)]` cho kiểu khóa tự tạo, hoặc bọc số thực bằng kiểu đối chiếu an toàn. |
| **E0507** | `cannot move out of '*slot' which is behind a mutable reference` | Cố rút giá trị `Option<Box<TreeNode<T>>>` ra khỏi `&mut` bằng phép gán `*slot`, để lại ô nhớ chưa khởi tạo. | Dùng `slot.take()` (hoán đổi lấy giá trị ra và tự động điền `None` thế chỗ trong một thao tác). |
| **E0499** | `cannot borrow '*node' as mutable more than once at a time` | Đang giữ `let l = &mut node.left;` mà lại gọi một phương thức `&mut self` (hoặc mượn toàn bộ `node`) khi `l` vẫn còn dùng ở dưới. | Kết thúc việc dùng `l` trước khi gọi phương thức trên `node`, hoặc chỉ mượn đồng thời các trường tách biệt (`&mut node.left` và `&mut node.right`). |
| **E0502** | `cannot borrow '*tree' as mutable because it is also borrowed as immutable` | Đang giữ tham chiếu đọc từ `tree.get(&50)` hoặc `tree.iter()` rồi gọi `tree.insert(...)` / `tree.remove(...)` trong khi tham chiếu đọc còn dùng sau đó. | Sao chép/rút giá trị sở hữu (`.cloned()`) hoặc hoàn tất vòng đọc trước khi thay đổi cấu trúc cây. |

*(Lưu ý thêm về lỗi vòng đời khi viết hàm đệ quy thu thập `Vec<&T>`: trình biên dịch sẽ báo **`lifetime may not live long enough`** kèm giải thích `mutable references are invariant over their type parameter`, và nếu hàm trả về trực tiếp `Vec<&T>` từ hai tham số tham chiếu thì báo **`E0106: missing lifetime specifier`** — cách xử lý thống nhất là đặt cùng nhãn `'a` lên cả tham chiếu cây lẫn `Vec<&'a T>`.)*

### Chẩn đoán Thực tế từ `rustc --edition 2024` trên Các Lỗi Cây Kinh điển

Xét đoạn mã cố tình gom các lỗi điển hình khi thao tác nút cây mà không bọc `Box`, thiếu `Ord`, thiếu nhãn vòng đời `'a`, và vi phạm quy tắc mượn:

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (dùng `rust,ignore` để minh họa):
pub struct BrokenTreeNode<T> {
    pub value: T,
    pub left: Option<BrokenTreeNode<T>>, // E0072
    pub right: Option<BrokenTreeNode<T>>,
}

pub struct Coord { pub x: i32, pub y: i32 }
pub fn insert_requires_ord<T: Ord>(_v: T) {}

pub fn collect_missing_lifetime<T>(node: &Option<Box<TreeNode<T>>>, out: &mut Vec<&T>) {
    if let Some(n) = node {
        out.push(&n.value); // Lỗi lifetime invariance!
    }
}

pub fn demo_borrow_errors(slot: &mut Option<Box<TreeNode<i32>>>, node: &mut TreeNode<i32>) {
    insert_requires_ord(Coord { x: 1, y: 2 }); // E0277
    let _moved = *slot;                        // E0507
    let left_mut = &mut node.left;
    node.touch();                              // E0499
    let _ = left_mut;
}
```

Đầu ra chẩn đoán thực tế từ trình biên dịch `rustc --edition 2024`:

```text
error[E0072]: recursive type `BrokenTreeNode` has infinite size
 --> src/lib.rs:1:1
  |
1 | pub struct BrokenTreeNode<T> {
  | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^
2 |     pub value: T,
3 |     pub left: Option<BrokenTreeNode<T>>,
  |                      ----------------- recursive without indirection
  |
help: insert some indirection (e.g., a `Box`, `Rc`, or `&`) to break the cycle
  |
3 |     pub left: Option<Box<BrokenTreeNode<T>>>,
  |                      ++++                 +

error[E0277]: the trait bound `Coord: Ord` is not satisfied
  --> src/lib.rs:12:25
   |
12 |     insert_requires_ord(Coord { x: 1, y: 2 }); // E0277
   |     ------------------- ^^^^^^^^^^^^^^^^^^^^ the trait `Ord` is not implemented for `Coord`
   |     |
   |     required by a bound introduced by this call
   |
note: required by a bound in `insert_requires_ord`
  --> src/lib.rs:9:31
   |
 9 | pub fn insert_requires_ord<T: Ord>(_v: T) {}
   |                               ^^^ required by this bound in `insert_requires_ord`

error: lifetime may not live long enough
  --> src/lib.rs:25:9
   |
23 | pub fn collect_missing_lifetime<T>(node: &Option<Box<TreeNode<T>>>, out: &mut Vec<&T>) {
   |                                          -                                        - let's call the lifetime of this reference `'2`
   |                                          |
   |                                          let's call the lifetime of this reference `'1`
24 |     if let Some(n) = node {
25 |         out.push(&n.value);
   |         ^^^^^^^^^^^^^^^^^^ argument requires that `'1` must outlive `'2`
   |
   = note: requirement occurs because of a mutable reference to `Vec<&T>`
   = note: mutable references are invariant over their type parameter
help: consider introducing a named lifetime parameter
   |
23 | pub fn collect_missing_lifetime<'a, T>(node: &'a Option<Box<TreeNode<T>>>, out: &mut Vec<&'a T>) {
   |                                 +++           ++                                          ++

error[E0507]: cannot move out of `*slot` which is behind a mutable reference
 --> src/lib.rs:8:18
  |
8 |     let _moved = *slot; // E0507
  |                  ^^^^^ move occurs because `*slot` has type `Option<Box<TreeNode<i32>>>`, which does not implement the `Copy` trait

error[E0499]: cannot borrow `*node` as mutable more than once at a time
  --> src/lib.rs:13:5
   |
12 |     let left_mut = &mut node.left;
   |                    -------------- first mutable borrow occurs here
13 |     node.touch(); // E0499
   |     ^^^^ second mutable borrow occurs here
14 |     let _ = left_mut;
   |             -------- first borrow later used here
```

Hãy đọc kỹ dòng ghi chú cực kỳ giá trị của `rustc` trong chẩn đoán thứ ba (`mutable references are invariant over their type parameter`) và hai gợi ý cụ thể ngay phía dưới: chính trình biên dịch tự chỉ cho bạn chỗ thêm `Box<...>` ở `E0072` và chỗ đồng nhất `'a` ở hàm thu thập tham chiếu. Khi gặp các lỗi mượn trên cây (`E0507`, `E0499`, `E0502`), đừng bao giờ phản xạ tìm tới `unsafe` hay `Rc<RefCell<...>>` trước khi tự hỏi xem liệu mình đã dùng `.take()`, tách trường cấu trúc, hay thu hẹp vòng đời tham chiếu đọc đúng chỗ hay chưa.

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ
1. **Cây khớp tự nhiên với Sở hữu Độc quyền Rust**: Mọi nút chỉ có tối đa một cha nên `Option<Box<TreeNode<T>>>` giải quyết triệt để lỗi kích thước vô hạn `E0072` với đúng `8` byte trên Stack (nhờ NPO), đạt an toàn tuyệt đối mà không cần `Rc`/`RefCell`.
2. **Bất biến BST Toàn cục & Xóa 3 Trường hợp**: Bất biến BST đòi hỏi mọi khóa nhánh trái phải nhỏ hơn **tất cả** tổ tiên rẽ trái và nhánh phải lớn hơn **tất cả** tổ tiên rẽ phải; khi xóa nút hai con (Hibbard Deletion), dùng `Option::take()` + `take_min` + `std::mem::replace` để giữ `0% clone` và `0% unsafe`.
3. **Bốn Phép duyệt, Vòng đời `'a` & Phép gấp `fold`**: In-order sinh dãy tăng dần trên BST; Pre-order bảo toàn hình dạng cây; Post-order xử lý từ lá lên gốc (tính dung lượng thư mục, xuất RPN); Level-order (`VecDeque`) quét theo tầng. Duyệt gom tham chiếu bắt buộc gắn cùng nhãn `'a`, còn `BstIter` giữ bộ nhớ phụ chỉ $O(h)$.
4. **Ngăn chặn Quả bom Tràn Ngăn xếp từ Cây Suy biến**: Cây BST nạp dãy đã sắp trở thành chuỗi $O(N)$ khiến hàm `Drop` mặc định lẫn duyệt đệ quy đều có thể nổ Stack Overflow; giải pháp bắt buộc là cài `impl Drop` lặp với `Vec + .take()`, dùng ngăn xếp tường minh trên Heap, hoặc chặn `max_depth` ở đệ quy AST.
5. **Từ BST Con trỏ tới Phần cứng Cache & `BTreeMap`**: Từng nút `Box` rải rác trên Heap gây trượt bộ nhớ đệm L1/L2 liên tục; trong sản xuất hãy dùng `std::collections::BTreeMap`/`BTreeSet` (cấu trúc nhiều khóa liên tiếp trên một nút, luôn tự cân bằng) — chủ đề lưu trữ sẽ nối tiếp trực tiếp tại [Chương 33](./chuong_33.md).

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Tìm cực trị `min`/`max` & Đếm nút lá `leaf_count` trên `BinarySearchTree<T>`)**:
   Mở rộng `BinarySearchTree<T>` của crate `ch29` bằng ba phương thức:
   - `pub fn min(&self) -> Option<&T>` và `pub fn max(&self) -> Option<&T>`: lần lượt đi dọc mép trái tận cùng và mép phải tận cùng trong $O(h)$ mà không cần so sánh lại các nút không liên quan.
   - `pub fn leaf_count(&self) -> usize`: đếm số nút lá (`left.is_none() && right.is_none()`) bằng ngăn xếp tường minh trên Heap (để không tràn ngăn xếp ngay cả khi cây có hàng chục nghìn nút!). Kiểm chứng với cây rỗng (`0`), cây 1 nút (`1`), cây cân bằng 7 nút (`4`), và cây suy biến 7 nút (`1`).
2. **Bài tập 2 (Trung bình — Tổ tiên chung gần nhất `lowest_common_ancestor` trên BST)**:
   Cài đặt phương thức `pub fn lowest_common_ancestor<'a>(&'a self, a: &T, b: &T) -> Option<&'a T>` trên `impl<T: Ord> BinarySearchTree<T>`:
   - Chỉ trả về `Some(&lca)` khi **cả hai khóa `a` và `b` đều thực sự tồn tại** trong cây (nếu một trong hai khóa vắng mặt, trả về `None`).
   - Dựa vào tính chất BST để tìm điểm rẽ nhánh trong thời gian $O(h)$ và không gian $O(1)$: nếu cả `a` và `b` cùng nhỏ hơn nút hiện tại thì rẽ trái; nếu cùng lớn hơn thì rẽ phải; ngược lại, nút hiện tại chính là tổ tiên chung gần nhất (bao gồm trường hợp một khóa chính là tổ tiên của khóa kia hoặc `a == b`).
3. **Bài tập 3 (Nâng cao — Khóa kế nhiệm `successor` $O(h)$ & Tái cân bằng toàn cây `into_balanced` không dùng `Clone`)**:
   Cài đặt hai phương thức nâng cao cho `impl<T: Ord> BinarySearchTree<T>`:
   - `pub fn successor(&self, key: &T) -> Option<&T>`: trả về khóa nhỏ nhất **lớn hơn ngặt** `key` trong thời gian $O(h)$ và không gian $O(1)$ (hoạt động đúng ngay cả khi `key` không có mặt trong cây!).
   - `pub fn into_balanced(mut self) -> BinarySearchTree<T>`: chuyển đổi một `BinarySearchTree<T>` bất kỳ (có thể đang suy biến nặng) thành một `BinarySearchTree<T>` mới có **chiều cao tối thiểu** $\lceil \log_2(N + 1) \rceil$ trong $O(N)$ thời gian và **không đòi hỏi `T: Clone`** (gợi ý: rút toàn bộ khóa tăng dần bằng ngăn xếp lặp vào `Vec<Option<T>>`, đặt `self.size = 0`, rồi dựng lại từ điểm giữa lát cắt khả biến `&mut [Option<T>]`). Viết test kiểm chứng với cây lệch `1..=1023` giảm chiều cao từ `1023` xuống `10` cho kiểu dữ liệu không `Clone` như `String` hoặc wrapper riêng!

---

### Gợi ý & Lời giải

<details>
<summary><b>Bài tập 1 — Gợi ý</b></summary>

Với `min` và `max`, dùng vòng lặp `while let Some(next) = current.left.as_deref()` (hoặc `.right.as_deref()`). Với `leaf_count`, khởi tạo `let mut stack = Vec::new();` đẩy gốc vào rồi mỗi lượt rút ra kiểm tra `node.left.is_none() && node.right.is_none()` để cộng `1`, ngược lại đẩy các nhánh con `Some` lên `stack`.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
impl<T: Ord> BinarySearchTree<T> {
    /// Khóa nhỏ nhất = đi hết về mép trái trong O(h) thời gian, O(1) không gian.
    pub fn min(&self) -> Option<&T> {
        let mut current = self.root.as_deref()?;
        while let Some(left) = current.left.as_deref() {
            current = left;
        }
        Some(&current.value)
    }

    /// Khóa lớn nhất = đi hết về mép phải trong O(h) thời gian, O(1) không gian.
    pub fn max(&self) -> Option<&T> {
        let mut current = self.root.as_deref()?;
        while let Some(right) = current.right.as_deref() {
            current = right;
        }
        Some(&current.value)
    }

    /// Đếm số nút lá bằng ngăn xếp tường minh (an toàn ngăn xếp cho mọi độ sâu).
    pub fn leaf_count(&self) -> usize {
        let Some(root) = self.root.as_deref() else {
            return 0;
        };
        let mut stack = vec![root];
        let mut leaves = 0;
        while let Some(node) = stack.pop() {
            match (node.left.as_deref(), node.right.as_deref()) {
                (None, None) => leaves += 1,
                (left, right) => {
                    if let Some(l) = left {
                        stack.push(l);
                    }
                    if let Some(r) = right {
                        stack.push(r);
                    }
                }
            }
        }
        leaves
    }
}

#[test]
fn min_max_and_leaf_count_match_invariants() {
    let empty: BinarySearchTree<i32> = BinarySearchTree::new();
    assert_eq!(empty.min(), None);
    assert_eq!(empty.max(), None);
    assert_eq!(empty.leaf_count(), 0);

    let mut single = BinarySearchTree::new();
    single.insert(42);
    assert_eq!(single.min(), Some(&42));
    assert_eq!(single.max(), Some(&42));
    assert_eq!(single.leaf_count(), 1);

    let mut balanced = BinarySearchTree::new();
    for x in [50, 30, 70, 20, 40, 60, 80] {
        balanced.insert(x);
    }
    assert_eq!(balanced.min(), Some(&20));
    assert_eq!(balanced.max(), Some(&80));
    assert_eq!(balanced.leaf_count(), 4);
    assert_eq!(balanced.min(), balanced.in_order_walk().first().copied());
    assert_eq!(balanced.max(), balanced.in_order_walk().last().copied());

    // Cây suy biến 7 nút lệch phải chỉ có đúng 1 nút lá tận cùng!
    let mut degenerate = BinarySearchTree::new();
    for x in 1..=7 {
        degenerate.insert(x);
    }
    assert_eq!(degenerate.leaf_count(), 1);
}
```
</details>

<details>
<summary><b>Bài tập 2 — Gợi ý</b></summary>

Trước tiên kiểm tra `if !self.contains_key(a) || !self.contains_key(b) { return None; }`. Sau đó duyệt vòng lặp `while let Some(node) = current`: nếu `a < &node.value && b < &node.value` thì rẽ trái; nếu `a > &node.value && b > &node.value` thì rẽ phải; ngược lại, hai khóa đang nằm về hai phía khác nhau (hoặc một khóa trùng ngay nút này) — trả về `Some(&node.value)`.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
impl<T: Ord> BinarySearchTree<T> {
    /// Tìm tổ tiên chung gần nhất (LCA) của hai khóa tồn tại trong cây trong O(h).
    pub fn lowest_common_ancestor<'a>(&'a self, a: &T, b: &T) -> Option<&'a T> {
        if !self.contains_key(a) || !self.contains_key(b) {
            return None;
        }
        let mut current = self.root.as_deref();
        while let Some(node) = current {
            if a < &node.value && b < &node.value {
                current = node.left.as_deref();
            } else if a > &node.value && b > &node.value {
                current = node.right.as_deref();
            } else {
                return Some(&node.value);
            }
        }
        None
    }
}

#[test]
fn lowest_common_ancestor_handles_split_ancestor_and_missing_keys() {
    let mut tree = BinarySearchTree::new();
    for x in [50, 30, 70, 20, 40, 60, 80] {
        tree.insert(x);
    }

    assert_eq!(tree.lowest_common_ancestor(&20, &40), Some(&30));
    assert_eq!(tree.lowest_common_ancestor(&20, &80), Some(&50));
    // Khi một nút là tổ tiên trực tiếp của nút kia:
    assert_eq!(tree.lowest_common_ancestor(&30, &40), Some(&30));
    assert_eq!(tree.lowest_common_ancestor(&60, &60), Some(&60));
    // Nếu một khóa không nằm trong cây -> None:
    assert_eq!(tree.lowest_common_ancestor(&20, &999), None);
}
```
</details>

<details>
<summary><b>Bài tập 3 — Gợi ý</b></summary>

1. Với `successor(&self, key: &T)`: duy trì biến `let mut candidate: Option<&T> = None;`. Khi đi từ gốc xuống: nếu `&node.value > key`, ghi nhận `candidate = Some(&node.value)` rồi rẽ sang trái (tìm ứng cử viên nhỏ hơn mà vẫn lớn hơn `key`!); ngược lại (`&node.value <= key`), rẽ sang phải mà không cập nhật `candidate`.
2. Với `into_balanced(mut self)`: rút toàn bộ nút theo thứ tự trung thứ tự bằng ngăn xếp lặp `Vec<Box<TreeNode<T>>>` để lấy ra `Vec<Option<T>>` (đồng thời đặt `self.size = 0` và `self.root` đã bị `.take()` nên `Drop` của `self` không chạy thừa), rồi gọi hàm đệ quy chia đôi `&mut [Option<T>]` bằng `split_at_mut(mid)` để lấy khóa giữa qua `.take()`.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
impl<T: Ord> BinarySearchTree<T> {
    /// Tìm khóa nhỏ nhất lớn hơn ngặt `key` trong O(h) thời gian và O(1) không gian.
    pub fn successor(&self, key: &T) -> Option<&T> {
        let mut candidate: Option<&T> = None;
        let mut current = self.root.as_deref();
        while let Some(node) = current {
            if &node.value > key {
                candidate = Some(&node.value);
                current = node.left.as_deref();
            } else {
                current = node.right.as_deref();
            }
        }
        candidate
    }

    /// Tái cân bằng toàn cây về chiều cao tối thiểu O(log N) mà KHÔNG cần `T: Clone`.
    pub fn into_balanced(mut self) -> BinarySearchTree<T> {
        let mut sorted_slots: Vec<Option<T>> = Vec::with_capacity(self.size);
        let mut stack: Vec<Box<TreeNode<T>>> = Vec::new();
        let mut current = self.root.take();
        self.size = 0;

        while current.is_some() || !stack.is_empty() {
            while let Some(mut node) = current {
                current = node.left.take();
                stack.push(node);
            }
            if let Some(mut node) = stack.pop() {
                let right = node.right.take();
                sorted_slots.push(Some(node.value));
                current = right;
            }
        }

        fn build_from_slots<T>(slots: &mut [Option<T>]) -> Option<Box<TreeNode<T>>> {
            if slots.is_empty() {
                return None;
            }
            let mid = slots.len() / 2;
            let (left_slice, rest) = slots.split_at_mut(mid);
            let (mid_slot, right_slice) = rest.split_first_mut()?;
            let value = mid_slot.take()?;
            let mut node = TreeNode::new(value);
            node.left = build_from_slots(left_slice);
            node.right = build_from_slots(right_slice);
            Some(Box::new(node))
        }

        let len = sorted_slots.len();
        BinarySearchTree {
            root: build_from_slots(&mut sorted_slots),
            size: len,
        }
    }
}

#[test]
fn successor_and_into_balanced_work_without_clone() {
    #[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
    struct NonCloneKey(u32); // Cố ý KHÔNG derive Clone hoặc Copy!

    let mut skewed = BinarySearchTree::new();
    for x in 1..=1023_u32 {
        skewed.insert(NonCloneKey(x));
    }
    assert_eq!(skewed.height(), 1023);
    assert_eq!(skewed.successor(&NonCloneKey(0)), Some(&NonCloneKey(1)));
    assert_eq!(skewed.successor(&NonCloneKey(511)), Some(&NonCloneKey(512)));
    assert_eq!(skewed.successor(&NonCloneKey(1023)), None);

    let balanced = skewed.into_balanced();
    assert_eq!(balanced.len(), 1023);
    assert_eq!(balanced.height(), 10); // Giảm từ 1023 tầng xuống đúng ceil(log2(1024)) = 10!
    assert!(balanced.is_valid_bst());
    assert_eq!(balanced.first(), Some(&NonCloneKey(1)));
    assert_eq!(balanced.last(), Some(&NonCloneKey(1023)));
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Thomas H. Cormen, Charles E. Leiserson, Ronald L. Rivest & Clifford Stein — *Introduction to Algorithms (CLRS)*, 4th ed. (MIT Press, 2022): Tiệm cận Big-O, Cấu trúc dữ liệu cơ bản, Bảng băm & Đồ thị.
2. Alexis Beingessner — *Learn Rust With Entirely Too Many Linked Lists* (<https://rust-unofficial.github.io/too-many-lists/>): sở hữu con trỏ thông minh `Box`, `Rc` và `RefCell`.
3. Rust Standard Library Docs — *`std::collections` (`VecDeque`, `BTreeMap`, `HashMap`)* (<https://doc.rust-lang.org/std/collections/>).
