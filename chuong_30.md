# Chương 30: Bảng băm, Đồ thị & Các thuật toán tìm kiếm, sắp xếp cốt lõi (Hash Tables, Graphs & Core Search/Sort Algorithms)

## Giới thiệu & Mục tiêu học tập

Tháng 12 năm 2011, hàng loạt máy chủ web dùng PHP, Python, Ruby và Java trên toàn cầu bỗng nhiên tê liệt chỉ vì những gói tin HTTP POST nặng vài kilobyte. Thủ phạm không phải lỗ hổng tràn bộ đệm hay khai thác SQL, mà là cuộc tấn công từ chối dịch vụ mang tên **HashDoS** (*Hash Collision DoS* — CVE-2011-4885 và CVE-2011-5034). Khi ứng dụng nhận tham số từ người dùng và đưa trực tiếp vào bảng băm mặc định không có khóa bí mật, kẻ tấn công chỉ việc tính trước hàng chục nghìn chuỗi có cùng giá trị băm. Cấu trúc vốn tự hào chạy ở $O(1)$ lập tức sụp đổ thành chuỗi dò $O(N)$ cho mỗi khóa, biến thao tác phân tích một yêu cầu HTTP thành thảm họa $O(N^2)$ khóa chặt nhân CPU suốt nhiều phút. Chính bài học xương máu này là lý do vì sao `HashMap` mặc định của Rust chọn hàm băm **SipHash 1-3** kết hợp hạt giống ngẫu nhiên hóa theo từng tiến trình (`RandomState`), chấp nhận chậm hơn vài nano-giây để đổi lấy lá chắn mật mã học trước dữ liệu thù địch.

Ở mảng thuật toán tìm kiếm và sắp xếp, những lỗi tưởng chừng sơ đẳng cũng có thể ngủ yên hàng thập kỷ trong hệ thống sản xuất. Năm 2006, Joshua Bloch công bố rằng hàm tìm kiếm nhị phân trong thư viện chuẩn Java đã chứa một lỗi tràn số âm thầm suốt chín năm trời: dòng lệnh kinh điển `int mid = (low + high) / 2` hoạt động hoàn hảo trên mọi bài kiểm thử nhỏ, nhưng ngay khi tổng `low + high` vượt ngưỡng $2^{31} - 1$, phép cộng tràn sang số âm và đánh sập phép truy xuất mảng. Tương tự, thuật toán Quicksort viết theo lối chọn phần tử cuối cùng sẽ trượt từ $O(N \log N)$ xuống $O(N^2)$ và làm nổ ngăn xếp cuộc gọi (*Stack Overflow*) ngay khi gặp dữ liệu đã sắp xếp sẵn — câu chuyện khiến Rust 1.81 chuyển hẳn `slice::sort()` sang **driftsort** và `slice::sort_unstable()` sang **ipnsort**. Trong khi đó, ở bài toán biểu diễn đồ thị phụ thuộc (như cây gói Cargo hay sơ đồ lớp mạng), việc cố gắng mô phỏng kiểu con trỏ hướng đối tượng bằng `Rc<RefCell<Node>>` thường dẫn thẳng tới rò rỉ bộ nhớ vĩnh viễn do chu trình tham chiếu.

Chương 30 khép lại **Chủ đề 5: Cấu trúc dữ liệu & Giải thuật trong Rust** bằng cách kết nối toàn bộ nền tảng phần cứng CPU và bộ nhớ đệm ở [Chương 01](./chuong_01.md) và [Chương 25](./chuong_25.md), bố cục Ngăn xếp và Vùng nhớ tự do tại [Chương 05](./chuong_05.md), quy tắc sở hữu và vay mượn ở [Chương 06](./chuong_06.md) và [Chương 07](./chuong_07.md), kiểu `Option` và `Result` tại [Chương 10](./chuong_10.md) và [Chương 11](./chuong_11.md), mảng liền kề ở [Chương 26](./chuong_26.md), bài học chu trình `Rc` tại [Chương 27](./chuong_27.md), `VecDeque` và `BinaryHeap` ở [Chương 28](./chuong_28.md) cùng cây suy biến ở [Chương 29](./chuong_29.md). Nền tảng bảng băm, đồ thị chỉ số và tìm kiếm nhị phân từ chương này cũng là bệ phóng trực tiếp cho động cơ lưu trữ cơ sở dữ liệu ở [Chương 31](./chuong_31.md), phép nối băm (`Hash Join`) trong [Chương 58](./chuong_58.md) và băm nhất quán tại [Chương 59](./chuong_59.md) (mọi thuật ngữ Việt–Anh được thống nhất tại [Bảng thuật ngữ](./GLOSSARY.md)).

Mục tiêu học tập của chương này:
- Giải thích cơ chế bảng băm SwissTable, hàm băm SipHash 1-3 và lỗ hổng tấn công va chạm HashDoS.
- Cài đặt bảng băm dò tuyến tính dùng địa chỉ mở và kiểm soát hệ số tải an toàn.
- Biểu diễn đồ thị bằng danh sách kề dùng chỉ số để tránh vòng tham chiếu và lỗi mượn.
- Triển khai thuật toán BFS, DFS, sắp xếp topo Kahn, Dijkstra, Union-Find và Kruskal MST trên Rust.
- Viết tìm kiếm nhị phân không tràn chỉ số, Quicksort ba chiều và Mergesort ổn định chuẩn mực.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Để nắm được bản chất của bốn trụ cột trong chương — Bảng băm, Đồ thị, Tìm kiếm nhị phân và Sắp xếp — trước khi đi vào bố cục byte và mã Rust 2024, hãy quan sát bốn mô hình vận hành trực quan trong đời sống dưới đây:

```text
┌────────────────────────────────────────────────────────────────────────────────────────────┐
│            HÌNH TƯỢNG ĐỜI SỐNG: BẢNG BĂM, ĐỒ THỊ, TÌM KIẾM NHỊ PHÂN & SẮP XẾP              │
├────────────────────────────────────────────┬───────────────────────────────────────────────┤
│ 1. BẢNG BĂM: TỦ THƯ & MÁY QUÉT BÍ MẬT      │ 2. ĐỒ THỊ: MẠNG TÀU ĐIỆN & PHỤ THUỘC BUILD    │
│                                            │                                               │
│  Khóa: "Nguyễn An" ──► [SipHash + Khóa K]  │   [core (0)] ───► [parser (1)] ───► [cli (2)] │
│                              │             │        ▲                 ▲                    │
│                              ▼             │   (Vô hướng: Đường ray nối 2 chiều Bến Thành  │
│                         Hộc số #42         │    Có hướng DAG: `core` xong mới tới `cli`)   │
│   ┌──────┬──────┬──────┬──────┬──────┐     │                                               │
│   │  40  │  41  │  42  │  43  │  44  │     │   Mạng không trọng số -> BFS tìm ít chặng     │
│   │ Trống│ Đã ở │ "An" │ Bia  │ Trống│     │   Mạng có chi phí   -> Dijkstra / Kruskal     │
│   └──────┴──────┴──────┴──────┴──────┘     │                                               │
├────────────────────────────────────────────┴───────────────────────────────────────────────┤
│ 3. TÌM KIẾM NHỊ PHÂN (`lower_bound`): TRA TỪ ĐIỂN GIẤY BẰNG CÁCH XẺ ĐÔI LIÊN TIẾP          │
│   - Không lật từng trang từ đầu (O(N)): mở chính giữa 1.000 trang -> bỏ phăng 500 trang!   │
│   - Luôn chỉ điểm ranh giới ĐẦU TIÊN nơi từ cần tìm có thể đứng (`partition_point`).       │
├────────────────────────────────────────────────────────────────────────────────────────────┤
│ 4. SẮP XẾP CỐT LÕI: CHIA XẤP BÀI THI (QUICKSORT) VS GHÉP ĐÔI XẤP SẴN THỨ TỰ (MERGESORT)    │
│   - Quicksort 3 chiều: Chọn 1 điểm chuẩn, gom < / = / > về 3 vùng rồi chia nhỏ tiếp.       │
│   - Mergesort ổn định: Cắt đôi tới từng tờ, gộp lại giữ nguyên thứ tự gốc khi bằng điểm.   │
└────────────────────────────────────────────────────────────────────────────────────────────┘
```

- **Bảng băm giống dãy hòm thư bưu điện gắn máy quét mật mã**: Khi nhận một bức thư gửi cho `"Nguyễn An"`, thay vì đi gõ cửa hàng vạn căn nhà để hỏi (`O(N)`), nhân viên đưa tên người nhận qua máy quét hàm băm để nhận ngay số hộc tủ `#42` và mở lấy thư trong tích tắc (`O(1)`). Nếu hai người vô tình bị máy quét gán trùng vào cùng hộc `#42` (**va chạm băm — *hash collision***), chiến lược **địa chỉ mở (*open addressing*)** chỉ việc nhìn sang hộc bên cạnh `#43`, `#44` cho tới khi gặp chỗ trống. Còn nếu ai đó rút thư ở hộc `#43` đi mất mà không dán mảnh giấy báo **"đã từng có người ở đây" (*tombstone*)**, người đến sau tìm thư ở `#44` sẽ tưởng nhầm `#43` trống hoàn toàn và quay về tay không! Và nhờ chiếc chìa khóa bí mật của **SipHash**, kẻ xấu không thể đoán trước công thức tính số hộc để dồn hàng nghìn lá thư giả cùng lúc vào một hộc duy nhất (`HashDoS`).
- **Đồ thị giống mạng lưới giao thông và dây chuyền lắp ráp**: Ở mạng tàu điện ngầm, các nhà ga là **đỉnh (*vertices*)** và đoạn đường ray là **cạnh (*edges*)** đi lại hai chiều. Để tìm lộ trình qua ít trạm trung chuyển nhất từ Bến Thành tới Tân Bình, thuật toán **BFS (*Breadth-First Search*)** lan tỏa như những vòng sóng đồng tâm trên mặt hồ: mọi trạm cách `1` chặng được ghé trước, kế tiếp là vòng `2` chặng, rồi `3` chặng, bảo đảm lần chạm đích đầu tiên luôn là ngắn nhất. Trong khi đó, ở dây chuyền biên dịch phần mềm hay gói thư viện Cargo, các cạnh mang **chiều mũi tên phụ thuộc (*directed edges*)**: gói `core` phải biên dịch xong trước `parser`, rồi mới tới `cli`. Thuật toán **sắp xếp topo (*topological sort*)** tìm ra thứ tự thi công hợp lệ hoặc báo động ngay nếu hai gói phụ thuộc vòng tròn lẫn nhau!
- **Tìm kiếm nhị phân giống tra cuốn từ điển dày hàng nghìn trang**: Mở chính giữa cuốn sách để kiểm tra xem từ cần tìm nằm trước hay sau trang giữa, chỉ qua một cái liếc mắt bạn đã vứt bỏ được phân nửa số trang còn lại. Ngay cả khi một từ xuất hiện lặp lại nhiều lần hoặc không tồn tại trong sổ, phép tìm kiếm **`lower_bound`** vẫn chỉ chính xác ranh giới đầu tiên nơi từ đó phải đứng nếu được chèn thêm vào.
- **Quicksort và Mergesort giống hai cách chấm xấp bài thi lớn**: Với **Quicksort**, giám khảo chọn một điểm chuẩn làm mốc (ví dụ chọn trung vị của 3 bài đầu–giữa–cuối để tránh chọn nhầm bài điểm thấp nhất) rồi phân làm ba xấp: nhỏ hơn mốc, bằng mốc và lớn hơn mốc; nếu xử lý xấp nhỏ trước và xoay vòng ngay trên xấp lớn, bàn làm việc (ngăn xếp) không bao giờ bị chất đống quá chiều cao $\log_2 N$. Với **Mergesort**, hai trợ lý chia đôi chồng bài mãi tới khi mỗi người cầm đúng một tờ rồi lần lượt ghép từng cặp chồng đã xếp sẵn thứ tự — tốn thêm một mặt bàn phụ để trộn bài nhưng đổi lại bảo đảm tuyệt đối không bao giờ chậm quá $O(N \log N)$ và luôn giữ nguyên thứ tự nộp bài ban đầu đối với các bài đồng điểm (**tính ổn định — *stability***).

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Bên trong `HashMap<K, V>` của Rust: SwissTable, Control Bytes SIMD, `SipHash 1-3` & Đánh đổi Địa chỉ mở

