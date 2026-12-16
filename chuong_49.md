# Chương 49: Động cơ bất đồng bộ Tokio Runtime, Vòng lặp sự kiện & Cơ chế Epoll (Asynchronous Tokio Runtime, Event Loops & Epoll)

> **Phạm vi thực thi (Clean-Room vs Production):** Crate chính `code/ch49` tự cài đặt máy trạng thái `Future`, `Waker` và bộ lập lịch cắp việc (*work-stealing*) tất định **thuần `std`** để soi rõ cơ chế bên trong Tokio; mẫu thực chiến dùng `tokio` đa luồng thật, `tokio::select!` an toàn hủy và `tracing` nằm tại companion crate `code/ch49_tokio_prod`.

## Giới thiệu & Mục tiêu học tập

Trong [Chương 48](./chuong_48.md), bạn đã đứng ở góc nhìn của một kiến trúc sư hệ thống để quyết định ranh giới tiến trình, định lượng ngân sách độ trễ mạng và thiết kế các lớp phòng thủ như `CircuitBreaker` hay `BulkheadGate`. Nhưng dù kiến trúc dịch vụ có tinh gọn đến đâu, mọi máy chủ mạng hiệu năng cao cuối cùng đều phải đối mặt với một câu hỏi mang tính vật lý ở tầng hệ điều hành: **làm thế nào một tiến trình đơn lẻ có thể giữ đồng thời hàng trăm nghìn đến hàng triệu kết nối mạng mở mà không làm cạn kiệt bộ nhớ RAM hay đốt sạch chu kỳ CPU cho việc chuyển đổi ngữ cảnh?**

Đó chính là di sản của **Bài toán C10K** (phục vụ đồng thời `10.000` kết nối trên một máy chủ, do Dan Kegel đặt ra từ cuối thập niên 1990) và biến thể hiện đại của nó là **Bài toán C1M** (duy trì `1.000.000` kết nối WebSocket, gRPC streaming hoặc MQTT dài hạn trên một nút hạ tầng đơn lẻ). Để thấy vì sao mô hình lập trình bất đồng bộ (*Asynchronous Programming*) cùng động cơ **Tokio Runtime** trở thành xương sống của hệ sinh thái mạng Rust (tiếp nối sang mô hình Actor ở [Chương 50](./chuong_50.md), Axum/Tonic ở [Chương 51](./chuong_51.md) và tầng vận chuyển TCP ở [Chương 65](./chuong_65.md)), hãy quan sát ba sự cố sản xuất kinh điển dưới đây:

1. **Bức tường bộ nhớ và hoán đổi ngữ cảnh ở mô hình `1 OS Thread = 1 Kết nối`**: Một dịch vụ cổng thông báo đẩy mở `100.000` kết nối TCP nhàn rỗi bằng mô hình truyền thống tạo một luồng hệ điều hành (*OS Thread*) cho mỗi khách hàng kết nối vào. Dù hệ điều hành chỉ cấp phát RAM vật lý khi từng trang ngăn xếp (*Stack page*, thường `4 KiB` mỗi trang) thực sự được chạm tới chứ không ngốn ngay toàn bộ `2 MiB` không gian địa chỉ ảo trên mỗi luồng, tổng bộ nhớ vật lý bị ghim cho các trang ngăn xếp tối thiểu, cấu trúc quản lý nhân (*kernel `task_struct`*) và hàng đợi lập lịch vẫn dễ dàng vượt mức vài GiB (như mô hình `WorkloadCapacitySpec` trong crate `ch49` chứng minh: với `64 KiB` RAM cam kết mỗi luồng, `100.000` luồng đã tiêu tốn `6.250 MiB`, vượt trần nút `256 MiB` gấp hơn hai mươi bốn lần). Tệ hơn nữa, khi hàng vạn luồng cùng thức dậy nhận gói tin nhỏ, nhân hệ điều hành phải liên tục thực hiện **hoán đổi ngữ cảnh (*Context Switching*)**: lưu toàn bộ thanh ghi CPU, nạp lại bản đồ trang nhớ làm mất hiệu lực bộ đệm dịch địa chỉ (*TLB*) và làm nguội bộ nhớ đệm L1/L2 của bộ xử lý. Chi phí sổ sách lấn át hoàn toàn công việc xử lý dữ liệu thật.
2. **Thảm họa tắc nghẽn Executor khi giữ `std::sync::Mutex` hoặc gọi I/O chặn bên trong tác vụ bất đồng bộ**: Một lập trình viên chuyển mã nguồn từ chương trình đa luồng truyền thống sang `async/await` trên Tokio nhưng vẫn giữ thói quen gọi hàm đọc tệp đồng bộ chặn, `std::thread::sleep`, hoặc ôm chặt `std::sync::MutexGuard` bắc qua một lời gọi mạng `.await`. Khác với luồng hệ điều hành được nhân Linux ngắt cưỡng bức theo lát thời gian (*preemptive multitasking*), các tác vụ bất đồng bộ của Tokio vận hành bằng **đa nhiệm cộng tác (*Cooperative Multitasking*)** trên một nhóm nhỏ luồng công nhân (thường bằng số nhân CPU vật lý). Khi một tác vụ chặn cả luồng hệ điều hành đang gánh nó, hoặc giữ khóa đồng bộ trong lúc nhường quyền tại `.await`, hàng nghìn tác vụ anh em khác đang xếp hàng trên luồng công nhân đó lập tức bị đóng băng dây chuyền: độ trễ đuôi $p_{99}$ tăng vọt lên hàng giây dù mức sử dụng CPU hiển thị gần như `0%`.
3. **Bẫy "Thức dậy thất lạc" (*Lost Wakeup*) và "Đói dữ liệu sườn" (*Edge-Triggered Epoll Starvation*)**: Khi tự cài đặt một `Future` tùy biến hoặc làm việc trực tiếp với cơ chế đa dồn kênh kích hoạt theo sườn `EPOLLET` trên Linux, hai lỗi tinh vi thường xuyên xuất hiện ngoài thực tế. Thứ nhất, nếu `epoll_wait` báo một socket sẵn sàng đọc trong chế độ `EdgeTriggered` nhưng ứng dụng chỉ đọc một phần gói tin thay vì rút cạn bộ đệm cho tới khi gặp `WouldBlock`, nhân hệ điều hành sẽ không phát sự kiện lại nữa, khiến phần dữ liệu còn sót nằm kẹt vô thời hạn. Thứ hai, nếu bộ chạy xóa cờ đánh dấu đã xếp hàng *sau* khi gọi `poll()` thay vì *trước* khi gọi `poll()`, một tín hiệu `Waker::wake()` đến từ card mạng đúng giữa lúc `poll()` đang chạy sẽ bị nuốt mất hoàn toàn, treo cứng kết nối vĩnh viễn.

Chương 49 đưa bạn đi xuyên qua mọi lớp trừu tượng đó từ góc nhìn phần cứng và trình biên dịch: kế thừa bố cục Ngăn xếp so với Vùng nhớ tự do ở [Chương 05](./chuong_05.md), quy tắc sở hữu và vay mượn ở [Chương 06](./chuong_06.md) và [Chương 07](./chuong_07.md), thời gian sống ở [Chương 08](./chuong_08.md), trait tổng quát ở [Chương 12](./chuong_12.md), bản đồ đơn nguyên ở [Chương 19](./chuong_19.md), chu kỳ tham chiếu `Arc`/`Weak` ở [Chương 27](./chuong_27.md), cùng nền tảng hệ điều hành tại [Chương 64](./chuong_64.md). Mọi thuật ngữ Việt–Anh trong bài được đối chiếu nhất quán với [Bảng thuật ngữ](./GLOSSARY.md).

Mục tiêu học tập của chương này:
- Phân tích chi phí ngăn xếp luồng hệ điều hành so với máy trạng thái tác vụ bất đồng bộ.
- Giải thích cơ chế đa dồn kênh `epoll` theo mức (`EPOLLLT`) và theo sườn (`EPOLLET`).
- Theo dõi quá trình trình biên dịch biến đổi `async fn` thành máy trạng thái và quy tắc `Pin`.
- Cài đặt đúng hợp đồng `Future`, chống đánh thức trùng lặp bằng `will_wake` và ngăn mất tín hiệu.
- Thiết kế bộ chạy cộng tác với `CoopBudget` và bộ lập lịch cắp việc cân bằng tải đa nhân.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Để cảm nhận chính xác ranh giới giữa mô hình đồng bộ chặn dựa trên luồng hệ điều hành và mô hình bất đồng bộ hướng sự kiện kết hợp `epoll` + `Future` + `Waker`, hãy đặt hai quán phục vụ cạnh nhau trên cùng một con phố đông khách:

```text
┌──────────────────────────────────────────────────────────────────────────────────────────┐
│            HÌNH TƯỢNG HÓA: QUÁN PHỞ MỖI BÀN MỘT BỒI BÀN VS QUÁN CÀ PHÊ THẺ RUNG          │
├──────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                          │
│ [1. ĐỒNG BỘ CHẶN: 1 OS THREAD = 1 KẾT NỐI (NGỒI CHỜ ĐỜ ĐẪN BÊN BẾP)]                     │
│ ┌───────────────────────────────────────────────────────────────────────────────────────┐│
│ │ Khách 1 gọi món ──► Bồi bàn #1 xuống bếp ĐỨNG BẤT ĐỘNG 10 phút chờ nước dùng sôi!     ││
│ │ Khách 2 gọi món ──► Bồi bàn #2 xuống bếp ĐỨNG BẤT ĐỘNG 10 phút...                     ││
│ │   • 10.000 khách cần 10.000 bồi bàn -> Tốn 10.000 phòng nghỉ (Stack + Kernel struct). ││
│ │   • Quản lý chạy qua lại nhắc từng người (Context Switch) mệt hơn cả nấu ăn!          ││
│ └───────────────────────────────────────────────────────────────────────────────────────┘│
│                                                                                          │
│ [2. BẤT ĐỒNG BỘ TOKIO + EPOLL: ÍT NHÂN VIÊN + BẢNG ĐÈN BẾP + THẺ RUNG WAKER]             │
│ ┌──────────────────────────────────────────────────────────────────────────────────────┐ │
│ │ 1. Khách gọi đồ ──► Nhân viên ghi phiếu lệnh (khởi tạo `Future` lười biếng).         │ │
│ │ 2. Bếp chưa xong (`WouldBlock`) ──► Phát THẺ RUNG ghi mã bàn (`cx.waker()`) rồi      │ │
│ │    người pha chế quay ra nhận ngay đơn tiếp theo (`Poll::Pending`).                  │ │
│ │ 3. Hàng nghìn đơn đang ủ trà nằm gọn trên kệ giấy (mỗi phiếu chỉ vài trăm byte)!     │ │
│ │ 4. Lò đun hoàn tất ──► Bảng trung tâm `epoll` nháy đèn đúng mã số thẻ rung (`wake`)! │ │
│ │ 5. Nhân viên nhấc đúng phiếu đó giao cốc (`Poll::Ready`) — không hỏi dò từng bàn!    │ │
│ └──────────────────────────────────────────────────────────────────────────────────────┘ │
└──────────────────────────────────────────────────────────────────────────────────────────┘
```

1. **Quán phở truyền thống (`1 OS Thread = 1 Kết nối`)**: Mỗi khi một khách bước vào quán, quản lý tuyển riêng một bồi bàn chỉ để đứng cạnh duy nhất chiếc bàn đó. Khi khách gọi một bát phở cần hầm xương trong vài trăm mili-giây (tương đương độ trễ mạng RTT hoặc truy vấn cơ sở dữ liệu), người bồi bàn không được phép phục vụ bàn khác mà phải đứng bất động chờ trước quầy bếp. Với `100` bàn, quán cần `100` nhân viên mặc đồng phục chiếm chật kín hành lang (ngốn bộ nhớ ngăn xếp và cấu trúc quản lý nhân). Khi có `10.000` khách chỉ ngồi nhâm nhi trò chuyện mà thỉnh thoảng mới gọi thêm trà đá (tương tự kết nối WebSocket nhàn rỗi), phần lớn đội ngũ bồi bàn chỉ đứng ngủ gật, còn người quản lý kiệt sức vì chạy xoay vòng kiểm tra xem ai vừa mở miệng.
2. **Quán cà phê thẻ rung chuẩn Tokio (`Reactor` + `Future` + `Waker` + `Work-Stealing`)**: Cửa hàng chỉ thuê đúng `4` nhân viên thu ngân chuyên nghiệp tương ứng với `4` nhân CPU vật lý của máy chủ.
   - **Phiếu gọi đồ chưa pha (`Future`)**: Khi khách đặt trà sữa, thu ngân không tự động đứng chờ trà chín; họ tạo một phiếu trạng thái ghi rõ món cần làm (`Bước 1: ủ trà`, `Bước 2: thêm trân châu`). Bản thân tờ phiếu nằm gọn trên kệ gỗ chỉ tốn vài chục đến vài trăm byte (thay vì cả một nhân viên đứng chờ!).
   - **Bảng đèn trung tâm của nhà bếp (`epoll` / `EpollReactor`)**: Thay vì cử nhân viên cứ mỗi phần nghìn giây lại chạy vào bếp hỏi *"Xong chưa? Xong chưa?"* (làm nóng ran CPU kiểu busy-polling), thu ngân đăng ký mã đơn hàng lên bảng điều khiển trung tâm của nhà bếp (`epoll_ctl`) và đi ngủ nếu mọi khách đều đang chờ (`epoll_wait` hoặc `thread::park`).
   - **Tiếng kêu của thẻ rung (`Waker`)**: Ngay khoảnh khắc bếp đun xong hoặc gói tin từ card mạng vừa cập bến qua DMA, bảng điều khiển bếp phát đúng tín hiệu đánh thức (`waker.wake()`), đưa phiếu đơn đó vào khay việc sẵn sàng chạy của nhân viên thu ngân. Nếu nhân viên số `1` đang bận pha một mẻ quá tải gồm nhiều đơn nối tiếp, nhân viên số `2` rảnh tay sẽ bước sang **cắp bớt một nửa số phiếu ở đầu hàng đợi** về quầy mình pha giúp (**Work-Stealing**).

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Luồng Hệ điều hành so với Tác vụ Bất đồng bộ & Nút thắt C10K/C1M

