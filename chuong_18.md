# Chương 18: Cấu trúc đại số & Luật: Nửa nhóm, Vị nhóm và cách kiểm chứng (Semigroup, Monoid & Verifying Laws)

## Giới thiệu & Mục tiêu học tập

Trong các hệ thống phân tán xử lý nhật ký truy cập hoặc dữ liệu đo lường lớn, một lỗi kiến trúc kinh điển thường chỉ lộ diện khi dịch vụ chuyển từ chạy đơn luồng sang chạy song song theo phân mảnh (*MapReduce* / *sharding*). Giả sử đội ngũ kỹ thuật cần báo cáo độ trễ trung bình và tổng số lỗi `5xx` trên hàng chục triệu bản ghi máy chủ mỗi giờ. Để tăng tốc, hệ thống chia luồng bản ghi cho nhiều luồng CPU hoặc nhiều nút xử lý độc lập, mỗi nút tính ra độ trễ trung bình cục bộ trên mảnh dữ liệu của mình rồi ghép kết quả từng cặp bằng công thức trực giác `(avg_left + avg_right) / 2.0`. Khi chạy thử ở môi trường nội bộ với một kích thước lô cố định, bảng điều khiển hiển thị bình thường; nhưng trên hạ tầng thật, mỗi lần bộ điều phối thay đổi số lượng phân mảnh (`shard_size = 1.000` hay `4.096`), các chỉ số SLA trên màn hình giám sát âm thầm lệch tới hàng chục phần trăm mà không hề phát ra bất kỳ ngoại lệ hay `panic!` nào.

Một sự cố anh em khác xảy ra khi hệ thống tổng hợp dùng số thực dấu phẩy động `f64` để cộng dồn hàng tỷ phép đo vi giây có biên độ chênh lệch lớn, hoặc lưu các nhãn giá trị số thực vào tập khóa duy nhất nhằm khử trùng lặp. Chỉ cần một phép chia `0.0 / 0.0` sinh ra giá trị `NaN` (*Not a Number*), luật phản xạ `x == x` lập tức sụp đổ. Nếu ngôn ngữ lập trình cho phép chèn giá trị vi phạm luật đó vào bảng băm hoặc cây tìm kiếm như cách C++ và JavaScript âm thầm cho phép, phần tử vừa chèn sẽ vĩnh viễn không thể tra cứu lại được hoặc làm đảo lộn cấu trúc sắp xếp cây. Điểm chung của cả hai thảm họa trên không nằm ở lỗi cú pháp hay lỗi bộ nhớ, mà nằm ở việc **trừu tượng hóa chỉ có tên gọi mà thiếu luật toán học bảo chứng đi kèm**.

Kế thừa cơ chế sở hữu và di chuyển ở [Chương 06](./chuong_06.md), kiểu cấu trúc tuple ở [Chương 09](./chuong_09.md), giao ước hành vi `Trait` cùng quy tắc mồ côi ở [Chương 12](./chuong_12.md), tư duy hàm thuần túy ở [Chương 13](./chuong_13.md), luật ghép hàm ở [Chương 14](./chuong_14.md), hàm bậc cao ở [Chương 17](./chuong_17.md) và những gợi mở đầu tiên về `fold`/`rfold` song song ở [Chương 16](./chuong_16.md), chương này hệ thống hóa nền tảng **Cấu trúc đại số (*Algebraic Structures*)** trong **Rust 2024** — đồng thời mở đường trực tiếp cho `Functor`, `Applicative` và `Monad` ở [Chương 19](./chuong_19.md), kỹ thuật mô hình hóa miền bằng kiểu bọc ở [Chương 20](./chuong_20.md), và bức tranh toàn cảnh 24 cấu trúc tại [Phụ lục A](./PHU_LUC_A_FANTASY_LAND.md). Tra cứu thuật ngữ chuẩn hóa Việt–Anh tại [GLOSSARY.md](./GLOSSARY.md).

Mục tiêu học tập của chương này:
- Phân biệt thang bậc đại số Magma, Nửa nhóm, Vị nhóm và Nhóm qua từng luật ràng buộc.
- Thiết kế trait Semigroup, Monoid và Group theo cơ chế nhận self để tái sử dụng bộ đệm Heap.
- Giải quyết xung đột đa nghĩa và quy tắc mồ côi bằng kiểu bọc chi phí bằng không.
- Xây dựng vị nhóm tích và vị nhóm lồng để tổng hợp đa chỉ số trong một lượt duyệt.
- Nhận diện vị nhóm ẩn trong thư viện chuẩn và lý do f64 không cài đặt Eq.
- Viết kiểm thử theo tính chất kèm bộ thu nhỏ phản ví dụ và kiểm tra đồng cấu.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Hãy hình dung quy trình vận hành một **kho phân loại và xếp chồng kiện hàng tự động** có nhiều đội bốc xếp làm việc song song theo từng khu vực:

```text
┌──────────────────────────────────────────────────────────────────────────────────┐
│           HÌNH TƯỢNG ĐỜI SỐNG: XẾP CHỒNG KIỆN HÀNG TRONG KHO SONG SONG           │
├──────────────────────────────────────────────────────────────────────────────────┤
│                                                                                  │
│  1. ĐÓNG KÍN & NỬA NHÓM (Semigroup): hai chồng hàng bất kỳ gộp thành MỘT chồng   │
│                                                                                  │
│     ┌───┐   ┌───┐       ┌───┐      LUẬT KẾT HỢP:                                 │
│     │ A │ ⊕ │ B │  ==>  │ A │      (A ⊕ B) ⊕ C  ==  A ⊕ (B ⊕ C)                  │
│     └───┘   └───┘       ├───┤      • Nhóm 1 xếp (A+B) rồi ghép C                 │
│                         │ B │      • Nhóm 2 xếp (B+C) rồi ghép dưới A            │
│                         └───┘      → Chồng hàng cuối cùng GIỐNG HỆT NHAU!        │
│                                                                                  │
│  2. KHAY RỖNG = PHẦN TỬ ĐƠN VỊ (Identity), nâng cấp thành VỊ NHÓM (Monoid):      │
│                                                                                  │
│     ┌ ─ ─ ─ ┐                                                                    │
│     │ KHAY  │ ⊕ Chồng A  ==  Chồng A  ==  Chồng A ⊕ KHAY                         │
│     │ RỖNG  │ → Điểm khởi đầu an toàn khi một ca làm việc không có kiện hàng nào │
│     └ ─ ─ ─ ┘   (tổng = 0, tích = 1, chuỗi = "", danh sách = [], max = MIN)      │
│                                                                                  │
│  3. PHIẾU BÙ TRỪ = NGHỊCH ĐẢO (Inverse), nâng cấp thành NHÓM (Group):            │
│                                                                                  │
│     ┌────┐   ┌────┐                                                              │
│     │ +A │ ⊕ │ -A │  ==  KHAY RỖNG   → Cho phép hoàn tác hoặc trượt cửa sổ O(1)  │
│     └────┘   └────┘                                                              │
└──────────────────────────────────────────────────────────────────────────────────┘
```

- **Chồng hàng có quy tắc xếp cố định chính là Nửa nhóm (*Semigroup*)**: Khi hai chồng kiện hàng bất kỳ ghép lại, kết quả bắt buộc phải vẫn là một chồng kiện hàng hợp lệ cùng kiểu (*closure*, hay tính đóng kín). Quan trọng hơn, phép xếp phải tuân **Luật Kết hợp (*Associativity*)**: nếu bạn chia băng chuyền thành ba đoạn liên tiếp `A`, `B`, `C`, việc nhóm `1` gộp `(A ⊕ B)` trước rồi mới ghép `C` hay nhóm `2` gộp `(B ⊕ C)` trước rồi ghép sau `A` đều cho ra cùng một thứ tự kiện hàng từ trên xuống dưới. Nhờ luật này, kho hàng có thể giao từng phân đoạn rời nhau cho hàng trăm nhân công xử lý song song mà không làm sai kết quả chung. Lưu ý rằng kết hợp **không đòi hỏi** phải đổi chỗ `A` và `B` cho nhau được: xếp kiện `A` lên trên `B` tạo thành chồng `(A, B)`, khác với xếp `B` lên trên `A` tạo thành `(B, A)`.
- **Chiếc khay rỗng giải quyết bài toán ca trực trống trải (Vị nhóm — *Monoid*)**: Điều gì xảy ra nếu cuối ngày kiểm kê, khu vực số `4` không nhận được kiện hàng nào? Một hệ thống cẩu thả sẽ báo lỗi hoặc trả về giá trị rác. Trong mô hình Vị nhóm, mỗi loại thống kê phải định nghĩa trước một chiếc **khay rỗng (*Identity element*)** sao cho ghép khay rỗng vào bên trái hay bên phải bất kỳ chồng hàng nào đều giữ nguyên chồng hàng ấy không đổi. Nhưng chiếc khay rỗng không chỉ có một hình dạng duy nhất: với bài toán cộng khối lượng kiện hàng, khay rỗng là `0`; với bài toán nhân hệ số chiết khấu liên tiếp, khay rỗng bắt buộc phải là `1` (vì nhân với `0` sẽ xóa sạch mọi giá trị phía sau); còn với phép ghép chuỗi nhật ký, khay rỗng là chuỗi rỗng `""`.
- **Phiếu bù trừ hoàn tác biến Vị nhóm thành Nhóm (*Group*)**: Nếu bảng kiểm kê ghi nhận một lô `+45` sản phẩm rồi phát hiện nhập nhầm, kế toán không cần xóa toàn bộ sổ cái tính lại từ đầu mà chỉ cần phát hành một phiếu `-45`. Khi ghép `+45` với nghịch đảo `-45`, chúng triệt tiêu nhau trở về đúng `0` (khay rỗng). Không phải vị nhóm nào cũng có nghịch đảo: bạn có thể cộng rồi trừ một khoản tiền, nhưng một khi đã nối hai chuỗi văn bản thành một hoặc lấy giá trị lớn nhất `max`, bạn không có phép nghịch đảo tổng quát nào để "cắt bỏ" hay "trừ lùi" một số hạng khi chưa lưu lịch sử.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Thang bậc Cấu trúc Đại số & Vì sao mỗi Luật mở khóa một Tối ưu Hệ thống

Trong toán học trừu tượng lẫn kỹ nghệ phần mềm hàm, một trừu tượng hóa (*abstraction*) không bao giờ chỉ gồm một tập hợp hàm rời rạc. Một trừu tượng hóa đầy đủ được định nghĩa bằng **chữ ký kiểu (*signature*) cộng với tập hợp các đẳng thức (*laws*)** mà mọi cài đặt hợp lệ bắt buộc phải thỏa mãn. Đi từ dưới lên trên của thang bậc đại số, mỗi nấc thang chỉ bổ sung đúng **một tiên đề mới**, nhưng lại mở khóa thêm một nhóm phép biến đổi hệ thống hoàn toàn mới cho trình biên dịch và kiến trúc sư phần mềm:

