# Phụ lục A: Bản đồ đầy đủ 24 Cấu trúc Đại số của Fantasy Land trong Rust

## Giới thiệu & Mục tiêu học tập

Trong thực tiễn kỹ nghệ phần mềm quy mô lớn, nhiều sự cố dai dẳng bậc nhất không xuất phát từ lỗi cú pháp hay lỗi cấp phát bộ nhớ, mà bắt nguồn từ việc lập trình viên xây dựng các phép trừu tượng có tên gọi quen thuộc nhưng lại âm thầm vi phạm các đẳng thức toán học đứng sau chúng. Chẳng hạn, khi hệ thống định tuyến hoặc bộ nhớ đệm lưu khóa là số thực `f64` chứa giá trị `NaN`, phép so sánh `NaN == NaN` trả về `false` khiến cấu trúc **Setoid** sụp đổ và biến phần tử vừa chèn thành "bóng ma" không bao giờ tra cứu lại được. Khi một dịch vụ phân tích cây cú pháp trừu tượng (*AST*) hoặc tác tử AI chạy vòng lặp đơn nguyên bằng đệ quy thuần trên vài trăm nghìn bước, việc Rust không bảo đảm tối ưu hóa lời gọi đuôi (*Tail Call Optimization — TCO*) khiến ngăn xếp (*Stack*) phình tới ngưỡng `8 MB` và sập tiến trình với lỗi tràn ngăn xếp (`SIGSEGV`) ngay trên bản biên dịch gỡ lỗi — đúng bài toán mà cấu trúc **ChainRec** ra đời để triệt tiêu.

Ở một hướng khác, khi xử lý chuỗi thời gian cảm biến, bộ lọc ảnh tích chập (*convolution kernel*), hay cập nhật tiêu điểm trên cây cảnh giao diện (*Huet Tree Zipper* trong [Chương 119](./chuong_119.md)), lập trình viên thường phải viết thủ công các vòng lặp chỉ số dễ sai lệch biên (`off-by-one`) vì thiếu một mô hình trừu tượng cho phép **mọi vị trí đều đọc được vùng lân cận quanh nó** — đó chính là **Extend** và **Comonad**, cặp đối ngẫu hoàn chỉnh của `Chain` và `Monad`. Và tại ranh giới kết nối giữa tầng dữ liệu thô (*DTO*) với lõi nghiệp vụ ở [Chương 20](./chuong_20.md) hay bộ hook định tuyến ở [Chương 114](./chuong_114.md), các bộ chuyển đổi hai đầu nhận đầu vào một định dạng rồi biến đổi đầu ra sang định dạng khác thực chất đang vận hành dựa trên **Contravariant** và **Profunctor**.