Để không rơi vào ngộ nhận rằng *"luồng hệ điều hành lúc nào cũng chậm"* hoặc *"async luôn nhanh hơn đa luồng"*, một kỹ sư hệ thống cần nhìn thẳng vào hai phép đo vật lý trong nhân hệ điều hành (chi tiết kiến trúc bộ nhớ ảo xem thêm ở [Chương 64](./chuong_64.md)):

1. **Ngân sách bộ nhớ của OS Thread vs Async Task**:
   - Khi bạn gọi `std::thread::spawn` trên Linux x86-64, thư viện chuẩn thường cấp sẵn một vùng ngăn xếp ảo kích thước mặc định khoảng `2 MiB` (trên một số cấu hình hoặc ngôn ngữ lên tới `8 MiB`). Nhờ cơ chế cấp phát lười (*demand paging*), nhân Linux chưa cấp RAM vật lý cho đủ `2 MiB` ngay lúc khởi tạo; nó chỉ ánh xạ trang `4 KiB` khi ngăn xếp thực sự chạm tới. Tuy nhiên, mỗi luồng vẫn bắt buộc tiêu tốn một khung ngăn xếp tối thiểu đã chạm, trang bảo vệ (*guard page*), vùng lưu trữ cục bộ của luồng (*TLS*), cùng cấu trúc mô tả tiến trình/luồng trong nhân (`task_struct`, ngăn xếp nhân riêng kích thước `8–16 KiB`). Thực tế khi duy trì `100.000` kết nối đồng thời có bộ đệm đọc ghi trên ngăn xếp, mức RAM vật lý cam kết dễ vượt ngưỡng `6 GiB` trở lên.
   - Ngược lại, một tác vụ bất đồng bộ trong Rust không sở hữu ngăn xếp thực riêng. Toàn bộ các biến cần sống sót qua các điểm tạm dừng `.await` được trình biên dịch đóng gói gọn thành một kiểu liệt kê `enum` có kích thước cố định biết trước tại thời điểm biên dịch. Trong crate `ch49`, kích thước tĩnh của `CompositeAsyncTask` chỉ là **`72` byte** (cộng thêm phần tiêu đề quản lý tác vụ của runtime khoảng `128` byte, tổng cộng chưa tới `200` byte mỗi kết nối!). Khi nhân với `100.000` kết nối đồng thời (`WorkloadCapacitySpec`), tổng dung lượng bộ nhớ của toàn bộ hệ thống bất đồng bộ chỉ vào khoảng `19 MiB` — tiết kiệm hàng trăm lần so với mô hình luồng đồng bộ.
2. **Chi phí Hoán đổi Ngữ cảnh (*Context Switch*) vs Nhảy Trạng thái Không gian Người dùng**:
   - Chuyển đổi giữa hai luồng OS đòi hỏi bẫy vào chế độ nhân (*kernel mode trap*), lưu và khôi phục hàng chục thanh ghi đa dụng và thanh ghi dấu phẩy động (`AVX`/`NEON`), thay đổi thanh ghi trang nhớ (nếu khác tiến trình), và gián tiếp làm ô nhiễm bộ đệm lệnh/dữ liệu CPU — tiêu tốn từ vài trăm nano-giây đến vài micro-giây mỗi lượt, chưa kể bộ lập lịch nhân (*CFS / EEVDF*) không thể đoán trước mối quan hệ dữ liệu giữa các luồng ứng dụng.
   - Chuyển đổi giữa hai `Future` trên cùng một luồng công nhân Tokio thực chất chỉ là **một lời gọi hàm thông thường** (`fut.as_mut().poll(&mut cx)`) kết hợp câu lệnh `match` trên trường thẻ định danh (`discriminant`) của `enum` máy trạng thái: không cần chuyển chế độ nhân, không bẫy ngắt phần cứng, giữ nguyên nóng dữ liệu trên bộ đệm L1/L2 của nhân CPU.
3. **Khi nào KHÔNG nên dùng Async?** Nếu bài toán của bạn là tính toán thuần CPU nặng (*CPU-bound*: nén video, băm mật khẩu, nhân ma trận lớn) trên một số ít luồng bằng số nhân phần cứng, đa luồng song song (như `std::thread::scope` hoặc `rayon`) sẽ cho thông lượng tốt hơn vì không gánh chi phí bọc `Future` hay phân phối `Waker`. Async tỏa sáng khi hệ thống có **tỷ lệ I/O chờ đợi cao (*I/O-bound*)** với hàng nghìn đến hàng triệu luồng chờ đồng thời.

---

### 2. Đa dồn kênh I/O tầng Nhân: `epoll`, `Level-Triggered (LT)` vs `Edge-Triggered (ET)`

Trước khi xuất hiện `epoll` (Linux `2.5.44`), `kqueue` (macOS/FreeBSD) và `IOCP` (Windows), các máy chủ Unix dùng lời gọi hệ thống `select` hoặc `poll`. Nhược điểm chí mạng của `select` và `poll` là độ phức tạp $O(N)$ cho mỗi lần gọi: mỗi khi ứng dụng muốn kiểm tra xem socket nào có dữ liệu mới, nó phải chép toàn bộ mảng `100.000` bộ mô tả tệp (*file descriptor — fd*) từ không gian người dùng xuống nhân hệ điều hành, và nhân phải quét tuần tự từ đầu tới cuối danh sách dù thực tế chỉ có `3` socket vừa nhận được gói tin!

Cơ chế **`epoll`** đảo ngược hoàn toàn cấu trúc dữ liệu này về độ phức tạp $O(1)$ cho mỗi sự kiện sẵn sàng bằng cách lưu bảng theo dõi trực tiếp bên trong nhân Linux qua ba lời gọi hệ thống (mô phỏng trung thực trong mô-đun `reactor` của `ch49`):

1. **`epoll_ctl(EPOLL_CTL_ADD / MOD / DEL)`**: Đăng ký, sửa đổi cờ quan tâm (`Interest::READABLE`, `Interest::WRITABLE`) hoặc gỡ bỏ một `EventToken` (đại diện cho `fd`) vào cây đỏ-đen (*Red-Black Tree*) bên trong nhân. Việc này chỉ làm một lần khi kết nối mới mở hoặc đóng, thay vì lặp đi lặp lại mỗi vòng lặp.
2. **Danh sách Sẵn sàng (*Ready List — `rdllist`*)**: Khi card mạng nhận khung dữ liệu và DMA chép vào vùng đệm `sk_buff` của nhân (`push_kernel_rx`), hàm gọi lại (*callback*) của trình điều khiển mạng lập tức gắn socket tương ứng vào danh sách `rdllist` của `epoll`.
3. **`epoll_wait(max_events)`**: Luồng Reactor ngủ yên với mức tiêu thụ CPU bằng không cho tới khi `rdllist` khác rỗng (hoặc hết thời gian chờ), sau đó nhân chỉ trả về **đúng danh sách con những socket đang sẵn sàng** (thay vì quét toàn bộ `100.000` socket).

Điểm phân tách kỹ sư hệ thống thực thụ với người mới dùng thư viện nằm ở việc phân biệt **hai chế độ kích hoạt sự kiện** của `epoll` (mà `mio` và Tokio chọn `EdgeTriggered` làm mặc định trên Linux):

```text
SO SÁNH CƠ CHẾ EPOLL LEVEL-TRIGGERED (LT) VS EDGE-TRIGGERED (ET) TRONG `EpollReactor`
──────────────────────────────────────────────────────────────────────────────────────────
Tình huống: Kernel đẩy 8 byte "12345678" vào rx_buffer; ứng dụng chỉ đọc 3 byte ("123").

[A] LEVEL-TRIGGERED (`EPOLLLT` — Kích hoạt theo mức tồn tại dữ liệu)
  push_kernel_rx("12345678") ──► rx_buffer: [1 2 3 4 5 6 7 8] (len = 8 > 0)
  1. epoll_wait() ──► Báo READY (vì rx_buffer != rỗng).
  2. try_read(3)  ──► Đọc "123", trong rx_buffer vẫn còn "45678".
  3. epoll_wait() ──► TIẾP TỤC BÁO READY! (Vì mức dữ liệu trong đệm vẫn > 0).
     (Ưu điểm: Dễ lập trình, không sợ đọc thiếu; Nhược điểm: Tốn syscall báo lặp nếu chưa kịp đọc.)

[B] EDGE-TRIGGERED (`EPOLLET` — Kích hoạt theo sườn tăng: rỗng -> có dữ liệu)
  push_kernel_rx("12345678") ──► rx_buffer: [1 2 3 4 5 6 7 8] | edge_read_armed = true
  1. epoll_wait() ──► Báo READY 1 LẦN DUY NHẤT và lập tức đặt edge_read_armed = false!
  2. ❌ LỖI KINH ĐIỂN: Chỉ gọi try_read(3) lấy "123" rồi quay ngay về epoll_wait():
     rx_buffer vẫn còn "45678", NHƯNG edge_read_armed == false -> epoll_wait() TRẢ RỖNG!
     ==> 5 BYTE "45678" NẰM CHẾT ĐÓI VĨNH VIỄN cho tới khi có gói tin mới đến tạo sườn mới!
  3. ✅ QUY TẮC BẮT BUỘC CỦA EPOLLET (`drain_until_would_block`):
     Luôn mở socket ở chế độ `O_NONBLOCK` và đọc lặp trong `loop` cho tới khi gặp `WouldBlock`!
```

Tại sao Tokio (`mio`) chấp nhận độ khắt khe của `EdgeTriggered`? Bởi vì khi hàng chục nghìn socket hoạt động cùng lúc, chế độ `LevelTriggered` khiến mọi luồng gọi `epoll_wait` bị đánh thức lặp đi lặp lại nếu ứng dụng chưa kịp tiêu thụ hết dữ liệu ở nhịp trước (*thundering herd* nhẹ hoặc lãng phí vòng quay). Chế độ `EdgeTriggered` bảo đảm nhân chỉ phát thông báo đúng một lần tại thời điểm dữ liệu mới cập bến hoặc `EPOLL_CTL_MOD` được gọi lại (`epoll_ctl_mod_rearms_edge_when_data_buffered`), đổi lại tầng trình điều khiển I/O bất đồng bộ (như `AsyncSocketReadFuture`) phải liên tục đọc cho đến khi gặp `RuntimeError::WouldBlock` thì mới đăng ký `Waker` và trả `Poll::Pending`.

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Một dịch vụ nhận thông điệp TCP dài `4.096` byte thông qua bộ phản ứng `EpollReactor` chạy ở chế độ `TriggerMode::EdgeTriggered`. Để tiết kiệm bộ nhớ, tác vụ đọc chỉ gọi `try_read(token, 1024, Some(cx.waker()))` **một lần** mỗi khi được đánh thức, xử lý `1.024` byte đầu tiên rồi trả về `Poll::Pending` chờ `epoll_wait` gọi lại cho `3.072` byte còn lại. Hỏi điều gì sẽ xảy ra nếu máy khách gửi trọn `4.096` byte trong một gói tin duy nhất rồi im lặng chờ máy chủ phản hồi?

- **Phân tích**:
  1. Hệ thống sẽ rơi vào **bế tắc treo vĩnh viễn (*Deadlock / Edge-Triggered Starvation*)**!
  2. Khi `4.096` byte vào tới bộ đệm nhận của nhân, cờ `edge_read_armed` bật lên `true` và `epoll_wait` phát ra đúng một sự kiện sẵn sàng đọc (đồng thời xóa `edge_read_armed` về `false`). Tác vụ đọc lấy ra `1.024` byte đầu, bỏ lại `3.072` byte vẫn đang nằm trong `rx_buffer`. Do `try_read` lần đó thành công chứ không gặp `WouldBlock`, tác vụ thậm chí không đạt tới nhánh đăng ký `Waker` cho phần dữ liệu đang chờ sẵn, mà giả sử nó có đăng ký `Waker` rồi quay về `epoll_wait` thì `edge_read_armed` vẫn đang là `false` vì không có gói tin mới nào chuyển trạng thái đệm từ rỗng sang có!
  3. **Cách sửa duy nhất**: Với `EdgeTriggered`, bên đọc bắt buộc phải vòng lặp đọc hết mọi byte hiện có cho tới khi `try_read` trả về **`Err(RuntimeError::WouldBlock)`** (như hàm `drain_until_would_block` trong `ch49`) — chỉ tại ranh giới `WouldBlock` đó ta mới được phép lưu `Waker` và nhả quyền trả về `Poll::Pending`.
</details>

---

### 3. Bản chất `Future`, Chuỗi `.await?` & Máy Trạng thái Tự Tham chiếu (`Pin`)

Khác với `Promise` trong JavaScript hay `Task` trong C# — vốn **háo hức (*eager*)** bắt đầu chạy ngay tại khoảnh khắc được khởi tạo — một `Future` trong Rust tuân theo mô hình **kéo lười biếng (*poll-based lazy model*)**:

```rust
use std::pin::Pin;
use std::task::{Context, Poll};

pub trait Future {
    type Output;
    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output>;
}
```

Gọi một hàm `async fn fetch_record()` không thực thi bất kỳ dòng lệnh nào bên trong thân hàm; nó chỉ trả về một giá trị thực thi `Future` đang nằm im ở trạng thái khởi đầu (*Unresumed*). Chỉ khi có một Executor (như `MiniTokioRuntime`) đưa `Future` đó vào khung ghim `Pin` và gọi phương thức `.poll(&mut cx)`, máy trạng thái mới tiến thêm một đoạn cho tới điểm tạm dừng kế tiếp hoặc tới khi hoàn tất với `Poll::Ready(value)`.

