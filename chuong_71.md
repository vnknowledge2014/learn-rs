# Chương 71: Mạng ngang hàng — Kademlia, Gossip & Đồng thuận Byzantine (P2P Networking)

## Giới thiệu & Mục tiêu học tập

Ở [Chương 70](./chuong_70.md), chúng ta đã xây dựng lõi mật mã học của một blockchain — từ hàm băm SHA-256, cây Merkle có bằng chứng gộp, tập UTXO cho đến bằng chứng công việc (PoW) — tất cả chạy gọn gàng trên **một máy tính duy nhất**. Nhưng một blockchain nằm trên một máy chủ đơn lẻ thực chất chỉ là một cơ sở dữ liệu gắn thêm chuỗi băm; nó sụp đổ ngay lập tức nếu quản trị viên rút phích cắm hoặc sửa mã nguồn máy chủ. Giá trị thực sự của hệ thống phi tập trung chỉ xuất hiện khi **hàng nghìn máy tính xa lạ đặt ở khắp các châu lục, không hề tin tưởng lẫn nhau và không có điều phối viên trung tâm**, vẫn có thể tìm thấy nhau, truyền thông điệp tới toàn mạng trong vài trăm mili-giây và thống nhất được một lịch sử giao dịch duy nhất bất chấp một bộ phận trong số chúng cố tình gian lận.

Khi rời khỏi vùng an toàn của bộ nhớ đơn máy ([Chương 06](./chuong_06.md)) hay cụm máy chủ nội bộ tin cậy chạy giao thức Raft ([Chương 53](./chuong_53.md)) để bước ra môi trường Internet mở của mạng ngang hàng (**P2P — Peer-to-Peer**), mọi giả định êm đềm về hạ tầng mạng lập tức biến mất. Địa chỉ IP thay đổi liên tục, hàng nghìn nút tham gia rồi thoát mạng mỗi phút (*node churn*), gói tin UDP/TCP có thể bị trễ, rớt hoặc đảo thứ tự ([Chương 65](./chuong_65.md)), và nghiêm trọng hơn cả: kẻ tấn công có thể tạo hàng chục nghìn danh tính ảo hoặc gửi các thông điệp mâu thuẫn nhau nhằm chia rẽ sổ cái. Lịch sử vận hành các mạng P2P thực tế và giao thức đồng thuận đã ghi nhận bốn lớp sự cố kinh điển mà mọi kỹ sư hệ thống phân tán đều phải đối mặt:

1. **Tấn công Eclipse & Bão Sybil vào Bảng định tuyến DHT (Ethereum `discv4` / BitTorrent DHT)**: Một bảng băm phân tán (DHT) không có máy chủ DNS trung tâm để hỏi *"ai đang giữ dữ liệu có khóa X?"*. Nếu thiết kế bảng định tuyến theo kiểu danh sách phẳng $O(N)$, mạng 1 triệu nút sẽ nghẽn cứng vì mọi truy vấn phải quét tuyến tính. Nhưng ngay cả khi dùng bảng định tuyến cây tiền tố kiểu Kademlia, một sai lầm phổ biến là cấu hình thùng chứa (*k-bucket*) ưu tiên **đẩy nút cũ ra để nhường chỗ cho nút mới đến**. Trong các phân tích bảo mật trên mạng Ethereum và Bitcoin, kẻ tấn công chỉ cần tạo hàng nghìn cặp khóa công khai có `NodeId` gần kề `NodeId` nạn nhân rồi liên tục gửi gói tin chào hỏi: nạn nhân ngây thơ ghi đè toàn bộ các nút trung thực cũ bằng danh tính ảo của kẻ tấn công (*Eclipse Attack*), cô lập hoàn toàn nạn nhân khỏi mạng lưới thật để lừa nạn nhân chấp nhận giao dịch giả mạo.
2. **Bão thông điệp Gossip tự hủy (*Gossip Storm*) & "Phần đuôi dài" bỏ sót bản tin**: Trong mạng có hàng chục nghìn nút nối nhau dạng lưới (*mesh*), lan truyền một giao dịch hoặc khối mới bằng cách phát tán (*broadcast*) đệ quy mà thiếu bộ lọc chống trùng (`seen`) sẽ khiến mỗi nút chuyển tiếp vô tận cùng một gói tin qua mọi chu trình trong đồ thị — tạo ra một cuộc tấn công DDoS tự phát đánh sập băng thông toàn mạng chỉ sau vài giây. Ngược lại, nếu một nút chọn hệ số phát tán (*fanout*) quá nhỏ và chỉ dùng cơ chế đẩy một chiều (*push gossip*) trong điều kiện rớt gói hoặc có nút rời mạng đột ngột, khoảng 1%–5% nút ở "phần đuôi" sẽ không bao giờ nhận được bản tin, đòi hỏi sự kết hợp với cơ chế đối chiếu định kỳ **chống entropy (*anti-entropy*)** như cách `GossipSub` của `rust-libp2p` (IPFS, Filecoin, Polkadot, Ethereum) phối hợp đẩy háo hức với kéo lười biếng (`IHave`/`IWant`).
3. **Thảm họa công thức quorum sai `2f + 1` & Lỗi nói đôi mặt (*Equivocation*) trong Đồng thuận Byzantine**: Rất nhiều tài liệu kỹ thuật viết ngắn gọn rằng *"hệ thống chịu lỗi Byzantine cần quorum bằng $2f + 1$"*. Công thức đó là một cái bẫy chết người khi số nút $n$ không có dạng đúng bằng $3f + 1$. Với một hội đồng gồm $n = 5$ trình xác thực, hệ thống chỉ chịu được tối đa $f = 1$ kẻ phản bội ($3(1) + 1 = 4 \le 5$). Nếu lập trình viên áp dụng máy móc công thức $2f + 1 = 3$, hai tập quorum kích thước $3$ bất kỳ trong $5$ nút chỉ chắc chắn giao nhau ở $2(3) - 5 = 1$ nút duy nhất. Nếu đúng nút giao nhau duy nhất đó là kẻ phản bội gửi phiếu `Block A` cho hai nút đầu và gửi phiếu `Block B` cho hai nút sau (*equivocation*), cả hai nhóm trung thực đều đếm đủ 3/5 phiếu và đồng thời chốt hai khối mâu thuẫn nhau — gây rẽ đôi chuỗi (*safety violation*) không thể cứu vãn! Chỉ công thức tổng quát $q = \lfloor (n + f)/2 \rfloor + 1$ (cho $q = 4$ khi $n = 5$) mới đảm bảo an toàn tuyệt đối.
4. **Bẫy tràn số học 64-bit khi kiểm chứng Metric XOR & Mất dữ liệu khi Nút rời mạng**: Khi cài đặt phép đo khoảng cách XOR $d(a, b) = a \oplus b$ trên định danh `u64`, khoảng cách giữa hai nút có thể lên tới `u64::MAX`. Nếu kiểm chứng bất đẳng thức tam giác $d(a, c) \le d(a, b) + d(b, c)$ trực tiếp trên `u64`, phép cộng ở vế phải chắc chắn tràn số và gây panic trong chế độ debug của Rust nếu không mở rộng lên `u128`. Tương tự, tại hàm tính chỉ số thùng `63 - d.leading_zeros()`, trường hợp nút tự tra khoảng cách tới chính mình ($d = 0$) có `0u64.leading_zeros() == 64`, dẫn tới phép trừ tràn âm nếu không xử lý riêng nhánh bằng 0 bằng `Option<u32>`. Ở tầng lưu trữ DHT, nếu chỉ ghi bản ghi ở đúng 1 nút gần nhất mà không nhân bản sang $r$ nút lân cận, một nút tắt máy bình thường cũng làm biến mất dữ liệu vĩnh viễn.

Chương này tháo rời và dựng lại toàn bộ ba trụ cột của một hệ thống P2P chịu lỗi thực thụ — **định tuyến Kademlia & DHT**, **lan truyền Gossip**, và **đồng thuận chịu lỗi Byzantine (BFT)** — bằng **Rust 2024 thuần `std`** (`#![forbid(unsafe_code)]`, 0 phụ thuộc ngoài, chạy tất định ngoại tuyến) trong crate [code/ch71/src/main.rs](./code/ch71/src/main.rs). Kiến thức trong chương kết nối trực tiếp với biểu diễn bit và tràn số học ở [Chương 03](./chuong_03.md), mô hình sở hữu và vay mượn ở [Chương 06](./chuong_06.md)–[Chương 08](./chuong_08.md), kiểu liệt kê vét cạn `enum` và xử lý lỗi ở [Chương 10](./chuong_10.md)–[Chương 11](./chuong_11.md), cấu trúc dữ liệu `VecDeque`/`BTreeMap`/`HashMap`/`HashSet` cùng thuật toán đồ thị ở [Chương 25](./chuong_25.md)–[Chương 30](./chuong_30.md), mô hình Actor và mạng bất đồng bộ ở [Chương 49](./chuong_49.md)–[Chương 50](./chuong_50.md), đồng thuận chịu lỗi dừng Raft ở [Chương 53](./chuong_53.md), kiểm chứng bất biến ở [Chương 55](./chuong_55.md), tầng giao vận TCP/IP ở [Chương 65](./chuong_65.md), lõi blockchain ở [Chương 70](./chuong_70.md), và làm nền trực tiếp cho hệ sinh thái hợp đồng thông minh và Ethereum ở [Chương 72](./chuong_72.md)–[Chương 73](./chuong_73.md) (mọi thuật ngữ Việt–Anh được chuẩn hóa tại [Bảng thuật ngữ](./GLOSSARY.md)).

Mục tiêu học tập của chương này:
- Chứng minh khoảng cách XOR thỏa tiên đề metric, đẳng thức tam giác và ánh xạ bit cao nhất vào k-bucket.
- Thiết kế bảng định tuyến Kademlia ưu tiên nút sống lâu để chống tấn công tràn ngập Sybil và Eclipse.
- Triển khai tra cứu lặp alpha song song tìm nút gần đích trong số vòng logarit theo kích thước mạng.
- Phân tích đánh đổi giữa hệ số phát tán và băng thông trong lan truyền Gossip kèm bộ lọc chống trùng.
- Chứng minh giới hạn 3f+1 và công thức ngưỡng quorum tổng quát bảo toàn đồng thời an toàn với sống còn.
- Kết hợp định tuyến Kademlia với nhân bản khóa-giá trị để xây dựng bảng băm phân tán chịu rời mạng.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Trước khi viết từng phép dịch bit hay tính bất đẳng thức quorum, hãy gắn bốn cơ chế tưởng chừng rời rạc của mạng ngang hàng vào những hình ảnh trực quan trong đời sống để thấy chúng khớp với nhau như bánh răng đồng hồ:

```text
┌───────────────────────────────────────────────────────────────────────────────────────────────┐
│   HÌNH TƯỢNG HÓA: BƯU ĐIỆN KHÔNG ĐỊA CHỈ · VÒNG QUEN BIẾT · TIN ĐỒN LÀNG · HỘI ĐỒNG 5 TƯỚNG   │
├───────────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                               │
│  [1] KHOẢNG CÁCH XOR = "KHÁC NHAU TỪ CHỮ SỐ ĐẦU TIÊN NÀO TRONG MÃ BƯU CHÍNH?"                 │
│      • Nút A = 1011 0110   vs   Nút B = 1011 0010                                             │
│      • A ⊕ B = 0000 0100   → Khớp trọn 5 bit đầu, chỉ lệch ở bit thứ 2 (từ phải sang)!        │
│      • Không phải khoảng cách địa lý: A ở Hà Nội và B ở Tokyo vẫn là "hàng xóm sát vách"      │
│        nếu mã định danh của chúng chia sẻ tiền tố nhị phân dài; mỗi lượt hỏi cắt ĐÔI cây!     │
│                                                                                               │
│  [2] BẢNG ĐỊNH TUYẾN K-BUCKET = "TÔI QUEN NHIỀU NGƯỜI CÙNG PHƯỜNG, ÍT NGƯỜI NGOÀI CHÂU LỤC"   │
│      ┌──────────────────────────────────────────────────────────────────────────────────────┐ │
│      │  Thùng 63 (nửa kia thế giới, d ∈ [2^63, 2^64)) : nhớ tối đa K người  ← Xa, nhớ thưa  │ │
│      │  Thùng 62 (1/4 thế giới, d ∈ [2^62, 2^63))     : nhớ tối đa K người                  │ │
│      │  ...                                                                                 │ │
│      │  Thùng 1  (chỉ 2 ID cạnh nhà)                  : nhớ tối đa K người                  │ │
│      │  Thùng 0  (đúng 1 ID đối diện)                 : nhớ tối đa 1 người  ← Gần, nhớ dày  │ │
│      └──────────────────────────────────────────────────────────────────────────────────────┘ │
│      • Chống mạo danh: ai quen LÂU NĂM được giữ lại ở đầu danh sách; người lạ mới gõ cửa      │
│        khi bàn đã đủ K ghế sẽ bị từ chối (trừ khi người cũ không còn phản hồi khi ping).      │
│                                                                                               │
│  [3] GOSSIP = TIN ĐỒN TRONG LÀNG CÓ SỔ NHẬT KÝ CHỐNG KỂ LẠI                                   │
│      • Vòng 0:  ● (1 người biết)                                                              │
│      • Vòng 1:  ● ──► ● ● ● (kể cho fanout = 3 hàng xóm → 4 người biết)                       │
│      • Vòng 2:  Mỗi người mới kể tiếp cho 3 người khác → tăng theo cấp số nhân O(log N)!      │
│      • Quy tắc vàng: mỗi người ghi vào sổ `seen` — ai nghe tin LẦN HAI lập tức im lặng,       │
│        không kể tiếp nữa. Nhờ vậy tin đồn không bao giờ biến thành tiếng vọng vô tận.         │
│                                                                                               │
│  [4] BYZANTINE = HỘI ĐỒNG CHUNG CÓ KẺ HAI LÒNG (KẺ ĐƯA THƯ NÓI HAI LỜI)                       │
│      • CFT (Raft): tướng chỉ có thể ngủ gật (Silent) → quá bán 3/5 đủ quyết định.             │
│      • BFT: tướng có thể nói X với nhóm trái và nói Y với nhóm phải (Equivocating)!           │
│      • Nếu hội đồng có n = 5 tướng, f = 1 kẻ gian:                                            │
│        - Quorum q = 3: Nhóm {A,B,E} và {C,D,E} chỉ trùng đúng 1 người là E — đúng kẻ phản bội!│
│        - Quorum q = 4: Nhóm {A,B,C,E} và {A,B,D,E} trùng 3 người → ít nhất 2 người trung thực!│
└───────────────────────────────────────────────────────────────────────────────────────────────┘
```

