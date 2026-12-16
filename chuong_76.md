# Chương 76: Phục dựng phiên giao dịch — Ghi phiên, Đồng hồ ảo & Phát lại (Session Capture & Replay)

## Giới thiệu & Mục tiêu học tập

Trong thế giới phát triển phần mềm truyền thống, khi một dịch vụ web ([Chương 61](./chuong_61.md)) gặp lỗi, kỹ sư mở nhật ký văn bản (*log*), đọc vài dòng dấu vết ngăn xếp (*stack trace*) và tái hiện lỗi bằng một yêu cầu HTTP đơn lẻ. Nhưng trong hệ thống giao dịch tần suất cao (**HFT** — *High-Frequency Trading*) và khớp lệnh thời gian thực, câu hỏi tối quan trọng sau mỗi phiên giao dịch lại khó hơn gấp bội: **nếu ta chỉnh lại độ lệch báo giá đi 1 tick hoặc giảm độ trễ mạng đi 10 µs trên đúng dòng dữ liệu chiều hôm qua, chiến lược sẽ khớp được thêm bao nhiêu lệnh, tồn kho cao nhất chạm ngưỡng nào, và vì sao một lệnh mua bất ngờ bị kẹt lại lúc 14:15:03.004128901?**

Mọi bộ kiểm thử ngược (*backtest*) chạy trên dữ liệu nến (**OHLCV** — Mở/Cao/Thấp/Đóng/Khối lượng theo phút hoặc theo ngày) đều là **một lời nói dối lịch sự**. Một cây nến `1 phút` gộp hàng chục nghìn sự kiện vi cấu trúc thành đúng năm con số, qua đó xóa sạch năm sự thật sống còn của thị trường:

1. **Ảo tưởng Khớp lệnh Không Xếp hàng (*Zero-Queue Fill Illusion*)**: Khi cây nến có giá thấp nhất bằng `84.00`, một mô hình nến ngây thơ mặc định rằng lệnh mua chờ ở `84.00` của bạn đã được khớp trọn vẹn. Thực tế theo cơ chế ưu tiên **giá–thời gian** ([Chương 75](./chuong_75.md)), có thể chỉ có đúng `100` cổ phiếu giao dịch tại `84.00` trong khi đứng trước bạn là hàng đợi `2.500` cổ phiếu của đối thủ nhanh hơn. Bạn đứng nhìn thị trường quay đầu đi lên mà không khớp nổi một cổ phiếu — trừ phi giá sập xuyên qua `84.00`, lúc đó bạn bị khớp trọn vẹn đúng vào kèo thua (*adverse selection*).
2. **Dạng Nhìn Trộm Tương Lai Tinh Vi Nhất — Giả Định Độ Trễ Bằng Không**: Mọi nhà nghiên cứu định lượng đều biết nguyên tắc sơ đẳng là không được dùng giá tương lai để quyết định ở hiện tại. Thế nhưng rất nhiều bộ kiểm định vẫn phạm lỗi nhìn trộm tương lai ở quy mô microsecond: tại thời điểm $t$, chiến lược đọc thấy giá tốt trên sổ lệnh và gửi ngay lệnh khớp ở đúng mức giá đó tại đúng thời điểm $t$. Trong vật lý truyền tin thật, từ lúc sở giao dịch phát gói tin multicast ([Chương 75](./chuong_75.md)) tới lúc card mạng máy chủ bạn nhận được mất khoảng `5–10 µs` (`in_nanos`), chiến lược tính toán mất thêm vài microsecond ([Chương 74](./chuong_74.md)), và lệnh gửi ngược trở lại phải bay thêm `8–50 µs` (`out_nanos`) qua cáp quang và bộ chuyển mạch trước khi chạm động cơ khớp lệnh. Suốt quãng thời gian bay (*flight time*) đó, sổ lệnh thị trường tiếp tục biến động — báo giá bạn nhắm tới có thể đã bị người khác ăn mất trước khi gói tin của bạn kịp cập bến!
3. **Bẫy Bất Định Phá Hủy Khả Năng Gỡ Lỗi (*Non-Deterministic Replay*)**: Khi một chiến lược trên sản xuất bất ngờ vượt trần vị thế trong `300 ms` hỗn loạn của thị trường, đội kỹ thuật phải mang bản ghi hộp đen phiên giao dịch về phòng thí nghiệm để chạy lại từng nanosecond. Nếu động cơ phát lại vô tình gọi đồng hồ hệ thống (`Instant::now()`), phụ thuộc vào tốc độ lập lịch luồng của hệ điều hành ([Chương 64](./chuong_64.md)), sinh số ngẫu nhiên không hạt giống cố định, hoặc duyệt qua bảng băm `HashMap` vốn sử dụng hạt giống ngẫu nhiên `RandomState` chống tấn công HashDoS trong Rust, thì **cùng một tệp ghi phiên chạy hai lần sẽ cho ra hai kết quả khác nhau**. Một lỗi chết người xảy ra lúc chạy thật bỗng biến mất hoàn toàn khi gỡ lỗi — hiện tượng *Heisenbug* khiến kỹ sư hoàn toàn bất lực.
4. **Bài toán Kinh tế của Thời gian Chờ Tường (*Wall-Clock Bottleneck*)**: Một phiên giao dịch chứng khoán chuẩn kéo dài `6,5` giờ (`23.400` giây), với những thị trường phái sinh hoạt động liên tục `23` giờ mỗi ngày. Nếu bộ phát lại bắt CPU ngồi ngủ (`std::thread::sleep`) đúng theo khoảng cách thời gian thật giữa các bản tin, thì một vòng quét `1.000` tổ hợp tham số trên một ngày dữ liệu sẽ ngốn trọn `270 ngày` liên tục! Muốn tối ưu chiến lược nhanh, hệ thống bắt buộc phải **tách rời hoàn toàn đồng hồ ảo (`VirtualClock`) khỏi đồng hồ tường** để tua nhanh vô hạn (`AsFastAsPossible`) mà vẫn giữ kết quả khớp lệnh giống hệt từng bit như khi chạy ở tốc độ `1×` thời gian thực.

**Đây là chương đúc kết nhiều bài học xương máu nhất trong toàn bộ phần HFT.** Trong quá trình xây dựng crate [code/ch76/src/main.rs](./code/ch76/src/main.rs) thuần `std` (`#![forbid(unsafe_code)]`, `0` phụ thuộc ngoài), nhóm thiết kế đã đối mặt và xử lý **năm lỗi thật kinh điển** — từ bỏ sót bản tin hủy lệnh gây chéo sổ vĩnh viễn, hủy theo mã ngẫu nhiên để lại thanh khoản ma, dùng `HashMap` làm sập tính tất định ngay trong chương dạy về tính tất định, đến nhà tạo lập thị trường chỉ kiểm tra vị thế đã khớp làm bùng nổ tồn kho gấp `18,6×` trần rủi ro, và bộ sinh dữ liệu tự tạo ra sổ chéo ở gần `89%` sự kiện. Thay vì che giấu các lỗi này, Chương 76 biến từng lỗi thành một bất biến có kiểm thử tự động canh gác.

Kiến thức chương này nối trực tiếp từ biểu diễn nhị phân Big-Endian và tràn số học ở [Chương 03](./chuong_03.md), mô hình Stack/Heap và lát cắt bộ nhớ ở [Chương 05](./chuong_05.md)–[Chương 08](./chuong_08.md), kiểu liệt kê và đối chiếu mẫu vét cạn ở [Chương 10](./chuong_10.md), xử lý lỗi tường minh không panic qua `Result` ở [Chương 11](./chuong_11.md), đóng gói hành vi bằng `trait` và đa hình động `&mut dyn` ở [Chương 12](./chuong_12.md)–[Chương 13](./chuong_13.md), cấu trúc đại số Monoid ở [Chương 18](./chuong_18.md), tính tất định của `BTreeMap` so với `HashMap` ở [Chương 29](./chuong_29.md)–[Chương 30](./chuong_30.md), kiểm thử bất biến tất định ở [Chương 55](./chuong_55.md), ngân sách độ trễ HFT ở [Chương 74](./chuong_74.md), và đường ống dữ liệu nhị phân kèm sổ lệnh L2/L3 ở [Chương 75](./chuong_75.md). Sau chương này, bạn bước thẳng sang tầng cổng rủi ro trước lệnh và định cỡ vị thế ở [Chương 77](./chuong_77.md), thị trường phi tập trung ở [Chương 78](./chuong_78.md), tăng tốc FPGA ở [Chương 79](./chuong_79.md), và hệ sinh thái HFT tích hợp ở [Chương 85](./chuong_85.md) (mọi thuật ngữ Việt–Anh tra cứu tại [Bảng thuật ngữ](./GLOSSARY.md)).

Mục tiêu học tập của chương này:
- Thiết kế định dạng ghi phiên nhị phân có tiền tố độ dài và phục hồi an toàn khi tệp bị cắt cụt.
- Tách rời đồng hồ ảo khỏi đồng hồ hệ thống để bảo đảm tái lập tuyệt đối khi tua nhanh phát lại.
- Mô hình hóa độ trễ khứ hồi tất định và thời điểm chốt vị trí hàng đợi tại sàn giao dịch.
- Loại bỏ bất định từ HashMap bằng BTreeMap khi theo dõi lệnh thị trường và phân bổ khối lượng khớp.
- Phân tích năm lỗi thực chiến gây chéo sổ lệnh và bùng nổ tồn kho trong mô phỏng tạo lập thị trường.
- Kiểm soát rủi ro phơi bày toàn phần bằng cách cộng gộp vị thế đã khớp với khối lượng đang treo.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Trước khi mổ xẻ từng byte trong khung nhị phân hay từng nhánh khớp lệnh bên trong `Replayer::run`, hãy gắn cả năm cơ chế cốt lõi của phục dựng phiên vào năm hình ảnh đời thực để thấy vì sao mọi chi tiết kỹ thuật trong chương này đều bắt nguồn từ một đòi hỏi vật lý hiển nhiên:

```text
┌────────────────────────────────────────────────────────────────────────────────────────────────┐
│     HÌNH TƯỢNG HÓA: HỘP ĐEN · BẢNG TỶ SỐ SÂN VẬN ĐỘNG · BƯU ĐIỆN TRỄ CHUYẾN · SỔ THỦ QUỸ       │
├────────────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                                │
│  [1] GHI PHIÊN (`SessionRecorder`) = HỘP ĐEN MÁY BAY KHÔNG CẦN HIỂU NỘI DUNG TỪNG CẢM BIẾN     │
│      Luồng byte thô:  [4B độ dài = 30][8B ts_ns][22B thân] [4B độ dài = 17][8B ts_ns][9B] ...  │
│      • Nhờ tiền tố độ dài 4 byte đứng đầu mỗi khung, đầu đọc không cần hiểu định dạng thân     │
│        vẫn nhảy bước chính xác sang khung kế tiếp (`i += 4 + length`).                         │
│      • Nếu máy chủ mất điện làm ghi dở 3 byte cuối cùng: đầu đọc lịch sự trả về                │
│        `Err(ReadError::TruncatedFrame)` chứ KHÔNG làm sập cả phòng phân tích tai nạn!          │
│                                                                                                │
│  [2] ĐỒNG HỒ ẢO (`VirtualClock`) vs ĐỒNG HỒ TƯỜNG (`ReplaySpeed`)                              │
│      • Bạn xem lại băng ghi hình một trận bóng đá dài 90 phút với tốc độ tua nhanh ×10:        │
│        - Bảng tỷ số TRÊN MÀN ẢNH vẫn chỉ phút `45:00` lúc nghỉ giải lao (Thời gian ảo = 90p).  │
│        - Đồng hồ ĐEO TAY CỦA BẠN chỉ mới trôi qua `9` phút (Thời gian tường = 9p).             │
│      • Cầu thủ trên sân (Chiến lược) TUYỆT ĐỐI CẤM nhìn ra ngoài sân hỏi giờ đồng hồ đeo tay   │
│        của khán giả (`Instant::now()`). Họ chỉ được phép đọc bảng tỷ số `&VirtualClock`!       │
│                                                                                                │
│  [3] ĐỘ TRỄ & HÀNG ĐỢI (`LatencyModel` + `queue_ahead`) = GỬI THƯ QUA BƯU ĐIỆN                 │
│      • 09:00:00.000: Bạn đọc báo thấy bánh mì giảm giá, lập tức viết đơn đặt mua (`t_decide`). │
│      • 09:00:00.013: Bưu tá mới giao phong bì tới quầy bánh (`arrives_at_venue_nanos`).        │
│      • Vị trí xếp hàng của bạn (`queue_ahead`) được CHỐT lúc bưu tá đặt thư lên quầy, KHÔNG    │
│        phải lúc bạn ngồi ở nhà ký tên — bởi vì trong `13 µs` đó đã có 400 người khác đứng vào! │
│                                                                                                │
│  [4] PHƠI BÀY TỒN KHO (`ManagedMaker`) = KÝ SÉC CHỜ THANH TOÁN ĐỀU LÀ NỢ TIỀM TÀNG             │
│      • Tài khoản ngân hàng đang có `0` đồng (`pos.quantity == 0`).                             │
│      • Bạn viết 10 tờ séc cam kết mua mỗi tờ 100 đồng gửi đi (`resting_bid = 1.000`).          │
│      • Chỉ nhìn số dư hiện tại `0` để viết tiếp tờ thứ 11 là tự sát: khi cả 10 tờ cùng được    │
│        người bán đem đi rút tiền một lúc, tài khoản lập tức vọt nợ lên `-1.000` (vượt trần!).  │
│                                                                                                │
│  [5] TÍNH TẤT ĐỊNH (`BTreeMap` vs `HashMap`) = TỦ HỒ SƠ ĐÁNH SỐ THỨ TỰ vs RỔ BỐC THĂM MÙ       │
│      • `HashMap` trong Rust xáo hạt giống băm mỗi lần chạy → thứ tự rút lệnh khác nhau → hỏng  │
│        tái lập! `BTreeMap` luôn giữ khóa tăng dần cố định → chạy lại 1.000 lần ra 1 kết quả.   │
└────────────────────────────────────────────────────────────────────────────────────────────────┘
```

Sợi chỉ đỏ nối liền cả năm hình tượng trên rất rõ ràng: **bộ phát lại không phải là một trình duyệt đồ họa chiếu lại quá khứ cho vui mắt; nó là một cỗ máy toán học thuần túy (`pure function`) biến một lát cắt bất biến `&[RecordedFrame]` thành một kết quả `ReplayResult` tái lập tuyệt đối từng bit**. Bất kỳ rò rỉ nào từ thế giới bên ngoài — đồng hồ tường, bộ sinh số ngẫu nhiên chưa gieo hạt, thứ tự băm ngẫu nhiên của bảng băm, hay giả định lệnh không mất thời gian bay — đều phá vỡ tính chân thực hoặc tính tái lập của phòng thí nghiệm này.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Định dạng Ghi Phiên Nhị phân (`SessionRecorder`), Tiền tố Độ dài & Phòng thủ Cắt cụt

Nhiệm vụ đầu tiên của hệ thống phục dựng phiên là **ghi lại dòng sự kiện thị trường với chi phí cực nhỏ trên đường nóng và đọc lại an toàn tuyệt đối ngoài đường nóng**. Tại sao chúng ta không dùng định dạng văn bản như CSV hoặc JSON Lines để ghi nhật ký thị trường? Trong một phiên giao dịch sôi động trên thị trường cổ phiếu hoặc phái sinh lớn, lượng sự kiện thị trường hoàn toàn có thể đạt mức `10` đến `50 triệu` thông điệp mỗi ngày. Nếu lưu mỗi sự kiện dưới dạng một dòng JSON dài khoảng `120–160` byte, tổng dung lượng một ngày vọt lên `6–8 GB` chỉ cho một mã hoặc một nhóm mã hẹp, tiêu tốn băng thông đĩa gấp `4–5×` lúc ghi và ép bộ phát lại phải phân tích hàng trăm triệu dấu ngoặc nhọn cùng chuỗi số thập phân mỗi khi chạy lại nghiên cứu.