| Bậc cấu trúc | Tiên đề bổ sung so với bậc dưới | Đẳng thức bắt buộc | Tối ưu hệ thống được mở khóa | Phản ví dụ điển hình |
|---|---|---|---|---|
| **Magma** | Phép toán hai ngôi đóng kín `compose(T, T) -> T` | Không có luật nào ngoài đóng kín kiểu | Cho phép gộp cặp rời rạc, nhưng **cấm** đổi dấu ngoặc hay chia lô | Phép trừ `i64`: `(10 - 3) - 2 != 10 - (3 - 2)` |
| **Nửa nhóm** (*Semigroup*) | Magma + **Luật Kết hợp** | `(a ⊕ b) ⊕ c = a ⊕ (b ⊕ c)` | **Song song hóa cây nhị phân `O(log N)`**, chia mảnh MapReduce tùy ý, cây phân đoạn (*Segment Tree*) | `NonEmptyVec<T>` hợp lệ ở bậc này, nhưng không lên được Vị nhóm |
| **Vị nhóm** (*Monoid*) | Nửa nhóm + **Phần tử Đơn vị** `e` | `e ⊕ a = a = a ⊕ e` | Xử lý **luồng rỗng** an toàn không cần `Option`, khởi tạo điểm gốc `fold`, gộp bản đồ `BTreeMap` | Phép chia trung bình `(a + b) / 2` không thỏa cả kết hợp lẫn đơn vị |
| **Nhóm** (*Group*) | Vị nhóm + **Phần tử Nghịch đảo** `a⁻¹` | `a ⊕ a⁻¹ = e = a⁻¹ ⊕ a` | **Hoàn tác / giao dịch bù trừ**, rút phần tử cũ khỏi **cửa sổ trượt** trong thời gian `O(1)` | `Max(i64)`, `String`, `Product(i64)` (trừ `0` không có nghịch đảo nhân) |
| **Nhóm Giao hoán** (*Abelian*) | Nhóm + **Luật Giao hoán** | `a ⊕ b = b ⊕ a` | Cộng dồn **không cần giữ thứ tự**, bộ đếm nguyên tử khóa-tự-do (*lock-free atomics*) | Nối chuỗi `String` và `Vec<T>` (kết hợp nhưng **không** giao hoán) |

Hãy dừng lại phân tích thật kỹ hai hiểu lầm phổ biến nhất của lập trình viên hệ thống khi nhìn vào bảng trên:

1. **Hiểu lầm thứ nhất: "Giao hoán và Kết hợp là một, hoặc chỉ cần giao hoán là chia song song được."**
   Hoàn toàn sai. **Tính kết hợp (*Associativity*)** quyết định **cách đặt dấu ngoặc** (tức là cách cắt dữ liệu thành các đoạn con chạy độc lập trên nhiều nút hoặc nhiều nhân CPU rồi ghép lại theo cây). Trong khi đó, **tính giao hoán (*Commutativity*)** quyết định **thứ tự hai phần tử đứng cạnh nhau**.
   - Phép nối chuỗi `String` **có tính kết hợp** (`("a" + "b") + "c" == "a" + ("b" + "c")`), nhưng **không giao hoán** (`"a" + "b" != "b" + "a"`). Bạn hoàn toàn có thể chia tệp log `100 MB` cho `8` nhân CPU xử lý song song từng đoạn liên tiếp rồi ghép chuỗi kết quả của nhân `0`, nhân `1`, ..., nhân `7` lại theo đúng thứ tự chỉ mục mảnh — kết quả khớp `100%` so với chạy một nhân!
   - Ngược lại, phép lấy trung bình từng cặp `NaiveMean(a, b) = (a + b) / 2` **rõ ràng có tính giao hoán** (`(0 + 2) / 2 == (2 + 0) / 2`), nhưng lại **vi phạm Luật Kết hợp**: với bộ ba `(0, 0, 2)`, nhánh trái cho `((0 + 0) / 2 + 2) / 2 = 1`, còn nhánh phải cho `(0 + (0 + 2) / 2) / 2 = 0` (trong chia nguyên) hoặc `0.5 != 1.0` (trong số thực). Chỉ vì thiếu đúng một luật đặt ngoặc, mọi hệ thống song song dùng phép toán này đều hỏng nặng!

2. **Hiểu lầm thứ hai: "Số nguyên bão hòa `saturating_add` hay số thực `f64` đương nhiên tạo thành Vị nhóm cộng."**
   Đây là cái bẫy tinh vi chỉ người làm lập trình hệ thống mới hay đụng phải:
   - Trên số nguyên `i64` chuẩn hai bù (`two's complement`), phép cộng vòng `wrapping_add` tương ứng với vành đồng dư $\mathbb{Z}/2^{64}\mathbb{Z}$, vì vậy nó **vừa kết hợp, vừa giao hoán, vừa có đơn vị `0`, vừa có nghịch đảo `wrapping_neg()` với mọi giá trị kể cả `i64::MIN`** (bởi vì `i64::MIN.wrapping_neg() == i64::MIN` và `i64::MIN.wrapping_add(i64::MIN) == 0`).
   - Thế nhưng nếu bạn dùng phép cộng bão hòa **`saturating_add`** để chống tràn số, tính kết hợp lập tức sụp đổ tại biên `i64::MAX`:
     - `(i64::MAX.saturating_add(1)).saturating_add(-1) = i64::MAX.saturating_add(-1) = i64::MAX - 1`
     - `i64::MAX.saturating_add(1.saturating_add(-1)) = i64::MAX.saturating_add(0) = i64::MAX`
     Hai kết quả khác nhau đúng `1` đơn vị chỉ vì bị kẹp trần ở bước trung gian!
   - Tương tự, với số thực dấu phẩy động **`f64`** theo chuẩn IEEE 754 (chỉ có `53` bit phần định trị), phần lớn các số nhỏ bị nuốt mất khi cộng cạnh một số khổng lồ: `(1e16 + (-1e16)) + 1.0` trả về `1.0`, nhưng `1e16 + ((-1e16) + 1.0)` lại trả về `0.0` vì `1.0` bị làm tròn biến mất trước khi `-1e16` triệt tiêu `1e16`. Đó là lý do các hệ thống tài chính và đo lường chính xác trong Rust (như `MeanSketch` trong crate `ch18`) phải giữ bộ tích lũy bằng số nguyên rộng `i128` hoặc đơn vị nguyên nhỏ nhất (cent, microsecond) trong toàn bộ quá trình MapReduce kết hợp, rồi mới chuyển sang `f64` ở bước chia cuối cùng!

Sơ đồ dưới đây minh họa trực quan lý do Luật Kết hợp cho phép biến đường ống gộp tuần tự có độ trễ tuyến tính $O(N)$ thành cây gộp song song có độ sâu $O(\log N)$:

```text
VÌ SAO LUẬT KẾT HỢP LÀ "GIẤY PHÉP SONG SONG HÓA" (CHUỖI 8 PHẦN TỬ [x0..x7])

[A] GẤP TUẦN TỰ `fold` (Độ sâu phụ thuộc = 7 bước nối tiếp — không tận dụng được đa nhân):
    (((((((x0 ⊕ x1) ⊕ x2) ⊕ x3) ⊕ x4) ⊕ x5) ⊕ x6) ⊕ x7)

[B] CHIA CÂY CÂN BẰNG `combine_tree` / MapReduce (Độ sâu chỉ = log2(8) = 3 tầng song song):

    Shard 0: [x0, x1]     Shard 1: [x2, x3]     Shard 2: [x4, x5]     Shard 3: [x6, x7]
          │                     │                     │                     │
       (x0 ⊕ x1)             (x2 ⊕ x3)             (x4 ⊕ x5)             (x6 ⊕ x7)     <-- Tầng 1 (4 nhân song song)
          └──────────┬──────────┘                     └──────────┬──────────┘
                     ▼                                           ▼
           ((x0 ⊕ x1) ⊕ (x2 ⊕ x3))                     ((x4 ⊕ x5) ⊕ (x6 ⊕ x7))         <-- Tầng 2 (2 nhân song song)
                     └─────────────────────┬─────────────────────┘
                                           ▼
                     (((x0 ⊕ x1) ⊕ (x2 ⊕ x3)) ⊕ ((x4 ⊕ x5) ⊕ (x6 ⊕ x7)))               <-- Tầng 3 (1 phép ghép cuối)

    ĐẲNG THỨC BẢO CHỨNG: Nhờ `(a ⊕ b) ⊕ c = a ⊕ (b ⊕ c)`, kết quả ở [A] và [B]
    khớp nhau TUYỆT ĐỐI bất kể số phân mảnh `shard_size` thay đổi ra sao!
```

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Hãy phân loại bốn phép toán hai ngôi sau đây vào đúng nấc thang cao nhất mà chúng đạt được (**Magma**, **Nửa nhóm**, **Vị nhóm**, **Nhóm**, hoặc **Nhóm Giao hoán**) và cho biết phép toán nào an toàn khi chia mảnh song song theo `combine_tree`:

1. Phép nối hai danh sách chắc chắn khác rỗng `NonEmptyVec<T>`.
2. Phép cộng bão hòa `SaturatingSum(i64)` dùng `a.saturating_add(b)`.
3. Phép cộng `Sum(i64)` dùng `a.wrapping_add(b)`.
4. Phép nối chuỗi `String` dùng `push_str`.

- **Phân tích**:
  1. **`NonEmptyVec<T>` dừng ở bậc Nửa nhóm (*Semigroup*)**: Nối hai danh sách khác rỗng luôn ra một danh sách khác rỗng và tuân tuyệt đối luật kết hợp, nên chia mảnh song song hoàn toàn an toàn. Tuy nhiên nó **không thể lên bậc Vị nhóm** vì kiểu dữ liệu này cấm danh sách rỗng — không tồn tại phần tử đơn vị `empty()`. Khi gộp một luồng chưa biết rỗng hay không, bạn buộc phải dùng `combine_non_empty` (dựa trên `Iterator::reduce`) và trả về `Option<NonEmptyVec<T>>`.
  2. **`SaturatingSum(i64)` chỉ là Magma**: Nó đóng kín trong `i64`, có phần tử đơn vị `0`, nhưng **vi phạm luật kết hợp** ở biên `i64::MAX` / `i64::MIN` (ví dụ `(MAX + 1) + (-1) = MAX - 1 != MAX + (1 + (-1)) = MAX`). Vì gãy luật kết hợp ngay từ tầng Nửa nhóm, chia cây song song sẽ làm kết quả phụ thuộc vào cách chia nhóm!
  3. **`Sum(i64)` đạt bậc cao nhất: Nhóm Giao hoán (*Abelian Group*)**: `wrapping_add` đóng kín, kết hợp trên mọi tổ hợp `i64`, có đơn vị `0`, có nghịch đảo chính xác `wrapping_neg()` cho mọi số kể cả `i64::MIN`, và giao hoán hoàn toàn. Chia song song hay đảo thứ tự đều cho một đáp án duy nhất.
  4. **`String` đạt bậc Vị nhóm (*Monoid*)**: Kết hợp và có đơn vị `""`, nên an toàn tuyệt đối cho MapReduce giữ nguyên thứ tự phân mảnh (`combine_tree`), nhưng **không** có nghịch đảo (chưa lên được Nhóm) và **không** giao hoán (không được đảo thứ tự các phân mảnh).
</details>

---

### 2. Mã hóa Trait trong Rust 2024: Quyền sở hữu `self`, Tái sử dụng Heap & Vết quyền `R/W/O`

Khi dịch khái niệm `Semigroup`, `Monoid` và `Group` sang hệ thống kiểu Rust 2024, quyết định thiết kế quan trọng nhất nằm ngay tại chữ ký phương thức `compose`:

```rust
pub trait Semigroup {
    fn compose(self, other: Self) -> Self;
}

pub trait Monoid: Semigroup + Sized {
    fn empty() -> Self;
}

pub trait Group: Monoid {
    fn invert(self) -> Self;
}
```

