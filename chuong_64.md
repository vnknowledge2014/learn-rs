# Chương 64: Hệ điều hành từ bên trong — Lập lịch CPU, Bộ nhớ ảo & Bế tắc (Operating Systems Internals)

> **Phạm vi thực thi (Clean-Room vs Production):** Crate chính `code/ch64` mô phỏng tất định nhân HĐH (bộ lập lịch MLFQ, bảng trang MMU/TLB, thuật toán thay trang & Banker tránh deadlock) **thuần `std`** trên user-space để mọi `#[test]` chạy được trên macOS/Linux/Windows; nhân OS thật đòi hỏi `#![no_std]`, bootloader và ngắt phần cứng (xem tiếp [Chương 66](./chuong_66.md)).

## Giới thiệu & Mục tiêu học tập

Trong suốt 63 chương trước, mọi chương trình Rust bạn viết đều ngầm dựa vào một lớp hạ tầng ẩn phía dưới phần mềm ứng dụng: gọi `std::thread::spawn` để chạy song song nhiều luồng như ở [Chương 40](./chuong_40.md) và [Chương 50](./chuong_50.md), xin cấp phát vùng nhớ cho `Vec` trên Heap như ở [Chương 05](./chuong_05.md) và [Chương 26](./chuong_26.md), hay mở socket mạng bất đồng bộ với `epoll` như ở [Chương 49](./chuong_49.md). Người điều phối thầm lặng đứng sau toàn bộ các thao tác đó chính là **nhân hệ điều hành (*Operating System Kernel*)**. Nếu [Chương 37](./chuong_37.md) đã phác họa tấm bản đồ tĩnh của không gian địa chỉ ảo trong một tiến trình, thì Chương 64 mở hẳn nắp ca-pô để phân tích cơ chế động bên trong trọng tài tối cao của máy tính: cách nhân phân chia từng lát thời gian CPU, cách phần cứng MMU phối hợp với thuật toán thay trang để tạo ảo giác RAM vô tận, và cách hệ thống phát hiện hoặc ngăn chặn trạng thái treo cứng vĩnh viễn do bế tắc.

Những quy luật này không phải lý thuyết hàn lâm xa rời thực tế. Dưới đây là ba sự cố kỹ nghệ nổi tiếng chứng minh rằng sự thiếu hiểu biết về nội tại hệ điều hành có thể đánh sập cả tàu vũ trụ lẫn cụm máy chủ sản xuất quy mô lớn:

1. **Sự cố Đảo ngược Ưu tiên trên Tàu tự hành Mars Pathfinder (1997)**: Vài ngày sau khi hạ cánh lên sao Hỏa, hệ thống máy tính nhúng của Mars Pathfinder liên tục bị bộ đếm giám sát (*watchdog timer*) ép khởi động lại giữa chừng, làm gián đoạn quá trình gửi dữ liệu khoa học về Trái Đất. Nguyên nhân gốc rễ không phải lỗi phần cứng vũ trụ, mà là một kịch bản lập lịch kinh điển mang tên **đảo ngược ưu tiên (*Priority Inversion*)**: một tác vụ khí tượng ưu tiên thấp đang giữ một khóa mutex chia sẻ trên bus thông tin; trước khi kịp trả khóa, nó bị hàng loạt tác vụ truyền thông ưu tiên trung bình chen ngang chiếm CPU (*preemption*). Kết quả là tác vụ quản lý bus ưu tiên cao nhất bị kẹt chờ mutex của tác vụ ưu tiên thấp, không chạy được cho tới lúc bộ giám sát kết luận hệ thống đã treo cứng và ra lệnh reset toàn bộ tàu. Bài học đó buộc mọi kỹ sư hệ thống phải hiểu rõ sự khác biệt giữa ưu tiên tĩnh, mức độ công bằng và cơ chế chống đói của bộ lập lịch.
2. **Bão Lỗi trang theo Yêu cầu & Vòng xoáy *Thrashing* trên Máy chủ Dữ liệu**: Một lập trình viên viết `Vec::with_capacity(10_000_000)` để chuẩn bị bộ đệm cho bảng băm lớn ở [Chương 30](./chuong_30.md) và thấy lệnh hoàn tất trong chưa đầy vài chục micro-giây, nên kết luận việc cấp phát bộ nhớ gần như miễn phí. Thế nhưng ngay khi vòng lặp đầu tiên điền dữ liệu vào từng phần tử, độ trễ vọt lên hàng trăm mili-giây và tải hệ thống tăng đột biến. Lý do nằm ở cơ chế **cấp phát lười biếng (*Demand Paging*)**: khi bạn xin vài trăm megabyte từ `mmap`, nhân hệ điều hành chỉ ghi nhận dải địa chỉ ảo vào cấu trúc quản lý chứ chưa gán một khung RAM vật lý nào. Từng trang nhớ `4 KiB` chỉ thực sự được gán khung vật lý khi CPU phát sinh **lỗi trang (*page fault*)** ở lần ghi đầu tiên. Tệ hơn nữa, nếu tổng kích thước tập làm việc (*working set*) của các tiến trình vượt quá RAM vật lý thật, hệ thống rơi vào thảm họa **tráo trang liên miên (*thrashing*)**: CPU dành gần như toàn bộ thời gian chờ đọc ghi trang từ đĩa cứng hoặc SSD thay vì thực thi mã lệnh, khiến hiệu suất sụt xuống sát mức không.
3. **Bế tắc AB–BA ở Máy chủ 0% CPU (*Silent Lock-Ordering Deadlock*)**: Một dịch vụ xử lý giao dịch đang phục vụ bình thường bỗng nhiên ngừng trả lời mọi yêu cầu mới, nhưng đồ thị giám sát lại hiển thị mức sử dụng CPU bằng `0%`, không có lỗi hoảng loạn (`panic!`), cũng không có dấu hiệu rò rỉ bộ nhớ. Kiểm tra ngăn xếp luồng cho thấy luồng A đang giữ khóa `Mutex<Account>` và chờ khóa `Mutex<Ledger>`, trong khi luồng B giữ `Mutex<Ledger>` và chờ khóa `Mutex<Account>`. Cả hai luồng nằm trong trạng thái ngủ chờ vô thời hạn vì chúng đã vô tình dựng nên một **chu trình chờ đợi** khép kín thỏa mãn trọn vẹn bốn điều kiện Coffman của bế tắc.

Chương này kết nối trực tiếp với nền tảng quản lý bộ nhớ Ngăn xếp/Heap tại [Chương 05](./chuong_05.md), quy tắc sở hữu và mượn ở [Chương 06](./chuong_06.md)–[Chương 08](./chuong_08.md), xử lý lỗi tường minh qua `Result` tại [Chương 11](./chuong_11.md), cấu trúc dữ liệu hàng đợi/bảng băm/đồ thị ở [Chương 28](./chuong_28.md) và [Chương 30](./chuong_30.md), bộ đệm LRU tại [Chương 32](./chuong_32.md), bản đồ bộ nhớ tiến trình tại [Chương 37](./chuong_37.md), lập trình bất đồng bộ và kênh giao tiếp tại [Chương 49](./chuong_49.md)–[Chương 50](./chuong_50.md), kỷ luật kiểm thử tất định không phụ thuộc đồng hồ thật tại [Chương 55](./chuong_55.md), đồng thời đặt nền móng trực tiếp cho tầng mạng máy tính ở [Chương 65](./chuong_65.md). Toàn bộ thuật ngữ Việt–Anh trong bài được chuẩn hóa thống nhất theo [GLOSSARY.md](./GLOSSARY.md).

