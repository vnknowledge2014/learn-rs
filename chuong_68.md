# Chương 68: Lập trình Game — Vòng Lặp, Vật Lý, Va Chạm & ECS (Game Development in Rust)

> **Phạm vi thực thi (Clean-Room vs Production):** Crate `code/ch68` dựng từ số không vòng lặp bước cố định (*fixed timestep*), bộ tích phân Symplectic Euler, SAT/Spatial Hash và lõi ECS hướng dữ liệu **thuần `std`** không mở cửa sổ đồ họa; sản phẩm game hoàn chỉnh dùng `Bevy` hoặc `wgpu`/`rapier` trên cùng các bất biến vật lý này.

## Giới thiệu & Mục tiêu học tập

Trong toàn bộ các loại phần mềm phổ thông mà người dùng cuối từng chạm tới, trò chơi điện tử thời gian thực đặt ra một bài toán kỹ thuật khắc nghiệt nhất về ngân sách thời gian. Một ứng dụng web phản hồi trong `80 mili-giây` thường được khen là mượt mà; trái lại, một trò chơi chạy ở `60 khung hình/giây` (*frames per second — fps*) chỉ có vỏn vẹn **`16,67 mili-giây`** cho mỗi chu kỳ để thu thập tín hiệu bàn phím/chuột, giải mã gói tin mạng, tích phân chuyển động vật lý cho hàng nghìn vật thể, phát hiện và tách va chạm, cập nhật trí tuệ nhân tạo, dựng lại cây cảnh và gửi lệnh vẽ xuống GPU qua tầng đồ họa ([Chương 63](./chuong_63.md)). Ở màn hình `144 Hz` hay kính thực tế ảo, ngân sách ấy co rút xuống chỉ còn **`6,94 mili-giây`** — và chỉ cần **một khung hình duy nhất** vượt ngưỡng (`frame hitch`), người chơi không chỉ nhìn thấy hình ảnh khựng lại trên màn hình mà còn *cảm nhận* độ trễ trực tiếp qua phản xạ tay-mắt.

Chính áp lực ngân sách từng mili-giây đó làm lộ ra sự khác biệt sâu sắc giữa ngôn ngữ có bộ dọn rác (*Garbage Collector — GC*) với Rust ([Chương 01](./chuong_01.md), [Chương 06](./chuong_06.md)). Trong các ngôn ngữ quản lý bộ nhớ bằng GC như C# (Unity trước kỷ nguyên Burst/DOTS), Java hay Go, chỉ một pha thu gom toàn bộ vùng nhớ tự do kéo dài `25–40 mili-giây` có thể nuốt trọn hai đến ba khung hình liên tiếp — tạo ra hiện tượng giật cục (*micro-stutter*) mà không biểu đồ tốc độ trung bình nào phản ánh hết được, bởi tốc độ khung hình trung bình vẫn báo `60 fps` trong khi phần trăm vị thứ `99` (*P99 frame time*) vọt lên gấp ba lần ngưỡng cho phép. Rust loại bỏ hoàn toàn biến số này ngay ở tầng thiết kế: không có bộ dọn rác chạy nền, bố cục dữ liệu kiểm soát chính xác tới từng byte trên ngăn xếp (*Stack*) và vùng nhớ tự do (*Heap* — [Chương 05](./chuong_05.md)), cùng quyền mượn độc quyền tĩnh giúp trình biên dịch tối ưu hóa vòng lặp tính toán dày đặc sát ngưỡng ngôn ngữ máy.

Tuy nhiên, tốc độ máy thuần túy chỉ giải quyết một nửa bài toán. Nửa còn lại — và cũng là nguồn gốc của hàng loạt lỗi kinh điển trong lịch sử ngành công nghiệp game — nằm ở **tính tất định số học, kiến trúc dữ liệu thân thiện với bộ nhớ đệm CPU và sự tách bạch giữa mô phỏng với hiển thị**. Suốt nhiều thập kỷ, những sai lầm tưởng chừng nhỏ nhặt trong vòng lặp thời gian, bộ tích phân vật lý và cấu trúc hướng đối tượng đã gây ra hàng loạt sự cố nổi tiếng ngoài thực tế:

1. **Vật lý phụ thuộc tốc độ khung hình (*Frame-Rate-Dependent Physics*)**: Khi lập trình viên lấy thẳng khoảng thời gian giữa hai lần vẽ màn hình (`real_dt`) đưa vào phép tính vận tốc và trọng lực, trò chơi thực chất chạy các định luật vật lý khác nhau trên từng cấu hình máy. Kinh điển trong lịch sử game PC là bản phát hành *Dark Souls II* (`2014`) khi tăng từ `30 fps` lên `60 fps` đã vô tình khiến độ bền vũ khí sụt giảm **gấp đôi** vì phép trừ độ bền chạy theo từng khung hình vẽ khi lưỡi kiếm chạm xác địch; tương tự, *Need for Speed Rivals* (`2013`) phải khóa cứng `30 fps` vì mở khóa lên `60 fps` làm toàn bộ xe và đồng hồ thế giới chạy nhanh gấp đôi. Xa hơn nữa, trong *Quake III Arena*, sự kết hợp giữa bước thời gian phụ thuộc FPS và phép làm tròn vận tốc nguyên đã tạo ra các mốc "FPS ma thuật" (`125 fps`, `333 fps`) cho phép nhân vật nhảy cao hơn hẳn người chơi khác chỉ bằng cách chỉnh giới hạn tốc độ vẽ.
2. **Trôi sai số dấu phẩy động & Mất đồng bộ mạng Lockstep (*Float Accumulator Drift & Desync*)**: Với các trò chơi chiến thuật thời gian thực (*RTS*) dùng mô phỏng đồng bộ khóa bước (*deterministic lockstep* — chỉ gửi lệnh nhấn nút của người chơi qua mạng chứ không gửi toàn bộ tọa độ vật thể), hoặc các hệ thống ghi-phát lại (*replay*) trong game thể thao điện tử, hai máy khách chạy cùng chuỗi đầu vào bắt buộc phải sinh ra **từng bit trạng thái giống hệt nhau**. Thế nhưng biểu diễn dấu phẩy động nhị phân `f32` chuẩn IEEE 754 ([Chương 03](./chuong_03.md)) không thể lưu chính xác các phân số thập phân hay phân số có mẫu chứa thừa số `3` như `1.0 / 144.0` hay `1.0 / 60.0`. Như chương này sẽ chứng minh bằng phép đo thực nghiệm trong crate `ch68`, cộng dồn `144` lần giá trị `1.0f32 / 144.0f32` (`0x3be38e39`) không bao giờ cho ra `1.0` mà dừng ở **`0.9999982715`** (`0x3f7fffe3`) — khiến bộ tích lũy `60 Hz` **mất hẳn một bước vật lý mỗi giây** (`59` bước thay vì `60`)! Chỉ một bước vật lý bị nuốt mất là đủ làm toàn bộ phiên chơi mạng tách đôi hai thực tại khác nhau (*desync*).
3. **Xoắn ốc tử thần (*Spiral of Death*) & Bùng nổ năng lượng Euler tường minh (*Explicit Euler Energy Drift*)**: Khi hệ điều hành tạm dừng luồng game `500 ms` để biên dịch shader hoặc người chơi kéo cửa sổ, bộ tích lũy thời gian nhận một khoảng nợ `dt` khổng lồ. Nếu không đặt trần số bước vật lý tối đa mỗi khung hình, vòng lặp sẽ chạy bù hàng chục bước liên tiếp — khiến bản thân khung hình đó mất càng lâu hơn để hoàn thành, đẻ ra khoản nợ `dt` còn lớn hơn ở khung hình kế tiếp, nhấn chìm trò chơi vào vòng xoáy treo cứng vĩnh viễn. Trong cùng lúc đó, việc sử dụng **Euler tường minh** (*Explicit Euler*) cho các hệ lò xo, dây thừng, khớp ragdoll hay quỹ đạo lực hướng tâm sẽ liên tục bơm thêm năng lượng giả sau mỗi nhịp rời rạc, làm bán kính quay phình to cho tới khi toàn bộ hệ vật lý "nổ tung" văng khỏi màn hình.
4. **Thắt cổ chai $O(n^2)$ & Trượt bộ nhớ đệm CPU do Cây Kế thừa OOP (*Pointer Chasing & Cache Misses*)**: Mô hình lập trình hướng đối tượng truyền thống gắn dữ liệu lên từng thực thể thông qua cây kế thừa sâu (`GameObject -> Actor -> Enemy`) và cấp phát rời rạc từng đối tượng trên Heap. Khi CPU cần cập nhật vị trí cho `10.000` thực thể mỗi khung hình, bộ xử lý phải thực hiện hàng loạt thao tác truy đuổi con trỏ (*pointer chasing*) tới những vùng nhớ ngẫu nhiên. Trên kiến trúc CPU hiện đại ([Chương 01](./chuong_01.md), [Chương 26](./chuong_26.md)), một lần trượt bộ nhớ đệm xuống RAM chính tiêu tốn khoảng `~100 ns` (`~200–300` chu kỳ xung nhịp vô ích), trong khi một dòng đệm L1 (`cache line 64 byte`) nạp liên tiếp `8` tọa độ `Vec2` từ một mảng phẳng chỉ tốn `~1 ns`. Song song với nút thắt phần cứng, cây kế thừa còn trói buộc nhà thiết kế vào bài toán phân loại cứng nhắc — hễ cần thêm một "chiếc rương biết bay" vừa có tọa độ bay vừa mang hòm đồ nhưng không có thanh máu là toàn bộ cây lớp đứng hình.

Chương này xây dựng trọn vẹn **lõi thuần túy** của một động cơ game (*game engine*) hiện đại bằng **Rust 2024 thuần `std`** (`0` phụ thuộc ngoài, không mở cửa sổ, không gọi GPU, không phụ thuộc đồng hồ thời gian thực) trong crate [code/ch68/src/main.rs](./code/ch68/src/main.rs). Toàn bộ kiến trúc tuân thủ triệt để mẫu thiết kế **"Lõi hàm, vỏ mệnh lệnh"** (*Functional Core, Imperative Shell* — [Chương 20](./chuong_20.md)): toàn bộ toán vector, vòng lặp bước cố định chống trôi, hai bộ tích phân Euler, thuật toán va chạm AABB/hình tròn, lưới băm không gian và thế giới ECS đều nằm trong lõi thuần túy chạy kiểm thử tất định trong vài mili-giây (`30` unit tests), còn các framework như **Bevy**, **macroquad** hay **wgpu** chỉ đóng vai trò lớp vỏ ngoại vi đọc phím và vẽ điểm ảnh ra màn hình.

Kiến thức trong chương này kết nối trực tiếp với biểu diễn số thực và số nguyên ([Chương 03](./chuong_03.md)), ngăn xếp và vùng nhớ tự do ([Chương 05](./chuong_05.md)), quyền sở hữu và quy tắc mượn phân tách ([Chương 06](./chuong_06.md)–[Chương 07](./chuong_07.md)), giao ước toán tử `std::ops` ([Chương 12](./chuong_12.md)), hàm thuần túy ([Chương 13](./chuong_13.md)), thiết kế bất biến theo kiểu ([Chương 20](./chuong_20.md)), phân tích độ phức tạp từ $O(n^2)$ xuống gần $O(n)$ ([Chương 25](./chuong_25.md)), bộ nhớ liên tiếp và CPU cache ([Chương 26](./chuong_26.md)), bảng băm ([Chương 30](./chuong_30.md)), kiểm thử tất định và đối chứng oracle ([Chương 55](./chuong_55.md)), tầng đồ họa `wgpu` ([Chương 63](./chuong_63.md)), và tạo bước đệm tự nhiên sang mô phỏng đồng hồ ảo trong hệ thống giao dịch ở [Chương 69](./chuong_69.md) (mọi thuật ngữ chuẩn hóa Việt–Anh được tổng hợp tại [Bảng thuật ngữ](./GLOSSARY.md)).

Mục tiêu học tập của chương này:
- Cài đặt toán vector hai chiều an toàn chống NaN và dùng bình phương độ dài để tránh căn bậc hai.
- Thiết kế vòng lặp game bước cố định bằng số nguyên nano-giây để triệt tiêu trôi sai số dấu phẩy động.
- Phân tích sai số đối xứng và tính bảo toàn năng lượng giữa Euler tường minh với Euler nửa ẩn.
- Áp dụng định lý trục tách AABB và vector đẩy tối thiểu để giải quyết va chạm không xuyên tường.
- Triển khai băm không gian đa ô nhằm cắt giảm độ phức tạp thử va chạm từ bình phương xuống gần tuyến tính.
- Tổ chức thế giới trò chơi theo kiến trúc ECS hướng dữ liệu để tối ưu bộ nhớ đệm CPU.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Hãy hình dung toàn bộ kiến trúc một game engine hiện đại qua ba ẩn dụ cơ khí – vận hành ngoài đời thực: **nhịp tim vật lý tách khỏi máy quay phim**, **cách đẩy xích đu không làm nổ biên độ**, và **bảng tính Excel thay thế tủ hồ sơ nhân viên**.

```text
┌─────────────────────────────────────────────────────────────────────────────────────────────────┐
│        HÌNH TƯỢNG: NHỊP TIM VẬT LÝ, CÚ ĐẨY XÍCH ĐU & BẢNG TÍNH ECS HƯỚNG DỮ LIỆU                │
├─────────────────────────────────────────────────────────────────────────────────────────────────┤
│  1. VÒNG LẶP BƯỚC CỐ ĐỊNH = LÀM PHIM HOẠT HÌNH VỚI ĐỒNG HỒ BẤM GIỜ & ĐÈN CHIẾU ĐỘC LẬP          │
│                                                                                                 │
│  [X] CÁCH SAI: "máy quay chụp được bao nhiêu khung hình thì đẩy nhân vật bấy nhiêu lần"         │
│     • Máy mạnh 240 fps: mỗi bước nhỏ xíu, lực ma sát và nhảy tích lũy khác → nhảy cao 3 mét!    │
│     • Máy yếu   30 fps: bước nhảy quá dài → nhân vật lọt thẳng XUYÊN QUA SÀN TRƯỚC KHI CHECK!   │
│     → Cùng một trò chơi, hai bộ luật vật lý khác nhau tùy túi tiền người chơi.                  │
│                                                                                                 │
│  [OK] CÁCH ĐÚNG: TÁCH ĐỒNG HỒ VẬT LÝ (NHỊP TIM 60 Hz) KHỎI ĐỒNG HỒ HIỂN THỊ (30 / 144 / 240 Hz) │
│     • Vật lý: LUÔN chạy đúng 60 nhịp/giây, mỗi nhịp đúng `1/60` giây, không hơn không kém.      │
│     • Màn hình: vẽ nhanh chậm tùy phần cứng; giữa hai nhịp vật lý thì NỘI SUY (`lerp_factor`).  │
│     ┌──────── 1 khung hình trên màn hình 144 Hz (6,94 ms) ────────┐                             │
│     │  nội suy vị trí giữa trạng thái cũ & mới (0 bước vật lý)    │                             │
│     │  ░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░░ │                             │
│     └─────────────────────────────────────────────────────────────┘                             │
│     [!] "XOẮN ỐC TỬ THẦN": Máy treo 2 giây → nợ 120 bước vật lý → nếu chạy bù hết 120 bước thì  │
│       khung sau mất thêm 4 giây → nợ 240 bước → TREO CỨNG!                                      │
│       Giải pháp: Đặt trần `max_steps_per_frame = 5` và CẮT SẠCH phần nợ dư (`dropped = true`).  │
├─────────────────────────────────────────────────────────────────────────────────────────────────┤
│  2. HAI BỘ TÍCH PHÂN EULER = HAI CÁCH ĐẨY XÍCH ĐU TRÊN SÂN CHƠI                                 │
│                                                                                                 │
│  • Euler tường minh: Nhìn vận tốc CŨ để dời người đi một đoạn, RỒI mới cộng lực đẩy vào tay.    │
│    Khi xích đu quay tròn, vận tốc tiếp tuyến luôn đẩy lệch ra ngoài vòng tròn → bán kính phình  │
│    ra từng chút một, lâu dần xích đu BƠM NĂNG LƯỢNG bay vút khỏi khung!                         │
│  • Euler nửa ẩn (Symplectic): Đẩy lực để cập nhật vận tốc MỚI TRƯỚC, rồi mới dùng vận tốc MỚI   │
│    để bước đi → hai bước lệch hướng tự triệt tiêu lẫn nhau quanh quỹ đạo đúng!                  │
├─────────────────────────────────────────────────────────────────────────────────────────────────┤
│  3. ECS = TỪ "TỦ HỒ SƠ NHÂN VIÊN RỜI RẠC" SANG "BẢNG TÍNH EXCEL THEO CỘT"                       │
│                                                                                                 │
│  [X] KẾ THỪA OOP (cách cũ): Mỗi vật thể là một tập hồ sơ dày đặt ở một ngăn kéo ngẫu nhiên:     │
│     `class QuáiVật extends SinhVật extends VậtThểDiĐộng extends ĐốiTượngGame`                   │
│     Muốn cộng vị trí cho 10.000 quái? Phải chạy tới 10.000 ngăn kéo khác nhau (trượt cache!).   │
│     Rồi ngày mai đạo diễn bảo: "Tạo cái Rương biết bay". Rương có kế thừa `SinhVật` không?!     │
│                                                                                                 │
│  [OK] ECS (cách mới): Thực thể chỉ là SỐ THỨ TỰ DÒNG; mỗi thuộc tính là một CỘT MẢNG LIÊN TỤC!  │
│     Thực thể (ID) :   0      1      2      3      4                                             │
│     position      : [Vec2] [Vec2] [Vec2] [Vec2] [Vec2]  ← 8 Vec2 vừa khít 1 cache line 64 B!    │
│     velocity      : [Vec2] [Vec2]   —    [Vec2]   —                                             │
│     health        : [i32]    —    [i32]  [i32]  [i32]                                           │
│     "Rương biết bay" = gán ID mới + cột `position` + cột `velocity`, không cột `health`. Xong!  │
└─────────────────────────────────────────────────────────────────────────────────────────────────┘
```

