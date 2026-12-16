# Chương 59: Thiết kế hệ thống mở rộng — Cân bằng tải, Băm nhất quán, Giới hạn tần suất & Back-Pressure (Scaling Patterns)

## Giới thiệu & Mục tiêu học tập

Trong hành trình xây dựng hệ thống phân tán từ [Chương 48](./chuong_48.md) đến [Chương 54](./chuong_54.md), bạn đã làm quen với kiến trúc vi dịch vụ, vòng lặp sự kiện `epoll` của Tokio, mô hình Actor giao tiếp qua kênh, dịch vụ REST/gRPC thông lượng cao, bộ đệm phân tán Redis, định lý CAP và đồng thuận Raft. Tuy nhiên, khi một hệ thống bước vào thực tế sản xuất với lưu lượng tăng đột biến gấp hàng chục lần trong vài giây, việc sở hữu từng thành phần riêng lẻ chưa đủ để cứu hệ thống khỏi sụp đổ dây chuyền. Mảnh ghép còn thiếu nằm ở nhóm mẫu thiết kế **mở rộng theo chiều ngang (*Horizontal Scaling Patterns*)**: cách điều phối lưu lượng thông minh ra nhiều nút, cách phân mảnh dữ liệu sao cho thêm bớt máy chủ không phá hủy bộ đệm, cách chặn lưu lượng lạm dụng tại biên, và cách buộc hệ thống biết từ chối dứt khoát khi vượt quá công suất vật lý.

Để nhìn thấy cái giá phải trả khi bỏ qua kỷ luật toán học và cơ chế bảo vệ biên trong thiết kế mở rộng, hãy phân tích ba sự cố sản xuất kinh điển từng làm tê liệt nhiều hạ tầng quy mô lớn:

1. **Thảm họa Tái phân mảnh Bộ đệm khi Mở rộng Cụm (`hash % N` Cache Stampede)**: Một đội ngũ vận hành thấy cụm `10` nút Redis ở [Chương 52](./chuong_52.md) chạm ngưỡng CPU `85%`, liền phấn khởi triển khai thêm nút thứ `11` để san tải. Vì hàm định tuyến đang dùng phép chia dư ngây thơ `hash(key) % N`, mẫu số đột ngột đổi từ `10` sang `11`. Kết quả toán học nghiệt ngã: chỉ khoảng `1/11` (chưa đầy `10%`) số khóa giữ nguyên vị trí cũ, còn hơn `90%` toàn bộ khóa bị đổi đích cùng một lúc. Hàng triệu truy vấn đồng loạt trượt bộ đệm (*cache miss*) rồi dội thẳng xuống cơ sở dữ liệu quan hệ phía sau, biến một thao tác nâng cấp hạ tầng thành thảm họa sập toàn hệ thống (*Thundering Herd*).
2. **Xoắn ốc OOM Hàng đợi Vô hạn & Bão Thử lại (*Unbounded Queue OOM & Retry Storm*)**: Một cổng API nhận trung bình `5.000` yêu cầu mỗi giây khi độ trễ xử lý từ dịch vụ thanh toán là `20 ms`. Bỗng một sự cố mạng khiến độ trễ tăng lên `400 ms`. Nếu máy chủ dùng hàng đợi vô hạn như kênh `unbounded` trong [Chương 50](./chuong_50.md) mà thiếu áp lực ngược, theo **Định luật Little** ($L = \lambda \cdot W$), lượng yêu cầu tồn đọng trong RAM vọt từ `100` lên tối thiểu `2.000` chỉ trong một nhịp, kéo dài thời gian chờ lên hàng chục giây. Phía khách hàng bắt đầu hết giờ (*timeout*) và tự động thử lại, đẩy tốc độ đến $\lambda$ lên gấp ba, biến RAM phình to đến khi bộ *OOM-killer* của Linux tiêu diệt từng pod nối tiếp nhau (*Cascading Failure*).
3. **Bùng phát Ranh giới Cửa sổ & Lệch Vòng băm vì Hàm băm Yếu (*Fixed-Window Boundary Burst & Hash Clustering*)**: Một cổng API cấu hình giới hạn `100` yêu cầu mỗi giây bằng bộ đếm theo giây đồng hồ nguyên vẹn (*fixed window*). Kẻ gọi lạm dụng bắn `100` yêu cầu vào giây `0,990` và tiếp tục bắn `100` yêu cầu vào giây `1,010`. Bộ đếm reset đúng mốc `1,000 s` cho phép tất cả `200` yêu cầu lọt qua chỉ trong `20 ms` — gấp đôi trần thiết kế. Ở tầng phân mảnh dữ liệu, một vòng băm nhất quán viết bằng hàm băm FNV-1a thô sơ đặt các chuỗi nút ảo liền kề `"cache-A#0"`, `"cache-A#1"` vào cùng một cụm giá trị `64` bit gần nhau, khiến một nút gánh quá nửa tải trong khi các nút còn lại gần như ngồi không.

Chương này dẫn dắt bạn xây dựng trọn vẹn kiến trúc mở rộng ngang thuần `std` (`#![forbid(unsafe_code)]`, `0` phụ thuộc ngoài) trong crate `code/ch59/src/main.rs`. Toàn bộ thiết kế kết nối trực tiếp với các nền tảng đã học ở [Chương 06](./chuong_06.md)–[Chương 08](./chuong_08.md) (quyền sở hữu, vay mượn và vòng đời `'a` trong `trait`), [Chương 11](./chuong_11.md)–[Chương 12](./chuong_12.md) (xử lý lỗi miền `Result` và đa hình qua `trait`), [Chương 25](./chuong_25.md) và [Chương 28](./chuong_28.md)–[Chương 30](./chuong_30.md) (`VecDeque`, `BTreeMap`, `HashMap` và độ phức tạp thuật toán), [Chương 51](./chuong_51.md) (cửa sổ trượt và `poll_ready` back-pressure), [Chương 55](./chuong_55.md) (kiểm thử tất định qua `Clock` giả lập), cũng như chuẩn bị cho thực hành Axum ở [Chương 61](./chuong_61.md) và tầng mạng ở [Chương 65](./chuong_65.md) (đối chiếu thuật ngữ chuẩn tại [GLOSSARY.md](./GLOSSARY.md)).

Mục tiêu học tập của chương này:
- Phân tích giới hạn vật lý của mở rộng dọc và chi phí phối hợp khi mở rộng ngang.
- Cài đặt xoay vòng mượt Nginx, ít kết nối nhất và lựa chọn ngẫu nhiên hai máy chủ.
- Chứng minh thảm họa tái phân mảnh của phép chia dư và giải pháp vòng băm nhất quán.
- Áp dụng bộ trộn bit SplitMix64 để tạo hiệu ứng tuyết lở trên các nút ảo.
- So sánh thuật toán xô token vi lượng với cửa sổ trượt nhật ký chống bùng phát ranh giới.
- Thiết kế hàng đợi giới hạn thực thi áp lực ngược theo định luật Little và xả tải.
- Kiểm thử tất định toàn bộ hệ thống giới hạn tần suất bằng đồng hồ giả lập.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Hãy tưởng tượng bạn điều hành một hệ thống nhà hàng chuỗi đang mở rộng cực nhanh vào giờ cao điểm trưa. Bạn không chỉ có một bếp mà có cả một dãy nhiều quầy bếp, một kho tủ giữ đồ ăn ấm, một lễ tân đứng ngoài sảnh và một quy định phòng cháy chữa cháy về số người tối đa trong sảnh chờ. Bốn mẫu thiết kế mở rộng của chương này tương ứng chính xác với bốn quy tắc vận hành giúp chuỗi nhà hàng phục vụ mượt mà thay vì vỡ trận:

```text
┌───────────────────────────────────────────────────────────────────────────────────────────┐
│           HÌNH TƯỢNG: KIẾN TRÚC BỐN LỚP PHÒNG THỦ CỦA CHUỖI NHÀ HÀNG GIỜ CAO ĐIỂM         │
├───────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                           │
│  [1] GIỚI HẠN TẦN SUẤT (Rate Limiting = Thẻ Gọi Món Có Tái Nạp Theo Thời Gian)            │
│      • Xô Token (Token Bucket): Mỗi khách vào giữ sẵn tối đa 3 thẻ; mỗi lần gọi tốn 1     │
│        thẻ, cứ mỗi 1 giây được nạp lại 1 thẻ. Khách quen có thể gọi dồn 3 món lúc đầu     │
│        (bùng nổ có kiểm soát), nhưng không thể hét 100 đơn/phút làm nghẽn quầy thu ngân.  │
│      • Cửa sổ trượt (Sliding Window): Kiểm sổ 60 giây gần nhất bất kể đồng hồ điểm giờ.   │
│                                                                                           │
│  [2] ÁP LỰC NGƯỢC (Back-Pressure = Sức Chứa Phòng Chờ Hữu Hạn & Biển "Tạm Ngưng Nhận")    │
│      • Giá treo đơn ở cửa bếp chỉ có đúng 20 móc (BoundedQueue). Khi móc thứ 21 tới:      │
│        - RejectNewest: Lễ tân từ chối ngay tại cửa ("Quán hết chỗ, quay lại sau 5s")      │
│          thay vì nhét vô hạn đơn vào ngăn kéo làm bếp cháy và khách chờ 3 tiếng!          │
│        - DropOldest  : Bảng điện tử hiển thị giá chứng khoán — bỏ bản tin cũ giữ bản mới. │
│                                                                                           │
│  [3] BĂM NHẤT QUÁN (Consistent Hashing = Sơ Đồ Tủ Gửi Đồ Trên Vòng Đồng Hồ)               │
│      • Băm thường (khách_id % N): Có 4 tủ (0..3), thêm tủ thứ 5 → đổi chỗ gần như 90%     │
│        túi đồ của khách. Hỗn loạn tìm kiếm!                                               │
│      • Băm nhất quán: Đánh dấu các tủ tại nhiều vạch (nút ảo) trên mặt đồng hồ 64-bit.    │
│        Khi 1 tủ bảo trì, CHỈ đồ nằm trong cung của tủ đó sang tủ kế tiếp theo chiều kim   │
│        đồng hồ; gần 75% khách khác không hề hay biết!                                     │
│                                                                                           │
│  [4] CÂN BẰNG TẢI (Load Balancing = Điều Phối Viên Cửa Bếp)                               │
│      • Xoay vòng (Round-Robin): Bếp A → Bếp B → Bếp C (bỏ qua bếp đang hỏng).             │
│      • Trọng số mượt Nginx (SWRR): Bếp trưởng giỏi nhận 3 phần, 2 bếp phụ mỗi người 1     │
│        phần theo nhịp xen kẽ [B, A, B, C, B] — không bao giờ dồn 3 đơn liên tiếp vào B!   │
│      • Hai lựa chọn ngẫu nhiên (P2C): Nhìn nhanh 2 bếp bất kỳ và giao cho bếp ít đơn hơn. │
└───────────────────────────────────────────────────────────────────────────────────────────┘
```

Điều quan trọng nhất mà bức tranh trên phác họa là **thứ tự phòng tuyến và sự phối hợp giữa bốn lớp**. Bạn không đặt lễ tân đếm thẻ gọi món ở tận trong bếp sau khi bếp đã bắc chảo, mà phải đặt lớp giới hạn tần suất ở ngay ngoài cổng để chặn kẻ lạm dụng với chi phí gần như bằng không. Sau khi vượt qua cổng xác thực tốc độ, đơn hàng mới bước vào hàng đợi có giới hạn sức chứa nhằm giữ cho lượng việc chờ luôn nằm trong vùng trễ chấp nhận được. Chỉ những đơn hàng được tiếp nhận hợp lệ mới đi qua bộ định tuyến băm nhất quán để tìm đúng ngăn dữ liệu đệm và đi qua bộ cân bằng tải để hạ cánh xuống máy chủ ứng dụng đang khỏe mạnh nhất. Mở rộng hệ thống không phải là nghệ thuật nói "có" với mọi thứ bằng cách mua thêm RAM vô tận, mà là nghệ thuật **phân tán thông minh** kết hợp với bản lĩnh **biết nói "không" đúng lúc tại biên**.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Mở rộng Dọc vs Ngang, Định luật Khả năng Mở rộng Phổ quát (USL) & Chi phí Bộ nhớ

Khi một dịch vụ đơn lẻ bắt đầu chậm đi dưới tải tăng dần, kỹ sư hệ thống đứng trước hai hướng giải quyết kinh điển: **mở rộng dọc (*Vertical Scaling* — *Scale Up*)** bằng cách nâng cấp máy chủ lên nhiều nhân CPU và RAM hơn, hoặc **mở rộng ngang (*Horizontal Scaling* — *Scale Out*)** bằng cách chạy nhiều bản sao máy chủ song song phía sau lớp điều phối.

| Tiêu chí so sánh | Mở rộng Dọc (*Scale Up*) | Mở rộng Ngang (*Scale Out*) |
|---|---|---|
| **Phương thức** | Mua máy chủ mạnh hơn (nhiều nhân CPU, RAM, NVMe tốc độ cao hơn) | Chạy thêm nhiều máy chủ hoặc container song song trong cụm |
| **Giới hạn tăng trưởng** | Chạm trần vật lý (nhiệt, băng thông bus nhớ) và giá tăng theo hàm mũ ở phân khúc phần cứng đầu bảng | Khả năng mở rộng gần như tuyến tính nếu trạng thái được phân mảnh tốt |
| **Khả năng chịu lỗi** | Một điểm lỗi duy nhất (*Single Point of Failure*): máy hỏng là dịch vụ ngừng hoàn toàn | Miễn nhiễm lỗi nút đơn lẻ khi có kiểm tra sức khỏe và dự phòng |
| **Độ phức tạp kiến trúc** | Rất thấp: giữ nguyên giao tiếp bộ nhớ nội bộ và giao dịch ACID cục bộ | Cao: đòi hỏi cân bằng tải, băm nhất quán, giới hạn tần suất, áp lực ngược và đồng thuận ([Chương 53](./chuong_53.md)) |

Một ngộ nhận phổ biến là cứ nhân đôi số lượng máy chủ $N$ thì thông lượng hệ thống $C(N)$ sẽ tự động tăng gấp đôi. Trong thực tế kỹ nghệ, nhà nghiên cứu Neil Gunther đã khái quát hóa thực nghiệm đó thành **Định luật Khả năng Mở rộng Phổ quát (*Universal Scalability Law — USL*)**:

$$C(N) = \frac{N}{1 + \alpha(N - 1) + \beta N(N - 1)}$$

Phương trình ngắn gọn này giải thích toàn bộ bi kịch của các hệ thống mở rộng kém thiết kế thông qua hai hệ số phạt:

- **Hệ số tranh chấp $\alpha$ (*Contention*)**: Đại diện cho tỷ lệ công việc buộc phải tuần tự hóa vì các máy chủ tranh giành cùng một tài nguyên dùng chung — chẳng hạn khóa bảng trong cơ sở dữ liệu, hàng đợi đơn lẻ hoặc phần việc không thể song song hóa (tương ứng Định luật Amdahl). Khi $\alpha > 0$, thông lượng không bao giờ tiến tới vô hạn mà tiệm cận dần tới trần $1/\alpha$ cho dù bạn thuê bao nhiêu máy chủ đi nữa.
- **Hệ số đồng bộ nhất quán $\beta$ (*Coherency Delay*)**: Đại diện cho chi phí trao đổi thông điệp giữa các nút để giữ trạng thái nhất quán — ví dụ truyền dữ liệu khóa phân tán, vô hiệu hóa bộ đệm chéo nút hoặc đồng thuận Raft qua mạng. Vì số cặp giao tiếp giữa $N$ nút tăng theo bình phương $N(N - 1)$, ngay khi $\beta > 0$, đường cong thông lượng không chỉ đi ngang mà **bắt đầu lao dốc âm (thoái lui)** sau khi vượt quá một ngưỡng máy chủ tối ưu $N_{\max} = \lfloor \sqrt{(1 - \alpha)/\beta} \rfloor$. Nói cách khác, thêm máy chủ lúc này thực sự làm hệ thống *chậm đi*!