> **`Future` trong bức tranh đại số của Chương 19 — vì sao `.await?` bóc hai lớp hộp cùng lúc**
>
> Kế thừa trực tiếp bảng đối chiếu ở [Chương 19](./chuong_19.md), cả ba kiểu hộp chuẩn mực trong Rust đều chia sẻ cùng một cấu trúc nối tiếp phụ thuộc (*Monad*):
>
> | Ngữ cảnh (hộp) | Ý nghĩa ngữ cảnh | Phép nối tiếp nội tại | Thời điểm đánh giá |
> |---|---|---|---|
> | `Option<T>` | Giá trị có thể rỗng | `?` hoặc `.and_then(...)` | Háo hức (đã có kết quả) |
> | `Result<T, E>` | Giá trị có thể thất bại | `?` hoặc `.and_then(...)` | Háo hức (đã có kết quả) |
> | `Future<Output = T>` | Giá trị sẽ hoàn tất ở tương lai | `.await` | **Lười biếng** (chỉ chạy khi bị `poll`) |
>
> Khi một hàm bất đồng bộ khai báo `async fn handle(id: u64) -> Result<Invoice, SystemError>`, kiểu trả về thực chất sau khi trình biên dịch hạ tầng là `impl Future<Output = Result<Invoice, SystemError>>` — tức là **hai chiếc hộp lồng vào nhau**:
>
> ```rust
> struct User;
> struct Order;
> struct Invoice;
> struct SystemError;
> async fn find_user(_id: u64) -> Result<User, SystemError> { Ok(User) }
> async fn find_orders(_u: &User) -> Result<Vec<Order>, SystemError> { Ok(vec![]) }
> fn build_invoice(_o: &[Order]) -> Invoice { Invoice }
>
> async fn handle(id: u64) -> Result<Invoice, SystemError> {
>     let user = find_user(id).await?;
>     let orders = find_orders(&user).await?;
>     Ok(build_invoice(&orders))
> }
> ```
>
> Tại dòng `find_user(id).await?`, dấu `.await` mở lớp hộp `Future` bên ngoài (tạm dừng máy trạng thái nếu `Poll::Pending`, lấy ra `Result<User, SystemError>` khi `Poll::Ready`), và ngay lập tức toán tử `?` mở tiếp lớp hộp `Result` bên trong để thoát sớm nếu `Err(SystemError)` hoặc gắn giá trị `User` vào biến `user`!

Nhưng tại sao chữ ký của `Future::poll` lại bắt buộc nhận `self: Pin<&mut Self>` thay vì `&mut Self` thông thường? Để trả lời câu hỏi thường gây lúng túng nhất khi học Rust Async này, hãy quan sát quá trình `rustc` hạ cấp (*desugar*) một hàm `async fn` có chứa phép mượn biến cục bộ bắc qua điểm `.await`:

```text
CHUYỂN ĐỔI `async fn` THÀNH MÁY TRẠNG THÁI TỰ THAM CHIẾU & VAI TRÒ CỦA `Pin<&mut Self>`
──────────────────────────────────────────────────────────────────────────────────────────
Mã nguồn viết:
  async fn fetch_and_parse(reactor: &EpollReactor) -> usize {
      let mut buf = [0u8; 32];             // Biến cục bộ nằm TRONG struct máy trạng thái!
      let slice_ref: &mut [u8] = &mut buf; // Con trỏ mượn trỏ NGƯỢC VÀO `buf` cùng struct!
      read_into(slice_ref).await;          // <-- Điểm tạm dừng #1: `slice_ref` sống qua await!
      slice_ref.len()
  }

Máy trạng thái do `rustc` sinh ra (dạng khái niệm):
  enum FetchStateMachine {
      Unresumed { reactor: ... },
      SuspendedAtAwait1 {
          buf: [u8; 32],        // Địa chỉ giả sử 0x1000
          slice_ref: *mut [u8], // ◄── CHỨA ĐỊA CHỈ 0x1000 TRỎ NGƯỢC VÀO CHÍNH NÓ!
      },
      Done,
  }

NẾU `poll(&mut self)` CHO PHÉP DI CHUYỂN (`std::mem::swap(&mut fut1, &mut fut2)`):
  `fut1` dời từ địa chỉ `0x1000` sang `0x2000`, NHƯNG trường `slice_ref` vẫn trỏ tới `0x1000`!
  Lần `poll()` sau đọc qua `slice_ref` ──► CON TRỎ LƠ LỬNG (DANGLING POINTER / UB)!

KHI BỌC TRONG `Pin<&mut Self>` (với `async` generator mang `PhantomPinned`, tức `!Unpin`):
  1. Trong Safe Rust, bạn KHÔNG thể lấy `&mut Self` từ `Pin<&mut Self>` để `mem::swap` hay di chuyển!
  2. Máy trạng thái bắt buộc phải được ghim cố định vị trí bằng `std::pin::pin!(fut)` (trên Stack)
     hoặc `Box::pin(fut)` (trên Heap) trước khi gọi `.poll()`.
  3. Với các struct đơn thuần KHÔNG tự tham chiếu (như `AsyncTimerFuture` chỉ giữ `Instant`/ID),
     Rust tự dẫn xuất `Unpin`, nên `Pin::new(&mut timer)` và `&mut *self` hoàn toàn an toàn 0 chi phí!
```

Điểm thanh lịch tuyệt đối của thiết kế này là bạn đạt được cả hai thế giới: toàn bộ máy trạng thái của chuỗi `.await` lồng nhau được trình biên dịch gộp thành **một khối bộ nhớ liên tục duy nhất** biết kích thước ngay lúc biên dịch (không cấp phát Heap rời rạc cho từng bước `.await` như các `Promise` lồng nhau trong JavaScript hay coroutine trên Heap của Python), mà vẫn giữ nguyên `100%` an toàn bộ nhớ nhờ hệ thống kiểu `Pin` / `Unpin` chặn đứng mọi nguy cơ di chuyển con trỏ tự tham chiếu!

---

### 4. Hợp đồng `Waker`, Chống Mất Tín hiệu (*Lost Wakeup*) & Hủy bỏ An toàn (`Drop`)

Nếu `Future` là tờ phiếu trạng thái thụ động, thì **`Waker`** chính là sợi dây thần kinh nối giữa Bộ phản ứng (`EpollReactor`) và Bộ điều hành (`MiniTokioRuntime`). Mọi cài đặt `Future` bằng tay đều phải tuân thủ **Hợp đồng Bất biến của `Waker`**:

1. **Quy tắc Trả `Poll::Pending`**: Một `Future` *chỉ được phép* trả về `Poll::Pending` nếu nó đã sắp xếp để `cx.waker()` (thuộc lần `poll` gần nhất!) được gọi sau khi sự kiện I/O hoặc điều kiện chờ hoàn tất. Nếu bạn trả về `Poll::Pending` mà quên lưu `cx.waker()` vào Reactor (hoặc tệ hơn là gọi `cx.waker().wake_by_ref()` liên tục vô điều kiện trong mọi nhánh `Pending` như một vòng lặp quay bận đốt `100%` CPU), bạn sẽ rơi vào một trong hai thái cực chết người: treo tác vụ mãi mãi hoặc đốt nóng CPU vô ích.
2. **Quy tắc Cập nhật `Waker` bằng `will_wake`**: Trong vòng đời của một tác vụ bất đồng bộ, `Future` đó có thể bị di chuyển giữa các luồng công nhân (do *Work-Stealing*) hoặc được thăm dò bởi các tổ hợp khác nhau (`select!` / `MiniTokioRuntime`), dẫn tới `cx.waker()` ở lần `poll` thứ hai khác với lần thứ nhất! Do đó, trước khi ghi đè vào khe lưu trữ của Reactor, ta luôn kiểm tra `existing.will_wake(new_waker)` — nếu cùng một `Waker` gốc thì bỏ qua để tránh tốn phép `clone()` tăng bộ đếm tham chiếu nguyên tử `Arc` (`waker_dedup_skipped` trong `ch49`); ngược lại nếu khác thì cập nhật ngay `Waker` mới nhất!
3. **Bất biến Chống Mất Tín hiệu (*Lost Wakeup*) & Chống Đẩy Trùng Hàng Đợi (`TaskNode`)**: Hãy xem xét luồng đa nhân thực tế giữa luồng **Executor** (đang chuẩn bị chạy `poll()`) và luồng **Reactor / Mạng** (vừa nhận được gói tin và gọi `waker.wake()`). Trong `TaskNode` của `ch49`, ta dùng một cờ nguyên tử `queued: AtomicBool` để tránh đẩy cùng một tác vụ vào `ready_queue` nhiều lần nếu `10` gói tin ập tới liên tiếp trước khi tác vụ kịp được lấy ra:

```text
SƠ ĐỒ DẤU VẾT ĐỒNG THỜI (AQUASCOPE CONCURRENCY TRACE): THỨ TỰ `queued` TRONG `TaskNode::poll_once`
──────────────────────────────────────────────────────────────────────────────────────────
❌ CÁCH VIẾT LỖI (Đặt `queued = false` SAU khi gọi `poll()`):
  [Executor Thread]                         [Reactor / NIC Thread]
  1. Lấy Task từ ready_queue (`queued` vẫn = true)
  2. Gọi `fut.poll(&mut cx)` ──► Chưa có dữ liệu!
                                            3. Gói tin tới! Gọi `waker.wake()`:
                                               compare_exchange(false -> true) THẤT BẠI
                                               vì `queued` đang là `true`! -> BỎ QUA PUSH!
  4. `poll()` trả `Pending`.
  5. Executor đặt `queued.store(false)`!
  ══► KẾT QUẢ: Gói tin đã nằm trong đệm, Task KHÔNG nằm trong queue -> TREO VĨNH VIỄN!

✅ CÁCH VIẾT CHUẨN TOKIO & `ch49` (Đặt `queued = false` TRƯỚC khi gọi `poll()`):
  [Executor Thread]                         [Reactor / NIC Thread]
  1. Lấy Task từ ready_queue.
  2. `queued.store(false, Release)` ◄── MỞ CỬA NHẬN WAKE TRƯỚC!
  3. Gọi `fut.poll(&mut cx)` ...
                                            4. Nếu `wake()` nổ giữa lúc `poll()` chạy:
                                               compare_exchange(false -> true) THÀNH CÔNG!
                                               Đẩy lại Task vào `ready_queue` ngay!
  5. `poll()` trả `Pending` -> Executor cất `fut`, vòng sau lấy Task ra poll tiếp ngay!
  ══► KẾT QUẢ: 0 Lost Wakeup! Mọi gói tin đến song song đều được phục vụ chính xác!
```

Bên cạnh đó, một bất biến khóa chết người khác nằm trong `EpollReactor::push_kernel_rx`, `EpollReactor::fire_due_timers` và `JoinSlot::complete`: **luôn nhả `MutexGuard` trước khi gọi `waker.wake()`**. Nếu Reactor giữ khóa nội bộ của nó trong lúc gọi `waker.wake()`, và `Waker` đó (hoặc hàm `wake` tùy biến) lại đọc thông số hay hủy một đăng ký khác trên chính Reactor đó, toàn bộ luồng sẽ tự khóa chết chính mình (*reentrant deadlock*) ngay lập tức — điều đã được kiểm chứng trực tiếp bằng unit test `reactor_drops_mutex_before_invoking_waker_preventing_deadlock` trong `ch49`.

4. **An toàn Hủy bỏ (*Cancellation Safety*) qua `RAII Drop`**: Trong Rust bất đồng bộ, hủy một tác vụ đang chờ (ví dụ nhánh thua trong `SelectTwo` hoặc một `Future` hết hạn *timeout*) đơn giản là **ngừng gọi `poll()` và `drop()` giá trị `Future` đó**. Nhờ nguyên lý RAII ở [Chương 06](./chuong_06.md), `impl Drop for AsyncTimerFuture` tự động gọi `reactor.cancel_timer(reg)` để dọn sạch bộ hẹn giờ mồ côi khỏi `BTreeMap` của Reactor (`timers_cancelled += 1`), tránh rò rỉ bộ nhớ cho những kết nối hết hạn. Tuy nhiên, hãy cẩn trọng với **trạng thái dở dang khi bị hủy**: nếu một hàm bất đồng bộ đã đọc mất một nửa thông điệp ra khỏi bộ đệm cục bộ rồi mới chạm điểm `.await` tiếp theo và bị `select!` hủy đúng tại đó, nửa thông điệp vừa đọc vào biến cục bộ sẽ biến mất cùng khung máy trạng thái bị `drop`! Vì thế trong sản xuất, mọi nhánh đặt trong `tokio::select!` phải thiết kế *cancellation-safe* (giữ trạng thái chưa hoàn tất bên ngoài nhánh `.await`, hoặc dùng các hàm như `read_buf` có con trỏ đệm bền vững).

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Hãy đọc cài đặt dưới đây của một lập trình viên tự viết `TaskNode` và giải thích hai lỗi đồng thời nghiêm trọng ẩn bên trong (không xét lỗi cú pháp):

```rust,ignore
struct BuggyTask {
    fut: Mutex<Pin<Box<dyn Future<Output = ()> + Send>>>,
    queued: AtomicBool,
    queue: Arc<Mutex<VecDeque<Arc<BuggyTask>>>>,
}

impl BuggyTask {
    fn run(self: &Arc<Self>) {
        let mut guard = self.fut.lock().unwrap();
        let waker = Waker::from(Arc::clone(self));
        let mut cx = Context::from_waker(&waker);
        let _ = guard.as_mut().poll(&mut cx);
        self.queued.store(false, Ordering::Release);
    }
}
```