Sức mạnh của bộ ba hình tượng này nằm ở tính thống nhất phần cứng: khi tách được *thời gian mô phỏng* khỏi *tần số vẽ màn hình*, chọn được *bộ tích phân bảo toàn năng lượng*, và xếp dữ liệu thành *cột phẳng thân thiện với bộ nhớ đệm*, bạn đã giải quyết xong bốn trong năm nguyên nhân gốc rễ làm sụp đổ các engine game tự viết. Phần còn lại là dùng hình học va chạm và cấu trúc phân hoạch không gian để giữ chi phí tính toán ở mức gần tuyến tính khi thế giới phình to lên hàng nghìn thực thể.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Toán Vector 2D, Tối ưu Hóa Hot-Loop & Quy tắc Đóng gói `Copy`

Mọi đại lượng không gian trong game — tọa độ vị trí (`position`), vector vận tốc (`velocity`), gia tốc trọng trường (`accel`), pháp tuyến bề mặt (`normal`) hay vector đẩy tách va chạm (`MTV`) — đều xoay quanh một kiểu dữ liệu cốt lõi là `Vec2` gồm hai trường `x: f32` và `y: f32`. Dù cấu trúc trông tối giản, việc thiết kế `Vec2` không cẩn thận sẽ lập tức tạo ra hai thảm họa thầm lặng: **lãng phí chu kỳ CPU vào phép căn bậc hai** và **lây lan giá trị `NaN` làm sụp đổ toàn bộ thế giới vật lý**.

Trước hết, xét phép tính khoảng cách. Để biết hai vòng tròn có tâm $A$ và $B$, bán kính $r_A$ và $r_B$ có chạm nhau hay không, công thức toán học tự nhiên là $\sqrt{(A_x - B_x)^2 + (A_y - B_y)^2} \le r_A + r_B$. Nhưng ở mức vi kiến trúc CPU, phép `sqrt()` là một chỉ thị tốn kém hơn nhiều so với phép nhân và phép cộng (`fadd`/`fmul`), đồng thời cản trở trình biên dịch gộp vòng lặp SIMD ([Chương 80](./chuong_80.md)) nếu gọi hàng chục nghìn lần trong mỗi bước va chạm. Vì hàm bình phương $f(d) = d^2$ là hàm đồng biến nghiêm ngặt trên miền số không âm ($d \ge 0$), bất đẳng thức trên hoàn toàn tương đương về mặt toán học với:

$$\|A - B\|^2 = (A_x - B_x)^2 + (A_y - B_y)^2 \le (r_A + r_B)^2$$

Đó là lý do `Vec2::length_squared()` (`self.dot(self)`) luôn được tách riêng khỏi `Vec2::length()`, và hàm `circles_intersect` chỉ cần vài phép trừ, nhân và cộng — không một lần chạm vào `sqrt()`. Tương tự, `normalize()` là con dao hai lưỡi: nếu hai nhân vật đứng trùng tâm nhau khiến vector hiệu bằng `(0.0, 0.0)`, phép chia trực tiếp cho `self.length()` sẽ sinh ra `0.0 / 0.0 = NaN` (hoặc `1.0 / 0.0 = inf`). Một khi một tọa độ `position.x` biến thành `NaN`, theo chuẩn IEEE 754 mọi phép so sánh va chạm `NaN <= other.max.x` đều trả về `false`, mọi phép cộng vào vận tốc đều trả về `NaN`, và chỉ sau vài khung hình, toàn bộ chuỗi hệ thống vật lý dính hiệu ứng lây nhiễm biến sạch thực thể khỏi bản đồ. Hàm `Vec2::normalize()` trong `ch68` chặn đứng kịch bản này bằng ngưỡng epsilon **`if d < 1e-6 { Vec2::ZERO } else { self * (1.0 / d) }`**, biến một phép toán từng phần nguy hiểm thành một hàm toàn phần an toàn ([Chương 13](./chuong_13.md)).

Hai phép toán vector còn lại đóng vai trò cầu nối giữa vật lý và hình ảnh:
- **Nội suy tuyến tính (`lerp`)**: Tính $\text{lerp}(a, b, t) = a + (b - a) \cdot t$ với hệ số $t \in [0, 1)$. Khi trò chơi lưu lại trạng thái trước (`prev_pos`) và trạng thái hiện tại (`curr_pos`) của mỗi bước vật lý `60 Hz`, màn hình `144 Hz` dùng `lerp_factor` từ đồng hồ khung hình để vẽ nhân vật ở vị trí chuyển tiếp mượt mà giữa hai bước mô phỏng rời rạc, loại bỏ cảm giác rung hình (*judder*) khi tần số vẽ không chia hết cho tần số vật lý.
- **Phản xạ đàn hồi quanh pháp tuyến (`reflect`)**: Khi một quả bóng có vector vận tốc $v$ va vào bề mặt phẳng có vector pháp tuyến đơn vị $n$ (đã được chuẩn hóa `n = normal.normalize()`), thành phần vận tốc song song với mặt tường không đổi, trong khi thành phần chiếu lên pháp tuyến $n$ phải đảo dấu hai lần để bật ngược trở lại:

$$v_{\text{out}} = v - 2 (v \cdot n)\, n$$

Về mặt bố cục bộ nhớ và quyền sở hữu trong Rust ([Chương 06](./chuong_06.md), [Chương 12](./chuong_12.md)), `Vec2` cài đặt đồng thời `Copy` và `Clone`, cùng bốn trait toán tử `Add`, `Sub`, `Mul<f32>` và `Neg` từ `std::ops` để biểu thức vật lý đọc tự nhiên như công thức sách giáo khoa (`p + v * dt`). Sơ đồ bộ nhớ kiểu Aquascope dưới đây cho thấy vì sao gắn `Copy` cho `Vec2` vừa an toàn tuyệt đối vừa đạt mật độ bộ nhớ tối ưu:

```text
BỐ CỤC BỘ NHỚ & QUYỀN SỞ HỮU [R W O] CỦA `Vec2` (`8` BYTE TRÊN NGĂN XẾP — ZERO HEAP)
───────────────────────────────────────────────────────────────────────────────────────────────

  Stack Frame của `explicit_euler_step`:
  ┌───────────────┬───────────────┐
  │ b.position.x  │ b.position.y  │   ← 4 byte + 4 byte = 8 byte liên tục (căn lề 4 byte)
  │    f32        │    f32        │     8 giá trị `Vec2` xếp nối tiếp nằm GỌN TRONG 1 CACHE LINE
  └───────────────┴───────────────┘     64 byte của L1 CPU! Không con trỏ Heap, không Drop!

  So sánh quyền sở hữu khi truyền vào biểu thức `v.dot(v)` hoặc `a + b * dt`:
  • Kiểu `Vec2` có `#[derive(Copy, Clone)]`:
      let v = Vec2::new(3.0, 4.0);      // v nắm quyền [R - O] trên 8 byte thanh ghi / Stack
      let d = v.dot(v);                 // sao chép bitwise 8 byte cho cả `self` và `k`
                                        // v VẪN CÒN NGUYÊN QUYỀN [R - O] sau biểu thức!
  • Nếu QUÊN `#[derive(Copy)]`:
      let v = NonCopyVec2 { x: 3.0, y: 4.0 };
      dot_non_copy(v, v);               // ❌ COMPILE ERROR E0382: `v` bị move vào tham số thứ nhất,
                                        //    đến tham số thứ hai thì mất quyền sở hữu!
```

---

### 2. Vòng Lặp Game Bước Cố Định, Cạm Bẫy Trôi IEEE 754 `f32` & Đồng Hồ Nano-Giây

Nguyên tắc bất khả xâm phạm đầu tiên của kỹ thuật lập trình game là **tách rời bước thời gian mô phỏng vật lý ($\Delta t_{\text{fixed}}$) khỏi chu kỳ vẽ khung hình của màn hình ($\Delta t_{\text{render}}$)**. Thuật toán tích lũy kinh điển được Glenn Fiedler hệ thống hóa trong bài viết *Fix Your Timestep* hoạt động theo cơ chế thùng chứa thời gian: mỗi khi màn hình hoàn tất một vòng lặp vẽ hết `real_dt` giây, ta đổ `real_dt` vào bộ tích lũy `accumulated`; chừng nào thùng chứa còn đủ một bước chuẩn `fixed_step` (ví dụ `1/60` giây), ta múc ra đúng `fixed_step` để đẩy mô phỏng vật lý tiến lên một nhịp nguyên vẹn; phần thời gian dư còn sót lại trong thùng ($0 \le \text{accumulated} < \text{fixed\_step}$) chia cho `fixed_step` chính là hệ số `lerp_factor` $\in [0, 1)$ dùng để nội suy vị trí hiển thị.

Thế nhưng, ngay ở bước đơn giản nhất là cộng dồn `accumulated += real_dt`, phần lớn lập trình viên mới đều sập vào **hai cạm bẫy kỹ thuật cực kỳ nguy hiểm**:

**Cạm bẫy 1 — Xoắn ốc tử thần (*Spiral of Death*)**: Giả sử CPU bỗng dưng khựng lại `2,0` giây (ví dụ do máy tính chuyển sang tác vụ nền hoặc người chơi tạm dừng khi tải tài nguyên). Khi game tỉnh dậy, `accumulated` nhận tới `2,0` giây — tương đương **`120` bước vật lý** phải chạy bù ngay lập tức. Giả sử một bước vật lý tốn `10 ms`: việc chạy bù `120` bước sẽ khiến khung hình tiếp theo mất tới `1,2` giây để hoàn thành, đẻ ra thêm `72` bước nợ mới, rồi `43` bước, rồi lại tràn ngược trở lại thành một vòng lặp vô tận không bao giờ đuổi kịp đồng hồ thực! Cấu trúc `Accumulator` trong `ch68` khóa chặt vòng lặp bằng ngưỡng **`max_steps_per_frame = 5`**: nếu sau `5` bước vật lý mà phần dư `accumulated >= fixed_step` vẫn còn nợ, hệ thống bật cờ `steps_dropped = true` và **xóa sạch phần dư (`accumulated = 0.0`)**. Điều này bảo đảm trò chơi chấp nhận chạy chậm lại tạm thời (*slow-motion* cục bộ) chứ tuyệt đối không treo cứng và không mang món nợ quá khứ sang phá hỏng các khung hình tiếp theo.

**Cạm bẫy 2 — Trôi sai số nhị phân `f32` và bẫy chia nguyên cắt cụt**: Đây là phát hiện định lượng cốt lõi mà bộ kiểm thử trong `ch68` phơi bày trực diện. Với tần số quét màn hình phổ biến là **`144 Hz`**, thời gian mỗi khung hình là $\frac{1}{144}$ giây. Trong hệ thập phân lẫn nhị phân IEEE 754 `f32` (với `23` bit định trị tường minh), $1/144$ là số vô hạn tuần hoàn. Khi làm tròn về `f32`, hằng số `1.0f32 / 144.0f32` mang biểu diễn nhị phân `0x3be38e39`, tương ứng với giá trị gần đúng **`0.0069444445`**. Sau đúng `144` khung hình của một giây thời gian thực, phép cộng lặp lại `acc.advance(1.0 / 144.0)` bị lệch dần bởi làm tròn liên tiếp và dừng ở tổng **`0.9999982715`** (`0x3f7fffe3`) — **nhỏ hơn `1.0`**. Trong khi đó `fixed_step = 1.0f32 / 60.0f32` (`0.016666668`) nhân lên `60` lần cần đạt ngưỡng gần `1.00000008`. Kết quả không thể chối cãi được test `f32_accumulator_drifts` xác nhận: sau một giây chạy ở `144 fps`, `Accumulator` chỉ thực thi đúng **`59` bước vật lý thay vì `60`**!

Để khắc phục triệt để, ta chuyển sang **`IntegerAccumulator`** đếm bằng số nguyên không dấu `u64` theo đơn vị **nano-giây** (`step_nanos = 1_000_000_000 / 60 = 16_666_666 ns`). Nhưng ngay cả khi dùng `u64`, nếu bạn ngây thơ truyền vào một hằng số đã chia sẵn `1_000_000_000 / 144 = 6_944_444 ns` mỗi khung hình thì phép chia nguyên bị **cắt cụt phần dư `0.444... ns`**: sau `144` khung hình, tổng thời gian thu được là `144 × 6_944_444 = 999_999_936 ns` — **hụt mất `64 ns`** so với một giây (`1_000_000_000 ns`)! Phương pháp chuẩn công nghiệp mà `IntegerAccumulator` áp dụng là lấy delta bằng **hiệu của hai mốc đồng hồ tuyệt đối (`timestamp(i) - timestamp(i - 1)`)**: từng khung hình cá lẻ có thể dao động giữa `6_944_444 ns` và `6_944_445 ns`, nhưng tổng cộng của chúng luôn khớp khít tuyệt đối đến từng nano-giây với đồng hồ thật, bảo đảm chính xác `60` bước vật lý ở mọi tần số `30`, `60`, `144` hay `240 fps`!

```text
DẤU VẾT THỰC THI: `Accumulator` (f32 TRÔI MẤT BƯỚC) VS `IntegerAccumulator` (u64 CHỐNG TRÔI)
───────────────────────────────────────────────────────────────────────────────────────────────
  Kịch bản kiểm chứng: 1 giây thời gian thực ở màn hình 144 Hz, đồng hồ vật lý 60 Hz

  [A] Bộ tích lũy `f32` (`Accumulator::new(60.0)`):
      • dt = 1.0f32 / 144.0f32 = 0.0069444445 (bits: 0x3be38e39)
      • Khung #1..#143: cộng dồn `accumulated += dt`, mỗi lần >= 0.016666668 trừ đi 1 bước.
      • Tổng tích lũy sau 144 lần cộng: 0.9999982715 (bits: 0x3f7fffe3) < 1.0!
      • Kết quả tại khung #144: thiếu vài phần triệu giây để kích hoạt bước thứ 60!
      • Tổng bước vật lý thực thi:  59 bước 💥 (MẤT 1 BƯỚC MỖI GIÂY → DESYNC LOCKSTEP & REPLAY!)

  [B] Bộ tích lũy `u64` với hằng số chia sẵn `delta = 1_000_000_000 / 144 = 6_944_444 ns`:
      • 144 × 6_944_444 = 999_999_936 ns (hụt mất 64 ns) → sai số tích lũy vẫn tồn tại!

  [C] Bộ tích lũy `u64` với HIỆU HAI MỐC TUYỆT ĐỐI (`timestamp(i) - timestamp(i - 1)`):
      • timestamp(i) = i * 1_000_000_000 / 144
      • Khung #1: 6_944_444 - 0           = 6_944_444 ns
      • Khung #2: 13_888_888 - 6_944_444  = 6_944_444 ns
      • Khung #3: 20_833_333 - 13_888_888 = 6_944_445 ns  (tự bù 1 ns phần dư!)
      • ...
      • Khung #144: timestamp(144) = 1_000_000_000 ns → tổng delta = ĐÚNG 1_000_000_000 ns!
      • Tổng bước vật lý thực thi:  60 bước ✅ (CHÍNH XÁC TUYỆT ĐỐI TẠI 30, 60, 144, 240 FPS!)