Đây chính là lý do bốn mẫu thiết kế của Chương 59 tồn tại song hành:
1. **Băm nhất quán** cắt giảm mạnh $\beta$ bằng cách ghim mỗi khóa dữ liệu về một máy chủ chủ quản cố định (*sharding*), thay vì buộc mọi nút phải đồng bộ toàn bộ khóa với nhau.
2. **Cân bằng tải** triệt tiêu nút cổ chai $\alpha$ tại các nút không trạng thái (*stateless*), đảm bảo không có máy chủ nào phải gánh hàng đợi dài trong khi máy bên cạnh rảnh rỗi.
3. **Giới hạn tần suất và Áp lực ngược** giữ số lượng yêu cầu đang xử lý đồng thời luôn nằm dưới vùng làm việc bão hòa, ngăn không cho tranh chấp khóa tăng vọt dẫn tới sập dây chuyền.

Dưới góc độ ngôn ngữ triển khai, **Rust 2024** mang lại lợi thế đặc thù khi mở rộng ngang nhờ hai đặc tính: thứ nhất, không có bộ thu gom rác (*Garbage Collector — GC*) nên loại bỏ hoàn toàn các khoảng dừng *Stop-the-World* làm vọt độ trễ đuôi ($p99$) ở tầng cân bằng tải hay cổng API; thứ hai, kích thước vùng nhớ tĩnh và Heap của mỗi tiến trình Rust thường gọn nhẹ hơn đáng kể so với dịch vụ chạy trên máy ảo nặng (con số chính xác phụ thuộc ứng dụng và phải đo trực tiếp bằng profiler), cho phép đóng gói nhiều bản sao hơn trên cùng ngân sách phần cứng cụm container.

---

### 2. Cân bằng tải (*Load Balancing*): Smooth Weighted Round-Robin, Least-Connections, Power of Two Choices & Vòng đời `'a` trong Trait

Bộ cân bằng tải (*Load Balancer*) đóng vai trò người điều phối lưu lượng từ lớp ngoài vào danh sách các máy chủ đích (`&[Server]`). Trong crate `ch59`, mọi chiến lược cùng triển khai chung một giao ước `trait BalancingStrategy`, cho phép thay đổi thuật toán điều phối lúc chạy qua `Box<dyn BalancingStrategy>` mà không phải viết lại logic cổng. Tuy nhiên, đằng sau bài toán tưởng chừng đơn giản "chọn một phần tử trong mảng" lại ẩn chứa cả những bẫy thuật toán tinh vi lẫn một bài học kinh điển về hệ thống vòng đời của Rust.

#### So sánh bốn chiến lược trong thực tế

1. **Xoay vòng (*RoundRobin*) bỏ qua máy lỗi, không cấp phát Heap**: Cách cài đặt ngây thơ thường lọc các máy khỏe ra một `Vec<&Server>` mới ở mỗi lần gọi `pick` — gây một lần cấp phát và giải phóng vùng nhớ Heap cho từng yêu cầu mạng đi qua! Trong `code/ch59/src/main.rs`, `RoundRobin` đếm số máy khỏe `healthy_count` tại chỗ, tính chỉ số xoay vòng `target = self.cursor % healthy_count`, tăng con trỏ bằng `wrapping_add(1)` (tránh lỗi tràn số nguyên nếu dịch vụ chạy lâu qua hàng tỷ lượt), rồi dùng `servers.iter().filter(|s| s.healthy).nth(target)` để trả về trực tiếp tham chiếu tới phần tử gốc với **0 byte cấp phát Heap**.
2. **Xoay vòng Trọng số Thô vs Trọng số Mượt của Nginx (*Smooth Weighted Round-Robin — SWRR*)**: Giả sử cụm gồm ba máy `a` (trọng số `1`), `b` (trọng số `3`), `c` (trọng số `1`), tổng trọng số là `5`. Nếu dùng thuật toán trọng số ngây thơ chia khoảng tích lũy (`slot < cumulative`), năm yêu cầu liên tiếp sẽ đổ vào chuỗi `["a", "b", "b", "b", "c"]` — máy `b` hứng trọn `3` cú đánh dồn dập liền nhau, gây đỉnh tải cục bộ (*micro-burst*) trên CPU và hàng đợi TCP của `b`. Để khắc phục, Nginx thiết kế thuật toán **SWRR**: mỗi máy giữ một biến `current_weight` khởi tạo bằng `0`. Ở mỗi lượt `pick`:
   - Bước 1: Cộng trọng số cấu hình `weight` vào `current_weight` của từng máy khỏe, đồng thời cộng dồn `total_weight`.
   - Bước 2: Chọn máy có `current_weight` lớn nhất.
   - Bước 3: Trừ đi `total_weight` từ `current_weight` của riêng máy vừa được chọn.

Hãy theo dõi bảng vết chạy từng bước của SWRR trên bộ `(a:1, b:3, c:1)` (`total = 5`):

| Lượt | `current_weights` sau khi cộng `[a, b, c]` | Máy được chọn (`max`) | `current_weights` sau khi trừ `5` |
|---|---|---|---|
| `1` | `[1, 3, 1]` | **`b`** (`3`) | `[1, -2, 1]` |
| `2` | `[2, 1, 2]` (đồng mức `a` & `c`, chọn đầu) | **`a`** (`2`) | `[-3, 1, 2]` |
| `3` | `[-2, 4, 3]` | **`b`** (`4`) | `[-2, -1, 3]` |
| `4` | `[-1, 2, 4]` | **`c`** (`4`) | `[-1, 2, -1]` |
| `5` | `[0, 5, 0]` | **`b`** (`5`) | `[0, 0, 0]` |

Kết quả thu được là chuỗi `["b", "a", "b", "c", "b"]` — tỷ lệ vẫn giữ chính xác `3/5` cho `b`, `1/5` cho `a`, `1/5` cho `c`, nhưng **không có hai lượt nào của `b` đứng liền nhau**, làm phẳng hoàn toàn biểu đồ tải của máy mạnh! Ngoài ra, nếu mọi máy khỏe đều có trọng số cấu hình bằng `0`, SWRR trong `ch59` lùi có kiểm soát về xoay vòng đều (`fallback_cursor`) thay vì bỏ đói các máy đứng sau.

3. **Ít kết nối nhất (*LeastConnections*) và Cạm bẫy Bầy đàn (*Herd Behavior*)**: Thuật toán `LeastConnections` tìm máy khỏe có `active_connections` nhỏ nhất. Điều này cực kỳ hiệu quả khi thời gian xử lý mỗi yêu cầu chênh lệch lớn (ví dụ một yêu cầu tải tệp nặng `5 s` bên cạnh yêu cầu tra cứu nhẹ `2 ms`). Tuy nhiên, trên cụm lớn gồm hàng trăm máy chủ phía sau nhiều bộ cân bằng tải chạy song song, thông tin `active_connections` cập nhật theo chu kỳ trễ dễ dẫn tới hiệu ứng bầy đàn: mọi bộ cân bằng tải đều thấy `web-17` vừa báo có `0` kết nối nên đồng loạt đẩy hàng nghìn yêu cầu vào đúng `web-17` trước khi số đếm kịp tăng lên!
4. **Lựa chọn Hai Máy chủ Ngẫu nhiên (*Power of Two Choices — P2C*)**: Được Envoy, Linkerd và Nginx Plus sử dụng rộng rãi nhờ kết quả toán học nổi tiếng của Michael Mitzenmacher: thay vì chọn hoàn toàn ngẫu nhiên một máy (khiến tải tối đa trên một nút đạt mức $\Theta(\frac{\ln N}{\ln \ln N})$) hoặc quét toàn bộ $O(N)$ máy rồi dính bầy đàn, P2C bốc ngẫu nhiên đúng **hai** máy chủ khỏe khác nhau trong $O(1)$ rồi chọn máy ít kết nối hơn trong cặp đôi đó. Chỉ một phép so sánh giữa hai ứng viên đã kéo giảm tải tối đa lý thuyết xuống mức siêu thấp $\Theta(\ln \ln N)$ mà lại phân tán ngẫu nhiên giữa nhiều bộ cân bằng tải độc lập. Trong `ch59`, `PowerOfTwoChoices` dùng bộ sinh giả ngẫu nhiên SplitMix64 với hạt giống tất định để bạn kiểm chứng hành vi hoàn toàn tái lập.

#### Vòng đời `'a` trong `trait BalancingStrategy`: Giải phẫu Quy tắc Rút gọn Mượn

Tại sao chữ ký phương thức của `BalancingStrategy` phải viết tường minh tham số vòng đời `'a`:
```rust,ignore
fn pick<'a>(&mut self, servers: &'a [Server]) -> Option<&'a Server>;
```
thay vì viết gọn `fn pick(&mut self, servers: &[Server]) -> Option<&Server>`? Hãy xem sơ đồ quyền truy cập `[R W O]` và liên kết vòng đời của trình kiểm tra mượn (*Borrow Checker*) trong Rust 2024:

```text
TRUY VẾT VÒNG ĐỜI & QUYỀN [R W O] KHI GỌI `balancer.pick(&servers)`
────────────────────────────────────────────────────────────────────────────────────────

[1] NẾU BỎ QUA `'a`: `fn pick(&mut self, servers: &[Server]) -> Option<&Server>`
    Quy tắc rút gọn vòng đời số 3 của Rust: Khi có `&self` hoặc `&mut self`,
    vòng đời đầu ra MẶC ĐỊNH bị trói vào `&mut self` (gọi là `'self`), KHÔNG phải `'servers`!
    ┌──────────────────────┐              ┌──────────────────────┐
    │ &mut self ('self)    │◄─── Gắn sai ─┤ Option<&'self Server>│  (LỖI biên dịch!)
    └──────────────────────┘              └──────────────────────┘
    Thực tế hàm lại trả phần tử lấy từ `&'servers [Server]` → Không sống lâu bằng `'self`
    nếu `'self` dài hơn, VÀ ép `balancer` bị khóa mượn `[R W -]` chừng nào `&Server` còn dùng!

[2] CHỮ KÝ CHUẨN MỰC: `fn pick<'a>(&mut self, servers: &'a [Server]) -> Option<&'a Server>`
    • `&mut self` : [R W -] chỉ tồn tại BÊN TRONG thân hàm `pick` để cập nhật `cursor`/`weights`!
                    Ngay khi `pick` trả về (theo NLL - Chương 08), khóa `&mut balancer` ĐƯỢC NHẢ!
    • `servers`   : [R - -] giữ mượn bất biến suốt vòng đời `'a` gắn với kết quả trả về.
    ┌──────────────────────┐   nhả ngay   ┌──────────────────────┐
    │ &mut balancer        │──────────────► Có thể gọi `pick()`  │  (Linh hoạt!)
    └──────────────────────┘   sau return │ lần kế tiếp ngay!    │
                                          └──────────────────────┘
    ┌──────────────────────┐   khớp `'a`  ┌──────────────────────┐
    │ servers: &'a [Server]│─────────────►│ Option<&'a Server>   │  (An toàn 100%!)
    └──────────────────────┘              └──────────────────────┘
```

Nhờ gắn `'a` vào `servers` chứ không phải `&mut self`, người gọi có thể cầm tham chiếu `let s1 = balancer.pick(&servers)` và **ngay ở dòng tiếp theo** vẫn gọi được `let s2 = balancer.pick(&servers)` để so sánh `s1` với `s2` mà không hề bị trình kiểm tra mượn từ chối vì kẹt mượn `&mut balancer`!

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Hãy tự trả lời ba câu hỏi sau trước khi mở xem phân tích kỹ thuật:

1. Với ba máy chủ khỏe `a` (weight `1`), `b` (weight `3`), `c` (weight `1`), nếu chọn cân bằng tải bằng trọng số thông thường vs *Smooth Weighted Round-Robin (SWRR)*, tổng số lượt mà `b` nhận được sau `500` yêu cầu có khác nhau không, và sự khác biệt thực chất nằm ở chỉ số nào của hệ thống?
2. Giả sử một lập trình viên gọi:
   `let first = rr.pick(&servers); let second = rr.pick(&servers);`
   và sau đó dùng cả `first` lẫn `second`. Vì sao chữ ký `fn pick<'a>(&mut self, servers: &'a [Server]) -> Option<&'a Server>` biên dịch mượt mà, còn chữ ký rút gọn `fn pick(&mut self, servers: &[Server]) -> Option<&Server>` lại vừa thất bại ngay trong phần cài đặt thân hàm, vừa nếu biên dịch được thì cũng khóa chết `rr` không cho gọi lần hai?
3. Trong `RoundRobin::pick`, tại sao nên viết `servers.iter().filter(|s| s.healthy).nth(target)` thay vì gom `let alive: Vec<&Server> = servers.iter().filter(|s| s.healthy).collect();`? Khi nào sự đánh đổi $O(N)$ quét không cấp phát trở nên bất lợi?

- **Phân tích**:
  1. Tổng số lượt trong `500` yêu cầu của cả hai thuật toán là **giống hệt nhau** (`a = 100`, `b = 300`, `c = 100`). Sự khác biệt cốt tử nằm ở **phương sai độ trễ tức thời và áp lực hàng đợi vi mô (*micro-burst*)**: trọng số thông thường dồn `b` liên tiếp `3` lần mỗi chu kỳ (hoặc tệ hơn nếu trọng số là `1:30:1`, máy `b` hứng liên tiếp `30` kết nối trong vài mili-giây khiến hàng đợi nội bộ tràn dù công suất trung bình đủ), còn SWRR luôn giữ khoảng cách giãn đều giữa các lần chọn `b`.
  2. Quy tắc rút gọn vòng đời khi có `&mut self` gắn vòng đời ẩn của `Option<&Server>` vào `&mut self`. Thân hàm trả về phần tử mượn từ lát cắt `servers` (có vòng đời ẩn khác), nên trình biên dịch báo lỗi `lifetime may not live long enough`. Hơn nữa, nếu kết quả từng gắn vào `&mut self`, biến `first` sẽ giữ khóa mượn độc quyền lên `rr` khiến lệnh `rr.pick(&servers)` ở dòng kế tiếp vi phạm quy tắc *Aliasing XOR Mutability* (`E0499`). Đặt `'a` riêng cho `servers` giải phóng hoàn toàn `&mut self` ngay khi hàm `pick` kết thúc.
  3. Dùng chuỗi bộ lặp `filter().nth()` đạt **0 lần cấp phát Heap**, giúp đường nóng (*hot path*) của bộ cân bằng tải chạy cực nhanh khi số máy chủ trong một nhóm nhỏ (vài chục đến vài trăm máy). Nếu cụm có hàng chục nghìn máy chủ, vòng lặp tuyến tính mỗi lần `pick` có thể tốn kém; khi đó giải pháp tối ưu hơn là duy trì danh sách các máy khỏe đã lọc sẵn ở luồng kiểm tra sức khỏe nền (*background health checker*) thay vì lọc lại ở mỗi yêu cầu.
</details>

---

### 3. Băm nhất quán (*Consistent Hashing*), Nút ảo (*Virtual Nodes*), Hiệu ứng Tuyết lở SplitMix64 & Chọn Bản sao Độc lập

Khi hệ thống không còn là các máy tính toán thuần túy không trạng thái mà là **tầng lưu trữ đệm (*Cache*) hoặc phân mảnh cơ sở dữ liệu (*Sharding*)**, bạn không thể định tuyến ngẫu nhiên hay xoay vòng. Mọi yêu cầu đọc và ghi cho cùng một khóa `"user:42"` **phải luôn hạ cánh đúng một máy chủ duy nhất** thì dữ liệu mới khớp nhau.

#### Chứng minh toán học vì sao `hash(key) % N` là thảm họa

Nếu bạn định tuyến bằng công thức chia dư cổ điển `slot = hash(key) % N`, hãy tính tỷ lệ khóa giữ nguyên máy chủ khi tăng cụm từ $N = 10$ lên $N' = 11$ máy. Để một khóa nằm ở cùng chỉ số máy trước và sau khi mở rộng, ta bắt buộc phải có:

$$h \bmod 10 \;=\; h \bmod 11$$

Vì $10$ và $11$ là hai số nguyên tố cùng nhau ($\gcd(10, 11) = 1$), theo Định lý Số dư Trung Hoa, điều kiện trên chỉ xảy ra khi $h \bmod 110 < 10$! Xác suất để một giá trị băm ngẫu nhiên $h$ giữ nguyên máy chủ chỉ là $10 / 110 \approx 9,09\%$. Tức là **gần `91%` toàn bộ bộ đệm lập tức mất hiệu lực trong tích tắc** chỉ vì thao tác thêm một máy chủ mới! Con số này còn tệ hơn với $N = 100 \to 101$: tỷ lệ khóa bị xáo trộn vọt lên **`99%`**!

#### Cơ chế Vòng băm Nhất quán (*Consistent Hash Ring*) và Chỉ mục kép `BTreeMap`

Băm nhất quán (do Karger và cộng sự đề xuất năm 1997, nổi tiếng trong kiến trúc Amazon Dynamo và Apache Cassandra) giải quyết triệt để vấn đề trên bằng cách ánh xạ **cả khóa dữ liệu lẫn tên máy chủ** lên cùng một không gian số nguyên khép kín dạng vòng tròn $[0, 2^{64} - 1]$:

```text
KIẾN TRÚC VÒNG BĂM NHẤT QUÁN & CHỈ MỤC KÉP TRONG `ch59`
────────────────────────────────────────────────────────────────────────────────────────

                  0 (và 2^64 quay vòng về 0)
                  ▲
        [A#1] ────┼──── [C#0]  ◄── khóa k2 ("order:99") rơi vào cung này → đi kim đồng hồ gặp C#0!
       /          │          \
   [B#0]          │          [A#0]
     │            │            │
     │     VÒNG 64-BIT         │   ◄── Nếu BỎ máy chủ "B":
     │     (BTreeMap)          │       Chỉ khóa nằm ngay trước [B#0], [B#1] chuyển sang máy kế tiếp!
     │                         │       Mọi khóa đi tới [A#0], [A#1], [C#0], [C#1] GIỮ NGUYÊN 100%!
   [C#1]                     [B#1]
       \                     /
        ────── [A#2] ───────

CẤU TRÚC DỮ LIỆU CHỐNG VA CHẠM & XÓA NHANH O(V log(MV)):
┌────────────────────────────────────────────────────────┐
│ ring: BTreeMap<u64, String>                            │  Tra cứu: `ring.range(h..).next()`
│   0x11a0... -> "C"                                     │           `.or_else(|| ring.iter().next())`
│   0x4f02... -> "A"                                     │  Độ phức tạp: O(log(M * V))
│   0x8c19... -> "B"                                     │
├────────────────────────────────────────────────────────┤
│ nodes: BTreeMap<String, Vec<u64>>                      │  Khi xóa "B":
│   "A" -> [0x4f02..., 0xd200..., ...]                   │  • `nodes.remove("B")` lấy đúng V tọa độ
│   "B" -> [0x8c19..., ...]   ───────────────────────────┼─► Xóa đúng V khóa khỏi `ring` (không quét cả vòng!)
│   "C" -> [0x11a0..., ...]                              │  • Nếu 2 nút ảo trùng băm `u64`, dò `token + 1`
└────────────────────────────────────────────────────────┘    để không bao giờ ghi đè làm mất nút ảo khác!
```

Tại sao thiết kế `ConsistentHashRing` trong `ch59` phải dùng tới **hai bảng `BTreeMap`** (`ring` và `nodes`) kèm vòng lặp dò va chạm `while self.ring.contains_key(&token)`?

1. **Ngăn ghi đè âm thầm khi va chạm**: Nếu chỉ có một `BTreeMap` và hai nút ảo vô tình rơi trúng một tọa độ `u64`, lệnh `ring.insert(token, name)` sẽ ghi đè tên máy cũ, khiến việc gọi `remove_server` sau này để lại lỗ hổng không khớp số lượng nút ảo.
2. **Xóa máy chủ trong $O(V \log(MV))$**: Thay vì duyệt toàn bộ $M \times V$ phần tử của vòng bằng `ring.retain(...)` khi một máy chủ sập, `nodes.remove(name)` trả về danh sách đúng $V$ tọa độ để rút trực tiếp khỏi `ring`. Với một cụm `500` máy mỗi máy `200` nút ảo (`100.000` điểm), thao tác loại bỏ một máy sập chỉ chạm đúng `200` phần tử thay vì quét cả `100.000` nút.

#### Tại sao FNV-1a Trần Gây Lệch Tải Nặng và Bộ trộn Tuyết lở SplitMix64 Giải quyết Ra sao?

Một bài học xương máu khi cài đặt vòng băm nhất quán từ đầu là **cấu trúc dữ liệu đúng về mặt logic vẫn sụp đổ vì hàm băm trộn bit kém**. Khi tạo $V$ nút ảo cho mỗi máy chủ, chuỗi đầu vào thường có dạng nối đuôi tuần tự rất giống nhau: `"cache-A#0"`, `"cache-A#1"`, `"cache-A#2"`, ... Các chuỗi này chỉ khác nhau đúng **1 đến vài bit ở byte cuối cùng**.

Hàm băm FNV-1a (`h ^= byte; h *= 0x100000001b3`) rất nhanh và gọn, nhưng hằng số nhân `0x100000001b3` có độ thưa bit cao (chỉ vài bit `1`), nên sự khác biệt ở byte cuối **lan truyền rất yếu lên các bit cao** của số `u64`. Hệ quả thực tế: hàng trăm nút ảo `"A#0"`, `"A#1"`, ..., `"A#99"` có các bit trọng số cao gần như giống hệt nhau, nên chúng **đóng cụm vào một đoạn cung hẹp** trên vòng tròn `BTreeMap`, để lại khoảng trống khổng lồ ngay phía sau cho máy chủ kế tiếp hứng trọn lưu lượng!

Để đạt **Hiệu ứng Tuyết lở (*Strict Avalanche Criterion*)** — chỉ cần thay đổi `1` bit ở đầu vào phải làm đảo ngẫu nhiên khoảng `50%` (`~32/64`) số bit ở đầu ra — `ch59` kết hợp FNV-1a với bộ trộn bit cuối **SplitMix64** của Guy Steele và cộng sự:

```rust,ignore
x ^= x >> 30;
x = x.wrapping_mul(0xbf58_476d_1ce4_e5b9);
x ^= x >> 27;
x = x.wrapping_mul(0x94d0_49bb_1331_11eb);
x ^= x >> 31;
```

Các phép dịch phải kết hợp nhân với số lẻ `64` bit mật độ cao (cấu thành song ánh khả nghịch modulo $2^{64}$, nghĩa là **không làm mất bất kỳ bit thông tin nào**) khuếch tán mạnh sự khác biệt từ bit cao xuống bit thấp và trộn đều trên toàn trục $[0, 2^{64}-1]$. Khi kết hợp với $V = 100\text{--}200$ nút ảo mỗi máy, độ lệch chuẩn phân bố khóa giữa các máy co lại tỷ lệ nghịch với $\sqrt{V}$ (ở mức chỉ vài phần trăm), đồng thời tránh được thảm họa nút nóng khi không gian khóa nhỏ.

#### Chọn Bản sao Độc lập (*Replica Distinctness*)

Trong hệ lưu trữ phân tán có hệ số nhân bản $R = 3$ (như Dynamo, Cassandra, ScyllaDB ở [Chương 53](./chuong_53.md)), một khóa không chỉ ghi vào `1` máy mà ghi vào `3` máy kế tiếp nhau theo chiều kim đồng hồ trên vòng. **Sai lầm kinh điển**: nếu chỉ lấy `3` nút ảo đầu tiên đi theo vòng `ring.range(h..).take(3)`, rất dễ gặp tình huống nút ảo kế tiếp là `"node-A#12"` ngay sau `"node-A#04"` — nghĩa là cả hai bản sao dữ liệu đều nằm trên cùng một máy chủ vật lý `node-A`! Khi `node-A` cháy nguồn, hệ thống mất sạch nhiều bản sao cùng lúc. Phương thức `find_replicas(key, count)` trong `ch59` duyệt tuần tự theo vòng kèm một tập lọc `HashSet<&str>` để **bỏ qua mọi nút ảo thuộc cùng một máy vật lý đã chọn**, bảo đảm `count` bản sao thực sự nằm trên `count` máy vật lý độc lập nhau.

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Hãy tự kiểm chứng hiểu biết qua ba tình huống sau:

1. Một cụm có `4` máy chủ `A, B, C, D` dùng vòng băm nhất quán chứa `1.000` khóa. Khi thêm máy thứ `5` là `E`, theo lý thuyết có bao nhiêu khóa bị chuyển chỗ, và liệu một khóa vốn đang nằm ở `A` có thể bị chuyển sang `C` hay không?
2. Tại sao chỉ cần tăng số nút ảo từ `1` lên `150` mà không đổi hàm băm FNV-1a trần lại **không** khắc phục được triệt để tình trạng lệch tải giữa các máy, và đôi khi còn làm một cụm nút ảo dồn cục nặng hơn?
3. Nếu một cụm có `3` máy vật lý (`N = 3`), mỗi máy có `100` nút ảo (`300` điểm trên vòng), nhưng cấu hình nhân bản đặt `replication_factor = 5`, điều gì sẽ xảy ra nếu thuật toán chọn bản sao không kiểm tra trùng lặp máy vật lý và không giới hạn trần theo `server_count()`?

- **Phân tích**:
  1. Khi thêm nút thứ `5` vào cụm `4` máy, trung bình chỉ khoảng $1/5 = 20\%$ (`~200`) khóa bị di chuyển. Đặc biệt quan trọng: **tuyệt đối `0` khóa nhảy từ `A` sang `C`** (hoặc giữa bất kỳ hai máy cũ nào với nhau). Mọi khóa bị di chuyển **bắt buộc phải chuyển vào máy mới `E`**, vì việc chèn điểm mới trên vòng tròn chỉ cắt bớt một phần cung phía trước nó mà không hề làm thay đổi vị trí tương đối giữa các điểm cũ. (Đây chính là bất biến được kiểm chứng trong bài kiểm thử `consistent_hash_minimizes_remapping_on_node_addition` của `ch59`.)
  2. Vì các chuỗi tên nút ảo được sinh theo mẫu tuần tự (`"A#0"`, `"A#1"`, ..., `"A#149"`). Với hàm băm thiếu tính chất tuyết lở như FNV-1a thô, phần lớn các nút ảo của `A` vẫn tập trung quanh vài khoảng bit cao tương đồng nhau, tạo thành một "cụm dày đặc" của riêng `A` thay vì xen kẽ ngẫu nhiên đều đặn với nút ảo của `B, C, D`. Chỉ khi kết hợp **nút ảo** cùng **bộ trộn bit tuyết lở** (SplitMix64, MurmurHash3, xxHash hoặc SipHash), các nút ảo của từng máy mới rải xen kẽ đồng đều trên toàn vòng tròn.
  3. Nếu không lọc trùng máy vật lý, `find_replicas` sẽ trả về tới `3`–`5` nút ảo nhưng thực chất có thể nằm dồn trên chỉ `1` hoặc `2` máy vật lý giống nhau — phá vỡ hoàn toàn khả năng chịu lỗi (giả sử đặt quorum ghi $W = 3$, một máy chết làm hỏng luôn 2 trong 3 lá phiếu!). Do đó, hàm chuẩn phải bỏ qua các nút ảo có tên máy đã gặp và chặn số lượng trả về tối đa bằng `count.min(self.server_count())`.
</details>

---

### 4. Giới hạn Tần suất (*Rate Limiting*): Bẫy Cửa sổ Cố định, Token Bucket Vi lượng `u128`, Sliding Window Log & Đồng hồ Tất định

Giới hạn tần suất (*Rate Limiting*) là hàng rào bảo vệ hệ thống khỏi lưu lượng lạm dụng, lỗi vòng lặp vô hạn từ phía khách hàng, vét cạn dữ liệu (*scraping*) và bảo đảm sự công bằng tài nguyên giữa nhiều khách thuê (*multi-tenant fairness*). Trong hệ thống thực tế, có hai thuật toán nền tảng đối lập nhau về độ chặt và chi phí bộ nhớ: **Xô Token (*Token Bucket*)** và **Nhật ký Cửa sổ Trượt (*Sliding Window Log*)**.

#### Tại sao Cửa sổ Cố định (*Fixed Window Counter*) Dễ Bị Khai thác?

Cách viết đơn giản nhất là đếm số yêu cầu trong từng giây đồng hồ `epoch_sec = now_ms / 1000`. Nếu giới hạn là `100` req/giây, người gọi chỉ cần canh gửi `100` yêu cầu ở mốc `990 ms` (thuộc cửa sổ `[0..1000)`) rồi gửi tiếp `100` yêu cầu ngay ở mốc `1010 ms` (thuộc cửa sổ `[1000..2000)`). Dù mỗi cửa sổ đều tuân thủ `<= 100`, máy chủ phải hứng chịu tới **`200` yêu cầu trong vỏn vẹn `20 ms`** — đúng gấp đôi hạn mức thiết kế!

#### Thuật toán Token Bucket với Số nguyên Vi lượng (`u128`) & Chống Nhảy lùi Đồng hồ

**Token Bucket** hình dung mỗi khách hàng sở hữu một chiếc xô có dung tích tối đa `capacity` (cho phép bùng nổ ngắn) và tốc độ bơm đều đặn `refill_per_sec` token mỗi giây. Mỗi yêu cầu tiêu thụ `1` (hoặc `cost`) token; nếu xô cạn, yêu cầu bị từ chối kèm gợi ý thời gian chờ `retry_after_ms` (đưa vào tiêu đề HTTP `Retry-After`).

Vì sao phiên bản nâng cấp trong `ch59` loại bỏ `f64` để chuyển sang **số nguyên vi lượng `u128`** (`1 token = 1_000_000 micro-tokens`)?

1. **Triệt tiêu sai số dấu chấm động & bẫy `NaN`**: Với `f64`, phép cộng dồn lặp đi lặp lại `elapsed_secs * refill_rate` tích tụ sai số làm tròn (ví dụ `0.9999999999999999 < 1.0` khiến yêu cầu bị từ chối oan dù vừa chờ đủ `1.0 s`!). Nghiêm trọng hơn, nếu một đầu vào tính toán sinh ra `f64::NAN`, mọi phép so sánh `self.tokens >= 1.0` đều trả về `false` vĩnh viễn và khóa chết tài khoản người dùng. Dùng `u128` cố định điểm (`1 token/s = 1_000 micro-tokens/ms`) biến mọi phép nạp và tính `retry_after_ms` (`deficit.div_ceil(rate_per_ms)`) thành phép tính nguyên xác định tuyệt đối ở mọi CPU.
2. **Miễn nhiễm khi đồng hồ hệ thống nhảy lùi (*NTP Clock Skew*)**: Trong môi trường máy chủ thật, đồng bộ thời gian NTP đôi khi kéo đồng hồ hệ thống (`SystemTime`) lùi lại vài chục mili-giây. Nếu tính `elapsed = now - last_refill` không kiểm tra, phép trừ trên `u64` sẽ **hoảng loạn (*panic*) do tràn dưới** trong chế độ Debug hoặc quay vòng thành $2^{64}-1$ (nạp đầy tràn xô ngay lập tức!) trong chế độ Release; còn với số có dấu, `elapsed < 0` làm *rút ngược* token đang có của khách! Trong `TokenBucket::refill`, điều kiện `if now_ms <= self.last_refill_ms { return; }` giữ nguyên trạng thái xô và không bao giờ lùi mốc `last_refill_ms`.

#### Thuật toán Sliding Window Log (`VecDeque<u64>`) vs Token Bucket

Khi bài toán yêu cầu giới hạn **cứng tuyệt đối** — chẳng hạn API thanh toán không bao giờ được phép vượt quá `5` giao dịch trong **bất kỳ** khoảng `60` giây liên tiếp nào (không cho phép bùng nổ đầu kỳ rồi dồn tiếp ngay sau đó) — ta sử dụng **Sliding Window Log**:

| Đặc tính | `TokenBucket` (`u128` cố định điểm) | `SlidingWindowLog` (`VecDeque<u64>`) |
|---|---|---|
| **Bộ nhớ trên mỗi khóa/khách** | **$O(1)$ cố định** (chỉ `3` số nguyên `~40` byte) | **$O(K)$** với $K$ là giới hạn tối đa (`limit` dấu thời gian `u64`) |
| **Độ phức tạp mỗi yêu cầu** | $O(1)$ tuyệt đối | $O(1)$ khấu hao (mỗi dấu thời gian đẩy vào `1` lần và rút ra đúng `1` lần) |
| **Chặn bùng phát ranh giới** | Cho phép bùng nổ tới `capacity`, rồi siết về `refill_per_sec` | Chặn tuyệt đối mọi bùng phát vượt `limit` trên mọi lát cắt thời gian `window_ms` |
| **Phạm vi ứng dụng** | Giới hạn lưu lượng API công cộng, băng thông mạng, làm mượt tải | Quy tắc bảo mật chống vét cạn mật khẩu, giới hạn OTP, giao dịch tài chính nhạy cảm |

Chú ý một chi tiết tránh lỗi `underflow` kinh điển trong `SlidingWindowLog::evict_expired`: thay vì kiểm tra `oldest <= now_ms - window_ms` (sẽ nổ `panic` hoặc quay vòng khi `now_ms < window_ms`, ví dụ lúc kiểm thử bắt đầu từ mốc `t = 0`), hãy viết dạng cộng bão hòa `oldest.saturating_add(self.window_ms) <= now_ms`.

#### Kiểm thử Tất định Không Ngủ Bằng `trait Clock` và `FakeClock`

Như đã cam kết ở [Chương 55](./chuong_55.md), một hệ thống giới hạn tần suất **tuyệt đối không được gọi `std::thread::sleep`** trong kiểm thử đơn vị (vì vừa chậm vừa phụ thuộc bộ lập lịch hệ điều hành dẫn đến *flaky test*). Crate `ch59` tách thời gian thành giao ước `pub trait Clock { fn now_ms(&self) -> u64; }` cùng `FakeClock` dùng `AtomicU64` (`Sync` tự nhiên, không cần `Mutex`). Nhờ đó, bộ kiểm thử có thể tua thời gian tiến `10.000` giây hay giả lập cú nhảy lùi đồng hồ NTP chỉ trong vài nano-giây với độ lặp lại `100%` trên mọi hệ điều hành.

---

### 5. Áp lực Ngược (*Back-Pressure*), Định luật Little ($L = \lambda \cdot W$), Chính sách Xả tải & Cổng `ScalingGateway`

Tại sao ngay cả khi đã có cân bằng tải và giới hạn tần suất từng khách hàng, một cụm máy chủ vẫn có thể sập hàng loạt? Câu trả lời nằm ở trường hợp **tổng lưu lượng hợp lệ từ hàng nghìn khách hàng bình thường** cùng lúc tăng vượt quá công suất xử lý thực tế của tầng cơ sở dữ liệu phía sau, hoặc dịch vụ phụ thuộc bất ngờ bị chậm.

Theo **Định luật Little**, trong một hệ thống ổn định:

$$L = \lambda \cdot W$$

trong đó $L$ là số lượng yêu cầu đang nằm đồng thời trong hệ thống (cả đang chờ trong hàng đợi lẫn đang được xử lý), $\lambda$ là tốc độ đến trung bình (yêu cầu/giây), và $W$ là thời gian lưu trú trung bình của mỗi yêu cầu. Nếu hệ thống có `4` luồng xử lý và mỗi tác vụ tốn `10 ms`, công suất tối đa bền vững là $\mu = 4 \times \frac{1000}{10} = 400$ yêu cầu/giây (`max_sustainable_rps`). Ngay khi $\lambda > \mu$ dù chỉ trong thời gian ngắn:

- Nếu hàng đợi **không có giới hạn** (`VecDeque` tự nới vô hạn hoặc `mpsc::channel` không chặn), $L$ phình to tuyến tính theo thời gian: sau `60` giây dư thừa `1.000` RPS, hàng đợi chứa `60.000` yêu cầu ngốn hàng gigabyte RAM. Thời gian chờ $W$ của mỗi yêu cầu tăng lên hàng chục giây; người dùng không kiên nhẫn bấm tải lại, máy khách tự động kích hoạt cơ chế *retry* nhân đôi $\lambda$, tạo ra xoắn ốc tử thần và sập tiến trình.
- Ngược lại, **Áp lực ngược (*Back-Pressure*)** đặt một giới hạn cứng `capacity` cho hàng đợi (`BoundedQueue<T>`). Khi hàng đợi chạm trần, hệ thống **từ chối rõ ràng và tức thì** tại ranh giới ngoài thay vì ôm việc vào rồi chết chung:

```text
LUỒNG THỰC THI & CHUYỂN TRẠNG THÁI QUA 4 CỬA CỦA `ScalingGateway`
────────────────────────────────────────────────────────────────────────────────────────

  Yêu cầu (client, key, t)
         │
         ▼
  ┌─────────────────────────┐   Token == 0    ┌──────────────────────────────────┐
  │ CỬA 1: TokenBucket      ├────────────────►│ RateLimited { retry_after_ms }   │ (HTTP 429)
  │ (Riêng từng client_id)  │                 └──────────────────────────────────┘
  └──────┬──────────────────┘
         │ Allowed (Tiêu 1 token)
         ▼
  ┌─────────────────────────┐   len >= cap    ┌──────────────────────────────────┐
  │ CỬA 2: BoundedQueue     ├────────────────►│ • RejectNewest: LoadShed (503)   │ (Áp lực ngược!)
  │ (VecDeque giới hạn cap) │                 │ • DropOldest  : Đẩy bỏ mục cũ    │
  └──────┬──────────────────┘                 └──────────────────────────────────┘
         │ Accepted (Vào hàng đợi FIFO)
         ▼
  ┌──────────────────────────────────────────────────────────┐
  │ CỬA 3 & 4: Tầng Điều phối (`dispatch_batch`)             │
  │  1. Rút `QueuedRequest` khỏi `BoundedQueue::recv()`      │
  │  2. `cache_ring.find_server(&cache_key)` ──► Cache Shard │
  │  3. `balancer.pick(&backends)`          ──► Backend Node │
  │     (Nếu tất cả backend đều chết ──► Err(EmptyCluster))  │
  └──────────────────────────────────────────────────────────┘
```

Sơ đồ trên minh họa hai quyết định thiết kế sống còn trong `BoundedQueue` và `ScalingGateway`:

1. **Phân biệt hai chính sách xả tải (`OverflowPolicy`)**:
   - `RejectNewest` (*Tail Drop*): Dùng cho các tác vụ giao dịch, đơn hàng, API đồng bộ. Khi hàng đầy, từ chối ngay yêu cầu mới đến bằng `SendResult::Rejected` (`AdmissionOutcome::LoadShed`, tương đương HTTP `503 Service Unavailable`) — buộc nguồn gọi phía trên kích hoạt giảm tốc (*exponential backoff*) hoặc chuyển hướng sang cụm dự phòng.
   - `DropOldest` (*Head Drop*): Dùng cho dòng đo đạc cảm biến, khung hình video thời gian thực hay bảng giá thị trường. Với dữ liệu mang tính thời sự cao, thông điệp cũ nằm chờ trong hàng đợi đã trở nên vô giá trị; do đó, khi đầy ta loại bỏ phần tử cũ nhất ở đầu `VecDeque::pop_front()` để nhường chỗ cho bản tin tươi mới nhất ở cuối.
2. **Thứ tự các lớp bảo vệ (*Defense-in-Depth Ordering*)**: Tại sao trong `ScalingGateway::admit`, ta kiểm tra `TokenBucket` **trước** khi đẩy vào `BoundedQueue`? Nếu đảo ngược thứ tự (đẩy vào hàng đợi chung trước rồi mới giới hạn tần suất từng khách), một kẻ gọi lạm dụng duy nhất có thể làm đầy kín 100% `BoundedQueue`, khiến toàn bộ khách hàng vô tội khác cũng bị xả tải `LoadShed` oan! Nhờ chặn `TokenBucket` ở Cửa 1 trước, kẻ tấn công chỉ tự ăn cạn xô token của chính mình và không thể đầu độc dung lượng hàng đợi chung của hệ thống. (Cũng lưu ý: trong thực tế ở tầng bất đồng bộ Tokio/Tower như [Chương 51](./chuong_51.md), áp lực ngược còn thể hiện qua giao thức `poll_ready()` — lớp ngoài phải đợi lớp trong báo còn chỗ trước khi đọc gói tin tiếp theo từ socket TCP, lan truyền tín hiệu tắc nghẽn tận xuống cửa sổ nhận `TCP Receive Window` của [Chương 65](./chuong_65.md).)

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Hãy suy luận kỹ ba tình huống vận hành thực tế sau:

1. Một dịch vụ xử lý thanh toán có `10` worker song song, mỗi giao dịch gọi ngân hàng mất trung bình `50 ms`. Theo định luật Little, dịch vụ này chịu được tối đa bao nhiêu RPS bền vững? Nếu hàng đợi đầu vào đặt sức chứa `200` yêu cầu và lượng truy cập tăng vọt lên `400` RPS trong `10` giây, điều gì xảy ra nếu ta đặt hàng đợi `100.000` chỗ so với đặt `200` chỗ + `RejectNewest`?
2. Tại sao một dịch vụ đang rơi vào tình trạng hàng đợi đầy thường chọn từ chối các yêu cầu vượt quá thời hạn chờ (*timeout*) ở đầu hàng đợi hoặc trả `503` ngay ở cổng, thay vì cố gắng xử lý hết toàn bộ hàng đợi cũ theo thứ tự FIFO?
3. Trong `ScalingGateway`, nếu thay thế `HashMap<String, TokenBucket>` trên một máy chủ thực chạy nhiều tháng có hàng triệu `client_id` ghé qua một lần rồi biến mất, nguy cơ tiềm ẩn nào sẽ xuất hiện và làm sao hóa giải?

- **Phân tích**:
  1. Công suất bền vững là $\mu = 10 \times \frac{1000}{50} = 200$ RPS. Ở `400` RPS, mỗi giây hệ thống dư ra `200` yêu cầu không xử lý kịp. Với hàng đợi `100.000` chỗ, chỉ sau `10` giây ta đã tích trữ `2.000` việc, độ trễ chờ lên tới $2000 / 200 = 10$ giây — vượt xa ngưỡng *timeout* `2`–`3` giây của trình duyệt/app; worker tốn tài nguyên xử lý những giao dịch mà khách hàng đã bỏ đi từ lâu! Ngược lại, hàng đợi `200` chỗ (tương ứng độ trễ chờ tối đa `1` giây) cộng `RejectNewest` giữ độ trễ cho `200` RPS thành công luôn dưới `1,05 s` và xả phần dư ngay ở cổng, bảo vệ hệ thống không bị sập.
  2. Hiện tượng này gọi là **lãng phí công việc trên yêu cầu đã hết hạn (*Goodput Collapse*)**: xử lý một yêu cầu đã quá thời hạn chờ của khách vừa không mang lại giá trị (vì kết nối phía khách đã đóng), vừa cướp mất CPU của yêu cầu mới đến vẫn còn kịp phục vụ. Các hệ thống độ trễ thấp thậm chí dùng hàng đợi **LIFO** khi quá tải (ưu tiên xử lý yêu cầu mới nhất vừa vào, loại bỏ yêu cầu cũ bị quá hạn theo thuật toán CoDel).
  3. Bảng `client_buckets: HashMap<String, TokenBucket>` sẽ tăng kích thước không giới hạn theo số lượng IP/client vãng lai — một dạng rò rỉ bộ nhớ chậm dẫn tới OOM! Trong sản xuất, bảng giới hạn tần suất theo khóa phải dùng bộ đệm **LRU có trần kích thước** (tương tự cơ chế Buffer Pool của [Chương 32](./chuong_32.md)), hoặc gắn thời gian sống **TTL** định kỳ dọn dẹp các xô đã nạp đầy và không có hoạt động trong vài phút qua.
</details>

---

### 6. Kiến trúc Hạ tầng Rìa (DNS, CDN, Reverse Proxy) & Bản đồ Toàn cảnh Mẫu Mở rộng

Trong kiến trúc thực tế, bốn mẫu bạn vừa cài đặt không đứng cô lập trong tiến trình Rust mà xếp thành nhiều tầng phòng thủ từ rìa mạng (*Edge*) tiến sâu vào lõi lưu trữ:

- **DNS (*Domain Name System*)**: Ở lớp ngoài cùng, bản ghi DNS có thể trả về danh sách nhiều địa chỉ IP cho cùng một tên miền (*DNS Round-Robin*) hoặc định tuyến theo vị trí địa lý (*GeoDNS / Anycast*). Tuy nhiên, vì trình duyệt và ISP lưu đệm (*cache*) bản ghi DNS theo TTL (hàng chục giây tới vài phút), DNS **không thể** đóng vai trò cân bằng tải nhạy bén khi một máy chủ vừa sập tức thì.
- **CDN (*Content Delivery Network*)**: Hoạt động như một mạng lưới **cache-aside phân tán theo địa lý** ([Chương 52](./chuong_52.md)), hấp thụ phần lớn lưu lượng đọc nội dung tĩnh (ảnh, JS, CSS, video) và kết thúc kết nối TLS ở ngay gần người dùng trước khi lưu lượng kịp chạm vào trung tâm dữ liệu gốc.
- **Reverse Proxy (*Nginx, Envoy, HAProxy, Caddy*)**: Đứng ở cửa ngõ cụm máy chủ, gánh toàn bộ tầng cân bằng tải (`RoundRobin`, `SWRR`, `LeastConnections`, `P2C`), kiểm tra sức khỏe chủ động, giới hạn tần suất theo IP, và đặt giới hạn kết nối đồng thời để bảo vệ các dịch vụ ứng dụng phía sau (có thể tự xây bằng `tokio` + `hyper` + `tower` như ở [Chương 61](./chuong_61.md)).

> **Nguyên tắc thiết kế rìa mạng**: Đẩy việc lọc lưu lượng bẩn, kết thúc TLS, phân phát tệp tĩnh và xả tải ra lớp ngoài cùng càng sớm càng tốt. Khi mỗi yêu cầu không hợp lệ bị từ chối ở CDN hay Reverse Proxy chỉ tốn vài micro-giây, tầng ứng dụng Rust tập trung hoàn toàn vào nghiệp vụ lõi sạch sẽ (*Lõi Thuần túy — Vỏ Mệnh lệnh* như [Chương 20](./chuong_20.md)).

Bản đồ liên kết toàn bộ các mẫu thiết kế mở rộng trong giáo trình:

| Nhóm mẫu thiết kế hệ thống | Chương tương ứng | Vai trò trong kiến trúc tổng thể |
|---|---|---|
| Kiến trúc Monolith/Microservices & Circuit Breaker | [Chương 48](./chuong_48.md) | Phân rã dịch vụ và ngắt mạch khi phụ thuộc sập |
| Async Runtime, Event Loop & `epoll` | [Chương 49](./chuong_49.md) | Ghép kênh hàng chục nghìn kết nối trên ít luồng OS |
| Mô hình Actor & Kênh `mpsc` / `sync_channel` | [Chương 50](./chuong_50.md) | Cô lập trạng thái và truyền thông điệp có giới hạn |
| Giao thức REST, gRPC & Middleware `poll_ready` | [Chương 51](./chuong_51.md) | Giao tiếp liên dịch vụ thông lượng cao và áp lực ngược |
| Bộ đệm Redis & Hàng đợi Thông điệp | [Chương 52](./chuong_52.md) | Giảm tải đọc cơ sở dữ liệu và làm phẳng đỉnh tải ghi |
| Định lý CAP/PACELC & Đồng thuận Raft | [Chương 53](./chuong_53.md) | Giữ tính nhất quán dữ liệu qua phân vùng mạng |
| Máy trạng thái & Nhật ký Bền vững WAL | [Chương 54](./chuong_54.md) | Đảm bảo lũy đẳng và phục hồi sau sự cố nút |
| **Cân bằng tải, Băm nhất quán, Rate Limit & Back-Pressure** | **Chương 59 (hiện tại)** | **Điều phối ngang, phân mảnh ít xáo trộn, bảo vệ biên và xả tải** |
| Phát triển Backend Web với Axum & Tower | [Chương 61](./chuong_61.md) | Triển khai lớp middleware HTTP thực chiến trong hệ sinh thái |

---

### 7. Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

Khi triển khai bốn mẫu thiết kế mở rộng này qua ba hệ sinh thái ngôn ngữ khác nhau, hệ thống kiểu tĩnh và mô hình sở hữu của Rust 2024 triệt tiêu nhiều nhóm lỗi âm thầm thường chỉ phát lộ vào giờ cao điểm:

| Khía cạnh kỹ thuật | `C / C++` | `Python / JavaScript / Go` | `Rust 2024` (`ch59`) |
|---|---|---|---|
| **Mượn Máy chủ trong Cân bằng tải** | Trả về con trỏ thô `Server*`; dễ thành *dangling pointer* nếu mảng `vector<Server>` bị thay đổi kích thước khi kiểm tra sức khỏe. | Tham chiếu quản lý qua GC; khó khóa việc một luồng khác sửa danh sách máy chủ giữa lúc chọn, hoặc sao chép bản đồ lặp đi lặp lại. | **`fn pick<'a>(&mut self, servers: &'a [Server]) -> Option<&'a Server>`**: gắn chặt tham chiếu trả về với vòng đời `'a` của lát cắt đầu vào, không cho phép thay đổi `servers` khi còn tham chiếu. |
| **Xóa Nút & Va chạm trên Vòng băm** | Tự quản lý `std::map` + mảng con trỏ nút ảo; xóa sót dẫn tới rò rỉ hoặc truy cập vùng nhớ đã `free`. | Dùng `dict` / `slice` sắp xếp lại qua `sort.Search` (Go) hoặc `bisect` (Python); thao tác xóa nút thường phải quét lại toàn bộ vòng $O(M \cdot V)$. | **Chỉ mục kép `ring: BTreeMap<u64, String>` + `nodes: BTreeMap<String, Vec<u64>>`**: xóa nút chính xác trong $O(V \log(MV))$ và dò va chạm bảo đảm $0$ nút mồ côi. |
| **Số học Token Bucket & Nhảy lùi Đồng hồ** | Dùng `double` hoặc `int64_t` tự trừ; `now - last` với số không dấu dễ bị tràn dưới khi đồng hồ hệ thống nhảy lùi qua NTP. | Python/JS ép `float` dễ tích tụ sai số làm tròn; Go dùng `time.Time` (có thành phần đơn điệu nội bộ) nhưng dễ sai nếu truyền dấu thời gian Unix giây thủ công. | **Số nguyên vi lượng `u128` (`1_000_000` micro/token) + `saturating_sub`**: $0$ trôi dấu chấm động, $0$ bẫy `NaN`, miễn nhiễm nhảy lùi đồng hồ và tính `retry_after_ms` chính xác. |
| **Hàng đợi Back-Pressure & Tràn Dữ liệu** | Tự viết vòng tròn bộ đệm; quên kiểm tra đầy dẫn đến tràn bộ đệm ghi đè Heap (*Buffer Overflow*). | Hàng đợi mặc định của `asyncio.Queue()` / `list` nếu quên truyền `maxsize` sẽ trở thành vô hạn, gây phình RAM dẫn tới OOM kill. | **`BoundedQueue<T>` bắt buộc truyền `capacity > 0` ngay khi tạo** (trả `Result`), tách rõ chính sách `RejectNewest` vs `DropOldest` qua `enum OverflowPolicy`. |
| **Kiểm thử Thời gian Tất định** | Thường phụ thuộc biến toàn cục hoặc `usleep()`, làm bộ test chậm và hay lỗi ngẫu nhiên trên CI quá tải. | Python hay dùng `monkeypatch` thay hàm `time.time()` toàn cục; khó chạy nhiều test song song độc lập. | **`trait Clock` + `FakeClock` (`AtomicU64`)**: `Sync` không khóa, tiêm phụ thuộc tĩnh hoặc động sạch sẽ, kiểm thử hàng nghìn giây chỉ trong tích tắc. |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Dùng phép chia dư `hash(key) % servers.len()` để phân mảnh bộ đệm**:
   - ❌ **Đối mẫu**: Dùng `% N` khiến thao tác thêm hoặc bớt chỉ `1` máy chủ làm xáo trộn gần như toàn bộ dữ liệu bộ đệm, gây bão truy vấn vào cơ sở dữ liệu nền.
   - ✅ **Chuẩn mực**: Dùng `ConsistentHashRing` với $100\text{--}200$ nút ảo kết hợp bộ trộn tuyết lở SplitMix64 (`hash_key`), giữ tỷ lệ di chuyển khóa tiệm cận tối ưu $1/N$.
2. **Dùng hàm băm nhanh chưa trộn bit (FNV-1a trần) cho các nút ảo tuần tự**:
   - ❌ **Đối mẫu**: Băm trực tiếp `"node#0"`, `"node#1"` bằng FNV-1a thô khiến các nút ảo cụm lại thành mảng dày trên một góc vòng băm, gây lệch tải nghiêm trọng giữa các máy chủ vật lý.
   - ✅ **Chuẩn mực**: Gắn thêm bộ trộn bit cuối SplitMix64 (hoặc dùng hàm băm đạt chuẩn tuyết lở) và đo phân bố khóa qua bài kiểm thử đơn vị tự động.
3. **Cài đặt cân bằng tải trọng số kiểu dồn khối và cấp phát `Vec` mới ở mỗi lần `pick`**:
   - ❌ **Đối mẫu**: Sinh `Vec<&Server>` mới trên Heap cho mỗi yêu cầu mạng để lọc máy khỏe, và phát lượt liên tiếp cho máy nặng (`a, b, b, b, c`) gây nghẽn vi mô.
   - ✅ **Chuẩn mực**: Duyệt không cấp phát `servers.iter().filter(|s| s.healthy).nth(...)` hoặc áp dụng thuật toán *Smooth Weighted Round-Robin* kiểu Nginx (`b, a, b, c, b`).
4. **Dùng dấu chấm động `f64` và đồng hồ hệ thống trực tiếp trong `TokenBucket` / `SlidingWindow`**:
   - ❌ **Đối mẫu**: Gọi `Instant::now()` cứng bên trong logic thuật toán (không thể kiểm thử tất định không cần `sleep`), dùng `f64` tích tụ sai số, và trừ thẳng `now - window` gây tràn dưới khi `now < window`.
   - ✅ **Chuẩn mực**: Đưa mốc thời gian hoặc `trait Clock` làm đầu vào, tính token bằng số nguyên vi lượng `u128`, bảo vệ phép trừ bằng `saturating_sub` hoặc dạng cộng `oldest + window <= now`.
5. **Dùng hàng đợi vô hạn hoặc âm thầm làm chậm mọi yêu cầu khi quá tải**:
   - ❌ **Đối mẫu**: Đẩy mọi yêu cầu vào `VecDeque` không trần sức chứa khiến RAM cạn kiệt và độ trễ kéo dài hàng chục giây làm sập cả cụm.
   - ✅ **Chuẩn mực**: Thực thi áp lực ngược bằng `BoundedQueue` có sức chứa tính từ Định luật Little ($L = \lambda \cdot W$), kết hợp `TokenBucket` ở cổng ngoài trước khi đưa việc vào hàng đợi.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Năm thí nghiệm độc lập dưới đây cô lập từng cơ chế cốt lõi của Chương 59 thành những chương trình Rust 2024 tự chạy được. Bạn có thể biên dịch và chạy thẳng từng khối bằng `rustc --edition 2024` để quan sát trực tiếp hành vi của thuật toán trước khi mở toàn bộ dự án `code/ch59/src/main.rs`.

### Thí nghiệm 1: Trọng số Thô vs *Smooth Weighted Round-Robin* (Nginx) và P2C

Thí nghiệm này minh họa sự khác biệt giữa cách chia trọng số dồn cục (`a, b, b, b, c`) với thuật toán *Smooth Weighted Round-Robin* (`b, a, b, c, b`), đồng thời kiểm chứng chiến lược lựa chọn hai ứng viên ngẫu nhiên `P2C` luôn chọn máy nhẹ tải hơn trong hai ứng viên và bỏ qua máy đã đánh dấu chết.

```rust
use std::collections::HashMap;

#[derive(Debug, Clone)]
struct Backend {
    name: &'static str,
    weight: i64,
    active_conns: u32,
    healthy: bool,
}

fn naive_weighted(servers: &[Backend], steps: usize) -> Vec<&'static str> {
    let alive: Vec<&Backend> = servers.iter().filter(|s| s.healthy).collect();
    let total: i64 = alive.iter().map(|s| s.weight).sum();
    let mut out = Vec::with_capacity(steps);
    for i in 0..steps {
        let slot = (i as i64) % total;
        let mut acc = 0;
        for s in &alive {
            acc += s.weight;
            if slot < acc {
                out.push(s.name);
                break;
            }
        }
    }
    out
}

fn smooth_weighted(servers: &[Backend], steps: usize) -> Vec<&'static str> {
    let mut cw: HashMap<&'static str, i64> = HashMap::new();
    let mut out = Vec::with_capacity(steps);
    for _ in 0..steps {
        let mut total = 0;
        let mut best_name = "";
        let mut best_score = i64::MIN;
        for s in servers.iter().filter(|s| s.healthy) {
            total += s.weight;
            let entry = cw.entry(s.name).or_insert(0);
            *entry += s.weight;
            if *entry > best_score {
                best_score = *entry;
                best_name = s.name;
            }
        }
        if let Some(entry) = cw.get_mut(best_name) {
            *entry -= total;
        }
        out.push(best_name);
    }
    out
}

fn p2c_pick(servers: &[Backend], seed: &mut u64) -> Option<&'static str> {
    let alive: Vec<&Backend> = servers.iter().filter(|s| s.healthy).collect();
    if alive.len() < 2 {
        return alive.first().map(|s| s.name);
    }
    let mut next = || {
        *seed = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut x = *seed;
        x ^= x >> 30;
        x = x.wrapping_mul(0xbf58_476d_1ce4_e5b9);
        x ^= x >> 27;
        x = x.wrapping_mul(0x94d0_49bb_1331_11eb);
        x ^ (x >> 31)
    };
    let a = (next() as usize) % alive.len();
    let mut b = (next() as usize) % (alive.len() - 1);
    if b >= a {
        b += 1;
    }
    Some(if alive[a].active_conns <= alive[b].active_conns {
        alive[a].name
    } else {
        alive[b].name
    })
}

fn main() {
    let cluster = vec![
        Backend { name: "web-A", weight: 1, active_conns: 12, healthy: true },
        Backend { name: "web-B", weight: 3, active_conns: 2, healthy: true },
        Backend { name: "web-C", weight: 1, active_conns: 9, healthy: true },
        Backend { name: "web-Dead", weight: 5, active_conns: 0, healthy: false },
    ];
    let naive = naive_weighted(&cluster, 5);
    let smooth = smooth_weighted(&cluster, 5);
    assert_eq!(naive, vec!["web-A", "web-B", "web-B", "web-B", "web-C"]);
    assert_eq!(smooth, vec!["web-B", "web-A", "web-B", "web-C", "web-B"]);

    let mut seed = 101;
    for _ in 0..10 {
        let picked = p2c_pick(&cluster, &mut seed).unwrap();
        assert_ne!(picked, "web-Dead");
    }
    println!("Thí nghiệm 1 OK: SWRR xen kẽ {:?} (không dồn cục như {:?})", smooth, naive);
}
```

### Thí nghiệm 2: Thảm họa Băm Chia dư `hash % N` vs Hiệu ứng Tuyết lở SplitMix64

Thí nghiệm này chạy đo đạc trực tiếp trên `1.000` khóa để chứng minh hai sự thật thực nghiệm: thứ nhất, tăng số máy từ `10` lên `11` dưới `hash % N` đánh sập `~91%` bản đồ định tuyến; thứ hai, FNV-1a trần đổi rất ít bit trên chuỗi nút ảo tuần tự (`"node#0"` vs `"node#1"`), trong khi ghép thêm SplitMix64 kích hoạt hiệu ứng tuyết lở mạnh và làm phẳng độ lệch phân bố.

```rust
fn fnv1a_raw(s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

fn splitmix64(mut x: u64) -> u64 {
    x ^= x >> 30;
    x = x.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x ^= x >> 27;
    x = x.wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

fn main() {
    // 1. Chứng minh thảm họa modulo khi N đổi từ 10 -> 11
    let mut kept_mod = 0usize;
    let total = 1_000usize;
    for i in 0..total {
        let h = splitmix64(fnv1a_raw(&format!("session:{i}")));
        if (h % 10) == (h % 11) {
            kept_mod += 1;
        }
    }
    let remapped_pct = ((total - kept_mod) as f64) * 100.0 / (total as f64);
    assert!(remapped_pct > 85.0, "modulo remapped {remapped_pct:.1}%");

    // 2. Đo số bit đảo (avalanche) trên nút ảo liền kề
    let raw_diff = (fnv1a_raw("node#0") ^ fnv1a_raw("node#1")).count_ones();
    let mixed_diff = (splitmix64(fnv1a_raw("node#0")) ^ splitmix64(fnv1a_raw("node#1"))).count_ones();
    assert!(mixed_diff >= 24, "SplitMix64 chỉ đổi {mixed_diff} bit");
    println!(
        "Thí nghiệm 2 OK: hash % N làm xáo trộn {remapped_pct:.1}% khóa; bit đảo FNV-1a={raw_diff}/64 vs SplitMix64={mixed_diff}/64"
    );
}
```

### Thí nghiệm 3: Vòng Băm Nhất quán, Nút ảo & Tìm `K` Bản sao Vật lý Độc lập

Thí nghiệm này xây dựng vòng băm nhất quán bằng `BTreeMap<u64, String>` kèm chỉ mục xóa `nodes`, chứng minh bất biến **"thêm nút mới chỉ chuyển khóa vào nút mới, không làm xáo trộn giữa các nút cũ"**, đồng thời cài đặt hàm tìm `K` bản sao vật lý khác nhau cho một khóa.

```rust
use std::collections::{BTreeMap, HashMap, HashSet};

fn hash_avalanche(key: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in key.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h ^= h >> 30;
    h = h.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h ^= h >> 27;
    h = h.wrapping_mul(0x94d0_49bb_1331_11eb);
    h ^ (h >> 31)
}

struct MiniRing {
    ring: BTreeMap<u64, String>,
    nodes: BTreeMap<String, Vec<u64>>,
    vnodes: u32,
}

impl MiniRing {
    fn new(vnodes: u32) -> Self {
        Self { ring: BTreeMap::new(), nodes: BTreeMap::new(), vnodes }
    }

    fn add(&mut self, name: &str) {
        let mut pts = Vec::with_capacity(self.vnodes as usize);
        for i in 0..self.vnodes {
            let mut pos = hash_avalanche(&format!("{name}#{i}"));
            while self.ring.contains_key(&pos) {
                pos = pos.wrapping_add(1);
            }
            self.ring.insert(pos, name.to_string());
            pts.push(pos);
        }
        self.nodes.insert(name.to_string(), pts);
    }

    fn replicas(&self, key: &str, count: usize) -> Vec<&str> {
        let target = count.min(self.nodes.len());
        let mut seen = HashSet::with_capacity(target);
        let mut out = Vec::with_capacity(target);
        let h = hash_avalanche(key);
        for (_, srv) in self.ring.range(h..).chain(self.ring.iter()) {
            if seen.insert(srv.as_str()) {
                out.push(srv.as_str());
                if out.len() == target {
                    break;
                }
            }
        }
        out
    }
}

fn main() {
    let mut ring = MiniRing::new(120);
    for s in ["shard-1", "shard-2", "shard-3"] {
        ring.add(s);
    }
    let keys: Vec<String> = (0..600).map(|i| format!("doc:{i}")).collect();
    let before: HashMap<&str, String> = keys
        .iter()
        .map(|k| (k.as_str(), ring.replicas(k, 1)[0].to_string()))
        .collect();

    ring.add("shard-4");
    for k in &keys {
        let now = ring.replicas(k, 1)[0];
        if now != before[k.as_str()] {
            assert_eq!(now, "shard-4", "khóa chỉ được phép chuyển sang nút mới shard-4");
        }
    }
    let reps = ring.replicas("doc:42", 3);
    let unique: HashSet<&str> = reps.iter().copied().collect();
    assert_eq!(unique.len(), 3);
    println!("Thí nghiệm 3 OK: 3 bản sao độc lập cho doc:42 = {:?}", reps);
}
```

### Thí nghiệm 4: Bẫy Bùng phát Ranh giới Cửa sổ Cố định vs Token Bucket Vi lượng & Sliding Window Log

Thí nghiệm này chạy đồng bộ trên mốc thời gian nguyên `now_ms`, cho thấy cửa sổ cố định lọt `6/3` yêu cầu quanh mốc `t = 1000 ms`, trong khi `SlidingWindowLog` chặn chặt và `TokenBucket` vi lượng `u128` giữ nguyên trạng thái an toàn trước cú nhảy lùi đồng hồ.

```rust
use std::collections::VecDeque;

struct MicroTokenBucket {
    cap_micros: u128,
    tokens_micros: u128,
    refill_per_sec: u64,
    last_ms: u64,
}

impl MicroTokenBucket {
    fn new(cap: u64, refill_per_sec: u64, start_ms: u64) -> Self {
        let cap_micros = (cap as u128) * 1_000_000;
        Self { cap_micros, tokens_micros: cap_micros, refill_per_sec, last_ms: start_ms }
    }

    fn try_take(&mut self, now_ms: u64) -> bool {
        if now_ms > self.last_ms {
            let add = ((now_ms - self.last_ms) as u128) * (self.refill_per_sec as u128) * 1_000;
            self.tokens_micros = (self.tokens_micros + add).min(self.cap_micros);
            self.last_ms = now_ms;
        }
        if self.tokens_micros >= 1_000_000 {
            self.tokens_micros -= 1_000_000;
            true
        } else {
            false
        }
    }
}

struct WindowLog {
    log: VecDeque<u64>,
    limit: usize,
    window_ms: u64,
}

impl WindowLog {
    fn new(limit: usize, window_ms: u64) -> Self {
        Self { log: VecDeque::new(), limit, window_ms }
    }

    fn try_take(&mut self, now_ms: u64) -> bool {
        while let Some(&oldest) = self.log.front() {
            if oldest.saturating_add(self.window_ms) <= now_ms {
                self.log.pop_front();
            } else {
                break;
            }
        }
        if self.log.len() < self.limit {
            self.log.push_back(now_ms);
            true
        } else {
            false
        }
    }
}

fn main() {
    // 1. Cửa sổ trượt chặn bùng phát ở ranh giới 1000ms
    let mut win = WindowLog::new(3, 1_000);
    for t in [900, 950, 990] {
        assert!(win.try_take(t));
    }
    // Ở t=1010 đã qua giây mới, nhưng cửa sổ trượt [11..=1010] vẫn đủ 3 -> TỪ CHỐI!
    assert!(!win.try_take(1_010));
    assert!(win.try_take(1_900)); // Đúng lúc mốc 900 hết hạn

    // 2. Xô token vi lượng miễn nhiễm nhảy lùi đồng hồ NTP
    let mut tb = MicroTokenBucket::new(2, 2, 5_000); // 2 token/s => 500ms/token
    assert!(tb.try_take(5_000));
    assert!(tb.try_take(4_500)); // Đồng hồ lùi 500ms: vẫn tiêu nốt token còn lại, không panic!
    assert!(!tb.try_take(4_500));
    assert!(tb.try_take(5_500)); // Sau +500ms kể từ mốc chuẩn 5_000ms => nạp đúng 1 token
    println!("Thí nghiệm 4 OK: SlidingWindowLog chặn bùng phát ranh giới & TokenBucket chống nhảy lùi!");
}
```

### Thí nghiệm 5: Áp lực Ngược theo Định luật Little — `RejectNewest` vs `DropOldest`

Thí nghiệm cuối mô phỏng một luồng lưu lượng đỉnh `20` yêu cầu đổ vào hệ thống chỉ có khả năng xử lý `4` việc mỗi nhịp với hàng đợi sức chứa `6` chỗ (tương ứng trần chờ $\le 1,5$ nhịp). Ta thấy rõ hàng đợi `RejectNewest` xả bỏ dứt khoát `10` việc dư để bảo toàn độ trễ, trong khi hàng đợi `DropOldest` luôn giữ `6` bản tin mới nhất cho hệ thống đo đạc trực tiếp.

```rust
use std::collections::VecDeque;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Policy {
    RejectNewest,
    DropOldest,
}

struct Queue<T> {
    buf: VecDeque<T>,
    cap: usize,
    policy: Policy,
    rejected: usize,
    evicted: usize,
}

impl<T> Queue<T> {
    fn new(cap: usize, policy: Policy) -> Self {
        Self { buf: VecDeque::with_capacity(cap), cap, policy, rejected: 0, evicted: 0 }
    }

    fn push(&mut self, item: T) -> bool {
        if self.buf.len() >= self.cap {
            match self.policy {
                Policy::RejectNewest => {
                    self.rejected += 1;
                    false
                }
                Policy::DropOldest => {
                    self.buf.pop_front();
                    self.buf.push_back(item);
                    self.evicted += 1;
                    true
                }
            }
        } else {
            self.buf.push_back(item);
            true
        }
    }
}

fn main() {
    let mut api_q = Queue::new(6, Policy::RejectNewest);
    let mut telemetry_q = Queue::new(6, Policy::DropOldest);

    for tick_msg in 1..=16 {
        api_q.push(tick_msg);
        telemetry_q.push(tick_msg);
    }

    assert_eq!(api_q.rejected, 10);
    assert_eq!(api_q.buf.iter().copied().collect::<Vec<_>>(), vec![1, 2, 3, 4, 5, 6]);
    assert_eq!(telemetry_q.evicted, 10);
    assert_eq!(
        telemetry_q.buf.iter().copied().collect::<Vec<_>>(),
        vec![11, 12, 13, 14, 15, 16]
    );
    println!("Thí nghiệm 5 OK: RejectNewest giữ đơn hợp lệ đầu tiên; DropOldest giữ 6 mẫu mới nhất!");
}
```

> **Mã nguồn dự án hoàn chỉnh (`code/ch59/src/main.rs`)**: Triển khai đầy đủ sáu mô-đun (`error`, `clock`, `lb`, `consistent_hash`, `rate_limit`, `backpressure`) với `#![forbid(unsafe_code)]`, `0` `#[allow(dead_code)]`, `0` phụ thuộc ngoài và **`25` bài kiểm thử đơn vị tất định**. Chạy kiểm chứng toàn bộ bằng `cd code && cargo run -p ch59` và `cd code && cargo test -p ch59` (hoặc biên dịch độc lập bằng `rustc --edition 2024 --test`).

### Giải phẫu Kiến trúc Crate `ch59` & Bất biến Kỹ thuật

Crate `code/ch59/src/main.rs` đóng gói trọn vẹn bốn mẫu mở rộng ngang thành một hệ thống phân lớp chặt chẽ:

1. **Mô-đun `error` (`ScalingError`)**: Thay thế giá trị `bool` rời rạc hay chuỗi lỗi thô sơ bằng một `enum` miền cài đặt `Display` và `std::error::Error`, phân tách rạch ròi lỗi cấu hình (`InvalidConfig`), hết nút khỏe (`EmptyCluster`), trùng/thiếu máy chủ (`DuplicateServer`, `ServerNotFound`), vượt giới hạn tần suất kèm gợi ý chờ (`RateLimited { retry_after_ms }`) và quá tải hàng đợi (`Overloaded { pending, capacity }`).
2. **Mô-đun `clock` (`Clock`, `FakeClock`)**: Tách hoàn toàn logic tính thời gian khỏi đồng hồ vật lý; `FakeClock` dùng `AtomicU64` kết hợp vòng lặp `compare_exchange_weak` (cộng bão hòa, an toàn đa luồng không cần `Mutex`, không dùng API lỗi thời).
3. **Mô-đun `lb` (`Server`, `BalancingStrategy`, `RoundRobin`, `LeastConnections`, `SmoothWeightedRoundRobin`, `PowerOfTwoChoices`)**: Duy trì bất biến chỉ chọn máy có `healthy == true` (trả `None` khi cả cụm sập), vòng đời `'a` tách khỏi `&mut self` để cho phép giữ nhiều kết quả mượn đồng thời, cấp phát `0` Heap ở `RoundRobin` và `LeastConnections`, và xen kẽ tải mượt bằng Nginx SWRR hoặc P2C $O(1)$.
4. **Mô-đun `consistent_hash` (`fnv1a_64`, `splitmix64`, `hash_key`, `ConsistentHashRing`)**: Bảo toàn tính toàn vẹn cấu trúc vòng bằng chỉ mục kép `ring` + `nodes`, dò tuyến tính khi đụng độ hiếm gặp để mỗi nút ảo giữ đúng một vị trí riêng, áp dụng SplitMix64 để đạt hiệu ứng tuyết lở, và cung cấp `find_replicas` luôn chọn các máy vật lý phân biệt nhau.
5. **Mô-đun `rate_limit` (`RateDecision`, `TokenBucket`, `SlidingWindowLog`)**: Dùng cố định điểm vi lượng `u128` trong `TokenBucket` chống trôi dấu chấm động và miễn nhiễm nhảy lùi đồng hồ NTP; dùng `VecDeque<u64>` kèm `saturating_add` trong `SlidingWindowLog` để chặn mọi bùng phát ranh giới cửa sổ mà không tràn dưới với mốc thời gian nhỏ.
6. **Mô-đun `backpressure` (`OverflowPolicy`, `SendResult`, `QueueStats`, `BoundedQueue`, `littles_law_concurrency`, `max_sustainable_rps`, `ScalingGateway`, `AdmissionOutcome`, `RouteDecision`)**: Cấm `capacity == 0` ngay tại hàm khởi tạo, đo đạc `peak_depth` và tỷ lệ sử dụng hàng đợi, kết hợp cả bốn lớp bảo vệ tại `ScalingGateway` theo đúng thứ tự phòng thủ từ ngoài vào trong (`Rate Limit -> Back-Pressure -> Cache Shard -> Backend Load Balancer`).

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Khi cài đặt các chiến lược cân bằng tải, vòng băm nhất quán, bộ giới hạn tần suất và hàng đợi áp lực ngược trong Rust 2024, dưới đây là `5` mã lỗi trình biên dịch phổ biến nhất bạn sẽ gặp cùng cách khắc phục chuẩn mực:

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **E0038** | `the trait 'BadStrategy' is not dyn compatible` | Khai báo thêm phương thức generic (ví dụ `fn filter_by<F: Fn(&str) -> bool>(...)`) trong `trait BalancingStrategy` rồi lưu dưới dạng `Box<dyn BalancingStrategy>`. Trình biên dịch không thể dựng vtable cho hàm có tham số kiểu generic chưa biết lúc biên dịch. | Giữ `BalancingStrategy` thuần không generic cho đối tượng động (`Box<dyn BalancingStrategy>`), hoặc tách phương thức generic sang một trait phụ / dùng enum chiến lược tĩnh. |
| **E0621** | `explicit lifetime required in the type of 'servers'` (và `lifetime may not live long enough`) | Không khai báo `'a` trong `fn pick(&mut self, servers: &[Server]) -> Option<&Server>`, khiến quy tắc rút gọn gắn đầu ra với `&mut self` thay vì `servers`. | Ràng buộc vòng đời tường minh cho tham số đầu vào và đầu ra: `fn pick<'a>(&mut self, servers: &'a [Server]) -> Option<&'a Server>`. |
| **E0277** | `the trait bound 'f64: Ord' is not satisfied` | Dùng `f64` làm khóa của `BTreeMap` (trên vòng băm) hoặc truyền thẳng `f64` vào `.min_by_key(...)` khi chọn xô token ít nhất. Kiểu `f64` không cài `Ord` vì `f64::NAN` phá vỡ thứ tự toàn phần. | Dùng số nguyên `u64`/`u128` làm tọa độ vòng băm và token vi lượng, hoặc dùng `.min_by(\|a, b\| a.total_cmp(b))` nếu bắt buộc phải so sánh `f64`. |
| **E0502** | `cannot borrow '*servers' as mutable because it is also borrowed as immutable` | Đang giữ tham chiếu `&Server` hoặc `&str` trả về từ `pick()` / `find_server()` rồi lại gọi phương thức sửa đổi `&mut servers` hoặc `ring.remove_server(...)` trong khi tham chiếu cũ còn dùng phía sau. | Sao chép hoặc lấy tên `.to_string()` (hoặc chỉ số `usize`) trước khi thực hiện thao tác đột biến lên danh sách máy chủ hay vòng băm. |
| **E0382** | `borrow of moved value: 'job'` | Chuyển quyền sở hữu `job` vào `queue.send(job)` nhưng khi nhận kết quả `Rejected` lại đọc tiếp `job.id` để ghi nhật ký hoặc thử lại. | Trả lại phần tử bị từ chối trong biến thể kết quả `enum SendResult<T> { Accepted, Rejected(T) }`, hoặc trích xuất `id` trước khi gọi `send(job)`. |

### Chẩn đoán Thực tế từ `rustc --edition 2024`

Khi biên dịch đoạn mã cài lỗi tổng hợp trên bốn mẫu mở rộng của Chương 59, trình biên dịch `rustc --edition 2024` phân tách chẩn đoán thành hai lượt rõ rệt: lượt đầu bắt các lỗi tương thích vtable, vòng đời và ràng buộc trait (`E0038`, `E0621`, `E0277`), còn lượt thứ hai sau khi sửa chữ ký hàm sẽ kích hoạt **Borrow Checker** bắt trọn các lỗi xung đột mượn và dùng biến sau khi di chuyển (`E0502`, `E0382`):

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (dùng `rust,ignore` để minh họa chẩn đoán):
use std::collections::{BTreeMap, VecDeque};

trait BadStrategy {
    fn pick(&mut self, servers: &[String]) -> Option<&String>;
    fn filter_by<F: Fn(&str) -> bool>(&self, pred: F) -> usize;
}

struct Gate {
    s: Box<dyn BadStrategy>, // E0038: trait có phương thức generic
}

fn broken_lifetime<'a>(_: &'a mut u8, servers: &[String]) -> Option<&'a String> {
    servers.first() // E0621: `servers` chưa có vòng đời `'a`
}