Tại sao phương thức `compose` lại nhận `self` và `other` **theo giá trị (*by value*)** chứ không nhận `&self` và `&Self` như nhiều ngôn ngữ dùng bộ gom rác thường làm? Câu trả lời nằm trực tiếp ở mô hình bộ nhớ Heap và quy tắc di chuyển quyền sở hữu bạn đã học từ [Chương 05](./chuong_05.md) và [Chương 06](./chuong_06.md):

1. **Tái sử dụng vùng đệm Heap với chi phí bằng không (*In-Place Buffer Reuse*)**:
   Nếu chữ ký là `fn compose(&self, other: &Self) -> Self`, mỗi lần gộp `acc.compose(&item)` cho `String` hoặc `Vec<T>`, trình biên dịch bị cấm sửa vào bộ nhớ của `acc` vì `acc` chỉ được mượn bất biến `&self`. Do đó ở **mỗi bước lặp**, chương trình buộc phải gọi cấp phát Heap mới với tổng kích thước `acc.len() + item.len()` rồi sao chép toàn bộ nội dung cũ lẫn mới sang vùng nhớ mới. Nếu bạn gộp `10.000` chuỗi bằng vòng gấp trái với `&self`, tổng số byte bị sao chép phình lên thành $O(N^2)$!
   Ngược lại, khi `compose(mut self, other: Self) -> Self` nhận **quyền sở hữu trọn vẹn** của `self`:
   - Với `String`, lệnh `self.push_str(&other)` kiểm tra dung lượng `cap` hiện có trên Heap của `self`. Khi `cap` đủ chỗ (nhờ chiến lược nhân đôi dung lượng lũy tiến của `Vec`/`String`), ký tự từ `other` được chép nối tiếp thẳng vào đuôi vùng đệm cũ của `self` với **0 lần cấp phát Heap mới**; sau đó vùng đệm của `other` tự động giải phóng ngay cuối hàm `compose`.
   - Với `Vec<T>`, lệnh `self.append(&mut other)` cũng tái sử dụng ngay vùng đệm của `self` và di chuyển con trỏ/phần tử thô của `other` sang mà không phải nhân bản từng phần tử `T` (không đòi hỏi `T: Clone`!).
   - Với kiểu nhỏ cài `Copy` như `Sum(i64)` hay `EndpointMetrics`, nhận theo giá trị `self` truyền thẳng qua thanh ghi CPU với `0` chi phí giải tham chiếu con trỏ.

2. **Tại sao `Monoid` đòi hỏi siêu trait `Semigroup + Sized`?**
   - Ràng buộc `Monoid: Semigroup` diễn đạt mối quan hệ phân cấp: bạn **không thể** khai báo một kiểu dữ liệu là Vị nhóm nếu trước đó kiểu ấy chưa cài đặt Nửa nhóm. Nhờ siêu trait này, bất kỳ hàm tổng quát nào ghi `fn f<M: Monoid>` đều tự động được quyền gọi `.compose(...)`, `.invert()` (nếu đòi `Group`), hoặc truyền `M` vào các hàm chỉ đòi `Semigroup` như `combine_non_empty`.
   - Ràng buộc `Sized` bắt buộc phải có vì `fn empty() -> Self` trả về một giá trị sở hữu `Self` trên khung ngăn xếp (*Stack*) của hàm gọi — mà mọi giá trị trả về trực tiếp qua thanh ghi hoặc Stack trong Rust bắt buộc phải có kích thước biết trước lúc biên dịch (không thể áp dụng trực tiếp lên kiểu không cố định kích thước như `str` hay `[u8]`).

3. **Cái giá của thiết kế nhận `self`: Quyền `R/W/O` khi kiểm chứng luật**:
   Hãy theo dõi dấu vết quyền truy cập **`R / W / O`** (*Aquascope / Brown Ownership Trace*) khi so sánh đường ống gộp thật với hàm kiểm chứng luật:

```text
VẾT QUYỀN TRUY CẬP (AQUASCOPE R/W/O) & TÁI SỬ DỤNG BỘ ĐỆM HEAP

[A] Đường ống gộp `combine_all` trên `String` (Nhận `self` theo giá trị = TỐI ƯU BỘ NHỚ):
    acc = String::from("Rust ")      // acc: [ R  W  O ] -> Heap: [R|u|s|t| |_,_,_] (cap=8)
    item = String::from("2024")      // item: [ R  W  O ] -> Heap: [2|0|2|4]
    acc = acc.compose(item);         // Quyền O của cả `acc` và `item` chuyển vào `compose`:
                                     //   • `self.push_str(&other)` ghi thẳng vào Heap cũ của `acc`!
                                     //   • `other` bị Drop cuối `compose`, trả lại Heap [2|0|2|4].
                                     //   • Giá trị trả về tiếp tục giữ vùng đệm cũ nếu đủ cap!

[B] Trong hàm kiểm chứng luật `verify_associativity`:
    let (a, b, c) = ...;             // a, b, c đều giữ quyền [ R  W  O ]
    // Nếu viết trực tiếp: `let left = a.compose(b).compose(c);`
    //   -> `a`, `b`, `c` ĐỀU MẤT HẾT QUYỀN [ -  -  - ] (moved)!
    //   -> Dòng sau viết `a.compose(...)` lập tức bị `rustc` chặn bằng lỗi E0382!
    // Giải pháp chuẩn mực: ràng buộc `M: Clone` trong bộ kiểm thử luật:
    let left  = a.clone().compose(b.clone()).compose(c.clone()); // Chỉ dùng bản sao ở nhánh trái
    let right = a.clone().compose(b.clone().compose(c.clone())); // `a`, `b`, `c` gốc vẫn còn để báo cáo phản ví dụ!
```

Chú ý chi tiết sắc bén ở nhánh `[B]`: trong hàm `verify_associativity` của `code/ch18/src/main.rs`, ngay cả ở nhánh `right` ta cũng gọi `.clone()` để giữ nguyên bộ ba `(a, b, c)` gốc — nhờ đó nếu `left != right`, hàm vẫn còn đủ quyền sở hữu để đóng gói `(a, b, c)` trả ra trong struct báo lỗi `LawViolation { initial_witness: (a, b, c), ... }`!

---

### 3. Tính nhất quán (`E0119`), Quy tắc Mồ côi (`E0117`) & Kiểu bọc Chi phí Bằng không (`Newtype`)

Một câu hỏi tự nhiên khi mới thiết kế `trait Monoid` là: *"Tại sao không cài đặt thẳng `impl Monoid for i64` cho ngắn gọn?"*

Câu trả lời cho thấy sự chặt chẽ của hệ thống kiểu Rust so với nhiều ngôn ngữ khác. Kiểu số nguyên `i64` có ít nhất **bốn** cấu trúc vị nhóm hoàn toàn tự nhiên và thường xuyên dùng chung trong cùng một chương trình: cộng (`0`), nhân (`1`), cực đại (`i64::MIN`), và cực tiểu (`i64::MAX`). Trong Rust, nguyên tắc **Tính nhất quán (*Coherence*)** đòi hỏi tại mọi điểm gọi `M::empty()` hoặc `x.compose(y)`, chỉ được phép tồn tại **tối đa một cài đặt duy nhất** cho cặp `(Trait, Type)`. Nếu bạn viết hai khối `impl Semigroup for i64` khác nhau, trình biên dịch lập tức dừng lại với lỗi **`E0119: conflicting implementations of trait 'Semigroup' for type 'i64'`**.

Thậm chí ngay cả khi bạn muốn cài đặt một trait thuộc thư viện ngoài (như `std::fmt::Display` hay `Default`) cho một kiểu cũng nằm ở thư viện ngoài (như `Vec<i64>` hay `f64`), **Quy tắc Mồ côi (*Orphan Rule*)** sẽ chặn đứng bằng lỗi **`E0117`**. Lý do: nếu hai crate độc lập cùng cài `Display for Vec<i64>` theo hai định dạng khác nhau rồi một dự án thứ ba nhập cả hai crate đó vào, trình biên dịch sẽ không thể quyết định chọn bản nào mà không phá vỡ tính kết hợp mô-đun.

Giải pháp chuẩn mực của cả Haskell (`newtype`) lẫn Rust 2024 là **Mẫu Kiểu bọc (*Newtype Pattern*)**: gói kiểu gốc vào một Tuple Struct cục bộ có đúng một trường, gắn thuộc tính **`#[repr(transparent)]`**:

```text
BỐ CỤC ABI & BỘ NHỚ CỦA KIỂU BỌC `#[repr(transparent)]` TRÊN KIẾN TRÚC 64-BIT

  Ở TẦNG KIỂU BIÊN DỊCH (Compile-Time Nominal Types):
    Sum(i64)  ──┐
    Product(i64)├─► Ba kiểu HOÀN TOÀN TÁCH BIỆT! Không cộng nhầm Sum + Product (`E0308`),
    Max(i64)  ──┘   mỗi kiểu mang một `Semigroup`/`Monoid` riêng biệt không đụng `E0119`!

  Ở TẦNG MÃ MÁY & BỘ NHỚ (Runtime ABI Layout):
    Sum(42):       [ 8 byte i64: 0x0000_0000_0000_002A ]  size = 8B, align = 8B (thanh ghi 64-bit)
    Product(42):   [ 8 byte i64: 0x0000_0000_0000_002A ]  size = 8B, align = 8B (thanh ghi 64-bit)
    Dual<Sum>(42): [ 8 byte i64: 0x0000_0000_0000_002A ]  size = 8B, align = 8B (0 byte phụ trội!)
```

Vì `#[repr(transparent)]` bảo đảm với trình biên dịch và ABI hệ thống rằng bố cục bit, kích thước (`size_of`) và độ căn chỉnh (`align_of`) của `Sum(i64)` hay `Dual<Sum>` giống hệt `i64` nguyên thủy, mọi phép bọc và mở bọc (`Sum(x)` và `s.0`) biến mất hoàn toàn sau bước biên dịch — **zero runtime overhead**, không cấp phát Heap, không con trỏ gián tiếp!

Ngoài việc phân tách các vị nhóm số học (`Sum`, `Product`, `Max`, `Min`) và logic (`All`, `Any`), kiểu bọc còn giúp xây dựng những bộ chuyển đổi đại số bậc cao như **`Dual<T>`**. Kiểu bọc `Dual<T>(pub T)` đảo ngược thứ tự hai toán hạng khi gộp: `Dual(a).compose(Dual(b))` được định nghĩa thành `Dual(b.compose(a))`. Một tính chất tuyệt đẹp xuất hiện ngay lập tức:
- Nếu `T` là một Vị nhóm không giao hoán (như `String`), `Dual<T>` **vẫn tự động thỏa mãn mọi luật Vị nhóm** nhưng gộp theo chiều ngược lại (`combine_all(["A", "B", "C"].map(Dual))` ra `"CBA"`).
- Cặp vị nhóm `First<T>` (lấy `Some` đầu tiên) và `Last<T>` (lấy `Some` cuối cùng) thực chất là **đối ngẫu của nhau**: `Last(x)` có hành vi đại số y hệt `Dual(First(x))` trên mọi dãy đầu vào!

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Hãy trả lời ba câu hỏi sau dựa trên cơ chế Rust 2024 và kiến trúc `ch18`:

1. Trên máy `64-bit`, giá trị của `std::mem::size_of::<Dual<Dual<Sum>>>()` bằng bao nhiêu byte? Và kết quả của `combine_all(["1", "2", "3"].map(|s| Dual(Dual(s.to_string()))))` là `"123"` hay `"321"`?
2. Tại sao đoạn mã `impl std::fmt::Display for Vec<i64> { ... }` bị chặn bởi `E0117`, trong khi `impl Semigroup for String { ... }` trong `code/ch18/src/main.rs` lại biên dịch hoàn toàn hợp lệ dù `String` cũng là kiểu của thư viện chuẩn `std`?
3. Nếu trong hàm `verify_associativity`, bạn cố tránh `.clone()` bằng cách viết `let left = a.compose(b).compose(c);` trước rồi sau đó viết `let right = a.compose(b.compose(c));`, chuyện gì xảy ra?

- **Phân tích**:
  1. **Kích thước bằng đúng `8` byte và chuỗi kết quả là `"123"`!** Vì `Sum`, `Dual<Sum>` và `Dual<Dual<Sum>>` đều gắn `#[repr(transparent)]`, chúng không thêm một bit thẻ nào nên kích thước luôn bằng `size_of::<i64>() = 8` byte. Ngoài ra, đảo ngược thứ tự hai lần (`Dual` bọc `Dual`) khôi phục đúng thứ tự gốc `(a ⊕ b) -> (b ⊕ a) -> (a ⊕ b)`, nên kết quả trở lại `"123"`.
  2. **Sự khác biệt nằm ở quyền sở hữu Trait đối với Quy tắc Mồ côi (`E0117`)**: Quy tắc mồ côi chỉ cấm khi **cả hai** vế đều nằm ngoài crate hiện tại (`ForeignTrait` cho `ForeignType`). Trong `impl Display for Vec<i64>`, cả `Display` và `Vec<i64>` đều thuộc `std` nên bị `E0117` chặn. Ngược lại, trong `impl Semigroup for String`, trait `Semigroup` được định nghĩa ngay trong chính crate `ch18` (là *local trait*), nên bạn hoàn toàn được phép cài đặt nó cho `String`, `Vec<T>`, `Ordering` hay `BTreeMap<K, V>`.
  3. **Bị `rustc` chặn đứng với lỗi `E0382: use of moved value`!** Vì `Semigroup::compose(self, other)` nhận tham số theo giá trị, ngay sau biểu thức `a.compose(b).compose(c)`, cả ba biến `a`, `b`, `c` (với các kiểu không `Copy` như `String`, `Vec`, `BTreeMap`) đều đã bị di chuyển vào nhánh trái và bị giải phóng; mọi nỗ lực sử dụng lại ở nhánh phải đều vi phạm an toàn bộ nhớ lúc biên dịch.
</details>

---

### 4. Vị nhóm Tích, Vị nhóm Lồng (`BTreeMap`) & Đường ống MapReduce Một lượt (`fold_map`)

Sức mạnh công nghiệp thực sự của Vị nhóm nằm ở **tính chất đóng kín dưới phép ghép tích và phép ánh xạ điểm (*point-wise composition*)**:

1. **Vị nhóm Tích (*Product Monoid*)**:
   Nếu `A` và `B` đều là Nửa nhóm (hoặc Vị nhóm), thì cặp `(A, B)` — và tổng quát hơn là bộ ba `(A, B, C)`, bộ bốn `(A, B, C, D)`, hay một `struct` đặt tên rõ ràng như `EndpointMetrics` — **tự động trở thành Nửa nhóm / Vị nhóm** bằng cách gộp từng thành phần tương ứng:
   - `(a1, b1).compose((a2, b2)) == (a1.compose(a2), b1.compose(b2))`
   - `(A, B)::empty() == (A::empty(), B::empty())`
   Hệ quả hiệu năng cực kỳ lớn: thay vì phải duyệt qua một mảng `10.000.000` bản ghi `AccessRecord` bốn lần riêng biệt (một vòng tính `sum`, một vòng tính `max`, một vòng tính `min`, một vòng kiểm tra `any`), hàm `fold_map(&records, to_stats)` chiếu mỗi bản ghi sang `Stats = (Sum, Max, Min, Any)` và gộp toàn bộ **trong đúng một lượt duyệt tuyến tính duy nhất**. Dữ liệu chỉ được nạp từ RAM vào dòng bộ nhớ đệm `L1 d-cache` một lần, không tạo mảng trung gian, và vẫn giữ nguyên khả năng chia nhỏ song song cho nhiều luồng nhờ tính kết hợp bảo toàn qua từng tọa độ.

2. **Vị nhóm Lồng trên Bảng có Thứ tự (`BTreeMap<K, V>`)**:
   Tình huống phổ biến hơn nữa là tổng hợp *theo từng nhóm khóa* (ví dụ gom thống kê độ trễ và lỗi `5xx` riêng cho từng đường dẫn `/api/orders`, `/api/pay`). Nhiều người nghĩ rằng để `BTreeMap<K, V>` là Vị nhóm thì giá trị `V` cũng phải là Vị nhóm. Nhưng xét kỹ lại, `BTreeMap<K, V>` chỉ cần **`K: Ord` và `V: Semigroup`** (thậm chí không cần `V: Monoid`!):
   - Phần tử đơn vị của `BTreeMap` là **bảng rỗng `BTreeMap::new()`**.
   - Khi gộp `map_a.compose(map_b)`: nếu một khóa `k` chỉ xuất hiện ở một bảng thì giữ nguyên giá trị đó; nếu khóa `k` xuất hiện ở cả hai bảng thì gộp hai giá trị bằng `val_a.compose(val_b)`.
   Vì mọi phép gộp theo từng khóa `k` độc lập đều kế thừa trực tiếp Luật Kết hợp từ `V: Semigroup`, phép gộp toàn bộ hai bảng `ClusterReport = BTreeMap<String, EndpointMetrics>` cũng tuân chặt Luật Kết hợp và Luật Đơn vị! Đặc biệt, dùng `BTreeMap` thay vì `HashMap` còn bảo đảm thứ tự khóa ổn định tuyệt đối mỗi lần chạy và cài đặt sẵn `Eq` bất biến theo nội dung.

3. **Giải bài toán Độ trễ Trung bình bằng `MeanSketch` kết hợp với `fold_map`**:
   Quay lại sự cố mở đầu chương: làm sao tính giá trị trung bình cộng một cách kết hợp được để chạy song song qua `aggregate_routes_sharded`? Quy tắc vàng trong thiết kế vị nhóm thống kê là: **không bao giờ gộp trực tiếp kết quả đã chia (giá trị trung bình), mà hãy mang theo trạng thái thô chưa chia `(tổng, số lượng)`**.
   Cấu trúc `MeanSketch { sum: i128, count: u64 }` cài đặt `Semigroup` bằng `(self.sum + other.sum, self.count + other.count)` và `empty()` là `{ sum: 0, count: 0 }`. Bằng cách dùng `i128` cho tổng vi giây hoặc mili giây nguyên, phép gộp giữ được tính kết hợp chính xác tuyệt đối không bị sai số làm tròn IEEE-754 như `f64`, và chỉ gọi `.mean() -> Option<f64>` ở công đoạn xuất báo cáo cuối cùng — đồng thời trả về `None` văn minh khi `count == 0` thay vì chia cho `0` ra `NaN`.

---

### 5. Vị nhóm Ẩn trong `std`, Luật Setoid (`PartialEq`/`Eq`) & Biến thể `OrderedF64`

Bạn không cần tự định nghĩa `trait Monoid` mới gặp cấu trúc này trong Rust. Thư viện chuẩn `std` cài đặt sẵn phần lớn cấu trúc nhánh 1 của đại số ngay trong các API quen thuộc nhất:

| Ý niệm đại số | Tên gọi trong thư viện chuẩn Rust | Phần tử đơn vị & Luật ẩn bên dưới |
|---|---|---|
| **Phần tử đơn vị** | `Default::default()` | Trả về `0`, `false`, `""`, `Vec::new()`, `None`, `BTreeMap::new()` |
| **Vị nhóm cộng / nhân** | `std::iter::Sum` / `std::iter::Product` | Đứng sau `.sum()` (trả `0` khi rỗng) và `.product()` (trả `1` khi rỗng) |
| **Gộp tập hợp vào đích** | `Extend::extend` | Gộp thêm luồng phần tử mới vào `Vec`, `String`, `BTreeMap`, `HashSet` |
| **Vị nhóm so sánh đa tiêu chí** | `Ordering::then` / `Ordering::then_with` | `Equal.then(x) == x == x.then(Equal)`: đơn vị là `Ordering::Equal`, kết hợp nhưng không giao hoán! |
| **Vị nhóm lựa chọn ưu tiên** | `Option::or` / `Option::or_else` | Chính là `First<T>`: đơn vị là `None`, lấy giá trị `Some` đầu tiên gặp từ trái sang phải |

Bên cạnh Vị nhóm, một bài học kinh điển chứng minh **luật toán học có mặt thật bên trong trình biên dịch Rust** nằm ở cặp trait `PartialEq` / `Eq` (chính là cấu trúc **Setoid** trong [Phụ lục A](./PHU_LUC_A_FANTASY_LAND.md)) và `PartialOrd` / `Ord`:

- **`PartialEq`** chỉ yêu cầu phép `==` thỏa hai tính chất: *Đối xứng* (`a == b => b == a`) và *Bắc cầu* (`a == b && b == c => a == c`).
- **`Eq`** (là một *marker trait* không thêm phương thức nào!) là lời cam kết danh dự với trình biên dịch rằng kiểu dữ liệu còn thỏa mãn thêm **Luật Phản xạ (*Reflexivity*)**: `a == a` luôn luôn đúng với mọi giá trị `a` có thể tạo ra.

Chuẩn số thực IEEE 754 quy định `f64::NAN != f64::NAN` là `true` (tức `nan == nan` trả về `false`). Chỉ vì một giá trị `NaN` đó phá vỡ luật phản xạ, Rust **từ chối cài `Eq` và `Ord` cho `f64`**. Hệ quả thực tế rất khốc liệt và hoàn toàn hợp lý:
1. Bạn không thể đưa `f64` làm khóa cho `HashMap` hay phần tử của `HashSet` (đòi hỏi `Eq + Hash`), vì nếu chèn `NaN` vào bảng băm thì khi tra cứu lại `map.get(&NaN)`, phép so sánh `NaN == NaN` trả `false` khiến phần tử đó trở thành "bóng ma" chiếm RAM vĩnh viễn không bao giờ tìm thấy hay xóa được!
2. Ngay cả với `+0.0` và `-0.0` (khi chưa có `NaN`), chuẩn IEEE 754 lại quy định `+0.0 == -0.0` là `true`, trong khi biểu diễn bit của chúng khác nhau (`0x0000...` vs `0x8000...`). Nếu chỉ ép băm bit thô `.to_bits()`, bạn sẽ vi phạm luật đồng bộ `Eq`–`Hash`: `a == b` nhưng `hash(a) != hash(b)`.

Cách giải quyết sạch sẽ theo đúng tinh thần Rust 2024 là kiểu bọc **`OrderedF64`** (một *Smart Constructor* kiểm chứng ngay ở cổng khởi tạo): hàm `OrderedF64::new(val)` trả về `None` nếu `val.is_nan()`, chuẩn hóa mọi `-0.0` về `+0.0`, rồi dựa vào `f64::total_cmp` và `.to_bits()` chuẩn hóa để khôi phục trọn vẹn `Eq + Ord + Hash` an toàn `100%`!

---

### 6. Đồng cấu (`Homomorphism`) & Kiểm chứng Luật Tự động kèm Thu nhỏ Phản ví dụ (`Shrinking`)

Làm sao nối cây cầu từ dữ liệu thô (`AccessRecord`, `String`) sang thế giới Vị nhóm mà không đánh mất tính đúng đắn khi chạy song song? Câu trả lời nằm ở khái niệm **Đồng cấu Vị nhóm (*Monoid Homomorphism*)**.

