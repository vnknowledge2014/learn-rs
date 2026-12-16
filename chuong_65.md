# Chương 65: Mạng máy tính & Giao thức — Từ Bit Trên Dây Tới HTTP (Computer Networking & Protocols)

## Giới thiệu & Mục tiêu học tập

Trong sản xuất phần mềm hiện đại, hầu hết các ứng dụng đều nói chuyện qua mạng mỗi mili-giây: trình duyệt tải trang web, dịch vụ backend truy vấn cơ sở dữ liệu, bộ cân bằng tải chuyển tiếp yêu cầu, và hàng loạt cụm máy chủ trao đổi thông điệp đồng thuận. Thế nhưng nhiều lập trình viên vẫn coi mạng như một đường ống thần kỳ: gọi `TcpStream::connect`, ghi vài byte vào socket rồi mặc định tin rằng dữ liệu sẽ tới nơi nguyên vẹn, nhanh chóng và theo đúng thứ tự. Khi hệ thống bỗng dưng treo cứng 40 mili-giây ở mọi yêu cầu nhỏ, cạn kiệt cổng kết nối sau vài phút chạy tải cao, hoặc bị rớt lưu lượng vì một dòng định tuyến lạ, góc nhìn "hộp đen" đó lập tức sụp đổ. Chương 40 đã dạy bạn viết [công cụ quét cổng đa luồng](./chuong_40.md), Chương 41 đã trình bày [phân tích gói tin không sao chép](./chuong_41.md), và Chương 49 giải phẫu [vòng lặp sự kiện bất đồng bộ](./chuong_49.md). Chương 65 đi xuống tận gốc rễ bên dưới tất cả những công cụ đó: giải mã chính xác cách mạng máy tính biến từng bit điện tử trên dây dẫn thành một phiên giao tiếp **HTTP/1.1** tin cậy giữa hai tiến trình không hề tin tưởng lẫn nhau.

Để thấy kiến thức tầng thấp quyết định trực tiếp độ ổn định của hệ thống backend như thế nào, hãy quan sát bốn sự cố sản xuất kinh điển mà kỹ sư vận hành và phát triển hệ thống thường xuyên đối mặt:

1. **Chi phí bao bì 93% và Cú treo 40–200 mili-giây do Tương tác Nagle + Delayed ACK**: Gửi vỏn vẹn 5 byte `"hello"` qua một dòng yêu cầu HTTP tối giản trên TCP/IPv4/Ethernet tiêu tốn tới **77 byte** trên dây dẫn (72 byte phần đầu bao bì cộng 5 byte tải trọng, tức 93% băng thông chỉ để chở địa chỉ và điều khiển). Tệ hơn nhiều, nếu một dịch vụ Rust gọi `stream.write_all(http_headers)` rồi ngay lập tức gọi thêm `stream.write_all(small_body)` cho một gói dữ liệu nhỏ hơn kích thước phân đoạn tối đa (*Maximum Segment Size — MSS*), thuật toán gom gói **Nagle** ở máy gửi và cơ chế trì hoãn biên nhận **Delayed ACK** ở máy nhận sẽ khóa chặt nhau: máy gửi đợi ACK của mảnh thứ nhất mới chịu gửi mảnh thứ hai, còn máy nhận lại nín thở chờ dữ liệu phản hồi hoặc mảnh thứ hai tới trước khi gửi ACK! Hệ quả là mỗi cuộc gọi RPC nhỏ đều bị khựng đúng 40 mili-giây trên Linux (hoặc 200 mili-giây trên Windows/BSD), tụt thông lượng tối đa xuống chỉ còn 25 yêu cầu mỗi giây dù CPU gần như nhàn rỗi.
2. **Bão `TIME_WAIT` và Cạn kiệt Cổng Tạm thời (*Ephemeral Port Exhaustion*)**: Một cổng thanh toán nội bộ mở kết nối TCP mới cho mỗi lần gọi HTTP mà không bật giữ kết nối bền vững (`Connection: keep-alive`). Khi lưu lượng tăng lên 600 yêu cầu mỗi giây, phía máy khách liên tục là bên chủ động đóng kết nối và đưa hàng loạt ổ cắm vào trạng thái `TIME_WAIT` kéo dài cố định 60 giây trên Linux (khoảng `2 × MSL`). Chỉ sau chưa đầy 50 giây, toàn bộ khoảng cổng tạm thời mặc định (`32768–60999`, tức 28.232 cổng) bị chiếm kín hoàn toàn, khiến mọi lệnh gọi `connect()` tiếp theo thất bại hàng loạt với mã lỗi hệ điều hành `EADDRNOTAVAIL`.
3. **Chiếm đoạt Định tuyến theo Tiền tố Dài nhất & Sụp đổ Tắc nghẽn Khi Thiếu AIMD**: Trên mạng xương sống Internet, bộ định tuyến không chọn tuyến đường có ít trạm trung gian nhất hay cấu hình mới nhất; nó luôn áp dụng quy tắc **khớp tiền tố dài nhất (*Longest Prefix Match*)**. Một sai sót cấu hình quảng bá dải `/24` cụ thể hơn dải `/16` hợp lệ của tổ chức sẽ hút toàn bộ lưu lượng toàn cầu đi chệch hướng ngay lập tức. Đồng thời, nếu các máy gửi trên đường truyền dùng chung đều tăng tốc theo cấp số nhân khi thành công và giảm theo tỉ lệ khi nghẽn (*MIMD*), lưu lượng bất bình đẳng ban đầu sẽ vĩnh viễn không bao giờ san bằng; chỉ nhờ quy luật bất đối xứng **tăng cộng, giảm nhân (*AIMD*)** của TCP, hàng tỉ luồng dữ liệu độc lập mới tự động hội tụ về chia sẻ công bằng mà không cần bất kỳ trọng tài trung tâm nào.
4. **Điểm mù Hoán vị của Tổng kiểm tra Internet & Vòng lặp Phân giải DNS**: Tổng kiểm tra 16-bit cộng bù-1 (*RFC 1071 Internet Checksum*) được thiết kế từ năm 1981 để tính siêu nhanh bằng vài lệnh cộng thanh ghi, nhưng phép cộng vốn có tính giao hoán: hoán đổi vị trí hai từ 16-bit cạnh nhau cho ra giá trị checksum giống hệt nhau! Nếu không có **CRC-32 FCS** ở tầng Ethernet hoặc hàm băm mật mã ở tầng ứng dụng, lỗi tráo đổi từ 16-bit có thể lọt qua tầng IP/TCP một cách thầm lặng. Ở tầng tên miền, một cặp bản ghi `CNAME` trỏ vòng tròn (`a.vn -> b.vn -> a.vn`) có thể làm treo bộ phân giải đệ quy nếu thiếu giới hạn bước nhảy và tập theo dõi chu trình.

Kế thừa mô hình bộ nhớ Ngăn xếp vs Vùng nhớ tự do từ [Chương 05](./chuong_05.md), quy tắc sở hữu và di chuyển ở [Chương 06](./chuong_06.md), cơ chế vay mượn và vòng đời không từ vựng (*NLL*) ở [Chương 07](./chuong_07.md)–[Chương 08](./chuong_08.md), tính vét cạn của `enum` và xử lý lỗi tường minh ở [Chương 10](./chuong_10.md)–[Chương 11](./chuong_11.md), nguyên tắc *"Parse, don't validate"* tại [Chương 20](./chuong_20.md), con trỏ béo lát cắt `&[u8]` ở [Chương 26](./chuong_26.md), và nền tảng hệ điều hành từ [Chương 64](./chuong_64.md), chương này dẫn dắt bạn tự tay xây dựng trọn vẹn ngăn xếp mô phỏng giao thức **8 mô-đun** bằng **Rust 2024 thuần `std` (`#![forbid(unsafe_code)]`, `0` phụ thuộc ngoài, tất định ngoại tuyến)** trong crate `code/ch65/src/main.rs`. Kiến trúc này kết nối trực tiếp tới tầng giao vận bất đồng bộ ở [Chương 49](./chuong_49.md), dịch vụ REST/gRPC ở [Chương 51](./chuong_51.md), đường ống Redis ở [Chương 52](./chuong_52.md), mạng chia cắt trong hệ đồng thuận ở [Chương 53](./chuong_53.md), áp lực ngược mở rộng ngang ở [Chương 59](./chuong_59.md), backend Axum ở [Chương 61](./chuong_61.md), mạng ngang hàng ở [Chương 71](./chuong_71.md), bộ công cụ thâm nhập mạng ở [Chương 99](./chuong_99.md) và an ninh không dây ở [Chương 106](./chuong_106.md). Mọi thuật ngữ Việt–Anh trong bài được thống nhất theo [Bảng thuật ngữ](./GLOSSARY.md).

Mục tiêu học tập của chương này:
- Giải thích mô hình phân tầng, chi phí đóng gói 77 byte và bóc tách khung dây không sao chép.
- Thiết kế máy trạng thái TCP 11 trạng thái và phòng tránh bẫy nghẽn Nagle kết hợp Delayed ACK.
- Chứng minh hội tụ công bằng AIMD, phân biệt Fast Recovery với Timeout trong điều khiển tắc nghẽn.
- So sánh tổng kiểm tra bù-1 RFC 1071 với CRC-32 IEEE và pseudo-header bảo vệ đầu gói TCP.
- Tính toán dải mạng CIDR, trường hợp biên RFC 3021 và định tuyến khớp tiền tố dài nhất.
- Cài đặt phân giải DNS chống vòng lặp CNAME, khung HTTP/1.1 và cửa sổ trượt Go-Back-N.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Trước khi đọc từng bit cờ trong phần đầu TCP hay tính đa thức CRC-32 ở tầng liên kết, hãy neo chặt toàn bộ kiến trúc mạng máy tính qua bốn hình ảnh quen thuộc ngoài đời thực dưới đây:

```text
┌──────────────────────────────────────────────────────────────────────────────────────────┐
│        HÌNH TƯỢNG HÓA: CHUỖI BƯU CHÍNH · CUỘC GỌI NHIỄU · CAO TỐC KHÔNG ĐÈN ĐỎ           │
├──────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                          │
│  [1] ĐÓNG GÓI PHÂN TẦNG = GỬI MỘT LÁ THƯ QUA BƯU CHÍNH QUỐC TẾ                           │
│      • L7 Ứng dụng : Nội dung thư ("POST /api/orders") — chỉ người viết & người đọc hiểu │
│      • L4 Giao vận : Phong bì ghi "từ phòng 51515, gửi phòng 80" (Port + Số thứ tự TCP)  │
│      • L3 Mạng     : Địa chỉ tòa nhà "gửi 203.0.113.7" (IP) — giữ nguyên suốt hành trình │
│      • L2 Liên kết : Túi niêm phong của xe tải chặng này (MAC + CRC-32 FCS)              │
│                      Qua mỗi trạm trung chuyển (router), bóc túi cũ, đóng túi MAC mới!   │
│      • L1 Vật lý   : Bánh xe lăn trên đường / xung điện áp & ánh sáng trên sợi quang     │
│                                                                                          │
│  [2] BẮT TAY BA BƯỚC & BẪY NAGLE = HAI NGƯỜI GỌI ĐIỆN QUA ĐƯỜNG DÂY RÈ                   │
│      • An  : "Alô, tôi bắt đầu đếm từ số 1000, nghe rõ không?"     ──► SYN               │
│      • Bình: "Nghe rõ 1000! Còn tôi đếm từ 5000, bạn nghe không?"  ──► SYN + ACK         │
│      • An  : "Nghe rõ 5000 luôn!"                                  ──► ACK               │
│      Hai lượt là CHƯA ĐỦ vì Bình không biết An có nghe được số 5000 hay không.           │
│      Còn bẫy Nagle + Delayed ACK: An nói nửa câu rồi nín thở đợi Bình xác nhận mới nói   │
│      nốt; Bình lại nín thở chờ An nói hết câu mới xác nhận -> cả hai im lặng 40 ms!      │
│                                                                                          │
│  [3] ĐIỀU KHIỂN TẮC NGHẼN AIMD = CHIA LẠI LÀN XE KHÔNG CẦN CẢNH SÁT GIAO THÔNG           │
│      • Chưa biết đường rộng hẹp: tăng gấp đôi tốc độ mỗi lượt an toàn (Slow Start)       │
│      • Qua ngưỡng: nhích thêm từng +1 xe mỗi lượt (Additive Increase)                    │
│      • Có 3 xe báo tắc nhẹ phía trước: giảm ngay một nửa tốc độ (Fast Recovery)          │
│      • Mất liên lạc hoàn toàn: phanh gấp về 1 xe, dò lại từ đầu (Timeout)                │
│                                                                                          │
│  [4] KHỚP TIỀN TỐ DÀI NHẤT = PHÂN LOẠI THƯ TỪ QUỐC GIA TỚI ĐÚNG SỐ NHÀ                   │
│      • "Việt Nam" (/0 mặc định) < "TP.HCM" (/8) < "Quận 1" (/16) < "Nguyễn Huệ" (/24)    │
│      • Bưu tá luôn tra từ địa danh CHI TIẾT NHẤT trước khi dùng hòm thư tổng quát.       │
└──────────────────────────────────────────────────────────────────────────────────────────┘
```

Tại sao một hệ thống phức tạp như Internet với hàng chục tỉ thiết bị chạy hàng nghìn loại phần cứng khác nhau lại chọn kiến trúc **phân tầng có chi phí bao bì lớn** thay vì gộp tất cả vào một định dạng gói tin duy nhất? Câu trả lời nằm ở **tính mô-đun thay thế độc lập**:

- **Mỗi tầng chỉ ký hợp đồng với tầng sát trên và sát dưới, nhưng về mặt logic lại chỉ nói chuyện với tầng đồng cấp ở đầu kia**: Trình duyệt web (L7) tạo yêu cầu HTTP mà hoàn toàn không cần biết gói tin sắp đi qua cáp đồng Ethernet 1 Gbps, cáp quang xuyên đại dương hay sóng Wi-Fi 6 ở tầng vật lý (L1). Khi bạn chuyển laptop từ Wi-Fi sang mạng 4G, địa chỉ MAC ở L2 đổi hoàn toàn, thậm chí IP ở L3 có thể đổi, nhưng hợp đồng tầng giao vận (L4) và tầng ứng dụng (L7) hoàn toàn không phải viết lại một dòng mã nào.
- **Chi phí 77 byte bao bì cho 5 byte dữ liệu là cái giá chủ động trả để mua khả năng mở rộng toàn cầu**: Chiếc phong bì và túi bưu chính luôn nặng hơn tờ giấy note bên trong nếu bạn gửi từng chữ một. Ngay khi ứng dụng gom đủ một phân đoạn hợp lý (ví dụ 1.400 byte tải trọng cho 72 byte bao bì), chi phí phần đầu lập tức rớt từ 93% xuống chỉ còn **dưới 5%**.
- **Giao thức mạng thực chất là hợp đồng phòng thủ giữa hai cỗ máy không tin nhau**: Trên dây dẫn vật lý không hề có khái niệm "kết nối" hay "tệp tin" — chỉ có những chuỗi bit rời rạc có thể bị rớt, bị đảo thứ tự, bị nhân đôi hoặc bị nhiễu điện từ lật bit bất cứ lúc nào. Toàn bộ bộ máy tổng kiểm tra, máy trạng thái TCP, cửa sổ trượt và điều khiển tắc nghẽn đều nhằm biến một kênh truyền vật lý bất toàn thành một đường ống byte tin cậy và công bằng.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Đóng gói Phân tầng, Thứ tự Byte Mạng & Bóc tách Không sao chép (`[R W O]`)

