# Chương 09: Cấu trúc dữ liệu tự tạo và Phương thức (Structs, Tuples & Associated Functions)

## Giới thiệu & Mục tiêu học tập

Tháng 9 năm 1999, tàu thăm dò **Mars Climate Orbiter** (tổng chi phí sứ mệnh khoảng `327` triệu USD) bốc cháy trong khí quyển Sao Hỏa ngay trước mắt đội điều khiển NASA. Báo cáo điều tra không tìm thấy lỗi phần cứng động cơ nào. Thủ phạm chỉ là một ranh giới dữ liệu bị bỏ ngỏ: phần mềm mặt đất xuất giá trị xung lực đẩy theo đơn vị Anh (**pound-force seconds**) dưới dạng một số thực trần, còn phần mềm điều hướng trên tàu lại đọc thẳng con số đó với giả định đơn vị mét (**newton-seconds**). Trong hệ thống kiểu thiếu danh tính riêng cho từng đơn vị, hai đại lượng hoàn toàn khác bản chất lại trộn lẫn được với nhau chỉ vì cùng có biểu diễn nhị phân `64-bit`.

Trong kỹ nghệ phần mềm hệ thống và tài chính hiện đại, ba lớp lỗi đắt giá nhất quanh dữ liệu tự tạo luôn lặp lại theo cùng một kịch bản: trộn lẫn đơn vị đo qua kiểu nguyên thủy trần, cho phép mã bên ngoài sửa trực tiếp trường nội bộ làm vỡ bất biến trạng thái, và tiêu hủy hoặc tất toán một đối tượng hai lần (*double-settlement* / *use-after-close*) do API chỉ mượn đối tượng thay vì chuyển quyền sở hữu. Kết hợp nền tảng biểu diễn bộ nhớ từ [Chương 03](./chuong_03.md) và [Chương 05](./chuong_05.md) cùng ba trụ cột Ownership, Borrowing và Lifetimes từ [Chương 06](./chuong_06.md), [Chương 07](./chuong_07.md) và [Chương 08](./chuong_08.md), Chương 09 trang bị cho bạn công cụ **`struct`** và khối **`impl`** để biến mọi ràng buộc nghiệp vụ thành luật thép được `rustc` kiểm chứng trước khi một dòng mã nào kịp chạy.

Mục tiêu học tập của chương này:
- Phân biệt ba dạng `struct` trong Rust: có tên trường, Tuple Struct và Unit Struct.
- Đóng gói dữ liệu bằng quyền riêng tư trường và hàm khởi tạo có kiểm chứng.
- Phân tích căn chỉnh ô nhớ, byte đệm, đảo trường `#[repr(Rust)]` và kiểu `0` byte.
- Chọn đúng bộ nhận `&self`, `&mut self` hoặc `self` cho từng phương thức trong `impl`.
- Vận dụng hàm liên kết, cú pháp cập nhật `..` và cơ chế di chuyển từng phần.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Hãy hình dung toàn bộ quy trình vận hành một **chi nhánh ngân hàng điện tử khép kín**, nơi ba dạng `struct` và ba chế độ của `self` ánh xạ trực tiếp sang các vật thể và thao tác quen thuộc hằng ngày:

```
┌────────────────────────────────────────────────────────────────────────────────────┐
│                     MÔ HÌNH STRUCT, TUPLE STRUCT VÀ PHƯƠNG THỨC                    │
├────────────────────────────────────────────────────────────────────────────────────┤
│  HỒ SƠ TÀI KHOẢN NIÊM    │   BIÊN NHẬN TIỀN TỆ & TEM ZST  │  BA QUYỀN TRÊN THẺ ATM │
│    (Classic Struct)      │   (Tuple Struct & Unit ZST)    │   (&self, &mut, self)  │
│                          │                                │                        │
│ - Số tài khoản, chủ thẻ  │ - Vnd(u64): khóa chặt đơn vị,  │ - &self: soi số dư     │
│ - Số dư được khóa riêng  │   cấm cộng nhầm vào điểm bps   │   (mượn đọc bất biến)  │
│ - Muốn sửa số dư phải    │ - GpsCoord(f64, f64): gọn vị   │ - &mut self: nạp/rút   │
│   qua cửa giao dịch viên │   trí nhưng khác tuple trần    │   (mượn ghi độc quyền) │
│ - Đảm bảo không bao giờ  │ - SecurityAttestation: con dấu │ - self: cắt hủy thẻ    │
│   rơi vào trạng thái âm  │   ủy quyền nặng đúng 0 byte    │   (tiêu thụ vĩnh viễn) │
└──────────────────────────┴────────────────────────────────┴────────────────────────┘
```

- **Classic Struct giống hồ sơ tài khoản được niêm phong trong quầy giao dịch**: Các thông tin như số tài khoản, tên chủ thẻ, tọa độ chi nhánh, số dư và cờ hoạt động được bó chung thành một thực thể có tên trường rõ ràng. Điểm mấu chốt trong Rust là từng ngăn hồ sơ **mặc định đóng kín (`private`)** với bên ngoài. Khách hàng không thể tự thò tay qua khe kính sửa thẳng con số dư trên giấy; mọi thay đổi đều phải đi qua nhân viên giao dịch (`impl`) để kiểm tra chữ ký, kiểm tra khóa thẻ và ghi nhận lịch sử giao dịch.
- **Tuple Struct giống phong bì chuyên dụng dán nhãn loại tiền, còn Unit Struct giống con dấu ủy quyền**: Nếu bạn cầm hai tờ giấy chỉ ghi `1000`, rất dễ cộng nhầm `1.000` đồng với `1.000` USD hay `1.000` điểm tọa độ. Bọc con số đó vào chiếc phong bì có tên `Vnd(1000)` ép hai vế phải cùng loại phong bì mới giao dịch được với nhau, dù bên trong vẫn chỉ là đúng một con số nguyên `64-bit`. Còn **Unit-like Struct** (`SecurityAttestation`) không đựng bất kỳ tờ tiền nào bên trong — nó giống chiếc thẻ chứng thực giao dịch viên đeo trước ngực: không tốn một gram giấy mực dữ liệu (`0` byte), nhưng thiếu nó ở cửa sổ hàm tất toán thì hệ thống lập tức từ chối đóng sổ.
- **Ba sắc thái của `self` giống ba mức ủy quyền với chiếc thẻ ATM**: Khi bạn đút thẻ vào máy chỉ để xem số dư (`&self`), màn hình hiển thị thông tin rồi trả nguyên chiếc thẻ về ví bạn, thậm chí vợ chồng có thể xem cùng lúc trên nhiều thiết bị đọc. Khi bạn bấm rút hoặc nạp tiền (`&mut self`), máy ATM khóa độc quyền chiếc thẻ trong khoảnh khắc cập nhật số dư để không một giao dịch song song nào chen ngang làm lệch sổ cái. Cuối cùng, khi bạn ký giấy tất toán đóng vĩnh viễn tài khoản (`self`), nhân viên cắt đôi chiếc thẻ nhựa và in cho bạn một tờ biên lai thanh toán cuối cùng: bản thân chiếc thẻ cũ đã **bị tiêu hủy khỏi tay bạn**, không ai có thể mang nó ra cây ATM quẹt thêm lần thứ hai để rút tiền lần nữa.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Kiểu Tích (*Product Type*), Hệ Kiểu Danh Nghĩa & Ba Dạng `struct`

Trong lý thuyết kiểu dữ liệu đại số (*Algebraic Data Types — ADT*, xem bảng thuật ngữ tại [GLOSSARY.md](./GLOSSARY.md)), một `struct` được gọi là **Kiểu Tích (*Product Type*)** vì tổng số trạng thái hợp lệ có thể tạo ra từ cấu trúc đó bằng tích số trạng thái của từng trường thành phần. Chẳng hạn, một cấu trúc gồm một trường `bool` (`2` trạng thái) và một trường `u8` (`256` trạng thái) tạo thành không gian tích `2 * 256 = 512` giá trị phân biệt. Ngược lại với `enum` ở [Chương 10](./chuong_10.md) đại diện cho **Kiểu Tổng (*Sum Type*, phép cộng các phương án rời nhau)**, `struct` biểu diễn phép ghép đồng thời *"có cả trường A VÀ trường B VÀ trường C tại cùng một thời điểm"*.

Một nguyên tắc thiết kế quan trọng của `rustc` là **Hệ kiểu Danh nghĩa (*Nominal Typing*)**. Ngay cả khi hai `struct` có danh sách trường và kiểu từng trường giống hệt nhau từng ký tự — ví dụ `struct PixelCoord { x: f64, y: f64 }` và `struct WorldCoord { x: f64, y: f64 }` — trình biên dịch vẫn coi chúng là **hai kiểu không tương thích hoàn toàn**. Bạn không thể truyền nhầm `PixelCoord` vào một hàm đòi `WorldCoord` như trong các ngôn ngữ kiểm kiểu theo cấu trúc (*structural typing*) kiểu TypeScript hay Go `interface`. Tính danh nghĩa này biến tên kiểu thành hàng rào bảo vệ miền nghiệp vụ miễn phí lúc biên dịch.

Rust cung cấp chính xác ba cú pháp khai báo `struct` để phục vụ ba bài toán kiến trúc khác nhau:

1. **Classic Struct (Cấu trúc có tên trường)**:
   Dùng cho thực thể trung tâm có nhiều thuộc tính khác vai trò (`BankAccount`, `SettlementReceipt`). Khi định nghĩa nhiều hơn hai trường, tên trường tường minh giúp loại bỏ hoàn toàn nguy cơ hoán đổi thứ tự tham số trong lúc khởi tạo. Theo quy ước chuẩn của Rust, tên `struct` luôn dùng **PascalCase**, còn tên trường dùng **snake_case**.
