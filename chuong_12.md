# Chương 12: Giao ước hành vi, Kiểu tổng quát và Tổ chức dự án (Traits, Generics, Modules & Crates)

## Giới thiệu & Mục tiêu học tập

Trong kỹ nghệ phần mềm quy mô lớn, hai sự cố kiến trúc đối lập nhau luôn lặp đi lặp lại ở ranh giới trừu tượng hóa và mô-đun hóa. Ở cực thứ nhất, nhiều hệ thống viết bằng C++ lạm dụng mẫu hàm tổng quát (*templates*) không có ràng buộc giao diện rõ ràng: chỉ cần truyền một kiểu dữ liệu thiếu toán tử so sánh vào sâu trong thư viện, trình biên dịch lập tức xả ra hàng trăm dòng thông báo lỗi lồng nhau từ bên trong mã nguồn thư viện thay vì chỉ ra sai sót ngay tại chỗ gọi. Nghiêm trọng hơn, khi các đội kỹ sư nhân bản các hàm xử lý đồ sộ cho hàng chục kiểu thiết bị khác nhau trong firmware nhúng hoặc bộ máy khớp lệnh độ trễ thấp, kích thước tệp nhị phân phình to bất thường (**code bloat**) và đẩy các hàm nóng văng khỏi bộ nhớ đệm lệnh `L1 i-cache` của CPU, đánh mất toàn bộ lợi thế tốc độ của biên dịch tĩnh.

Ở cực đối diện, các hệ thống điều khiển cảm biến, cổng thanh toán hay plugin viết bằng Python, JavaScript hoặc Go thường chọn đa hình động muộn hoặc kiểm tra kiểu lúc chạy (*duck typing* / *reflection*). Một driver cảm biến mới vừa bổ sung vào đội thiết bị có thể biên dịch hoặc khởi động trơn tru, nhưng đến nửa đêm khi hệ thống kích hoạt nhánh báo động khẩn cấp mới phát nổ ngoại lệ thiếu phương thức, hoặc âm thầm đọc sai giá trị vì một mô-đun bên ngoài gán đè trực tiếp vào thuộc tính nội bộ chưa qua kiểm chứng. Kết hợp nền tảng biểu diễn bộ nhớ ở [Chương 05](./chuong_05.md), vòng đời tham chiếu `'a` và `'long: 'short` ở [Chương 08](./chuong_08.md), đóng gói cấu trúc dữ liệu và `Drop` ở [Chương 09](./chuong_09.md), kiểu tổng `enum` ở [Chương 10](./chuong_10.md) cùng cơ chế lan truyền lỗi `?` qua `From` ở [Chương 11](./chuong_11.md), chương này trang bị cho bạn bộ ba công cụ kiến trúc trụ cột của Rust 2024: **Kiểu tổng quát (`Generics`)**, **Giao ước hành vi (`Traits`)** (cả phân phối tĩnh lẫn động), và **Hệ thống tổ chức Mô-đun & Crate (`Modules & Crates`)** — đồng thời mở đường trực tiếp cho lập trình hàm với `Iterator` ở [Chương 16](./chuong_16.md), đại số kiểu ở [Chương 18](./chuong_18.md), mô hình hóa miền ở [Chương 20](./chuong_20.md) và con trỏ thông minh ở [Chương 27](./chuong_27.md). Bạn có thể tra cứu mọi thuật ngữ Việt–Anh chuẩn hóa tại [GLOSSARY.md](./GLOSSARY.md).

Mục tiêu học tập của chương này:
- Thiết kế kiểu tổng quát và phân tích đánh đổi đơn hình hóa trên bộ nhớ đệm CPU.
- Định nghĩa trait, phương thức mặc định, supertrait và ràng buộc với mệnh đề where.
- Phân biệt phân phối tĩnh và đối tượng trait động kèm bố cục con trỏ béo vtable.
- Vận dụng kiểu liên kết, quy tắc mồ côi, kiểu bọc newtype và trait chuyển đổi.
- Tổ chức cây mô-đun crate với mức hiển thị pub, pub(crate) và đóng gói bất biến.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Hãy hình dung kiến trúc của một **tổng hành dinh tự động hóa tòa nhà thông minh** nơi ba khái niệm Generics, Traits và Modules phối hợp chặt chẽ giống ba quy trình tổ chức công nghiệp ngoài đời thực:

```text
┌──────────────────────────────────────────────────────────────────────────────────────┐
│            MÔ HÌNH ĐỜI SỐNG VỀ GENERICS, TRAITS (STATIC/DYN) & MODULES               │
├──────────────────────────────────────────────────────────────────────────────────────┤
│  KHUÔN ĐÚC CÔNG NGHIỆP   │    CHUẨN CỔNG USB TYPE-C       │  TÒA NHÀ PHÒNG BAN       │
│   (Generics <T> & Mono)  │  (Trait Bounds vs dyn Trait)   │  (Modules, pub & New)    │
│                          │                                │                          │
│ - 1 bản thiết kế khuôn   │ - Giao ước chân cắm cố định    │ - Nội bộ phòng (private) │
│   kèm tiêu chuẩn vật     │ - Hàn thẳng chân đồng lên      │ - Thẻ nội bộ công ty     │
│   liệu (Trait Bounds)    │   bo mạch -> Tĩnh (0 overhead) │   (pub(crate))           │
│ - Đúc ra dây chuyền      │ - Cắm qua ổ cắm vạn năng kèm   │ - Cửa tiếp tân xuất      │
│   riêng cho từng loại    │   bảng hướng dẫn (vtable) ->   │   khẩu (pub / pub use)   │
│   cảm biến lúc biên dịch │   Động (gắn nhiều hãng chung)  │ - Con dấu sở hữu         │
│   nhưng quá nhiều khuôn  │                                │   (Orphan Rule/Newtype)  │
│   to sẽ chật nhà xưởng   │                                │                          │
└──────────────────────────┴────────────────────────────────┴──────────────────────────┘
```

- **Khuôn đúc có kiểm định chất lượng (`Generics <T>` + `Trait Bounds`)**: Trong một nhà máy sản xuất thiết bị, bạn không thiết kế lại dây chuyền kiểm tra từ đầu cho từng dòng cảm biến mới; bạn thiết kế một **khuôn quy trình tổng quát `<T>`**. Điểm khác biệt then chốt của Rust so với khuôn đúc thô sơ là **bản thiết kế khuôn ghi sẵn điều kiện vật liệu đầu vào** (`where T: Sensor`). Nếu kỹ sư thử đưa một khối gỗ không chịu nhiệt vào khuôn đòi hỏi hợp kim đạt chuẩn `Sensor`, bản vẽ lập tức bị từ chối ngay trên bàn thiết kế trước khi mở lò đúc. Khi mọi tiêu chuẩn đều đạt, dây chuyền sản xuất tạo riêng từng máy chuyên dụng cho từng loại vật liệu (đơn hình hóa) để lúc vận hành thực tế đạt tốc độ tối đa không cần kiểm tra lại chuẩn nữa.
- **Chuẩn cổng USB Type-C hàn chết vs ổ cắm đa năng (`Static Dispatch` vs `dyn Trait`)**: Mọi thiết bị muốn kết nối vào trung tâm điều khiển đều phải ký vào **giao ước hành vi (`trait Sensor`)**: cam kết cung cấp đúng bốn chân tín hiệu bắt buộc (`id`, `location`, `read_value`, `unit`, `threshold`) và có thể hưởng sẵn phần mạch kiểm tra mặc định (`is_alert`, `report_line`). Khi bạn lắp dây truyền dẫn trực tiếp vào một con chip cố định biết trước hãng (`evaluate_static::<TempSensor>`), thợ kỹ thuật hàn thẳng dây đồng từ chân chip sang bộ xử lý — nhanh tuyệt đối, không qua bất kỳ cầu nối nào. Ngược lại, khi bạn cần lắp một **giá đỡ chung chứa hỗn hợp cảm biến nhiệt độ, cảm biến khói và cảm biến độ ẩm (`Vec<Box<dyn Sensor>>`)** cùng rút ra cắm vào linh hoạt, mỗi thiết bị khi cắm vào ổ phải mang theo một **tấm thẻ bảng mạch chỉ đường (`vtable`)** để trung tâm tra xem chân đọc dữ liệu của loại cảm biến này nằm ở địa chỉ nào.
- **Tòa nhà phòng ban phân quyền & Tem thương hiệu (`Modules`, `pub`, `pub(crate)`, `Orphan Rule`)**: Trong công ty vận hành tòa nhà, phòng Thiết bị (`mod smart_devices`), phòng Hiệu chuẩn (`mod calibration`) và phòng Điều khiển (`mod control_center`) đều có không gian làm việc riêng. Mặc định, mọi tài liệu và ngăn tủ trong phòng đều **khóa kín (`private`)**. Để bộ phận Hiệu chuẩn điều chỉnh được độ lệch cảm biến nhiệt độ mà không mở cửa cho khách hàng bên ngoài tự ý sửa bừa, trưởng phòng dán nhãn **cấp quyền nội bộ toàn công ty (`pub(crate)`)** lên riêng ô hiệu chuẩn, giữ nguyên khóa kín lên giá trị đo gốc. Cuối cùng, **Quy tắc mồ côi (*Orphan Rule*)** giống quy định bảo hộ thương hiệu: bạn không thể tự ý dán thêm tính năng lên sản phẩm của một hãng ngoài lên lên một tiêu chuẩn cũng của hãng khác (vì nếu hai công ty làm ngược nhau, thị trường sẽ xung đột); muốn tùy biến cách hiển thị cho danh sách chuẩn `Vec<String>`, bạn đặt nó vào chiếc hộp đóng gói mang thương hiệu của chính mình (**mẫu Newtype `SensorSummaryList`**).

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Kiểu Tổng quát (`Generics <T>`), Đơn hình hóa (*Monomorphization*) & Áp lực *I-Cache*

Kiểu tổng quát (*Generics*) cho phép bạn viết một định nghĩa hàm, `struct`, `enum` hoặc khối `impl` duy nhất nhưng làm việc được trên vô số kiểu dữ liệu cụ thể khác nhau mà **không đánh đổi an toàn kiểu tĩnh** và **không cần hộp hóa (*boxing*) dữ liệu lên Heap**. Bạn đã gặp hai ví dụ kinh điển của thư viện chuẩn từ các chương trước: `Option<T>` ở [Chương 10](./chuong_10.md) và `Result<T, E>` ở [Chương 11](./chuong_11.md). Thay vì phải viết `OptionI32`, `OptionString`, `OptionTempSensor`, bạn chỉ định nghĩa một lần với tham số kiểu `<T>`.

Tuy nhiên, điểm làm nên bản sắc kỹ nghệ của Rust nằm ở **thời điểm kiểm tra kiểu** và **cách sinh mã máy** của trình biên dịch `rustc`:

```text
SO SÁNH ĐƯỜNG ỐNG BIÊN DỊCH HÀM TỔNG QUÁT: C++ TEMPLATES vs JAVA ERASURE vs RUST 2024

[1] Rust 2024: Kiểm tra 1 lần theo Trait Bound -> Đơn hình hóa ở MIR -> Tối ưu LLVM
    fn eval<T: Sensor>(s: &T)
       │
       ├──► Bước 1 (Typecheck — CHỈ 1 LẦN ngay tại định nghĩa hàm!):
       │    Kiểm tra thân `eval` CHỈ được gọi các phương thức có trên `Sensor`.
       │    Nếu thiếu bound -> Báo lỗi E0277 / E0599 GỌN GÀNG ngay tại thân hoặc nơi gọi!
       │
       ├──► Bước 2 (Monomorphization ở MIR — khi biên dịch chương trình dùng):
       │    Thấy gọi với `TempSensor` và `SmokeSensor` -> nhân bản 2 bản chuyên biệt:
       │      • fn eval::<TempSensor>(s: &TempSensor)  [gọi trực tiếp TempSensor::read_value]
       │      • fn eval::<SmokeSensor>(s: &SmokeSensor) [gọi trực tiếp SmokeSensor::read_value]
       │
       └──► Bước 3 (LLVM Backend):
            Nội tuyến (inline) thân hàm đọc trường `self.celsius.0` -> 1-2 lệnh CPU!
            KHÔNG vtable, KHÔNG con trỏ gián tiếp, KHÔNG kiểm tra kiểu lúc chạy!

[2] Java / C# Generics (Java Type Erasure):
    Xóa kiểu `T` thành `Object` -> ép mọi kiểu nguyên thủy phải boxing lên Heap -> tốn GC & pointer chase!

[3] C++ Templates (trước C++20 Concepts):
    Không kiểm tra thân template khi định nghĩa -> chờ tới lúc gắn kiểu cụ thể mới "dán" văn bản
    vào từng chỗ gọi -> lỗi phát sinh sâu trong ruột thư viện, thông báo lỗi dài hàng trang!
```

Quá trình **Đơn hình hóa (*Monomorphization*)** hoạt động như sau: bất cứ khi nào bạn gọi một hàm generic hoặc khởi tạo một cấu trúc generic `RingAudit<TempSensor>`, trình biên dịch `rustc` đọc bản thiết kế generic tại tầng **MIR (*Mid-level Intermediate Representation*)** và sinh ra một phiên bản mã máy hoàn toàn độc lập được thay thế mọi vị trí `T` bằng kiểu cụ thể đó. Dưới góc nhìn của CPU khi thực thi tệp nhị phân, hàm generic biến mất hoàn toàn — thay vào đó là các hàm chuyên biệt nhanh y hệt như khi bạn tự sao chép bằng tay từng phiên bản riêng cho `TempSensor` và `SmokeSensor`. Nhờ biết chính xác địa chỉ hàm đích lúc biên dịch, bộ tối ưu hóa LLVM có thể **nội tuyến (*inline*)** lời gọi `sensor.read_value()` thẳng vào thân `evaluate_static`, loại bỏ luôn chi phí nhảy hàm (`CALL`/`RET`) và giúp bộ nhớ đệm CPU dự đoán nhánh hoàn hảo.

