# Chương 19: Hàm tử, Hàm tử áp dụng và Đơn nguyên — bản đồ sang thư viện chuẩn Rust (Functor, Applicative & Monad)

## Giới thiệu & Mục tiêu học tập

Trong kỹ nghệ phần mềm sản xuất, hai dạng sự cố dai dẳng bậc nhất lại bắt nguồn từ chính cách lập trình viên lắp ghép các bước xử lý dữ liệu có thể vắng mặt hoặc thất bại. Ở thái cực thứ nhất — phổ biến trên các cổng tiếp nhận biểu mẫu web, bộ phân tích cấu hình cụm máy chủ hay hệ thống nhập dữ liệu hàng loạt — việc lạm dụng cơ chế thoát sớm (*fail-fast* như câu lệnh `if err != nil { return err }` trong Go, ngoại lệ trong Python hay thậm chí toán tử `?` đặt nhầm chỗ trong Rust) biến trải nghiệm vận hành thành chuỗi thử-và-sai kéo dài bất tận. Một biểu mẫu đăng ký có tám trường độc lập hay một tệp cấu hình triển khai có năm khối bị sai cú pháp chỉ trả về duy nhất lỗi đầu tiên; kỹ sư vận hành phải sửa lỗi thứ nhất, khởi động lại dịch vụ, rồi mới phát hiện lỗi thứ hai ở trường kế tiếp, lặp lại qua nhiều vòng lãng phí thời gian và chi phí hạ tầng. Nguyên nhân gốc rễ không nằm ở việc thiếu kiểm tra dữ liệu, mà ở việc chọn sai mô hình đại số: dùng cấu trúc xử lý **tuần tự phụ thuộc** (*Monad*) cho một bài toán có các nhánh kiểm tra **độc lập nhau** (*Applicative*).

Ở thái cực đối diện trong các hệ thống viết bằng C/C++, Java hoặc JavaScript, việc ghép nối các giá trị có thể rỗng hoặc có thể lỗi thường trượt sang hai cái giá đắt đỏ khác nhau: hoặc là "kim tự tháp kiểm tra điều kiện" lồng năm sáu tầng `if (ptr != nullptr)` / `try { ... } catch (...)` dễ bỏ sót nhánh biên dẫn tới `NullPointerException` và `SIGSEGV`, hoặc là tạo hàng loạt mảng trung gian trên Heap qua các chuỗi `.map().map().filter()` háo hức (*eager*) kèm theo chi phí giải phóng ngoại lệ nặng nề từ bảng *DWARF unwinding*. Điều thú vị là ngay từ [Chương 10](./chuong_10.md) và [Chương 11](./chuong_11.md), bạn đã sử dụng các công cụ giải quyết cả hai thái cực đó trong Rust: mỗi lần gọi `.map()` bạn đang dùng **Hàm tử (*Functor*)**, mỗi lần gọi `.map_err()` bạn đang dùng **Hàm tử hai ngôi (*Bifunctor*)**, mỗi lần viết `.and_then()` bạn đang gọi phép **buộc (*bind*)** của **Đơn nguyên (*Monad*)**, và mỗi lần gõ toán tử `?` bạn đang viết dạng **do-notation** biên dịch thẳng về nhánh nhảy trên Ngăn xếp. Kế thừa nền tảng bố cục bộ nhớ Ngăn xếp và Heap ở [Chương 05](./chuong_05.md), quyền sở hữu và vay mượn ở [Chương 06](./chuong_06.md) và [Chương 07](./chuong_07.md), hệ thống `Trait` và `GAT` ở [Chương 12](./chuong_12.md), phép ghép hàm và mũi tên Kleisli ở [Chương 14](./chuong_14.md), đường ống `Iterator` cùng tối ưu gộp vòng lặp ở [Chương 16](./chuong_16.md), hàm bậc cao ở [Chương 17](./chuong_17.md), và khái niệm luật đại số từ [Chương 18](./chuong_18.md), chương này dựng lên **bản đồ ánh xạ trọn vẹn giữa lý thuyết phạm trù và thư viện chuẩn Rust 2024** — mở đường trực tiếp cho kiến trúc mô hình hóa miền ở [Chương 20](./chuong_20.md), lập trình bất đồng bộ `Future` ở [Chương 49](./chuong_49.md) và bức tranh tổng thể 24 cấu trúc tại [Phụ lục A](./PHU_LUC_A_FANTASY_LAND.md). Tra cứu thuật ngữ chuẩn hóa Việt–Anh tại [GLOSSARY.md](./GLOSSARY.md).

Mục tiêu học tập của chương này:
- Hiểu bản chất Hàm tử, kiểm chứng hai luật và giải thích cơ chế gộp vòng lặp.
- Giữ quyền sở hữu khi ánh xạ qua tham chiếu bằng `as_ref` và `as_deref`.
- Tách tầng lỗi bằng Hàm tử hai ngôi `map_err` và tránh cấp phát sớm với `ok_or_else`.
- Thiết kế Hàm tử áp dụng `Validation` để gom trọn lỗi cho các trường độc lập.
- Đảo ngữ cảnh bằng `collect`, `transpose` và xây chuỗi dự phòng với `or_else`.
- Nắm ba luật Đơn nguyên, phép ghép Kleisli, hạ tầng toán tử hỏi và `GAT`.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Hãy hình dung một **trung tâm xử lý bưu kiện tự động** với những chiếc hộp niêm phong đại diện cho **ngữ cảnh (*context*)**: `Option<T>` là chiếc hộp có thể rỗng, `Result<T, E>` là chiếc hộp có thể chứa phiếu báo sự cố thay vì hàng, `Vec<T>` là kiện chứa nhiều món hàng cùng lúc. Sự khác biệt giữa ba tầng trừu tượng lớn nhất của lập trình hàm nằm hoàn toàn ở câu hỏi: **"Bạn có cần mở hộp ra trước khi quyết định bước tiếp theo không?"**

```text
┌───────────────────────────────────────────────────────────────────────────────────────┐
│        HÌNH TƯỢNG ĐỜI SỐNG: TRUNG TÂM BƯU KIỆN NIÊM PHONG & NĂM PHÉP BIẾN ĐỔI         │
├───────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                       │
│  [1] FUNCTOR (`.map`) — "SƠN MÓN HÀNG QUA CỬA KÍNH MÀ KHÔNG PHÁ NIÊM PHONG"           │
│      Hộp kín chứa quà ──► đưa cây cọ `A -> B` ──► hộp vẫn nguyên hình dạng, quà đổi!  │
│      • `[Quà: 5]`  --map(x*2)--> `[Quà: 10]`     |  `[Rỗng]` --map(x*2)--> `[Rỗng]`   │
│      • BIFUNCTOR (`map_err`): đổi nhãn PHIẾU LỖI ở mặt ngoài mà giữ nguyên hàng thật  │
│                                                                                       │
│  [2] APPLICATIVE (`zip` / `ap` / `Validation`) — "GOM CÁC KIỆN GỬI SONG SONG ĐỘC LẬP" │
│      Đặt 3 kiện từ 3 kho riêng biệt, KHÔNG kho nào cần đợi mã của kho kia:            │
│      • `[Tên: ✗]`, `[Email: ✗]`, `[Tuổi: ✗]` ──► GỘP 1 LẦN ──► Báo ĐỦ CẢ 3 LỖI!       │
│      • Khác biệt cốt lõi: các nhánh KHÔNG phụ thuộc nhau nên không cần ngắn mạch!     │
│                                                                                       │
│  [3] MONAD (`.and_then` / `?`) — "MỞ HỘP LẤY MÃ RỒI MỚI ĐẶT TIẾP BƯỚC SAU"            │
│      Bước 2 PHỤ THUỘC dữ liệu bên trong hộp 1:                                        │
│      • Mở hộp 1 thấy `"ORD-8891"` ──► mới tra giá được hộp 2 ──► mới tính thuế hộp 3  │
│      • Hộp 1 rỗng hoặc sai mã ──► KHÔNG THỂ biết gì để chạy bước 2 (buộc dừng sớm!).  │
│                                                                                       │
│  [4] TRAVERSABLE (`.collect()` / `.transpose()`) — "ĐỔI VỎ THÙNG CHỨA"                │
│      10 gói kiểm định lẻ `Vec<Result<T, E>>` ──► đóng lại thành 1 lô `Result<Vec<T>>` │
│                                                                                       │
│  [5] ALTERNATIVE (`.or_else()`) — "TUYẾN DỰ PHÒNG KHI KHO CHÍNH TRỐNG"                │
│      Kho A (biến môi trường) trống ──► thử Kho B (tệp cấu hình) ──► dùng mặc định!    │
└───────────────────────────────────────────────────────────────────────────────────────┘
```

1. **Hàm tử (`Functor` — cây cọ luồn qua ô kính)**: Bạn nhận một chiếc hộp niêm phong không được phép mở khóa cấu trúc. Nếu bên trong có món hàng, nhân viên dùng chiếc cọ bạn đưa (`A -> B`) biến đổi món hàng thành dạng mới rồi đóng lại đúng kiểu hộp ban đầu. Nếu hộp rỗng (`None`) hay chứa biên bản hỏng (`Err`), cây cọ không hề chạm vào nó; hình dạng bên ngoài của hộp được bảo toàn tuyệt đối.
2. **Hàm tử hai ngôi (`Bifunctor` — mặt hàng và mặt nhãn sự cố)**: Một kiện hàng `Result<T, E>` luôn có hai ngăn riêng biệt: ngăn hàng thành công `T` và ngăn biên bản sự cố `E`. Phương thức `.map()` xử lý ngăn hàng thành công, còn `.map_err()` xử lý ngăn sự cố. Khi kiện hàng đi từ kho vận chuyển (tầng hạ tầng) lên phòng dịch vụ khách hàng (tầng miền nghiệp vụ), bạn dùng `.map_err()` để đổi mã lỗi kỹ thuật thô như `"kết nối TCP bị đặt lại"` thành thông điệp nghiệp vụ có nghĩa mà không hề làm thay đổi món hàng nếu giao dịch thành công.
3. **Hàm tử áp dụng (`Applicative` — ba kiện hàng gửi độc lập)**: Bạn đặt đồng thời ba món đồ từ ba nhà cung cấp khác nhau để ghép thành một bộ máy tính: vỏ máy, nguồn điện và bộ nhớ. Vì cả ba đơn hàng không phụ thuộc dữ liệu của nhau, chúng được gửi đi song song. Khi kiểm tra hàng tại cổng nhận, nếu thiếu cả nguồn điện lẫn bộ nhớ, bạn biết **cả hai** thiếu sót ngay trong một biên bản duy nhất thay vì sửa xong đơn nguồn rồi mới phát hiện thiếu bộ nhớ.
4. **Đơn nguyên (`Monad` — dây chuyền phụ thuộc nhân quả)**: Lần này bạn không đặt hàng độc lập mà mở chiếc phong bì đầu tiên để đọc mã vận đơn `"ORD-8891"`, cầm mã đó hỏi kho lấy bảng giá, rồi cầm bảng giá tính thuế VAT. Bước sau chỉ có thể hình thành **sau khi bóc mở kết quả của bước trước**. Nếu bước đầu rỗng hoặc hỏng, bước sau không có nguyên liệu đầu vào nên toàn bộ dây chuyền buộc phải ngắn mạch ngay lập tức.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Hàm tử (`Functor`), Hai Luật Đại số & Cơ chế Hợp nhất Vòng lặp (*Loop Fusion*)

Về mặt hình thức trong lý thuyết phạm trù, một bộ tạo kiểu `F<_>` (một cấu trúc ngữ cảnh nhận một tham số kiểu `T`) là một **Hàm tử (*Functor*)** khi nó cung cấp phép ánh xạ `map` có chữ ký khái niệm `map: F<A> -> (A -> B) -> F<B>` và đồng thời thỏa mãn trọn vẹn **hai luật bất biến**:

```text
(F1) Luật Đơn vị (Identity Law)   :  x.map(|a| a)      ==  x
(F2) Luật Ghép   (Composition Law):  x.map(f).map(g)   ==  x.map(|a| g(f(a)))
```

Đừng nhầm tưởng hai dòng đẳng thức này chỉ là bài tập đại số trừu tượng. Luật `(F1)` khẳng định rằng phép `map` **chỉ được phép biến đổi giá trị ruột `A -> B`, tuyệt đối không được lén lút thay đổi cấu trúc vỏ hộp**: với `Option`, `Some` phải ra `Some` và `None` phải ra `None`; với `Vec`, mảng có 3 phần tử qua `map` phải trả về mảng có đúng 3 phần tử giữ nguyên thứ tự; với `Result`, `Ok` phải giữ nguyên trạng thái `Ok` còn `Err` phải giữ nguyên trạng thái `Err`. Nếu một cấu trúc tự xưng là `Functor` nhưng `map` lại âm thầm lọc bỏ phần tử hoặc đảo ngược danh sách, nó đã vi phạm luật `(F1)` và không còn là hàm tử nữa.