```

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Hãy tự kiểm tra hiểu biết của bạn về cơ chế vòng lặp game qua ba câu hỏi sau trước khi mở phân tích:

1. Nếu ta bỏ điều kiện `num_steps < self.max_steps_per_frame` và không đặt `self.accumulated = 0.0` khi `dropped == true`, chuyện gì xảy ra khi máy người chơi vừa trải qua một cú khựng `2` giây ở một cảnh game nặng nơi mỗi bước vật lý tốn `20 ms`?
2. Trong `IntegerAccumulator`, tại sao giá trị `step_nanos = 1_000_000_000 / 60 = 16_666_666 ns` bị làm tròn xuống mất `0,666... ns` mỗi bước (tổng `40 ns` sau `60` bước) mà vẫn thực thi đủ `60` bước khi tổng `delta_ns = 1_000_000_000`? Điều gì xảy ra nếu ta thử với mô phỏng kéo dài `100.000` giây?
3. Giả sử một game chạy vật lý ở `60 Hz` nhưng màn hình chạy ở `144 Hz`. Nếu ở bước vẽ hình ta dùng thẳng `body.position` mà **bỏ qua** phép nội suy `prev_pos.lerp(curr_pos, clock.lerp_factor)`, người chơi sẽ quan sát thấy hiện tượng gì trên màn hình?

- **Phân tích**:
  1. Cú khựng `2` giây tích lũy `120` bước vật lý cần chạy bù. Vì mỗi bước mất `20 ms`, chỉ riêng việc chạy bù `120` bước tốn `120 × 20 ms = 2.400 ms` (`2,4` giây)! Đến khi khung hình đó vẽ xong, đồng hồ thực lại trôi qua thêm `2,4` giây nữa → đòi `144` bước bù tiếp theo → mất `2,88` giây → **Xoắn ốc tử thần (*Spiral of Death*)** làm trò chơi treo cứng mãi mãi. Đặt trần `max_steps_per_frame = 5` và cắt phần nợ dư bảo đảm khung hình chỉ tốn tối đa `100 ms` cho vật lý rồi phục hồi tức thì ở khung sau.
  2. Sau `60` bước, `60 × 16_666_666 = 999_999_960 ns <= 1_000_000_000 ns`, nên trong `1` giây chắc chắn chạy đủ `60` bước (thậm chí dư `40 ns` nằm trong bộ tích lũy). Tuy nhiên, sau khoảng `416.667` giây (`40 ns × 416.667 ≈ 16.666.666 ns`), phần dư `40 ns/giây` đó sẽ tích đủ thành **1 bước vật lý thừa**! Với game chạy nhiều ngày hoặc mô phỏng tuyệt đối chính xác mọi bội số, engine sản xuất chọn tần số chia hết `10^9` (như `50 Hz`, `100 Hz`, `125 Hz`) hoặc dùng phân số hữu tỷ nguyên `ticks_per_second` (`u128` tick đếm) thay vì chia lấy nguyên `10^9 / 60`.
  3. Vì `144` không phải bội số của `60`, chuỗi số bước vật lý chạy qua từng khung vẽ `144 Hz` lặp lại chu kỳ `0, 0, 1, 0, 1, ...` (`2` rồi `3` khung vẽ mới có `1` lần cập nhật vị trí). Nếu không nội suy theo `lerp_factor`, một vật thể chuyển động đều sẽ đứng yên `2` khung liên tiếp rồi đột ngột nhảy cóc vào khung thứ `3` — tạo hiệu ứng giật nhịp (*micro-stutter* hoặc *judder*) thấy rõ bằng mắt thường dù tốc độ khung hình vẫn là `144 fps`!
</details>

---

### 3. Giải Tích Số trong Vật Lý Game: Euler Tường Minh vs Euler Nửa Ẩn (`Symplectic Euler`)

Khi đồng hồ cố định đã cấp cho ta một bước thời gian $\Delta t$ bất biến, nhiệm vụ tiếp theo của bộ giải vật lý (*physics integrator*) là giải hệ phương trình vi phân cấp hai của định luật II Newton:

$$\frac{d\mathbf{x}}{dt} = \mathbf{v}, \qquad \frac{d\mathbf{v}}{dt} = \mathbf{a}(\mathbf{x}, \mathbf{v}, t) = \frac{\mathbf{F}}{m}$$

Trong thực hành lập trình game, hai bộ tích phân đơn giản nhất chỉ khác nhau **duy nhất ở thứ tự thực thi hai dòng lệnh**:

```rust
// Euler tường minh (Explicit / Forward Euler): dùng vận tốc CŨ để dời vị trí
let pos_next = b.position + b.velocity * dt;
let vel_next = b.velocity + accel * dt;

// Euler nửa ẩn (Semi-Implicit / Symplectic Euler): tính vận tốc MỚI trước, rồi dùng vận tốc MỚI dời vị trí
let vel_next = b.velocity + accel * dt;
let pos_next = b.position + vel_next * dt;
```

Trên hàng trăm bài blog và diễn đàn lập trình game, người ta thường lặp lại một câu truyền miệng thiếu chính xác: *"Hãy dùng Euler nửa ẩn vì nó chính xác hơn Euler tường minh."* Bộ kiểm thử trong crate `ch68` chứng minh điều này **sai hoàn toàn về mặt giải tích đối với gia tốc không đổi**. Hãy xét bài toán kinh điển: một vật rơi tự do từ độ cao $y_0 = 100\,\text{m}$ với vận tốc đầu $v_0 = 0$ dưới gia tốc trọng trường không đổi $g = -9{,}81\,\text{m/s}^2$ trong thời gian $T = 1\,\text{s}$ chia thành $n = 60$ bước ($\Delta t = 1/60$). Nghiệm giải tích liên tục là $y(T) = 100 + \frac{1}{2} g T^2 = 95{,}095001\,\text{m}$.

Khi tính tổng chuỗi số học rời rạc sau $n$ bước với $\Delta t = T / n$:
- Với **Euler tường minh**, vận tốc ở bước $k$ là $v_k = k \cdot g\Delta t$, nên tổng quãng đường là $\sum_{k=0}^{n-1} k g \Delta t^2 = \frac{n(n-1)}{2} g \Delta t^2 = \frac{1}{2} g T^2 - \frac{1}{2} g \Delta t T$. Do $g < 0$, độ cao thu được là **`95,176743 m`** — lệch lên trên đúng **`+0,081741 m`** (vật rơi *chậm hơn* thực tế).
- Với **Euler nửa ẩn**, vận tốc được cộng trước ở mỗi bước nên tổng quãng đường là $\sum_{k=1}^{n} k g \Delta t^2 = \frac{n(n+1)}{2} g \Delta t^2 = \frac{1}{2} g T^2 + \frac{1}{2} g \Delta t T$. Độ cao thu được là **`95,013245 m`** — lệch xuống dưới đúng **`-0,081757 m`** (vật rơi *nhanh hơn* thực tế).

Hai bộ tích phân đều chỉ đạt độ chính xác bậc một $O(\Delta t)$ và sai lệch với độ lớn **giống hệt nhau về hai phía ngược dấu** ($\pm \frac{1}{2} \lvert g \rvert \Delta t \, T \approx 0{,}08175\,\text{m}$)! Nếu chỉ muốn vật rơi tự do với gia tốc hằng đạt độ chính xác tuyệt đối bậc không sai số, phương pháp đúng là tích phân giải tích chính xác hoặc **Velocity Verlet** bậc hai: $x_{n+1} = x_n + v_n \Delta t + \frac{1}{2} a_n \Delta t^2$.

Vậy **lý do thực sự** khiến gần như mọi động cơ vật lý game từ Box2D, Bullet, Rapier đến PhysX đều chọn **Euler nửa ẩn** là gì? Câu trả lời nằm ở **tính chất bảo toàn cấu trúc hình học symplectic trên hệ dao động và hệ lực bảo toàn**. Hãy xét một bài toán có lực phụ thuộc vào vị trí: chuyển động tròn dưới lực hướng tâm $a(\mathbf{x}) = -\hat{\mathbf{x}}$ (hoặc con lắc, lò xo Hooke $F = -k x$, dây thừng, mô phỏng vải). Trong không gian pha $(x, v)$ của cơ học Hamilton, phép biến đổi một bước của Euler tường minh và Euler nửa ẩn có định thức ma trận Jacobi hoàn toàn khác nhau:

$$\mathbf{J}_{\text{explicit}} = \begin{pmatrix} 1 & \Delta t \\ -k\,\Delta t & 1 \end{pmatrix} \implies \det \mathbf{J}_{\text{explicit}} = 1 + k\,\Delta t^2 > 1$$

$$\mathbf{J}_{\text{semi-implicit}} = \begin{pmatrix} 1 & \Delta t \\ -k\,\Delta t & 1 - k\,\Delta t^2 \end{pmatrix} \implies \det \mathbf{J}_{\text{semi-implicit}} = 1 \text{ (bảo toàn diện tích pha!)}$$

Hệ quả vật lý hiện lên rõ ràng qua phép đo trực tiếp `1.000` bước chuyển động tròn ($\Delta t = 0{,}01$, khởi điểm $r_0 = 1{,}0$, $v_0 = 1{,}0$, cơ năng chuẩn $E_0 = \frac{1}{2} v^2 + r = 1{,}500000$):

```text
SO SÁNH QUỸ ĐẠO TRÒN 1.000 BƯỚC (dt = 0.01): BƠM NĂNG LƯỢNG VS BẢO TOÀN SYMPLECTIC
───────────────────────────────────────────────────────────────────────────────────────────────

  Số bước      Euler Tường Minh (`explicit_euler_step`)    Euler Nửa Ẩn (`semi_implicit_euler_step`)
  ─────────    ────────────────────────────────────────    ─────────────────────────────────────────
  Bước    0:   r = 1.000000  |  E = 1.500000               r = 1.000000  |  E = 1.500000
  Bước  100:   r = 1.005707  |  E = 1.510010  (+0.67%)     r = 0.997168  |  E = 1.500029  (dao động)
  Bước  500:   r = 1.032596  |  E = 1.550015  (+3.33%)     r = 0.998032  |  E = 1.500042  (ổn định!)
  Bước 1000:   r = 1.067644  |  E = 1.600012  (+6.67% 💥)  r = 1.002897  |  E = 1.500023  (dao động)

  Biên độ bán kính suốt 1.000 bước:
  • Tường minh : phình liên tục không chặn → xoắn ốc văng ra xa khỏi tâm!
  • Nửa ẩn     : giữ chặt trong dải [0.997126, 1.002901] — không bao giờ nổ tung!
```

Dù phương pháp Runge–Kutta bậc 4 (**RK4**) có sai số cục bộ cực nhỏ $O(\Delta t^4)$, nó đòi hỏi đánh giá hàm lực **4 lần mỗi bước** (quá đắt khi có hàng nghìn ràng buộc va chạm) và bản thân RK4 chuẩn cũng không phải bộ tích phân symplectic khi chạy dài hạn mà không có hệ số hiệu chỉnh. Euler nửa ẩn chỉ tốn **đúng 1 lần tính lực mỗi bước**, giữ nguyên độ phức tạp tối thiểu nhưng bảo toàn gần như nguyên vẹn biên độ cơ năng của mọi lò xo, khớp nối và quỹ đạo trong game.

---

### 4. Hình Học Va Chạm, Định Lý Trục Tách (SAT), Vector Đẩy Tối Thiểu & Băm Không Gian

Sau khi bộ tích phân dịch chuyển vật thể đến vị trí mới, động cơ vật lý phải trả lời hai câu hỏi liên tiếp trong đúng vài mili-giây: *những cặp vật thể nào đang cắt nhau?* (phát hiện va chạm — *collision detection*) và *đẩy chúng tách ra hướng nào mà không làm kẹt nhân vật?* (giải quyết va chạm — *collision resolution*). Với một thế giới có $n$ vật thể, việc kiểm tra mọi cặp rời rạc đòi hỏi $\frac{n(n-1)}{2}$ phép thử mỗi bước: ở $n = 400$, con số đó đã là **`79.800` phép thử**, và ở $n = 1.000$ lên tới **`499.500` phép thử/bước** — tức gần **`30` triệu phép thử mỗi giây** ở tần số `60 Hz`!

Để không đốt cháy CPU vô ích, mọi engine va chạm chia bài toán thành hai pha rõ rệt: **Pha rộng (*Broad-Phase*)** dùng cấu trúc phân hoạch không gian rẻ tiền như **Lưới băm không gian (`SpatialHash`)** để loại bỏ tức thì hơn `98%` các cặp ở xa nhau, và **Pha hẹp (*Narrow-Phase*)** chạy phép kiểm tra hình học chính xác trên số ít cặp ứng viên còn lại.

Ở Pha hẹp, nền tảng của va chạm 2D và 3D là **Định lý Trục Tách (*Separating Axis Theorem — SAT*)**: *hai hình lồi đóng không giao nhau khi và chỉ khi tồn tại ít nhất một trục tọa độ sao cho hình chiếu của hai hình trên trục đó không chồng lấn lên nhau*. Đối với **Hộp bao thẳng trục (*Axis-Aligned Bounding Box — AABB*)**, các cạnh của mọi hộp đều song song với hai trục tọa độ $X$ và $Y$, nên số trục cần kiểm tra giảm từ vô hạn xuống còn **đúng hai trục** với `4` phép so sánh đơn giản trong `Aabb::intersects`:

```rust
self.min.x <= other.max.x
    && self.max.x >= other.min.x
    && self.min.y <= other.max.y
    && self.max.y >= other.min.y