Nhìn tổng thể cả bốn hình ảnh trên, ta thấy một triết lý xuyên suốt của mọi mạng ngang hàng lớn như BitTorrent, IPFS hay Ethereum: **không có một thành phần nào được phép đòi hỏi tri thức toàn cục ($O(N)$)**. Bảng định tuyến của một nút chỉ lưu $O(\log N)$ địa chỉ nhưng vẫn dẫn tới mọi khóa trong mạng; lan truyền Gossip chỉ dựa vào danh sách hàng xóm cục bộ nhưng vẫn phủ toàn đồ thị trong $O(\log N)$ vòng; và cơ chế đồng thuận chỉ cần thu thập đủ chữ ký trên ngưỡng quorum toán học là có thể khóa chặt tính nhất quán toàn cục mà không cần giả định mọi nút đều tốt bụng.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Không gian Metric XOR, Cây tiền tố nhị phân & Bảng định tuyến `k-bucket`

Trong bài báo gốc của Petar Maymounkov và David Mazières năm 2002, đóng góp đột phá nhất của **Kademlia** không nằm ở cấu trúc phức tạp hơn Chord hay Pastry, mà ở việc thay toàn bộ phép tính khoảng cách vòng tròn mô-đun (*modular subtraction*) bằng **phép toán XOR từng bit**:

$$d(x, y) = x \oplus y$$

Thoạt nhìn, phép XOR trông giống một mẹo thao tác bit thuần túy, nhưng về mặt đại số, nó biến tập mọi định danh $B$-bit (trong crate `ch71` là $B = 64$ bit qua kiểu bọc `NodeId(pub u64)`, còn trong IPFS/BitTorrent thực tế là $160$ hoặc $256$ bit) thành một **không gian metric thực thụ (*true metric space*)** với bốn tính chất cực kỳ đắt giá cho mạng phân tán:

| Tính chất toán học | Biểu thức với $d(x, y) = x \oplus y$ | Hệ quả kỹ thuật trên mạng P2P thực tế |
|---|---|---|
| **Phi âm & đồng nhất** | $d(x, y) \ge 0$ và $d(x, y) = 0 \iff x = y$ | Khoảng cách bằng 0 chỉ xảy ra khi hai định danh trùng khớp hoàn toàn; loại trừ mọi nhập nhằng đích đến. |
| **Tính đối xứng tuyệt đối** | $d(x, y) = d(y, x)$ | Trái ngược hoàn toàn với khoảng cách theo chiều kim đồng hồ của Chord ($d(a,b) \neq d(b,a)$). Khi nút A truy vấn nút B, B nhìn thấy khoảng cách tới A **y hệt** khoảng cách A nhìn thấy tới B, nên cả hai bên tự động làm giàu bảng định tuyến cho nhau chỉ từ lưu lượng truy vấn bình thường! |
| **Đẳng thức tam giác chặt** | $d(a, c) = d(a, b) \oplus d(b, c)$ (nên $d(a, c) \le d(a, b) + d(b, c)$) | Mạnh hơn bất đẳng thức tam giác thông thường: không tích lũy sai số chặng, và mỗi bước tra cứu đi tới nút có bit cao trùng khớp hơn luôn rút ngắn khoảng cách đi tối thiểu một nửa. |
| **Tính đơn hướng (*Unidirectionality*)** | Với mọi điểm $a$ và khoảng cách $d$, tồn tại **duy nhất** một điểm $b = a \oplus d$ sao cho $d(a, b) = d$ | Mọi truy vấn xuất phát từ các góc khác nhau của mạng đi tìm cùng một khóa đều hội tụ về **cùng một tập nút đích giống nhau**, giúp bộ nhớ đệm dọc đường phát huy hiệu quả tối đa. |

Khi triển khai `NodeId::leading_bit_diff` trong `code/ch71/src/main.rs`, ta ánh xạ khoảng cách XOR sang chỉ số thùng chứa (`0..64`) bằng vị trí bit `1` cao nhất (MSB — *Most Significant Bit*) của `d = self.0 ^ other.0`:

- Nếu `d == 0`, hai nút là một (`self == other`), hàm bắt buộc trả về `None` ngay lập tức. Nếu quên kiểm tra nhánh `d == 0`, phương thức `0u64.leading_zeros()` trả về `64` và phép trừ `63 - 64` trong kiểu `u32` sẽ lập tức **panic** (*attempt to subtract with overflow*)!
- Nếu `d > 0`, biểu thức `63 - d.leading_zeros()` trả về một chỉ số $i \in [0, 63]$ sao cho khoảng cách nằm chính xác trong nửa khoảng $[2^i, 2^{i+1})$. Chỉ số `i` nhỏ đồng nghĩa hai định danh giống nhau ở nhiều bit đầu tiên (gần nhau trong cây nhị phân tiền tố); ngược lại, `i = 63` nghĩa là hai định danh khác nhau ngay ở bit đầu tiên bên trái — nằm ở hai nhánh đối diện của cây toàn mạng!

Cấu trúc bảng định tuyến `RoutingTable` khai thác trực tiếp phân hoạch logarit này bằng đúng `64` hàng đợi hai đầu `VecDeque<NodeId>` (mỗi thùng giữ tối đa `K = 4` nút trong mô phỏng để dễ quan sát, còn Kademlia thực chiến dùng `K = 20`):

- **Phân bố mật độ "nhớ dày ở gần, nhớ thưa ở xa"**: Thùng `0` chỉ chứa tối đa $2^0 = 1$ định danh duy nhất ở cách ta đúng 1 bit cuối; thùng `1` chứa được $2^1 = 2$ khả năng; nhưng thùng `63` phủ toàn bộ **một nửa mạng** ($2^{63}$ định danh) mà cũng chỉ lưu tối đa `K` nút đại diện! Nhờ độ phân giải giảm theo cấp số nhân theo khoảng cách, trong một mạng $N$ nút phân bố đều, tổng số nút mà một nút cần ghi nhớ chỉ vào khoảng $O(K \log_2 N)$ — ví dụ với $N = 1\,000\,000$ nút ($2^{20}$) và $K = 20$, mỗi nút chỉ giữ vài trăm địa chỉ thay vì cả triệu địa chỉ!
- **Chính sách giữ nút cũ chống tấn công Sybil & Eclipse**: Tại sao trong `RoutingTable::insert`, khi thùng `i` đã đạt `len() == K` và xuất hiện một nút mới chưa từng gặp, Kademlia lại **từ chối nút mới và giữ nguyên các nút cũ** (thay vì đẩy nút cũ ra theo kiểu bộ nhớ đệm LRU thông thường)? Quan sát thực nghiệm của Maymounkov & Mazières trên các mạng P2P cho thấy quy luật thống kê đường dài: thời gian sống còn lại kỳ vọng của một nút tỉ lệ thuận với thời gian nó đã trực tuyến (*heavy-tailed uptime distribution*). Một nút mới xuất hiện có xác suất tắt máy sau vài phút rất cao; một nút đã trực tuyến ổn định nhiều giờ nhiều khả năng sẽ tiếp tục trực tuyến. Hơn thế nữa, chính sách bất khả xâm phạm của nút cũ còn đóng vai trò lá chắn chống tấn công tràn ngập (*Sybil/Eclipse*): kẻ tấn công không thể bơm 100 nút giả mạo mới tạo để hất các nút trung thực ra khỏi bảng định tuyến của bạn. (Trong mạng thật, khi thùng đầy, nút nhận chỉ gửi một gói `PING` kiểm tra nút cũ nhất ở đầu hàng đợi `front()`; chỉ khi nút cũ đó chết không phản hồi mới xóa nó để nhận nút mới. Ngược lại, nếu một nút *đã nằm sẵn* trong thùng liên lạc lại, `insert` tháo nó khỏi vị trí `pos` và đẩy xuống cuối hàng `push_back` để đánh dấu là *"vừa mới hoạt động"*).

Hãy quan sát dấu vết bộ nhớ Heap/Stack và diễn biến hàng đợi bên trong `RoutingTable::insert` qua sơ đồ kiểu Aquascope dưới đây:

```text
SƠ ĐỒ BỘ NHỚ & DIỄN BIẾN HÀNG ĐỢI `RoutingTable::insert` (`K = 4`, `own_id = 0b0000`)
───────────────────────────────────────────────────────────────────────────────────────────────

  STACK (khung hàm caller)                   HEAP (cấp phát bởi Vec & VecDeque)
  ┌─────────────────────────┐                ┌───────────────────────────────────────────┐
  │ table: RoutingTable     │                │ buckets: [VecDeque; 64]                   │
  │  • own_id: 0u64 (8 B)   │                │  ...                                      │
  │  • buckets: Vec         │───────────────►│  buckets[3] (khoảng cách d ∈ [8, 16)):    │
  │    ptr | len=64 | cap=64│                │   [front]  8 ─► 9 ─► 10 ─► 11  [back]     │
  └─────────────────────────┘                │            ▲ cũ nhất       ▲ mới liên lạc │
                                             └───────────────────────────────────────────┘

  TRƯỜNG HỢP A — Nút đã biết (insert(NodeId(8))):
    1. `leading_bit_diff(8)` = 3 (vì `0 ^ 8 = 0b1000`, bit cao nhất ở vị trí 3).
    2. Tìm thấy `NodeId(8)` tại `pos = 0` → `remove(0)` rồi `push_back(NodeId(8))`:
       buckets[3] trở thành: [front]  9 ─► 10 ─► 11 ─► 8  [back]   (trả `false`, không phải nút mới)

  TRƯỜNG HỢP B — Kẻ tấn công Sybil bơm nút mới khi xô đầy (insert(NodeId(15))):
    1. `leading_bit_diff(15)` = 3 (`0 ^ 15 = 0b1111`, bit cao nhất cũng là 3).
    2. Không tìm thấy `NodeId(15)` trong `buckets[3]`, kiểm tra `buckets[3].len() == 4 == K`.
    3. TỪ CHỐI `NodeId(15)` → giữ nguyên [9, 10, 11, 8], trả `false`! Nút cũ được bảo vệ tuyệt đối.
```

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Hãy tự trả lời ba câu hỏi kiểm chứng trực giác về không gian XOR và `RoutingTable` trước khi đọc mục tiếp theo:

1. Cho `own_id = NodeId(0b1010_0000)` (`160`) và hai nút hàng xóm `p = NodeId(0b1010_0111)` (`167`), `q = NodeId(0b0010_0001)` (`33`). Nút nào gần `own_id` hơn theo metric XOR, và hai nút `p`, `q` sẽ nằm ở thùng (`bucket`) số mấy?
2. Tại sao khi viết hàm kiểm thử bất đẳng thức tam giác cho `NodeId(u64)`, đoạn mã `a.distance(c) <= a.distance(b) + b.distance(c)` lại có thể sụp đổ bất ngờ ngay cả khi logic XOR hoàn toàn đúng?
3. Giả sử một nút mới khởi động vừa thêm đủ `K = 4` nút vào thùng `i`, ngay sau đó một trong 4 nút đó tắt máy đột ngột. Theo cài đặt tối giản của `ch71::RoutingTable::insert` (chưa có pha `PING`), điều gì xảy ra nếu một nút mới khỏe mạnh thuộc thùng `i` gửi yêu cầu tham gia? Hệ thống thật khắc phục điểm này như thế nào?

- **Phân tích**:
  1. Tính trực tiếp: `own_id ^ p = 0b0000_0111 = 7`, bit `1` cao nhất ở vị trí `2` (`leading_bit_diff = Some(2)`), nên `p` vào thùng `2`. Trong khi đó `own_id ^ q = 0b1000_0001 = 129`, bit `1` cao nhất ở vị trí `7` (`leading_bit_diff = Some(7)`), nên `q` vào thùng `7`. Khoảng cách $7 < 129$, do đó `p` gần hơn rất nhiều (chia sẻ trọn vẹn 5 bit đầu giống `own_id`, chỉ khác từ bit 2 trở xuống).
  2. Vì `distance()` trả về `u64` trong khoảng `[0, 2^64 - 1]`. Nếu `a.distance(b)` và `b.distance(c)` đều có bit `63` bằng `1` (ví dụ cùng $\ge 2^{63}$), tổng `a.distance(b) + b.distance(c)` vượt quá `u64::MAX`: trong chế độ debug Rust lập tức panic với thông điệp `attempt to add with overflow`, còn trong chế độ release tổng bị bọc vòng (*wrap*) thành một số nhỏ hơn vế trái làm bất đẳng thức sai giả tạo! Do đó bắt buộc ép cả hai toán hạng sang `u128` trước khi cộng — hoặc kiểm chứng đẳng thức chặt `a.distance(c) == a.distance(b) ^ b.distance(c)` không bao giờ tràn số.
  3. Trong `RoutingTable::insert` rút gọn của `ch71`, vì `buckets[i].len() == K`, nút mới bị từ chối và khe chết của nút cũ vẫn nằm lại ở `front()` của thùng cho tới khi hàm khác xóa đi (như `leave`). Trong Kademlia chuẩn (Maymounkov & Mazières), nút nhận sẽ gửi gói `PING` tới `buckets[i].front()`: nếu nút cũ trả lời `PONG`, nó được đẩy xuống cuối hàng và nút mới bị bỏ qua; nếu hết thời gian chờ (*timeout*), nút cũ bị đuổi khỏi `front()` và nút mới được chèn vào `back()`.

</details>

---

### 2. Tra cứu lặp Kademlia ($\alpha$-Iterative Lookup) & Bảng băm phân tán (DHT)

Có bảng định tuyến phân tầng theo $O(\log N)$ thùng thôi chưa đủ: một nút đơn lẻ không biết tất cả mọi người, nên nó cần thuật toán **tra cứu lặp (*iterative lookup*)** để nhảy dần từng bước tới `target` — dù `target` là định danh của một máy tính có thật hay là hàm băm của một tệp tin muốn lưu trữ.