Luật `(F2)` lại là **giấy phép toán học trực tiếp cho bộ tối ưu hóa trình biên dịch**. Khi bạn viết hai bước biến đổi liên tiếp trên một bộ lặp như `items.iter().map(f).map(g).collect::<Vec<_>>()`, ở tầng mã nguồn có vẻ như dữ liệu phải đi qua hai trạm riêng biệt. Tuy nhiên, như chúng ta đã phân tích về [phép ghép hàm ở Chương 14](./chuong_14.md) và [máy trạng thái Iterator ở Chương 16](./chuong_16.md), mỗi lời gọi `Iterator::map` trả về một cấu trúc lười biếng `Map<I, F>` trên Ngăn xếp mang theo kiểu closure cụ thể. Nhờ đơn hình hóa (*monomorphization*), bộ tối ưu hóa *LLVM* hợp nhất cả `f` và `g` ngay trong cùng một vòng lặp phẳng trên thanh ghi CPU (*loop fusion*): đọc mỗi phần tử từ RAM đúng một lần, thực hiện `g(f(a))` ngay trong thanh ghi, rồi ghi kết quả ra đích — triệt tiêu hoàn toàn mảng tạm trên Heap mà lập trình viên JavaScript hay Python thường vô tình tạo ra khi xâu chuỗi `arr.map(f).map(g)`.

Bảng dưới đây đối chiếu toàn bộ các Hàm tử phổ biến nhất trong thư viện chuẩn Rust 2024:

| Kiểu ngữ cảnh trong Rust | Phép `map` tương ứng | Ý nghĩa ngữ cảnh | Bảo toàn hình dạng khi `map` |
|---|---|---|---|
| `Option<T>` | `Option::map` | Giá trị có thể vắng mặt (`Some` / `None`) | `None` luôn giữ nguyên `None`; `Some(a)` thành `Some(f(a))` |
| `Result<T, E>` | `Result::map` | Phép tính có thể thất bại (`Ok` / `Err`) | `Err(e)` giữ nguyên lỗi `e`; `Ok(a)` thành `Ok(f(a))` |
| `Iterator<Item = A>` | `Iterator::map` | Luồng giá trị lười biếng theo cơ chế kéo | Số lượng và thứ tự phần tử kéo ra không đổi |
| `Vec<T>` | `.into_iter().map(...).collect()` | Tập hợp nhiều phần tử trên Heap | Độ dài và thứ tự chỉ số giữ nguyên tuyệt đối |
| `Future<Output = T>` | `.await` hoặc `FutureExt::map` (`futures`) | Giá trị bất đồng bộ sẽ hoàn tất trong tương lai ([Chương 49](./chuong_49.md)) | Trạng thái `Pending` / `Ready` không đổi khi ánh xạ đầu ra |

Một chi tiết thiết kế tinh tế trong thư viện chuẩn Rust: tại sao `Vec<T>` không có phương thức `vec.map(...)` trực tiếp như trong JavaScript hay Haskell? Lý do nằm ở triết lý không che giấu chi phí cấp phát bộ nhớ: gọi `.map()` thẳng trên `Vec` sẽ ngầm tạo một `Vec` mới trên Heap ở mỗi bước. Thay vào đó, Rust ép bạn đi qua `.iter()` hoặc `.into_iter()` để tạo ra một `Iterator` lười biếng trên Ngăn xếp trước, xâu chuỗi mọi phép `map` không chi phí qua luật `(F2)`, và chỉ cấp phát bộ nhớ đích đúng một lần duy nhất tại consumer `.collect()` ở cuối đường ống.

---

### 2. Quyền Sở hữu trong Hàm tử & Bố cục Bộ nhớ Kiểu *Aquascope / Brown*

Trong Haskell, Python hay JavaScript, mọi giá trị bên trong ngữ cảnh đều nằm dưới sự quản lý của bộ thu gom rác (*Garbage Collector*), nên phép `map` đọc dữ liệu mà không làm biến mất biến gốc. Trong Rust 2024, chữ ký thực sự của `Option::map` và `Result::map` trên thư viện chuẩn lại khác hẳn:

```rust,ignore
pub const fn map<U, F>(self, f: F) -> Option<U>
where
    F: FnOnce(T) -> U,
```

Hãy chú ý vào hai chi tiết mang dấu ấn riêng của Rust: tham số nhận **`self` theo giá trị (tiêu thụ quyền sở hữu)** và closure chỉ đòi hỏi **`FnOnce(T) -> U`** (mức ràng buộc nhẹ nhất trong bộ ba trait ở [Chương 15](./chuong_15.md)). Vì `map` nhận `self`, nếu biến gốc có kiểu `Option<String>` (không cài đặt trait `Copy`), lời gọi `label.map(|s| s.len())` lập tức **di chuyển (*move*) toàn bộ `label` và giải phóng `String` bên trong** ngay sau khi closure chạy xong. Nếu ngay dòng sau bạn lại cố dùng `label` (chẳng hạn in nhật ký hoặc đọc lại tên nhãn), trình kiểm tra mượn (*borrow checker*) sẽ chặn đứng chương trình với lỗi **`E0382: use of moved value`**.

Giải pháp chuẩn mực của thư viện chuẩn Rust là cặp phương thức chuyển đổi mượn tự nhiên (*natural transformation* từ `&F<T>` sang `F<&T>`):
- **`.as_ref()`**: biến `&Option<T>` thành `Option<&T>` (và `&Result<T, E>` thành `Result<&T, &E>`), chỉ mượn tham chiếu bất biến vào giá trị nằm trong hộp mà **không làm mất quyền sở hữu** của biến gốc.
- **`.as_deref()`**: đi thêm một bước tận dụng `Deref`, biến `&Option<String>` thành `Option<&str>` (hoặc `&Option<Vec<T>>` thành `Option<&[T]>`), cho phép truyền thẳng hàm thư viện chuẩn như `str::len` hay `str::trim` với lối viết *point-free* cực kỳ gọn gàng.
- **`.as_mut()`** và **`.take()`**: tương ứng cho quyền mượn sửa đổi tại chỗ `Option<&mut T>` hoặc rút hẳn giá trị ra khỏi một trường `&mut Option<T>` để lại `None` ở chỗ cũ (đặc biệt hữu ích khi rút tài nguyên ra khỏi cấu trúc có cài đặt `Drop`).

Quan sát sơ đồ bố cục bộ nhớ Ngăn xếp, Vùng nhớ tự do và Tối ưu hóa Con trỏ Rỗng (*Null Pointer Optimization — NPO*) dưới đây trên kiến trúc `64-bit` để thấy cái giá phần cứng thực sự của các hộp ngữ cảnh trong Rust:

```text
BỐ CỤC BỘ NHỚ STACK / HEAP & QUYỀN SỞ HỮU (AQUASCOPE / BROWN MODEL — 64-BIT)

[1] CHI PHÍ THẺ PHÂN BIỆT (DISCRIMINANT) & TỐI ƯU HÓA CON TRỎ RỖNG (NPO):
    Option<i32>       (8 bytes): [tag: 4B | pad? | payload: 4B i32] -> không có bit cấm nên cần tag!
    Option<NonZeroU32>(4 bytes): [val: 4B (0x0000_0000 = None)]     -> NPO: 0 byte chi phí thẻ!
    Option<&User>     (8 bytes): [ptr: 8B (0x0000_0000_0000_0000 = None)] -> NPO: 0 byte tag!

[2] `let label: Option<String> = Some("Kho-HCM-01".into());`
    Stack của `label` (24 bytes — NPO gập tag `None` vào `ptr == 0`!):
    ┌───────────────────────────────────────────────────────────┐
    │ ptr: NonNull<u8> (0x6000_0100) ───────────────────────────┼──► Heap: "Kho-HCM-01" (10B)
    │ len: 10  |  cap: 10                                       │
    └───────────────────────────────────────────────────────────┘

    (A) Gọi `label.map(|s| s.len())` (SAI NẾU CÒN DÙNG `label` SAU ĐÓ):
        • `label` mất toàn bộ quyền R/W/O! `s` (chính là `String`) bị MOVE vào closure.
        • Kết thúc closure -> `s` bị `drop()`, Heap `0x6000_0100` bị GIẢI PHÓNG!
        • Dùng lại `label` -> `error[E0382]`: use of moved value `label`.

    (B) Gọi `label.as_deref().map(str::len)` (CHUẨN MỰC RUST 2024):
        • `as_deref()` tạo ra `Option<&str>` tạm trên Stack (16 bytes: fat pointer ptr + len).
        • `label` chỉ đóng băng quyền W/O tạm thời (R vẫn mở!), Heap `0x6000_0100` NGUYÊN VẸN!
        • Kết thúc biểu thức -> `label` lấy lại đầy đủ quyền R/W/O mà 0 byte cấp phát Heap!
```

Sơ đồ trên phơi bày hai chân lý phần cứng quan trọng. Thứ nhất, nhờ cơ chế **NPO** từ [Chương 10](./chuong_10.md), việc bọc một tham chiếu `&User`, con trỏ hộp `Box<T>`, số khác không `NonZeroU32` hay thậm chí chính `String` (vì trường con trỏ bên trong `Vec`/`String` dùng `NonNull<u8>`, luôn khác `0`) vào trong `Option` **không tốn thêm một byte thẻ phân biệt nào trên Ngăn xếp**: `size_of::<Option<String>>() == size_of::<String>() == 24` byte, và `size_of::<Option<&User>>() == 8` byte! Thứ hai, việc gọi `.as_ref().map(...)` hay `.as_deref().map(...)` chỉ dựng một bản sao mượn nhỏ gọn trên thanh ghi hoặc Ngăn xếp, tuyệt đối không nhân bản dữ liệu trên Heap.

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Quan sát đoạn mã sau trên hệ thống `64-bit` và xác định trạng thái biên dịch tại các dòng `(1)`, `(2)` và giá trị kích thước tại `(3)`:

```rust,ignore
use std::mem::size_of;
use std::num::NonZeroU64;

fn probe_ownership_and_layout() {
    let device_id: Option<String> = Some("NODE-09".to_string());
    let len_a = device_id.as_deref().map(str::len); // (1)
    let len_b = device_id.map(|s| s.len());           // (2)
    let size_pair = (size_of::<Option<NonZeroU64>>(), size_of::<Option<u64>>()); // (3)
    println!("{len_a:?} {len_b:?} {size_pair:?} {device_id:?}"); // (4)
}
```

- **Phân tích**:
  - **Dòng `(1)` HỢP LỆ và giữ nguyên `device_id`**: Phương thức `.as_deref()` mượn `&device_id` để tạo ra `Option<&str>`. Phép `.map(str::len)` tiêu thụ `Option<&str>` tạm thời đó và trả về `Some(7)`, sau đó quyền mượn kết thúc ngay tại dấu `;` nên `device_id` vẫn còn nguyên quyền sở hữu.
  - **Dòng `(2)` HỢP LỆ TẠI CHỖ NHƯNG TIÊU THỤ `device_id`**: `Option::map` nhận `self` theo giá trị nên di chuyển `device_id` vào thân closure. Biến `s` bị `drop()` ngay khi closure trả về `usize`.
  - **Giá trị tại `(3)` là `(8, 16)`**: `NonZeroU64` không bao giờ mang giá trị bit `0`, nên trình biên dịch dùng ngay mẫu bit `0` để biểu diễn `None` (NPO) khiến `Option<NonZeroU64>` giữ nguyên kích thước `8` byte. Ngược lại, `u64` sử dụng hết cả $2^{64}$ giá trị hợp lệ nên `Option<u64>` buộc phải cấp thêm thẻ phân biệt kèm căn chỉnh (*alignment*) thành `16` byte.
  - **Dòng `(4)` BỊ CHẶN với lỗi `E0382: borrow of moved value: 'device_id'`**: Do dòng `(2)` đã tiêu thụ mất `device_id`, không thể đọc lại nó ở lệnh `println!`. Nếu muốn giữ lại `device_id` cho dòng `(4)`, dòng `(2)` cũng phải viết qua `.as_ref()` hoặc `.as_deref()`.
</details>

---

### 3. Hàm tử Hai ngôi (`Bifunctor`), Biên tầng Kiến trúc & Bẫy Cấp phát Sớm

Trong các hệ thống thực tế, kiểu dữ liệu chứa kết quả tính toán thường mang thông tin ở **hai vị trí độc lập**: với `Result<T, E>`, vị trí thứ nhất giữ giá trị thành công `T` và vị trí thứ hai giữ nguyên nhân thất bại `E`. Một kiểu dữ liệu cho phép áp dụng phép ánh xạ bảo toàn cấu trúc lên cả hai vị trí gọi là **Hàm tử hai ngôi (*Bifunctor*)**. Khi đóng gói thành trait chuẩn trong Rust, ta viết:

```rust
pub trait Bifunctor<A, B, C, D> {
    type Output;
    fn bimap<F, G>(self, on_first: F, on_second: G) -> Self::Output
    where
        F: FnOnce(A) -> C,
        G: FnOnce(B) -> D;
}
```

Trong thư viện chuẩn Rust, hai hàm thành phần của `bimap` trên `Result<T, E>` chính là **`Result::map`** (ánh xạ chân `Ok`) và **`Result::map_err`** (ánh xạ chân `Err`). Ngoài ra, bộ lặp trên cặp khóa-giá trị `(K, V)` hay kiểu cặp đôi trong các thư viện mở rộng cũng mang dáng dấp của Bifunctor khi bạn biến đổi riêng một vế hoặc cả hai vế.

Tác dụng kiến trúc lớn nhất của `map_err` nằm ở **biên tầng giữa hạ tầng và miền nghiệp vụ (*architectural boundary translation*)**. Một hàm đọc biến môi trường, truy vấn cơ sở dữ liệu hay phân tích cổng mạng ở tầng thấp thường trả về lỗi kỹ thuật chi tiết như `InfraError::InvalidPort(String)` hoặc `std::io::Error`. Nếu để nguyên các kiểu lỗi hạ tầng đó tràn thẳng lên chữ ký API của tầng nghiệp vụ, mọi hàm gọi cấp cao đều bị trói chặt vào chi tiết triển khai bên dưới (chỉ cần đổi thư viện lưu trữ là vỡ toàn bộ chữ ký hàm). Nhờ `map_err`, ngay tại ranh giới tầng bạn biến đổi gọn gàng lỗi tầng thấp sang lỗi miền như `GatewayError::ConfigFault(...)` trước khi để toán tử `?` lan truyền ra ngoài — hoàn toàn giữ nguyên chân `Ok(T)` mà không cần viết cấu trúc `match` rườm rà.

Tuy nhiên, có một cạm bẫy hiệu năng phổ biến khi chuyển đổi ngữ cảnh hoặc ánh xạ lỗi trong Rust mà lập trình viên dễ bỏ qua: **sự khác biệt giữa đánh giá háo hức (*eager*) ở `ok_or` / `map_err` với đánh giá lười biếng (*lazy*) ở `ok_or_else`**:

```rust
// ❌ Bẫy háo hức: luôn chạy `format!` và cấp phát `String` trên Heap NGAY CẢ KHI `id_opt` là `Some`!
let ok_eager = Some(42).ok_or(format!("Không tìm thấy id={}", 42));

// ✅ Chuẩn mực lazy: closure `|| format!(...)` CHỈ được thực thi khi giá trị thực sự là `None`!
let ok_lazy = Some(42).ok_or_else(|| format!("Không tìm thấy id={}", 42));
assert_eq!(ok_eager, ok_lazy);
```

Vì Rust đánh giá toàn bộ đối số trước khi nhảy vào hàm (cơ chế *strict / eager call-by-value*), bất kỳ hàm nào nhận một giá trị lỗi tạo sẵn như `.ok_or(format!(...))` hay `.unwrap_or(compute_default())` sẽ **luôn cấp phát `String` trên Heap hoặc tính toán phương án dự phòng ngay cả trên đường chạy nóng `Some`/`Ok`**. Quy tắc thép của kỹ nghệ hiệu năng Rust 2024 là: luôn dùng hậu tố **`_else`** (`ok_or_else`, `unwrap_or_else`, `or_else`) bất cứ khi nào biểu thức dự phòng hoặc lỗi cần cấp phát Heap, định dạng chuỗi hoặc gọi hàm tốn kém.

---

### 4. Hàm tử Áp dụng (`Applicative`), Tích lũy Lỗi & Vì sao `Validation` Không phải Monad

Giữa `Functor` (một hộp độc lập) và `Monad` (chuỗi các hộp phụ thuộc nối tiếp) tồn tại một tầng trung gian cực kỳ quan trọng thường bị bỏ qua trong các ngôn ngữ mệnh lệnh: **Hàm tử áp dụng (*Applicative Functor*)**.

Về mặt đại số, một kiểu ngữ cảnh `F<T>` là một `Applicative` khi nó là một `Functor` được bổ sung hai phép toán cơ bản:
1. **`pure(x: T) -> F<T>`** (trong Rust tương ứng `Some(x)`, `Ok(x)`, `Validation::Valid(x)`): nhấc một giá trị thuần túy vào ngữ cảnh tối thiểu nhất.
2. **`ap(ff: F<A -> B>, fx: F<A>) -> F<B>`** (hoặc dạng monoidal tương đương **`zip2(fa: F<A>, fb: F<B>) -> F<(A, B)>`**): kết hợp **hai ngữ cảnh độc lập nhau** thành một kết quả duy nhất.

Cũng như Functor và Monoid ([Chương 18](./chuong_18.md)), một `Applicative` đúng nghĩa phải tuân bốn luật chuẩn (trong ký hiệu Rust với `Validation::pure` và `.ap()`):
- **Đơn vị (*Identity*)**: `Validation::pure(|x| x).ap(v) == v` — áp dụng hàm đồng nhất bọc trong ngữ cảnh không làm biến đổi `v`.
- **Đồng cấu (*Homomorphism*)**: `Validation::pure(f).ap(Validation::pure(x)) == Validation::pure(f(x))` — nhấc riêng hàm và đối số rồi `ap` cho kết quả y hệt việc tính `f(x)` trước rồi mới nhấc lên.
- **Hoán vị (*Interchange*)**: `u.ap(Validation::pure(y)) == Validation::pure(|f| f(y)).ap(u)` — trật tự nhấc hàm hay nhấc đối số trước không làm thay đổi phép áp dụng.
- **Ghép (*Composition*)**: phép áp dụng mang tính kết hợp (nhóm cặp `(a, b)` rồi `c` tương đương nhóm `a` với `(b, c)` sau khi căn chỉnh tuple).

Bây giờ hãy đối chiếu trực tiếp tại sao **`Result` và `Validation` lại rẽ làm hai ngả đường thiết kế hoàn toàn khác nhau**. Khi bạn kiểm tra ba trường của một biểu mẫu đăng ký (`RawForm { name, email, age }`), mỗi trường trả về kết quả kiểm tra độc lập. Nếu viết bằng toán tử `?` (ngữ nghĩa Monad của `Result`), tại dòng kiểm tra `name` đầu tiên gặp lỗi, hàm lập tức trả về `Err(...)` và **không bao giờ chạy** `validate_email` hay `check_age`. Với người dùng cuối, giao diện chỉ báo *"Tên quá ngắn"*; sau khi sửa tên và gửi lại, họ mới nhận tiếp lỗi *"Email thiếu ký tự @"*; sửa xong gửi lần ba mới thấy lỗi *"Tuổi không hợp lệ"*.

Để gom **toàn bộ lỗi cùng lúc**, ta định nghĩa kiểu `Validation<T>`:

```rust,ignore
pub enum Validation<T> {
    Valid(T),
    Invalid(Vec<String>),
}
```

Khi ghép hai nhánh độc lập bằng `zip2` hoặc `ap`, nếu cả hai nhánh đều `Invalid`, ta dùng phép nối `e1.extend(e2)` — thực chất chính là sử dụng **cấu trúc Nửa nhóm (*Semigroup*) trên `Vec<String>`** từ [Chương 18](./chuong_18.md)! Nhờ tính kết hợp của phép nối danh sách lỗi, `zip3(a, b, c)` bảo đảm thu thập đủ mọi thông báo sai phạm theo đúng thứ tự từ trái sang phải.

Một câu hỏi kiến trúc cực kỳ sâu sắc mà nhiều kỹ sư thường đặt ra: ***"Tại sao không bổ sung luôn phương thức `and_then` vào `Validation<T>` để vừa gom lỗi được vừa viết được toán tử `?`?"*** Câu trả lời nằm ở **sự mâu thuẫn không thể dung hòa giữa Monad và Applicative tích lũy lỗi**:
- Giả sử `Validation` có phương thức `v.and_then(|user_id| fetch_profile(user_id))`. Nếu `v` đang ở trạng thái `Invalid(errs)`, chúng ta **không hề có giá trị `user_id` kiểu `T` nào để truyền vào closure `fetch_profile`**. Phép `and_then` bắt buộc phải ngắn mạch ngay lập tức!
- Nếu một kiểu vừa có `ap` (không ngắn mạch, gom đủ lỗi hai nhánh) lại vừa cài đặt `and_then` (bắt buộc phải ngắn mạch), nó sẽ vi phạm luật nhất quán giữa Monad và Applicative (vốn đòi hỏi `ap(ff, fx)` phải cho hành vi lỗi giống hệt `ff.and_then(|f| fx.map(f))`).
- Chính vì lý do toán học đó mà `Result<T, E>` của thư viện chuẩn Rust **bắt buộc phải chọn ngắn mạch** (để giữ nhất quán với `and_then` và `?`), còn bất kỳ hệ thống nào muốn tích lũy lỗi đều phải tách riêng một kiểu Applicative thuần túy như `Validation` (cố ý **không** cung cấp `and_then`).

| Tiêu chí thiết kế | `Applicative` (`Validation`, `zip2`/`zip3`) | `Monad` (`Result`, `and_then`, `?`) |
|---|---|---|
| Quan hệ giữa các bước | **Độc lập hoàn toàn** — bước sau không cần dữ liệu bước trước | **Phụ thuộc nhân quả** — bước sau cần đầu ra của bước trước |
| Chiến lược xử lý lỗi | **Tích lũy toàn bộ lỗi** (`Vec<String>` / `Semigroup`) | **Ngắn mạch (*Short-circuit*)** ngay tại lỗi đầu tiên |
| Khả năng chạy song song | Có thể thực thi độc lập mọi nhánh rồi hợp nhất sau | Bắt buộc tuần tự từ bước 1 sang bước 2 rồi bước 3 |
| Tình huống dùng chuẩn | Xác thực biểu mẫu đa trường, kiểm tra cấu hình khởi động, quét lô dữ liệu | Giao dịch ngân hàng (kiểm tra tồn kho → trừ tiền → xuất hóa đơn), phân tích cú pháp nối tiếp |

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Hãy trả lời ba câu hỏi thiết kế dưới đây:

1. Một API tiếp nhận yêu cầu chuyển khoản thực hiện 3 bước: `(a)` Kiểm tra định dạng mã tài khoản nguồn và đích (hai chuỗi độc lập), `(b)` Đọc số dư tài khoản nguồn từ cơ sở dữ liệu, `(c)` Trừ tiền nếu `số_dư >= số_tiền`. Bước nào nên dùng **Applicative** và bước nào bắt buộc dùng **Monad**?
2. Tại sao nếu bạn thêm `and_then` vào `Validation<T>` và định nghĩa `zip_via_monad(a, b) = a.and_then(|x| b.fmap(|y| (x, y)))` thì `zip_via_monad` lại làm mất toàn bộ tác dụng của `Validation`?
3. Giả sử bạn viết `opt.or(load_fallback_from_disk())` khi `opt` đang là `Some("cached")`. Hàm `load_fallback_from_disk()` có bị chạy hay không? Sửa thế nào?

- **Phân tích**:
  - **Câu 1**: Kiểm tra định dạng tài khoản nguồn và tài khoản đích ở `(a)` hoàn toàn độc lập nhau → dùng **Applicative (`Validation`)** để báo ngay cho người dùng nếu cả hai số tài khoản đều sai định dạng. Ngược lại, `(b)` và `(c)` phụ thuộc dữ liệu vào bước trước (và có tác dụng phụ ghi giao dịch nếu thực thi mù quáng) → bắt buộc dùng **Monad (`Result` + `?`)** để ngắn mạch tuyệt đối nếu xác thực bước đầu thất bại hoặc số dư không đủ.
  - **Câu 2**: Khi viết `a.and_then(|x| ...)`, nếu `a` là `Invalid(e1)`, closure phía sau **không bao giờ được gọi**, nên `b` bị bỏ qua hoàn toàn và kết quả chỉ còn `Invalid(e1)` thay vì `e1 + e2`. Nói cách khác, `Monad` ép buộc cơ chế đánh giá phụ thuộc tuần tự khiến việc tích lũy lỗi song song của `Validation` sụp đổ.
  - **Câu 3**: **Có bị chạy!** Rust đánh giá tất cả tham số truyền vào `.or(...)` trước khi gọi phương thức, nên `load_fallback_from_disk()` vẫn đọc ổ đĩa một cách lãng phí dù `opt` là `Some`. Phải thay bằng `.or_else(|| load_fallback_from_disk())` để closure chỉ được gọi khi `opt` thực sự là `None`.
</details>

---

### 5. `Traversable` & `Alternative`: Đảo Ngữ Cảnh Công Nghiệp (`collect`, `transpose`, `or_else`)

