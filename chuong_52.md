# Chương 52: Tầng lưu trữ đệm phân tán Redis & Hàng đợi thông điệp (Distributed Caching with Redis & Message Queuing)

> **Phạm vi thực thi (Clean-Room vs Production):** Crate chính `code/ch52` tự cài giao thức RESP2/RESP3, bộ đệm LRU/TTL, băm nhất quán và hàng đợi thông điệp **100% thuần `std`** với đồng hồ ảo `VirtualClock` để kiểm thử tất định ngoại tuyến (không cần chạy tiến trình Redis thật); để kết nối mạng Tokio thật hãy tham chiếu kèm `code/ch49_tokio_prod`.

## Giới thiệu & Mục tiêu học tập

Trong kiến trúc hệ thống phân tán hiệu năng cao ([Chủ đề 9](./chuong_48.md)), dịch vụ web viết bằng `Axum` hay `gRPC` ở [Chương 51](./chuong_51.md) có thể tiếp nhận hàng trăm nghìn yêu cầu mỗi giây ngay trên tầng mạng. Nhưng tốc độ ở cửa vào không đồng nghĩa với năng lực chịu tải của toàn hệ thống: ngay phía sau lớp API đó là cơ sở dữ liệu quan hệ (như PostgreSQL hoặc MySQL) — nơi mọi truy vấn ghi đều phải đi qua khóa bản ghi, nhật ký ghi trước WAL ([Chương 34](./chuong_34.md)), kiểm soát đồng thời MVCC ([Chương 35](./chuong_35.md)) và thao tác đẩy dữ liệu bền vững xuống ổ đĩa cứng. Một cụm cơ sở dữ liệu quan hệ thông thường có trần thông lượng thực tế từ vài nghìn đến vài chục nghìn giao dịch mỗi giây tùy cấu hình phần cứng; khi lưu lượng tăng vọt gấp mười lần hoặc hàng trăm lần trong vài giây, chính cơ sở dữ liệu trở thành điểm nghẽn cổ chai kéo sập toàn bộ hạ tầng.

Ba sự cố sản xuất kinh điển dưới đây là lý do khiến **Tầng lưu trữ đệm phân tán (*Distributed Caching*)** và **Hàng đợi thông điệp (*Message Queuing*)** trở thành hai lá chắn bắt buộc trong mọi hệ thống quy mô lớn:

1. **Đàn bò giẫm đạp lúc 00:00 (*Cache Stampede / Thundering Herd*)**: Một trang thương mại điện tử lưu thông tin sản phẩm khuyến mãi nóng trên Redis với thời gian sống `TTL = 300` giây. Đúng `00:00:00`, hàng chục nghìn người dùng đồng loạt bấm mua hàng đúng khoảnh khắc khóa sản phẩm đó hết hạn trong bộ đệm. Không có cơ chế gom yêu cầu cùng khóa (*Single-Flight*), toàn bộ năm mươi nghìn luồng xử lý cùng nhận thấy *Cache Miss* trong cùng một mili-giây và đồng loạt mở kết nối vào PostgreSQL để chạy lại đúng một câu lệnh `SELECT` giống hệt nhau. Hồ kết nối cơ sở dữ liệu cạn kiệt tức thì, CPU chạm trần `100%`, và mọi dịch vụ khác dùng chung cơ sở dữ liệu chết theo trong vài giây.
2. **Thủng bộ đệm & Tuyết lở bộ đệm (*Cache Penetration & Cache Avalanche*)**: Trong một sự cố khác, một botnet gửi liên tục hai trăm nghìn yêu cầu mỗi giây hỏi thông tin người dùng mang mã âm hoặc chuỗi ngẫu nhiên chưa từng tồn tại. Vì dữ liệu không tồn tại nên không bao giờ được lưu vào Redis; mọi yêu cầu đều xuyên thủng qua tầng đệm để nện thẳng xuống ổ đĩa cơ sở dữ liệu. Nghiêm trọng không kém là khi đội ngũ kỹ thuật nạp trước dữ liệu cho chiến dịch lớn bằng cùng một mốc `TTL = 3600` giây cố định: đúng một tiếng sau, toàn bộ tập khóa đồng loạt bốc hơi cùng lúc, biến một hệ thống đang đạt tỷ lệ trúng đệm `99%` rơi xuống `0%` chỉ trong tích tắc.
3. **Tràn bộ nhớ hàng đợi & Thông điệp độc (*Unbounded Queue OOM & Poison Pill*)**: Vào giờ mở bán vé sự kiện, lưu lượng đặt chỗ tăng đột biến gấp hai mươi lần năng lực xuất hóa đơn. Hệ thống tách rời dịch vụ bằng hàng đợi trong bộ nhớ nhưng quên đặt trần dung lượng (*back-pressure*): hàng triệu thông điệp dồn ứ không được xử lý kịp đã nuốt sạch RAM của tiến trình và kích hoạt *OOM Killer* của nhân Linux. Ở một sự cố khác, một bản tin chứa dữ liệu dị dạng làm tiến trình Worker sập ngay khi phân tích; vì không có giới hạn số lần thử lại và thiếu **Hàng đợi Thư chết (*Dead-Letter Queue — DLQ*)**, thông điệp lỗi đó bị đẩy trả về hàng đợi vô hạn lần, chặn đứng hoặc chiếm hết băng thông xử lý của toàn bộ các đơn hàng hợp lệ xếp phía sau.

Tiếp nối nền tảng hàng đợi hai đầu `VecDeque` ở [Chương 28](./chuong_28.md), bảng băm tại [Chương 30](./chuong_30.md), thuật toán quản lý đệm LRU ở [Chương 32](./chuong_32.md), vòng lặp sự kiện `epoll` ở [Chương 49](./chuong_49.md), giao tiếp kênh bất đồng bộ ở [Chương 50](./chuong_50.md) và dịch vụ RPC tại [Chương 51](./chuong_51.md), chương này tháo rời toàn bộ cơ chế bên trong của tầng bộ nhớ đệm Redis và hàng đợi thông điệp tin cậy. Những nguyên lý này tạo bước đệm trực tiếp sang bài toán đồng thuận phân tán ở [Chương 53](./chuong_53.md), dự án Động cơ Xử lý Đơn hàng tại [Chương 54](./chuong_54.md) và kỹ thuật băm nhất quán cùng kiểm soát áp lực ngược ở [Chương 59](./chuong_59.md). Mọi thuật ngữ Việt–Anh trong bài được thống nhất theo [Bảng thuật ngữ](./GLOSSARY.md).

Mục tiêu học tập của chương này:
- Phân tích kiến trúc đơn luồng của Redis, giao thức dây RESP2 và kỹ thuật pipeline giảm độ trễ mạng.
- Thiết kế bộ đệm Arena LRU kèm TTL đạt tốc độ hằng số không cần mã không an toàn.
- So sánh đánh đổi giữa ba mô thức đồng bộ gồm đọc lười, ghi đồng thời và ghi trì hoãn theo lô.
- Triển khai phòng vệ chống đàn bò giẫm đạp, thủng bộ đệm và tuyết lở bộ đệm bằng đồng hồ ảo.
- Xây dựng hàng đợi thông điệp tin cậy có áp lực ngược, khử trùng lặp, thuê bao hết hạn và hàng thư chết.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Trước khi bước vào bố cục bit của bộ lọc Bloom, giao thức đóng gói khung byte RESP2 hay máy trạng thái thuê bao thông điệp, hãy quan sát bức tranh đối chiếu hai trụ cột của chương thông qua mô hình vận hành một trung tâm phục vụ thực phẩm và tiếp nhận hồ sơ quy mô lớn:

```text
┌──────────────────────────────────────────────────────────────────────────────────────────┐
│     HÌNH TƯỢNG HÓA: TỦ LẠNH THÔNG MINH CÓ SỔ BẢO VỆ VS QUẦY TIẾP NHẬN HỒ SƠ CÓ BIÊN LAI  │
├──────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                          │
│ [1] TẦNG ĐỆM REDIS: TỦ LẠNH THÔNG MINH ĐẶT NGAY TRONG BẾP VS SIÊU THỊ ĐẦU MỐI (DATABASE) │
│ ┌──────────────────────────────────────────────────────────────────────────────────────┐ │
│ │ Khách hỏi nước -> Cửa vào kiểm tra SỔ DANH MỤC (Bloom Filter) trước:                 │ │
│ │   • Tên món KHÔNG có trong sổ -> Từ chối tức thì (0 lần chạy ra siêu thị!).          │ │
│ │   • Có trong sổ -> Mở Tủ lạnh (RAM ~100ns):                                          │ │
│ │       - Còn hạn -> Lấy uống ngay (Cache Hit).                                        │ │
│ │       - Vừa hết hạn -> Cử DUY NHẤT 1 người đại diện chạy ra siêu thị mua             │ │
│ │         (Single-Flight), 999 người còn lại đứng chờ uống chung mẻ mới mang về!       │ │
│ │   • Nhãn hạn dùng trên từng chai được cộng lệch vài phút ngẫu nhiên (TTL Jitter)     │ │
│ │     để tránh cảnh 10.000 chai cùng thiu vào đúng 12:00 trưa!                         │ │
│ └──────────────────────────────────────────────────────────────────────────────────────┘ │
│                                                                                          │
│ [2] HÀNG ĐỢI THÔNG ĐIỆP: BÀN LẤY SỐ CÓ GIỚI HẠN CHỖ, PHIẾU HẸN LEASE & BÀN CÁCH LY DLQ   │
│ ┌───────────────────────────────────────────────────────────────────────────────────────┐│
│ │ 1. Sảnh chờ chỉ có 100 ghế (Bounded Capacity): Đủ 100 người -> Cổng tạm từ chối       ││
│ │    khéo léo (Back-Pressure) để bên trong không sập vì nghẹt thở.                      ││
│ │ 2. Khách đưa lại mã phiếu đã nộp (Idempotency Key) -> Máy nhận ra ngay, không xếp     ││
│ │    thành hai hồ sơ trùng nhau!                                                        ││
│ │ 3. Cán bộ rút 1 hồ sơ kèm đồng hồ bấm giờ 30 giây (Visibility Timeout):               ││
│ │    • Làm xong & đóng dấu (Ack) -> Hồ sơ rời khỏi hệ thống sạch sẽ.                    ││
│ │    • Cán bộ gục ngã quá 30 giây không báo lại -> Hồ sơ tự quay về hàng chờ!           ││
│ │    • Hồ sơ sai biểu mẫu hỏng liên tiếp 3 lần -> Chuyển sang BÀN KHIẾU NẠI RIÊNG (DLQ) ││
│ │      để kỹ sư kiểm tra thủ công, trả đường cho hàng nghìn hồ sơ sạch phía sau!        ││
│ └───────────────────────────────────────────────────────────────────────────────────────┘│
└──────────────────────────────────────────────────────────────────────────────────────────┘
```

1. **Chiếc tủ lạnh có sổ gác cổng và đại diện đi chợ (*Distributed Cache*)**: Siêu thị đầu mối (PostgreSQL) chứa hàng triệu mặt hàng nằm trên ổ đĩa cứng ở cách xa vài ki-lô-mét (tốn `I/O` đĩa, khóa giao dịch và thời gian mạng). Chiếc tủ lạnh đặt cạnh bàn (Redis trên RAM) nhỏ hơn rất nhiều nên không thể chứa cả siêu thị; nó áp dụng quy tắc loại bỏ món để lâu nhất không ai đụng tới (**LRU — Least Recently Used**) để giữ chỗ cho món đang bán chạy. Điểm tinh tế nằm ở ba lớp phòng vệ: thứ nhất, người gác cổng cầm một cuốn **Sổ danh mục rút gọn (Bloom Filter)** để từ chối ngay lập tức những vị khách hỏi món không hề tồn tại trong siêu thị; thứ hai, nếu tủ lạnh hết sữa khiến một trăm người cùng đòi uống một lúc, chỉ duy nhất một người đại diện được giao chìa khóa đi mua (**Single-Flight**), chín mươi chín người kia chờ nhận kết quả chung mà không biến thành đám đông chen lấn đánh sập siêu thị; thứ ba, mỗi hộp sữa cất vào tủ đều được dán nhãn hạn sử dụng cộng thêm một độ lệch khác nhau (**TTL Jitter**) để tránh cảnh toàn bộ tủ lạnh đồng loạt hết hạn vào đúng một giây.
2. **Quầy tiếp nhận hồ sơ có trần ghế, đồng hồ bấm giờ và bàn cách ly (*Reliable Message Queue*)**: Nếu một nghìn khách hàng cùng xông thẳng vào bàn làm việc của ba nhân viên xử lý thanh toán, quầy sẽ vỡ trận ngay tức thì. Hàng đợi thông điệp đặt một sảnh chờ có **trần số ghế tối đa (`capacity`)** để thực thi áp lực ngược: khi sảnh đầy, khách mới nhận thông báo thử lại sau thay vì để hàng đợi phình vô hạn làm sập toàn bộ tòa nhà. Mỗi khách chỉ nhận một số thứ tự duy nhất theo mã giao dịch (**Idempotency Key**) nhằm ngăn việc bấm nút hai lần tạo thành hai đơn hàng. Khi nhân viên rút một hồ sơ ra xử lý, đồng hồ bấm giờ (**Visibility Timeout / Lease**) bắt đầu đếm: nếu nhân viên hoàn tất và bấm xác nhận (**Ack**), ghế trống được trả lại cho người mới; nếu nhân viên mất điện hoặc treo giữa đường quá thời hạn thuê bao, hồ sơ tự động quay lại sảnh để nhân viên khác tiếp quản; còn nếu một hồ sơ bị lỗi dữ liệu hỏng liên tiếp đủ ngưỡng `max_attempts`, nó được đưa riêng sang **Bàn Thư chết (Dead-Letter Queue)** để kỹ sư xử lý riêng mà không làm tắc nghẽn dòng chảy của toàn bộ trung tâm.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Giải phẫu Redis: Vòng lặp Đơn luồng, Giao thức RESP2 & Bộ nhớ Arena LRU $O(1)$

Một câu hỏi thường khiến các kỹ sư mới tiếp xúc với hệ thống phân tán ngạc nhiên là: *"Tại sao máy chủ có `16` hay `64` lõi CPU, nhưng Redis lại chạy động cơ xử lý câu lệnh chính trên **một luồng thực thi duy nhất** mà vẫn đạt thông lượng hàng trăm nghìn tới cả triệu phép toán mỗi giây?"* Câu trả lời không nằm ở phép màu, mà nằm trực tiếp ở **thang đo vật lý phần cứng** và **chi phí đồng bộ hóa đa luồng**:

- **Độ trễ RAM so với Khóa Đa luồng (*Lock Contention*)**: Một truy cập bộ nhớ chính DRAM mất khoảng `80–100` nano-giây (và vài nano-giây nếu dữ liệu đã nằm sẵn trong L1/L2 Cache của CPU). Một thao tác khóa và nhả `Mutex` khi không tranh chấp đã mất khoảng `15–25` nano-giây; nếu nhiều lõi CPU cùng tranh chấp ghi vào cùng một bảng băm, hiện tượng **hủy dòng bộ đệm (*cache-line bouncing*)** qua giao thức đồng bộ hóa MESI giữa các lõi và chuyển ngữ cảnh luồng trong nhân hệ điều hành ([Chương 64](./chuong_64.md)) có thể thổi phồng thời gian chờ lên hàng nghìn nano-giây! Nhờ giữ toàn bộ bảng băm dữ liệu nằm gọn trong một luồng xử lý sự kiện duy nhất kết hợp cơ chế đa dồn kênh `epoll`/`kqueue` ([Chương 49](./chuong_49.md)), động cơ lệnh của Redis hoàn toàn **không cần `Mutex` quanh bảng băm**, không có rẽ nhánh tranh chấp khóa, và giữ mọi cấu trúc dữ liệu nóng luôn ấm trên L1/L2 Cache của đúng lõi CPU đó. (Lưu ý rằng từ Redis `6.0+`, Redis có tách riêng các luồng phụ để đọc/ghi socket mạng và giải mã I/O song song, nhưng **thực thi lệnh lên dữ liệu** vẫn giữ nguyên mô hình tuần tự đơn luồng tất định nhằm bảo toàn tính nguyên tử của từng lệnh).
- **Nghẽn cổ chai thật sự của Cache qua mạng là RTT & Đóng gói Giao thức RESP2**: Khi khách hàng gọi `GET user:101` tới Redis trong cùng cụm Datacenter, bản thân lệnh tra bảng băm trên RAM chỉ mất dưới `1 µs`, nhưng chặng đi về qua mạng TCP/IP ([Chương 65](./chuong_65.md)) tiêu tốn khoảng `0,2–1,5 ms` (**gấp hàng nghìn lần thời gian xử lý trên RAM**). Để giảm thiểu tổn thất ở tầng dây mạng, Redis sử dụng giao thức nhị phân–văn bản gọn nhẹ **RESP2 (*Redis Serialization Protocol v2*)** kết hợp kỹ thuật **đường ống lệnh (*Pipelining*)**:
  - Khác với JSON phải quét từng ký tự tìm dấu ngoặc kép, giải mã ký tự thoát (*escape*) và phân biệt khóa lặp lại, RESP2 mã hóa dữ liệu theo **tiền tố độ dài tường minh** kết thúc bằng cặp byte `\r\n` (`CRLF`): chuỗi đơn giản bắt đầu bằng `+`, thông báo lỗi bắt đầu bằng `-`, số nguyên 64-bit bắt đầu bằng `:`, chuỗi nhị phân an toàn (*Bulk String*) ghi rõ số byte ở đầu trước khi nạp thẳng tải trọng nhị phân (kể cả chứa `\r\n` hay byte `0x00` bên trong!), và mảng lệnh bắt đầu bằng `*`. Đặc biệt, giá trị rỗng phân biệt rành mạch với chuỗi rỗng `""` bằng độ dài âm `-1` (`BulkString(None)` hay `Array(None)`).
  - Nhờ cơ chế đóng gói nhiều khung RESP2 nối đuôi nhau liên tục trên cùng một bộ đệm TCP (**Pipelining**), thay vì phải trả `N * RTT` cho `N` lệnh liên tiếp, ứng dụng gửi cả lô `N` lệnh trong một gói và chỉ trả **đúng `1 * RTT`**!
  - Dưới góc độ bảo mật bộ nhớ, một bộ giải mã RESP2 viết ẩu bằng `C` rất dễ sập hoặc dính lỗ hổng *OOM DoS* khi kẻ tấn công gửi khung khai báo độ dài mảng một tỷ phần tử hoặc độ dài chuỗi khổng lồ trên một kết nối mạng chỉ dài vài chục byte. Trong mô-đun `resp_codec` của crate `ch52`, bộ giải mã thực thi ba rào chắn nghiêm ngặt: giới hạn độ sâu lồng nhau (`MAX_RESP_DEPTH = 16`), chặn kích thước mỗi tải trọng (`MAX_BULK_LEN = 16 MiB`), và chỉ cấp phát dung lượng ban đầu theo giá trị nhỏ hơn giữa độ dài khai báo và số byte thực tế còn lại trong bộ đệm nhận (`count.min(remaining_bytes)`), hoàn toàn **không thể `panic!`** trước bất kỳ chuỗi byte bị cắt cụt hay giả mạo nào.

```text
SƠ ĐỒ BỘ NHỚ ARENA DOUBLY-LINKED LIST + HASHMAP TRONG `ArenaLruStore<K, V>` (O(1), 0 UNSAFE)
──────────────────────────────────────────────────────────────────────────────────────────
  index: HashMap<K, usize>              nodes: Vec<Option<ArenaNode<K, V>>>
  ┌──────────┬───────┐                  ┌─────┬───────────────────────────────┐
  │ "user:2" │ slot 2│ ───────────────► │ [0] │ None  (nằm trong free_slots)  │
  │ "user:9" │ slot 1│ ───────┐         ├─────┼───────────────────────────────┤
  └──────────┴───────┘        └───────► │ [1] │ key="user:9", prev=None,      │ ◄── head (MRU)
                                        │     │ next=Some(2), exp=1500ms      │
                                        ├─────┼───────────────────────────────┤
                                        │ [2] │ key="user:2", prev=Some(1),   │ ◄── tail (LRU)
                                        │     │ next=None, exp=1200ms         │
                                        └─────┴───────────────────────────────┘
  free_slots: Vec<usize> = [0]   (Ô trống từ các khóa đã xóa/hết hạn được tái sử dụng O(1))

  Lợi thế Rust 2024 thuần std (`#![forbid(unsafe_code)]`):
  • Mọi liên kết `prev` / `next` là chỉ số `Option<usize>` thay vì con trỏ thô `*mut Node`!
  • Không cần `Rc<RefCell<...>>` nên không bao giờ tạo chu trình rò rỉ bộ nhớ!
  • Nâng cấp khóa lên MRU (`move_to_front`) và loại bỏ nút đuôi `tail` đều đạt O(1) cứng!
```

Đi sâu vào cấu trúc lưu trữ bên trong một nút bộ đệm như Redis: RAM luôn có giới hạn dung lượng cứng (`capacity`). Khi bộ nhớ đầy, tầng đệm phải đào thải các mục ít giá trị nhất theo chính sách **LRU (*Least Recently Used*)**. Như bạn đã gặp ở [Chương 32](./chuong_32.md) và [Chương 64](./chuong_64.md), thuật toán LRU thỏa mãn lớp *stack algorithm* (miễn nhiễm với nghịch lý Bélády) nhưng đòi hỏi hai thao tác: tìm kiếm khóa trong $O(1)$ và đẩy phần tử vừa đọc lên đầu danh sách ưu tiên đồng thời cắt bỏ phần tử ở đuôi cũng trong $O(1)$. Nếu cài đặt bằng cách quét tuyến tính bảng băm tìm dấu thời gian nhỏ nhất mỗi lần đào thải, chi phí sẽ phình lên $O(N)$ và làm đóng băng toàn bộ vòng lặp sự kiện khi dung lượng đạt hàng trăm nghìn khóa. Trong các ngôn ngữ như C/C++, kỹ sư thường dùng con trỏ thô tự liên kết qua lại (`*mut Node`), kéo theo rủi ro con trỏ lơ lửng (*dangling pointer*) và lỗi *Use-After-Free* ([Chương 38](./chuong_38.md)). Trong Rust thuần an toàn (`#![forbid(unsafe_code)]`), cách biểu diễn chuẩn mực và gọn gàng bậc nhất là **Danh sách liên kết đôi trên Arena mảng (`ArenaLruStore`)**: mọi nút được cất liên tiếp trong một `Vec<Option<ArenaNode<K, V>>>`, kết nối với nhau bằng chỉ số `Option<usize>`, đi kèm danh sách `free_slots` tái sử dụng lại ô trống sau khi khóa bị xóa hoặc hết hạn. Không một con trỏ thô nào được tạo ra, bộ nhớ liền kề thân thiện với bộ nhớ đệm CPU ([Chương 26](./chuong_26.md)), và mọi thao tác `get`, `insert`, `remove` đều giữ vững tốc độ hằng số $O(1)$.

---

### 2. Ba Mô thức Đồng bộ Bộ đệm (`Cache-Aside`, `Write-Through`, `Write-Behind`) & Đánh đổi Nhất quán

Sở hữu một bộ nhớ đệm siêu tốc trên RAM mới chỉ giải quyết được một nửa bài toán; nửa còn lại mang tính sống còn đối với tính toàn vẹn dữ liệu là **cách thức dữ liệu chảy giữa Cơ sở dữ liệu nguồn (*Backing Store*) và Tầng đệm**. Có ba mô thức thiết kế kinh điển, mỗi mô thức đại diện cho một điểm đánh đổi khác nhau giữa **độ trễ đọc/ghi**, **tính nhất quán dữ liệu**, và **rủi ro mất mát dữ liệu khi sập nguồn**:

1. **Cache-Aside (Đọc lười — *Lazy Loading*)**:
   - **Luồng thực thi**: Ứng dụng luôn giữ vai trò điều phối trung tâm. Khi cần đọc khóa `K`, ứng dụng hỏi bộ đệm trước. Nếu **Cache Hit** và chưa quá hạn TTL, trả kết quả ngay. Nếu **Cache Miss**, ứng dụng gọi tới cơ sở dữ liệu nguồn (`BackingStore::load`), ghi kết quả nhận được vào bộ đệm kèm hạn TTL, rồi trả về cho khách. Khi cập nhật dữ liệu, ứng dụng ghi xuống cơ sở dữ liệu trước và **xóa khóa khỏi bộ đệm (`invalidate`)** thay vì cố ghi đè vào bộ đệm.
   - **Vì sao nên xóa (`invalidate`) thay vì cập nhật đè vào cache khi ghi?** Xét hai yêu cầu ghi đồng thời: Luồng A cập nhật giá trị mới `v1` xuống DB, Luồng B cập nhật giá trị mới hơn `v2` xuống DB (nhưng vì trễ mạng nên Luồng B lại cập nhật vào Cache *trước* Luồng A). Nếu cả hai cùng *ghi đè* vào Cache, Cache sẽ bị kẹt lại ở giá trị cũ `v1` cho tới tận khi hết TTL dù DB đã lưu `v2`! Hủy hiệu lực bằng `invalidate` biến lần đọc kế tiếp thành Cache Miss sạch sẽ để nạp lại giá trị mới nhất từ DB (dù vẫn tồn tại một cửa sổ hẹp giữa lúc đọc cũ và ghi mới, sẽ phân tích kỹ ở Mục 5).
   - **Đánh đổi**: RAM chỉ chứa đúng những dữ liệu thực sự được truy cập (*hot working set*); nếu cụm Redis gặp sự cố khởi động lại, hệ thống vẫn tiếp tục chạy bằng đường dẫn dự phòng xuống DB (miễn là được bảo vệ chống quá tải). Điểm trừ là yêu cầu đọc lần đầu luôn chịu phạt một lần trượt đệm (*cold start miss penalty*).

2. **Write-Through (Ghi đồng thời qua Tầng đệm)**:
   - **Luồng thực thi**: Mọi thao tác ghi đều đi qua tầng đệm. Để bảo toàn bất biến *"không bao giờ để bộ đệm chứa dữ liệu chưa tồn tại ở nguồn chân lý"*, triển khai chuẩn trong `SafeCacheEngine::write_through` thực hiện ghi xuống `BackingStore::save` **trước**; chỉ khi cơ sở dữ liệu xác nhận thành công, giá trị mới được nạp vào `ArenaLruStore` trên RAM. Nếu `BackingStore` đang mất kết nối (`BackendUnavailable`), thao tác lập tức báo lỗi và **từ chối cập nhật RAM**.
   - **Đánh đổi**: Dữ liệu đọc từ Cache luôn tươi mới ngay lập tức sau khi ghi mà không phải đợi lần trượt đệm đầu tiên. Cái giá phải trả là mọi lệnh ghi đều chịu tổng độ trễ của cả cơ sở dữ liệu lẫn bộ đệm, và RAM có nguy cơ bị lấp đầy bởi những dữ liệu vừa ghi xong nhưng không bao giờ được đọc lại (nếu không kết hợp cơ chế đào thải LRU).

3. **Write-Behind / Write-Back (Ghi trì hoãn & Gộp lô bất đồng bộ)**:
   - **Luồng thực thi**: Ứng dụng ghi thẳng giá trị mới vào RAM (bảo đảm thuộc tính *Read-Your-Own-Writes* cho mọi yêu cầu đọc ngay sau đó) và đẩy khóa cần đồng bộ vào một hàng đợi bẩn nội bộ (`WriteBehindBuffer`). Một tiến trình nền sẽ định kỳ rút tối đa `write_behind_batch_size` mục từ hàng đợi và thực thi ghi hàng loạt (`BackingStore::save_batch`) xuống cơ sở dữ liệu.
   - **Cơ chế gộp ghi (*Write Coalescing*) & Phục hồi không ghi đè**: Sức mạnh thực sự của Write-Behind nằm ở khả năng **gộp nhiều lần ghi trên cùng một khóa nóng**. Nếu bộ đếm lượt xem bài viết tăng từ `1` lên `100` trong `1` giây, `WriteBehindBuffer` chỉ giữ khóa đó đúng một lần trong hàng đợi thứ tự `VecDeque` và ghi đè giá trị mới nhất `100` vào bảng băm `pending`: khi xả lô, cơ sở dữ liệu chỉ chịu **đúng `1` giao dịch ghi thay vì `100`**! Đặc biệt trong Rust, khi `flush_write_behind` rút lô ra khỏi `Mutex` và nhả khóa trước khi gọi I/O xuống cơ sở dữ liệu, nếu lời gọi `save_batch` thất bại vì lỗi mạng tạm thời, hàm khôi phục `restore_failed_batch` bắt buộc phải kiểm tra `!self.pending.contains_key(&k)` trước khi nhét dữ liệu cũ trở lại đầu hàng đợi: nếu trong lúc đang xả lô lỗi có một luồng khác vừa ghi giá trị mới hơn (`20`) lên RAM, bản ghi thất bại cũ (`10`) tuyệt đối không được ghi đè ngược lên bản ghi mới (`20`)!
   - **Đánh đổi**: Đạt thông lượng ghi cực đại và giảm mạnh áp lực I/O lên đĩa cứng, phù hợp cho bộ đếm tương tác, nhật ký thống kê hay tọa độ thiết bị IoT; ngược lại, luôn tồn tại **cửa sổ rủi ro mất dữ liệu** nếu máy chủ Redis mất điện trước khi hàng đợi bẩn kịp xả xuống đĩa.

| Tiêu chí kiến trúc | `Cache-Aside` | `Write-Through` | `Write-Behind` (`Write-Back`) |
|---|---|---|---|
| **Độ trễ Đọc (Hit / Miss)** | Hit: `< 1 ms`; Miss: chờ DB + ghi đệm | Luôn `< 1 ms` cho dữ liệu vừa ghi | Luôn `< 1 ms` (*Read-Your-Own-Writes*) |
| **Độ trễ Ghi** | Thấp (chỉ ghi DB + xóa khóa đệm) | Cao (chờ đồng bộ cả DB và đệm) | Cực thấp (chỉ ghi vào RAM, xả lô sau) |
| **Rủi ro mất dữ liệu** | Rất thấp (DB luôn nhận ghi đồng bộ) | Thấp nhất (chỉ cập nhật RAM khi DB thành công) | **Cao nhất** (mất phần chưa kịp xả nếu mất điện) |
| **Áp lực ghi xuống DB** | $1 : 1$ theo số lệnh ghi | $1 : 1$ theo số lệnh ghi | **Giảm mạnh** nhờ gộp lô & gộp khóa nóng |
| **Trường hợp ứng dụng** | Hồ sơ người dùng, danh mục sản phẩm | Cấu hình hệ thống, bảng tỷ giá, phiên bản khóa | Bộ đếm lượt xem/like, dữ liệu đo lường IoT |

---

### 3. Tam Đại Hiểm họa Bộ đệm & Bộ ba Phòng vệ (*Single-Flight*, *Bloom Filter*, *TTL Jitter*)

Khi hệ thống vận hành dưới tải cao thực tế, một tầng đệm thiếu phòng vệ có thể tự biến thành ngòi nổ phá sập cơ sở dữ liệu nhanh hơn cả khi không dùng đệm. Ba hiểm họa lớn nhất dưới đây đều cần cơ chế triệt tiêu riêng biệt ngay từ tầng thiết kế:

#### A. Đàn bò giẫm đạp (*Cache Stampede / Thundering Herd*) & Giao thức Single-Flight

Khi một khóa cực nóng hết hạn TTL (hoặc vừa bị vô hiệu hóa), nếu có `N` yêu cầu đồng thời đi tới, toàn bộ `N` luồng đều đọc thấy `StoreLookup::Miss` và cùng lúc gọi `loader(key)` để truy vấn cơ sở dữ liệu nguồn. Giải pháp chuẩn mực của ngành là **Single-Flight Coalescing** (phổ biến trong Go `singleflight`, Nginx proxy cache lock và `SafeCacheEngine::get_or_load` của chúng ta):