Một hàm ánh xạ $h: A \to B$ giữa hai Vị nhóm $(A, \oplus, e_A)$ và $(B, \otimes, e_B)$ được gọi là một đồng cấu nếu nó **bảo toàn cả phép gộp lẫn phần tử đơn vị**:
- $h(e_A) = e_B$ (ánh xạ rỗng ra rỗng)
- $h(a \oplus b) = h(a) \otimes h(b)$ (gộp trước rồi ánh xạ bằng với ánh xạ từng mảnh rồi gộp!)

Đó chính xác là phương trình toán học đứng sau mô hình **MapReduce** (`fold_map`):
- Hàm `String::len` ánh xạ từ `(String, +)` sang `(Sum, +)` là một đồng cấu chuẩn mực, vì `"".len() == 0` và `(a + b).len() == a.len() + b.len()`.
- Hàm `fold_map(&records, to_stats)` là một đồng cấu từ `(Vec<AccessRecord>, append)` sang `(Stats, compose)`: bạn có thể gộp toàn bộ danh sách nhật ký trước rồi mới tính `Stats`, hoặc tính `Stats` trên từng mảnh nhật ký rời rồi ghép các `Stats` lại — hai kết quả luôn trùng khít!
- Ngược lại, hàm `|s: String| Sum(s.trim().len() as i64)` **không** phải đồng cấu vì `("a " + " b").trim().len() == 4`, trong khi `"a ".trim().len() + " b".trim().len() == 1 + 1 == 2`!

Bởi vì trình biên dịch Rust kiểm tra chặt chữ ký kiểu (`trait bounds`) nhưng **không thể kiểm tra đẳng thức đại số** của thân hàm người dùng tự viết, mọi cài đặt `Semigroup`, `Monoid`, `Group` và đồng cấu đều phải được bảo chứng bằng **Kiểm thử theo Tính chất (*Property-Based Testing*)**:
1. Thay vì viết vài test ví dụ tĩnh (`2 + 3 == 5`), ta dùng bộ sinh số giả ngẫu nhiên tất định (*Deterministic LCG PRNG* theo hằng số Knuth MMIX trong `Generator`) để sinh hàng trăm bộ ba `(a, b, c)` kiểm tra đẳng thức tổng quát với mọi trường hợp biên.
2. Khi phát hiện một bộ giá trị làm sai luật — chẳng hạn `(-166, -474, 38)` cho `BrokenSub` hoặc `NaiveMean` — bộ **Thu nhỏ Phản ví dụ (*Counterexample Shrinker*)** sẽ liên tục rút các số hạng tiến về `0` (`shrink_i64_toward_zero`) chừng nào phép kiểm tra vẫn còn sai. Kết quả thu được không còn là con số ngẫu nhiên khó đọc, mà là bằng chứng tối giản nhất có thể: `(0, 0, 1)` chứng minh phép trừ không kết hợp (`(0 - 0) - 1 = -1 != 0 - (0 - 1) = 1`), và `(0, 0, 2)` chứng minh phép trung bình từng cặp gãy luật (`((0+0)/2 + 2)/2 = 1 != (0 + (0+2)/2)/2 = 0`)! Trong các dự án lớn, hai crate `proptest` và `quickcheck` tự động hóa cơ chế thu nhỏ tương tự cho mọi kiểu dữ liệu phức tạp.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Quan sát hai phép biến đổi sau trên kiểu `(String, +)` sang `(Sum, +)` và một phép thu nhỏ phản ví dụ:

1. Cho `h1(s: String) -> Sum { Sum(s.len() as i64 + 1) }`. Hàm `h1` có phải là đồng cấu vị nhóm hay không? Nếu không, nó vi phạm đẳng thức nào ngay từ đầu?
2. Cho `h2(s: String) -> Sum { Sum(s.bytes().filter(|&b| b == b'\n').count() as i64) }` (đếm số dòng xuống dòng). Hàm `h2` có phải đồng cấu vị nhóm để chia mảnh đếm số dòng log song song hay không?
3. Với `BrokenSub` (phép trừ), bộ sinh ngẫu nhiên tìm được bộ ba ban đầu `(100, -40, 25)`. Nếu thuật toán thu nhỏ thử gán từng thành phần về `0`, thứ tự thu nhỏ `(0, -40, 25)` -> `(0, 0, 25)` -> `(0, 0, 1)` dừng lại ở đâu và tại sao không thu nhỏ được về `(0, 0, 0)`?

- **Phân tích**:
  1. **`h1` KHÔNG phải đồng cấu vị nhóm**: Nó vi phạm ngay điều kiện phần tử đơn vị `h1("") == Sum(1) != Sum::empty() == Sum(0)`, đồng thời cũng vi phạm phép gộp vì `h1("a" + "b") = 3 != h1("a") + h1("b") = 2 + 2 = 4`.
  2. **`h2` LÀ đồng cấu vị nhóm hoàn hảo**: `h2("") == Sum(0)` và vì ký tự xuống dòng `b'\n'` là đơn byte ASCII (`0x0A`) không bao giờ nằm tách đôi giữa biên nối hai chuỗi UTF-8 hợp lệ, số lượng byte `b'\n'` trong `a + b` luôn bằng tổng số lượng trong `a` cộng với trong `b`. Nhờ vậy ta hoàn toàn đếm số dòng trong tệp `10 GB` bằng cách cắt tùy ý giữa ranh giới chuỗi hợp lệ và chạy song song trên mọi nhân CPU!
  3. **Dừng lại tại `(0, 0, 1)` (hoặc tương đương tối giản có `c != 0`)**: Kiểm tra tại `(0, -40, 25)`: `(0 - (-40)) - 25 = 15 != 0 - (-40 - 25) = 65` (còn sai -> chấp nhận thu `a -> 0`). Thử `b -> 0`: `(0 - 0) - 25 = -25 != 0 - (0 - 25) = 25` (vẫn sai -> chấp nhận thu `b -> 0`). Thử `c -> 0`: `(0 - 0) - 0 = 0 == 0` (hết sai -> từ chối `0`, chia đôi dần `25 -> 12 -> 6 -> 3 -> 1` và giữ `1` vì `-1 != 1`!). Tại `(0, 0, 1)`, bất kỳ nỗ lực thu nhỏ tiếp thành phần nào về `0` đều làm đẳng thức đúng trở lại, nên `(0, 0, 1)` là phản ví dụ tối giản (*minimal counterexample*).
</details>

---

### 7. Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

Bảng dưới đây đối chiếu cách **Rust 2024** thiết kế và thực thi các cấu trúc đại số kèm kiểm chứng luật so với **C/C++** và nhóm **Python / JavaScript / Go**:

| Khía cạnh thiết kế | `C / C++` | `Python / JavaScript / Go` | `Rust 2024` |
|---|---|---|---|
| **Biểu diễn đại số & Đa nghĩa** | C++ dùng `concepts` / nạp chồng toán tử (`operator+`), dễ xung đột ẩn nếu dùng chung trên `int64_t` | Python/JS dựa vào duck-typing động; Go thiếu toán tử nạp chồng, phải truyền closure hàm riêng lẻ | **Trait + Newtype `#[repr(transparent)]`**: phân tách rõ `Sum`/`Product`/`Max`, `0` byte chi phí ABI |
| **Quyền sở hữu khi gộp** | Dễ copy toàn bộ `std::string` nếu viết `operator+` không cẩn thận chuyển move rvalue | Tạo chuỗi/mảng mới trên Heap do chuỗi bất biến và gom rác GC, áp lực GC lớn khi gộp nhiều mảnh | **`compose(self, other)` tái sử dụng Heap**: `push_str` / `append` gộp tại chỗ, ngăn dùng lại biến đã move (`E0382`) |
| **Gộp nhiều chỉ số & Song song** | OpenMP / `std::reduce` không kiểm tra *data race* hoặc bất biến chia sẻ lúc biên dịch | Python vướng GIL; JS đơn luồng; Go chia goroutine dễ quên khóa hoặc nhầm lẫn biến chia sẻ | **Product Monoid + `fold_map` + `combine_tree`**: 1 lượt duyệt thân thiện L1 cache, song song an toàn |
| **Luật tương đương & `NaN`** | `std::unordered_map<double, ...>` biên dịch bình thường nhưng **UB/hỏng tra cứu** khi lọt `NaN` | JS `NaN !== NaN` và Python `float('nan')` tạo khóa rác kẹt cứng trong `Set`/`dict` | **Tách đôi `PartialEq` và `Eq`**: chặn `f64` khỏi `HashMap`/`HashSet` từ lúc biên dịch, dùng `OrderedF64` khôi phục |
| **Kiểm chứng luật** | Dựa vào kỷ luật bình duyệt mã hoặc tự viết test đơn vị rời rạc | Dùng thư viện `hypothesis` (Python) / `fast-check` (JS), kiểm tra lúc chạy | **Property-Based Testing + Shrinking** (`proptest` / bộ LCG thuần `std`) gắn chặt vào `cargo test` |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Thiết kế `Semigroup::compose(&self, &Self)` gây cấp phát Heap lặp lại thay vì nhận `self`**:
   - ❌ **Đối mẫu**: Định nghĩa `fn compose(&self, other: &Self) -> Self` và gọi `format!("{}{}", self, other)` hoặc `self.clone()` bên trong vòng gấp, khiến việc nối `N` chuỗi hay mảng tăng dần cấp phát và sao chép lại $O(N^2)$ byte trên Heap.
   - ✅ **Chuẩn mực**: Dùng **`fn compose(mut self, other: Self) -> Self`** cho phép `String::push_str` và `Vec::append` tái sử dụng dung lượng Heap sẵn có của `self` với độ phức tạp khấu hao $O(N)$, và chỉ gọi `.clone()` có chủ đích bên trong các bài kiểm thử luật.
2. **Duyệt nhiều lượt hoặc gộp trực tiếp tỷ lệ/trung bình làm gãy Luật Kết hợp**:
   - ❌ **Đối mẫu**: Chạy 4 vòng lặp riêng lẻ qua `Vec<AccessRecord>` để tính tổng, min, max, lỗi; hoặc chia trung bình sớm `(a + b) / 2` hay dùng `saturating_add` / `f64` rồi đẩy sang MapReduce phân mảnh.
   - ✅ **Chuẩn mực**: Ghép các chỉ số thành **Vị nhóm Tích** `(Sum, Max, Min, Any)` hoặc `EndpointMetrics` (dùng `MeanSketch { sum: i128, count: u64 }` giữ tổng nguyên đến bước xuất cuối) để hoàn thành toàn bộ thống kê trong **1 lượt duyệt** `fold_map`, bảo đảm bất biến với mọi kích thước phân mảnh.
3. **Cố cài trait hai lần lên cùng một kiểu gốc hoặc vi phạm Quy tắc Mồ côi**:
   - ❌ **Đối mẫu**: Viết nhiều `impl Monoid for i64` (`E0119`), hoặc cài đặt `Display`/`Hash`/`Eq` trực tiếp lên `Vec<T>` hay `f64` (`E0117`).
   - ✅ **Chuẩn mực**: Tạo **Kiểu bọc `#[repr(transparent)]`** riêng cho từng ngữ nghĩa (`Sum`, `Product`, `Dual`, `OrderedF64`), vừa loại bỏ hoàn toàn lỗi biên dịch `E0119`/`E0117`, vừa bảo toàn kích thước bộ nhớ giống hệt kiểu gốc.
