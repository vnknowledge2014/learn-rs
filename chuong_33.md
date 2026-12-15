# Chương 33: Chỉ mục hiệu năng cao B-Tree & B+ Tree (High-Performance B-Tree & B+ Tree Indexing)

## Giới thiệu & Mục tiêu học tập

Trong lịch sử vận hành các hệ quản trị cơ sở dữ liệu quan hệ và dịch vụ lưu trữ quy mô lớn, hầu hết những sự cố sụp đổ độ trễ nghiêm trọng nhất đều không xuất phát từ lỗi cú pháp SQL, mà bắt nguồn từ việc hiểu sai cách cấu trúc chỉ mục tương tác với **trang đĩa 4KB** và **bộ nhớ đệm RAM**. Một sự cố kinh điển thường gặp ở các hệ thống tăng trưởng nhanh là câu truy vấn tra cứu hồ sơ công dân hoặc đơn hàng chạy dưới hai mili-giây khi bảng còn năm trăm nghìn dòng, nhưng bỗng dưng dựng đứng lên hàng chục giây rồi làm cạn kiệt hàng chờ kết nối khi bảng vượt mốc năm mươi triệu dòng. Nguyên nhân gốc rễ là hệ thống rơi vào **quét toàn bộ bảng (*Full Table Scan*)** vì thiếu chỉ mục phù hợp, hoặc sử dụng nhầm chỉ mục băm cho truy vấn khoảng giá trị (`BETWEEN ... AND ...` hay `ORDER BY`), buộc động cơ lưu trữ phải đọc tuần tự hàng triệu trang dữ liệu từ ổ cứng NVMe SSD chỉ để lọc ra vài chục bản ghi cần tìm.

Một thảm họa tinh vi và tốn kém không kém thường xảy ra ngay cả khi hệ thống **đã tạo khóa chính**, nhưng đội ngũ kỹ thuật chọn **chuỗi ngẫu nhiên `UUID v4`** làm khóa chính gom cụm (*Clustered Index*) trên cây B+ Tree của MySQL InnoDB hoặc PostgreSQL. Thay vì chèn tuần tự vào trang lá tận cùng bên phải đang nằm sẵn trong `BufferPoolManager`, mỗi bản ghi mới có `UUID v4` rơi ngẫu nhiên vào một trang lá lạnh bất kỳ giữa hàng triệu trang trên đĩa, kéo theo ba hệ lụy dây chuyền: độ đầy trung bình của toàn bộ cây chỉ mục tụt từ gần `100%` xuống quanh mức **$\ln 2 \approx 69\%$** (theo định lý phân tích tách nút của Yao), khiến tệp dữ liệu và bộ nhớ đệm phình to thêm gần `45%`; quá trình chèn kích hoạt **đọc-trước-khi-ghi (*read-before-write*)** liên tục gây ngập lụt IOPS đọc ngẫu nhiên; và hàng loạt phép **phân tách trang (*page split*)** rải rác khắp cây nhân bản lưu lượng ghi nhật ký WAL ([Chương 34](./chuong_34.md)) lên gấp nhiều lần. Song song đó, ở tầng mã nguồn cài đặt chỉ mục trong C/C++, việc giữ con trỏ thô trỏ vào một nút lá trong lúc một luồng khác hoặc phép chèn kế tiếp kích hoạt tách nút rất dễ gây ra lỗi **dùng sau phân tách (*Use-After-Split*)** làm hỏng bộ lặp quét dải âm thầm.

Tiếp nối phân tích độ phức tạp và hằng số I/O ẩn ở [Chương 25](./chuong_25.md), kỹ thuật mô hình hóa đồ thị và cây bằng chỉ số an toàn thay cho `Rc<RefCell<...>>` tại [Chương 27](./chuong_27.md) và [Chương 30](./chuong_30.md), nền tảng cây nhị phân tìm kiếm dẫn tới `BTreeMap` ở [Chương 29](./chuong_29.md), vật lý ổ đĩa ở [Chương 31](./chuong_31.md) cùng kiến trúc trang cố định 4KB và bộ nhớ đệm `BufferPoolManager` ở [Chương 32](./chuong_32.md), chương này giải phẫu toàn diện hai cấu trúc xương sống của mọi hệ cơ sở dữ liệu hiện đại suốt nửa thế kỷ qua: **B-Tree truyền thống** và **B+ Tree hiệu năng cao**. Sau khi làm chủ chương này, bạn đã sẵn sàng bước sang nhật ký ghi trước WAL cùng động cơ LSM-Tree tại [Chương 34](./chuong_34.md) và cơ chế giao dịch ACID cùng điều khiển đồng thời đa phiên bản MVCC ở [Chương 35](./chuong_35.md) (tra cứu thống nhất các thuật ngữ Việt–Anh tại [Bảng thuật ngữ](./GLOSSARY.md)).

Mục tiêu học tập của chương này:
- Phân tích nguyên nhân cây nhị phân thất bại trên trang đĩa 4KB và lợi thế hệ số phân nhánh cao của B-Tree.
- So sánh cấu trúc B-Tree truyền thống với B+ Tree tách biệt nút chỉ dẫn, nút lá dữ liệu và chuỗi `next_leaf`.
- Tính toán chiều cao cây, phép tách nút chép lên hoặc chuyển lên và phép vay mượn hoặc gộp nút khi xóa.
- Thiết kế cây B+ Tree an toàn bằng kho trang chỉ số `NodeId` không dùng `unsafe` trong Rust 2024.
- Đánh giá tác động của khóa tuần tự, khóa ngẫu nhiên UUID v4, nạp hàng loạt và phân tách lệch rìa phải.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Để cảm nhận trực quan lý do B+ Tree đánh bại cả cây nhị phân tìm kiếm lẫn B-Tree truyền thống khi dữ liệu vượt quá kích thước thanh ghi CPU, hãy hình dung bạn đang tìm một ngôi nhà số **85** hoặc khảo sát toàn bộ dãy nhà từ số **30 đến 90** trong một đại đô thị gồm năm mươi triệu căn hộ:

```text
┌──────────────────────────────────────────────────────────────────────────────────────────┐
│           ĐỐI CHIẾU TRỰC QUAN: B-TREE CỔ ĐIỂN VS B+ TREE TRÊN ĐƯỜNG CAO TỐC              │
├──────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                          │
│ [1. B-TREE TRUYỀN THỐNG: TRẠM THU PHÍ KIÊM KHO HÀNG (TẤT CẢ ĐỀU CÕNG PAYLOAD)]           │
│                                                                                          │
│                ┌────────────────────────────────────────────────────┐                    │
│                │ [Khóa: 100 | Thùng hàng #100]  [Khóa: 200 | #200]  │  (Biển báo nặng!)  │
│                └──────────┬─────────────────────────┬───────────────┘                    │
│              < 100        │        100..200         │       > 200                        │
│                ┌─────────▼─────────┐                 └────────────────┐                  │
│                │ [30|#30] [70|#70] │ ◄── Dừng sớm nếu tìm 30,       ▼                    │
│                └─────────┬─────────┘        NHƯNG quét 30..150 phải  [...]               │
│                         ▼                 leo lên trạm 100 rồi tụt xuống lại!            │
│                                                                                          │
│ [2. B+ TREE HIỆN ĐẠI: BIỂN BÁO THANH THOÁT Ở TRÊN + BÃI ĐỖ XE NỐI HẦM Ở DƯỚI]            │
│                                                                                          │
│ [NÚT GỐC - TẦNG 1: CHỈ CÓ BIỂN BÁO HƯỚNG DẪN NHẸ NHÀNG]                                  │
│                ┌──────────────────────────────────────────────┐                          │
│                │ [Khóa rẽ: 100]           [Khóa rẽ: 200]      │  (Nhồi được 340 lối rẽ!) │
│                └───────┬──────────────────────┬───────────────┘                          │
│           < 100        │      100 <= k < 200  │        >= 200                            │
│       ┌────────────────┴───────┐              └─────────────────────────┐                │
│       ▼                                                                 ▼                │
│ [NÚT TRONG - TẦNG 2: VẪN CHỈ LÀ BIỂN CHỈ ĐƯỜNG]                  [NÚT TRONG - TẦNG 2]    │
│ ┌────────────────────────┐                                       ┌─────────────────────┐ │
│ │ [Khóa: 30]  [Khóa: 70] │                                       │ [240]        [280]  │ │
│ └─────┬───────────┬──────┘                                       └────┬───────────┬────┘ │
│       │           └───────────────────────┐                           ▼           ▼      │
│       ▼                                   ▼                                              │
│ [NÚT LÁ - TẦNG 3: MỌI NGÔI NHÀ ĐỀU NẰM Ở TẦNG TRỆT & NỐI HẦM `next_leaf` LIỀN MẠCH]      │
│ ┌──────────────┐      ┌──────────────┐      ┌──────────────┐      ┌────────────────────┐ │
│ │ [10] [20]    │ ═══► │ [30] [50]    │ ═══► │ [70] [85]    │ ═══► │ [100] [150]        │ │
│ └──────────────┘      └──────────────┘      └──────────────┘      └────────────────────┘ │
│  ◄─────────────── ĐI BỘ MỘT MẠCH QUA ĐƯỜNG HẦM QUÉT DẢI — KHÔNG LEO NGƯỢC ────────────►  │
└──────────────────────────────────────────────────────────────────────────────────────────┘
```

1. **Biển báo nhiều ngả giúp cắt ngắn hành trình xuống 3 lần rẽ**: Ở một đường phố chỉ dựng biển rẽ nhị phân (mỗi ngã tư chỉ có đúng hai lối trái/phải), để tìm một ngôi nhà giữa năm mươi triệu số nhà, bạn phải dừng xe đọc biển báo gần `26` lần liên tiếp. Ngược lại, trên xa lộ B+ Tree, mỗi cổng phân luồng trên cao liệt kê hàng trăm cột mốc liền kề nhau: `[100, 200, 300, ..., 33900]`. Chỉ cần dừng lại nhìn đúng một tấm biển khổng lồ ở Tầng 1, bạn đã loại bỏ được tới `99,7%` không gian tìm kiếm. Nhìn thêm hai tấm biển nữa ở Tầng 2 và Tầng 3, bạn dừng ngay trước cửa bãi đỗ xe chứa ngôi nhà số `85`. Mỗi tấm biển tương ứng đúng **một trang 4KB** trên ổ đĩa hoặc trong `BufferPoolManager`.
2. **Vì sao B+ Tree tách hẳn biển chỉ đường khỏi ngôi nhà thực tế**: Trong B-Tree truyền thống, mỗi trạm biển báo trên cao lại cõng theo cả một căn hộ mẫu nặng trịch ngay bên cạnh tấm biển chỉ đường. Hậu quả là một trạm kích thước cố định 4KB chỉ chứa nổi vài chục ngã rẽ thay vì hàng trăm ngã rẽ, làm thành phố mọc cao thêm nhiều tầng lầu; tệ hơn nữa, khi bạn muốn dạo qua tất cả ngôi nhà từ số `30` đến số `150`, bạn không thể đi thẳng dưới mặt đất mà cứ phải leo thang máy lên trạm tầng 2 để lấy nhà số `30`, xuống tầng trệt lấy nhà `50`, leo ngược lên trạm gốc tầng 1 để lấy nhà `100`, rồi mới tụt xuống lấy `150`. B+ Tree khắc phục triệt để nhược điểm này bằng hai quy ước thép: **nút trên cao chỉ giữ con số dẫn đường và địa chỉ nhánh con**, còn **toàn bộ ngôi nhà thực tế đều đặt ở tầng trệt (nút lá) và nối thông với nhau bằng đường hầm một chiều `next_leaf`**. Tìm thấy nhà số `30` ở bãi đỗ đầu tiên, bạn chỉ việc đi bộ ngang sang bãi bên cạnh cho tới khi vượt quá số `150`.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Vì sao Cây Nhị Phân & Bảng Băm Thất Bại Trên Đĩa 4KB? Vật Lý Cache-Line, Fan-Out & Toán Học Chiều Cao Cây

Một ngộ nhận rất phổ biến khi phân tích thuật toán là tin rằng mọi cấu trúc dữ liệu có độ phức tạp $O(\log N)$ đều nhanh tương đương nhau. Như bạn đã thấy ở [Chương 25](./chuong_25.md) và [Chương 31](./chuong_31.md), ký hiệu Big-O che giấu **cơ số logarit** và **chi phí phần cứng của một bước nhảy con trỏ**. Trong bài toán lưu trữ cơ sở dữ liệu hoặc chỉ mục hiệu năng cao, sự chênh lệch giữa hai hằng số đó chính là ranh giới giữa độ trễ `0,3` mili-giây và hàng chục giây nghẽn cổ chai.

Hãy xem xét hai cấu trúc quen thuộc trước khi đặt B+ Tree lên bàn cân:

1. **Cây nhị phân tìm kiếm cân bằng (AVL / Red-Black Tree từ [Chương 29](./chuong_29.md))**:
   - **Thảm họa trên trang đĩa 4KB**: Mỗi nút cây nhị phân chỉ giữ đúng `1` khóa và `2` con trỏ con. Dù bạn đọc cả một trang `4096` byte từ ổ đĩa NVMe SSD, thuật toán cây nhị phân chỉ sử dụng khoảng `24` đến `64` byte cho một phép so sánh rồi lập tức nhảy sang một địa chỉ đĩa ngẫu nhiên hoàn toàn khác. Với $N = 50.000.000$ bản ghi, chiều cao cây nhị phân cân bằng tối ưu là $\lceil \log_2(50.000.001) \rceil = 26$ tầng. Mỗi lần tìm kiếm phải gánh tới `25`–`26` lần đọc trang ngẫu nhiên, đồng thời tỉ lệ hữu ích trên mỗi trang 4KB chưa tới `2%`.
   - **Thảm họa trên CPU Cache trong RAM**: Ngay cả khi toàn bộ cây nằm gọn trong bộ nhớ RAM, việc lần theo `26` con trỏ `Box<Node>` phân tán rời rạc trên Heap gây ra hàng loạt **trượt bộ nhớ đệm L1/L2/L3 (*CPU cache miss*)**, mỗi lần trượt khiến CPU có tốc độ thực thi vài gigahertz phải đứng chờ tới `60`–`100` nano-giây (*pointer chasing*). Đó là lý do chính khiến thư viện chuẩn Rust chọn **`std::collections::BTreeMap`** (với tham số `B = 6`, tức mỗi nút chứa tối đa `11` khóa nằm liền kề trong một mảng cố định) làm cấu trúc từ điển có thứ tự mặc định thay vì Red-Black Tree như `std::map` của C++: một nút của `BTreeMap` nằm gọn trong một hoặc hai **đường đệm (*cache line*) 64 byte** của CPU, cho phép bộ nạp trước phần cứng (*hardware prefetcher*) đọc toàn bộ các khóa trong nút trong một lần nạp duy nhất.
2. **Bảng băm (*Hash Index* từ [Chương 30](./chuong_30.md))**:
   - Bảng băm đạt độ phức tạp kỳ vọng $O(1)$ cho truy vấn bằng tuyệt đối (`WHERE id = 42`). Tuy nhiên, vì hàm băm (`SipHash` hoặc `xxHash`) cố tình **xáo trộn ngẫu nhiên thứ tự khóa** để tránh va chạm và tấn công `HashDoS`, bảng băm hoàn toàn bất lực trước mọi truy vấn dựa trên thứ tự:
     - Truy vấn dải (`WHERE created_at BETWEEN '2026-01-01' AND '2026-01-31'`).
     - Truy vấn tiền tố (`WHERE phone LIKE '090%'`).
     - Sắp xếp hoặc lấy cực trị (`ORDER BY score DESC LIMIT 10`, `SELECT MIN(id)`, `SELECT MAX(id)`).
     - Gộp nối sắp xếp (*Sort-Merge Join*) không cần bước sắp xếp lại.
   - Bất kỳ câu truy vấn nào rơi vào bốn nhóm trên khi chỉ có Hash Index đều buộc phải **quét toàn bộ $N$ phần tử** ($O(N)$), sụp đổ hoàn toàn trên bảng hàng chục triệu dòng.

Bây giờ hãy giải bài toán **hình học trang 4096 byte (*Page Geometry*)** để thấy cách B+ Tree nén chiều cao cây xuống chỉ còn `3` đến `4` tầng. Giả sử mỗi trang vật lý của động cơ lưu trữ có kích thước cố định $P = 4096$ byte với phần đầu trang $H = 24$ byte (lưu `page_id`, `lsn`, loại nút và số lượng khóa hiện tại — đúng bố cục trang của [Chương 32](./chuong_32.md)), nên không gian hữu ích còn lại là $U = 4096 - 24 = 4072$ byte. Xét một bảng `citizens` có `50.000.000` bản ghi, trong đó khóa tìm kiếm `u64` chiếm $k = 8$ byte, con trỏ trang `page_id: u32` chiếm $p = 4$ byte, và mỗi bản ghi dữ liệu chiếm $v = 200$ byte:

- **Đối với nút trong của B+ Tree**: Nút trong chỉ chứa $K$ khóa và $K + 1$ con trỏ trang con, **không chứa payload $v = 200$ byte**. Điều kiện vừa một trang là:
  $$K \cdot k + (K + 1) \cdot p \le U \implies K \le \left\lfloor \frac{U - p}{k + p} \right\rfloor = \left\lfloor \frac{4072 - 4}{8 + 4} \right\rfloor = \left\lfloor \frac{4068}{12} \right\rfloor = 339$$
  Như vậy mỗi nút trong của B+ Tree có **hệ số phân nhánh (*fan-out*)** $F = K + 1 = 340$ nhánh con!
- **Đối với nút lá của B+ Tree (chỉ mục gom cụm chứa trọn 200B/dòng)**: Nút lá chứa $L$ cặp `(khóa, dữ liệu)` và `1` con trỏ `next_leaf` ($p = 4$ byte):
  $$L \cdot (k + v) + p \le U \implies L = \left\lfloor \frac{4072 - 4}{8 + 200} \right\rfloor = \left\lfloor \frac{4068}{208} \right\rfloor = 19 \text{ bản ghi/lá}$$
  (Còn nếu là **chỉ mục phụ — *Secondary Index*** chỉ lưu định danh bản ghi `Rid` dài $v = 8$ byte ở lá, mỗi trang lá chứa tới $\lfloor 4068 / 16 \rfloor = 254$ mục!).
- **Đối với nút của B-Tree truyền thống**: Vì nút trong của B-Tree cũng mang theo payload $v = 200$ byte cho mỗi khóa chỉ dẫn, công thức trở thành:
  $$K_{B} \le \left\lfloor \frac{4072 - 4}{8 + 200 + 4} \right\rfloor = \left\lfloor \frac{4068}{212} \right\rfloor = 19 \implies \text{bậc phân nhánh } F_{B} = 20$$

Từ các thông số hình học chính xác trên, phép tính sức chứa tối đa theo chiều cao $h$ cho ra kết quả chênh lệch ngoạn mục cho bảng `50.000.000` bản ghi:

| Cấu trúc chỉ mục | Fan-out nút trong | Sức chứa trang lá | Công thức sức chứa theo chiều cao $h$ | Chiều cao cho `50M` bản ghi | Số trang đọc nếu gốc ghim trên RAM |
|---|---|---|---|---|---|
| **Cây nhị phân (BST)** | `2` | `1` bản ghi | $2^h - 1$ | **`26` tầng** | **`25` lần đọc trang** |
| **B-Tree truyền thống** | `20` | `19` bản ghi | $20^h - 1$ | **`6` tầng** ($20^5-1 = 3,2\text{M} < 50\text{M} \le 20^6-1 = 64\text{M}$) | **`5` lần đọc trang** |
| **B+ Tree (Gom cụm 200B)** | `340` | `19` bản ghi | $19 \times 340^{h-1}$ | **`4` tầng** ($19 \times 340^2 = 2,2\text{M}$; $19 \times 340^3 = 746,8\text{M}$) | **`3` lần đọc trang** |
| **B+ Tree (Chỉ mục phụ `Rid` 8B)** | `340` | `254` bản ghi | $254 \times 340^{h-1}$ | **`4` tầng** (phủ tới **`9,98` tỷ** bản ghi!) | **`3` lần đọc trang** (thực tế tầng 1–2 thường nằm sẵn trong Buffer Pool!) |

Vì tầng `1` (nút gốc) và phần lớn tầng `2` (chỉ có tối đa `340` trang = `1,36 MB`) luôn được giữ nóng trong `BufferPoolManager` ([Chương 32](./chuong_32.md)), một phép tra cứu giữa **năm mươi triệu đến gần mười tỷ bản ghi** thực chất chỉ tốn **`1` đến `2` lần đọc đĩa SSD vật lý**!

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Một hệ quản trị cơ sở dữ liệu đổi kích thước trang từ **`4096` byte** lên **`8192` byte** (giống cấu hình mặc định của PostgreSQL), giữ nguyên `header_bytes = 24`, khóa `u64` (`8` byte), con trỏ trang `u32` (`4` byte) và bản ghi ở lá dài `200` byte.
1. Hệ số phân nhánh nút trong `bplus_internal_fanout` và sức chứa trang lá `bplus_leaf_capacity` của B+ Tree lúc này tăng lên bao nhiêu?
2. Nếu giữ cây đầy trung bình `70%` (tức hệ số phân nhánh hiệu dụng $0,7 \times F$ và sức chứa lá hiệu dụng $0,7 \times L$), chiều cao tối thiểu của cây để chứa `1.000.000.000` (1 tỷ) bản ghi là bao nhiêu tầng?

- **Phân tích**:
  1. Không gian khả dụng mới là $U = 8192 - 24 = 8168$ byte, trừ đi `4` byte con trỏ dư còn `8164` byte.
     - Số khóa nút trong tối đa: $\lfloor 8164 / (8 + 4) \rfloor = \lfloor 8164 / 12 \rfloor = 680$ khóa $\implies$ **`bplus_internal_fanout = 681`** nhánh con.
     - Số bản ghi mỗi trang lá: $\lfloor 8164 / (8 + 200) \rfloor = \lfloor 8164 / 208 \rfloor = 39$ bản ghi/lá.
  2. Với độ đầy thực tế `70%`: fan-out hiệu dụng là $\lfloor 0,7 \times 681 \rfloor = 476$, sức chứa lá hiệu dụng là $\lfloor 0,7 \times 39 \rfloor = 27$. Ta tính sức chứa theo tầng:
     - $h = 1$: $27$ bản ghi.
     - $h = 2$: $27 \times 476 = 12.852$ bản ghi.
     - $h = 3$: $27 \times 476^2 = 6.117.552$ bản ghi (chưa đủ 1 tỷ).
     - $h = 4$: $27 \times 476^3 \approx 2.911.954.752$ bản ghi $\ge 10^9$!
     Vậy chỉ cần **`4` tầng** ngay cả khi cây đầy `70%` cho tới hơn `2,9` tỷ bản ghi. Nâng trang từ `4KB` lên `8KB` giúp sức chứa tầng 4 tăng vọt từ ~`746` triệu (ở trạng thái đầy 100%) lên gần `3` tỷ (ngay cả ở trạng thái đầy 70%), đổi lại chi phí I/O đọc một trang tăng gấp đôi (từ 4KB lên 8KB) mỗi lần trượt bộ nhớ đệm.
</details>

---

### 2. Giải Phẫu B-Tree Truyền Thống vs B+ Tree Hiện Đại — `copy-up` vs `move-up` & Chuỗi `next_leaf`

Nhiều tài liệu nhập môn thường gộp chung B-Tree và B+ Tree làm một, khiến lập trình viên bỏ lỡ **khác biệt quyết định nhất ở cách tách nút và cách định tuyến tìm kiếm**. Cả hai cấu trúc đều giữ bất biến cốt lõi là **mọi nút lá nằm trên cùng một độ sâu** (cây cân bằng tuyệt đối nhờ phát triển từ gốc lên trên), nhưng chúng rẽ sang hai triết lý phân bố dữ liệu hoàn toàn khác nhau:

- **B-Tree truyền thống (`ClassicBTree`)**: Lưu cặp `(Key, Value)` ở **cả nút trong lẫn nút lá**.
  - *Ưu điểm duy nhất*: Nếu khóa cần tìm tình cờ là một khóa chỉ dẫn nằm ngay ở nút gốc hoặc tầng trên, hàm `get_with_stats` có thể **trả về sớm (*early hit*)** với `leaf_hops == 0` mà không cần đi xuống tới tận tầng lá.
  - *Ba nhược điểm chí tử trong cơ sở dữ liệu*: (1) Khi kích thước bản ghi lớn hơn vài byte, nút trong cõng thêm `Value` nên fan-out sụt giảm thê thảm như ta vừa chứng minh ở mục 1; (2) Mỗi bản ghi nằm rải rác trên nhiều tầng khác nhau nên **không thể nối danh sách liên kết tuần tự toàn bộ dữ liệu theo thứ tự tăng dần**; (3) Khi thực hiện quét dải `[min, max]`, hàm `range_rec` bắt buộc phải thực hiện phép **duyệt trung thứ tự (*in-order traversal*)**, liên tục nhảy qua nhảy lại giữa các trang nội bộ và trang lá (`internal_hops` tăng tuyến tính theo số trang lá đọc qua!). Trong phép thử nghiệm của `ch33` trên chỉ `250` bản ghi, `ClassicBTree` chạm tới **`30` trang nội bộ**, trong khi `BPlusTree` chỉ chạm đúng **`5` trang nội bộ** (`height - 1`) để đi xuống một lần duy nhất!
- **B+ Tree (`BPlusTree`)**: Tách bạch tuyệt đối **tầng chỉ dẫn (*Internal*)** và **tầng dữ liệu (*Leaf*)**:
  - `BPlusNode::Internal { keys, children }`: Chỉ chứa $m$ khóa dẫn đường tăng ngặt và $m + 1$ mã `NodeId` con. Không một giá trị `V` nào nằm ở nút trong.
  - `BPlusNode::Leaf { keys, values, next_leaf }`: Mọi cặp `(K, V)` đều sống ở tầng lá, sắp xếp tăng ngặt theo `K`, và mỗi lá giữ con trỏ ngang `next_leaf: Option<NodeId>` trỏ sang lá kế tiếp bên phải theo thứ tự từ điển.

Chính vì sự tách bạch này mà hai phép **tách nút khi tràn (`keys.len() > max_keys`)** và hàm **định tuyến `partition_point`** trong `BPlusTree` phải tuân theo hai quy tắc chặt chẽ không được nhầm lẫn một dấu `=` nào:

```text
QUY TẮC TÁCH NÚT TRONG B+ TREE (MẶC ĐỊNH NODE_CAPACITY = 3)
─────────────────────────────────────────────────────────────────────────────────────────────
[A] TÁCH NÚT LÁ (COPY-UP — CHÉP KHÓA LÊN CHA):
    Chèn lần lượt [1, 2, 3] rồi chèn 4 -> Lá 0 bị tràn: [1, 2, 3, 4] (4 > 3)
    mid = 4 / 2 = 2 -> Tách đôi:
      Lá 0 (cũ) : keys=[1, 2], next_leaf=Some(Lá 1)
      Lá 1 (mới): keys=[3, 4], next_leaf=None
      Khóa phân tách = right_keys[0] = 3  ──► CHÉP LÊN (copy-up) nút cha!
                                              Khóa 3 VẪN CÒN NGUYÊN trong Lá 1!

    Kết quả gốc mới (Nút 2):  Internal { keys: [3], children: [Lá 0, Lá 1] }
      ► Hành lang định tuyến:
        - children[0] (Lá 0): k < 3         ──► [1, 2]
        - children[1] (Lá 1): k >= 3        ──► [3, 4]

[B] BẪY CHẾT NGƯỜI TRONG `partition_point` (< vs <=):
    Khi tìm `key = 3` tại Gốc [3]:
      ✅ ĐÚNG: `keys.partition_point(|k| k <= &3)` -> đếm phần tử `<= 3` (có `3`) -> trả về idx = 1 -> đi vào Lá 1 [3, 4] -> TÌM THẤY!
      ❌ SAI : `keys.partition_point(|k| k <  &3)` -> đếm phần tử `<  3` (0 phần tử) -> trả về idx = 0 -> đi nhầm vào Lá 0 [1, 2] -> TRẢ VỀ `None` DÙ KHÓA 3 ĐANG TỒN TẠI!

[C] TÁCH NÚT TRONG (MOVE-UP — CHUYỂN KHÓA LÊN CHA):
    Chèn tiếp tới khi Gốc Internal tràn 4 khóa: keys=[3, 5, 7, 9], children=[L0, L1, L2, L3, L4]
    mid = 4 / 2 = 2 -> Nút phải lấy [7, 9], rút bỏ `separator = 7` CHUYỂN LÊN (move-up) gốc mới!
      Nút trong trái: keys=[3, 5],  children=[L0, L1, L2]   (mọi k < 7)
      Nút trong phải: keys=[9],     children=[L3, L4]       (mọi k >= 7)
      Gốc mới       : keys=[7],     children=[Trái, Phải]
```

Hãy quan sát thật kỹ phép đối xứng giữa **Copy-up** và **Move-up**:
- Tại **nút lá**, nếu bạn chuyển (`remove(0)`) khóa `3` lên nút trong mà xóa nó khỏi `Lá 1`, bản ghi gắn với khóa `3` sẽ **biến mất vĩnh viễn khỏi tầng lá**, làm cả hàm `get(&3)` lẫn `range(1, 5)` đều mất dữ liệu! Vì thế nút lá **bắt buộc phải chép (`clone`) `right_keys[0]` lên cha** và giữ nguyên `(3, value)` ở đầu `Lá 1`.
- Tại **nút trong**, các khóa `[3, 5, 7, 9]` hoàn toàn không mang dữ liệu `V` nào mà chỉ là ranh giới chia đường. Khi rút khóa giữa `7` đưa lên tầng cha cao hơn, `7` phân tách rạch ròi mọi nhánh bên trái (`< 7`) và mọi nhánh bên phải (`>= 7`). Giữ lại một bản sao `7` ở nút trong bên dưới vừa lãng phí một khe khóa vô ích vừa làm nút con phải thừa rỗng một nhánh bên trái của `7`! Do đó, tách nút trong **chuyển hẳn `separator` lên cha (`move-up`)** và chia `children` tại `mid + 1` để hai nút trong mới đều giữ trọn bất biến `children.len() == keys.len() + 1`.

Cơ chế phát triển của cây diễn ra **hoàn toàn từ dưới lên (*bottom-up*)**: các phép chèn thông thường chỉ mở rộng theo chiều ngang ở tầng lá; chỉ khi **chính nút gốc hiện tại** bị phân tách, một nút gốc mới có đúng `1` khóa và `2` nhánh con mới được cấp phát, đẩy chiều cao của **mọi nút lá** tăng đồng loạt lên `1`. Nhờ vậy, bất biến *"tất cả nút lá có độ sâu bằng nhau"* luôn được bảo đảm bằng cấu trúc mà không cần xoay trái hay xoay phải phức tạp như cây AVL hoặc Red-Black Tree.

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Cho một `BPlusTree` có sức chứa mặc định `max_keys = 3` (tách nút khi khóa đạt `4`). Hãy bắt đầu từ cây rỗng và chèn tuần tự đúng bảy khóa theo thứ tự: **`[10, 20, 30, 40, 50, 60, 70]`**.
1. Sau khi chèn đủ `7` khóa, cây có chiều cao bằng bao nhiêu? Liệt kê chính xác khóa trong nút gốc, khóa trong từng nút lá theo chuỗi `next_leaf`, và chỉ rõ khóa nào đã được *copy-up* lên gốc.
2. Nếu tại một cây khác, lập trình viên vô tình viết `let idx = keys.partition_point(|k| *k < key);` thay vì `<=` ở cả `find_leaf` lẫn `insert_rec`, điều gì sẽ xảy ra ngay sau khi chèn `[10, 20, 30, 40]` và tiếp tục tìm `get(&30)` hoặc chèn tiếp `30` (cập nhật giá trị mới)?

- **Phân tích**:
  1. Theo dõi từng đợt tách nút lá:
     - Chèn `10, 20, 30`: một lá duy nhất `[10, 20, 30]`.
     - Chèn `40`: tràn `[10, 20, 30, 40]` -> tách tại `mid = 2` thành `[10, 20]` và `[30, 40]`, *copy-up* khóa `30` lên gốc -> Gốc `[30]`.
     - Chèn `50`: đi xuống `[30, 40]` thành `[30, 40, 50]`.
     - Chèn `60`: tràn `[30, 40, 50, 60]` -> tách thành `[30, 40]` và `[50, 60]`, *copy-up* `50` lên gốc -> Gốc `[30, 50]`.
     - Chèn `70`: đi xuống `[50, 60]` thành `[50, 60, 70]` (chưa tràn vì `3 <= 3`).
     Kết quả cuối cùng: chiều cao `height = 2`; nút gốc `Internal` chứa khóa **`[30, 50]`**; chuỗi lá theo thứ tự `next_leaf` là **`[10, 20] -> [30, 40] -> [50, 60, 70] -> None`**.
  2. Sau `[10, 20, 30, 40]`, gốc là `[30]` với con trái `[10, 20]` và con phải `[30, 40]`. Nếu dùng điều kiện `<`:
     - Khi gọi `get(&30)`: `partition_point(|k| *k < 30)` trả về `0`, đưa tìm kiếm vào lá trái `[10, 20]` và trả về **`None`** dù khóa `30` vừa mới được chèn!
     - Tệ hại hơn, nếu gọi `insert(30, new_val)` để cập nhật, hàm `insert_rec` cũng rẽ nhầm sang lá trái `[10, 20]`, không tìm thấy `30` nên **chèn thêm một bản sao trùng lặp `30`** vào lá trái thành `[10, 20, 30]`! Lúc này khóa `30` xuất hiện ở cả hai lá, phá vỡ hoàn toàn tính duy nhất của chỉ mục và làm sai lệch kết quả quét dải.
</details>

---

### 3. Thuật Toán Xóa (`remove`), Vay Mượn (`Borrow`), Gộp Trang (`Merge`) & Thu Hồi Slot Arena

Cài đặt phép chèn mới chỉ đi được một nửa quãng đường của một cấu trúc chỉ mục đầy đủ. Thách thức thuật toán thực sự của B+ Tree nằm ở **phép xóa `remove(&key)`**: khi xóa bớt khóa khỏi một nút lá hoặc một nút trong, số lượng khóa còn lại có thể rơi xuống dưới **ngưỡng lấp đầy tối thiểu** (`min_leaf = ⌈M / 2⌉` đối với lá không phải gốc, `min_internal = ⌊M / 2⌋` đối với nút trong không phải gốc). Nếu để mặc các nút trống rỗng hoặc chỉ còn `1` phần tử tồn tại lâu dài sau một đợt xóa dữ liệu hàng loạt, cây sẽ rơi vào trạng thái **thoái hóa không gian (*index bloat*)**: chiều cao cây giữ nguyên mức cao dù thực chất chỉ còn vài trăm bản ghi, và quét dải phải nhảy qua hàng nghìn trang lá gần như trống rỗng.

Để vừa xử lý được phép xóa chuẩn xác vừa không đánh mất góc nhìn hệ thống thực tế, cần nắm rõ **hai trường phái xử lý xóa trong thế giới cơ sở dữ liệu**:

1. **Trường phái Cân bằng Nghiêm ngặt (*Eager Underflow Rebalancing* — cài đặt trong `BPlusTree::remove` của `ch33`)**:
   Ngay khi xóa một khóa làm nút con `child_id` thiếu khóa (`len < min_keys`), quá trình quay lui đệ quy lập tức thực hiện tuần tự ba bước cứu vãn từ anh em liền kề:
   - **Bước 1 — Vay từ anh em trái hoặc anh em phải (*Borrow / Redistribute*)**: Nếu anh em trái có nhiều hơn `min_keys` khóa (và sau khi chia lại cả hai đều đạt ít nhất `min_keys`), chuyển khóa lớn nhất bên trái sang đầu `child_id` (đối với nút lá) hoặc kéo khóa phân tách trên cha xuống `child_id` và đẩy khóa lớn nhất của anh em trái lên thay thế vào cha (đối với nút trong). Nếu anh em trái vừa khít `min_keys`, thử tương tự với anh em phải.
   - **Bước 2 — Gộp trang (*Merge / Coalesce*)**: Khi cả anh em liền kề đều đang nằm ở mức tối thiểu `min_keys`, phép cộng tổng số khóa đảm bảo luôn nhỏ hơn hoặc bằng `max_keys` (vì với $M \ge 2$, ta luôn có $2 \lceil M/2 \rceil - 1 \le M$ đối với lá và $( \lfloor M/2 \rfloor - 1 ) + 1 + \lfloor M/2 \rfloor \le M$ đối với nút trong!). Vì vậy, hai anh em gộp thành **một nút duy nhất**, xóa khóa phân tách ở nút cha, nối thẳng con trỏ `next_leaf` bỏ qua nút bị hủy, và **trả lại `NodeId` vừa hủy vào `free_list`** để tái sử dụng cho lần tách nút tương lai.
   - **Bước 3 — Co rút tầng gốc (*Root Collapse*)**: Việc xóa khóa phân tách trên cha có thể làm nút cha thiếu khóa và tiếp tục lan truyền vay/gộp ngược lên trên. Nếu sự lan truyền chạm tới nút gốc `Internal` làm nó chỉ còn `0` khóa và đúng `1` nhánh con duy nhất (`children[0]`), nút gốc đó mất tác dụng điều hướng: hệ thống hạ `self.root = children[0]`, giải phóng nút gốc cũ vào `free_list`, và **chiều cao toàn bộ cây giảm xuống `1` tầng**.
2. **Trường phái Thực dụng trong CSDL Đa luồng (*Lazy Deletion & Page Recycling* — PostgreSQL `nbtree` / InnoDB)**:
   Trong thực tế sản xuất với hàng trăm luồng chạy song song, việc gộp nút đồng thời giữa hai trang anh em có thể gây ra bế tắc khóa (*deadlock*) vì một luồng khóa từ trên xuống còn luồng kia khóa ngang giữa các lá, đồng thời có thể gây hiệu ứng **dao động tách-gộp (*split-merge thrashing*)** nếu ứng dụng liên tục xóa rồi chèn lại quanh ranh giới `min_keys`. Do đó, các động cơ lớn như PostgreSQL đánh dấu bản ghi xóa (*LP_DEAD* / MVCC `xmax`) và chỉ thực hiện gộp hoặc thu hồi trang vào `Free Space Map` khi **toàn bộ trang lá trở nên trống rỗng (`0` khóa sống)** (hoặc qua tiến trình nền `VACUUM` ở [Chương 35](./chuong_35.md)).

Một tinh tế kỹ thuật cực kỳ thú vị khác khi xóa trong B+ Tree là **bài toán khóa dẫn đường cũ (*Stale Guidepost Key*)**:

```text
XÓA KHÔNG GÂY THIẾU KHÓA & CỘT MỐC DẪN ĐƯỜNG CŨ (STALE GUIDEPOST)
─────────────────────────────────────────────────────────────────────────────────────────────
Trạng thái trước khi xóa (max_keys = 3, min_leaf = 2):
  Gốc Internal: keys = [30]
                 ├── children[0] (Lá 0): [10, 20]
                 └── children[1] (Lá 1): [30, 40, 50]

Thao tác: `tree.remove(&30)`
  ► Lá 1 còn [40, 50] -> độ dài 2 >= min_leaf (2) -> KHÔNG BỊ THIẾU KHÓA!
  ► Ta có bắt buộc phải leo ngược lên Gốc để sửa `30` thành `40` không?
    KHÔNG! Hãy kiểm tra hành lang định tuyến với Gốc vẫn giữ `keys = [30]`:
      - Lá 0 [10, 20]: mọi khóa < 30         (ĐÚNG!)
      - Lá 1 [40, 50]: mọi khóa >= 30        (ĐÚNG!)
      - Tìm `get(&40)` hoặc `get(&30)`: `40 >= 30` đi vào Lá 1 -> tìm thấy 40; `30 >= 30` vào Lá 1 -> không có -> `None`!
    ► CHỈ KHI có vay mượn hoặc gộp giữa hai lá thì khóa phân tách ở cha mới bắt buộc cập nhật!
```

Nhận thức được rằng **khóa ở nút trong chỉ là ranh giới phân vùng (`< sep` vs `>= sep`) chứ không bắt buộc phải tồn tại trong tập khóa đang sống ở lá** giúp cài đặt `remove` tiết kiệm được chi phí leo ngược sửa tổ tiên ở mọi trường hợp xóa không gây thiếu khóa, đồng thời phản ánh chính xác hành vi của các hệ cơ sở dữ liệu sản xuất.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Xét một `BPlusTree` (`max_keys = 3`, suy ra `min_leaf = 2`, `min_internal = 1`) đang ở trạng thái 3 tầng như sau:
- Gốc `N6` (`Internal`): `keys = [50]`, `children = [N4, N5]`.
- `N4` (`Internal`): `keys = [30]`, `children = [N0, N1]` (với `N0 = [10, 20]`, `N1 = [30, 40]`).
- `N5` (`Internal`): `keys = [70]`, `children = [N2, N3]` (với `N2 = [50, 60]`, `N3 = [70, 80, 90]`).