Trong thực tế lập trình, dữ liệu đầu vào gần như luôn đến theo lô: một danh sách các dòng văn bản cấu hình, một mảng bản ghi cảm biến hoặc một loạt biểu mẫu JSON. Khi áp dụng một phép biến đổi có thể thất bại `A -> Result<B, E>` lên một tập hợp `Vec<A>` thông qua `.map(...)`, kiểu tự nhiên bạn thu được là **`Vec<Result<B, E>>`** (hay ở tầng lười biếng là `Iterator<Item = Result<B, E>>`). Thế nhưng hàm xử lý phía sau lại hầu như luôn cần **`Result<Vec<B>, E>`**: hoặc toàn bộ lô hàng đều hợp lệ để ghi nhận giao dịch nguyên tử, hoặc lô hàng thất bại vì một phần tử lỗi.

Phép đảo hai tầng vỏ bọc `F<G<A>> -> G<F<A>>` trong lập trình hàm gọi là **Kiểu duyệt được (*Traversable*)**. Rust không đặt tên phương thức là `sequence` hay `traverse` như Haskell, mà nhúng thẳng phép biến đổi này vào giao ước `FromIterator` được kích hoạt qua **`.collect()`** (và một chiều ngược lại qua **`.transpose()`**):

| Kiểu hiện có (vỏ ngoài/trong) | Kiểu mong muốn (đã đảo vỏ) | Công cụ chuẩn Rust 2024 | Cơ chế thực thi bên trong |
|---|---|---|---|
| `Iterator<Item = Result<T, E>>` | `Result<Vec<T>, E>` (hoặc `HashMap`, `BTreeMap`, `HashSet`) | `.collect::<Result<Vec<_>, _>>()` | Gọi `try_fold`: **dừng kéo ngay lập tức** ở phần tử `Err` đầu tiên |
| `Iterator<Item = Option<T>>` | `Option<Vec<T>>` | `.collect::<Option<Vec<_>>>()` | Dừng kéo ngay ở phần tử `None` đầu tiên |
| `Option<Result<T, E>>` | `Result<Option<T>, E>` | `.transpose()` | `None` → `Ok(None)`; `Some(Ok(v))` → `Ok(Some(v))`; `Some(Err(e))` → `Err(e)` |
| `Result<Option<T>, E>` | `Option<Result<T, E>>` | `.transpose()` | `Ok(None)` → `None`; `Ok(Some(v))` → `Some(Ok(v))`; `Err(e)` → `Some(Err(e))` |
| `Vec<Validation<T>>` | `Validation<Vec<T>>` | `sequence_validations(...)` | Quét hết mọi phần tử (không ngắn mạch) để **gom trọn toàn bộ lỗi** |

Điểm đắt giá nhất của `Result::from_iter` (khi gọi `.collect::<Result<Vec<_>, _>>()`) mà ít tài liệu nhấn mạnh nằm ở **hiệu năng ngắn mạch nhờ `try_fold`**: khi nguồn đầu vào là một bộ lặp lười biếng có `1.000.000` dòng văn bản và dòng thứ `2` đã gặp lỗi phân tích, `Result::from_iter` **dừng ngay tại dòng thứ 2**, không phân tích `999.998` dòng còn lại và thu hồi luôn `Vec` đang dựng dở! Ngược lại, khi bạn chủ đích muốn người vận hành nhìn thấy danh sách đầy đủ mọi bản ghi hỏng kèm vị trí dòng (`"Đơn #1: ..."` và `"Đơn #3: ..."`), bạn chuyển sang `sequence_validations` để đổi lấy khả năng báo lỗi toàn cục.

Trong khi đó, **`Option::transpose()`** là chiếc chìa khóa giải quyết bài toán kinh điển: **tham số tùy chọn nhưng nếu có thì phải hợp lệ**. Hãy xét trường hợp đọc cổng mạng từ biến môi trường `env_port: Option<&str>`. Nếu người dùng không đặt biến môi trường (`None`), cấu hình vẫn hợp lệ và rơi tiếp xuống tệp cấu hình (`Ok(None)`). Nếu người dùng *có* đặt biến môi trường nhưng gõ sai (`Some("abc")` hoặc `Some("0")`), cấu hình **không được phép** âm thầm rơi xuống giá trị mặc định mà phải báo lỗi ngay (`Err(...)`). Viết `env_port.map(parse_port)` cho bạn `Option<Result<u16, InfraError>>` — một kiểu lồng khó dùng với `?`. Chỉ cần nối thêm **`.transpose()?`**, toàn bộ được đảo thành `Option<u16>` ngay trong một dòng sạch sẽ, và lỗi phân tích được đẩy thẳng ra khỏi hàm!

Cùng họ với `Applicative`, cấu trúc **`Alternative`** (`Alt` + `Plus` trong Phụ lục A) đại diện cho **chuỗi phương án dự phòng** với phép toán kết hợp `or` / `or_else` và phần tử đơn vị `None` (hoặc `Err` trong `Result`):

```rust,ignore
let port = from_env
    .or_else(|| read_from_config_file())
    .unwrap_or(3000);
```

Lưu ý tính bất đối xứng quan trọng giữa `Option` và `Result`: trong `Option::or_else`, chuỗi chỉ thử nhánh kế tiếp khi nhánh trước là `None`; còn khi bạn kết hợp `transpose()` ở trên, một lỗi cấu hình thật sự (`Err(InvalidPort)`) sẽ dừng chuỗi dự phòng ngay thay vì âm thầm che giấu lỗi bằng giá trị mặc định.

---

### 6. Đơn nguyên (`Monad`), Phép ghép Kleisli, Ba Luật & Hạ tầng MIR của Toán tử `?`

Một Hàm tử `F<T>` trở thành **Đơn nguyên (*Monad*)** khi được trang bị thêm hai phép toán liên kết chặt chẽ với nhau:
1. **`pure` / `return`**: nhấc giá trị thuần vào hộp (`Some(x)`, `Ok(x)`).
2. **`bind`** (trong Rust mang tên **`and_then`** trên `Option`/`Result`, và **`flat_map`** trên `Iterator`):

```text
map  : F<A>  --[ A -> B    ]-->  F<B>      (hàm trả giá trị trần)
bind : F<A>  --[ A -> F<B> ]-->  F<B>      (hàm trả một hộp mới, tự làm phẳng!)
```

Tại sao phải có `bind` khi đã có `map`? Bởi vì nếu hàm truyền vào trả về một ngữ cảnh `A -> F<B>`, việc gọi `map` sẽ tạo ra **hai lớp hộp lồng nhau** `F<F<B>>` (ví dụ `Option<Option<u64>>` hoặc `Result<Result<T, E>, E>`). Phép **`flatten()`** (tên toán học: `join`) bóc bỏ một lớp vỏ lồng nhau, và đẳng thức định nghĩa của Monad luôn giữ vững trong Rust:

```text
x.and_then(f)  ≡  x.map(f).flatten()
```

Cần lưu ý chi tiết thực tế trên thư viện chuẩn Rust: `Option<Option<T>>::flatten()` luôn tồn tại với mọi `T`, `Iterator::flatten()` làm phẳng bất kỳ `IntoIterator` nào, và `Result<Result<T, E>, E>::flatten()` đòi hỏi **kiểu lỗi bên trong và bên ngoài phải giống hệt nhau (`E`)**. Nếu lớp ngoài là `Result<_, E1>` còn lớp trong là `Result<_, E2>` với `E1 != E2`, trình biên dịch từ chối gọi `.flatten()` (`E0599`) vì không biết gộp hai kiểu lỗi khác nhau ra sao; lúc đó bạn phải đồng nhất kiểu lỗi bằng `.map_err(...)` hoặc xử lý qua `.and_then(...)`.

Mọi Monad chuẩn mực đều phải thỏa mãn **ba luật Monad**:

```text
(M1) Đơn vị trái :  Some(a).and_then(f)       ==  f(a)
(M2) Đơn vị phải :  m.and_then(Some)          ==  m
(M3) Luật kết hợp:  m.and_then(f).and_then(g) ==  m.and_then(|x| f(x).and_then(g))
```

Nếu viết lại dưới góc nhìn của **phép ghép mũi tên Kleisli** (*Kleisli composition*, ký hiệu `>=>` cho các hàm `A -> M<B>` ở [Chương 14](./chuong_14.md)), ba luật trên hóa ra chính là **luật của một Vị nhóm (*Monoid*) trên các hàm sinh ngữ cảnh**: `(f >=> g) >=> h == f >=> (g >=> h)` với `Some`/`Ok` làm phần tử đơn vị hai bên! Đây chính là nguồn gốc câu nói kinh điển *"A monad is just a monoid in the category of endofunctors"* — và trong lập trình thực chiến, luật `(M3)` bảo đảm bạn có thể tự do cắt một chuỗi `.and_then(...)` dài 8 bước thành hai hàm trợ giúp 4 bước rồi ghép lại mà kết quả trên mọi đầu vào không thay đổi một bit nào.

#### Hạ tầng MIR & Mã máy của Toán tử `?` (Rust *do-notation*)

Viết nhiều phép `and_then` lồng nhau (đặc biệt khi bước thứ 3 cần giữ biến từ bước thứ 1 và bước thứ 2 trong phạm vi) tạo ra "kim tự tháp closure" khó đọc. Haskell giải quyết bằng khối `do`; Rust 2024 giải quyết bằng **toán tử `?`**, nhưng cách triển khai bên dưới nắp ca-pô của Rust lại khác biệt sâu sắc về hiệu năng hệ thống so với `try/catch` của C++/Java hay *lazy thunks* của Haskell.

Quan sát lộ trình hạ bậc từ cú pháp nguồn qua tầng trung gian **MIR (*Mid-level Intermediate Representation*)** xuống mã máy x86-64/ARM64:

```text
LỘ TRÌNH HẠ BẬC TOÁN TỬ `?` TRONG RUST 2024 (ZERO HEAP, ZERO UNWINDING)

Mã nguồn Rust bạn viết:
  fn price_order_do(s: &str) -> Option<u64> {
      let id = parse_order_id(s)?;
      let price = lookup_price(id)?;
      apply_tax(price)
  }

Bước 1 — Giải đường cú pháp qua trait `Try` (`ControlFlow`):
  match Try::branch(parse_order_id(s)) {
      ControlFlow::Continue(id)      => { /* chạy tiếp lookup_price(id) */ }
      ControlFlow::Break(residual)   => return FromResidual::from_residual(residual),
  }
  (Với `Result`: `from_residual(Err(e))` tự động gọi `Err(From::from(e))` chuyển đổi kiểu lỗi!)

Bước 2 — Mã máy sau khi LLVM tối ưu & nội tuyến:
  ┌───────────────────┐    tag == None (hoặc RAX == 0 với NPO)    ┌────────────────────────┐
  │ gọi parse_order_id├───►-------------------------------------► │ trả về None ngay (RET) │
  └─────────┬─────────┘                                           └────────────────────────┘
            │ tag == Some(id) (thanh ghi EAX giữ thẳng `id`)
            ▼
  ┌───────────────────┐    tag == None                            ┌────────────────────────┐
  │ gọi lookup_price  ├───►-------------------------------------► │ trả về None ngay (RET) │
  └─────────┬─────────┘                                           └────────────────────────┘
            │ tag == Some(price)
            ▼
  ┌───────────────────┐
  │ gọi apply_tax     │ ──► trả về kết quả cuối
  └───────────────────┘

CHI PHÍ THỰC THI: 0 cấp phát Heap · 0 bảng DWARF unwinding · chỉ là lệnh rẽ nhánh `CMP` + `JE`!
```

Cơ chế hạ bậc trên giải thích đồng thời ba hiện tượng quan trọng khi lập trình Rust:
1. **Không trộn trực tiếp `Option` và `Result` trong cùng một hàm `?`**: Vì một hàm chỉ hạ bậc qua đúng một kiểu đích `Try::Residual` cố định. Nếu hàm trả về `Option<u64>` mà bạn đặt `?` sau một biểu thức `Result<u32, ParseIntError>`, trình biên dịch lập tức chặn bằng lỗi **`E0277`** và nhắc bạn chuyển đổi tường minh ngữ cảnh bằng `.ok()?` (bỏ thông tin lỗi sang `Option`), hoặc ngược lại trong hàm trả về `Result`, bạn chuyển `Option` sang `Result` bằng `.ok_or_else(|| ...)?`.
2. **Tự động chuyển đổi kiểu lỗi qua `From::from`**: Khi hàm trả về `Result<T, GatewayError>` và biểu thức trước `?` trả về `Result<U, InfraError>`, bước `FromResidual::from_residual` tự động gọi `GatewayError::from(err)` nếu bạn đã cài đặt trait `From<InfraError> for GatewayError` ([Chương 11](./chuong_11.md)), hoặc bạn chuyển đổi cục bộ bằng `.map_err(...)` ngay trước dấu `?`.
3. **Bẫy không chạy mã dọn dẹp phía sau khi dùng `?` sai vị trí**: Toán tử `?` thực hiện thoát sớm (`return`) khỏi hàm bao ngoài, chứ không phải từ biểu thức hiện tại. Nếu bạn đặt `?` bên trong một closure (như `.map(|x| parse(x)?)`), dấu `?` sẽ tìm cách trả về từ *closure* chứ không phải từ hàm cha — thường đòi hỏi hàm bọc là `.try_for_each(...)` hoặc `.map(...).collect::<Result<_, _>>()?`.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Xét hai đoạn mã sau và giải thích kết quả biên dịch cũng như hành vi của chúng:

```rust,ignore
fn case_a(r: Result<Result<i32, &'static str>, u16>) -> Result<i32, u16> {
    r.flatten()
}

fn case_b(raw: &str) -> Result<u64, String> {
    let price = raw.trim().parse::<u64>()?;
    Ok(price * 2)
}
```

- **Phân tích**:
  - **`case_a` KHÔNG BIÊN DỊCH (`E0599`)**: Phương thức `Result::flatten()` chỉ được cài đặt cho `Result<Result<T, E>, E>` khi kiểu lỗi của lớp trong và lớp ngoài **trùng khớp hoàn toàn**. Ở đây lớp trong có lỗi `&'static str` còn lớp ngoài có lỗi `u16`, nên `rustc` không tìm thấy `flatten()` trên `Result`. Cách sửa đúng là chuyển đổi lớp trong về `u16` trước (ví dụ `.and_then(|inner| inner.map_err(|_msg| 400u16))`).
  - **`case_b` BIÊN DỊCH THÀNH CÔNG NHỜ `From<ParseIntError> for String`? KHÔNG — CẨN THẬN!**: Thư viện chuẩn Rust **không** cài sẵn `impl From<ParseIntError> for String` (vì quy tắc mồ côi và thiết kế không ép chuyển mọi lỗi thành `String` vô cấu trúc)! Thực tế đoạn `case_b` sẽ báo lỗi **`E0277: '?' couldn't convert the error to 'String'`**. Cách sửa đúng là thêm `.map_err(|e| e.to_string())?` hoặc dùng kiểu lỗi miền có cài đặt `From<ParseIntError>`.
</details>

---

### 7. "Rust có Monad tổng quát không?" — HKT Mô phỏng (`fp-core.rs`), GAT & Đánh đổi Thiết kế

Câu hỏi kinh điển xuất hiện trên hầu hết diễn đàn Rust nâng cao là: **"Tại sao Rust có `Option`, `Result`, `Iterator`, `Future` đều hoạt động như Monad, nhưng thư viện chuẩn lại không định nghĩa một `trait Monad` dùng chung cho tất cả?"**

Câu trả lời nằm ở hệ thống kiểu của Rust: Rust hỗ trợ tham số hóa trên **kiểu cụ thể (*proper types*)** có bậc `*` (như `i32`, `String`, `Option<i32>`), nhưng không hỗ trợ tham số hóa trực tiếp trên **bộ tạo kiểu (*type constructors*)** có bậc `* -> *` (như `Option` hoặc `Vec` đứng một mình trước khi điền `T`), tính năng được gọi là **Kiểu bậc cao (*Higher-Kinded Types — HKT*)** trong Haskell hay Scala. Nếu cố viết:

```rust,ignore
// ❌ KHÔNG BIÊN DỊCH TRONG RUST: `Self` là kiểu cụ thể, không thể nhận `<B>` làm `Self<B>`!
trait Monad<A> {
    fn bind<B>(self, f: impl FnOnce(A) -> Self<B>) -> Self<B>;
}
```

Trình biên dịch lập tức bác bỏ `Self<B>` vì `Self` không phải là bộ tạo kiểu bậc cao. Hơn nữa, ngay cả khi có HKT, Rust vẫn gặp **ba rào cản thực dụng** khiến một `trait Monad` tổng quát rất khó đạt tính tự nhiên:
1. **Sự đa dạng về chế độ sở hữu và closure**: `Option::and_then` nhận `self` và `FnOnce(T) -> Option<U>`; `Iterator::flat_map` kéo phần tử lặp lại nhiều lần nên đòi hỏi `FnMut(Item) -> IntoIterator` (thậm chí không nhất thiết trả về cùng kiểu iterator ban đầu); còn `Future` trong Rust là các máy trạng thái `Pin<&mut Self>` vận hành qua `.await` chứ không qua `and_then` thuần túy.
2. **Thẩm mỹ vòng đời (`'a`) và tối ưu kích thước**: Các hàm bất đồng bộ và bộ lặp thường bắt giữ tham chiếu mượn mang vòng đời `'a`, đòi hỏi tách biệt rõ quyền sở hữu ở từng chữ ký thay vì ép vào một khuôn mẫu duy nhất dễ gây bùng nổ ràng buộc generic.

Tuy vậy, khi thực sự cần viết mã tổng quát trên nhiều hộp ngữ cảnh khác nhau, cộng đồng Rust có hai kỹ thuật mô phỏng HKT cực kỳ sắc bén (cả hai đều được cài đặt đầy đủ trong crate `ch19`):

1. **Mô phỏng bằng Kiểu liên kết (`HKT<U>` theo mẫu `fp-core.rs`)**: Khai báo `pub trait HKT<U> { type Current; type Target; }` — hỏi trực tiếp một kiểu cụ thể `Option<T>` xem ruột đang là gì (`Current = T`) và sau khi đổi ruột sang `U` thì vỏ trở thành kiểu gì (`Target = Option<U>`). Cách này hoạt động ngay cả trên các phiên bản Rust cũ, nhưng có nhược điểm là tham số `<U>` phải dính trực tiếp lên tên trait `Functor<U>`, nên nếu một hàm tổng quát cần gọi `fmap` hai lần cho hai kiểu đích khác nhau (`i32 -> String` rồi `String -> usize`), bạn phải ghi dài dòng `C: Functor<String> + ...`.
2. **Generic Associated Types (`GAT`, ổn định từ Rust 1.65)**: Cho phép khai báo kiểu liên kết mang tham số generic ngay bên trong trait: `type Rewrapped<U>;`. Khi đó trait **`FunctorGat`** không còn dính tham số `<U>` ở tiêu đề nữa! Một hàm như `pub fn map_and_tag_gat<C: FunctorGat<Inner = i32>>(c: C) -> C::Rewrapped<String>` có thể nhận bất kỳ `Option<i32>`, `Vec<i32>` hay `Result<i32, E>` nào một cách thanh thoát, đánh dấu bước tiến lớn nhất của hệ thống kiểu Rust trong việc thu hẹp khoảng cách với HKT truyền thống.

---

### 8. Đối chiếu Liên Ngôn Ngữ & Chuẩn Mực Rust 2024 (*Effective Rust*)

Bảng dưới đây đối chiếu triết lý thiết kế và chi phí vận hành của Functor, Applicative và Monad trên **Rust 2024** với **C/C++** và nhóm **Python/JavaScript/Go**:

| Khía cạnh kỹ thuật | `C / C++` | `Python / JavaScript / Go` | `Rust 2024` |
|---|---|---|---|
| **Biểu diễn ngữ cảnh tùy chọn / lỗi** | C dùng `NULL` / mã lỗi `int` dễ quên kiểm tra; C++17 `std::optional` & C++23 `std::expected` có `.transform`/`.and_then`, nhưng ngoại lệ `throw` vẫn tồn tại song song | Python `Optional`/`None` không bắt buộc kiểm tra lúc biên dịch; JS `null`/`undefined` + `Promise`; Go trả cặp `(T, error)` ép viết `if err != nil` lặp đi lặp lại | **Algebraic types trên Stack (`Option`, `Result`)** kết hợp **NPO** (`0` byte tag với `&T`/`NonNull`), kiểm tra vét cạn bắt buộc lúc biên dịch |
| **Phân biệt `map` và `bind` (`and_then`)** | C++23 tách rạch ròi `.transform` (`map`) và `.and_then` (`bind`) | **JS `Promise.prototype.then` trộn lẫn cả `map` lẫn `bind`** (tự động làm phẳng `Promise<Promise<T>>`, vi phạm luật Functor khi bọc hàm trả Promise!); Go không có `map`/`bind` chung | Tách bạch tuyệt đối **`map`** (`A -> B`) với **`and_then`** (`A -> F<B>`) và **`flatten`**, thỏa mãn trọn vẹn các luật đại số |
| **Chi phí lan truyền lỗi (`?` vs `try/catch`)** | Ngoại lệ C++ cần bảng `.eh_frame` / *stack unwinding* tốn kém lúc lỗi hoặc chặn tối ưu hóa ở đường nóng nếu không dùng `noexcept` | `try/except` tạo *traceback* tốn heap; Go `if err != nil` nhanh nhưng rườm rà và thiếu chuyển đổi `From` tự động | Toán tử **`?`** hạ bậc qua `ControlFlow` thành lệnh rẽ nhánh `CMP`/`JE` phẳng trên Stack, tự gọi `From::from`, **0 bảng unwinding** |
| **Gộp vòng lặp & Cấp phát bộ nhớ** | C++20/23 `std::views` lười biếng nhưng dễ dính tham chiếu lơ lửng | JS `arr.map(f).map(g)` **háo hức**, cấp phát mảng trung gian trên Heap ở mỗi bước | Luật Functor `(F2)` + `Iterator` lười biếng + đơn hình hóa LLVM hợp nhất các bước `map` thành **1 vòng lặp trên thanh ghi** |
| **Xác thực tích lũy lỗi & Đảo ngữ cảnh** | Phải tự viết cấu trúc vòng lặp thu thập lỗi thủ công | JS `Promise.allSettled` gom lỗi bất đồng bộ; Python/Go thiếu `collect::<Result<Vec<_>, _>>()` | Sẵn có `collect::<Result<Vec<_>, _>>()`, `Option::transpose()`, và dễ dàng xây `Validation` thuần `std` không chi phí ẩn |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Dùng `.map()` khi closure trả về `Option`/`Result` tạo hộp lồng nhau, hoặc viết `match` kim tự tháp**:
   - ❌ **Đối mẫu**: Viết `opt.map(|s| parse_id(s))` rồi loay hoay với `Option<Option<u32>>`, hoặc lồng ba bốn tầng `match x { Some(a) => match f(a) { Some(b) => ..., None => None }, None => None }`.
   - ✅ **Chuẩn mực**: Dùng **`.and_then(...)`** cho chuỗi biến đổi closure ngắn gọn, hoặc dùng **toán tử `?`** ngay trong hàm trả về `Option`/`Result` để giữ luồng đọc phẳng từ trên xuống dưới.
2. **Gọi `.map(...)` trực tiếp lên `Option<String>` khi vẫn còn cần dùng biến gốc**:
   - ❌ **Đối mẫu**: Gọi `let n = name_opt.map(|s| s.len());` hoặc gọi `name_opt.clone().map(...)` gây cấp phát Heap thừa chỉ để tránh mất quyền sở hữu.
   - ✅ **Chuẩn mực**: Dùng **`.as_ref().map(...)`** hoặc **`.as_deref().map(...)`** để ánh xạ trên tham chiếu `&T`/`&str` mà giữ nguyên vẹn quyền sở hữu `Option<String>` với `0` cấp phát Heap.
3. **Bẫy đánh giá háo hức với `.ok_or(format!(...))` và `.or(compute())`**:
   - ❌ **Đối mẫu**: Viết `opt.ok_or(format!("Thiếu {}", key))` hay `cfg.or(load_from_disk())` khiến chuỗi lỗi bị cấp phát Heap và hàm dự phòng bị thực thi ngay cả khi giá trị chính đã có sẵn.
   - ✅ **Chuẩn mực**: Luôn ưu tiên hậu tố **`_else`**: dùng **`.ok_or_else(|| format!("Thiếu {}", key))`** và **`.or_else(|| load_from_disk())`** để trì hoãn hoàn toàn việc tính toán cho đến khi thực sự rơi vào nhánh `None`.
4. **Dùng toán tử `?` ngắn mạch cho các trường xác thực độc lập trên biểu mẫu người dùng**:
   - ❌ **Đối mẫu**: Kiểm tra `name?`, `email?`, `age?` tuần tự rồi trả về một lỗi duy nhất, buộc người dùng hoặc hệ thống khách phải gửi lại yêu cầu nhiều lần chỉ để khám phá hết các lỗi nhập liệu.
   - ✅ **Chuẩn mực**: Tách rõ quyết định kiến trúc: các trường độc lập dùng mô hình **Applicative (`Validation` với `zip`/`ap`)** để trả đủ toàn bộ danh sách lỗi một lần; chỉ các bước có **phụ thuộc dữ liệu hoặc tác dụng phụ nối tiếp** mới dùng **Monad (`?` / `and_then`)**.