2. **Tuple Struct & Mẫu Thiết kế *Newtype***:
   Khai báo theo dạng `pub struct GpsCoord(pub f64, pub f64);` hoặc `pub struct Vnd(pub u64);`. Khác với tuple ẩn danh `(f64, f64)` ở [Chương 03](./chuong_03.md), Tuple Struct sở hữu một **danh tính kiểu riêng biệt** trên bảng ký hiệu của trình biên dịch. Khi một Tuple Struct chỉ bọc đúng **một** trường duy nhất như `struct Vnd(pub u64);`, cộng đồng Rust gọi đó là **Newtype Pattern** (*kiểu bọc*, xem [GLOSSARY.md](./GLOSSARY.md)).
   - Hãy đối chiếu trực tiếp với thảm họa **Mars Climate Orbiter**: nếu hai hàm sử dụng `struct PoundForceSec(f64);` và `struct NewtonSec(f64);`, cả hai đều chiếm đúng `8` byte trên thanh ghi số thực như `f64` thuần, **không tạo thêm bất kỳ con trỏ hay cấp phát Heap nào**, nhưng lệnh truyền nhầm `NewtonSec` vào tham số `PoundForceSec` sẽ bị `rustc` chặn ngay lập tức bằng mã lỗi `E0308`.
   - Khi viết thư viện thực tế, hãy cân nhắc giữ trường bên trong là riêng tư (`struct Vnd(u64);` thay vì `pub u64`) nếu bạn muốn ép mọi giá trị phải đi qua hàm kiểm chứng trước khi tạo, hoặc để `pub` nếu mọi giá trị của kiểu gốc đều hợp lệ và mục tiêu chỉ là tách nhãn đơn vị.
3. **Unit-like Struct (Cấu trúc Đơn vị / Kiểu `0` byte)**:
   Khai báo không có ngoặc nhọn hay ngoặc tròn: `pub struct SecurityAttestation;`. Bản thân tên kiểu chính là giá trị đơn nhất của nó (tương đồng với kiểu đơn vị `()` có đúng `1` giá trị). Trong hệ thống thực chiến, Unit-like Struct thường đóng vai trò **bằng chứng năng lực (*Capability Token* / *Witness Type*)** hoặc nhãn đánh dấu trạng thái ở cấp kiểu mà không tiêu tốn bất kỳ ô nhớ RAM nào lúc chạy.

---

### 2. Bố cục Bộ nhớ Phần cứng: *Alignment*, *Padding*, Đảo trường `#[repr(Rust)]` & ZST

Khi viết mã trong Python, JavaScript hoặc Java, lập trình viên ít khi quan tâm thứ tự khai báo các thuộc tính trong một lớp có làm tăng dung lượng RAM hay không vì mọi đối tượng đều bị bọc dưới các tham chiếu phân mảnh trên Heap và tiêu đề quản lý của Garbage Collector. Trong Rust, `struct` được đặt **liền kề trực tiếp trên Stack** hoặc nhúng phẳng bên trong mảng `Vec<T>`, nên hiểu cách phần cứng CPU đọc RAM từ bảng byte quyết định trực tiếp tốc độ bộ nhớ đệm (*CPU Cache Line*, thường rộng `64` byte) và chi phí bộ nhớ của cả hệ thống.

Bộ nhớ RAM hiện đại không đọc từng byte riêng lẻ một cách hiệu quả; bộ điều khiển bộ nhớ giao tiếp theo từng cụm từ máy (*word*) `4` byte hoặc `8` byte tại các **địa chỉ bội số của kích thước căn chỉnh (*Natural Alignment*)**. Một biến `u64` đòi hỏi độ căn chỉnh `align = 8`, nghĩa là địa chỉ bắt đầu của nó bắt buộc phải chia hết cho `8` (`0x00`, `0x08`, `0x10`, `0x18`, ...). Nếu một trường `u64` bị đặt tại địa chỉ `0x01`, CPU ARM strict có thể phát sinh ngoại lệ phần cứng (*alignment fault*), còn CPU x86-64 phải tách thành hai lần đọc đường truyền RAM rồi dịch bit ghép lại, phá vỡ tính nguyên tử của thao tác bộ nhớ.

Để thỏa mãn căn chỉnh của mọi trường và bảo đảm khi xếp thành mảng `[T; N]` thì phần tử thứ hai cũng giữ nguyên căn chỉnh hợp lệ, kích thước tổng của một `struct` **luôn là bội số của độ căn chỉnh lớn nhất trong các trường của nó**.

Hãy quan sát sơ đồ bố cục từng byte (*Aquascope Byte Layout*) đối chiếu hai `struct` chứa **cùng ba trường giống hệt nhau** trong crate `code/ch09/src/main.rs`: `flag: bool` (`1` byte, `align = 1`), `amount: u64` (`8` byte, `align = 8`), và `tag: u8` (`1` byte, `align = 1`).

```text
1. #[repr(C)] — NaiveReprC (Giữ nguyên thứ tự khai báo: flag -> amount -> tag)
   Tổng kích thước: 24 byte | Độ căn chỉnh: 8 byte | Lãng phí: 14 byte đệm!

Offset:  0   1   2   3   4   5   6   7 | 8   9  10  11  12  13  14  15 |16  17  18  19  20  21  22  23
       ┌───┬───────────────────────────┬───────────────────────────────┬────┬───────────────────────────┐
Byte:  │fl │  padding (7 byte rỗng!)   │         amount: u64           │tag │  tail padding (7 byte!)   │
       └───┴───────────────────────────┴───────────────────────────────┴────┴───────────────────────────┘
         ▲                               ▲                               ▲
       offset 0                       offset 8                        offset 16

2. #[repr(Rust)] mặc định — AutoReprRust (rustc tự sắp xếp lại thứ tự trường trên RAM)
   Tổng kích thước: 16 byte | Độ căn chỉnh: 8 byte | Tiết kiệm: 8 byte (33% dung lượng!)

Offset:  0   1   2   3   4   5   6   7 | 8   9  10  11  12  13  14  15
       ┌───────────────────────────────┬───┬────┬───────────────────────┐
Byte:  │         amount: u64           │fl │tag │ tail padding (6 byte) │
       └───────────────────────────────┴───┴────┴───────────────────────┘
         ▲                               ▲   ▲
       offset 0                      offset 8 offset 9 (hoặc đảo tương đương align=8)
```

Nhìn vào sơ đồ trên, hai cơ chế tinh vi của trình biên dịch `rustc` lộ ra rõ ràng:

- **Tại sao `#[repr(C)]` tốn `24` byte cho chỉ `10` byte dữ liệu thật?** Vì quy tắc ABI của ngôn ngữ C **cấm** trình biên dịch đảo thứ tự trường khai báo. Sau `flag` ở byte `0`, trường tiếp theo là `amount: u64` cần địa chỉ chia hết cho `8`, buộc trình biên dịch phải chèn `7` byte đệm chết ở các ô `1..=7`. Sau `amount` ở `8..=15`, trường `tag` nằm ở ô `16`. Nhưng để phần tử kế tiếp trong mảng `[NaiveReprC; 2]` đặt `flag` ở vị trí có `amount` chia hết cho `8`, tổng kích thước buộc phải làm tròn lên bội số của `8` gần nhất là `24`, đẻ thêm `7` byte đệm đuôi ở `17..=23`! Tổng cộng `14` trên `24` byte chỉ toàn rác bộ nhớ.
- **Tối ưu đảo trường tự động (*Field Reordering*) của `#[repr(Rust)]`**: Mặc định, Rust không cam kết giữ nguyên thứ tự các trường trong RAM. Trình biên dịch `rustc` sắp xếp lại các trường (thường đưa trường có `align` lớn nhất lên đầu, gom các trường `1`-byte đứng sát nhau) để nén `AutoReprRust` xuống còn đúng **`16` byte** mà bạn không cần viết tay bất kỳ chỉ thị tối ưu nào. Nếu bạn có một mảng `Vec<AutoReprRust>` gồm `10` triệu bản ghi nhật ký giao dịch, cơ chế này tự động tiết kiệm **`80` MB RAM** và nhét được **`4` bản ghi trên mỗi dòng Cache `64` byte** thay vì chỉ `2.6` bản ghi!
- **Khi nào bắt buộc dùng `#[repr(C)]`?** Bố cục `#[repr(Rust)]` cố ý không ổn định qua các phiên bản trình biên dịch (và có thể đổi thứ tự nếu thuật toán đóng gói cải tiến hoặc tận dụng khe trống *niche* của `enum`/`Option`). Do đó, bạn **chỉ** gắn `#[repr(C)]` khi cấu trúc cần vượt ranh giới nhị phân ổn định: gọi thư viện C qua FFI (như [Chương 39](./chuong_39.md)), ánh xạ thanh ghi thiết bị phần cứng, hoặc đọc/ghi cấu trúc C nhị phân cố định. Đồng thời nhớ quy tắc bảo mật hệ thống: các byte đệm (*padding*) giữa các trường trong C/Rust **không bắt buộc chứa giá trị `0`** — không bao giờ ép thô một `&NaiveReprC` thành mảng byte `&[u8]` để gửi ra mạng nếu không muốn làm rò rỉ dữ liệu cũ còn sót lại trên Stack!
- **Bí mật về Kiểu Kích thước Không (*Zero-Sized Types — ZST*)**: Với Unit Struct `SecurityAttestation;`, giá trị `size_of::<SecurityAttestation>()` bằng đúng **`0`** và `align_of::<SecurityAttestation>()` bằng **`1`**. Kể cả khi bạn tạo một mảng `[SecurityAttestation; 1_000_000]` hay gắn thêm một trường `_attestation: SecurityAttestation` vào trong `BankAccount`, kích thước tổng trên Stack và Heap vẫn **tăng thêm đúng `0` byte**! Trình biên dịch kiểm tra sự tồn tại hợp lệ của biến ZST ở tầng kiểm tra kiểu rồi **xóa sạch mọi lệnh đọc/ghi phần cứng đối với nó** khi sinh mã máy LLVM. Cơ chế ZST là nền tảng giúp Rust thực hiện các chứng thực bảo mật và máy trạng thái tĩnh với chi phí thực thi bằng không (*Zero-Cost Abstraction*).