Giải pháp chuẩn mực trong hạ tầng ghi phiên HFT (tương đồng với các định dạng như **PCAP**, **SBE** hay nhật ký nhị phân nội bộ tại các quỹ định lượng) là **đóng khung có tiền tố độ dài theo thứ tự byte Big-Endian (*length-prefixed framing*)**:

| Thành phần khung | Kích thước | Thứ tự byte | Vai trò kỹ thuật & Bất biến |
|---|---|---|---|
| **Tiền tố độ dài (`length`)** | `4` byte (`u32`) | Big-Endian | Bằng `8 + body.len()`. Cho phép trình đọc bỏ qua cả khung mà không cần giải mã thân nếu chưa hỗ trợ mã sự kiện mới. |
| **Dấu thời gian (`timestamp_nanos`)** | `8` byte (`u64`) | Big-Endian | Số nano-giây đơn điệu từ mốc đầu phiên. Tuyệt đối **không** dùng chuỗi ngày lịch (`ISO-8601`) để tránh bẫy múi giờ, giờ mùa hè (DST) và giây nhuận (*leap second*). |
| **Thân sự kiện (`body`)** | `9`–`22` byte | Big-Endian | Mã loại `1` byte (`b'A'`, `b'X'`, `b'T'`) theo sau là các trường cố định kích thước (`OrderId`, `Side`, `Price`, `Quantity`). |

Nhìn vào bảng tính kích thước từng loại sự kiện trong `code/ch76/src/main.rs`:
- **`MarketEvent::AddOrder`** (`b'A'`): `1 B` mã + `8 B` `id` + `1 B` `side` (`b'B'`/`b'S'`) + `8 B` `price` (`i64`) + `4 B` `quantity` (`u32`) = **`22` byte thân** $\implies$ tổng khung = `4 + 8 + 22 = 34` byte (`length = 30`).
- **`MarketEvent::CancelOrder`** (`b'X'`): `1 B` mã + `8 B` `id` (`u64`) = **`9` byte thân** $\implies$ tổng khung = `4 + 8 + 9 = 21` byte (`length = 17`).
- **`MarketEvent::Fill`** (`b'T'`): `1 B` mã + `8 B` `price` (`i64`) + `4 B` `quantity` (`u32`) + `1 B` `side_aggressive` = **`14` byte thân** $\implies$ tổng khung = `4 + 8 + 14 = 26` byte (`length = 22`).

Trên phiên hỗn hợp thực tế `20.000` sự kiện từ `gen_recorded_session(20_000, 2024)` (tỉ lệ khoảng `70%` thêm lệnh, `15%` hủy lệnh, `15%` khớp lệnh), kích thước trung bình đo được đúng **`28,15` byte/sự kiện** (`562.912` byte tổng cộng). Với mật độ này, một ngày giao dịch cực kỳ sôi động `50.000.000` sự kiện chỉ chiếm vỏn vẹn **`~1,41 GB`** dữ liệu nhị phân thô chưa nén — hoàn toàn nằm vừa trong RAM của một máy trạm thông thường để phát lại ở tốc độ hàng triệu sự kiện mỗi giây!

Một yêu cầu vận hành tối quan trọng khác của bộ ghi phiên là **khả năng chống chịu cắt cụt khi tiến trình ghi bị giết giữa chừng** (*crash tolerance*). Khi hệ điều hành mất điện, hết ổ cứng hoặc nhân Linux gửi tín hiệu `SIGKILL` (`kill -9`) lúc tiến trình ghi đang xả đệm xuống tệp, những byte cuối cùng của tệp bản ghi thường bị cắt cụt ngay giữa phần đầu `4` byte độ dài hoặc giữa thân thông điệp `22` byte. Một bộ giải mã cẩu thả gọi thẳng `&b[i..i + 4]` hoặc tin tưởng mù quáng vào giá trị `length` sẽ gây `panic!` (*index out of bounds*) và làm sập luôn công cụ điều tra sự cố.

Hàm `SessionRecorder::read_back(&self)` áp dụng chuỗi kiểm tra bốn lớp liên hoàn để bảo đảm mọi tệp hỏng hoặc bị cắt cụt đều trả về `Err(ReadError)` thuần túy:

```text
BỐ CỤC BỘ NHỚ `SessionRecorder` & BỐN LỚP PHÒNG THỦ `read_back()` (`ch76`)
───────────────────────────────────────────────────────────────────────────────────────────────

  STACK (`SessionRecorder`: 48 B)          HEAP (`content: Vec<u8>` — 34 B cho khung AddOrder)
  ┌──────────────────────────────┐        ┌─────────┬─────────────────┬────┬────────┬────┬────────┬────┐
  │ content: (ptr | len | cap)   ├───────►│ length  │ timestamp_nanos │'A' │  id    │'B' │ price  │qty │
  │ num_frames: u64              │        │ 4 B BE  │     8 B BE      │1B  │  8 B   │1B  │  8 B   │4 B │
  │ first_timestamp: Option<u64> │        └─────────┴─────────────────┴────┴────────┴────┴────────┴────┘
  │ last_timestamp: u64          │        ▲         ▲                 ▲                             ▲
  └──────────────────────────────┘        i       i + 4            i + 12                   i + 4 + length
                                          │         │                 │                             │
  KIỂM TRA BIÊN TUẦN TỰ TRONG `read_back()`:        │                 │                             │
  [1] `i + 4 > b.len()`          ──────► Err(TruncatedFrame)         (cắt ngay giữa tiền tố 4 B!)
  [2] `length < 8`               ──────► Err(InvalidLength(length))  (tránh lỗi tràn âm `length - 8`!)
  [3] `i + 4 + length > b.len()` ──────► Err(TruncatedFrame)         (cắt giữa dấu thời gian / thân!)
  [4] `decode_event(&b[i+12..i+4+length])`:
       • `b.is_empty()`          ──────► Err(TruncatedFrame)         (`length == 8`, thiếu cả mã loại!)
       • `b[0]` ngoài `'A','X','T'`─────► Err(UnknownEventCode(x))   (mã bản tin rác / sai phiên bản)
       • `b.len() < needed`      ──────► Err(TruncatedFrame)         (`length` khai nhỏ hơn `needed` thật!)
```

Quan sát lớp kiểm tra `[2]` (`if length < 8`) và lớp kiểm tra `[4]` (`if b.len() < needed`): đây là hai chốt chặn chống dữ liệu độc hại hoặc tệp hỏng tinh vi nhất. Nếu một tệp hỏng ghi `length = 3`, thiếu kiểm tra `length < 8` sẽ khiến biểu thức `i + 12..i + 4 + length` có cận đầu `i + 12` **lớn hơn** cận cuối `i + 7` — gây `panic!` lập tức khi cắt lát trong Rust! Tương tự, nếu một khung giả ghi `length = 10` (đủ `8` byte dấu thời gian và `2` byte thân) nhưng byte đầu của thân lại là `b'A'` (vốn đòi hỏi `22` byte thân), `decode_event` vẫn kịp chặn đứng trước khi cắt lát `b[10..18]` nhờ đối chiếu `b.len() < needed`.

---

### 2. Đồng hồ Ảo (`VirtualClock`), Điều tốc Phát lại (`ReplaySpeed`) & Mô hình Độ trễ Tất định (`LatencyModel`)

Khi luồng `RecordedFrame` sạch sẽ đã sẵn sàng trong bộ nhớ, làm thế nào để ta chạy lại một ngày dữ liệu trong vài mili-giây mà kết quả khớp lệnh vẫn y hệt như chạy chậm suốt `6,5` giờ trên sàn thật? Câu trả lời nằm ở nguyên tắc **tách rời tuyệt đối Thời gian Ảo (*Simulation Time*) khỏi Thời gian Tường (*Wall-Clock Time*)**.

Trong kiến trúc phần mềm thông thường, các thành phần tự do gọi `std::time::Instant::now()` hoặc `std::time::SystemTime::now()` để biết thời điểm hiện tại. Khi đặt một đoạn mã như vậy vào bộ phát lại:
- Nếu phát lại nhanh `1.000×`, `Instant::now()` chỉ nhích `5 ms` thay vì `5 giây` — mọi bộ định thời (*timer*), cửa sổ trung bình trượt theo thời gian (*time-windowed signal*), hay ngưỡng hết hạn lệnh (*order TTL*) đều sụp đổ hoàn toàn.
- Ngay cả khi chạy tốc độ `1×`, tốc độ giải mã CPU và độ trễ lập lịch của hệ điều hành khiến `Instant::now()` trôi lệch vài microsecond giữa hai lần chạy, phá hủy tính tái lập.

Vì thế `ch76` ép buộc một ranh giới kiến trúc ngay trong chữ ký `trait ReplayStrategy`:

```text
CHIẾN LƯỢC KHÔNG CÓ QUYỀN ĐỌC ĐỒNG HỒ HỆ THỐNG — CHỈ ĐƯỢC MƯỢN `&VirtualClock`
───────────────────────────────────────────────────────────────────────────────────────────────

   frames: &[RecordedFrame]
         │
         ▼
   Replayer::run() ──(cập nhật nội bộ)──► clock: VirtualClock { now_ns }
         │                                          │
         │ (chỉ truyền THAM CHIẾU BẤT BIẾN!)        ▼
         └──────────────────────────► strategy.on_event(&clock, &book, &position)
                                           ▲
                                           └── Cấm gọi `Instant::now()`!
                                               Cố gọi `clock.advance(...)` bị `rustc` chặn (`E0596`)!
```

Cấu trúc `VirtualClock` có hai phương thức tiến bước:
- `advance(&mut self, ns: u64)`: chỉ gán `self.now_ns = ns` khi `ns > self.now_ns`. Điều kiện bảo vệ đơn điệu này ngăn một gói tin trễ mang dấu thời gian cũ vô tình **tua ngược đồng hồ** khi phát lại nguồn dữ liệu đa luồng ngoài thực tế.
- `advance_by(&mut self, ns: u64)`: cộng tiến trực tiếp một khoảng thời gian cố định (hữu ích khi kiểm tra hết hạn bộ định thời nội bộ hoặc mô phỏng bước nhảy thời gian chủ động).

Bên cạnh đồng hồ ảo, `ReplaySpeed` chỉ tính **thời gian thực tế phải chờ** (`wall_delay`) nếu người dùng muốn quan sát trực quan hoặc đổ dữ liệu vào một hệ thống ngoài theo nhịp thực:

| Biến thể `ReplaySpeed` | Công thức `wall_delay(gap_ns)` | Độ trễ thực cho phiên `5,231 s` | Mục đích sử dụng trong thực tế |
|---|---|---|---|
| `RealTime` | `gap_ns` | `5,2313 s` | Kiểm thử tải thực tế, phát sóng trực quan hóa theo đúng nhịp thị trường. |
| `Factor(10.0)` | `(gap_ns as f64 / 10.0) as u64` | `0,5231 s` | Quan sát diễn biến sổ lệnh nhanh gấp `10×` mà vẫn kịp theo dõi bằng mắt. |
| `Factor(0.5)` | `(gap_ns as f64 / 0.5) as u64` | `10,4626 s` | **Chạy chậm một nửa** để soi từng khung hình quanh khoảnh khắc sập giá hoặc sự cố rủi ro. |
| `Factor(0.0)` (hoặc `< 0`) | `0` | `0,0000 s` | Bảo vệ chống phép chia cho `0` hoặc thời gian âm khi tham số cấu hình lỗi. |
| `AsFastAsPossible` | `0` | `0,0000 s` | Quét hàng nghìn tổ hợp tham số chiến lược trong vài giây — **kết quả khớp giữ nguyên tuyệt đối**. |

Trong khi `ReplaySpeed` điều chỉnh đồng hồ tường, **`LatencyModel`** điều chỉnh **dòng thời gian nhân quả của chính lệnh giao dịch** bên trong đồng hồ ảo. Tổng thời gian trễ khứ hồi (*tick-to-trade + network round-trip*) từ lúc sàn phát sự kiện kích hoạt tới lúc lệnh của chiến lược kịp chạm sổ lệnh tại sàn gồm ba thành phần:

$$\text{RTT}(i) = \text{in\_nanos} + \text{out\_nanos} + \text{jitter}(i)$$

Để mô phỏng sự dao động mạng thực tế (*jitter*) mà vẫn bảo toàn **tính tất định tuyệt đối**, `LatencyModel::round_trip_ns(&self, nonce: u64)` tuyệt đối không gọi bộ sinh ngẫu nhiên của hệ điều hành; thay vào đó nó áp dụng **hàm băm nhân Knuth 32 bit** (*Knuth multiplicative hash*) lên chính chỉ số thứ tự sự kiện `nonce`:

$$\text{jitter}(i) = \begin{cases} 0 & \text{nếu } \text{jitter\_ns} = 0 \\ \left(\left\lfloor \frac{(i \cdot 2\,654\,435\,761) \bmod 2^{64}}{2^{32}} \right\rfloor\right) \bmod \text{jitter\_ns} & \text{nếu } \text{jitter\_ns} > 0 \end{cases}$$

Với hằng số vàng `2654435761` ($\approx 2^{32} / \varphi$), các bit cao sau phép dịch phải `>> 32` phân bố đều giả ngẫu nhiên trên dải `[0, jitter_ns)` nhưng luôn cố định vĩnh viễn cho mỗi sự kiện thứ `i`. So sánh ba cấu hình định sẵn trên đúng `20.000` sự kiện trong `code/ch76/src/main.rs`:
- `no_latency()`: `in = 0`, `out = 0`, `jitter = 0` (`RTT = 0 ns`, lý tưởng hóa phi thực tế) $\rightarrow$ `672` lệnh gửi, `361` khớp, lãi `64.800` tick.
- `colocated()` (máy đặt cạnh sàn trong cùng trung tâm dữ liệu): `in = 5 µs`, `out = 8 µs`, `jitter = 2 µs` (`RTT ∈ [13 µs, 15 µs)`) $\rightarrow$ `672` lệnh gửi, `361` khớp, lãi `64.800` tick (vì khoảng cách giữa các sự kiện sinh mẫu từ `10 µs` đến `510 µs`, độ trễ `13 µs` chỉ đôi khi trễ sang đúng một sự kiện kế tiếp).
- `over_internet()` (kết nối qua mạng công cộng): `in = 8 ms`, `out = 12 ms`, `jitter = 5 ms` (`RTT ∈ [20 ms, 25 ms)`) $\rightarrow$ lệnh phải bay qua hàng trăm sự kiện thị trường mới tới sàn! Kết quả: cùng chiến lược đó chỉ còn thu về **`51.500` tick** (sụt giảm hơn `20%` lợi nhuận, đồng thời phải gửi tới `701` lệnh và chịu `411` lần khớp trượt nhịp!). Đây chính là lời giải thích định lượng vì sao các định chế HFT chi hàng triệu USD mỗi năm chỉ để rút ngắn đường truyền cáp quang hoặc thuê tủ máy sát vách sàn giao dịch.

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Hãy tự kiểm chứng ba chi tiết thiết kế trong lớp ghi phiên, đồng hồ ảo và mô hình độ trễ trước khi bước sang động cơ phát lại:

1. Giả sử một tệp bản ghi có `10` khung hợp lệ ở đầu, nhưng tiến trình ghi bị ngắt điện khiến byte thứ `5` của khung thứ `11` biến mất (`length = 30`, chỉ còn `1` byte của `timestamp_nanos`). Khi gọi `read_back()`, tại sao chương trình lại trả về `Err(ReadError::TruncatedFrame)` cho **toàn bộ hàm** thay vì trả `Ok` cho `10` khung đầu tiên? Và tại sao ta bắt buộc phải kiểm tra `if length < 8` trước khi cắt lát thân sự kiện?
2. Nếu một chiến lược cần đo xem đã trôi qua `5 giây` kể từ lần đặt lệnh gần nhất hay chưa, nó phải viết logic đó như thế nào trong `ReplayStrategy::on_event` để không làm gãy `fast_forward_must_not_change_results`?
3. Tại sao `LatencyModel::round_trip_ns` dịch phải `>> 32` kết quả phép nhân `nonce.wrapping_mul(2654435761)` trước khi chia lấy dư `% self.jitter_ns`, thay vì viết đơn giản `(nonce.wrapping_mul(2654435761)) % self.jitter_ns`?

- **Phân tích**:
  1. Trong bản ghi bị hỏng ở cuối, `read_back()` trong `ch76` chọn ngữ nghĩa **tất cả hoặc không có gì** (`Result<Vec<RecordedFrame>, ReadError>`) để báo hiệu rõ tệp đã bị cắt cụt cho khâu kiểm toán (trong hệ thống phục hồi sản xuất, bạn có thể tách thêm hàm `read_prefix_until_eof` giữ lại `10` khung lành lặn cùng chỉ số byte lỗi để cắt đuôi tệp). Còn điều kiện `if length < 8` là bắt buộc vì độ dài khung `length` bao gồm `8` byte của `timestamp_nanos`; nếu dữ liệu rác cho `length = 3`, phép cắt lát `&b[i + 12 .. i + 4 + 3]` sẽ có cận đầu `i + 12 > i + 7`, làm Rust hoảng loạn (`panic`) ngay lập tức.
  2. Chiến lược lưu `last_quote_ns: u64` bên trong struct của chính nó và so sánh `clock.now_ns.saturating_sub(self.last_quote_ns) >= 5_000_000_000` qua tham số `&VirtualClock`. Vì `clock.now_ns` chỉ phụ thuộc vào dấu thời gian trong dữ liệu ghi phiên, biểu thức này cho kết quả giống hệt dù phát lại ở tốc độ `1×` hay `AsFastAsPossible`.
  3. Phép nhân đồng dư tuyến tính (`LCG` / Knuth hash) tạo ra chu kỳ ngắn và tính tương quan tuyến tính mạnh ở **các bit thấp** (chẳng hạn nếu `jitter_ns` là lũy thừa của `2` như `2_048`, các bit thấp của tích `nonce * C` lặp theo chu kỳ ngắn dễ đoán). Dịch phải `>> 32` đưa các bit cao có độ trộn tốt hơn xuống vị trí thấp trước khi lấy phần dư `% self.jitter_ns`.
</details>

---

### 3. Động cơ Phát lại (`Replayer`), Thời điểm Chốt Hàng đợi & Năm Lỗi Thực Chiến

Trái tim của Chương 76 là hàm `Replayer::run(&self, frames: &[RecordedFrame], strategy: &mut dyn ReplayStrategy) -> ReplayResult`. Khác với một vòng lặp phát sự kiện thô sơ chỉ gọi `strategy.on_event()` sau mỗi bản tin, động cơ `Replayer` phải mô phỏng đồng thời **hai dòng chảy song song trên cùng một trục thời gian ảo**: dòng sự kiện thật đã xảy ra trên sàn (`frames`) và dòng lệnh của chính chiến lược ta đang thử nghiệm (`resting_orders`).

Mỗi bước lặp `(i, k)` trên `frames` thực thi đúng theo trình tự ba pha chặt chẽ:

1. **Pha A — Tiến đồng hồ & Chốt vị trí hàng đợi lúc lệnh cập bến (`arrives_at_venue_nanos`)**:
   Sau khi cộng dồn `real_wait` theo `ReplaySpeed` và đẩy `clock.advance(k.timestamp_nanos)`, động cơ quét qua `resting_orders`. Mọi lệnh của ta có `l.arrives_at_venue_nanos <= clock.now_ns && l.queue_ahead == u64::MAX` chính thức **vừa hạ cánh xuống sở giao dịch** tại thời điểm này! Chỉ ngay khoảnh khắc đó, `Replayer` mới tra sổ hiện hành để chốt `l.queue_ahead = book.qty_at(l.side, l.price)`.
   *Vì sao dùng giá trị canh `u64::MAX`?* Để phân biệt rạch ròi một lệnh **đang bay trên đường truyền** (`queue_ahead == u64::MAX`, chưa có quyền chạm vào sổ lệnh và chưa thể khớp) với một lệnh **đã tới sàn nhưng đứng đầu hàng** (`queue_ahead == 0`, sẵn sàng khớp ngay ở giao dịch kế tiếp). Nhờ chốt `queue_ahead` lúc cập bến thay vì lúc chiến lược vừa bấm nút gửi, toàn bộ biến động thanh khoản chen ngang trong thời gian bay `round_trip_ns` được mô hình hóa trung thực tuyệt đối.
2. **Pha B — Áp dụng sự kiện thị trường & Cấp phát khớp thụ động**:
   - `MarketEvent::AddOrder`: cộng khối lượng vào `book` và lưu bản ghi lệnh thị trường vào `market_orders: BTreeMap<OrderId, (Side, Price, u64)>`.
   - `MarketEvent::CancelOrder`: tra `market_orders.remove(id)` và trừ đúng khối lượng còn lại đó khỏi `book.reduce(...)`.
   - `MarketEvent::Fill`: một lệnh khớp chủ động từ phía `side_aggressive` sẽ ăn thanh khoản từ phía đối diện **`passive_side = side_aggressive.inverse()`**! Trước hết `Replayer` trừ khối lượng trên `book` và rút cạn các lệnh thị trường trong `market_orders` tại `(passive_side, price)` (thu thập các mã đã hết `to_remove` vào một `Vec<OrderId>` để tránh lỗi mượn kép `E0502` khi xóa khỏi `BTreeMap`). Sau đó, với những lệnh `resting_orders` của ta đã cập bến tại đúng `(passive_side, price)`, vòng lặp buộc phải **tiêu thụ hết `l.queue_ahead` trước**:
     - `ahead_consumed = left.min(l.queue_ahead)`
     - Chỉ khi `l.queue_ahead == 0` và vẫn còn `left > 0` thì lệnh của ta mới được khớp một phần hoặc toàn bộ (`fill = left.min(l.remaining() as u64)`). Mỗi lần khớp tạo ra `OurFill`, cộng dồn vào `position` qua `Position::compose`, cập nhật đỉnh rủi ro `peak_abs_position`, gọi `strategy.on_fill(&result)` và ghi vào nhật ký `fills`.
3. **Pha C — Chiến lược ra quyết định & Dọn lệnh đã khớp hết**:
   Cuối cùng, `strategy.on_event(&clock, &book, &position)` quan sát sổ lệnh *sau* sự kiện thị trường `k` và phát ra danh sách `(Side, Price, Quantity)` muốn đặt (bỏ qua nếu `qty == 0`). Mỗi lệnh mới được đẩy vào `resting_orders` với `queue_ahead = u64::MAX` và `arrives_at_venue_nanos = clock.now_ns + self.latency.round_trip_ns(i as u64)`, rồi `resting_orders.retain(|l| !l.is_filled())` dọn sạch các lệnh đã hoàn tất.

Hãy quan sát dấu vết thực thi từng nanosecond của một lệnh mua khi bay qua mạng và xếp hàng khớp lệnh:

```text
DẤU VẾT THỜI GIAN BAY & XẾP HÀNG KHỚP LỆNH CỦA `OurOrder` (`Replayer::run`)
───────────────────────────────────────────────────────────────────────────────────────────────

  t = 100.000 ns (Sự kiện i=10): Sổ Mua @ 8_400 có 200 đơn vị; chiến lược quyết định MUA 100 @ 8_400
    └─► Tạo OurOrder #1 { queue_ahead = u64::MAX (ĐANG BAY!), arrives_at_venue_nanos = 113.500 ns }

  t = 108.000 ns (Sự kiện i=11): Thị trường thêm lệnh Mua +200 @ 8_400 (Tổng tại 8_400 = 400)
    └─► OurOrder #1 vẫn đang trên đường truyền (113.500 > 108.000) → KHÔNG ĐƯỢC KHỚP dù có giao dịch!

  t = 115.000 ns (Sự kiện i=12): Thị trường có bản tin KHỚP BÁN CHỦ ĐỘNG 300 @ 8_400
    ├─► [Pha A] 113.500 <= 115.000 & queue_ahead == u64::MAX
    │           ⇒ Lệnh #1 VỪA TỚI SÀN! Chốt queue_ahead = book.qty_at(Buy, 8_400) = 400!
    └─► [Pha B] Khớp `side_aggressive = Sell` ⇒ ăn vào `passive_side = Buy`, left = 300:
                ahead_consumed = min(300, 400) = 300 ⇒ queue_ahead giảm 400 → 100, left = 0!
                (Lệnh #1 VẪN CHƯA KHỚP VÌ CÒN 100 ĐƠN VỊ ĐỨNG TRƯỚC!)

  t = 130.000 ns (Sự kiện i=13): Thị trường KHỚP BÁN CHỦ ĐỘNG thêm 250 @ 8_400
    └─► [Pha B] left = 250:
                • ahead_consumed = min(250, 100) = 100 ⇒ queue_ahead = 0, còn lại left = 150!
                • Giờ mới tới lượt ta: fill = min(150, 100) = 100 ⇒ filled = 100 (HOÀN TẤT!)
                • Tạo `OurFill { order_id: 1, side: Buy, price: 8_400, quantity: 100, ts: 130_000 }`
                • Cập nhật `position = position.compose(...)`, gọi `strategy.on_fill(...)`, dọn lệnh!
```

Chính trong vòng lặp `Replayer` và bộ sinh phiên mẫu `gen_recorded_session` này, **năm lỗi kỹ thuật thực chiến** đã lộ diện khi kiểm thử hệ thống từ đầu. Hiểu trọn vẹn cả năm lỗi này giúp bạn tránh những sai lầm tốn kém nhất khi tự xây động cơ kiểm định:

| Lỗi | Biểu hiện quan sát được | Nguyên nhân gốc rễ | Cơ chế sửa & Kiểm thử bảo vệ trong `ch76` |
|---|---|---|---|
| **Lỗi 1: Bỏ qua `CancelOrder`** | Sau vài nghìn sự kiện, chiến lược bỗng ngừng chào giá; trong `20.000` sự kiện chỉ gửi nổi **`2` lệnh** (hoặc `76` lệnh). | Chỉ xử lý `AddOrder` khiến các mức giá cũ không bao giờ biến mất; bên mua leo cao vĩnh viễn vượt lên trên bên bán, khiến sổ **chéo mãi mãi** (`b <= m`) và chiến lược đứng ngoài. | Lưu từng lệnh thị trường sống trong `market_orders` để khi gặp `CancelOrder { id }` trừ đúng khối lượng khỏi `book` (`cancels_actually_remove_liquidity`). |
| **Lỗi 2: Hủy theo ID ngẫu nhiên** | Dù đã xử lý `CancelOrder`, sổ lệnh vẫn phình to và nhanh chóng chéo khi chạy phiên dài. | Trong thị trường thật, phần lớn báo giá bị hủy là các **báo giá cũ** bị trôi xa giá giữa (`>90%` lệnh bị hủy trước khi khớp). Chọn bừa một ID ngẫu nhiên thường bốc trúng ID đã chết từ lâu nên báo giá cũ kẹt mãi trên sổ. | Duy trì hàng đợi tuổi `age: VecDeque<OrderId>`, luôn rút **lệnh còn sống cũ nhất** khi hủy hoặc khi tổng lệnh sống chạm trần `MAX_LIVE_ORDERS = 120`. |
| **Lỗi 3: `HashMap` phá tính tất định** | Cùng một dữ liệu phiên nhưng chạy hai lần lại phân bổ khớp vào các lệnh khác nhau hoặc khác trạng thái nội bộ. | `HashMap` trong Rust mặc định dùng hàm băm ngẫu nhiên `RandomState` (chống tấn công HashDoS), khiến **thứ tự duyệt thay đổi ngẫu nhiên giữa các tiến trình**. | Thay toàn bộ `market_orders` và sổ lệnh bằng **`BTreeMap`** có thứ tự khóa tất định tuyệt đối (`replay_is_bit_exact_reproducible`). |
| **Lỗi 4: `NaiveMaker` vượt trần tồn kho** | Đặt trần `max_position = 300`, nhưng `NaiveMaker` chạm `peak_abs_position = 5.600` (vượt gần `19×`). | Chiến lược chỉ kiểm tra `pos.quantity` (phần đã khớp) và mù hoàn toàn trước hàng chục lệnh đã gửi đang bay hoặc đang treo trên sổ. Khi thị trường quét một chiều, toàn bộ lệnh treo cùng khớp một lúc. | Giữ `NaiveMaker` làm phản chứng (`counting_only_filled_position_breaches_the_cap`) và xây `ManagedMaker` cộng cả `resting_bid` / `resting_ask` (`counting_resting_orders_keeps_the_cap`). |
| **Lỗi 5: Bộ sinh tự làm chéo sổ** | Dù đã sửa Lỗi 1 và 2, một chiến lược canh chéo sổ (`CrossWatch`) phát hiện sổ bị chéo tới **`~89%`** số sự kiện! | Bộ sinh đặt lệnh ngẫu nhiên quanh `mid` trôi tự do nên lệnh mua mới có thể cao hơn lệnh bán cũ chưa kịp hủy, đồng thời sinh bản tin `Fill` ở giá giả định không ăn khớp thanh khoản thật. | Bộ sinh tự duy trì sổ `live: BTreeMap`, kẹp giá mua `< best_ask` và giá bán `> best_bid`, chỉ khớp tại `best(&live, passive)` với `traded <= available` (`replayed_book_is_never_crossed` đạt `0` lần chéo trên `20.000` sự kiện!). |

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Hãy kiểm chứng hiểu biết của bạn về cơ chế khớp lệnh, hàng đợi và năm lỗi thực chiến qua ba tình huống sau:

1. Tại sao ngay cả khi `Replayer::run` không hề gọi `rand` hay `Instant::now()`, việc khai báo `let mut market_orders: HashMap<OrderId, ...>` ở dòng đầu hàm vẫn phá vỡ tính tái lập của một hệ thống khớp lệnh? Điều gì xảy ra cụ thể khi một bản tin `MarketEvent::Fill` đi qua vòng lặp `for (m, (c, g, kl)) in market_orders.iter_mut()`?
2. Giả sử một lệnh mua `OurOrder` của ta đang nằm trong `resting_orders` ở mức giá `8_400`, đã tới sàn và có `queue_ahead = 300`, `quantity = 100`. Nếu có một bản tin `MarketEvent::CancelOrder` hủy mất `200` khối lượng của thị trường ở mức giá `8_400`, bản `Replayer` hiện hành trong `ch76` có giảm `l.queue_ahead` từ `300` xuống `100` hay không? Việc giữ nguyên `queue_ahead` trước lệnh hủy phản ánh điều gì về sự đánh đổi giữa sổ L2 rút gọn và sổ L3 đầy đủ?
3. Trong `Replayer::run`, tại sao Pha A (cập nhật `queue_ahead` cho lệnh vừa tới sàn) lại chạy **trước** Pha B (áp dụng sự kiện `k.event`), thay vì chạy sau Pha B? Nếu đảo thứ tự Pha B lên trước Pha A, một lệnh mới đặt ở `100.000 ns` tình cờ có `arrives_at_venue_nanos == k.timestamp_nanos` sẽ bị ảnh hưởng thế nào?

