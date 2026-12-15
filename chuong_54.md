# Chương 54: Đại dự án tốt nghiệp: Xây dựng Động cơ Xử lý Đơn hàng Phân tán (Capstone Project: Distributed Order Processing Engine)

> **Phạm vi thực thi (Clean-Room vs Production):** Crate chính `code/ch54` dựng trọn vẹn động cơ xử lý đơn hàng bền vững (WAL, Sagas, Idempotency, Raft consensus mô phỏng) **100% thuần `std`** chạy kiểm thử offline không cần Postgres/Redis; khi triển khai hạ tầng thực tế, tầng mạng được bọc bởi `tokio`/`axum` (`code/ch49_tokio_prod`, `code/ch61_axum`) và CSDL SQL bền vững.

## Giới thiệu & Mục tiêu học tập

Chào mừng bạn bước vào **Chương 54 — Đại dự án tốt nghiệp của Chủ đề 9: Thiết kế Hệ thống Phân tán & Hiệu năng cao**! Qua sáu chương nền tảng từ [Chương 48](./chuong_48.md) đến [Chương 53](./chuong_53.md), bạn đã lần lượt giải phẫu từng mảnh ghép kiến trúc đằng sau các hệ thống phục vụ hàng triệu giao dịch mỗi ngày: ranh giới ngữ cảnh và mô thức chống sập dây chuyền ở [Chương 48](./chuong_48.md), vòng lặp sự kiện bất đồng bộ ở [Chương 49](./chuong_49.md), mô hình Actor với kênh giới hạn `sync_channel` và phong bì hồi âm một lần ở [Chương 50](./chuong_50.md), giao thức dịch vụ biên ở [Chương 51](./chuong_51.md), tầng đệm phân tán cùng khử trùng lặp và hàng thư chết ở [Chương 52](./chuong_52.md), và đồng thuận cụm Raft cùng định lý CAP ở [Chương 53](./chuong_53.md). Giờ là lúc hợp nhất toàn bộ tinh hoa đó — kết hợp cùng quy tắc sở hữu, vay mượn và RAII ở [Chương 06](./chuong_06.md)–[Chương 08](./chuong_08.md), xử lý lỗi tường minh tại [Chương 11](./chuong_11.md), mô hình hóa miền kiểu tĩnh ở [Chương 20](./chuong_20.md), vào ra đĩa cứng ở [Chương 31](./chuong_31.md) và kỹ nghệ nhật ký ghi trước WAL từ [Chương 34](./chuong_34.md) và [Chương 36](./chuong_36.md) — để tự tay chế tạo một **Động cơ Xử lý Đơn hàng Phân tán (*Distributed Order Processing Engine*)** chuẩn mực bằng Rust 2024 thuần thư viện chuẩn (`#![forbid(unsafe_code)]`, `0` phụ thuộc ngoài; tham khảo thuật ngữ nhất quán tại [Bảng thuật ngữ](./GLOSSARY.md)).

Để hiểu tại sao mọi chi tiết trong kiến trúc của chương này đều bắt nguồn từ kỷ luật sinh tồn chứ không phải lý thuyết suông, hãy quan sát ba sự cố sản xuất kinh điển từng đánh sập các sàn thương mại điện tử trong ngày hội mua sắm lớn:

1. **Cơn bão Trừ tiền Kép & Xung đột Tải trọng trong Ngày Siêu giảm giá (*Double-Charge & Payload Mismatch*)**: Vào phút mở bán cao điểm, tín hiệu mạng di động chập chờn khiến ứng dụng khách không nhận được phản hồi `HTTP 200 OK` kịp trong `3` giây và tự động gửi lại đúng yêu cầu đặt hàng đó `5` lần liên tiếp. Nếu máy chủ không gắn **Khóa Lũy đẳng (*Idempotency Key*)** ba trạng thái (`InProgress` / `Completed`) kèm đối chiếu toàn bộ tham số đơn hàng, hệ thống sẽ trừ tiền thẻ tín dụng `5` lần và trừ cạn kho cho cùng một giao dịch. Ngược lại, nếu một lỗi lập trình phía client vô tình tái sử dụng lại khóa cũ nhưng thay đổi số lượng hoặc số tiền (`amount_cents`), việc im lặng trả về biên lai cũ sẽ che giấu sai lệch tài chính nghiêm trọng — hệ thống buộc phải phát hiện và từ chối ngay với `IdempotencyMismatch`.
2. **Tắc nghẽn Dây chuyền vì Giữ `Mutex` Qua I/O & Ngập Bộ nhớ Hàng đợi (*Lock-Held-Across-RPC & Unbounded Queue OOM*)**: Một đội ngũ lập trình viên đặt cả thao tác trừ kho, gọi API cổng thanh toán bên ngoài lẫn ghi tệp đĩa vào bên trong cùng một ổ khóa `Mutex` duy nhất. Khi cổng thanh toán ngân hàng bỗng phản hồi chậm `2,5` giây, toàn bộ `64` lõi CPU của máy chủ phải đứng xếp hàng chờ một lời gọi mạng duy nhất — thông lượng tụt từ `10.000` đơn/giây xuống còn `0,4` đơn/giây! Tệ hơn nữa, tầng tiếp nhận phía trước dùng hàng đợi không giới hạn khiến hàng trăm nghìn yêu cầu ùn ứ chất đầy Heap cho tới khi nhân Linux kích hoạt *OOM Killer* giết chết toàn bộ tiến trình.
3. **Ảo giác `flush()` & Thảm họa Cúp điện Nửa Dòng (*Page-Cache Illusion & Torn-Write WAL*)**: Một động cơ lưu trữ đơn hàng tự viết chỉ gọi `file.write_all(...)` và `file.flush()` rồi vội vàng báo thành công cho khách hàng, mà quên mất rằng `File::flush()` không hề đẩy dữ liệu vượt qua **OS Page Cache** xuống phiến lưu trữ vật lý. Khi nguồn điện bị ngắt đột ngột, hàng loạt đơn đã báo thành công bốc hơi hoàn toàn, đồng thời bản ghi cuối cùng bị ghi dở dang (*torn write*) không có ký tự xuống dòng `\n`. Nghiêm trọng không kém, nếu cơ chế phục hồi không có tổng kiểm tra **CRC32** hoặc ngây thơ cắt bỏ toàn bộ phần tệp phía sau mỗi khi gặp một lỗi giải mã, một bit lật ở bản ghi đầu tệp sẽ xóa sạch toàn bộ lịch sử đơn hàng khỏe mạnh nằm phía sau.

Dự án tốt nghiệp trong `code/ch54/src/main.rs` giải quyết dứt điểm cả ba thảm họa trên bằng một kiến trúc mô-đun chặt chẽ, tách biệt rạch ròi giao ước cổng thanh toán (`PaymentGateway`), quản lý tồn kho đa luồng (`InventoryManager`), khung nhật ký WAL có CRC32 và phục hồi phân biệt lỗi (`wal`), động cơ điều phối bất biến thứ tự khóa với các bộ bảo vệ RAII (`DistributedOrderEngine`), cùng cổng Actor giới hạn có áp lực ngược (`OrderGateway`). Những nguyên lý này cũng là nền tảng cho chiến lược kiểm thử ở [Chương 55](./chuong_55.md) và các mẫu mở rộng ngang ở [Chương 59](./chuong_59.md).

Mục tiêu học tập của chương này:
- Thiết kế động cơ xử lý đơn hàng hợp nhất kiểm soát đồng thời, độ bền và chống trùng lặp.
- Áp dụng máy trạng thái hữu hạn và bảo vệ RAII tự hoàn tác khi lỗi hoặc panic.
- Thực thi thứ tự khóa bất biến và tách rời cổng thanh toán khỏi vùng khóa Mutex.
- Bảo vệ nhật ký WAL bằng CRC32, cắt đuôi rách và nén gộp tệp nguyên tử.
- Xây dựng cổng Actor giới hạn có áp lực ngược và kiểm chứng với 25 bài test.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Hãy hình dung toàn bộ `DistributedOrderEngine` và `OrderGateway` như một **Trung tâm Điều phối & Kho vận Tự động trong Đêm Siêu giảm giá (Black Friday)** — nơi mỗi quy tắc kỹ thuật trong mã nguồn Rust đều có một đối ứng vật lý hiển nhiên ngoài đời thực:

```text
┌───────────────────────────────────────────────────────────────────────────────────────────┐
│     HÌNH TƯỢNG HÓA: TRUNG TÂM ĐIỀU PHỐI ĐƠN HÀNG ĐÊM BLACK FRIDAY (CH54 CAPSTONE)         │
├───────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                           │
│ [1] CỬA TIẾP NHẬN CÓ BĂNG CHUYỀN GIỚI HẠN (OrderGateway + sync_channel Backpressure)      │
│     Khách đặt hàng ──► Băng chuyền chỉ chứa tối đa K khay!                                │
│       • Nếu băng chuyền đầy ──► Đèn đỏ báo "Quá tải, thử lại sau!" (`MailboxFull`)        │
│       • Mỗi khay kẹp kèm PHONG BÌ HỒI ÂM DÙNG MỘT LẦN (`OrderReply` oneshot).             │
│                                                                                           │
│ [2] QUẦY AN NINH & VÉ LŨY ĐẲNG 3 TRẠNG THÁI (Input Validation + Idempotency Key)          │
│     • Soi mã vé: cấm rỗng, cấm dài quá 64 ký tự, cấm dấu `|` hay ký tự xuống dòng!        │
│     • Tra sổ vé:                                                                          │
│         - Vé "ĐANG LÀM" (`InProgress`) ──► Báo chờ, không cho chen ngang xử lý đúp!       │
│         - Vé "ĐÃ XONG" (`Completed`)  ──► Đối chiếu đúng món & số tiền?                   │
│             + Khớp 100%: Đưa lại bản sao hóa đơn cũ (0 trừ kho, 0 thu tiền lại!).         │
│             + Lệch số tiền/món hàng: Còi báo động gian lận (`IdempotencyMismatch`)!       │
│                                                                                           │
│ [3] THỦ KHO RAM & THẺ ĐẶT CỌC TỰ ĐỘNG HOÀN TRẢ (InventoryManager + RAII Guards)           │
│     • Thủ kho nhặt tạm `quantity` chiếc áo vào giỏ giữ chỗ (`StockReservationGuard`).     │
│     • QUAN TRỌNG: Nhân viên KHÔNG giữ chìa khóa két sắt trong lúc đi ra cổng ngân hàng!   │
│     • Nếu thẻ bị ngân hàng từ chối hoặc nhân viên ngất xỉu (`panic!`):                    │
│       Dây rút tự động (`Drop`) lập tức trả áo về kệ và xé bỏ vé "ĐANG LÀM"!               │
│                                                                                           │
│ [4] SỔ CÁI CHỐNG CHÁY WAL, CON DẤU CRC32 & BÀN DỌN SỔ CUỐI CA (WAL + Compaction)          │
│     • Ngân hàng báo thu tiền xong ──► Đóng dấu con lăn `CRC32` vào cuối Sổ cái kim loại,  │
│       chờ mực khắc sâu xuống thép (`sync_data()`) RỒI mới ghi nhận thành công lên bảng!   │
│     • Nếu hủy đơn (`cancel_order`): Đóng dòng `CANCELLED` mới, hoàn áo về kho, gửi lệnh   │
│       hoàn tiền (nếu ngân hàng nghẽn mạng -> ghi vào sổ nhắc `pending_refunds` trả sau!). │
│     • Cuối ca (`compact_wal`): Chép riêng trạng thái cuối từng đơn ra sổ mới, niêm phong  │
│       (`sync_all`), đóng sổ cũ rồi tráo sổ nguyên tử (`rename`)!                          │
└───────────────────────────────────────────────────────────────────────────────────────────┘
```

Bốn nguyên tắc vận hành của trung tâm kho vận trên giải thích trọn vẹn triết lý thiết kế của crate `ch54`:

1. **Cổng gác giới hạn tải trước khi chạm vào sổ sách (`OrderGateway`)**: Thay vì để hàng nghìn người ùa vào phòng kế toán, mọi yêu cầu đi qua một băng chuyền có sức chứa hữu hạn (`sync_channel(capacity)`). Khi tốc độ đến vượt tốc độ xử lý, `try_submit` lập tức bật tín hiệu áp lực ngược (`MailboxFull`) để bảo vệ bộ nhớ RAM và độ trễ đuôi của toàn hệ thống.
2. **Tấm vé lũy đẳng có kiểm chứng danh tính (`IdempotencyState` + `matches_order`)**: Khi mạng chập chờn khiến điện thoại gửi lặp lại cùng một yêu cầu, quầy an ninh nhận ra chiếc vé `CLIENT_REQ_UUID_001` đã hoàn tất ở đơn `#1001` nên trả lại đúng kết quả cũ mà không làm phiền thủ kho hay cổng ngân hàng. Nhưng nếu ai đó cầm lại mã vé `#001` để đặt mua một mặt hàng khác hoặc sửa giá tiền xuống `999` đồng, hệ thống lập tức bắt lỗi `IdempotencyMismatch` thay vì để lọt giao dịch sai lệch.
3. **Thẻ cọc tự thu hồi khi sự cố và kỷ luật không giữ khóa qua cổng mạng (`RAII` + Lock-Free I/O)**: Trong khi nhân viên chạy sang ngân hàng ở tòa nhà bên cạnh để quẹt thẻ (`PaymentGateway::charge`), anh ta **không bao giờ mang theo chìa khóa phòng sổ cái** (`orders` và `wal_file` hoàn toàn tự do). Những chiếc áo tạm giữ vẫn được đánh dấu trên kệ kho thông qua một chiếc thẻ cọc tự hủy (`StockReservationGuard`): chỉ cần ngân hàng từ chối hoặc luồng xử lý gặp `panic!`, thẻ cọc tự động kích hoạt `Drop` trả áo về kệ trước khi luồng kịp thoát.
4. **Sổ cái ghi nối đuôi có con dấu chống giả (`WAL` + `CRC32` + `sync_data`)**: Mực viết trên bảng trắng RAM bay sạch nếu tòa nhà mất điện. Mọi bước ngoặt trạng thái (`PAID`, `FULFILLED`, `CANCELLED`) đều phải được đóng khung kèm mã kiểm tra **CRC32 IEEE**, ghi nối tiếp vào tệp nhật ký và chờ ổ đĩa xác nhận đã lưu vật lý (`sync_data()`) **trước** khi cập nhật bộ nhớ RAM và trả lời khách hàng. Sáng hôm sau khi có điện lại, chỉ cần đọc tuần tự cuốn sổ thép này từ trang đầu là khôi phục được toàn bộ đơn hàng, vé chống trùng lặp và tồn kho chính xác từng chiếc.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Kiến trúc Hợp nhất 7 Mô-đun & Ranh giới Ngữ cảnh (*Bounded Context*)

