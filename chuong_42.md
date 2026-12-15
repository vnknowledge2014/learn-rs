# Chương 42: Tư duy tấn công thực chiến OSCP, Mô hình hóa mối đe dọa & Gia cố bảo mật hệ thống (OSCP Offensive Mindset, Threat Modeling & Hardening)

## Giới thiệu & Mục tiêu học tập

Trong suốt hành trình từ [Chương 37](./chuong_37.md) tới [Chương 41](./chuong_41.md), chúng ta đã đi từ bản đồ không gian địa chỉ ảo, tam đại hiểm họa tham nhũng bộ nhớ, ranh giới chứng minh `unsafe`, tự chế trình quét cổng mạng đa luồng, cho tới phân tích gói tin không sao chép và giải mã tệp thực thi ELF/PE. Tuy nhiên, nắm vững từng kỹ thuật đơn lẻ vẫn chưa đủ để bảo vệ một hệ thống sản xuất trước những kẻ tấn công có tổ chức. Một kỹ sư bảo mật hay lập trình viên hệ thống thực thụ cần hợp nhất hai góc nhìn tưởng chừng đối lập: **tư duy tấn công thực chiến (*Offensive Mindset*)** của chuyên gia kiểm thử xâm nhập để nhìn thấy mọi vết nứt kiến trúc trước khi kẻ xấu chạm tới, và **kỷ luật phòng thủ chiều sâu (*Defense-in-Depth*)** để mỗi vết nứt đơn lẻ nếu bị chọc thủng cũng không thể dẫn tới sụp đổ dây chuyền.

Lịch sử an ninh mạng hiện đại đã nhiều lần trả giá đắt khi một tổ chức chỉ dựa vào "bức tường ngoài" mà bỏ qua mô hình hóa mối đe dọa, gia cố nhị phân và an toàn kênh kề ở tầng mã nguồn:

1. **Chuỗi leo thang sau lỗ hổng ban đầu (*Equifax 2017* & *Capital One 2019*)**: Kẻ tấn công hiếm khi hạ gục một mục tiêu chỉ bằng một cú đấm duy nhất. Trong sự cố rò rỉ dữ liệu hàng trăm triệu hồ sơ tín dụng, điểm đột nhập đầu tiên (*Initial Foothold*) chỉ là một lỗ hổng thực thi mã từ xa ở tầng ứng dụng web biên. Chính vì máy chủ đó mang quá nhiều đặc quyền dư thừa, lưu trữ thông tin xác thực dạng văn bản rõ và thiếu phân tách mạng nội bộ, kẻ tấn công đã dễ dàng chuyển từ một tiến trình web thông thường thành quyền kiểm soát toàn bộ kho dữ liệu nhạy cảm.
2. **Tấn công kênh kề thời gian trên phép so sánh tưởng như vô hại (*Lucky 13 — CVE-2013-0169* & lỗi kiểm tra HMAC bằng `==`)**: Hàng loạt hệ thống xác thực API Token, chữ ký Webhook và triển khai giao thức TLS từng sụp đổ không phải vì thuật toán mã hóa bị phá, mà vì lập trình viên dùng toán tử so sánh chuỗi thông thường (`==` hoặc `memcmp`). Chỉ cần phép so sánh thoát sớm khi gặp byte sai đầu tiên, sự chênh lệch vài nano-giây tích lũy qua hàng chục nghìn phép đo thống kê cho phép kẻ tấn công đoán chính xác từng byte của bí mật mà không cần bẻ khóa hàm băm.
3. **Thảm họa bộ sinh ngẫu nhiên yếu (CWE-338) & tràn số nguyên bản phát hành**: Nhiều hệ thống web và nhị phân mạng trong các bài thi chứng chỉ **OSCP (*Offensive Security Certified Professional*)** lẫn thực tế sản xuất sinh token phiên hoặc mã đặt lại mật khẩu bằng bộ sinh giả ngẫu nhiên thường được gieo mầm (*seed*) từ đồng hồ hệ thống. Kẻ tấn công chỉ cần dò quanh mốc thời gian tạo tài khoản để tái tạo trọn vẹn khóa bí mật của quản trị viên. Tương tự, các chương trình biên dịch chế độ phát hành nhưng tắt kiểm tra tràn số nguyên đã biến một phép tính kích thước bộ đệm tưởng chừng an toàn thành cấp phát thiếu byte và tràn vùng nhớ tự do.

Chứng chỉ **OSCP** là chuẩn mực thực hành khắt khe bậc nhất thế giới về tư duy tấn công: thí sinh bị đặt trước một mạng máy chủ thực tế trong `24` giờ liên tục và phải tự trinh sát bề mặt tấn công, phân tích dịch vụ, giành chỗ đứng ban đầu rồi leo thang tới đặc quyền tối cao (`root` hoặc `SYSTEM`). Khi bạn mang con mắt của người thi OSCP áp vào chính mã nguồn Rust của mình, bạn lập tức nhận ra nơi dữ liệu đi qua **ranh giới tin cậy (*Trust Boundary*)**, chỗ nào thiếu bộ giới hạn tần suất, dòng log nào vô tình phơi bày token bí mật qua `Debug`, hay tùy chọn biên dịch nào đang vô tình tặng thêm mảnh mã máy (*ROP gadget*) cho kẻ khai thác.

Chương cuối cùng của **Chủ đề 7** tổng hợp toàn bộ nền tảng an toàn bộ nhớ từ [Chương 05](./chuong_05.md)–[Chương 08](./chuong_08.md), xử lý lỗi tường minh ở [Chương 11](./chuong_11.md), nguyên tắc *"Parse, don't validate"* ở [Chương 20](./chuong_20.md), giải phẫu bộ nhớ và tham nhũng bộ nhớ tại [Chương 37](./chuong_37.md)–[Chương 39](./chuong_39.md), trinh sát mạng tại [Chương 40](./chuong_40.md)–[Chương 41](./chuong_41.md), đồng thời bắc cầu sang bảo mật Web OSWE ở [Chương 57](./chuong_57.md), nội tại hệ điều hành tại [Chương 64](./chuong_64.md), hàm băm mật mã tại [Chương 70](./chuong_70.md) và toàn bộ chuỗi bài thực hành tấn công/phòng thủ chuyên sâu từ [Chương 98](./chuong_98.md) tới [Chương 111](./chuong_111.md). Mọi thuật ngữ Việt–Anh xuyên suốt bài được chuẩn hóa theo [Bảng thuật ngữ](./GLOSSARY.md).

Mục tiêu học tập của chương này:
- Phân tích chu trình tấn công OSCP bốn giai đoạn từ trinh sát đến leo thang đặc quyền.
- Áp dụng mô hình hóa mối đe dọa STRIDE để định vị ranh giới tin cậy và rủi ro.
- Giải phẫu cơ chế bảo vệ phần cứng ASLR, chính sách trang `W^X` và Stack Canary.
- Cấu hình gia cố nhị phân Rust 2024 qua `Cargo.toml` nhằm thu hẹp diện tích gadget ROP.
- Triển khai so sánh hằng thời gian, nhật ký băm toàn vẹn và bộ giới hạn Brute-Force.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Trước khi đi vào thanh ghi `RIP`, bit trang bảng phân trang và hàm băm mật mã `HMAC-SHA256`, hãy hình dung triết lý **Phòng thủ chiều sâu (*Defense-in-Depth*)** và quy trình tấn công OSCP thông qua mô hình bảo vệ một kho vàng ngân hàng quốc gia kết hợp cùng công việc của thợ mỏ than thế kỷ trước:

```text
┌───────────────────────────────────────────────────────────────────────────────────────────┐
│            HÌNH TƯỢNG HÓA: KHO VÀNG PHÒNG THỦ CHIỀU SÂU & CHIM HOÀNG YẾN HẦM THAN         │
├───────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                           │
│ [LỚP 1: CỔNG DÒ KIM LOẠI & KIỂM TRA CĂN CƯỚC (INPUT WHITELIST & RATE LIMITER)]            │
│   Mọi khách bước vào sảnh phải qua cổng từ lọc hẹp (chỉ chấp nhận ký tự ASCII sạch).      │
│   Ai nhập sai mật mã khóa cửa quá 5 lần trong 60 giây -> chốt an ninh tự động khóa 5 phút │
│                                                                                           │
│ [LỚP 2: ĐỔI BIỂN SỐ PHÒNG MỖI SÁNG (ASLR & PIE - NGẪU NHIÊN HÓA ĐỊA CHỈ BỘ NHỚ)]          │
│   Tên trộm biết bản thiết kế cũ đặt két sắt ở phòng 0x401000. Nhưng sáng nay ngân hàng    │
│   hoán đổi ngẫu nhiên toàn bộ sơ đồ tầng: sảnh chính sang 0x7f9a..., két sang 0x55d2...   │
│                                                                                           │
│ [LỚP 3: CỬA MỘT CHIỀU VẬT LÝ (DEP / NX - CHÍNH SÁCH TRANG W^X)]                           │
│   Phòng lưu trữ giấy tờ (Stack / Heap) được ghi mực thoải mái (RW-), nhưng không bao giờ  │
│   gắn máy thực thi lệnh ở đó. Kẻ gian viết mệnh lệnh lên tờ giấy nháp cũng vô tác dụng!   │
│                                                                                           │
│ [LỚP 4: CHIM HOÀNG YẾN CANH CỬA KÉT (STACK CANARIES - BẢO VỆ NGĂN XẾP)]                   │
│   Thợ mỏ mang chim hoàng yến xuống hầm để phát hiện khí methane trước khi ngạt.           │
│   Trình biên dịch đặt bí mật Canary ngay trước địa chỉ trả về `Saved RIP`:                │
│   Kẻ tràn bộ đệm buộc phải đè chết chú chim này trước -> epilogue gọi __stack_chk_fail!   │
│                                                                                           │
│ [LỚP 5: PHÂN QUYỀN TỐI THIỂU & SỔ NIÊM PHONG CHỐNG SỬA (LEAST PRIVILEGE & AUDIT CHAIN)]   │
│   Nhân viên quét dọn chỉ mở được tủ chổi, không có chìa khóa phòng giám đốc (`root`).     │
│   Mỗi trang nhật ký ra vào đều đóng dấu băm nối tiếp trang trước: xé 1 trang lộ ngay!     │
└───────────────────────────────────────────────────────────────────────────────────────────┘
```

- **Bốn bước đột nhập dinh thự của một chiến binh OSCP**: Nếu coi hệ thống của bạn là một dinh thự kiên cố, một chuyên gia OSCP không bao giờ lao đầu đục tường bê tông ngay từ phút đầu tiên. Ở **Giai đoạn 1 (*Reconnaissance — Trinh sát*)**, người tấn công đi vòng quanh khu phố ghi lại giờ đổi ca của bảo vệ, bảng hiệu nhà thầu lắp đặt hệ thống camera (tương đương thu thập banner, chứng chỉ TLS, thông tin công khai OSINT). Sang **Giai đoạn 2 (*Scanning & Enumeration — Dò quét & Liệt kê*)**, họ đi kiểm tra từng cánh cửa sổ, khe thông gió và ống dẫn nước xem ô nào mở hé, hãng khóa đời nào (như trình quét cổng ở [Chương 40](./chuong_40.md) và bộ giải mã giao thức ở [Chương 41](./chuong_41.md)). Tới **Giai đoạn 3 (*Initial Foothold — Chỗ đứng ban đầu*)**, họ chui qua đúng một cửa sổ bếp quên cài chốt (khai thác một lỗ hổng xác thực yếu hoặc tiêm lệnh đầu vào) để vào đứng bên trong với tư cách nhân viên tập sự cấp thấp. Cuối cùng ở **Giai đoạn 4 (*Privilege Escalation — Leo thang đặc quyền*)**, từ phòng bếp không có quyền mở két sắt, họ lục tìm chùm chìa khóa tổng quản gia để quên trên bàn (lỗi cấu hình quyền `sudo`, nhị phân `SUID`, hay tệp cấu hình dịch vụ cho phép ghi đè) để đoạt toàn quyền quản trị dinh thự.
- **Tại sao so sánh mật khẩu kiểu thông thường giống như nghe tiếng lách cách của ổ khóa số?** Giả sử két sắt có mã gồm `16` vòng số. Nếu ổ khóa cho phép bạn xoay từng vòng từ trái sang phải và hễ sai vòng đầu tiên là đẩy tay nắm bật ra kêu *"cạch"* ngay sau `1` giây, còn đúng `5` vòng đầu thì mãi `5` giây sau mới bật ra, thì một tên trộm kiên nhẫn mang đồng hồ bấm giây không cần thử $256^{16}$ tổ hợp: hắn chỉ cần xoay tối đa `256` lần cho vòng thứ nhất để tìm đúng con số tốn nhiều thời gian hơn phần còn lại, rồi sang vòng thứ hai, thứ ba! So sánh hằng thời gian (*Constant-Time Comparison*) giống như cơ chế khóa hộp đen: dù bạn xoay sai ngay chữ số đầu tiên hay sai ở chữ số cuối cùng, bộ máy bên trong luôn xoay đủ trọn vẹn `16` bánh răng rồi mới phát ra một tiếng trả lời duy nhất vào đúng khoảnh khắc kết thúc.
- **Chim hoàng yến trong hầm than (*Stack Canary*)**: Công nhân mỏ than ngày xưa treo lồng chim hoàng yến cạnh đèn dầu vì hệ hô hấp của chim phản ứng với khí độc không mùi nhanh hơn cơ thể người rất nhiều; thấy chim ngất là cả đội lập tức rút lui trước khi ngạt. Trên ngăn xếp hàm của một chương trình nhị phân, trình biên dịch đặt một giá trị bí mật ngẫu nhiên nằm kẹp ngay giữa biến mảng cục bộ và địa chỉ nhảy về `Saved RIP`. Kẻ tấn công muốn ghi tràn mảng cục bộ để sửa `Saved RIP` theo hướng tuyến tính bắt buộc phải dẫm qua giá trị Canary đó trước; đoạn mã kiểm tra do trình biên dịch chèn ở cuối hàm nhận thấy con số bị đổi khác liền ngắt khẩn cấp tiến trình trước khi lệnh `ret` kịp đưa CPU nhảy sang địa chỉ độc hại.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Tư duy Tấn công OSCP: Chu trình Bốn Giai đoạn & Sự Bất đối xứng của Bề mặt Tấn công