5. **Viết vòng lặp `for` với `mut Vec` thay cho Traversable `.collect()` và `.transpose()`**:
   - ❌ **Đối mẫu**: Khai báo `let mut out = Vec::new(); for item in items { match parse(item) { Ok(v) => out.push(v), Err(e) => return Err(e) } }` hoặc viết `match opt { Some(Ok(v)) => Ok(Some(v)), Some(Err(e)) => Err(e), None => Ok(None) }`.
   - ✅ **Chuẩn mực**: Dùng **`.map(parse).collect::<Result<Vec<_>, _>>()`** (tận dụng `try_fold` ngắn mạch sẵn của `std`) và **`.transpose()`** để đảo hai tầng vỏ bọc `Option` ↔ `Result` trong một lời gọi duy nhất, sạch sẽ và bất biến.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Hãy tự chạy tuần tự 5 thí nghiệm độc lập dưới đây để kiểm chứng từng cơ chế từ luật Functor, quyền sở hữu, bẫy đánh giá sớm, Traversable cho tới sự tương đương giữa `and_then`, Kleisli và toán tử `?` trước khi khảo sát kiến trúc đầy đủ của crate `ch19`:

### Thí nghiệm 1: Luật Functor (`F1`, `F2`), Quyền sở hữu `.as_deref().map()` & So sánh HKT vs GAT

```rust
trait FunctorGat {
    type Inner;
    type Rewrapped<U>;
    fn fmap_gat<U, F>(self, f: F) -> Self::Rewrapped<U>
    where
        F: FnMut(Self::Inner) -> U;
}

impl<T> FunctorGat for Option<T> {
    type Inner = T;
    type Rewrapped<U> = Option<U>;
    fn fmap_gat<U, F>(self, f: F) -> Option<U>
    where
        F: FnMut(T) -> U,
    {
        self.map(f)
    }
}

impl<T> FunctorGat for Vec<T> {
    type Inner = T;
    type Rewrapped<U> = Vec<U>;
    fn fmap_gat<U, F>(self, f: F) -> Vec<U>
    where
        F: FnMut(T) -> U,
    {
        self.into_iter().map(f).collect()
    }
}

fn label_ids<C>(box_val: C) -> C::Rewrapped<String>
where
    C: FunctorGat<Inner = i32>,
{
    box_val.fmap_gat(|n| format!("ID-{n:03}"))
}

#[allow(clippy::map_identity)]
fn main() {
    // 1. Hai luật Functor
    let x = Some(10i32);
    assert_eq!(x.map(|a| a), x); // (F1) Đơn vị
    let f = |a: i32| a + 3;
    let g = |a: i32| a * 2;
    assert_eq!(x.map(f).map(g), x.map(|a| g(f(a)))); // (F2) Ghép

    // 2. Giữ quyền sở hữu Option<String> nhờ .as_deref()
    let raw_name: Option<String> = Some("  Gateway-HN  ".to_string());
    let clean_len = raw_name.as_deref().map(str::trim).map(str::len);
    assert_eq!(clean_len, Some(10));
    assert!(raw_name.is_some()); // Biến gốc vẫn còn nguyên!

    // 3. Một hàm GAT duy nhất dùng chung cho Option và Vec
    assert_eq!(label_ids(Some(7)), Some("ID-007".to_string()));
    assert_eq!(label_ids(vec![1, 2]), vec!["ID-001", "ID-002"]);
    println!("Thí nghiệm 1 thành công: F1/F2, .as_deref() và GAT hoạt động chuẩn xác!");
}
```

### Thí nghiệm 2: Bifunctor (`map_err`), Bẫy Đánh giá Háo hức & Chuỗi Dự phòng `Alternative`

```rust
use std::cell::Cell;

#[derive(Debug, PartialEq)]
enum LowLevelErr {
    ParseFailed(String),
}

#[derive(Debug, PartialEq)]
enum ApiError {
    BadRequest(String),
    MissingPort,
}

fn main() {
    // 1. Bifunctor: chuyển đổi tầng lỗi bằng map_err mà không chạm vào nhánh Ok
    let raw: Result<u16, LowLevelErr> = Err(LowLevelErr::ParseFailed("80x".into()));
    let api_res: Result<u16, ApiError> = raw.map_err(|e| match e {
        LowLevelErr::ParseFailed(s) => ApiError::BadRequest(format!("Sai cổng: {s}")),
    });
    assert_eq!(api_res, Err(ApiError::BadRequest("Sai cổng: 80x".into())));

    // 2. Chứng minh sự khác biệt giữa .or() (háo hức) và .or_else() (lười biếng)
    let fallback_calls = Cell::new(0usize);
    let expensive_fallback = || -> Option<u16> {
        fallback_calls.set(fallback_calls.get() + 1);
        Some(8080)
    };

    let primary = Some(3000u16);
    // Dùng .or_else(): vì `primary` là Some, closure KHÔNG BAO GIỜ chạy -> calls vẫn là 0!
    let chosen = primary.or_else(expensive_fallback).unwrap_or(80);
    assert_eq!(chosen, 3000);
    assert_eq!(fallback_calls.get(), 0);

    // Khi primary là None và dùng ok_or_else để đổi sang Result lười biếng:
    let empty: Option<u16> = None;
    let err_res = empty.ok_or_else(|| ApiError::MissingPort);
    assert_eq!(err_res, Err(ApiError::MissingPort));
    println!("Thí nghiệm 2 thành công: Bifunctor & Lazy Alternative calls={}", fallback_calls.get());
}
```

### Thí nghiệm 3: `Traversable` Công nghiệp — `collect::<Result<_, _>>()` và `Option::transpose()`

```rust
fn parse_ports_strict(inputs: &[&str]) -> Result<Vec<u16>, String> {
    inputs
        .iter()
        .map(|s| {
            let trimmed = s.trim();
            let port = trimmed
                .parse::<u16>()
                .map_err(|_| format!("Cổng {trimmed:?} không phải số nguyên hợp lệ"))?;
            if port == 0 {
                return Err("Cổng mạng không được bằng 0".to_string());
            }
            Ok(port)
        })
        .collect()
}

fn parse_optional_timeout(raw: Option<&str>) -> Result<Option<u64>, String> {
    // Option<&str> -> Option<Result<u64, String>> --transpose--> Result<Option<u64>, String>
    raw.map(|s| {
        s.trim()
            .parse::<u64>()
            .map_err(|_| format!("Timeout {s:?} không hợp lệ"))
    })
    .transpose()
}

fn main() {
    assert_eq!(parse_ports_strict(&["80", " 443 ", "8080"]), Ok(vec![80, 443, 8080]));
    assert!(parse_ports_strict(&["80", "0", "8080"]).is_err());

    // Ba trạng thái rạch ròi của Optional có thể lỗi:
    assert_eq!(parse_optional_timeout(None), Ok(None));
    assert_eq!(parse_optional_timeout(Some(" 1500 ")), Ok(Some(1500)));
    assert!(parse_optional_timeout(Some("vô hạn")).is_err());
    println!("Thí nghiệm 3 thành công: Traversable collect() và transpose() hoạt động chuẩn xác!");
}
```

### Thí nghiệm 4: Ba Luật Monad, Phép Ghép Kleisli (`>=>`) & Tương đương Toán tử `?`

```rust
fn kleisli_opt<A, B, C>(
    f: impl Fn(A) -> Option<B>,
    g: impl Fn(B) -> Option<C>,
) -> impl Fn(A) -> Option<C> {
    move |a| f(a).and_then(&g)
}

fn parse_code(s: &str) -> Option<u32> {
    s.strip_prefix("SKU-")?.parse::<u32>().ok()
}

fn find_base_price(sku: u32) -> Option<u64> {
    match sku {
        101 => Some(500_000),
        102 => Some(850_000),
        _ => None,
    }
}

fn apply_vat(price: u64) -> Option<u64> {
    price.checked_mul(110)?.checked_div(100)
}

fn total_via_do_notation(s: &str) -> Option<u64> {
    let sku = parse_code(s)?;
    let base = find_base_price(sku)?;
    apply_vat(base)
}

#[allow(clippy::map_flatten, clippy::bind_instead_of_map)]
fn main() {
    // 1. Ba luật Monad & đẳng thức bind == map + flatten
    let f = |n: i32| if n >= 0 { Some(n + 1) } else { None };
    let g = |n: i32| if n % 2 == 0 { Some(n / 2) } else { None };

    assert_eq!(Some(5).and_then(f), f(5)); // (M1) Đơn vị trái
    assert_eq!(Some(5).and_then(Some), Some(5)); // (M2) Đơn vị phải
    assert_eq!(
        Some(5).and_then(f).and_then(g),
        Some(5).and_then(|x| f(x).and_then(g))
    ); // (M3) Kết hợp
    assert_eq!(Some(5).and_then(f), Some(5).map(f).flatten());

    // 2. Ba cách viết cho cùng một kết quả trên mọi đầu vào
    let total_via_kleisli = kleisli_opt(kleisli_opt(parse_code, find_base_price), apply_vat);
    for code in ["SKU-101", "SKU-999", "BAD"] {
        let via_bind = parse_code(code).and_then(find_base_price).and_then(apply_vat);
        assert_eq!(via_bind, total_via_kleisli(code));
        assert_eq!(via_bind, total_via_do_notation(code));
    }
    assert_eq!(total_via_do_notation("SKU-101"), Some(550_000));
    println!("Thí nghiệm 4 thành công: M1/M2/M3, Kleisli và `?` hoàn toàn đồng nhất!");
}
```

### Thí nghiệm 5: Applicative `Validation::ap` & Đối đầu Ngắn mạch (`?`) vs Tích lũy Lỗi

```rust
#[derive(Debug, PartialEq)]
enum Validation<T> {
    Valid(T),
    Invalid(Vec<String>),
}

impl<T> Validation<T> {
    fn pure(val: T) -> Self {
        Self::Valid(val)
    }

    fn from_res(res: Result<T, String>) -> Self {
        match res {
            Ok(v) => Self::Valid(v),
            Err(e) => Self::Invalid(vec![e]),
        }
    }
}

impl<F> Validation<F> {
    fn ap<A, B>(self, arg: Validation<A>) -> Validation<B>
    where
        F: FnOnce(A) -> B,
    {
        match (self, arg) {
            (Validation::Valid(f), Validation::Valid(a)) => Validation::Valid(f(a)),
            (Validation::Invalid(mut e1), Validation::Invalid(e2)) => {
                e1.extend(e2);
                Validation::Invalid(e1)
            }
            (Validation::Invalid(e), _) | (_, Validation::Invalid(e)) => Validation::Invalid(e),
        }
    }
}

#[derive(Debug, PartialEq)]
struct Endpoint {
    host: String,
    port: u16,
}

fn check_host(s: &str) -> Result<String, String> {
    if s.trim().is_empty() {
        Err("Tên máy chủ không được rỗng".into())
    } else {
        Ok(s.trim().to_string())
    }
}

fn check_port(s: &str) -> Result<u16, String> {
    s.trim()
        .parse::<u16>()
        .map_err(|_| format!("Cổng {s:?} không hợp lệ"))
}

fn main() {
    // 1. Chiến lược Monad (`?`): chỉ báo lỗi đầu tiên
    let fail_fast = (|| -> Result<Endpoint, String> {
        let host = check_host("   ")?;
        let port = check_port("abc")?;
        Ok(Endpoint { host, port })
    })();
    assert!(fail_fast.is_err());

    // 2. Chiến lược Applicative (`pure` + `ap` với hàm curry hóa): gom đủ cả 2 lỗi!
    let make_endpoint = |host: String| move |port: u16| Endpoint { host, port };
    let accumulated = Validation::pure(make_endpoint)
        .ap(Validation::from_res(check_host("   ")))
        .ap(Validation::from_res(check_port("abc")));

    assert_eq!(
        accumulated,
        Validation::Invalid(vec![
            "Tên máy chủ không được rỗng".into(),
            "Cổng \"abc\" không hợp lệ".into(),
        ])
    );

    let ok_ep = Validation::pure(make_endpoint)
        .ap(Validation::from_res(check_host(" api.vn ")))
        .ap(Validation::from_res(check_port("443")));
    assert_eq!(
        ok_ep,
        Validation::Valid(Endpoint {
            host: "api.vn".into(),
            port: 443,
        })
    );
    println!("Thí nghiệm 5 thành công: `pure + ap` tích lũy đủ lỗi qua curry hóa!");
}
```

> **Crate thực hành hoàn chỉnh (`code/ch19/src/main.rs`)**: Dự án chạy tất định ngoại tuyến thuần `std` với `#![forbid(unsafe_code)]`, `0` cảnh báo `dead_code`, phân tách ba mô-đun (`algebra`, `validation`, `gateway`) và **24 unit tests** kiểm chứng cả định luật đại số, ranh giới dữ liệu Unicode, tối ưu NPO lẫn hai chiến lược xử lý lỗi thực tế. Chạy `cd code && cargo run -p ch19` và `cd code && cargo test -p ch19` để kiểm chứng toàn bộ.

### Giải phẫu Kiến trúc Crate `ch19` & Bất biến Cần Kiểm chứng