Khi một ứng dụng gửi một thông điệp HTTP/1.1 xuống mạng, dữ liệu đi theo chiều từ trên xuống dưới qua năm tầng thực dụng của bộ giao thức Internet. Ở mỗi bước đi xuống, tầng thấp hơn coi toàn bộ phần đầu (*header*) và tải trọng (*payload*) của tầng trên như một khối byte mờ đục, rồi dán thêm phần đầu của riêng mình vào phía trước (và ở tầng liên kết Ethernet còn gắn thêm phần đuôi kiểm tra lỗi *Frame Check Sequence — FCS* ở phía sau):

```text
ĐÓNG GÓI TRÊN DÂY (WIRE ENCAPSULATION) & BÓC TÁCH ZERO-COPY TRONG `ch65::wire`
───────────────────────────────────────────────────────────────────────────────────────────────

  CHIỀU GỬI (Move `Packet::wrap` / `encapsulate_wire` — Tổng đóng gói từ L7 xuống L2):
  ┌──────────┬──────────────┬─────────────┬─────────────┬─────────────────────┬──────────┬──────┐
  │ L1 Pream │ L2 Ethernet  │ L3 IPv4 Hdr │ L4 TCP Hdr  │ L7 HTTP/1.1 Payload │ Pad ≥46B │ FCS  │
  │ (8B NIC) │ (14B MAC+ET) │ (20B IHL=5) │ (20B DO=5)  │ (N bytes UTF-8)     │ (0..n B) │ (4B) │
  └──────────┴──────────────┴─────────────┴─────────────┴─────────────────────┴──────────┴──────┘
  Offset trong `frame: Vec<u8>`:
  [0..14)      [14..34)       [34..54)      [54..54+N)    [54+N..60)           [60..64)

  CHIỀU NHẬN KHÔNG SAO CHÉP (`decapsulate_wire(&frame)` — 0 byte cấp phát thêm trên Heap!):
  frame: Vec<u8>  ──►  eth: EthernetFrame<'a>  ──► ip: Ipv4Header (Copy) + slice &'a [u8]
                       ├─ dst/src MAC, ethertype     └─ Cắt ĐÚNG `total_len` (vứt bỏ Pad!)
                       └─ payload: &'a [u8] ─────────► tcp: TcpHeader (Copy) + app_payload: &'a [u8]

  VẾT QUYỀN AQUASCOPE (`R W O`) TRÊN VÙNG ĐỆM `frame`:
  1. let mut frame = encapsulate_wire(...)?;    │ frame: [R W O] (Sở hữu độc quyền toàn khung)
  2. let dec = decapsulate_wire(&frame)?;       │ frame: [R - -] (Khóa mượn `'a` đọc-only!)
     // Trong lúc `dec.app_payload` còn sống:   │
     //   frame[20] ^= 0x01;                    │ [X] LỖI E0502 (Cấm sửa đệm đang giải mã!)
     //   drop(frame);                          │ [X] LỖI E0505 (Cấm hủy đệm khi view còn dùng!)
  3. HttpRequest::parse(dec.app_payload)?;      │ NLL kết thúc `'a` -> frame: [R W O] mở khóa!
```

Ba chi tiết phần cứng và an ninh ở lớp byte trên dây dẫn mà mọi lập trình viên hệ thống phải khắc cốt ghi tâm:

1. **Quy ước Thứ tự Byte Mạng (*Network Byte Order — Big-Endian*)**: Trên kiến trúc CPU x86-64 và ARM64 hiện đại, các số nguyên nhiều byte được lưu trong RAM theo thứ tự byte nhỏ trước (*Little-Endian* — byte thấp nằm ở địa chỉ thấp). Ngược lại, mọi tiêu đề IPv4, TCP, UDP và DNS trên dây mạng đều bắt buộc mã hóa theo chuẩn **Big-Endian** (byte cao nhất đứng đầu, RFC 1700), dùng `to_be_bytes()` khi ghi và `from_be_bytes()` khi đọc. Duy nhất trường **Ethernet FCS 32-bit** được phần cứng Ethernet đẩy ra dây theo thứ tự bit thấp trước từng octet nên tương ứng với biểu diễn `to_le_bytes()` / `from_le_bytes()` khi kiểm chứng CRC-32 đối chiếu với thẻ mạng vật lý. Nếu nhầm lẫn giữa hai thứ tự byte này, số cổng `80` (`0x0050`) sẽ biến thành cổng `20480` (`0x5000`), còn độ dài gói IPv4 `60` byte sẽ biến thành `15.360` byte.
2. **Phần đệm Tối thiểu 64 byte của Ethernet & Bẫy Cắt sai Tải trọng (Tấn công *Insertion/Evasion*)**: Để cơ chế phát hiện xung đột CSMA/CD trên cáp đồng Ethernet cổ điển có đủ thời gian cho tín hiệu dội ngược về đầu phát, chuẩn IEEE 802.3 quy định mọi khung Ethernet hợp lệ phải dài ít nhất **64 byte** (14 byte phần đầu + tối thiểu 46 byte tải trọng + 4 byte CRC-32 FCS). Nếu một gói IPv4 + TCP chỉ mang 2 byte tải trọng HTTP (tổng cộng 42 byte), tầng L2 bắt buộc chèn thêm 4 byte `0x00` ở cuối khung để đạt 46 byte. Khi giải mã lên tầng L3, hàm `Ipv4Header::parse` **không bao giờ được phép lấy phần dư tới cuối khung Ethernet làm tải trọng IP**, mà bắt buộc phải đọc trường `total_len` của IPv4 (đã kiểm chứng lớn hơn hoặc bằng `ihl * 4` và nhỏ hơn hoặc bằng độ dài bộ đệm nhận) để cắt chính xác `&bytes[header_len..total_len]`. Như đã cảnh báo ở [Chương 41](./chuong_41.md), nếu tầng giao vận đọc luôn cả những byte đệm thừa đó, tổng kiểm tra giả đầu TCP (*pseudo-header checksum*) sẽ hỏng ngay lập tức hoặc kẻ tấn công có thể tuồn lậu dữ liệu qua mắt tường lửa.
3. **Đánh đổi giữa Move Semantics (`Packet::wrap`) và Zero-Copy Borrowing (`decapsulate_wire`)**: Khi dựng gói ở chiều gửi, mô hình dạy học `Packet::wrap(self, ...)` nhận quyền sở hữu `self` theo giá trị (tiêu thụ gói tầng trên, nối phần đầu và phần thân thành vector mới để đảm bảo tầng trên không bị chỉnh sửa sau khi đã đóng gói xuống tầng dưới — tránh lỗi cố ý đụng chạm sau di chuyển dẫn tới `E0382`). Ngược lại, ở chiều nhận tốc độ cao trong `decapsulate_wire(&frame)`, các cấu trúc `EthernetFrame<'a>` và `DecapsulatedWire<'a>` chỉ giữ các lát cắt mượn `&'a [u8]` (mỗi lát cắt chỉ tốn 2 từ máy trên Ngăn xếp: con trỏ + độ dài) trỏ thẳng vào bộ đệm nhận gốc. Trình kiểm tra mượn (*Borrow Checker*) bảo đảm bộ đệm gốc bị khóa ở trạng thái chỉ đọc `[R - -]` cho đến khi câu lệnh cuối cùng dùng `app_payload` kết thúc theo quy tắc Vòng đời Không Từ vựng (*NLL*), đạt chi phí cấp phát bộ nhớ trên Heap bằng **0 byte**.

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Hãy trả lời ba câu hỏi kỹ thuật sau về đóng gói và bóc tách khung dây trong `ch65::wire`:

1. Với cùng kích thước khung đầu HTTP tối thiểu 18 byte (`GET / HTTP/1.1\r\n\r\n`), TCP 20 byte, IPv4 20 byte và Ethernet 14 byte, tại sao gửi `"hello"` (5 byte) có chi phí bao bì lên tới 93%, trong khi gửi tải trọng 1.400 byte lại giảm chi phí bao bì xuống dưới 5%?
2. Trong hàm `Ipv4Header::parse(bytes: &[u8])`, điều gì xảy ra về mặt an ninh nếu kẻ tấn công tạo một gói tin giả mạo trường `IHL = 2` (8 byte) trong khi kích thước phần đầu IPv4 chuẩn tối thiểu phải là `IHL = 5` (20 byte)?
3. Tại sao `EthernetFrame<'a>` mang tham số vòng đời `'a` còn `Ipv4Header` và `TcpHeader` lại triển khai `Copy` và không cần `'a`?

- **Phân tích**:
  1. Kích thước phần đầu cố định của 4 lớp là $18 + 20 + 20 + 14 = 72$ byte, không phụ thuộc độ dài tải trọng. Với 5 byte tải trọng, tổng khung là 77 byte, tỉ lệ bao bì là $72 / 77 \approx 93{,}5\%$ (phép chia nguyên cho `93%`). Với 1.400 byte tải trọng, tổng khung là 1.472 byte, tỉ lệ bao bì chỉ còn $72 / 1472 \approx 4{,}89\%$ (chia nguyên cho `4%`). Đây là lý do vật lý buộc hệ thống thực tế phải gom lô (*batching/pipelining*) hoặc dùng khung dài thay vì bắn từng byte lẻ.
  2. Vì `header_len = ihl_words * 4`, nếu `IHL = 2` thì `header_len = 8`. Một bộ phân tích ngây thơ không kiểm tra `ihl_words >= 5` sẽ cắt `bytes[8..total_len]` làm tải trọng IPv4 — tức biến chính các trường `TTL`, `Protocol`, `Checksum`, địa chỉ IP nguồn và IP đích (byte 8..20) thành dữ liệu cho tầng TCP/ứng dụng, hoặc gây hoảng loạn *out-of-bounds* khi đọc `bytes[12..16]`! Do đó `Ipv4Header::parse` bắt buộc từ chối mọi `ihl_words < 5` bằng `NetError::InvalidField`.
  3. `Ipv4Header` (20 byte) và `TcpHeader` (20 byte) chỉ chứa các số nguyên cố định (`u8`, `u16`, `u32`, `[u8; 4]`) có kích thước xác định lúc biên dịch nên sao chép thẳng trên thanh ghi/Ngăn xếp với chi phí cực rẻ qua `Copy`. Ngược lại, `EthernetFrame<'a>` và `DecapsulatedWire<'a>` nắm giữ lát cắt kích thước động `payload: &'a [u8]` và `app_payload: &'a [u8]` mượn trực tiếp từ vùng đệm mạng gốc, nên bắt buộc phải gắn vòng đời `'a` để trình biên dịch khóa vùng đệm gốc không bị hủy hay ghi đè khi ta đang đọc tải trọng.
</details>

---

### 2. Máy Trạng thái TCP (RFC 9293), `TIME_WAIT` & Bẫy Nghẽn Nagle + Delayed ACK

Giao thức IP ở tầng Mạng chỉ cam kết **gửi cố gắng nhất (*Best-Effort*)**: gói tin có thể biến mất ở bộ định tuyến quá tải, đi vòng đường khác để tới sau gói xuất phát muộn hơn, hoặc bị nhân bản hai lần. Tầng Giao vận **TCP (*Transmission Control Protocol*, chuẩn hóa mới nhất tại RFC 9293 thay thế RFC 793)** dựng lên một **máy trạng thái hữu hạn 11 trạng thái** để cung cấp hai kênh byte song công, có thứ tự, tin cậy và đóng mở sạch sẽ giữa hai tiến trình.

```text
MÁY TRẠNG THÁI HỮU HẠN TCP 11 TRẠNG THÁI (RFC 793 / RFC 9293 — `ch65::tcp`)
───────────────────────────────────────────────────────────────────────────────────────────────

                              ┌──────────────┐
                ┌────────────►│    CLOSED    │◄───────────────────────────┐
                │             └──┬────────┬──┘                            │
        Timeout │  ActiveOpen    │        │ PassiveOpen                   │ RecvAck
        (2×MSL) │  (gửi SYN)     ▼        ▼ (listen)                      │ (đóng thụ động)
                │        ┌──────────┐  ┌──────────┐                       │
                │        │ SYN_SENT │  │  LISTEN  │                       │
                │        └────┬─────┘  └────┬─────┘                       │
                │    RecvSyn  │  RecvSynAck │ RecvSyn                     │
                │ (mở đồng    │  (gửi ACK)  │ (gửi SYN+ACK)               │
                │  thời)      ▼             ▼                             │
                │        ┌────────────────────────┐                  ┌──────────┐
                │        │      SYN_RECEIVED      │                  │ LAST_ACK │
                │        └───────────┬────────────┘                  └────▲─────┘
                │                    │ RecvAck                            │ AppClose
                │                    ▼                                    │ (gửi FIN)
                │        ┌────────────────────────┐     RecvFin      ┌────┴───────┐
                │        │      ESTABLISHED       ├─────────────────►│ CLOSE_WAIT │
                │        └───────────┬────────────┘    (gửi ACK)     └────────────┘
                │                    │ AppClose
                │                    │ (gửi FIN — bên đóng chủ động)
                │                    ▼
                │        ┌────────────────────────┐     RecvFin
                │        │       FIN_WAIT_1       ├──────────────────┐
                │        └───────────┬────────────┘   (đóng đồng     │
                │            RecvAck │                 thời: gửi ACK) ▼
                │                    ▼                         ┌───────────┐
                │        ┌────────────────────────┐            │  CLOSING  │
                │        │       FIN_WAIT_2       │            └─────┬─────┘
                │        └───────────┬────────────┘                  │ RecvAck
                │            RecvFin │                               │
                │          (gửi ACK) ▼                               │
                │        ┌────────────────────────┐                  │
                └────────┤       TIME_WAIT        │◄─────────────────┘
                         └────────────────────────┘

  TƯƠNG TÁC NAGLE + DELAYED ACK (TẠO KHOẢNG KẸT 40–200 MS TRÊN ĐƯỜNG TRUYỀN NHANH):
  Client (Nagle = ON)                                 Server (Delayed ACK = 40 ms)
     │──── write #1 (18B header < MSS) ──────────────────►│ Nhận 18B, chưa có dữ liệu trả lời
     │                                                    │ -> Giữ ACK lại chờ tối đa 40 ms!
     │  write #2 (5B body < MSS):                         │
     │  [BỊ NAGLE CHẶN!] Vì vẫn còn 18B chưa được ACK!    │
     │  ... Hai bên đứng nhìn nhau hết 40 ms ...          │
     │◄─── Hết giờ 40 ms, buộc gửi ACK trễ ───────────────┤
     │──── Gửi nốt 5B body ──────────────────────────────►│ Toàn bộ request mới hoàn tất!
```