Một quy tắc bất biến trong an ninh mạng thực chiến là **sự bất đối xứng giữa tấn công và phòng thủ**: người phòng thủ phải bịt kín **mọi** điểm yếu trên toàn bộ kiến trúc từ tầng phần cứng, hệ điều hành, trình biên dịch tới từng dòng mã ứng dụng; trong khi kẻ tấn công chỉ cần tìm ra **một chuỗi đường đi duy nhất** nối từ bề mặt công khai tới tài sản cốt lõi. Khi chuyên gia OSCP tiếp cận một mục tiêu, toàn bộ chiến dịch được tổ chức thành bốn giai đoạn tuần tự nhưng thường lặp lại theo vòng xoáy (*pivoting*):

1. **Giai đoạn 1 — Trinh sát (*Reconnaissance*)**: Thu thập thông tin về kiến trúc, tên miền, phiên bản phần mềm, thư viện phụ thuộc và con người vận hành. Trên thực tế, chính các chi tiết tưởng chừng vô hại do kỹ sư phát triển để lại — như tiêu đề phản hồi `Server: nginx/1.18.0`, thông báo lỗi Rust `Debug` lộ chuỗi cấu hình bí mật, hoặc nhị phân phát hành quên gọt bảng ký hiệu (`strip`) làm lộ tên hàm nội bộ — đều thu hẹp đáng kể không gian tìm kiếm của kẻ tấn công ngay trước khi một gói tin khai thác nào được gửi đi.
2. **Giai đoạn 2 — Dò quét & Liệt kê (*Scanning & Enumeration*)**: Biến danh sách giả thuyết thành bản đồ dịch vụ cụ thể. Máy quét cổng xác định các cổng mở như SSH (`22`), HTTP (`80`/`443`), cơ sở dữ liệu (`5432`, `6379`); quá trình thu thập banner (xem [Chương 40](./chuong_40.md)) gắn số hiệu phiên bản chính xác cho từng dịch vụ; phân tích nhị phân ([Chương 41](./chuong_41.md)) soi ra kiến trúc đích và cờ bảo vệ như PIE hay Stack Canary. Trong OSCP, người ta có câu: *"Enumeration is the key"* — hơn `70%` thời gian khai thác thành công đến từ việc liệt kê tỉ mỉ chứ không phải chạy mù quáng các mã khai thác tự động.
3. **Giai đoạn 3 — Chỗ đứng ban đầu (*Initial Foothold*)**: Khai thác một điểm yếu cụ thể trên bề mặt tiếp xúc để đạt quyền thực thi lệnh ở mức người dùng thường (`www-data`, `svc_app`). Các cánh cửa vào phổ biến nhất bao gồm: tiêm lệnh shell/SQL qua đầu vào thiếu lọc chuẩn mực, dùng `==` hoặc PRNG yếu làm lộ token xác thực, tấn công dò mật khẩu không có bộ giới hạn tần suất (*Brute-Force*), hoặc lỗi tham nhũng bộ nhớ (tràn bộ đệm, Use-After-Free như đã phân tích ở [Chương 38](./chuong_38.md)).
4. **Giai đoạn 4 — Leo thang Đặc quyền (*Privilege Escalation*)**: Sau khi vào được máy đích với tài khoản hạn chế, kẻ tấn công liệt kê toàn bộ máy cục bộ để nâng từ tài khoản thường lên quyền tối cao `root`/`SYSTEM` (xem chi tiết động cơ kiểm tra leo thang tại [Chương 102](./chuong_102.md)). Các sai lầm kiến trúc tiếp tay cho giai đoạn này gồm: chạy dịch vụ web dưới quyền `root` thay vì tách tài khoản đặc quyền tối thiểu, cấu hình `sudo` lỏng lẻo, gắn cờ `SUID` lên công cụ có khả năng mở shell, hoặc giữ thông tin bí mật trong nhật ký mà người dùng cấp thấp đọc được.

```text
CHU TRÌNH TẤN CÔNG OSCP 4 GIAI ĐOẠN VS CHỐT CHẶN PHÒNG THỦ CHIỀU SÂU (`ch42`)
──────────────────────────────────────────────────────────────────────────────────────────────
[1. Trinh sát]  ──► [2. Dò quét/Liệt kê] ──► [3. Chỗ đứng ban đầu] ──► [4. Leo thang quyền]
      │                     │                        │                        │
      ▼                     ▼                        ▼                        ▼
 • Giấu thông tin      • Giảm bề mặt cổng       • Whitelist ASCII        • Nguyên tắc quyền
   nhạy cảm (`Debug`     & dịch vụ lắng nghe      chống đồng hình          tối thiểu (`UserRole`
   in [REDACTED])      • Bật `strip = true`     • `constant_time_eq`       + `ResourceAction`)
 • Không lộ secret       trên bản release         + `LoginRateLimiter`   • Nhật ký băm chuỗi
   vào log/crash                                • Safe Rust + `W^X`        chống xóa dấu vết
```

Nhìn vào sơ đồ trên, giá trị lớn nhất của tư duy OSCP đối với kỹ sư phần mềm không nằm ở việc thuộc lòng các câu lệnh tấn công, mà ở khả năng **nghĩ theo đồ thị đường đi (*Attack Path Graph*)**: mỗi biện pháp phòng thủ ở một chốt chặn làm tăng chi phí và xác suất bị phát hiện của kẻ tấn công, đồng thời ngăn một lỗi ở giai đoạn trước biến thành thảm họa toàn hệ thống ở giai đoạn sau.

---

### 2. Mô hình Hóa Mối Đe Dọa STRIDE & Khái niệm Ranh giới Tin cậy (*Trust Boundary*)

Nhiều đội ngũ kỹ thuật nhầm lẫn giữa *kiểm thử xâm nhập cuối dự án* với **Mô hình hóa mối đe dọa (*Threat Modeling*)**. Kiểm thử xâm nhập diễn ra sau khi mã nguồn đã viết xong, khi chi phí sửa một sai lầm kiến trúc có thể đắt gấp hàng chục lần. Ngược lại, **STRIDE** (phương pháp luận do Microsoft phát triển) buộc kỹ sư ngồi xuống **trước khi hoặc trong lúc thiết kế** để vẽ sơ đồ luồng dữ liệu (*Data Flow Diagram — DFD*), đánh dấu rõ mọi **Ranh giới Tin cậy (*Trust Boundary*)** — tức đường ranh nơi dữ liệu chuyển từ vùng không đáng tin cậy (Internet, người dùng, tệp tải lên, tiến trình con) sang vùng tin cậy cao hơn (động cơ xử lý lệnh, kho khóa bí mật, hệ thống nhật ký kiểm toán).

Tại mỗi ranh giới tin cậy, kỹ sư rà soát có hệ thống đủ **6 lớp mối đe dọa STRIDE** để không bỏ sót điểm mù nào:

| Chữ cái | Mối đe dọa (*Threat*) | Thuộc tính bảo mật bị phá vỡ | Kịch bản tấn công OSCP điển hình | Biện pháp kiểm soát trong Rust 2024 (`ch42`) |
|---|---|---|---|---|
| **S** | **Spoofing** (Giả mạo danh tính) | Tính Xác thực (*Authenticity*) | Đoán từng byte API Token qua **Timing Attack**; dò mật khẩu tốc độ cao (*Brute-Force*); tái tạo token phiên từ PRNG seed thời gian (CWE-338). | `constant_time_compare` / `constant_time_eq_fixed`; `LoginRateLimiter` theo đồng hồ đơn điệu; lấy entropy từ OS CSPRNG (`/dev/urandom` / `getrandom`). |
| **T** | **Tampering** (Làm sai lệch dữ liệu) | Tính Toàn vẹn (*Integrity*) | Chèn ký tự shell (`; rm -rf /`), lách bộ lọc bằng ký tự đồng hình Unicode (`\u{0430}dmin`), sửa gói lệnh trên đường truyền hoặc sửa đổi bản ghi lịch sử. | Bộ lọc Whitelist ASCII hẹp (`is_ascii_alphanumeric`); xác thực thông điệp bằng `hmac_sha256` + `constant_time_eq_fixed`; kiểu bất biến. |
| **R** | **Repudiation** (Chối bỏ hành vi) | Tính Không thể chối bỏ (*Non-repudiation*) | Kẻ tấn công sau khi chiếm quyền xóa hoặc sửa đổi nhật ký truy cập để che giấu danh tính và thời điểm xâm nhập. | `AuditLog` nối chuỗi băm `SHA-256` (`entry_hash = H(prev_hash \|\| seq \|\| ...)`), phát hiện tức thì bất kỳ sai lệch nào qua `verify_chain()`. |
| **I** | **Information Disclosure** (Tiết lộ thông tin) | Tính Bảo mật (*Confidentiality*) | In nguyên mật khẩu hoặc master token ra log lỗi qua `#[derive(Debug)]`; đọc vượt biên Heap lộ khóa TLS; rò rỉ giá trị Stack Canary qua chuỗi định dạng. | Kiểu bọc `SecretBytes` che giấu đầu ra `Debug` thành `[REDACTED]` và xóa trắng khi `Drop`; kiểm tra biên lát cắt tự động của Safe Rust. |
| **D** | **Denial of Service** (Từ chối dịch vụ) | Tính Sẵn sàng (*Availability*) | Gửi chuỗi đầu vào dài hàng megabyte làm kiệt quệ CPU/RAM; tạo tràn số nguyên gây panic; **làm tràn chính bảng theo dõi của bộ giới hạn IP** bằng địa chỉ giả mạo. | Giới hạn kích thước đầu vào (`MAX_COMMAND_LEN = 64`), bật `overflow-checks = true`, ràng buộc trần `max_tracked_ips` cho `LoginRateLimiter` và bảo vệ không thu hồi IP đang bị khóa. |
| **E** | **Elevation of Privilege** (Leo thang đặc quyền) | Tính Phân quyền (*Authorization*) | Người dùng `Guest` hoặc `Member` gọi thẳng hàm xoay khóa hoặc chỉnh tường lửa; tràn bộ đệm đè biến cờ `is_admin` hay `Saved RIP`. | Phân cấp `UserRole` (`PartialOrd`/`Ord`) kết hợp `ResourceAction::required_role()` ép quyền tối thiểu; `#![forbid(unsafe_code)]` chặn tràn bộ đệm. |

Hãy chú ý một điểm tinh tế mà các giáo trình sơ cấp hay bỏ qua: **bản thân cơ chế bảo vệ cũng có thể trở thành mục tiêu tấn công DoS thứ cấp!** Ví dụ điển hình nằm ngay ở `LoginRateLimiter` trong bảng STRIDE trên: để chống Brute-Force (mối đe dọa **S**), lập trình viên tạo một `HashMap<String, IpThrottleState>` lưu trạng thái sai mật khẩu theo IP. Nếu kẻ tấn công gửi hàng triệu yêu cầu với địa chỉ IP hoặc header `X-Forwarded-For` ngẫu nhiên khác nhau, một `HashMap` không có giới hạn sức chứa sẽ phình to mãi tới khi tiến trình sập vì hết RAM (**OOM — mối đe dọa D**)! Ngược lại, nếu đặt trần `max_tracked_ips` nhưng chọn chiến lược thu hồi ngây thơ (*xóa bừa mục cũ nhất theo FIFO*), kẻ tấn công chỉ cần khóa IP thật của mình sau `5` lần thử sai rồi bắn `max_tracked_ips` yêu cầu từ IP giả để **đẩy IP của chính mình ra khỏi bảng khóa**, xóa sạch lệnh trừng phạt! Trong `code/ch42/src/main.rs`, hàm `reclaim_expired_or_unlocked` giải quyết trọn vẹn bài toán hai mặt này: chỉ thu hồi các IP **chưa bị khóa hoặc đã hết hạn khóa**, tuyệt đối giữ nguyên các IP đang trong thời gian khóa, và trả về `RateLimiterCapacityReached` nếu toàn bộ bảng đều là IP đang bị khóa thật sự.

Để lượng hóa mức độ ưu tiên trong `ThreatModel`, ta sử dụng hai kiểu bọc kiểm chứng đầu vào `RiskRating` (`1..=5` cho xác suất `likelihood` và mức tác động `impact`), tính điểm rủi ro $R = \text{likelihood} \times \text{impact} \in [1, 25]$, ánh xạ sang bốn cấp `Severity` (`Low`, `Medium`, `High`, `Critical`), và kiểm toán tự động xem có nhóm STRIDE nào đang bị bỏ quên hoàn toàn (`unaddressed_categories`) hay không.

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Một dịch vụ xác thực sử dụng `SecurityGateEngine` đặt phía sau một máy chủ Reverse Proxy. Kỹ sư phát triển bổ sung thêm bảng theo dõi lỗi đăng nhập `HashMap<String, IpThrottleState>` (chặn 5 lần sai/60 giây), lấy chuỗi khóa IP trực tiếp từ tiêu đề HTTP `X-Forwarded-For` do client gửi lên, và in toàn bộ cấu trúc cấu hình (chứa `master_token: Vec<u8>`) ra nhật ký khởi động bằng `println!("{engine:?}")`. Hãy chỉ ra **ba lỗ hổng thuộc ba nhóm STRIDE khác nhau** trong thiết kế trên và cách khắc phục chuẩn mực:

- **Phân tích**:
  1. **Nhóm S (Spoofing) — Tin cậy mù quáng `X-Forwarded-For` vượt ranh giới tin cậy**: Client bên ngoài hoàn toàn có thể tự điền giá trị giả như `X-Forwarded-For: 1.2.3.4` thay đổi liên tục qua từng yêu cầu HTTP. Nếu lấy nguyên chuỗi đó làm khóa cho `LoginRateLimiter`, kẻ tấn công dễ dàng vô hiệu hóa cơ chế khóa IP và dò mật khẩu không giới hạn. *Khắc phục*: Chỉ trích xuất IP nguồn từ kết nối TCP thực tế của Reverse Proxy đáng tin cậy hoặc lấy đúng IP do lớp proxy cuối cùng nối thêm ở phía tin cậy.
  2. **Nhóm D (Denial of Service) — Bảng `HashMap` không giới hạn kích thước**: Khi kết hợp với việc thay đổi khóa IP giả liên tục, mỗi yêu cầu cấp phát một mục mới trong `HashMap`, làm bộ nhớ tăng vô hạn tới lúc sập `OOM`. *Khắc phục*: Áp đặt trần `max_tracked_ips` và thuật toán thu hồi bảo vệ IP đang bị khóa như trong `LoginRateLimiter` của `ch42`.
  3. **Nhóm I (Information Disclosure) — Lộ khóa bí mật qua `#[derive(Debug)]`**: Nếu `master_token` lưu trực tiếp dạng `Vec<u8>` trên cấu trúc có `#[derive(Debug)]`, mọi câu lệnh ghi log `{engine:?}` hoặc thông báo lỗi chứa cấu trúc đó sẽ in nguyên danh sách byte khóa chủ ra tệp nhật ký văn bản thuần. *Khắc phục*: Bọc dữ liệu nhạy cảm vào `SecretBytes` tự cài `fmt::Debug` in `[REDACTED; N bytes]`.