Đặc tả [**Fantasy Land**](https://github.com/fantasyland/fantasy-land) của cộng đồng JavaScript vốn nổi tiếng vì đã quy chuẩn hóa đầy đủ **24 cấu trúc đại số** từ lý thuyết phạm trù (*Category Theory*) thành một bản đồ phụ thuộc duy nhất kèm luật kiểm chứng rõ ràng. Dù Rust không gọi tên tất cả các cấu trúc đó trong tài liệu chính thức, **18 trong số 24 cấu trúc** đã hiện diện trực tiếp trong thư viện chuẩn `std` qua các trait và phương thức bạn dùng hằng ngày, còn **6 cấu trúc còn lại** (`Semigroupoid`, `Category`, `Contravariant`, `Extend`, `Comonad`, `Profunctor`) đều có thể mã hóa tường minh bằng Rust 2024 an toàn bộ nhớ. Kế thừa nền tảng ghép hàm ở [Chương 14](./chuong_14.md), `Fn`/`FnMut`/`FnOnce` ở [Chương 15](./chuong_15.md), bộ lặp lười biếng ở [Chương 16](./chuong_16.md), các luật Nửa nhóm và Vị nhóm ở [Chương 18](./chuong_18.md), bộ ba Hàm tử – Hàm tử áp dụng – Đơn nguyên ở [Chương 19](./chuong_19.md) cùng mô hình hóa kiểu bọc ở [Chương 20](./chuong_20.md), phụ lục này dựng lên **bản đồ tra cứu toàn diện 24 cấu trúc đại số của Fantasy Land trong Rust 2024** — đồng thời nối liền lý thuyết đại số với các ứng dụng thực chiến tại [Chương 49](./chuong_49.md) (`Future`) và [Chương 113](./chuong_113.md)–[Chương 120](./chuong_120.md). Tra cứu thuật ngữ chuẩn hóa Việt–Anh tại [GLOSSARY.md](./GLOSSARY.md).

Mục tiêu học tập của phụ lục này:
- Nắm vững bản đồ phụ thuộc ba nhánh của 24 cấu trúc đại số Fantasy Land.
- Phân biệt 18 cấu trúc có sẵn trong thư viện chuẩn và 6 cấu trúc tự định nghĩa.
- Mã hóa đại số trên hàm gồm `Semigroupoid`, `Category`, `Contravariant` và `Profunctor` bằng Rust 2024.
- Giải thích cơ chế vòng lặp trampoline `ChainRec` giúp tránh tràn ngăn xếp trong Rust.
- Thiết kế cặp đối ngẫu `Extend` và `Comonad` qua con trỏ trượt `Window` trên dãy.
- Hiểu rõ vai trò mô phỏng kiểu bậc cao, quy tắc mồ côi và quyền sở hữu.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Hãy hình dung toàn bộ **24 cấu trúc đại số của Fantasy Land** giống như bản thiết kế vận hành của một **tổ hợp xưởng hậu cần thông minh gồm ba phân khu liên thông**: phân khu kiểm đếm & đóng gói kiện hàng (Nhánh 1), phân khu băng chuyền & bộ chuyển đổi đầu nối (Nhánh 2), và phân khu xử lý các chiếc hộp niêm phong theo ngữ cảnh (Nhánh 3).

```text
┌───────────────────────────────────────────────────────────────────────────────────────────┐
│            HÌNH TƯỢNG ĐỜI SỐNG: TỔ HỢP XƯỞNG HẬU CẦN 3 PHÂN KHU (24 CẤU TRÚC)             │
├───────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                           │
│  [PHÂN KHU 1: KIỂM ĐẾM & GHÉP KIỆN HÀNG] — Đại số trên một kiểu giá trị                   │
│   • Setoid (==) / Ord (<=) : Thước đo nhận diện hàng giống nhau và xếp thứ tự chuẩn xác   │
│   • Semigroup (compose)    : Ép 2 kiện thành 1 kiện cùng loại (bất kể cách nhóm ngoặc)    │
│   • Monoid (+ empty)       : Thêm chiếc khay rỗng làm mốc khởi đầu an toàn                │
│   • Group (+ invert)       : Có phiếu hoàn tác (-A) triệt tiêu (+A) về đúng khay rỗng     │
│                                                                                           │
│  [PHÂN KHU 2: BĂNG CHUYỀN & ĐẦU CHUYỂN ĐỔI] — Đại số trên hàm (A -> B)                    │
│   • Semigroupoid / Category: Nối đuôi 2 công đoạn A->B và B->C; có ống nối thẳng (id)     │
│   • Contravariant          : Đổi đầu vào TRƯỚC cổng kiểm tra (chuỗi -> độ dài -> chẵn?)   │
│   • Profunctor (promap)    : Bọc bộ chuyển đổi ở CẢ ĐẦU VÀO (C->A) lẫn ĐẦU RA (B->D)      │
│                                                                                           │
│  [PHÂN KHU 3: XƯỞNG HỘP NIÊM PHONG] — Đại số trên ngữ cảnh F<A>                           │
│   • Functor / Bifunctor    : Sơn món hàng trong hộp (`map`) hoặc đổi luôn nhãn lỗi        │
│   • Filterable             : Sàng lọc giữ lại món đạt chuẩn và bỏ món hỏng cùng lúc       │
│   • Apply / Applicative    : Ghép nhiều hộp độc lập; `Validation` gom đủ mọi biên bản lỗi │
│   • Alt / Plus / Alternative: Chọn kho chính, rỗng thì nhảy sang kho dự phòng             │
│   • Foldable / Traversable : Gộp cả lô hàng về 1 con số, hoặc lật vỏ `Vec<Result>`        │
│   • Chain / Monad          : Mở hộp trước lấy mã rồi mới biết đặt tiếp hộp kế sau         │
│   • ChainRec (Trampoline)  : Giao nhiệm vụ cho máy lặp vòng -> chạy 1 triệu bước vẫn an!  │
│   • Extend / Comonad       : Kính lúp trượt trên băng chuyền, mỗi ô đọc cả 2 ô hàng xóm   │
└───────────────────────────────────────────────────────────────────────────────────────────┘
```

1. **Phân khu 1 (Đại số trên một kiểu dữ liệu)**: Chỉ quan tâm đến bản thân các kiện hàng cùng loại. Trước hết bạn cần thước đo tin cậy để kết luận hai kiện hàng giống hệt nhau (**Setoid**) và đặt chúng lên kệ theo trật tự chặt chẽ (**Ord**). Khi cần gom hai kiện hàng làm một, quy tắc gom phải không phụ thuộc cách đặt dấu ngoặc (**Semigroup**), có một khay rỗng để bắt đầu ca trực vắng khách (**Monoid**), và trong trường hợp số học kế toán, có thêm phiếu ghi âm để hoàn tác nguyên trạng (**Group**).
2. **Phân khu 2 (Đại số trên hàm)**: Không xử lý hàng hóa tĩnh mà xử lý **các cỗ máy biến đổi** dạng `đầu vào -> đầu ra`. Hai cỗ máy nối khớp đầu ra của máy trước với đầu vào máy sau tạo thành dây chuyền (**Semigroupoid**), bổ sung thêm đoạn ống nối thẳng không làm gì cả (**Category**). Khi bạn chỉ có một chiếc cổng cảm biến kiểm tra trọng lượng (`i64 -> bool`) nhưng hôm nay lại nhận các thùng hàng cần đếm số lượng chuỗi (`String`), bạn gắn một phễu chuyển đổi `String -> i64` ngay trước miệng cảm biến — đó là **Contravariant**. Nếu gắn đồng thời cả phễu biến đổi đầu vào lẫn vòi định dạng đầu ra cho một dây chuyền xử lý lõi, bạn có **Profunctor**.
3. **Phân khu 3 (Đại số trên ngữ cảnh)**: Đặt giá trị vào trong những chiếc hộp mang ngữ nghĩa (`Option`, `Result`, `Vec`, `Validation`, `Window`). Ngoài các phép `Functor`, `Applicative`, `Monad` và `Traversable` đã quen ở Chương 19, phân khu này bổ sung hai thiết bị chuyên dụng: **bệ nhún tuần hoàn (`ChainRec`)** giúp công nhân xử lý dây chuyền dài một triệu công đoạn ngay tại một bàn làm việc duy nhất thay vì chồng một triệu tầng giàn giáo gây sập xưởng; và **kính lúp trượt (`Extend` / `Comonad`)** đặt trên một dãy hàng luôn có tâm điểm hiện tại để người thợ tính toán giá trị mới cho mọi ô dựa trên toàn bộ các ô lân cận bên trái và bên phải.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Bản đồ Phụ thuộc Toàn cục & Bảng Tra cứu Đầy đủ 24 Cấu trúc

Trong đặc tả Fantasy Land, 24 cấu trúc không đứng rời rạc mà liên kết thành một **đồ thị phân cấp có hướng (*directed dependency hierarchy*)**. Mỗi mũi tên `A ▼ B` (hoặc `A -> B`) mang ý nghĩa **kế thừa siêu cấu trúc (*supertype constraint*)**: kiểu dữ liệu nào muốn cài đặt `B` thì bắt buộc phải cài đặt `A` trước và phải bảo đảm mọi luật của `A` vẫn giữ nguyên hiệu lực. Đi từ trên xuống dưới là đi từ những cấu trúc đòi hỏi tối thiểu (nhiều kiểu dữ liệu thỏa mãn nhất) xuống những cấu trúc giàu ràng buộc nhất (mạnh mẽ nhất nhưng kén chọn kiểu dữ liệu nhất).

```text
  NHÁNH 1 — ĐẠI SỐ TRÊN MỘT KIỂU              NHÁNH 2 — ĐẠI SỐ TRÊN HÀM
  ────────────────────────────────            ─────────────────────────────
        Setoid  (bằng nhau)                        Semigroupoid  (ghép mũi tên)
           │                                              │
           ▼                                              ▼
         Ord  (thứ tự toàn phần)                       Category  (+ mũi tên đơn vị)

        Magma  (đóng kín — bước dẫn nhập, ngoài 24 cấu trúc)
           │  + luật kết hợp
           ▼
        Semigroup
           │  + phần tử đơn vị
           ▼
         Monoid
           │  + phần tử nghịch đảo
           ▼
          Group

  NHÁNH 3 — ĐẠI SỐ TRÊN NGỮ CẢNH
  ──────────────────────────────
  Các cấu trúc độc lập (không có mũi tên kế thừa đi vào): Filterable · Contravariant · Foldable

                                    Functor
             ┌───────────┬─────────────┼─────────────┬───────────┐
             ▼           ▼             ▼             ▼           ▼
         Bifunctor   Profunctor      Apply          Alt        Extend
                                    ╱     ╲          │           │
                                   ▼       ▼         ▼           ▼
                           Applicative    Chain     Plus       Comonad
                              │    ╲     ╱    ╲       │       (đối ngẫu của Chain/Monad)
                              │     ▼   ▼      ▼      │
                              │     Monad   ChainRec  │
                              │                       │
                              └──────► Alternative ◄──┘

                  Functor + Foldable ──► Traversable
```

**Ba nhánh tương ứng với ba câu hỏi thiết kế khác nhau trong kiến trúc phần mềm**:
- **Nhánh 1** đặt câu hỏi: *"Hai giá trị thuộc cùng một kiểu dữ liệu đối chiếu, xếp thứ tự và hợp nhất với nhau theo quy luật nào?"*
- **Nhánh 2** đặt câu hỏi: *"Hai phép biến đổi (mũi tên `A -> B`) ghép nối tiếp hoặc bọc chuyển đổi ở hai đầu như thế nào?"*
- **Nhánh 3** đặt câu hỏi: *"Làm sao thao tác, lọc, gộp, lặp hay quan sát lân cận trên những giá trị đang nằm bên trong một vỏ ngữ cảnh `F<A>`?"*

Bảng dưới đây là **bản đồ tra cứu đầy đủ toàn bộ 24 cấu trúc của Fantasy Land**, đối chiếu tên tiếng Việt, phép toán cốt lõi, bộ luật đại số bắt buộc và cách ánh xạ vào Rust chuẩn cũng như crate `code/phu_luc_a`:

| # | Fantasy Land | Tiếng Việt | Phép toán cốt lõi | Luật bắt buộc | Trong Rust chuẩn / Crate `phu_luc_a` |
|---|---|---|---|---|---|
| 1 | **Setoid** | Quan hệ tương đương | `equals` | Phản xạ · Đối xứng · Bắc cầu | `PartialEq` + marker **`Eq`** (`Setoid` trong `phu_luc_a`) |
| 2 | **Ord** | Thứ tự toàn phần | `lte` / `compare` | Toàn phần · Phản đối xứng · Bắc cầu | `PartialOrd` + **`Ord`** |
| 3 | **Semigroupoid** | Nửa phạm trù | `compose` | Kết hợp khi nối mũi tên | Tự viết `Func::compose_with` (kế thừa Chương 14) |
| 4 | **Category** | Phạm trù | `compose` + `id` | Kết hợp · Đơn vị trái/phải | `std::convert::identity` + `Func::compose_with` |
| 5 | **Semigroup** | Nửa nhóm | `concat` / `compose` | Kết hợp `(a ⊕ b) ⊕ c = a ⊕ (b ⊕ c)` | Nối `String`/`Vec`, `Ordering::then`, `Semigroup` |
| 6 | **Monoid** | Vị nhóm | `concat` + `empty` | Kết hợp · Đơn vị `e` | **`Default`**, `std::iter::Sum`/`Product`, `Monoid` |
| 7 | **Group** | Nhóm | `compose` + `invert` | Nghịch đảo `a ⊕ a⁻¹ = e` | `Neg` / `wrapping_neg` cho số; `String` không có |
| 8 | **Filterable** | Kiểu lọc được | `filter` / `filter_map` | Phân phối · Đơn vị · Triệt tiêu | **`Iterator::filter`**, **`filter_map`**, `Option::and_then` |
| 9 | **Functor** | Hàm tử | `map` / `fmap` | Đơn vị · Ghép hàm | **`Option::map`**, `Result::map`, `Iterator::map` |
| 10 | **Contravariant** | Hàm tử nghịch biến | `contramap` | Đơn vị · Ghép ngược chiều | Tự viết `Predicate::contramap` (mẫu `sort_by_key`) |
| 11 | **Apply** | Hàm tử áp dụng một phần | `ap` | Ghép hàm đóng hộp | `Option::zip`, `ap_option`, `ap_result`, `ap_validation` |
| 12 | **Applicative** | Hàm tử áp dụng | `ap` + `of` | Đồng nhất · Đồng cấu · Hoán vị | `Some`/`Ok`/`vec![]` làm `of`; `Validation` gom lỗi |
| 13 | **Alt** | Lựa chọn thay thế | `alt` | Kết hợp · Phân phối với `map` | **`Option::or`**, **`Result::or`**, `or_else` |
| 14 | **Plus** | Lựa chọn có phần tử rỗng | `alt` + `zero` | Đơn vị trái/phải · Triệt tiêu | `None`, `Vec::new()` (vị nhóm ở tầng ngữ cảnh) |
| 15 | **Alternative** | Applicative + Plus | Kết hợp cả hai | Phân phối · Triệt tiêu phải | `Option`, `Vec` (siêu trait đánh dấu `Alternative: Plus`) |
| 16 | **Foldable** | Kiểu gấp được | `reduce` / `fold` | Tương đương gấp danh sách phẳng | **`Iterator::fold`**, `IntoIterator`, `Tree::fold` |
| 17 | **Traversable** | Kiểu duyệt đảo vỏ | `traverse` / `sequence` | Tự nhiên · Đơn vị · Ghép | **`collect::<Result<Vec<_>, E>>()`**, `.transpose()` |
| 18 | **Chain** | Phép buộc nối tiếp | `chain` / `and_then` | Kết hợp Kleisli | **`Option::and_then`**, `Result::and_then`, **`flat_map`** |
| 19 | **ChainRec** | Buộc đệ quy an toàn ngăn xếp | `chainRec` | Tương đương đệ quy · **Ngăn xếp $O(1)$** | `loop` + `std::ops::ControlFlow` (`Step` + `chain_rec_option`) |
| 20 | **Monad** | Đơn nguyên | Applicative + Chain | Đơn vị trái · Đơn vị phải · Kết hợp | `Option`, `Result`, `Iterator` (`and_then` / `flat_map` / `?`) |
| 21 | **Extend** | Mở rộng ngữ cảnh | `extend` | Kết hợp đối ngẫu | Tự viết `Extend::extend` cho `Window<T>` |
| 22 | **Comonad** | Đối đơn nguyên | `extend` + `extract` | Đơn vị trái · Đơn vị phải | Tự viết `Comonad` + `Extract` cho `Window<T>` |
| 23 | **Bifunctor** | Hàm tử hai ngôi | `bimap` | Đơn vị · Ghép cả hai nhánh | **`Result::map` + `map_err`**, cặp `(A, B)` |
| 24 | **Profunctor** | Hàm tử hai chiều | `promap` | Đơn vị · Ghép ở cả hai đầu | Tự viết `Func::promap` (nền tảng Adapter & Lens) |

Quan sát cột cuối cùng của bảng, ta rút ra một nhận định thực tế cực kỳ giá trị: **18 trên 24 cấu trúc đã được thư viện chuẩn Rust tích hợp sẵn** dưới dạng trait, marker trait hoặc phương thức gắn trên `Option`, `Result`, `Iterator`, `Vec` và `String`. Sáu cấu trúc còn lại — **`Semigroupoid`**, **`Category`**, **`Contravariant`**, **`Extend`**, **`Comonad`** và **`Profunctor`** — không nằm sẵn thành trait riêng trong `std`, nhưng lại xuất hiện ngầm trong các bài toán thực chiến như dựng pipeline hàm, hàm vị từ tùy biến, chuyển đổi biên hệ thống hay tính toán lân cận trượt. Crate `code/phu_luc_a/src/main.rs` hiện thực hóa tường minh **cả 24 cấu trúc** kèm **21 bài kiểm thử tự động** chứng minh từng bộ luật.

---

### 2. Nhánh 1 — Đại số trên một Kiểu dữ liệu (`Setoid`, `Ord`, `Semigroup`, `Monoid`, `Group`)

Nhánh 1 giải quyết các phép toán khép kín trên cùng một kiểu `T`. Chương 18 đã đi sâu vào `Semigroup`, `Monoid` và `Group`; ở đây ta nhìn lại dưới góc độ bản đồ hợp nhất cùng hai nền móng đầu tiên là **Setoid** và **Ord**:

1. **`Setoid` (`PartialEq` vs `Eq`)**:
   Một phép so sánh `equals(&self, other: &Self) -> bool` chỉ trở thành **quan hệ tương đương** hợp lệ khi thỏa cả ba tính chất:
   - *Phản xạ (Reflexivity)*: $a = a$ với mọi $a$.
   - *Đối xứng (Symmetry)*: $a = b \implies b = a$.
   - *Bắc cầu (Transitivity)*: $a = b \land b = c \implies a = c$.
   Lý do Rust tách `PartialEq` (chỉ có đối xứng và bắc cầu) khỏi `Eq` (cam kết thêm luật phản xạ) nằm ở số thực IEEE 754: `f64::NAN == f64::NAN` trả về `false`. Vì thế `f64` **không cài `Eq`**, và mọi bảng băm `HashMap`/`HashSet` đều khóa chặt khóa phải cài `Eq + Hash` để ngăn các phần tử "bóng ma" lọt vào bộ nhớ không bao giờ tìm lại được. Trong `phu_luc_a`, ta còn thấy `Mod4(u8)` cài đặt quan hệ đồng dư modulo 4 (`self.0 % 4 == other.0 % 4`): dù biểu diễn thô là `Mod4(1)` và `Mod4(5)` khác nhau ở bit bên trong, dưới con mắt `Setoid` chúng thuộc cùng một lớp tương đương!

2. **`Ord` (`PartialOrd` vs `Ord`)**:
   Kế thừa `Setoid` (`pub trait Ord: Setoid`), `Ord` bổ sung hàm `compare(&self, other: &Self) -> Ordering` và phương thức dẫn xuất `less_or_equal` sao cho hai phần tử bất kỳ luôn so sánh được với nhau (*toàn phần*: $a \le b \lor b \le a$) và tuân *phản đối xứng* ($a \le b \land b \le a \implies a = b$). Nếu thiếu tính toàn phần, cây tìm kiếm cân bằng `BTreeMap` sẽ bị đảo lộn nhánh rẽ trái/phải khi gặp phần tử không so sánh được.

3. **Thang bậc `Semigroup` -> `Monoid` -> `Group`**:
   - **`Semigroup`** thêm luật kết hợp `(a ⊕ b) ⊕ c == a ⊕ (b ⊕ c)`. Nhờ tính chất này, mọi phép gộp dài có thể cắt thành cây nhị phân hoặc chia cho nhiều luồng CPU chạy song song.
   - **`Monoid: Semigroup + Sized`** thêm phần tử đơn vị `empty()` thỏa `e ⊕ a == a == a ⊕ e`, giúp hàm `combine_all` xử lý an toàn mọi danh sách rỗng mà không cần trả về `Option`.
   - **`Group: Monoid`** thêm phần tử nghịch đảo `invert(self) -> Self` thỏa `a ⊕ a⁻¹ == e == a⁻¹ ⊕ a`. Trong `phu_luc_a`, `Sum(i64)` (dùng `wrapping_add` trên vành $\mathbb{Z}/2^{64}\mathbb{Z}$) và `Mod4(u8)` (nghịch đảo `(4 - self.0 % 4) % 4`) là các **Nhóm** hoàn chỉnh — thậm chí cả giá trị biên `Sum(i64::MIN)` cũng có nghịch đảo hợp lệ vì `i64::MIN.wrapping_neg() == i64::MIN` và tổng của chúng tràn vòng về đúng `0`! Ngược lại, `String` dừng lại ở bậc `Monoid`: không tồn tại một "chuỗi âm" nào để nối vào `"Rust"` mà biến mất về `""`.

4. **Bản chất chữ ký theo quyền sở hữu ở Nhánh 1**:
   Quan sát sự khác biệt tinh tế trong `phu_luc_a`: `Setoid::equals(&self, other: &Self)` và `Ord::compare(&self, other: &Self)` chỉ **mượn bất biến `&self`** vì so sánh không cần tiêu thụ dữ liệu; trong khi `Semigroup::compose(self, other: Self) -> Self` và `Group::invert(self) -> Self` lại **nhận `self` theo giá trị** để phép nối `String` (`self + &other` hoặc `push_str`) tái sử dụng luôn vùng đệm Heap có sẵn của vế trái thay vì cấp phát mới ở mỗi bước.

---

### 3. Nhánh 2 — Đại số trên Hàm (`Semigroupoid`, `Category`, `Contravariant`, `Profunctor`)

Nếu Nhánh 1 làm việc trên dữ liệu tĩnh, Nhánh 2 làm việc trực tiếp trên **các hàm và vị từ**. Điểm thú vị nhất khi chuyển Nhánh 2 sang Rust nằm ở việc vượt qua **Quy tắc Mồ côi (*Orphan Rule*)** và hiểu đúng **chiều biến thiên (*variance*)**.

Trong Rust, kiểu closure ẩn danh của mỗi hàm `|x| x + 1` là một kiểu độc nhất vô nhị do trình biên dịch sinh ra; bạn không thể cài đặt chung một trait hay phương thức mở rộng đồng nhất lên mọi closure khác nhau nếu không bọc chúng vào một kiểu vỏ cụ thể. Do đó `phu_luc_a` định nghĩa kiểu bọc:

```rust,ignore
pub struct Func<A, B>(Box<dyn Fn(A) -> B>);
```

Tại sao phải dùng `Box<dyn Fn(A) -> B>` kèm ràng buộc `'static` khi viết `compose_with` và `promap`?
- **Xóa kiểu (*Type Erasure*) đồng nhất**: Mỗi closure có kích thước vùng nhớ bắt giữ (*captured environment*) khác nhau. Khi ghép liên tiếp nhiều bước `times2.compose_with(plus3).compose_with(...)`, việc gói sau con trỏ trait object `Box<dyn Fn(A) -> B>` đưa mọi hàm có cùng đầu vào `A` và đầu ra `B` về cùng một kiểu dữ liệu duy nhất kích thước `16` byte trên Stack (gồm con trỏ dữ liệu Heap và con trỏ bảng phương thức ảo *vtable*).
- **Ràng buộc `'static`**: Vì closure mới sinh ra bên trong `Func::new(move |a| next.run(self.run(a)))` sở hữu cả `self` lẫn `next` và có thể được trả về vượt ra khỏi khung ngăn xếp hiện tại, `Box<dyn Fn(A) -> B + 'static>` bảo đảm không có tham chiếu mượn ngắn hạn nào bị lơ lửng (*dangling*) bên trong bao đóng.

Từ kiểu bọc `Func<A, B>`, ba cấu trúc đại số hiện ra rõ ràng:
- **#3 `Semigroupoid` (`compose_with`)**: Cho phép nối hai mũi tên khớp đầu–đuôi `Func<A, B>` và `Func<B, C>` thành `Func<A, C>`, chạy `self` trước rồi đẩy kết quả vào `next`: `move |a| next.run(self.run(a))`. Chú ý thứ tự đọc tự nhiên theo đường ống từ trái sang phải (`times2.compose_with(plus3)` nhân `2` rồi cộng `3`), tương đương ký hiệu toán học $g \circ f$ khi áp dụng `f` trước rồi `g` sau. Luật duy nhất là **Kết hợp**: `(f.compose_with(g)).compose_with(h)` cho kết quả y hệt `f.compose_with(g.compose_with(h))` trên mọi đầu vào.
- **#4 `Category` (`identity`)**: Bổ sung mũi tên đơn vị `identity::<A>() -> Func<A, A>` (`|a| a`), bảo đảm ghép vào bên trái hay bên phải bất kỳ `Func<A, B>` nào đều giữ nguyên hành vi. Một chi tiết hệ thống quan trọng: `Func<A, B>` dùng `Box<dyn Fn>` có chi phí cấp phát Heap và gọi gián tiếp qua vtable; nếu viết mã hiệu năng cao không cần lưu hàm vào một biến đồng nhất, bạn dùng thẳng hàm tổng quát `impl Fn` đơn hình hóa từ Chương 14 để giữ chi phí bằng `0`.

Tiếp theo là hai cấu trúc đại số quan trọng nhất về **chiều biến thiên kiểu** (*variance*):

- **#10 `Contravariant` (Hàm tử nghịch biến — `Predicate<A>::contramap`)**:
  Một **Functor** (`F<A>`) là cấu trúc **sản xuất** hoặc **chứa** giá trị `A`, nên khi bạn có hàm biến đổi cùng chiều `A -> B`, bạn đẩy được `F<A>` thành `F<B>` qua `map`. Ngược lại, một cấu trúc **tiêu thụ** giá trị `A` — điển hình là vị từ `Predicate<A>` (`&A -> bool`), bộ so sánh `Comparator`, hay bộ ghi nhật ký `Sink<A>` — lại đi theo **chiều ngược lại**! Nếu bạn đã có sẵn `is_even: Predicate<i64>` (kiểm tra số chẵn) và muốn kiểm tra xem một chuỗi `String` có độ dài chẵn hay không, bạn **không thể** dùng hàm `i64 -> String` (hiệp biến), mà phải đưa một hàm chuyển đổi đi ngược từ kiểu mới về kiểu cũ `f: &String -> i64` (`|s| s.chars().count() as i64`) để chuyển `Predicate<i64>` thành `Predicate<String>`:

```text
SO SÁNH CHIỀU BIẾN THIÊN: FUNCTOR (HIỆP BIẾN) · CONTRAVARIANT (NGHỊCH BIẾN) · PROFUNCTOR

[1] Functor (Sản xuất/Chứa A) — Cùng chiều:
    F<A>  +  (A ──► B)  ══►  F<B>        Ví dụ: Option<i64>.map(|n| n.to_string())

[2] Contravariant (Tiêu thụ A) — NGƯỢC chiều:
    Predicate<A>  +  (B ──► A)  ══►  Predicate<B>
    Luồng chạy lúc gọi `check(&b)`:
      b (&String) ──[ f: &String -> i64 ]──► a (i64) ──[ is_even(&a) ]──► bool

[3] Profunctor (Vừa tiêu thụ A ở đầu vào, vừa sản xuất B ở đầu ra):
    Func<A, B>  +  (C ──► A)  +  (B ──► D)  ══►  Func<C, D>
    Luồng chạy lúc gọi `run(c)`:
      c (C) ──[ prev: C -> A ]──► a (A) ──[ lõi A -> B ]──► b (B) ──[ next: B -> D ]──► d (D)
```

- **#24 `Profunctor` (`Func<A, B>::promap`)**:
  Bản thân một hàm `A -> B` vừa nhận đầu vào `A` (nên **nghịch biến** ở vị trí đầu vào) vừa trả đầu ra `B` (nên **hiệp biến** ở vị trí đầu ra). Phép `promap(prev, next)` biến một hàm lõi `Func<A, B>` thành bộ chuyển đổi biên hoàn chỉnh `Func<C, D>` bằng cách chạy `prev: C -> A` ở cửa vào và `next: B -> D` ở cửa ra: `next(self.run(prev(c)))`. Đây chính là nền tảng toán học của các bộ thích nghi cổng biên (*Port/Adapter*, Chương 20) và hệ thống **Lens / Optics** (truy cập và biến đổi trường dữ liệu lồng sâu theo phong cách bất biến). Khi đặt `next = |b| b` (hàm đồng nhất ở đầu ra), `promap` suy biến thành `contramap`; khi đặt `prev = |a| a` (hàm đồng nhất ở đầu vào), `promap` suy biến thành `map` thông thường!

Quan sát dấu vết quyền sở hữu `R/W/O` (*Aquascope / Brown Ownership Trace*) và bố cục bộ nhớ Heap khi xây dựng một đường ống `Profunctor` từ `length: Func<String, usize>`:

```text
AQUASCOPE / BROWN TRACE: QUYỀN SỞ HỮU & HEAP TRONG `Func::promap`

1. Khởi tạo lõi `length = Func::new(|s: String| s.chars().count());`
   Stack `length` (16B fat pointer): [ data_ptr ──► Heap#1: {} (ZST hoặc env) | vtable_ptr ]
   Quyền trên `length`: [ R  W  O ]

2. Gọi `let pro = length.promap(|n: i64| format!("số {}", n), |u: usize| u * 100);`
   • `promap(self, prev, next)` nhận `self`, `prev`, `next` THEO GIÁ TRỊ (Move)!
   • `length` mất quyền O/W/R ([ -  -  - ]); cố gọi lại `length.run(...)` -> lỗi E0382!
   • Closure mới `move |c| next(self.run(prev(c)))` ôm trọn cả 3 mảnh vào vùng nhớ Heap#2:
     Stack `pro` (16B): [ data_ptr ──► Heap#2: { self: (Heap#1, vtable), prev: env, next: env } ]

3. Thực thi `pro.run(7)`:
   • `pro.run(&self, 7)` chỉ MƯỢN `&self`, KHÔNG tiêu thụ `pro` -> có thể gọi `pro.run(8)` tiếp!
   • Trong lõi: `prev(7)` -> `"số 7"` -> `self.run("số 7")` -> `4` -> `next(4)` -> `400`.
   • Khi `pro` rơi khỏi scope: `Drop` tự động thu hồi Heap#2 và dây chuyền Heap#1 bên trong!
```

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Hãy trả lời ba câu hỏi sau dựa trên cơ chế Nhánh 1 và Nhánh 2 trong `phu_luc_a`:

1. Giả sử bạn có một kiểu `Vec2D { x: f64, y: f64 }` dùng cho đồ họa và muốn cài đặt `Setoid` lẫn `Ord` cho nó. Nếu người dùng truyền `Vec2D { x: f64::NAN, y: 1.0 }`, luật nào của `Setoid` bị vi phạm trước tiên, và tại sao `rustc` lại để `f64` cài đặt `PartialEq` nhưng từ chối cài `Eq`?
2. Bạn có sẵn vị từ `is_adult: Predicate<u8>` (kiểm tra `*age >= 18`). Để tái sử dụng `is_adult` cho `struct User { name: String, age: u8 }` mà không viết lại logic kiểm tra tuổi, bạn cần truyền vào `is_adult.contramap(...)` một hàm có chữ ký như thế nào (`User -> u8` hay `u8 -> User`)?
3. Quan sát đoạn mã sau và cho biết kết quả của `p.run(5)` cũng như trạng thái biên dịch tại dòng `(1)`:
```rust,ignore
let add1 = Func::new(|x: i64| x + 1);
let mul2 = Func::new(|x: i64| x * 2);
let p = add1.compose_with(mul2);
let again = add1.run(5); // (1)
```

- **Phân tích**:
  1. **Luật Phản xạ (*Reflexivity*) bị vi phạm đầu tiên**: với `a = Vec2D { x: f64::NAN, y: 1.0 }`, biểu thức `a.equals(&a)` (dùng `==`) trả về `false`! Rust tách `PartialEq` (chỉ đòi đối xứng và bắc cầu) khỏi `Eq` (đòi thêm phản xạ) để trình biên dịch chặn đứng việc dùng `f64` làm khóa `HashMap`/`HashSet` ngay từ lúc biên dịch thay vì để lọt phần tử ma vào bảng băm lúc chạy.
  2. **Cần hàm đi ngược từ kiểu mới về kiểu cũ: `|u: &User| u.age` (tức `&User -> u8`)**. Vì `Predicate<u8>` tiêu thụ `u8` (nghịch biến), muốn biến `Predicate<u8>` thành `Predicate<User>`, hàm `contramap` phải nhận `&User` và trích xuất ra `u8` để đưa vào `is_adult`.
  3. **`p.run(5)` trả về `(5 + 1) * 2 = 12`**, nhưng **dòng `(1)` bị chặn biên dịch với lỗi `E0382: borrow of moved value: add1`**. Phương thức `compose_with(self, next)` nhận cả `self` (`add1`) lẫn `next` (`mul2`) theo giá trị để di chuyển vào bao đóng hợp thành `p`, nên `add1` không còn thuộc quyền sở hữu của người gọi sau dòng tạo `p`.
</details>

---

### 4. Nhánh 3a — Hàm tử, Lọc, Hai ngôi, Hàm tử Áp dụng & Dự phòng

Bước sang Nhánh 3, dữ liệu được đặt bên trong một vỏ ngữ cảnh `F<A>`. Tám cấu trúc ở nửa đầu Nhánh 3 giải quyết bốn nhu cầu nền tảng: ánh xạ ruột (`Functor`), lọc bỏ chọn lọc (`Filterable`), biến đổi đồng thời hai nhánh (`Bifunctor`), kết hợp các nhánh độc lập (`Apply`/`Applicative`), và chọn tuyến dự phòng (`Alt`/`Plus`/`Alternative`).

1. **#9 `Functor` (`fmap`) & #8 `Filterable` (`filter_map`)**:
   - **`Functor`** bảo toàn hình dạng vỏ hộp qua hai luật: *Đơn vị* (`x.fmap(|a| a) == x`) và *Ghép* (`x.fmap(f).fmap(g) == x.fmap(|a| g(f(a)))`).
   - Tại sao Fantasy Land lại tách riêng **`Filterable`** khỏi `Functor` thay vì gộp chung? Lý do nằm ở tính bảo toàn hình dạng: một cặp đôi `(A, B)` hay một cây đầy đủ `Window<T>` (luôn phải có tiêu điểm) là `Functor` hoàn chỉnh vì bạn biến đổi được mọi phần tử bên trong, nhưng **không thể là `Filterable`** — bạn không thể "lọc rỗng" một thành phần ra khỏi cặp `(A, B)` mà vẫn giữ nguyên cấu trúc cặp được! Ngược lại, `Vec<T>` và `Option<T>` có khả năng co giãn hoặc rỗng nên cài đặt `Filterable::filter_map` rất tự nhiên:
     - *Luật phân phối*: lọc bằng `f` rồi lọc tiếp bằng `g` cho kết quả giống hệt lọc một lần bằng hàm ghép `|x| f(x).and_then(g)`.
     - *Luật đơn vị*: `v.filter_map(Some) == v`.
     - *Luật triệt tiêu*: `v.filter_map(|_| None)` luôn trả về cấu trúc rỗng (`Vec::new()` hoặc `None`).

2. **#23 `Bifunctor` (`bimap`) vs `Profunctor` (`promap`)**:
   Cả `Bifunctor` và `Profunctor` đều nhận hai tham số kiểu và hai hàm biến đổi ở chữ ký, nhưng ý nghĩa đại số của chúng **đối lập về chiều ở vế đầu tiên**:

   | Tiêu chí đối chiếu | `Bifunctor` (`Result<A, B>`, `(A, B)`) | `Profunctor` (`Func<A, B>`) |
   |---|---|---|
   | **Tính chất hai vị trí** | **Hiệp biến + Hiệp biến** (cả 2 đầu đều là *đầu ra* nằm trong hộp) | **Nghịch biến + Hiệp biến** (đầu 1 là *đầu vào*, đầu 2 là *đầu ra*) |
   | **Chữ ký phép ánh xạ** | `bimap(self, f: A -> C, g: B -> D) -> F<C, D>` | `promap(self, prev: C -> A, next: B -> D) -> P<C, D>` |
   | **Ứng dụng thực tế** | Ánh xạ cả chân `Ok` lẫn chân `Err` qua ranh giới tầng (Chương 19) | Bọc adapter tiền xử lý đầu vào & hậu xử lý đầu ra quanh lõi hàm |

3. **#11 `Apply` (`ap`) & #12 `Applicative` (`of`) — Rẽ nhánh tại `Validation`**:
   - **`Apply`** cung cấp phép toán `ap`: nhận một hàm đang nằm *bên trong ngữ cảnh* (`F<A -> B>`) và một giá trị nằm *bên trong ngữ cảnh* (`F<A>`) để tạo ra `F<B>`. Trong `phu_luc_a`, các hàm `ap_option`, `ap_result`, và `ap_validation` nhận `Box<dyn Fn(A) -> B>` bọc trong vỏ tương ứng.
   - **`Applicative`** kế thừa `Apply` và bổ sung phép `of` (`of_option`, `of_result`, `of_vec`) để nhấc một giá trị thuần vào ngữ cảnh tối thiểu. Mọi `Applicative` phải tuân bốn luật: *Đồng nhất* (`ap(of(id), v) == v`), *Đồng cấu* (`ap(of(f), of(x)) == of(f(x))`), *Hoán vị*, và *Ghép*.
   - **Bài học kiến trúc cốt lõi với `Validation<T>`**: Khác với `ap_result` (dừng ngay ở lỗi đầu tiên), `ap_validation` kiểm tra nhánh `(Validation::Invalid(mut e1), Validation::Invalid(e2))` rồi gọi `e1.extend(e2)` để **tích lũy toàn bộ lỗi từ mọi nhánh độc lập**. Chính vì đặc tính cộng dồn lỗi song song đó mà `Validation<T>` là một **Applicative thuần túy** và cố ý **không** cài `Chain`/`Monad` — bởi nếu cho phép `and_then` (bước sau phụ thuộc kết quả bước trước), khi bước trước `Invalid` thì không có giá trị để truyền sang bước sau, ép buộc phải ngắn mạch và phá vỡ hành vi gom đủ lỗi!

4. **#13 `Alt` · #14 `Plus` · #15 `Alternative` — Vị nhóm ở tầng ngữ cảnh**:
   - **`Alt`** định nghĩa phép `alt(self, other: Self) -> Self` tuân luật kết hợp: "thử `self`; nếu rỗng/thất bại thì dùng `other`" (`Option::or`, `Vec::append`).
   - **`Plus: Alt + Sized`** thêm phần tử đơn vị `zero()` (`None` cho `Option`, `Vec::new()` cho `Vec`), biến `Plus` thành **chính xác cấu trúc Monoid nhưng nâng lên tầng bộ tạo kiểu `F<A>`**.
   - **`Alternative`** đánh dấu sự giao thoa của **`Applicative + Plus`**. Trong thực chiến Rust, cặp cấu trúc này giải quyết triệt để chuỗi đọc cấu hình theo thứ tự ưu tiên mà Chương 19 đã minh họa: `from_cli.or_else(from_env).or_else(from_file).unwrap_or(8080)` (luôn nhớ dùng `.or_else(|| ...)` để đánh giá lười biếng thay vì `.or(...)` háo hức!).

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Hãy giải thích ba câu hỏi kiến trúc sau đây:

1. Tại sao bộ đôi `(i32, String)` có thể cài đặt `Functor` (theo phần tử phải) và `Bifunctor` (`bimap`), nhưng lại **không thể** cài đặt `Filterable` một cách hợp lệ?
2. Trong `ap_validation`, đoạn mã sau trả về giá trị gì, và tại sao `ap_result` lại trả về kết quả khác hẳn?
   ```rust,ignore
   let f: Validation<Box<dyn Fn(i32) -> i32>> = Validation::Invalid(vec!["lỗi hàm".into()]);
   let v: Validation<i32> = Validation::Invalid(vec!["lỗi tham số".into()]);
   let out = ap_validation(f, v);
   ```
3. Giả sử bạn gọi `<Option<i32> as Plus>::zero().alt(Some(10)).alt(Some(20))`. Kết quả trả về là gì, và tại sao `Vec<i32>` cài `Plus` lại cho ra kết quả `[10, 20]` trong cùng mẫu biểu thức?

- **Phân tích**:
  1. **Kiểu tích `(A, B)` luôn có lực lượng cố định gồm cả hai thành phần**, không có khái niệm "rỗng" hay "bỏ bớt phần tử". Nếu hàm vị từ trả về `None`, phép `filter_map` không biết lấy gì để lấp vào vị trí bị lọc bỏ mà vẫn trả ra một `(A, B)` hợp lệ, nên `(A, B)` không cài đặt được `Filterable`.
  2. **`out` là `Validation::Invalid(vec!["lỗi hàm", "lỗi tham số"])` (độ dài 2)**. Vì hai vế đều `Invalid`, `ap_validation` dùng phép nối Semigroup `e1.extend(e2)` để gom cả hai lỗi. Trái lại, `ap_result` tuân ngữ nghĩa `Monad`-tương thích của `Result<T, E>` (chỉ giữ một `Err(E)` duy nhất) nên ngắn mạch ngay ở `(Err(e), _) => Err(e)` và bỏ qua lỗi thứ hai.
  3. **Với `Option<i32>`, kết quả là `Some(10)`** (vì `None.or(Some(10)) == Some(10)`, giữ lại phần tử `Some` đầu tiên bên trái — chính là Monoid `First<T>`). **Với `Vec<i32>`, kết quả là `vec![10, 20]`** vì `Alt` của `Vec` định nghĩa bằng `append` (nối nối tiếp mọi khả năng thành một danh sách tổng hợp — giống ngữ nghĩa phi tất định của `Alternative` khi dùng trên bộ phân tích cú pháp trả về nhiều nhánh khả dĩ!).
</details>

---

### 5. Nhánh 3b — Gấp, Duyệt, Đơn nguyên & Bước nhảy Không Phình Ngăn xếp (`Foldable`, `Traversable`, `Chain`, `Monad`, `ChainRec`)

Nửa dưới của Nhánh 3 chuyển từ ánh xạ sang **tổng hợp cấu trúc**, **lật lớp ngữ cảnh**, và **chuỗi tính toán phụ thuộc**.

1. **#16 `Foldable` (`Tree<T>::fold`)**:
   Biến một cấu trúc dữ liệu chứa nhiều phần tử (mảng, danh sách, hay cây nhị phân `Tree<T>`) về một giá trị kết quả duy nhất bằng cách cung cấp giá trị khởi tạo `init: B` và hàm tích lũy `f: (B, Item) -> B`. Trên `Tree<T>` (`Leaf` hoặc `Node(left, val, right)`), hàm đệ quy nội bộ `walk` thực hiện duyệt trung thứ tự (*in-order traversal*: nhánh trái → nút hiện tại → nhánh phải). Luật duy nhất của `Foldable` là **tương đương với gấp danh sách**: kết quả gấp cây phải giống hệt kết quả bạn thu thập mọi phần tử của cây ra `Vec` rồi chạy `fold`. Cây rỗng `Tree::Leaf` trả về ngay `init` (khi `init = Monoid::empty()`, cây rỗng trả về phần tử đơn vị).

2. **#17 `Traversable` (`traverse_vec_result`, `traverse_vec_option`)**:
   Nếu `Functor` đổi ruột bên trong mà giữ nguyên vỏ (`Vec<A> -> Vec<Result<B, E>>`), thì **`Traversable` (kết hợp `Functor + Foldable`) lật ngược hai tầng vỏ bọc** thành `Result<Vec<B>, E>`. Trong Rust 2024, bạn không cần nhớ tên trait rời rạc vì `Iterator::map` nối tiếp `.collect::<Result<Vec<_>, _>>()` (hoặc `Option::transpose()`) tự động kích hoạt `FromIterator` dùng `try_fold` bên dưới: nó vừa **biến đổi vừa kiểm tra trong đúng một lượt duyệt**, và **ngắn mạch lập tức** ở phần tử `Err`/`None` đầu tiên mà không tính toán phần còn lại của danh sách.

3. **#18 `Chain` (`and_then` / `flat_map`) & #20 `Monad`**:
   - **`Chain`** cung cấp phép buộc (`bind`) nối tiếp một bước tính toán phụ thuộc vào giá trị bên trong bước trước (`A -> F<B>`), tuân luật kết hợp: `m.chain(f).chain(g) == m.chain(|x| f(x).chain(g))`.
   - **`Monad`** là giao điểm của **`Applicative + Chain`** (`pub trait Monad<U>: Chain<U> + Functor<U>` trong bản rút gọn của `phu_luc_a`, kèm hàm nhấc `of_*`), ràng buộc thêm hai luật *Đơn vị trái* (`of(a).chain(f) == f(a)`) và *Đơn vị phải* (`m.chain(of) == m`).

4. **#19 `ChainRec` — Giải pháp Trampoline chống Tràn Ngăn xếp trong Rust**:
   Đây là cấu trúc thực dụng bậc nhất trong nhóm 6 cấu trúc bổ sung ngoài Chương 18–20. Hãy đặt một câu hỏi kỹ thuật trực diện: **Tại sao viết vòng lặp đệ quy `fn loop_opt(n: u32) -> Option<u32>` lại an toàn ở Haskell nhưng cực kỳ nguy hiểm ở Rust?**
   - Trong đặc tả ngôn ngữ Rust, **không có bất kỳ cam kết tối ưu hóa lời gọi đuôi (*Tail Call Optimization — TCO*) nào**. Ở bản biên dịch gỡ lỗi (`cargo test` hoặc `cargo run` mặc định khi không bật `--release`), mỗi lời gọi đệ quy đều cấp phát một khung ngăn xếp (*Stack Frame*) mới trên bộ nhớ tiến trình — thường chỉ giới hạn khoảng `2 MB` đến `8 MB`. Thậm chí ngay cả khi bật `--release`, nếu hàm có biến cần chạy hàm hủy `Drop` sau lời gọi hoặc gọi gián tiếp qua `Box<dyn Fn>`, bộ tối ưu hóa LLVM cũng **bị cấm** biến lời gọi đuôi thành lệnh nhảy `JMP`.
   - Giải pháp chuẩn của Fantasy Land (tương đương mô hình *Trampoline*) là bắt hàm bước trả về một kiểu tổng `Step<A, B>` (chính là `std::ops::ControlFlow` trong Rust chuẩn):
     - `Step::Continue(next_state)`: báo hiệu *"chưa xong, hãy thay trạng thái hiện tại bằng `next_state` và chạy tiếp bước sau"*.
     - `Step::Finished(result)`: báo hiệu *"đã hoàn tất, trả về kết quả cuối `result`"*.

   Quan sát sơ đồ **dấu vết khung ngăn xếp (*Stack Frame Trace*)** khi chạy `1.000.000` bước đếm:

```text
SO SÁNH NGĂN XẾP THỰC THI KHI CHẠY 1.000.000 VÒNG LẶP ĐƠN NGUYÊN (RUST 2024)

[A] ĐỆ QUY ĐƠN NGUYÊN THUẦN: `count_down(n).and_then(...)` (NGUY HIỂM!)
    Stack (giới hạn ~8 MB):
    ┌─────────────────────────────────────────┐
    │ Frame #1       : n = 1_000_000          │ (chờ kết quả từ Frame #2)
    │ Frame #2       : n =   999_999          │ (chờ kết quả từ Frame #3)
    │ ...                                     │
    │ Frame #250_000 : n =   750_000          │ ──► VƯỢT NGƯỠNG STACK -> CRASH (SIGSEGV)!
    └─────────────────────────────────────────┘
    Độ phức tạp không gian Stack: O(N) — chắc chắn sập ở bản debug!

[B] CHAINREC TRAMPOLINE: `chain_rec_option((0, 1_000_000), step)` (TRONG `phu_luc_a`)
    Stack (CHỈ 1 KHUNG CỐ ĐỊNH):
    ┌─────────────────────────────────────────┐
    │ Frame `chain_rec_option`:               │
    │   let mut current = (0, 1_000_000);     │ ◄── Ghi đè tại chỗ mỗi vòng `loop`!
    ├─────────────────────────────────────────┤
    │ Frame tạm `step(current)` (16–32 bytes) │ ──► Trả Step::Continue((1, 999_999)) rồi POP NGAY!
    └─────────────────────────────────────────┘
    Nếu `step` trả `None`: toán tử `?` thoát ngay khỏi `chain_rec_option`.
    Nếu `step` trả `Some(Step::Finished(b))`: trả `Some(b)`.
    Độ phức tạp không gian Stack: O(1) — chạy 1.000.000 hay 1 tỷ vòng đều chỉ tốn ~64 byte Stack!
```

Đó chính là lý do bài kiểm thử `chainrec_does_not_overflow_the_stack` trong `code/phu_luc_a/src/main.rs` chạy trọn vẹn **1.000.000 bước** trên `Option` ngay cả trong chế độ `debug` mà không tốn thêm một byte ngăn xếp nào — và cũng là cơ chế đằng sau `std::ops::ControlFlow` điều khiển vòng lặp tác tử AI ở [Chương 116](./chuong_116.md) và [Chương 121](./chuong_121.md).

---

### 6. Nhánh 3c — Đối ngẫu của Đơn nguyên: `Extend` & `Comonad` (`Window<T>` Zipper)

Nếu `Monad` là một trong những khái niệm được bàn luận nhiều nhất trong lập trình hàm, thì **đối ngẫu (*dual*)** đối xứng gương của nó — **`Extend` và `Comonad`** — lại là bí quyết thiết kế cực kỳ sạch sẽ cho mọi bài toán tính toán theo vùng lân cận (*neighborhood / stencil computation*). Trong lý thuyết phạm trù, khi bạn đảo ngược toàn bộ chiều mũi tên của một định nghĩa, bạn thu được cấu trúc đối ngẫu của nó:

| Chiều biến đổi | `Monad` (Nhánh `Chain` + `of`) | `Comonad` (Nhánh `Extend` + `extract`) |
|---|---|---|
| **Phép nhấc / rút** | `of : A -> F<A>` (đặt giá trị vào hộp) | `extract : &F<A> -> &A` (lấy giá trị đang được chú ý ra) |
| **Phép nối rộng** | `chain : (F<A>, A -> F<B>) -> F<B>` | `extend : (F<A>, &F<A> -> B) -> F<B>` |
| **Góc nhìn bản chất** | Từ **1 giá trị**, sinh ra **1 ngữ cảnh mới** | Từ **toàn bộ ngữ cảnh**, tính ra **1 giá trị mới** |
| **Điều kiện bất biến** | Hộp **có thể rỗng hoặc lỗi** (`Option`, `Result`) | Hộp **bắt buộc luôn có ít nhất 1 tâm điểm** (không thể rỗng!) |
| **Luật đơn vị trái** | `of(a).chain(f) == f(a)` | `w.extend(f).extract() == f(&w)` |
| **Luật đơn vị phải** | `m.chain(of) == m` | `w.extend(|c| *c.extract()) == w` |

Một chi tiết thiết kế rất đắt giá riêng cho Rust xuất hiện ngay ở dòng định nghĩa hai trait trong `code/phu_luc_a/src/main.rs`:
**Tại sao `Extract` lại được tách thành một trait độc lập thay vì đặt chung phương thức `extract` vào bên trong `Comonad<U>` hay `Extend<U>`?**
Quan sát chữ ký: `Extend<U>` mang tham số kiểu đích `<U>` (vì kết quả của `extend` là `Window<U>`, có thể khác kiểu gốc `T`). Tuy nhiên, phép `extract(&self) -> &Self::Inner` chỉ đọc ra giá trị gốc bên trong `Window<T>` và **hoàn toàn không liên quan gì tới kiểu đích `U`**! Nếu bạn gộp `fn extract(&self)` vào trong `trait Comonad<U>`, trình biên dịch `rustc` sẽ không thể suy luận được `U` là kiểu nào mỗi khi bạn chỉ muốn gọi `window.extract()`, lập tức phát ra lỗi **`E0283: type annotations needed`** bắt bạn viết dài dòng `<Window<i64> as Comonad<()>>::extract(&w)`! Tách riêng `trait Extract { type Inner; fn extract(&self) -> &Self::Inner; }` rồi ghép `pub trait Comonad<U>: Extend<U> + Extract {}` giúp `window.extract()` gọi tự nhiên không cần một chú thích kiểu thừa nào.

Để thấy sức mạnh trực quan của `Extend` và `Comonad`, hãy theo dõi cấu trúc **Con trỏ trượt (*Zipper*) `Window<T>`** gồm ba phần: danh sách các phần tử phía trước (`prev: Vec<T>`), phần tử tiêu điểm hiện tại (`focus: T`), và danh sách các phần tử phía sau (`next: Vec<T>`). Vì `focus: T` luôn tồn tại (không phải `Option<T>`), hàm `extract()` luôn an toàn tuyệt đối và không bao giờ hoảng loạn.

Quan sát vết thực thi của `window.extend(...)` khi tính **tổng 3 ô lân cận** (ô ngay trước + ô hiện tại + ô ngay sau) trên dãy `[1, 2, [3], 4, 5]`:

```text
VẾT THỰC THI `Window<i64>::extend` (BỘ LỌC LÂN CẬN 3 Ô — TỪNG BƯỚC DỊCH TIÊU ĐIỂM)

Đầu vào gốc: Window { prev: [1, 2], focus: 3, next: [4, 5] }
Dải phẳng `all`: [ 1, 2, 3, 4, 5 ]   (chỉ số tâm gốc n = 2)

Hàm bước `f(w)`: w.prev.last().unwrap_or(0) + w.focus + w.next.first().unwrap_or(0)

  Bước trượt i = 0 (thuộc `prev`):  prev=[]     [1]  next=[2, 3, 4, 5]  ──► 0 + 1 + 2 =  3
  Bước trượt i = 1 (thuộc `prev`):  prev=[1]    [2]  next=[3, 4, 5]     ──► 1 + 2 + 3 =  6
  Bước trượt i = 2 (`focus` gốc ):  prev=[1, 2] [3]  next=[4, 5]        ──► 2 + 3 + 4 =  9
  Bước trượt i = 3 (thuộc `next`):  prev=[1,2,3][4]  next=[5]           ──► 3 + 4 + 5 = 12
  Bước trượt i = 4 (thuộc `next`):  prev=[1..4] [5]  next=[]            ──► 4 + 5 + 0 =  9

Kết quả trả về: Window { prev: [3, 6], focus: 9, next: [12, 9] }
  • Kiểm tra Luật đơn vị trái: *w.clone().extend(f).extract() == 9 == f(&w) ✓
  • Kiểm tra Luật đơn vị phải: w.clone().extend(|c| *c.extract()) == w       ✓
```

Nhìn vào phép trượt tự động trên: bạn **không hề viết một vòng lặp `for i in 0..len` nào đụng vào chỉ mục `i - 1` hay `i + 1`** (vốn rất hay gây hoảng loạn `index out of bounds` ở hai đầu mảng), mà chỉ viết một hàm cục bộ mô tả công thức tại *một tiêu điểm tùy ý* — rồi `extend` tự nhân bản góc nhìn đó ra khắp mọi vị trí trên toàn bộ cấu trúc. Chính cơ chế này đứng sau các bộ lọc làm mịn ảnh 2D, đường trung bình trượt trên chuỗi dữ liệu tài chính, mô phỏng tế bào *Conway's Game of Life*, và mẫu **Huet Tree Zipper** dùng để định vị con trỏ trên cây giao diện ở [Chương 119](./chuong_119.md).

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Hãy trả lời ba câu hỏi sau về `ChainRec` và `Comonad`:

1. Trong hàm `chain_rec_option`, tại sao ta phải trả về `Option<Step<A, B>>` thay vì viết hai hàm đệ quy gọi nhau? Nếu một bước trong `1.000.000` vòng gặp điều kiện lỗi và trả về `None`, chuyện gì xảy ra với các vòng lặp còn lại và dung lượng Stack?
2. Tại sao kiểu `Option<T>` **không thể** là một `Comonad` hoàn chỉnh (cụ thể là không thể cài đặt `Extract` an toàn cho mọi `T`), trong khi `Window<T>` lại cài đặt được `Comonad`?
3. Cho `w = Window { prev: vec![10], focus: 20, next: vec![30] }`. Kết quả của biểu thức `w.clone().extend(|c| c.prev.len() + c.next.len()).extract()` là bao nhiêu, và nó kiểm chứng luật nào nếu đối chiếu với một hàm `f` bất kỳ?

- **Phân tích**:
  1. **Trả về `Option<Step<A, B>>` chuyển quyền điều phối vòng lặp về lệnh `loop` tại một Stack Frame duy nhất**. Nếu tại bất kỳ vòng nào `step(current)` trả về `None`, toán tử `?` trong `match step(current)?` lập tức thoát khỏi `chain_rec_option` và trả về `None` ngay (ngắn mạch), không chạy các vòng còn lại và Stack luôn giữ nguyên độ sâu $O(1)$.
  2. **`Comonad` đòi hỏi hàm toàn phần `extract(&self) -> &T` phải luôn rút ra được một giá trị `T` hợp lệ từ bất kỳ thể hiện nào của hộp**. Với `Option<T>`, trường hợp `None` không chứa giá trị `T` nào nên không thể cài đặt `extract` mà không `panic!`. Ngược lại, `Window<T>` có trường `focus: T` bắt buộc luôn tồn tại theo thiết kế kiểu dữ liệu, nên `extract` luôn thành công `100%`.
  3. **Giá trị trả về là `&2` (`2`)**. Tại vị trí `focus` gốc (`20`), `w.prev` có `1` phần tử (`[10]`) và `w.next` có `1` phần tử (`[30]`), nên `f(&w) = 1 + 1 = 2`. Sau khi chạy `extend(f)` rồi gọi `.extract()`, giá trị tại tâm chính là `f(&w) = 2` — kiểm chứng trực diện **Luật đơn vị trái của Comonad**: `w.extend(f).extract() == f(&w)`.
</details>

---

### 7. Ba Đánh đổi Thiết kế Rust 2024: Mô phỏng HKT vs GAT, Quy tắc Mồ côi & Sở hữu Chữ ký

Khi đối chiếu bản đặc tả Fantasy Land viết cho JavaScript với mã nguồn thực thi trong `code/phu_luc_a/src/main.rs`, ta nhận ra **ba điểm khác biệt mang tính bản chất của ngôn ngữ Rust** mà mỗi kỹ sư đều phải nắm vững:

1. **Không có Kiểu bậc cao (*HKT* bậc `* -> *`) — Mô phỏng `HKT<U>` vs `GAT`**:
   Trong Fantasy Land (hoặc Haskell), một `trait Functor` lý tưởng viết là:
   ```rust,ignore
   // ❌ Không hợp lệ trong Rust: `Self` là kiểu cụ thể (bậc *), không thể nhận `<B>` như `Self<B>`!
   trait Functor {
       fn map<A, B>(self: Self<A>, f: impl FnMut(A) -> B) -> Self<B>;
   }
   ```
   Vì Rust chỉ hỗ trợ tham số hóa trên kiểu cụ thể (như `Option<i32>`), chứ không cho truyền riêng bộ tạo kiểu chưa điền tham số (như `Option`), `phu_luc_a` sử dụng kỹ thuật **mô phỏng HKT bằng kiểu liên kết** (tương tự thư viện [`fp-core.rs`](https://github.com/JasonShin/fp-core.rs)):
   ```rust,ignore
   pub trait HKT<U> {
       type Current;
       type Target;
   }
   ```
   Bằng cách cài `HKT<U>` cho `Option<T>`, `Vec<T>`, `Result<T, E>` và `Window<T>`, ta hỏi trực tiếp kiểu hiện tại xem ruột đang là gì (`Current = T`) và sau khi đổi sang `U` thì vỏ trở thành gì (`Target = Option<U>`). Nhược điểm của `HKT<U>` là tham số `<U>` dính lên tên trait `Functor<U>`, `Chain<U>`, `Extend<U>`. Nếu viết hàm tổng quát cần ánh xạ qua nhiều kiểu đích liên tiếp, từ Rust `1.65` trở đi bạn có thể nâng cấp sang **Generic Associated Types (`GAT`)** với `type Target<U>;` như đã trình bày chi tiết ở [Chương 19](./chuong_19.md).

2. **Tính nhất quán (`E0119`) và Quy tắc Mồ côi (`E0117`) buộc phải dùng Kiểu bọc**:
   - Một kiểu số như `i64` hay `u8` có nhiều phép toán hợp lệ tạo thành `Semigroup`/`Monoid` (cộng `Sum`, nhân `Product`, cực đại `Max`, cộng đồng dư `Mod4`). Rust cấm cài đặt hai lần cùng một trait lên cùng một kiểu gốc (`E0119`) để bảo đảm tính nhất quán toàn chương trình.
   - Quy tắc mồ côi cấm cài trait ngoài cho kiểu ngoài (`E0117`), và cũng không cho phép gắn phương thức `compose_with` trực tiếp lên mọi closure `Fn(A) -> B` một cách đồng nhất. Lối ra duy nhất — và cũng rất an toàn — là **kiểu bọc (*Newtype*)** như `Sum(i64)`, `Mod4(u8)`, `Func<A, B>`, `Predicate<A>`. Với `#[repr(transparent)]`, các kiểu bọc đơn trường như `Sum` hay `Mod4` hoàn toàn có chi phí bộ nhớ bằng `0` byte so với kiểu nguyên thủy.

3. **Quyền sở hữu và Vay mượn định hình chữ ký hàm**:
   JavaScript và Haskell ẩn giấu chi phí sao chép hoặc chia sẻ bộ nhớ sau bộ gom rác. Trong Rust, chữ ký của từng cấu trúc phản ánh chính xác mô hình sở hữu và hiệu năng phần cứng:

   | Hình dạng chữ ký | Đại diện trong `phu_luc_a` | Ý nghĩa sở hữu & Lợi ích phần cứng |
   |---|---|---|
   | `fn compose(self, other: Self) -> Self` | `Semigroup`, `Group::invert`, `Extend::extend` | **Tiêu thụ giá trị**: cho phép `String`/`Vec` tái sử dụng trực tiếp vùng đệm Heap thay vì cấp phát lại $O(N^2)$ |
   | `fn equals(&self, other: &Self) -> bool` | `Setoid`, `Ord::compare`, `Func::run`, `Predicate::check` | **Chỉ mượn đọc**: kiểm tra hoặc thực thi lặp lại nhiều lần mà không mất quyền sở hữu |
   | `fn extract(&self) -> &Self::Inner` | `Extract` (của `Comonad`) | **Trả về tham chiếu mượn**: rút tiêu điểm ra đọc tại chỗ với `0` lần gọi `.clone()` |

---

### 8. Đối chiếu Liên Ngôn ngữ (`C/C++` vs `Python/JS` vs `Go` vs `Rust 2024`) & Chuẩn mực *Effective Rust*

Bảng dưới đây đối chiếu cách bốn nhóm ngôn ngữ tiếp cận cùng hệ sinh thái 24 cấu trúc đại số và những đánh đổi về chi phí thực thi:

| Khía cạnh thiết kế | `C / C++` | `Python / JavaScript (gốc Fantasy Land)` | `Go` | `Rust 2024` |
|---|---|---|---|---|
| **Cơ chế mã hóa đại số** | C++20 `concepts` + nạp chồng toán tử (`operator+`), dễ xung đột ẩn nếu dùng chung một kiểu | Duck typing động; Fantasy Land dùng chuỗi tên hàm chuẩn hóa (`fantasy-land/map`, `fantasy-land/chain`) kiểm tra lúc chạy | Interface cấu trúc đơn giản + generics (Go 1.18+), thiếu phương thức liên kết bậc cao và toán tử nạp chồng | **Trait + Kiểu bọc `#[repr(transparent)]` + `HKT<U>` / `GAT`**, kiểm chứng ràng buộc kiểu hoàn toàn lúc biên dịch |
| **Tương đương & `NaN` (`Setoid` / `Ord`)** | `unordered_map<double>` biên dịch lọt, gây lỗi tìm kiếm âm thầm nếu có `NaN` | `NaN !== NaN` trong JS và `float('nan')` trong Python lọt vào `Set`/`dict` | `==` cho phép trên `float64`, `NaN` làm khóa `map[float64]V` tạo mục không thể xóa | Tách đôi **`PartialEq` vs `Eq`** và **`PartialOrd` vs `Ord`** — chặn `f64` khỏi `HashMap`/`BTreeMap` lúc biên dịch |
| **Hiệu năng khi gộp (`Semigroup` / `Extend`)** | Dễ copy nếu thiếu move semantics (`std::move`), hoặc dễ lỗi tham chiếu treo | Chuỗi và mảng bất biến tạo rác Heap liên tục khi `concat`/`map`, phụ thuộc GC dọn | Phải cấp phát lại slice/string hoặc truyền con trỏ có nguy cơ sửa chung ngoài ý muốn | **`self` theo giá trị** tái sử dụng bộ đệm Heap (`push_str`, `append`), **`extract(&self) -> &T`** đọc không sao chép |
| **Đệ quy an toàn ngăn xếp (`ChainRec`)** | Dựa vào tối ưu TCO của GCC/Clang (không bảo đảm khi tắt `-O2` hoặc có destructor) | JS (trừ Safari) hầu như không bật TCO; Python giới hạn `1.000` tầng đệ quy; `ChainRec` dùng `while` | Không có TCO; Go tự mở rộng goroutine stack trên Heap nhưng vẫn tốn bộ nhớ nếu sâu hàng triệu tầng | Dùng **`loop` + `Step`/`ControlFlow`** (`chain_rec_option`) chạy triệu bước ở mức **`O(1)` Stack** bất kể bản debug hay release |
| **Xác thực song song vs tuần tự** | Tự viết vòng lặp gom lỗi thủ công; ngoại lệ C++ chỉ mang 1 lỗi tại một thời điểm | JS `Promise.allSettled` gom lỗi bất đồng bộ; thiếu tách biệt tĩnh `Validation` vs `Result` | Trả `(val, err)` ép viết `if err != nil` ngắn mạch, dễ bỏ quên kiểm tra | Tách rạch ròi **`Validation` (Applicative gom đủ lỗi)** khỏi **`Result` + `?` (Monad ngắn mạch)** |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Cài nhiều ngữ nghĩa phép gộp lên thẳng `i64` hoặc vi phạm Quy tắc Mồ côi**:
   - ❌ **Đối mẫu**: Viết hai khối `impl Semigroup for i64` cho phép cộng và phép nhân (`E0119`), hoặc cài đặt `impl Display for Vec<T>` trực tiếp (`E0117`).
   - ✅ **Chuẩn mực**: Tạo các kiểu bọc cục bộ `#[repr(transparent)]` (`Sum`, `Product`, `Mod4`, `Func`, `Predicate`) để tách biệt ngữ nghĩa tại thời điểm biên dịch mà vẫn giữ nguyên `0` byte chi phí bộ nhớ.
2. **Dùng đệ quy `and_then` / `chain` cho vòng lặp hàng trăm nghìn bước**:
   - ❌ **Đối mẫu**: Viết `fn step_rec(n: u32) -> Option<u32> { if n == 0 { Some(0) } else { Some(n).and_then(|k| step_rec(k - 1)) } }` rồi tin tưởng trình biên dịch sẽ tự tối ưu hóa lời gọi đuôi.
   - ✅ **Chuẩn mực**: Chuyển sang mẫu **`ChainRec` (`loop` + `Step` hoặc `std::ops::ControlFlow`)** để giữ cố định 1 khung ngăn xếp duy nhất trong mọi chế độ biên dịch.
3. **Gộp `extract()` vào chung trait có tham số kiểu đích `Extend<U>`**:
   - ❌ **Đối mẫu**: Khai báo `trait Comonad<U>: HKT<U> { fn extract(&self) -> &Self::Current; fn extend<F>(self, f: F) -> Self::Target; }`, khiến mọi lời gọi `w.extract()` bị kẹt vì không suy luận được `U` (`E0283`).
   - ✅ **Chuẩn mực**: Tách **`trait Extract { type Inner; fn extract(&self) -> &Self::Inner; }`** độc lập khỏi **`Extend<U>`**, rồi hợp nhất bằng siêu trait đánh dấu `pub trait Comonad<U>: Extend<U> + Extract {}`.
4. **Dùng `Result` ngắn mạch hoặc `f64` trần khi cần gom đủ lỗi và tra cứu bảng băm**:
   - ❌ **Đối mẫu**: Dùng `?` khi xác thực nhiều trường độc lập (bắt người dùng sửa từng lỗi một), hoặc dùng `f64` thô trong khóa tra cứu/tập hợp mà bỏ qua trường hợp `NaN`.
   - ✅ **Chuẩn mực**: Dùng **`Applicative` (`Validation` + `ap_validation`)** để gom toàn bộ lỗi của các nhánh độc lập trong một lượt; và dùng kiểu bọc kiểm chứng như `OrderedF64` (Chương 18) nhằm bảo toàn luật phản xạ của **Setoid** và thứ tự của **Ord**.
5. **Thử nghiệm một vài ví dụ tĩnh rồi kết luận cài đặt đã đúng luật đại số**:
   - ❌ **Đối mẫu**: Chỉ viết 1 phép thử như `assert_eq!(Sum(2).compose(Sum(3)), Sum(5))` rồi bỏ qua luật kết hợp, phần tử đơn vị và phần tử nghịch đảo ở các biên `i64::MIN` hay danh sách rỗng.
   - ✅ **Chuẩn mực**: Viết **unit test kiểm chứng từng bộ luật đại số** (`setoid`, `ord`, `semigroup_associative`, `monoid_identity`, `group_inverse`, `functor`, `chainrec`, `comonad`) giống cấu trúc `mod laws` trong `code/phu_luc_a/src/main.rs`.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Thay vì đọc một tệp mã nguồn khổng lồ gần 1.000 dòng ngay từ đầu, bạn hãy chạy tuần tự **5 thí nghiệm độc lập** dưới đây. Mỗi thí nghiệm bóc tách gọn gàng một nhóm cấu trúc đại số trong bức tranh 24 cấu trúc, giúp bạn kiểm chứng từng định nghĩa, từng bất biến và từng luật toán học trước khi ghép tất cả vào crate `code/phu_luc_a`.

### Thí nghiệm 1: Nhánh 1 — `Setoid`, `Ord`, `Semigroup`, `Monoid` & `Group` (`Sum`, `Mod4`, `String`)

Thí nghiệm đầu tiên cài đặt 5 cấu trúc của Nhánh 1. Chú ý cách `Sum(i64)` và `Mod4(u8)` đạt đầy đủ tới bậc `Group` (kể cả tại `Sum(i64::MIN)` nhờ `wrapping_add` / `wrapping_neg`), trong khi `String` chỉ dừng ở bậc `Monoid` và `combine_all` gộp được mọi `Monoid` bất kỳ kể cả mảng rỗng:

```rust
use std::cmp::Ordering;

pub trait Setoid {
    fn equals(&self, other: &Self) -> bool;
}

pub trait Ord: Setoid {
    fn compare(&self, other: &Self) -> Ordering;
    fn less_or_equal(&self, other: &Self) -> bool {
        self.compare(other) != Ordering::Greater
    }
}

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
pub struct Sum(pub i64);

impl Setoid for Sum {
    fn equals(&self, other: &Self) -> bool { self.0 == other.0 }
}
impl Ord for Sum {
    fn compare(&self, other: &Self) -> Ordering { self.0.cmp(&other.0) }
}
impl Semigroup for Sum {
    fn compose(self, other: Self) -> Self { Sum(self.0.wrapping_add(other.0)) }
}
impl Monoid for Sum {
    fn empty() -> Self { Sum(0) }
}
impl Group for Sum {
    fn invert(self) -> Self { Sum(self.0.wrapping_neg()) }
}

#[repr(transparent)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mod4(pub u8);

impl Setoid for Mod4 {
    fn equals(&self, other: &Self) -> bool { self.0 % 4 == other.0 % 4 }
}
impl Semigroup for Mod4 {
    fn compose(self, other: Self) -> Self { Mod4((self.0 + other.0) % 4) }
}
impl Monoid for Mod4 {
    fn empty() -> Self { Mod4(0) }
}
impl Group for Mod4 {
    fn invert(self) -> Self { Mod4((4 - self.0 % 4) % 4) }
}

impl Semigroup for String {
    fn compose(mut self, other: Self) -> Self {
        self.push_str(&other);
        self
    }
}
impl Monoid for String {
    fn empty() -> Self { String::new() }
}

pub fn combine_all<M: Monoid>(list: impl IntoIterator<Item = M>) -> M {
    list.into_iter().fold(M::empty(), |acc, x| acc.compose(x))
}

fn main() {
    assert!(Sum(5).equals(&Sum(5)));
    assert!(Sum(3).less_or_equal(&Sum(9)));
    assert_eq!(combine_all([Sum(10), Sum(-3), Sum(5)]), Sum(12));
    assert_eq!(Sum(i64::MIN).compose(Sum(i64::MIN).invert()), Sum::empty());
    assert!(Mod4(3).compose(Mod4(3).invert()).equals(&Mod4::empty()));
    assert_eq!(combine_all(["Rust ", "2024"].map(String::from)), "Rust 2024");
    println!("Thí nghiệm 1 OK: Setoid, Ord, Semigroup, Monoid, Group");
}
```

### Thí nghiệm 2: Nhánh 2 — `Semigroupoid`, `Category`, `Profunctor` & `Contravariant`

Thí nghiệm thứ hai đóng gói hàm `Fn(A) -> B` vào `Func<A, B>` và vị từ vào `Predicate<A>`. Hãy chú ý cách `promap` điều chỉnh cả hai đầu `C -> A` và `B -> D` quanh hàm đếm ký tự `String -> usize`, còn `contramap` đẩy hàm `&String -> i64` ngược vào trước `Predicate<i64>`:

```rust
pub struct Func<A, B>(Box<dyn Fn(A) -> B>);

impl<A, B> Func<A, B> {
    pub fn new(f: impl Fn(A) -> B + 'static) -> Self {
        Func(Box::new(f))
    }
    pub fn run(&self, a: A) -> B {
        (self.0)(a)
    }
}

impl<A: 'static, B: 'static> Func<A, B> {
    pub fn compose_with<C: 'static>(self, next: Func<B, C>) -> Func<A, C> {
        Func::new(move |a| next.run(self.run(a)))
    }

    pub fn promap<C: 'static, D: 'static>(
        self,
        prev: impl Fn(C) -> A + 'static,
        next: impl Fn(B) -> D + 'static,
    ) -> Func<C, D> {
        Func::new(move |c| next(self.run(prev(c))))
    }
}

pub fn identity<A>() -> Func<A, A> {
    Func::new(|a| a)
}

pub struct Predicate<A>(Box<dyn Fn(&A) -> bool>);

impl<A: 'static> Predicate<A> {
    pub fn new(f: impl Fn(&A) -> bool + 'static) -> Self {
        Predicate(Box::new(f))
    }
    pub fn check(&self, a: &A) -> bool {
        (self.0)(a)
    }
    pub fn contramap<B: 'static>(self, f: impl Fn(&B) -> A + 'static) -> Predicate<B> {
        Predicate::new(move |b| self.check(&f(b)))
    }
}

fn main() {
    let times2 = Func::new(|x: i64| x * 2);
    let plus3 = Func::new(|x: i64| x + 3);
    assert_eq!(times2.compose_with(plus3).run(10), 23);
    assert_eq!(identity::<i64>().run(42), 42);

    let char_count = Func::new(|s: String| s.chars().count());
    let adapted = char_count.promap(|n: i64| format!("ID-{n}"), |len| len * 100);
    assert_eq!(adapted.run(7), 400); // "ID-7".len() == 4 -> 400

    let is_even = Predicate::new(|n: &i64| n % 2 == 0);
    let even_len = is_even.contramap(|s: &String| s.chars().count() as i64);
    assert!(even_len.check(&"Rust".to_string()));
    assert!(!even_len.check(&"Cargo".to_string()));
    println!("Thí nghiệm 2 OK: Semigroupoid, Category, Profunctor, Contravariant");
}
```

### Thí nghiệm 3: Nhánh 3a — Mô phỏng `HKT<U>`, `Functor`, `Filterable`, `Bifunctor`, `Apply` & `Applicative`

Thí nghiệm thứ ba minh họa cách dùng trait `HKT<U>` để cài đặt giao diện thống nhất cho `Functor`, `Filterable` cùng `Bifunctor`, sau đó đối chiếu `ap_option` với `ap_validation` (gom đủ cả hai lỗi thay vì ngắn mạch):

```rust
pub trait HKT<U> {
    type Current;
    type Target;
}
impl<T, U> HKT<U> for Option<T> {
    type Current = T;
    type Target = Option<U>;
}
impl<T, U> HKT<U> for Vec<T> {
    type Current = T;
    type Target = Vec<U>;
}
impl<T, U, E> HKT<U> for Result<T, E> {
    type Current = T;
    type Target = Result<U, E>;
}

pub trait Functor<U>: HKT<U> {
    fn fmap<F: FnMut(Self::Current) -> U>(self, f: F) -> Self::Target;
}
impl<T, U> Functor<U> for Option<T> {
    fn fmap<F: FnMut(T) -> U>(self, f: F) -> Option<U> { self.map(f) }
}
impl<T, U> Functor<U> for Vec<T> {
    fn fmap<F: FnMut(T) -> U>(self, f: F) -> Vec<U> { self.into_iter().map(f).collect() }
}

pub trait Filterable<U>: HKT<U> {
    fn filter_map<F: FnMut(Self::Current) -> Option<U>>(self, f: F) -> Self::Target;
}
impl<T, U> Filterable<U> for Vec<T> {
    fn filter_map<F: FnMut(T) -> Option<U>>(self, f: F) -> Vec<U> {
        self.into_iter().filter_map(f).collect()
    }
}

pub trait Bifunctor<C, D> {
    type Left;
    type Right;
    type Output;
    fn bimap(self, f: impl FnOnce(Self::Left) -> C, g: impl FnOnce(Self::Right) -> D) -> Self::Output;
}
impl<A, B, C, D> Bifunctor<C, D> for Result<A, B> {
    type Left = A;
    type Right = B;
    type Output = Result<C, D>;
    fn bimap(self, f: impl FnOnce(A) -> C, g: impl FnOnce(B) -> D) -> Result<C, D> {
        match self { Ok(a) => Ok(f(a)), Err(b) => Err(g(b)) }
    }
}

pub fn of_option<A>(a: A) -> Option<A> { Some(a) }
pub fn ap_option<A, B>(func: Option<Box<dyn Fn(A) -> B>>, value: Option<A>) -> Option<B> {
    match (func, value) { (Some(f), Some(a)) => Some(f(a)), _ => None }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Validation<T> {
    Valid(T),
    Invalid(Vec<String>),
}
pub fn ap_validation<A, B>(func: Validation<Box<dyn Fn(A) -> B>>, value: Validation<A>) -> Validation<B> {
    match (func, value) {
        (Validation::Valid(f), Validation::Valid(a)) => Validation::Valid(f(a)),
        (Validation::Invalid(mut e1), Validation::Invalid(e2)) => {
            e1.extend(e2);
            Validation::Invalid(e1)
        }
        (Validation::Invalid(e), _) | (_, Validation::Invalid(e)) => Validation::Invalid(e),
    }
}

fn main() {
    assert_eq!(Some(5i32).fmap(|x| x + 1), Some(6));
    assert_eq!(vec!["1", "x", "3"].filter_map(|s| s.parse::<i32>().ok()), vec![1, 3]);
    let res: Result<i32, i32> = Err(2);
    assert_eq!(res.bimap(|a| a + 1, |b| b * 10), Err(20));

    let f: Option<Box<dyn Fn(i32) -> i32>> = of_option(Box::new(|x| x * 3));
    assert_eq!(ap_option(f, of_option(7)), Some(21));

    let bad_fn: Validation<Box<dyn Fn(i32) -> i32>> = Validation::Invalid(vec!["Thiếu tên".into()]);
    let bad_val: Validation<i32> = Validation::Invalid(vec!["Sai tuổi".into()]);
    assert_eq!(
        ap_validation(bad_fn, bad_val),
        Validation::Invalid(vec!["Thiếu tên".into(), "Sai tuổi".into()])
    );
    println!("Thí nghiệm 3 OK: Functor, Filterable, Bifunctor, Apply, Applicative");
}
```

### Thí nghiệm 4: Nhánh 3b — `Alt`, `Plus`, `Alternative`, `Foldable`, `Traversable`, `Chain`, `Monad` & `ChainRec`

Thí nghiệm thứ tư hợp nhất chuỗi dự phòng `Alternative`, phép gấp cây `Tree::fold`, phép đảo vỏ `Traversable`, phép buộc `Chain`/`Monad` và phép lặp `ChainRec` chạy **1.000.000 vòng** trên một khung ngăn xếp cố định:

```rust
pub trait HKT<U> {
    type Current;
    type Target;
}
impl<T, U> HKT<U> for Option<T> {
    type Current = T;
    type Target = Option<U>;
}
impl<T, U, E> HKT<U> for Result<T, E> {
    type Current = T;
    type Target = Result<U, E>;
}

pub trait Alt { fn alt(self, other: Self) -> Self; }
pub trait Plus: Alt + Sized { fn zero() -> Self; }
pub trait Alternative: Plus {}
impl<T> Alt for Option<T> { fn alt(self, other: Self) -> Self { self.or(other) } }
impl<T> Plus for Option<T> { fn zero() -> Self { None } }
impl<T> Alternative for Option<T> {}

pub trait Foldable {
    type Item;
    fn fold<B>(self, init: B, f: impl FnMut(B, Self::Item) -> B) -> B;
}
#[derive(Debug, Clone, PartialEq)]
pub enum Tree<T> {
    Leaf,
    Node(Box<Tree<T>>, T, Box<Tree<T>>),
}
impl<T> Foldable for Tree<T> {
    type Item = T;
    fn fold<B>(self, init: B, mut f: impl FnMut(B, T) -> B) -> B {
        fn walk<T, B>(c: Tree<T>, acc: B, f: &mut impl FnMut(B, T) -> B) -> B {
            match c {
                Tree::Leaf => acc,
                Tree::Node(t, v, p) => {
                    let acc = walk(*t, acc, f);
                    let acc = f(acc, v);
                    walk(*p, acc, f)
                }
            }
        }
        walk(self, init, &mut f)
    }
}

pub fn traverse_vec_result<A, B, E>(list: Vec<A>, f: impl FnMut(A) -> Result<B, E>) -> Result<Vec<B>, E> {
    list.into_iter().map(f).collect()
}

pub trait Chain<U>: HKT<U> {
    fn chain<F: FnMut(Self::Current) -> Self::Target>(self, f: F) -> Self::Target;
}
impl<T, U> Chain<U> for Option<T> {
    fn chain<F: FnMut(T) -> Option<U>>(self, f: F) -> Option<U> { self.and_then(f) }
}
pub trait Monad<U>: Chain<U> {}
impl<T, U> Monad<U> for Option<T> {}

#[derive(Debug, Clone, PartialEq)]
pub enum Step<A, B> { Continue(A), Finished(B) }

pub fn chain_rec_option<A, B>(initial: A, mut step: impl FnMut(A) -> Option<Step<A, B>>) -> Option<B> {
    let mut current = initial;
    loop {
        match step(current)? {
            Step::Continue(a) => current = a,
            Step::Finished(b) => return Some(b),
        }
    }
}

fn main() {
    assert_eq!(<Option<i32> as Plus>::zero().alt(Some(42)), Some(42));
    let tree = Tree::Node(
        Box::new(Tree::Node(Box::new(Tree::Leaf), 20i64, Box::new(Tree::Leaf))),
        50,
        Box::new(Tree::Node(Box::new(Tree::Leaf), 70, Box::new(Tree::Leaf))),
    );
    assert_eq!(tree.fold(0, |a, x| a + x), 140);
    assert_eq!(traverse_vec_result(vec!["10", "20"], |s| s.parse::<i32>()), Ok(vec![10, 20]));
    assert!(traverse_vec_result(vec!["10", "bad"], |s| s.parse::<i32>()).is_err());
    assert_eq!(Some(4i32).chain(|x| Some(x * 5)), Some(20));

    let total = chain_rec_option((0u64, 1_000_000u32), |(acc, rem)| {
        Some(if rem == 0 { Step::Finished(acc) } else { Step::Continue((acc + 1, rem - 1)) })
    });
    assert_eq!(total, Some(1_000_000));
    println!("Thí nghiệm 4 OK: Alt, Plus, Alternative, Foldable, Traversable, Chain, ChainRec, Monad");
}
```

### Thí nghiệm 5: Nhánh 3c — Đối ngẫu `Extend`, `Extract` & `Comonad` trên `Window<T>`

Thí nghiệm cuối cùng dựng hoàn chỉnh con trỏ trượt `Window<T>`, tách riêng `Extract` khỏi `Extend<U>` để tránh mơ hồ kiểu đích `U`, tính tổng 3 ô lân cận cho mọi vị trí trong một lệnh `.extend(...)` và kiểm chứng cả hai luật đối ngẫu của Comonad:

```rust
pub trait HKT<U> {
    type Current;
    type Target;
}
pub trait Extend<U>: HKT<U> + Sized {
    fn extend<F: FnMut(&Self) -> U>(self, f: F) -> Self::Target;
}
pub trait Extract {
    type Inner;
    fn extract(&self) -> &Self::Inner;
}
pub trait Comonad<U>: Extend<U> + Extract {}

#[derive(Debug, Clone, PartialEq)]
pub struct Window<T> {
    pub prev: Vec<T>,
    pub focus: T,
    pub next: Vec<T>,
}
impl<T, U> HKT<U> for Window<T> {
    type Current = T;
    type Target = Window<U>;
}
impl<T: Clone, U> Extend<U> for Window<T> {
    fn extend<F: FnMut(&Self) -> U>(self, mut f: F) -> Window<U> {
        let n = self.prev.len();
        let all: Vec<T> = self.prev.iter().cloned()
            .chain(std::iter::once(self.focus.clone()))
            .chain(self.next.iter().cloned())
            .collect();
        let at = |i: usize| Window {
            prev: all[..i].to_vec(),
            focus: all[i].clone(),
            next: all[i + 1..].to_vec(),
        };
        Window {
            prev: (0..n).map(|i| f(&at(i))).collect(),
            focus: f(&at(n)),
            next: ((n + 1)..all.len()).map(|i| f(&at(i))).collect(),
        }
    }
}
impl<T> Extract for Window<T> {
    type Inner = T;
    fn extract(&self) -> &T { &self.focus }
}
impl<T: Clone, U> Comonad<U> for Window<T> {}

fn main() {
    let w = Window { prev: vec![1i64, 2], focus: 3, next: vec![4, 5] };
    assert_eq!(*w.extract(), 3);

    let smoothed = w.clone().extend(|win| {
        win.prev.last().copied().unwrap_or(0) + win.focus + win.next.first().copied().unwrap_or(0)
    });
    assert_eq!(smoothed, Window { prev: vec![3, 6], focus: 9, next: vec![12, 9] });
    // Kiểm chứng hai luật đối ngẫu Comonad:
    let f = |win: &Window<i64>| win.focus * 10;
    assert_eq!(*w.clone().extend(f).extract(), f(&w));
    assert_eq!(w.clone().extend(|win| *win.extract()), w);
    println!("Thí nghiệm 5 OK: Extend & Comonad trên Window<T>");
}
```

> **Crate thực hành đầy đủ (`code/phu_luc_a/src/main.rs`)**: Thuần `std` Rust 2024, không dùng thư viện ngoài, `0` `#[allow(dead_code)]`, gồm **928 dòng** hiện thực hóa trọn vẹn toàn bộ 24 cấu trúc cùng hàm `main()` trình diễn trực quan từng nhánh và **21 unit tests** trong mô-đun `laws` kiểm chứng từng bộ luật đại số. Chạy `cd code && cargo run -p phu_luc_a` và `cd code && cargo test -p phu_luc_a` để thực thi toàn bộ.

### Giải phẫu Kiến trúc Crate `phu_luc_a` & Bản đồ 21 Bài Kiểm chứng Luật

Toàn bộ tệp [code/phu_luc_a/src/main.rs](./code/phu_luc_a/src/main.rs) tổ chức 24 cấu trúc thành ba nhóm lớn kèm chương trình trình diễn và bộ kiểm thử luật tự động:

1. **Nhóm A — Đại số trên một kiểu dữ liệu**: Định nghĩa năm trait công khai `Setoid`, `Ord`, `Semigroup`, `Monoid`, `Group` cùng ba thể hiện đối chiếu: `Sum(i64)` (đạt tới `Group` trên vành $\mathbb{Z}/2^{64}\mathbb{Z}$), `Mod4(u8)` (nhóm hữu hạn 4 phần tử dùng để kiểm chứng vét cạn mọi bộ đôi/bộ ba), và `String` (`Monoid` không có `Group`), kèm hàm gộp tổng quát `combine_all`.
2. **Nhóm B — Đại số trên hàm**: Định nghĩa `Func<A, B>` (cung cấp `new`, `run`, `compose_with` cho **Semigroupoid**, `promap` cho **Profunctor**), hàm `identity` cho **Category**, và `Predicate<A>` (`new`, `check`, `contramap` cho **Contravariant**).
3. **Nhóm C — Đại số trên ngữ cảnh**: Định nghĩa lớp mô phỏng `HKT<U>` cho `Option<T>`, `Vec<T>`, `Result<T, E>`, `Window<T>`, rồi triển khai lần lượt `Functor<U>`, `Filterable<U>`, `Bifunctor<C, D>`, cặp `ap_*`/`of_*` cùng `Validation<T>` + `ap_validation`, bộ ba `Alt`/`Plus`/`Alternative`, `Foldable` (`Tree<T>`), `Traversable` (`traverse_vec_result`, `traverse_vec_option`), `Chain<U>` + `Monad<U>`, `Step<A, B>` + `chain_rec_option`, và bộ ba `Extend<U>` + `Extract` + `Comonad<U>` trên `Window<T>`.
4. **Mô-đun `#[cfg(test)] mod laws` (21 bài kiểm thử bắt buộc)**: Mỗi cấu trúc được đối chiếu bằng đẳng thức đại số thật — từ vét cạn `mod4_samples()` cho `setoid`, `ord`, `semigroup_associative`, `monoid_identity`, `group_inverse`; kiểm tra tính kết hợp và đơn vị cho `semigroupoid_associative`, `category_identity`, `profunctor`, `contravariant`; kiểm chứng `filterable`, `functor`, `bifunctor`, `applicative_identity`, `applicative_accumulates_errors`, `alt_plus`, `foldable`, `traversable`, `chain_associative`, `monad_identity`; cho tới bài kiểm thử `chainrec_does_not_overflow_the_stack` chạy 1.000.000 vòng và `comonad` kiểm chứng cả luật đơn vị trái lẫn luật đơn vị phải trên `Window`.

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Khi tự tay triển khai các cấu trúc đại số từ Fantasy Land sang Rust 2024, bạn sẽ gặp năm mã lỗi biên dịch kinh điển xuất phát trực tiếp từ hệ thống trait, quy tắc mồ côi và quyền sở hữu của `rustc`:

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục nhanh |
|---|---|---|---|
| **E0119** | `conflicting implementations of trait 'Semigroup' for type 'i64'` | Cài đặt cùng một trait hai lần cho cùng một kiểu gốc (ví dụ `i64` vừa cài phép cộng vừa cài phép nhân). | Tách mỗi ngữ nghĩa thành một kiểu bọc `#[repr(transparent)]` riêng như `Sum(i64)` và `Product(i64)`. |
| **E0117** | `only traits defined in the current crate can be implemented for types defined outside of the crate` | Vi phạm **Quy tắc Mồ côi (*Orphan Rule*)**: cố cài trait ngoài (`Display`, `Default`) cho kiểu ngoài (`Vec<i64>`). | Bọc kiểu ngoài bằng một Newtype cục bộ trong crate của bạn, rồi cài đặt trait cho Newtype đó. |
| **E0277** | `the trait bound 'NonEmptyPair: Semigroup' is not satisfied` | Cài đặt trait con (`Monoid`, `Ord`, `Comonad`, `Plus`) mà quên cài siêu trait bắt buộc (`Semigroup`, `Setoid`, `Extend`, `Alt`). | Cài đặt đầy đủ siêu trait nền trước khi cài trait mở rộng, hoặc kiểm tra ràng buộc `T: Clone` trên `Window<T>`. |
| **E0790** | `cannot call associated function on trait without specifying the corresponding 'impl' type` | Gọi hàm liên kết không nhận `self` như `Plus::zero()` hoặc `Monoid::empty()` mà không chỉ rõ kiểu cài đặt cụ thể. | Dùng cú pháp đường dẫn đầy đủ UFCS như `<Option<i32> as Plus>::zero()`, hoặc chú thích rõ kiểu biến nhận. |
| **E0382** | `use of moved value: 'a'` | Gọi `a.compose(b)` tiêu thụ quyền sở hữu `self` và `other` nhưng dòng sau lại dùng lại `a`, `b`, `c` (rất hay gặp khi kiểm thử luật). | Thêm ràng buộc `Clone` trong hàm kiểm chứng luật và gọi `.clone()` ở từng nhánh thử nghiệm. |

### Chẩn đoán Thực tế từ `rustc` (Rust 2024)

Đoạn mã minh họa dưới đây cố ý kích hoạt các lỗi `E0119`, `E0117`, `E0277` và `E0790` (đánh dấu `rust,ignore` để tách khỏi khối biên dịch hợp lệ):

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI E0119, E0117, E0277 VÀ E0790:
pub trait Semigroup { fn compose(self, other: Self) -> Self; }
pub trait Monoid: Semigroup + Sized { fn empty() -> Self; }
pub trait Plus: Sized { fn zero() -> Self; }
impl<T> Plus for Option<T> { fn zero() -> Self { None } }
impl<T> Plus for Vec<T> { fn zero() -> Self { Vec::new() } }

impl Semigroup for i64 {
    fn compose(self, other: Self) -> Self { self.wrapping_add(other) }
}
impl Semigroup for i64 {
    fn compose(self, other: Self) -> Self { self.wrapping_mul(other) }
}

impl std::fmt::Display for Vec<i64> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}", self)
    }
}

