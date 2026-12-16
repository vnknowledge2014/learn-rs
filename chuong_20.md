# Chương 20: Mô hình hóa nghiệp vụ bằng kiểu: Kiểu bọc, Hàm khởi tạo có kiểm chứng và Typestate (Domain Modeling with Types)

## Giới thiệu & Mục tiêu học tập

Tháng 8 năm 2012, công ty giao dịch thuật toán **Knight Capital Group** đánh mất khoảng **440 triệu USD** chỉ trong vòng `45` phút ngay khi thị trường mở cửa. Nguyên nhân gốc rễ không đến từ lỗi mạng hay phần cứng máy chủ: khi triển khai bộ định tuyến lệnh mới lên tám máy chủ, một máy chủ bị bỏ sót khiến một cờ cấu hình cũ (*legacy state flag*) vô tình kích hoạt lại đường dẫn thực thi đã ngừng bảo trì từ nhiều năm trước. Trong một hệ thống nơi các trạng thái lệnh và cấu hình chỉ được biểu diễn bằng các cờ `bool` rời rạc và chuỗi trần không qua kiểm chứng kiểu, không có bất kỳ hàng rào biên dịch nào ngăn một đối tượng mang trạng thái hợp lệ ở mô-đun này bị hiểu sai hoặc kích hoạt nhầm sang nhánh chết ở mô-đun khác.

Ở một thái cực khác của lập trình hệ thống, lỗ hổng **Heartbleed (`CVE-2014-0160`)** bùng phát chỉ vì mã phân tích gói tin đọc trường độ dài `payload_length` thô từ dữ liệu mạng chưa đáng tin cậy và tin dùng trực tiếp con số đó để cấp phát phản hồi mà không đối chiếu nó thành bất biến của độ dài bộ đệm thực tế. Trong các hệ thống web và thương mại điện tử thường ngày, hai căn bệnh này xuất hiện dưới tên gọi quen thuộc hơn: **xác thực rải rác (*shotgun parsing*)** — kiểm tra dữ liệu bằng hàng loạt câu lệnh `if` lặp đi lặp lại trên những chuỗi `String` và cờ `bool` lỏng lẻo — và **bùng nổ trạng thái vô nghĩa** — cho phép một đơn hàng đồng thời mang cờ "chưa thanh toán" nhưng lại có mã giao dịch, hoặc gọi thẳng hàm giao hàng dù chưa từng qua bước kiểm tra tồn kho.

Bảy chương lập trình hàm vừa qua ([Chương 13](./chuong_13.md) đến [Chương 19](./chuong_19.md)) đã trang bị cho bạn hàm thuần túy toàn phần, phép ghép, `closure`, bộ lặp lười biếng, cấu trúc đại số *Monoid*, cùng *Functor*, *Applicative* và *Monad*. Kết hợp với nền tảng biểu diễn bộ nhớ Stack/Heap từ [Chương 03](./chuong_03.md) và [Chương 05](./chuong_05.md), cơ chế di chuyển quyền sở hữu ở [Chương 06](./chuong_06.md), đóng gói `struct` và quyền riêng tư theo mô-đun ở [Chương 09](./chuong_09.md), kiểu tổng `enum` ở [Chương 10](./chuong_10.md), xử lý lỗi `Result` ở [Chương 11](./chuong_11.md) và giao ước `Trait` ở [Chương 12](./chuong_12.md), chương này gói toàn bộ bức tranh lại thành một nghệ thuật kiến trúc cốt lõi: **Mô hình hóa nghiệp vụ bằng kiểu (*Domain Modeling with Types*)**. Đây cũng là nền móng trực tiếp trước khi bạn bước sang siêu lập trình ở [Chương 21](./chuong_21.md), kiểm thử không cần giả lập ở [Chương 55](./chuong_55.md), dịch vụ web với Axum ở [Chương 61](./chuong_61.md), điều khiển phần cứng nhúng ở [Chương 66](./chuong_66.md) và hệ sinh thái khớp lệnh tài chính ở [Chương 69](./chuong_69.md). Tra cứu thuật ngữ chuẩn hóa Việt–Anh tại [GLOSSARY.md](./GLOSSARY.md).

Mục tiêu học tập của chương này:
- Tính lực lượng kiểu tích và kiểu tổng để thiết kế biểu diễn triệt tiêu tổ hợp vô nghĩa.
- Đóng gói kiểu bọc với hàm khởi tạo kiểm chứng, quyền riêng tư mô-đun và chỉ thị `#[repr(transparent)]`.
- Vận dụng nguyên tắc "phân tích, đừng xác thực" để thay cờ `bool` bằng kiểu mang bằng chứng.
- Thiết kế máy trạng thái *Typestate* bằng `PhantomData`, trait niêm phong và chuyển quyền sở hữu.
- Dựng biên hệ thống chuyển đổi DTO sang kiểu miền qua `TryFrom` tích lũy toàn bộ lỗi.
- Tách bạch lõi thuần túy phát sự kiện khỏi vỏ mệnh lệnh thực thi tác dụng phụ.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Hãy hình dung toàn bộ hệ thống phần mềm của bạn như một **trung tâm xuất nhập khẩu quốc tế hiện đại**, nơi dữ liệu bên ngoài muốn bước vào kho nghiệp vụ phải vượt qua ba tuyến kiểm soát vật lý khép kín:

```text
┌──────────────────────────────────────────────────────────────────────────────────────┐
│      HÌNH TƯỢNG ĐỜI SỐNG: PHÒNG CÔNG CHỨNG · CỬA SÂN BAY · BẾP KÍN & BỒI BÀN         │
├─────────────────────────────┬────────────────────────────┬───────────────────────────┤
│ 1. PHÒNG CÔNG CHỨNG         │ 2. CỬA KIỂM TRA SÂN BAY    │ 3. BẾP KÍN & BỒI BÀN      │
│ (Newtype + Smart Constructor│ (Typestate + Move)         │ (Lõi Thuần túy & Vỏ Lệnh) │
│                             │                            │                           │
│ Giấy viết tay thô           │ [Vé đặt chỗ: Draft]        │ ┌───────────────────────┐ │
│ "  An@Shop.VN  "            │    │ validate() thu hồi vé │ │ BẾP KÍN (Lõi thuần)   │ │
│        │                    │    ▼                       │ │ - Không cửa sổ ra phố │ │
│        ▼                    │ [Hóa đơn chốt: Validated]  │ │ - Không gọi điện thoại│ │
│ ┌──────────────────┐        │    │ pay() thu hồi hóa đơn │ │ - Nhận nguyên liệu    │ │
│ │ PHÒNG CÔNG CHỨNG │        │    ▼                       │ │   đã công chứng       │ │
│ │ Email::parse()   │        │ [Biên lai trả tiền: Paid]  │ │ - Xuất phiếu lệnh     │ │
│ │ - Có 1 ký tự @?  │        │    │ ship() thu hồi biên   │ │   (DomainEvent)       │ │
│ │ - Miền hợp lệ?   │        │    ▼                       │ └───────────┬───────────┘ │
│ └────────┬─────────┘        │ [Đã giao: Delivered]       │             │             │
│    ┌─────┴──────┐           │                            │             ▼             │
│    ▼            ▼           │ * Đã qua cửa trả tiền thì  │ BỒI BÀN (Vỏ mệnh lệnh)    │
│ [TỪ CHỐI]  ┌──────────┐     │   không quay lại cửa hủy   │ - Gửi email cho khách     │
│  Err(...)  │ Email    │     │   đơn trực tiếp được nữa.  │ - In hóa đơn, ghi CSDL    │
│            │ ĐÓNG DẤU │     │ * Thẻ cũ bị THU HỒI ngay   │ - Giao tiếp mạng & đĩa    │
│            └──────────┘     │   khi đổi sang thẻ mới!    │                           │
└─────────────────────────────┴────────────────────────────┴───────────────────────────┘
```

- **Phòng công chứng (Kiểu bọc & Hàm khởi tạo có kiểm chứng)**: Bạn mang một mẩu giấy viết tay ghi `"  An@Shop.VN  "` tới phòng công chứng. Công chứng viên kiểm tra chặt chẽ định dạng, chuẩn hóa chữ thường, loại bỏ khoảng trắng thừa; nếu đạt chuẩn mới **đóng con dấu đỏ** và trả lại cho bạn một chứng thư `Email`. Kể từ khoảnh khắc đó, mọi phòng ban phía sau (kế toán, giao hàng, gửi thông báo) hễ nhìn thấy con dấu đỏ là tin tưởng tuyệt đối mà không bao giờ xé phong bì kiểm tra lại một lần nữa. Điều tối quan trọng là **không ai có thể tự khắc con dấu đỏ ở nhà**: con dấu được khóa bằng trường dữ liệu riêng tư bên trong mô-đun `domain`, và phòng công chứng `parse` là cánh cửa hợp pháp duy nhất tạo ra được giá trị đó.
- **Cửa kiểm tra sân bay (Typestate kết hợp Quyền sở hữu)**: Ở sân bay chuẩn an ninh, từng cửa kiểm soát chỉ chấp nhận đúng một loại giấy tờ và **thu hồi vĩnh viễn** tờ giấy cũ khi trao cho bạn tờ giấy mới của chặng tiếp theo. Quầy thủ tục nhận *phiếu đặt chỗ* (`Draft`), xác thực xong thì thu lại phiếu đó và trao *thẻ đã chốt hóa đơn* (`Validated`). Quầy thu ngân nhận *thẻ đã chốt*, thu tiền xong thì hủy thẻ cũ và cấp *biên lai đã thanh toán* (`Paid`). Cửa xuất kho chỉ chấp nhận *biên lai đã thanh toán* để phát hàng (`Delivered`). Bạn không thể cầm phiếu đặt chỗ đi thẳng ra cửa xuất kho, và cũng không thể giữ lại bản sao của *phiếu đặt chỗ* để lén sửa thêm món hàng giá `0` đồng sau khi đã trả tiền — không phải vì bảo vệ chạy theo kiểm tra bằng `if`, mà vì loại giấy trên tay bạn **khác hẳn kiểu** mà cánh cửa đó chấp nhận, còn giấy cũ đã bị tiêu hủy khi chuyển chặng.
- **Nhà bếp kín và đội ngũ bồi bàn (Lõi Thuần túy — Vỏ Mệnh lệnh)**: Đầu bếp làm việc trong một gian bếp không có điện thoại, không gắn đồng hồ treo tường, không kết nối Internet. Họ chỉ nhận những nguyên liệu đã được phòng công chứng kiểm định, thực hiện tính toán giá trị hóa đơn và chuyển đổi trạng thái đơn hàng theo công thức tất định, rồi đặt ra khay những tấm phiếu ghi sẵn chỉ dẫn (*DomainEvent*). Các anh bồi bàn ở lớp vỏ bên ngoài mới nhận các tấm phiếu đó để làm những việc có tác dụng phụ khó lường với thế giới thật: gọi máy in hóa đơn, đẩy gói tin qua mạng hay gửi thư điện tử xác nhận cho khách. Nhờ tách sạch bếp ra khỏi sảnh, bạn có thể kiểm tra chất lượng nấu nướng của đầu bếp hàng nghìn lần mỗi giây mà không cần mở cửa hàng hay nối mạng thật.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Đại số của kiểu dữ liệu: Lực lượng (*Cardinality*), Kiểu Tích vs Kiểu Tổng & Triệt tiêu Trạng thái Sai

Khi lập trình viên thiết kế một cấu trúc dữ liệu, câu hỏi đầu tiên thường bị bỏ qua lại là câu hỏi toán học quan trọng nhất: **Kiểu dữ liệu này có thể biểu diễn được chính xác bao nhiêu trạng thái khác nhau?** Trong lý thuyết kiểu dữ liệu đại số (*Algebraic Data Types — ADT*), số lượng giá trị phân biệt mà một kiểu `T` có thể mang được gọi là **lực lượng (*cardinality*)** của kiểu đó, ký hiệu là $\lvert T \rvert$.

Phép tính lực lượng biến việc thiết kế kiểu từ cảm tính thành kỹ nghệ chính xác thông qua bốn quy tắc đại số nền tảng:

| Cấu trúc kiểu trong Rust | Tên đại số | Lực lượng $\lvert T \rvert$ | Giải thích cơ chế |
|---|---|---|---|
| `!` (Never type) | Kiểu rỗng (`0`) | `0` | Không có bất kỳ giá trị nào có thể tồn tại lúc chạy |
| `()` (Unit) & `struct Draft;` | Kiểu đơn vị (`1`) | `1` | Chỉ có đúng một giá trị duy nhất; chiếm `0` byte RAM |
| `bool` | Kiểu hai giá trị | `2` | Gồm `false` và `true`; chiếm `1` byte trên ABI |
| `u8` / `u32` / `u64` | Kiểu nguyên cố định | $2^8$ / $2^{32}$ / $2^{64}$ | Lực lượng hữu hạn nhưng cực lớn; dễ thừa giá trị vô nghĩa |
| `struct Pair { a: A, b: B }` | **Kiểu Tích (*Product Type*)** | $\lvert A \rvert \cdot \lvert B \rvert$ | Mỗi tổ hợp giá trị của `a` ghép với mỗi giá trị của `b` |
| `enum Choice { First(A), Second(B) }` | **Kiểu Tổng (*Sum Type*)** | $\lvert A \rvert + \lvert B \rvert$ | Chỉ có thể mang một nhánh tại một thời điểm |
| `Option<T>` | Tổng với đơn vị | $1 + \lvert T \rvert$ | Một trạng thái `None` cộng toàn bộ trạng thái `Some(T)` |
| `Result<T, E>` | Tổng hai nhánh | $\lvert T \rvert + \lvert E \rvert$ | Hợp rời của nhánh thành công `Ok(T)` và nhánh lỗi `Err(E)` |
| `fn(A) -> B` | **Kiểu Lũy thừa (*Exponential*)** | $\lvert B \rvert^{\lvert A \rvert}$ | Mỗi đầu vào thuộc `A` ánh xạ tới một đầu ra thuộc `B` |