Bốn chân lý vận hành ẩn sau sơ đồ trên giải thích mọi hiện tượng kỳ lạ khi lập trình mạng bằng `std::net`:

1. **Vì sao phải Bắt tay Ba bước mà không thể Hai bước?** Giả sử A chỉ gửi `SYN(seq=x)` và B trả lời `SYN+ACK(seq=y, ack=x+1)` rồi coi như xong kết nối. Lúc đó A biết B nghe thấy mình, nhưng **B hoàn toàn không biết** gói `SYN(seq=y)` của mình có tới được tay A hay đã rớt giữa đường — cũng như không thể phân biệt một gói `SYN` trễ bị kẹt ở bộ định tuyến từ kết nối cũ với một yêu cầu mở kết nối mới! Lượt thứ ba (`ACK(ack=y+1)`) là số lượt **tối thiểu về mặt lý thuyết** để cả hai phía đồng thời xác nhận số thứ tự khởi tạo (*ISN*) hai chiều thông suốt.
2. **Tại sao Đóng Kết nối Phải Đi Qua `TIME_WAIT` (2×MSL) và Chỉ Bên Đóng Chủ động Mới Đứng Chờ?** Trong sơ đồ 11 trạng thái, khi một kết nối ở `ESTABLISHED`, bên nào gọi `close()` trước (gửi `FIN` trước) là bên **đóng chủ động**: nó đi theo nhánh `FIN_WAIT_1 -> FIN_WAIT_2 -> TIME_WAIT` (hoặc qua `CLOSING` nếu cả hai bên rút máy cùng một lúc). Bên nhận `FIN` trước là bên **đóng thụ động**: nó chỉ qua `CLOSE_WAIT -> LAST_ACK -> CLOSED` và giải phóng cổng ngay lập tức. Tại sao bên đóng chủ động lại phải đứng gác ở `TIME_WAIT` suốt hai lần thời gian sống tối đa của một phân đoạn (*2 × Maximum Segment Lifetime — 2×MSL*, Linux ấn định cứng 60 giây)? Có hai lý do sống còn:
   - *Bảo vệ tính toàn vẹn cho gói cuối*: Nếu gói `ACK` cuối cùng trả lời `FIN` của đối phương bị rớt trên đường truyền, đối phương sẽ bị kẹt mãi ở `LAST_ACK` và gửi lại `FIN`. Nhờ vẫn còn sống trong `TIME_WAIT`, phía đóng chủ động nhận được `FIN` truyền lại đó và gửi lại `ACK` tử tế thay vì ném về gói `RST` vô lễ.
   - *Để mọi gói tin lạc đường của kết nối cũ chết hẳn trước khi tái sinh bộ tứ IP/Port*: Nếu kết nối đóng về `CLOSED` ngay lập tức và bạn mở ngay một kết nối mới trên cùng cặp `(src_ip, src_port, dst_ip, dst_port)`, một phân đoạn cũ đi đường vòng về muộn có số thứ tự lọt đúng cửa sổ nhận sẽ bị nuốt nhầm vào luồng dữ liệu mới! Ngồi đợi `2×MSL` bảo đảm mọi gói tin cũ trên mạng đều hết TTL và bị xóa sổ trước khi bộ tứ cổng đó được dùng lại.
   - *Lưu ý về `SO_REUSEADDR` và `std::net::TcpListener`*: Khi khởi động lại máy chủ web, rất nhiều kết nối cũ vừa đóng có thể đang nằm trong `TIME_WAIT` trên cổng 8080. Trên hệ điều hành Unix, `std::net::TcpListener::bind` của thư viện chuẩn Rust mặc định tự bật cờ `SO_REUSEADDR` ở tầng hệ điều hành để máy chủ có thể lắng nghe lại ngay mà không vấp lỗi `Address already in use`, trong khi ở phía máy khách mở hàng chục nghìn kết nối ngắn tới cùng một máy chủ, cách giải quyết đúng đắn không phải là tùy chọn nguy hiểm `SO_LINGER` gửi `RST`, mà là **tái sử dụng kết nối (*HTTP Keep-Alive / Connection Pool*)** để không liên tục đẩy cổng tạm vào `TIME_WAIT`.
3. **Bẫy `CLOSE_WAIT` — Dấu hiệu Chắc chắn của Rò rỉ Socket trong Code Ứng dụng**: Nếu chạy lệnh `ss` hoặc `netstat` trên máy chủ sản xuất mà thấy hàng nghìn socket nằm chình ình ở trạng thái `TIME_WAIT`, đó thường là dấu hiệu bạn thiếu Connection Pool. Ngược lại, nếu thấy hàng nghìn socket kẹt ở **`CLOSE_WAIT`**, lỗi nằm 100% trong mã ứng dụng của bạn: đối tác đã gửi `FIN` đóng kết nối từ lâu, nhân hệ điều hành đã tự gửi `ACK` và chuyển socket sang `CLOSE_WAIT`, nhưng tiến trình của bạn chưa chịu gọi `drop(stream)` (hoặc quên thoát vòng lặp đọc socket) để gửi `FIN` chiều về! Trong Rust, cơ chế **RAII `Drop`** tự động đóng file descriptor ngay khi `TcpStream` rời khỏi tầm vực giúp triệt tiêu tình trạng quên `close(fd)` ở các nhánh lỗi sớm như trong C.
4. **Cơ chế Kẹt Nagle + Delayed ACK và Giải pháp `set_nodelay(true)`**: Thuật toán Nagle (RFC 896) được tạo ra vào năm 1984 để tránh "hội chứng gói tin tí hon" khi gõ phím từ xa qua Telnet (mỗi ký tự 1 byte bọc 40 byte đầu IP+TCP): một bên chỉ được phép giữ **tối đa một** phân đoạn nhỏ chưa được xác nhận (*unacked < MSS*) trên đường truyền. Trong khi đó, Delayed ACK (RFC 1122) cho phép máy nhận trì hoãn việc gửi gói `ACK` trống khoảng 40 ms (Linux) hoặc 200 ms (Windows) với hy vọng gắn ké `ACK` vào gói dữ liệu phản hồi (*piggybacking*). Khi ứng dụng ghi rời hai mảnh nhỏ (`stream.write_all(hdr)` rồi `stream.write_all(body)`) trước khi đầu kia phản hồi, mảnh thứ nhất đang chờ Delayed ACK, còn mảnh thứ hai bị Nagle chặn cứng tại máy khách! Trong Rust thực chiến, mọi giao thức yêu cầu độ trễ thấp (HTTP, gRPC, Redis, trò chơi thời gian thực) đều phải áp dụng một trong hai biện pháp: **gom đủ thông điệp vào một bộ đệm `Vec<u8>` / `BufWriter` rồi `write_all` đúng một lần**, hoặc gọi **`stream.set_nodelay(true)`** để tắt thuật toán Nagle.

---

### 3. Điều khiển Tắc nghẽn TCP Reno & Chứng minh Hội tụ Công bằng AIMD

Một hiểu lầm kinh điển khiến nhiều lập trình viên cấu hình sai máy chủ là đánh đồng **Điều khiển luồng (*Flow Control*)** với **Điều khiển tắc nghẽn (*Congestion Control*)**. Trong phần đầu gói TCP thật có sẵn trường `window` 16-bit (`rwnd` — Receive Window): đó là cách *máy nhận* bảo máy gửi rằng *"bộ đệm RAM ứng dụng của tôi chỉ còn trống X byte, đừng bơm tràn"* ([Chương 59](./chuong_59.md) nối trực tiếp cơ chế áp lực ngược này lên tầng dịch vụ). Tuy nhiên, ngay cả khi máy nhận có hàng gigabyte RAM trống (`rwnd` cực lớn), những bộ định tuyến trung gian trên đường truyền xuyên lục địa vẫn có thể tràn hàng đợi và rớt gói. Để tự bảo vệ mạng lưới chung mà không có bộ điều phối trung tâm, máy gửi TCP tự duy trì một biến nội bộ không nằm trên phần đầu gói tin là **cửa sổ tắc nghẽn (`cwnd` — Congestion Window)** tính theo đơn vị phân đoạn tối đa (*MSS*): tại mọi thời điểm, lượng dữ liệu đang bay chưa có xác nhận không được vượt quá $\min(\text{cwnd}, \text{rwnd})$.

```text
QUỸ ĐẠO `cwnd` TCP RENO & MẶT PHẲNG PHA HỘI TỤ CÔNG BẰNG AIMD vs MIMD
───────────────────────────────────────────────────────────────────────────────────────────────

  [A] QUỸ ĐẠO CỬA SỔ TẮC NGHẼN TCP RENO (`ch65::congestion::CongestionControl`):
   cwnd (MSS)
     ▲
  22 │                       ●  Congestion Avoidance: +1 mỗi RTT (tăng tuyến tính)
  16 │             ●─────────● (ssthresh=16)
     │           ╱ │                       ╲  [3 ACK trùng -> Fast Recovery!]
  11 │         ╱   │                         ●──────●  ssthresh = cwnd/2 = 11
     │       ╱     │                                  ╲  [TIMEOUT! -> Mất sạch ACK]
   4 │     ●  Slow Start: ×2 mỗi RTT                    ╲
   1 │ ●───┘  (Cấp số nhân, DỄ gây hiểu lầm từ tên!)     ●────● (Quay lại Slow Start!)
     └────────────────────────────────────────────────────────────► Thời gian (RTT)

  [B] MẶT PHẲNG PHA HAI LUỒNG CHIA ĐƯỜNG TRUYỀN DUNG LƯỢNG C (`flow_a + flow_b = C`):
     cwnd₂ ▲                                      cwnd₂ ▲
           │ \   Đường công bằng (a = b)                │ \   Đường công bằng (a = b)
           │  \      ● (7.07, 6.95)                     │  \      ● (hội tụ về 45°)
           │   \   ↗  (AIMD: Jain = 0.9999!)            │   \
           │    \↙  (Bắn góc 45° lên + kéo về gốc O)    │    \      ● (14.20, 1.58)
           │   ↗  ● (18, 2) ban đầu                     │     \   ↗↙  (MIMD: tỉ lệ 9:1 GIỮ MÃI!)
           └──────────────► cwnd₁                       └──────────────► cwnd₁
               [AIMD: Công bằng tự nhiên]                   [MIMD: Mạnh mãi mạnh, yếu mãi yếu]
```

Hãy giải phẫu bốn chi tiết cốt lõi làm nên sức sống suốt hơn bốn thập kỷ của thuật toán **AIMD (Additive Increase, Multiplicative Decrease)** do Van Jacobson, Dah-Ming Chiu và Raj Jain đặt nền móng:

1. **Khởi động Chậm (*Slow Start*) — Cái tên gây hiểu lầm nhất lịch sử mạng**: Khi một kết nối TCP mới mở chưa biết băng thông khả dụng của đường truyền là 1 Mbps hay 10 Gbps, máy gửi bắt đầu thận trọng từ một ngưỡng nhỏ (`cwnd = 1` MSS trong mô hình cổ điển, hoặc `IW10` = 10 MSS theo RFC 6928 trên mạng hiện đại). Nhưng trong pha `SlowStart`, mỗi gói nhận được ACK lại làm `cwnd` tăng thêm 1 MSS, dẫn đến **tổng `cwnd` tăng gấp đôi sau mỗi vòng thời gian khứ hồi RTT** ($1 \to 2 \to 4 \to 8 \to 16 \dots$)! Sở dĩ gọi là "chậm" là so với việc ném thẳng toàn bộ cửa sổ nhận 64 KB ngay từ gói đầu tiên. Chế độ cấp số nhân này chỉ dừng lại khi `cwnd` chạm tới ngưỡng **`ssthresh`**, chuyển sang pha **Tránh tắc nghẽn (*Congestion Avoidance*)** nơi `cwnd` chỉ tăng đều đặn `+1` MSS mỗi RTT. Đó là câu trả lời trực tiếp cho việc tải một tệp lớn lúc mới bấm tải hơi chậm một nhịp rồi vọt nhanh dần trước khi giữ tốc độ ổn định.
2. **Phân biệt Mất gói Nhẹ (`3 Duplicate ACKs`) vs Mất gói Nặng (`Timeout`)**: Khi một gói tin giữa luồng bị rớt nhưng các gói phía sau vẫn lọt tới đích, máy nhận sẽ gửi lại liên tiếp các gói ACK mang đúng số thứ tự cũ của chỗ bị hổng. Khi nhận được **3 ACK trùng lặp (*Triple Duplicate ACK*)**, TCP nhận ra một tín hiệu vô cùng giá trị: mạng đang hơi chật nên làm rơi một gói, **nhưng đường truyền vẫn đang lưu thông được các gói phía sau**! Do đó cơ chế **Fast Recovery** chỉ cắt `ssthresh` và `cwnd` xuống một nửa (`(cwnd / 2.0).max(2.0)`) rồi tiếp tục tăng tuyến tính ở pha `CongestionAvoidance` mà không quay về `1`. Ngược lại, nếu bộ đếm hết giờ (*Retransmission Timeout — RTO*) nổ mà không có bất kỳ gói ACK nào quay về, nghĩa là hàng đợi bộ định tuyến có thể đã tắc cứng hoàn toàn: TCP buộc phải hạ `ssthresh = cwnd / 2` và đặt `cwnd` tụt thẳng về **`1.0`**, khởi động chậm lại từ con số 0.
3. **Chứng minh Hình học Tính Công bằng của AIMD vs MIMD**: Xét hai luồng A và B chia sẻ chung một đường cổ chai tổng dung lượng $C = 20$. Ban đầu luồng A chiếm tới `18.0`, luồng B mới vào chỉ có `2.0` (tỉ lệ chênh lệch $9:1$).
   - Với **MIMD** (cùng nhân thêm hệ số $k = 1{,}25$ khi rảnh, nhân $0{,}5$ khi tràn ngưỡng $C$): cả hai đều đi dọc theo tia thẳng xuất phát từ gốc tọa độ $(0, 0)$! Sau khi nhân lên rồi chia đôi vô số vòng, tỉ số `flow_a / flow_b` vẫn khóa chết đúng bằng $9:1$ (`14.20` so với `1.58`, chỉ số công bằng Jain chỉ quanh quẩn `0.61`), nghĩa là kẻ đến trước mãi mãi chèn ép kẻ đến sau.
   - Với **AIMD** (cùng cộng `+1` khi rảnh, cùng nhân `0.5` khi tràn $C$): mỗi bước cộng `+1` cho cả hai sẽ đẩy điểm trạng thái đi song song theo đường chéo $45^\circ$ (tiến gần đường phân giác `a = b` về mặt tỉ lệ!), còn bước cắt giảm một nửa lại giữ nguyên tỉ lệ bằng cách kéo điểm hướng thẳng về gốc $(0, 0)$. Kết hợp hai vectơ khác hướng đó, khoảng cách tuyệt đối $|a - b|$ bị bóp đôi sau mỗi chu kỳ nghẽn! Chỉ sau 40 vòng trong `simulate_aimd_vs_mimd`, cặp `(18.0, 2.0)` tự động hội tụ thành `(7.07, 6.95)` với **chỉ số công bằng Jain $\mathcal{J} = \frac{(\sum x_i)^2}{n \sum x_i^2} = 0{,}9999$** — gần mức hoàn hảo `1.0` mà không hề có máy chủ trọng tài nào điều phối giữa hai luồng.