4. **Dùng `float` thô làm khóa hoặc tin vào trực giác thay vì chạy kiểm thử luật**:
   - ❌ **Đối mẫu**: Ép kiểu so sánh `f64` bằng `partial_cmp(...).unwrap()`, hoặc tự viết phép gộp tùy chỉnh mà không viết test kiểm chứng `(a ⊕ b) ⊕ c == a ⊕ (b ⊕ c)` và `e ⊕ a == a == a ⊕ e`.
   - ✅ **Chuẩn mực**: Dùng **Smart Constructor** như `OrderedF64::new` chặn `NaN` và chuẩn hóa `-0.0` ngay cổng vào; đồng thời biến mọi luật Semigroup/Monoid/Group/Homomorphism thành unit test tự động chạy bằng `cargo test`.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Hãy chạy tuần tự 5 thí nghiệm độc lập dưới đây để quan sát tận mắt từng cơ chế đại số từ trait cơ bản, kiểu bọc `0` chi phí, MapReduce phân mảnh, vị nhóm ẩn của `std` cho tới bộ thu nhỏ phản ví dụ:

### Thí nghiệm 1: Nền tảng `Semigroup`, `Monoid`, `NonEmptyVec` (không đơn vị) và `Dual`

```rust
pub trait Semigroup {
    fn compose(self, other: Self) -> Self;
}

pub trait Monoid: Semigroup + Sized {
    fn empty() -> Self;
}

pub fn combine_all<M: Monoid>(items: impl IntoIterator<Item = M>) -> M {
    items.into_iter().fold(M::empty(), |acc, x| acc.compose(x))
}

impl Semigroup for String {
    fn compose(mut self, other: Self) -> Self {
        self.push_str(&other);
        self
    }
}
impl Monoid for String {
    fn empty() -> Self {
        String::new()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct NonEmptyVec<T>(T, Vec<T>);

impl<T> Semigroup for NonEmptyVec<T> {
    fn compose(mut self, mut other: Self) -> Self {
        self.1.push(other.0);
        self.1.append(&mut other.1);
        self
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Dual<T>(T);

impl<T: Semigroup> Semigroup for Dual<T> {
    fn compose(self, other: Self) -> Self {
        Dual(other.0.compose(self.0))
    }
}
impl<T: Monoid> Monoid for Dual<T> {
    fn empty() -> Self {
        Dual(T::empty())
    }
}

fn main() {
    let joined = combine_all(["Rust ", "2024"].map(String::from));
    let reversed = combine_all(["A", "B", "C"].map(|s| Dual(s.to_string())));
    let empty_str: Vec<String> = Vec::new();
    assert_eq!(joined, "Rust 2024");
    assert_eq!(reversed.0, "CBA");
    assert_eq!(combine_all(empty_str), "");

    let ne = [NonEmptyVec(1, vec![2]), NonEmptyVec(3, vec![])]
        .into_iter()
        .reduce(|a, b| a.compose(b));
    assert_eq!(ne, Some(NonEmptyVec(1, vec![2, 3])));
    println!("Thí nghiệm 1: joined={joined}, dual={}, ne={ne:?}", reversed.0);
}
```

### Thí nghiệm 2: Kiểu bọc `#[repr(transparent)]` (`Sum`, `Product`, `Group`) và Zero-Cost ABI

```rust
use std::mem::{align_of, size_of};

pub trait Semigroup {
    fn compose(self, other: Self) -> Self;
}
pub trait Monoid: Semigroup + Sized {
    fn empty() -> Self;
}
pub trait Group: Monoid {
    fn invert(self) -> Self;
}

#[repr(transparent)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Sum(i64);

impl Semigroup for Sum {
    fn compose(self, other: Self) -> Self {
        Sum(self.0.wrapping_add(other.0))
    }
}
impl Monoid for Sum {
    fn empty() -> Self {
        Sum(0)
    }
}
impl Group for Sum {
    fn invert(self) -> Self {
        Sum(self.0.wrapping_neg())
    }
}

#[repr(transparent)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Product(i64);

impl Semigroup for Product {
    fn compose(self, other: Self) -> Self {
        Product(self.0.wrapping_mul(other.0))
    }
}
impl Monoid for Product {
    fn empty() -> Self {
        Product(1)
    }
}

fn main() {
    assert_eq!(size_of::<Sum>(), size_of::<i64>());
    assert_eq!(align_of::<Product>(), align_of::<i64>());

    let s = Sum(42);
    assert_eq!(s.compose(s.invert()), Sum::empty());
    let edge = Sum(i64::MIN);
    assert_eq!(edge.compose(edge.invert()), Sum::empty());

    let empty_prod = Vec::<Product>::new().into_iter().fold(Product::empty(), Semigroup::compose);
    assert_eq!(empty_prod, Product(1));
    println!("Thí nghiệm 2: size(Sum)={}B, edge⊕inv={:?}, empty_prod={:?}",
        size_of::<Sum>(), edge.compose(edge.invert()), empty_prod);
}
```

### Thí nghiệm 3: Vị nhóm Tích `(A, B, C, D)`, `BTreeMap` Lồng & `combine_tree` Phân mảnh

```rust
use std::collections::BTreeMap;

pub trait Semigroup {
    fn compose(self, other: Self) -> Self;
}
pub trait Monoid: Semigroup + Sized {
    fn empty() -> Self;
}

impl<A: Semigroup, B: Semigroup> Semigroup for (A, B) {
    fn compose(self, other: Self) -> Self {
        (self.0.compose(other.0), self.1.compose(other.1))
    }
}
impl<A: Monoid, B: Monoid> Monoid for (A, B) {
    fn empty() -> Self {
        (A::empty(), B::empty())
    }
}
impl<K: Ord, V: Semigroup> Semigroup for BTreeMap<K, V> {
    fn compose(mut self, other: Self) -> Self {
        for (k, v) in other {
            if let Some(prev) = self.remove(&k) {
                self.insert(k, prev.compose(v));
            } else {
                self.insert(k, v);
            }
        }
        self
    }
}
impl<K: Ord, V: Semigroup> Monoid for BTreeMap<K, V> {
    fn empty() -> Self {
        BTreeMap::new()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Sum(i64);
impl Semigroup for Sum {
    fn compose(self, other: Self) -> Self { Sum(self.0 + other.0) }
}
impl Monoid for Sum {
    fn empty() -> Self { Sum(0) }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Max(i64);
impl Semigroup for Max {
    fn compose(self, other: Self) -> Self { Max(self.0.max(other.0)) }
}
impl Monoid for Max {
    fn empty() -> Self { Max(i64::MIN) }
}

fn combine_tree<M: Monoid + Clone>(slice: &[M]) -> M {
    match slice {
        [] => M::empty(),
        [x] => x.clone(),
        _ => {
            let mid = slice.len() / 2;
            combine_tree(&slice[..mid]).compose(combine_tree(&slice[mid..]))
        }
    }
}

fn main() {
    let events = [("GET /a", 12), ("POST /b", 90), ("GET /a", 45), ("GET /a", 20)];
    let maps: Vec<BTreeMap<&str, (Sum, Max)>> = events
        .iter()
        .map(|&(k, ms)| BTreeMap::from([(k, (Sum(ms), Max(ms)))]))
        .collect();

    let tree_res = combine_tree(&maps);
    assert_eq!(tree_res["GET /a"], (Sum(77), Max(45)));
    assert_eq!(tree_res["POST /b"], (Sum(90), Max(90)));
    println!("Thí nghiệm 3: {:?}", tree_res);
}
```

### Thí nghiệm 4: Vị nhóm `std` (`Ordering::then`) & Setoid `f64::NAN` vs `OrderedF64`

```rust
use std::cmp::Ordering;
use std::collections::HashSet;
use std::hash::{Hash, Hasher};

#[repr(transparent)]
#[derive(Debug, Clone, Copy)]
struct OrderedF64(f64);

impl OrderedF64 {
    fn new(v: f64) -> Option<Self> {
        if v.is_nan() { None } else if v == 0.0 { Some(Self(0.0)) } else { Some(Self(v)) }
    }
}
impl PartialEq for OrderedF64 {
    fn eq(&self, other: &Self) -> bool { self.0.to_bits() == other.0.to_bits() }
}
impl Eq for OrderedF64 {}
impl PartialOrd for OrderedF64 {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> { Some(self.cmp(other)) }
}
impl Ord for OrderedF64 {
    fn cmp(&self, other: &Self) -> Ordering { self.0.total_cmp(&other.0) }
}
impl Hash for OrderedF64 {
    fn hash<H: Hasher>(&self, state: &mut H) { self.0.to_bits().hash(state); }
}

fn main() {
    // 1. Ordering::then với Ordering::Equal là phần tử đơn vị
    let mut rows = [("B", 2u8), ("A", 5), ("A", 1)];
    rows.sort_by(|x, y| Ordering::Equal.then(x.0.cmp(y.0)).then(y.1.cmp(&x.1)));
    assert_eq!(rows, [("A", 5), ("A", 1), ("B", 2)]);

    // 2. Luật phản xạ bị phá vỡ ở f64::NAN nhưng khôi phục trong OrderedF64
    let nan = f64::NAN;
    #[allow(clippy::eq_op)]
    let same = nan == nan;
    assert!(!same);
    assert!(OrderedF64::new(nan).is_none());

    let mut set = HashSet::new();
    set.insert(OrderedF64::new(-0.0).unwrap());
    assert!(set.contains(&OrderedF64::new(0.0).unwrap()));
    println!("Thí nghiệm 4: sorted={rows:?}, NaN==NaN is {same}, OrderedF64 set len={}", set.len());
}
```

### Thí nghiệm 5: Kiểm chứng Đồng cấu & Bộ Thu nhỏ Phản ví dụ (*Counterexample Shrinking*)

```rust
pub trait Semigroup {
    fn compose(self, other: Self) -> Self;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct BrokenSub(i64);
impl Semigroup for BrokenSub {
    fn compose(self, other: Self) -> Self {
        Self(self.0.wrapping_sub(other.0))
    }
}

fn shrink_toward_zero(x: i64) -> Vec<i64> {
    if x == 0 { return Vec::new(); }
    let mut out = vec![0];
    if x / 2 != 0 && x / 2 != x { out.push(x / 2); }
    if x - x.signum() != 0 && x - x.signum() != x / 2 { out.push(x - x.signum()); }
    out
}

fn main() {
    let fails = |a: i64, b: i64, c: i64| {
        BrokenSub(a).compose(BrokenSub(b)).compose(BrokenSub(c))
            != BrokenSub(a).compose(BrokenSub(b).compose(BrokenSub(c)))
    };

    let (mut a, mut b, mut c) = (-166, -474, 38);
    assert!(fails(a, b, c));
    loop {
        let mut shrunk = false;
        for cand in shrink_toward_zero(a) {
            if fails(cand, b, c) { a = cand; shrunk = true; break; }
        }
        if shrunk { continue; }
        for cand in shrink_toward_zero(b) {
            if fails(a, cand, c) { b = cand; shrunk = true; break; }
        }
        if shrunk { continue; }
        for cand in shrink_toward_zero(c) {
            if fails(a, b, cand) { c = cand; shrunk = true; break; }
        }
        if !shrunk { break; }
    }
    assert_eq!((a, b, c), (0, 0, 1));
    println!("Thí nghiệm 5: Phản ví dụ tối giản cho phép trừ = ({a}, {b}, {c})");
}
```