Nhìn vào phép nhân của Kiểu Tích (`struct`) và phép cộng của Kiểu Tổng (`enum`), ta rút ra nguyên lý vàng của Scott Wlaschin:

> **Mô hình kiểu tốt nhất là mô hình có lực lượng biểu diễn khớp sát nhất với tập trạng thái hợp lệ trong nghiệp vụ thực tế. Mọi trạng thái thừa trong hệ thống kiểu đều là một quả bom nổ chậm chờ ngày phát nổ thành lỗi sản xuất.**

Hãy xét một thiết kế cực kỳ phổ biến trong các dự án thiếu kỷ luật kiểu: lưu thông tin thanh toán bằng một `struct` phẳng gồm cờ boolean và các trường `Option`. So sánh trực tiếp bố cục bộ nhớ Stack và không gian trạng thái giữa hai cách mô hình hóa trên kiến trúc `64-bit`:

```text
SO SÁNH KHÔNG GIAN TRẠNG THÁI & BỐ CỤC STACK (64-BIT) CỦA PHƯƠNG THỨC THANH TOÁN

[A] Thiết kế TÍCH sai lầm:
    struct BadPayment { is_cash: bool, tx_id: Option<String>, last4: Option<String> }

    Số trạng thái thô = 2 (bool) × (1 + |String|) × (1 + |String|)
    Nếu quy ước mỗi Option chỉ xét có/không: 2 × 2 × 2 = 8 chế độ!
    Trong đó chỉ có ĐÚNG 3 chế độ hợp lệ (Cash; Transfer+tx; Card+last4).
    Còn lại 5 CHẾ ĐỘ VÔ NGHĨA:
      ✗ is_cash = true,  tx_id = Some("VCB"), last4 = Some("4242") -> vừa tiền mặt vừa thẻ?!
      ✗ is_cash = false, tx_id = None,        last4 = None         -> không trả bằng gì cả?!
      ✗ is_cash = false, tx_id = Some(""),    last4 = Some("abc")  -> vừa chuyển khoản vừa thẻ rỗng!

    Bố cục Stack của `BadPayment`:
      ┌──────────────┬──────────────┬───────────┬────────────────┐
      │ tx_id (24B)  │ last4 (24B)  │ is_cash(1)│ padding (7B!)  │ = 56 BYTE LÃNG PHÍ!
      └──────────────┴──────────────┴───────────┴────────────────┘
      (Mọi hàm đọc `BadPayment` phải viết `if/else` phòng thủ 5 tổ hợp quái dị!)

[B] Thiết kế TỔNG + BỌC chuẩn Rust 2024 (`code/ch20/src/main.rs`):
    enum PaymentMethod {
        Cash,
        Transfer { transaction_id: TransactionId }, // TransactionId(String) đã công chứng
        Card { last_four: CardLastFour },         // CardLastFour([u8; 4]) cố định 4 byte
    }

    Số trạng thái = 1 (Cash) + |TransactionId| + |CardLastFour|  (KHÔNG PHÉP NHÂN CHÉO!)
    -> Tỷ lệ trạng thái vô nghĩa = 0%! Trình biên dịch bắt buộc `match` vét cạn cả 3 nhánh.

    Bố cục Stack của `PaymentMethod` (tối ưu hóa khe trống / niche & kích thước nhánh lớn nhất):
      ┌────────────────────────────────────────────────────────────────┐
      │ discriminant / niche (dùng chính tag hoặc ptr non-null)        │
      │ + payload tối đa = String (24B) -> Tổng chỉ 24 BYTE (giảm 57%) │
      └────────────────────────────────────────────────────────────────┘
```

Sơ đồ trên phơi bày một chân lý phần cứng ít người nhận ra: **mô hình hóa nghiệp vụ đúng bằng Kiểu Tổng không chỉ loại bỏ lỗi logic mà còn tự động nén dung lượng RAM và tăng tốc độ bộ nhớ đệm CPU**. Trong `BadPayment`, vì các trường không loại trừ lẫn nhau nên cả hai `Option<String>` (mỗi cái `24` byte nhờ tối ưu hóa con trỏ rỗng *Null Pointer Optimization* của `String` chứa `NonNull<u8>`) đều phải nằm song song trên Stack, đẩy tổng kích thước lên `56` byte. Ngược lại, `PaymentMethod` chỉ chứa dữ liệu của **đúng một biến thể tại một thời điểm**, nên `rustc` xếp chồng các vùng nhớ của ba nhánh lên nhau như một `union` an toàn kiểu; kết hợp với `CardLastFour([u8; 4])` có kích thước chỉ `4` byte trên Stack, toàn bộ `PaymentMethod` thu gọn xuống còn đúng **`24` byte** — vừa khớp một phần ba dòng cache CPU `64` byte và không cần bất kỳ câu lệnh `if` kiểm tra tính nhất quán nào lúc chạy.

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Một kỹ sư thiết kế trạng thái giao vận cho đơn hàng bằng cấu trúc sau:

```rust,ignore
struct ShipmentBad {
    status_code: u8,               // Quy ước: 0 = Đang chờ, 1 = Đang giao, 2 = Đã hủy
    tracking_code: Option<String>, // Chỉ dùng khi status_code == 1
    cancel_reason: Option<String>, // Chỉ dùng khi status_code == 2
}
```

1. Theo đại số kiểu, `ShipmentBad` tạo ra bao nhiêu chế độ kết hợp thô (nếu chỉ tính các `Option` ở hai trạng thái `None`/`Some`) và bao nhiêu mã `status_code` ngoài quy ước?
2. Thiết kế lại thành Kiểu Tổng `enum ShipmentState` sao cho **không thể tồn tại bất kỳ tổ hợp vô nghĩa nào**, và giải thích cách `rustc` tận dụng *niche optimization* trên phiên bản mới này.

- **Phân tích**:
  1. Kiểu `u8` mang lực lượng `256` giá trị (`0..=255`). Ngay cả khi chỉ xét mỗi `Option` là có (`Some`) hoặc không (`None`), tích `256 × 2 × 2` sinh ra **`1.024` cấu hình chế độ**, trong đó có tới **`253` mã `status_code` vô nghĩa** (`3..=255`) và nhiều tổ hợp phi lý trên các mã `0, 1, 2` (như `status_code = 0` nhưng vừa có `tracking_code` vừa có `cancel_reason`, hoặc `status_code = 1` mà `tracking_code = None`). Ngoài ra, kích thước Stack của `ShipmentBad` là `24 + 24 + 1 + 7 (padding) = 56` byte.
  2. Thay bằng Kiểu Tổng kết hợp kiểu bọc đã công chứng:
     ```rust
     pub struct TrackingCode(String);
     pub struct CancelReason(String);

     pub enum ShipmentState {
         Pending,
         InTransit { tracking: TrackingCode },
         Cancelled { reason: CancelReason },
     }
     ```
     Lực lượng của `ShipmentState` là `1 + |TrackingCode| + |CancelReason|` — **khớp chính xác ba nhánh nghiệp vụ, triệt tiêu 100% tổ hợp sai** và ép mọi hàm xử lý phải `match` vét cạn. Về bộ nhớ, vì cả `TrackingCode` và `CancelReason` đều bọc `String` (chứa con trỏ nội tại `NonNull<u8>` khác `0`), chúng xếp chồng lên cùng một vùng `24` byte, giảm kích thước từ `56` byte xuống chỉ còn `24` hoặc `32` byte (tùy cách trình biên dịch phân biệt hai nhánh cùng có con trỏ non-null bằng tag bổ sung hoặc bit căn chỉnh).
</details>

---

### 2. Kiểu bọc (*Newtype*), Ranh giới Mô-đun, `#[repr(transparent)]` & Tối ưu ABI

Kiểu Tổng giải quyết câu hỏi *"dữ liệu đang ở nhánh nào"*, nhưng vẫn chưa bảo vệ được từng thành phần nguyên tử bên trong mỗi nhánh. Nếu `TrackingCode` hay `Email` chỉ là một `String` trần hoặc chỉ dùng từ khóa bí danh `type Email = String;`, trình biên dịch coi `Email` và `ProductName` hoàn toàn giống hệt nhau — bạn có thể truyền nhầm tên sản phẩm vào hàm gửi thư điện tử hoặc nhét chuỗi rỗng vào cả hai mà hệ thống kiểu im lặng cho qua.

Để biến một kiểu nguyên thủy trần thành một **chứng thư mang bất biến (*invariant-bearing type*)**, Rust sử dụng mẫu **Kiểu bọc (*Newtype Pattern*)** kết hợp **Hàm khởi tạo có kiểm chứng (*Smart Constructor*)** dựa trên ba trụ cột bắt buộc (thiếu một là toàn bộ hàng rào bảo vệ sụp đổ):

1. **Ranh giới mô-đun (`mod`) và trường riêng tư**: Trong Rust, quyền truy cập (`pub` vs private) không kiểm tra ở cấp từng đối tượng như một số ngôn ngữ hướng đối tượng, mà kiểm tra ở **ranh giới mô-đun (`mod`)**. Khi bạn đặt `pub struct Email(String);` bên trong `pub mod domain`, việc bỏ từ khóa `pub` trước trường `String` biến hàm dựng mặc định `Email(...)` thành riêng tư đối với mọi mã bên ngoài `mod domain`. Bất kỳ tệp nào ở ngoài cố gõ `domain::Email("rác".into())` sẽ bị chặn ngay lúc biên dịch bằng mã lỗi **`E0603`**. Ngược lại, nếu bạn đặt `struct Email(String)` trực tiếp trong cùng mô-đun với hàm `main()` hoặc đặt `pub struct Email(pub String);`, hàng rào riêng tư biến mất hoàn toàn!
2. **Hàm khởi tạo có kiểm chứng là hàm toàn phần (`Result`, không `panic!`)**: Cổng công chứng `Email::parse(raw: &str) -> Result<Self, DomainError>` phải là một **hàm toàn phần** ([Chương 13](./chuong_13.md)): mọi chuỗi rác hay đầu vào ác ý đi qua nó đều trả về `Err(DomainError)` rõ ràng thay vì hoảng loạn làm sập tiến trình. Trong bước phân tích này, hàm thường đồng thời thực hiện **chuẩn hóa (*normalization*)** một lần duy nhất (như `trim().to_lowercase()` cho `Email`, hay `trim().to_uppercase()` cho `TrackingCode`) để mọi thực thể mang cùng ngữ nghĩa có biểu diễn chuẩn hóa đồng nhất.
3. **Chỉ cung cấp lối đọc chỉ đọc hoặc phép biến đổi bảo toàn bất biến**: Phương thức `as_str(&self) -> &str` hay `value(self) -> u64` chỉ cho phép mượn đọc hoặc sao chép giá trị nguyên thủy ra ngoài, **tuyệt đối không trả `&mut String` hay `&mut u64`** — vì một tham chiếu khả biến trỏ thẳng vào ruột kiểu bọc cho phép mã bên ngoài phá nát bất biến mà không đi qua cổng kiểm định!

#### Mechanics phần cứng & ABI: `#[repr(transparent)]` và Truyền qua Thanh ghi CPU

Một câu hỏi thường gặp của lập trình viên C/C++ là: *"Bọc một `u32` vào `struct Quantity(u32);` hay một `u64` vào `struct Money(u64);` có khiến CPU phải cấp phát thêm vùng nhớ hoặc nhảy gián tiếp qua con trỏ không?"* Câu trả lời là **hoàn toàn không** — và với chỉ thị **`#[repr(transparent)]`**, Rust thậm chí còn đưa ra lời cam kết nhị phân ở cấp ABI:

```text
BỐ CỤC PHẦN CỨNG & QUY ƯỚC GỌI HÀM (SYSTEM V x86-64 / AAPCS64 ARM64)

1. Khi KHÔNG bọc (hoặc #[repr(Rust)]):
   u32  ──► Nằm gọn trong thanh ghi 32-bit `EDI` / `W0` (4 byte)
   u64  ──► Nằm gọn trong thanh ghi 64-bit `RDI` / `X0` (8 byte)

2. Khi bọc `#[repr(transparent)]`:
   #[repr(transparent)] pub struct Quantity(u32);
   #[repr(transparent)] pub struct Money(u64);
   #[repr(transparent)] pub struct CardLastFour([u8; 4]);
   #[repr(transparent)] pub struct Email(String);

   Bảo đảm của trình biên dịch `rustc`:
   • Quantity     có size = 4B, align = 4B, ABI y hệt `u32` (truyền qua `EDI`/`W0`)
   • Money        có size = 8B, align = 8B, ABI y hệt `u64` (truyền qua `RDI`/`X0`)
   • CardLastFour có size = 4B, align = 1B (nằm hoàn toàn trên Stack, 0 Heap!)
   • Email        có size = 24B, align = 8B, ABI y hệt `String` (ptr | cap | len)
   • Giữa `#[repr(transparent)]` và kiểu ruột bên trong KHÔNG tồn tại bất kỳ byte đệm hay con trỏ bọc nào!
