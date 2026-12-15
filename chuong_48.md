# Chương 48: Kiến trúc hệ thống: Từ khối đơn Monolith đến Microservices phân tán hiệu năng cao (Monolithic vs High-Performance Microservices)

## Giới thiệu & Mục tiêu học tập

Chào mừng bạn bước vào **Chủ đề 9: Thiết kế Hệ thống phân tán & Hiệu năng cao (*System Design & High-Performance Distributed Systems*)**. Trong bảy chủ đề đầu tiên, bạn đã rèn luyện từ cấu trúc thanh ghi CPU, bộ nhớ ngăn xếp và vùng nhớ tự do ([Chương 05](./chuong_05.md)), quy tắc sở hữu, vay mượn và vòng đời ([Chương 06](./chuong_06.md), [Chương 07](./chuong_07.md), [Chương 08](./chuong_08.md)), cơ chế xử lý lỗi tường minh `Result<T, E>` ([Chương 11](./chuong_11.md)), giao ước hành vi `trait` ([Chương 12](./chuong_12.md)), cho đến mô hình hóa miền *"Parse, don't validate"* ([Chương 20](./chuong_20.md)), bộ đệm liền kề ([Chương 26](./chuong_26.md)) và nền tảng phát triển theo đặc tả cùng AI ở Chủ đề 8. Từ chương này trở đi, chúng ta lắp ghép toàn bộ những viên gạch nền tảng đó để đứng trên vai trò **Kiến trúc sư Hệ thống (*System Architect*)**: quyết định ranh giới tiến trình, dự toán ngân sách độ trễ mạng, kiểm soát chi phí đám mây và thiết kế hàng rào chống sập dây chuyền cho những hệ thống phục vụ hàng triệu người dùng.

Trong ngành kỹ nghệ phần mềm hiện đại, ít câu hỏi nào gây ra nhiều cuộc tranh luận tốn kém như việc lựa chọn giữa **Khối đơn thống nhất (*Monolith*)** và **Hệ thống Vi dịch vụ phân tán (*Microservices*)**. Hàng loạt đội ngũ kỹ thuật đã nếm trái đắng khi coi Microservices là phép màu mặc định — và ba sự cố sản xuất kinh điển dưới đây là bài học xương máu dẫn đường cho toàn bộ chương học:

1. **Thảm họa "Khối đơn Phân tán" (*Distributed Monolith*) và Khuếch đại Độ trễ Đuôi**: Một công ty khởi nghiệp chỉ có ba kỹ sư nhưng chia sớm ứng dụng bán hàng thành mười lăm vi dịch vụ riêng biệt. Để hoàn tất một thao tác đặt hàng, yêu cầu từ điện thoại phải nhảy tuần tự qua sáu dịch vụ qua mạng HTTP/JSON. Nếu mỗi bước gọi hàm nội bộ trên RAM trước đây chỉ tốn khoảng `50` micro-giây và `0` byte đóng gói mạng, thì nay mỗi chặng RPC chịu thêm chi phí tuần tự hóa văn bản JSON cộng với độ trễ khứ hồi mạng (`1,8` mili-giây), thổi bay toàn bộ ngân sách SLA `10` mili-giây ngay trước chặng cuối cùng! Tệ hơn nữa, theo quy luật khuếch đại độ trễ đuôi, nếu mỗi dịch vụ đơn lẻ có xác suất phản hồi chậm bất thường $p = 1\%$ tại phân vị $p_{99}$, xác suất toàn bộ chuỗi sáu bước bị chậm tăng lên thành $1 - (1 - 0{,}01)^6 \approx 5{,}85\%$, và với hai mươi bước đồng bộ sẽ chạm tới gần `18%` số người dùng chịu chậm. Năm 2023, chính đội ngũ kiến trúc của Amazon Prime Video đã công bố trường hợp thực tế chuyển một đường ống giám sát âm thanh–hình ảnh từ nhiều thành phần phân tán tách rời quay về chạy hợp nhất trong một tiến trình khối đơn mô-đun duy nhất, giúp loại bỏ chi phí tuần tự hóa trung gian và cắt giảm hơn `90%` chi phí hạ tầng cho đường ống đó.
2. **Hóa đơn Đám mây Phình to và Đỉnh Độ trễ Dọn rác (*GC Tail Spikes*)**: Khi hệ thống thực sự đạt quy mô hàng chục đội ngũ độc lập cần tách tiến trình mạng, việc chọn ngôn ngữ triển khai quyết định trực tiếp mật độ đóng gói trên máy chủ Kubernetes. Một dịch vụ vừa và nhỏ viết bằng Java Spring Boot hay Node.js thường ngốn `250 MB` đến hơn `500 MB` bộ nhớ thường trú (*RSS*) ngay khi khởi động và mất nhiều giây khởi động lạnh (*cold start*), cộng thêm các khoảng dừng thu gom rác (*Stop-the-World GC pause*) làm vọt độ trễ đuôi $p_{99}$. Ngược lại, khi các công ty lớn như Discord (chuyển dịch vụ *Read States* từ Go sang Rust năm 2020) hoặc Cloudflare viết lại các dịch vụ lõi sang Rust, họ loại bỏ được gai độ trễ do GC và rút gọn mức tiêu thụ bộ nhớ xuống chỉ còn khoảng vài chục megabyte nhờ giải phóng tài nguyên tất định (*RAII Drop*).
3. **Sập Dây chuyền (*Cascading Failure*) và Tắc nghẽn Khóa `Mutex` Qua Mạng**: Trong hệ thống phân tán, một dịch vụ hạ nguồn chậm lại (ví dụ cơ sở dữ liệu kẹt I/O khiến mỗi truy vấn treo `3` giây) còn nguy hiểm hơn cả việc nó sập tức thì. Nếu dịch vụ thượng nguồn cứ liên tục gửi yêu cầu mới hoặc tệ hơn là **giữ chặt khóa `Mutex` trong lúc chờ mạng**, toàn bộ các luồng xử lý của máy chủ gọi sẽ xếp hàng nối đuôi, cạn kiệt bộ nhớ và làm sập luôn cả những chức năng không hề liên quan! Chỉ khi kết hợp **Ngắt mạch tự động (*Circuit Breaker*)**, **Vách ngăn chống tràn (*Bulkhead Isolation*)** và **Bộ đệm suy giảm duyên dáng (*Graceful Degradation*)** với kỷ luật không bao giờ giữ khóa qua I/O, hệ thống mới giữ được phần lõi sống sót giữa bão lỗi mạng.

Chương này đặt viên đá nền tảng cho toàn bộ Chủ đề 9, mở đường trực tiếp sang động cơ bất đồng bộ Tokio và cơ chế `epoll` ở [Chương 49](./chuong_49.md), mô hình Actor và kênh truyền thông điệp ở [Chương 50](./chuong_50.md), dịch vụ REST/gRPC thông lượng cao với Axum và Tonic ở [Chương 51](./chuong_51.md), bộ đệm phân tán Redis ở [Chương 52](./chuong_52.md), định lý CAP và đồng thuận Raft ở [Chương 53](./chuong_53.md), đại dự án Động cơ Xử lý Đơn hàng Phân tán ở [Chương 54](./chuong_54.md), cùng các mẫu mở rộng ngang tại [Chương 59](./chuong_59.md) và tầng vận chuyển mạng ở [Chương 65](./chuong_65.md). Mọi thuật ngữ Việt–Anh trong bài được chuẩn hóa thống nhất theo [Bảng thuật ngữ](./GLOSSARY.md).

Mục tiêu học tập của chương này:
- Phân biệt ranh giới giữa khối đơn truyền thống, khối đơn mô-đun và vi dịch vụ.
- Phân tích ngân sách độ trễ mạng, chi phí tuần tự hóa và kinh tế học đám mây.
- Thiết kế hợp đồng trait theo ngữ cảnh giới hạn giúp tách tiến trình không sửa lõi.
- Xây dựng bộ ngắt mạch chống sập dây chuyền cùng đồng hồ ảo tất định bằng Rust.
- Áp dụng vách ngăn RAII cô lập tài nguyên đồng thời và bộ đệm suy giảm duyên dáng.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Để cảm nhận chính xác sự khác biệt về độ trễ, ranh giới dữ liệu, cơ chế đóng gói và phòng vệ sự cố giữa ba hình thái kiến trúc, hãy hình dung một tổ chức bán lẻ thực phẩm và hàng tiêu dùng chuyển mình qua ba giai đoạn quy mô:

```text
┌──────────────────────────────────────────────────────────────────────────────────────────┐
│     HÌNH TƯỢNG HÓA: ĐẠI SIÊU THỊ CHUNG NỒI VS TRUNG TÂM CÓ VÁCH NGĂN VS PHỐ CHUYÊN DOANH │
├──────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                          │
│ [1] CLASSIC MONOLITH: ĐẠI SIÊU THỊ TẬP TRUNG CHUNG MỘT TỔNG KHO & CẦU DAO ĐIỆN           │
│ ┌──────────────────────────────────────────────────────────────────────────────────────┐ │
│ │ Quầy Rau củ ──(đi bộ 2 bước)──► Quầy Thịt cá ──(trộn sổ sách)──► Quầy Thu ngân       │ │
│ │   • Giao hàng nội bộ: Trao tay trực tiếp trong 1 giây (Zero-Copy in RAM).            │ │
│ │   • Rủi ro: Nhân viên Quầy Rau sửa nhầm cột tính thuế -> Cả siêu thị đóng cửa!       │ │
│ └──────────────────────────────────────────────────────────────────────────────────────┘ │
│                                                                                          │
│ [2] MODULAR MONOLITH: TÒA NHÀ CHIA GIAN ĐỘC LẬP, CỬA CHỐNG CHÁY & SỔ RIÊNG TỪNG GIAN     │
│ ┌─────────────────────────┐     Cổng giao ước      ┌───────────────────────────────────┐ │
│ │ Gian Kho Hàng           │════(Hợp đồng Trait)═══►│ Gian Điều Phối Đơn Hàng           │ │
│ │ (Sổ cái riêng, khóa cửa)│    Trao tay trong nhà  │ + Cầu dao Ngắt mạch (Breaker)     │ │
│ └─────────────────────────┘    (0 đóng gói mạng)   │ + Cửa ngăn chống tràn (Bulkhead)  │ │
│                                                    └───────────────────────────────────┘ │
│                                                                                          │
│ [3] MICROSERVICES: TUYẾN PHỐ CHUYÊN DOANH CÁCH XA NHAU — PHẢI ĐÓNG THÙNG GỬI XE TẢI      │
│ ┌────────────────┐  Đóng thùng (JSON/Proto)   ┌────────────────┐  Đường tắc / Mất điện   │
│ │ Cửa Hàng User  │ ═════► Xe tải qua phố ════►│ Cửa Hàng Order │ ══► Cầu dao ngắt ngay!  │
│ │ (Tiến trình A) │   (Tốn RTT + Serialization)│ (Tiến trình B) │     Đọc sổ tạm (Cache)  │
│ └────────────────┘                            └────────────────┘                         │
└──────────────────────────────────────────────────────────────────────────────────────────┘
```

1. **Siêu thị chung sổ sách (*Classic Monolith*)**: Mọi bộ phận từ quầy bánh mì, kho đông lạnh đến thu ngân đều đứng chung một sảnh lớn và ghi chung vào một cuốn sổ cái đặt trên bàn giữa nhà. Việc trao đổi thông tin giữa nhân viên cực kỳ nhanh vì chỉ cần đưa thẳng món hàng qua mặt quầy không cần đóng hộp. Nhưng khi doanh nghiệp tuyển tới hàng chục nhân viên mới, tất cả cùng chen chúc sửa chung một cuốn sổ cái: một sai sót ở quầy rau có thể làm khóa nhầm trang thu ngân, và hễ sửa mái che quầy bánh mì là phải đóng cửa cả tòa nhà để bảo trì chung.
2. **Tòa nhà thương mại mô-đun (*Modular Monolith*)**: Ban quản lý giữ mọi gian hàng dưới cùng một mái nhà để tận dụng tốc độ đi bộ trao hàng trực tiếp bằng tay (**gọi hàm trên RAM, không tốn đóng gói mạng**), nhưng xây tường ngăn rõ ràng giữa các gian. Gian Kho Hàng có sổ cái riêng, khóa kín cửa và chỉ tiếp nhận yêu cầu qua một ô cửa sổ tiêu chuẩn (**hợp đồng `trait` công khai**). Không một nhân viên quầy thu ngân nào được phép chui vào sổ sách của kho hàng để sửa trực tiếp. Điểm tuyệt vời của mô hình này là: nếu sau này Gian Kho Hàng đông khách gấp mười lần các gian khác, ban quản lý chỉ cần bứng nguyên Gian Kho Hàng ra một tòa nhà riêng bên kia đường, thay người giao hàng đi bộ bằng xe tải chạy qua ô cửa tiêu chuẩn cũ (**thay `InMemoryUserService` bằng `RemoteRpcUserProxy`**) mà toàn bộ quy trình bên trong quầy thu ngân không phải sửa lấy một dòng!
3. **Tuyến phố chuyên doanh (*Distributed Microservices*)**: Mỗi cửa hàng trở thành một tòa nhà độc lập có máy phát điện riêng, đường ống nước riêng và hàng rào bảo vệ riêng (**tiến trình độc lập + cơ sở dữ liệu riêng**). Lợi thế lớn nhất là khả năng chịu lỗi cô lập và mở rộng độc lập theo từng chuyên khoa. Nhưng cái giá phải trả ngay lập tức là **chi phí vận tải và đóng gói**: mỗi lần cửa hàng Đặt hàng cần hỏi thông tin ở cửa hàng Người dùng, nhân viên phải gói hồ sơ vào thùng các-tông dán nhãn (**tuần tự hóa JSON hoặc Protobuf**), gọi xe tải chạy ngoài đường phố đầy kẹt xe (**độ trễ mạng RTT**), rồi bên nhận mới rạch thùng đọc giấy (**giải mã**). Và nếu cửa hàng Người dùng bên kia đường đang kẹt xe hoặc mất điện mà nhân viên bên này cứ đứng ngoài cổng chờ suốt buổi, hàng dài khách đang xếp hàng ở quầy Đặt hàng sẽ ùn ứ nghẹt cứng cả tuyến phố. Do đó, tuyến phố chuyên doanh bắt buộc phải lắp **cửa chắn giới hạn người vào sảnh (*Bulkhead*)**, **cầu dao tự ngắt khi đường dây chập cháy (*Circuit Breaker*)**, và một **cuốn sổ ghi chú dự phòng (*Fallback Cache*)** để phục vụ tạm những thông tin ít thay đổi trong lúc chờ sửa dây điện.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Ba Hình thái Kiến trúc, Định luật Conway & Ngữ cảnh Giới hạn (*Bounded Contexts*)