1. Sau khi trượt ở đường dẫn nhanh trên RAM và vượt qua cổng Bloom Filter, mọi luồng đi tìm khóa `K` sẽ bước vào bảng điều phối `in_flight: Mutex<HashMap<K, Arc<FlightEntry>>>` để lấy về một tay cầm `Arc<FlightEntry>` gắn riêng cho khóa `K` (giải phóng khóa bảng `in_flight` ngay sau khi nhân bản `Arc`, để các khóa khác hoàn toàn không bị chặn lẫn nhau!).
2. Toàn bộ các luồng đòi cùng khóa `K` sẽ xếp hàng ở `entry.lock.lock()`. Chỉ luồng đầu tiên chiếm được khóa đi tiếp vào bước **Kiểm tra lặp hai lần (*Double-Checked Locking*)**: nó kiểm tra lại `storage` thêm một lần nữa trước khi chạm tới nguồn dữ liệu.
3. Luồng đầu tiên thấy `storage` vẫn trống trở thành **Luồng Dẫn đầu (`SingleFlightLeader`)**, giải phóng mọi khóa nội bộ của bộ đệm rồi thực thi `loader(key)`. Trong suốt thời gian `loader` đang chạy, các luồng đến sau bị giữ nhẹ nhàng tại `entry.lock.lock()`.
4. Ngay khi luồng dẫn đầu nạp kết quả vào `storage`, `FlightLeaderGuard` tự động chạy hàm `Drop` để gỡ bỏ khóa khỏi bảng `in_flight` (với kiểm tra danh tính con trỏ **`Arc::ptr_eq`** để không bao giờ xóa nhầm một lượt nạp mới hơn) rồi mới nhả `entry.lock`. Tức thì, tất cả các luồng theo sau tỉnh dậy, chạm lại vào `storage` ở bước *Double-Check*, nhận ngay giá trị vừa nạp với nhãn `SingleFlightCoalesced` mà **số lần chạm cơ sở dữ liệu vẫn giữ nguyên đúng bằng `1`**!
5. Nếu `loader(key)` gặp lỗi kết nối (`Err(CacheError::BackendUnavailable)`) hoặc thậm chí xảy ra `panic!`, `FlightLeaderGuard::drop` vẫn thực thi tất định để dọn sạch `in_flight`, bảo đảm không một khóa nào bị kẹt vĩnh viễn và các yêu cầu sau đó được thử lại bình thường.

```text
SƠ ĐỒ AQUASCOPE (R / W / O) & QUY TRÌNH PHÂN TÁCH KHÓA TRONG `get_or_load`
──────────────────────────────────────────────────────────────────────────────────────────
Lệnh / Giai đoạn trong `SafeCacheEngine::get_or_load`   Trạng thái Sở hữu & Khóa Đồng bộ
───────────────────────────────────────────────────────┼──────────────────────────────────
1. Kiểm tra nhanh: `self.get(key)`                     │ Khóa `storage` cực ngắn (~50 ns)
   └─ Nhả `MutexGuard<ArenaLruStore>` ngay cuối block  │ [storage: RẢNH]
2. Cổng Bloom: `bloom.might_contain(key)`              │ Khóa `bloom` cực ngắn, trả ngay nếu false
   └─ Nhả `MutexGuard<BloomFilter>` ngay cuối block    │ [bloom: RẢNH]
3. Lấy ổ khóa nạp riêng:                               │
   let entry = { let mut m = in_flight.lock()?; ... }; │ Khóa `in_flight` chỉ để clone `Arc`!
   └─ Nhả `MutexGuard<HashMap>` NGAY LẬP TỨC!          │ [in_flight: RẢNH] | entry: Arc [R - -]
4. Chiếm khóa riêng của khóa `K`:                      │
   let _guard = FlightLeaderGuard { ... };             │ Chiếm `entry.lock` [R W O] CHỈ cho khóa K
5. Double-check `storage`: nếu Hit -> `Coalesced`!     │ Khóa khác ("k2") vẫn chạy song song 100%!
6. Chạy `loader(key)?`                                 │ Không giữ `storage`, `bloom` hay `in_flight`!
7. Kết thúc / Thoát lỗi `?` -> `_guard` tự `Drop`:     │
   • Nếu `Arc::ptr_eq` khớp -> `in_flight.remove(key)` │ Thứ tự khóa bất biến: entry.lock -> in_flight
   • Sau đó nhả `entry.lock`                           │ 0 Deadlock · 0 Rò rỉ khóa nạp!
```

#### B. Thủng bộ đệm (*Cache Penetration*) & Toán học Bộ lọc Bloom

Nếu *Cache Stampede* xảy ra trên khóa **có thật** vừa hết hạn, thì *Cache Penetration* lại là cuộc tấn công vào các khóa **không tồn tại**. Hai lớp phòng thủ phối hợp giúp triệt tiêu hiểm họa này:

- **Đệm giá trị âm tính (*Negative Sentinel Caching*)**: Khi `loader(key)` truy vấn cơ sở dữ liệu và trả về `Ok(None)`, thay vì bỏ qua khiến yêu cầu tiếp theo lại chui xuống đĩa, động cơ ghi hẳn một thẻ đánh dấu `CachedValue::NegativeSentinel` vào `ArenaLruStore` kèm thời gian sống ngắn riêng biệt `negative_ttl_ms` (ví dụ `30` giây thay vì `1` giờ). Mọi truy vấn lặp lại vào cùng mã giả mạo sẽ được trả ngay `None` với nguồn `CacheSource::NegativeHit` từ RAM! Tuy nhiên, nếu kẻ tấn công phát sinh hàng triệu mã ngẫu nhiên *khác nhau mỗi lần gọi* (`user:-1`, `user:-2`, `user:-3`...), việc đệm giá trị âm tính sẽ nhanh chóng làm đầy RAM và đẩy các khóa hợp lệ ra khỏi LRU.
- **Bộ lọc Bloom (*Bloom Filter*)**: Là cấu trúc dữ liệu xác suất dựa trên một mảng bit kích thước $m$ bit và $k$ hàm băm độc lập. Để giảm chi phí tính toán băm mà vẫn giữ chất lượng phân bố đồng đều, kỹ thuật **băm kép Kirsch–Mitzenmacher** chỉ cần tính hai giá trị băm gốc $h_1(x)$ (bằng `fnv1a_64`) và $h_2(x)$ (bằng `splitmix64`), rồi suy ra toàn bộ $k$ vị trí bit theo công thức:

$$g_i(x) = \bigl(h_1(x) + i \cdot h_2(x)\bigr) \bmod m \qquad (0 \le i < k)$$

Khi thiết kế bộ lọc cho $n$ khóa hợp lệ kỳ vọng với xác suất dương tính giả mục tiêu $p \in (0, 1)$, số bit tối ưu $m$ và số hàm băm tối ưu $k$ được xác định chính xác từ lý thuyết thông tin:

$$m = -\frac{n \ln p}{(\ln 2)^2}, \qquad k = \frac{m}{n} \ln 2$$

Xác suất một khóa không tồn tại vô tình khớp cả $k$ bit đã bật là $p_{\text{fp}} \approx (1 - e^{-kn/m})^k$. Ví dụ với $n = 1.000.000$ người dùng hợp lệ và $p = 1\%$ ($0{,}01$), bộ lọc chỉ tiêu tốn khoảng $9{,}58 \text{ triệu bit} \approx 1{,}14 \text{ MiB}$ RAM — nhỏ hơn gấp hàng chục lần so với lưu toàn bộ khóa chuỗi trong `HashSet`! Tính chất sống còn của Bloom Filter là **tỷ lệ âm tính giả luôn bằng `0%`**: nếu `might_contain(key)` trả về `false`, khóa đó **chắc chắn 100% chưa từng được nạp** vào bộ lọc và bị chặn đứng ở cổng `CacheSource::BloomRejected` với `0` truy vấn cơ sở dữ liệu và `0` ô RAM cache bị ô nhiễm. Điểm đánh đổi cần chú ý: mọi thao tác tạo bản ghi mới hợp lệ trong hệ thống bắt buộc phải đăng ký khóa vào Bloom Filter (`seed_store_and_bloom` / `register_known_key`), và Bloom Filter chuẩn không hỗ trợ phép xóa từng phần tử (khi cần xóa thường dùng *Counting Bloom Filter* hoặc dựng lại bộ lọc định kỳ).

#### C. Tuyết lở bộ đệm (*Cache Avalanche*) & Jitter Tất định

Khi hàng chục nghìn mục dữ liệu cùng được gán một mốc hết hạn cố định `base_ttl_ms`, bất kỳ sự cố đồng bộ nào cũng làm toàn bộ tập khóa rụng đồng loạt tại cùng một thời điểm, tạo ra xung tải gấp hàng trăm lần dội vào cơ sở dữ liệu. Phương pháp hóa giải triệt để là cộng thêm một khoảng lệch **TTL Jitter**:

$$\text{TTL}_{\text{thực}} = \text{base\_ttl\_ms} + \bigl(\text{SplitMix64}(\text{FNV1a}(K)) \bmod (\text{jitter\_ms} + 1)\bigr)$$

Trong cài đặt của `TtlPolicy::effective_ttl_ms`, thay vì phụ thuộc vào bộ sinh số ngẫu nhiên dùng chung khóa toàn cục, ta băm khóa bằng `fnv1a_64` và trộn bit bằng `splitmix64`. Kết quả vừa phân bố đều khắp đoạn `[base_ttl_ms, base_ttl_ms + jitter_ms]`, vừa hoàn toàn không tranh chấp tài nguyên đa luồng và tái lập được trong mọi bài kiểm thử tất định.

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Một kỹ sư triển khai hàm `get_or_load` cho bộ đệm đa luồng như đoạn mã giả Rust dưới đây để tiết kiệm một lần lấy khóa `storage`:

```rust,ignore
pub fn get_or_load_buggy(&self, key: &str, loader: impl FnOnce() -> Option<String>) -> Option<String> {
    let mut store = self.storage.lock().unwrap();
    if let Some(val) = store.get(key) {
        return Some(val.clone());
    }
    let loaded = loader();
    if let Some(ref v) = loaded {
        store.insert(key.to_string(), v.clone());
    }
    loaded
}
```

Giả sử hàm `loader()` truy vấn mạng tới PostgreSQL mất `40 ms`, trong khi khóa nóng `"product:flash_sale"` vừa hết hạn và cùng lúc có `500` yêu cầu truy vấn `499` khóa *khác nhau* đang nằm sẵn trong RAM (`Cache Hit`). Điều gì sẽ xảy ra về mặt thông lượng và hành vi đối với các khóa không tồn tại?

- **Phân tích**:
  1. **Biến toàn bộ tầng đệm đa luồng thành tắc nghẽn đơn luồng (Holding Lock Across I/O)**: Vì biến `store` (`MutexGuard`) được giữ suốt thời gian gọi `loader()` kéo dài `40 ms`, toàn bộ `499` luồng đang muốn đọc các khóa *khác hoàn toàn* đã nằm sẵn trên RAM (`Cache Hit` đáng lẽ chỉ mất `50 ns`) đều bị treo cứng tại `self.storage.lock()` để chờ một truy vấn mạng không liên quan! Thông lượng của cả cụm đệm sụt xuống đúng `1 / 0,04s = 25` yêu cầu/giây bất kể số lõi CPU.
  2. **Lỗ hổng Thủng bộ đệm (Cache Penetration)**: Khi `loader()` trả về `None` (khóa không tồn tại), nhánh `if let Some(ref v) = loaded` bỏ qua không ghi nhận `NegativeSentinel` vào bộ đệm. Nếu không có Bloom Filter hoặc Negative Cache, mọi lượt gọi tiếp theo vào cùng khóa không tồn tại đó đều tiếp tục khóa toàn bộ `storage` thêm `40 ms` nữa để chạy lại vào cơ sở dữ liệu.
</details>

---

### 4. Hàng đợi Thông điệp Tin cậy: Áp lực ngược, Khử trùng lặp, Lease Timeout & DLQ

Nếu bộ đệm giải quyết bài toán tăng tốc đường đọc (*read path*), thì **Hàng đợi thông điệp (*Message Queue*)** là bộ giảm chấn bảo vệ đường ghi (*write path*) và tách rời các tiến trình xử lý nặng. Khác với một vòng đệm `VecDeque` đơn sơ chỉ biết `push` và `pop` như trong các ví dụ đồ chơi, một hàng đợi thông điệp đạt chuẩn sản xuất phải bảo đảm **bốn bất biến tin cậy** ngay cả khi mạng rớt gói hoặc tiến trình Worker đột tử giữa chừng:

```text
MÁY TRẠNG THÁI & BẤT BIẾN DUNG LƯỢNG TRONG `ReliableMessageQueue<T>`
──────────────────────────────────────────────────────────────────────────────────────────
  [Bất biến cốt lõi:  ready.len() + in_flight.len() <= config.capacity ]

  Producer ──► publish(idem_key, payload)
                 │
                 ├──(idem_key nằm trong dedup_set)──────────────────► Ok(Deduplicated)
                 ├──(ready + in_flight >= capacity)─────────────────► Err(QueueFull) [KHÔNG ghi dedup_set!]
                 ▼
            [ READY QUEUE ]  (VecDeque FIFO O(1), attempts = 0)
                 │
                 │ poll() -> attempts += 1; visible_at = now + visibility_timeout_ms
                 ▼
            [ IN-FLIGHT ]    (HashMap<id, Envelope> — vẫn chiếm 1 suất capacity!)
                 │
                 ├──(Worker hoàn tất trước hạn -> ack(id))──────────► [ACKNOWLEDGED] (trả capacity)
                 │
                 ├──(Worker báo lỗi -> nack(id, reason) HOẶC now >= visible_at_ms hết Lease)
                 │      │
                 │      ├──(attempts < max_attempts)──► Đẩy lại cuối READY QUEUE (Requeued)
                 │      └──(attempts >= max_attempts)─► Chuyển sang [DEAD-LETTER QUEUE (DLQ)]
                 │                                       (Giải phóng suất capacity hàng chính)
                 ▼
            [ DEAD-LETTER QUEUE ] ──(Kỹ sư sửa lỗi & gọi replay_dead_letter)──► READY QUEUE
```

Hãy mổ xẻ bốn cơ chế kỹ thuật đứng sau máy trạng thái trên:

1. **Áp lực ngược cứng (`ready.len() + in_flight.len() <= capacity`)**: Đây là bẫy thiết kế tinh vi mà nhiều lập trình viên dễ bỏ sót khi chỉ kiểm tra `ready.len() >= capacity`. Giả sử dung lượng hàng đợi là `2` và cả `2` thông điệp vừa được hai Worker gọi `poll()` chuyển sang trạng thái `in_flight` (vì thế `ready.len() == 0`). Nếu `publish` cho phép nạp thêm thông điệp thứ `3` và thứ `4` vào `ready`, thì khi hai Worker ban đầu sập hoặc trả `nack`, tổng số thông điệp hoạt động trong hàng đợi sẽ vọt lên `4 > capacity` — vi phạm hợp đồng dung lượng hoặc khiến lệnh thu hồi `nack` bị từ chối làm mất dữ liệu! Tính tổng `active = ready.len() + in_flight.len()` bảo đảm bất biến rằng mọi thông điệp đang bay luôn được **đặt cọc sẵn chỗ quay về** nếu xử lý thất bại.
2. **Thứ tự kiểm tra Lũy đẳng (*Idempotency*) trước Back-Pressure & Cửa sổ Trượt Có giới hạn**: Khi nhà sản xuất gửi lại một thông điệp do đứt mạng không kịp nhận biên lai (*retry*), hàng đợi kiểm tra `dedup_set` *trước*:
   - Nếu `idempotency_key` **đã từng được tiếp nhận hợp lệ** trước đó (nằm trong `dedup_set`), trả ngay `Ok(PublishReceipt::Deduplicated)` — ngay cả khi hàng đợi hiện đang đầy — vì thông điệp đó vốn đã nằm trong hệ thống rồi!
   - Ngược lại, nếu đó là một khóa **hoàn toàn mới** nhưng hàng đợi đang đầy (`active >= capacity`), hàm phải trả `Err(QueueError::QueueFull)` **trước khi chạm vào `dedup_set`**. Nếu lỡ ghi khóa mới vào `dedup_set` trước rồi mới kiểm tra `QueueFull`, lần thử lại hợp lệ của nhà sản xuất vài giây sau sẽ bị nhận nhầm thành `Deduplicated` và thông điệp bị nuốt mất vĩnh viễn!
   - Để `dedup_set` không phình to làm rò rỉ bộ nhớ sau nhiều tuần vận hành, hàng đợi duy trì một cửa sổ trượt FIFO `dedup_order: VecDeque<String>` kích thước cố định `dedup_window_size` để đào thải những khóa lũy đẳng quá cũ.