```

Khi `Aabb::intersects` trả về `true`, ta cần **Vector Đẩy Tối Thiểu (*Minimum Translation Vector — MTV*)** để tách hai hộp vừa đủ sao cho chúng chỉ còn tiếp xúc biên chứ không chồng lên nhau. Trong `Aabb::min_translation`, ta tính độ chồng lấn dọc theo từng trục:

$$\text{overlap}_x = \min(\text{self.max.x} - \text{other.min.x},\; \text{other.max.x} - \text{self.min.x})$$
$$\text{overlap}_y = \min(\text{self.max.y} - \text{other.min.y},\; \text{other.max.y} - \text{self.min.y})$$

Nguyên lý thiết kế cốt lõi là **luôn chọn trục có độ chồng lấn nhỏ nhất** (`overlap_x < overlap_y`) và lấy dấu đẩy dựa theo vị trí tương đối giữa hai tâm (`self.center() < other.center() -> -1.0`). Trực giác vật lý rất rõ ràng: nếu nhân vật đang chạy trên mặt sàn rộng `100` pixel mà bước tích phân tiếp theo khiến bàn chân lún sâu vào sàn `2` pixel trong khi chồng theo phương ngang với sàn tới `48` pixel, trục chồng lấn nhỏ hơn là trục $Y$ (`2 < 48`). Đẩy theo trục $Y$ trả nhân vật đứng ngay ngắn lại mặt sàn; ngược lại, nếu chọn nhầm trục hoặc đẩy sai chiều, nhân vật sẽ bị bắn ngang văng ra rìa bản đồ một cách vô lý! Lưu ý thực hành kèm theo: sau khi áp dụng MTV để sửa `position`, bạn cũng phải đặt thành phần vận tốc dọc theo trục MTV về `0` (hoặc phản xạ nếu đàn hồi), nếu không ở bước tiếp theo trọng lực hoặc vận tốc cũ lại đẩy vật thể lún vào tường lần nữa tạo ra hiện tượng **rung lắc tại chỗ (*jitter*)**.

Ở Pha rộng, **`SpatialHash`** trong `ch68` chia mặt phẳng vô hạn thành lưới các ô vuông cạnh `cell_size`. Mỗi ô được định danh bằng cặp tọa độ nguyên `(i32, i32)` tính bởi `(p.x / cell_size).floor() as i32` và lưu trong `HashMap<(i32, i32), Vec<usize>>`. Một thuật toán băm không gian đúng bắt buộc phải giữ vững **ba bất biến sống còn**:

1. **Đăng ký đa ô (*Multi-cell Registration*)**: Một sai lầm kinh điển là chỉ ném vật thể vào một ô duy nhất chứa tọa độ tâm của nó. Khi một bức tường hoặc con trùm khổng lồ (như hộp bán kính `25.0` phủ `10×10` ô trong bài kiểm thử `spatial_hash_catches_multi_cell_bodies`) chạm vào các vật nhỏ ở rìa, tâm của chúng nằm ở những ô cách xa nhau hàng chục đơn vị và va chạm sẽ biến mất hoàn toàn! `SpatialHash::rebuild` khắc phục bằng cách lặp kín hình chữ nhật ô từ `cell_of(h.min)` tới `cell_of(h.max)`, ghi chỉ số vật thể vào **tất cả** các ô mà hình bao chạm tới.
2. **Chuẩn hóa cặp & Khử trùng lặp tất định**: Hai vật cùng nằm vắt ngang qua ba ô chung sẽ xuất hiện tới `3` lần trong danh sách ứng viên; tệ hơn, bảng `HashMap` của `std` trong Rust dùng hạt giống băm ngẫu nhiên (*RandomState* — [Chương 30](./chuong_30.md)) nên thứ tự duyệt `self.cells.values()` đổi ngẫu nhiên giữa các lần chạy! Nếu để lọt thứ tự ngẫu nhiên hoặc cặp trùng lặp ra ngoài, nhân vật sẽ nhận sát thương `3` lần cho một cú chạm và bản phát lại (*replay*) sẽ hỏng hoàn toàn. Hàm `candidate_pairs` giải quyết dứt điểm bằng ba bước: chuẩn hóa chiều `(a.min(b), a.max(b))`, sắp xếp `pairs.sort_unstable()`, rồi gọi `pairs.dedup()`.
3. **Bất biến Oracle & Đường cong chữ U của kích thước ô (`cell_size`)**: Nguyên tắc vàng của mọi cấu trúc tăng tốc không gian là **tăng tốc không bao giờ được phép làm thay đổi kết quả ngữ nghĩa** (`grid_pairs(boxes, s).0 == brute_force_pairs(boxes)` với mọi `s > 0`). Tuy nhiên hiệu năng lại nhạy cảm rất mạnh với `cell_size` theo hình chữ U — minh chứng bằng số đo thực nghiệm trên `400` hộp kích thước `2,4 × 2,4` đặt cách nhau mỗi `5,0` đơn vị trong `ch68`:

| Kích thước ô (`cell_size`) | Số ô `HashMap` cấp phát | Tổng lượt ghi đa ô | Số cặp thô sinh ra | Số cặp ứng viên sau `dedup` | Phân tích đánh đổi hiệu năng |
|---|---:|---:|---:|---:|---|
| **`1,0`** (quá nhỏ, `0,4×` kích thước vật) | `6.400` | `6.400` | `0` | `0` | Nổ tung bảng băm! Mỗi vật bị nhân bản vào `16` ô, tốn RAM và thời gian `HashMap` khổng lồ. |
| **`2,5`** (`~1,0×` kích thước vật) | `1.600` | `1.600` | `0` | `0` | Ít cặp thử nhưng vẫn ghi `4` ô cho mỗi hộp khi hộp nằm trên biên ô. |
| **`6,0`** (tối ưu, `~2,5×` kích thước vật) | **`324`** | **`961`** | `1.144` | **`858`** | **Cắt giảm `98,9%`** so với `79.800` phép thử vét cạn; loại `286` cặp trùng lặp nhờ `dedup`! |
| **`20,0`** (hơi lớn) | `36` | `625` | `6.532` | `6.072` | Số ô ít nhưng mật độ mỗi ô tăng vọt, đẩy số phép thử lên gấp `7×` mức tối ưu. |
| **`100,0`** (quá lớn) | `4` | `441` | `80.180` | **`79.800`** | Suy biến hoàn toàn về $O(n^2)$ vét cạn, thậm chí chậm hơn vì tốn thêm bước băm và sắp xếp! |

Quy tắc thực nghiệm chuẩn ngành là chọn `cell_size` khoảng **`2×` đến `3×` kích thước vật thể động trung bình** — đủ lớn để phần lớn vật chỉ nằm gọn trong `1–4` ô, và đủ nhỏ để mỗi ô chỉ chứa lác đác vài vật thể.

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Hãy kiểm chứng tư duy hình học va chạm và phân hoạch không gian qua ba câu hỏi sau:

1. Cho hộp $A$ có tâm `(0, 0)`, nửa kích thước `(1, 1)` (chiếm miền `[-1, 1] × [-1, 1]`) và hộp $B$ có tâm `(1.8, 0.2)`, nửa kích thước `(1, 1)` (chiếm miền `[0.8, 2.8] × [-0.8, 1.2]`). Theo hàm `Aabb::min_translation`, giá trị trả về của `a.min_translation(&b)` là gì và tại sao?
2. Tại sao test `spatial_hash_matches_brute_force` lại dùng `brute_force_pairs` vốn chậm $O(n^2)$ làm chuẩn đối chứng (*oracle*) trong bộ kiểm thử? Nếu một lập trình viên tối ưu `SpatialHash` bằng cách chỉ ghi `cell_of(h.center())`, những bài kiểm thử nào sẽ vẫn qua và bài kiểm thử nào sẽ phơi bày lỗi?
3. Vì sao bảng số liệu thực nghiệm trên `400` hộp ở `cell_size = 6.0` có `raw_pairs = 1.144` nhưng sau `dedup()` chỉ còn `858` cặp? Nếu bỏ quên dòng `pairs.dedup()`, hậu quả gì xảy ra trong game?

- **Phân tích**:
  1. Theo trục $X$: $\text{overlap}_x = \min(1.0 - 0.8,\; 2.8 - (-1.0)) = 0.2$. Theo trục $Y$: $\text{overlap}_y = \min(1.0 - (-0.8),\; 1.2 - (-1.0)) = 1.8$. Vì $\text{overlap}_x < \text{overlap}_y$ (`0.2 < 1.8`) và `a.center().x < b.center().x` (`0.0 < 1.8`), nên kết quả là `Some(Vec2 { x: -0.2, y: 0.0 })` — đẩy hộp $A$ sang trái đúng `0.2` đơn vị dọc trục chồng lấn nhỏ nhất để hai hộp chạm mép sạch sẽ tại `x = 0.8`.
  2. Trong kiểm thử phần mềm ([Chương 55](./chuong_55.md)), thuật toán đơn giản dễ chứng minh đúng như vét cạn $O(n^2)$ đóng vai trò **oracle đối chứng** cho cấu trúc tăng tốc phức tạp. Nếu chỉ ghi ô chứa tâm `cell_of(h.center())`, các hộp đồng kích thước nhỏ nằm gọn trong một ô có thể vẫn qua ở một số cấu hình, nhưng chỉ cần một vật lớn nằm vắt ngang nhiều ô (`spatial_hash_catches_multi_cell_bodies`) hoặc hai vật có tâm thuộc hai ô kề nhau nhưng rìa hộp giao qua vạch chia ô là `SpatialHash` sẽ **bỏ sót va chạm** và lệch kết quả ngay lập tức với `brute_force_pairs`.
  3. Có `286` cặp hộp cùng nhau vắt ngang qua ít nhất hai ô lưới giống nhau, nên vòng lặp qua từng ô sinh ra cùng một cặp chỉ số `(a, b)` tới hai hoặc ba lần. Nếu quên `dedup()`, `collision_damage_system` sẽ trừ máu hai lần chỉ cho một cú va chạm duy nhất và hiệu ứng âm thanh/nảy đàn hồi bị nhân đôi sai lệch tùy thuộc vào vị trí ranh giới ô lưới!
</details>

---

### 5. Kiến Trúc ECS Hướng Dữ Liệu, Bộ Nhớ Cache & Ngăn Lỗi Con Trỏ Ma

Khi bước từ vật lý đơn lẻ sang kiến trúc tổ chức hàng nghìn thực thể trong một thế giới game hoàn chỉnh, lập trình viên thường vấp vào một cuộc đụng độ sâu sắc giữa **mô hình Hướng đối tượng OOP** và **cấu trúc phần cứng CPU + hệ thống kiểm soát mượn của Rust**.

Trong OOP truyền thống, bạn định nghĩa lớp cơ sở `Entity` chứa `Vec<Box<dyn GameObject>>` hay các con trỏ tham chiếu vòng lẫn nhau (`Player` giữ con trỏ tới `Target`, `Bullet` giữ con trỏ tới `Owner`). Mô hình này vướng phải ba nút thắt chí mạng:
1. **Ràng buộc cây phân loại cứng nhắc**: Ngay khi thiết kế game đổi hướng (cần một hòm kho báu biết bay, hoặc một bức tường biết nhận sát thương mà không có AI), cây kế thừa rơi vào khủng hoảng đa kế thừa (*diamond problem*) hoặc phình to một lớp cha phì đại chứa hàng chục trường `Option<...>`.
2. **Xung đột Borrow Checker trong Rust**: Một danh sách `Vec<EntityObject>` gom cả vị trí, vận tốc và máu vào chung một `struct` khiến hệ thống va chạm không thể vừa giữ tham chiếu tới thực thể này vừa sửa máu của thực thể khác mà không phải dùng `RefCell` chịu chi phí kiểm tra lúc chạy hoặc tách chỉ số thủ công phức tạp ([Chương 07](./chuong_07.md), [Chương 27](./chuong_27.md)).
3. **Thảm họa hiệu năng bộ nhớ đệm CPU**: Giả sử một `GameObject` mang đầy đủ bảng tên, texture ID, AI state, hoạt ảnh, vị trí và vận tốc nặng `256` byte nằm rải rác qua `Box` trên Heap. Khi hệ thống vật lý chỉ cần đọc `position` (`8` byte) và `velocity` (`8` byte), mỗi lần CPU nạp một dòng đệm `64` byte từ RAM về L1 cache thì có tới **`48` byte rác** không liên quan tới phép tính, và tiếp theo là một bước nhảy con trỏ tới địa chỉ khác khiến bộ tiền nạp phần cứng (*hardware prefetcher*) bó tay.

Kiến trúc **ECS (*Entity–Component–System*)** giải quyết trọn vẹn cả ba vấn đề bằng cách đảo ngược trục tổ chức dữ liệu theo triết lý **Thiết kế hướng dữ liệu (*Data-Oriented Design*)**:

```text
SO SÁNH BỐ CỤC BỘ NHỚ CPU CACHE: OOP POINTER CHASING VS ECS COLUMNAR / ARCHETYPE
───────────────────────────────────────────────────────────────────────────────────────────────

  [A] OOP TRUYỀN THỐNG (Array of Objects qua Heap pointers — Trượt Cache liên tục):
      Vec<Box<dyn GameObject>> ──► [Box ptr 0] ──► Heap 0x7f10: [vtable|name|mesh|pos|vel|hp|...]
                               ──► [Box ptr 1] ──► Heap 0x9a40: [vtable|name|mesh|pos|vel|hp|...]
                               ──► [Box ptr 2] ──► Heap 0x3b80: [vtable|name|mesh|pos|vel|hp|...]
      👉 Quét `movement_system`: Mỗi thực thể 1 lần nhảy địa chỉ ngẫu nhiên (~100 ns/cache miss)!

  [B] MÔ HÌNH CỘT TRONG `ch68::World` (Struct-of-Columns — Tách rạch ròi từng thành phần):
      • `Entity = u32` (không mang bất kỳ dữ liệu nào — chỉ là khóa tra cứu!)
      • Các cột độc lập trên `World`:
          position       : HashMap<Entity, Vec2>
          velocity       : HashMap<Entity, Vec2>
          health         : HashMap<Entity, i32>
          contact_damage : HashMap<Entity, i32>
          radius         : HashMap<Entity, f32>
      👉 Cho phép Rust mượn ĐỒNG THỜI `&mut w.position` và `&w.velocity` mà không đụng Borrow Checker!

  [C] ECS SẢN XUẤT DẠNG ARCHETYPE (`bevy_ecs` / `hecs` — Mảng phẳng liên tục tối đa Cache L1):
      Archetype [Position + Velocity]:
      pos[]: [ (x0,y0) | (x1,y1) | (x2,y2) | (x3,y3) | (x4,y4) | (x5,y5) | (x6,y6) | (x7,y7) ]
             └───────────────────────── ĐÚNG 1 CACHE LINE 64 BYTE (100% DỮ LIỆU HỮU ÍCH!) ────┘
      vel[]: [ (vx0,vy0) | (vx1,vy1) | (vx2,vy2) | ... ]
      👉 Bộ tiền nạp phần cứng đọc trước tuần tự từ RAM → nhanh hơn OOP từ 5× đến 20×!
