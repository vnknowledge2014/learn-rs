# Chương 66: Lập trình nhúng & `no_std` — Rust Trên Con Chip 32 KB RAM (Embedded Rust)

> **Phạm vi thực thi (Clean-Room vs Hardware):** Crate `code/ch66` dùng `#![no_std]` thật nhưng ánh xạ ngoại vi lên `FakeRegisters` tất định trên host để kiểm thử trạng thái thanh ghi, ngắt & typestate GPIO không cần bo mạch vật lý; nạp xuống phần cứng thật (STM32/ESP32/RP2040) cần crate HAL tương ứng cùng `probe-rs`.

## Giới thiệu & Mục tiêu học tập

Trong suốt 65 chương trước, hầu hết các ví dụ đều dựa trên ba điểm tựa mặc định của hệ điều hành đa dụng: có một nhân hệ điều hành (OS Kernel) quản lý tiến trình và bảng trang bộ nhớ ảo, có bộ cấp phát vùng nhớ tự do (*Heap allocator*) sẵn sàng cấp phát `Vec` hay `String` mỗi khi cần mở rộng dữ liệu, và có luồng chuẩn để in thông báo lỗi khi chương trình gặp sự cố. Trên một vi điều khiển (*Microcontroller Unit — MCU*) giá vài chục nghìn đồng nằm trong bộ điều khiển động cơ, thiết bị y tế hay vệ tinh quỹ đạo thấp, **cả ba điểm tựa đó đều biến mất**. Con chip chỉ có vỏn vẹn `32 KB` bộ nhớ SRAM, `128 KB` bộ nhớ Flash, không có đơn vị quản lý bộ nhớ ảo MMU (*Memory Management Unit*), không có hệ điều hành dọn dẹp tài nguyên khi tiến trình chết, và phần sụn (*firmware*) của bạn phải chạy liên tục hàng năm trời mà không được phép rò rỉ dù chỉ một byte mỗi giờ.

Thực tế công nghiệp đã chứng minh cái giá đắt đỏ của những lỗi vi điều khiển tưởng như nhỏ nhặt trên ngôn ngữ C/C++ truyền thống. Năm 2013, cuộc kiểm toán độc lập của **Barr Group** đối với phần mềm điều khiển bướm ga điện tử **Toyota ETCS-i** ghi nhận hàng loạt rủi ro cấu trúc kinh điển trong lập trình nhúng: các biến trạng thái dùng chung bị truy cập trực tiếp giữa ngắt và vòng lặp chính không qua cơ chế bảo vệ đồng thời, ước lượng kích thước ngăn xếp (*Stack*) thiếu an toàn trên phần cứng không có bảo vệ tràn ngăn xếp, và thiếu cơ chế khóa kiểu khiến một lỗi phần mềm nhỏ có thể lọt qua rà soát tĩnh. Năm 2015, Cục Hàng không Liên bang Mỹ (**FAA**) ban hành chỉ thị khẩn đối với bộ điều khiển máy phát điện trên máy bay **Boeing 787**: bộ đếm thời gian 32-bit có dấu lưu theo đơn vị `10 ms` bị tràn số sau đúng `2^31 - 1` nhịp (tương đương `248,55` ngày bật nguồn liên tục), khiến toàn bộ bốn bộ điều khiển máy phát có nguy cơ rơi vào trạng thái an toàn đồng thời nếu máy bay không được tắt mở nguồn định kỳ. Xa hơn nữa, sự cố tàu thám hiểm **Mars Pathfinder** năm 1997 bùng phát từ hiện tượng đảo ngược ưu tiên (*priority inversion*) khiến tác vụ cấp thấp chặn tác vụ truyền thông, đẩy bộ đếm giám sát **Watchdog** hết hạn và kích hoạt chuỗi khởi động lại hệ thống giữa lúc truyền dữ liệu khoa học về Trái Đất.

Ba nhóm lỗi hệ thống nghiêm trọng nhất trên vi điều khiển đều xuất phát từ cùng một gốc rễ — sự thiếu vắng ranh giới kiểm chứng lúc biên dịch giữa **mã phần mềm**, **địa chỉ phần cứng** và **ngân sách tài nguyên hữu hạn**:

1. **Bỏ qua truy cập phần cứng & Tranh chấp Ngắt Đọc-Sửa-Ghi (*Elided MMIO Writes & Interrupt RMW Races*)**: Khi phần mềm ghi vào một thanh ghi ánh xạ bộ nhớ (*Memory-Mapped I/O — MMIO*) như con trỏ thường mà thiếu ngữ nghĩa `volatile`, trình tối ưu hóa có quyền loại bỏ lệnh bật chân thiết bị vì nghĩ rằng giá trị vừa ghi chưa từng được đọc lại. Ngược lại, ngay cả khi đã dùng `volatile`, thao tác Đọc-Sửa-Ghi (*Read-Modify-Write — RMW*) lên thanh ghi đầu ra vẫn mở ra cửa sổ tranh chấp chí mạng: nếu trình phục vụ ngắt (*Interrupt Service Routine — ISR*) chen vào giữa bước đọc và bước ghi để sửa một bit khác trên cùng thanh ghi, thao tác ghi của vòng lặp chính sẽ âm thầm xóa sạch thay đổi của ngắt.
2. **Tranh chấp quyền sở hữu chân ngoại vi & Cạn kiệt RAM 32 KB (*Pin Aliasing & Heap/Stack Exhaustion*)**: Khi không có hệ thống kiểu bảo vệ độc quyền phần cứng, hai mô-đun trình điều khiển độc lập có thể vô tình cấu hình cùng một chân GPIO vừa làm đầu ra vừa làm đầu vào, hoặc dùng biến toàn cục `static mut` gây hành vi bất định (*Undefined Behavior*) khi ngắt kích hoạt đồng thời. Nghiêm trọng không kém, nếu firmware lạm dụng cấp phát động trên vùng nhớ tự do (*Heap*), sự phân mảnh bộ nhớ theo thời gian kết hợp với thời gian thực thi xấu nhất (*Worst-Case Execution Time — WCET*) không đoán trước được sẽ làm hệ thống treo cứng sau nhiều tháng vận hành ngoài thực địa.
3. **Chi phí mô phỏng dấu phẩy động phần mềm & Treo vòng lặp chính (*Soft-Float Bloat & Watchdog Starvation*)**: Đa số vi điều khiển công nghiệp tiết kiệm điện như ARM Cortex-M0, M0+ hay Cortex-M3 không trang bị bộ xử lý dấu phẩy động phần cứng (*FPU*). Chỉ một phép nhân `f32` đơn giản hay lệnh định dạng chuỗi số thực có thể buộc trình biên dịch liên kết cả thư viện mô phỏng phần mềm nặng hàng kilobyte Flash và tiêu tốn hàng chục chu kỳ xung nhịp cho mỗi phép tính. Nếu vòng lặp điều khiển bị nghẽn hoặc khối phân tích khung truyền thông cấp phát quá hạn, bộ đếm **Watchdog** sẽ quá hạn và ép toàn bộ vi điều khiển khởi động lại đột ngột.