Toàn bộ mã nguồn trong `code/ch19/src/main.rs` được tổ chức thành ba mô-đun liên kết chặt chẽ và tái xuất (`pub use`) tại gốc crate:

1. **Mô-đun `algebra` (Mô phỏng HKT, GAT, `Bifunctor`, Kleisli & Bộ kiểm chứng Luật)**:
   - Triển khai đồng thời mô hình HKT cổ điển `HKT<U>` + `Functor<U>` (hỗ trợ `Option`, `Vec`, `Result`, `Validation`) và mô hình hiện đại `FunctorGat` dùng *Generic Associated Types* (`type Rewrapped<U>`) cùng hàm đa hình `map_and_tag_gat` (`hkt_generic_functor_works_for_four_types`, `gat_functor_lifts_polymorphic_function`).
   - Định nghĩa `Bifunctor::bimap` trên `Result<A, B>` (`bifunctor_bimap_and_map_err_preserve_laws`), cặp ghép Kleisli `kleisli_option` / `kleisli_result` (`kleisli_composition_matches_and_then_and_do_notation`), và hai hàm kiểm chứng luật tự động `verify_functor_laws_option`, `verify_monad_laws_option` (`functor_identity_law_holds_for_option_result_vec`, `functor_composition_law_holds_for_option_result_vec`, `monad_left_and_right_identity_option_and_result`, `monad_associativity_option_and_result`, `bind_equals_map_then_flatten_for_option_and_result`).
2. **Mô-đun `validation` (Kiểu Xác thực Applicative `Validation<T>`)**:
   - Đóng gói `Validation::Valid(T)` và `Validation::Invalid(Vec<String>)` cùng đầy đủ giao diện `pure`, `fmap`, `ap`, `from_result`, `into_result`, `zip2`, `zip3`, `zip4` và `sequence_validations`.
   - Kiểm chứng các luật của Applicative (`applicative_identity_and_homomorphism_laws`), bảo toàn thứ tự lỗi (`applicative_partial_failures_preserve_order`) và thu thập đồng thời cả 3 trường lỗi (`applicative_collects_all_three_errors`).
3. **Mô-đun `gateway` (Cổng Tiếp nhận Đơn đăng ký, Xử lý Đơn hàng & Chuyển tầng Lỗi)**:
   - Phân tách hai cấp lỗi có cấu trúc `InfraError` và `GatewayError` để minh họa phép ánh xạ biên tầng `Bifunctor` (`bimap` / `map_err`).
   - Kiểm chứng bất biến ranh giới dữ liệu trong `check_name` (đếm `chars().count()` cho chuỗi Unicode `[4..=30]`), `validate_email` (tách `split_once('@')` bắt buộc phần tên và tên miền chứa dấu `.` hợp lệ), và `check_age` (`[16..=100]`) (`form_boundary_conditions_unicode_length_and_age_limits`).
   - Đặt trực diện `register_short_circuit` (`?`) đối đầu với `register_accumulate` (`Validation`), đồng thời mở rộng ra quy mô lô qua `ingest_forms_strict` (`Traversable` dừng ngay ở đơn hỏng đầu tiên) và `ingest_forms_accumulate` (thu thập mọi lỗi gắn nhãn `Đơn #N:`) (`monad_reports_only_first_error`, `valid_order_passes_both_strategies`, `batch_ingest_strict_vs_accumulate_contrast`).
   - Hoàn thiện đường ống đơn hàng tuần tự `parse_order_id -> lookup_price -> apply_tax` chống tràn số (`apply_tax_checked_arithmetic_prevents_overflow`), kết hợp `Option::transpose()` trong `price_order_with_discount` (`traversable_transpose_option_result_both_directions`) và chuỗi dự phòng `resolve_port_chain` (`alternative_lazy_fallback_resolves_priority_and_invalid_env`), cùng các bài kiểm chứng bố cục NPO và kích thước `ZST` (`as_ref_and_as_deref_avoid_moving_option_string`, `npo_and_option_stack_layout_sizes`, `zero_cost_kleisli_closure_stack_footprint`).

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục nhanh |
|---|---|---|---|
| **E0308** | `expected 'Option<u32>', found 'Option<Option<u32>>'` | Dùng `map` ở chỗ cần `and_then`: closure trả về một ngữ cảnh `Option`/`Result` mới nên hai tầng vỏ lồng vào nhau. | Đổi `.map(f)` thành `.and_then(f)`, hoặc giữ `.map(f)` rồi nối tiếp `.flatten()`. |
| **E0382** | `use of moved value: 'name'` sau `name.map(...)` | `Option::map(self, ...)` và `Result::map(self, ...)` nhận `self` theo giá trị nên đã di chuyển biến `Option<String>` trước khi bạn dùng lại nó. | Chèn **`.as_ref()`** hoặc **`.as_deref()`** trước `.map(...)` để chỉ mượn giá trị bên trong. |
| **E0277** | `the '?' operator can only be used on 'Option's, not 'Result's` (hoặc chưa cài `From`) | Toán tử `?` trộn lẫn hai đơn nguyên khác nhau (`Option` trong hàm `Result` hoặc ngược lại), hoặc hàm trả `Result<_, E2>` mà chưa cài `From<E1> for E2`. | Dùng `.ok()?` (`Result` → `Option`), `.ok_or_else(...)?` (`Option` → `Result`), hoặc chuyển đổi lỗi bằng `.map_err(...)`. |
| **E0283** | `type annotations needed` tại lời gọi `.collect()` | Trình biên dịch không biết bạn muốn giữ dạng `Vec<Result<T, E>>` hay muốn *Traversable* đảo thành `Result<Vec<T>, E>`. | Ghi rõ kiểu biến nhận (`let parsed: Result<Vec<_>, _> = ...`) hoặc dùng turbofish `.collect::<Result<Vec<_>, _>>()`. |
| **E0599** | `no method named 'flatten' found for enum 'Result<Result<i32, &str>, u16>'` | `Result::flatten` chỉ tồn tại khi kiểu lỗi bên trong và kiểu lỗi bên ngoài **giống hệt nhau**; khác kiểu lỗi thì không thể làm phẳng tự động. | Đồng nhất kiểu lỗi trước qua `.map(\|r\| r.map_err(...))` rồi mới `flatten()`, hoặc dùng `.and_then(...)`. |

### Chẩn đoán Thực tế từ `rustc`: Năm Lỗi Kinh Điển với Functor, Ownership, Traversable & Monad

Đoạn mã cố ý gây lỗi dưới đây hội tụ đồng thời cả năm mã lỗi `E0308`, `E0283`, `E0277`, `E0599` và `E0382`:

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (minh họa trực tiếp 5 lỗi kinh điển):
fn find_age(s: &str) -> Option<u32> {
    s.trim().parse::<u32>().ok()
}

fn broken_map_nested(input: Option<&str>) -> Option<u32> {
    input.map(find_age)
}

fn broken_move_option(name: Option<String>) -> (Option<usize>, Option<String>) {
    let len = name.map(|s| s.len());
    (len, name)
}

fn broken_collect_ambiguous(raw: &[&str]) {
    let parsed = raw.iter().map(|s| s.parse::<i32>()).collect();
    let _ = parsed;
}

fn broken_mix_option_result(raw: &str) -> Option<u32> {
    let n = raw.trim().parse::<u32>()?;
    Some(n)
}

fn broken_result_flatten(r: Result<Result<i32, &'static str>, u16>) -> Result<i32, u16> {
    r.flatten()
}
```

Đầu ra chẩn đoán thực tế từ `rustc` (Rust 2024):

```text
error[E0308]: mismatched types
 --> src/main.rs:6:5
  |
