# Chương 10: Kiểu liệt kê, Option và So khớp mẫu (Enums, Option, and Pattern Matching)

## Giới thiệu & Mục tiêu học tập

Năm 1965, khi thiết kế hệ thống kiểu hướng đối tượng cho ngôn ngữ ALGOL W, nhà khoa học máy tính Sir Tony Hoare đã thêm giá trị con trỏ rỗng (`null` reference) vào ngôn ngữ chỉ vì cài đặt nó quá dễ dàng. Hơn bốn thập kỷ sau, tại hội nghị QCon London năm 2009, chính ông đã gọi phát minh đó là *"sai lầm tỷ đô"* (*The Billion-Dollar Mistake*) vì nó tạo ra vô số lỗ hổng bảo mật, lỗi giải tham chiếu con trỏ rỗng (*null pointer dereference*) và sập dịch vụ trên hàng tỷ dòng mã C, C++, Java hay Python. Điểm nguy hiểm của `null` nằm ở chỗ hệ thống kiểu cho phép một giá trị rỗng giả danh thành mọi kiểu tham chiếu bình thường, khiến trình biên dịch im lặng cho phép gọi hàm lên vùng nhớ không tồn tại.

Trong kỹ nghệ phần mềm thực tế, hai lớp lỗi anh em song sinh với `null` còn gây thiệt hại nặng nề không kém. Thứ nhất là **giá trị canh gác mập mờ (*sentinel values*)**: những hàm C truyền thống trả về `-1`, `0` hoặc chuỗi rỗng khi thất bại nhưng kiểu trả về vẫn là số nguyên trần `int`, buộc người gọi phải tự nhớ kiểm tra bằng kỷ luật cá nhân; chỉ cần quên một câu lệnh `if`, con số `-1` lập tức trôi thẳng vào phép truy cập chỉ mục mảng hoặc phép tính tiền tệ. Thứ hai là **súp cờ boolean (*boolean blindness*)**: thay vì mô tả một đơn hàng đang ở đúng một pha duy nhất, nhiều hệ thống dùng bốn biến `is_paid: bool`, `is_packing: bool`, `is_shipped: bool`, `is_cancelled: bool` cùng một chuỗi `tracking_code` có thể rỗng. Cấu trúc tích đó sinh ra hàng chục tổ hợp vô nghĩa như "đã hủy nhưng vẫn đang giao hàng" hay "đã thanh toán nhưng chưa có phương thức thanh toán", đồng thời câu lệnh `switch` trong C/C++ lại cho phép trôi nhánh (*implicit fallthrough*) và không bắt buộc xử lý đủ mọi nhánh khi hệ thống mở rộng thêm trạng thái mới.

Kết hợp mô hình bộ nhớ từ [Chương 03](./chuong_03.md) và [Chương 05](./chuong_05.md), hệ thống quyền sở hữu và vay mượn từ [Chương 06](./chuong_06.md) và [Chương 07](./chuong_07.md), cùng phép ghép kiểu tích `struct` ở [Chương 09](./chuong_09.md), chương này trang bị cho bạn ba mảnh ghép mang tính nền tảng của Rust 2024: **Kiểu liệt kê đại số (`enum`)**, kiểu tùy chọn **`Option<T>`**, và cơ chế **So khớp mẫu (`match`, `if let`, `while let`, `let ... else`)**. Bạn sẽ nhìn thấy chính xác cách phần cứng biểu diễn thẻ định danh, vùng chứa dữ liệu dùng chung, cách trình biên dịch ép không gian trạng thái trùng khít với nghiệp vụ thực tế, và cách tối ưu hóa khe trống (*Niche Optimization* / *NPO*) nén `Option<&T>` xuống đúng một con trỏ máy không tốn thêm một bit phụ trội nào.

Mục tiêu học tập của chương này:
- Thiết kế kiểu tổng bằng `enum` mang dữ liệu để loại bỏ trạng thái nghiệp vụ bất hợp lệ.
- Phân tích bố cục thẻ định danh, phần đệm, khe trống và tối ưu con trỏ rỗng NPO.
- Thay thế con trỏ rỗng bằng `Option` và xử lý an toàn qua `unwrap_or`, `map`, `take`.
- Làm chủ so khớp mẫu vét cạn `match` với khoảng giá trị, mẫu gộp, ràng buộc và guard.
- Áp dụng *match ergonomics*, mẫu phản bác và `if let`, `while let`, `let else` để làm phẳng mã.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Hãy hình dung toàn bộ quy trình vận hành một **trạm phân phối điện và bưu phẩm thông minh**, nơi ba khái niệm cốt lõi của chương ánh xạ trực tiếp sang ba vật thể quen thuộc trong đời sống hằng ngày:

```text
┌───────────────────────────────────────────────────────────────────────────────────┐
│                  HÌNH TƯỢNG ĐỜI SỐNG VỀ ENUM, OPTION<T> VÀ MATCH                  │
├───────────────────────────────────────────────────────────────────────────────────┤
│   Ổ CẮM ĐIỆN ĐA NĂNG     │   BƯU KIỆN BÍ MẬT NIÊM PHONG  │  TRẠM PHÂN LOẠI THƯ    │
│      (Rust `enum`)       │         (`Option<T>`)         │        (`match`)       │
│                          │                               │                        │
│ - Hoặc phích 2 chấu tròn │ - Cầm hộp từ bên ngoài không  │ - Có 5 sọt thư cố định │
│ - Hoặc phích 3 chấu dẹt  │   nhìn xuyên vào được ruột    │   ứng với từng trạng   │
│ - Hoặc cáp USB-C 5V      │ - Chỉ có đúng 2 khả năng thật │   thái đơn hàng        │
│ - Tại một thời điểm chỉ  │   + Some(quà): mở ra mới dùng │ - Quy tắc Vét cạn:     │
│   cắm ĐÚNG MỘT chuẩn     │   + None: hộp trống hoàn toàn │   KHÔNG ĐƯỢC bỏ rơi lá │
│ - Không bao giờ tồn tại  │ - Cấm tuyệt đối giả vờ lấy    │   thư nào trên sàn     │
│   trạng thái nửa nọ nửa  │   món đồ khi chưa mở hộp      │ - Thêm quận mới -> bắt │
│   kia gây chập cháy      │ - Hộp rỗng NPO không tốn thêm │   buộc đặt thêm sọt!   │
└──────────────────────────┴───────────────────────────────┴────────────────────────┘
```

- **Ổ cắm điện đa năng giống `enum` mang dữ liệu (Kiểu Tổng)**: Một bộ nguồn đa chuẩn trên bàn làm việc có thể chấp nhận phích cắm hai chấu tròn (chỉ mang thông số điện áp), phích ba chấu công nghiệp (mang thêm dây tiếp địa bảo vệ), hoặc đầu nối USB-C thông minh (mang cả dữ liệu thương lượng công suất). Tại một thời điểm vật lý bất kỳ, khe cắm chỉ chứa **duy nhất một loại đầu nối** kèm đúng bộ thông số đi cùng loại đó. Bạn không bao giờ rơi vào tình huống vô lý như "đầu cắm là USB-C nhưng lại mang dây tiếp địa của phích ba chấu" bởi cấu trúc vật lý của ổ cắm đã loại trừ hoàn toàn tổ hợp lai tạp ấy.
- **Bưu kiện niêm phong giống `Option<T>`**: Khi bạn nhận một hộp hàng từ shipper, bản thân chiếc hộp chưa phải là chiếc đồng hồ hay cuốn sách đặt bên trong. Bạn không thể đeo chiếc hộp bìa các-tông lên tay để xem giờ, cũng như trình biên dịch Rust không bao giờ cho phép bạn dùng `Option<u64>` để thực hiện phép cộng với `u64`. Chỉ có đúng hai thực tại vật lý khi bạn rạch băng keo mở nắp hộp: hoặc là **`Some(món_hàng)`** chứa dữ liệu hợp lệ, hoặc là **`None`** tức chiếc hộp trống rỗng. Thú vị hơn ở tầng phần cứng: nếu vật cần gửi là một chiếc thẻ từ có mã số chuẩn không bao giờ mang mã `0000`, trạm bưu chính thậm chí không cần dán thêm tờ giấy ghi chú "có hàng hay rỗng" bên ngoài — chính mã `0000` đóng vai trò tín hiệu `None`, giúp tiết kiệm hoàn toàn nhãn phụ!
- **Trạm phân loại thư giống lệnh `match` bắt buộc vét cạn**: Người nhân viên đứng trước dàn sọt thư được đánh nhãn theo từng vùng bưu chính. Với mỗi phong bì cầm trên tay, quy định sắt của trạm là **mọi lá thư đều phải rơi vào một chiếc sọt xác định trước khi hết ca**. Không có lá thư nào được phép nằm vương vãi trên mặt đất, và không có chuyện lá thư rơi qua sọt Quận 1 rồi lại tự động lọt tiếp xuống sọt Quận 2 như cơ chế rơi nhánh của `switch` trong C. Nếu ngày mai thành phố mở thêm một quận mới (`enum` thêm biến thể mới), hệ thống kiểm tra lập tức chặn cửa cho đến khi bạn kê thêm đúng chiếc sọt tương ứng hoặc đặt rõ chiếc sọt gom chung (`_`).

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Kiểu Tổng (*Sum Type*), Đại số Kiểu Dữ liệu & "Biến Trạng thái Sai Thành Không Biểu Diễn Được"

Trong lý thuyết kiểu dữ liệu đại số (*Algebraic Data Types — ADT*, xem thêm [GLOSSARY.md](./GLOSSARY.md)), sự đối xứng giữa `struct` ở [Chương 09](./chuong_09.md) và `enum` ở chương này đến từ chính hai phép toán cộng và nhân trên số lượng trạng thái mà một kiểu dữ liệu có thể mang:

- **`struct` là Kiểu Tích (*Product Type*)**: Một `struct` ghép nhiều trường tồn tại **đồng thời** cùng một lúc (*A VÀ B VÀ C*). Do đó, tổng số trạng thái hợp lệ bằng **tích** số trạng thái của từng trường thành phần: $\lvert A \times B \rvert = \lvert A \rvert \cdot \lvert B \rvert$. Một bản ghi chứa một biến `bool` (`2` trạng thái) và một biến `u8` (`256` trạng thái) sinh ra đúng `2 * 256 = 512` giá trị khác nhau.
- **`enum` là Kiểu Tổng (*Sum Type*)**: Một `enum` biểu diễn các phương án **loại trừ lẫn nhau** (*hoặc A HOẶC B HOẶC C*). Tại một thời điểm bất kỳ, biến chỉ mang đúng một biến thể (*variant*). Vì vậy, tổng số trạng thái của kiểu bằng **tổng** số trạng thái của các biến thể cộng lại: $\lvert A + B + C \rvert = \lvert A \rvert + \lvert B \rvert + \lvert C \rvert$. Ví dụ, `Option<bool>` có đúng `1` (cho `None`) `+ 2` (cho `Some(true)` và `Some(false)`) `= 3` trạng thái, ít hơn một trạng thái so với cặp tích `(bool, bool)` (`2 * 2 = 4`) vì khi cờ hiện diện mang giá trị `false` thì giá trị `bool` đi kèm ở kiểu tích vẫn tạo thành hai bản sao dư thừa `(false, false)` và `(false, true)`.

Nhận thức về phép cộng và phép nhân này không phải lý thuyết suông mà là công cụ thiết kế kiến trúc bậc nhất của Rust. Hãy quan sát bài toán quản lý vòng đời đơn hàng trong crate `ch10`. Nếu thiết kế theo thói quen cũ dùng kiểu tích `struct` phẳng:

```rust
struct LegacyOrder {
    is_paid: bool,
    is_packing: bool,
    is_in_transit: bool,
    is_delivered: bool,
    is_cancelled: bool,
    warehouse: Option<String>,
    tracking_code: Option<String>,
    cancel_reason: Option<String>,
}
```

Đếm thử không gian trạng thái của `LegacyOrder`: chỉ riêng `5` cờ boolean đã tạo ra $2^5 = 32$ tổ hợp, nhân thêm `8` tổ hợp tồn tại/vắng mặt của `3` trường `Option` thành `256` cấu hình kết cấu khác nhau, trong khi nghiệp vụ thực tế chỉ tồn tại **5 pha hợp lệ**! Không có gì ngăn một đoạn mã bất cẩn đặt `is_paid = false` nhưng `is_delivered = true`, hoặc quên xóa `tracking_code` khi đơn hàng chuyển sang `is_cancelled = true`. Toàn bộ đội ngũ lập trình viên buộc phải rải hàng chục câu lệnh `if` kiểm tra tính nhất quán ở khắp nơi trong dự án, nhưng chỉ cần sót một hàm kiểm tra thì dữ liệu bẩn lập tức đi vào cơ sở dữ liệu.

