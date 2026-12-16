# Chương 50: Mô hình Actor & Giao tiếp hộp thư đa luồng qua Channel (Actor Model & Thread-Safe Channels mpsc/oneshot)

## Giới thiệu & Mục tiêu học tập

Trong lịch sử phát triển phần mềm đa luồng và hệ thống phân tán, có một nghịch lý từng đánh sập không ít hạ tầng triệu người dùng: khi các kỹ sư tìm cách tăng tốc hệ thống bằng **Bộ nhớ dùng chung (*Shared Memory*)** rồi bọc dữ liệu trong các ổ khóa `Mutex` hoặc `RwLock`, họ vô tình dựng lên một hệ thống dễ vướng ba thảm họa vận hành nghiêm trọng — **Tranh chấp khóa ở mức phần cứng (*Lock Contention*)**, **Đảo ngược độ ưu tiên (*Priority Inversion*)**, và **Bế tắc khóa vòng tròn (*Lock-Order Deadlock*)**. Ba câu chuyện kỹ nghệ thực tế dưới đây minh họa chính xác lý do ngành hệ thống dịch chuyển mạnh sang kiến trúc truyền thông điệp:

1. **Sự cố Mars Pathfinder (1997) & Bão Tranh chấp Đảo ngược Độ ưu tiên**: Tàu tự hành Mars Pathfinder liên tục bị khởi động lại giữa bề mặt sao Hỏa vì một tác vụ khí tượng ưu tiên thấp giữ chặt một khóa `mutex` dùng chung cho bus dữ liệu, rồi bị các tác vụ trung gian chiếm CPU, khiến tác vụ quản lý bus ưu tiên cao đứng chờ khóa quá hạn *watchdog timer*. Dù hệ thống có cơ chế đồng bộ hóa hợp lệ, việc dùng chung trạng thái khả biến qua khóa đã biến một điểm nghẽn nhỏ thành vòng lặp khởi động lại toàn hệ thống.
2. **Độ sẵn sàng Chín Số Chín của Tổng đài Ericsson AXD 301 & Cú Sập OOM từ Hộp thư Không giới hạn**: Hệ thống chuyển mạch viễn thông Ericsson AXD 301 xây dựng trên ngôn ngữ Erlang và **Mô hình Actor (*Actor Model*)** đạt độ sẵn sàng huyền thoại thường được trích dẫn là $99{,}9999999\%$ (xấp xỉ `31,5` mili-giây gián đoạn mỗi năm) bằng cách cô lập hoàn toàn trạng thái từng tác nhân, giao tiếp qua **Hộp thư (*Mailbox*)** và giao việc phục hồi lỗi cho **Bộ giám sát (*Supervisor*)**. Tuy nhiên, ngay cả với Actor, một đội ngũ kỹ thuật thực tế vẫn từng đánh sập cụm xử lý thanh toán chỉ vì dùng kênh `mpsc::channel()` **không giới hạn** (*unbounded*): khi Actor ghi đĩa chậm lại do nghẽn I/O, `50.000` tin nhắn/giây tiếp tục dồn vào hàng đợi trên Heap khiến RSS phình lên hàng chục gigabyte và bị Linux OOM Killer chấm dứt tiến trình — cho thấy vai trò sống còn của **Áp lực ngược (*Backpressure*)** qua kênh có giới hạn (`sync_channel`).
3. **Ngộ nhận "Không `Mutex` thì Không Deadlock"**: Nhiều lập trình viên Rust chuyển từ `Arc<Mutex<T>>` sang Actor rồi an tâm rằng bế tắc đã biến mất vĩnh viễn. Thực tế ở môi trường sản xuất, chỉ cần Actor X gửi yêu cầu sang Actor Y rồi gọi `.recv()` **chặn đứng ngay trong vòng lặp hộp thư của mình** để chờ hồi âm, trong khi Actor Y làm điều ngược lại với Actor X, cả hai lập tức đứng im vô thời hạn — một **Deadlock vòng tròn** không cần bất kỳ ổ khóa `Mutex` nào!

Tiếp nối nền tảng quyền sở hữu từ [Chương 06](./chuong_06.md), quy tắc vay mượn và vòng đời ở [Chương 07](./chuong_07.md) và [Chương 08](./chuong_08.md), con trỏ thông minh `Rc`/`Arc` tại [Chương 27](./chuong_27.md), ranh giới kiến trúc mô-đun ở [Chương 48](./chuong_48.md), cùng cơ chế lập lịch bất đồng bộ Tokio ở [Chương 49](./chuong_49.md), chương này trang bị cho bạn toàn bộ cơ chế lý thuyết lẫn thực hành để xây dựng hệ thống đồng thời theo mô hình Actor bằng **Rust 2024 thuần thư viện chuẩn `std`**. Các mẫu thiết kế trong bài mở đường trực tiếp cho dịch vụ Axum/gRPC ở [Chương 51](./chuong_51.md), hàng đợi thông điệp Redis ở [Chương 52](./chuong_52.md), đồng thuận phân tán Raft ở [Chương 53](./chuong_53.md) và động cơ xử lý đơn hàng ở [Chương 54](./chuong_54.md) (tra cứu thuật ngữ chuẩn hóa tại [Bảng thuật ngữ](./GLOSSARY.md)).

Mục tiêu học tập của chương này:
- Phân tích nguyên nhân phần cứng gây nghẽn khóa dùng chung và nguồn gốc bế tắc vòng tròn.
- Làm chủ ba trụ cột mô hình Actor với trạng thái cô lập và xử lý tuần tự.
- Phân biệt ranh giới kiểu `Send`/`Sync` trên `mpsc::Sender`, `SyncSender` và `Receiver`.
- Xây dựng giao thức Yêu cầu–Phản hồi `oneshot`, áp lực ngược và chuyển tiếp không chặn.
- Thiết kế bộ giám sát phục hồi lỗi kiểu Erlang cùng cơ chế tắt êm ái xả sạch hộp thư.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Để nắm bắt ngay bản chất khác biệt giữa mô hình **Bộ nhớ dùng chung có khóa (`Mutex`)** và mô hình **Actor giao tiếp qua Hộp thư (`mpsc` / `oneshot`)**, hãy đối chiếu hai cách vận hành một phòng kế toán doanh nghiệp vào ngày cao điểm quyết toán:

```text
┌──────────────────────────────────────────────────────────────────────────────────────────┐
│     HÌNH TƯỢNG HÓA: PHÒNG KẾ TOÁN CHUNG KHÓA VS BÁC KẾ TOÁN NGỒI SAU KHE NHÉT THƯ        │
├──────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                          │
│ [1] CHIA SẺ BỘ NHỚ VỚI KHÓA MUTEX (SHARED MEMORY + LOCK CONTENTION / DEADLOCK)           │
│ ┌──────────────────────────────────────────────────────────────────────────────────────┐ │
│ │ 16 nhân viên cùng ùa vào một phòng, giành nhau đúng 1 cuốn Sổ cái đặt giữa bàn:      │ │
│ │  • Nhân viên #1 giật được chìa khóa (`MutexGuard`): viết vào sổ trong 5 giây.        │ │
│ │  • 15 nhân viên còn lại đứng xếp hàng bất động ngoài hành lang (Contention / Futex). │ │
│ │  • Nhân viên #2 giữ Sổ A chờ Sổ B; Nhân viên #3 giữ Sổ B chờ Sổ A ──► TREO CỨNG!     │ │
│ └──────────────────────────────────────────────────────────────────────────────────────┘ │
│                                                                                          │
│ [2] MÔ HÌNH ACTOR VỚI HỘP THƯ CÓ GIỚI HẠN & PHONG BÌ HỒI ÂM (MAILBOX + ONESHOT)          │
│ ┌──────────────────────────────────────────────────────────────────────────────────────┐ │
│ │ Bác kế toán ngồi một mình trong phòng khóa kín từ bên trong (Private State).         │ │
│ │ Trên cánh cửa chỉ có MỘT KHE NHÉT THƯ có sức chứa 16 lá (`sync_channel(16)`):        │ │
│ │  1. Người gửi nhét tờ phiếu kèm PHONG BÌ HỒI ÂM (`ReplySender` dùng một lần).        │ │
│ │  2. Nếu giá đựng thư đầy 16 lá, người đưa thư báo ngay "Kệ đầy!" (`MailboxFull`).    │ │
│ │  3. Bác kế toán lấy từng lá thư từ đầu khe, cập nhật sổ, nhét biên lai vào phong bì! │ │
│ │  4. Không ai chạm vào sổ hộ bác -> 0 Mutex, 0 tranh chấp sổ!                         │ │
│ └──────────────────────────────────────────────────────────────────────────────────────┘ │
│  [!] CẢNH BÁO: Nếu Bác kế toán A gửi thư hỏi Bác B rồi ĐỨNG CHẾT TRÂN CHỜ B trả lời mới  │
│    đọc tiếp hộp thư của mình, trong khi Bác B cũng làm y hệt -> CẢ HAI VẪN DEADLOCK!     │
└──────────────────────────────────────────────────────────────────────────────────────────┘
```

Ba điểm mấu chốt từ mô hình trên chuyển hóa trực tiếp thành kiến trúc mã nguồn trong `code/ch50/src/main.rs`:

1. **Không chia sẻ quyền ghi, chỉ trao quyền sở hữu thông điệp**: Với `Mutex`, các luồng thay phiên nhau bước vào phòng chạm tay vào cùng một cấu trúc dữ liệu. Với Actor, **không bao giờ có hai luồng cùng thấy sổ cái**. Khi người gửi đẩy một `AccountMessage` qua khe cửa, bức thư đó rời khỏi tay người gửi hoàn toàn (*Move Semantics*) để đi vào quyền sở hữu của bác kế toán.
2. **Khe thư có kệ đỡ (`Bounded Mailbox`) chống ngập lụt**: Nếu phòng văn thư dùng cái hố không đáy (`mpsc::channel()` không giới hạn), khi bác kế toán tạm chậm lại mà `100` nhân viên vẫn ném vào `50.000` tờ giấy mỗi giây, căn phòng sẽ ngập giấy đến sập trần (**OOM**). Kệ thư có giới hạn (`sync_channel(capacity)`) tạo ra phản hồi tức thì: khi đầy, người gửi phải đợi hoặc nhận lỗi `MailboxFull` để giảm tải từ nguồn (**Backpressure**).
3. **Phong bì hồi âm một lần (`oneshot` `ReplySender`) và Chuyển tiếp tiếp nối**: Để trả lời một câu hỏi *"Số dư còn bao nhiêu?"*, khách hàng kẹp vào thư một phong bì ghi địa chỉ bàn mình rồi ra về chờ kết quả. Tuyệt đối cấm bác kế toán tự mở thêm hộp thư khác rồi **đứng khoanh tay chờ hồi âm** ngay trước khe thư của chính mình — nếu cần chuyển tiền sang bác kế toán B, bác A trừ sổ của mình rồi chuyển tiếp luôn bức thư kèm **chính chiếc phong bì của khách hàng gốc** sang khe thư của bác B để bác B trả lời thẳng cho khách!

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Giải phẫu Phí ẩn của `Mutex` ở Tầng Phần cứng & Hệ điều hành

Để hiểu tại sao truyền thông điệp qua hộp thư lại trở thành xương sống của các hệ thống thông lượng cao như Erlang, Akka hay Tokio, cần nhìn xuống tận tầng **bộ nhớ đệm L1/L2 CPU** và **nhân hệ điều hành (OS Kernel)** khi nhiều lõi cùng tranh chấp một ổ khóa `Mutex<T>`.

Khi một chương trình Rust bảo vệ một biến đếm hoặc bảng trạng thái bằng `Arc<Mutex<BankState>>` trên máy chủ `64` nhân CPU, hai hiện tượng phần cứng xảy ra liên tiếp ngay cả khi phần vùng găng (*critical section*) chỉ kéo dài vài chục nano-giây:

1. **Nảy dòng Cache liên tục (*Cache-Line Bouncing* trên giao thức MESI)**: Mỗi dòng bộ nhớ đệm (*cache line*) hiện đại rộng `64` byte. Biến nguyên tử giữ cờ khóa của `Mutex` và dữ liệu lân cận nằm trong cùng một cache line. Khi lõi CPU #1 gọi `.lock()`, bộ điều khiển cache phải phát tín hiệu vô hiệu hóa (*Invalidate*) dòng cache đó trên mọi lõi CPU khác để chiếm trạng thái **Modified (M)**. Ngay khi lõi #2 cố thử `.lock()` bằng lệnh nguyên tử `LOCK CMPXCHG` (trên x86-64), cache line kia lại bị kéo giật qua bus liên kết lõi (*interconnect*) sang lõi #2! Với `64` luồng cùng đập vào một ổ khóa, phần lớn chu kỳ xung nhịp bị đốt vào việc di chuyển cache line qua lại giữa các lõi thay vì tính toán nghiệp vụ.
2. **Ngủ/Đánh thức ở Nhân Hệ điều hành (*Futex Syscall & Context Switch*)**: Trên Linux, `std::sync::Mutex` sử dụng cơ chế `futex` (*Fast Userspace Mutex*). Khi xảy ra tranh chấp thực sự, luồng đến sau không thể lấy khóa liền phải rơi xuống lời gọi hệ thống `futex(FUTEX_WAIT)` để nhân hệ điều hành chuyển nó sang trạng thái ngủ (`blocked`) và lập lịch luồng khác chạy thay. Mỗi lần chuyển ngữ cảnh (*context switch*) làm ô nhiễm bộ nhớ đệm L1/L2 và bảng TLB, tiêu tốn hàng micro-giây chi phí gián tiếp.
3. **Nhiễm độc Khóa (*Lock Poisoning*) & Đảo ngược Độ ưu tiên (*Priority Inversion*)**: Trong Rust, nếu một luồng đang giữ `MutexGuard` bất ngờ gặp `panic!` và tháo ngăn xếp (*stack unwinding*), dữ liệu bên trong có thể đang bị sửa dở dang một nửa nên `Mutex` tự đánh dấu là **"nhiễm độc" (`PoisonError`)** — làm mọi luồng khỏe mạnh khác gọi `.lock()` sau đó đều gặp lỗi `Err` và có nguy cơ sập dây chuyền trừ khi xử lý phục hồi thủ công. Tệ hơn, nếu một luồng ưu tiên thấp giữ khóa lâu trong lúc chờ I/O, mọi luồng ưu tiên cao hơn đều bị trói chặt phía sau, tái hiện kịch bản Mars Pathfinder.

Mô hình Actor giải quyết tận gốc vấn đề này bằng **sự cô lập sở hữu (*Ownership Isolation*)**: thay vì `64` luồng xâu xé một cấu trúc dữ liệu, dữ liệu được giao trọn cho **một** Actor sở hữu theo giá trị (`mut self`), xử lý từng thông điệp liên tiếp với độ cục bộ cache L1 tối đa. Đáng chú ý, bản thân các luồng khách gửi tin vẫn tương tác qua kênh `mpsc`, nhưng hàng đợi thông điệp hiện đại tránh khóa thô lên dữ liệu nghiệp vụ và cho phép gom lô (*batching*) tự nhiên trên đầu nhận.

---

### 2. Ba Trụ cột & Bất biến Toán học của Mô hình Actor (Carl Hewitt & Erlang/OTP)

Được Carl Hewitt, Peter Bishop và Richard Steiger đề xuất năm 1973 và sau đó được Gul Agha chuẩn hóa lý thuyết vào năm 1986, **Mô hình Actor** coi **"Actor"** là đơn vị tính toán nguyên thủy phổ quát nhất của điện toán đồng thời. Khi nhận được một thông điệp, một Actor chỉ được phép thực hiện ba hành động cơ bản:
1. Gửi hữu hạn thông điệp tới các Actor khác mà nó biết địa chỉ.
2. Tạo ra hữu hạn các Actor mới.
3. Chỉ định hành vi (cập nhật trạng thái nội bộ) cho thông điệp kế tiếp được xử lý.

Ánh xạ sang ngôn ngữ **Rust 2024**, ba trụ cột kỹ thuật của một Actor chuẩn mực trở nên chặt chẽ gấp bội nhờ trình biên dịch kiểm tra tĩnh:

1. **Trạng thái Đóng kín Tuyệt đối (*Isolated Private State*)**: Toàn bộ dữ liệu nghiệp vụ (như `balance`, bộ đếm giao dịch trong `BankAccountActor`) nằm trong các trường riêng tư (*private fields*) của một struct được chuyển (*Move*) hẳn vào luồng nền bằng `thread::spawn(move || actor.run())`. Không có bất kỳ tham chiếu `&T` hay `&mut T` nào lọt ra ngoài luồng đó. Hệ quả trực tiếp: **0 `Mutex` trên trạng thái nghiệp vụ, 0 tranh chấp dữ liệu (*data race*) theo chứng minh tĩnh của trình kiểm tra mượn**.
2. **Hộp thư Định danh qua `Sender` và Ràng buộc `!Sync` trên `Receiver`**: Địa chỉ công khai của một Actor chính là một bản sao `Sender<Msg>` (hoặc `SyncSender<Msg>`) được bọc gọn trong tay cầm `BankAccountHandle`. Nhờ thiết kế của Rust chuẩn từ phiên bản `1.67` trở đi (được viết lại dựa trên hàng đợi phân đoạn không khóa của `crossbeam-channel`):
   - `Sender<T>` và `SyncSender<T>` cài đặt **cả `Send` lẫn `Sync`** miễn là kiểu thông điệp `T: Send`. Bất kỳ số lượng luồng sản xuất nào cũng có thể `.clone()` tay cầm hoặc chia sẻ `&BankAccountHandle` qua `Arc` để gửi thư đồng thời vào cùng một hộp thư.
   - Ngược lại, đầu nhận **`Receiver<T>` cài đặt `Send` (khi `T: Send`) nhưng TUYỆT ĐỐI KHÔNG cài đặt `Sync` (`!Sync`)**! Tại sao trình biên dịch lại chặn cứng điều này? Vì **`mpsc`** có nghĩa là *Multi-Producer, **Single-Consumer***. Bạn *được phép* di chuyển (`Move`) `Receiver<T>` sang luồng của Actor (`Send`), nhưng bạn *không bao giờ* được phép chia sẻ `&Receiver<T>` giữa hai luồng cùng lúc (`Arc<Receiver<T>>` bị chặn ngay bằng lỗi **`E0277`**). Quy tắc "đúng 1 người tiêu thụ" của mô hình Actor được hệ thống kiểu Rust ép buộc ngay lúc biên dịch!
3. **Vòng lặp Sự kiện Tuần tự (*Sequential Event Loop*) & Ngữ nghĩa Tắt Êm ái**: Bên trong `BankAccountActor::run`, một luồng duy nhất lặp `while let Ok(msg) = self.mailbox_rx.recv()`. Mọi thay đổi trạng thái diễn ra tuần tự nối tiếp nhau, nên phép trừ tiền kiểm tra `if self.balance >= amount { self.balance -= amount; }` là **nguyên tử tuyệt đối dưới góc nhìn nghiệp vụ** mà không cần khóa. Khi toàn bộ mọi `Sender` phía khách bị hủy (`drop`), kênh tự động đánh dấu đóng nhưng **chỉ trả về `Err(RecvError)` sau khi `Receiver` đã rút sạch toàn bộ thông điệp còn tồn đọng trong bộ đệm** — bảo đảm ngữ nghĩa tắt êm ái không mất thư đang trên đường bay!

```text
CƠ CHẾ ĐỒNG BỘ CỦA `std::sync::mpsc` VS `Mutex<VecDeque>` NGÂY THƠ
──────────────────────────────────────────────────────────────────────────────────────────
[Cách ngây thơ: Arc<Mutex<VecDeque<Msg>>>]
  Producer 1 ─┐
  Producer 2 ─┼─► [tranh nhau 1 Mutex toàn cục để đẩy & lấy] ◄── Actor Consumer
  Producer N ─┘   (Producer và Consumer chặn lẫn nhau trên cùng 1 khóa!)

[Cấu trúc `std::sync::mpsc` (Crossbeam-inspired Segmented Array Queue)]
  Producer 1 ─┐
  Producer 2 ─┼─► Atomic Tail (fetch_add / CAS phân đoạn mảng 32 slot)
  Producer N ─┘        │
                       ▼  (Các khối 32 ô liền kề thân thiện Cache L1, cấp phát thưa)
                  [Slot 0][Slot 1]...[Slot 31] ──► khối kế tiếp
                       │
                       ▼  (Chỉ `thread::unpark` khi hàng đợi từng rỗng & Actor đang ngủ)
                  Atomic Head ──► duy nhất 1 `Receiver<T>` (`!Sync` — sở hữu độc quyền bởi Actor!)
```

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Một kỹ sư muốn tăng gấp đôi tốc độ rút thư của `BankAccountActor` bằng cách bọc `Receiver<AccountMessage>` vào `Arc<Receiver<AccountMessage>>` rồi sinh `2` luồng worker cùng gọi `rx.recv()` trên cùng một hộp thư. Trước khi chạy `rustc`, hãy trả lời ba câu hỏi:
1. Đoạn mã có biên dịch thành công trên Rust 2024 không? Nếu lỗi, mã lỗi `rustc` là gì và vì trait đánh dấu nào bị thiếu?
2. Nếu thay bằng `Arc<Mutex<Receiver<AccountMessage>>>` để lách lỗi biên dịch, điều gì sẽ bị phá vỡ ngay trong kiến trúc `BankAccountActor`?
3. Nếu một thông điệp chứa `std::rc::Rc<String>` thay vì `String` hoặc `Arc<String>`, tại sao `mpsc::Sender::send` lại từ chối ngay lúc biên dịch?

- **Phân tích**:
  1. Đoạn mã **thất bại ngay lúc biên dịch với lỗi `E0277`**: `` `std::sync::mpsc::Receiver<AccountMessage>` cannot be shared between threads safely `` vì `Receiver<T>` cố tình **không cài đặt `Sync` (`!Sync`)**. Để `Arc<T>` thỏa mãn `Send` (cho phép di chuyển sang closure `thread::spawn`), `T` bắt buộc phải thỏa mãn `Send + Sync` — thiếu `Sync` khiến trình biên dịch chặn ngay ý định chia sẻ một đầu nhận `mpsc` cho nhiều luồng tiêu thụ.
  2. Dù `Arc<Mutex<Receiver<...>>>` giúp biên dịch được (vì `Mutex<T>: Sync` khi `T: Send`), làm vậy sẽ **phá hủy hoàn toàn hai bất biến của Mô hình Actor**: (a) trạng thái `balance` không thể đi cùng một luồng sở hữu duy nhất nữa mà lại phải bọc ngược vào `Mutex`, và (b) thứ tự xử lý tuần tự theo quan hệ *happens-before* bị xáo trộn vì hai luồng worker có thể lấy hai thông điệp liên tiếp rồi ghi đè trạng thái lệch thứ tự nhau. Nếu thực sự cần chia tải CPU, kiến trúc chuẩn Actor là *phân mảnh theo khóa* (mỗi tài khoản hoặc mỗi shard là một Actor riêng có `Receiver` riêng), hoặc dùng mô hình Router gửi tới $N$ Worker Actor độc lập.
  3. `Rc<String>` dùng bộ đếm tham chiếu **không nguyên tử** (không có lệnh khóa bus CPU). Nếu hai luồng cùng nhân bản hoặc giải phóng `Rc`, phép cộng/trừ bộ đếm `strong` sẽ bị **tranh chấp dữ liệu (*data race*)** dẫn tới giải phóng sớm (*Use-After-Free*). Do đó `Rc<T>` là `!Send` và `!Sync`, và `mpsc::Sender<T>` yêu cầu thông điệp vượt biên giới luồng phải thỏa `T: Send` nên chặn `Rc<String>` bằng lỗi `E0277`.
</details>

---

### 3. Phân loại Kênh truyền tin, Áp lực ngược (*Backpressure*) & Phong bì `oneshot`

Trong hệ sinh thái Rust, các kênh truyền tin (*Channels*) không phải một khối đồng nhất mà chia theo **số lượng đầu gửi/nhận**, **chiến lược bộ đệm**, và **mô hình thực thi (`std::sync` đồng bộ luồng OS vs `tokio::sync` bất đồng bộ)**:

| Loại kênh truyền | Nguồn thư viện | Số người gửi / nhận | Bộ đệm & Hành vi khi đầy | Trường hợp sử dụng chuẩn mực |
|---|---|---|---|---|
| `mpsc::channel()` | `std::sync::mpsc` | Nhiều gửi / 1 nhận | **Không giới hạn (*Unbounded*)**: không bao giờ chặn người gửi; phình Heap nếu quá tải. | Tải nội bộ đã được kiểm soát tốc độ; kiểm thử đơn giản; tín hiệu điều khiển tần suất thấp. |
| `mpsc::sync_channel(n)` | `std::sync::mpsc` | Nhiều gửi / 1 nhận | **Có giới hạn `n` phần tử**: `send` chặn khi đầy; `try_send` trả ngay `Full`. Đặc biệt `n = 0` là kênh *Rendezvous*! | Hộp thư Actor sản xuất cần **Áp lực ngược (*Backpressure*)** bảo vệ RAM khỏi bão tải. |
| `ReplySender` / `oneshot` | `sync_channel(1)` (`std`) hoặc `tokio::sync::oneshot` | **1 gửi / 1 nhận** | Dung lượng `1`: gửi câu trả lời đúng **1 lần**, không chặn Actor. | Phong bì hồi âm cho mẫu **Yêu cầu–Phản hồi (*Request-Response*)**. |
| `broadcast` | `tokio::sync::broadcast` (hoặc tự cài đặt) | Nhiều gửi / Nhiều nhận | Hàng đợi vòng cố định; mọi người nghe đều nhận bản sao thông điệp. | Phát thanh sự kiện cấu hình, tín hiệu tắt khẩn cấp toàn cụm. |
| `watch` | `tokio::sync::watch` | 1 gửi / Nhiều nhận | Chỉ giữ **1 giá trị mới nhất**, ghi đè giá trị cũ chưa kịp đọc. | Phân phối cấu hình nóng (*hot reload*), trạng thái *leader* hiện tại. |