Khi thiết kế phần mềm ở cấp độ hệ thống, ranh giới vật lý (tiến trình hệ điều hành, kết nối mạng) và ranh giới logic (mô-đun mã nguồn, quyền sở hữu dữ liệu) là hai trục hoàn toàn khác nhau. Nhầm lẫn hai trục này là nguyên nhân khiến rất nhiều dự án tự tạo ra gánh nặng mà không thu được lợi ích tương ứng.

1. **Khối đơn Truyền thống (*Classic Monolith*)**: Toàn bộ mã nguồn nghiệp vụ, xử lý giao thức và truy cập cơ sở dữ liệu được biên dịch vào một tệp nhị phân duy nhất, chạy trong một tiến trình duy nhất, và thường chia sẻ tự do các bảng dữ liệu trong cùng một cơ sở dữ liệu mà không có hàng rào đóng gói. Mô hình này rất mạnh ở giai đoạn chứng minh ý tưởng (*MVP*) vì vòng lặp biên dịch–kiểm thử cực ngắn và gọi hàm xuyên tính năng không tốn một byte mạng nào. Điểm gãy xuất hiện khi quy mô mã nguồn và số lượng lập trình viên vượt ngưỡng phối hợp thủ công: một thay đổi nhỏ ở mô-đun thanh toán vô tình phụ thuộc vào bảng nội bộ của mô-đun người dùng, tạo ra mạng lưới phụ thuộc chằng chịt (*Big Ball of Mud*), làm chậm mọi lần phát hành.
2. **Khối đơn Mô-đun (*Modular Monolith*)**: Vẫn biên dịch thành một tệp nhị phân duy nhất và chạy trên cùng một tiến trình bộ nhớ, nhưng toàn bộ hệ thống được chia thành các **Ngữ cảnh Giới hạn (*Bounded Contexts*)** độc lập theo phương pháp Thiết kế Hướng Miền (*Domain-Driven Design — DDD*). Mỗi mô-đun hoặc crate con trong Rust sở hữu độc quyền các cấu trúc dữ liệu nội bộ và bảng lưu trữ riêng; mọi giao tiếp giữa các miền bắt buộc phải đi qua một **giao ước công khai (`pub trait`)** cùng các đối tượng truyền tải dữ liệu (*DTO*) tường minh. Tại tầng trình biên dịch, hệ thống mô-đun và quy tắc hiển thị `pub` / riêng tư mặc định của Rust đóng vai trò người gác cổng nghiêm ngặt: nếu miền Đơn hàng cố tình đọc trường nội bộ của miền Kho hàng hoặc truy vấn chéo bảng không qua giao ước, `rustc` chặn đứng ngay lúc biên dịch.
3. **Vi dịch vụ Phân tán (*Distributed Microservices*)**: Mỗi ngữ cảnh giới hạn được tách ra thành một tiến trình hệ điều hành độc lập (thường đóng gói trong một container riêng), quản lý **cơ sở dữ liệu riêng (*Database per Service*)**, có chu kỳ triển khai riêng và giao tiếp với phần còn lại qua mạng máy tính (HTTP/REST với `Axum` hoặc RPC nhị phân gRPC với `Tonic` ở [Chương 51](./chuong_51.md)).

Từ phân tích trên nổi lên một phản mẫu nguy hiểm bậc nhất trong thiết kế hệ thống: **Khối đơn Phân tán (*Distributed Monolith*)**. Đó là trạng thái bạn đã cắt rời ứng dụng thành hàng chục tiến trình mạng khác nhau (phải gánh đủ mọi rủi ro mạng chập chờn, độ trễ RPC, truy vết phân tán, và đường ống CI/CD phức tạp), nhưng các dịch vụ đó **vẫn dùng chung bảng cơ sở dữ liệu** hoặc **phải triển khai đồng thời cùng một phiên bản** vì dữ liệu và logic vẫn dính chặt vào nhau! Khi hai dịch vụ vẫn chia sẻ chung bảng CSDL (`shared_db_tables > 0`), bất kỳ thay đổi lược đồ nào ở bảng đó đều buộc cả hai đội phải phối hợp triển khai cùng lúc — triệt tiêu hoàn toàn lý do tồn tại lớn nhất của Microservices là **tính tự chủ triển khai**.