3. **Ngữ nghĩa Giao nhận (*At-Least-Once* + Hợp đồng Thuê bao *Visibility Timeout / Lease*)**:
   - Giao thức *"Chính xác một lần"* (*Exactly-Once*) thuần túy qua mạng không đáng tin cậy là bài toán bất khả thi nếu thiếu sự phối hợp ở đầu cuối tiêu thụ; chuẩn mực công nghiệp là **Ít nhất một lần (*At-Least-Once Delivery*) kết hợp Người tiêu thụ Lũy đẳng (*Effectively-Once*)**.
   - Nếu Worker gọi `pop()` rút thông điệp khỏi hàng đợi rồi tiến trình Worker bị mất điện sau `5` mili-giây, thông điệp sẽ biến mất vĩnh viễn nếu hàng đợi xóa ngay lúc `pop()`. Thay vào đó, `poll()` chuyển thông điệp sang bảng `in_flight`, tăng `attempts += 1`, và cấp một **giấy thuê bao (*lease*)** có hạn `visible_at_ms = now_ms + visibility_timeout_ms`.
   - Trong khoảng thời gian trước hạn `visible_at_ms`, không một Worker nào khác nhìn thấy thông điệp này. Nếu Worker 1 xử lý xong và gọi `ack(id)` kịp hạn, thông điệp mới thực sự rời khỏi hệ thống. Nhưng nếu Worker 1 treo quá lâu (`now_ms >= visible_at_ms`), `reclaim_expired_leases` tự động thu hồi thông điệp đó trả về hàng đợi `ready` (sắp xếp theo `id` tăng dần để loại bỏ tính bất định của thứ tự duyệt `HashMap` trong Rust) cho Worker 2 xử lý! Và nếu Worker 1 "xác sống" đột ngột tỉnh dậy gọi `ack(id)` *sau khi* lease đã hết hạn và bị thu hồi, lệnh `ack` sẽ bị từ chối với `Err(QueueError::MessageNotFound(id))` nhằm tránh đánh dấu nhầm công việc đang được Worker 2 thực hiện.
4. **Cách ly Thông điệp Độc (*Poison Pill*) sang Hàng đợi Thư chết (*Dead-Letter Queue — DLQ*)**:
   - Khi một thông điệp bị hỏng cú pháp hoặc chạm lỗi logic không thể tự phục hồi, việc thử lại vô tận sẽ làm cạn kiệt toàn bộ tài nguyên Worker. Nhờ bộ đếm `attempts` trên `MessageEnvelope` và ngưỡng `max_attempts`, ngay khi một bản tin bị `nack` hoặc quá hạn lease chạm tới `attempts >= max_attempts`, nó được chuyển dứt khoát sang `dead_letter` (kèm thông điệp lỗi `failure_reason` và mốc thời gian), đồng thời giải phóng ngay một suất dung lượng trên hàng đợi chính. Sau khi đội ngũ kỹ thuật sửa lỗi ở mã nguồn tiêu thụ hoặc sửa bản ghi nguồn, thao tác `replay_dead_letter(id)` đặt lại `attempts = 0` và đưa thông điệp quay trở lại dòng chảy chính an toàn.

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Một lập trình viên viết hàm `publish` cho hàng đợi có giới hạn `capacity` kèm cửa sổ khử trùng lặp như sau:

```rust,ignore
pub fn publish_broken(&mut self, key: String, payload: String) -> Result<u64, &'static str> {
    if !self.dedup_set.insert(key.clone()) {
        return Err("trùng lặp");
    }
    if self.ready.len() >= self.capacity {
        return Err("hàng đợi đầy");
    }
    let id = self.next_id;
    self.next_id += 1;
    self.ready.push_back((id, key, payload));
    Ok(id)
}
```

Đoạn mã trên chứa **hai lỗi kiến trúc nghiêm trọng** khiến hệ thống vừa làm mất dữ liệu hợp lệ khi tải cao, vừa vượt trần bộ nhớ khi Worker đang chạy. Hãy chỉ rõ hai lỗ hổng đó:

- **Phân tích**:
  1. **Nhiễm bẩn bảng khử trùng lặp khi bị từ chối do đầy (`Idempotency Poisoning`)**: Lệnh `self.dedup_set.insert(key.clone())` chạy *trước* bước kiểm tra `self.ready.len() >= self.capacity`. Khi hàng đợi đầy và hàm trả về `Err("hàng đợi đầy")`, khóa `key` đó vẫn bị kẹt lại vĩnh viễn trong `dedup_set` dù thông điệp chưa hề được đưa vào hàng đợi! Khi nhà sản xuất nhận lỗi tạm thời và gửi lại đúng khóa `key` đó lúc hàng đợi đã vơi, `dedup_set.insert` trả về `false` và từ chối oan như thể thông điệp đã xử lý rồi — làm mất trắng dữ liệu giao dịch.
  2. **Bỏ quên số thông điệp `in_flight` trong phép kiểm tra dung lượng (`self.ready.len()`)**: Nếu `capacity = 10` và `10` Worker vừa rút hết `10` thông điệp sang trạng thái đang chạy (`in_flight`), lúc này `ready.len() == 0`. Hàm `publish_broken` sẽ cho phép nạp thêm `10` thông điệp mới vào `ready`. Nếu `10` Worker kia gặp sự cố mạng và đồng loạt trả `nack` hoặc hết hạn lease, hệ thống đột ngột phải chứa `20` thông điệp (gấp đôi trần `capacity`), phá vỡ cam kết giới hạn bộ nhớ (*back-pressure*).
</details>

---

### 5. Hủy hiệu lực Bộ đệm (`Cache Invalidation`) & Kỷ luật Đồng thời trong Rust

Phil Karlton từng để lại một nhận xét nổi tiếng trong giới kỹ sư hệ thống: *"Chỉ có hai thứ khó trong khoa học máy tính: Hủy hiệu lực bộ nhớ đệm (Cache Invalidation) và Đặt tên."* Tại sao thao tác xóa một khóa trong Redis lại ẩn chứa nhiều cạm bẫy hơn vẻ bề ngoài?

Xét kịch bản bảo mật kinh điển: một người dùng nghi ngờ bị lộ phiên đăng nhập và nhấn **"Đổi mật khẩu"** ở máy chủ khu vực Singapore, trong khi hệ thống vận hành `10` cụm Redis bản sao chỉ đọc đặt rải rác ở châu Á, châu Âu và châu Mỹ để phục vụ xác thực dưới `5 ms`.

1. **Cửa sổ Không nhất quán (*Replication Propagation Window*)**: Khi máy chủ Singapore cập nhật mật khẩu mới xuống cơ sở dữ liệu chính và phát lệnh `invalidate` sang `10` cụm đệm khu vực, tin nhắn mạng đi sang châu Âu và châu Mỹ mất `80–250 ms`. Trong chính cửa sổ thời gian đó, kẻ tấn công dùng mã phiên (*session token*) cũ kết nối vào máy chủ châu Âu vẫn có thể vượt qua bước kiểm tra vì nút đệm ở đó chưa kịp nhận lệnh xóa!
2. **Cuộc đua Đọc cũ – Ghi đè mới (*Read-Repair / Stale Overwrite Race*)**: Ngay cả trong một cụm trung tâm dữ liệu duy nhất, nếu Luồng Đọc A vừa bị trượt bộ đệm và đọc giá trị cũ `v1` từ bản sao cơ sở dữ liệu xong, đúng lúc đó Luồng Ghi B cập nhật `v2` vào DB chính và gọi `invalidate(key)` trên Redis, rồi ngay sau đó Luồng Đọc A mới chạy tới bước ghi `v1` vào Redis — giá trị cũ `v1` sẽ "hồi sinh" và nằm lì trong Redis cho tới hết TTL!
3. **Bốn chiến lược phối hợp thực chiến**:
   - **Phiên bản hóa khóa (*Key / Token Versioning*)**: Thay vì chỉ xóa phiên cũ một cách thụ động, mỗi hồ sơ người dùng mang một số nguyên tăng đơn điệu `password_version`. Mã phiên JWT/token nhúng sẵn số phiên bản lúc phát hành, còn máy chủ kiểm tra nhanh số phiên bản mới nhất qua đệm hoặc sổ thu hồi tập trung. Khi đổi mật khẩu, `password_version` tăng từ `1` lên `2`, lập tức biến mọi token mang `v=1` thành vô hiệu bất kể chúng đi qua nút biên nào (bạn sẽ thực hành cài đặt `VersionedSessionGuard` ở Bài tập 2).
   - **TTL ngắn kết hợp Danh sách Thu hồi Tập trung (*Short TTL + Central Revocation List*)**: Giữ TTL bộ đệm phiên rất ngắn (`30–60` giây) cho thao tác đọc thường, đồng thời đẩy các sự kiện nhạy cảm (đổi mật khẩu, thu hồi quyền) vào một tập hợp thu hồi tập trung đọc nhất quán.
   - **Mẫu Cache-Aside kép (*Delete-Then-Delete / Delayed Double Delete*)** hoặc **CDC Outbox (*Change Data Capture*)**: Đọc luồng nhật ký thay đổi WAL từ cơ sở dữ liệu nguồn (Debezium / Outbox Pattern) để đẩy lệnh hủy hiệu lực theo thứ tự tất định qua hàng đợi sự kiện thay vì để ứng dụng tự xóa rời rạc.
   - **Tuân thủ Thứ tự Khóa Tuyệt đối trong Rust (*Lock Ordering & Poisoning Safety*)**: Khi bọc `ArenaLruStore`, `BloomFilter`, `in_flight` và `WriteBehindBuffer` trong các `Mutex` tách biệt thay vì một ổ khóa khổng lồ duy nhất, ta thu được khả năng xử lý song song vượt trội — với điều kiện tuyệt đối **không tạo chu trình khóa (*Lock Inversion*)**. Trong `SafeCacheEngine`, `storage`, `bloom`, `write_behind_buf` và `metrics` đều là các **khóa lá (*leaf locks*)**: không một hàm nào được phép chiếm khóa thứ hai hay gọi ra I/O mạng trong khi đang giữ các khóa này. Duy nhất `FlightLeaderGuard` thực hiện khóa hai tầng theo một chiều cố định duy nhất: `entry.lock` $\rightarrow$ `in_flight` (khi dọn dẹp trong `Drop`), còn chiều ngược lại hoàn toàn không tồn tại nhờ việc luôn giải phóng `in_flight` trước khi chạm tới `entry.lock`. Đồng thời, tránh `.unwrap()` tràn lan trên `Mutex::lock()` mà ánh xạ về lỗi miền `CacheError::LockPoisoned` giúp hệ thống báo lỗi có kiểm soát nếu một luồng ngoại biên bất ngờ hoảng loạn.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Quan sát đoạn mã sau mô phỏng một kỹ sư đang viết hàm dọn dẹp bộ đệm hết hạn và tái cấu trúc hàm hủy liên kết nút đôi trong `ArenaLruStore`:

```rust,ignore
use std::collections::HashMap;

pub struct Node { pub prev: Option<usize>, pub next: Option<usize> }

pub fn cleanup_and_unlink(
    expirations: &mut HashMap<String, u64>,
    nodes: &mut [Option<Node>],
    idx: usize,
    now_ms: u64,
) {
    for (k, &exp) in expirations.iter() {
        if now_ms >= exp {
            expirations.remove(k);
        }
    }
    let cur = nodes[idx].as_mut().unwrap();
    if let Some(p) = cur.prev {
        nodes[p].as_mut().unwrap().next = cur.next;
    }
    cur.prev = None;
}
```

Tại sao Borrow Checker của Rust 2024 từ chối **cả hai** thao tác trong hàm trên (kể cả khi bạn biết rõ `p != idx`), và cách giải quyết không cần dùng `unsafe` là gì?

- **Phân tích**:
  1. **Lỗi `E0502` ở vòng lặp `expirations.iter()`**: Vòng lặp giữ một tham chiếu bất biến `&HashMap` xuyên suốt thân vòng lặp (bởi trình duyệt `Iter` trỏ trực tiếp vào các bucket bên trong bảng băm). Gọi `expirations.remove(k)` cần tham chiếu khả biến độc quyền `&mut HashMap` — nếu cho phép xóa tại chỗ khi đang duyệt, bảng băm có thể tái cấp phát (*rehash*) và biến con trỏ của vòng lặp thành con trỏ lơ lửng! Cách sửa chuẩn: thu thập các khóa hết hạn vào một `Vec<String>` trước, kết thúc vòng lặp `.iter()` để nhả mượn bất biến, rồi mới lặp qua `Vec` để gọi `remove`.
  2. **Lỗi `E0499` ở mảng `nodes`**: `let cur = nodes[idx].as_mut().unwrap();` giữ một tham chiếu khả biến `&mut` trỏ vào phần tử thuộc lát cắt `nodes`, và tham chiếu này vẫn còn sống tới dòng `cur.prev = None;` ở cuối hàm. Khi nhánh `if` gọi `nodes[p].as_mut()`, trình kiểm tra mượn thấy lát cắt `nodes` đang bị mượn khả biến một lần rồi nên không cho phép tạo mượn khả biến thứ hai cùng lúc (vì tại thời điểm biên dịch, `rustc` không chứng minh được hai chỉ số `p` và `idx` luôn khác nhau). Cách sửa thuần an toàn không `unsafe`: chỉ dùng mượn bất biến ngắn hạn để **sao chép hai chỉ số `usize` `(prev, next)` ra biến cục bộ**, nhả mượn đó đi, rồi sửa từng nút `nodes[p]`, `nodes[n]` và `nodes[idx]` ở các câu lệnh tách rời tuần tự nhau!
</details>

---

### 6. Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

Khi triển khai tầng bộ đệm phân tán và hàng đợi thông điệp trong các hệ sinh thái phổ biến, ngôn ngữ lập trình quyết định trực tiếp những rủi ro nào bị đẩy sang lúc chạy sản xuất và những rủi ro nào được triệt tiêu ngay lúc biên dịch:

| Khía cạnh kỹ thuật | `C / C++` | `Python / JavaScript / Go` | `Rust 2024` |
|---|---|---|---|
| **Giải mã khung dây RESP2** | Dễ mắc lỗi đọc tràn bộ đệm, nhầm dấu độ dài âm (`-1` vs `-2`), hoặc cấp phát OOM do tin vào chiều dài gói mạng thô. | Python/JS tốn nhiều cấp phát chuỗi và kiểm tra kiểu động; Go kiểm tra biên lát cắt nhưng vẫn có thể `panic` nếu cắt lát cắt sai biên chỉ số. | **Kiểm tra biên tường minh với `.get()`, `checked_add`, `RespError`**: chặn tràn số nguyên, độ sâu lồng nhau và cắt gói tin mà không bao giờ gây `panic!` hay lỗi bộ nhớ. |
| **Cấu trúc LRU $O(1)$** | Dùng con trỏ thô liên kết đôi (`*prev`, `*next`): tốc độ cao nhưng một sai sót khi tách nút là lỗi *Use-After-Free* hoặc hỏng Heap. | Python có `OrderedDict` (chậm hơn vì cấp phát đối tượng Heap và GIL); JS có `Map` giữ thứ tự chèn; Go thường dùng `container/list` kiểu `any` mất an toàn kiểu. | **`ArenaLruStore` chỉ số mảng + `HashMap`**: đạt $O(1)$ thuần túy, tái dùng ô nhớ trống không rò rỉ, `#![forbid(unsafe_code)]`, hoàn toàn an toàn kiểu tổng quát. |
| **Đồng bộ khóa nạp & Bộ đệm** | Tự gắn `pthread_mutex_t` rời rạc bên cạnh dữ liệu; quên khóa hoặc khóa nhầm thứ tự tạo tranh chấp dữ liệu (*Undefined Behavior*). | Python chịu nút thắt GIL; JS chỉ chạy một luồng sự kiện; Go có `sync.Mutex` nhưng không gắn chặt khóa vào dữ liệu cần bảo vệ (dễ truy cập sót khóa). | **`Mutex<T>` bọc chặt dữ liệu bên trong**: hệ thống kiểu ép buộc muốn chạm vào `ArenaLruStore` hay `QueueState` bắt buộc phải lấy được `MutexGuard`, cộng RAII `FlightLeaderGuard` dọn sạch khóa ngay cả khi có lỗi. |
| **Áp lực ngược & Rò rỉ Lease** | Hàng đợi tự viết thường dễ tràn bộ nhớ hoặc rò rỉ khóa/bộ đếm nếu thoát sớm trên một nhánh xử lý lỗi. | Python/Go có kênh đệm nhưng không tích hợp sẵn `visibility_timeout`, khử trùng lặp có cửa sổ và DLQ; dễ quên hoàn trả trạng thái khi gặp ngoại lệ. | **`ReliableMessageQueue` đóng gói trọn vẹn bất biến**: `ready + in_flight <= capacity`, thu hồi lease theo `VirtualClock` tất định và `Drop` an toàn ở mọi nhánh `?`. |
| **Kiểm thử Thời gian TTL & Timeout** | Hay phụ thuộc `sleep` hoặc đồng hồ hệ thống `clock_gettime`, khiến bộ kiểm thử chậm chạp và hay sai số trên máy CI. | Phụ thuộc mock toàn cục hoặc `monkeypatch` thời gian dễ lọt sót ở các luồng nền. | **Giao ước `trait Clock: Send + Sync`**: hoán đổi tức thì giữa `VirtualClock` (`0 ms`, tua chuẩn từng mili-giây) và `MonotonicClock` nhờ tiêm phụ thuộc sạch. |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Dùng `Vec::remove(0)` làm hàng đợi hoặc quét tuyến tính $O(n)$ cho LRU**:
   - ❌ **Đối mẫu**: Lưu thông điệp hàng đợi trong `Vec<T>` và gọi `queue.remove(0)` để rút đầu hàng, buộc CPU dịch chuyển toàn bộ $n - 1$ phần tử còn lại trong bộ nhớ sau mỗi lần `pop`, biến thông lượng $O(1)$ thành sụt giảm bậc hai $O(n^2)$ khi hàng đợi dồn lên hàng trăm nghìn tin.
   - ✅ **Chuẩn mực**: Sử dụng bộ đệm vòng `VecDeque` (`pop_front` / `push_back` đạt $O(1)$ khấu hao) cho hàng đợi thông điệp (như bài học [Chương 28](./chuong_28.md)), và dùng `ArenaLruStore` chỉ số mảng kết hợp `HashMap` để đào thải LRU trong $O(1)$ mà không cần `unsafe`.
2. **Giữ `MutexGuard` của bảng đệm hoặc hàng đợi trong lúc gọi mạng (`loader` / `save_batch`)**:
   - ❌ **Đối mẫu**: Khóa toàn bộ `storage` trước khi gọi `loader(key)` hoặc giữ khóa `write_behind_buf` trong lúc chạy `store.save_batch(&batch)`, biến toàn bộ máy chủ đa luồng thành tắc nghẽn nối đuôi sau một kết nối cơ sở dữ liệu chậm.
   - ✅ **Chuẩn mực**: Thu hẹp `MutexGuard` vào một khối `{ ... }` siêu ngắn chỉ để đọc/cập nhật trạng thái RAM trong vài chục nano-giây và nhả khóa trước khi thực hiện bất kỳ thao tác I/O nào; riêng Single-Flight dùng khóa hạt mịn trên từng khóa `Arc<FlightEntry>` kết hợp `FlightLeaderGuard` có `Drop`.
3. **Ghi `idempotency_key` vào bảng khử trùng lặp trước khi kiểm tra trần dung lượng `QueueFull`**:
   - ❌ **Đối mẫu**: Đánh dấu khóa lũy đẳng là "đã nhận" ngay đầu hàm `publish`, để rồi ngay dòng sau lại trả về lỗi `QueueFull` — làm lần thử lại hợp lệ của nhà sản xuất bị từ chối nhầm là trùng lặp và mất vĩnh viễn giao dịch.
   - ✅ **Chuẩn mực**: Kiểm tra trùng lặp đối với những khóa *đã chấp nhận trước đó* rồi mới kiểm tra `ready.len() + in_flight.len() >= capacity`; chỉ ghi khóa mới vào `dedup_set` sau khi đã chắc chắn còn chỗ trong hàng đợi.
4. **Dùng `std::thread::sleep` cố định để kiểm thử TTL và hết hạn thuê bao (*Visibility Timeout*)**:
   - ❌ **Đối mẫu**: Chèn `std::thread::sleep(Duration::from_millis(120))` vào giữa hàm `main` và hàng chục unit test để đợi hết hạn `TTL = 100 ms`, vừa kéo dài thời gian chạy CI vừa gây lỗi ngẫu nhiên (*flaky*) khi máy chạy nền bị trễ lịch CPU.
   - ✅ **Chuẩn mực**: Trừu tượng hóa thời gian qua `pub trait Clock: Send + Sync`, dùng `VirtualClock` (`AtomicU64`) để kiểm chứng biên chính xác tới `ttl - 1 ms` so với `ttl` ở tốc độ `0 ms`, và đồng bộ hóa kiểm thử đa luồng bằng kênh `mpsc` hoặc bộ đếm chờ thay cho `sleep`.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Trước khi khảo sát trọn vẹn kiến trúc bốn mô-đun của crate `ch52`, bạn hãy tự tay biên dịch và chạy lần lượt `5` thí nghiệm độc lập dưới đây bằng `rustc --edition 2024`. Mỗi thí nghiệm tập trung chứng minh một cơ chế nền tảng trong toàn bộ tầng bộ đệm và hàng đợi:

### Thí nghiệm 1: Giải mã khung dây RESP2 an toàn & Pipelining nhiều lệnh

Thí nghiệm này minh họa cách Redis đóng gói lệnh `SET`, `GET` và giá trị rỗng `BulkString(None)` trên luồng byte TCP, đồng thời giải mã an toàn một lô nhiều lệnh nối đuôi nhau (*Pipelining*) và từ chối khung hỏng mà không hoảng loạn.

```rust
#[derive(Debug, PartialEq, Eq)]
enum Resp {
    Simple(String),
    Bulk(Option<Vec<u8>>),
    Array(Vec<Resp>),
}

fn encode(v: &Resp, out: &mut Vec<u8>) {
    match v {
        Resp::Simple(s) => out.extend_from_slice(format!("+{s}\r\n").as_bytes()),
        Resp::Bulk(None) => out.extend_from_slice(b"$-1\r\n"),
        Resp::Bulk(Some(b)) => {
            out.extend_from_slice(format!("${}\r\n", b.len()).as_bytes());
            out.extend_from_slice(b);
            out.extend_from_slice(b"\r\n");
        }
        Resp::Array(items) => {
            out.extend_from_slice(format!("*{}\r\n", items.len()).as_bytes());
            for item in items {
                encode(item, out);
            }
        }
    }
}

fn find_crlf(buf: &[u8], start: usize) -> Option<usize> {
    (start..buf.len().saturating_sub(1)).find(|&i| buf[i] == b'\r' && buf[i + 1] == b'\n')
}

fn decode_one(buf: &[u8], start: usize) -> Result<(Resp, usize), &'static str> {
    let tag = *buf.get(start).ok_or("thiếu tiền tố")?;
    let end = find_crlf(buf, start + 1).ok_or("khung chưa đủ CRLF")?;
    let line = std::str::from_utf8(&buf[start + 1..end]).map_err(|_| "lỗi UTF-8")?;
    let mut cur = end + 2;
    match tag {
        b'+' => Ok((Resp::Simple(line.to_string()), cur - start)),
        b'$' => {
            let len: isize = line.parse().map_err(|_| "độ dài sai")?;
            if len == -1 {
                return Ok((Resp::Bulk(None), cur - start));
            }
            if len < -1 {
                return Err("độ dài âm không hợp lệ");
            }
            let n = len as usize;
            let data_end = cur.checked_add(n).ok_or("tràn độ dài")?;
            if data_end + 2 > buf.len() || &buf[data_end..data_end + 2] != b"\r\n" {
                return Err("dữ liệu thiếu hoặc thiếu CRLF cuối");
            }
            Ok((Resp::Bulk(Some(buf[cur..data_end].to_vec())), data_end + 2 - start))
        }
        b'*' => {
            let count: usize = line.parse().map_err(|_| "số phần tử sai")?;
            let mut items = Vec::with_capacity(count.min(buf.len() - cur));
            for _ in 0..count {
                let (item, used) = decode_one(buf, cur)?;
                items.push(item);
                cur += used;
            }
            Ok((Resp::Array(items), cur - start))
        }
        _ => Err("tiền tố không hỗ trợ"),
    }
}

fn main() {
    let cmd1 = Resp::Array(vec![
        Resp::Bulk(Some(b"SET".to_vec())),
        Resp::Bulk(Some(b"k:1".to_vec())),
        Resp::Bulk(Some(b"a\r\nb".to_vec())), // Dữ liệu nhị phân chứa cả \r\n bên trong!
    ]);
    let cmd2 = Resp::Bulk(None);
    let mut wire = Vec::new();
    encode(&cmd1, &mut wire);
    encode(&cmd2, &mut wire);

    let (d1, used1) = decode_one(&wire, 0).unwrap();
    let (d2, used2) = decode_one(&wire, used1).unwrap();
    assert_eq!(d1, cmd1);
    assert_eq!(d2, cmd2);
    assert_eq!(used1 + used2, wire.len());
    assert!(decode_one(b"$10\r\nshort", 0).is_err());
    println!("Thi nghiem 1 OK: Pipeline {} byte, giai ma 2 khung khong panic.", wire.len());
}
```

### Thí nghiệm 2: Bộ đệm `ArenaLruStore` $O(1)$ không `unsafe` với tái sử dụng ô trống

Thí nghiệm này chứng minh cách dựng một danh sách liên kết đôi trên `Vec<Option<Node>>` kết hợp `HashMap` và ngăn xếp `free_slots` để đạt độ phức tạp $O(1)$ khi truy cập, cập nhật vị trí mới nhất (*MRU*) và đào thải khóa lâu nhất chưa dùng (*LRU*) mà không dùng bất kỳ con trỏ thô nào.

```rust
use std::collections::HashMap;

struct Node {
    key: &'static str,
    val: u64,
    prev: Option<usize>,
    next: Option<usize>,
}

struct MiniArenaLru {
    cap: usize,
    nodes: Vec<Option<Node>>,
    free: Vec<usize>,
    idx: HashMap<&'static str, usize>,
    head: Option<usize>,
    tail: Option<usize>,
}

impl MiniArenaLru {
    fn new(cap: usize) -> Self {
        Self { cap, nodes: Vec::new(), free: Vec::new(), idx: HashMap::new(), head: None, tail: None }
    }
    fn detach(&mut self, i: usize) {
        let (p, n) = { let node = self.nodes[i].as_ref().unwrap(); (node.prev, node.next) };
        if let Some(p) = p { self.nodes[p].as_mut().unwrap().next = n; } else { self.head = n; }
        if let Some(n) = n { self.nodes[n].as_mut().unwrap().prev = p; } else { self.tail = p; }
        let node = self.nodes[i].as_mut().unwrap();
        node.prev = None; node.next = None;
    }
    fn attach_front(&mut self, i: usize) {
        let old = self.head;
        let node = self.nodes[i].as_mut().unwrap();
        node.prev = None; node.next = old;
        if let Some(h) = old { self.nodes[h].as_mut().unwrap().prev = Some(i); } else { self.tail = Some(i); }
        self.head = Some(i);
    }
    fn get(&mut self, key: &'static str) -> Option<u64> {
        let &i = self.idx.get(&key)?;
        if self.head != Some(i) { self.detach(i); self.attach_front(i); }
        Some(self.nodes[i].as_ref().unwrap().val)
    }
    fn put(&mut self, key: &'static str, val: u64) -> Option<&'static str> {
        if let Some(&i) = self.idx.get(&key) {
            self.nodes[i].as_mut().unwrap().val = val;
            if self.head != Some(i) { self.detach(i); self.attach_front(i); }
            return None;
        }
        let mut evicted = None;
        if self.idx.len() >= self.cap && let Some(t) = self.tail {
            self.detach(t);
            let old = self.nodes[t].take().unwrap();
            self.idx.remove(&old.key);
            self.free.push(t);
            evicted = Some(old.key);
        }
        let n = Node { key, val, prev: None, next: None };
        let i = if let Some(s) = self.free.pop() { self.nodes[s] = Some(n); s } else { self.nodes.push(Some(n)); self.nodes.len() - 1 };
        self.idx.insert(key, i);
        self.attach_front(i);
        evicted
    }
}

fn main() {
    let mut cache = MiniArenaLru::new(2);
    assert_eq!(cache.put("a", 1), None);
    assert_eq!(cache.put("b", 2), None);
    assert_eq!(cache.get("a"), Some(1));       // "a" lên đầu MRU, "b" tụt xuống LRU
    assert_eq!(cache.put("c", 3), Some("b")); // Đầy -> bỏ "b", tái sử dụng đúng ô nhớ của "b"
    assert_eq!(cache.nodes.len(), 2);         // Mảng Arena không hề phình thêm!
    assert_eq!(cache.get("b"), None);
    assert_eq!(cache.get("a"), Some(1));
    println!("Thi nghiem 2 OK: Arena LRU O(1) dao thai chinh xac voi 0 unsafe, 2 slot co dinh.");
}
```

### Thí nghiệm 3: Bộ lọc Bloom Filter (0% Âm tính giả) & TTL Jitter chống Tuyết lở

Thí nghiệm này cài đặt mảng bit `Vec<u64>` theo phương pháp Kirsch–Mitzenmacher cho $n = 500$ khóa với ngưỡng $p = 1\%$, kiểm chứng tỷ lệ âm tính giả luôn bằng `0` và chứng minh hàm trộn bit `splitmix64` rải đều thời điểm hết hạn để triệt tiêu xung tuyết lở.

```rust
use std::collections::HashSet;

fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    for &b in bytes { h = (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3); }
    h
}

fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    let mut z = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

struct MiniBloom { words: Vec<u64>, m: usize, k: usize }

impl MiniBloom {
    fn optimal(n: usize, fp: f64) -> Self {
        let ln2 = std::f64::consts::LN_2;
        let m = ((-(n as f64) * fp.ln()) / (ln2 * ln2)).ceil() as usize;
        let k = ((m as f64 / n as f64) * ln2).round().max(1.0) as usize;
        Self { words: vec![0; m.div_ceil(64)], m, k }
    }
    fn insert(&mut self, key: &[u8]) {
        let h1 = fnv1a(key);
        let h2 = splitmix64(h1 ^ 0xa076_1d64_78bd_642f) | 1;
        for i in 0..self.k {
            let bit = (h1.wrapping_add((i as u64).wrapping_mul(h2)) % (self.m as u64)) as usize;
            self.words[bit / 64] |= 1u64 << (bit % 64);
        }
    }
    fn might_contain(&self, key: &[u8]) -> bool {
        let h1 = fnv1a(key);
        let h2 = splitmix64(h1 ^ 0xa076_1d64_78bd_642f) | 1;
        for i in 0..self.k {
            let bit = (h1.wrapping_add((i as u64).wrapping_mul(h2)) % (self.m as u64)) as usize;
            if (self.words[bit / 64] & (1u64 << (bit % 64))) == 0 { return false; }
        }
        true
    }
}

fn main() {
    let mut bf = MiniBloom::optimal(500, 0.01);
    for i in 0..500u32 { bf.insert(format!("user:{i}").as_bytes()); }
    for i in 0..500u32 { assert!(bf.might_contain(format!("user:{i}").as_bytes())); } // 0% âm tính giả!

    let fp = (10_000..11_000u32).filter(|i| bf.might_contain(format!("ghost:{i}").as_bytes())).count();
    assert!(fp < 40);

    // TTL Jitter rải đều thời điểm hết hạn quanh mốc 1000ms + [0..=200ms]
    let ttls: HashSet<u64> = (0..24u32)
        .map(|i| 1_000 + (splitmix64(fnv1a(format!("item:{i}").as_bytes())) % 201))
        .collect();
    assert!(ttls.len() > 10);
    println!("Thi nghiem 3 OK: Bloom {} bits (k={}), FP={}/1000, {} moc TTL phan tan.", bf.m, bf.k, fp, ttls.len());
}
```

