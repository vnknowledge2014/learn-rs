# Chương 40: Tự chế công cụ quét cổng mạng đa luồng siêu tốc (High-Speed Concurrent Network Port Scanner Tool)

## Giới thiệu & Mục tiêu học tập

Trong quy trình kiểm thử xâm nhập chuẩn OSCP lẫn vận hành hạ tầng sản xuất (*Infrastructure SRE*), công cụ đầu tiên được kích hoạt trước mọi cuộc kiểm toán hệ thống luôn là **trình quét cổng mạng (*Network Port Scanner*)** — với những đại diện kinh điển như `Nmap`, `Masscan` hay `RustScan`. Trước khi bảo vệ một cụm máy chủ hay tìm ra bề mặt tấn công, kỹ sư bắt buộc phải biết chính xác những cổng TCP nào đang mở, cổng nào bị từ chối thẳng thừng, cổng nào bị tường lửa âm thầm nuốt gói tin, và dịch vụ thực sự nào đang lắng nghe đằng sau số hiệu cổng đó.

Thế nhưng, tự tay viết một công cụ quét cổng đa luồng bằng ngôn ngữ hệ thống lại là bài kiểm tra thực chiến phơi bày hàng loạt cạm bẫy phần cứng và hệ điều hành mà các công cụ dựng sẵn thường che giấu. Chỉ cần bỏ quên một tham số hoặc thiết kế sai một ranh giới đồng thời, công cụ tự chế sẽ sụp đổ theo bốn kịch bản sự cố kinh điển ngoài đời thực:

1. **Thảm họa "Treo 127 giây" do thử lại `SYN` ở tầng nhân**: Trên nhân Linux mặc định (`tcp_syn_retries = 6`), một lệnh `TcpStream::connect` không có giới hạn thời gian chờ khi đụng phải quy tắc tường lửa `DROP` sẽ âm thầm gửi lại gói `SYN` theo cấp số nhân ($1 + 2 + 4 + 8 + 16 + 32 + 64 = 127$ giây) trước khi trả lỗi. Quét tuần tự $1.000$ cổng bị lọc lúc đó tiêu tốn hơn $35$ giờ đồng hồ cho một máy chủ duy nhất!
2. **Sập tiến trình vì cạn kiệt File Descriptor (`EMFILE`) và tràn ngăn xếp ảo**: Một mẹo ngây thơ hay xuất hiện trên mạng là *"sinh mỗi cổng một luồng `thread::spawn` cho nhanh"*. Trên macOS, hạn mức mặc định `ulimit -n` chỉ là `256` bộ mô tả tệp (*File Descriptors — FD*) cho mỗi tiến trình (trên Linux thường là `1024`), trong khi mỗi luồng hệ điều hành lại dự trữ tới `2 MiB` bộ nhớ ngăn xếp ảo. Đẻ `10.000` luồng để quét cổng đòi khoảng `20 GiB` không gian địa chỉ ảo và đánh sập ngay tiến trình với lỗi hệ điều hành `Too many open files`.
3. **Cạn kiệt cổng tạm thời (`TIME_WAIT` Ephemeral Port Exhaustion) và thiên lệch đuôi dài (*Straggler Skew*)**: Bắn hàng chục nghìn kết nối ngắn mỗi giây không có bộ điều tiết (*Rate Limiter*) sẽ lấp đầy dải cổng tạm thời của máy nguồn (`32768–60999` trên Linux hoặc `49152–65535` trên macOS/Windows) bằng các ổ cắm bị kẹt trong trạng thái `TIME_WAIT` suốt `60` giây, gây lỗi `EADDRNOTAVAIL`. Đồng thời, việc chia tĩnh dải cổng theo kiểu `ports.chunks(...)` khiến một luồng gặp dải cổng bị tường lửa lọc phải đứng đợi hàng chục giây trong khi các luồng gặp cổng đóng hoàn thành sau vài phần nghìn giây.
4. **Tấn công Tarpit tràn RAM và tiêm mã thoát ANSI khi thu thập Banner**: Khi trình quét kết nối vào cổng mở để đọc chuỗi nhận diện dịch vụ (*Banner Grabbing*), một máy chủ bẫy (*tarpit*) có thể mở kết nối rồi giữ im lặng vô thời hạn làm treo luồng đọc thiếu `read_timeout`, hoặc bơm liên tục hàng trăm megabyte dữ liệu làm tràn bộ nhớ nếu dùng `read_to_end`, hay thậm chí chèn chuỗi điều khiển ANSI (như byte `ESC` hệ thập lục phân `0x1b`) để làm hỏng hoặc giả mạo đầu ra trên cửa sổ terminal của kỹ sư bảo mật.

Kế thừa mô hình sở hữu, vay mượn và vòng đời từ [Chương 06](./chuong_06.md), [Chương 07](./chuong_07.md), [Chương 08](./chuong_08.md), kỷ luật *"Parse, don't validate"* ở [Chương 20](./chuong_20.md), lý do `Rc<T>` bị cấm vượt ranh giới luồng (`!Send`/`!Sync`) từ [Chương 27](./chuong_27.md), và ranh giới an toàn bộ nhớ của Rust thuần ở [Chương 39](./chuong_39.md), chương này dẫn dắt bạn tự xây dựng trọn vẹn một động cơ quét cổng mạng đa luồng chuẩn sản xuất (`code/ch40/src/main.rs`) bằng **100% Safe Rust 2024 thuần `std` (`#![forbid(unsafe_code)]`)**. Kiến trúc này đồng thời đặt nền móng trực tiếp cho kỹ thuật soi gói tin không sao chép ở [Chương 41](./chuong_41.md), tư duy đánh giá bề mặt tấn công tại [Chương 42](./chuong_42.md), đa dồn kênh `epoll`/`kqueue` ở [Chương 49](./chuong_49.md), mô hình Actor và kênh truyền ở [Chương 50](./chuong_50.md), giải phẫu tầng giao vận TCP tại [Chương 65](./chuong_65.md) và bộ công cụ thâm nhập mạng tại [Chương 99](./chuong_99.md). Mọi thuật ngữ Việt–Anh xuyên suốt bài đều đối chiếu nhất quán với [Bảng thuật ngữ](./GLOSSARY.md).

Mục tiêu học tập của chương này:
- Phân tích ba trạng thái cổng Open, Closed và Filtered dựa trên bắt tay ba bước TCP và cơ chế thử lại SYN.
- Thiết kế bộ phân tích dải cổng và cấu hình quét theo nguyên tắc Parse, don't validate bằng kiểu dữ liệu bất biến.
- Điều phối nhóm luồng cố định với con trỏ nguyên tử không khóa và kênh mpsc có kiểm soát áp lực ngược.
- Áp dụng bộ giới hạn tốc độ Token Bucket và ngưỡng File Descriptor để tránh cạn kiệt cổng tạm TIME_WAIT.
- Triển khai thu thập banner an toàn chống tràn bộ đệm tarpit, chống tiêm mã ANSI và kiểm chứng bằng 26 unit test.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Để nắm chắc trực giác đằng sau bài toán chia tải đa luồng, ba kết cục của một lần gõ cửa TCP và vai trò của bộ điều tiết tốc độ trước khi đi vào từng byte giao thức, hãy quan sát mô hình tòa chung cư nhiều tầng và trạm kiểm soát giao thông dưới đây:

```text
┌────────────────────────────────────────────────────────────────────────────────────────────┐
│            HÌNH TƯỢNG HÓA: ĐỘI ĐIỀU TRA CHUNG CƯ & TRẠM THU PHÍ XÔ TOKEN                   │
├────────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                            │
│ [1] BA PHẢN ỨNG KHI GÕ CỬA CĂN HỘ (TCP CONNECT PROBE)                                      │
│     ├─ Chủ nhà mở cửa chào ("Xin chào, tôi là SSH!") ──► SYN-ACK  ==> CỔNG MỞ (OPEN)       │
│     ├─ Tiếng vọng ngay lập tức: "Nhà trống, đi đi!"  ──► RST      ==> CỔNG ĐÓNG (CLOSED)   │
│     └─ Im phăng phắc sau 200ms đứng gõ (lính gác chặn) ──► Timeout  ==> BỊ LỌC (FILTERED)  │
│                                                                                            │
│ [2] CHIA LÔ TĨNH (CHUNKS) vs KÉO VIỆC ĐỘNG (ATOMIC WORK-PULLING)                           │
│     Chia tĩnh 2 người:                                                                     │
│       Người A: Tầng 1-500 (toàn cửa BỊ LỌC im lìm!) ──► kẹt 500 x 200ms = 100 giây!        │
│       Người B: Tầng 501-1000 (toàn cửa ĐÓNG trả RST)──► xong trong 0.05 giây rồi ngồi chơi │
│                                                                                            │
│     Nhóm công nhân kéo việc qua Bảng số thứ tự (AtomicUsize::fetch_add):                   │
│       Ai vừa gõ xong một cửa (dù nhanh 0.1ms hay chậm 200ms) lập tức bấm nút lấy số        │
│       phòng kế tiếp từ bảng chung! Không ai ngồi chơi khi việc trên bảng vẫn còn.          │
│       Gặp phòng MỞ -> gửi kết quả về trung tâm qua bộ đàm giới hạn (sync_channel).         │
│                                                                                            │
│ [3] TRẠM THU PHÍ XÔ TOKEN (TOKEN BUCKET RATE LIMITER)                                      │
│     Nếu cả đội phóng xe ồ ạt vào cùng 1 ngõ cụt, chốt gác sập barie (IDS chặn / cạn        │
│     cổng tạm TIME_WAIT). Mỗi lần chuẩn bị gõ cửa, công nhân lấy 1 thẻ từ Xô Token          │
│     (hồi đều theo giây). Hết thẻ -> tự rời bàn thẻ ra đứng đợi bên ngoài, không ôm khóa!   │
└────────────────────────────────────────────────────────────────────────────────────────────┘
```

- **Tại sao phân biệt `Closed` và `Filtered` lại quan trọng đến vậy?** Trong hình tượng tòa chung cư, một căn hộ mở cửa (`Open`) báo hiệu có dịch vụ đang tiếp khách. Nhưng ngay cả khi không vào được, phản ứng *"Đóng sầm cửa tức thì"* (`RST` — `Closed`) vẫn khác một trời một vực so với *"Im lặng không hồi âm"* (`Timeout` — `Filtered`). Nếu cả tòa nhà im lặng trên `999` phòng nhưng riêng phòng `443` đóng sầm cửa hoặc mở ra, bạn lập tức biết chính xác tòa nhà đang có tường lửa chặn `999` cổng kia và chỉ mở khe hở cho cổng `443`. Ngược lại, nếu gộp chung cả `Closed` và `Filtered` vào một biến `bool` duy nhất (`is_open = false`), toàn bộ thông tin trinh sát quý giá về cấu trúc tường lửa và khả năng sống của máy đích bị vứt bỏ hoàn toàn.
- **Tại sao nhóm công nhân kéo việc động thắng tuyệt đối chia lô tĩnh?** Khi gõ cửa hàng nghìn phòng, thời gian xử lý từng phòng không hề đồng đều: một phòng `Closed` trả lời trong dưới `1` mili-giây, còn một phòng `Filtered` ngốn trọn toàn bộ `timeout` (ví dụ `200` mili-giây). Nếu đội trưởng chia cứng danh sách phòng thành `N` xấp giấy cố định cho `N` nhân viên ngay từ đầu, chỉ cần xấp giấy đầu tiên rơi trúng cụm tường lửa `Filtered` thì `N - 1` nhân viên còn lại sẽ hoàn thành xấp của mình chỉ trong vài chục mili-giây rồi ngồi khoanh tay nhìn một đồng nghiệp gánh toàn bộ gánh nặng. Cơ chế kéo việc động bằng con trỏ nguyên tử `AtomicUsize` bảo đảm mọi luồng đều chia sẻ chung một đường chân trời hoàn thành: nhanh gấp nhiều lần trong thực tế mà không cần một ổ khóa `Mutex` nặng nề nào trên đường rút việc.
- **Tại sao bộ giới hạn tốc độ không được ôm khóa lúc đứng chờ?** Hãy tưởng tượng phòng phát thẻ có duy nhất một ô cửa hẹp (`Mutex`). Nếu người đến lấy thẻ thấy xô rỗng mà lại đứng lì trước ô cửa chờ thẻ mới rơi xuống, những đồng nghiệp khác thậm chí không thể kiểm tra xem thẻ vừa hồi hay chưa (hoặc tệ hơn, chiếm luôn quyền cập nhật bộ đếm thời gian). Quy tắc vàng trong kỹ thuật đồng thời là **tính thời gian cần đợi dưới khóa, buông khóa tức thì, ngủ ở bên ngoài rồi quay lại kiểm tra**.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Giải phẫu Bắt tay Ba bước TCP, Bộ đếm Thời gian Kernel & Sở hữu Tài nguyên RAII

Khi ứng dụng gọi `TcpStream::connect_timeout(&addr, timeout)` trong Rust, chương trình không tự chế tạo byte thô của gói tin TCP. Thay vào đó, thư viện chuẩn ủy quyền cho tầng giao vận bên trong nhân hệ điều hành (*OS Kernel TCP/IP Stack*) tạo một **ổ cắm (*socket*)**, chuyển sang chế độ không chặn tạm thời (*non-blocking*), phát đi một phân đoạn TCP có cờ `SYN` (*Synchronize*) với số thứ tự ngẫu nhiên ban đầu (`ISN`), rồi dùng cơ chế thăm dò (`poll`/`select` bên trong `std`) chờ nhân hệ điều hành báo về một trong ba trạng thái kết thúc:

```text
MÁY QUÉT (Client / Scanner)                               MÁY CHỦ MỤC TIÊU (Target Host)
      │                                                                 │
      │─────── 1. TCP SYN (seq=x, dst_port=P) ─────────────────────────►│
      │                                                                 │
      ├──[KỊCH BẢN A: CÓ DỊCH VỤ ĐANG LISTEN()]                         │
      │◄────── 2a. TCP SYN-ACK (seq=y, ack=x+1) ────────────────────────┤  (Kernel xếp vào SYN Queue)
      │─────── 3a. TCP ACK (ack=y+1) ──────────────────────────────────►│  (Kernel chuyển sang Accept Queue!)
      │        ==> connect_timeout() trả Ok(TcpStream)  [PORT: OPEN]    │  ==> Ứng dụng gọi accept() & GHI LOG!
      │        ==> drop(stream) gửi FIN đóng kết nối, trả FD tức thì!   │
      │                                                                 │
      ├──[KỊCH BẢN B: KHÔNG CÓ DỊCH VỤ, KHÔNG TƯỜNG LỬA DROP]           │
      │◄────── 2b. TCP RST-ACK (tức thì < 1ms) ─────────────────────────┤  (Kernel đích từ chối thẳng)
      │        ==> Err(ConnectionRefused)               [PORT: CLOSED]  │  ==> Không chờ timeout!
      │                                                                 │
      └──[KỊCH BẢN C: TƯỜNG LỬA DROP GÓI SYN HOẶC MẤT ĐƯỜNG TRUYỀN]     │
               ... Im lặng hoàn toàn ...                                │  (Kernel nguồn tự động gửi lại SYN
               ... Nếu KHÔNG có connect_timeout:                        │   sau 1s, 2s, 4s, 8s, 16s, 32s, 64s
                   Linux thử lại 6 lần -> TREO ~127 GIÂY! ...           │   tùy sysctl tcp_syn_retries!)
               ... Có connect_timeout(200ms):                           │
               ==> Err(TimedOut / WouldBlock)           [PORT: FILTERED]│
```

Từ sơ đồ trên, ta rút ra ba hệ quả kỹ thuật cốt lõi mà mọi kỹ sư mạng và chuyên gia OSCP phải nằm lòng:

1. **Ranh giới giữa `TCP Connect Scan` (`-sT`) và `SYN Stealth Scan` (`-sS`)**:
   - Lệnh `TcpStream::connect_timeout` thực thi **TCP Connect Scan** chuẩn mực. Nó hoàn tất trọn vẹn bước `3a` (gửi gói `ACK`), đẩy kết nối vào **hàng đợi `accept()` (*Accept Queue*)** của tiến trình máy chủ mục tiêu. Khi máy chủ web (`nginx`, `sshd`, `postgres`) gọi `accept()`, nó ghi nhận địa chỉ IP máy quét vào nhật ký ứng dụng trước khi ta kịp đóng kết nối! Đổi lại, kỹ thuật này hoạt động hoàn toàn ở không gian người dùng (*User Space*) qua lời gọi hệ thống chuẩn (`socket`, `connect`, `poll`), không đòi hỏi quyền quản trị `root` hay `CAP_NET_RAW`, chạy đồng nhất trên Linux, macOS và Windows mà không cần đụng `unsafe`.
   - Ngược lại, **SYN Stealth Scan** (xem thêm mô phỏng chi tiết ở [Chương 99](./chuong_99.md) và Bài tập 3 cuối chương) đòi hỏi mở *Raw Socket* để tự đóng gói tiêu đề IP/TCP bằng tay, gửi `SYN`, nghe trộm `SYN-ACK` rồi ném ngược gói `RST` để xé bỏ kết nối trước khi hoàn tất bước 3. Bởi vì bước 3 bị bỏ qua, kết nối không bao giờ đi từ hàng đợi nửa mở (*SYN Queue*) sang *Accept Queue*, nên nhật ký ứng dụng không hề ghi nhận. Tuy nhiên, gọi `SYN Scan` là *"vô hình"* là một ngộ nhận nguy hiểm: mọi hệ thống phát hiện xâm nhập ở tầng mạng (**IDS** như Suricata/Snort) nhìn trực tiếp vào dòng gói tin vẫn bắt quả tang cơn mưa `SYN -> SYN-ACK -> RST` ngay lập tức.

2. **Tại sao phải phân loại chính xác `io::ErrorKind` thành bốn trạng thái `PortState`?**
   Hàm `classify_connect_error` trong `code/ch40/src/main.rs` ánh xạ mã lỗi cấp hệ điều hành thành bốn biến thể tường minh:
   - `Ok(stream)` $\rightarrow$ `PortState::Open`: Cổng đang mở và sẵn sàng nhận dữ liệu tầng ứng dụng.
   - `ErrorKind::ConnectionRefused` $\rightarrow$ `PortState::Closed`: Máy chủ đích còn sống, gói `SYN` đã tới nơi nhưng không có tiến trình nào mở cổng đó, nên nhân đích gửi `RST` ngay lập tức. Đây là tín hiệu tích cực giúp trình quét kết thúc phép thử chỉ trong vài trăm micro-giây mà không mất thời gian chờ `timeout`.
   - `ErrorKind::TimedOut | ErrorKind::WouldBlock` $\rightarrow$ `PortState::Filtered`: Bộ đếm thời gian chờ đã cạn mà không có cả `SYN-ACK` lẫn `RST`. Dấu hiệu kinh điển cho thấy tường lửa đang dùng luật `DROP` (nuốt gói tin không phản hồi) hoặc gói tin bị rớt giữa đường.
   - Các lỗi khác (`HostUnreachable`, `NetworkUnreachable`, `PermissionDenied`, v.v.) $\rightarrow$ `PortState::Unreachable`: Lỗi định tuyến ICMP tầng mạng hoặc chính sách bảo mật cục bộ chặn ngay trước khi gói tin kịp rời khỏi máy.

3. **Sở hữu tài nguyên `TcpStream` qua RAII (Sơ đồ Aquascope `R / W / O`)**:
   Trong ngôn ngữ C, mỗi lần gọi `socket()` thành công sẽ trả về một số nguyên `int fd`. Nếu lập trình viên kiểm tra kết nối xong mà quên gọi `close(fd)` trên một nhánh `if (err) return;`, tiến trình sẽ bị **rò rỉ File Descriptor (*FD Leak*)** — chỉ sau vài trăm lần thử cổng, toàn bộ tiến trình bị nhân hệ điều hành từ chối mở kết nối mới. Trong Rust, `TcpStream` là một cấu trúc kiểu tuyến tính (*Affine Resource*) nắm giữ độc quyền bộ mô tả tệp và tự động thực thi `close(fd)` bên trong `impl Drop`:

```text
SỞ HỮU RAII CỦA `TcpStream` TRONG MỘT LẦN DÒ CỔNG (`probe_tcp_connect`)
────────────────────────────────────────────────────────────────────────────────────────────
Câu lệnh Rust                               Quyền (R W O) trên `stream`   Tác động tới Kernel FD
──────────────────────────────────────────┼─────────────────────────────┼─────────────────────────
match TcpStream::connect_timeout(...) {   │                             │
  Ok(mut stream) => {                     │ stream: [R W O]             │ Kernel cấp fd #7 (OPEN)
    let banner = grab_banner(&mut stream) │ stream: [- W -] (mượn `&mut`)│ Đọc/ghi trên fd #7
    drop(stream);                         │ stream: [- - -] (MOVED!)    │ RAII Drop -> close(7)!
    // stream.read(...) ở đây -> E0382!   │ [X] KHÔNG THỂ TÁI SỬ DỤNG!   │ fd #7 đã trả về OS ngay!
  }                                       │                             │
  Err(err) => { ... }                     │ (không có stream tồn tại)   │ fd tạm tự đóng bên trong
}                                         │                             │
```

Nhìn vào bảng phân tích quyền `R / W / O` (*Read / Write / Own*), ngay cả khi một hàm ở giữa bị hoảng loạn (*panic*) hoặc thoát sớm bằng toán tử `?`, cơ chế xổ cuộn ngăn xếp (*stack unwinding*) của Rust vẫn tự động gọi `Drop::drop` cho `stream`, đóng chặt ổ cắm và trả lại File Descriptor cho hệ điều hành. Nhờ đó, công cụ quét cổng có thể chạy qua toàn bộ $65.535$ cổng mà số lượng FD đang mở cùng lúc không bao giờ vượt quá số luồng công nhân.

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Một kỹ sư cấu hình `timeout = 200ms` và chạy trình quét đơn luồng tuần tự qua `1.000` cổng trên hai mục tiêu khác nhau:
- **Mục tiêu A** (máy cục bộ trong LAN không bật tường lửa, chỉ mở cổng `22`, `999` cổng còn lại đóng).
- **Mục tiêu B** (máy chủ đám mây cài tường lửa `iptables -P INPUT DROP`, chỉ mở cổng `443`, `999` cổng còn lại bị `DROP`).

Hãy trả lời:
1. Thời gian quét xấp xỉ trên Mục tiêu A và Mục tiêu B chênh lệch nhau bao nhiêu lần? Tại sao?
2. Nếu tác giả quên gọi `connect_timeout` mà dùng `TcpStream::connect` mặc định của hệ điều hành trên Linux (`tcp_syn_retries = 6`), điều gì sẽ xảy ra trên Mục tiêu B?
3. Vì sao trong các bài kiểm thử tự động của `code/ch40/src/main.rs`, khi dùng `TcpListener::bind("127.0.0.1:0")` nhưng *không* gọi `listener.accept()` ở một luồng khác, lệnh `TcpStream::connect_timeout` vẫn trả về `PortState::Open` thành công mà không bị treo?

- **Phân tích**:
  1. Trên **Mục tiêu A**, `999` cổng đóng trả về gói `RST` chỉ trong khoảng `0,1 – 0,5 ms` mỗi cổng, nên toàn bộ `1.000` cổng kết thúc trong **dưới `0,5` giây**. Ngược lại, trên **Mục tiêu B**, mỗi một trong `999` cổng bị `DROP` không bao giờ gửi `RST`, buộc `connect_timeout` phải chờ cạn trọn vẹn `200 ms`, khiến tổng thời gian vọt lên **`999 × 0,2s ≈ 200` giây** — chậm hơn khoảng **400 lần**! Đó chính là lý do quét đồng thời nhiều luồng (hoặc I/O bất đồng bộ) là bắt buộc khi gặp tường lửa lọc gói.
  2. Nếu bỏ `connect_timeout` và gọi `TcpStream::connect` mặc định, nhân Linux sẽ thử gửi lại gói `SYN` theo chu kỳ tăng gấp đôi suốt khoảng **`127` giây** cho *mỗi* cổng bị `DROP`. Chỉ `999` cổng đã tiêu tốn `~35` giờ đồng hồ!
  3. Khi `TcpListener::bind` gọi hàm `listen()` bên dưới, chính **nhân hệ điều hành** tự động đảm nhận hoàn tất bắt tay ba bước (`SYN -> SYN-ACK -> ACK`) và đặt kết nối hoàn chỉnh vào hàng đợi *Accept Queue* của ổ cắm lắng nghe (tới mức giới hạn `backlog`). Ứng dụng không cần gọi `accept()` thì tầng TCP của nhân vẫn hoàn tất kết nối ở tầng giao vận, nên `connect_timeout` nhận được `Ok(TcpStream)`. Tuy nhiên, nếu bài test có mở rộng sang gửi dữ liệu và *đợi máy chủ phản hồi* (như trong Banner Grabbing), khi đó mới bắt buộc phải có luồng gọi `accept()` để đọc/ghi dữ liệu tầng ứng dụng.
</details>

---

### 2. Quản lý Tài nguyên Hệ điều hành: File Descriptor (`ulimit -n`), Stack `2 MiB` & Cạn kiệt Cổng Tạm `TIME_WAIT`

Rất nhiều lập trình viên mới làm quen với Rust nghĩ rằng đa luồng càng nhiều luồng thì càng nhanh. Để hiểu vì sao con số luồng tùy tiện sẽ phá hỏng trình quét, ta cần nhìn thẳng xuống kiến trúc của **Nhân hệ điều hành (*OS Kernel*)** và **Bộ nhớ ảo (*Virtual Address Space*)** mà bạn đã tìm hiểu ở [Chương 37](./chuong_37.md):

```text
QUẢN LÝ FILE DESCRIPTOR & BỘ NHỚ LUỒNG TRONG NHÂN HỆ ĐIỀU HÀNH
────────────────────────────────────────────────────────────────────────────────────────────
[Tiến trình Scanner]                                       [Nhân Hệ điều hành (Kernel)]
  ├─ Luồng #1 (Stack ảo 2 MiB) ──► fd[3] ───────────────► Socket File ──► TCP: dst_port 22
  ├─ Luồng #2 (Stack ảo 2 MiB) ──► fd[4] ───────────────► Socket File ──► TCP: dst_port 80
  ├─ ...                                                   ...
  └─ Luồng #K (Stack ảo 2 MiB) ──► fd[K+2] ─────────────► Socket File ──► TCP: dst_port 443
                                     ▲
                     Giới hạn `ulimit -n` của tiến trình:
                       - macOS mặc định : 256 FD!
                       - Linux mặc định : 1024 FD!
                       - Ngoài ra có stdin(0), stdout(1), stderr(2), listener/files...
                     Vượt trần -> socket() thất bại với `EMFILE` (Too many open files)!
```

Từ sơ đồ trên, ba ràng buộc phần cứng và nhân hệ điều hành bắt buộc trình quét phải tôn trọng:

1. **Giới hạn File Descriptor (`ulimit -n`) và Ngưỡng `MAX_WORKERS_CAP`**:
   Mỗi tiến trình sở hữu một bảng mô tả tệp (*FD Table*) với ba khe mặc định luôn bị chiếm sẵn: `0` (`stdin`), `1` (`stdout`), `2` (`stderr`). Trên macOS, hạn mức mềm mặc định (`ulimit -n`) thường chỉ là **`256`**. Nếu bạn sinh ra `500` luồng đồng thời cố gọi `TcpStream::connect_timeout` cùng lúc, quá nửa số luồng sẽ nhận về lỗi `EMFILE` (*Too many open files*). Tệ hơn nữa, một số thư viện ngây thơ gặp lỗi `EMFILE` lại phân loại nhầm nó thành "cổng đóng", làm **sai lệch kết quả quét một cách im lặng (*silent false negatives*)**! Vì lý do đó, `code/ch40/src/main.rs` áp dụng hằng số bảo vệ `MAX_WORKERS_CAP = 256` và thu hẹp số luồng thực tế theo công thức:
   $$\text{effective\_workers} = \min\big(\text{worker\_count},\; \lvert\text{ports}\rvert,\; \text{MAX\_WORKERS\_CAP}\big)$$
   Chú ý yếu tố $\lvert\text{ports}\rvert$: nếu người dùng chỉ quét `3` cổng nhưng đặt cấu hình `64` luồng, việc sinh ra `64` luồng hệ điều hành (`64 × 2 MiB = 128 MiB` không gian ngăn xếp ảo cộng chi phí gọi `pthread_create` và lập lịch) chỉ để `61` luồng lập tức thoát không làm gì là một sự lãng phí thuần túy. Kẹp số luồng xuống đúng `3` giúp loại bỏ hoàn toàn chi phí khởi tạo dư thừa.

2. **Chi phí ngăn xếp `2 MiB` và Ngữ cảnh chuyển đổi (*Context Switch*)**:
   Mỗi luồng OS tạo bởi `std::thread::spawn` (hoặc `thread::scope`) yêu cầu nhân cấp phát một cấu trúc điều khiển luồng cùng vùng bộ nhớ ngăn xếp mặc định khoảng `2 MiB`. Khi có `10.000` luồng chạy cùng lúc, ngoài `20 GiB` không gian địa chỉ ảo cho ngăn xếp, bộ lập lịch của nhân (*OS Scheduler*) còn phải liên tục chuyển đổi ngữ cảnh (*context switch*), làm xóa sạch bộ nhớ đệm chỉ thị và dữ liệu CPU (`L1/L2 Cache` — xem thêm [Chương 64](./chuong_64.md)). Vì bài toán quét cổng bằng `TcpStream::connect_timeout` là bài toán **nghẽn I/O (*I/O-bound*)** chứ không phải **nghẽn CPU (*CPU-bound*)**, một nhóm từ `64` đến `256` luồng cố định đủ sức duy trì hàng trăm kết nối đang chờ song song trên dây mạng mà mức tiêu thụ RAM thật giữ nguyên ở mức vài megabyte.

3. **Cạm bẫy Cạn kiệt Cổng Tạm Thời (`TIME_WAIT`) & Bộ điều tiết `TokenBucket`**:
   Theo chuẩn TCP (RFC 9293, chi tiết tại [Chương 65](./chuong_65.md)), mỗi kết nối TCP đi qua một cặp 4 thành phần duy nhất: `(src_ip, src_port, dst_ip, dst_port)`. Khi trình quét mở kết nối tới một cổng mở rồi đóng chủ động (`drop(stream)` $\rightarrow$ gửi `FIN`), bên chủ động đóng kết nối trên một số kịch bản đóng chuẩn sẽ đưa `src_port` tạm thời rơi vào trạng thái **`TIME_WAIT`** kéo dài **`2 × MSL`** (thường là **`60` giây** trên Linux và macOS) để ngăn gói tin đi lạc từ kết nối cũ xâm nhập kết nối mới. Trên máy khách thông thường, dải cổng nguồn tạm thời (*ephemeral port range*) chỉ có khoảng `28.232` cổng (`32768–60999` trên Linux) hoặc `16.384` cổng (`49152–65535` trên macOS/Windows). Nếu máy quét bắn quá `1.000` kết nối thành công mỗi giây tới cùng một đích, chỉ sau hơn `16–28` giây toàn bộ cổng tạm thời bị nhốt trong `TIME_WAIT`, khiến mọi lần gọi `connect` kế tiếp thất bại hàng loạt với lỗi `EADDRNOTAVAIL`! Chưa kể ở phía mạng trung gian, các thiết bị NAT gia đình hoặc tường lửa trạng thái (*Stateful Firewall*) có bảng trạng thái kết nối nhỏ (chỉ chứa vài nghìn phiên) sẽ bị tràn bảng và sập mạng toàn văn phòng.

Để chống lại sự cố đó, `code/ch40/src/main.rs` trang bị **bộ giới hạn tốc độ Xô Token (*Token Bucket Rate Limiter*)**:
- Xô có dung lượng bùng phát tối đa `capacity` (*burst*) và được nạp thêm đều đặn với tốc độ `refill_per_sec` token mỗi giây.
- Trước khi một luồng công nhân được phép phát gói `SYN` tiếp theo, nó gọi `acquire_rate_permit`.
- **Chi tiết đồng thời sống còn**: hàm `acquire_rate_permit` khóa `Mutex<(TokenBucket, Instant)>` chỉ trong vài chục nano-giây để tính toán: nếu đủ token thì trừ `1.0` và trả quyền ngay; nếu cạn token thì tính đúng khoảng thời gian thiếu hụt `wait = (1.0 - tokens) / refill_per_sec`, **giải phóng `MutexGuard` ngay lập tức**, rồi mới gọi `thread::sleep(wait)` ở bên ngoài khóa! Nếu ai giữ nguyên `MutexGuard` trong lúc `sleep()`, toàn bộ `255` luồng khác sẽ đóng băng chờ sau cánh cửa khóa — làm công cụ đa luồng thoái hóa thành chạy tuần tự.

---

### 3. Kiến trúc Đồng thời Rust 2024: `std::thread::scope`, Con trỏ `AtomicUsize`, Kênh `mpsc::sync_channel` & Sơ đồ Aquascope

Làm thế nào để điều phối nhóm luồng công nhân vừa nhanh nhất có thể, vừa bảo đảm `0` cạnh tranh khóa (*lock contention*), vừa có áp lực ngược (*back-pressure*) cho bộ nhớ và tuyệt đối không thể treo (*deadlock*)? Hãy so sánh ba kiến trúc đồng thời phổ biến trong Rust:

| Tiêu chí thiết kế | Kiến trúc 1: Chia lô tĩnh (`ports.chunks`) | Kiến trúc 2: `thread::spawn` + `Arc<Mutex<mpsc::Receiver>>` | Kiến trúc 3 (Chọn cho `ch40`): `thread::scope` + `AtomicUsize` + `mpsc::sync_channel` |
|---|---|---|---|
| **Cân bằng tải khi gặp `Filtered`** | ❌ Kém — gặp thiên lệch đuôi dài (*Straggler Skew*), một luồng kẹt cả phút. | ✅ Tốt — luồng rảnh tự rút cổng kế tiếp từ hàng đợi chung. | ✅ Tối ưu — rút chỉ số bằng **1 lệnh CPU nguyên tử** (`fetch_add`), không bao giờ nghẽn khóa. |
| **Cấp phát & Nhân bản dữ liệu** | Bắt buộc `.to_vec()` từng đoạn, `.clone()` chuỗi IP sang từng luồng (`'static`). | Phải bọc `Arc`, đẩy toàn bộ `ports` vào kênh trước khi chạy, `.clone()` vào luồng `'static`. | **Zero-copy borrowing**: mọi luồng mượn trực tiếp `&[u16]` và `&AtomicUsize` trên ngăn xếp hàm cha! |
| **Áp lực ngược bộ nhớ kết quả** | Không giới hạn nếu dùng `mpsc::channel()` vô hạn. | Phụ thuộc loại kênh kết quả (`channel` vs `sync_channel`). | Dùng `mpsc::sync_channel(bound)` khống chế bộ nhớ kênh luôn cố định `O(workers)`. |
| **Bảo đảm kết thúc luồng** | Thủ công gọi `handle.join()` cho từng phần tử trong `Vec`. | Thủ công gọi `handle.join()`, dễ quên nếu trả lỗi sớm bằng `?`. | **Tự động 100%**: `thread::scope` không bao giờ thoát chừng nào còn luồng con đang chạy. |

Hãy theo dõi sơ đồ đường đi dữ liệu và sơ đồ quyền sở hữu Aquascope `R / W / O` bên trong hàm `execute_scan` của `code/ch40/src/main.rs`:

```text
LUỒNG THỰC THI ĐỒNG THỜI BÊN TRONG `execute_scan` (`code/ch40/src/main.rs`)
────────────────────────────────────────────────────────────────────────────────────────────
[Luồng Chính]                                      [Nhóm Luồng Công Nhân (effective_workers)]
  ordered_ports: Vec<u16>  (bất biến, [R - O])       ├─ Luồng 0: mượn `&ordered_ports`, `&next_idx`
  next_idx: AtomicUsize    (0..N, dùng chung `&`)    │   loop { idx = next_idx.fetch_add(1, Relaxed)
  (tx, rx) = mpsc::sync_channel(bound)               │          probe -> worker_tx.send(res) }
                                                     ├─ Luồng 1: ...
  thread::scope(|s| {                                └─ Luồng K-1: ...
    1. Spawn K luồng, mỗi luồng giữ `worker_tx = tx.clone()`
    2. drop(tx);          ◄─── BẮT BUỘC! Hủy bản sao Sender gốc của Luồng Chính!
    3. for item in rx {   ◄─── BẮT BUỘC tiêu thụ NGAY TRONG `scope`!
         results.push(item);   Nếu đặt `for item in rx` NGOÀI `scope`:
       }                       Luồng con gửi đầy `sync_channel(bound)` bị BLOCK chờ Luồng Chính
                               đọc `rx`, còn Luồng Chính ở cuối `scope` bị BLOCK chờ Luồng Con
                               join() ===> BẾ TẮC DEADLOCK 100%!
  }); ◄── Rào chắn hợp nhất: mọi luồng con chắc chắn đã thoát & thả `worker_tx`!

  results.sort_by_key(|r| r.port);  ◄── Khôi phục thứ tự tất định dù lúc quét đã xáo trộn!
```

Hai cơ chế ẩn sâu trong kiến trúc trên xứng đáng được phân tích kỹ lưỡng đến tận cấp phần cứng và quy tắc kiểu của Rust:

1. **Tại sao `Ordering::Relaxed` lại an toàn tuyệt đối cho `next_idx.fetch_add(1, Ordering::Relaxed)` và các bộ đếm `open_count`, `closed_count`?**
   Mỗi phần tử trong `ordered_ports` đã có giá trị bất biến hoàn toàn trước khi `thread::scope` bắt đầu, và `thread::scope` thiết lập quan hệ *happens-before* (đồng bộ hóa bộ nhớ giữa luồng cha và các luồng con khi khởi tạo cũng như khi kết thúc `join`). Trong vòng lặp làm việc, biến `next_idx` không hề dùng để công bố dữ liệu mới nào do một luồng khác vừa ghi lên RAM (*publication pattern*) — nó chỉ cần duy nhất **tính nguyên tử (*atomicity*)** sao cho hai nhân CPU khác nhau không bao giờ rút trùng cùng một chỉ số `idx`. Lệnh phần cứng `LOCK XADD` (trên x86_64) hoặc `LDADD` (trên ARM64) ở mức `Ordering::Relaxed` bảo đảm tuyệt đối điều đó với chi phí thấp nhất mà không chèn rào cản bộ nhớ (*memory barrier*) thừa thãi. Tương tự, sau khi `thread::scope` hoàn tất rào chắn hợp nhất (*join barrier*), mọi ghi nhận lên `open_count`, `closed_count`, `filtered_count` chắc chắn đã khả kiến với luồng chính khi đọc `.load(Ordering::Relaxed)`.

2. **Bắt buộc `drop(tx)` và vị trí đặt vòng lặp `for item in rx` — Hai lỗi treo kinh điển**:
   - Kênh `mpsc` (*Multi-Producer, Single-Consumer*) chỉ đóng đầu đọc `rx` (trả về `None` để kết thúc vòng lặp `for item in rx`) khi và chỉ khi **bộ đếm tham chiếu của mọi đầu gửi `Sender`/`SyncSender` đều giảm về `0`**. Khi luồng chính gọi `tx.clone()` cho `K` luồng công nhân, tổng số `Sender` đang sống là **`K + 1`** (tính cả bản gốc `tx` trên luồng chính). Nếu bạn quên gọi `drop(tx)` trước vòng lặp `for item in rx`, ngay cả khi tất cả `K` luồng công nhân đã hoàn thành nhiệm vụ và tự động giải phóng `worker_tx`, biến `tx` trên chính luồng chính vẫn còn sống! Luồng chính ngồi chờ chính... bản thân mình gửi thêm tin nhắn — tiến trình **treo vĩnh viễn**!
   - Thứ hai, khi nâng cấp từ kênh vô hạn (`mpsc::channel`) lên kênh có giới hạn dung lượng (`mpsc::sync_channel(bound)`) để chống tràn RAM khi quét dải cổng lớn có bật `include_closed_and_filtered = true`, bạn phải cực kỳ tỉnh táo về thứ tự thực thi: nếu đặt vòng lặp `for item in rx` **bên ngoài** khối `thread::scope(|s| { ... })`, thì khi số kết quả vượt qua `bound` (ví dụ `bound = 16`, có `100` cổng cần gửi), các luồng công nhân sẽ bị chặn đứng ở lệnh `worker_tx.send(res)` để chờ luồng chính rút bớt phần tử khỏi `rx`; trong khi đó luồng chính lại đang kẹt ở dấu ngoặc đóng `}` của `thread::scope` để chờ tất cả luồng công nhân kết thúc trước khi đi tiếp xuống vòng `for item in rx`! Giải pháp triệt để chính là **đặt `drop(tx)` và `for item in rx` ngay bên trong `thread::scope`** — khi đó luồng chính liên tục rút dữ liệu song song trong lúc các luồng công nhân đẩy kết quả vào, dung lượng kênh bị kìm chặt ở đúng mức `bound`, và mọi điều kiện khóa chéo biến mất hoàn toàn.

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Xét một hàm quét được viết lại hơi khác so với `execute_scan` trong `code/ch40/src/main.rs`:
```rust,ignore
let (tx, rx) = mpsc::sync_channel::<PortResult>(8);
let mut results = Vec::new();
thread::scope(|s| {
    for _ in 0..4 {
        let w_tx = tx.clone();
        s.spawn(move || { /* quét 100 cổng và gửi toàn bộ qua w_tx.send(...) */ });
    }
    drop(tx);
});
for r in rx { results.push(r); }
```
Hãy trả lời ba câu hỏi sau:
1. Đoạn mã trên sẽ biểu hiện hành vi gì khi chạy thực tế trên dải `100` cổng? Vì sao?
2. Nếu tác giả tăng dung lượng `sync_channel` từ `8` lên `100` để "chữa cháy", chuyện gì xảy ra nếu hôm sau có người truyền vào `10.000` cổng?
3. Nếu sửa lại đúng bằng cách đưa `for r in rx` vào trong `thread::scope`, nhưng lại *xóa* dòng `drop(tx);` ra ngoài sau `scope`, đoạn mã có biên dịch được không? Và chuyện gì xảy ra lúc chạy?