- **Phân tích**:
  1. Khi nhận `MarketEvent::Fill`, vòng lặp duyệt `market_orders.iter_mut()` để trừ dần `to_consume` khỏi các lệnh thị trường ở `(passive_side, price)`. Nếu dùng `HashMap`, hai lần chạy chương trình khác nhau sẽ sinh hai hạt giống `RandomState` khác nhau nên duyệt các `OrderId` ở mức giá đó theo hai thứ tự khác nhau; một số `OrderId` bị xóa trong lần chạy A nhưng còn sống trong lần chạy B! Khi gặp bản tin `CancelOrder { id }` tiếp theo nhắm đúng vào `OrderId` đó, sổ lệnh ở lần chạy A và lần chạy B sẽ cho khối lượng khác nhau và làm chệch toàn bộ các giao dịch sau. `BTreeMap` ép thứ tự duyệt luôn tăng dần theo `OrderId` (đúng ưu tiên thời gian!).
  2. Trong `ch76`, `MarketEvent::CancelOrder` chỉ giảm khối lượng trên `ReducedBook` và `market_orders` chứ **không** giảm `l.queue_ahead` của `OurOrder` (bởi `ReducedBook` không lưu hàng đợi L3 từng lệnh riêng lẻ như `L3Book` của [Chương 75](./chuong_75.md) nên không biết lệnh vừa bị hủy đứng *trước* hay đứng *sau* lệnh của ta!). Đây là giả định **bảo thủ an toàn**: nếu lệnh hủy đứng sau ta thì `queue_ahead` thực tế không đổi, còn nếu lệnh hủy đứng trước ta thì mô phỏng hơi khắt khe hơn thực tế một chút — tuyệt đối tránh rơi vào bẫy lạc quan giả tạo!
  3. Theo mô hình nhân quả, sự kiện thị trường `k` tại thời điểm `k.timestamp_nanos` xảy ra sau hoặc đúng thời điểm mà gói tin có `arrives_at_venue_nanos <= k.timestamp_nanos` đã đặt chân tới hàng đợi của sàn. Nếu chạy Pha B trước Pha A trên bản tin `AddOrder` của thị trường ở cùng mức giá, lệnh của ta vừa hạ cánh ở cùng mốc thời gian sẽ bị tính nhầm là đứng **sau** lệnh thị trường mới vừa thêm vào (hoặc tệ hơn: bỏ lỡ một giao dịch `Fill` tại đúng mốc `arrives_at_venue_nanos == k.timestamp_nanos`). Chạy Pha A trước bảo đảm mọi lệnh đã cập bến tại `t <= clock.now_ns` được chốt hàng đợi trên sổ trước sự kiện `k` rồi tham gia ngay vào Pha B.
</details>

---

### 4. Đại số Vị thế (`Position` Monoid) & Kiểm soát Phơi bày Lệnh Đang Treo (`NaiveMaker` vs `ManagedMaker`)

Sau khi giải quyết định dạng ghi, đồng hồ ảo, độ trễ và động cơ khớp lệnh, lớp kế tiếp của `ch76` giải quyết hai bài toán kế toán và quản trị rủi ro: **tính toán vị thế sạch tuyệt đối không sai số** và **chặn đứng tình trạng bùng nổ tồn kho từ các lệnh đang treo**.

Cấu trúc `Position` chỉ gồm hai số nguyên có dấu trên Stack (`16` byte, cài `Copy`): `quantity: i64` (số đơn vị đang nắm giữ: dương là mua ròng *long*, âm là bán ròng *short*) và `cash: i64` (dòng tiền tích lũy tính theo đơn vị tick). Điều tuyệt vời về mặt cấu trúc đại số là **`(Position, Position::default(), Position::compose)` tạo thành một Monoid giao hoán hoàn chỉnh** ([Chương 18](./chuong_18.md)):

- **Phần tử đơn vị (*Identity*)**: `Position { quantity: 0, cash: 0 }` (`Position::default()`).
- **Phép kết hợp (*Associative binary operation*)**: `a.compose(b) = Position { quantity: a.quantity + b.quantity, cash: a.cash + b.cash }`.
- **Ánh xạ từ một lần khớp**: `from_fill(Buy, p, q) = (+q, -p·q)` và `from_fill(Sell, p, q) = (-q, +p·q)`.
- **Định giá theo thị trường (*Mark-to-Market*)**:

$$\text{net\_value}(P, p_{\text{mark}}) = P.\text{cash} + P.\text{quantity} \cdot p_{\text{mark}}$$

Tính chất Monoid mang lại hai lợi ích kỹ thuật trực tiếp. Thứ nhất, bộ phát lại có thể **hòa giải sổ kế toán** (*reconciliation*) bất cứ lúc nào bằng cách gập toàn bộ nhật ký `result.fills` từ đầu phiên (`fills.iter().fold(Position::default(), |a, k| a.compose(...))`) và khẳng định kết quả phải trùng khớp từng đơn vị với `result.last_position` (`final_position_equals_the_sum_of_fills`). Thứ hai, vì cộng từng lần khớp là kết hợp và giao hoán trên số nguyên `i64`, ta không bao giờ gặp sai số làm tròn dấu phẩy động của `f64` sau hàng trăm nghìn giao dịch, đồng thời có thể dễ dàng gộp vị thế nhiều luồng hoặc nhiều phân đoạn phiên song song bằng phép *reduce* (tuy nhiên cần nhớ `Position` chỉ tính tổng lãi lỗ theo giá đánh dấu; việc tách lãi lỗ đã chốt khỏi giá vốn trung bình `cost_basis` khi đảo chiều vị thế sẽ được xử lý chuyên sâu ở [Chương 77](./chuong_77.md)).

Dẫu kế toán khớp lệnh đã hoàn hảo, sai lầm chết người của hầu hết chiến lược tạo lập thị trường nghiệp dư lại nằm ở **câu lệnh kiểm tra hạn mức tồn kho**. Hãy đặt `NaiveMaker` và `ManagedMaker` cạnh nhau dưới cùng trần vị thế `max_position = 300`, kích thước mỗi lệnh `order_size = 100`, tần suất chào giá mỗi `5` sự kiện trên phiên `20.000` sự kiện với độ trễ `colocated`:

```text
SO SÁNH DẤU VẾT PHƠI BÀY TỒN KHO: `NaiveMaker` (SAI) vs `ManagedMaker` (ĐÚNG) (`cap = 300`)
───────────────────────────────────────────────────────────────────────────────────────────────

  Nhịp sự kiện  | Thị trường | `NaiveMaker` (chỉ đếm `pos.quantity`) | `ManagedMaker` (đếm `pos + resting`)
  ──────────────┼────────────┼───────────────────────────────────────┼──────────────────────────────────────
   e = 5        | giá giảm   | pos=0   < 300 → Gửi Mua #1 (+100)     | pos=0,   resting_bid=0 → Gửi Mua (+100)
                |            |   (resting_bid thật = 100, nhưng mù!) |   → resting_bid = 100
   e = 10       | giá giảm   | pos=0   < 300 → Gửi Mua #2 (+100)     | 0 + 100 + 100 = 200 <= 300 → Gửi (+100)
                |            |   (resting_bid thật = 200, vẫn mù!)   |   → resting_bid = 200
   e = 15       | giá giảm   | pos=0   < 300 → Gửi Mua #3 (+100)     | 0 + 200 + 100 = 300 <= 300 → Gửi (+100)
                |            |   (resting_bid thật = 300!)           |   → resting_bid = 300 (ĐẠT TRẦN!)
   e = 20..280  | giá đi ngang| pos=0  < 300 → CỨ TIẾP TỤC GỬI      | 0 + 300 + 100 = 400 > 300 → CHẶN MUA!
                |            |   THÊM 53 LỆNH MUA (+5.300 ĐƠN VỊ!!)  |   (chỉ được phép chào Bán nếu trong trần)
   e = 285      | SẬP GIÁ!   | Thị trường quét sạch 56 lệnh Mua!     | Thị trường quét sạch tối đa 3 lệnh Mua!
                |            | ⇒ peak_abs_position = 5.600 💥        | ⇒ peak_abs_position <= 300 ✅ (đo = 200)
```

Nhìn vào phép đo thực tế của `cargo run -p ch76` trên phiên chuẩn:
- `NaiveMaker` chạm **`peak_abs_position = 5.600`** dù trần `cap = 300` — vượt hạn mức rủi ro tới **`18,67` lần**!
- `ManagedMaker` giữ **`peak_abs_position = 200`**, nằm gọn trong trần `300` trên mọi hạt giống `[1, 7, 23, 42, 2024]` (`inventory_control_holds_for_every_seed`) mà vẫn giao dịch năng động chứ không đứng im.

Công thức bất biến bảo vệ `ManagedMaker` là **cộng dồn toàn bộ phơi bày tiềm năng** theo đúng từng chiều giao dịch:

$$\text{phơi\_nhiễm\_mua} = \text{pos.quantity} + \text{resting\_bid} + \text{size} \le \text{max\_position}$$
$$\text{phơi\_nhiễm\_bán} = \text{pos.quantity} - \text{resting\_ask} - \text{size} \ge -\text{max\_position}$$

Ngay khoảnh khắc `on_event` phát ra một lệnh mua kích thước `size`, `ManagedMaker` lập tức tăng `self.resting_bid += size` **trước cả khi lệnh kịp chạm mạng**, và chỉ trừ phần treo đó đi bên trong hàm phản hồi `on_fill` khi lệnh thực sự chuyển hóa thành `pos.quantity`. Nhờ vậy tổng `|pos.quantity + resting|` không bao giờ có khe hở thời gian nào để phình to vượt trần! Và một bài học quan trọng không kém về **đo lường kiểm thử**: **tuyệt đối không chỉ kiểm tra `result.last_position.quantity.abs() <= cap` ở cuối phiên**. Trong một ngày thị trường đảo chiều lên rồi xuống, vị thế cuối ngày của `NaiveMaker` hoàn toàn có thể quay về gần `0` trong khi giữa phiên nó đã từng vỡ trần lên `5.600` và phá sản! Chỉ có **`peak_abs_position`** — giá trị lớn nhất của $|\text{pos.quantity}|$ ghi nhận tại *mọi khoảnh khắc khớp lệnh* — mới đủ tư cách chứng minh bất biến rủi ro.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Hãy kiểm chứng các khía cạnh tinh tế của kế toán Monoid và quản lý lệnh treo trong `ManagedMaker`:

1. Trong `ManagedMaker::on_event`, chiến lược cộng `self.resting_bid += size` ngay khi quyết định đẩy lệnh mua vào `Vec` trả về, thay vì chờ một bản tin xác nhận từ sàn. Điều gì sẽ xảy ra nếu chiến lược dùng bản sao thực tế mà lại có thêm cơ chế **tự hủy lệnh quá hạn (*cancel/expire*)** trong bộ mô phỏng nhưng `ReplayStrategy` chưa có callback `on_cancel`?
2. Xét câu khẳng định: *"Nếu `result.last_position.quantity == 0` sau khi chạy `20.000` sự kiện với `cap = 300`, điều đó chứng tỏ chiến lược hoàn toàn tuân thủ hạn mức tồn kho."* Câu này đúng hay sai? Giải thích bằng cơ chế cụ thể trong `ch76`.
3. Nếu một chiến lược nhận được hai lần khớp ngược chiều: Mua `100` ở giá `8_400`, rồi Bán `100` ở giá `8_450`, sau đó kiểm giá trị theo `net_value(9_000)` và `net_value(8_000)`, tại sao hai giá đánh dấu `9_000` và `8_000` lại cho ra đúng cùng một con số `5_000`?

- **Phân tích**:
  1. Nếu bộ phát lại cho phép lệnh treo của ta bị **hủy hoặc hết hạn** mà không gọi một callback `on_order_cancelled` về cho `ManagedMaker`, bộ đếm `self.resting_bid` sẽ không bao giờ được trừ đi phần lệnh đã chết! Lâu dần `resting_bid` bị kẹt ở giá trị `300`, khiến `ManagedMaker` ngừng chào giá mua vĩnh viễn dù trên sổ chẳng còn lệnh nào treo. Đây chính là lý do mọi chiến lược tạo lập thị trường sản xuất đều phải có đồng bộ vòng đời lệnh đầy đủ (`on_ack`, `on_fill`, `on_cancel`, `on_reject`) kết hợp với đối chiếu định kỳ trực tiếp từ sổ lệnh.
  2. **Sai hoàn toàn.** Trong một phiên dao động tăng rồi giảm, một chiến lược có thể tích tụ `pos = +5.600` ở nửa đầu phiên khi giá rơi qua chuỗi lệnh treo, rồi lại xả hết `-5.600` ở nửa sau phiên khi giá bật tăng trở lại — đưa `last_position.quantity` về `0` lúc đóng cửa! Trên sàn thật, công ty đã bị gọi ký quỹ cưỡng bức hoặc sập cầu dao từ lúc chạm `+5.600`. Vì vậy `ReplayResult` bắt buộc phải lưu `peak_abs_position` để kiểm chứng toàn tuyến thời gian.
  3. Theo Monoid `Position`: `Position::from_fill(Buy, 8_400, 100) = (+100, -840_000)` cộng với `Position::from_fill(Sell, 8_450, 100) = (-100, +845_000)` cho `Position { quantity: 0, cash: +5_000 }`. Khi `quantity == 0`, hạng tử `self.quantity * mark_price` triệt tiêu hoàn toàn về `0` ở mọi mức giá thị trường — chứng minh vị thế phẳng (*flat*) không còn rủi ro biến động giá và mọi đồng tiền trong `cash` đều đã là lãi thực hiện ròng (`+5_000` tick).
</details>

---

### 5. Bảng Đối Chiếu Liên Ngôn Ngữ (`C / C++` vs `Python` vs `Go` vs `Rust 2024`) & Chuẩn mực `Effective Rust`

Khi xây dựng cùng một hạ tầng ghi phiên, cô lập đồng hồ ảo và mô phỏng khớp lệnh trên bốn hệ sinh thái ngôn ngữ công nghiệp phổ biến, sự khác biệt về chi phí trừu tượng, an toàn bộ nhớ và tính tất định mặc định bộc lộ rất rõ:

| Tiêu chí kỹ thuật | `C / C++` (C++20 / Quant Engine) | `Python` (CPython / Backtrader / Pandas) | `Go` (Dịch vụ sàn & Gateway) | `Rust 2024` (`ch76` — Thuần `std`) |
|---|---|---|---|---|
| **Đọc khung nhị phân & An toàn cắt cụt** | Con trỏ thô hoặc `memcpy`; đọc nhầm tệp cụt dễ gây đọc tràn bộ đệm (*out-of-bounds UB*) nếu thiếu một nhánh kiểm biên. | `struct.unpack_from(">IQ...", buf)`; an toàn biên nhưng giải mã `20.000`–`50M` khung chậm `50–100×` và tạo hàng triệu object trên heap. | `encoding/binary.BigEndian.Uint32` + `io.ReadFull`; an toàn nhưng trả lỗi qua cặp `(val, err)` rời rạc dễ quên kiểm tra. | `[u8]::try_into` sau 4 lớp kiểm biên, lỗi gói gọn trong `enum ReadError`, biên dịch ra lệnh `bswap` ngang C++ với **0 unsafe**. |
| **Cách ly Đồng hồ Ảo** | Phụ thuộc hoàn toàn kỷ luật lập trình viên (truyền `Clock&`); bất kỳ thư viện nào vẫn có thể gọi ngầm `std::chrono::steady_clock::now()`. | Thường phải dùng thư viện monkey-patch (`freezegun`) đánh tráo toàn cục `time.time()` — dễ rò rỉ hoặc làm chậm vòng lặp gấp nhiều lần. | Truyền interface `Clock`; các goroutine ngầm vẫn khó kiểm soát rẽ nhánh đồng thời nếu dùng `time.After` của hệ điều hành. | Chữ ký `&VirtualClock` ép tính chỉ-đọc ở tầng trình biên dịch (`E0596`); không dùng luồng ẩn và cô lập hoàn toàn khỏi OS clock. |
| **Tính tất định cấu trúc dữ liệu** | `std::map` (Red-Black Tree) tất định, nhưng `std::unordered_map` cũng không nên dùng khi duyệt phân bổ lệnh; dễ dính UB tràn số có dấu. | `dict` giữ thứ tự chèn (không theo khóa số), còn muốn tra mức giá nhanh phải cài thêm thư viện ngoài (`SortedDict`). | **`map` của Go cố tình ngẫu nhiên hóa thứ tự duyệt** ở mọi vòng lặp — rất dễ phá hủy tính tái lập nếu vô tình duyệt `map`. | `BTreeMap` sẵn trong `std` vừa giữ đúng thứ tự khóa tăng dần, vừa thân thiện L1 cache và **bảo đảm tái lập từng bit**. |
| **Kiểm soát mô hình & Vị thế** | `struct Position` nhẹ trên stack, nhưng phép cộng `i64` khi tràn là *Undefined Behavior* trong C++. | Số nguyên độ chính xác tùy ý không tràn nhưng mọi biến `int` đều cấp phát/tham chiếu qua hộp trên heap. | Struct giá trị nhưng thiếu `enum` tổng đại số (`MarketEvent`, `ReadError`, `ReplaySpeed`) ép vét cạn nhánh. | `Position` cài `Copy` nằm trọn `16 B` trên Stack; `match` bắt buộc vét cạn mọi `MarketEvent`, và `saturating_sub` chống tràn âm. |
| **Thông lượng quét tham số** | Đạt tốc độ trần tối đa (~vài triệu sự kiện/giây); nhưng thiếu công cụ kiểm soát rò rỉ/mượn lúc biên dịch. | Vòng lặp event-driven bằng Python thuần mất hàng chục giây cho `100.000` sự kiện; phải viết lại lõi bằng Cython/C++. | Có độ trễ dừng GC định kỳ khi giữ hàng triệu cấu trúc lệnh trong heap. | Không GC, zero-overhead monomorphization, chạy sạch `20.000` sự kiện chỉ trong vài mili-giây và chạy được ngay trên `wasm32-wasip1`. |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Duyệt `HashMap` khi phân bổ thanh khoản khớp hoặc tạo báo cáo đối chiếu**:
   - ❌ **Đối mẫu**: Dùng `HashMap<OrderId, (Side, Price, u64)>` cho `market_orders` vì tra cứu `remove(&id)` đạt $O(1)$ trung bình, rồi duyệt `market_orders.iter_mut()` trong pha xử lý `MarketEvent::Fill`. Hạt giống `RandomState` đổi thứ tự duyệt mỗi lần chạy, làm sai lệch hoàn toàn tính tái lập của bộ phát lại.
   - ✅ **Chuẩn mực**: Dùng `BTreeMap<OrderId, (Side, Price, u64)>` — thứ tự duyệt luôn tăng dần theo `OrderId` (khớp luôn cả thứ tự ưu tiên thời gian đến!), bảo đảm tái lập tuyệt đối từng bit qua mọi lần chạy và mọi nền tảng.
2. **Để chiến lược tự đọc đồng hồ hệ thống hoặc truyền `&mut VirtualClock` vào chiến lược**:
   - ❌ **Đối mẫu**: Để chiến lược gọi `Instant::now()` để tính nhịp chào giá, hoặc truyền `&mut VirtualClock` vào `on_event` khiến một chiến lược cẩu thả có thể đẩy lùi hoặc tua nhầm đồng hồ của toàn bộ bộ phát lại.
   - ✅ **Chuẩn mực**: Bộ phát lại giữ toàn quyền sở hữu đột biến lên `VirtualClock` và chỉ cấp tham chiếu bất biến `&VirtualClock` cho `ReplayStrategy::on_event` — trình biên dịch tự động chặn đứng mọi toan tính sửa đồng hồ bằng mã lỗi `E0596`.
3. **Cắt lát mảng byte trực tiếp không kiểm tra cận `length >= 8` và `b.len() >= needed`**:
   - ❌ **Đối mẫu**: Viết `let len = u32::from_be_bytes(...) as usize; let body = &b[i + 12 .. i + 4 + len];` với niềm tin rằng tệp nhị phân do chính mình ghi ra sẽ không bao giờ sai. Một lần tiến trình ghi bị tắt đột ngột đủ làm cả chương trình phân tích `panic!` và văng khỏi bộ nhớ.
   - ✅ **Chuẩn mực**: Kiểm tra tuần tự đủ 4 ngưỡng (`i + 4 > b.len()`, `length < 8`, `i + 4 + length > b.len()`, và `b.len() < needed`) rồi trả về `Result<Vec<RecordedFrame>, ReadError>` có cấu trúc.
4. **Kiểm tra giới hạn tồn kho bằng mỗi `pos.quantity` và chỉ xác nhận `last_position` cuối phiên**:
   - ❌ **Đối mẫu**: Trong chiến lược tạo lập thị trường, chỉ viết `if pos.quantity < self.max_position` và trong bài kiểm thử chỉ viết `assert!(result.last_position.quantity.abs() <= cap)` — bỏ sót toàn bộ chuỗi lệnh đang treo trên sổ và che khuất những cú nhảy vọt vị thế giữa phiên.
   - ✅ **Chuẩn mực**: Cộng dồn toàn bộ phơi bày tiềm năng `pos.quantity + resting_bid + size <= max_position` (và tương ứng bên bán) ngay tại thời điểm phát lệnh, đồng thời theo dõi và kiểm thử `result.peak_abs_position <= cap` qua toàn bộ phiên.
5. **Chốt vị trí hàng đợi tại lúc ra quyết định và cho phép lệnh khớp trước khi tới sàn**:
   - ❌ **Đối mẫu**: Ngay khi `strategy.on_event` trả về một lệnh giới hạn ở giá tốt nhất, ghi nhận ngay `queue_ahead = book.qty_at(...)` hoặc cho khớp ngay ở cùng bước thời gian với độ trễ `0` — vô tình đưa *look-ahead bias* vào kết quả backtest.
   - ✅ **Chuẩn mực**: Khởi tạo lệnh mới với cờ canh `queue_ahead: u64::MAX` và dấu thời gian `arrives_at_venue_nanos = clock.now_ns + latency.round_trip_ns(i as u64)`, chỉ chốt `queue_ahead` đúng lúc `arrives_at_venue_nanos <= clock.now_ns`, và chặn mọi phép khớp trước mốc đó.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Thay vì đổ toàn bộ `1.676` dòng của crate `ch76` thành một khối mã khổng lồ thiếu dẫn giải, năm thí nghiệm độc lập dưới đây chia nhỏ từng cơ chế cốt lõi thành các chương trình Rust 2024 thuần `std` súc tích, biên dịch và chạy ngay được để bạn quan sát tận mắt từng bất biến.

### Thí nghiệm 1: Định dạng Đóng khung Nhị phân & Phòng thủ Bản ghi Cắt cụt

Thí nghiệm này cài đặt bộ ghi và đọc khung tiền tố độ dài (`[4B len][8B ts_ns][body]`), kiểm chứng kích thước chính xác của ba loại sự kiện (`34 B`, `21 B`, `26 B`), chứng minh vòng ghi–đọc khép kín từng bit, và kiểm tra khả năng trả lỗi `TruncatedFrame` / `InvalidLength` / `UnknownEventCode` không `panic` khi cắt cụt bất kỳ từ `1` đến `12` byte cuối.

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side { Buy, Sell }