- **Phân tích**:
  1. **Rò rỉ bộ nhớ vĩnh viễn do Chu kỳ Tham chiếu `Arc` (`Reference Cycle`)**: `BuggyTask` giữ trường `queue: Arc<Mutex<VecDeque<Arc<BuggyTask>>>>` — một `Arc` mạnh trỏ ngược lại vào hàng đợi chứa chính `Arc<BuggyTask>`! Khi `Runtime` bị `drop`, chỉ cần còn ít nhất một tác vụ đang nằm trong hàng đợi, bộ đếm mạnh của `queue` vẫn lớn hơn `0`, kéo theo cả `ready_queue` lẫn toàn bộ `BuggyTask` không bao giờ được giải phóng (như chính bài kiểm thử `join_handle_reports_task_cancelled_when_runtime_dropped_early` của `ch49` chứng minh). Giải pháp chuẩn (học ở [Chương 27](./chuong_27.md) và dùng trong `TaskNode` của `ch49`) là biến `queue` thành **`std::sync::Weak<ReadyQueue>`**.
  2. **Hai lỗi đồng thời trong `run()`**:
     - Thứ nhất, `self.queued.store(false, Ordering::Release)` đặt **sau** `.poll(&mut cx)`: nếu một luồng khác hoặc chính `fut` gọi `cx.waker().wake_by_ref()` ngay bên trong `poll()`, phép `compare_exchange(false -> true)` sẽ thấy `queued` vẫn là `true` nên bỏ qua lệnh đẩy vào hàng đợi, và ngay sau đó `run()` lại xóa `queued = false` — gây ra **Lost Wakeup**!
     - Thứ hai, `guard` của `self.fut.lock()` bị **giữ nguyên trong lúc gọi `poll(&mut cx)`**; nếu `fut` tự đánh thức hoặc có kiểm tra trạng thái lại tác vụ trong lúc chạy, luồng đó sẽ tự deadlock trên `Mutex` không tái nhập (*non-reentrant mutex*). Cách đúng trong `ch49` là lấy `fut` ra khỏi `Option`, nhả khóa ngay lập tức, rồi mới gọi `poll`.
</details>

---

### 5. Kiến trúc Điều phối Tokio: Bộ chạy `current_thread`, Ngân sách Cộng tác & Cắp việc Đa nhân (*Work-Stealing*)

Một Tokio Runtime hoàn chỉnh cung cấp hai chế độ kiến trúc rõ rệt, và trong crate `ch49` bạn có thể quan sát trực tiếp lõi thuật toán của cả hai:

1. **Bộ chạy Đơn luồng (`current_thread` — mô hình của `MiniTokioRuntime`)**: Toàn bộ vòng lặp sự kiện, hàng đợi sẵn sàng (`ready_queue`) và bảng `EpollReactor` vận hành gọn trên một luồng duy nhất (không cần chi phí `Send` nếu dùng với `LocalSet`, hoặc cực kỳ nhẹ cho CLI, kiểm thử tất định và vi dịch vụ ghim theo từng nhân kiểu *thread-per-core*). Khi hàng đợi rỗng, bộ chạy gọi `epoll_wait` kiểm tra I/O và ngủ chờ tới hạn đồng hồ kế tiếp (`advance_clock_to_next_timer()` trên đồng hồ ảo trong kiểm thử, hoặc `epoll_wait` có timeout ở nhân OS thật).
2. **Bộ lập lịch Đa nhân Cắp việc (`multi_thread` — mô hình của `WorkStealingScheduler`)**: Khi hệ thống có `N` nhân CPU (ví dụ `4` hoặc `16` worker threads), nếu tất cả dùng chung một hàng đợi `Mutex<VecDeque<Task>>` duy nhất, tranh chấp khóa (*lock contention*) trên hàng đợi trung tâm sẽ bóp nghẹt thông lượng khi hàng triệu tác vụ thức dậy liên tục. Giải pháp của Tokio là trang bị cho **mỗi nhân công nhân một hàng đợi cục bộ riêng (`local`)** kết hợp với ba cơ chế tinh xảo được mô phỏng chính xác trong `WorkStealingScheduler`:

```text
KIẾN TRÚC BỘ LẬP LỊCH CẮP VIỆC (WORK-STEALING SCHEDULER) CỦA TOKIO & `ch49`
──────────────────────────────────────────────────────────────────────────────────────────
                     [ Global Injector Queue ] (Hàng đợi toàn cục)
                        ▲                 │
      spawn từ ngoài ───┘                 │ Cứ mỗi 61 ticks kiểm tra trước
                                          ▼ (tránh bỏ đói tác vụ toàn cục!)
  ┌───────────────────────────┐       ┌───────────────────────────┐
  │ Worker 0                  │       │ Worker 1 (Đang rỗi!)      │
  │  ┌─────────────────────┐  │       │  ┌─────────────────────┐  │
  │  │ LIFO Slot (L1 hot!) │  │       │  │ LIFO Slot: [Trống]  │  │
  │  └─────────────────────┘  │       │  └─────────────────────┘  │
  │  local: [1, 2, 3, 4 | 5]  │       │  local: [Trống]           │
  │          ▲            ▲   │       │         ▲                 │
  │  Thief   │  Chủ nhân  │   │       │         │                 │
  │  cắp 1/2 │  lấy LIFO  │   │       │         │                 │
  │  (FIFO)  │ (`pop_back`)   │       │         │                 │
  └──────────┼────────────────┘       └─────────┼─────────────────┘
             └────── cắp `[1, 2, 3]` sang ──────┘
             (cài đặt ở `step_worker`: đẩy 2..3 vào local, chạy 1 ngay!)
```

- **Ô nóng `lifo_slot` (Tối ưu hóa tính cục bộ bộ nhớ đệm CPU)**: Khi Tác vụ A gửi một thông điệp qua kênh `mpsc` (xem [Chương 50](./chuong_50.md)) đánh thức Tác vụ B trên cùng nhân CPU, khả năng rất cao dữ liệu thông điệp vừa chạm của B đang nằm nóng hổi ngay trên bộ nhớ đệm L1/L2 của nhân đó. Thay vì đẩy B xuống tận cuối hàng đợi (chờ `100` tác vụ khác chạy xong mới tới lượt làm nguội sạch cache), Worker đặt B vào `lifo_slot` để chạy **ngay ở nhịp tiếp theo**! Để phòng ngừa hai tác vụ đánh thức qua lại nhau vĩnh viễn làm đói phần còn lại của hàng đợi (*LIFO starvation*), một khe `lifo_slot` chỉ chứa `1` phần tử: nếu đã có phần tử cũ đang chờ mà phần tử mới muốn vào, phần tử cũ bị đẩy xuống đuôi `local` (cơ chế *eviction*) và bị chặn bởi ngân sách cộng tác `CoopBudget`.
- **Chu kỳ kiểm tra Hàng đợi Toàn cục (`GLOBAL_QUEUE_INTERVAL = 61`)**: Vì Worker ưu tiên `lifo_slot` và `local.pop_back()` nhằm tránh tranh chấp khóa trên `GlobalQueue`, nếu hàng đợi cục bộ liên tục có việc mới được sinh ra, các tác vụ được đẩy từ bên ngoài vào `GlobalQueue` có thể bị bỏ quên vô thời hạn. Do đó, cứ mỗi `61` nhịp (`ticks.is_multiple_of(interval)`), Worker bắt buộc kiểm tra `GlobalQueue` **trước** khi sờ tới `lifo_slot` hoặc `local`!
- **Cắp một nửa hàng đợi từ nạn nhân (`FIFO Steal` vs `LIFO Pop`)**: Chủ nhân lấy việc ở **cuối** (`pop_back` — tác vụ mới nhất, nóng cache nhất), còn kẻ cắp rỗi việc rà soát các nhân khác và cắp **một nửa (`ceil(len / 2)`) số tác vụ ở đầu** (`pop_front` — tác vụ cũ nhất, giúp giảm đụng độ với chủ nhân và chia đôi tải chỉ bằng một lượt cắp thay vì đi cắp lẻ từng tác vụ).

3. **Ngân sách Cộng tác (`CoopBudget` — chống độc chiếm Executor)**: Một `Future` viết cẩu thả (ví dụ một stream không bao giờ trả `Poll::Pending` mà luôn có dữ liệu sẵn sàng đọc trên bộ đệm bộ nhớ) sẽ kéo vòng lặp `while let Some(item) = stream.next().await` chạy liên tục không bao giờ trả `Poll::Pending` về cho `MiniTokioRuntime`! Để ngăn lỗi này, từ Tokio `0.2.14`, mọi tài nguyên của Tokio chia sẻ một bộ đếm ngân sách ẩn (`128` thao tác mỗi lượt gọi `poll`). Khi hết `128` bước mà tác vụ chưa nhường, tài nguyên chủ động đánh thức `cx.waker().wake_by_ref()` và trả về `Poll::Pending` nhường luồng cho các tác vụ đồng cấp (như `CooperativeCounterTask` trong `ch49` kiểm chứng: tác vụ anh em chen vào chạy giữa chừng thay vì chờ `heavy` xử lý xong hết mới tới lượt!).
4. **Cách ly công việc chặn (*Blocking Offload*)**: Mọi tác vụ CPU nặng hoặc thư viện I/O đồng bộ chặn (như `std::fs` trên tệp lớn, `bcrypt`, giải nén video, hay driver C đồng bộ) **tuyệt đối không** được chạy trực tiếp trên luồng Worker async; trong Tokio thực tế chúng phải chuyển sang bể luồng chuyên biệt `tokio::task::spawn_blocking` (hoặc `rayon`), nơi được phép chặn tự do mà không làm đông cứng vòng lặp `epoll`.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Một kỹ sư triển khai máy chủ HTTP bất đồng bộ bằng Tokio (cấu hình `4` luồng worker mặc định) gặp hiện tượng lạ: thỉnh thoảng cứ khoảng một phút lại có một đợt toàn bộ các API nhẹ (vốn phản hồi trong `1 ms`) đồng loạt vọt độ trễ lên `800 ms`, mặc dù CPU tổng thể chỉ ở mức `25%` (`1` trên `4` nhân bận). Khi rà soát mã nguồn, bạn phát hiện hai đoạn sau chạy trên các tác vụ `tokio::spawn`:

1. Đoạn A:
   ```rust,ignore
   let mut guard = cache_mutex.lock().unwrap(); // std::sync::Mutex
   let fresh = fetch_upstream_over_http(&client).await?;
   guard.insert(key, fresh);
   ```
2. Đoạn B:
   ```rust,ignore
   loop {
       if let Ok(frame) = local_ring_buf.try_recv() {
           handle_frame(frame); // luôn có dữ liệu liên tục 100.000 khung/giây!
       }
   }
   ```

Hãy chỉ rõ cả **hai lỗ hổng kiến trúc** trong Đoạn A và Đoạn B (bao gồm lỗi biên dịch tiềm ẩn ở Đoạn A nếu `guard` là `std::sync::MutexGuard`) và cách sửa chuẩn mực:

- **Phân tích**:
  1. **Đoạn A — Giữ `std::sync::MutexGuard` bắc qua điểm `.await`**:
     - Thứ nhất, `std::sync::MutexGuard` **không cài đặt `Send`** (`!Send`), vì trên nhiều hệ điều hành việc mở khóa phải do đúng luồng đã khóa thực hiện, trong khi `tokio::spawn` có thể chuyển tác vụ sang luồng khác sau `.await` (*Work-Stealing*). Do đó trình biên dịch thường chặn ngay bằng lỗi `future cannot be sent between threads safely`! Nếu bọc trong runtime đơn luồng (`spawn_local`) hoặc chuyển kiểu sai cách để lọt qua được, hậu quả còn tồi tệ hơn: tác vụ 1 ôm chặt `Mutex` suốt lúc chờ mạng `fetch_upstream_over_http`, khiến bất kỳ tác vụ nào khác trên bất kỳ luồng công nhân nào gọi `cache_mutex.lock()` đều bị **chặn đứng cả luồng hệ điều hành**, làm nghẽn toàn bộ bể luồng worker hoặc gây **deadlock** tức thì nếu hai tác vụ nằm trên cùng một luồng!
     - **Cách sửa**: Hoặc thu hẹp phạm vi khóa để đọc nhanh, **nhả `guard` trước `.await`**, gọi HTTP không giữ khóa, rồi mới khóa lại một tích tắc để `guard.insert(...)`; hoặc nếu thực sự bắt buộc phải giữ khóa xuyên qua điểm `.await`, chuyển sang dùng khóa nhận thức bất đồng bộ `tokio::sync::Mutex`.
  2. **Đoạn B — Vòng lặp bận (`Busy Loop`) thiếu điểm nhường cộng tác (`CoopBudget` / `yield_now`)**:
     - `loop` trong Đoạn B không có bất kỳ `.await` nào cả! Trên một hệ thống đa nhiệm cộng tác, `poll()` của tác vụ B không bao giờ trả về `Poll::Pending` cho đến khi `try_recv()` rỗng — nếu hàng đợi luôn đầy, nó **chiếm chết `1` trong `4` luồng worker (`25%` CPU)**, khiến hàng trăm tác vụ khác không may nằm chung hàng đợi cục bộ của worker đó phải chờ bị cắp việc hoặc chết đói nếu rơi vào `spawn_local`!
     - **Cách sửa**: Bổ sung bộ đếm ngân sách cộng tác `CoopBudget` (sau mỗi `N` khung hình, gọi `tokio::task::yield_now().await` hoặc `YieldOnceFuture` để trả quyền về Executor một nhịp), hoặc dùng kênh bất đồng bộ chuẩn (`tokio::sync::mpsc::Receiver::recv().await`) vốn đã tích hợp sẵn `coop` budget!
</details>

---

### 6. Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

Bảng dưới đây đối chiếu trực diện cách triển khai mô hình đồng thời bất đồng bộ và vòng lặp sự kiện giữa **C/C++**, **Python / JavaScript / Go**, và **Rust 2024**:

| Khía cạnh kỹ thuật | `C / C++` | `Python / JavaScript / Go` | `Rust 2024` |
|---|---|---|---|
| **Mô hình Coroutine / Stack** | C thuần dùng callback thủ công hoặc `libuv`; C++20 coroutines là *stackless* nhưng cấp phát frame trên Heap theo mặc định (trừ khi *HALO* tối ưu được). | JS (`Promise`) & Python (`asyncio`) cấp phát đối tượng coroutine trên Heap + GC; **Go** dùng *goroutine* có ngăn xếp co giãn riêng (`stackful`, khởi đầu `~2 KiB`). | **Stackless `enum` State Machine không cấp phát ngầm**: toàn bộ các bước `.await` gộp thành một cấu trúc tĩnh biết kích thước khi biên dịch; chỉ cấp phát `1` lần khi `spawn` vào runtime. |
| **Bộ đa dồn kênh tầng Nhân** | Tự gọi `epoll_ctl` / `epoll_wait` hoặc qua `libev`/`Boost.Asio`: lập trình viên tự lo vòng đời con trỏ `void* user_data` (dễ gặp *Use-After-Free* khi đóng socket). | JS dùng `libuv`, Python dùng `selectors` (`epoll`/`kqueue`), Go tích hợp **netpoller** ẩn trong runtime (không cần từ khóa `async/await`). | **`mio` + Tokio Reactor**: hợp đồng mượn/sở hữu và `Waker` bảo đảm không bao giờ truy cập con trỏ socket đã bị `Drop`. |
| **Cơ chế Hủy bỏ (*Cancellation*)** | Hủy yêu cầu giữa chừng trong C/C++ rất dễ rò rỉ bộ đệm DMA hoặc quên gỡ timer nếu không theo dõi cẩn thận mọi nhánh thoát. | JS dùng `AbortController`, Python dùng `CancelledError` (ngoại lệ ném tại `await`), Go dùng `context.Context` (phải kiểm tra `<-ctx.Done()` thủ công). | **Hủy bằng `Drop` (RAII)**: ngừng `poll()` và `drop(fut)` tự động kích hoạt giải phóng mọi tài nguyên, hủy timer trong Reactor tức thời không cần ngoại lệ. |
| **Chống chia sẻ dữ liệu không an toàn qua `.await`** | C++20 coroutine không ngăn giữ con trỏ thô hay `std::mutex` lock qua `co_await`; dễ gặp data race hoặc deadlock thầm lặng. | JS đơn luồng (an toàn trong 1 event loop nhưng không tận dụng đa nhân trực tiếp); Go cho phép mọi goroutine chia sẻ bộ nhớ tự do (cần `-race` kiểm tra khi chạy). | **Biên dịch chặn từ gốc**: `std::sync::MutexGuard` và `Rc<T>` mang thuộc tính `!Send`, bị từ chối ngay khi biên dịch nếu giữ sống qua `.await` trong tác vụ `Send`! |
| **Tính Công bằng & Đa nhiệm** | Vòng lặp tự viết dễ bị một callback nặng làm treo toàn bộ bộ lặp sự kiện. | Go (`Go 1.14+`) có cơ chế ngắt cưỡng bức bất đồng bộ (*asynchronous preemption*) bằng tín hiệu OS; JS/Python hoàn toàn cộng tác (chỉ nhường ở `await`). | **Đa nhiệm cộng tác + `CoopBudget`**: tách rõ khối chặn sang `spawn_blocking` và tự nhường sau `128` đơn vị thao tác ở các tác vụ I/O liên tục. |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Giữ `std::sync::Mutex` hoặc gọi hàm chặn OS trên luồng async**:
   - ❌ **Đối mẫu**: Giữ biến `let guard = state.lock().unwrap();` xuyên qua một lời gọi mạng `.await`, hoặc gọi `std::thread::sleep` / `std::fs::read` trực tiếp bên trong `async fn`.
   - ✅ **Chuẩn mực**: Rút gọn phạm vi `{ let guard = state.lock().unwrap(); ... }` để **nhả khóa hoàn toàn trước mọi `.await`** (hoặc dùng `tokio::sync::Mutex` khi thật sự cần giữ qua `.await`), và đẩy tác vụ chặn CPU/đĩa sang bể luồng chuyên biệt.
2. **Gọi `cx.waker().wake_by_ref()` vô điều kiện khi trả `Poll::Pending`**:
   - ❌ **Đối mẫu**: Khi dữ liệu chưa sẵn sàng, gọi ngay `cx.waker().wake_by_ref(); return Poll::Pending;` bên trong hàm `Future::poll` của một bộ hẹn giờ hoặc socket — biến vòng lặp sự kiện thành **vòng quay bận đốt `100%` CPU**!
   - ✅ **Chuẩn mực**: Chỉ đăng ký `cx.waker()` (có lọc trùng bằng `will_wake`) vào bộ phản ứng (`EpollReactor`) và để luồng Reactor thức dậy đánh thức đúng lúc khi có sự kiện I/O hoặc hết hạn đồng hồ; chỉ tự `wake_by_ref()` trong trường hợp cố ý nhường `1` nhịp (`YieldOnceFuture` / `CoopBudget`).
3. **Đọc dở dang dưới chế độ `EdgeTriggered` (`EPOLLET`)**:
   - ❌ **Đối mẫu**: Thấy `epoll_wait` báo có sự kiện đọc liền gọi `try_read` đúng một lần rồi thoát ra chờ `epoll_wait` lần sau, bỏ mặc phần dữ liệu còn kẹt trong bộ đệm nhân.
   - ✅ **Chuẩn mực**: Luôn rút cạn bộ đệm không chặn trong vòng lặp cho tới khi gặp **`Err(RuntimeError::WouldBlock)`** (`drain_until_would_block`), lúc đó mới đăng ký `Waker` và trả `Poll::Pending`.
4. **Tạo chu kỳ tham chiếu `Arc` giữa `TaskNode` và `ReadyQueue` hoặc giữ `Mutex` khi gọi `wake()`**:
   - ❌ **Đối mẫu**: Cho mỗi `TaskNode` nắm một `Arc` mạnh trỏ ngược vào `ready_queue` (khiến runtime bị `drop` mà các tác vụ chưa chạy vẫn rò rỉ vĩnh viễn trên Heap), hoặc gọi `waker.wake()` khi vẫn đang ôm `MutexGuard` của Reactor.
   - ✅ **Chuẩn mực**: Dùng **`std::sync::Weak`** cho con trỏ từ `TaskNode` về `ready_queue` (như [Chương 27](./chuong_27.md)), và luôn lấy `Waker` ra ngoài phạm vi `{ ... }` rồi **nhả khóa trước khi gọi `wake()`**.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Trước khi khảo sát toàn bộ kiến trúc bốn mô-đun hoàn chỉnh của crate `ch49`, bạn hãy tự biên dịch và chạy lần lượt `5` thí nghiệm độc lập thuần `std` dưới đây bằng `rustc --edition 2024` để kiểm chứng trực tiếp từng cơ chế cốt lõi:

### Thí nghiệm 1: Tính Lười biếng (`Lazy Future`) & Máy Trạng thái Thủ công

Thí nghiệm này chứng minh hai tính chất nền tảng của `Future`: (a) tạo một `Future` hoàn toàn không thực thi gì cho tới khi được `poll()`, và (b) một máy trạng thái `enum` tự viết tay hoạt động tương đương với mã mà trình biên dịch sinh ra cho chuỗi `.await` tuần tự.

```rust
use std::future::Future;
use std::pin::{Pin, pin};
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};

enum TwoStepMachine {
    Step1 { count: u32 },
    Step2 { acc: u32 },
    Done,
}

impl Future for TwoStepMachine {
    type Output = u32;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<u32> {
        loop {
            match &mut *self {
                Self::Step1 { count } => {
                    if *count < 2 {
                        *count += 1;
                        cx.waker().wake_by_ref();
                        return Poll::Pending;
                    }
                    *self = Self::Step2 { acc: *count * 10 };
                }
                Self::Step2 { acc } => {
                    let res = *acc + 22;
                    *self = Self::Done;
                    return Poll::Ready(res);
                }
                Self::Done => panic!("không được poll sau khi Done"),
            }
        }
    }
}

struct NoopWaker;
impl Wake for NoopWaker {
    fn wake(self: Arc<Self>) {}
}

fn main() {
    let waker = Waker::from(Arc::new(NoopWaker));
    let mut cx = Context::from_waker(&waker);
    // Tạo Future -> CHƯA chạy bước nào (lười biếng!)
    let mut fut = pin!(TwoStepMachine::Step1 { count: 0 });
    assert_eq!(fut.as_mut().poll(&mut cx), Poll::Pending); // count -> 1
    assert_eq!(fut.as_mut().poll(&mut cx), Poll::Pending); // count -> 2
    assert_eq!(fut.as_mut().poll(&mut cx), Poll::Ready(42)); // chuyển Step2 -> Ready(42)
    println!("Thi nghiem 1 OK: size={}B, ket qua=42", std::mem::size_of::<TwoStepMachine>());
}
```

### Thí nghiệm 2: Bộ đánh thức `ThreadWaker` & Ngủ Thật `thread::park()` Không Quay Bận

Thay vì quay vòng `loop { poll(); }` làm nóng CPU, bộ chạy tối giản `park_until_ready` dưới đây cho luồng thực thi ngủ thật bằng `thread::park()` khi gặp `Poll::Pending` và chỉ thức dậy khi luồng bên ngoài gọi `Waker::wake()`.

```rust
use std::future::Future;
use std::pin::{Pin, pin};
use std::sync::{Arc, Condvar, Mutex};
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};

struct ThreadWake(Thread);
impl Wake for ThreadWake {
    fn wake(self: Arc<Self>) {
        self.0.unpark();
    }
}

struct SignalFuture {
    ready: Arc<(Mutex<bool>, Condvar)>,
    slot: Arc<Mutex<Option<Waker>>>,
    registered: bool,
}

impl Future for SignalFuture {
    type Output = &'static str;
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        if *self.ready.0.lock().unwrap() {
            return Poll::Ready("da_thuc_day_nho_unpark");
        }
        if !self.registered {
            self.registered = true;
            *self.slot.lock().unwrap() = Some(cx.waker().clone());
            self.ready.1.notify_one();
        }
        Poll::Pending
    }
}

fn park_until_ready<F: Future>(fut: F) -> (F::Output, usize) {
    let waker = Waker::from(Arc::new(ThreadWake(thread::current())));
    let mut cx = Context::from_waker(&waker);
    let mut pinned = pin!(fut);
    let mut polls = 0;
    loop {
        polls += 1;
        match pinned.as_mut().poll(&mut cx) {
            Poll::Ready(v) => return (v, polls),
            Poll::Pending => thread::park(),
        }
    }
}

fn main() {
    let ready = Arc::new((Mutex::new(false), Condvar::new()));
    let slot: Arc<Mutex<Option<Waker>>> = Arc::new(Mutex::new(None));
    let (r_bg, s_bg) = (Arc::clone(&ready), Arc::clone(&slot));

    let (msg, polls) = thread::scope(|s| {
        s.spawn(move || {
            let mut g = s_bg.lock().unwrap();
            while g.is_none() {
                g = r_bg.1.wait(g).unwrap();
            }
            let w = g.take().unwrap();
            drop(g);
            *r_bg.0.lock().unwrap() = true;
            w.wake();
        });
        park_until_ready(SignalFuture { ready, slot, registered: false })
    });

    assert_eq!(msg, "da_thuc_day_nho_unpark");
    assert!((2..=3).contains(&polls));
    println!("Thi nghiem 2 OK: {msg} sau dung {polls} lan poll!");
}
```

### Thí nghiệm 3: Mô phỏng Sự cố Đói Sườn `EPOLLET` vs Rút cạn Tới `WouldBlock`

Thí nghiệm này tái hiện trực tiếp lỗi kinh điển của lập trình viên `epoll`: đọc dở dữ liệu trong chế độ `EdgeTriggered` làm `epoll_wait` im lặng, và cách khắc phục triệt để bằng vòng lặp rút cạn cho tới khi gặp `WouldBlock`.

```rust
use std::collections::VecDeque;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode { Level, Edge }

struct MiniSocket {
    mode: Mode,
    rx: VecDeque<u8>,
    edge_armed: bool,
}

impl MiniSocket {
    fn new(mode: Mode) -> Self {
        Self { mode, rx: VecDeque::new(), edge_armed: false }
    }
    fn push_rx(&mut self, data: &[u8]) {
        self.rx.extend(data);
        if !data.is_empty() {
            self.edge_armed = true;
        }
    }
    fn epoll_wait_readable(&mut self) -> bool {
        match self.mode {
            Mode::Level => !self.rx.is_empty(),
            Mode::Edge => {
                let fired = self.edge_armed;
                self.edge_armed = false;
                fired
            }
        }
    }
    fn try_read(&mut self, n: usize) -> Option<Vec<u8>> {
        if self.rx.is_empty() {
            return None; // WouldBlock
        }
        let k = n.min(self.rx.len());
        Some(self.rx.drain(..k).collect())
    }
}

fn main() {
    let mut lt = MiniSocket::new(Mode::Level);
    lt.push_rx(b"12345678");
    assert_eq!(lt.try_read(3).unwrap(), b"123");
    assert!(lt.epoll_wait_readable());        // LevelTriggered: vẫn còn "45678" -> tiếp tục báo!

    let mut et = MiniSocket::new(Mode::Edge);
    et.push_rx(b"12345678");
    assert!(et.epoll_wait_readable());        // Sườn lần 1: có sự kiện
    assert_eq!(et.try_read(3).unwrap(), b"123");
    assert!(!et.epoll_wait_readable());       // BẪY EPOLLET: trả false dù còn "45678"!

    // Rút cạn cho tới khi gặp None (WouldBlock):
    let mut rest = Vec::new();
    while let Some(chunk) = et.try_read(2) {
        rest.extend(chunk);
    }
    assert_eq!(rest, b"45678");
    println!("Thi nghiem 3 OK: da chung minh bay EPOLLET & rut can den WouldBlock.");
}
```