Nếu bạn chuyển từ C++ hoặc Java sang Rust, rất dễ mặc định rằng `HashMap<K, V>` bên trong cũng là một mảng con trỏ trỏ tới các danh sách liên kết rời rạc (**Separate Chaining**) như `std::unordered_map` của C++. Thực tế hoàn toàn khác: từ Rust 1.36 trở đi, thư viện chuẩn `std::collections::HashMap` sử dụng động cơ **`hashbrown`** — cài đặt chuẩn công nghiệp của kiến trúc **SwissTable** (do nhóm kỹ sư Google phát triển cho Abseil C++).

Để hiểu vì sao SwissTable nhanh vượt trội trên phần cứng hiện đại, hãy đối chiếu hai mô hình bộ nhớ dưới góc độ **Cache Line 64 byte** đã học ở [Chương 25](./chuong_25.md):

1. **Separate Chaining truyền thống (`std::unordered_map` trong C++)**: Mỗi xô (*bucket*) là một con trỏ dẫn tới một nút cấp phát rời trên Heap chứa `(key, value, next_ptr)`. Khi tra cứu một khóa bị va chạm nhẹ, CPU phải nhảy qua nhiều địa chỉ Heap rời rạc (**pointer chasing**), kích hoạt hàng loạt lượt trượt bộ nhớ đệm (*cache miss*) đắt đỏ ($\sim 80\text{ ns}$ mỗi lần chạm DRAM) và phân mảnh Heap nặng nề.
2. **SwissTable trong `std::collections::HashMap` (Open Addressing + Metadata SIMD)**: Toàn bộ bảng được xếp phẳng trong một vùng cấp phát liền kề trên Heap chia thành **vùng byte điều khiển (*control bytes*)** gồm `1` byte siêu dữ liệu cho mỗi ô, nằm tách riêng khỏi **vùng dữ liệu `(K, V)`**. Mỗi byte điều khiển lưu `1` bit trạng thái và `7` bit thấp của giá trị băm (**`H2` fingerprint**):
   - `0b1111_1111` (`0xFF`): ô đang trống (**Empty**).
   - `0b1000_0000` (`0x80`): ô từng chứa phần tử nay đã bị xóa (**Deleted / Tombstone**).
   - `0b0xxx_xxxx`: ô đang có dữ liệu (**Full**), với 7 bit `xxx_xxxx` chính là dấu vân tay `H2` của khóa nằm tại ô tương ứng!

Nhờ tách riêng mảng byte điều khiển mỗi ô chỉ tốn đúng `1` byte, **một nhóm gồm 16 ô liên tiếp chiếm trọn đúng 16 byte** — vừa khít vào **một thanh ghi SIMD 128-bit** (`SSE2` trên x86-64 hoặc `NEON` trên ARM64). Khi gọi `map.get(&key)`:
- `HashMap` tính mã băm 64-bit của `key` một lần duy nhất, tách thành hai phần: `57` bit cao **`H1`** chọn nhóm 16 ô xuất phát (`h1 % num_groups`), và `7` bit thấp **`H2`** làm dấu vân tay cần tìm.
- CPU nạp cả `16` byte điều khiển của nhóm vào một thanh ghi SIMD và **so sánh song song `H2` với cả 16 ô chỉ trong một lệnh máy duy nhất**! Chỉ những ô nào khớp cả `7` bit `H2` (xác suất dương tính giả chỉ $1/128 \approx 0{,}78\%$) mới phải chạm tới vùng nhớ chứa khóa `K` thật để gọi phép so sánh `k == key`. Toàn bộ phép kiểm tra 16 vị trí gần như tốn **0 lần chạm dữ liệu `K, V` dư thừa**!

```text
BỐ CỤC SWISSTABLE TRONG `std::collections::HashMap<K, V>` & ĐỊA CHỈ MỞ `LinearProbingMap`
───────────────────────────────────────────────────────────────────────────────────────────────
[A] Kiến trúc SwissTable (`hashbrown`): Nhóm 16 byte điều khiển SIMD + Mảng cặp (K, V) tách rời
    Hash 64-bit(key) ──► [ 57 bit cao H1: chọn Group ]  [ 7 bit thấp H2: dấu vân tay 0xxxxxxx ]

    Control Bytes (16B / Group -> 1 thanh ghi SSE2/NEON):
    ┌──────┬──────┬──────┬──────┬──────┬──────┬─────┬──────┐
    │ 0x3A │ 0xFF │ 0x80 │ 0x3A │ 0x19 │ 0xFF │ ... │ 0x12 │  ◄── 1 lệnh SIMD tìm khớp H2 = 0x3A
    └──────┴──────┴──────┴──────┴──────┴──────┴─────┴──────┘      ra mặt nạ bit: ô #0 và ô #3!
       │                    │
       ▼                    ▼  (Chỉ đọc tới mảng dữ liệu cho các ô khớp H2!)
    ┌──────────────┬───┬───┬──────────────┬──────────────┐
    │ (K0, V0)     │ _ │ _ │ (K3, V3)     │ (K4, V4)     │  ◄── Nằm liền kề trên 1 vùng Heap!
    └──────────────┴───┴───┴──────────────┴──────────────┘

[B] Bẫy Xóa Không Bia mộ (Tombstone) trong `LinearProbingMap` (Sức chứa 8, cùng Hash = 1):
    1. Chèn K1, K2, K3 (đều băm vào ô 1):
       [ 0:Empty | 1:K1 | 2:K2 | 3:K3 | 4:Empty | ... ]
    2. Xóa K2 SAI (đặt thẳng ô 2 = Empty):
       [ 0:Empty | 1:K1 | 2:Empty | 3:K3 | ... ] ──► Tìm K3 từ ô 1 -> gặp Empty ở ô 2 -> TRẢ NONE! (SAI!)
    3. Xóa K2 ĐÚNG (đặt ô 2 = Tombstone):
       [ 0:Empty | 1:K1 | 2:Tombstone | 3:K3 | ... ] ──► Tìm K3 bước qua Tombstone -> TÌM THẤY K3 ở ô 3!
```

Nhìn sơ đồ `[B]` phía trên, ta thấy ngay bài học kiến trúc sâu sắc của mọi bảng băm địa chỉ mở (kể cả `LinearProbingMap` tự cài trong crate `ch30` lẫn SwissTable): **xóa một phần tử không thể đơn giản đặt lại ô nhớ thành `Empty`**. Bởi vì thao tác tra cứu chỉ dừng lại khi chạm tới một ô `Empty`, nếu bạn xóa trắng ô `#2` thành `Empty`, mọi khóa nằm sau ô `#2` trong cùng cụm dò (`K3` ở ô `#3`) sẽ trở nên "tàng hình" hoàn toàn trước hàm `get(&K3)`! Do đó, thao tác `remove()` bắt buộc phải đánh dấu ô vừa xóa bằng trạng thái **`Tombstone`** (bia mộ): phép tra cứu `get()` tiếp tục bước qua `Tombstone` để không làm đứt xích dò, còn phép chèn `insert()` được phép ghi đè tái sử dụng chính ô `Tombstone` đó nếu tìm chưa thấy khóa ở phía sau.

Tuy nhiên, `Tombstone` cũng ẩn chứa một cái bẫy hiệu năng thầm lặng: nếu một dịch vụ chạy dài ngày liên tục `insert` rồi `remove` hàng triệu khóa, bảng băm có thể chỉ giữ `len = 5` phần tử sống nhưng lại chất đầy `Tombstone` ở hầu hết mọi ô trống còn lại! Khi ấy mọi phép tìm kiếm `get()` đối với khóa không tồn tại sẽ phải bước qua gần hết toàn bộ mảng trước khi gặp ô `Empty` duy nhất — thoái hóa về $O(N)$! Giải pháp chuẩn mực trong `LinearProbingMap::insert` của crate `ch30` là kiểm tra **tổng phần tử sống cộng bia mộ** so với ngưỡng hệ số tải $75\%$ (`(self.len + self.tombstones + 1) * 4 > cap * 3`):
- Nếu lượng dữ liệu thật lớn (`self.len * 2 >= cap`), bảng nhân đôi sức chứa lên `cap * 2` và tái băm (*rehash*).
- Ngược lại, nếu bảng đầy chỉ vì tích tụ quá nhiều `Tombstone`, bảng giữ nguyên kích thước `cap` hiện tại nhưng vẫn thực hiện `rehash(cap)` để quét sạch toàn bộ bia mộ về `Empty` — vừa chặn rò rỉ hiệu năng, vừa không làm RAM phình to vô ích!

#### Tại sao Rust mặc định chọn `SipHash 1-3` và khi nào mới nên đổi `BuildHasher`?

Thư viện chuẩn `std::collections::HashMap<K, V, S = RandomState>` khởi tạo mọi bảng băm với một `RandomState` sinh cặp khóa bí mật 128-bit lấy từ bộ sinh số ngẫu nhiên an toàn của hệ điều hành khi bảng ra đời. Thuật toán băm mặc định **`SipHash 1-3`** là một hàm giả ngẫu nhiên (*Pseudorandom Function — PRF*) kháng tấn công dự đoán va chạm: ngay cả khi kẻ tấn công quan sát được thời gian phản hồi của máy chủ, chúng vẫn không thể tính ra hai chuỗi khác nhau có cùng giá trị băm để dựng cuộc tấn công **HashDoS** như minh họa với `CollidingBuildHasher` trong crate `ch30`.

Chi phí của lá chắn SipHash là tốc độ băm từng byte chậm hơn một chút đối với các khóa ngắn so với các hàm băm phi mật mã như **FNV-1a** (cài ở `Fnv1aBuildHasher` trong `ch30`), **FxHash** (dùng phép xoay bit và nhân hằng số của trình biên dịch `rustc`) hay **AHash** (dùng tập lệnh phần cứng AES-NI). Bạn **chỉ nên** thay thế `BuildHasher` mặc định khi thỏa mãn đồng thời hai điều kiện: (1) hồ sơ đo đạc (*profiler*) chứng minh hàm băm thực sự là nút thắt cổ chai nóng nhất, và (2) toàn bộ khóa đưa vào bảng băm đều đến từ nguồn tin cậy nội bộ (chẳng hạn chỉ số nút AST bên trong trình biên dịch) — **tuyệt đối không** dùng hàm băm không khóa cho dữ liệu đến từ HTTP header, JSON, tham số URL hay tên tệp do người dùng tải lên!

#### Nghệ thuật `Entry` API, Quyền Mượn `Borrow<Q>` & Phép nối Băm (`Hash Join`)

Rất nhiều lập trình viên mới từ Python hay Go viết đoạn mã đếm tần suất từ theo kiểu hai lượt tra cứu:

```rust,ignore
if !counts.contains_key(&word) {
    counts.insert(word.clone(), 0);
}
*counts.get_mut(&word).unwrap() += 1;
```

Cách viết này mắc ba nhược điểm cùng lúc: vừa **tính băm và dò bảng tới 2–3 lần**, vừa thường ép gọi `.clone()` trước khi cần, lại vừa dễ đụng phải bài toán mượn kinh điển của trình kiểm tra mượn (*Borrow Checker* — trường hợp giữ `&mut V` từ `get_mut()` trong nhánh `Some` rồi lại muốn gọi `insert()` trong nhánh `None`). Cú pháp **`Entry` API** của Rust giải quyết triệt để cả ba vấn đề: `counts.entry(key)` chỉ thực hiện phép băm và xác định vị trí ô nhớ đúng **1 lần duy nhất**, trả về enum `Entry::Occupied(OccupiedEntry)` hoặc `Entry::Vacant(VacantEntry)` nắm giữ quyền thao tác trực tiếp ngay tại ô nhớ vừa tìm được!