#[derive(Debug, Clone, PartialEq, Eq)]
enum Event {
    Add { id: u64, side: Side, price: i64, qty: u32 },
    Cancel { id: u64 },
    Fill { price: i64, qty: u32, agg: Side },
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Frame { ts_ns: u64, event: Event }

#[derive(Debug, PartialEq, Eq)]
enum ReadErr { Truncated, InvalidLen(u32), BadCode(u8) }

fn encode_frame(f: &Frame, out: &mut Vec<u8>) {
    let mut body = Vec::with_capacity(22);
    match f.event {
        Event::Add { id, side, price, qty } => {
            body.push(b'A');
            body.extend_from_slice(&id.to_be_bytes());
            body.push(if side == Side::Buy { b'B' } else { b'S' });
            body.extend_from_slice(&price.to_be_bytes());
            body.extend_from_slice(&qty.to_be_bytes());
        }
        Event::Cancel { id } => {
            body.push(b'X');
            body.extend_from_slice(&id.to_be_bytes());
        }
        Event::Fill { price, qty, agg } => {
            body.push(b'T');
            body.extend_from_slice(&price.to_be_bytes());
            body.extend_from_slice(&qty.to_be_bytes());
            body.push(if agg == Side::Buy { b'B' } else { b'S' });
        }
    }
    let len = (8 + body.len()) as u32;
    out.extend_from_slice(&len.to_be_bytes());
    out.extend_from_slice(&f.ts_ns.to_be_bytes());
    out.extend_from_slice(&body);
}

fn decode_all(b: &[u8]) -> Result<Vec<Frame>, ReadErr> {
    let mut frames = Vec::new();
    let mut i = 0usize;
    while i < b.len() {
        if i + 4 > b.len() { return Err(ReadErr::Truncated); }
        let len = u32::from_be_bytes(b[i..i + 4].try_into().unwrap()) as usize;
        if len < 8 { return Err(ReadErr::InvalidLen(len as u32)); }
        if i + 4 + len > b.len() { return Err(ReadErr::Truncated); }
        let ts_ns = u64::from_be_bytes(b[i + 4..i + 12].try_into().unwrap());
        let body = &b[i + 12..i + 4 + len];
        if body.is_empty() { return Err(ReadErr::Truncated); }
        let need = match body[0] { b'A' => 22, b'X' => 9, b'T' => 14, x => return Err(ReadErr::BadCode(x)) };
        if body.len() < need { return Err(ReadErr::Truncated); }
        let event = match body[0] {
            b'A' => Event::Add {
                id: u64::from_be_bytes(body[1..9].try_into().unwrap()),
                side: if body[9] == b'B' { Side::Buy } else { Side::Sell },
                price: i64::from_be_bytes(body[10..18].try_into().unwrap()),
                qty: u32::from_be_bytes(body[18..22].try_into().unwrap()),
            },
            b'X' => Event::Cancel { id: u64::from_be_bytes(body[1..9].try_into().unwrap()) },
            _ => Event::Fill {
                price: i64::from_be_bytes(body[1..9].try_into().unwrap()),
                qty: u32::from_be_bytes(body[9..13].try_into().unwrap()),
                agg: if body[13] == b'B' { Side::Buy } else { Side::Sell },
            },
        };
        frames.push(Frame { ts_ns, event });
        i += 4 + len;
    }
    Ok(frames)
}

fn main() {
    let sample = vec![
        Frame { ts_ns: 1_000, event: Event::Add { id: 1, side: Side::Buy, price: 8_400, qty: 200 } },
        Frame { ts_ns: 2_000, event: Event::Cancel { id: 1 } },
        Frame { ts_ns: 3_000, event: Event::Fill { price: 8_410, qty: 50, agg: Side::Buy } },
    ];
    let mut buf = Vec::new();
    for f in &sample { encode_frame(f, &mut buf); }
    assert_eq!(buf.len(), 34 + 21 + 26); // Tổng đúng 81 byte!
    assert_eq!(decode_all(&buf), Ok(sample));

    for cut in 1..=12 {
        assert_eq!(decode_all(&buf[..buf.len() - cut]), Err(ReadErr::Truncated));
    }
    assert_eq!(decode_all(&[0, 0, 0, 5, 1, 2, 3, 4, 5]), Err(ReadErr::InvalidLen(5)));
    println!("Thí nghiệm 1 OK: 3 khung = {} B, đọc lại khép kín và chống cắt cụt an toàn!", buf.len());
}
```

### Thí nghiệm 2: Đồng hồ Ảo Đơn điệu & Bất biến Kết quả Khi Tua nhanh

Thí nghiệm thứ hai chứng minh hai tính chất sống còn của đồng hồ ảo: (1) `VirtualClock::advance` từ chối mọi dấu thời gian lùi do gói tin đến muộn, và (2) cùng một chuỗi dấu thời gian kết hợp với một bộ đếm sự kiện chỉ đọc `&VirtualClock` luôn cho kết quả phát lại y hệt qua cả năm chế độ `ReplaySpeed`, bất kể `wall_delay` bị nén từ `1,5 s` xuống `0 ns`.

```rust
#[derive(Debug, Clone, Copy)]
struct VirtualClock { now_ns: u64 }

impl VirtualClock {
    fn new(start: u64) -> Self { Self { now_ns: start } }
    fn advance(&mut self, ns: u64) { if ns > self.now_ns { self.now_ns = ns; } }
}

#[derive(Debug, Clone, Copy)]
enum ReplaySpeed { RealTime, Factor(f64), AsFastAsPossible }

impl ReplaySpeed {
    fn wall_delay(self, gap_ns: u64) -> u64 {
        match self {
            ReplaySpeed::RealTime => gap_ns,
            ReplaySpeed::Factor(h) if h > 0.0 => (gap_ns as f64 / h) as u64,
            _ => 0,
        }
    }
}

fn simulate_clock(timestamps: &[u64], speed: ReplaySpeed) -> (u64, u64, Vec<u64>) {
    let mut clock = VirtualClock::new(timestamps[0]);
    let mut prev = clock.now_ns;
    let mut real_wait = 0u64;
    let mut triggered_at = Vec::new();
    let mut last_bucket = clock.now_ns / 500_000_000;

    for &ts in timestamps {
        real_wait += speed.wall_delay(ts.saturating_sub(prev));
        prev = prev.max(ts);
        clock.advance(ts); // Bỏ qua gói đến muộn có ts < clock.now_ns!
        let bucket = clock.now_ns / 500_000_000;
        if bucket > last_bucket {
            last_bucket = bucket;
            triggered_at.push(clock.now_ns);
        }
    }
    (clock.now_ns - timestamps[0], real_wait, triggered_at)
}

fn main() {
    let mut c = VirtualClock::new(1_000);
    c.advance(400); // Gói cũ đi vòng không được làm đồng hồ chạy lùi
    assert_eq!(c.now_ns, 1_000);

    // Chuỗi sự kiện trải dài 1,5 giây ảo (có xen 1 gói trễ `600_000_000` sau `900_000_000`)
    let ts = [0u64, 300_000_000, 900_000_000, 600_000_000, 1_200_000_000, 1_500_000_000];
    let (vt_rt, wait_rt, trig_rt) = simulate_clock(&ts, ReplaySpeed::RealTime);
    let (vt_10x, wait_10x, trig_10x) = simulate_clock(&ts, ReplaySpeed::Factor(10.0));
    let (vt_afap, wait_afap, trig_afap) = simulate_clock(&ts, ReplaySpeed::AsFastAsPossible);

    assert_eq!(ReplaySpeed::Factor(0.0).wall_delay(1_000), 0); // An toàn chia cho 0
    assert_eq!((vt_rt, trig_rt.clone()), (vt_10x, trig_10x.clone()));
    assert_eq!((vt_10x, trig_10x), (vt_afap, trig_afap));
    assert_eq!(wait_rt, 1_500_000_000);
    assert_eq!(wait_10x, 150_000_000);
    assert_eq!(wait_afap, 0);
    println!("Thí nghiệm 2 OK: thời gian ảo {} ms không đổi khi nén chờ thực từ 1.500 ms -> 0 ms!", vt_afap / 1_000_000);
}
```

### Thí nghiệm 3: Đường bay Độ trễ & Khóa Vị trí Hàng đợi Lúc Tới Sàn

Thí nghiệm này dựng một cuộc đua giữa hai lệnh đặt mua cùng lúc tại `t = 1.000 ns` ở giá `8_400`: một lệnh từ máy thuê đặt cạnh sàn (`colocated`, khứ hồi `13.000–15.000 ns`) và một lệnh gửi qua mạng công cộng (`over_internet`, khứ hồi `20–25 ms`). Trong lúc lệnh bay, hai sự kiện xảy ra tại `t = 50.000 ns` và `t = 1.000.000 ns` (trước khi lệnh qua Internet tới nơi) làm thay đổi hoàn toàn cơ hội khớp lệnh — minh họa trực tiếp lý do `queue_ahead` phải chốt lúc cập bến `arrives_at_venue_nanos`.

```rust
#[derive(Clone, Copy)]
struct LatencyModel { in_ns: u64, out_ns: u64, jitter_ns: u64 }

impl LatencyModel {
    fn round_trip_ns(&self, nonce: u64) -> u64 {
        let d = if self.jitter_ns == 0 { 0 } else { (nonce.wrapping_mul(2654435761) >> 32) % self.jitter_ns };
        self.in_ns + self.out_ns + d
    }
}

struct Order { arrives_ns: u64, queue_ahead: u64, remaining: u32, filled: u32 }

fn run_race(latency: LatencyModel) -> (u64, u32) {
    let mut book_qty_at_8400 = 100u64;
    let mut our = Order { arrives_ns: 1_000 + latency.round_trip_ns(0), queue_ahead: u64::MAX, remaining: 100, filled: 0 };

    // Các sự kiện sau khi ta gửi lệnh lúc t = 1_000:
    // (t = 50_000: khớp 150; t = 500_000: thêm thanh khoản 500 đứng chen; t = 1_000_000: khớp 150)
    for (ts_ns, kind, qty) in [(50_000u64, "FILL", 150u64), (500_000, "ADD", 500), (30_000_000, "ADD", 0)] {
        if our.arrives_ns <= ts_ns && our.queue_ahead == u64::MAX {
            our.queue_ahead = book_qty_at_8400; // Chốt đúng lúc cập bến!
        }
        match kind {
            "ADD" => book_qty_at_8400 += qty,
            "FILL" => {
                book_qty_at_8400 = book_qty_at_8400.saturating_sub(qty);
                if our.arrives_ns <= ts_ns && our.remaining > 0 {
                    let mut left = qty;
                    let ahead_used = left.min(our.queue_ahead);
                    our.queue_ahead -= ahead_used;
                    left -= ahead_used;
                    if our.queue_ahead == 0 && left > 0 {
                        let fill = left.min(our.remaining as u64) as u32;
                        our.filled += fill;
                        our.remaining -= fill;
                    }
                }
            }
            _ => {}
        }
    }
    (our.queue_ahead, our.filled)
}

fn main() {
    let colo = LatencyModel { in_ns: 5_000, out_ns: 8_000, jitter_ns: 2_000 };
    let inet = LatencyModel { in_ns: 8_000_000, out_ns: 12_000_000, jitter_ns: 5_000_000 };

    let (ahead_colo, fill_colo) = run_race(colo);
    let (ahead_inet, fill_inet) = run_race(inet);

    // Colocated tới ở ~13 µs < 50 µs: chốt queue_ahead=100, khớp 50 ngay tại t=50 µs!
    assert_eq!((ahead_colo, fill_colo), (0, 50));
    // Internet tới ở ~20 ms: lỡ nhịp khớp lúc 50 µs, kẹt sau 500 đơn vị mới thêm lúc 500 µs!
    assert_eq!((ahead_inet, fill_inet), (500, 0));
    println!("Thí nghiệm 3 OK: đặt cạnh sàn khớp {fill_colo}, qua Internet trượt nhịp (queue_ahead={ahead_inet}, khớp={fill_inet})!");
}
```

### Thí nghiệm 4: Bẫy `HashMap` Phá Tính Tất Định vs `BTreeMap` & Sổ Chéo Do Thiếu `CancelOrder`

Thí nghiệm thứ tư chứng minh trực diện hai trong năm lỗi thật của `ch76`: (1) `BTreeMap` luôn phân bổ một bản tin khớp một phần cho đúng cùng một tập `OrderId` tăng dần trong mọi lần chạy, khác hẳn `HashMap` có thứ tự duyệt phụ thuộc `RandomState` từng tiến trình; và (2) bỏ qua `CancelOrder` làm sổ lệnh bị chéo (`best_bid >= best_ask`), khiến chiến lược buộc phải đứng ngoài thị trường.

```rust
use std::collections::{BTreeMap, HashMap};

fn main() {
    // 1. Tính tất định khi phân bổ khối lượng khớp một phần ở cùng mức giá
    let mut btree: BTreeMap<u64, u64> = BTreeMap::from([(101, 100), (102, 100), (103, 100)]);
    let mut left = 150u64;
    let mut drained_order = Vec::new();
    for (&id, qty) in btree.iter_mut() {
        if left == 0 { break; }
        let take = left.min(*qty);
        *qty -= take;
        left -= take;
        drained_order.push((id, take));
    }
    assert_eq!(drained_order, vec![(101, 100), (102, 50)]); // Luôn tất định 101 rồi 102!

    // Minh họa sự khác biệt: HashMap không cam kết thứ tự duyệt theo khóa!
    let hmap: HashMap<u64, u64> = HashMap::from([(101, 100), (102, 100), (103, 100)]);
    let h_keys: Vec<u64> = hmap.keys().copied().collect();
    assert_eq!(h_keys.len(), 3); // Thứ tự h_keys đổi ngẫu nhiên giữa các lần chạy thực!

    // 2. Bỏ qua CancelOrder gây sổ chéo
    let mut bids_no_cancel: BTreeMap<i64, u64> = BTreeMap::new();
    let mut asks: BTreeMap<i64, u64> = BTreeMap::new();
    // Khởi đầu: Mua #1 ở 8410, sau đó hủy #1 rồi có người bán mới ở 8400
    bids_no_cancel.insert(-8410, 100);
    asks.insert(8400, 100);
    let best_bid = -bids_no_cancel.keys().next().unwrap();
    let best_ask = *asks.keys().next().unwrap();
    assert!(best_bid >= best_ask, "quên hủy #1 làm sổ bị chéo ({best_bid} >= {best_ask})!");

    // Bản đúng: xóa #1 khi xử lý CancelOrder → sổ thông thoáng trở lại
    bids_no_cancel.remove(&-8410);
    bids_no_cancel.insert(-8390, 100);
    let clean_bid = -bids_no_cancel.keys().next().unwrap();
    assert!(clean_bid < best_ask);
    println!("Thí nghiệm 4 OK: BTreeMap giữ thứ tự tất định {drained_order:?}; xử lý hủy loại bỏ sổ chéo ({clean_bid} < {best_ask})!");
}
```

### Thí nghiệm 5: Đại số Vị thế `Position` Monoid & Phơi bày Tồn kho `NaiveMaker` vs `ManagedMaker`

Thí nghiệm cuối cùng xác minh tính chất Monoid của `Position` (đơn vị, kết hợp và định giá theo giá đánh dấu) rồi cho `NaiveMaker` và `ManagedMaker` cùng chạy qua một chuỗi `4` nhịp chào giá ở `cap = 200`, `size = 100` trước khi thị trường quét sạch toàn bộ lệnh mua đang treo — chứng minh tại sao thiếu biến đếm `resting_bid` tất yếu dẫn tới vỡ trần rủi ro.

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Position { quantity: i64, cash: i64 }

impl Position {
    fn compose(self, other: Self) -> Self {
        Self { quantity: self.quantity + other.quantity, cash: self.cash + other.cash }
    }
    fn from_buy(price: i64, qty: i64) -> Self { Self { quantity: qty, cash: -price * qty } }
    fn from_sell(price: i64, qty: i64) -> Self { Self { quantity: -qty, cash: price * qty } }
    fn net_value(self, mark: i64) -> i64 { self.cash + self.quantity * mark }
}

fn main() {
    let p1 = Position::from_buy(8_400, 100);
    let p2 = Position::from_sell(8_420, 100);
    let p3 = Position::from_buy(8_410, 50);
    assert_eq!(p1.compose(Position::default()), p1);
    assert_eq!(p1.compose(p2).compose(p3), p1.compose(p2.compose(p3)));
    assert_eq!(p1.compose(p2).net_value(9_000), 2_000); // Vị thế phẳng: lãi không phụ thuộc mark!

    let cap = 200i64;
    let size = 100i64;
    // Chuỗi 4 nhịp giá trước khi bên bán xả hàng khớp sạch lệnh mua đang treo:
    let (mut naive_pos, mut naive_resting) = (Position::default(), 0i64);
    let (mut mgd_pos, mut mgd_resting) = (Position::default(), 0i64);

    for _step in 0..4 {
        if naive_pos.quantity < cap { naive_resting += size; } // Sai: không đếm `naive_resting`!
        if mgd_pos.quantity + mgd_resting + size <= cap { mgd_resting += size; }
    }
    // Thị trường sập, khớp toàn bộ các lệnh mua đang treo:
    naive_pos = naive_pos.compose(Position::from_buy(8_400, naive_resting));
    mgd_pos = mgd_pos.compose(Position::from_buy(8_400, mgd_resting));

    assert_eq!(naive_pos.quantity, 400); // Vượt trần gấp đôi!
    assert_eq!(mgd_pos.quantity, 200);   // Giữ chuẩn trần 200!
    println!("Thí nghiệm 5 OK: Naive vọt lên {} (vỡ trần {cap}), Managed dừng đúng ở {}!", naive_pos.quantity, mgd_pos.quantity);
}
```

> **Mã nguồn dự án hoàn chỉnh ([code/ch76/src/main.rs](./code/ch76/src/main.rs))**: Triển khai trọn vẹn cả tám khu vực của hệ thống phục dựng phiên (`SessionRecorder`, `VirtualClock`, `ReplaySpeed`, `LatencyModel`, `ReducedBook`, `OurOrder`/`OurFill`/`Position`/`ReplayStrategy`, `Replayer`, `NaiveMaker`/`ManagedMaker`/`SitOut`, và bộ sinh phiên tự kiểm soát sổ `gen_recorded_session`) với `#![forbid(unsafe_code)]`, `0` phụ thuộc ngoài, không `#[allow(dead_code)]`, tương thích hoàn toàn với `wasm32-wasip1`, kèm **`33` bài kiểm thử đơn vị tất định**. Chạy kiểm chứng toàn bộ từ thư mục `code/` bằng `cargo run -p ch76` và `cargo test -p ch76` (hoặc kiểm thử độc lập bằng `rustc --edition 2024 --test -D warnings code/ch76/src/main.rs`).

### Giải phẫu Kiến trúc Crate `ch76` & Bất biến Kỹ thuật

Để bạn dễ đối chiếu từng đoạn mã trong `1.676` dòng của [code/ch76/src/main.rs](./code/ch76/src/main.rs) với các nguyên lý vừa phân tích, toàn bộ crate được chia thành tám phần nối tiếp nhau chặt chẽ và bảo vệ bởi `33` bài kiểm thử:

1. **Khu vực 1 — Định dạng Bản ghi (`Price`, `Quantity`, `OrderId`, `Side`, `MarketEvent`, `RecordedFrame`, `ReadError`, `SessionRecorder`, `encode_event`, `decode_event`)**:
   - Đóng gói khung `[4B len BE][8B ts_ns BE][body]` không phụ thuộc giao thức đích; cung cấp `duration_nanos()`, `byte_len()`, và `read_back()`.
   - Được canh gác bởi **`8` unit tests**: vòng ghi–đọc `2.000` sự kiện khớp từng bit, mọi loại sự kiện (kể cả giá âm `-7`), cắt cụt `1..12` byte cuối không `panic`, từ chối độ dài `< 8`, từ chối mã loại lạ `b'?'`, bản ghi rỗng, kiểm tra kích thước khung chính xác `34/21/26 B`, và chứng minh dung lượng `< 2 GB` cho phiên `50 triệu` sự kiện.
2. **Khu vực 2 — Đồng hồ Ảo & Tốc độ Phát (`VirtualClock`, `ReplaySpeed`)**:
   - Đảm bảo tính đơn điệu thời gian ảo (`advance`, `advance_by`) và ánh xạ `wall_delay` qua `RealTime`, `Factor(f64)`, `AsFastAsPossible`.
   - Được canh gác bởi **`3` unit tests**: đồng hồ không chạy lùi khi gặp dấu thời gian cũ, `wall_delay` chia chính xác (kể cả `Factor(0.5)` và bảo vệ `Factor(0.0)`), và kết quả phát lại (`fills` + `virtual_time_nanos`) bất biến qua mọi tốc độ tua nhanh.
3. **Khu vực 3 — Mô hình Độ trễ Tất định (`LatencyModel`)**:
   - Cung cấp ba cấu hình (`no_latency`, `colocated`, `over_internet`) cùng hàm `round_trip_ns(nonce)` dùng băm nhân Knuth.
   - Được canh gác bởi **`3` unit tests**: tất định tuyệt đối theo số thứ tự `nonce`, dao động luôn nằm gọn trong nửa khoảng `[in+out, in+out+jitter)`, và chứng minh máy đặt cạnh sàn vượt trội qua Internet hơn `100×`.
4. **Khu vực 4 — Sổ lệnh Rút gọn (`ReducedBook`)**:
   - Dùng hai `BTreeMap<Price, u64>` (`bids` dùng khóa đảo dấu `-g`, `asks` dùng `+g`) cùng tự động xóa nút khi khối lượng chạm `0`.
   - Được canh gác bởi **`1` unit test**: xác nhận `best_bid`, `best_ask`, và xóa sạch mức giá rỗng sau khi `reduce`.
5. **Khu vực 5 — Lệnh Mô phỏng, Vị thế Monoid & Hợp đồng Chiến lược (`OurOrder`, `OurFill`, `Position`, `ReplayStrategy`)**:
   - Tách riêng `queue_ahead` + `arrives_at_venue_nanos`, cài đặt Monoid `Position` (`compose`, `from_fill`, `net_value`), và định nghĩa giao diện bất biến `&VirtualClock` cho chiến lược.
   - Được canh gác bởi **`2` unit tests**: kiểm chứng hai tiên đề Monoid (kết hợp + đơn vị) và bài toán kế toán mua thấp bán cao.
6. **Khu vực 6 — Động cơ Phát lại (`ReplayResult`, `Replayer`)**:
   - Điều phối vòng lặp ba pha trên `frames`, theo dõi `market_orders` bằng `BTreeMap`, chốt `queue_ahead` lúc cập bến, tiêu thụ hàng đợi trước khi khớp `OurOrder`, và ghi nhận `peak_abs_position`.
   - Được canh gác bởi **`9` unit tests**: **sổ phát lại không bao giờ bị chéo trên `20.000` sự kiện**, nhà tạo lập chào giá năng động thay vì đứng ngoài (`orders_sent > 400`, `filled_orders > 100`), lệnh hủy xóa thật thanh khoản, **tái lập tuyệt đối 3 lần chạy giống hệt nhau**, chiến lược đứng ngoài cho `0` lệnh & `0` PnL, **lệnh không bao giờ khớp trước `arrives_at_venue_nanos`**, độ trễ lớn làm giảm số lần khớp, vị thế cuối bằng tổng mọi `OurFill`, và mọi `OurFill` đều hợp lệ.
7. **Khu vực 7 — Bộ ba Chiến lược Mẫu (`NaiveMaker`, `ManagedMaker`, `SitOut`)**:
   - Đặt bản sai `NaiveMaker` cạnh bản đúng `ManagedMaker` (cộng `resting_bid` / `resting_ask` khi kiểm tra trần và trừ lại trong `on_fill`) cùng `SitOut` làm đường cơ sở kiểm chứng không giao dịch.
   - Được canh gác bởi **`5` unit tests**: chứng minh `NaiveMaker` cố ý vỡ trần `cap = 300`, chứng minh `ManagedMaker` giữ `peak_abs_position <= cap` trên `cap = 300` và qua tất cả `5` hạt giống `[1, 7, 23, 42, 2024]`, đồng thời xác minh chiến lược đứng ngoài khi sổ chéo hoặc rỗng.
8. **Khu vực 8 — Bộ sinh Phiên Thực tế & Chương trình Thực nghiệm (`gen_recorded_session`, `main`)**:
   - Dùng LCG 64-bit kết hợp `live: BTreeMap` và `age: VecDeque` để hủy đúng lệnh sống cũ nhất, chặn trần `120` lệnh sống, tránh đặt vượt giá bên kia và chỉ khớp trên thanh khoản thực.
   - Được canh gác bởi **`2` unit tests**: tính tất định + đơn điệu nghiêm ngặt của dấu thời gian, và bao phủ đủ ba loại sự kiện (`AddOrder > Fill`, `CancelOrder > 0`). Khi chạy `cargo run -p ch76`, chương trình in trọn vẹn 6 bước thí nghiệm từ định dạng `28,15` B/sự kiện (`5,231 s`), nén thời gian chờ xuống `0,0000 s`, sụt giảm lãi qua Internet (`64.800` → `51.500` tick), vỡ trần tồn kho (`5.600` vs `200`), đến xác nhận tái lập `true`.

---

## Bảng tra cứu lỗi biên dịch & Chẩn đoán `rustc` (`E0xxx`)

Khi chuyển sang Rust 2024 để viết bộ giải mã khung nhị phân, vòng lặp khớp lệnh trên `BTreeMap` và bảo vệ tính chỉ-đọc của đồng hồ ảo, trình biên dịch `rustc` phát hiện ngay tại thời điểm biên dịch năm lỗi thiết kế phổ biến nhất:

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân trong bộ ghi & phát lại phiên | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **E0308** | ``expected `[u8; 4]`, found `[u8]` `` | Truyền trực tiếp lát cắt `b[0..4]` vào `u32::from_be_bytes` hoặc `u64::from_be_bytes`, vốn yêu cầu mảng độ dài tĩnh ở thời điểm biên dịch. | Kiểm tra biên trước (`i + 4 <= b.len()`), rồi chuyển đổi lát cắt sang mảng bằng `b[i..i + 4].try_into().unwrap()` hoặc `.try_into().map_err(...)?`. |
| **E0502** | ``cannot borrow `*orders` as mutable because it is also borrowed as immutable`` | Vừa duyệt `market_orders.iter_mut()` trong pha xử lý `MarketEvent::Fill`, vừa gọi `market_orders.remove(&m)` ngay trong thân vòng lặp. | Thu thập các `OrderId` đã cạn khối lượng vào `to_remove: Vec<OrderId>` cục bộ, kết thúc vòng lặp duyệt rồi mới xóa khỏi `BTreeMap`. |
| **E0499** | ``cannot borrow `*self` as mutable more than once at a time`` | Gói cả `book` và `strategy` hoặc `counter` vào một struct ngữ cảnh rồi gọi đồng thời hai phương thức `&mut self` như `self.book_mut()` và `self.counter_mut()`. | Mượn rời rạc trực tiếp từng trường (`&mut self.book`, `&mut self.orders`) để NLL phân tách được các trường, hoặc tách biến cục bộ / tham số `&mut dyn ReplayStrategy` như `Replayer::run`. |
| **E0596** | ``cannot borrow `*clock` as mutable, as it is behind a `&` reference`` | Chiến lược cố gọi `clock.advance(...)` thông qua tham chiếu bất biến `&VirtualClock` được truyền vào `ReplayStrategy::on_event`. | Giữ nguyên chữ ký `&VirtualClock` (nếu viết chiến lược, chỉ đọc `clock.now_ns` — đây là rào chắn kiến trúc bảo vệ tính tái lập!). |
| **E0382** | `use of moved value: frame` | Truyền một `RecordedFrame` (chứa `MarketEvent`, không cài `Copy`) theo giá trị vào hai nơi tiêu thụ liên tiếp (như vừa ghi đĩa vừa đẩy sang bộ phát lại). | Đổi hàm tiêu thụ nhận tham chiếu `&RecordedFrame` hoặc lát cắt `&[RecordedFrame]` (như `SessionRecorder::record(&mut self, k: &RecordedFrame)` và `Replayer::run(&self, frames: &[RecordedFrame], ...)`). |

### Chẩn đoán Thực tế từ `rustc --edition 2024`

Khi biên dịch đoạn mã minh họa nhóm lỗi đọc lát cắt độ dài động (`E0308`), xóa phần tử ngay khi đang duyệt `BTreeMap` (`E0502`) và mượn kép phương thức `&mut self` (`E0499`):

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (dùng `rust,ignore` để minh họa chẩn đoán):
use std::collections::BTreeMap;

fn read_frame_len(b: &[u8]) -> u32 {
    u32::from_be_bytes(b[0..4])
}

fn consume_resting(orders: &mut BTreeMap<u64, u64>) {
    for (&id, &qty) in orders.iter() {
        if qty == 0 {
            orders.remove(&id);
        }
    }
}

struct ReplayCtx {
    book: BTreeMap<i64, u64>,
    orders_sent: u64,
}
impl ReplayCtx {
    fn book_mut(&mut self) -> &mut BTreeMap<i64, u64> { &mut self.book }
    fn counter_mut(&mut self) -> &mut u64 { &mut self.orders_sent }
    fn step(&mut self) {
        let b = self.book_mut();
        let c = self.counter_mut();
        *c += b.len() as u64;
    }
}

fn main() {
    let mut m = BTreeMap::new();
    consume_resting(&mut m);
    let _ = read_frame_len(&[0, 0, 0, 10]);
    let mut ctx = ReplayCtx { book: BTreeMap::new(), orders_sent: 0 };
    ctx.step();
}
```

Đầu ra chẩn đoán thu được trực tiếp từ `rustc --edition 2024`:

```text
error[E0308]: mismatched types
    --> <anon>:4:24
     |
   4 |     u32::from_be_bytes(b[0..4])
     |     ------------------ ^^^^^^^ expected `[u8; 4]`, found `[u8]`
     |     |
     |     arguments to this function are incorrect
     |
note: associated function defined here
    --> library/core/src/num/uint_macros.rs:4109:22
     |
4109 |   ...   pub const fn from_be_bytes(bytes: [u8; size_of::<Self>()]) -> ...
     |                      ^^^^^^^^^^^^^

error[E0502]: cannot borrow `*orders` as mutable because it is also borrowed as immutable
  --> <anon>:10:13
   |
 8 |       for (&id, &qty) in orders.iter() {
   |       -                  -------------
   |       |                  |
   |       |                  immutable borrow occurs here
   |  _____|                  immutable borrow later used here
   | |
 9 | |         if qty == 0 {
10 | |             orders.remove(&id);
   | |             ^^^^^^^^^^^^^^^^^^ mutable borrow occurs here
11 | |         }
12 | |     }
   | |_____- this for loop borrows `*orders` immutably, preventing mutation within its body
   |
   = help: consider using an index-based loop instead, or collecting modifications into a separate collection

error[E0499]: cannot borrow `*self` as mutable more than once at a time
  --> <anon>:24:17
   |
23 |         let b = self.book_mut();
   |                 ---- first mutable borrow occurs here
24 |         let c = self.counter_mut();
   |                 ^^^^ second mutable borrow occurs here
25 |         *c += b.len() as u64;
   |               - first borrow later used here
```

Tương tự, trình biên dịch lập tức bảo vệ tính toàn vẹn của đồng hồ ảo (`E0596`) và quyền sở hữu khung sự kiện (`E0382`) qua đoạn mã minh họa thứ hai:

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (cố sửa đồng hồ ảo `&VirtualClock` & di chuyển `RecordedFrame`):
struct VirtualClock { now_ns: u64 }
impl VirtualClock {
    fn advance(&mut self, ns: u64) { if ns > self.now_ns { self.now_ns = ns; } }
}

#[derive(Clone)]
enum MarketEvent { CancelOrder { id: u64 } }

struct RecordedFrame { timestamp_nanos: u64, event: MarketEvent }

fn strategy_try_forge_clock(clock: &VirtualClock) {
    clock.advance(999_999);
}

fn archive_sink(_f: RecordedFrame) {}
fn audit_sink(_f: RecordedFrame) {}

fn main() {
    let clk = VirtualClock { now_ns: 100 };
    strategy_try_forge_clock(&clk);

    let frame = RecordedFrame {
        timestamp_nanos: 100,
        event: MarketEvent::CancelOrder { id: 1 },
    };
    archive_sink(frame);
    audit_sink(frame);
}
```

Đầu ra chẩn đoán thu được trực tiếp từ `rustc --edition 2024`:

```text
error[E0596]: cannot borrow `*clock` as mutable, as it is behind a `&` reference
  --> <anon>:12:5
   |
12 |     clock.advance(999_999);
   |     ^^^^^ `clock` is a `&` reference, so it cannot be borrowed as mutable
   |
help: consider changing this to be a mutable reference
   |
11 | fn strategy_try_forge_clock(clock: &mut VirtualClock) {
   |                                     +++

error[E0382]: use of moved value: `frame`
  --> <anon>:27:16
   |
22 |     let frame = RecordedFrame {
   |         ----- move occurs because `frame` has type `RecordedFrame`, which does not implement the `Copy` trait
...
26 |     archive_sink(frame);
   |                  ----- value moved here
27 |     audit_sink(frame);
   |                ^^^^^ value used here after move
   |
note: consider changing this parameter type in function `archive_sink` to borrow instead if owning the value isn't necessary
  --> <anon>:15:21
   |
15 | fn archive_sink(_f: RecordedFrame) {}
   |    ------------     ^^^^^^^^^^^^^ this parameter takes ownership of the value
   |    |
   |    in this function
```

Lưu ý lời khuyên từ góc độ thiết kế đối với gợi ý `help:` của `E0596`: trình biên dịch gợi ý đổi chữ ký thành `&mut VirtualClock` *nếu* bạn thực sự muốn hàm đó sửa đồng hồ, nhưng trong thiết kế phòng thí nghiệm phát lại của Chương 76, chữ ký `&VirtualClock` là **hợp đồng bảo mật cố ý** — lỗi `E0596` nhắc lập trình viên chiến lược rằng thời gian thuộc quyền kiểm soát độc quyền của `Replayer`, không phải của chiến lược!

---

## Tóm tắt chương & Bài tập rèn luyện

### 5 Điểm cốt lõi cần ghi nhớ

1. **Backtest trên nến bỏ qua thứ tự hàng đợi và độ trễ bay**: Chỉ phục dựng phiên theo từng thông điệp nhị phân (`[4B len][8B ts_ns][body]`) mới tái tạo chính xác cấu trúc sổ lệnh, chi phí xếp hàng `queue_ahead`, và giúp phát hiện sớm bản ghi bị cắt cụt thông qua `Result` mà không `panic`.
2. **Đồng hồ ảo (`&VirtualClock`) phải là nguồn thời gian duy nhất**: Tách rời hoàn toàn `VirtualClock` khỏi đồng hồ tường giúp tua nhanh hàng nghìn lần (`AsFastAsPossible`) mà kết quả khớp lệnh và vị thế giữ nguyên từng bit; mọi lời gọi `Instant::now()` lọt vào chiến lược đều phá hủy tính tái lập.
3. **Độ trễ khứ hồi và thời điểm chốt hàng đợi chống nhìn trộm tương lai**: Chốt `queue_ahead` đúng khoảnh khắc `arrives_at_venue_nanos <= clock.now_ns` (thay vì lúc quyết định) và cấm khớp lệnh trước thời điểm đó loại bỏ hoàn toàn lợi nhuận ảo không tồn tại ngoài thực tế.
4. **`BTreeMap` và xử lý đủ mọi loại thông điệp bảo vệ tính tất định và sức khỏe sổ**: Bỏ sót `CancelOrder` hoặc hủy bừa theo ID ngẫu nhiên làm sổ bị chéo vĩnh viễn; duyệt `HashMap` trong pha phân bổ khớp phá hỏng tính tái lập do hạt giống `RandomState` ngẫu nhiên của Rust.
5. **Kiểm soát tồn kho phải cộng cả lệnh đang treo và đo đỉnh `peak_abs_position`**: Chiến lược chỉ kiểm tra vị thế đã khớp (`NaiveMaker`) sẽ vỡ trần gấp hàng chục lần khi thị trường quét qua chuỗi lệnh treo; chỉ `ManagedMaker` cộng dồn `resting_bid` / `resting_ask` cùng kiểm thử `peak_abs_position` qua toàn tuyến mới giữ được kỷ luật rủi ro.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Bộ kiểm định Tính Tất Định Bằng Băm FNV-1a `hash_fills` & `verify_deterministic_replay`)**:
   Sử dụng `OurFill`, `RecordedFrame`, `LatencyModel`, `ReplaySpeed`, `Replayer`, `ReplayStrategy`, `ManagedMaker`, và `gen_recorded_session` của crate `ch76`:
   - Viết hàm `pub fn hash_fills(fills: &[OurFill]) -> u64` tính mã băm FNV-1a 64-bit (`offset = 0xcbf29ce484222325`, `prime = 0x100000001b3`) lần lượt trên mọi trường của từng `OurFill` (`order_id`, `timestamp_nanos`, `side`, `price`, `quantity`).
   - Viết hàm `pub fn verify_deterministic_replay<S, F>(frames: &[RecordedFrame], latency: LatencyModel, mut mk_strategy: F) -> Result<u64, String>` chạy bộ phát lại hai lần với hai tốc độ khác nhau (`ReplaySpeed::AsFastAsPossible` và `ReplaySpeed::Factor(10.0)`), đối chiếu `fills`, `last_position`, `peak_abs_position`, cùng chữ ký băm `hash_fills`, trả về `Ok(digest)` nếu khớp tuyệt đối hoặc `Err(...)` nêu rõ sai lệch.
   - Viết `#[test]` và `fn main()` xác minh `ManagedMaker` đạt tính tất định tuyệt đối trên `10.000` sự kiện, đồng thời kiểm tra rằng thay đổi một `OurFill` đơn lẻ (dù chỉ `1` đơn vị khối lượng hoặc `1` nanosecond) đều làm thay đổi `hash_fills`.