### Thí nghiệm 4: Chống Đàn bò giẫm đạp (*Single-Flight*) với dọn dẹp RAII `Drop`

Thí nghiệm này dựng một bộ phối hợp `SingleFlight` tối giản, dùng `mpsc` và bộ đếm chờ `waiters` để chứng minh tất định (không `sleep`) rằng khi 6 luồng cùng lao vào một khóa lạnh cùng lúc, chỉ đúng **1 luồng** gọi tới nguồn dữ liệu và 5 luồng còn lại nhận kết quả gộp sau khi khóa nạp được giải phóng.

```rust
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};

#[derive(Default)]
struct Flight { lock: Mutex<()>, waiters: AtomicUsize }

struct MiniSingleFlight {
    store: Mutex<HashMap<String, u64>>,
    flights: Mutex<HashMap<String, Arc<Flight>>>,
}

impl MiniSingleFlight {
    fn new() -> Self { Self { store: Mutex::new(HashMap::new()), flights: Mutex::new(HashMap::new()) } }
    fn waiters_of(&self, k: &str) -> usize {
        self.flights.lock().unwrap().get(k).map(|f| f.waiters.load(Ordering::Acquire)).unwrap_or(0)
    }
    fn get_or_load(&self, key: &str, loader: impl FnOnce() -> u64) -> (u64, bool) {
        if let Some(&v) = self.store.lock().unwrap().get(key) { return (v, false); }
        let flight = Arc::clone(self.flights.lock().unwrap().entry(key.to_string()).or_default());
        flight.waiters.fetch_add(1, Ordering::AcqRel);
        let _guard = flight.lock.lock().unwrap();
        if let Some(&v) = self.store.lock().unwrap().get(key) { return (v, false); }
        let val = loader();
        self.store.lock().unwrap().insert(key.to_string(), val);
        let mut map = self.flights.lock().unwrap();
        if map.get(key).is_some_and(|cur| Arc::ptr_eq(cur, &flight)) { map.remove(key); }
        (val, true)
    }
}

fn main() {
    let cache = Arc::new(MiniSingleFlight::new());
    let db_calls = Arc::new(AtomicUsize::new(0));
    let (entered_tx, entered_rx) = mpsc::channel();
    let (go_tx, go_rx) = mpsc::channel();
    let go_rx = Arc::new(Mutex::new(go_rx));

    std::thread::scope(|s| {
        let c0 = Arc::clone(&cache);
        let d0 = Arc::clone(&db_calls);
        let gr = Arc::clone(&go_rx);
        s.spawn(move || {
            let (v, leader) = c0.get_or_load("hot:sku", || {
                d0.fetch_add(1, Ordering::SeqCst);
                entered_tx.send(()).unwrap();
                gr.lock().unwrap().recv().unwrap();
                42
            });
            assert_eq!((v, leader), (42, true));
        });
        entered_rx.recv().unwrap();
        for _ in 0..5 {
            let ci = Arc::clone(&cache);
            let di = Arc::clone(&db_calls);
            s.spawn(move || {
                let (v, leader) = ci.get_or_load("hot:sku", || { di.fetch_add(1, Ordering::SeqCst); 99 });
                assert_eq!((v, leader), (42, false));
            });
        }
        while cache.waiters_of("hot:sku") < 6 { std::thread::yield_now(); }
        go_tx.send(()).unwrap();
    });
    assert_eq!(db_calls.load(Ordering::SeqCst), 1);
    println!("Thi nghiem 4 OK: 6 luong dong thoi -> dung 1 lan cham DB.");
}
```

### Thí nghiệm 5: Hàng đợi Tin cậy với Lease Timeout, Back-Pressure & Dead-Letter Queue

Thí nghiệm cuối cùng minh họa trọn vẹn vòng đời thông điệp trên một đồng hồ ảo `now_ms`: kiểm tra trần dung lượng tính cả phần `in_flight`, thu hồi tự động khi Worker treo quá hạn thuê bao (`now_ms >= visible_at`), và cách ly thông điệp độc sang hàng thư chết DLQ sau `2` lần thất bại.

```rust
use std::collections::{HashMap, VecDeque};

#[derive(Clone, Debug, PartialEq, Eq)]
struct Msg { id: u64, body: &'static str, attempts: u32, visible_at: u64 }

struct MiniQueue {
    cap: usize,
    max_attempts: u32,
    lease_ms: u64,
    next_id: u64,
    ready: VecDeque<Msg>,
    in_flight: HashMap<u64, Msg>,
    dlq: Vec<Msg>,
}

impl MiniQueue {
    fn new(cap: usize, max_attempts: u32, lease_ms: u64) -> Self {
        Self { cap, max_attempts, lease_ms, next_id: 1, ready: VecDeque::new(), in_flight: HashMap::new(), dlq: Vec::new() }
    }
    fn reclaim(&mut self, now: u64) {
        let mut expired: Vec<u64> = self.in_flight.iter().filter(|(_, m)| now >= m.visible_at).map(|(&id, _)| id).collect();
        expired.sort_unstable();
        for id in expired {
            let m = self.in_flight.remove(&id).unwrap();
            if m.attempts >= self.max_attempts { self.dlq.push(m); } else { self.ready.push_back(m); }
        }
    }
    fn publish(&mut self, body: &'static str, now: u64) -> Result<u64, &'static str> {
        self.reclaim(now);
        if self.ready.len() + self.in_flight.len() >= self.cap { return Err("QueueFull"); }
        let id = self.next_id; self.next_id += 1;
        self.ready.push_back(Msg { id, body, attempts: 0, visible_at: now });
        Ok(id)
    }
    fn poll(&mut self, now: u64) -> Option<Msg> {
        self.reclaim(now);
        let mut m = self.ready.pop_front()?;
        m.attempts += 1;
        m.visible_at = now + self.lease_ms;
        self.in_flight.insert(m.id, m.clone());
        Some(m)
    }
    fn nack(&mut self, id: u64, now: u64) {
        self.reclaim(now);
        if let Some(m) = self.in_flight.remove(&id) {
            if m.attempts >= self.max_attempts { self.dlq.push(m); } else { self.ready.push_back(m); }
        }
    }
}

fn main() {
    let mut q = MiniQueue::new(1, 2, 100);
    let id = q.publish("don_hang_loi", 0).unwrap();
    let m1 = q.poll(0).unwrap();
    assert_eq!(m1.attempts, 1);
    assert_eq!(q.publish("don_hang_moi", 10), Err("QueueFull")); // In-flight vẫn giữ chỗ capacity=1!

    // Worker 1 treo quá 100ms -> lease hết hạn ở t=100, Worker 2 rút lại với attempts=2
    let m2 = q.poll(100).unwrap();
    assert_eq!((m2.id, m2.attempts), (id, 2));
    // Lần 2 tiếp tục lỗi -> đưa sang DLQ và nhường lại capacity cho đơn hàng mới
    q.nack(id, 110);
    assert_eq!(q.dlq.len(), 1);
    assert!(q.publish("don_hang_sach", 110).is_ok());
    println!("Thi nghiem 5 OK: Lease timeout + Back-pressure + DLQ van hanh chuan xac.");
}
```

> **Mã nguồn chuẩn thực hành đầy đủ ([`code/ch52/src/main.rs`](./code/ch52/src/main.rs))**: Hiện thực hóa trọn vẹn hệ thống bốn mô-đun `clock`, `resp_codec`, `cache` và `queue` bằng **100% Rust 2024 thuần `std` (`#![forbid(unsafe_code)]`, `0` `#[allow(dead_code)]`, `0` cảnh báo biên dịch, chạy tức thời không `thread::sleep`)** kèm **27 unit tests** kiểm chứng toàn bộ bất biến kiến trúc.

---

### Giải phẫu Kiến trúc Crate `ch52` & các Bất biến Thiết kế

Toàn bộ mã nguồn [`code/ch52/src/main.rs`](./code/ch52/src/main.rs) được tổ chức thành bốn mô-đun tách biệt ranh giới trách nhiệm rõ ràng:

1. **Mô-đun `clock` (`Clock`, `VirtualClock`, `MonotonicClock`)**:
   - Đóng vai trò giao ước thời gian `Send + Sync` duy nhất cho cả tầng Cache và tầng Queue. `VirtualClock` dùng `AtomicU64` cho phép `advance()` và `set()` trong mọi phép thử đa luồng ở độ chính xác từng mili-giây mà không cần ngủ tiến trình (`active_purge_expired_sweeps_stale_entries_and_monotonic_clock_is_monotonic`).
2. **Mô-đun `resp_codec` (`RespValue`, `RespError`, `encode`, `encode_pipeline`, `decode_one`, `decode_pipeline`)**:
   - Hỗ trợ đầy đủ cả năm kiểu khung chuẩn của RESP2 (`SimpleString`, `Error`, `Integer`, `BulkString` kèm `None`, `Array` kèm `None`) trong phép kiểm tra vòng lặp `resp2_roundtrip_all_frame_types_and_null_variants`.
   - Giải mã liên tiếp nhiều lệnh trong một bộ đệm TCP qua `decode_pipeline` (`resp2_pipeline_decodes_multiple_frames_and_tracks_offsets`), đồng thời chặn đứng gói tin bị cắt cụt (`Incomplete`), sai tiền tố (`InvalidPrefix`), sai CRLF (`MissingCrlf`), tải trọng vượt trần `MAX_BULK_LEN` (`LengthLimitExceeded`) và mảng lồng sâu quá `MAX_RESP_DEPTH` (`NestingTooDeep`) trong `resp2_rejects_malformed_truncated_and_excessively_nested_frames`.
3. **Mô-đun `cache` (`TtlPolicy`, `BloomFilter`, `ArenaLruStore`, `BackingStore`, `InMemoryBackingStore`, `SafeCacheEngine`, `CacheConfig`, `CacheMetrics`)**:
   - `ArenaLruStore` cài đặt bảng băm cộng danh sách liên kết đôi chỉ số mảng đạt $O(1)$ không `unsafe`, bảo đảm đào thải đúng mục ít dùng nhất và tái sử dụng lại ô trống không phình bộ nhớ (`arena_lru_evicts_least_recently_used_and_updates_recency_on_get`, `arena_lru_recycles_freed_slots_without_growth_or_corruption`).
   - `TtlPolicy` từ chối cấu hình `0` và trộn bit bằng `splitmix64` + `fnv1a_64` để phân tán thời điểm hết hạn chống Cache Avalanche (`ttl_policy_rejects_zero_and_jitter_spreads_keys_deterministically`).
   - `BloomFilter` kiểm chứng biên tham số hợp lệ (`(0.0, 1.0)`, từ chối `0.0`, `1.0`, `NaN` và ngưỡng `MAX_BLOOM_BITS`), bảo đảm `0%` âm tính giả và dương tính giả thấp (`bloom_filter_has_zero_false_negatives_and_low_false_positives`, `bloom_filter_rejects_invalid_parameters`).
   - `SafeCacheEngine` tích hợp cả ba lá chắn và ba mô thức đồng bộ hóa: Cache-Aside hết hạn đúng ranh giới mili-giây (`cache_aside_hits_after_miss_and_expires_at_exact_ttl_boundary`), Negative Sentinel (`negative_cache_sentinel_absorbs_repeated_missing_key_lookups`), Single-Flight gộp nhiều luồng theo sau với dọn dẹp RAII `FlightLeaderGuard` ngay cả khi lỗi (`single_flight_coalesces_concurrent_followers_deterministically_without_sleep`, `single_flight_cleans_up_inflight_entry_on_loader_error_allowing_retry`), Write-Through kiên cố (`write_through_persists_to_store_before_cache_and_aborts_on_store_failure`), Write-Behind gộp khóa nóng và phục hồi không ghi đè bản ghi mới (`write_behind_coalesces_hot_writes_and_recovers_on_transient_flush_error`, `write_behind_recovery_does_not_clobber_newer_ram_mutation`), cùng phép hủy hiệu lực `invalidate` (`cache_invalidation_removes_entry_and_forces_reload_from_store`).
4. **Mô-đun `queue` (`ReliableMessageQueue`, `QueueConfig`, `MessageEnvelope`, `DeadLetterRecord`, `PublishReceipt`, `DeliveryStatus`, `QueueMetrics`)**:
   - Chặn cấu hình biên bằng `0` (`queue_config_rejects_zero_bounds`), bảo vệ bất biến `ready + in_flight <= capacity` và không làm nhiễm bẩn cửa sổ khử trùng lặp khi bị từ chối `QueueFull` (`queue_enforces_backpressure_and_does_not_poison_idempotency_key_on_full`, `queue_deduplicates_retries_within_bounded_window_and_evicts_old_keys`).
   - Kiểm chứng chu trình `ack` (`queue_ack_removes_inflight_and_frees_capacity_for_new_messages`), `nack` tới `max_attempts` chuyển sang DLQ (`queue_nack_retries_up_to_max_attempts_then_moves_to_dead_letter_queue`), thu hồi tất định lease quá hạn (`queue_visibility_timeout_reclaims_expired_leases_deterministically`), từ chối Worker xác sống đến trễ (`zombie_worker_ack_fails_after_lease_expired_and_reclaimed`), phát lại từ DLQ (`dead_letter_replay_requeues_message_with_reset_attempts`), và bài kiểm thử căng thẳng đa luồng cô lập cho Unix (`unix_concurrent_cache_and_queue_stress_preserves_invariants` với `#[cfg(all(test, unix))]`).

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Khi lập trình tầng bộ đệm và hàng đợi đa luồng bằng Rust 2024, năm mã lỗi `rustc` dưới đây xuất hiện thường xuyên nhất — mỗi lỗi đều phản ánh một vi phạm cụ thể về quyền sở hữu, vòng đời mượn hoặc an toàn luồng:

| Mã lỗi `rustc` | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **E0277** | `` `dyn NonSyncStore` cannot be shared between threads safely`` | Truyền `Arc<dyn Trait>` vào `std::thread::spawn` để chia sẻ giữa các worker nhưng `trait` thiếu siêu ràng buộc `Send + Sync`. | Khai báo rõ ràng: `pub trait BackingStore<K, V>: Send + Sync`. |
| **E0502** | `cannot borrow '*store' as mutable because it is also borrowed as immutable` | Vừa duyệt bảng băm bằng `.iter()` (mượn bất biến) vừa gọi `store.remove(k)` (mượn khả biến) để dọn các khóa hết hạn TTL. | Thu thập danh sách khóa hết hạn vào `Vec<K>` trước, kết thúc vòng lặp `.iter()`, rồi mới lặp qua `Vec` để xóa. |
| **E0382** | ``the type `Arc` does not implement `Copy``` (`value borrowed here after move`) | Di chuyển trực tiếp `Arc<Queue>` vào closure của `std::thread::spawn` mà quên nhân bản tay cầm, rồi tiếp tục gọi `.len()` ở luồng ngoài. | Tạo tay cầm mới trước khi `spawn`: `let q_worker = Arc::clone(&queue);`. |
| **E0596** | ``cannot borrow data in an `Arc` as mutable`` | Gọi phương thức nhận `&mut self` (như `push(&mut self)`) trực tiếp qua con trỏ chia sẻ bất biến `Arc<NaiveQueue>`. | Dùng khả biến nội tại an toàn luồng (`Mutex<VecDeque<T>>`) bên trong struct để phương thức công khai chỉ cần nhận `&self`. |
| **E0499** | ``cannot borrow `nodes[_]` as mutable more than once at a time`` | Giữ tham chiếu `cur = nodes[idx].as_mut()` trong khi lại tiếp tục gọi `nodes[p].as_mut()` để cập nhật nút liền kề trong danh sách Arena. | Tách bước đọc bất biến chỉ số `(prev, next)` thành biến cục bộ trước, rồi sửa từng nút `nodes[p]` và `nodes[idx]` ở các lệnh rời nhau. |