4. **Giới hạn của Loss-based TCP (Reno/CUBIC) & Bước tiến sang BBR**: Trong các mạng tốc độ rất cao với độ trễ lớn (như cáp quang xuyên đại dương, *High Bandwidth-Delay Product*), mất một gói tin khiến Reno cắt đôi cửa sổ và mất hàng trăm RTT để bò `+1` trở lại, đồng thời đẩy các bộ định tuyến dùng bộ đệm khổng lồ vào hiện tượng *Bufferbloat* (luôn giữ hàng đợi đầy tràn trước khi chịu rớt gói, làm tăng độ trễ hàng trăm mili-giây). Do đó Linux hiện đại mặc định dùng **CUBIC** (tăng theo hàm bậc ba theo thời gian thay vì phụ thuộc RTT) hoặc **BBR** (*Bottleneck Bandwidth and Round-trip propagation time* — đo trực tiếp băng thông nút cổ chai và độ trễ tối thiểu thay vì đợi mất gói mới giảm tốc). Dù thuật toán thay đổi, nguyên lý bất đối xứng tăng thận trọng / giảm quyết liệt của AIMD vẫn là điểm neo lý thuyết cho mọi thiết kế kiểm soát tắc nghẽn an toàn.

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Dựa trên cơ chế `CongestionControl` và `simulate_aimd_vs_mimd` trong `ch65::congestion`, hãy phân tích ba tình huống sau:

1. Một kết nối TCP Reno khởi tạo với `ssthresh = 16.0` nhận lần lượt `6` nhịp ACK hoàn chỉnh (chưa mất gói), sau đó gặp `3 Duplicate ACKs`. Hỏi `cwnd`, `ssthresh` và `phase` ngay sau sự kiện mất gói đó là bao nhiêu?
2. Tại sao sau khi gặp `Timeout`, giá trị `ssthresh` được cập nhật thành `max(cwnd / 2, 2)` mà không giữ nguyên `ssthresh` ban đầu?
3. Giả sử một dòng mạng truyền thống chạy AIMD cùng lúc với một ứng dụng UDP tự chế không giảm tốc khi mất gói (`flow_udp` luôn gửi hết công suất). Điều gì xảy ra trên mặt phẳng pha?

- **Phân tích**:
  1. Bốn nhịp ACK đầu ở pha `SlowStart` đưa `cwnd` qua `2 -> 4 -> 8 -> 16`, chạm `ssthresh = 16` nên chuyển ngay sang `CongestionAvoidance`. Hai nhịp ACK tiếp theo tăng tuyến tính lên `17 -> 18`. Khi nhận 3 ACK trùng lặp tại `cwnd = 18.0`, hàm `on_triple_dup_ack` đặt `ssthresh = (18.0 / 2.0).max(2.0) = 9.0`, gán `cwnd = 9.0` và giữ nguyên ở `CongestionAvoidance` để tiếp tục tăng `+1` thay vì quay lại cấp số nhân.
  2. Vì mức `cwnd` trước khi đâm vào tường (`Timeout`) chính là bằng chứng thực nghiệm gần nhất cho thấy giới hạn vật lý của đường truyền nằm đâu đó dưới mức `cwnd` đó! Hạ `ssthresh = cwnd / 2` giúp pha `SlowStart` kế tiếp chỉ tăng gấp đôi nhanh chóng tới nửa đường an toàn (`ssthresh`), rồi lập tức hãm lại thành tăng tuyến tính `+1` để dò tìm điểm tắc nghẽn một cách ôn hòa thay vì lại lao vào tường với tốc độ cấp số nhân.
  3. Toàn bộ chứng minh hội tụ công bằng của AIMD dựa trên tiên đề mọi luồng đều tuân thủ "luật chơi chung" là tự giảm tốc khi có tín hiệu nghẽn. Nếu một luồng UDP tham lam không có điều khiển tắc nghẽn chiếm chỗ cố định, luồng TCP sẽ đơn phương tự cắt đôi `cwnd` liên tục cho tới khi bị đẩy sát về `1.0` (*TCP Starvation*). Đó là lý do các giao thức chạy trên UDP ngày nay như **QUIC (HTTP/3)** hay **WebRTC** bắt buộc phải tự cài đặt bộ điều khiển tắc nghẽn tương đương TCP ở tầng ứng dụng.
</details>

---

### 4. Tổng Kiểm tra Internet RFC 1071, Pseudo-Header TCP & Sức mạnh của CRC-32

Khi hàng tỉ bit trượt qua sợi quang hay sóng vô tuyến, nhiễu điện từ hoặc lỗi phần cứng có thể lật một bit `0` thành `1`. Mạng máy tính đặt hai lớp phòng thủ kiểm tra tính toàn vẹn hoàn toàn khác nhau về bản chất toán học ở tầng Mạng/Giao vận và tầng Liên kết:

```text
SO SÁNH CƠ CHẾ TOÁN HỌC: RFC 1071 CHECKSUM (L3/L4) vs CRC-32 IEEE 802.3 (L2)
───────────────────────────────────────────────────────────────────────────────────────────────

  [1] RFC 1071 — TỔNG CỘNG BÙ-1 16-BIT (IPv4 Header & TCP/UDP Pseudo-Header):
      Dữ liệu mẫu: A = [0x11, 0x22, 0x33, 0x44]   vs   B = [0x33, 0x44, 0x11, 0x22] (Hoán vị!)
      • Cộng 16-bit: 0x1122 + 0x3344 = 0x4466          • Cộng 16-bit: 0x3344 + 0x1122 = 0x4466
      • Bù bit (!):  !0x4466         = 0xBB99          • Bù bit (!):  !0x4466         = 0xBB99
      ==> CÙNG MỘT CHECKSUM `0xBB99`! Phép cộng GIAO HOÁN (x + y == y + x) nên MÙ HOÁN VỊ!
      • Tính chất vàng hợp lệ: 0x4466 + 0xBB99 = 0xFFFF -> Bù bit !0xFFFF = 0x0000 (Khớp!)
      • TCP/UDP Pseudo-Header (12 byte ảo không truyền lên dây):
        [src_ip(4B) | dst_ip(4B) | 0x00(1B) | proto(1B) | tcp_len(2B)] + [TCP Segment]
        → Gắn chặt phân đoạn L4 với cặp địa chỉ IP của L3: giả mạo hoặc định tuyến nhầm IP -> HỎNG!

  [2] CRC-32 IEEE 802.3 — PHÉP CHIA ĐA THỨC TRÊN TRƯỜNG NHỊ PHÂN F_2[x] (Ethernet FCS):
      Đa thức sinh phản chiếu: 0xEDB88320 (bậc 32, bất khả quy cho phát hiện cụm lỗi)
      • crc32_ieee(A) = 0x77F29DD1   !=   crc32_ieee(B) = 0x32F0CFBB
      ==> PHÁT HIỆN TỨC THÌ lỗi hoán vị từ, mọi lỗi 1-bit, 2-bit, bit lẻ và cụm lỗi <= 32 bit!
```

Tại sao các tác giả thiết kế Internet năm 1981 lại chọn tổng bù-1 16-bit yếu ớt cho IPv4/TCP/UDP thay vì dùng CRC-32 ở cả mọi tầng? Và tại sao lập trình viên hệ thống cần biết rõ cả ưu điểm lẫn điểm mù của nó?

- **Tính bất biến theo thứ tự byte và tính cập nhật gia tăng ($O(1)$)**: Phép cộng bù-1 có tính kết hợp và tính tuần hoàn nhớ (*end-around carry*): bất kỳ bit nhớ nào tràn ra ở bit thứ 16 đều được cộng ngược lại vào bit 0. Nhờ tính chất đại số kỳ diệu này, checksum tính theo big-endian hay little-endian đều cho đúng một kết quả sau khi hoán đổi byte tương ứng, và mỗi bộ định tuyến dọc đường đi khi trừ trường `TTL` của gói IPv4 đi `1` không cần phải quét lại toàn bộ 20 byte tiêu đề để tính lại checksum — nó chỉ việc áp dụng công thức cập nhật gia tăng RFC 1624 cộng thêm `0x0100` vào đúng trường checksum trong đúng 1 chu kỳ CPU!
- **Sự vi phạm phân tầng có chủ đích của TCP Pseudo-Header**: Theo lý thuyết OSI thuần túy, tầng 4 không được nhìn thấy địa chỉ IP của tầng 3. Nhưng nếu TCP không đưa `src_ip` và `dst_ip` vào tổng kiểm tra của mình, một lỗi phần cứng bộ định tuyến làm hỏng byte địa chỉ IP đích có thể ném gói dữ liệu sang nhầm một máy chủ khác trùng số cổng và vượt qua kiểm tra TCP trót lọt! Do đó, dù 12 byte `pseudo-header` không bao giờ được truyền trực tiếp qua phần đầu TCP trên dây, cả bên gửi lẫn bên nhận đều tự lắp ghép 12 byte đó từ phần đầu IPv4 bao bên ngoài vào phép tính `tcp_pseudo_checksum`. Đó cũng là lý do khi bạn cấu hình NAT (biến đổi địa chỉ IP nguồn/đích trên đường đi), thiết bị NAT bắt buộc phải sửa lại cả checksum IPv4 lẫn checksum của phân đoạn TCP/UDP bên trong.
- **Giới hạn bất khả kháng trước lỗi hoán vị và tấn công có chủ ý**: Như chính bài kiểm thử `t15_crc32_standard_vector_and_transposition_detection` trong `code/ch65/src/main.rs` chứng minh, ngoài việc mù trước lỗi hoán đổi hai từ 16-bit (`0x1122, 0x3344` vs `0x3344, 0x1122`), tổng bù-1 16-bit còn có xác suất va chạm ngẫu nhiên là $1 / 65536$ (tức nếu truyền $10^9$ gói tin bị nhiễu nặng, hàng chục nghìn gói hỏng vẫn vượt qua kiểm tra TCP checksum!) và hoàn toàn bất lực trước kẻ tấn công sửa dữ liệu rồi tự tính lại checksum. Vì thế, **tổng kiểm tra Ethernet CRC-32** chặn nhiễu vật lý ở từng chặng dây, còn **TLS (AES-GCM / ChaCha20-Poly1305)** ở trên tầng ứng dụng (hoặc SHA-256 ở [Chương 70](./chuong_70.md)) chịu trách nhiệm bảo chứng toàn vẹn mật mã đầu-cuối.

---

### 5. Định tuyến IPv4, Chia mạng CIDR & Thuật toán Khớp Tiền tố Dài nhất

Trước năm 1993, không gian địa chỉ IPv4 32-bit được chia cứng theo các lớp A (`/8`), B (`/16`), C (`/24`), khiến hàng triệu địa chỉ bị lãng phí khi một công ty tầm trung cần 500 máy nhưng lại phải xin nguyên một khối Class B chứa 65.534 địa chỉ. Kiến trúc **Định tuyến Liên miền Không phân lớp (*Classless Inter-Domain Routing — CIDR*, RFC 4632)** giải phóng địa chỉ khỏi các ranh giới bội số 8 cứng nhắc bằng cặp `(address: u32, prefix: u8)`: `prefix` bit cao xác định **mạng con**, và `32 - prefix` bit thấp xác định **máy chủ** bên trong mạng con đó.

```text
MẶT NẠ BIT CIDR & THUẬT TOÁN KHỚP TIỀN TỐ DÀI NHẤT (`ch65::routing`)
───────────────────────────────────────────────────────────────────────────────────────────────

  Ví dụ thực tế: `192.168.10.130/26` (không chuẩn hóa canonical vì phần máy chủ != 0)
  • 32 bit địa chỉ:  11000000.10101000.00001010 . 10|000010   (192.168.10.130)
  • Mặt nạ /26:      11111111.11111111.11111111 . 11|000000   (255.255.255.192)
                     ◄────── 26 bit Mạng ──────► ◄─ 6 bit Máy─►
  • Địa chỉ mạng:    ...10000000 = 192.168.10.128  (toàn bit máy = 0)
  • Máy đầu – cuối:  192.168.10.129 .. 192.168.10.190  (2^6 - 2 = 62 địa chỉ gán được)
  • Quảng bá:        ...10111111 = 192.168.10.191  (toàn bit máy = 1)

  BẢNG ĐỊNH TUYẾN & KHỚP TIỀN TỐ DÀI NHẤT CHO ĐÍCH `10.1.2.5`:
    Mục bảng        Kiểm tra `(ip & mask) == net`          Độ dài prefix   Kết quả
    ──────────────────────────────────────────────────────────────────────────────────
    0.0.0.0/0    -> 0.0.0.0   == 0.0.0.0    (KHỚP!)            /0          ứng viên 4
    10.0.0.0/8   -> 10.0.0.0  == 10.0.0.0   (KHỚP!)            /8          ứng viên 3
    10.1.0.0/16  -> 10.1.0.0  == 10.1.0.0   (KHỚP!)           /16          ứng viên 2
    10.1.2.0/24  -> 10.1.2.0  == 10.1.2.0   (KHỚP!)           /24  ◄── THẮNG! (Cụ thể nhất)
    10.1.2.0/24  -> (nếu trùng prefix /24)  ──► Phá hòa bằng `metric` NHỎ NHẤT!
```

Bốn chi tiết kỹ thuật sắc bén trong `ch65::routing` thường là nơi sinh lỗi ngầm trong mã C/Rust sơ khai:

1. **Bẫy Tràn Dịch Bit khi `prefix == 0` (`!0u32 << 32`)**: Để tạo mặt nạ mạng gồm `prefix` bit `1` bên trái và `32 - prefix` bit `0` bên phải, công thức tự nhiên là `!0u32 << (32 - prefix)`. Nhưng với tuyến đường mặc định toàn cầu `0.0.0.0/0`, biểu thức trở thành `!0u32 << 32`. Trong C/C++, dịch trái vượt quá hoặc bằng độ rộng bit của kiểu nguyên là **Hành vi Bất định (*Undefined Behavior*)**! Trong Rust, bản dựng `debug` lập tức **panic** với thông báo `attempt to shift left with overflow`, còn bản `release` xoay vòng modulo 32 biến `32` thành dịch `0` bit — trả về `0xFFFF_FFFF` (tương đương `/32`!) thay vì `0x0000_0000`, phá hỏng hoàn toàn mọi tuyến đường mặc định `default-gw`! Vì vậy, `Subnet::mask` bắt buộc phải rẽ nhánh tường minh `if self.prefix == 0 { 0 } else { !0u32 << (32 - self.prefix) }`.
2. **Ngoại lệ RFC 3021 (`/31` và `/32`) trong `usable_hosts`**: Theo công thức phổ thông, một mạng con kích thước $2^{32-p}$ mất 2 địa chỉ biên (địa chỉ mạng toàn bit `0` và địa chỉ quảng bá toàn bit `1`). Nhưng nếu áp công thức `(1u64 << (32 - p)) - 2` một cách mù quáng cho `/31` ($2 - 2 = 0$) và `/32` ($1 - 2 = \text{tràn số nguyên âm!}$), công cụ tính mạng con sẽ sập ngay ở bản debug! Theo đặc tả **RFC 3021**, một liên kết điểm-điểm nối trực tiếp giữa hai bộ định tuyến chỉ có 2 đầu dây nên không cần địa chỉ quảng bá, cho phép sử dụng cả 2 địa chỉ của khối `/31` (`usable_hosts = 2`), tiết kiệm 50% kho IPv4 lõi; còn `/32` đại diện cho đúng 1 máy đơn lẻ (`usable_hosts = 1`).
3. **Từ Tìm kiếm Tuyến tính $O(N)$ sang Cây Patricia / Phần cứng TCAM**: Hàm `match_route` trong giáo trình duyệt tuyến tính toàn bảng $O(N)$ để phơi bày thuần khiết bản chất thuật toán lọc + cực đại hóa độ dài tiền tố. Tuy nhiên, một bộ định tuyến biên BGP thực tế trên Internet ngày nay giữ tới hơn **950.000 tiền tố IPv4** trong bảng định tuyến toàn cầu (*DFZ*). Ở tốc độ `100 Gbps` (khoảng `148,8` triệu gói tin/giây như đã tính ở [Chương 41](./chuong_41.md)), không CPU nào kịp quét tuyến tính gần một triệu dòng cho mỗi gói tin! Do đó nhân hệ điều hành sử dụng **cây nén nhị phân (*Radix / Patricia Trie* hoặc *DIR-24-8* trong DPDK)** có độ phức tạp chỉ $O(W)$ ($W = 32$ bit, tức vài lần truy cập bảng tra cố định), còn các thiết bị chuyển mạch lõi sử dụng chip nhớ chuyên dụng **TCAM (*Ternary Content-Addressable Memory*)** cho phép so sánh song song toàn bộ bảng tiền tố chỉ trong **đúng 1 xung nhịp phần cứng**.
4. **Cơ chế Phá hòa bằng Trọng số (*Metric Tie-Breaking*) & Rủi ro Chiếm đoạt BGP**: Khi hai tuyến đường khớp cùng một địa chỉ đích, độ dài tiền tố luôn là tiêu chí tối thượng đứng trước mọi yếu tố khác (kể cả băng thông hay độ trễ). Chỉ khi hai tuyến có **cùng độ dài tiền tố** (ví dụ hai đường kết nối WAN dự phòng đều trỏ về `10.1.0.0/16` như trong `match_route_with_metric`), bộ định tuyến mới xét đến `metric` nhỏ nhất (hoặc *Administrative Distance* giữa OSPF/BGP/Static). Chính nguyên lý "tiền tố dài thắng tất cả" này khiến các hệ thống tự trị BGP phải triển khai xác thực nguồn gốc tuyến (**RPKI / ROA**) để ngăn kẻ tấn công hoặc lỗi gõ nhầm tung ra thông báo `/24` giả mạo nuốt trọn lưu lượng của khối `/16` hợp pháp.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Hãy kiểm chứng ba tình huống biên dưới đây với `ch65::routing::Subnet` và thuật toán định tuyến:

1. Nếu quản trị viên cấu hình nhầm một tuyến đường vào bảng dưới dạng `192.168.10.130/26`, hàm `Subnet::is_canonical()` trả về `false`. Địa chỉ mạng thực tế, máy đầu tiên, máy cuối cùng và địa chỉ quảng bá của khối này là gì?
2. Tại sao biểu thức `(1u64 << (32 - prefix)) - 2` trong `usable_hosts` dùng kiểu `u64` thay vì `u32` ngay cả khi địa chỉ IPv4 chỉ có 32 bit?
3. Nếu trong bảng định tuyến có hai tuyến `10.1.0.0/16` (`metric = 5`) và `10.1.2.0/24` (`metric = 500`), gói tin gửi tới `10.1.2.99` sẽ đi qua tuyến nào?

- **Phân tích**:
  1. Giá trị `130` ở octet cuối có dạng nhị phân `10_000010`. Giữ 2 bit cao của octet cuối (vì `26 - 24 = 2` bit) và xóa 6 bit thấp về `0` cho ta `10_000000 = 128`, tức **địa chỉ mạng là `192.168.10.128`**. Dải hợp lệ gồm 64 địa chỉ từ `.128` tới `.191`: **máy đầu tiên `192.168.10.129`**, **máy cuối cùng `192.168.10.190`**, và **địa chỉ quảng bá `192.168.10.191`**. Việc giữ `is_canonical()` giúp các công cụ kiểm toán cấu hình mạng phát hiện ngay những dòng ACL hoặc tuyến đường bị ghi nhầm bit máy chủ khác 0.
  2. Vì khi `prefix == 0`, tổng số địa chỉ trong toàn cõi IPv4 là $2^{32} = 4.294.967.296$, vượt quá giá trị lớn nhất của `u32` (`4.294.967.295`) đúng 1 đơn vị! Nếu viết `1u32 << 32`, phép dịch bit lập tức tràn ngay trên 32-bit, còn nâng lên `1u64 << 32` cho giá trị an toàn tuyệt đối là `4_294_967_294` địa chỉ.
  3. Gói tin chắc chắn đi qua tuyến **`10.1.2.0/24`** mặc dù `metric = 500` lớn gấp trăm lần `metric = 5`! Trong định tuyến IP, so sánh độ dài tiền tố (`/24 > /16`) luôn có độ ưu tiên tuyệt đối; trường `metric` chỉ được dùng để phá hòa khi hai mục có độ dài tiền tố hoàn toàn bằng nhau (`a.prefix.prefix.cmp(&b.prefix.prefix).then_with(|| b.metric.cmp(&a.metric))`).
</details>

---

### 6. Từ Phân giải Tên miền DNS Tới Đóng khung HTTP/1.1 & Cửa sổ Trượt

Ghép toàn bộ chồng giao thức lại thành một bức tranh hoàn chỉnh: điều gì thực sự xảy ra tính bằng **RTT (Round-Trip Time)** khi người dùng bấm vào một liên kết tải trang web gồm $N$ tài nguyên tĩnh (HTML, CSS, JS, ảnh) từ máy chủ `www.example.vn`?

```text
DÒNG THỜI GIAN TỪ BIT TRÊN DÂY TỚI HTTP/1.1 (`ch65::dns` -> `ch65::tcp` -> `ch65::http`)
───────────────────────────────────────────────────────────────────────────────────────────────

  Máy khách (Client)                                 Mạng & Máy chủ (DNS / Web Server)
     │                                                          │
     │═══ RTT 1: Phân giải tên miền (`DnsServer::resolve_trace`)│
     │─── "WWW.Example.VN." (normalize + chống vòng CNAME) ────►│ (CNAME -> edge -> A 203.0.113.7)
     │◄── 203.0.113.7 ──────────────────────────────────────────┤
     │                                                          │
     │═══ RTT 2: Bắt tay 3 bước TCP (`TcpState::Closed -> Est`) │
     │─── TCP SYN ─────────────────────────────────────────────►│
     │◄── TCP SYN + ACK ────────────────────────────────────────┤
     │─── TCP ACK (+ hoặc mở TLS 1.3 ClientHello ngay lượt này!)│
     │                                                          │
     │═══ RTT 3: Bắt tay Bảo mật TLS 1.3 (1 RTT thêm)           │
     │◄── ServerHello + Encrypted Cert + Finished ──────────────┤
     │                                                          │
     │═══ RTT 4: Yêu cầu HTTP/1.1 đầu tiên (`HttpRequest::encode`)
     │─── GET /index.html HTTP/1.1\r\nHost: www.example.vn\r\n  │
     │◄── HTTP/1.1 200 OK\r\nContent-Length: ...\r\n\r\n<html>  │
     │                                                          │
     ├──[Nếu `Connection: keep-alive` = TRUE]───────────────────│
     │   RTT 5..(4+N-1): Gửi tuần tự N-1 tài nguyên trên CÙNG   │
     │   kết nối TCP đã nóng `cwnd`! (Tổng: 4 + N - 1 RTT)      │
     │                                                          │
     └──[Nếu `Connection: close` (KHÔNG keep-alive)]────────────│
         Mỗi tài nguyên mới lại tốn 1 TCP + 1 TLS + 1 HTTP RTT  │
         + đẩy 1 cổng vào `TIME_WAIT`! (Tổng: 1 + N×3 RTT!)     │
```

Từ bức tranh tổng thể này, bốn cơ chế tầng ứng dụng và truyền tin cậy giải quyết trọn vẹn bài toán thông lượng và tính đúng đắn:

1. **Chuẩn hóa FQDN và Ngăn chặn Tấn công Vòng lặp CNAME trong DNS**: Theo chuẩn **RFC 1035**, tên miền không phân biệt hoa/thường ASCII và dấu chấm cuối chuỗi đại diện cho nút gốc (*root zone* — `"WWW.Example.VN."` tương đương tuyệt đối với `"www.example.vn"`). Khi đi theo chuỗi bí danh `CNAME`, một bản ghi cấu hình sai (hoặc có chủ ý gây DoS) trỏ vòng `x.vn -> y.vn -> x.vn` có thể khiến bộ phân giải treo cứng vĩnh viễn. Trong `DnsServer::resolve_trace`, ta áp dụng hai lớp phòng vệ: tập `HashSet` phát hiện tức thì chu trình ở độ dài bất kỳ, kết hợp giới hạn cứng tối đa 8 bước nhảy CNAME để giới hạn tài nguyên CPU.
2. **Đóng khung Luồng Byte (*Stream Framing*) trong HTTP/1.1**: Không giống UDP truyền từng gói tách biệt (*datagram*), **TCP là một luồng byte liên tục không có ranh giới thông điệp**. Nếu máy khách gửi liền hai yêu cầu `GET /a` và `POST /b` trên cùng một kết nối `keep-alive`, máy chủ có thể đọc một lần nhận cả hai thông điệp nằm sát nhau, hoặc ngược lại chỉ nhận được nửa dòng đầu của `POST /b` ở lần `read()` đầu tiên. Đặc tả **HTTP/1.1 (RFC 9112)** giải quyết ranh giới luồng bằng hai mốc rõ ràng:
   - Mốc kết thúc phần đầu luôn là chuỗi bốn byte `\r\n\r\n` (`find_header_end`).
   - Độ dài phần thân được quyết định bằng tiêu đề **`Content-Length`** (hoặc mã hóa từng khối `Transfer-Encoding: chunked` khi chưa biết trước kích thước). Hàm `HttpRequest::parse` và `HttpResponse::parse` vì thế luôn trả về cặp `(parsed, total_bytes_consumed)` để phần gọi phía trên cắt chính xác `&stream[consumed..]` cho thông điệp kế tiếp, đồng thời phân biệt rạch ròi giữa `NetError::TruncatedFrame` (dữ liệu trên TCP chưa về đủ — hãy đọc tiếp từ socket) với `NetError::HttpParseError` (cú pháp sai hoặc thiếu tiêu đề bắt buộc `Host` trong HTTP/1.1 — phải trả `400 Bad Request` và đóng kết nối).
3. **Vì sao HTTP/1.1 tiến hóa lên HTTP/2 và HTTP/3 (QUIC)?** Qua hàm `estimate_http_page_rtts`, ta thấy rõ: với 10 tài nguyên qua TLS 1.3, bật `keep-alive` cắt số RTT từ **31 RTT** xuống còn **13 RTT** và giữ được cửa sổ `cwnd` đã qua pha khởi động chậm. Tuy nhiên, ngay cả khi có `keep-alive`, HTTP/1.1 vẫn mắc kẹt ở **tắc nghẽn đầu hàng tầng ứng dụng (*Application Head-of-Line Blocking*)**: một yêu cầu chậm ở đầu kết nối làm nghẽn mọi yêu cầu đứng sau trên cùng socket TCP. **HTTP/2** giải quyết bằng dồn kênh nhiều luồng (*Multiplexing*) trên 1 kết nối TCP + nén tiêu đề HPACK (đánh thẳng vào chi phí bao bì ở Mục 1!), nhưng vẫn chịu tắc nghẽn đầu hàng ở **tầng TCP** khi mất 1 gói tin (vì toàn bộ luồng dữ liệu TCP phải chờ gói mất được gửi lại). Đến **HTTP/3 (chạy trên QUIC/UDP)**, mỗi luồng dữ liệu độc lập sẽ không bị chặn khi luồng khác mất gói, đồng thời gộp bắt tay vận chuyển + TLS 1.3 vào đúng 1 RTT (thậm chí 0-RTT khi nối lại).
4. **Cửa sổ Trượt (*Sliding Window*): Go-Back-N vs Selective Repeat (SACK)**: Ở lớp truyền tải tin cậy, thay vì gửi 1 gói rồi ngồi im đợi 1 ACK (*Stop-and-Wait*, chỉ tận dụng được một phần nhỏ băng thông đường truyền dài), giao thức cửa sổ trượt cho phép bơm liên tiếp tối đa `window` gói chưa có xác nhận lên dây. Sự khác biệt cốt lõi giữa hai biến thể nằm ở độ phức tạp của máy nhận:
   - **Go-Back-N (`go_back_n`)**: Máy nhận cực kỳ đơn giản — **không giữ bất kỳ bộ đệm ngoài thứ tự nào**. Nếu gói `#2` mất, gói `#3` dù tới nơi nguyên vẹn vẫn bị vứt bỏ thẳng tay; máy gửi buộc phải lùi lại phát lại từ `#2` trở đi (`10` gói mất `#2, #6` tốn `16` lần gửi với cửa sổ 4).
   - **Selective Repeat / TCP SACK**: Máy nhận giữ một bộ đệm sắp xếp lại các gói tới trước lỗ hổng và gửi xác nhận chọn lọc (*SACK blocks*) báo cho máy gửi biết chỉ truyền lại **đúng những gói đã mất** (`12` lần gửi cho cùng kịch bản trên). Đây là sự đánh đổi kinh điển giữa **bộ nhớ/logic tại máy nhận** và **hiệu suất băng thông trên đường truyền có mất gói**.