Khi chuyển sang mô hình Kiểu Tổng `OrderStatus` bằng `enum`:

- Nhánh `AwaitingPayment { amount_vnd, channel }` chỉ chứa số tiền và kênh thanh toán; mã vận đơn hay kho đóng gói **không hề tồn tại về mặt cú pháp** trong nhánh này.
- Nhánh `Packing { warehouse, tier }` chỉ mang tên kho và hạng giao hàng; không ai có thể đọc nhầm điểm đánh giá sao khi hàng còn chưa xuất kho.
- Nhánh `InTransit { tracking_code, driver_name, eta_hours }` gắn chặt bộ ba thông tin vận tải với nhau.
- Nhánh `Delivered { recipient, received_at, rating }` chỉ cho phép `rating: Option<u8>` xuất hiện sau khi khách đã nhận hàng.
- Nhánh `Cancelled(CancelReason)` cô lập hoàn toàn lý do hủy khỏi mọi dữ liệu giao nhận khác.

Ba dạng cú pháp khai báo biến thể bên trong một `enum` phản chiếu trực tiếp ba dạng `struct` bạn đã học ở [Chương 09](./chuong_09.md):

1. **Biến thể Đơn vị (*Unit-like Variant*)**: Ví dụ `ShippingTier::Standard`, `CancelReason::CustomerChangedMind`. Không mang bất kỳ trường dữ liệu phụ nào đi kèm. Những `enum` chỉ gồm toàn biến thể đơn vị thường được gọi là *C-like enum* vì chúng tương đồng về vai trò liệt kê hằng số với `enum` của ngôn ngữ C, nhưng an toàn hơn hẳn do **không tự động ép kiểu ngầm sang số nguyên** (`ShippingTier::Standard + 1` là lỗi biên dịch `E0369` trong Rust).
2. **Biến thể Tuple (*Tuple Variant*)**: Ví dụ `PaymentChannel::BankTransfer(String)` hay `OrderStatus::Cancelled(CancelReason)`. Mỗi tên biến thể thực chất còn đóng vai trò một hàm khởi tạo (*constructor function*), nên bạn có thể truyền nó như một hàm bậc nhất vào `.map(...)` ở [Chương 16](./chuong_16.md).
3. **Biến thể Struct (*Struct Variant*)**: Ví dụ `OrderStatus::InTransit { tracking_code: String, driver_name: String, eta_hours: u8 }`. Gắn tên rõ ràng cho từng trường giúp tránh nhầm lẫn thứ tự tham số khi biến thể mang từ hai trường trở lên, đặc biệt khi hai trường có cùng kiểu dữ liệu như `String`.

Giống hệt `struct`, một `enum` hoàn toàn có thể sở hữu một hoặc nhiều khối **`impl`** để đóng gói phương thức `&self`, `&mut self`, `self` và các hàm liên kết như `OrderStatus::new_order(...)`. Điểm khác biệt duy nhất về phạm vi hiển thị nằm ở tính công khai (*visibility*): chỉ cần gắn `pub enum OrderStatus`, toàn bộ các biến thể và mọi trường bên trong các biến thể của `enum` đó **đều tự động mang tính công khai** cùng với `enum`. Đó là lý do `OrderStatus::new_order` bảo vệ bất biến `amount_vnd > 0` ở cổng vào thông thường, đồng thời hàm `apply` vẫn kiểm tra phòng thủ phòng trường hợp bên gọi tự tạo trực tiếp `OrderStatus::AwaitingPayment { .. }`. Khi cần áp đặt bất biến tuyệt đối ở mức kiểu mà không ai bên ngoài có thể vượt qua, ta sẽ bọc `enum` bên trong một `struct` có trường riêng tư như sẽ đào sâu thêm ở [Chương 20](./chuong_20.md).

Một lưu ý kiến trúc quan trọng khác là **Kiểu Đệ quy (*Recursive Enum*)**: giả sử bạn muốn biểu diễn cây biểu thức hoặc danh sách liên kết bằng `enum Node { Cons(i32, Node), Nil }`. Trình biên dịch sẽ từ chối ngay bằng mã lỗi **`E0072: recursive type 'Node' has infinite size`** vì để tính kích thước `Node` đặt trên Stack, Rust phải biết trước một số byte hữu hạn lúc biên dịch, nhưng `Node` chứa chính `Node` lại tạo thành vòng lặp kích thước vô hạn ($\text{size}(\text{Node}) = 4 + \text{size}(\text{Node}) = \infty$). Giải pháp chuẩn trong Rust là cắt vòng lặp kích thước bằng con trỏ Heap cố định kích thước như `Box<Node>` (`enum Node { Cons(i32, Box<Node>), Nil }`), như bạn sẽ thực hành trực tiếp ở [Chương 27](./chuong_27.md).

---

### 2. Bố cục Bộ nhớ Phần cứng: *Discriminant (Tag)*, *Payload Union*, *Alignment* & *Niche / NPO*

Một hiểu lầm phổ biến ở người mới chuyển từ Java hay Python sang Rust là nghĩ rằng biến thể chứa nhiều trường của `enum` đòi hỏi cấp phát riêng một đối tượng trên Heap kèm con trỏ kiểu động. Trên thực tế, tương tự `struct`, một biến `enum` được đặt **phẳng hoàn toàn tại nơi khai báo** (trên Stack nếu là biến cục bộ, hoặc nhúng trực tiếp bên trong `Vec` / `struct` cha) và **không tự phát sinh thêm bất kỳ lần cấp phát Heap nào**.

Ở mức độ bit và byte, một `enum` tiêu chuẩn hoạt động như một **Tagged Union** (hợp nhất có thẻ gắn nhãn) gồm hai phần:

1. **Thẻ định danh (*Discriminant / Tag*)**: Một số nguyên nhỏ (thường `1` byte nếu số biến thể $\le 256$) cho biết biến đang thực sự chứa biến thể nào (ví dụ `0` là biến thể đầu, `1` là biến thể thứ hai).
2. **Vùng chứa dữ liệu dùng chung (*Payload Union*)**: Trình biên dịch đo kích thước của tất cả các biến thể, lấy **kích thước lớn nhất** (`max`) và đặt một vùng nhớ dùng chung đủ rộng để chứa biến thể lớn nhất đó, cộng thêm phần đệm căn chỉnh (*alignment padding*) sao cho tổng kích thước là bội số của độ căn chỉnh lớn nhất trong các trường.

Thế nhưng Rust còn tiến xa hơn C/C++ `union` một bước đột phá nhờ cơ chế **Tối ưu hóa Khe trống (*Niche Optimization*)** mà trường hợp đặc biệt nổi tiếng nhất là **Tối ưu hóa Con trỏ Rỗng (*Null Pointer Optimization — NPO*)**.

Một **khe trống (*niche*)** là một hoặc nhiều mẫu bit hợp lệ về mặt độ rộng byte nhưng **bất hợp pháp về mặt ngữ nghĩa của kiểu dữ liệu đó**. Chẳng hạn:
- Một con trỏ tham chiếu `&T` hay `Box<T>` trên kiến trúc `64-bit` chiếm `8` byte, nhưng hệ thống kiểu Rust cam kết tham chiếu hợp lệ **không bao giờ mang địa chỉ `0x0000_0000_0000_0000` (`NULL`)**. Như vậy, `0x0` là một khe trống sẵn có miễn phí!
- Một giá trị `std::num::NonZeroU64` cũng rộng `8` byte nhưng cấm giá trị `0`, nên toàn bộ mẫu bit `0` là một khe trống hoàn hảo.
- Một biến `bool` chiếm `1` byte (`8` bit = `256` tổ hợp bit), nhưng chỉ dùng hai giá trị `0x00` (`false`) và `0x01` (`true`); toàn bộ `254` giá trị từ `2` đến `255` đều là khe trống!
- Kiểu `ShippingTier` có `3` biến thể (`0`, `1`, `2`), chiếm `1` byte, để trống tới `253` mẫu bit (`3..=255`).
- Thậm chí kiểu `String` (`24` byte: `ptr | len | cap`) bên trong nắm một con trỏ `NonNull<u8>` không bao giờ bằng `0x0`, nên chính `String` cũng sở hữu khe trống!

Khi bạn bọc những kiểu có sẵn khe trống vào `Option<T>`, trình biên dịch `#[repr(Rust)]` **không sinh ra thêm byte thẻ tag nào**. Thay vào đó, `rustc` nhét trạng thái `None` vào đúng mẫu bit bất hợp pháp kia! Hãy quan sát sơ đồ bố cục từng byte dưới đây (đã kiểm chứng thực tế bằng `inspect_enum_layouts()` trong `code/ch10/src/main.rs` trên nền tảng `64-bit`):

```text
BỐ CỤC BỘ NHỚ ENUM & TỐI ƯU HÓA KHE TRỐNG (NICHE / NPO) TRÊN KIẾN TRÚC 64-BIT

1. Kiểu KHÔNG có khe trống: Option<u64> -> 16 byte (tốn gấp đôi bộ nhớ!)
   Vì mọi mẫu bit từ 0..=2^64-1 đều là giá trị u64 hợp lệ -> BẮT BUỘC thêm tag + padding!

   Offset:  0  1  2  3  4  5  6  7 | 8  9 10 11 12 13 14 15
          ┌───┬───────────────────┬───────────────────────┐
   Byte:  │tag│ 7 byte padding    │     payload: u64      │  tag=0: None
          └───┴───────────────────┴───────────────────────┘  tag=1: Some(u64)

2. Kiểu CÓ khe trống địa chỉ 0x0: Option<&OrderStatus> -> ĐÚNG 8 byte (NPO 100%!)
   (Và Option<NonZeroU64> -> 8 byte; Option<String> -> 24 byte dùng khe trống NonNull!)

   Offset:  0  1  2  3  4  5  6  7
          ┌───────────────────────┐
   Byte:  │  8 byte ptr / value   │  0x0000_0000_0000_0000 -> None
          └───────────────────────┘  mọi địa chỉ khác 0x0   -> Some(&OrderStatus)

3. Kiểu liệt kê ít trạng thái: Option<ShippingTier> -> ĐÚNG 1 byte!
   (Tương tự Option<bool> = 1 byte, thậm chí Option<Option<bool>> vẫn chỉ 1 byte!)

   Offset:  0
          ┌───┐  0 -> Some(Standard) | 1 -> Some(Express) | 2 -> Some(SameDay)
   Byte:  │tag│  3 -> None (mượn trực tiếp khe trống của byte enum!)
          └───┘

4. Enum đa nhánh lớn: OrderStatus -> 64 byte (align = 8 byte, đặt phẳng tại chỗ)
   Payload lớn nhất nằm ở Delivered (2 String = 48B + Option<u8> 2B + pad = 56B)
   hoặc AwaitingPayment (u64 8B + PaymentChannel 48B = 56B), cộng tag/alignment -> 64B.
```

Hai hệ quả kỹ thuật cực kỳ quan trọng rút ra từ sơ đồ trên:

- **Chi phí bằng không cho con trỏ tùy chọn (*Zero-Overhead Option Pointers*)**: Trong C, người ta chấp nhận đánh đổi sự nguy hiểm của con trỏ `NULL` để chỉ tốn `8` byte cho một con trỏ có thể vắng mặt. Trong Rust, `Option<&T>`, `Option<Box<T>>` và `Option<NonZeroU64>` **cũng chỉ tốn đúng `8` byte**, đồng thời đạt mã máy kiểm tra `if ptr == 0` giống hệt C nhưng an toàn tuyệt đối ngay ở khâu biên dịch!
- **Tác động tới hiệu năng Cache & Kích thước Enum**: Vì kích thước một `enum` bị kéo lên theo nhánh **lớn nhất** trong nó, nếu một biến thể ít dùng lại nhồi trực tiếp một mảng lớn `[u8; 4096]` hoặc một cấu trúc đồ sộ `512` byte, thì **mọi biến thể nhẹ khác** trong cùng `enum` (kể cả biến thể đơn vị không chứa dữ liệu) đều phải cõng nguyên `4096` byte bộ nhớ trên Stack và làm phình toàn bộ mảng `Vec<MyEnum>`! Trong thực tế tối ưu bộ nhớ (đặc biệt được kiểm tra bởi lint `clippy::large_enum_variant`), nếu một nhánh hiếm gặp có kích thước phình to bất thường so với phần còn lại, kỹ thuật chuẩn là đẩy dữ liệu nhánh đó lên Heap qua `Box<LargePayload>` (`8` byte) để giữ phần thân `enum` gọn nhẹ vừa khít đường truyền Cache `64` byte.
- **Thuộc tính biểu diễn `#[repr(...)]`**: Mặc định `#[repr(Rust)]` toàn quyền chọn kích thước thẻ tag tối ưu nhất và tự do sắp xếp khe trống, đồng thời có thể áp dụng *niche folding* nhiều lớp (như `Option<Option<bool>>` vẫn chỉ `1` byte vì `bool` có tận `254` khe trống để đánh dấu cả lớp `None` ngoài lẫn `Some(None)` bên trong!). Chỉ khi giao tiếp FFI với C hoặc ánh xạ phần cứng ([Chương 39](./chuong_39.md)), bạn mới khóa cứng kích thước tag bằng `#[repr(u8)]`, `#[repr(u32)]` hoặc `#[repr(C)]`, chấp nhận đánh đổi mất quyền tự tối ưu khe trống liên phiên bản.

<details>
<summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Trên hệ thống `64-bit`, hãy dự đoán giá trị `std::mem::size_of` cho từng kiểu sau đây và giải thích rõ liệu tối ưu hóa khe trống (*Niche Optimization*) có được kích hoạt hay không:

1. `Option<u32>`
2. `Option<std::num::NonZeroU32>`
3. `Option<Option<ShippingTier>>` (với `ShippingTier` có 3 biến thể)
4. `enum Event { Ping, Payload([u8; 32]), Tag(u64) }` (chế độ `#[repr(Rust)]` mặc định)

- **Phân tích**:
  1. **`Option<u32>` có kích thước `8` byte** (không có khe trống). Kiểu `u32` dùng trọn cả $2^{32}$ mẫu bit nên `Option<u32>` buộc phải thêm thẻ tag (`1` byte thực dùng) cùng `3` byte đệm căn chỉnh `4`-byte để giữ `align = 4`, tổng cộng `8` byte.
  2. **`Option<NonZeroU32>` có kích thước đúng `4` byte** (kích hoạt niche `0`). Giá trị `0` bị cấm đối với `NonZeroU32`, nên trình biên dịch dùng ngay `0x0000_0000` biểu diễn `None`, tiết kiệm `50%` bộ nhớ so với `Option<u32>`.
  3. **`Option<Option<ShippingTier>>` có kích thước đúng `1` byte**! Kiểu `ShippingTier` chỉ dùng `3` giá trị (`0`, `1`, `2`) trong một byte có `256` khả năng, nên giá trị `3` dùng làm `Some(None)` và giá trị `4` dùng làm `None` ngoài cùng (hay ngược lại theo thứ tự nội bộ của `rustc`), vẫn vừa vặn trong `1` byte duy nhất.
  4. **`Event` có kích thước `40` byte** (`align = 8` byte do `u64` đòi `align = 8`). Nhánh lớn nhất là `Payload([u8; 32])` (`32` byte), cộng tối thiểu `1` byte thẻ tag để phân biệt `Ping`, `Payload` và `Tag`, thành `33` byte, làm tròn lên bội số gần nhất của `align = 8` là **`40` byte** (chứa `7` byte đệm). Không nhánh nào mang khe trống chia sẻ phù hợp cho cả 3 biến thể một cách an toàn hơn cách dùng tag riêng.
</details>

---

### 3. Xóa sổ "Sai lầm Tỷ đô": `Option<T>`, Tránh `.unwrap()` & Bộ Công cụ Biến đổi

Trở lại gốc rễ của Sai lầm Tỷ đô: vì sao `null` lại gây họa ở cấp độ công nghiệp dù ngôn ngữ nào cũng khuyên lập trình viên "hãy nhớ kiểm tra `if (x != null)`"? Câu trả lời nằm ở tính đối xứng thông tin giữa **kiểu dữ liệu** và **chữ ký hàm**. Trong Java hay Go (`*Order`), con trỏ mang cùng một kiểu dù nó đang trỏ tới một đơn hàng hợp lệ hay đang mang giá trị rỗng `null`/`nil`. Một hàm viết năm 2022 luôn trả về dữ liệu khác rỗng nên mọi chỗ gọi đều bỏ qua bước kiểm tra; đến năm 2025, một nhánh mới được thêm vào trả về `null` trong ca hiếm gặp — chương trình vẫn biên dịch xanh mượt mà không có một lời cảnh báo nào, rồi nổ `NullPointerException` lúc nửa đêm trên hệ thống thật.

Rust giải quyết triệt để vấn đề này bằng hai bước khóa chặt:

1. **Không có `null` trong ngôn ngữ an toàn**: Mọi biến kiểu `T` (ví dụ `OrderStatus`, `String`, `&OrderStatus`) luôn được trình biên dịch bảo chứng chứa dữ liệu hợp lệ đã khởi tạo đầy đủ.
2. **Tách biệt kiểu vắng mặt thành `Option<T>`**: Để diễn đạt một giá trị *có thể có hoặc không*, Rust định nghĩa ngay trong prelude chuẩn:
   ```rust
   pub enum Option<T> {
       None,
       Some(T),
   }
   ```
   Vì `Option<u32>` và `u32` là **hai kiểu dữ liệu khác biệt hoàn toàn** trong hệ thống kiểu danh nghĩa, bạn không thể thực hiện phép cộng `safe_divide(20, 4) + 1` (`E0369`) hay truyền `Option<&str>` vào hàm đòi `&str` (`E0308`). Khi bạn thay đổi chữ ký một hàm từ trả về `T` sang `Option<T>`, trình biên dịch tự động đánh dấu **mọi điểm gọi trên toàn dự án** buộc phải mở gói và tính tới phương án `None`.

Tuy nhiên, vẫn tồn tại một "cửa thoát hiểm" nguy hiểm nếu người lập trình lạm dụng: **`.unwrap()`**. Khi gọi `opt.unwrap()`, bạn đang ra lệnh với `rustc`: *"Tôi tự chịu trách nhiệm chắc chắn giá trị này là `Some`; nếu nó là `None`, hãy làm sập luồng hiện tại ngay lập tức bằng `panic!`!"* Nếu `.unwrap()` xuất hiện tràn lan trong mã xử lý đầu vào người dùng hay dữ liệu mạng, bạn đã tự tay dựng lại phiên bản Rust của `NullPointerException` — biến một ngôn ngữ an toàn lúc biên dịch thành "trò chơi cò quay Nga" lúc chạy! Nguyên tắc chuẩn mực của kỹ sư Rust là:
- Chỉ dùng `.unwrap()` trong bài kiểm thử `#[test]`, mã thử nghiệm nhanh, hoặc những nơi toán học chứng minh được không bao giờ là `None` — và ngay cả ở đó, hãy ưu tiên **`.expect("lý do bất biến đúng")`** để khi giả định bị phá vỡ sau này, nhật ký sự cố chỉ đích danh bất biến nào đã gãy (như `code/ch10/src/main.rs` dùng `.expect("ví điện tử hợp lệ")` trên hằng số cứng trong `main`).
- Trong mọi luồng nghiệp vụ thật, hãy dùng **Bộ công cụ mở gói & biến đổi an toàn của `Option<T>`**:

| Nhóm thao tác | Phương thức chuẩn | Hành vi & Trường hợp sử dụng tối ưu |
|---|---|---|
| **Cung cấp giá trị mặc định** | `.unwrap_or(default)` | Trả giá trị bên trong nếu `Some`, ngược lại dùng `default` (**lưu ý**: biểu thức `default` luôn bị tính trước kể cả khi là `Some`!) |
| **Mặc định tính lười biếng** | `.unwrap_or_else(\|\| compute())` | Chỉ gọi hàm `compute()` khi thực sự gặp `None` — **bắt buộc dùng** khi mặc định cần cấp phát `String::from(...)` hoặc truy vấn đắt đỏ |
| **Mặc định kiểu gốc** | `.unwrap_or_default()` | Dùng `T::default()` khi gặp `None` (`0`, `""`, `Vec::new()`, `false`) |
| **Biến đổi giá trị bên trong** | `.map(\|v\| transform(v))` | Giữ `None` nguyên vẹn thành `None`; nếu `Some(v)` thì áp dụng `transform(v)` trả `Some(result)` |
| **Ghép bước có thể thất bại** | `.and_then(\|v\| next_opt(v))` | Nếu `Some(v)` chạy tiếp hàm trả về `Option<U>` mà không tạo thành `Option<Option<U>>` lồng nhau (xem thêm [Chương 19](./chuong_19.md)) |
| **Chuyển mượn không tiêu thụ** | `.as_ref()` / `.as_deref()` | Biến `&Option<String>` thành `Option<&String>` (`.as_ref()`) hoặc `Option<&str>` (`.as_deref()`) — tránh di chuyển `String` ra ngoài! |
| **Rút giá trị từ `&mut Option`** | `.take()` | Lấy giá trị `Some(v)` ra ngoài theo quyền sở hữu và **để lại `None`** vào chỗ cũ — cực kỳ hữu ích khi cần di chuyển dữ liệu ra khỏi `&mut self` (như `PaymentChannel::claim_promo`)! |

Hãy chú ý đặc biệt tới phương thức **`.take()`** và **`.as_deref()`**. Trong `code/ch10/src/main.rs`, khi `PaymentChannel::promo_code(&self)` chỉ cần *đọc* mã giảm giá bên trong `promo_code: Option<String>`, nó viết `promo_code.as_deref()` để trả về `Option<&str>` với `0` byte sao chép Heap. Ngược lại, khi `PaymentChannel::claim_promo(&mut self)` cần *thu hồi một lần duy nhất* chuỗi `String` mã khuyến mãi đó ra khỏi `&mut self` để chống dùng lại hai lần, bạn **không thể** di chuyển trực tiếp trường `String` ra khỏi một tham chiếu khả biến `&mut` vì điều đó sẽ để lại vùng nhớ chưa khởi tạo trong `struct/enum` (`E0507`). Gọi `promo_code.take()` hoán đổi tức thì `Some(code)` ra tay người gọi và đặt lại `None` vào vị trí cũ một cách nguyên tử, an toàn bộ nhớ 100%!

---

### 4. Cơ chế So khớp Mẫu (`match`), Tính Vét cạn (*Exhaustiveness*) & Thứ tự Đánh giá

Ở bề mặt cú pháp, `match` trông hơi giống `switch` trong C/C++ hay Java, nhưng về bản chất biên dịch và sức mạnh biểu đạt thì chúng thuộc hai thế giới khác hẳn nhau. Dưới tầng tối ưu hóa LLVM, trình biên dịch biến khối `match` thành bảng nhảy địa chỉ (*jump table*) hoặc cây rẽ nhánh nhị phân dựa trên thẻ `discriminant` — tốc độ thực thi đạt $O(1)$ tương đương `switch` thuần C, hoàn toàn không dùng phản chiếu kiểu động (*reflection*) lúc chạy.

Sức mạnh thật sự của `match` nằm ở bốn đặc tính cốt lõi:

1. **Tính Vét cạn Bắt buộc (*Exhaustiveness Checking*)**: `rustc` chứng minh tĩnh rằng **tập hợp toàn bộ các mẫu ở các nhánh `match` phủ kín 100% mọi giá trị hợp lệ của kiểu đầu vào**. Chỉ cần bỏ sót một biến thể hoặc một giá trị biên của số nguyên, chương trình bị từ chối ngay lúc biên dịch bằng lỗi **`E0004`**. Điều này biến việc bảo trì mã nguồn lớn từ trò đoán mò sang quy trình có người dẫn đường: khi bạn thêm biến thể thứ 6 `Refunded` vào `OrderStatus`, trình biên dịch lập tức liệt kê chính xác từng dòng code trong toàn dự án nơi bạn cần quyết định xử lý trạng thái `Refunded`.
2. **Đánh giá Từ Trên Xuống Dưới & Không Trôi Nhánh**: `match` thử khớp từng nhánh (*arm*) **theo đúng thứ tự từ trên xuống dưới**, chọn **nhánh đầu tiên thỏa mãn** và thoát khỏi khối `match` ngay sau khi thực thi nhánh đó. Vì vậy:
   - Nhánh đặc hiệu phải luôn đặt **trước** nhánh tổng quát (ví dụ `13..=17 if has_id_card` phải đứng trước `13..=17`).
   - Nếu một nhánh đứng sau bị nhánh đứng trên nuốt trọn hoàn toàn, `rustc` phát cảnh báo **`unreachable_patterns`** giúp bạn phát hiện logic chết ngay lập tức.
   - Bản thân `match` là một **biểu thức (*expression*)** trả về giá trị; mọi nhánh phải trả về **cùng một kiểu dữ liệu** (trừ các nhánh kết thúc bằng biểu thức phân kỳ như `return`, `break`, `panic!` mang kiểu `!` tương thích với mọi kiểu).
3. **Bộ Ngữ pháp Mẫu Phong phú (*Pattern Grammar*)**:
   - **Mẫu hằng số & đường dẫn biến thể**: `0`, `'a'`, `ShippingTier::Express`, `OrderStatus::Packing { warehouse, tier }`.
   - **Mẫu Gộp (`|`)**: Gộp nhiều mẫu có cùng nhánh xử lý mà không cần lặp mã: `Self::CustomerChangedMind | Self::PaymentExpired => "LOW"`, hoặc lồng sâu vào bên trong mẫu khác như `[b'V', b'I', b'P', rest @ ..] | [b'S', b'A', b'L', b'E', rest @ ..]`. Lưu ý khi dùng `|` mà có ràng buộc biến tên `x`, **mọi phương án ở hai bên dấu `|` bắt buộc phải ràng buộc đúng cùng tên biến và cùng kiểu dữ liệu**.
   - **Mẫu Khoảng Bao gồm (`..=`)**: Áp dụng cho số nguyên và ký tự `char` (`0..=12`, `'0'..='9'`, `80..=100`). Riêng với `char` và số nguyên không dấu `u8`, trình biên dịch có khả năng chứng minh vét cạn trực tiếp trên tập khoảng như `0..=12`, `13..=17`, `18..=59`, `60..=u8::MAX` mà không cần thêm nhánh đại diện `_`!
   - **Ràng buộc Phụ `@` (*At-Bindings*)**: Cho phép bạn **vừa kiểm tra điều kiện cấu trúc/khoảng, vừa giữ lại toàn bộ giá trị hoặc giá trị con để sử dụng bên phải `=>`**. Ví dụ trong `CancelReason::audit_note`: `Self::FraudFlagged { risk_score: score @ 80..=100 }` vừa khớp điều kiện nằm trong `[80, 100]`, vừa gán giá trị đó vào biến `score` để in `"điểm rủi ro {score}/100"`; tương tự `status @ (Self::Delivered { .. } | Self::Cancelled(_))` gộp cả hai trạng thái kết thúc nhưng giữ nguyên toàn bộ đối tượng `status` để trả lại quyền sở hữu khi từ chối lệnh!
   - **Mẫu Lát cắt (*Slice Patterns*)**: So khớp trực tiếp độ dài và phần tử đầu/đuôi của mảng hoặc slice `&[T]` như `[]`, `[only]`, `[first, .., last]`, hoặc tách tiền tố giao thức nhị phân `[b'V', b'I', b'P', rest @ ..]` như `parse_coupon_discount` trong `ch10`.
   - **Điều kiện Bảo vệ (*Match Guards `if`*)**: Gắn biểu thức boolean phụ sau mẫu, ví dụ `13..=17 if has_id_card` hay `OrderCommand::Cancel(reason @ CancelReason::FraudFlagged { risk_score }) if risk_score >= 80`. **Cảnh báo kỹ thuật cực quan trọng**: Trình kiểm tra vét cạn của `rustc` **không cố gắng chứng minh toán học các biểu thức boolean tùy ý bên trong match guard**. Do đó, ngay cả khi bạn viết hai nhánh có vẻ đối lập nhau về logic (`if x >= 0` và `if x < 0`), `rustc` vẫn coi các nhánh có `if` là có thể trượt và bắt buộc phải có một nhánh không kèm guard ở phía dưới để bảo đảm vét cạn!

4. **Hai Cái bẫy Tinh vi trong `match`: Che khuất Biến (*Shadowing*) và `_` vs `_name`**:

Đây là hai điểm gây bối rối phổ biến nhất ngay cả với lập trình viên đã có kinh nghiệm:

- **Cái bẫy 1 — Quên tiền tố Enum / Hằng số gây che khuất biến cục bộ**: Trong Rust, bất kỳ định danh chữ thường đứng đơn lẻ nào trong mẫu (như `expected` hoặc `packing`) đều được hiểu là **khai báo một biến mới che khuất (*shadow*) mọi biến bên ngoài**, nghĩa là nó **khớp với 100% mọi giá trị**! Nếu bên ngoài bạn có biến `let target = 5;` rồi viết `match x { target => println!("trúng!"), _ => ... }`, Rust sẽ gán mọi giá trị `x` vào biến mới tên `target` ở nhánh đầu tiên (`unreachable_patterns` ở `_`) thay vì so sánh `x == target`! Tương tự, nếu quên `ShippingTier::` khi gõ nhầm chữ thường `standard => ...`, nhánh đó nuốt chửng mọi `ShippingTier` mà không báo lỗi gõ sai tên biến thể (hãy luôn giữ biến thể viết hoa `PascalCase` hoặc chỉ dùng match guard `v if v == target`).
- **Cái bẫy 2 — Sự khác biệt Sống còn giữa `_` và `_unused`**: Dấu gạch dưới đơn độc `_` là **mẫu bỏ qua thực sự**: nó **KHÔNG ràng buộc và KHÔNG di chuyển quyền sở hữu (*Move*)** của giá trị bị bỏ qua! Ngược lại, một định danh có gạch dưới đứng đầu như `_unused` hay `_s` vẫn là **một biến đầy đủ**, nên khi so khớp giá trị không cài `Copy` (như `String`), nó **DI CHUYỂN quyền sở hữu** giá trị đó vào biến `_unused` và phá hủy biến gốc bên ngoài! Hãy theo dõi sơ đồ dấu vết quyền `R / W / O` minh họa trực tiếp sự khác biệt này:

```text
SO SÁNH QUYỀN SỞ HỮU KHI DÙNG `_` VS `_name` TRONG MẪU (cho `note: Option<String>`):

Trường hợp A: Dùng gạch dưới đơn `_` (KHÔNG Move!)
  let note = Some(String::from("Giao giờ hành chính"));  // note: [ R  W  O ]
  if let Some(_) = note {                                // Chỉ soi tag! KHÔNG di chuyển String!
      println!("Có ghi chú");
  }
  println!("Đọc lại an toàn: {:?}", note);               // HỢP LỆ! note vẫn còn [ R  W  O ]!

Trường hợp B: Dùng biến mang tiền tố `_` như `_s` (DI CHUYỂN SỞ HỮU TỪNG PHẦN!)
  let note = Some(String::from("Giao giờ hành chính"));  // note: [ R  W  O ]
  if let Some(_s) = note {                               // String BỊ DI CHUYỂN vào `_s` và Drop cuối block!
      println!("Đã tiêu thụ ghi chú vào _s");
  }                                                      // `_s` kết thúc vòng đời -> Giải phóng Heap!
  // println!("{:?}", note);                             // ❌ LỖI E0382: borrow of partially moved `note`!
```

<details>
<summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Quan sát đoạn mã dưới đây (dùng cấu trúc gần với `ch10`). Hãy xác định xem đoạn mã có biên dịch được không, in ra gì nếu chạy, và giải thích từng dòng được đánh số:

```rust,ignore
fn analyze_risk(score: u8, threshold: u8, tag: Option<String>) {
    let band = match score {
        threshold => "Đạt ngưỡng",   // (1)
        0..=79    => "Bình thường",  // (2)
        80..=100  => "Nguy cấp",     // (3)
        _         => "Ngoài thang",  // (4)
    };

    let has_tag = match tag {
        Some(_inner) => true,        // (5)
        None => false,
    };

    println!("{band} | has_tag={has_tag} | tag={tag:?}"); // (6)
}
```

- **Phân tích**:
  1. **Tại `(1)` xảy ra bẫy che khuất biến (*Variable Shadowing*)**: `threshold` ở mẫu đầu tiên **không so sánh với tham số `threshold`**, mà tạo ra một biến cục bộ mới tên `threshold` khớp với **mọi giá trị `u8`**! Kết quả là mọi cuộc gọi dù `score = 10` đều trả về `"Đạt ngưỡng"`, và các nhánh `(2)`, `(3)`, `(4)` đều kích hoạt cảnh báo `unreachable_patterns`! Muốn so sánh động với biến ngoài, bắt buộc phải viết `s if s == threshold => ...`.
  2. **Tại `(5)` và `(6)` phát sinh lỗi biên dịch `E0382: borrow of partially moved value: 'tag'`!** Vì mẫu `Some(_inner)` dùng tên biến `_inner` (chứ không phải `_`), nó đã **di chuyển quyền sở hữu `String`** ra khỏi `tag` vào biến `_inner` và giải phóng bộ nhớ chuỗi đó ngay cuối nhánh `(5)`. Đến dòng `(6)`, lệnh `println!("{tag:?}")` cố mượn lại `tag` đã bị mất phần ruột `String` nên bị `rustc` chặn đứng! Cách sửa chuẩn là dùng `matches!(tag, Some(_))` hoặc `tag.is_some()` (cả hai đều chỉ đọc tag không đụng vào chuỗi bên trong).
</details>

---

### 5. *Match Ergonomics*, Quyền `R/W/O` khi Giải cấu trúc & Tránh `E0507` (`ref` vs `&`)

Khi làm việc với `enum` chứa kiểu sở hữu trên Heap như `String` hay `Vec<T>`, câu hỏi bạn gặp mỗi ngày là: làm thế nào để đọc hoặc sửa dữ liệu nằm sâu bên trong `match` mà không vô tình đánh mất quyền sở hữu cả `enum`?

Trước Rust 2018, lập trình viên phải viết rất rườm rà `match &order { &OrderStatus::Packing { ref warehouse, tier } => ... }` để giữ quyền mượn trên `warehouse` thay vì di chuyển `String`. Từ Rust 2018 trở đi (và tiếp tục chuẩn hóa trong Rust 2024), cơ chế **Match Ergonomics** (*Default Binding Modes*) tự động suy luận chế độ mượn dọc theo cây mẫu:

- **Quy tắc suy luận tự động**: Khi bạn so khớp một **tham chiếu** (`&order` hoặc `&mut order`) với một mẫu không mang ký hiệu `&` (như `OrderStatus::Packing { warehouse, tier }`), trình biên dịch **tự động chuyển chế độ ràng buộc mặc định (*binding mode*)** cho toàn bộ các biến con bên trong sang mượn đọc (`ref`, tức `warehouse: &String`, `tier: &ShippingTier`) hoặc mượn ghi độc quyền (`ref mut`, tức `warehouse: &mut String`).
- **Tương tác giữa `&order` và giải tham chiếu `*order`**: Nếu bạn cố tình giải tham chiếu `*order_ref` trong biểu thức đầu vào `match *order_ref { OrderStatus::Packing { warehouse, .. } => ... }`, bạn đang đưa một **biểu thức giá trị đằng sau tham chiếu chia sẻ (*place expression behind `&`)** vào chế độ mặc định *move-by-value*. Vì Rust tuyệt đối cấm lấy mất quyền sở hữu từ phía sau một tham chiếu mượn (`&`), `rustc` lập tức chặn lại bằng lỗi **`E0507: cannot move out of `*order_ref` which is behind a shared reference`**! Giải pháp vô cùng đơn giản: đừng đặt dấu `*` ở `match order_ref` (để Match Ergonomics tự truyền `&` vào các biến con), hoặc chỉ giải tham chiếu nếu bên trong là kiểu `Copy` nhỏ gọn (ví dụ `*rating` khi `rating: &Option<u8>`).

Hãy theo dõi dấu vết quyền truy cập **`R / W / O`** (*Aquascope Permission Trace*) qua ba tình huống kinh điển với `OrderStatus` và `PaymentChannel`:

```text
DẤU VẾT QUYỀN (R / W / O) KHI SO KHỚP MẪU VỚI ENUM:

1) So khớp mượn đọc (`order: &OrderStatus`):
   order                                       [ R  -  - ] (chỉ mượn đọc)
   match order {
       OrderStatus::InTransit { tracking_code, .. } => {
           // Match Ergonomics: `tracking_code` tự động mang kiểu `&String` [ R  -  - ]
           Some(tracking_code.as_str())        // Trả về `Option<&str>` gắn vòng đời của `order`
       }
       ...
   }
   // Sau khối match: `order` gốc vẫn nguyên vẹn [ R  W  O ] ở phía gọi!

2) So khớp mượn ghi (`channel: &mut PaymentChannel`):
   let mut wallet = PaymentChannel::EWallet { provider: "MoMo".into(), promo_code: Some("VIP25".into()) };
   // wallet: [ R  W  O ]
   if let PaymentChannel::EWallet { promo_code, .. } = &mut wallet {
       // Match Ergonomics: `promo_code` mang kiểu `&mut Option<String>` [ R  W  - ]
       // ❌ Sai: `if let Some(code) = *promo_code { return Some(code); }` -> E0507!
       // ✅ Đúng: `promo_code.take()` hoán đổi `Some("VIP25")` ra ngoài, đặt `None` vào chỗ cũ!
       let claimed = promo_code.take();        // claimed: Option<String> [ R  W  O ]
   }
   // Sau if let: `wallet` vẫn sống đầy đủ [ R  W  O ], bên trong promo_code giờ là None!

3) Di chuyển từng phần khi so khớp theo giá trị (`status: OrderStatus`):
   // status: [ R  W  O ]
   match status {
       OrderStatus::Packing { warehouse, tier } => {
           // `warehouse: String` BỊ DI CHUYỂN [ -  -  - ] khỏi `status`
           // `tier: ShippingTier` (Copy) ĐƯỢC SAO CHÉP
           // Trả quyền sở hữu mới trong `TransitionResult::Moved(OrderStatus::InTransit { ... })`
           // Hoặc nếu lệnh không hợp lệ -> TÁI TẠO `OrderStatus::Packing { warehouse, tier }` trả về trong Rejected!
       }
       ...
   }
```

Quan sát cách thứ 3 ở trên để thấy một mẫu thiết kế cực hay trong `code/ch10/src/main.rs`: hàm `OrderStatus::apply(self, cmd: OrderCommand) -> TransitionResult` nhận `self` theo quyền sở hữu để thực hiện **chuyển trạng thái không cần sao chép (`0` lần gọi `.clone()` chuỗi trên Heap)**. Khi một lệnh hợp lệ, chuỗi `warehouse` hay `recipient` cũ được giải phóng sạch sẽ hoặc tái sử dụng trực tiếp trong trạng thái mới. Còn khi lệnh bị từ chối (như hủy đơn đang vận chuyển nhưng `risk_score < 80`), nhánh bị từ chối **gói lại nguyên `OrderStatus` vừa bóc tách để trả quyền sở hữu ngược về cho người gọi bên trong `TransitionResult::Rejected { status, reason }`**! Nhờ vậy, không có bất kỳ dữ liệu nào bị thất thoát hay phải sao chép dự phòng vô ích.

<details>
<summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Xét hàm trích xuất thông tin từ `&mut OrderStatus`:

```rust,ignore
fn take_tracking_if_urgent(status: &mut OrderStatus) -> Option<String> {
    match status {
        OrderStatus::InTransit { tracking_code, eta_hours: 0..=4, .. } => {
            let taken = *tracking_code; // (A)
            Some(taken)
        }
        _ => None,
    }
}
```

Tại sao dòng `(A)` chắc chắn bị trình biên dịch từ chối? Có thể sửa nó bằng `std::mem::take(tracking_code)` không, hay thiết kế kiểu dữ liệu nên đổi thế nào nếu muốn trích rời một trường tùy chọn?

- **Phân tích**:
  1. **Dòng `(A)` gây lỗi `E0507: cannot move out of '*tracking_code' which is behind a mutable reference`**! Nhờ Match Ergonomics trên `status: &mut OrderStatus`, biến `tracking_code` có kiểu `&mut String`. Vì `String` không phải `Copy`, bạn không thể di chuyển `String` ra khỏi một biến thể `InTransit` chỉ đang được mượn qua `&mut` vì nếu di chuyển đi mà hàm trả về thì `InTransit` sẽ để lại một trường `tracking_code` trống rỗng chưa khởi tạo — vi phạm bất biến an toàn bộ nhớ của Rust khi `Drop` chạy sau này!
  2. **Cách xử lý**:
     - Nếu chỉ muốn đọc mã vận đơn không làm thay đổi đơn hàng: đổi chữ ký trả về `Option<&str>` nhận `&OrderStatus` (`tracking_code.as_str()`) — **0 cấp phát Heap**, như `OrderStatus::tracking_code(&self)` trong `ch10`!
     - Nếu thực sự muốn rút giá trị ra và thay thế chỗ cũ bằng giá trị mặc định: dùng `std::mem::take(tracking_code)` (để lại `String::new()`) khi trường là `String`, hoặc **thiết kế trường đó thành `Option<String>` ngay từ đầu** (như `promo_code: Option<String>` trong `PaymentChannel::EWallet`) rồi gọi `promo_code.take()` để biến trạng thái "đã lấy mất" thành `None` tường minh trong hệ thống kiểu!
</details>

---

### 6. Mẫu Phản bác được (*Refutable*) vs Không Phản bác được (*Irrefutable*) & Bộ Tứ Gọn nhẹ

Mọi mẫu (*pattern*) trong Rust được phân chia rành mạch thành hai nhóm dựa trên việc mẫu đó có bao giờ thất bại lúc khớp hay không:

- **Mẫu Không Phản bác được (*Irrefutable Pattern*)**: Là mẫu khớp thành công với **mọi giá trị khả dĩ** của kiểu dữ liệu đầu vào. Ví dụ: `let x = 5;`, `let (a, b) = (10, 20);`, `let OrderEntry { id, status } = entry;`, hay tham số của hàm `fn foo((x, y): (i32, i32))`. Câu lệnh `let`, tham số hàm và biến vòng lặp `for` **bắt buộc phải là mẫu không phản bác được**, vì nếu phép gán thất bại thì chương trình không biết phải chạy đường nào tiếp theo.
- **Mẫu Phản bác được (*Refutable Pattern*)**: Là mẫu **có khả năng trượt (*fail to match*)** với một số giá trị hợp lệ của kiểu đó. Ví dụ: `Some(x)` có thể trượt nếu gặp `None`; `1..=5` có thể trượt nếu gặp `99`; `OrderStatus::Packing { .. }` có thể trượt nếu đơn đang `AwaitingPayment`.

Nếu bạn cố dùng mẫu phản bác được ở một vị trí đòi hỏi không phản bác được — chẳng hạn viết `let Some(discount) = promo;` — `rustc` lập tức dừng biên dịch với lỗi **`E0005: refutable pattern in local binding`**. Ngược lại, các cấu trúc điều khiển rẽ nhánh (`if let`, `while let`, `let ... else`, từng nhánh của `match`) tồn tại chính để đón nhận mẫu phản bác được (và thậm chí nếu bạn đưa một mẫu *không* phản bác được vào `if let`, `rustc` sẽ phát cảnh báo `irrefutable_let_patterns` để nhắc bạn viết `let` bình thường cho gọn).

Khi không cần xử lý đầy đủ toàn bộ các biến thể của `enum` như `match`, Rust 2024 cung cấp **bộ tứ cú pháp gọn nhẹ** cực kỳ sắc bén:

1. **`if let` (Thực thi khi khớp đúng một mẫu)**:
   Dùng khi bạn chỉ quan tâm tới một biến thể cụ thể (hoặc kèm thêm một nhánh `else` gọn). Ví dụ trong `OrderLedger::active_trackings`:
   ```rust
   if let Some(code) = entry.status.tracking_code() {
       out.push((entry.id.as_str(), code));
   }
   ```
   **Cảnh giác khi bảo trì**: Khác với `match` liệt kê tường minh mọi biến thể, `if let` (cũng giống như nhánh `_ =>` trong `match`) **tự động bỏ qua các biến thể mới** nếu sau này bạn mở rộng `enum`. Do đó, chỉ dùng `if let` khi bạn thực sự muốn lờ đi tất cả mọi trường hợp khác bất kể tương lai có thêm biến thể gì, còn trong lõi máy trạng thái như `OrderStatus::apply` hay `describe` thì **luôn ưu tiên `match` vét cạn không dùng `_`**.

2. **`let ... else` (Bóc tách hoặc Thoát sớm — Rust 1.65+ / Rust 2024)**:
   Trước khi `let ... else` ra đời, nếu một hàm cần trích xuất tuần tự 3 giá trị `Option`, người lập trình thường rơi vào "kim tự tháp lồng nhau" (*arrow anti-pattern*) thụt lề sâu ba bốn tầng `if let`, hoặc phải viết dài dòng `let x = match opt { Some(v) => v, None => return ... };`. Cú pháp **`let PAT = EXPR else { DIVERGE };`** đảo ngược luồng đọc thành **kiểm tra điều kiện thất bại trước, giữ luồng thành công nằm phẳng ở mức thụt lề ngoài cùng**:
   ```rust
   impl OrderLedger {
       pub fn eta_label_or_default(&self, id: &str) -> &'static str {
           let Some(status) = self.find(id) else {
               return "KHÔNG TÌM THẤY";
           };
           let Some(urgency) = status.eta_urgency() else {
               return "CHƯA VẬN CHUYỂN";
           };
           urgency
       }
   }
   ```
   **Quy tắc thép của `let ... else`**: Khối `else { ... }` **bắt buộc phải phân kỳ (*diverge*)** — nghĩa là nó không bao giờ được phép trôi tiếp xuống dòng code phía sau! Bên trong `else`, bạn bắt buộc phải kết thúc luồng điều khiển bằng `return`, `break`, `continue`, hoặc macro `panic!` / hàm trả về kiểu `!`. Nhờ bảo chứng phân kỳ đó, trình biên dịch chắc chắn 100% rằng mọi dòng lệnh nằm bên dưới câu lệnh `let ... else` đều có biến `status` và `urgency` hợp lệ sẵn sàng để sử dụng!

3. **`while let` (Vòng lặp rút dần tới khi trượt mẫu)**:
   Vòng lặp chạy liên tục miễn là biểu thức sau dấu `=` còn khớp với mẫu ở vế trái. Đây là công cụ tự nhiên nhất để rút sạch một hàng đợi, ngăn xếp hoặc bộ lặp cho tới khi nhận được `None`:
   ```rust
   while let Some((order_id, cmd)) = self.items.pop() {
       let outcome = ledger.apply_command(&order_id, cmd);
       outcomes.push((order_id, outcome));
   }
   ```
   Khác với vòng `loop` kết hợp `match` thủ công, `while let` tự thoát êm đẹp ngay khi `pop()` trả về `None`, đồng thời không cần `.unwrap()` bất kỳ lần nào. Lưu ý nhỏ về mượn mut: nếu bạn vừa gọi `while let Some(x) = vec.pop()` lại vừa mượn chính `vec` bên trong thân vòng lặp thì Borrow Checker sẽ kiểm tra cẩn thận vì kết quả `pop()` là giá trị sở hữu (cho phép dùng `vec` tự do bên trong thân), trong khi `while let Some(item) = iter.next()` giữ mượn `iter` suốt vòng lặp.

4. **`matches!(expr, pat [if guard])` (Kiểm tra mẫu trả về `bool`)**:
   Macro chuẩn của Rust thay thế cho mẫu boilerplate `match expr { Pattern => true, _ => false }`:
   ```rust
   impl OrderStatus {
       pub const fn is_terminal(&self) -> bool {
           matches!(self, Self::Delivered { .. } | Self::Cancelled(_))
       }
   }
   ```
   Macro `matches!` thậm chí hỗ trợ cả **hàm `const fn`**, hỗ trợ mẫu gộp `|` và match guard `if` (như `matches!(rating, Some(stars) if !(1..=5).contains(&stars))`), đồng thời hoàn toàn miễn nhiễm khỏi lỗi di chuyển sở hữu không mong muốn nếu viết đúng mẫu tham chiếu/bỏ qua. (Mẹo bảo trì: nếu chỉ kiểm tra `Option::is_some()` hoặc `is_none()` đơn thuần, ưu tiên gọi trực tiếp phương thức `.is_some()` / `.is_none()` cho sáng ý nhất).