Một cơ chế tinh tế khác của `HashMap` là chữ ký phương thức tra cứu: `fn get<Q: ?Sized>(&self, k: &Q) -> Option<&V> where K: Borrow<Q>, Q: Hash + Eq`. Nhờ ràng buộc `String: Borrow<str>`, trên một `HashMap<String, usize>`, bạn có thể gọi thẳng `counts.get("rust")` bằng lát cắt `&str` mà **không cần cấp phát một `String` tạm trên Heap** chỉ để đi tra cứu! Quy tắc sắt duy nhất cho kiểu tự cài đặt `Borrow` là giá trị `Hash` và `Eq` của `&Q` bắt buộc phải khớp hoàn toàn với `K` (chuỗi `"rust"` cho ra đúng từng bit mã băm giống `String::from("rust")`). Cuối cùng, với dữ liệu dạng bảng lớn (như ở [Chương 58](./chuong_58.md)), `hash_join` tận dụng `HashMap<&K, Vec<&R>>` dựng chỉ mục một lượt trên bảng nhỏ rồi quét qua bảng lớn để ghép mọi cặp khớp khóa trong thời gian trung bình $O(N + M)$ thay vì vòng lặp lồng $O(N \times M)$.

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Giả sử bạn cài đặt một `LinearProbingMap` có sức chứa `8` và dùng hàm băm cố tình đẩy mọi khóa về chỉ số xuất phát `0`. Bạn lần lượt chèn `"alpha"`, `"beta"`, `"gamma"`, rồi gọi `remove(&"beta")`.
1. Nếu `remove` đặt thẳng ô `#1` (nơi `"beta"` đang đứng) về `Empty` thay vì `Tombstone`, điều gì xảy ra khi gọi `get(&"gamma")` và khi gọi `insert("gamma", 99)`?
2. Tại sao hàm `HashMap::entry(key)` chỉ tốn một lần băm ngay cả khi khóa chưa tồn tại và ta dùng `.or_insert_with(|| expensive())`?

- **Phân tích**:
  1. Ở bước `remove` đặt sai về `Empty`, mảng có dạng `[0: "alpha", 1: Empty, 2: "gamma", ...]`. Khi gọi `get(&"gamma")`, vòng lặp dò từ ô `#0` sang ô `#1`, thấy `Empty` và kết luận ngay `"gamma"` không có trong bảng (trả `None` — lỗi sai kết quả thầm lặng!). Tệ hơn nữa, nếu gọi `insert("gamma", 99)`, thuật toán dừng ngay tại ô `#1` (`Empty`) và chèn thêm một bản sao `"gamma"` thứ hai vào ô `#1`, phá vỡ hoàn toàn tính duy nhất của khóa trong bảng băm!
  2. Phương thức `entry(key)` băm `key` một lần, định vị sẵn ô mục tiêu trên bảng rồi gói kết quả định vị vào `OccupiedEntry` (nếu đã có) hoặc `VacantEntry` (nếu chưa có). Hàm `.or_insert_with(...)` chỉ thực thi closure khi `Entry` rơi vào nhánh `VacantEntry`, ghi thẳng giá trị mới vào đúng con trỏ ô vừa định vị mà không tính lại mã băm hay dò lại bảng; nếu rơi vào `OccupiedEntry`, closure thậm chí không bao giờ được gọi!
</details>

---

### 2. Đồ thị Chỉ số (`Index-based Adjacency List`), Aquascope `E0502`, BFS & Sắp xếp Topo Kahn

Mọi lập trình viên xuất thân từ Java, Python hay C++ khi lần đầu viết cấu trúc đồ thị bằng Rust thường thử định nghĩa nút đồ thị giống hệt danh sách liên kết hay cây:

```rust,ignore
struct Node {
    name: String,
    neighbors: Vec<Rc<RefCell<Node>>>, // ❌ ĐỊA NGỤC CON TRỎ & RÒ RỈ BỘ NHỚ!
}
```

Cách thiết kế này vấp phải ba bức tường chí mạng trong Rust:
1. **Rò rỉ bộ nhớ vĩnh viễn do chu trình (*Reference Cycle Leak*)**: Chỉ cần hai nút `A` và `B` nối cạnh hai chiều tới nhau (`A` giữ `Rc` tới `B`, `B` giữ `Rc` tới `A`), bộ đếm tham chiếu mạnh của cả hai luôn tối thiểu bằng `1`. Ngay cả khi biến gốc biến mất khỏi hàm, vùng nhớ Heap của toàn bộ đồ thị không bao giờ được giải phóng — đúng thảm họa vòng tham chiếu mà ta đã giải phẫu ở [Chương 27](./chuong_27.md)!
2. **Hoảng loạn lúc chạy (`BorrowMutError`)**: Khi thuật toán duyệt đồ thị muốn đọc cạnh của một nút mà cùng lúc cập nhật trạng thái trên chính nút đó qua `RefCell::borrow_mut()`, chỉ một lần giữ tham chiếu đọc vắt qua ranh giới gọi hàm sửa là tiến trình `panic!` ngay lúc vận hành.
3. **Phân mảnh bộ nhớ đệm CPU**: Các nút nằm rải rác khắp Heap, mất hoàn toàn tính cục bộ không gian (*spatial locality*).

**Chuẩn mực công nghiệp trong Rust là Đồ thị Chỉ số (*Index-based Adjacency List / Arena Graph*)**: thay vì để các đỉnh trực tiếp sở hữu lẫn nhau qua con trỏ, cấu trúc `Graph` đóng vai trò chủ sở hữu tập trung toàn bộ dữ liệu đỉnh trên hai mảng phẳng song song (`vertex_names: Vec<String>` và `adjacency_list: Vec<Vec<usize>>`), còn mối liên kết giữa các đỉnh chỉ là các **chỉ số nguyên `usize` gọn nhẹ 8 byte**. Cấu trúc giờ đây đạt **100% Safe Rust** (`#![forbid(unsafe_code)]`), tự động giải phóng trọn vẹn chỉ trong một lệnh `Drop` khi `Graph` hết vòng đời bất kể có bao nhiêu chu trình chằng chịt bên trong, và hoàn toàn miễn nhiễm với `Rc`/`RefCell`.

Tuy vậy, khi thao tác trực tiếp trên `Graph`, trình kiểm tra mượn (*Borrow Checker*) vẫn sẽ chặn bạn bằng lỗi **`E0502`** nếu bạn vừa duyệt danh sách láng giềng của một đỉnh vừa sửa đổi đồ thị trong cùng vòng lặp. Hãy nhìn sơ đồ quyền truy cập **Aquascope (`R / W / O`)** sau:

```text
MÃ NGUỒN RUST TRÊN ĐỒ THỊ CHỈ SỐ          QUYỀN AQUASCOPE CỦA `graph`    BỘ NHỚ & NGUY CƠ TIỀM ẨN
──────────────────────────────────────────────────────────────────────────────────────────────────
1. let mut graph = Graph::new();           graph: [R W O]
   // Giả sử có 3 đỉnh 0, 1, 2

2. for &nbr in &graph.adjacency_list[0] {  graph.adjacency_list: [R - -] `Vec<Vec<usize>>` đang bị
                                           (mượn `&` toàn bộ mảng!)       mượn đọc bất biến tới hết vòng!

3.     graph.add_edge(nbr, 2); // E0502!   cần graph: [- W -]            Nếu `add_edge` thêm đỉnh/cạnh làm
                                           NHƯNG `graph` chỉ có [R - -]!  `adjacency_list` tái cấp phát Heap,
                                                                          lát cắt đang lặp ở bước 2 trở
4. }                                       (kết thúc vòng lặp mới trả R)  thành CON TRỎ LƠ LỬNG!
```

Tại sao `rustc` chặn bước `3` ngay cả khi bạn chắc chắn `nbr != 0` và `add_edge` chỉ đẩy vào `adjacency_list[nbr]`? Vì phép đánh chỉ số `Vec<Vec<usize>>` gọi tới hàm `Index::index(&self, 0)` vốn ký hợp đồng mượn toàn bộ `graph.adjacency_list` (hoặc toàn bộ `graph`), và trình kiểm tra mượn không suy luận giá trị động `nbr != 0` tại thời điểm biên dịch. Cách giải quyết chuẩn mực cực kỳ gọn gàng: thu thập danh sách cần sửa sang một `Vec<usize>` tạm (hoặc tách mượn bằng `split_at_mut` như đã học ở [Chương 26](./chuong_26.md)) trước khi gọi thao tác ghi!

#### Duyệt theo chiều rộng (BFS), Duyệt theo chiều sâu (DFS) & Sắp xếp Topo Kahn

Dựa trên nền tảng đồ thị chỉ số, ba thuật toán duyệt nền tảng giải quyết hầu hết bài toán đồ thị trong kỹ nghệ phần mềm:

1. **Tìm kiếm theo chiều rộng (*Breadth-First Search — BFS*)**:
   Dùng hàng đợi FIFO **`VecDeque`** để mở rộng từng lớp đỉnh có cùng khoảng cách cạnh từ `start`. Một lỗi cài đặt kinh điển mà rất nhiều người mắc phải là **đánh dấu `visited[v] = true` lúc rút đỉnh ra khỏi hàng đợi (`pop_front`) thay vì lúc đẩy đỉnh vào (`push_back`)**. Nếu một đỉnh `v` nối với `k` đỉnh ở tầng trước, việc chậm trễ đánh dấu `visited` khiến `v` bị đẩy vào hàng đợi tới `k` lần; trên đồ thị lưới dày đặc, hàng đợi phình to theo cấp số nhân và phá vỡ độ phức tạp $O(V + E)$! Đánh dấu `visited[neighbor] = true` và gán `parent[neighbor] = Some(current)` ngay thời điểm đẩy vào `VecDeque` bảo đảm mỗi đỉnh chỉ vào hàng đợi **tối đa đúng 1 lần**. Khi chạm tới `target`, đi ngược mảng `parent` rồi `.reverse()` giúp `bfs_shortest_path` khôi phục toàn bộ lộ trình ngắn nhất chỉ trong $O(V)$.
2. **Duyệt theo chiều sâu (*Depth-First Search — DFS*) & Thành phần liên thông**:
   Dùng đệ quy hoặc ngăn xếp tường minh `Vec<usize>` để đi sâu hết một nhánh trước khi quay lui, thích hợp để kiểm tra tính liên thông (`dfs_connected`), phân rã các thành phần liên thông (`connected_components`) hay phát hiện chu trình. Lưu ý kiểm tra độ sâu: với đồ thị có chuỗi dài hàng trăm nghìn đỉnh, phiên bản dùng ngăn xếp tường minh trên Heap tránh được hoàn toàn rủi ro tràn ngăn xếp cuộc gọi (*Stack Overflow*) như đã phân tích ở [Chương 28](./chuong_28.md).