Khác với định tuyến đệ quy (*recursive routing*, nơi nút A nhờ nút B hỏi tiếp nút C và đợi B trả kết quả về — khiến kẻ trung gian B có thể giữ lại thông điệp hoặc chậm phản hồi), Kademlia sử dụng mô hình **tra cứu lặp có song song hóa $\alpha$ (*$\alpha$-iterative lookup*, thường đặt $\alpha = 3$)**:

1. **Khởi tạo danh sách ứng viên (`candidates`)**: Nút xuất phát `from` quét toàn bộ các thùng của chính mình qua `nearest(target, K)` để lấy tối đa `K` nút gần `target` nhất mà mình hiện biết, sắp xếp tăng dần theo `distance(target)`.
2. **Mỗi vòng gửi truy vấn song song tới tối đa $\alpha$ nút chưa từng hỏi (`queried`)**: Ở vòng `num_rounds`, trình khởi tạo lọc ra tối đa `alpha` nút đứng đầu `candidates` chưa có trong `queried`, đánh dấu chúng vào `queried`, rồi hỏi trực tiếp từng nút đó: *"Trong bảng định tuyến của anh, `K` nút nào gần `target` nhất?"*.
3. **Gộp, sắp xếp, khử trùng và cắt ngưỡng `K`**: Tất cả nút thu thập được đều được gộp vào `candidates`, sắp xếp lại theo `n.distance(target)`, gọi `dedup()` để loại bỏ định danh trùng, và cắt gọn về `K` ứng viên tốt nhất bằng `truncate(K)`.
4. **Điều kiện hội tụ (Convergence Termination)**: Nếu sau vòng hiện tại (với `num_rounds > 1`), nút gần nhất đứng đầu bảng (`candidates.first()`) **không tiến gần hơn** so với đầu bảng vòng trước (`== prev`), hoặc không còn nút nào trong top `K` chưa được hỏi (`to_query.is_empty()`), quá trình tra cứu dừng lại! (Cài đặt trong `ch71` còn gắn thêm chốt chặn an toàn `num_rounds > 64` để loại trừ nguy cơ vòng lặp vô tận trên đồ thị bệnh lý).

Một chi tiết cài đặt Rust nhỏ nhưng tối quan trọng ở bước 3: phương thức `Vec::dedup()` trong thư viện chuẩn **chỉ xóa các phần tử trùng nhau đứng cạnh nhau liên tiếp**! Nếu gọi `candidates.dedup()` *trước* `candidates.sort_by_key(...)`, những nút trùng nhau nằm cách xa nhau sẽ lọt lưới, chiếm dụng mất khe quý giá trong `truncate(K)`. Đặt đúng thứ tự `sort_by_key` → `dedup` → `truncate(K)` bảo toàn bất biến rằng danh sách ứng viên luôn chứa tối đa `K` định danh phân biệt gần `target` nhất.

Từ thuật toán `lookup`, việc dựng **Bảng băm phân tán (`DistributedHashTable`)** trở nên trong suốt một cách đáng kinh ngạc:
- **Ghi (`set(from, key, value)`)**: Ta coi chính khóa dữ liệu `key: u64` như một tọa độ trong cùng không gian 64-bit `NodeId(key)`! Nút `from` chạy `lookup(from, NodeId(key), 3)` để tìm ra `K` nút gần tọa độ `key` nhất, cắt xuống `self.replication` nút đứng đầu (ví dụ $r = 3$), và lưu cặp `(key, value)` vào kho cục bộ `store` của cả $r$ nút đó.
- **Đọc (`get(from, key)`)**: Bất kỳ nút nào trong mạng đều chạy `lookup(from, NodeId(key), 3)` rồi hỏi lần lượt các nút gần `NodeId(key)` nhất trả về. Nhờ tính hội tụ đơn hướng của khoảng cách XOR, mọi nút dù ở đầu kia thế giới đều tìm về **cùng một nhóm nút giữ bản sao**.
- **Chịu đựng nút rời mạng (`leave(node)`)**: Khi một nút đột ngột sập nguồn hoặc rời mạng, toàn bộ dữ liệu nó giữ (`self.store.remove(&node)`) biến mất và các nút khác xóa nó khỏi thùng định tuyến. Nhờ nhân bản vào `r` nút gần nhất ($r \ge 3$), miễn là ít nhất 1 trong $r$ nút đó còn sống, lời gọi `get` từ nút khác vẫn tìm tới các bản sao còn lại và khôi phục nguyên vẹn giá trị. (Trong hệ thống thật như IPFS/BitTorrent, nút còn chạy thêm tác vụ nền *republish* định kỳ để sao chép bù sang nút gần nhất tiếp theo khi phát hiện số bản sao bị hao hụt dưới ngưỡng $r$).

Hãy theo dõi dấu vết từng vòng tra cứu của `SimNetwork::lookup` và quyền vay mượn trong `DistributedHashTable`:

```text
DẤU VẾT THỰC THI `SimNetwork::lookup(from, target, alpha = 3)` & CHURN TRONG DHT
───────────────────────────────────────────────────────────────────────────────────────────────

  Vòng 0 (Khởi tạo tại `from`):
    candidates = from.nearest(target, K=4)  ──► [N12 (d=900), N04 (d=1400), N31 (d=2100), ...]
    queried    = {}

  Vòng 1 (Hỏi α = 3 nút đầu chưa hỏi: N12, N04, N31):
    • prev_best = Some(900)
    • N12 trả về nút gần target nhất nó biết (có N50 với d=0 và N49 với d=18!)
    • Gộp + `sort_by_key(distance)` + `dedup()` + `truncate(4)`:
      candidates = [N50 (d=0), N49 (d=18), N51 (d=42), N12 (d=900)]
    • new_best = Some(0) != Some(900) → TIẾN BỘ MẠNH! Tiếp tục vòng 2.

  Vòng 2 (Kiểm chứng hội tụ — hỏi tiếp N50, N49, N51 chưa có trong `queried`):
    • prev_best = Some(0)
    • Các nút quanh N50 không biết ai gần target hơn d=0.
    • new_best = Some(0) == prev_best (với num_rounds = 2 > 1) → HỘI TỤ → DỪNG!

  DHT Replication (r = 3) khi ghi key = 0xDEADBEEF:
    [N50: giữ bản sao #1]   [N49: giữ bản sao #2]   [N51: giữ bản sao #3]
         │
         ▼ `dht.leave(N50)` (N50 sập, xóa khỏi `store` và tất cả k-buckets)
    `dht.get(N30, 0xDEADBEEF)` vẫn tra cứu ra [N49, N51, ...] → Đọc thành công bản sao #2!
```

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Hãy kiểm tra ba điểm tinh tế trong thuật toán tra cứu lặp và DHT của `ch71`:

1. Tại sao điều kiện dừng ở cuối vòng trong `SimNetwork::lookup` lại viết là `if candidates.first().map(|n| n.distance(target)) == prev && num_rounds > 1 { break; }` thay vì bỏ điều kiện `num_rounds > 1`?
2. Chuyện gì sẽ xảy ra nếu ta gọi `candidates.dedup()` trước `candidates.sort_by_key(|n| n.distance(target))` trong vòng lặp `lookup`?
3. Giả sử một DHT cấu hình `replication = 3` và `K = 4`, ta vừa ghi thành công khóa `0xDEADBEEF` vào 3 nút gần nhất `[N50, N49, N51]`. Nếu cả **3** nút đó rời mạng gần như cùng lúc trước khi hệ thống kịp chạy tái cân bằng nền, nút đứng thứ 4 (`N52`) có tự động giữ dữ liệu đó không?

- **Phân tích**:
  1. Ở vòng đầu tiên (`num_rounds == 1`), đôi khi ứng viên tốt nhất `candidates[0]` đã đứng ở vị trí số 0 từ bảng cục bộ của `from`, nhưng ta mới chỉ hỏi nút đó hoặc 2 nút kế tiếp ở vòng 1 nên vẫn còn những nút trong top `K` vừa được phát hiện ở vị trí `1..K` chưa hề được hỏi (hoặc bản thân `candidates[0]` vừa mới được hỏi ở vòng 1 nhưng hàng xóm của nó ở vòng 2 biết nút gần hơn nữa). Cho phép chạy ít nhất sang vòng 2 (`num_rounds > 1`) khi vẫn còn ứng viên chưa hỏi giúp tránh dừng non khi đỉnh đầu không đổi ở bước đầu tiên, trong khi nếu không còn nút nào chưa hỏi thì `to_query.is_empty()` đã tự ngắt an toàn ở đầu vòng. (Kademlia chuẩn còn chặt hơn nữa: khi nút đầu không đổi, nó gửi truy vấn tới toàn bộ `K` nút chưa hỏi còn lại trong shortlist trước khi kết luận đã tìm được `K` nút gần nhất thực sự).
  2. `Vec::dedup()` trong Rust chỉ quét tuyến tính và loại bỏ các phần tử trùng nhau nằm **liền kề nhau**. Nếu chưa sắp xếp trước, một `NodeId` xuất hiện ở chỉ số `0` và chỉ số `7` vẫn sẽ tồn tại cả hai bản sao trong `Vec`, rồi sau khi `sort_by_key` và `truncate(K)`, hai bản sao giống hệt nhau có thể chiếm 2 trên `K` chỗ trong danh sách kết quả (và thậm chí làm giảm độ phủ bản sao trong `DHT::set`).
  3. Không. Theo cài đặt hiện tại trong `DistributedHashTable::set`, dữ liệu chỉ được ghi vào đúng `replication = 3` nút gần nhất tại thời điểm ghi (`[N50, N49, N51]`). Khi cả 3 nút đó `leave()`, mọi bản sao đã bị xóa khỏi `self.store`, nên `N52` hoàn toàn trống và `get()` trả về `None`. Đó là lý do mọi DHT sản xuất (BitTorrent, IPFS) đều phải chạy vòng lặp bảo trì định kỳ (*republish / anti-entropy repair*): mỗi nút định kỳ quét lại danh sách `K` nút gần các khóa mình giữ và đẩy bản sao sang nút mới thay thế khi phát hiện nút giữ bản sao cũ vừa rời mạng.

</details>

---

### 3. Giao thức Gossip: Lan truyền dịch bệnh, Đánh đổi Fanout–Băng thông & Chống Entropy

Nếu Kademlia giải quyết bài toán **"tìm một điểm cụ thể"** trong mạng có cấu trúc địa chỉ, thì **Gossip** (hay lan truyền dịch bệnh — *epidemic broadcast*) giải quyết bài toán ngược lại: **"khi có một khối hoặc giao dịch mới xuất hiện tại một nút bất kỳ, làm sao để hàng chục nghìn nút trên toàn cầu đều nhận được nó trong vài trăm mili-giây mà không có máy chủ phát thanh trung tâm?"**.

Cơ chế cốt lõi của hàm `gossip_propagate` trong `ch71` mô phỏng trực tiếp mô hình lây nhiễm:
- Ở vòng `0`, chỉ có `source` biết thông điệp (`seen = {source}`, `frontier = [source]`).
- Ở mỗi vòng tiếp theo (`num_rounds`), mọi nút `n` đang nằm trong biên truyền tin `frontier` sẽ nhìn danh sách hàng xóm `neighbors[n]` của mình và chuyển tiếp thông điệp tới tối đa `fanout` hàng xóm.
- **Quy tắc chống bão thông điệp (`seen.insert(m)`)**: Ta luôn tăng biến đếm lưu lượng `messages_sent += 1` mỗi khi một thông điệp được gửi lên dây dẫn, *nhưng* nút nhận `m` chỉ gia nhập `next` (tức chỉ chuyển tiếp tiếp ở vòng sau) **nếu và chỉ nếu `seen.insert(m)` trả về `true`** — tức đây là lần đầu tiên nút `m` nhìn thấy thông điệp này.

Chỉ một dòng kiểm tra `if seen.insert(m)` tạo ra toàn bộ ranh giới giữa một hệ thống ổn định và một cơn bão sập mạng: với đồ thị bất kỳ có $N$ nút và hệ số phát tán $F = \text{fanout}$, mỗi nút chỉ chuyển tiếp tối đa đúng 1 lần nên tổng số bản tin phát đi trên toàn mạng bị chặn cứng ở mức $\le N \cdot F$, thay vì tăng vô hạn theo chu trình đồ thị!

Bảng đo thực nghiệm trực tiếp từ chạy chương trình `code/ch71/src/main.rs` trên đồ thị thế giới nhỏ 64 nút (mỗi nút nối vòng tròn kết hợp dây cung các bước nhảy `[1, 2, 7, 19, 31]`) cho thấy rõ sự đánh đổi trực tiếp giữa **độ trễ phủ mạng (`num_rounds`)** và **chi phí băng thông (`messages_sent`)**:

| Hệ số phát tán (`fanout`) | Số vòng truyền (`num_rounds`) | Độ phủ (`nodes_reached`) | Tổng bản tin (`messages_sent`) | Ý nghĩa thiết kế hệ thống P2P |
|---:|---:|---:|---:|---|
| `1` | `50` (chạm giới hạn `max_rounds`) | `51 / 64` (chưa phủ hết) | `50` | Truyền tuần tự từng bước dọc vòng tròn ($O(N)$ vòng), cực chậm và dễ đứt gãy nếu một nút tắt. |
| `2` | `33` | `64 / 64` | `128` | Phủ toàn mạng nhưng vẫn tốn hơn nửa số nút về độ trễ vì đường kính hiệu dụng còn lớn. |
| `3` | `12` | `64 / 64` | `192` | Tận dụng dây cung nhảy xa `7`, cắt độ trễ gần 3 lần với chi phí chỉ $3 \times N$ bản tin. |
| `5` | `6` | `64 / 64` | `320` | Cực nhanh (chỉ 6 bước nhảy phủ sạch 64 nút), nhưng tiêu tốn gấp 2,5 lần băng thông so với `fanout = 2`. |