struct Dummy;
impl BadStrategy for Dummy {
    fn pick(&mut self, servers: &[String]) -> Option<&String> {
        servers.first() // lifetime may not live long enough (bị gắn vào &mut self)
    }
    fn filter_by<F: Fn(&str) -> bool>(&self, _pred: F) -> usize { 0 }
}

struct Job { id: u64 }

fn send_job(q: &mut VecDeque<Job>, job: Job) -> bool {
    if q.len() >= 2 { false } else { q.push_back(job); true }
}

fn broken_borrow_and_ord(servers: &mut Vec<(String, u32)>, tokens: &mut Vec<f64>) {
    let mut ring: BTreeMap<f64, &str> = BTreeMap::new();
    ring.insert(0.5, "node-a");                  // E0277: f64: Ord
    let _ = tokens.iter().min_by_key(|x| **x);   // E0277: f64: Ord

    let chosen: &String = &servers[0].0;         // mượn bất biến bắt đầu
    servers.push(("web-4".into(), 0));           // E0502: mượn khả biến khi đang đọc
    println!("Chọn: {chosen}");

    let mut q = VecDeque::new();
    let job = Job { id: 99 };
    if !send_job(&mut q, job) {                  // Move `job`
        println!("Thử lại job #{}", job.id);     // E0382: đọc sau khi đã Move
    }
}
```

Đầu ra chẩn đoán thu được trực tiếp từ `rustc --edition 2024`:

```text
error[E0038]: the trait `BadStrategy` is not dyn compatible
 --> /tmp/ch59_diag1.rs:7:12
  |