Dẫu vậy, kỹ sư hệ thống phải hiểu rõ **mặt trái vật lý** của Đơn hình hóa: nó không phải phép màu miễn phí hoàn toàn, mà là sự **đánh đổi giữa tốc độ thực thi và kích thước mã nhị phân cộng thời gian biên dịch**:

1. **Phình mã nhị phân (*Code Bloat*)**: Nếu bạn viết một hàm phân tích nhật ký dài `400` dòng nhận `<T: Sensor>` rồi gọi hàm đó cho `30` loại cảm biến khác nhau trong crate (hoặc xuyên qua nhiều crate phụ thuộc), `rustc` và LLVM buộc phải sinh, tối ưu và nhồi **30 bản sao mã máy độc lập** vào phân vùng `.text` của tệp thực thi.
2. **Áp lực bộ nhớ đệm lệnh (*Instruction Cache — `L1 i-cache` Thrashing*)**: Trên CPU hiện đại (x86-64 lẫn Apple Silicon / ARM64), bộ nhớ đệm lệnh cấp 1 (`L1 i-cache`) thường chỉ rộng **`32` KB đến `64` KB** mỗi nhân. Khi `30` bản sao của cùng một thuật toán nặng nằm rải rác trên nhiều trang nhớ khác nhau cùng luân phiên chạy, các dòng lệnh liên tục hất văng lẫn nhau ra khỏi `L1 i-cache` (*cache miss*), buộc CPU phải dừng chờ nạp lại lệnh từ `L2`/`L3` hoặc RAM — đôi khi làm chương trình **chậm hơn** cả phương án dùng chung một bản mã duy nhất!
3. **Kỹ thuật giải quyết chuẩn Rust — Tách lõi không tổng quát (*Outlining / Monomorphization Reduction*)**: Khi một hàm generic có phần xử lý nặng không thực sự phụ thuộc vào kiểu `T`, đừng để cả thân hàm đồ sộ nằm trong phạm vi generic! Hãy giữ phần vỏ `<T: Sensor>` thật mỏng — chỉ làm nhiệm vụ trích xuất dữ liệu hoặc chuyển đổi sang tham chiếu không generic (`&dyn Sensor` hoặc lát cắt `&[u8]`) — rồi đẩy phần logic nặng vào một hàm trợ giúp bình thường. Crate `code/ch12/src/main.rs` áp dụng chính kỹ thuật này ngay trong mô-đun `control_center`: cả `evaluate_static<T: Sensor>`, `monitor_metrics<T: Sensor>` lẫn `evaluate_dynamic(&dyn Sensor)` đều hội tụ về một hàm lõi không generic `snapshot_with_threshold` (hoặc hàm tách sạch logic định dạng), ngăn chặn nhân bản mã dựng `MetricSnapshot` qua nhiều kiểu cảm biến.

Bên cạnh hàm generic, bạn có thể gắn tham số kiểu `<T>` trực tiếp lên `struct` và `enum`:

```rust
struct RingAudit<T> {
    capacity: usize,
    items: Vec<T>,
}
```

Cũng như hàm, `RingAudit<TempSensor>` và `RingAudit<i32>` là **hai kiểu hoàn toàn khác nhau** trong bộ nhớ: `RingAudit<TempSensor>` xếp thẳng các khối `TempSensor` nối tiếp nhau trên vùng đệm liền kề của `Vec` (bạn sẽ đào sâu ở [Chương 26](./chuong_26.md)), không hề có con trỏ bọc trung gian. Ngoài ra, Rust hỗ trợ **Hằng số Tổng quát (*Const Generics*)** dạng `struct Window<T, const N: usize>([T; N])`, trong đó kích thước mảng cố định `N` là một phần của hệ thống kiểu và hoàn toàn nằm trên Stack không cấp phát Heap.

---

### 2. Giao ước Hành vi (*Traits*), Phương thức Mặc định, *Supertraits* & *Blanket Implementations*

Nếu `struct` định nghĩa *dữ liệu nào được lưu trong RAM* và `enum` định nghĩa *các trạng thái hợp lệ rời nhau*, thì **`trait`** định nghĩa **giao ước hành vi chung**: một tập các phương thức, hằng số hoặc kiểu liên kết mà bất kỳ kiểu dữ liệu nào muốn đóng vai trò đó bắt buộc phải cung cấp. Khác với kế thừa lớp (*class inheritance*) trong Java hay C++ vốn trói chặt dữ liệu cha-con vào cùng một cây phả hệ, Rust thiết kế `trait` theo mô hình **tổng hợp giao diện (*composition over inheritance*)**: bất kỳ `struct` hay `enum` nào — thậm chí cả kiểu nguyên thủy như `i32` hay `f64` — đều có thể cài đặt độc lập nhiều `trait` khác nhau qua các khối `impl Trait for Type` tách biệt.

Hãy quan sát cấu trúc giải phẫu đầy đủ của một `trait` có **Supertrait**, **phương thức bắt buộc** và **phương thức mặc định** như trong `smart_devices`:

```rust
use std::fmt::Display;

pub trait Sensor: Display {
    // 1. Nhóm phương thức bắt buộc: mọi kiểu triển khai `Sensor` PHẢI viết rõ.
    fn id(&self) -> &DeviceId;
    fn location(&self) -> &str;
    fn read_value(&self) -> f64;
    fn unit(&self) -> &str;
    fn threshold(&self) -> f64;

    // 2. Nhóm phương thức mặc định: tự động thừa hưởng, được phép gọi các phương thức bắt buộc
    //    VÀ gọi các phương thức thuộc supertrait `Display` (như `format!("{self}")`).
    fn is_alert(&self) -> bool {
        self.read_value() >= self.threshold()
    }

    fn status_badge(&self) -> &'static str {
        if self.is_alert() { "CẢNH BÁO" } else { "AN TOÀN" }
    }
}
```

Ba cơ chế kỹ thuật quan trọng ẩn bên dưới định nghĩa gọn gàng trên:

1. **Ràng buộc Kế thừa Giao ước (*Supertrait* `trait Sensor: Display`)**: Ký hiệu `: Display` sau tên trait không phải "kế thừa trường dữ liệu từ lớp cha `Display`". Nó thực chất là viết tắt cho ràng buộc `where Self: Display`: **bất kỳ kiểu nào muốn ký vào hợp đồng `Sensor` đều phải hoàn thành hợp đồng `Display` trước** (hoặc đồng thời). Nhờ bảo đảm tĩnh này, phương thức mặc định `report_line(&self)` bên trong `trait Sensor` — và mọi hàm generic nhận `T: Sensor` — đều được quyền định dạng `{self}` bằng `Display` mà không cần người viết lặp lại bound `T: Sensor + Display` ở hàng chục nơi khác nhau. Nếu bạn viết `impl Sensor for NewSensor` mà quên `impl Display for NewSensor`, `rustc` lập tức chặn lại với mã lỗi `E0277` chỉ rõ ràng buộc supertrait bị thiếu.
2. **Phương thức Mặc định (*Default Methods*) & Quyền Ghi đè (*Override*)**: Trong các ngôn ngữ không có phương thức mặc định hoặc dùng kế thừa truyền thống, mỗi loại cảm biến mới đều phải lặp lại công thức kiểm tra ngưỡng `is_alert()` và định dạng chuỗi `report_line()`. Nhờ cho phép thân hàm mặc định gọi các phương thức bắt buộc qua `self`, bạn chỉ viết logic tổng hợp **một lần duy nhất** trên trait. Nếu sau này có một cảm biến đặc biệt (chẳng hạn cảm biến áp suất âm báo động khi giá trị *giảm xuống dưới* ngưỡng thay vì tăng vượt ngưỡng), nó chỉ việc **viết đè riêng hàm `is_alert(&self)`** trong khối `impl Sensor for PressureSensor`, giữ nguyên toàn bộ các phần còn lại! (Lưu ý: từ bên trong khối `impl` ghi đè, không có từ khóa `super.is_alert()` như Java để gọi ngược lại bản mặc định của trait).
3. **Các Trait Cốt lõi trong Thư viện Chuẩn (`std`)**: Hầu hết các kiểu dữ liệu chuẩn mực trong Rust đều gắn hoặc cài đặt năm trait nền tảng sau:
   - `Debug` (`{:?}`): định dạng phục vụ lập trình viên kiểm tra nội bộ và ghi log chẩn đoán; gần như mọi kiểu công khai đều nên `#[derive(Debug)]` (trừ khi cố ý giấu bí mật bảo mật hoặc chứa trường không hỗ trợ `Debug`).
   - `Display` (`{}`): định dạng hướng tới người dùng cuối; không có `#[derive(Display)]` mặc định trong `std` vì cách trình bày giao diện phụ thuộc vào ngữ cảnh nghiệp vụ của từng dự án.
   - `Clone` & `Copy`: `Clone` khai báo khả năng nhân bản tường minh (có thể tốn cấp phát Heap với `String`/`Vec`), còn `Copy` là *marker trait* (không có phương thức nào) đánh dấu kiểu chỉ gồm dữ liệu thuần sao chép bit rẻ trên Stack.
   - `PartialEq` / `Eq` & `PartialOrd` / `Ord`: phân biệt rõ phép so sánh phản xạ không toàn phần trên số thực dấu phẩy động (`f64::NAN != f64::NAN` nên `Celsius(f64)` chỉ đạt `PartialEq`, không thể đạt `Eq`) với quan hệ tương đương toàn phần của số nguyên hoặc chuỗi (`DeviceId` đạt cả `Eq` và `Ord`).
   - `Default`: cung cấp giá trị khởi tạo mặc định hợp lệ (`TempSensor::default()`).

Ngoài việc cài trait trực tiếp cho một kiểu đơn lẻ, Rust cung cấp công cụ quyền năng nhất để mở rộng hàng loạt kiểu cùng lúc: **Cài đặt Bao trùm (*Blanket Implementation*)** kết hợp **Extension Trait**. Hãy xem đoạn mã từ `smart_devices`:

```rust
pub trait AlertFormatting {
    fn alert_banner(&self) -> String;
}

impl<T: Sensor + ?Sized> AlertFormatting for T {
    fn alert_banner(&self) -> String {
        if self.is_alert() {
            format!("[CẢNH BÁO] {} tại {}: {:.2} {}", self.id(), self.location(), self.read_value(), self.unit())
        } else {
            format!("[AN TOÀN] {} tại {}: {:.2} {}", self.id(), self.location(), self.read_value(), self.unit())
        }
    }
}
```

Khối `impl<T: Sensor + ?Sized> AlertFormatting for T` có nghĩa là: *"Mọi kiểu `T` bất kỳ nào — dù ở crate này hay crate người khác viết sau này — miễn là có cài đặt `Sensor`, tự động sở hữu ngay phương thức `.alert_banner()`!"*. Thư viện chuẩn dùng chính mẫu này cho `impl<T: Display> ToString for T`, biến mọi kiểu có `Display` thành kiểu có `.to_string()`. Chi tiết kỹ thuật cực kỳ tinh tế nằm ở **`+ ?Sized`**: mặc định mọi tham số kiểu `<T>` trong Rust đều mang ngầm định ràng buộc **`T: Sized`** (kích thước cố định biết trước lúc biên dịch). Thế nhưng kiểu đối tượng trait **`dyn Sensor` là kiểu không có kích thước cố định lúc biên dịch (`!Sized` / DST)** vì đằng sau con trỏ có thể là `TempSensor` hoặc `SmokeSensor` với kích thước khác nhau. Nhờ nới lỏng bằng `+ ?Sized` ("có thể `Sized` hoặc không"), `AlertFormatting` hoạt động trơn tru trên **cả** biến cụ thể `kitchen_smoke.alert_banner()` **lẫn** tham chiếu động `(&dyn Sensor).alert_banner()`!

---

### 3. Ràng buộc Trait (*Trait Bounds*), `impl Trait`, `where`, `'long: 'short` & Cài đặt Có Điều kiện

Để khai báo rằng một hàm tổng quát đòi hỏi kiểu đầu vào phải thỏa mãn một hoặc nhiều trait, Rust hỗ trợ ba dạng cú pháp tương đương về sức mạnh biên dịch nhưng khác nhau về độ rõ ràng và ngữ nghĩa ghép tham số:

1. **Cú pháp `impl Trait` ở vị trí tham số (*APIT — Argument Position `impl Trait`*)**:
   `fn log_one(sensor: &impl Sensor)` — ngắn gọn, trực quan cho hàm đơn giản có một tham số tổng quát. Tuy nhiên, hãy cẩn trọng khi có **hai tham số cùng viết `impl Sensor`**:
   `fn compare_any(a: &impl Sensor, b: &impl Sensor)` cho phép `a` là `TempSensor` còn `b` là `SmokeSensor` (hai kiểu cụ thể *khác nhau*!). Nếu bạn muốn ép cả hai đầu vào bắt buộc phải là **cùng một kiểu cụ thể `T`**, bạn phải chuyển sang tham số kiểu tường minh `<T: Sensor>(a: &T, b: &T)`! Ngoài ra, người gọi cũng không thể dùng cú pháp *turbofish* `::<>` để chỉ định tường minh kiểu cho tham số `impl Trait`.
2. **Cú pháp Tham số Kiểu Tường minh (`<T: Sensor + Clone>`) và Mệnh đề `where`**:
   Khi một hàm cần nhiều kiểu tổng quát với nhiều ràng buộc lồng nhau, việc nhồi tất cả vào giữa `<...>` làm dòng tên hàm kéo dài khó đọc. Mệnh đề `where` tách phần ràng buộc xuống ngay trước dấu `{`:
   ```rust
   pub fn evaluate_pair<T, U>(first: &T, second: &U) -> (MetricSnapshot, MetricSnapshot)
   where
       T: Sensor,
       U: Sensor,
   {
       (evaluate_static(first), evaluate_static(second))
   }
   ```
   Cú pháp `where` còn mở ra khả năng diễn đạt những ràng buộc phức tạp không thể viết gọn trong `<...>`, ví dụ ràng buộc trên kiểu liên kết (`where D: TelemetryDecoder<Sample = Celsius>`) hoặc ràng buộc trên một kiểu không phải tham số (như `where Vec<T>: Display`).