---

### 7. Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

| Khía cạnh thiết kế | `C / C++` | `Python / JavaScript / Go` | `Rust 2024` |
|---|---|---|---|
| **Biểu diễn Kiểu Tổng (Sum Type)** | C: `enum` chỉ là số nguyên + `union` không an toàn (đọc nhầm nhánh = UB); C++17: `std::variant` dài dòng | Python: `Union` kiểm tra lỏng lúc chạy; JS/TS: *discriminated union* bằng tag chuỗi tốn Heap; Go: không có Sum Type gốc | **`enum` mang dữ liệu gốc**: đặt phẳng tại chỗ, an toàn tuyệt đối, phân biệt biến thể qua thẻ tag tĩnh |
| **An toàn con trỏ rỗng (`null`)** | Con trỏ `NULL`/`nullptr` trộn lẫn tự do với con trỏ hợp lệ; dễ dereference gây segfault hoặc lỗ hổng bảo mật | Python `None`, JS `null`/`undefined`, Go `nil`: kiểm tra lúc chạy hoặc sót check gây crash/panic | **Không có `null`!** Bắt buộc bọc qua `Option<T>`, ép mở gói rõ ràng bằng `match` / `let ... else` trước khi dùng |
| **Chi phí bộ nhớ `Option` / NPO** | C: `NULL` `8B` nhưng mất an toàn; C++ `std::optional<T*>` tốn tới `16B` vì giữ thêm cờ `bool`! | Mọi đối tượng đều bọc con trỏ trên Heap + header GC, tốn thêm nhiều byte chi phí quản lý | **Khe trống & NPO**: `Option<&T>` = `8B`, `Option<NonZeroU64>` = `8B`, `Option<ShippingTier>` = `1B` (**0 byte phụ trội!**) |
| **Tính Vét cạn & Trôi nhánh** | C/C++ `switch`: **mặc định trôi nhánh** nếu quên `break`; quên nhánh `enum` thường chỉ cảnh báo nhẹ | Python `match` (3.10+) / Go `switch`: **không bắt buộc vét cạn** khi thiếu trường hợp ở lúc biên dịch | **`match` không bao giờ trôi nhánh** và ép vét cạn 100% lúc biên dịch (`E0004`) |
| **Biến thể mới & Tái cấu trúc** | Thêm giá trị `enum` mới dễ bị bỏ sót âm thầm tại các `switch` rải rác | Quên cập nhật một hàm xử lý chỉ lộ lỗi khi luồng thực thi chạm trúng nhánh đó | **Trình biên dịch tự liệt kê toàn bộ chỗ thiếu** ngay lập tức trên toàn workspace (`E0004`) |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Dùng nhiều cờ `bool` và `Option` rời rạc thay cho `enum` trạng thái**:
   - ❌ **Đối mẫu**: Thiết kế `struct Order { is_paid: bool, is_shipped: bool, tracking: Option<String>, cancel_reason: Option<String> }`, mở đường cho hàng chục trạng thái mâu thuẫn nhau như "vừa hủy vừa đang giao".
   - ✅ **Chuẩn mực**: Mô hình hóa bằng `enum OrderStatus` nơi mỗi biến thể **chỉ mang đúng dữ liệu thuộc về pha đó**, biến trạng thái sai thành thứ không thể biểu diễn được ngay từ gốc.
2. **Dùng `.unwrap()` hoặc giá trị canh gác `-1` trong luồng nghiệp vụ**:
   - ❌ **Đối mẫu**: Trả về `i32` mang `-1` khi không tìm thấy, hoặc gọi `ledger.find(id).unwrap()` trong mã sản xuất — chuyển lỗi vắng dữ liệu thành `panic!` sập chương trình lúc chạy.
   - ✅ **Chuẩn mực**: Trả về `Option<T>` và mở hộp bằng `match`, `let ... else`, `.unwrap_or_else(...)` hoặc `.ok_or_else(...)` (khi chuyển sang `Result` ở [Chương 11](./chuong_11.md)).
3. **Gọi `.unwrap_or(expensive_call())` thay vì `.unwrap_or_else(...)`**:
   - ❌ **Đối mẫu**: Viết `opt.unwrap_or(format!("Mặc định cho {id}"))` — **Rust đánh giá tham số hàm theo cơ chế tham trị háo hức (*eager*)**, nghĩa là chuỗi `String` trên Heap luôn bị cấp phát rồi vứt bỏ ngay cả khi `opt` là `Some(...)`!
   - ✅ **Chuẩn mực**: Chỉ dùng `.unwrap_or(const_val)` cho hằng số rẻ tiền (`0`, `true`, `&'static str`); với mọi phép tính toán hoặc cấp phát `String`/`Vec`, luôn dùng **`.unwrap_or_else(|| format!(...))`** để chạy lười biếng chỉ khi thực sự gặp `None`.
4. **Lạm dụng nhánh catch-all `_ =>` khi `match` trên `enum` nghiệp vụ**:
   - ❌ **Đối mẫu**: Viết `_ => None` hoặc `_ => "Khác"` trong mọi `match order_status`. Khi đồng nghiệp thêm biến thể thứ 6 `Refunded` vào `OrderStatus` sau 6 tháng, trình biên dịch bị bịt miệng bởi `_` và bỏ sót hành vi của `Refunded`!
   - ✅ **Chuẩn mực**: Chỉ dùng `_` khi so khớp số nguyên/chuỗi vô hạn; với `enum` nghiệp vụ có số biến thể hữu hạn, **liệt kê tường minh mọi biến thể** (có thể gom bằng `|` như `Self::AwaitingPayment { .. } \| Self::Delivered { .. } \| Self::Cancelled(_) => None` trong `ch10`) để nhận trọn vẹn bảo hộ `E0004` từ `rustc`.
5. **Thụt lề nhiều tầng bằng `if let` lồng nhau**:
   - ❌ **Đối mẫu**: Lồng 3–4 tầng `if let Some(a) = ... { if let Some(b) = ... { if let Some(c) = ... { ... } } }`, đẩy logic chính trôi tít sang bên phải màn hình.
   - ✅ **Chuẩn mực**: Đảo ngược điều kiện với **`let ... else`** thoát sớm cho mọi ca `None`, giữ phần cốt lõi luôn nằm phẳng ở cấp thụt lề ngoài cùng.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Hãy tự chạy 5 thí nghiệm độc lập tăng dần dưới đây (bằng `rustc --edition 2024` hoặc Rust Playground) để kiểm chứng từng cơ chế từ thiết kế kiểu tổng, đo đạc bộ nhớ byte thực tế cho tới *match ergonomics* và bộ tứ cú pháp gọn nhẹ:

### Thí nghiệm 1: Ba Dạng Biến thể Enum & Loại bỏ Tổ hợp Vô nghĩa

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tier {
    Standard,
    Express,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Payment {
    Cod { max_vnd: u64 },
    Transfer(String),
    Wallet { provider: String, promo: Option<String> },
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Order {
    Unpaid(Payment),
    Packing { warehouse: String, tier: Tier },
    Cancelled { reason: String },
}

impl Order {
    fn summary(&self) -> String {
        match self {
            Self::Unpaid(Payment::Cod { max_vnd }) => {
                format!("Chờ thu hộ tối đa {max_vnd} VND")
            }
            Self::Unpaid(Payment::Transfer(code)) => {
                format!("Chờ chuyển khoản mã {code}")
            }
            Self::Unpaid(Payment::Wallet { provider, promo: Some(p) }) => {
                format!("Chờ ví {provider} (mã {p})")
            }
            Self::Unpaid(Payment::Wallet { provider, promo: None }) => {
                format!("Chờ ví {provider}")
            }
            Self::Packing { warehouse, tier } => {
                format!("Đóng gói tại {warehouse} (hạng {tier:?})")
            }
            Self::Cancelled { reason } => format!("Đã hủy: {reason}"),
        }
    }
}

fn main() {
    let o1 = Order::Unpaid(Payment::Wallet {
        provider: String::from("MoMo"),
        promo: Some(String::from("VIP20")),
    });
    let o2 = Order::Unpaid(Payment::Cod { max_vnd: 500_000 });
    let o3 = Order::Unpaid(Payment::Transfer(String::from("VCB-001")));
    let o4 = Order::Packing {
        warehouse: String::from("Kho HN"),
        tier: Tier::Standard,
    };
    let o5 = Order::Packing {
        warehouse: String::from("Kho SG"),
        tier: Tier::Express,
    };
    let o6 = Order::Cancelled {
        reason: String::from("Hết hàng"),
    };

    for order in [&o1, &o2, &o3, &o4, &o5, &o6] {
        println!("{}", order.summary());
    }
}
```

### Thí nghiệm 2: Đo Bố cục Thẻ Tag, Payload & Tối ưu Khe trống (*Niche* / *NPO*)

```rust
use std::mem::{align_of, size_of};
use std::num::NonZeroU64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tier {
    Standard,
    Express,
    SameDay,
}

enum SmallVsBig {
    Ping,
    Text(String),
    Buf([u8; 64]),
}

fn main() {
    let tiers = [Tier::Standard, Tier::Express, Tier::SameDay];
    let items = [
        SmallVsBig::Ping,
        SmallVsBig::Text(String::from("ok")),
        SmallVsBig::Buf([1u8; 64]),
    ];
    let total_bytes: usize = items
        .iter()
        .map(|item| match item {
            SmallVsBig::Ping => 0,
            SmallVsBig::Text(s) => s.len(),
            SmallVsBig::Buf(buf) => buf.len(),
        })
        .sum();
    assert_eq!((tiers.len(), total_bytes), (3, 66));

    // 1. Có khe trống -> 0 byte phụ trội!
    assert_eq!(size_of::<Tier>(), 1);
    assert_eq!(size_of::<Option<Tier>>(), 1);
    assert_eq!(size_of::<Option<bool>>(), 1);
    assert_eq!(size_of::<Option<Option<bool>>>(), 1);
    assert_eq!(size_of::<Option<&u64>>(), size_of::<&u64>());
    assert_eq!(size_of::<Option<NonZeroU64>>(), 8);
    assert_eq!(size_of::<Option<String>>(), size_of::<String>());

    // 2. Không có khe trống -> buộc cấp thêm tag + alignment padding!
    assert_eq!(size_of::<u64>(), 8);
    assert_eq!(size_of::<Option<u64>>(), 16);

    // 3. Enum phình theo nhánh lớn nhất ([u8; 64] + tag)!
    assert!(size_of::<SmallVsBig>() > 64);
    println!(
        "Option<Tier>={}B, Option<&u64>={}B, Option<u64>={}B, SmallVsBig={}B (align={})",
        size_of::<Option<Tier>>(),
        size_of::<Option<&u64>>(),
        size_of::<Option<u64>>(),
        size_of::<SmallVsBig>(),
        align_of::<SmallVsBig>(),
    );
}
```

### Thí nghiệm 3: Khoảng `..=`, Nhánh gộp `|`, Ràng buộc `@`, Slice Pattern & Guard `if`

```rust
fn parse_voucher(raw: &str) -> Option<(&'static str, u8)> {
    match raw.trim().as_bytes() {
        [b'V', b'I', b'P', rest @ ..] | [b'S', b'A', b'L', b'E', rest @ ..] => {
            let pct: u8 = std::str::from_utf8(rest).ok()?.parse().ok()?;
            match pct {
                p @ 50..=80 => Some(("SIÊU ƯU ĐÃI", p)),
                p @ 1..=49 => Some(("TIÊU CHUẨN", p)),
                0 | 81..=u8::MAX => None,
            }
        }
        _ => None,
    }
}

fn risk_verdict(score: u8, verified_kyc: bool) -> &'static str {
    match score {
        0..=29 => "An toàn",
        30..=79 if verified_kyc => "Theo dõi nhẹ (đã KYC)",
        30..=79 => "Cảnh báo (chưa KYC)",
        80..=100 => "Chặn giao dịch ngay",
        _ => "Ngoài phạm vi",
    }
}

fn main() {
    assert_eq!(parse_voucher("  VIP65 "), Some(("SIÊU ƯU ĐÃI", 65)));
    assert_eq!(parse_voucher("SALE15"), Some(("TIÊU CHUẨN", 15)));
    assert_eq!(parse_voucher("VIP90"), None);
    assert_eq!(risk_verdict(55, true), "Theo dõi nhẹ (đã KYC)");
    assert_eq!(risk_verdict(55, false), "Cảnh báo (chưa KYC)");
    println!("Voucher & risk checks passed!");
}
```

### Thí nghiệm 4: *Match Ergonomics*, Quyền sở hữu `_` vs `_x`, và `Option::take()`

```rust
struct Parcel {
    id: &'static str,
    note: Option<String>,
}

fn read_note_without_moving(parcel: &Parcel) -> Option<&str> {
    // Match Ergonomics: `parcel.note` là `&Option<String>`, `text` tự mang kiểu `&String`
    match &parcel.note {
        Some(text) => Some(text.as_str()),
        None => None,
    }
}

fn consume_note_once(parcel: &mut Parcel) -> Option<String> {
    // Không thể viết `if let Some(s) = parcel.note` vì s sẽ bị Move khỏi &mut!
    // Dùng .take() để đổi Some(String) ra ngoài và để lại None an toàn:
    parcel.note.take()
}

fn main() {
    let mut pkg = Parcel {
        id: "PKG-01",
        note: Some(String::from("Gọi trước khi giao")),
    };

    // Mẫu `_` KHÔNG di chuyển sở hữu chuỗi bên trong `pkg.note`:
    let has_note = matches!(pkg.note, Some(_));
    assert!(has_note);
    assert_eq!(read_note_without_moving(&pkg), Some("Gọi trước khi giao"));

    // Lấy sở hữu chuỗi đúng một lần qua .take():
    let first = consume_note_once(&mut pkg);
    let second = consume_note_once(&mut pkg);
    assert_eq!(first.as_deref(), Some("Gọi trước khi giao"));
    assert_eq!(second, None);
    println!("Parcel {} sau take(): {:?}", pkg.id, pkg.note);
}
```

### Thí nghiệm 5: Bộ Tứ Gọn nhẹ `if let`, `while let`, `let ... else` & `matches!`

```rust
fn extract_priority_tag(tags: &[Option<&str>], min_len: usize) -> &'static str {
    let Some(first) = tags.first() else {
        return "DANH SÁCH RỖNG";
    };
    let Some(label) = first else {
        return "PHẦN TỬ ĐẦU LÀ NONE";
    };
    if label.len() < min_len {
        return "NHÃN QUÁ NGẮN";
    }
    "HỢP LỆ"
}