3. **Đồ thị có hướng không chu trình (DAG) & Sắp xếp Topo theo thuật toán Kahn (`DirectedGraph::topological_sort`)**:
   Trong hệ thống biên dịch như Cargo hay trình lập lịch tác vụ `build DAG`, cạnh có hướng `u -> v` mang nghĩa *"việc `u` phải hoàn tất trước khi việc `v` có thể chạy"*. Thuật toán Kahn đếm **bậc vào (`in_degree[v]`)** — số điều kiện tiên quyết còn chưa xong của từng đỉnh `v`:
   - Mọi đỉnh có `in_degree == 0` không chờ ai cả nên được đẩy ngay vào hàng đợi sẵn sàng. Thay vì `VecDeque`, dùng **`BinaryHeap<Reverse<usize>>`** giúp luôn rút đỉnh có chỉ số nhỏ nhất trước khi nhiều đỉnh đồng thời sẵn sàng, bảo đảm thứ tự đầu ra **tất định 100%**.
   - Mỗi khi lấy đỉnh `u` ra đưa vào danh sách kết quả, ta duyệt mọi láng giềng `v` của `u` và giảm `in_degree[v]` đi `1`; hễ `in_degree[v]` chạm `0`, đẩy `v` vào hàng đợi.
   - Khi hàng đợi cạn: nếu `order.len() == V`, ta thu được một lịch trình biên dịch hợp lệ không vi phạm bất kỳ cạnh phụ thuộc nào; ngược lại, nếu `order.len() < V`, phần đỉnh còn sót lại chắc chắn chứa ít nhất một **chu trình phụ thuộc**, và hàm trả về `Err(CycleError)` rõ ràng!

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Xét một đồ thị lưới $4 \times 4$ (hoặc hình thoi kim cương nối liên tiếp `k` tầng: mỗi đỉnh ở tầng $i$ nối tới cả `2` đỉnh ở tầng $i+1$).
1. Nếu viết BFS mà đặt dòng `visited[current] = true;` ngay sau `while let Some(current) = queue.pop_front()` thay vì đặt `visited[neighbor] = true;` ngay trước `queue.push_back(neighbor)`, chuyện gì xảy ra với số lượng phần tử trong `queue` ở tầng thứ `k`?
2. Trong `DirectedGraph::topological_sort`, nếu một đồ thị có 4 đỉnh `0 -> 1`, `1 -> 2`, `2 -> 1`, `3` đứng độc lập, giá trị `CycleError` trả về có `processed_count` bằng bao nhiêu và gồm những đỉnh nào đã được xử lý trước khi dừng?

- **Phân tích**:
  1. Ở đồ thị kim cương nối tiếp `k` tầng, đỉnh duy nhất ở tầng `1` nối tới 2 đỉnh ở tầng `2`; cả 2 đỉnh tầng `2` cùng đẩy chung đỉnh tiếp theo ở tầng `3` vào `queue` (`2` bản sao!); mỗi bản sao đó lại đẩy `2` bản sao ở tầng `4` (`4` bản sao!)... Sau `k` tầng, `queue` bị bơm phồng tới $2^k$ bản sao trùng lặp thay vì chỉ $O(V)$ phần tử! Đặt `visited[neighbor] = true;` ngay lúc `push_back` cắt đứng sự trùng lặp ngay từ gốc.
  2. Lúc khởi tạo, `in_degree` của các đỉnh là `[0, 2, 1, 0]` (đỉnh `1` nhận cạnh từ `0` và `2`). Ban đầu cả `0` và `3` đều có `in_degree == 0` nên được đưa vào `ready`. Kahn rút `0`, giảm `in_degree[1]` từ `2` xuống `1` (chưa về `0` nên `1` không được đẩy vào!). Kế tiếp Kahn rút `3` (không có cạnh ra). Hàng đợi `ready` rỗng khi mới xử lý được `processed_count = 2` đỉnh (`[0, 3]`) trên `total_vertices = 4`, nên thuật toán kết luận ngay có chu trình ở phần còn lại `{1, 2}`!
</details>

---

### 3. Thuật toán Đồ thị Nâng cao: `Union-Find` (DSU), `Dijkstra` & `Kruskal MST`

Khi chuyển từ câu hỏi *"từ A đến B qua ít bước nhất"* sang *"chi phí nối mạng thấp nhất"* hay *"kiểm tra kết nối động theo thời gian thực"*, Rust cung cấp đủ nền tảng để cài đặt bộ ba thuật toán đồ thị kinh điển với hiệu năng ngang bằng C++ nhưng an toàn bộ nhớ tuyệt đối:

1. **`UnionFind` (*Disjoint Set Union — DSU*) với Nén đường lặp & Hợp theo hạng**:
   Quản lý hàng triệu nút phân tách thành nhiều cụm (*components*) và trả lời truy vấn *"hai nút `x`, `y` có liên thông không?"* gần như trong thời gian hằng số. Khi `union(x, y)` nối hai tập hợp rời rạc, ta luôn gắn gốc cây có **hạng (`rank`) thấp hơn** vào dưới gốc cây có hạng cao hơn để giữ chiều cao cây luôn bị chặn bởi $\log_2 N$. Đặc biệt, ở hàm `find(&mut self, x: usize)`, thay vì viết đệ quy `self.parent[x] = self.find(self.parent[x])` vốn có thể gây **tràn ngăn xếp cuộc gọi** nếu ai đó kiểm thử một chuỗi sâu `100.000` nút, cài đặt trong `code/ch30/src/main.rs` dùng **vòng lặp hai lượt (*iterative two-pass path compression*)**: lượt 1 đi bộ lên tìm `root`, lượt 2 quay lại gán trực tiếp `parent[curr] = root` cho mọi nút dọc đường. Kết hợp cả hai tối ưu hóa này kéo độ phức tạp khấu hao mỗi thao tác xuống $O(\alpha(N))$ — trong đó hàm Ackermann ngược $\alpha(N) \le 4$ với mọi $N$ nhỏ hơn số nguyên tử trong vũ trụ quan sát được!
2. **`WeightedGraph::dijkstra` & Truy vết Đường đi Ngắn nhất**:
   Với đồ thị có trọng số **không âm (`u64`)**, thuật toán Dijkstra duy trì mảng khoảng cách tốt nhất `dist: Vec<Option<u64>>` và dùng **`BinaryHeap<Reverse<(u64, usize)>>`** đóng vai trò **Min-Heap** (như đã khảo sát ở [Chương 28](./chuong_28.md), vì `BinaryHeap` mặc định của Rust là Max-Heap).
   Một kỹ thuật cài đặt đặc trưng khi dùng `std::collections::BinaryHeap` là **xóa lười (*lazy deletion*)**: vì `BinaryHeap` của Rust không cung cấp thao tác `decrease_key` để sửa giá trị phần tử đang nằm giữa đống, mỗi khi tìm thấy đường đi ngắn hơn tới `v`, ta cứ đẩy thẳng cặp mới `Reverse((new_dist, v))` vào đống. Khi `heap.pop()` lôi ra một mục cũ đã lỗi thời (`if let Some(d) = dist[u] && cost > d { continue; }`), ta chỉ việc bỏ qua nó ngay lập tức! Đồng thời, phép cộng trọng số `cost.checked_add(w)` bảo vệ hệ thống trước lỗi tràn số nguyên `u64` nếu một cạnh mang trọng số cực lớn gần `u64::MAX`. Lưu ý bất biến toán học cốt lõi: **Dijkstra chỉ đúng khi mọi trọng số cạnh đều $\ge 0$**; chỉ cần xuất hiện một cạnh âm, nguyên lý tham lam *"đỉnh gần nhất vừa rút ra đã đạt khoảng cách tối ưu vĩnh viễn"* lập tức sụp đổ.
3. **Thuật toán Tham lam `kruskal_mst` tìm Cây khung Nhỏ nhất (*Minimum Spanning Tree — MST*)**:
   Bài toán đặt đường cáp quang chi phí nhỏ nhất nối $V$ trạm biến áp không cần tạo vòng khép kín chính là bài toán MST. Thuật toán Kruskal làm đúng hai bước tuyệt đẹp: sắp xếp toàn bộ $E$ cạnh theo trọng số tăng dần trong $O(E \log E)$, rồi duyệt từng cạnh và gọi `uf.union(edge.u, edge.v)`. Nếu `union` trả về `true` (hai đầu đang nằm ở hai cụm tách rời), ta thu nạp cạnh đó vào MST; nếu `false` (hai đầu vốn đã nối thông qua các cạnh rẻ hơn trước đó), cạnh hiện tại chắc chắn tạo chu trình nên bị loại bỏ ngay trong $O(\alpha(V))$. Nếu toàn đồ thị có nhiều vùng tách rời, thuật toán tự động trả về **rừng khung nhỏ nhất** hợp lệ mà không bao giờ bị lỗi!

---

### 4. Tìm kiếm Nhị phân Không Tràn Chỉ số (`lower_bound`) & Sắp xếp Lõi: `Quicksort` 3 chiều vs `Mergesort`

#### `lower_bound` và Hai Cạm bẫy Bất hủ của Tìm kiếm Nhị phân

Viết một hàm tìm kiếm nhị phân có vẻ dễ chỉ mất mười dòng mã, nhưng theo thống kê kinh điển của Jon Bentley (*Programming Pearls*), hơn $90\%$ lập trình viên chuyên nghiệp từng viết sai ít nhất một trường hợp biên trong bản nháp đầu tiên. Có hai cái bẫy chết người khi cài đặt trên Rust:

1. **Bẫy tràn cộng chỉ số (`(lo + hi) / 2`)**: Nếu `lo` và `hi` cùng lớn hơn nửa dải biểu diễn của kiểu số nguyên (`usize::MAX / 2`), phép cộng `lo + hi` sẽ tràn số (`panic!` ở chế độ debug, quay vòng về giá trị nhỏ ở release). Phép viết bất biến an toàn là:
   $$\text{mid} = \text{lo} + \lfloor (\text{hi} - \text{lo}) / 2 \rfloor$$
   Vì luôn bảo đảm `lo < hi`, hiệu `hi - lo` luôn dương và nhỏ hơn hoặc bằng `hi`, nên `mid` luôn nằm gọn trong đoạn `[lo, hi)` mà không bao giờ tràn số!
2. **Bẫy trừ âm chỉ số `usize` ở nửa đóng `[lo, hi]`**: Nhiều sách C/C++ dùng biến có dấu `int lo = 0, hi = n - 1` rồi cập nhật `hi = mid - 1`. Nếu chuyển nguyên xi sang Rust nơi chỉ số bắt buộc là **`usize` không dấu**, ngay khi `n == 0` thì `0usize - 1` làm nổ chương trình ở dòng khởi tạo, hoặc khi `target` nhỏ hơn phần tử đầu tiên tại `mid == 0`, phép `hi = mid - 1` gây **tràn dưới (`integer underflow`)**!
   Cách hóa giải sạch sẽ tuyệt đối là chuẩn hóa mọi vòng lặp tìm kiếm nhị phân về **nửa khoảng `[lo, hi)`** (`lo = 0`, `hi = slice.len()`, điều kiện lặp `while lo < hi`):
   - Khi `&slice[mid] < target`: mọi phần tử từ `0..=mid` đều quá nhỏ -> thu hẹp về nửa phải bằng `lo = mid + 1`.
   - Khi `&slice[mid] >= target`: `mid` vẫn có thể chính là điểm đầu tiên thỏa mãn -> thu hẹp về nửa trái bằng `hi = mid` (**không bao giờ trừ `1`**!).
   - Khi vòng lặp dừng (`lo == hi`), `lo` chính là **`lower_bound`** — chỉ số nhỏ nhất thỏa mãn `slice[lo] >= target` (chính là logic của phương thức chuẩn `slice::partition_point(|x| x < target)`!). Từ `lower_bound`, `binary_search` chỉ cần thêm đúng một phép kiểm tra `idx < slice.len() && &slice[idx] == target` là tìm ra ngay vị trí khớp **đầu tiên** kể cả khi mảng chứa đầy giá trị trùng lặp!

#### Tại sao `Quicksort` Ngây thơ Gây Crash & Cách Chữa bằng Phân vùng 3 chiều + Đệ quy Nửa nhỏ