3. **Cú pháp `-> impl Trait` ở vị trí trả về (*RPIT — Return Position `impl Trait`*)**:
   Khi viết `fn default_room_sensor() -> impl Sensor`, hàm giữ kín kiểu cụ thể thực sự (`TempSensor`) và chỉ cam kết với người gọi rằng giá trị trả về *chắc chắn cài đặt `Sensor`* — một **kiểu tồn tại mờ đục (*opaque existential type*)** không tốn bất kỳ cấp phát Heap hay tra cứu `vtable` nào! Điểm cần nhớ thuộc lòng: vì kiểu trả về vẫn phải đơn nhất lúc biên dịch, **hàm trả về `-> impl Sensor` KHÔNG được phép trả về `TempSensor` ở nhánh `if` và `SmokeSensor` ở nhánh `else`** (trình biên dịch báo ngay `E0308: 'if' and 'else' have incompatible types`). Muốn rẽ nhánh trả về hai kiểu cụ thể khác nhau lúc chạy, bạn phải dùng `Box<dyn Sensor>`.

#### Kết hợp Vòng đời `'a`, Quan hệ `'long: 'short` & Ràng buộc Trait

Trong [Chương 08](./chuong_08.md), bạn đã làm quen với nhãn vùng thực thi `'a` và ràng buộc bao trùm `'long: 'short` (*`'long` sống ít nhất dài bằng `'short`*). Khi bước sang thiết kế hàm và cấu trúc tổng quát ở Chương 12, tham số vòng đời và tham số kiểu thường xuyên đứng chung trong cùng một danh sách `<'a, T>`:

```rust
pub fn highest_utilization_sensor<'a, T>(a: &'a T, b: &'a T) -> &'a T
where
    T: Sensor + 'a,
{
    /* ... so sánh tỷ lệ đọc / ngưỡng và trả về tham chiếu sống tối thiểu `'a` ... */
    let ratio = |s: &T| s.read_value() / s.threshold();
    if ratio(a) >= ratio(b) { a } else { b }
}
```

Ràng buộc `T: Sensor + 'a` truyền đạt một thông điệp rõ ràng tới trình kiểm tra mượn: *"Bất kỳ tham chiếu nào nằm bên trong bản thân cấu trúc `T` (nếu có) đều phải sống ít nhất hết vùng thực thi `'a`"*. Nếu sau này bạn viết một cảm biến dạng *zero-copy* giữ lát cắt địa điểm `struct SliceSensor<'b> { zone: &'b str, ... }`, lời gọi `highest_utilization_sensor` chỉ hợp lệ khi `'b: 'a` (vùng sống của chuỗi `zone` phải bao trùm phạm vi sử dụng tham chiếu trả về). Tương tự, khi xây dựng `struct AuditView<'long, 'short, T>` chứa hai tham chiếu có tuổi thọ lệch nhau, viết ràng buộc `where 'long: 'short, T: Sensor + 'long` giúp trình biên dịch chứng minh phép thu hẹp một tham chiếu từ `'long` xuống `'short` luôn an toàn tuyệt đối mà không đòi hỏi ép kiểu thô.

#### Cài đặt Phương thức và Trait Có Điều kiện (*Conditional Implementations*)

Một sức mạnh tinh tế khác của khối `impl` tổng quát là bạn không cần bắt buộc mọi kiểu `T` đều phải có `Sensor` hay `Display` ngay từ đầu mới dùng được thùng chứa `RingAudit<T>`. Thay vào đó, bạn **chia nhỏ năng lực theo từng khối `impl` riêng biệt**:

- Khối `impl<T> RingAudit<T>`: không có bất kỳ ràng buộc nào -> `new`, `push`, `len`, `items` hoạt động với **mọi kiểu `T`** (từ `i32`, `String` cho tới `TempSensor`).
- Khối `impl<T: Sensor> RingAudit<T>`: phương thức `count_alerts(&self)` **chỉ xuất hiện** trên những `RingAudit` đang chứa kiểu cài `Sensor`! Nếu ai đó tạo `RingAudit<i32>` rồi gọi `.count_alerts()`, trình biên dịch chặn ngay tại chỗ với thông điệp rõ ràng rằng `i32` chưa thỏa mãn `Sensor`.
- Khối `impl<T: Display> Display for RingAudit<T>`: `RingAudit` tự động cài `Display` **khi và chỉ khi** phần tử `T` bên trong nó cũng cài `Display`! Đây chính xác là cách `Vec<T>`, `Option<T>` và `Result<T, E>` trong thư viện chuẩn chỉ hỗ trợ `.clone()`, `Debug`, hay `PartialEq` khi kiểu thành phần bên trong đạt chuẩn tương ứng.

---

### 4. Phân phối Tĩnh vs Phân phối Động (`&dyn Trait` / `Box<dyn Trait>`), *Fat Pointer* & *Dyn-Compatibility*

Cho tới đây, mọi lời gọi hàm tổng quát `<T: Sensor>` đều thuộc về **Phân phối Tĩnh (*Static Dispatch*)**: tại thời điểm biên dịch, trình biên dịch biết đích xác địa chỉ hàm của từng kiểu cụ thể thông qua đơn hình hóa. Nhưng giả sử bạn xây dựng một bảng điều khiển tòa nhà cần gom **hỗn hợp `TempSensor`, `SmokeSensor` và `HumiditySensor` vào chung một danh sách `Vec`** để duyệt tuần tự trong một vòng lặp, hoặc đọc cấu hình JSON lúc chạy để quyết định nạp loại cảm biến nào vào hệ thống. Khi đó `Vec<T>` thất bại vì mọi phần tử trong `Vec` bắt buộc có **cùng một kiểu và cùng một kích thước byte** lúc biên dịch!

Lời giải chính thức của Rust là **Phân phối Động (*Dynamic Dispatch*)** thông qua **Đối tượng Trait (*Trait Object*)**: `&dyn Sensor` (mượn tham chiếu động) hoặc `Box<dyn Sensor>` (sở hữu trên Heap, bạn sẽ xem sâu hơn về `Box` ở [Chương 27](./chuong_27.md)). Hãy soi trực tiếp bố cục từng byte bộ nhớ kiểu **Aquascope / ABI Layout** giữa Con trỏ Mỏng (Phân phối Tĩnh) và Con trỏ Béo (Phân phối Động) trên hệ thống `64-bit`:

```text
ĐỐI CHIẾU BỐ CỤC BỘ NHỚ ABI: CON TRỎ MỎNG (&TempSensor) vs CON TRỎ BÉO (&dyn Sensor)

[A] PHÂN PHỐI TĨNH — `&TempSensor` hoặc `Box<TempSensor>` (Kích thước = 1 word = 8 byte)
    Stack (8 bytes)                        Dữ liệu TempSensor (Stack hoặc Heap)
    ┌──────────────────────┐               ┌────────────────────────────────────┐
    │ data_ptr: 0x7ffe_100 ┼──────────────►│ id | location | celsius | limit    │
    └──────────────────────┘               └────────────────────────────────────┘
    Lệnh máy khi gọi `s.read_value()`:
      -> Biết cứng địa chỉ hàm `TempSensor::read_value` lúc biên dịch (hoặc INLINE thẳng!).
      -> 0 lần tra bảng phụ, 0 lần nhảy gián tiếp.

[B] PHÂN PHỐI ĐỘNG — `&dyn Sensor` hoặc `Box<dyn Sensor>` (Kích thước = 2 words = 16 byte!)
    Stack Fat Pointer (16 bytes)           Dữ liệu thực (chỉ dữ liệu, KHÔNG có vptr bên trong!)
    ┌──────────────────────┐               ┌────────────────────────────────────┐
    │ data_ptr:   0x6000_a ┼──────────────►│ TempSensor { id, location, ... }   │
    ├──────────────────────┤               └────────────────────────────────────┘
    │ vtable_ptr: 0x104f_0 ┼──────┐
    └──────────────────────┘      │        Bảng Vtable cho (TempSensor as Sensor) tại `.rodata`
                                  │        ┌────────────────────────────────────────────────┐
                                  └───────►│ drop_in_place: fn(*mut TempSensor)             │
                                           │ size: 80 bytes | align: 8 bytes                │
                                           │ Display::fmt:  &TempSensor::fmt                │
                                           │ Sensor::id:    &TempSensor::id                 │
                                           │ Sensor::read_value: &TempSensor::read_value    │
                                           │ Sensor::unit:  &TempSensor::unit               │
                                           │ ...                                            │
                                           └────────────────────────────────────────────────┘
    Lệnh máy khi gọi `dyn_sensor.read_value()`:
      -> Đọc `vtable_ptr` + offset của `read_value` -> nhảy gián tiếp `CALL [rax + 32]` với `data_ptr`.
      -> Không thể inline qua ranh giới `dyn`; chịu thêm 1 lần giải tham chiếu bộ nhớ `.rodata`.
```

Sơ đồ trên phơi bày một quyết định thiết kế xuất sắc của Rust so với C++ và Java: **con trỏ bảng hàm ảo (`vtable_ptr`) KHÔNG nằm bên trong `struct TempSensor`!** Trong C++, chỉ cần bạn thêm một hàm `virtual` vào lớp, *mọi* đối tượng của lớp đó — kể cả khi chứa trong một mảng thuần nhất không hề dùng đa hình — đều bị phình thêm `8` byte `vptr` đầu đối tượng. Ngược lại trong Rust, bản thân `TempSensor` sạch sẽ `0` byte `vptr`; chi phí `vtable` chỉ xuất hiện khi và chỉ khi bạn tạo ra một tham chiếu hoặc hộp **`dyn Sensor`** dưới dạng **con trỏ béo (`Fat Pointer`, `2 * size_of::<usize>()`)** gồm `data_ptr` và `vtable_ptr` trỏ tới bảng hằng chỉ đọc trong phân vùng `.rodata` của tệp thực thi.

Nhờ kiến trúc tách biệt này, bạn có thể áp dụng một nguyên tắc định hướng cực kỳ rõ ràng khi lựa chọn giữa Phân phối Tĩnh và Phân phối Động:

| Tiêu chí kỹ thuật | Phân phối Tĩnh (`<T: Sensor>`, `impl Sensor`) | Phân phối Động (`&dyn Sensor`, `Box<dyn Sensor>`) |
|---|---|---|
| **Kích thước tham chiếu (`64-bit`)** | `8` byte (`1 * size_of::<usize>()`) | `16` byte (`2 * size_of::<usize>()`: `data_ptr` + `vtable_ptr`) |
| **Cách gọi phương thức** | Lời gọi trực tiếp (*direct call*) hoặc **nội tuyến hoàn toàn (*inline*)** | Lời gọi gián tiếp (*indirect call*) qua bảng ảo `vtable`, khó nội tuyến |
| **Kích thước tệp nhị phân & Biên dịch** | Sinh 1 bản sao cho mỗi kiểu `T` -> dễ tăng kích thước nếu hàm quá lớn | Chỉ **1 bản sao mã máy duy nhất** -> tệp gọn, biên dịch nhanh |
| **Tập hợp nhiều kiểu khác nhau** | Không thể lưu trực tiếp trong cùng `Vec<T>` | Lưu tự nhiên trong `Vec<Box<dyn Sensor>>` hoặc `&[&dyn Sensor]` |
| **Yêu cầu trên Trait** | Dùng được mọi trait hợp lệ | Bắt buộc trait phải đạt **Dyn-Compatibility** (tương thích `dyn`) |

#### Tính Tương thích `dyn` (*Dyn-Compatibility* — trước đây gọi là *Object Safety*)

Không phải trait nào cũng có thể biến thành `dyn Trait` để nhét vào `vtable`! Trình biên dịch Rust 2024 gọi điều kiện để dựng được bảng `vtable` là **Dyn-Compatibility** (trong các tài liệu cũ hay lỗi cũ có thể thấy tên *object safety*). Một trait **KHÔNG** tương thích `dyn` (`E0038`) nếu vi phạm một trong các quy tắc cốt lõi sau:

1. **Trait yêu cầu `Self: Sized`** (ví dụ `trait Marker: Sized {}`): kiểu `dyn Marker` vốn là `!Sized`, nên mâu thuẫn trực tiếp với yêu cầu `Sized`.
2. **Có phương thức không nhận `self` hoặc nhận `self` theo giá trị mà không giới hạn `where Self: Sized`**: hàm liên kết như `fn new(...) -> Self` không có con trỏ `data_ptr` nào lúc gọi qua `dyn`, nên không thể tra `vtable` từ một đối tượng sẵn có!
3. **Có phương thức trả về hoặc nhận tham số mang kiểu `Self` thuần** (chẳng hạn `trait Clone { fn clone(&self) -> Self; }`): nếu bảng hàm của `dyn Clone` trả về `Self` theo giá trị trên Stack, hàm gọi không biết trước phải dành bao nhiêu byte Stack (`TempSensor` khác kích thước `SmokeSensor`!).
4. **Có phương thức chứa tham số kiểu tổng quát (`fn decode<T>(&self, x: T)`)**: vì bảng `vtable` chỉ là một mảng con trỏ hàm có kích thước hữu hạn cố định lúc biên dịch, không thể chứa vô hạn mục con trỏ cho mọi tổ hợp kiểu `T` có thể được gọi sau này!

Lối thoát chính thức khi một trait vừa muốn dùng cho `dyn Trait`, vừa có vài phương thức phụ trợ chỉ dành cho kiểu cụ thể là gắn ràng buộc **`where Self: Sized`** lên riêng phương thức đó! Trình biên dịch sẽ loại phương thức ấy khỏi bảng `vtable` (bạn không gọi được nó trên `&dyn Trait`), nhưng giữ nguyên toàn bộ các phương thức còn lại tương thích `dyn`.

<details>
<summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Quan sát bốn đoạn mã dưới đây và dự đoán đoạn nào biên dịch thành công, đoạn nào bị `rustc` chặn lại cùng nguyên nhân cốt lõi:

```rust,ignore
use std::fmt::Display;

trait Sensor: Display {
    fn read_value(&self) -> f64;
}

trait SnapshotClone: Display {
    fn duplicate(&self) -> Self;
}

fn pick_sensor_static(flag: bool, a: TempSensor, b: SmokeSensor) -> impl Sensor {
    if flag { a } else { b } // (1)
}

fn pick_sensor_dyn(flag: bool, a: TempSensor, b: SmokeSensor) -> Box<dyn Sensor> {
    if flag { Box::new(a) } else { Box::new(b) } // (2)
}

fn clone_any(x: &dyn SnapshotClone) -> Box<dyn SnapshotClone> { // (3)
    Box::new(x.duplicate())
}
```

- **Phân tích**:
  - **Đoạn `(1)` BỊ CHẶN với lỗi `E0308: 'if' and 'else' have incompatible types`**: Cú pháp `-> impl Sensor` tuy ẩn tên kiểu với bên ngoài, nhưng bên trong nó vẫn đại diện cho **duy nhất một kiểu cụ thể** tại thời điểm biên dịch. Nhánh `if` trả về `TempSensor` còn nhánh `else` trả về `SmokeSensor` là hai kiểu khác nhau, không thể ghép thành một kiểu tĩnh duy nhất.
  - **Đoạn `(2)` BIÊN DỊCH THÀNH CÔNG**: `Box::new(a)` và `Box::new(b)` đều tự động ép kiểu ngầm (*unsized coercion*) thành cùng một kiểu `Box<dyn Sensor>` (một fat pointer `16` byte trên 64-bit trỏ vào vùng Heap và `vtable` tương ứng của mỗi loại cảm biến). Ngoài ra, `Sensor` chỉ nhận `&self` và trả `f64` nên hoàn toàn **dyn-compatible**.
  - **Đoạn `(3)` BỊ CHẶN với lỗi `E0038: the trait 'SnapshotClone' is not dyn compatible`**: Phương thức `duplicate(&self) -> Self` trả về `Self` theo giá trị (không phải `Sized` khi xóa kiểu thành `dyn SnapshotClone`), khiến trình biên dịch không thể biết hàm này sẽ chiếm bao nhiêu byte để sinh `vtable` cho `&dyn SnapshotClone`.
</details>

---

### 5. Kiểu Liên kết (*Associated Types*), Quy tắc Mồ côi (*Orphan Rule*) & Mẫu *Newtype*

Khi thiết kế một trait cần "mang theo" một kiểu phụ thuộc ở đầu ra hoặc đầu vào (ví dụ: mỗi bộ giải mã khung truyền hình thức riêng cho ra một loại mẫu dữ liệu riêng, hoặc mỗi bộ lặp ở [Chương 16](./chuong_16.md) sinh ra một loại phần tử `Item`), bạn đứng trước hai lựa chọn cú pháp: **Tham số Kiểu Tổng quát trên Trait (`trait Decoder<Sample>`)** hay **Kiểu Liên kết (`trait TelemetryDecoder { type Sample; }`)**. Sự khác biệt giữa hai cách nằm ở **bội số quan hệ (*cardinality*)** mà thiết kế muốn cho phép:

```text
SO SÁNH QUAN HỆ ÁNH XẠ CỦA TRAIT TỔNG QUÁT vs KIỂU LIÊN KẾT (ASSOCIATED TYPES)

[A] Trait có Kiểu Tổng quát: `trait UnitScale<Target>` (Quan hệ 1 - N)
    Một kiểu `Celsius` CÓ THỂ cài đặt đồng thời nhiều lần:
      • impl UnitScale<Kelvin> for Celsius     { ... }
      • impl UnitScale<Fahrenheit> for Celsius { ... }
    Hệ quả khi dùng: hàm generic phải chỉ rõ `T: UnitScale<Target>` — dễ dư thừa tham số kiểu!

[B] Trait có Kiểu Liên kết: `trait TelemetryDecoder { type Sample; type Error; }` (Quan hệ 1 - 1)
    Một kiểu `TempFrameDecoder` CHỈ ĐƯỢC PHÉP cài đặt ĐÚNG 1 LẦN duy nhất:
      • impl TelemetryDecoder for TempFrameDecoder {
            type Sample = Celsius;
            type Error  = DeviceError;
            ...
        }
    Hệ quả khi dùng:
      • `fn decode_batch<D: TelemetryDecoder>(decoder: &D, frames: &[&str]) -> Result<Vec<D::Sample>, D::Error>`
      • Người gọi KHÔNG BAO GIỜ phải đoán hay viết thừa `<D, Celsius, DeviceError>`!
```

Quy tắc thiết kế cực kỳ rõ ràng: **nếu về mặt logic nghiệp vụ, một kiểu cụ thể chỉ nên gắn với đúng một kiểu kết quả đầu ra cho trait đó** (như `Iterator::Item`, `TelemetryDecoder::Sample`, `TryFrom::Error`), hãy luôn chọn **Kiểu Liên kết**. Chỉ dùng tham số kiểu trên trait (`trait From<T>`, `trait Add<Rhs>`) khi bạn cố ý muốn một kiểu có thể cộng hoặc chuyển đổi từ nhiều kiểu đầu vào khác nhau cùng lúc. Ngoài ra, Rust cho phép chỉ định **ràng buộc kiểu liên kết** rất thanh lịch tại chỗ gọi, chẳng hạn `fn process<D>(d: &D) where D: TelemetryDecoder<Sample = Celsius>` — đây chính là cách bạn viết hàm nhận mọi bộ lặp `I: Iterator<Item = MetricSnapshot>` ở [Chương 16](./chuong_16.md).

#### Tính Nhất quán (*Coherence*), Quy tắc Mồ côi (*Orphan Rule*) & Mẫu *Newtype*

Giả sử bạn muốn in thẳng một `Vec<String>` bằng `{}` (`Display`), hoặc muốn cộng thêm phương thức biến đổi chuỗi của thư viện ngoài lên kiểu chuẩn `String`. Nếu bạn thử viết `impl std::fmt::Display for Vec<String>`, trình biên dịch lập tức báo lỗi **`E0117`**. Tại sao Rust lại khắt khe đến vậy khi mà Python hay Ruby cho phép sửa tự do (*monkey-patching*)?

Câu trả lời là bảo vệ **Tính Nhất quán Toàn cục (*Global Coherence*)**: tại bất kỳ thời điểm nào, toàn bộ cây phụ thuộc gồm hàng trăm crate trong một chương trình Rust chỉ được phép tồn tại **tối đa một** cài đặt `impl Trait for Type` cho bất kỳ cặp `(Trait, Type)` nào. Nếu crate `A` tự định nghĩa `Display for Vec<String>` in cách phẩy, còn crate `B` định nghĩa `Display for Vec<String>` in định dạng JSON, khi dự án của bạn phụ thuộc cả `A` và `B` cùng lúc thì hệ thống kiểu sẽ sụp đổ vì mơ hồ không biết gọi bản nào!

Để giữ vững tính nhất quán đó mà không cần đọc mã nguồn của toàn bộ các crate chưa từng thấy trên thế giới, Rust áp đặt **Quy tắc Mồ côi (*Orphan Rule*)** đơn giản nhưng thép:

> **Để viết `impl Trait for Type` hợp lệ trong crate hiện tại, bạn bắt buộc phải sở hữu ít nhất một trong hai thực thể: hoặc `Trait` được định nghĩa trong crate hiện tại, hoặc `Type` được định nghĩa trong crate hiện tại.**

| Vị trí định nghĩa `Trait` | Vị trí định nghĩa `Type` | `impl Trait for Type` có hợp lệ? | Ví dụ thực tế |
|---|---|---|---|
| **Crate hiện tại** (Local) | **Crate hiện tại** (Local) | ✅ **Hợp lệ** | `impl Sensor for TempSensor` |
| **Crate ngoài / `std`** (Upstream) | **Crate hiện tại** (Local) | ✅ **Hợp lệ** | `impl Display for TempSensor`, `impl TryFrom<f64> for Celsius` |
| **Crate hiện tại** (Local) | **Crate ngoài / `std`** (Upstream) | ✅ **Hợp lệ** | `impl Sensor for f64` hoặc Blanket `impl<T: Sensor + ?Sized> AlertFormatting for T` |
| **Crate ngoài / `std`** (Upstream) | **Crate ngoài / `std`** (Upstream) | ❌ **Cấm (`E0117`)** | `impl Display for Vec<String>` (cả hai đều thuộc `std`) |

**Lối thoát chính thức — Mẫu Thiết kế *Newtype***: Khi cần triển khai một trait ngoài (`Display`, `Default`, hay một trait đại số ở [Chương 18](./chuong_18.md)) lên một kiểu ngoài (`Vec<String>`, `f64`, `String`), bạn bọc kiểu ngoài đó vào một Tuple Struct cục bộ một trường:

```rust
pub struct SensorSummaryList(pub Vec<String>);

impl std::fmt::Display for SensorSummaryList {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "[{}]", self.0.join(" | "))
    }
}
```

Do `SensorSummaryList` được khai báo ngay trong crate của bạn, bạn trở thành chủ sở hữu hợp pháp của kiểu đó. Lúc biên dịch xong, lớp vỏ `SensorSummaryList` tan biến hoàn toàn: trên Stack nó có **kích thước, căn chỉnh và biểu diễn byte giống hệt `Vec<String>`** (`24` byte trên 64-bit), tức chi phí trừu tượng hóa đúng bằng `0`! Hơn thế nữa, giữ trường bên trong ở chế độ riêng tư như `struct DeviceId(String);` còn biến Newtype thành lá chắn bảo vệ bất biến tuyệt đối tại biên hệ thống: hễ nắm được một giá trị kiểu `DeviceId`, mọi hàm tầng sâu chắc chắn nó đã được cắt khoảng trắng và không bao giờ rỗng — mở đường cho kỹ thuật mô hình hóa nghiệp vụ ở [Chương 20](./chuong_20.md).

<details>
<summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Giả sử crate của bạn khai báo `struct MetricWrap(f64);` và `trait TelemetryTag { fn tag(&self) -> &'static str; }`, đồng thời dùng `std::fmt::Display`, `Vec<T>`, `String` từ thư viện chuẩn. Trong bốn khối `impl` dưới đây, khối nào hợp lệ và khối nào vi phạm Quy tắc Mồ côi (`E0117`)?

```rust,ignore
impl std::fmt::Display for Vec<MetricWrap> { /* A */ }
impl TelemetryTag for Vec<String> { /* B */ }
impl std::fmt::Display for MetricWrap { /* C */ }
impl From<MetricWrap> for f64 { /* D */ }
```

- **Phân tích**:
  - **Khối `(A)` BỊ TỪ CHỐI với `E0117`!** Đây là bẫy rất tinh tế: tuy `MetricWrap` là kiểu cục bộ của bạn, nhưng kiểu gốc bên ngoài đang nhận `impl` là `Vec<...>` thuộc `std` và `Display` cũng thuộc `std`! Theo luật quy tắc mồ côi mở rộng đối với kiểu generic bọc ngoài (`Vec<LocalType>`), `rustc` vẫn cấm `impl UpstreamTrait for Vec<LocalType>` (trừ một số trường hợp rất hẹp của `From` / kiểu cơ bản mà `Display` không nằm trong đó). Muốn cài `Display`, hãy bọc cả `Vec<MetricWrap>` vào một Newtype cục bộ như `struct MetricList(Vec<MetricWrap>);`.
  - **Khối `(B)` HỢP LỆ**: Vì `TelemetryTag` là **Trait cục bộ** do chính crate của bạn định nghĩa, bạn hoàn toàn có quyền triển khai nó lên `Vec<String>` của thư viện chuẩn.
  - **Khối `(C)` HỢP LỆ**: Vì `MetricWrap` là **Type cục bộ** của crate bạn, bạn tự do cài `Display` của `std` cho nó.
  - **Khối `(D)` HỢP LỆ**: Dù `From` và `f64` đều thuộc `std`, `MetricWrap` nằm ở tham số kiểu của `From<LocalType>` và `f64` là kiểu ngoài? Khoan — trong quy tắc phủ mở rộng của Rust cho trait generic `UpstreamTrait<LocalType> for UpstreamType`, tham số kiểu `LocalType` nằm ở vị trí *uncovered* trước kiểu đích nên `impl From<MetricWrap> for f64` **được phép**! (Bạn luôn sở hữu phép chuyển đổi từ Newtype của bạn sang kiểu nguyên thủy `f64` mà không ai khác tranh chấp được vì chẳng crate ngoài nào biết `MetricWrap`).
</details>

---

### 6. Bốn Trait Chuyển đổi (`From`, `Into`, `TryFrom`, `TryInto`) & Giao ước Tài nguyên `Drop`

Trong lập trình hệ thống, chuyển đổi giữa các đại lượng có miền giá trị khác nhau (từ chuỗi thô sang `DeviceId`, từ `f64` sang `Celsius`, từ `Celsius` sang `Kelvin`, hoặc từ lỗi tầng thấp lên kiểu lỗi tầng cao) diễn ra liên tục. Thay vì mỗi thư viện tự đặt tên hàm `to_kelvin()`, `parse_celsius()`, `as_device_id()`, Rust chuẩn hóa toàn bộ giao thức chuyển đổi qua hai cặp trait đối xứng trong prelude:

| Cặp Trait | Ý nghĩa hợp đồng | Chữ ký cốt lõi | Quy tắc dùng & Thưởng miễn phí |
|---|---|---|---|
| **`From<T>`** | Chuyển đổi **luôn thành công**, không mất mát bất biến | `fn from(value: T) -> Self` | Cấm `panic!` bên trong! Tự động cấp miễn phí `Into<Self> for T` và nuôi toán tử `?` |
| **`Into<U>`** | Chuyển đổi đầu ra theo hướng người gọi | `fn into(self) -> U` | **Không nên tự `impl Into` bằng tay** — chỉ cần `impl From`, còn chỗ nhận tham số dùng `impl Into<String>` để chấp nhận cả `&str` lẫn `String` |
| **`TryFrom<T>`** | Chuyển đổi **có thể thất bại** (kiểm chứng biên, tràn số, định dạng) | `fn try_from(value: T) -> Result<Self, Self::Error>` | Luôn chọn cho đầu vào chưa kiểm chứng (`Celsius::try_from`, `DeviceId::try_from`, `Kelvin -> Celsius`). Tự cấp `TryInto` |
| **`TryInto<U>`** | Phiên bản lật ngược của `TryFrom` | `fn try_into(self) -> Result<U, Self::Error>` | Dùng tiện lợi khi ép kiểu inline kèm turbofish hoặc chuỗi biến đổi kết hợp `?` |