```

Tại sao nên gắn tường minh `#[repr(transparent)]` lên các Newtype một trường (cộng thêm các trường kiểu `0` byte như `PhantomData<S>` nếu có) thay vì ỷ lại vào `#[repr(Rust)]` mặc định? Mặc dù `#[repr(Rust)]` thường tự tối ưu một trường đơn thành cùng kích thước, chuẩn ngôn ngữ Rust **không cam kết ABI** cho `#[repr(Rust)]`: ở một số nền tảng hoặc phiên bản trình biên dịch, một struct `#[repr(Rust)]` đơn trường vẫn có thể bị truyền theo quy ước bọc khác khi đi qua biên hàm `extern "C"` hoặc chuyển đổi con trỏ an toàn. Ngược lại, `#[repr(transparent)]` **bắt buộc trình biên dịch giữ bố cục bộ nhớ và cách truyền qua thanh ghi giống hệt 100% với trường duy nhất bên trong** (với điều kiện chỉ có đúng một trường kích thước khác không). Bạn có được sự an toàn tuyệt đối của Hệ kiểu Danh nghĩa (*Nominal Typing*) — cấm truyền nhầm `Quantity` vào chỗ của `Money` hay `u32` — với chi phí máy móc đúng bằng `0` lệnh hợp ngữ bổ sung!

#### Ba chi tiết kỹ thuật bảo vệ dữ liệu thực chiến trong `code/ch20/src/main.rs`

1. **Đếm ký tự Unicode (`chars().count()`) thay vì đếm byte (`len()`)**: Trong `ProductName::parse`, chuỗi tiếng Việt `"ế".repeat(50)` dài tới **`150` byte UTF-8** nhưng chỉ gồm đúng **`50` ký tự** nhìn thấy được ([Chương 05](./chuong_05.md)). Kiểm tra `s.len() <= 50` sẽ từ chối oan tên sản phẩm tiếng Việt hợp lệ chỉ dài `17` chữ cái, trong khi kiểm tra `trimmed.chars().count()` kèm chặn ký tự điều khiển (`c.is_control()`) bảo đảm đúng giới hạn hiển thị và an toàn nhật ký.
2. **Tiền tệ dùng số nguyên đơn vị nhỏ nhất + số học chống tràn (`checked_*`)**: Không bao giờ dùng `f64` cho tiền tệ vì số thực nhị phân chuẩn IEEE-754 không biểu diễn chính xác được hệ thập phân (`0.1 + 0.2 != 0.3`), gây lệch sổ cái sau hàng nghìn phép cộng. `Money(u64)` lưu giá trị theo đơn vị nhỏ nhất (`đồng`) và chỉ cung cấp `checked_add`, `checked_sub`, `checked_mul` trả `Result<Money, DomainError>` thay vì toán tử `+` thông thường (vốn dễ gây hoảng loạn `panic!` ở chế độ debug hoặc tràn vòng âm thầm *wrap-around* ở chế độ `--release`). Ngay cả hàm `discount_for` cũng tách `(v / 100) * percent + ((v % 100) * percent) / 100` để phép tính phần trăm không bao giờ bị tràn biến trung gian ngay cả khi `subtotal` chạm ngưỡng `u64::MAX`.
3. **Cảnh giác cạm bẫy `Deref` và `From` mở cửa sau**: Một sai lầm tinh vi khi mới viết Newtype là tự động cài `impl From<String> for Email` hoặc `impl DerefMut for Email`. Trait `From<T>` theo hợp đồng chuẩn Rust là phép chuyển đổi **không bao giờ thất bại** — nên cài `From<String>` cho `Email` đồng nghĩa với việc phá bỏ cổng kiểm tra hoặc buộc phải `panic!` khi gặp chuỗi xấu; hãy luôn dùng `TryFrom` hoặc `parse`! Tương tự, `DerefMut` cho phép người dùng lấy `&mut String` từ `&mut Email` rồi gọi `.clear()`, để lại một `Email("")` rỗng tuếch hợp lệ giả tạo trong hệ thống.

---

### 3. "Phân tích, đừng xác thực" (*Parse, Don't Validate*) & Chống Lỗ hổng *Shotgun Parsing*

Câu khẩu hiệu nổi tiếng của Alexis King — **"Parse, don't validate" (Phân tích, đừng xác thực)** — gói gọn bước nhảy vọt về tư duy giữa lập trình phòng thủ truyền thống và lập trình hướng kiểu dữ liệu. Sự khác biệt thoạt nhìn tưởng như chỉ nằm ở tên hàm, nhưng thực chất thay đổi toàn bộ luồng dữ liệu và đồ thị kiểm thử của dự án:

| Tiêu chí so sánh | Xác thực (*Validate*) | Phân tích (*Parse*) |
|---|---|---|
| **Chữ ký hàm tiêu biểu** | `fn validate_email(s: &str) -> Result<(), Error>` hoặc `-> bool` | `fn parse(raw: &str) -> Result<Email, DomainError>` |
| **Thông tin giữ lại sau khi hàm kết thúc** | **Không có!** Giá trị trả về bị vứt bỏ; biến đầu vào vẫn là `&str` / `String` trần | **Giữ nguyên trong hệ thống kiểu!** Trả về một giá trị `Email` mang bằng chứng hợp lệ |
| **Các hàm tầng dưới phải làm gì?** | Không biết `String` đã qua kiểm tra hay chưa → buộc phải kiểm tra lại hoặc cầu nguyện | Nhận thẳng `Email` / `OrderLine` → **không cần bất kỳ lệnh `if` kiểm tra định dạng nào** |
| **Khi nghiệp vụ đổi quy tắc** | Phải đi lùng sửa mọi hàm `validate_*` và các câu `if` rải rác khắp mã nguồn | Sửa **duy nhất 1 chỗ** bên trong `Email::parse`; mọi tầng khác giữ nguyên |
| **Rủi ro bảo mật đặc trưng** | Dễ dính **Shotgun Parsing** — kiểm tra một kiểu ở cổng vào, sử dụng sai lệch ở lõi sau | Toàn bộ dữ liệu chưa chuẩn hóa bị chặn dứt điểm tại ranh giới đầu vào duy nhất |

Trong lĩnh vực an toàn thông tin (được nhóm nghiên cứu bảo mật *LangSec* khái quát hóa), thuật ngữ **Shotgun Parsing** mô tả thói quen trộn lẫn các câu lệnh kiểm tra dữ liệu rải rác vào giữa logic xử lý nghiệp vụ. Hậu quả kép của Shotgun Parsing là:
- **Kiểm tra lệch pha (*Parser Differential*)**: Tầng API kiểm tra `raw.contains('@')` nhưng quên `.trim()`, tầng gửi thư kiểm tra lại theo cách khác, còn tầng lưu trữ cắt chuỗi ở độ dài byte — tạo ra khe hở để kẻ tấn công lách qua tầng trước và gây sự cố ở tầng sau (chính là bản chất sâu xa của nhiều lỗ hổng như Heartbleed hay vượt quyền qua đường dẫn).
- **Trạng thái nửa vời**: Khi một hàm thực hiện được một nửa công việc rồi mới phát hiện một dòng hàng có `quantity == 0` hoặc `unit_price * quantity` bị tràn `u64`, dữ liệu hệ thống có nguy cơ bị sửa dang dở.

Khi áp dụng **Phân tích, đừng xác thực**, ta chuyển mọi bất biến thành **cấu trúc dữ liệu mang bằng chứng (*Proof-Carrying Type*)**. Quan sát hai ví dụ cụ thể trong `code/ch20/src/main.rs`:
- **`CardLastFour([u8; 4])`**: Thay vì giữ một `String` rồi viết hàm `is_valid_last_four(&str) -> bool`, kiểu `CardLastFour` chỉ lưu mảng cố định `4` byte mà mọi byte đều đã được xác minh là `'0'..='9'`. Bất kỳ hàm nào nhận `CardLastFour` đều biết chắc chắn độ dài luôn đúng `4` byte, không chứa ký tự Unicode lạ, nằm gọn trên Stack `4` byte (`Copy`) và không bao giờ cần phân bổ Heap hay kiểm tra rỗng.
- **`OrderLine`**: Trong phiên bản thô sơ, `OrderLine` chỉ kiểm tra `ProductName` và `Quantity`, nhưng phép tính `unit_price.value() * quantity.value()` vẫn có thể bị tràn số `u64` ở một hàm tính tổng tiền tận mãi về sau! Khi `OrderLine::new(name, quantity, unit_price)` gọi `unit_price.checked_mul(quantity.value())?` ngay lúc khởi tạo và giữ các trường ở chế độ riêng tư, bản thân sự tồn tại của một giá trị `OrderLine` đã là **chứng cứ toán học** rằng tích `đơn giá × số lượng` không vượt quá `u64::MAX`, nhờ vậy `line.line_total()` trở thành hàm thuần túy không bao giờ lỗi.

---

### 4. *Typestate*, `PhantomData<S>`, *Sealed Trait* & Dấu vết Quyền `R/W/O` (*Aquascope Trace*)

Newtype bảo vệ dữ liệu tĩnh tại một thời điểm, nhưng nghiệp vụ thực tế còn có **trật tự thời gian (*temporal invariants*)**: hành động *B* chỉ hợp lệ *sau khi* hành động *A* đã thành công, và hành động *A* tuyệt đối không được phép lặp lại *sau khi* đối tượng đã đi qua bước *C*. Mẫu thiết kế giải quyết bài toán này ở thời điểm biên dịch là **Typestate** — biến trạng thái vòng đời thành một tham số kiểu trên cấu trúc dữ liệu.

Xét máy trạng thái đơn hàng hoàn chỉnh trong mô-đun `workflow` của `code/ch20/src/main.rs`:

```text
MÁY TRẠNG THÁI ĐƠN HÀNG TRONG `code/ch20/src/main.rs`:

   OrderDto ──TryFrom──► Order<Draft> ───validate()──► Order<Validated> ───pay()──► Order<Paid> ───ship()──► Order<Delivered>
   (chưa tin)             (có add_line)   (tính Invoice)    (có thể lặp    (chỉ còn   (thuần túy phát         (chỉ đọc
                              │                 │            khi Err!)     tiến tới)   DomainEvent)          kiểm toán)
                              │                 │
                              ▼ cancel()        ▼ cancel()
                                 Order<Cancelled>
                          (Nhờ trait năng lực `Cancellable`)
```

#### Vì sao Rust thực hiện *Typestate* ưu việt hơn hẳn F#, Haskell, Java hay TypeScript?

Trong các ngôn ngữ dùng bộ thu gom rác (*Garbage Collector*) hoặc không có hệ thống sở hữu tuyến tính (*Affine/Move Semantics*), bạn vẫn có thể tách `DraftOrder` và `PaidOrder` thành hai lớp riêng biệt. Tuy nhiên, sau khi bạn gọi `paid = pay(draft)`, biến `draft` cũ **vẫn sống bình thường trong bộ nhớ**! Một dòng mã lơ đãng phía dưới hoàn toàn có thể gọi tiếp `draft.add_line(free_item)` hoặc `pay(draft)` lần thứ hai dẫn đến **trùng thanh toán (*double-charging*)** hoặc sửa đổi đơn hàng đã tất toán.

Trong Rust, mỗi phương thức chuyển trạng thái nhận **`self` theo giá trị (Move)** — tức đoạt trọn vẹn quyền sở hữu từ tay người gọi. Hãy theo dõi dấu vết quyền **Read (`R`) / Write (`W`) / Own (`O`)** kiểu Aquascope/Brown trên một đơn hàng đi qua toàn bộ vòng đời:

```text
DẤU VẾT QUYỀN TRUY CẬP (R/W/O) & BỐ CỤC STACK/HEAP KHI CHUYỂN TRẠNG THÁI `Order<S>`

Lệnh Rust                                    draft       validated   paid        delivered
                                             Order<Draft> Order<Val> Order<Paid> Order<Deliv>
───────────────────────────────────────────  ──────────  ──────────  ──────────  ────────────
let mut draft = Order::try_from(dto)?;       [ R  W  O ]
draft.add_line(extra_line);                  [ R  W  O ]  (duy nhất Draft có `&mut self` add_line!)

let (validated, ev1) = draft.validate()?;    [ -  -  - ]  [ R  -  O ]
// `draft` BỊ MOVE! Không thể gọi `draft.add_line(...)` hay `draft.validate()` nữa (E0382)!
// `validated` không có hàm `add_line` (E0599), không thể `ship` trực tiếp (E0599)!

let err = validated.pay(card, low).unwrap_err();
                                             [ -  -  - ]  [ -  -  - ]
// `err` chứa lại `err.order: Order<Validated>` [ R - O ] -> không mất đơn khi trả thiếu!

let (paid, ev2) = err.order.pay(tx, full)?;  [ -  -  - ]  [ -  -  - ]  [ R  -  O ]
// `paid` không còn cài `Cancellable` -> gọi `paid.cancel(...)` bị chặn (E0277 / E0599)!

let (delivered, ev3) = paid.ship(tracking);  [ -  -  - ]  [ -  -  - ]  [ -  -  - ] [ R  -  O ]

BỐ CỤC BỘ NHỚ STACK CỦA `Order<S>` TRÊN HỆ 64-BIT (ĐỒNG NHẤT 200 BYTE Ở MỌI TRẠNG THÁI):
┌──────────────┬──────────────┬──────────────┬───────────┬─────────┬─────────────┬──────────┬─────────┬────────────────┐
│ id: OrderId  │ customer:    │ lines:       │ invoice:  │ payment │ paid_amount │ tracking │ cancel_ │ _state:        │
│ (24B)        │ Email (24B)  │ Vec (24B)    │ Option    │ Option  │ Option      │ Option   │ reason  │ PhantomData<S> │
│              │              │              │ (32B)     │ (24B)   │ (16B)       │ (24B)    │ (24B)   │ 0 BYTE!!       │
└──────────────┴──────────────┴──────────────┴───────────┴─────────┴─────────────┴──────────┴─────────┴────────────────┘
```

