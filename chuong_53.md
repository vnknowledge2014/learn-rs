# Chương 53: Nền tảng hệ phân tán, Định lý CAP & Thuật toán đồng thuận Raft (Distributed Consensus, CAP Theorem & Raft Protocol)

> **Phạm vi thực thi (Clean-Room vs Production):** Crate chính `code/ch53` triển khai đồng hồ Lamport/Vector, quorum CAP và động cơ đồng thuận Raft (bầu cử, log matching, Hình 8, `ReadIndex`) **thuần `std`** trên mạng mô phỏng tất định có thể tiêm phân vùng (*fault injection*) để chứng minh bất biến; cụm thực tế ghép nối với I/O mạng `tokio` (xem companion `code/ch49_tokio_prod`).

## Giới thiệu & Mục tiêu học tập

Trong một tiến trình đơn lẻ chạy trên một máy tính cá nhân hay một máy chủ đơn, khái niệm *"sự thật của dữ liệu"* được phần cứng bảo trợ tự nhiên: mọi lõi CPU đều giao tiếp với cùng một bộ nhớ vật lý DRAM thông qua giao thức nhất quán bộ nhớ đệm MESI, và mọi lệnh ghi lên ổ đĩa cục bộ đều đi qua cùng một nhân hệ điều hành. Chỉ cần bảo vệ dữ liệu dùng chung bằng `Mutex`, hoặc tách biệt quyền sở hữu theo mô hình Actor ở [Chương 50](./chuong_50.md) và ghi nhật ký WAL tuần tự ở [Chương 34](./chuong_34.md), bạn có thể khẳng định dứt khoát giá trị hiện tại của một biến là bao nhiêu. Nhưng ngay khi hệ thống vượt qua ranh giới một máy để mở rộng thành cụm ba, năm hoặc bảy nút đặt rải rác qua nhiều giá đỡ máy chủ (*rack*) và vùng khả dụng (*availability zone*), toàn bộ các giả định êm đềm đó lập tức sụp đổ. Tín hiệu truyền qua cáp quang chịu độ trễ vật lý hàng mili-giây, bộ chuyển mạch mạng có thể rớt hoặc nhân bản gói tin tùy ý, tiến trình có thể đóng băng đột ngột nhiều giây vì thu gom rác hoặc quá tải bộ nhớ, và đồng hồ thạch anh trên các bo mạch chủ luôn trôi lệch nhau từng phần triệu giây.

Trong sản xuất thực tế, ba thảm họa hệ phân tán kinh điển dưới đây phơi bày cái giá đắt đỏ khi kỹ sư coi nhẹ ranh giới của đồng thuận phân tán:

1. **Thảm họa Não đôi (*Split-Brain Corruption*) khi Đứt gãy Mạng Đối xứng**: Một cụm lưu trữ gồm hai hoặc bốn máy chủ không cấu hình chặt chẽ ngưỡng quá bán (*quorum*) bị đứt kết nối giữa hai trung tâm dữ liệu. Cả hai phía đều kết luận phía bên kia đã chết và tự phong mình làm nút chính (*Primary/Leader*). Trong suốt mười lăm phút cáp quang bị cắt, hai nửa cụm cùng chấp nhận lệnh ghi trái ngược nhau lên cùng một khóa tài khoản ngân hàng hoặc cấu hình định tuyến Kubernetes. Khi kết nối được nối lại, không tồn tại bất kỳ cách tự động nào hợp nhất hai lịch sử mâu thuẫn mà không làm mất giao dịch đã xác nhận cho khách hàng.
2. **Đọc Dữ liệu Cũ từ Leader Bị Cô lập (*Stale Read from Deposed Leader*) & Bão Bầu cử (*Election Livelock*)**: Một cụm `etcd` hoặc hệ điều phối dịch vụ năm nút đang chạy ổn định thì nút Leader hiện tại bị treo bộ đệm mạng khiến nó mất kết nối tới bốn nút còn lại. Bốn nút khỏe mạnh nhanh chóng bầu ra một Leader mới ở nhiệm kỳ cao hơn và cập nhật khóa cấu hình phân quyền mới. Tuy nhiên, Leader cũ ở nhánh thiểu số vẫn giữ nguyên vai trò Leader trong bộ nhớ của nó vì chưa từng nhận được thông điệp nào từ nhiệm kỳ mới! Nếu một dịch vụ khách gọi `GET` vào Leader cũ đó và Leader cũ đọc thẳng từ bảng băm cục bộ mà không xác minh lại quyền lực bằng vòng nhịp tim `ReadIndex`, khách hàng sẽ đọc phải dữ liệu lỗi thời đã bị ghi đè — phá vỡ tính nhất quán tuyến tính (*linearizability*). Ngược lại, nếu các nút dùng cùng một thời gian chờ cố định khi bầu cử, mọi ứng viên cùng hết hạn chờ một lúc, tự bầu cho bản thân và chia phiếu liên tục qua hàng chục nhiệm kỳ mà không bao giờ chọn được người điều hành.
3. **Lỗi "Hình 8" (*Figure 8 Safety Bug*) & Cắt Nhật ký Mù Quáng (*Blind Log Truncation*)**: Nhiều kỹ sư cài đặt Raft dựa theo mô tả bề mặt thường vướng hai lỗi tinh vi phá hủy tính bất biến của sổ cái. Lỗi thứ nhất là cho phép Leader mới đếm số bản sao của một bản ghi cũ thuộc nhiệm kỳ trước rồi đánh dấu cam kết ngay khi thấy quá bán: trong đúng tình huống được minh họa tại Hình 8 của bài báo Raft gốc, bản ghi "tưởng như đã cam kết" đó vẫn có thể bị một Leader tương lai ở nhiệm kỳ cao hơn ghi đè mất! Lỗi thứ hai là khi Follower nhận một gói `AppendEntries` có chứa mảng nhật ký mới, lập trình viên gọi thẳng `log.truncate(prev_index)` một cách mù quáng trước khi kiểm tra xung đột: chỉ cần một gói tin cũ từ Leader đến trễ qua mạng không theo thứ tự, lệnh cắt mù quáng đó sẽ xóa sạch những bản ghi mới hơn thậm chí đã được cam kết trên Follower đó.

Tiếp nối nền tảng nhật ký ghi trước WAL tại [Chương 34](./chuong_34.md), kiểm soát đồng thời MVCC ở [Chương 35](./chuong_35.md), kiến trúc vi dịch vụ tại [Chương 48](./chuong_48.md), vòng lặp sự kiện bất đồng bộ tại [Chương 49](./chuong_49.md), mô hình Actor truyền thông điệp qua kênh tại [Chương 50](./chuong_50.md), giao thức gRPC ở [Chương 51](./chuong_51.md) và tầng bộ đệm Redis cùng hàng đợi thông điệp ở [Chương 52](./chuong_52.md), chương này tháo rời tận gốc toán học lẫn kỹ nghệ của **Đồng thuận phân tán (Consensus)**, **Định lý CAP/PACELC** và **Thuật toán Raft**. Các nguyên lý này kết nối thẳng tới đại dự án Động cơ Xử lý Đơn hàng ở [Chương 54](./chuong_54.md), kỹ thuật mở rộng ngang tại [Chương 59](./chuong_59.md), tầng mạng TCP/IP tại [Chương 65](./chuong_65.md) và đồng thuận chịu lỗi Byzantine trong mạng ngang hàng ở [Chương 71](./chuong_71.md). Toàn bộ thuật ngữ Việt–Anh trong chương được thống nhất theo [Bảng thuật ngữ](./GLOSSARY.md).

Mục tiêu học tập của chương này:
- Phân tích vật lý mạng không tin cậy, lệch đồng hồ vật lý và giới hạn bất khả thi FLP.
- Chứng minh định lý CAP, mô hình PACELC và đánh đổi giữa nhất quán với độ trễ.
- Thiết kế bầu cử Raft bằng quy tắc quá bán, hạn chế nhật ký và chống đếm trùng phiếu.
- Triển khai sao chép nhật ký, quay lui nhanh, quy tắc Hình 8 và đọc tuyến tính ReadIndex.
- Xây dựng cụm mô phỏng Raft chịu sự cố và máy trạng thái khóa–giá trị bằng Rust thuần std.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Để nắm bắt bản chất vật lý đằng sau Định lý CAP, mô hình PACELC và giao thức đồng thuận Raft trước khi đi vào các phép chứng minh bất biến, hãy quan sát hai kịch bản đối chiếu trực quan trong đời thực:

```text
┌──────────────────────────────────────────────────────────────────────────────────────────┐
│     HÌNH TƯỢNG HÓA: CHI NHÁNH NGÂN HÀNG TRÊN ĐẢO (CAP) VS HỘI ĐỒNG SỔ CÁI 5 NGƯỜI (RAFT) │
├──────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                          │
│ [1] ĐỊNH LÝ CAP & PACELC: BÃO CẮT ĐỨT CÁP QUANG RA ĐẢO PHÚ QUỐC (NETWORK PARTITION)      │
│ ┌──────────────────────────────────────────────────────────────────────────────────────┐ │
│ │ • Ngày nắng (Không đứt cáp - E/L vs E/C):                                            │ │
│ │     - Giao dịch viên gọi điện về Hà Nội xin xác nhận số dư -> Chắc chắn đúng (EC),   │ │
│ │       nhưng khách phải chờ lâu hơn một cuộc gọi liên tỉnh (Latency cao).             │ │
│ │     - Giao dịch viên ghi sổ tay tại quầy rồi báo về Hà Nội sau -> Phản hồi tức thì   │ │
│ │       (EL), nhưng có rủi ro số dư trên đảo lệch tạm thời với đất liền.               │ │
│ │ • Ngày bão (Cáp bị đứt hoàn toàn - Partition P):                                     │ │
│ │     - CHỌN CP (Nhất quán): Đảo treo biển "Ngừng giao dịch rút tiền" vì không gọi     │ │
│ │       được đất liền. Tiền được bảo vệ tuyệt đối, nhưng mất tính sẵn sàng (A).        │ │
│ │     - CHỌN AP (Sẵn sàng): Đảo vẫn cho rút tiền bình thường (A = 100%). Khi hết bão,  │ │
│ │       hai bên đối chiếu phát hiện tài khoản bị rút trùng hai nơi -> Phải hòa giải!   │ │
│ └──────────────────────────────────────────────────────────────────────────────────────┘ │
│                                                                                          │
│ [2] ĐỒNG THUẬN RAFT: HỘI ĐỒNG 5 THƯ KÝ GIỮ SỔ CÁI ĐÁNH SỐ NHIỆM KỲ (QUORUM = 3/5)        │
│ ┌──────────────────────────────────────────────────────────────────────────────────────┐ │
│ │ Năm thư ký giữ 5 cuốn sổ giống hệt nhau: An, Bình, Cường, Dũng, Em.                  │ │
│ │  1. Nhiệm kỳ (Term): Mọi lá thư đều đóng dấu số nhiệm kỳ hiện hành. Ai thấy dấu      │ │
│ │     nhiệm kỳ cao hơn lập tức phục tùng theo lịch sử mới, không bao giờ cãi lại!      │ │
│ │  2. Bầu Trưởng đoàn (Quorum = 3/5): Nếu An mất tích, Bình ứng cử nhưng phải đủ ít    │ │
│ │     nhất 3/5 chữ ký — VÀ mọi người CHỈ bầu cho ứng viên có cuốn sổ mới ít nhất       │ │
│ │     bằng cuốn sổ của mình! (Chặn kẻ thiếu trang sổ lên làm Trưởng đoàn).             │ │
│ │  3. Cấm Trưởng đoàn cũ đọc trộm sổ (ReadIndex): An đi lạc sang ngọn đồi không sóng,  │ │
│ │     Bình đã lên làm Trưởng đoàn ở dưới thung lũng. Khách hỏi An số dư: An bắt buộc   │ │
│ │     phải gọi bộ đàm xác nhận vẫn còn đủ 3/5 người nghe lệnh mình mới dám trả lời!    │ │
│ └──────────────────────────────────────────────────────────────────────────────────────┘ │
└──────────────────────────────────────────────────────────────────────────────────────────┘
```

1. **Chi nhánh ngân hàng trên hòn đảo bị bão cô lập (Định lý CAP & PACELC)**: Giả sử khách hàng có đúng mười triệu đồng trong tài khoản gửi tại hội sở Hà Nội, và cả chi nhánh Phú Quốc lẫn Hà Nội đều có quyền tiếp nhận giao dịch. Khi một cơn bão giật đứt tuyến cáp quang biển (**Phân tách mạng — Partition `P`**), chi nhánh Phú Quốc không thể hỏi hội sở xem ở đất liền khách đã rút tiền hay chưa. Nếu ngân hàng đặt **Tính Nhất quán (`C`)** lên trên hết (**hệ CP**), chi nhánh Phú Quốc bắt buộc phải từ chối mọi yêu cầu rút tiền vì chỉ giữ một nửa thông tin — bảo toàn nguyên vẹn số dư không bao giờ âm nhưng hy sinh tính sẵn sàng. Ngược lại, nếu ngân hàng đặt **Tính Sẵn sàng (`A`)** lên trên hết (**hệ AP**), chi nhánh Phú Quốc vẫn tiếp nhận giao dịch bình thường để không làm gián đoạn khách hàng, chấp nhận hai cuốn sổ ở đảo và đất liền phân kỳ tạm thời và phải có cơ chế phát hiện, hòa giải xung đột sau khi cáp nối lại. Quan trọng không kém, ngay cả khi trời quang mây tạnh không hề đứt cáp (**chữ E — *Else* trong mô hình PACELC**), hệ thống vẫn phải đánh đổi giữa **Độ trễ (`L`)** và **Tính Nhất quán (`C`)**: chờ đa số máy chủ xác nhận trước khi trả lời thì an toàn nhưng chậm hơn, còn ghi cục bộ rồi trả lời ngay thì cực nhanh nhưng dễ đọc nhầm dữ liệu cũ.
2. **Hội đồng năm thư ký giữ sổ cái chung theo Nhiệm kỳ (Giao thức Raft)**: Thay vì để năm người cùng viết tự do lên năm cuốn sổ rời rạc rồi cãi nhau khi đối chiếu, Raft buộc hội đồng phải chọn **duy nhất một Trưởng đoàn (`Leader`) trong mỗi Nhiệm kỳ (`Term`)**. Để ngăn một thư ký vừa đi vắng suốt ba tuần (cuốn sổ bị thiếu mười trang) bỗng nhiên tỉnh dậy giật quyền lãnh đạo rồi xóa mất giao dịch của mọi người, hội đồng đặt hai chốt khóa bằng thép: (a) mỗi quyết định bầu cử hay đóng dấu hoàn tất (*commit*) phải có ít nhất quá bán thành viên cả hội đồng đồng ý (`3/5` người), và (b) mọi thành viên từ chối bỏ phiếu cho bất kỳ ứng viên nào có cuốn sổ cũ hơn cuốn sổ của chính mình (**Hạn chế bầu cử**). Nhờ giao thoa tập hợp giữa đa số xác nhận trang sổ và đa số bầu lãnh đạo, bất kỳ Trưởng đoàn mới nào đắc cử chắc chắn đang nắm trong tay mọi trang sổ đã đóng dấu hợp lệ!

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Vật lý Mạng Không tin cậy, Đồng hồ Logic & Giới hạn Bất khả thi FLP

Mọi sai lầm thiết kế hệ phân tán đều khởi nguồn từ một trong các **"Ngộ nhận về Điện toán Phân tán" (*Fallacies of Distributed Computing*)**: mạng luôn đáng tin cậy, độ trễ bằng không, băng thông vô hạn, và đồng hồ các máy chủ chạy khớp nhau. Dưới góc độ vật lý phần cứng và hệ điều hành, ba hiện tượng sau diễn ra hàng ngày trên các cụm máy chủ thật:

1. **Mạng Bất đồng bộ, Mất gói, Nhân bản & Chia cắt Bất đối xứng**: Ở tầng vận chuyển mạng ([Chương 65](./chuong_65.md)), các bộ định tuyến (*router*) có quyền đánh rơi gói tin khi tràn bộ đệm hàng đợi, định tuyến lại làm gói sau đến trước gói trước, hoặc truyền lặp cùng một khung gói tin hai lần khi lớp liên kết thử phát lại. Tệ hơn, đứt gãy mạng hiếm khi cắt đôi sạch sẽ cả hai chiều; thường xuyên xảy ra **phân tách bất đối xứng (*asymmetric partition*)** nơi nút A vẫn gửi được gói tin tới nút B, nút B gửi được cho nút C, nhưng A và C không thể nhìn thấy nhau! Và ngay trên một máy khỏe mạnh, một cơn tạm dừng của bộ thu gom rác (*Stop-the-World GC*) trên JVM/Go hay một lần hoán đổi trang bộ nhớ ảo (*page swap* trong [Chương 64](./chuong_64.md)) có thể làm tiến trình đóng băng hoàn toàn `5–10` giây — dưới góc nhìn mạng, nút đang đóng băng không khác gì một nút đã sập nguồn, chỉ khác là sau `10` giây nó tỉnh dậy và tiếp tục gửi đi các gói tin mang dấu thời gian quá khứ.
2. **Vì sao Đồng hồ Vật lý (`SystemTime` / `NTP`) Không bao giờ Được dùng để Sắp thứ tự Giao dịch**: Một lập trình viên mới thường nghĩ: *"Chỉ cần gắn `SystemTime::now()` vào mỗi lệnh ghi rồi chọn bản có thời gian lớn nhất là giải quyết được xung đột!"* Đây là cái bẫy cực kỳ nguy hiểm. Các dao động tinh thể thạch anh trên bo mạch chủ máy chủ bị trôi lệch (*clock drift*) khoảng `10–50` phần triệu giây theo nhiệt độ phòng máy. Khi dịch vụ đồng bộ thời gian **NTP (*Network Time Protocol*)** điều chỉnh đồng hồ lùi ngược lại (*step backward*) để bù trôi, đồng hồ vật lý trên cùng một nút có thể **nhảy lùi về quá khứ**! Nếu máy A có đồng hồ chạy nhanh hơn máy B `80 ms`, giao dịch xảy ra sau ở máy B vẫn có nhãn thời gian nhỏ hơn giao dịch xảy ra trước ở máy A — dẫn tới chiến lược Last-Write-Wins dùng đồng hồ vật lý **lặng lẽ nuốt mất dữ liệu ghi mới hơn**! (Ngay cả Google Spanner với **TrueTime** phải trang bị đồng hồ nguyên tử và ăng-ten GPS trong từng trung tâm dữ liệu để kẹp sai số đồng hồ vào một khoảng chặn biết trước `[earliest, latest]`, rồi vẫn phải chờ hết khoảng bất định $\Delta t \approx 1\text{–}7\text{ ms}$ mới dám công bố giao dịch hoàn tất).
3. **Đồng hồ Logic Lamport & Đồng hồ Vector (*Lamport & Vector Clocks*)**: Khi không tin được thời gian vật lý, Leslie Lamport (1978) đã thay thế thời gian tuyệt đối bằng **quan hệ thứ tự nhân–quả (*Happened-Before*, ký hiệu $a \rightarrow b$)**:
   - **Đồng hồ Lamport (`LamportClock`)**: Mỗi nút giữ một bộ đếm nguyên tăng đơn điệu $L_i$. Khi có sự kiện cục bộ hoặc gửi tin nhắn, nút tăng $L_i \leftarrow L_i + 1$ và đính kèm $L_i$ vào thông điệp. Khi nhận thông điệp mang nhãn $t$, nút cập nhật $L_j \leftarrow \max(L_j, t) + 1$. Tính chất bảo toàn: nếu $a \rightarrow b$ thì chắc chắn $L(a) < L(b)$. Tuy nhiên chiều ngược lại **không đúng**: thấy $L(x) < L(y)$ không có nghĩa là $x$ gây ra $y$, vì hai sự kiện hoàn toàn độc lập ở hai nút không giao tiếp với nhau vẫn có thể có nhãn số khác nhau!
   - **Đồng hồ Vector (`VectorClock`)**: Để phân biệt rành mạch giữa **nhân–quả ($A \rightarrow B$)** và **xung đột đồng thời ($A \parallel B$)**, mỗi nút lưu một ánh xạ bộ đếm cho từng nút trong cụm (`BTreeMap<u64, u64>`). Khi nút $k$ ghi sự kiện mới, nó tăng phần tử tại khóa $k$; khi đồng bộ với bản sao khác, nó lấy cực đại từng thành phần (*element-wise max*). Cho hai vector $V_A$ và $V_B$:
     - $V_A = V_B$ khi mọi thành phần bằng nhau (`CausalOrder::Equal`).
     - $V_A < V_B$ (`Before`) nếu mọi thành phần $V_A[i] \le V_B[i]$ và tồn tại ít nhất một nút $j$ mà $V_A[j] < V_B[j]$.
     - Ngược lại, nếu tồn tại nút $i$ có $V_A[i] > V_B[i]$ đồng thời nút $j$ khác có $V_A[j] < V_B[j]$, hai phiên bản chắc chắn phát sinh độc lập trên hai nhánh mạng bị chia cắt (`CausalOrder::Concurrent`) — bắt buộc phải giữ lại làm hai anh em xung đột (*siblings*) để ứng dụng hoặc cấu trúc CRDT hợp nhất thay vì âm thầm ghi đè!
4. **Định lý Bất khả thi FLP (*FLP Impossibility Result*, Fischer–Lynch–Paterson 1985)**: Trước khi đi tới CAP và Raft, cần khắc ghi ranh giới toán học tối hậu của ngành phân tán: *"Trong một mô hình mạng bất đồng bộ hoàn toàn (nơi thông điệp có thể bị trì hoãn lâu tùy ý nhưng không mất hẳn), nếu chỉ cần có khả năng **một** nút bị sập âm thầm không thể phân biệt với một nút chạy chậm, thì **không một thuật toán đồng thuận tất định nào** có thể đồng thời bảo đảm cả hai tính chất: **Tính An toàn (Safety — không bao giờ quyết định sai hoặc hai giá trị khác nhau)** và **Tính Sống (Liveness — mọi nút khỏe mạnh cuối cùng đều quyết định xong trong thời gian hữu hạn)**."*
   - Hệ quả thực tiễn cực kỳ quan trọng lên kiến trúc Raft: vì không thể đánh bại FLP trong môi trường bất đồng bộ tuyệt đối, mọi thuật toán đồng thuận sản xuất (Paxos, Raft, Zab) đều **ưu tiên tuyệt đối Tính An toàn (`Safety`) trong mọi điều kiện mạng hỗn loạn**, và **tách rời Tính Sống (`Liveness`) sang giả định *Đồng bộ từng phần (Partial Synchrony)* kết hợp yếu tố bất định (thời gian chờ bầu cử ngẫu nhiên hoặc lệch pha)**! Nói cách khác: dù mạng có bị kẻ xấu làm chậm hay chia cắt hỗn loạn đến đâu, Raft **không bao giờ** cam kết sai hai giá trị mâu thuẫn; khi mạng đủ ổn định trong một cửa sổ ngắn vượt quá *election timeout*, hệ thống chắc chắn bầu được Leader và tiếp tục tiến lên.

---

### 2. Định lý CAP (Gilbert & Lynch), Mô hình PACELC & Toán học Giao nhau Quorum

Năm 2000, Eric Brewer nêu ra phỏng đoán CAP, và năm 2002, Seth Gilbert cùng Nancy Lynch đã chứng minh chặt chẽ thành **Định lý CAP**: một kho dữ liệu phân tán chỉ có thể bảo đảm tối đa hai trong ba thuộc tính sau đây khi hệ thống đối diện với sự cố mạng:

1. **Tính Nhất quán (*Consistency — `C`*, chính xác là *Linearizability / Atomic Consistency*)**: Cần phân biệt dứt khoát khái niệm `C` trong CAP với chữ `C` trong ACID ở [Chương 35](./chuong_35.md) (*Consistency* trong ACID là bảo toàn ràng buộc toàn vẹn nghiệp vụ như khóa ngoại hay tổng tiền bảo toàn). Trong Định lý CAP, `C` có nghĩa là **Nhất quán tuyến tính**: mọi thao tác đọc ghi trên toàn bộ các nút phải hành xử như thể chỉ có **duy nhất một bản sao dữ liệu duy nhất**, và ngay tại thời điểm một thao tác ghi trả về thành công cho khách hàng theo thời gian thực, mọi thao tác đọc bắt đầu ngay sau mốc thời gian đó (dù gửi tới bất kỳ nút nào trong cụm) **bắt buộc** phải nhìn thấy giá trị mới đó hoặc giá trị mới hơn nữa — tuyệt đối không được phép trả về dữ liệu cũ!
2. **Tính Sẵn sàng (*Availability — `A`*)**: Mọi yêu cầu gửi tới một nút **không bị sập** trong cụm đều phải nhận được phản hồi thành công (không trả lỗi dịch vụ tạm ngưng, không timeout vô hạn) trong một khoảng thời gian hữu hạn — **chú ý**: Định lý CAP không đòi hỏi giá trị trả về của hệ `AP` phải mới nhất, miễn là nút còn sống chịu trả lời! (Khái niệm `Availability` của CAP khắt khe hơn khái niệm SLA $99{,}99\%$ thông thường: nếu có `100` nút và `99` nút vẫn phục vụ bình thường nhưng `1` nút bị cô lập từ chối phục vụ để giữ an toàn dữ liệu, hệ thống đó **đã vi phạm chữ `A` của CAP**!).
3. **Tính Chịu đựng Phân rã Mạng (*Partition Tolerance — `P`*)**: Hệ thống tiếp tục vận hành đúng cam kết bất chấp số lượng gói tin bị mạng làm rơi hoặc trì hoãn tùy ý giữa các phân nhóm nút.

Vì hệ thống vật lý đặt qua mạng không bao giờ triệt tiêu được `P` (dây cáp có thể đứt, card mạng có thể treo, chuyển mạch có thể mất gói), không tồn tại hệ thống phân tán thực thụ nào gọi là `"CA"` khi mạng bị chia cắt. Khi `P` xảy ra, kiến trúc sư chỉ có hai con đường duy nhất: **CP** hoặc **AP**.

Tuy nhiên, một câu hỏi thực tế nảy sinh: *Trong `99,99%` thời gian hệ thống chạy bình thường không có đứt gãy mạng, Định lý CAP không hề nói gì về hành vi của hệ thống!* Để lấp khoảng trống đó, năm 2012 Daniel Abadi đã đề xuất **Mô hình PACELC**:
> **Nếu có Phân tách mạng (`P`)**, hệ thống phải đánh đổi giữa **Tính Sẵn sàng (`A`)** và **Tính Nhất quán (`C`)**; **Nếu không (`E` — *Else*, mạng bình thường)**, hệ thống vẫn phải đánh đổi giữa **Độ trễ (`L` — *Latency*)** và **Tính Nhất quán (`C`)**!

```text
MA TRẬN ĐÁNH ĐỔI CAP & PACELC TRONG HỆ THỐNG THỰC TẾ (CÀI ĐẶT TRONG `cap::CapCluster`)
──────────────────────────────────────────────────────────────────────────────────────────
                 │ Mạng bình thường (Else - E)     │ Đứt gãy mạng {1,2} | {3,4,5} (P)
─────────────────┼─────────────────────────────────┼──────────────────────────────────────
PC / EC (Raft,   │ Đợi đa số ACK (latency = 20u):  │ Nhánh đa số {3,4,5}: phục vụ bình
etcd, TiKV,      │ Chấp nhận độ trễ RTT đồng bộ để │ thường; Nhánh thiểu số {1,2}:
CockroachDB)     │ bảo đảm đọc tuyến tính 100%.    │ TRẢ LỖI `PartitionUnavailable` (hy
                 │                                 │ sinh A tại nhánh cô lập để giữ C!).
─────────────────┼─────────────────────────────────┼──────────────────────────────────────
PA / EL          │ Ghi xong ở nút gần nhất là trả  │ CẢ HAI NHÁNH đều chấp nhận ghi mới!
(Cassandra mặc   │ OK ngay (latency = 1u): cực     │ (A = 100%), nhưng dữ liệu phân kỳ
định, Dynamo,    │ nhanh nhưng bản sao còn lại     │ thành 2 anh em xung đột đồng thời
Riak)            │ cập nhật bất đồng bộ phía sau.  │ (cần LWW hoặc Vector Clock / CRDT).
```

Vũ khí toán học đứng sau mọi hệ thống `CP` (và cấu hình quorum tùy chỉnh $R + W > N$ trong Cassandra/Dynamo) là **Định lý Giao nhau Quá bán (*Quorum Intersection*)**:
- Đặt $N$ là tổng số nút trong cụm, và $q = \lfloor N / 2 \rfloor + 1$ là kích thước một tập quá bán (*quorum*).
- Xét hai tập quá bán bất kỳ $Q_1$ và $Q_2$ (chẳng hạn tập nút nhận ghi dữ liệu mới và tập nút tham gia bầu cử hoặc xác nhận đọc tuyến tính). Theo nguyên lý chuồng bồ câu (*Pigeonhole Principle*), vì:
  $$\lvert Q_1 \rvert + \lvert Q_2 \rvert \ge 2 \left(\left\lfloor \frac{N}{2} \right\rfloor + 1\right) > N$$
  nên tập hợp giao $Q_1 \cap Q_2$ **luôn chứa ít nhất một nút chung** ($\lvert Q_1 \cap Q_2 \rvert \ge 1$)!
- Một hệ quả thiết kế trực tiếp từ công thức này giải thích tại sao các cụm Raft, etcd hay ZooKeeper trong thực tế **luôn chọn số nút lẻ (`3`, `5`, `7`) chứ không dùng số chẵn (`2`, `4`, `6`)**:
  - Cụm `N = 3` nút cần $q = 2$, chịu được $f = \lfloor (3 - 1)/2 \rfloor = 1$ nút chết.
  - Cụm `N = 4` nút cần $q = 3$, cũng **chỉ chịu được $f = \lfloor (4 - 1)/2 \rfloor = 1$ nút chết** (nếu `2` nút chết chỉ còn `2 < 3`, toàn cụm tê liệt!). Tệ hơn, khi mạng đứt đôi thành `2` nút và `2` nút, **cả hai nửa đều không đạt `3` phiếu nên hệ thống ngừng phục vụ 100%**, trong khi tốn thêm chi phí phần cứng và thêm một lượt sao chép mạng cho nút thứ tư mà không tăng thêm một chút khả năng chịu lỗi nào!

```text
SƠ ĐỒ THỰC THI `CapCluster` KHI MẠNG CHIA CẮT {1, 2} | {3, 4, 5} (N = 5, QUORUM = 3)
──────────────────────────────────────────────────────────────────────────────────────────
  Client ──write(key="bal", val="999")──► [Node 1] (Nhánh thiểu số: chỉ thấy {1, 2})
    • Nếu mode == CpLinearizable: reachable = 2 < 3
      └─► TỪ CHỐI NGAY: Err(PartitionUnavailable { reachable: 2, required: 3 })
          => Bất biến Linearizability ĐƯỢC BẢO TOÀN! Nhánh {3,4,5} vẫn ghi "200" bình thường.
    • Nếu mode == ApEventual:
      ├─► Node 1 ghi cục bộ ("milk", vc={1:2}), trả Ok(latency=1u) -> Sẵn sàng 100%!
      ├─► Node 3 ở nhánh kia ghi ("bread", vc={1:1, 3:1}), trả Ok(latency=1u)
      └─► Khi heal(): `vc_a.compare(&vc_b)` == `CausalOrder::Concurrent`!
          Cảnh báo xung đột 2 anh em; `reconcile_lww` chọn theo (lamport_ts, writer_id).
```

---

### 3. Giải phẫu Raft — Ba Vai trò, Nhiệm kỳ, Bầu cử Quá bán & Hạn chế Nhật ký

Trước năm 2014, **Paxos** (Leslie Lamport) là chuẩn mực đồng thuận duy nhất được giảng dạy rộng rãi, nhưng bản đặc tả gốc (*Single-Decree Paxos*) tách rời khỏi bản mở rộng thực chiến (*Multi-Paxos*) vốn thiếu các chi tiết chuẩn hóa về thay đổi cấu hình thành viên và bầu chọn lãnh đạo ổn định. Các kỹ sư xây dựng Chubby hay Spanner phải tự vá vô số khoảng trống dẫn đến những bản triển khai khó kiểm chứng. Diego Ongaro và John Ousterhout (Stanford, 2014) thiết kế **Raft** với mục tiêu kỹ thuật ngang hàng tính đúng đắn là **Tính dễ hiểu (*Understandability*)**: tách bài toán đồng thuận thành ba bài toán con ít phụ thuộc nhau nhất có thể — **(1) Bầu chọn Leader**, **(2) Sao chép Nhật ký**, và **(3) Bảo đảm An toàn**, đồng thời dùng cấu trúc Leader độc tôn mạnh (*Strong Leader*) nơi dữ liệu chỉ chảy một chiều từ Leader sang Follower.