Nhìn vào crate `ch12`: phép chuyển `Celsius` sang `Kelvin` (`c + 273.15`) luôn thành công với mọi `Celsius` hợp lệ (vì `Celsius >= -273.15` suy ra `Kelvin >= 0.0`), nên nó được cài qua **`impl From<Celsius> for Kelvin`**. Trái lại, chiều ngược lại từ `Kelvin` về `Celsius` có thể nhận nhầm số âm vật lý vô nghĩa (`Kelvin(-1.0)` hoặc `NaN`), nên bắt buộc phải đi qua **`impl TryFrom<Kelvin> for Celsius`**. Thiết kế này bảo đảm toán tử `?` từ [Chương 11](./chuong_11.md) chuyển đổi lỗi trơn tru và hệ thống không bao giờ `panic!` ngầm trong lúc ép kiểu.

#### Giao ước Dọn dẹp Tài nguyên `Drop` & Bất biến *RAII*

Một trong những trait đặc biệt nhất của ngôn ngữ Rust — mà [Chương 09](./chuong_09.md) đã nhắc trước như ngoại lệ của *Partial Move* — là **`std::ops::Drop`**. Bất kỳ cấu trúc nào cài đặt `Drop` đều sở hữu một hàm hủy duy nhất:

```rust
impl Drop for CalibrationSession<'_> {
    fn drop(&mut self) {
        self.audit_log.push(format!("[END] {}", self.label));
    }
}
```

Khi kết hợp `Drop` với hệ thống sở hữu và vòng đời, `CalibrationSession<'a>` trở thành một **bộ bảo vệ tài nguyên *RAII (Resource Acquisition Is Initialization)*** tuyệt đối đáng tin cậy:

1. **Tự động kích hoạt ở mọi lối thoát**: Dù hàm chứa `CalibrationSession` kết thúc bình thường ở dấu `}`, thoát sớm qua `return`, lan truyền lỗi qua toán tử `?`, hay thậm chí đang **xổ cuộn ngăn xếp do `panic!` (*stack unwinding*)**, trình biên dịch bảo đảm hàm `Drop::drop(&mut self)` luôn chạy đúng thứ tự ngược chiều khai báo (**LIFO**). Bản ghi `[END] CAL-T5` không bao giờ bị bỏ quên ngay cả khi bước hiệu chuẩn ở giữa trả lỗi!
2. **Bốn luật thép của `rustc` bảo vệ `Drop`**:
   - **Cấm gọi trực tiếp `session.drop()` (`E0040`)**: Vì nếu bạn tự tay gọi `drop(&mut self)`, rồi lúc hết khối `{ ... }` trình biên dịch lại gọi thêm lần nữa, bộ nhớ hoặc khóa sẽ bị giải phóng **hai lần (*Double Free*)**! Muốn giải phóng sớm một biến trước khi hết khối, hãy gọi hàm tự do `std::mem::drop(session)` — hàm này thực chất có thân trống rỗng `pub fn drop<T>(_x: T) {}`, chỉ đơn giản **nhận quyền sở hữu `T` rồi kết thúc hàm** để trình biên dịch tự chạy `Drop::drop` đúng một lần duy nhất!
   - **Loại trừ lẫn nhau với `Copy` (`E0184`)**: Một kiểu dữ liệu có `Drop` nghĩa là nó nắm tài nguyên cần giải phóng độc quyền (hoặc hành động đóng phiên). Nếu được sao chép bit tự do thành hai bản, cả hai bản sẽ cùng chạy `Drop` và đụng độ nhau! Do đó Rust cấm gắn `#[derive(Copy)]` lên bất kỳ kiểu nào cài `Drop`.
   - **Cấm *Partial Move* (`E0509`)**: Nếu bạn tự viết `impl Drop for MyGuard`, bạn **không thể** di chuyển riêng lẻ từng trường bên trong `MyGuard` ra ngoài (như lời nhắc ở [Chương 09](./chuong_09.md)), bởi vì khi kết thúc tầm vực, `drop(&mut self)` cần nhìn thấy toàn bộ đối tượng nguyên vẹn để giải phóng tài nguyên đúng đắn.
   - **An toàn kiểu trên tham chiếu `&mut self`**: Để phòng tránh vòng lặp vô tận khi dọn dẹp, `Drop::drop` nhận `&mut self`, và chỉ có chính trường của `self` được phép dùng lúc kết thúc — không thể đánh cắp quyền sở hữu của chính `self` từ bên trong `drop`.

---

### 7. Kiến trúc Crate, Cây Mô-đun (`mod`), Tầm nhìn (`pub`, `pub(crate)`, `pub(super)`) & Đường dẫn `use`

Khi phần mềm vượt qua vài trăm dòng, việc nhồi toàn bộ cấu trúc dữ liệu, bộ giải mã và logic điều khiển vào một không gian tên phẳng sẽ biến dự án thành bãi lầy xung đột tên biến và rò rỉ dữ liệu. Rust quản lý cấu trúc dự án theo một hệ thống phân cấp hai tầng rõ ràng:

- **Tầng vật lý — *Package* và *Crate***:
  - Một **Crate** là đơn vị biên dịch nhỏ nhất của `rustc`, gồm hai dạng: **Binary Crate** (có gốc tại `src/main.rs`, tạo tệp thực thi) và **Library Crate** (có gốc tại `src/lib.rs`, cung cấp API chia sẻ cho binary hoặc các crate khác trong Cargo workspace). Một Package có thể chứa tối đa `1` Library Crate và nhiều Binary Crate (như `src/bin/*.rs`).
- **Tầng logic — *Cây Mô-đun (Module Tree)***:
  - Bên trong mỗi Crate, gốc cây mang tên cố định là **`crate`**. Từ gốc này, bạn chia nhánh bằng từ khóa `mod`: viết trực tiếp `mod smart_devices { ... }` như trong tệp tự chứa `code/ch12/src/main.rs`, hoặc tách ra tệp riêng bên ngoài bằng `mod smart_devices;` (khi đó trình biên dịch tự tìm tệp `src/smart_devices.rs`, hoặc nếu mô-đun có các mô-đun con như `smart_devices::decoders`, nó tìm `src/smart_devices.rs` + thư mục `src/smart_devices/decoders.rs` theo chuẩn Rust 2018/2024 gọn gàng thay vì kiểu `mod.rs` cũ).

Hãy quan sát bản đồ cây mô-đun và **ranh giới quyền truy cập (*Visibility Boundaries*)** trong `code/ch12/src/main.rs`:

```text
CÂY MÔ-ĐUN & MA TRẬN QUYỀN TRUY CẬP TRONG `code/ch12/src/main.rs`

crate (gốc chương trình `main.rs`)
 ├── pub mod smart_devices
 │    ├── pub trait Sensor : Display          (Công khai toàn bộ — ngoài crate cũng dùng được)
 │    ├── pub struct TempSensor
 │    │    ├── id, location, celsius, limit   (PRIVATE: chỉ trong `smart_devices` đọc/ghi trực tiếp!)
 │    │    └── pub(crate) calibration_offset  (NỘI BỘ CRATE: `calibration` ĐỌC/GHI được, ngoài crate BỊ CẤM!)
 │    ├── pub struct SmokeSensor
 │    │    └── pub(crate) sensitivity_gain    (NỘI BỘ CRATE: chỉ anh em trong crate `ch12` sửa được)
 │    └── pub struct SensorSummaryList(pub Vec<String>)  (Trường `.0` công khai -> dựng/lấy trực tiếp)
 │
 ├── pub mod calibration
 │    ├── use super::smart_devices::{...}     (`super::` đi lùi 1 bậc lên `crate` rồi rẽ sang anh em!)
 │    ├── pub fn recalibrate_temp(...)        (Sửa được `sensor.calibration_offset` nhờ `pub(crate)`)
 │    └── pub struct CalibrationSession<'a>   (Trường `label`, `audit_log` PRIVATE -> ép dùng `begin/record`)
 │
 └── pub mod control_center
      ├── fn snapshot_with_threshold(...)     (PRIVATE helper: phục vụ Outlining nội bộ `control_center`)
      ├── pub fn evaluate_static<T: Sensor>   (Công khai toàn bộ)
      └── pub struct BuildingRack             (`zone`, `sensors` PRIVATE -> ép đăng ký qua `register`)
```

Năm quy tắc vàng giúp bạn làm chủ hoàn toàn cây mô-đun mà không vấp lỗi `E0603` hoặc `E0616`:

1. **Riêng tư mặc định (*Private by Default*) và bảo vệ theo từng trường**: Trong Rust, *mọi thứ* — từ `mod`, `struct`, `enum`, `fn`, `const` cho đến **từng trường bên trong `struct`** — mặc định đều ở trạng thái **riêng tư (`private`)**. Viết `pub struct TempSensor` **không hề mở khóa** các trường bên trong nó! Để đọc hay sửa `temp.celsius` từ ngoài `smart_devices`, trường đó bắt buộc phải có `pub` riêng. Chính nhờ mặc định đóng chặt tới từng trường này mà `TempSensor` bảo đảm mọi thực thể khởi tạo từ ngoài mô-đun đều phải đi qua hàm kiểm chứng `TempSensor::new(...)`. (Ngoại lệ duy nhất: nếu bạn gắn `pub enum DeviceError`, **toàn bộ các biến thể `enum` mặc định trở thành `pub`** theo theo chuẩn thiết kế kiểu tổng).
2. **Ranh giới riêng tư là Mô-đun, không phải Thực thể**: Mọi mã nằm *cùng một mô-đun* (hoặc trong các mô-đun con bên dưới nó!) đều có quyền truy cập vào các thành phần riêng tư của nhau. Ngược lại, mô-đun cha **không được tự ý nhìn trộm** vào thành phần riêng tư của mô-đun con trừ khi mô-đun con mở cửa bằng `pub`, `pub(super)` hoặc `pub(crate)`.
3. **Các cấp độ `pub` tinh chỉnh (`pub(crate)`, `pub(super)`, `pub(in path)`)**:
   - `pub`: công khai hoàn toàn ra ngoài cả thư viện cho các crate khác dùng.
   - `pub(crate)`: công khai xuyên suốt mọi mô-đun bên trong **cùng một crate** (rất lý tưởng cho `calibration_offset` và `sensitivity_gain` — để mô-đun anh em `calibration` hiệu chỉnh được, nhưng khóa chặt nếu một crate ứng dụng bên ngoài phụ thuộc vào thư viện này!).
   - `pub(super)`: chỉ mở riêng cho mô-đun cha trực tiếp (`super`), che giấu khỏi phần còn lại của dự án.
4. **Đường dẫn tuyệt đối `crate::` vs tương đối `super::` / `self::`**: `crate::smart_devices::TempSensor` luôn bắt đầu từ gốc cây mô-đun (bền vững nhất khi bạn dời mô-đun đi chỗ khác), còn `super::smart_devices::Sensor` đi lùi đúng một bậc lên mô-đun cha (rất tiện cho các mô-đun thử nghiệm `#[cfg(test)] mod tests { use super::*; }` hoặc các mô-đun anh em cùng cấp).
5. **Từ khóa `use`, đổi tên `as` & Xuất khẩu mặt tiền (`pub use`)**: Câu lệnh `use` chỉ tạo lối tắt tên cục bộ trong tầm vực hiện tại chứ **không thay đổi quyền riêng tư**. Khi cấu trúc nội bộ chia thành nhiều tầng sâu (`smart_devices::TempSensor`, `control_center::BuildingRack`), tác giả thư viện thường viết `pub use smart_devices::{Sensor, TempSensor};` ở gốc `lib.rs` để tạo một **mặt tiền (*Facade*)** gọn nhẹ cho người dùng cuối gọi thẳng `my_crate::TempSensor` mà không phải biết cấu trúc thư mục bên trong. Khi đưa hàm vào phạm vi, chuẩn Rust khuyên bạn nên `use` tới **mô-đun cha** (`use std::io; io::Result`) để nhìn rõ hàm đến từ đâu và tránh đụng tên, còn với `struct`, `enum`, `trait` thì `use` trực tiếp tới tên kiểu (`use smart_devices::TempSensor;`) — trừ khi có hai kiểu trùng tên như `std::fmt::Result` và `std::io::Result`, khi đó hãy dùng `use std::io::Result as IoResult;` hoặc giữ nguyên tiền tố mô-đun.

<details>
<summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Xem cấu trúc mô-đun dưới đây (bỏ qua cảnh báo biến chưa dùng) và xác định dòng nào biên dịch được, dòng nào báo lỗi `E0603` / `E0616` / `E0432`:

```rust,ignore
mod devices {
    pub struct Gauge {
        pub label: String,
        value: f64,
        pub(crate) offset: f64,
    }
    impl Gauge {
        pub fn new(label: &str, value: f64) -> Self {
            Self { label: label.to_string(), value, offset: 0.0 }
        }
        fn raw(&self) -> f64 { self.value }
    }
}

mod service {
    use super::devices::Gauge;

    pub fn inspect() {
        let mut g = Gauge::new("P-01", 12.0);
        println!("{}", g.label);    // (1)
        g.offset = 1.5;             // (2)
        println!("{}", g.value);    // (3)
        println!("{}", g.raw());    // (4)
    }
}
```

- **Phân tích**:
  - **Dòng `(1)` HỢP LỆ**: `Gauge` là `pub struct` và trường `label` được gắn `pub`, nên mô-đun anh em `service` đọc được bình thường.
  - **Dòng `(2)` HỢP LỆ**: Trường `offset` mang tầm nhìn `pub(crate)`, cho phép mọi mô-đun nằm trong cùng `crate` (bao gồm `service`) đọc và gán giá trị mới.
  - **Dòng `(3)` BỊ CHẶN với `E0616: field 'value' of struct 'Gauge' is private`**: Dù `Gauge` công khai, trường `value` không có từ khóa `pub` nên bị khóa kín bên trong mô-đun `devices`.
  - **Dòng `(4)` BỊ CHẶN với `E0603: associated function 'raw' is private`**: Phương thức `raw(&self)` không có `pub`, nên các mô-đun bên ngoài `devices` không thể gọi tới nó.