> **Mã nguồn chuẩn thực hành đầy đủ (`code/ch18/src/main.rs`)**: Thuần `std` Rust 2024, khóa chặt an toàn bộ nhớ (`#![forbid(unsafe_code)]`), `0` `#[allow(dead_code)]`, chạy tất định ngoại tuyến và đi kèm **24 unit tests** kiểm chứng toàn bộ luật đại số, thu nhỏ phản ví dụ và đường ống MapReduce phân mảnh. Chạy `cd code && cargo run -p ch18` và `cd code && cargo test -p ch18` để thực thi.

### Giải phẫu Kiến trúc Crate `ch18` & Bất biến Cần Kiểm chứng

Crate `code/ch18/src/main.rs` tổ chức toàn bộ lý thuyết đại số và kiểm chứng tính chất thành ba mô-đun công khai (tái xuất qua facade `pub use` ở gốc crate):

1. **Mô-đun `algebra` (Phân cấp Trait, Newtype `#[repr(transparent)]` & Bộ gộp Cây)**:
   - Ba trait `Semigroup`, `Monoid: Semigroup + Sized` và `Group: Monoid`, kết hợp ba hàm tổng quát: `combine_all`, `fold_map`, `combine_tree` (chia cây cân bằng $O(\log N)$ — `test_13`), và `combine_non_empty` (dành cho Nửa nhóm không có đơn vị).
   - Cài đặt vị nhóm cho các kiểu chuẩn (`String`, `Vec<T>`, `Ordering`, `BTreeMap<K, V: Semigroup>` — `test_05`, `test_09`, `test_10`) và bộ vị nhóm tích `(A, B)`, `(A, B, C)`, `(A, B, C, D)` (`test_11`).
   - Đầy đủ kiểu bọc `#[repr(transparent)]`: `Sum` (đạt tới `Group` trên vành $\mathbb{Z}/2^{64}\mathbb{Z}$ xử lý an toàn cả `i64::MIN` — `test_01`, `test_02`), `Product` (`test_03`), `Max`, `Min`, `All`, `Any` (`test_04`), `First<T>`, `Last<T>`, `Dual<T>` (`test_06`, `test_07`), cùng `NonEmptyVec<T>` (`Semigroup` không có `Monoid` — `test_08`), `MeanSketch` (`test_12`), và `OrderedF64` (`test_24`). Kiểm chứng `size_of` và `align_of` bằng `0` chi phí phụ trội tại `test_14`.
2. **Mô-đun `telemetry` (Hệ thống Tổng hợp Nhật ký Phân mảnh MapReduce)**:
   - `AccessRecord::new` kiểm chứng bất biến ở ranh giới khởi tạo: chặn đường dẫn rỗng (`EmptyPath`), mã HTTP ngoài `100..=599` (`InvalidStatus`), độ trễ âm (`NegativeLatency`) (`test_15`).
   - Hai mức tổng hợp: `Stats = (Sum, Max, Min, Any)` qua `to_stats` và `EndpointMetrics` (gồm `MeanSketch`, `Max`, `Min`, `Sum`, `Any`) bọc trong `ClusterReport = BTreeMap<String, EndpointMetrics>`.
   - `aggregate_sharded` và `aggregate_routes_sharded` cắt dữ liệu theo bất kỳ kích thước mảnh `shard_size > 0` nào (trả `Err(LogError::ZeroShardSize)` nếu bằng `0`), tính `fold_map` từng mảnh rồi ghép bằng `combine_tree` — chứng minh khớp bit-với-bit so với duyệt tuần tự một lượt (`test_16`, `test_17`).
3. **Mô-đun `laws` (Kiểm chứng Tính chất, Đồng cấu, Thu nhỏ Phản ví dụ & Setoid)**:
   - `Generator` dùng bộ sinh Knuth MMIX 64-bit tất định theo `seed`.
   - Bộ hàm `verify_associativity`, `verify_identity`, `verify_group_inverse`, `verify_commutativity`, `verify_homomorphism` (`test_18`, `test_19`) và `check_reflexivity` trả về `LawResult<...>` (`Result<(), Box<LawViolation<...>>>`) giàu ngữ cảnh (giữ nhánh `Ok(())` gọn đúng `8` byte nhờ tối ưu con trỏ rỗng NPO) thay vì chỉ in chuỗi.
   - `find_and_shrink_associativity_failure` tự động phát hiện và rút gọn phản ví dụ qua `shrink_i64_toward_zero`, bắt gọn ba cái bẫy thực chiến: `BrokenSub` (`test_20`), `NaiveMean` (giao hoán nhưng không kết hợp — `test_21`), `SaturatingSum` (gãy ở biên `i64::MAX` — `test_22`), bên cạnh chứng minh cộng `f64` không kết hợp chặt (`test_23`) và `f64::NAN` phá luật phản xạ (`test_24`).

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục nhanh |
|---|---|---|---|
| **E0119** | `conflicting implementations of trait 'Semigroup' for type 'i64'` | Cài đặt cùng một trait hai lần lên cùng một kiểu gốc (ví dụ `i64` vừa làm phép cộng vừa làm phép nhân). | Tách mỗi ngữ nghĩa thành một kiểu bọc `#[repr(transparent)]` riêng (`Sum(i64)`, `Product(i64)`). |
| **E0117** | `only traits defined in the current crate can be implemented for types defined outside of the crate` | Vi phạm **Quy tắc Mồ côi**: cố cài trait của thư viện ngoài (`Display`, `Default`) cho kiểu của thư viện ngoài (`Vec<i64>`). | Bọc kiểu ngoài bằng một kiểu bọc cục bộ trong crate của bạn, rồi cài trait cho kiểu bọc đó. |
| **E0277** | `the trait bound 'NonEmptyOnly: Monoid' is not satisfied` | Gọi hàm đòi `Monoid` (như `combine_all`) trên kiểu mới cài `Semigroup`, hoặc quên cài siêu trait `Semigroup` khi viết `impl Monoid`. | Bổ sung `impl Monoid` nếu có đơn vị hợp lệ; nếu không (như `NonEmptyVec`), chuyển sang `combine_non_empty`. |
| **E0382** | `use of moved value: 'a'` | Dùng lại biến `a` sau khi `a.compose(b)` đã tiêu thụ quyền sở hữu `self` (rất hay gặp khi viết biểu thức kiểm tra hai vế luật). | Thêm ràng buộc `M: Clone` vào hàm kiểm chứng luật và gọi `a.clone()` trước khi đưa vào `compose`. |
| **E0507** | `cannot move out of a shared reference` | Gọi `.compose(...)` nhận `self` trực tiếp trên giá trị giải tham chiếu `*item` phía sau tham chiếu chia sẻ `&T` (ví dụ khi duyệt `.iter()`). | Đổi sang `.into_iter()` nếu sở hữu cả tập hợp, hoặc gọi `.clone()` / chiếu sang Newtype `Copy` (`to_stats`). |

### Chẩn đoán Thực tế cho `E0119`, `E0117`, `E0277`, `E0382` và `E0507`

Đoạn mã minh họa dưới đây cố ý kích hoạt các lỗi xung đột trait, quy tắc mồ côi và thiếu siêu trait (đánh dấu `rust,ignore` để tách khỏi khối biên dịch chuẩn):

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI E0119, E0117 VÀ E0277:
impl Semigroup for i64 {
    fn compose(self, other: Self) -> Self { self + other }
}
impl Semigroup for i64 {
    fn compose(self, other: Self) -> Self { self * other }
}

impl std::fmt::Display for Vec<i64> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}", self)
    }
}

struct NonEmptyOnly(i64);
impl Semigroup for NonEmptyOnly {
    fn compose(self, other: Self) -> Self { NonEmptyOnly(self.0 + other.0) }
}
```

Đầu ra chẩn đoán nguyên văn từ `rustc --edition 2024`:

```text
error[E0119]: conflicting implementations of trait `Semigroup` for type `i64`
  --> src/main.rs:16:1
   |