<details>
<summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Xét hai định nghĩa `struct` sau trên kiến trúc `64-bit`:

```rust
#[repr(C)]
struct PacketC {
    a: u8,
    b: u32,
    c: u8,
    d: u16,
}

struct PacketRust {
    a: u8,
    b: u32,
    c: u8,
    d: u16,
}
```

Hãy tính chính xác kích thước `size_of::<PacketC>()` và `size_of::<PacketRust>()`, giải thích vị trí từng byte đệm bị phát sinh hoặc loại bỏ.

- **Phân tích**:
  1. **`PacketC` (`#[repr(C)]`, `align_max = 4`)**:
     - `a: u8` ở offset `0` (`1` byte).
     - `b: u32` đòi `align = 4`, nên chèn `3` byte đệm ở `1..=3`, đặt `b` tại `4..=7`.
     - `c: u8` đặt tại `8`.
     - `d: u16` đòi `align = 2`, nên chèn `1` byte đệm ở `9`, đặt `d` tại `10..=11`.
     - Tổng kích thước hiện tại là `12` byte — đã chia hết cho `align_max = 4`, nên **không cần đệm đuôi**. Vậy **`size_of::<PacketC>() == 12` byte** (lãng phí `4` byte đệm).
  2. **`PacketRust` (`#[repr(Rust)]`, `align_max = 4`)**:
     - Dữ liệu thực gồm `u32` (`4B`) + `u16` (`2B`) + `u8` (`1B`) + `u8` (`1B`) = `8` byte.
     - `rustc` xếp theo độ căn chỉnh giảm dần: `b: u32` ở `0..=3`, `d: u16` ở `4..=5`, `a: u8` ở `6`, `c: u8` ở `7` — lấp kín từng bit không hở bất kỳ byte đệm nào!
     - Tổng `8` byte chia hết cho `4`, nên **`size_of::<PacketRust>() == 8` byte** (giảm `33%` dung lượng so với bản `#[repr(C)]`).
</details>

---

### 3. Khối `impl`, Ba Sắc thái `self` & Dấu vết Quyền `R/W/O` (*Permission Trace*)

Trong các ngôn ngữ hướng đối tượng truyền thống như C++ hay Java, định nghĩa dữ liệu và các hàm thao tác phải bị nhốt chung vào một khối `class`, và các đối tượng đa hình thường phải mang theo một con trỏ ẩn trỏ tới bảng hàm ảo (`vptr`, tốn thêm `8` byte cho mọi thực thể dù không cần). Rust tách bạch rõ ràng:

- Khối `struct` **chỉ mô tả bố cục dữ liệu thô trong bộ nhớ**. Không có hàm ảo ngầm, không có `vptr` ẩn, không có kế thừa dữ liệu kiểu cha-con dễ gây vỡ cấu trúc bộ nhớ (*object slicing*).
- Khối `impl StructName` **chỉ gom các hành vi gắn với kiểu dữ liệu đó**. Một kiểu dữ liệu có thể sở hữu **nhiều khối `impl` tách rời nhau** ngay trong cùng tệp hoặc phân chia theo trách nhiệm: một khối `impl` cho hàm khởi tạo và bộ đọc chỉ đọc (`&self`), một khối `impl` khác cho giao dịch biến đổi trạng thái (`&mut self`) và đóng tài khoản (`self`), và các khối `impl Trait for StructName` ở [Chương 12](./chuong_12.md) cho giao ước hành vi.

Mỗi phương thức (*method*) bên trong khối `impl` đều nhận một tham số đầu tiên đặc biệt đại diện cho thực thể gọi phương thức: `self`. Ba biến thể `&self`, `&mut self` và `self` thực chất chỉ là cách viết tắt cú pháp cho ba kiểu tham số đầy đủ `self: &Self`, `self: &mut Self` và `self: Self`, ánh xạ trực tiếp sang ba tập quyền kiểm tra của Borrow Checker (**Read `R`**, **Write `W`**, **Own `O`** như mô hình Aquascope/Rust Book từ [Chương 06](./chuong_06.md) và [Chương 07](./chuong_07.md)):

```text
Vòng đời quyền truy cập (R / W / O) của biến `mut acc: BankAccount` qua ba phương thức:

Bước mã nguồn                                  Quyền của `acc`   Quyền của `self` bên trong hàm
---------------------------------------------  ----------------  ----------------------------------
let mut acc = BankAccount::open_account(...)   [ R  W  O ]       (chưa gọi phương thức)

1) let bal = acc.balance();                    [ R  -  O ]       &self: [ R  -  - ] (mượn đọc chung)
   // Lời gọi `&self` kết thúc:                [ R  W  O ]       (trả mượn ngay; gọi nhiều `&self` OK)

2) acc.deposit(Vnd::new(500))?;                [ -  -  - ]       &mut self: [ R  W  - ] (mượn ghi ĐỘC QUYỀN)
   // Mọi truy cập `acc` từ ngoài tạm khóa!
   // Lời gọi `&mut self` kết thúc:            [ R  W  O ]       (trả khóa ghi độc quyền ngay)

3) let r = acc.close_account(attestation);     [ -  -  - ]       self: [ R  W  O ] (chuyển HẲN sở hữu!)
   // Sau dòng này, `acc` ĐÃ BỊ DI CHUYỂN!     [ -  -  - ]       (Drop tài khoản ngay khi đóng hàm!)
// acc.balance();  <-- BỊ CHẶN NGAY LÚC BIÊN DỊCH: error[E0382]: borrow of moved value `acc`!
```

Phân tích sâu giá trị kỹ thuật của từng sắc thái `self`:

1. **Mượn đọc bất biến (`&self` = `self: &Self`)**:
   Cung cấp quyền `R` chỉ đọc mà không cần biến gốc phải khai báo `mut`. Nhiều điểm gọi có thể giữ cùng lúc nhiều tham chiếu `&self` song song hoặc lồng nhau (như `acc.summary_line()` gọi tiếp `self.balance.amount()` và `self.branch.latitude()`). Đây là lựa chọn mặc định cho mọi hàm truy vấn, tính toán, kiểm tra bất biến và xuất định dạng.
2. **Mượn ghi độc quyền (`&mut self` = `self: &mut Self`)**:
   Cung cấp quyền `R + W` trong phạm vi lời gọi, đòi hỏi biến sở hữu ở phía ngoài phải được khai báo `let mut`. Nhờ nguyên tắc **Aliasing XOR Mutability** ([Chương 07](./chuong_07.md)), trong suốt thời gian `deposit`, `withdraw` hay `transfer_to` đang chạy, **không một tham chiếu nào khác được phép đọc hoặc ghi đồng thời vào cùng đối tượng đó**.
   - Hãy xem một hệ quả bảo mật cực mạnh trên chữ ký `pub fn transfer_to(&mut self, target: &mut Self, amount: Vnd)`: nếu bạn cố tình viết `acc.transfer_to(&mut acc, Vnd::new(100))`, trình biên dịch Rust lập tức bắn ra lỗi **`E0499: cannot borrow 'acc' as mutable more than once at a time`** ngay lúc biên dịch! Lớp lỗi tự chuyển khoản gây sai lệch số dư trên cùng một biến bộ nhớ (*mutable aliasing bug*) bị triệt tiêu tận gốc ở tầng kiểu. (Ngoài ra, `ch09` vẫn kiểm tra thêm `self.account_number == target.account_number` đề phòng hai bản ghi độc lập trong bộ nhớ trùng mã tài khoản).
   - Bên cạnh đó, thiết kế `transfer_to` tuân thủ **tính nguyên tử giao dịch (*Transactional Atomicity*)**: kiểm tra toàn bộ điều kiện (trạng thái đóng băng cả nguồn lẫn đích, số tiền dương, `checked_sub` ở nguồn, `checked_add` ở đích và `tx_count` không tràn) *trước khi* cập nhật bất kỳ trường nào. Nhờ vậy, nếu tài khoản đích đang bị khóa, tài khoản nguồn không bao giờ bị trừ tiền oan!
3. **Tiêu thụ quyền sở hữu (`self` = `self: Self`)**:
   Chuyển toàn bộ quyền `R + W + O` vào trong phương thức, làm mất hiệu lực vĩnh viễn biến ban đầu ở phía gọi. Trong nhiều ngôn ngữ như Java hay C++, bạn phải gắn một cờ boolean `is_closed = true` và đặt `if (this.is_closed) throw ...` ở đầu hàng chục phương thức khác nhau, dẫn đến lỗi runtime nếu lập trình viên quên kiểm tra một hàm nào đó. Trong Rust, việc biến `close_account(self, attestation: SecurityAttestation) -> SettlementReceipt` thành phương thức nhận `self` **ép buộc quy tắc "đã tất toán thì vĩnh viễn không thao tác lại" thành bất biến thời điểm biên dịch**. Dù sau này bạn có viết thêm `20` phương thức mới cho `BankAccount`, không ai có thể vô tình gọi chúng lên một tài khoản đã đóng vì trình biên dịch chặn đứng ngay dòng gọi bằng **`E0382`**.

#### Cơ chế *Auto-Ref / Auto-Deref* & Cú pháp Gọi Hàm Toàn cục (UFCS)

Trong C++, nếu `acc` là giá trị trực tiếp bạn gọi `acc.balance()`, còn nếu `ptr` là con trỏ bạn buộc phải đổi sang dấu mũi tên `ptr->balance()` (lỗi sai phổ biến nhất khi refactor đổi kiểu tham số). Trong Rust, khi bạn viết cú pháp chấm `receiver.method(arg)`:

1. Trình biên dịch kiểm tra danh sách các kiểu có thể tham chiếu và giải tham chiếu theo thứ tự ưu tiên: trước hết thử ghép với kiểu trực tiếp `T` (dành cho phương thức `self`), sau đó tự động thêm `&T` (dành cho `&self`), rồi `&mut T` (dành cho `&mut self`). Nếu chưa khớp, nó tiếp tục đi qua chuỗi `Deref` (ví dụ từ `Box<BankAccount>` xuống `BankAccount` hoặc từ `&String` xuống `&str`) và lặp lại các phép thử `&` / `&mut` trên từng bước!
2. Cơ chế **Auto-Referencing & Auto-Dereferencing** này bảo đảm bạn viết đồng nhất `acc.deposit(...)` bất kể `acc` là giá trị sở hữu, là `&mut BankAccount` hay là `Box<BankAccount>`.
3. Nếu cần tường minh hóa hoàn toàn hoặc phân giải xung đột tên giữa hai trait cùng có một tên hàm, Rust cho phép dùng **Cú pháp Gọi Hàm Toàn cục (*UFCS — Universal Function Call Syntax*)**: `BankAccount::balance(&acc)` hoàn toàn tương đương `acc.balance()`, và `BankAccount::deposit(&mut acc, amount)` tương đương `acc.deposit(amount)`. Thậm chí bản thân phương thức `rebase_account` hoặc `close_account` đều là các hàm bình thường nhận tham số đầu tiên là `self`!

<details>
<summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Quan sát đoạn mã sau và dự đoán trạng thái biên dịch từng dòng đánh số:

```rust,ignore
let mut acc = BankAccount::open_account(
    "001".into(), "An".into(),
    GpsCoord::new(21.0, 105.8).unwrap(), Vnd::new(1_000),
).unwrap();

let ref_bal = &acc;                         // (1)
acc.deposit(Vnd::new(500)).unwrap();        // (2)
println!("{}", ref_bal.balance().amount()); // (3)

let receipt = acc.close_account(SecurityAttestation::issue()); // (4)
println!("{}", acc.tx_count());             // (5)
```

- **Phân tích**:
  - **Dòng `(2)` và `(3)` gây lỗi `E0502: cannot borrow 'acc' as mutable because it is also borrowed as immutable`**! Vì biến `ref_bal` được tạo ở dòng `(1)` (`R` shared borrow) vẫn còn **được sử dụng tiếp ở dòng `(3)`**, vòng đời NLL (*Non-Lexical Lifetimes*) của `ref_bal` bao trùm luôn dòng `(2)`. Lời gọi `acc.deposit(...)` cần mượn độc quyền `&mut self`, xung đột trực tiếp với `ref_bal`. Nếu xóa dòng `(3)` đi, NLL nhận thấy `ref_bal` chết ngay sau dòng `(1)` nên dòng `(2)` lại hợp lệ hoàn toàn!
  - **Dòng `(5)` gây lỗi `E0382: borrow of moved value: 'acc'`**! Vì ở dòng `(4)`, `close_account(self, ...)` đã **tiêu thụ quyền sở hữu** của `acc` để chuyển đổi thành `SettlementReceipt`. Sau dòng `(4)`, `acc` không còn quyền `R` để gọi `.tx_count()` nữa.
</details>

---

### 4. Hàm Liên kết (*Associated Functions*), *Smart Constructors* & Đóng gói Bất biến

Bên trong khối `impl TypeName`, mọi hàm **không có `self` làm tham số đầu tiên** được gọi là **Hàm Liên kết (*Associated Functions*)**, và mọi hằng số gắn kèm được gọi là **Hằng số Liên kết (*Associated Constants*)** như `Vnd::ZERO`. Vì chúng gắn với *chính kiểu dữ liệu* thay vì một thực thể đã tồn tại, bạn gọi chúng qua toán tử hai chấm kép `::` — tương tự `String::from("...")` hay `GpsCoord::new(21.0285, 105.8542)`.

Hai nguyên tắc cốt lõi giúp nâng tầm chất lượng API của khối `impl`:

1. **Từ khóa kiểu `Self` (chữ `S` viết hoa)**:
   Bên trong `impl BankAccount { ... }`, `Self` là bí danh (*type alias*) trỏ thẳng tới `BankAccount`. Sử dụng `Self` trong kiểu trả về (`-> Result<Self, String>`) và biểu thức khởi tạo (`Ok(Self { ... })`) vừa gọn gàng, vừa giúp bạn đổi tên `struct` sau này mà không phải sửa lại hàng loạt chữ ký hàm bên trong `impl`.
2. **Hàm Khởi tạo Có Kiểm chứng (*Smart Constructors*) & Quyền Riêng tư Theo Mô-đun**:
   Tại sao trong `code/ch09/src/main.rs`, sáu trường của `BankAccount` (`account_number`, `account_owner`, `branch`, `balance`, `tx_count`, `is_active`) đều **không gắn `pub`**, trong khi `BankAccount` và các hàm trong `impl` lại là `pub`?
   - Nếu mở `pub balance` và `pub is_active`, bất kỳ mô-đun bên ngoài nào cũng có thể gán lén `acc.balance = Vnd(9_999_999_999);` mà `acc.tx_count` vẫn bằng `0`, hoặc khởi tạo thẳng `BankAccount { account_number: String::new(), is_active: true, ... }` bỏ qua kiểm tra chuỗi rỗng!
   - Nhờ khóa quyền truy cập trường theo mặc định và chỉ cấp phép tạo mới qua **Smart Constructor** `BankAccount::open_account(...) -> Result<Self, String>` và `GpsCoord::new(...) -> Result<Self, String>`, bạn dựng được bức tường bất biến (*type invariant*): **mọi giá trị `BankAccount` hoặc `GpsCoord` tồn tại hợp lệ trong chương trình chắc chắn đã vượt qua bộ kiểm tra dữ liệu đầu vào**. Đây chính là bước khởi đầu trực tiếp cho kỹ thuật mô hình hóa nghiệp vụ bằng kiểu mà bạn sẽ hoàn thiện ở [Chương 20](./chuong_20.md).
   - Lưu ý tinh tế về phạm vi riêng tư của Rust: quyền `pub` / riêng tư được tính ở **ranh giới mô-đun (`mod`)**, chứ **không phải ranh giới từng đối tượng** như một số người hiểu nhầm từ Python hay Ruby. Vì vậy bên trong `transfer_to(&mut self, target: &mut Self, ...)`, hàm vẫn có quyền đọc/ghi thẳng trường riêng tư `target.is_active` và `target.balance` vì `target` có cùng kiểu `BankAccount` nằm trong cùng mô-đun định nghĩa!
3. **Cú pháp Khởi tạo Rút gọn (*Field Init Shorthand*)**:
   Khi tên biến cục bộ hoặc tên tham số hàm trùng khớp chính xác với tên trường của `struct`, bạn viết `Self { account_number, account_owner, branch, ... }` thay vì lặp lại thừa thãi `account_number: account_number`. Thói quen đặt tên tham số đồng nhất với tên trường kết hợp Field Init Shorthand vừa giảm nhiễu thị giác vừa ngăn ngừa lỗi gán nhầm hai biến cùng kiểu (ví dụ gán nhầm `account_owner` vào `account_number` vì cả hai đều là `String`).

---

### 5. Cú pháp Cập nhật Struct (`..`), *Partial Move* & Dấu vết Cờ Hủy (*Drop Flags*)

Khi cần tạo một phiên bản `struct` mới giống hầu hết các trường của một `struct` cũ và chỉ thay đổi một vài thông tin (như hàm `BankAccount::rebase_account`), Rust cung cấp **Cú pháp Cập nhật Struct (*Struct Update Syntax `..base`*)**:

```rust
// `base` là một BankAccount truyền theo giá trị (move).
Ok(Self {
    account_number: new_account_number,
    balance: new_balance,
    tx_count: 0,
    is_active: true,
    ..base // Điền các trường còn lại (`account_owner`, `branch`) từ `base`!
})
```

Đừng nhầm `..base` với thao tác `{ ...base }` trong JavaScript hay bản sao nông (*shallow copy*) trong Python! Bên dưới trình biên dịch, `..base` thực thi **quy tắc sở hữu trên từng trường độc lập (*per-field ownership*)**:
- Các trường đã được chỉ định tường minh (`account_number`, `balance`, `tx_count`, `is_active`) không lấy từ `base`. Riêng `base.account_number` (`String` cũ) không được di chuyển đi nên sẽ tự động bị `Drop` và giải phóng bộ đệm Heap ngay khi `base` hết tầm vực!
- Các trường còn lại mà có cài đặt trait **`Copy`** (như `branch: GpsCoord` gồm hai `f64`) được **sao chép bitwise `16` byte**, nên `base.branch` vẫn giữ nguyên quyền đọc hợp lệ.
- Các trường còn lại **không cài `Copy`** (như `account_owner: String`) bị **di chuyển quyền sở hữu (*Move*)** từ `base` sang thực thể mới — tức `24` byte thẻ điều khiển `ptr | len | cap` trên Stack được chép sang cấu trúc mới, còn ô `base.account_owner` bị đánh dấu vô hiệu hoàn toàn!

Hiện tượng một phần các trường của `struct` đã bị chuyển đi trong khi các trường khác vẫn còn nguyên vẹn được gọi là **Di chuyển Từng phần (*Partial Move*)**. Hãy theo dõi dấu vết trạng thái quyền (`R/W/O`) từng trường trong hàm `split_account_identity(account: BankAccount)` của `code/ch09/src/main.rs`:

```text
Trạng thái quyền truy cập từng trường của `account` khi thực hiện Partial Move:

Lệnh Rust                              Toàn bộ `account`   account_number   account_owner   balance (Copy)  branch (Copy)
-------------------------------------  ------------------  ---------------  --------------  --------------  -------------
Vào hàm `split_account_identity`       [ R  W  O ]         [ R  W  O ]      [ R  W  O ]     [ R  W  O ]     [ R  W  O ]
let owner = account.account_owner;     [ -  -  - ] (*)     [ R  W  O ]      [ -  -  - ]     [ R  W  O ]     [ R  W  O ]
let balance = account.balance;         [ -  -  - ]         [ R  W  O ]      [ -  -  - ]     [ R  W  O ]     [ R  W  O ]
let branch = account.branch;           [ -  -  - ]         [ R  W  O ]      [ -  -  - ]     [ R  W  O ]     [ R  W  O ]
Kết thúc hàm (Drop chạy cho `account`):                    └─► Drop String! └─► BỎ QUA!     (Copy, 0 Drop)  (Copy, 0 Drop)
                                                           (Chống Double Free tuyệt đối!)

(*) Toàn bộ `account` mất quyền dùng nguyên khối (gọi `account.summary_line()` -> Lỗi E0382!),
    NHƯNG các trường chưa bị di chuyển (`account.account_number`, `account.balance`) vẫn truy cập riêng lẻ được!
```

Cơ chế **Drop Flags** của `rustc` làm hai điều kỳ diệu ở bước thoát hàm:
1. Nếu trình biên dịch biết tĩnh tại thời điểm biên dịch trường nào đã bị di chuyển (như `account_owner` ở trên), nó **chỉ sinh mã gọi `Drop` cho `account.account_number` và bỏ qua hoàn toàn `account.account_owner`**, triệt tiêu thảm họa *Double Free* (giải phóng hai lần cùng một vùng Heap). Nếu việc di chuyển xảy ra có điều kiện bên trong nhánh `if/else`, `rustc` tự chèn một biến cờ ẩn `1` byte trên Stack (*dynamic drop flag*) để chỉ giải phóng đúng những trường chưa bị dọn đi!
2. Ngoại lệ quan trọng bạn cần nhớ: nếu một `struct` **tự cài đặt trait `Drop`** (như các cấu trúc quản lý tài nguyên tùy chỉnh ở [Chương 12](./chuong_12.md) và [Chương 27](./chuong_27.md)), Rust **cấm hoàn toàn Partial Move** (`error[E0509]: cannot move out of type ..., which implements the Drop trait`), vì hàm `drop(&mut self)` cần đọc toàn bộ các trường của `struct` cùng lúc ở trạng thái hoàn chỉnh!

<details>
<summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Xem đoạn mã phân rã sau trên một giá trị `acc: BankAccount`:

```rust,ignore
let acc = BankAccount::open_account(
    "ACC-99".into(), "Bình".into(),
    GpsCoord::new(10.8, 106.6).unwrap(), Vnd::new(500_000),
).unwrap();

let BankAccount { account_owner, balance, .. } = acc;
println!("{} - {}", account_owner, balance.amount());
println!("{}", acc.balance.amount());        // (A)
println!("{}", acc.account_number);          // (B)
println!("{}", acc.account_owner);           // (C)
println!("{}", acc.summary_line());          // (D)
```

Dòng nào biên dịch thành công, dòng nào bị từ chối và vì sao? (Giả sử chạy trong cùng mô-đun định nghĩa `BankAccount`).

- **Phân tích**:
  - **Dòng `(A)` và `(B)` biên dịch THÀNH CÔNG**: Mẫu `..` trong `let BankAccount { account_owner, balance, .. } = acc;` **chỉ lấy đi `account_owner`** (`Move` vì `String` không phải `Copy`) và **chép `balance`** (`Copy` vì `Vnd(u64)` cài `Copy`). Trường `acc.account_number` chưa hề bị đụng tới nên vẫn sống nguyên, và `acc.balance` vẫn hợp lệ!
  - **Dòng `(C)` bị từ chối với `E0382: borrow of moved value: 'acc.account_owner'`** vì quyền sở hữu `String` của `account_owner` đã chuyển sang biến cục bộ mới.
  - **Dòng `(D)` bị từ chối với `E0382: borrow of partially moved value: 'acc'`** vì `acc.summary_line()` yêu cầu mượn `&BankAccount` nguyên vẹn (vốn chứa cả `account_owner`), nhưng `acc` đang bị khuyết mất một phần dữ liệu sở hữu!
</details>

---

### 6. Struct Chứa Tham Chiếu (`<'a>`), Derive `Copy` vs `Clone` & Chi phí ABI

Trong hệ thống hiệu năng cao, không phải mọi `struct` đều nên *sở hữu* bản sao `String` trên Heap cho mỗi thao tác đọc nhanh. Khi kết nối kiến thức vòng đời từ [Chương 08](./chuong_08.md), bạn có hai lựa chọn kiến trúc rõ ràng:

- **Owning Struct (`BankAccount`, `SettlementReceipt`)**: Lưu `String` (`24` byte trên Stack + vùng nhớ động trên Heap). Cấu trúc tự chủ hoàn toàn thời gian sống, có thể cất vào `Vec`, trả về từ luồng bất đồng bộ hay chuyển qua kênh giao tiếp giữa các thread mà không vướng ràng buộc mượn.
- **Borrowing View Struct (`struct LedgerView<'a> { account_number: &'a str, balance: Vnd }`)**: Chỉ lưu lát cắt `&'a str` (`16` byte fat pointer) và `Vnd` (`8` byte). Cả cấu trúc chỉ nặng đúng `24` byte nằm hoàn toàn trên Stack/thanh ghi với **`0` lần cấp phát Heap**, nhưng buộc phải khai báo tham số vòng đời `<'a>` để trình biên dịch chứng minh `LedgerView` không bao giờ sống lâu hơn `BankAccount` gốc mà nó đang soi vào.

Bên cạnh đó, việc gắn các trait dẫn xuất (*derive attributes*) lên `struct` cũng cần kỷ luật kiến trúc rõ ràng:

- **`Copy` vs `Clone`**: Chỉ những `struct` mà **100% trường bên trong đều là `Copy`** (như `GpsCoord`, `Vnd`, `SecurityAttestation`, `NaiveReprC`, `AutoReprRust`, `LayoutReport`) mới có thể gắn `#[derive(Copy, Clone)]`. Khi đó phép gán hoặc truyền theo giá trị chỉ là lệnh sao chép bit thuần túy (*bitwise copy*) trên Stack/thanh ghi, không có hàm giải phóng `Drop` và không bao giờ tốn Heap. Ngược lại, `BankAccount` chứa `String` **không thể** là `Copy`, chỉ có thể gắn `#[derive(Clone)]` — buộc người lập trình phải gọi `.clone()` tường minh mỗi khi thực sự muốn nhân bản vùng nhớ Heap.
- **Quy ước Truyền Tham số ABI theo Kích thước (*Pass-by-Value vs Borrow*)**: Trên kiến trúc x86-64 và ARM64 (System V / AAPCS64 ABI), những `Copy` struct nhỏ gọn từ `16` byte trở xuống như `Vnd` (`8B`), `GpsCoord` (`16B`) hoặc `SecurityAttestation` (`0B`) thường được truyền **trực tiếp qua thanh ghi CPU** (`RDI/RSI` hoặc `XMM0/XMM1`). Vì vậy hàm `Vnd::checked_add(self, rhs: Self)` nhận `self` theo giá trị **nhanh hơn** truyền `&self` (vốn phải nạp địa chỉ con trỏ rồi giải tham chiếu thêm một nhịp bộ nhớ)! Ngược lại, những `struct` lớn như `BankAccount` (`80+` byte trên Stack) luôn nhận `&self` hoặc `&mut self` để chỉ truyền đúng `1` con trỏ `8` byte thay vì chép cả khối dữ liệu mỗi lần gọi hàm.

---

### 7. Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

| Khía cạnh thiết kế | `C / C++` | `Python / JavaScript / Go` | `Rust 2024` |
|---|---|---|---|
| **Tách dữ liệu & hành vi** | C: tách rời hoàn toàn không có method; C++: gộp chặt trong `class` (dễ dính `vptr`) | Python/JS: nhồi chung trong `class` trên Heap; Go: `struct` + receiver ngoài khối | Tách sạch `struct` (dữ liệu thuần) và một hoặc nhiều `impl` (hành vi, **0 byte `vptr`**) |
| **Bố cục RAM & Padding** | C/C++: giữ đúng thứ tự trường khai báo — dev tự sắp xếp tránh padding | Python/JS: đối tượng phân mảnh trên Heap + header GC; Go: giữ thứ tự khai báo | **`#[repr(Rust)]` tự đảo trường nén RAM**; chỉ dùng `#[repr(C)]` khi cần FFI/wire ABI |
| **Quyền sử dụng đối tượng** | C++: `const` method / `&&` rvalue ref (vẫn đọc biến sau `std::move` = bẫy!) | Tham chiếu chia sẻ tự do; Go không phân biệt method chỉ đọc vs tiêu thụ | **`&self` / `&mut self` / `self` ép cứng bởi Borrow Checker** (`E0382`, `E0499`) |
| **Chống nhầm đơn vị đo** | `typedef` chỉ là bí danh mềm — vẫn gán chéo nhau bình thường | Python/JS: không kiểm tra tĩnh; Go: type alias có kiểm nhưng ít zero-cost | **Newtype `struct Vnd(u64);`** tách biệt tĩnh **100%**, chi phí runtime **`0` byte** |
| **Kiểu chứng thực ZST** | C/C++ cấm struct `0` byte chuẩn (rỗng vẫn chiếm `1` byte để phân biệt địa chỉ) | Không có ZST thuần không tốn bộ nhớ | **`struct SecurityAttestation;` = `0` byte** (biến mất hoàn toàn khỏi mã máy) |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Dùng kiểu nguyên thủy trần (`u64`, `f64`) cho các đại lượng khác bản chất**:
   - ❌ **Đối mẫu**: `fn transfer(from: &mut Account, to: &mut Account, amount: u64, fee_bps: u64)` — cực dễ truyền nhầm thứ tự `amount` và `fee_bps`, hoặc truyền `f64` vào tiền tệ như lỗi làm tròn hay nhầm đơn vị kiểu Mars Climate Orbiter.
   - ✅ **Chuẩn mực**: Bọc từng đại lượng thành **Newtype Tuple Struct** (`Vnd(u64)`, `GpsCoord(f64, f64)`). Trình biên dịch cấm cộng trộn lẫn mà chi phí bộ nhớ vẫn giữ nguyên `0` byte phụ trội.