---

### 7. Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

Khi triển khai giao thức mạng nhị phân và bộ phân tích gói tin hiệu năng cao, sự khác biệt về hệ thống kiểu, mô hình bộ nhớ và kiểm soát biên của Rust 2024 so với C/C++, Python/JS và Go lộ ra rất rõ nét:

| Khía cạnh kỹ thuật | `C / C++` | `Python / JS (Node)` | `Go` | `Rust 2024` |
|---|---|---|---|---|
| **Giải mã Byte Mạng** | Ép kiểu con trỏ `(struct iphdr*)buf` — dễ lỗi căn lề (*unaligned UB*) và quên `ntohs`/`ntohl` | `struct.unpack` / `DataView` — cấp phát đối tượng trung gian trên Heap, kiểm tra lúc chạy | `encoding/binary.BigEndian` — an toàn biên nhưng thường sao chép sang struct mới | **`from_be_bytes` + Lát cắt `&'a [u8]`** — 0 byte Heap, kiểm tra biên tĩnh + tối ưu hóa LLVM sạch sẽ |
| **Chống Tràn số & Độ dài giả** | Cộng `ihl * 4` hoặc `total_len` không kiểm tra dễ đọc tràn bộ đệm (*Heartbleed*) | An toàn chỉ số nhờ kiểm tra lúc chạy, nhưng chậm và dễ lọt ngoại lệ thiếu xử lý | Trả `(val, err)` nhưng dễ bỏ qua kiểm tra tràn cộng số nguyên | **`checked_add` + `try_from` + `?`** — ép xử lý tường minh mọi gói cụt hoặc `IHL < 5` |
| **Máy Trạng thái Giao thức** | `enum` thực chất là `int`, `switch` thiếu nhánh chỉ cảnh báo nhẹ hoặc bỏ qua ngầm | Chuỗi ký tự hoặc `IntEnum`, sai trạng thái chỉ phát hiện khi đúng kịch bản đó chạy tới | `iota` `int` + `switch` **không bắt buộc vét cạn** khi thêm biến thể trạng thái mới | **`enum TcpState` + `match` vét cạn (`E0004`)** — thêm 1 biến thể, trình biên dịch chỉ ngay mọi chỗ thiếu |
| **Vòng đời Socket & `TIME_WAIT`** | Quên `close(fd)` ở một nhánh `return` gây rò rỉ FD (`EMFILE` / kẹt `CLOSE_WAIT`) | Trông chờ GC / `with` context manager, dễ trễ đóng socket khi tải cao | Bắt buộc nhớ `defer conn.Close()`, dễ quên khi chuyển quyền giữ socket sang goroutine khác | **RAII `Drop` tất định** — socket tự đóng ngay khi ra khỏi tầm vực, không rò rỉ FD trên mọi nhánh lỗi |
| **Tương tác Nagle / I/O đồng thời** | Tự gọi `setsockopt(TCP_NODELAY)`, tự quản lý khóa mutex đa luồng dễ race condition | Vòng lặp đơn luồng `asyncio` / event loop tránh data race nhưng giới hạn 1 nhân CPU | Goroutine tiện lợi nhưng thiếu kiểm soát `Send`/`Sync` tĩnh dẫn tới data race âm thầm | **`Send`/`Sync` kiểm chứng tĩnh + `tokio`/kênh `mpsc`** — đa luồng không data race |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Giải mã trường số nguyên mạng bằng `from_ne_bytes` hoặc dịch bit sai biên `/0`**:
   - ❌ **Đối mẫu**: Dùng `u16::from_ne_bytes` (lấy thứ tự byte bản địa Little-Endian trên x86/ARM) để đọc cổng TCP hay độ dài IPv4, hoặc viết `!0u32 << (32 - prefix)` không xét `prefix == 0` khiến chương trình panic ở bản debug và sai mặt nạ ở bản release.
   - ✅ **Chuẩn mực**: Luôn dùng tường minh **`u16::from_be_bytes` / `u32::from_be_bytes`** cho giao thức mạng (trừ Ethernet FCS dùng `from_le_bytes`), và tách trường hợp biên `if self.prefix == 0 { 0 } else { !0u32 << (32 - self.prefix) }` kết hợp `u64` cho phép tính `usable_hosts`.
2. **Đánh chỉ số lát cắt trực tiếp `bytes[20..total_len]` từ dữ liệu không đáng tin**:
   - ❌ **Đối mẫu**: Đọc `total_len` từ gói tin nhận được rồi cắt thẳng `&bytes[header_len..total_len]` — chỉ cần một gói tin bị cắt cụt trên đường truyền hoặc cố tình khai man `total_len = 65535` là toàn bộ tiến trình máy chủ sập vì `panic!`.
   - ✅ **Chuẩn mực**: Áp dụng *"Parse, don't validate"* như `Ipv4Header::parse` và `HttpRequest::parse`: kiểm tra `bytes.len() >= expected_min`, `total_len >= header_len`, `total_len <= bytes.len()`, trả về `Err(NetError::TruncatedFrame | NetError::InvalidField)` để máy chủ xử lý êm ái.
3. **Cấp phát `Vec<u8>` mới ở từng tầng khi giải mã gói tin đến**:
   - ❌ **Đối mẫu**: Hàm bóc tách tầng Ethernet sao chép phần thân sang `Vec<u8>`, tầng IPv4 sao chép sang `Vec<u8>`, rồi tầng TCP lại sao chép tiếp `app_payload.to_vec()`.
   - ✅ **Chuẩn mực**: Giữ nguyên bộ đệm gốc và trả về các lát cắt mượn **`&'a [u8]`** (như `DecapsulatedWire<'a>`), chỉ cấp phát hoặc sao chép ở tầng ứng dụng khi thực sự cần giữ dữ liệu vượt quá vòng đời khung tin.
4. **Gửi lẻ từng phần đầu và phần thân qua socket TCP mặc định**:
   - ❌ **Đối mẫu**: Gọi `stream.write_all(headers)?; stream.write_all(small_body)?;` trong vòng lặp RPC mà quên cả gom bộ đệm lẫn `TCP_NODELAY`, gây sụt giảm hiệu năng bí ẩn theo chu kỳ 40 ms hoặc 200 ms.
   - ✅ **Chuẩn mực**: Gom toàn bộ thông điệp hoàn chỉnh vào một lát cắt (hoặc `BufWriter` rồi `.flush()` một lần mỗi thông điệp), và bật `stream.set_nodelay(true)` cho các dịch vụ RPC / HTTP / streaming nhạy độ trễ.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Hãy tự tay biên dịch và chạy 5 thí nghiệm độc lập dưới đây (`rustc --edition 2024`) để kiểm chứng từng tầng từ đóng gói dây, máy trạng thái TCP, hội tụ AIMD, lỗi hoán vị Checksum/CRC-32, cho tới khung HTTP/1.1:

### Thí nghiệm 1: Đóng gói Phân tầng (Move Semantics) & Chi phí Bao bì 77 Byte vs 1.472 Byte

Thí nghiệm này dựng cấu trúc `Packet` tối giản và đối chiếu trực tiếp phần trăm chi phí bao bì khi gửi 5 byte `"hello"` so với một gói đầy kích thước MTU Ethernet 1.400 byte.

```rust
#[derive(Debug, Clone, Copy)]
enum Layer { DataLink = 2, Network = 3, Transport = 4, Application = 7 }

struct Packet {
    layer: Layer,
    header: Vec<u8>,
    payload: Vec<u8>,
}

impl Packet {
    fn wrap(self, lower: Layer, header: Vec<u8>) -> Self {
        let mut payload = self.header;
        payload.extend_from_slice(&self.payload);
        Self { layer: lower, header, payload }
    }
    fn size(&self) -> usize { self.header.len() + self.payload.len() }
}

fn encapsulate(app: &[u8]) -> Packet {
    Packet { layer: Layer::Application, header: b"GET / HTTP/1.1\r\n\r\n".to_vec(), payload: app.to_vec() }
        .wrap(Layer::Transport, vec![0u8; 20])
        .wrap(Layer::Network, vec![0u8; 20])
        .wrap(Layer::DataLink, vec![0u8; 14])
}

fn main() {
    let tiny = encapsulate(b"hello");
    let mtu = encapsulate(&[b'A'; 1400]);
    let tiny_pct = (tiny.size() - 5) * 100 / tiny.size();
    let mtu_pct = (mtu.size() - 1400) * 100 / mtu.size();
    assert_eq!(tiny.size(), 77);
    assert_eq!(tiny_pct, 93);
    assert!(mtu_pct < 5);
    println!(
        "{:?}: 5B payload -> {}B ({}% bao bì) | 1400B payload -> {}B ({}% bao bì)",
        tiny.layer,
        tiny.size(),
        tiny_pct,
        mtu.size(),
        mtu_pct
    );
}
```

### Thí nghiệm 2: Máy Trạng thái TCP & Ba Kịch bản Đóng Kết nối (`TimeWait`, `LastAck`, `Closing`)

Thí nghiệm này chứng minh ba kịch bản đóng kết nối theo RFC 9293: chỉ bên đóng chủ động và kịch bản đóng đồng thời mới đi qua `TimeWait`, còn bên đóng thụ động kết thúc qua `LastAck -> Closed`.

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TcpState { Closed, Listen, SynSent, SynReceived, Established, FinWait1, FinWait2, Closing, TimeWait, CloseWait, LastAck }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TcpEvent { ActiveOpen, PassiveOpen, RecvSyn, RecvSynAck, RecvAck, RecvFin, AppClose, Timeout }

fn step(s: TcpState, e: TcpEvent) -> Option<TcpState> {
    use TcpEvent::*; use TcpState::*;
    Some(match (s, e) {
        (Closed, ActiveOpen) => SynSent, (Closed, PassiveOpen) => Listen,
        (Listen, RecvSyn) => SynReceived, (SynSent, RecvSynAck) => Established,
        (SynReceived, RecvAck) => Established, (Established, AppClose) => FinWait1,
        (FinWait1, RecvAck) => FinWait2, (FinWait2, RecvFin) => TimeWait,
        (FinWait1, RecvFin) => Closing, (Closing, RecvAck) => TimeWait,
        (TimeWait, Timeout) => Closed, (Established, RecvFin) => CloseWait,
        (CloseWait, AppClose) => LastAck, (LastAck, RecvAck) => Closed,
        _ => return None,
    })
}

fn run(mut s: TcpState, evs: &[TcpEvent]) -> Option<TcpState> {
    for &e in evs { s = step(s, e)?; }
    Some(s)
}

fn main() {
    use TcpEvent::*; use TcpState::*;
    assert_eq!(run(Closed, &[ActiveOpen, RecvSynAck, AppClose, RecvAck, RecvFin]), Some(TimeWait));
    assert_eq!(step(TimeWait, Timeout), Some(Closed));
    assert_eq!(run(Closed, &[PassiveOpen, RecvSyn, RecvAck, RecvFin, AppClose, RecvAck]), Some(Closed));
    assert_eq!(run(Established, &[AppClose, RecvFin, RecvAck]), Some(TimeWait));
    assert_eq!(run(Closed, &[RecvAck]), None);
    println!("Xác minh máy trạng thái TCP thành công!");
}
```

### Thí nghiệm 3: Hội tụ Công bằng AIMD vs Bất công MIMD bằng Chỉ số Jain

Thí nghiệm này đặt hai luồng xuất phát lệch nhau `9:1` (`18.0` và `2.0`) trên cùng một đường truyền dung lượng `20.0`, chứng minh AIMD tự hội tụ về chia đôi đều còn MIMD bảo toàn mãi sự bất bình đẳng.

```rust
fn jain(x: f64, y: f64) -> f64 {
    let s = x + y;
    (s * s) / (2.0 * (x * x + y * y))
}

fn run_policy(mut a: f64, mut b: f64, cap: f64, rounds: usize, mul: Option<f64>) -> (f64, f64) {
    for _ in 0..rounds {
        if a + b <= cap {
            match mul {
                None => { a += 1.0; b += 1.0; }
                Some(k) => { a *= k; b *= k; }
            }
        } else {
            a *= 0.5; b *= 0.5;
        }
    }
    (a, b)
}

fn main() {
    let (a1, b1) = run_policy(18.0, 2.0, 20.0, 60, None);
    let (a2, b2) = run_policy(18.0, 2.0, 20.0, 60, Some(1.25));
    assert!(jain(a1, b1) > 0.99);
    assert!(jain(a2, b2) < 0.65);
    println!("AIMD: ({a1:.2}, {b1:.2}) Jain={:.4} | MIMD: ({a2:.2}, {b2:.2}) Jain={:.4}",
        jain(a1, b1), jain(a2, b2));
}
```

### Thí nghiệm 4: Lỗ hổng Hoán vị của RFC 1071 vs CRC-32 & Khớp Tiền tố Dài nhất CIDR

Thí nghiệm này kiểm chứng trên cùng cặp byte `[0x11, 0x22, 0x33, 0x44]` và `[0x33, 0x44, 0x11, 0x22]` rằng tổng bù-1 16-bit bị đánh lừa hoàn toàn, trong khi CRC-32 phát hiện ngay tức khắc; đồng thời kiểm tra mặt nạ `/0` an toàn trên CIDR.

```rust
fn rfc1071(data: &[u8]) -> u16 {
    let mut sum = 0u32;
    for chunk in data.chunks(2) {
        let word = if chunk.len() == 2 { u16::from_be_bytes([chunk[0], chunk[1]]) }
                   else { (chunk[0] as u16) << 8 };
        sum += word as u32;
    }
    while sum >> 16 != 0 { sum = (sum & 0xFFFF) + (sum >> 16); }
    !(sum as u16)
}

fn crc32(data: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for &b in data {
        c ^= b as u32;
        for _ in 0..8 { c = (c >> 1) ^ (0xEDB8_8320 & (c & 1).wrapping_neg()); }
    }
    !c
}