Mục tiêu học tập của chương này:
- Phân tích cấu trúc khối điều khiển tiến trình (PCB), năm trạng thái và chi phí chuyển ngữ cảnh.
- Cài đặt năm bộ lập lịch CPU: FCFS, SJF, SRTF, Round-Robin và hàng đợi MLFQ chống đói.
- Theo dõi phép dịch địa chỉ ảo qua TLB, bảng trang và quyền bảo vệ phần cứng.
- So sánh bốn thuật toán thay trang và chứng minh nghịch lý Bélády trên thuật toán FIFO.
- Phát hiện bế tắc bằng đồ thị chờ đợi và phòng ngừa qua thứ tự khóa toàn cục.
- Thẩm định trạng thái cấp phát an toàn bằng thuật toán Chủ nhà băng (Banker's algorithm).
- Thiết kế mô phỏng nhân hệ điều hành thuần std bằng Rust 2024 với kiểm thử tất định.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Trước khi bước vào mã nguồn Rust và các cấu trúc bit phần cứng, hãy gộp ba nhiệm vụ tưởng chừng rời rạc của hệ điều hành — lập lịch CPU, phân trang bộ nhớ ảo và kiểm soát bế tắc — thành một bức tranh trực quan dễ nhớ: **một phòng khám đa khoa, một thư viện kho sách khổng lồ, và những chiếc cửa hẹp nơi hai người giữ chìa khóa của nhau**.

```text
┌────────────────────────────────────────────────────────────────────────────────────────────┐
│     HÌNH TƯỢNG TỔNG HỢP: BA BÀI TOÁN PHÂN PHỐI TÀI NGUYÊN HỮU HẠN CỦA HỆ ĐIỀU HÀNH         │
├────────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                            │
│  [1] LẬP LỊCH CPU = MỘT BÁC SĨ DUY NHẤT PHỤC VỤ HÀNG CHỤC BỆNH NHÂN (TIẾN TRÌNH)           │
│      • Bệnh án (PCB): ghi rõ tên, mã số, triệu chứng, đã khám tới bước nào để đổi người    │
│        vẫn nhớ việc. Đổi bệnh nhân tốn công cất hồ sơ cũ & làm quen hồ sơ mới (Context SW) │
│      • FCFS       : Ai tới trước khám trước. Một ca mổ 2 tiếng chặn cả 10 người xin đơn    │
│                     thuốc 30 giây phía sau → "Hiệu ứng đoàn xe" (Convoy Effect).           │
│      • SJF / SRTF : Ca nhanh nhất vào trước (hoặc cắt ngang ca dài khi có ca siêu ngắn).   │
│                     Giảm thời gian chờ TB tối đa, nhưng ca nặng có nguy cơ ngồi chờ đói!   │
│      • Round-Robin: Mỗi người đúng 10 phút; hết giờ ra xếp lại cuối hàng. Ai cũng được     │
│                     phục vụ kịp thời, nhưng tốn công chuyển ngữ cảnh nhiều lần hơn.        │
│      • MLFQ       : Mới tới vào quầy nhanh (10 phút); ai khám lâu tự động lùi xuống quầy   │
│                     chuyên sâu (30 phút); cuối mỗi giờ kéo toàn bộ người chờ lâu lên lại!  │
│                                                                                            │
│  [2] BỘ NHỚ ẢO = THƯ VIỆN KHO 1 TRIỆU CUỐN SÁCH NHƯNG BÀN ĐỌC CHỈ ĐẶT ĐƯỢC 4 CUỐN          │
│      • Kho đĩa cứng/SSD: 1.000.000 trang sách.   Bàn đọc RAM vật lý: đúng 4 chỗ trống.     │
│      • Tờ giấy nhớ trước mặt (TLB): nhớ sẵn 4 cuốn vừa tra → đọc ngay trong 1 nhịp.        │
│      • Sổ mục lục (Page Table): không có trên giấy nhớ thì phải tra sổ → chậm gấp 100×.    │
│      • Lỗi trang (Page Fault): sách chưa lên bàn → chạy vào kho lấy → chậm gấp 100.000×!   │
│      • Bàn đầy phải cất bớt 1 cuốn:                                                        │
│        - FIFO : cất cuốn lấy ra sớm nhất (đôi khi cất nhầm cuốn sắp dùng — Bélády!).       │
│        - Clock: dán một mẩu giấy đánh dấu; quét vòng, thấy dấu thì bóc ra tha cho 1 lượt.  │
│        - LRU  : cất cuốn lâu nhất không ai chạm tới (bám sát thói quen người đọc).         │
│        - OPT  : cất cuốn lâu nhất mới cần lại (đòi hỏi khả năng tiên tri tương lai!).      │
│                                                                                            │
│  [3] BẾ TẮC = HAI NGƯỜI CÙNG CẦM CHÌA KHÓA VÀ CHỜ NHAU Ở CỬA HẸP                           │
│      • Tiến trình P1 giữ Búa, đòi Thang.  Tiến trình P2 giữ Thang, đòi Búa.                │
│      • Đồ thị chờ: P1 ──cần──► P2 ──cần──► P1 (tạo chu trình khép kín = BẾ TẮC!).          │
│      • Phòng ngừa: Quy ước đánh số (1 = Búa, 2 = Thang): mọi người PHẢI lấy số nhỏ trước.  │
│      • Chủ nhà băng: Chỉ cho vay vốn nếu chắc chắn sau khi xong việc mọi người trả đủ.     │
└────────────────────────────────────────────────────────────────────────────────────────────┘
```

Điều thú vị nhất trong thiết kế hệ điều hành thực thụ là **ba phân hệ trên không bao giờ vận hành tách rời nhau**. Hãy quan sát chuỗi phản ứng dây chuyền chỉ trong vài mili-giây khi một tiến trình chạm phải một trang nhớ chưa có trong RAM:

1. Tiến trình A đang ở trạng thái **Đang chạy (*Running*)** trên CPU và thực hiện lệnh đọc một địa chỉ ảo.
2. Phần cứng **MMU (*Memory Management Unit*)** tra **TLB (*Translation Lookaside Buffer*)** bị trượt, đi bộ xuống **Bảng trang (*Page Table*)** và phát hiện bit `present = 0` → kích hoạt ngắt **lỗi trang (*page fault*)**.
3. Vì việc nạp trang từ ổ đĩa NVMe tốn khoảng `100` micro-giây (tương đương hàng trăm nghìn chu kỳ CPU), nhân hệ điều hành không để CPU ngồi không: nó chuyển tiến trình A từ `Running` sang **Chờ (*Waiting*)** ngay lập tức.
4. Bộ **lập lịch CPU** chọn tiến trình B từ hàng đợi **Sẵn sàng (*Ready*)** và thực hiện **chuyển ngữ cảnh (*context switch*)** — thao tác này đồng thời làm mới hoặc vô hiệu hóa các mục **TLB** cũ của A trên phần cứng không hỗ trợ thẻ tiến trình.
5. Nếu bàn đọc RAM đã chật kín, thuật toán **thay trang (*page replacement*)** chọn một khung nhớ nạn nhân để giải phóng chỗ cho trang mới của A.
6. Cuối cùng, khi bộ điều khiển DMA hoàn tất đọc dữ liệu từ ổ đĩa, nhân xử lý ngắt, đánh dấu trang của A là `present = 1`, rồi đẩy A quay về hàng đợi `Ready`. Nếu trong lúc đó hai luồng của A hoặc B khóa tài nguyên theo thứ tự ngược nhau để bảo vệ bảng trang hoặc bộ đệm, nguy cơ **bế tắc (*deadlock*)** lại xuất hiện ở tầng đồng bộ hóa.

Hiểu trọn vẹn bức tranh liên kết này biến những hiện tượng từng mang vẻ "huyền bí" — từ kết quả benchmark đa luồng nhảy múa khó hiểu cho tới máy chủ treo ở `0%` CPU — thành các cơ chế nhân quả rành mạch hoàn toàn có thể đo đạc và kiểm chứng.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Tiến trình, Khối điều khiển (PCB), Vòng đời 5 trạng thái & Chi phí Chuyển ngữ cảnh

Một **chương trình (*Program*)** trên ổ đĩa chỉ là một tệp nhị phân tĩnh (định dạng ELF trên Linux, PE trên Windows hoặc Mach-O trên macOS như bạn đã thấy ở [Chương 41](./chuong_41.md)). Chỉ khi hệ điều hành nạp tệp đó vào không gian địa chỉ ảo, dựng ngăn xếp thực thi và cấp định danh riêng, nó mới trở thành một **tiến trình (*Process*)** sống động. Để điều phối đồng thời hàng trăm tiến trình trên vài lõi CPU vật lý, nhân hệ điều hành cấp phát cho mỗi tiến trình một cấu trúc dữ liệu trung tâm gọi là **Khối điều khiển tiến trình (*Process Control Block — PCB*)**.

Bên trong nhân hệ điều hành thực (chẳng hạn `struct task_struct` trên Linux hay `KPROCESS`/`EPROCESS` trên Windows), một PCB lưu trữ bốn nhóm thông tin sống còn:

- **Định danh & trạng thái lập lịch**: Mã tiến trình (`pid`), trạng thái hiện hành (`ProcessState`), mức độ ưu tiên, tổng thời gian CPU đã dùng và thời điểm đến.
- **Ngữ cảnh phần cứng CPU (*CPU Context*)**: Giá trị con trỏ lệnh (`RIP` trên x86-64, `PC` trên ARM64), con trỏ ngăn xếp (`RSP`/`SP`), toàn bộ tập thanh ghi đa dụng và thanh ghi cờ trạng thái. Đây là ảnh chụp chính xác giúp tiến trình tạm dừng tại đúng một chỉ thị máy rồi chạy tiếp mà không hề hay biết mình từng bị gián đoạn.
- **Thông tin quản lý bộ nhớ**: Con trỏ tới gốc bảng trang của tiến trình (thanh ghi `CR3` trên x86-64 hoặc `TTBR0_EL1` trên ARM64), giới hạn các phân vùng `.text`, `.rodata`, Heap, Stack ([Chương 37](./chuong_37.md)).
- **Tài nguyên I/O & hạch toán**: Bảng mô tả tệp đang mở (*file descriptors*), socket mạng, các khóa đang nắm giữ và thống kê số lỗi trang.

#### Máy trạng thái 5 bước trong `pcb::Process`

Suốt vòng đời từ khi sinh ra tới lúc thu hồi, một tiến trình chỉ có thể dịch chuyển dọc theo các cạnh hợp lệ của máy trạng thái năm đỉnh:

```text
MÁY TRẠNG THÁI 5 BƯỚC CỦA TIẾN TRÌNH (`ProcessState` TRONG `ch64`)
────────────────────────────────────────────────────────────────────────────────────────

    khởi tạo PCB           bộ lập lịch chọn (dispatch)
   ──────────────► [ New ] ──────────────► [ Ready ] ◄──────────────┐
                                              │  ▲                  │
                           được cấp CPU       │  │ hết lượng tử     │ I/O hoàn tất
                          (context switch)    ▼  │ / bị tiếm quyền  │ (ngắt phần cứng)
                                           [ Running ] ─────────────┤
                                              │                     │
                                              │ thoát (exit)        ▼
                                              ▼                 [ Waiting ]
                                          [ Finished ]          (tự nhả CPU)
```

Trong `code/ch64/src/main.rs`, phương thức `Process::can_transition(from, to)` và `Process::transition_to(next)` đóng vai trò người gác cổng bất biến: một tiến trình đang ở trạng thái `New` không thể nhảy cóc thẳng tới `Finished` hay `Waiting`; và một tiến trình đang `Waiting` (đợi ổ đĩa hoặc gói tin mạng) bắt buộc phải quay về `Ready` chứ không bao giờ tự ý nhảy thẳng lên `Running` mà bỏ qua hàng đợi của bộ lập lịch. Điểm then chốt ở cạnh `Running -> Waiting`: khi một tiến trình gọi hàm đọc đĩa hay đọc socket đồng bộ, nó **tự nguyện** nhường CPU ngay lập tức, giải phóng lõi tính toán cho các tiến trình khác trong hàng `Ready`. Đây chính là cơ sở vật lý giải thích vì sao ngay cả mô hình đa luồng chặn (blocking I/O) vẫn phục vụ được nhiều tác vụ song song — dù mô hình bất đồng bộ `epoll`/`kqueue` ở [Chương 49](./chuong_49.md) còn tiến xa hơn bằng cách dồn hàng chục nghìn trạng thái chờ vào một vòng lặp sự kiện duy nhất mà không cần một ngăn xếp `2 MiB` hay một chuyển ngữ cảnh nhân cho từng kết nối.

#### Chi phí trực tiếp vs Chi phí gián tiếp của Chuyển ngữ cảnh (*Context Switch*)

Thao tác chuyển ngữ cảnh bao gồm việc lưu tập thanh ghi của tiến trình cũ vào ngăn xếp nhân/PCB, cập nhật con trỏ bảng trang (`CR3`), rồi nạp tập thanh ghi của tiến trình mới. Về mặt **trực tiếp**, vài trăm chỉ thị sao chép thanh ghi và chuyển chế độ *User–Kernel* chỉ tiêu tốn khoảng `1–5` micro-giây trên CPU hiện đại. Tuy nhiên, kỹ sư hiệu năng cao luôn cảnh giác với **chi phí gián tiếp (*indirect cost*)** lớn hơn gấp hàng chục lần:

1. **Làm lạnh Bộ nhớ đệm CPU (*Cache Pollution*)**: Dữ liệu và chỉ thị của tiến trình cũ đang nằm ấm trong `L1` (`~1 ns`) và `L2` (`~4 ns`) bị tiến trình mới ghi đè dần. Khi tiến trình cũ quay lại chạy ở lượt sau, hàng loạt truy cập đầu tiên đều trượt cache và phải xuống tận RAM (`~100 ns`).
2. **Xóa sạch hoặc Vô hiệu hóa TLB (*TLB Shootdown / Flush*)**: Nếu phần cứng hoặc nhân hệ điều hành thay đổi bảng trang khi chuyển tiến trình mà không gắn định danh không gian địa chỉ (`PCID` trên x86-64 hoặc `ASID` trên ARM64), toàn bộ bộ đệm dịch địa chỉ TLB bị xóa sạch. Hàng loạt truy cập địa chỉ ảo tiếp theo đều dính **TLB miss**, ép MMU đi bộ qua cây bảng trang bốn cấp trong DRAM. Trong crate `ch64`, hàm `SimulatedMmu::on_context_switch()` mô phỏng chính xác chi phí gián tiếp này bằng cách gọi `tlb.flush()`.

#### Phân tích Quyền Sở hữu & Vay mượn `[R W O]` kiểu Aquascope trong `ch64`

Cách thiết kế chữ ký hàm trong Rust 2024 phản ánh trực tiếp ranh giới sở hữu tài nguyên giữa nhân hệ điều hành và dữ liệu đầu vào:

```text
TRUY VẾT QUYỀN SỞ HỮU & MƯỢN [R W O] TRONG API CỦA `ch64`
────────────────────────────────────────────────────────────────────────────────────────

[1] ĐƯỜNG ỐNG LẬP LỊCH: `schedule_mlfq(mut procs: Vec<Process>, config: &MlfqConfig)`
    • `procs: Vec<Process>`  ──► Chuyển quyền sở hữu [O]: bộ lập lịch TỰ DO sắp xếp, sửa
                                 `state`, `remaining`, `start`, `end` rồi trả lại trong
                                 `ScheduleResult { processes, .. }`. Người gọi không thể
                                 vô tình đọc bản `procs` cũ đang dở dang (chặn E0382)!
    • `config: &MlfqConfig`  ──► Mượn bất biến [R - -]: dùng chung một cấu hình giữa nhiều
                                 lượt mô phỏng mà không cần sao chép `Vec<u64>`.

[2] BỘ MÔ PHỎNG MMU: `mmu.translate(virtual_addr: u64, access: AccessKind)`
    • `&mut self`            ──► Mượn độc quyền [R W -] chỉ tồn tại trong phạm vi lời gọi
                                 để cập nhật `tlb`, bit `referenced`/`dirty` và `MmuStats`.
    • Kết quả `TranslationOutcome` là kiểu `Copy` toàn trị (chỉ chứa số nguyên và `bool`),
      nên sau khi `translate()` trả về, khóa `&mut mmu` được giải phóng NGAY LẬP TỨC!

[3] PHÁT HIỆN BẾ TẮC: `wfg.has_deadlock(&self) -> Option<Vec<u32>>`
    • `&self`                ──► Giữ đồ thị cạnh bất biến [R - -]: nhiều tác vụ kiểm toán có
                                 thể đọc đồ thị đồng thời; mọi trạng thái tạm (`color`, `path`)
                                 sống gọn trong khung ngăn xếp cục bộ của hàm `has_deadlock`.
```

---

### 2. Năm thuật toán Lập lịch CPU: Từ Hiệu ứng Đoàn xe đến Hàng đợi Phản hồi Nhiều mức

Để đánh giá công bằng các chiến lược phân bổ CPU, nhân hệ điều hành không đo bằng cảm tính mà sử dụng bốn thước đo định lượng chuẩn mực (tất cả đều được tính trực tiếp trong `pcb::summarize_schedule`):

- **Thời gian quay vòng (*Turnaround Time*)**: $T_{\text{turnaround}} = T_{\text{finish}} - T_{\text{arrival}}$. Đo tổng thời gian từ lúc người dùng gửi công việc cho tới khi kết quả hoàn tất toàn bộ.
- **Thời gian chờ (*Waiting Time*)**: $T_{\text{wait}} = T_{\text{turnaround}} - T_{\text{burst}}$. Đo tổng thời gian tiến trình nằm mòn mỏi trong hàng `Ready` mà không được chạm vào CPU.
- **Thời gian đáp ứng (*Response Time*)**: $T_{\text{response}} = T_{\text{first\_run}} - T_{\text{arrival}}$. Đo thời gian từ lúc đến tới **lần đầu tiên** tiến trình được chạy trên CPU — thước đo quyết định độ mượt của giao diện người dùng (UI) và máy chủ tương tác.
- **Số lần chuyển ngữ cảnh & Mức sử dụng CPU**: Cho biết chi phí phụ trội cho bộ lập lịch và tỷ lệ thời gian lõi CPU thực sự làm việc có ích.

Hãy theo dõi tập bốn tiến trình mẫu trong `main.rs` của `ch64` để thấy con số khác biệt rõ rệt ra sao giữa năm thuật toán:

- `P1 (video-render)`: đến tại `t = 0`, cần `10` nhịp CPU.
- `P2 (ui-click)`: đến tại `t = 1`, cần `2` nhịp CPU.
- `P3 (lsp-check)`: đến tại `t = 2`, cần `4` nhịp CPU.
- `P4 (backup-sync)`: đến tại `t = 3`, cần `6` nhịp CPU.

```text
BIỂU ĐỒ GANTT SO SÁNH NĂM THUẬT TOÁN LẬP LỊCH (TỔNG BURST = 22 NHỊP)
────────────────────────────────────────────────────────────────────────────────────────
Thời gian: 0  1  2  3  4  5  6  7  8  9 10 11 12 13 14 15 16 17 18 19 20 21 22
           ├──┴──┴──┴──┴──┴──┴──┴──┴──┴──┴──┴──┴──┴──┴──┴──┴──┴──┴──┴──┴──┴──┤
FCFS     : [      P1 (video-render, 10)     ][P2][   P3    ][     P4      ]
           ↑ P2 đến ở t=1, chỉ cần 2 nhịp nhưng phải chờ tới t=10 (ĐOÀN XE!)

SJF      : [      P1 (đã chạy trước từ 0)    ][P2][   P3    ][     P4      ]
           ↑ Không tiếm quyền nên P1 vẫn chạy hết 10 nhịp; sau đó chọn P2 → P3 → P4

SRTF     : [P1][P2][   P3    ][     P4      ][         P1 (còn 9)         ]
           ↑ Ở t=1: P1 còn 9 > P2(2) → TIẾM QUYỀN NGAY! P2, P3, P4 xong siêu sớm!

RR (q=3) : [ P1 ][ P2][ P3 ][ P4 ][ P1 ][P3][ P4 ][ P1 ][P1]
           ↑ Công bằng tuyệt đối: mọi tiến trình đều có mặt trong 8 nhịp đầu tiên!

MLFQ     : [P1][P2][ P3 ][ P4 ][  P1   ][P3][ P4 ][    P1    ][boost][ P1 ]
(2,4,8)    ↑ Việc ngắn P2 hoàn tất ngay tại tầng 0; việc dài P1 tự động chìm xuống đáy
```

Từ bảng vết chạy thực tế của `ch64`, ta rút ra bảng so sánh bản chất của năm thuật toán:

| Thuật toán | Có tiếm quyền? | Điểm mạnh quyết định | Điểm yếu chí mạng & Bẫy thực tế |
|---|---|---|---|
| **FCFS** (*First-Come First-Served*) | Không | Đơn giản tuyệt đối, không bao giờ gây đói, ít chuyển ngữ cảnh (`N - 1`) | **Hiệu ứng đoàn xe (*Convoy Effect*)**: một tác vụ nặng `100 ms` chặn đứng hàng loạt tác vụ `1 ms` phía sau, làm thời gian chờ và đáp ứng vọt lên thảm hại. |
| **SJF** (*Shortest Job First*) | Không | Chứng minh toán học là **tối ưu thời gian chờ trung bình** trong nhóm không tiếm quyền | Cần biết *trước* thời gian chạy (bất khả thi); dễ gây **đói (*starvation*)** nếu luồng việc ngắn liên tục tới; vẫn chậm đáp ứng nếu việc dài đã lỡ chạy trước. |
| **SRTF** (*Shortest Remaining Time First*) | Có | Tối ưu tuyệt đối về thời gian chờ trung bình trên mọi tập dữ liệu có thời điểm đến khác nhau | Cắt ngang liên tục làm tăng số lần chuyển ngữ cảnh; nguy cơ gây đói cho việc dài thậm chí nặng hơn SJF vì ngay cả khi sắp chạy cũng bị việc mới ngắn hơn đẩy lui. |
| **Round-Robin (RR)** | Có | Bảo đảm mọi tiến trình đều nhận được CPU tuần tự theo lượng tử $q$; phản hồi nhanh, không bao giờ đói | Chọn $q$ quá nhỏ khiến chi phí chuyển ngữ cảnh (và xóa TLB/cache) nuốt hết CPU; chọn $q$ quá lớn biến thành FCFS; vẫn kém công bằng với việc I/O cực ngắn so với MLFQ. |
| **MLFQ** (*Multi-Level Feedback Queue*) | Có | Tự động nhận diện tiến trình ngắn/tương tác mà **không cần biết trước burst**; kết hợp *Priority Boost* chống đói | Nhạy cảm với các tham số cấu hình (số tầng, lượng tử mỗi tầng, chu kỳ nâng ưu tiên); nếu thiếu chống lạm dụng (*gaming*), một tiến trình có thể nhả CPU ngay trước khi hết lượng tử để bám mãi ở tầng 0. |

#### Chứng minh nhanh tính tối ưu của SJF và Bẫy chọn tham số

Tại sao SJF luôn cho tổng thời gian chờ nhỏ nhất khi các tiến trình cùng có mặt? Hãy dùng lập luận hoán đổi (*exchange argument*): giả sử tồn tại một lịch trình tối ưu nhưng trong đó có một cặp kề nhau $(A, B)$ mà thời gian chạy của $A$ lớn hơn $B$ ($b_A > b_B$). Nếu ta đổi chỗ $B$ lên trước $A$, mọi tiến trình đứng trước $A$ và sau cặp $(A, B)$ có thời gian chờ giữ nguyên. Riêng $A$ phải chờ thêm đúng $b_B$ nhịp, còn $B$ giảm được đúng $b_A$ nhịp chờ. Hiệu số tổng thời gian chờ là $b_B - b_A < 0$ — tức là **giảm chặt**! Do đó mọi lịch trình không sắp tăng dần theo độ dài đều chưa thể tối ưu.

Nhưng trong nhân hệ điều hành thật, **không bộ lập lịch nào biết trước tiến trình tiếp theo chạy bao lâu trước khi ngắt I/O**. Vì thế hai nhánh tiến hóa lớn nhất ngoài đời thực ra đời:

1. **Hàng đợi Phản hồi Nhiều mức (*MLFQ*)** — nền tảng của BSD, macOS (Mach) và bộ lập lịch ưu tiên đa mức của Windows: bắt đầu bằng niềm tin lạc quan rằng mọi tiến trình mới đều là tác vụ tương tác ngắn (đặt ở hàng ưu tiên cao nhất `0` với lượng tử ngắn). Nếu nó nhả CPU sớm (đợi gõ phím, đợi mạng), nó giữ nguyên bậc ưu tiên cao; nếu nó ăn trọn lượng tử tại tầng $L$, hệ thống kết luận đây là tác vụ nặng CPU và **hạ bậc** xuống tầng $L+1$ với lượng tử rộng hơn (ít tốn chuyển ngữ cảnh hơn). Định kỳ mỗi `boost_interval` nhịp, nhân kéo toàn bộ tiến trình về tầng `0` (**Priority Boost**) để đảm bảo không một công việc dài nào bị chôn vùi vĩnh viễn dưới đáy — khắc phục triệt để bài học từ sự cố Mars Pathfinder!
2. **Lập lịch Công bằng Toàn phần (*CFS* và *EEVDF* từ Linux 6.6)**: Thay vì nhiều hàng đợi tách biệt, Linux gán cho mỗi tiến trình một bộ đếm **thời gian chạy ảo (*virtual runtime — `vruntime`*)** tỷ lệ nghịch với trọng số `nice`. Bộ lập lịch chỉ việc chọn tiến trình có `vruntime` nhỏ nhất trên cây đỏ–đen (hoặc theo deadline ảo trong EEVDF) và cấp cho nó một lát thời gian động sao cho chi phí chuyển ngữ cảnh không bao giờ vượt quá vài phần trăm tổng công suất CPU.

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Hãy tự kiểm chứng hiểu biết qua ba câu hỏi sau trước khi mở xem phân tích:

1. Tại sao một máy chủ chạy **Round-Robin** với lượng tử cực nhỏ ($q = 50\ \mu\text{s}$) trên phần cứng có thời gian chuyển ngữ cảnh trực tiếp `3 µs` lại có thể mất tới `30%–50%` thông lượng ứng dụng thực tế dù phép chia $3 / 50$ chỉ bằng `6%`?
2. Trong `try_schedule_round_robin`, giả sử tại mốc thời gian $t = 5$: tiến trình `P1` vừa chạy hết lượng tử của nó, đồng thời tiến trình `P2` mới tinh cũng vừa có `arrives_at = 5`. Theo cài đặt chuẩn của `ch64`, `P2` hay `P1` được đẩy vào hàng đợi `VecDeque` trước, và điều gì xảy ra nếu hàm này không chặn trường hợp `quantum == 0`?
3. Tại sao bộ lập lịch **MLFQ** vẫn bắt buộc phải có bước **Priority Boost** định kỳ dù cơ chế hạ bậc đã giúp các tác vụ tương tác phản hồi rất nhanh?

- **Phân tích**:
  1. Phép tính $3/50 = 6\%$ chỉ đo **chi phí trực tiếp** của thao tác lưu/nạp thanh ghi và chuyển chế độ. Chi phí phá hủy thông lượng thực sự là **chi phí gián tiếp**: mỗi lần đổi tiến trình, dữ liệu nóng trong `L1/L2 Cache` bị ghi đè và các mục trong **TLB** bị xóa (nếu không giữ ASID/PCID riêng), đồng thời bộ dự đoán rẽ nhánh mất độ chính xác. Do đó ngay sau mỗi lần chuyển ngữ cảnh, tiến trình vừa được phục hồi mất hàng chục micro-giây đầu tiên để nạp lại trang và cache từ RAM chậm hơn `100×`, khiến phần thời gian làm việc hữu ích trong lát `50 µs` sụt giảm thê thảm.
  2. Trong `try_schedule_round_robin`, vòng lặp chạy từng nhịp sẽ gọi `admit(clock, ...)` ngay sau khi tăng `clock` lên `5` **trước** khi câu lệnh `queue.push_back(i)` đẩy lại `P1` vào cuối hàng. Nhờ vậy `P2` (mới đến ở mốc `5`) được xếp vào hàng đợi trước `P1` (người vừa sử dụng xong lượt ở mốc `5`), bảo đảm phản hồi nhanh cho tiến trình mới. Nếu không chặn `quantum == 0`, biến `run = 0.min(remaining) = 0` làm vòng lặp `for _ in 0..0` không chạy nhịp nào, `remaining` không giảm, và nếu `procs` chỉ còn 1 phần tử nó sẽ bị pop rồi push lại mãi mãi tạo thành **vòng lặp vô hạn treo chết tiến trình mô phỏng**.
  3. Nếu thiếu *Priority Boost*, một chuỗi vô tận các tiến trình ngắn hoặc tiến trình biết lách luật (nhả I/O ngay trước khi hết lượng tử ở tầng 0) sẽ chiếm trọn 100% CPU ở các tầng trên, khiến tiến trình nằm ở tầng đáy bị **đói vĩnh viễn**. Hơn nữa, nếu một tác vụ ban đầu là xử lý lô (nên bị đẩy xuống đáy) nhưng sau đó đổi hành vi thành tác vụ tương tác (ví dụ mở luồng phản hồi giao diện), chỉ có *Priority Boost* định kỳ mới cho phép nó leo trở lại tầng trên đúng với hành vi mới.
</details>

---

### 3. Bộ nhớ ảo, Phần cứng MMU, TLB, Quyền Bảo vệ `W^X` & Demand Paging

Trong hệ điều hành hiện đại, không một chương trình người dùng nào được phép đọc ghi trực tiếp vào địa chỉ vật lý của thanh RAM. Mọi con trỏ trong C, tham chiếu `&T` trong Rust hay địa chỉ đối tượng trong Python đều là **địa chỉ ảo (*Virtual Address — VA*)**. Nhiệm vụ dịch mọi địa chỉ ảo đó sang địa chỉ vật lý thật trên thanh RAM trong từng chu kỳ lệnh thuộc về một khối mạch phần cứng chuyên dụng nằm ngay trong CPU: **Đơn vị Quản lý Bộ nhớ (*Memory Management Unit — MMU*)**.

Bộ nhớ ảo mang lại bốn siêu năng lực mà lập trình viên thường xem là hiển nhiên:
1. **Cô lập tuyệt đối (*Process Isolation*)**: Tiến trình A và tiến trình B đều có thể dùng cùng một địa chỉ ảo `0x7FFF_1234`, nhưng bảng trang riêng của mỗi tiến trình ánh xạ chúng tới hai khung nhớ vật lý hoàn toàn khác nhau — tiến trình A không thể đọc trộm khóa mật mã trong RAM của B.
2. **Ảo giác Không gian Liên tục (*Contiguous Illusion*)**: Một mảng `Vec` lớn có thể nằm trên 100 trang ảo liên tiếp dù các khung nhớ vật lý tương ứng nằm rải rác ở 100 vị trí bất kỳ trong RAM.
3. **Bảo vệ Phần cứng theo Trang (`R / W / X` & `W^X`)**: Mỗi mục trong bảng trang (*Page Table Entry — PTE*) mang các bit quyền Đọc (`Read`), Ghi (`Write`), Thực thi (`Execute`). Chính sách **W^X (*Write XOR Execute*)** nghiêm cấm một trang vừa có quyền ghi vừa có quyền thực thi cùng lúc — biến lỗi ghi tràn dữ liệu lên vùng mã lệnh thành ngoại lệ phần cứng tức thì.
4. **Cấp phát Lười biếng (*Demand Paging*) & Ánh xạ Chung**: RAM thật chỉ được gán khi chương trình thực sự chạm vào trang đó lần đầu, và nhiều tiến trình chạy cùng một thư viện động có thể chia sẻ chung các khung RAM chỉ đọc.

#### Giải phẫu Phép dịch Địa chỉ Ảo & Tốc độ chênh lệch `100.000×`

Với kích thước trang chuẩn $P = 4096\text{ byte} = 2^{12}$ (mười hai bit thấp), một địa chỉ ảo $V$ được tách tức thì bằng phép dịch bit phần cứng thành hai nửa:

$$\text{VPN} = \lfloor V / P \rfloor = V \gg 12, \qquad \text{Offset} = V \bmod P = V \mathbin{\&} (P - 1)$$

Đây chính là lý do hàm khởi tạo `SimulatedMmu::new` trong `ch64` bắt buộc kiểm tra `config.page_size.is_power_of_two()` — nếu $P$ không phải lũy thừa của `2`, phần cứng không thể tách $\text{VPN}$ và $\text{Offset}$ bằng thao tác cắt dây bit tức thời mà phải thực hiện phép chia số học chậm chạp cho mỗi lần truy cập bộ nhớ!

```text
ĐƯỜNG ĐI CỦA MỘT ĐỊA CHỈ ẢO TRONG PHẦN CỨNG MMU (`SimulatedMmu::translate`)
────────────────────────────────────────────────────────────────────────────────────────

  Địa chỉ ảo (VA) = 0x0001_0234   (với Page Size = 4096 = 0x1000)
         │
         ├──► VPN = 0x0010 (trang ảo số 16)       Offset = 0x234 (độ lệch trong trang)
         │
         ▼
  ┌─────────────────────────────────────────┐
  │ 1. Tra TLB Cache (Bộ nhớ liên kết nhanh)│
  └──────┬───────────────────────────┬──────┘
         │ TLB HIT (~1 ns)           │ TLB MISS
         │                           ▼
         │                ┌──────────────────────────────────────────┐
         │                │ 2. Đi bộ Bảng trang trong RAM (~100 ns)  │
         │                │    Tìm PTE của VPN = 0x0010              │
         │                └─────┬──────────────────────────────┬─────┘
         │                      │ present == true              │ present == false (hoặc thiếu)
         │                      │                              ▼
         │                      │               ┌─────────────────────────────────────┐
         │                      │               │ LỖI TRANG (Page Fault Trap)         │
         │                      │               │ → Kernel đọc SSD (~100 µs = 1000×)  │
         │                      │               │   hoặc đĩa quay (~10 ms = 100.000×) │
         │                      │               └─────────────────────────────────────┘
         ▼                      ▼
  ┌────────────────────────────────────────────────────────────┐
  │ 3. Kiểm tra Quyền phần cứng `PagePermissions` (R/W/X)      │
  │    • Vi phạm (ví dụ ghi vào .text R-X) ─► PermissionDenied │
  │    • Hợp lệ ─► Cập nhật bit `referenced` & `dirty`, nạp    │
  │                vào TLB, ghép: PA = Frame * 4096 + Offset   │
  └────────────────────────────────────────────────────────────┘
```

Nhìn vào sơ đồ trên ta hiểu ngay vì sao phần cứng phải tốn diện tích silicon đắt đỏ để nhét **TLB (*Translation Lookaside Buffer*)** ngay sát lõi CPU: nếu mỗi lần CPU đọc biến từ RAM (`~100 ns`) mà phải đọc thêm bảng trang bốn cấp trên x86-64 nằm trong RAM (`4 × 100 ns = 400 ns`), thì tốc độ thực thi chương trình sẽ chậm đi **5 lần**! Nhờ nguyên lý cục bộ không gian (truy cập liên tiếp trong cùng một trang `4 KiB` đều dùng chung một `VPN`), TLB đạt tỷ lệ trúng trên `99%`, kéo độ trễ dịch địa chỉ xuống chỉ còn `~1 ns`.

Đồng thời, bảng trang còn duy trì hai bit phần cứng cực kỳ giá trị cho nhân hệ điều hành: bit **`referenced`** (được phần cứng bật lên `1` mỗi khi trang được đọc/ghi/thực thi — là cơ sở để thuật toán `Clock` xấp xỉ LRU) và bit **`dirty`** (chỉ bật lên `1` khi có lệnh `Write` — giúp nhân biết trang nào chưa từng bị sửa đổi thì có thể vứt bỏ ngay khỏi RAM mà không cần ghi ngược xuống ổ đĩa khi thay trang!).

---

### 4. Thuật toán Thay trang, Nghịch lý Bélády, Tính chất Ngăn xếp & Thrashing

Khi mọi khung nhớ vật lý trên bàn đọc RAM đã kín chỗ mà một tiến trình lại gặp lỗi trang, nhân hệ điều hành phải quyết định: **đuổi trang nào ra khỏi RAM để nhường chỗ cho trang mới?** Nếu trang nạn nhân có bit `dirty == true`, nhân phải ghi trang đó xuống vùng swap hoặc tệp gốc trước khi nạp trang mới vào. Với cái giá mỗi lỗi trang đắt gấp `1.000` lần (trên SSD NVMe) đến `100.000` lần (trên đĩa quay) so với truy cập RAM, chọn đúng hay sai nạn nhân quyết định toàn bộ hiệu năng hệ thống.

Bốn thuật toán kinh điển được cài đặt đồng bộ trong `ch64::paging`:

1. **OPT / Bélády (*Optimal Replacement*)**: Đuổi trang sẽ **không được dùng lại trong tương lai xa nhất**. Theo định lý của László Bélády (1966), không có thuật toán trực tuyến nào có thể gây ít lỗi trang hơn OPT. Dù bất khả thi trên hệ thống thực (vì nhân không thể nhìn trước tương lai), OPT đóng vai trò **cận dưới lý thuyết** để kiểm toán chất lượng của mọi thuật toán khác.
2. **LRU (*Least Recently Used*)**: Dựa trên **nguyên lý cục bộ thời gian (*temporal locality*)** — thứ vừa mới dùng có xác suất cao sẽ được dùng lại ngay. LRU chọn đuổi trang có dấu thời gian truy cập gần nhất nằm xa quá khứ nhất.
3. **FIFO (*First-In First-Out*)**: Giữ một hàng đợi tuần tự; trang nào được nạp vào RAM sớm nhất thì bị đuổi trước bất kể nó có đang được dùng lại liên tục hay không.
4. **Clock (*Second-Chance*)**: Chiếc cầu nối thiên tài giữa chi phí rẻ của FIFO và chất lượng xấp xỉ của LRU. Mọi khung nhớ xếp thành một vòng tròn với một kim đồng hồ `hand` và mỗi khung mang đúng `1` bit `referenced`. Khi gặp lỗi trang ở trạng thái đầy, kim đồng hồ quét lần lượt: nếu gặp khung có bit `1`, thuật toán không đuổi ngay mà hạ bit về `0` (tặng nó "cơ hội thứ hai") rồi nhích kim sang khung kế tiếp; hễ gặp khung đầu tiên có bit `0`, nó đuổi ngay khung đó và đặt trang mới vào với bit `1`. Nếu mọi khung đều từng có bit `1`, kim đi trọn đúng một vòng xóa hết về `0` rồi dừng ngay tại vị trí ban đầu — đảm bảo luôn kết thúc trong tối đa $F$ bước quét.

#### Nghịch lý Bélády (*Bélády's Anomaly*) và Chứng minh Tính chất Ngăn xếp (*Stack Property*)

Trực giác tự nhiên khẳng định: *tăng thêm RAM (số khung nhớ $F$) luôn làm giảm hoặc giữ nguyên số lỗi trang*. Năm 1969, László Bélády phát hiện một sự thật gây sốc: với **FIFO**, điều đó có thể **sai hoàn toàn**! Hãy truy vết từng bước trên chuỗi tham chiếu `1, 2, 3, 4, 1, 2, 5, 1, 2, 3, 4, 5` (chính là chuỗi kiểm chứng trong `belady_anomaly_is_real_for_fifo` của `ch64`):

| Bước truy cập | `1` | `2` | `3` | `4` | `1` | `2` | `5` | `1` | `2` | `3` | `4` | `5` | Tổng lỗi |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| **FIFO (3 khung)** | `[1]`* | `[1,2]`* | `[1,2,3]`* | `[2,3,4]`* | `[3,4,1]`* | `[4,1,2]`* | `[1,2,5]`* | `[1,2,5]` | `[1,2,5]` | `[2,5,3]`* | `[5,3,4]`* | `[5,3,4]` | **9 lỗi** |
| **FIFO (4 khung)** | `[1]`* | `[1,2]`* | `[1,2,3]`* | `[1,2,3,4]`* | `[1,2,3,4]` | `[1,2,3,4]` | `[2,3,4,5]`* | `[3,4,5,1]`* | `[4,5,1,2]`* | `[5,1,2,3]`* | `[1,2,3,4]`* | `[2,3,4,5]`* | **10 lỗi** |
| **LRU (3 khung)** | `[1]`* | `[1,2]`* | `[1,2,3]`* | `[2,3,4]`* | `[3,4,1]`* | `[4,1,2]`* | `[1,2,5]`* | `[2,5,1]` | `[5,1,2]` | `[1,2,3]`* | `[2,3,4]`* | `[3,4,5]`* | **10 lỗi** |
| **LRU (4 khung)** | `[1]`* | `[1,2]`* | `[1,2,3]`* | `[1,2,3,4]`* | `[2,3,4,1]` | `[3,4,1,2]` | `[4,1,2,5]`* | `[4,2,5,1]` | `[4,5,1,2]` | `[5,1,2,3]`* | `[1,2,3,4]`* | `[2,3,4,5]`* | **8 lỗi** |

*(Dấu `*` đánh dấu bước phát sinh lỗi trang.)*

Tại sao ở bước truy cập `5` rồi `1, 2, 3, 4, 5`, FIFO với `4` khung lại gặp liên tiếp `6` lỗi trang liên hoàn trong khi FIFO `3` khung lại trúng đúng ở `1`, `2` và `5`? Câu trả lời nằm ở **tính chất bao hàm ngăn xếp (*Stack Property*)**:

- Một thuật toán thay trang được gọi là **thuật toán ngăn xếp (*stack algorithm*)** nếu tại mọi thời điểm $t$, tập trang đang thường trú khi cấp $n$ khung nhớ $S_n(t)$ **luôn là tập con** của tập trang khi cấp $n + 1$ khung nhớ:

$$S_n(t) \subseteq S_{n+1}(t) \qquad \forall t \ge 0$$

- **LRU thỏa mãn chặt chẽ tính chất này**: thứ tự ưu tiên giữ lại của LRU chỉ phụ thuộc vào **thời điểm truy cập cuối cùng**, hoàn toàn độc lập với số lượng khung nhớ $n$. Do đó, $n$ trang có thời điểm truy cập gần nhất luôn nằm gọn trong nhóm $n+1$ trang có thời điểm truy cập gần nhất! Hễ có trang nào gây trúng ở bản $n$ khung, nó bắt buộc phải trúng ở bản $n+1$ khung — suy ra số lỗi trang của LRU (và OPT) là **hàm đơn điệu giảm** theo $n$.
- **FIFO vi phạm tính chất ngăn xếp**: hãy nhìn ngay sau bước thứ 7 (truy cập trang `5`): bản FIFO 3 khung đang giữ `{1, 2, 5}`, còn bản FIFO 4 khung lại giữ `{2, 3, 4, 5}` — trang `1` có mặt ở bản 3 khung nhưng **biến mất** khỏi bản 4 khung ($S_3 \not\subseteq S_4$)! Nguyên nhân vì bản 4 khung từng giữ `1` lâu hơn mà không phải nạp lại ở bước 5, khiến tuổi của `1` già hơn cả `2, 3, 4` và bị đá ra ở bước `5`!

#### Tại sao Hệ điều hành thật dùng *Clock / MGLRU* thay vì LRU Tuyệt đối, và Thảm họa *Thrashing*

Nếu LRU miễn nhiễm nghịch lý Bélády và bám sát OPT, tại sao nhân Linux lại không dùng LRU tuyệt đối cho mọi trang nhớ? Bởi vì nếu dùng danh sách liên kết đôi + bảng băm (như cấu trúc cache tầng ứng dụng trong [Chương 32](./chuong_32.md) hay Redis ở [Chương 52](./chuong_52.md)), phần cứng phải cập nhật con trỏ hoặc ghi dấu thời gian ở **mọi thao tác đọc ghi RAM** — biến mỗi lệnh đọc 1 từ máy thành một loạt phép ghi bộ nhớ tranh chấp khóa đa lõi! Thay vào đó, nhân hệ điều hành khai thác bit `referenced` do phần cứng MMU tự bật ngầm: từ thuật toán **Clock**, mở rộng thành hai danh sách `Active / Inactive` và gần đây là **MGLRU (*Multi-Gen LRU*)** từ Linux 6.1 nhằm tiệm cận độ chính xác của LRU với chi phí gần bằng 0 trên đường nóng (*hot path*).

Cuối cùng, dù thuật toán thay trang có khéo đến đâu, nó cũng bất lực trước hiện tượng **Thrashing**. Theo mô hình **Tập làm việc (*Working Set*)** của Peter Denning, ở mỗi giai đoạn chạy, tiến trình $i$ cần đồng thời $W_i(\Delta)$ trang nhớ thường xuyên chạm tới. Nếu tổng nhu cầu vượt quá số khung nhớ vật lý khả dụng ($\sum_i W_i > F_{\text{RAM}}$), mọi trang vừa bị đuổi ra lập tức bị tiến trình khác gọi lỗi trang đòi lại ngay nhịp sau. Bộ lập lịch thấy CPU rảnh vì các tiến trình đều nằm chờ I/O trang, nên lại càng cho thêm tiến trình khác chen vào nạp thêm trang — kéo hệ thống vào vòng xoáy chết đứng. Giải pháp duy nhất khi xảy ra *thrashing* là **giảm mức độ đa chương (*degree of multiprogramming*)**: tạm đình chỉ (*swap out*) hẳn một tiến trình để trả toàn bộ khung nhớ cho các tiến trình còn lại hoàn tất xong xuôi rồi mới khôi phục.

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Hãy tự suy luận ba câu hỏi sau trước khi mở xem phân tích:

1. Khi một chương trình Rust cấp phát `let mut v = Vec::with_capacity(4_000_000);` (khoảng `32 MiB` với phần tử `u64`), vì sao thời điểm `Vec::with_capacity` trả về thì phần lớn bảng trang chưa có khung RAM vật lý tương ứng, và chuyện gì xảy ra trong vòng lặp đầu tiên ghi `0` vào cả `4.000.000` phần tử?
2. Trên kiến trúc CPU không hỗ trợ định danh tiến trình trong TLB (`ASID`/`PCID`), tại sao nhân hệ điều hành **bắt buộc** phải xóa sạch toàn bộ TLB trong hàm `on_context_switch()` mỗi khi chuyển từ tiến trình A sang tiến trình B? Chuyện gì sẽ xảy ra về mặt bảo mật nếu quên thao tác này?
3. Với `SimulatedMmu`, giả sử một tiến trình ghi vào trang `0x10` vốn đã ánh xạ trong bảng trang với quyền `PagePermissions::read_only()`. Kết quả trả về là `PageFaultUnmapped` hay `PermissionDenied`, và trường `page_faults` trong `MmuStats` có tăng lên không?

- **Phân tích**:
  1. Nhân hệ điều hành áp dụng **cấp phát lười biếng (*demand-zero paging*)**: `malloc`/`mmap` chỉ đăng ký dải địa chỉ ảo hợp lệ cho tiến trình (`VMA — Virtual Memory Area`) chứ chưa ánh xạ ngay `8.192` trang `4 KiB` vào RAM vật lý (`present = false` hoặc chưa tạo PTE). Trong vòng lặp ghi đầu tiên, cứ mỗi bước nhảy sang một trang `4 KiB` mới, MMU phát sinh một **lỗi trang mềm (*minor page fault*)**: CPU bẫy vào nhân, nhân xin một khung trống, điền số `0` xóa sạch dữ liệu cũ (tránh rò rỉ dữ liệu tiến trình trước), cập nhật bảng trang và quay lại lệnh ghi — tích lũy thành hàng nghìn lần chuyển bẫy vào nhân.
  2. Nếu không xóa TLB khi chuyển bảng trang sang tiến trình B, TLB vẫn lưu các cặp `(VPN -> PFN của A)`. Khi tiến trình B truy cập cùng địa chỉ ảo (ví dụ ngăn xếp `0x7FFF_...`), phần cứng đọc trúng TLB và **đọc/ghi thẳng vào khung nhớ vật lý của tiến trình A**! Đây sẽ là thảm họa phá vỡ hoàn toàn biên giới cô lập bộ nhớ và làm hỏng dữ liệu chéo giữa các tiến trình.
  3. Kết quả là `Err(OsError::PermissionDenied { virtual_page: 16, required: "Write" })`. Lỗi này là **ngoại lệ bảo vệ trang (*protection fault*)**, không phải trang vắng mặt (*unmapped page fault*), nên `stats.permission_faults` tăng lên còn `stats.page_faults` giữ nguyên. Trên Linux thực, lỗi này chuyển thành tín hiệu `SIGSEGV` (*Segmentation Fault*) kết thúc tiến trình ngay lập tức (hoặc kích hoạt cơ chế *Copy-on-Write* nếu trang đó được đánh dấu CoW sau `fork()`).
</details>

---

### 5. Bế tắc (*Deadlock*): Bốn điều kiện Coffman, Đồ thị Chờ, Thứ tự Khóa & Chủ nhà băng

Trong lập trình đồng thời, nếu lỗi tranh chấp dữ liệu (*data race*) làm sai lệch kết quả trong im lặng thì **bế tắc (*deadlock*)** làm cả hệ thống đông cứng mãi mãi: hai hay nhiều tiến trình cùng dừng lại chờ đợi một sự kiện chỉ có thể được kích hoạt bởi chính một tiến trình khác đang nằm trong nhóm bị chặn đó.

Nhà nghiên cứu Edward Coffman Jr. (1971) đã chứng minh rằng bế tắc **chỉ có thể** nảy sinh khi cả bốn điều kiện dưới đây **đồng thời** thỏa mãn trên hệ thống:

1. **Loại trừ lẫn nhau (*Mutual Exclusion*)**: Tài nguyên (như khóa `Mutex`, máy in, bản ghi cơ sở dữ liệu) tại một thời điểm chỉ cho phép duy nhất một tiến trình nắm giữ; kẻ đến sau bắt buộc phải chờ.
2. **Giữ và chờ (*Hold and Wait*)**: Một tiến trình đang nắm giữ ít nhất một tài nguyên lại tiếp tục yêu cầu thêm tài nguyên mới đang nằm trong tay kẻ khác mà không chịu nhả tài nguyên cũ ra.
3. **Không tiếm quyền (*No Preemption*)**: Hệ điều hành không thể cưỡng bức giật tài nguyên khỏi tay tiến trình đang giữ; tài nguyên chỉ được giải phóng một cách tự nguyện sau khi tiến trình giữ dùng xong.
4. **Chờ vòng tròn (*Circular Wait*)**: Tồn tại một dãy khép kín các tiến trình $\{P_0, P_1, \dots, P_{k-1}\}$ sao cho $P_i$ đang chờ tài nguyên mà $P_{(i+1) \bmod k}$ đang giữ.

Cả bốn điều kiện là **điều kiện cần**. Khi mỗi loại tài nguyên chỉ có **đúng một thể hiện duy nhất** (ví dụ các `Mutex` riêng biệt), điều kiện số 4 (chu trình trong đồ thị chờ đợi) đồng thời trở thành **điều kiện đủ** để kết luận chắc chắn bế tắc đã xảy ra!

#### Phát hiện Bế tắc bằng Đồ thị Chờ đợi (`WaitForGraph`) & DFS 3 màu

Để phát hiện bế tắc, nhân hoặc bộ kiểm toán khóa dựng **Đồ thị chờ đợi (*Wait-For Graph — WFG*)**: mỗi đỉnh là một tiến trình $P_i$, và có cạnh có hướng $P_u \to P_v$ nếu $P_u$ đang bị chặn vì chờ tài nguyên mà $P_v$ đang nắm giữ. Bài toán kiểm tra bế tắc quy về bài toán kinh điển: *tìm chu trình có hướng trong đồ thị bằng duyệt sâu DFS 3 màu* (đã cài trong `ch64::deadlock::WaitForGraph` và kết nối với nền tảng đồ thị ở [Chương 30](./chuong_30.md)):

```text
TRUY VẾT THUẬT TOÁN DFS 3 MÀU TRÊN ĐỒ THỊ CHỜ (`WaitForGraph::has_deadlock`)
────────────────────────────────────────────────────────────────────────────────────────

  Màu 0 (Trắng): Chưa từng chạm tới.
  Màu 1 (Xám)  : ĐANG nằm trên ngăn xếp gọi đệ quy (`path` hiện hành).
  Màu 2 (Đen)  : Đã duyệt xong toàn bộ nhánh con, chắc chắn KHÔNG dẫn vào chu trình.

  [Trường hợp A: CÓ CHU TRÌNH]                 [Trường hợp B: ĐỒ THỊ HÌNH THOI (KHÔNG BẾ TẮC)]
     1 (Xám) ──► 2 (Xám)                          1 (Xám) ──► 2 (Đen) ──► 3 (Đen)
     ▲             │                                  │                   ▲
     │             ▼                                  └───────────────────┘
     └────────── 3 (Xám)                         Từ 1 duyệt nhánh 1->3: thấy 3 màu ĐEN!
  Từ 3 gặp cạnh 3 -> 1 thấy 1 đang màu XÁM!      Không quay ngược vào đường đang thăm (`path`)
  ⇒ Cạnh ngược về đỉnh Xám = BẾ TẮC [1, 2, 3]    ⇒ Bỏ qua, trả về `None` (An toàn!)
```

Tại sao không chỉ dùng một tập `visited: HashSet<u32>` hai trạng thái (*chưa thăm / đã thăm*) như duyệt đồ thị vô hướng? Nhìn ngay vào **Trường hợp B** ở sơ đồ trên (`1 -> 2 -> 3` và `1 -> 3`): nếu chỉ đánh dấu "đã thăm", khi DFS quay lại kiểm tra cạnh `1 -> 3` sau khi đã thăm xong nhánh `1 -> 2 -> 3`, thấy đỉnh `3` từng xuất hiện mà kết luận nhầm là có chu trình thì đó là **báo động giả**! Chỉ khi cạnh đi tới một đỉnh đang mang màu **Xám** (tức là tổ tiên trực tiếp đang chờ trên ngăn xếp đệ quy `path`), ta mới khẳng định tồn tại một vòng tròn phụ thuộc.

#### Ba chiến lược đối phó trong Kỹ nghệ Hệ thống

Khi đối mặt với bốn điều kiện Coffman, kỹ sư hệ điều hành và lập trình viên Rust có ba chiến lược xử lý:

1. **Phòng ngừa (*Deadlock Prevention*) — Phá một trong bốn điều kiện**: Cách phổ biến, đơn giản và ít tốn chi phí nhất trong thực tế là **phá điều kiện số 4 (Chờ vòng tròn)** bằng **Thứ tự Khóa Toàn cục (*Canonical Lock Ordering*)**. Mọi tài nguyên cần khóa được đánh một thứ hạng duy nhất `lock_id`. Bất kỳ luồng nào cũng bắt buộc phải xin khóa theo thứ tự `lock_id` tăng chặt (`lock_10` rồi mới được xin `lock_20`). Khi đó, trong đồ thị chờ, mọi cạnh đều chỉ đi từ khóa nhỏ sang khóa lớn — về mặt toán học, một đồ thị có hướng có thứ tự tô-pô tăng chặt **tuyệt đối không thể chứa chu trình**. Lớp `LockOrderChecker` trong `ch64` thực thi kiểm chứng kỷ luật này ngay tại thời điểm xin khóa (`Err(OsError::LockOrderViolation)`), chặn đứng nguy cơ bế tắc AB–BA từ trong trứng nước.
2. **Tránh né (*Deadlock Avoidance*) — Thuật toán Chủ nhà băng (*Banker's Algorithm*)**: Do Edsger Dijkstra đề xuất năm 1965, thuật toán này ví hệ điều hành như một chủ nhà băng thận trọng: không bao giờ cấp hết tiền dự trữ nếu có rủi ro khiến toàn bộ khách hàng bị kẹt giữa chừng. Mỗi tiến trình khai báo trước nhu cầu tối đa `max[i][j]`. Trước khi duyệt một yêu cầu `request_resources`, hệ thống giả lập cấp phát thử và chạy `safe_sequence()`: tìm xem có tồn tại một thứ tự hoàn thành $(P_{i_1}, P_{i_2}, \dots, P_{i_n})$ mà từng tiến trình lần lượt đủ tài nguyên để chạy xong và trả lại toàn bộ `allocated` vào kho chung `work` hay không. Nếu không tìm được, hệ thống lập tức **hoàn tác (*rollback*)** trạng thái thử nghiệm và từ chối yêu cầu bằng `OsError::UnsafeState`. Dù đẹp về mặt toán học, các hệ điều hành đa dụng không áp dụng thuật toán Chủ nhà băng làm cơ chế mặc định vì ứng dụng thực tế không thể biết trước chính xác số lượng tài nguyên tối đa cần dùng suốt đời, đồng thời thuật toán chạy tốn $O(n^2 \cdot m)$ cho mỗi lần xin cấp phát.
3. **Phát hiện & Khôi phục (*Detection & Recovery*)**: Các hệ quản trị cơ sở dữ liệu (PostgreSQL, MySQL InnoDB) thường cho phép các giao dịch xin khóa tự do để đạt thông lượng tối đa, rồi chạy bộ kiểm tra `WaitForGraph` theo chu kỳ; khi phát hiện chu trình bế tắc, hệ thống chọn một giao dịch nạn nhân (`remove_process`) để hủy bỏ và hoàn tác (*rollback*), phá vỡ vòng tròn để các giao dịch còn lại chạy tiếp.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Hãy suy luận ba tình huống sau trước khi mở xem phân tích:

1. Tại sao trong `WaitForGraph::dfs`, khi gặp một đỉnh kề đang mang màu **Đen (`2`)**, ta phải bỏ qua thay vì báo bế tắc; và vì sao thứ tự trả về `[start..]` lại bắt đầu từ `path.iter().position(|&x| x == next)` chứ không phải toàn bộ `path` từ gốc DFS?
2. Xét một hệ thống có **hai máy in giống hệt nhau** (1 loại tài nguyên `Printer` có `2` thể hiện). Tiến trình `P1` giữ 1 máy in và đòi `P2`, `P2` giữ máy in kia và đòi `P1`, trong khi tiến trình `P3` đang giữ một khóa khác không liên quan và sắp trả máy in... Khoan đã: nếu trong đồ thị cấp phát tài nguyên có 1 chu trình nhưng một loại tài nguyên tham gia chu trình có `2` thể hiện (ví dụ `P1` và `P2` giữ 2 máy in và cùng cần thêm một ổ băng từ mà `P3` không nằm trong chu trình đang chuẩn bị trả), liệu hệ thống có chắc chắn bế tắc không?
3. Tại sao **Thuật toán Chủ nhà băng** được gọi là thuật toán "bi quan có bảo thủ", có thể từ chối cả những trạng thái mà thực tế chạy hoàn toàn không bị bế tắc?

- **Phân tích**:
  1. Đỉnh màu **Đen** có nghĩa là thuật toán đã quét cạn mọi nhánh con đi ra từ đỉnh đó và không hề tìm thấy chu trình nào (hoặc đã tìm thấy ở nhánh khác). Do đó đi tới một đỉnh Đen chỉ tạo thành một cạnh chéo hoặc cạnh xuôi trên DAG (như nhánh `1 -> 3` trong hình thoi `1 -> 2 -> 3`, `1 -> 3`), tuyệt đối không tạo thành vòng lặp kín. Còn việc cắt lát `path[start..]` cực kỳ quan trọng: giả sử DFS xuất phát từ `P0 -> P1 -> P2 -> P3 -> P1`. Tiến trình `P0` chỉ là phần "đuôi" dẫn vào vòng tròn chứ bản thân `P0` không nằm trong vòng lặp (chỉ bị kẹt dây chuyền theo). Cắt từ vị trí đầu tiên gặp lại `P1` giúp báo cáo chính xác chu trình `[1, 2, 3]` thay vì đổ lỗi nhầm cho `P0`.
  2. **Không chắc chắn bế tắc!** Với tài nguyên nhiều thể hiện (*multi-instance*), chu trình trong đồ thị cấp phát tài nguyên chỉ là **điều kiện cần, chưa đủ**. Chỉ cần một tiến trình khác ngoài chu trình trả lại 1 thể hiện của loại tài nguyên đó, nút thắt cổ chai có thể được gỡ và hệ thống thoát kẹt. (Bạn sẽ tự tay cài đặt chính xác bộ rút gọn đồ thị đa thể hiện này ở **Bài tập 3** cuối chương!)
  3. Bởi vì `safe_sequence()` giả định kịch bản xấu nhất: mọi tiến trình đồng loạt đòi hết phần nhu cầu còn lại `max[i] - allocated[i]` cho tới khi chạy xong. Trong thực tế, một tiến trình có thể chỉ dùng 30% mức trần `max` đã đăng ký rồi giải phóng sớm, khiến trạng thái "không an toàn" vẫn chạy trót lọt trong đa số trường hợp — nhưng Banker từ chối vì nguyên tắc không bao giờ đánh cược vào may rủi.
</details>

---

### 6. Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

Khi triển khai các thành phần lập lịch, quản lý bộ nhớ ảo và đồng bộ hóa khóa qua ba hệ sinh thái ngôn ngữ khác nhau, triết lý an toàn tại thời điểm biên dịch của Rust 2024 loại bỏ toàn bộ một lớp lỗi ngầm mà C/C++ dễ sập bộ nhớ còn Python/JS/Go phải trả giá ở thời gian chạy:

| Khía cạnh kỹ thuật | `C / C++` | `Python / JavaScript / Go` | `Rust 2024` (`ch64`) |
|---|---|---|---|
| **Biểu diễn PCB & Chuyển trạng thái** | Dùng `struct` + `enum` số nguyên trần hoặc union gắn thẻ thủ công; một phép gán `p->state = 99` có thể phá vỡ máy trạng thái âm thầm. | Python/JS không kiểm tra đủ nhánh lúc viết; Go dùng `iota` nhưng vẫn cho phép ép kiểu số nguyên tùy ý thành trạng thái. | **`enum ProcessState` + `match` vét cạn ([Chương 10](./chuong_10.md))** và `can_transition()`: trình biên dịch ép xử lý mọi biến thể hợp lệ, `try_new` chặn `burst == 0` bằng `Result`. |
| **Luồng & Chi phí Tránh tranh chấp** | `pthread` cho điều khiển sát nhân nhưng lập trình viên tự gánh nguy cơ *data race* và con trỏ lơ lửng sang ngăn xếp luồng đã kết thúc. | Python có GIL khóa thông dịch trên một lõi với tác vụ CPU; JS đơn luồng event loop; Go dùng goroutine nhẹ `M:N` nhưng kênh và con trỏ chia sẻ vẫn có thể bị *data race* nếu quên khóa. | **Cặp trait `Send` / `Sync`** kiểm chứng không *data race* ngay lúc biên dịch; trong bộ mô phỏng tất định `ch64` dùng cấu trúc sở hữu rõ ràng và `#![forbid(unsafe_code)]`. |
| **Bộ nhớ ảo, Con trỏ & Bảo vệ W^X** | Cấp phát `malloc` không kiểm tra rò rỉ/giải phóng hai lần; ghi tràn mảng trên Stack hoặc Heap dễ dẫn tới `SIGSEGV` hoặc thực thi mã độc nếu thiếu DEP/ASLR. | Mọi đối tượng động đi qua GC Heap, che giấu chi phí lỗi trang (*demand paging*) và thỉnh thoảng tạo đỉnh trễ *Stop-the-World* khi dọn rác. | **Kiểm tra biên mặc định**, không GC, phân tách rành mạch Stack/Heap và `SimulatedMmu` mô hình hóa `PagePermissions` (`W^X`) cùng `OsError` an toàn 100%. |
| **So sánh & Thuật toán Thay trang** | Sắp xếp `std::sort` trên `double` có `NaN` vi phạm *strict weak ordering* dẫn tới **hành vi bất định (UB)** hoặc crash! | Python `sort` có thể tung ngoại lệ nếu so sánh sai kiểu; JS ép kiểu ngầm gây sai lệch; cần kiểm thử kỹ trường hợp biên `num_frames == 0`. | **Khóa sắp xếp số nguyên `(metric, arrives_at, pid)`** thỏa mãn `Ord` toàn phần, không `f64` trên khóa ưu tiên, và mọi hàm `try_*` kiểm chặt `num_frames == 0` / `quantum == 0`. |
| **Phòng ngừa Bế tắc Mutex** | `pthread_mutex_t` nằm tách rời khỏi dữ liệu nó bảo vệ — quên `pthread_mutex_lock` vẫn truy cập biến được bình thường! | `sync.Mutex` của Go vẫn đứng cạnh biến được bảo vệ; Python `threading.Lock` dễ quên `release()` nếu không dùng `with`, gây treo dây chuyền. | **`Mutex<T>` của Rust bọc chặt dữ liệu `T` bên trong** (không khóa thì không thể chạm dữ liệu!), tự nhả theo cơ chế RAII khi ra khỏi phạm vi, kết hợp `LockOrderChecker` tránh AB-BA. |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Dùng dấu chấm động `f64` làm khóa sắp xếp tiến trình hoặc bỏ qua tình huống hòa (*tie-breaking*)**:
   - ❌ **Đối mẫu**: Dùng tỷ lệ `remaining as f64 / priority as f64` đưa vào `BinaryHeap` hoặc `.min_by_key(...)` không qua bọc, dẫn tới lỗi biên dịch `E0277` (`f64: Ord`) hoặc lịch trình nhảy loạn không tái lập khi hai tiến trình bằng nhau về thời gian chạy.
   - ✅ **Chuẩn mực**: Dùng bộ khóa số nguyên xác định `(procs[i].remaining, procs[i].arrives_at, procs[i].pid)` thỏa mãn thứ tự toàn phần `Ord`, bảo đảm mọi kết quả mô phỏng tái lập 100% ở mọi nền tảng.
2. **Im lặng bỏ qua tham số cấu hình bằng `0` (`quantum == 0`, `num_frames == 0`, `page_size == 3000`)**:
   - ❌ **Đối mẫu**: Giả định người gọi luôn truyền `quantum >= 1` hoặc `num_frames >= 1`, khiến `schedule_round_robin` lặp vô tận khi `quantum == 0`, hoặc `lru_replace` hoảng loạn (`panic!`) ở `.unwrap()` khi `frames` rỗng, hoặc `SimulatedMmu` tính sai bit mặt nạ khi `page_size` không phải lũy thừa của `2`.
   - ✅ **Chuẩn mực**: Trả về lỗi miền có cấu trúc `Result<_, OsError>` tại hàm khởi tạo và hàm `try_*` (`InvalidConfig`, `InvalidProcess`), áp dụng triết lý *"Parse, don't validate"* như [Chương 20](./chuong_20.md).
3. **Lặp tăng `clock += 1` từng nhịp khi CPU đang rảnh dài hoặc trừ số nguyên không dấu thiếu kiểm tra**:
   - ❌ **Đối mẫu**: Viết `None => clock += 1` khi chưa có tiến trình nào tới (một bài test có `arrives_at = 1_000_000_000` sẽ treo vài giây), hoặc trừ `end - start` trước khi kiểm tra thứ tự dẫn đến tràn dưới (*underflow panic*).
   - ✅ **Chuẩn mực**: Nhảy thẳng `clock` đến `next_arrival` của tiến trình chưa xong sớm nhất và cộng phần chênh lệch vào `idle_ticks`, kết hợp `saturating_add`/`saturating_sub` ở mọi phép hạch toán.
4. **Duyệt đồ thị bằng tập `visited` hai màu hoặc khóa nhiều `Mutex` theo thứ tự tùy tiện**:
   - ❌ **Đối mẫu**: Đánh dấu mỗi đỉnh trong `WaitForGraph` chỉ bằng một `HashSet<u32>` (khiến đồ thị hình thoi không chu trình bị báo nhầm là bế tắc), và trong mã thực tế để luồng A khóa `lock_1 -> lock_2` trong khi luồng B khóa `lock_2 -> lock_1`.
   - ✅ **Chuẩn mực**: Dùng thuật toán DFS 3 màu (`Trắng / Xám / Đen`) trong `WaitForGraph::has_deadlock`, và áp đặt thứ tự khóa toàn cục tăng dần thông qua `LockOrderChecker` (hoặc gộp dữ liệu chung vào một cấu trúc dưới duy nhất một khóa).
5. **Chuyển thẳng `procs: Vec<Process>` làm hỏng bản gốc khi chạy nhiều thí nghiệm so sánh**:
   - ❌ **Đối mẫu**: Giữ `&mut [Process]` hoặc dùng lại biến `procs` đã bị *move* sang `schedule_fcfs` để truyền tiếp sang `schedule_sjf` (gây `E0382`), hoặc giữ tham chiếu `&frames[0]` trong khi gọi `frames.push(...)` (gây `E0502`).
   - ✅ **Chuẩn mực**: Truyền bản sao sạch qua closure tạo dữ liệu đầu vào (`let make_procs = || vec![...];`) hoặc nhận sở hữu tường minh từng phiên mô phỏng tách biệt, bảo đảm mỗi thuật toán chạy trên trạng thái ban đầu nguyên vẹn.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Năm thí nghiệm dưới đây tách rời từng cơ chế lõi của Chương 64 thành những chương trình Rust 2024 độc lập, tự chạy và có kiểm chứng bằng `assert!`. Bạn có thể biên dịch trực tiếp từng khối bằng `rustc --edition 2024` để quan sát hành vi từng dòng trước khi đọc toàn bộ crate `code/ch64/src/main.rs`.

### Thí nghiệm 1: Hiệu ứng Đoàn xe ở FCFS vs SJF, SRTF và Round-Robin

Thí nghiệm này dựng một tập `3` tiến trình kinh điển (`P1` nặng `10` nhịp đến sớm tại `0`, `P2` cực nhẹ `2` nhịp đến tại `1`, `P3` nhẹ `3` nhịp đến tại `2`), đo trực tiếp **thời gian chờ trung bình**, **thời gian đáp ứng trung bình** và **số lần chuyển ngữ cảnh** để chứng minh tại sao FCFS sập bẫy đoàn xe còn SRTF đạt thời gian chờ nhỏ nhất.

```rust
use std::collections::VecDeque;

#[derive(Clone)]
struct Job {
    pid: u32,
    arrives: u64,
    burst: u64,
    remaining: u64,
    first_run: Option<u64>,
    finish: u64,
}

impl Job {
    fn new(pid: u32, arrives: u64, burst: u64) -> Self {
        Self { pid, arrives, burst, remaining: burst, first_run: None, finish: 0 }
    }
    fn wait(&self) -> u64 {
        (self.finish - self.arrives) - self.burst
    }
    fn response(&self) -> u64 {
        self.first_run.unwrap() - self.arrives
    }
}

fn run_fcfs(mut jobs: Vec<Job>) -> (f64, f64, usize) {
    jobs.sort_by_key(|j| (j.arrives, j.pid));
    let mut clock = 0;
    for j in &mut jobs {
        clock = clock.max(j.arrives);
        j.first_run = Some(clock);
        clock += j.burst;
        j.finish = clock;
    }
    let n = jobs.len() as f64;
    (
        jobs.iter().map(Job::wait).sum::<u64>() as f64 / n,
        jobs.iter().map(Job::response).sum::<u64>() as f64 / n,
        jobs.len().saturating_sub(1),
    )
}

fn run_srtf(mut jobs: Vec<Job>) -> (f64, f64, usize) {
    let n = jobs.len();
    let (mut clock, mut done, mut switches) = (0u64, 0usize, 0usize);
    let mut prev: Option<u32> = None;
    while done < n {
        if let Some(i) = (0..n)
            .filter(|&i| jobs[i].remaining > 0 && jobs[i].arrives <= clock)
            .min_by_key(|&i| (jobs[i].remaining, jobs[i].pid))
        {
            if let Some(p) = prev && p != jobs[i].pid {
                switches += 1;
            }
            prev = Some(jobs[i].pid);
            if jobs[i].first_run.is_none() {
                jobs[i].first_run = Some(clock);
            }
            jobs[i].remaining -= 1;
            clock += 1;
            if jobs[i].remaining == 0 {
                jobs[i].finish = clock;
                done += 1;
            }
        } else {
            clock += 1;
        }
    }
    let nf = n as f64;
    (
        jobs.iter().map(Job::wait).sum::<u64>() as f64 / nf,
        jobs.iter().map(Job::response).sum::<u64>() as f64 / nf,
        switches,
    )
}

fn run_rr(mut jobs: Vec<Job>, quantum: u64) -> (f64, f64, usize) {
    let n = jobs.len();
    let (mut clock, mut done, mut switches) = (0u64, 0usize, 0usize);
    let mut q = VecDeque::new();
    let mut seen = vec![false; n];
    let mut prev: Option<u32> = None;
    let admit = |clk: u64, q: &mut VecDeque<usize>, seen: &mut [bool], jobs: &[Job]| {
        for i in 0..jobs.len() {
            if !seen[i] && jobs[i].arrives <= clk {
                seen[i] = true;
                q.push_back(i);
            }
        }
    };
    admit(clock, &mut q, &mut seen, &jobs);
    while done < n {
        if let Some(i) = q.pop_front() {
            if let Some(p) = prev && p != jobs[i].pid {
                switches += 1;
            }
            prev = Some(jobs[i].pid);
            if jobs[i].first_run.is_none() {
                jobs[i].first_run = Some(clock);
            }
            let slice = quantum.min(jobs[i].remaining);
            for _ in 0..slice {
                clock += 1;
                admit(clock, &mut q, &mut seen, &jobs);
            }
            jobs[i].remaining -= slice;
            if jobs[i].remaining == 0 {
                jobs[i].finish = clock;
                done += 1;
            } else {
                q.push_back(i);
            }
        } else {
            clock += 1;
            admit(clock, &mut q, &mut seen, &jobs);
        }
    }
    let nf = n as f64;
    (
        jobs.iter().map(Job::wait).sum::<u64>() as f64 / nf,
        jobs.iter().map(Job::response).sum::<u64>() as f64 / nf,
        switches,
    )
}

fn main() {
    let mk = || vec![Job::new(1, 0, 10), Job::new(2, 1, 2), Job::new(3, 2, 3)];
    let (w_fcfs, r_fcfs, cs_fcfs) = run_fcfs(mk());
    let (w_srtf, r_srtf, cs_srtf) = run_srtf(mk());
    let (w_rr, r_rr, cs_rr) = run_rr(mk(), 2);

    assert!(w_srtf < w_fcfs);
    assert!(r_rr < r_fcfs);
    assert!(cs_rr >= cs_fcfs);
    println!("Thí nghiệm 1 OK:");
    println!("  FCFS | wait={w_fcfs:.2}, resp={r_fcfs:.2}, cs={cs_fcfs}");
    println!("  SRTF | wait={w_srtf:.2}, resp={r_srtf:.2}, cs={cs_srtf}");
    println!("  RR-2 | wait={w_rr:.2}, resp={r_rr:.2}, cs={cs_rr}");
}
```

### Thí nghiệm 2: Hàng đợi Phản hồi Nhiều mức (MLFQ) & *Priority Boost* Chống Đói

Thí nghiệm thứ hai cài đặt một bộ lập lịch MLFQ 3 tầng (`quantums = [2, 4, 8]`, `boost_interval = 14`) để chứng minh hai hành vi cốt lõi của bộ lập lịch tương tác hiện đại: tiến trình ngắn đến sau tự động được phục vụ ngay ở tầng `0` thay vì chờ sau tiến trình nặng đang bị giáng xuống tầng `2`, và tiến trình nặng vẫn hoàn tất đúng hạn nhờ chu kỳ nâng ưu tiên.

```rust
use std::collections::VecDeque;

struct Task {
    pid: u32,
    arrives: u64,
    remaining: u64,
    finish: u64,
    level: usize,
    used_in_level: u64,
}

fn main() {
    let quantums = [2u64, 4, 8];
    let boost_interval = 14u64;
    let mut tasks = vec![
        Task { pid: 1, arrives: 0, remaining: 12, finish: 0, level: 0, used_in_level: 0 },
        Task { pid: 2, arrives: 3, remaining: 2, finish: 0, level: 0, used_in_level: 0 },
        Task { pid: 3, arrives: 5, remaining: 2, finish: 0, level: 0, used_in_level: 0 },
    ];

    let mut qs = [VecDeque::new(), VecDeque::new(), VecDeque::new()];
    let mut admitted = vec![false; tasks.len()];
    let (mut clock, mut done, mut since_boost) = (0u64, 0usize, 0u64);
    let mut cur: Option<usize> = None;

    let admit = |clk: u64, qs: &mut [VecDeque<usize>; 3], adm: &mut [bool], ts: &[Task]| {
        for i in 0..ts.len() {
            if !adm[i] && ts[i].arrives <= clk {
                adm[i] = true;
                qs[0].push_back(i);
            }
        }
    };
    admit(clock, &mut qs, &mut admitted, &tasks);

    while done < tasks.len() {
        if since_boost >= boost_interval {
            since_boost = 0;
            if let Some(i) = cur.take() {
                qs[tasks[i].level].push_back(i);
            }
            let mut all = Vec::new();
            for q in &mut qs {
                while let Some(i) = q.pop_front() {
                    all.push(i);
                }
            }
            all.sort_by_key(|&i| tasks[i].pid);
            for i in all {
                tasks[i].level = 0;
                tasks[i].used_in_level = 0;
                qs[0].push_back(i);
            }
        }

        if let Some(i) = cur
            && let Some(hi) = qs.iter().position(|q| !q.is_empty())
            && hi < tasks[i].level
        {
            qs[tasks[i].level].push_back(i);
            cur = None;
        }
        if cur.is_none()
            && let Some(hi) = qs.iter().position(|q| !q.is_empty())
        {
            cur = qs[hi].pop_front();
        }

        let i = cur.expect("luôn có việc trong thí nghiệm");
        tasks[i].remaining -= 1;
        tasks[i].used_in_level += 1;
        clock += 1;
        since_boost += 1;
        admit(clock, &mut qs, &mut admitted, &tasks);

        if tasks[i].remaining == 0 {
            tasks[i].finish = clock;
            done += 1;
            cur = None;
        } else if tasks[i].used_in_level >= quantums[tasks[i].level] {
            tasks[i].used_in_level = 0;
            if tasks[i].level + 1 < quantums.len() {
                tasks[i].level += 1;
            }
            qs[tasks[i].level].push_back(i);
            cur = None;
        }
    }

    // Hai tác vụ ngắn P2 và P3 đều xong ngay tại tầng 0 dù P1 đã khởi chạy từ t=0!
    assert_eq!(tasks[1].finish - tasks[1].arrives, 2);
    assert_eq!(tasks[2].finish - tasks[2].arrives, 2);
    assert_eq!(tasks[0].finish, 16);
    println!(
        "Thí nghiệm 2 OK: P2 turnaround={}, P3 turnaround={}, P1 batch xong tại t={}",
        tasks[1].finish - tasks[1].arrives,
        tasks[2].finish - tasks[2].arrives,
        tasks[0].finish
    );
}
```

### Thí nghiệm 3: Phần cứng MMU, TLB, Bảo vệ `W^X` & Xóa TLB khi Chuyển ngữ cảnh

Thí nghiệm thứ ba cô lập đơn vị dịch địa chỉ ảo MMU với trang `4096` byte và một TLB `2` chỗ: lần đọc đầu đi bộ qua bảng trang (`100 ns`), lần đọc kế tiếp trong cùng trang trúng TLB (`1 ns`), thao tác ghi đè lên trang `.text` (`R-X`) bị phần cứng chặn đứng (`W^X`), và lệnh chuyển ngữ cảnh làm rỗng TLB khiến lần truy cập tiếp theo mất `100 ns` để nạp lại.

```rust
use std::collections::{HashMap, VecDeque};

#[derive(Clone, Copy)]
struct Pte {
    frame: u64,
    write: bool,
    exec: bool,
    dirty: bool,
}

struct MiniMmu {
    tlb: VecDeque<u64>,
    tlb_cap: usize,
    pt: HashMap<u64, Pte>,
    hits: u64,
    misses: u64,
}

impl MiniMmu {
    fn new(tlb_cap: usize) -> Self {
        Self { tlb: VecDeque::new(), tlb_cap, pt: HashMap::new(), hits: 0, misses: 0 }
    }

    fn access(&mut self, vaddr: u64, is_write: bool, is_exec: bool) -> Result<(u64, u64), &'static str> {
        let vpn = vaddr >> 12;
        let offset = vaddr & 0xFFF;
        let pte = self.pt.get_mut(&vpn).ok_or("PageFault")?;
        if is_write && !pte.write {
            return Err("PermissionDenied: W^X chan ghi vao trang chi doc/thuc thi");
        }
        if is_exec && !pte.exec {
            return Err("PermissionDenied: NX bit chan thuc thi tren trang du lieu");
        }
        if is_write {
            pte.dirty = true;
        }
        let pa = (pte.frame << 12) | offset;
        if self.tlb.contains(&vpn) {
            self.hits += 1;
            Ok((pa, 1))
        } else {
            self.misses += 1;
            if self.tlb.len() == self.tlb_cap {
                self.tlb.pop_front();
            }
            self.tlb.push_back(vpn);
            Ok((pa, 100))
        }
    }

    fn flush_tlb(&mut self) {
        self.tlb.clear();
    }
}

fn main() {
    let mut mmu = MiniMmu::new(2);
    mmu.pt.insert(0x10, Pte { frame: 0xAB, write: false, exec: true, dirty: false });
    mmu.pt.insert(0x20, Pte { frame: 0xCD, write: true, exec: false, dirty: false });

    let (pa1, lat1) = mmu.access(0x10_123, false, true).unwrap();
    let (pa2, lat2) = mmu.access(0x10_456, false, false).unwrap();
    assert_eq!(pa1, 0xAB_123);
    assert_eq!(pa2, 0xAB_456);
    assert_eq!((lat1, lat2), (100, 1));

    // Kiểm tra tường lửa W^X: cấm ghi lên .text và cấm chạy mã trên Heap/Stack!
    assert!(mmu.access(0x10_000, true, false).is_err());
    assert!(mmu.access(0x20_000, false, true).is_err());

    // Chuyển ngữ cảnh xóa TLB -> lần ghi kế tiếp phải đi bộ bảng trang 100ns
    mmu.flush_tlb();
    let (_, lat3) = mmu.access(0x20_008, true, false).unwrap();
    assert_eq!(lat3, 100);
    assert!(mmu.pt[&0x20].dirty);
    println!("Thí nghiệm 3 OK: TLB hits={}, misses={}, PA=0x{pa1:X}", mmu.hits, mmu.misses);
}
```

### Thí nghiệm 4: Chứng minh Thực nghiệm Nghịch lý Bélády (FIFO vs Clock & LRU)

Thí nghiệm thứ tư tái hiện chính xác nghịch lý nổi tiếng trên chuỗi `1, 2, 3, 4, 1, 2, 5, 1, 2, 3, 4, 5`: khi nâng bộ nhớ từ `3` khung lên `4` khung, FIFO tăng lỗi từ `9` lên `10`, trong khi LRU giảm từ `10` xuống `8` và Clock giữ tính ổn định cao chỉ với 1 bit tham chiếu mỗi khung.

```rust
use std::collections::{HashMap, VecDeque};

fn sim_fifo(refs: &[u64], cap: usize) -> usize {
    let mut q = VecDeque::new();
    let mut faults = 0;
    for &p in refs {
        if !q.contains(&p) {
            faults += 1;
            if q.len() == cap {
                q.pop_front();
            }
            q.push_back(p);
        }
    }
    faults
}

fn sim_lru(refs: &[u64], cap: usize) -> usize {
    let mut frames = Vec::new();
    let mut last = HashMap::new();
    let mut faults = 0;
    for (t, &p) in refs.iter().enumerate() {
        if !frames.contains(&p) {
            faults += 1;
            if frames.len() == cap {
                let victim = *frames.iter().min_by_key(|&&x| last[&x]).unwrap();
                frames.retain(|&x| x != victim);
            }
            frames.push(p);
        }
        last.insert(p, t);
    }
    faults
}

fn sim_clock(refs: &[u64], cap: usize) -> usize {
    let mut ring: Vec<(u64, bool)> = Vec::new();
    let (mut hand, mut faults) = (0usize, 0usize);
    for &p in refs {
        if let Some(i) = ring.iter().position(|&(x, _)| x == p) {
            ring[i].1 = true;
        } else {
            faults += 1;
            if ring.len() < cap {
                ring.push((p, true));
            } else {
                while ring[hand].1 {
                    ring[hand].1 = false;
                    hand = (hand + 1) % cap;
                }
                ring[hand] = (p, true);
                hand = (hand + 1) % cap;
            }
        }
    }
    faults
}

fn main() {
    let belady = [1u64, 2, 3, 4, 1, 2, 5, 1, 2, 3, 4, 5];
    let (f3, f4) = (sim_fifo(&belady, 3), sim_fifo(&belady, 4));
    let (l3, l4) = (sim_lru(&belady, 3), sim_lru(&belady, 4));
    let (c3, c4) = (sim_clock(&belady, 3), sim_clock(&belady, 4));

    assert_eq!((f3, f4), (9, 10));
    assert!(f4 > f3, "FIFO mắc nghịch lý Bélády!");
    assert!(l4 <= l3, "LRU là thuật toán ngăn xếp!");
    println!("Thí nghiệm 4 OK:");
    println!("  FIFO : 3 khung={f3} lỗi -> 4 khung={f4} lỗi (TĂNG!)");
    println!("  LRU  : 3 khung={l3} lỗi -> 4 khung={l4} lỗi");
    println!("  Clock: 3 khung={c3} lỗi -> 4 khung={c4} lỗi");
}
```

### Thí nghiệm 5: Phát hiện Bế tắc 3 màu & Phòng ngừa bằng Thứ tự Khóa + Banker

Thí nghiệm cuối mô phỏng một đồ thị chờ đợi có phân biệt giữa DAG hình thoi vô hại với chu trình bế tắc thật sự, kết hợp bộ kiểm tra thứ tự khóa toàn cục và một bước thẩm định an toàn theo Thuật toán Chủ nhà băng.

```rust
use std::collections::{BTreeMap, HashMap};

fn find_cycle(edges: &BTreeMap<u32, Vec<u32>>) -> Option<Vec<u32>> {
    fn dfs(
        u: u32,
        edges: &BTreeMap<u32, Vec<u32>>,
        color: &mut HashMap<u32, u8>,
        path: &mut Vec<u32>,
    ) -> Option<Vec<u32>> {
        color.insert(u, 1);
        path.push(u);
        if let Some(adj) = edges.get(&u) {
            for &v in adj {
                match color.get(&v).copied().unwrap_or(0) {
                    1 => {
                        let start = path.iter().position(|&x| x == v).unwrap();
                        return Some(path[start..].to_vec());
                    }
                    0 => {
                        if let Some(c) = dfs(v, edges, color, path) {
                            return Some(c);
                        }
                    }
                    _ => {}
                }
            }
        }
        path.pop();
        color.insert(u, 2);
        None
    }

    let mut color = HashMap::new();
    let mut path = Vec::new();
    for &node in edges.keys() {
        if color.get(&node).copied().unwrap_or(0) == 0
            && let Some(c) = dfs(node, edges, &mut color, &mut path)
        {
            return Some(c);
        }
    }
    None
}

fn check_banker(max: &[Vec<u64>], alloc: &[Vec<u64>], avail: &[u64]) -> Option<Vec<usize>> {
    let (n, m) = (max.len(), avail.len());
    let mut work = avail.to_vec();
    let mut done = vec![false; n];
    let mut seq = Vec::with_capacity(n);
    for _ in 0..n {
        let i = (0..n).find(|&i| !done[i] && (0..m).all(|j| max[i][j] - alloc[i][j] <= work[j]))?;
        for j in 0..m {
            work[j] += alloc[i][j];
        }
        done[i] = true;
        seq.push(i);
    }
    Some(seq)
}

fn main() {
    // 1. Đồ thị hình thoi không có chu trình -> An toàn (nhờ kiểm màu Đen = 2)
    let mut dag = BTreeMap::new();
    dag.insert(1, vec![2, 3]);
    dag.insert(2, vec![3]);
    assert_eq!(find_cycle(&dag), None);

    // 2. Thêm cạnh ngược 3 -> 1 -> Bắt đúng chu trình [1, 2, 3]
    dag.insert(3, vec![1]);
    assert_eq!(find_cycle(&dag), Some(vec![1, 2, 3]));

    // 3. Banker's algorithm: kiểm chứng chuỗi an toàn
    let max = vec![vec![7, 5, 3], vec![3, 2, 2], vec![9, 0, 2], vec![2, 2, 2], vec![4, 3, 3]];
    let alloc = vec![vec![0, 1, 0], vec![2, 0, 0], vec![3, 0, 2], vec![2, 1, 1], vec![0, 0, 2]];
    let safe = check_banker(&max, &alloc, &[3, 3, 2]);
    assert_eq!(safe, Some(vec![1, 3, 0, 2, 4]));
    println!("Thí nghiệm 5 OK: cycle=[1, 2, 3], banker safe={safe:?}");
}
```

> **Mã nguồn dự án hoàn chỉnh (`code/ch64/src/main.rs`)**: Triển khai đầy đủ năm mô-đun (`error`, `pcb`, `scheduler`, `paging`, `deadlock`) với `#![forbid(unsafe_code)]`, `0` `#[allow(dead_code)]`, `0` phụ thuộc ngoài và **`29` bài kiểm thử đơn vị tất định**. Chạy kiểm chứng toàn bộ bằng `cd code && cargo run -p ch64` và `cd code && cargo test -p ch64` (hoặc biên dịch độc lập bằng `rustc --edition 2024 --test`).

### Giải phẫu Kiến trúc Crate `ch64` & Bất biến Kỹ thuật

Crate `code/ch64/src/main.rs` đóng gói trọn vẹn ba trụ cột nội tại hệ điều hành thành năm mô-đun tách biệt nhưng tương tác chặt chẽ qua các bất biến kiểu tĩnh:

1. **Mô-đun `error` (`OsError`)**: Thay thế các giá trị `None` mơ hồ hoặc hoảng loạn `panic!` bằng một `enum` lỗi miền cài đặt `Display` và `std::error::Error`, phân biệt rành mạch `InvalidConfig` (lượng tử `0`, số khung `0`, trang không phải lũy thừa của `2`, ma trận Banker sai kích thước), `InvalidProcess` (burst bằng `0`, chuyển trạng thái sai), `PageFaultUnmapped`, `PermissionDenied` (vi phạm `W^X` hoặc `NX`), `LockOrderViolation`, `DeadlockDetected` và `UnsafeState`.
2. **Mô-đun `pcb` (`ProcessState`, `Process`, `ScheduleResult`, `summarize_schedule`)**: Lưu giữ thông tin PCB tối thiểu, ép chuyển trạng thái theo máy trạng thái 5 bước qua `can_transition()`, tránh lỗi chia cho `0` sinh `NaN` khi `procs` rỗng, nhảy qua các khoảng rảnh dài mà không tốn vòng lặp, và tính đủ `avg_wait`, `mean_turnaround`, `avg_response`, `context_switches`, `idle_ticks` và `cpu_utilization`.
3. **Mô-đun `scheduler` (`schedule_fcfs`, `schedule_sjf`, `schedule_srtf`, `try_schedule_round_robin`, `MlfqConfig`, `schedule_mlfq`)**: Chuẩn hóa việc giải quyết hòa bằng bộ khóa `(metric, arrives_at, pid)`, giải quyết triệt để lỗi treo vô tận khi `quantum == 0` qua `Result`, áp dụng bước nhảy thời gian thông minh khi hàng đợi rỗng, và cài đặt hoàn chỉnh MLFQ kèm *Priority Boost* chống đói.
4. **Mô-đun `paging` (`PagePermissions`, `PageTable`, `TlbCache`, `SimulatedMmu`, `ReplacementResult`, `fifo_replace`, `lru_replace`, `clock_replace`, `optimal_replacement`)**: Mô phỏng đường dịch địa chỉ thật từ `TLB -> PageTable -> PageFault` với kiểm tra `W^X`, cập nhật bit `referenced`/`dirty`, hỗ trợ `on_context_switch()` xóa TLB, và cung cấp đầy đủ `try_*` lẫn hàm tiện ích cho bốn thuật toán thay trang.
5. **Mô-đun `deadlock` (`WaitForGraph`, `LockOrderChecker`, `BankerState`, `safe_state`)**: Sử dụng `BTreeMap` để duyệt đồ thị hoàn toàn tất định khi tìm chu trình DFS 3 màu, hỗ trợ `remove_process` cho kịch bản khôi phục, thực thi kiểm soát thứ tự khóa tăng dần theo từng luồng qua `LockOrderChecker`, và cài đặt `BankerState::request_resources` có cơ chế **hoàn tác giao dịch** mỗi khi cấp phát thử rơi vào trạng thái không an toàn.

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Trong quá trình viết các bộ mô phỏng hệ điều hành (lập lịch, quản lý bảng trang và phát hiện bế tắc) bằng Rust 2024, năm lỗi biên dịch sau xuất hiện thường xuyên nhất:

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **E0369** | `binary operation '==' cannot be applied to type 'Pcb'` | Gắn `#[derive(PartialEq)]` lên `Snapshot` hoặc `ScheduleResult`, nhưng kiểu trường `Pcb` / `Process` nằm bên trong lại quên derive `PartialEq`. | Bổ sung `#[derive(PartialEq)]` cho mọi kiểu thành phần lồng nhau, hoặc tự cài `impl PartialEq` nếu cần bỏ qua trường phụ trợ. |
| **E0277** | `the trait bound 'f64: Ord' is not satisfied` | Dùng số thực `f64` làm khóa của `BTreeMap` (ví dụ bảng xếp hạng ưu tiên theo tỷ lệ thời gian chờ) hoặc truyền vào `.min_by_key(...)`. Do `f64::NAN` phá vỡ thứ tự toàn phần nên Rust không cài `Ord` cho `f64`. | Dùng số nguyên xác định làm khóa (ví dụ `(remaining, arrives_at, pid)`), hoặc dùng `.min_by(\|a, b\| a.total_cmp(b))` nếu thực sự cần so sánh `f64`. |
| **E0382** | `borrow of moved value: 'procs'` | Truyền `procs: Vec<Process>` theo giá trị vào hàm lập lịch thứ nhất (ví dụ `schedule_fcfs(procs)`), sau đó tiếp tục gọi `procs.len()` hoặc truyền vào `schedule_sjf(procs)`. | Truyền từng bản sao độc lập (dùng `.clone()` hoặc hàm factory `let mk = \|\| vec![...];`), hoặc sửa hàm chỉ đọc sang nhận lát cắt `&[Process]`. |
| **E0502** | `cannot borrow 'frames' as mutable because it is also borrowed as immutable` | Đang giữ tham chiếu bất biến `let head = &frames[0];` trỏ vào vùng nhớ của `Vec`, rồi lại gọi `frames.push(99)` (có thể tái cấp phát lại vùng nhớ Heap và biến `head` thành con trỏ lơ lửng!) khi `head` vẫn còn được đọc ở phía sau. | Sao chép giá trị nguyên thủy (`let head = frames[0];` vì `u64` là `Copy`), hoặc hoàn tất việc đọc `head` trước khi gọi `frames.push(...)`. |
| **E0499** | `cannot borrow 'mmu' as mutable more than once at a time` | Giữ đồng thời tham chiếu khả biến `let r1 = &mut mmu;` rồi gọi tiếp `mmu.translate(...)` trước khi sử dụng `r1.map(...)`, vi phạm bất biến *Aliasing XOR Mutability*. | Kết thúc vòng đời của `r1` trước khi gọi phương thức tiếp theo trên `mmu`, hoặc truy cập trực tiếp qua một tham chiếu khả biến duy nhất tại mỗi thời điểm. |

### Chẩn đoán Thực tế từ `rustc --edition 2024`

Đoạn mã minh họa dưới đây gộp cả năm lỗi kinh điển khi viết mô phỏng PCB, bảng điểm `BTreeMap`, hàng đợi khung nhớ và MMU:

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (dùng `rust,ignore` để minh họa chẩn đoán):
use std::collections::BTreeMap;

struct Pcb {
    pid: u32,
}

#[derive(PartialEq)]
struct Snapshot {
    active: Pcb, // E0369: Pcb chưa cài PartialEq
}

struct Mmu {
    page_size: u64,
}

impl Mmu {
    fn map(&mut self, _vpn: u64) {}
    fn translate(&mut self, _addr: u64) {}
}

fn demo_errors(procs: Vec<Pcb>, mut frames: Vec<u64>, mut mmu: Mmu) {
    let mut scores: BTreeMap<f64, u32> = BTreeMap::new();
    scores.insert(1.5, 1); // E0277: f64 không cài Ord

    let consumed = |v: Vec<Pcb>| v.len();
    let _a = consumed(procs); // Move procs
    let _b = procs.len();     // E0382: dùng sau khi Move

    let head = &frames[0];    // mượn bất biến
    frames.push(99);          // E0502: mượn khả biến khi đang giữ head
    println!("head={head}");

    let r1 = &mut mmu;        // mượn khả biến 1
    mmu.translate(0x1000);    // E0499: mượn khả biến 2 khi r1 còn dùng ở dưới
    r1.map(1);
}
```

Đầu ra chẩn đoán thu được trực tiếp từ `rustc --edition 2024` (Lượt 1 kiểm kiểu `E0369`, `E0277`; Lượt 2 kiểm mượn `E0382`, `E0502`, `E0499` sau khi sửa Lượt 1):

```text
error[E0369]: binary operation `==` cannot be applied to type `Pcb`
 --> <anon>:9:5
  |
7 | #[derive(PartialEq)]
  |          --------- in this derive macro expansion
8 | struct Snapshot {
9 |     active: Pcb,
  |     ^^^^^^^^^^^
  |
note: an implementation of `PartialEq` might be missing for `Pcb`
 --> <anon>:3:1
  |
3 | struct Pcb {
  | ^^^^^^^^^^ must implement `PartialEq`

error[E0277]: the trait bound `f64: Ord` is not satisfied
    --> <anon>:23:12
     |
  23 |     scores.insert(1.5, 1);
     |            ^^^^^^ --- `f64` doesn't satisfy the trait bound
     |            |
     |            the trait `Ord` is not implemented for `f64`

--- Sau khi bổ sung PartialEq và đổi khóa sang u64 (Lượt 2: Borrow Checker) ---

error[E0382]: borrow of moved value: `procs`
  --> <anon>:28:14
   |
22 | fn demo_borrow_checker(procs: Vec<Pcb>, mut frames: Vec<u64>, mut mmu: M...
   |                        ----- move occurs because `procs` has type `Vec<Pcb>`, which does not implement the `Copy` trait
...
27 |     let _a = consumed(procs);
   |                       ----- value moved here
28 |     let _b = procs.len();
   |              ^^^^^ value borrowed here after move

error[E0502]: cannot borrow `frames` as mutable because it is also borrowed as immutable
  --> <anon>:31:5
   |
30 |     let head = &frames[0];
   |                 ------ immutable borrow occurs here
31 |     frames.push(99);
   |     ^^^^^^^^^^^^^^^ mutable borrow occurs here
32 |     println!("head={head}");
   |                     ---- immutable borrow later used here

error[E0499]: cannot borrow `mmu` as mutable more than once at a time
  --> <anon>:35:5
   |
34 |     let r1 = &mut mmu;
   |              -------- first mutable borrow occurs here
35 |     mmu.translate(0x1000);
   |     ^^^ second mutable borrow occurs here
36 |     r1.map(1);
   |     -- first borrow later used here
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ

1. **Hệ điều hành là trọng tài điều phối ba tài nguyên hữu hạn (CPU, RAM và Khóa)**: Mọi bộ lập lịch, bộ quản lý bộ nhớ ảo và cơ chế chống bế tắc đều tồn tại để cân bằng giữa *thông lượng cực đại*, *độ trễ đáp ứng thấp*, *công bằng không đói* và *an toàn cô lập*.
2. **Không có bộ lập lịch nào toàn năng cho mọi mục tiêu**: FCFS mắc hiệu ứng đoàn xe; SJF và SRTF tối ưu thời gian chờ nhưng có nguy cơ gây đói cho việc dài; Round-Robin công bằng nhưng trả giá bằng chuyển ngữ cảnh và làm lạnh TLB/cache; MLFQ kết hợp *Priority Boost* tự động nhận diện hành vi tương tác mà không cần biết trước độ dài công việc.
3. **Khoảng cách `100.000×` giữa RAM và đĩa tạo nên giá trị của TLB và nguyên lý cục bộ**: Dịch địa chỉ qua MMU cần TLB đạt tỷ lệ trúng gần tuyệt đối để giữ độ trễ nano-giây, trong khi chính sách thay trang quyết định mức lỗi trang — và `Clock` đạt chất lượng tiệm cận `LRU` chỉ bằng `1` bit phần cứng mỗi khung nhớ.
4. **Nghịch lý Bélády nhắc ta luôn đo và kiểm chứng bất biến toán học**: Thuật toán không thuộc lớp ngăn xếp như FIFO có thể tăng lỗi trang khi được cấp thêm RAM; chỉ các thuật toán bảo toàn tính chất bao hàm như LRU và OPT mới đơn điệu cải thiện theo dung lượng bộ nhớ.
5. **Bế tắc cần đủ bốn điều kiện Coffman — phá vòng tròn là giải pháp tối ưu trong Rust**: Phát hiện chu trình trên `WaitForGraph` đòi hỏi DFS ba màu (`Trắng / Xám / Đen`) để không báo nhầm trên DAG hình thoi; trong khi phòng ngừa bằng thứ tự khóa toàn cục (`LockOrderChecker`) kết hợp `Mutex<T>` bọc dữ liệu giúp ngăn bế tắc mà không cần chi phí khai báo trước như Chủ nhà băng.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Bộ lập lịch Ưu tiên có Lão hóa chống Đói `schedule_priority_aging`)**:
   Lập lịch ưu tiên tĩnh (*Static Priority Scheduling*) luôn chọn tiến trình có trường `priority` nhỏ nhất đang sẵn sàng (`0` là cao nhất), nhưng lại mắc đúng nhược điểm gây đói cho các tiến trình ưu tiên thấp (`priority` lớn) nếu có liên tiếp việc ưu tiên cao tới. Hãy sử dụng `Process`, `ProcessState`, `ScheduleResult`, `summarize_schedule` và `OsError` của crate `ch64` để cài đặt hàm `pub fn schedule_priority_aging(mut procs: Vec<Process>, aging_interval: u64) -> Result<ScheduleResult, OsError>`:
   - Kiểm tra `aging_interval > 0` (nếu bằng `0` trả về `Err(OsError::InvalidConfig(...))`).
   - Theo dõi thời gian nằm chờ liên tục trong hàng sẵn sàng (`ready_wait[i]`) của từng tiến trình đã đến nhưng chưa được chạy ở nhịp hiện tại.
   - Cứ mỗi khi `ready_wait[i] >= aging_interval`, nâng mức ưu tiên của tiến trình đó bằng `priority = priority.saturating_sub(1)` và đặt lại `ready_wait[i] = 0`.
   - Tại mỗi nhịp thời gian, chọn tiến trình có `(priority, arrives_at, pid)` nhỏ nhất (có tiếm quyền khi có tiến trình ưu tiên cao hơn vừa đến hoặc vừa được lão hóa lên cao hơn). Viết `#[test]` và `fn main()` chứng minh một tiến trình ưu tiên cực thấp (`priority = 50`) vẫn không bao giờ bị đói khi có dòng tiến trình ưu tiên cao liên tục chen vào.

2. **Bài tập 2 (Trung bình — Bộ giám sát Tập làm việc & Phát hiện *Thrashing* `WorkingSetMonitor`)**:
   Theo mô hình *Working Set* của Peter Denning (1968), tập làm việc $W(t, \Delta)$ của một tiến trình tại bước $t$ là tập các trang ảo phân biệt xuất hiện trong $\Delta$ lần truy cập gần nhất. Nếu tổng nhu cầu khung nhớ $\sum_p |W_p(t, \Delta)|$ vượt quá tổng số khung RAM vật lý `total_frames`, hệ thống đang rơi vào trạng thái **Thrashing** và cần đình chỉ tiến trình có tập làm việc nhỏ nhất (hoặc lớn nhất tùy chính sách; trong bài này chọn đình chỉ tiến trình có tập làm việc nhỏ nhất để nhanh chóng giải phóng đúng lượng khung cần thiết mà giữ lại các tiến trình lõi, đồng thời tránh xóa sạch những trang lớn đang hoạt động).
   - Cài đặt `pub struct WorkingSetMonitor` với `new(window_delta: usize, total_frames: usize) -> Result<Self, OsError>` (chặn tham số bằng `0`).
   - Cài đặt `record_access(&mut self, pid: u32, virtual_page: u64) -> Vec<u32>`: ghi nhận truy cập vào cửa sổ trượt `VecDeque<u64>` độ dài tối đa `window_delta` cho tiến trình `pid`, tính tập làm việc hiện tại của từng tiến trình đang hoạt động, và nếu tổng nhu cầu vượt quá `total_frames`, trả về danh sách các `pid` bị khuyến nghị đình chỉ (*suspend*) theo thứ tự kích thước tập làm việc tăng dần (lấy `pid` nhỏ hơn làm chuẩn hòa) cho tới khi phần còn lại vừa khít `total_frames`.
   - Cài đặt `working_set_size(&self, pid: u32) -> usize` và `total_demand(&self) -> usize`. Viết `#[test]` và `fn main()` kiểm chứng hiện tượng cửa sổ trượt thu gọn kích thước tập làm việc khi tiến trình chuyển pha cục bộ và kích hoạt cảnh báo Thrashing đúng ngưỡng `total_frames`.

3. **Bài tập 3 (Nâng cao — Đồ thị Cấp phát Tài nguyên Đa thể hiện `ResourceAllocationGraph` & Khôi phục Bế tắc)**:
   Như đã phân tích ở Kiểm tra tư duy #3, `WaitForGraph` chỉ đúng khi mỗi loại tài nguyên có duy nhất `1` thể hiện. Khi hệ thống có nhiều loại tài nguyên và mỗi loại `r` có nhiều đơn vị giống hệt nhau (`total_units[r] >= 1`), một chu trình trong đồ thị chưa chắc đã là bế tắc. Hãy xây dựng `pub struct ResourceAllocationGraph` hỗ trợ phát hiện bế tắc chính xác theo thuật toán rút gọn ma trận/đồ thị:
   - Tài nguyên `r` (`0..num_resources`) có tổng `total_units[r]` đơn vị.
   - Cho phép đăng ký `allocate(pid: u32, resource: usize, units: u64) -> Result<(), OsError>` (kiểm tra không vượt quá `total_units[r]`) và `request(pid: u32, resource: usize, units: u64) -> Result<(), OsError>`.
   - Cài đặt `detect_deadlocked_pids(&self) -> Vec<u32>`: xác định các tiến trình không thể hoàn thành (thuật toán tương tự pha tìm kiếm thứ tự hoàn thành với vector `available` còn dư hiện tại: tiến trình nào có `request[pid] <= available` đều có thể chạy xong và trả lại toàn bộ `allocated[pid]` vào `available`; lặp lại cho tới khi không còn tiến trình nào rút gọn được nữa). Những tiến trình còn sót lại có yêu cầu đang treo chính là tập tiến trình thực sự mắc kẹt trong bế tắc!
   - Cài đặt `recover_min_victim(&mut self) -> Option<u32>`: nếu có bế tắc, chọn thu hồi (*kill*) tiến trình đang kẹt nắm giữ **ít tổng đơn vị tài nguyên nhất** (ưu tiên `pid` nhỏ nếu bằng nhau), trả toàn bộ tài nguyên nó giữ về kho và xóa các yêu cầu của nó, lặp lại nếu vẫn còn bế tắc hay trả về `Some(victim_pid)` của bước khôi phục vừa thực hiện. Viết `#[test]` và `fn main()` chứng minh rõ hai tình huống: (a) đồ thị có 1 chu trình trên tài nguyên `2` thể hiện nhưng **không bế tắc** vì một tiến trình ngoài chu trình có thể chạy xong và giải cứu cả nhóm, và (b) bế tắc thực sự được phát hiện và thu hồi sạch sẽ.

---

### Gợi ý & Lời giải

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Dùng mảng `effective_prio: Vec<u8>` khởi tạo từ `p.priority` và `ready_wait: Vec<u64>` khởi tạo bằng `0` cho cả `n` tiến trình. Ở mỗi nhịp thời gian `clock`:
1. Tìm tiến trình đã đến (`arrives_at <= clock`) có `remaining > 0` với khóa nhỏ nhất `(effective_prio[i], procs[i].arrives_at, procs[i].pid)`.
2. Nếu chọn được `i`: đẩy trạng thái của `i` lên `Running`, giảm `remaining` 1 nhịp, cập nhật `ready_wait[i] = 0`. Với mọi tiến trình `j != i` đã đến và chưa xong (`remaining > 0`), tăng `ready_wait[j] += 1`; hễ `ready_wait[j] >= aging_interval` thì hạ `effective_prio[j] = effective_prio[j].saturating_sub(1)` và reset `ready_wait[j] = 0`.
3. Đừng quên đặt lại `procs[j].state = ProcessState::Ready` nếu một tiến trình khác bị tiếm quyền, và nhảy `clock` tới `next_arrival` nếu không có tiến trình nào sẵn sàng!
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
pub fn schedule_priority_aging(
    mut procs: Vec<Process>,
    aging_interval: u64,
) -> Result<ScheduleResult, OsError> {
    if aging_interval == 0 {
        return Err(OsError::InvalidConfig(
            "chu kỳ lão hóa (aging_interval) phải lớn hơn 0",
        ));
    }

    let n = procs.len();
    let mut effective_prio: Vec<u8> = procs.iter().map(|p| p.priority).collect();
    let mut ready_wait = vec![0u64; n];
    let mut clock = 0u64;
    let mut idle_ticks = 0u64;
    let mut timeline = Vec::with_capacity(procs.iter().map(|p| p.time_needed as usize).sum());
    let mut done = 0usize;
    let mut last_idx: Option<usize> = None;

    while done < n {
        let pick = (0..n)
            .filter(|&i| procs[i].remaining > 0 && procs[i].arrives_at <= clock)
            .min_by_key(|&i| (effective_prio[i], procs[i].arrives_at, procs[i].pid));

        match pick {
            Some(i) => {
                if let Some(prev) = last_idx
                    && prev != i
                    && procs[prev].remaining > 0
                {
                    procs[prev].state = ProcessState::Ready;
                }
                if procs[i].start.is_none() {
                    procs[i].start = Some(clock);
                }
                procs[i].state = ProcessState::Running;
                timeline.push((clock, procs[i].pid));
                procs[i].remaining -= 1;
                ready_wait[i] = 0;
                clock += 1;

                // Lão hóa mọi tiến trình khác đang phải ngồi chờ trong hàng sẵn sàng.
                for j in 0..n {
                    if j != i && procs[j].remaining > 0 && procs[j].arrives_at < clock {
                        procs[j].state = ProcessState::Ready;
                        ready_wait[j] += 1;
                        if ready_wait[j] >= aging_interval {
                            ready_wait[j] = 0;
                            effective_prio[j] = effective_prio[j].saturating_sub(1);
                        }
                    }
                }

                if procs[i].remaining == 0 {
                    procs[i].end = Some(clock);
                    procs[i].state = ProcessState::Finished;
                    done += 1;
                }
                last_idx = Some(i);
            }
            None => {
                last_idx = None;
                let next_arrival = (0..n)
                    .filter(|&i| procs[i].remaining > 0)
                    .map(|i| procs[i].arrives_at)
                    .min()
                    .unwrap_or(clock);
                if next_arrival > clock {
                    idle_ticks += next_arrival - clock;
                    clock = next_arrival;
                }
            }
        }
    }

    Ok(summarize_schedule(procs, timeline, idle_ticks))
}

#[test]
fn exercise_1_priority_aging_prevents_low_priority_starvation() {
    assert!(matches!(
        schedule_priority_aging(vec![], 0),
        Err(OsError::InvalidConfig(_))
    ));

    // Tiến trình ưu tiên rất thấp (priority = 12) đến từ t=0,
    // sau đó liên tiếp nhiều việc ưu tiên cao (priority = 2) đến chen ngang.
    let mut procs = vec![Process::new(1, "low-prio", 0, 3, 12)];
    for k in 0..8u32 {
        procs.push(Process::new(10 + k, "hi-prio", (k as u64) * 2, 2, 2));
    }

    // Cứ mỗi 1 nhịp chờ được tăng 1 bậc ưu tiên -> chắc chắn leo lên <= 2 và chạy xong!
    let res = schedule_priority_aging(procs, 1).unwrap();
    let low = res.processes.iter().find(|p| p.pid == 1).unwrap();
    assert_eq!(low.state, ProcessState::Finished);
    assert!(low.end.unwrap() < 19, "low-prio phải chen được trước khi hết luồng high-prio");
}

fn main() -> Result<(), OsError> {
    let procs = vec![
        Process::new(1, "background-index", 0, 4, 10),
        Process::new(2, "ui-1", 0, 3, 1),
        Process::new(3, "ui-2", 2, 3, 1),
        Process::new(4, "ui-3", 4, 3, 1),
    ];
    let res = schedule_priority_aging(procs, 1)?;
    assert!(res.processes.iter().all(|p| p.state == ProcessState::Finished));
    println!(
        "Bài tập 1 hoàn tất: Priority Aging xong 4 việc, wait TB = {:.2}, CS = {}",
        res.avg_wait, res.context_switches
    );
    Ok(())
}
```
</details>

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Lưu `windows: BTreeMap<u32, VecDeque<u64>>` (dùng `BTreeMap` để duyệt các tiến trình theo `pid` hoàn toàn tất định). Khi gọi `record_access(pid, vpn)`:
- Đẩy `vpn` vào cuối `VecDeque` của `pid`; nếu `len() > self.window_delta`, gọi `pop_front()`.
- Viết hàm phụ tính kích thước tập làm việc của mỗi tiến trình bằng `HashSet<u64>` từ `VecDeque` hiện tại của tiến trình đó.
- Tính tổng cầu `total: usize`. Nếu `total > self.total_frames`, sắp danh sách `(ws_size, pid)` tăng dần rồi lần lượt đưa từng `pid` vào danh sách khuyến nghị đình chỉ và trừ `ws_size` khỏi `total` cho tới khi `total <= self.total_frames`.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
use std::collections::{BTreeMap, HashSet, VecDeque};

#[derive(Debug, Clone)]
pub struct WorkingSetMonitor {
    window_delta: usize,
    total_frames: usize,
    windows: BTreeMap<u32, VecDeque<u64>>,
}

impl WorkingSetMonitor {
    pub fn new(window_delta: usize, total_frames: usize) -> Result<Self, OsError> {
        if window_delta == 0 || total_frames == 0 {
            return Err(OsError::InvalidConfig(
                "window_delta và total_frames phải lớn hơn 0",
            ));
        }
        Ok(Self {
            window_delta,
            total_frames,
            windows: BTreeMap::new(),
        })
    }

    pub fn working_set_size(&self, pid: u32) -> usize {
        let Some(win) = self.windows.get(&pid) else {
            return 0;
        };
        let unique: HashSet<u64> = win.iter().copied().collect();
        unique.len()
    }

    pub fn total_demand(&self) -> usize {
        self.windows
            .keys()
            .map(|&pid| self.working_set_size(pid))
            .sum()
    }

    pub fn record_access(&mut self, pid: u32, virtual_page: u64) -> Vec<u32> {
        let win = self
            .windows
            .entry(pid)
            .or_insert_with(|| VecDeque::with_capacity(self.window_delta));
        if win.len() == self.window_delta {
            win.pop_front();
        }
        win.push_back(virtual_page);

        let mut demands: Vec<(usize, u32)> = self
            .windows
            .keys()
            .map(|&id| (self.working_set_size(id), id))
            .collect();
        let mut total: usize = demands.iter().map(|&(sz, _)| sz).sum();
        if total <= self.total_frames {
            return Vec::new();
        }

        // Tránh thrashing bằng cách chọn đình chỉ tiến trình có tập làm việc nhỏ nhất trước.
        demands.sort_unstable();
        let mut victims = Vec::new();
        for (sz, victim_pid) in demands {
            if total <= self.total_frames {
                break;
            }
            victims.push(victim_pid);
            total = total.saturating_sub(sz);
        }
        victims
    }
}

#[test]
fn exercise_2_working_set_monitor_detects_locality_shift_and_thrashing() {
    assert!(matches!(
        WorkingSetMonitor::new(0, 4),
        Err(OsError::InvalidConfig(_))
    ));
    let mut mon = WorkingSetMonitor::new(4, 5).unwrap();

    // Pha 1: P1 chạm 3 trang (1, 2, 3), P2 chạm 2 trang (10, 11) => tổng 5 <= 5 (An toàn)
    for page in [1, 2, 3, 1] {
        assert!(mon.record_access(1, page).is_empty());
    }
    assert_eq!(mon.working_set_size(1), 3);
    for page in [10, 11, 10, 11] {
        assert!(mon.record_access(2, page).is_empty());
    }
    assert_eq!(mon.total_demand(), 5);

    // P3 xuất hiện đòi thêm 1 trang -> tổng cầu 6 > 5 khung -> kích hoạt cảnh báo Thrashing!
    let suspend = mon.record_access(3, 99);
    assert_eq!(suspend, vec![3]);

    // P1 chuyển sang pha cục bộ hẹp (chỉ lặp 2 trang 4, 4, 4, 4) -> tập làm việc co về 1!
    for _ in 0..4 {
        mon.record_access(1, 4);
    }
    assert_eq!(mon.working_set_size(1), 1);
    assert_eq!(mon.total_demand(), 4);
}

fn main() -> Result<(), OsError> {
    let mut mon = WorkingSetMonitor::new(5, 4)?;
    for p in [1, 2, 3] {
        mon.record_access(100, p);
    }
    let suspend = mon.record_access(200, 50);
    assert!(suspend.is_empty());
    let suspend2 = mon.record_access(200, 51);
    assert_eq!(suspend2, vec![200]);
    println!("Bài tập 2 hoàn tất: phát hiện Thrashing và chọn đình chỉ PID {:?}", suspend2);
    Ok(())
}
```
</details>

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Dùng `total_units: Vec<u64>`, `allocated: BTreeMap<u32, Vec<u64>>`, và `requested: BTreeMap<u32, Vec<u64>>`.
- Để tính vector `avail[r]`: lấy `total_units[r] - sum_{pid} allocated[pid][r]`.
- Trong `detect_deadlocked_pids()`: khởi tạo `work = avail`, `pids` là mọi khóa xuất hiện trong `allocated` hoặc `requested`, `done` đánh dấu ai có thể hoàn tất. Một tiến trình có thể chạy xong nếu mọi `req[r] <= work[r]`; khi đó cộng trả `allocated[pid][r]` vào `work[r]` và đánh dấu `done`. Lặp vòng cố định cho tới khi không tiến trình nào được gỡ thêm. Tiến trình nào chưa `done` và có ít nhất một yêu cầu `> 0` chính là tiến trình bị bế tắc thực sự!
- Trong `recover_min_victim()`: gọi `detect_deadlocked_pids()`; nếu rỗng trả `None`, ngược lại chọn `victim` có tổng `allocated[pid].iter().sum::<u64>()` nhỏ nhất (hòa thì lấy `pid` nhỏ hơn), xóa `allocated` và `requested` của `victim` rồi trả về `Some(victim)`.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone)]
pub struct ResourceAllocationGraph {
    total_units: Vec<u64>,
    allocated: BTreeMap<u32, Vec<u64>>,
    requested: BTreeMap<u32, Vec<u64>>,
}

impl ResourceAllocationGraph {
    pub fn new(total_units: Vec<u64>) -> Result<Self, OsError> {
        if total_units.is_empty() || total_units.contains(&0) {
            return Err(OsError::InvalidConfig(
                "mỗi loại tài nguyên phải có ít nhất 1 thể hiện",
            ));
        }
        Ok(Self {
            total_units,
            allocated: BTreeMap::new(),
            requested: BTreeMap::new(),
        })
    }

    fn available_units(&self) -> Vec<u64> {
        let mut avail = self.total_units.clone();
        for alloc in self.allocated.values() {
            for (a, &used) in avail.iter_mut().zip(alloc) {
                *a = a.saturating_sub(used);
            }
        }
        avail
    }

    pub fn allocate(&mut self, pid: u32, resource: usize, units: u64) -> Result<(), OsError> {
        if resource >= self.total_units.len() {
            return Err(OsError::InvalidConfig("chỉ số loại tài nguyên không hợp lệ"));
        }
        let avail = self.available_units();
        if units > avail[resource] {
            return Err(OsError::UnsafeState {
                reason: "không đủ thể hiện tài nguyên khả dụng để cấp phát",
            });
        }
        let m = self.total_units.len();
        let entry = self.allocated.entry(pid).or_insert_with(|| vec![0; m]);
        entry[resource] += units;
        Ok(())
    }

    pub fn request(&mut self, pid: u32, resource: usize, units: u64) -> Result<(), OsError> {
        if resource >= self.total_units.len() || units > self.total_units[resource] {
            return Err(OsError::InvalidConfig("yêu cầu tài nguyên vượt giới hạn hệ thống"));
        }
        let m = self.total_units.len();
        let entry = self.requested.entry(pid).or_insert_with(|| vec![0; m]);
        entry[resource] += units;
        Ok(())
    }

    /// Phát hiện chính xác tập PID thực sự mắc bế tắc trên tài nguyên đa thể hiện.
    pub fn detect_deadlocked_pids(&self) -> Vec<u32> {
        let m = self.total_units.len();
        let mut work = self.available_units();
        let mut pids: BTreeSet<u32> = self.allocated.keys().copied().collect();
        pids.extend(self.requested.keys().copied());
        let pid_list: Vec<u32> = pids.into_iter().collect();
        let zero = vec![0u64; m];

        let mut finished = vec![false; pid_list.len()];
        // Tiến trình không có yêu cầu pending nào coi như hoàn tất và trả tài nguyên ngay.
        for (idx, &pid) in pid_list.iter().enumerate() {
            let req = self.requested.get(&pid).unwrap_or(&zero);
            if req.iter().all(|&u| u == 0) {
                finished[idx] = true;
                let alloc = self.allocated.get(&pid).unwrap_or(&zero);
                for (w, &u) in work.iter_mut().zip(alloc) {
                    *w += u;
                }
            }
        }

        loop {
            let mut progressed = false;
            for (idx, &pid) in pid_list.iter().enumerate() {
                if finished[idx] {
                    continue;
                }
                let req = self.requested.get(&pid).unwrap_or(&zero);
                if req.iter().zip(&work).all(|(&r, &w)| r <= w) {
                    finished[idx] = true;
                    let alloc = self.allocated.get(&pid).unwrap_or(&zero);
                    for (w, &u) in work.iter_mut().zip(alloc) {
                        *w += u;
                    }
                    progressed = true;
                }
            }
            if !progressed {
                break;
            }
        }

        pid_list
            .into_iter()
            .enumerate()
            .filter_map(|(idx, pid)| if !finished[idx] { Some(pid) } else { None })
            .collect()
    }

    /// Thu hồi nạn nhân nắm giữ tổng ít tài nguyên nhất để phá vỡ bế tắc.
    pub fn recover_min_victim(&mut self) -> Option<u32> {
        let deadlocked = self.detect_deadlocked_pids();
        if deadlocked.is_empty() {
            return None;
        }
        let victim = deadlocked
            .into_iter()
            .min_by_key(|&pid| {
                let held: u64 = self
                    .allocated
                    .get(&pid)
                    .map(|v| v.iter().sum())
                    .unwrap_or(0);
                (held, pid)
            })
            .expect("deadlocked không rỗng");
        self.allocated.remove(&victim);
        self.requested.remove(&victim);
        Some(victim)
    }
}

#[test]
fn exercise_3_multi_instance_rag_distinguishes_false_cycle_and_recovers() {
    // Tình huống A: Có chu trình P1 <-> P2 trên tài nguyên R0 có 2 thể hiện,
    // nhưng P3 giữ 1 thể hiện R0 và không xin gì thêm => P3 thoát ra sẽ cứu P1, P2!
    let mut safe_rag = ResourceAllocationGraph::new(vec![2, 1]).unwrap();
    safe_rag.allocate(1, 0, 1).unwrap();
    safe_rag.allocate(2, 1, 1).unwrap();
    safe_rag.allocate(3, 0, 1).unwrap();
    safe_rag.request(1, 1, 1).unwrap();
    safe_rag.request(2, 0, 1).unwrap();
    assert!(safe_rag.detect_deadlocked_pids().is_empty());

    // Tình huống B: Bế tắc thực sự khi cả R0 và R1 đều hết chỗ khả dụng và 3 tiến trình kẹt vòng.
    let mut stuck = ResourceAllocationGraph::new(vec![1, 2]).unwrap();
    stuck.allocate(1, 0, 1).unwrap();
    stuck.allocate(2, 1, 1).unwrap();
    stuck.allocate(3, 1, 1).unwrap();
    stuck.request(1, 1, 1).unwrap();
    stuck.request(2, 0, 1).unwrap();
    stuck.request(3, 0, 1).unwrap();
    assert_eq!(stuck.detect_deadlocked_pids(), vec![1, 2, 3]);

    // Thu hồi nạn nhân đầu tiên (P1, P2, P3 đều giữ 1 -> chọn PID nhỏ nhất = 1)
    assert_eq!(stuck.recover_min_victim(), Some(1));
    assert!(stuck.detect_deadlocked_pids().is_empty());
}

fn main() -> Result<(), OsError> {
    let mut rag = ResourceAllocationGraph::new(vec![1, 1])?;
    rag.allocate(1, 0, 1)?;
    rag.allocate(2, 1, 1)?;
    rag.request(1, 1, 1)?;
    rag.request(2, 0, 1)?;
    assert_eq!(rag.detect_deadlocked_pids(), vec![1, 2]);
    let victim = rag.recover_min_victim();
    assert_eq!(victim, Some(1));
    assert!(rag.detect_deadlocked_pids().is_empty());
    println!("Bài tập 3 hoàn tất: khôi phục bế tắc đa thể hiện bằng thu hồi PID {:?}", victim);
    Ok(())
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Remzi H. Arpaci-Dusseau & Andrea C. Arpaci-Dusseau — *Operating Systems: Three Easy Pieces (OSTEP)*: Lập lịch CPU, Paging (Bélády's Anomaly) & Deadlocks.
2. James F. Kurose & Keith W. Ross — *Computer Networking: A Top-Down Approach*, 8th ed. (Pearson, 2021).
3. IETF Standards — *RFC 9293 (TCP)*, *RFC 5681 (TCP Congestion Control — AIMD)*, *RFC 4632 (CIDR)* & *RFC 1035 (DNS)*.