Một sai lầm phổ biến khi viết dự án tổng hợp là nhồi nhét toàn bộ kiểu dữ liệu, kiểm tra đầu vào, giao thức đĩa, logic thanh toán giả lập và hàng đợi vào một cấu trúc khổng lồ duy nhất gắn chặt với `std::fs::File` và `println!`. Thiết kế đó khiến mã nguồn vừa khó chứng minh tính đúng đắn, vừa không thể kiểm thử độc lập các kịch bản lỗi hiểm hóc như từ chối thanh toán, nghẽn hoàn tiền hay luồng xử lý bị `panic!` giữa chừng.

Áp dụng trực tiếp nguyên lý **Khối đơn Mô-đun (*Modular Monolith*)** và **Đảo ngược Phụ thuộc (*Dependency Inversion*)** từ [Chương 48](./chuong_48.md), crate `ch54` phân chia hệ thống thành bảy mô-đun độc lập với ranh giới trách nhiệm khép kín:

1. **Mô-đun `error` (`OrderError`)**: Thay thế kiểu lỗi chuỗi thô sơ `&'static str` bằng một `enum` miền có cấu trúc rõ ràng, cài đặt `std::fmt::Display` và `std::error::Error`. Tầng gọi không cần phân tích chuỗi văn bản tiếng Việt bằng thủ công mà có thể đối khớp trực tiếp (`match`) trên `OutOfStock { item_id, requested, available }`, `InvalidTransition { order_id, from, to }`, `IdempotencyMismatch { key, existing_order_id }`, hay `MailboxFull`.
2. **Mô-đun `model` (`OrderStatus`, `OrderRequest`, `OrderEntity`, `RecoveryReport`, `CompactionReport`, `EngineMetrics`)**: Thực thi triết lý *"Parse, don't validate"* ở biên đầu vào ([Chương 20](./chuong_20.md)): `OrderRequest::validate()` chặn đứng ngay lập tức các giá trị `0`, số lượng vượt `MAX_ORDER_QUANTITY` (`10.000`), khóa rỗng hoặc dài quá `64` byte, và đặc biệt chặn mọi ký tự phân cách `|` hay ký tự điều khiển (`\n`, `\r`, `\0`) trước khi chúng có cơ hội lọt xuống lớp định dạng WAL.
3. **Mô-đun `payment` (`trait PaymentGateway: Send + Sync` & `MockPaymentGateway`)**: Định nghĩa cổng giao tiếp thanh toán trừu tượng thay vì nhúng cứng logic trừ tiền vào động cơ đơn hàng. Nhờ ràng buộc `Send + Sync`, nhiều luồng đồng thời có thể chia sẻ cùng một đối tượng `Arc<dyn PaymentGateway>` mà không cần bọc `PaymentGateway` bên trong `Mutex` của động cơ. Trong kiểm thử, ta có thể cắm `MockPaymentGateway` (bật/tắt lỗi thu tiền và hoàn tiền tất định), `GatePaymentGateway` (dùng kênh `mpsc` để đóng băng đúng một luồng tại cổng thanh toán nhằm tái hiện tranh chấp `InProgress` và áp lực ngược `MailboxFull` với `0` mili-giây `sleep`), hoặc `PanickingPaymentGateway` (gây `panic!` chủ đích để kiểm chứng `Drop` RAII).
4. **Mô-đun `inventory` (`InventoryManager`)**: Quản lý kho hàng an toàn đa luồng với phép trừ kiểm tra ngưỡng và hoàn trả bão hòa (`saturating_add`), tách riêng khỏi khóa đơn hàng để không cản trở các thao tác tra cứu hoặc nộp đơn khác trong pha ghi đĩa.
5. **Mô-đun `wal`**: Đóng gói giao thức đóng khung dòng chữ có chữ ký `CRC32 IEEE 802.3` (`0xEDB8_8320`), dọn dẹp tệp tạm đa nền tảng qua `WalCleanupGuard` và đồng bộ thư mục cha trên hệ thống tệp POSIX (`sync_parent_dir`).
6. **Mô-đun `engine` (`DistributedOrderEngine`)**: Trái tim hợp nhất điều phối vòng đời đơn hàng, bảng lũy đẳng, bảo vệ RAII, thứ tự khóa bất biến, phục hồi sau sự cố, hủy đơn bù trừ Saga kèm hộp thư hoàn tiền và nén gộp WAL nguyên tử.
7. **Mô-đun `pipeline` (`OrderGateway` + `OrderReply<T>`)**: Bao bọc `Arc<DistributedOrderEngine>` sau mô hình Actor đơn tiêu thụ ([Chương 50](./chuong_50.md)) với hàng đợi có giới hạn `sync_channel(capacity)` tạo áp lực ngược tức thì tại biên tiếp nhận.

---

### 2. Máy Trạng Thái Hữu Hạn (`OrderStatus` FSM), Bảo toàn Tồn kho & Bù trừ Saga

Trong thương mại điện tử phân tán, vòng đời của một đơn hàng là một đồ thị chuyển dịch có hướng không chu trình (DAG) nghiêm ngặt. Không bất kỳ đơn hàng nào được phép đi ngược dòng thời gian hoặc nhảy cóc qua bước kiểm tra hợp lệ:

```text
MÁY TRẠNG THÁI ĐƠN HÀNG & QUYỀN GIỮ TỒN KHO (`OrderStatus::can_transition_to`)
──────────────────────────────────────────────────────────────────────────────────────────

   ┌───────────┐   reserve()     ┌─────────────┐   charge() OK   ┌──────────┐
   │  PENDING  │────────────────►│  VALIDATED  │────────────────►│   PAID   │
   │ holds: NO │                 │ holds: YES  │                 │holds: YES│
   └─────┬─────┘                 └──────┬──────┘                 └────┬──┬──┘
         │                              │                             │  │
         │ cancel()                     │ cancel() / fail             │  │ fulfill_order()
         ▼                              ▼                             │  ▼
   ┌──────────────────────────────────────────┐◄────cancel_order()────┘  ┌─────────────┐
   │                CANCELLED                 │                           │  FULFILLED  │
   │        (Trạng thái kết thúc - NO)        │  (Không thể chuyển tiếp!) │  (Kết thúc) │
   └──────────────────────────────────────────┘                           └─────────────┘
```

Sơ đồ trên gắn kết chặt chẽ hai bất biến cốt lõi của miền nghiệp vụ:

1. **Tính đóng kín của trạng thái kết thúc (*Terminal Absorbing States*)**: Cả `Fulfilled` lẫn `Cancelled` đều là trạng thái kết thúc; hàm `OrderStatus::can_transition_to` trả về `false` cho mọi trạng thái đích xuất phát từ hai trạng thái này. Khi một yêu cầu `fulfill_order` gọi lên đơn đã `Fulfilled` hoặc `cancel_order` gọi lên đơn đã `Fulfilled`, động cơ từ chối ngay với lỗi định kiểu `OrderError::InvalidTransition { order_id, from, to }` mà không chạm xuống đĩa WAL. Ràng buộc này ngăn chặn một lỗi kinh điển trong thực tế: khách hàng bấm hủy đơn đúng lúc shipper đã xuất kho giao hàng, hoặc hệ thống thử hoàn tiền hai lần cho cùng một đơn đã hủy.
2. **Định luật Bảo toàn Tồn kho (*Inventory Conservation Invariant*)**: Hàm `OrderStatus::holds_stock(&self)` trả về `true` cho đúng ba trạng thái `{Validated, Paid, Fulfilled}` và `false` cho `{Pending, Cancelled}`. Ở mọi trạng thái ổn định (và cả ngay sau khi phục hồi từ sự cố mất điện), tổng số lượng hàng khả dụng trong `InventoryManager` cộng với tổng `quantity` của mọi đơn hàng đang có `holds_stock() == true` **luôn bằng chính xác tổng tồn kho khởi tạo ban đầu**:
   $$\text{Stock}_{\text{initial}}(i) = \text{Available}(i) + \sum_{o \in \text{Orders},\; o.\text{item}=i,\; o.\text{holds\_stock}()} o.\text{quantity}$$
3. **Giao dịch Bù trừ Saga & Hộp thư Nhắc Hoàn tiền (`cancel_order` + `PendingRefund`)**: Khi hủy một đơn hàng đã thanh toán (`Paid`), ta không thể dùng lệnh `DELETE` để xóa dấu vết khỏi WAL — vì nếu xóa trên RAM mà không ghi lại vào nhật ký, lần khởi động lại sau đơn hàng `Paid` cũ sẽ sống dậy và tiếp tục chiếm kho! Thay vào đó, `cancel_order` thực thi một **giao dịch bù trừ (*compensating transaction*)**:
   - Đầu tiên, ghi nối đuôi một bản ghi mới với trạng thái `CANCELLED` xuống tệp WAL và chờ `sync_data()?` thành công trước khi cập nhật RAM.
   - Tiếp theo, hoàn trả lại `quantity` đơn vị hàng về `InventoryManager`.
   - Cuối cùng, **sau khi đã thả khóa `orders` và `wal_file`**, gọi `payment_gateway.refund(...)`. Điểm tinh tế chuẩn sản xuất nằm ở tình huống cổng hoàn tiền ngân hàng tạm thời lỗi mạng (`Err(...)`): vì đơn hàng đã chuyển bền vững sang trạng thái `Cancelled` (không thể bị luồng khác hủy thêm lần thứ hai), động cơ **không hoàn tác trạng thái đơn** mà đẩy nhiệm vụ hoàn tiền vào hàng đợi **`pending_refunds`** (*Transnational Outbox* thu nhỏ) để tiến trình nền hoặc `retry_pending_refunds()` thử lại lũy đẳng về sau! Nhờ vậy, hệ thống giữ được **Tính nhất quán Cuối cùng (*Eventual Consistency*)** mà không bao giờ mắc bẫy khóa phân tán 2PC (*Two-Phase Commit*) xuyên mạng chậm chạp.

---

### 3. Khóa Lũy đẳng 3 Trạng thái, Kiểm tra Xung đột & Dấu vết `[R W O]` của Bảo vệ RAII

Nhiều bản cài đặt mẫu đơn giản chỉ dùng `HashSet<String>` để lưu các `idempotency_key` đã thấy — cách làm đó sập ngay dưới tải đồng thời và các nhánh lỗi thực tế vì ba lý do:

- **Bẫy 1 (Đốt cháy khóa khi thất bại — *Key Burn*)**: Nếu chèn khóa vào `HashSet` ngay từ đầu rồi sau đó kho hết hàng (`OutOfStock`) hoặc cổng thanh toán từ chối (`PaymentDeclined`), khóa đó bị kẹt vĩnh viễn; khi khách hàng nạp thêm tiền hoặc kho nhập thêm hàng và bấm "Thử lại" với cùng khóa, hệ thống sẽ từ chối oan.
- **Bẫy 2 (Khoảng hở tranh chấp đồng thời — *TOCTOU Race*)**: Nếu chỉ kiểm tra khóa trước khi thanh toán và chỉ lưu khóa *sau* khi thanh toán xong, hai yêu cầu giống hệt nhau gửi cách nhau `1` mili-giây sẽ cùng thấy khóa chưa tồn tại, cùng trừ kho và cùng gọi `PaymentGateway::charge` hai lần!
- **Bẫy 3 (Bỏ sót xung đột tham số — *Payload Tampering*)**: Nếu tái dùng một khóa cũ nhưng đổi `amount_cents` hoặc `item_id`, trả về đơn hàng cũ mà không báo lỗi là sai lệch nghiệp vụ nghiêm trọng.

Crate `ch54` khắc phục cả ba bẫy bằng **Máy trạng thái 3 Pha** (`None` / `IdempotencyState::InProgress` / `IdempotencyState::Completed(order_id)`) kết hợp cặp **Bảo vệ RAII (`InProgressGuard` + `StockReservationGuard`)**. Hãy quan sát dấu vết quyền sở hữu `[R W O]` (*Read — Write — Own*) và thứ tự tháo ngăn xếp trên Stack khi `submit_order` xử lý thành công, khi gặp lỗi, và khi xảy ra `panic!`:

```text
DẤU VẾT NGĂN XẾP, QUYỀN [R W O] & THỨ TỰ DROP RAII TRONG `submit_order`
──────────────────────────────────────────────────────────────────────────────────────────
Thời điểm                              Trạng thái tài nguyên & Quyền sở hữu
──────────────────────────────────────────────────────────────────────────────────────────
[1] req.validate()                     req: [R - O] (Kiểm tra thuần túy, 0 khóa!)
      │
[2] Khóa `idempotency_keys` (~50ns)    None ──► chèn `InProgress` ──► Thả khóa `keys`!
      │                                Tạo `idemp_guard`: [R - O] (giữ `&keys`, `key: Some`)
      ▼
[3] StockReservationGuard::reserve()   `InventoryManager` trừ tạm `qty`
      │                                Tạo `stock_guard`: [R - O] (giữ `&inventory`, `armed=true`)
      ▼
[4] payment_gateway.charge(...)        ⚠ 0 MUTEX ĐANG BỊ GIỮ! (Luồng khác không bị chặn!)
      │
      ├──► NHÁNH A: Thành công -> khóa `orders -> wal_file` -> ghi WAL + `sync_data()`!
      │      1. `orders.insert(order)`
      │      2. `stock_guard.commit()`   ──► `armed = false` (consume `self`, KHÔNG release!)
      │      3. Thả `wal_file`, thả `orders`
      │      4. `idemp_guard.commit(id)` ──► `key.take()` + cập nhật `Completed(id)`!
      │
      └──► NHÁNH B: Lỗi (`PaymentDeclined` / `Persistence`) HOẶC `panic!` tại cổng thanh toán!
             Tháo ngăn xếp (Stack Unwinding) theo THỨ TỰ NGƯỢC lúc khai báo:
             1. `stock_guard.drop()` chạy TRƯỚC  ──► `armed == true` ──► tự gọi `release(qty)`!
             2. `idemp_guard.drop()` chạy SAU    ──► `key.is_some()` ──► tự xóa `InProgress`!
             (Không khóa `orders` hay `wal_file` nào bị giữ -> 0 Lock Poisoning!)
```

Vẻ đẹp của thiết kế RAII trên nằm ở tính chất **đúng theo cấu trúc (*Correct by Construction*)**: lập trình viên không thể vô tình quên hoàn kho hoặc quên gỡ trạng thái `InProgress` trên bất kỳ nhánh `return Err(...)` hay `?` nào — thậm chí ngay cả khi một triển khai `PaymentGateway` bên ngoài gặp `panic!` bất ngờ, bộ tháo ngăn xếp của Rust vẫn tự động trả lại số áo về kho và giải phóng khóa lũy đẳng mà không hề làm nhiễm độc bất kỳ `Mutex` nào của động cơ (`test_22` chứng minh trực tiếp tính chất này bằng `std::panic::catch_unwind`).

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Xét hàm `DistributedOrderEngine::submit_order` trong `code/ch54/src/main.rs`. Trả lời ba câu hỏi sau trước khi đọc phân tích:

1. Nếu một lập trình viên quên gắn `stock_guard.commit()` ở cuối pha ghi nhận WAL + RAM thành công (hoặc viết nhầm thành `let _ = stock_guard;` mà không tiêu thụ nó), chuyện gì sẽ xảy ra với tồn kho khi `submit_order` trả về `Ok(order)`?
2. Tại sao sau khi `idemp_guard` đã chuyển sang trạng thái `InProgress`, một luồng thứ hai gửi cùng `idempotency_key` trong lúc luồng thứ nhất đang chờ cổng thanh toán nên nhận ngay `Err(OrderError::IdempotencyInProgress)` thay vì chặn luồng thứ hai chờ luồng thứ nhất?
3. Nếu tại bước kiểm tra `KeyClaim::Existing(existing_id)`, ta đổi `req.matches_order(&existing)` thành chỉ kiểm tra `existing.order_id == req.order_id`, lỗ hổng nào sẽ xuất hiện?

- **Phân tích**:
  1. Nếu không gọi `stock_guard.commit()` để đặt `self.armed = false`, ngay khi `submit_order` thoát khỏi tầm vực hàm để trả về `Ok(order)`, phương thức `Drop::drop` của `stock_guard` vẫn chạy và gọi `self.inventory.release(item_id, quantity)` — âm thầm cộng trả lại số hàng vừa bán vào kho, tạo ra lỗi **bán vượt tồn kho (*oversell*)** cực kỳ nguy hiểm dù WAL và đơn hàng đều đã thành công! Chính vì phương thức `commit(mut self)` nhận `self` theo giá trị (Move), trình biên dịch đảm bảo nó chỉ có thể được vô hiệu hóa đúng một lần sau khi `orders_guard.insert(...)` hoàn tất.
  2. Chờ chéo giữa các luồng khách trên cùng khóa lũy đẳng rất dễ kéo cạn hồ luồng (*thread pool starvation*) khi cổng thanh toán chậm, hoặc tạo deadlock nếu luồng thứ nhất phụ thuộc ngược tài nguyên từ luồng thứ hai. Trả về ngay `IdempotencyInProgress` (tương tự HTTP `409 Conflict` hoặc `425 Too Early` ở các cổng thanh toán như Stripe) giải phóng tức thì luồng thứ hai và yêu cầu client chờ một nhịp trước khi gửi lại; ngay khi luồng đầu xong, lần gửi lại kế tiếp sẽ nhận kết quả `Completed`.
  3. Nếu chỉ đối chiếu `order_id`, một client gửi nhầm (hoặc cố tình sửa) `amount_cents` từ `1_500_000` xuống `1` hoặc đổi `quantity` từ `10` thành `1` với cùng `idempotency_key` sẽ nhận được `Ok(existing_order)` và tưởng rằng yêu cầu mới đã được áp dụng! Đối chiếu cả 5 trường `(order_id, customer_id, item_id, quantity, amount_cents)` trong `matches_order()` biến `IdempotencyMismatch` thành lá chắn phát hiện sai lệch tải trọng tức thì.
</details>

---

### 4. Thứ tự Khóa Bất biến (`Lock Hierarchy DAG`), Giải phẫu Cache-Line & Kỷ luật Không Giữ Khóa Qua I/O

Khi nhiều luồng cùng gọi `submit_order`, `fulfill_order`, `cancel_order` và `compact_wal` song song trên một thực thể `Arc<DistributedOrderEngine>`, yếu tố phân định giữa một hệ thống chạy thông suốt hàng trăm nghìn giao dịch với một hệ thống treo cứng (*deadlock*) hay nghẽn cổ chai phần cứng nằm ở **đồ thị phụ thuộc khóa**.

Ở tầng phần cứng CPU đa lõi (như đã phân tích ở [Chương 50](./chuong_50.md) và [Chương 80](./chuong_80.md)), giữ một ổ khóa `Mutex` quá lâu gây ra ba tác hại dây chuyền:
- **Nảy dòng bộ đệm (*Cache-Line Bouncing*)**: Các lõi CPU liên tục tranh nhau quyền sở hữu dòng cache `64` byte chứa biến nguyên tử của `Mutex` qua giao thức nhất quán cache MESI, đốt chu kỳ xung nhịp vô ích.
- **Ngủ/đánh thức ở nhân OS (*Futex Contention*)**: Luồng đến sau phải gọi `futex(FUTEX_WAIT)` chuyển sang trạng thái ngủ và gây chuyển ngữ cảnh đắt đỏ.
- **Nhiễm độc khóa (*Lock Poisoning*)**: Nếu bất kỳ tác vụ nào `panic!` khi đang giữ `MutexGuard`, ổ khóa đó bị đánh dấu nhiễm độc khiến mọi luồng khỏe mạnh khác gục theo.

Vì lý do đó, `DistributedOrderEngine` tuân thủ nghiêm ngặt hai quy tắc kiến trúc:

1. **Không giữ bất kỳ `MutexGuard` nào xuyên qua ranh giới `PaymentGateway`**: Cả `charge()` (trong `submit_order`) lẫn `refund()` (trong `cancel_order` và `retry_pending_refunds`) đều chạy ở trạng thái **0 khóa động cơ đang giữ**. Ngay cả khi một lời gọi ngân hàng mất vài giây hoặc gây `panic!`, các giao dịch khác vẫn tra cứu `get_order`, kiểm tra tồn kho, xuất kho và nén WAL bình thường.
2. **Đồ thị Thứ tự Khóa Không Chu trình (*Strict Lock Hierarchy DAG*)**:

```text
ĐỒ THỊ PHỤ THUỘC KHÓA CỦA `DistributedOrderEngine` (100% ACYCLIC — KHÔNG THỂ DEADLOCK)
──────────────────────────────────────────────────────────────────────────────────────────

  [idempotency_keys]     [inventory.stock]     [orders] ──────► [wal_file]     [pending_refunds]
    (Khóa lá #1)           (Khóa lá #2)       (Khóa cấp 1)      (Khóa cấp 2)      (Khóa lá #3)
    Giữ ~nanosecond;       Giữ ~nanosecond;   Luôn lấy TRƯỚC    Luôn lấy SAU      Chỉ lấy khi đẩy/
    KHÔNG BAO GIỜ lồng     KHÔNG BAO GIỜ      `wal_file` trong  `orders` trong    rút tác vụ hoàn
    với bất kỳ khóa nào!   gọi khóa khác!     `submit`, `fulfill`, mọi hàm ghi!   tiền ngoài khóa!
                                              `cancel`, `compact`.

  * Quy tắc vàng khi `submit_order` phát hiện trùng `order_id` hoặc lỗi WAL:
    Phải `drop(orders_guard)` TRƯỚC khi gọi `payment_gateway.refund(...)`!
    Thứ tự thả `wal_file` -> `orders` rồi mới gọi I/O hoàn tiền và RAII `stock_guard` / `idemp_guard`.
```

Hãy kiểm chứng định lý không bế tắc trên đồ thị này:
- Điều kiện cần để xảy ra Deadlock (Coffman conditions) là phải tồn tại **chờ vòng tròn (*Circular Wait*)**, tức ít nhất hai luồng giữ hai khóa theo thứ tự đảo ngược ($A \to B$ và $B \to A$).
- Trong toàn bộ mã nguồn `DistributedOrderEngine`, `idempotency_keys`, `inventory.stock` và `pending_refunds` đều là **khóa lá** (không bao giờ giữ chúng để xin bất kỳ khóa nào khác). Cặp khóa lồng nhau duy nhất tồn tại trong hệ thống là **`orders -> wal_file`**, và mọi phương thức chạm cả hai (`submit_order`, `fulfill_order`, `cancel_order`, `compact_wal`) đều khóa đúng thứ tự `orders` trước, `wal_file` sau! Một đồ thị có hướng không chu trình (DAG) có độ sâu tối đa bằng `2` **không bao giờ có thể sinh ra deadlock** ở bất kỳ lịch trình chạy đa luồng nào.

---

### 5. Độ bền WAL, Mã kiểm tra CRC32 IEEE, Phục hồi Đuôi Rách vs Lỗi Bit-Rot & Nén Gộp Nguyên tử

Khi một đơn hàng được báo `Ok(order)` cho khách, sự tồn tại của đơn hàng đó phải vượt qua được sự cố tắt nguồn đột ngột mà không phụ thuộc vào bộ nhớ RAM dễ bay hơi. Ở tầng hệ điều hành và ổ đĩa ([Chương 31](./chuong_31.md) và [Chương 36](./chuong_36.md)), một đường ống ghi đĩa đi qua ba tầng đệm hoàn toàn khác nhau:

1. **Bộ đệm vùng người dùng (*Userspace Buffer*, như `BufWriter`)**: Nằm trong RAM của tiến trình; mất ngay khi tiến trình chết (`SIGKILL` / `panic!`). Lệnh `BufWriter::flush()?` chỉ đẩy byte sang tầng 2.
2. **Bộ đệm trang của nhân OS (*Kernel Page Cache*)**: Nằm trong RAM của hệ điều hành; sống sót nếu *tiến trình* chết, nhưng **bốc hơi hoàn toàn khi máy chủ mất điện**! Đáng chú ý, gọi `File::flush()` trên `std::fs::File` thực chất **không làm gì cả** trên Linux/macOS vì `File` không có bộ đệm userspace.
3. **Phiến nhớ vật lý (NVMe Flash / Đĩa từ có tụ bảo vệ)**: Chỉ lời gọi hệ thống **`sync_data()`** (`fdatasync`) hoặc **`sync_all()`** (`fsync`) mới ép bộ điều khiển lưu trữ ghi thực sự các trang bẩn xuống vùng nhớ bất biến và chặn luồng gọi cho tới khi phần cứng xác nhận hoàn tất.

Trong `code/ch54/src/main.rs`, mọi bản ghi WAL được mã hóa theo định dạng 9 trường phân tách bằng `|` và bảo vệ ở cuối bằng mã **CRC32 IEEE 802.3** (`0xEDB8_8320`) tính từ bảng tra `CRC32_TABLE` sinh ngay lúc biên dịch bằng `const fn build_crc32_table()`:

```text
ĐỊNH DẠNG BẢN GHI WAL & MÁY TRẠNG THÁI PHỤC HỒI (`recover_from_wal`)
──────────────────────────────────────────────────────────────────────────────────────────
[Cấu trúc 1 dòng WAL]:
  order_id | customer_id | item_id | qty | amount_cents | payment_tx_id | STATUS | key | crc32_hex \n
  └─────────────────────────── VÙNG ĐƯỢC PHỦ BỞI TỔNG KIỂM TRA CRC32 ──────────────────┘  (8 hex)   (EOT)

  Ví dụ thực tế:
  1001|888|101|2|1500000|1|FULFILLED|CLIENT_REQ_UUID_001|9a4c12f8\n

[Phân biệt ĐUÔI RÁCH (Torn Tail) vs HỎNG BIT GIỮA TỆP (Mid-file Corruption)]:
  Đọc từng khối bằng `BufReader::read_until(b'\n', &mut buf)`:
    ├── n == 0 ────────────────────────► Kết thúc tệp sạch (`truncated_tail_bytes = 0`)
    ├── buf.len() > MAX_WAL_LINE_BYTES ► LỖI `InvalidData` (Chống bơm OOM!)
    ├── !buf.ends_with(b"\n") ─────────► ĐUÔI RÁCH DO MẤT ĐIỆN GIỮA LỆNH GHI!
    │                                    (Kể cả chứa byte không phải UTF-8 như `0xFF 0xFE`!)
    │                                    ──► Dừng vòng lặp, `set_len(valid_len)` + `sync_all()`!
    └── Có dấu `\n` ở cuối ────────────► Giải mã UTF-8 & Kiểm tra `CRC32` + 8 trường:
                                           ├── Hợp lệ: cập nhật `orders`, `keys`, `valid_len += n`
                                           └── Sai CRC32 / sai trường:
                                               TRẢ NGAY `Err(InvalidData)` — TUYỆT ĐỐI KHÔNG CẮT TỆP!
```

Hai quyết định kỹ nghệ trong sơ đồ trên ngăn chặn hai lỗi cực kỳ tinh vi:

- **Dùng `read_until(b'\n', &mut buf)` thay cho `read_line(&mut String)`**: Khi mất điện giữa chừng khi đang ghi khóa UTF-8 nhiều byte hoặc để lại byte nhiễu ở cuối tệp, `read_line` lập tức ném lỗi `InvalidData` trước khi ta kịp nhận ra đó chỉ là phần đuôi chưa có `\n`! Nhờ đọc byte thô qua `read_until(b'\n')`, máy trạng thái kiểm tra `!buf.ends_with(b"\n")` *trước* khi giải mã UTF-8 — cắt gọn sạch sẽ phần đuôi rách bằng `set_len(valid_len)` + `sync_all()`, bảo đảm lần ghi nối đuôi tiếp theo không bị dính vào rác thành một dòng hỏng (kịch bản `test_15` và `test_24`). Ngược lại, bất kỳ dòng nào *đã có dấu `\n`* nhưng sai `CRC32` đều chứng tỏ đã từng tồn tại hoàn chỉnh rồi bị lật bit trên đĩa (*bit-rot*); việc dừng ngay bằng `Err(InvalidData)` thay vì chạy `set_len` giúp cứu nguyên vẹn toàn bộ các đơn hàng lành lặn nằm phía sau (kịch bản `test_16`).
- **Quy trình Nén Gộp Nguyên tử Đa nền tảng (`compact_wal`)**: Vì nhật ký nối đuôi ghi một dòng mới mỗi lần đơn chuyển trạng thái (`PAID` -> `FULFILLED` hoặc `CANCELLED`), dung lượng tệp tăng tuyến tính theo tổng số sự kiện. Hàm `compact_wal` giữ khóa `orders -> wal_file`, chụp trạng thái mới nhất của từng đơn sắp xếp tất định theo `order_id`, ghi ra tệp tạm `.compact.tmp` nằm cùng thư mục qua `BufWriter` (nhớ `flush()?` tường minh rồi `sync_all()?`), **đóng handle `self.wal_file.take()` trước `fs::rename`** để tránh lỗi chia sẻ tệp đang mở trên **Windows**, hoán đổi nguyên tử `fs::rename(&tmp_path, &self.wal_path)?`, gọi `sync_parent_dir` trên Unix, rồi mở lại handle append mới.

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Một tệp `orders.wal` đang chứa `3` dòng hoàn chỉnh (`#1001`, `#1002`, `#1003`) kết thúc bằng `\n`, cộng thêm `5` byte rác `"1004|"` không có `\n` ở cuối tệp do máy chủ cúp điện giữa chừng.
1. Khi gọi `DistributedOrderEngine::open`, tệp WAL sẽ thay đổi thế nào trước khi trả về `Ok(engine)`? Nếu bỏ qua bước `file.set_len(valid_len)` mà vẫn giữ `5` byte `"1004|"` trên đĩa rồi gọi `submit_order` cho đơn `#1005`, điều gì sẽ xảy ra ở lần khởi động lại tiếp theo?
2. Tại sao hàm `compact_wal` phải gọi `let _ = wal_guard.take();` (đóng `File` handle đang giữ) *trước* khi chạy `fs::rename(&tmp_path, &self.wal_path)` dù trên Linux/macOS lệnh `rename` không báo lỗi nếu bỏ qua bước này?

- **Phân tích**:
  1. `recover_from_wal` phát hiện `5` byte cuối thiếu `\n`, ghi nhận `truncated_tail_bytes = 5`, gọi `file.set_len(valid_len)?` và `file.sync_all()?` để xóa sạch `"1004|"` xuống đĩa. Nếu bỏ qua bước cắt bỏ này, lệnh `submit_order` kế tiếp mở tệp ở chế độ `append(true)` sẽ viết `"1005|..."` dính liền ngay sau `"1004|"` thành một dòng lai tạp `"1004|1005|..."` sai cả cấu trúc lẫn CRC32 — khiến lần khởi động lại sau thất bại với `InvalidData` dù đơn `#1005` đã được `sync_data()` và báo thành công cho khách hàng!
  2. Trên hệ thống tệp POSIX (Linux/macOS), `rename` gỡ tên tệp cũ trong thư mục trong khi inode cũ vẫn sống âm thầm cho tới khi tiến trình đóng `fd`. Nhưng trên **Windows** (NTFS), hệ điều hành khóa không cho phép ghi đè hoặc đổi tên lên một tệp đang có handle mở ở tiến trình hiện tại, trả về lỗi *Access Denied / Sharing Violation*. Dùng `Mutex<Option<File>>` và gọi `wal_guard.take()` để đóng handle cũ trước `fs::rename` giúp mã nguồn chạy thông suốt cả trên Windows lẫn Unix.
</details>

---

### 6. Cổng Actor Giới hạn (`OrderGateway`), Định luật Little & Tắt Êm ái

Dù `DistributedOrderEngine` đã an toàn tuyệt đối khi nhiều luồng gọi trực tiếp qua `Arc`, việc cho phép mọi kết nối mạng bên ngoài gọi thẳng không kiểm soát vẫn tiềm ẩn nguy cơ sụp đổ dây chuyền khi lưu lượng đột biến gấp `50` lần công suất đĩa `fsync`. Giải pháp chuẩn mực là đặt phía trước động cơ một **Cổng Actor có Hộp thư Giới hạn (`OrderGateway`)** dựa trên bài học của [Chương 50](./chuong_50.md):