#### A. Ranh giới Trạng thái Bền vững vs Trạng thái Khả biến (Hình 2, Bài báo Raft)

Một trong những sai lầm nghiêm trọng nhất khi lập trình Raft từ đầu là nhầm lẫn giữa các trường dữ liệu bắt buộc phải ghi xuống đĩa (`fsync`) trước khi trả lời bất kỳ gói tin RPC nào với các trường nằm thuần trên RAM:

| Phân nhóm | Trường dữ liệu trên `RaftNode` | Ý nghĩa & Lý do sống còn |
|---|---|---|
| **Bền vững (Disk / `PersistentState`)** | `current_term: u64` | Nhiệm kỳ mới nhất nút từng nhìn thấy (tăng đơn điệu $0, 1, 2\dots$). Đóng vai trò **đồng hồ logic phân vùng (*fencing epoch*)** phát hiện Leader cũ lỗi thời. |
| **Bền vững (Disk / `PersistentState`)** | `voted_for: Option<u64>` | Mã nút nhận phiếu bầu trong `current_term`. **BẮT BUỘC lưu bền vững trước khi gửi `RequestVoteReply`!** Nếu quên lưu xuống đĩa, nút có thể bầu cho A, sập nguồn, khởi động lại quên mất mình đã bầu rồi bầu tiếp cho B trong **cùng một nhiệm kỳ** — trực tiếp tạo ra hai Leader trong một Term (*Split-Brain*)! |
| **Bền vững (Disk / `PersistentState`)** | `log: Vec<LogEntry>` | Sổ cái các lệnh `(term, index, command)` (chỉ số logic đánh từ `1`, quy ước `index = 0` có `term = 0`). |
| **Khả biến mọi nút (RAM)** | `commit_index: u64`, `last_applied: u64` | Chỉ số cao nhất đã biết được cam kết và chỉ số cao nhất đã nạp vào máy trạng thái `KvStateMachine`. Khi khởi động lại sau sự cố, hai chỉ số này bắt đầu lại từ `0` và tự động tăng lại khi nhận nhịp tim từ Leader và chạy lại nhật ký vào `KvStateMachine`. |
| **Khả biến riêng Leader (RAM)** | `next_index`, `match_index`, `votes_received`, `read_acks` | Chỉ tồn tại khi giữ vai trò Leader/Candidate; bị xóa sạch và khởi tạo lại mỗi lần nhậm chức mới (`next_index = last_log_index + 1`, `match_index = 0`). |

#### B. Vòng đời Ba Vai trò, Nhiệm kỳ & Chống Lặp Phiếu Bầu

```text
MÁY TRẠNG THÁI CHUYỂN VAI TRÒ TRONG `raft::RaftNode` (AQUASCOPE & QUYỀN CHUYỂN TRẠNG THÁI)
──────────────────────────────────────────────────────────────────────────────────────────
                     [Hết election_timeout & không thấy Leader]
  ┌─────────────────────────┐          (term += 1)          ┌───────────────────────────┐
  │        FOLLOWER         │ ────────────────────────────► │         CANDIDATE         │
  │ role = Follower         │                               │ role = Candidate          │
  │ Chỉ nghe & trả lời RPC  │ ◄──────────────────────────── │ voted_for = Some(self)    │
  └─────────────────────────┘   Thấy term > current_term    │ votes_received = {self}   │
               ▲                HOẶC thấy AppendEntries từ  └───────────────────────────┘
               │                Leader hợp lệ ở term >= cur               │
               │                                                          │ Đủ votes_received.len()
               │      Phát hiện RPC / Reply mang                          │ >= quorum(total_nodes)
               │      `resp.term > self.current_term`                     ▼
               │                                            ┌───────────────────────────┐
               └─────────────────────────────────────────── │          LEADER           │
                                                            │ role = Leader             │
                                                            │ Đẩy NOOP vào log ở term   │
                                                            │ hiện tại, phát Heartbeat  │
                                                            └───────────────────────────┘
```

Ba quy tắc cốt lõi bảo vệ **Tính An toàn Bầu cử (*Election Safety — tối đa 1 Leader trong mỗi Term*)**:

1. **Mỗi nút chỉ bầu tối đa một phiếu trong một Term (`voted_for`)**: Khi `step_request_vote` nhận yêu cầu ở `req.term == self.current_term`, nút chỉ chấp nhận khi `self.voted_for.is_none() || self.voted_for == Some(req.candidate_id)` (tính lũy đẳng cho phép trả lời lại cùng một ứng viên nếu gói trả lời bị rớt trên mạng, nhưng kiên quyết từ chối mọi ứng viên thứ hai!). Kết hợp với tính chất giao nhau của hai tập quá bán ($\lvert Q_1 \rvert + \lvert Q_2 \rvert > N$), **không thể tồn tại hai Leader cùng đắc cử trong một nhiệm kỳ**.
2. **Chống lỗi Đếm trùng Phiếu trên Mạng không tin cậy (`HashSet<u64>`)**: Một lỗi lập trình phổ biến (từng tồn tại ở nhiều bản cài đặt sơ khai) là lưu `votes_received: usize` thay vì `HashSet<u64>`. Nếu cụm có `5` nút (cần `3` phiếu), Node 1 tự bầu `1` phiếu rồi nhận được **cùng một gói `RequestVoteReply` từ Node 2 bị mạng nhân bản gửi đến hai lần**, bộ đếm số nguyên thô sẽ cộng thành `1 + 1 + 1 = 3` và Node 1 tự phong làm Leader dù thực tế mới chỉ có **2/5** nút bầu cho nó! Lưu `votes_received: HashSet<u64>` trong `code/ch53/src/main.rs` triệt tiêu hoàn toàn lỗ hổng này.
3. **Phá thế Chia phiếu (*Split-Vote*) bằng Thời gian chờ Lệch pha (*Staggered / Randomized Election Timeouts*)**: Nếu `3` nút cùng hết hạn `election_timeout` tại đúng một nhịp `tick = 6`, cả `3` cùng tăng lên Term 1, tự bầu cho chính mình rồi từ chối bầu cho hai nút kia -> không ai đạt `2/3` phiếu! Để thoát bế tắc (*livelock*), bài báo Raft dùng thời gian chờ ngẫu nhiên trong dải `[150 ms, 300 ms]`. Trong bộ mô phỏng tất định của chúng ta, hàm `deterministic_timeout(node_id, term)` dùng phép trộn bit `splitmix64` theo `(node_id, term)` sinh ra khoảng chờ lệch nhau giữa các nút (`6..=12` ticks) vừa tránh kẹt chia phiếu vừa tái lập được `100%` trong kiểm thử không dùng `rand` hay `sleep`!

#### C. Hạn chế Bầu cử (*Election Restriction*, §5.4.1)

Vì dữ liệu trong Raft chỉ chảy từ Leader xuống Follower, bất kỳ Leader nào thắng cử **bắt buộc phải đã sở hữu sẵn toàn bộ các bản ghi đã từng được cam kết ở các nhiệm kỳ trước** (*Leader Completeness*). Để bảo đảm điều này mà không cần truyền lại toàn bộ lịch sử nhật ký khi đi xin phiếu, mỗi ứng viên gửi kèm cặp `(last_log_term, last_log_index)` trong gói `RequestVoteReq`. Cử tri chỉ bỏ phiếu khi nhật ký của ứng viên **mới ít nhất bằng** nhật ký của chính cử tri theo phép so sánh từ điển hai tầng (*lexicographical tuple comparison*):

```rust
let candidate_up_to_date =
    (req.last_log_term, req.last_log_index) >= (self.last_log_term(), self.last_log_index());
```

Tại sao phải so **`last_log_term` trước**, rồi mới so **`last_log_index`**? Giả sử nút A có nhật ký `[term 1, term 1, term 1]` (dài `3`, nhưng `last_log_term = 1` do bị cô lập từ sớm), còn nút B có nhật ký `[term 1, term 2]` (ngắn hơn, dài `2`, nhưng chứa bản ghi thuộc nhiệm kỳ mới hơn `term 2` vừa được đa số cam kết!). Nếu so độ dài trước, nút A cũ kỹ sẽ đắc cử và ghi đè mất bản ghi của `term 2`! So sánh `term` của bản ghi cuối trước bảo đảm mọi bản ghi đã cam kết trên đa số không bao giờ bị một ứng viên tụt hậu giành quyền.

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Một kỹ sư triển khai cụm Raft `5` nút (cần quá bán `3` phiếu) gặp hai tình huống lạ trong nhật ký vận hành:
1. Sau khi một bộ chuyển mạch mạng gặp lỗi phát lặp gói tin, Node 1 (đang là Candidate ở Term 2) bỗng tuyên bố trở thành Leader dù chỉ có đúng Node 1 và Node 2 trực tuyến trong cùng nhánh mạng bị cô lập (3 nút còn lại `{3, 4, 5}` đang ở phía bên kia đứt cáp). Kiểm tra mã nguồn thấy kỹ sư dùng `self.votes_received += 1` cho biến kiểu `usize` khi nhận `RequestVoteReply`. Hãy giải thích cơ chế khiến Split-Brain xảy ra.
2. Ở một bản vá khác, một lập trình viên muốn đơn giản hóa bước lưu đĩa bằng cách chỉ gọi `fsync` để lưu `log` xuống ổ đĩa, còn `current_term` và `voted_for` chỉ giữ trên RAM để tăng tốc bầu cử. Khi một nút trong cụm bị sập nguồn rồi khởi động lại trong cùng một Term, bất biến an toàn nào bị phá vỡ?

- **Phân tích**:
  1. **Lỗ hổng Đếm trùng Phiếu (`Duplicate Vote Amplification`)**: Ở trạng thái ban đầu, Node 1 tự bầu cho chính mình (`votes_received = 1`). Khi Node 2 gửi phản hồi `vote_granted = true` về cho Node 1, mạng làm nhân bản gói tin đó thành hai bản giống hệt nhau. Nếu Node 1 chỉ cộng thô `votes_received += 1` mà không ghi nhớ định danh `voter_id` trong một tập hợp (`HashSet<u64>`), hai gói tin giống nhau từ cùng một Node 2 đẩy bộ đếm lên `1 + 1 + 1 = 3 >= quorum(5)`! Node 1 lên làm Leader ngay trong nhánh thiểu số `{1, 2}`, trong khi nhánh đa số `{3, 4, 5}` cũng bầu ra một Leader thứ hai hợp lệ ở cùng Term 2 — dẫn tới thảm họa **hai Leader trong cùng một nhiệm kỳ**.
  2. **Phá vỡ Tính An toàn Bầu cử (*Election Safety Violation*)**: Giả sử ở Term 5, cụm 3 nút gồm `{1, 2, 3}` bầu cử: Node 3 bỏ phiếu cho Node 1 (Node 1 thắng cử với `{1, 3}`), nhưng vì `voted_for` không được ghi bền vững xuống đĩa, Node 3 sập nguồn rồi khởi động lại ngay trong Term 5 với `voted_for = None`! Khi Node 2 hết hạn chờ và xin phiếu cũng ở Term 5, Node 3 lại tiếp tục bỏ phiếu cho Node 2 (Node 2 thắng cử với `{2, 3}`), tạo ra **hai Leader đồng thời trong cùng Term 5**. Vì thế, Raft yêu cầu `current_term`, `voted_for` và `log` đều thuộc vùng trạng thái bền vững bắt buộc lưu trước khi trả lời mọi RPC.
</details>

---

### 4. Sao chép Nhật ký, Log Matching, Quay lui Nhanh & Quy tắc Hình 8

Sau khi thắng cử, Leader tiếp nhận mọi lệnh ghi từ Client (`append_client_command`), gán chỉ số mới `last_log_index + 1` cùng `current_term` vào cuối nhật ký cục bộ, rồi sao chép sang toàn bộ các Follower qua RPC `AppendEntries`. Khung cơ chế sao chép của Raft được neo giữ bởi bốn trụ cột thiết kế chặt chẽ:

#### A. Bất biến Khớp Nhật ký (*Log Matching Property*) & Kiểm tra Điểm neo `(prev_log_index, prev_log_term)`

Bất biến **Log Matching** phát biểu: *Nếu hai nhật ký khác nhau chứa một bản ghi có cùng `index` và cùng `term`, thì (1) chúng lưu cùng một lệnh `command` tại vị trí đó, và (2) toàn bộ phần tiền tố nhật ký từ chỉ số `1` đến `index` trên hai nút là giống hệt nhau từng bản ghi!*
Tính chất quy nạp toán học này được bảo toàn bởi hai cơ chế đơn giản:
1. Trong một Term cho trước, chỉ có tối đa một Leader được tạo bản ghi tại một `index` (nên không bao giờ có hai lệnh khác nhau cùng `(term, index)`).
2. Khi Leader gửi `AppendEntriesReq` bắt đầu tại `next_index[follower]`, nó luôn đính kèm chữ ký của bản ghi đứng **ngay liền trước** là `(prev_log_index, prev_log_term)`. Follower chỉ chấp nhận nối tiếp bản ghi mới nếu trong sổ cái của mình tại `prev_log_index` thực sự tồn tại bản ghi mang đúng `prev_log_term` (hoặc `prev_log_index == 0`). Bằng phép quy nạp ngược về gốc `0`, hễ Follower chấp nhận nối tại `prev_log_index`, toàn bộ tiền tố phía trước tự động khớp với Leader!

#### B. Cắt Xung đột Chọn lọc vs Cắt Mù Quáng & Quay lui Nhanh (*Fast Log Backtracking*, §5.3)

Khi nhận một mảng `entries` hợp lệ sau khi vượt qua kiểm tra `prev_log_index`, Follower **tuyệt đối không được** gọi `self.log.truncate(prev_log_index)` một cách vô điều kiện rồi đẩy toàn bộ `entries` vào! Xét tình huống mạng làm giao chậm gói tin: Leader từng gửi gói A chứa `[entry 1, entry 2]` kèm `leader_commit = 2` (đã thành công), rồi Leader lại ghi thêm `entry 3`, `entry 4` (cũng đã cam kết trên Follower!). Đột nhiên gói A cũ bị trễ trên mạng lúc trước mới bay tới Follower lần nữa. Nếu Follower gọi `log.truncate(0)` trước khi nối `[entry 1, entry 2]`, nó sẽ **xóa sạch `entry 3` và `entry 4` đã cam kết**! Quy tắc chuẩn của Hình 2 Raft (và hàm `step_append_entries` trong `code/ch53/src/main.rs`) bắt buộc phải duyệt từng phần tử:
- Nếu `self.term_at(entry.index) == Some(entry.term)`: **bỏ qua**, giữ nguyên bản ghi hiện có.
- Chỉ khi `Some(t)` với `t != entry.term` (**xung đột thực sự**: cùng vị trí, khác nhiệm kỳ), mới `self.log.truncate(entry.index as usize - 1)` để quét sạch phần đuôi rẽ nhánh của Leader cũ đã bị lật đổ, rồi mới đẩy `entry` mới vào!

Tương tự, nếu Follower bị tụt hậu hoặc mang hàng nghìn bản ghi rác từ một Leader cũ bị cô lập, thuật toán cơ bản của Raft lùi `next_index` từng bước một (`next_index -= 1`) mỗi lượt RPC — tốn hàng nghìn lượt khứ hồi mạng (*RTT*) chỉ để tìm lại điểm khớp! Bằng kỹ thuật **Quay lui Nhanh (*Fast Log Backtracking*, §5.3)** được triển khai trực tiếp trong `step_append_entries` và `step_append_entries_response`:
- Nếu Follower ngắn hơn (`prev_log_index > last_log_index`), Follower báo ngay `conflict_term = None, conflict_index = last_log_index + 1` để Leader nhảy thẳng tới đuôi thực sự của Follower trong **đúng 1 RTT**.
- Nếu tại `prev_log_index` có xung đột nhiệm kỳ (`c_term != prev_log_term`), Follower quét ngược về **chỉ số đầu tiên** mang nhiệm kỳ `c_term` và trả về `(Some(c_term), first_idx)`. Leader kiểm tra trong sổ của mình: nếu Leader có `c_term` thì nhảy tới ngay sau bản ghi cuối cùng của `c_term` trên Leader; nếu Leader không hề có `c_term` thì nhảy thẳng tới `conflict_index` — nhảy qua **trọn vẹn cả một nhiệm kỳ rác trong duy nhất 1 lượt khứ hồi**!