Thuật toán `quicksort` cũ thường chọn phần tử cuối làm chốt (*Lomuto partition*) và đệ quy hai nhánh liên tiếp. Dù dễ hiểu, cài đặt ngây thơ đó mang trong mình **ba điểm yếu chí tử** khi gặp dữ liệu thực tế:
- **Suy biến $O(N^2)$ trên mảng đã sắp xếp**: Mỗi lần phân vùng chỉ tách ra được `1` phần tử ở rìa và `N - 1` phần tử ở nửa còn lại.
- **Suy biến $O(N^2)$ trên mảng có nhiều phần tử trùng lặp**: Với mảng toàn giá trị giống nhau (`[7; 10_000]`), phân vùng 2 chiều ngây thơ đẩy gần như toàn bộ phần tử bằng nhau về một phía!
- **Tràn ngăn xếp cuộc gọi (`Stack Overflow`)**: Ở cây đệ quy lệch hẳn về một phía có độ sâu `N = 100.000`, tiến trình chạm trần dung lượng Stack của luồng hệ điều hành và chết tức thì!

Hãy đối chiếu hai cây đệ quy dưới đây để thấy cách **crate `ch30`** giải quyết dứt điểm cả ba vấn đề:

```text
SO SÁNH QUICKSORT NGÂY THƠ VS QUICKSORT 3 CHIỀU + ĐỆ QUY NỬA NHỎ HƠN (`code/ch30/src/main.rs`)
──────────────────────────────────────────────────────────────────────────────────────────────────
[A] Quicksort ngây thơ (chốt cuối, đệ quy 2 nhánh trên mảng đã sắp xếp 1..N):
    [1..N] ──► (1) + [2..N] ──► (2) + [3..N] ──► ... ──► Độ sâu Stack = O(N) -> NỔ STACK OVERFLOW!

[B] Quicksort chuẩn hóa (`choose_median_of_three_pivot` + 3-way Dutch Flag + Đệ quy nửa nhỏ hơn):
    1. Bốc 3 mẫu (đầu, giữa, cuối), lấy trung vị đặt tại `data[0]` -> Phá thế mảng đã sắp xếp!
    2. Phân vùng 3 chiều trong 1 lượt quét không cần `Clone`:
       ┌──────────────┬────────────────────┬──────────────────┬───────────────┐
       │   < pivot    │      == pivot      │  chưa phân loại  │    > pivot    │
       └──────────────┴────────────────────┴──────────────────┴───────────────┘
       0            lt                   i                  gt             len-1
       ► Vùng `== pivot` nằm chết đúng chỗ, KHÔNG BAO GIỜ bị chia tiếp -> Toàn phần tử trùng = O(N)!
    3. Gọi đệ quy DUY NHẤT vào nửa NGẮN HƠN (luôn <= N/2), gán `data = nửa dài hơn` cho vòng `while`!
       ► Độ sâu Stack Frames tối đa trong MỌI trường hợp bị chặn cứng bởi <= log2(N) (chỉ ~20 khung với 1M phần tử)!
```

#### `Mergesort` Ổn định & Kiến trúc Sắp xếp Thực chiến trong Thư viện chuẩn Rust 2024

Dù `quicksort` tại chỗ có ưu thế bộ nhớ đệm xuất sắc và không cần thêm RAM ($O(\log N)$ khung ngăn xếp), nó lại **không ổn định (*unstable*)**: khi hai sinh viên có cùng điểm số `9.0`, thao tác hoán đổi xa qua chốt có thể đảo thứ tự ban đầu của họ. Trong những bài toán sắp xếp bảng nhiều cột (*multi-key sort*, chẳng hạn sắp theo Tên trước rồi sắp theo Điểm sau mà vẫn muốn giữ thứ tự Tên ở các bạn đồng điểm), ta cần một thuật toán **sắp xếp ổn định (*stable sort*)**.

`mergesort` trong `code/ch30/src/main.rs` đạt **tính ổn định tuyệt đối** chỉ bằng đúng một dấu bất đẳng thức nhỏ ở bước trộn: `if left[i] <= right[j]` (khi bằng nhau, luôn lấy phần tử ở nửa **trái** đưa vào trước!). Đồng thời, thay vì cấp phát `Vec` mới ở mỗi tầng đệ quy (gây ra $O(N)$ lần gọi bộ cấp phát hệ thống), ta cấp phát **duy nhất một vùng đệm phụ `scratch = data.to_vec()`** ngay trước khi vào đệ quy — giảm áp lực lên Heap xuống còn đúng $1$ lần cấp phát cho toàn bộ mảng.

Trong thư viện chuẩn **Rust 2024** (từ phiên bản Rust 1.81 trở đi), hai hàm sắp xếp có sẵn còn tiến xa hơn thế:
- **`slice::sort()`** sử dụng thuật toán **`driftsort`** (ổn định, kế thừa và nâng cấp từ tư tưởng Timsort/merge sort): tự động phát hiện các đoạn con vốn đã tăng hoặc giảm sẵn trong dữ liệu thực tế (*natural runs*), dùng Insertion Sort cho đoạn ngắn và trộn cân bằng, đạt **$O(N \log N)$ ở mọi trường hợp xấu nhất** và **$O(N)$ trên dữ liệu gần như đã sắp xếp**.
- **`slice::sort_unstable()`** sử dụng **`ipnsort`** (*in-place pattern-defeating quicksort* thế hệ mới): kết hợp Quicksort chọn chốt thông minh, chuyển xuống Insertion Sort cho lát cắt nhỏ ($\le 20\text{–}32$ phần tử để ăn trọn L1 Cache) và tự động chuyển hẳn sang **Heapsort** ngay khi độ sâu đệ quy vượt ngưỡng $\approx 2 \log_2 N$ để khóa chặt cận trên $O(N \log N)$ ngay cả trước đầu vào thù địch! Trong code sản xuất hằng ngày, bạn hãy luôn dùng `sort()` hoặc `sort_unstable()` của thư viện chuẩn; tự viết `quicksort` và `mergesort` giúp bạn làm chủ hoàn toàn lý thuyết chia để trị, phân vùng và kiểm soát bộ nhớ bên dưới.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

1. Nếu viết hàm `lower_bound(slice: &[i32], target: i32)` theo nửa đóng `[lo, hi]` với `let mut hi = slice.len() - 1;` và cập nhật `hi = mid - 1`, những đầu vào nào sẽ làm hàm **hoảng loạn (`panic!`) ngay ở chế độ debug**?
2. Tại sao trong `quicksort` 3 chiều ở `code/ch30/src/main.rs`, dòng `gt -= 1;` khi gặp `Ordering::Greater` **không bao giờ** có thể gây tràn dưới (`underflow`) kiểu `usize`? Và tại sao dùng vòng `while` cho nửa dài hơn lại chặn được `Stack Overflow`?

- **Phân tích**:
  1. Hai đầu vào gây `panic!` lập tức trên kiểu không dấu `usize`: (a) khi `slice` **rỗng (`len() == 0`)**, phép gán khởi tạo `slice.len() - 1` bị `0usize - 1` ngay dòng đầu; và (b) khi `target` **nhỏ hơn mọi phần tử trong mảng** (hoặc nằm ở đầu mảng có kích thước `1`–`2`), `mid` chạm `0` và nhánh `hi = mid - 1` thực hiện `0usize - 1`! Nửa khoảng `[lo, hi)` với `hi = slice.len()` và `hi = mid` loại trừ tuyệt đối cả hai phép trừ âm này.
  2. Trong vòng lặp phân vùng 3 chiều, ta khởi tạo `lt = 0`, `i = 1`, `gt = data.len() - 1` (với `data.len() >= 3`). Trong suốt vòng lặp `while i <= gt`, biến `i` chỉ đứng yên hoặc tăng lên (`i >= 1` luôn đúng), suy ra bất cứ khi nào thân vòng lặp chạy thì `gt >= i >= 1`! Do đó `gt -= 1` tối đa chỉ đưa `gt` về `0`, hoàn toàn an toàn trước lỗi tràn dưới `usize`. Còn việc đệ quy duy nhất trên nửa **nhỏ hơn** bảo đảm kích thước nửa đó luôn $\le N/2$, nên độ sâu ngăn xếp bị chặn cứng bởi $\lfloor \log_2 N \rfloor$: kể cả mảng $4$ tỷ phần tử cũng chỉ tiêu tốn tối đa $32$ khung ngăn xếp!
</details>

---

### 5. Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

Bảng dưới đây đối chiếu trực diện cách tiếp cận Bảng băm, Đồ thị, Tìm kiếm và Sắp xếp của **Rust 2024** với hai nhóm ngôn ngữ công nghiệp quen thuộc:

| Tiêu chí kỹ thuật | `C / C++` | `Python / JS / Go` | `Rust 2024` |
|---|---|---|---|
| **Bảng băm chuẩn & Bố cục RAM** | `std::unordered_map` dùng **Separate Chaining** (con trỏ nút rời, nhiều *cache miss*, dễ bị HashDoS nếu không đổi hash) | Python `dict` & Go `map` dùng bảng địa chỉ mở/bucket; JS `Map` giữ thứ tự chèn; Go & Python có hạt giống chống DoS | **`HashMap<K, V>` (`hashbrown` SwissTable)**: mảng phẳng + 16B SIMD control bytes; mặc định **`SipHash 1-3`** (`RandomState`) chống HashDoS |
| **Biểu diễn Đồ thị** | Con trỏ thô / `std::vector<std::vector<int>>` (nguy cơ rò rỉ hoặc *dangling pointer* nếu đỉnh bị xóa) | Object/dict trỏ chéo lẫn nhau (an toàn nhờ GC, nhưng tốn RAM và chi phí truy dấu rác) | **Danh sách kề chỉ số `Vec<Vec<usize>>`** hoặc Arena: 100% Safe Rust, không chu trình `Rc`, một lệnh `Drop` giải phóng trọn đồ thị |
| **Tìm kiếm nhị phân chuẩn** | `std::lower_bound` (trả về iterator; cẩn thận tràn hiệu nếu tự viết bằng chỉ số) | Python `bisect.bisect_left`; Go `sort.Search` / `slices.BinarySearch` | **`slice.binary_search(&x)`** (trả `Result<usize, usize>` vừa báo tìm thấy vừa chỉ vị trí chèn!) và **`slice.partition_point(...)`** |
| **Sắp xếp chuẩn trong stdlib** | `std::sort` (**Introsort** — *unstable*); `std::stable_sort` (**Mergesort** — *stable*, cấp phát phụ) | Python `list.sort` (**Timsort** — *stable*); Go `slices.Sort` (**pdqsort**); JS V8 **Timsort** | **`slice.sort()` (`driftsort`, *stable*)** & **`slice.sort_unstable()` (`ipnsort`, *unstable*, 0 cấp phát)** |
| **Ràng buộc kiểu khi Tra cứu / Sắp xếp** | Lỗi template dài hàng trang tại điểm khởi tạo nếu thiếu `operator<` hoặc `std::hash` | Lỗi kiểu chỉ nổ lúc chạy (*TypeError* khi gặp khóa `unhashable` hoặc không so được) | Kiểm tra tĩnh **`Eq + Hash`** hoặc **`Ord`** ngay lúc biên dịch; chặn `f64` chứa `NaN` bằng lỗi `E0277` rõ ràng |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Tra cứu hai lượt `contains_key` + `get_mut` hoặc giữ tham chiếu mượn vắt qua `insert`**:
   - ❌ **Đối mẫu**: Gọi `if !map.contains_key(&k) { map.insert(k.clone(), 0); } *map.get_mut(&k).unwrap() += 1;` — vừa băm khóa nhiều lần vô ích, vừa dễ gọi `.clone()` thừa và dễ đụng `E0502`/`E0499`.
   - ✅ **Chuẩn mực**: Dùng **`*map.entry(key).or_insert(0) += 1;`** hoặc `entry(key).or_insert_with(...)` để tra cứu đúng `1` lần duy nhất; dùng `.get("lit")` trên `HashMap<String, V>` nhờ `Borrow<str>` để không cấp phát `String`.