2. **Mở `pub` toàn bộ trường cho `struct` mang bất biến nghiệp vụ**:
   - ❌ **Đối mẫu**: Để `pub balance: u64, pub is_active: bool` trên `BankAccount` khiến bất kỳ file nào trong dự án cũng có thể tự gán `acc.balance += 1_000_000;` mà không kiểm tra tràn số hay trạng thái khóa thẻ.
   - ✅ **Chuẩn mực**: Giữ trường riêng tư theo mặc định, buộc tạo qua **Smart Constructor** (`open_account -> Result<Self, String>`) và mọi biến đổi phải đi qua `&mut self` (`deposit`, `withdraw`, `transfer_to`).
3. **Dùng `&mut self` cho thao tác kết thúc vòng đời một lần**:
   - ❌ **Đối mẫu**: Viết `fn close_account(&mut self)` rồi đặt `self.is_closed = true;` — mọi chỗ gọi sau đó vẫn biên dịch trơn tru với một tài khoản đã chết và chỉ nổ lỗi lúc chạy!
   - ✅ **Chuẩn mực**: Viết `fn close_account(self, attestation: SecurityAttestation) -> SettlementReceipt` tiêu thụ luôn quyền sở hữu `self`. Mọi cố gắng chạm lại biến cũ đều bị `rustc` chặn ngay với `E0382`.
4. **Sao chép hoặc truyền theo giá trị một `struct` lớn chứa `String` chỉ để đọc**:
   - ❌ **Đối mẫu**: `fn format_summary(acc: BankAccount) -> String` — buộc người gọi hoặc mất luôn quyền sở hữu `acc`, hoặc phải `.clone()` cấp phát thêm các `String` trên Heap chỉ để in ra màn hình.
   - ✅ **Chuẩn mực**: Dùng `fn summary_line(&self) -> String` để mượn đọc miễn phí; chỉ truyền theo giá trị `self` cho các `Copy` newtype nhỏ (`Vnd::checked_add(self, rhs)`) hoặc cho các thao tác thật sự tiêu thụ tài nguyên (`close_account`, `split_account_identity`).

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Hãy tự chạy 5 thí nghiệm độc lập tăng dần dưới đây để kiểm chứng từng cơ chế từ bố cục phần cứng cho tới phương thức tiêu thụ và chuyển khoản nguyên tử:

### Thí nghiệm 1: Ba Dạng `struct` & Newtype Bảo vệ Đơn vị (`0` Chi phí Runtime)

```rust
use std::mem::size_of;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Vnd(u64);

#[derive(Debug, Clone, Copy, PartialEq)]
struct GpsCoord(f64, f64);

struct SecurityAttestation;

struct BranchLedger {
    code: String,
    location: GpsCoord,
    reserve: Vnd,
}

fn main() {
    let _seal = SecurityAttestation;
    let hanoi = GpsCoord(21.0285, 105.8542);
    let ledger = BranchLedger {
        code: String::from("HN-01"),
        location: hanoi,
        reserve: Vnd(500_000_000),
    };

    // Newtype bọc 1 trường có kích thước y hệt kiểu gốc bên trong!
    assert_eq!(size_of::<Vnd>(), size_of::<u64>());
    assert_eq!(size_of::<SecurityAttestation>(), 0);
    println!(
        "Chi nhánh {} ({:.2}, {:.2}): dự trữ {} VND",
        ledger.code, ledger.location.0, ledger.location.1, ledger.reserve.0
    );
}
```

### Thí nghiệm 2: Đo `#[repr(C)]` vs `#[repr(Rust)]` & Chứng minh `offset_of!`

```rust
use std::mem::{align_of, offset_of, size_of};

#[repr(C)]
struct RecordC {
    active: bool,
    balance: u64,
    tier: u8,
}

struct RecordRust {
    active: bool,
    balance: u64,
    tier: u8,
}

fn main() {
    let rc = RecordC { active: true, balance: 1_000, tier: 2 };
    let rr = RecordRust { active: true, balance: 1_000, tier: 2 };
    assert_eq!((rc.active, rc.balance, rc.tier), (rr.active, rr.balance, rr.tier));

    let c_size = size_of::<RecordC>();
    let r_size = size_of::<RecordRust>();
    assert_eq!(c_size, 24);
    assert_eq!(r_size, 16);
    assert_eq!(offset_of!(RecordC, balance), 8); // 7 byte padding sau `active`
    assert_eq!(offset_of!(RecordRust, balance) % align_of::<u64>(), 0);

    println!(
        "RecordC = {}B (balance@+{}) vs RecordRust = {}B (balance@{}) -> tiết kiệm {}B",
        c_size,
        offset_of!(RecordC, balance),
        r_size,
        offset_of!(RecordRust, balance),
        c_size - r_size
    );
}
```

### Thí nghiệm 3: Khối `impl`, Smart Constructor, `&self`, `&mut self` & UFCS

```rust
#[derive(Debug)]
struct Wallet {
    owner: String,
    balance: u64,
}

impl Wallet {
    // Hàm liên kết kiểm chứng đầu vào + Field Init Shorthand
    fn open(owner: String, initial: u64) -> Result<Self, &'static str> {
        if owner.trim().is_empty() {
            return Err("tên chủ ví không được trống");
        }
        Ok(Self { owner, balance: initial })
    }

    // Mượn đọc (&self)
    fn balance(&self) -> u64 {
        self.balance
    }

    // Mượn sửa (&mut self)
    fn credit(&mut self, amount: u64) -> Result<u64, &'static str> {
        self.balance = self.balance.checked_add(amount).ok_or("tràn u64")?;
        Ok(self.balance)
    }
}

fn main() {
    let mut w = Wallet::open(String::from("Lê An"), 1_000).unwrap();
    assert_eq!(w.balance(), Wallet::balance(&w)); // Auto-ref tương đương UFCS
    assert_eq!(Wallet::credit(&mut w, 500), Ok(1_500));
    println!("Ví của {}: {} VND", w.owner, w.balance());
}
```

### Thí nghiệm 4: Tiêu thụ `self`, Chứng thực Tuyến tính & *Partial Move*

```rust
struct OneTimeSeal; // KHÔNG derive Copy -> tem chỉ dùng được ĐÚNG 1 LẦN!

struct Escrow {
    id: String,
    buyer: String,
    amount: u64,
}

impl Escrow {
    fn release(self, _seal: OneTimeSeal) -> (String, u64) {
        (self.buyer, self.amount)
    }
}

fn main() {
    let escrow = Escrow {
        id: String::from("ESC-01"),
        buyer: String::from("Minh"),
        amount: 2_000_000,
    };

    // Partial Move: di chuyển `id`, sao chép `amount`, rồi tạo bản mới với `..escrow`
    let moved_id = escrow.id;
    let copied_amt = escrow.amount;
    let cloned_escrow = Escrow {
        id: format!("{moved_id}-V2"),
        amount: copied_amt + 500_000,
        ..escrow // Di chuyển `buyer` còn lại sang `cloned_escrow`!
    };

    let seal = OneTimeSeal;
    let (winner, payout) = cloned_escrow.release(seal);
    // Ở đây cả `cloned_escrow` và `seal` đều đã bị tiêu thụ hoàn toàn!
    assert_eq!(winner, "Minh");
    assert_eq!(payout, 2_500_000);
    println!("Giải ngân {payout} VND cho {winner}");
}
```

### Thí nghiệm 5: Chuyển khoản Nguyên tử (`&mut self, target: &mut Self`)

```rust
struct Ledger {
    id: &'static str,
    balance: u64,
    active: bool,
}

impl Ledger {
    fn transfer_to(&mut self, target: &mut Self, amt: u64) -> Result<(), &'static str> {
        if !self.active || !target.active {
            return Err("một trong hai tài khoản đang khóa");
        }
        let next_src = self.balance.checked_sub(amt).ok_or("không đủ số dư")?;
        let next_dst = target.balance.checked_add(amt).ok_or("đích bị tràn")?;
        // Chỉ ghi sau khi mọi kiểm tra đều qua -> bất biến nguyên tử 100%!
        self.balance = next_src;
        target.balance = next_dst;
        Ok(())
    }
}

fn main() {
    let mut a = Ledger { id: "A", balance: 1_000, active: true };
    let mut b = Ledger { id: "B", balance: 200, active: false };

    assert!(a.transfer_to(&mut b, 300).is_err());
    assert_eq!(a.balance, 1_000); // Nguồn bảo toàn nguyên vẹn dù đích bị khóa!

    b.active = true;
    a.transfer_to(&mut b, 300).unwrap();
    assert_eq!((a.balance, b.balance), (700, 500));
    println!("Chuyển khoản nguyên tử thành công: {}={}, {}={}", a.id, a.balance, b.id, b.balance);
}
```