</details>

---

### 8. Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

Bảng dưới đây đối chiếu triết lý thiết kế hệ thống kiểu tổng quát, đa hình và tổ chức dự án của **Rust 2024** với **C/C++** và nhóm **Python/JavaScript/Go**:

| Khía cạnh thiết kế | `C / C++` | `Python / JavaScript / Go` | `Rust 2024` |
|---|---|---|---|
| **Đa hình tĩnh & Hợp đồng** | C: dùng macro hoặc `void*` mất an toàn kiểu; C++: *Templates* kiểm tra muộn lúc gắn kiểu cụ thể (hoặc `concepts` từ C++20) | Python/JS: *duck typing* không kiểm kiểu tĩnh; Go: khớp `interface` ngầm theo cấu trúc (*structural*) | **`Generics <T>` + `Trait Bounds`**: kiểm tra hợp đồng **1 lần** ngay tại định nghĩa hàm, thông báo lỗi rõ nguồn gốc |
| **Phân phối động & Con trỏ** | C++ nhúng con trỏ `vptr` (`8` byte) thẳng vào **trong** mọi đối tượng có hàm `virtual` | Python/JS: mọi đối tượng đều trên Heap kèm con trỏ kiểu; Go: `iface` 2 từ (`tab`, `data`) tách rời | **`&dyn Trait` / `Box<dyn Trait>`** dùng *Fat Pointer* `2 * usize` tách rời hoàn toàn khỏi `struct` (`0` byte `vptr` khi không dùng `dyn`) |
| **Đơn hình hóa & Kích thước tệp** | C++ sinh mã riêng cho mỗi bộ tham số template -> dễ phình tệp nhị phân & trôi `i-cache` | Python/JS không đơn hình hóa; Go dùng chung GC shape + dictionary hoặc sinh bản từng phần | **Monomorphization mặc định** (tốc độ tối đa) + kỹ thuật **Outlining** và **`dyn Trait`** tùy chọn để nén tệp |
| **Mở rộng kiểu bên ngoài** | C++ dùng nạp chồng hàm tự do / ADL (dễ đụng tên hoặc mơ hồ lúc chọn overload) | Python/JS: *monkey-patching* sửa thẳng lớp của thư viện khác lúc chạy; Go cấm gắn method lên kiểu gói khác | **Orphan Rule (`E0117`) + Newtype**: bảo toàn *Global Coherence* 100%, mở rộng an toàn với `0` byte chi phí |
| **Đóng gói & Hệ thống Mô-đun** | `#include` dán văn bản thô; C++20 Modules vẫn phức tạp trong thực tế; `friend` lộ toàn bộ | Python/JS: 1 tệp = 1 module, quy ước đặt gạch dưới `_var` chứ không khóa cứng; Go: 1 thư mục = 1 package | **Crate + cây `mod` + `pub` / `pub(crate)` / `pub(super)`**: mặc định đóng kín từng trường, không rò rỉ nội bộ |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Lạm dụng `Box<dyn Trait>` ở mọi nơi dù kiểu đầu vào đồng nhất**:
   - ❌ **Đối mẫu**: Viết `fn check(s: &dyn Sensor)` hoặc bọc từng cảm biến đơn lẻ vào `Box<dyn Sensor>` dù toàn bộ hàm chỉ xử lý một loại `TempSensor` cố định — vừa ép cấp phát Heap thừa thãi, vừa chặn đứng khả năng *inline* của LLVM và chịu thêm lượt đọc `vtable`.
   - ✅ **Chuẩn mực**: Mặc định chọn phân phối tĩnh `<T: Sensor>` (hoặc `impl Sensor`) cho các hàm và bộ chứa đồng nhất (`RingAudit<TempSensor>`). Chỉ dùng `&dyn Sensor` hoặc `Box<dyn Sensor>` khi thực sự cần chứa **hỗn hợp nhiều kiểu khác nhau** trong cùng một tập hợp (`BuildingRack`), trả về các kiểu khác nhau theo điều kiện chạy, hoặc chủ động cắt giảm thời gian biên dịch ở biên tầng kiến trúc lớn.
2. **Đơn hình hóa một hàm dài hàng trăm dòng cho hàng chục kiểu `T`**:
   - ❌ **Đối mẫu**: Đặt toàn bộ thuật toán xử lý chuỗi, dựng cấu trúc báo cáo và định dạng văn bản dài ngoằng bên trong một hàm `<T: Sensor>` khiến `rustc` nhân bản toàn bộ thân hàm đó cho mọi kiểu cảm biến trong dự án.
   - ✅ **Chuẩn mực**: Áp dụng kỹ thuật **Outlining**: viết phần vỏ generic `<T: Sensor>` thật mỏng (hoặc ép sang `&dyn Sensor` bên trong hàm bao ngoài) rồi gọi vào một hàm trợ giúp **không generic** duy nhất như `snapshot_with_threshold` trong `control_center`, giữ gọn tệp nhị phân và thân thiện với `L1 i-cache`.
3. **Đặt `panic!` / `.unwrap()` bên trong `impl From` hoặc mở `pub` bừa bãi cho trường mang bất biến**:
   - ❌ **Đối mẫu**: Viết `impl From<f64> for Celsius` rồi `.unwrap()` / `panic!` khi gặp `NaN` hoặc nhiệt độ `-300°C`, và mở `pub celsius: Celsius` trực tiếp trên `TempSensor` cho bên ngoài gán tự do bỏ qua bộ kiểm tra.
   - ✅ **Chuẩn mực**: Dùng **`TryFrom`** cho mọi phép chuyển đổi có thể hỏng (`Celsius::try_from`, `DeviceId::try_from`, `Kelvin -> Celsius`) và giữ **`From`** thuần túy cho các phép biến đổi bất khả thất bại (`Celsius -> Kelvin`). Đóng kín trường cấu trúc bằng mặc định `private`, cấp quyền chỉnh sửa nội bộ có kiểm soát bằng `pub(crate)` như `calibration_offset` và `sensitivity_gain`, buộc mọi khởi tạo đi qua Smart Constructor.
4. **Trộn lẫn `trait` có tham số kiểu tổng quát với `trait` có Kiểu Liên kết, hoặc lộ cả cây nội bộ ra ngoài crate**:
   - ❌ **Đối mẫu**: Viết `trait TelemetryDecoder<Sample, Error>` làm cho hàm `decode_batch<D, S, E>` phải gánh hàng loạt tham số kiểu dư thừa dù mỗi bộ giải mã chỉ ra một kiểu mẫu cố định; đồng thời dùng `use super::*;` bừa bãi trong mã nguồn sản xuất làm nhiễu không gian tên.
   - ✅ **Chuẩn mực**: Dùng **Kiểu Liên kết (`type Sample; type Error;`)** cho quan hệ 1–1 để chữ ký hàm gọi rút gọn thành `decode_batch<D: TelemetryDecoder>`. Tổ chức `use` tường minh theo nhóm (`std` -> crate ngoài -> `super::`/`crate::`), tận dụng `pub use` làm mặt tiền sạch cho API công khai (chỉ giữ `use super::*;` cho khối `#[cfg(test)] mod tests`).

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Hãy tự chạy tuần tự 5 thí nghiệm độc lập dưới đây để kiểm chứng từng cơ chế từ hợp đồng hành vi căn bản tới phân phối động `vtable`, kiểu liên kết, quy tắc mồ côi và đóng gói mô-đun trước khi khám phá toàn bộ crate `ch12`:

### Thí nghiệm 1: Trait, Supertrait `Display`, Phương thức Mặc định & Đơn hình hóa `<T: Sensor>`

```rust
use std::fmt::{self, Display};

trait Sensor: Display {
    fn read_value(&self) -> f64;
    fn unit(&self) -> &str;
    fn threshold(&self) -> f64;

    // Phương thức mặc định dùng cả `read_value()` lẫn `Display` từ supertrait!
    fn status_line(&self) -> String {
        let state = if self.read_value() >= self.threshold() { "CẢNH BÁO" } else { "AN TOÀN" };
        format!("[{state}] {self}: {:.2} {}", self.read_value(), self.unit())
    }
}

struct TempSensor { zone: &'static str, celsius: f64 }
struct SmokeSensor { zone: &'static str, ppm: f64 }

impl Display for TempSensor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Nhiệt độ({})", self.zone)
    }
}
impl Sensor for TempSensor {
    fn read_value(&self) -> f64 { self.celsius }
    fn unit(&self) -> &str { "°C" }
    fn threshold(&self) -> f64 { 35.0 }
}

impl Display for SmokeSensor {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Khói({})", self.zone)
    }
}
impl Sensor for SmokeSensor {
    fn read_value(&self) -> f64 { self.ppm }
    fn unit(&self) -> &str { "PPM" }
    fn threshold(&self) -> f64 { 50.0 }
}

// Đơn hình hóa sinh 2 bản mã máy riêng biệt cho TempSensor và SmokeSensor
fn inspect_static<T>(sensor: &T) -> String
where
    T: Sensor,
{
    sensor.status_line()
}

fn main() {
    let t = TempSensor { zone: "Máy chủ", celsius: 28.5 };
    let s = SmokeSensor { zone: "Bếp T1", ppm: 62.0 };
    assert!(inspect_static(&t).starts_with("[AN TOÀN]"));
    assert!(inspect_static(&s).starts_with("[CẢNH BÁO]"));
    println!("{}\n{}", inspect_static(&t), inspect_static(&s));
}
```

### Thí nghiệm 2: Phân phối Tĩnh vs Động (`Box<dyn Sensor>`) & Đo Fat Pointer (`2 * size_of::<usize>()`)

```rust
use std::mem::size_of;

trait Sensor {
    fn name(&self) -> &str;
    fn read_value(&self) -> f64;
}

struct Temp(f64);
struct Smoke(f64);

impl Sensor for Temp {
    fn name(&self) -> &str { "Nhiệt" }
    fn read_value(&self) -> f64 { self.0 }
}
impl Sensor for Smoke {
    fn name(&self) -> &str { "Khói" }
    fn read_value(&self) -> f64 { self.0 }
}

fn eval_dyn(s: &dyn Sensor) -> (String, f64) {
    (s.name().to_string(), s.read_value())
}

fn main() {
    // Tập hợp dị chủng bắt buộc phải dùng `Box<dyn Sensor>` (vì Temp và Smoke là 2 kiểu khác nhau)
    let rack: Vec<Box<dyn Sensor>> = vec![Box::new(Temp(29.5)), Box::new(Smoke(70.0))];
    let readings: Vec<(String, f64)> = rack.iter().map(|b| eval_dyn(b.as_ref())).collect();
    assert_eq!(readings[0].1, 29.5);
    assert_eq!(readings[1].1, 70.0);

    // Chứng minh Fat Pointer: &dyn Sensor và Box<dyn Sensor> gấp đôi kích thước 1 word máy!
    let w = size_of::<usize>();
    assert_eq!(size_of::<&Temp>(), w);
    assert_eq!(size_of::<&dyn Sensor>(), 2 * w);
    assert_eq!(size_of::<Box<Temp>>(), w);
    assert_eq!(size_of::<Box<dyn Sensor>>(), 2 * w);
    println!("Word={w}B | &Temp={}B vs &dyn Sensor={}B", size_of::<&Temp>(), size_of::<&dyn Sensor>());
}
```

### Thí nghiệm 3: Kiểu Liên kết (`Decoder`), `From`/`TryFrom` & Cài đặt Có Điều kiện `impl<T: Bound>`

```rust
#[derive(Debug, Clone, Copy, PartialEq)]
struct Celsius(f64);

#[derive(Debug, Clone, Copy, PartialEq)]
struct Kelvin(f64);

impl From<Celsius> for Kelvin {
    fn from(c: Celsius) -> Self { Self(c.0 + 273.15) }
}

impl TryFrom<f64> for Celsius {
    type Error = &'static str;
    fn try_from(v: f64) -> Result<Self, Self::Error> {
        if v.is_finite() && v >= -273.15 { Ok(Self(v)) } else { Err("dưới không tuyệt đối") }
    }
}

trait FrameDecoder {
    type Output; // Kiểu liên kết: mỗi decoder chỉ giải mã đúng 1 kiểu Output!
    fn decode(&self, raw: &str) -> Result<Self::Output, &'static str>;
}

struct TempDecoder;
impl FrameDecoder for TempDecoder {
    type Output = Celsius;
    fn decode(&self, raw: &str) -> Result<Self::Output, &'static str> {
        let num: f64 = raw.strip_prefix("T:").ok_or("sai tiền tố")?.parse().map_err(|_| "sai số")?;
        Celsius::try_from(num)
    }
}

struct BoxLog<T>(Vec<T>);
impl<T> BoxLog<T> {
    fn push(&mut self, item: T) { self.0.push(item); }
}
impl<T: PartialEq> BoxLog<T> {
    fn contains_item(&self, target: &T) -> bool { self.0.contains(target) }
}

fn decode_all<D: FrameDecoder>(dec: &D, frames: &[&str]) -> Result<Vec<D::Output>, &'static str> {
    frames.iter().map(|f| dec.decode(f)).collect()
}

fn main() {
    let vals = decode_all(&TempDecoder, &["T:25.0", "T:30.5"]).unwrap();
    let k: Kelvin = vals[0].into();
    assert!((k.0 - 298.15).abs() < 1e-9);

    let mut log = BoxLog(vals);
    log.push(Celsius(22.0));
    assert!(log.contains_item(&Celsius(30.5))); // Khả dụng nhờ `Celsius: PartialEq`!
    assert!(TempDecoder.decode("T:-300.0").is_err());
    println!("Giải mã & chuyển đổi thành công: 25°C = {:.2}K", k.0);
}
```