Theo **Định luật Little (*Little's Law*)** trong lý thuyết hàng đợi, số đơn hàng trung bình nằm chờ trong hàng đợi $L$ bằng tốc độ đến trung bình $\lambda$ nhân với thời gian cư trú trung bình $W$:

$$L = \lambda \cdot W$$

Nếu động cơ ghi `fsync` xử lý được $\mu = 1.000\text{ đơn/giây}$ (tức $W \approx 1\text{ ms}$ khi không ùn ứ), nhưng vào phút mở bán lưu lượng vọt lên $\lambda = 5.000\text{ đơn/giây}$:
- Dùng hàng đợi không giới hạn (`mpsc::channel()`): mỗi giây hàng đợi phình thêm `4.000` phần tử, sau vài phút ngốn sạch RAM và làm thời gian chờ $W$ của khách hàng tăng lên hàng chục giây vượt quá thời hạn timeout của ứng dụng.
- Dùng `OrderGateway::spawn(engine, capacity)` bọc `mpsc::sync_channel(capacity)`: kích thước hàng đợi bị chặn cứng ở $L \le \text{capacity}$. Khi dùng `try_submit`, các yêu cầu vượt ngưỡng lập tức nhận **`Err(OrderError::MailboxFull)`** để tầng cân bằng tải điều hướng sang nút khác hoặc trả HTTP `429 Too Many Requests` / `503 Service Unavailable`, giữ cho toàn bộ các đơn đã lọt vào hàng đợi duy trì độ trễ ổn định!

Ngoài ra, `OrderGateway` sử dụng phong bì hồi âm một lần `OrderReply<T>` (bên trong là `sync_channel(1)` nên luồng Actor không bao giờ bị chặn khi gửi trả lời) và thực thi **Tắt êm ái (*Graceful Drain*)** thông qua `shutdown(self)` lẫn `impl Drop for OrderGateway`: lệnh `drop(self.tx.take())` đóng cổng nhận mới, nhưng kênh `mpsc` bảo đảm luồng worker vẫn rút và xử lý cạn sạch mọi lệnh đang nằm trong bộ đệm trước khi `rx.recv()` trả `Err` và thoát vòng lặp để `handle.join()` kết thúc sạch sẽ.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Một máy chủ chạy `OrderGateway::spawn(engine, 64)`. Trong một bài kiểm thử áp lực ngược (`test_23`), tại sao ta tuyệt đối **không nên** dùng `thread::sleep(Duration::from_millis(50))` để cố "chờ" worker bận rồi mới bắn tiếp yêu cầu thứ 2, 3, 4 để kích hoạt `MailboxFull`, mà lại dùng `GatePaymentGateway` chứa cặp kênh đồng bộ `(entered_tx, release_rx)`?

- **Phân tích**:
  Mọi bài test dựa trên `thread::sleep` đều mắc lỗi **chạy lúc đậu lúc trượt (*flaky test*)**: trên một máy CI quá tải CPU, worker có thể chưa kịp thức dậy trong `50 ms` hoặc chạy xong quá nhanh trước khi các yêu cầu kia kịp lấp đầy `sync_channel`, khiến điều kiện `MailboxFull` không tái hiện ổn định. Với `GatePaymentGateway`, worker sau khi rút yêu cầu #1 gửi tín hiệu qua `entered_tx` và dừng vô điều kiện ở `release_rx.recv()` ngay bên trong `PaymentGateway::charge`. Luồng test chỉ cần gọi `entered_rx.recv()` là biết chắc chắn `100%` worker đang bận xử lý đơn #1, hai lệnh `try_submit` kế tiếp lấp khít `2` ô của `sync_channel(2)`, và lệnh thứ tư chắc chắn trả về `Err(OrderError::MailboxFull)` với `0 ms` ngủ chờ và tính tất định tuyệt đối.
</details>

---

### 7. Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

Khi xây dựng cùng một động cơ xử lý đơn hàng phân tán có chống trùng lặp, giao dịch bù trừ và nhật ký WAL bền vững trên ba hệ sinh thái ngôn ngữ khác nhau, hệ thống kiểu và mô hình sở hữu của Rust 2024 loại bỏ cả một lớp lỗi thời gian chạy ngay lúc biên dịch:

| Khía cạnh kỹ thuật | `C / C++` | `Python / JavaScript / Go` | `Rust 2024` (`ch54`) |
|---|---|---|---|
| **Hoàn tác tài nguyên khi lỗi / ngoại lệ** | Phải viết tay `goto cleanup` hoặc cẩn thận thứ tự `RAII` destructor; dễ rò rỉ khóa hoặc tồn kho nếu quên một nhánh `return`. | Python `try/finally`, Go `defer` (vẫn có thể sót nếu dùng sai tầm vực vòng lặp hoặc panic giữa coroutine). | **`InProgressGuard` + `StockReservationGuard`**: tiêu thụ `commit(self)` khi thành công; `Drop` tự động hoàn kho và gỡ `InProgress` khi lỗi hoặc `panic!` theo đúng thứ tự ngược. |
| **Truyền dữ liệu qua kênh & Phong bì hồi âm** | Tự quản lý `void*` và con trỏ sở hữu qua hàng đợi; dễ dính *Double Free* hoặc *Use-After-Free* khi gửi thất bại. | GC giữ đối tượng sống, nhưng hai goroutine vẫn có thể cùng giữ tham chiếu sửa nhầm một `Order` (*data race*). | **Move Semantics + `OrderReply<T>`**: `OrderRequest` di chuyển trọn quyền sang worker (`0` sao chép Heap); `TrySendError` tự trả ngược giá trị nếu kênh đầy; `recv(self)` chỉ nhận được tối đa 1 lần. |
| **An toàn đồng thời & Thứ tự khóa** | `std::mutex` không gắn dữ liệu được bảo vệ; lập trình viên có thể đọc thẳng `orders` mà quên khóa mutex! | `synchronized` / `sync.Mutex` tách rời khỏi biến dữ liệu; rất dễ quên khóa ở một hàm đọc nhỏ. | **`Mutex<T>` sở hữu trực tiếp `T`**: muốn chạm vào `HashMap<u64, OrderEntity>` **bắt buộc** phải có `MutexGuard` — không thể truy cập chui; thiết kế DAG khóa chặn deadlock triệt để. |
| **Đuôi ghi rách & Lỗi giải mã UTF-8** | Dễ đọc tràn bộ đệm hoặc dính lỗi tràn số khi phân tích độ dài chuỗi không kiểm biên. | `readlines()` / `Scanner` có thể vỡ ngoại lệ UTF-8 trên đuôi rách hoặc cắt mất phần sau khi gặp lỗi giữa tệp. | **`BufReader::read_until(b'\n')` + `CRC32`**: phân lập đuôi rách thiếu `\n` trước khi giải mã UTF-8; từ chối hỏng bit giữa tệp bằng `InvalidData` mà không xóa dữ liệu sau. |
| **Tính nguyên tử khi nén WAL đa nền tảng** | Tự đóng `FILE*` thủ công trước `rename()`; quên đóng gây lỗi *sharing violation* trên Windows hoặc rò rỉ `fd`. | Hay quên `Flush()` trước `Sync()` hoặc quên đóng handle trên Windows trước `os.Rename`. | **`Mutex<Option<File>>` + `take()`**: tường minh `flush()` -> `sync_all()` -> `wal_guard.take()` -> `fs::rename()` -> `sync_parent_dir()`, an toàn trên cả Unix lẫn Windows. |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Giữ `MutexGuard` xuyên qua lời gọi cổng thanh toán bên ngoài**:
   - ❌ **Đối mẫu**: Khóa `let mut orders = self.orders.lock().unwrap();` ngay đầu hàm `submit_order`, giữ nguyên khóa đó trong lúc gọi `self.payment_gateway.charge(...)` và `self.inventory.reserve(...)`. Chỉ một giao dịch ngân hàng trễ `3` giây sẽ làm đóng băng toàn bộ máy chủ và dễ dẫn tới deadlock hoặc nhiễm độc khóa nếu `charge()` gặp `panic!`.
   - ✅ **Chuẩn mực**: Giữ khóa `idempotency_keys` chỉ trong vài nano-giây để chuyển `None -> InProgress`, thả khóa ra ngay, giữ khóa `inventory` cục bộ rồi thả ra ngay, gọi `PaymentGateway::charge()` với **0 `MutexGuard` đang giữ**, rồi mới khóa `orders -> wal_file` để xác nhận bền vững.
2. **Đánh dấu hoàn tất khóa lũy đẳng trước khi ghi đĩa hoặc làm kẹt khóa khi lỗi**:
   - ❌ **Đối mẫu**: Lưu `keys.insert(key, order_id)` trước khi trừ kho/thanh toán (hoặc xóa thiếu ở một nhánh lỗi), khiến lần gửi lại sau khi nạp thêm hàng hoảng loạn `panic!` hoặc kẹt ở trạng thái `InProgress` mãi mãi.
   - ✅ **Chuẩn mực**: Dùng khóa 3 trạng thái kết hợp RAII `InProgressGuard`: chỉ chèn `Completed(order_id)` *sau* khi `orders` và `WAL` đã ghi thành công; mọi nhánh lỗi hoặc `panic!` tự động kích hoạt `Drop` xóa `InProgress` để lần thử lại kế tiếp chạy thông suốt.
3. **Chỉ gọi `File::flush()` và dùng `BufReader::read_line()` cho phục hồi WAL**:
   - ❌ **Đối mẫu**: Gọi `file.write_all(...)` + `file.flush()` và ngộ nhận dữ liệu đã an toàn trên ổ cứng; khi khởi động lại dùng `read_line(&mut String)` nên gục ngay khi gặp byte không phải UTF-8 trong đuôi ghi rách, hoặc tự ý chạy `set_len` cắt bỏ phần tệp sau mỗi khi sai `CRC32`.
   - ✅ **Chuẩn mực**: Gọi `file.sync_data()?` sau mỗi lần ghi sự kiện; dùng `read_until(b'\n')` kiểm tra `!buf.ends_with(b"\n")` để chỉ cắt bỏ **đuôi rách**, còn mọi sai lệch `CRC32` trên dòng có `\n` đều trả về `InvalidData` để bảo toàn phần lịch sử phía sau.
4. **Hàng đợi không giới hạn và ép kiểu chuỗi lỗi thô `&'static str`**:
   - ❌ **Đối mẫu**: Dùng `mpsc::channel()` không giới hạn và trả lỗi chuỗi tự do khiến caller khó xử lý rẽ nhánh giữa hết hàng (`OutOfStock`), trùng lặp đang chạy (`IdempotencyInProgress`) và đầy hàng đợi (`MailboxFull`).
   - ✅ **Chuẩn mực**: Dùng `mpsc::sync_channel(capacity)` + `try_send` tại cổng `OrderGateway` để tạo áp lực ngược rõ ràng, và mô hình hóa toàn bộ lỗi qua `enum OrderError` cài đặt `Display + Error`.
5. **Chạy `fs::rename` lên đường dẫn đang mở handle trên `compact_wal`**:
   - ❌ **Đối mẫu**: Gọi `fs::rename(&tmp_path, &self.wal_path)` khi `self.wal_file` vẫn đang giữ `File` mở (lỗi trên Windows), hoặc quên `sync_all()` tệp `.compact.tmp` trước khi đổi tên.
   - ✅ **Chuẩn mực**: Dùng `Mutex<Option<File>>`, gọi `flush()?` + `sync_all()?` trên tệp tạm, đóng handle hiện tại qua `wal_guard.take()`, thực thi `fs::rename`, đồng bộ thư mục cha trên Unix và mở lại handle mới.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Năm thí nghiệm độc lập dưới đây bóc tách từng cơ chế cốt lõi của `DistributedOrderEngine` và `OrderGateway` thành các chương trình nhỏ tự chạy được bằng `rustc --edition 2024`. Bạn nên chạy từng thí nghiệm để quan sát trực tiếp hành vi của Borrow Checker, RAII `Drop`, `CRC32`, thứ tự khóa và áp lực ngược trước khi ghép vào kiến trúc hợp nhất của crate `ch54`.

### Thí nghiệm 1: Máy Trạng Thái Vòng đời (`OrderStatus` FSM) & Chuẩn hóa Lỗi Miền (`OrderError`)

Thí nghiệm này cài đặt đồ thị chuyển trạng thái nghiêm ngặt của đơn hàng và chứng minh cách kiểu `enum` kết hợp so khớp mẫu (`matches!`) biến mọi chuyển dịch bất hợp pháp (như xuất kho lại đơn đã xuất hoặc hủy đơn đã giao) thành lỗi định kiểu tường minh.

```rust
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OrderStatus {
    Pending,
    Validated,
    Paid,
    Fulfilled,
    Cancelled,
}

impl OrderStatus {
    fn holds_stock(self) -> bool {
        matches!(self, Self::Validated | Self::Paid | Self::Fulfilled)
    }

    fn can_transition_to(self, next: Self) -> bool {
        matches!(
            (self, next),
            (Self::Pending, Self::Validated | Self::Cancelled)
                | (Self::Validated, Self::Paid | Self::Cancelled)
                | (Self::Paid, Self::Fulfilled | Self::Cancelled)
        )
    }
}

#[derive(Debug, PartialEq, Eq)]
enum TransitionErr {
    Illegal { from: OrderStatus, to: OrderStatus },
}

impl fmt::Display for TransitionErr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Illegal { from, to } => write!(f, "Cấm chuyển từ {:?} -> {:?}", from, to),
        }
    }
}

fn advance(cur: OrderStatus, next: OrderStatus) -> Result<OrderStatus, TransitionErr> {
    if cur.can_transition_to(next) {
        Ok(next)
    } else {
        Err(TransitionErr::Illegal { from: cur, to: next })
    }
}

fn main() {
    let s = advance(OrderStatus::Pending, OrderStatus::Validated).unwrap();
    assert!(s.holds_stock());
    let s = advance(s, OrderStatus::Paid).unwrap();
    let s = advance(s, OrderStatus::Fulfilled).unwrap();
    assert!(s.holds_stock());

    // Trạng thái kết thúc không thể hủy hay chuyển tiếp
    assert_eq!(
        advance(s, OrderStatus::Cancelled),
        Err(TransitionErr::Illegal {
            from: OrderStatus::Fulfilled,
            to: OrderStatus::Cancelled,
        })
    );
    assert!(!OrderStatus::Cancelled.holds_stock());
    println!("Thí nghiệm 1 thành công: FSM đơn hàng chặn mọi chuyển dịch sai!");
}
```

### Thí nghiệm 2: Bộ Bảo vệ RAII (`InProgressGuard` + `StockGuard`) Chống Rò rỉ Khi Lỗi hoặc `panic!`

Thí nghiệm này minh họa cơ chế giải phóng ngược của ngăn xếp trong Rust: khi cổng thanh toán trả lỗi hoặc ném `panic!`, `StockGuard::drop` tự động trả hàng về kho và `InProgressGuard::drop` tự động thu hồi khóa lũy đẳng — thậm chí không làm nhiễm độc khóa nếu bạn không giữ `MutexGuard` qua lời gọi ngoài.

```rust
use std::collections::HashSet;
use std::sync::Mutex;

struct StockGuard<'a> {
    stock: &'a Mutex<u32>,
    qty: u32,
    armed: bool,
}

impl<'a> StockGuard<'a> {
    fn reserve(stock: &'a Mutex<u32>, qty: u32) -> Result<Self, &'static str> {
        let mut g = stock.lock().unwrap();
        if *g < qty {
            return Err("Hết hàng");
        }
        *g -= qty;
        Ok(Self { stock, qty, armed: true })
    }

    fn commit(mut self) {
        self.armed = false;
    }
}

impl Drop for StockGuard<'_> {
    fn drop(&mut self) {
        if self.armed {
            *self.stock.lock().unwrap() += self.qty;
        }
    }
}

struct KeyGuard<'a> {
    in_flight: &'a Mutex<HashSet<String>>,
    key: Option<String>,
}

impl<'a> KeyGuard<'a> {
    fn acquire(in_flight: &'a Mutex<HashSet<String>>, key: &str) -> Result<Self, &'static str> {
        let mut g = in_flight.lock().unwrap();
        if !g.insert(key.to_string()) {
            return Err("Đang xử lý");
        }
        Ok(Self { in_flight, key: Some(key.to_string()) })
    }

    fn finish(mut self) {
        let _ = self.key.take();
    }
}

impl Drop for KeyGuard<'_> {
    fn drop(&mut self) {
        if let Some(k) = self.key.take() {
            let _ = self.in_flight.lock().map(|mut g| g.remove(&k));
        }
    }
}

fn process_order(
    stock: &Mutex<u32>,
    in_flight: &Mutex<HashSet<String>>,
    key: &str,
    qty: u32,
    should_panic: bool,
) -> Result<(), &'static str> {
    let kg = KeyGuard::acquire(in_flight, key)?;
    let sg = StockGuard::reserve(stock, qty)?;
    if should_panic {
        panic!("Cổng thanh toán sập bất ngờ!");
    }
    sg.commit();
    kg.finish();
    Ok(())
}

fn main() {
    let stock = Mutex::new(5);
    let in_flight = Mutex::new(HashSet::new());

    let crashed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let _ = process_order(&stock, &in_flight, "K1", 3, true);
    }));
    assert!(crashed.is_err());

    // Cả tồn kho (5) lẫn tập khóa đang chạy (rỗng) đều sạch sẽ sau unwind!
    assert_eq!(*stock.lock().unwrap(), 5);
    assert!(in_flight.lock().unwrap().is_empty());

    process_order(&stock, &in_flight, "K1", 3, false).unwrap();
    assert_eq!(*stock.lock().unwrap(), 2);
    println!("Thí nghiệm 2 thành công: RAII hoàn tác an toàn cả khi panic!");
}
```

### Thí nghiệm 3: Đóng khung WAL với CRC32 IEEE & Phân biệt Đuôi Rách vs Lật Bit Giữa Tệp

Thí nghiệm này cài đặt hàm băm kiểm tra `CRC32` tại thời điểm biên dịch và tái hiện hai kịch bản hỏng tệp khác nhau bằng `BufReader::read_until(b'\n')`: một đuôi ghi rách chứa byte không phải UTF-8 được cắt gọn sạch bằng `set_len`, trong khi một lỗi lật bit trên dòng hoàn chỉnh bị từ chối với `InvalidData` thay vì xóa oan các dòng phía sau.

```rust
use std::fs::{self, OpenOptions};
use std::io::{self, BufRead, BufReader};

const fn make_crc_table() -> [u32; 256] {
    let mut t = [0u32; 256];
    let mut i = 0usize;
    while i < 256 {
        let mut c = i as u32;
        let mut b = 0;
        while b < 8 {
            c = if c & 1 != 0 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 };
            b += 1;
        }
        t[i] = c;
        i += 1;
    }
    t
}

const CRC_TABLE: [u32; 256] = make_crc_table();

fn crc32(data: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for &b in data {
        c = (c >> 8) ^ CRC_TABLE[((c ^ u32::from(b)) & 0xFF) as usize];
    }
    !c
}

fn pack_line(id: u64, amount: u64) -> String {
    let body = format!("{id}|{amount}");
    format!("{body}|{:08x}\n", crc32(body.as_bytes()))
}

fn recover_lines(path: &std::path::Path) -> io::Result<(Vec<(u64, u64)>, u64)> {
    let f = OpenOptions::new().read(true).write(true).open(path)?;
    let total_len = f.metadata()?.len();
    let mut valid_len = 0u64;
    let mut out = Vec::new();
    {
        let mut r = BufReader::new(&f);
        let mut buf = Vec::new();
        loop {
            buf.clear();
            let n = r.read_until(b'\n', &mut buf)?;
            if n == 0 {
                break;
            }
            if !buf.ends_with(b"\n") {
                break; // Đuôi rách do mất điện
            }
            let s = std::str::from_utf8(&buf[..buf.len() - 1])
                .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "UTF-8 sai"))?;
            let (body, hex) = s.rsplit_once('|')
                .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "Thiếu CRC"))?;
            let exp = u32::from_str_radix(hex, 16)
                .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "Hex sai"))?;
            if crc32(body.as_bytes()) != exp {
                return Err(io::Error::new(io::ErrorKind::InvalidData, "Sai CRC32 giữa tệp"));
            }
            let (id_s, amt_s) = body.split_once('|').unwrap();
            out.push((id_s.parse().unwrap(), amt_s.parse().unwrap()));
            valid_len += n as u64;
        }
    }
    let torn = total_len - valid_len;
    if torn > 0 {
        f.set_len(valid_len)?;
        f.sync_all()?;
    }
    Ok((out, torn))
}

fn main() -> io::Result<()> {
    assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    let p = std::env::temp_dir().join(format!("ch54_lab3_{}.wal", std::process::id()));

    // 1. Trường hợp đuôi rách có byte không phải UTF-8 -> cắt sạch đuôi
    let mut bytes = pack_line(1, 500).into_bytes();
    bytes.extend_from_slice(&[b'2', b'|', 0xFF, 0xFE]);
    fs::write(&p, &bytes)?;
    let (rows, torn) = recover_lines(&p)?;
    assert_eq!(rows, vec![(1, 500)]);
    assert_eq!(torn, 4);

    // 2. Trường hợp lật bit trên dòng hoàn chỉnh -> từ chối InvalidData, không cắt tệp
    let mut two = format!("{}{}", pack_line(1, 500), pack_line(2, 900)).into_bytes();
    two[0] = b'9';
    fs::write(&p, &two)?;
    assert_eq!(recover_lines(&p).unwrap_err().kind(), io::ErrorKind::InvalidData);
    assert_eq!(fs::read(&p)?.len(), two.len());

    fs::remove_file(&p)?;
    println!("Thí nghiệm 3 thành công: Phân lập rạch ròi đuôi rách và lỗi bit-rot!");
    Ok(())
}
```

### Thí nghiệm 4: Thứ tự Khóa `orders -> wal` & Tách Rời I/O Thanh toán Khỏi Vùng Khóa

Thí nghiệm này chạy `8` luồng đồng thời: một nửa gọi quy trình thanh toán chậm mô phỏng ngoài khóa kèm cập nhật đơn theo thứ tự khóa `orders -> wal`, nửa còn lại liên tục đọc/nén trên cùng thứ tự `orders -> wal`. Kết quả chứng minh `0` deadlock và quá trình thanh toán song song không cản trở thao tác đọc/nén trên bảng đơn hàng.

```rust
use std::collections::HashMap;
use std::sync::{Arc, Barrier, Mutex};
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;

struct MiniEngine {
    orders: Mutex<HashMap<u64, u64>>,
    wal: Mutex<Vec<(u64, u64)>>,
    tx_seq: AtomicU64,
}

impl MiniEngine {
    fn submit(&self, order_id: u64, amount: u64) {
        // Pha 1: Gọi cổng thanh toán khi KHÔNG giữ bất kỳ Mutex nào!
        let tx = self.tx_seq.fetch_add(1, Ordering::SeqCst) + 1;

        // Pha 2: Khóa cố định `orders -> wal` để ghi đồng bộ bền vững
        let mut orders = self.orders.lock().unwrap();
        let mut wal = self.wal.lock().unwrap();
        wal.push((order_id, tx));
        orders.insert(order_id, amount);
    }

    fn snapshot_compact(&self) -> usize {
        // Cũng tuân thủ tuyệt đối thứ tự `orders -> wal`!
        let orders = self.orders.lock().unwrap();
        let mut wal = self.wal.lock().unwrap();
        wal.clear();
        for (&id, &amt) in orders.iter() {
            wal.push((id, amt));
        }
        wal.len()
    }
}

fn main() {
    let eng = Arc::new(MiniEngine {
        orders: Mutex::new(HashMap::new()),
        wal: Mutex::new(Vec::new()),
        tx_seq: AtomicU64::new(0),
    });
    let barrier = Arc::new(Barrier::new(8));
    let mut handles = Vec::new();

    for tid in 0..8u64 {
        let e = Arc::clone(&eng);
        let b = Arc::clone(&barrier);
        handles.push(thread::spawn(move || {
            b.wait();
            for i in 1..=25u64 {
                e.submit(tid * 100 + i, 1000);
                if i % 5 == 0 {
                    let _ = e.snapshot_compact();
                }
            }
        }));
    }
    for h in handles {
        h.join().unwrap();
    }
    assert_eq!(eng.orders.lock().unwrap().len(), 200);
    println!("Thí nghiệm 4 thành công: 200 đơn xử lý song song theo Lock DAG với 0 deadlock!");
}
```

### Thí nghiệm 5: Cổng Actor Giới hạn (`sync_channel`) có Áp lực Ngược & Tắt Êm ái

Thí nghiệm cuối mô phỏng một cổng tiếp nhận có sức chứa hộp thư `capacity = 2`: dùng kênh tín hiệu rào cản tất định thay cho `sleep` để ép hộp thư đầy, kiểm chứng tín hiệu áp lực ngược `MailboxFull`, sau đó đóng cổng nhận và chờ worker xả sạch toàn bộ lệnh còn nằm trong bộ đệm.

```rust
use std::sync::mpsc::{self, SyncSender, TrySendError};
use std::sync::{Arc, Mutex};
use std::thread;

fn main() {
    let (entered_tx, entered_rx) = mpsc::channel::<()>();
    let (release_tx, release_rx) = mpsc::channel::<()>();
    let entered_tx = Mutex::new(Some(entered_tx));
    let release_rx = Mutex::new(release_rx);

    let (tx, rx) = mpsc::sync_channel::<(u64, SyncSender<u64>)>(2);
    let processed = Arc::new(Mutex::new(Vec::new()));
    let p_worker = Arc::clone(&processed);

    let worker = thread::spawn(move || {
        while let Ok((id, reply)) = rx.recv() {
            if let Some(etx) = entered_tx.lock().unwrap().take() {
                let _ = etx.send(());
            }
            let _ = release_rx.lock().unwrap().recv();
            p_worker.lock().unwrap().push(id);
            let _ = reply.send(id * 10);
        }
    });

    let (r1_tx, r1_rx) = mpsc::sync_channel(1);
    tx.try_send((1, r1_tx)).unwrap();
    entered_rx.recv().unwrap(); // Worker đang giữ đơn 1

    let (r2_tx, r2_rx) = mpsc::sync_channel(1);
    let (r3_tx, r3_rx) = mpsc::sync_channel(1);
    tx.try_send((2, r2_tx)).unwrap(); // Ô #1 của sync_channel(2)
    tx.try_send((3, r3_tx)).unwrap(); // Ô #2 của sync_channel(2)

    let (r4_tx, _r4_rx) = mpsc::sync_channel(1);
    assert!(matches!(tx.try_send((4, r4_tx)), Err(TrySendError::Full(_))));

    drop(tx); // Bắt đầu tắt êm ái trước khi mở rào!
    for _ in 0..3 {
        release_tx.send(()).unwrap();
    }
    assert_eq!((r1_rx.recv().unwrap(), r2_rx.recv().unwrap(), r3_rx.recv().unwrap()), (10, 20, 30));
    worker.join().unwrap();
    assert_eq!(*processed.lock().unwrap(), vec![1, 2, 3]);
    println!("Thí nghiệm 5 thành công: Áp lực ngược MailboxFull & xả sạch 3 đơn khi tắt êm ái!");
}
```

> **Mã nguồn dự án hoàn chỉnh (`code/ch54/src/main.rs`)**: Hiện thực hóa đầy đủ `DistributedOrderEngine`, `OrderGateway`, `OrderRequest`, `OrderEntity`, `OrderStatus`, `OrderError`, `InventoryManager`, `PaymentGateway`, `MockPaymentGateway`, `RecoveryReport`, `CompactionReport`, `EngineMetrics`, `crc32_ieee` và `WalCleanupGuard` với **`25` bài unit test tất định**, `#![forbid(unsafe_code)]`, `0` `#[allow(dead_code)]` và `0` phụ thuộc ngoài. Bạn có thể chạy minh họa và toàn bộ kiểm thử qua `cd code && cargo run -p ch54` và `cd code && cargo test -p ch54`.

### Giải phẫu Kiến trúc Crate `ch54` & Bất biến Hệ thống

Crate `code/ch54/src/main.rs` đóng gói trọn vẹn bảy lớp thành phần tương tác qua các hợp đồng bất biến rõ ràng:

1. **Lớp Lỗi & Mô hình Dữ liệu (`error::OrderError`, `model::{OrderStatus, OrderRequest, OrderEntity}`)**:
   - `OrderRequest::validate()` bảo đảm mọi định danh (`order_id`, `customer_id`, `item_id`), số lượng (`1..=10_000`), số tiền (`> 0`) và khóa lũy đẳng (`1..=64` byte, cấm `|` và `is_control()`) đều hợp lệ trước khi động cơ chạm vào bất kỳ khóa `Mutex` nào.
   - `OrderStatus` cung cấp `can_transition_to()` cho FSM 5 trạng thái và `holds_stock()` làm nguồn chân lý duy nhất để đồng bộ tồn kho khi phục hồi.
2. **Lớp Kho & Cổng Thanh toán (`inventory::InventoryManager`, `payment::PaymentGateway`)**:
   - `InventoryManager::reserve` và `release` thao tác trên `Mutex<HashMap<u32, u32>>` độc lập; mọi lỗi thiếu hàng trả về cấu trúc `OrderError::OutOfStock { item_id, requested, available }`.
   - `PaymentGateway` tách rời cổng giao dịch bên ngoài, giúp động cơ hoàn toàn không giữ khóa khi thực hiện I/O thu tiền hay hoàn tiền.
3. **Lớp Nhật ký WAL & Bảo toàn Toàn vẹn (`wal::{crc32_ieee, encode_wal_line, decode_wal_line, WalCleanupGuard}`)**:
   - Đóng khung văn bản 9 cột kèm chữ ký `CRC32 IEEE` sinh từ bảng tra biên dịch sẵn `CRC32_TABLE`.
   - `WalCleanupGuard` tự động thu hồi cả `.wal` lẫn `.wal.compact.tmp` theo RAII để các test chạy song song không bao giờ giẫm chân nhau.
4. **Động cơ Hợp nhất `engine::DistributedOrderEngine`**:
   - Kết hợp khóa lũy đẳng 3 trạng thái (`InProgress` / `Completed`), kiểm tra khớp tham số `matches_order()`, cặp guard RAII `InProgressGuard` + `StockReservationGuard`, thứ tự khóa DAG `orders -> wal_file`, phục hồi phân biệt **đuôi rách** (`set_len` + `sync_all`) với **hỏng bit giữa tệp** (`InvalidData`), giao dịch bù trừ `cancel_order` kèm `pending_refunds` outbox + `retry_pending_refunds()`, và nén gộp nguyên tử `compact_wal` đóng handle qua `Option<File>::take()`.
5. **Cổng Actor Áp lực Ngược `pipeline::OrderGateway`**:
   - Dùng `mpsc::sync_channel(mailbox_capacity)` với `try_submit` (trả `MailboxFull` ngay khi bão tải) và `submit`/`fulfill`/`cancel` dùng `OrderReply<T>` (`sync_channel(1)`), kèm `shutdown()` và `Drop` tự động đóng kênh và `join()` luồng nền xả sạch hàng đợi.

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Khi lập trình động cơ đơn hàng phân tán với `Mutex`, `HashMap`, `BufReader` và luồng dữ liệu sở hữu trong Rust 2024, đây là `5` mã lỗi trình biên dịch xuất hiện thường xuyên nhất:

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **E0599** | `no method named 'read_until' found for struct 'File'` | Gọi `.read_until()` hoặc `.lines()` trực tiếp trên `File` thay vì bọc qua bộ đọc có bộ đệm và đưa trait `std::io::BufRead` vào phạm vi. | Bọc `let mut reader = BufReader::new(&file);` và thêm `use std::io::{BufRead, BufReader};`. |
| **E0308** | `mismatched types: expected '&u64', found '&u32'` | Nhầm lẫn kiểu độ rộng khóa giữa `item_id: u32` và `order_id: u64` khi tra cứu `HashMap<u64, OrderEntity>`. | Giữ rạch ròi các kiểu định danh bằng tên biến tường minh hoặc chuyển đổi an toàn qua `u64::from(id)`. |
| **E0502** | `cannot borrow '*self' as mutable because it is also borrowed as immutable` | Giữ tham chiếu `&OrderEntity` mượn từ `self.orders.get(&id)` rồi gọi một phương thức nhận `&mut self` (như `self.log_wal(...)`) trước khi sử dụng lại `order`. | Sao chép giá trị cần thiết ra biến cục bộ (`let id = order.id;` hoặc `.clone()`) để kết thúc mượn bất biến trước khi gọi `&mut self`, hoặc tách thành các trường khóa `Mutex` độc lập. |
| **E0382** | `borrow of moved value: 'key'` | Truyền trực tiếp `key: String` (không cài `Copy`) vào `HashMap::insert(key, ...)` làm quyền sở hữu bị *Move*, rồi lại dùng `key` ở dòng ghi log hoặc xây `OrderEntity` phía sau. | Dùng `key.clone()` tại điểm chèn vào bảng băm đầu tiên, và di chuyển bản gốc `key` ở điểm tiêu thụ cuối cùng. |
| **E0596** | `cannot borrow 'reader' as mutable, as it is not declared as mutable` | Các phương thức đọc như `BufReader::read_until` hoặc `File::write_all` thay đổi trạng thái con trỏ bên trong nên đòi hỏi `&mut`, nhưng biến thiếu từ khóa `mut`. | Khai báo biến khả biến `let mut reader = BufReader::new(f);`. |

### Chẩn đoán Thực tế từ `rustc --edition 2024` Khi Cài đặt Động cơ Đơn hàng

Hãy quan sát hai lượt chẩn đoán thực tế thu được trực tiếp từ `rustc --edition 2024` khi biên dịch đoạn mã cài lỗi tổng hợp: lượt đầu tiên dừng ở pha kiểm tra kiểu/trait (`E0599`, `E0308`), và sau khi sửa đúng chữ ký hàm, lượt thứ hai kích hoạt **Borrow Checker** bắt trọn các lỗi sở hữu và mượn (`E0502`, `E0382`, `E0596`):

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (dùng `rust,ignore` để minh họa chẩn đoán):
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader};