- **Phân tích**:
  1. **Deadlock (treo vĩnh viễn) 100%!** Bốn luồng con cùng đẩy tối đa `8` kết quả đầu tiên vào bộ đệm của `sync_channel(8)`. Từ kết quả thứ `9` trở đi, cả `4` luồng con đều bị `w_tx.send(...)` đưa vào trạng thái ngủ (*blocked*) chờ luồng chính gọi `rx.recv()`. Nhưng luồng chính lại chưa hề chạm tới dòng `for r in rx` vì nó đang bị chặn tại dấu `}` kết thúc `thread::scope`, chờ `4` luồng con tự thoát trước! Hai bên chờ nhau tạo thành **chu trình chờ (*Coffman circular wait*)** hoàn hảo.
  2. Tăng `bound` lên `100` chỉ là vá víu tạm bợ cho đầu vào nhỏ; ngay khi dải quét tăng lên `10.000` cổng, sức chứa `100` lại bị lấp đầy và lỗi deadlock âm thầm tái phát ở quy mô sản xuất. Kiến trúc đúng tuyệt đối không phụ thuộc vào tỷ lệ giữa `bound` và tổng số cổng: luồng tiêu thụ `rx` bắt buộc phải chạy **đồng thời** với luồng sản xuất `w_tx` (tức đặt `for r in rx` *bên trong* `thread::scope` trước khi `scope` chờ hợp nhất).
  3. Đoạn mã **vẫn biên dịch bình thường** (trình biên dịch không kiểm tra logic đóng kênh động), nhưng lúc chạy sẽ **treo vĩnh viễn ở vòng lặp `for r in rx`**! Khi `4` luồng con quét xong cả `100` cổng và tự thoát, `4` bản sao `w_tx` đã hủy, nhưng bản gốc `tx` vẫn còn sống trong thân `thread::scope` ngay sau vòng `for r in rx`. Vì còn `1` `SyncSender` sống, `rx` chờ mãi tín hiệu đóng kênh không bao giờ tới.
</details>

---

### 4. Thu thập Banner An toàn, Sanitization Chống Tiêm ANSI & Né Tránh Heuristic IDS bằng `SplitMix64`

Biết một cổng TCP đang `Open` chỉ mới trả lời câu hỏi *"cánh cửa có mở hay không"*. Trong trinh sát an ninh mạng, thông tin quyết định việc đánh giá lỗ hổng (tra cứu CVE) nằm ở **danh tính và phiên bản phần mềm** đứng sau cánh cửa đó — được thu thập ở bước **Banner Grabbing**. Tuy nhiên, bước chuyển từ tầng giao vận (Layer 4) lên tầng ứng dụng (Layer 7) lại mở ra ba rủi ro nghiêm trọng mới nếu không phòng thủ cẩn trọng:

1. **Bẫy "Hai Timeout" và Bất đối xứng Giao thức (Passive vs Active)**:
   Trong thực tế, `TcpStream::connect_timeout` **chỉ** áp đặt giới hạn thời gian cho giai đoạn bắt tay ba bước TCP. Sau khi kết nối hoàn tất và trả về `TcpStream`, ổ cắm mới mặc định có `read_timeout = None` và `write_timeout = None` — nghĩa là **chờ vô hạn**!
   - Các giao thức kiểu **máy chủ nói trước (*Server-Speaks-First / Passive Banner*)** như `SSH` (`SSH-2.0-OpenSSH_...`), `FTP` (`220 vsFTPd...`), `SMTP` (`220 mail...`) chủ động đẩy lời chào ngay sau khi `accept()`.
   - Các giao thức kiểu **khách hỏi trước (*Client-Speaks-First / Active Probe*)** như `HTTP`, `Redis` (`PING`) hoặc dịch vụ tùy chỉnh im lặng hoàn toàn sau khi kết nối cho tới khi máy khách gửi một yêu cầu trước. Nếu gọi `.read()` mà thiếu `set_read_timeout`, trình quét lập tức bị đóng băng vĩnh viễn trước bất kỳ cổng HTTP nào!
   - Hàm `grab_banner` trong `code/ch40/src/main.rs` giải quyết đồng thời cả hai thái cực qua bốn chế độ `BannerMode` (`Disabled`, `PassiveOnly`, `ActiveHttpHead`, `PassiveThenHttp`): luôn đặt cả `set_read_timeout` lẫn `set_write_timeout`; trên các cổng web quen thuộc (`80`, `8000`, `8080`, `8443`) gửi ngay `HEAD / HTTP/1.0` để tránh lãng phí nửa thời gian chờ; còn trên các cổng lạ ở chế độ `PassiveThenHttp` thì đọc thụ động nhanh tối đa nửa timeout (tối thiểu `10 ms`), chỉ gửi tiếp `HEAD` nếu máy chủ vẫn im lặng. Cuối cùng, `refine_service_from_banner` đối chiếu banner thực tế để nhận diện cả những dịch vụ cố tình chạy ẩn trên cổng lệch chuẩn (ví dụ SSH chạy ở cổng `2222` vẫn được gắn nhãn `"SSH (Banner Confirmed)"`).

2. **Chống Tấn công Tarpit Tràn Bộ nhớ (`MAX_BANNER_BYTES`) & Tiêm Mã Thoát ANSI (`sanitize_banner`)**:
   Một máy chủ phòng thủ kiểu *honeypot* hoặc *SSH tarpit* (như `Endlessh`) được cố tình lập trình để chấp nhận kết nối rồi nhả dữ liệu vô tận (hoặc rỉ giọt từng byte mãi mãi) nhằm giữ chân và làm tràn RAM của trình quét. Nếu dùng `stream.read_to_end(&mut vec)`, trình quét sẽ tiêu thụ hàng gigabyte RAM rồi sập tiến trình (`OOM`). Bằng cách dùng một **mảng đệm cố định trên ngăn xếp `[u8; MAX_BANNER_BYTES]` (`256` byte)** và chỉ gọi **một lần `stream.read(&mut buf)`**, lượng bộ nhớ cấp phát cho mỗi banner luôn bị chặn cứng tại `256` byte bất kể kẻ tấn công bơm vào `4 KiB` hay `10 GiB`.

   Chưa dừng ở kích thước, dữ liệu đến từ một cổng lạ trên Internet là **dữ liệu không đáng tin cậy (*untrusted input*)**. Nếu kẻ phòng thủ nhúng chuỗi thoát terminal ANSI như `\x1b[2J` (xóa màn hình), `\x1b[31m` (đổi màu giả thông báo lỗi), hoặc `\x1b]0;...` (sửa tiêu đề cửa sổ terminal) vào banner phản hồi, việc in trực tiếp `String::from_utf8_lossy` lên màn hình sẽ biến trình giả lập terminal của chuyên gia bảo mật thành nạn nhân bị thao túng hiển thị. Hàm `sanitize_banner` xử lý triệt để vấn đề bằng cách quy chuẩn mọi ký tự xuống dòng/tab về khoảng trắng đơn, và **thay thế toàn bộ ký tự điều khiển C0/C1 (`ch.is_control()`, bao gồm `0x1b` ESC và `0x07` BEL) thành dấu `.`**, giúp log đầu ra luôn là văn bản thuần an toàn tuyệt đối.

3. **Xáo trộn Cổng Tất định (`SplitMix64` + Fisher–Yates) Chống Luật Phát hiện Quét Tuần tự**:
   Các hệ thống tường lửa và IDS doanh nghiệp thường đặt luật nhận diện rất đơn giản: nếu cùng một IP nguồn chạm vào chuỗi cổng tăng liên tiếp `20, 21, 22, 23, 24, 25...` trong vài giây, lập tức đưa IP đó vào danh sách đen! Chế độ `ScanOrder::Shuffled { seed }` áp dụng bộ sinh số giả ngẫu nhiên `SplitMix64` (tất định 100%, không cần phụ thuộc crate ngoài) kết hợp thuật toán **hoán vị Fisher–Yates** để phát gói tin theo thứ tự ngẫu nhiên hóa trên đường dây mạng. Sau khi `execute_scan` thu thập xong kết quả từ tất cả các luồng qua kênh `sync_channel`, hàm gọi `results.sort_by_key(|r| r.port)` ở bước cuối để báo cáo đầu ra luôn có thứ tự tăng dần sạch sẽ và có thể tái lập 100% khi chạy lại cùng `seed`.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Giả sử trình quét kết nối vào một cổng `9999` đang chạy máy chủ bẫy (*honeypot*). Ngay khi vừa `accept()`, máy chủ bẫy này đẩy về luồng byte gồm:
- `40` byte đầu: `b"HTTP/1.1 200 OK\r\nServer: \x1b[31mTRAP\x07\r\n\r\n"`
- Tiếp theo đó: bơm liên tục `10.000.000` byte ký tự `'X'` trước khi đóng kết nối.

Khi `execute_scan` chạy với `ScanOrder::Shuffled { seed: 2024 }` và `BannerMode::PassiveThenHttp`:
1. Trình quét cấp phát bao nhiêu byte bộ đệm đọc cho kết nối này? Quá trình quét có bị treo hoặc văng lỗi OOM bởi `10 MB` chữ `'X'` không?
2. Chuỗi `banner` nằm trong `PortResult` có chứa byte `\x1b` (ESC) hay `\x07` (BEL) không? `service_hint` sẽ nhận giá trị gì?
3. Vì sao thứ tự xuất hiện của cổng `9999` trong `ScanReport::results` không bị thay đổi dù danh sách cổng đã bị xáo trộn bằng `SplitMix64` trước khi gửi lên mạng?

- **Phân tích**:
  1. Hàm `read_capped_banner` cấp phát **duy nhất `256` byte trên ngăn xếp** (`let mut buf = [0u8; MAX_BANNER_BYTES];`) và đọc đúng một lần tối đa `256` byte. Khoảng `9.999.784` byte `'X'` còn lại trong dòng dữ liệu không bao giờ được đọc vào RAM người dùng: ngay sau đó `drop(stream)` đóng ổ cắm (nhân hệ điều hành gửi `FIN`/`RST` dọn sạch phần đệm mạng còn dư), loại bỏ hoàn toàn nguy cơ tràn RAM hay treo trình quét.
  2. Không! `sanitize_banner` chuyển các ký tự `\r`, `\n` thành dấu cách `' '` và biến mọi ký tự điều khiển (`\x1b` và `\x07`) thành dấu `'.'`, tạo ra chuỗi an toàn bắt đầu bằng `"HTTP/1.1 200 OK Server: .[31mTRAP. XXXX..."`. Nhờ tiền tố chứa `"HTTP/1."`, hàm `refine_service_from_banner` phân loại chính xác thành **`"HTTP (Banner Confirmed)"`** dù cổng là `9999` chứ không phải `80`!
  3. Việc xáo trộn `SplitMix64` chỉ tác động tới thứ tự **phát gói dò trên mạng** (`ordered_ports`), giúp đánh lạc hướng luật phát hiện quét tuần tự của IDS. Khi kết quả đổ về kênh `mpsc` theo thứ tự ngẫu nhiên từ các luồng khác nhau, bước `results.sort_by_key(|r| r.port)` ở cuối `execute_scan` khôi phục hoàn toàn thứ tự tăng dần theo số hiệu cổng, bảo đảm `ScanReport` là **100% tất định** giữa mọi lần chạy.
</details>

---

### 5. Lộ trình Nâng cấp Thế hệ Kế tiếp: Khi nào dùng OS Thread Pool vs Async `epoll`/`kqueue` vs Raw Socket `SYN`

Một kỹ sư hệ thống thực thụ luôn biết rõ **biên giới hiệu năng** của công cụ mình đang cầm trong tay. Động cơ `ch40` dùng nhóm luồng hệ điều hành đồng bộ (`std::thread::scope`) là lựa chọn mẫu mực cho phạm vi quét vừa phải (`1–256` luồng đồng thời, quét vài nghìn cổng với độ tin cậy 100% và `0` phụ thuộc ngoài). Tuy nhiên, khi bài toán mở rộng lên quét trọn `65.535` cổng trên hàng trăm dải IP `/24` như `RustScan` hay `Masscan`, kiến trúc sẽ chuyển dịch sang hai thế hệ tiếp theo mà bạn sẽ tiếp tục học trong sách:

| Tiêu chí kỹ thuật | Thế hệ 1: Nhóm luồng OS đồng bộ (`ch40` — `std::thread::scope`) | Thế hệ 2: Đa dồn kênh bất đồng bộ (`epoll`/`kqueue`, Tokio — [Chương 49](./chuong_49.md)) | Thế hệ 3: Phi trạng thái gói thô (`Raw Socket SYN` — [Chương 41](./chuong_41.md), [Chương 99](./chuong_99.md)) |
|---|---|---|---|
| **Cơ chế chờ I/O** | Mỗi luồng OS tự chặn trên `poll()` bên trong `connect_timeout`. | **1 luồng vòng lặp sự kiện** theo dõi đồng thời hàng nghìn `Future` qua `epoll`/`kqueue`. | Tách rời hai luồng: một luồng phát `SYN` thô không lưu trạng thái socket; một luồng bắt `SYN-ACK` qua `AF_PACKET` / `pcap`. |
| **RAM cho mỗi cổng đang chờ** | ~`2 MiB` ngăn xếp ảo mỗi luồng (nên trần thực tế khoảng `256` cổng song song). | Chỉ vài trăm byte cho máy trạng thái `Future` — chạy dễ dàng `5.000–20.000` cổng song song! | Gần như **`0` byte** trạng thái mỗi kết nối (chỉ mã hóa cookie trong `ISN` theo kiểu SYN cookie!). |
| **Quyền hệ thống & `unsafe`** | **Không cần quyền `root`**, 100% Safe Rust `#![forbid(unsafe_code)]`, chạy mọi OS. | **Không cần quyền `root`**, đa số thao tác vẫn nằm ở không gian người dùng qua tầng runtime. | **Bắt buộc quyền `root` / `CAP_NET_RAW`**, tự dựng tiêu đề IP/TCP + tổng kiểm tra, không hỗ trợ chuẩn trên mọi hộp cát. |
| **Thông lượng điển hình** | ~`500 – 3.000` cổng/giây (phù hợp quét nhắm mục tiêu & thu thập banner). | ~`10.000 – 50.000` cổng/giây (nhưng vẫn tiêu tốn FD `ulimit -n` nếu mở nhiều socket cùng lúc). | Hàng trăm nghìn tới hàng triệu gói/giây (phụ thuộc tốc độ card mạng NIC và đường truyền). |

Nhìn vào bảng đối chiếu trên, bạn sẽ hiểu ngay vì sao công cụ nổi tiếng **`RustScan`** chọn giải pháp lai đầy khôn ngoan: nó dùng tầng quét bất đồng bộ viết bằng Rust (thế hệ 2) để rà chớp nhoáng $65.535$ cổng tìm ra danh sách ít ỏi các cổng mở trong vài giây, rồi tự động chuyển đúng những cổng mở đó cho `Nmap` thực hiện nhận dạng dịch vụ và chạy script sâu. Những gì bạn nắm được trong chương này — từ phân loại lỗi kết nối, kiểm soát `ulimit -n`, giới hạn `TIME_WAIT`, thu thập banner an toàn cho tới điều phối đồng thời — đều giữ nguyên giá trị cốt lõi ở cả ba thế hệ.

---

### 6. Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

Khi triển khai cùng một kiến trúc trình quét cổng mạng đa luồng trên các hệ sinh thái ngôn ngữ khác nhau, sự khác biệt quyết định không nằm ở cú pháp gọi hàm `connect`, mà ở cách ngôn ngữ bảo vệ lập trình viên trước **tranh chấp dữ liệu (*Data Race*)**, **rò rỉ File Descriptor**, và **lỗi xử lý vùng đệm mạng**:

| Khía cạnh kỹ thuật | `C / C++` (`pthreads` + POSIX sockets) | `Python / JS / Go` | `Rust 2024` (`ch40`) |
|---|---|---|---|
| **Chia sẻ cấu hình & bộ đếm giữa nhiều luồng** | Chia sẻ con trỏ thô tới biến cục bộ trên ngăn xếp cha rất dễ tạo **con trỏ treo (UB)** nếu hàm cha thoát trước luồng con; quên khóa hay quên `std::atomic` gây Data Race im lặng. | Python bị **GIL** khóa chạy tuần tự CPU (chỉ song song khi chờ I/O); JS đơn luồng event loop; Go cho phép goroutine bắt giữ con trỏ dẫn tới Data Race chỉ phát hiện được khi chạy với `-race`. | **`Send + Sync` + `std::thread::scope`**: trình biên dịch **chứng minh tĩnh** không có Data Race (`E0277` chặn `Rc`), cho phép mượn trực tiếp biến cục bộ `&ordered_ports` không cần cấp phát Heap thừa! |
| **Vòng đời Socket File Descriptor** | Quên gọi `close(fd)` trên một nhánh `goto cleanup` hoặc khi ném ngoại lệ C++ gây rò rỉ FD âm thầm tới khi sập `EMFILE` (phải tự bọc RAII cẩn thận ở C++). | Python và JS dựa vào bộ dọn rác (GC) để đóng socket trễ trong finalizer — chạy quét nhanh rất dễ chạm trần `ulimit -n` trước khi GC kịp chạy nếu thiếu `with` / `defer`. | **Deterministic RAII (`Drop`)**: `TcpStream` tự động phát lệnh `close(fd)` ngay khoảnh khắc rời phạm vi hoặc `drop(stream)`, ngay cả khi luồng gặp panic. |
| **Kênh truyền kết quả & điều kiện dừng** | Tự dựng hàng đợi khóa `pthread_mutex_t` + biến điều kiện `pthread_cond_t`; quên phát tín hiệu đánh thức gây treo vĩnh viễn. | Go `chan` đóng thủ công `close(ch)` bằng `sync.WaitGroup` — nếu đóng kênh khi còn goroutine đang gửi sẽ gây **panic lúc chạy** (`send on closed channel`). | **`mpsc::sync_channel`**: việc đóng kênh gắn chặt vào **quy tắc sở hữu** — kênh tự đóng an toàn khi mọi bản sao `Sender` bị `drop`, loại bỏ hoàn toàn lỗi gửi vào kênh đã đóng! |
| **An toàn bộ đệm khi đọc Banner** | Dùng `recv` vào mảng `char buf[256]` nhưng quên trừ 1 byte cho `\0` kết thúc chuỗi hoặc tính sai độ dài dễ gây **Stack Buffer Overflow** hoặc rò rỉ bộ nhớ chưa khởi tạo. | Đọc không giới hạn hoặc chuỗi byte thô có thể chứa mã thoát làm hỏng log, tốn cấp phát bộ nhớ liên tục qua GC. | Lát cắt có biên độ dài `&buf[..n]` kiểm tra ở tầng kiểu, `String::from_utf8_lossy` an toàn cho dữ liệu nhị phân lạ, **100% miễn nhiễm tràn bộ đệm** (`#![forbid(unsafe_code)]`). |

#### Năm Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Sinh mỗi cổng một luồng hoặc dùng `thread::spawn` vô tội vạ không chặn trần FD**:
   - ❌ **Đối mẫu**: Viết `for port in 1..=65535 { thread::spawn(move || check(port)); }` khiến máy chạy hết bộ nhớ ảo cho ngăn xếp và gãy ngay tại ngưỡng `ulimit -n` (`EMFILE`).
   - ✅ **Chuẩn mực**: Dùng nhóm luồng cố định với số lượng kẹp chặt trong `worker_count.min(ports.len()).clamp(1, MAX_WORKERS_CAP)` để đảm bảo số socket đồng thời luôn nằm trong vùng an toàn của mọi hệ điều hành.