#### C. Quy tắc Cam kết & Bài học Xương máu Hình 8 (*Raft Figure 8*, §5.4.2)

Đây là bẫy lý thuyết nổi tiếng nhất của thuật toán Raft mà mọi kỹ sư hệ thống phải hiểu thấu đáo từng bước: **Leader tuyệt đối không bao giờ được phép nâng `commit_index` bằng cách đếm số bản sao của một bản ghi thuộc nhiệm kỳ cũ (`term < self.current_term`)!**

Hãy theo dõi từng bước kịch bản 5 bước từ Hình 8 của bài báo Raft (với cụm `5` nút `S1..S5`) để thấy vì sao đếm bản sao cho bản ghi nhiệm kỳ cũ lại phá hủy dữ liệu đã cam kết:

```text
TRÌNH TỰ THẢM HỌA HÌNH 8 (NẾU LEADER TERM 4 DÁM CAM KẾT BẢN GHI TERM 2 BẰNG ĐẾM BẢN SAO)
──────────────────────────────────────────────────────────────────────────────────────────
  (a) Term 2: S1 làm Leader, ghi entry(term=2, idx=2) mới chép sang S2 (2/5 -> chưa commit).
      S1 sập nguồn!
  (b) Term 3: S5 thắng cử nhờ phiếu của {S3, S4, S5}, ghi entry(term=3, idx=2) cục bộ rồi SẬP.
      ┌────┬────┬────┬────┬────┐
      │ S1 │ S2 │ S3 │ S4 │ S5 │
  idx1│ t1 │ t1 │ t1 │ t1 │ t1 │
  idx2│ t2 │ t2 │    │    │ t3 │  <-- Chú ý: idx=2 trên S5 mang term 3!
      └────┴────┴────┴────┴────┘
  (c) Term 4: S1 sống lại, thắng cử nhờ {S1, S2, S3} (vì S3 chưa có idx=2 nên S1 mới bằng S3).
      S1 sao chép entry(term=2, idx=2) sang S3 -> Lúc này entry(term=2, idx=2) đã nằm trên
      3/5 nút {S1, S2, S3}!
      ⚠ NẾU S1 CAM KẾT NGAY idx=2 (term 2) TẠI ĐÂY -> THẢM HỌA CHỜ BÙNG NỔ!
  (d) S1 lại sập trước khi kịp sao chép bản ghi term 4!
      Ngay sau đó ở Term 5: S5 sống lại xin phiếu của {S2, S3, S4, S5} -> S5 THẮNG CỬ!
      (Vì trên S2, S3, last_log_term = 2 < S5.last_log_term = 3!! S5 hợp lệ theo §5.4.1!)
      S5 đắc cử và ghi đè entry(term=3, idx=2) lên toàn bộ S1, S2, S3 -> XÓA MẤT BẢN GHI ĐÃ CAM KẾT!
  (e) CÁCH SỬA CHUẨN RAFT: Ở bước (c), S1 CHỈ được phép nâng `commit_index` khi chính
      S1 sao chép một bản ghi THUỘC TERM 4 (hoặc NOOP term 4) sang {S1, S2, S3} (3/5 nút)!
      Khi idx=3 (term 4) nằm trên 3/5 nút, mọi nút có term 4 ở cuối sẽ CHẶN ĐỨNG S5 (last_term=3)!
      Lúc đó, idx=2 (term 2) được CAM KẾT GIÁN TIẾP an toàn tuyệt đối 100%!
```

Quan sát thấy sự kỳ diệu ở bước `(e)`: một khi bản ghi của **nhiệm kỳ hiện tại (`term = 4`)** đã đạt đa số trên `{S1, S2, S3}`, thì bất kỳ ứng viên nào muốn thắng cử sau này (như `S5` mang `last_log_term = 3`) đều **không thể** thắng được đa số phiếu vì có ít nhất một nút trong đa số bầu cử đang giữ bản ghi `term = 4 > 3`! Đồng thời, ngay tại thời điểm bản ghi `term 4` được cam kết ở chỉ số `3`, mọi bản ghi đứng trước nó (kể cả `idx = 2, term = 2`) tự động được bảo vệ vĩnh viễn và được cam kết gián tiếp theo bất biến *Log Matching*. Đây cũng là lý do trong `RaftNode::become_leader`, ngay khi một Leader mới đắc cử, nó lập tức chèn một bản ghi rỗng **`NOOP`** mang `current_term` vào cuối nhật ký: vừa thúc đẩy cam kết gián tiếp các bản ghi còn treo từ nhiệm kỳ trước, vừa mở khóa cho cơ chế đọc tuyến tính `ReadIndex` ngay lập tức mà không cần đợi khách hàng gửi lệnh ghi mới!

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Xét hai đoạn mã minh họa sai lầm kinh điển trong hàm `handle_append_entries` và `advance_commit_index` của Raft:

```rust,ignore
// Sai lầm A: Follower cắt nhật ký vô điều kiện trước khi nối
fn apply_entries_buggy(log: &mut Vec<LogEntry>, prev_index: usize, entries: &[LogEntry]) {
    log.truncate(prev_index);
    log.extend_from_slice(entries);
}

// Sai lầm B: Leader cam kết mọi index đạt đa số mà không kiểm tra term
fn advance_commit_buggy(
    log: &[LogEntry],
    match_index: &HashMap<u64, u64>,
    commit_index: &mut u64,
    total_nodes: usize,
) {
    for n in ((*commit_index + 1)..=log.len() as u64).rev() {
        let replicas = 1 + match_index.values().filter(|&&m| m >= n).count();
        if replicas >= total_nodes / 2 + 1 {
            *commit_index = n;
            return;
        }
    }
}
```

1. Mô tả một chuỗi sự kiện mạng thực tế khiến `apply_entries_buggy` làm mất dữ liệu **đã cam kết** trên một Follower khỏe mạnh.
2. Nêu chính xác một điều kiện bị thiếu trong `advance_commit_buggy` và hậu quả trực tiếp theo kịch bản Hình 8.

- **Phân tích**:
  1. **Mất bản ghi đã cam kết do gói tin đến trễ (`Reordered Stale AppendEntries`)**: Giả sử Follower đã nhận trọn vẹn bản ghi `#1, #2, #3` và đã nâng `commit_index = 3`. Trên đường truyền mạng bất đồng bộ, một gói `AppendEntries` cũ hơn (từng được Leader gửi lúc mới chỉ có `prev_index = 0, entries = [entry #1]`) đi lòng vòng rồi mới tới đích muộn hơn. Hàm `apply_entries_buggy` chạy `log.truncate(0)` và nối `[entry #1]` — âm thầm xóa bay hai bản ghi `#2` và `#3` đã được cam kết khỏi nhật ký của Follower! Trong triển khai đúng, Follower phải kiểm tra từng phần tử trong `entries`: bản ghi đã có và trùng `term` thì giữ nguyên, chỉ gọi `truncate` tại đúng điểm đầu tiên có xung đột `existing.term != entry.term`.
  2. **Thiếu điều kiện `log[n - 1].term == current_term` trong `advance_commit_buggy`**: Không kiểm tra bản ghi tại chỉ số `n` có thuộc nhiệm kỳ hiện tại của Leader hay không, Leader sẽ đếm bản sao và cam kết sớm một bản ghi từ nhiệm kỳ cũ (chẳng hạn bản ghi `term 2` ở bước `(c)` Hình 8), khiến một Leader tương lai từ nhiệm kỳ cao hơn (`term 5`, xuất phát từ nhánh chứa `term 3` đã thắng cử hợp lệ vì `3 > 2`) ghi đè mất dữ liệu vừa được báo thành công cho Client.
</details>

---

### 5. Đọc Tuyến tính (`ReadIndex`), Chống Đọc Cũ & Kỷ luật Sở hữu Rust 2024

Một hệ thống Raft đảm bảo được mọi thao tác **ghi** đều nhất quán tuyệt đối — nhưng chuyện gì xảy ra nếu khách hàng thực hiện một thao tác **đọc (`GET alice`)**? Rất nhiều người ngây thơ cho rằng: *"Cứ kiểm tra `if node.role == RaftRole::Leader` rồi đọc thẳng từ `node.state_machine` là xong, khỏi cần đi qua mạng!"*

Đây chính là nguyên nhân gây ra sự cố **Stale Read từ Leader Bị Cô lập**: hãy tưởng tượng Node 1 đang làm Leader ở Term 1. Đột ngột mạng bị cắt chia Node 1 vào nhánh thiểu số `{1, 2}`, trong khi `{3, 4, 5}` bầu Node 3 lên làm Leader Term 2 và cam kết ghi `"SET alice 2500"`. Tại thời điểm này, vì cáp bị đứt, Node 1 không hề nhận được bất kỳ gói `AppendEntries` nào từ Node 3! Trong RAM của Node 1, **`node1.role` VẪN LÀ `RaftRole::Leader`**! Nếu có một ứng dụng khách kết nối được tới Node 1 và gửi yêu cầu đọc, Node 1 đọc cục bộ trả về giá trị cũ `"1000"` — vi phạm trực tiếp tính nhất quán tuyến tính (*Linearizability*)!

Trong bài báo Raft (§8) và các hệ thống sản xuất như `etcd`, `TiKV` hay `CockroachDB`, có hai cách xử lý đọc tuyến tính và cách thứ nhất (**`ReadIndex`**) là chuẩn mực an toàn tuyệt đối không phụ thuộc vào độ trôi đồng hồ vật lý:

1. **Giao thức `ReadIndex` (Heartbeat Quorum Barrier — được cài đặt trong `RaftNode::start_read_barrier` và `read_linearizable`)**:
   - **Bước 1 (Kiểm chứng `committed_in_current_term`)**: Leader mới chỉ được phép phục vụ `ReadIndex` sau khi đã cam kết ít nhất một bản ghi thuộc nhiệm kỳ hiện tại của chính nó (nhờ bản ghi `NOOP` đẩy vào ngay lúc thắng cử). Tại sao? Vì ngay sau khi đắc cử, biến `commit_index` trên Leader có thể vẫn đang giữ giá trị cũ thấp hơn thực tế cụm trước khi nó biết chính xác bản ghi nào đã cam kết!
   - **Bước 2 (Ghi mốc `read_index = commit_index` và Xác nhận Đa số Nhịp tim)**: Leader ghi nhận một định danh lượt đọc `read_seq`, đặt lại tập `read_acks = {self.node_id}`, rồi gửi một vòng `AppendEntries` (heartbeat) tới tất cả các nút khác. Chỉ khi **nhận đủ quá bán phản hồi ở đúng nhiệm kỳ hiện tại** (`read_acks.len() >= quorum(total_nodes)`), Leader mới chắc chắn tuyệt đối rằng tại khoảnh khắc phát nhịp tim đó, chưa có một Leader nhiệm kỳ cao hơn nào được bầu! (Nếu Node 1 đang bị cô lập trong nhánh thiểu số `{1, 2}`, nó chỉ nhận được tối đa `2/5` phản hồi nên `read_linearizable` trả về `Err(RaftError::ReadQuorumNotVerified)` — chặn đứng hoàn toàn việc đọc dữ liệu cũ!).
   - **Bước 3 (Đợi áp dụng máy trạng thái)**: Leader đợi `last_applied >= read_index` rồi mới đọc từ `state_machine` trả về cho Client.
2. **So sánh với `LeaseRead` & `Follower Read`**: Một số hệ thống tối ưu thêm bằng cách dùng **Thuê bao Lãnh đạo (*Leader Lease*)**: Follower cam kết không bầu cho ai khác trong một khoảng thời gian ngắn hơn *election timeout*, cho phép Leader trả lời đọc cục bộ miễn là đồng hồ chưa vượt quá hạn thuê bao. Tuy nhiên, `LeaseRead` đặt niềm tin vào **tốc độ trôi đồng hồ vật lý** giữa các máy chủ: nếu một Leader bị tạm dừng tiến trình (GC / VM live migration) hoặc phần cứng bị lệch đồng hồ nghiêm trọng, tính nhất quán tuyến tính vẫn có nguy cơ bị xuyên thủng. Ngược lại, `ReadIndex` **không hề phụ thuộc đồng hồ vật lý** và chỉ trả chi phí một vòng heartbeat nhẹ không cần ghi đĩa!

```text
LUỒNG THỰC THI `ReadIndex` & SỞ HỮU DỮ LIỆU TRONG `SimulatedCluster`
──────────────────────────────────────────────────────────────────────────────────────────
  Client ──read_linearizable("alice")──► Node 1 (Leader Term 1 cũ, đang bị cô lập ở {1, 2})
    1. start_read_barrier():
       • Kiểm tra role == Leader && committed_in_current_term == true
       • read_seq += 1; read_acks = {1}
       • Phát AppendEntries(read_seq=1) tới [2, 3, 4, 5]
    2. Mạng chuyển phát qua `blocked_links`:
       • Node 2 trả lời thành công -> read_acks = {1, 2} (2 phiếu)
       • Gói gửi tới 3, 4, 5 bị rơi bởi partition -> dropped_messages += 3!
    3. read_linearizable("alice"):
       • read_acks.len() = 2 < quorum(5) = 3!
       └─► TRẢ LỖI `Err(ReadQuorumNotVerified { acks: 2, required: 3 })` -> CHẶN ĐỌC CŨ!
  ────────────────────────────────────────────────────────────────────────────────────────
  (Trong khi đó ở phe đa số {3, 4, 5}: Node 3 thắng cử Term 2, phát NOOP + "SET alice 2500",
   nhận ACK từ {3, 4, 5} = 3/5 -> read_linearizable("alice") trả Ok(Some("2500"))!)
```

#### Kỷ luật Sở hữu, Vay mượn & Tính Tất định trong Rust 2024

Khi xây dựng động cơ đồng thuận và bộ mô phỏng mạng trong Rust (`#![forbid(unsafe_code)]`), ba quyết định thiết kế dưới đây giúp tránh hoàn toàn các lỗi kinh điển về bộ nhớ và đồng thời mà không cần tới con trỏ thô hay khóa thô:

1. **Thay Đồ thị Tham chiếu `Rc<RefCell<RaftNode>>` bằng Truyền Thông điệp Rời (`RaftMessage`)**: Trong Java, Go hay Python, các nút thường giữ trực tiếp danh sách con trỏ tới các nút khác và gọi hàm trực tiếp qua lại. Nếu cài như vậy bằng `Rc<RefCell<RaftNode>>` trong Rust, việc một nút gửi `RequestVote` và nút kia phản hồi đệ quy ngay trong cùng ngăn xếp lời gọi sẽ làm nổ `RefCell` (`BorrowMutError` — `panic!` lúc chạy) vì nút đầu tiên vẫn đang bị mượn khả biến! Mô hình đúng trong Rust 2024 là tách bạch hoàn toàn **máy trạng thái thuần túy trên từng `RaftNode`** (nhận đầu vào `Req`/`Tick`, trả về `Vec<RaftMessage>`) khỏi **hàng đợi mạng trung gian `in_flight: VecDeque<RaftMessage>`** trong `SimulatedCluster`. Mỗi lượt rút một `RaftMessage` từ `in_flight`, chỉ **duy nhất một `RaftNode` đích** được mượn khả biến (`self.nodes.get_mut(&to)`), xử lý xong là nhả mượn ngay rồi mới đẩy các thông điệp phản hồi vào hàng đợi.
2. **Dùng `BTreeMap` / `BTreeSet` thay `HashMap` cho Tác vụ Duyệt Thứ tự Tất định**: Trong Rust, `std::collections::HashMap` sử dụng hàm băm ngẫu nhiên (*RandomState SipHash*) thay đổi thứ tự duyệt phần tử sau mỗi lần chạy chương trình để chống tấn công HashDoS. Nếu bộ mô phỏng cụm duyệt danh sách nút bằng `HashMap::keys()` để chạy từng `tick`, thứ tự gọi nút sẽ thay đổi ngẫu nhiên giữa các lần chạy! Chuyển toàn bộ bảng nút `nodes`, bảng `next_index` / `match_index` và `blocked_links` sang `BTreeMap` / `BTreeSet` bảo đảm **thứ tự thực thi tất định tuyệt đối 100%** ở mọi lần chạy trên cả macOS, Linux lẫn Windows.
3. **Số học Chỉ số An toàn cho Nhật ký Đánh số từ `1` (`saturating_sub` & `.get()`)**: Đặc tả Raft quy ước chỉ số nhật ký đầu tiên là `1` (cột mốc `0` là gốc ảo có `term = 0`). Khi ánh xạ `index: u64` sang mảng 0-indexed `Vec<LogEntry>` trong Rust, truy cập thô `self.log[index as usize - 1]` sẽ `panic!` ngay lập tức vì **tràn dưới (`underflow`)** nếu `index == 0` hoặc **vượt biên** nếu nhật ký ngắn hơn `index`. Hàm `term_at` và `build_append_entries_for` bắt buộc dùng nhánh kiểm tra `index == 0`, `.get(index as usize - 1)` và `.saturating_sub(1)` để loại bỏ `panic!` ở mọi giá trị biên.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Quan sát hai tình huống sau liên quan tới `ReadIndex` và kiến trúc Rust cho bộ mô phỏng cụm Raft:

1. Một kỹ sư cho rằng: *"Trong `RaftNode::become_leader()`, không cần thiết phải chèn thêm bản ghi rỗng `NOOP` vào nhật ký làm tốn bộ nhớ; cứ giữ nguyên `log` hiện có và cho phép Leader mới xử lý `ReadIndex` ngay khi vừa thắng cử là đủ an toàn!"* Hãy chỉ ra lỗ hổng nếu Leader mới bỏ qua bước cam kết một bản ghi thuộc nhiệm kỳ hiện tại trước khi trả lời `ReadIndex`.
2. Khi viết hàm chuyển phát tin nhắn trực tiếp giữa hai nút trong `nodes: &mut BTreeMap<u64, RaftNode>`, một lập trình viên viết:
```rust,ignore
let leader = nodes.get_mut(&leader_id).unwrap();
let follower = nodes.get_mut(&follower_id).unwrap();
let req = leader.build_append_entries_for(follower_id);
let resp = follower.step_append_entries(req);
leader.step_append_entries_response(resp);
```
Tại sao `rustc` từ chối đoạn mã trên với lỗi `E0499`, và kiến trúc nào giải quyết triệt để vấn đề này?

- **Phân tích**:
  1. **Lỗ hổng Đọc Cũ trước khi Cam kết trong Nhiệm kỳ Mới**: Khi một Leader mới vừa thắng cử (giả sử ở Term 5), theo Hạn chế bầu cử nó chắc chắn đang giữ mọi bản ghi đã cam kết trước đó trong `self.log` — **nhưng bản thân nó chưa biết chính xác `commit_index` là bao nhiêu** (vì thông tin `commit_index` trước đó chỉ nằm trên RAM của Leader cũ ở Term 4 hoặc đã cao hơn mức Follower mới nhận được!). Do quy tắc Hình 8 **cấm** Leader mới đếm bản sao để nâng `commit_index` cho các bản ghi ở nhiệm kỳ cũ (`term < 5`), nếu không có một bản ghi mới thuộc `Term 5` (chính là `NOOP`) được sao chép quá bán và cam kết, `commit_index` trên Leader mới có thể bị **tụt hậu** phía sau các bản ghi thực sự đã cam kết! Nếu cho phép phục vụ `ReadIndex` ngay lúc đó, `read_index = commit_index` sẽ quá nhỏ và khách hàng sẽ đọc thiếu các giao dịch vừa được cam kết ở nhiệm kỳ trước.
  2. **Lỗi `E0499` (*Multiple Mutable Borrows*)**: `nodes.get_mut(&leader_id)` giữ một tham chiếu khả biến `&mut BTreeMap` sống xuyên suốt cho tới dòng `leader.step_append_entries_response(resp)`. Trong thời gian đó, lệnh `nodes.get_mut(&follower_id)` cố mượn khả biến cùng một `BTreeMap` lần thứ hai — trình kiểm tra mượn từ chối vì tại lúc biên dịch `rustc` không chứng minh được `leader_id != follower_id` (và việc mượn đồng thời hai phần tử cùng một cây `BTreeMap` vi phạm quy tắc *Aliasing XOR Mutability*). Cách giải quyết sạch sẽ nhất là tách ba bước: (a) mượn ngắn `&nodes[&leader_id]` (hoặc `&mut`) để sinh gói tin `req` rồi **nhả mượn ngay**, (b) mượn `nodes.get_mut(&follower_id)` để chạy `step_append_entries(req)` lấy `resp` rồi **nhả mượn**, và (c) mượn `nodes.get_mut(&leader_id)` để xử lý `resp` — hoặc đẩy mọi thông điệp qua hàng đợi `VecDeque<RaftMessage>` như `SimulatedCluster`.
</details>

---

### 6. Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

Cùng một đặc tả thuật toán đồng thuận Raft từ bài báo của Diego Ongaro, mỗi hệ sinh thái ngôn ngữ lại đẩy trách nhiệm phòng vệ lỗi sang một tầng hoàn toàn khác nhau:

| Khía cạnh kỹ thuật | `C / C++` | `Python / JavaScript / Go` | `Rust 2024` |
|---|---|---|---|
| **Biểu diễn vai trò & RPC** | Dùng `int role` kèm `switch` thiếu nhánh hoặc `union` C không có tag bảo vệ; dễ đọc nhầm trường khi là Follower/Leader. | Python/JS không kiểm tra kiểu tĩnh ở mọi nhánh thông điệp; Go dùng `interface{}` / `any` hoặc struct phẳng dễ lẫn trường tùy chọn. | **`enum RaftRole` & `enum RaftMessage` (ADT)**: trình biên dịch bắt buộc `match` vét cạn mọi biến thể và tách rành mạch từng kiểu RPC. |
| **Quản lý Nhật ký & Cắt xung đột** | Con trỏ thô tới bộ đệm log; cắt nhầm chỉ số `0 - 1` gây tràn số không dấu (*unsigned wrap-around*) và đọc ngoài biên bộ nhớ. | Python/JS/Go tự kiểm tra biên mảng lúc chạy (`IndexError`/`panic`), nhưng Go hay chia sẻ ngầm mảng nền (*backing slice aliasing*) khi cắt lát cắt. | **Kiểm tra chỉ số tường minh `.get()`, `.saturating_sub()`, `truncate`**: chặn tràn chỉ số `0` và không bao giờ tạo truy cập ngoài biên (*UB*). |
| **Thứ tự khóa & Cô lập Trạng thái** | Tự quản lý `pthread_mutex_t` và `condvar`; truyền con trỏ nút qua các luồng rất dễ gây *data race* hoặc lỗi *Use-After-Free*. | Python vướng nút thắt GIL; Go (`etcd/raft` thực tế) cũng phải tự cô lập máy trạng thái khỏi luồng mạng, nhưng con trỏ chia sẻ vẫn dễ rò rỉ dữ liệu nếu quên sao chép. | **Máy trạng thái thuần sở hữu + `BTreeMap` tất định**: lõi Raft không cần `Mutex` hay `unsafe`, hoàn toàn miễn nhiễm *data race* ngay lúc biên dịch. |
| **Phát hiện Lặp Phiếu & Xung đột** | Dễ dùng bộ đếm thô hoặc bảng băm tự cài lỗi rò rỉ bộ nhớ khi đặt lại nhiệm kỳ. | Dễ dính thứ tự duyệt `dict`/`map` bất định trong Go (cố tình xáo trộn thứ tự duyệt) khiến test tái hiện lỗi chia cắt mạng trở nên chập chờn (*flaky*). | **`HashSet<u64>` chống đếm trùng + `BTreeMap` tất định**: tái hiện chính xác `100%` mọi lỗi mạng và chia cắt cụm qua từng nhịp tick. |
| **Kiểm thử Sự cố & Thời gian** | Phụ thuộc nhiều vào `usleep`/`clock_gettime`, làm bộ kiểm thử đồng thuận chậm chạp và hay sai lệch trên máy CI. | Hay dùng `time.Sleep` hoặc goroutine thật tạo kiểm thử bất định khó gỡ lỗi khi bị deadlock. | **Nhịp tick logic `step_tick()` + hàng đợi `VecDeque<RaftMessage>`**: tiêm lỗi chia cắt, lặp gói, sập nút trong `0 ms` hoàn toàn tất định. |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Dùng bộ đếm `votes_received: usize` thay vì tập hợp ID nút `HashSet<u64>`**:
   - ❌ **Đối mẫu**: Tăng `self.votes_received += 1` mỗi khi nhận `vote_granted = true`. Trên mạng thật luôn có khả năng phát lặp gói tin, một Candidate nhận hai bản sao của cùng một lá phiếu từ duy nhất một Follower sẽ đắc cử trái phép ngay trong nhánh thiểu số!
   - ✅ **Chuẩn mực**: Lưu `votes_received: HashSet<u64>` và kiểm tra `votes_received.len() >= quorum(total_nodes)`. Thao tác `.insert(voter_id)` có tính lũy đẳng tự nhiên, miễn nhiễm tuyệt đối với gói tin trùng lặp.
2. **Gọi `log.truncate(prev_index)` vô điều kiện trong `AppendEntries`**:
   - ❌ **Đối mẫu**: Cắt cụt nhật ký ngay tại `prev_log_index` trước khi nối `entries`. Một thông điệp `AppendEntries` cũ đến trễ chứa ít bản ghi hơn sẽ âm thầm xóa sạch các bản ghi mới hơn thậm chí đã được cam kết trên Follower đó.
   - ✅ **Chuẩn mực**: Duyệt từng phần tử mới đối chiếu với nhật ký hiện có qua `self.term_at(entry.index)`. Nếu `Some(t)` khớp `entry.term` thì giữ nguyên; chỉ gọi `self.log.truncate(entry.index as usize - 1)` tại đúng bản ghi đầu tiên xuất hiện xung đột khác `term`.
3. **Nâng `commit_index` cho bản ghi thuộc nhiệm kỳ cũ chỉ bằng đếm bản sao**:
   - ❌ **Đối mẫu**: Quét mọi chỉ số `n` trong nhật ký và cam kết ngay khi thấy quá bán `match_index >= n`, bỏ qua bước kiểm tra `term_at(n) == Some(self.current_term)`. Hệ quả là rơi thẳng vào kịch bản mất dữ liệu ở Hình 8 của Raft.
   - ✅ **Chuẩn mực**: Chỉ nâng `commit_index` khi chính bản ghi tại `n` mang đúng `self.current_term` đã nằm trên đa số, kết hợp tự động chèn bản ghi `NOOP` ngay lúc `become_leader` để cam kết gián tiếp an toàn mọi bản ghi còn lại từ nhiệm kỳ trước.
4. **Phục vụ đọc trực tiếp khi thấy `role == RaftRole::Leader` mà không kiểm tra `ReadIndex`**:
   - ❌ **Đối mẫu**: Đọc thẳng từ `state_machine` cục bộ ngay khi `role == Leader`. Khi mạng chia cắt cô lập Leader cũ sang nhánh thiểu số, Leader cũ vẫn giữ cờ `Leader` trên RAM và trả về dữ liệu lỗi thời suốt thời gian bị cắt mạng.
   - ✅ **Chuẩn mực**: Thực thi hàng rào `start_read_barrier()` (bắt buộc Leader đã cam kết ít nhất một bản ghi trong nhiệm kỳ hiện tại, phát một vòng heartbeat `read_seq` xác nhận đủ `quorum` phản hồi, rồi mới trả dữ liệu từ `read_linearizable()`).
5. **Dùng `std::thread::sleep` và `HashMap` ngẫu nhiên để kiểm thử cụm Raft**:
   - ❌ **Đối mẫu**: Sinh `5` luồng OS kèm `thread::sleep(Duration::from_millis(150))` cho mỗi cuộc bầu cử; bộ kiểm thử chạy mất nhiều giây và thường xuyên lỗi ngẫu nhiên khi máy CI bị chậm CPU.
   - ✅ **Chuẩn mực**: Mô hình hóa thời gian qua nhịp tick logic `step_tick()`, chọn `BTreeMap`/`BTreeSet` cho trạng thái cụm, và chuyển phát thông điệp qua hàng đợi `VecDeque<RaftMessage>` để chạy toàn bộ kịch bản chia cắt, lặp gói và sập nút với tốc độ `0 ms` tất định.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Trước khi khảo sát toàn bộ cấu trúc bốn mô-đun của crate `ch53`, bạn có thể biên dịch và chạy lần lượt `5` thí nghiệm độc lập dưới đây bằng `rustc --edition 2024` (không cần phụ thuộc ngoài) để nắm vững từng mảnh ghép từ đồng hồ logic, CAP/PACELC cho tới toàn bộ máy trạng thái Raft:

### Thí nghiệm 1: Đồng hồ Lamport, Đồng hồ Vector & Hình học Quorum Quá bán

Thí nghiệm này chứng minh cách `VectorClock` phân biệt chính xác quan hệ nhân–quả (`Before`) với xung đột đồng thời (`Concurrent`) trong khi đồng hồ Lamport không phân biệt được, đồng thời kiểm chứng phép giao nhau quá bán $\lvert Q_1 \rvert + \lvert Q_2 \rvert > N$ và nghịch lý cụm số nút chẵn `N = 4`.

```rust
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, PartialEq, Eq)]
enum Order { Before, After, Equal, Concurrent }

#[derive(Clone, Default)]
struct VClock(BTreeMap<u64, u64>);

impl VClock {
    fn inc(&mut self, id: u64) { *self.0.entry(id).or_insert(0) += 1; }
    fn cmp(&self, other: &Self) -> Order {
        let keys: BTreeSet<u64> = self.0.keys().chain(other.0.keys()).copied().collect();
        let (mut le, mut ge) = (true, true);
        for k in keys {
            let a = self.0.get(&k).copied().unwrap_or(0);
            let b = other.0.get(&k).copied().unwrap_or(0);
            if a > b { le = false; }
            if a < b { ge = false; }
        }
        match (le, ge) {
            (true, true) => Order::Equal,
            (true, false) => Order::Before,
            (false, true) => Order::After,
            (false, false) => Order::Concurrent,
        }
    }
}

fn quorum(n: usize) -> usize { n / 2 + 1 }
fn max_faults(n: usize) -> usize { n.saturating_sub(1) / 2 }

fn main() {
    let mut base = VClock::default();
    base.inc(1); // sự kiện gốc ở nút 1: {1: 1}

    let mut branch_a = base.clone();
    branch_a.inc(1); // {1: 2} (xảy ra sau base)
    assert_eq!(base.cmp(&branch_a), Order::Before);

    let mut branch_b = base.clone();
    branch_b.inc(2); // {1: 1, 2: 1} (độc lập với branch_a khi đứt mạng!)
    assert_eq!(branch_a.cmp(&branch_b), Order::Concurrent);

    // Hình học Quorum: cụm 4 nút không chịu lỗi tốt hơn cụm 3 nút!
    assert_eq!((quorum(3), max_faults(3)), (2, 1));
    assert_eq!((quorum(4), max_faults(4)), (3, 1));
    assert!(quorum(5) + quorum(5) > 5);
    println!("Thi nghiem 1 OK: VectorClock phat hien xung dot & Quorum giao nhau chuan xac.");
}
```

### Thí nghiệm 2: Đánh đổi CAP (`CP` vs `AP`) & PACELC Dưới Đứt gãy Mạng

Thí nghiệm này đặt hai cụm `CP` và `AP` trước cùng một sự cố cắt đôi mạng `{1, 2}` và `{3, 4, 5}`: cụm `CP` chịu độ trễ cao hơn khi bình thường (`EC`) và từ chối ghi ở nhánh thiểu số để giữ nguyên vẹn chân lý (`PC`), còn cụm `AP` ghi cục bộ tức thì (`EL`) và tiếp tục phục vụ ở cả hai phía khi chia cắt (`PA`), kéo theo hai bản ghi phân kỳ cần hòa giải.