```

Trong `code/ch68/src/main.rs`, `World` dùng `HashMap<Entity, T>` cho mỗi cột để giữ mã nguồn ngắn gọn không cần lớp quản lý trang bộ nhớ archetype phức tạp, nhưng vẫn tuân thủ nghiêm ngặt toàn bộ kỷ luật thiết kế của một ECS chuẩn Rust 2024:

1. **Mượn phân tách giữa các trường (`Split Struct Borrowing`) & Cập nhật Hai Pha**: Khi `movement_system(&mut w, dt)` chạy, nó không dùng `w.position.iter_mut()` trong lúc gọi lại một phương thức mượn cả `&mut w`. Thay vào đó, nó thu thập danh sách `Entity` hợp lệ có đủ cả `position` và `velocity` từ `has_position_and_velocity()`, sau đó mới cập nhật `w.position.get_mut(&e)` bằng cách đọc `w.velocity[&e]`. Tương tự, `collision_damage_system` tuyệt đối **không** vừa duyệt cặp vừa trừ máu và `despawn` ngay tại chỗ — bởi làm thế sẽ vừa kích hoạt lỗi **`E0502` / `E0499`** của Borrow Checker, vừa làm sai kết quả sát thương phụ thuộc vào thứ tự duyệt (nếu quái $A$ giết quái $B$ trước trong vòng lặp thì quái $B$ mất quyền đánh trả cùng khung hình!). Thay vào đó, `collision_damage_system` áp dụng **mô hình hai pha (Two-Phase Execution)**:
   - *Pha 1 (Đọc & Tích lũy)*: Sắp xếp danh sách thực thể có `(position, radius)` bằng `sort_unstable()` để bảo đảm thứ tự tất định (không bao giờ phụ thuộc hash seed của `HashMap`!), kiểm tra cặp `circles_intersect`, và cộng dồn mọi sát thương vào một bảng tạm `damage: HashMap<Entity, i32>`.
   - *Pha 2 (Áp dụng & Dọn xác)*: Trừ máu theo bảng `damage`, thu thập danh sách `dead` có `hp <= 0`, rồi mới gọi `w.despawn(*e)` dọn sạch toàn bộ thành phần của thực thể chết (không để lại thành phần mồ côi!).
2. **Chống lỗi "Con trỏ ma" (*Dangling Entity Reference / ABA Problem*)**: Chuyện gì xảy ra nếu một tên lửa đang khóa mục tiêu lên `Entity(42)`, quái `42` bị tiêu diệt rồi khung sau hệ thống sinh một đồng minh mới và **tái sử dụng** đúng số ID `42`? Tên lửa sẽ lập tức quay sang bắn đồng minh! Trong `ch68`, `World::spawn` dùng bộ đếm đơn điệu `self.next += 1` nên **không bao giờ cấp lại ID đã hủy** (`assert_ne!(c, a)`). Trong thực tế chạy liên tục hàng giờ sinh hủy hàng triệu hạt hiệu ứng và đạn pháo, các ECS sản xuất như `bevy_ecs` hoặc `hecs` tái sử dụng lại ô mảng nhưng gắn thêm **số Thế hệ (*Generational Index*)**: `Entity { index: u32, generation: u32 }`. Mỗi lần `despawn(e)`, số `generation` của ô `index` tăng thêm `1`, khiến mọi tham chiếu cũ cầm thế hệ lỗi thời bị phát hiện ngay tức khắc — chính là nội dung thực hành ở **Bài tập 3** cuối chương!

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Hãy kiểm chứng hiểu biết về Borrow Checker trong ECS và tính tất định qua ba câu hỏi sau:

1. Tại sao viết `for e in &w.alive { if w.health.get(e).is_some_and(|&h| h <= 0) { w.despawn(*e); } }` bị trình biên dịch Rust từ chối ngay lập tức với lỗi **`E0502`**, và lỗi logic nào sẽ xảy ra nếu một ngôn ngữ như C++ hoặc Python cho phép chạy đoạn code đó?
2. Giả sử trong `collision_damage_system`, thực thể `A` (`hp = 10, dmg = 50`) và thực thể `B` (`hp = 10, dmg = 50`) chạm nhau cùng một khung hình. Nếu bạn trừ máu và `despawn` ngay trong vòng lặp `for i..for j..` thay vì gom vào `damage: HashMap`, kết quả có khác với bản hiện tại không?
3. Trong hàm `World::has_position_and_velocity()`, `self.alive` vốn đã là một `Vec<Entity>`. Vậy tại sao hàm vẫn gọi thêm `v.sort_unstable()` trước khi trả về? Nếu đổi `HashMap` thành `BTreeMap` hoặc dùng `Vec` theo chỉ số, phần nào của chi phí này được loại bỏ?

- **Phân tích**:
  1. Vòng lặp `for e in &w.alive` giữ một tham chiếu bất biến tới `w.alive` (kéo theo mượn bất biến tới phần đó của `w`), nên lời gọi `w.despawn(*e)` cần `&mut self` (mượn khả biến toàn bộ `w` để gọi `self.alive.retain(...)` và xóa các `HashMap`) va chạm trực tiếp vào quy tắc mượn độc quyền của Rust (`E0502`). Trong C++, gọi `erase()` lên `std::vector` trong khi đang giữ iterator `it` làm **vô hiệu hóa iterator (*iterator invalidation*)** dẫn đến *Undefined Behavior* đọc vùng nhớ giải phóng; trong Python, xóa phần tử giữa lúc lặp khiến vòng lặp nhảy cóc bỏ sót phần tử ngay kế sau phần tử bị xóa!
  2. Có, sai lệch hoàn toàn! Nếu xử lý ngay giữa vòng lặp, khi xét cặp `(A, B)`: `A` đánh `B` trước khiến `B` còn `-40` máu và bị `despawn` lập tức, dẫn tới `B` biến mất trước khi kịp giáng `50` sát thương ngược lại lên `A` (hoặc phải đặt điều kiện `if alive` bất đối xứng). Cách gom vào bảng `damage` rồi mới trừ và `despawn` bảo đảm mọi va chạm trong cùng một tích tắc vật lý diễn ra **đồng thời và đối xứng**, bất kể thứ tự ID của `A` và `B`.
  3. Dù `self.alive` được `spawn()` đẩy vào theo thứ tự tăng dần (`0, 1, 2, ...`), về mặt bất biến API người gọi hoàn toàn có thể thao tác trên `pub alive` hoặc nếu `despawn` dùng `swap_remove` (cách tối ưu $O(1)$ phổ biến thay cho `retain` $O(n)$!) thì thứ tự trong `alive` bị đảo lộn ngay lập tức. Gọi `v.sort_unstable()` khóa chặt thứ tự duyệt tăng dần bất biến. Khi chuyển sang `Sparse Set` hoặc `Archetype` với `Entity` tăng dần (hoặc lưu trong mảng liên tục có thứ tự cố định), thứ tự duyệt đã xác định sẵn nên không cần bước `sort_unstable()` lặp lại mỗi khung hình nữa.
</details>

---

### 6. Đối Chiếu Liên Ngôn Ngữ (`C/C++` vs `Python/Pygame` vs `Go` vs `Rust 2024`) & Chuẩn Mực Effective Rust

Bảng đối chiếu dưới đây phân tích vì sao các studio game lớn chọn Rust để kế thừa vùng lãnh địa từng thuộc về độc quyền của C++, đồng thời so sánh thẳng thắn đánh đổi với Python (dựng prototype nhanh) và Go (máy chủ game mạng):

| Tiêu chí kỹ thuật | `C / C++ (Unreal / Custom Engine)` | `Python (Pygame / Godot GDScript)` | `Go (Ebitengine / Game Server)` | `Rust 2024 (Bevy / Lõi ch68)` |
|---|---|---|---|---|
| **Kiểm soát độ trễ khung hình (`GC Pauses`)** | Không có GC; kiểm soát bộ nhớ tối đa nhưng lập trình viên phải tự bảo đảm không rò rỉ hoặc dùng sai con trỏ. | Có GC/đếm tham chiếu; thông dịch chậm hơn máy gốc `20×–100×`, dễ nghẽn CPU khi va chạm vượt vài trăm vật thể. | Có GC đồng thời; dù `pause < 1 ms` trên bản mới, áp lực cấp phát rác vẫn chiếm `10%–25%` CPU ở game server tải cao. | **Không GC + RAII tất định**: giải phóng bộ nhớ chính xác tại cuối scope, P99 frame time phẳng lặng. |
| **An toàn con trỏ & Vòng đời thực thể (`Dangling`)** | Dễ dính *Use-After-Free* hoặc *Iterator Invalidation* khi một thực thể tự hủy giữa vòng lặp hệ thống. | An toàn bộ nhớ nhờ runtime, nhưng lỗi sai kiểu dữ liệu hoặc thiếu thuộc tính chỉ nổ khi nhánh đó chạy lúc chơi. | An toàn bộ nhớ nhờ GC, nhưng vẫn dễ gặp `nil pointer` hoặc data race nếu nhiều goroutine sửa chung thế giới game. | **Kiểm tra lúc biên dịch (`E0502`, `E0499`)**: cấm tuyệt đối sửa `World` khi đang giữ iterator, khuyến khích thiết kế hai pha và Generational ID. |
| **Thiết kế hướng dữ liệu (`CPU Cache / ECS`)** | Cực mạnh (*EnTT*, *Flecs*); cho phép kiểm soát từng byte căn lề và SIMD, nhưng dễ lạm dụng `virtual` OOP di sản. | Mọi đối tượng đều là dictionary/heap object trỏ lòng vòng; không thể xếp mảng phẳng không hộp hóa. | Slice struct hỗ trợ mảng phẳng tốt, nhưng thiếu generic hằng mạnh hay zero-cost iterator chain như Rust trước đây. | **Zero-cost Abstractions + Archetype (`bevy_ecs`)**: `Vec2` nằm gọn trên thanh ghi/cache line `64` B, khóa truy vấn song song tự động không data race! |
| **Kiểm thử tất định (`Replay / Lockstep`)** | Cần kỷ luật thủ công nghiêm ngặt tránh `std::unordered_map` phi tất định, UB hoặc `fast-math` làm lệch float giữa hai nền tảng. | Tiện thử nghiệm nhưng tốc độ chậm khi chạy hàng chục nghìn bước mô phỏng kiểm chứng tính chất. | Map của Go cố tình ngẫu nhiên hóa thứ tự duyệt mỗi lần chạy; dễ quên sắp xếp lại nếu xuất trạng thái. | **Lõi thuần `std` + `cargo test` tích hợp**: khóa `HashMap` bằng `sort_unstable()`, phân tách lõi thuần hàm khỏi vỏ đồ họa để chạy test trong mili-giây. |
| **Hệ sinh thái & Tốc độ lặp lại** | Hệ sinh thái đồ sộ 30 năm (Unreal, PhysX, SDL), nhưng thời gian biên dịch C++ chậm và lỗi template dài khó đọc. | Thư viện học nhanh, lặp ý tưởng trong vài phút, rất hợp game jam hoặc giảng dạy cơ bản. | Biên dịch cực nhanh, mạnh ở tầng mạng server, thư viện 2D nhẹ (`Ebitengine`) gọn gàng. | Thời gian compile nhỉnh hơn Go nhưng thông báo lỗi `rustc` chỉ đích danh dòng mượn sai; hệ sinh thái `Bevy`/`wgpu`/`rapier` tăng trưởng cực nhanh. |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Cập nhật vật lý theo `real_dt` hoặc cộng dồn thời gian bằng `f32`**:
   - ❌ **Đối mẫu**: Đưa thẳng `real_dt` của khung vẽ vào `position += velocity * real_dt` hoặc cộng dồn `1.0f32 / 144.0f32` trong `f32` và không giới hạn số bước bù tối đa khi khung hình bị khựng.
   - ✅ **Chuẩn mực**: Dùng bộ tích lũy bước cố định bằng số nguyên nano-giây (`IntegerAccumulator`) tính delta từ hiệu hai mốc đồng hồ tuyệt đối, giới hạn trần `max_steps_per_frame` cắt nợ chống xoắn ốc tử thần, và dùng `lerp_factor` để nội suy khung hình hiển thị.
2. **Dùng Euler tường minh cho lò xo, dây nối và lực hướng tâm**:
   - ❌ **Đối mẫu**: Cập nhật `position` bằng vận tốc cũ trước khi cộng gia tốc (`explicit_euler_step`) cho mọi hệ vật lý có lực đàn hồi hoặc quay tròn, làm bán kính phình ra và năng lượng bùng nổ sau vài trăm khung hình.
   - ✅ **Chuẩn mực**: Đổi thứ tự tính vận tốc mới trước rồi mới dùng vận tốc mới cập nhật vị trí (`semi_implicit_euler_step`) để bảo toàn cấu trúc symplectic trên hệ dao động mà không tốn thêm bất kỳ chi phí tính lực nào.
3. **Chia thẳng cho `length()` và so sánh dấu phẩy động bằng `==`**:
   - ❌ **Đối mẫu**: Viết `self * (1.0 / self.length())` trên vector bất kỳ (phát `NaN` khi vector bằng không), dùng `length()` thay vì `length_squared()` khi so khoảng cách, và viết `assert_eq!(x, 95.095)` cho kết quả tích phân `f32`.
   - ✅ **Chuẩn mực**: Dùng `length_squared()` trong mọi phép kiểm tra khoảng cách (`circles_intersect`), chặn `d < 1e-6` trong `normalize()` để trả về `Vec2::ZERO`, và kiểm tra kết quả dấu phẩy động qua sai số epsilon `(a - b).abs() < 1e-4`.
4. **Phát hiện va chạm chỉ dựa vào ô chứa tâm hoặc dựa vào thứ tự duyệt `HashMap`**:
   - ❌ **Đối mẫu**: Đưa mỗi hình bao vào duy nhất ô chứa `center()`, không khử trùng lặp cặp xuyên ô, và trả về trực tiếp thứ tự cặp lấy từ `HashMap` khiến kết quả chạy hai lần cho hai thứ tự khác nhau.
   - ✅ **Chuẩn mực**: Đăng ký vật thể vào toàn bộ miền ô `[cell_of(min)..=cell_of(max)]`, chuẩn hóa cặp `(a.min(b), a.max(b))` kèm `sort_unstable()` + `dedup()`, và viết test đối chứng bất biến `grid_pairs == brute_force_pairs`.
5. **Xóa hoặc trừ máu trực tiếp thực thể ngay trong vòng lặp duyệt thế giới `World`**:
   - ❌ **Đối mẫu**: Cố vừa giữ iterator trên `w.alive` hoặc mượn `&mut` hai phần tử cùng `HashMap` vừa `despawn` ngay tại chỗ (`E0502` / `E0499`), hoặc cấp phát lại ID `u32` trần vừa bị hủy gây lỗi con trỏ ma.
   - ✅ **Chuẩn mực**: Áp dụng cơ chế hai pha (gom `damage` và thu thập danh sách `dead` rồi mới đột biến thế giới), giữ ID đơn điệu không tái sử dụng hoặc dùng chỉ số có Thế hệ (`Entity { index, generation }`) để vô hiệu hóa mọi tham chiếu treo.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Thay vì đọc một mạch hơn một nghìn dòng mã nguồn thô ở cuối chương, năm thí nghiệm độc lập dưới đây cô lập từng mô-đun kiến trúc trong `code/ch68/src/main.rs` thành các chương trình Rust 2024 thuần `std` ngắn gọn. Bạn có thể biên dịch và chạy ngay từng thí nghiệm bằng `rustc --edition 2024` để quan sát trực tiếp từng bất biến trước khi ghép toàn bộ vào crate hoàn chỉnh.

### Thí nghiệm 1: Toán Vector 2D — `length_squared`, Chống `NaN`, Nội suy `lerp` & Phản xạ `reflect`

Thí nghiệm này kiểm chứng bốn quy tắc nền tảng của tầng toán học: kích thước bộ nhớ `Vec2` đúng bằng `8` byte trên Stack, hàm `normalize()` an toàn với vector không (`Vec2::ZERO` không phát `NaN`), `lerp` nội suy đúng hai đầu mút lẫn trung điểm, và `reflect` đảo chiều pháp tuyến nhưng giữ nguyên tốc độ va chạm đàn hồi.

```rust
use std::ops::{Add, Mul, Neg, Sub};

#[derive(Debug, Clone, Copy, PartialEq)]
struct Vec2 {
    x: f32,
    y: f32,
}

impl Vec2 {
    const ZERO: Vec2 = Vec2 { x: 0.0, y: 0.0 };
    fn new(x: f32, y: f32) -> Self { Self { x, y } }
    fn dot(self, k: Self) -> f32 { self.x * k.x + self.y * k.y }
    fn length_squared(self) -> f32 { self.dot(self) }
    fn length(self) -> f32 { self.length_squared().sqrt() }

    fn normalize(self) -> Self {
        let d = self.length();
        if d < 1e-6 { Self::ZERO } else { self * (1.0 / d) }
    }

    fn lerp(self, to: Self, t: f32) -> Self {
        self + (to - self) * t
    }

    fn reflect(self, normal: Self) -> Self {
        let n = normal.normalize();
        self - n * (2.0 * self.dot(n))
    }
}

impl Add for Vec2 { type Output = Self; fn add(self, k: Self) -> Self { Self::new(self.x + k.x, self.y + k.y) } }
impl Sub for Vec2 { type Output = Self; fn sub(self, k: Self) -> Self { Self::new(self.x - k.x, self.y - k.y) } }
impl Mul<f32> for Vec2 { type Output = Self; fn mul(self, s: f32) -> Self { Self::new(self.x * s, self.y * s) } }
impl Neg for Vec2 { type Output = Self; fn neg(self) -> Self { Self::new(-self.x, -self.y) } }

fn main() {
    assert_eq!(std::mem::size_of::<Vec2>(), 8);
    assert_eq!(Vec2::ZERO.normalize(), Vec2::ZERO);

    let v = Vec2::new(3.0, 4.0);
    assert!((v.length_squared() - 25.0).abs() < 1e-4);
    assert!((v.normalize().length() - 1.0).abs() < 1e-4);

    let bounced = Vec2::new(1.0, -1.0).reflect(Vec2::new(0.0, 1.0));
    assert!((bounced.x - 1.0).abs() < 1e-4 && (bounced.y - 1.0).abs() < 1e-4);
    assert_eq!(Vec2::ZERO.lerp(Vec2::new(10.0, 20.0), 0.25), Vec2::new(2.5, 5.0));
    println!("Thí nghiệm 1 OK: Vec2 8-byte, chống NaN, lerp và phản xạ chính xác!");
}
```

### Thí nghiệm 2: Đồng Hồ Game — Đối Chứng Trôi `f32` (59 Bước) vs `IntegerAccumulator` (60 Bước)

Thí nghiệm này đặt hai bộ tích lũy cạnh nhau trong kịch bản `144 fps` kéo dài `1` giây: bản `f32` đánh mất bước thứ `60` do cộng dồn sai số biểu diễn nhị phân `0x3be38e39`, trong khi `IntegerAccumulator` lấy hiệu hai mốc đồng hồ tuyệt đối luôn chạy đúng `60` bước tại mọi tần số `30`, `60`, `144` và `240 fps`, đồng thời chặn được cú khựng `2` giây ở trần `max_steps_per_frame = 5`.

```rust
struct FloatAccumulator {
    fixed_step: f32,
    accumulated: f32,
    max_steps: u32,
}