Mối quan hệ này được tổng kết bởi **Định luật Conway (*Conway's Law*)**: cấu trúc thiết kế của một hệ thống có xu hướng phản chiếu cấu trúc giao tiếp của tổ chức tạo ra nó. Vi dịch vụ sinh ra để giải quyết bài toán **mở rộng quy mô tổ chức và độ lệch tải cực đoan**: khi có nhiều đội kỹ sư độc lập cần phát hành không giẫm chân lên nhau, hoặc khi một phân hệ xử lý video/AI cần `50` máy chủ cấu hình GPU trong khi phân hệ quản lý hồ sơ người dùng chỉ cần `2` máy chủ CPU nhỏ. Trong cấu trúc `BoundedContextSpec` của crate `ch48`, nguyên tắc *"Monolith First"* được lượng hóa tường minh: nếu nhóm phát triển còn nhỏ (`team_count <= 2`, ít người dùng), nếu vẫn còn bảng CSDL dùng chung (`shared_db_tables > 0`), hoặc nếu chuỗi gọi đồng bộ quá sâu (`sync_hop_fanout >= 8`) trong khi không có sự chênh lệch tải rõ rệt, kiến trúc nên duy trì `ModularMonolith` và tập trung tách sạch ranh giới trait trước khi trả giá cho ranh giới mạng.

---

### 2. Ngân sách Độ trễ, Chi phí Tuần tự hóa & Khuếch đại Đuôi (*Latency Budget & Tail Amplification*)

Khi tách một lời gọi hàm trong RAM thành một cuộc gọi mạng giữa hai Microservices, lập trình viên không chỉ đổi cú pháp từ `user_service.get_user(id)` sang `http_client.get(...)` — họ đang thay đổi hoàn toàn thang đo vật lý của phần cứng từ **nano-giây** sang **mili-giây**.

Hãy đối chiếu thang đo độ trễ phần cứng và hệ điều hành thực tế trên một máy chủ hiện đại:

| Thao tác hệ thống | Thang thời gian điển hình | Ghi chú cơ học phần cứng & hệ điều hành |
|---|---|---|
| Truy cập thanh ghi / L1 Cache CPU | `~0,5 – 1 ns` | Dữ liệu nằm sẵn gần lõi xử lý, gần như tức thời. |
| Gọi hàm qua giao ước trong RAM (`Modular Monolith`) | `~1 – 15 ns` | Gọi tĩnh (`impl Trait`) được nội tuyến (*inline*) thành `0` chi phí; gọi động (`&dyn Trait`) mất một bước tra bảng ảo *vtable* và nhảy lệnh. |
| Truy cập bộ nhớ chính DRAM | `~80 – 100 ns` | Xảy ra khi trượt bộ nhớ đệm L3 (*Cache Miss*). |
| Chuyển qua socket `loopback` cùng máy (`127.0.0.1`) | `~20.000 – 80.000 ns` (`20–80 µs`) | Phải đi qua lời gọi hệ thống (*syscall*), sao chép bộ đệm vào nhân Linux, ngăn xếp TCP/IP và đánh thức tiến trình qua `epoll`. |
| Gọi RPC nội bộ cùng vùng Datacenter (cùng *AZ*) | `~500.000 – 2.000.000 ns` (`0,5–2 ms`) | Cộng thêm thời gian truyền vật lý qua switch, hàng đợi card mạng và chi phí mã hóa TLS. |
| Tuần tự hóa + Giải mã gói tin `JSON` vs `Protobuf` | `~5 – 100 µs` tùy kích thước | `JSON` phải quét UTF-8, phân tích tên trường lặp lại, cấp phát `String` trên Heap; nhị phân `Protobuf` đọc thẻ số nguyên gọn hơn nhiều. |

Nhìn vào thang số học trên, một lời gọi hàm trong cùng tiến trình nhanh hơn một lời gọi RPC qua mạng nội bộ từ **vài chục nghìn đến hơn một trăm nghìn lần**! Ngoài thời gian di chuyển tín hiệu qua dây mạng (*Network RTT*), hai kẻ ăn cắp CPU thầm lặng khác trong hệ thống Microservices là **Chi phí Tuần tự hóa (*Serialization Overhead*)** và **Khuếch đại Độ trễ Đuôi (*Tail Latency Amplification*)**:

1. **Chi phí Tuần tự hóa hai đầu (*Encode + Decode*)**: Trong kiến trúc Modular Monolith viết bằng Rust, khi mô-đun Đơn hàng truyền cấu trúc `UserProfile` sang bước xử lý kế tiếp, cơ chế **Di chuyển (*Move Semantics*)** hoặc **Vay mượn (`&UserProfile`)** chỉ sao chép vài byte con trỏ trên thanh ghi/ngăn xếp mà **không sao chép nội dung chuỗi trên Heap** (`WireCodec::InMemoryZeroCopy`: `0` byte trên dây, `0` ns tuần tự hóa). Khi tách ra mạng, dịch vụ A phải biến cấu trúc bộ nhớ thành luồng byte (`serialize`), gửi qua TCP, rồi dịch vụ B cấp phát bộ nhớ mới để dựng lại cấu trúc (`deserialize`). Nếu dùng `JsonText`, mỗi bản ghi mang theo toàn bộ tên khóa dạng chuỗi (như `"username"`, `"email"`) lặp đi lặp lại hàng triệu lần, có thể tăng kích thước gói tin gấp đôi so với nhị phân `ProtobufBinary` và đốt thêm hàng chục micro-giây CPU cho việc cấp phát Heap và phân tích cú pháp.
2. **Khuếch đại Độ trễ Đuôi (*The Tail at Scale*)**: Trong tài liệu kinh điển của Jeff Dean và Luiz André Barroso tại Google, nếu một dịch vụ có độ trễ trung bình rất thấp (`1 ms`) nhưng ở phân vị thứ 99 ($p_{99}$, tức `1%` số yêu cầu) bị chậm lên `50 ms` do rác bộ nhớ, tranh chấp khóa hay nhiễu mạng, thì điều gì xảy ra khi một yêu cầu của người dùng phải gọi qua $k$ dịch vụ độc lập? Để *cả* yêu cầu kết thúc nhanh, **tất cả $k$ chặng đều phải nhanh** (nếu gọi nối tiếp hoặc rẽ nhánh đồng bộ rồi gộp kết quả). Xác suất để có *ít nhất một* chặng bị rơi vào đuôi chậm được tính chính xác bằng:

$$P(\text{slow}) = 1 - (1 - p)^k$$

Với $p = 0{,}01$ ($1\%$) tại mỗi dịch vụ: nếu đi qua $k = 6$ dịch vụ, xác suất chậm đuôi vọt lên $1 - 0{,}99^6 \approx 5{,}85\%$; với $k = 20$ dịch vụ là $18{,}2\%$; và với $k = 100$ truy vấn phân tán song song thì tới **$63{,}4\%$** số lượt tải trang của người dùng phải chờ dịch vụ chậm nhất! Đó là lý do các hệ thống phân tán hiệu năng cao luôn phải truyền **Ngân sách Độ trễ (*Latency Budget / Deadline Propagation*)**: nếu tổng SLA cho phép là `10 ms` mà sau `4` chặng đã tiêu tốn hết `9 ms`, chặng thứ `5` phải từ bỏ ngay lập tức (`LatencyBudgetExceeded`) thay vì cố chạy tiếp trong vô vọng rồi trả kết quả về cho một máy khách đã ngắt kết nối từ lâu.

```text
SO SÁNH ĐƯỜNG ĐI THỰC THI: MODULAR MONOLITH (IN-PROCESS) VS MICROSERVICE RPC CHAIN
──────────────────────────────────────────────────────────────────────────────────────────
[A] MODULAR MONOLITH (CÙNG TIẾN TRÌNH RUST — ZERO-COPY & IN-MEMORY DISPATCH)
  OrderCoordinator ──(trait call ~15ns)──► InMemoryUserService::get_user(&self, id)
        │                                       │
        │  Truyền tham chiếu/Move (0 B mạng)    │  Đọc trực tiếp RwLock<HashMap> trên RAM
        ◄────────────────── Ok(UserProfile) ────┘  Tổng 6 bước: ~480 µs | Wire: 0 B | Còn 9,52 ms

[B] MICROSERVICES CHUỖI 6 CHẶNG (JSON OVER HTTP — ĐỨT NGÂN SÁCH SLA 10 ms!)
  Client ─► [Hop 1: Auth] ─► [Hop 2: User] ─► [Hop 3: Fraud] ─► [Hop 4: Tax] ─► [Hop 5: Inv] ─► [Hop 6]
               │                │                │                │                │               │
           JSON+1.8ms       JSON+1.8ms       JSON+1.8ms       JSON+1.8ms       JSON+1.8ms      ❌ CÒN 0,37 ms
           (~1,93ms)        (~3,85ms)        (~5,78ms)        (~7,70ms)        (~9,63ms)       CẦN 1,93 ms!
  => Tổng thời gian vượt trần SLA -> `LatencyBudget::consume_hop` chặn trước khi gửi Hop 6!
```

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Một đội kỹ sư tách luồng thanh toán vốn chạy ổn định trong khối đơn (tốn `0,5 ms` nội bộ) thành một chuỗi `6` dịch vụ Microservices gọi nối tiếp nhau qua JSON/HTTP để đạt "chuẩn kiến trúc hiện đại". Mỗi dịch vụ tự xử lý mất `80 µs`, tuần tự hóa + giải mã JSON mất `46 µs`, và độ trễ mạng nội bộ hai chiều (*RTT*) mỗi chặng là `1,8 ms`. Ngân sách SLA toàn tuyến quy định cứng ở mức `10 ms`. Ngoài ra, mỗi dịch vụ đơn lẻ có xác suất chậm bất thường ở phân vị $p_{99}$ là `1%` ($p = 0{,}01$). Hãy tính toán và nhận định:
1. Tổng thời gian tối thiểu nếu chạy trót lọt cả `6` chặng là bao nhiêu, và chặng thứ mấy sẽ chạm ngưỡng vượt ngân sách `10 ms`?
2. Xác suất để một yêu cầu bất kỳ bị dính độ trễ đuôi $p_{99}$ của ít nhất một trong `6` dịch vụ là bao nhiêu phần trăm? Nếu không truyền *Deadline / Latency Budget* từ chặng 1 sang chặng 6, điều gì sẽ xảy ra khi mạng hơi nghẽn nhẹ ở chặng 1?

- **Phân tích**:
  1. Mỗi chặng tiêu tốn $80\ \mu\text{s} + 46\ \mu\text{s} + 1.800\ \mu\text{s} = 1.926\ \mu\text{s} \approx 1{,}926\ \text{ms}$. Tổng `6` chặng đòi hỏi $6 \times 1{,}926 = 11{,}556\ \text{ms} > 10\ \text{ms}$! Sau `5` chặng đầu, hệ thống đã tiêu tốn $5 \times 1{,}926 = 9{,}630\ \text{ms}$, chỉ còn lại `0,370 ms` trong ngân sách — nên ngay ở **chặng thứ `6`**, yêu cầu chắc chắn vượt ngưỡng SLA `10 ms`. (Đây cũng chính là kịch bản số liệu trong `run_demo()` của `ch48`!)
  2. Theo công thức khuếch đại độ trễ đuôi, xác suất không có chặng nào chậm là $(1 - 0{,}01)^6 = 0{,}99^6 \approx 0{,}9415$, suy ra xác suất có ít nhất một chặng rơi vào đuôi chậm là $1 - 0{,}9415 = 5{,}85\%$ — gấp gần **6 lần** tỷ lệ chậm của một tiến trình khối đơn! Nếu không truyền *Deadline* xuống các chặng sau, khi chặng 1 nghẽn mất `11 ms`, máy khách đã hết kiên nhẫn đóng kết nối và gửi thử lại (*retry*), nhưng các chặng `2..=6` vẫn mù quáng chạy tiếp cho một yêu cầu đã chết, tạo ra bão tải vô ích trên toàn cụm máy chủ.
</details>

---

### 3. Kinh tế học Đám mây (*Cloud Economics*), Quản lý Bộ nhớ & Độ trễ Đuôi

Khi tổ chức thực sự cần triển khai hàng chục hoặc hàng trăm Microservices, câu hỏi tiếp theo chuyển sang bình diện **Kinh tế học Đám mây (*Cloud Economics*)**: hạ tầng Kubernetes và các nhà cung cấp đám mây tính tiền dựa trên hai tài nguyên vật lý đắt đỏ nhất là **lõi vCPU** và **dung lượng RAM**.

Tại sao cùng một logic nghiệp vụ phục vụ `24.000` yêu cầu mỗi giây (*RPS*), chi phí máy chủ lại chênh lệch hàng lần giữa các nền tảng thực thi khác nhau? Nguyên nhân nằm trực tiếp ở cơ chế biên dịch và vòng đời bộ nhớ trong nhân hệ điều hành:

- **Dung lượng Thường trú (*RSS — Resident Set Size*) & Mật độ Pod**: Các nền tảng chạy trên máy ảo hoặc trình thông dịch (như JVM hay Node.js/V8) buộc phải nạp toàn bộ máy ảo, trình biên dịch JIT, bảng ánh xạ đối tượng và vùng đệm *Heap* tối thiểu ngay khi tiến trình thức dậy — thường dao động từ `250 MB` đến `512 MB` cho mỗi bản sao (*pod*) ngay cả khi chưa xử lý nhiều dữ liệu. Ngược lại, Rust biên dịch thẳng ra **mã máy gốc (*native machine code*)**, không có máy ảo trung gian và chỉ liên kết những gì chương trình thực sự dùng. Một dịch vụ web/gRPC viết bằng Rust thường chỉ chiếm `8 MB – 20 MB` RSS. Trên một nút máy chủ `16 GiB` RAM (sau khi trừ `1 GiB` cho nhân hệ điều hành và kubelet, còn `15 GiB = 15.360 MiB`), nếu mỗi pod cộng thêm `16 MiB` phụ phí container, một pod Rust tổng chỉ tốn `30 MiB` — cho phép nhồi hơn `500` pod trên một nút, trong khi pod JVM `528 MiB` chỉ xếp được tối đa `29` pod!
- **Thời gian Khởi động Lạnh (*Cold Start*)**: Khi lưu lượng tăng đột biến lúc `20:00` tối, bộ tự động mở rộng (*Autoscaler*) cần bật thêm các bản sao mới trong tích tắc. Quá trình khởi động máy ảo, nạp lớp và làm nóng trình biên dịch JIT thường mất vài giây đến hàng chục giây (dù các công nghệ mới như GraalVM native image hay CRaC trên JVM đã cải thiện đáng kể thời gian khởi động). Tệp nhị phân tĩnh của Rust sẵn sàng lắng nghe cổng mạng trong vòng vài mili-giây, lý tưởng cho môi trường Serverless và Auto-scaling phản ứng nhanh.
- **Độ trễ Đuôi từ Bộ thu gom Rác (*Garbage Collection*) so với RAII Tất định**: Trong các ngôn ngữ dùng GC, khi bộ nhớ Heap chạm ngưỡng, bộ thu gom rác phải duyệt đồ thị con trỏ để tìm vùng nhớ chết. Ngay cả những bộ GC hiện đại (như ZGC hoặc Go GC phân vùng đồng thời) vẫn tiêu tốn thêm CPU nền và đôi khi tạo ra các xung trễ bất chợt ở phân vị $p_{99}$ hoặc $p_{99.9}$, đồng thời buộc lập trình viên phải cấp dư bộ nhớ Heap gấp `2x`–`3x` lượng dữ liệu sống để tránh GC chạy liên tục. Rust loại bỏ hoàn toàn GC nhờ **Quyền sở hữu (*Ownership*)**: thời điểm giải phóng mọi vùng nhớ được trình biên dịch chèn tĩnh vào đúng điểm kết thúc phạm vi (`Drop`), phân bổ đều chi phí giải phóng thành hằng số cực nhỏ trên từng yêu cầu thay vì tích tụ thành cơn sóng thần dừng hệ thống.

Dĩ nhiên, một kỹ sư trưởng tỉnh táo **không bao giờ tin mù quáng vào bảng con số tiếp thị**: với các ứng dụng CRUD đơn giản mà nút thắt nằm ở truy vấn đĩa chậm của cơ sở dữ liệu (`50 ms` SQL query), việc đổi ngôn ngữ từ Go hay Java sang Rust không giúp truy vấn SQL chạy nhanh hơn, và chi phí học Rust ban đầu có thể cao hơn. Giá trị kinh tế áp đảo của Rust tỏa sáng rực rỡ ở các dịch vụ tầng nóng (*hot path*), bộ cân bằng tải, API Gateway, động cơ xử lý luồng dữ liệu, và môi trường cụm hàng nghìn microservice nơi RAM và $p_{99}$ trực tiếp quyết định hóa đơn hạ tầng hàng tháng.

```text
SO SÁNH ĐÓNG GÓI BỘ NHỚ TRÊN CÙNG MỘT NÚT KUBERNETES 16 GiB RAM (TRỪ 1 GiB HỆ ĐIỀU HÀNH)
──────────────────────────────────────────────────────────────────────────────────────────
  [NÚT CHẠY JVM SPRING BOOT — 512 MiB RSS + 16 MiB overhead = 528 MiB/pod]
  ┌───────┬───────┬───────┬─── ... ───┬───────┬──────────────────────────┐
  │ Pod 1 │ Pod 2 │ Pod 3 │           │Pod 29 │ (Dư 48 MiB không nhét đủ)│ -> Tối đa 29 pods!
  └───────┴───────┴───────┴─── ... ───┴───────┴──────────────────────────┘    p99: ~2ms + 45ms GC

  [NÚT CHẠY RUST 2024 NATIVE — 14 MiB RSS + 16 MiB overhead = 30 MiB/pod]
  ┌─┬─┬─┬─┬─┬─┬─┬─┬─┬─┬─┬─┬─ ... ──────────────────────────────────────┐
  │1│2│3│4│5│6│7│8│9│.│.│.│  512 pods nhồi gọn trong 15.360 MiB!       │ -> Mật độ gấp >17 lần!
  └─┴─┴─┴─┴─┴─┴─┴─┴─┴─┴─┴─┴─ ... ──────────────────────────────────────┘    p99: ~2ms (0ms GC!)
  (Số liệu minh họa mô hình `ClusterNodeSpec`; thực tế phải đo profile trên workload cụ thể.)
```

---

### 4. Máy Trạng thái Ngắt mạch (*Circuit Breaker*), Ranh giới Lỗi & Kỷ luật Khóa Không Chặn

Khi chuyển từ gọi hàm trong RAM sang gọi mạng qua Microservices, thất bại không còn là ngoại lệ hiếm hoi mà là **trạng thái vận hành bình thường**. Một dịch vụ hạ nguồn có thể mất kết nối tạm thời khi nâng cấp, bị tràn hàng đợi TCP hoặc sụt giảm hiệu năng cục bộ.

Nếu không có cơ chế bảo vệ, phản xạ tự nhiên của máy khách là **Thử lại (*Retry*)** — và đó là mồi lửa cho thảm họa **Bão thử lại (*Retry Storm*)** dẫn tới **Sập dây chuyền (*Cascading Failure*)**: giả sử Dịch vụ Kho hàng đang quá tải ở mức `105%` công suất nên phản hồi chậm `2` giây. Dịch vụ Đơn hàng thấy quá hạn liền thử lại `3` lần cho mỗi yêu cầu; dịch vụ Cổng API phía trên thấy Đơn hàng chậm lại cũng thử lại `3` lần nữa. Chỉ trong vài giây, lưu lượng thực tế đổ xuống Kho hàng bị nhân lên $3 \times 3 = 9$ lần đúng vào lúc Kho hàng đang hấp hối, khóa chết mọi nỗ lực tự phục hồi của nó và kéo sập ngược lên cả Cổng API!

**Bộ ngắt mạch tự động (*Circuit Breaker*)** giải quyết bài toán này bằng một máy trạng thái hữu hạn gồm ba pha tách biệt:

```text
CHUYỂN TRẠNG THÁI VÀ BẢO VỆ ĐỒNG THỜI TRONG `CircuitBreaker`
──────────────────────────────────────────────────────────────────────────────────────────
                     [lỗi hạ tầng >= threshold]
             ┌─────────────────────────────────────────┐
             │                                         ▼
        ┌─────────┐                               ┌─────────┐
        │ CLOSED  │  (Đặt lại failure_count = 0) │  OPEN   │ ◄── Đang mở: TỪ CHỐI NHANH
        │ (Đóng)  │                               │  (Mở)   │     (0 cuộc gọi sang đích!)
        └─────────┘                               └─────────┘
             ▲                                         │
             │                                         │ [now_ms - opened_at >= cooldown_ms]
     [probe thành công]                                ▼
             │                                    ┌──────────┐
             └────────────────────────────────────│ HALF-OPEN│ ◄── Chỉ cho `max_probes` (1)
                                                  │ (Nửa mở) │     yêu cầu đi qua thăm dò!
                                                  └──────────┘
                                                       │ [probe thất bại -> mở lại ngay]
                                                       └──────────────────────────► [OPEN]
```

Để một bộ ngắt mạch Rust đạt chuẩn sản xuất chứ không phải đồ chơi minh họa, bốn bất biến sau đây mang tính bắt buộc tuyệt đối:

1. **Phân biệt Lỗi Nghiệp vụ với Sự cố Hạ tầng (`is_infrastructure_failure`)**: Đây là lỗi thiết kế phổ biến nhất ngoài thực tế. Nếu khách hàng gửi mã `user_id = 999` không tồn tại và dịch vụ Người dùng trả về `Err(ServiceError::NotFound)` (tương ứng HTTP `404`), hay người dùng nhập tên sản phẩm rỗng gây `ValidationFailed` (HTTP `400`), điều đó chứng minh dịch vụ đích **vẫn đang chạy cực kỳ khỏe mạnh** và trả lời chính xác quy tắc nghiệp vụ! Nếu bạn đếm `NotFound` vào `failure_count`, chỉ cần vài khách hàng gõ nhầm mã đơn sẽ vô tình kích hoạt ngắt mạch, tạo ra một cuộc tấn công từ chối dịch vụ (*DoS*) chặn đứng *toàn bộ* người dùng hợp lệ khác! Chỉ `ServiceError::Unavailable` (lỗi `5xx`, từ chối kết nối) và `ServiceError::Timeout` mới được tính là sự cố hạ tầng làm nhảy mạch; ngược lại, phản hồi `NotFound` thậm chí phải gọi `record_success()` để đặt lại bộ đếm lỗi liên tiếp trong trạng thái `Closed` và cho phép khép mạch ở `HalfOpen`.
2. **Chặn Đàn bò Giẫm đạp ở `HalfOpen` bằng `probes_in_flight`**: Khi hết thời gian hồi sức (`cooldown_ms`), nếu có `1.000` luồng đồng thời cùng gọi `allow_request()`, một cài đặt ngây thơ chỉ kiểm tra `state == HalfOpen` rồi trả `true` cho tất cả sẽ thả cả `1.000` yêu cầu lao xuống đánh sập dịch vụ vừa mới khởi động lại! Trong `ch48`, `CircuitBreaker` duy trì biến đếm `probes_in_flight` và ngưỡng `half_open_max_probes` (mặc định bằng `1`). Yêu cầu đầu tiên chứng kiến `elapsed >= cooldown_ms` sẽ chuyển trạng thái sang `HalfOpen` và chiếm ngay `probes_in_flight = 1`; `999` yêu cầu đến ngay sau đó trong cùng mili-giây sẽ bị từ chối nhanh (`false`) cho tới khi yêu cầu thăm dò duy nhất kia hoàn tất và báo kết quả!
3. **Trừu tượng hóa Đồng hồ `Clock` Tất định thay vì `std::thread::sleep`**: Phiên bản thô sơ dùng `Instant::now()` cứng bên trong `CircuitBreaker` buộc mọi bài kiểm thử đơn vị phải gọi `thread::sleep(Duration::from_millis(250))` — vừa làm chậm bộ kiểm thử, vừa tạo lỗi chập chờn (*flaky tests*) khi máy chủ CI bị quá tải CPU, lại vừa khó kiểm soát biên chính xác từng mili-giây (`499 ms` vs `500 ms`). Bằng cách truyền một đối tượng thực thi giao ước `pub trait Clock: Send + Sync`, mã kiểm thử và mô phỏng dùng `VirtualClock` (`AtomicU64`) để tua thời gian tới từng mili-giây chính xác với độ trễ `0 ms`, còn môi trường sản xuất truyền `MonotonicClock` dựa trên `Instant::now()`.
4. **Kỷ luật Không bao giờ giữ `Mutex` qua Lời gọi Dịch vụ (*Never Hold Locks Across I/O*)**: Hãy nhìn kỹ luồng thực thi trong `OrderCoordinatorService::create_order` dưới đây — đây là một bẫy hiệu năng chết người mà rất nhiều kỹ sư Rust mắc phải khi bọc trạng thái dùng chung trong `Mutex`:

```text
SƠ ĐỒ DẤU VẾT KHÓA `Mutex<CircuitBreaker>` & THỰC THI ĐỒNG THỜI TRONG `create_order`
──────────────────────────────────────────────────────────────────────────────────────────
❌ CÁCH VIẾT TỬ THẦN (GIỮ KHÓA QUA LỜI GỌI MẠNG):
  Thread 1: lock(breaker) ──► allow_request() ──► [CHỜ MẠNG 3.000 ms...] ──► record_success() ──► unlock
  Thread 2: lock(breaker) ──► [TREO CỨNG 3.000 ms CHỈ ĐỂ XIN VÀO IF!]
  Thread 3: lock(breaker) ──► [TREO CỨNG 6.000 ms!]  ==> Toàn server biến thành đơn luồng!

✅ CÁCH VIẾT CHUẨN MỰC CH48 (KHÓA NGẮN — NHẢ NGAY TRƯỚC KHI GỌI DỊCH VỤ):
  Bước 1 [~50 ns]:  { let mut b = self.circuit_breaker.lock()...; b.allow_request(now_ms) }
                    ▲ Khóa được DROP ngay cuối block `{ ... }` trước khi rời sang Bước 2!
  Bước 2 [I/O tự do]: self.user_service.get_user(user_id)
                    ▲ KHÔNG có Mutex nào bị giữ -> 100 luồng gọi song song thoải mái!
                    ▲ Thậm chí `get_user` gọi ngược lại `breaker_state()` cũng KHÔNG deadlock!
  Bước 3 [~50 ns]:  { let mut b = self.circuit_breaker.lock()...; b.record_success/failure() }
```

Trong unit test `coordinator_does_not_hold_breaker_mutex_during_service_call` của crate `ch48`, ta thậm chí chứng minh được bất biến này một cách thực nghiệm: dịch vụ giả `LockInspectingService` chủ động gọi ngược `coordinator.breaker_state()` ngay *bên trong* hàm `get_user`. Nếu `create_order` vẫn đang ôm khóa `Mutex<CircuitBreaker>`, bài kiểm thử sẽ bị khóa chết (*deadlock*) ngay lập tức; nhờ phạm vi khối `{ ... }` nhả khóa gọn gàng trước Bước 2, lời gọi hoàn thành trơn tru!

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Một lập trình viên tối ưu hóa hàm `OrderCoordinatorService::create_order` bằng cách viết:

```rust,ignore
let mut breaker = self.circuit_breaker.lock().unwrap();
if !breaker.allow_request(self.clock.now_ms()) {
    return Err(ServiceError::CircuitOpen);
}
match self.user_service.get_user(user_id) {
    Ok(user) => { breaker.record_success(); /* ... */ }
    Err(err) => { breaker.record_failure(self.clock.now_ms()); Err(err) }
}
```

Giả sử hàm `get_user(user_id)` gọi qua mạng mất `800 ms` và cấu hình có `500` yêu cầu gửi đến đồng thời trên `16` luồng máy chủ. Ngoài ra, hãy xem xét trường hợp khách hàng gửi `user_id = 999` không tồn tại (`Err(ServiceError::NotFound)`). Hai sự cố nghiêm trọng nào đang ẩn náu trong đoạn mã trên?

- **Phân tích**:
  1. **Thắt cổ chai toàn bộ máy chủ vì giữ `MutexGuard` qua lời gọi mạng (`I/O`)**: Biến `breaker` kiểu `MutexGuard<'_, CircuitBreaker>` sống suốt từ dòng đầu đến hết hàm `create_order` (bao gồm cả lúc thực thi `self.user_service.get_user(user_id)`). Do đó, tại một thời điểm chỉ có **duy nhất `1` luồng** trong số `16` luồng được phép chạy qua hàm `create_order` — các luồng còn lại bị nghẽn ngay ở `.lock()`, làm thông lượng của cả dịch vụ sụt xuống đúng `1 / 0,8s = 1,25 RPS` bất kể CPU rảnh hoàn toàn! Hơn thế nữa, mạch đang `Closed` lại biến thành nơi xếp hàng nối đuôi thay vì chạy song song.
  2. **Biến lỗi nghiệp vụ `NotFound` thành ngòi nổ sập dịch vụ (Self-DoS)**: Nhánh `Err(err)` ở cuối xử lý mọi lỗi giống hệt nhau bằng `breaker.record_failure(...)` mà không kiểm tra `!err.is_infrastructure_failure()`. Chỉ cần `3` người dùng liên tiếp gõ sai mã ID không tồn tại (`NotFound`), bộ ngắt mạch sẽ nhảy sang `Open` và chặn oan *mọi* khách hàng hợp lệ khác dù hệ thống người dùng đang hoàn toàn khỏe mạnh!
</details>

---

### 5. Vách ngăn Chống tràn (*Bulkhead Isolation*), RAII `Drop` & Suy giảm Duyên dáng

Một câu hỏi sắc bén thường được đặt ra trong các buổi phỏng vấn thiết kế hệ thống cấp cao là: ***"Nếu đã trang bị `CircuitBreaker` rồi, tại sao vẫn cần thêm mẫu `Bulkhead`?"***

Hãy xét kịch bản sau: giả sử `failure_threshold = 5` và mỗi yêu cầu gọi sang Dịch vụ Gợi ý Sản phẩm bị treo `10` giây mới kích hoạt `Timeout`. Trong khoảng `10` giây *đầu tiên* trước khi bất kỳ yêu cầu nào kịp báo lỗi `Timeout` về cho `CircuitBreaker` đếm, mạch vẫn đang ở trạng thái **`Closed`**! Nếu máy chủ có lưu lượng `500 RPS`, toàn bộ `5.000` yêu cầu ập vào trong `10` giây đó đều vượt qua `allow_request()` trót lọt và cùng lao vào chờ Dịch vụ Gợi ý Sản phẩm — làm cạn kiệt toàn bộ hồ kết nối, bộ mô tả tệp (*file descriptors*) hoặc luồng thực thi của máy chủ, khiến trang Thanh toán và Đăng nhập vốn không liên quan cũng chết theo!

**Vách ngăn chống tràn (*Bulkhead Pattern*)** — đặt tên theo các vách ngăn kín nước dưới khoang tàu thủy (một khoang bị thủng nước tràn vào cũng bị cô lập chứ không đánh chìm cả con tàu) — khắc phục điểm mù này bằng cách áp đặt **trần đồng thời cứng (*max_inflight*)** cho riêng từng phụ thuộc hạ nguồn:

- Trước khi chạm tới `CircuitBreaker` hoặc gọi RPC, yêu cầu phải giành được một suất trong `BulkheadGate::try_enter()`.
- Trong `ch48`, `BulkheadGate` dùng nguyên tử không khóa `Arc<AtomicUsize>` với vòng lặp `compare_exchange_weak`: nếu còn chỗ (`current > 0`), giảm bộ đếm đi `1` và trả về chứng từ **`GateGuard`**; nếu đã đầy (`current == 0`), từ chối tức thì bằng `Err(ServiceError::BulkheadFull)` mà không xếp hàng chờ đợi vô ích.
- Điều làm nên nét đẹp đặc trưng của Rust nằm ở cơ chế **RAII qua `Drop`**: chứng từ `GateGuard` mang một tham chiếu `Arc<AtomicUsize>` và cài đặt `impl Drop for GateGuard { fn drop(&mut self) { self.available.fetch_add(1, Ordering::Release); } }`. Dù hàm điều phối kết thúc bình thường, trả lỗi sớm qua toán tử `?` (như `CircuitOpen` hay `NotFound`), hay thậm chí hoảng loạn tháo ngăn xếp (*stack unwinding*), trình biên dịch bảo đảm `drop()` luôn được gọi để trả lại suất đúng một lần — **triệt tiêu 100% nguy cơ rò rỉ giấy phép (*permit leak*)** vốn rất dễ xảy ra ở C/C++ nếu quên gọi `release()` trên một nhánh lỗi ẩn.

Cuối cùng, khi `CircuitBreaker` đã chuyển sang trạng thái `Open` (hoặc dịch vụ đích mất khả dụng), thay vì luôn báo lỗi thẳng vào mặt người dùng, nhiều kịch bản cho phép kích hoạt **Suy giảm Duyên dáng (*Graceful Degradation*)** thông qua một bộ đệm cục bộ (`profile_cache` / `FallbackCache`):

- Với dữ liệu có thể chấp nhận độ cũ nhất định (*eventually consistent / stale-tolerant*) như tên hiển thị người dùng, huy hiệu hạng thành viên hoặc danh mục sản phẩm đề xuất, hệ thống có thể lấy bản chụp gần nhất từ bộ đệm và gắn nhãn tường minh `DataFreshness::StaleFallbackCache` lên `OrderRecord` để tầng hiển thị biết đường xử lý phù hợp.
- Ngược lại, tuyệt đối **không** dùng dữ liệu đệm cũ cho các phép kiểm tra bất biến tài chính hoặc tồn kho thực sự (số dư ngân hàng, số lượng hàng tồn cuối cùng, hoặc khóa chống trùng lặp thanh toán — bạn sẽ gặp lại ở [Chương 54](./chuong_54.md)). Kiểu `DataFreshness` giúp sự đánh đổi giữa tính sẵn sàng (*Availability*) và tính nhất quán (*Consistency*) trở nên minh bạch ngay trong hệ thống kiểu dữ liệu.

```text
SƠ ĐỒ AQUASCOPE (R / W / O) & VÒNG ĐỜI RAII TRONG `OrderCoordinatorService::create_order`
──────────────────────────────────────────────────────────────────────────────────────────
Lệnh / Khai báo Rust                              Quyền & Trạng thái Tài nguyên
──────────────────────────────────────────────────┼───────────────────────────────────────
pub fn create_order(&self, ...)                   │ self: mượn chia sẻ [R - -] (nhiều luồng)
  let Some(_gate) = self.bulkhead.try_enter()     │ CAS AtomicUsize: available -= 1
                                                  │ `_gate: GateGuard` sở hữu suất [R - O]
  let allowed = {                                 │
      let mut b = self.circuit_breaker.lock()?;   │ `b: MutexGuard` sống NGẮN trong `{ ... }`
      b.allow_request(now_ms)                     │
  };  ◄── `b` bị DROP! Khóa được giải phóng!      │ Breaker Mutex hoàn toàn RẢNH!
  if !allowed { ... return Err(CircuitOpen); }    │ Nếu thoát sớm -> `_gate` tự DROP (available += 1)!
  let res = self.user_service.get_user(user_id);  │ Gọi qua `Arc<dyn UserService>` (0 lock giữ!)
  ...                                             │ Khóa lại `circuit_breaker` ngắn để cập nhật
}  ◄── Cuối hàm: `_gate` tự động DROP             │ `available.fetch_add(1, Release)` (0 rò rỉ!)
```

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Một kỹ sư thiết kế ranh giới đa hình cho dịch vụ bằng đoạn mã Rust dưới đây và dự định truyền `Arc<dyn GenericUserService>` vào `std::thread::spawn` ở mô-đun điều phối:

```rust,ignore
use std::sync::Arc;

pub trait GenericUserService {
    fn get_user_with_tag<T>(&self, user_id: u64, tag: T) -> String;
}

pub fn attach_worker(svc: Arc<dyn GenericUserService>) {
    std::thread::spawn(move || {
        let _ = svc.get_user_with_tag(1, "vip");
    });
}
```

Khi chạy `rustc --edition 2024`, trình biên dịch sẽ từ chối đoạn mã trên ở hai điểm độc lập nhau. Hãy dự đoán **hai mã lỗi `rustc`** tương ứng và giải thích cách sửa chuẩn kiến trúc:

- **Phân tích**:
  1. **Lỗi `E0038: the trait GenericUserService is not dyn compatible`**: Một đối tượng trait `dyn GenericUserService` chỉ có thể tạo *vtable* (bảng con trỏ hàm ảo) tại thời điểm biên dịch nếu mọi phương thức gọi qua `dyn` đều có kích thước tham số và khung gọi xác định. Phương thức `get_user_with_tag<T>` chứa tham số kiểu tổng quát `<T>`, đồng nghĩa có vô hạn phiên bản đơn hình hóa tiềm năng nên không thể nhét vào một *vtable* cố định! Cách sửa chuẩn là bỏ generic khỏi phương thức trên giao ước dịch vụ (dùng kiểu cụ thể như `tag: &str` hoặc một kiểu enum miền tường minh).
  2. **Lỗi `E0277: dyn GenericUserService cannot be sent/shared between threads safely`**: Ngay cả sau khi bỏ `<T>`, `std::thread::spawn` yêu cầu closure truyền vào phải thỏa mãn `Send + 'static`. Đối với `Arc<dyn Trait>`, kiểu chỉ đạt `Send` khi bản thân `Trait` đó ràng buộc **cả `Send` lẫn `Sync`** (`pub trait UserService: Send + Sync`). Nếu thiếu `: Send + Sync`, bất kỳ kiểu cài đặt nào chứa `Rc` hoặc `RefCell` không an toàn đa luồng đều có thể lọt qua ranh giới trait và gây tranh chấp dữ liệu (*data race*) — nhưng trình biên dịch Rust đã chặn đứng lỗ hổng kiến trúc này từ lúc biên dịch!
</details>

---

### 6. Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

Bảng dưới đây đối chiếu trực diện cách hiện thực hóa cùng bài toán ranh giới dịch vụ, quản lý bộ nhớ, cô lập đồng thời và phòng vệ mạng giữa **C/C++**, nhóm **Python/JavaScript/Go**, và **Rust 2024**:

| Khía cạnh kiến trúc | `C / C++` | `Python / JavaScript / Go` | `Rust 2024` |
|---|---|---|---|
| **Ranh giới Đa hình Dịch vụ** | Con trỏ hàm thô `struct vtable*` hoặc lớp ảo C++: dễ gặp con trỏ treo (*dangling*) nếu đối tượng bị giải phóng trước worker thread. | Python/JS dùng *duck typing* (sai tên hàm chỉ lộ lúc runtime); Go dùng `interface` ngầm định (cẩn thận bẫy `typed nil` gây `panic`). | **`pub trait UserService: Send + Sync` + `Arc<dyn UserService>`**: kiểm tra đầy đủ chữ ký và an toàn đa luồng ngay lúc biên dịch. |
| **Mật độ Bộ nhớ & Độ trễ Đuôi** | Nhỏ gọn như Rust nhưng lập trình viên tự gánh toàn bộ rủi ro tràn bộ đệm, *Use-After-Free* và rò rỉ vùng nhớ Heap. | Python/JS/JVM/Go tiêu tốn RSS lớn (`100–600 MB` cho JVM/Node) và chịu ảnh hưởng khoảng dừng hoặc CPU nền của Garbage Collector tại phân vị $p_{99}$. | **Mã máy tĩnh + RAII tất định**: RSS chỉ vài chục MB, không có khoảng dừng GC, mật độ đóng gói pod trên cụm cao hơn rõ rệt. |
| **Giải phóng Suất Vách ngăn (`Bulkhead`)** | Phải tự gọi `sem_post` / `unlock` ở mọi nhánh `return`; quên một nhánh lỗi sớm là rò rỉ vĩnh viễn làm treo hệ thống. | Python cần `with`, JS cần `try/finally`, Go cần `defer`: nếu quên bọc từ phía người gọi, không có rào cản ép buộc tại hệ thống kiểu. | **Kiểu `GateGuard` cài đặt `Drop`**: trả slot tự động theo phạm vi sống của giá trị, không thể quên trên nhánh lỗi `?` hay khi tháo ngăn xếp. |
| **An toàn Đồng thời trên Bộ ngắt mạch** | Tự đặt `pthread_mutex_lock` thủ công; không có cơ chế ngăn giữ khóa quá lâu hay truy cập trường ngoài khóa (*data race* là UB). | Python có GIL; JS đơn luồng event loop; Go dùng `sync.Mutex` nhưng không bắt buộc trường dữ liệu phải nằm *bên trong* khóa (dễ quên khóa gây race lúc chạy). | **`Mutex<CircuitBreaker>` bọc chặt dữ liệu bên trong**: trình biên dịch ép buộc chỉ truy cập được trạng thái khi đang giữ `MutexGuard`, phạm vi `{ ... }` tự nhả khóa trước I/O. |
| **Định dạng Dữ liệu & Không Sao chép** | Truyền con trỏ struct thô nhanh nhưng dễ lệch căn chỉnh (*alignment*) hoặc lỗi *endianness* khi qua mạng. | JSON hoặc đối tượng động cấp phát lại liên tục trên Heap; Go có `encoding/json` dựa trên reflection chậm hơn nhiều so với mã sinh tĩnh. | **Tách `InMemoryZeroCopy` khỏi `WireCodec` qua mạng**: di chuyển/mượn không sao chép trong Modular Monolith, chuyển đổi DTO rõ ràng khi ra ranh giới RPC. |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Giữ `MutexGuard` của `CircuitBreaker` xuyên suốt lời gọi dịch vụ mạng**:
   - ❌ **Đối mẫu**: Khai báo `let mut cb = self.circuit_breaker.lock().unwrap();` ở đầu hàm điều phối rồi giữ biến `cb` đó đến tận khi `self.user_service.get_user()` trả về. Điều này ép mọi luồng gọi đồng thời xếp hàng nối đuôi nhau sau một kết nối mạng chậm và dễ gây deadlock nếu có gọi lồng.
   - ✅ **Chuẩn mực**: Giới hạn vòng đời của `MutexGuard` trong một khối `{ ... }` siêu ngắn chỉ đủ để kiểm tra `allow_request(now_ms)` và nhả khóa ngay trước bước gọi mạng, sau đó khóa lại trong tích tắc để ghi nhận kết quả.
2. **Đếm lỗi nghiệp vụ (`404 NotFound`, `400 ValidationFailed`) làm sập ngắt mạch**:
   - ❌ **Đối mẫu**: Ghi `if let Err(_) = result { breaker.record_failure(); }` khiến các phản hồi hợp lệ của hệ thống như "không tìm thấy mã khách hàng" cũng cộng dồn vào ngưỡng ngắt mạch và vô hiệu hóa toàn bộ dịch vụ.
   - ✅ **Chuẩn mực**: Cài đặt vị từ phân loại `ServiceError::is_infrastructure_failure()` chỉ trả `true` cho `Unavailable` và `Timeout`; xem `NotFound` như tín hiệu dịch vụ còn khỏe để gọi `record_success()` và chặn lỗi đầu vào `ValidationFailed` trước khi chạm tới mạng.
3. **Dùng `std::thread::sleep` và `Instant::now()` cứng trong bộ ngắt mạch**:
   - ❌ **Đối mẫu**: Gắn chặt `Instant::now()` vào lõi máy trạng thái khiến mọi unit test kiểm tra thời gian hồi sức (`cooldown`) phải ngủ thật hàng trăm mili-giây, chạy chậm và dễ sai lệch trên máy CI bận rộn.
   - ✅ **Chuẩn mực**: Tách nguồn thời gian qua giao ước `pub trait Clock: Send + Sync`, dùng `VirtualClock` (`AtomicU64`) để tua từng mili-giây chính xác `0 ms` khi kiểm thử và dùng `MonotonicClock` khi triển khai sản xuất.
4. **Cắt dịch vụ vi mô khi chưa tách ranh giới dữ liệu (`Distributed Monolith`)**:
   - ❌ **Đối mẫu**: Tạo hai tiến trình mạng riêng cho Đơn hàng và Người dùng nhưng vẫn trỏ cả hai vào chung một bảng `users` trong cùng CSDL, hoặc chia nhỏ ngay khi đội chỉ có 3 lập trình viên.
   - ✅ **Chuẩn mực**: Áp dụng *"Monolith First"* với `ModularMonolith`: đóng gói chặt mỗi miền sau một `pub trait` và sở hữu dữ liệu độc quyền, chỉ tách qua `RemoteRpcUserProxy` khi ranh giới bảng dữ liệu đã sạch và lợi ích tổ chức hoặc tải lệch vượt trội chi phí mạng.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Trước khi đọc kiến trúc đầy đủ bốn mô-đun trong crate `ch48`, hãy biên dịch và chạy lần lượt `5` thí nghiệm độc lập dưới đây (mỗi đoạn đều chạy thẳng bằng `rustc --edition 2024`) để kiểm chứng từng cơ chế cốt lõi của chương.

### Thí nghiệm 1: Ranh giới Đa hình bằng `trait` — Chuyển Modular Monolith sang RPC Proxy không sửa Caller

Thí nghiệm này chứng minh giá trị cốt lõi của kiến trúc *Modular Monolith* theo hướng giao ước `trait`: hàm điều phối `place_order` chỉ phụ thuộc vào `&dyn UserService`, nên việc nâng cấp từ gọi thẳng trong RAM sang gọi qua `SimulatedRpcProxy` không đòi hỏi sửa một ký tự nào trong logic đặt hàng.

```rust
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Eq)]
struct User {
    id: u64,
    name: String,
}

trait UserService: Send + Sync {
    fn get_user(&self, id: u64) -> Result<User, &'static str>;
}

struct InMemoryUsers {
    rows: HashMap<u64, User>,
}

impl UserService for InMemoryUsers {
    fn get_user(&self, id: u64) -> Result<User, &'static str> {
        self.rows.get(&id).cloned().ok_or("khong tim thay")
    }
}

struct SimulatedRpcProxy {
    backend: Arc<dyn UserService>,
    network_overhead_ns: u64,
}

impl UserService for SimulatedRpcProxy {
    fn get_user(&self, id: u64) -> Result<User, &'static str> {
        // Mô phỏng chi phí mạng + giải mã tại ranh giới tiến trình
        let _ = self.network_overhead_ns;
        self.backend.get_user(id)
    }
}

fn place_order(users: &dyn UserService, user_id: u64, item: &str) -> Result<String, &'static str> {
    let user = users.get_user(user_id)?;
    Ok(format!("Don hang '{}' cho {}", item, user.name))
}

fn main() {
    let mut rows = HashMap::new();
    rows.insert(1, User { id: 1, name: "An".to_string() });
    let local: Arc<dyn UserService> = Arc::new(InMemoryUsers { rows });

    // Chạy kiểu Modular Monolith (trực tiếp trong RAM)
    let r1 = place_order(local.as_ref(), 1, "Rust Book").unwrap();

    // Tách sang kiểu Microservice qua Proxy RPC mà `place_order` không đổi!
    let remote: Arc<dyn UserService> = Arc::new(SimulatedRpcProxy {
        backend: Arc::clone(&local),
        network_overhead_ns: 1_500_000,
    });
    let r2 = place_order(remote.as_ref(), 1, "Rust Book").unwrap();

    assert_eq!(r1, r2);
    println!("Thi nghiem 1 OK: {r1}");
}
```

### Thí nghiệm 2: Ngân sách Độ trễ, Chi phí Tuần tự hóa & Khuếch đại Đuôi

So sánh trực tiếp chi phí tính toán, lượng byte qua dây mạng và thời gian tích lũy khi thực thi một chuỗi `6` chặng dưới ba định dạng đóng gói (`InMemoryZeroCopy`, `ProtobufBinary`, `JsonText`), đồng thời tính xác suất khuếch đại độ trễ đuôi $1 - (1 - p)^k$.

```rust
#[derive(Clone, Copy)]
enum Codec { InMemory, Protobuf, Json }

impl Codec {
    fn wire_bytes(self, payload: usize) -> usize {
        match self {
            Self::InMemory => 0,
            Self::Protobuf => payload + 8,
            Self::Json => payload * 2 + 48,
        }
    }
    fn codec_ns(self, payload: usize) -> u64 {
        match self {
            Self::InMemory => 0,
            Self::Protobuf => 4_000 + (payload as u64) * 12,
            Self::Json => 18_000 + (payload as u64) * 55,
        }
    }
}

fn run_chain(hops: usize, codec: Codec, rtt_ns: u64, budget_ns: u64) -> Result<(u64, usize), usize> {
    let (mut elapsed, mut wire) = (0u64, 0usize);
    for step in 1..=hops {
        let cost = 80_000 + codec.codec_ns(512) + rtt_ns;
        if elapsed + cost > budget_ns {
            return Err(step); // Hết ngân sách SLA -> dừng ngay tại chặng `step`!
        }
        elapsed += cost;
        wire += codec.wire_bytes(512);
    }
    Ok((elapsed, wire))
}

fn main() {
    let mono = run_chain(6, Codec::InMemory, 0, 10_000_000).unwrap();
    let proto = run_chain(6, Codec::Protobuf, 1_500_000, 10_000_000).unwrap();
    let json_fail = run_chain(6, Codec::Json, 1_800_000, 10_000_000);

    assert_eq!(mono.1, 0);
    assert!(proto.1 < 3_500);
    assert_eq!(json_fail, Err(6)); // Chuỗi JSON đứt ngân sách 10ms đúng ở chặng 6!

    let tail_prob = 1.0 - (1.0 - 0.01_f64).powi(6);
    assert!((tail_prob - 0.0585).abs() < 0.001);
    println!(
        "Thi nghiem 2 OK: Monolith={}ns (0B) | Proto={}ns ({}B) | JSON={:?} | p99_6hops={:.2}%",
        mono.0, proto.0, proto.1, json_fail, tail_prob * 100.0
    );
}
```

### Thí nghiệm 3: Máy Trạng thái `CircuitBreaker` với Đồng hồ Ảo Tất định (`VirtualClock`)

Kiểm chứng toàn bộ vòng đời `Closed -> Open -> HalfOpen -> Closed` không dùng `thread::sleep`, bảo đảm rằng trong trạng thái `HalfOpen` chỉ đúng `1` yêu cầu thăm dò được đi qua tại một thời điểm và đồng hồ ảo tua chính xác từng mili-giây.

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State { Closed, Open, HalfOpen }

struct Breaker {
    state: State,
    failures: usize,
    threshold: usize,
    cooldown_ms: u64,
    opened_at: u64,
    probe_busy: bool,
}

impl Breaker {
    fn new(threshold: usize, cooldown_ms: u64) -> Self {
        Self { state: State::Closed, failures: 0, threshold, cooldown_ms, opened_at: 0, probe_busy: false }
    }
    fn allow(&mut self, now_ms: u64) -> bool {
        match self.state {
            State::Closed => true,
            State::Open if now_ms.saturating_sub(self.opened_at) >= self.cooldown_ms => {
                self.state = State::HalfOpen;
                self.probe_busy = true;
                true
            }
            State::Open => false,
            State::HalfOpen if !self.probe_busy => { self.probe_busy = true; true }
            State::HalfOpen => false,
        }
    }
    fn on_ok(&mut self) { self.state = State::Closed; self.failures = 0; self.probe_busy = false; }
    fn on_err(&mut self, now_ms: u64) {
        self.failures += 1;
        self.probe_busy = false;
        if self.state == State::HalfOpen || self.failures >= self.threshold {
            self.state = State::Open;
            self.opened_at = now_ms;
        }
    }
}

fn main() {
    let mut cb = Breaker::new(2, 200);
    let mut clock_ms = 1_000;

    assert!(cb.allow(clock_ms)); cb.on_err(clock_ms);
    assert!(cb.allow(clock_ms)); cb.on_err(clock_ms);
    assert_eq!(cb.state, State::Open);

    clock_ms += 199;
    assert!(!cb.allow(clock_ms)); // Chưa đủ 200ms -> vẫn từ chối

    clock_ms += 1; // Đúng 200ms
    assert!(cb.allow(clock_ms));  // Yêu cầu thăm dò #1 đi qua -> HalfOpen
    assert_eq!(cb.state, State::HalfOpen);
    assert!(!cb.allow(clock_ms)); // Yêu cầu đồng thời #2 bị chặn!

    cb.on_ok();
    assert_eq!(cb.state, State::Closed);
    println!("Thi nghiem 3 OK: Chu trinh Closed -> Open -> HalfOpen -> Closed tat dinh 100%.");
}
```

### Thí nghiệm 4: Vách ngăn Không khóa `AtomicUsize` + Chứng từ RAII `Drop`

Chứng minh khả năng cô lập đồng thời bằng phép `compare_exchange_weak` không khóa và bảo chứng của Rust rằng suất tài nguyên luôn được hoàn trả khi hàm thoát sớm bằng lỗi `?`.

```rust
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

struct Bulkhead {
    free: Arc<AtomicUsize>,
}

struct Guard {
    free: Arc<AtomicUsize>,
}

impl Drop for Guard {
    fn drop(&mut self) {
        self.free.fetch_add(1, Ordering::Release);
    }
}

impl Bulkhead {
    fn new(limit: usize) -> Self { Self { free: Arc::new(AtomicUsize::new(limit)) } }
    fn try_enter(&self) -> Option<Guard> {
        loop {
            let cur = self.free.load(Ordering::Acquire);
            if cur == 0 { return None; }
            if self.free.compare_exchange_weak(cur, cur - 1, Ordering::AcqRel, Ordering::Relaxed).is_ok() {
                return Some(Guard { free: Arc::clone(&self.free) });
            }
        }
    }
    fn available(&self) -> usize { self.free.load(Ordering::Acquire) }
}

fn call_with_early_err(bh: &Bulkhead) -> Result<(), &'static str> {
    let _g = bh.try_enter().ok_or("bulkhead day")?;
    Err("loi nghiep vu giua chung")
}