```rust
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode { Cp, Ap }

struct MiniCap {
    mode: Mode,
    data: BTreeMap<u64, (u64, &'static str)>, // node_id -> (ts, val)
    split: bool,
}

impl MiniCap {
    fn new(mode: Mode) -> Self {
        Self { mode, data: (1..=5).map(|id| (id, (0, "init"))).collect(), split: false }
    }
    fn reachable(&self, id: u64) -> Vec<u64> {
        if !self.split { return (1..=5).collect(); }
        if id <= 2 { vec![1, 2] } else { vec![3, 4, 5] }
    }
    fn write(&mut self, coord: u64, ts: u64, val: &'static str) -> Result<u64, &'static str> {
        let peers = self.reachable(coord);
        if self.mode == Mode::Cp {
            if peers.len() < 3 { return Err("PartitionUnavailable"); }
            for p in &peers { self.data.insert(*p, (ts, val)); }
            return Ok(20); // PACELC (EC): chịu trễ RTT để đồng bộ đa số
        }
        for p in &peers { self.data.insert(*p, (ts, val)); }
        Ok(1) // PACELC (EL/PA): phản hồi ngay ở nút cục bộ
    }
}

fn main() {
    let mut cp = MiniCap::new(Mode::Cp);
    let mut ap = MiniCap::new(Mode::Ap);
    assert_eq!(cp.write(1, 1, "v1"), Ok(20));
    assert_eq!(ap.write(1, 1, "v1"), Ok(1));

    cp.split = true;
    ap.split = true;
    assert_eq!(cp.write(1, 2, "minority_bad"), Err("PartitionUnavailable"));
    assert_eq!(cp.write(3, 2, "majority_ok"), Ok(20));

    // AP cho cả hai phía ghi: dữ liệu hai bên lệch nhau!
    assert_eq!(ap.write(1, 2, "cart_A"), Ok(1));
    assert_eq!(ap.write(3, 2, "cart_B"), Ok(1));
    assert_ne!(ap.data[&1].1, ap.data[&3].1);
    println!("Thi nghiem 2 OK: CP bao ve nhat quan thieu so, AP uu tien san sang 100%.");
}
```

### Thí nghiệm 3: Bầu cử Raft, Hạn chế Nhật ký & Phòng vệ Lặp Phiếu Bầu

Thí nghiệm này mô phỏng trực tiếp hai chốt an toàn của giai đoạn bầu cử: (a) bộ theo dõi `HashSet<u64>` khiến gói tin bầu lặp từ cùng một nút không bao giờ làm ứng viên đắc cử gian lận ở nhánh thiểu số, và (b) quy tắc so sánh `(last_log_term, last_log_index)` từ chối ứng viên có nhật ký dài hơn nhưng nhiệm kỳ cuối cũ hơn.

```rust
use std::collections::HashSet;

#[derive(Debug, PartialEq, Eq)]
enum Role { Follower, Candidate, Leader }

struct Voter {
    id: u64,
    term: u64,
    voted_for: Option<u64>,
    role: Role,
    last_idx: u64,
    last_term: u64,
    votes: HashSet<u64>,
}

impl Voter {
    fn new(id: u64, last_idx: u64, last_term: u64) -> Self {
        Self { id, term: last_term, voted_for: None, role: Role::Follower, last_idx, last_term, votes: HashSet::new() }
    }
    fn start_election(&mut self) {
        self.role = Role::Candidate;
        self.term += 1;
        self.voted_for = Some(self.id);
        self.votes = HashSet::from([self.id]);
    }
    fn receive_vote(&mut self, from: u64, granted: bool, total: usize) {
        if self.role == Role::Candidate && granted {
            self.votes.insert(from);
            if self.votes.len() >= total / 2 + 1 { self.role = Role::Leader; }
        }
    }
    fn request_vote(&mut self, cid: u64, cterm: u64, c_idx: u64, c_term: u64) -> bool {
        if cterm < self.term { return false; }
        if cterm > self.term { self.term = cterm; self.role = Role::Follower; self.voted_for = None; }
        let up_to_date = (c_term, c_idx) >= (self.last_term, self.last_idx);
        if up_to_date && (self.voted_for.is_none() || self.voted_for == Some(cid)) {
            self.voted_for = Some(cid);
            true
        } else { false }
    }
}

fn main() {
    let mut cand = Voter::new(1, 2, 2);
    cand.start_election();
    // Mạng lặp gói bầu từ Node 2 hai lần -> chỉ được tính 1 phiếu (tổng 2/5, chưa thắng!)
    cand.receive_vote(2, true, 5);
    cand.receive_vote(2, true, 5);
    assert_eq!(cand.role, Role::Candidate);
    cand.receive_vote(3, true, 5);
    assert_eq!(cand.role, Role::Leader);

    // Hạn chế bầu cử: ứng viên có nhật ký dài (idx=10) nhưng term=1 vẫn thua cử tri có (idx=2, term=2)
    let mut voter = Voter::new(4, 2, 2);
    assert!(!voter.request_vote(5, 9, 10, 1));
    assert!(voter.request_vote(1, 9, 2, 2));
    println!("Thi nghiem 3 OK: Chong lap phieu bang HashSet & Han che bau cu §5.4.1.");
}
```

### Thí nghiệm 4: Cắt Xung đột Chọn lọc, Quay lui Nhanh & Quy tắc Hình 8

Thí nghiệm này kiểm chứng cả ba bất biến sao chép nhật ký Raft: (1) gói tin cũ đến trễ không xóa bản ghi mới hơn trên Follower, (2) khi lệch ở vị trí khác `term`, Follower báo `conflict_index` để Leader nhảy qua cả nhiệm kỳ rác trong một bước, và (3) Leader mới không cam kết bản ghi của nhiệm kỳ cũ bằng đếm bản sao cho tới khi có một bản ghi thuộc nhiệm kỳ hiện tại đạt quá bán.

```rust
#[derive(Clone, Debug, PartialEq, Eq)]
struct Entry { term: u64, index: u64, cmd: &'static str }

fn append_entries_selective(log: &mut Vec<Entry>, prev_idx: u64, prev_term: u64, entries: &[Entry]) -> Result<(), u64> {
    if prev_idx > 0 && log.get(prev_idx as usize - 1).map(|e| e.term) != Some(prev_term) {
        let bad = log.get(prev_idx as usize - 1).map(|e| e.term);
        let mut first = prev_idx.min(log.len() as u64 + 1);
        while first > 1 && log.get(first as usize - 2).map(|e| e.term) == bad { first -= 1; }
        return Err(first); // Gợi ý conflict_index để Leader nhảy qua cả term xung đột!
    }
    for e in entries {
        match log.get(e.index as usize - 1).map(|x| x.term) {
            Some(t) if t == e.term => continue, // Giữ nguyên nếu đã khớp!
            Some(_) => { log.truncate(e.index as usize - 1); log.push(e.clone()); }
            None => log.push(e.clone()),
        }
    }
    Ok(())
}

fn commit_rule_fig8(log: &[Entry], cur_term: u64, replicas_for_n: &[usize], quorum: usize) -> u64 {
    for idx in (1..=log.len() as u64).rev() {
        if log[idx as usize - 1].term == cur_term && replicas_for_n[idx as usize - 1] >= quorum {
            return idx;
        }
    }
    0
}

fn main() {
    // 1. Gói tin cũ không cắt bản ghi mới hơn đã có trên Follower
    let mut follower = vec![Entry { term: 1, index: 1, cmd: "a" }, Entry { term: 1, index: 2, cmd: "b" }];
    append_entries_selective(&mut follower, 0, 0, &[Entry { term: 1, index: 1, cmd: "a" }]).unwrap();
    assert_eq!(follower.len(), 2);

    // 2. Quay lui nhanh nhảy qua cụm xung đột term=2 (index 2, 3, 4)
    let mut diverged = vec![
        Entry { term: 1, index: 1, cmd: "a" },
        Entry { term: 2, index: 2, cmd: "x" },
        Entry { term: 2, index: 3, cmd: "y" },
        Entry { term: 2, index: 4, cmd: "z" },
    ];
    let err_idx = append_entries_selective(&mut diverged, 4, 4, &[]).unwrap_err();
    assert_eq!(err_idx, 2); // Nhảy thẳng từ 4 về đầu term 2 tại index 2!

    // 3. Quy tắc Hình 8: Leader term 4 không được cam kết bản ghi term 2 dù đã nằm trên 2/3 nút
    let log = vec![Entry { term: 1, index: 1, cmd: "a" }, Entry { term: 2, index: 2, cmd: "b" }];
    assert_eq!(commit_rule_fig8(&log, 4, &[2, 2], 2), 0);
    let mut log2 = log;
    log2.push(Entry { term: 4, index: 3, cmd: "NOOP" });
    assert_eq!(commit_rule_fig8(&log2, 4, &[2, 2, 2], 2), 3); // Cam kết gián tiếp cả 1, 2!
    println!("Thi nghiem 4 OK: Cat xung dot chon loc, Quay lui nhanh & Luat Hinh 8.");
}
```

### Thí nghiệm 5: Hàng rào Đọc Tuyến tính `ReadIndex` Chặn Stale Read Khi Bị Cô lập

Thí nghiệm cuối mô phỏng một Leader vừa bị chia cắt khỏi đa số vẫn giữ vai trò `Leader` trong bộ nhớ, nhưng khi nhận yêu cầu đọc phải phát một vòng heartbeat `read_seq` xác nhận đa số: thiếu phản hồi quá bán, lệnh đọc bị từ chối sạch sẽ để tránh trả về dữ liệu cũ.

```rust
use std::collections::HashSet;

struct PartitionedLeader {
    id: u64,
    is_leader: bool,
    committed_cur_term: bool,
    read_seq: u64,
    acks: HashSet<u64>,
    val: &'static str,
}

impl PartitionedLeader {
    fn begin_read(&mut self) -> u64 {
        self.read_seq += 1;
        self.acks = HashSet::from([self.id]);
        self.read_seq
    }
    fn on_ack(&mut self, peer: u64, seq: u64) {
        if seq == self.read_seq { self.acks.insert(peer); }
    }
    fn complete_read(&self, quorum: usize) -> Result<&'static str, &'static str> {
        if !self.is_leader || !self.committed_cur_term { return Err("NotReadyLeader"); }
        if self.acks.len() < quorum { return Err("ReadQuorumNotVerified"); }
        Ok(self.val)
    }
}

fn main() {
    let mut leader = PartitionedLeader {
        id: 1, is_leader: true, committed_cur_term: true, read_seq: 0, acks: HashSet::new(), val: "1000",
    };
    // Khi bị cô lập cùng Node 2 (chỉ 2/5 nút nghe thấy nhau), ReadIndex chặn đọc cũ!
    let seq1 = leader.begin_read();
    leader.on_ack(2, seq1);
    assert_eq!(leader.complete_read(3), Err("ReadQuorumNotVerified"));

    // Khi nối lại mạng và nhận thêm ACK từ Node 3 (đủ 3/5), đọc thành công!
    let seq2 = leader.begin_read();
    leader.on_ack(2, seq2);
    leader.on_ack(3, seq2);
    assert_eq!(leader.complete_read(3), Ok("1000"));
    println!("Thi nghiem 5 OK: ReadIndex chan stale read o nhanh thieu so.");
}
```

> **Mã nguồn chuẩn thực hành đầy đủ ([`code/ch53/src/main.rs`](./code/ch53/src/main.rs))**: Hiện thực hóa trọn vẹn hệ thống bốn mô-đun `clock`, `cap`, `raft` và `cluster` bằng **100% Rust 2024 thuần `std` (`#![forbid(unsafe_code)]`, `0` `#[allow(dead_code)]`, `0` cảnh báo biên dịch, chạy tất định ở `0 ms` không `thread::sleep`)** kèm **26 unit tests** kiểm chứng toàn bộ bất biến an toàn.

---

### Giải phẫu Kiến trúc Crate `ch53` & các Bất biến Thiết kế

Toàn bộ mã nguồn [`code/ch53/src/main.rs`](./code/ch53/src/main.rs) được tổ chức thành bốn mô-đun có ranh giới trách nhiệm rành mạch (đồng thời tái xuất `RaftRole`, `LogEntry`, `RaftNode`, `quorum` và `max_crash_faults` ở gốc crate để giữ giao diện trực tiếp gọn gàng):

1. **Mô-đun `clock` (`LamportClock`, `VectorClock`, `CausalOrder`)**:
   - Đóng vai trò nền tảng thứ tự logic phi vật lý. `LamportClock` bảo đảm bất biến $a \rightarrow b \implies L(a) < L(b)$, trong khi `VectorClock` dùng `BTreeMap<u64, u64>` so sánh từng thành phần trên hợp khóa hai phía để phân tách bốn quan hệ `Before`, `After`, `Equal` và `Concurrent` (`lamport_and_vector_clock_detect_causality_and_concurrency`).
2. **Mô-đun `cap` (`ConsistencyMode`, `CapCluster`, `CapError`, `VersionedValue`, `ReadOutcome`, `WriteReceipt`)**:
   - Đối chiếu trực tiếp mô hình **CAP** và **PACELC** trên cùng một kịch bản cụm nhiều bản sao (`cap_cp_mode_rejects_minority_writes_and_preserves_consistency`, `cap_ap_mode_accepts_minority_writes_and_exposes_divergent_siblings`, `pacelc_tradeoff_shows_lower_latency_in_ap_when_unpartitioned`).
   - Hỗ trợ cắt đứt và hàn gắn mạng có chủ đích, theo dõi anh em xung đột đồng thời qua `detect_concurrent_siblings` và hợp nhất bằng `reconcile_lww` dựa trên bộ khóa `(lamport_ts, writer_id)` có gộp `VectorClock`.
   - Cung cấp công thức `quorum` và `max_crash_faults` chứng minh đặc tính giao nhau quá bán và lý do cụm số chẵn `N = 4` không tăng khả năng chịu lỗi so với `N = 3` (`quorum_and_even_cluster_fault_tolerance_bounds`).
3. **Mô-đun `raft` (`RaftNode`, `RaftRole`, `LogEntry`, `PersistentState`, `KvStateMachine`, `RaftError`, các kiểu RPC `RequestVote*`/`AppendEntries*`, `RaftMessage`)**:
   - Hiện thực hóa đầy đủ trạng thái Hình 2 của Raft, tách rành mạch `PersistentState` (`current_term`, `voted_for`, `log`) khỏi phần khả biến và hỗ trợ phục hồi nút qua `RaftNode::restore` (`crash_and_restart_preserves_voted_for_and_replays_kv_state_machine`).
   - Tích hợp `votes_received: HashSet<u64>` chặn đếm trùng phiếu bầu lặp trên mạng (`duplicate_vote_response_does_not_double_count_toward_quorum`), hạn chế bầu cử §5.4.1 (`election_rejects_candidate_with_stale_log_term_or_shorter_log`, `election_grants_vote_to_higher_last_log_term_even_if_shorter`), từ chối Leader lỗi thời (`stale_leader_with_lower_term_is_rejected`, `heartbeat_from_newer_term_clears_old_vote_and_demotes_candidate`).
   - Triển khai cắt xung đột chọn lọc tránh xóa nhầm bởi gói tin cũ (`stale_append_entries_does_not_truncate_committed_entries`, `conflicting_suffix_is_replaced_on_term_mismatch`), quay lui nhanh §5.3 qua `conflict_term`/`conflict_index` (`fast_log_backtracking_jumps_over_entire_conflicting_term`), quy tắc cam kết Hình 8 chỉ đếm bản sao thuộc nhiệm kỳ hiện tại (`commits_per_index_not_whole_log`, `figure_8_old_term_entry_not_committed_by_counting_replicas`), tự chèn `NOOP` khi thắng cử, và đọc tuyến tính qua hàng rào `ReadIndex` (`start_read_barrier` / `read_linearizable`, `deposed_partitioned_leader_cannot_serve_stale_linearizable_reads`).