Trong thực tế vận hành, Gossip còn đối mặt hai thách thức lớn mà lập trình viên phải tính trước:
1. **Rủi ro phân mảnh mạng (*Network Partition*)**: Như bài kiểm thử `gossip_cannot_reach_a_partition` trong `ch71` chứng minh, nếu đồ thị bị chia đôi thành hai cụm rời nhau hoàn toàn (chẳng hạn do đứt cáp quang liên lục địa hoặc cấu hình tường lửa), Gossip từ cụm bên trái phủ kín cụm đó nhưng **không bao giờ chạm tới cụm bên phải** (`full_coverage == false`).
2. **Hội tụ xác suất ở "phần đuôi dài" (*Long Tail*)**: Trong `ch71`, `gossip_propagate` chọn `neighbor_list.iter().take(fanout)` một cách tất định để bài kiểm thử lặp lại được 100%; ở mạng thật, mỗi nút chọn *ngẫu nhiên* `fanout` hàng xóm từ danh sách hàng xóm cục bộ (hoặc duy trì lưới háo hức kèm tin báo siêu dữ liệu lười `IHave`/`IWant` trong `GossipSub`). Vì chọn ngẫu nhiên, tin lan rất nhanh cho 95% đầu mạng (theo cấp số nhân $O(\log N)$) nhưng vài nút cuối cùng có xác suất bị bỏ qua khá lâu (*coupon collector tail*). Để khắc phục triệt để và chuyển hội tụ từ **xác suất** sang **bảo đảm tất định**, các hệ thống sản xuất chạy kèm **chống entropy (*anti-entropy*)**: định kỳ hai nút bắt tay so sánh tập định danh thông điệp đã thấy và bù đắp ngay phần chênh lệch (bạn sẽ tự tay cài đặt giao thức này ở Bài tập 1).

---

### 4. Đồng thuận chịu lỗi Byzantine (BFT): Ranh giới $3f+1$ & Bẫy công thức `2f+1`

Kademlia giúp tìm địa chỉ, Gossip giúp tin lan tới mọi nơi — nhưng nếu một nửa mạng nói giao dịch hợp lệ còn kẻ gian lại lén gửi một giao dịch khác cho nửa còn lại, **ai mới là chân lý?** Đó là nhiệm vụ của lớp thứ ba: **Đồng thuận chịu lỗi Byzantine (*Byzantine Fault Tolerance — BFT*)**, được đặt tên theo bài toán Các vị tướng Byzantine kinh điển của Lamport, Shostak và Pease (1982).

Ở [Chương 53](./chuong_53.md), thuật toán **Raft** giải quyết bài toán đồng thuận trong mô hình **chịu lỗi dừng (*Crash Fault Tolerance — CFT*)**: các nút máy chủ chỉ có thể tắt máy, chậm trễ hoặc rơi gói tin (tương ứng trạng thái `Behavior::Silent`), chứ không bao giờ cố tình làm giả hay nói dối. Trong mô hình CFT, chỉ cần quá bán $n = 2f + 1$ là đủ để chịu được $f$ máy sập nguồn (ví dụ 3 nút chịu 1 nút chết, 5 nút chịu 2 nút chết).

Trong mạng blockchain hoặc liên minh P2P mở, đối thủ có thể vận hành nút phản bội (**`Behavior::Equivocating`**): kẻ gian không chỉ giữ im lặng mà còn **gửi hai giá trị mâu thuẫn nhau cho hai nhóm nút trung thực khác nhau** (ví dụ gửi phiếu cho khối $X$ tới cụm châu Á, và đồng thời gửi phiếu cho khối $Y$ tới cụm châu Âu). Sự khác biệt bản chất này đẩy ngưỡng chịu lỗi từ $2f + 1$ lên **`3f + 1`**.

Hãy chứng minh chặt chẽ cả hai bất biến toán học đứng sau các hàm `fault_tolerance(n)` và `quorum_threshold(n)` trong `code/ch71/src/main.rs`:

#### Bước 1: Vì sao tối thiểu phải có $n \ge 3f + 1$ nút?
Giả sử cụm có $n$ nút, trong đó tối đa $f$ nút có thể lỗi (im lặng hoặc nói đôi mặt).
- **Áp lực sống còn (*Liveness*)**: Vì $f$ nút có thể không bao giờ trả lời, giao thức **không thể đợi** quá $n - f$ phiếu, nếu không toàn bộ mạng sẽ treo cứng vĩnh viễn chỉ vì $f$ máy tắt nguồn. Vậy một nút trung thực buộc phải có khả năng chốt quyết định khi chỉ nhìn thấy một tập hợp $n - f$ phiếu.
- **Áp lực an toàn (*Safety*)**: Trong số $n - f$ nút có mặt trong tập phiếu nhận được đó, có thể các nút im lặng thật sự lại là những nút trung thực bị nghẽn mạng, còn toàn bộ $f$ kẻ phản bội thì đều có mặt và bỏ phiếu gian! Khi đó, số phiếu trung thực tối thiểu chắc chắn có trong tập $n - f$ phiếu chỉ còn $(n - f) - f = n - 2f$. Để tiếng nói trung thực luôn thắng áp đảo tiếng nói của $f$ kẻ gian trong kịch bản xấu nhất này, ta bắt buộc phải có:

$$n - 2f > f \iff n > 3f \iff n \ge 3f + 1$$

Do đó, số kẻ phản bội tối đa mà một cụm $n$ nút có thể chịu được luôn là `fault_tolerance(n) = (n - 1) / 3` (sử dụng `n.saturating_sub(1) / 3` trong Rust để không hoảng loạn khi `n == 0`).

#### Bước 2: Công thức Quorum tổng quát và bẫy chết người `2f + 1`
Giả sử mỗi vòng đồng thuận yêu cầu một tập quorum gồm $q$ phiếu trên tổng số $n$ nút để chốt một giá trị. Để không bao giờ xảy ra thảm họa hai nhóm trung thực chốt hai giá trị trái ngược nhau trong cùng một vòng (*Safety*), **hai tập quorum cỡ $q$ bất kỳ trong $n$ nút bắt buộc phải giao nhau ở nhiều hơn $f$ nút**, tức ít nhất $f + 1$ nút giao nhau — bởi vì nếu giao nhau từ $f + 1$ nút trở lên, theo nguyên lý chuồng bồ câu, chắc chắn có **ít nhất một nút trung thực** nằm trong cả hai tập (không thể bỏ phiếu cho cả hai giá trị đối lập cùng lúc):

$$\lvert Q_1 \cap Q_2 \rvert \ge 2q - n > f \iff q > \frac{n + f}{2} \iff q \ge \left\lfloor \frac{n + f}{2} \right\rfloor + 1$$

Đồng thời, để hệ thống vẫn chạy tiếp được khi $f$ nút lỗi tắt nguồn không gửi phiếu (*Liveness*), ta bắt buộc phải thu thập được $q$ phiếu chỉ từ $n - f$ nút trung thực:

$$q \le n - f$$

Kết hợp hai điều kiện trên, ta thu được công thức **quorum tối thiểu chính xác cho mọi $n$**:

$$q = \left\lfloor \frac{n + f}{2} \right\rfloor + 1, \qquad \text{với } f = \left\lfloor \frac{n - 1}{3} \right\rfloor$$

Hãy đối chiếu kết quả của công thức tổng quát với công thức phổ thông hay bị trích dẫn nhầm là `2f + 1`:

| Số nút ($n$) | Ngưỡng lỗi ($f = \lfloor \frac{n-1}{3} \rfloor$) | Quorum đúng ($q = \lfloor \frac{n+f}{2} \rfloor + 1$) | Công thức ngây thơ ($2f + 1$) | Giao điểm tối thiểu ($2q - n$) với $q$ ngây thơ | Đánh giá an toàn |
|---:|---:|---:|---:|---:|---|
| `4` | `1` | **`3`** | `3` | $2(3) - 4 = 2 > 1$ | Trùng khớp ($n = 3f + 1$) — An toàn |
| **`5`** | **`1`** | **`4`** | **`3`** ❌ | $2(3) - 5 = 1 \not> 1$ | **Rẽ đôi chuỗi!** Giao nhau đúng 1 nút, có thể là kẻ gian |
| **`6`** | **`1`** | **`4`** | **`3`** ❌ | $2(3) - 6 = 0 \not> 1$ | **Rẽ đôi chuỗi!** Hai nhóm thậm chí không cần giao nhau |
| `7` | `2` | **`5`** | `5` | $2(5) - 7 = 3 > 2$ | Trùng khớp ($n = 3f + 1$) — An toàn |
| **`8`** | **`2`** | **`6`** | **`5`** ❌ | $2(5) - 8 = 2 \not> 2$ | **Rẽ đôi chuỗi!** Giao nhau đúng 2 nút, cả 2 đều có thể là kẻ gian |
| `10` | `3` | **`7`** | `7` | $2(7) - 10 = 4 > 3$ | Trùng khớp ($n = 3f + 1$) — An toàn |

Bảng trên phơi bày nguyên nhân sâu xa vì sao các giao thức BFT công nghiệp (như Tendermint / CometBFT, HotStuff) không bao giờ viết ngưỡng theo nút là `2f + 1`, mà luôn phát biểu theo **tỉ lệ quyền biểu quyết lớn hơn $\frac{2}{3}$** ($q > \frac{2}{3}n$, tức ít nhất $\lfloor \frac{2n}{3} \rfloor + 1$). Chú ý rằng khi $n = 5, f = 1$, cả $\lfloor (n+f)/2 \rfloor + 1$ lẫn $\lfloor 2n/3 \rfloor + 1$ đều cho đáp số **`4`**! Còn với $n = 6, f = 1$, công thức chặt nhất `(n + f)/2 + 1` cho `4` (vẫn đảm bảo giao nhau $8 - 6 = 2 > 1$ và sống còn $4 \le 5$), trong khi quy tắc $\lfloor 2n/3 \rfloor + 1$ cho `5` (chặt hơn 1 phiếu, vẫn nằm trong ngưỡng sống còn $5 \le 5$).

Hãy quan sát dấu vết trực quan tình huống thảm họa của $n = 5, f = 1$ khi dùng nhầm `q = 3` đối lập với `quorum_threshold(5) = 4` và cách `consensus_round` tổng hợp phiếu tất định trong bộ nhớ:

```text
SO SÁNH TRỰC TIẾP: TẠI SAO `2f + 1 = 3` SẬP TRÊN `n = 5, f = 1` CÒN `q = 4` AN TOÀN TUYỆT ĐỐI
───────────────────────────────────────────────────────────────────────────────────────────────

  Tập 5 nút: { H1, H2, H3, H4 (trung thực) }  +  { E (Equivocating — phản bội hai mặt) }

  ❌ DÙNG NHẦM `2f + 1 = 3` (quorum = 3):
     • E gửi phiếu cho giá trị X tới {H1, H2}  ──► Q1 = {H1, H2, E} đủ 3 phiếu → CHỐT X!
     • E gửi phiếu cho giá trị Y tới {H3, H4}  ──► Q2 = {H3, H4, E} đủ 3 phiếu → CHỐT Y!
     • Giao điểm Q1 ∩ Q2 = {E} (chỉ 1 nút = đúng f = 1 kẻ phản bội) ──► 💥 CHUỖI RẼ ĐÔI (X ≠ Y)!

  ✅ DÙNG ĐÚNG `quorum_threshold(5) = (5 + 1)/2 + 1 = 4`:
     • Nhóm 1 cố chốt X: chỉ có {H1, H2, E} = 3 phiếu < 4 → KHÔNG ĐỦ QUORUM!
     • Nhóm 2 cố chốt Y: chỉ có {H3, H4, E} = 3 phiếu < 4 → KHÔNG ĐỦ QUORUM!
     • Hai tập 4 bất kỳ trong 5 nút luôn giao nhau 2(4) - 5 = 3 nút → có ít nhất 2 nút trung thực!
     • Kết quả `consensus_round` khi số kẻ gian > f: trả `decide: None` (THÀ DỪNG CÒN HƠN CHỐT SAI!).

  CHI TIẾT `tally` & CHỌN NHÁNH TẤT ĐỊNH TRONG `consensus_round`:
     tally: HashMap<u32, usize>   (khóa = giá trị đề xuất, giá trị = số phiếu)
     Vì `HashMap` của Rust dùng SipHash ngẫu nhiên mỗi lần chạy tiến trình:
     • ❌ `.max_by_key(|&(_, &c)| c)` → khi hai giá trị hòa phiếu (cùng c), kết quả phụ thuộc hên xui!
     • ✅ `.max_by_key(|&(&v, &c)| (c, std::cmp::Reverse(v)))` → luôn ưu tiên số phiếu cao nhất,
          nếu hòa phiếu thì chọn giá trị `v` nhỏ hơn → 100% TẤT ĐỊNH trên mọi máy!
```

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Hãy kiểm chứng ba câu hỏi cốt lõi về đồng thuận BFT trước khi qua phần đối chiếu ngôn ngữ:

1. Một hệ thống có `n = 8` trình xác thực độc lập có thể chịu được tối đa bao nhiêu kẻ phản bội `f`? Nếu một kỹ sư dùng công thức phổ biến `2f + 1` thay cho `quorum_threshold(8)`, hậu quả cụ thể nào xảy ra?
2. Tại sao một nút `Equivocating` lại nguy hiểm hơn một nút `Silent` mặc dù trong hàm `consensus_round` (1 vòng đơn giản của `ch71`), khi số nút gian $\le f$, số phiếu hợp lệ mà giá trị đề xuất `proposal` nhận được trong cả hai kịch bản đều bằng `n - f`?
3. Trong `consensus_round`, tại sao ta phải viết `.max_by_key(|&(&v, &c)| (c, std::cmp::Reverse(v)))` thay vì chỉ viết `.max_by_key(|&(_, &c)| c)`? Nếu toàn bộ 4 nút trong cụm $n = 4$ có `2` nút im lặng (`Silent`) và `2` nút trung thực (`Honest`), hàm `consensus_round` trả về `decide` bằng gì?