2. **Dựng đồ thị bằng `Rc<RefCell<Node>>`**:
   - ❌ **Đối mẫu**: Cố chuyển nguyên xi mô hình OOP với `neighbors: Vec<Rc<RefCell<Node>>>`, tạo rò rỉ bộ nhớ vĩnh viễn khi có cạnh vòng và dễ gây `panic!` lúc chạy với `RefCell::borrow_mut()`.
   - ✅ **Chuẩn mực**: Lưu toàn bộ đỉnh tập trung và nối cạnh qua chỉ số `usize` (`Vec<Vec<usize>>`), đạt tốc độ truy cập tuần tự cao và bảo đảm an toàn hoàn toàn ở pha biên dịch.
3. **Tin tưởng thứ tự duyệt `HashMap` hoặc dùng hàm băm yếu cho đầu vào từ mạng**:
   - ❌ **Đối mẫu**: Duyệt `for (k, v) in &map` rồi mặc định thứ tự xuất ra luôn cố định giữa các lần chạy (dẫn tới lỗi không tất định!), hoặc thay `SipHash` bằng hàm băm đơn giản cho đầu vào HTTP/JSON từ ngoài.
   - ✅ **Chuẩn mực**: Giữ `RandomState` (`SipHash 1-3`) cho mọi đầu vào không tin cậy; khi cần thứ tự xuất tất định (như `top_k_frequent`), đổ kết quả ra `Vec` rồi `.sort_by(...)` kèm tiêu chí phụ phá vỡ thế hòa, hoặc dùng `BTreeMap`.
4. **Viết `(lo + hi) / 2` và `hi = mid - 1` trên `usize` trong tìm kiếm nhị phân**:
   - ❌ **Đối mẫu**: Áp dụng nguyên xi công thức nửa đóng từ C khiến `slice.len() - 1` hoặc `mid - 1` tràn dưới `usize` khi mảng rỗng hay tìm giá trị nhỏ nhất.
   - ✅ **Chuẩn mực**: Luôn dùng nửa khoảng `[lo, hi)` với `lo + (hi - lo) / 2` và `hi = mid`, hoặc ưu tiên sẵn **`slice::binary_search`** / **`slice::partition_point`** từ thư viện chuẩn.
5. **Dùng Quicksort chốt cuối trên dữ liệu đã có thứ tự hoặc bỏ qua tính ổn định**:
   - ❌ **Đối mẫu**: Dùng Lomuto partition phần tử cuối đệ quy cả hai nhánh (gây $O(N^2)$ + Stack Overflow trên mảng tăng dần/trùng lặp) hoặc dùng `sort_unstable` khi cần giữ thứ tự gốc của các bản ghi đồng khóa.
   - ✅ **Chuẩn mực**: Khi tự cài đặt, dùng **trung vị 3 điểm + phân vùng 3 chiều + đệ quy nửa nhỏ hơn** (hoặc `mergesort` với một vùng đệm `scratch`); trong ứng dụng thực tế, dùng `slice::sort_unstable()` cho tốc độ tối đa và `slice::sort()` khi cần tính ổn định.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Năm thí nghiệm độc lập dưới đây tuân thủ chuẩn **Rust 2024** thuần thư viện chuẩn (`0` cảnh báo, chạy hoàn toàn ngoại tuyến). Hãy chạy lần lượt từng bài để quan sát trực tiếp từng cơ chế vừa phân tích:

### Thí nghiệm 1: `HashMap` `Entry` API, `Borrow<str>`, Mô phỏng Va chạm `HashDoS` & `Hash Join` $O(N + M)$

```rust
use std::collections::HashMap;
use std::hash::{BuildHasher, Hash, Hasher};

#[derive(Default)]
struct BadZeroBuildHasher;
struct BadZeroHasher;
impl Hasher for BadZeroHasher {
    fn finish(&self) -> u64 { 0 }
    fn write(&mut self, _: &[u8]) {}
}
impl BuildHasher for BadZeroBuildHasher {
    type Hasher = BadZeroHasher;
    fn build_hasher(&self) -> Self::Hasher { BadZeroHasher }
}

fn main() {
    // 1. Entry API & tra cứu bằng `&str` không cần cấp phát String mới (nhờ `Borrow<str>`)
    let mut counts: HashMap<String, usize> = HashMap::new();
    for word in "rust nhanh rust an toàn rust".split_whitespace() {
        *counts.entry(word.to_string()).or_insert(0) += 1;
    }
    assert_eq!(counts.get("rust"), Some(&3)); // &str tra cứu trực tiếp trên HashMap<String, _>!

    // 2. Hash Join giữa bảng Users và Orders trong O(N + M)
    let users = [(1, "An"), (2, "Bình"), (3, "Chi")];
    let orders = [(1, "Bàn phím"), (1, "Chuột"), (3, "Màn hình")];
    let mut order_index: HashMap<u32, Vec<&str>> = HashMap::new();
    for &(uid, item) in &orders {
        order_index.entry(uid).or_default().push(item);
    }
    let mut joined = Vec::new();
    for &(uid, name) in &users {
        if let Some(items) = order_index.get(&uid) {
            for &item in items {
                joined.push((name, item));
            }
        }
    }
    assert_eq!(joined, vec![("An", "Bàn phím"), ("An", "Chuột"), ("Chi", "Màn hình")]);

    // 3. Cho thấy mọi khóa cùng rơi về bucket 0 nếu dùng hàm băm suy biến (nguy cơ HashDoS)
    let mut bad_map: HashMap<&str, usize, BadZeroBuildHasher> = HashMap::with_hasher(BadZeroBuildHasher);
    bad_map.insert("k1", 10);
    bad_map.insert("k2", 20);
    let mut h1 = bad_map.hasher().build_hasher();
    "k1".hash(&mut h1);
    let mut h2 = bad_map.hasher().build_hasher();
    "k2".hash(&mut h2);
    assert_eq!(h1.finish(), h2.finish()); // Va chạm 100%!
    println!("Thí nghiệm 1 thành công: Hash Join cho {joined:?}, va chạm hash={}", h1.finish());
}
```

### Thí nghiệm 2: Đồ thị Chỉ số (`Vec<Vec<usize>>`), BFS Khoảng cách & Truy vết Lộ trình Ngắn nhất

```rust
use std::collections::VecDeque;

struct SimpleGraph {
    adj: Vec<Vec<usize>>,
    names: Vec<&'static str>,
}

impl SimpleGraph {
    fn new() -> Self {
        Self { adj: Vec::new(), names: Vec::new() }
    }
    fn add_vertex(&mut self, name: &'static str) -> usize {
        let id = self.names.len();
        self.names.push(name);
        self.adj.push(Vec::new());
        id
    }
    fn add_edge(&mut self, u: usize, v: usize) {
        self.adj[u].push(v);
        self.adj[v].push(u);
    }
    fn shortest_path(&self, start: usize, target: usize) -> Option<Vec<&'static str>> {
        let n = self.adj.len();
        let mut visited = vec![false; n];
        let mut parent = vec![None; n];
        let mut q = VecDeque::new();
        visited[start] = true;
        q.push_back(start);

        while let Some(u) = q.pop_front() {
            if u == target {
                let mut route = Vec::new();
                let mut cur = Some(target);
                while let Some(node) = cur {
                    route.push(self.names[node]);
                    cur = parent[node];
                }
                route.reverse();
                return Some(route);
            }
            for &v in &self.adj[u] {
                if !visited[v] {
                    visited[v] = true; // Đánh dấu ngay lúc đẩy vào hàng đợi!
                    parent[v] = Some(u);
                    q.push_back(v);
                }
            }
        }
        None
    }
}

fn main() {
    let mut metro = SimpleGraph::new();
    let ben_thanh = metro.add_vertex("Bến Thành");
    let nha_hat = metro.add_vertex("Nhà Hát");
    let cho_lon = metro.add_vertex("Chợ Lớn");
    let tan_binh = metro.add_vertex("Tân Bình");
    let cu_chi = metro.add_vertex("Củ Chi"); // Cô lập

    metro.add_edge(ben_thanh, nha_hat);
    metro.add_edge(nha_hat, tan_binh);
    metro.add_edge(ben_thanh, cho_lon);
    metro.add_edge(cho_lon, tan_binh);

    let path = metro.shortest_path(ben_thanh, tan_binh).unwrap();
    assert_eq!(path.len() - 1, 2);
    assert_eq!(metro.shortest_path(ben_thanh, cu_chi), None);
    println!("Thí nghiệm 2 thành công: lộ trình 2 chặng = {path:?}");
}
```

### Thí nghiệm 3: Sắp xếp Topo Tất định (Kahn + `BinaryHeap<Reverse<usize>>`) & Phát hiện Chu trình Cargo

```rust
use std::cmp::Reverse;
use std::collections::BinaryHeap;

fn topo_order(n: usize, edges: &[(usize, usize)]) -> Result<Vec<usize>, usize> {
    let mut adj = vec![Vec::new(); n];
    let mut in_deg = vec![0usize; n];
    for &(u, v) in edges {
        adj[u].push(v);
        in_deg[v] += 1;
    }
    let mut ready = BinaryHeap::new();
    for (i, &deg) in in_deg.iter().enumerate() {
        if deg == 0 {
            ready.push(Reverse(i));
        }
    }
    let mut order = Vec::with_capacity(n);
    while let Some(Reverse(u)) = ready.pop() {
        order.push(u);
        for &v in &adj[u] {
            in_deg[v] -= 1;
            if in_deg[v] == 0 {
                ready.push(Reverse(v));
            }
        }
    }
    if order.len() == n { Ok(order) } else { Err(order.len()) }
}

fn main() {
    let names = ["core", "net", "parser", "app"];
    // core -> net, core -> parser, net -> app, parser -> app
    let ok = topo_order(4, &[(0, 1), (0, 2), (1, 3), (2, 3)]).unwrap();
    let labels: Vec<&str> = ok.iter().map(|&i| names[i]).collect();
    assert_eq!(labels, vec!["core", "net", "parser", "app"]);

    // Chu trình net <-> parser chặn tiến trình hoàn tất!
    let err = topo_order(4, &[(0, 1), (1, 2), (2, 1), (2, 3)]);
    assert_eq!(err, Err(1)); // Chỉ xong được `core` (0), kẹt ở 3 đỉnh còn lại!
    println!("Thí nghiệm 3 thành công: build order = {labels:?}, cycle trapped = {err:?}");
}
```

### Thí nghiệm 4: `Union-Find`, `Dijkstra` (`BinaryHeap<Reverse<...>>`) & `Kruskal MST`

```rust
use std::cmp::Reverse;
use std::collections::BinaryHeap;

struct Dsu { parent: Vec<usize>, rank: Vec<usize> }
impl Dsu {
    fn new(n: usize) -> Self { Self { parent: (0..n).collect(), rank: vec![0; n] } }
    fn find(&mut self, mut x: usize) -> usize {
        let mut r = x;
        while self.parent[r] != r { r = self.parent[r]; }
        while self.parent[x] != r { let next = self.parent[x]; self.parent[x] = r; x = next; }
        r
    }
    fn union(&mut self, a: usize, b: usize) -> bool {
        let (ra, rb) = (self.find(a), self.find(b));
        if ra == rb { return false; }
        if self.rank[ra] < self.rank[rb] { self.parent[ra] = rb; }
        else if self.rank[ra] > self.rank[rb] { self.parent[rb] = ra; }
        else { self.parent[rb] = ra; self.rank[ra] += 1; }
        true
    }
}

fn main() {
    // 1. Kruskal MST nối 4 trạm mạng
    let mut edges = vec![(0, 1, 10_u64), (0, 2, 6), (0, 3, 5), (2, 3, 4), (1, 3, 15)];
    edges.sort_by_key(|e| e.2);
    let mut dsu = Dsu::new(4);
    let mut mst_cost = 0;
    for &(u, v, w) in &edges {
        if dsu.union(u, v) { mst_cost += w; }
    }
    assert_eq!(mst_cost, 19); // 2-3(4) + 0-3(5) + 0-1(10)

    // 2. Dijkstra trên đồ thị có hướng trọng số không âm
    let adj = vec![vec![(1, 4_u64), (2, 1)], vec![(3, 1)], vec![(1, 2), (3, 5)], vec![]];
    let mut dist = vec![None; 4];
    dist[0] = Some(0);
    let mut pq = BinaryHeap::from([Reverse((0_u64, 0_usize))]);
    while let Some(Reverse((d, u))) = pq.pop() {
        if dist[u].is_some_and(|best| d > best) { continue; }
        for &(v, w) in &adj[u] {
            let nd = d + w;
            if dist[v].is_none_or(|old| nd < old) {
                dist[v] = Some(nd);
                pq.push(Reverse((nd, v)));
            }
        }
    }
    assert_eq!(dist, vec![Some(0), Some(3), Some(1), Some(4)]);
    println!("Thí nghiệm 4 thành công: MST={mst_cost}, Dijkstra dist={dist:?}");
}
```