Hai chi tiết cơ học cực kỳ quan trọng thường bị bỏ qua khi dùng kênh trong Rust:

#### A. Định luật Little & Cạm bẫy Hàng đợi Không giới hạn vs Kênh Rendezvous (`sync_channel(0)`)
Theo **Định luật Little (*Little's Law*)** trong lý thuyết hàng đợi, số phần tử trung bình nằm chờ trong hộp thư $L$ bằng tốc độ thông điệp đi vào $\lambda$ nhân với thời gian cư trú trung bình $W$:

$$L = \lambda \cdot W$$

Nếu Actor xử lý `10.000` tin nhắn/giây nhưng đột nhiên một thao tác chậm lại khiến thời gian xử lý tăng lên làm $\lambda > \mu$ (tốc độ đến vượt tốc độ xử lý), độ dài hàng đợi $L$ trên kênh không giới hạn `mpsc::channel()` tăng tuyến tính không chặn theo thời gian! Kết quả kép: (1) mọi tin nhắn mới đứng cuối hàng đợi phải chờ $W$ ngày càng lâu, thổi bay ngân sách độ trễ SLA, và (2) toàn bộ Heap nhanh chóng cạn kiệt. Ngược lại, `sync_channel(capacity)` giới hạn cứng $L \le \text{capacity}$, buộc hệ thống áp dụng **Áp lực ngược (*Backpressure*)** qua `try_send` (từ chối nhanh với `ActorError::MailboxFull` — tương tự HTTP `429 Too Many Requests`) hoặc chặn luồng gửi để điều tiết tốc độ đầu vào tự nhiên.

Đặc biệt, trường hợp biên **`mpsc::sync_channel(0)`** gọi là **Kênh Gặp gỡ (*Rendezvous Channel*)**: nó có sức chứa bộ đệm bằng `0`, nghĩa là không hề có khe lưu trữ trung gian nào! Luồng gửi gọi `.send(msg)` sẽ **dừng chờ cho tới khi luồng nhận thực sự gọi `.recv()` bắt tay lấy thông điệp trực tiếp** (và ngược lại). Mẫu này rất hữu ích để đồng bộ hóa chính xác hai luồng tại một mốc thực thi mà không cần biến điều kiện `Condvar` thủ công — nhưng tuyệt đối không dùng làm hộp thư chung vì `try_send` sẽ thất bại nếu Actor chưa đứng sẵn tại `.recv()`.

#### B. Vì sao `ReplySender` cần Tiêu thụ `self` (Affine Oneshot) và Cấp phát `sync_channel(1)`?
Trong `tokio::sync::oneshot::Sender<T>`, phương thức `send(self, t: T)` **nhận `self` theo giá trị (Move)** chứ không nhận `&self` như `std::sync::mpsc::Sender<T>`. Tại sao thiết kế đó lại tinh tế đến vậy?
- Khi `AccountMessage::Withdraw` đi kèm một phong bì `respond_to: ReplySender<Result<u64, ActorError>>` (bên trong bọc `mpsc::sync_channel(1)`), việc gọi `respond_to.send(Ok(self.balance))` lập tức **tiêu thụ vĩnh viễn** biến `respond_to` ở cấp độ trình biên dịch. Nếu lập trình viên vô tình viết thêm một nhánh gửi phản hồi lần thứ hai cho cùng một yêu cầu, `rustc` lập tức chặn lại với lỗi **`E0382`**!
- Hơn nữa, việc dùng `sync_channel(1)` bên trong `oneshot_pair()` bảo đảm hai điều: (1) kích thước bộ đệm đúng `1` vừa khít duy nhất câu trả lời nên Actor gọi `respond_to.send(...)` **không bao giờ bị chặn** (dù khách hàng chưa kịp gọi `.recv()`), và (2) nếu Actor sập vì `panic!` trước khi gửi, Stack Unwinding tự động gọi `Drop` lên `ReplySender`, làm đầu nhận `ReplyReceiver::recv()` nhận ngay `Err(ActorError::ReplyDropped)` thay vì treo vĩnh viễn!

Hãy quan sát đường đi của quyền truy cập Aquascope `[R W O]` và bố cục bộ nhớ Stack/Heap khi một luồng Client gửi yêu cầu kèm phong bì `oneshot` sang luồng Actor:

```text
LUỒNG CLIENT (Thread #1)                      KÊNH MPSC / ONESHOT           LUỒNG ACTOR (Thread #2)
──────────────────────────────────────────────────────────────────────────────────────────────────────
1. let (r_tx, r_rx) = oneshot_pair();
   r_tx: [R - O] (SyncSender, buf=1)
   r_rx: [R - O] (Receiver, !Sync)

2. let msg = AccountMessage::Withdraw {
       amount: 150_000,
       respond_to: r_tx,   ──► r_tx MOVE vào msg! (r_tx ngoài bị [- - -])
   };

3. handle.tx.send_blocking(msg); ──────────────► [Hàng đợi FIFO MPSC] ──────► 4. msg = mailbox_rx.recv()
   msg: [- - -] (DEAD ở Client!)                  (Chuyển 100% Ownership!)       msg: [R - O]
   Nếu msg chứa String/Vec:                                                      self.balance -= 150_000;
   Chỉ chép con trỏ Heap 24B! (0-Copy!)                                          (0 Mutex trên `balance`!)

5. r_rx.recv_timeout(2s)  [Đang chờ...] ◄────── [Phong bì buf=1] ◄─────────── 6. respond_to.send(Ok(bal))
   Nhận kết quả Ok(200_000)                      (r_tx tiêu thụ `self` ->        respond_to: [- - -]
   (Hoặc ReplyDropped nếu Actor panic!)           cấm gửi nhầm lần 2 ở E0382!)   (Không bao giờ chặn Actor!)
```

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Một dịch vụ đặt vé sử dụng `let (tx, rx) = std::sync::mpsc::sync_channel::<Order>(0);` để truyền đơn hàng từ cổng API vào Actor xử lý vé. Khi lưu lượng là `0` yêu cầu/giây (rảnh rỗi) nhưng Actor đang bận tính toán nội bộ `50 ms` cho đơn hàng trước đó, một luồng API khác gọi `tx.try_send(order)` để tránh bị chặn luồng web.
1. Lệnh `tx.try_send(order)` ở trên sẽ trả về `Ok(())` hay `Err(TrySendError::Full(order))`? Giải thích tại sao dựa trên dung lượng `0`.
2. Nếu thay bằng `sync_channel(100)` cho một hệ thống gửi `5.000` tin nhắn/giây trong khi Actor chỉ xử lý nổi `2.000` tin nhắn/giây (nhiều hơn tốc độ rút $3.000\text{ msg/s}$), điều gì xảy ra nếu ta dùng `channel()` (unbounded) so với `sync_channel(100)` + `try_send`?

- **Phân tích**:
  1. `tx.try_send(order)` sẽ **trả về `Err(TrySendError::Full(order))`**! Vì `sync_channel(0)` là **kênh Rendezvous không có bộ đệm** (`capacity == 0`), phương thức `try_send` chỉ thành công đúng vào khoảnh khắc Actor đang *chờ sẵn* tại `rx.recv()`. Ngay khi Actor đang bận `50 ms` xử lý đơn cũ và chưa quay lại vòng lặp gọi `rx.recv()`, hộp thư luôn được coi là "đầy" đối với mọi lệnh không chặn `try_send` — đồng thời giá trị `order` được trả ngược lại trong `TrySendError::Full(order)` để bên gọi không bị mất quyền sở hữu dữ liệu.
  2. Với `mpsc::channel()` không giới hạn, mỗi giây tồn đọng thêm `5.000 - 2.000 = 3.000` tin nhắn mới trên Heap; sau `10` phút đã tích tụ `1,8` triệu tin nhắn chờ (ngốn hàng gigabyte RAM -> nguy cơ OOM sập tiến trình) và độ trễ đuôi $W = L / \mu$ tăng lên hàng trăm giây! Ngược lại, `sync_channel(100)` kết hợp `try_send` giữ độ sâu hàng đợi tối đa `100` phần tử (thời gian chờ tối đa trong hộp thư chỉ khoảng `50 ms`), và `3.000` tin nhắn vượt ngưỡng mỗi giây lập tức nhận `MailboxFull` để tầng API từ chối sớm hoặc chuyển hướng sang nút khác — bảo vệ cả RAM lẫn độ trễ SLA cho `2.000` yêu cầu hợp lệ được nhận.
</details>

---

### 4. Mẫu Yêu cầu–Phản hồi, Chuyển tiếp Tiếp nối & Hai Nguồn Deadlock trong Actor

Một trong những bài học kiến trúc đắt giá nhất của Chủ đề 9 là nhận diện **giới hạn thực sự của mô hình Actor**: loại bỏ `Mutex` chỉ tiêu diệt *deadlock do tranh chấp ổ khóa*, chứ **không hề miễn nhiễm với deadlock do chờ đợi phụ thuộc vòng tròn**!

Có **hai loại Deadlock kinh điển** vẫn xảy ra bình thường trong các hệ thống Actor viết sai mẫu thiết kế:

1. **Deadlock Vòng tròn Yêu cầu–Phản hồi (*Circular Synchronous Request Deadlock*)**: Xảy ra khi Actor X, trong lúc đang xử lý một thông điệp `Ask` trong vòng lặp `inbox.recv()`, lại mở một kênh `oneshot`, gửi thông điệp sang Actor Y, rồi gọi **`rx.recv()` ngay trong luồng của X**! Cùng lúc đó, Actor Y (để trả lời X) cũng gọi `tx_x.send(...)` và đứng im tại **`rx.recv()` ngay trong luồng của Y**. Lúc này cả X và Y đều đã rời khỏi dòng đầu vòng lặp `inbox.recv()` của chính mình — chẳng ai đọc được thư người kia gửi sang, hai luồng bị khóa chết vĩnh viễn! Về bản chất toán học, hành vi chặn chờ `.recv()` bên trong một Actor tương đương hệt như giữ một ổ khóa độc quyền rồi đi xin thêm ổ khóa thứ hai.
2. **Deadlock Vòng tròn Hộp thư Đầy (*Bounded Mailbox Saturation Cycle*)**: Xảy ra với kênh có giới hạn `sync_channel(N)`. Giả sử cả hộp thư của Actor X và Actor Y đều đã chứa đủ `N` tin nhắn. Để giải phóng phần tử đang cầm trên tay, X gọi **`ty.send(...)` (chặn)** để đẩy thư mới cho Y trước khi đọc tiếp hộp thư mình, trong khi Y cũng gọi **`tx.send(...)` (chặn)** để đẩy thư cho X. Vì hộp thư cả hai đều đầy và không ai chịu quay lại gọi `.recv()`, cả hai đứng đợi ô trống đến tận thế!

Để hóa giải triệt để cả hai loại bế tắc trên khi thiết kế giao tiếp liên Actor (ví dụ thao tác chuyển khoản giữa hai tài khoản `BankAccountActor`), kỹ nghệ Actor áp dụng quy tắc vàng: **TUYỆT ĐỐI KHÔNG BAO GIỜ CHẶN `.recv()` HOẶC CHẶN `.send()` BÊN TRONG VÒNG LẶP XỬ LÝ CỦA ACTOR!** Thay vào đó, ta dùng mẫu **Chuyển tiếp Tiếp nối (*Continuation Passing / Non-Blocking Forwarding*)** kết hợp cơ chế **thu hồi quyền sở hữu trên `TrySendError`**:

```text
SO SÁNH: CHẶN VÒNG TRÒN (DEADLOCK!) VS CHUYỂN TIẾP TIẾP NỐI KHÔNG CHẶN (CONTINUATION PASSING)
──────────────────────────────────────────────────────────────────────────────────────────
[❌ CÁCH VIẾT CHẶN TRONG ACTOR: DEADLOCK VÒNG TRÒN (`circular_request_deadlocks`)]
  Client ──Ask(r_cli)──► Actor X                          Actor Y
                           │  gửi Ask(r_x) sang Y ───────────►│
                           │  X.recv(r_x) [ĐỨNG IM!]          │  gửi Ask(r_y) sang X ──► [kẹt inbox X!]
                           ▼                                  ▼  Y.recv(r_y) [ĐỨNG IM!]
                    [Cả X lẫn Y ngừng đọc inbox.recv() mãi mãi -> DEADLOCK!]

[✅ CÁCH VIẾT CHUẨN CH50: CHUYỂN TIẾP TIẾP NỐI (`BankAccountActor::TransferTo`)]
  Client ──TransferTo(200đ, target=B, r_cli)──► Actor A (Số dư 500đ)
    1. A kiểm tra & trừ cục bộ: 500 - 200 = 300đ (0 chặn!)
    2. A gói `CreditFromTransfer { from: A, amount: 200, respond_to: r_cli }`
       rồi gọi `target.tx.try_send(...)` (KHÔNG CHẶN!).
       ├─► Nhánh OK: A quay ngay về đầu vòng lặp `mailbox_rx.recv()`!
       │             Actor B nhận `CreditFromTransfer`, cộng +200đ vào B,
       │             rồi dùng `r_cli.send(Ok(TransferReceipt))` trả THẲNG về Client!
       └─► Nhánh Err((err, msg)): `TrySendError` TRẢ LẠI QUYỀN SỞ HỮU `msg` (chứa `r_cli`)!
                     A cộng hoàn tác +200đ -> 500đ, tăng `rolled_back_transfers`,
                     rồi dùng chính `r_cli.send(Err(err))` báo lỗi sạch cho Client!
```

Quan sát vẻ đẹp độc nhất vô nhị của Rust ở nhánh thất bại (`Err((err, AccountMessage::CreditFromTransfer { respond_to, .. }))`): trong nhiều ngôn ngữ khác, nếu gọi hàm gửi bất đồng bộ thất bại, việc thu hồi lại phong bì callback gốc để hoàn tác rất dễ rò rỉ hoặc gọi đúp; còn trong Rust, kiểu `TrySendError<T>` **gói chính đối tượng thông điệp `T` trả lại cho người gửi khi thất bại**! Vì `ReplySender` nằm bên trong `T`, Actor A nhận lại nguyên vẹn cả số tiền logic cần hoàn tác lẫn chiếc phong bì `respond_to` của khách hàng gốc để trả lời `Err(MailboxFull)` hoặc `Err(TargetUnavailable)` một cách tất định — không rò rỉ tiền, không treo khách hàng, và không bao giờ chặn vòng lặp Actor!

*Lưu ý ranh giới hệ phân tán*: Chuyển tiếp tiếp nối bảo đảm tính nguyên tử hoàn tác khi gửi vào hộp thư đích thất bại (`MailboxFull` hoặc `MailboxClosed`), nhưng nếu Actor B tiếp nhận thư xong rồi **bị mất điện hoặc `panic!` trước khi xử lý xong tin nhắn**, nguồn và đích có thể lệch nhau tạm thời — bài toán giao dịch phân tán nhiều bước trọn vẹn qua nhật ký bền vững và hành động bù trừ *Saga* sẽ được hoàn thiện tại [Chương 54](./chuong_54.md).

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Quan sát hai tình huống sau trong mô hình Actor dựa trên `code/ch50/src/main.rs`:
1. Khi Actor A xử lý `TransferTo { amount: 200, target, respond_to }`, A đã trừ `200đ` khỏi `self.balance`, đóng gói `respond_to` vào `CreditFromTransfer`, rồi gọi `target.tx.try_send(forwarded)` và nhận về `Err((ActorError::MailboxFull, returned_msg))`. Làm thế nào A vừa hoàn trả lại `200đ` vừa báo lỗi được cho khách hàng ban đầu, dù biến `respond_to` trước đó đã bị Move vào `forwarded`?
2. Trong `BankAccountActor::apply_message`, nếu có ai sửa phương thức thành `fn apply_message(&mut self, msg: &AccountMessage)` (nhận tham chiếu mượn `&AccountMessage` thay vì theo giá trị `AccountMessage`), trình biên dịch sẽ báo mã lỗi nào tại dòng chuyển `respond_to` sang `CreditFromTransfer` hoặc gọi `respond_to.send(...)`?

- **Phân tích**:
  1. Trong thư viện chuẩn Rust, cả `SendError<T>` lẫn `TrySendError<T>` (`Full(T)` / `Disconnected(T)`) đều **trả ngược quyền sở hữu giá trị `T` lại cho người gọi khi gửi thất bại**. Vì thế `Err((err, AccountMessage::CreditFromTransfer { respond_to, .. }))` giúp Actor A thu hồi nguyên vẹn `respond_to` từ `returned_msg` (vừa bị trả về), cộng hoàn tác `self.balance += 200`, tăng `self.rolled_back_transfers`, rồi gọi `respond_to.send(Err(ActorError::MailboxFull))` thẳng tới khách hàng gốc — **0 thất thoát tiền và 0 treo khách**.
  2. Trình biên dịch `rustc` sẽ chặn đứng với lỗi **`E0507: cannot move out of ... which is behind a shared reference`**. Vì `ReplySender<T>` không cài đặt `Copy` (nếu cho `Copy` thì có thể trả lời `oneshot` nhiều lần!), bạn không thể di chuyển `respond_to` ra khỏi một tham chiếu mượn `&AccountMessage`. Bắt buộc hàm xử lý phải nhận `msg: AccountMessage` theo giá trị sở hữu toàn phần.
</details>

---

### 5. Giám sát "Let It Crash", Sentinel RAII & Vòng đời Tắt Êm ái (*Graceful Drain*)

Triết lý nổi tiếng nhất của Erlang/OTP — và là lý do tổng đài Ericsson trụ vững suốt nhiều năm liền — là **"Let It Crash" (*Hãy để nó sập*)**. Thoạt nghe có vẻ liều lĩnh, nhưng ẩn sau đó là một chân lý kỹ nghệ sâu sắc:
- Trong phần mềm truyền thống dùng chung bộ nhớ, một ngoại lệ ở luồng phụ có thể để lại dữ liệu hỏng nửa chừng hoặc làm nhiễm độc khóa `Mutex` chung của cả tiến trình. Hậu quả là lập trình viên phải viết chằng chịt code bắt lỗi phòng thủ ở mọi nơi, vừa rối mã nguồn vừa che giấu trạng thái đã mục nát.
- Trong mô hình Actor, vì **mỗi Actor cô lập hoàn toàn trạng thái riêng trong luồng của mình**, một cơn `panic!` do vi phạm bất biến (chẳng hạn số dư nội bộ rơi xuống giá trị âm không hợp lệ) chỉ giết chết **duy nhất luồng Actor đó** mà không chạm vào một bit bộ nhớ nào của các Actor khác! Thay vì cố gượng chạy tiếp với sổ cái bị hỏng, ta để Actor **sập tức thì**, giao việc dọn dẹp và dựng lại một phiên bản mới tinh (trạng thái sạch) cho một **Actor Giám sát (*Supervisor*)** chuyên trách.

```text
QUY TRÌNH PHỤC HỒI SỰ CỐ KHÔNG POLLING TRONG `SupervisorActor` (LET IT CRASH)
──────────────────────────────────────────────────────────────────────────────────────────
  Client ──apply(-999)──► SupervisorActor ──► Worker Gen #1 (state = 150)
                                                 │
                            1. next = -849 < 0 ──┼──► `assert!(next >= 0)` PANIC!
                                                 │
                            2. Stack Unwinding:  ├──► `respond_to` bị DROP ─► Client nhận `ReplyDropped`!
                                                 └──► `PanicSentinel::drop()` ─► gửi `WorkerExited { clean: false }`
                                                                                   │
  3. `SupervisorActor` nhận sự kiện ngay lập tức (0 polling, 0 sleep): ◄─────────┘
     ├─► gọi `dead.join.join()` thu hồi luồng Gen #1
     ├─► kiểm tra `total_restarts < policy.max_restarts`
     │     ├─► Còn ngân sách: tăng `generation = 2`, dựng Worker Gen #2 với `initial_state = 100`!
     │     └─► Hết ngân sách: đặt `exhausted = true`, chặn crash loop bằng `RestartBudgetExhausted`!
```

Trong Rust 2024 thuần `std`, mô hình giám sát chuẩn sản xuất không dùng vòng lặp ngủ (`thread::sleep`) để đi hỏi thăm (*polling*) xem luồng con chết chưa, mà dùng **hai cơ chế phản ứng theo sự kiện thuần túy**:

1. **Canh gác Tháo ngăn xếp bằng RAII `PanicSentinel`**: Luồng Worker sở hữu một biến cục bộ `let mut sentinel = PanicSentinel { generation, notify_tx, clean_exit: false };`. Nếu vòng lặp thoát bình thường khi đóng hộp thư, dòng cuối đặt `sentinel.clean_exit = true;`. Nhưng nếu một lệnh bất kỳ bên trong `worker_loop` gây ra `panic!`, quá trình **tháo ngăn xếp (*Stack Unwinding*)** vẫn bảo đảm chạy `Drop::drop(&mut self)` trên cả `sentinel` lẫn mọi phong bì `ReplySender` đang giữ! Do đó, chỉ trong vài micro-giây:
   - Khách hàng đang chờ câu trả lời nhận ngay `Err(ActorError::ReplyDropped)` (không treo vô hạn).
   - `PanicSentinel` gửi ngay sự kiện `SupervisorCmd::WorkerExited { generation, clean: false }` vào hộp thư của `SupervisorActor`!
2. **Xác nhận `JoinHandle::join()` & Ngân sách Khởi động lại (*Restart Budget*)**: Ngay khi nhận được tín hiệu từ `PanicSentinel`, `SupervisorActor` gọi `dead.join.join()` để thu hồi tài nguyên luồng OS và xác nhận `is_err()`, rồi kiểm tra biến đếm `total_restarts < policy.max_restarts`. Nếu còn trong ngân sách, Supervisor lập tức tăng số thế hệ (`generation += 1`) và sinh Worker mới với trạng thái sạch (`initial_state`); ngược lại, nếu Worker bị lỗi hệ thống lặp đi lặp lại vượt quá trần `max_restarts`, Supervisor đánh dấu `exhausted = true` và từ chối mọi yêu cầu mới bằng `Err(ActorError::RestartBudgetExhausted)` thay vì đốt `100%` CPU vào vòng lặp khởi động lại vô tận (*crash loop*).

Song song với xử lý sự cố, vòng đời **Tắt Êm ái (*Graceful Shutdown & Drain*)** cũng phải tuân theo hai bất biến rõ ràng:
- **Đóng ngầm định khi hết tay cầm**: Khi bản sao `BankAccountHandle` cuối cùng bị `drop`, `mpsc::Receiver::recv()` vẫn tiếp tục trả về toàn bộ các thông điệp đã xếp hàng trước đó cho đến khi hộp thư trống trơn hoàn toàn rồi mới trả `Err(RecvError)` để Actor kết thúc.
- **Đóng tường minh có biên lai (`DrainAndStop`)**: Khi quản trị viên gọi `shutdown_and_drain(timeout)`, vòng lặp Actor không thoát ngay khi vừa gặp lệnh `DrainAndStop` — nó tiếp tục rút nốt toàn bộ thông điệp đang nằm phía sau trong hộp thư qua `while let Ok(queued) = self.mailbox_rx.try_recv()`, thống kê `drained_on_shutdown`, gửi biên lai `AccountStats` về cho người gọi rồi mới kết thúc sạch sẽ.

---

### 6. Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

Bảng dưới đây đối chiếu trực diện cách triển khai mô hình Actor, kênh truyền và xử lý lỗi giữa **C/C++**, nhóm **Python/JavaScript/Go**, và **Rust 2024**:

| Khía cạnh kiến trúc | `C / C++` | `Python / JavaScript / Go` | `Rust 2024` |
|---|---|---|---|
| **An toàn Truyền thông điệp qua Kênh** | Truyền con trỏ thô `void*` qua hàng đợi khóa tay: gửi xong luồng gửi vẫn giữ con trỏ cũ dễ gây *Use-After-Free* hoặc *Data Race*. | Python `queue.Queue` / JS `Worker` postMessage (sao chép cấu trúc hoặc chia sẻ tham chiếu chung không kiểm soát ghi); Go `chan *T` cho phép hai goroutine cùng trỏ và sửa `*T` sau khi gửi (`go test -race` mới lộ lúc chạy). | **Ownership `Move` + Ràng buộc `Send`**: sau `tx.send(msg)`, biến `msg` ở luồng gửi bị khóa tĩnh (`E0382`), còn kiểu `!Send` như `Rc<T>` bị chặn ngay lúc biên dịch (`E0277`). |
| **Ép buộc Single-Consumer (`mpsc`)** | Tự quy ước trong tài liệu; không ngăn được luồng thứ hai gọi `pop()` trên hàng đợi nếu quên khóa. | Go `chan` thực chất là MPMC (nhiều goroutine có thể cùng đọc 1 channel, dễ gây tranh chấp thứ tự không lường trước). | **`Receiver<T>: Send + !Sync`**: Rust cho phép di chuyển đầu nhận sang đúng một luồng Actor, và **cấm biên dịch** hành vi chia sẻ `&Receiver` cho nhiều luồng cùng đọc (`E0277`). |
| **Phong bì Phản hồi Một lần (`oneshot`)** | Tự cấp phát promise/future hoặc callback tay; dễ gọi callback `2` lần hoặc quên giải phóng khi hủy. | Go dùng `make(chan R, 1)` nhưng không có gì ở mức kiểu ngăn việc gửi nhầm `2` lần hoặc quên đóng. | **`ReplySender::send(self)`**: nhận `self` theo giá trị nên chỉ gửi được tối đa 1 lần (`E0382` nếu lặp lại); drop do `panic!` tự báo `ReplyDropped`. |
| **Áp lực ngược (*Backpressure*)** | Hàng đợi vòng cố định C/C++ tự viết dễ sai đồng bộ chỉ số đầu/đuôi hoặc memory barrier. | Python `Queue(maxsize)` / Go `make(chan T, N)` kết hợp `select { case ch <- x: ... default: ... }`. | **`sync_channel(N)` + `try_send`**: trả về chính thông điệp bị từ chối trong `TrySendError::Full(msg)` để Actor hoàn tác mà không mất dữ liệu! |
| **Cô lập Lỗi & Giám sát (*Let It Crash*)** | Một luồng chạm con trỏ null (`SIGSEGV`) kéo sập toàn bộ tiến trình ngay lập tức. | Python/JS/Go dùng `try/except` hoặc `defer recover()`; một `panic` không bắt ở goroutine con trong Go vẫn đánh sập toàn bộ tiến trình! | **Cô lập theo từng Luồng + `PanicSentinel` RAII**: `panic!` chỉ tháo ngăn xếp luồng Worker con, `Drop` báo ngay về `SupervisorActor`, `JoinHandle::join()` trả `Err` để khởi tạo lại thế hệ mới sạch sẽ. |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Dùng kênh không giới hạn `mpsc::channel()` làm mặc định cho mọi dịch vụ chịu tải ngoài**:
   - ❌ **Đối mẫu**: Dùng `mpsc::channel()` cho mọi Actor nhận yêu cầu từ API mạng bên ngoài mà không có trần dung lượng hay cơ chế từ chối tải, khiến hàng đợi phình vô hạn khi hạ nguồn chậm lại và gây sập OOM.
   - ✅ **Chuẩn mực**: Dùng `mpsc::sync_channel(capacity)` (`MailboxMode::Bounded`) cho mọi hộp thư nhận lưu lượng từ bên ngoài, sử dụng `try_send` tại cổng tiếp nhận để trả về `ActorError::MailboxFull` (áp lực ngược sớm) trước khi cạn RAM.
2. **Chặn `.recv()` bên trong vòng lặp xử lý của một Actor để chờ Actor khác**:
   - ❌ **Đối mẫu**: Bên trong `match msg` của `Actor A`, tạo phong bì gửi sang `Actor B` rồi gọi ngay `reply_rx.recv()` để chờ kết quả trước khi trả về. Khi `A` và `B` gọi chéo nhau, cả hai luồng ngừng đọc hộp thư và **deadlock vĩnh viễn**.
   - ✅ **Chuẩn mực**: Giữ vòng lặp Actor **không bao giờ chặn chờ I/O hay Actor khác**: dùng mẫu **Chuyển tiếp Tiếp nối (*Continuation Passing*)** bằng cách gửi tiếp `original_reply` sang đích bằng `try_send`, thu hồi quyền sở hữu thông điệp từ `TrySendError` để hoàn tác cục bộ nếu thất bại, và luôn đặt `recv_timeout` ở tầng Client bên ngoài.
3. **Trả lời hai lần hoặc tự chặn Actor bằng `sync_channel(0)` cho phong bì hồi âm**:
   - ❌ **Đối mẫu**: Dùng `sync_channel(0)` làm phong bì hồi âm hoặc giữ nguyên `&Sender` cho phép một nhánh lỗi vô tình gửi phản hồi hai lần, khiến Actor bị treo tại `.send()` khi Client đã bỏ đi.
   - ✅ **Chuẩn mực**: Bọc `sync_channel(1)` trong kiểu mới `ReplySender<T>` với `pub fn send(self, value: T)` tiêu thụ `self` theo giá trị — vừa bảo đảm Actor không bao giờ bị chặn khi gửi trả lời, vừa biến lỗi trả lời hai lần thành lỗi biên dịch `E0382`.
4. **Dò trạng thái sống của Worker bằng vòng lặp `thread::sleep` (Busy Polling)**:
   - ❌ **Đối mẫu**: Để Supervisor chạy vòng `loop { if handle.is_finished() { ... } thread::sleep(Duration::from_millis(50)); }` vừa lãng phí CPU vừa phản ứng chậm `50 ms` và gây kiểm thử chập chờn.
   - ✅ **Chuẩn mực**: Gắn một `PanicSentinel` cài `Drop` trong Worker để đẩy sự kiện `WorkerExited` thẳng vào hộp thư `SupervisorActor` ngay khi luồng Worker thoát hoặc hoảng loạn, kết hợp `RestartPolicy { max_restarts }` để chặn vòng lặp sập vô hạn.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Hãy tự tay biên dịch và chạy từng thí nghiệm độc lập dưới đây (`rustc --edition 2024`) để kiểm chứng từng cơ chế từ gốc trước khi đi vào kiến trúc toàn diện của crate `ch50`:

### Thí nghiệm 1: Chuyển giao Quyền sở hữu Không Sao chép (`Zero-Copy Ownership Move`) qua `mpsc`

Thí nghiệm này chứng minh khi đẩy một `Vec<u8>` (hoặc `String`) từ luồng sản xuất qua `mpsc::Sender` vào hộp thư Actor, địa chỉ vùng nhớ trên Heap **giữ nguyên tuyệt đối** (chỉ di chuyển 24 byte bộ mô tả trên Stack), đồng thời luồng gửi mất quyền truy cập ngay lập tức mà không tốn `clone()` hay `Mutex`.

```rust
use std::sync::mpsc;
use std::thread;

struct PayloadMsg {
    id: u64,
    bytes: Vec<u8>,
}

fn main() {
    let (tx, rx) = mpsc::channel::<PayloadMsg>();

    let buf = vec![0xAA_u8; 4096];
    let producer_heap_addr = buf.as_ptr() as usize;

    let actor = thread::spawn(move || {
        let mut total_bytes = 0usize;
        while let Ok(msg) = rx.recv() {
            let actor_heap_addr = msg.bytes.as_ptr() as usize;
            // Địa chỉ Heap ở phía Actor trùng khớp 100% với địa chỉ gốc ở phía Producer!
            assert_eq!(actor_heap_addr, producer_heap_addr);
            total_bytes += msg.bytes.len();
            println!(
                "Actor nhận gói #{} ({} B) tại đúng địa chỉ Heap {actor_heap_addr:#x}",
                msg.id,
                msg.bytes.len()
            );
        }
        total_bytes
    });

    tx.send(PayloadMsg { id: 1, bytes: buf }).unwrap();
    // Thử đọc `buf.len()` ở đây sẽ báo E0382 vì Ownership đã di chuyển sang Actor!
    drop(tx); // Đóng kênh để Actor kết thúc êm ái sau khi xử lý xong

    assert_eq!(actor.join().unwrap(), 4096);
}
```

### Thí nghiệm 2: Phong bì `ReplySender` Ái lực (Oneshot) & Yêu cầu–Phản hồi Có Thời hạn

Chứng minh mẫu Request–Response thuần `std` dùng `sync_channel(1)` được bọc trong `ReplyOnce<T>` nhận `self` theo giá trị: Actor phản hồi đúng một lần không bị chặn, và nếu Actor sập hoặc drop phong bì, Client nhận ngay `Disconnected` / `Timeout` an toàn.

```rust
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender};
use std::thread;
use std::time::Duration;

struct ReplyOnce<T>(SyncSender<T>);
impl<T> ReplyOnce<T> {
    fn send(self, val: T) -> Result<(), T> {
        self.0.send(val).map_err(|e| e.0)
    }
}

fn oneshot<T>() -> (ReplyOnce<T>, Receiver<T>) {
    let (tx, rx) = mpsc::sync_channel(1);
    (ReplyOnce(tx), rx)
}

enum Cmd {
    QueryBalance { reply: ReplyOnce<u64> },
    DropEnvelope { _ignored: ReplyOnce<u64> },
}

fn main() {
    let (tx, rx) = mpsc::channel::<Cmd>();
    let actor = thread::spawn(move || {
        let balance = 750_000_u64;
        while let Ok(cmd) = rx.recv() {
            match cmd {
                Cmd::QueryBalance { reply } => {
                    let _ = reply.send(balance);
                    // Gọi `reply.send(0)` lần 2 ở đây sẽ bị rustc chặn bằng E0382!
                }
                Cmd::DropEnvelope { _ignored } => {
                    // Cố tình làm rơi phong bì không trả lời
                }
            }
        }
    });

    let (r_tx, r_rx) = oneshot();
    tx.send(Cmd::QueryBalance { reply: r_tx }).unwrap();
    assert_eq!(r_rx.recv_timeout(Duration::from_secs(1)), Ok(750_000));

    let (d_tx, d_rx) = oneshot();
    tx.send(Cmd::DropEnvelope { _ignored: d_tx }).unwrap();
    assert_eq!(
        d_rx.recv_timeout(Duration::from_secs(1)),
        Err(RecvTimeoutError::Disconnected)
    );

    drop(tx);
    actor.join().unwrap();
    println!("Thi nghiem 2 OK: Phong bì ReplyOnce bảo đảm tối đa 1 phản hồi.");
}
```

### Thí nghiệm 3: Áp lực ngược `sync_channel(N)` vs Kênh Gặp gỡ Rendezvous `sync_channel(0)`

Kiểm nghiệm hành vi `try_send` trên kênh có giới hạn (`capacity = 2`) trả lại chính giá trị trong `TrySendError::Full(msg)` để không thất thoát dữ liệu, đối chiếu với kênh `sync_channel(0)` chỉ khớp khi bên nhận đã sẵn sàng bắt tay trực tiếp.

```rust
use std::sync::mpsc::{self, TrySendError};
use std::thread;

fn main() {
    // 1. Hộp thư giới hạn 2 phần tử: giữ áp lực ngược tức thì bằng try_send
    let (bounded_tx, bounded_rx) = mpsc::sync_channel::<u32>(2);
    assert_eq!(bounded_tx.try_send(10), Ok(()));
    assert_eq!(bounded_tx.try_send(20), Ok(()));

    // Lần thứ 3 đầy -> TrySendError::Full trả ngược lại chính giá trị `30`!
    assert_eq!(bounded_tx.try_send(30), Err(TrySendError::Full(30)));
    assert_eq!(bounded_rx.recv(), Ok(10));
    assert_eq!(bounded_tx.try_send(30), Ok(())); // Vừa rút 1 ô -> đẩy tiếp được!
    assert_eq!(bounded_rx.recv(), Ok(20));
    assert_eq!(bounded_rx.recv(), Ok(30));

    // 2. Kênh Rendezvous (capacity = 0): try_send thất bại khi chưa có người đứng chờ ở recv()
    let (r_tx, r_rx) = mpsc::sync_channel::<&'static str>(0);
    assert_eq!(r_tx.try_send("chưa sẵn sàng"), Err(TrySendError::Full("chưa sẵn sàng")));

    // Khi một luồng gọi send() trên kênh capacity=0, nó đồng bộ bắt tay trực tiếp với luồng recv()
    let sender_thread = thread::spawn(move || {
        r_tx.send("bắt tay trực tiếp").unwrap();
    });
    assert_eq!(r_rx.recv(), Ok("bắt tay trực tiếp"));
    sender_thread.join().unwrap();
    println!("Thi nghiem 3 OK: Bounded try_send & Rendezvous capacity=0 hoạt động chuẩn xác.");
}
```

### Thí nghiệm 4: Chuyển tiếp Tiếp nối Không chặn & Hoàn tác Khi Đích Đầy (`TrySendError`)

Minh họa cách hai Actor chuyển tiền cho nhau mà **không bao giờ gọi `.recv()` bên trong Actor**: Actor nguồn trừ tiền, chuyển tiếp phong bì của khách hàng sang đích qua `try_send`; nếu hộp thư đích đầy, Actor nguồn nhận lại phong bì từ `TrySendError::Full`, hoàn tác số dư gốc và báo lỗi thẳng về cho khách hàng.

```rust
use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};
use std::thread;

enum Msg {
    Transfer {
        amount: u64,
        target: SyncSender<Msg>,
        client_reply: SyncSender<Result<u64, &'static str>>,
    },
    Credit {
        amount: u64,
        client_reply: SyncSender<Result<u64, &'static str>>,
    },
}

fn run_account(mut bal: u64, rx: Receiver<Msg>) -> u64 {
    while let Ok(msg) = rx.recv() {
        match msg {
            Msg::Transfer { amount, target, client_reply } => {
                if bal < amount {
                    let _ = client_reply.send(Err("thiếu tiền"));
                    continue;
                }
                bal -= amount;
                let fwd = Msg::Credit { amount, client_reply };
                if let Err(TrySendError::Full(Msg::Credit { client_reply, .. })) = target.try_send(fwd) {
                    bal += amount; // Hoàn tác cục bộ, trả lỗi bằng chính phong bì khách gốc!
                    let _ = client_reply.send(Err("hộp thư đích đầy - đã hoàn tác"));
                }
            }
            Msg::Credit { amount, client_reply } => {
                bal += amount;
                let _ = client_reply.send(Ok(bal));
            }
        }
    }
    bal
}

fn main() {
    let (tx_a, rx_a) = mpsc::sync_channel(4);
    let (tx_b, rx_b) = mpsc::sync_channel(1);
    // Lấp đầy trước 1 ô của B trong khi B chưa chạy -> mọi chuyển tiếp tới B phải hoàn tác sạch!
    let (dummy_tx, _dummy_rx) = mpsc::sync_channel(1);
    tx_b.try_send(Msg::Credit { amount: 50, client_reply: dummy_tx }).unwrap();

    let ja = thread::spawn(move || run_account(500, rx_a));

    let (rep_tx, rep_rx) = mpsc::sync_channel(1);
    tx_a.send(Msg::Transfer { amount: 200, target: tx_b.clone(), client_reply: rep_tx }).unwrap();
    assert_eq!(rep_rx.recv(), Ok(Err("hộp thư đích đầy - đã hoàn tác")));

    // Giải phóng B chạy -> B chỉ nhận 50đ ban đầu, A vẫn giữ nguyên 500đ!
    let jb = thread::spawn(move || run_account(0, rx_b));
    drop((tx_a, tx_b));
    assert_eq!(ja.join().unwrap(), 500);
    assert_eq!(jb.join().unwrap(), 50);
    println!("Thi nghiem 4 OK: Chuyển tiếp tiếp nối hoàn tác nguyên vẹn khi đích đầy.");
}
```

### Thí nghiệm 5: Phản ứng Tức thì với `PanicSentinel` RAII & Khởi động lại Kiểu Erlang/OTP

Kiểm chứng cơ chế `PanicSentinel` tự động phát tín hiệu thông qua `Drop` ngay trong lúc `panic!` đang tháo ngăn xếp của Worker, giúp `Supervisor` phát hiện sự cố tức thời không cần polling và tái khởi tạo thế hệ Worker kế tiếp sạch sẽ.

```rust
use std::sync::mpsc::{self, Sender};
use std::thread;

struct PanicSentinel {
    gen_id: u64,
    notify: Sender<(u64, bool)>,
    clean: bool,
}
impl Drop for PanicSentinel {
    fn drop(&mut self) {
        let _ = self.notify.send((self.gen_id, self.clean));
    }
}

fn spawn_gen(gen_id: u64, should_crash: bool, notify: Sender<(u64, bool)>) -> thread::JoinHandle<()> {
    thread::spawn(move || {
        let mut guard = PanicSentinel { gen_id, notify, clean: false };
        if should_crash {
            panic!("mô phỏng lỗi bất biến ở thế hệ #{gen_id}");
        }
        guard.clean = true;
    })
}

fn main() {
    let (evt_tx, evt_rx) = mpsc::channel();
    let j1 = spawn_gen(1, true, evt_tx.clone());
    let (id1, clean1) = evt_rx.recv().unwrap();
    assert_eq!((id1, clean1), (1, false));
    assert!(j1.join().is_err()); // Xác nhận luồng #1 đã hoảng loạn cô lập

    // Khởi động lại thế hệ #2 sạch sẽ
    let j2 = spawn_gen(2, false, evt_tx);
    let (id2, clean2) = evt_rx.recv().unwrap();
    assert_eq!((id2, clean2), (2, true));
    assert!(j2.join().is_ok());
    println!("Thi nghiem 5 OK: PanicSentinel phát hiện sập tức thì & dựng lại thế hệ #2.");
}
```

> **Mã nguồn chuẩn thực hành đầy đủ ([`code/ch50/src/main.rs`](./code/ch50/src/main.rs))**: Hiện thực hóa trọn vẹn kiến trúc Actor bốn mô-đun (`envelope`, `bank_actor`, `deadlock_lab`, `supervisor`) bằng **100% Rust 2024 thuần `std` (`#![forbid(unsafe_code)]`, `0` `#[allow(dead_code)]`, `0` cảnh báo biên dịch)** kèm **26 unit tests** tất định kiểm chứng toàn bộ bất biến hệ thống.

---

### Giải phẫu Kiến trúc Crate `ch50` & các Bất biến Thiết kế

Toàn bộ crate [`code/ch50/src/main.rs`](./code/ch50/src/main.rs) tổ chức các khái niệm của chương thành bốn mô-đun tách biệt rõ trách nhiệm và tái xuất gọn tại gốc crate (`pub use`):

1. **Mô-đun `envelope` (`ActorError`, `ReplySender<T>`, `ReplyReceiver<T>`, `oneshot_pair`)**:
   - `ReplySender<T>` bọc `mpsc::SyncSender<T>` khởi tạo ở dung lượng cố định `1` (`oneshot_pair`), bảo đảm hai bất biến cứng: (a) Actor gửi trả lời không bao giờ bị chặn chờ người nhận, và (b) `ReplySender::send(self, value)` tiêu thụ `self` theo giá trị nên không ai gửi được hai câu trả lời cho cùng một yêu cầu (`oneshot_pair_delivers_single_reply_and_consumes_sender`).
   - `ReplyReceiver<T>` ánh xạ chính xác các lỗi ngắt kết nối (`Disconnected` $\to$ `ActorError::ReplyDropped`) và quá hạn (`Timeout` $\to$ `ActorError::Timeout`) giúp caller không bao giờ bị treo vô hạn khi Worker sập (`oneshot_reply_dropped_when_sender_drops_without_sending`, `oneshot_recv_timeout_reports_timeout_when_empty`).
2. **Mô-đun `bank_actor` (`MailboxMode`, `AccountMessage`, `AccountSnapshot`, `TransferReceipt`, `AccountStats`, `BankAccountActor`, `BankAccountHandle`)**:
   - Đóng gói hoàn toàn `balance` và các bộ đếm thống kê bên trong `BankAccountActor` (không dùng `Mutex` hay `RwLock`), hỗ trợ cả `MailboxMode::Unbounded` lẫn `MailboxMode::Bounded(cap)` qua trừu tượng hóa nội bộ `MailboxSender` thống nhất cả `send_blocking` lẫn `try_send`.
   - `BankAccountHandle::create_mailbox` và `BankAccountHandle::spawn` kiểm chứng đầu vào không rỗng / `cap >= 1` (`actor_spawn_rejects_empty_id_and_zero_bounded_capacity`), bảo đảm phép cộng trừ số dư an toàn không tràn số (`rejects_zero_amount_and_detects_integer_overflow_safely`) và chống rút quá số dư dưới tải cạnh tranh (`concurrent_withdrawals_never_overdraw`).
   - Nghiệp vụ `TransferTo` thực thi mẫu **Chuyển tiếp Tiếp nối Không chặn**: trừ tiền cục bộ rồi đẩy `CreditFromTransfer` (mang nguyên phong bì `respond_to` của khách gốc) sang đích qua `target.tx.try_send`. Nếu đích đầy hoặc đã đóng, `BankAccountActor` lấy lại quyền sở hữu phong bì từ `Err((err, msg))`, hoàn tác `self.balance`, tăng `rolled_back_transfers` và báo lỗi chuẩn xác cho khách (`transfer_to_completes_atomically_across_two_actors`, `transfer_to_rolls_back_source_balance_when_target_mailbox_closed`, `transfer_to_rolls_back_source_balance_when_target_mailbox_full`, `concurrent_bidirectional_transfers_preserve_total_money_and_never_deadlock`, và `unix_high_fanin_mpsc_threads_preserve_conservation_invariant`).
   - Giao thức tắt êm ái hỗ trợ cả hai đường: đóng toàn bộ handle hoặc gửi `DrainAndStop` để vét sạch mọi thông điệp xếp hàng phía sau bằng `try_recv()` trước khi trả về `AccountStats` (`graceful_shutdown_drains_all_buffered_messages_before_stopping`, `drain_and_stop_processes_trailing_messages_queued_behind_shutdown`, `sending_after_actor_shutdown_returns_mailbox_closed`).
3. **Mô-đun `deadlock_lab` (`PeerMessage`, `circular_request_deadlocks`, `dag_forwarding_completes_without_blocking`)**:
   - Hàm `circular_request_deadlocks` tái hiện tất định tình huống hai Actor X và Y gọi `Ask` chéo nhau rồi chặn `recv_timeout` trong vòng lặp, chứng minh bế tắc vòng tròn xảy ra ngay cả khi vắng bóng `Mutex` (`circular_synchronous_requests_deadlock`).
   - Đối chứng trực diện qua `dag_forwarding_completes_without_blocking`: dựng chuỗi $N$ Actor nối tiếp nhau mà mỗi nút chỉ đẩy tiếp `original_reply` sang nút sau không hề chặn, hoàn tất tức thì (`dag_forwarding_completes_linear_chain_without_blocking`).
4. **Mô-đun `supervisor` (`RestartPolicy`, `SupervisorStats`, `SupervisorHandle`)**:
   - Cài đặt chính `SupervisorActor` như một Actor thực thụ nhận cả lệnh công việc từ khách (`ApplyDelta`) lẫn tín hiệu sự cố bất đồng bộ từ `PanicSentinel::drop` (`WorkerExited`) trên cùng một hộp thư `mpsc`.
   - Khi Worker vi phạm bất biến (như số dư âm) hoặc nhận `CrashNow`, caller chỉ nhận `ReplyDropped` thay vì hoảng loạn lây (`supervisor_recovers_from_spontaneous_panic_and_resets_state`), còn Supervisor đợi phản ứng qua cơ chế đăng ký sự kiện (`await_generation`, không polling), thu hồi luồng chết bằng `JoinHandle::join()` và dừng an toàn khi chạm trần `max_restarts` (`supervisor_exhausts_restart_budget_after_repeated_crashes`).

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Khi lập trình Actor, kênh `mpsc` và phong bì hồi âm đa luồng trên Rust 2024, năm mã lỗi `rustc` dưới đây là những người gác cổng quan trọng nhất — mỗi lỗi chặn đứng một lỗ hổng concurrency kinh điển ngay từ lúc biên dịch:

| Mã lỗi `rustc` | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **E0382** | ``use of moved value: `tx` `` | Di chuyển `Sender` vào luồng thứ nhất mà không `.clone()`, hoặc vô tình gọi `.send()` hai lần lên `ReplySender<T>` (vốn nhận `self` theo giá trị). | Nhân bản đầu gửi cho từng luồng: `let tx1 = tx.clone();`, và chỉ gửi trả lời đúng một lần vào phong bì `ReplySender`. |
| **E0277** | `` `Rc<String>` cannot be sent between threads safely `` / `` `Receiver<u64>` cannot be shared between threads safely `` | Gửi kiểu `!Send` (`Rc`) qua kênh tới `thread::spawn`, hoặc cố chia sẻ `Arc<Receiver<T>>` cho nhiều luồng cùng đọc dù `Receiver` là `!Sync` (Single-Consumer). | Dùng kiểu sở hữu `String` / `Arc<T>` thỏa `Send` cho thông điệp; luôn giữ `Receiver` trong tay duy nhất **một** luồng Actor. |
| **E0597** | `` `local` does not live long enough `` | Cố gửi tham chiếu mượn cục bộ `&str` qua một kênh nối tới luồng `std::thread::spawn` (yêu cầu `'static` vì luồng nền có thể sống lâu hơn stack frame hiện tại). | Chuyển sang truyền giá trị sở hữu `String` / `Vec<u8>` (zero-copy Move con trỏ Heap) hoặc dùng `std::thread::scope` khi có vòng đời có giới hạn. |
| **E0507** | ``cannot move out of `*reply` which is behind a shared reference`` | Khớp mẫu lên `&AccountMessage` (tham chiếu mượn) rồi cố lấy quyền sở hữu trường `respond_to: ReplySender<T>` để gọi `.send(val)`. | Khớp mẫu trực tiếp theo giá trị sở hữu `match msg { ... }` (vốn được `inbox.recv()` trao toàn quyền) thay vì mượn `&msg`. |
| **E0599** | ``no method named `try_send` found for struct `std::sync::mpsc::Sender<T>` `` | Nhầm lẫn giữa `mpsc::channel()` trả về `Sender` (không giới hạn, không có `try_send`) với `mpsc::sync_channel(cap)` trả về `SyncSender`. | Chuyển sang `mpsc::sync_channel(cap)` khi cần hàng đợi có giới hạn, áp lực ngược `try_send` và xử lý `TrySendError::Full`. |

### Chẩn đoán Thực tế từ `rustc --edition 2024` Cho Các Lỗi Kinh điển

Đoạn mã dưới đây (bọc trong ```` ```rust,ignore ```` để trình kiểm tra sách nhận diện là mã minh họa lỗi có chủ đích) tái tạo chính xác sáu tình huống báo lỗi trên năm mã `E0277`, `E0599`, `E0382`, `E0597`, `E0507`:

```rust,ignore
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender, channel};
use std::thread;

pub struct ReplyOnce<T>(Sender<T>);
impl<T> ReplyOnce<T> {
    pub fn send(self, val: T) {
        let _ = self.0.send(val);
    }
}

pub enum Msg {
    Ping { reply: ReplyOnce<u64> },
}

pub fn broken_move_tx() {
    let (tx, _rx) = channel::<u64>();
    thread::spawn(move || { let _ = tx.send(1); });
    thread::spawn(move || { let _ = tx.send(2); });
}

pub fn broken_rc_message(tx: Sender<Rc<String>>) {
    let payload = Rc::new(String::from("token"));
    thread::spawn(move || {
        let _ = tx.send(payload);
    });
}

pub fn broken_shared_receiver(rx: Arc<Receiver<u64>>) {
    thread::spawn(move || {
        let _ = rx.recv();
    });
}

pub fn broken_borrowed_msg() {
    let (tx, rx) = mpsc::channel::<&str>();
    let local = String::from("nap 100k");
    let _ = tx.send(local.as_str());
    thread::spawn(move || {
        let _ = rx.recv();
    });
}

pub fn broken_move_out_of_ref(msg: &Msg) {
    match msg {
        Msg::Ping { reply } => {
            let owned = *reply;
            owned.send(1);
        }
    }
}

pub fn broken_try_send_unbounded() {
    let (tx, _rx) = mpsc::channel::<u64>();
    let _ = tx.try_send(42);
}
```

Khi chạy `rustc --edition 2024 --crate-type lib` trên tệp mã nguồn đó, trình biên dịch xuất ra nguyên văn thông điệp chẩn đoán sau:

```text
error[E0277]: `Rc<String>` cannot be sent between threads safely
   --> /tmp/ch50_diag.rs:25:19
    |
 25 |       thread::spawn(move || {
    |       ------------- ^------
    |       |             |
    |  _____|_____________within this `{closure@/tmp/ch50_diag.rs:25:19: 25:26}`
    | |     |
    | |     required by a bound introduced by this call
 26 | |         let _ = tx.send(payload);
 27 | |     });
    | |_____^ `Rc<String>` cannot be sent between threads safely
    |
    = help: within `{closure@/tmp/ch50_diag.rs:25:19: 25:26}`, the trait `Send` is not implemented for `Rc<String>`
note: required because `payload` is used within this closure
   --> /tmp/ch50_diag.rs:26:25
    |
 26 |         let _ = tx.send(payload);
    |                         ^^^^^^^
note: required by a bound in `spawn`
   --> /usr/local/Cellar/rust/1.100.1/lib/rustlib/src/rust/library/std/src/thread/functions.rs:128:8
    |
125 | pub fn spawn<F, T>(f: F) -> JoinHandle<T>
...
128 |     F: Send + 'static,
    |        ^^^^ required by this bound in `spawn`

error[E0277]: `std::sync::mpsc::Receiver<u64>` cannot be shared between threads safely
   --> /tmp/ch50_diag.rs:31:19
    |
 31 |       thread::spawn(move || {
    |  _____-------------_^
    | |     |
    | |     required by a bound introduced by this call
 32 | |         let _ = rx.recv();
 33 | |     });
    | |_____^ `std::sync::mpsc::Receiver<u64>` cannot be shared between threads safely
    |
    = help: the trait `Sync` is not implemented for `std::sync::mpsc::Receiver<u64>`
    = note: required for `Arc<std::sync::mpsc::Receiver<u64>>` to implement `Send`
note: required because `rx` is used within this closure
   --> /tmp/ch50_diag.rs:32:17
    |
 32 |         let _ = rx.recv();
    |                 ^^
note: required by a bound in `spawn`
   --> /usr/local/Cellar/rust/1.100.1/lib/rustlib/src/rust/library/std/src/thread/functions.rs:128:8
    |
125 | pub fn spawn<F, T>(f: F) -> JoinHandle<T>
...
128 |     F: Send + 'static,
    |        ^^^^ required by this bound in `spawn`

error[E0599]: no method named `try_send` found for struct `std::sync::mpsc::Sender<T>` in the current scope
  --> /tmp/ch50_diag.rs:56:16
   |
56 |     let _ = tx.try_send(42);
   |                ^^^^^^^^
   |
help: there is a method `send` with a similar name
   |
56 -     let _ = tx.try_send(42);
56 +     let _ = tx.send(42);
   |

error[E0382]: use of moved value: `tx`
  --> /tmp/ch50_diag.rs:20:19
   |
18 |     let (tx, _rx) = channel::<u64>();
   |          -- move occurs because `tx` has type `std::sync::mpsc::Sender<u64>`, which does not implement the `Copy` trait
19 |     thread::spawn(move || { let _ = tx.send(1); });
   |                   -------           -- variable moved due to use in closure
   |                   |
   |                   value moved into closure here
20 |     thread::spawn(move || { let _ = tx.send(2); });
   |                   ^^^^^^^           -- use occurs due to use in closure
   |                   |
   |                   value used here after move
   |
help: consider cloning the value before moving it into the closure
   |
19 ~     let value = tx.clone();
20 ~     thread::spawn(move || { let _ = value.send(1); });
   |

error[E0597]: `local` does not live long enough
   --> /tmp/ch50_diag.rs:39:21
    |
 38 |       let local = String::from("nap 100k");
    |           ----- binding `local` declared here
 39 |       let _ = tx.send(local.as_str());
    |                       ^^^^^ borrowed value does not live long enough
 40 | /     thread::spawn(move || {
 41 | |         let _ = rx.recv();
 42 | |     });
    | |______- argument requires that `local` is borrowed for `'static`
 43 |   }
    |   - `local` dropped here while still borrowed
    |