> **Mã nguồn chuẩn thực hành đầy đủ (`code/ch09/src/main.rs`)**: Cài đặt hoàn chỉnh hệ thống sổ cái ngân hàng không `unsafe` (`#![forbid(unsafe_code)]`), `0` `#[allow(dead_code)]`, gồm `SecurityAttestation` (ZST), `GpsCoord`, `Vnd`, `BankAccount`, `SettlementReceipt`, đối chiếu bố cục `NaiveReprC` vs `AutoReprRust` qua `offset_of!`, `split_account_identity` (Partial Move) và **24 unit tests**. Chạy `cd code && cargo run -p ch09` và `cd code && cargo test -p ch09` để kiểm chứng toàn bộ.

### Giải phẫu Kiến trúc Crate `ch09` & Bất biến Cần Kiểm chứng

Crate `code/ch09/src/main.rs` hợp nhất toàn bộ lý thuyết Chương 09 vào một lõi sổ cái tài chính tất định, chạy hoàn toàn ngoại tuyến và bảo vệ cứng mọi bất biến ở cả tầng kiểu lẫn tầng kiểm tra biên:

1. **Ba Dạng `struct` Đóng Vai trò Rõ ràng (`SecurityAttestation`, `GpsCoord`, `Vnd`, `BankAccount`)**:
   - `SecurityAttestation` là Unit Struct `0` byte (`size_of == 0`, `align_of == 1`) làm tem chứng thực bắt buộc khi gọi `close_account(self, attestation)`.
   - `GpsCoord(pub f64, pub f64)` và `Vnd(pub u64)` là hai Tuple Struct phân tách tọa độ địa lý (chặn vĩ độ ngoài `[-90, 90]`, kinh độ ngoài `[-180, 180]`, `NaN`, `Infinity`) và tiền tệ nguyên (`Vnd::checked_add` / `checked_sub` loại bỏ hoàn toàn sai số `f64` và lỗi tràn `u64`).
   - `BankAccount` giấu toàn bộ `6` trường ở chế độ riêng tư, chia hành vi vào **hai khối `impl` tách biệt**: khối thứ nhất chứa các hàm liên kết khởi tạo (`open_account`, `rebase_account`) và các truy vấn `&self`; khối thứ hai chứa các chuyển đổi trạng thái `&mut self` (`deposit`, `withdraw`, `freeze`, `unfreeze`, `transfer_to`) và thao tác tiêu thụ `self` (`close_account`).
2. **Bất biến Giao dịch & Tất toán (`transfer_to` và `close_account`)**:
   - `transfer_to(&mut self, target: &mut Self, amount: Vnd)` vừa được Borrow Checker bảo vệ khỏi lỗi truyền trùng cùng một biến (`E0499`), vừa kiểm tra đồng bộ mã tài khoản, trạng thái `is_active` của cả hai phía, `amount > 0`, `checked_sub`, `checked_add` và `tx_count.checked_add(1)` *trước khi* cập nhật dù chỉ một byte trạng thái (`test_11`..`test_13`).
   - `close_account(self, attestation)` tiêu thụ dứt điểm `BankAccount` và phát hành biên lai `SettlementReceipt` ghi lại cả `was_frozen` cho mục đích kiểm toán (`test_15`, `test_16`), biến lỗi dùng lại tài khoản đã đóng thành lỗi biên dịch `E0382`.
3. **Kiểm chứng Bố cục Bộ nhớ & Partial Move (`inspect_struct_layout`, `split_account_identity`)**:
   - `inspect_struct_layout` dùng `std::mem::{size_of, align_of, offset_of!}` không `unsafe` để đo trực tiếp `NaiveReprC` (`24B`, `amount` tại `+8`) đối chiếu `AutoReprRust` (`16B`, tiết kiệm `8B` nhờ `rustc` tự đảo trường) và `SecurityAttestation` (`0B`) (`test_17`..`test_19`).
   - `split_account_identity` thực hành Partial Move: trích `account_owner` (`String` move), sao chép `balance` (`Vnd` copy) và `branch` (`GpsCoord` copy), để `rustc` tự dọn sạch `account_number` còn lại không rò rỉ Heap (`test_20`). Toàn bộ `24` unit tests bao phủ đủ ca chuẩn, biên tràn `u64::MAX`, đóng băng, `NaN/Inf`, UFCS và Partial Move.

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục nhanh |
|---|---|---|---|
| **E0599** | `no method named 'withdraw' found for struct 'BankAccount' in the current scope` | Gọi tên phương thức không có trong `impl BankAccount` hoặc gõ nhầm chính tả, hoặc sai kiểu dữ liệu. | Kiểm tra chữ ký trong `impl` và bảo đảm kiểu gọi khớp đúng phương thức đã khai báo. |
| **E0596** | `cannot borrow 'acc' as mutable, as it is not declared as mutable` | Gọi phương thức `&mut self` (như `deposit`, `freeze`) trên biến khai báo bất biến `let acc = ...`. | Đổi khai báo thành `let mut acc = ...`. |
| **E0382** | `borrow of moved value: 'acc'` (hoặc `partially moved value`) | Đã gọi phương thức nhận `self` (như `close_account`) hoặc đã thực hiện Partial Move trường không `Copy`, sau đó lại dùng tiếp `acc`. | Dùng `&self`/`&mut self` nếu muốn giữ nguyên đối tượng, hoặc đọc giá trị trước khi tiêu thụ. |
| **E0063** | `missing field 'is_active' in initializer of 'BankAccount'` | Khởi tạo trực tiếp `Struct { ... }` nhưng bỏ sót trường chưa gán và không có `..base`. | Điền đủ mọi trường hoặc đi qua hàm liên kết `BankAccount::open_account(...)`. |
| **E0499** | `cannot borrow 'acc' as mutable more than once at a time` | Truyền cùng một biến cho cả receiver `&mut self` và tham số `&mut Self` (như `acc.transfer_to(&mut acc, ...)`). | Chỉ chuyển khoản giữa hai tài khoản phân biệt; Rust chặn aliasing khả biến ngay lúc biên dịch. |
| **E0616** | `field 'balance' of struct 'BankAccount' is private` | Mã ở mô-đun bên ngoài cố đọc hoặc gán thẳng trường nội bộ không gắn `pub`. | Gọi phương thức công khai như `acc.balance()`, `acc.deposit(...)` để tôn trọng bất biến. |

### Chẩn đoán Thực tế Khi Dùng Sau Tiêu thụ (`E0382`) & Aliasing Khả biến (`E0499`)

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (dùng `rust,ignore` để minh hoạ):
struct Token;
struct Account { id: String, balance: u64 }

impl Account {
    fn transfer(&mut self, dst: &mut Self, amt: u64) {
        self.balance -= amt;
        dst.balance += amt;
    }
    fn close(self, _t: Token) -> u64 {
        self.balance
    }
}

fn broken_usage() {
    let mut a = Account { id: String::from("01"), balance: 100 };
    a.transfer(&mut a, 20);      // E0499: mượn `&mut a` hai lần đồng thời!
    let _payout = a.close(Token);
    println!("{}", a.id);        // E0382: `a` đã bị tiêu thụ ở `close(self)`!
}
```

Đầu ra chẩn đoán từ `rustc`:

```text
error[E0499]: cannot borrow `a` as mutable more than once at a time
  --> src/main.rs:17:16
   |
17 |     a.transfer(&mut a, 20);      // E0499: mượn `&mut a` hai lần đồng thời!
   |     - -------- ^^^^^^ second mutable borrow occurs here
   |     | |
   |     | first borrow later used by call
   |     first mutable borrow occurs here

error[E0382]: borrow of moved value: `a`
  --> src/main.rs:19:20
   |
16 |     let mut a = Account { id: String::from("01"), balance: 100 };
   |         ----- move occurs because `a` has type `Account`, which does not implement the `Copy` trait
17 |     a.transfer(&mut a, 20);      // E0499: mượn `&mut a` hai lần đồng thời!
18 |     let _payout = a.close(Token);
   |                     ------------ `a` moved due to this method call
19 |     println!("{}", a.id);        // E0382: `a` đã bị tiêu thụ ở `close(self)`!
   |                    ^^^^ value borrowed here after move
   |
note: `Account::close` takes ownership of the receiver `self`, which moves `a`
  --> src/main.rs:10:14
   |
10 |     fn close(self, _t: Token) -> u64 {
   |              ^^^^
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ
1. **Ba dạng `struct` cho ba mục đích rõ ràng**: Classic Struct có tên trường rõ nghĩa; Tuple Struct & Newtype (`Vnd`, `GpsCoord`) tách đơn vị với `0` byte chi phí thêm; Unit Struct (`SecurityAttestation`) là kiểu `0` byte làm bằng chứng tĩnh.
2. **Hiểu phần cứng đằng sau `#[repr(Rust)]` vs `#[repr(C)]`**: Mặc định `rustc` tự đảo thứ tự trường để cắt giảm byte đệm (`AutoReprRust` giảm `24B -> 16B`), còn `#[repr(C)]` chỉ dùng khi giao tiếp ABI/FFI cố định.
3. **Tách `struct` khỏi `impl` và chọn đúng sắc thái `self`**: `&self` để đọc an toàn; `&mut self` để biến đổi độc quyền (chặn `E0499`); `self` để tiêu thụ vĩnh viễn đối tượng kết thúc vòng đời (chặn `E0382`).
4. **Đóng gói bất biến qua Smart Constructor & Trường Riêng tư**: Giấu trường nội bộ khỏi truy cập tự do bên ngoài, buộc khởi tạo và cập nhật đi qua hàm liên kết và phương thức có kiểm chứng `Result`.
5. **Cẩn trọng khi dùng `..base` và *Partial Move***: Trường `Copy` được chép bit, còn trường sở hữu (`String`) bị di chuyển quyền sở hữu sang thực thể mới cùng cơ chế Drop Flags tự chống *Double Free*.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Classic Struct `Rectangle` với Smart Constructor & Phương thức)**:
   Tạo `struct Rectangle` với hai trường riêng tư `length: f64` và `width: f64`. Trong khối `impl Rectangle`, cài đặt:
   - Hàm liên kết `new(length: f64, width: f64) -> Result<Self, String>` từ chối kích thước không hữu hạn (`NaN`, `Infinity`) hoặc `<= 0.0`.
   - Các phương thức `&self`: `area(&self) -> f64`, `perimeter(&self) -> f64`, `is_square(&self) -> bool`.
   - Phương thức `&mut self`: `scale(&mut self, factor: f64) -> Result<(), String>` nhân cả hai cạnh với `factor` sau khi kiểm chứng `factor.is_finite() && factor > 0.0`.