### Thí nghiệm 5: `lower_bound` Không Tràn Chỉ số, `Quicksort` 3 chiều & Tính Ổn định của `Mergesort`

```rust
use std::cmp::Ordering;

fn lower_bound<T: Ord>(s: &[T], target: &T) -> usize {
    let (mut lo, mut hi) = (0, s.len());
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if &s[mid] < target { lo = mid + 1; } else { hi = mid; }
    }
    lo
}

fn stable_mergesort<T: Ord + Clone>(data: &mut [T]) {
    if data.len() <= 1 { return; }
    let mid = data.len() / 2;
    stable_mergesort(&mut data[..mid]);
    stable_mergesort(&mut data[mid..]);
    let merged = {
        let (left, right) = (&data[..mid], &data[mid..]);
        let (mut i, mut j) = (0, 0);
        let mut buf = Vec::with_capacity(data.len());
        while i < left.len() && j < right.len() {
            if left[i] <= right[j] { buf.push(left[i].clone()); i += 1; }
            else { buf.push(right[j].clone()); j += 1; }
        }
        buf.extend_from_slice(&left[i..]);
        buf.extend_from_slice(&right[j..]);
        buf
    };
    data.clone_from_slice(&merged);
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Entry { score: u32, id: &'static str }
impl Ord for Entry { fn cmp(&self, o: &Self) -> Ordering { self.score.cmp(&o.score) } }
impl PartialOrd for Entry { fn partial_cmp(&self, o: &Self) -> Option<Ordering> { Some(self.cmp(o)) } }

fn main() {
    let nums = [10, 20, 20, 20, 35, 50];
    let first_20 = lower_bound(&nums, &20);
    let after_20 = lower_bound(&nums, &21);
    assert_eq!((first_20, after_20), (1, 4)); // Đếm ngay có 4 - 1 = 3 số 20!

    let mut rows = vec![
        Entry { score: 8, id: "An" },
        Entry { score: 9, id: "Bình" },
        Entry { score: 8, id: "Chi" },
    ];
    stable_mergesort(&mut rows);
    let ids: Vec<&str> = rows.iter().map(|r| r.id).collect();
    assert_eq!(ids, vec!["An", "Chi", "Bình"]); // "An" luôn đứng trước "Chi" khi đồng điểm 8!
    println!("Thí nghiệm 5 thành công: dải số 20 = {first_20}..{after_20}, thứ tự ổn định = {ids:?}");
}
```

> **Mã nguồn chuẩn thực hành đầy đủ (`code/ch30/src/main.rs`)**: Biên dịch sạch theo chuẩn **Rust 2024** thuần `std` (`#![forbid(unsafe_code)]`, `0` cảnh báo dưới `-D warnings`, `0` `#[allow(dead_code)]`) kèm **25 unit tests** tất định chạy hoàn toàn ngoại tuyến.

### Giải phẫu Kiến trúc Crate `ch30` & Bất biến Kỹ thuật

Để nối liền trực tiếp cơ chế lý thuyết với mã nguồn sản xuất, crate [`code/ch30/src/main.rs`](./code/ch30/src/main.rs) tổ chức thành năm phân hệ tách bạch rõ ràng trách nhiệm và bất biến kiểm chứng:

1. **Phân hệ Bảng băm (`word_frequencies`, `top_k_frequent`, `hash_join`, `LinearProbingMap`)**:
   - `word_frequencies` và `top_k_frequent` tận dụng `HashMap::entry().or_insert(0)` để đếm tần suất trong một lần băm và phá vỡ thế hòa bằng tiêu chí từ điển nhằm bảo đảm đầu ra tất định 100%. `hash_join` cài phép nối bảng $O(N + M)$ trên hai lát cắt bất kỳ có khóa `K: Eq + Hash`.
   - `LinearProbingMap<K, V, S>` tự triển khai bảng băm địa chỉ mở dùng chiến lược **Tombstone**, ép sức chứa luôn là lũy thừa của `2` để dùng phép `& (cap - 1)` và kích hoạt tái băm khi `len + tombstones` vượt $75\%$. Đi kèm hai `BuildHasher`: `Fnv1aBuildHasher` (phân phối nhanh tất định) và `CollidingBuildHasher` (ép va chạm toàn phần để kiểm chứng trực tiếp cuộc tấn công **HashDoS** qua `get_with_probes`).
2. **Phân hệ Đồ thị Chỉ số (`Graph`, `DirectedGraph`, `CycleError`)**:
   - `Graph` giữ danh sách kề `Vec<Vec<usize>>` cùng `vertex_names`, cung cấp `bfs_shortest_distance`, `bfs_shortest_path` (đánh dấu `visited` ngay khi đẩy vào `VecDeque` để chặn chèn trùng), và `connected_components` trả về các thành phần liên thông theo thứ tự chỉ số chuẩn hóa.
   - `DirectedGraph` cài thuật toán Kahn (`topological_sort`) dùng `BinaryHeap<Reverse<usize>>` để sắp xếp phụ thuộc có hướng tất định và trả về lỗi có cấu trúc `Err(CycleError)` nếu tồn tại chu trình.
3. **Phân hệ Tập rời rạc `UnionFind`**:
   - Dùng **nén đường lặp hai lượt** trong `find()` để miễn nhiễm tuyệt đối với lỗi tràn ngăn xếp trên chuỗi nút dài, kết hợp **hợp theo hạng** (`rank`) và bộ đếm `component_count()` cập nhật mỗi khi nối hai cụm rời rạc.
4. **Phân hệ Đồ thị Có Trọng số (`WeightedGraph`, `Edge`, `kruskal_mst`)**:
   - `WeightedGraph::dijkstra` và `dijkstra_path` dùng `BinaryHeap<Reverse<(u64, usize)>>` với kỹ thuật xóa lười và phép cộng an toàn `checked_add` để chặn tràn `u64`. `kruskal_mst` sắp xếp cạnh tất định theo `(weight, u, v)` rồi chọn lọc cây/rừng khung nhỏ nhất qua `UnionFind`.
5. **Phân hệ Tìm kiếm & Sắp xếp Cốt lõi (`lower_bound`, `binary_search`, `quicksort`, `mergesort`)**:
   - `lower_bound` và `binary_search` hoạt động trên nửa khoảng `[lo, hi)` với `lo + (hi - lo) / 2` chống tràn chỉ số và tràn dưới `usize`.
   - `quicksort` dùng chọn chốt trung vị ba điểm + phân vùng 3 chiều Dutch National Flag không cần `T: Clone` + luôn đệ quy vào nửa ngắn hơn để chặn độ sâu ngăn xếp ở $O(\log N)$, còn `mergesort` bảo toàn tính ổn định với duy nhất một vùng đệm phụ `scratch` cấp phát trước.

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Khi lập trình Bảng băm, Đồ thị và Thuật toán sắp xếp trong Rust 2024, bạn sẽ thường xuyên gặp năm mã lỗi biên dịch cốt lõi dưới đây:

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **E0599** | `the method 'insert' exists for struct 'HashMap<UserKey, &str>', but its trait bounds were not satisfied` | Khởi tạo `HashMap::new()` không đòi `Hash + Eq`, nên lỗi chỉ lộ ra lúc gọi `insert`/`get` trên struct thiếu hai trait này. | Thêm `#[derive(Hash, PartialEq, Eq)]` lên khai báo struct dùng làm khóa. |
| **E0382** | `borrow of moved value: 'key'` | Gọi `counts.insert(key, 1)` làm `String` bị di chuyển quyền sở hữu (*Move*) vào trong `HashMap`, rồi dòng sau lại đọc `key`. | Dùng `.clone()` nếu cần bản sao, hoặc để bảng băm giữ tham chiếu `&str` nếu vòng đời cho phép. |
| **E0502** | `cannot borrow 'adj' as mutable because it is also borrowed as immutable` | Đang duyệt vòng `for &nbr in &adj[0]` (mượn `&` toàn mảng kề) mà bên trong lại gọi `adj[nbr].push(...)` hoặc `graph.add_edge(...)`. | Thu thập các chỉ số mục tiêu sang một `Vec` tạm trước khi sửa đổi, hoặc dùng `split_at_mut`. |
| **E0308** | `mismatched types: expected '&_', found 'String'` | Truyền thẳng biến sở hữu `String` vào `counts.get(key)` thay vì tham chiếu `&key` hay lát cắt `&str` (`Borrow<str>`). | Truyền tham chiếu `counts.get(&key)` hoặc lát cắt chuỗi `counts.get(key.as_str())`. |
| **E0277** | `the trait bound 'f64: Ord' is not satisfied` (hoặc `f64: Eq` / `f64: Hash`) | Đưa số thực `f64` (hay struct chứa `f64`) vào khóa `HashMap`, `quicksort` hoặc `BinaryHeap`; vì `NaN != NaN` nên `f64` không có `Eq`/`Ord`/`Hash`. | Quy đổi sang số nguyên cố định (*fixed-point `u64`*) hoặc dùng kiểu bọc kiểm tra loại `NaN` trước khi so sánh. |

### Chẩn đoán Thực tế từ `rustc --edition 2024` Khi Quên Trait, Di chuyển Khóa & Xung đột Mượn trên Đồ thị

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (đánh dấu `rust,ignore` để minh họa):
use std::collections::HashMap;

struct UserKey { id: u32 } // Thiếu derive(Eq, Hash, PartialEq)

pub fn broken_examples() {
    let mut users: HashMap<UserKey, &str> = HashMap::new();
    users.insert(UserKey { id: 1 }, "An"); // LỖI E0599

    let mut counts = HashMap::new();
    let key = String::from("rust");
    counts.insert(key, 1);
    println!("key={key}");                 // LỖI E0382: `key` đã Move vào `counts`!

    let mut adj: Vec<Vec<usize>> = vec![vec![1], vec![0]];
    for &nbr in &adj[0] {
        adj[nbr].push(2);                  // LỖI E0502: mượn `&mut adj` khi đang lặp `&adj[0]`!
    }
}
```

Đầu ra chẩn đoán thực tế từ trình biên dịch `rustc --edition 2024`:

```text
error[E0599]: the method `insert` exists for struct `HashMap<UserKey, &str>`, but its trait bounds were not satisfied
 --> src/lib.rs:8:11
  |
3 | struct UserKey { id: u32 }
  | -------------- doesn't satisfy `UserKey: Eq` or `UserKey: Hash`
...
8 |     users.insert(UserKey { id: 1 }, "An");
  |           ^^^^^^
  |
  = note: the following trait bounds were not satisfied:
          `UserKey: Eq`
          `UserKey: Hash`
help: consider annotating `UserKey` with `#[derive(Eq, Hash, PartialEq)]`

error[E0382]: borrow of moved value: `key`
  --> src/lib.rs:13:20
   |
11 |     let key = String::from("rust");
   |         --- move occurs because `key` has type `String`, which does not implement the `Copy` trait