note: requirement that the value outlives `'static` introduced here
   --> /usr/local/Cellar/rust/1.100.1/lib/rustlib/src/rust/library/std/src/thread/functions.rs:128:15
    |
128 |     F: Send + 'static,
    |               ^^^^^^^

error[E0507]: cannot move out of `*reply` which is behind a shared reference
  --> /tmp/ch50_diag.rs:48:25
   |
48 |             let owned = *reply;
   |                         ^^^^^^ move occurs because `*reply` has type `ReplyOnce<u64>`, which does not implement the `Copy` trait
   |
note: if `ReplyOnce<u64>` implemented `Clone`, you could clone the value
  --> /tmp/ch50_diag.rs:6:1
   |
 6 | pub struct ReplyOnce<T>(Sender<T>);
   | ^^^^^^^^^^^^^^^^^^^^^^^ consider implementing `Clone` for this type
...
48 |             let owned = *reply;
   |                         ------ you could clone this value
help: consider removing the dereference here
   |
48 -             let owned = *reply;
48 +             let owned = reply;
   |

error: aborting due to 6 previous errors
```

Phiên bản đã sửa sạch hoàn toàn mọi lỗi trên theo chuẩn Rust 2024 (`tx.clone()`, `Arc<String>`, sở hữu `Receiver` duy nhất bởi một Actor, truyền `String` sở hữu `'static`, khớp mẫu sở hữu `Msg`, và `sync_channel` cho `try_send`) được `rustc` chấp nhận không một cảnh báo:

```rust
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, SyncSender, channel};
use std::thread;

pub struct ReplyOnce<T>(SyncSender<T>);
impl<T> ReplyOnce<T> {
    pub fn send(self, val: T) {
        let _ = self.0.send(val);
    }
}

pub enum Msg {
    Ping { reply: ReplyOnce<u64> },
}

pub fn fixed_clone_tx() {
    let (tx, _rx) = channel::<u64>();
    let tx1 = tx.clone();
    let j1 = thread::spawn(move || { let _ = tx1.send(1); });
    let j2 = thread::spawn(move || { let _ = tx.send(2); });
    let _ = (j1.join(), j2.join());
}

pub fn fixed_arc_message(tx: SyncSender<Arc<String>>) {
    let payload = Arc::new(String::from("token"));
    let _ = thread::spawn(move || {
        let _ = tx.send(payload);
    }).join();
}

pub fn fixed_single_consumer(rx: Receiver<u64>) {
    let _ = thread::spawn(move || {
        let _ = rx.recv();
    }).join();
}

pub fn fixed_owned_msg() {
    let (tx, rx) = mpsc::channel::<String>();
    let owned = String::from("nap 100k");
    let _ = tx.send(owned);
    drop(tx);
    let _ = thread::spawn(move || {
        let _ = rx.recv();
    }).join();
}

pub fn fixed_move_by_value(msg: Msg) {
    match msg {
        Msg::Ping { reply } => reply.send(1),
    }
}

pub fn fixed_try_send_bounded() {
    let (tx, _rx) = mpsc::sync_channel::<u64>(4);
    let _ = tx.try_send(42);
}
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ

1. **Cô lập Trạng thái Thay vì Tranh chấp Khóa**: Actor giữ toàn bộ dữ liệu nghiệp vụ ở dạng riêng tư bên trong luồng sở hữu duy nhất, loại bỏ *cache-line bouncing*, *lock poisoning* và *deadlock* do khóa dùng chung.
2. **Hệ thống Kiểu Ép buộc `mpsc`**: `Sender`/`SyncSender` cài `Send + Sync` cho phép nhiều luồng gửi đồng thời, trong khi `Receiver` là `Send + !Sync` ép buộc tĩnh tính chất duy nhất một người tiêu thụ (*Single-Consumer*).
3. **Hộp thư Giới hạn & Áp lực ngược**: Luôn ưu tiên `sync_channel(capacity)` + `try_send` tại biên tiếp nhận tải ngoài để ngăn hàng đợi vô hạn gây ngập Heap (Định luật Little $L = \lambda W$).
4. **Phản hồi `oneshot` & Chuyển tiếp Tiếp nối**: `ReplySender::send(self)` trên `sync_channel(1)` ép trả lời tối đa một lần không chặn; khi giao tiếp giữa các Actor, truyền tiếp phong bì gốc thay vì chặn `.recv()` bên trong vòng lặp Actor để triệt tiêu deadlock vòng tròn.
5. **Giám sát "Let It Crash" & Tắt Êm ái**: Dùng `PanicSentinel` RAII kết hợp `JoinHandle::join()` và `RestartPolicy` để cô lập lỗi và tái khởi tạo thế hệ sạch không polling; luôn xả sạch thư còn tồn khi tắt (`DrainAndStop`).

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Nạp quỹ có kiểm soát áp lực ngược & Chuyển khoản liên Actor)**:
   Sử dụng `BankAccountHandle`, `MailboxMode`, `TransferReceipt`, và `ActorError` của crate `ch50`, viết hàm `pub fn execute_guarded_transfer(initial_a: u64, initial_b: u64, transfer_amount: u64) -> Result<(u64, u64, TransferReceipt), ActorError>`:
   - Khởi tạo hai Actor `A` và `B` với `MailboxMode::Bounded(4)`.
   - Gọi `a.transfer_to(&b, transfer_amount, Duration::from_secs(2))?`, đọc lại số dư cuối cùng của cả hai tài khoản và gọi `shutdown_and_drain` sạch sẽ trước khi trả về `(bal_a, bal_b, receipt)`.
   - Viết `#[test]` kiểm chứng cả hai trường hợp: chuyển thành công bảo toàn tổng tiền và từ chối khi thiếu số dư (`InsufficientFunds`) mà không làm sai lệch số dư hai bên.