### Chẩn đoán Thực tế từ `rustc --edition 2024` Cho 5 Lỗi Kinh điển

Đoạn mã dưới đây (đặt trong khối ```` ```rust,ignore ```` vì cố tình chứa các lỗi để minh họa) tái tạo chính xác cả năm lỗi trên trong bối cảnh cài đặt tầng đệm và hàng đợi của Chương 52:

```rust,ignore
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

pub fn purge_broken(store: &mut HashMap<String, u64>, now_ms: u64) {
    for (k, &exp) in store.iter() {
        if now_ms >= exp {
            store.remove(k);
        }
    }
}

pub fn spawn_two_workers(queue: Arc<VecDeque<String>>) {
    let _h1 = std::thread::spawn(move || {
        let _ = queue.len();
    });
    println!("len = {}", queue.len());
}

pub trait NonSyncStore {
    fn load(&self, key: &str) -> Option<String>;
}

pub fn spawn_store_worker(store: Arc<dyn NonSyncStore>) {
    let _ = std::thread::spawn(move || {
        let _ = store.load("user:1");
    });
}

pub struct NaiveQueue {
    items: VecDeque<String>,
}

impl NaiveQueue {
    pub fn push(&mut self, msg: String) {
        self.items.push_back(msg);
    }
}

pub fn enqueue_shared(q: Arc<NaiveQueue>) {
    q.push("order:1".to_string());
}

pub struct Node {
    pub prev: Option<usize>,
    pub next: Option<usize>,
}

pub fn unlink_broken(nodes: &mut [Option<Node>], idx: usize) {
    let cur = nodes[idx].as_mut().unwrap();
    if let Some(p) = cur.prev {
        nodes[p].as_mut().unwrap().next = cur.next;
    }
    cur.prev = None;
}
```

Khi chạy `rustc --edition 2024 --crate-type lib` trên tệp mã nguồn đó, trình biên dịch xuất ra nguyên văn thông báo chẩn đoán sau:

```text
error[E0277]: `dyn NonSyncStore` cannot be shared between threads safely
   --> /tmp/ch52_diag.rs:24:32
    |
 24 |       let _ = std::thread::spawn(move || {
    |  _____________------------------_^
    | |             |
    | |             required by a bound introduced by this call
 25 | |         let _ = store.load("user:1");
 26 | |     });
    | |_____^ `dyn NonSyncStore` cannot be shared between threads safely
    |
    = help: the trait `Sync` is not implemented for `dyn NonSyncStore`
    = note: required for `Arc<dyn NonSyncStore>` to implement `Send`
note: required because `store` is used within this closure
   --> /tmp/ch52_diag.rs:25:17
    |
 25 |         let _ = store.load("user:1");
    |                 ^^^^^
note: required by a bound in `spawn`
   --> /usr/local/Cellar/rust/1.100.1/lib/rustlib/src/rust/library/std/src/thread/functions.rs:128:8
    |
125 | pub fn spawn<F, T>(f: F) -> JoinHandle<T>
...
128 |     F: Send + 'static,
    |        ^^^^ required by this bound in `spawn`

error[E0277]: `dyn NonSyncStore` cannot be sent between threads safely
   --> /tmp/ch52_diag.rs:24:32
    |
 24 |       let _ = std::thread::spawn(move || {
    |  _____________------------------_^
    | |             |
    | |             required by a bound introduced by this call
 25 | |         let _ = store.load("user:1");
 26 | |     });
    | |_____^ `dyn NonSyncStore` cannot be sent between threads safely
    |
    = help: the trait `Send` is not implemented for `dyn NonSyncStore`
    = note: required for `Arc<dyn NonSyncStore>` to implement `Send`
note: required because `store` is used within this closure
   --> /tmp/ch52_diag.rs:25:17
    |
 25 |         let _ = store.load("user:1");
    |                 ^^^^^
note: required by a bound in `spawn`
   --> /usr/local/Cellar/rust/1.100.1/lib/rustlib/src/rust/library/std/src/thread/functions.rs:128:8
    |
125 | pub fn spawn<F, T>(f: F) -> JoinHandle<T>
...
128 |     F: Send + 'static,
    |        ^^^^ required by this bound in `spawn`

error[E0502]: cannot borrow `*store` as mutable because it is also borrowed as immutable
 --> /tmp/ch52_diag.rs:7:13
  |
5 |       for (k, &exp) in store.iter() {
  |       -                ------------
  |       |                |
  |       |                immutable borrow occurs here
  |  _____|                immutable borrow later used here
  | |
6 | |         if now_ms >= exp {
7 | |             store.remove(k);
  | |             ^^^^^^^^^^^^^^^ mutable borrow occurs here
8 | |         }
9 | |     }
  | |_____- this for loop borrows `*store` immutably, preventing mutation within its body
  |
  = help: consider using an index-based loop instead, or collecting modifications into a separate collection

error[E0382]: the type `Arc` does not implement `Copy`
    --> /tmp/ch52_diag.rs:16:26
     |
  12 | pub fn spawn_two_workers(queue: Arc<VecDeque<String>>) {
     |                          ----- this move could be avoided by cloning the original `Arc`, which is inexpensive
  13 |     let _h1 = std::thread::spawn(move || {
     |                                  ------- value moved into closure here
  14 |         let _ = queue.len();
     |                 ----- variable moved due to use in closure
  15 |     });
  16 |     println!("len = {}", queue.len());
     |                          ^^^^^ value borrowed here after move
     |
     = note: consider using `Arc::clone`
     = note: borrow occurs due to deref coercion to `VecDeque<String>`
note: deref defined here
    --> /usr/local/Cellar/rust/1.100.1/lib/rustlib/src/rust/library/alloc/src/sync.rs:2566:5
     |
2566 |     type Target = T;
     |     ^^^^^^^^^^^
help: consider cloning the value before moving it into the closure
     |
  13 ~     let value = queue.clone();
  14 ~     let _h1 = std::thread::spawn(move || {
  15 ~         let _ = value.len();
     |

error[E0596]: cannot borrow data in an `Arc` as mutable
  --> /tmp/ch52_diag.rs:40:5
   |
40 |     q.push("order:1".to_string());
   |     ^ cannot borrow as mutable
   |
   = help: trait `DerefMut` is required to modify through a dereference, but it is not implemented for `Arc<NaiveQueue>`

error[E0499]: cannot borrow `nodes[_]` as mutable more than once at a time
  --> /tmp/ch52_diag.rs:51:9
   |
49 |     let cur = nodes[idx].as_mut().unwrap();
   |               ---------- first mutable borrow occurs here
50 |     if let Some(p) = cur.prev {
51 |         nodes[p].as_mut().unwrap().next = cur.next;
   |         ^^^^^^^^ second mutable borrow occurs here
52 |     }
53 |     cur.prev = None;
   |     --------------- first borrow later used here
   |
   = help: use `.split_at_mut(position)` to obtain two mutable non-overlapping sub-slices

error: aborting due to 6 previous errors

Some errors have detailed explanations: E0277, E0382, E0499, E0502, E0596.
For more information about an error, try `rustc --explain E0382`.
```

Phiên bản đã sửa trọn vẹn cả năm lỗi trên theo chuẩn Rust 2024 được `rustc --edition 2024` chấp nhận hoàn toàn không một cảnh báo:

```rust
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

pub fn purge_correct(store: &mut HashMap<String, u64>, now_ms: u64) {
    let expired: Vec<String> = store
        .iter()
        .filter(|&(_, &exp)| now_ms >= exp)
        .map(|(k, _)| k.clone())
        .collect();
    for k in expired {
        store.remove(&k);
    }
}

pub fn spawn_two_workers(queue: Arc<VecDeque<String>>) {
    let q_worker = Arc::clone(&queue);
    let handle = std::thread::spawn(move || q_worker.len());
    let _ = handle.join();
    let _ = queue.len();
}

pub trait SyncStore: Send + Sync {
    fn load(&self, key: &str) -> Option<String>;
}

pub fn spawn_store_worker(store: Arc<dyn SyncStore>) {
    let handle = std::thread::spawn(move || store.load("user:1"));
    let _ = handle.join();
}

pub struct SafeQueue {
    items: Mutex<VecDeque<String>>,
}

impl SafeQueue {
    pub fn push(&self, msg: String) {
        if let Ok(mut guard) = self.items.lock() {
            guard.push_back(msg);
        }
    }
}

pub fn enqueue_shared(q: Arc<SafeQueue>) {
    q.push("order:1".to_string());
}

pub struct Node {
    pub prev: Option<usize>,
    pub next: Option<usize>,
}

pub fn unlink_correct(nodes: &mut [Option<Node>], idx: usize) {
    let (prev, next) = match nodes[idx].as_ref() {
        Some(n) => (n.prev, n.next),
        None => return,
    };
    if let Some(p) = prev
        && let Some(p_node) = nodes[p].as_mut()
    {
        p_node.next = next;
    }
    if let Some(cur) = nodes[idx].as_mut() {
        cur.prev = None;
    }
}
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ

1. **Redis Đơn luồng, Giao thức RESP2 & Arena LRU $O(1)$**: Giữ vòng lặp lệnh trên một luồng tránh hoàn toàn tranh chấp khóa bảng băm và tận dụng L1/L2 Cache; giao thức RESP2 dùng độ dài tường minh kết hợp Pipelining để triệt tiêu phụ phí `RTT`, trong khi `ArenaLruStore` chỉ số mảng đạt đào thải LRU $O(1)$ với `#![forbid(unsafe_code)]`.
2. **Đánh đổi giữa ba Mô thức Bộ đệm**: `Cache-Aside` tiết kiệm RAM và xóa khóa (`invalidate`) khi ghi để tránh ghi đè ngược; `Write-Through` ghi đồng bộ xuống nguồn trước rồi mới cập nhật RAM để bảo đảm tươi mới; `Write-Behind` gộp nhiều lần ghi nóng thành một lô xả nền và phải bảo vệ chống ghi đè bản ghi mới hơn khi khôi phục lỗi I/O.
3. **Bộ ba Phòng vệ Tam Đại Hiểm họa**: Dùng `Single-Flight` (`FlightLeaderGuard` với `Arc::ptr_eq`) chặn Cache Stampede; phối hợp `BloomFilter` (băm kép Kirsch–Mitzenmacher, `0%` âm tính giả) và `NegativeSentinel` chặn Cache Penetration; và bổ sung Jitter tất định (`splitmix64`) vào `TtlPolicy` để triệt tiêu Cache Avalanche.
4. **Hàng đợi Tin cậy không rơi dữ liệu**: Áp đặt áp lực ngược cứng `ready + in_flight <= capacity`, giữ khóa lũy đẳng khỏi bị nhiễm bẩn khi từ chối `QueueFull`, thực thi giao nhận *At-Least-Once* bằng hợp đồng `visibility_timeout_ms` từ chối Worker xác sống, và tách riêng thông điệp độc sang `Dead-Letter Queue`.
5. **Kỷ luật Khóa & Thời gian Tất định**: Luôn nhả `MutexGuard` trước mọi lời gọi I/O chậm, duy trì thứ tự khóa một chiều (`entry.lock -> in_flight`), và trừu tượng hóa đồng hồ qua `trait Clock` để kiểm thử các mốc biên bằng `VirtualClock` ở `0 ms`.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Bộ đệm Hết hạn Trượt `SlidingTtlLruCache` trên nền `ArenaLruStore`)**:
   Hãy sử dụng `ArenaLruStore<K, V>`, `TtlPolicy`, `CacheError`, `StoreLookup`, `fnv1a_64` và `Arc<dyn Clock>` của crate `ch52` để xây dựng cấu trúc `pub struct SlidingTtlLruCache<K, V>`:
   - Cài đặt `new(capacity: usize, policy: TtlPolicy, clock: Arc<dyn Clock>) -> Result<Self, CacheError>`, `put(&mut self, key: K, value: V) -> Option<(K, V)>` (cập nhật bộ đếm `eviction_count` nếu có khóa bị đào thải), `get_and_refresh(&mut self, key: &K) -> Option<V>` (nếu còn hạn thì trả về `Some(v)` đồng thời gia hạn lại `expires_at_ms = now_ms + effective_ttl` để kéo dài tuổi thọ cho khóa đang nóng), `eviction_count(&self) -> u64`, và `len(&self) -> usize`.
   - Viết `#[test]` cùng `VirtualClock` chứng minh hai tính chất: (a) truy cập khóa ở thời điểm sát hạn sẽ gia hạn trượt vòng đời giúp khóa sống qua mốc hết hạn cũ, và (b) khi đầy dung lượng, khóa ít được đụng tới nhất bị đào thải và bộ đếm `eviction_count()` tăng đúng `1`.

2. **Bài tập 2 (Trung bình — Bảo vệ Đổi mật khẩu `VersionedSessionGuard` chống Cửa sổ Tấn công Invalidation)**:
   Giải quyết bài toán kinh điển của Phil Karlton về độ trễ hủy hiệu lực bộ đệm khi người dùng đổi mật khẩu: xây dựng cấu trúc `pub struct VersionedSessionGuard` bao bọc một `SafeCacheEngine<String, u64>` và `InMemoryBackingStore<String, u64>` của crate `ch52`.
   - Cài đặt `register_or_rotate_version(&self, user_id: u64, new_version: u64) -> Result<(), CacheError>` (dùng `write_through` để cập nhật đồng bộ xuống nguồn và RAM với khóa `"ver:{user_id}"`), `invalidate_local(&self, user_id: u64) -> Result<bool, CacheError>`, và `verify_token_version(&self, user_id: u64, presented_version: u64) -> Result<bool, CacheError>` (đọc phiên bản hiện hành qua `get_aside_from_store` và chỉ trả `Ok(true)` khi trùng khớp chính xác).
   - Viết `#[test]` kiểm chứng: khi mật khẩu đổi từ phiên bản `1` lên `2`, mọi mã phiên cũ mang `v = 1` đều bị từ chối tức thì; đồng thời phân tích rõ vì sao phương án nhúng phiên bản vào token kết hợp sổ thu hồi tập trung lại thu hẹp cửa sổ tấn công hơn so với chỉ phát lệnh xóa thụ động qua nhiều vùng địa lý.

3. **Bài tập 3 (Nâng cao — Cầu nối Outbox `OrderOutboxPipeline` phối hợp `SafeCacheEngine` và `ReliableMessageQueue`)**:
   Kết hợp cả hai trụ cột của Chương 52 thành một đường ống xử lý sự kiện đơn hàng bền vững `pub struct OrderOutboxPipeline`:
   - Cấu trúc nắm giữ `cache: Arc<SafeCacheEngine<String, String>>`, `store: Arc<InMemoryBackingStore<String, String>>`, và `queue: Arc<ReliableMessageQueue<String>>`.
   - Cài đặt `submit_order_event(&self, order_id: u64, status: &str, event_key: &str) -> Result<PublishReceipt, String>`: ghi `write_through` trạng thái đơn hàng (`"order:{order_id}"`) vào `cache` + `store`, sau đó đẩy sự kiện vào `queue.publish(event_key, format!("{order_id}:{status}"))`. Nếu hàng đợi đang đầy (`QueueFull`), trả về chuỗi lỗi rõ ràng nhưng **tuyệt đối không** làm mất khả năng thử lại của `event_key` đó về sau.
   - Cài đặt `process_one_worker_step(&self, succeed: bool) -> Result<Option<DeliveryStatus>, QueueError>`: rút một thông điệp qua `queue.poll()`, nếu `succeed` thì gọi `ack` và trả `Ok(Some(DeliveryStatus::Acknowledged))`, ngược lại gọi `nack` và trả kết quả `Requeued` hoặc `DeadLettered`.
   - Viết `#[test]` với `VirtualClock` kiểm chứng cả ba kịch bản: nộp trùng khóa trả `Deduplicated`, từ chối do `QueueFull` rồi thử lại thành công sau khi worker `ack`, và thông điệp lỗi rơi sang `dead_letter` rồi được `replay_dead_letter` xử lý hoàn tất.

---

### Gợi ý & Lời giải

<details>
<summary><b>Bài tập 1 — Gợi ý</b></summary>

Dùng `ArenaLruStore::new(capacity)?` để lưu giá trị. Trong `get_and_refresh`, gọi `self.store.get(key, now_ms)`: nếu nhận về `StoreLookup::Hit(val)`, tính hạn mới `now_ms + self.policy.effective_ttl_ms(fnv1a_64(key.as_ref()))` rồi gọi lại `self.store.insert(key.clone(), val.clone(), new_exp)` để cập nhật cả thứ tự MRU lẫn hạn TTL mới.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
use std::hash::Hash;
use std::sync::Arc;

/// Bộ đệm LRU hỗ trợ gia hạn trượt (Sliding TTL) xây dựng trực tiếp trên `ArenaLruStore`.
pub struct SlidingTtlLruCache<K, V> {
    store: cache::ArenaLruStore<K, V>,
    policy: cache::TtlPolicy,
    clock: Arc<dyn clock::Clock>,
    evictions: u64,
}

impl<K, V> SlidingTtlLruCache<K, V>
where
    K: Hash + Eq + Clone + AsRef<[u8]>,
    V: Clone,
{
    pub fn new(
        capacity: usize,
        policy: cache::TtlPolicy,
        clock: Arc<dyn clock::Clock>,
    ) -> Result<Self, cache::CacheError> {
        Ok(Self {
            store: cache::ArenaLruStore::new(capacity)?,
            policy,
            clock,
            evictions: 0,
        })
    }

    pub fn put(&mut self, key: K, value: V) -> Option<(K, V)> {
        let ttl = self.policy.effective_ttl_ms(cache::fnv1a_64(key.as_ref()));
        let exp = self.clock.now_ms().saturating_add(ttl);
        let evicted = self.store.insert(key, value, exp);
        if evicted.is_some() {
            self.evictions += 1;
        }
        evicted
    }

    pub fn get_and_refresh(&mut self, key: &K) -> Option<V> {
        let now = self.clock.now_ms();
        match self.store.get(key, now) {
            cache::StoreLookup::Hit(val) => {
                let ttl = self.policy.effective_ttl_ms(cache::fnv1a_64(key.as_ref()));
                let new_exp = now.saturating_add(ttl);
                let _ = self.store.insert(key.clone(), val.clone(), new_exp);
                Some(val)
            }
            cache::StoreLookup::Expired | cache::StoreLookup::Miss => None,
        }
    }

    pub fn eviction_count(&self) -> u64 {
        self.evictions
    }

    pub fn len(&self) -> usize {
        self.store.len()
    }
}

#[test]
fn sliding_ttl_extends_hot_key_and_evicts_lru_on_full() {
    let clk = Arc::new(clock::VirtualClock::new(1_000));
    let policy = cache::TtlPolicy::new(100, 0, 20).unwrap();
    let mut cache = SlidingTtlLruCache::new(2, policy, clk.clone()).unwrap();

    cache.put("a".to_string(), 10);
    cache.put("b".to_string(), 20);

    // Ở t=1080 (trước hạn 1100), đọc "a" -> gia hạn trượt tới 1080 + 100 = 1180
    clk.advance(80);
    assert_eq!(cache.get_and_refresh(&"a".to_string()), Some(10));

    // Ở t=1110: "b" đã quá hạn (1100), còn "a" vẫn sống nhờ gia hạn trượt!
    clk.advance(30);
    assert_eq!(cache.get_and_refresh(&"a".to_string()), Some(10));
    assert_eq!(cache.get_and_refresh(&"b".to_string()), None);

    // Nạp lại "b", sau đó chạm vào "a" để đẩy "a" lên đầu MRU và biến "b" thành LRU
    cache.put("b".to_string(), 21);
    assert_eq!(cache.get_and_refresh(&"a".to_string()), Some(10));
    let evicted = cache.put("c".to_string(), 30);
    assert_eq!(evicted.map(|(k, _)| k), Some("b".to_string()));
    assert_eq!(cache.eviction_count(), 1);
    assert_eq!(cache.len(), 2);
}
```

Cách thiết kế gia hạn trượt (*Sliding TTL*) đặc biệt phù hợp cho dữ liệu phiên đăng nhập đang hoạt động (*active user session*): người dùng còn tương tác thì phiên còn tự động gia hạn trên RAM, còn người dùng rời đi thì phiên tự bốc hơi sau đúng một chu kỳ nhàn rỗi. Nhờ tái sử dụng `ArenaLruStore` và `VirtualClock` của crate `ch52`, cả thao tác gia hạn lẫn kiểm tra ranh giới mili-giây đều đạt $O(1)$ và tất định hoàn toàn.
</details>

<details>
<summary><b>Bài tập 2 — Gợi ý</b></summary>

Tạo khóa dạng `format!("ver:{user_id}")`. Trong `register_or_rotate_version`, gọi `self.cache.write_through(self.store.as_ref(), key, new_version)` để cập nhật đồng thời cơ sở dữ liệu nguồn và bộ đệm RAM. Trong `verify_token_version`, dùng `self.cache.get_aside_from_store(&key, self.store.as_ref())?` rồi so sánh `res.value == Some(presented_version)`.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
use std::sync::Arc;

/// Bộ bảo vệ phiên theo số phiên bản mật khẩu để đóng cửa sổ tấn công khi đổi mật khẩu.
pub struct VersionedSessionGuard {
    cache: Arc<cache::SafeCacheEngine<String, u64>>,
    store: Arc<cache::InMemoryBackingStore<String, u64>>,
}

impl VersionedSessionGuard {
    pub fn new(
        cache: Arc<cache::SafeCacheEngine<String, u64>>,
        store: Arc<cache::InMemoryBackingStore<String, u64>>,
    ) -> Self {
        Self { cache, store }
    }

    fn key(user_id: u64) -> String {
        format!("ver:{user_id}")
    }

    pub fn register_or_rotate_version(
        &self,
        user_id: u64,
        new_version: u64,
    ) -> Result<(), cache::CacheError> {
        self.cache
            .write_through(self.store.as_ref(), Self::key(user_id), new_version)
    }

    pub fn invalidate_local(&self, user_id: u64) -> Result<bool, cache::CacheError> {
        self.cache.invalidate(&Self::key(user_id))
    }

    pub fn verify_token_version(
        &self,
        user_id: u64,
        presented_version: u64,
    ) -> Result<bool, cache::CacheError> {
        let res = self
            .cache
            .get_aside_from_store(&Self::key(user_id), self.store.as_ref())?;
        Ok(res.value == Some(presented_version))
    }
}

#[test]
fn password_rotation_invalidates_stale_tokens_immediately() {
    let clk = Arc::new(clock::VirtualClock::new(0));
    let policy = cache::TtlPolicy::new(60_000, 0, 5_000).unwrap();
    let cfg = cache::CacheConfig::new(64, policy, false, 64, 0.01, 4).unwrap();
    let engine = Arc::new(cache::SafeCacheEngine::new(cfg, clk).unwrap());
    let db = Arc::new(cache::InMemoryBackingStore::new());
    let guard = VersionedSessionGuard::new(engine.clone(), db.clone());

    guard.register_or_rotate_version(42, 1).unwrap();
    assert!(guard.verify_token_version(42, 1).unwrap());

    // Đổi mật khẩu lên phiên bản 2 -> token v=1 lập tức bị từ chối!
    guard.register_or_rotate_version(42, 2).unwrap();
    assert!(!guard.verify_token_version(42, 1).unwrap());
    assert!(guard.verify_token_version(42, 2).unwrap());

    // Mô phỏng một nút cache vùng khác nhận lệnh xóa cục bộ -> nạp lại đúng v=2 từ nguồn
    assert!(guard.invalidate_local(42).unwrap());
    assert!(guard.verify_token_version(42, 2).unwrap());
    assert!(!guard.verify_token_version(42, 1).unwrap());
}
```

**Phân tích đánh đổi kiến trúc (*Cache Invalidation*):** Trong một hệ thống rải khắp 10 khu vực địa lý, chỉ gửi lệnh xóa thụ động mà vẫn chấp nhận token không mang số phiên bản sẽ mở ra một cửa sổ tấn công kéo dài suốt `50–500 ms` trễ lan truyền. Bằng cách nhúng trực tiếp `password_version` vào token và kiểm tra đối chiếu với kho phiên bản hoặc danh sách thu hồi tập trung cho các sự kiện nhạy cảm (kèm TTL bộ đệm vùng cực ngắn), hệ thống giữ được tốc độ xác thực trên RAM cho phần lớn lưu lượng thường trong khi vẫn đóng kín kẽ hở an ninh ngay lập tức khi đổi mật khẩu.
</details>

<details>
<summary><b>Bài tập 3 — Gợi ý</b></summary>

Trong `submit_order_event`, gọi `self.cache.write_through(self.store.as_ref(), format!("order:{order_id}"), status.to_string())` trước, rồi gọi `self.queue.publish(event_key, format!("{order_id}:{status}"))`. Chuyển đổi mọi lỗi `CacheError` hoặc `QueueError` sang `String` bằng `.map_err(|e| e.to_string())?`. Trong `process_one_worker_step`, khớp nhánh `self.queue.poll()?`: nếu `Some(env)` và `succeed == true` thì `self.queue.ack(env.id)?` trả về `Ok(Some(queue::DeliveryStatus::Acknowledged))`; nếu `succeed == false` thì gọi `self.queue.nack(env.id, "lỗi xử lý worker")?` trả về `Ok(Some(status))`.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
use std::sync::Arc;

/// Đường ống Outbox kết hợp `SafeCacheEngine` (đồng bộ trạng thái đơn hàng)
/// và `ReliableMessageQueue` (giao nhận sự kiện tin cậy có DLQ).
pub struct OrderOutboxPipeline {
    cache: Arc<cache::SafeCacheEngine<String, String>>,
    store: Arc<cache::InMemoryBackingStore<String, String>>,
    queue: Arc<queue::ReliableMessageQueue<String>>,
}

impl OrderOutboxPipeline {
    pub fn new(
        cache: Arc<cache::SafeCacheEngine<String, String>>,
        store: Arc<cache::InMemoryBackingStore<String, String>>,
        queue: Arc<queue::ReliableMessageQueue<String>>,
    ) -> Self {
        Self { cache, store, queue }
    }

    pub fn submit_order_event(
        &self,
        order_id: u64,
        status: &str,
        event_key: &str,
    ) -> Result<queue::PublishReceipt, String> {
        let key = format!("order:{order_id}");
        self.cache
            .write_through(self.store.as_ref(), key, status.to_string())
            .map_err(|e| e.to_string())?;
        self.queue
            .publish(event_key, format!("{order_id}:{status}"))
            .map_err(|e| e.to_string())
    }

    pub fn process_one_worker_step(
        &self,
        succeed: bool,
    ) -> Result<Option<queue::DeliveryStatus>, queue::QueueError> {
        let Some(env) = self.queue.poll()? else {
            return Ok(None);
        };
        if succeed {
            self.queue.ack(env.id)?;
            Ok(Some(queue::DeliveryStatus::Acknowledged))
        } else {
            let status = self.queue.nack(env.id, "worker gặp lỗi hạ nguồn")?;
            Ok(Some(status))
        }
    }
}

#[test]
fn order_outbox_pipeline_handles_dedup_backpressure_and_dlq_replay() {
    let clk = Arc::new(clock::VirtualClock::new(0));
    let policy = cache::TtlPolicy::new(5_000, 0, 500).unwrap();
    let cache_cfg = cache::CacheConfig::new(32, policy, false, 32, 0.01, 4).unwrap();
    let engine = Arc::new(cache::SafeCacheEngine::new(cache_cfg, clk.clone()).unwrap());
    let store = Arc::new(cache::InMemoryBackingStore::new());
    let q_cfg = queue::QueueConfig::new(1, 2, 100, 16).unwrap();
    let q = Arc::new(queue::ReliableMessageQueue::new(q_cfg, clk).unwrap());

    let pipeline = OrderOutboxPipeline::new(engine.clone(), store.clone(), q.clone());

    // 1. Nộp thành công + khử trùng lặp cùng khóa
    assert!(matches!(
        pipeline.submit_order_event(101, "PAID", "evt-101"),
        Ok(queue::PublishReceipt::Enqueued { message_id: 1 })
    ));
    assert_eq!(
        pipeline.submit_order_event(101, "PAID", "evt-101"),
        Ok(queue::PublishReceipt::Deduplicated)
    );
    assert_eq!(store.read_raw(&"order:101".to_string()).as_deref(), Some("PAID"));

    // 2. Hàng đợi đầy (capacity=1) -> evt-102 bị từ chối nhưng không nhiễm bẩn dedup
    assert!(pipeline.submit_order_event(102, "PAID", "evt-102").is_err());

    // 3. Thất bại 2 lần trên đơn 101 -> vào DLQ và nhường chỗ cho evt-102 thử lại
    assert_eq!(
        pipeline.process_one_worker_step(false).unwrap(),
        Some(queue::DeliveryStatus::Requeued)
    );
    assert_eq!(
        pipeline.process_one_worker_step(false).unwrap(),
        Some(queue::DeliveryStatus::DeadLettered)
    );
    assert_eq!(q.dead_letter_len(), 1);

    // 4. Hàng đợi vơi chỗ -> evt-102 thử lại thành công và xử lý Ack
    assert!(matches!(
        pipeline.submit_order_event(102, "PAID", "evt-102"),
        Ok(queue::PublishReceipt::Enqueued { message_id: 2 })
    ));
    assert_eq!(
        pipeline.process_one_worker_step(true).unwrap(),
        Some(queue::DeliveryStatus::Acknowledged)
    );

    // 5. Phát lại bản ghi DLQ sau khi khắc phục -> xử lý hoàn tất
    q.replay_dead_letter(1).unwrap();
    assert_eq!(
        pipeline.process_one_worker_step(true).unwrap(),
        Some(queue::DeliveryStatus::Acknowledged)
    );
    assert_eq!(q.dead_letter_len(), 0);
}
```

Đường ống `OrderOutboxPipeline` hợp nhất trực tiếp hai lớp bảo vệ của chương: tầng `SafeCacheEngine` bảo đảm trạng thái đơn hàng `order:101` được lưu nhất quán và phục vụ đọc tức thì ở dưới `1 ms`, trong khi tầng `ReliableMessageQueue` hấp thụ biến động lưu lượng bằng áp lực ngược cứng, triệt tiêu trùng lặp khi mạng thử lại và cách ly an toàn mọi thông điệp lỗi sang Hàng đợi Thư chết để không chặn luồng các đơn hàng sạch khác.
</details>

---

## Tài liệu gốc & Đọc thêm

1. Diego Ongaro & John Ousterhout — *In Search of an Understandable Consensus Algorithm (Raft)* (USENIX ATC, 2014).
2. Seth Gilbert & Nancy Lynch — *Brewer's Conjecture and the Feasibility of Consistent, Available, Partition-Tolerant Web Services* (ACM SIGACT News, 2002 — Định lý CAP).
3. Luca Palmieri — *Zero To Production In Rust* (2022) & *Tokio Asynchronous Runtime Architecture* (<https://tokio.rs/tokio/tutorial>).