### Thí nghiệm 4: Ghép Song song (`Join`) & Hủy Bỏ An toàn bằng `Drop` (`Select`)

Kiểm chứng cách một bộ tổ hợp `MiniSelect` tự động kích hoạt `Drop` trên nhánh thua cuộc ngay khoảnh khắc nhánh thắng trả `Poll::Ready`, bảo đảm tài nguyên mồ côi luôn được thu hồi tức thì.

```rust
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll, Wake, Waker};

struct DropFlagFuture {
    steps_left: u8,
    cancelled_flag: Arc<AtomicBool>,
    done: bool,
}

impl Future for DropFlagFuture {
    type Output = &'static str;
    fn poll(mut self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<Self::Output> {
        if self.steps_left == 0 {
            self.done = true;
            return Poll::Ready("hoan_tat");
        }
        self.steps_left -= 1;
        Poll::Pending
    }
}

impl Drop for DropFlagFuture {
    fn drop(&mut self) {
        if !self.done {
            self.cancelled_flag.store(true, Ordering::SeqCst);
        }
    }
}

struct MiniSelect<A, B> {
    a: Pin<Box<A>>,
    b: Pin<Box<B>>,
}

impl<A: Future, B: Future> Future for MiniSelect<A, B> {
    type Output = Result<A::Output, B::Output>;
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        if let Poll::Ready(v) = self.a.as_mut().poll(cx) {
            return Poll::Ready(Ok(v));
        }
        if let Poll::Ready(v) = self.b.as_mut().poll(cx) {
            return Poll::Ready(Err(v));
        }
        Poll::Pending
    }
}

struct Noop;
impl Wake for Noop { fn wake(self: Arc<Self>) {} }

fn main() {
    let loser_cancelled = Arc::new(AtomicBool::new(false));
    let fast = DropFlagFuture { steps_left: 0, cancelled_flag: Arc::new(AtomicBool::new(false)), done: false };
    let slow = DropFlagFuture { steps_left: 5, cancelled_flag: Arc::clone(&loser_cancelled), done: false };

    let waker = Waker::from(Arc::new(Noop));
    let mut cx = Context::from_waker(&waker);
    let mut sel = Box::pin(MiniSelect { a: Box::pin(fast), b: Box::pin(slow) });

    assert!(matches!(sel.as_mut().poll(&mut cx), Poll::Ready(Ok("hoan_tat"))));
    drop(sel); // Giải phóng Select -> tự động Drop nhánh `slow` và đánh dấu đã hủy!
    assert!(loser_cancelled.load(Ordering::SeqCst));
    println!("Thi nghiem 4 OK: Nhanh thua trong Select da duoc Drop & huy an toan.");
}
```

### Thí nghiệm 5: Ngân sách Cộng tác (`CoopBudget`) & Cân bằng Tải Cắp việc Đa nhân

Chạy mô phỏng thu gọn thuật toán cắp việc (chủ nhân lấy `pop_back` LIFO, nhân rảnh cắp nửa đầu `pop_front` FIFO) kết hợp bộ đếm ngân sách cộng tác `CoopBudget`.

```rust
use std::collections::VecDeque;

struct MiniWorkStealer {
    queues: Vec<VecDeque<u64>>,
}

impl MiniWorkStealer {
    fn step(&mut self, worker: usize) -> Option<u64> {
        if let Some(id) = self.queues[worker].pop_back() {
            return Some(id); // Chủ nhân chạy LIFO ở cuối hàng đợi
        }
        // Rỗi việc -> tìm nhân khác có việc để cắp một nửa từ ĐẦU (FIFO)
        let n = self.queues.len();
        for offset in 1..n {
            let peer = (worker + offset) % n;
            let len = self.queues[peer].len();
            if len > 0 {
                let take = len.div_ceil(2);
                let mut stolen = VecDeque::new();
                for _ in 0..take {
                    if let Some(t) = self.queues[peer].pop_front() {
                        stolen.push_back(t);
                    }
                }
                let first = stolen.pop_front();
                self.queues[worker].extend(stolen);
                return first;
            }
        }
        None
    }
}

fn main() {
    let mut ws = MiniWorkStealer { queues: vec![VecDeque::from([1, 2, 3, 4, 5, 6]), VecDeque::new(), VecDeque::new()] };
    assert_eq!(ws.step(0), Some(6)); // Chủ nhân 0 lấy LIFO: 6, còn [1, 2, 3, 4, 5]
    assert_eq!(ws.step(1), Some(1)); // Nhân 1 cắp ceil(5/2) = 3 mục đầu [1, 2, 3], chạy 1, giữ [2, 3]
    assert_eq!(ws.queues[0], VecDeque::from([4, 5]));
    assert_eq!(ws.queues[1], VecDeque::from([2, 3]));
    println!("Thi nghiem 5 OK: Work-stealing da chia doi hang doi qua tai.");
}
```

> **Mã nguồn chuẩn thực hành đầy đủ ([`code/ch49/src/main.rs`](./code/ch49/src/main.rs))**: Hiện thực hóa trọn vẹn hệ thống bốn mô-đun `resource_model`, `reactor`, `futures` và `runtime` bằng **100% Rust 2024 thuần `std` (`#![forbid(unsafe_code)]`, `0` `#[allow(dead_code)]`, `0` cảnh báo biên dịch, chạy tức thời không `thread::sleep`)** kèm **27 unit tests** kiểm chứng mọi bất biến kiến trúc.

---

### Giải phẫu Kiến trúc Crate `ch49` & các Bất biến Thiết kế

Toàn bộ mã nguồn [`code/ch49/src/main.rs`](./code/ch49/src/main.rs) được tổ chức thành bốn mô-đun tách biệt ranh giới trách nhiệm và tái xuất gọn tại gốc crate bằng `pub use`:

1. **Mô-đun `resource_model` (`RuntimeError`, `WorkloadCapacitySpec`, `CapacityComparison`, `CoopBudget`)**:
   - `WorkloadCapacitySpec::evaluate` kiểm chứng đầu vào khác `0` và định lượng chính xác chênh lệch bộ nhớ cam kết giữa `1 OS Thread = 1 Kết nối` và máy trạng thái bất đồng bộ trên bài toán C100K (`capacity_model_rejects_zero_inputs_and_computes_savings`).
   - `CoopBudget` hiện thực hóa cơ chế phòng chống độc chiếm CPU bằng ngân sách cộng tác `TOKIO_DEFAULT_BUDGET = 128` (`coop_budget_rejects_zero_and_triggers_yield_on_exhaustion`).
2. **Mô-đun `reactor` (`Clock`, `VirtualClock`, `EventToken`, `TriggerMode`, `Interest`, `IoEvent`, `TimerRegistration`, `ReactorStats`, `EpollReactor`)**:
   - `VirtualClock` dùng `AtomicU64` + `checked_add` để tua thời gian chính xác từng mili-giây không cần `thread::sleep` và bắt tràn số (`virtual_clock_advances_monotonically_and_rejects_overflow`).
   - `EpollReactor` cài đặt đầy đủ `epoll_ctl_add`, `epoll_ctl_mod` (có nạp lại sườn khi đệm đang có sẵn dữ liệu — `epoll_ctl_mod_rearms_edge_when_data_buffered`), `epoll_ctl_del`, `push_kernel_rx`, `set_writable`, `try_read`, `drain_until_would_block` và `epoll_wait` cho cả `LevelTriggered` lẫn `EdgeTriggered` (`epoll_ctl_add_mod_del_lifecycle_and_error_bounds`, `epoll_level_triggered_keeps_firing_until_buffer_drained`, `epoll_edge_triggered_starvation_vs_drain_until_would_block`, `epoll_writable_edge_and_runtime_accessors_work`).
   - Toàn bộ các điểm đánh thức (`push_kernel_rx`, `set_writable`, `epoll_wait`, `fire_due_timers`) đều trích `Waker` rồi **nhả `MutexGuard` trước khi gọi `wake()`**, đồng thời chống trùng lặp `Waker` qua `will_wake` (`reactor_drops_mutex_before_invoking_waker_preventing_deadlock`, `reactor_deduplicates_identical_wakers_via_will_wake`).
3. **Mô-đun `futures` (`AsyncTimerFuture`, `TimerReceipt`, `CompositeAsyncTask`, `CompositeOutcome`, `AsyncSocketReadFuture`, `YieldOnceFuture`, `CooperativeCounterTask`, `CoopSummary`, `JoinTwo`, `SelectTwo`, `SelectOutcome`)**:
   - `AsyncTimerFuture` gắn trực tiếp vào `EpollReactor` và cài đặt `impl Drop` tự hủy đăng ký hẹn giờ nếu bị `SelectTwo` hủy giữa chừng (`async_timer_future_wakes_and_reports_exact_virtual_time`, `dropped_timer_in_select_cancels_reactor_registration`).
   - `CompositeAsyncTask` mô phỏng chính xác máy trạng thái tuần tự `Step1 -> Step2 -> Done` và hoảng loạn nếu bị `poll` lại sau khi đã `Ready` (`composite_task_runs_steps_sequentially_and_panics_after_done`).
   - `AsyncSocketReadFuture`, `JoinTwo`, `SelectTwo` (đổi chiều thăm dò luân phiên tránh thiên vị nhánh đầu) và `CooperativeCounterTask` bảo đảm tương tác I/O, chồng lấn thời gian cực đại `max(T_A, T_B)` và công bằng đa nhiệm (`async_socket_read_future_wakes_on_kernel_packet_arrival`, `join_two_overlaps_timers_in_max_duration_not_sum`, `select_two_fairly_picks_winner_and_cancels_loser`, `cooperative_counter_yields_and_prevents_sibling_starvation`).
4. **Mô-đun `runtime` (`RuntimeMetrics`, `JoinHandle`, `TaskNode`, `ThreadWaker`, `block_on_thread_parked`, `MiniTokioRuntime`, `WorkItem`, `SchedulerReport`, `WorkStealingScheduler`)**:
   - `TaskNode` dùng `Weak<ReadyQueue>` để cắt chu kỳ tham chiếu `Arc`, dùng `queued: AtomicBool` để khử các lệnh đánh thức trùng lặp trước khi `poll`, và **luôn xóa `queued = false` trước khi gọi `poll()`** để triệt tiêu *lost wakeup* (`task_node_deduplicates_multiple_wakes_before_poll`, `task_node_clears_queued_before_poll_avoiding_lost_wakeup`).
   - `MiniTokioRuntime::spawn` khởi tạo `JoinCancelGuard` *trước* khi đưa vào môi trường `async move` để dù tác vụ bị hủy trước lần `poll` đầu tiên (khi khối `async` vẫn đang ở trạng thái lười biếng *Unresumed*), `JoinHandle` vẫn nhận được `Err(RuntimeError::TaskCancelled)` (`runtime_spawn_and_join_handle_deliver_typed_outputs`, `join_handle_reports_task_cancelled_when_runtime_dropped_early`).
   - `ThreadWaker` + `block_on_thread_parked` và bài kiểm thử căng thẳng socket đa luồng được bảo vệ bằng `#[cfg(all(test, unix))]` (`thread_waker_parks_and_wakes_cross_thread_without_spinning`, `concurrent_socket_rx_and_runtime_wake_stress_unix`).
   - `WorkStealingScheduler` cài đặt đầy đủ `lifo_slot` (có cơ chế đẩy mục cũ xuống hàng đợi khi đầy), chu kỳ kiểm tra hàng đợi toàn cục, và thuật toán cắp nửa đầu hàng đợi từ nhân bận nhất (`work_stealing_scheduler_rejects_invalid_config`, `work_stealing_scheduler_steals_half_queue_from_busy_worker`, `work_stealing_scheduler_respects_global_queue_interval_and_lifo_eviction`).

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Khi lập trình với `Future`, `Pin<&mut Self>`, `async/await` và `Send` trên Tokio/Rust 2024, năm mã lỗi `rustc` dưới đây (cùng thông báo *future cannot be sent between threads safely*) xuất hiện thường xuyên nhất:

| Mã lỗi `rustc` | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **E0728** | `` `await` is only allowed inside `async` functions and blocks `` | Gọi `.await` bên trong một hàm đồng bộ `fn` thông thường hoặc trong `closure` thường. | Đổi chữ ký thành `async fn`, bọc trong khối `async { ... }`, hoặc thực thi qua `runtime.block_on(...)`. |
| **E0277** | `` `NotAFuture` is not a future `` | Truyền kiểu dữ liệu thường không cài đặt trait `Future` vào `.await` hoặc hàm đòi `F: Future`. | Triển khai `impl Future for MyType` với `fn poll(...) -> Poll<Self::Output>` hoặc đánh dấu hàm là `async fn`. |
| **E0599** | `` no method named `poll` found for type parameter `impl Future` `` | Gọi trực tiếp `fut.poll(&mut cx)` trên `Future` chưa được ghim trong `Pin<&mut Self>`. | Ghim trên Stack bằng `let mut fut = std::pin::pin!(fut);` hoặc trên Heap bằng `Box::pin(fut)`, rồi gọi `fut.as_mut().poll(&mut cx)`. |
| *(không số — Send)* | `future cannot be sent between threads safely` (`Rc<i32>` cannot be sent between threads safely) | Giữ giá trị `!Send` (`Rc`, `RefCell`, `std::sync::MutexGuard`) sống xuyên qua một điểm `.await` trong tác vụ giao cho `spawn`. | Thay bằng kiểu an toàn đa luồng (`Arc`), thu hẹp phạm vi để `drop` khóa/biến `!Send` trước `.await`, hoặc dùng `tokio::sync::Mutex`. |
| **E0507** | `` cannot move out of dereference of `Pin<&mut PinnedHolder>` `` | Cố di chuyển quyền sở hữu một trường không `Copy` (như `String`) ra khỏi `self: Pin<&mut Self>` trên kiểu `!Unpin` (có `PhantomPinned`). | Chỉ mượn tham chiếu (`&self.label`), nhân bản (`.clone()`), hoặc nếu trường đó độc lập vị trí thì dùng `Pin::get_unchecked_mut` / `std::mem::take` đúng hợp đồng bất biến. |
| **E0382** | `` the type `Arc` does not implement `Copy` `` (`value borrowed here after move`) | Chuyển thẳng `Arc<T>` vào khối `async move { ... }` giao cho `spawn`, sau đó vẫn tiếp tục dùng biến gốc ở bên ngoài. | Tạo tay cầm sở hữu mới bằng `let shared_clone = Arc::clone(&shared);` trước khi đưa vào `async move`. |