2. **Bài tập 2 (Trung bình — Bộ định tuyến Ký quỹ Không chặn Hai chặng `EscrowRelayActor`)**:
   Sử dụng `ReplySender<T>`, `oneshot_pair`, `BankAccountHandle`, và `ActorError` của `ch50`, xây dựng một `EscrowRelayActor` nhận lệnh `EscrowOrder { buyer, seller, amount, fee, respond_to: ReplySender<Result<u64, ActorError>> }`:
   - Kiểm tra `amount > 0` và `fee < amount` (ngược lại trả `ActorError::InvalidAmount` trực tiếp qua `respond_to`).
   - Lưu ý **không bao giờ tự chặn lâu hay tạo vòng chờ**: định tuyến trừ phí hoặc kiểm tra hoàn tác an toàn bằng cách gửi lệnh `transfer_to` từ một luồng điều phối phụ hoặc chuyển tiếp phản hồi chuẩn xác sao cho hộp thư `EscrowRelayActor` tự động phân tích/thu hồi tài nguyên khi đóng. Để giữ thuần túy không chặn trong hộp thư chính của `EscrowRelayActor`, hãy cho `EscrowRelayActor` sở hữu một tài khoản ký quỹ nội bộ (`escrow_balance: u64`) và chuyển tiếp lệnh thu phí về tài khoản `fee_vault: BankAccountHandle` bằng cơ chế `AccountMessage::CreditFromTransfer` qua `mpsc::Sender` hoặc điều phối thẳng qua `BankAccountHandle::transfer_to` trên tập luồng worker an toàn. Cụ thể: hãy cài đặt `EscrowRelayActor` quản lý trạng thái ký quỹ nội bộ `escrowed_total: u64`, tiếp nhận `LockFunds { amount, respond_to }` và `ReleaseTo { amount, target_tx: std::sync::mpsc::Sender<AccountMessage>, respond_to }` gửi thẳng `AccountMessage::Deposit { amount }` mà **không gọi `recv()` bên trong vòng lặp**; chứng minh qua `#[test]` rằng nếu kênh `target_tx` đã đóng (`MailboxClosed`), `EscrowRelayActor` tự động hoàn tác `escrowed_total` về giá trị ban đầu!