fn mask(prefix: u8) -> u32 { if prefix == 0 { 0 } else { !0u32 << (32 - prefix) } }

fn main() {
    let p1 = [0x11u8, 0x22, 0x33, 0x44];
    let p2 = [0x33u8, 0x44, 0x11, 0x22];
    assert_eq!(rfc1071(&p1), rfc1071(&p2));
    assert_ne!(crc32(&p1), crc32(&p2));
    assert_eq!(mask(0), 0);
    assert_eq!(mask(26), 0xFFFF_FFC0);
    println!("RFC1071 trùng: {:#06X} | CRC32 phân biệt: {:#010X} != {:#010X}",
        rfc1071(&p1), crc32(&p1), crc32(&p2));
}
```

### Thí nghiệm 5: Đường ống Luồng Byte HTTP/1.1 Keep-Alive & Cửa sổ Trượt Go-Back-N

Thí nghiệm này nối hai thông điệp HTTP/1.1 liên tiếp vào cùng một bộ đệm TCP stream để kiểm chứng bộ phân tích cắt ranh giới chính xác theo `\r\n\r\n` và `Content-Length`, kèm tính số RTT tải trang khi bật hay tắt `keep-alive`.

```rust
fn parse_http_len(raw: &[u8]) -> Option<(usize, usize)> {
    let hdr_end = raw.windows(4).position(|w| w == b"\r\n\r\n")?;
    let hdr = std::str::from_utf8(&raw[..hdr_end]).ok()?;
    let mut cl = 0usize;
    for line in hdr.split("\r\n").skip(1) {
        if let Some((k, v)) = line.split_once(':')
            && k.eq_ignore_ascii_case("content-length") {
            cl = v.trim().parse().ok()?;
        }
    }
    let total = hdr_end + 4 + cl;
    (raw.len() >= total).then_some((cl, total))
}

fn main() {
    let stream = b"GET / HTTP/1.1\r\nHost: a.vn\r\n\r\nPOST /ok HTTP/1.1\r\nHost: a.vn\r\nContent-Length: 4\r\n\r\nrust";
    let (cl1, n1) = parse_http_len(stream).unwrap();
    let (cl2, n2) = parse_http_len(&stream[n1..]).unwrap();
    assert_eq!((cl1, cl2, n1 + n2), (0, 4, stream.len()));
    println!("Tách 2 thông điệp nối đuôi trên 1 luồng TCP: {n1}B + {n2}B = {}B", stream.len());
}
```

> **Mã nguồn chuẩn thực hành đầy đủ (`code/ch65/src/main.rs`)**: Triển khai trọn vẹn 9 mô-đun (`error`, `integrity`, `wire`, `tcp`, `congestion`, `routing`, `dns`, `http`, `sliding_window`) với `#![forbid(unsafe_code)]`, `0` `#[allow(dead_code)]`, `0` phụ thuộc ngoài và **26 unit tests** tất định. Kiểm chứng bằng `cd code && cargo run -p ch65` và `cd code && cargo test -p ch65` (hoặc biên dịch độc lập bằng `rustc --edition 2024 --test -D warnings`).

### Giải phẫu Kiến trúc Crate `ch65` & Bất biến Kỹ thuật

Crate `code/ch65/src/main.rs` tái xuất các kiểu cốt lõi ra gốc crate và chia trách nhiệm rõ ràng thành chín mô-đun phối hợp chặt chẽ:

1. **Mô-đun `error` (`NetError`)**: Mô hình hóa 8 biến thể lỗi phân tầng (`TruncatedFrame`, `InvalidField`, `ChecksumMismatch`, `FcsMismatch`, `InvalidTcpTransition`, `InvalidSubnet`, `DnsError`, `HttpParseError`) thay vì để lộ `panic!` từ phép chia, dịch bit hoặc cắt lát cắt sai biên trên dữ liệu mạng không đáng tin.
2. **Mô-đun `integrity` (`checksum`, `verify_checksum`, `tcp_pseudo_checksum`, `crc32_ieee`)**: Cài đặt chung lõi cộng bù-1 16-bit RFC 1071 dùng lại cho cả tiêu đề IPv4 lẫn 12-byte pseudo-header TCP, đặt cạnh thuật toán IEEE 802.3 CRC-32 (đa thức phản chiếu `0xEDB8_8320`, khớp vector chuẩn `0xCBF4_3926` cho `"123456789"`).
3. **Mô-đun `wire` (`Layer`, `Packet`, `encapsulate`, `Ipv4Header`, `TcpFlags`, `TcpHeader`, `EthernetFrame`, `encapsulate_wire`, `decapsulate_wire`)**: Duy trì cả hai góc nhìn: mô hình sư phạm `Packet::wrap` (77 byte cho 5 byte tải trọng) và ngăn xếp nhị phân thật L2–L7 có kiểm chứng CRC-32 FCS, đệm 64 byte tối thiểu của Ethernet, trường `IHL >= 5`, cắt bỏ phần đệm dư bằng `total_len` của IPv4, và lát cắt không sao chép `&'a [u8]`.
4. **Mô-đun `tcp` (`TcpState`, `TcpEvent`, `transition`, `run_session`, `trace_session`, `nagle_delayed_ack_stall_ms`)**: Đóng gói đủ 11 trạng thái và 8 sự kiện của máy trạng thái TCP theo RFC 9293 kèm nhật ký chuyển trạng thái và hàm mô phỏng định lượng khoảng kẹt `40–200 ms` giữa Nagle và Delayed ACK.
5. **Mô-đun `congestion` (`CongestionPhase`, `CongestionControl`, `simulate_aimd_vs_mimd`, `jain_fairness_index`)**: Tách bạch pha `SlowStart` (nhân đôi tới `ssthresh`), `CongestionAvoidance` (`+1` tuyến tính), `Fast Recovery` (3 ACK trùng cắt đôi) và `Timeout` (rơi về `1.0`), cùng mô phỏng mặt phẳng pha chứng minh bất biến hội tụ $\mathcal{J} \to 1$ của AIMD.
6. **Mô-đun `routing` (`Subnet`, `RouteEntry`, `match_route`, `match_route_with_metric`)**: Xác thực chặt cú pháp IPv4/prefix (`try_parse`), bảo vệ dịch bit `/0` và trường hợp `/31`, `/32` của RFC 3021, kiểm tra tính chuẩn hóa (`is_canonical`), và chọn tuyến đường theo thứ tự ưu tiên tuyệt đối: tiền tố dài nhất trước, `metric` nhỏ nhất sau.
7. **Mô-đun `dns` (`DnsRecord`, `DnsResolution`, `DnsServer`)**: Chuẩn hóa FQDN không phân biệt hoa/thường và dấu chấm gốc theo RFC 1035, ghi dấu vết toàn bộ chuỗi `CNAME`, và chặn đứng vòng lặp vô hạn qua cả `HashSet` lẫn ngưỡng 8 bước.
8. **Mô-đun `http` (`HttpMethod`, `HttpRequest`, `HttpResponse`, `estimate_http_page_rtts`)**: Đóng khung luồng byte HTTP/1.1 chuẩn RFC 9112 (bắt buộc tiêu đề `Host`, phân tách chính xác phần thân theo `Content-Length` trên kết nối `keep-alive`), kèm mô hình tính tổng số RTT tải trang theo chiến lược kết nối.
9. **Mô-đun `sliding_window` (`TransferResult`, `go_back_n`)**: Mô phỏng giao thức cửa sổ trượt Go-Back-N theo từng lượt truyền, bảo vệ biên an toàn khi `window == 0` để tránh vòng lặp vô hạn.

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Khi lập trình ngăn xếp giao thức mạng, bóc tách gói tin không sao chép bằng lát cắt `&'a [u8]`, hoặc mở rộng máy trạng thái giao thức trong Rust 2024, đây là 5 mã lỗi trình biên dịch phổ biến nhất cùng cách xử lý chuẩn mực:

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **E0277** | `` `?` couldn't convert the error to `std::io::Error` `` | Dùng toán tử `?` để lan truyền lỗi giao thức `NetError` bên trong hàm trả về `io::Result<()>` khi chưa có `From<NetError>`. | Triển khai `From<NetError> for io::Error` hoặc đổi kiểu trả về hàm thành `Result<_, NetError>` và dùng `.map_err(...)`. |
| **E0004** | `` non-exhaustive patterns: `TcpEvent::RecvRst` not covered `` | Bổ sung biến thể mới (`RecvRst`) vào `enum TcpEvent` nhưng một biểu thức `match` khác quên xử lý biến thể đó. | Thêm nhánh xử lý tường minh cho biến thể mới — tránh dùng `_` sớm nếu muốn trình biên dịch tự động nhắc đủ mọi nơi. |
| **E0382** | `` borrow of moved value: `http` `` | Gọi `http.wrap(...)` chuyển quyền sở hữu `Packet` xuống tầng dưới, sau đó vẫn đọc lại `http.header.len()`. | Đọc toàn bộ thông số (`size()`, `header.len()`) trước khi gọi `.wrap()`, hoặc `.clone()` tường minh nếu cần giữ bản sao. |
| **E0502** | `` cannot borrow `frame` as mutable because it is also borrowed as immutable `` | Đang giữ góc nhìn không sao chép `WireSlice(&frame[14..])` nhưng lại sửa `frame[14] = 0x45` trước khi ngừng dùng góc nhìn đó. | Đọc và trích xuất xong toàn bộ dữ liệu từ lát cắt mượn rồi mới sửa đổi bộ đệm gốc (tận dụng NLL). |
| **E0505** | `` cannot move out of `frame` because it is borrowed `` | Gọi `drop(frame)` (hoặc di chuyển quyền sở hữu `frame`) trong khi lát cắt zero-copy `view` vẫn đang mượn `&frame`. | Giải phóng hoặc ngừng dùng mọi lát cắt mượn `view` trước khi hủy hay di chuyển bộ đệm gốc `frame`. |

### Chẩn đoán Thực tế từ `rustc --edition 2024`

Khi biên dịch đoạn mã minh họa tập hợp cả 5 lỗi phổ biến khi xử lý gói tin và máy trạng thái TCP dưới đây:

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (dùng `rust,ignore` để minh họa chẩn đoán):
use std::io;

enum TcpEvent { ActiveOpen, RecvSyn, RecvRst }

struct Packet {
    header: Vec<u8>,
    payload: Vec<u8>,
}
impl Packet {
    fn wrap(self, header: Vec<u8>) -> Packet {
        let mut p = self.header;
        p.extend_from_slice(&self.payload);
        Packet { header, payload: p }
    }
}

struct WireSlice<'a>(&'a [u8]);

#[derive(Debug)]
struct NetErr;

fn parse_and_io() -> io::Result<()> {
    Err(NetErr)?; // E0277
    Ok(())
}

fn handle_event(ev: TcpEvent) -> &'static str {
    match ev {
        TcpEvent::ActiveOpen => "SYN",
        TcpEvent::RecvSyn => "SYN+ACK",
    } // E0004
}

fn main() {
    let http = Packet { header: b"GET /".to_vec(), payload: b"hi".to_vec() };
    let _tcp = http.wrap(vec![0u8; 20]);
    println!("{}", http.header.len()); // E0382

    let mut frame = vec![0u8; 64];
    let view = WireSlice(&frame[14..]);
    frame[14] = 0x45; // E0502
    println!("{:?}", view.0[0]);

    let view2 = WireSlice(&frame);
    drop(frame); // E0505
    println!("{:?}", view2.0[0]);
}
```

Đầu ra chẩn đoán thu được trực tiếp từ `rustc --edition 2024`:

```text
error[E0277]: `?` couldn't convert the error to `std::io::Error`
  --> /tmp/wf_ch65_diag.rs:23:16
   |