2. **Ghép chuỗi địa chỉ `format!("{ip}:{port}")` và lặp lại `.parse::<IpAddr>()` trong vòng lặp nóng**:
   - ❌ **Đối mẫu**: Để hàm `check_single_port` nhận `ip: &str` rồi chạy `format!("{ip}:{port}")` ở mỗi cổng — vừa cấp phát chuỗi Heap hàng chục nghìn lần, vừa **hỏng hoàn toàn với IPv6** (vì IPv6 phải bọc ngoặc vuông `[::1]:80`, không thể viết `::1:80`).
   - ✅ **Chuẩn mực**: Phân tích `IpAddr::from_str` **đúng một lần** tại `ScanConfig::new` (*Parse, don't validate*), rồi truyền thẳng `IpAddr` (kiểu `Copy` chỉ `16–20` byte trên ngăn xếp) vào `SocketAddr::new(ip, port)` hỗ trợ chuẩn cả IPv4 lẫn IPv6 không cần cấp phát thêm byte Heap nào.
3. **Ôm chặt `MutexGuard` trong khi chờ I/O mạng hoặc `thread::sleep`**:
   - ❌ **Đối mẫu**: Viết `let guard = queue.lock().unwrap(); let port = guard.recv(); probe_port(port);` hoặc `thread::sleep(wait)` ngay bên trong khối khóa `Mutex` — biến `256` luồng song song thành chạy nối đuôi tuần tự từng người một!
   - ✅ **Chuẩn mực**: Thu hẹp phạm vi khóa xuống mức vi mô bằng khối `{ ... }`: lấy xong số cổng hoặc tính xong khoảng thời gian `wait` thì **thả `MutexGuard` ngay trước khi thực thi bất kỳ phép chờ nào** (hoặc thay hẳn hàng đợi bằng con trỏ nguyên tử `AtomicUsize::fetch_add` không khóa).
4. **Đọc banner không đặt `read_timeout` hoặc đọc vô hạn bằng `read_to_end`**:
   - ❌ **Đối mẫu**: Kết nối xong cổng mở liền gọi `stream.read_to_end(&mut buf)` mà không đặt `set_read_timeout` — một dịch vụ im lặng làm luồng quét treo vĩnh viễn, còn một máy chủ tarpit đẩy `1 GiB` byte rác làm văng `OOM`.
   - ✅ **Chuẩn mực**: Luôn đặt cả `set_read_timeout` lẫn `set_write_timeout`, đọc tối đa bằng bộ đệm cố định `[u8; MAX_BANNER_BYTES]`, và đưa qua bộ lọc `sanitize_banner` để triệt tiêu ký tự điều khiển ANSI trước khi lưu hoặc in ra màn hình.
5. **Quên `drop(tx)` hoặc đặt vòng lặp `for item in rx` sau khi `thread::scope` kết thúc với `sync_channel`**:
   - ❌ **Đối mẫu**: Giữ nguyên bản sao `tx` gốc trên luồng chính rồi chạy `for item in rx`, hoặc để luồng chính đợi `thread::scope` hợp nhất xong mới bắt đầu đọc kênh `sync_channel` có giới hạn.
   - ✅ **Chuẩn mực**: Luôn gọi `drop(tx)` ngay sau vòng lặp khởi tạo luồng công nhân và tiêu thụ `rx` **ngay bên trong** thân `thread::scope` để luồng chính rút kết quả song song với các luồng sản xuất.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Trước khi khảo sát trọn vẹn kiến trúc crate `ch40`, bạn hãy biên dịch và chạy lần lượt **5 thí nghiệm độc lập** dưới đây bằng `rustc --edition 2024` (mọi thí nghiệm đều chạy ngoại tuyến 100% trên `127.0.0.1` với độ trễ gần như tức thời):

### Thí nghiệm 1: Phân loại Ba Trạng thái `Open` / `Closed` / `Filtered` & Đóng gói `SocketAddr::new` cho IPv4/IPv6

Thí nghiệm này chứng minh cách hệ điều hành phân biệt rạch ròi giữa cổng mở (`TcpListener` đang lắng nghe) và cổng đóng tức thì (`RST` — `ConnectionRefused`), đồng thời cho thấy tại sao `SocketAddr::new` ghép được cả IPv4 lẫn IPv6 mà `format!("{ip}:{port}")` sẽ thất bại thảm hại.

```rust
use std::io::ErrorKind;
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
use std::time::Duration;

#[derive(Debug, PartialEq, Eq)]
enum MiniState { Open, Closed, Filtered, Unreachable }

fn probe_once(ip: IpAddr, port: u16, timeout: Duration) -> MiniState {
    // SocketAddr::new xử lý chuẩn cả IPv4 (127.0.0.1:80) lẫn IPv6 ([::1]:80) mà 0 cấp phát Heap!
    let addr = SocketAddr::new(ip, port);
    match TcpStream::connect_timeout(&addr, timeout) {
        Ok(stream) => {
            drop(stream); // RAII đóng FD ngay lập tức.
            MiniState::Open
        }
        Err(e) => match e.kind() {
            ErrorKind::ConnectionRefused => MiniState::Closed,
            ErrorKind::TimedOut | ErrorKind::WouldBlock => MiniState::Filtered,
            _ => MiniState::Unreachable,
        },
    }
}

fn main() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let open_port = listener.local_addr().unwrap().port();

    let temp = TcpListener::bind("127.0.0.1:0").unwrap();
    let closed_port = temp.local_addr().unwrap().port();
    drop(temp); // Đóng cổng -> các kết nối tới sẽ nhận ngay gói RST.

    let v4: IpAddr = "127.0.0.1".parse().unwrap();
    let v6: IpAddr = "::1".parse().unwrap();
    assert_eq!(SocketAddr::new(v6, 443).to_string(), "[::1]:443");

    assert_eq!(probe_once(v4, open_port, Duration::from_millis(100)), MiniState::Open);
    assert_eq!(probe_once(v4, closed_port, Duration::from_millis(100)), MiniState::Closed);
    println!("Thí nghiệm 1 OK: open={open_port} (Open), closed={closed_port} (Closed), IPv6={}", SocketAddr::new(v6, 443));
}
```

### Thí nghiệm 2: Giao thức Đóng Kênh `drop(tx)` & Tiêu thụ `sync_channel` Trong `std::thread::scope` Không Deadlock

Thí nghiệm này ép một kênh `mpsc::sync_channel` chỉ có dung lượng đúng **`2`** phần tử nhưng có `4` luồng đồng thời đẩy tổng cộng **`24`** kết quả về luồng chính. Nhờ gọi `drop(tx)` đúng lúc và đặt vòng lặp `for val in rx` *ngay trong* `thread::scope`, toàn bộ dữ liệu đi qua êm ái không bao giờ kẹt bộ nhớ hay treo tiến trình.

```rust
use std::sync::mpsc;
use std::thread;

fn main() {
    // Kênh chỉ chứa tối đa 2 phần tử, nhỏ hơn gấp 12 lần tổng số 24 thông điệp sẽ gửi!
    let (tx, rx) = mpsc::sync_channel::<u16>(2);
    let mut collected = Vec::new();

    thread::scope(|s| {
        for worker_id in 0..4u16 {
            let worker_tx = tx.clone();
            s.spawn(move || {
                for step in 0..6u16 {
                    let port = 8000 + worker_id * 10 + step;
                    worker_tx.send(port).unwrap();
                }
            });
        }

        // BẮT BUỘC hủy bản sao Sender gốc ở đây để `rx` biết khi nào mọi luồng con dừng.
        drop(tx);

        // Tiêu thụ NGAY TRONG `scope` để giải phóng khe trống của `sync_channel(2)`!
        for port in rx {
            collected.push(port);
        }
    });

    collected.sort_unstable();
    assert_eq!(collected.len(), 24);
    println!("Thí nghiệm 2 OK: Đã gom trọn {} kết quả qua sync_channel(2) không deadlock!", collected.len());
}
```

### Thí nghiệm 3: Đọ sức Chia lô Tĩnh (`chunks`) vs Kéo việc Không khóa (`AtomicUsize::fetch_add`) trước Cổng Thiên lệch

Mô phỏng một dải `16` cổng có **8 cổng đầu tiên** tốn độ trễ I/O mô phỏng `12 ms` mỗi cổng (tượng trưng các cổng `Filtered` bị tường lửa nuốt gói tin) và **8 cổng cuối** phản hồi nhanh trong `1 ms` (tượng trưng các cổng `Closed` trả `RST` ngay lập tức) chia cho `4` luồng công nhân. Với rào chắn `Barrier`, cả `4` luồng xuất phát cùng lúc — hãy quan sát độ chênh lệch tải (*makespan*) giữa hai chiến lược:

```rust
use std::sync::Barrier;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread;
use std::time::{Duration, Instant};

fn simulated_io_ms(port_idx: usize) -> u64 {
    if port_idx < 8 { 12 } else { 1 } // 8 cổng đầu chậm gấp 12 lần (tường lửa DROP)!
}

fn main() {
    let total = 16usize;
    let workers = 4usize;

    // 1. Chia lô tĩnh (chunks(4)): Công nhân 0 & 1 ôm trọn 8 cổng chậm -> makespan = 4 * 12 = 48ms!
    let static_loads: Vec<u64> = (0..total)
        .collect::<Vec<_>>()
        .chunks(total.div_ceil(workers))
        .map(|chunk| chunk.iter().map(|&idx| simulated_io_ms(idx)).sum())
        .collect();
    let static_makespan = *static_loads.iter().max().unwrap();

    // 2. Kéo việc động qua `AtomicUsize::fetch_add`:
    //    Luồng nào xong sớm tự động rút việc mới; tải được dàn đều trên cả 4 luồng!
    let cursor = AtomicUsize::new(0);
    let ready = Barrier::new(workers);
    let started = Instant::now();
    let dynamic_loads = thread::scope(|s| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                let c = &cursor;
                let b = &ready;
                s.spawn(move || {
                    b.wait(); // Đảm bảo cả 4 luồng cùng xuất phát tại vạch đích.
                    let mut load = 0u64;
                    loop {
                        let idx = c.fetch_add(1, Ordering::Relaxed);
                        if idx >= total { break; }
                        let ms = simulated_io_ms(idx);
                        thread::sleep(Duration::from_millis(ms));
                        load += ms;
                    }
                    load
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect::<Vec<_>>()
    });
    let elapsed_ms = started.elapsed().as_millis();

    assert_eq!(static_makespan, 48);
    assert_eq!(dynamic_loads.iter().sum::<u64>(), 8 * 12 + 8);
    println!(
        "Thí nghiệm 3 OK: Chia tĩnh makespan={}ms (lệch {:?}) vs Atomic kéo việc {:?} (thực tế {}ms)",
        static_makespan, static_loads, dynamic_loads, elapsed_ms
    );
}
```

### Thí nghiệm 4: Thu thập Banner Chống Tarpit Bơm Tràn RAM & Vệ sinh Chống Tiêm Mã Thoát ANSI (`\x1b`)

Thí nghiệm này dựng một dịch vụ giả lập vừa chèn chuỗi điều khiển ANSI nguy hiểm (`\x1b[31m`, `\x07`), vừa xả liền lúc `4.096` byte dữ liệu rác nhằm đánh sập bộ nhớ trình quét. Ta kiểm chứng bộ đệm cố định `MAX_BANNER_BYTES = 256` cùng hàm lọc byte điều khiển.

```rust
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;
use std::time::Duration;

const MAX_BYTES: usize = 256;

fn sanitize(raw: &[u8]) -> String {
    let lossy = String::from_utf8_lossy(&raw[..raw.len().min(MAX_BYTES)]);
    lossy.chars()
        .map(|c| if matches!(c, '\r' | '\n' | '\t') { ' ' } else if c.is_control() { '.' } else { c })
        .collect::<String>()
        .trim()
        .to_string()
}

fn main() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();

    let banner = thread::scope(|s| {
        s.spawn(|| {
            let (mut conn, _) = listener.accept().unwrap();
            let mut payload = b"SSH-2.0-Trap\x1b[31mALERT\x07\r\n".to_vec();
            payload.extend(std::iter::repeat_n(b'X', 4096)); // Bơm tràn 4 KiB rác!
            let _ = conn.write_all(&payload);
        });

        let mut stream = TcpStream::connect_timeout(&addr, Duration::from_millis(200)).unwrap();
        stream.set_read_timeout(Some(Duration::from_millis(200))).unwrap();
        let mut buf = [0u8; MAX_BYTES]; // Chỉ đọc tối đa 256 byte trên ngăn xếp!
        let n = stream.read(&mut buf).unwrap();
        sanitize(&buf[..n])
    });

    assert_eq!(banner.len(), MAX_BYTES);
    assert!(!banner.contains('\x1b'));
    assert!(!banner.contains('\x07'));
    assert!(banner.starts_with("SSH-2.0-Trap.[31mALERT."));
    println!("Thí nghiệm 4 OK: Cắt an toàn ở {} byte & triệt tiêu hoàn toàn mã điều khiển ANSI.", banner.len());
}
```

### Thí nghiệm 5: Xô Token Tất định theo Thời gian Ảo & Xáo trộn Cổng `SplitMix64` Phục hồi Thứ tự Đọc

Chứng minh cách kiểm thử bộ điều tiết tốc độ `TokenBucket` hoàn toàn **tất định không cần `sleep`**, đồng thời minh họa bước xáo trộn Fisher–Yates khi phát gói và sắp xếp khôi phục trật tự đầu ra.

```rust
use std::time::Duration;

struct MiniBucket { cap: f64, tokens: f64, rate: f64, last_ns: u64 }

impl MiniBucket {
    fn try_at(&mut self, now_ns: u64) -> Result<(), Duration> {
        if now_ns > self.last_ns {
            let dt = (now_ns - self.last_ns) as f64 / 1e9;
            self.tokens = (self.tokens + dt * self.rate).min(self.cap);
            self.last_ns = now_ns;
        }
        if self.tokens >= 1.0 {
            self.tokens -= 1.0;
            Ok(())
        } else {
            let wait_ns = (((1.0 - self.tokens) / self.rate) * 1e9).ceil() as u64;
            Err(Duration::from_nanos(wait_ns))
        }
    }
}

fn splitmix64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn main() {
    let mut bucket = MiniBucket { cap: 2.0, tokens: 2.0, rate: 20.0, last_ns: 0 };
    assert_eq!(bucket.try_at(0), Ok(()));
    assert_eq!(bucket.try_at(0), Ok(()));
    assert_eq!(bucket.try_at(0), Err(Duration::from_millis(50))); // 1/20s = 50ms
    assert_eq!(bucket.try_at(50_000_000), Ok(()));                // Hồi đúng 1 thẻ sau 50ms

    let mut ports = vec![21u16, 22, 80, 443, 3306, 5432, 6379, 8080];
    let original = ports.clone();
    let mut seed = 2024u64;
    for i in (1..ports.len()).rev() {
        let j = (splitmix64(&mut seed) as usize) % (i + 1);
        ports.swap(i, j);
    }
    assert_ne!(ports, original);
    ports.sort_unstable();
    assert_eq!(ports, original);
    println!("Thí nghiệm 5 OK: Xô Token hồi chính xác ở 50ms & Fisher-Yates bảo toàn đủ {} cổng.", ports.len());
}
```

> **Mã nguồn chuẩn thực hành đầy đủ (`code/ch40/src/main.rs`)**: Cài đặt hoàn chỉnh bộ phân tích đặc tả cổng `PortList::parse`, cấu hình đã kiểm chứng `ScanConfig`, phân loại trạng thái `PortState` (`Open`/`Closed`/`Filtered`/`Unreachable`), thu thập và vệ sinh banner (`grab_banner`, `sanitize_banner`, `refine_service_from_banner`), bộ điều tiết `TokenBucket`, xáo trộn `SplitMix64`, và động cơ `execute_scan` chạy trên `std::thread::scope` + `AtomicUsize` + `mpsc::sync_channel` trong 100% Safe Rust (`#![forbid(unsafe_code)]`, `0` cảnh báo với `-D warnings`, `0` `#[allow(dead_code)]`) kèm **26 unit tests** chạy tất định ngoại tuyến.

---

### Giải phẫu Kiến trúc Crate `ch40` & các Bất biến Thiết kế

Toàn bộ mã nguồn [`code/ch40/src/main.rs`](./code/ch40/src/main.rs) được tổ chức thành năm tầng tách bạch trách nhiệm, đảm bảo mọi bất biến an toàn tài nguyên và tính tất định đều được kiểm chứng ngay tại biên API:

1. **Tầng Phân tích & Kiểu An toàn Đầu vào (*Parse, Don't Validate*: `ScanError`, `PortList`, `ScanConfig`)**:
   - `PortList::parse(spec: &str)` phân tích đặc tả linh hoạt dạng `"22,80,443,8000-8010"`, sử dụng `BTreeSet<u16>` để loại bỏ trùng lặp và sắp xếp tăng dần một cách tất định. Cổng `0`, dải đảo ngược (`100-50`), chuỗi rỗng hay ký tự lỗi đều bị từ chối bằng các biến thể tường minh của `ScanError` (cài đặt đầy đủ `Display` và `std::error::Error`).
   - `ScanConfig::new` phân tích địa chỉ IP (`IpAddr::from_str`) **chỉ một lần** ngay lúc khởi tạo (hỗ trợ đồng thời IPv4 lẫn IPv6), kiểm tra `timeout > 0`, `worker_count > 0`, và cung cấp các phương thức dựng `with_order`, `with_banner_mode`, `with_rate_limit`, `with_all_states`.
   - Bất biến bảo vệ FD: phương thức `effective_workers()` luôn kẹp số luồng thực sinh vào khoảng `1..=min(worker_count, ports.len(), MAX_WORKERS_CAP)` (`256`).
2. **Tầng Lập lịch Tín hiệu & Xáo trộn (`SplitMix64`, `ScanOrder`, `order_ports`, `TokenBucket`, `acquire_rate_permit`)**:
   - `order_ports` xáo trộn danh sách cổng theo thuật toán Fisher–Yates bằng `SplitMix64` (hằng số chuẩn Knuth/Steele `0x9E37_79B9_7F4A_7C15`), bảo toàn chính xác tập hợp cổng đầu vào và cho phép tái lập 100% khi dùng lại cùng `seed`.
   - `TokenBucket::try_acquire_at(now_ns)` tách biệt hoàn toàn toán học nạp token khỏi đồng hồ hệ thống, giúp kiểm thử đơn vị chạy chính xác từng nanosecond mà không cần `thread::sleep`. Hàm `acquire_rate_permit` thu hẹp phạm vi khóa `Mutex` xuống đúng bước tính toán thời gian chờ rồi buông khóa trước khi ngủ.
3. **Tầng Thăm dò TCP & Nhận diện Dịch vụ (`probe_tcp_connect`, `classify_connect_error`, `PortState`, `PortResult`)**:
   - Ghép `SocketAddr::new(ip, port)` an toàn cho cả IPv4 và IPv6, gọi `TcpStream::connect_timeout(&addr, timeout)` rồi hủy `TcpStream` tức thì qua `drop(stream)` (RAII) ngay sau khi thăm dò xong.
   - Phân biệt tường minh bốn trạng thái `Open`, `Closed` (`ConnectionRefused`), `Filtered` (`TimedOut`/`WouldBlock`) và `Unreachable`.
4. **Tầng Thu thập Banner & Vệ sinh Đầu vào (`BannerMode`, `grab_banner`, `sanitize_banner`, `guess_service_name`, `refine_service_from_banner`)**:
   - Áp đặt cả `set_read_timeout` và `set_write_timeout` cho mỗi kết nối mở; đọc tối đa `MAX_BANNER_BYTES` (`256`) byte trên ngăn xếp chống tràn RAM từ máy chủ tarpit; lọc mọi ký tự điều khiển C0/C1 (`\x1b` ESC, `\x07` BEL) qua `sanitize_banner` chống tiêm chuỗi terminal ANSI; sau đó `refine_service_from_banner` cập nhật nhận diện dịch vụ ngay cả khi chạy ở cổng lệch chuẩn.
5. **Tầng Điều phối Đa luồng & Báo cáo (`execute_scan`, `ScanStats`, `ScanReport`)**:
   - Điều phối qua `std::thread::scope` với con trỏ kéo việc không khóa `AtomicUsize::fetch_add(1, Ordering::Relaxed)` và bốn bộ đếm nguyên tử (`open_count`, `closed_count`, `filtered_count`, `unreachable_count`).
   - Kết quả cần lưu được đẩy về luồng chính qua kênh giới hạn `mpsc::sync_channel((effective_workers * 4).max(16))`; luồng chính thực hiện `drop(tx)` rồi tiêu thụ ngay `for item in rx` bên trong `thread::scope` trước khi sắp xếp tăng dần bằng `results.sort_by_key(|r| r.port)` và xuất báo cáo tất định qua `ScanReport::format_summary`.

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Khi tự viết công cụ quét mạng đa luồng với `std::thread`, `mpsc` và `thread::scope`, năm mã lỗi biên dịch sau đây xuất hiện thường xuyên nhất — tất cả đều đóng vai trò hàng rào tĩnh bảo vệ chương trình khỏi *Data Race*, sử dụng lại sau di chuyển (*Use-After-Move*) và con trỏ treo đa luồng:

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **E0277** | `` `Rc<Atomic<usize>>` cannot be sent between threads safely `` | Đưa kiểu dữ liệu không cài đặt trait `Send` (như `Rc<T>` dùng bộ đếm không nguyên tử) qua ranh giới `thread::spawn`. | Thay `Rc<T>` bằng `Arc<T>`, hoặc mượn tham chiếu `&T` (với `T: Sync`) bên trong `std::thread::scope`. |
| **E0382** | `` use of moved value: `tx` `` | `Sender<T>` không cài `Copy`; khi truyền `tx` vào closure `move` của luồng thứ nhất, quyền sở hữu bị chuyển đi nên luồng thứ hai không thể dùng tiếp `tx`. | Nhân bản kênh gửi cho mỗi luồng trước khi gọi `spawn`: `let tx_clone = tx.clone();`. |
| **E0373** | `` closure may outlive the current function, but it borrows `target_ip` `` | Closure của `thread::spawn` thiếu từ khóa `move` nên mượn biến cục bộ ngắn hạn, vi phạm ràng buộc `'static` của luồng tách rời. | Thêm `move` để chuyển quyền sở hữu biến độc lập vào luồng con (hoặc chuyển sang `std::thread::scope`). |
| **E0521** | `` borrowed data escapes outside of function `` | Hàm nhận tham số mượn `&str` (`target_ip: &str`) rồi cố đẩy vào `thread::spawn(move || ...)`; ngay cả khi thêm `move`, tham chiếu `&str` vẫn không thỏa `'static`. | Phân tích thành kiểu `IpAddr` (`Copy`) ngay lúc nhận, hoặc chuyển sang `String` / dùng `std::thread::scope` mượn an toàn. |
| **E0507** | `` cannot move out of `*tx_ref` which is behind a shared reference `` | Cố gắng giải tham chiếu `*tx_ref` để chiếm quyền sở hữu từ một tham chiếu chia sẻ `&Sender<u16>` không cài `Copy`. | Gọi `.clone()` tường minh (`let owned = tx_ref.clone();`) hoặc dùng trực tiếp qua tham chiếu chia sẻ nếu API cho phép. |

### Chẩn đoán Thực tế từ `rustc --edition 2024` Cho 5 Lỗi Kinh điển trên Trình quét Đa luồng

Đoạn mã minh họa dưới đây cố tình vi phạm cả `5` quy tắc trên (được đặt trong khối ```` ```rust,ignore ```` để trình kiểm tra sách nhận diện đúng là mã minh họa lỗi):

```rust,ignore
use std::rc::Rc;
use std::sync::atomic::AtomicUsize;
use std::sync::mpsc::{Sender, channel};
use std::thread;

pub fn demo_e0277() {
    let counter = Rc::new(AtomicUsize::new(0));
    thread::spawn(move || { let _ = &counter; });
}

pub fn demo_e0382() {
    let (tx, _rx) = channel::<u16>();
    thread::spawn(move || { let _ = tx.send(80); });
    thread::spawn(move || { let _ = tx.send(443); });
}

pub fn demo_e0373() {
    let target_ip = String::from("127.0.0.1");
    thread::spawn(|| { println!("scan {target_ip}"); });
}

pub fn demo_e0521(target_ip: &str) {
    thread::spawn(move || { println!("scan {target_ip}"); });
}

pub fn demo_e0507(tx_ref: &Sender<u16>) {
    let owned = *tx_ref;
    let _ = owned.send(80);
}
```

Khi biên dịch bằng `rustc --edition 2024 --crate-type lib`, trình biên dịch xuất ra chính xác chuỗi chẩn đoán nguyên bản sau:

```text
error[E0277]: `Rc<Atomic<usize>>` cannot be sent between threads safely
   --> /tmp/ch40_diag5.rs:8:19
    |
  8 |     thread::spawn(move || { let _ = &counter; });
    |     ------------- -------^^^^^^^^^^^^^^^^^^^^^^
    |     |             |
    |     |             `Rc<Atomic<usize>>` cannot be sent between threads safely
    |     |             within this `{closure@/tmp/ch40_diag5.rs:8:19: 8:26}`
    |     required by a bound introduced by this call
    |
    = help: within `{closure@/tmp/ch40_diag5.rs:8:19: 8:26}`, the trait `Send` is not implemented for `Rc<Atomic<usize>>`
note: required because `counter` is used within this closure
   --> /tmp/ch40_diag5.rs:8:38
    |
  8 |     thread::spawn(move || { let _ = &counter; });
    |                                      ^^^^^^^
note: required by a bound in `spawn`
   --> .../std/src/thread/functions.rs:128:8
    |
125 | pub fn spawn<F, T>(f: F) -> JoinHandle<T>
...
128 |     F: Send + 'static,
    |        ^^^^ required by this bound in `spawn`

error[E0382]: use of moved value: `tx`
  --> /tmp/ch40_diag5.rs:14:19
   |
12 |     let (tx, _rx) = channel::<u16>();
   |          -- move occurs because `tx` has type `std::sync::mpsc::Sender<u16>`, which does not implement the `Copy` trait
13 |     thread::spawn(move || { let _ = tx.send(80); });
   |                   -------           -- variable moved due to use in closure
   |                   |
   |                   value moved into closure here
14 |     thread::spawn(move || { let _ = tx.send(443); });
   |                   ^^^^^^^           -- use occurs due to use in closure
   |                   |
   |                   value used here after move
   |
help: consider cloning the value before moving it into the closure
   |
13 ~     let value = tx.clone();
14 ~     thread::spawn(move || { let _ = value.send(80); });
   |

error[E0373]: closure may outlive the current function, but it borrows `target_ip`, which is owned by the current function
  --> /tmp/ch40_diag5.rs:19:19
   |
19 |     thread::spawn(|| { println!("scan {target_ip}"); });
   |                   ^^                   --------- `target_ip` is borrowed here
   |                   |
   |                   may outlive borrowed value `target_ip`
   |
note: function requires argument type to outlive `'static`
  --> /tmp/ch40_diag5.rs:19:5
   |
19 |     thread::spawn(|| { println!("scan {target_ip}"); });
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
help: to force the closure to take ownership of `target_ip` (and any other referenced variables), use the `move` keyword
   |
19 |     thread::spawn(move || { println!("scan {target_ip}"); });
   |                   ++++

error[E0521]: borrowed data escapes outside of function
   --> /tmp/ch40_diag5.rs:23:5
    |
 22 | pub fn demo_e0521(target_ip: &str) {
    |                   ---------  - let's call the lifetime of this reference `'1`
    |                   |
    |                   `target_ip` is only valid in the function body
 23 |     thread::spawn(move || { println!("scan {target_ip}"); });
    |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    |     |
    |     `target_ip` escapes the function body here
    |     argument requires that `'1` must outlive `'static`
    |
note: `'static` lifetime requirement from `spawn` introduced here
   --> .../std/src/thread/functions.rs:128:15
    |
128 |     F: Send + 'static,
    |               ^^^^^^^ lifetime requirement introduced here

error[E0507]: cannot move out of `*tx_ref` which is behind a shared reference
  --> /tmp/ch40_diag5.rs:27:17
   |
27 |     let owned = *tx_ref;
   |                 ^^^^^^^ move occurs because `*tx_ref` has type `std::sync::mpsc::Sender<u16>`, which does not implement the `Copy` trait
   |
help: consider removing the dereference here
   |
27 -     let owned = *tx_ref;
27 +     let owned = tx_ref;
```

Phiên bản khắc phục chuẩn mực cho lỗi `E0382` (cũng như nguyên tắc `drop(tx)` trước khi thu thập kết quả) được trình biên dịch chấp nhận sạch sẽ như sau:

```rust
use std::sync::mpsc::channel;
use std::thread;

pub fn e0382_correct() -> Vec<u16> {
    let (tx, rx) = channel::<u16>();

    let tx1 = tx.clone();
    let h1 = thread::spawn(move || { let _ = tx1.send(80); });

    let tx2 = tx.clone();
    let h2 = thread::spawn(move || { let _ = tx2.send(443); });

    drop(tx); // Hủy bản gốc để `rx` tự kết thúc sau khi h1, h2 xong việc.
    let _ = (h1.join(), h2.join());
    let mut ports: Vec<u16> = rx.into_iter().collect();
    ports.sort_unstable();
    ports
}
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ
1. **Bắt tay Ba bước & Phân loại Trạng thái Cổng**: `TcpStream::connect_timeout` thực hiện *TCP Connect Scan* không cần quyền `root`, chặn đứng thảm họa treo `127` giây do nhân thử lại `SYN`, và phân tách rõ `Open` (`SYN-ACK`), `Closed` (`ConnectionRefused` — trả `RST` tức thì) với `Filtered` (`TimedOut` — nghi bị tường lửa `DROP`).
2. **Kỷ luật Tài nguyên Hệ điều hành**: Bảo vệ trần `ulimit -n` qua `MAX_WORKERS_CAP`, tận dụng RAII (`Drop`) trên `TcpStream` để trả lại File Descriptor ngay lập tức, và dùng `TokenBucket` (luôn nhả `MutexGuard` trước khi `thread::sleep`) để không làm cạn kiệt dải cổng tạm thời `TIME_WAIT`.
3. **Đồng thời Không khóa với `std::thread::scope` + `AtomicUsize` + `sync_channel`**: Kéo việc bằng `fetch_add(1, Ordering::Relaxed)` loại bỏ thiên lệch đuôi dài khi gặp dải cổng lọc; `drop(tx)` và tiêu thụ `rx` ngay trong thân `thread::scope` giúp tránh cả lỗi treo kênh lẫn deadlock kênh có dung lượng giới hạn.
4. **Banner Grabbing An toàn & Tàng hình Tất định**: Luôn đặt cả `set_read_timeout` lẫn `set_write_timeout`, giới hạn bộ đệm ngăn xếp `MAX_BANNER_BYTES` chống tràn RAM từ tarpit, vệ sinh chuỗi loại bỏ ký tự điều khiển ANSI (`\x1b`), và xáo trộn thứ tự phát gói bằng `SplitMix64` Fisher–Yates trước khi sắp xếp khôi phục báo cáo tất định.
5. **An toàn Biên dịch của Rust 2024**: Hệ thống trait `Send`/`Sync`, quy tắc di chuyển và kiểm tra vòng đời (`E0277`, `E0382`, `E0373`, `E0521`, `E0507`) chặn đứng *Data Race* và con trỏ treo ngay trên bàn biên dịch mà không phát sinh chi phí lúc chạy.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Bộ Phân loại Mức độ Rủi ro & Phát hiện Dịch vụ Lệch Cổng Chuẩn)**:
   Dựa trên cấu trúc `PortResult` của crate `ch40`, hãy viết hai hàm:
   - `pub fn classify_service_exposure(result: &PortResult) -> (&'static str, bool)`: Nếu cổng không ở trạng thái `PortState::Open`, trả về `("KHÔNG PHƠI BÀY", false)`. Nếu cổng mở, đánh dấu mức rủi ro `"CAO"` (kèm cảnh báo `true`) cho các giao thức truyền văn bản rõ (`21`, `23`) hoặc dịch vụ nội bộ nhạy cảm (`445`, `1433`, `3306`, `3389`, `5432`, `6379`, `27017`); `"TRUNG BÌNH"` (`false`) cho `22`, `25`, `80`, `8080`; và `"THẤP"` (`false`) cho `443`, `8443` hoặc cổng chưa xác định.
   - `pub fn detect_nonstandard_port(result: &PortResult) -> Option<String>`: So sánh `result.service_hint` (hoặc `result.banner`) với `result.port`; nếu phát hiện dịch vụ SSH xác nhận qua banner nhưng chạy ở cổng khác `22`, hoặc HTTP chạy ở cổng ngoài `80 / 8000 / 8080 / 8443`, trả về mô tả rõ ràng; nếu đúng cổng chuẩn trả `None`. Viết `#[test]` kiểm chứng cả trường hợp cổng chuẩn, cổng rủi ro cao và cổng lệch chuẩn.

2. **Bài tập 2 (Trung bình — Hàng đợi Công việc Khóa Chia sẻ `Arc<Mutex<mpsc::Receiver<u16>>>` với `thread::spawn`)**:
   Để đối chiếu trực tiếp với mô hình `std::thread::scope` + `AtomicUsize` trong `code/ch40/src/main.rs`, hãy cài đặt hàm `pub fn scan_with_mutex_queue(ip: IpAddr, ports: &[u16], timeout: Duration, workers: usize) -> Vec<PortResult>` sử dụng mô hình cổ điển `thread::spawn` kết hợp `Arc<Mutex<mpsc::Receiver<u16>>>`:
   - Xử lý an toàn khi `ports.is_empty()` (trả về `Vec::new()` ngay) và kẹp `workers` trong khoảng `1..=ports.len().min(MAX_WORKERS_CAP)`.
   - Đẩy toàn bộ cổng vào kênh việc `(job_tx, job_rx)`, bắt buộc gọi `drop(job_tx)` trước khi công nhân chạy hết việc.
   - Bên trong mỗi luồng công nhân, rút từng cổng dưới khóa `MutexGuard` nhưng **bắt buộc giải phóng khóa trước khi gọi `probe_tcp_connect`**.
   - Thu thập toàn bộ kết quả mở về qua kênh kết quả thứ hai (nhớ `drop(result_tx)`), hợp nhất các luồng và sắp xếp kết quả tăng dần theo `port`. Viết `#[test]` kiểm chứng với `TcpListener::bind("127.0.0.1:0")` cùng các trường hợp biên (`ports` rỗng và `workers = 0`).

3. **Bài tập 3 (Nâng cao — Bộ Mô phỏng Máy trạng thái Wire Trace: `Connect Scan` vs `SYN Stealth Scan`)**:
   Xây dựng một bộ mô phỏng tất định ở cấp gói tin TCP (thuần Rust, không cần raw socket) để phân tích sự khác biệt giữa **TCP Connect Scan** (`-sT`) và **SYN Stealth Scan** (`-sS`):
   - Định nghĩa `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum TcpFlag { Syn, SynAck, Ack, Rst }` và cấu trúc `#[derive(Debug, Clone, PartialEq, Eq)] pub struct HandshakeTrace { pub state: PortState, pub wire_packets: Vec<TcpFlag>, pub triggers_app_accept_log: bool }`.
   - Viết hàm `pub fn simulate_tcp_probe(port_open: bool, filtered_by_firewall: bool, stealth_syn: bool) -> HandshakeTrace` mô phỏng đầy đủ 3 tình huống:
     - Nếu `filtered_by_firewall == true`: chỉ có `[TcpFlag::Syn]` trên dây, trạng thái `PortState::Filtered`, không chạm nhật ký ứng dụng.
     - Nếu `port_open == false`: mục tiêu gửi `RST`, gói trên dây là `[TcpFlag::Syn, TcpFlag::Rst]`, trạng thái `PortState::Closed`, không chạm `accept()`.
     - Nếu `port_open == true`: Connect Scan hoàn tất `[Syn, SynAck, Ack]` và đặt `triggers_app_accept_log = true`; còn SYN Stealth Scan hoàn tất nửa vời `[Syn, SynAck, Rst]`, xác định `PortState::Open` mà giữ `triggers_app_accept_log = false`.
   - Viết `#[test]` kiểm chứng tất cả các tổ hợp trạng thái trên và xác minh bất biến: với cổng mở, `SYN Stealth` tránh được nhật ký ứng dụng nhưng luôn kết thúc bằng `TcpFlag::Rst` dễ bị IDS tầng mạng phát hiện.

---

### Gợi ý & Lời giải

<details>
<summary><b>Bài tập 1 — Gợi ý</b></summary>

Dùng `match result.state` trước tiên để loại các cổng không ở trạng thái `PortState::Open`. Với `detect_nonstandard_port`, kiểm tra `result.service_hint` (hoặc `result.banner.as_deref()`) có chứa `"SSH"` khi `result.port != 22`, hoặc `"HTTP"` khi `!matches!(result.port, 80 | 8000 | 8080 | 8443)`.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
/// Đánh giá mức độ phơi bày rủi ro dựa trên trạng thái cổng và dịch vụ phỏng đoán/xác nhận.
pub fn classify_service_exposure(result: &PortResult) -> (&'static str, bool) {
    if result.state != PortState::Open {
        return ("KHÔNG PHƠI BÀY", false);
    }

    match result.port {
        21 | 23 | 445 | 1433 | 3306 | 3389 | 5432 | 6379 | 27017 => ("CAO", true),
        22 | 25 | 80 | 587 | 8000 | 8080 => ("TRUNG BÌNH", false),
        _ => ("THẤP", false),
    }
}

/// Phát hiện dịch vụ đã xác nhận qua banner nhưng cố tình chạy trên cổng lệch chuẩn.
pub fn detect_nonstandard_port(result: &PortResult) -> Option<String> {
    if result.state != PortState::Open {
        return None;
    }

    if result.service_hint == "SSH (Banner Confirmed)" && result.port != 22 {
        return Some(format!(
            "Phát hiện SSH chạy lệch cổng chuẩn tại {}/TCP",
            result.port
        ));
    }

    if result.service_hint == "HTTP (Banner Confirmed)"
        && !matches!(result.port, 80 | 8000 | 8080 | 8443)
    {
        return Some(format!(
            "Phát hiện HTTP chạy lệch cổng chuẩn tại {}/TCP",
            result.port
        ));
    }

    None
}

#[test]
fn exposure_and_nonstandard_port_detection_work_accurately() {
    let redis_open = PortResult {
        port: 6379,
        state: PortState::Open,
        service_hint: guess_service_name(6379),
        banner: Some("-NOAUTH Authentication required.".to_string()),
        latency_us: 120,
    };
    assert_eq!(classify_service_exposure(&redis_open), ("CAO", true));
    assert_eq!(detect_nonstandard_port(&redis_open), None);

    let moved_ssh = PortResult {
        port: 2222,
        state: PortState::Open,
        service_hint: refine_service_from_banner(2222, Some("SSH-2.0-OpenSSH_9.6")),
        banner: Some("SSH-2.0-OpenSSH_9.6".to_string()),
        latency_us: 200,
    };
    assert_eq!(classify_service_exposure(&moved_ssh), ("THẤP", false));
    assert_eq!(
        detect_nonstandard_port(&moved_ssh).as_deref(),
        Some("Phát hiện SSH chạy lệch cổng chuẩn tại 2222/TCP")
    );

    let closed_mysql = PortResult {
        port: 3306,
        state: PortState::Closed,
        service_hint: guess_service_name(3306),
        banner: None,
        latency_us: 50,
    };
    assert_eq!(
        classify_service_exposure(&closed_mysql),
        ("KHÔNG PHƠI BÀY", false)
    );
}
```
</details>

<details>
<summary><b>Bài tập 2 — Gợi ý</b></summary>

Để rút cổng dưới khóa `Mutex` nhưng dò cổng ngoài khóa, hãy bọc lời gọi `guard.recv()` trong một khối `{ let guard = job_rx.lock().unwrap(); guard.recv() }` để `MutexGuard` tự động `drop` ngay khi gán vào biến `port`. Đừng quên gọi `drop(job_tx)` trước khi tạo các luồng và `drop(result_tx)` trước khi duyệt `result_rx`.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
use std::net::{IpAddr, TcpListener};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

/// Quét cổng bằng mô hình nhóm luồng cổ điển `thread::spawn` + `Arc<Mutex<Receiver<u16>>>`.
pub fn scan_with_mutex_queue(
    ip: IpAddr,
    ports: &[u16],
    timeout: Duration,
    workers: usize,
) -> Vec<PortResult> {
    if ports.is_empty() {
        return Vec::new();
    }

    let (job_tx, job_rx) = channel::<u16>();
    for &p in ports {
        let _ = job_tx.send(p);
    }
    drop(job_tx); // Đóng đầu gửi: khi hết việc `recv()` sẽ trả về `Err` để công nhân dừng.

    let job_rx: Arc<Mutex<Receiver<u16>>> = Arc::new(Mutex::new(job_rx));
    let (result_tx, result_rx) = channel::<PortResult>();
    let worker_count = workers.clamp(1, ports.len().min(MAX_WORKERS_CAP));

    let mut handles = Vec::with_capacity(worker_count);
    for _ in 0..worker_count {
        let rx_shared = Arc::clone(&job_rx);
        let res_tx = result_tx.clone();
        handles.push(thread::spawn(move || {
            loop {
                // Giữ khóa CHỈ đủ để lấy 1 số cổng, thả khóa ngay trước khi gọi mạng!
                let next_port = {
                    let guard = rx_shared.lock().unwrap_or_else(|e| e.into_inner());
                    guard.recv()
                };

                match next_port {
                    Ok(port) => {
                        let res = probe_tcp_connect(ip, port, timeout, BannerMode::Disabled);
                        if res.state == PortState::Open {
                            let _ = res_tx.send(res);
                        }
                    }
                    Err(_) => break,
                }
            }
        }));
    }

    drop(result_tx); // Hủy bản sao gốc để `result_rx` kết thúc sau khi các luồng xong.
    for h in handles {
        let _ = h.join();
    }

    let mut open_ports: Vec<PortResult> = result_rx.into_iter().collect();
    open_ports.sort_by_key(|r| r.port);
    open_ports
}

#[test]
fn mutex_queue_worker_pool_finds_open_port_and_handles_edge_cases() {
    let ip: IpAddr = "127.0.0.1".parse().unwrap();
    assert!(scan_with_mutex_queue(ip, &[], Duration::from_millis(50), 4).is_empty());

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let open_port = listener.local_addr().unwrap().port();
    let closed_tmp = TcpListener::bind("127.0.0.1:0").unwrap();
    let closed_port = closed_tmp.local_addr().unwrap().port();
    drop(closed_tmp);

    // Kiểm tra ngay cả khi truyền `workers = 0` vẫn tự kẹp thành 1 và không chia cho 0 / không treo.
    let results = scan_with_mutex_queue(
        ip,
        &[closed_port, open_port],
        Duration::from_millis(150),
        0,
    );
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].port, open_port);
}
```
</details>

<details>
<summary><b>Bài tập 3 — Gợi ý</b></summary>

Chú ý thứ tự ưu tiên kiểm tra: đầu tiên xét `if filtered_by_firewall` (tường lửa nuốt gói `SYN` trước khi biết cổng mở hay đóng); tiếp theo xét `if !port_open`; cuối cùng khi cổng mở thì rẽ nhánh dựa trên cờ `stealth_syn` để quyết định gửi gói thứ ba là `TcpFlag::Ack` (kích hoạt `accept()`) hay `TcpFlag::Rst` (xé bỏ nửa vời).
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
/// Cờ điều khiển chính trong quy trình bắt tay/ngắt kết nối của một lần thăm dò TCP.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TcpFlag {
    Syn,
    SynAck,
    Ack,
    Rst,
}

/// Vết gói tin và hệ quả nhật ký ứng dụng cho một lần thăm dò TCP.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandshakeTrace {
    pub state: PortState,
    pub wire_packets: Vec<TcpFlag>,
    pub triggers_app_accept_log: bool,
}

/// Mô phỏng sự khác biệt giữa TCP Connect Scan (`stealth_syn = false`)
/// và SYN Stealth Scan (`stealth_syn = true`) ở mức chuỗi gói tin trên dây.
pub fn simulate_tcp_probe(
    port_open: bool,
    filtered_by_firewall: bool,
    stealth_syn: bool,
) -> HandshakeTrace {
    if filtered_by_firewall {
        return HandshakeTrace {
            state: PortState::Filtered,
            wire_packets: vec![TcpFlag::Syn],
            triggers_app_accept_log: false,
        };
    }

    if !port_open {
        return HandshakeTrace {
            state: PortState::Closed,
            wire_packets: vec![TcpFlag::Syn, TcpFlag::Rst],
            triggers_app_accept_log: false,
        };
    }

    if stealth_syn {
        HandshakeTrace {
            state: PortState::Open,
            wire_packets: vec![TcpFlag::Syn, TcpFlag::SynAck, TcpFlag::Rst],
            triggers_app_accept_log: false,
        }
    } else {
        HandshakeTrace {
            state: PortState::Open,
            wire_packets: vec![TcpFlag::Syn, TcpFlag::SynAck, TcpFlag::Ack],
            triggers_app_accept_log: true,
        }
    }
}

#[test]
fn simulate_tcp_probe_contrasts_connect_scan_against_syn_stealth() {
    let connect_open = simulate_tcp_probe(true, false, false);
    assert_eq!(connect_open.state, PortState::Open);
    assert_eq!(
        connect_open.wire_packets,
        vec![TcpFlag::Syn, TcpFlag::SynAck, TcpFlag::Ack]
    );
    assert!(connect_open.triggers_app_accept_log);

    let stealth_open = simulate_tcp_probe(true, false, true);
    assert_eq!(stealth_open.state, PortState::Open);
    assert_eq!(
        stealth_open.wire_packets,
        vec![TcpFlag::Syn, TcpFlag::SynAck, TcpFlag::Rst]
    );
    assert!(!stealth_open.triggers_app_accept_log);

    let closed = simulate_tcp_probe(false, false, true);
    assert_eq!(closed.state, PortState::Closed);
    assert_eq!(closed.wire_packets, vec![TcpFlag::Syn, TcpFlag::Rst]);
    assert!(!closed.triggers_app_accept_log);

    let filtered = simulate_tcp_probe(true, true, false);
    assert_eq!(filtered.state, PortState::Filtered);
    assert_eq!(filtered.wire_packets, vec![TcpFlag::Syn]);
    assert!(!filtered.triggers_app_accept_log);
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Remzi H. Arpaci-Dusseau & Andrea C. Arpaci-Dusseau — *Operating Systems: Three Easy Pieces (OSTEP)*: Ch. 13–23 (Virtual Memory & Address Spaces).
2. The Rustonomicon — *Meet Safe and Unsafe Rust & Foreign Function Interface (FFI)* (<https://doc.rust-lang.org/nomicon/>).
3. Aleph One (Elias Levy) — *Smashing The Stack For Fun And Profit* (Phrack 49, 1996) & Adam Shostack — *Threat Modeling: Designing for Security* (Wiley, 2014).