3. **Bài tập 3 (Nâng cao — Kịch bản Chạy Lô Chịu lỗi cùng `SupervisorHandle`)**:
   Sử dụng `SupervisorHandle`, `RestartPolicy`, `SupervisorStats`, và `ActorError` của `ch50`, viết hàm `pub fn run_resilient_batch(initial_state: i64, max_restarts: usize, deltas: &[i64]) -> Result<(Vec<Result<i64, ActorError>>, SupervisorStats), ActorError>`:
   - Khởi tạo `SupervisorHandle::spawn(initial_state, RestartPolicy::new(max_restarts)?)?`.
   - Duyệt từng `delta` trong `deltas`, gọi `sup.apply(delta, Duration::from_secs(2))` và đẩy kết quả vào `Vec`. Nếu một bước trả về `Err(ActorError::ReplyDropped)` (Worker vừa sập vì vi phạm bất biến trạng thái âm!), hãy gọi `sup.await_generation(expected_next_gen, Duration::from_secs(2))` (nếu Supervisor báo `RestartBudgetExhausted`, dừng ngay vòng lặp và trả về kết quả kèm `stats`), còn nếu phục hồi thành công thì tăng `expected_next_gen` và xử lý tiếp các `delta` còn lại!
   - Viết `#[test]` kiểm chứng cả tình huống phục hồi sau 1 lần sập lẫn tình huống cạn kiệt ngân sách `max_restarts = 1` ở lần sập thứ 2.