7 |     s: Box<dyn BadStrategy>,
  |            ^^^^^^^^^^^^^^^ `BadStrategy` is not dyn compatible
  |
note: for a trait to be dyn compatible it needs to allow building a vtable
 --> /tmp/ch59_diag1.rs:3:8
  |
1 | trait BadStrategy {
  |       ----------- this trait is not dyn compatible...
3 |     fn filter_by<F: Fn(&str) -> bool>(&self, pred: F) -> usize;
  |        ^^^^^^^^^ ...because method `filter_by` has generic type parameters
  = help: consider moving `filter_by` to another trait

error[E0621]: explicit lifetime required in the type of `servers`
  --> /tmp/ch59_diag1.rs:11:5
   |
11 |     servers.first()
   |     ^^^^^^^^^^^^^^^ lifetime `'a` required
   |
help: add explicit lifetime `'a` to the type of `servers`
   |
10 | fn broken_lifetime<'a>(_: &'a mut u8, servers: &'a [String]) -> Option<&'a String> {
   |                                                 ++

error: lifetime may not live long enough
  --> /tmp/ch59_diag1.rs:17:9
   |
16 |     fn pick(&mut self, servers: &[String]) -> Option<&String> {
   |             -                   - let's call the lifetime of this reference `'1`
   |             |
   |             let's call the lifetime of this reference `'2`
17 |         servers.first()
   |         ^^^^^^^^^^^^^^^ method was supposed to return data with lifetime `'2` but it is returning data with lifetime `'1`
   |
help: consider introducing a named lifetime parameter and update trait if needed
   |
16 |     fn pick<'a>(&mut self, servers: &'a [String]) -> Option<&'a String> {
   |            ++++                      ++                      ++

error[E0277]: the trait bound `f64: Ord` is not satisfied
  --> /tmp/ch59_diag2.rs:21:10
   |
21 |     ring.insert(0.5, "node-a");
   |          ^^^^^^ --- `f64` doesn't satisfy the trait bound
   |          |
   |          the trait `Ord` is not implemented for `f64`

--- Sau khi sửa E0038, E0621 và E0277 (Borrow Checker lượt 2) ---

error[E0502]: cannot borrow `*servers` as mutable because it is also borrowed as immutable
  --> /tmp/ch59_diag3.rs:11:5
   |
10 |     let chosen: &String = &servers[0].0;
   |                            ------- immutable borrow occurs here
11 |     servers.push(("web-4".into(), 0));
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ mutable borrow occurs here
12 |     println!("Chọn: {chosen}");
   |                      ------ immutable borrow later used here

error[E0382]: borrow of moved value: `job`
  --> /tmp/ch59_diag3.rs:17:37
   |
15 |     let job = Job { id: 99 };
   |         --- move occurs because `job` has type `Job`, which does not implement the `Copy` trait
16 |     if !send_job(&mut q, job) {
   |                          --- value moved here
17 |         println!("Thử lại job #{}", job.id);
   |                                     ^^^^^^ value borrowed here after move
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ

1. **Mở rộng ngang bị chi phối bởi Định luật USL ($C(N)$)**: Tranh chấp tài nguyên ($\alpha$) làm bão hòa thông lượng, còn chi phí đồng bộ chéo nút ($\beta$) thậm chí khiến cụm chậm đi khi thêm máy; băm nhất quán và xả tải là điều kiện để triệt tiêu hai hệ số phạt này.
2. **Cân bằng tải mượt và an toàn vòng đời**: `SmoothWeightedRoundRobin` kiểu Nginx và `PowerOfTwoChoices` tránh đột biến tải vi mô và hiệu ứng bầy đàn, trong khi chữ ký `fn pick<'a>(&mut self, servers: &'a [Server]) -> Option<&'a Server>` tách biệt khóa mượn `&mut self` khỏi giá trị trả về.
3. **Băm nhất quán chỉ hiệu quả khi có nút ảo và hiệu ứng tuyết lở**: Phép chia dư `hash % N` gây bão trượt cache gần `100%` khi đổi kích thước cụm; chỉ mục kép `BTreeMap` + SplitMix64 + `find_replicas` chọn máy vật lý phân biệt giúp giảm tỷ lệ di chuyển xuống `~1/N` và bảo toàn miền cô lập lỗi.
4. **Giới hạn tần suất phải tất định và miễn nhiễm thời gian**: Tính toán `TokenBucket` bằng số nguyên vi lượng `u128`, bảo vệ phép trừ bằng `saturating_sub` trước nhảy lùi đồng hồ NTP, dùng `SlidingWindowLog` khi cấm bùng phát ranh giới, và điều khiển thời gian qua `Clock` / `FakeClock` để không phụ thuộc `sleep`.
5. **Back-pressure giữ $L = \lambda \cdot W$ trong vùng ổn định**: Luôn giới hạn dung lượng hàng đợi bằng `BoundedQueue` (`RejectNewest` cho giao dịch, `DropOldest` cho telemetry), đồng thời đặt lớp `TokenBucket` ở cổng ngoài trước hàng đợi để một khách hàng lạm dụng không làm ngập hàng đợi chung.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Bộ đếm Cửa sổ Trượt Xấp xỉ $O(1)$ `SlidingWindowCounter`)**:
   Nhược điểm của `SlidingWindowLog` trong `ch59` là phải lưu tới $O(K)$ dấu thời gian trong `VecDeque<u64>` cho mỗi khách hàng. Hãy cài đặt thuật toán lai **Sliding Window Counter** (như kiến trúc của Cloudflare) chỉ dùng **$O(1)$ bộ nhớ** (`5` số nguyên `u64` cố định!) bằng cách kết hợp trọng số phần chồng lấn của cửa sổ trước với số đếm của cửa sổ hiện tại:
   - Xây dựng `pub struct SlidingWindowCounter` với các phương thức `pub fn new(limit: u64, window_ms: u64) -> Result<Self, ScalingError>` và `pub fn try_acquire(&mut self, now_ms: u64) -> RateDecision`.
   - Khi chuyển sang cửa sổ mới, giữ lại `prev_count` của cửa sổ liền kề (nếu nhảy cách $\ge 2$ cửa sổ thì đặt `prev_count = 0`); nếu `now_ms` nhảy lùi trước `current_window_start` thì giữ nguyên cửa sổ hiện tại.
   - Tính lượng ước lượng thuần số nguyên `u128` (không dùng `f64`!) theo công thức `estimated = floor(prev_count * (window_ms - elapsed) / window_ms) + current_count`. Chấp nhận nếu `estimated < limit` và từ chối nếu đạt ngưỡng. Viết `#[test]` và `fn main()` chứng minh bộ đếm này chặn bùng phát ở ranh giới cửa sổ mà chỉ tốn bộ nhớ $O(1)$.

2. **Bài tập 2 (Trung bình — Băm Nhất quán Giới hạn Tải `BoundedLoadRing` Chống Hot-Key)**:
   Băm nhất quán chuẩn có một điểm yếu nổi tiếng: khi một khóa đơn lẻ bất ngờ trở nên "siêu nóng" (ví dụ bài đăng của người nổi tiếng nhận `10.000` req/giây), toàn bộ lưu lượng đổ dồn vào đúng một máy chủ chứa khóa đó! Năm 2017, Google và Vimeo công bố thuật toán **Consistent Hashing with Bounded Loads**: mỗi máy chủ chỉ được nhận tối đa $c = \lceil (L_{\text{total}} + 1) \cdot (1 + \epsilon) / N \rceil$ yêu cầu đang hoạt động; nếu máy đích đầu tiên đã chạm trần $c$, yêu cầu trượt tiếp theo chiều kim đồng hồ tới máy kế tiếp còn chỗ trống.
   - Sử dụng `ConsistentHashRing` và `ScalingError` của `ch59`, xây dựng `pub struct BoundedLoadRing` với `new(virtual_nodes: u32, epsilon_pct: u32, servers: &[&str]) -> Result<Self, ScalingError>`, `assign(&mut self, key: &str) -> Result<String, ScalingError>` và `release(&mut self, server: &str) -> Result<(), ScalingError>`.
   - Dùng `self.ring.find_replicas(key, n)` để quét các máy chủ vật lý độc lập theo chiều kim đồng hồ và gán cho máy đầu tiên thỏa `load < cap`.
   - Viết `#[test]` và `fn main()` gửi `100` yêu cầu liên tiếp cùng một khóa nóng `"celebrity:live"` trên `4` máy chủ với `epsilon_pct = 25` ($\epsilon = 0,25$), chứng minh không có máy nào bị quá tải vượt quá trần lý thuyết ($\le 32$ yêu cầu) trong khi khóa bình thường vẫn dính nút gốc khi cụm chưa nghẽn.

3. **Bài tập 3 (Nâng cao — Cổng Áp lực Ngược Đa luồng Tất định `ConcurrentGateway` dùng `std::thread::scope` & `sync_channel`)**:
   Kết hợp `FakeClock`, `Clock`, `TokenBucket`, `ConsistentHashRing`, `SmoothWeightedRoundRobin`, `BalancingStrategy`, `RateDecision`, `RouteDecision`, `Server` và `ScalingError` của `ch59` với kênh đồng bộ có giới hạn thực sự của thư viện chuẩn (`std::sync::mpsc::sync_channel`) và `std::thread::scope`:
   - Xây dựng `pub struct ConcurrentGateway` chứa đồng hồ chia sẻ `Arc<FakeClock>`, giới hạn tần suất theo từng `client_id`, kênh gửi `SyncSender<WorkItem>` có sức chứa cố định `queue_cap` và đầu nhận `Arc<Mutex<Receiver<WorkItem>>>`.
   - Viết `submit(&mut self, client_id: &str, cache_key: &str) -> Result<(), ScalingError>`: kiểm tra `TokenBucket` qua `clock.now_ms()`, sau đó gọi `tx.try_send(...)` — ánh xạ `TrySendError::Full` sang `Err(ScalingError::Overloaded { .. })` để thực thi áp lực ngược thực sự không chặn luồng.
   - Viết `drain_parallel(self, workers: usize) -> Result<Vec<RouteDecision>, ScalingError>`: thả `tx` để đóng kênh, dùng `std::thread::scope` sinh `workers` luồng công nhân cùng đọc bất biến `&ConsistentHashRing` (0 khóa `Mutex` trên vòng băm!) và chia sẻ `Mutex<SmoothWeightedRoundRobin>` để điều phối song song toàn bộ tác vụ còn trong kênh. Viết `#[test]` và `fn main()` kiểm chứng đồng thời ba lớp phòng thủ: chặn bùng phát theo `FakeClock`, xả tải `Overloaded` khi kênh đầy, và điều phối đa luồng không mất đơn nào.

---

### Gợi ý & Lời giải

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Lưu `window_ms`, `limit`, `current_window_start`, `prev_count` và `current_count`. Ở mỗi lần gọi `try_acquire(now_ms)`, tính số cửa sổ đã trôi qua so với `current_window_start`: nếu nhảy đúng `1` cửa sổ thì dịch `prev_count = current_count`, còn nhảy `>= 2` cửa sổ thì đặt `prev_count = 0`; luôn giữ nguyên nếu `now_ms < current_window_start` để chống nhảy lùi đồng hồ. Chuyển tỷ lệ chồng lấn về số nguyên `u128`: `let prev_part = (self.prev_count as u128) * ((self.window_ms - elapsed) as u128) / (self.window_ms as u128);` để không bao giờ dùng `f64`.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
#[derive(Debug, Clone)]
pub struct SlidingWindowCounter {
    limit: u64,
    window_ms: u64,
    current_window_start: u64,
    prev_count: u64,
    current_count: u64,
}

impl SlidingWindowCounter {
    pub fn new(limit: u64, window_ms: u64) -> Result<Self, ScalingError> {
        if limit == 0 || window_ms == 0 {
            return Err(ScalingError::InvalidConfig(
                "limit và window_ms phải lớn hơn 0",
            ));
        }
        Ok(Self {
            limit,
            window_ms,
            current_window_start: 0,
            prev_count: 0,
            current_count: 0,
        })
    }

    fn advance_window(&mut self, now_ms: u64) {
        if now_ms < self.current_window_start {
            return;
        }
        let target_start = (now_ms / self.window_ms) * self.window_ms;
        if target_start > self.current_window_start {
            let gap_windows = (target_start - self.current_window_start) / self.window_ms;
            if gap_windows == 1 {
                self.prev_count = self.current_count;
            } else {
                self.prev_count = 0;
            }
            self.current_count = 0;
            self.current_window_start = target_start;
        }
    }

    pub fn estimated_count(&mut self, now_ms: u64) -> u64 {
        self.advance_window(now_ms);
        let elapsed = now_ms.saturating_sub(self.current_window_start).min(self.window_ms);
        let overlap_ms = (self.window_ms - elapsed) as u128;
        let weighted_prev = (self.prev_count as u128) * overlap_ms / (self.window_ms as u128);
        (weighted_prev as u64).saturating_add(self.current_count)
    }

    pub fn try_acquire(&mut self, now_ms: u64) -> RateDecision {
        let est = self.estimated_count(now_ms);
        if est < self.limit {
            self.current_count += 1;
            RateDecision::Allowed {
                remaining: self.limit - (est + 1),
            }
        } else {
            let elapsed = now_ms.saturating_sub(self.current_window_start);
            let retry_after_ms = if self.prev_count == 0 {
                self.window_ms.saturating_sub(elapsed).max(1)
            } else {
                // Thời gian tối thiểu để phần đóng góp của prev_count giảm ít nhất 1 đơn vị.
                (self.window_ms / self.prev_count).max(1)
            };
            RateDecision::Denied { retry_after_ms }
        }
    }
}

#[test]
fn exercise_1_sliding_window_counter_blocks_boundary_burst_in_o1_memory() {
    let mut swc = SlidingWindowCounter::new(10, 1_000).unwrap();
    // Gửi hết 10 yêu cầu ở nửa sau của cửa sổ [0..1000)
    for t in 500..510 {
        assert!(swc.try_acquire(t).is_allowed());
    }
    assert!(!swc.try_acquire(999).is_allowed());

    // Vừa sang t=1_000 (trọng số cửa sổ cũ = 100%) -> ước lượng là 10 -> CHẶN!
    assert!(!swc.try_acquire(1_000).is_allowed());

    // Ở t=1_500 (trôi qua 50% cửa sổ mới): trọng số cũ = 5, nên cho phép tối đa 5 yêu cầu mới.
    for _ in 0..5 {
        assert!(swc.try_acquire(1_500).is_allowed());
    }
    assert!(!swc.try_acquire(1_500).is_allowed());
}

fn main() -> Result<(), ScalingError> {
    let mut swc = SlidingWindowCounter::new(4, 1_000)?;
    for _ in 0..4 {
        assert!(swc.try_acquire(900).is_allowed());
    }
    assert!(!swc.try_acquire(1_000).is_allowed());
    assert!(swc.try_acquire(1_500).is_allowed());
    println!("Bài tập 1 hoàn tất: SlidingWindowCounter O(1) chặn bùng phát ranh giới thành công!");
    Ok(())
}
```
</details>

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Dùng `ConsistentHashRing::new(virtual_nodes)?` làm bộ định tuyến gốc và `loads: HashMap<String, usize>` lưu số yêu cầu đang xử lý của từng máy chủ vật lý. Trong `assign(key)`, tính trần cho phép ở bước hiện tại `let cap = ((self.total_load + 1) as u64 * (100 + self.epsilon_pct as u64)).div_ceil(100 * n as u64) as usize;` rồi gọi `self.ring.find_replicas(key, n)` để duyệt các máy theo chiều kim đồng hồ cho đến khi gặp máy có `*load < cap`.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
use std::collections::HashMap;

pub struct BoundedLoadRing {
    ring: ConsistentHashRing,
    loads: HashMap<String, usize>,
    total_load: usize,
    epsilon_pct: u32,
}

impl BoundedLoadRing {
    pub fn new(
        virtual_nodes: u32,
        epsilon_pct: u32,
        servers: &[&str],
    ) -> Result<Self, ScalingError> {
        if servers.is_empty() {
            return Err(ScalingError::EmptyCluster);
        }
        let mut ring = ConsistentHashRing::new(virtual_nodes)?;
        let mut loads = HashMap::with_capacity(servers.len());
        for &srv in servers {
            ring.add_server(srv)?;
            loads.insert(srv.to_string(), 0);
        }
        Ok(Self {
            ring,
            loads,
            total_load: 0,
            epsilon_pct,
        })
    }

    pub fn current_cap(&self) -> usize {
        let n = self.ring.server_count().max(1) as u64;
        let num = ((self.total_load + 1) as u64) * (100 + self.epsilon_pct as u64);
        num.div_ceil(100 * n).max(1) as usize
    }

    pub fn assign(&mut self, key: &str) -> Result<String, ScalingError> {
        let n = self.ring.server_count();
        if n == 0 {
            return Err(ScalingError::EmptyCluster);
        }
        let cap = self.current_cap();
        let candidates: Vec<String> = self
            .ring
            .find_replicas(key, n)
            .into_iter()
            .map(|s| s.to_string())
            .collect();

        for srv in candidates {
            let load = self.loads.get_mut(&srv).ok_or_else(|| {
                ScalingError::ServerNotFound(srv.clone())
            })?;
            if *load < cap {
                *load += 1;
                self.total_load += 1;
                return Ok(srv);
            }
        }
        Err(ScalingError::Overloaded {
            pending: self.total_load,
            capacity: cap * n,
        })
    }

    pub fn release(&mut self, server: &str) -> Result<(), ScalingError> {
        let Some(load) = self.loads.get_mut(server) else {
            return Err(ScalingError::ServerNotFound(server.to_string()));
        };
        if *load > 0 {
            *load -= 1;
            self.total_load = self.total_load.saturating_sub(1);
        }
        Ok(())
    }

    pub fn load_of(&self, server: &str) -> usize {
        self.loads.get(server).copied().unwrap_or(0)
    }
}

#[test]
fn exercise_2_bounded_load_ring_prevents_hot_key_meltdown() {
    let nodes = ["cache-A", "cache-B", "cache-C", "cache-D"];
    let mut blr = BoundedLoadRing::new(150, 25, &nodes).unwrap();

    // Bắn 100 yêu cầu đồng loạt vào DUY NHẤT một khóa nóng
    let mut chosen = Vec::with_capacity(100);
    for _ in 0..100 {
        chosen.push(blr.assign("celebrity:live").unwrap());
    }

    // Với 100 yêu cầu, N=4 và epsilon=25% => trần lý thuyết ceil(100 * 1.25 / 4) = 32
    let max_load = nodes.iter().map(|n| blr.load_of(n)).max().unwrap();
    assert!(
        max_load <= 32,
        "máy nóng nhất gánh {max_load}/100 > trần 32"
    );
    // Khi cụm rảnh, khóa thường vào đúng nút gốc và trả tài nguyên được bình thường
    blr.release(&chosen[0]).unwrap();
    assert_eq!(
        nodes.iter().map(|n| blr.load_of(n)).sum::<usize>(),
        99
    );
}

fn main() -> Result<(), ScalingError> {
    let nodes = ["n1", "n2", "n3", "n4"];
    let mut blr = BoundedLoadRing::new(100, 25, &nodes)?;
    for _ in 0..40 {
        blr.assign("hot:key")?;
    }
    let loads: Vec<usize> = nodes.iter().map(|n| blr.load_of(n)).collect();
    assert!(*loads.iter().max().unwrap() <= 13);
    println!("Bài tập 2 hoàn tất: phân bố tải khóa nóng với giới hạn tải = {:?}", loads);
    Ok(())
}
```
</details>

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Dùng `std::sync::mpsc::{sync_channel, Receiver, SyncSender, TrySendError}` để tạo hàng đợi có sức chứa thực `queue_cap`. Lưu `Arc<FakeClock>` và `ConsistentHashRing` trực tiếp trong `ConcurrentGateway`. Ở `drain_parallel(self, workers)`: hủy `self.tx` (bằng cách di chuyển từng trường ra khỏi `self`) để khi rút hết dữ liệu, `rx.recv()` trên các luồng công nhân tự động nhận `Err` và kết thúc gọn gàng bên trong `std::thread::scope` mà không cần gửi thông điệp độc đầu (*poison pill*) thủ công!
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Mutex};
use std::thread;

#[derive(Debug, Clone)]
struct WorkItem {
    client_id: String,
    cache_key: String,
}

pub struct ConcurrentGateway {
    clock: Arc<FakeClock>,
    buckets: HashMap<String, TokenBucket>,
    client_cap: u64,
    client_rate: u64,
    queue_cap: usize,
    tx: SyncSender<WorkItem>,
    rx: Arc<Mutex<Receiver<WorkItem>>>,
    ring: ConsistentHashRing,
    balancer: Mutex<SmoothWeightedRoundRobin>,
    backends: Vec<Server>,
}

impl ConcurrentGateway {
    pub fn new(
        clock: Arc<FakeClock>,
        client_cap: u64,
        client_rate: u64,
        queue_cap: usize,
        ring: ConsistentHashRing,
        backends: Vec<Server>,
    ) -> Result<Self, ScalingError> {
        if client_cap == 0 || client_rate == 0 || queue_cap == 0 {
            return Err(ScalingError::InvalidConfig(
                "tham số dung lượng và tốc độ phải dương",
            ));
        }
        if ring.server_count() == 0 || backends.iter().all(|b| !b.healthy) {
            return Err(ScalingError::EmptyCluster);
        }
        let (tx, rx) = sync_channel(queue_cap);
        Ok(Self {
            clock,
            buckets: HashMap::new(),
            client_cap,
            client_rate,
            queue_cap,
            tx,
            rx: Arc::new(Mutex::new(rx)),
            ring,
            balancer: Mutex::new(SmoothWeightedRoundRobin::new()),
            backends,
        })
    }

    pub fn submit(&mut self, client_id: &str, cache_key: &str) -> Result<(), ScalingError> {
        let now = self.clock.now_ms();
        let cap = self.client_cap;
        let rate = self.client_rate;
        let bucket = self
            .buckets
            .entry(client_id.to_string())
            .or_insert_with(|| TokenBucket::new(cap, rate, now).expect("đã kiểm dương"));

        if let RateDecision::Denied { retry_after_ms } = bucket.try_acquire(now) {
            return Err(ScalingError::RateLimited { retry_after_ms });
        }

        let item = WorkItem {
            client_id: client_id.to_string(),
            cache_key: cache_key.to_string(),
        };
        match self.tx.try_send(item) {
            Ok(()) => Ok(()),
            Err(TrySendError::Full(_)) => Err(ScalingError::Overloaded {
                pending: self.queue_cap,
                capacity: self.queue_cap,
            }),
            Err(TrySendError::Disconnected(_)) => Err(ScalingError::EmptyCluster),
        }
    }

    pub fn drain_parallel(self, workers: usize) -> Result<Vec<RouteDecision>, ScalingError> {
        let Self {
            tx,
            rx,
            ring,
            balancer,
            backends,
            ..
        } = self;
        // Giải phóng hoàn toàn đầu gửi để kênh đóng lại ngay sau khi hết hàng tồn.
        drop(tx);

        let worker_count = workers.max(1);
        let ring_ref = &ring;
        let balancer_ref = &balancer;
        let backends_ref = &backends;

        let per_worker: Vec<Result<Vec<RouteDecision>, ScalingError>> = thread::scope(|scope| {
            let mut handles = Vec::with_capacity(worker_count);
            for _ in 0..worker_count {
                let rx_handle = Arc::clone(&rx);
                handles.push(scope.spawn(move || {
                    let mut local = Vec::new();
                    loop {
                        let next_item = {
                            let guard = rx_handle.lock().expect("receiver mutex poisoned");
                            guard.recv()
                        };
                        let Ok(item) = next_item else {
                            break;
                        };
                        let cache_shard = ring_ref
                            .find_server(&item.cache_key)
                            .ok_or(ScalingError::EmptyCluster)?
                            .to_string();
                        let backend_server = {
                            let mut lb = balancer_ref.lock().expect("balancer mutex poisoned");
                            lb.pick(backends_ref)
                                .ok_or(ScalingError::EmptyCluster)?
                                .name
                                .clone()
                        };
                        local.push(RouteDecision {
                            client_id: item.client_id,
                            cache_key: item.cache_key,
                            cache_shard,
                            backend_server,
                        });
                    }
                    Ok(local)
                }));
            }
            handles
                .into_iter()
                .map(|h| h.join().expect("luồng công nhân không panic"))
                .collect()
        });

        let mut all = Vec::new();
        for res in per_worker {
            all.extend(res?);
        }
        Ok(all)
    }
}

#[test]
fn exercise_3_concurrent_gateway_enforces_rate_limit_backpressure_and_parallel_drain() {
    let clock = Arc::new(FakeClock::new(1_000));
    let mut ring = ConsistentHashRing::new(64).unwrap();
    ring.add_server("redis-1").unwrap();
    ring.add_server("redis-2").unwrap();

    let backends = vec![Server::new("api-1", 0, 1), Server::new("api-2", 0, 3)];
    let mut gw = ConcurrentGateway::new(
        Arc::clone(&clock),
        2, // mỗi client bùng nổ tối đa 2 yêu cầu
        1,
        3, // hàng đợi sync_channel chứa tối đa 3 việc
        ring,
        backends,
    )
    .unwrap();

    // Client-1 tiêu hết 2 token rồi bị RateLimited ở lần thứ 3
    assert!(gw.submit("c1", "k:1").is_ok());
    assert!(gw.submit("c1", "k:2").is_ok());
    assert!(matches!(
        gw.submit("c1", "k:3"),
        Err(ScalingError::RateLimited { .. })
    ));

    // Client-2 lấp nốt ô thứ 3 của sync_channel, rồi Client-3 bị xả tải Overloaded (3/3)
    assert!(gw.submit("c2", "k:4").is_ok());
    assert!(matches!(
        gw.submit("c3", "k:5"),
        Err(ScalingError::Overloaded { pending: 3, capacity: 3 })
    ));

    // Tua đồng hồ qua FakeClock: Client-1 hồi 1 token, nhưng kênh vẫn đầy 3/3 nên vẫn Overloaded!
    clock.advance_ms(1_000);
    assert!(matches!(
        gw.submit("c1", "k:6"),
        Err(ScalingError::Overloaded { pending: 3, capacity: 3 })
    ));

    // 4 luồng công nhân cùng rút và điều phối song song toàn bộ 3 việc hợp lệ
    let routed = gw.drain_parallel(4).unwrap();
    assert_eq!(routed.len(), 3);
}

fn main() -> Result<(), ScalingError> {
    let clock = Arc::new(FakeClock::new(0));
    let mut ring = ConsistentHashRing::new(50)?;
    ring.add_server("cache-1")?;
    ring.add_server("cache-2")?;
    let mut gw = ConcurrentGateway::new(
        clock,
        3,
        1,
        4,
        ring,
        vec![Server::new("web-1", 0, 1), Server::new("web-2", 0, 2)],
    )?;
    for i in 0..4 {
        gw.submit(&format!("tenant-{}", i % 2), &format!("item:{i}"))?;
    }
    let routed = gw.drain_parallel(2)?;
    assert_eq!(routed.len(), 4);
    println!("Bài tập 3 hoàn tất: điều phối đa luồng {} tác vụ qua sync_channel!", routed.len());
    Ok(())
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Martin Kleppmann — *Designing Data-Intensive Applications (DDIA)* (O'Reilly, 2017): Ch. 5–6 (Replication, Partitioning & Load Balancing).
2. David Karger et al. — *Consistent Hashing and Random Trees: Distributed Caching Protocols for Relieving Hot Spots* (ACM STOC, 1997).
3. Marc Brooker — *AWS Builders' Library: Timeouts, Retries, and Backoff with Jitter* & *Token Bucket Rate Limiting*.