#### Giải mã cơ chế `PhantomData<S>`, *E0392*, *Drop Check* và hai phương án thiết kế Typestate

Khi viết `pub struct Order<S: OrderState>`, tham số kiểu `S` chỉ dùng để phân biệt trạng thái tại lúc biên dịch — không một trường dữ liệu thật nào lưu giá trị của `S`. Nếu bạn bỏ qua `_state: PhantomData<S>`, trình biên dịch `rustc` lập tức báo lỗi **`E0392: type parameter 'S' is never used`**, bởi trong hệ kiểu Rust mọi tham số kiểu đều phải góp phần xác định mối quan hệ sở hữu, *variance* (tính đồng biến/nghịch biến theo vòng đời) và quy tắc kiểm tra hủy (*Drop Check*) của cấu trúc.

`std::marker::PhantomData<S>` giải quyết điều này với hai đặc tính kỹ thuật then chốt:
1. **Kích thước bằng không (`size_of::<PhantomData<S>>() == 0`, `align_of == 1`)**: Bản thân `PhantomData` là một kiểu ZST thuần túy được trình biên dịch xử lý đặc biệt. Cả các thẻ trạng thái (`struct Draft;`, `struct Paid;`) lẫn `_state: PhantomData<S>` đều **biến mất hoàn toàn ở giai đoạn sinh mã máy LLVM**, không tốn một bit nào trên Stack hay thanh ghi. Kết quả kiểm chứng trực tiếp trong `test_13` của `code/ch20/src/main.rs` xác nhận `size_of::<Order<Draft>>() == size_of::<Order<Delivered>>()` (cùng `200` byte) và `size_of::<Draft>() == 0`.
2. **Chiến lược chọn giữa `PhantomData<S>` vs Trạng thái mang dữ liệu (`state: S`)**: Trong thực chiến Rust, có hai biến thể cài đặt Typestate mà bạn cần biết rõ đánh đổi:
   - *Biến thể A (`PhantomData<S>` + trường dùng chung riêng tư)*: Mọi trạng thái có bố cục bộ nhớ y hệt nhau (`200B`), các phương thức đọc chung như `id()`, `customer()`, `lines()` được viết một lần duy nhất trong `impl<S: OrderState> Order<S>`, đổi lại các trường đặc thù theo pha (`invoice`, `payment`, `tracking_code`) phải lưu dạng `Option` nội bộ (tuy nhiên vẫn an toàn tuyệt đối vì tính riêng tư khóa chặt quyền truy cập và mọi bất biến đều được bảo chứng tại phương thức chuyển pha).
   - *Biến thể B (Lưu trực tiếp `state: S` mang payload riêng)*: Mỗi struct trạng thái tự ôm dữ liệu của riêng pha đó — ví dụ `struct Validated { invoice: Invoice }` và `struct Paid { invoice: Invoice, payment: PaymentMethod }` — giúp xóa sạch cả những `Option` nội bộ, giảm kích thước `Order<Draft>` xuống gọn nhẹ hơn hẳn khi chỉ ở pha nháp, nhưng các trạng thái khác nhau sẽ có `size_of` khác nhau và đòi hỏi `OrderState` cung cấp hàm truy xuất nếu muốn dùng chung hành vi. Hiểu rõ cả hai biến thể giúp bạn chọn đúng công cụ cho từng bài toán kiến trúc!
   - *(Lưu ý nâng cao về `PhantomData`)*: `PhantomData<S>` báo cho `rustc` giả định rằng `Order<S>` *sở hữu* một giá trị kiểu `S` (kéo theo tự động cài đặt `Send`/`Sync` theo `S` và tính đồng biến). Với các thẻ đánh dấu ZST đơn giản như `Draft`, `Paid` (vốn tự động `Send + Sync + Copy`), `PhantomData<S>` hoạt động hoàn hảo; nếu sau này bạn thiết kế kiểu chứa tham số `T` tổng quát mà không muốn bị ràng buộc sở hữu hay `Drop Check` của `T`, bạn có thể dùng `PhantomData<fn() -> T>`.

#### Ba kỹ thuật nâng cấp *Typestate* lên chuẩn sản xuất (*Production-Grade*)

1. **Niêm phong trait trạng thái (*Sealed Trait Pattern*)**: Nếu bạn chỉ khai báo `pub trait OrderState {}` và `pub struct Order<S: OrderState>`, bất kỳ người dùng nào ở mô-đun bên ngoài đều có thể tự viết `struct HackState; impl OrderState for HackState {}` rồi nhồi vào `Order<HackState>`, phá vỡ tính khép kín của máy trạng thái. Bằng cách định nghĩa một mô-đun con riêng tư `mod sealed { pub trait Sealed {} }` rồi yêu cầu `pub trait OrderState: sealed::Sealed {}`, không ai ngoài mô-đun `workflow` có thể cài đặt `Sealed`, khiến tập hợp năm trạng thái (`Draft`, `Validated`, `Paid`, `Delivered`, `Cancelled`) **đóng kín hoàn toàn lúc biên dịch**.
2. **Trait năng lực cho chuyển nhánh chung (`Cancellable`)**: Thay vì chỉ biết đi một đường thẳng hoặc phải sao chép hàm `cancel()` lặp lại vào cả `impl Order<Draft>` và `impl Order<Validated>`, bạn khai báo một trait đánh dấu `pub trait Cancellable: OrderState {}` và chỉ cài đặt nó cho `Draft` và `Validated`. Khi viết `impl<S: Cancellable> Order<S> { pub fn cancel(self, reason: CancelReason) -> (Order<Cancelled>, DomainEvent) { ... } }`, cả hai trạng thái chưa thu tiền tự động chia sẻ đúng một hàm `cancel` không trùng lặp mã, còn `Order<Paid>` và `Order<Delivered>` bị trình biên dịch tước bỏ quyền hủy trực tiếp ngay từ vòng kiểm kiểu!
3. **Phục hồi lỗi khi chuyển pha thất bại (`TransitionError<S>`)**: Đây là một cái bẫy rất hay gặp khi mới viết Typestate. Xét hàm `pay(self, method, tendered)`. Nếu chữ ký là `Result<Order<Paid>, DomainError>` và khách hàng chuyển thiếu tiền (`tendered < total_payable`), hàm `pay` **đã nuốt mất `self` rồi mới trả `Err(DomainError)`** — nghĩa là toàn bộ giỏ hàng `Order<Validated>` vừa bị hủy bỏ ngay tại chỗ, người gọi không còn biến `order` để thử quẹt lại thẻ khác! Giải pháp chuẩn mực (tương tự `std::io::IntoInnerError` trong thư viện chuẩn Rust) là gói cả `order: Order<S>` vào kiểu lỗi `Box<TransitionError<Validated>>` (`TransitionError<Validated> { pub order: Order<Validated>, pub error: DomainError }`): khi thanh toán thiếu tiền, người gọi nhận lại nguyên vẹn `err.order` ở đúng trạng thái `Order<Validated>` để thử lại hoặc chuyển sang nhánh `cancel()`, đồng thời bọc `Box` giúp biến thể `Err` chỉ tốn `8` byte con trỏ thay vì làm phình kích thước `Result` trên Stack ở nhánh thành công.

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Quan sát đoạn mã dùng API `workflow` của `code/ch20/src/main.rs` dưới đây và xác định chính xác kết quả biên dịch/chạy ở bốn vị trí `(1)`, `(2)`, `(3)` và `(4)`:

```rust,ignore
struct CustomState;
// Giả sử viết ở mô-đun bên ngoài `workflow`:
impl workflow::OrderState for CustomState {}                   // (1)

fn process(mut draft: Order<Draft>, tracking: TrackingCode, reason: CancelReason) {
    let (validated, _) = draft.validate().unwrap();
    println!("Số dòng: {}", draft.line_count());               // (2)

    let res = validated.pay(PaymentMethod::Cash, Money::vnd(1));
    if let Err(err) = res {
        let (_cancelled, _) = err.order.cancel(reason);        // (3)
    }
    let _shipped = validated.ship(tracking);                   // (4)
}
```

- **Phân tích**:
  - **Vị trí `(1)` BỊ CHẶN (`E0277` / `E0603`)**: `OrderState` đòi siêu trait `sealed::Sealed`, mà `mod sealed` là mô-đun riêng tư nằm trong `workflow`. Mã bên ngoài không thể chạm tới `sealed::Sealed` để tự cài `OrderState` cho `CustomState`.
  - **Vị trí `(2)` BỊ CHẶN (`E0382: borrow of moved value: 'draft'`)**: Lệnh `draft.validate()` nhận `self` theo giá trị (Move), đoạt quyền sở hữu của `draft` để tạo ra `Order<Validated>`. Mọi nỗ lực đọc `draft.line_count()` sau bước chuyển trạng thái đều bị Borrow Checker chặn đứng.
  - **Vị trí `(3)` HỢP LỆ HOÀN TOÀN**: Vì `pay(...)` trả về `Box<TransitionError<Validated>>`, nhánh `Err(err)` cho phép đọc và di chuyển `err.order` trực tiếp ra khỏi `Box` với kiểu `Order<Validated>`. Do `Validated` có cài trait `Cancellable`, gọi `err.order.cancel(reason)` chuyển sang `Order<Cancelled>` hợp lệ tuyệt đối!
  - **Vị trí `(4)` BỊ CHẶN CÙNG LÚC HAI LỖI (`E0599` và `E0382`)**: Thứ nhất, `Order<Validated>` không có phương thức `ship` (`E0599`, chỉ `Order<Paid>` mới có); thứ hai, biến `validated` đã bị di chuyển vào lời gọi `validated.pay(...)` ngay phía trên (`E0382`).
</details>

---

### 5. Biên Hệ thống: DTO vs Miền, `TryFrom` Tích lũy Lỗi (*Applicative*) & Lõi Thuần túy — Vỏ Mệnh lệnh

Bức tranh hệ thống hoàn chỉnh kết nối toàn bộ bốn lớp của `code/ch20/src/main.rs` theo dòng dữ liệu một chiều từ ngoài vào trong rồi mới đẩy tác dụng phụ trở ra rìa:

```text
LUỒNG DỮ LIỆU & KIỂM SOÁT TÁC DỤNG PHỤ: BIÊN HỆ THỐNG → LÕI THUẦN TÚY → VỎ MỆNH LỆNH

   [Thế giới ngoài: JSON / HTTP / CLI]
   Dữ liệu thô, có thể thiếu, sai định dạng, ác ý
                 │
                 ▼  (1) Giải mã vào DTO khoan dung (`OrderDto`, `OrderLineDto`: toàn String, u32, u64)
   ┌───────────────────────────────────────────────────────────────────────┐
   │  CỔNG BIÊN HỆ THỐNG (`TryFrom<OrderDto> for Order<Draft>`)            │
   │  · Phân tích từng trường bằng Smart Constructor (không ngắn mạch `?`) │
   │  · Tích lũy MỌI lỗi thành `Vec<DomainError>` (Applicative, Ch. 19)    │
   └─────────────┬──────────────────────────────────────┬──────────────────┘
                 │ Err(Vec<DomainError>)                │ Ok(Order<Draft>)
                 ▼                                      ▼
       [Vỏ trả lỗi 400 hàng loạt]       ┌───────────────────────────────────────────────┐
                                        │  LÕI THUẦN TÚY (Functional Core)              │
                                        │  · Không I/O, không đồng hồ, không ngẫu nhiên │
                                        │  · Kiểm quy tắc liên dòng (`validate()`)      │
                                        │  · Tính `Invoice` bằng `checked_*`            │
                                        │  · Chuyển Typestate -> trả `DomainEvent` thuần│
                                        └───────────────────────┬───────────────────────┘
                                                                │ (Order<Next>, DomainEvent)
                                                                ▼
                                        ┌───────────────────────────────────────────────┐
                                        │  VỎ MỆNH LỆNH (Imperative Shell)              │
                                        │  · Đọc `Vec<DomainEvent>`                     │
                                        │  · In màn hình (`println!`), gửi mail, ghi DB │
                                        └───────────────────────────────────────────────┘
```

#### Tách biệt hai tầng thẩm định: Cổng phân tích `TryFrom` vs Quy tắc tập hợp `validate()`

Tại sao chúng ta không gộp luôn kiểm tra "đơn không rỗng" và "tối đa 20 dòng" vào bên trong `TryFrom<OrderDto>` mà lại tách thành hai pha `TryFrom -> Order<Draft>` rồi mới `Draft::validate() -> Order<Validated>`? Câu trả lời nằm ở hai nhu cầu nghiệp vụ khác nhau của vòng đời dữ liệu:

1. **Pha 1 tại ranh giới `TryFrom<OrderDto> for Order<Draft>` — Phân tích cấu trúc nguyên tử bằng *Applicative***:
   Khi khách hàng gửi một biểu mẫu đơn hàng từ trình duyệt hay ứng dụng di động chứa đồng thời sai `id`, sai `email`, tên sản phẩm rỗng ở dòng `1`, và giá tràn số ở dòng `2`, việc dùng toán tử `?` (ngắn mạch *Monad* ở [Chương 19](./chuong_19.md)) là trải nghiệm cực tệ: người dùng sửa xong `id`, gửi lại mới bị báo lỗi `email`, sửa xong `email` lại bị báo tiếp lỗi dòng `1`. `TryFrom<OrderDto>` kiểm tra độc lập từng trường và từng dòng hàng rồi gom toàn bộ vào `Vec<DomainError>`, trả về tất cả lỗi trong một lần gọi duy nhất. Ở pha nháp (`Draft`), một giỏ hàng hoàn toàn có thể khởi đầu chưa đủ điều kiện thanh toán hoặc cần được bổ sung thêm món qua `draft.add_line(...)` trước khi chốt đơn.
2. **Pha 2 tại `Order<Draft>::validate(self)` — Bất biến toàn cục của thực thể hợp nhất (*Aggregate Invariants*)**:
   Khi người dùng bấm nút chốt đơn thanh toán, các quy tắc mang tính tập hợp — đơn phải có ít nhất `1` dòng (`EmptyOrder`), không vượt quá `MAX_LINES = 20` (`OrderTooLarge`), và tổng cộng `checked_add` toàn bộ thành tiền cộng phí ship không tràn `u64` — mới được thẩm định một lần. Thành quả của phép kiểm định này không chỉ là thẻ kiểu `Order<Validated>`, mà còn là hóa đơn bất biến `Invoice` được gắn chặt bên trong đơn hàng (và phát ra `DomainEvent::OrderValidated`). Từ khoảnh khắc chuyển sang `Order<Validated>`, phương thức `add_line` không còn tồn tại nữa: không một dòng mã nào có thể sửa trộm giỏ hàng sau khi đã chốt giá!

#### Tại sao phải đẩy cả `println!` ra khỏi `Order<Paid>::ship()` sang `DomainEvent`?

Trong mã nguồn sơ khai, nhiều lập trình viên đặt thẳng câu lệnh `println!("Gửi email tới {}...", ...)` hoặc lời gọi khách hàng HTTP gửi thư ngay bên trong phương thức `Order<Paid>::ship(...)`. Thiết kế đó **phá vỡ lời hứa của Lõi Thuần túy**: hàm nghiệp vụ bỗng nhiên phụ thuộc vào luồng xuất chuẩn hoặc mạng, không thể chạy kiểm thử song song sạch sẽ nếu muốn xác minh nội dung thư gửi đi, và trộn lẫn logic chuyển trạng thái với logic định dạng thông báo.

Giải pháp chuẩn mực của kiến trúc **Lõi Thuần túy — Vỏ Mệnh lệnh** là mẫu **"Sự kiện dưới dạng Dữ liệu (*Events as Data*)"**: hàm `ship(self, tracking_code)` trong `workflow` hoàn toàn thuần túy — nó nhận giá trị, chuyển `Order<Paid>` thành `Order<Delivered>` và trả kèm một giá trị enum `DomainEvent::OrderShipped { order_id, customer, tracking_code }`. Lõi thuần túy không hề biết `println!`, không biết máy chủ SMTP hay bảng cơ sở dữ liệu là gì. Sau khi lõi xử lý xong và trả về tập `Vec<DomainEvent>`, lớp **Vỏ Mệnh lệnh (`shell::dispatch_events`)** mới nhận mảng sự kiện đó để in ra màn hình hoặc chuyển tiếp tới các hệ thống ngoại vi. Nhờ vậy, `100%` quy tắc định giá, giảm giá, ngưỡng miễn phí ship, kiểm tra thanh toán và phát sinh sự kiện có thể được kiểm thử tốc độ ánh sáng mà không cần bất kỳ cơ sở dữ liệu hay thư viện giả lập (*mock*) nào ([Chương 55](./chuong_55.md)).

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Một thành viên trong nhóm đề xuất "rút gọn" mô-đun `boundary` và `workflow` theo hai cách sau:
1. Dùng trực tiếp kiểu miền `Email`, `ProductName`, `Quantity` và `Order<Draft>` để giải mã thẳng từ JSON của người dùng thay vì tách `OrderDto` riêng; khi phân tích bên trong `TryFrom`, dùng toán tử `?` cho gọn thay vì `Vec<DomainError>`.
2. Trong `Order<Paid>::ship`, gọi thẳng `send_confirmation_email(&self.customer, &tracking_code)` qua mạng để khỏi phải tạo thêm `enum DomainEvent`.

Hãy phân tích hai hệ quả nghiêm trọng của từng đề xuất trên trong hệ thống thực tế.

- **Phân tích**:
  1. **Gộp DTO vào Miền & dùng `?`**: Thứ nhất, cấu trúc JSON từ client (vốn phẳng, dễ đổi tên trường, hoặc chứa kiểu thô như `String` chưa chuẩn hóa) bị trói chặt vào mô hình nghiệp vụ nội bộ: chỉ cần đổi cách lưu `Order<Draft>` hay thêm trạng thái nội bộ là phá vỡ hợp đồng API bên ngoài. Thứ hai, toán tử `?` ngăn mạch ngay tại lỗi đầu tiên, khiến giao diện người dùng không nhận được danh sách đầy đủ các ô nhập sai trong một lần gửi — làm mất hoàn toàn lợi thế *Applicative* của cổng biên.
  2. **Nhúng I/O (`send_confirmation_email`) vào `Order<Paid>::ship`**: Làm ô nhiễm toàn bộ lõi thuần túy bằng tác dụng phụ mạng. Mọi bài kiểm thử đơn vị cho máy trạng thái bỗng phải dựng máy chủ giả lập hoặc trait tiêm phụ thuộc, dễ gặp lỗi không tất định (mất mạng, timeout), và không thể tách bạch rạch ròi thời điểm chuyển trạng thái trong RAM với thời điểm ghi nhật ký hay gửi thông báo ở vỏ mệnh lệnh.
</details>

---

### 6. Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

| Khía cạnh thiết kế | `C / C++` | `Python / JavaScript / Go` | `Rust 2024` |
|---|---|---|---|
| **Kiểu bọc bảo vệ đơn vị** | `typedef` chỉ là bí danh mềm — gán chéo `Email` và `OrderId` vẫn biên dịch | Python/JS: bọc class tốn đối tượng Heap; Go: `type Email string` nhưng không ẩn hàm dựng nếu không tách package | `#[repr(transparent)] struct Email(String)` trong `mod`: tách kiểu **100%**, **0 byte** phụ trội |
| **Triệt tiêu tổ hợp vô nghĩa** | C `enum` chỉ là số nguyên; C++ `std::variant` cồng kềnh và kiểm tra kiểu lúc dùng `std::get` | Python/JS: phụ thuộc kỷ luật runtime `if`; Go: không có Sum Type thuần (phải giả lập bằng `interface` + struct) | Kiểu Tổng `enum` + `match` vét cạn ép xử lý đủ mọi nhánh lúc biên dịch |
| **Typestate & Chống dùng lại trạng thái cũ** | `std::move` trong C++ vẫn để biến cũ ở trạng thái *valid-but-unspecified* — gọi tiếp là UB/lỗi logic! | Mọi tham chiếu trỏ chung Heap qua GC; giữ lại tham chiếu `draft` sau khi `pay()` vẫn chạy lọt | **Quyền sở hữu (`Move`) + `PhantomData<S>` + `Sealed Trait`**: dùng biến cũ bị chặn ngay với `E0382`, **0 byte** runtime |
| **Biên hệ thống & Tích lũy lỗi** | Dễ rơi vào *Shotgun Parsing* kiểm tra độ dài rải rác bằng con trỏ thô | Dễ để chuỗi/dict thô đi sâu vào tận tầng tính toán nghiệp vụ | `TryFrom<Dto> -> Result<Domain, Vec<Err>>` gom toàn bộ lỗi ngay tại ranh giới |
| **Lõi thuần túy — Vỏ mệnh lệnh** | Khó kiểm soát hàm tự ý gọi I/O hoặc thay đổi biến toàn cục ẩn | Thường chèn hàm gọi DB/HTTP trực tiếp vào service/method bằng mocking runtime | Tham chiếu `&self` bất biến + kiểu dữ liệu `DomainEvent` tách sạch lõi thuần túy không cần mock |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Dùng trường `bool` kết hợp `Option` để mô tả máy trạng thái trong một `struct`**:
   - ❌ **Đối mẫu**: `struct Order { is_paid: bool, is_shipped: bool, tracking: Option<String>, cancel_reason: Option<String> }` — tạo ra hàng loạt tổ hợp mâu thuẫn (`is_paid = false, is_shipped = true` hoặc vừa giao vừa có lý do hủy) buộc mọi hàm phải viết nhánh kiểm tra phòng thủ.
   - ✅ **Chuẩn mực**: Tách các biến thể loại trừ nhau thành **Kiểu Tổng `enum`** (như `PaymentMethod`) và nâng vòng đời quy trình lên **Typestate** (`Order<Draft>`, `Order<Validated>`, `Order<Paid>`, `Order<Delivered>`, `Order<Cancelled>`).
2. **Để trường bên trong kiểu bọc là `pub` hoặc bỏ chung cùng mô-đun với mã gọi**:
   - ❌ **Đối mẫu**: `pub struct Email(pub String);` — bất kỳ chỗ nào cũng viết được `Email("".into())`, vô hiệu hóa hoàn toàn hàm `Email::parse`.
   - ✅ **Chuẩn mực**: Đặt kiểu bọc trong `mod domain` tách biệt, giữ trường nội bộ **riêng tư** (`pub struct Email(String);`), gắn `#[repr(transparent)]`, chỉ cung cấp `parse` trả `Result` và hàm đọc bất biến (`as_str`, `value`).
3. **Dùng toán tử `?` trên DTO đa trường và nuốt mất `self` khi chuyển pha thất bại**:
   - ❌ **Đối mẫu**: Dùng `?` làm rơi mất các lỗi ở dòng hàng thứ hai trở đi; hoặc viết `fn pay(self) -> Result<Order<Paid>, DomainError>` khiến đơn hàng bị tiêu hủy luôn nếu khách nhập nhầm số tiền hoặc thẻ lỗi.
   - ✅ **Chuẩn mực**: Cài `TryFrom<OrderDto>` với `type Error = Vec<DomainError>` để báo đủ mọi lỗi một lượt, và trả về `Box<TransitionError<Validated>>` để người gọi khôi phục nguyên vẹn đơn hàng khi thất bại có thể thử lại mà không làm phình `Result`.
4. **Thực thi I/O (`println!`, đồng hồ, HTTP) ngay bên trong hàm chuyển trạng thái miền**:
   - ❌ **Đối mẫu**: Đặt lệnh gửi email hay ghi log thẳng vào `Order<Paid>::ship(...)`, khiến lõi nghiệp vụ mất tính minh bạch tham chiếu.
   - ✅ **Chuẩn mực**: Hàm chuyển pha trong lõi thuần túy trả về `(Order<Delivered>, DomainEvent)` dưới dạng giá trị dữ liệu sạch, để lớp vỏ mệnh lệnh `shell::dispatch_events` ở rìa ngoài thực hiện toàn bộ tác dụng phụ.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Hãy tự biên dịch và chạy năm thí nghiệm độc lập tăng dần dưới đây bằng `rustc --edition 2024` để kiểm chứng từng cơ chế từ đại số kiểu, kiểu bọc, Typestate niêm phong cho tới lõi thuần túy phát sự kiện:

### Thí nghiệm 1: Đếm Trạng thái & Thay Struct Tích Lỗi Bằng Enum Tổng

```rust
use std::mem::size_of;

// Kiểu tích dễ sinh trạng thái vô nghĩa: 2 × 2 = 4 chế độ, có tổ hợp phi lý.
struct BadCoupon {
    has_percent: bool,
    percent_off: Option<u8>,
}

// Kiểu tổng chuẩn xác: 1 + 1 + 256 -> mọi nhánh đều có nghĩa 100%.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DiscountRule {
    None,
    FreeShipping,
    PercentOff(u8),
}

fn apply_rule(subtotal: u64, rule: DiscountRule) -> u64 {
    match rule {
        DiscountRule::None => subtotal,
        DiscountRule::FreeShipping => subtotal.saturating_sub(30_000),
        DiscountRule::PercentOff(pct) => subtotal - (subtotal * u64::from(pct.min(100)) / 100),
    }
}

fn main() {
    let _legacy = BadCoupon { has_percent: true, percent_off: None }; // Biên dịch trót lọt dù vô lý!
    assert_eq!(apply_rule(200_000, DiscountRule::None), 200_000);
    assert_eq!(apply_rule(200_000, DiscountRule::FreeShipping), 170_000);
    assert_eq!(apply_rule(200_000, DiscountRule::PercentOff(15)), 170_000);
    println!(
        "size_of::<DiscountRule>() = {}B (nhỏ gọn, 0 trạng thái thừa)",
        size_of::<DiscountRule>()
    );
}
```

### Thí nghiệm 2: Kiểu bọc `#[repr(transparent)]`, Ranh giới `mod` & *Parse, Don't Validate*