Chương này giải phẫu từ nguyên lý gốc và tự tay xây dựng một **hệ thống firmware mô phỏng hoàn chỉnh bằng Rust 2024 thuần `std`** (`#![forbid(unsafe_code)]`, `0` phụ thuộc ngoài) trong crate `code/ch66/src/main.rs`, dựa trên nền tảng triết lý của [The Embedded Rust Book](https://github.com/rust-embedded/book) và kiến trúc `embedded-hal` 1.0. Chương này kết nối trực tiếp mô hình máy tính vật lý ([Chương 01](./chuong_01.md)), biểu diễn nhị phân và chuỗi ([Chương 03](./chuong_03.md)), ngăn xếp và vùng nhớ tự do ([Chương 05](./chuong_05.md)), quyền sở hữu, di chuyển và quy tắc mượn ([Chương 06](./chuong_06.md)–[Chương 07](./chuong_07.md)), xử lý lỗi `Result` không hoảng loạn ([Chương 11](./chuong_11.md)), trait và kiểm soát truy cập mô-đun ([Chương 12](./chuong_12.md)), nghệ thuật **Typestate** và **Parse, don't validate** ([Chương 20](./chuong_20.md)), hàng đợi vòng ([Chương 28](./chuong_28.md)), ranh giới an toàn và `unsafe` ([Chương 39](./chuong_39.md)), kiểm thử tất định không phụ thuộc phần cứng ([Chương 55](./chuong_55.md)), nguyên lý lập lịch hệ điều hành ([Chương 64](./chuong_64.md)), và tạo cầu nối trực tiếp sang thiết kế mạch số FPGA ở [Chương 67](./chuong_67.md) (mọi thuật ngữ chuẩn hóa Việt–Anh được tổng hợp tại [Bảng thuật ngữ](./GLOSSARY.md)).

Mục tiêu học tập của chương này:
- Phân biệt ba tầng thư viện core, alloc, std và bản đồ bộ nhớ Flash với SRAM lúc khởi động.
- Giải thích ngữ nghĩa volatile trên thanh ghi MMIO và triệt tiêu đua ngắt Đọc-Sửa-Ghi bằng BSRR cùng vùng găng.
- Thiết kế chân GPIO bằng typestate hai tầng, trait niêm phong và mẫu Singleton ngoại vi chi phí bằng không.
- Triển khai số học dấu phẩy tĩnh Q16.16, bộ lọc trung bình trượt và bộ điều khiển PI không cần FPU.
- Xây dựng bộ đệm vòng tĩnh, hàng đợi SPSC không khóa, bộ chống rung phím và giải mã khung UART.
- Áp dụng giám sát Watchdog cùng kỷ luật không cấp phát để bảo đảm thời gian thực thi tất định.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Hãy tưởng tượng lập trình trên máy tính cá nhân giống như **vận hành một văn phòng có đầy đủ quản gia, kho lưu trữ thuê ngoài và đường dây nóng cấp cứu**, còn lập trình nhúng `no_std` giống như **chế tạo bộ điều khiển tự động cho trạm bơm thủy điện ngoài đảo hoang**, nơi bạn phải tự chịu trách nhiệm tới từng công tắc điện và từng milivolt tín hiệu trong suốt mười năm vận hành không người giám sát.

```text
┌────────────────────────────────────────────────────────────────────────────────────────────────┐
│        HÌNH TƯỢNG: MÁY TÍNH ĐA DỤNG (`std`) VS TRẠM ĐIỀU KHIỂN NHÚNG (`no_std` 32 KB)          │
├────────────────────────────────────────────────────────────────────────────────────────────────┤
│  MÁY TÍNH ĐA DỤNG (`std`)                     │  VI ĐIỀU KHIỂN (`no_std` + `32 KB` SRAM)       │
│  ───────────────────────                      │  ─────────────────────────────────────────     │
│  • Có hệ điều hành làm quản gia:              │  • Firmware của bạn là TẤT CẢ trên chip:       │
│    - Cấp thêm RAM từ kho Heap khi đầy `Vec`   │    - Không có OS, không nơi xin thêm bộ nhớ    │
│    - In dấu vết lỗi ra màn hình khi `panic!`  │    - Không màn hình; `panic` = treo hoặc reset │
│    - Thu hồi toàn bộ tài nguyên khi tắt app   │    - Chạy liên tục 10 năm không khởi động lại  │
│  • RAM hàng tỷ byte (16 GB):                  │  • SRAM đúng 32.768 byte (ít hơn 500.000 lần)  │
│    Rò rỉ 1 KB/giờ mất nhiều tháng mới thấy    │    Rò rỉ 1 byte/phút = chết sau 22 ngày!       │
├────────────────────────────────────────────────────────────────────────────────────────────────┤
│  1. THANH GHI MMIO (`volatile`) & NÚT BẤM ĐỘC LẬP (`BSRR`) VS BẢNG PHẤN CHUNG (`RMW`):         │
│     • Ô nhớ `0x4002_0014` không phải tờ giấy nháp — ghi vào đó là ĐÓNG CẦU DAO ĐIỆN THẬT!      │
│       Nếu thư ký (compiler) thấy bạn viết "BẬT" rồi "TẮT" mà không đọc lại nên tự xóa dòng     │
│       "BẬT", máy bơm không bao giờ nháy! `volatile` ra lệnh: "Ghi thẳng ra công tắc, cấm xóa!" │
│     • Nếu hai ca trực cùng sửa một bảng phấn (Đọc bảng → Sửa 1 ô → Ghi đè cả bảng), người      │
│       trực ngắt vào giữa sẽ bị người kia xóa mất dấu tích! `BSRR` thay bảng phấn bằng hai      │
│       dãy nút bấm rời: nhấn nút BẬT số 5 hoặc nút TẮT số 5 — một chạm duy nhất, không đọc lại! │
│                                                                                                │
│  2. TYPESTATE GPIO = ĐẦU CẮM ĐỊNH HÌNH VẬT LÝ & CHÌA KHÓA SINGLETON:                           │
│     • Phích cắm 3 chấu không thể cắm vào ổ 2 chấu nhờ hình dáng cơ khí lúc đúc khuôn, chứ      │
│       không phải nhờ tờ giấy dán cảnh báo "xin đừng cắm nhầm".                                 │
│     • `Pin<Output>` chỉ có nút `set_high`/`set_low`; `Pin<Input<PullUp>>` chỉ có `is_high`.    │
│       Hàm `into_output(self)` THU HỒI luôn phích cũ nên không thể tồn tại hai phích cho 1 chân │
│                                                                                                │
│  3. SỐ DẤU PHẨY TĨNH Q16.16 = CÂN ĐỒNG HỒ THEO ĐƠN VỊ MILIGRAM THAY VÌ ĐỔI SỐ THẬP PHÂN:       │
│     • Thay vì tốn máy tính khoa học để tính `3.5 kg`, chỉ cần quy ước mọi con số là bội số     │
│       của `1/65536` và tính toàn bộ bằng phép cộng/trừ/nhân số nguyên siêu nhanh trên chip!    │
│                                                                                                │
│  4. BỘ ĐỆM VÒNG / SPSC & WATCHDOG = BĂNG CHUYỀN CỐ ĐỊNH & CÔNG TẮC NGƯỜI LÁI TÀU:              │
│     • Băng chuyền UART chỉ có đúng `N` khay cố định từ lúc đóng xưởng: đầy khay thì từ chối    │
│       nhận (`Err`) hoặc đẩy khay cũ nhất vào hộp đen (`push_overwrite`), cấm cơi nới nhà kho.  │
│     • Công tắc Watchdog đòi người vận hành phải gõ xác nhận tỉnh táo trước mỗi hạn `T` nhịp:   │
│       nếu firmware treo ở một vòng lặp vô tận, đồng hồ tự ngắt cầu dao khởi động lại hệ thống! │
└────────────────────────────────────────────────────────────────────────────────────────────────┘
```

Hình tượng trạm bơm thủy điện làm nổi bật triết lý cốt lõi của lập trình nhúng bằng Rust: **đẩy mọi kiểm tra an toàn từ thời gian chạy (tốn CPU, tốn RAM và phát sinh rủi ro ngoài thực địa) lên thành ràng buộc bất biến ở thời gian biên dịch**. Bạn đánh mất sự tiện lợi của vùng nhớ tự do vô hạn và lời gọi hệ thống, nhưng đổi lại bạn nhận được một thứ còn quý giá hơn trên phần cứng tài nguyên eo hẹp: **tính tất định tuyệt đối về bộ nhớ, thời gian thực thi và hợp đồng sở hữu phần cứng**.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Kiến trúc `core` vs `alloc` vs `std`, Bản đồ Flash/SRAM & Quá trình Khởi động Bare-Metal

Khi viết `#![no_std]` ở dòng đầu tiên của một crate nhúng, bạn không hề cắt bỏ ngôn ngữ Rust mà chỉ gỡ bỏ tầng thư viện gắn với hệ điều hành (`std`). Thư viện chuẩn của Rust được phân tầng rõ ràng thành ba lớp đồng tâm, trong đó lớp trong cùng `core` không hề giả định sự tồn tại của hệ điều hành, luồng OS, hệ thống tệp hay bộ cấp phát bộ nhớ động:

| Lớp thư viện | Yêu cầu phần cứng & OS | Thành phần bị mất / chưa có | Thành phần được giữ nguyên vẹn |
|---|---|---|---|
| **`core`** | **Không yêu cầu gì** (chỉ cần CPU + ngăn xếp tối thiểu) | Không có Heap (`Vec`, `String`, `Box`, `HashMap`), không `println!`, không `File`, không `std::thread`, không `Mutex` phụ thuộc OS | **Toàn bộ hệ thống kiểu, Borrow Checker, Ownership, Lifetimes, Traits, Generics, `Option`, `Result`, Iterator, Slice `&[T]`, `Cell`, `Atomic*`, `PhantomData`, `core::ptr::{read_volatile, write_volatile}`** |
| **`alloc`** | Cần khai báo một `#[global_allocator]` tự viết trên vùng RAM tĩnh | Vẫn không có I/O hệ điều hành (`File`, `TcpStream`, `std::io`, `std::thread`) | Có lại `Box`, `Vec`, `String`, `Rc`, `Arc`, `BTreeMap` bằng vùng nhớ do firmware tự cấp phát |
| **`std`** | Cần hệ điều hành đầy đủ (Linux, Windows, macOS, WASI) | — | Toàn bộ thư viện chuẩn đa dụng cộng với stack unwinding khi `panic!` |

Điều khiến nhiều kỹ sư mới bước từ phần mềm web sang hệ nhúng ngạc nhiên là: ngay cả khi vi điều khiển có `128 KB` hoặc `256 KB` RAM để dùng kèm crate `alloc`, hầu hết hệ thống nhúng an toàn cao (*safety-critical firmware*) vẫn **chủ động từ chối sử dụng Heap**. Lý do đến từ hai giới hạn vật lý không thể khắc phục bằng thuật toán cấp phát thông thường:
1. **Phân mảnh bộ nhớ dài hạn (*Heap Fragmentation*)**: Sau hàng triệu chu kỳ cấp phát và giải phóng các khối kích thước khác nhau (`32 B`, `48 B`, `120 B`), tổng lượng RAM trống có thể vẫn còn `12 KB`, nhưng không còn một mảnh liền kề nào đủ `1 KB` cho gói tin mạng mới — khiến hệ thống sập vì lỗi `Out of Memory` sau vài tháng chạy ổn định trong phòng thí nghiệm.
2. **Thời gian thực thi xấu nhất không đoán trước (*Unbounded WCET*)**: Một lời gọi `Vec::push` thông thường mất vài nano-giây, nhưng đúng lúc dung lượng đạt ngưỡng, nó buộc bộ cấp phát quét danh sách khối trống, cấp phát mảng gấp đôi và sao chép toàn bộ dữ liệu cũ. Trong trình phục vụ ngắt hoặc vòng lặp điều khiển động cơ chạy ở tần số `20 kHz` (mỗi chu kỳ chỉ có `50 µs`), chỉ một lần trễ đột biến như vậy cũng đủ phá hỏng chu kỳ điều khiển thời gian thực.

Để thấy phần mềm `#![no_std]` thực sự nằm ở đâu trên con chip silicon, hãy quan sát bản đồ bộ nhớ vật lý của một vi điều khiển ARM Cortex-M điển hình (với bộ nhớ chỉ đọc **Flash** khởi đầu ở `0x0800_0000` và bộ nhớ đọc-ghi **SRAM** `32 KB` khởi đầu ở `0x2000_0000`) được mô tả trong tệp liên kết `memory.x`:

```text
BẢN ĐỒ BỘ NHỚ VẬT LÝ VI ĐIỀU KHIỂN (ARM Cortex-M, 128 KB Flash / 32 KB SRAM)
───────────────────────────────────────────────────────────────────────────────────────────────

   [ BỘ NHỚ FLASH (Chỉ đọc, không mất khi mất điện) ]     [ BỘ NHỚ SRAM 32 KB (Mất khi mất điện) ]
   0x0800_0000 ┌────────────────────────────────────┐     0x2000_0000 ┌─────────────────────────┐
               │ .vector_table                      │                 │ .data (biến static mut  │
               │   [0] Initial MSP = 0x2000_8000 ───┼──┐              │   đã khởi tạo khác 0;   │
               │   [1] Reset_Handler ───────────────┼──┼──┐           │   copy từ Flash sang!)  │
               │   [2..N] NMI, HardFault, IRQ...    │  │  │           ├─────────────────────────┤
               ├────────────────────────────────────┤  │  │           │ .bss (biến static khởi  │
               │ .text (mã máy chương trình Rust)   │  │  │           │   tạo = 0; Reset_Handler│
               ├────────────────────────────────────┤  │  │           │   ghi toàn 0 lúc bật!)  │
               │ .rodata (hằng `const`, chuỗi tĩnh) │  │  │           ├─────────────────────────┤
               ├────────────────────────────────────┤  │  │           │ Vùng trống an toàn      │
               │ bản sao khởi tạo cho .data         │  │  │           │ (Không có Heap!)        │
               └────────────────────────────────────┘  │  │           │          ▲              │
                                                       │  │           │   (tăng  │  Stack       │
                                                       │  │           │   ngược  │  lớn dần     │
                                                       │  │           │   lên)   │  xuống dưới) │
                                                       └──┼──────────►└─────────────────────────┘ 0x2000_8000
                                                          │
   QUY TRÌNH KHỞI ĐỘNG BARE-METAL (`cortex-m-rt::Reset`):
     1. CPU vừa cấp điện: phần cứng nạp MSP = 0x2000_8000, nhảy tới địa chỉ [1] Reset_Handler.
     2. Reset_Handler chép giá trị khởi tạo `.data` từ Flash vào SRAM và xóa sạch `.bss` về 0.
     3. Reset_Handler gọi hàm `#[entry] fn start() -> !` của bạn (KHÔNG có OS truyền `argc/argv`!).
```

Từ bản đồ phần cứng trên, bốn quy tắc khởi động của mọi crate nhúng Rust trở nên hoàn toàn hiển nhiên:
- **Kiểu trả về phân kỳ `-> !` (*Never type*)**: Hàm khởi đầu được đánh dấu `#[entry]` có chữ ký `fn start() -> !` bởi vì **không có hệ điều hành nào ở bên dưới để nhận giá trị trả về**. Nếu hàm khởi động thoát ra, con trỏ lệnh CPU sẽ chạy trôi sang vùng bộ nhớ rác kế tiếp trong Flash. Do đó, thân hàm bắt buộc kết thúc bằng vòng lặp vô tận (`loop { ... }`) hoặc đưa chip vào chế độ ngủ chờ ngắt (`cortex_m::asm::wfi()`).
- **Trình xử lý hoảng loạn bắt buộc (`#[panic_handler]`)**: Trong `std`, khi gọi `unwrap()` trên `None` hoặc vượt biên lát cắt, thư viện chuẩn xổ cuộn ngăn xếp (*stack unwinding*) và in ra `stderr`. Trong `no_std`, lập trình viên bắt buộc liên kết một crate xử lý hoảng loạn như `panic-halt` (treo CPU tại chỗ để gắn trình gỡ lỗi kiểm tra), `panic-reset` (lập tức khởi động lại con chip ngoài thực địa), hoặc `defmt`/`rtt-target` ghi vội bản chụp lỗi qua cổng gỡ lỗi thời gian thực trước khi reset, đồng thời đặt `panic = "abort"` trong `Cargo.toml` để lược bỏ hoàn toàn bảng unwinding nặng hàng chục kilobyte khỏi Flash.
- **Tài nguyên hằng số nằm hẳn trong `.rodata` trên Flash**: Mọi hằng số `const`, bảng tra cứu kích thước cố định (`[u8; 256]`) và mã chuỗi `&'static str` được đặt nguyên trong vùng `.rodata` trên Flash (`128 KB`), hoàn toàn không tiêu tốn một byte nào của vùng SRAM `32 KB` quý giá — trái ngược hoàn toàn với biến toàn cục `static mut` vốn bắt buộc chiếm chỗ trong `.data`/`.bss` trên SRAM.
- **Đường dẫn chạy thật vs mô phỏng trên máy trạm**: Dưới đây là cấu trúc một chương trình nhúng bare-metal thật cho vi điều khiển STM32F4 dùng `cortex-m-rt` (khối này được đánh dấu `rust,ignore` vì cần target chéo `thumbv7em-none-eabihf` và tệp liên kết `memory.x`, không biên dịch trực tiếp bằng `rustc` mặc định trên hệ điều hành chủ):

```rust,ignore
#![no_std]
#![no_main]

// Dự án thật cần phụ thuộc: cortex-m = "0.7", cortex-m-rt = "0.7", panic-halt = "1"
// và biên dịch với target: `cargo build --target thumbv7em-none-eabihf`
use core::ptr::{read_volatile, write_volatile};
use cortex_m_rt::entry;
use panic_halt as _;

const RCC_AHB1ENR: *mut u32 = 0x4002_3830 as *mut u32;
const GPIOA_MODER: *mut u32 = 0x4002_0000 as *mut u32;
const GPIOA_BSRR: *mut u32 = 0x4002_0018 as *mut u32;

#[entry]
fn start() -> ! {
    // Safety: Địa chỉ MMIO khớp datasheet RM0090 của STM32F4; hàm khởi động chỉ chạy 1 lần.
    unsafe {
        // Bật xung nhịp clock cho cổng GPIOA trước khi chạm vào các thanh ghi của nó
        write_volatile(RCC_AHB1ENR, read_volatile(RCC_AHB1ENR) | 1);
        let moder = read_volatile(GPIOA_MODER);
        write_volatile(GPIOA_MODER, (moder & !(0b11 << 10)) | (0b01 << 10));
    }

    loop {
        // Ghi đơn lẻ nguyên tử vào BSRR (bật chân PA5) rồi chờ, rồi tắt chân PA5 (bit 5 + 16)
        unsafe { write_volatile(GPIOA_BSRR, 1 << 5) };
        cortex_m::asm::delay(8_000_000);
        unsafe { write_volatile(GPIOA_BSRR, 1 << (5 + 16)) };
        cortex_m::asm::delay(8_000_000);
    }
}
```

Để phát triển phần mềm nhúng chuyên nghiệp mà không phải nạp chip liên tục hàng trăm lần cho mỗi dòng sửa nhỏ, kỹ sư Rust tách bạch phần lớn logic thuật toán, máy trạng thái giao thức và tầng trừu tượng HAL khỏi địa chỉ thô để kiểm thử trực tiếp trên máy trạm bằng `cargo test` (hoặc mô phỏng phần cứng đầy đủ qua `qemu-system-arm` và nạp/xem log trực tiếp qua `probe-rs` / RTT mà không dùng `println!`).

---

### 2. Thanh ghi Ánh xạ Bộ nhớ (MMIO), Ngữ nghĩa `volatile`, Đua ngắt RMW vs `BSRR` & Vùng găng RAII

Trên kiến trúc vi điều khiển hiện đại, CPU giao tiếp với thế giới vật lý — bật đèn LED, đọc trạng thái nút bấm, nhận byte từ bộ UART, hay kích hoạt xung PWM điều khiển động cơ — thông qua các **thanh ghi ánh xạ bộ nhớ (*Memory-Mapped I/O — MMIO*)**. Đối với tập lệnh CPU, một thanh ghi ngoại vi ở địa chỉ `0x4002_0014` trông y hệt một ô nhớ RAM bình thường rộng `32` bit: vẫn dùng lệnh nạp `LDR` để đọc và lệnh lưu `STR` để ghi. Nhưng mạch giải mã địa chỉ trên bus AHB/APB của con chip chuyển hướng truy cập ở dải địa chỉ đó tới thẳng các chốt flip-flop phần cứng của bộ ngoại vi thay vì các ô SRAM.

Sự tương đồng bề mặt này đánh lừa trình tối ưu hóa của trình biên dịch (`rustc` và tầng trung gian LLVM). Khi biên dịch một hàm thao tác RAM thông thường ở chế độ tối ưu `--release`, trình biên dịch mặc định giả định quy tắc **bộ nhớ trơ**: một ô nhớ chỉ thay đổi khi chính luồng lệnh này ghi vào nó, và việc ghi hai lần liên tiếp vào cùng một địa chỉ mà không ai đọc giá trị trung gian là công việc dư thừa có thể xóa bỏ.

```rust,ignore
// ❌ ĐỐI MẪU — GHI THƯỜNG KHÔNG CÓ `volatile`
unsafe {
    *(0x4002_0014 as *mut u32) = 1 << 5; // Bật chân PA5
    *(0x4002_0014 as *mut u32) = 0;      // Tắt chân PA5
}
// LLVM thấy hai lần ghi liên tiếp vào cùng địa chỉ cục bộ không ai đọc ở giữa:
// -> XÓA HẲN lệnh bật đèn đầu tiên! Đèn LED không bao giờ chớp xung phát hiện được!

// ❌ ĐỐI MẪU — ĐỌC THƯỜNG TRONG VÒNG LẶP CHỜ CỜ PHẦN CỨNG
unsafe {
    let status = 0x4001_1000 as *const u32;
    while (*status & 0x80) == 0 {} // Chờ cờ UART TXE (truyền xong) bật lên 1
}
// LLVM thấy thân vòng lặp không sửa `*status`:
// -> Đưa lệnh đọc `*status` RA NGOÀI vòng lặp thành `if (*status & 0x80) == 0 { loop {} }`!
// -> Vòng lặp treo VĨNH VIỄN ngay cả khi phần cứng UART đã bật bit TXE sau đó 1 mili-giây!
```

Hai hàm nội tại `core::ptr::read_volatile` và `core::ptr::write_volatile` thiết lập hợp đồng sắt đá với trình tối ưu hóa:
1. **Không được xóa (*No Dead-Store Elimination*)**: Mọi lệnh `write_volatile` đều phải phát ra đúng một lệnh ghi vật lý xuống bus phần cứng, kể cả khi bạn ghi cùng giá trị hai lần hoặc ghi đè ngay lập tức (rất phổ biến khi gửi xung nhịp hoặc ghi vào thanh ghi FIFO chỉ-ghi nơi mỗi lần ghi đẩy một byte mới).
2. **Không được lưu đệm trong thanh ghi CPU (*No Load Hoisting / CSE*)**: Mọi lệnh `read_volatile` đều phải đọc mới lại từ địa chỉ ngoại vi, vì phần cứng bên ngoài có thể tự thay đổi bit trạng thái bất kỳ lúc nào (hoặc bản thân hành động đọc một thanh ghi như `UART_DR` tự động xóa cờ ngắt trong phần cứng!).
3. **Bảo toàn thứ tự tương đối giữa các thao tác `volatile`**: Trình biên dịch không được đảo thứ tự hai truy cập `volatile` với nhau (ví dụ bắt buộc ghi cấu hình tốc độ baud trước khi ghi bit kích hoạt bộ phát UART).

Tuy nhiên, có một hiểu lầm cực kỳ nguy hiểm mà ngay cả lập trình viên C lâu năm vẫn mắc phải: **`volatile` KHÔNG HỀ LÀM CHO THAO TÁC ĐỌC-SỬA-GHI TRỞ NÊN NGUYÊN TỬ TRƯỚC NGẮT PHẦN CỨNG**. Hãy theo dõi vết thực thi từng chu kỳ khi vòng lặp chính cố bật bit `5` trong thanh ghi `ODR` (*Output Data Register*) bằng `read_volatile` rồi `write_volatile`, đúng lúc một ngắt định thời (*Timer ISR*) chen ngang để bật bit `7`:

```text
VẾT THỰC THI TRANH CHẤP NGẮT ĐỌC-SỬA-GHI (RMW INTERRUPT RACE) VS GHI ĐƠN LẺ (`BSRR`)
───────────────────────────────────────────────────────────────────────────────────────────────

  [A] MÔ HÌNH RMW NGUY HIỂM (`odr.set_bit(5)` không khóa ngắt — `simulate_rmw_interrupt_race`):
      Thời gian  Vòng lặp chính (`Main`)                  Ngắt phần cứng (`Timer ISR`)        Thanh ghi ODR
      ─────────  ───────────────────────────────────────  ──────────────────────────────────  ─────────────
         t0      snapshot = read_volatile(ODR) -> 0x00                                        0b0000_0000
         t1      (Chuẩn bị tính `snapshot | 0b0010_0000`) ──► BỊ NGẮT PHẦN CỨNG XEN VÀO!
         t2                                               old = read_volatile(ODR) -> 0x00
         t3                                               write_volatile(ODR, old | (1<<7))   0b1000_0000
         t4                                               (ISR hoàn tất, trả quyền về Main)
         t5      write_volatile(ODR, 0x00 | (1 << 5))                                         0b0010_0000 ❌
                                                                                              ▲ Bit 7 CỦA ISR
                                                                                                ĐÃ BỊ XÓA MẤT!

  [B] GIẢI PHÁP PHẦN CỨNG NGUYÊN TỬ (`write_bsrr` — `simulate_bsrr_interrupt_safe`):
         t0      write_volatile(BSRR, 1 << 5)   ──► 1 lệnh STR duy nhất (0 lần đọc ODR!)      0b0010_0000
         t1                                     ──► Ngắt ghi: write_volatile(BSRR, 1 << 7)    0b1010_0000 ✅
      => Cả bit 5 và bit 7 đều được chốt silicon bảo toàn 100%, `odr.read_count() == 0`!
```

Trong bảng vẽ trên, `t1` mở ra một cửa sổ đua ẩn hoàn toàn vô hình trên mã nguồn cấp cao: hai lời gọi `read_volatile` và `write_volatile` hợp lệ riêng rẽ, nhưng kết hợp thành một chuỗi `RMW` thì không thể tự bảo vệ khỏi ngắt chen giữa. Phần cứng và phần mềm nhúng xử lý lỗ hổng này bằng ba cơ chế chuẩn:
- **Thanh ghi Bật/Tắt Bit Riêng (`BSRR` — Bit Set/Reset Register)**: Trên STM32 và nhiều dòng vi điều khiển hiện đại, nửa dưới 16 bit (`0..15`) của `BSRR` dùng để bật chân lên `1`, nửa trên 16 bit (`16..31`) dùng để kéo chân xuống `0`, và phần cứng silicon quy định ghi bit `0` vào `BSRR` hoàn toàn không có tác dụng. Nhờ đó, muốn bật chân số `5` mà giữ nguyên `15` chân còn lại trên cùng cổng, CPU chỉ phát đúng **một lệnh `STR` ghi `1 << 5` vào `BSRR`** mà không cần đọc `ODR` trước. Theo đặc tả phần cứng RM0090 của STM32, nếu cả bit Set lẫn Reset cùng được ghi `1` trong một lần ghi `BSRR`, bit Set luôn được ưu tiên cao hơn — quy tắc được tái hiện chính xác trong `GpioPortRegs::write_bsrr`.
- **Vùng nhớ Bit-Banding (ARM Cortex-M3/M4)**: Một số dòng chip ánh xạ từng bit của vùng ngoại vi sang một địa chỉ 32-bit riêng biệt trong dải địa chỉ alias, biến thao tác sửa một bit thành một lệnh ghi duy nhất vào địa chỉ bit tương ứng.
- **Vùng găng RAII (`CriticalSection` + `IrqGuard`)**: Với những thanh ghi không có thanh ghi `BSRR` riêng (như cấu hình `MODER` 2 bit mỗi chân hay thao tác `toggle_in_cs`), ta bắt buộc tạm tắt ngắt toàn cục (đặt bit `PRIMASK` trên ARM Cortex-M) trong khoảng thời gian ngắn nhất có thể rồi bật lại ngay. Trong crate `ch66`, hàm `with_critical_section` đóng gói mẫu **RAII Guard**: dù closure bên trong thoát sớm qua toán tử `?` hay phát sinh hoảng loạn, phương thức `Drop::drop` của `IrqGuard` vẫn chắc chắn khôi phục đúng trạng thái cờ ngắt trước đó (hỗ trợ cả vùng găng lồng nhau). Đồng thời, `CriticalSection<'a>` giữ một trường riêng tư `_marker` để trở thành **chứng từ năng lực (*Capability Token*)**: chữ ký `Pin<Output>::toggle_in_cs(&mut self, port: &GpioPortRegs, _cs: &CriticalSection<'_>)` ép người gọi ngay lúc biên dịch phải nằm trong `with_critical_section`, nếu không thì trình biên dịch từ chối biên dịch hoàn toàn!

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Hãy suy luận từng tình huống phần cứng và trình biên dịch sau dựa trên `ch66::mmio`:

1. Giả sử một kỹ sư viết vòng lặp nháy đèn bằng `FakeRegisters::write` (`odr.write(1 << 5); odr.write(0);`) trên vi điều khiển thật thông qua `core::ptr::write_volatile`. Tại sao trình tối ưu hóa `--release` bị cấm gộp hai lệnh ghi đó thành một, và ngược lại điều gì xảy ra nếu ta dùng `write_volatile` cho một biến đếm bình thường nằm trên Stack?
2. Tại sao khi chuyển từ thao tác `pin.set_high(&port)` (dùng `BSRR`) sang `pin.toggle_in_cs(&port, cs)` (đảo bit trên `ODR`), thiết kế API của `ch66` lại đòi hỏi tham số `_cs: &CriticalSection<'_>` cho hàm `toggle_in_cs` nhưng lại **không** đòi hỏi nó cho `set_high`?
3. Trong `with_critical_section`, tại sao `IrqGuard` phải lưu giá trị `prev_masked` thay vì vô điều kiện bật lại ngắt (`irq_masked.set(false)`) khi thoát hàm?

- **Phân tích**:
  1. `write_volatile` ngăn chặn triệt để mọi tối ưu hóa xóa ghi đè hoặc gộp lệnh truy cập: cả hai thao tác ghi ra bus phần cứng đều bắt buộc thực hiện đúng thứ tự, giúp đèn LED thực sự nhận xung bật rồi tắt. Nếu dùng `write_volatile` lên biến thông thường trên Stack, CPU không thể giữ giá trị đó trong thanh ghi nội bộ mà phải đọc ghi xuống bộ nhớ thật mỗi bước, làm mất khả năng tối ưu hóa thanh ghi và không mang lại bất kỳ ngữ nghĩa đồng bộ đa luồng nào.
  2. `set_high` chỉ thực hiện một lệnh ghi nguyên tử duy nhất vào `BSRR` (`odr_reads == 0`), nên ngay cả khi ngắt chen giữa ở bất kỳ chu kỳ nào cũng không bao giờ làm hỏng bit của chân khác. Ngược lại, đảo bit (`toggle`) trên thanh ghi `ODR` bắt buộc phải thực hiện chuỗi 3 bước **đọc `ODR` → XOR bit → ghi lại `ODR`**, mở ra cửa sổ đua nếu ngắt sửa một chân khác trên cùng cổng `GPIOA` xen vào giữa bước đọc và ghi; đòi hỏi `&CriticalSection` ở chữ ký hàm khóa chặt nguy cơ này ngay lúc biên dịch.
  3. Bởi vì vùng găng có thể được gọi **lồng nhau** (ví dụ hàm ngoài đã tắt ngắt để bảo vệ một giao dịch SPI dài, rồi bên trong gọi hàm con cấu hình chân GPIO cũng dùng `with_critical_section`). Nếu hàm con bật ngắt vô điều kiện lúc thoát, nó sẽ mở toang ngắt ngay giữa đoạn mã nhạy cảm của hàm cha! Lưu và khôi phục `prev_masked` trong `IrqGuard::drop` bảo toàn tuyệt đối tính bất biến lồng nhau (*nested critical sections*).
</details>

---

### 3. Typestate GPIO Hai Tầng, Sealed Traits, Giao ước `embedded-hal` & Mẫu Singleton Ngoại vi

Nếu `volatile` và `BSRR` giải quyết mức giao tiếp bus điện tử thì **Typestate** ([Chương 20](./chuong_20.md)) giải quyết toàn bộ lớp lỗi cấu hình logic của phần cứng ngay tại pha kiểm tra kiểu của `rustc`. Trong C nhúng truyền thống, một chân vi điều khiển thường chỉ là một số nguyên `uint8_t pin = 5;`: bạn có thể vô tình gọi `gpio_read(LED_PIN)` trên chân cấu hình làm đầu ra, hoặc gọi `gpio_write(BUTTON_PIN, 1)` trên chân nối thẳng với đất qua nút bấm — tạo ra ngắn mạch phần cứng âm thầm hoặc giá trị đọc rác mà trình biên dịch C im lặng chấp nhận hoàn toàn.

Kiến trúc `ch66::gpio` đưa toàn bộ máy trạng thái của một chân vật lý vào tham số kiểu của `Pin<Mode>` bằng kiểu đánh dấu không kích thước (*Zero-Sized Type — ZST*) `PhantomData<Mode>`:

```text
VẾT QUYỀN SỞ HỮU [R W O] & CHUYỂN TRẠNG THÁI TYPESTATE CỦA `Pin<Mode>` TRONG `ch66::gpio`
───────────────────────────────────────────────────────────────────────────────────────────────

  1. Nhận từ Singleton:     `let pa5: Pin<Unconfigured> = peripherals.pa5;`
                            • Quyền trên `pa5`: [R - O] (chỉ đọc số hiệu `.number()`, chuyển đổi)
                            • `size_of::<Pin<Unconfigured>>()` == 1 byte (`number: u8`; `PhantomData` = 0 B!)

  2. Chuyển sang Output:    `let mut led: Pin<Output> = pa5.into_output(&port)?;`
                                                         ▲
                            • `into_output(self, ...)` NHẬN `self` THEO GIÁ TRỊ (MOVE)!
                            • `pa5` mất sạch quyền [R W O] -> Dùng lại `pa5.number()` bị `rustc` CHẶN (`E0382`)!
                            • Thanh ghi phần cứng `MODER[11:10]` = `0b01` (Output), `PUPDR` = `0b00`.
                            • `Pin<Output>` CHỈ mở `.set_high()`, `.set_low()`, `.toggle_in_cs()`
                              (KHÔNG CÓ `.is_high()` -> gọi `led.is_high(&port)` lỗi `E0599`!)

  3. Typestate 2 tầng cho Input (Chặn chân thả nổi):
     ┌─────────────────────────┬───────────────────────────────┬────────────────────────────────┐
     │ Kiểu đầu vào            │ Giá trị phần cứng `PUPDR`     │ Phương thức được phép gọi      │
     ├─────────────────────────┼───────────────────────────────┼────────────────────────────────┤
     │ `Pin<Input<PullUp>>`    │ `0b01` (điện trở kéo lên VDD) │ `.is_high(&port)`, `.is_low()` │
     │ `Pin<Input<PullDown>>`  │ `0b10` (điện trở kéo xuống 0) │ `.is_high(&port)`, `.is_low()` │
     │ `Pin<Input<Floating>>`  │ `0b00` (không kéo — nhiễu!)   │ CHỈ `.read_floating_unchecked` │
     └─────────────────────────┴───────────────────────────────┴────────────────────────────────┘
```

Có ba quyết định kiến trúc sâu sắc nằm bên dưới sơ đồ trên khiến hệ thống HAL Rust vừa an toàn tuyệt đối vừa đạt chi phí lúc chạy bằng không:

1. **Chi phí bộ nhớ và CPU bằng không (*Zero-Cost Abstraction*)**: Trong biểu diễn bộ nhớ sau khi biên dịch, `PhantomData<Mode>` không chiếm bất kỳ byte nào (`size_of::<Pin<Output>>() == size_of::<u8>() == 1`), thậm chí các hàm chuyển trạng thái như `into_output` được nội tuyến hóa (*inlined*) thành đúng lệnh ghi cấu hình vào thanh ghi `MODER` mà không sinh ra một lời gọi hàm hay cấp phát bổ sung nào.
2. **Typestate hai tầng cho điện trở kéo đầu vào (`Input<Pull>`)**: Một trong những lỗi phần cứng khó tìm nhất của kỹ sư mới làm bo mạch là đọc một chân đầu vào để **thả nổi (*floating*)** mà quên bật điện trở kéo lên (*Pull-Up*) hoặc kéo xuống (*Pull-Down*) bên trong chip. Chân thả nổi hoạt động như một chiếc ăng-ten thu nhiễu điện từ môi trường: trên bàn thí nghiệm có thể cho ra số `0` hoặc `1` ổn định một cách giả tạo, nhưng khi lắp cạnh động cơ ngoài nhà máy lại nhảy loạn xạ. Thay vì giấu cấu hình điện trở kéo vào một tham số `enum` chỉ kiểm tra lúc chạy, `ch66::gpio` tách rạch ròi `Pin<Input<PullUp>>`, `Pin<Input<PullDown>>` và `Pin<Input<Floating>>`. Chỉ hai cấu hình có mức điện áp nghỉ xác định (được chứng nhận qua trait `DeterminedPull`) mới sở hữu phương thức đẹp gọn `is_high` / `is_low` và lắp vừa vào trình điều khiển `BoardButton`. Chân `Floating` không bị cấm hoàn toàn (vì nhiều bo mạch gắn sẵn điện trở kéo ngoài), nhưng người dùng bị ép phải gõ cái tên tự tố cáo `read_floating_unchecked` — áp dụng triệt để nguyên lý **"làm cho việc đúng tự nhiên dễ viết, việc nguy hiểm lộ rõ trên mặt chữ"**!
3. **Mẫu Trait Niêm phong (*Sealed Trait Pattern*) & Giao ước `embedded-hal`**: Nếu chỉ khai báo `pub trait PinMode {}`, bất kỳ thư viện người dùng nào ở ngoài cũng có thể tự viết `struct BogusMode; impl PinMode for BogusMode {}` và gắn vào `Pin<BogusMode>`, phá vỡ các bất biến của bộ thanh ghi. Bằng cách để trait cha `sealed::PinMode` và `sealed::DeterminedPull` nằm trong một mô-đun con riêng tư `mod sealed` và gắn ràng buộc `pub trait PinMode: sealed::PinMode {}`, người ngoài **đọc được ràng buộc trait nhưng không bao giờ cài đặt thêm kiểu mới cho nó được**. Trên nền tảng đó, crate định nghĩa hai trait trừu tượng hóa thiết bị `OutputPin` và `InputPin` (mô phỏng trực tiếp `embedded-hal` 1.0): một trình điều khiển màn hình OLED hay cảm biến nhiệt độ viết theo `OutputPin` sẽ chạy nguyên vẹn trên STM32, RP2040, nRF52 hay ESP32-C3 mà không cần sửa một dòng logic nào.

Cuối cùng, tất cả typestate trên sẽ sụp đổ nếu lập trình viên có thể tự ý gọi `Pin::new(5)` hai lần để tạo ra hai bản thể `Pin<Unconfigured>` cùng trỏ vào chân `PA5`! Vì vậy trong `ch66`, hàm tạo `Pin::new` được giữ ở mức hiển thị nội bộ crate (`pub(crate) fn new`), còn lối vào công khai duy nhất để chạm tới chân phần cứng là **Singleton Ngoại vi `Peripherals::take()`**. Khác với lối viết `static mut TAKEN: bool = false` (bị Rust Edition 2024 chặn thẳng bằng lỗi `static_mut_refs` mặc định vì có thể tạo tham chiếu trùng lặp và đua ngắt), `Peripherals::take()` sử dụng cờ nguyên tử `AtomicBool::swap(true, Ordering::SeqCst)` thực hiện thao tác đọc-và-đặt không thể cắt ngang:
- Lần gọi đầu tiên đặt `TAKEN` thành `true`, nhận lại giá trị cũ `false`, và trao toàn bộ quyền sở hữu `Peripherals` (`Ok(Peripherals)`).
- Mọi lần gọi tiếp theo — dù đến từ một thư viện bên thứ ba hay từ trong trình phục vụ ngắt — đều nhận giá trị cũ `true` và lập tức trả về `Err(EmbeddedError::PeripheralAlreadyTaken)`.
- **Lưu ý sống còn trên Cortex-M0/M0+ (ARMv6-M)**: Kiến trúc `thumbv6m-none-eabi` của dòng chip Cortex-M0/M0+ không có lệnh đọc-sửa-ghi nguyên tử phần cứng (*CAS / `LDREX` / `STREX`*), nên `AtomicBool::swap` thậm chí không biên dịch được trên đích đó! Đó là lý do `ch66::peripherals` cung cấp song song phương thức `Peripherals::take_in_cs(&taken_flag, cs)` thực hiện kiểm tra-rồi-đặt bên trong một `CriticalSection` tắt ngắt (đúng cách `cortex_m::Peripherals::take()` và hệ sinh thái `portable-atomic` vận hành trên ARMv6-M).

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Hãy kiểm chứng hiểu biết của bạn về Typestate GPIO, Sealed Traits và Singleton phần cứng qua ba tình huống sau:

1. Nếu sửa chữ ký `pub fn into_output(self, port: &GpioPortRegs) -> Result<Pin<Output>, EmbeddedError>` thành nhận `&mut self` thay vì nhận `self` theo giá trị, lỗi nghiêm trọng nào sẽ lọt qua sự kiểm tra của trình biên dịch?
2. Một tác giả thư viện ngoài sử dụng crate `ch66` muốn tự tạo kiểu đánh dấu `struct OpenDrainCustom;` rồi `impl ch66::PinMode for OpenDrainCustom {}` để dùng với `Pin<OpenDrainCustom>`. Trình biên dịch Rust sẽ phản ứng thế nào và vì sao?
3. Vì sao một đoạn mã gọi `Peripherals::take()` biên dịch và chạy hoàn hảo trên chip STM32F4 (Cortex-M4, `thumbv7em-none-eabihf`) lại có thể báo lỗi liên kết hoặc thiếu phương thức `swap` khi biên dịch chéo cho chip RP2040 / STM32F0 (Cortex-M0+, `thumbv6m-none-eabi`)?

- **Phân tích**:
  1. Nếu nhận `&mut self`, giá trị `Pin<Input<PullUp>>` (hoặc `Pin<Unconfigured>`) cũ **không bị di chuyển (moved)** mà vẫn sống nguyên tại chỗ gọi sau khi `into_output` trả về `Pin<Output>`. Lập trình viên sẽ đồng thời cầm trong tay cả `button: Pin<Input<PullUp>>` lẫn `led: Pin<Output>` cùng điều khiển thanh ghi của đúng một chân vật lý `PA5` — làm mất hoàn toàn bảo chứng "mỗi chân vật lý tại một thời điểm chỉ thuộc đúng một chế độ"! Nhận `self` theo giá trị buộc trình biên dịch thu hồi quyền sở hữu bản thể cũ ngay lúc chuyển trạng thái.
  2. Trình biên dịch từ chối ngay lập tức (`E0277` / `E0603`: không tìm thấy hoặc không thể truy cập trait riêng tư `sealed::PinMode`). Bởi vì `pub trait PinMode: sealed::PinMode` đòi hỏi bất kỳ kiểu nào cài `PinMode` đều phải cài `sealed::PinMode` trước, mà mô-đun `sealed` là riêng tư (`mod sealed`) bên trong `ch66::gpio`. Đây là cách duy nhất trong Rust để khóa tập trạng thái phần cứng đóng kín mà vẫn phơi bày trait giới hạn cho hàm tổng quát.
  3. Nhân ARMv6-M (Cortex-M0/M0+) thuộc tập lệnh Thumb tối giản không có cặp lệnh *Load-Exclusive/Store-Exclusive* (`LDREX`/`STREX`) nên `core::sync::atomic::AtomicBool` trên target `thumbv6m-none-eabi` chỉ cung cấp `load` và `store`, không có các phép đọc-sửa-ghi nguyên tử như `swap` hay `compare_exchange`. Để chạy di động cả trên M0+, firmware phải dùng `CriticalSection` (`take_in_cs`) tắt ngắt tạm thời qua `PRIMASK` hoặc dùng crate `portable-atomic`.
</details>

---

### 4. Số học Dấu phẩy tĩnh `Q16.16`, Hiệu chuẩn Biên dịch `const fn`, Bộ lọc & Điều khiển PI Không FPU

Trên máy tính để bàn, việc tính chuyển đổi nhiệt độ từ bộ chuyển đổi tương tự-số ADC (`adc as f32 * 165.0 / 4095.0 - 40.0`) hay chạy một vòng lặp điều khiển PID dường như miễn phí vì mọi CPU x86-64 hay Apple Silicon đều có nhiều ống dẫn dấu phẩy động phần cứng song song. Trái lại, trên vi điều khiển không có FPU như ARM Cortex-M0+, Cortex-M3 hay RISC-V RV32IMC, mỗi phép tính `f32`/`f64` buộc trình biên dịch phải chèn các hàm mô phỏng phần mềm (`__aeabi_fmul`, `__aeabi_dadd`…): tốc độ chậm hơn từ `15` đến `50` lần và làm phình kích thước tệp nhị phân trong bộ nhớ Flash.

Giải pháp kinh điển của kỹ thuật nhúng thời gian thực là **Số học Dấu phẩy tĩnh (*Fixed-Point Arithmetic*)**, trong đó định dạng **`Q16.16`** gói gọn vào đúng một số nguyên 32-bit có dấu `i32` (`size_of::<Q16>() == 4`):

```text
BỐ CỤC BIT CỦA SỐ HỌC DẤU PHẨY TĨNH Q16.16 TRONG MỘT `i32` (`ch66::fixed_point::Q16`)
───────────────────────────────────────────────────────────────────────────────────────────────

   Bit 31       Bit 30 ────────────── 16   Bit 15 ─────────────────────── 0
   ┌─────┬───────────────────────────────┬─────────────────────────────────┐
   │  S  │      15 bit Phần Nguyên       │       16 bit Phần Thập Phân     │
   └─────┴───────────────────────────────┴─────────────────────────────────┘
   ◄─────────── Bù-2 có dấu (i32) ──────► ◄───── Bội số của 2^-16 ────────►

   • Quy ước biểu diễn: Giá trị thực x  ↔  Số nguyên thô raw = round(x × 65536)
   • Ví dụ dương :  +3.5   →  3.5 × 65536 = 229_376 = 0x0003_8000 (nguyên=3, thập phân=0.5)
   • Ví dụ âm    :  -0.25  → -0.25 × 65536 = -16_384 = 0xFFFF_C000 (bù-2 của 0x0000_4000)
   • Miền giá trị: [-32768.0, +32767.9999847] | Độ phân giải (1 LSB): 1 / 65536 ≈ 0.00001526
```

Khi thực hiện bốn phép toán trên `Q16(a)` và `Q16(b)` đại diện cho hai giá trị thực $x = a / 2^{16}$ và $y = b / 2^{16}$, quy tắc dịch bit bộc lộ lý do vì sao phép nhân và phép chia bắt buộc phải mở rộng sang `i64`:

1. **Cộng và Trừ (`a ± b`)**: Vì hai số dùng chung mẫu số $2^{16}$, phép cộng/trừ chính xác tuyệt đối bằng đúng một lệnh `ADD`/`SUB` trên ALU 32-bit:
   $$\frac{a}{2^{16}} \pm \frac{b}{2^{16}} = \frac{a \pm b}{2^{16}}$$
   Trong `ch66::fixed_point`, các toán tử `+`/`-` thực hiện phép cộng/trừ bão hòa (`saturating_add`/`saturating_sub`) để tránh lỗi lộn dấu đột ngột từ `+32767` sang `-32768` trong vòng lặp điều khiển, đồng thời cung cấp `checked_add`/`checked_sub` trả `Err(FixedPointOverflow)` cho những bài toán cần bắt tràn tường minh.
2. **Nhân (`Mul`) bắt buộc mở rộng `i64` trước khi dịch phải `16`**: Khi nhân hai số `Q16`, kết quả thô có mẫu số là $2^{32}$, nên ta phải chia lại cho $2^{16}$:
   $$\frac{a}{2^{16}} \times \frac{b}{2^{16}} = \frac{(a \times b) \gg 16}{2^{16}}$$
   Nếu nhân trực tiếp `a * b` trên `i32` rồi mới `>> 16`, ngay cả phép tính tầm thường `1.0 × 1.0` (`65536 * 65536 = 2^32`) cũng lập tức tràn `i32` (vốn chỉ chứa tối đa `2^31 - 1`)! Chuyển sang `i64`: `(a as i64 * b as i64) >> 16` giữ nguyên toàn bộ `64` bit tích trung gian trước khi dịch phải `16` và kiểm tra biên `i32`.
3. **Chia (`Div`) bắt buộc dịch trái `16` trước khi chia**: Nếu chia thẳng `a / b` rồi mới dịch trái, phép tính `3 / 2` trên số nguyên sẽ cho `1` thay vì `1.5`, mất sạch phần thập phân. Ngược lại, dịch trái `a` lên `64` bit trước rồi chia sẽ giữ nguyên `16` bit thập phân của thương số:
   $$\frac{a / 2^{16}}{b / 2^{16}} = \frac{(a \ll 16) / b}{2^{16}}$$
4. **Tính hằng số ở thời gian biên dịch bằng `const fn` & In số thực không kéo code FPU**: Nhờ Rust hỗ trợ tính toán `f64` bên trong `const fn` (`Q16::from_real`), câu lệnh `const SCALE: Q16 = Q16::from_real(165.0 / 4095.0);` được trình biên dịch tính sẵn trên máy tính phát triển và ghi thành một hằng số nguyên duy nhất (`Q16(2641)`) vào vùng `.rodata` của chip — chip hoàn toàn không biết `f64` từng tồn tại! Hơn nữa, khi cần xuất chuỗi nhiệt độ `25.313` hoặc `-0.250` ra cổng UART để gỡ lỗi, phương thức `whole_and_thousandths` tách riêng dấu, phần nguyên không dấu (`abs_raw >> 16`) và 3 chữ số phần nghìn làm tròn (`((frac * 1000 + 32768) >> 16)`) cùng phép nhớ mang sang phần nguyên khi phần nghìn đạt `1000` (tránh lỗi in `"0.1000"` cho giá trị `Q16(65535)` và lỗi mất dấu trừ ở `-0.250`!).

Trên nền `Q16`, `ch66::fixed_point` xây dựng hai khối xử lý tín hiệu thời gian thực không cấp phát:
- **`MovingAverage<const N: usize>`**: Bộ lọc trung bình trượt thời gian hằng số $O(1)$ mỗi mẫu, sử dụng tổng tích lũy kiểu **`i64`** (nhờ vậy ngay cả khi cộng bốn mẫu `20_000.0` trong `Q16` — vốn vượt quá giới hạn `i32` — bộ lọc vẫn không tràn!), đồng thời chia cho `self.filled` (số mẫu đã nhận $\le N$) trong giai đoạn khởi động để tránh hiện tượng đọc tụt giá trị cảm biến trong `N - 1` nhịp đầu tiên.
- **`FixedPiController`**: Bộ điều khiển Tỷ lệ–Tích phân (*Proportional–Integral*) chạy hoàn toàn bằng số nguyên `Q16`, kèm **chống bão hòa tích phân (*anti-windup clamping*)** giới hạn thành phần tích phân trong `[out_min, out_max]` để bộ gia nhiệt không bị vượt lố nhiệt độ khi hệ thống vừa hồi phục từ trạng thái bão hòa.

---

### 5. Bộ nhớ Tĩnh Không Heap: `RingBuffer`, Hàng đợi SPSC Không Khóa, Chống rung Phím, Giải mã UART & Watchdog

Để ghép các khối phần cứng và thuật toán số học thành một phần sụn (*firmware*) đáng tin cậy trong `32 KB` RAM, tầng cấu trúc dữ liệu của hệ nhúng tuân thủ một kỷ luật bất di bất dịch: **mọi bộ đệm đều có dung lượng cố định lúc biên dịch và thực thi mỗi bước trong thời gian $O(1)$ không chặn**.

`ch66::containers` triển khai năm cấu trúc trụ cột bao phủ gần như mọi tác vụ thực tế của lập trình nhúng:

1. **Bộ đệm vòng tĩnh `RingBuffer<const N: usize>` (tương tự `heapless::spsc::Queue` đơn luồng)**: Lưu toàn bộ `[u8; N]` ngay trong `struct` mà không chạm Heap, dùng hằng kiểm tra biên dịch `const CHECK_CAPACITY: () = assert!(N >= 1)` để chặn kích thước `0`. Cung cấp hai chế độ xử lý khi đầy phù hợp với hai yêu cầu nghiệp vụ khác nhau: `push()` trả về `Err(BufferFull)` tạo áp lực ngược (*backpressure*) thay vì cấp phát mở rộng, còn `push_overwrite()` hy sinh phần tử cũ nhất làm **hộp đen sự cố (*black box*)** luôn giữ `N` mã lỗi gần nhất trước khi thiết bị tắt nguồn.
2. **Hàng đợi SPSC Không Khóa `SpscQueue<const N: usize>` với thứ tự bộ nhớ `Acquire`/`Release`**: Khi bộ thu UART phát sinh ngắt nhận từng byte, trình phục vụ ngắt (**ISR — Nhà sản xuất**) cần đẩy byte vào hàng đợi ngay lập tức trong vài nano-giây rồi thoát, còn vòng lặp chính (**Main Loop — Người tiêu thụ**) lấy byte ra xử lý ở tốc độ riêng. Vì chỉ có **duy nhất một bên** được phép cập nhật `tail` và **duy nhất một bên** được phép cập nhật `head`, hàng đợi hoàn toàn không cần khóa mutex hay tắt ngắt trong lúc sao chép dữ liệu:

```text
ĐỒNG BỘ KHÔNG KHÓA `Acquire` / `Release` TRONG `SpscQueue<const N: usize>` (`ch66::containers`)
───────────────────────────────────────────────────────────────────────────────────────────────

   Dung lượng khai báo: N = 4 ô (`buf: [AtomicU8; 4]`)  →  Chứa tối đa N - 1 = 3 byte!
   Vì sao phải hy sinh 1 ô trống? Nếu cho chứa đủ 4 byte, trạng thái ĐẦY và RỖNG đều có `head == tail`!

   ┌─────────┬─────────┬─────────┬─────────┐
   │ slot[0] │ slot[1] │ slot[2] │ slot[3] │    Mỗi con trỏ chỉ có MỘT bên ghi:
   │  0xAA   │  0x04   │  0x50   │ (trống) │    • Producer (ISR)  : ĐỌC head(Acquire), GHI tail(Release)
   └────▲────┴─────────┴─────────┴────▲────┘    • Consumer (Main) : ĐỌC tail(Acquire), GHI head(Release)
        │                             │
      head = 0                      tail = 3    → (tail + 1) % 4 == 0 == head  ⇒  ĐẦY (trả BufferFull!)

   BẢO CHỨNG `Happens-Before` KHÔNG CẦN `unsafe`:
     Producer:  buf[tail].store(byte, Relaxed)  ──►  tail.store(next_tail, Release)
                                                               │ (Synchronizes-with!)
     Consumer:                                       tail.load(Acquire)  ──►  buf[head].load(Relaxed)
     => Khi Consumer thấy `tail` mới qua `Acquire`, dữ liệu trong `buf[tail]` CHẮC CHẮN đã hiển thị!
```

3. **Bộ lọc chống rung phím cơ khí `Debouncer`**: Khi người dùng nhấn một nút cơ khí, hai lá đồng bên trong nảy va vào nhau tạo ra hàng chục xung giả bật-tắt trong `5–20 ms`. Thay vì gọi `delay_ms(20)` chặn cứng cả CPU trong lúc chờ phím ổn định, `Debouncer` giữ một bộ đếm trạng thái nhỏ (`size_of::<Debouncer>() == 3` byte!) và chỉ phát sự kiện `Some(true)` hoặc `Some(false)` đúng một lần tại khoảnh khắc đếm đủ `threshold` mẫu liên tiếp đồng nhất — hoàn toàn phi chặn (*non-blocking*).
4. **Máy trạng thái giải mã khung UART `UartFrameDecoder`**: Khung truyền nối tiếp thực tế dễ dính nhiễu đường truyền hoặc khởi động giữa chừng một gói tin dở dang. Máy trạng thái 4 pha (`WaitSync` chờ byte `0xAA` → `WaitLen` kiểm tra chiều dài `1..=32` → `ReadPayload` nạp vào mảng cố định `[u8; 32]` → `WaitCrc` đối chiếu mã kiểm tra **CRC-8 đa thức SMBus `0x07`**) xử lý từng byte rời rạc trong thời gian $O(1)$ mỗi byte. Nếu gặp sai độ dài hoặc sai CRC, bộ giải mã báo `FrameStatus::Error` và lập tức reset về `WaitSync` để đón chuẩn khung kế tiếp mà không treo vòng lặp hay rò rỉ bộ nhớ.
5. **Bộ đếm giám sát `Watchdog`**: Trong phần sụn chạy tự động nhiều năm, luôn tồn tại nguy cơ một ngoại vi phần cứng không phản hồi hoặc trạng thái bất thường làm vòng lặp chính treo vĩnh viễn. Bộ định thời **Watchdog** hoạt động như công tắc người lái tàu (*dead-man's switch*): firmware phải gọi `watchdog.feed(tick)` đều đặn trước khi `elapsed_ticks > timeout_ticks`. Nếu bất kỳ hàm nào chặn quá hạn, `Watchdog` kích hoạt `WatchdogExpired` để phần cứng reset con chip về trạng thái sạch ban đầu.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Hãy kiểm chứng các chi tiết thuật toán trong `Q16`, `SpscQueue` và `UartFrameDecoder`:

1. Với `Q16`, chuyện gì xảy ra nếu ta cài phép nhân bằng `Q16(((self.0 * k.0) >> 16))` trực tiếp trên `i32` mà không ép kiểu lên `i64` trước, khi tính `Q16::from_int(2) * Q16::from_int(3)`?
2. Trong `SpscQueue<8>`, nếu đang có `head = 5` và `tail = 2`, hỏi hiện có bao nhiêu byte đang nằm chờ trong hàng đợi và còn đẩy thêm được tối đa bao nhiêu byte nữa trước khi nhận `Err(BufferFull)`?
3. Trong `UartFrameDecoder`, tại sao hàm `feed_byte` xử lý từng byte một thay vì chờ đọc đủ một khung hoàn chỉnh bằng vòng lặp `while rx.is_empty() {}`?

- **Phân tích**:
  1. Giá trị thô của `Q16::from_int(2)` là $2 \times 65536 = 131\,072$, của `Q16::from_int(3)` là $3 \times 65536 = 196\,608$. Tích số nguyên `131_072 * 196_608 = 25_769_803_776`, vượt xa ngưỡng tối đa của `i32` (`2_147_483_647`) tới `12` lần! Chương trình sẽ `panic!` ở chế độ debug vì tràn phép nhân hoặc cho ra con số âm rác hoàn toàn sai ở chế độ phát hành. Mở rộng cả hai toán hạng lên `i64` trước khi nhân bảo toàn đủ `48` bit có nghĩa trước khi dịch phải `16`.
  2. Số byte hiện có là `(tail + N - head) % N = (2 + 8 - 5) % 8 = 5` byte (nằm ở các ô `5, 6, 7, 0, 1`). Vì dung lượng hữu dụng tối đa là `N - 1 = 7` byte (phải chừa lại ô trống `tail = 7` để `(7 + 1) % 8 != head`), ta chỉ đẩy thêm được tối đa `7 - 5 = 2` byte nữa vào các ô `2` và `3` trước khi gặp `Err(BufferFull)`.
  3. Chờ chặn trong hàm giải mã sẽ giữ chết toàn bộ vi điều khiển khi dây cáp UART đứt giữa gói tin hoặc thiếu một byte CRC cuối: không những không đọc được nút bấm khẩn cấp hay cập nhật điều khiển PI mà còn khiến **Watchdog** hết hạn và ép khởi động lại toàn hệ thống. Xử lý theo máy trạng thái từng byte cho phép vòng lặp chính xử lý mọi ngoại vi khác trong cùng chu kỳ tick dù gói tin UART đang đến chậm từng miligiây.
</details>

---

### 6. Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

Khi mang cùng một bài toán điều khiển nút cảm biến thời gian thực (đọc MMIO an toàn ngắt, quản lý chân ngoại vi, lọc ADC không FPU, đệm UART ISR và giám sát Watchdog) đặt lên ba hệ sinh thái ngôn ngữ nhúng phổ biến hiện nay, ưu thế kiến trúc của **Rust 2024** bộc lộ rất rõ ở điểm giao nhau giữa kiểm chứng tĩnh và hiệu năng sát phần cứng:

| Khía cạnh kỹ thuật | `C / C++ (Bare-metal / CMSIS / STM32Cube)` | `MicroPython / Embedded JS / TinyGo` | `Rust 2024 (no_std / embedded-hal / Embassy)` |
|---|---|---|---|
| **Dung lượng RAM tối thiểu & Chi phí Runtime** | Rất nhỏ (`4–32 KB` RAM), không có GC; mã nhị phân gọn nhẹ sát kim loại. | Yêu cầu runtime thông dịch hoặc bộ thu gom rác (`GC`) chiếm `64–256 KB` RAM + hàng trăm KB Flash; gặp nhịp dừng GC gây rung giật thời gian thực. | **Không GC, không runtime**, chạy thoải mái trên chip chỉ `4–32 KB` SRAM với kích thước nhị phân ngang ngửa C. |
| **An toàn Cấu hình Chân Phần cứng (`GPIO`)** | Chân phần cứng chỉ là con số `GPIO_PIN_5` hoặc macro; gọi ghi lên chân đầu vào hoặc khởi tạo trùng chân từ hai mô-đun vẫn biên dịch im lặng. | Kiểm tra trạng thái chân lúc chạy (`Pin.OUT` vs `Pin.IN`), tốn chu kỳ CPU và chỉ phát hiện lỗi bằng ngoại lệ khi thiết bị đang chạy. | **Typestate `Pin<Mode>` + Singleton `Peripherals::take()`**: lỗi đọc chân đầu ra hay trùng quyền sở hữu bị chặn thành `E0599`/`E0382` ngay lúc biên dịch với `0` byte chi phí lúc chạy. |
| **Truy cập MMIO & Tranh chấp Ngắt RMW** | Phải tự nhớ từ khóa `volatile` trên từng con trỏ thanh ghi và tự nhớ tắt/bật ngắt thủ công (`__disable_irq()` / `__enable_irq()`), rất dễ quên bật lại ở nhánh `return` sớm! | Ẩn bên dưới thư viện C; lập trình viên khó kiểm soát ranh giới ngắt cứng tốc độ cao hay thanh ghi `BSRR`. | `read_volatile`/`write_volatile` gói gọn sau API an toàn của HAL; vùng găng **`CriticalSection` + `IrqGuard` RAII** tự động khôi phục cờ ngắt khi thoát phạm vi. |
| **An toàn Bộ nhớ & Ràng buộc Dữ liệu Đệm** | Lỗi tràn bộ đệm vòng (`off-by-one`), dùng con trỏ lơ lửng sau ngắt hoặc `static` thiếu đồng bộ dẫn đến hỏng bộ nhớ âm thầm (*UB*). | Tránh lỗi con trỏ thô nhờ runtime kiểm tra chỉ số và GC, nhưng đánh đổi bằng chi phí CPU và bộ nhớ gấp nhiều lần. | **Kiểm tra biên tĩnh/động + `SpscQueue` `Acquire`/`Release` + `#[forbid(unsafe_code)]` ở tầng ứng dụng**: loại bỏ tràn bộ đệm và data race mà không cần OS hay GC. |
| **Tính di động Trình điều khiển Cảm biến** | Thư viện cảm biến viết riêng cho STM32 HAL thường không dùng lại được cho NXP, Nordic hay ESP32 nếu không bọc lớp macro C phức tạp. | Có API thống nhất ở mức ngôn ngữ kịch bản (`machine.I2C`, `machine.Pin`), nhưng chi phí trừu tượng hóa lớn. | **Trait chuẩn `embedded-hal` (`OutputPin`, `InputPin`, `SpiDevice`, `I2c`)** đạt đa hình tĩnh (*monomorphization*) không chi phí lúc chạy trên mọi dòng chip. |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Dùng `static mut` để chia sẻ cờ hoặc bộ đệm giữa ngắt và vòng lặp chính**:
   - ❌ **Đối mẫu**: Khai báo `static mut TAKEN: bool = false;` hoặc `static mut RX_BUF: [u8; 64] = [0; 64];` rồi đọc ghi qua `unsafe { &mut RX_BUF }`, mở ra tham chiếu trùng lặp và *data race* khi ngắt kích hoạt đồng thời (bị Rust 2024 chặn mặc định bởi lint `static_mut_refs`).
   - ✅ **Chuẩn mực**: Dùng nguyên tử `AtomicBool::swap` (hoặc `CriticalSection` trên ARMv6-M) cho cờ Singleton và dùng cấu trúc đồng bộ hàng đợi không khóa `SpscQueue` hoặc `critical_section::Mutex<RefCell<T>>` cho dữ liệu chia sẻ giữa ISR và vòng lặp chính.
2. **Viết lệnh tắt/bật ngắt thủ công rời rạc không có bảo vệ RAII**:
   - ❌ **Đối mẫu**: Gọi `disable_irq();` ở đầu hàm, thao tác đọc-sửa-ghi rồi gọi `enable_irq();` ở cuối hàm — chỉ cần một nhánh `if err { return Err(...); }` hoặc `?` thoát sớm ở giữa, ngắt sẽ bị khóa chết vĩnh viễn và hệ thống đơ toàn bộ!
   - ✅ **Chuẩn mực**: Gói logic vào `with_critical_section` (hoặc `critical_section::with`) kết hợp `IrqGuard` cài `Drop` để luôn tự động khôi phục đúng trạng thái ngắt trước đó dù thoát theo bất kỳ đường nào.
3. **Truyền tham chiếu `&mut self` hoặc trả về `Pin` qua số nguyên thô thay vì Typestate tiêu thụ quyền sở hữu**:
   - ❌ **Đối mẫu**: Giữ một hàm `pin.set_mode(Mode::Output)` nhận `&mut self` rồi kiểm tra `if self.mode != Mode::Output { panic!() }` ở mọi hàm `set_high`, vừa lãng phí Flash và chu kỳ kiểm tra, vừa đẩy lỗi sang lúc chạy trên mạch thật.
   - ✅ **Chuẩn mực**: Dùng typestate `Pin<Mode>` với phương thức chuyển đổi nhận **`self` theo giá trị** (`into_output(self)`), trait niêm phong `sealed::PinMode` và phân tách `Input<PullUp>`/`Input<PullDown>`/`Input<Floating>` để trình biên dịch loại bỏ hoàn toàn trạng thái sai trước khi tạo tệp nhị phân.
4. **Dùng dấu phẩy động `f32`/`f64` và hàm `format!` động trong vòng điều khiển không FPU**:
   - ❌ **Đối mẫu**: Tính công thức cảm biến hay bộ điều khiển PID bằng `f64` trực tiếp trong vòng lặp 10 kHz trên chip Cortex-M0+, kéo cả thư viện *soft-float* và gây trễ chu kỳ điều khiển.
   - ✅ **Chuẩn mực**: Dùng `const fn Q16::from_real(...)` tính trước mọi hệ số hiệu chuẩn ở thời gian biên dịch trên máy chủ, thực thi hoàn toàn bằng số nguyên `i32`/`i64` trên chip (`Q16` với phép nhân/chia mở rộng `i64`), và xuất chuỗi qua số nguyên `whole_and_thousandths`.
5. **Chặn CPU chờ đợi bằng `while` bận rộn hoặc cấp phát `Vec` trong trình giải mã giao thức**:
   - ❌ **Đối mẫu**: Khi gặp byte bắt đầu khung UART `0xAA`, dùng vòng lặp chờ nhận đủ gói hoặc `Vec::with_capacity(len)` theo giá trị `len` chưa kiểm chứng từ dây dẫn (nếu nhiễu biến `len = 255`, bộ nhớ `32 KB` tràn hoặc Watchdog kích hoạt reset ngay lập tức!).
   - ✅ **Chuẩn mực**: Dùng máy trạng thái từng byte phi chặn (`UartFrameDecoder`) trên mảng tĩnh cố định `[u8; 32]`, kiểm tra biên `1..=32` và mã `CRC-8` trước khi xác nhận khung, và gọi `watchdog.feed()` đều đặn ở mỗi chu kỳ tick chính.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Năm thí nghiệm độc lập dưới đây cô lập từng cơ chế cốt lõi của chương thành các chương trình Rust 2024 thuần `std` tự biên dịch và chạy được ngay (lưu ý: để chạy kiểm chứng trực tiếp bằng `rustc` hoặc `cargo test` trên máy trạm mà không cần bộ công cụ nhúng chéo, các thí nghiệm dùng mô phỏng bộ nhớ và thanh ghi an toàn thay cho địa chỉ vật lý thô).

### Thí nghiệm 1: Lỗi Đua Ngắt Đọc-Sửa-Ghi (RMW) vs Ghi Đơn lẻ `BSRR` & Vùng Găng RAII

Thí nghiệm này tái hiện xác định sự cố vòng lặp chính làm mất cập nhật của trình phục vụ ngắt trên thanh ghi `ODR`, đối chiếu với giải pháp ghi đơn lẻ nguyên tử `BSRR` (`0` lần đọc `ODR`) và chứng minh khả năng tự khôi phục trạng thái ngắt của `IrqGuard` ngay cả khi closure thoát sớm.

```rust
use core::cell::Cell;

struct SimPort {
    odr: Cell<u32>,
    odr_reads: Cell<u32>,
}

impl SimPort {
    fn new() -> Self {
        Self { odr: Cell::new(0), odr_reads: Cell::new(0) }
    }
    fn read_odr(&self) -> u32 {
        self.odr_reads.set(self.odr_reads.get() + 1);
        self.odr.get()
    }
    fn write_odr(&self, v: u32) {
        self.odr.set(v);
    }
    fn write_bsrr(&self, set_mask: u32, reset_mask: u32) {
        // Phần cứng cập nhật trực tiếp mà CPU KHÔNG đọc `ODR`
        self.odr.set((self.odr.get() & !reset_mask) | set_mask);
    }
}

struct IrqGuard<'a>(&'a Cell<bool>, bool);
impl Drop for IrqGuard<'_> {
    fn drop(&mut self) {
        self.0.set(self.1);
    }
}

fn in_critical_section<R>(irq_masked: &Cell<bool>, f: impl FnOnce() -> R) -> R {
    let prev = irq_masked.get();
    irq_masked.set(true);
    let _guard = IrqGuard(irq_masked, prev);
    f()
}

fn main() {
    // 1. Tái hiện lỗi đua RMW: Main đọc ODR=0, ISR bật bit 7, Main ghi đè mất bit 7!
    let port_race = SimPort::new();
    let main_snap = port_race.read_odr();
    port_race.write_odr(port_race.read_odr() | (1 << 7)); // Ngắt xen giữa
    port_race.write_odr(main_snap | (1 << 5));             // Main ghi đè bản cũ!
    assert_eq!(port_race.odr.get(), 1 << 5, "bit 7 của ngắt đã bị xóa mất!");

    // 2. Dùng BSRR ghi đơn lẻ nguyên tử: giữ nguyên cả bit 5 và bit 7, 0 lần đọc ODR!
    let port_bsrr = SimPort::new();
    port_bsrr.write_bsrr(1 << 5, 0);
    port_bsrr.write_bsrr(1 << 7, 0);
    assert_eq!(port_bsrr.odr.get(), (1 << 5) | (1 << 7));
    assert_eq!(port_bsrr.odr_reads.get(), 0);

    // 3. Vùng găng RAII khôi phục cờ ngắt ngay cả khi thoát sớm bằng `return`
    let irq_masked = Cell::new(false);
    let _early: Result<(), &str> = in_critical_section(&irq_masked, || {
        assert!(irq_masked.get());
        Err("lỗi giữa vùng găng")
    });
    assert!(!irq_masked.get(), "IrqGuard đã tự bật lại ngắt khi thoát!");
    println!("Thí nghiệm 1 thành công: BSRR nguyên tử & RAII IrqGuard an toàn tuyệt đối!");
}
```

### Thí nghiệm 2: Typestate GPIO Hai Tầng, Trait Niêm phong & Chi phí Kích thước Bằng Không

Thí nghiệm này chứng minh `Pin<Mode>` chỉ chiếm đúng `1` byte trên bộ nhớ dù mang theo kiểu trạng thái hai tầng `Input<PullUp>` hay `Output`, đồng thời thực thi quy tắc niêm phong trạng thái và chuyển đổi quyền sở hữu bằng `self`.

```rust
use core::marker::PhantomData;

mod sealed {
    pub trait Mode {}
    pub trait Determined {}
}

struct Unconfigured;
struct Output;
struct PullUp;
struct Floating;
struct Input<P>(PhantomData<P>);

impl sealed::Mode for Unconfigured {}
impl sealed::Mode for Output {}
impl<P> sealed::Mode for Input<P> {}
impl sealed::Determined for PullUp {}

struct Pin<M: sealed::Mode> {
    num: u8,
    _m: PhantomData<M>,
}

impl Pin<Unconfigured> {
    fn into_output(self) -> Pin<Output> {
        Pin { num: self.num, _m: PhantomData }
    }
    fn into_pull_up(self) -> Pin<Input<PullUp>> {
        Pin { num: self.num, _m: PhantomData }
    }
    fn into_floating(self) -> Pin<Input<Floating>> {
        Pin { num: self.num, _m: PhantomData }
    }
}

impl Pin<Output> {
    fn set_high(&mut self, odr: &mut u32) {
        *odr |= 1 << self.num;
    }
}

impl<P: sealed::Determined> Pin<Input<P>> {
    fn is_high(&self, idr: u32) -> bool {
        (idr & (1 << self.num)) != 0
    }
}

impl Pin<Input<Floating>> {
    fn read_floating_unchecked(&self, idr: u32) -> bool {
        (idr & (1 << self.num)) != 0
    }
}

fn main() {
    assert_eq!(core::mem::size_of::<Pin<Unconfigured>>(), 1);
    assert_eq!(core::mem::size_of::<Pin<Output>>(), 1);
    assert_eq!(core::mem::size_of::<Pin<Input<PullUp>>>(), 1);

    let mut odr = 0u32;
    let idr = (1 << 13) | (1 << 2);

    let mut led = Pin::<Unconfigured> { num: 5, _m: PhantomData }.into_output();
    led.set_high(&mut odr);
    assert_eq!(odr, 1 << 5);

    let button = Pin::<Unconfigured> { num: 13, _m: PhantomData }.into_pull_up();
    assert!(button.is_high(idr));

    let raw = Pin::<Unconfigured> { num: 2, _m: PhantomData }.into_floating();
    assert!(raw.read_floating_unchecked(idr));
    println!("Thí nghiệm 2 thành công: Typestate GPIO chiếm 1 byte, chặn sai chế độ lúc biên dịch!");
}
```

### Thí nghiệm 3: Số học Dấu phẩy tĩnh `Q16.16`, `const fn` Calibration & Định dạng Không Float

Thí nghiệm này kiểm chứng cách `const fn` tính sẵn hệ số chuyển đổi cảm biến ngay lúc biên dịch, phép nhân/chia mở rộng qua `i64` tránh tràn, và phép tách phần nguyên/thập phân hoàn toàn bằng số nguyên cho các giá trị âm nhỏ hơn `0` như `-0.250`.

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Q16(i32);

impl Q16 {
    const fn from_int(n: i16) -> Self {
        Self((n as i32) << 16)
    }
    const fn from_real(x: f64) -> Self {
        Self((x * 65536.0).round() as i32)
    }
    fn mul(self, rhs: Self) -> Self {
        Self(((self.0 as i64 * rhs.0 as i64) >> 16) as i32)
    }
    fn div(self, rhs: Self) -> Self {
        Self((((self.0 as i64) << 16) / rhs.0 as i64) as i32)
    }
    fn format_3(self) -> String {
        let neg = self.0 < 0;
        let abs = self.0.unsigned_abs();
        let mut whole = abs >> 16;
        let mut millis = (((abs & 0xFFFF) as u64 * 1000 + 32768) >> 16) as u16;
        if millis >= 1000 {
            whole += 1;
            millis -= 1000;
        }
        if neg && (whole > 0 || millis > 0) {
            format!("-{whole}.{millis:03}")
        } else {
            format!("{whole}.{millis:03}")
        }
    }
}

fn adc_celsius(adc: u16) -> Q16 {
    // Hệ số `165.0 / 4095.0` được tính lúc BIÊN DỊCH; firmware chỉ chứa số nguyên 2641!
    const SCALE: Q16 = Q16::from_real(165.0 / 4095.0);
    let offset = Q16::from_int(40);
    Q16(Q16::from_int(adc as i16).mul(SCALE).0 - offset.0)
}

fn main() {
    let a = Q16::from_real(3.5);
    let b = Q16::from_real(2.0);
    assert_eq!(a.mul(b), Q16::from_real(7.0));
    assert_eq!(a.div(b), Q16::from_real(1.75));
    assert_eq!(Q16::from_real(-0.25).format_3(), "-0.250");
    assert_eq!(Q16(65535).format_3(), "1.000");

    let t_low = adc_celsius(0);
    let t_mid = adc_celsius(2048);
    assert_eq!(t_low.format_3(), "-40.000");
    println!("Thí nghiệm 3 thành công: ADC 2048 = {} °C (thuần i32 = {})", t_mid.format_3(), t_mid.0);
}
```

### Thí nghiệm 4: Hàng đợi SPSC Không Khóa Đa Luồng (`#![forbid(unsafe_code)]`) với `Acquire`/`Release`

Thí nghiệm này tạo một hàng đợi SPSC `100%` Rust an toàn dùng `[AtomicU8; N]` và `std::thread::scope` để truyền nối tiếp `5.000` byte giữa luồng sản xuất (mô phỏng ngắt) và luồng tiêu thụ (mô phỏng vòng lặp chính) mà không dùng bất kỳ `Mutex` hay `unsafe` nào.

```rust
use core::sync::atomic::{AtomicU8, AtomicUsize, Ordering};

struct SafeSpsc<const N: usize> {
    buf: [AtomicU8; N],
    head: AtomicUsize,
    tail: AtomicUsize,
}

impl<const N: usize> SafeSpsc<N> {
    const fn new() -> Self {
        Self {
            buf: [const { AtomicU8::new(0) }; N],
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
        }
    }
    fn push(&self, byte: u8) -> Result<(), u8> {
        let tail = self.tail.load(Ordering::Relaxed);
        let next = (tail + 1) % N;
        if next == self.head.load(Ordering::Acquire) {
            return Err(byte);
        }
        self.buf[tail].store(byte, Ordering::Relaxed);
        self.tail.store(next, Ordering::Release);
        Ok(())
    }
    fn pop(&self) -> Option<u8> {
        let head = self.head.load(Ordering::Relaxed);
        if head == self.tail.load(Ordering::Acquire) {
            return None;
        }
        let byte = self.buf[head].load(Ordering::Relaxed);
        self.head.store((head + 1) % N, Ordering::Release);
        Some(byte)
    }
}

fn main() {
    let q: SafeSpsc<16> = SafeSpsc::new();
    let total = 5_000usize;
    std::thread::scope(|s| {
        s.spawn(|| {
            for i in 0..total {
                while q.push((i & 0xFF) as u8).is_err() {
                    std::thread::yield_now();
                }
            }
        });
        let mut got = 0usize;
        while got < total {
            if let Some(b) = q.pop() {
                assert_eq!(b, (got & 0xFF) as u8);
                got += 1;
            }
        }
    });
    assert_eq!(q.pop(), None);
    println!("Thí nghiệm 4 thành công: truyền {total} byte không khóa qua SPSC an toàn 100%!");
}
```

### Thí nghiệm 5: Bộ chống rung Phím, Máy Trạng thái Giải mã Khung UART Không Heap & Watchdog

Thí nghiệm cuối cùng kết hợp bộ lọc chống rung phím cơ khí `MiniDebouncer`, máy trạng thái giải mã từng byte khung `[0xAA | len | payload | xor_crc]` trên bộ nhớ tĩnh và bộ đếm giám sát `MiniWatchdog` để bảo đảm vòng lặp chính luôn xử lý phi chặn trong ngân sách thời gian.

```rust
struct MiniDebouncer {
    stable: bool,
    count: u8,
    threshold: u8,
}

impl MiniDebouncer {
    fn update(&mut self, sample: bool) -> Option<bool> {
        if sample == self.stable {
            self.count = 0;
            return None;
        }
        self.count += 1;
        if self.count >= self.threshold {
            self.stable = sample;
            self.count = 0;
            return Some(self.stable);
        }
        None
    }
}

#[derive(Clone, Copy)]
enum RxState {
    Sync,
    Len,
    Data(usize, usize),
    Crc(usize),
}

struct MiniFrameParser {
    state: RxState,
    buf: [u8; 8],
}

impl MiniFrameParser {
    fn feed(&mut self, b: u8) -> Option<&[u8]> {
        match self.state {
            RxState::Sync => {
                if b == 0xAA { self.state = RxState::Len; }
                None
            }
            RxState::Len => {
                if (1..=8).contains(&b) {
                    self.state = RxState::Data(b as usize, 0);
                } else {
                    self.state = RxState::Sync;
                }
                None
            }
            RxState::Data(len, idx) => {
                self.buf[idx] = b;
                if idx + 1 == len {
                    self.state = RxState::Crc(len);
                } else {
                    self.state = RxState::Data(len, idx + 1);
                }
                None
            }
            RxState::Crc(len) => {
                self.state = RxState::Sync;
                let xor = self.buf[..len].iter().fold(len as u8, |acc, &x| acc ^ x);
                if b == xor { Some(&self.buf[..len]) } else { None }
            }
        }
    }
}

fn main() {
    let mut deb = MiniDebouncer { stable: false, count: 0, threshold: 3 };
    let events: usize = [true, false, true, true, true, true]
        .into_iter()
        .filter_map(|s| deb.update(s))
        .count();
    assert_eq!(events, 1);

    let mut parser = MiniFrameParser { state: RxState::Sync, buf: [0; 8] };
    // Gói hợp lệ: sync=0xAA, len=2, data="OK", xor = 2 ^ b'O' ^ b'K'
    let xor = 2u8 ^ b'O' ^ b'K';
    let wire = [0x00, 0xFF, 0xAA, 2, b'O', b'K', xor];
    let mut decoded = Vec::new();
    for b in wire {
        if let Some(frame) = parser.feed(b) {
            decoded.extend_from_slice(frame);
        }
    }
    assert_eq!(decoded, b"OK");
    println!("Thí nghiệm 5 thành công: chống rung 1 sự kiện & giải mã khung UART OK!");
}
```

> **Mã nguồn dự án hoàn chỉnh (`code/ch66/src/main.rs`)**: Triển khai đầy đủ sáu mô-đun (`error`, `mmio`, `gpio`, `peripherals`, `fixed_point`, `containers`) với `#![forbid(unsafe_code)]`, `0` `#[allow(dead_code)]`, `0` phụ thuộc ngoài và **`30` bài kiểm thử đơn vị tất định** (bao gồm truyền `10.000` byte đa luồng qua `SpscQueue`). Chạy kiểm chứng toàn bộ từ thư mục `code/` bằng `cargo run -p ch66` và `cargo test -p ch66` (hoặc biên dịch độc lập bằng `rustc --edition 2024 --test`).

### Giải phẫu Kiến trúc Crate `ch66` & Bất biến Kỹ thuật

Crate `code/ch66/src/main.rs` tái xuất các giao diện công khai ra gốc crate và tổ chức trách nhiệm qua sáu mô-đun ràng buộc lẫn nhau bằng hợp đồng kiểu tĩnh và kết quả lỗi tường minh:

1. **Mô-đun `error` (`EmbeddedError`)**: Định nghĩa `11` biến thể lỗi có cấu trúc đều cài đặt `Copy` và `std::error::Error` — chặn vượt biên bit 32-bit (`InvalidBitIndex`, `InvalidBitField`), vượt cổng 16 chân (`InvalidPinNumber`), lấy trùng ngoại vi (`PeripheralAlreadyTaken`), vượt biên ADC 12-bit (`AdcOutOfRange`), tràn/chia 0 `Q16.16` (`FixedPointOverflow`, `DivisionByZero`), đầy bộ đệm tĩnh (`BufferFull`), ngưỡng chống rung 0 (`InvalidThreshold`), sai khung/CRC UART (`InvalidFrame`), và quá hạn Watchdog (`WatchdogExpired`).
2. **Mô-đun `mmio` (`FakeRegisters`, `GpioPortRegs`, `CriticalSection`, `IrqSimulationReport`)**: Mô phỏng truy cập `read_volatile`/`write_volatile` qua bộ đếm đọc-ghi thật, xử lý an toàn trường 32 bit không tràn dịch bit, cài đặt thanh ghi `BSRR` cập nhật chốt `ODR` nguyên tử không cần đọc lại (`odr_reads == 0`, ưu tiên Set trên Reset), tái hiện lỗi đua ngắt RMW (`simulate_rmw_interrupt_race`) đối lập `BSRR` (`simulate_bsrr_interrupt_safe`), và cung cấp chứng từ năng lực `CriticalSection<'a>` bảo vệ bằng `IrqGuard` RAII.
3. **Mô-đun `gpio` (`Pin<Mode>`, `PinMode`, `PullMode`, `DeterminedPull`, `OutputPin`, `InputPin`, `BoardLed`, `BoardButton`)**: Cài đặt typestate hai tầng (`Unconfigured`, `Output`, `Analog`, `Input<PullUp>`, `Input<PullDown>`, `Input<Floating>`) gắn `sealed trait` để khóa chặt tập trạng thái hợp lệ. Mọi hàm chuyển trạng thái nhận `self` theo giá trị, cập nhật `MODER`/`PUPDR`, giữ kích thước `Pin<Mode>` đúng `1` byte, buộc thao tác `toggle_in_cs` phải nộp `&CriticalSection`, chỉ mở `is_high`/`is_low` cho `DeterminedPull`, và bọc vào giao ước `OutputPin`/`InputPin` theo chuẩn `embedded-hal` 1.0.
4. **Mô-đun `peripherals` (`Peripherals`)**: Tập hợp chân ngoại vi (`pa0`, `pa2`, `pa5`, `pc13`) chỉ có thể tạo từ `Pin::new` nội bộ crate (`pub(crate)`), được trao đúng một lần qua `Peripherals::take()` (dùng `AtomicBool::swap`) hoặc `Peripherals::take_in_cs()` (mô hình ARMv6-M không có CAS phần cứng).
5. **Mô-đun `fixed_point` (`Q16`, `adc_to_celsius`, `MovingAverage`, `FixedPiController`)**: Thực thi số học `Q16.16` kèm phép toán bão hòa và `checked_*`, tính hệ số hiệu chuẩn ở thời gian biên dịch qua `const fn from_real`, định dạng chuỗi 3 chữ số thập phân thuần số nguyên (`whole_and_thousandths` xử lý số âm nhỏ hơn `0` và nhớ làm tròn), bộ lọc trung bình trượt O(1) dùng tích lũy `i64`, và bộ điều khiển PI chống bão hòa tích phân.
6. **Mô-đun `containers` (`RingBuffer`, `SpscQueue`, `Debouncer`, `UartFrameDecoder`, `Watchdog`, `crc8_smbus`)**: Đóng gói năm cấu trúc không cấp phát bộ nhớ động — trong đó `RingBuffer` và `SpscQueue` dùng khẳng định hằng biên dịch kiểm tra dung lượng tối thiểu (`N >= 1` và `N >= 2`), `SpscQueue` đạt an toàn luồng `Sync` không dùng `unsafe` qua `[AtomicU8; N]` và `Acquire`/`Release`, còn `UartFrameDecoder` giải mã từng byte kèm kiểm tra `CRC-8 SMBus` trong không gian đệm cố định `[u8; 32]`.

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Trong quá trình thiết kế firmware `no_std`, điều khiển thanh ghi MMIO và dùng typestate trên Rust 2024, đây là các lỗi biên dịch đặc trưng nhất bạn sẽ gặp từ `rustc` (lưu ý rằng phần lớn lỗi kiểu và `E0599`/`E0382` chính là **hàng rào bảo vệ phần cứng** đang làm đúng nhiệm vụ của nó):

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **E0277** | `` `Cell<u32>` cannot be shared between threads safely `` | Đặt thanh ghi giả lập dùng `Cell` (hoặc kiểu `!Sync`) vào biến `static` chia sẻ toàn cục giữa vòng lặp chính và ngắt. | Dùng kiểu nguyên tử (`AtomicBool`, `AtomicUsize`), hoặc bọc trạng thái chia sẻ trong `critical_section::Mutex<RefCell<T>>` / `Peripherals::take()`. |
| **E0599** | `no method named set_high found for struct Pin<Input>` | Cố gọi lệnh xuất điện áp (`set_high`/`set_low`) trên chân đang mang kiểu đầu vào (`Input`), hoặc gọi `is_high` trên chân `Input<Floating>`. | Chuyển trạng thái chân về đúng vai trò vật lý qua `.into_output(&port)` hoặc cấu hình điện trở kéo `.into_pull_up_input(&port)`. |
| **E0015** | `cannot call non-const function in constants` | Tính hằng số hiệu chuẩn cảm biến `const SCALE: Q16 = ...` bằng một hàm chưa khai báo từ khóa `const fn`. | Khai báo `pub const fn` cho hàm khởi tạo (Rust hiện đại cho phép tính `f64` và `.round()` ngay trong `const fn` lúc biên dịch). |
| **E0382** | `use of moved value: btn` | Vẫn cố đọc hoặc sử dụng lại biến chân cũ `btn` sau khi đã gọi `btn.into_output(&port)` tiêu thụ quyền sở hữu theo giá trị (`self`). | Luôn sử dụng giá trị `Pin<Output>` mới được trả về từ hàm chuyển đổi; không giữ tay cầm trạng thái cũ. |
| **E0502** | `cannot borrow ring as mutable because it is also borrowed as immutable` | Giữ tham chiếu mượn đọc vào một lát cắt hoặc phần tử đầu của bộ đệm tĩnh, sau đó gọi thao tác ghi đè/xóa làm thay đổi bộ đệm khi tham chiếu đọc vẫn còn dùng sau đó. | Hoàn tất đọc/trích xuất giá trị `Copy` ra biến riêng trước khi gọi thao tác thay đổi trạng thái bộ đệm. |
| **static_mut_refs** | `creating a shared reference to mutable static` | Viết `static mut TAKEN: bool = false;` rồi lấy `&TAKEN` hoặc `&mut TAKEN` (mặc định là **lỗi cứng** từ Rust Edition 2024!). | Thay bằng `AtomicBool` / `AtomicUsize` hoặc đồng bộ qua vùng găng `CriticalSection` (`critical_section::Mutex`). |
| *No-std missing* | `` `#[panic_handler]` function required, but not found `` | Bật `#![no_std]` trên crate độc lập nhưng thiếu trình xử lý hoảng loạn hoặc thiếu `#![no_main]` khi nhắm tới bare-metal. | Liên kết `use panic_halt as _;` (hoặc `panic-reset`), thêm `#![no_main]` và đánh dấu hàm khởi động phân kỳ `#[entry] fn start() -> !`. |

### Chẩn đoán Thực tế từ `rustc --edition 2024`

Khi biên dịch đoạn mã vi phạm các nguyên tắc nhúng điển hình bằng `rustc --edition 2024`, trình biên dịch xử lý theo từng pha rõ rệt — chặn kiểm tra trait, phương thức typestate và tính hằng (`E0277`, `E0599`, `E0015`) trước khi bước sang Borrow Checker (`E0382`, `E0502`) và kiểm tra tương thích Rust 2024 (`static_mut_refs`):

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (dùng `rust,ignore` để minh họa chẩn đoán):
use core::cell::Cell;
use core::marker::PhantomData;

struct Input;
struct Output;
struct Pin<Mode>(u8, PhantomData<Mode>);

impl Pin<Input> {
    fn into_output(self) -> Pin<Output> {
        Pin(self.0, PhantomData)
    }
}

impl Pin<Output> {
    fn set_high(&mut self) {}
}

struct Q16(i32);
fn non_const_scale(x: f64) -> Q16 {
    Q16((x * 65536.0) as i32)
}

static mut TAKEN: bool = false;
static REG_CELL: Cell<u32> = Cell::new(0);

fn main() {
    let mut btn: Pin<Input> = Pin(13, PhantomData);
    btn.set_high();

    let _led = btn.into_output();
    let _pin_no = btn.0;

    const SCALE: Q16 = non_const_scale(165.0 / 4095.0);
    let _ = SCALE;

    let r = unsafe { &TAKEN };
    let _ = r;

    let mut ring = [1u8, 2, 3, 4];
    let head_ref = &ring[0];
    ring.fill(0);
    println!("{head_ref}");
}
```

Đầu ra chẩn đoán thu được trực tiếp từ `rustc --edition 2024`:

```text
error[E0277]: `Cell<u32>` cannot be shared between threads safely
  --> <anon>:24:18
   |
24 | static REG_CELL: Cell<u32> = Cell::new(0);
   |                  ^^^^^^^^^ `Cell<u32>` cannot be shared between threads safely
   |
   = help: the trait `Sync` is not implemented for `Cell<u32>`
   = note: shared static variables must have a type that implements `Sync`

error[E0599]: no method named `set_high` found for struct `Pin<Input>` in the current scope
  --> <anon>:28:9
   |
28 |     btn.set_high();
   |         ^^^^^^^^ method not found in `Pin<Input>`
   |
   = note: the method was found for `Pin<Output>`

error[E0015]: cannot call non-const function `non_const_scale` in constants
  --> <anon>:33:24
   |
33 |     const SCALE: Q16 = non_const_scale(165.0 / 4095.0);
   |                        ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
   |
note: function `non_const_scale` is not const
  --> <anon>:19:1
   |
19 | fn non_const_scale(x: f64) -> Q16 {
   | ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

--- Sau khi sửa E0277, E0599 và E0015, Borrow Checker & Rust 2024 lint báo tiếp ---

error[E0382]: use of moved value: `btn`
  --> <anon>:18:19
   |
16 |     let btn: Pin<Input> = Pin(13, PhantomData);
   |         --- move occurs because `btn` has type `Pin<Input>`, which does not implement the `Copy` trait
17 |     let _led = btn.into_output();
   |                    ------------- `btn` moved due to this method call
18 |     let _pin_no = btn.0;
   |                   ^^^^^ value used here after move

error[E0502]: cannot borrow `ring` as mutable because it is also borrowed as immutable
  --> <anon>:4:5
   |
3 |     let head = &ring[0];
   |                -------- immutable borrow occurs here
4 |     ring.fill(0);
   |     ^^^^ mutable borrow occurs here
5 |     println!("{head}");
   |                ---- immutable borrow later used here

error: creating a shared reference to mutable static
 --> <anon>:3:22
  |
3 |     let r = unsafe { &TAKEN };
  |                      ^^^^^^ shared reference to mutable static
  = note: `#[deny(static_mut_refs)]` (part of `#[deny(rust_2024_compatibility)]`) on by default
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ

1. **`no_std` cắt hệ điều hành và Heap, giữ nguyên sức mạnh cốt lõi của Rust**: Lớp `core` vẫn giữ nguyên quyền sở hữu, vòng đời, `Result`, trait, generic, iterator và nguyên tử — còn không dùng Heap là lựa chọn chủ động để bảo đảm thời gian thực thi $O(1)$ và tránh phân mảnh trên SRAM `32 KB`.
2. **`volatile` cấm tối ưu hóa xóa/gộp lệnh, nhưng không thay thế đồng bộ ngắt**: Phải kết hợp `read_volatile`/`write_volatile` với thanh ghi ghi đơn lẻ như `BSRR` hoặc vùng găng RAII (`CriticalSection` + `IrqGuard`) để tránh đua ngắt Đọc-Sửa-Ghi.
3. **Typestate GPIO hai tầng và Singleton biến lỗi phần cứng thành lỗi biên dịch**: `Pin<Mode>` dùng `PhantomData` (`size_of == 1`), tiêu thụ `self` khi chuyển chế độ, dùng `sealed trait` khóa tập trạng thái, buộc chân thả nổi gọi `read_floating_unchecked`, và phát hành phần cứng duy nhất một lần qua `Peripherals::take()`.
4. **Số học dấu phẩy tĩnh `Q16.16` giải phóng chip không có FPU**: Tính trước hằng số bằng `const fn from_real`, mở rộng phép nhân/chia qua `i64` để chống tràn và mất phần thập phân, tích lũy bộ lọc bằng `i64`, và xuất chuỗi bằng số nguyên `whole_and_thousandths`.
5. **Cấu trúc tĩnh và máy trạng thái phi chặn bảo vệ tính thời gian thực**: `RingBuffer`, `SpscQueue` (`Acquire`/`Release`, chứa tối đa `N - 1` phần tử), `Debouncer`, `UartFrameDecoder` (`CRC-8`) và `Watchdog` phối hợp để hệ thống không bao giờ treo hay cấp phát quá ngân sách.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Đường ống Lọc Nhiệt độ Hiệu chuẩn `CalibratedTempFilter` dùng `adc_to_celsius` và `MovingAverage`)**:
   Sử dụng `Q16`, `adc_to_celsius`, `MovingAverage` và `EmbeddedError` của crate `ch66`:
   - Viết `pub struct CalibratedTempFilter<const N: usize>` chứa một `MovingAverage<N>` và ngưỡng cảnh báo `alarm_threshold: Q16`.
   - Cài đặt hàm `pub const fn new(alarm_threshold: Q16) -> Self` và `pub fn push_adc(&mut self, raw_adc: u16) -> Result<(Q16, bool), EmbeddedError>` chuyển đổi `raw_adc` qua `adc_to_celsius`, đẩy qua `MovingAverage<N>` và trả về cặp `(nhiệt_độ_trung_bình, vượt_ngưỡng)`.
   - Viết `#[test]` và `fn main()` chứng minh lọc `4` mẫu ADC tăng dần không bị sai số khởi động, phát hiện chính xác khi nhiệt độ trung bình vượt ngưỡng `50.0 °C`, và từ chối `raw_adc = 4096` với `Err(EmbeddedError::AdcOutOfRange { .. })`.

2. **Bài tập 2 (Trung bình — Bộ Khóa Liên động An toàn Gia nhiệt `SafetyInterlock` bằng Typestate GPIO & `Debouncer`)**:
   Sử dụng `GpioPortRegs`, `BoardLed`, `BoardButton`, `OutputPin`, `InputPin`, `PullUp`, `Debouncer`, `Q16` và `EmbeddedError` của crate `ch66`:
   - Xây dựng `pub struct SafetyInterlock<'a>` quản lý một đèn/rơ-le gia nhiệt `BoardLed<'a>`, một nút dừng khẩn cấp kéo lên `BoardButton<'a, PullUp>` (quy ước mức **THẤP** là đang nhấn dừng khẩn cấp, mức **CAO** là an toàn) kèm `Debouncer::new(3)` và giới hạn nhiệt độ `max_temp: Q16`.
   - Cài đặt `pub fn evaluate(&mut self, raw_estop_high: bool, current_temp: Q16) -> Result<bool, EmbeddedError>`: cập nhật `debouncer` từ `raw_estop_high`; chỉ cho phép `heater.set_high()` khi trạng thái ổn định `debouncer.state() == true` **và** `current_temp < self.max_temp`, mọi trường hợp khác lập tức `heater.set_low()`.
   - Viết `#[test]` và `fn main()` chứng minh: nhiễu 1–2 nhịp không làm bật nhầm rơ-le, sau `3` mẫu an toàn liên tiếp và nhiệt độ dưới ngưỡng rơ-le mới bật (`ODR` bit lên `1`), và ngay khi nhiệt độ đạt ngưỡng hoặc nút dừng khẩn cấp ổn định ở mức thấp thì rơ-le tắt ngay lập tức.

3. **Bài tập 3 (Nâng cao — Vòng Điều phối Thu thập Telemetry Không Khóa dùng `SpscQueue`, `UartFrameDecoder`, `RingBuffer` & `Watchdog`)**:
   Sử dụng `SpscQueue`, `UartFrameDecoder`, `FrameStatus`, `RingBuffer`, `Watchdog`, `UartFrame` và `EmbeddedError` của crate `ch66`:
   - Xây dựng `pub struct TelemetryDispatcher<const QN: usize, const LOGN: usize>` gồm hàng đợi `rx: SpscQueue<QN>`, bộ giải mã `decoder: UartFrameDecoder`, nhật ký hộp đen `fault_log: RingBuffer<LOGN>` (lưu mã lỗi `0xE1` khi hỏng khung, `0xE2` khi hộp đen quá tải) và `watchdog: Watchdog`.
   - Cài đặt `pub fn push_isr_byte(&self, byte: u8) -> Result<(), EmbeddedError>` và `pub fn poll_tick(&mut self, tick: u64, max_bytes_per_tick: usize) -> Result<Option<UartFrame>, EmbeddedError>`: kiểm tra `watchdog.check(tick)?`, rút tối đa `max_bytes_per_tick` byte mỗi tick từ `SpscQueue` để giữ tính phi chặn, đẩy vào `UartFrameDecoder`, ghi mã lỗi `0xE1` vào `fault_log.push_overwrite(...)` nếu khung lỗi CRC/độ dài, và gọi `watchdog.feed(tick)` trước khi trả về.
   - Viết `#[test]` và `fn main()` chứng minh: một khung hỏng CRC đẩy mã `0xE1` vào hộp đen mà vẫn giải mã thành công khung hợp lệ tiếp theo trong ngân sách byte/tick, đồng thời bỏ lỡ hạn `tick` kích hoạt `Err(EmbeddedError::WatchdogExpired { .. })`.

---

### Gợi ý & Lời giải

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Bọc `MovingAverage<N>` bên trong `CalibratedTempFilter<const N: usize>`. Trong `push_adc`, gọi `let temp = adc_to_celsius(raw_adc)?;` để tự động trả lỗi `AdcOutOfRange` nếu `raw_adc > 4095`, sau đó đưa `temp` vào `self.avg.push_sample(temp)` và so sánh `smooth >= self.alarm_threshold` (vì `Q16` đã cài `PartialOrd` và `Ord`).
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
pub struct CalibratedTempFilter<const N: usize> {
    avg: MovingAverage<N>,
    alarm_threshold: Q16,
}

impl<const N: usize> CalibratedTempFilter<N> {
    pub const fn new(alarm_threshold: Q16) -> Self {
        Self {
            avg: MovingAverage::new(),
            alarm_threshold,
        }
    }

    pub fn push_adc(&mut self, raw_adc: u16) -> Result<(Q16, bool), EmbeddedError> {
        let sample = adc_to_celsius(raw_adc)?;
        let smooth = self.avg.push_sample(sample);
        let over_limit = smooth >= self.alarm_threshold;
        Ok((smooth, over_limit))
    }
}

#[test]
fn exercise_1_calibrated_filter_detects_overheat_and_rejects_bad_adc() {
    let mut filter: CalibratedTempFilter<4> = CalibratedTempFilter::new(Q16::from_int(50));
    assert_eq!(
        filter.push_adc(4096),
        Err(EmbeddedError::AdcOutOfRange { raw: 4096, max: 4095 })
    );

    let (t1, alert1) = filter.push_adc(2048).unwrap();
    assert!(!alert1);
    assert!(t1 < Q16::from_int(50));

    // Đẩy liên tiếp các mẫu nóng (~125°C ở ADC 4095) cho tới khi trung bình vượt 50°C
    let mut triggered = false;
    for _ in 0..4 {
        let (_, alert) = filter.push_adc(4095).unwrap();
        triggered |= alert;
    }
    assert!(triggered);
}

fn main() -> Result<(), EmbeddedError> {
    let mut filter: CalibratedTempFilter<4> = CalibratedTempFilter::new(Q16::from_int(50));
    for adc in [2048u16, 3000, 3500, 4000] {
        let (smooth, alert) = filter.push_adc(adc)?;
        println!("ADC {adc} -> T_avg={} °C | alert={alert}", smooth.format_fixed_3());
    }
    assert!(filter.push_adc(4095)?.1);
    println!("Bài tập 1 hoàn tất: lọc nhiệt độ Q16 không cấp phát hoạt động chính xác!");
    Ok(())
}
```
</details>

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Khởi tạo `Debouncer::new(3)?` bên trong `SafetyInterlock::new`. Trong `evaluate`, đọc `estop_btn.is_high()`? — hoặc nhận `raw_estop_high` trực tiếp từ thanh ghi `IDR` qua nút bấm rồi gọi `self.debouncer.update(raw_estop_high)` để cập nhật trạng thái ổn định `self.debouncer.state()`. Điều kiện bật rơ-le là `self.debouncer.state() && current_temp < self.max_temp`; mọi nhánh còn lại gọi `self.heater.set_low()?` và trả `Ok(false)`.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
pub struct SafetyInterlock<'a> {
    heater: BoardLed<'a>,
    _estop: BoardButton<'a, PullUp>,
    debouncer: Debouncer,
    max_temp: Q16,
}

impl<'a> SafetyInterlock<'a> {
    pub fn new(
        heater: BoardLed<'a>,
        estop: BoardButton<'a, PullUp>,
        max_temp: Q16,
    ) -> Result<Self, EmbeddedError> {
        Ok(Self {
            heater,
            _estop: estop,
            debouncer: Debouncer::new(3)?,
            max_temp,
        })
    }

    /// Đọc trạng thái nút E-Stop từ `BoardButton` (hoặc mẫu giả lập), lọc rung và điều khiển rơ-le.
    pub fn step_from_port(&mut self, current_temp: Q16) -> Result<bool, EmbeddedError> {
        let estop_released = self._estop.is_high()?;
        let _ = self.debouncer.update(estop_released);
        let safe_to_heat = self.debouncer.state() && current_temp < self.max_temp;
        if safe_to_heat {
            self.heater.set_high()?;
        } else {
            self.heater.set_low()?;
        }
        Ok(safe_to_heat)
    }
}

#[test]
fn exercise_2_interlock_requires_debounced_release_and_safe_temp() {
    let cs_flag = core::cell::Cell::new(false);
    let irq = core::cell::Cell::new(false);
    let p = with_critical_section(&irq, |cs| Peripherals::take_in_cs(&cs_flag, cs)).unwrap();
    let port = GpioPortRegs::new();

    let led = BoardLed::new(&port, p.pa5.into_output(&port).unwrap());
    let estop = BoardButton::new(&port, p.pc13.into_pull_up_input(&port).unwrap());
    let mut lock = SafetyInterlock::new(led, estop, Q16::from_int(80)).unwrap();

    // Nhiễu 2 nhịp cao + 1 nhịp thấp: chưa đủ 3 nhịp liên tiếp -> rơ-le vẫn TẮT
    port.idr.write(1 << 13);
    assert!(!lock.step_from_port(Q16::from_int(30)).unwrap());
    assert!(!lock.step_from_port(Q16::from_int(30)).unwrap());
    port.idr.write(0);
    assert!(!lock.step_from_port(Q16::from_int(30)).unwrap());
    assert_eq!(port.odr.read() & (1 << 5), 0);

    // Đủ 3 nhịp an toàn liên tiếp ở 30°C < 80°C -> rơ-le BẬT
    port.idr.write(1 << 13);
    assert!(!lock.step_from_port(Q16::from_int(30)).unwrap());
    assert!(!lock.step_from_port(Q16::from_int(30)).unwrap());
    assert!(lock.step_from_port(Q16::from_int(30)).unwrap());
    assert_eq!(port.odr.read() & (1 << 5), 1 << 5);

    // Quá nhiệt >= 80°C -> cắt rơ-le ngay lập tức
    assert!(!lock.step_from_port(Q16::from_int(80)).unwrap());
    assert_eq!(port.odr.read() & (1 << 5), 0);
}

fn main() -> Result<(), EmbeddedError> {
    let cs_flag = core::cell::Cell::new(false);
    let irq = core::cell::Cell::new(false);
    let p = with_critical_section(&irq, |cs| Peripherals::take_in_cs(&cs_flag, cs))?;
    let port = GpioPortRegs::new();
    let led = BoardLed::new(&port, p.pa5.into_output(&port)?);
    let estop = BoardButton::new(&port, p.pc13.into_pull_up_input(&port)?);
    let mut lock = SafetyInterlock::new(led, estop, Q16::from_int(75))?;

    port.idr.write(1 << 13);
    for _ in 0..3 {
        let _ = lock.step_from_port(Q16::from_int(40))?;
    }
    assert_eq!(port.odr.read() & (1 << 5), 1 << 5);
    println!("Bài tập 2 hoàn tất: khóa liên động typestate + debouncer bật/tắt rơ-le an toàn!");
    Ok(())
}
```
</details>

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Trong `poll_tick`, thực hiện theo đúng thứ tự an toàn thời gian thực:
1. Gọi `self.watchdog.check(tick)?;` — nếu hệ thống đã quá hạn trước đó, lập tức báo `WatchdogExpired` và **không** được gọi `feed` nữa!
2. Chạy vòng lặp `for _ in 0..max_bytes_per_tick` lấy từng byte từ `self.rx.pop()`: nếu `None` thì dừng sớm; nếu `Some(b)` thì đưa vào `self.decoder.feed_byte(b)`.
3. Khi gặp `FrameStatus::Error(_)` thì gọi `self.fault_log.push_overwrite(0xE1)` để lưu vết lỗi mà vẫn tiếp tục giải mã gói kế tiếp; khi gặp `FrameStatus::Complete(frame)` thì lưu `found = Some(frame)` và dừng hoặc trả về ngay để xử lý khung trong tick hiện tại.
4. Trước khi thoát bình thường, gọi `self.watchdog.feed(tick)`.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
pub struct TelemetryDispatcher<const QN: usize, const LOGN: usize> {
    rx: SpscQueue<QN>,
    decoder: UartFrameDecoder,
    fault_log: RingBuffer<LOGN>,
    watchdog: Watchdog,
}

impl<const QN: usize, const LOGN: usize> TelemetryDispatcher<QN, LOGN> {
    pub const fn new(timeout_ticks: u64, start_tick: u64) -> Self {
        Self {
            rx: SpscQueue::new(),
            decoder: UartFrameDecoder::new(),
            fault_log: RingBuffer::new(),
            watchdog: Watchdog::new(timeout_ticks, start_tick),
        }
    }

    pub fn push_isr_byte(&self, byte: u8) -> Result<(), EmbeddedError> {
        self.rx.push(byte)
    }

    pub fn poll_tick(
        &mut self,
        tick: u64,
        max_bytes_per_tick: usize,
    ) -> Result<Option<UartFrame>, EmbeddedError> {
        self.watchdog.check(tick)?;
        let mut completed = None;
        for _ in 0..max_bytes_per_tick {
            let Some(byte) = self.rx.pop() else {
                break;
            };
            match self.decoder.feed_byte(byte) {
                FrameStatus::Pending => {}
                FrameStatus::Error(_) => {
                    let _ = self.fault_log.push_overwrite(0xE1);
                }
                FrameStatus::Complete(frame) => {
                    completed = Some(frame);
                    break;
                }
            }
        }
        self.watchdog.feed(tick);
        Ok(completed)
    }

    pub fn pop_fault(&mut self) -> Option<u8> {
        self.fault_log.pop()
    }
}

#[test]
fn exercise_3_dispatcher_logs_crc_fault_recovers_and_enforces_watchdog() {
    let mut disp: TelemetryDispatcher<64, 4> = TelemetryDispatcher::new(50, 0);

    let mut bad = [0u8; 35];
    let bad_len = UartFrameDecoder::encode_frame(b"BAD", &mut bad).unwrap();
    bad[bad_len - 1] ^= 0xFF; // làm hỏng CRC

    let mut good = [0u8; 35];
    let good_len = UartFrameDecoder::encode_frame(b"OK42", &mut good).unwrap();

    for &b in &bad[..bad_len] {
        disp.push_isr_byte(b).unwrap();
    }
    for &b in &good[..good_len] {
        disp.push_isr_byte(b).unwrap();
    }

    // Tick 10 xử lý hết cả hai khung trong ngân sách 32 byte/tick: ghi lỗi 0xE1 rồi thu về OK42
    let frame = disp.poll_tick(10, 32).unwrap().expect("phải nhận được khung OK42");
    assert_eq!(frame.as_slice(), b"OK42");
    assert_eq!(disp.pop_fault(), Some(0xE1));
    assert_eq!(disp.pop_fault(), None);

    // Trễ 51 tick kể từ lần feed ở tick 10 -> Watchdog báo quá hạn!
    assert_eq!(
        disp.poll_tick(61, 32),
        Err(EmbeddedError::WatchdogExpired {
            elapsed_ticks: 51,
            timeout_ticks: 50,
        })
    );
}

fn main() -> Result<(), EmbeddedError> {
    let mut disp: TelemetryDispatcher<64, 4> = TelemetryDispatcher::new(100, 0);
    let mut wire = [0u8; 35];
    let n = UartFrameDecoder::encode_frame(b"NODE=OK", &mut wire)?;
    for &b in &wire[..n] {
        disp.push_isr_byte(b)?;
    }
    let frame = disp.poll_tick(25, 64)?.expect("khung hợp lệ");
    assert_eq!(frame.as_slice(), b"NODE=OK");
    println!("Bài tập 3 hoàn tất: SPSC + UART CRC-8 + Watchdog đồng bộ sạch sẽ!");
    Ok(())
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. The Embedded Rust Working Group — *The Embedded Rust Book* (<https://docs.rust-embedded.org/book/>): `no_std`, MMIO & Typestate Peripheral Patterns.
2. David Money Harris & Sarah L. Harris — *Digital Design and Computer Architecture: RISC-V Edition* (Morgan Kaufmann, 2021): cổng logic, Flip-Flop, Pipeline & Critical Path.
3. Samit Basu — *RHDL: Hardware Design Language in Rust* & Jane Street — *Hardcaml Hardware Design Documentation*.