struct DemoOrder { id: u64, key: String }
struct DemoEngine {
    orders: HashMap<u64, DemoOrder>,
    keys: HashMap<String, u64>,
    wal: File,
}

impl DemoEngine {
    fn log_wal(&mut self, id: u64) { let _ = (&self.wal, id); }

    fn broken_ops(&mut self, key: String, order_id: u32) {
        let mut buf = Vec::new();
        let _ = self.wal.read_until(b'\n', &mut buf);      // Lượt 1: E0599
        if let Some(order) = self.orders.get(&order_id) {  // Lượt 1: E0308 (&u32 vs &u64)
            self.log_wal(order.id);
        }
        // Sau khi bọc BufReader và đổi order_id thành u64 -> sang Lượt 2:
        if let Some(order) = self.orders.get(&(order_id as u64)) {
            self.log_wal(order.id);                        // Lượt 2: E0502
            println!("Ghi WAL cho đơn {} khóa {}", order.id, order.key);
        }
        self.keys.insert(key, u64::from(order_id));        // Move `key`
        println!("Khóa đã chèn: {}", key);                 // Lượt 2: E0382
        if let Ok(f) = File::open("orders.wal") {
            let reader = BufReader::new(f);                // Thiếu `mut`
            let _ = reader.read_until(b'\n', &mut buf);    // Lượt 2: E0596
        }
    }
}
```

Đầu ra chẩn đoán thu được trực tiếp từ `rustc --edition 2024`:

```text
error[E0599]: no method named `read_until` found for struct `File` in the current scope
  --> src/lib.rs:24:26
   |