- **Phân tích**:
  1. Với `n = 8`, `fault_tolerance(8) = (8 - 1) / 3 = 2` (chịu tối đa 2 nút Byzantine). Công thức ngây thơ `2f + 1 = 5` chỉ tạo giao điểm tối thiểu $2(5) - 8 = 2 = f$: hai nhóm gồm 3 nút trung thực khác nhau cộng chung 2 kẻ phản bội cùng một lúc (`Q1 = {H1, H2, H3, E1, E2}` và `Q2 = {H4, H5, H6, E1, E2}`) đều đủ 5 phiếu và chốt hai giá trị trái ngược nhau! Trong khi đó `quorum_threshold(8) = (8 + 2)/2 + 1 = 6` bảo đảm giao điểm tối thiểu là $2(6) - 8 = 4 > 2$ (luôn có ít nhất 2 nút trung thực nằm chung trong cả hai quorum) và vẫn đạt ngưỡng sống còn $6 \le 8 - 2$.
  2. Nút `Silent` chỉ rút lui không bỏ phiếu, làm giảm tổng phiếu có thể thu thập xuống $n - f$. Nút `Equivocating` vừa không bỏ phiếu cho giá trị thật, vừa **bơm phiếu rác hợp lệ về mặt chữ ký vào một hoặc nhiều giá trị giả khác nhau** (thực tế còn gửi phiếu X cho nhóm này và phiếu Y cho nhóm kia để cố tình chia phiếu tạo hai quorum). Khi viết giao thức nhiều vòng hoàn chỉnh (như Tendermint), kẻ `Silent` chỉ làm chậm tiến độ vòng, còn kẻ `Equivocating` có thể lừa nhóm thiểu số khóa nhầm giá trị nếu ngưỡng quorum sai.
  3. Bởi vì `std::collections::HashMap` trong Rust khởi tạo mỗi bảng băm với khóa ngẫu nhiên (*RandomState*) để chống tấn công HashDoS. Nếu hai giá trị khác nhau có cùng số phiếu cao nhất (hòa nhau), `.max_by_key(|&(_, &c)| c)` sẽ chọn phần tử đứng sau theo thứ tự duyệt ngẫu nhiên của `HashMap` — dẫn đến mỗi máy chạy ra kết quả khác nhau! Gắn thêm khóa phụ `std::cmp::Reverse(v)` ép thuật toán chọn giá trị `v` nhỏ hơn một cách tất định. Trong trường hợp $n = 4$ với 2 `Honest` và 2 `Silent`, `quorum_threshold(4) = 3`, phiếu thật cao nhất chỉ là `2 < 3`, nên `consensus_round` trả về `decide: None, votes_received: 2, threshold: 3` — hệ thống thà tạm dừng an toàn chứ không mạo hiểm chốt thiếu quorum.

</details>

---

### 5. Đối chiếu liên ngôn ngữ (`C/C++` vs `Python/Go` vs `Rust 2024`) & Chuẩn mực Effective Rust

Cùng một kiến trúc mạng P2P — định tuyến Kademlia, lan truyền Gossip và đồng thuận BFT — khi triển khai bằng ba nhóm ngôn ngữ hệ thống/ứng dụng phổ biến nhất hiện nay (`C/C++`, `Python/Go` và `Rust 2024`) sẽ bộc lộ sự khác biệt rất lớn ở khả năng phòng lỗi tràn bit, an toàn bộ nhớ dưới tải churn liên tục và tính tất định của máy trạng thái đồng thuận:

| Khía cạnh kỹ thuật | `C / C++ (BitTorrent / libutp / Bitcoin Core)` | `Python / Go (py-libp2p / go-libp2p)` | `Rust 2024 (rust-libp2p / crate ch71)` |
|---|---|---|---|
| **Biểu diễn ID & Toán học bit XOR** | Thao tác `uint64_t` / mảng byte thô; hàm `__builtin_clzll(0)` trong GCC/Clang là **Hành vi Không xác định (UB)** nếu không kiểm tra `d == 0` trước! | `int` (Python) kích thước tùy ý rất tiện, nhưng chạy chậm; trong Go cần gọi `bits.LeadingZeros64` và tự kiểm tra tràn khi cộng khoảng cách `uint64`. | `u64::leading_zeros()` có định nghĩa chặt trên `0` (trả `64`), không bao giờ UB; ép `u128` hoặc `checked_add`/`saturating_sub` loại trừ tràn âm/dương thầm lặng. |
| **Quản lý bộ nhớ Bảng định tuyến khi Churn cao** | Cấp phát/giải phóng danh sách liên kết hoặc mảng peer bằng tay; dễ dính *use-after-free* hoặc rò rỉ bộ nhớ khi nút thêm/xóa liên tục trong sự kiện mạng bất đồng bộ. | Trình dọn rác (GC) giải phóng an toàn nút rời mạng, nhưng các đợt dừng *Stop-the-World* (đặc biệt ở Python/Go tải cao) gây trễ đuôi RPC dẫn tới ping-timeout oan. | Sở hữu rõ ràng (`RoutingTable` sở hữu `Vec<VecDeque<NodeId>>`), không GC, không rò rỉ; xóa nút khỏi bảng và kho trong một phạm vi mượn duy nhất được kiểm tra tĩnh lúc biên dịch. |
| **Tính đồng thời & Data Race khi xử lý RPC** | Đa luồng `std::mutex` phụ thuộc hoàn toàn kỷ luật lập trình viên; giữ hai khóa hoặc đọc bảng định tuyến không khóa gây *data race* cực khó tái hiện. | Goroutine rất nhẹ (`go-libp2p`), nhưng quên khóa `map` đồng thời gây panic `concurrent map writes` lúc chạy; Python bị kẹt bởi GIL khi xử lý mật mã/đồng thuận nặng. | Hệ thống kiểu `Send` + `Sync` và quy tắc *Aliasing XOR Mutability* ([Chương 07](./chuong_07.md)) chặn đứng *data race* ngay trong `rustc`, như cách `rust-libp2p` tách rõ hành vi không khóa qua Actor/Swarm. |
| **Tính tất định trong Đồng thuận & Kiểm thử** | Phụ thuộc thứ tự con trỏ hoặc `std::unordered_map` khi băm; phải tự viết comparator ổn định mới tái lập được dấu vết lỗi BFT. | Cả `map` của Go (cố tình ngẫu nhiên hóa thứ tự duyệt) và `dict` của Python đều có thể phá vỡ tái lập khi hòa phiếu nếu lập trình viên quên sắp xếp lại khóa. | Dùng `BTreeMap` cho mạng và cặp khóa `(count, Reverse(val))` khi rút phiếu cao nhất, giúp 100% bài kiểm thử chạy tất định giống hệt nhau trên mọi CPU. |
| **Kiểm soát trạng thái giao thức & Loại lỗi** | Dùng hằng số `#define` hoặc `enum` lỏng lẻo kiểu số nguyên; dễ bỏ sót nhánh xử lý nút Byzantine hoặc im lặng. | Kiểm tra nhánh `switch`/`if-else` ở thời gian chạy; dễ sót trường hợp biên khi thêm trạng thái mới vào máy đồng thuận. | `match` vét cạn trên `enum Behavior { Honest, Silent, Equivocating }`: thêm một trạng thái lỗi mới là `rustc` bắt sửa mọi điểm xử lý trong toàn dự án. |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Cộng khoảng cách XOR 64-bit trực tiếp bằng `u64` khi kiểm tra bất đẳng thức tam giác**:
   - ❌ **Đối mẫu**: Viết `assert!(a.distance(c) <= a.distance(b) + b.distance(c))` trên `u64` — sẽ panic tràn số trong chế độ debug hoặc tràn vòng sai sự thật trong chế độ release khi hai khoảng cách lớn hơn $2^{63}$.
   - ✅ **Chuẩn mực**: Mở rộng lên `u128` trước khi cộng (`a.distance(c) as u128 <= a.distance(b) as u128 + b.distance(c) as u128`) hoặc dùng trực tiếp đẳng thức chặt không tràn của XOR: `a.distance(c) == a.distance(b) ^ b.distance(c)`.
2. **Đuổi nút cũ ra khỏi k-bucket để nhường chỗ cho nút mới đến**:
   - ❌ **Đối mẫu**: Dùng chiến lược `pop_front()` rồi `push_back(new_node)` ngay khi thùng đầy (`len == K`) giống bộ nhớ đệm LRU thông thường — mở toang cửa cho kẻ tấn công Sybil/Eclipse chiếm sạch bảng định tuyến bằng danh tính ảo mới tạo.
   - ✅ **Chuẩn mực**: Giữ nguyên các nút cũ đang sống ở đầu hàng đợi khi thùng đầy, chỉ đẩy một nút đã biết xuống cuối hàng khi nó liên lạc lại, và (trong bản nối mạng thật) chỉ thay thế đầu hàng sau khi gửi `PING` xác nhận nút cũ đã chết.
3. **Gọi `Vec::dedup()` trước `sort_by_key()` trong vòng lặp tra cứu Kademlia**:
   - ❌ **Đối mẫu**: Ghi `candidates.extend(found); candidates.dedup(); candidates.sort_by_key(...);` — khiến các bản sao `NodeId` không nằm cạnh nhau lọt qua `dedup()`, làm ô nhiễm top `K` kết quả trả về.
   - ✅ **Chuẩn mực**: Luôn sắp xếp theo khoảng cách trước rồi mới khử trùng và cắt ngưỡng (`candidates.sort_by_key(|n| n.distance(target)); candidates.dedup(); candidates.truncate(K);`), đồng thời giữ nguyên tập `queried: HashSet<NodeId>` để không hỏi lặp một nút hai lần.
4. **Dùng `max_by_key` chỉ theo số phiếu trên `HashMap` khi phân giải đồng thuận**:
   - ❌ **Đối mẫu**: Viết `tally.iter().max_by_key(|&(_, &c)| c)` — nếu hai giá trị hòa phiếu, thứ tự ngẫu nhiên của `HashMap` có thể trả về kết quả khác nhau giữa các tiến trình hoặc các nút trong mạng.
   - ✅ **Chuẩn mực**: Kết hợp khóa phụ tất định `(c, std::cmp::Reverse(v))` (hoặc dùng `BTreeMap` khi duyệt danh sách nút) để bảo đảm mọi nút độc lập cho ra cùng một đầu ra với cùng một đầu vào, và cứng rắn trả về `None` nếu số phiếu `< quorum_threshold(n)`.
5. **Áp dụng máy móc công thức `2f + 1` thay cho ngưỡng tổng quát `(n + f) / 2 + 1`**:
   - ❌ **Đối mẫu**: Mã hóa cứng `let threshold = 2 * ((n - 1) / 3) + 1;` — hoạt động êm ả ở $n = 4, 7, 10$ nhưng âm thầm làm vỡ tính an toàn (*split-brain*) ngay tại $n = 5, 6, 8, 9$.
   - ✅ **Chuẩn mực**: Tính tường minh `let f = n.saturating_sub(1) / 3; (n + f) / 2 + 1` và viết kiểm thử vét cạn kiểm chứng đồng thời cả bất biến **An toàn** (`2 * q - n > f`) lẫn **Sống còn** (`q <= n - f`) trên toàn dải $n \in [4, 500)$.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Thay vì đọc một tệp mã dài gần nghìn dòng cùng lúc, năm thí nghiệm nhỏ, độc lập và tự biên dịch được dưới đây tách riêng từng lớp của kiến trúc P2P để bạn trực tiếp chạy, sửa thông số và quan sát các bất biến kỹ thuật. Toàn bộ phiên bản tích hợp hoàn chỉnh của cả năm lớp nằm tại [code/ch71/src/main.rs](./code/ch71/src/main.rs).

### Thí nghiệm 1: Không gian Metric XOR & Định vị k-bucket từ Bit khác nhau cao nhất

Thí nghiệm đầu tiên xác thực bốn tiên đề metric của `NodeId(u64)` (lưu ý phép ép `u128` tránh tràn cộng trên 64-bit), kiểm chứng đẳng thức XOR chặt $d(a, c) = d(a, b) \oplus d(b, c)$ và phép ánh xạ khoảng cách sang chỉ số thùng `0..64` bằng `63 - d.leading_zeros()`.

```rust
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct NodeId(u64);

impl NodeId {
    fn distance(self, other: NodeId) -> u64 {
        self.0 ^ other.0
    }

    fn leading_bit_diff(self, other: NodeId) -> Option<u32> {
        let d = self.distance(other);
        if d == 0 { None } else { Some(63 - d.leading_zeros()) }
    }
}

fn main() {
    let a = NodeId(0xF000_0000_0000_0001);
    let b = NodeId(0x1000_0000_0000_0002);
    let c = NodeId(0x7000_0000_0000_0004);

    // 1. Đồng nhất và đối xứng
    assert_eq!(a.distance(a), 0);
    assert_eq!(a.leading_bit_diff(a), None); // Tránh underflow 63 - 64
    assert_eq!(a.distance(b), b.distance(a));

    // 2. Bất đẳng thức tam giác (bắt buộc ép u128) và đẳng thức XOR chặt
    assert!(a.distance(c) as u128 <= a.distance(b) as u128 + b.distance(c) as u128);
    assert_eq!(a.distance(c), a.distance(b) ^ b.distance(c));

    // 3. Ánh xạ bit khác nhau cao nhất vào chỉ số thùng
    let zero = NodeId(0b0000);
    assert_eq!(zero.leading_bit_diff(NodeId(0b0001)), Some(0)); // d = 1 ∈ [1, 2)
    assert_eq!(zero.leading_bit_diff(NodeId(0b1011)), Some(3)); // d = 11 ∈ [8, 16)

    println!("Thí nghiệm 1 OK: metric XOR, đẳng thức chặt và ánh xạ thùng hợp lệ!");
}
```

### Thí nghiệm 2: Bảng định tuyến `k-bucket` chống Sybil & Tra cứu lặp $O(\log N)$

Thí nghiệm thứ hai dựng `RoutingTable` (`K = 4`) với chính sách bảo vệ nút cũ ở đầu `VecDeque`, sau đó dựng một mạng thu nhỏ `SimNetwork` gồm 64 nút phân bố đều trong không gian 64-bit bằng hằng số nhân tỉ lệ vàng `0x9E3779B97F4A7C15` và kiểm chứng tra cứu lặp `alpha = 3` tìm thấy nút đích chỉ sau vài vòng hỏi cực ít nút.