struct NonEmptyPair(i64, i64);
impl Monoid for NonEmptyPair {
    fn empty() -> Self { NonEmptyPair(0, 0) }
}

fn broken_plus_zero() {
    let _z = Plus::zero();
}
```

Đầu ra chẩn đoán nguyên văn từ `rustc --edition 2024`:

```text
error[E0119]: conflicting implementations of trait `Semigroup` for type `i64`
  --> src/main.rs:21:1
   |
18 | impl Semigroup for i64 {
   | ---------------------- first implementation here
...
21 | impl Semigroup for i64 {
   | ^^^^^^^^^^^^^^^^^^^^^^ conflicting implementation for `i64`

error[E0117]: only traits defined in the current crate can be implemented for types defined outside of the crate
  --> src/main.rs:26:1
   |
26 | impl std::fmt::Display for Vec<i64> {
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^--------
   |                            |
   |                            `Vec` is not defined in the current crate
   |
   = note: impl doesn't have any local type before any uncovered type parameters
   = note: for more information see https://doc.rust-lang.org/reference/items/implementations.html#orphan-rules
   = note: define and implement a trait or new type instead

error[E0277]: the trait bound `NonEmptyPair: Semigroup` is not satisfied
  --> src/main.rs:34:17
   |
34 | impl Monoid for NonEmptyPair {
   |                 ^^^^^^^^^^^^ unsatisfied trait bound
   |
help: the trait `Semigroup` is not implemented for `NonEmptyPair`
  --> src/main.rs:33:1
   |
33 | struct NonEmptyPair(i64, i64);
   | ^^^^^^^^^^^^^^^^^^^
note: required by a bound in `Monoid`
  --> src/main.rs:4:19
   |
 4 | pub trait Monoid: Semigroup + Sized {
   |                   ^^^^^^^^^ required by this bound in `Monoid`

error[E0790]: cannot call associated function on trait without specifying the corresponding `impl` type
  --> src/main.rs:40:14
   |
 8 |     fn zero() -> Self;
   |     ------------------ `Plus::zero` defined here
...
40 |     let _z = Plus::zero();
   |              ^^^^^^^^^^^^ cannot call associated function of trait
   |
help: use a fully-qualified path to one of the available implementations
   |
40 |     let _z = <Option<T> as Plus>::zero();
   |              +++++++++++++     +
40 |     let _z = <Vec<T> as Plus>::zero();
   |              ++++++++++     +
```

Và khi kiểm chứng luật kết hợp trên `String` mà quên `.clone()`, bộ kiểm tra mượn lập tức phát hiện lỗi `E0382`:

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI E0382 KHI KIỂM CHỨNG LUẬT SEMIGROUP:
fn broken_law_check() {
    let a = String::from("a");
    let b = String::from("b");
    let c = String::from("c");
    let _left = a.compose(b).compose(c);
    let _right = a.compose(b.compose(c));
}
```

```text
error[E0382]: use of moved value: `a`
  --> src/main.rs:15:18
   |
11 |     let a = String::from("a");
   |         - move occurs because `a` has type `String`, which does not implement the `Copy` trait
...
14 |     let _left = a.compose(b).compose(c);
   |                   ---------- `a` moved due to this method call
15 |     let _right = a.compose(b.compose(c));
   |                  ^ value used here after move
   |
note: `Semigroup::compose` takes ownership of the receiver `self`, which moves `a`
  --> src/main.rs:2:16
   |
 2 |     fn compose(self, other: Self) -> Self;
   |                ^^^^
help: you can `clone` the value and consume it, but this might not be your desired behavior
   |
14 |     let _left = a.clone().compose(b).compose(c);
   |                  ++++++++
```

Bản sửa chuẩn mực bằng kiểu bọc `#[repr(transparent)]`, đầy đủ siêu trait, UFCS cho `Plus::zero()` và `.clone()` khi kiểm tra luật:

```rust
pub trait Semigroup {
    fn compose(self, other: Self) -> Self;
}
pub trait Monoid: Semigroup + Sized {
    fn empty() -> Self;
}
pub trait Plus: Sized {
    fn zero() -> Self;
}
impl<T> Plus for Option<T> {
    fn zero() -> Self { None }
}

#[repr(transparent)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Product(i64);

impl Semigroup for Product {
    fn compose(self, other: Self) -> Self { Product(self.0.wrapping_mul(other.0)) }
}
impl Monoid for Product {
    fn empty() -> Self { Product(1) }
}

impl Semigroup for String {
    fn compose(mut self, other: Self) -> Self {
        self.push_str(&other);
        self
    }
}

fn main() {
    let p = Product(3).compose(Product(4)).compose(Product::empty());
    assert_eq!(p, Product(12));

    let z = <Option<i32> as Plus>::zero();
    assert_eq!(z, None);

    let (a, b, c) = ("a".to_string(), "b".to_string(), "c".to_string());
    let left = a.clone().compose(b.clone()).compose(c.clone());
    let right = a.compose(b.compose(c));
    assert_eq!(left, right);
}
```

---

## Tóm tắt phụ lục & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ
1. **Ba nhánh quy tụ toàn bộ 24 cấu trúc**: Nhánh 1 quản lý đẳng thức, thứ tự và phép gộp trên giá trị (`Setoid`, `Ord`, `Semigroup`, `Monoid`, `Group`); Nhánh 2 quản lý ghép mũi tên và biến đổi hai đầu trên hàm (`Semigroupoid`, `Category`, `Contravariant`, `Profunctor`); Nhánh 3 quản lý ngữ cảnh hộp (`Functor`, `Filterable`, `Bifunctor`, `Apply`, `Applicative`, `Alt`, `Plus`, `Alternative`, `Foldable`, `Traversable`, `Chain`, `ChainRec`, `Monad`, `Extend`, `Comonad`).
2. **18 cấu trúc có sẵn trong `std`, 6 cấu trúc tự đóng gói**: Phần lớn đại số đã nằm ngay trong `PartialEq`/`Eq`, `PartialOrd`/`Ord`, `Option`, `Result`, `Iterator` và `Vec`; sáu cấu trúc còn lại (`Semigroupoid`, `Category`, `Contravariant`, `Extend`, `Comonad`, `Profunctor`) được hiện thực hóa gọn gàng bằng kiểu bọc và mô phỏng `HKT<U>`.
3. **`Contravariant` và `Profunctor` giải quyết chiều ngược và ranh giới hệ thống**: `Predicate::contramap` thích nghi đầu vào cho bộ kiểm tra, còn `Func::promap` bọc bộ chuyển đổi ở cả đầu vào nghịch biến lẫn đầu ra hiệp biến quanh một hàm nghiệp vụ lõi.
4. **`ChainRec` là câu trả lời tất định cho việc thiếu TCO trong Rust**: Dùng `loop` kết hợp `Step<A, B>` (hoặc `std::ops::ControlFlow`) giữ độ sâu ngăn xếp ở mức $O(1)$, chạy hàng triệu vòng lặp đơn nguyên ngay ở bản biên dịch gỡ lỗi mà không tràn ngăn xếp.
5. **`Comonad` đối xứng gương với `Monad` và tách riêng `Extract`**: Một hộp `Comonad` (như `Window<T>`) luôn có tâm điểm để rút ra bằng `extract(&self) -> &Self::Inner`, còn `extend` tính giá trị mới cho mọi vị trí dựa trên toàn bộ ngữ cảnh lân cận xung quanh nó.

### Bài tập rèn luyện tự giải

Các bài tập dưới đây biên dịch và chạy trực tiếp trên API công khai của `code/phu_luc_a/src/main.rs`:

1. **Bài tập 1 (Cơ bản — Kiểu bọc `Product` & `Dual<T>` tuân luật `Setoid`, `Semigroup`, `Monoid`)**:
   Định nghĩa hai kiểu bọc `#[repr(transparent)]` cục bộ là `Product(pub i64)` (cài `Setoid`, `Semigroup` với `wrapping_mul`, `Monoid` với `Product(1)`) và `Dual<T>(pub T)` (cài `Semigroup` đảo thứ tự gộp `other.0.compose(self.0)` và `Monoid`). Kiểm chứng bằng `combine_all` của `phu_luc_a` trên cả mảng rỗng lẫn danh sách `String` đảo ngược.
2. **Bài tập 2 (Trung bình — Thuật toán Euclid bằng `ChainRec` & đường ống `Filterable` + `Traversable`)**:
   - Dùng `chain_rec_option` và `Step` của `phu_luc_a` viết hàm `gcd_chain_rec(a: u64, b: u64) -> Option<u64>` tìm ước chung lớn nhất theo thuật toán Euclid không dùng đệ quy (trả `None` khi cả `a == 0 && b == 0`).
   - Dùng `Filterable::filter_map` để loại bỏ các chuỗi rỗng sau `.trim()` rồi đẩy qua `traverse_vec_result` để phân tích thành `Result<Vec<i32>, std::num::ParseIntError>`.
3. **Bài tập 3 (Nâng cao — Tích hợp `Validation`, `Window<T>` `Comonad::extend`, `Func::promap` & `Predicate::contramap`)**:
   Xây dựng mô-đun `mod signal_pipeline` sử dụng trực tiếp các thành phần của `phu_luc_a`:
   - `parse_sensor_samples(raw: &[&str]) -> Validation<Vec<i64>>` dùng `ap_validation` theo thứ tự trái sang phải để gom **đủ tất cả các mẫu lỗi** trong một lần chạy.
   - `smooth_3_tap(w: Window<i64>) -> Window<i64>` dùng `Extend::extend` tính trung bình làm mịn 3 điểm (giữ biên bằng giá trị tâm điểm khi thiếu lân cận).
   - `calibrate_and_flag` kết hợp `Func::promap` (chuẩn hóa đầu vào chuỗi và kẹp kết quả tối thiểu bằng `0`) với `Predicate::contramap` (kiểm tra trực tiếp tiêu điểm `*w.extract()` trên `Window<i64>`).

---

### Gợi ý & Lời giải

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Nhớ cài `Semigroup` trước khi cài `Monoid` để tránh lỗi `E0277`. Với `Dual<T>`, `Dual(a).compose(Dual(b))` trả về `Dual(b.0.compose(a.0))`, và `Dual::empty()` gọi `Dual(T::empty())`.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
#[repr(transparent)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Product(pub i64);

impl Setoid for Product {
    fn equals(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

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

#[repr(transparent)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dual<T>(pub T);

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
    let nums = [Product(2), Product(3), Product(4)];
    assert!(combine_all(nums).equals(&Product(24)));
    assert!(combine_all(Vec::<Product>::new()).equals(&Product(1)));

    let words = ["một", "hai", "ba"].map(|s| Dual(s.to_string()));
    assert_eq!(combine_all(words).0, "bahaimột");
    assert_eq!(combine_all(Vec::<Dual<String>>::new()), Dual(String::new()));
}
```
</details>

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Trong `gcd_chain_rec(a, b)`, trạng thái lặp là `(x, y)`: nếu `y == 0` trả về `Some(Step::Finished(x))`, ngược lại trả về `Some(Step::Continue((y, x % y)))`. Với `parse_positive_batch`, gọi `raw.filter_map(...)` từ trait `Filterable` rồi truyền kết quả vào `traverse_vec_result`.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
pub fn gcd_chain_rec(a: u64, b: u64) -> Option<u64> {
    if a == 0 && b == 0 {
        return None;
    }
    chain_rec_option((a, b), |(x, y)| {
        Some(if y == 0 {
            Step::Finished(x)
        } else {
            Step::Continue((y, x % y))
        })
    })
}

pub fn parse_positive_batch(raw: Vec<&str>) -> Result<Vec<i32>, std::num::ParseIntError> {
    let non_empty: Vec<&str> = raw.filter_map(|s| {
        let t = s.trim();
        if t.is_empty() { None } else { Some(t) }
    });
    traverse_vec_result(non_empty, |s| s.parse::<i32>())
}

fn main() {
    assert_eq!(gcd_chain_rec(0, 0), None);
    assert_eq!(gcd_chain_rec(48, 18), Some(6));
    assert_eq!(gcd_chain_rec(1071, 462), Some(21));

    let steps_1m = chain_rec_option((0u64, 1_000_000u32), |(acc, n)| {
        Some(if n == 0 {
            Step::Finished(acc)
        } else {
            Step::Continue((acc + 1, n - 1))
        })
    });
    assert_eq!(steps_1m, Some(1_000_000));

    assert_eq!(
        parse_positive_batch(vec![" 10 ", "", "  ", "25"]),
        Ok(vec![10, 25])
    );
    assert!(parse_positive_batch(vec!["10", "abc", "25"]).is_err());
}
```
</details>

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Để `ap_validation` giữ đúng thứ tự lỗi từ trái sang phải khi duyệt vòng `for`, hãy đặt bộ tích lũy `acc` làm đối số thứ nhất (`func` chứa closure nhận `i64` mới và trả `Vec<i64>`) và mẫu mới `parsed` làm đối số thứ hai của `ap_validation(acc_fn, parsed)`.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
mod signal_pipeline {
    use super::{
        Extend, Extract, Func, Predicate, Validation, Window, ap_validation,
    };

    pub fn parse_sensor_samples(raw: &[&str]) -> Validation<Vec<i64>> {
        let mut acc: Validation<Vec<i64>> = Validation::Valid(Vec::new());
        for (idx, &token) in raw.iter().enumerate() {
            let parsed: Validation<i64> = match token.trim().parse::<i64>() {
                Ok(v) => Validation::Valid(v),
                Err(_) => Validation::Invalid(vec![format!("mẫu #{idx}: '{token}' không hợp lệ")]),
            };
            let acc_fn: Validation<Box<dyn Fn(i64) -> Vec<i64>>> = match acc {
                Validation::Valid(vec) => Validation::Valid(Box::new(move |v: i64| {
                    let mut next = vec.clone();
                    next.push(v);
                    next
                })),
                Validation::Invalid(errs) => Validation::Invalid(errs),
            };
            acc = ap_validation(acc_fn, parsed);
        }
        acc
    }

    pub fn smooth_3_tap(w: Window<i64>) -> Window<i64> {
        w.extend(|win| {
            let left = win.prev.last().copied().unwrap_or(win.focus);
            let right = win.next.first().copied().unwrap_or(win.focus);
            (left + win.focus + right) / 3
        })
    }

    pub fn calibrate_and_flag(
        scale: i64,
        offset: i64,
        peak_limit: i64,
    ) -> (Func<String, i64>, Predicate<Window<i64>>) {
        let core = Func::new(move |x: i64| x * scale + offset);
        let adapted = core.promap(
            |s: String| s.trim().parse::<i64>().unwrap_or(0),
            |v: i64| v.max(0),
        );
        let is_high = Predicate::new(move |v: &i64| *v >= peak_limit);
        let window_is_high = is_high.contramap(|w: &Window<i64>| *w.extract());
        (adapted, window_is_high)
    }
}

fn main() {
    let bad = signal_pipeline::parse_sensor_samples(&["10", "err_a", "30", "err_b"]);
    assert_eq!(
        bad,
        Validation::Invalid(vec![
            "mẫu #1: 'err_a' không hợp lệ".into(),
            "mẫu #3: 'err_b' không hợp lệ".into(),
        ])
    );

    let ok = signal_pipeline::parse_sensor_samples(&["10", "20", "40", "20"]);
    let samples = match ok {
        Validation::Valid(v) => v,
        Validation::Invalid(e) => panic!("{e:?}"),
    };
    let win = Window {
        prev: vec![samples[0]],
        focus: samples[1],
        next: samples[2..].to_vec(),
    };
    let smoothed = signal_pipeline::smooth_3_tap(win);
    assert_eq!(*smoothed.extract(), (10 + 20 + 40) / 3);

    let (scaler, peak_pred) = signal_pipeline::calibrate_and_flag(2, -5, 40);
    assert_eq!(scaler.run(" 10 ".into()), 15);
    assert_eq!(scaler.run(" 1 ".into()), 0);
    assert!(!peak_pred.check(&smoothed));
    let high_win = Window {
        prev: vec![],
        focus: 50i64,
        next: vec![],
    };
    assert!(peak_pred.check(&high_win));
}
```
</details>

---

## Đọc tiếp

- [fantasyland/fantasy-land](https://github.com/fantasyland/fantasy-land) — bản đặc tả gốc, có đầy đủ luật dạng hình thức và phần *Derivations* (cách suy ra phép này từ phép kia).
- [JasonShin/fp-core.rs](https://github.com/JasonShin/fp-core.rs) — thư viện Rust cài đặt các trait mô phỏng HKT, đáng đọc phần `src/hkt.rs`.
- [enricopolanski/functional-programming](https://github.com/enricopolanski/functional-programming) — giáo trình dẫn dắt từ Magma tới Monad bằng TypeScript, rất gần với cách trình bày của Chương 18–19.
- *Functional Programming Made Easier* (Charles Scalfani) — nguồn của lộ trình Typeclass, Đại số, Fold, Functor, Applicative và Monad.

---

*Quay lại [Mục lục](./SUMMARY.md) · Xem [Bảng thuật ngữ](./GLOSSARY.md) · Ôn lại [Chương 18](./chuong_18.md), [Chương 19](./chuong_19.md), [Chương 20](./chuong_20.md)*