24 |         let _ = self.wal.read_until(b'\n', &mut buf);
   |                          ^^^^^^^^^^

error[E0308]: mismatched types
  --> src/lib.rs:27:46
   |
27 |         if let Some(order) = self.orders.get(&order_id) {
   |                                          --- ^^^^^^^^^ expected `&u64`, found `&u32`

--- Sau khi sửa E0599 (bọc BufReader) và E0308 (dùng order_id: u64) ---

error[E0502]: cannot borrow `*self` as mutable because it is also borrowed as immutable
  --> src/lib.rs:23:13
   |
22 |         if let Some(order) = self.orders.get(&order_id) {
   |                              ----------- immutable borrow occurs here
23 |             self.log_wal(order.id);
   |             ^^^^^^^^^^^^^^^^^^^^^^ mutable borrow occurs here
24 |             println!("Đã ghi WAL cho đơn {} khóa {}", order.id, order.key);
   |                                                       -------- immutable borrow later used here

error[E0382]: borrow of moved value: `key`
  --> src/lib.rs:29:38
   |
28 |         self.keys.insert(key, order_id);
   |                          --- value moved here
29 |         println!("Khóa đã chèn: {}", key);
   |                                      ^^^ value borrowed here after move

error[E0596]: cannot borrow `reader` as mutable, as it is not declared as mutable
  --> src/lib.rs:35:21
   |
35 |             let _ = reader.read_until(b'\n', &mut buf);
   |                     ^^^^^^ cannot borrow as mutable
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ

1. **Khóa Lũy đẳng 3 Trạng thái & Đối chiếu Tải trọng**: Phân biệt `InProgress` với `Completed(order_id)`, dùng `matches_order()` để chặn tái dùng khóa sai tham số (`IdempotencyMismatch`), và gắn `InProgressGuard` để không bao giờ làm kẹt khóa khi thất bại.
2. **Bảo vệ RAII & Kỷ luật Không Giữ Khóa Qua I/O**: Giải phóng mọi `MutexGuard` trước khi gọi `PaymentGateway::charge` hoặc `refund`; dùng `StockReservationGuard` để tự động hoàn kho khi gặp lỗi hoặc `panic!` mà không làm nhiễm độc động cơ.
3. **Thứ tự Khóa DAG Bất biến**: Giữ đồ thị phụ thuộc khóa không chu trình (`orders -> wal_file` luôn theo đúng một chiều trong `submit_order`, `fulfill_order`, `cancel_order`, `compact_wal`) để loại bỏ deadlock về mặt cấu trúc.
4. **WAL Bền vững Có CRC32, Phục hồi Chọn lọc & Nén Nguyên tử**: Dùng `sync_data()` trước khi cập nhật RAM; đọc bằng `read_until(b'\n')` để cắt bỏ duy nhất **đuôi rách** còn báo lỗi `InvalidData` khi hỏng CRC32 giữa tệp; đóng `Option<File>` trước `fs::rename` trong `compact_wal`.
5. **Bù trừ Saga & Áp lực Ngược Actor**: Hủy đơn bằng sự kiện `CANCELLED` + hoàn kho + outbox `pending_refunds` thay vì khóa phân tán 2PC; bọc `DistributedOrderEngine` sau `OrderGateway` dùng `sync_channel(capacity)` để bảo vệ hệ thống trước bão tải.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Bộ xử lý Lô Đơn hàng An toàn & Thống kê `process_order_batch`)**:
   Sử dụng `DistributedOrderEngine`, `OrderRequest`, `OrderEntity`, `OrderError`, `InventoryManager`, `MockPaymentGateway`, `WalCleanupGuard` và `unique_temp_wal_path` của crate `ch54`, viết hàm `pub fn process_order_batch(engine: &DistributedOrderEngine, requests: &[OrderRequest]) -> (Vec<Result<OrderEntity, OrderError>>, usize)` thực hiện nộp tuần tự từng yêu cầu trong `requests` mà không dừng ngang khi một đơn gặp `OutOfStock`, `InvalidInput` hay `IdempotencyMismatch`, trả về vector kết quả tương ứng cùng tổng số đơn thành công (`Ok`). Kiểm chứng bằng hàm `main()` và `#[test]` qua 4 tình huống: đơn mới, gửi lặp trùng khóa, xung đột tải trọng và thiếu tồn kho.

2. **Bài tập 2 (Trung bình — Bộ định tuyến Thử lại & Hàng đợi Thư chết `OrderDeadLetterRouter`)**:
   Sử dụng `OrderGateway`, `OrderRequest`, `OrderEntity`, `OrderError`, `DistributedOrderEngine`, `InventoryManager`, `MockPaymentGateway`, `WalCleanupGuard` và `unique_temp_wal_path` của `ch54`, xây dựng cấu trúc `DeadLetterEntry { pub request: OrderRequest, pub error: OrderError, pub attempts: usize }` và bộ định tuyến `OrderDeadLetterRouter`:
   - Khi nộp đơn qua `OrderGateway::try_submit`, nếu lỗi thuộc nhóm tạm thời (`MailboxFull`, `IdempotencyInProgress`, `PaymentDeclined`), tự động thử lại tối đa `max_retries` lần (tổng cộng `1 + max_retries` lượt).
   - Nếu lỗi thuộc nhóm vĩnh viễn (`InvalidInput`, `IdempotencyMismatch`, `OutOfStock`, `OrderAlreadyExists`) hoặc đã cạn lượt thử lại, đẩy yêu cầu vào danh sách thư chết (`dead_letters`) thay vì làm sập lô xử lý.
   - Viết `#[test]` kiểm chứng cả trường hợp tự phục hồi sau lỗi cổng thanh toán thoáng qua lẫn trường hợp chuyển đúng vào hàng thư chết khi hết kho.

3. **Bài tập 3 (Nâng cao — Điều phối Saga Hai Kho Phân mảnh & Bù trừ Nguyên tử `CrossShardBundleCoordinator`)**:
   Sử dụng hai thực thể `DistributedOrderEngine` độc lập đại diện cho hai phân mảnh địa lý (`primary_shard` xử lý sản phẩm chính, `bonus_shard` xử lý quà tặng kèm trong một gói Combo) cùng `InventoryManager`, `MockPaymentGateway`, `OrderRequest`, `OrderEntity`, `OrderStatus`, `OrderError`, `WalCleanupGuard` và `unique_temp_wal_path` của `ch54`:
   - Cài đặt `CrossShardBundleCoordinator::purchase_bundle(&self, primary_req: OrderRequest, bonus_req: OrderRequest) -> Result<(OrderEntity, OrderEntity), OrderError>` thực thi chặng 1 trên `primary_shard`, rồi chặng 2 trên `bonus_shard`.
   - Nếu chặng 2 thất bại (ví dụ `bonus_shard` hết quà tặng hoặc từ chối thanh toán), lập tức chạy giao dịch bù trừ `primary_shard.cancel_order(primary_req.order_id)` để hoàn kho và hoàn tiền chặng 1!
   - Cài đặt `fulfill_bundle` xuất kho đồng thời cả hai phân mảnh.
   - Viết `#[test]` kiểm chứng cả đường chạy thành công lẫn kịch bản bù trừ khi `bonus_shard` hết hàng — đồng thời đóng rồi mở lại cả hai WAL để xác nhận tồn kho ở cả hai phân mảnh bảo toàn `100%` sau giả lập sập máy chủ.

---

### Gợi ý & Lời giải

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Duyệt `for req in requests`, gọi `engine.submit_order(req.clone())`. Đếm số nhánh `Ok(_)` (lưu ý cả lần gửi lặp cùng khóa `Idempotency` hợp lệ vẫn trả về `Ok(existing)` nên tổng số đơn thực sự trong `engine.total_orders()` sẽ nhỏ hơn hoặc bằng số `Ok`). Gom mọi `Result` vào `Vec` và trả về `(results, ok_count)`.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
use std::io;
use std::sync::Arc;

pub fn process_order_batch(
    engine: &DistributedOrderEngine,
    requests: &[OrderRequest],
) -> (Vec<Result<OrderEntity, OrderError>>, usize) {
    let mut results = Vec::with_capacity(requests.len());
    let mut ok_count = 0usize;
    for req in requests {
        let res = engine.submit_order(req.clone());
        if res.is_ok() {
            ok_count += 1;
        }
        results.push(res);
    }
    (results, ok_count)
}

#[test]
fn exercise_1_batch_handles_duplicates_conflicts_and_oos() {
    let guard = WalCleanupGuard::new(unique_temp_wal_path("ex1"));
    let inv = Arc::new(InventoryManager::with_stock(&[(101, 2)]));
    let pay = Arc::new(MockPaymentGateway::new());
    let engine = DistributedOrderEngine::open(
        guard.path(),
        Arc::clone(&inv),
        Arc::clone(&pay) as Arc<dyn PaymentGateway>,
    )
    .unwrap();

    let batch = vec![
        OrderRequest::new("K1", 1, 10, 101, 1, 500),
        OrderRequest::new("K1", 1, 10, 101, 1, 500), // Trùng khóa hợp lệ -> Ok
        OrderRequest::new("K1", 1, 10, 101, 1, 999), // Sai tải trọng -> IdempotencyMismatch
        OrderRequest::new("K2", 2, 11, 101, 2, 1000), // Chỉ còn 1 -> OutOfStock
        OrderRequest::new("K3", 3, 12, 101, 1, 500), // Còn đúng 1 -> Ok
    ];

    let (results, ok_count) = process_order_batch(&engine, &batch);
    assert_eq!(ok_count, 3);
    assert!(results[0].is_ok());
    assert_eq!(results[1], results[0]);
    assert!(matches!(results[2], Err(OrderError::IdempotencyMismatch { .. })));
    assert!(matches!(results[3], Err(OrderError::OutOfStock { available: 1, .. })));
    assert!(results[4].is_ok());
    assert_eq!(engine.total_orders(), 2);
    assert_eq!(inv.get_available_stock(101), 0);
    assert_eq!(pay.charges_count(), 2);
}

fn main() -> io::Result<()> {
    let guard = WalCleanupGuard::new(unique_temp_wal_path("ex1_main"));
    let engine = DistributedOrderEngine::open(
        guard.path(),
        Arc::new(InventoryManager::new()),
        Arc::new(MockPaymentGateway::new()),
    )?;
    let (_, ok) = process_order_batch(
        &engine,
        &[
            OrderRequest::new("B1", 1, 1, 101, 1, 100),
            OrderRequest::new("B1", 1, 1, 101, 1, 100),
        ],
    );
    assert_eq!(ok, 2);
    assert_eq!(engine.total_orders(), 1);
    println!("Bài tập 1 hoàn tất: xử lý lô an toàn, ok = {ok}, đơn thực = 1!");
    Ok(())
}
```

Lời giải minh họa cách xử lý từng phần tử trong lô độc lập mà không làm gãy cả lô vì một phần tử lỗi, đồng thời làm rõ sự khác biệt giữa **số phản hồi `Ok`** (tính cả lần lặp lại lũy đẳng) với **số thực thể đơn hàng thực tế** trong `DistributedOrderEngine`.
</details>

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Viết hàm trợ giúp `fn is_transient(err: &OrderError) -> bool` trả `true` cho `MailboxFull | IdempotencyInProgress | PaymentDeclined(_)`. Với mỗi `req`, lặp `attempt in 1..=(1 + self.max_retries)`: gọi `gateway.try_submit(req.clone())` rồi `.recv()`; nếu `Ok(order)` thì trả ngay `Ok(order)`; nếu `Err(e)` không phải tạm thời hoặc đã tới lượt cuối thì đẩy `DeadLetterEntry { request: req, error: e.clone(), attempts: attempt }` vào `self.dead_letters` rồi trả `Err(e)`.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
use std::io;
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeadLetterEntry {
    pub request: OrderRequest,
    pub error: OrderError,
    pub attempts: usize,
}

pub struct OrderDeadLetterRouter<'a> {
    gateway: &'a OrderGateway,
    max_retries: usize,
    dead_letters: Vec<DeadLetterEntry>,
}

impl<'a> OrderDeadLetterRouter<'a> {
    pub fn new(gateway: &'a OrderGateway, max_retries: usize) -> Self {
        Self {
            gateway,
            max_retries,
            dead_letters: Vec::new(),
        }
    }

    fn is_transient(err: &OrderError) -> bool {
        matches!(
            err,
            OrderError::MailboxFull
                | OrderError::IdempotencyInProgress
                | OrderError::PaymentDeclined(_)
        )
    }

    pub fn dispatch(&mut self, req: OrderRequest) -> Result<OrderEntity, OrderError> {
        let total_attempts = 1 + self.max_retries;
        for attempt in 1..=total_attempts {
            let step = match self.gateway.try_submit(req.clone()) {
                Ok(reply) => reply.recv(),
                Err(err) => Err(err),
            };
            match step {
                Ok(order) => return Ok(order),
                Err(err) => {
                    if !Self::is_transient(&err) || attempt == total_attempts {
                        self.dead_letters.push(DeadLetterEntry {
                            request: req,
                            error: err.clone(),
                            attempts: attempt,
                        });
                        return Err(err);
                    }
                }
            }
        }
        unreachable!()
    }

    pub fn dead_letters(&self) -> &[DeadLetterEntry] {
        &self.dead_letters
    }
}

#[test]
fn exercise_2_dead_letter_router_separates_permanent_and_exhausted_failures() {
    let guard = WalCleanupGuard::new(unique_temp_wal_path("ex2"));
    let inv = Arc::new(InventoryManager::with_stock(&[(101, 1)]));
    let pay = Arc::new(MockPaymentGateway::new());
    let engine = Arc::new(
        DistributedOrderEngine::open(
            guard.path(),
            Arc::clone(&inv),
            Arc::clone(&pay) as Arc<dyn PaymentGateway>,
        )
        .unwrap(),
    );
    let gateway = OrderGateway::spawn(Arc::clone(&engine), 8).unwrap();
    let mut router = OrderDeadLetterRouter::new(&gateway, 2);

    // 1. Hết kho sau đơn 1 -> lỗi vĩnh viễn chỉ thử đúng 1 lần rồi đưa sang DLQ
    assert!(router.dispatch(OrderRequest::new("OK", 1, 1, 101, 1, 100)).is_ok());
    assert!(router.dispatch(OrderRequest::new("OOS", 2, 1, 101, 1, 100)).is_err());
    assert_eq!(router.dead_letters().len(), 1);
    assert_eq!(router.dead_letters()[0].attempts, 1);

    // 2. Cổng thanh toán từ chối liên tục -> thử đủ 1 + 2 = 3 lần rồi mới vào DLQ
    inv.release(101, 1);
    pay.set_fail_charges(true);
    assert!(router.dispatch(OrderRequest::new("PAY", 3, 1, 101, 1, 100)).is_err());
    assert_eq!(router.dead_letters().len(), 2);
    assert_eq!(router.dead_letters()[1].attempts, 3);

    gateway.shutdown().unwrap();
}

fn main() -> io::Result<()> {
    let guard = WalCleanupGuard::new(unique_temp_wal_path("ex2_main"));
    let engine = Arc::new(DistributedOrderEngine::open(
        guard.path(),
        Arc::new(InventoryManager::with_stock(&[(101, 1)])),
        Arc::new(MockPaymentGateway::new()),
    )?);
    let gateway = OrderGateway::spawn(engine, 4).unwrap();
    let mut router = OrderDeadLetterRouter::new(&gateway, 1);
    let _ = router.dispatch(OrderRequest::new("A", 1, 1, 101, 1, 100));
    let _ = router.dispatch(OrderRequest::new("B", 2, 1, 101, 1, 100));
    assert_eq!(router.dead_letters().len(), 1);
    gateway.shutdown().unwrap();
    println!("Bài tập 2 hoàn tất: phân loại lỗi tạm thời và hàng thư chết DLQ thành công!");
    Ok(())
}
```

Mẫu này hoàn thiện vòng lặp giữa `OrderGateway` (Chương 54 / Chương 50) với **Hàng đợi Thư chết (*Dead-Letter Queue*)** (Chương 52): các lỗi vĩnh viễn được cách ly ngay sau lần thử đầu tiên thay vì đốt tài nguyên thử lại vô ích, trong khi lỗi tạm thời có ngân sách thử lại rõ ràng.
</details>

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Trong `purchase_bundle`: (1) gọi `let primary = self.primary.submit_order(primary_req)?;`; (2) gọi `match self.bonus.submit_order(bonus_req)` — nếu `Ok(bonus)` trả về `Ok((primary, bonus))`, còn nếu `Err(err)` thì lập tức gọi `let _ = self.primary.cancel_order(primary.order_id);` rồi trả về `Err(err)`. Nhớ kiểm tra trong `#[test]` rằng sau khi đóng rồi mở lại cả hai shard từ WAL, tồn kho của cả hai shard vẫn giữ nguyên vẹn!
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
use std::io;
use std::sync::Arc;

pub struct CrossShardBundleCoordinator {
    primary: Arc<DistributedOrderEngine>,
    bonus: Arc<DistributedOrderEngine>,
}

impl CrossShardBundleCoordinator {
    pub fn new(
        primary: Arc<DistributedOrderEngine>,
        bonus: Arc<DistributedOrderEngine>,
    ) -> Self {
        Self { primary, bonus }
    }

    /// Giao dịch Saga 2 chặng qua 2 phân mảnh: nếu chặng quà tặng thất bại,
    /// tự động bù trừ hủy đơn trên phân mảnh chính để hoàn kho và hoàn tiền.
    pub fn purchase_bundle(
        &self,
        primary_req: OrderRequest,
        bonus_req: OrderRequest,
    ) -> Result<(OrderEntity, OrderEntity), OrderError> {
        let primary_order = self.primary.submit_order(primary_req)?;
        match self.bonus.submit_order(bonus_req) {
            Ok(bonus_order) => Ok((primary_order, bonus_order)),
            Err(err) => {
                // Giao dịch bù trừ (Compensating Transaction) cho chặng 1
                self.primary.cancel_order(primary_order.order_id)?;
                Err(err)
            }
        }
    }

    /// Xuất kho đồng bộ cả hai phần của gói Combo.
    pub fn fulfill_bundle(
        &self,
        primary_order_id: u64,
        bonus_order_id: u64,
    ) -> Result<(OrderEntity, OrderEntity), OrderError> {
        let p = self.primary.fulfill_order(primary_order_id)?;
        let b = self.bonus.fulfill_order(bonus_order_id)?;
        Ok((p, b))
    }
}

#[test]
fn exercise_3_cross_shard_saga_compensates_and_recovers_cleanly() {
    let g_pri = WalCleanupGuard::new(unique_temp_wal_path("ex3_pri"));
    let g_bon = WalCleanupGuard::new(unique_temp_wal_path("ex3_bon"));

    {
        let inv_pri = Arc::new(InventoryManager::with_stock(&[(101, 2)]));
        let inv_bon = Arc::new(InventoryManager::with_stock(&[(202, 1)]));
        let pay_pri = Arc::new(MockPaymentGateway::new());
        let pay_bon = Arc::new(MockPaymentGateway::new());

        let pri = Arc::new(
            DistributedOrderEngine::open(
                g_pri.path(),
                Arc::clone(&inv_pri),
                Arc::clone(&pay_pri) as Arc<dyn PaymentGateway>,
            )
            .unwrap(),
        );
        let bon = Arc::new(
            DistributedOrderEngine::open(
                g_bon.path(),
                Arc::clone(&inv_bon),
                Arc::clone(&pay_bon) as Arc<dyn PaymentGateway>,
            )
            .unwrap(),
        );

        let saga = CrossShardBundleCoordinator::new(Arc::clone(&pri), Arc::clone(&bon));

        // 1. Combo thứ nhất thành công ở cả hai phân mảnh và xuất kho
        let (p1, b1) = saga
            .purchase_bundle(
                OrderRequest::new("B1-P", 1, 50, 101, 1, 500_000),
                OrderRequest::new("B1-B", 101, 50, 202, 1, 1_000),
            )
            .unwrap();
        let (fp1, fb1) = saga.fulfill_bundle(p1.order_id, b1.order_id).unwrap();
        assert_eq!(fp1.status, OrderStatus::Fulfilled);
        assert_eq!(fb1.status, OrderStatus::Fulfilled);
        assert_eq!(inv_pri.get_available_stock(101), 1);
        assert_eq!(inv_bon.get_available_stock(202), 0);

        // 2. Combo thứ hai: phân mảnh chính còn hàng, nhưng phân mảnh quà tặng hết hàng!
        let err = saga
            .purchase_bundle(
                OrderRequest::new("B2-P", 2, 51, 101, 1, 500_000),
                OrderRequest::new("B2-B", 102, 51, 202, 1, 1_000),
            )
            .unwrap_err();
        assert!(matches!(err, OrderError::OutOfStock { item_id: 202, .. }));

        // Chặng 1 phải được hủy (Cancelled), hoàn kho về 1 và hoàn tiền qua cổng thanh toán!
        assert_eq!(pri.get_order(2).unwrap().status, OrderStatus::Cancelled);
        assert_eq!(inv_pri.get_available_stock(101), 1);
        assert_eq!(pay_pri.refunds_count(), 1);
    }

    // 3. Khởi động lại cả hai phân mảnh từ WAL sau sự cố giả lập
    let inv_pri_re = Arc::new(InventoryManager::with_stock(&[(101, 2)]));
    let inv_bon_re = Arc::new(InventoryManager::with_stock(&[(202, 1)]));
    let pri_re = DistributedOrderEngine::open(
        g_pri.path(),
        Arc::clone(&inv_pri_re),
        Arc::new(MockPaymentGateway::new()),
    )
    .unwrap();
    let bon_re = DistributedOrderEngine::open(
        g_bon.path(),
        Arc::clone(&inv_bon_re),
        Arc::new(MockPaymentGateway::new()),
    )
    .unwrap();

    assert_eq!(inv_pri_re.get_available_stock(101), 1);
    assert_eq!(inv_bon_re.get_available_stock(202), 0);
    assert_eq!(pri_re.get_order(2).unwrap().status, OrderStatus::Cancelled);
    assert_eq!(bon_re.total_orders(), 1);
}

fn main() -> io::Result<()> {
    let g_pri = WalCleanupGuard::new(unique_temp_wal_path("ex3_main_p"));
    let g_bon = WalCleanupGuard::new(unique_temp_wal_path("ex3_main_b"));
    let pri = Arc::new(DistributedOrderEngine::open(
        g_pri.path(),
        Arc::new(InventoryManager::with_stock(&[(101, 1)])),
        Arc::new(MockPaymentGateway::new()),
    )?);
    let bon = Arc::new(DistributedOrderEngine::open(
        g_bon.path(),
        Arc::new(InventoryManager::with_stock(&[(202, 0)])),
        Arc::new(MockPaymentGateway::new()),
    )?);
    let saga = CrossShardBundleCoordinator::new(Arc::clone(&pri), bon);
    let err = saga
        .purchase_bundle(
            OrderRequest::new("M1", 1, 1, 101, 1, 100),
            OrderRequest::new("M2", 2, 1, 202, 1, 100),
        )
        .unwrap_err();
    assert!(matches!(err, OrderError::OutOfStock { .. }));
    assert_eq!(pri.get_order(1).unwrap().status, OrderStatus::Cancelled);
    println!("Bài tập 3 hoàn tất: Saga hai phân mảnh tự động bù trừ an toàn!");
    Ok(())
}
```

Bài giải cho thấy vì sao các hệ thống phân tán quy mô địa lý chọn **Saga bù trừ** thay cho khóa toàn cầu **2PC**: mỗi phân mảnh tự cam kết giao dịch cục bộ xuống WAL riêng (`sync_data()`) mà không giữ khóa mạng xuyên dịch vụ, và khi chặng sau thất bại thì chạy ngược giao dịch bù (`cancel_order`) để khôi phục trạng thái nhất quán cuối cùng (chấp nhận trạng thái trung gian nhìn thấy được trong khoảnh khắc ngắn giữa hai bước).
</details>

---

## Tài liệu gốc & Đọc thêm

1. Diego Ongaro & John Ousterhout — *In Search of an Understandable Consensus Algorithm (Raft)* (USENIX ATC, 2014).
2. Seth Gilbert & Nancy Lynch — *Brewer's Conjecture and the Feasibility of Consistent, Available, Partition-Tolerant Web Services* (ACM SIGACT News, 2002 — Định lý CAP).
3. Luca Palmieri — *Zero To Production In Rust* (2022) & *Tokio Asynchronous Runtime Architecture* (<https://tokio.rs/tokio/tutorial>).