5 | fn broken_map_nested(input: Option<&str>) -> Option<u32> {
  |                                              ----------- expected `Option<u32>` because of return type
6 |     input.map(find_age)
  |     ^^^^^^^^^^^^^^^^^^^ expected `Option<u32>`, found `Option<Option<u32>>`
  |
  = note: expected enum `Option<u32>`
             found enum `Option<Option<u32>>`
help: use the `?` operator to extract the `Option<Option<u32>>` value, propagating an `Option::None` value to the caller
  |
6 |     input.map(find_age)?
  |                        +

error[E0283]: type annotations needed
    --> src/main.rs:15:9
     |
  15 |     let parsed = raw.iter().map(|s| s.parse::<i32>()).collect();
     |         ^^^^^^                                        ------- type must be known at this point
     |
     = note: the type must implement `FromIterator<Result<i32, ParseIntError>>`
help: consider giving `parsed` an explicit type
     |
  15 |     let parsed: Vec<_> = raw.iter().map(|s| s.parse::<i32>()).collect();
     |               ++++++++

error[E0277]: the `?` operator can only be used on `Option`s, not `Result`s, in a function that returns `Option`
  --> src/main.rs:20:38
   |
19 | fn broken_mix_option_result(raw: &str) -> Option<u32> {
   | ----------------------------------------------------- this function returns an `Option`
20 |     let n = raw.trim().parse::<u32>()?;
   |                                      ^ use `.ok()?` if you want to discard the `Result<!, ParseIntError>` error information

error[E0599]: no method named `flatten` found for enum `Result<Result<i32, &'static str>, u16>` in the current scope
  --> src/main.rs:25:7
   |
25 |     r.flatten()
   |       ^^^^^^^ `Result<Result<i32, &'static str>, u16>` is not an iterator

error[E0382]: use of moved value: `name`
    --> src/main.rs:11:11
     |
   9 | fn broken_move_option(name: Option<String>) -> (Option<usize>, Option<...
     |                       ---- move occurs because `name` has type `Option<String>`, which does not implement the `Copy` trait
  10 |     let len = name.map(|s| s.len());
     |                    ---------------- `name` moved due to this method call
  11 |     (len, name)
     |           ^^^^ value used here after move
     |
note: `std::option::Option::<T>::map` takes ownership of the receiver `self`, which moves `name`
help: consider calling `.as_ref()` to borrow the value's contents
     |
  10 |     let len = name.as_ref().map(|s| s.len());
     |                   +++++++++
```

Phiên bản đã sửa chuẩn mực Rust 2024 cho cả năm tình huống trên:

```rust
fn find_age(s: &str) -> Option<u32> {
    s.trim().parse::<u32>().ok()
}

fn fixed_map_nested(input: Option<&str>) -> Option<u32> {
    input.and_then(find_age)
}

fn fixed_borrow_option(name: Option<String>) -> (Option<usize>, Option<String>) {
    let len = name.as_deref().map(str::len);
    (len, name)
}

fn fixed_collect_traversable(raw: &[&str]) -> Result<Vec<i32>, std::num::ParseIntError> {
    raw.iter().map(|s| s.parse::<i32>()).collect()
}

fn fixed_mix_option_result(raw: &str) -> Option<u32> {
    raw.trim().parse::<u32>().ok()
}

fn fixed_result_flatten(r: Result<Result<i32, &'static str>, u16>) -> Result<i32, u16> {
    r.and_then(|inner| inner.map_err(|_| 400u16))
}

fn main() {
    assert_eq!(fixed_map_nested(Some(" 28 ")), Some(28));
    assert_eq!(
        fixed_borrow_option(Some("An".into())),
        (Some(2), Some("An".into()))
    );
    assert_eq!(fixed_collect_traversable(&["10", "20"]), Ok(vec![10, 20]));
    assert_eq!(fixed_mix_option_result(" 99 "), Some(99));
    assert_eq!(fixed_result_flatten(Ok(Err("x"))), Err(400));
}
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ
1. **Ba tầng trừu tượng, ba quyết định kiến trúc**: *Functor* (`map`) biến đổi ruột giữ nguyên vỏ; *Applicative* (`zip`, `ap`, `Validation`) kết hợp các nhánh độc lập và tích lũy **tất cả** lỗi; *Monad* (`and_then`, `?`) nối các bước phụ thuộc nhau và ngắn mạch ngay ở lỗi **đầu tiên**.
2. **Quyền sở hữu và chi phí phần cứng trong Rust**: `Option::map(self)` tiêu thụ biến gốc nên phải dùng `.as_ref()` / `.as_deref()` khi cần mượn; *NPO* giữ kích thước `Option<&T>` và `Option<NonZeroU32>` ở `0` byte phụ trội; còn toán tử `?` hạ bậc qua `ControlFlow` thành rẽ nhánh phẳng trên Stack không cấp phát Heap hay *stack unwinding*.
3. **Bifunctor & Cạm bẫy háo hức**: `Result::map_err` chuyển đổi lỗi tầng hạ tầng sang lỗi miền nghiệp vụ tại biên kiến trúc; luôn ưu tiên `.ok_or_else(...)` và `.or_else(...)` để không cấp phát Heap hay thực thi hàm dự phòng trên nhánh thành công.
4. **Traversable là công cụ đắt giá nhất bị bỏ quên**: `.collect::<Result<Vec<_>, _>>()` đảo `Vec<Result<T, E>>` thành `Result<Vec<T>, E>` với cơ chế `try_fold` ngắn mạch tức thì, còn `.transpose()` lật qua lại giữa `Option<Result<T, E>>` và `Result<Option<T>, E>`.
5. **Chưa có `Monad` tổng quát nhưng có HKT mô phỏng & GAT**: Rust thiếu Kiểu bậc cao (*HKT*) nên giữ phương thức cụ thể tối ưu cho từng ngữ cảnh (`and_then`, `flat_map`, `.await`); khi cần trừu tượng chung trên `Option`/`Result`/`Vec`, ta mô phỏng qua kiểu liên kết (`HKT<U>`) hoặc **GAT (`FunctorGat`)**.

> **Còn những cấu trúc nào nữa?** Toàn bộ **24 cấu trúc đại số** trong đặc tả Fantasy Land — bao gồm `ChainRec`, `Comonad`, `Contravariant` và `Profunctor` — được hệ thống hóa kèm luật và mã Rust chạy được tại **[Phụ lục A](./PHU_LUC_A_FANTASY_LAND.md)**. Bước tiếp theo tại **[Chương 20](./chuong_20.md)** sẽ sử dụng trực tiếp nền tảng `Validation` và đại số kiểu này để dựng hệ thống kiểu bọc bất biến và máy trạng thái *Typestate*.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Giữ quyền sở hữu với `.as_deref()`, `and_then` & `flatten`)**:
   Cho tham chiếu `&Option<String>` đại diện cho chuỗi cổng cấu hình thô (ví dụ `Some(" 8080 ".to_string())`). Viết hàm `extract_clean_port(raw_opt: &Option<String>) -> Option<u16>` không di chuyển quyền sở hữu của `raw_opt` (để người gọi vẫn đọc lại được chuỗi gốc sau đó): cắt khoảng trắng, phân tích sang `u16`, từ chối cổng `0` (trả `None`). Đồng thời viết một hàm `extract_via_map_flatten` cho cùng kết quả bằng cách phối hợp `.map(...)` và `.flatten()` để kiểm chứng đẳng thức `bind == map + flatten`.
2. **Bài tập 2 (Trung bình — `Traversable` `collect` + `transpose` & `Bifunctor` `map_err`)**:
   Cho một lát cắt cấu hình dịch vụ `&[(&str, Option<&str>)]`, trong đó mỗi cặp là `(tên_dịch_vụ, cổng_tùy_chọn)`. Định nghĩa kiểu lỗi `enum ConfigParseError { EmptyServiceName, InvalidPort { service: String, raw: String } }` và viết hàm `parse_service_ports(entries: &[(&str, Option<&str>)]) -> Result<BTreeMap<String, Option<u16>>, ConfigParseError>` sao cho: (a) nếu tên dịch vụ rỗng sau khi cắt khoảng trắng thì báo `EmptyServiceName`; (b) nếu cổng là `None` thì giữ `Ok(None)`; (c) nếu cổng là `Some(raw)` mà không phân tích được sang `u16 > 0` thì báo `InvalidPort` (dùng `.map_err()` và `.transpose()?`); (d) dùng một lệnh `.collect()` duy nhất để gom toàn bộ bảng thành `Result<BTreeMap<_, _>, _>`.
3. **Bài tập 3 (Nâng cao — Tích hợp API `ch19`: `Validation::ap`, `ingest_forms_accumulate`, `price_order_with_discount` & `resolve_port_chain`)**:
   Tạo một mô-đun `mod intake_audit` tích hợp trực tiếp với ba mô-đun `algebra`, `validation` và `gateway` trong `code/ch19/src/main.rs`:
   - Định nghĩa cấu trúc `RegisteredAccount { user: User, referral_tag: String }` và hàm `validate_account_with_referral(form: &RawForm, referral: &str) -> Validation<RegisteredAccount>` sử dụng `Validation::pure` và `.ap(...)` (hoặc `zip4`) kết hợp các hàm `check_name`, `validate_email`, `check_age` cùng quy tắc mã giới thiệu phải dài tối thiểu 3 ký tự ASCII viết hoa để gom đủ tối đa **4 lỗi** cùng lúc.
   - Viết hàm `run_shift_audit(forms: &[RawForm], env_port: Option<&str>, file_port: Option<&str>, order_code: &str, discount_raw: Option<&str>) -> AuditSummary` gọi `resolve_port_chain`, `ingest_forms_accumulate`, `price_order_with_discount` và `map_and_tag_gat` (GAT `FunctorGat`) rồi trả về kết quả tổng hợp kiểm chứng toàn bộ luồng.

---

### Gợi ý & Lời giải

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Dùng `raw_opt.as_deref()` để thu về `Option<&str>` mà không tiêu thụ `Option<String>`. Nối tiếp `.map(str::trim)` (giá trị trần `&str -> &str`), rồi `.and_then(|s| s.parse::<u16>().ok())`, rồi `.filter(|&p| p > 0)`. Với hàm thứ hai, thay `.and_then(parse_non_zero)` bằng `.map(parse_non_zero).flatten()`.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
fn parse_non_zero_port(s: &str) -> Option<u16> {
    s.trim().parse::<u16>().ok().filter(|&p| p > 0)
}

pub fn extract_clean_port(raw_opt: &Option<String>) -> Option<u16> {
    raw_opt
        .as_deref()
        .map(str::trim)
        .and_then(parse_non_zero_port)
}

#[allow(clippy::map_flatten)]
pub fn extract_via_map_flatten(raw_opt: &Option<String>) -> Option<u16> {
    raw_opt
        .as_deref()
        .map(str::trim)
        .map(parse_non_zero_port)
        .flatten()
}

fn main() {
    let owned = Some("  8080  ".to_string());
    assert_eq!(extract_clean_port(&owned), Some(8080));
    assert_eq!(extract_via_map_flatten(&owned), Some(8080));
    // `owned` vẫn còn nguyên quyền sở hữu nhờ `.as_deref()`!
    assert_eq!(owned.as_deref(), Some("  8080  "));

    assert_eq!(extract_clean_port(&Some("0".to_string())), None);
    assert_eq!(extract_clean_port(&Some("abc".to_string())), None);
    assert_eq!(extract_clean_port(&None), None);
    println!("Kiểm chứng extract_clean_port và map+flatten thành công!");
}
```
</details>

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Bên trong `.iter().map(|&(svc, port_opt)| { ... })`, kiểm tra tên dịch vụ không rỗng trước, sau đó chuyển `port_opt: Option<&str>` thành `Option<Result<u16, ConfigParseError>>` bằng `.map(...)` kèm `.map_err(...)`, gọi `.transpose()?` để lấy `Option<u16>`, rồi trả về `Ok((svc_name, port))` để `.collect::<Result<BTreeMap<_, _>, _>>()` hoàn tất bước Traversable.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigParseError {
    EmptyServiceName,
    InvalidPort { service: String, raw: String },
}

pub fn parse_service_ports(
    entries: &[(&str, Option<&str>)],
) -> Result<BTreeMap<String, Option<u16>>, ConfigParseError> {
    entries
        .iter()
        .map(|&(service, port_opt)| {
            let clean_name = service.trim();
            if clean_name.is_empty() {
                return Err(ConfigParseError::EmptyServiceName);
            }
            let parsed_port = port_opt
                .map(|raw| {
                    let trimmed = raw.trim();
                    trimmed
                        .parse::<u16>()
                        .ok()
                        .filter(|&p| p > 0)
                        .ok_or_else(|| ConfigParseError::InvalidPort {
                            service: clean_name.to_string(),
                            raw: raw.to_string(),
                        })
                })
                .transpose()?;
            Ok((clean_name.to_string(), parsed_port))
        })
        .collect()
}

fn main() {
    let valid_entries = [
        ("api", Some(" 8080 ")),
        ("worker", None),
        ("metrics", Some("9090")),
    ];
    let table = parse_service_ports(&valid_entries).unwrap();
    assert_eq!(table.get("api"), Some(&Some(8080)));
    assert_eq!(table.get("worker"), Some(&None));
    assert_eq!(table.get("metrics"), Some(&Some(9090)));

    let invalid_port = [("api", Some("0")), ("worker", None)];
    assert_eq!(
        parse_service_ports(&invalid_port),
        Err(ConfigParseError::InvalidPort {
            service: "api".to_string(),
            raw: "0".to_string(),
        })
    );
    assert_eq!(
        parse_service_ports(&[("  ", None)]),
        Err(ConfigParseError::EmptyServiceName)
    );
    println!("Kiểm chứng Traversable + transpose trên BTreeMap thành công!");
}
```
</details>

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Trong `mod intake_audit`, dùng `use super::algebra::map_and_tag_gat;`, `use super::gateway::{...};`, và `use super::validation::{Validation, zip4};`. Với `validate_account_with_referral`, chuyển từng kết quả kiểm tra sang `Validation::from_result`, gom cả 4 trường bằng `zip4(...)` (hoặc `Validation::pure(curry_ctor).ap(...)`), rồi `fmap` thành `RegisteredAccount`. Cuối cùng gọi `resolve_port_chain`, `ingest_forms_accumulate`, `price_order_with_discount` và `map_and_tag_gat` trong `run_shift_audit`.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
mod intake_audit {
    use super::algebra::map_and_tag_gat;
    use super::gateway::{
        GatewayError, RawForm, RuntimeConfig, User, check_age, check_name,
        ingest_forms_accumulate, price_order_with_discount, resolve_port_chain, validate_email,
    };
    use super::validation::{Validation, zip4};

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct RegisteredAccount {
        pub user: User,
        pub referral_tag: String,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct AuditSummary {
        pub config: Result<RuntimeConfig, GatewayError>,
        pub batch_validation: Validation<Vec<User>>,
        pub order_total: Result<u64, GatewayError>,
        pub tagged_batch_size: Option<String>,
    }

    pub fn check_referral(raw: &str) -> Result<String, String> {
        let s = raw.trim();
        if s.len() < 3 || !s.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit()) {
            Err(format!("Mã giới thiệu {s:?} phải có >= 3 ký tự ASCII in hoa/số"))
        } else {
            Ok(s.to_string())
        }
    }

    pub fn validate_account_with_referral(
        form: &RawForm,
        referral: &str,
    ) -> Validation<RegisteredAccount> {
        let v_name = Validation::from_result(check_name(&form.name));
        let v_email = Validation::from_result(validate_email(&form.email));
        let v_age = Validation::from_result(check_age(&form.age));
        let v_ref = Validation::from_result(check_referral(referral));

        zip4(v_name, v_email, v_age, v_ref).fmap(|(name, email, age, referral_tag)| {
            RegisteredAccount {
                user: User { name, email, age },
                referral_tag,
            }
        })
    }

    pub fn run_shift_audit(
        forms: &[RawForm],
        env_port: Option<&str>,
        file_port: Option<&str>,
        order_code: &str,
        discount_raw: Option<&str>,
    ) -> AuditSummary {
        let config = resolve_port_chain(env_port, file_port, 3000);
        let batch_validation = ingest_forms_accumulate(forms);
        let order_total = price_order_with_discount(order_code, discount_raw);
        let tagged_batch_size = map_and_tag_gat(Some(forms.len() as i32));

        AuditSummary {
            config,
            batch_validation,
            order_total,
            tagged_batch_size,
        }
    }
}

fn main() {
    let bad_form = RawForm {
        name: "An".into(),
        email: "sai-dinh-dang".into(),
        age: "12".into(),
    };
    let acc_err = intake_audit::validate_account_with_referral(&bad_form, "ab");
    assert!(!acc_err.is_valid());
    assert_eq!(acc_err.errors().len(), 4);

    let good_form = RawForm {
        name: "Trần Minh Khoa".into(),
        email: "Khoa.Tran@Rust.VN".into(),
        age: "25".into(),
    };
    let acc_ok = intake_audit::validate_account_with_referral(&good_form, "VIP2026");
    assert!(acc_ok.is_valid());

    let summary = intake_audit::run_shift_audit(
        &[bad_form, good_form],
        None,
        Some("8080"),
        "ORD-8891",
        Some("25000"),
    );
    assert_eq!(
        summary.config,
        Ok(RuntimeConfig {
            port: 8080,
            source: "config_file"
        })
    );
    assert_eq!(summary.batch_validation.errors().len(), 3);
    assert_eq!(summary.order_total, Ok(250_000));
    assert_eq!(summary.tagged_batch_size, Some("#2".to_string()));
    println!("AuditSummary tích hợp đầy đủ API ch19 thành công!");
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Scott Wlaschin — *Domain Modeling Made Functional* (Pragmatic Bookshelf, 2018): thiết kế kiểu đại số và Typestate.
2. Bartosz Milewski — *Category Theory for Programmers* (Blurb, 2018): Semigroup, Monoid, Functor, Applicative & Monad.
3. Philip Wadler — *Monads for Functional Programming* (Springer LNCS 925, 1995) & Will Crichton — *Type-Level State Machines in Rust*.