### Thí nghiệm 4: Quy tắc Mồ côi, Mẫu *Newtype*, Blanket Trait & RAII `Drop` Guard

```rust
use std::fmt;

// Newtype bọc Vec<String> -> hợp lệ cài `Display` mà không vi phạm Orphan Rule E0117!
struct SummaryList(Vec<String>);

impl fmt::Display for SummaryList {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}]", self.0.join(" | "))
    }
}

trait TagLine {
    fn tag(&self) -> &str;
}
trait BannerExt {
    fn banner(&self) -> String;
}
// Blanket Implementation hỗ trợ cả `?Sized` (dùng được cho cả `&dyn TagLine`!)
impl<T: TagLine + ?Sized> BannerExt for T {
    fn banner(&self) -> String { format!(">> {}", self.tag()) }
}

struct PlainAlert(&'static str);
impl TagLine for PlainAlert {
    fn tag(&self) -> &str { self.0 }
}

// RAII Guard cài đặt `Drop` tự động đóng dấu kết thúc khi ra khỏi phạm vi
struct AuditScope<'a>(&'a mut Vec<String>, &'static str);
impl AuditScope<'_> {
    fn push(&mut self, msg: String) {
        self.0.push(msg);
    }
}
impl Drop for AuditScope<'_> {
    fn drop(&mut self) {
        self.0.push(format!("END:{}", self.1));
    }
}

fn main() {
    let mut trail = Vec::new();
    {
        let mut guard = AuditScope(&mut trail, "OP-1");
        let alert = PlainAlert("Nhiệt độ phòng máy 38°C");
        let dyn_ref: &dyn TagLine = &alert;
        guard.push(dyn_ref.banner());
    } // `guard` bị Drop tại đây, tự động đẩy `"END:OP-1"` và trả lại quyền `&mut trail`!

    let summary = SummaryList(trail);
    assert_eq!(summary.to_string(), "[>> Nhiệt độ phòng máy 38°C | END:OP-1]");
    println!("{summary}");
}
```

### Thí nghiệm 5: Cây Mô-đun `mod`, `pub(crate)`, `super::`, `pub use` & Đóng gói Bất biến

```rust
mod core_devices {
    pub struct Meter {
        id: String,               // Private: không cho sửa đổi từ ngoài
        reading: f64,             // Private: giữ nguyên giá trị gốc
        pub(crate) offset: f64,   // Chỉ mở cho các anh em cùng crate hiệu chỉnh!
    }

    impl Meter {
        pub fn new(id: &str, reading: f64) -> Result<Self, &'static str> {
            if id.trim().is_empty() { return Err("id rỗng"); }
            Ok(Self { id: id.trim().to_string(), reading, offset: 0.0 })
        }
        pub fn id(&self) -> &str { &self.id }
        pub fn calibrated_value(&self) -> f64 { self.reading + self.offset }
    }
}

mod calibration {
    use super::core_devices::Meter;

    pub fn apply_offset(m: &mut Meter, delta: f64) {
        m.offset = delta; // Hợp lệ vì `offset` là `pub(crate)`!
    }
}

// Facade re-export: đưa `Meter` ra tầng gốc cho người dùng gọi ngắn gọn
pub use core_devices::Meter;

fn main() {
    let mut m = Meter::new("M-09", 24.0).unwrap();
    calibration::apply_offset(&mut m, 1.5);
    assert_eq!(m.id(), "M-09");
    assert_eq!(m.calibrated_value(), 25.5);
    println!("Thiết bị {}: {:.1}°C", m.id(), m.calibrated_value());
}
```

> **Mã nguồn chuẩn thực hành đầy đủ (`code/ch12/src/main.rs`)**: Cài đặt hoàn chỉnh hệ thống Giám sát & Hiệu chuẩn Tòa nhà Thông minh không `unsafe` (`#![forbid(unsafe_code)]`), `0` `#[allow(dead_code)]`, chia tách sạch thành ba mô-đun `smart_devices`, `calibration` và `control_center` với **24 unit tests** tất định ngoại tuyến. Chạy `cd code && cargo run -p ch12` và `cd code && cargo test -p ch12` để kiểm chứng toàn bộ.

### Giải phẫu Kiến trúc Crate `ch12` & Bất biến Cần Kiểm chứng

Crate `code/ch12/src/main.rs` hợp nhất toàn bộ nguyên lý Chương 12 thành một kiến trúc ba mô-đun liên kết chặt chẽ, mọi ranh giới truy cập và hợp đồng hành vi đều được khóa cứng tại tầng biên dịch:

1. **Mô-đun `smart_devices` (Giao ước Hành vi, Newtype & Đóng gói Trường)**:
   - Ba Newtype `DeviceId(String)`, `Celsius(f64)`, `Ppm(f64)` và `Humidity(f64)` tách biệt danh tính và đơn vị vật lý qua `TryFrom`, từ chối triệt để chuỗi trắng, `NaN`, `Infinity`, nhiệt độ dưới `-273.15°C`, nồng độ âm hoặc độ ẩm ngoài `[0.0, 100.0]` (`test_01`..`test_04`).
   - Giao ước `pub trait Sensor: Display` kết hợp supertrait `Display`, năm phương thức bắt buộc và ba phương thức mặc định (`is_alert`, `status_badge`, `report_line`) mà vẫn giữ nguyên tính tương thích `dyn Sensor`. Đồng thời, Extension Trait `AlertFormatting` cùng Blanket Implementation `impl<T: Sensor + ?Sized> AlertFormatting for T` cấp miễn phí `.alert_banner()` cho cả kiểu cụ thể lẫn `&dyn Sensor` (`test_06`, `test_07`).
   - Ba cấu trúc thiết bị `TempSensor`, `SmokeSensor`, `HumiditySensor` đều giấu trường ở chế độ riêng tư buộc qua Smart Constructor `new`, đồng thời chỉ mở `pub(crate) calibration_offset` và `pub(crate) sensitivity_gain` cho tầng hiệu chuẩn nội bộ (`test_05`, `test_11`, `test_12`). `SensorSummaryList(pub Vec<String>)` áp dụng mẫu Newtype vượt qua Quy tắc mồ côi `E0117` để cài `Display` (`test_20`).
2. **Mô-đun `calibration` (Chuyển đổi Kiểu, Kiểu Liên kết & RAII `Drop`)**:
   - Cặp `From<Celsius> for Kelvin` / `Fahrenheit` bảo đảm chuyển đổi không mất mát, trong khi `TryFrom<Kelvin> for Celsius` chặn vật lý không âm ở biên `0 K` (`test_08`, `test_09`).
   - Trait `TelemetryDecoder` sử dụng Kiểu Liên kết `type Sample; type Error;` để hai bộ giải mã `TempFrameDecoder` và `SmokeFrameDecoder` vận hành mượt mà qua một hàm generic chung `decode_batch<D: TelemetryDecoder>` (`test_10`).
   - `CalibrationSession<'a>` cài đặt `Drop` bảo chứng nhật ký `[BEGIN] -> [STEP] -> [END]` luôn đóng gói trọn vẹn kể cả khi hàm phát sinh lỗi trả về sớm qua `?` (`test_13`).
3. **Mô-đun `control_center` (Phân phối Tĩnh vs Động, *Outlining*, Cài đặt Có Điều kiện & Bố cục ABI)**:
   - Các hàm phân phối tĩnh `evaluate_static<T>`, `monitor_metrics<T>` (mệnh đề `where`), `evaluate_pair<T, U>` và `highest_utilization_sensor<'a, T>` (`T: Sensor + 'a`) hội tụ về lõi không generic `snapshot_with_threshold` để tránh phình mã (`test_14`..`test_16`).
   - `BuildingRack` quản lý tập hợp dị chủng `Vec<Box<dyn Sensor>>` qua `evaluate_dynamic(&dyn Sensor)`, chứng minh kết quả đo đạc đồng nhất giữa tĩnh và động (`test_17`..`test_19`, `test_24`).
   - `RingAudit<T>` phô diễn cài đặt vô điều kiện (`new`, `push`, `items`) tách biệt với `impl<T: Sensor>` (`count_alerts`) và `impl<T: Display> Display` (`test_21`, `test_22`). Cuối cùng, `inspect_dispatch_layout` đo trực tiếp độ rộng word máy để xác nhận `&dyn Sensor` và `Box<dyn Sensor>` mang kích thước gấp đôi `&TempSensor` và `Box<TempSensor>` (`test_23`).

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục nhanh |
|---|---|---|---|
| **E0277** | `the trait bound 'T: Sensor' is not satisfied` (hoặc `'MyType' doesn't implement 'std::fmt::Display'`) | Truyền kiểu chưa cài đặt trait yêu cầu hoặc thiếu supertrait (`Display`) vào hàm generic. | Thêm `impl Display for MyType` / `impl Sensor for MyType` hoặc bổ sung ràng buộc trong `where`. |
| **E0038** | `the trait 'Codec' is not dyn compatible` | Cố tạo `&dyn Codec` hoặc `Box<dyn Codec>` trên trait có hàm trả về `Self`, đòi `Self: Sized` hoặc có phương thức generic `<U>`. | Loại bỏ `Self` trả về theo giá trị (dùng `Box<dyn ...>`), tách phương thức generic, hoặc gắn `where Self: Sized` lên riêng phương thức đó. |
| **E0117** | `only traits defined in the current crate can be implemented for types defined outside of the crate` | Vi phạm **Quy tắc mồ côi**: cài trait ngoài (`Display`) cho kiểu ngoài (`Vec<String>`). | Bọc kiểu ngoài vào một struct **Newtype** cục bộ (`struct SensorSummaryList(pub Vec<String>);`) rồi cài trait lên Newtype đó. |
| **E0046** | `not all trait items implemented, missing: 'unit', 'threshold'` | Viết khối `impl Sensor for CustomSensor` nhưng thiếu phương thức bắt buộc hoặc kiểu liên kết `type Sample`. | Bổ sung đầy đủ mọi mục chưa có thân mặc định trong định nghĩa trait. |
| **E0603 / E0616** | `module/function '...' is private` hoặc `field 'celsius' of struct 'TempSensor' is private` | Truy cập mục hoặc trường riêng tư từ mô-đun bên ngoài phạm vi cho phép. | Dùng phương thức công khai/Smart Constructor (`TempSensor::new`), hoặc cấp `pub` / `pub(crate)` có chủ đích. |
| **E0432 / E0433** | `unresolved import 'super::...'` hoặc `failed to resolve: use of undeclared crate or module` | Sai đường dẫn tương đối (`super::`) hoặc chưa khai báo `mod tên_mô_đun;` ở tệp gốc crate. | Kiểm tra lại cây mô-đun từ gốc `crate::` hoặc đếm lại số bậc `super::`, bảo đảm đã khai báo `mod`. |

### Chẩn đoán Thực tế: Vi phạm *Dyn-Compatibility* (`E0038`) & Quy tắc Mồ côi (`E0117`)

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (minh họa trực tiếp `E0038` và `E0117`):
use std::fmt;

trait BadSensor {
    fn clone_box(&self) -> Self; // Trả về `Self` theo giá trị -> KHÔNG dyn-compatible!
}

impl fmt::Display for Vec<String> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.join(", "))
    }
}

fn render_any(s: &dyn BadSensor) {
    let _ = s;
}
```

Đầu ra chẩn đoán từ `rustc`:

```text
error[E0117]: only traits defined in the current crate can be implemented for types defined outside of the crate
 --> src/main.rs:8:1
  |