### Chẩn đoán Thực tế từ `rustc --edition 2024` Cho Các Lỗi Kinh điển

Đoạn mã dưới đây (được đặt trong khối ```` ```rust,ignore ```` để minh họa lỗi có chủ đích) tái hiện chính xác toàn bộ các lỗi trên trong bối cảnh xây dựng `Future` và bộ chạy bất đồng bộ của Chương 49:

```rust,ignore
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::sync::Arc;
use std::task::{Context, Poll};

// 1. E0277: NotAFuture is not a future
pub struct NotAFuture;
pub fn require_future<F: Future>(_f: F) {}
pub fn err_not_a_future() {
    require_future(NotAFuture);
}

// 2. (unnumbered) future cannot be sent between threads safely (Rc across .await)
pub fn spawn_send<F: Future + Send + 'static>(_f: F) {}
pub async fn yield_step() {}
pub fn err_rc_across_await() {
    spawn_send(async {
        let local = Rc::new(10);
        yield_step().await;
        let _ = *local;
    });
}

// 3. E0599: calling .poll() directly without Pin<&mut Self>
pub fn err_poll_unpinned(mut fut: impl Future<Output = i32>, cx: &mut Context<'_>) {
    let _ = fut.poll(cx);
}

// 4. E0507: moving non-Copy field out of Pin<&mut Self>
pub struct PinnedHolder {
    pub label: String,
    pub _pin: std::marker::PhantomPinned,
}
impl Future for PinnedHolder {
    type Output = String;
    fn poll(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<Self::Output> {
        let moved = self.label;
        Poll::Ready(moved)
    }
}

// 5. E0382: move Arc into async move without Arc::clone
pub fn err_moved_arc_in_async(shared: Arc<String>) {
    spawn_send(async move {
        let _ = shared.len();
    });
    println!("{}", shared.len());
}

// 6. E0728: .await used inside non-async fn
pub fn err_await_in_sync_fn() {
    yield_step().await;
}
```

Khi chạy `rustc --edition 2024 --crate-type lib` trên tệp mã nguồn đó, trình biên dịch xuất ra nguyên văn thông điệp chẩn đoán sau:

```text
error[E0728]: `await` is only allowed inside `async` functions and blocks
  --> /tmp/ch49_diag.rs:53:18
   |
52 | pub fn err_await_in_sync_fn() {
   | ----------------------------- this is not `async`
53 |     yield_step().await;
   |                  ^^^^^ only allowed inside `async` functions and blocks

error[E0277]: `NotAFuture` is not a future
  --> /tmp/ch49_diag.rs:11:20
   |
11 |     require_future(NotAFuture);
   |     -------------- ^^^^^^^^^^ `NotAFuture` is not a future
   |     |
   |     required by a bound introduced by this call
   |
help: the trait `Future` is not implemented for `NotAFuture`
  --> /tmp/ch49_diag.rs:8:1
   |
 8 | pub struct NotAFuture;
   | ^^^^^^^^^^^^^^^^^^^^^
note: required by a bound in `require_future`
  --> /tmp/ch49_diag.rs:9:26
   |
 9 | pub fn require_future<F: Future>(_f: F) {}
   |                          ^^^^^^ required by this bound in `require_future`

error[E0599]: no method named `poll` found for type parameter `impl Future<Output = i32>` in the current scope
  --> /tmp/ch49_diag.rs:27:17
   |
26 | ...n err_poll_unpinned(mut fut: impl Future<Output = i32>, cx: &mut Cont...
   |                                 ------------------------- method `poll` not found for this type parameter
27 | ...et _ = fut.poll(cx);
   |               ^^^^ method not found in `impl Future<Output = i32>`
   |
help: consider pinning the expression
   |
27 ~     let mut pinned = std::pin::pin!(fut);
28 ~     let _ = pinned.as_mut().poll(cx);
   |

error: future cannot be sent between threads safely
  --> /tmp/ch49_diag.rs:18:5
   |
18 | /     spawn_send(async {
19 | |         let local = Rc::new(10);
20 | |         yield_step().await;
21 | |         let _ = *local;
22 | |     });
   | |______^ future created by async block is not `Send`
   |
   = help: within `{async block@/tmp/ch49_diag.rs:18:16: 18:21}`, the trait `Send` is not implemented for `Rc<i32>`
note: future is not `Send` as this value is used across an await
  --> /tmp/ch49_diag.rs:20:22
   |
19 |         let local = Rc::new(10);
   |             ----- has type `Rc<i32>` which is not `Send`
20 |         yield_step().await;
   |                      ^^^^^ await occurs here, with `local` maybe used later
note: required by a bound in `spawn_send`
  --> /tmp/ch49_diag.rs:15:31
   |
15 | pub fn spawn_send<F: Future + Send + 'static>(_f: F) {}
   |                               ^^^^ required by this bound in `spawn_send`

error[E0507]: cannot move out of dereference of `Pin<&mut PinnedHolder>`
  --> /tmp/ch49_diag.rs:38:21
   |
38 |         let moved = self.label;
   |                     ^^^^^^^^^^ move occurs because value has type `String`, which does not implement the `Copy` trait
   |
help: consider borrowing here
   |
38 |         let moved = &self.label;
   |                     +
help: consider cloning the value if the performance cost is acceptable
   |
38 |         let moved = self.label.clone();
   |                               ++++++++

error[E0382]: the type `Arc` does not implement `Copy`
    --> /tmp/ch49_diag.rs:48:20
     |
  44 | pub fn err_moved_arc_in_async(shared: Arc<String>) {
     |                               ------ this move could be avoided by cloning the original `Arc`, which is inexpensive
  45 |     spawn_send(async move {
     |                ---------- value moved here
  46 |         let _ = shared.len();
     |                 ------ variable moved due to use in coroutine
  47 |     });
  48 |     println!("{}", shared.len());
     |                    ^^^^^^ value borrowed here after move
     |
     = note: consider using `Arc::clone`
     = note: borrow occurs due to deref coercion to `String`
note: deref defined here
    --> /usr/local/Cellar/rust/1.100.1/lib/rustlib/src/rust/library/alloc/src/sync.rs:2566:5
     |
2566 |     type Target = T;
     |     ^^^^^^^^^^^
help: consider cloning the value before moving it into the closure
     |
  45 ~     let value = shared.clone();
  46 ~     spawn_send(async move {
  47 ~         let _ = value.len();
     |

error: aborting due to 6 previous errors

Some errors have detailed explanations: E0277, E0382, E0507, E0599, E0728.
For more information about an error, try `rustc --explain E0277`.
```

Phiên bản đã khắc phục sạch cả sáu lỗi trên theo đúng chuẩn Rust 2024 (`RealFuture`, `Arc` thay cho `Rc` qua `.await`, ghim `pin!` trước khi `.poll`, mượn `&self.label` trên `Pin<&mut PinnedHolder>`, `Arc::clone` trước `async move`, và dùng `async fn` cho `.await`) biên dịch hoàn toàn sạch sẽ:

```rust
use std::future::Future;
use std::marker::PhantomPinned;
use std::pin::{Pin, pin};
use std::sync::Arc;
use std::task::{Context, Poll};

pub struct RealFuture;
impl Future for RealFuture {
    type Output = i32;
    fn poll(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<Self::Output> {
        Poll::Ready(100)
    }
}

pub fn require_future<F: Future>(_f: F) {}
pub fn ok_is_a_future() {
    require_future(RealFuture);
}

pub fn spawn_send<F: Future + Send + 'static>(_f: F) {}
pub async fn yield_step() {}
pub fn ok_arc_across_await() {
    spawn_send(async {
        let shared = Arc::new(10);
        yield_step().await;
        let _ = *shared;
    });
}

pub fn ok_poll_pinned(fut: impl Future<Output = i32>, cx: &mut Context<'_>) -> Poll<i32> {
    let pinned = pin!(fut);
    pinned.poll(cx)
}

pub struct PinnedHolder {
    pub label: String,
    pub _pin: PhantomPinned,
}
impl Future for PinnedHolder {
    type Output = usize;
    fn poll(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<Self::Output> {
        let len = self.label.len();
        Poll::Ready(len)
    }
}

pub fn ok_cloned_arc_in_async(shared: Arc<String>) -> usize {
    let for_task = Arc::clone(&shared);
    spawn_send(async move {
        let _ = for_task.len();
    });
    shared.len()
}

pub async fn ok_await_in_async_fn() {
    yield_step().await;
}
```

### Cầu nối Production: Companion Crate `code/ch49_tokio_prod` (`tokio` đa luồng + `select!` + `tracing`)

Sau khi tự tay cài `Future`, `Waker` và hàng đợi cắp việc trong `code/ch49`, bạn đối chiếu sang môi trường sản xuất thật tại companion crate `code/ch49_tokio_prod` (`23` kiểm thử `#[tokio::test]`):

- **An toàn hủy trong `tokio::select!` (*Cancellation Safety*)**: `CancelSafeLineReader` giữ bộ đệm `Vec<u8>` thuộc `self` nằm ngoài tương lai tạm sinh bởi `.read_line_cancel_safe()`, chứng minh khi nhánh đồng hồ timeout trong `select!` thắng giữa chừng lúc gói tin mới gửi một nửa, không một byte nào bị thất lạc.
- **Hòm thư Actor giới hạn & Áp lực ngược (`mpsc` + `Semaphore` + `watch`)**: `spawn_bounded_worker_actor` chặn quá tải bằng `try_dispatch -> MailboxFull`, giới hạn số tác vụ song song thực thi bằng `Semaphore::acquire_owned`, và rút cạn hàng đợi sạch sẽ trước khi thoát khi tín hiệu `watch` bật tắt hệ thống.
- **Đóng khung TCP nhị phân thật trên `TcpListener` + `tracing`**: truyền tải `[u32 BE len][JSON]` qua `127.0.0.1:0` có trần `MAX_FRAME_BYTES = 64 KiB` chống OOM DoS và gắn span `#[tracing::instrument]`.
- **Lệnh kiểm thử**: `cargo test -p ch49_tokio_prod`.

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ

1. **Kinh tế học C10K/C1M & Stackless State Machine**: Tách rời `1` kết nối mạng khỏi `1` luồng hệ điều hành giúp giảm mức RAM vật lý cam kết từ hàng GiB xuống chỉ vài chục MiB vì mỗi `Future` là một máy trạng thái `enum` kích thước tĩnh, chỉ chuyển ngữ cảnh bằng một lời gọi hàm `poll` trên không gian người dùng.
2. **Đa dồn kênh `epoll` (`EPOLLLT` vs `EPOLLET`)**: `epoll_ctl` đăng ký trước bảng theo dõi xuống nhân Linux để `epoll_wait` chỉ trả về đúng các socket sẵn sàng trong thời gian $O(1)$ trên mỗi sự kiện; chế độ mặc định `EdgeTriggered` hiệu suất cao đòi hỏi bắt buộc phải rút cạn bộ đệm đọc lặp tới `WouldBlock` trước khi chờ sự kiện kế tiếp.
3. **Hợp đồng `Future`, `Pin` và `Waker`**: `Future` hoàn toàn lười biếng cho tới khi được ghim trong `Pin<&mut Self>` (bảo vệ con trỏ tự tham chiếu qua các điểm `.await`) và thăm dò; trả `Poll::Pending` buộc phải đăng ký `Waker` (có lọc trùng bằng `will_wake`) và hủy bỏ an toàn qua `Drop`.
4. **Kỷ luật Đồng thời trong Runtime (`TaskNode` & Reactor Mutex)**: Xóa cờ `queued = false` **trước** khi gọi `poll()` để ngăn *lost wakeup*, dùng `Weak` từ nút tác vụ trỏ về hàng đợi để tránh chu kỳ rò rỉ `Arc`, và luôn nhả khóa `MutexGuard` của Reactor trước khi phát tín hiệu `Waker::wake()`.
5. **Điều phối Tokio (`CoopBudget` & `WorkStealingScheduler`)**: Ngăn sách cộng tác (`128` thao tác mỗi lượt) ngăn tác vụ luôn sẵn sàng làm đói tác vụ anh em; bộ lập lịch đa nhân kết hợp `lifo_slot` tăng tỷ lệ trúng cache L1/L2, kiểm tra hàng đợi toàn cục định kỳ mỗi `61` nhịp, và cắp nửa đầu hàng đợi từ nhân bận nhất theo thứ tự FIFO.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Bộ đếm nhịp Bất đồng bộ `AsyncInterval` gắn `EpollReactor`)**:
   Hãy xây dựng cấu trúc `pub struct AsyncInterval` (gồm các trường `reactor: Arc<EpollReactor>`, `remaining: u32`, `period_ms: u64`, `next_tick: u64`, `emitted: u32`, `registration: Option<TimerRegistration>`) triển khai trait `Future<Output = u32>`:
   - Mỗi khi đồng hồ của `reactor` vượt qua `next_tick`, phát thêm `1` nhịp (`emitted += 1`, `remaining -= 1`) và dời `next_tick += period_ms`.
   - Khi chưa tới giờ, đăng ký `TimerRegistration` vào `reactor` để chỉ thức dậy đúng lúc (không quay bận!) và trả `Poll::Pending`; khi bị `Drop` giữa chừng thì hủy hẹn giờ còn treo.
   - Viết `#[test]` kiểm chứng trên `MiniTokioRuntime` với `period_ms = 100`, `tick_count = 5`: tổng số nhịp trả về bằng `5` và đồng hồ ảo dừng chính xác ở mốc `500 ms` trong `0 ms` chạy thật.
2. **Bài tập 2 (Trung bình — Bộ ghép Hai Luồng `JoinTwo` Chồng lấn Thời gian)**:
   Hãy xây dựng tổ hợp `pub struct PairJoin<A: Future, B: Future>` (chứa `fut_a: Pin<Box<A>>`, `out_a: Option<A::Output>`, `fut_b: Pin<Box<B>>`, `out_b: Option<B::Output>`) triển khai `Future<Output = (A::Output, B::Output)>`:
   - Trong mỗi lần `poll`, thăm dò cả hai nhánh chưa hoàn tất một cách độc lập, lưu kết quả trung gian vào `out_a` / `out_b`, và chỉ trả `Poll::Ready((a, b))` khi **cả hai** đều xong.
   - Viết `#[test]` ghép `AsyncTimerFuture::after(reactor, 40)` với `AsyncTimerFuture::after(reactor, 90)` trên `MiniTokioRuntime`, chứng minh hai tác vụ chờ chồng lấn nhau khiến đồng hồ ảo kết thúc tại `max(40, 90) = 90 ms` thay vì `130 ms`.
3. **Bài tập 3 (Nâng cao — Kiến trúc Khóa Ngắn qua `.await` & Đa nhiệm Cộng tác)**:
   Tại sao giữ `std::sync::Mutex` bắc qua điểm `.await` có thể gây deadlock hoặc nghẽn toàn bộ bể luồng worker của Tokio? Hãy minh họa cách viết đúng bằng hàm `pub async fn process_with_short_lock(shared: Arc<std::sync::Mutex<Vec<u64>>>, reactor: Arc<EpollReactor>, value: u64) -> usize` (chỉ giữ khóa trong một khối `{ ... }` cực ngắn để đọc/cập nhật rồi nhả khóa hoàn toàn trước khi `.await` `AsyncTimerFuture::after(reactor, 20)`), kèm `#[test]` chạy đồng thời `2` tác vụ đó trên `MiniTokioRuntime` đơn luồng mà **không bị deadlock**.

---

### Gợi ý & Lời giải

<details>
<summary><b>Bài tập 1 — Gợi ý</b></summary>

Bên trong `poll()`, dùng vòng lặp `loop`: nếu `self.remaining == 0` thì đánh dấu xong và trả `Poll::Ready(self.emitted)`; nếu `now >= self.next_tick` thì cập nhật `emitted`, `remaining` và `next_tick` rồi lặp lại (để phòng trường hợp đồng hồ nhảy vượt nhiều chu kỳ cùng lúc); nếu `now < self.next_tick`, gọi `self.reactor.register_timer(self.next_tick, self.registration, cx.waker())` và trả `Poll::Pending`. Đừng quên hủy `registration` trong `impl Drop for AsyncInterval`.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};

/// Bộ đếm nhịp bất đồng bộ chạy trên đồng hồ của `EpollReactor` (0 quay bận, 0 sleep).
pub struct AsyncInterval {
    reactor: Arc<EpollReactor>,
    remaining: u32,
    period_ms: u64,
    next_tick: u64,
    emitted: u32,
    registration: Option<TimerRegistration>,
}

impl AsyncInterval {
    pub fn new(reactor: Arc<EpollReactor>, period_ms: u64, tick_count: u32) -> Self {
        let next_tick = reactor.now_ms().saturating_add(period_ms);
        Self {
            reactor,
            remaining: tick_count,
            period_ms,
            next_tick,
            emitted: 0,
            registration: None,
        }
    }
}

impl Future for AsyncInterval {
    type Output = u32;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        loop {
            if self.remaining == 0 {
                if let Some(reg) = self.registration.take() {
                    self.reactor.cancel_timer(reg);
                }
                return Poll::Ready(self.emitted);
            }
            let now = self.reactor.now_ms();
            if now >= self.next_tick {
                self.emitted += 1;
                self.remaining -= 1;
                let period = self.period_ms;
                self.next_tick = self.next_tick.saturating_add(period);
            } else {
                let reg = self
                    .reactor
                    .register_timer(self.next_tick, self.registration, cx.waker());
                self.registration = Some(reg);
                return Poll::Pending;
            }
        }
    }
}

impl Drop for AsyncInterval {
    fn drop(&mut self) {
        if self.remaining > 0 {
            if let Some(reg) = self.registration.take() {
                self.reactor.cancel_timer(reg);
            }
        }
    }
}

#[test]
fn async_interval_emits_5_ticks_at_exact_500ms_virtual_time() {
    let reactor = EpollReactor::new(0);
    let rt = MiniTokioRuntime::new(Arc::clone(&reactor));

    let emitted = rt.block_on(AsyncInterval::new(Arc::clone(&reactor), 100, 5));
    assert_eq!(emitted, 5);
    assert_eq!(reactor.now_ms(), 500);
    assert_eq!(reactor.pending_timer_count(), 0);
}
```

Điểm cốt lõi ở đây là `AsyncInterval` tuyệt đối không tự gọi `cx.waker().wake_by_ref()` trong nhánh chưa tới giờ: nó giao đúng mốc `self.next_tick` cho `EpollReactor`, trả `Poll::Pending`, và chỉ khi đồng hồ tiến tới từng bội số của `100 ms` mới được đánh thức lại đúng `5` lần.
</details>

<details>
<summary><b>Bài tập 2 — Gợi ý</b></summary>

Bọc hai `Future` đầu vào bằng `Box::pin(...)` để `PairJoin` có thể nhận mọi `async` block (kể cả `!Unpin`) mà vẫn tự động là `Unpin` khi `A::Output: Unpin` và `B::Output: Unpin`. Trong `poll()`, kiểm tra `if this.out_a.is_none()` rồi mới gọi `poll` lên `fut_a` (tránh poll lại `Future` đã hoàn tất!), tương tự với `fut_b`.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};

/// Phiên bản tự cài đặt của tổ hợp `join!`: thăm dò xen kẽ hai Future bất kỳ.
pub struct PairJoin<A: Future, B: Future> {
    fut_a: Pin<Box<A>>,
    out_a: Option<A::Output>,
    fut_b: Pin<Box<B>>,
    out_b: Option<B::Output>,
}

impl<A: Future, B: Future> PairJoin<A, B> {
    pub fn new(fut_a: A, fut_b: B) -> Self {
        Self {
            fut_a: Box::pin(fut_a),
            out_a: None,
            fut_b: Box::pin(fut_b),
            out_b: None,
        }
    }
}

impl<A: Future, B: Future> Future for PairJoin<A, B>
where
    A::Output: Unpin,
    B::Output: Unpin,
{
    type Output = (A::Output, B::Output);

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let this = self.get_mut();
        if this.out_a.is_none() {
            if let Poll::Ready(v) = this.fut_a.as_mut().poll(cx) {
                this.out_a = Some(v);
            }
        }
        if this.out_b.is_none() {
            if let Poll::Ready(v) = this.fut_b.as_mut().poll(cx) {
                this.out_b = Some(v);
            }
        }
        if this.out_a.is_some() && this.out_b.is_some() {
            Poll::Ready((this.out_a.take().unwrap(), this.out_b.take().unwrap()))
        } else {
            Poll::Pending
        }
    }
}

#[test]
fn pair_join_overlaps_io_waits_to_max_duration() {
    let reactor = EpollReactor::new(0);
    let rt = MiniTokioRuntime::new(Arc::clone(&reactor));

    let (r_a, r_b) = rt.block_on(PairJoin::new(
        AsyncTimerFuture::after(Arc::clone(&reactor), 40),
        AsyncTimerFuture::after(Arc::clone(&reactor), 90),
    ));

    assert_eq!(r_a.completed_at_ms, 40);
    assert_eq!(r_b.completed_at_ms, 90);
    assert_eq!(reactor.now_ms(), 90);
}
```

Khác biệt then chốt giữa ghép tuần tự (`t1.await; t2.await;` mất `40 + 90 = 130 ms`) và ghép đồng thời (`PairJoin` mất `max(40, 90) = 90 ms`) là cả hai đồng hồ được đăng ký vào `EpollReactor` ngay ở nhịp `poll()` đầu tiên trước khi nhường quyền, cho phép thời gian chờ I/O chồng lấn nhau trên cùng một luồng duy nhất.
</details>

<details>
<summary><b>Bài tập 3 — Gợi ý</b></summary>

`std::sync::Mutex` khóa ở tầng luồng hệ điều hành. Hãy đặt `let guard = shared.lock().unwrap();` bên trong một khối `{ ... }` kín trước khi gọi `AsyncTimerFuture::after(...).await` sao cho biến `guard` bị `Drop` hoàn toàn trước điểm `.await` (làm future vẫn thỏa mãn `Send` và không bao giờ chặn luồng công nhân!).
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

**Gốc rễ vấn đề**: Trong runtime bất đồng bộ như Tokio, **một luồng hệ điều hành gánh rất nhiều tác vụ async** bằng cơ chế xen kẽ cộng tác. Khi tác vụ `1` giữ `std::sync::Mutex` rồi đi qua điểm `.await`, runtime cất tác vụ `1` sang một bên để luồng công nhân chạy tác vụ `2`. Nếu tác vụ `2` (đang chạy trên chính luồng công nhân đó!) cũng gọi `lock()` vào cùng `Mutex`, nó sẽ **chặn chết cả luồng hệ điều hành** chờ tác vụ `1` nhả khóa — trong khi tác vụ `1` không thể tiếp tục chạy để nhả khóa vì luồng công nhân duy nhất đang bị tác vụ `2` khóa cứng!

Ngay cả trên runtime đa nhân (`multi_thread`), giữ khóa đồng bộ qua I/O kéo thời gian giữ khóa từ vài chục nano-giây lên hàng chục mili-giây, làm hàng loạt luồng công nhân lần lượt bị treo (*thread starvation*) và phá hủy hoàn toàn lợi ích đồng thời. Do đó trong Rust, giữ `std::sync::MutexGuard` qua `.await` vừa bị kiểm tra `!Send` chặn ở `tokio::spawn`, vừa là lỗi kiến trúc nghiêm trọng ở `block_on` hoặc `spawn_local`.

**Cách sửa chuẩn mực bằng phạm vi khóa ngắn trước `.await` (kiểm chứng biên dịch & chạy trên `MiniTokioRuntime`)**:

```rust
use std::sync::{Arc, Mutex};

/// Đọc và cập nhật dữ liệu dùng chung trong khối khóa cực ngắn,
/// bảo đảm nhả hoàn toàn `MutexGuard` TRƯỚC khi chạm điểm `.await`.
pub async fn process_with_short_lock(
    shared: Arc<Mutex<Vec<u64>>>,
    reactor: Arc<EpollReactor>,
    value: u64,
) -> usize {
    let snapshot_len = {
        let mut guard = shared.lock().expect("mutex không poisoned");
        guard.push(value);
        guard.len()
    }; // `guard` bị Drop ngay tại đây -> 0 khóa bị giữ khi `.await`!

    let _ = AsyncTimerFuture::after(Arc::clone(&reactor), 20).await;

    let final_len = {
        let guard = shared.lock().expect("mutex không poisoned");
        guard.len()
    };
    snapshot_len + final_len
}

#[test]
fn short_lock_before_await_allows_concurrent_tasks_on_single_thread_without_deadlock() {
    let reactor = EpollReactor::new(0);
    let rt = MiniTokioRuntime::new(Arc::clone(&reactor));
    let shared = Arc::new(Mutex::new(Vec::new()));

    // Cả hai tác vụ cùng chia sẻ 1 Mutex trên 1 luồng `MiniTokioRuntime` duy nhất:
    // nhờ nhả khóa trước `.await`, không hề xảy ra deadlock!
    let t1 = rt.spawn(process_with_short_lock(
        Arc::clone(&shared),
        Arc::clone(&reactor),
        10,
    ));
    let t2 = rt.spawn(process_with_short_lock(
        Arc::clone(&shared),
        Arc::clone(&reactor),
        20,
    ));

    let (sum1, sum2) = rt.block_on(async move { (t1.await.unwrap(), t2.await.unwrap()) });
    assert_eq!(*shared.lock().unwrap(), vec![10, 20]);
    assert_eq!(sum1, 1 + 2);
    assert_eq!(sum2, 2 + 2);
    assert_eq!(reactor.now_ms(), 20);
}
```

Quy tắc vàng thực hành với Tokio: **mặc định dùng `std::sync::Mutex` cho trạng thái chia sẻ trong bộ nhớ, nhưng luôn thu gọn phạm vi `{ ... }` để nhả khóa trước mọi `.await`**; chỉ chuyển sang `tokio::sync::Mutex` khi nghiệp vụ thật sự bắt buộc phải giữ khóa bắc qua một thao tác I/O bất đồng bộ.
</details>

---

## Tài liệu gốc & Đọc thêm

1. Diego Ongaro & John Ousterhout — *In Search of an Understandable Consensus Algorithm (Raft)* (USENIX ATC, 2014).
2. Seth Gilbert & Nancy Lynch — *Brewer's Conjecture and the Feasibility of Consistent, Available, Partition-Tolerant Web Services* (ACM SIGACT News, 2002 — Định lý CAP).
3. Luca Palmieri — *Zero To Production In Rust* (2022) & *Tokio Asynchronous Runtime Architecture* (<https://tokio.rs/tokio/tutorial>).