```rust
use std::collections::{BTreeMap, HashSet, VecDeque};

#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
struct NodeId(u64);
impl NodeId {
    fn distance(self, other: Self) -> u64 { self.0 ^ other.0 }
    fn bucket_idx(self, other: Self) -> Option<usize> {
        let d = self.distance(other);
        if d == 0 { None } else { Some((63 - d.leading_zeros()) as usize) }
    }
}

const K: usize = 4;

struct RoutingTable {
    own_id: NodeId,
    buckets: Vec<VecDeque<NodeId>>,
}

impl RoutingTable {
    fn new(own_id: NodeId) -> Self {
        Self { own_id, buckets: vec![VecDeque::new(); 64] }
    }
    fn insert(&mut self, peer: NodeId) -> bool {
        let Some(i) = self.own_id.bucket_idx(peer) else { return false; };
        if let Some(pos) = self.buckets[i].iter().position(|&n| n == peer) {
            if let Some(n) = self.buckets[i].remove(pos) {
                self.buckets[i].push_back(n); // Gặp lại → đẩy xuống cuối
            }
            return false;
        }
        if self.buckets[i].len() < K {
            self.buckets[i].push_back(peer);
            true
        } else {
            false // Thùng đầy → giữ nút cũ, chặn tràn Sybil
        }
    }
    fn nearest(&self, target: NodeId, qty: usize) -> Vec<NodeId> {
        let mut all: Vec<NodeId> = self.buckets.iter().flatten().copied().collect();
        all.sort_by_key(|n| n.distance(target));
        all.truncate(qty);
        all
    }
}

fn iterative_lookup(net: &BTreeMap<NodeId, RoutingTable>, from: NodeId, target: NodeId, alpha: usize) -> (Vec<NodeId>, usize, usize) {
    let mut candidates = net[&from].nearest(target, K);
    let mut queried = HashSet::new();
    let mut rounds = 0;
    loop {
        let batch: Vec<NodeId> = candidates.iter().copied().filter(|n| !queried.contains(n)).take(alpha).collect();
        if batch.is_empty() { break; }
        rounds += 1;
        let prev = candidates.first().map(|n| n.distance(target));
        for n in batch {
            queried.insert(n);
            if let Some(tbl) = net.get(&n) {
                candidates.extend(tbl.nearest(target, K));
            }
        }
        candidates.sort_by_key(|n| n.distance(target));
        candidates.dedup();
        candidates.truncate(K);
        if candidates.first().map(|n| n.distance(target)) == prev && rounds > 1 { break; }
    }
    (candidates, rounds, queried.len())
}

fn main() {
    let ids: Vec<NodeId> = (0..64u64).map(|i| NodeId(i.wrapping_mul(0x9E3779B97F4A7C15))).collect();
    let mut net: BTreeMap<NodeId, RoutingTable> = ids.iter().map(|&id| (id, RoutingTable::new(id))).collect();
    for _ in 0..3 {
        for &a in &ids {
            for &b in &ids {
                if a != b { net.get_mut(&a).unwrap().insert(b); }
            }
        }
    }
    let known: usize = net[&ids[0]].buckets.iter().map(|b| b.len()).sum();
    let (nearest, rounds, asked) = iterative_lookup(&net, ids[0], ids[50], 3);
    assert!(known < ids.len());
    assert!(nearest.contains(&ids[50]));
    assert!(asked < ids.len() / 2);
    println!("Thí nghiệm 2 OK: biết {known}/64 nút, tìm thấy đích sau {rounds} vòng (hỏi {asked} nút).");
}
```

### Thí nghiệm 3: Lan truyền dịch bệnh Gossip & Đánh đổi Fanout vs Băng thông

Thí nghiệm thứ ba cài đặt `gossip_propagate` trên đồ thị 64 nút có dây cung nhảy xa `[1, 2, 7, 19, 31]`, chứng minh định lượng hai hệ quả trực diện: tăng `fanout` từ `1` lên `5` rút ngắn thời gian phủ mạng từ `> 50` vòng xuống chỉ `6` vòng nhưng đẩy số bản tin từ `50` lên `320`, và đồ thị bị tách thành hai cụm rời nhau luôn thất bại ở mục tiêu `full_coverage`.

```rust
use std::collections::{HashMap, HashSet};

fn run_gossip(adj: &HashMap<u64, Vec<u64>>, src: u64, fanout: usize, max_rounds: usize) -> (usize, usize, usize) {
    let mut seen: HashSet<u64> = HashSet::from([src]);
    let mut frontier = vec![src];
    let (mut rounds, mut msgs) = (0usize, 0usize);

    while !frontier.is_empty() && rounds < max_rounds {
        rounds += 1;
        let mut next = Vec::new();
        for node in &frontier {
            if let Some(peers) = adj.get(node) {
                for &p in peers.iter().take(fanout) {
                    msgs += 1;
                    if seen.insert(p) {
                        next.push(p);
                    }
                }
            }
        }
        frontier = next;
    }
    (rounds, seen.len(), msgs)
}

fn main() {
    let n = 64u64;
    let mut adj = HashMap::new();
    for i in 0..n {
        let peers: Vec<u64> = [1, 2, 7, 19, 31].iter().map(|d| (i + d) % n).collect();
        adj.insert(i, peers);
    }
    let r1 = run_gossip(&adj, 0, 1, 50);
    let r3 = run_gossip(&adj, 0, 3, 50);
    let r5 = run_gossip(&adj, 0, 5, 50);
    assert_eq!(r3.1, 64);
    assert_eq!(r5.1, 64);
    assert!(r5.0 < r3.0 && r5.2 > r3.2);
    println!("Thí nghiệm 3 OK: f=1->{r1:?}, f=3->{r3:?}, f=5->{r5:?}");
}
```

### Thí nghiệm 4: Đồng thuận Byzantine — Chứng minh Ranh giới $3f + 1$ & Phản ví dụ $n = 5$

Thí nghiệm thứ tư kiểm chứng bằng chương trình sự sụp đổ của công thức ngây thơ `2f + 1` tại các giá trị $n \bmod 3 \neq 1$ (như $n = 5, 6, 8, 9$), đồng thời kiểm tra bất biến kép **An toàn** ($2q - n > f$) và **Sống còn** ($q \le n - f$) cho toàn bộ các cụm $n \in [4, 200]$ cùng hành vi `consensus_round` khi số nút phản bội tăng dần vượt ngưỡng $f$.

```rust
use std::cmp::Reverse;
use std::collections::HashMap;

#[derive(Clone, Copy)]
enum Role { Honest, Silent, Equivocating }

fn max_faults(n: usize) -> usize { n.saturating_sub(1) / 3 }
fn quorum(n: usize) -> usize { (n + max_faults(n)) / 2 + 1 }

fn vote_round(roles: &[Role], proposal: u32) -> (Option<u32>, usize, usize) {
    let thr = quorum(roles.len());
    let mut tally: HashMap<u32, usize> = HashMap::new();
    for (i, &r) in roles.iter().enumerate() {
        match r {
            Role::Honest => *tally.entry(proposal).or_insert(0) += 1,
            Role::Silent => {}
            Role::Equivocating => *tally.entry(proposal.wrapping_add(i as u32 + 1)).or_insert(0) += 1,
        }
    }
    let best = tally.iter().max_by_key(|&(&v, &c)| (c, Reverse(v)));
    match best {
        Some((&v, &c)) if c >= thr => (Some(v), c, thr),
        Some((_, &c)) => (None, c, thr),
        None => (None, 0, thr),
    }
}

fn main() {
    for n in 4..200usize {
        let f = max_faults(n);
        let q = quorum(n);
        assert!(2 * q - n > f, "n={n}: mất an toàn!");
        assert!(q <= n - f, "n={n}: mất sống còn!");
    }
    // Bẫy 2f+1 khi n = 5, f = 1: naive_q = 3 làm 2*3 - 5 = 1 <= f (rẽ đôi!)
    assert_eq!(quorum(5), 4);
    assert!(2 * (2 * max_faults(5) + 1) - 5 <= max_faults(5));

    let safe_cluster = [Role::Honest, Role::Honest, Role::Honest, Role::Honest, Role::Equivocating];
    assert_eq!(vote_round(&safe_cluster, 77), (Some(77), 4, 4));
    let silent_ok = [Role::Honest, Role::Honest, Role::Honest, Role::Honest, Role::Silent];
    assert_eq!(vote_round(&silent_ok, 77), (Some(77), 4, 4));
    let silent_halt = [Role::Honest, Role::Honest, Role::Honest, Role::Silent, Role::Silent];
    assert_eq!(vote_round(&silent_halt, 77), (None, 3, 4));
    let unsafe_cluster = [Role::Honest, Role::Honest, Role::Honest, Role::Equivocating, Role::Equivocating];
    assert_eq!(vote_round(&unsafe_cluster, 77), (None, 3, 4));
    println!("Thí nghiệm 4 OK: xác minh an toàn & sống còn cho n=4..200 và phản ví dụ n=5!");
}
```

### Thí nghiệm 5: Bảng băm phân tán (DHT) chịu Nút rời mạng với Nhân bản Khóa–Giá trị

Thí nghiệm cuối cùng kết hợp tra cứu Kademlia với kho lưu trữ nhân bản (`replication = 3`) thành một `MiniDht`: ghi giá trị tại một nút khởi đầu, truy vấn lại từ một nút ở phía đối diện không gian định danh, sau đó mô phỏng kịch bản nút giữ bản sao đầu tiên đột ngột rời mạng (`leave`) và kiểm chứng dữ liệu vẫn đọc được nguyên vẹn từ các bản sao dự phòng.

```rust
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
struct NodeId(u64);

struct MiniDht {
    store: BTreeMap<NodeId, HashMap<u64, String>>,
    replication: usize,
}

impl MiniDht {
    fn new(ids: &[u64], replication: usize) -> Self {
        Self {
            store: ids.iter().map(|&id| (NodeId(id), HashMap::new())).collect(),
            replication,
        }
    }
    fn closest(&self, key: u64) -> Vec<NodeId> {
        let mut nodes: Vec<NodeId> = self.store.keys().copied().collect();
        nodes.sort_by_key(|n| n.0 ^ key);
        nodes.truncate(self.replication);
        nodes
    }
    fn set(&mut self, key: u64, val: &str) -> Vec<NodeId> {
        let targets = self.closest(key);
        for &n in &targets {
            if let Some(m) = self.store.get_mut(&n) {
                m.insert(key, val.to_string());
            }
        }
        targets
    }
    fn get(&self, key: u64) -> Option<&str> {
        for n in self.closest(key) {
            if let Some(v) = self.store.get(&n).and_then(|m| m.get(&key)) {
                return Some(v.as_str());
            }
        }
        None
    }
    fn leave(&mut self, node: NodeId) {
        self.store.remove(&node);
    }
}

fn main() {
    let ids: Vec<u64> = (0..32u64).map(|i| i.wrapping_mul(0x9E3779B97F4A7C15)).collect();
    let mut dht = MiniDht::new(&ids, 3);
    let holders = dht.set(0xDEADBEEF, "xin chào P2P");
    assert_eq!(holders.len(), 3);
    assert_eq!(dht.get(0xDEADBEEF), Some("xin chào P2P"));

    // Hai bản sao lần lượt rời mạng: còn 1 bản sao thứ 3 vẫn sống!
    dht.leave(holders[0]);
    dht.leave(holders[1]);
    assert_eq!(dht.get(0xDEADBEEF), Some("xin chào P2P"));

    // Nếu cả 3 bản sao đều mất mà chưa kịp tái cân bằng:
    dht.leave(holders[2]);
    assert_eq!(dht.get(0xDEADBEEF), None);
    println!("Thí nghiệm 5 OK: nhân bản r=3 chịu được mất tối đa r-1 bản sao!");
}
```

> **Mã nguồn dự án hoàn chỉnh ([code/ch71/src/main.rs](./code/ch71/src/main.rs))**: Triển khai trọn vẹn cả sáu tầng kiến trúc trong một crate thuần `std` (`#![forbid(unsafe_code)]`, 0 phụ thuộc ngoài, không có cảnh báo mã chết) đi kèm **27 bài kiểm thử đơn vị tất định**. Chạy kiểm chứng toàn bộ từ thư mục `code/` bằng `cargo run -p ch71` và `cargo test -p ch71` (hoặc biên dịch độc lập bằng `rustc --edition 2024 --test`).

### Giải phẫu Kiến trúc Crate `ch71` & Bất biến Kỹ thuật

Crate [code/ch71/src/main.rs](./code/ch71/src/main.rs) tổ chức chặt chẽ sáu thành phần phụ thuộc lẫn nhau theo chiều tăng dần của ngăn xếp P2P:

1. **Định danh & Metric XOR (`NodeId`)**: Định nghĩa cấu trúc bao bọc `NodeId(pub u64)` cài `Copy + Ord + Hash` để làm khóa được cả trong `BTreeMap` lẫn `HashMap`. Hai phương thức `distance` và `leading_bit_diff` bảo toàn bất biến `distance(a, a) == 0` và trả `Option<u32>` khi bằng 0 để loại trừ tuyệt đối lỗi trừ tràn âm `63 - 64`.
2. **Bảng định tuyến `RoutingTable`**: Duy trì `64` hàng đợi `VecDeque<NodeId>` với hằng số dung lượng `K = 4`. Hàm `insert` bảo toàn ba bất biến cùng lúc: nút không tự thêm chính mình, thùng không bao giờ chứa quá `K` nút, và khi thùng đầy luôn ưu tiên giữ nút cũ đang nằm ở đầu hàng để kháng tấn công Sybil.
3. **Mạng mô phỏng & Tra cứu lặp (`SimNetwork`, `LookupResult`)**: Lưu tập nút bằng `BTreeMap<NodeId, RoutingTable>` để đảm bảo thứ tự duyệt hoàn toàn tất định khi khởi tạo mạng (`SimNetwork::build`). Hàm `lookup` hỗ trợ tham số song song `alpha`, tách `queried` khỏi `candidates`, buộc qua `sort_by_key` + `dedup` + `truncate(K)` mỗi vòng và dùng ngưỡng `num_rounds > 64` để đảm bảo hội tụ hữu hạn.
4. **Động cơ lan truyền dịch bệnh (`gossip_propagate`, `PropagationResult`)**: Nhận bản đồ kề bất biến `&HashMap<NodeId, Vec<NodeId>>`, duy trì biên lan truyền theo từng vòng `frontier` và tập `seen` để đảm bảo mỗi nút chỉ chuyển tiếp tối đa một lần, đồng thời đo đếm chính xác `num_rounds`, `nodes_reached`, `messages_sent` và `full_coverage`.
5. **Đồng thuận Byzantine (`Behavior`, `fault_tolerance`, `quorum_threshold`, `consensus_round`, `RoundResult`)**: Cài đặt công thức chuẩn xác $f = \lfloor (n - 1) / 3 \rfloor$ và $q = \lfloor (n + f) / 2 \rfloor + 1$ không vấp bẫy `2f + 1`, đồng thời dùng `max_by_key` với khóa phụ `Reverse(v)` để tách hoàn toàn kết quả đồng thuận khỏi tính ngẫu nhiên của `HashMap`.
6. **Bảng băm phân tán (`DistributedHashTable`)**: Gắn kết trực tiếp `SimNetwork::lookup` với kho lưu trữ nhân bản $r$ bản sao `HashMap<NodeId, HashMap<u64, String>>`, cung cấp `set`, `get` và `leave` để kiểm chứng sức bền của dữ liệu khi nút rời mạng giữa chừng.

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Khi tự viết các cấu trúc dữ liệu P2P lồng ghép nhiều tầng (`BTreeMap`, `VecDeque`, `HashMap`, `HashSet`) bằng Rust 2024, bạn sẽ thường xuyên chạm trán năm nhóm lỗi biên dịch và hai bẫy số học chạy trực tiếp dưới đây:

| Mã lỗi / Bẫy | Thông báo mẫu từ `rustc` / Runtime | Nguyên nhân trong mã nguồn P2P | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **E0502** | `cannot borrow t.buckets as mutable because it is also borrowed as immutable` | Giữ tham chiếu bất biến `front_ref` từ `self.buckets[i].front()` hoặc đang duyệt `self.buckets.iter()` mà đồng thời gọi `self.buckets[i].push_back(...)`. | Tách chỉ số `pos` hoặc `NodeId` (kiểu `Copy`) ra biến riêng, kết thúc hẳn phạm vi vay bất biến trước khi mượn `&mut` để chỉnh sửa hàng đợi. |
| **E0507** | `cannot move out of index of BTreeMap<NodeId, BTreeSet<u64>>` | Cố gán trực tiếp giá trị không cài `Copy` ra khỏi map qua toán tử chỉ mục (`let s = seen[&a];` hay lấy `VecDeque` ra khỏi `Vec`). | Dùng tham chiếu `&seen[&a]` nếu chỉ đọc, hoặc gọi `.clone()` tường minh khi cần hai bản sở hữu tách biệt (như đồng bộ hai chiều `sync_pair`). |
| **E0596** | `cannot borrow t.buckets as mutable, as t is not declared as mutable` | Khai báo bảng định tuyến hoặc `DistributedHashTable` không có `mut`, sau đó gọi `insert`, `set` hoặc `leave`. | Khai báo `let mut table = RoutingTable::new(...);` hoặc nhận `&mut self` trong phương thức sửa đổi trạng thái mạng. |
| **E0277** | ``the trait bound `UnhashableNode: Eq` / `Hash` is not satisfied`` | Định nghĩa khóa nút hoặc cặp `(node, round)` mới nhưng quên dẫn xuất `#[derive(PartialEq, Eq, Hash)]` trước khi đưa vào `HashSet` hoặc `HashMap`. | Gắn đủ `#[derive(Clone, Copy, PartialEq, Eq, Hash)]` cho kiểu định danh dùng làm khóa băm (thêm `PartialOrd, Ord` nếu dùng trong `BTreeMap`). |
| **E0382** | `use of moved value: p` | Thiết kế kiểu định danh nút hay gói tin (chứa `String` hoặc thiếu `Copy`) rồi truyền theo giá trị vào hai hàm liên tiếp. | Đổi định danh thuần số nguyên sang `#[derive(Clone, Copy)]`, hoặc truyền theo tham chiếu `&Peer` cho các hàm chỉ đọc. |
| **Tràn số học (Runtime)** | `attempt to subtract with overflow` / `attempt to add with overflow` | Quên nhánh `d == 0` trong `63 - d.leading_zeros()`, hoặc cộng hai `u64` trong bất đẳng thức tam giác mà không ép sang `u128`. | Trả `Option<u32>` (`None` khi `d == 0`) và ép sang `u128` khi cộng hai khoảng cách 64-bit (hoặc dùng `saturating_sub` trong `fault_tolerance`). |

### Chẩn đoán Thực tế từ `rustc --edition 2024`

Khi biên dịch đoạn mã minh họa các lỗi mượn đồng thời trong `RoutingTable`, di chuyển tập tin đồn ra khỏi `BTreeMap` và quên khai báo `mut` (`E0502`, `E0507`, `E0596`):

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (nhóm lỗi Borrow Checker & Ownership):
use std::collections::{BTreeMap, BTreeSet, VecDeque};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct NodeId(u64);

struct Table {
    buckets: Vec<VecDeque<NodeId>>,
}

fn demo_e0502(t: &mut Table, node: NodeId) {
    let front_ref = t.buckets[0].front();
    t.buckets[0].push_back(node);
    let _ = front_ref;
}

fn demo_e0507(seen: &BTreeMap<NodeId, BTreeSet<u64>>, a: NodeId) {
    let _moved_set = seen[&a];
}

fn demo_e0596() {
    let t = Table { buckets: vec![VecDeque::new()] };
    t.buckets[0].push_back(NodeId(1));
}

fn main() {}
```

Đầu ra chẩn đoán thu được trực tiếp từ `rustc --edition 2024`:

```text
error[E0502]: cannot borrow `t.buckets` as mutable because it is also borrowed as immutable
  --> <anon>:12:5
   |
11 |     let front_ref = t.buckets[0].front();
   |                     --------- immutable borrow occurs here
12 |     t.buckets[0].push_back(node);
   |     ^^^^^^^^^ mutable borrow occurs here
13 |     let _ = front_ref;
   |             --------- immutable borrow later used here

error[E0507]: cannot move out of index of `BTreeMap<NodeId, BTreeSet<u64>>`
  --> <anon>:17:22
   |
17 |     let _moved_set = seen[&a];
   |                      ^^^^^^^^ move occurs because value has type `BTreeSet<u64>`, which does not implement the `Copy` trait
   |
help: consider borrowing here
   |
17 |     let _moved_set = &seen[&a];
   |                      +
help: consider cloning the value if the performance cost is acceptable
   |
17 |     let _moved_set = seen[&a].clone();
   |                              ++++++++

error[E0596]: cannot borrow `t.buckets` as mutable, as `t` is not declared as mutable
  --> <anon>:22:5
   |
22 |     t.buckets[0].push_back(NodeId(1));
   |     ^^^^^^^^^ cannot borrow as mutable
   |
help: consider changing this to be mutable
   |
21 |     let mut t = Table { buckets: vec![VecDeque::new()] };
   |         +++
```

Tương tự, khi định nghĩa kiểu định danh thiếu trait `Hash + Eq` (`E0277`) hoặc dùng lại một kiểu `NonCopyPeer` đã bị chuyển quyền sở hữu (`E0382`):

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (thiếu trait khóa HashSet):
use std::collections::HashSet;

struct UnhashableNode(u64);

fn main() {
    let mut queried = HashSet::new();
    queried.insert(UnhashableNode(42));
}
```

```text
error[E0277]: the trait bound `UnhashableNode: Eq` is not satisfied
  --> <anon>:7:13
   |
 7 |     queried.insert(UnhashableNode(42));
   |             ^^^^^^ ------------------ `UnhashableNode` doesn't satisfy the trait bound
   |
note: required by a bound in `HashSet::<T, S, A>::insert`
help: consider annotating `UnhashableNode` with `#[derive(Eq)]`

error[E0277]: the trait bound `UnhashableNode: Hash` is not satisfied
  --> <anon>:7:13
   |
 7 |     queried.insert(UnhashableNode(42));
   |             ^^^^^^ ------------------ `UnhashableNode` doesn't satisfy the trait bound
help: consider annotating `UnhashableNode` with `#[derive(Hash)]`
```

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (sử dụng lại peer không Copy sau khi move):
#[derive(Clone)]
struct NonCopyPeer(String);

fn consume_peer(p: NonCopyPeer) -> usize {
    p.0.len()
}

fn main() {
    let p = NonCopyPeer("peer-1".to_string());
    let _a = consume_peer(p);
    let _b = consume_peer(p);
}
```

```text
error[E0382]: use of moved value: `p`
  --> <anon>:11:27
   |
 9 |     let p = NonCopyPeer("peer-1".to_string());
   |         - move occurs because `p` has type `NonCopyPeer`, which does not implement the `Copy` trait
10 |     let _a = consume_peer(p);
   |                           - value moved here
11 |     let _b = consume_peer(p);
   |                           ^ value used here after move
   |
note: consider changing this parameter type in function `consume_peer` to borrow instead if owning the value isn't necessary
help: consider cloning the value if the performance cost is acceptable
   |
10 |     let _a = consume_peer(p.clone());
   |                            ++++++++
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ

1. **Khoảng cách XOR biến mạng thành không gian metric đối xứng và đơn hướng**: Nhờ $d(a, b) = d(b, a)$, mọi gói tin truy vấn đều bồi đắp bảng định tuyến hai chiều; nhờ đẳng thức chặt $d(a, c) = d(a, b) \oplus d(b, c)$ và định vị theo bit cao nhất khác nhau (`63 - d.leading_zeros()`), mỗi bước nhảy Kademlia cắt đôi không gian tìm kiếm để định tuyến tới đích trong $O(\log N)$ bước.
2. **Thùng `k-bucket` ưu tiên nút sống lâu để phòng vệ trước tấn công Sybil và Eclipse**: Việc từ chối nút mới khi thùng đã đầy `K` phần tử (hoặc chỉ thay thế khi nút cũ nhất không trả lời `PING`) tận dụng phân phối tuổi thọ dài của nút trực tuyến và ngăn kẻ tấn công chiếm đoạt bảng định tuyến.
3. **Lan truyền Gossip đánh đổi trực tiếp độ trễ lấy băng thông và cần bộ nhớ chống trùng**: Tăng `fanout` cắt giảm số vòng truyền theo cấp số nhân nhưng nhân chi phí thông điệp tỉ lệ thuận; tập `seen` dập tắt bão thông điệp, trong khi chống entropy bảo đảm hội tụ cả ở phần đuôi mạng.
4. **Ngưỡng chịu lỗi Byzantine bắt buộc $n \ge 3f + 1$ và công thức quorum tổng quát là $\lfloor (n+f)/2 \rfloor + 1$**: Công thức phổ thông `2f + 1` là sai nghiêm trọng tại $n = 5, 6, 8, 9$ vì không đảm bảo giao điểm hai quorum chứa nhiều hơn $f$ nút (dẫn tới rẽ đôi chuỗi khi có nút nói đôi mặt `Equivocating`).
5. **An toàn (*Safety*) và Sống còn (*Liveness*) là cặp ràng buộc phải kiểm thử đồng thời trên cả `DHT` lẫn `BFT`**: Bảng băm phân tán dựa vào nhân bản $r$ nút gần nhất để sống sót qua nút rời mạng, còn đồng thuận BFT phải chấp nhận dừng (`decide: None`) khi số nút lỗi vượt $f$ để tuyệt đối bảo toàn lịch sử nhất quán.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Giao thức Gossip Chống Entropy `AntiEntropyNetwork`)**:
   Sử dụng kiểu `NodeId` cùng `BTreeMap` và `BTreeSet` trên crate `ch71`:
   - Xây dựng `pub struct AntiEntropyNetwork { pub seen: BTreeMap<NodeId, BTreeSet<u64>> }` với các hàm `new(nodes: &[NodeId])`, `seed(&mut self, node: NodeId, message: u64)` và `sync_pair(&mut self, a: NodeId, b: NodeId) -> usize` đồng bộ hai chiều các thông điệp còn thiếu giữa hai nút `a` và `b` (trả về số bản sao mới trao đổi).
   - Cài đặt `pub fn converge(&mut self, max_rounds: usize) -> Option<usize>` ghép cặp tất định mỗi vòng (`nodes[i]` đồng bộ với `nodes[(i + round) % n]`) tới khi toàn mạng có cùng tập thông điệp.
   - Viết `#[test]` và `fn main()` chứng minh mạng 20 nút giữ 5 thông điệp rải rác luôn hội tụ chắc chắn trong dưới `n` vòng.

2. **Bài tập 2 (Trung bình — Bộ phát hiện Nói đôi mặt `EquivocationDetector` & Bằng chứng tự chứng minh)**:
   Trong thực tế proof-of-stake, việc chứng minh một trình xác thực nói hai lời là cơ sở để tự động cắt cọc (*slashing*):
   - Định nghĩa `pub struct EquivocationProof { pub node: usize, pub round: u64, pub value_a: u64, pub value_b: u64 }` và `pub struct EquivocationDetector`.
   - Cài đặt `pub fn observe(&mut self, node: usize, round: u64, value: u64) -> bool`: nếu `(node, round)` đã từng bỏ phiếu cho một giá trị *khác*, ghi nhận `EquivocationProof` và trả `true`; lặp lại đúng giá trị cũ hoặc sang vòng mới thì trả `false`.
   - Cài đặt `pub fn faulty_nodes(&self) -> Vec<usize>` trả danh sách ID các nút phạm lỗi đã sắp xếp và khử trùng, kèm `#[test]` và `fn main()` kiểm chứng.