Hãy lần lượt thực hiện hai thao tác sau và theo dõi biến đổi cấu trúc:
1. Gọi `remove(&10)`: lá `N0` còn `[20]` (thiếu khóa vì `1 < 2`). `N0` sẽ vay từ `N1` hay gộp với `N1`? Điều gì xảy ra với nút `N4`, nút gốc `N6` và tổng chiều cao cây sau thao tác này?
2. Tiếp tục gọi `remove(&50)`: lá `N2` còn `[60]` (thiếu khóa!). Lúc này `N2` có anh em trái `N01` không, và anh em phải `N3` đang có bao nhiêu khóa? `N2` thực hiện phép gì?

- **Phân tích**:
  1. Khi xóa `10` khỏi `N0`, `N0` chỉ còn `[20]` (`1 < 2`). Anh em liền kề duy nhất trong `N4` là `N1 = [30, 40]` đang có đúng `2 == min_leaf` khóa, nên `N1` **không thể cho vay** mà không tự rơi vào thiếu khóa. Do đó, `N0` và `N1` **gộp thành một lá duy nhất `[20, 30, 40]`** (`3 <= max_keys`), giữ lại khóa `N0`, nối `next_leaf` thẳng sang `N2`, và giải phóng `N1` vào `free_list`.
     Lúc này cha `N4` mất đi khóa `30` và nhánh `N1`, nên `N4` rơi xuống **`0` khóa (`0 < min_internal = 1`)** với `1` con là `[N0]`. Quay lui lên gốc `N6`: `N4` nhìn sang anh em phải trong `N6` là `N5 = [70]` — nhưng `N5` cũng chỉ có đúng `1 == min_internal` khóa nên **không cho vay được**! Vì vậy `N4` và `N5` **gộp lại**: kéo khóa `50` từ gốc `N6` xuống giữa `N4` và `N5`, tạo thành nút trong `[50, 70]` với 3 nhánh con `[N0, N2, N3]`, và giải phóng `N5`.
     Lúc này gốc `N6` tụt xuống còn `0` khóa (`1` con là `N4`) $\implies$ **Co gốc (`Root Collapse`)**! `N4` trở thành gốc mới, `N6` được giải phóng vào `free_list`, và **chiều cao cây giảm từ `3` xuống còn `2` tầng**!
  2. Trên cây mới cao 2 tầng (gốc `[50, 70]` trỏ xuống `N0=[20,30,40]`, `N2=[60, ...]`, `N3=[70,80,90]`): khi gọi `remove(&50)`, `N2` còn `[60]` (`1 < 2`). Trong gốc mới, `N2` (ở `child_idx = 1`) nhìn sang **anh em trái `N0`** trước: `N0` đang có `3 > min_leaf (2)` khóa! Vì thế `N2` **vay `40` từ cuối `N0`** (hoặc nếu không có anh em trái thừa thì cũng có anh em phải `N3` có `3 > 2` khóa!), `N0` còn `[20, 30]`, `N2` thành `[40, 60]`, và khóa phân tách trên gốc đổi từ `50` thành **`40`**. Cả gốc lẫn chuỗi lá giữ nguyên chiều cao `2`.
</details>

---

### 4. Khóa Tuần Tự vs UUID v4, Tách Lệch Rìa Phải (`RightEdgeSkew`), Nạp Hàng Loạt (`bulk_load`) & Kiểm Soát Đồng Thời (`Latch Crabbing`)

Ở tầng thiết kế hệ thống thực tế, hai B+ Tree có cùng mã nguồn nhưng nhận **hai phân phối khóa đầu vào khác nhau** có thể cho hiệu năng ghi và dung lượng lưu trữ cách nhau tới một bậc độ lớn. Đây chính là lý do tại sao câu hỏi thiết kế *"nên chọn `BIGSERIAL` / `UUID v7` hay `UUID v4` làm khóa chính?"* luôn xuất hiện trong mọi cuộc phỏng vấn thiết kế hệ thống lưu trữ.

1. **Định lý Độ đầy của Yao (1978) cho Khóa Ngẫu nhiên (`UUID v4`)**:
   Khi khóa mới xuất hiện theo phân phối đều ngẫu nhiên (như `UUID v4` hoặc giá trị băm SHA-256), mỗi nút lá đầy bị tách đôi đều đặn thành hai nút đầy `50%`, sau đó cả hai tiếp tục nhận các khóa ngẫu nhiên mới với xác suất tỉ lệ với độ dài vùng khóa của chúng. Bằng phân tích chuỗi Markov, Andrew Yao chứng minh rằng tỉ lệ lấp đầy kỳ vọng ở trạng thái ổn định hội tụ về:
   $$\text{Fill Factor}_{\text{random}} \approx \ln 2 \approx 69,3\%$$
   Hệ quả trực tiếp là **cây phình to hơn ~44%**, tiêu tốn gần một phần ba dung lượng đệm RAM vô ích và làm mọi lần chèn đều có nguy cơ trượt bộ nhớ đệm (`Buffer Miss`), buộc `BufferPoolManager` phải đọc trang đĩa lên trước khi chèn (*read-before-write*).
2. **Nghịch lý Tách đôi cho Khóa Tuần tự (`SERIAL` / `UUID v7`) & Chiến lược `RightEdgeSkew`**:
   Khi chèn các khóa tăng dần (`1, 2, 3, ...` hoặc `UUID v7` có 48 bit đầu là dấu thời gian mili-giây đơn điệu), mọi lần chèn đều rơi vào **đúng một trang lá nóng tận cùng bên phải** (`next_leaf == None`). Nhưng hãy chú ý một bẫy thiết kế tinh tế: nếu bạn áp dụng máy móc phép tách chia đôi `50/50` (`SplitPolicy::Balanced`) lên lá tận cùng bên phải đó, nửa bên trái sau khi bị tách ra **sẽ không bao giờ nhận thêm bất kỳ khóa tăng dần nào nữa**, nên toàn bộ cây bị kẹt vĩnh viễn ở độ đầy **chỉ `50%`** — thậm chí còn tệ hơn `UUID v4`!
   Vì lý do đó, các động cơ sản xuất như MySQL InnoDB và PostgreSQL (`nbtree`) áp dụng tối ưu **tách lệch rìa phải (`SplitPolicy::RightEdgeSkew`)**: khi phát hiện trang bị tràn chính là trang lá tận cùng bên phải (`next_leaf.is_none()`), thay vì cắt đôi `50/50`, thuật toán giữ lại gần như toàn bộ khóa cũ ở trang trái (`keys.len() - 1`, tức `~100%` sức chứa!) và chỉ đẩy phần tử mới nhất sang trang lá mới bên phải. Trên thực nghiệm của `ch33` với `500` khóa tăng dần (`max_keys = 16`), chiến lược `Balanced` chỉ đạt **`50,4%`** độ đầy lá trong khi `RightEdgeSkew` đạt tới **`97,7%`**, cắt giảm gần một nửa số trang lá cần ghi xuống đĩa!
3. **Nạp Hàng Loạt từ Dưới Lên (`bulk_load` — `CREATE INDEX`)**:
   Khi tạo chỉ mục trên một bảng đã có sẵn năm mươi triệu dòng, việc gọi `tree.insert(k, v)` năm mươi triệu lần từ gốc xuống lá vừa chậm chạp vừa phân mảnh nút. Thuật toán **`bulk_load`** thực hiện theo quy trình ba pha tốc độ cao: (1) quét toàn bộ dữ liệu và sắp xếp ngoài (*External Merge Sort*) một lần duy nhất theo thứ tự tăng dần; (2) đóng gói trực tiếp chuỗi các nút lá liên tiếp đạt đúng tỉ lệ lấp đầy mục tiêu `fill_pct` (thường là `90%` để chừa `10%` khoảng thở cho các lệnh `UPDATE`/`INSERT` phát sinh sau này mà không tách trang ngay lập tức); (3) dựng các tầng nút trong từ dưới lên trên chỉ trong độ phức tạp tuyến tính $O(N)$ theo luồng ghi tuần tự hoàn toàn trên đĩa.
4. **Cầu nối tới Kiểm soát Đồng thời: *Latch Crabbing* & *B-link Tree***:
   Khi mở rộng cây B+ Tree sang môi trường đa luồng (liên kết trực tiếp sang [Chương 35](./chuong_35.md)), nhiều luồng không thể khóa cứng toàn bộ cây bằng một `Mutex<BPlusTree>` duy nhất vì nút gốc sẽ trở thành điểm nghẽn cổ chai. Kỹ thuật tiêu chuẩn **Latch Crabbing (Lock Coupling)** giải quyết vấn đề như sau: luồng đi xuống lấy chốt đọc/ghi của cha $\rightarrow$ lấy chốt của con $\rightarrow$ kiểm tra xem con có **"an toàn"** không (khi chèn: `keys.len() < max_keys`, tức không có nguy cơ tách nút lan ngược lên cha; khi xóa: `keys.len() > min_keys`, tức không có nguy cơ vay/gộp); ngay khi thấy con an toàn, luồng **nhả lập tức toàn bộ chốt của các nút tổ tiên bên trên**! Cao cấp hơn nữa, PostgreSQL dùng kiến trúc **B-link Tree (Lehman–Yao)**: mỗi nút (kể cả nút trong!) lưu thêm khóa trần `high_key` và con trỏ `right_sibling`, cho phép luồng đọc **không cần giữ hai chốt đồng thời** khi đi xuống cây mà chỉ cần đi ngang sang phải nếu một luồng ghi vừa kịp tách nút ngay trước mũi nó.

<details><summary><b>Kiểm tra tư duy #4 — Mở xem phân tích</b></summary>

Một dịch vụ lưu trữ nhật ký sự kiện IoT đang xử lý `10.000` lượt ghi/giây và sử dụng `BPlusTree` kích thước trang `4KB` (`max_keys = 200`). Đội kỹ thuật thử nghiệm ba kịch bản khác nhau:
- Kịch bản A: Khóa `UUID v4` ngẫu nhiên dùng `Balanced` split.
- Kịch bản B: Khóa `UUID v7` tăng gần như đơn điệu theo mili-giây dùng `Balanced` split.
- Kịch bản C: Khóa `UUID v7` tăng gần như đơn điệu dùng `RightEdgeSkew` split (hoặc `bulk_load` với `fill_pct = 90` cho dữ liệu lịch sử).

Hãy dự đoán thứ tự xếp hạng **từ tốn ít dung lượng trang lá nhất đến tốn nhiều nhất**, và giải thích vì sao Kịch bản B có thể còn hao trang hơn Kịch bản A dù `UUID v7` có tính cục bộ tốt hơn hẳn cho Buffer Pool!

- **Phân tích**:
  Thứ tự tiết kiệm trang lá từ tốt nhất đến tệ nhất là: **Kịch bản C (~`90–98%` độ đầy) > Kịch bản A (~`69%` độ đầy theo định lý Yao) > Kịch bản B (~`50%` độ đầy)**.
  Lý do tưởng chừng nghịch lý khiến Kịch bản B tốn đĩa hơn Kịch bản A về dung lượng thuần túy nằm ở phép tách đôi: với `UUID v4` (A), các lá nửa đầy `50%` tiếp tục nhận thêm khóa mới rải đều nên độ đầy trung bình tiến về $\ln 2 \approx 69\%$; còn với `UUID v7` (B), một khi lá bên trái bị tách đôi để lại `100` khóa và lá mới chuyển sang rìa phải, hầu như không còn khóa có dấu thời gian cũ nào quay lại lá trái nữa, khiến mọi trang lá cũ đóng băng vĩnh viễn ở mức ~`50%`! Tuy nhiên về mặt **IOPS đọc/ghi và tỉ lệ trúng Buffer Pool**, Kịch bản B vẫn vượt trội A ở khả năng chỉ chạm đúng vài trang nóng rìa phải; và khi kết hợp `UUID v7` với **`RightEdgeSkew` (Kịch bản C)**, ta thu được **cả hai thế giới tốt nhất**: độ đầy đạt ~`98%` lẫn toàn bộ lượt ghi tập trung vào đúng `1` trang lá nóng trong RAM!
</details>

---

### 5. Mô Hình Sở Hữu Rust 2024, Kho Trang `NodeId` vs `Rc<RefCell>`, & Aquascope `[R W O]`

Nếu cài đặt B+ Tree bằng C/C++, cấu trúc dữ liệu thường là con trỏ thô `BPlusNode* children[]` kèm `BPlusNode* next_leaf`. Nhưng ngay khi chuyển sang Rust an toàn (`#![forbid(unsafe_code)]`), thiết kế con trỏ trực tiếp lập tức đụng phải **hai bức tường sở hữu**:

1. **Một nút lá có tới hai chủ sở hữu đồng thời**: Nút lá thứ `i` vừa là con trong `children[k]` của nút cha `Internal`, vừa là đích trỏ của `next_leaf` từ nút lá thứ `i - 1` bên trái! Vì quy tắc sở hữu duy nhất của Rust không cho phép hai `Box<BPlusNode>` cùng sở hữu một vùng nhớ Heap, người mới viết Rust thường phải bọc toàn bộ cây bằng **`Rc<RefCell<BPlusNode>>`** (giống bẫy danh sách liên kết ở [Chương 27](./chuong_27.md)). Cách tiếp cận `Rc<RefCell<...>>` mang lại ba hệ lụy nghiêm trọng: (a) tốn bộ nhớ đếm tham chiếu và kiểm tra mượn động lúc chạy; (b) đánh mất kiểm tra tĩnh — một bug trong phép tách hoặc gộp nút dễ gây **`panic!` `BorrowMutError`** lúc chạy khi vô tình mượn kép cùng một lá qua đường cha và đường `next_leaf`; (c) mọi hàm trả về giá trị `&V` từ `get()` trở nên bất khả thi vì `Ref<'_, BPlusNode>` gắn chặt với thanh ghi mượn tạm thời của `RefCell`.
2. **Kho trang Arena `Vec<Option<BPlusNode<K, V>>>` + `NodeId` + `free_list`**: Thay cho rừng `Rc<RefCell>`, `BPlusTree` trong `ch33` đặt toàn bộ các nút vào một kho mảng phẳng `nodes: Vec<Option<BPlusNode<K, V>>>` và dùng chỉ số nguyên `NodeId = usize` (chính là hình ảnh phản chiếu của `page_id` trên đĩa!). Không chỉ loại bỏ hoàn toàn `unsafe` và mọi chu trình tham chiếu, `NodeId` là kiểu `Copy`, giúp việc lưu `next_leaf: Option<NodeId>` và tái sử dụng các slot đã gộp qua `free_list: Vec<NodeId>` trở nên tự nhiên tuyệt đối, đồng thời cho phép `get(&key)` trả thẳng tham chiếu không sao chép `Option<&V>` gắn trực tiếp với vòng đời của `&self`!

Quan trọng hơn nữa, hãy quan sát cách trình kiểm tra mượn của Rust (**Aquascope `[R W O]`**) bảo vệ hai điểm dễ gây lỗi nhất của chỉ mục B+ Tree ngay tại thời điểm biên dịch:

```text
MÃ NGUỒN RUST                                QUYỀN AQUASCOPE CỦA `tree`    LỖI C++ TƯƠNG ĐƯƠNG ĐƯỢC CHẶN TĨNH
─────────────────────────────────────────────────────────────────────────────────────────────────────────────────
[VẾT 1: CHẶN DÙNG SAU PHÂN TÁCH / GỘP NÚT (`E0502`)]
1. let mut tree = BPlusTree::new();
   tree.insert(30, "Bình");                  tree: [R W O]
2. let val = tree.get(&30).unwrap();         tree: [R - -]                `val` trỏ thẳng vào mảng `values`
                                             val : [R - O] (mượn `&tree`) bên trong `tree.nodes[leaf_id]`!
3. tree.insert(40, "Khánh");  // LỖI E0502!  cần tree: [- W -]            Nếu C++ cho phép chạy dòng 3:
                                             NHƯNG `tree` chỉ còn [R - -]!  1. `insert` làm tách lá hoặc `Vec::push`
                                                                               cấp phát lại vùng nhớ Heap mới!
4. println!("{val}");                        kéo dài borrow qua dòng 3      2. `val` trở thành CON TRỎ TREO (UB)!

[VẾT 2: CHẶN MƯỢN KHẢ BIẾN KÉP TRONG ĐỆ QUY ARENA (`E0499`)]
   // ❌ Trong `insert_rec(&mut self, id: NodeId, ...)`:
   // match self.node_mut(id) {               self: [- - -] (mượn `&mut self` kéo dài hết nhánh match!)
   //     BPlusNode::Internal { children, .. } => {
   //         self.insert_rec(children[idx], ..);  // LỖI E0499! Không thể gọi `&mut self` trong khi `children` đang mượn `&mut self`!
   //     }
   // }
   // ✅ Giải pháp chuẩn trong `ch33`:
   // Dùng khối `match self.node(id)` trích xuất kiểu `Copy` `Step::Descend(idx, children[idx])` -> kết thúc mượn `self` (NLL)!
   // Sau đó gọi `self.insert_rec(child, ...)` với toàn quyền `self: [R W O]`!
```

Chính hai vết kiểm tra tĩnh trên biến toàn bộ hợp đồng an toàn bộ nhớ của một động cơ chỉ mục phức tạp thành **định lý được trình biên dịch chứng minh lúc biên dịch**:
- Chừng nào một lát cắt kết quả `&V` (từ `get`) hay một bộ lặp lười `BPlusRangeIter<'_, K, V>` còn đang được sử dụng, mọi thao tác `insert` hoặc `remove` làm thay đổi cấu trúc cây đều bị chặn đứng bằng **`E0502`**.
- Bên trong các hàm đệ quy tách và tái cân bằng như `insert_rec`, `split_leaf` và `rebalance_leaf`, việc trích xuất các `NodeId` (`usize: Copy`) hoặc biến cấu hình (`let policy = self.split_policy;`) thành giá trị tách rời trước khi mượn khả biến `self.node_mut(id)` giúp loại bỏ 100% lỗi **`E0499`** mà không phải viện tới `unsafe` hay con trỏ thô.

---

### 6. Đối Chiếu Liên Ngôn Ngữ & Chuẩn Mực Rust 2024 (*Effective Rust*)

Bảng dưới đây đặt kiến trúc chỉ mục B-Tree & B+ Tree bằng **Rust 2024** bên cạnh các mô hình phổ biến trong `C / C++` và nhóm ngôn ngữ có bộ thu gom rác (`Python / JS / Go`):

| Tiêu chí kỹ thuật | `C / C++` | `Python / JS / Go` | `Rust 2024` |
|---|---|---|---|
| **Liên kết anh em lá (`next_leaf`)** | Con trỏ thô `LeafNode* next` dễ thành con trỏ treo nếu quên cập nhật hoặc giải phóng nhầm trong phép gộp `merge` | Tham chiếu đối tượng quản lý bởi GC; dễ tạo đồ thị đối tượng phân mảnh khiến GC mất thời gian quét toàn cây | Kho trang phẳng `Vec<Option<BPlusNode>>` + `NodeId` + `free_list`: **0 `Rc`**, **0 `unsafe`**, thu hồi slot tức thì sau `merge` |
| **An toàn bộ lặp khi tách/xóa (`Use-After-Split`)** | Giữ `Iterator` hoặc `&V` xuyên qua `insert`/`erase` gây **Iterator Invalidation** (UB đọc rác im lặng) | Thường ném ngoại lệ `RuntimeError: changed size during iteration` hoặc làm lộ trạng thái nửa tách nếu thiếu khóa | **Chặn tĩnh bằng `E0502` lúc biên dịch**: bộ lặp `BPlusRangeIter<'a>` giữ mượn `&'a self`, không thể đột biến cây khi đang quét |
| **Tính cục bộ bộ nhớ đệm CPU (Cache Locality)** | Đạt cục bộ cao nếu tự viết arena phẳng, nhưng dễ vướng lỗi căn chỉnh (*alignment*) và *strict aliasing* | Node là các đối tượng cấp phát rời rạc trên Heap GC (truy cập qua 1–2 lớp con trỏ ẩn), gây nhiều *cache miss* | Mỗi `BPlusNode` đặt mảng khóa/giá trị liền kề trong `Vec`, truyền khóa qua lát cắt không cấp phát |
| **Ràng buộc thứ tự khóa (`Ord`)** | Dùng *template* C++: thông báo lỗi dài hàng trăm dòng nếu thiếu `operator<` hoặc so sánh không thỏa *strict weak ordering* | Kiểm tra kiểu động lúc chạy (`TypeError` trong Python/JS); Go cần hàm so sánh thủ công hoặc `cmp.Ordered` | Ràng buộc tường minh `K: Ord + Clone` tại các khối `impl`, bắt lỗi thiếu thứ tự toàn phần bằng thông điệp gọn **`E0277`** |
| **Chi phí kiểm thử & an toàn** | Cần AddressSanitizer / Valgrind / Fuzzing mới phát hiện hỏng con trỏ lá hoặc tràn chỉ số sau khi tách | An toàn bộ nhớ nhưng trả giá bằng tạm dừng GC (*GC pause*) và chi phí bộ nhớ trên từng nút | `#![forbid(unsafe_code)]`, **0 `#[allow(dead_code)]`**, kiểm chứng chéo toàn bộ bất biến qua `check_invariants()` và `BTreeMap` |

#### Năm Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Dùng `Rc<RefCell<BPlusNode<K, V>>>` cho cấu trúc cây có con trỏ ngang `next_leaf`**:
   - ❌ **Đối mẫu**: Bọc mọi nút trong `Rc<RefCell<...>>` để cả nút cha và lá bên trái cùng giữ được con trỏ tới một lá; dẫn tới chi phí tăng/giảm bộ đếm tham chiếu ở mọi bước duyệt, nguy cơ `panic!` `BorrowMutError` khi đang đi qua cây, và không thể trả về tham chiếu `&V` gọn nhẹ từ `get()`.
   - ✅ **Chuẩn mực**: Dùng kho trang chỉ số arena `Vec<Option<BPlusNode<K, V>>>` với `NodeId = usize` và `free_list: Vec<NodeId>` để quản lý đồng thời cây phân cấp lẫn chuỗi ngang `next_leaf` trong 100% Safe Rust, tái sử dụng bộ nhớ ngay sau khi gộp nút.
2. **Dùng điều kiện `partition_point(|k| *k < key)` khi định tuyến tìm kiếm B+ Tree**:
   - ❌ **Đối mẫu**: Copy thói quen từ B-Tree truyền thống hoặc `lower_bound` dùng dấu `<` thay cho `<=`, khiến mọi khóa trùng đúng với khóa phân tách `separator` (vốn được *copy-up* từ `right_keys[0]`) bị rẽ nhầm sang nhánh con bên trái và biến mất khỏi `get()` lẫn `remove()`.
   - ✅ **Chuẩn mực**: Duy trì bất biến thống nhất: nhánh `children[i]` chứa mọi khóa thỏa `keys[i - 1] <= k < keys[i]`, và mọi phép định tuyến xuống tầng con trong `find_leaf`, `insert_rec` và `remove_rec` đều dùng thống nhất `keys.partition_point(|k| k <= key)`.
3. **Giữ tham chiếu `&mut self.nodes[id]` xuyên qua lời gọi đệ quy hoặc đọc trường cấu hình `self.split_policy`**:
   - ❌ **Đối mẫu**: Đọc khớp mẫu `match &mut self.nodes[id]` rồi gọi thẳng `self.insert_rec(children[idx], ...)` hoặc đọc `self.split_policy` bên trong cùng khối mượn, dẫn tới xung đột mượn khả biến kép **`E0499`** hoặc **`E0502`**; nhiều người vội vàng dùng `.clone()` cả nút hoặc `unsafe` con trỏ để né.
   - ✅ **Chuẩn mực**: Chia thao tác thành hai bước rạch ròi: bước 1 mượn ngắn `&self` (hoặc copy ra `let policy = self.split_policy;`) để suy ra hành động dạng chỉ số `Step` (`usize: Copy`), rồi kết thúc mượn nhờ NLL; bước 2 mới thực hiện đệ quy hoặc đột biến `self.node_mut(id)`.
4. **Ràng buộc cứng `K: Ord + Copy` trên cả định nghĩa `struct`/`enum` lẫn mọi khối `impl`**:
   - ❌ **Đối mẫu**: Bắt buộc `K: Ord + Copy` ngay trên `enum BPlusNode<K: Ord + Copy, V>` khiến cây chỉ mục hoàn toàn vô dụng với khóa chuỗi `String`, khóa tổng hợp đa cột `(String, u64)`, hoặc `Vec<u8>`.
   - ✅ **Chuẩn mực**: Không đặt ràng buộc trait dư thừa trên định nghĩa `struct BPlusTree<K, V>` và `enum BPlusNode<K, V>`, chỉ đặt **`K: Ord + Clone, V: Clone`** trên các khối `impl` — vừa hỗ trợ mọi kiểu `Copy` (`i32`, `u64`, `Rid`) vừa hỗ trợ hoàn hảo `String` và khóa tổng hợp.
5. **Luôn cấp phát `Vec<(K, V)>` chứa trọn dải kết quả khi truy vấn chỉ cần `LIMIT k` phần tử đầu**:
   - ❌ **Đối mẫu**: Gọi `tree.range(0, 1_000_000)` để gom toàn bộ một triệu phần tử vào Heap rồi mới lấy `.into_iter().take(5)` cho truy vấn phân trang `LIMIT 5`, làm lãng phí bộ nhớ và đọc sạch hàng vạn trang lá dư thừa.
   - ✅ **Chuẩn mực**: Cung cấp bộ lặp lười không cấp phát `BPlusRangeIter<'a, K, V>` (`tree.range_iter(lo, hi).take(5)`) chỉ định vị đúng một lá đầu tiên qua `partition_point` và nhảy sang `next_leaf` theo nhu cầu kéo dữ liệu, kèm kiểm tra sớm `if min_key > max_key` để thoát ngay trong $O(1)$.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Hãy tự tay biên dịch và chạy năm thí nghiệm độc lập dưới đây bằng `rustc --edition 2024`. Mỗi thí nghiệm tập trung kiểm chứng trực tiếp một cơ chế từ toán học trang 4KB đến tách/vay/gộp nút và tối ưu hóa độ đầy lá:

### Thí nghiệm 1: Giải phẫu Hình học Trang 4KB — Đo Fan-out & Chiều cao B-Tree vs B+ Tree trên 50 Triệu Dòng