2. **Bài tập 2 (Trung bình — Mô hình Tác động Thị trường Căn bậc hai `ImpactModel` & Chi phí Chia nhỏ TWAP)**:
   Sử dụng `Price` và `Side` của crate `ch76`:
   - Xây dựng `pub struct ImpactModel { pub temporary_coef: f64, pub permanent_fraction: f64, pub daily_volume: f64 }`.
   - Cài đặt các phương thức:
     - `pub fn impact_bps(&self, quantity: u64) -> f64` tính tác động tạm thời theo quy luật căn bậc hai (basis points): $\text{coef} \cdot \sqrt{Q / V_{\text{day}}} \cdot 10\,000$ (trả về `0.0` nếu `daily_volume <= 0.0`).
     - `pub fn fill_price(&self, quoted_price: Price, side: Side, quantity: u64) -> Price` tính giá khớp thực tế sau tác động bất lợi (mua đẩy giá lên, bán đẩy giá xuống).
     - `pub fn permanent_shift(&self, quoted_price: Price, quantity: u64) -> f64` tính phần dịch chuyển giá vĩnh viễn theo `permanent_fraction`.
     - `pub fn split_execution_cost(&self, quoted_price: Price, total_qty: u64, slices: u64) -> f64` tính tổng chi phí tác động tạm thời theo đơn vị tick khi chia `total_qty` thành `slices` phần bằng nhau (giả định tác động tạm thời kịp hồi giữa các lát cắt).
   - Viết `#[test]` và `fn main()` chứng minh: khi chia một lệnh lớn thành `4` lát cắt đều nhau, tổng chi phí tác động tạm thời giảm đúng còn một nửa ($\frac{1}{\sqrt{4}} = 0{,}5$) — cơ sở toán học của các thuật toán thực thi VWAP/TWAP.