```rust
mod catalog {
    #[repr(transparent)]
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Sku(String);

    #[repr(transparent)]
    #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
    pub struct DiscountPct(u8);

    impl Sku {
        pub fn parse(raw: &str) -> Result<Self, &'static str> {
            let norm = raw.trim().to_uppercase();
            if norm.len() < 4 || !norm.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
                return Err("SKU phải dài >= 4 và chỉ chứa A-Z, 0-9, '-'");
            }
            Ok(Self(norm))
        }
        pub fn as_str(&self) -> &str {
            &self.0
        }
    }

    impl DiscountPct {
        pub fn parse(pct: u8) -> Result<Self, &'static str> {
            if pct > 90 {
                return Err("chiết khấu không vượt quá 90%");
            }
            Ok(Self(pct))
        }
        pub const fn value(self) -> u8 {
            self.0
        }
    }
}

use catalog::{DiscountPct, Sku};
use std::mem::{align_of, size_of};

// Hàm tầng lõi nhận kiểu đã công chứng: không cần `if` kiểm tra lại!
fn quote_price(sku: &Sku, base: u64, pct: DiscountPct) -> String {
    let final_price = base - (base * u64::from(pct.value()) / 100);
    format!("{} -> {} đ (giảm {}%)", sku.as_str(), final_price, pct.value())
}

fn main() {
    assert!(Sku::parse("ab").is_err());
    assert!(DiscountPct::parse(95).is_err());

    let sku = Sku::parse("  kb-mech-01 ").unwrap();
    let pct = DiscountPct::parse(20).unwrap();
    assert_eq!(size_of::<Sku>(), size_of::<String>());
    assert_eq!(align_of::<DiscountPct>(), align_of::<u8>());
    assert_eq!(size_of::<DiscountPct>(), 1);

    println!("{}", quote_price(&sku, 1_000_000, pct));
}
```

### Thí nghiệm 3: *Typestate* với `PhantomData<S>`, *Sealed Trait* & `0` Byte Chi phí

```rust
mod docs {
    use std::marker::PhantomData;

    mod sealed {
        pub trait Sealed {}
    }
    pub trait DocState: sealed::Sealed {}

    pub struct Draft;
    pub struct Reviewed;
    pub struct Published;

    impl sealed::Sealed for Draft {}
    impl sealed::Sealed for Reviewed {}
    impl sealed::Sealed for Published {}
    impl DocState for Draft {}
    impl DocState for Reviewed {}
    impl DocState for Published {}

    pub struct Document<S: DocState> {
        title: String,
        reviewer: Option<String>,
        _state: PhantomData<S>,
    }

    impl<S: DocState> Document<S> {
        pub fn title(&self) -> &str {
            &self.title
        }
    }

    impl Document<Draft> {
        pub fn new(title: &str) -> Self {
            Self { title: title.to_string(), reviewer: None, _state: PhantomData }
        }
        pub fn approve(self, reviewer: &str) -> Result<Document<Reviewed>, &'static str> {
            if reviewer.trim().is_empty() {
                return Err("thiếu tên người duyệt");
            }
            Ok(Document {
                title: self.title,
                reviewer: Some(reviewer.trim().to_string()),
                _state: PhantomData,
            })
        }
    }

    impl Document<Reviewed> {
        pub fn publish(self) -> Document<Published> {
            Document { title: self.title, reviewer: self.reviewer, _state: PhantomData }
        }
    }

    impl Document<Published> {
        pub fn reviewer(&self) -> &str {
            self.reviewer.as_deref().unwrap_or("")
        }
    }
}

use docs::{Document, Draft, Published};
use std::marker::PhantomData;
use std::mem::size_of;

fn main() {
    assert_eq!(size_of::<Draft>(), 0);
    assert_eq!(size_of::<PhantomData<Published>>(), 0);
    assert_eq!(size_of::<Document<Draft>>(), size_of::<Document<Published>>());

    let draft = Document::new("Đặc tả API v2");
    let reviewed = draft.approve("Minh Trần").unwrap();
    let published = reviewed.publish();
    println!("Xuất bản '{}' (duyệt bởi {})", published.title(), published.reviewer());
}
```

### Thí nghiệm 4: Trait Năng lực `Cancellable` & Phục hồi Lỗi `TransitionError<S>`

```rust
use std::marker::PhantomData;

trait BookingState {}
trait Cancellable: BookingState {}

#[derive(Debug)]
struct Reserved;
#[derive(Debug)]
struct Confirmed;
#[derive(Debug)]
struct Cancelled;

impl BookingState for Reserved {}
impl BookingState for Confirmed {}
impl BookingState for Cancelled {}
impl Cancellable for Reserved {}

#[derive(Debug)]
struct Booking<S: BookingState> {
    code: String,
    balance_due: u64,
    _s: PhantomData<S>,
}

#[derive(Debug)]
struct PayFail {
    booking: Booking<Reserved>,
    reason: &'static str,
}

impl Booking<Reserved> {
    fn new(code: &str, due: u64) -> Self {
        Self { code: code.to_string(), balance_due: due, _s: PhantomData }
    }
    fn confirm_pay(self, paid: u64) -> Result<Booking<Confirmed>, PayFail> {
        if paid < self.balance_due {
            return Err(PayFail { booking: self, reason: "số tiền chưa đủ" });
        }
        Ok(Booking { code: self.code, balance_due: 0, _s: PhantomData })
    }
}

impl<S: Cancellable> Booking<S> {
    fn cancel(self) -> Booking<Cancelled> {
        Booking { code: self.code, balance_due: self.balance_due, _s: PhantomData }
    }
}

fn main() {
    let b = Booking::new("BK-77", 500_000);
    // Trả thiếu 200k -> KHÔNG mất `b` nhờ PayFail trả lại!
    let failed = match b.confirm_pay(200_000) {
        Ok(_) => unreachable!(),
        Err(f) => f,
    };
    println!("Thất bại tạm thời ({}): thử lại với {}", failed.reason, failed.booking.code);

    // Có thể thử trả đủ trên `failed.booking`, hoặc hủy qua trait `Cancellable`
    let confirmed = failed.booking.confirm_pay(500_000).unwrap();
    assert_eq!(confirmed.balance_due, 0);

    let b2 = Booking::new("BK-78", 100_000);
    let cancelled = b2.cancel();
    println!("Đơn {} đã chuyển sang trạng thái hủy", cancelled.code);
}
```

### Thí nghiệm 5: Cổng `TryFrom` Tích lũy Lỗi & Lõi Thuần túy Phát `DomainEvent`

```rust
use std::convert::TryFrom;

struct RawTransferDto {
    from_acct: String,
    amount: u64,
}

#[derive(Debug)]
struct ValidTransfer {
    from_acct: String,
    amount: u64,
}

#[derive(Debug, PartialEq, Eq)]
enum TransferEvent {
    Debited { acct: String, amount: u64 },
}

impl TryFrom<RawTransferDto> for ValidTransfer {
    type Error = Vec<&'static str>;

    fn try_from(dto: RawTransferDto) -> Result<Self, Self::Error> {
        let mut errs = Vec::new();
        let acct = dto.from_acct.trim().to_string();
        if acct.len() < 4 {
            errs.push("mã tài khoản quá ngắn");
        }
        if dto.amount == 0 {
            errs.push("số tiền phải dương");
        }
        if errs.is_empty() {
            Ok(Self { from_acct: acct, amount: dto.amount })
        } else {
            Err(errs)
        }
    }
}

// Lõi thuần túy: 0 I/O, chỉ nhận giá trị và trả sự kiện dữ liệu
fn execute_pure(tx: ValidTransfer) -> TransferEvent {
    TransferEvent::Debited { acct: tx.from_acct, amount: tx.amount }
}

fn main() {
    let bad = RawTransferDto { from_acct: "A1".into(), amount: 0 };
    assert_eq!(ValidTransfer::try_from(bad).unwrap_err().len(), 2);

    let good = RawTransferDto { from_acct: " ACC-9901 ".into(), amount: 250_000 };
    let valid = ValidTransfer::try_from(good).unwrap();
    let event = execute_pure(valid);
    // Vỏ mệnh lệnh mới chịu trách nhiệm in/log/gửi mạng:
    println!("[SHELL] Phát sự kiện: {:?}", event);
}
```

> **Mã nguồn chuẩn thực hành đầy đủ (`code/ch20/src/main.rs`)**: Cài đặt hoàn chỉnh **Quy trình Tiếp nhận Đơn hàng** không dùng mã không an toàn (`#![forbid(unsafe_code)]`), `0` `#[allow(dead_code)]`, chạy tất định ngoại tuyến thuần `std` cùng **25 unit tests** (`test_01`..`test_25`). Chạy `cd code && cargo run -p ch20` và `cd code && cargo test -p ch20` để kiểm chứng toàn bộ.

### Giải phẫu Kiến trúc Crate `ch20` & Bất biến Cần Kiểm chứng

Crate `code/ch20/src/main.rs` chia quy trình tiếp nhận đơn hàng thành bốn mô-đun có ranh giới trách nhiệm rành mạch và xuất lại toàn bộ API công khai tại gốc crate (`pub use boundary::*; pub use domain::*; pub use shell::*; pub use workflow::*;`):

1. **Mô-đun `domain` (Phòng công chứng & Bất biến dữ liệu nguyên tử)**:
   - Cung cấp chín kiểu bọc `#[repr(transparent)]` với trường nội bộ riêng tư: `OrderId` (`3..=32` ký tự ASCII `[A-Za-z0-9_-]`), `Email` (chuẩn hóa chữ thường, đúng `1` ký tự `@`, nhãn tên miền không rỗng), `ProductName` (đếm `1..=50` ký tự Unicode qua `.chars().count()`, chặn ký tự điều khiển), `Quantity` (`1..=1_000`, `Copy`, `4` byte), `Money` (`u64` đồng, cung cấp `checked_add`, `checked_sub`, `checked_mul`), `TransactionId`, `CardLastFour` (`[u8; 4]` cố định `4` byte trên Stack, `0` Heap), `TrackingCode` và `CancelReason` (`test_01`..`test_12`).
   - Kiểu tổng `PaymentMethod` (`Cash`, `Transfer { transaction_id }`, `Card { last_four }`) khóa chặt hai biến thể thanh toán bằng chính các kiểu bọc đã công chứng, xóa sạch tổ hợp vô nghĩa. Kiểu tích `OrderLine` kiểm chứng phép nhân `unit_price.checked_mul(quantity.value())` ngay tại `OrderLine::new`, bảo đảm `line_total()` không bao giờ tràn số.
2. **Mô-đun `workflow` (Typestate Niêm phong & Lõi Thuần túy)**:
   - Khóa năm thẻ trạng thái ZST `0` byte (`Draft`, `Validated`, `Paid`, `Delivered`, `Cancelled`) bằng mô-đun riêng tư `mod sealed` và siêu trait `OrderState: sealed::Sealed`, chứng minh qua `test_13` rằng `size_of::<Order<Draft>>() == size_of::<Order<Delivered>>()`.
   - Tách rõ quyền hạn theo pha: chỉ `Order<Draft>` mới có `add_line(&mut self, ...)`; gọi `validate(self)` kiểm tra đơn không rỗng, `<= MAX_LINES` (`20`), tính `Invoice` bằng `calculate_invoice` (dùng `discount_for` chống tràn trung gian ngay cả ở `u64::MAX` và `shipping_fee` miễn phí từ `500_000 đ`) rồi trả `(Order<Validated>, DomainEvent::OrderValidated)` (`test_16`..`test_21`).
   - `Order<Validated>::pay(self, method, tendered)` kiểm chứng `tendered >= invoice.total_payable` và trả về `Box<TransitionError<Validated>>` nếu trả thiếu để người gọi không mất đơn hàng mà vẫn giữ gọn kích thước `Result` (`test_22`). `Order<Paid>::ship(self, tracking_code)` hoàn toàn thuần túy, không chứa bất kỳ lệnh I/O nào mà trả về `(Order<Delivered>, DomainEvent::OrderShipped)` (`test_23`). Trait năng lực `Cancellable` cho phép gọi `.cancel(reason)` chung cho cả `Draft` và `Validated` trong khi chặn tuyệt đối ở `Paid` và `Delivered` (`test_24`).
3. **Mô-đun `boundary` & `shell` (Biên DTO `TryFrom` & Vỏ Mệnh lệnh)**:
   - `TryFrom<OrderDto> for Order<Draft>` thu gom **tất cả** `DomainError` từ mã đơn, email và mọi dòng hàng (`test_14`, `test_15`). Lớp vỏ `shell::format_event` và `shell::dispatch_events` cô lập toàn bộ hoạt động xuất chuỗi và in ra màn hình ở rìa ngoài cùng (`test_25`).

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục nhanh |
|---|---|---|---|
| **E0603** | `tuple struct constructor 'Email' is private` | **Lỗi bảo vệ mong muốn!** Mã ngoài `mod domain` cố dựng trực tiếp `Email(...)` vượt qua cổng công chứng. | Gọi `Email::parse(...)` hoặc đi qua `TryFrom<OrderDto>`. Tuyệt đối không gắn `pub` cho trường bên trong. |
| **E0616** | `field '0' of struct 'Email' is private` | Mã bên ngoài cố đọc hoặc gán thẳng trường ẩn của kiểu bọc hay trường của `Order<S>`. | Dùng các phương thức đọc an toàn (`as_str()`, `value()`, `id()`, `invoice()`) thay vì chạm vào ruột dữ liệu. |
| **E0599** | `no method named 'ship' found for struct 'Order<Draft>'` | **Lỗi bảo vệ mong muốn!** Typestate đang ngăn gọi phương thức sai trạng thái (vd `ship` trên `Draft`, hay `add_line` trên `Paid`). | Đi đúng chuỗi chuyển trạng thái: `validate()` → `pay(...)` → `ship(...)`, hoặc chỉnh dòng hàng ở `Draft`. |
| **E0382** | `use of moved value: 'draft'` (hoặc `borrow of moved value`) | Hàm chuyển pha nhận `self` theo giá trị (Move) nên biến trạng thái cũ đã bị tiêu thụ vĩnh viễn. | Luôn dùng giá trị trả về ở pha mới; với lỗi phục hồi được như `pay`, nhận lại `err.order` từ `TransitionError`. |
| **E0392** | `type parameter 'S' is never used` | Khai báo `struct Order<S>` nhưng không có trường nào mang `S`. | Thêm trường `_state: PhantomData<S>` để gắn thẻ trạng thái ở cấp kiểu với chi phí `0` byte. |
| **E0277** | `the trait bound 'FakeState: OrderState' is not satisfied` | Cố nhét một kiểu trạng thái tự chế hoặc gọi `cancel()` trên `Order<Paid>` không cài `Cancellable`. | Chỉ dùng các thẻ trạng thái chuẩn trong `workflow` (`Draft`, `Validated`, `Paid`, `Delivered`, `Cancelled`). |