4. **Mô-đun `cluster` (`SimulatedCluster`)**:
   - Điều phối toàn bộ nút trong `BTreeMap<u64, RaftNode>` và hàng đợi thông điệp tất định `VecDeque<RaftMessage>`, hỗ trợ tiêm sự cố chia cắt mạng (`partition` / `heal_partition`), nhân bản gói tin (`duplicate_next_message`), sập và khởi động lại nút (`crash_node` / `restart_node`).
   - Cung cấp bộ kiểm tra `check_invariants()` kiểm chứng đồng thời cả năm bất biến cốt lõi (**Election Safety**, **Log Bounds**, **Log Matching**, **State Machine Safety**, và **Leader Completeness**) qua hàng loạt sự cố dây chuyền (`cluster_elects_single_leader_and_replicates_kv_commands`, `split_brain_partition_blocks_minority_and_allows_majority_progress`, `cluster_heals_divergent_minority_and_converges_state_machine`, `invariants_hold_across_cascading_leader_failovers`, cùng bài kiểm thử đa luồng cô lập cho Unix `unix_threaded_cluster_observer_maintains_raft_invariants`).

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Khi cài đặt các bộ mô phỏng hệ phân tán, máy trạng thái Raft và bộ nhớ đệm nhật ký bằng Rust 2024, năm mã lỗi `rustc` dưới đây xuất hiện thường xuyên nhất do ràng buộc sở hữu (*Ownership*) và mượn độc quyền (*Aliasing XOR Mutability*):

| Mã lỗi `rustc` | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **E0506** | ``cannot assign to `node.current_term` because it is borrowed`` | Giữ tham chiếu bất biến trả về từ phương thức `&self` (mượn **toàn bộ** `RaftNode`) rồi cố gán vào một trường khác như `node.current_term += 1`. | Sao chép hoặc clone dữ liệu cần dùng ra biến cục bộ để kết thúc thời gian sống của tham chiếu trước khi ghi `current_term`. |
| **E0499** | ``cannot borrow `*nodes` as mutable more than once at a time`` | Mượn khả biến `nodes.get_mut(&leader_id)` và `nodes.get_mut(&peer_id)` đồng thời trên cùng một `BTreeMap` để truyền tin trực tiếp giữa hai nút. | Tách pha: bước 1 chỉ mượn Leader sinh thông điệp rồi nhả mượn; bước 2 mượn Follower xử lý; bước 3 mượn lại Leader nhận phản hồi (hoặc dùng hàng đợi `VecDeque`). |
| **E0382** | ``use of moved value: `entry` `` | Đẩy `entry: LogEntry` (không cài `Copy`) vào `log.push(entry)` rồi tiếp tục đọc `entry.index` ở dòng sau. | Đọc và lưu `let idx = entry.index;` (vì `u64` có `Copy`) trước khi di chuyển `entry` vào `log`, hoặc truyền `entry.clone()`. |
| **E0502** | ``cannot borrow `*log` as mutable because it is also borrowed as immutable`` | Vừa duyệt qua `for entry in log.iter()` (mượn bất biến `&Vec`) vừa gọi `log.truncate(cut)` (mượn khả biến `&mut Vec`) ở trong thân vòng lặp. | Quét tìm chỉ số cắt `conflict_idx: Option<usize>` trong vòng lặp bất biến, kết thúc vòng lặp rồi mới gọi `log.truncate(...)`. |
| **E0507** | ``cannot move out of `batch.entries` which is behind a shared reference`` | Nhận tham chiếu mượn `&AppendBatch` rồi cố di chuyển trường `batch.entries` (`Vec<LogEntry>`) sang một `Vec` đích khác. | Hoặc nhận `batch: AppendBatch` theo giá trị sở hữu toàn phần, hoặc gọi `target.extend_from_slice(&batch.entries)` / `.cloned()`. |

### Chẩn đoán Thực tế từ `rustc --edition 2024` Cho 5 Lỗi Kinh điển

Đoạn mã dưới đây (đặt trong khối ```` ```rust,ignore ```` vì cố tình chứa cả năm vi phạm để tái tạo chẩn đoán thực tế của trình biên dịch) mô phỏng lại chính xác các thao tác dễ vướng nhất khi viết động cơ đồng thuận Raft bằng Rust:

```rust,ignore
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub struct LogEntry {
    pub term: u64,
    pub index: u64,
    pub command: String,
}

pub struct RaftDemoNode {
    pub current_term: u64,
    pub log: Vec<LogEntry>,
}

impl RaftDemoNode {
    pub fn last_command(&self) -> Option<&String> {
        self.log.last().map(|e| &e.command)
    }
}

// 1. E0506: Phương thức `&self` mượn toàn bộ struct -> chặn sửa `current_term`
pub fn step_term_broken(node: &mut RaftDemoNode) {
    let last_cmd = node.last_command();
    node.current_term += 1;
    println!("Lệnh cuối: {:?}", last_cmd);
}

// 2. E0499: Mượn khả biến `nodes` hai lần cùng lúc khi chuyển phát RPC giữa Leader và Follower
pub fn deliver_broken(nodes: &mut BTreeMap<u64, RaftDemoNode>, leader_id: u64, peer_id: u64) {
    let leader = nodes.get_mut(&leader_id).unwrap();
    let follower = nodes.get_mut(&peer_id).unwrap();
    follower.current_term = leader.current_term;
}

// 3. E0382: Đọc trường của `entry` sau khi đã Move vào `log.push`
pub fn append_and_log_broken(log: &mut Vec<LogEntry>, entry: LogEntry) -> u64 {
    log.push(entry);
    entry.index
}

// 4. E0502: Vừa mượn bất biến `&log` để quét xung đột vừa gọi `log.truncate`
pub fn truncate_conflict_broken(log: &mut Vec<LogEntry>, leader_term: u64) {
    for entry in log.iter() {
        if entry.term != leader_term {
            let cut = entry.index as usize - 1;
            log.truncate(cut);
        }
    }
}

// 5. E0507: Di chuyển `Vec<LogEntry>` ra khỏi tham chiếu mượn `&AppendBatch`
pub struct AppendBatch {
    pub entries: Vec<LogEntry>,
}

pub fn take_entries_broken(batch: &AppendBatch, target: &mut Vec<LogEntry>) {
    target.extend(batch.entries);
}
```

Khi chạy `rustc --edition 2024 --crate-type lib ch53_diag.rs`, trình biên dịch xuất ra nguyên văn thông báo chẩn đoán sau:

```text
error[E0506]: cannot assign to `node.current_term` because it is borrowed
  --> ch53_diag.rs:24:5
   |
23 |     let last_cmd = node.last_command();
   |                    ---- `node.current_term` is borrowed here
24 |     node.current_term += 1;
   |     ^^^^^^^^^^^^^^^^^^^^^^ `node.current_term` is assigned to here but it was already borrowed
25 |     println!("Lệnh cuối: {:?}", last_cmd);
   |                                 -------- borrow later used here

error[E0499]: cannot borrow `*nodes` as mutable more than once at a time
  --> ch53_diag.rs:31:20
   |
30 |     let leader = nodes.get_mut(&leader_id).unwrap();
   |                  ----- first mutable borrow occurs here
31 |     let follower = nodes.get_mut(&peer_id).unwrap();
   |                    ^^^^^ second mutable borrow occurs here
32 |     follower.current_term = leader.current_term;
   |                             ------------------- first borrow later used here

error[E0382]: use of moved value: `entry`
  --> ch53_diag.rs:38:5
   |
36 | pub fn append_and_log_broken(log: &mut Vec<LogEntry>, entry: LogEntry) -...
   |                                                       ----- move occurs because `entry` has type `LogEntry`, which does not implement the `Copy` trait
37 |     log.push(entry);
   |              ----- value moved here
38 |     entry.index
   |     ^^^^^^^^^^^ value used here after move
   |
help: consider cloning the value if the performance cost is acceptable
   |
37 |     log.push(entry.clone());
   |                   ++++++++

error[E0502]: cannot borrow `*log` as mutable because it is also borrowed as immutable
  --> ch53_diag.rs:46:13
   |
43 |       for entry in log.iter() {
   |       -            ----------
   |       |            |
   |       |            immutable borrow occurs here
   |  _____|            immutable borrow later used here
   | |
44 | |         if entry.term != leader_term {
45 | |             let cut = entry.index as usize - 1;
46 | |             log.truncate(cut);
   | |             ^^^^^^^^^^^^^^^^^ mutable borrow occurs here
47 | |         }
48 | |     }
   | |_____- this for loop borrows `*log` immutably, preventing mutation within its body
   |
   = help: consider using an index-based loop instead, or collecting modifications into a separate collection

error[E0507]: cannot move out of `batch.entries` which is behind a shared reference
  --> ch53_diag.rs:57:19
   |
57 |     target.extend(batch.entries);
   |                   ^^^^^^^^^^^^^ move occurs because `batch.entries` has type `Vec<LogEntry>`, which does not implement the `Copy` trait
   |
help: consider cloning the value if the performance cost is acceptable
   |
57 |     target.extend(batch.entries.clone());
   |                                ++++++++

error: aborting due to 5 previous errors

Some errors have detailed explanations: E0382, E0499, E0502, E0506, E0507.
For more information about an error, try `rustc --explain E0382`.
```

Phiên bản đã sửa trọn vẹn cả năm lỗi trên theo chuẩn Rust 2024 biên dịch sạch sẽ không một cảnh báo:

```rust
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub struct LogEntry {
    pub term: u64,
    pub index: u64,
    pub command: String,
}

pub struct RaftDemoNode {
    pub current_term: u64,
    pub log: Vec<LogEntry>,
}

impl RaftDemoNode {
    pub fn last_command(&self) -> Option<&String> {
        self.log.last().map(|e| &e.command)
    }
}

// 1. Khắc phục E0506: clone dữ liệu ra biến riêng để giải phóng mượn `&node`
pub fn step_term_fixed(node: &mut RaftDemoNode) {
    let last_cmd = node.last_command().cloned();
    node.current_term += 1;
    let _ = last_cmd;
}

// 2. Khắc phục E0499: đọc giá trị cần truyền ra trước, rồi mới mượn nút nhận
pub fn deliver_fixed(nodes: &mut BTreeMap<u64, RaftDemoNode>, leader_id: u64, peer_id: u64) {
    let leader_term = match nodes.get(&leader_id) {
        Some(leader) => leader.current_term,
        None => return,
    };
    if let Some(follower) = nodes.get_mut(&peer_id) {
        follower.current_term = leader_term;
    }
}

// 3. Khắc phục E0382: sao chép trường `u64` (Copy) trước khi di chuyển `entry` vào Vec
pub fn append_and_log_fixed(log: &mut Vec<LogEntry>, entry: LogEntry) -> u64 {
    let idx = entry.index;
    log.push(entry);
    idx
}

// 4. Khắc phục E0502: tách bước tìm chỉ số cắt khỏi bước sửa `log.truncate`
pub fn truncate_conflict_fixed(log: &mut Vec<LogEntry>, leader_term: u64) {
    let cut_pos = log
        .iter()
        .position(|entry| entry.term != leader_term);
    if let Some(pos) = cut_pos {
        log.truncate(pos);
    }
}

// 5. Khắc phục E0507: mượn lát cắt `&[LogEntry]` kết hợp `.cloned()` thay vì Move qua `&`
pub struct AppendBatch {
    pub entries: Vec<LogEntry>,
}

pub fn take_entries_fixed(batch: &AppendBatch, target: &mut Vec<LogEntry>) {
    target.extend(batch.entries.iter().cloned());
}
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ

1. **Vật lý Mạng, Đồng hồ Logic & FLP**: Không thể dùng đồng hồ vật lý `NTP` để sắp thứ tự giao dịch vì hiện tượng trôi lệch và bước nhảy ngược; `LamportClock` bảo toàn quan hệ nhân–quả còn `VectorClock` phát hiện rành mạch các bản ghi xung đột đồng thời (`Concurrent`). Do định lý bất khả thi FLP, mọi thuật toán đồng thuận thực tế giữ tuyệt đối **Tính An toàn (`Safety`)** dưới mạng bất đồng bộ và dựa vào đồng bộ từng phần cộng thời gian chờ lệch pha để đạt **Tính Sống (`Liveness`)**.
2. **Định lý CAP, PACELC & Toán học Quorum**: Khi mạng đứt gãy (`P`), hệ phân tán phải chọn bảo toàn **Nhất quán tuyến tính (`CP`)** hoặc **Sẵn sàng (`AP`)**; khi mạng bình thường (`E`), hệ tiếp tục đánh đổi giữa **Độ trễ (`L`)** và **Nhất quán (`C`)**. Nhờ tính giao nhau quá bán $\lvert Q_1 \rvert + \lvert Q_2 \rvert > N$, mọi cụm Raft đều dùng số nút lẻ (`3`, `5`, `7`) để tránh lãng phí nút thứ tư hoặc bế tắc chia đôi đối xứng.
3. **Bầu cử Raft, Lưu bền vững & Hạn chế Nhật ký**: Phải lưu bền vững `current_term`, `voted_for` và `log` trước khi trả lời RPC; phải dùng `HashSet<u64>` chống đếm trùng phiếu bầu lặp; và phải so sánh `(last_log_term, last_log_index)` ở `RequestVote` để bảo đảm mọi Leader mới đắc cử đều giữ toàn bộ bản ghi đã cam kết.
4. **Sao chép Nhật ký, Quay lui nhanh & Luật Hình 8**: Chỉ cắt nhật ký trên Follower tại vị trí có xung đột khác `term` (tuyệt đối không cắt mù quáng trước khi kiểm tra); dùng `(conflict_term, conflict_index)` để nhảy qua cả nhiệm kỳ lệch chỉ trong một lượt RTT; và **chỉ nâng `commit_index` bằng đếm bản sao cho bản ghi thuộc nhiệm kỳ hiện tại** (nhờ chèn `NOOP` khi nhậm chức).
5. **Đọc Tuyến tính `ReadIndex` & Kiến trúc Rust An toàn**: Leader bị cô lập sang nhánh thiểu số vẫn giữ cờ `Leader` trên RAM — bắt buộc phải vượt qua vòng xác nhận đa số heartbeat `ReadIndex` mới được trả lời `GET`. Thiết kế máy trạng thái thuần túy kết hợp hàng đợi thông điệp `VecDeque` trên `BTreeMap` giúp kiểm thử toàn bộ sự cố phân tách, lặp gói và sập nút tất định trong `0 ms` với `#![forbid(unsafe_code)]`.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Phân tích Hình học Quorum & Chặn Não đôi `SplitBrainGuard`)**:
   Sử dụng `quorum`, `max_crash_faults`, `raft::{RaftNode, RaftRole}` của crate `ch53` để xây dựng hàm phân tích và mô phỏng chia cắt cụm:
   - Viết struct `pub struct SplitBrainReport { pub total_nodes: usize, pub quorum_size: usize, pub max_faults: usize, pub group_a_has_quorum: bool, pub group_b_has_quorum: bool }` và hàm `pub fn analyze_partition_split(total_nodes: usize, group_a_size: usize, group_b_size: usize) -> Result<SplitBrainReport, &'static str>` kiểm chứng điều kiện biên `total_nodes > 0 && group_a_size + group_b_size == total_nodes`.
   - Viết hàm `pub fn elect_within_subcluster(all_ids: &[u64], subcluster_ids: &[u64]) -> Option<u64>` tạo các `RaftNode::with_cluster`, cho nút đầu tiên trong `subcluster_ids` gọi `start_election()`, chỉ cho các nút nằm trong `subcluster_ids` bỏ phiếu qua `step_request_vote` và trả về `Some(leader_id)` nếu nó đắc cử thành `RaftRole::Leader`, ngược lại trả về `None`.
   - Viết `#[test]` kiểm chứng cả ba trường hợp: (a) cụm `5` nút cắt thành `{1, 2}` và `{3, 4, 5}` thì chỉ `{3, 4, 5}` bầu được Leader; (b) cụm `4` nút cắt đôi `{1, 2}` và `{3, 4}` thì **cả hai phía đều thất bại** (`None`); (c) không bao giờ tồn tại hai nhánh cùng có `has_quorum == true`.

2. **Bài tập 2 (Trung bình — Bộ đồng bộ Nhật ký Chịu gói Trễ `sync_follower_safely`)**:
   Xây dựng hàm đồng bộ nhật ký giữa một `RaftNode` Leader và một `RaftNode` Follower bằng chính API của `raft` trong crate `ch53`:
   - Viết hàm `pub fn find_match_prefix_len(leader_log: &[raft::LogEntry], follower_log: &[raft::LogEntry]) -> usize` xác định độ dài tiền tố chung dài nhất mà hai nhật ký khớp từng `(index, term)` liên tiếp nhau từ đầu.
   - Viết hàm `pub fn sync_follower_once(leader: &mut raft::RaftNode, follower: &mut raft::RaftNode) -> bool` dùng `find_match_prefix_len` để tính `(prev_log_index, prev_log_term, entries)`, gọi `follower.handle_append_entries(...)` và cập nhật `leader.record_replication(follower.node_id, follower.last_log_index())` cùng `leader.advance_commit_index(leader.total_nodes)` khi thành công.
   - Viết `#[test]` chứng minh đồng thời ba tính chất: (a) Follower thiếu bản ghi bắt kịp toàn bộ nhật ký và máy trạng thái của Leader; (b) Follower mang nhánh rác ở nhiệm kỳ cũ khác `term` tự động cắt bỏ phần xung đột và hội tụ về Leader; (c) một lời gọi `follower.handle_append_entries(...)` muộn màng từ gói tin cũ ít bản ghi hơn **không được phép** làm mất các bản ghi mới hơn đã cam kết.