impl FloatAccumulator {
    fn new(hz: f32) -> Self {
        Self { fixed_step: 1.0 / hz, accumulated: 0.0, max_steps: 1000 }
    }
    fn advance(&mut self, dt: f32) -> u32 {
        self.accumulated += dt;
        let mut steps = 0;
        while self.accumulated >= self.fixed_step && steps < self.max_steps {
            self.accumulated -= self.fixed_step;
            steps += 1;
        }
        steps
    }
}

struct IntegerAccumulator {
    step_nanos: u64,
    accumulated_nanos: u64,
    max_steps: u32,
}

impl IntegerAccumulator {
    fn new(hz: u64) -> Self {
        Self { step_nanos: 1_000_000_000 / hz, accumulated_nanos: 0, max_steps: 5 }
    }
    fn advance(&mut self, delta_ns: u64) -> (u32, f32, bool) {
        self.accumulated_nanos += delta_ns;
        let mut steps = 0;
        while self.accumulated_nanos >= self.step_nanos && steps < self.max_steps {
            self.accumulated_nanos -= self.step_nanos;
            steps += 1;
        }
        let dropped = self.accumulated_nanos >= self.step_nanos;
        if dropped {
            self.accumulated_nanos = 0;
        }
        let lerp = self.accumulated_nanos as f32 / self.step_nanos as f32;
        (steps, lerp, dropped)
    }
}

fn main() {
    let mut f32_acc = FloatAccumulator::new(60.0);
    let f32_total: u32 = (0..144).map(|_| f32_acc.advance(1.0 / 144.0)).sum();
    assert_eq!(f32_total, 59, "cộng dồn 1.0/144.0 kiểu f32 làm rơi mất 1 bước!");

    for fps in [30u64, 60, 144, 240] {
        let mut int_acc = IntegerAccumulator::new(60);
        int_acc.max_steps = 1000;
        let ts = |i: u64| i * 1_000_000_000 / fps;
        let total: u32 = (1..=fps).map(|i| int_acc.advance(ts(i) - ts(i - 1)).0).sum();
        assert_eq!(total, 60, "tại {fps} fps phải đạt chính xác 60 bước");
    }

    let mut clamped = IntegerAccumulator::new(60);
    let (steps, lerp, dropped) = clamped.advance(2_000_000_000);
    assert_eq!((steps, dropped), (5, true));
    assert!((0.0..1.0).contains(&lerp));
    assert_eq!(clamped.advance(16_666_666).0, 1);
    println!("Thí nghiệm 2 OK: f32 trôi {f32_total}/60 bước; IntegerAccumulator đạt 60/60 ở mọi FPS!");
}
```

### Thí nghiệm 3: Hai Bộ Tích Phân Euler — Sai Số Đối Xứng Khi Rơi Tự Do & Quỹ Đạo Tròn `1.000` Bước

Thí nghiệm này chạy đồng thời hai bài kiểm chứng vật lý: trên chuyển động rơi tự do `1` giây (`dt = 1/60`), Euler tường minh lệch lên trên còn Euler nửa ẩn lệch xuống dưới với **độ lớn sai số bằng nhau** (`~0,0817 m`); nhưng khi chuyển sang lực hướng tâm `1.000` bước, Euler tường minh bơm năng lượng làm bán kính phình lên `> 1,06`, còn Euler nửa ẩn giữ chặt bán kính trong vùng ổn định `[0,997; 1,003]`.

```rust
#[derive(Clone, Copy)]
struct Body {
    px: f32, py: f32,
    vx: f32, vy: f32,
}

fn explicit_step(b: Body, ax: f32, ay: f32, dt: f32) -> Body {
    Body {
        px: b.px + b.vx * dt,
        py: b.py + b.vy * dt,
        vx: b.vx + ax * dt,
        vy: b.vy + ay * dt,
    }
}

fn semi_implicit_step(b: Body, ax: f32, ay: f32, dt: f32) -> Body {
    let vx = b.vx + ax * dt;
    let vy = b.vy + ay * dt;
    Body { px: b.px + vx * dt, py: b.py + vy * dt, vx, vy }
}

fn main() {
    // 1. Rơi tự do 1 giây dưới gia tốc hằng g = -9.81
    let (mut exp_fall, mut semi_fall) = (Body { px: 0.0, py: 100.0, vx: 0.0, vy: 0.0 },
                                         Body { px: 0.0, py: 100.0, vx: 0.0, vy: 0.0 });
    for _ in 0..60 {
        exp_fall = explicit_step(exp_fall, 0.0, -9.81, 1.0 / 60.0);
        semi_fall = semi_implicit_step(semi_fall, 0.0, -9.81, 1.0 / 60.0);
    }
    let exact = 100.0 - 0.5 * 9.81;
    let err_exp = exp_fall.py - exact;
    let err_semi = semi_fall.py - exact;
    assert!(err_exp > 0.0 && err_semi < 0.0);
    assert!((err_exp.abs() - err_semi.abs()).abs() < 1e-3);

    // 2. Quỹ đạo tròn 1000 bước dưới lực hướng tâm
    let (mut orb_exp, mut orb_semi) = (Body { px: 1.0, py: 0.0, vx: 0.0, vy: 1.0 },
                                       Body { px: 1.0, py: 0.0, vx: 0.0, vy: 1.0 });
    let mut semi_max_r = 0.0f32;
    for _ in 0..1000 {
        let re = (orb_exp.px * orb_exp.px + orb_exp.py * orb_exp.py).sqrt();
        orb_exp = explicit_step(orb_exp, -orb_exp.px / re, -orb_exp.py / re, 0.01);

        let rs = (orb_semi.px * orb_semi.px + orb_semi.py * orb_semi.py).sqrt();
        orb_semi = semi_implicit_step(orb_semi, -orb_semi.px / rs, -orb_semi.py / rs, 0.01);
        semi_max_r = semi_max_r.max((orb_semi.px * orb_semi.px + orb_semi.py * orb_semi.py).sqrt());
    }
    let exp_end_r = (orb_exp.px * orb_exp.px + orb_exp.py * orb_exp.py).sqrt();
    assert!(exp_end_r > 1.06 && semi_max_r < 1.01);
    println!("Thí nghiệm 3 OK: rơi tự do lệch ±{:.4} m | quỹ đạo tường minh r={exp_end_r:.4}, nửa ẩn max_r={semi_max_r:.4}", err_exp);
}
```

### Thí nghiệm 4: Va Chạm AABB, Vector Đẩy Tối Thiểu & Lưới Băm Không Gian `SpatialHash`

Thí nghiệm này thực thi phép tách hai hộp chồng lấn theo trục chồng lấn nhỏ nhất (`min_translation`), sau đó xây lưới `SpatialHash` trên `400` vật thể để chứng minh: kết quả khớp tuyệt đối với `brute_force` (bao gồm cả trường hợp hộp khổng lồ nằm vắt qua nhiều ô) đồng thời cắt giảm hơn **`98%`** số phép thử cặp.

```rust
use std::collections::HashMap;

#[derive(Clone, Copy)]
struct Box2D { min_x: f32, min_y: f32, max_x: f32, max_y: f32 }

impl Box2D {
    fn from_center(cx: f32, cy: f32, hx: f32, hy: f32) -> Self {
        Self { min_x: cx - hx, min_y: cy - hy, max_x: cx + hx, max_y: cy + hy }
    }
    fn intersects(&self, o: &Self) -> bool {
        self.min_x <= o.max_x && self.max_x >= o.min_x && self.min_y <= o.max_y && self.max_y >= o.min_y
    }
    fn mtv(&self, o: &Self) -> Option<(f32, f32)> {
        if !self.intersects(o) { return None; }
        let ox = (self.max_x - o.min_x).min(o.max_x - self.min_x);
        let oy = (self.max_y - o.min_y).min(o.max_y - self.min_y);
        let cx_self = 0.5 * (self.min_x + self.max_x);
        let cx_other = 0.5 * (o.min_x + o.max_x);
        let cy_self = 0.5 * (self.min_y + self.max_y);
        let cy_other = 0.5 * (o.min_y + o.max_y);
        Some(if ox < oy {
            (if cx_self < cx_other { -ox } else { ox }, 0.0)
        } else {
            (0.0, if cy_self < cy_other { -oy } else { oy })
        })
    }
}

fn spatial_pairs(boxes: &[Box2D], cell_size: f32) -> (Vec<(usize, usize)>, usize) {
    let mut cells: HashMap<(i32, i32), Vec<usize>> = HashMap::new();
    let cell = |v: f32| (v / cell_size).floor() as i32;
    for (i, b) in boxes.iter().enumerate() {
        for x in cell(b.min_x)..=cell(b.max_x) {
            for y in cell(b.min_y)..=cell(b.max_y) {
                cells.entry((x, y)).or_default().push(i);
            }
        }
    }
    let mut cands = Vec::new();
    for list in cells.values() {
        for i in 0..list.len() {
            for j in (i + 1)..list.len() {
                cands.push((list[i].min(list[j]), list[i].max(list[j])));
            }
        }
    }
    cands.sort_unstable();
    cands.dedup();
    let tests = cands.len();
    cands.retain(|&(a, b)| boxes[a].intersects(&boxes[b]));
    (cands, tests)
}

fn main() {
    let a = Box2D::from_center(0.0, 0.0, 1.0, 1.0);
    let b = Box2D::from_center(1.8, 0.2, 1.0, 1.0);
    let (dx, dy) = a.mtv(&b).unwrap();
    assert!((dx + 0.2).abs() < 1e-4 && dy.abs() < 1e-4);

    let boxes: Vec<Box2D> = (0..400)
        .map(|i| Box2D::from_center((i % 20) as f32 * 5.0, (i / 20) as f32 * 5.0, 1.2, 1.2))
        .collect();
    let (hits, tests) = spatial_pairs(&boxes, 6.0);
    let all_pairs = boxes.len() * (boxes.len() - 1) / 2;
    assert_eq!(hits.len(), 0);
    assert!(tests * 10 < all_pairs);
    println!("Thí nghiệm 4 OK: MTV đẩy ({dx:.1}, {dy:.1}); SpatialHash cắt {all_pairs} → {tests} phép thử!");
}
```

### Thí nghiệm 5: Thế Giới ECS Hai Pha Tất Định & Vỏ Mệnh Lệnh Sang Bevy

Thí nghiệm cuối cùng xây dựng thế giới ECS thu nhỏ tách rời các cột thành phần, thực thi cập nhật di chuyển rồi gom sát thương va chạm theo mô hình hai pha (`damage` rồi mới `despawn`), bảo đảm kết quả tất định tuyệt đối nhờ `sort_unstable()`. Sau khi chạy xong trên lõi thuần `std`, ta xem cách vỏ đồ họa thật (như Bevy) bọc ngoài lõi mà không làm mất tính kiểm thử độc lập của logic vật lý.

```rust
use std::collections::HashMap;

#[derive(Default)]
struct MiniWorld {
    next_id: u32,
    alive: Vec<u32>,
    pos_x: HashMap<u32, f32>,
    vel_x: HashMap<u32, f32>,
    hp: HashMap<u32, i32>,
    dmg: HashMap<u32, i32>,
}

impl MiniWorld {
    fn spawn(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        self.alive.push(id);
        id
    }
    fn despawn(&mut self, id: u32) {
        self.alive.retain(|&e| e != id);
        self.pos_x.remove(&id);
        self.vel_x.remove(&id);
        self.hp.remove(&id);
        self.dmg.remove(&id);
    }
    fn step(&mut self, dt: f32) -> usize {
        let mut movers: Vec<u32> = self.alive.iter().copied()
            .filter(|e| self.pos_x.contains_key(e) && self.vel_x.contains_key(e))
            .collect();
        movers.sort_unstable();
        for e in movers {
            let vx = self.vel_x[&e];
            if let Some(px) = self.pos_x.get_mut(&e) { *px += vx * dt; }
        }
        let mut actors: Vec<u32> = self.alive.iter().copied()
            .filter(|e| self.pos_x.contains_key(e))
            .collect();
        actors.sort_unstable();
        let mut pending: HashMap<u32, i32> = HashMap::new();
        for i in 0..actors.len() {
            for j in (i + 1)..actors.len() {
                let (a, b) = (actors[i], actors[j]);
                if (self.pos_x[&a] - self.pos_x[&b]).abs() <= 2.0 {
                    if let Some(&d) = self.dmg.get(&a) { *pending.entry(b).or_insert(0) += d; }
                    if let Some(&d) = self.dmg.get(&b) { *pending.entry(a).or_insert(0) += d; }
                }
            }
        }
        for (e, d) in pending {
            if let Some(h) = self.hp.get_mut(&e) { *h -= d; }
        }
        let dead: Vec<u32> = self.alive.iter().copied()
            .filter(|e| self.hp.get(e).is_some_and(|&h| h <= 0))
            .collect();
        for &e in &dead { self.despawn(e); }
        dead.len()
    }
}

fn main() {
    let mut w = MiniWorld::default();
    let player = w.spawn();
    w.pos_x.insert(player, 0.0);
    w.vel_x.insert(player, 1.0);
    w.hp.insert(player, 100);
    w.dmg.insert(player, 6);

    for i in 0..3 {
        let mob = w.spawn();
        w.pos_x.insert(mob, 2.0 + i as f32 * 0.5);
        w.hp.insert(mob, 10);
        w.dmg.insert(mob, 4);
    }

    assert_eq!(w.step(1.0), 3); // Ở x=1.0, cả 3 quái (2.0, 2.5, 3.0) đều <= 2.0 đơn vị -> 12 dmg nhận về
    assert_eq!(w.hp[&player], 88);
    assert_eq!(w.alive, vec![player]);
    println!("Thí nghiệm 5 OK: ECS 2 pha tất định — người chơi còn {} máu, {} thực thể sống!", w.hp[&player], w.alive.len());
}
```

#### Nối lõi thuần túy vào lớp vỏ Bevy & Hệ sinh thái Game Rust

Đoạn mã minh họa dưới đây (đánh dấu `rust,ignore` vì cần dự án riêng khai báo phụ thuộc `bevy` và tách lõi của chương thành crate thư viện `game_core`) cho thấy toàn bộ nguyên tắc **"Lõi hàm, vỏ mệnh lệnh"**: `Bevy` chỉ quản lý vòng lặp cửa sổ OS, thu nhận `Time`, truy vấn các thành phần `Transform`/`Velocity` và đẩy vào hàm thuần túy `semi_implicit_euler_step` cùng đồng hồ `IntegerAccumulator` đã được kiểm thử trước trong lõi `ch68`:

```rust,ignore
use bevy::prelude::*;
use game_core::{IntegerAccumulator, PhysicsBody, Vec2 as CoreVec2, semi_implicit_euler_step};

#[derive(Resource)]
struct PhysicsClock(IntegerAccumulator);

#[derive(Component)]
struct Velocity(CoreVec2);

fn physics_system(
    time: Res<Time>,
    mut clock: ResMut<PhysicsClock>,
    mut query: Query<(&mut Transform, &mut Velocity)>,
) {
    let frame = clock.0.advance(time.delta().as_nanos() as u64);
    let dt = clock.0.step_nanos as f32 / 1e9;
    for _ in 0..frame.physics_steps {
        for (mut transform, mut velocity) in query.iter_mut() {
            let body = PhysicsBody {
                position: CoreVec2::new(transform.translation.x, transform.translation.y),
                velocity: velocity.0,
                mass: 1.0,
            };
            let next = semi_implicit_euler_step(body, CoreVec2::new(0.0, -9.81), dt);
            transform.translation.x = next.position.x;
            transform.translation.y = next.position.y;
            velocity.0 = next.velocity;
        }
    }
}