### Chẩn đoán Thực tế: Khi `rustc` Chặn Vượt Rào Kiểu bọc (`E0603`), Trạng thái Lạ (`E0277`), Nhảy Cóc (`E0599`) & Dùng Sau Move (`E0382`)

Đoạn mã minh họa dưới đây cố tình vi phạm ba lớp rào chắn bảo vệ của thiết kế hướng kiểu để quan sát cách `rustc` từ chối ngay lúc biên dịch:

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (dùng `rust,ignore` để minh họa E0603, E0277 và E0599):
mod domain {
    #[repr(transparent)]
    pub struct Email(String);
    impl Email {
        pub fn parse(s: &str) -> Result<Self, &'static str> {
            if s.contains('@') { Ok(Self(s.to_string())) } else { Err("bad email") }
        }
    }
}

mod sealed { pub trait Sealed {} }
trait State: sealed::Sealed {}
struct Draft;
struct Paid;
impl sealed::Sealed for Draft {}
impl sealed::Sealed for Paid {}
impl State for Draft {}
impl State for Paid {}

struct Order<S: State> {
    id: String,
    _state: std::marker::PhantomData<S>,
}
impl Order<Draft> {
    fn new(id: &str) -> Self {
        Self { id: id.to_string(), _state: std::marker::PhantomData }
    }
    fn pay(self) -> Order<Paid> {
        Order { id: self.id, _state: std::marker::PhantomData }
    }
}
impl Order<Paid> {
    fn ship(self) {}
}

struct FakeState;

fn reject_fake(_bad: Order<FakeState>) {}

fn broken_workflow() {
    let _fake = domain::Email("khong-hop-le".into());
    let draft = Order::new("ORD-1");
    draft.ship();
    let paid = draft.pay();
    paid.ship();
}
```

Đầu ra chẩn đoán thực tế từ `rustc --edition 2024`:

```text
error[E0603]: tuple struct constructor `Email` is private
  --> src/main.rs:41:25
   |
 3 |     pub struct Email(String);
   |                      ------ a constructor is private if any of the fields is private
...
41 |     let _fake = domain::Email("khong-hop-le".into());
   |                         ^^^^^ private tuple struct constructor
   |
note: the tuple struct constructor `Email` is defined here
  --> src/main.rs:3:5
   |
 3 |     pub struct Email(String);
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^
help: consider making the field publicly accessible
   |
 3 |     pub struct Email(pub String);
   |                      +++

error[E0277]: the trait bound `FakeState: State` is not satisfied
  --> src/main.rs:38:22
   |
38 | fn reject_fake(_bad: Order<FakeState>) {}
   |                      ^^^^^^^^^^^^^^^^ unsatisfied trait bound
   |
help: the trait `State` is not implemented for `FakeState`
  --> src/main.rs:36:1
   |
36 | struct FakeState;
   | ^^^^^^^^^^^^^^^^
help: the following other types implement trait `State`
  --> src/main.rs:17:1
   |
17 | impl State for Draft {}
   | ^^^^^^^^^^^^^^^^^^^^ `Draft`
18 | impl State for Paid {}
   | ^^^^^^^^^^^^^^^^^^^ `Paid`
note: required by a bound in `Order`
  --> src/main.rs:20:17
   |