fn main() {
    let sample = [Some("EXPRESS"), None, Some("VIP")];
    assert_eq!(extract_priority_tag(&sample, 3), "HỢP LỆ");
    assert_eq!(extract_priority_tag(&[None], 3), "PHẦN TỬ ĐẦU LÀ NONE");
    assert_eq!(extract_priority_tag(&[], 3), "DANH SÁCH RỖNG");

    // `while let` rút sạch ngăn xếp cho tới khi nhận None:
    let mut stack = vec![10, 20, 30];
    let mut sum = 0;
    while let Some(v) = stack.pop() {
        sum += v;
    }
    assert_eq!(sum, 60);

    // `if let` + `matches!` cho luồng một nhánh:
    let promo = Some("SALE25");
    if let Some(code) = promo
        && matches!(code.as_bytes(), [b'S', b'A', b'L', b'E', ..])
    {
        println!("Áp dụng chiến dịch: {code}");
    }
}
```

> **Mã nguồn chuẩn thực hành đầy đủ (`code/ch10/src/main.rs`)**: Cài đặt hoàn chỉnh Hệ thống Điều phối & Máy trạng thái Đơn hàng Thương mại Điện tử không `unsafe` (`#![forbid(unsafe_code)]`), `0` cảnh báo dưới `-D warnings`, `0` `#[allow(dead_code)]`, đo đạc trực tiếp NPO/Niche bằng `std::mem` và kèm **24 unit tests**. Chạy `cd code && cargo run -p ch10` và `cd code && cargo test -p ch10` để kiểm chứng toàn bộ.

### Giải phẫu Kiến trúc Crate `ch10` & Bất biến Cần Kiểm chứng

Crate `code/ch10/src/main.rs` ghép toàn bộ các khái niệm của Chương 10 thành một động cơ chuyển đổi trạng thái đơn hàng tất định chạy hoàn toàn ngoại tuyến với năm lớp bất biến rõ ràng:

1. **Hệ thống Kiểu Tổng Ngăn Trạng thái Sai (`ShippingTier`, `PaymentChannel`, `CancelReason`, `OrderStatus`)**:
   - `ShippingTier` (`Standard`, `Express`, `SameDay`) minh họa C-like enum kèm phương thức `const fn` (`base_fee_vnd`, `sla_hours`, `code`) và chỉ chiếm đúng `1` byte (kể cả `Option<ShippingTier>` vẫn là `1` byte!).
   - `PaymentChannel` minh họa pha trộn ba dạng biến thể (`Cod { .. }`, `BankTransfer(String)`, `EWallet { provider, promo_code: Option<String> }`), với `promo_code(&self) -> Option<&str>` mượn đọc không sao chép qua `.as_deref()` và `claim_promo(&mut self) -> Option<String>` rút mã ưu đãi đúng một lần qua `Option::take()` (`test_02`, `test_03`).
   - `CancelReason` trình diễn mẫu khoảng (`80..=100`, `40..=79`), mẫu gộp `|` và ràng buộc `@` (`score @ 80..=100`) trong `severity_band` và `audit_note` (`test_04`).
2. **Máy Trạng thái Đại số Bảo toàn Sở hữu (`OrderStatus::apply` & `TransitionResult`)**:
   - Thay vì dùng cờ boolean, `OrderStatus::apply(self, cmd: OrderCommand) -> TransitionResult` dùng `match (self, cmd)` vét cạn 100% cặp trạng thái-lệnh.
   - Bất biến chuyển pha: chỉ `AwaitingPayment` nhận `ConfirmPayment` (với kho không rỗng); chỉ `Packing` nhận `Dispatch` (mã vận đơn/tài xế khác rỗng và `eta_hours > 0`); chỉ `InTransit` nhận `CompleteDelivery` (rating trong `1..=5` nếu có); đơn đang giao chỉ bị hủy bởi `CancelReason::FraudFlagged { risk_score }` với match guard `if risk_score >= 80`; các trạng thái kết thúc `Delivered` / `Cancelled` (`is_terminal()`) từ chối mọi lệnh tiếp theo (`test_06`..`test_11`, `test_23`, `test_24`).
   - Điểm nhấn sở hữu: mọi trường hợp bị từ chối đều gói lại chính `status` ban đầu vào `TransitionResult::Rejected { status, reason }` để người gọi không mất dữ liệu và không cần `.clone()` (`test_07`).
3. **Sổ cái & Hàng đợi Sự kiện (`OrderLedger`, `DispatchQueue`)**:
   - `OrderLedger` chống trùng ID, cung cấp `find -> Option<&OrderStatus>`, `eta_label_or_default` dùng chuỗi `let ... else` thoát sớm giữ mã phẳng (`test_14`), `active_trackings` dùng `if let`, và `apply_command` hoán đổi trạng thái tại chỗ bằng `std::mem::replace` (`test_15`).
   - `DispatchQueue::drain_onto` xử lý tuần tự theo lô bằng vòng lặp `while let Some((order_id, cmd)) = self.items.pop()` (`test_16`).
4. **Bộ Hàm Thuần túy Mẫu & `Option` (`safe_split_units`, `classify_customer_tier`, `parse_coupon_discount`)**:
   - `safe_split_units` trả về `Option<(u32, u32)>` loại bỏ chia cho `0` (`test_17`); `classify_customer_tier` bao phủ trọn vẹn dải `0..=u8::MAX` với match guards (`test_18`); `parse_coupon_discount` dùng slice pattern `&[b'V', b'I', b'P', rest @ ..] \| &[b'S', b'A', b'L', b'E', rest @ ..]` và chặn ngoài dải `1..=80` (`test_19`).
5. **Kiểm chứng Bố cục Phần cứng (`inspect_enum_layouts`)**:
   - Đo tĩnh bằng `const fn` xác nhận `Option<ShippingTier> = 1B`, `Option<bool> = 1B`, `Option<Option<bool>> = 1B`, `Option<&OrderStatus> = size_of::<&OrderStatus>()`, `Option<NonZeroU64> = 8B`, `Option<String> = size_of::<String>()`, trong khi `Option<u64> = 16B` vì `u64` không có khe trống (`test_20`, `test_21`).

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục nhanh |
|---|---|---|---|
| **E0004** | `non-exhaustive patterns: 'Tier::SameDay' not covered` | Khối `match` trên `enum` hoặc `Option` bỏ sót ít nhất một biến thể hoặc giá trị biên có thể xảy ra. | Bổ sung tường minh các nhánh còn thiếu (nên liệt kê đủ cho `enum`), hoặc thêm nhánh `_ => ...` cho dải vô hạn. |
| **E0005** | `refutable pattern in local binding` | Dùng mẫu có thể trượt (như `let Some(x) = opt;`) tại nơi bắt buộc phải luôn khớp (`let`, tham số hàm, `for`). | Đổi sang `let Some(x) = opt else { return ...; };`, `if let`, hoặc `match`. |
| **E0369** | `cannot add '{integer}' to 'Option<i32>'` | Cố cộng trừ hoặc thao tác trực tiếp trên `Option<T>` như thể nó là `T` mà chưa mở gói. | Mở gói bằng `match`, `let ... else`, `.unwrap_or(...)`, hoặc biến đổi bên trong bằng `.map(\|v\| v + 1)`. |
| **E0507** | `cannot move out of 'note' as enum variant 'Some' which is behind a shared reference` | Giải tham chiếu (`*ref_opt`) khi so khớp làm `rustc` cố di chuyển giá trị không `Copy` (như `String`) ra khỏi tham chiếu `&` hoặc `&mut`. | Xóa dấu `*` để Match Ergonomics tự mượn (`&String`), gọi `.as_deref()`, hoặc dùng `.take()` nếu có `&mut Option<T>`. |
| **E0072** | `recursive type has infinite size` | Khai báo `enum` đệ quy chứa trực tiếp chính nó (ví dụ `Node::Cons(i32, Node)`) khiến kích thước Stack vô hạn. | Bọc phần đệ quy trong con trỏ kích thước cố định như `Box<Node>` (`Node::Cons(i32, Box<Node>)`). |

### Chẩn đoán Thực tế Cho các Lỗi Kinh điển (`E0004`, `E0005` và `E0507`)

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (dùng `rust,ignore` để minh hoạ):
enum Tier {
    Standard,
    Express,
    SameDay,
}