fn main() {
    let bh = Bulkhead::new(2);
    let g1 = bh.try_enter().unwrap();
    assert_eq!(bh.available(), 1);
    assert_eq!(call_with_early_err(&bh), Err("loi nghiep vu giua chung"));
    // Dù hàm trên thoát lỗi sớm, Guard cục bộ `_g` vẫn đã tự Drop và trả lại slot!
    assert_eq!(bh.available(), 1);
    let g2 = bh.try_enter().unwrap();
    assert!(bh.try_enter().is_none()); // Đủ 2 slot -> từ chối người thứ 3
    drop((g1, g2));
    assert_eq!(bh.available(), 2);
    println!("Thi nghiem 4 OK: RAII Drop bao chung 0 ro ri slot khi thoat loi som.");
}
```

### Thí nghiệm 5: Kinh tế học Đám mây & Bộ thẩm định Quy chuẩn Tách Dịch vụ

Đối chiếu trực tiếp số pod nhồi được trên mỗi máy chủ Kubernetes `16 GiB`, tổng mức tiêu thụ RAM cho `24.000 RPS`, và minh họa quy tắc *"Monolith First"* cho một startup quy mô nhỏ so với doanh nghiệp lớn.

```rust
struct Profile { name: &'static str, rss_mib: u64, rps_per_pod: u64, gc_p99_ms: u64 }

fn plan_ram_mib(node_usable_mib: u64, pod_overhead_mib: u64, target_rps: u64, p: &Profile) -> (u64, u64, u64) {
    let footprint = p.rss_mib + pod_overhead_mib;
    let pods_per_node = node_usable_mib / footprint;
    let pods_needed = target_rps.div_ceil(p.rps_per_pod);
    let total_ram = pods_needed * footprint;
    (pods_per_node, pods_needed, total_ram)
}

fn main() {
    let rust = Profile { name: "Rust", rss_mib: 14, rps_per_pod: 12_000, gc_p99_ms: 0 };
    let jvm = Profile { name: "JVM", rss_mib: 512, rps_per_pod: 3_000, gc_p99_ms: 45 };

    let (r_density, r_pods, r_ram) = plan_ram_mib(15_360, 16, 24_000, &rust);
    let (j_density, j_pods, j_ram) = plan_ram_mib(15_360, 16, 24_000, &jvm);

    assert!(r_density > j_density * 15);
    assert!(r_ram < j_ram / 50);
    assert_eq!(rust.gc_p99_ms, 0);
    assert!(jvm.gc_p99_ms > 0);
    println!(
        "Thi nghiem 5 OK: Rust={} pods/node ({} pods, {} MiB) vs JVM={} pods/node ({} pods, {} MiB)",
        r_density, r_pods, r_ram, j_density, j_pods, j_ram
    );
}
```

> **Mã nguồn chuẩn thực hành đầy đủ ([`code/ch48/src/main.rs`](./code/ch48/src/main.rs))**: Hiện thực hóa trọn vẹn hệ thống bốn mô-đun `architecture_model`, `resilience`, `domain_contracts` và `coordinator` bằng **100% Rust 2024 thuần `std` (`#![forbid(unsafe_code)]`, `0` `#[allow(dead_code)]`, `0` cảnh báo biên dịch, chạy tức thời không `thread::sleep`)** kèm **24 unit tests** kiểm chứng toàn bộ bất biến kiến trúc.

---

### Giải phẫu Kiến trúc Crate `ch48` & các Bất biến Thiết kế

Toàn bộ mã nguồn [`code/ch48/src/main.rs`](./code/ch48/src/main.rs) được tổ chức thành bốn mô-đun phân tách trách nhiệm theo đúng tinh thần *Modular Monolith*, tái xuất gọn tại gốc crate bằng `pub use`:

1. **Mô-đun `architecture_model` (`ArchitectureMode`, `WireCodec`, `ServiceHopSpec`, `LatencyBudget`, `tail_amplification_probability`, `RuntimeProfile`, `ClusterNodeSpec`, `ClusterSizingReport`, `BoundedContextSpec`)**:
   - `WireCodec` lượng hóa chính xác chi phí khung gói byte (`wire_bytes`) và thời gian CPU (`encode_decode_ns`) giữa gọi nội bộ `InMemoryZeroCopy`, nhị phân `ProtobufBinary` và văn bản `JsonText` (kiểm chứng qua `wire_codec_models_zero_copy_vs_protobuf_vs_json`).
   - `LatencyBudget` ép buộc bất biến không cho phép ngân sách `0` (`InvalidLatencyBudget`) và cập nhật theo tính chất giao dịch: khi một chặng vượt ngân sách còn lại (`LatencyBudgetExceeded`), trạng thái `consumed_ns` và `hops_executed` được giữ nguyên vẹn không cộng dở dang (`latency_budget_rejects_zero_and_prevents_partial_mutation_on_overflow`). Hàm `tail_amplification_probability` tính xác suất chậm đuôi tích lũy theo số chặng (`tail_amplification_grows_with_fanout`).
   - `ClusterNodeSpec::plan_cluster` chặn thông số nút phi lý (`InvalidCapacitySpec`) và chứng minh lợi thế mật độ pod + RAM + $p_{99}$ của `RuntimeProfile::rust_native()` so với `jvm_spring()` và `nodejs_express()` (`cluster_sizing_proves_rust_pod_density_advantage`, `cluster_sizing_rejects_invalid_capacity_specs`).
   - `BoundedContextSpec::recommend_architecture` thực thi nguyên tắc *"Monolith First"* và phát hiện bẫy *Distributed Monolith* khi còn bảng CSDL dùng chung (`bounded_context_spec_enforces_monolith_first_and_detects_shared_tables`).
2. **Mô-đun `resilience` (`Clock`, `VirtualClock`, `MonotonicClock`, `CircuitState`, `CircuitBreakerConfig`, `CircuitBreaker`, `BreakerMetrics`, `BulkheadGate`, `GateGuard`)**:
   - Giao ước `Clock` cùng `VirtualClock` (`AtomicU64`) và `MonotonicClock` loại bỏ hoàn toàn nhu cầu `thread::sleep` khỏi bộ kiểm thử (`circuit_breaker_transitions_closed_open_half_open_closed_with_virtual_clock`, `half_open_failed_probe_reopens_immediately_and_resets_cooldown`, `half_open_max_probes_allows_configured_concurrency_and_blocks_extra`).
   - `CircuitBreakerConfig::new` kiểm chứng đầu vào không âm/không bằng `0` (`circuit_breaker_config_rejects_zero_thresholds`).
   - `BulkheadGate` cài đặt kiểm soát đồng thời không khóa bằng `compare_exchange_weak` kết hợp chứng từ RAII `GateGuard` hoàn trả slot qua `Drop`, kể cả khi hàm thoát lỗi sớm (`bulkhead_gate_enforces_limit_and_releases_via_raii_drop`, `bulkhead_gate_releases_slot_even_on_early_error_return`, và kiểm thử đa luồng `unix_concurrent_bulkhead_caps_inflight_threads_without_deadlock` được gate bằng `#[cfg(all(test, unix))]`).
3. **Mô-đun `domain_contracts` (`AccountTier`, `UserProfile`, `DataFreshness`, `OrderRecord`, `ServiceError`, `UserService`, `InMemoryUserService`, `RemoteRpcUserProxy`)**:
   - `ServiceError::is_infrastructure_failure()` tách rạch ròi giữa `Unavailable | Timeout` với lỗi nghiệp vụ `NotFound | ValidationFailed` (`service_error_display_and_infrastructure_classification`).
   - `InMemoryUserService` và `RemoteRpcUserProxy` cùng cài đặt `UserService: Send + Sync`, cho phép thay thế mô hình triển khai mà không chạm vào lớp điều phối, đồng thời kiểm soát ngưỡng timeout trước khi tiêu tốn tải hạ nguồn (`remote_rpc_proxy_swaps_transparently_and_enforces_timeout`, `remote_rpc_proxy_rejects_zero_timeout`).
4. **Mô-đun `coordinator` (`OrderCoordinatorService`, `CoordinatorTelemetry`)**:
   - Thực thi luồng bảo vệ bốn lớp: Kiểm tra đầu vào cục bộ (`validation_failure_does_not_hit_backend_service`) → Giành slot `BulkheadGate` (`coordinator_rejects_when_bulkhead_is_saturated_by_slow_inflight_call`) → Kiểm tra `CircuitBreaker` dưới khóa cực ngắn và **nhả khóa trước khi gọi `user_service.get_user`** (`coordinator_does_not_hold_breaker_mutex_during_service_call`) → Ghi nhận kết quả vào bộ ngắt mạch và phục vụ suy giảm duyên dáng có gắn nhãn `DataFreshness::StaleFallbackCache` khi được bật (`not_found_and_validation_errors_do_not_trip_circuit_breaker`, `circuit_open_blocks_backend_calls_completely`, `stale_fallback_serves_cached_user_only_when_circuit_open_and_enabled`, `multi_failure_resets_after_single_success_in_closed_state`).

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Khi thiết kế ranh giới dịch vụ bằng `trait`, chia sẻ qua `Arc` hoặc quản lý bộ ngắt mạch đa luồng trong Rust 2024, năm mã lỗi `rustc` dưới đây xuất hiện thường xuyên nhất — mỗi lỗi đều chỉ thẳng một sai sót cụ thể trong hợp đồng kiểu hoặc quyền sở hữu:

| Mã lỗi `rustc` | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **E0038** | ``the trait `FailingService` is not dyn compatible`` | Giao ước dịch vụ chứa phương thức generic (`fn process_generic<T>`), thiếu receiver `self`, hoặc trả về `Self` nên trình biên dịch không dựng được *vtable* cho `dyn Trait`. | Loại bỏ tham số generic trên phương thức dùng qua `dyn` (nhận lát cắt byte `&[u8]` hoặc kiểu cụ thể), hoặc gắn `where Self: Sized` cho hàm phụ trợ. |
| **E0277** | `` `dyn NonThreadSafeService` cannot be shared between threads safely`` | Chia sẻ `Arc<dyn Trait>` sang luồng nền hoặc qua `std::thread::spawn` nhưng định nghĩa `trait` quên ràng buộc `Send + Sync`. | Khai báo siêu ràng buộc luồng trên hợp đồng dịch vụ: `pub trait UserService: Send + Sync { ... }`. |
| **E0599** | ``no method named `clone` found for struct `OrderRecord` in the current scope`` | Gọi `.clone()` lên một DTO miền hoặc hồ sơ dịch vụ khi chuyển qua bộ đệm dự phòng mà quên dẫn xuất `Clone`. | Bổ sung `#[derive(Debug, Clone, PartialEq, Eq)]` lên các cấu trúc truyền tải dữ liệu giữa các ranh giới. |
| **E0382** | ``the type `Arc` does not implement `Copy``` (mượn giá trị `user_service` sau khi đã chuyển) | Truyền thẳng `user_service` vào hàm tạo `OrderCoordinatorService::new(user_service)` làm di chuyển quyền sở hữu, rồi lại gọi `user_service.set_down(true)` ở dòng sau. | Tăng bộ đếm tham chiếu bằng `Arc::clone(&user_service)` khi gắn vào từng dịch vụ điều phối. |
| **E0507** | ``cannot move out of `*svc_ref` which is behind a shared reference`` | Cố tình giải tham chiếu `*svc_ref` để chiếm quyền sở hữu `Arc<T>` hoặc dữ liệu không `Copy` bên trong hàm nhận `&self` / tham chiếu mượn. | Giữ nguyên tham chiếu mượn `&svc_ref` để gọi phương thức, hoặc gọi `Arc::clone(svc_ref)` nếu cần thêm một tay cầm sở hữu mới. |

### Chẩn đoán Thực tế từ `rustc --edition 2024` Cho 5 Lỗi Kinh điển

Đoạn mã dưới đây (được đặt trong khối ```` ```rust,ignore ```` để trình kiểm tra sách nhận diện là mã minh họa lỗi có chủ đích) tái tạo chính xác cả `5` lỗi trên trong bối cảnh xây dựng lớp giao tiếp dịch vụ của Chương 48:

```rust,ignore
use std::sync::Arc;

pub trait NonThreadSafeService {
    fn get_user(&self, id: u64) -> String;
}

pub fn spawn_worker(svc: Arc<dyn NonThreadSafeService>) {
    std::thread::spawn(move || {
        let _ = svc.get_user(1);
    });
}

pub trait FailingService {
    fn process_generic<T>(&self, data: T);
}

pub fn call_service(svc: &dyn FailingService) {
    let _ = svc;
}

pub struct OrderRecord {
    pub order_id: u64,
    pub item_name: String,
}

pub fn clone_owned_record(rec: OrderRecord) -> OrderRecord {
    rec.clone()
}

pub struct InMemoryUserService;
impl InMemoryUserService {
    pub fn set_down(&self, _down: bool) {}
}

pub fn wire_services(user_service: Arc<InMemoryUserService>) {
    let _coordinator = user_service;
    user_service.set_down(true);
}

pub fn unwrap_arc_from_ref(svc_ref: &Arc<InMemoryUserService>) -> Arc<InMemoryUserService> {
    let owned = *svc_ref;
    owned
}
```

Khi chạy `rustc --edition 2024 --crate-type lib` trên tệp mã nguồn đó, trình biên dịch xuất ra nguyên văn thông điệp chẩn đoán sau:

```text
error[E0038]: the trait `FailingService` is not dyn compatible
  --> /tmp/ch48_diag.rs:17:27
   |
17 | pub fn call_service(svc: &dyn FailingService) {
   |                           ^^^^^^^^^^^^^^^^^^ `FailingService` is not dyn compatible
   |
note: for a trait to be dyn compatible it needs to allow building a vtable
      for more information, visit <https://doc.rust-lang.org/reference/items/traits.html#dyn-compatibility>
  --> /tmp/ch48_diag.rs:14:8
   |
13 | pub trait FailingService {
   |           -------------- this trait is not dyn compatible...
14 |     fn process_generic<T>(&self, data: T);
   |        ^^^^^^^^^^^^^^^ ...because method `process_generic` has generic type parameters
   = help: consider moving `process_generic` to another trait

error[E0277]: `dyn NonThreadSafeService` cannot be shared between threads safely
   --> /tmp/ch48_diag.rs:8:24
    |
  8 |       std::thread::spawn(move || {
    |  _____------------------_^
    | |     |
    | |     required by a bound introduced by this call
  9 | |         let _ = svc.get_user(1);
 10 | |     });
    | |_____^ `dyn NonThreadSafeService` cannot be shared between threads safely
    |
    = help: the trait `Sync` is not implemented for `dyn NonThreadSafeService`
    = note: required for `Arc<dyn NonThreadSafeService>` to implement `Send`
note: required because `svc` is used within this closure
   --> /tmp/ch48_diag.rs:9:17
    |
  9 |         let _ = svc.get_user(1);
    |                 ^^^
note: required by a bound in `spawn`
   --> /usr/local/Cellar/rust/1.100.1/lib/rustlib/src/rust/library/std/src/thread/functions.rs:128:8
    |
125 | pub fn spawn<F, T>(f: F) -> JoinHandle<T>
...
128 |     F: Send + 'static,
    |        ^^^^ required by this bound in `spawn`

error[E0277]: `dyn NonThreadSafeService` cannot be sent between threads safely
   --> /tmp/ch48_diag.rs:8:24
    |
  8 |       std::thread::spawn(move || {
    |  _____------------------_^
    | |     |
    | |     required by a bound introduced by this call
  9 | |         let _ = svc.get_user(1);
 10 | |     });
    | |_____^ `dyn NonThreadSafeService` cannot be sent between threads safely
    |
    = help: the trait `Send` is not implemented for `dyn NonThreadSafeService`
    = note: required for `Arc<dyn NonThreadSafeService>` to implement `Send`
note: required because `svc` is used within this closure
   --> /tmp/ch48_diag.rs:9:17
    |
  9 |         let _ = svc.get_user(1);
    |                 ^^^
note: required by a bound in `spawn`
   --> /usr/local/Cellar/rust/1.100.1/lib/rustlib/src/rust/library/std/src/thread/functions.rs:128:8
    |
125 | pub fn spawn<F, T>(f: F) -> JoinHandle<T>
...
128 |     F: Send + 'static,
    |        ^^^^ required by this bound in `spawn`

error[E0599]: no method named `clone` found for struct `OrderRecord` in the current scope
  --> /tmp/ch48_diag.rs:27:9
   |
21 | pub struct OrderRecord {
   | ---------------------- method `clone` not found for this struct
...
27 |     rec.clone()
   |         ^^^^^ method not found in `OrderRecord`
   |
   = help: items from traits can only be used if the trait is implemented and in scope
   = note: the following trait defines an item `clone`, perhaps you need to implement it:
           candidate #1: `Clone`

error[E0382]: the type `Arc` does not implement `Copy`
    --> /tmp/ch48_diag.rs:37:5
     |
  35 | pub fn wire_services(user_service: Arc<InMemoryUserService>) {
     |                      ------------ this move could be avoided by cloning the original `Arc`, which is inexpensive
  36 |     let _coordinator = user_service;
     |                        ------------ value moved here
  37 |     user_service.set_down(true);
     |     ^^^^^^^^^^^^ value borrowed here after move
     |
     = note: consider using `Arc::clone`
     = note: borrow occurs due to deref coercion to `InMemoryUserService`
note: deref defined here
    --> /usr/local/Cellar/rust/1.100.1/lib/rustlib/src/rust/library/alloc/src/sync.rs:2566:5
     |
2566 |     type Target = T;
     |     ^^^^^^^^^^^
help: clone the value to increment its reference count
     |
  36 |     let _coordinator = user_service.clone();
     |                                    ++++++++

error[E0507]: cannot move out of `*svc_ref` which is behind a shared reference
  --> /tmp/ch48_diag.rs:41:17
   |
41 |     let owned = *svc_ref;
   |                 ^^^^^^^^ move occurs because `*svc_ref` has type `Arc<InMemoryUserService>`, which does not implement the `Copy` trait
   |
help: consider removing the dereference here
   |
41 -     let owned = *svc_ref;
41 +     let owned = svc_ref;
   |
help: clone the value to increment its reference count
   |
41 -     let owned = *svc_ref;
41 +     let owned = svc_ref.clone();
   |

error: aborting due to 6 previous errors
```

Phiên bản đã sửa sạch cả năm lỗi trên theo đúng chuẩn Rust 2024 (bao gồm hợp đồng `CorrectService: Send + Sync` và lời gọi `call_correct_service` tương thích `dyn`) được `rustc` chấp nhận hoàn toàn không một cảnh báo:

```rust
use std::sync::Arc;

pub trait CorrectService: Send + Sync {
    fn handle_idiomatic(&self, data: &[u8]) -> Result<(), &'static str>;
}

pub fn call_correct_service(svc: Arc<dyn CorrectService>) {
    let handle = std::thread::spawn(move || {
        let _ = svc.handle_idiomatic(b"data");
    });
    let _ = handle.join();
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrderRecord {
    pub order_id: u64,
    pub item_name: String,
}

pub fn clone_owned_record(rec: OrderRecord) -> OrderRecord {
    rec.clone()
}

pub struct InMemoryUserService;
impl InMemoryUserService {
    pub fn set_down(&self, _down: bool) {}
}

pub fn wire_services(user_service: Arc<InMemoryUserService>) {
    let _coordinator = Arc::clone(&user_service);
    user_service.set_down(true);
}

pub fn clone_arc_from_ref(svc_ref: &Arc<InMemoryUserService>) -> Arc<InMemoryUserService> {
    Arc::clone(svc_ref)
}
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ

1. **Tiến hóa Kiến trúc theo "Monolith First"**: Bắt đầu bằng một `ModularMonolith` nơi các ngữ cảnh giới hạn giao tiếp qua `pub trait` và sở hữu dữ liệu độc lập, chỉ tách ra `Microservices` khi ranh giới bảng CSDL đã sạch và quy mô tổ chức hoặc chênh lệch tải thực sự đòi hỏi — tránh tuyệt đối cái bẫy *Distributed Monolith*.
2. **Ngân sách Độ trễ & Khuếch đại Đuôi**: Một lời gọi hàm trong RAM nhanh hơn hàng chục nghìn lần lời gọi RPC qua mạng; khi xâu chuỗi $k$ dịch vụ độc lập, xác suất chậm đuôi tăng theo $1 - (1 - p)^k$. Do đó phải đo chi phí `WireCodec` và truyền `LatencyBudget` (deadline) xuyên suốt các chặng để cắt bỏ yêu cầu hết hạn kịp thời.
3. **Kinh tế học Đám mây của Rust**: Nhờ biên dịch mã máy tĩnh với RSS chỉ vài chục MB, không có khoảng dừng thu gom rác ở phân vị $p_{99}$ và khởi động trong vài mili-giây, Rust tăng mạnh mật độ đóng gói pod trên cụm Kubernetes và giảm đáng kể hóa đơn hạ tầng ở các dịch vụ tầng nóng.
4. **Ngắt mạch Đúng Nghĩa & Không Giữ Khóa Qua I/O**: `CircuitBreaker` phải dùng đồng hồ trừu tượng `Clock` cho kiểm thử tất định, chỉ cho một lượng thăm dò giới hạn qua cửa `HalfOpen`, **tuyệt đối không đếm lỗi nghiệp vụ (`NotFound`, `ValidationFailed`) làm mở mạch**, và **luôn nhả `Mutex` trước khi thực thi lời gọi mạng**.
5. **Cô lập Đồng thời RAII (`Bulkhead`) & Suy giảm Duyên dáng**: Vách ngăn `BulkheadGate` với chứng từ `Drop` chặn bão yêu cầu treo làm cạn kiệt tài nguyên ngay cả trước khi mạch kịp ngắt, trong khi bộ đệm dự phòng gắn nhãn `DataFreshness` giúp hệ thống lùi bước an toàn khi dịch vụ phụ thuộc gặp sự cố.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Bộ đệm Dự phòng Suy giảm Duyên dáng `FallbackCache`)**:
   Hãy xây dựng cấu trúc `pub struct FallbackCache` với hai phương thức `remember(&mut self, user_id: u64, name: &str)` và `lookup_fallback(&self, user_id: u64) -> Option<String>`. Sau đó viết hàm `pub fn create_order_with_cache(orders: &OrderCoordinatorService, cache: &mut FallbackCache, order_id: u64, user_id: u64, item_name: &str, price_cents: u64) -> Result<(u64, String, bool), ServiceError>`:
   - Khi `orders.create_order(...)` thành công ở trạng thái `AuthoritativeLive`, cập nhật `cache.remember(...)` và trả về `Ok((order_id, item_name.to_string(), false))` (`false` nghĩa là dữ liệu tươi).
   - Khi `orders.create_order(...)` trả về `Err(ServiceError::CircuitOpen)` và trong `cache.lookup_fallback(user_id)` đã có tên khách hàng, trả về `Ok((order_id, cached_name, true))` (`true` nghĩa là đang chạy ở chế độ suy giảm dữ liệu cũ).
   - Với mọi lỗi khác (`NotFound`, `ValidationFailed`, hoặc `CircuitOpen` mà chưa có trong cache), giữ nguyên lỗi gốc. Kiểm chứng bằng `#[test]` cùng `OrderCoordinatorService` và `VirtualClock` của crate `ch48`.
2. **Bài tập 2 (Trung bình — Vách ngăn Giới hạn Đồng thời `BulkheadSemaphore` & Chứng từ RAII `Permit`)**:
   Xây dựng `pub struct BulkheadSemaphore` (gồm hai trường `available_permits: Arc<Mutex<usize>>`, `max_permits: usize`) và chứng từ RAII `pub struct Permit` (tự động hoàn trả giấy phép trong `impl Drop for Permit`):
   - Cài đặt `new(max_permits: usize) -> Self`, `try_acquire(&self) -> Option<Permit>`, `available(&self) -> usize` và `capacity(&self) -> usize`.
   - Viết `#[test]` kiểm chứng hai bất biến: (a) với giới hạn `10` giấy phép, `10` yêu cầu đầu thành công, yêu cầu thứ `11` bị từ chối (`None`), và khi hủy `1` chứng từ thì `available() == 1`; (b) nếu hàm gọi mượn `try_acquire()` rồi thoát sớm bằng lỗi (`Err`), giấy phép vẫn tự động được hoàn trả không rò rỉ.
3. **Bài tập 3 (Nâng cao — Thiết kế Bộ thẩm định Di trú & Phân tích Rủi ro "Monolith First")**:
   Một startup chỉ có `2` lập trình viên (chia làm `1` đội chung) và `500` người dùng hoạt động mỗi ngày (`DAU`) đang dự định tách hệ thống thành `15` vi dịch vụ gọi nối tiếp qua JSON/HTTP (`6` chặng đồng bộ với RTT `1,8 ms` mỗi chặng và ngân sách SLA `10 ms`).
   - Hãy viết hàm `pub fn evaluate_migration_plan(spec: &BoundedContextSpec, hops: &[ServiceHopSpec], sla_ns: u64) -> Result<(ArchitectureMode, LatencyBudget), ArchitectureError>` sử dụng trực tiếp các kiểu dữ liệu của crate `ch48`:
     - Nếu `spec.recommend_architecture().recommended` trả về `ArchitectureMode::ModularMonolith`, vẫn tiếp tục chạy mô phỏng `LatencyBudget::new(sla_ns)` qua danh sách `hops` để trả về cả kiến trúc khuyến nghị lẫn `LatencyBudget` đã tiêu thụ.
   - Viết `#[test]` chứng minh: cùng một kịch bản `6` bước xử lý cho startup trên, cấu hình `ModularMonolith` (`WireCodec::InMemoryZeroCopy`, RTT `0`) hoàn tất thoải mái trong ngân sách `10 ms`, trong khi phương án `Microservices` (`WireCodec::JsonText`, RTT `1,8 ms`) bị `LatencyBudget` từ chối ở chặng thứ `6` (`Err(ArchitectureError::LatencyBudgetExceeded { .. })`), đồng thời `spec.recommend_architecture().recommended` khẳng định `ModularMonolith`.

---

### Gợi ý & Lời giải

<details>
<summary><b>Bài tập 1 — Gợi ý</b></summary>

Dùng `HashMap<u64, String>` bên trong `FallbackCache`. Khi `orders.create_order` trả `Ok(record)`, ghi vào `cache.remember(user_id, &record.item_name)` hoặc tên người dùng đã lưu kèm nhãn tươi `false`. Chỉ kích hoạt `cache.lookup_fallback(user_id)` khi lỗi khớp đúng `Err(ServiceError::CircuitOpen)` — tuyệt đối không dùng cache khi lỗi là `ValidationFailed` hay `NotFound`.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
use std::collections::HashMap;
use std::sync::Arc;

/// Bộ đệm dự phòng cục bộ: lưu tên khách hàng đã xác thực thành công trước đó
/// để phục vụ suy giảm duyên dáng khi Circuit Breaker chuyển sang Open.
pub struct FallbackCache {
    snapshot: HashMap<u64, String>,
}

impl FallbackCache {
    pub fn new() -> Self {
        Self {
            snapshot: HashMap::new(),
        }
    }

    pub fn remember(&mut self, user_id: u64, name: &str) {
        self.snapshot.insert(user_id, name.to_string());
    }

    pub fn lookup_fallback(&self, user_id: u64) -> Option<String> {
        self.snapshot.get(&user_id).cloned()
    }
}

pub fn create_order_with_cache(
    orders: &OrderCoordinatorService,
    cache: &mut FallbackCache,
    order_id: u64,
    user_id: u64,
    item_name: &str,
    price_cents: u64,
) -> Result<(u64, String, bool), ServiceError> {
    match orders.create_order(order_id, user_id, item_name, price_cents) {
        Ok(record) => {
            cache.remember(user_id, &format!("user_{}", record.user_id));
            Ok((record.order_id, record.item_name, false))
        }
        Err(ServiceError::CircuitOpen) => {
            if let Some(cached_user) = cache.lookup_fallback(user_id) {
                Ok((order_id, format!("{item_name} (khách đệm: {cached_user})"), true))
            } else {
                Err(ServiceError::CircuitOpen)
            }
        }
        Err(other) => Err(other),
    }
}

#[test]
fn fallback_cache_serves_degraded_only_when_circuit_open() {
    let clock = Arc::new(VirtualClock::new(0));
    let svc = Arc::new(InMemoryUserService::new());
    let cfg = CircuitBreakerConfig::new(1, 500, 1).unwrap();
    let orders = OrderCoordinatorService::new(svc.clone(), clock, cfg, 4, false).unwrap();
    let mut cache = FallbackCache::new();

    // Lần gọi sống thành công -> ghi nhớ user 1 vào FallbackCache
    let live = create_order_with_cache(&orders, &mut cache, 1, 1, "Sách Rust", 100).unwrap();
    assert!(!live.2);

    // Làm sập dịch vụ -> mở mạch qua user 2
    svc.set_down(true);
    assert_eq!(
        create_order_with_cache(&orders, &mut cache, 2, 2, "Sách Rust", 100),
        Err(ServiceError::Unavailable)
    );
    assert_eq!(orders.breaker_state(), CircuitState::Open);

    // Mạch Open: user 1 được phục vụ từ FallbackCache (cờ stale = true)
    let degraded = create_order_with_cache(&orders, &mut cache, 3, 1, "Sách Rust", 100).unwrap();
    assert!(degraded.2);
    // Lỗi dữ liệu rỗng vẫn bị từ chối thẳng, KHÔNG trả dữ liệu đệm!
    assert!(matches!(
        create_order_with_cache(&orders, &mut cache, 4, 1, "", 100),
        Err(ServiceError::ValidationFailed(_))
    ));
}
```

Đây là nguyên tắc **suy giảm duyên dáng (*graceful degradation*)**: hệ thống không sập theo một phụ thuộc ngoài đang ngắt mạch mà lùi về mức phục vụ thấp hơn có gắn cờ minh bạch (`stale = true`). Đánh đổi quan trọng là dữ liệu đệm có thể trễ so với thực tế (chẳng hạn khách hàng vừa đổi tên hoặc hạng thành viên), nên chỉ áp dụng cho siêu dữ liệu chịu được cũ tạm thời, tuyệt đối không dùng để bỏ qua bước kiểm tra số dư tài khoản hay tồn kho thanh toán.
</details>

<details>
<summary><b>Bài tập 2 — Gợi ý</b></summary>

Bọc bộ đếm `usize` trong `Arc<Mutex<usize>>`. Phương thức `try_acquire(&self)` khóa `Mutex`, kiểm tra `*remaining == 0` để trả `None`, ngược lại trừ đi `1` và trao `Some(Permit { ... })`. Bên trong `impl Drop for Permit`, cộng trả `1` vào bộ đếm để bảo đảm an toàn ngay cả khi thoát sớm bằng lỗi.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
use std::sync::{Arc, Mutex};

/// Vách ngăn Bulkhead giới hạn số lượng yêu cầu chạy đồng thời bằng giấy phép RAII.
pub struct BulkheadSemaphore {
    available_permits: Arc<Mutex<usize>>,
    max_permits: usize,
}

/// Chứng từ giữ chỗ: tự động trả giấy phép về bể khi ra khỏi phạm vi (`Drop`).
pub struct Permit {
    permits: Arc<Mutex<usize>>,
}

impl Drop for Permit {
    fn drop(&mut self) {
        *self.permits.lock().expect("mutex không bị poisoned") += 1;
    }
}

impl BulkheadSemaphore {
    pub fn new(max_permits: usize) -> Self {
        Self {
            available_permits: Arc::new(Mutex::new(max_permits)),
            max_permits,
        }
    }

    pub fn try_acquire(&self) -> Option<Permit> {
        let mut remaining = self.available_permits.lock().expect("mutex không bị poisoned");
        if *remaining == 0 {
            return None;
        }
        *remaining -= 1;
        Some(Permit {
            permits: Arc::clone(&self.available_permits),
        })
    }

    pub fn available(&self) -> usize {
        *self.available_permits.lock().expect("mutex không bị poisoned")
    }

    pub fn capacity(&self) -> usize {
        self.max_permits
    }
}

#[test]
fn bulkhead_semaphore_limits_concurrency_and_recovers_on_early_return() {
    let bulkhead = BulkheadSemaphore::new(10);
    assert_eq!(bulkhead.capacity(), 10);

    let mut held = Vec::new();
    for _ in 0..10 {
        let permit = bulkhead.try_acquire();
        assert!(permit.is_some());
        held.push(permit);
    }
    assert!(bulkhead.try_acquire().is_none());
    assert_eq!(bulkhead.available(), 0);

    held.pop();
    assert_eq!(bulkhead.available(), 1);

    // Chứng minh thoát sớm bằng lỗi không bao giờ làm rò rỉ giấy phép
    fn fail_after_acquire(bh: &BulkheadSemaphore) -> Result<(), &'static str> {
        let _p = bh.try_acquire().ok_or("hết chỗ")?;
        Err("sự cố giữa đường")
    }
    assert_eq!(fail_after_acquire(&bulkhead), Err("sự cố giữa đường"));
    assert_eq!(bulkhead.available(), 1);
}
```

Mẫu `BulkheadSemaphore` ngăn hiện tượng một phụ thuộc mạng chậm kéo sập toàn bộ máy chủ bằng cách cô lập tổn thất trong phạm vi tối đa `10` kết nối đồng thời, thay vì để hàng nghìn yêu cầu xếp hàng chờ vô tận. So với `BulkheadGate` dùng `AtomicUsize` không khóa trong crate `ch48`, phiên bản `Mutex<usize>` này dễ đọc hơn khi mới làm quen và minh họa rõ cách hệ thống kiểu RAII qua `Drop` loại bỏ hoàn toàn lỗi quên giải phóng tài nguyên ở các nhánh thoát sớm.
</details>

<details>
<summary><b>Bài tập 3 — Gợi ý</b></summary>

Gọi `let _decision = spec.recommend_architecture();` rồi khởi tạo `let mut budget = LatencyBudget::new(sla_ns)?;` và lặp qua `for hop in hops { budget.consume_hop(hop)?; }` để trả về `Ok(budget)`. Trong test, dựng hai mảng `ServiceHopSpec` có `6` chặng giống hệt nhau: một mảng dùng `WireCodec::InMemoryZeroCopy` (`network_rtt_ns = 0`) và một mảng dùng `WireCodec::JsonText` (`network_rtt_ns = 1_800_000`).
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
pub fn evaluate_migration_plan(
    spec: &BoundedContextSpec,
    hops: &[ServiceHopSpec],
    sla_ns: u64,
) -> Result<(ArchitectureMode, LatencyBudget), ArchitectureError> {
    let decision = spec.recommend_architecture();
    let mut budget = LatencyBudget::new(sla_ns)?;
    for hop in hops {
        budget.consume_hop(hop)?;
    }
    Ok((decision.recommended, budget))
}

#[test]
fn startup_should_stay_modular_monolith_and_avoid_6_hop_json_explosion() {
    let startup_ctx = BoundedContextSpec {
        team_count: 1,
        daily_active_users: 500,
        shared_db_tables: 4,
        independent_scale_factor: 1,
        sync_hop_fanout: 6,
    };

    let mono_hops: Vec<ServiceHopSpec> = (1..=6)
        .map(|i| ServiceHopSpec::new(format!("step_{i}"), 80_000, 512, WireCodec::InMemoryZeroCopy, 0))
        .collect();
    let micro_json_hops: Vec<ServiceHopSpec> = (1..=6)
        .map(|i| ServiceHopSpec::new(format!("rpc_{i}"), 80_000, 512, WireCodec::JsonText, 1_800_000))
        .collect();

    let (mode, mono_budget) = evaluate_migration_plan(&startup_ctx, &mono_hops, 10_000_000).unwrap();
    assert_eq!(mode, ArchitectureMode::ModularMonolith);
    assert_eq!(mono_budget.total_wire_bytes(), 0);
    assert!(mono_budget.consumed_ns() < 1_000_000);

    let micro_err = evaluate_migration_plan(&startup_ctx, &micro_json_hops, 10_000_000).unwrap_err();
    assert!(matches!(micro_err, ArchitectureError::LatencyBudgetExceeded { .. }));
}
```

**Phân tích rủi ro tổ chức và vận hành ("Monolith First"):**
Một startup `2` lập trình viên với `500` người dùng/ngày **tuyệt đối không nên** chia hệ thống thành `15` vi dịch vụ độc lập. Vi dịch vụ giải quyết nút thắt *phối hợp giữa nhiều đội kỹ sư độc lập*, chứ không làm đội `2` người viết tính năng nhanh hơn. Nếu chia bừa thành `15` mảnh từ ngày đầu, họ sẽ gánh đồng thời cả năm rủi ro chí mạng sau:

| Lĩnh vực vận hành | Với `ModularMonolith` (`1` tiến trình) | Với `15` Microservices phân tán |
|---|---|---|
| **Triển khai (CI/CD)** | `1` tệp nhị phân Rust, `1` đường ống phát hành. | `15` kho/dịch vụ, điều phối container Kubernetes, đồng bộ phiên bản hợp đồng API giữa các dịch vụ. |
| **Truy vết phân tán** | Không cần — đọc thẳng một dấu vết ngăn xếp (*stack trace*) duy nhất. | Bắt buộc dựng Jaeger/OpenTelemetry chỉ để trả lời câu hỏi một đơn hàng bị treo ở bước nào. |
| **Gỡ lỗi & Độ trễ** | Đặt điểm dừng cục bộ trong IDE, gọi nội bộ `< 1 ms`. | Lỗi ẩn trong khoảng giữa mạng: thử lại gây trùng đơn, đứt ngân sách SLA `10 ms` ở chặng thứ `6`. |
| **Nhất quán dữ liệu** | Một cơ sở dữ liệu với giao dịch ACID chuẩn mực. | Dữ liệu xé lẻ `15` CSDL đòi hỏi giao dịch bù trừ Saga (xem [Chương 54](./chuong_54.md)) cực kỳ khó kiểm thử. |
| **Chi phí con người** | `90%` thời gian tập trung vào sản phẩm cho người dùng. | Phần lớn thời gian đốt vào vận hành hạ tầng, xoay vòng chứng chỉ và sửa lỗi kết nối mạng. |

Quy tắc vàng của ngành là: **bắt đầu bằng `ModularMonolith` với ranh giới `trait` và sở hữu dữ liệu sạch, chỉ tách thành tiến trình mạng riêng khi xuất hiện nhiều đội phát hành độc lập hoặc một phân hệ có độ lệch tải cực đoan.**
</details>

---

## Tài liệu gốc & Đọc thêm

1. Diego Ongaro & John Ousterhout — *In Search of an Understandable Consensus Algorithm (Raft)* (USENIX ATC, 2014).
2. Seth Gilbert & Nancy Lynch — *Brewer's Conjecture and the Feasibility of Consistent, Available, Partition-Tolerant Web Services* (ACM SIGACT News, 2002 — Định lý CAP).
3. Luca Palmieri — *Zero To Production In Rust* (2022) & *Tokio Asynchronous Runtime Architecture* (<https://tokio.rs/tokio/tutorial>).