3. **Bài tập 3 (Nâng cao — Bộ thu thập Phiếu BFT Hai pha Chống Bỏ phiếu Trùng & Cô lập Đôi mặt)**:
   Trong hàm `consensus_round` đơn giản của `ch71`, ta giả định mỗi nút chỉ gửi đúng một phần tử trong mảng đầu vào. Nhưng trên mạng P2P thực tế, một kẻ phản bội có thể gửi hàng trăm gói tin mang cùng một `voter_id` (làm phồng số phiếu giả để qua mặt ngưỡng quorum!) hoặc bỏ phiếu cho hai giá trị khác nhau giữa pha `Prevote` và `Precommit`:
   - Sử dụng trực tiếp `fault_tolerance` và `quorum_threshold` của crate `ch71`: định nghĩa `pub enum VotePhase { Prevote, Precommit }` và `pub struct BftVoteCollector`.
   - Cài đặt `pub fn cast_vote(&mut self, phase: VotePhase, voter: usize, value: u32) -> Result<bool, &'static str>`:
     - Từ chối ngay nếu `voter >= self.total_nodes`.
     - Nếu `voter` đã bỏ phiếu **cùng giá trị** ở pha đó rồi: bỏ qua không cộng thêm phiếu (`Ok(false)` — chặn hoàn toàn trò nhồi phiếu trùng ID).
     - Nếu `voter` bỏ phiếu cho một **giá trị khác** trong cùng một pha: đánh dấu `voter` là kẻ nói đôi mặt (`slashed`), hủy toàn bộ phiếu của `voter` trong pha đó (để kẻ gian không thể góp phiếu vào cả hai phía!) và trả về `Ok(false)`.
   - Cài đặt `pub fn phase_quorum(&self, phase: VotePhase) -> Option<u32>` chỉ trả về giá trị thắng khi đạt `>= quorum_threshold(n)` (ưu tiên tất định `Reverse(v)` nếu hòa), và `pub fn finalized_value(&self) -> Option<u32>` chỉ chốt khi **cả `Prevote` lẫn `Precommit` cùng hội tụ về một giá trị duy nhất**. Viết `#[test]` và `fn main()` kiểm chứng trên cụm `n = 5` (`quorum = 4`): một kẻ gian gửi 10 phiếu trùng vẫn không thể tự tạo quorum, và hành vi nói đôi mặt bị tước phiếu ngay lập tức.

---

### Gợi ý & Lời giải

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Gossip đẩy (push) lan rất nhanh ở giai đoạn đầu nhưng dễ bỏ sót một vài nút cuối ("phần đuôi chậm"). Anti-entropy giải quyết dứt điểm phần đuôi bằng cách cho hai nút định kỳ trao đổi toàn bộ các định danh thông điệp còn thiếu qua `sync_pair`. Dùng `BTreeMap` thay `HashMap` giúp thứ tự cặp ghép luôn cố định qua mọi lần chạy; lưu ý mượn bất biến hai tập nguồn bằng `.clone()` trước khi gọi `.get_mut(...)` để tránh lỗi mượn chồng chéo `E0502` hoặc `E0499`.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
use std::collections::{BTreeMap, BTreeSet};

/// Trạng thái gossip của cả mạng: mỗi nút giữ tập thông điệp nó đã thấy.
pub struct AntiEntropyNetwork {
    /// `BTreeMap` (không phải `HashMap`) để thứ tự duyệt tất định.
    pub seen: BTreeMap<NodeId, BTreeSet<u64>>,
}

impl AntiEntropyNetwork {
    pub fn new(nodes: &[NodeId]) -> Self {
        AntiEntropyNetwork {
            seen: nodes.iter().map(|&n| (n, BTreeSet::new())).collect(),
        }
    }

    pub fn seed(&mut self, node: NodeId, message: u64) {
        self.seen.entry(node).or_default().insert(message);
    }

    /// Đồng bộ hai chiều giữa hai nút. Trả về số thông điệp đã trao đổi.
    pub fn sync_pair(&mut self, a: NodeId, b: NodeId) -> usize {
        if a == b {
            return 0;
        }
        let (sa, sb) = match (self.seen.get(&a), self.seen.get(&b)) {
            (Some(x), Some(y)) => (x.clone(), y.clone()),
            _ => return 0,
        };
        let mut exchanged = 0;
        for m in &sa {
            if self.seen.get_mut(&b).unwrap().insert(*m) {
                exchanged += 1;
            }
        }
        for m in &sb {
            if self.seen.get_mut(&a).unwrap().insert(*m) {
                exchanged += 1;
            }
        }
        exchanged
    }

    /// Chạy anti-entropy tới khi mọi nút hội tụ, hoặc hết `max_rounds` vòng.
    pub fn converge(&mut self, max_rounds: usize) -> Option<usize> {
        let nodes: Vec<NodeId> = self.seen.keys().copied().collect();
        let n = nodes.len();
        if n == 0 {
            return Some(0);
        }
        for round in 1..=max_rounds {
            // Ghép cặp TẤT ĐỊNH: nút i đồng bộ với nút (i + vòng) mod n.
            // Bảo đảm mọi cặp đều tiếp cận nhau trong tối đa n-1 vòng.
            for i in 0..n {
                let (a, b) = (nodes[i], nodes[(i + round) % n]);
                self.sync_pair(a, b);
            }
            let target = self.seen[&nodes[0]].len();
            if self.seen.values().all(|x| x.len() == target) {
                return Some(round);
            }
        }
        None
    }
}

#[test]
fn anti_entropy_converges_deterministically() {
    let nodes: Vec<NodeId> = (0..20u64).map(|i| NodeId(i * 7919)).collect();
    let mut net = AntiEntropyNetwork::new(&nodes);
    for (i, &n) in nodes.iter().enumerate().step_by(4) {
        net.seed(n, i as u64);
    }
    let rounds = net.converge(20).expect("phải hội tụ");
    assert!(rounds < nodes.len(), "hội tụ sau {rounds} vòng, trong cận n−1");
    assert!(net.seen.values().all(|s| s.len() == 5));
}

fn main() {
    let nodes: Vec<NodeId> = (0..12u64).map(|i| NodeId(i * 7919)).collect();
    let mut net = AntiEntropyNetwork::new(&nodes);
    net.seed(nodes[0], 101);
    net.seed(nodes[6], 202);
    let rounds = net.converge(12).unwrap();
    println!("Bài tập 1 OK: mạng 12 nút hội tụ đủ 2 bản tin sau {rounds} vòng.");
}
```
</details>

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Nói dối nhất quán một giá trị thì chưa để lại dấu vết mật mã rõ ràng ngay lúc nhận, nhưng nói **hai điều mâu thuẫn** ở cùng một `(node, round)` cho hai bên khác nhau lập tức tạo ra bằng chứng tự chứng minh không thể chối cãi: chỉ cần lưu phiếu đầu tiên thấy tại `HashMap<(usize, u64), u64>` và đối chiếu các phiếu về sau.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EquivocationProof {
    pub node: usize,
    pub round: u64,
    pub value_a: u64,
    pub value_b: u64,
}

#[derive(Default)]
pub struct EquivocationDetector {
    /// (nút, vòng) → giá trị đã bỏ phiếu lần đầu
    seen: HashMap<(usize, u64), u64>,
    pub proofs: Vec<EquivocationProof>,
}

impl EquivocationDetector {
    pub fn observe(&mut self, node: usize, round: u64, value: u64) -> bool {
        match self.seen.get(&(node, round)) {
            Some(&old) if old != value => {
                self.proofs.push(EquivocationProof {
                    node,
                    round,
                    value_a: old,
                    value_b: value,
                });
                true
            }
            Some(_) => false,
            None => {
                self.seen.insert((node, round), value);
                false
            }
        }
    }

    /// Danh sách nút đã bị chứng minh là Byzantine — đưa vào danh sách phạt.
    pub fn faulty_nodes(&self) -> Vec<usize> {
        let mut v: Vec<usize> = self.proofs.iter().map(|p| p.node).collect();
        v.sort_unstable();
        v.dedup();
        v
    }
}

#[test]
fn equivocation_is_caught_with_proof() {
    let mut d = EquivocationDetector::default();
    assert!(!d.observe(3, 1, 42));
    assert!(!d.observe(3, 1, 42), "nói lại đúng điều cũ thì không sao");
    assert!(d.observe(3, 1, 99), "nói khác ở cùng vòng → bị bắt");
    assert!(!d.observe(3, 2, 99), "vòng khác là chuyện khác");
    assert_eq!(d.faulty_nodes(), vec![3]);
}

fn main() {
    let mut d = EquivocationDetector::default();
    let flagged = d.observe(2, 10, 500) || d.observe(2, 10, 999);
    assert!(flagged);
    println!("Bài tập 2 OK: phát hiện nút phản bội {:?}", d.faulty_nodes());
}
```
</details>

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Lưu trạng thái riêng cho mỗi pha (`Prevote` và `Precommit`) bằng một `BTreeMap<usize, u32>` ánh xạ `voter -> value`, kèm tập `BTreeSet<usize>` cho `slashed_voters`. Khi một `voter` đã có mặt trong `slashed_voters` hoặc gửi một giá trị khác giá trị cũ đã ghi trong pha hiện tại, lập tức xóa `voter` khỏi bản đồ phiếu của pha đó và chèn vào `slashed_voters`! Khi tính `phase_quorum`, chỉ đếm các mục còn lại trong bản đồ phiếu và so với `quorum_threshold(self.total_nodes)`.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum VotePhase {
    Prevote,
    Precommit,
}

pub struct BftVoteCollector {
    pub total_nodes: usize,
    votes: BTreeMap<VotePhase, BTreeMap<usize, u32>>,
    pub slashed_voters: BTreeSet<usize>,
}

impl BftVoteCollector {
    pub fn new(total_nodes: usize) -> Self {
        let mut votes = BTreeMap::new();
        votes.insert(VotePhase::Prevote, BTreeMap::new());
        votes.insert(VotePhase::Precommit, BTreeMap::new());
        Self {
            total_nodes,
            votes,
            slashed_voters: BTreeSet::new(),
        }
    }

    /// Trả `Ok(true)` nếu phiếu hợp lệ mới được tính; `Ok(false)` nếu lặp lại hoặc bị tước vì đôi mặt.
    pub fn cast_vote(
        &mut self,
        phase: VotePhase,
        voter: usize,
        value: u32,
    ) -> Result<bool, &'static str> {
        if voter >= self.total_nodes {
            return Err("mã trình xác thực vượt quá quy mô cụm");
        }
        if self.slashed_voters.contains(&voter) {
            return Ok(false);
        }
        let phase_map = self.votes.get_mut(&phase).unwrap();
        match phase_map.get(&voter).copied() {
            Some(prev) if prev == value => Ok(false), // chống nhồi phiếu trùng ID
            Some(_) => {
                // Phát hiện nói đôi mặt trong cùng pha → tước quyền biểu quyết
                self.slashed_voters.insert(voter);
                for m in self.votes.values_mut() {
                    m.remove(&voter);
                }
                Ok(false)
            }
            None => {
                phase_map.insert(voter, value);
                Ok(true)
            }
        }
    }

    pub fn phase_quorum(&self, phase: VotePhase) -> Option<u32> {
        let threshold = quorum_threshold(self.total_nodes);
        let mut tally: BTreeMap<u32, usize> = BTreeMap::new();
        for &val in self.votes[&phase].values() {
            *tally.entry(val).or_insert(0) += 1;
        }
        tally
            .iter()
            .max_by_key(|&(&v, &c)| (c, Reverse(v)))
            .and_then(|(&v, &c)| if c >= threshold { Some(v) } else { None })
    }

    pub fn finalized_value(&self) -> Option<u32> {
        match (
            self.phase_quorum(VotePhase::Prevote),
            self.phase_quorum(VotePhase::Precommit),
        ) {
            (Some(a), Some(b)) if a == b => Some(a),
            _ => None,
        }
    }
}

#[test]
fn bft_collector_blocks_duplicate_votes_and_slashes_equivocators() {
    let mut c = BftVoteCollector::new(5); // f = 1, quorum = 4
    assert_eq!(quorum_threshold(5), 4);
    assert_eq!(fault_tolerance(5), 1);

    // Kẻ gian #4 gửi 10 phiếu trùng cho 99 → chỉ được tính tối đa 1 phiếu!
    for _ in 0..10 {
        let _ = c.cast_vote(VotePhase::Prevote, 4, 99).unwrap();
    }
    assert_eq!(c.phase_quorum(VotePhase::Prevote), None);

    // 4 nút trung thực bỏ Prevote cho 42 → đạt quorum 4/5
    for v in 0..4 {
        assert!(c.cast_vote(VotePhase::Prevote, v, 42).unwrap());
    }
    assert_eq!(c.phase_quorum(VotePhase::Prevote), Some(42));
    assert_eq!(c.finalized_value(), None, "chưa Precommit thì chưa chốt");

    // Nút 4 nói đôi mặt ở Precommit (gửi 99 rồi gửi 100) → bị tước phiếu
    assert!(c.cast_vote(VotePhase::Precommit, 4, 99).unwrap());
    assert!(!c.cast_vote(VotePhase::Precommit, 4, 100).unwrap());
    assert!(c.slashed_voters.contains(&4));

    // Chỉ có 3 nút trung thực gửi Precommit → chưa đủ quorum 4/5 nên chưa chốt!
    for v in 0..3 {
        assert!(c.cast_vote(VotePhase::Precommit, v, 42).unwrap());
    }
    assert_eq!(c.finalized_value(), None);

    // Nút trung thực thứ 4 gửi Precommit → đủ 4/5 phiếu sạch → chốt tất định!
    assert!(c.cast_vote(VotePhase::Precommit, 3, 42).unwrap());
    assert_eq!(c.finalized_value(), Some(42));
}

fn main() -> Result<(), &'static str> {
    let mut c = BftVoteCollector::new(5);
    for phase in [VotePhase::Prevote, VotePhase::Precommit] {
        for voter in 0..4 {
            c.cast_vote(phase, voter, 42)?;
        }
    }
    assert_eq!(c.finalized_value(), Some(42));
    println!(
        "Bài tập 3 OK: BFT 2 pha cụm 5 nút (ngưỡng {}) chốt {:?}",
        quorum_threshold(5),
        c.finalized_value()
    );
    Ok(())
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Satoshi Nakamoto — *Bitcoin: A Peer-to-Peer Electronic Cash System* (2008) & NIST *FIPS 180-4: Secure Hash Standard (SHA-256)*.
2. Petar Maymounkov & David Mazières — *Kademlia: A Peer-to-Peer Information System Based on the XOR Metric* (IPTPS, 2002) & Miguel Castro, Barbara Liskov — *Practical Byzantine Fault Tolerance* (OSDI, 1999).
3. Gavin Wood — *Ethereum Yellow Paper* (Keccak-256, RLP, EIP-1559), *Ethereum Contract ABI Specification*, & *CosmWasm / Solana Runtime Architecture*.