fn shipping_label(tier: Tier, promo: Option<i32>) -> i32 {
    let _msg = match tier {
        Tier::Standard => "Tiêu chuẩn",
        Tier::Express => "Nhanh",
    };

    let Some(discount) = promo;
    discount + 10
}
```

Đầu ra chẩn đoán từ `rustc --edition 2024`:

```text
error[E0004]: non-exhaustive patterns: `Tier::SameDay` not covered
  --> src/main.rs:8:22
   |
 8 |     let _msg = match tier {
   |                      ^^^^ pattern `Tier::SameDay` not covered
   |
note: `Tier` defined here
  --> src/main.rs:1:6
   |
 1 | enum Tier {
   |      ^^^^
...
 4 |     SameDay,
   |     ------- not covered
   = note: the matched value is of type `Tier`
help: ensure that all possible cases are being handled by adding a match arm with a wildcard pattern or an explicit pattern as shown
   |
10 ~         Tier::Express => "Nhanh",
11 ~         Tier::SameDay => todo!(),
   |

error[E0005]: refutable pattern in local binding
  --> src/main.rs:13:9
   |
13 |     let Some(discount) = promo;
   |         ^^^^^^^^^^^^^^ pattern `None` not covered
   |
   = note: `let` bindings require an "irrefutable pattern", like a `struct` or an `enum` with only one variant
   = note: for more information, visit https://doc.rust-lang.org/book/ch19-02-refutability.html
   = note: the matched value is of type `Option<i32>`
help: you might want to use `let...else` to handle the variant that isn't matched
   |
13 |     let Some(discount) = promo else { todo!() };
   |                                ++++++++++++++++
```

Và khi giải tham chiếu nhầm trong `if let` trên `&Option<String>`:

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI E0507:
fn print_note(note: &Option<String>) {
    if let Some(text) = *note {
        println!("{text}");
    }
}
```

```text
error[E0507]: cannot move out of `note` as enum variant `Some` which is behind a shared reference
 --> src/main.rs:2:25
  |
2 |     if let Some(text) = *note {
  |                 ----    ^^^^^
  |                 |
  |                 data moved here because `text` has type `String`, which does not implement the `Copy` trait
  |
help: consider removing the dereference here
  |
2 -     if let Some(text) = *note {
2 +     if let Some(text) = note {
  |
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ
1. **Kiểu Tổng (`enum`) loại bỏ trạng thái sai khỏi hệ thống kiểu**: Mỗi biến thể đại diện cho một phương án rời nhau kèm đúng bộ dữ liệu thuộc về phương án đó ($\lvert A + B \rvert$), chấm dứt tình trạng tổ hợp cờ boolean mâu thuẫn nhau.
2. **Bố cục phần cứng phẳng & Tối ưu khe trống (`Niche` / `NPO`)**: `enum` nằm tại chỗ không cấp phát thêm Heap, kích thước tính theo biến thể lớn nhất cộng thẻ tag; riêng các kiểu có khe trống (`&T`, `NonZeroU64`, `bool`, `ShippingTier`, `String`) không tốn thêm byte tag nào khi bọc trong `Option`.
3. **Không có `null` — `Option<T>` ép mở gói an toàn**: Tránh `.unwrap()` trong mã thực tế; ưu tiên `match`, `let ... else`, `.unwrap_or_else(...)`, `.map(...)`, `.as_deref()` và `.take()` để đọc hoặc chuyển quyền sở hữu hợp lệ.
4. **So khớp mẫu `match` vét cạn (`E0004`)**: Dùng `..=`, `|`, `@`, mẫu lát cắt và match guard `if`; tránh lạm dụng `_ =>` trên `enum` nghiệp vụ, phân biệt biến che khuất, và nhớ `_` không di chuyển sở hữu còn `_name` thì có.
5. **Phân biệt mẫu phản bác được và bộ tứ gọn nhẹ**: `let` thường đòi hỏi mẫu không phản bác được (`E0005`), còn `if let`, `while let`, `let ... else` (nhánh `else` bắt buộc phân kỳ) và `matches!` giúp mã ngắn gọn, phẳng phiu và an toàn tuyệt đối.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — `enum Operation` & Máy tính an toàn bằng `Option<f64>`)**:
   Định nghĩa `enum Operation` gồm 4 biến thể `Add(f64, f64)`, `Sub(f64, f64)`, `Mul(f64, f64)`, `Div(f64, f64)`. Cài đặt hàm `calculate(op: Operation) -> Option<f64>` dùng `match` và match guard:
   - Nếu bất kỳ toán hạng nào là `NaN` hoặc vô cực (`!a.is_finite() || !b.is_finite()`), trả về `None`.
   - Với nhánh `Div(_, b)` khi `b == 0.0`, trả về `None`.
   - Ngược lại trả về `Some(result)` nếu kết quả hữu hạn.

2. **Bài tập 2 (Trung bình — Bộ phân tích Lệnh Chiết khấu bằng Slice Pattern, `@` và `let ... else`)**:
   Viết hàm `evaluate_promo(input: Option<&str>, order_total: u64) -> u64` dùng `let ... else`, slice pattern và `Option` sao cho:
   - Nếu `input` là `None` hoặc không khớp định dạng `"PROMO-<số>"` (dùng slice pattern `&[b'P', b'R', b'O', b'M', b'O', b'-', rest @ ..]`), hàm trả nguyên `order_total`.
   - Số phần trăm giảm giá chỉ hợp lệ trong khoảng `1..=50` (dùng `@` binding hoặc mẫu khoảng); ngoài khoảng đó cũng trả nguyên `order_total`.
   - Nếu hợp lệ, trả về `order_total - (order_total * pct as u64) / 100`.

3. **Bài tập 3 (Nâng cao — Hợp nhất API `ch10`: Điều phối Lô Đơn hàng & Thống kê Kho trên `OrderLedger`)**:
   Sử dụng trực tiếp các kiểu công khai `OrderLedger`, `OrderCommand`, `LedgerCommandOutcome`, `OrderStatus`, `PaymentChannel`, `ShippingTier` và `CancelReason` trong `code/ch10/src/main.rs`, viết hàm `dispatch_and_audit(ledger: &mut OrderLedger, batch: Vec<(&str, OrderCommand)>) -> (usize, usize, usize)` thực hiện:
   - Áp dụng tuần tự từng cặp `(id, cmd)` lên `ledger` qua `ledger.apply_command(id, cmd)`.
   - Dùng `match` đếm số kết quả thuộc từng loại `(applied, rejected, not_found)` của `LedgerCommandOutcome`.
   - Viết `fn main()` khởi tạo ít nhất 3 đơn hàng, chạy cả lệnh hợp lệ, lệnh bị từ chối (kể cả thu hồi khẩn `InTransit` dưới ngưỡng `risk_score < 80`) và mã đơn không tồn tại để kiểm chứng chính xác bộ ba `(applied, rejected, not_found)` và `ledger.active_trackings()`.

---

### Gợi ý & Lời giải

<details>
<summary><b>Bài tập 1 — Gợi ý</b></summary>

Đưa nhánh bảo vệ `(a, b)` không hữu hạn hoặc `Div(_, b) if b == 0.0` lên **trước** nhánh tính toán chuẩn, cuối cùng kiểm tra `res.is_finite().then_some(res)` để tránh tràn thành `f64::INFINITY`.
</details>

<details>
<summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
#[derive(Debug, Clone, Copy, PartialEq)]
enum Operation {
    Add(f64, f64),
    Sub(f64, f64),
    Mul(f64, f64),
    Div(f64, f64),
}

fn calculate(op: Operation) -> Option<f64> {
    let raw = match op {
        Operation::Add(a, b) if a.is_finite() && b.is_finite() => a + b,
        Operation::Sub(a, b) if a.is_finite() && b.is_finite() => a - b,
        Operation::Mul(a, b) if a.is_finite() && b.is_finite() => a * b,
        Operation::Div(_, b) if b == 0.0 => return None,
        Operation::Div(a, b) if a.is_finite() && b.is_finite() => a / b,
        Operation::Add(..) | Operation::Sub(..) | Operation::Mul(..) | Operation::Div(..) => {
            return None;
        }
    };
    raw.is_finite().then_some(raw)
}

fn main() {
    assert_eq!(calculate(Operation::Add(12.5, 7.5)), Some(20.0));
    assert_eq!(calculate(Operation::Sub(10.0, 3.0)), Some(7.0));
    assert_eq!(calculate(Operation::Mul(4.0, 2.5)), Some(10.0));
    assert_eq!(calculate(Operation::Div(15.0, 3.0)), Some(5.0));
    assert_eq!(calculate(Operation::Div(10.0, 0.0)), None);
    assert_eq!(calculate(Operation::Add(f64::NAN, 1.0)), None);
    assert_eq!(calculate(Operation::Mul(f64::MAX, 2.0)), None);
    println!("Kiểm chứng Operation thành công!");
}
```
</details>

<details>
<summary><b>Bài tập 2 — Gợi ý</b></summary>

Dùng `let Some(raw) = input else { return order_total; };` ở đầu hàm để giữ luồng phẳng. Sau đó ghép slice pattern `[b'P', b'R', b'O', b'M', b'O', b'-', rest @ ..]` rồi tiếp tục `let Ok(s) = std::str::from_utf8(rest) else { return order_total; };` và khớp khoảng `pct @ 1..=50`.
</details>

<details>
<summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
fn evaluate_promo(input: Option<&str>, order_total: u64) -> u64 {
    let Some(raw) = input else {
        return order_total;
    };
    let [b'P', b'R', b'O', b'M', b'O', b'-', rest @ ..] = raw.trim().as_bytes() else {
        return order_total;
    };
    let Ok(digits) = std::str::from_utf8(rest) else {
        return order_total;
    };
    let Ok(pct) = digits.parse::<u8>() else {
        return order_total;
    };
    let 1..=50 = pct else {
        return order_total;
    };

    let discount = (order_total / 100) * u64::from(pct)
        + ((order_total % 100) * u64::from(pct)) / 100;
    order_total - discount
}

fn main() {
    assert_eq!(evaluate_promo(None, 200_000), 200_000);
    assert_eq!(evaluate_promo(Some("  PROMO-25 "), 200_000), 150_000);
    assert_eq!(evaluate_promo(Some("PROMO-50"), 1_000), 500);
    assert_eq!(evaluate_promo(Some("PROMO-0"), 200_000), 200_000);
    assert_eq!(evaluate_promo(Some("PROMO-51"), 200_000), 200_000);
    assert_eq!(evaluate_promo(Some("FREE-20"), 200_000), 200_000);
    println!("evaluate_promo kiểm chứng xong tất cả ranh giới!");
}
```
</details>

<details>
<summary><b>Bài tập 3 — Gợi ý</b></summary>

Khởi tạo ba bộ đếm `(applied, rejected, not_found) = (0, 0, 0)`. Lặp qua `batch`, gọi `ledger.apply_command(id, cmd)` và dùng `match` tăng đúng biến đếm theo `LedgerCommandOutcome::Applied(_)`, `LedgerCommandOutcome::Rejected(_)`, `LedgerCommandOutcome::NotFound`.
</details>

<details>
<summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
fn dispatch_and_audit(
    ledger: &mut OrderLedger,
    batch: Vec<(&str, OrderCommand)>,
) -> (usize, usize, usize) {
    let mut applied = 0usize;
    let mut rejected = 0usize;
    let mut not_found = 0usize;

    for (id, cmd) in batch {
        match ledger.apply_command(id, cmd) {
            LedgerCommandOutcome::Applied(_) => applied += 1,
            LedgerCommandOutcome::Rejected(_) => rejected += 1,
            LedgerCommandOutcome::NotFound => not_found += 1,
        }
    }

    (applied, rejected, not_found)
}

fn main() {
    let mut ledger = OrderLedger::new();
    let o1 = OrderStatus::new_order(
        300_000,
        PaymentChannel::Cod {
            max_cash_vnd: 1_000_000,
        },
    )
    .unwrap();
    let o2 = OrderStatus::Packing {
        warehouse: String::from("Kho SG"),
        tier: ShippingTier::SameDay,
    };
    let o3 = OrderStatus::InTransit {
        tracking_code: String::from("SPX-555"),
        driver_name: String::from("Long"),
        eta_hours: 3,
    };

    assert!(ledger.insert("ORD-1", o1));
    assert!(ledger.insert("ORD-2", o2));
    assert!(ledger.insert("ORD-3", o3));

    let batch = vec![
        (
            "ORD-1",
            OrderCommand::ConfirmPayment {
                warehouse: String::from("Kho HN"),
                tier: ShippingTier::Express,
            },
        ),
        (
            "ORD-2",
            OrderCommand::Dispatch {
                tracking_code: String::from("GHTK-222"),
                driver_name: String::from("Hùng"),
                eta_hours: 4,
            },
        ),
        // Rủi ro 50 < 80 -> bị guard chặn lại ở trạng thái InTransit
        (
            "ORD-3",
            OrderCommand::Cancel(CancelReason::FraudFlagged { risk_score: 50 }),
        ),
        ("ORD-UNKNOWN", OrderCommand::RateDelivery(5)),
    ];

    let (applied, rejected, not_found) = dispatch_and_audit(&mut ledger, batch);
    assert_eq!((applied, rejected, not_found), (2, 1, 1));
    assert_eq!(
        ledger.active_trackings(),
        vec![("ORD-2", "GHTK-222"), ("ORD-3", "SPX-555")]
    );
    assert_eq!(ledger.eta_label_or_default("ORD-3"), "HỎA TỐC");
    println!(
        "Batch audit xong: applied={applied}, rejected={rejected}, not_found={not_found}"
    );
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Steve Klabnik & Carol Nichols — *The Rust Programming Language* (Ch. 5–10: Struct, Enum, Error Handling, Trait & Generics).
2. Jon Gjengset — *Rust for Rustaceans* (No Starch Press, Ch. 1–2: Type Design & Trait Bounds).
3. Andrew Gallant (BurntSushi) — *Error Handling in Rust* & *The Rust Reference: Trait System* (<https://doc.rust-lang.org/reference/>).