```rust
struct PageMath {
    page_size: usize,
    header_bytes: usize,
    key_bytes: usize,
    ptr_bytes: usize,
    payload_bytes: usize,
}

impl PageMath {
    fn fanouts(&self) -> (usize, usize, usize) {
        let entry_space = self.page_size - self.header_bytes - self.ptr_bytes;
        let bplus_fanout = entry_space / (self.key_bytes + self.ptr_bytes) + 1;
        let bplus_leaf_cap = entry_space / (self.key_bytes + self.payload_bytes);
        let btree_order = entry_space / (self.key_bytes + self.payload_bytes + self.ptr_bytes) + 1;
        (btree_order, bplus_fanout, bplus_leaf_cap)
    }
}

fn height_bplus(n: u64, fanout: usize, leaf_cap: usize) -> usize {
    let mut h = 1usize;
    let mut cap = leaf_cap as u128;
    while cap < n as u128 {
        cap = cap.saturating_mul(fanout as u128);
        h += 1;
    }
    h
}

fn height_btree(n: u64, order: usize) -> usize {
    let mut h = 1usize;
    let mut pow = order as u128;
    while pow.saturating_sub(1) < n as u128 {
        pow = pow.saturating_mul(order as u128);
        h += 1;
    }
    h
}

fn main() {
    let clustered = PageMath {
        page_size: 4096,
        header_bytes: 24,
        key_bytes: 8,
        ptr_bytes: 4,
        payload_bytes: 200,
    };
    let (btree_ord, bp_fanout, bp_leaf) = clustered.fanouts();
    let n = 50_000_000;
    let h_btree = height_btree(n, btree_ord);
    let h_bplus = height_bplus(n, bp_fanout, bp_leaf);
    assert_eq!((btree_ord, bp_fanout, bp_leaf), (20, 340, 19));
    assert_eq!((h_btree, h_bplus), (6, 4));
    println!(
        "Thí nghiệm 1 OK (50M bản ghi 200B): B-Tree bậc {} -> {} tầng; B+ Tree fan-out {} -> {} tầng",
        btree_ord, h_btree, bp_fanout, h_bplus
    );
}
```

### Thí nghiệm 2: Phân Tách `copy-up` vs `move-up` & Chứng Minh Bẫy Định Tuyến `partition_point`

```rust
#[derive(Debug)]
enum MiniNode {
    Internal { keys: Vec<i32>, children: Vec<usize> },
    Leaf { keys: Vec<i32>, next: Option<usize> },
}

fn find_leaf_correct(nodes: &[MiniNode], mut id: usize, key: i32) -> usize {
    while let MiniNode::Internal { keys, children } = &nodes[id] {
        // ✅ Đúng: đếm khóa <= key để đưa `key == separator` sang lá phải.
        let idx = keys.partition_point(|k| *k <= key);
        id = children[idx];
    }
    id
}

fn find_leaf_buggy(nodes: &[MiniNode], mut id: usize, key: i32) -> usize {
    while let MiniNode::Internal { keys, children } = &nodes[id] {
        // ❌ Bẫy phổ biến: dùng `<` khiến `key == 30` rẽ nhầm sang lá trái [10, 20]!
        let idx = keys.partition_point(|k| *k < key);
        id = children[idx];
    }
    id
}

fn main() {
    // Cây sau khi chèn [10, 20, 30, 40] và tách lá tại mid=2:
    // Khóa 30 được COPY-UP lên Gốc (node 2) nhưng VẪN nằm ở Lá phải (node 1).
    let nodes = vec![
        MiniNode::Leaf { keys: vec![10, 20], next: Some(1) },
        MiniNode::Leaf { keys: vec![30, 40], next: None },
        MiniNode::Internal { keys: vec![30], children: vec![0, 1] },
    ];
    let root = 2;

    let leaf_ok = find_leaf_correct(&nodes, root, 30);
    let leaf_bad = find_leaf_buggy(&nodes, root, 30);
    assert_eq!(leaf_ok, 1);
    assert_eq!(leaf_bad, 0);

    if let MiniNode::Leaf { keys, next, .. } = &nodes[leaf_ok] {
        assert!(keys.binary_search(&30).is_ok());
        assert_eq!(*next, None);
    }
    if let MiniNode::Leaf { keys, next, .. } = &nodes[leaf_bad] {
        assert!(keys.binary_search(&30).is_err(), "nhầm lá làm mất khóa 30!");
        assert_eq!(*next, Some(leaf_ok));
    }
    println!("Thí nghiệm 2 OK: `<=` đi vào lá {leaf_ok} chứa 30; `<` lạc sang lá {leaf_bad}.");
}
```

### Thí nghiệm 3: Quét Dải Không Quay Lui qua `next_leaf` & Bộ Lặp Lười `LIMIT 3`

```rust
enum PageNode {
    Internal { keys: Vec<i32>, children: Vec<usize> },
    Leaf { keys: Vec<i32>, vals: Vec<&'static str>, next: Option<usize> },
}

struct LazyRange<'a> {
    nodes: &'a [PageNode],
    cur_leaf: Option<usize>,
    pos: usize,
    max_key: i32,
    leaves_visited: usize,
}

impl<'a> Iterator for LazyRange<'a> {
    type Item = (i32, &'static str);

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            let id = self.cur_leaf?;
            let PageNode::Leaf { keys, vals, next } = &self.nodes[id] else {
                unreachable!()
            };
            if self.pos < keys.len() {
                let k = keys[self.pos];
                if k > self.max_key {
                    self.cur_leaf = None;
                    return None;
                }
                let item = (k, vals[self.pos]);
                self.pos += 1;
                return Some(item);
            }
            self.cur_leaf = *next;
            self.pos = 0;
            if self.cur_leaf.is_some() {
                self.leaves_visited += 1;
            }
        }
    }
}

fn main() {
    let nodes = vec![
        PageNode::Leaf { keys: vec![10, 20], vals: vec!["A", "B"], next: Some(1) },
        PageNode::Leaf { keys: vec![30, 40], vals: vec!["C", "D"], next: Some(2) },
        PageNode::Leaf { keys: vec![50, 60], vals: vec!["E", "F"], next: Some(3) },
        PageNode::Leaf { keys: vec![70, 80], vals: vec!["G", "H"], next: None },
        PageNode::Internal { keys: vec![30, 50, 70], children: vec![0, 1, 2, 3] },
    ];
    let mut id = 4usize;
    let start_key = 30;
    while let PageNode::Internal { keys, children } = &nodes[id] {
        id = children[keys.partition_point(|k| *k <= start_key)];
    }
    let pos = match &nodes[id] {
        PageNode::Leaf { keys, .. } => keys.partition_point(|k| *k < start_key),
        _ => unreachable!(),
    };
    let mut cursor = LazyRange {
        nodes: &nodes,
        cur_leaf: Some(id),
        pos,
        max_key: 80,
        leaves_visited: 1,
    };
    let top3: Vec<_> = cursor.by_ref().take(3).collect();
    assert_eq!(top3, vec![(30, "C"), (40, "D"), (50, "E")]);
    assert_eq!(cursor.leaves_visited, 2, "chỉ chạm đúng 2 lá thay vì cả 4 lá!");
    println!("Thí nghiệm 3 OK: LIMIT 3 trả về {:?}, chỉ đọc {} trang lá.", top3, cursor.leaves_visited);
}
```

### Thí nghiệm 4: Vay Mượn (`Borrow`), Gộp Trang (`Merge`), Co Gốc & Tái Chế Arena `free_list`

```rust
#[derive(Debug)]
struct ArenaLeaf {
    keys: Vec<i32>,
    next: Option<usize>,
}

struct TwoLeafParent {
    sep: i32,
    nodes: Vec<Option<ArenaLeaf>>,
    free_list: Vec<usize>,
}

impl TwoLeafParent {
    fn remove_from_left_and_rebalance(&mut self, key: i32, min_keys: usize) -> &'static str {
        let left = self.nodes[0].as_mut().unwrap();
        let pos = left.keys.binary_search(&key).unwrap();
        left.keys.remove(pos);

        if left.keys.len() >= min_keys {
            return "no_rebalance";
        }
        let right_len = self.nodes[1].as_ref().unwrap().keys.len();
        if right_len > min_keys {
            // Vay khóa nhỏ nhất từ lá phải và cập nhật mốc phân tách trên cha
            let borrowed = self.nodes[1].as_mut().unwrap().keys.remove(0);
            let new_sep = self.nodes[1].as_ref().unwrap().keys[0];
            self.nodes[0].as_mut().unwrap().keys.push(borrowed);
            self.sep = new_sep;
            "borrowed_from_right"
        } else {
            // Gộp lá phải vào lá trái, nối next_leaf và trả slot 1 về free_list
            let mut absorbed = self.nodes[1].take().unwrap();
            self.free_list.push(1);
            let left = self.nodes[0].as_mut().unwrap();
            left.keys.append(&mut absorbed.keys);
            left.next = absorbed.next;
            "merged_and_freed_slot"
        }
    }
}

fn main() {
    let mut case_borrow = TwoLeafParent {
        sep: 30,
        nodes: vec![
            Some(ArenaLeaf { keys: vec![10, 20], next: Some(1) }),
            Some(ArenaLeaf { keys: vec![30, 40, 50], next: None }),
        ],
        free_list: Vec::new(),
    };
    assert_eq!(case_borrow.remove_from_left_and_rebalance(10, 2), "borrowed_from_right");
    assert_eq!(case_borrow.sep, 40);
    assert_eq!(case_borrow.nodes[0].as_ref().unwrap().keys, vec![20, 30]);

    let mut case_merge = TwoLeafParent {
        sep: 30,
        nodes: vec![
            Some(ArenaLeaf { keys: vec![10, 20], next: Some(1) }),
            Some(ArenaLeaf { keys: vec![30, 40], next: Some(99) }),
        ],
        free_list: Vec::new(),
    };
    assert_eq!(case_merge.remove_from_left_and_rebalance(10, 2), "merged_and_freed_slot");
    assert_eq!(case_merge.nodes[0].as_ref().unwrap().keys, vec![20, 30, 40]);
    assert_eq!(case_merge.nodes[0].as_ref().unwrap().next, Some(99));
    assert_eq!(case_merge.free_list, vec![1]);
    println!("Thí nghiệm 4 OK: Borrow giữ 2 lá, Merge nối next_leaf và tái chế slot 1.");
}
```

### Thí nghiệm 5: So Sánh Độ Đầy Nút Lá giữa `Balanced` Split, `RightEdgeSkew` và `Random UUID v4`

```rust
fn simulate_leaf_fills(keys: &[u64], max_keys: usize, right_edge_skew: bool) -> f64 {
    let mut leaves: Vec<Vec<u64>> = vec![Vec::new()];
    for &k in keys {
        let leaf_idx = leaves.partition_point(|leaf| leaf.last().is_some_and(|&max| max < k));
        let target = if leaf_idx == leaves.len() { leaves.len() - 1 } else { leaf_idx };
        let is_rightmost = target + 1 == leaves.len();
        let leaf = &mut leaves[target];
        let pos = leaf.partition_point(|&x| x < k);
        if pos < leaf.len() && leaf[pos] == k {
            continue;
        }
        leaf.insert(pos, k);
        if leaf.len() > max_keys {
            let cut = if right_edge_skew && is_rightmost {
                leaf.len() - 1
            } else {
                leaf.len() / 2
            };
            let right = leaf.split_off(cut);
            leaves.insert(target + 1, right);
        }
    }
    let total_keys: usize = leaves.iter().map(Vec::len).sum();
    (total_keys as f64) * 100.0 / ((leaves.len() * max_keys) as f64)
}

fn lcg_keys(n: usize) -> Vec<u64> {
    let mut x = 0x9E37_79B9_7F4A_7C15u64;
    (0..n)
        .map(|_| {
            x = x.wrapping_mul(6364136223846793005).wrapping_add(1);
            x
        })
        .collect()
}

fn main() {
    let seq: Vec<u64> = (0..1_000).collect();
    let rnd = lcg_keys(1_000);

    let seq_bal = simulate_leaf_fills(&seq, 16, false);
    let seq_skew = simulate_leaf_fills(&seq, 16, true);
    let rnd_bal = simulate_leaf_fills(&rnd, 16, false);

    assert!(seq_bal < 55.0);
    assert!(seq_skew > 95.0);
    assert!((60.0..=78.0).contains(&rnd_bal));
    println!(
        "Thí nghiệm 5 OK: Tuần tự Balanced={:.1}%, Tuần tự Skew={:.1}%, Ngẫu nhiên={:.1}% (Yao ln2)",
        seq_bal, seq_skew, rnd_bal
    );
}
```

> **Mã nguồn chuẩn thực hành đầy đủ (`code/ch33/src/main.rs`)**: Cài đặt hoàn chỉnh bộ tính toán `PageGeometry`, `ClassicBTree<K, V>`, `BPlusTree<K, V>` (hỗ trợ `max_keys >= 3`, `SplitPolicy::Balanced` / `RightEdgeSkew`, `remove` có vay/gộp/co gốc và tái chế `free_list`, `bulk_load`, `range_iter` không cấp phát, `first`/`last`, `LookupStats`) bằng 100% Safe Rust (`#![forbid(unsafe_code)]`, `0` cảnh báo với `-D warnings`, `0` `#[allow(dead_code)]`) kèm **25 unit tests** chạy hoàn toàn ngoại tuyến.

### Giải phẫu Kiến trúc Crate `ch33` & Bất biến Kỹ thuật

Toàn bộ crate [`code/ch33/src/main.rs`](./code/ch33/src/main.rs) được tổ chức thành bốn lớp cộng tác rõ ràng:

1. **Lớp Hình học Trang & Chi phí I/O (`PageGeometry`, `CapacityReport`, `BTreeError`)**:
   - Kiểm chứng kích thước đầu trang, kích thước khóa và con trỏ trang bằng phép trừ kiểm tra tràn `checked_sub`; tính chính xác hệ số phân nhánh của nút trong B+ Tree, sức chứa trang lá và bậc của B-Tree truyền thống trên trang `4KB`–`16KB`, đồng thời tính chiều cao lý thuyết cho bất kỳ quy mô bảng $N$ nào.