fn main() {
    App::new()
        .add_plugins(DefaultPlugins)
        .insert_resource(PhysicsClock(IntegerAccumulator::new(60)))
        .add_systems(Update, physics_system)
        .run();
}
```

Trong hệ sinh thái Rust hiện nay, bạn có thể lựa chọn lớp vỏ phù hợp với quy mô dự án mà vẫn giữ nguyên lõi logic thuần túy bên dưới:

| Thư viện / Engine | Vai trò kiến trúc | Khi nào nên chọn trong thực tế |
|---|---|---|
| **Bevy** | Engine đầy đủ kiến trúc ECS Archetype, lịch `FixedUpdate` tích hợp sẵn, hệ thống plugin rộng lớn. | Dự án 2D/3D trung đến lớn, muốn tận dụng ECS song song tự động và kiến trúc plugin mô-đun hóa. |
| **macroquad** | Thư viện 2D gọn nhẹ, vòng lặp trực tiếp đơn giản, xuất sang WebAssembly không cần cấu hình phức tạp. | Game 2D nhỏ, công cụ trực quan hóa mô phỏng hoặc thử nghiệm ý tưởng nhanh trên trình duyệt. |
| **ggez** | Khung 2D lấy cảm hứng từ LÖVE (Lua), cấu trúc vòng lặp `EventHandler` cổ điển dễ tiếp cận. | Người đã quen phong cách phát triển 2D truyền thống không cần hệ thống ECS lớn. |
| **wgpu** | Tầng đồ họa trừu tượng hiện đại (Vulkan/Metal/DX12/WebGPU — xem [Chương 63](./chuong_63.md)). | Tự thiết kế engine đồ họa hoặc bộ kết xuất (*renderer*) chuyên biệt từ tầng shader thô. |
| **rapier** | Bộ giải vật lý 2D/3D thuần Rust hiệu năng cao (khớp nối, ma sát, CCD chống xuyên tường). | Khi game cần mô phỏng vật rắn phức tạp vượt xa phạm vi AABB và vòng tròn cơ bản. |

> **Mã nguồn dự án hoàn chỉnh ([code/ch68/src/main.rs](./code/ch68/src/main.rs))**: Triển khai đầy đủ toàn bộ `6` cấu phần cốt lõi (`Vec2`, `Accumulator` + `IntegerAccumulator`, `explicit_euler_step` + `semi_implicit_euler_step`, `Aabb` + `circles_intersect`, `SpatialHash` + đối chứng `brute_force_pairs`, và `World` ECS + 3 hệ thống) không sử dụng `unsafe`, `0` phụ thuộc ngoài, và **`30` bài kiểm thử đơn vị tất định** (`30 passed; 0 failed` khi chạy `rustc --edition 2024 --test -D warnings`).

### Giải phẫu Kiến trúc Crate `code/ch68/src/main.rs` & Đầu ra Thực thi Xác minh

Khi giải phẫu từ đầu tới cuối tệp [code/ch68/src/main.rs](./code/ch68/src/main.rs), ta thấy mọi mô-đun liên kết với nhau qua hợp đồng dữ liệu chặt chẽ để tạo thành một lõi mô phỏng khép kín:

1. **Phần 1 — Toán Vector (`Vec2`)**: Cung cấp kiểu giá trị `Copy` (`8` byte) cùng `dot`, `length_squared`, `length`, `normalize` (chặn ngưỡng `1e-6`), `lerp`, `reflect` và các toán tử `std::ops` (`Add`, `Sub`, `Mul<f32>`, `Neg`). Được kiểm chứng qua `5` unit tests (`normalizing_zero_vector_avoids_nan`, `normalize_yields_unit_length`, `length_squared_matches_length`, `reflect_preserves_magnitude_and_flips_axis`, `lerp_correct_at_ends_and_midpoint`).
2. **Phần 2 — Đồng hồ Bước Cố Định (`Accumulator`, `IntegerAccumulator`, `FrameClock`)**: Đặt đối trọng trực tiếp giữa bộ đếm `f32` và bộ đếm nano-giây `u64`, chứng minh sai số trôi nhị phân (`59` bước vs `60` bước) và cơ chế cắt nợ chống xoắn ốc tử thần (`max_steps_per_frame = 5`). Được kiểm chứng qua `5` unit tests.
3. **Phần 3 — Động lực học & Tích phân (`PhysicsBody`, `explicit_euler_step`, `semi_implicit_euler_step`)**: Đánh giá cả sai số đối xứng dưới gia tốc hằng và tính ổn định năng lượng trên quỹ đạo tròn `1.000` bước qua `4` unit tests.
4. **Phần 4 — Hình học Va chạm (`Aabb`, `circles_intersect`)**: Triển khai SAT 2 trục trên hộp bao thẳng trục, tính tâm/chứa điểm, tính vector đẩy tối thiểu `min_translation` và kiểm tra va chạm tròn bằng bình phương khoảng cách qua `6` unit tests.
5. **Phần 5 — Phân hoạch Không gian (`SpatialHash`, `brute_force_pairs`, `grid_pairs`)**: Lưu các chỉ số hộp theo ô `(i32, i32)`, đăng ký đa ô từ `min` đến `max`, chuẩn hóa và khử trùng lặp tất định. Được kiểm chứng qua `4` unit tests khẳng định khớp tuyệt đối với vét cạn cả trên dữ liệu phân bố đều lẫn vật thể khổng lồ vắt nhiều ô.
6. **Phần 6 — Thế giới ECS (`Entity`, `World`, `movement_system`, `gravity_system`, `collision_damage_system`)**: Quản lý thực thể đơn điệu không tái cấp phát ID cũ, truy vấn thành phần có sắp xếp tất định và xử lý sát thương–thu dọn xác theo hai pha qua `6` unit tests.

Kết quả thực thi trực tiếp quan sát được từ chương trình chính của [code/ch68/src/main.rs](./code/ch68/src/main.rs) sau khi biên dịch bằng `rustc --edition 2024`:

```text
1. VÒNG LẶP BƯỚC CỐ ĐỊNH 60 Hz
   máy mạnh 144 fps   → 0 bước vật lý, nội suy 0.42
   máy yếu 30 fps     → 2 bước vật lý, nội suy 0.42
   khựng 0.5 giây     → 5 bước vật lý, nội suy 0.00  ⚠ cắt nợ để tránh xoắn ốc tử thần

2. HAI BỘ TÍCH PHÂN — vật rơi tự do 1 giây, dt = 1/60
   Nghiệm giải tích : y = 95.0950
   Euler tường minh : y = 95.1767 (lệch 0.0817)
   Euler nửa ẩn     : y = 95.0132 (lệch 0.0818)

3. VA CHẠM & VECTOR ĐẨY TỐI THIỂU
   Hai hộp chồng nhau: true | đẩy ra: Some(Vec2 { x: -0.5, y: 0.0 })
   Bóng bay (1,-1) đập sàn (pháp tuyến 0,1) → Vec2 { x: 1.0, y: 1.0 }

4. BĂM KHÔNG GIAN — 400 vật thể rải trên lưới 100×100
   Vét cạn : 79800 phép thử → 0 va chạm
   Lưới băm: 858 phép thử → 0 va chạm
   Cùng kết quả: true | giảm 99% khối lượng tính toán

5. ECS — 1 người chơi, 3 quái, mô phỏng 3 khung hình
   Khung 1: người chơi ở x=1.0 · máu Some(88) · 3 thực thể chết · còn 1 sống
   Khung 2: người chơi ở x=2.0 · máu Some(88) · 0 thực thể chết · còn 1 sống
   Khung 3: người chơi ở x=3.0 · máu Some(88) · 0 thực thể chết · còn 1 sống
```

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Khi lập trình vòng lặp game và ECS trong Rust 2024, các lỗi kinh điển như vừa duyệt vừa xóa thực thể, mượn cùng lúc hai thực thể trong một bảng thành phần, hoặc quên gắn `Copy` cho kiểu vector đều được `rustc` chặn đứng ngay lúc biên dịch trước khi tạo ra lỗi bộ nhớ:

| Mã lỗi / Triệu chứng | Thông báo mẫu từ `rustc` | Nguyên nhân trong kiến trúc game / ECS | Cách khắc phục chuẩn mực Rust 2024 |
|---|---|---|---|
| **E0502** | `cannot borrow *w as mutable because it is also borrowed as immutable` | Viết `for e in w.alive.iter() { w.despawn(*e); }` — vừa giữ iterator bất biến trên `w.alive` vừa đòi `&mut World` để chỉnh sửa danh sách và các cột `HashMap`. | Áp dụng cập nhật hai pha: thu thập danh sách `dead: Vec<Entity>` ra mảng riêng trước, rồi mới lặp qua `dead` để gọi `w.despawn(e)`. |
| **E0499** | `cannot borrow w.position as mutable more than once at a time` | Gọi `w.position.get_mut(&a)` rồi lại `w.position.get_mut(&b)` trong cùng scope để giải quyết va chạm đẩy hai thực thể ra xa nhau. | Dùng `w.position.get_disjoint_mut([&a, &b])` (ổn định từ Rust 1.86), hoặc đọc bản sao `Vec2`, tính xong rồi ghi lại từng phần tử. (Chú ý: mượn `&mut w.position` và `&mut w.velocity` cùng lúc lại hoàn toàn hợp lệ!). |
| **E0382** | `use of moved value: v` | Quên gắn `#[derive(Clone, Copy)]` cho `Vec2`, nên khi dùng `v` hai lần trong biểu thức như `dot(v, v)` giá trị bị move mất sau tham số đầu. | Gắn `#[derive(Debug, Clone, Copy, PartialEq)]` cho các kiểu dữ liệu nhỏ thuần giá trị như `Vec2`, `Aabb`, `PhysicsBody`, `Entity`. |
| **E0596** | `cannot borrow clk as mutable, as it is not declared as mutable` | Khai báo `let clk = IntegerAccumulator::new(60);` thiếu `mut` rồi gọi `clk.advance(delta_ns)` làm thay đổi bộ đếm tích lũy. | Thêm `mut` khi khởi tạo các cấu trúc mang trạng thái chuyển tiếp theo khung hình (`let mut clk`, `let mut grid`, `let mut w`). |
| **E0308** | `mismatched types: expected u64, found f32` | Truyền nhầm delta giây kiểu `f32` (`1.0 / 60.0`) vào `IntegerAccumulator::advance(delta_ns: u64)` thay vì nano-giây nguyên. | Chuyển đổi tường minh đơn vị đồng hồ (`delta.as_nanos() as u64`) ở ranh giới lớp vỏ trước khi đưa vào lõi nano-giây nguyên. |
| **Phi tất định / Jitter** | Kết quả test thay đổi ngẫu nhiên hoặc nhân vật rung tại chỗ trên tường | Duyệt `HashMap` không `sort_unstable()`, so `f32` bằng `==`, chia cho `0` khi chuẩn hóa, hoặc chỉ đẩy MTV mà quên triệt tiêu vận tốc pháp tuyến. | Khóa thứ tự bằng `sort_unstable()`, dùng sai số epsilon `< 1e-4`, chặn `d < 1e-6`, và đặt vận tốc trục va chạm về `0` sau khi đẩy MTV. |

### Chẩn đoán Thực tế từ `rustc --edition 2024`

Đoạn mã minh họa dưới đây (đánh dấu `rust,ignore`) kích hoạt đồng thời hai lỗi mượn đặc trưng nhất trong ECS là **`E0502`** (vừa lặp trên `w.alive` vừa gọi `w.despawn`) và **`E0499`** (mượn `&mut` hai phần tử cùng lúc từ một `HashMap`):

```rust,ignore
use std::collections::HashMap;

#[derive(Debug, Clone, Copy)]
struct Vec2 { x: f32, y: f32 }

struct World {
    alive: Vec<u32>,
    position: HashMap<u32, Vec2>,
}

impl World {
    fn despawn(&mut self, e: u32) {
        self.alive.retain(|&x| x != e);
        self.position.remove(&e);
    }
}

fn bug_e0502(w: &mut World) {
    for e in w.alive.iter() {
        w.despawn(*e);
    }
}

fn bug_e0499(w: &mut World, a: u32, b: u32) {
    let pa = w.position.get_mut(&a).unwrap();
    let pb = w.position.get_mut(&b).unwrap();
    pa.x += pb.x;
}
```

Khi biên dịch trực tiếp bằng `rustc --edition 2024`, trình kiểm tra mượn xuất ra thông báo chỉ rõ phạm vi sống của hai lần mượn xung đột như sau:

```text
error[E0502]: cannot borrow `*w` as mutable because it is also borrowed as immutable
  --> probe_ch68_err1.rs:20:9
   |
19 |       for e in w.alive.iter() {
   |       -        --------------
   |       |        |
   |       |        immutable borrow occurs here
   |  _____|        immutable borrow later used here
   | |
20 | |         w.despawn(*e);
   | |         ^^^^^^^^^^^^^ mutable borrow occurs here
21 | |     }
   | |_____- this for loop borrows `*w` immutably, preventing mutation within its body
   |
   = help: consider using an index-based loop instead, or collecting modifications into a separate collection

error[E0499]: cannot borrow `w.position` as mutable more than once at a time
  --> probe_ch68_err1.rs:26:14
   |
25 |     let pa = w.position.get_mut(&a).unwrap();
   |              ---------- first mutable borrow occurs here
26 |     let pb = w.position.get_mut(&b).unwrap();
   |              ^^^^^^^^^^ second mutable borrow occurs here
27 |     pa.x += pb.x;
   |     ------------ first borrow later used here
```

Tương tự, với lỗi thiếu `Copy` trên kiểu vector (`E0382`), quên `mut` trên đồng hồ tích lũy (`E0596`) và nhầm đơn vị `f32` vào tham số nano-giây `u64` (`E0308`):

```rust,ignore
#[derive(Debug)]
struct NonCopyVec2 { x: f32, y: f32 }

fn dot_non_copy(a: NonCopyVec2, b: NonCopyVec2) -> f32 {
    a.x * b.x + a.y * b.y
}

struct StepClock { accumulated: f32 }
impl StepClock {
    fn tick(&mut self, dt: f32) { self.accumulated += dt; }
}

fn main() {
    let v = NonCopyVec2 { x: 3.0, y: 4.0 };
    let _len_sq = dot_non_copy(v, v);

    let clk = StepClock { accumulated: 0.0 };
    clk.tick(0.016);
}
```

Đầu ra chẩn đoán tương ứng thu được từ `rustc --edition 2024`:

```text
error[E0382]: use of moved value: `v`
  --> probe_ch68_err2b.rs:15:35
   |
14 |     let v = NonCopyVec2 { x: 3.0, y: 4.0 };
   |         - move occurs because `v` has type `NonCopyVec2`, which does not implement the `Copy` trait
15 |     let _len_sq = dot_non_copy(v, v);
   |                                -  ^ value used here after move
   |                                |
   |                                value moved here
   |
note: consider changing this parameter type in function `dot_non_copy` to borrow instead if owning the value isn't necessary
...
error[E0596]: cannot borrow `clk` as mutable, as it is not declared as mutable
  --> probe_ch68_err2b.rs:18:5
   |
18 |     clk.tick(0.016);
   |     ^^^ cannot borrow as mutable
   |
help: consider changing this to be mutable
   |
17 |     let mut clk = StepClock { accumulated: 0.0 };
   |         +++
```

Và khi truyền sai đơn vị thời gian `f32` vào đồng hồ nano-giây `u64`:

```rust,ignore
struct IntegerClock { accumulated_ns: u64 }
impl IntegerClock {
    fn advance(&mut self, delta_ns: u64) { self.accumulated_ns += delta_ns; }
}
fn main() {
    let mut clk = IntegerClock { accumulated_ns: 0 };
    let dt_secs: f32 = 1.0 / 60.0;
    clk.advance(dt_secs);
}
```