3. **Bài tập 3 (Nâng cao — Bộ định tuyến KV Tuyến tính Chống Đọc Cũ `LinearizableKvRouter`)**:
   Kết hợp mô-đun `cluster::SimulatedCluster` và `raft::RaftError` của crate `ch53` để xây dựng một cổng truy cập KV tuyến tính:
   - Định nghĩa `pub struct LinearizableKvRouter { cluster: cluster::SimulatedCluster }`.
   - Cài đặt `pub fn new(node_ids: &[u64]) -> Result<Self, raft::RaftError>` khởi tạo cụm và chạy `tick` cho tới khi có Leader ổn định; `pub fn put(&mut self, key: &str, value: &str) -> Result<(u64, u64), raft::RaftError>`, `pub fn delete(&mut self, key: &str) -> Result<(u64, u64), raft::RaftError>`, `pub fn get_linearizable(&mut self, node_id: u64, key: &str) -> Result<Option<String>, raft::RaftError>` (gọi `verify_linearizable_read`), và `pub fn cluster(&self) -> &cluster::SimulatedCluster` / `pub fn cluster_mut(&mut self) -> &mut cluster::SimulatedCluster`.
   - Viết `#[test]` thực hiện kịch bản sản xuất trọn vẹn: ghi `SET alice 1000`, xác nhận đọc tuyến tính thành công qua Leader `L1`; cô lập `L1` cùng `1` nút khác vào nhánh thiểu số `2/5`; chứng minh `get_linearizable(L1, "alice")` trả về `Err(RaftError::ReadQuorumNotVerified { .. })` (chặn đọc cũ!); chạy `tick` để nhánh đa số `3/5` bầu `L2` mới, ghi `SET alice 2500` và `DEL temp`; hàn gắn mạng, kiểm tra `get_linearizable(L2, "alice") == Ok(Some("2500"))` và `cluster().check_invariants().is_ok()` trên toàn cụm.

---

### Gợi ý & Lời giải

<details>
<summary><b>Bài tập 1 — Gợi ý</b></summary>

Dùng `quorum(total_nodes)` và `max_crash_faults(total_nodes)` của gốc crate `ch53`. Trong `elect_within_subcluster`, khởi tạo `BTreeMap<u64, raft::RaftNode>` qua `raft::RaftNode::with_cluster(id, all_ids)`, lấy thông điệp từ `start_election()`, chỉ chuyển tiếp tới các nút thuộc `subcluster_ids`, gom `step_request_vote_response` rồi kiểm tra `role == raft::RaftRole::Leader`.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
use std::collections::BTreeMap;

/// Báo cáo phân tích khả năng bầu cử của hai phân mảnh sau sự cố đứt mạng.
#[derive(Debug, PartialEq, Eq)]
pub struct SplitBrainReport {
    pub total_nodes: usize,
    pub quorum_size: usize,
    pub max_faults: usize,
    pub group_a_has_quorum: bool,
    pub group_b_has_quorum: bool,
}

pub fn analyze_partition_split(
    total_nodes: usize,
    group_a_size: usize,
    group_b_size: usize,
) -> Result<SplitBrainReport, &'static str> {
    if total_nodes == 0 || group_a_size + group_b_size != total_nodes {
        return Err("Kích thước các phân mảnh phải cộng lại đúng bằng tổng số nút");
    }
    let q = quorum(total_nodes);
    Ok(SplitBrainReport {
        total_nodes,
        quorum_size: q,
        max_faults: max_crash_faults(total_nodes),
        group_a_has_quorum: group_a_size >= q,
        group_b_has_quorum: group_b_size >= q,
    })
}

pub fn elect_within_subcluster(all_ids: &[u64], subcluster_ids: &[u64]) -> Option<u64> {
    let candidate_id = *subcluster_ids.first()?;
    let mut nodes: BTreeMap<u64, raft::RaftNode> = all_ids
        .iter()
        .map(|&id| (id, raft::RaftNode::with_cluster(id, all_ids).unwrap()))
        .collect();

    let out_msgs = nodes.get_mut(&candidate_id)?.start_election();
    for msg in out_msgs {
        if let raft::RaftMessage::RequestVote { to, req, .. } = msg
            && subcluster_ids.contains(&to)
        {
            let resp = nodes.get_mut(&to).unwrap().step_request_vote(req);
            let _ = nodes
                .get_mut(&candidate_id)
                .unwrap()
                .step_request_vote_response(resp);
        }
    }

    let cand = &nodes[&candidate_id];
    (cand.role == raft::RaftRole::Leader).then_some(candidate_id)
}

#[test]
fn partition_split_never_produces_two_leaders() {
    // 1. Cụm 5 nút cắt thành 2 + 3: chỉ nhánh đa số 3 nút đạt quorum
    let r5 = analyze_partition_split(5, 2, 3).unwrap();
    assert_eq!((r5.quorum_size, r5.max_faults), (3, 2));
    assert!(!r5.group_a_has_quorum);
    assert!(r5.group_b_has_quorum);
    assert_eq!(elect_within_subcluster(&[1, 2, 3, 4, 5], &[1, 2]), None);
    assert_eq!(elect_within_subcluster(&[1, 2, 3, 4, 5], &[3, 4, 5]), Some(3));

    // 2. Cụm số chẵn 4 nút cắt đôi 2 + 2: cả hai nhánh đều mất quyền bầu!
    let r4 = analyze_partition_split(4, 2, 2).unwrap();
    assert_eq!((r4.quorum_size, r4.max_faults), (3, 1));
    assert!(!r4.group_a_has_quorum);
    assert!(!r4.group_b_has_quorum);
    assert_eq!(elect_within_subcluster(&[1, 2, 3, 4], &[1, 2]), None);
    assert_eq!(elect_within_subcluster(&[1, 2, 3, 4], &[3, 4]), None);
}
```

Đoạn mã trên chứng minh cả về mặt tổ hợp lẫn hành vi thực tế của `RaftNode`: do $\lfloor N/2 \rfloor + 1$ đòi hỏi nhiều hơn một nửa tổng số nút toàn cụm, không bao giờ có hai tập rời nhau cùng đạt `quorum` (*không bao giờ xảy ra Split-Brain*). Đồng thời, trường hợp cụm `N = 4` cắt `2 + 2` minh họa lý do thực tế các hệ thống phân tán chuẩn mực luôn ưu tiên số nút lẻ (`3, 5, 7`) thay vì số nút chẵn.
</details>

<details>
<summary><b>Bài tập 2 — Gợi ý</b></summary>

Trong `find_match_prefix_len`, dùng vòng lặp kiểm tra `leader_log[i].index == follower_log[i].index && leader_log[i].term == follower_log[i].term`. Trong `sync_follower_once`, tính `prev_idx = match_len as u64`, `prev_term = if prev_idx == 0 { 0 } else { leader.log[match_len - 1].term }`, rồi truyền `&leader.log[match_len..]` vào `follower.handle_append_entries(...)`.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
/// Tìm độ dài tiền tố dài nhất khớp nhau cả `index` lẫn `term` giữa Leader và Follower.
pub fn find_match_prefix_len(
    leader_log: &[raft::LogEntry],
    follower_log: &[raft::LogEntry],
) -> usize {
    let mut matched = 0;
    while matched < leader_log.len()
        && matched < follower_log.len()
        && leader_log[matched].index == follower_log[matched].index
        && leader_log[matched].term == follower_log[matched].term
    {
        matched += 1;
    }
    matched
}

/// Đồng bộ nhật ký từ `leader` sang `follower`, cập nhật `match_index` và `commit_index`.
pub fn sync_follower_once(
    leader: &mut raft::RaftNode,
    follower: &mut raft::RaftNode,
) -> bool {
    let prefix = find_match_prefix_len(&leader.log, &follower.log);
    let prev_idx = prefix as u64;
    let prev_term = if prefix == 0 {
        0
    } else {
        leader.log[prefix - 1].term
    };
    let tail = &leader.log[prefix..];
    let ok = follower.handle_append_entries(
        leader.current_term,
        prev_idx,
        prev_term,
        tail,
        leader.commit_index,
    );
    if ok {
        leader.record_replication(follower.node_id, follower.last_log_index());
        leader.advance_commit_index(leader.total_nodes);
        leader.apply_committed();
    }
    ok
}

#[test]
fn sync_follower_heals_lag_conflict_and_ignores_stale_patch() {
    let mut leader = raft::RaftNode::with_cluster(1, &[1, 2, 3]).unwrap();
    leader.handle_election_timeout(3);
    leader.receive_vote(2, true, 3);
    assert_eq!(leader.role, raft::RaftRole::Leader);
    let _ = leader.append_client_command("SET x 10").unwrap();
    let _ = leader.append_client_command("SET y 20").unwrap();

    // Follower 2 có 1 bản ghi khớp + 2 bản ghi xung đột ở nhiệm kỳ cũ
    let mut follower = raft::RaftNode::with_cluster(2, &[1, 2, 3]).unwrap();
    follower.log = vec![
        leader.log[0].clone(),
        raft::LogEntry { term: 9, index: 2, command: "SET x 999".to_string() },
    ];

    assert!(sync_follower_once(&mut leader, &mut follower));
    // Sau một lượt đồng bộ nữa để lan truyền `leader_commit` mới nhất:
    assert!(sync_follower_once(&mut leader, &mut follower));
    assert_eq!(follower.log, leader.log);
    assert_eq!(follower.state_machine.get("x"), Some("10"));
    assert_eq!(follower.state_machine.get("y"), Some("20"));

    // Một gói tin trễ chỉ chứa bản ghi đầu không được xóa mất bản ghi sau
    let committed_before = follower.commit_index;
    assert!(follower.handle_append_entries(
        leader.current_term,
        0,
        0,
        &leader.log[..1],
        1,
    ));
    assert_eq!(follower.log.len(), leader.log.len());
    assert_eq!(follower.commit_index, committed_before);
}
```

Nhờ kết hợp kiểm tra điểm neo `(prev_log_index, prev_log_term)` với cơ chế cắt chọn lọc chỉ khi phát hiện `existing.term != entry.term` bên trong `RaftNode::handle_append_entries`, Follower vừa tự động sửa được phần đuôi lệch của Leader cũ vừa tuyệt đối miễn nhiễm trước các gói tin cũ bay trễ qua mạng không theo thứ tự.
</details>

<details>
<summary><b>Bài tập 3 — Gợi ý</b></summary>

Bên trong `LinearizableKvRouter::new`, gọi `SimulatedCluster::new(node_ids)?` rồi lặp `cluster.tick(1)` tối đa vài chục nhịp tới khi `cluster.current_leader().is_some()`. Các phương thức `put`/`delete` gọi `self.cluster.submit_command(&format!(...))`, rồi xác nhận `check_invariants()`. Trong `get_linearizable`, gọi trực tiếp `self.cluster.verify_linearizable_read(node_id, key)`.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
/// Bộ định tuyến đọc/ghi KV tuyến tính có bảo vệ ReadIndex chống đọc cũ.
pub struct LinearizableKvRouter {
    cluster: cluster::SimulatedCluster,
}

impl LinearizableKvRouter {
    pub fn new(node_ids: &[u64]) -> Result<Self, raft::RaftError> {
        let mut cluster = cluster::SimulatedCluster::new(node_ids)?;
        for _ in 0..40 {
            if cluster.current_leader().is_some() {
                break;
            }
            cluster.tick(1);
        }
        if cluster.current_leader().is_none() {
            return Err(raft::RaftError::NotLeader { leader_hint: None });
        }
        Ok(Self { cluster })
    }

    pub fn put(&mut self, key: &str, value: &str) -> Result<(u64, u64), raft::RaftError> {
        let res = self.cluster.submit_command(&format!("SET {key} {value}"))?;
        Ok(res)
    }

    pub fn delete(&mut self, key: &str) -> Result<(u64, u64), raft::RaftError> {
        let res = self.cluster.submit_command(&format!("DEL {key}"))?;
        Ok(res)
    }

    pub fn get_linearizable(
        &mut self,
        node_id: u64,
        key: &str,
    ) -> Result<Option<String>, raft::RaftError> {
        self.cluster.verify_linearizable_read(node_id, key)
    }

    pub fn cluster(&self) -> &cluster::SimulatedCluster {
        &self.cluster
    }

    pub fn cluster_mut(&mut self) -> &mut cluster::SimulatedCluster {
        &mut self.cluster
    }
}

#[test]
fn linearizable_router_blocks_stale_reads_and_converges_after_partition() {
    let ids = [1, 2, 3, 4, 5];
    let mut router = LinearizableKvRouter::new(&ids).unwrap();
    let (l1, _) = router.put("alice", "1000").unwrap();
    let _ = router.put("temp", "draft").unwrap();
    assert_eq!(
        router.get_linearizable(l1, "alice").unwrap(),
        Some("1000".to_string())
    );

    // Đẩy Leader cũ L1 cùng một bạn đồng hành vào nhánh thiểu số 2/5
    let partner = ids.iter().copied().find(|&id| id != l1).unwrap();
    let minority = [l1, partner];
    let majority: Vec<u64> = ids
        .iter()
        .copied()
        .filter(|id| !minority.contains(id))
        .collect();
    router.cluster_mut().partition(&minority, &majority);

    // L1 bị cô lập dù vẫn mang cờ Leader cũng BẮT BUỘC bị từ chối khi đọc
    assert!(matches!(
        router.get_linearizable(l1, "alice"),
        Err(raft::RaftError::ReadQuorumNotVerified {
            acks: 2,
            required: 3
        })
    ));

    // Nhánh đa số 3/5 bầu Leader mới L2 và cập nhật dữ liệu mới
    router.cluster_mut().tick(25);
    let (l2, _) = router.put("alice", "2500").unwrap();
    assert_ne!(l1, l2);
    assert!(majority.contains(&l2));
    let _ = router.delete("temp").unwrap();
    assert_eq!(
        router.get_linearizable(l2, "alice").unwrap(),
        Some("2500".to_string())
    );
    assert_eq!(router.get_linearizable(l2, "temp").unwrap(), None);

    // Nối lại mạng -> toàn bộ 5 nút đồng bộ hoàn toàn và đạt 5 bất biến an toàn
    router.cluster_mut().heal_partition();
    router.cluster_mut().tick(10);
    router.cluster().check_invariants().unwrap();
    for id in ids {
        let sm = &router.cluster().node(id).unwrap().state_machine;
        assert_eq!(sm.get("alice"), Some("2500"));
        assert_eq!(sm.get("temp"), None);
    }
}
```

Bộ định tuyến `LinearizableKvRouter` hợp nhất đầy đủ tính năng cốt lõi của một kho lưu trữ khóa–giá trị chuẩn `CP/EC` xây dựng trên Raft: mọi lệnh ghi chỉ hoàn tất sau khi sao chép quá bán và cam kết theo đúng quy tắc Hình 8, trong khi mọi lệnh đọc tuyến tính phải đi qua hàng rào heartbeat `ReadIndex` để đóng kín cửa sổ đọc cũ khi mạng chia cắt Leader cũ sang nhánh thiểu số.
</details>

---

## Tài liệu gốc & Đọc thêm

1. Diego Ongaro & John Ousterhout — *In Search of an Understandable Consensus Algorithm (Raft)* (USENIX ATC, 2014).
2. Seth Gilbert & Nancy Lynch — *Brewer's Conjecture and the Feasibility of Consistent, Available, Partition-Tolerant Web Services* (ACM SIGACT News, 2002 — Định lý CAP).
3. Luca Palmieri — *Zero To Production In Rust* (2022) & *Tokio Asynchronous Runtime Architecture* (<https://tokio.rs/tokio/tutorial>).