20 | struct Order<S: State> {
   |                 ^^^^^ required by this bound in `Order`

error[E0599]: no method named `ship` found for struct `Order<Draft>` in the current scope
  --> src/main.rs:43:11
   |
20 | struct Order<S: State> {
   | ---------------------- method `ship` not found for this struct
...
43 |     draft.ship();
   |           ^^^^ method not found in `Order<Draft>`
   |
   = note: the method was found for `Order<Paid>`
```

Khi sửa các lỗi kiểm kiểu trên nhưng cố tình tái sử dụng biến `draft` sau khi đã gọi `.pay()`, bộ kiểm tra mượn (*Borrow Checker*) chặn tiếp lỗi trùng thanh toán ngay tại giai đoạn phân tích sở hữu:

```rust,ignore
// ❌ ĐOẠN MÃ MINH HỌA LỖI DÙNG SAU MOVE (`E0382`):
struct Draft;
struct Paid;
struct Order<S> { id: String, _s: std::marker::PhantomData<S> }
impl Order<Draft> {
    fn pay(self) -> Order<Paid> { Order { id: self.id, _s: std::marker::PhantomData } }
}
fn broken_double_pay() {
    let draft = Order::<Draft> { id: "ORD-1".into(), _s: std::marker::PhantomData };
    let _paid = draft.pay();
    let _second_paid = draft.pay();
}
```

Đầu ra chẩn đoán thực tế từ `rustc --edition 2024`:

```text
error[E0382]: use of moved value: `draft`
  --> src/main.rs:10:24
   |
 8 |     let draft = Order::<Draft> { id: "ORD-1".into(), _s: std::marker::Ph...
   |         ----- move occurs because `draft` has type `Order<Draft>`, which does not implement the `Copy` trait
 9 |     let _paid = draft.pay();
   |                       ----- `draft` moved due to this method call
10 |     let _second_paid = draft.pay();
   |                        ^^^^^ value used here after move
   |
note: `Order::<Draft>::pay` takes ownership of the receiver `self`, which moves `draft`
  --> src/main.rs:5:12
   |
 5 |     fn pay(self) -> Order<Paid> { Order { id: self.id, _s: std::marker::...
   |            ^^^^
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ

1. **Đếm lực lượng trước khi định nghĩa kiểu**: `struct` nhân không gian trạng thái ($\lvert A \rvert \cdot \lvert B \rvert$), còn `enum` cộng rời từng nhánh ($\lvert A \rvert + \lvert B \rvert$). Hãy thiết kế kiểu có lực lượng khớp đúng số trạng thái hợp lệ để xóa sạch tổ hợp vô nghĩa và tận dụng *niche optimization* nén RAM.
2. **Kiểu bọc `#[repr(transparent)]` + ranh giới `mod` + Smart Constructor**: Đặt kiểu bọc trong mô-đun riêng, giấu trường nội bộ không gắn `pub`, kiểm chứng bằng hàm toàn phần trả `Result` và dùng số nguyên cộng kiểm tra tràn cho tiền tệ; bạn nhận sự bảo vệ tuyệt đối của trình biên dịch với `0` byte chi phí phụ trội.
3. **Phân tích, đừng xác thực (*Parse, don't validate*)**: Đừng ném đi bằng chứng hợp lệ bằng các hàm trả `bool` gây *Shotgun Parsing*. Hãy trả về kiểu mang bằng chứng (`Email`, `CardLastFour`, `OrderLine`) ngay tại cổng vào để mọi tầng sau không cần kiểm tra lặp lại.
4. **Typestate biến lỗi quy trình thành lỗi biên dịch**: Kết hợp `PhantomData<S>` (`0` byte), *Sealed Trait* đóng tập trạng thái, trait năng lực (`Cancellable`), chuyển quyền sở hữu `self` (chống dùng lại trạng thái cũ qua `E0382`) và `TransitionError<S>` cho phép phục hồi khi chuyển pha thất bại.
5. **Biên DTO — Lõi Thuần túy — Vỏ Mệnh lệnh**: Chuyển đổi DTO phẳng sang kiểu miền bằng `TryFrom` tích lũy toàn bộ lỗi một lượt (*Applicative*), giữ lõi nghiệp vụ `100%` thuần túy phát ra `DomainEvent` dữ liệu, và đẩy mọi I/O ra lớp vỏ ở ngoài cùng.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Kiểu bọc `VnPhone` với `#[repr(transparent)]` & chuẩn hóa nghiêm ngặt)**:
   Viết mô-đun `contact` chứa kiểu bọc `#[repr(transparent)] pub struct VnPhone(String);` với hàm `parse(raw: &str) -> Result<Self, String>`. Quy tắc nghiêm ngặt: chỉ cho phép chữ số ASCII `'0'..='9'`, dấu cách `' '` và dấu chấm `'.'` làm ký tự phân tách (nếu có chữ cái hoặc ký tự lạ như `'a'` hoặc `'-'` phải báo lỗi ngay, không âm thầm lọc bỏ!); sau khi bỏ dấu cách và dấu chấm, chuỗi chuẩn hóa phải có đúng `10` chữ số và bắt đầu bằng `'0'`. Viết kiểm chứng trong `fn main()` gồm cả kiểm tra `size_of::<VnPhone>() == size_of::<String>()`.
2. **Bài tập 2 (Trung bình — Xóa trạng thái vô nghĩa & Typestate kết nối `Connection<S>` xoay vòng)**:
   Phần A: Thiết kế lại `struct AccountRaw { activated: bool, activated_on: Option<String>, lock_reason: Option<String> }` thành Kiểu Tổng `enum Account` không còn trạng thái vô nghĩa, hỗ trợ chuyển trạng thái tiêu thụ `self` (`activate` và `lock`).
   Phần B: Thiết kế máy trạng thái niêm phong `Connection<S>` bằng `PhantomData<S>` với ba trạng thái `Disconnected` → `Connected` ↔ `InTransaction`: chỉ `Connected` mới có `begin_transaction(self)`, chỉ `InTransaction` mới có `query(mut self, sql: &str)`, `commit(self)` và `rollback(self)` (hai hàm sau đưa kết nối quay về `Connection<Connected>`). Chứng minh luồng hoạt động và `size_of` bằng `fn main()`.
3. **Bài tập 3 (Nâng cao — Hợp nhất API `ch20`: Bộ xử lý Lô Đơn hàng Thuần túy `batch_fulfill`)**:
   Tích hợp trực tiếp với các kiểu và mô-đun của `code/ch20/src/main.rs` (`OrderDto`, `Order<Draft>`, `Order<Validated>`, `Order<Paid>`, `Order<Delivered>`, `Order<Cancelled>`, `PaymentMethod`, `TransactionId`, `TrackingCode`, `CancelReason`, `DomainEvent`, `Money`, `shell::format_event`). Trong mô-đun `batch_processor`, định nghĩa cấu trúc `CheckoutInstruction { pub dto: OrderDto, pub method: PaymentMethod, pub tendered: Money, pub tracking: TrackingCode, pub fallback_cancel: CancelReason }` và viết hàm thuần túy `process_checkout_batch(items: Vec<CheckoutInstruction>) -> Result<BatchOutcome, DomainError>`:
   - Chuyển từng `OrderDto` sang `Order<Draft>` (nếu lỗi DTO thì ghi nhận vào `rejected_dto_errors`);
   - Xác thực `Order<Draft>` sang `Order<Validated>` (nếu lỗi nghiệp vụ thì ghi vào `validation_errors`);
   - Thử gọi `validated.pay(method, tendered)`: nếu gặp `TransitionError`, giữ lại `err.order` để hủy ngay bằng `err.order.cancel(fallback_cancel)` mà không làm mất đơn hàng;
   - Nếu trả đủ tiền, gọi `paid.ship(tracking)`, cộng dồn doanh thu thực thu vào `total_revenue: Money` qua `checked_add`, và gom mọi `DomainEvent` theo đúng thứ tự phát sinh.

---

### Gợi ý & Lời giải

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Duyệt từng ký tự `ch` của `raw.trim().chars()`: nếu là `c if c.is_ascii_digit()` thì đẩy vào chuỗi `clean`; nếu là `' '` hoặc `'.'` thì bỏ qua; gặp bất kỳ ký tự nào khác thì trả `Err(...)` ngay lập tức để không bỏ sót ký tự rác. Sau vòng lặp, kiểm tra `clean.len() == 10 && clean.starts_with('0')`.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
pub mod contact {
    #[repr(transparent)]
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct VnPhone(String);

    impl VnPhone {
        pub fn parse(raw: &str) -> Result<Self, String> {
            let mut clean = String::with_capacity(10);
            for ch in raw.trim().chars() {
                if ch.is_ascii_digit() {
                    clean.push(ch);
                } else if ch == ' ' || ch == '.' {
                    continue;
                } else {
                    return Err(format!("Ký tự không hợp lệ trong số điện thoại: {ch:?}"));
                }
            }
            if clean.len() != 10 {
                return Err(format!("Cần đúng 10 chữ số, nhận được {}", clean.len()));
            }
            if !clean.starts_with('0') {
                return Err("Số điện thoại Việt Nam phải bắt đầu bằng '0'".to_string());
            }
            Ok(Self(clean))
        }

        pub fn as_str(&self) -> &str {
            &self.0
        }
    }
}

fn main() {
    use contact::VnPhone;
    use std::mem::{align_of, size_of};

    assert_eq!(size_of::<VnPhone>(), size_of::<String>());
    assert_eq!(align_of::<VnPhone>(), align_of::<String>());

    assert_eq!(VnPhone::parse("0912 345 678").unwrap().as_str(), "0912345678");
    assert_eq!(VnPhone::parse("098.765.4321").unwrap().as_str(), "0987654321");
    assert!(VnPhone::parse("0912345").is_err());
    assert!(VnPhone::parse("1912345678").is_err());
    assert!(VnPhone::parse("0912a345678").is_err()); // Chặn ký tự lạ thay vì âm thầm lọc!
    println!("VnPhone kiểm chứng thành công ({} byte)!", size_of::<VnPhone>());
}
```
</details>

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Với `Account`, ba biến thể rời nhau là `PendingActivation`, `Active { activated_on: String }` và `Locked { activated_on: String, reason: String }`. Với `Connection<S>`, dùng mô-đun `db` niêm phong `mod sealed` để khóa `ConnState`, lưu `PhantomData<S>` cho trạng thái và viết hàm `commit(self)` / `rollback(self)` chuyển trạng thái trở lại `Connection<Connected>` sau khi xử lý xong danh sách câu lệnh trong `statement_log`.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Account {
    PendingActivation,
    Active { activated_on: String },
    Locked { activated_on: String, reason: String },
}

impl Account {
    pub fn activate(self, date: &str) -> Result<Self, &'static str> {
        match self {
            Self::PendingActivation => {
                if date.trim().is_empty() {
                    return Err("ngày kích hoạt không được rỗng");
                }
                Ok(Self::Active { activated_on: date.trim().to_string() })
            }
            _ => Err("chỉ kích hoạt được tài khoản đang chờ"),
        }
    }

    pub fn lock(self, reason: &str) -> Result<Self, &'static str> {
        match self {
            Self::Active { activated_on } => {
                if reason.trim().is_empty() {
                    return Err("phải có lý do khóa");
                }
                Ok(Self::Locked { activated_on, reason: reason.trim().to_string() })
            }
            _ => Err("chỉ khóa được tài khoản đang hoạt động"),
        }
    }
}

pub mod db {
    use std::marker::PhantomData;

    mod sealed {
        pub trait Sealed {}
    }
    pub trait ConnState: sealed::Sealed {}

    pub struct Disconnected;
    pub struct Connected;
    pub struct InTransaction;

    impl sealed::Sealed for Disconnected {}
    impl sealed::Sealed for Connected {}
    impl sealed::Sealed for InTransaction {}
    impl ConnState for Disconnected {}
    impl ConnState for Connected {}
    impl ConnState for InTransaction {}

    pub struct Connection<S: ConnState> {
        dsn: String,
        tx_log: Vec<String>,
        committed_batches: usize,
        _state: PhantomData<S>,
    }

    impl<S: ConnState> Connection<S> {
        pub fn dsn(&self) -> &str {
            &self.dsn
        }
        pub fn committed_batches(&self) -> usize {
            self.committed_batches
        }
    }

    impl Connection<Disconnected> {
        pub fn new(dsn: &str) -> Self {
            Self { dsn: dsn.to_string(), tx_log: Vec::new(), committed_batches: 0, _state: PhantomData }
        }
        pub fn connect(self) -> Result<Connection<Connected>, &'static str> {
            if self.dsn.trim().is_empty() {
                return Err("chuỗi kết nối rỗng");
            }
            Ok(Connection {
                dsn: self.dsn,
                tx_log: self.tx_log,
                committed_batches: self.committed_batches,
                _state: PhantomData,
            })
        }
    }

    impl Connection<Connected> {
        pub fn begin_transaction(self) -> Connection<InTransaction> {
            Connection {
                dsn: self.dsn,
                tx_log: self.tx_log,
                committed_batches: self.committed_batches,
                _state: PhantomData,
            }
        }
    }

    impl Connection<InTransaction> {
        pub fn query(mut self, sql: &str) -> Self {
            self.tx_log.push(sql.to_string());
            self
        }
        pub fn commit(self) -> (Connection<Connected>, usize) {
            let count = self.tx_log.len();
            (
                Connection {
                    dsn: self.dsn,
                    tx_log: Vec::new(),
                    committed_batches: self.committed_batches + 1,
                    _state: PhantomData,
                },
                count,
            )
        }
        pub fn rollback(self) -> (Connection<Connected>, usize) {
            let dropped = self.tx_log.len();
            (
                Connection {
                    dsn: self.dsn,
                    tx_log: Vec::new(),
                    committed_batches: self.committed_batches,
                    _state: PhantomData,
                },
                dropped,
            )
        }
    }
}

fn main() {
    use db::{Connected, Connection, Disconnected};
    use std::mem::size_of;

    let acc = Account::PendingActivation
        .activate("2026-08-15")
        .unwrap()
        .lock("Đăng nhập bất thường")
        .unwrap();
    assert!(matches!(acc, Account::Locked { .. }));

    assert_eq!(size_of::<Connection<Disconnected>>(), size_of::<Connection<Connected>>());
    let conn = Connection::new("postgres://localhost/shop").connect().unwrap();
    let (conn, committed) = conn
        .begin_transaction()
        .query("UPDATE stock SET qty = qty - 1 WHERE id = 7")
        .query("INSERT INTO orders(id) VALUES (7)")
        .commit();
    assert_eq!(committed, 2);
    assert_eq!(conn.committed_batches(), 1);

    let (conn, rolled_back) = conn
        .begin_transaction()
        .query("DELETE FROM temp_cart")
        .rollback();
    assert_eq!(rolled_back, 1);
    assert_eq!(conn.committed_batches(), 1);
    assert_eq!(conn.dsn(), "postgres://localhost/shop");
    println!("Account & Connection Typestate xoay vòng kiểm chứng thành công!");
}
```
</details>

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Trong `mod batch_processor`, nhập các kiểu miền và quy trình qua `use super::{boundary::OrderDto, domain::*, workflow::*};`. Duyệt qua `items` theo giá trị (`for item in items`): gọi `Order::<Draft>::try_from(item.dto)` -> `draft.validate()` -> `validated.pay(item.method, item.tendered)`; trong nhánh `Err(err)` (kiểu `Box<TransitionError<Validated>>`), đẩy `err.error` vào danh sách ghi nhận và gọi `err.order.cancel(item.fallback_cancel)` để thu hồi `Order<Cancelled>` cùng `DomainEvent::OrderCancelled`.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
mod batch_processor {
    use super::boundary::OrderDto;
    use super::domain::{CancelReason, DomainError, Money, PaymentMethod, TrackingCode};
    use super::workflow::{Cancelled, Delivered, DomainEvent, Draft, Order};

    #[derive(Debug, Clone)]
    pub struct CheckoutInstruction {
        pub dto: OrderDto,
        pub method: PaymentMethod,
        pub tendered: Money,
        pub tracking: TrackingCode,
        pub fallback_cancel: CancelReason,
    }

    #[derive(Debug)]
    pub struct BatchOutcome {
        pub delivered: Vec<Order<Delivered>>,
        pub cancelled: Vec<Order<Cancelled>>,
        pub rejected_dto_errors: Vec<Vec<DomainError>>,
        pub validation_errors: Vec<DomainError>,
        pub payment_failures: Vec<DomainError>,
        pub events: Vec<DomainEvent>,
        pub total_revenue: Money,
    }

    pub fn process_checkout_batch(
        items: Vec<CheckoutInstruction>,
    ) -> Result<BatchOutcome, DomainError> {
        let mut out = BatchOutcome {
            delivered: Vec::new(),
            cancelled: Vec::new(),
            rejected_dto_errors: Vec::new(),
            validation_errors: Vec::new(),
            payment_failures: Vec::new(),
            events: Vec::new(),
            total_revenue: Money::ZERO,
        };

        for item in items {
            let draft = match Order::<Draft>::try_from(item.dto) {
                Ok(d) => d,
                Err(errs) => {
                    out.rejected_dto_errors.push(errs);
                    continue;
                }
            };

            let (validated, ev_val) = match draft.validate() {
                Ok(pair) => pair,
                Err(err) => {
                    out.validation_errors.push(err);
                    continue;
                }
            };
            out.events.push(ev_val);

            match validated.pay(item.method, item.tendered) {
                Ok((paid, ev_pay)) => {
                    out.total_revenue = out.total_revenue.checked_add(paid.paid_amount())?;
                    out.events.push(ev_pay);
                    let (delivered, ev_ship) = paid.ship(item.tracking);
                    out.events.push(ev_ship);
                    out.delivered.push(delivered);
                }
                Err(transition_err) => {
                    out.payment_failures.push(transition_err.error);
                    let (cancelled, ev_cancel) = transition_err.order.cancel(item.fallback_cancel);
                    out.events.push(ev_cancel);
                    out.cancelled.push(cancelled);
                }
            }
        }

        Ok(out)
    }
}

fn main() {
    use batch_processor::{CheckoutInstruction, process_checkout_batch};
    use super::boundary::{OrderDto, OrderLineDto};
    use super::domain::{CancelReason, CardLastFour, Money, PaymentMethod, TrackingCode, TransactionId};
    use super::shell::format_event;

    let instructions = vec![
        // 1. Đơn thành công: 2 × 300.000 = 600.000 đ (miễn phí ship)
        CheckoutInstruction {
            dto: OrderDto {
                id: "ORD-BATCH-1".into(),
                email: "ok@shop.vn".into(),
                lines: vec![OrderLineDto {
                    name: "Bàn phím".into(),
                    quantity: 2,
                    unit_price: 300_000,
                }],
            },
            method: PaymentMethod::Transfer {
                transaction_id: TransactionId::parse("VCB-0001").unwrap(),
            },
            tendered: Money::vnd(600_000),
            tracking: TrackingCode::parse("GHN-1111").unwrap(),
            fallback_cancel: CancelReason::parse("Không đủ tiền").unwrap(),
        },
        // 2. Đơn trả thiếu -> phục hồi từ TransitionError rồi hủy tự động
        CheckoutInstruction {
            dto: OrderDto {
                id: "ORD-BATCH-2".into(),
                email: "low@shop.vn".into(),
                lines: vec![OrderLineDto {
                    name: "Chuột".into(),
                    quantity: 1,
                    unit_price: 200_000,
                }],
            },
            method: PaymentMethod::Card {
                last_four: CardLastFour::parse("1234").unwrap(),
            },
            tendered: Money::vnd(50_000), // cần 200.000 + 30.000 ship = 230.000
            tracking: TrackingCode::parse("GHN-2222").unwrap(),
            fallback_cancel: CancelReason::parse("Hủy do thanh toán thiếu").unwrap(),
        },
        // 3. Đơn DTO lỗi nhiều trường -> bị chặn ở cổng biên
        CheckoutInstruction {
            dto: OrderDto {
                id: "X".into(),
                email: "bad".into(),
                lines: vec![OrderLineDto { name: "".into(), quantity: 0, unit_price: 100 }],
            },
            method: PaymentMethod::Cash,
            tendered: Money::ZERO,
            tracking: TrackingCode::parse("GHN-3333").unwrap(),
            fallback_cancel: CancelReason::parse("Không dùng").unwrap(),
        },
        // 4. Đơn rỗng -> DTO hợp lệ nhưng bị chặn ở `validate()`
        CheckoutInstruction {
            dto: OrderDto {
                id: "ORD-BATCH-4".into(),
                email: "empty@shop.vn".into(),
                lines: vec![],
            },
            method: PaymentMethod::Cash,
            tendered: Money::ZERO,
            tracking: TrackingCode::parse("GHN-4444").unwrap(),
            fallback_cancel: CancelReason::parse("Không dùng").unwrap(),
        },
    ];

    let outcome = process_checkout_batch(instructions).unwrap();
    assert_eq!(outcome.delivered.len(), 1);
    assert_eq!(outcome.cancelled.len(), 1);
    assert_eq!(outcome.rejected_dto_errors.len(), 1);
    assert_eq!(outcome.rejected_dto_errors[0].len(), 4);
    assert_eq!(outcome.validation_errors.len(), 1);
    assert_eq!(outcome.payment_failures.len(), 1);
    assert_eq!(outcome.total_revenue, Money::vnd(600_000));
    assert_eq!(outcome.events.len(), 5);

    let rendered: Vec<String> = outcome.events.iter().map(format_event).collect();
    assert!(rendered[2].contains("GHN-1111"));
    assert!(rendered[4].contains("Hủy do thanh toán thiếu"));
    println!(
        "Xử lý lô hoàn tất: giao={}, hủy={}, doanh thu={}",
        outcome.delivered.len(),
        outcome.cancelled.len(),
        outcome.total_revenue
    );
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Scott Wlaschin — *Domain Modeling Made Functional* (Pragmatic Bookshelf, 2018): thiết kế kiểu đại số và Typestate.
2. Bartosz Milewski — *Category Theory for Programmers* (Blurb, 2018): Semigroup, Monoid, Functor, Applicative & Monad.
3. Philip Wadler — *Monads for Functional Programming* (Springer LNCS 925, 1995) & Will Crichton — *Type-Level State Machines in Rust*.