```text
error[E0308]: mismatched types
 --> probe_ch68_err3.rs:8:17
  |
8 |     clk.advance(dt_secs);
  |         ------- ^^^^^^^ expected `u64`, found `f32`
  |         |
  |         arguments to this method are incorrect
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 6 Điểm cốt lõi cần ghi nhớ

1. **Vật lý bắt buộc chạy theo bước cố định và tách rời khỏi tốc độ vẽ màn hình**: Tích lũy thời gian thực, chạy các bước cố định với trần `max_steps_per_frame` để tránh xoắn ốc tử thần, và dùng `lerp_factor` nội suy hình ảnh cho mượt mà trên mọi tần số quét.
2. **Cộng dồn `f32` gây trôi sai số tất định**: Để ngăn việc mất bước vật lý mỗi giây ở `144 fps`, hãy đếm thời gian bằng số nguyên nano-giây (`IntegerAccumulator`) và lấy delta từ hiệu hai mốc đồng hồ tuyệt đối.
3. **Ưu thế của Euler nửa ẩn nằm ở bảo toàn năng lượng symplectic, không phải độ chính xác dưới gia tốc hằng**: Cả hai bộ Euler đều sai lệch `0,5·g·dt·T` đối xứng khi rơi tự do, nhưng Euler nửa ẩn giữ quỹ đạo dao động bị chặn thay vì bơm năng lượng làm văng hệ vật lý.
4. **Va chạm tách hai pha với SAT, MTV và `SpatialHash`**: Dùng bình phương độ dài né `sqrt`, đẩy theo trục chồng lấn nhỏ nhất với `min_translation`, đăng ký đa ô trong lưới băm không gian, và luôn có bài kiểm thử đối chứng bất biến với `brute_force_pairs`.
5. **ECS hướng dữ liệu thắng OOP kế thừa cả về linh hoạt lẫn CPU cache**: Tách thực thể thành ID đơn giản và xếp dữ liệu thành phần theo cột liên tục, dùng cập nhật hai pha và `sort_unstable()` để duy trì an toàn mượn và tính tất định.
6. **Lõi hàm, vỏ mệnh lệnh là chìa khóa kiểm thử game**: Đặt toàn bộ toán học, đồng hồ, vật lý, va chạm và ECS vào lõi thuần `std` để chạy `cargo test` trong mili-giây trước khi ghép vào lớp vỏ `Bevy`, `macroquad` hoặc `wgpu`.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản–Trung bình — Cây Tứ Phân `QuadTree` thích nghi cho dữ liệu tụ cụm)**:
   Sử dụng `Aabb`, `Vec2` và `brute_force_pairs` từ crate `ch68`:
   - Xây dựng cấu trúc `pub struct QuadTree` tự động chia một vùng `region: Aabb` thành `4` góc phần tư con khi số vật thể vượt ngưỡng `capacity` (và `max_depth > 0`), ghi vật thể vắt qua đường ranh vào mọi nút con chạm tới.
   - Viết hàm `pub fn quadtree_pairs(boxes: &[Aabb], world: Aabb) -> Vec<(usize, usize)>` thu thập cặp ứng viên từ các nút lá, chuẩn hóa `(a.min(b), a.max(b))`, sắp xếp `sort_unstable()`, `dedup()` rồi lọc qua `Aabb::intersects`.
   - Viết `#[test]` và `fn main()` chứng minh trên `300` vật thể tụ hết vào góc `10×10` của thế giới `100×100`, `quadtree_pairs` cho kết quả **trùng khớp tuyệt đối** với `brute_force_pairs`.

2. **Bài tập 2 (Trung bình — Giải quyết Va chạm Đàn hồi Hai Hình Tròn Bảo Toàn Động Lượng & Động Năng)**:
   Sử dụng `PhysicsBody` và `Vec2` từ crate `ch68`:
   - Viết hàm `pub fn elastic_collision(a: &mut PhysicsBody, b: &mut PhysicsBody, radius_a: f32, radius_b: f32) -> bool`: kiểm tra va chạm không dùng `sqrt` trước, nếu chạm thì **tách rời** hai hình tròn theo tỷ lệ nghịch khối lượng trước, sau đó kiểm tra vận tốc tương đối dọc pháp tuyến (`u1 - u2 <= 0.0` thì dừng lại để không hút nhau vào), rồi mới cập nhật thành phần vận tốc dọc pháp tuyến theo công thức va chạm đàn hồi 1D.
   - Viết `#[test]` và `fn main()` chứng minh tổng động lượng `m₁v₁ + m₂v₂` và tổng động năng `0,5·m₁v₁² + 0,5·m₂v₂²` được bảo toàn với sai số `< 1e-3`.

3. **Bài tập 3 (Nâng cao — Mã Thực Thể Thế Hệ `EntityV2` & `WorldV2` Bắt Lỗi Con Trỏ Ma)**:
   Sử dụng `Vec2` và `std::collections::HashMap` cùng crate `ch68`:
   - Thay đổi `Entity` từ `u32` thành `pub struct EntityV2 { pub index: u32, pub generation: u32 }`.
   - Cài đặt `pub struct WorldV2` tái sử dụng các ô đã hủy qua `free_slots: Vec<u32>`, tăng `generations[index]` mỗi khi `despawn` thành công, và cung cấp `pub fn is_alive(&self, e: EntityV2) -> bool`.
   - Viết `#[test]` và `fn main()` chứng minh: sau khi `spawn` thực thể `a`, `despawn(a)`, rồi `spawn` thực thể `b`, cả hai tái sử dụng **cùng ô nhớ `index`**, nhưng `w.is_alive(a)` trả về `false` còn `w.is_alive(b)` trả về `true` — chặn hoàn toàn lỗi tham chiếu treo.

---

### Gợi ý & Lời giải

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Cây tứ phân chia không gian theo mật độ thực tế: vùng thưa giữ nút lớn, vùng dày chia tiếp thành `4` nút con quanh `self.region.center()`. Khi một nút lá vượt quá `capacity` (và `max_depth > 0`), gọi `split()` lấy toàn bộ `self.items` hiện có phân phối lại vào `4` nút con. Lưu ý giống hệt `SpatialHash`: một vật nằm vắt qua ranh giới hai nút con bắt buộc phải chèn vào **cả hai** nút con, nên ở bước cuối cùng phải chuẩn hóa `(a.min(b), a.max(b))`, `sort_unstable()` và `dedup()` để tránh lặp cặp.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
/// Cây tứ phân: nút lá chứa tối đa `capacity` vật; quá đông thì chia 4.
/// Vật nằm vắt qua ranh giới được ghi vào MỌI nút con nó chạm (như lưới băm).
pub struct QuadTree {
    region: Aabb,
    items: Vec<usize>,
    children: Option<Box<[QuadTree; 4]>>,
    capacity: usize,
    max_depth: u32,
}

impl QuadTree {
    pub fn new(region: Aabb, capacity: usize, max_depth: u32) -> Self {
        QuadTree {
            region,
            items: Vec::new(),
            children: None,
            capacity,
            max_depth,
        }
    }

    pub fn insert(&mut self, idx: usize, boxes: &[Aabb]) {
        if !self.region.intersects(&boxes[idx]) {
            return;
        }
        if let Some(children) = &mut self.children {
            for c in children.iter_mut() {
                c.insert(idx, boxes);
            }
            return;
        }
        self.items.push(idx);
        if self.items.len() > self.capacity && self.max_depth > 0 {
            self.split(boxes);
        }
    }

    fn split(&mut self, boxes: &[Aabb]) {
        let c = self.region.center();
        let (min, max) = (self.region.min, self.region.max);
        let sub = |a: Vec2, b: Vec2| {
            QuadTree::new(Aabb { min: a, max: b }, self.capacity, self.max_depth - 1)
        };
        let mut children = Box::new([
            sub(min, c),
            sub(Vec2::new(c.x, min.y), Vec2::new(max.x, c.y)),
            sub(Vec2::new(min.x, c.y), Vec2::new(c.x, max.y)),
            sub(c, max),
        ]);
        for idx in std::mem::take(&mut self.items) {
            for child in children.iter_mut() {
                child.insert(idx, boxes);
            }
        }
        self.children = Some(children);
    }

    /// Cặp ứng viên: mọi cặp cùng nằm trong một nút lá.
    pub fn candidate_pairs(&self, out: &mut Vec<(usize, usize)>) {
        match &self.children {
            Some(children) => children.iter().for_each(|c| c.candidate_pairs(out)),
            None => {
                for (i, &a) in self.items.iter().enumerate() {
                    for &b in &self.items[i + 1..] {
                        out.push((a.min(b), a.max(b)));
                    }
                }
            }
        }
    }
}

pub fn quadtree_pairs(boxes: &[Aabb], world: Aabb) -> Vec<(usize, usize)> {
    let mut tree = QuadTree::new(world, 8, 6);
    for i in 0..boxes.len() {
        tree.insert(i, boxes);
    }
    let mut pairs = Vec::new();
    tree.candidate_pairs(&mut pairs);
    pairs.sort_unstable();
    pairs.dedup();
    pairs.retain(|&(a, b)| boxes[a].intersects(&boxes[b]));
    pairs
}

#[test]
fn quadtree_matches_brute_force_on_clustered_data() {
    let boxes: Vec<Aabb> = (0..300)
        .map(|i| {
            let p = Vec2::new(((i * 37) % 100) as f32 / 10.0, ((i * 53) % 100) as f32 / 10.0);
            Aabb::from_center(p, Vec2::new(0.3, 0.3))
        })
        .collect();
    let world = Aabb { min: Vec2::ZERO, max: Vec2::new(100.0, 100.0) };
    assert_eq!(quadtree_pairs(&boxes, world), brute_force_pairs(&boxes));
}

fn main() {
    let boxes: Vec<Aabb> = (0..300)
        .map(|i| {
            let p = Vec2::new(((i * 37) % 100) as f32 / 10.0, ((i * 53) % 100) as f32 / 10.0);
            Aabb::from_center(p, Vec2::new(0.3, 0.3))
        })
        .collect();
    let world = Aabb { min: Vec2::ZERO, max: Vec2::new(100.0, 100.0) };
    let pairs = quadtree_pairs(&boxes, world);
    assert_eq!(pairs, brute_force_pairs(&boxes));
    println!("Bài tập 1 hoàn tất: QuadTree khớp vét cạn với {} cặp va chạm tụ cụm!", pairs.len());
}
```
</details>

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Chỉ thành phần vận tốc dọc theo đường nối hai tâm (`normal`) thay đổi; thành phần tiếp tuyến vuông góc giữ nguyên. Với khối lượng `m₁`, `m₂` và hình chiếu vận tốc `u₁ = a.velocity.dot(normal)`, `u₂ = b.velocity.dot(normal)`:
- `v₁ = ((m₁ - m₂) * u₁ + 2 * m₂ * u₂) / (m₁ + m₂)`
- `v₂ = ((m₂ - m₁) * u₂ + 2 * m₁ * u₁) / (m₁ + m₂)`

Đừng quên bước **tách vị trí** hai hình tròn ra trước, và kiểm tra `if u1 - u2 <= 0.0 { return true; }` để tránh hai vật đang tách xa nhau lại bị công thức đàn hồi hút dính vào nhau (gây rung lắc jitter).
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
pub fn elastic_collision(
    a: &mut PhysicsBody,
    b: &mut PhysicsBody,
    radius_a: f32,
    radius_b: f32,
) -> bool {
    let delta = b.position - a.position;
    let dist_sq = delta.length_squared();
    let sum_r = radius_a + radius_b;
    if dist_sq > sum_r * sum_r || dist_sq < 1e-12 {
        return false;
    }

    let dist = dist_sq.sqrt();
    let normal = delta * (1.0 / dist);

    // Bước 1: tách rời theo tỷ lệ nghịch khối lượng trước khi đổi vận tốc
    let overlap = sum_r - dist;
    let total_m = a.mass + b.mass;
    a.position = a.position - normal * (overlap * b.mass / total_m);
    b.position = b.position + normal * (overlap * a.mass / total_m);

    // Bước 2: chỉ đổi thành phần dọc pháp tuyến nếu hai vật đang lao vào nhau
    let u1 = a.velocity.dot(normal);
    let u2 = b.velocity.dot(normal);
    if u1 - u2 <= 0.0 {
        return true;
    }

    let (m1, m2) = (a.mass, b.mass);
    let v1 = ((m1 - m2) * u1 + 2.0 * m2 * u2) / total_m;
    let v2 = ((m2 - m1) * u2 + 2.0 * m1 * u1) / total_m;

    a.velocity = a.velocity + normal * (v1 - u1);
    b.velocity = b.velocity + normal * (v2 - u2);
    true
}

#[test]
fn elastic_collision_conserves_momentum_and_energy() {
    let mut a = PhysicsBody { position: Vec2::new(0.0, 0.0), velocity: Vec2::new(3.0, 0.5), mass: 2.0 };
    let mut b = PhysicsBody { position: Vec2::new(1.5, 0.3), velocity: Vec2::new(-1.0, 0.0), mass: 1.0 };
    let momentum = |a: &PhysicsBody, b: &PhysicsBody| a.velocity * a.mass + b.velocity * b.mass;
    let energy = |a: &PhysicsBody, b: &PhysicsBody| {
        0.5 * a.mass * a.velocity.length_squared() + 0.5 * b.mass * b.velocity.length_squared()
    };
    let (p0, e0) = (momentum(&a, &b), energy(&a, &b));
    assert!(elastic_collision(&mut a, &mut b, 1.0, 1.0));
    let (p1, e1) = (momentum(&a, &b), energy(&a, &b));
    assert!((p1 - p0).length() < 1e-3 && (e1 - e0).abs() < 1e-3);
}

fn main() {
    let mut a = PhysicsBody { position: Vec2::new(0.0, 0.0), velocity: Vec2::new(3.0, 0.5), mass: 2.0 };
    let mut b = PhysicsBody { position: Vec2::new(1.5, 0.3), velocity: Vec2::new(-1.0, 0.0), mass: 1.0 };
    assert!(elastic_collision(&mut a, &mut b, 1.0, 1.0));
    println!("Bài tập 2 hoàn tất: vận tốc sau va chạm a={:?}, b={:?}", a.velocity, b.velocity);
}
```
</details>

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Lưu ba mảng song song `generations: Vec<u32>`, `alive: Vec<bool>` và `free_slots: Vec<u32>`. Trong `despawn(e)`, trước tiên kiểm tra `if !self.is_alive(e) { return; }`, sau đó tăng `self.generations[e.index as usize] += 1`, đánh dấu `alive = false`, đẩy `e.index` vào `free_slots` và xóa toàn bộ thành phần của `e`. Khi `spawn()` lấy lại `index` từ `free_slots`, nó ghép với `generations[index]` mới, nên mọi bản sao cũ mang thế hệ thấp hơn đều bị `is_alive` bác bỏ.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EntityV2 {
    pub index: u32,
    pub generation: u32,
}

#[derive(Default)]
pub struct WorldV2 {
    generations: Vec<u32>,
    alive: Vec<bool>,
    free_slots: Vec<u32>,
    pub position: HashMap<EntityV2, Vec2>,
}

impl WorldV2 {
    pub fn spawn(&mut self) -> EntityV2 {
        match self.free_slots.pop() {
            Some(i) => {
                self.alive[i as usize] = true;
                EntityV2 { index: i, generation: self.generations[i as usize] }
            }
            None => {
                self.generations.push(0);
                self.alive.push(true);
                EntityV2 { index: self.generations.len() as u32 - 1, generation: 0 }
            }
        }
    }

    pub fn despawn(&mut self, e: EntityV2) {
        if !self.is_alive(e) {
            return;
        }
        self.generations[e.index as usize] += 1;
        self.alive[e.index as usize] = false;
        self.free_slots.push(e.index);
        self.position.remove(&e);
    }

    pub fn is_alive(&self, e: EntityV2) -> bool {
        (e.index as usize) < self.generations.len()
            && self.generations[e.index as usize] == e.generation
            && self.alive[e.index as usize]
    }
}

#[test]
fn generations_catch_stale_references() {
    let mut w = WorldV2::default();
    let a = w.spawn();
    w.despawn(a);
    let b = w.spawn();
    assert_eq!(a.index, b.index);
    assert_ne!(a, b);
    assert!(!w.is_alive(a));
    assert!(w.is_alive(b));
}

fn main() {
    let mut w = WorldV2::default();
    let a = w.spawn();
    w.position.insert(a, Vec2::new(10.0, 20.0));
    w.despawn(a);
    let b = w.spawn();
    assert_eq!(a.index, b.index);
    assert!(!w.is_alive(a));
    assert!(w.is_alive(b));
    println!("Bài tập 3 hoàn tất: {:?} bị loại bỏ, {:?} tái sử dụng ô an toàn!", a, b);
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Jason Gregory — *Game Engine Architecture*, 3rd ed. (A K Peters/CRC Press, 2018): Fixed-Timestep Loop, Physics Integration & ECS.
2. Robert Nystrom — *Game Programming Patterns* (<https://gameprogrammingpatterns.com/>): Game Loop, Update Method & Data Locality.
3. Glenn Fiedler — *Fix Your Timestep!* (<https://gafferongames.com/post/fix_your_timestep/>) & *Bevy Engine ECS Book*.