3. **Bài tập 3 (Nâng cao — Cầu dao Cắt lỗ Tức thời `DrawdownGuardedMaker` trên Dòng Phát lại)**:
   Sử dụng `ManagedMaker`, `ReplayStrategy`, `VirtualClock`, `ReducedBook`, `Position`, `OurFill`, `Side`, `Price`, `Quantity`, `Replayer`, `LatencyModel`, `ReplaySpeed`, và `gen_recorded_session` của crate `ch76`:
   - Xây dựng `pub struct DrawdownGuardedMaker` bọc `inner: ManagedMaker` cùng `max_drawdown: i64`, `peak_equity: i64`, `halted: bool`, và `rejected_after_halt: u64`.
   - Cài đặt `ReplayStrategy` cho `DrawdownGuardedMaker`:
     - Ở mỗi sự kiện `on_event`, tính giá trị đánh dấu hiện tại `equity = position.net_value(mid)` khi sổ lành mạnh (`b > m`); cập nhật `self.peak_equity = self.peak_equity.max(equity)`.
     - Nếu `self.peak_equity - equity > self.max_drawdown`, khóa cứng `self.halted = true` vĩnh viễn. Khi `self.halted == true`, mọi lần gọi `on_event` tiếp theo tăng `self.rejected_after_halt += 1` và trả về `vec![]`; ngược lại ủy quyền sang `self.inner.on_event(...)`.
     - Chuyển tiếp `on_fill` về `self.inner.on_fill(k)` để bộ đếm lệnh treo luôn đồng bộ chính xác.
   - Viết `#[test]` và `fn main()` chứng minh trên cùng phiên `12.000` sự kiện: (a) với `max_drawdown` rất rộng, `DrawdownGuardedMaker` không ngắt mạch và giữ `peak_abs_position <= max_position` như `ManagedMaker`; (b) với `max_drawdown` hẹp (`200` tick), khi gặp biến động bất lợi cầu dao kích hoạt vĩnh viễn (`is_halted() == true`), `rejected_after_halt() > 0`, và không phát thêm bất kỳ lệnh nào sau thời điểm ngắt.

---

### Gợi ý & Lời giải

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Để mã băm FNV-1a nhạy cảm với mọi thay đổi trên nhật ký khớp, hãy đưa lần lượt từng byte little-endian (hoặc big-endian miễn nhất quán) của `f.order_id`, `f.timestamp_nanos`, byte phân biệt `Side`, `f.price`, và `f.quantity` qua vòng lặp `h ^= *b as u64; h = h.wrapping_mul(0x100000001b3);`. Trong `verify_deterministic_replay`, lưu ý tham số `mut mk_strategy: F` cần khởi tạo **hai thực thể chiến lược mới tinh** cho hai lần chạy (`let mut s1 = mk_strategy(); let mut s2 = mk_strategy();`) để tránh trạng thái nội bộ `step` của lần chạy thứ nhất rò rỉ sang lần chạy thứ hai!
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
/// Băm FNV-1a 64-bit trên toàn bộ chuỗi khớp lệnh — chỉ cần sai 1 bit là đổi hẳn mã băm.
pub fn hash_fills(fills: &[OurFill]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for f in fills {
        let side_byte = [if f.side == Side::Buy { b'B' } else { b'S' }];
        for b in f
            .order_id
            .to_le_bytes()
            .iter()
            .chain(f.timestamp_nanos.to_le_bytes().iter())
            .chain(side_byte.iter())
            .chain(f.price.to_le_bytes().iter())
            .chain(f.quantity.to_le_bytes().iter())
        {
            h ^= *b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
    }
    h
}

/// Xác minh phát lại tất định tuyệt đối qua hai chế độ tốc độ khác nhau.
pub fn verify_deterministic_replay<S, F>(
    frames: &[RecordedFrame],
    latency: LatencyModel,
    mut mk_strategy: F,
) -> Result<u64, String>
where
    S: ReplayStrategy,
    F: FnMut() -> S,
{
    let mut s_fast = mk_strategy();
    let r_fast = Replayer::new(latency, ReplaySpeed::AsFastAsPossible).run(frames, &mut s_fast);

    let mut s_scaled = mk_strategy();
    let r_scaled = Replayer::new(latency, ReplaySpeed::Factor(10.0)).run(frames, &mut s_scaled);

    if r_fast.fills != r_scaled.fills {
        return Err("sai lệch danh sách khớp lệnh giữa hai tốc độ phát".to_string());
    }
    if r_fast.last_position != r_scaled.last_position
        || r_fast.peak_abs_position != r_scaled.peak_abs_position
    {
        return Err("sai lệch vị thế cuối hoặc đỉnh vị thế".to_string());
    }

    let d1 = hash_fills(&r_fast.fills);
    let d2 = hash_fills(&r_scaled.fills);
    if d1 != d2 {
        return Err(format!("chữ ký FNV-1a lệch nhau: {d1:#x} vs {d2:#x}"));
    }
    Ok(d1)
}

#[test]
fn exercise_1_determinism_digest_catches_single_bit_change() {
    let session = gen_recorded_session(10_000, 42);
    let digest = verify_deterministic_replay(&session, LatencyModel::colocated(), || {
        ManagedMaker::new(1, 100, 300, 5)
    })
    .expect("ManagedMaker phải tất định tuyệt đối qua mọi tốc độ phát");

    let mut maker = ManagedMaker::new(1, 100, 300, 5);
    let mut res = Replayer::new(LatencyModel::colocated(), ReplaySpeed::AsFastAsPossible)
        .run(&session, &mut maker);
    assert!(!res.fills.is_empty());
    assert_eq!(hash_fills(&res.fills), digest);

    // Sửa đúng 1 nanosecond ở lần khớp đầu tiên → chữ ký phải đổi ngay lập tức
    res.fills[0].timestamp_nanos += 1;
    assert_ne!(hash_fills(&res.fills), digest);
}

fn main() -> Result<(), String> {
    let session = gen_recorded_session(5_000, 2024);
    let digest = verify_deterministic_replay(&session, LatencyModel::colocated(), || {
        ManagedMaker::new(1, 100, 300, 5)
    })?;
    println!("Bài tập 1 hoàn tất: chữ ký tất định FNV-1a = {digest:#018x}");
    Ok(())
}
```
</details>

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Với `split_execution_cost(quoted_price, total_qty, slices)`: khi `slices == 0` hoặc `total_qty == 0` thì chi phí bằng `0.0`. Ngược lại, mỗi lát cắt có kích thước `slice_qty = total_qty as f64 / slices as f64` và chịu mức trượt giá mỗi đơn vị là `quoted_price as f64 * (self.temporary_coef * (slice_qty / self.daily_volume).sqrt())`. Cộng cả `slices` lát cắt lại, tổng chi phí bằng `total_qty as f64 * quoted_price as f64 * self.temporary_coef * (slice_qty / self.daily_volume).sqrt()`, tự động thu gọn về đúng $1 / \sqrt{\text{slices}}$ lần chi phí khi bắn trọn một lệnh lớn!
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
pub struct ImpactModel {
    /// Hệ số cho phần tạm thời (đã gộp độ biến động), thường 0,1–1,0 tùy thị trường.
    pub temporary_coef: f64,
    /// Phần tác động ở lại vĩnh viễn, thường 0,3–0,5.
    pub permanent_fraction: f64,
    pub daily_volume: f64,
}

impl ImpactModel {
    /// Quy luật căn bậc hai — chuẩn công nghiệp cho tác động tạm thời (basis points).
    pub fn impact_bps(&self, quantity: u64) -> f64 {
        if self.daily_volume <= 0.0 || quantity == 0 {
            return 0.0;
        }
        let ratio = quantity as f64 / self.daily_volume;
        self.temporary_coef * ratio.sqrt() * 10_000.0
    }

    /// Giá khớp thực tế sau khi cộng/trừ phần tác động bất lợi.
    pub fn fill_price(&self, quoted_price: Price, side: Side, quantity: u64) -> Price {
        let bps = self.impact_bps(quantity);
        let shift = quoted_price as f64 * bps / 10_000.0;
        match side {
            Side::Buy => (quoted_price as f64 + shift).round() as Price,
            Side::Sell => (quoted_price as f64 - shift).round() as Price,
        }
    }

    /// Phần dịch chuyển vĩnh viễn khiến giá thị trường không hồi lại sau giao dịch.
    pub fn permanent_shift(&self, quoted_price: Price, quantity: u64) -> f64 {
        quoted_price as f64 * self.impact_bps(quantity) / 10_000.0 * self.permanent_fraction
    }

    /// Tổng chi phí tác động tạm thời khi chia `total_qty` thành `slices` phần đều nhau.
    pub fn split_execution_cost(&self, quoted_price: Price, total_qty: u64, slices: u64) -> f64 {
        if self.daily_volume <= 0.0 || total_qty == 0 || slices == 0 {
            return 0.0;
        }
        let slice_qty = total_qty as f64 / slices as f64;
        let per_unit_bps = self.temporary_coef * (slice_qty / self.daily_volume).sqrt() * 10_000.0;
        let shift_per_unit = quoted_price as f64 * per_unit_bps / 10_000.0;
        total_qty as f64 * shift_per_unit
    }
}

#[test]
fn exercise_2_square_root_impact_halves_cost_when_split_into_four() {
    let model = ImpactModel {
        temporary_coef: 0.5,
        permanent_fraction: 0.4,
        daily_volume: 1_000_000.0,
    };
    let quoted = 10_000;
    let total_qty = 40_000;

    let buy_px = model.fill_price(quoted, Side::Buy, total_qty);
    let sell_px = model.fill_price(quoted, Side::Sell, total_qty);
    assert!(buy_px > quoted);
    assert!(sell_px < quoted);
    assert!(model.permanent_shift(quoted, total_qty) > 0.0);

    let one_shot = model.split_execution_cost(quoted, total_qty, 1);
    let four_slices = model.split_execution_cost(quoted, total_qty, 4);
    assert!((four_slices / one_shot - 0.5).abs() < 1e-9);
}

fn main() {
    let model = ImpactModel {
        temporary_coef: 0.5,
        permanent_fraction: 0.35,
        daily_volume: 1_000_000.0,
    };
    let c1 = model.split_execution_cost(8_400, 40_000, 1);
    let c4 = model.split_execution_cost(8_400, 40_000, 4);
    println!("Bài tập 2 hoàn tất: bắn 1 lần={c1:.1} tick, chia 4 phần={c4:.1} tick (tỉ lệ={:.2}×)", c4 / c1);
}
```
</details>

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Ở đầu `on_event`, trước hết lấy `(b, a)` từ `book.best_bid()` và `book.best_ask()`: chỉ khi `a > b` (sổ không rỗng và không chéo) mới tính `mid = (b + a) / 2` rồi đánh dấu `equity = pos.net_value(mid)`. Cập nhật `self.peak_equity = self.peak_equity.max(equity)`. Nếu `self.peak_equity - equity > self.max_drawdown`, đặt `self.halted = true`. Sau bước kiểm tra đó, nếu `self.halted` đang bật thì tăng `self.rejected_after_halt += 1` và trả `vec![]` ngay lập tức mà không gọi `self.inner.on_event(...)`.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
pub struct DrawdownGuardedMaker {
    inner: ManagedMaker,
    max_drawdown: i64,
    peak_equity: i64,
    halted: bool,
    rejected_after_halt: u64,
}

impl DrawdownGuardedMaker {
    pub fn new(
        tick_offset: Price,
        order_size: Quantity,
        max_position: i64,
        every_n_events: u64,
        max_drawdown: i64,
    ) -> Self {
        Self {
            inner: ManagedMaker::new(tick_offset, order_size, max_position, every_n_events),
            max_drawdown,
            peak_equity: 0,
            halted: false,
            rejected_after_halt: 0,
        }
    }

    pub fn is_halted(&self) -> bool {
        self.halted
    }

    pub fn rejected_after_halt(&self) -> u64 {
        self.rejected_after_halt
    }

    pub fn peak_equity(&self) -> i64 {
        self.peak_equity
    }
}

impl ReplayStrategy for DrawdownGuardedMaker {
    fn name(&self) -> &str {
        "Tạo lập có cầu dao cắt lỗ"
    }

    fn on_event(
        &mut self,
        clock: &VirtualClock,
        book: &ReducedBook,
        pos: &Position,
    ) -> Vec<(Side, Price, Quantity)> {
        if let (Some(b), Some(a)) = (book.best_bid(), book.best_ask())
            && a > b
        {
            let mid = (b + a) / 2;
            let equity = pos.net_value(mid);
            self.peak_equity = self.peak_equity.max(equity);
            if self.peak_equity - equity > self.max_drawdown {
                self.halted = true;
            }
        }
        if self.halted {
            self.rejected_after_halt += 1;
            return vec![];
        }
        self.inner.on_event(clock, book, pos)
    }

    fn on_fill(&mut self, k: &OurFill) {
        self.inner.on_fill(k);
    }
}

#[test]
fn exercise_3_drawdown_guard_trips_permanently_when_threshold_breached() {
    let session = gen_recorded_session(12_000, 2024);

    // 1. Ngưỡng rộng: chạy thông suốt và vẫn tôn trọng trần vị thế của ManagedMaker
    let mut wide = DrawdownGuardedMaker::new(1, 100, 300, 5, 1_000_000);
    let r_wide = Replayer::new(LatencyModel::colocated(), ReplaySpeed::AsFastAsPossible)
        .run(&session, &mut wide);
    assert!(!wide.is_halted());
    assert_eq!(wide.rejected_after_halt(), 0);
    assert!(r_wide.peak_abs_position <= 300);

    // 2. Ngưỡng chặt (200 tick): khi sụt giảm chạm ngưỡng, cầu dao ngắt vĩnh viễn
    let mut tight = DrawdownGuardedMaker::new(1, 100, 300, 5, 200);
    let r_tight = Replayer::new(LatencyModel::colocated(), ReplaySpeed::AsFastAsPossible)
        .run(&session, &mut tight);
    assert!(tight.is_halted(), "ngưỡng sụt giảm 200 tick phải kích hoạt cầu dao");
    assert!(tight.rejected_after_halt() > 0);
    assert!(r_tight.orders_sent < r_wide.orders_sent);
    assert!(r_tight.peak_abs_position <= 300);
}

fn main() {
    let session = gen_recorded_session(12_000, 2024);
    let mut tight = DrawdownGuardedMaker::new(1, 100, 300, 5, 200);
    let r = Replayer::new(LatencyModel::colocated(), ReplaySpeed::AsFastAsPossible)
        .run(&session, &mut tight);
    println!(
        "Bài tập 3 hoàn tất: halted={}, rejected={}, orders_sent={}, peak_pos={}, peak_equity={}",
        tight.is_halted(),
        tight.rejected_after_halt(),
        r.orders_sent,
        r.peak_abs_position,
        tight.peak_equity()
    );
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Martin Thompson et al. — *LMAX Disruptor: High Performance Alternative to Bounded Queues* (2011) & Gil Tene — *HdrHistogram / How NOT to Measure Latency*.
2. Nasdaq / CME Group — *ITCH 5.0 / OUCH / SBE Binary Market Data Protocol Specifications*.
3. Haydn Adams et al. — *Uniswap v2/v3 Core Whitepaper* (`x * y = k` AMM) & Philip Daian et al. — *Flash Boys 2.0: MEV and Consensus Instability* (IEEE S&P, 2020).