13 | impl Semigroup for i64 {
   | ---------------------- first implementation here
...
16 | impl Semigroup for i64 {
   | ^^^^^^^^^^^^^^^^^^^^^^ conflicting implementation for `i64`

error[E0117]: only traits defined in the current crate can be implemented for types defined outside of the crate
  --> src/main.rs:20:1
   |
20 | impl fmt::Display for Vec<i64> {
   | ^^^^^^^^^^^^^^^^^^^^^^--------
   |                       |
   |                       `Vec` is not defined in the current crate
   |
   = note: impl doesn't have any local type before any uncovered type parameters
   = note: for more information see https://doc.rust-lang.org/reference/items/implementations.html#orphan-rules
   = note: define and implement a trait or new type instead

error[E0277]: the trait bound `NonEmptyOnly: Monoid` is not satisfied
  --> src/main.rs:38:6
   |
38 |     (combine_all([NonEmptyOnly(1)]), items[0])
   |      ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ unsatisfied trait bound
   |
help: the trait `Monoid` is not implemented for `NonEmptyOnly`
  --> src/main.rs:26:1
   |
26 | struct NonEmptyOnly(i64);
   | ^^^^^^^^^^^^^^^^^^^
```

Và khi dùng lại biến đã bị `compose(self, other)` di chuyển (`E0382`) hoặc cố di chuyển từ tham chiếu `&String` (`E0507`):

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI E0382 VÀ E0507:
fn broken_laws(items: &[String]) -> String {
    let a = String::from("x");
    let b = String::from("y");
    let c = String::from("z");
    let left = a.compose(b).compose(c);
    let _again = a;
    let _first = (*items.first().unwrap()).compose(left);
    _first
}
```

```text
error[E0382]: use of moved value: `a`
  --> src/main.rs:16:18
   |
12 |     let a = String::from("x");
   |         - move occurs because `a` has type `String`, which does not implement the `Copy` trait
...
15 |     let left = a.compose(b).compose(c);
   |                  ---------- `a` moved due to this method call
16 |     let _again = a;
   |                  ^ value used here after move
   |
note: `Semigroup::compose` takes ownership of the receiver `self`, which moves `a`
  --> src/main.rs:2:16
   |
 2 |     fn compose(self, other: Self) -> Self;
   |                ^^^^
help: you can `clone` the value and consume it, but this might not be your desired behavior
   |
15 |     let left = a.clone().compose(b).compose(c);
   |                 ++++++++

error[E0507]: cannot move out of a shared reference
  --> src/main.rs:17:18
   |
17 |     let _first = (*items.first().unwrap()).compose(left);
   |                  ^^^^^^^^^^^^^^^^^^^^^^^^^ ------------- value moved due to this method call
   |                  |
   |                  move occurs because value has type `String`, which does not implement the `Copy` trait
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ
1. **Một trừu tượng = chữ ký + luật luôn đúng**: Mỗi nấc của thang đại số (**Magma → Nửa nhóm → Vị nhóm → Nhóm → Nhóm Giao hoán**) bổ sung đúng một đẳng thức và mở khóa một năng lực hệ thống cụ thể, từ hàm gộp vạn năng `combine_all`, chạy song song cây nhị phân `combine_tree` cho đến hoàn tác cửa sổ trượt $O(1)$.
2. **Luật Kết hợp khác với Luật Giao hoán**: Kết hợp cho phép chia nhỏ song song (kể cả phép không giao hoán như nối `String`); ngược lại, `NaiveMean` tuy giao hoán nhưng không kết hợp, còn `SaturatingSum` và cộng `f64` cũng gãy luật kết hợp ở biên làm tròn.
3. **Thiết kế nhận `self` và Kiểu bọc `#[repr(transparent)]`**: Nhận `self` theo giá trị giúp `String`/`Vec` tái sử dụng bộ đệm Heap khi gộp, còn Newtype giải quyết triệt để lỗi xung đột đa nghĩa `E0119` và quy tắc mồ côi `E0117` với chi phí ABI bằng `0` byte.
4. **Vị nhóm Tích & Đồng cấu `fold_map`**: Ghép nhiều chỉ số thành `(A, B, C, D)` hoặc `BTreeMap<K, EndpointMetrics>` biến nhiều lượt quét RAM thành một lượt duyệt duy nhất thân thiện bộ nhớ đệm, bất biến với mọi kích thước phân mảnh.
5. **Luật phải được kiểm chứng bằng mã chạy được**: `f64` bị từ chối `Eq`/`Ord` vì `NaN` phá vỡ luật phản xạ Setoid (khôi phục bằng `OrderedF64`); mọi `Semigroup`, `Monoid`, `Group` và đồng cấu đều phải đi kèm kiểm thử theo tính chất và bộ thu nhỏ phản ví dụ trong `cargo test`.

> **Khám phá toàn bộ 24 cấu trúc**: Chương này trình bày nhánh đầu tiên của đại số dữ liệu. Bạn có thể tra cứu đầy đủ 24 cấu trúc của đặc tả *Fantasy Land* kèm bản đồ ánh xạ sang Rust chuẩn tại **[Phụ lục A](./PHU_LUC_A_FANTASY_LAND.md)** trước khi bước sang `Functor`, `Applicative` và `Monad` ở [Chương 19](./chuong_19.md).

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Vị nhóm cấu hình `LastWins<T>`)**:
   Xây dựng kiểu bọc `LastWins<T>(pub Option<T>)` cài đặt `Semigroup` và `Monoid` sao cho giá trị `Some` đứng sau luôn thắng giá trị đứng trước (`default -> config.toml -> biến môi trường -> tham số CLI`), rồi kiểm chứng bằng cả `combine_all`, `verify_associativity` và `verify_identity` của `ch18`.
2. **Bài tập 2 (Trung bình — Vị nhóm đếm tần suất `CountTable` & Kiểm tra trung bình đúng `RunningMean`)**:
   - Tạo `CountTable(pub std::collections::BTreeMap<String, u64>)` cài đặt `Semigroup` + `Monoid` để cộng dồn số lần xuất hiện từng đường dẫn API khi gộp qua `combine_all` và `combine_tree`.
   - Tạo `RunningMean { pub sum: i128, pub count: u64 }` tính trung bình cộng theo kiểu kết hợp và trả về `Option<f64>` an toàn khi rỗng, chứng minh cả `CountTable` lẫn `RunningMean` đạt luật kết hợp và luật đơn vị.
3. **Bài tập 3 (Nâng cao — Tích hợp API `ch18`: Mô-đun `cluster_audit` & Kiểm chứng Đồng cấu MapReduce)**:
   Viết một mô-đun `mod cluster_audit` sử dụng trực tiếp các kiểu công khai `AccessRecord`, `ClusterReport`, `EndpointMetrics`, `LogError`, `Sum`, `aggregate_routes_sharded`, `aggregate_sharded`, `combine_all`, `fold_map`, `verify_associativity`, `verify_homomorphism` và `Generator` từ `code/ch18/src/main.rs`:
   - Viết hàm `audit_shards(records: &[AccessRecord], shard_size: usize) -> Result<(ClusterReport, Sum), LogError>` tổng hợp `ClusterReport` qua `aggregate_routes_sharded` và trích xuất tổng số lỗi `5xx` toàn cụm bằng phép chiếu `total_5xx(report: &ClusterReport) -> Sum`.
   - Kiểm chứng rằng `total_5xx` là một **đồng cấu Vị nhóm** từ `(ClusterReport, compose)` sang `(Sum, compose)` trên dữ liệu tách mảnh `left ++ right` và qua `verify_homomorphism`, đồng thời chạy `verify_associativity` cho `EndpointMetrics`.

---

### Gợi ý & Lời giải

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Trong `Semigroup::compose(self, other: Self) -> Self` cho `LastWins<T>`, kiểm tra `if other.0.is_some() { other } else { self }`. Phần tử đơn vị là `LastWins(None)`. Dùng `verify_associativity` và `verify_identity` với một hàm sinh `Option<i64>` từ `Generator`.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LastWins<T>(pub Option<T>);

impl<T> Semigroup for LastWins<T> {
    fn compose(self, other: Self) -> Self {
        if other.0.is_some() { other } else { self }
    }
}

impl<T> Monoid for LastWins<T> {
    fn empty() -> Self {
        LastWins(None)
    }
}

fn main() {
    let layers = vec![
        LastWins(Some("default")),
        LastWins(Some("config.toml")),
        LastWins(None),
        LastWins(Some("--port=8080")),
    ];
    assert_eq!(combine_all(layers), LastWins(Some("--port=8080")));
    assert_eq!(combine_all(Vec::<LastWins<&str>>::new()), LastWins(None));

    let gen_opt = |r: &mut Generator| {
        if r.next_bool() {
            LastWins(Some(r.next_number()))
        } else {
            LastWins(None)
        }
    };
    assert!(verify_associativity("LastWins", 10, 300, gen_opt).is_ok());
    assert!(verify_identity("LastWins", 20, 300, gen_opt).is_ok());
    println!("Kiểm chứng LastWins thành công!");
}
```
</details>

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Với `CountTable`, dùng `for (k, v) in other.0 { *self.0.entry(k).or_insert(0) += v; }`. Với `RunningMean`, cộng dồn `sum: i128` và `count: u64`, chỉ chia `self.sum as f64 / self.count as f64` trong phương thức `.mean()` khi `count > 0`.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CountTable(pub BTreeMap<String, u64>);

impl Semigroup for CountTable {
    fn compose(mut self, other: Self) -> Self {
        for (k, v) in other.0 {
            *self.0.entry(k).or_insert(0) += v;
        }
        self
    }
}

impl Monoid for CountTable {
    fn empty() -> Self {
        CountTable(BTreeMap::new())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RunningMean {
    pub sum: i128,
    pub count: u64,
}

impl Semigroup for RunningMean {
    fn compose(self, other: Self) -> Self {
        Self {
            sum: self.sum + other.sum,
            count: self.count + other.count,
        }
    }
}

impl Monoid for RunningMean {
    fn empty() -> Self {
        Self { sum: 0, count: 0 }
    }
}

impl RunningMean {
    pub fn from_value(v: i64) -> Self {
        Self {
            sum: i128::from(v),
            count: 1,
        }
    }

    pub fn mean(&self) -> Option<f64> {
        if self.count == 0 {
            None
        } else {
            Some(self.sum as f64 / self.count as f64)
        }
    }
}

fn main() {
    let tables = ["/a", "/b", "/a", "/a", "/c"].map(|p| {
        CountTable(BTreeMap::from([(p.to_string(), 1u64)]))
    });
    let total_counts = combine_tree(&tables);
    assert_eq!(total_counts.0.get("/a"), Some(&3));
    assert_eq!(total_counts.0.get("/b"), Some(&1));

    let samples = [0i64, 0, 12].map(RunningMean::from_value);
    let mean_res = combine_tree(&samples);
    assert_eq!(mean_res.mean(), Some(4.0));
    assert_eq!(RunningMean::empty().mean(), None);

    assert!(verify_associativity("RunningMean", 7, 200, |r| {
        RunningMean::from_value(r.next_number())
    }).is_ok());
    assert!(verify_identity("RunningMean", 8, 200, |r| {
        RunningMean::from_value(r.next_number())
    }).is_ok());
    println!("CountTable và RunningMean đạt toàn bộ kiểm chứng!");
}
```
</details>

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Trong `mod cluster_audit`, nhập `use super::{AccessRecord, ClusterReport, EndpointMetrics, Generator, LogError, Monoid, Semigroup, Sum, aggregate_routes_sharded, aggregate_sharded, combine_all, to_cluster_entry, fold_map, verify_associativity, verify_homomorphism};`. Hàm `total_5xx(report: &ClusterReport) -> Sum` chỉ cần gọi `combine_all(report.values().map(|m| m.server_errors))`.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
mod cluster_audit {
    use super::{
        AccessRecord, ClusterReport, EndpointMetrics, Generator, LogError, Semigroup, Sum,
        aggregate_routes_sharded, aggregate_sharded, combine_all, fold_map, to_cluster_entry,
        verify_associativity, verify_homomorphism,
    };

    pub fn total_5xx(report: &ClusterReport) -> Sum {
        combine_all(report.values().map(|m| m.server_errors))
    }

    pub fn audit_shards(
        records: &[AccessRecord],
        shard_size: usize,
    ) -> Result<(ClusterReport, Sum), LogError> {
        let report = aggregate_routes_sharded(records, shard_size)?;
        let errors = total_5xx(&report);
        Ok((report, errors))
    }

    pub fn verify_cluster_laws() {
        let gen_metrics = |r: &mut Generator| {
            let status = if r.next_bool() { 500 } else { 200 };
            let latency = r.next_number().abs();
            let rec = AccessRecord::new(1, "/health", status, latency).unwrap();
            EndpointMetrics::from_record(&rec)
        };
        assert!(verify_associativity("EndpointMetrics", 91, 250, gen_metrics).is_ok());

        let gen_report = |r: &mut Generator| {
            let route = match r.next_u64() % 3 {
                0 => "/api/a",
                1 => "/api/b",
                _ => "/api/c",
            };
            let status = if r.next_bool() { 502 } else { 200 };
            let rec = AccessRecord::new(1, route, status, r.next_number().abs()).unwrap();
            to_cluster_entry(&rec)
        };
        assert!(
            verify_homomorphism("ClusterReport -> Sum(5xx)", 92, 200, gen_report, |rep| {
                total_5xx(&rep)
            })
            .is_ok()
        );
    }
}

fn main() {
    let records = vec![
        AccessRecord::new(1, "/api/orders", 200, 30).unwrap(),
        AccessRecord::new(1, "/api/pay", 500, 900).unwrap(),
        AccessRecord::new(2, "/api/orders", 503, 120).unwrap(),
        AccessRecord::new(2, "/api/items", 200, 15).unwrap(),
        AccessRecord::new(3, "/api/pay", 200, 400).unwrap(),
    ];

    let baseline = fold_map(&records, to_cluster_entry);
    for shard_size in 1..=5 {
        let (report, errs) = cluster_audit::audit_shards(&records, shard_size).unwrap();
        assert_eq!(report, baseline);
        assert_eq!(errs, Sum(2));
    }
    assert_eq!(
        cluster_audit::audit_shards(&records, 0),
        Err(LogError::ZeroShardSize)
    );
    assert!(aggregate_sharded(&records, 2).unwrap().3.0);

    let (left, right) = records.split_at(2);
    let rep_left = fold_map(left, to_cluster_entry);
    let rep_right = fold_map(right, to_cluster_entry);
    assert_eq!(
        cluster_audit::total_5xx(&rep_left.compose(rep_right)),
        Sum(2)
    );

    cluster_audit::verify_cluster_laws();
    println!("Kiểm toán cluster_audit và đồng cấu ClusterReport -> Sum(5xx) thành công!");
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Scott Wlaschin — *Domain Modeling Made Functional* (Pragmatic Bookshelf, 2018): thiết kế kiểu đại số và Typestate.
2. Bartosz Milewski — *Category Theory for Programmers* (Blurb, 2018): Semigroup, Monoid, Functor, Applicative & Monad.
3. Philip Wadler — *Monads for Functional Programming* (Springer LNCS 925, 1995) & Will Crichton — *Type-Level State Machines in Rust*.