22 | fn parse_and_io() -> io::Result<()> {
   |                      -------------- expected `std::io::Error` because of this
23 |     Err(NetErr)?; // E0277
   |     -----------^ the trait `From<NetErr>` is not implemented for `std::io::Error`
   |     |
   |     this can't be annotated with `?` because it has type `Result<_, NetErr>`
   |
note: `NetErr` needs to implement `Into<std::io::Error>`
  --> /tmp/wf_ch65_diag.rs:20:1
   |
20 | struct NetErr;
   | ^^^^^^^^^^^^^
   = note: the question mark operation (`?`) implicitly performs a conversion on the error value using the `From` trait

error[E0004]: non-exhaustive patterns: `TcpEvent::RecvRst` not covered
  --> /tmp/wf_ch65_diag.rs:28:11
   |
28 |     match ev {
   |           ^^ pattern `TcpEvent::RecvRst` not covered
   |
note: `TcpEvent` defined here
  --> /tmp/wf_ch65_diag.rs:3:6
   |
 3 | enum TcpEvent { ActiveOpen, RecvSyn, RecvRst }
   |      ^^^^^^^^                        ------- not covered
   = note: the matched value is of type `TcpEvent`
help: ensure that all possible cases are being handled by adding a match arm with a wildcard pattern or an explicit pattern as shown
   |
30 ~         TcpEvent::RecvSyn => "SYN+ACK",
31 ~         TcpEvent::RecvRst => todo!(),
   |

error[E0382]: borrow of moved value: `http`
  --> /tmp/wf_ch65_diag.rs:37:20
   |
35 |     let http = Packet { header: b"GET /".to_vec(), payload: b"hi".to_vec() };
   |         ---- move occurs because `http` has type `Packet`, which does not implement the `Copy` trait
36 |     let _tcp = http.wrap(vec![0u8; 20]);
   |                ---- value moved here
37 |     println!("{}", http.header.len()); // E0382
   |                    ^^^^^^^^^^^ value borrowed here after move

error[E0502]: cannot borrow `frame` as mutable because it is also borrowed as immutable
  --> /tmp/wf_ch65_diag.rs:41:5
   |
40 |     let view = WireSlice(&frame[14..]);
   |                           ----- immutable borrow occurs here
41 |     frame[14] = 0x45; // E0502
   |     ^^^^^ mutable borrow occurs here
42 |     println!("{:?}", view.0[0]);
   |                      --------- immutable borrow later used here

error[E0505]: cannot move out of `frame` because it is borrowed
  --> /tmp/wf_ch65_diag.rs:45:10
   |
39 |     let mut frame = vec![0u8; 64];
   |         --------- binding `frame` declared here
...
44 |     let view2 = WireSlice(&frame);
   |                           ------ borrow of `frame` occurs here
45 |     drop(frame); // E0505
   |          ^^^^^ move out of `frame` occurs here
46 |     println!("{:?}", view2.0[0]);
   |                      ---------- borrow later used here
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ

1. **Phân tầng đánh đổi bao bì lấy khả năng thay thế & zero-copy**: Gửi 5 byte dữ liệu tốn 77 byte trên dây (93% bao bì), nhưng gom tải trọng gần MTU 1.400 byte giảm chi phí xuống dưới 5%; ở chiều nhận, lát cắt mượn `&'a [u8]` kết hợp cắt chặt theo `total_len` của IPv4 vừa đạt 0 byte cấp phát Heap vừa chặn đứng lỗi đọc tràn vào phần đệm 64 byte của Ethernet.
2. **Bắt tay ba bước, `TIME_WAIT` & Bẫy Nagle + Delayed ACK**: Ba lượt là tối thiểu để đồng bộ số thứ tự hai chiều; `TIME_WAIT` (2×MSL) chỉ giữ bên đóng chủ động nhằm bảo vệ `ACK` cuối và triệt tiêu gói lạc đường; tránh kẹt 40–200 ms bằng cách gom thông điệp ghi một lần hoặc bật `set_nodelay(true)`.
3. **AIMD tạo công bằng không trọng tài**: Nhờ sự bất đối xứng giữa tăng cộng (`+1` mỗi RTT trong pha tránh tắc nghẽn) và giảm nhân (`×0.5` khi mất gói), mọi cặp luồng khởi đầu chênh lệch đều tự hội tụ về chia đều băng thông ($\mathcal{J} \to 1$), trong khi MIMD bảo toàn mãi sự bất bình đẳng.
4. **Phân vai Tổng kiểm tra & CIDR Khớp tiền tố dài nhất**: Tổng bù-1 RFC 1071 rất nhanh nhưng mù trước hoán vị từ 16-bit; Ethernet dùng CRC-32 ở tầng liên kết, TCP dùng thêm pseudo-header khóa chặt cặp IP nguồn/đích, và bộ định tuyến chọn đường đi theo độ dài tiền tố lớn nhất (phá hòa bằng `metric` nhỏ nhất) với bảo vệ dịch bit an toàn ở `/0`, `/31`, `/32`.
5. **Từ DNS tới HTTP/1.1 & Cửa sổ Trượt**: Chuẩn hóa FQDN kèm chặn chu trình CNAME bảo vệ phân giải tên miền; `Content-Length` đóng khung luồng byte TCP để tái sử dụng kết nối `keep-alive` tiết kiệm hàng chục RTT; còn Selective Repeat (SACK) đổi bộ nhớ đệm ở máy nhận lấy hiệu suất băng thông vượt trội so với Go-Back-N.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Mở rộng Máy Trạng thái TCP hỗ trợ cờ `RST` theo RFC 9293)**:
   Sử dụng `TcpState`, `TcpEvent` và `transition` của crate `ch65`:
   - Định nghĩa `pub enum TcpEventV2 { Base(TcpEvent), RecvRst }` và viết hàm `pub fn transition_v2(state: TcpState, event: TcpEventV2) -> Option<TcpState>`.
   - Quy ước theo RFC 9293: ở trạng thái `TcpState::Listen`, gói `RST` bị bỏ qua (giữ nguyên `Some(TcpState::Listen)`); ở `TcpState::Closed`, sự kiện `RST` trả `None` hoặc giữ `Closed`; ở mọi trạng thái đã/đang kết nối (`SynSent`, `SynReceived`, `Established`, `FinWait1`, `FinWait2`, `Closing`, `CloseWait`, `LastAck`, `TimeWait`), nhận `RST` lập tức cắt kết nối về `Some(TcpState::Closed)` mà không qua `TimeWait`.
   - Viết `#[test]` và `fn main()` kiểm chứng tất cả các trạng thái trên và chứng minh mọi sự kiện `Base(...)` vẫn giữ nguyên hành vi của `transition`.

2. **Bài tập 2 (Trung bình — Giao thức Lặp lại Chọn lọc Selective Repeat / SACK & So sánh Go-Back-N)**:
   Sử dụng `TransferResult` và `go_back_n` của crate `ch65`:
   - Viết hàm `pub fn selective_repeat(total: u32, window: u32, lost: &[u32]) -> TransferResult` mô phỏng bộ đệm sắp xếp lại tại máy nhận: khi một gói trong cửa sổ hiện tại bị mất ở lần truyền đầu, các gói đứng sau nó trong cùng cửa sổ vẫn được máy nhận chấp nhận và giữ trong bộ đệm; máy gửi chỉ truyền lại **đúng những gói bị mất**, và cửa sổ chỉ trượt qua đoạn liên tục đã nhận ở đầu hàng. (Nhớ xử lý an toàn biên `total == 0 || window == 0`.)
   - Viết `#[test]` và `fn main()` chứng minh với `10` gói, cửa sổ `4`, mất gói `#2` và `#6`: `selective_repeat` chỉ tốn `12` lần gửi (so với `16` của `go_back_n`) và giao đủ `(0..10)` theo đúng thứ tự.

3. **Bài tập 3 (Nâng cao — Bộ Chia Mạng con CIDR `split_subnet` & Kiểm chứng Định tuyến Khung Dây L2→L7)**:
   Sử dụng `Subnet`, `match_route`, `Ipv4Header`, `TcpHeader`, `TcpFlags`, `HttpRequest`, `encapsulate_wire`, `decapsulate_wire`, `IP_PROTO_TCP` và `NetError` của crate `ch65`:
   - Viết hàm `pub fn split_subnet(root: Subnet, count: u32) -> Result<Vec<Subnet>, NetError>` chia khối `root` thành `count` mạng con đều nhau (kiểm tra `count > 0`, `root.is_canonical()`, tính số bit cần mượn $\lceil \log_2(\text{count}) \rceil$, và từ chối nếu tiền tố mới vượt quá `32`).
   - Sau đó đóng gói một `HttpRequest` `GET /metrics` gửi tới IP máy đầu tiên (`first_host()`) của mạng con thứ 3 (chỉ số 2) qua `encapsulate_wire`, kiểm tra `match_route` định tuyến đúng vào mạng con đó, rồi gọi `decapsulate_wire` và `HttpRequest::parse` để kiểm chứng tính toàn vẹn đầu-cuối L2→L7.

---

### Gợi ý & Lời giải

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Hãy đặt các nhánh khớp `(state, TcpEventV2::RecvRst)` lên **trước** nhánh ủy quyền `(_, TcpEventV2::Base(e)) => transition(state, e)`. Nhờ thứ tự xét từ trên xuống dưới của `match`, `Listen` bỏ qua `RecvRst` còn các trạng thái có kết nối đều rơi ngay về `Closed`, sau đó mọi sự kiện cũ tái sử dụng trọn vẹn `transition` gốc.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TcpEventV2 {
    Base(TcpEvent),
    RecvRst,
}

pub fn transition_v2(state: TcpState, event: TcpEventV2) -> Option<TcpState> {
    match (state, event) {
        (TcpState::Listen, TcpEventV2::RecvRst) => Some(TcpState::Listen),
        (TcpState::Closed, TcpEventV2::RecvRst) => None,
        (_, TcpEventV2::RecvRst) => Some(TcpState::Closed),
        (_, TcpEventV2::Base(e)) => transition(state, e),
    }
}

#[test]
fn exercise_1_rst_resets_connected_states_and_listen_ignores_it() {
    use TcpState::*;
    assert_eq!(transition_v2(Listen, TcpEventV2::RecvRst), Some(Listen));
    assert_eq!(transition_v2(Closed, TcpEventV2::RecvRst), None);
    for st in [
        SynSent,
        SynReceived,
        Established,
        FinWait1,
        FinWait2,
        Closing,
        CloseWait,
        LastAck,
        TimeWait,
    ] {
        assert_eq!(transition_v2(st, TcpEventV2::RecvRst), Some(Closed));
    }
    assert_eq!(
        transition_v2(Closed, TcpEventV2::Base(TcpEvent::ActiveOpen)),
        Some(SynSent)
    );
}

fn main() {
    let next = transition_v2(TcpState::Established, TcpEventV2::RecvRst).unwrap();
    assert_eq!(next, TcpState::Closed);
    println!("Bài tập 1 hoàn tất: RST đưa Established -> {next:?} ngay lập tức!");
}
```
</details>

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Duy trì mảng `received = vec![false; total as usize]` làm bộ đệm sắp xếp lại tại máy nhận, và một `VecDeque<u32>` chứa danh sách các gói mất ở lần gửi đầu tiên. Trong mỗi vòng, chỉ gửi các `seq` trong cửa sổ `[base, min(base + window, total))` mà `!received[seq]`; cuối vòng dùng `while base < total && received[base as usize] { base += 1; }` để trượt cửa sổ qua phần đầu đã liên tục.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
use std::collections::VecDeque;

pub fn selective_repeat(total: u32, window: u32, lost: &[u32]) -> TransferResult {
    if total == 0 || window == 0 {
        return TransferResult {
            delivered: Vec::new(),
            send_count: 0,
        };
    }
    let mut received = vec![false; total as usize];
    let mut send_count = 0usize;
    let mut pending_losses: VecDeque<u32> = lost.iter().copied().collect();
    let mut base = 0u32;

    while base < total {
        for seq in base..(base + window).min(total) {
            if received[seq as usize] {
                continue;
            }
            send_count += 1;
            if pending_losses.front() == Some(&seq) {
                pending_losses.pop_front();
                continue;
            }
            received[seq as usize] = true;
        }
        while base < total && received[base as usize] {
            base += 1;
        }
    }

    TransferResult {
        delivered: (0..total).collect(),
        send_count,
    }
}

#[test]
fn exercise_2_selective_repeat_beats_go_back_n_on_packet_loss() {
    let sr = selective_repeat(10, 4, &[2, 6]);
    let gbn = go_back_n(10, 4, &[2, 6]);
    assert_eq!(sr.delivered, (0..10).collect::<Vec<_>>());
    assert_eq!(sr.send_count, 12);
    assert_eq!(gbn.send_count, 16);
    assert!(selective_repeat(10, 0, &[]).delivered.is_empty());
}

fn main() {
    let sr = selective_repeat(10, 4, &[2, 6]);
    let gbn = go_back_n(10, 4, &[2, 6]);
    assert_eq!(sr.send_count, 12);
    println!(
        "Bài tập 2 hoàn tất: Selective Repeat {} lần gửi vs Go-Back-N {} lần gửi!",
        sr.send_count, gbn.send_count
    );
}
```
</details>

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Tính số bit cần mượn bằng `let borrowed = if count <= 1 { 0 } else { (count - 1).ilog2() + 1 };`. Kiểm tra `new_prefix = root.prefix as u32 + borrowed <= 32` và dùng bước nhảy `step = 1u64 << (32 - new_prefix)` để sinh lần lượt `count` khối con. Dùng `.to_be_bytes()` chuyển `u32` địa chỉ IP đích sang `[u8; 4]` cho `Ipv4Header::new` rồi truyền qua `encapsulate_wire` và `decapsulate_wire`.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
pub fn split_subnet(root: Subnet, count: u32) -> Result<Vec<Subnet>, NetError> {
    if count == 0 {
        return Err(NetError::InvalidSubnet("số mạng con phải >= 1".into()));
    }
    if !root.is_canonical() {
        return Err(NetError::InvalidSubnet(
            "khối CIDR gốc phải có phần bit máy chủ bằng 0".into(),
        ));
    }
    let borrowed = if count == 1 { 0 } else { (count - 1).ilog2() + 1 };
    let new_prefix = root.prefix as u32 + borrowed;
    if new_prefix > 32 {
        return Err(NetError::InvalidSubnet(format!(
            "không đủ bit để chia thành {count} mạng con từ /{}",
            root.prefix
        )));
    }
    let step = 1u64 << (32 - new_prefix);
    let base = root.network_address() as u64;
    Ok((0..count as u64)
        .map(|i| Subnet {
            address: (base + i * step) as u32,
            prefix: new_prefix as u8,
        })
        .collect())
}

#[test]
fn exercise_3_split_subnet_route_and_end_to_end_wire_http() {
    let root = Subnet::try_parse("192.168.1.0/24").unwrap();
    let subs = split_subnet(root, 4).unwrap();
    assert_eq!(subs.len(), 4);
    assert_eq!(Subnet::display(subs[2].network_address()), "192.168.1.128");
    assert_eq!(subs[2].prefix, 26);

    let table = [
        (root, "uplink"),
        (subs[0], "vlan10"),
        (subs[2], "vlan30"),
    ];
    let target_ip = subs[2].first_host().unwrap();
    assert_eq!(match_route(&table, target_ip), Some("vlan30"));

    let req = HttpRequest::new_get("metrics.internal", "/metrics");
    let raw_req = req.encode();
    let ip = Ipv4Header::new([192, 168, 1, 2], target_ip.to_be_bytes(), 64, IP_PROTO_TCP);
    let tcp = TcpHeader::new(50000, 80, 1, 1, TcpFlags::PSH | TcpFlags::ACK, 65535);
    let wire = encapsulate_wire([1; 6], [2; 6], ip, tcp, &raw_req).unwrap();

    let dec = decapsulate_wire(&wire).unwrap();
    let (parsed, _) = HttpRequest::parse(dec.app_payload).unwrap();
    assert_eq!(parsed.path, "/metrics");
    assert_eq!(dec.ip.dst, [192, 168, 1, 129]);
    assert!(split_subnet(Subnet::try_parse("10.0.0.0/31").unwrap(), 4).is_err());
}

fn main() -> Result<(), NetError> {
    let subs = split_subnet(Subnet::try_parse("192.168.1.0/24")?, 4)?;
    let target = subs[2].first_host().unwrap();
    let req = HttpRequest::new_get("metrics.internal", "/metrics").encode();
    let ip = Ipv4Header::new([192, 168, 1, 2], target.to_be_bytes(), 64, IP_PROTO_TCP);
    let tcp = TcpHeader::new(50000, 80, 1, 1, TcpFlags::PSH | TcpFlags::ACK, 65535);
    let frame = encapsulate_wire([1; 6], [2; 6], ip, tcp, &req)?;
    let dec = decapsulate_wire(&frame)?;
    let (parsed, _) = HttpRequest::parse(dec.app_payload)?;
    assert_eq!(parsed.path, "/metrics");
    println!(
        "Bài tập 3 hoàn tất: định tuyến tới {} và giải mã HTTP {} {}!",
        Subnet::display(target),
        parsed.method.as_str(),
        parsed.path
    );
    Ok(())
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Remzi H. Arpaci-Dusseau & Andrea C. Arpaci-Dusseau — *Operating Systems: Three Easy Pieces (OSTEP)*: Lập lịch CPU, Paging (Bélády's Anomaly) & Deadlocks.
2. James F. Kurose & Keith W. Ross — *Computer Networking: A Top-Down Approach*, 8th ed. (Pearson, 2021).
3. IETF Standards — *RFC 9293 (TCP)*, *RFC 5681 (TCP Congestion Control — AIMD)*, *RFC 4632 (CIDR)* & *RFC 1035 (DNS)*.