2. **Lớp B-Tree Truyền thống (`ClassicBNode<K, V>`, `ClassicBTree<K, V>`)**:
   - Đóng gói dữ liệu `V` trực tiếp trong cả nút trong lẫn nút lá để minh chứng khả năng trả về sớm ở tầng cao (`leaf_hops == 0` với khóa ở gốc) lẫn cái giá phải trả khi quét dải qua trung thứ tự (`range_with_stats` phải duyệt lại hàng loạt trang nội bộ).
3. **Lớp B+ Tree Sản xuất trên Kho Trang Arena (`BPlusNode<K, V>`, `BPlusTree<K, V>`, `SplitPolicy`, `TreeStats`)**:
   - Quản lý nút qua `nodes: Vec<Option<BPlusNode<K, V>>>` kết hợp `free_list: Vec<NodeId>` để vừa loại bỏ hoàn toàn `Rc<RefCell<...>>` và `unsafe`, vừa thu hồi toàn bộ slot sau các phép gộp trang.
   - Hỗ trợ đồng thời chèn tự cân bằng (`SplitPolicy::Balanced` và `SplitPolicy::RightEdgeSkew`), xóa có vay mượn / gộp nút / co gốc (`remove`), nạp hàng loạt từ dưới lên (`bulk_load`), đo thống kê chi tiết (`LookupStats`, `TreeStats`), và kiểm chứng toàn bộ bất biến cấu trúc (`check_invariants`).
4. **Lớp Truy vấn Đọc Không Sao Chép (`BPlusRangeIter<'a, K, V>`, `iter`, `range_iter`, `first`, `last`)**:
   - Cho phép quét tuần tự qua chuỗi `next_leaf` theo cơ chế kéo lười (`Iterator`), dừng sớm khi vượt cận trên `max_key` hoặc đủ số lượng `.take(k)` mà không cấp phát `Vec` trung gian.

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Dưới đây là 5 lỗi biên dịch Rust 2024 đặc trưng nhất khi tự thiết kế và sử dụng chỉ mục B-Tree và B+ Tree:

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **E0507** | `cannot move out of index of 'Vec<Box<DemoNode>>'` | Cố lấy quyền sở hữu một `Box<DemoNode>` ra khỏi lát cắt/vector thông qua phép gán trực tiếp `children[0]` khi chỉ có tham chiếu mượn `&DemoNode`. | Dùng tham chiếu mượn `&children[0]` khi đọc xuống tầng con, hoặc dùng thiết kế kho trang `NodeId` (`usize: Copy`) thay cho `Box` lồng nhau. |
| **E0277** | `the trait bound 'UnorderedKey: Ord' is not satisfied` | Kiểu khóa đưa vào B-Tree / B+ Tree chưa cài đặt thứ tự toàn phần `Ord` (hoặc thiếu `PartialOrd`, `Eq`, `PartialEq`), khiến phép chia nhánh nhị phân không xác định. | Gắn `#[derive(Eq, PartialEq, Ord, PartialOrd)]` hoặc cài thủ công `Ord` thỏa tính phản xạ, phản đối xứng và bắc cầu cho kiểu khóa. |
| **E0502** | `cannot borrow 'index' as mutable because it is also borrowed as immutable` | Đang giữ tham chiếu `&V` (từ `get`) hoặc bộ lặp `BPlusRangeIter<'_>` mượn `&index` rồi gọi `index.insert(...)` hay `index.remove(...)` có nguy cơ tách/gộp nút. | Chép giá trị cần giữ hoặc kết thúc vòng đời tham chiếu đọc trước khi gọi bất kỳ phương thức `&mut self` nào (nhờ NLL). |
| **E0499** | `cannot borrow 'self.nodes' as mutable more than once at a time` | Giữ tham chiếu `&mut self.nodes[id]` (hoặc `self.node_mut(id)`) xuyên qua lệnh đẩy nút mới `self.nodes.push(...)` hay gọi đệ quy `self.insert_rec(...)`. | Đọc chỉ số `NodeId` (`Copy`) qua `self.node(id)` trong một khối ngắn để kết thúc mượn trước, rồi mới mượn khả biến hoặc gọi đệ quy. |
| **E0596** | `cannot borrow 'ro' as mutable, as it is not declared as mutable` | Gọi `insert`, `remove` hoặc tạo lại cây trên một biến chỉ mục khai báo bất biến `let ro = ...`. | Khai báo biến cây bằng `let mut` tại điểm sở hữu, hoặc nhận `&mut BPlusTree<K, V>` trong chữ ký hàm cập nhật. |

### Chẩn đoán Thực tế từ `rustc --edition 2024` trên B+ Tree (`E0277`, `E0507`, `E0499`, `E0502`, `E0596`)

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (dùng `rust,ignore` để minh họa 2 pha kiểm tra của rustc)
struct UnorderedKey { id: u64 }

enum DemoNode {
    Leaf(Vec<i32>),
    Internal(Vec<Box<DemoNode>>),
}

struct MiniArena {
    nodes: Vec<Vec<i32>>,
}

impl MiniArena {
    fn broken_double_mut(&mut self, id: usize) {
        let cur = &mut self.nodes[id];
        self.nodes.push(vec![99]); // LỖI E0499: mượn khả biến kép `self.nodes`!
        cur.push(1);
    }
}

fn broken_examples(node: &DemoNode) {
    let mut map = std::collections::BTreeMap::new();
    map.insert(UnorderedKey { id: 1 }, "alpha"); // LỖI E0277: thiếu `Ord`!

    if let DemoNode::Internal(children) = node {
        let _owned = children[0]; // LỖI E0507: move `Box` ra khỏi `&Vec`!
    }

    let mut index = std::collections::BTreeMap::new();
    index.insert(30, "Bình");
    let borrowed = index.get(&30).unwrap();
    index.insert(40, "Khánh"); // LỖI E0502: Use-After-Split được chặn tĩnh!
    println!("{borrowed}");

    let ro = index;
    ro.insert(50, "Cường"); // LỖI E0596: biến bất biến!
}
```

Trình biên dịch `rustc --edition 2024` chạy qua hai pha rành mạch: ở pha 1, nếu còn thiếu trait `Ord` (`E0277`), `rustc` dừng sớm và gợi ý bổ sung `#[derive(Ord)]`:

```text
error[E0277]: the trait bound `UnorderedKey: Ord` is not satisfied
    --> /tmp/ch33_diag1.rs:10:9
     |
  10 |     map.insert(UnorderedKey { id: 1 }, "alpha"); // E0277
     |         ^^^^^^ ---------------------- `UnorderedKey` doesn't satisfy the trait bound
     |         |
     |         the trait `Ord` is not implemented for `UnorderedKey`
     |
note: required by a bound in `BTreeMap::<K, V, A>::insert`
    --> /usr/local/Cellar/rust/1.100.1/lib/rustlib/src/rust/library/alloc/src/collections/btree/map.rs:1048:12
     |
1046 |     pub fn insert(&mut self, key: K, value: V) -> Option<V>
1047 |     where
1048 |         K: Ord,
     |            ^^^ required by this bound in `BTreeMap::<K, V, A>::insert`
help: consider annotating `UnorderedKey` with `#[derive(Ord)]`
     |
   1 + #[derive(Ord)]
   2 | struct UnorderedKey { id: u64 }
```

Khi đã vượt qua pha kiểm tra trait và di chuyển (`E0507: cannot move out of index of Vec<Box<DemoNode>>`), bộ kiểm tra mượn (*Borrow Checker*) ở pha 2 chặn đứng ba lỗi bộ nhớ kinh điển `E0499`, `E0502` và `E0596`:

```text
error[E0499]: cannot borrow `self.nodes` as mutable more than once at a time
 --> /tmp/ch33_diag2.rs:8:9
  |
7 |         let cur = &mut self.nodes[id];
  |                        ---------- first mutable borrow occurs here
8 |         self.nodes.push(vec![99]); // E0499
  |         ^^^^^^^^^^ second mutable borrow occurs here
9 |         cur.push(1);
  |         --- first borrow later used here

error[E0502]: cannot borrow `index` as mutable because it is also borrowed as immutable
  --> /tmp/ch33_diag2.rs:17:5
   |
16 |     let borrowed = index.get(&30).unwrap();
   |                    ----- immutable borrow occurs here
17 |     index.insert(40, "Khánh"); // E0502
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^ mutable borrow occurs here
18 |     println!("{borrowed}");
   |                -------- immutable borrow later used here

error[E0596]: cannot borrow `ro` as mutable, as it is not declared as mutable
  --> /tmp/ch33_diag2.rs:21:5
   |
21 |     ro.insert(50, "Cường"); // E0596
   |     ^^ cannot borrow as mutable
   |
help: consider changing this to be mutable
   |
20 |     let mut ro = index;
   |         +++
```

Hãy chú ý thông điệp `first borrow later used here` ở `E0499` và `immutable borrow later used here` ở `E0502`: chỉ cần hoàn tất việc sử dụng `cur` hoặc `borrowed` *trước* dòng đột biến `push`/`insert`, cơ chế **Non-Lexical Lifetimes (NLL)** của Rust sẽ tự động kết thúc phạm vi mượn và cho phép đoạn mã biên dịch sạch sẽ.

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ
1. **Hệ số phân nhánh cao đánh bại cây nhị phân trên cả SSD lẫn CPU Cache**: Trên trang 4KB, một nút trong B+ Tree chứa hàng trăm nhánh con thay vì `2` nhánh như BST, nén chiều cao của 50 triệu bản ghi xuống `3`–`4` tầng và biến 25 lần chạm đĩa ngẫu nhiên thành `2`–`3` lần (hoặc ít hơn khi tầng đỉnh nằm trong `BufferPoolManager`).
2. **B-Tree vs B+ Tree (`copy-up` vs `move-up` & `next_leaf`)**: B-Tree truyền thống cõng payload trên nút trong làm sụt fan-out và buộc quét dải nhảy qua nhiều trang nội bộ; B+ Tree đẩy toàn bộ payload xuống tầng lá (tách lá dùng `copy-up`, tách nút trong dùng `move-up`) và nối xích `next_leaf` giúp quét dải đi thẳng một chiều không quay lui.
3. **Tái cân bằng khi xóa (`Borrow` / `Merge` / `Root Collapse`)**: Khi lá hoặc nút trong thiếu khóa dưới `min_keys`, vay từ anh em có dư rồi cập nhật mốc cha, hoặc gộp với anh em liền kề và trả `NodeId` về `free_list`; khi nút gốc `Internal` cạn hết khóa thì co rút gốc để giữ cây cân bằng tuyệt đối.
4. **Phân phối khóa quyết định dung lượng và IOPS**: Khóa ngẫu nhiên `UUID v4` khiến độ đầy nút lá hội tụ về $\ln 2 \approx 69\%$ và gây đọc-trước-khi-ghi khắp cây; khóa đơn điệu `SERIAL`/`UUID v7` kết hợp tách lệch rìa phải `RightEdgeSkew` (hoặc `bulk_load` cho dữ liệu tĩnh) giữ độ đầy tới `90–98%` trên đúng một trang lá nóng.
5. **Kho trang `NodeId` + Borrow Checker bảo vệ tĩnh tuyệt đối**: Lưu cây bằng `Vec<Option<BPlusNode>>` kết hợp `NodeId` loại bỏ hoàn toàn `Rc<RefCell<...>>` và `unsafe`, trong khi quy tắc mượn Rust (`E0502`, `E0499`) chặn đứng lỗi đọc con trỏ treo sau phân tách hoặc gộp nút ngay tại thời điểm biên dịch.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Tính toán Hình học Trang 4KB/8KB & So sánh Chi phí I/O trên 100 Triệu Bản ghi)**:
   Sử dụng `PageGeometry` trong crate `ch33`, viết hàm `pub fn compare_index_io_for_n(page_size: usize, header_bytes: usize, key_bytes: usize, ptr_bytes: usize, payload_bytes: usize, record_count: u64) -> Result<(usize, usize, usize), BTreeError>` trả về bộ ba `(bst_disk_reads, btree_disk_reads_with_pinned_root, bplus_disk_reads_with_pinned_root)` — trong đó B-Tree và B+ Tree đã ghim cố định trang gốc (`1` tầng) trong `BufferPoolManager` nên trừ đi `1` lượt đọc đĩa (dùng `saturating_sub(1)`). Viết unit test kiểm chứng số lần đọc đĩa cho bảng `100.000.000` bản ghi (`payload = 200B`) trên cả trang `4KB` lẫn trang `8KB`, và giải thích bằng tay kết quả với độ đầy `M = 200`.
2. **Bài tập 2 (Trung bình — Bộ Kiểm toán Bất biến Cấu trúc B+ Tree Độc lập `audit_bplus_invariants`)**:
   Không gọi phương thức `tree.check_invariants()` có sẵn, hãy viết một hàm kiểm toán độc lập `pub fn audit_bplus_invariants<K: Ord + Clone + std::fmt::Debug, V: Clone>(tree: &BPlusTree<K, V>) -> Result<usize, String>` chỉ sử dụng giao diện công khai (`root_id()`, `node()`, `leaf_chain()`, `len()`, `max_keys()`, `split_policy()`). Hàm phải kiểm tra đủ năm bất biến: (1) khóa trong mọi nút tăng ngặt và `keys.len() == values.len()` ở lá; (2) nút trong luôn có `children.len() == keys.len() + 1` và độ lấp đầy nằm trong `[min_keys, max_keys]`; (3) mọi khóa của nhánh con nằm đúng trong hành lang `[lower, upper)` từ các khóa chỉ dẫn tổ tiên; (4) mọi lá có cùng độ sâu; và (5) thứ tự lá duyệt từ gốc phải khớp chính xác 100% với `tree.leaf_chain()`, tổng số khóa bằng `tree.len()`. Viết unit test kiểm chứng sau khi chèn lộn xộn và xóa một nửa khóa.
3. **Bài tập 3 (Nâng cao — Con trỏ Phân trang `KeysetCursor` có `seek`, `next_page` & Thống kê Lượt Đọc Trang)**:
   Trên nền `BPlusTree<K, V>`, xây dựng kiểu `pub struct KeysetCursor<'a, K, V>` phục vụ phân trang hiệu năng cao (thay thế `OFFSET` chậm chạp trong SQL):
   - `pub fn seek(tree: &'a BPlusTree<K, V>, start_key: &K) -> Self`: đi từ gốc xuống đúng một lá chứa `start_key`, định vị chỉ số đầu tiên `>= start_key` bằng `partition_point`, và ghi nhận số trang đã chạm (`pages_touched()`).
   - `pub fn next_batch(&mut self, max_key: &K, limit: usize) -> Vec<(&'a K, &'a V)>`: đọc tối đa `limit` bản ghi có khóa `<= max_key` bằng cách đi ngang qua `next_leaf` mà **không quay lại gốc**; mỗi khi chuyển sang lá mới tăng bộ đếm `pages_touched()`.
   - Viết unit test chèn `200` khóa, gọi `seek` tại khóa `50` rồi gọi liên tiếp hai đợt `next_batch(&120, 10)` và kiểm chứng tổng số kết quả, thứ tự tăng ngặt và số trang chạm thực tế ít hơn hẳn quét lại từ gốc mỗi trang.