</details>

---

### 3. Ba Lớp Giáp Phần cứng & Hệ điều hành: ASLR/PIE, DEP/NX (`W^X`), Stack Canaries & Giới hạn Thực tế

Khi lập trình bằng C/C++ hoặc liên kết với thư viện ngoại lai (`unsafe` / FFI ở [Chương 39](./chuong_39.md)), ranh giới an toàn bộ nhớ tĩnh của ngôn ngữ không còn che chở toàn bộ tiến trình nữa. Lúc này, phần cứng CPU và nhân hệ điều hành kích hoạt ba lớp phòng thủ nhị phân kinh điển. Hiểu sâu cách chúng vận hành — và **cách kẻ tấn công OSCP vượt mặt từng lớp nếu đứng một mình** — giúp bạn hiểu vì sao phải bật đủ cả ba lớp cùng lúc.

```text
GIẢI PHẪU KHUNG NGĂN XẾP x86-64 CÓ STACK CANARY, CHÍNH SÁCH W^X & ASLR
──────────────────────────────────────────────────────────────────────────────────────────
Địa chỉ CAO (ví dụ 0x7fff_e4a2_1040 — ngẫu nhiên hóa mỗi lần chạy nhờ ASLR!)
  ┌────────────────────────────────────────────────────────────────────────────┐
  │ Saved RIP (8B)   : 0x0000_55a3_1840_21f0 (trỏ vào .text đã trượt theo PIE) │ ◄─ Đích ROP!
  ├────────────────────────────────────────────────────────────────────────────┤
  │ Saved RBP (8B)   : 0x0000_7fff_e4a2_1080                                   │
  ├────────────────────────────────────────────────────────────────────────────┤
  │ Stack Canary (8B): 0x9a8b_7c6d_5e4f_3a00 (nạp từ TLS fs:0x28 lúc prologue) │ ◄─ Byte thấp 0x00!
  ├────────────────────────────────────────────────────────────────────────────┤
  │ Local buf[16]    : [ 0..15 ]  ◄── Quyền trang Stack: [R W -] (Cấm X - DEP!)│
  └────────────────────────────────────────────────────────────────────────────┘
Địa chỉ THẤP (Hướng ghi đè của `strcpy` / `gets`: TỪ THẤP LÊN CAO ▲)

  Luồng chặn đứng tràn bộ đệm của Stack Canary:
  1. Payload 20 byte tràn từ `buf[0..16]` lên đè 4 byte đầu của `Stack Canary`.
  2. Hàm kết thúc, mã epilogue do trình biên dịch chèn nạp lại bản gốc từ `fs:0x28`:
       mov rax, QWORD PTR [rbp-0x8]
       xor rax, QWORD PTR fs:0x28
       jne __stack_chk_fail        <── Phát hiện sai khác -> ABORT trước khi chạy `ret`!
```

Hãy phân tích chi tiết cơ chế kỹ thuật và lỗ hổng vượt mặt của cả ba lớp giáp:

1. **ASLR (*Address Space Layout Randomization*) & PIE (*Position-Independent Executable*)**:
   - **Cơ chế**: Mỗi khi nhân hệ điều hành nạp tiến trình qua lời gọi `execve`, nhân cộng một độ dịch ngẫu nhiên (*ASLR slide*) vào địa chỉ nền của Stack, Heap, vùng ánh xạ bộ nhớ `mmap` và các thư viện chia sẻ (`libc.so`). Tuy nhiên, bản thân mã lệnh thực thi chính (`.text`) của chương trình chỉ di chuyển được địa chỉ nếu tệp nhị phân được biên dịch dưới dạng **PIE** (`-C relocation-model=pic` — mặc định bật trên đa số mục tiêu Linux/macOS hiện đại của Rust). Trên Linux 64-bit, độ hỗn loạn (*entropy*) mặc định của vùng ánh xạ người dùng thường đạt từ `28` đến `32` bit (`mmap_rnd_bits`), tạo ra hàng trăm triệu vị trí khởi đầu khả dĩ.
   - **Điểm mù kinh điển**: Thứ nhất, nếu nhị phân **không bật PIE**, toàn bộ phân đoạn `.text` nằm chết cứng ở địa chỉ cố định (như `0x400000` trên Linux x86-64). Kẻ tấn công OSCP không cần biết vị trí Heap hay `libc`: chúng chỉ cần ghép chuỗi từ các **ROP gadget** nằm ngay trong `.text` cố định của chính nhị phân đó! Thứ hai, ASLR **không mã hóa dữ liệu** và chỉ giấu *vị trí*: chỉ cần chương trình tồn tại một lỗ hổng **Info Leak** (như lỗi Format String `%p` hoặc đọc vượt biên Heartbleed ở [Chương 38](./chuong_38.md)) làm rò rỉ **duy nhất một con trỏ** nằm trong `.text` hoặc `libc`, kẻ tấn công trừ đi khoảng cách cố định (*offset*) để tính ra địa chỉ nền thực tế và **vô hiệu hóa hoàn toàn ASLR** trong đúng phiên chạy đó!

2. **DEP / NX (*Data Execution Prevention / No-Execute* — Chính sách $W \oplus X$)**:
   - **Cơ chế**: Ở cấp phần cứng, bộ quản lý bộ nhớ **MMU** (*Memory Management Unit*) đọc bit **NX** (bit thứ `63` trong mục bảng trang PTE trên kiến trúc x86-64 khi bật `EFER.NXE`, hoặc bit `UXN`/`PXN` trên ARM64). Nguyên tắc vàng của chính sách **$W \oplus X$ (*Write XOR Execute*)** là một trang bộ nhớ không bao giờ được phép mang đồng thời cả quyền Ghi ($W$) lẫn quyền Thực thi ($X$). Phân đoạn mã lệnh `.text` chỉ có quyền `R-X`; còn Stack, Heap và `.data`/`.bss` bắt buộc chỉ có quyền `RW-`. Ngay khoảnh khắc thanh ghi con trỏ lệnh `RIP` trỏ vào một trang có bit `NX = 1`, CPU từ chối giải mã lệnh và phát sinh ngay ngoại lệ phần cứng `#PF` (*Page Fault*), buộc nhân kết thúc tiến trình với tín hiệu `SIGSEGV`.
   - **Điểm mù & sự ra đời của ROP**: DEP/NX tiêu diệt hoàn toàn kỹ thuật sơ khai *"tiêm shellcode lên Stack rồi nhảy thẳng vào đó"*. Nhưng kẻ tấn công không cần nạp byte lệnh mới nữa: chúng dùng **ROP (*Return-Oriented Programming*)** — lợi dụng hàng nghìn đoạn mã hợp lệ vốn đã nằm sẵn trong vùng `R-X` (`.text` và `libc`) kết thúc bằng lệnh `ret`, xếp chồng danh sách địa chỉ các mảnh ngắn (*gadgets*) lên Stack để xâu chuỗi thành lời gọi hệ thống `execve` hoặc `mprotect`. Đó cũng là lý do các công cụ biên dịch JIT (như V8 hay Wasmtime) phải cực kỳ cẩn trọng: cấp phát vùng nhớ `RW-` để ghi mã JIT, sau đó gọi `mprotect` đổi sang `R-X` chứ tuyệt đối không để trang `RWX` tồn tại thường trực.

3. **Stack Canaries (`-fstack-protector-strong`)**:
   - **Cơ chế**: Khác với ASLR hay NX do nhân hệ điều hành và MMU điều khiển, **Stack Canary là mã do trình biên dịch tự động chèn vào phần mở đầu (*prologue*) và phần kết thúc (*epilogue*) của hàm**, không phải cơ chế tự động của CPU. Khi tiến trình khởi động, nhân truyền một giá trị ngẫu nhiên vào vùng nhớ cục bộ của luồng (*Thread-Local Storage — TLS*, thanh ghi phân đoạn `fs:0x28` trên Linux x86-64). Khi một hàm có chứa mảng byte cục bộ được gọi, prologue sao chép giá trị này đặt ngay dưới `Saved RBP` và `Saved RIP`. Đặc biệt, các trình biên dịch hiện đại thường ép byte thấp nhất của Canary bằng **`0x00` (*Terminator Canary*)** để các hàm xử lý chuỗi C kết thúc bằng null như `strcpy` phải dừng sao chép ngay khi chạm tới byte đầu tiên của Canary! Trước khi thực thi lệnh `ret`, epilogue dùng phép `xor` so lại giá trị Canary trên Stack với bản gốc tại `fs:0x28`; nếu khác nhau, nó rẽ nhánh sang `__stack_chk_fail` và chấm dứt tiến trình ngay lập tức.
   - **Hai lỗ hổng vượt mặt trong thực chiến OSCP**: Stack Canary chỉ bắt được **kiểu ghi tràn tuyến tính liên tiếp** đi ngang qua vị trí của Canary. Nó **bị vô hiệu hóa** trong hai tình huống: (1) Nếu có lỗ hổng đọc rò rỉ Stack (như lỗi Format String đọc con trỏ vị trí thứ `11` trên ngăn xếp ở [Chương 38](./chuong_38.md)) giúp kẻ tấn công đọc được giá trị Canary thật rồi ghi trả lại đúng giá trị đó vào payload tràn bộ đệm; hoặc (2) Nếu có lỗ hổng **ghi tùy ý (*Write-What-Where*)** qua con trỏ hoặc chỉ số mảng tính sai cho phép ghi thẳng lên `Saved RIP` / con trỏ hàm / `vtable` trên Heap mà **nhảy cóc qua hoàn toàn ô nhớ chứa Canary**!

---

### 4. Gia cố Nhị phân Rust 2024 qua `Cargo.toml` & Ranh giới `#![forbid(unsafe_code)]`

Mặc dù Safe Rust đã loại bỏ triệt để tràn bộ đệm và *Use-After-Free* ngay ở tầng ngôn ngữ, một sản phẩm Rust thực chiến vẫn thường liên kết với mã C/C++ (như `openssl`, `sqlite`, `libc`), chạy trên các hệ điều hành thực tế và phải đối diện với bài toán hiệu năng lẫn kích thước bề mặt tấn công nhị phân. Cấu hình hồ sơ phát hành `[profile.release]` trong `Cargo.toml` kết hợp cùng thuộc tính cấp crate là lớp gia cố không thể thiếu:

```toml
[profile.release]
opt-level = 3            # Tối ưu hóa tốc độ tối đa cho mã máy phát hành
lto = true               # Link-Time Optimization: hợp nhất & loại bỏ mã chết toàn crate
codegen-units = 1        # Gom thành 1 đơn vị sinh mã để LTO cắt tỉa tối đa gadget thừa
panic = "abort"          # Dừng ngay lập tức khi panic, xóa bỏ toàn bộ hạ tầng Stack Unwinding
overflow-checks = true   # Bắt buộc giữ kiểm tra tràn số nguyên ngay cả ở chế độ Release!
strip = true             # Gọt bỏ bảng ký hiệu (.symtab/.strtab): làm khó phân tích, KHÔNG chặn được dịch ngược
```

Hãy phân tích sâu bản chất kỹ thuật và **những đánh đổi thực chiến** đằng sau từng tùy chọn gia cố trên — phần mà hàm `audit_hardening_profile` trong `code/ch42/src/main.rs` thực hiện kiểm toán tự động:

1. **`panic = "abort"` vs Mặc định `panic = "unwind"`**:
   Ở cấu hình mặc định của Cargo, khi xảy ra `panic!`, Rust kích hoạt **cuộn ngược ngăn xếp (*Stack Unwinding*)**: đi ngược từng khung hàm trong luồng, tra cứu bảng siêu dữ liệu DWARF (`.eh_frame` / `.gcc_except_table`) và nhảy vào các khối dọn dẹp (*landing pads*) để gọi `Drop::drop` cho mọi biến cục bộ trước khi thoát luồng. Cơ chế này đòi hỏi trình biên dịch phải sinh ra hàng loạt đoạn mã dọn dẹp và lệnh kết thúc `ret`/nhảy gián tiếp rải rác khắp tệp nhị phân. Khi chuyển sang `panic = "abort"`, tiến trình gọi `abort()` ngay lập tức để hệ điều hành thu hồi tài nguyên, giúp **giảm mạnh kích thước nhị phân** (thường `10%–25%`), **loại bỏ đáng kể mật độ ROP gadget**, và đóng luôn bề mặt tấn công xoay quanh trạng thái nửa vời khi unwinding đi qua ranh giới FFI. *Đánh đổi*: Bạn không thể dùng `std::panic::catch_unwind` để bắt hoảng loạn bên trong tiến trình được nữa (mọi panic sẽ giết cả tiến trình — phù hợp với kiến trúc dịch vụ *"chết nhanh để bộ giám sát systemd/Kubernetes khởi động lại sạch sẽ"*).