8 | impl fmt::Display for Vec<String> {
  | ^^^^^^^^^^^^^^^^^^^^^^-----------
  |                       |
  |                       `Vec` is not defined in the current crate
  |
  = note: define and implement a trait or new type instead

error[E0038]: the trait `BadSensor` is not dyn compatible
  --> src/main.rs:14:19
   |
14 | fn render_any(s: &dyn BadSensor) {
   |                   ^^^^^^^^^^^^^ `BadSensor` is not dyn compatible
   |
note: for a trait to be dyn compatible it needs to allow building a vtable
      for more information, visit <https://doc.rust-lang.org/reference/items/traits.html#dyn-compatibility>
  --> src/main.rs:5:28
   |
 4 | trait BadSensor {
   |       --------- this trait is not dyn compatible...
 5 |     fn clone_box(&self) -> Self;
   |                            ^^^^ ...because method `clone_box` references the `Self` type in its return type
   = help: consider moving `clone_box` to another trait
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ
1. **Generics `<T>` & Đánh đổi Đơn hình hóa**: `rustc` kiểm tra hợp đồng trait một lần rồi sinh mã máy chuyên biệt cho từng kiểu cụ thể; khi hàm quá lớn được gọi qua nhiều kiểu, hãy áp dụng **Outlining** để tránh phình tệp nhị phân và trôi `L1 i-cache`.
2. **Traits, Supertraits & Cài đặt Có Điều kiện**: Định nghĩa hành vi chung qua phương thức bắt buộc, phương thức mặc định, Blanket Implementation (`impl<T: Sensor + ?Sized>`) và mở rộng dần năng lực bằng các khối `impl<T: Bound>` tách biệt.
3. **Phân phối Tĩnh vs Động (`&dyn Trait` / `Box<dyn Trait>`)**: Tĩnh (`&T`) dùng con trỏ mỏng `1 * usize` và hỗ trợ *inline*; động (`&dyn Trait`) dùng con trỏ béo `2 * usize` (`data_ptr`, `vtable_ptr`) cho phép chứa tập hợp dị chủng nhưng đòi hỏi trait phải đạt **Dyn-Compatibility**.
4. **Kiểu Liên kết, Orphan Rule, Newtype & Bộ tứ Chuyển đổi**: Dùng Kiểu Liên kết cho quan hệ 1–1; dùng mẫu **Newtype** để vừa bảo vệ bất biến vừa vượt qua `E0117` với chi phí `0` byte; dùng `From` cho phép đổi bất khả thất bại, `TryFrom` cho phép đổi có thể lỗi và `Drop` cho bảo vệ tài nguyên RAII.
5. **Cây Mô-đun `mod`, `pub`, `pub(crate)` & `use`**: Mọi thành phần từ mô-đun tới từng trường dữ liệu mặc định đều riêng tư; kết hợp `pub(crate)` và `pub use` để chia sẻ hợp tác giữa các mô-đun anh em mà vẫn khóa chặt bất biến với bên ngoài.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Trait `HasArea`, Smart Constructor & Tổng quát `total_area`)**:
   Định nghĩa trait `HasArea` có phương thức bắt buộc `fn area(&self) -> f64;` và phương thức mặc định `fn describe(&self) -> String`. Triển khai `HasArea` cho `Circle { radius: f64 }` và `Square { side: f64 }` với trường riêng tư và hàm khởi tạo kiểm chứng `new(...) -> Result<Self, &'static str>` từ chối giá trị `<= 0.0` hoặc không hữu hạn (`NaN`, `Infinity`). Viết hàm generic `print_area<T: HasArea>(shape: &T)` và `total_area<T: HasArea>(shapes: &[T]) -> f64` tính tổng diện tích cả mảng đồng nhất.
2. **Bài tập 2 (Trung bình — Phân phối Động `ShapeCanvas` & Kiểu Liên kết `ShapeParser`)**:
   Mở rộng Bài tập 1 bằng cách tạo cấu trúc `ShapeCanvas` quản lý hỗn hợp nhiều hình khác nhau qua `Vec<Box<dyn HasArea>>` với các phương thức `add(&mut self, shape: Box<dyn HasArea>)` và `canvas_area(&self) -> f64`. Tiếp theo, định nghĩa trait `ShapeParser` có **Kiểu Liên kết** `type Shape;` và `type Error;` rồi cài đặt hai parser cho chuỗi `"C:<bán_kính>"` và `"S:<cạnh>"`, kèm một hàm tổng quát `parse_batch<P: ShapeParser>(parser: &P, lines: &[&str]) -> Result<Vec<P::Shape>, P::Error>`.
3. **Bài tập 3 (Nâng cao — Hợp nhất API `ch12`: Mô-đun Cảm biến Mới, `BuildingRack` & RAII `CalibrationSession`)**:
   Tạo một mô-đun mới `mod custom_zone` tích hợp trực tiếp với `smart_devices`, `calibration` và `control_center` trong `code/ch12/src/main.rs`:
   - Khai báo `pub struct Co2Sensor` có trường riêng tư và Smart Constructor kiểm chứng nồng độ CO2 (`400.0..=50_000.0`, hữu hạn), cài đặt `std::fmt::Display` và `smart_devices::Sensor` (đơn vị `"ppm-CO2"`).
   - Mở một phiên `CalibrationSession::begin` để ghi nhận hiệu chuẩn `TempSensor` bằng `calibration::recalibrate_temp`, đăng ký cả `TempSensor`, `SmokeSensor` lẫn `Co2Sensor` vào cùng `BuildingRack`, kiểm chứng `active_alerts()` và đếm cảnh báo riêng cho `RingAudit<Co2Sensor>::count_alerts()`.

---

### Gợi ý & Lời giải

<details>
<summary><b>Bài tập 1 — Gợi ý</b></summary>

Khai báo `radius` và `side` không gắn `pub` để buộc người gọi tạo qua `Circle::new` / `Square::new` (kiểm tra `v.is_finite() && v > 0.0`). Với `total_area<T: HasArea>(shapes: &[T]) -> f64`, dùng `shapes.iter().map(HasArea::area).sum()`.
</details>

<details>
<summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
trait HasArea {
    fn area(&self) -> f64;
    fn describe(&self) -> String {
        format!("Diện tích = {:.2}", self.area())
    }
}

struct Circle {
    radius: f64,
}

struct Square {
    side: f64,
}

impl Circle {
    fn new(radius: f64) -> Result<Self, &'static str> {
        if !radius.is_finite() || radius <= 0.0 {
            return Err("bán kính phải dương và hữu hạn");
        }
        Ok(Self { radius })
    }
}

impl Square {
    fn new(side: f64) -> Result<Self, &'static str> {
        if !side.is_finite() || side <= 0.0 {
            return Err("cạnh hình vuông phải dương và hữu hạn");
        }
        Ok(Self { side })
    }
}

impl HasArea for Circle {
    fn area(&self) -> f64 {
        std::f64::consts::PI * self.radius * self.radius
    }
}

impl HasArea for Square {
    fn area(&self) -> f64 {
        self.side * self.side
    }
}

fn print_area<T: HasArea>(shape: &T) {
    println!("{}", shape.describe());
}

fn total_area<T: HasArea>(shapes: &[T]) -> f64 {
    shapes.iter().map(HasArea::area).sum()
}

fn main() {
    let c = Circle::new(2.0).unwrap();
    let s = Square::new(3.0).unwrap();
    print_area(&c);
    print_area(&s);
    assert!(Circle::new(-1.0).is_err());
    assert!(Square::new(f64::NAN).is_err());

    let squares = [Square::new(2.0).unwrap(), Square::new(4.0).unwrap()];
    assert!((total_area(&squares) - 20.0).abs() < 1e-9);
}

#[test]
fn test_has_area_and_total() {
    let c = Circle::new(2.0).unwrap();
    assert!((c.area() - 4.0 * std::f64::consts::PI).abs() < 1e-9);
    let squares = [Square::new(3.0).unwrap(), Square::new(5.0).unwrap()];
    assert_eq!(total_area(&squares), 34.0);
}
```
</details>

<details>
<summary><b>Bài tập 2 — Gợi ý</b></summary>

Để chứa cả hình tròn lẫn hình vuông trong `ShapeCanvas`, lưu `shapes: Vec<Box<dyn HasArea>>` (`HasArea` không trả về `Self` nên hoàn toàn dyn-compatible). Với `ShapeParser`, định nghĩa `type Shape; type Error;` rồi dùng `strip_prefix("C:")` và `.parse::<f64>()` trong hai struct `CircleParser` và `SquareParser`.
</details>

<details>
<summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
trait HasArea {
    fn area(&self) -> f64;
}

struct Panel {
    radius: f64,
}
struct Tile {
    side: f64,
}

impl Panel {
    fn new(radius: f64) -> Result<Self, String> {
        if !radius.is_finite() || radius <= 0.0 {
            return Err(format!("bán kính không hợp lệ: {radius}"));
        }
        Ok(Self { radius })
    }
}

impl Tile {
    fn new(side: f64) -> Result<Self, String> {
        if !side.is_finite() || side <= 0.0 {
            return Err(format!("cạnh không hợp lệ: {side}"));
        }
        Ok(Self { side })
    }
}

impl HasArea for Panel {
    fn area(&self) -> f64 {
        std::f64::consts::PI * self.radius * self.radius
    }
}

impl HasArea for Tile {
    fn area(&self) -> f64 {
        self.side * self.side
    }
}

struct ShapeCanvas {
    shapes: Vec<Box<dyn HasArea>>,
}

impl ShapeCanvas {
    fn new() -> Self {
        Self { shapes: Vec::new() }
    }

    fn add(&mut self, shape: Box<dyn HasArea>) {
        self.shapes.push(shape);
    }

    fn canvas_area(&self) -> f64 {
        self.shapes.iter().map(|s| s.area()).sum()
    }
}

trait ShapeParser {
    type Shape;
    type Error;
    fn parse(&self, line: &str) -> Result<Self::Shape, Self::Error>;
}

struct PanelParser;
impl ShapeParser for PanelParser {
    type Shape = Panel;
    type Error = String;

    fn parse(&self, line: &str) -> Result<Self::Shape, Self::Error> {
        let raw = line.trim().strip_prefix("C:").ok_or_else(|| "thiếu tiền tố C:".to_string())?;
        let r: f64 = raw.trim().parse().map_err(|_| format!("số không hợp lệ: {raw}"))?;
        Panel::new(r)
    }
}

struct TileParser;
impl ShapeParser for TileParser {
    type Shape = Tile;
    type Error = String;

    fn parse(&self, line: &str) -> Result<Self::Shape, Self::Error> {
        let raw = line.trim().strip_prefix("S:").ok_or_else(|| "thiếu tiền tố S:".to_string())?;
        let s: f64 = raw.trim().parse().map_err(|_| format!("số không hợp lệ: {raw}"))?;
        Tile::new(s)
    }
}

fn parse_batch<P: ShapeParser>(parser: &P, lines: &[&str]) -> Result<Vec<P::Shape>, P::Error> {
    lines.iter().map(|line| parser.parse(line)).collect()
}

fn main() {
    let panels = parse_batch(&PanelParser, &["C:1.0", "C:2.0"]).unwrap();
    let tiles = parse_batch(&TileParser, &["S:3.0"]).unwrap();

    let mut canvas = ShapeCanvas::new();
    for p in panels {
        canvas.add(Box::new(p));
    }
    for t in tiles {
        canvas.add(Box::new(t));
    }

    let expected = std::f64::consts::PI * (1.0 + 4.0) + 9.0;
    assert!((canvas.canvas_area() - expected).abs() < 1e-9);
    assert!(parse_batch(&TileParser, &["C:3.0"]).is_err());
    println!("Tổng diện tích canvas dị chủng = {:.4}", canvas.canvas_area());
}
```
</details>

<details>
<summary><b>Bài tập 3 — Gợi ý</b></summary>

Trong `mod custom_zone`, nhập `use super::smart_devices::{DeviceError, DeviceId, Sensor};` và cài đặt cả `std::fmt::Display` lẫn `Sensor` cho `Co2Sensor` (chặn giá trị không hữu hạn hoặc ngoài `[400.0, 50_000.0]`). Sau đó truyền `Box::new(co2)` vào `BuildingRack::register` cùng `TempSensor` và `SmokeSensor`, và bọc bước hiệu chuẩn `recalibrate_temp` trong một block `{ let mut sess = CalibrationSession::begin(...); ... }` để kiểm chứng `Drop`.
</details>

<details>
<summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
mod custom_zone {
    use std::fmt::{self, Display};
    use super::smart_devices::{DeviceError, DeviceId, Sensor};

    #[derive(Debug, Clone, PartialEq)]
    pub struct Co2Sensor {
        id: DeviceId,
        room: String,
        ppm_co2: f64,
        limit_co2: f64,
    }

    impl Co2Sensor {
        pub fn new(
            id: DeviceId,
            room: impl Into<String>,
            ppm_co2: f64,
            limit_co2: f64,
        ) -> Result<Self, DeviceError> {
            let trimmed = room.into();
            if trimmed.trim().is_empty() {
                return Err(DeviceError::EmptyLocation);
            }
            if !ppm_co2.is_finite() || !(400.0..=50_000.0).contains(&ppm_co2) {
                return Err(DeviceError::InvalidReading {
                    metric: "co2_ppm",
                    value: ppm_co2,
                });
            }
            if !limit_co2.is_finite() || !(400.0..=50_000.0).contains(&limit_co2) {
                return Err(DeviceError::InvalidThreshold(limit_co2));
            }
            Ok(Self {
                id,
                room: trimmed.trim().to_string(),
                ppm_co2,
                limit_co2,
            })
        }
    }

    impl Display for Co2Sensor {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "Cảm biến CO2 tại {}", self.room)
        }
    }

    impl Sensor for Co2Sensor {
        fn id(&self) -> &DeviceId {
            &self.id
        }
        fn location(&self) -> &str {
            &self.room
        }
        fn read_value(&self) -> f64 {
            self.ppm_co2
        }
        fn unit(&self) -> &str {
            "ppm-CO2"
        }
        fn threshold(&self) -> f64 {
            self.limit_co2
        }
    }
}

fn main() {
    use calibration::{CalibrationSession, recalibrate_temp};
    use control_center::{BuildingRack, RingAudit};
    use custom_zone::Co2Sensor;
    use smart_devices::{Celsius, DeviceId, Ppm, SmokeSensor, TempSensor};

    let mut temp = TempSensor::new(
        DeviceId::try_from("T-MEET-01").unwrap(),
        "Phòng Hội Thảo",
        Celsius::try_from(33.5).unwrap(),
        Celsius::try_from(35.0).unwrap(),
    )
    .unwrap();
    let smoke = SmokeSensor::new(
        DeviceId::try_from("S-HALL-01").unwrap(),
        "Sảnh Chính",
        Ppm::try_from(12.0).unwrap(),
        Ppm::try_from(50.0).unwrap(),
    )
    .unwrap();
    let co2 = Co2Sensor::new(
        DeviceId::try_from("CO2-MEET-01").unwrap(),
        "Phòng Hội Thảo",
        1_450.0,
        1_000.0,
    )
    .unwrap();

    assert!(Co2Sensor::new(DeviceId::try_from("BAD").unwrap(), "R1", 200.0, 1_000.0).is_err());

    let mut log = Vec::new();
    {
        let mut session = CalibrationSession::begin("CAL-MEET", &mut log);
        recalibrate_temp(&mut temp, 2.0).unwrap(); // 33.5 + 2.0 = 35.5 >= 35.0!
        session.record("hiệu chuẩn T-MEET-01 +2.0°C");
    }
    assert_eq!(log.last().map(String::as_str), Some("[END] CAL-MEET"));

    let mut ring = RingAudit::new(2).unwrap();
    ring.push(co2.clone());
    assert_eq!(ring.count_alerts(), 1);

    let mut rack = BuildingRack::new("Khối Văn Phòng").unwrap();
    rack.register(Box::new(temp));
    rack.register(Box::new(smoke));
    rack.register(Box::new(co2));

    let alerts = rack.active_alerts();
    assert_eq!(alerts.len(), 2);
    assert_eq!(alerts[0].device_id, "T-MEET-01");
    assert_eq!(alerts[1].device_id, "CO2-MEET-01");
    println!("Cảnh báo hỗn hợp hợp nhất thành công: {} mục", alerts.len());
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Steve Klabnik & Carol Nichols — *The Rust Programming Language* (Ch. 5–10: Struct, Enum, Error Handling, Trait & Generics).
2. Jon Gjengset — *Rust for Rustaceans* (No Starch Press, Ch. 1–2: Type Design & Trait Bounds).
3. Andrew Gallant (BurntSushi) — *Error Handling in Rust* & *The Rust Reference: Trait System* (<https://doc.rust-lang.org/reference/>).