---

### Gợi ý & Lời giải

<details>
<summary><b>Bài tập 1 — Gợi ý</b></summary>

Dùng `PageGeometry::new(...)?.analyze(record_count)` để lấy `bst_height_for_n`, `btree_height_for_n` và `bplus_height_for_n`. Vì trang gốc của cả B-Tree và B+ Tree đã được ghim trên RAM (`BufferPoolManager`), số lần chạm đĩa tối đa cho trường hợp xấu nhất là `height.saturating_sub(1)`.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

Với bài toán lý thuyết `100.000.000` bản ghi và hệ số phân nhánh cố định `M = 200`:
- Tầng 1 (gốc): `200` khóa.
- Tầng 2: `200^2 = 40.000`.
- Tầng 3: `200^3 = 8.000.000 < 100.000.000` (chưa đủ).
- Tầng 4: `200^4 = 1.600.000.000 >= 100.000.000`.
Chiều cao là `h = 4` tầng. Vì trang gốc đã nằm trên RAM, số lần đọc đĩa tối đa là **`3` lần** (~`0,3` ms trên SSD NVMe), so với `27` lần ở cây nhị phân cân bằng (~`2,7` ms) và hàng phút nếu quét tuần tự toàn bảng.

Cài đặt hàm kiểm chứng trực tiếp bằng `PageGeometry` của `ch33`:

```rust
/// Tính số lần đọc trang tối đa cho BST, B-Tree và B+ Tree với N bản ghi.
pub fn compare_index_io_for_n(
    page_size: usize,
    header_bytes: usize,
    key_bytes: usize,
    ptr_bytes: usize,
    payload_bytes: usize,
    record_count: u64,
) -> Result<(usize, usize, usize), BTreeError> {
    let geom = PageGeometry::new(page_size, header_bytes, key_bytes, ptr_bytes, payload_bytes)?;
    let rep = geom.analyze(record_count);
    Ok((
        rep.bst_height_for_n,
        rep.btree_height_for_n.saturating_sub(1),
        rep.bplus_height_for_n.saturating_sub(1),
    ))
}

#[test]
fn compare_io_100m_records_4kb_vs_8kb() {
    // Trang 4KB với bản ghi 200 byte
    let (bst_4k, btree_4k, bplus_4k) =
        compare_index_io_for_n(4096, 24, 8, 4, 200, 100_000_000).unwrap();
    assert_eq!(bst_4k, 27);
    assert_eq!(btree_4k, 6); // B-Tree bậc 20 cần 7 tầng (6 lần đọc đĩa sau gốc)
    assert_eq!(bplus_4k, 3); // B+ Tree cần 4 tầng (3 lần đọc đĩa sau gốc)

    // Trang 8KB giảm cả B-Tree lẫn B+ Tree thêm đáng kể sức ép tầng
    let (_, btree_8k, bplus_8k) =
        compare_index_io_for_n(8192, 24, 8, 4, 200, 100_000_000).unwrap();
    assert!(btree_8k < btree_4k);
    assert_eq!(bplus_8k, 3);
}
```
</details>

<details>
<summary><b>Bài tập 2 — Gợi ý</b></summary>

Viết hàm đệ quy `verify_subtree(tree, id, lower, upper, is_root, dfs_leaves, total)` trả về `Result<usize, String>` là độ sâu cây con. Chú ý kiểm tra trường hợp đặc biệt cho lá tận cùng bên phải (`next_leaf.is_none()`) khi `tree.split_policy() == SplitPolicy::RightEdgeSkew`: nó chỉ cần tối thiểu `1` khóa thay vì `max_keys.div_ceil(2)`.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
/// Bộ kiểm toán độc lập toàn bộ 5 nhóm bất biến cấu trúc của `BPlusTree`.
pub fn audit_bplus_invariants<K: Ord + Clone + std::fmt::Debug, V: Clone>(
    tree: &BPlusTree<K, V>,
) -> Result<usize, String> {
    fn visit<K: Ord + Clone + std::fmt::Debug, V: Clone>(
        tree: &BPlusTree<K, V>,
        id: NodeId,
        lower: Option<&K>,
        upper: Option<&K>,
        is_root: bool,
        dfs_leaves: &mut Vec<NodeId>,
        total_keys: &mut usize,
    ) -> Result<usize, String> {
        let max_k = tree.max_keys();
        match tree.node(id) {
            BPlusNode::Leaf {
                keys,
                values,
                next_leaf,
            } => {
                if keys.len() != values.len() {
                    return Err(format!("lá {id}: keys.len() != values.len()"));
                }
                if keys.len() > max_k {
                    return Err(format!("lá {id}: tràn max_keys"));
                }
                if !is_root {
                    let min_leaf = if tree.split_policy() == SplitPolicy::RightEdgeSkew
                        && next_leaf.is_none()
                    {
                        1
                    } else {
                        max_k.div_ceil(2)
                    };
                    if keys.len() < min_leaf {
                        return Err(format!("lá {id}: thiếu khóa ({} < {min_leaf})", keys.len()));
                    }
                }
                if !keys.windows(2).all(|w| w[0] < w[1]) {
                    return Err(format!("lá {id}: khóa không tăng ngặt"));
                }
                for k in keys {
                    if lower.is_some_and(|lo| k < lo) || upper.is_some_and(|hi| k >= hi) {
                        return Err(format!("lá {id}: khóa {k:?} vượt hành lang cha"));
                    }
                }
                dfs_leaves.push(id);
                *total_keys += keys.len();
                Ok(1)
            }
            BPlusNode::Internal { keys, children } => {
                if children.len() != keys.len() + 1 {
                    return Err(format!("nút trong {id}: lệch số nhánh con"));
                }
                if keys.len() > max_k {
                    return Err(format!("nút trong {id}: tràn max_keys"));
                }
                let min_int = if is_root { 1 } else { max_k / 2 };
                if keys.len() < min_int {
                    return Err(format!("nút trong {id}: thiếu khóa"));
                }
                if !keys.windows(2).all(|w| w[0] < w[1]) {
                    return Err(format!("nút trong {id}: khóa không tăng ngặt"));
                }
                for k in keys {
                    if lower.is_some_and(|lo| k < lo) || upper.is_some_and(|hi| k >= hi) {
                        return Err(format!("nút trong {id}: khóa {k:?} vượt hành lang cha"));
                    }
                }
                let mut depth = None;
                for i in 0..children.len() {
                    let lo = if i == 0 { lower } else { Some(&keys[i - 1]) };
                    let hi = if i == keys.len() { upper } else { Some(&keys[i]) };
                    let d = visit(tree, children[i], lo, hi, false, dfs_leaves, total_keys)?;
                    if let Some(prev) = depth
                        && prev != d
                    {
                        return Err("độ sâu lá không đồng nhất".into());
                    }
                    depth = Some(d);
                }
                Ok(depth.unwrap_or(0) + 1)
            }
        }
    }

    let mut dfs_leaves = Vec::new();
    let mut total_keys = 0usize;
    let height = visit(
        tree,
        tree.root_id(),
        None,
        None,
        true,
        &mut dfs_leaves,
        &mut total_keys,
    )?;
    if total_keys != tree.len() {
        return Err(format!("tổng khóa {total_keys} != tree.len() {}", tree.len()));
    }
    if dfs_leaves != tree.leaf_chain() {
        return Err("chuỗi next_leaf không khớp thứ tự duyệt DFS".into());
    }
    Ok(height)
}

#[test]
fn audit_validates_mixed_inserts_and_deletes() {
    let mut tree = BPlusTree::with_max_keys(4).unwrap();
    for k in [50, 10, 90, 30, 70, 20, 80, 40, 60, 15, 25, 35, 45, 55, 65] {
        tree.insert(k, format!("v{k}"));
    }
    assert!(audit_bplus_invariants(&tree).is_ok());
    for k in [10, 30, 55, 90, 20, 45] {
        assert!(tree.remove(&k).is_some());
        assert!(audit_bplus_invariants(&tree).is_ok());
    }
}
```
</details>

<details>
<summary><b>Bài tập 3 — Gợi ý</b></summary>

Trong `KeysetCursor::seek`, đi từ `tree.root_id()` xuống tới lá bằng `keys.partition_point(|k| k <= start_key)` và tăng `pages_touched += 1` ở mỗi nút bước vào. Ở tầng lá, đặt `pos = keys.partition_point(|k| k < start_key)`. Trong `next_batch(max_key, limit)`, chỉ chuyển sang `*next_leaf` và cộng `pages_touched += 1` khi đã tiêu thụ hết `pos == keys.len()`.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
/// Con trỏ phân trang keyset đi ngang chuỗi `next_leaf` mà không quay lại gốc.
pub struct KeysetCursor<'a, K, V> {
    tree: &'a BPlusTree<K, V>,
    current_leaf: Option<NodeId>,
    pos: usize,
    pages_touched: usize,
}

impl<'a, K: Ord + Clone, V: Clone> KeysetCursor<'a, K, V> {
    /// Định vị một lần từ gốc tới bản ghi đầu tiên >= `start_key`.
    pub fn seek(tree: &'a BPlusTree<K, V>, start_key: &K) -> Self {
        let mut id = tree.root_id();
        let mut pages = 1usize;
        while let BPlusNode::Internal { keys, children } = tree.node(id) {
            let idx = keys.partition_point(|k| k <= start_key);
            id = children[idx];
            pages += 1;
        }
        let pos = match tree.node(id) {
            BPlusNode::Leaf { keys, .. } => keys.partition_point(|k| k < start_key),
            BPlusNode::Internal { .. } => unreachable!(),
        };
        Self {
            tree,
            current_leaf: Some(id),
            pos,
            pages_touched: pages,
        }
    }

    /// Lấy tối đa `limit` cặp khóa–giá trị có khóa <= `max_key` ở trang hiện tại và tiếp theo.
    pub fn next_batch(&mut self, max_key: &K, limit: usize) -> Vec<(&'a K, &'a V)> {
        let mut batch = Vec::with_capacity(limit);
        while batch.len() < limit {
            let Some(id) = self.current_leaf else {
                break;
            };
            let BPlusNode::Leaf {
                keys,
                values,
                next_leaf,
            } = self.tree.node(id)
            else {
                unreachable!()
            };
            if self.pos < keys.len() {
                let k = &keys[self.pos];
                if k > max_key {
                    self.current_leaf = None;
                    break;
                }
                batch.push((k, &values[self.pos]));
                self.pos += 1;
            } else {
                self.current_leaf = *next_leaf;
                self.pos = 0;
                if self.current_leaf.is_some() {
                    self.pages_touched += 1;
                }
            }
        }
        batch
    }

    pub const fn pages_touched(&self) -> usize {
        self.pages_touched
    }
}

#[test]
fn keyset_cursor_paginates_without_re_descending_from_root() {
    let entries: Vec<(i32, i32)> = (0..200).map(|i| (i, i * 10)).collect();
    let tree = BPlusTree::bulk_load(entries, 4, 100).unwrap();

    let mut cursor = KeysetCursor::seek(&tree, &50);
    let pages_after_seek = cursor.pages_touched();
    assert_eq!(pages_after_seek, tree.height());

    let page1 = cursor.next_batch(&120, 10);
    let page2 = cursor.next_batch(&120, 10);
    assert_eq!(page1.len(), 10);
    assert_eq!(page2.len(), 10);
    assert_eq!(page1[0], (&50, &500));
    assert_eq!(page2[9], (&69, &690));
    // Để đọc 20 bản ghi (5..6 trang lá) chỉ tốn đúng height + ~5 trang, không nhân đôi `height`!
    assert!(cursor.pages_touched() < pages_after_seek + 8);

    // Đọc quá vùng max_key phải dừng sạch
    let mut short_cursor = KeysetCursor::seek(&tree, &195);
    let tail = short_cursor.next_batch(&197, 10);
    assert_eq!(tail, vec![(&195, &1950), (&196, &1960), (&197, &1970)]);
    assert!(short_cursor.next_batch(&197, 10).is_empty());
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Andy Pavlo — *CMU 15-445/645: Database Systems* (Carnegie Mellon University): Slotted-Page, Buffer Pool, B+ Tree, WAL & MVCC.
2. Martin Kleppmann — *Designing Data-Intensive Applications (DDIA)* (O'Reilly, 2017): Ch. 3 (Storage & Retrieval) & Ch. 7 (Transactions & MVCC).
3. Patrick O'Neil et al. — *The Log-Structured Merge-Tree (LSM-Tree)* (Acta Informatica, 1996) & Justin Sheehy, David Smith — *Bitcask: A Log-Structured Hash Table* (Basho, 2010).