2. **Bài tập 2 (Trung bình — Tuple Struct `OrderCosts` dùng `Vnd` & Tiêu thụ `self`)**:
   Kết hợp kiểu `Vnd` của `ch09`, định nghĩa Tuple Struct `struct OrderCosts(Vnd, Vnd, Vnd);` đại diện `(tiền_hàng, phí_vận_chuyển, phí_đóng_gói)`. Trong `impl OrderCosts`, viết:
   - `new(item: Vnd, shipping: Vnd, packaging: Vnd) -> Self`.
   - `total(&self) -> Result<Vnd, String>` cộng tổng ba khoản qua `Vnd::checked_add` để chống tràn `u64`.
   - `finalize_with_discount(self, discount: Vnd) -> Result<Vnd, String>` tiêu thụ `self` và trừ khuyến mãi bằng `Vnd::checked_sub`, trả lỗi rõ nếu mức giảm vượt quá tổng tiền hàng.

3. **Bài tập 3 (Nâng cao — Hợp nhất API `ch09`: Tất toán Hàng loạt Bằng Witness `SecurityAttestation`)**:
   Sử dụng `BankAccount`, `SecurityAttestation`, `SettlementReceipt` và `Vnd` của `code/ch09/src/main.rs`, viết hàm `settle_batch(accounts: Vec<BankAccount>, attestation: SecurityAttestation) -> Result<(Vec<SettlementReceipt>, Vnd), String>` tiêu thụ toàn bộ vector `accounts`, đóng từng tài khoản qua `account.close_account(attestation)` (tận dụng `SecurityAttestation: Copy` nặng `0` byte!), thu thập danh sách biên lai và cộng dồn tổng chi trả bằng `Vnd::checked_add`. Kiểm chứng cả ca thành công lẫn ca tràn ngưỡng `u64::MAX`.

---

### Gợi ý & Lời giải

<details>
<summary><b>Bài tập 1 — Gợi ý</b></summary>

Khai báo `length` và `width` không gắn `pub` để buộc mọi điểm tạo đi qua `Rectangle::new`. Trong `scale(&mut self, factor: f64)`, kiểm tra `factor.is_finite() && factor > 0.0` trước rồi mới nhân `self.length *= factor; self.width *= factor;`, tương tự nguyên tắc không làm nửa vời của `ch09`.
</details>

<details>
<summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
#[derive(Debug, Clone, Copy, PartialEq)]
struct Rectangle {
    length: f64,
    width: f64,
}

impl Rectangle {
    fn new(length: f64, width: f64) -> Result<Self, String> {
        if !length.is_finite() || length <= 0.0 {
            return Err(format!("chiều dài không hợp lệ: {length}"));
        }
        if !width.is_finite() || width <= 0.0 {
            return Err(format!("chiều rộng không hợp lệ: {width}"));
        }
        Ok(Self { length, width })
    }

    fn area(&self) -> f64 {
        self.length * self.width
    }

    fn perimeter(&self) -> f64 {
        2.0 * (self.length + self.width)
    }

    fn is_square(&self) -> bool {
        (self.length - self.width).abs() < 1e-12
    }

    fn scale(&mut self, factor: f64) -> Result<(), String> {
        if !factor.is_finite() || factor <= 0.0 {
            return Err(format!("hệ số tỷ lệ không hợp lệ: {factor}"));
        }
        self.length *= factor;
        self.width *= factor;
        Ok(())
    }
}

fn main() {
    assert!(Rectangle::new(0.0, 4.0).is_err());
    assert!(Rectangle::new(f64::NAN, 4.0).is_err());

    let mut rect = Rectangle::new(5.0, 3.0).unwrap();
    assert_eq!(rect.area(), 15.0);
    assert_eq!(rect.perimeter(), 16.0);
    assert!(!rect.is_square());

    assert!(rect.scale(-2.0).is_err());
    rect.scale(2.0).unwrap();
    assert_eq!(rect.area(), 60.0);
    assert!(Rectangle::new(4.0, 4.0).unwrap().is_square());
    println!("Rectangle kiểm chứng xong: area={}, perimeter={}", rect.area(), rect.perimeter());
}
```
</details>

<details>
<summary><b>Bài tập 2 — Gợi ý</b></summary>

Truy xuất 3 phần tử của `OrderCosts` qua `self.0`, `self.1`, `self.2`. Dùng `self.0.checked_add(self.1)` rồi `.and_then(|sub| sub.checked_add(self.2))` để ghép phép cộng an toàn, sau đó gọi `self.total()?.checked_sub(discount)` trong `finalize_with_discount(self, discount)`.
</details>

<details>
<summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct OrderCosts(Vnd, Vnd, Vnd);

impl OrderCosts {
    const fn new(item: Vnd, shipping: Vnd, packaging: Vnd) -> Self {
        Self(item, shipping, packaging)
    }

    fn total(&self) -> Result<Vnd, String> {
        self.0
            .checked_add(self.1)
            .and_then(|partial| partial.checked_add(self.2))
            .ok_or_else(|| "tổng chi phí đơn hàng vượt ngưỡng u64::MAX".to_string())
    }

    fn finalize_with_discount(self, discount: Vnd) -> Result<Vnd, String> {
        let gross = self.total()?;
        gross.checked_sub(discount).ok_or_else(|| {
            format!(
                "giảm giá {} VND vượt quá tổng đơn {} VND",
                discount.amount(),
                gross.amount()
            )
        })
    }
}

fn main() {
    let order = OrderCosts::new(Vnd::new(250_000), Vnd::new(30_000), Vnd::new(10_000));
    assert_eq!(order.total(), Ok(Vnd::new(290_000)));
    assert_eq!(order.finalize_with_discount(Vnd::new(40_000)), Ok(Vnd::new(250_000)));

    let overflow_order = OrderCosts::new(Vnd::new(u64::MAX), Vnd::new(1), Vnd::ZERO);
    assert!(overflow_order.total().is_err());

    let small_order = OrderCosts::new(Vnd::new(50_000), Vnd::ZERO, Vnd::ZERO);
    assert!(small_order.finalize_with_discount(Vnd::new(60_000)).is_err());
    println!("OrderCosts kiểm thử xong với Vnd chống tràn!");
}
```
</details>

<details>
<summary><b>Bài tập 3 — Gợi ý</b></summary>

Dùng `for acc in accounts { let receipt = acc.close_account(attestation); ... }` (vòng lặp `for acc in accounts` tự động tiêu thụ từng `BankAccount` theo quyền sở hữu). Sau đó cộng `total_payout = total_payout.checked_add(receipt.final_payout).ok_or_else(...)?`.
</details>

<details>
<summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
fn settle_batch(
    accounts: Vec<BankAccount>,
    attestation: SecurityAttestation,
) -> Result<(Vec<SettlementReceipt>, Vnd), String> {
    let mut receipts = Vec::with_capacity(accounts.len());
    let mut total_payout = Vnd::ZERO;

    for account in accounts {
        let receipt = account.close_account(attestation);
        total_payout = total_payout
            .checked_add(receipt.final_payout)
            .ok_or_else(|| "tổng tiền tất toán vượt ngưỡng u64::MAX".to_string())?;
        receipts.push(receipt);
    }

    Ok((receipts, total_payout))
}

fn main() {
    let hanoi = GpsCoord::new(21.0285, 105.8542).unwrap();
    let acc1 = BankAccount::open_account(
        "BATCH-01".into(), "An".into(), hanoi, Vnd::new(400_000),
    ).unwrap();
    let mut acc2 = BankAccount::open_account(
        "BATCH-02".into(), "Bình".into(), hanoi, Vnd::new(600_000),
    ).unwrap();
    acc2.freeze().unwrap();

    let (receipts, total) = settle_batch(vec![acc1, acc2], SecurityAttestation::issue()).unwrap();
    assert_eq!(receipts.len(), 2);
    assert!(!receipts[0].was_frozen);
    assert!(receipts[1].was_frozen);
    assert_eq!(total, Vnd::new(1_000_000));

    // Kiểm tra bảo vệ tràn u64 khi cộng dồn nhiều tài khoản cực lớn
    let big1 = BankAccount::open_account("BIG-1".into(), "Cường".into(), hanoi, Vnd::new(u64::MAX)).unwrap();
    let big2 = BankAccount::open_account("BIG-2".into(), "Dũng".into(), hanoi, Vnd::new(1)).unwrap();
    assert!(settle_batch(vec![big1, big2], SecurityAttestation::issue()).is_err());

    println!("Tất toán hàng loạt {} tài khoản, tổng chi trả {} VND", receipts.len(), total.amount());
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Steve Klabnik & Carol Nichols — *The Rust Programming Language* (Ch. 5–10: Struct, Enum, Error Handling, Trait & Generics).
2. Jon Gjengset — *Rust for Rustaceans* (No Starch Press, Ch. 1–2: Type Design & Trait Bounds).
3. Andrew Gallant (BurntSushi) — *Error Handling in Rust* & *The Rust Reference: Trait System* (<https://doc.rust-lang.org/reference/>).