2. **`overflow-checks = true` — Đóng cửa sổ lỗ hổng Tràn Số nguyên (*Integer Wraparound*)**:
   Một hiểu lầm cực kỳ phổ biến về Rust là *"Rust luôn panic khi tràn số nguyên"*. Sự thật hoàn toàn khác: Rust **chỉ bật** kiểm tra tràn số nguyên ở chế độ biên dịch gỡ lỗi (`dev` / `test`). Ở chế độ phát hành mặc định (`--release`), phép toán `+`, `-`, `*` trên số nguyên **âm thầm quay vòng (*two's complement wrapping*)** để tối ưu tốc độ! Nếu một lập trình viên viết phép tính kích thước `let total = header_len + payload_len;` bằng `usize` để cấp phát vùng đệm hoặc kiểm tra hạn mức mà `header_len + payload_len` quay vòng về một số rất nhỏ, kiểm tra điều kiện `total <= MAX_LIMIT` sẽ lọt qua dễ dàng! Bật `overflow-checks = true` buộc trình biên dịch giữ nguyên các lệnh kiểm tra cờ tràn (`jo` trên x86-64), biến lỗi tràn ngầm thành `panic!` dừng an toàn. Trong những vòng lặp mật mã hoặc hàm băm như `sha256` ở `code/ch42/src/main.rs` nơi phép cộng modulo $2^{32}$ là **chủ ý toán học**, ta luôn phải viết tường minh `.wrapping_add(...)` và `.wrapping_mul(...)` để không bị `overflow-checks` báo lỗi nhầm.

3. **`lto = true` + `codegen-units = 1` & `#![forbid(unsafe_code)]`**:
   Bật **LTO (*Link-Time Optimization*)** trên một đơn vị sinh mã duy nhất (`codegen-units = 1`) cho phép trình liên kết nhìn xuyên ranh giới mọi crate phụ thuộc, loại bỏ toàn bộ hàm không dùng tới (*dead code elimination*) và nội tuyến các hàm kiểm tra an toàn — vừa tăng tốc thực thi, vừa thu hẹp kho *ROP gadget* trong `.text`. Song song đó, đặt **`#![forbid(unsafe_code)]`** ở dòng đầu tiên của `src/main.rs` hoặc `src/lib.rs` tạo ra cam kết cứng ở cấp trình biên dịch: khác với `#![deny(unsafe_code)]` (vẫn có thể bị một hàm con dùng `#[allow(unsafe_code)]` lách luật), `forbid` **nghiêm cấm vĩnh viễn** mọi khối `unsafe` trong toàn bộ crate.

4. **`strip = true` — Lợi ích Thật vs Ngộ nhận Bảo mật (*Security through Obscurity*)**:
   Tùy chọn `strip = true` cắt bỏ bảng ký hiệu (`.symtab`, `.strtab`) và thông tin gỡ lỗi DWARF khỏi tệp thực thi cuối cùng. Lợi ích thực tế là tệp nhẹ hơn nhiều và công cụ như `nm` hay `objdump` không hiển thị tên hàm gợi ý (như `verify_master_token` hay `decrypt_license`) cho người dò xét sơ bộ. **Tuy nhiên, `strip` tuyệt đối KHÔNG ngăn được dịch ngược!** Toàn bộ mã máy hợp lệ trong `.text`, chuỗi hằng trong `.rodata` (như thông báo lỗi hay hằng số SHA-256) và bảng ký hiệu động kết nối với `libc` vẫn nằm nguyên vẹn để Ghidra hoặc IDA Pro tái dựng đồ thị điều khiển (*CFG*). Vì thế, trong mô hình đánh giá gia cố, `strip` chỉ là lớp làm chậm và giảm kích thước, **không bao giờ thay thế** cho kiểm soát truy cập hay mật mã học chuẩn mực. Trong vận hành chuyên nghiệp, các đội SRE thường dùng `split-debuginfo` để giữ bản ký hiệu riêng tư phục vụ giải mã *crash dump* khi xảy ra sự cố mà vẫn phát hành nhị phân gọn nhẹ ra ngoài.

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Một đội kỹ thuật phát hành nhị phân Rust dịch vụ thanh toán với cấu hình: `overflow-checks` để mặc định (tắt trong `release`), `panic = "unwind"`, `strip = true`, và liên kết một thư viện giải nén C qua FFI trong một phân vùng bộ nhớ có quyền `RWX` do lập trình viên tự cấp phát bằng `mmap`. Khi kiểm thử bảo mật, báo cáo ghi nhận hai vấn đề nghiêm trọng. Hãy phân tích:
1. Tại sao dù đã bật `strip = true` và `ASLR`, kẻ tấn công vẫn có thể dựng chuỗi khai thác hoặc làm sai lệch phép tính hạn mức giao dịch?
2. Việc tắt `overflow-checks` trong bản `release` tác động thế nào nếu hàm tính phí viết `let total = base_fee + extra_fee;` bằng `u64` thông thường, và khác biệt gì so với dùng `checked_add`?

- **Phân tích**:
  1. Trước hết, phân vùng `mmap` mang quyền **`RWX` vi phạm thẳng chính sách DEP/NX ($W \oplus X$)** — tạo ra khoảng sân cho phép kẻ tấn công thông qua lỗ hổng trong thư viện C FFI ghi trực tiếp shellcode vào vùng nhớ đó rồi nhảy tới thực thi mà không cần quan tâm tới `strip = true`. Thứ hai, `strip = true` chỉ xóa tên hàm ở bảng `.symtab`, không xóa mã máy hay hằng số chuỗi và không ngăn chặn việc khai thác lỗi bộ nhớ trong thư viện C; trong khi `panic = "unwind"` vẫn giữ lại hàng loạt bảng DWARF và gadget dọn dẹp ngăn xếp.
  2. Trong bản `release`, mặc định Rust dùng phép cộng quay vòng (*wrapping*). Nếu `base_fee = u64::MAX - 10` và `extra_fee = 50`, phép cộng `base_fee + extra_fee` không báo lỗi mà âm thầm quay vòng về `39`! Kẻ tấn công lợi dụng ngay khe hở này để vượt qua bước kiểm tra số dư hoặc cấp phát thiếu bộ đệm trước khi sao chép sang FFI. Ngược lại, bật `overflow-checks = true` sẽ kích hoạt `panic!` an toàn (hoặc tốt nhất trong logic nghiệp vụ là dùng **`checked_add` trả về `Option`/`Result`** để xử lý từ chối giao dịch nhẹ nhàng mà không đánh sập cả tiến trình).
</details>

---

### 5. Lập trình Phòng thủ Thời gian Chạy: Kênh kề Thời gian, Bí mật `SecretBytes`, Entropy CSPRNG & Nhật ký Bất biến

Bên cạnh lớp vỏ hệ điều hành và cờ trình biên dịch, chiến trường khốc liệt nhất của một hệ thống an toàn nằm ngay trong logic xử lý dữ liệu thời gian chạy. Dựa trên nền tảng crate `code/ch42/src/main.rs`, hãy phân tích bốn trụ cột kỹ thuật cốt lõi mà mọi kỹ sư hệ thống Rust phải nắm vững tận gốc:

#### 5.1. Tấn công Kênh kề Thời gian (*Timing Attack*) & Giới hạn Thực tế của Rust/LLVM

Khi viết `if provided_token == secret_token`, lát cắt `&[u8]` thực hiện vòng lặp so sánh từng byte (hoặc nhiều byte một lần qua thanh ghi vector SIMD ở các hàm `memcmp` tối ưu). Ngay khi phát hiện cặp byte khác nhau đầu tiên tại vị trí `i`, lệnh nhảy điều kiện thoát sớm lập tức trả về `false`. Độ chênh lệch thời gian giữa `i = 0` và `i = 15` chỉ vào khoảng một vài nano-giây trên CPU, nhưng qua mạng LAN hoặc bằng cách gửi lặp lại hàng nghìn yêu cầu đo phân phối thống kê (như thuật toán kiểm định giả thuyết `Welch's t-test` trong bộ công cụ `dudect`), kẻ tấn công hoàn toàn lọc được nhiễu mạng để khôi phục chính xác từng byte bí mật.

```text
SO SÁNH THÔNG THƯỜNG (`==`) VS SO SÁNH HẰNG THỜI GIAN (`constant_time_eq_fixed`)
────────────────────────────────────────────────────────────────────────────────────────────
Bí mật thực:  [ 'O', 'S', 'C', 'P', '_', 'K', 'E', 'Y' ]

1. Toán tử `==` (Thoát sớm -> Lộ vị trí byte sai qua thời gian!):
   • Thử "Xxxxxxxx" ──► Dừng ngay tại i = 0!  (Thời gian: ~1 đơn vị)
   • Thử "OSCP_xxx" ──► Duyệt i = 0..5 rồi dừng tại i = 5! (Thời gian: ~6 đơn vị -> LỘ!)

2. Hàm `constant_time_eq_fixed` (`acc |= a[i] ^ b[i]` -> Không nhánh rẽ dữ liệu!):
   • Thử "Xxxxxxxx" ──► Duyệt trọn 8 byte: i = 0,1,2,3,4,5,6,7 -> kiểm tra `acc == 0` 1 lần!
   • Thử "OSCP_xxY" ──► Duyệt trọn 8 byte: i = 0,1,2,3,4,5,6,7 -> kiểm tra `acc == 0` 1 lần!
   • Lưu ý Length Oracle: `constant_time_compare` (độ dài động) vẫn thoát sớm nếu `a.len() != b.len()`.
     Để ẩn cả độ dài, hãy băm hoặc tính MAC cố định 32 byte rồi mới so bằng `constant_time_eq_fixed`!
```

Hai chân lý thực chiến quan trọng về lập trình hằng thời gian trong Rust:
- **Ẩn cả độ dài bằng thẻ MAC độ dài cố định**: Hàm `constant_time_compare(&[u8], &[u8])` trong `ch42` trả về `false` ngay khi `a.len() != b.len()`. Nếu độ dài token cố định hoặc công khai (như mã API `32` byte), hành vi này chấp nhận được; nhưng nếu bản thân *độ dài* mật khẩu/bí mật cần giấu kín, hãy tính `hmac_sha256(key, input)` rồi so sánh kết quả bằng `constant_time_eq_fixed::<32>` vốn **không chứa một nhánh rẽ nào** phụ thuộc đầu vào.
- **Sự thật khắc nghiệt về trình tối ưu hóa LLVM**: Ngôn ngữ Rust và bộ sinh mã hậu kỳ **LLVM không có bất kỳ lời hứa chuẩn hóa nào bảo đảm giữ nguyên tính hằng thời gian** của mã nguồn C/Rust sau khi tối ưu! Với `opt-level = 3`, LLVM hoàn toàn có quyền nhìn thấy biến tích lũy `acc` rồi tự động biến vòng lặp `for i in 0..N { acc |= a[i] ^ b[i]; }` thành lệnh nhảy thoát sớm hoặc câu lệnh rẽ nhánh phụ thuộc dữ liệu nhằm tăng tốc độ trung bình. Hàm `std::hint::black_box` chỉ đóng vai trò gợi ý trình biên dịch không loại bỏ giá trị qua phép tối ưu hóa tĩnh, **không phải một bảo đảm phần cứng hay ngôn ngữ**. Vì thế, các hệ thống mật mã sản xuất bắt buộc phải dùng crate chuyên dụng như **`subtle`** (`ConstantTimeEq`, vốn cài đặt các hàng rào tối ưu hóa cấp thấp và kiểm tra bằng hợp ngữ đầu ra) hoặc `ring::constant_time`, và kiểm toán thực nghiệm bằng `dudect`.

#### 5.2. Bảo vệ Bí mật Trong Bộ nhớ: `SecretBytes`, Redaction `Debug` & Bài toán Dead-Store Elimination

Một lỗ hổng **Information Disclosure** diễn ra hàng ngày trên thực tế là lập trình viên lưu khóa API hoặc mật khẩu dưới dạng `String` hay `Vec<u8>` trong một `struct` cấu hình có `#[derive(Debug)]`. Khi hệ thống gặp lỗi bất thường và ghi nhật ký `{config:?}`, toàn bộ khóa bí mật bị xả thẳng vào hệ thống thu thập log tập trung (Elasticsearch, Datadog, stdout). Kiểu bọc `SecretBytes` trong `code/ch42/src/main.rs` ngăn chặn nguy cơ này bằng cách **cài đặt thủ công `fmt::Debug` chỉ in ra `"SecretBytes([REDACTED; N bytes])"`**.

Chiều bảo vệ thứ hai là **xóa trắng bộ nhớ khi `Drop` (*Zeroization*)**: nếu một khóa bí mật nằm trên Heap hoặc Stack không được ghi đè bằng `0` trước khi giải phóng, tiến trình khác hoặc bản sao bộ nhớ (*core dump* / lỗ hổng Heartbleed đọc vùng Heap chưa xóa) có thể đọc lại nguyên vẹn khóa cũ. Trong Safe Rust (`#![forbid(unsafe_code)]`), ta dùng `self.bytes.fill(0); black_box(self.bytes.as_slice());` để minh họa cơ chế ngăn trình biên dịch thực hiện **Loại bỏ Phép ghi Chết (*Dead-Store Elimination — DSE*)** — vì nếu không có `black_box` hoặc ghi volatile, LLVM thấy vùng nhớ sắp bị giải phóng không bao giờ được đọc lại nữa liền **xóa sạch luôn vòng lặp ghi `0`** để tối ưu hiệu năng! Trong mã sản xuất đòi hỏi mức bảo đảm tuyệt đối, hãy dùng crate **`zeroize`** (vốn dùng `ptr::write_volatile` và rào chắn bộ nhớ biên dịch để khóa chặt hành vi xóa trắng).

#### 5.3. Entropy Hệ điều hành (CSPRNG) vs Bộ sinh Giả ngẫu nhiên Yếu (CWE-338)

Trong [Chương 40](./chuong_40.md), chúng ta đã sử dụng `SplitMix64` để xáo trộn thứ tự cổng mạng nhằm tránh luật phát hiện quét tuần tự của IDS. Ở bài toán xáo trộn cổng đó, tính **tất định tái lập từ `seed`** là ưu điểm vàng. Thế nhưng, mang tư duy dùng PRNG thường (như `SplitMix64`, `rand()` của C, `Math.random()` của JS, hoặc tự gieo mầm bằng `SystemTime` / `PID`) sang sinh **khóa bí mật, session token, salt hay CSRF token** lại là lỗ hổng chí mạng **CWE-338**: chỉ cần kẻ tấn công biết hoặc dò thử khoảng thời gian bạn tạo token (ví dụ trong cửa sổ `±3600` giây quanh thời điểm đăng ký tài khoản), chúng tái tạo lại trọn vẹn không gian hạt giống chỉ trong vài mili-giây!

Khóa mật mã thực thụ bắt buộc phải lấy từ **CSPRNG (*Cryptographically Secure Pseudo-Random Number Generator*)** do nhân hệ điều hành nuôi bằng nguồn hỗn loạn vật lý (nhiễu nhiệt phần cứng, thời điểm ngắt đĩa/mạng, lệnh `RDRAND` trộn qua hàm mật mã): trên Linux/macOS/Unix là lời gọi hệ thống `getrandom(2)` hoặc đọc tệp thiết bị **`/dev/urandom`** (như hàm `read_os_entropy` được gắn cờ `#[cfg(unix)]` trong `ch42`); trên Windows là API `BCryptGenRandom`. Trong dự án thực tế đa nền tảng, crate `getrandom` bọc thống nhất các lời gọi hệ điều hành này thành một giao diện an toàn duy nhất. (Ghi chú an toàn đa nền tảng: theo quy ước CI của repo tại `AGENTS.md` §2, mọi mã và bài test đọc `/dev/urandom` phải gắn `#[cfg(unix)]` / `#[cfg(all(test, unix))]` để bộ kiểm thử trên `windows-latest` biên dịch và chạy sạch sẽ.)

#### 5.4. Nhật ký Kiểm toán Chuỗi Băm `SHA-256` & Chống Brute-Force bằng Đồng hồ Đơn điệu

Để bịt nốt hai lỗ hổng **Repudiation (R)** và **Spoofing/DoS (S/D)** trong bảng STRIDE, động cơ `SecurityGateEngine` kết hợp hai cơ chế thuần `std`:
- **`AuditLog` nối chuỗi băm `SHA-256`**: Mỗi hành động quan trọng (`auth_token`, `auth_locked`, `rotate_keys`, `modify_firewall`) sinh ra một `AuditRecord` có trường `prev_hash` bằng đúng `entry_hash` của bản ghi liền trước, và `entry_hash = sha256(prev_hash || seq || timestamp || role || allowed || actor || action)`. Kẻ tấn công nếu muốn sửa trường `allowed` từ `false` thành `true` hoặc xóa lén một dòng log ở giữa sẽ làm đứt gãy toàn bộ chuỗi băm từ vị trí đó trở về sau, bị `verify_chain()` phát hiện chính xác chỉ số bản ghi sai lệch ngay lập tức!
- **`LoginRateLimiter` với đồng hồ đơn điệu & trần dung lượng**: Sử dụng mốc thời gian đơn điệu tăng tiến (`now_secs: u64` tương ứng `Instant` trong sản xuất) thay vì đồng hồ lịch `SystemTime` vốn có thể chạy lùi khi đồng bộ NTP hoặc bị chỉnh giờ hệ thống; đồng thời áp đặt `max_tracked_ips` với chính sách **từ chối thu hồi các IP đang bị khóa** để chống cả Brute-Force lẫn tấn công tràn RAM vào chính bộ giới hạn.

```text
SƠ ĐỒ AQUASCOPE (R / W / O) & CHUỖI TOÀN VẸN TRONG `SecurityGateEngine`
──────────────────────────────────────────────────────────────────────────────────────────────
1. Vòng đời `SecretBytes` & `constant_time_compare`:
   let tok = SecretBytes::new(b"KEY");       │ tok: [R W O] (in Debug -> "[REDACTED; 3 bytes]")
   gate.authenticate_token(attempt);         │ mượn `&[u8]` [R - -], không sao chép thêm bản mới
   drop(gate);                               │ SecretBytes::drop -> fill(0) + black_box! [- - -]

2. Chuỗi toàn vẹn `AuditLog` (ngăn sửa/xóa dấu vết):
   [Rec #0: prev=00..00] ──► H_0 = sha256(00..00 || seq=0 || alice || ReadAuditLog || true)
                               │
   [Rec #1: prev=H_0   ] ◄─────┘ ──► H_1 = sha256(H_0 || seq=1 || bob || RotateKeys || false)
                                       │
   Nếu kẻ tấn công sửa `allowed` ở #1: H_1' != Rec #2.prev_hash ──► AuditChainTampered(1)!
```

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Một kỹ sư triển khai `LoginRateLimiter` bằng `std::time::SystemTime::now()` để tính thời điểm hết khóa `locked_until`, đồng thời dùng `SplitMix64::seed_from_u64(pid ^ unix_seconds)` để sinh mã xác thực khôi phục mật khẩu `6` chữ số gửi qua email. Hãy chỉ ra hai lỗ hổng chí mạng trong hai lựa chọn trên:

- **Phân tích**:
  1. **Dùng `SystemTime` cho bộ giới hạn khóa tạm thời**: `SystemTime` là đồng hồ lịch (*wall-clock*), không phải đồng hồ đơn điệu. Khi máy chủ đồng bộ thời gian qua NTP bị nhảy lùi hoặc bị thao túng đồng hồ hệ thống, phép tính `now < locked_until` có thể bị rút ngắn hoặc kéo dài bất thường (thậm chí gọi `duration_since` sai thứ tự gây lỗi trừ thời gian). Phải luôn dùng **đồng hồ đơn điệu `Instant`** (hoặc bộ đếm giây đơn điệu tăng như `now_secs` khi mô phỏng kiểm thử tất định).
  2. **Dùng `SplitMix64` gieo mầm bằng `pid ^ unix_seconds` cho token khôi phục mật khẩu (CWE-338)**: Không gian PID của một tiến trình chỉ vài chục nghìn giá trị, còn `unix_seconds` quanh thời điểm gửi yêu cầu khôi phục mật khẩu chỉ dao động trong vài giây! Tổng số hạt giống khả dĩ chỉ vài trăm nghìn trường hợp — kẻ tấn công thử toàn bộ trên một CPU thông thường trong dưới một giây để tính ra chính xác token của nạn nhân mà không cần đọc email. Mọi token bảo mật bắt buộc phải sinh từ nguồn entropy CSPRNG của hệ điều hành (`/dev/urandom` / `getrandom`).
</details>

---

### 6. Đối chiếu Liên Ngôn ngữ (`C/C++` vs `Python/JS/Go` vs `Rust 2024`) & Năm Đối mẫu Chuẩn mực

Bảng đối chiếu dưới đây làm rõ lý do vì sao cùng một bài toán gia cố bảo mật và phòng thủ chiều sâu lại đòi hỏi công sức và mức độ rủi ro hoàn toàn khác nhau giữa ba hệ sinh thái ngôn ngữ phổ biến:

| Khía cạnh bảo mật hệ thống | `C / C++` (`gcc` / `clang` + OpenSSL) | `Python / JavaScript / Go` | `Rust 2024` (`ch42` — `#![forbid(unsafe_code)]`) |
|---|---|---|---|
| **Ngăn tràn bộ đệm & đọc vượt biên** | Phải dựa vào kỷ luật thủ công kết hợp ASLR, DEP/NX, Stack Canary ở runtime để *giảm nhẹ thiệt hại* sau khi lỗi đã xảy ra. | Python/JS/Go kiểm tra biên mảng lúc chạy (`IndexError` / `panic`); tuy nhiên lỗi tràn trong C-extension hoặc `unsafe.Pointer` (Go) vẫn gây tham nhũng bộ nhớ. | **Loại bỏ tận gốc ở tầng ngôn ngữ** với Safe Rust (`#![forbid(unsafe_code)]`), biến lỗi bộ nhớ thành không thể biểu diễn được ngay lúc biên dịch, cộng thêm giáp OS làm lớp phòng thủ thứ hai. |
| **Xử lý tràn số nguyên (*Integer Overflow*)** | Tràn số nguyên có dấu (`signed int`) là **Hành vi bất định (UB)** — trình tối ưu hóa có quyền xóa thẳng nhánh kiểm tra an toàn `if (len + hdr < len)`! | Python tự động nâng sang `BigInt` (chậm hơn nhưng không tràn, dễ bị DoS nếu thiếu giới hạn kích thước); JS mất độ chính xác sau $2^{53}$; Go âm thầm quay vòng (*wrap*) giống C không dấu. | Tường minh hai thế giới: bật `overflow-checks = true` cho phép cộng mặc định để chặn quay vòng ngoài ý muốn; bắt buộc viết `.wrapping_add` / `.checked_add` khi xử lý thuật toán modulo hoặc hạn mức. |
| **Che giấu bí mật & xóa trắng bộ nhớ (*Zeroization*)** | Không có kiểu bọc sở hữu; lập trình viên dễ quên `memset_s`/`explicit_bzero` trên các nhánh lỗi sớm; `memset` thường bị trình biên dịch xóa mất do Dead-Store Elimination. | Trong Python/JS/Go có Garbage Collector, chuỗi bất biến (`str`/`string`) nằm rải rác trên Heap do GC di chuyển — **gần như bất khả thi để xóa sạch mọi bản sao** trong RAM! | Kiểu sở hữu tuyến tính `SecretBytes` kiểm soát duy nhất vùng đệm, che giấu qua `Debug` (`[REDACTED]`), và tự động xóa trắng đúng một bản thể qua `Drop` (dùng crate `zeroize` ở sản xuất). |
| **So sánh hằng thời gian & Kiểm tra Kiểu đầu vào** | Hay dùng `memcmp` (thoát sớm!) hoặc nhầm con trỏ `char*` chứa byte null cắt ngang dữ liệu. | Python cung cấp `hmac.compare_digest`, Go có `subtle.ConstantTimeCompare`; nhưng kiểu động Python/JS dễ dính lỗ hổng ép kiểu ngầm (*Type Juggling*). | Kiểu tĩnh mạnh tách rạch ròi `&str` UTF-8 và `&[u8]` byte thô (`E0308`), ngăn nhầm lẫn kiểu; cộng sinh hệ thái `subtle` / `ring` đạt chuẩn kiểm định mật mã. |

#### Năm Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Dùng toán tử `==` để so sánh mật khẩu, API Token hoặc chữ ký HMAC**:
   - ❌ **Đối mẫu**: Viết `if provided_token == self.secret_master_token { ... }` — toán tử `==` dừng ngay tại byte sai đầu tiên, mở ra kênh kề thời gian cho kẻ tấn công đoán từng byte bí mật.
   - ✅ **Chuẩn mực**: Luôn so sánh thông qua hàm không thoát sớm theo dữ liệu bí mật (`constant_time_eq_fixed` cho thẻ MAC cố định, hoặc `subtle::ConstantTimeEq` trong sản xuất).
2. **Dùng `is_alphanumeric()` làm bộ lọc Whitelist cho tên lệnh hoặc tài khoản**:
   - ❌ **Đối mẫu**: Dùng `c.is_alphanumeric()` vì nghĩ rằng chỉ cho phép chữ và số — thực tế hàm này chấp nhận hàng chục nghìn ký tự Unicode, cho phép kẻ tấn công chèn chữ `'а'` Kirin (`U+0430`) trông giống hệt `'a'` Latinh để qua mặt kiểm tra hay đánh lừa người vận hành (*Homoglyph Spoofing*).
   - ✅ **Chuẩn mực**: Thu hẹp danh sách trắng xuống mức ASCII tường minh (`c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == ' '`) kèm kiểm tra `trim().is_empty()` và giới hạn độ dài `MAX_COMMAND_LEN`.
3. **In trực tiếp cấu trúc chứa khóa bí mật bằng `#[derive(Debug)]` & sinh token bằng PRNG thường**:
   - ❌ **Đối mẫu**: Gắn `#[derive(Debug)]` lên cấu trúc chứa `master_token: Vec<u8>` (khiến log lỗi xả nguyên khóa bí mật) và gọi `SplitMix64` seed theo giây hệ thống để cấp token phiên.
   - ✅ **Chuẩn mực**: Bọc mọi khóa vào `SecretBytes` che giấu đầu ra `Debug` (`[REDACTED]`) và xóa trắng khi `Drop`; mọi bí mật đều lấy từ nguồn CSPRNG hệ điều hành (`/dev/urandom` / `getrandom`).
4. **Dùng `SystemTime` hoặc `HashMap` không giới hạn kích thước cho `LoginRateLimiter`**:
   - ❌ **Đối mẫu**: Lưu thời điểm khóa bằng `SystemTime::now()` (bị lỗi khi đồng hồ NTP lùi giờ) và mở rộng `HashMap` vô hạn hoặc xóa bừa mục cũ nhất theo FIFO khi đầy (kẻ tấn công dùng IP giả đẩy IP của chính mình ra khỏi danh sách khóa).
   - ✅ **Chuẩn mực**: Dùng đồng hồ đơn điệu (`Instant` hoặc giây đơn điệu), giới hạn trần `max_tracked_ips`, và **tuyệt đối không thu hồi các IP đang ở trạng thái khóa**.
5. **Tin rằng `strip = true` hay tắt `overflow-checks` ở `release` là vô hại**:
   - ❌ **Đối mẫu**: Tắt `overflow-checks` trong `[profile.release]` cho code tính hạn mức/bộ đệm, giữ `panic = "unwind"`, và coi `strip = true` như một lớp "mã hóa" bảo vệ logic bí mật.
   - ✅ **Chuẩn mực**: Bật đồng bộ `panic = "abort"`, `overflow-checks = true`, `lto = true`, `codegen-units = 1`, `#![forbid(unsafe_code)]`, dùng phép toán `.checked_*` cho logic tài nguyên, và hiểu đúng vai trò phụ trợ của `strip = true`.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Trước khi khảo sát trọn vẹn crate [`code/ch42/src/main.rs`](./code/ch42/src/main.rs), hãy tự tay biên dịch và chạy lần lượt **5 thí nghiệm độc lập** dưới đây bằng `rustc --edition 2024` (tất cả đều chạy ngoại tuyến, tất định 100%):

### Thí nghiệm 1: So sánh Hằng thời gian Cố định & Che giấu Bí mật `SecretBytes` khi ghi Log

Thí nghiệm này chứng minh cơ chế che giấu thông tin bí mật khỏi `Debug` (chặn STRIDE **Information Disclosure**), xóa trắng vùng đệm khi rơi khỏi tầm vực (`Drop`), và phép so sánh không nhánh rẽ dữ liệu trên mảng byte kích thước cố định (`constant_time_eq_fixed`).

```rust
use std::fmt;
use std::hint::black_box;

#[derive(Clone, PartialEq, Eq)]
struct MiniSecret(Vec<u8>);

impl fmt::Debug for MiniSecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "MiniSecret([REDACTED; {} bytes])", self.0.len())
    }
}

impl Drop for MiniSecret {
    fn drop(&mut self) {
        self.0.fill(0);
        black_box(self.0.as_slice());
    }
}

fn ct_eq_fixed<const N: usize>(a: &[u8; N], b: &[u8; N]) -> bool {
    let mut acc = 0u8;
    for i in 0..N {
        acc |= a[i] ^ b[i];
    }
    black_box(acc) == 0
}

fn main() {
    let secret = MiniSecret(b"TOP_SECRET_16_BT".to_vec());
    let dbg_str = format!("{secret:?}");
    assert!(!dbg_str.contains("TOP_SECRET_16_BT"));
    assert!(dbg_str.contains("REDACTED"));

    let expected: [u8; 16] = *b"TOP_SECRET_16_BT";
    let wrong_first: [u8; 16] = *b"XOP_SECRET_16_BT";
    let wrong_last: [u8; 16] = *b"TOP_SECRET_16_BX";

    assert!(ct_eq_fixed(&expected, &expected));
    assert!(!ct_eq_fixed(&expected, &wrong_first));
    assert!(!ct_eq_fixed(&expected, &wrong_last));
    println!("Thí nghiệm 1 OK: Debug chỉ hiện '{dbg_str}', so sánh 16 byte không thoát sớm.");
}
```

### Thí nghiệm 2: Mô phỏng Khung Ngăn xếp Stack Canary & Kiểm toán Chính sách Trang `W^X` (DEP/NX)

Quan sát tận mắt cách một chuỗi vượt biên `16` byte trên C làm hỏng *Terminator Canary* (byte thấp `0x00`) ngay trước khi chạm tới `Saved RIP`, và cách mã epilogue chặn đứng lệnh `ret` trước khi luồng điều khiển bị bẻ lái — song song với bộ kiểm tra quyền trang nhớ `W^X`.

```rust
#[derive(Debug, Clone, Copy)]
struct PagePerm { read: bool, write: bool, exec: bool }

impl PagePerm {
    const fn violates_wx(self) -> bool { self.write && self.exec }
}

struct SimFrame {
    expected_canary: u64,
    buf: [u8; 16],
    canary: u64,
    saved_rip: u64,
}

impl SimFrame {
    fn new(canary: u64, saved_rip: u64) -> Self {
        let terminator_canary = canary & !0xFF; // Byte thấp = 0x00 chặn chuỗi C strcpy!
        Self { expected_canary: terminator_canary, buf: [0; 16], canary: terminator_canary, saved_rip }
    }

    fn simulate_overflow(&mut self, payload: &[u8]) {
        let n = payload.len().min(16);
        self.buf[..n].copy_from_slice(&payload[..n]);
        if payload.len() > 16 {
            let mut c = self.canary.to_le_bytes();
            let extra = &payload[16..];
            let k = extra.len().min(8);
            c[..k].copy_from_slice(&extra[..k]);
            self.canary = u64::from_le_bytes(c);
        }
    }

    fn epilogue_check(&self) -> Result<u64, &'static str> {
        if self.canary != self.expected_canary {
            Err("__stack_chk_fail: phát hiện Canary bị thay đổi!")
        } else {
            Ok(self.saved_rip)
        }
    }
}

fn main() {
    let stack_perm = PagePerm { read: true, write: true, exec: false };
    let bad_jit = PagePerm { read: true, write: true, exec: true };
    assert!(stack_perm.read && !stack_perm.violates_wx());
    assert!(bad_jit.read && bad_jit.violates_wx());

    let mut frame = SimFrame::new(0x1122_3344_5566_7700, 0x0000_5555_1080);
    frame.simulate_overflow(b"0123456789ABCDEF"); // Đúng 16 byte: Canary còn nguyên
    assert_eq!(frame.epilogue_check(), Ok(0x0000_5555_1080));

    frame.simulate_overflow(b"0123456789ABCDEF\x41"); // Tràn sang byte thứ 17!
    assert!(frame.epilogue_check().is_err());
    println!("Thí nghiệm 2 OK: W^X phát hiện trang RWX & Stack Canary chặn tràn ở byte thứ 17.");
}
```

### Thí nghiệm 3: Lọc Whitelist ASCII Chống Đồng hình Unicode & Quyền tối thiểu `ResourceAction`

Kiểm chứng cách một chữ `'а'` Kirin (`U+0430`) lừa được hàm `is_alphanumeric()` thông thường nhưng bị bộ lọc ASCII hẹp chặn đứng hoàn toàn, kết hợp cơ chế ánh xạ tác vụ sang cấp bậc tối thiểu bắt buộc (`UserRole`).

```rust
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Clone, Copy)]
enum Role { Guest = 0, Member = 1, Auditor = 2, Admin = 3 }

fn sanitize_ascii_cmd(raw: &str) -> Result<&str, &'static str> {
    let t = raw.trim();
    if t.is_empty() || raw.len() > 64 {
        return Err("Độ dài đầu vào không hợp lệ");
    }
    if !raw.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == ' ') {
        return Err("Ký tự ngoài danh sách trắng ASCII");
    }
    Ok(t)
}

fn main() {
    let homoglyph = "\u{0430}dmin"; // Chữ 'а' Kirin giống hệt 'a' Latinh!
    // Hàm Unicode tổng quát chấp nhận nó, nhưng danh sách trắng ASCII bắt buộc phải từ chối!
    assert!(homoglyph.chars().all(char::is_alphanumeric));
    assert!(sanitize_ascii_cmd(homoglyph).is_err());
    assert_eq!(sanitize_ascii_cmd("status_node-01"), Ok("status_node-01"));

    let current = Role::Member;
    assert!(Role::Guest < current && current < Role::Auditor && Role::Auditor < Role::Admin); // Bị chặn leo thang đặc quyền!
    println!("Thí nghiệm 3 OK: Chặn thành công ký tự đồng hình Unicode & kiểm soát cấp bậc RBAC.");
}
```

### Thí nghiệm 4: Chuỗi Băm Nhật ký Kiểm toán Chống Sửa đổi Hậu kiểm (STRIDE Repudiation)

Mô phỏng một nhật ký kiểm toán nối đuôi bằng hàm băm tất định (mỗi bản ghi phụ thuộc trực tiếp vào mã băm của bản ghi trước) để hiểu cơ chế `AuditLog::verify_chain()` trong `ch42` bắt quả tang mọi nỗ lực chỉnh sửa lịch sử sau xâm nhập.

```rust
fn mini_digest(prev: u64, seq: u64, actor: &str, allowed: bool) -> u64 {
    // Hàm trộn FNV-1a 64-bit gọn nhẹ minh họa cơ chế liên kết chuỗi (crate ch42 dùng SHA-256).
    let mut h: u64 = 0xcbf2_9ce4_8422_2325 ^ prev;
    for b in seq.to_le_bytes().into_iter().chain([u8::from(allowed)]).chain(actor.bytes()) {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

struct Entry { seq: u64, actor: &'static str, allowed: bool, prev: u64, hash: u64 }

fn verify(log: &[Entry]) -> Result<(), usize> {
    let mut expected_prev = 0u64;
    for (i, e) in log.iter().enumerate() {
        if e.prev != expected_prev || e.hash != mini_digest(e.prev, e.seq, e.actor, e.allowed) {
            return Err(i);
        }
        expected_prev = e.hash;
    }
    Ok(())
}

fn main() {
    let mut log = Vec::new();
    let h0 = mini_digest(0, 0, "alice", true);
    log.push(Entry { seq: 0, actor: "alice", allowed: true, prev: 0, hash: h0 });
    let h1 = mini_digest(h0, 1, "attacker", false);
    log.push(Entry { seq: 1, actor: "attacker", allowed: false, prev: h0, hash: h1 });
    let h2 = mini_digest(h1, 2, "auditor", true);
    log.push(Entry { seq: 2, actor: "auditor", allowed: true, prev: h1, hash: h2 });

    assert_eq!(verify(&log), Ok(()));
    log[1].allowed = true; // Kẻ tấn công lén sửa dấu vết ở bản ghi #1!
    assert_eq!(verify(&log), Err(1));
    println!("Thí nghiệm 4 OK: Chuỗi băm phát hiện chính xác bản ghi #1 bị giả mạo.");
}
```

### Thí nghiệm 5: Bộ Giới hạn Tần suất Chống Brute-Force & Bảo vệ IP Khóa Trước Tấn công Tràn Bảng

Thí nghiệm này minh họa điểm cốt lõi của `LoginRateLimiter` trong `ch42`: hoạt động trên đồng hồ đơn điệu truyền vào (`now_secs`) để kiểm thử tức thì không cần `sleep`, đồng thời bảo vệ các IP đang bị khóa không bị đẩy ra khỏi bảng khi có ngập lụt địa chỉ giả mạo.

```rust
use std::collections::{HashMap, VecDeque};

struct BoundedLimiter {
    cap: usize,
    map: HashMap<String, (u32, Option<u64>)>,
    order: VecDeque<String>,
}

impl BoundedLimiter {
    fn fail(&mut self, ip: &str, now: u64) -> Result<bool, &'static str> {
        if !self.map.contains_key(ip) && self.map.len() >= self.cap {
            let mut freed = false;
            for _ in 0..self.order.len() {
                if let Some(cand) = self.order.pop_front() {
                    let locked = matches!(self.map.get(&cand), Some((_, Some(u))) if now < *u);
                    if !locked {
                        self.map.remove(&cand);
                        freed = true;
                        break;
                    }
                    self.order.push_back(cand);
                }
            }
            if !freed { return Err("Bảng đã đầy toàn bộ IP đang bị khóa"); }
        }
        if !self.map.contains_key(ip) { self.order.push_back(ip.to_string()); }
        let entry = self.map.entry(ip.to_string()).or_insert((0, None));
        entry.0 += 1;
        if entry.0 > 2 {
            entry.1 = Some(now + 300);
            return Ok(true);
        }
        Ok(false)
    }
}

fn main() {
    let mut lim = BoundedLimiter { cap: 2, map: HashMap::new(), order: VecDeque::new() };
    assert_eq!(lim.fail("attacker", 10), Ok(false));
    assert_eq!(lim.fail("attacker", 11), Ok(false));
    assert_eq!(lim.fail("attacker", 12), Ok(true)); // "attacker" bị khóa tới giây 312!
    assert_eq!(lim.fail("benign", 13), Ok(false));  // Chưa bị khóa
    assert_eq!(lim.fail("spoof_1", 14), Ok(false)); // Thu hồi "benign", KHÔNG thu hồi "attacker"!
    assert!(matches!(lim.map.get("attacker"), Some((_, Some(312)))));
    println!("Thí nghiệm 5 OK: IP đang bị khóa luôn được giữ lại khi bảng đầy!");
}
```

> **Mã nguồn chuẩn thực hành đầy đủ (`code/ch42/src/main.rs`)**: Hiện thực hóa trọn vẹn 5 tầng kiến trúc phòng thủ chiều sâu trong 100% Safe Rust 2024 thuần `std` (`#![forbid(unsafe_code)]`, `0` `#[allow(dead_code)]`, `0` cảnh báo dưới `-D warnings` và `clippy`) kèm **26 unit tests** tất định ngoại tuyến (đã gắn cổng `#[cfg(all(test, unix))]` cho phần đọc `/dev/urandom`).

---

### Giải phẫu Kiến trúc Crate `ch42` & các Bất biến Thiết kế

Toàn bộ mã nguồn [`code/ch42/src/main.rs`](./code/ch42/src/main.rs) tổ chức các kỹ thuật tấn công/phòng thủ của chương thành năm tầng gắn kết chặt chẽ, bảo đảm mọi bất biến an ninh đều được thực thi ở ranh giới API công khai:

1. **Tầng Nguyên thủy Hằng thời gian, Bí mật & Mật mã Toàn vẹn (`sha256`, `hmac_sha256`, `constant_time_compare`, `constant_time_eq_fixed`, `SecretBytes`, `read_os_entropy`)**:
   - `sha256` và `hmac_sha256` cài đặt chuẩn FIPS 180-4 và RFC 2104 thuần `std` sử dụng `as_chunks` và phép toán `.wrapping_add` / `.wrapping_mul` tường minh (hoạt động hoàn hảo ngay cả khi bật `overflow-checks = true`), được kiểm chứng đối chiếu trực tiếp với vector chuẩn NIST và RFC 4231.
   - `constant_time_compare` bảo toàn chữ ký công khai cho lát cắt độ dài động; `constant_time_eq_fixed<const N: usize>` loại bỏ cả nhánh kiểm tra độ dài cho thẻ HMAC 32 byte.
   - `SecretBytes` che giấu toàn bộ nội dung khi `fmt::Debug` và xóa trắng byte khi `Drop` với `black_box`. Hàm `read_os_entropy` đặt dưới cổng `#[cfg(unix)]` đọc `/dev/urandom`, kết hợp cùng hàm đánh giá đa dạng byte `is_non_trivial_entropy` chạy đa nền tảng.
2. **Tầng Mô hình hóa Mối đe dọa OSCP & STRIDE (`OscpPhase`, `StrideCategory`, `RiskRating`, `ThreatEntry`, `ThreatModel`, `StrideCoverageSummary`)**:
   - Áp dụng triệt để nguyên tắc *"Parse, don't validate"*: `RiskRating::new` bảo đảm điểm xác suất và tác động luôn nằm trong `1..=5`, loại bỏ trạng thái vô lý ngay lúc khởi tạo `ThreatEntry`.
   - `ThreatModel` chống trùng lặp mã (`DuplicateThreatId`), tính tổng rủi ro tồn dư (`residual_risk_score`), đếm số mối đe dọa `High`/`Critical` chưa giảm thiểu, và liệt kê các nhóm STRIDE còn thiếu (`unaddressed_categories`).
3. **Tầng Kiểm toán Gia cố OS/Nhị phân & Mô phỏng Ngăn xếp (`PagePermissions`, `MemoryRegion`, `audit_wx_policy`, `ReleaseProfileSpec`, `audit_hardening_profile`, `StackCanaryFrame`)**:
   - `audit_wx_policy` kiểm toán bảng phân vùng bộ nhớ chống vi phạm $W \oplus X$ (`RWX`) và phát hiện Stack/Heap bị bật quyền thực thi.
   - `audit_hardening_profile` chấm điểm `7` lớp gia cố (`panic = "abort"`, `overflow-checks`, `lto + codegen-units = 1`, `#![forbid(unsafe_code)]`, `PIE + ASLR`, `W^X`, `strip = true`), tách bạch rõ cảnh báo nhẹ vs lỗi nghiêm trọng (*Critical*).
   - `StackCanaryFrame` mô phỏng khung ngăn xếp x86-64 đặt *Terminator Canary* (byte thấp `0x00`) giữa `buf[16]` và `saved_rbp`/`saved_rip`: đường `write_safe` của Rust chặn tràn ngay tại biên `16` byte, còn đường `simulate_c_strcpy_overflow` tái hiện lỗi tràn sang Canary để `epilogue_return_address()` phát hiện và trả lỗi `StackSmashingDetected`.
4. **Tầng Phân quyền, Chống Brute-Force & Nhật ký Kiểm toán (`UserRole`, `ResourceAction`, `LoginRateLimiter`, `AuditLog`, `AuditRecord`)**:
   - `ResourceAction::required_role()` ánh xạ mỗi tác vụ nhạy cảm tới vai trò tối thiểu (`Guest` < `Member` < `Auditor` < `Administrator`).
   - `LoginRateLimiter` theo dõi số lần thất bại theo cửa sổ thời gian đơn điệu, có trần `max_tracked_ips` chống cạn kiệt RAM và bất biến giữ nguyên IP đang bị khóa khi thu hồi khe trống.
   - `AuditLog` nối chuỗi `prev_hash` và `entry_hash` qua SHA-256 trên mọi biến cố cho phép hoặc từ chối truy cập; `verify_chain()` phát hiện sai lệch ở bất kỳ bản ghi nào.
5. **Tầng Động cơ Chính sách Hợp nhất (`SecurityGateEngine`)**:
   - Hợp nhất `SecretBytes`, `LoginRateLimiter` và `AuditLog` sau một ranh giới đồng bộ: cung cấp `sanitize_command_input` (lọc Whitelist ASCII hẹp chống tiêm lệnh & ký tự đồng hình Unicode, từ chối chuỗi chỉ gồm khoảng trắng), `authenticate_token`, `authenticate_with_rate_limit`, `verify_permission`, `authorize_action`, `hmac_sign_command` và `hmac_verify_command`.

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Hệ thống kiểu tĩnh của Rust 2024 trực tiếp đóng vai trò tuyến phòng thủ đầu tiên giúp lập trình viên không mắc những sai lầm kinh điển khi cài đặt kiểm soát truy cập, quản lý bí mật và so sánh mật mã. Năm mã lỗi biên dịch sau đây thường gặp nhất trong quá trình xây dựng các lớp bảo mật tương tự `ch42`:

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **E0308** | ``mismatched types: expected `&[u8]`, found `&str` `` | Truyền trực tiếp chuỗi văn bản UTF-8 (`&str`) vào hàm so sánh hoặc băm nhận lát cắt byte thô (`&[u8]`). | Gọi `.as_bytes()` trên chuỗi `&str`, hoặc khai báo chuỗi hằng byte bằng tiền tố `b"..."`. |
| **E0369** | ``binary operation `>=` cannot be applied to type `RankBroken` `` | So sánh cấp bậc phân quyền (`role >= RankBroken::Auditor`) trên một `enum` chưa cài đặt trait thứ tự từng phần `PartialOrd`. | Gắn `#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Clone, Copy)]` lên trên định nghĩa `enum` phân quyền. |
| **E0277** | ``the trait bound `RankBroken: Ord` is not satisfied`` | Dùng kiểu phân quyền làm khóa trong cấu trúc cây có thứ tự (`BTreeMap` / `BTreeSet`) hoặc gọi `.max()` khi kiểu mới chỉ có `PartialOrd` mà thiếu `Ord`. | Bổ sung cả `Eq` và `Ord` vào `#[derive(...)]` để bảo đảm quan hệ thứ tự toàn phần hợp lệ. |
| **E0596** | ``cannot borrow `limiter` as mutable, as it is not declared as mutable`` | Gọi phương thức thay đổi trạng thái nội bộ (ghi nhận lần đăng nhập sai hoặc thêm bản ghi kiểm toán) qua một biến khai báo bất biến mặc định. | Thêm từ khóa `mut` ở vị trí khai báo biến (`let mut limiter = ...;`) khi thực sự cần biến đổi trạng thái. |
| **E0382** | ``use of moved value: `tok` `` | Cố gắng sử dụng lại một đối tượng đại diện cho tài nguyên dùng một lần (*One-Time Token* hoặc bí mật đã di chuyển quyền sở hữu sau `.redeem(self)`). | Thiết kế có chủ ý (*Affine Type*) để chống tấn công phát lại (*Replay Attack*)! Chỉ truyền giá trị đi một lần duy nhất thay vì sao chép `Copy`. |

### Chẩn đoán Thực tế từ `rustc --edition 2024` Cho 5 Lỗi Kinh điển trên Mã Bảo mật

Đoạn mã minh họa dưới đây cố tình vi phạm cả `5` quy tắc trên (được bọc trong ```` ```rust,ignore ```` để trình kiểm tra sách nhận diện đúng là mã minh họa lỗi):

```rust,ignore
use std::collections::BTreeMap;

fn ct_eq(_a: &[u8], _b: &[u8]) -> bool { true }

pub fn demo_e0308(secret: &[u8], provided: &str) -> bool {
    ct_eq(secret, provided)
}

#[derive(Debug, PartialEq, Eq)]
pub enum RankBroken {
    Member,
    Auditor,
}

pub fn demo_e0369(role: RankBroken) -> bool {
    role >= RankBroken::Auditor
}

pub fn demo_e0277(map: &mut BTreeMap<RankBroken, bool>) {
    map.insert(RankBroken::Member, true);
}

pub struct MiniThrottle {
    failures: u32,
}

impl MiniThrottle {
    pub fn bump(&mut self) {
        self.failures += 1;
    }
}

pub fn demo_e0596() {
    let limiter = MiniThrottle { failures: 0 };
    limiter.bump();
}

pub struct OneTimeToken(String);

impl OneTimeToken {
    pub fn redeem(self) -> String {
        self.0
    }
}

pub fn demo_e0382(tok: OneTimeToken) -> (String, String) {
    let a = tok.redeem();
    let b = tok.redeem();
    (a, b)
}
```

Khi biên dịch bằng `rustc --edition 2024 --crate-type lib`, trình biên dịch xuất ra chính xác chuỗi chẩn đoán nguyên bản sau:

```text
error[E0308]: mismatched types
 --> /tmp/ch42_diag5.rs:6:19
  |
6 |     ct_eq(secret, provided)
  |     -----         ^^^^^^^^ expected `&[u8]`, found `&str`
  |     |
  |     arguments to this function are incorrect
  |
  = note: expected reference `&[u8]`
             found reference `&str`
note: function defined here
 --> /tmp/ch42_diag5.rs:3:4
  |
3 | fn ct_eq(_a: &[u8], _b: &[u8]) -> bool { true }
  |    ^^^^^            ---------

error[E0369]: binary operation `>=` cannot be applied to type `RankBroken`
  --> /tmp/ch42_diag5.rs:16:10
   |
16 |     role >= RankBroken::Auditor
   |     ---- ^^ ------------------- RankBroken
   |     |
   |     RankBroken
   |
note: an implementation of `PartialOrd` might be missing for `RankBroken`
  --> /tmp/ch42_diag5.rs:10:1
   |
10 | pub enum RankBroken {
   | ^^^^^^^^^^^^^^^^^^^ must implement `PartialOrd`
help: consider annotating `RankBroken` with `#[derive(PartialEq, PartialOrd)]`
   |
10 + #[derive(PartialEq, PartialOrd)]
11 | pub enum RankBroken {
   |

error[E0277]: the trait bound `RankBroken: Ord` is not satisfied
    --> /tmp/ch42_diag5.rs:20:9
     |
  20 |     map.insert(RankBroken::Member, true);
     |         ^^^^^^ ------------------ `RankBroken` doesn't satisfy the trait bound
     |         |
     |         the trait `Ord` is not implemented for `RankBroken`
     |
note: required by a bound in `BTreeMap::<K, V, A>::insert`
    --> .../library/alloc/src/collections/btree/map.rs:1048:12
     |
 701 | impl<K, V, A: AllocatorClone> BTreeMap<K, V, A> {
...
1046 |     pub fn insert(&mut self, key: K, value: V) -> Option<V>
1047 |     where
1048 |         K: Ord,
     |            ^^^ required by this bound in `BTreeMap::<K, V, A>::insert`
help: consider annotating `RankBroken` with `#[derive(Ord)]`
     |
  10 + #[derive(Ord)]
  11 | pub enum RankBroken {
     |

error[E0596]: cannot borrow `limiter` as mutable, as it is not declared as mutable
  --> /tmp/ch42_diag5.rs:35:5
   |
35 |     limiter.bump();
   |     ^^^^^^^ cannot borrow as mutable
   |
help: consider changing this to be mutable
   |
34 |     let mut limiter = MiniThrottle { failures: 0 };
   |         +++

error[E0382]: use of moved value: `tok`
  --> /tmp/ch42_diag5.rs:48:13
   |
46 | pub fn demo_e0382(tok: OneTimeToken) -> (String, String) {
   |                   --- move occurs because `tok` has type `OneTimeToken`, which does not implement the `Copy` trait
47 |     let a = tok.redeem();
   |                 -------- `tok` moved due to this method call
48 |     let b = tok.redeem();
   |             ^^^ value used here after move
   |
note: `OneTimeToken::redeem` takes ownership of the receiver `self`, which moves `tok`
  --> /tmp/ch42_diag5.rs:41:19
   |
41 |     pub fn redeem(self) -> String {
   |                   ^^^^

error: aborting due to 5 previous errors

Some errors have detailed explanations: E0277, E0308, E0369, E0382, E0596.
For more information about an error, try `rustc --explain E0277`.
```

Phiên bản sửa lỗi chuẩn mực cho cả năm tình huống trên biên dịch sạch hoàn toàn và thể hiện rõ cách kiểu sở hữu và trait của Rust 2024 bảo vệ ngữ nghĩa an ninh ngay tại thời điểm biên dịch:

```rust
use std::collections::BTreeMap;

fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Clone, Copy)]
pub enum RankFixed {
    Member = 1,
    Auditor = 2,
}

pub struct OneTimeToken(String);

impl OneTimeToken {
    pub fn redeem(self) -> String {
        self.0
    }
}

pub fn hardened_checks(secret: &[u8], provided: &str, role: RankFixed, tok: OneTimeToken) -> bool {
    let mut policy = BTreeMap::new();
    policy.insert(RankFixed::Auditor, true);
    let _token_value = tok.redeem(); // Tiêu thụ duy nhất một lần, cấm dùng lại (chống Replay!).
    role >= RankFixed::Auditor && ct_eq(secret, provided.as_bytes())
}
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ

1. **Tư duy Tấn công OSCP & Phòng thủ Chiều sâu**: Hiểu trọn bốn giai đoạn (*Reconnaissance*, *Scanning & Enumeration*, *Initial Foothold*, *Privilege Escalation*) giúp bạn tư duy theo đồ thị đường đi và dựng các chốt chặn độc lập tại từng ranh giới tin cậy để một lỗi đơn lẻ không leo thang thành sụp đổ toàn hệ thống.
2. **Mô hình hóa STRIDE Có Hệ thống**: Kiểm toán đủ sáu nhóm *Spoofing, Tampering, Repudiation, Information Disclosure, Denial of Service, Elevation of Privilege* gắn kèm chấm điểm rủi ro định lượng và bảo đảm bản thân lớp phòng vệ (như bảng theo dõi IP) không trở thành điểm nghẽn DoS thứ cấp.
3. **Ba Lớp Giáp Phần cứng/OS & Giới hạn Thực tế**: **ASLR/PIE** ngẫu nhiên hóa địa chỉ nền, **DEP/NX ($W \oplus X$)** ngăn thực thi trên Stack/Heap, còn **Stack Canary** (do trình biên dịch chèn, không phải phần cứng) chặn tràn bộ đệm tuyến tính — nhưng vẫn có thể bị vượt mặt bởi Info Leak hoặc Write-What-Where nếu thiếu an toàn bộ nhớ từ ngôn ngữ gốc.
4. **Gia cố Nhị phân Rust 2024**: Kết hợp `panic = "abort"` (xóa bảng unwinding và thu hẹp kho gadget ROP), `overflow-checks = true` (đóng cửa sổ tràn quay vòng ở `release`), `lto = true` + `codegen-units = 1`, `#![forbid(unsafe_code)]`, và hiểu đúng giới hạn của `strip = true`.
5. **An toàn Thời gian Chạy**: So sánh bí mật qua hằng thời gian (ưu tiên thẻ MAC độ dài cố định và thư viện `subtle`), che giấu `Debug` + xóa trắng bằng `SecretBytes`/`zeroize`, sinh token từ CSPRNG hệ điều hành thay cho PRNG thường (tránh CWE-338), và giữ vết kiểm toán chống chối bỏ bằng chuỗi băm `SHA-256`.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Bộ Kiểm định Chính sách Mật khẩu Chống DoS Băm & Đồng hình Unicode)**:
   Xây dựng kiểu `#[derive(Debug, Clone, Copy, PartialEq, Eq)] pub enum PasswordStrength { Moderate, Strong }` và hàm `pub fn evaluate_password_policy(candidate: &str) -> Result<PasswordStrength, SecurityError>` sử dụng `SecurityError::InvalidInput` của crate `ch42`:
   - Áp đặt ranh giới độ dài an toàn **`12..=128` byte** (từ chối `< 12` vì yếu và từ chối `> 128` để ngăn tấn công DoS làm kiệt quệ CPU khi băm bằng Argon2/PBKDF2/bcrypt!).
   - Chỉ chấp nhận ký tự ASCII in được không khoảng trắng (`0x21..=0x7E`), từ chối dấu cách, ký tự điều khiển và mọi ký tự đồng hình Unicode.
   - Từ chối nếu mật khẩu chứa chuỗi yếu phổ biến không phân biệt hoa thường (`"password"`, `"123456"`, `"admin"`, `"qwerty"`).
   - Yêu cầu ít nhất `3` trong `4` nhóm ký tự (chữ hoa, chữ thường, chữ số, ký tự đặc biệt); đạt `3` nhóm hoặc dài `< 16` trả `PasswordStrength::Moderate`, đạt đủ `4` nhóm và độ dài `>= 16` trả `PasswordStrength::Strong`. Viết `#[test]` kiểm chứng toàn bộ các nhánh trên.

2. **Bài tập 2 (Trung bình — PoC Tấn công Seed Thời gian Yếu CWE-338 & Bộ sinh Token CSPRNG)**:
   Để thấu hiểu tận gốc lý do OSCP coi việc sinh token từ PRNG thường là lỗ hổng nghiêm trọng, hãy viết hai phần mã chạy trên API crate `ch42`:
   - **Phần tấn công (PoC CWE-338)**: Viết hàm `pub fn weak_time_seeded_token(epoch_sec: u64) -> [u8; 8]` dùng thuật toán `SplitMix64` gieo mầm trực tiếp từ `epoch_sec`, rồi viết hàm `pub fn crack_time_seeded_token(observed: &[u8; 8], approx_epoch_sec: u64, radius_secs: u64) -> Option<u64>` dò quét cửa sổ `[approx - radius ..= approx + radius]` và đối chiếu bằng `constant_time_eq_fixed` để tìm ra đúng giây đã sinh token.
   - **Phần phòng thủ**: Viết hàm `#[cfg(unix)] pub fn generate_csprng_session_token() -> Result<SecretBytes, SecurityError>` gọi `read_os_entropy::<32>()` và xác minh `is_non_trivial_entropy(&raw, 16)` trước khi bọc vào `SecretBytes::new(&raw)`. Viết `#[test]` kiểm chứng hàm crack khôi phục chính xác seed thời gian yếu trong tích tắc, kèm `#[cfg(unix)]` test cho hàm CSPRNG.

3. **Bài tập 3 (Nâng cao — Cổng Xác thực HMAC Có Chống Tấn công Phát lại *Replay Attack* & Nhật ký Kiểm toán)**:
   Trong thực tế, ngay cả khi thông điệp đã ký `HMAC-SHA256` và kiểm tra bằng `constant_time_eq_fixed`, kẻ tấn công nghe lén mạng vẫn có thể bắt lại gói lệnh hợp lệ rồi gửi lặp lại y nguyên (*Replay Attack*). Hãy xây dựng cấu trúc `pub struct ReplayGuardAuthenticator` kết hợp `SecretBytes`, `BTreeSet<u64>`, `VecDeque<u64>`, `min_valid_nonce: u64`, và `AuditLog` của crate `ch42`:
   - Khởi tạo qua `pub fn new(shared_key: &[u8], max_tracked_nonces: usize) -> Result<Self, SecurityError>` (từ chối khóa rỗng hoặc `max_tracked_nonces == 0`).
   - Cài đặt `pub fn verify_signed_request(&mut self, actor: &str, role: UserRole, nonce: u64, command: &str, mac_tag: &[u8; 32], now_secs: u64) -> Result<(), SecurityError>`:
     1. Kiểm tra `command` theo đúng danh sách trắng ASCII hẹp (`!trim().is_empty()`, `<= MAX_COMMAND_LEN`).
     2. Chặn phát lại: nếu `nonce < self.min_valid_nonce || self.seen_nonces.contains(&nonce)`, ghi bản ghi từ chối `"replay_rejected"` vào `AuditLog` và trả `Err(SecurityError::InvalidInput { ... })`.
     3. Tính `expected = hmac_sha256(key, &(nonce.to_be_bytes() || b":" || command.as_bytes()))` và so sánh bằng `constant_time_eq_fixed`; nếu sai, ghi bản ghi từ chối vào `AuditLog` và trả `Err(SecurityError::AuthenticationFailed)`.
     4. Khi hợp lệ: lưu `nonce` vào `seen_nonces` + `nonce_fifo`; nếu vượt `max_tracked_nonces` thì đẩy `oldest` ra, đồng thời cập nhật `min_valid_nonce = min_valid_nonce.max(oldest.saturating_add(1))` để nonce cũ vừa bị đẩy ra vẫn vĩnh viễn không thể phát lại! Ghi bản ghi hợp lệ vào `AuditLog`.
   - Viết `#[test]` kiểm chứng: yêu cầu hợp lệ thành công, sửa 1 byte lệnh bị chặn, phát lại cùng `nonce` bị chặn, vượt ngưỡng `max_tracked_nonces` đẩy `nonce` cũ nhưng vẫn chặn được phát lại, và `audit_log().verify_chain()` luôn `Ok(())`.

---

### Gợi ý & Lời giải

<details>
<summary><b>Bài tập 1 — Gợi ý</b></summary>

Kiểm tra ranh giới độ dài `candidate.len()` trước khi thực hiện bất kỳ vòng lặp nào trên chuỗi. Duyệt `candidate.bytes()` kiểm tra từng byte nằm trong `0x21..=0x7E` để vừa loại khoảng trắng/ký tự điều khiển, vừa chặn đứng ký tự Unicode nhiều byte. Đếm bốn cờ `has_upper`, `has_lower`, `has_digit`, `has_symbol` và kiểm tra danh sách con yếu bằng `candidate.to_ascii_lowercase()`.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasswordStrength {
    Moderate,
    Strong,
}

/// Kiểm định chính sách mật khẩu: giới hạn độ dài chống DoS hàm băm,
/// chỉ nhận ASCII in được (chặn đồng hình Unicode) và kiểm tra đa dạng nhóm ký tự.
pub fn evaluate_password_policy(candidate: &str) -> Result<PasswordStrength, SecurityError> {
    if candidate.len() < 12 {
        return Err(SecurityError::InvalidInput {
            reason: "mật khẩu phải có ít nhất 12 ký tự",
        });
    }
    if candidate.len() > 128 {
        return Err(SecurityError::InvalidInput {
            reason: "mật khẩu vượt quá 128 byte (chặn DoS hàm băm)",
        });
    }

    let mut has_upper = false;
    let mut has_lower = false;
    let mut has_digit = false;
    let mut has_symbol = false;

    for b in candidate.bytes() {
        if !(0x21..=0x7E).contains(&b) {
            return Err(SecurityError::InvalidInput {
                reason: "chỉ cho phép ký tự ASCII in được không có khoảng trắng",
            });
        }
        if b.is_ascii_uppercase() {
            has_upper = true;
        } else if b.is_ascii_lowercase() {
            has_lower = true;
        } else if b.is_ascii_digit() {
            has_digit = true;
        } else {
            has_symbol = true;
        }
    }

    let lowered = candidate.to_ascii_lowercase();
    for weak in ["password", "123456", "admin", "qwerty"] {
        if lowered.contains(weak) {
            return Err(SecurityError::InvalidInput {
                reason: "mật khẩu chứa chuỗi từ điển dễ đoán",
            });
        }
    }

    let classes =
        u8::from(has_upper) + u8::from(has_lower) + u8::from(has_digit) + u8::from(has_symbol);
    if classes < 3 {
        return Err(SecurityError::InvalidInput {
            reason: "cần ít nhất 3 trong 4 nhóm ký tự (hoa, thường, số, đặc biệt)",
        });
    }

    if classes == 4 && candidate.len() >= 16 {
        Ok(PasswordStrength::Strong)
    } else {
        Ok(PasswordStrength::Moderate)
    }
}

#[test]
fn password_policy_enforces_dos_cap_ascii_and_strength_tiers() {
    assert!(evaluate_password_policy("Short1!").is_err());
    assert!(evaluate_password_policy(&"Aa1!".repeat(40)).is_err()); // > 128 byte
    assert!(evaluate_password_policy("My\u{0430}ccount_99!").is_err()); // đồng hình Unicode
    assert!(evaluate_password_policy("SuperAdmin_2026!").is_err()); // chứa "admin"
    assert!(evaluate_password_policy("onlylowercase123").is_err()); // chỉ 2 nhóm

    assert_eq!(
        evaluate_password_policy("RustSec_2026").unwrap(),
        PasswordStrength::Moderate
    );
    assert_eq!(
        evaluate_password_policy("RustSec#2026!Vault").unwrap(),
        PasswordStrength::Strong
    );
}
```
</details>

<details>
<summary><b>Bài tập 2 — Gợi ý</b></summary>

Với `SplitMix64`, mỗi bước cập nhật `state = state.wrapping_add(0x9E37_79B9_7F4A_7C15)` rồi trộn bit bằng các phép dịch phải (`>> 30`, `>> 27`, `>> 31`) và nhân hằng số lẻ. Trong `crack_time_seeded_token`, dùng `approx_epoch_sec.saturating_sub(radius_secs)..=approx_epoch_sec.saturating_add(radius_secs)` để quét toàn bộ hạt giống ứng viên không bị tràn dưới.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
fn splitmix64_next(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Minh họa lỗ hổng CWE-338: token 8 byte sinh từ SplitMix64 seed bằng giây hệ thống.
pub fn weak_time_seeded_token(epoch_sec: u64) -> [u8; 8] {
    let mut seed = epoch_sec;
    splitmix64_next(&mut seed).to_be_bytes()
}

/// PoC tấn công OSCP: dò hạt giống quanh mốc thời gian đăng nhập ước lượng.
pub fn crack_time_seeded_token(
    observed: &[u8; 8],
    approx_epoch_sec: u64,
    radius_secs: u64,
) -> Option<u64> {
    let start = approx_epoch_sec.saturating_sub(radius_secs);
    let end = approx_epoch_sec.saturating_add(radius_secs);
    for candidate_sec in start..=end {
        let guess = weak_time_seeded_token(candidate_sec);
        if constant_time_eq_fixed(&guess, observed) {
            return Some(candidate_sec);
        }
    }
    None
}

/// Cách làm đúng chuẩn trên Unix: đọc trực tiếp 32 byte từ nguồn entropy nhân `/dev/urandom`.
#[cfg(unix)]
pub fn generate_csprng_session_token() -> Result<SecretBytes, SecurityError> {
    let raw: [u8; 32] = read_os_entropy()?;
    if !is_non_trivial_entropy(&raw, 16) {
        return Err(SecurityError::EntropySourceUnavailable {
            detail: "mẫu entropy không đạt ngưỡng đa dạng tối thiểu".to_string(),
        });
    }
    Ok(SecretBytes::new(&raw))
}

#[test]
fn weak_time_seeded_token_is_cracked_deterministically() {
    let actual_login_sec = 1_760_000_412u64;
    let stolen_token = weak_time_seeded_token(actual_login_sec);
    let recovered = crack_time_seeded_token(&stolen_token, 1_760_000_000, 1000);
    assert_eq!(recovered, Some(actual_login_sec));
}

#[cfg(unix)]
#[test]
fn csprng_session_token_is_redacted_and_unique() {
    let a = generate_csprng_session_token().unwrap();
    let b = generate_csprng_session_token().unwrap();
    assert_eq!(a.len(), 32);
    assert_ne!(a.as_slice(), b.as_slice());
    assert!(format!("{a:?}").contains("REDACTED"));
}
```
</details>

<details>
<summary><b>Bài tập 3 — Gợi ý</b></summary>

Để ký `nonce` cùng `command` mà không tạo khe hở nối chuỗi mơ hồ, hãy ghép `[nonce.to_be_bytes(), b":", command.as_bytes()]` làm đầu vào cho `hmac_sha256`. Nhớ kiểm tra danh sách trắng ASCII trên `command`, từ chối `nonce` trùng lặp hoặc nhỏ hơn `min_valid_nonce`, và chỉ cập nhật `seen_nonces`/`min_valid_nonce` sau khi chữ ký HMAC đã khớp hoàn toàn!
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
use std::collections::{BTreeSet, VecDeque};

/// Động cơ xác thực thông điệp HMAC-SHA256 kèm bảo vệ chống Replay Attack có giới hạn bộ nhớ.
pub struct ReplayGuardAuthenticator {
    key: SecretBytes,
    seen_nonces: BTreeSet<u64>,
    nonce_fifo: VecDeque<u64>,
    max_tracked_nonces: usize,
    min_valid_nonce: u64,
    audit_log: AuditLog,
}

impl ReplayGuardAuthenticator {
    pub fn new(shared_key: &[u8], max_tracked_nonces: usize) -> Result<Self, SecurityError> {
        if shared_key.is_empty() || max_tracked_nonces == 0 {
            return Err(SecurityError::InvalidInput {
                reason: "khóa chia sẻ và giới hạn cửa sổ nonce phải hợp lệ",
            });
        }
        Ok(Self {
            key: SecretBytes::new(shared_key),
            seen_nonces: BTreeSet::new(),
            nonce_fifo: VecDeque::with_capacity(max_tracked_nonces),
            max_tracked_nonces,
            min_valid_nonce: 0,
            audit_log: AuditLog::new(),
        })
    }

    pub fn sign_request(&self, nonce: u64, command: &str) -> [u8; 32] {
        let mut msg = Vec::with_capacity(9 + command.len());
        msg.extend_from_slice(&nonce.to_be_bytes());
        msg.push(b':');
        msg.extend_from_slice(command.as_bytes());
        hmac_sha256(self.key.as_slice(), &msg)
    }

    pub fn verify_signed_request(
        &mut self,
        actor: &str,
        role: UserRole,
        nonce: u64,
        command: &str,
        mac_tag: &[u8; 32],
        now_secs: u64,
    ) -> Result<(), SecurityError> {
        let clean = command.trim();
        if clean.is_empty()
            || command.len() > MAX_COMMAND_LEN
            || !command
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == ' ')
        {
            self.audit_log
                .append(now_secs, actor, role, "invalid_cmd", false);
            return Err(SecurityError::InvalidInput {
                reason: "lệnh đầu vào vi phạm danh sách trắng ASCII",
            });
        }

        if nonce < self.min_valid_nonce || self.seen_nonces.contains(&nonce) {
            self.audit_log
                .append(now_secs, actor, role, "replay_rejected", false);
            return Err(SecurityError::InvalidInput {
                reason: "nonce đã được sử dụng hoặc quá hạn (chặn Replay Attack)",
            });
        }

        let expected = self.sign_request(nonce, command);
        if !constant_time_eq_fixed(&expected, mac_tag) {
            self.audit_log
                .append(now_secs, actor, role, "bad_mac", false);
            return Err(SecurityError::AuthenticationFailed);
        }

        self.seen_nonces.insert(nonce);
        self.nonce_fifo.push_back(nonce);
        while self.nonce_fifo.len() > self.max_tracked_nonces {
            if let Some(evicted) = self.nonce_fifo.pop_front() {
                self.seen_nonces.remove(&evicted);
                self.min_valid_nonce = self.min_valid_nonce.max(evicted.saturating_add(1));
            }
        }

        self.audit_log
            .append(now_secs, actor, role, clean, true);
        Ok(())
    }

    pub fn audit_log(&self) -> &AuditLog {
        &self.audit_log
    }
}

#[test]
fn replay_guard_blocks_tampering_replay_and_evicted_old_nonces() {
    let mut auth = ReplayGuardAuthenticator::new(b"SHARED_HMAC_KEY", 2).unwrap();

    let tag10 = auth.sign_request(10, "status");
    assert!(
        auth.verify_signed_request("ops", UserRole::Member, 10, "status", &tag10, 100)
            .is_ok()
    );
    // Phát lại nguyên vẹn gói hợp lệ với nonce = 10 -> bị chặn!
    assert!(
        auth.verify_signed_request("ops", UserRole::Member, 10, "status", &tag10, 101)
            .is_err()
    );
    // Sửa 1 byte lệnh với nonce mới -> bị chặn bởi HMAC hằng thời gian!
    assert!(matches!(
        auth.verify_signed_request("ops", UserRole::Member, 11, "statuz", &tag10, 102),
        Err(SecurityError::AuthenticationFailed)
    ));

    // Ghi nhận thêm nonce 11 và 12 -> đẩy nonce 10 ra khỏi cửa sổ max_tracked_nonces = 2
    let tag11 = auth.sign_request(11, "status");
    let tag12 = auth.sign_request(12, "status");
    auth.verify_signed_request("ops", UserRole::Member, 11, "status", &tag11, 103)
        .unwrap();
    auth.verify_signed_request("ops", UserRole::Member, 12, "status", &tag12, 104)
        .unwrap();

    // Nonce 10 dù đã rời BTreeSet vẫn bị chặn bởi `min_valid_nonce >= 11`!
    assert!(
        auth.verify_signed_request("ops", UserRole::Member, 10, "status", &tag10, 105)
            .is_err()
    );
    assert!(auth.audit_log().verify_chain().is_ok());
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Remzi H. Arpaci-Dusseau & Andrea C. Arpaci-Dusseau — *Operating Systems: Three Easy Pieces (OSTEP)*: Ch. 13–23 (Virtual Memory & Address Spaces).
2. The Rustonomicon — *Meet Safe and Unsafe Rust & Foreign Function Interface (FFI)* (<https://doc.rust-lang.org/nomicon/>).
3. Aleph One (Elias Levy) — *Smashing The Stack For Fun And Profit* (Phrack 49, 1996) & Adam Shostack — *Threat Modeling: Designing for Security* (Wiley, 2014).