12 |     counts.insert(key, 1);
   |                   --- value moved here
13 |     println!("key={key}");
   |                    ^^^ value borrowed here after move

error[E0502]: cannot borrow `adj` as mutable because it is also borrowed as immutable
  --> src/lib.rs:17:9
   |
16 |     for &nbr in &adj[0] {
   |                 -------
   |                 ||
   |                 |immutable borrow occurs here
   |                 immutable borrow later used here
17 |         adj[nbr].push(2);
   |         ^^^ mutable borrow occurs here
```

Hãy quan sát cách `rustc` phân biệt rạch ròi ba pha kiểm tra: lỗi thiếu trait `Eq + Hash` (`E0599`) được chỉ rõ ngay tại khai báo struct kèm gợi ý `#[derive(Eq, Hash, PartialEq)]`; sau khi qua pha ràng buộc trait, *Borrow Checker* bắt ngay dòng `key` bị di chuyển trước khi đọc (`E0382`) và điểm xung đột giữa vòng lặp mượn đọc `&adj[0]` với lệnh sửa `adj[nbr].push(2)` (`E0502`). Giải mã chính xác ba dòng chỉ điểm của `rustc` giúp bạn xử lý dứt điểm mọi lỗi khi làm việc với bảng băm và đồ thị chỉ số trong vài giây.

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ
1. **SwissTable & `SipHash 1-3`**: `std::collections::HashMap` lưu phẳng trên Heap với nhóm `16` byte điều khiển SIMD và khóa bí mật ngẫu nhiên hóa chống **HashDoS**; bảng địa chỉ mở cần **Tombstone** khi xóa để không làm đứt chuỗi dò và nên tái băm theo `len + tombstones`.
2. **Entry API & `Borrow<Q>`**: Dùng `.entry(key).or_insert(...)` để băm đúng `1` lần duy nhất; dùng `&str` tra cứu `HashMap<String, V>` không cấp phát thừa; và không bao giờ tin vào thứ tự duyệt thô của `HashMap`.
3. **Đồ thị Chỉ số (`Vec<Vec<usize>>`)**: Thay thế hoàn toàn mô hình `Rc<RefCell<Node>>` để loại bỏ rò rỉ bộ nhớ vòng và đạt `100%` Safe Rust; khi dùng BFS luôn đánh dấu `visited[neighbor] = true` ngay lúc đẩy vào `VecDeque`, còn với DAG hãy dùng thuật toán Kahn để phát hiện chu trình.
4. **Bộ ba Đồ thị Kinh điển**: `UnionFind` (nén đường lặp + hợp theo hạng) chạy ở $O(\alpha(N))$; `Dijkstra` dùng `BinaryHeap<Reverse<...>>` kèm xóa lười và `checked_add` cho cạnh không âm; `Kruskal` ghép sắp xếp cạnh và `UnionFind` tìm MST trong $O(E \log E)$.
5. **Tìm kiếm & Sắp xếp Không Bẫy Biên**: Viết `lower_bound` trên nửa khoảng `[lo, hi)` với `lo + (hi - lo) / 2`; cài `quicksort` 3 chiều trung vị ba điểm và đệ quy nửa nhỏ hơn để khóa độ sâu Stack ở $O(\log N)$, hoặc chọn `mergesort` / `slice::sort()` khi cần tính ổn định.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Tìm phần tử xuất hiện nhiều nhất `most_common` tất định)**:
   Sử dụng `HashMap` và Entry API, viết hàm `pub fn most_common(list: &[i32]) -> Option<i32>` trả về số nguyên có tần suất xuất hiện cao nhất trong $O(N)$, bảo đảm kết quả luôn tất định khi có nhiều giá trị cùng tần suất cực đại (ưu tiên khóa lớn hơn hoặc nhất quán theo thứ tự xác định) và không phụ thuộc thứ tự duyệt ngẫu nhiên của `HashMap`.
2. **Bài tập 2 (Trung bình — Phát hiện đỉnh cô lập `isolated_vertices` trên `Graph`)**:
   Mở rộng kiểu `Graph` đã học bằng phương thức `pub fn isolated_vertices(&self) -> Vec<usize>` trả về danh sách chỉ số các đỉnh không nối cạnh nào trong mạng lưới, kèm unit test kiểm chứng cả trường hợp còn đỉnh cô lập lẫn sau khi nối cạnh vào.
3. **Bài tập 3 (Nâng cao — Kiểm tra liên thông bằng DFS `dfs_connected` an toàn trước chu trình)**:
   Cài đặt phương thức `pub fn dfs_connected(&self, u: usize, v: usize) -> bool` trên `Graph` kiểm tra sự tồn tại của một đường đi bất kỳ giữa `u` và `v`, xử lý đúng các biên chỉ số ngoài mảng, đỉnh tự nối chính nó và đồ thị có chu trình mà không lặp vô tận.

---

### Gợi ý & Lời giải

<details>
<summary><b>Bài tập 1 — Gợi ý</b></summary>

Duyệt một lượt đưa tần suất vào `HashMap<i32, usize>` bằng `.entry(x).or_insert(0)`, rồi tìm phần tử cực đại với cặp khóa so sánh `(count, value)` để phá vỡ thế hòa một cách hoàn toàn tất định.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
use std::collections::HashMap;

/// Tìm số nguyên xuất hiện nhiều nhất trong O(N), kết quả tất định khi đồng hạng.
pub fn most_common(list: &[i32]) -> Option<i32> {
    if list.is_empty() {
        return None;
    }

    let mut counts: HashMap<i32, usize> = HashMap::new();
    for &x in list {
        *counts.entry(x).or_insert(0) += 1;
    }

    counts
        .into_iter()
        .max_by_key(|&(value, count)| (count, value))
        .map(|(value, _)| value)
}

#[test]
fn finds_most_common_deterministically() {
    assert_eq!(most_common(&[1, 3, 3, 2, 3, 1]), Some(3));
    assert_eq!(most_common(&[]), None);
    assert_eq!(most_common(&[7]), Some(7));
    // Hòa nhau giữa 1 và 2 -> luôn trả Some(2) bất kể thứ tự duyệt HashMap ngẫu nhiên
    assert_eq!(most_common(&[1, 1, 2, 2]), Some(2));
    assert_eq!(most_common(&[2, 2, 1, 1]), Some(2));
}
```

Chi tiết cốt lõi nằm ở biểu thức `max_by_key(|&(value, count)| (count, value))`. Bởi vì `HashMap` của Rust ngẫu nhiên hóa hạt giống `RandomState` ở mỗi lần chạy (để chống HashDoS), thứ tự duyệt qua `into_iter()` hoàn toàn không cố định. Nếu chỉ so sánh theo `count`, hàm `max_by_key` (vốn trả về phần tử cuối cùng khi bằng nhau) sẽ trả kết quả nhảy qua lại giữa `1` và `2` trên các lần chạy khác nhau! Thêm `value` làm tiêu chí phụ ép hành vi của hàm trở nên tất định tuyệt đối.
</details>

<details>
<summary><b>Bài tập 2 — Gợi ý</b></summary>

Vì `Graph` là đồ thị vô hướng luôn ghi cạnh vào cả hai phía `u` và `v`, một đỉnh cô lập hoàn toàn khi và chỉ khi vector kề `self.adjacency_list[i]` rỗng (`is_empty()`).
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
impl Graph {
    /// Trả về danh sách các đỉnh không có bất kỳ cạnh nối nào trong đồ thị vô hướng.
    pub fn isolated_vertices(&self) -> Vec<usize> {
        self.adjacency_list
            .iter()
            .enumerate()
            .filter(|(_, neighbors)| neighbors.is_empty())
            .map(|(idx, _)| idx)
            .collect()
    }
}

#[test]
fn finds_isolated_vertices() {
    let mut g = Graph::new();
    let a = g.add_vertex("A");
    let b = g.add_vertex("B");
    let c = g.add_vertex("C");
    g.add_edge(a, b);

    assert_eq!(g.isolated_vertices(), vec![c]);

    g.add_edge(b, c);
    assert!(g.isolated_vertices().is_empty());
}
```

Lưu ý quan trọng khi mở rộng sang **đồ thị có hướng** (`DirectedGraph`): kiểm tra `adj[i].is_empty()` lúc đó chỉ khẳng định đỉnh `i` có **bậc ra bằng `0`** (không đi tới đâu), chứ chưa chứng minh nó không nhận cạnh đi vào từ đỉnh khác! Muốn tìm đỉnh cô lập thực sự trên đồ thị có hướng, bạn phải kết hợp kiểm tra đồng thời cả bậc ra bằng `0` lẫn bậc vào bằng `0` (như mảng `in_degree` trong thuật toán Kahn).
</details>

<details>
<summary><b>Bài tập 3 — Gợi ý</b></summary>

Kiểm tra biên `u >= n || v >= n` trước tiên, rồi dùng một tập `visited: HashSet<usize>` (hoặc `Vec<bool>`) truyền xuống hàm trợ giúp đệ quy để chặn chu trình. Nhờ giá trị trả về `bool` của `visited.insert(node)`, bạn gộp luôn thao tác kiểm tra và đánh dấu vào đúng một bước.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
use std::collections::HashSet;

impl Graph {
    /// Kiểm tra xem có tồn tại đường đi giữa `u` và `v` bằng DFS hay không.
    pub fn dfs_connected(&self, u: usize, v: usize) -> bool {
        let n = self.adjacency_list.len();
        if u >= n || v >= n {
            return false;
        }
        let mut visited = HashSet::new();
        self.dfs_visit(u, v, &mut visited)
    }

    fn dfs_visit(&self, current: usize, target: usize, visited: &mut HashSet<usize>) -> bool {
        if current == target {
            return true;
        }
        if !visited.insert(current) {
            return false;
        }
        self.adjacency_list[current]
            .iter()
            .any(|&neighbor| self.dfs_visit(neighbor, target, visited))
    }
}

#[test]
fn dfs_handles_cycles_and_out_of_bounds() {
    let mut g = Graph::new();
    let a = g.add_vertex("A");
    let b = g.add_vertex("B");
    let c = g.add_vertex("C");
    let d = g.add_vertex("D");
    g.add_edge(a, b);
    g.add_edge(b, c);
    g.add_edge(c, a); // Tạo chu trình A - B - C - A

    assert!(g.dfs_connected(a, c));
    assert!(g.dfs_connected(a, a));
    assert!(!g.dfs_connected(a, d));
    assert!(!g.dfs_connected(a, 99));
}
```

Cách gọi `if !visited.insert(current) { return false; }` rất gọn chuẩn Rust: `HashSet::insert` trả về `true` nếu phần tử mới được thêm vào, và `false` nếu nó đã có sẵn — loại bỏ hoàn toàn hai lần tra cứu thừa `contains` rồi `insert`. Khi làm việc với đồ thị khổng lồ có đường đi thẳng dài hàng trăm nghìn đỉnh, bạn chỉ cần thay lệnh đệ quy bằng một ngăn xếp tường minh `let mut stack = vec![u];` trên Heap để tránh giới hạn khung ngăn xếp hệ điều hành.
</details>

---

## Tài liệu gốc & Đọc thêm

1. Thomas H. Cormen, Charles E. Leiserson, Ronald L. Rivest & Clifford Stein — *Introduction to Algorithms (CLRS)*, 4th ed. (MIT Press, 2022): Tiệm cận Big-O, Cấu trúc dữ liệu cơ bản, Bảng băm & Đồ thị.
2. Alexis Beingessner — *Learn Rust With Entirely Too Many Linked Lists* (<https://rust-unofficial.github.io/too-many-lists/>): sở hữu con trỏ thông minh `Box`, `Rc` và `RefCell`.
3. Rust Standard Library Docs — *`std::collections` (`VecDeque`, `BTreeMap`, `HashMap`)* (<https://doc.rust-lang.org/std/collections/>).