---

### Gợi ý & Lời giải

<details>
<summary><b>Bài tập 1 — Gợi ý</b></summary>

Dùng `BankAccountHandle::spawn("SRC", initial_a, MailboxMode::Bounded(4))?` và tương tự cho `"DST"`. Chú ý khi `a.transfer_to(&b, transfer_amount, timeout)` trả về `Err(err)`, vẫn nhớ gọi `shutdown_and_drain` và `.join()` cho sạch luồng (hoặc thu hồi qua `drop`) trước khi trả lỗi ra ngoài!
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
use std::time::Duration;

pub fn execute_guarded_transfer(
    initial_a: u64,
    initial_b: u64,
    transfer_amount: u64,
) -> Result<(u64, u64, TransferReceipt), ActorError> {
    let timeout = Duration::from_secs(2);
    let (a, ja) = BankAccountHandle::spawn("A_EX1", initial_a, MailboxMode::Bounded(4))?;
    let (b, jb) = BankAccountHandle::spawn("B_EX1", initial_b, MailboxMode::Bounded(4))?;

    let res = a.transfer_to(&b, transfer_amount, timeout);
    let bal_a = a.get_balance()?;
    let bal_b = b.get_balance()?;

    let _ = a.shutdown_and_drain(timeout)?;
    let _ = b.shutdown_and_drain(timeout)?;
    let _ = ja.join();
    let _ = jb.join();

    let receipt = res?;
    Ok((bal_a, bal_b, receipt))
}

#[test]
fn exercise_1_guarded_transfer_conserves_balances() {
    let (bal_a, bal_b, receipt) = execute_guarded_transfer(500, 150, 200).unwrap();
    assert_eq!(bal_a, 300);
    assert_eq!(bal_b, 350);
    assert_eq!(receipt.amount, 200);
    assert_eq!(receipt.target_new_balance, 350);

    let err = execute_guarded_transfer(50, 150, 200).unwrap_err();
    assert_eq!(
        err,
        ActorError::InsufficientFunds {
            available: 50,
            requested: 200
        }
    );
}
```

Mẫu này kết hợp hộp thư có giới hạn `Bounded(4)`, chuyển tiếp tiếp nối không chặn `transfer_to`, và tắt êm ái `shutdown_and_drain` để bảo đảm tổng tiền hai tài khoản luôn bất biến và không rò rỉ luồng OS kể cả trên nhánh lỗi thiếu số dư.
</details>

<details>
<summary><b>Bài tập 2 — Gợi ý</b></summary>

Định nghĩa `enum EscrowMsg { LockFunds { amount: u64, respond_to: ReplySender<Result<u64, ActorError>> }, ReleaseTo { amount: u64, target_tx: std::sync::mpsc::Sender<AccountMessage>, respond_to: ReplySender<Result<u64, ActorError>> }, QueryEscrow(ReplySender<u64>) }`. Khi `target_tx.send(AccountMessage::Deposit { amount })` trả `Err(_)`, hoàn tác `escrowed_total += amount` và gửi `Err(ActorError::TargetUnavailable("kênh đích đã đóng"))` qua `respond_to`.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

pub enum EscrowMsg {
    LockFunds {
        amount: u64,
        respond_to: ReplySender<Result<u64, ActorError>>,
    },
    ReleaseTo {
        amount: u64,
        target_tx: Sender<AccountMessage>,
        respond_to: ReplySender<Result<u64, ActorError>>,
    },
    QueryEscrow {
        respond_to: ReplySender<u64>,
    },
}

pub struct EscrowRelayActor {
    escrowed_total: u64,
    inbox: Receiver<EscrowMsg>,
}

impl EscrowRelayActor {
    pub fn spawn() -> (Sender<EscrowMsg>, thread::JoinHandle<u64>) {
        let (tx, rx) = mpsc::channel();
        let actor = Self {
            escrowed_total: 0,
            inbox: rx,
        };
        let join = thread::spawn(move || actor.run());
        (tx, join)
    }

    fn run(mut self) -> u64 {
        while let Ok(msg) = self.inbox.recv() {
            match msg {
                EscrowMsg::LockFunds { amount, respond_to } => {
                    if amount == 0 {
                        let _ = respond_to.send(Err(ActorError::InvalidAmount("amount phải > 0")));
                    } else if let Some(next) = self.escrowed_total.checked_add(amount) {
                        self.escrowed_total = next;
                        let _ = respond_to.send(Ok(self.escrowed_total));
                    } else {
                        let _ = respond_to.send(Err(ActorError::IntegerOverflow));
                    }
                }
                EscrowMsg::ReleaseTo {
                    amount,
                    target_tx,
                    respond_to,
                } => {
                    if amount == 0 {
                        let _ = respond_to.send(Err(ActorError::InvalidAmount("amount phải > 0")));
                        continue;
                    }
                    if self.escrowed_total < amount {
                        let _ = respond_to.send(Err(ActorError::InsufficientFunds {
                            available: self.escrowed_total,
                            requested: amount,
                        }));
                        continue;
                    }
                    self.escrowed_total -= amount;
                    if target_tx.send(AccountMessage::Deposit { amount }).is_err() {
                        // Đích đã đóng -> hoàn tác ngay trong trạng thái riêng của Actor
                        self.escrowed_total += amount;
                        let _ = respond_to.send(Err(ActorError::TargetUnavailable(
                            "hộp thư nhận ký quỹ đã đóng",
                        )));
                    } else {
                        let _ = respond_to.send(Ok(self.escrowed_total));
                    }
                }
                EscrowMsg::QueryEscrow { respond_to } => {
                    let _ = respond_to.send(self.escrowed_total);
                }
            }
        }
        self.escrowed_total
    }
}

#[test]
fn exercise_2_escrow_relay_rolls_back_on_closed_target() {
    let timeout = Duration::from_secs(2);
    let (escrow_tx, escrow_join) = EscrowRelayActor::spawn();

    let (rtx, rrx) = oneshot_pair();
    escrow_tx
        .send(EscrowMsg::LockFunds {
            amount: 300,
            respond_to: rtx,
        })
        .unwrap();
    assert_eq!(rrx.recv_timeout(timeout).unwrap(), Ok(300));

    // Tạo một kênh đích đã bị đóng receiver
    let (closed_tx, closed_rx) = mpsc::channel::<AccountMessage>();
    drop(closed_rx);

    let (rel_tx, rel_rx) = oneshot_pair();
    escrow_tx
        .send(EscrowMsg::ReleaseTo {
            amount: 120,
            target_tx: closed_tx,
            respond_to: rel_tx,
        })
        .unwrap();
    assert!(matches!(
        rel_rx.recv_timeout(timeout).unwrap(),
        Err(ActorError::TargetUnavailable(_))
    ));

    // Kiểm tra quỹ ký quỹ vẫn bảo toàn nguyên 300
    let (qtx, qrx) = oneshot_pair();
    escrow_tx
        .send(EscrowMsg::QueryEscrow { respond_to: qtx })
        .unwrap();
    assert_eq!(qrx.recv_timeout(timeout).unwrap(), 300);

    drop(escrow_tx);
    assert_eq!(escrow_join.join().unwrap(), 300);
}
```

Đoạn mã minh họa trọn vẹn kỷ luật Actor: `EscrowRelayActor` không bao giờ gọi `recv()` lồng vào kênh ngoài trong vòng lặp xử lý, dùng `oneshot_pair` trả lời duy nhất một lần, và dựa vào lỗi `SendError` của `mpsc` để hoàn tác chính xác tiền ký quỹ khi đầu nhận đã đóng.
</details>

<details>
<summary><b>Bài tập 3 — Gợi ý</b></summary>

Theo dõi `let mut expected_gen = 1_u64;`. Mỗi lần `sup.apply(delta, timeout)` trả về `Err(ActorError::ReplyDropped)`, tăng `expected_gen += 1` và gọi `sup.await_generation(expected_gen, timeout)`: nếu trả `Ok(_)` thì tiếp tục vòng lặp trên Worker mới sạch sẽ, nếu trả `Err(ActorError::RestartBudgetExhausted { .. })` thì thoát sớm và trả về kết quả tích lũy cùng `sup.shutdown(timeout)?`.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
use std::time::Duration;

pub fn run_resilient_batch(
    initial_state: i64,
    max_restarts: usize,
    deltas: &[i64],
) -> Result<(Vec<Result<i64, ActorError>>, SupervisorStats), ActorError> {
    let timeout = Duration::from_secs(2);
    let (sup, join) = SupervisorHandle::spawn(initial_state, RestartPolicy::new(max_restarts)?)?;
    let mut outcomes = Vec::with_capacity(deltas.len());
    let mut expected_gen = 1_u64;

    for &delta in deltas {
        let res = sup.apply(delta, timeout);
        let crashed = matches!(res, Err(ActorError::ReplyDropped));
        outcomes.push(res);
        if crashed {
            expected_gen += 1;
            if let Err(ActorError::RestartBudgetExhausted { .. }) =
                sup.await_generation(expected_gen, timeout)
            {
                break;
            }
        }
    }

    let stats = sup.shutdown(timeout)?;
    let _ = join.join();
    Ok((outcomes, stats))
}

#[test]
fn exercise_3_resilient_batch_recovers_and_enforces_restart_budget() {
    // Kịch bản 1: phục hồi sau 1 lần sập vì delta = -999
    let (outcomes, stats) = run_resilient_batch(100, 2, &[20, -999, 15]).unwrap();
    assert_eq!(
        outcomes,
        vec![Ok(120), Err(ActorError::ReplyDropped), Ok(115)]
    );
    assert_eq!(stats.active_generation, 2);
    assert_eq!(stats.total_restarts, 1);
    assert!(!stats.exhausted);

    // Kịch bản 2: cạn ngân sách max_restarts = 1 ở lần sập thứ hai
    let (outcomes2, stats2) = run_resilient_batch(50, 1, &[-200, -200, 10]).unwrap();
    assert_eq!(
        outcomes2,
        vec![Err(ActorError::ReplyDropped), Err(ActorError::ReplyDropped)]
    );
    assert!(stats2.exhausted);
    assert_eq!(stats2.total_restarts, 1);
}
```

Bài giải cho thấy cách tầng caller phối hợp với cơ chế giám sát phản ứng của `SupervisorHandle`: không dùng `sleep` dò trạng thái, chịu được sự cố đột ngột của Worker qua `ReplyDropped` + `await_generation`, và tự động dừng an toàn khi ngân sách khởi động lại cạn kiệt.
</details>

---

## Tài liệu gốc & Đọc thêm

1. Diego Ongaro & John Ousterhout — *In Search of an Understandable Consensus Algorithm (Raft)* (USENIX ATC, 2014).
2. Seth Gilbert & Nancy Lynch — *Brewer's Conjecture and the Feasibility of Consistent, Available, Partition-Tolerant Web Services* (ACM SIGACT News, 2002 — Định lý CAP).
3. Luca Palmieri — *Zero To Production In Rust* (2022) & *Tokio Asynchronous Runtime Architecture* (<https://tokio.rs/tokio/tutorial>).
