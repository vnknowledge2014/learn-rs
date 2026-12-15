# Chương 34: Nhật ký ghi trước WAL & Động cơ lưu trữ hiện đại LSM-Tree (Write-Ahead Logging & LSM-Tree Engine)

## Giới thiệu & Mục tiêu học tập

Trong [Chương 33](./chuong_33.md), bạn đã thấy cây chỉ mục **B+ Tree** thống trị thế giới cơ sở dữ liệu quan hệ nhờ khả năng định vị trang dữ liệu chỉ qua `3` đến `4` bậc phân nhánh và hỗ trợ quét dải tuần tự mượt mà ở tầng lá. Tuy nhiên, khi một hệ thống bước vào các bài toán có **tải ghi khổng lồ (*write-heavy workloads*)** — như hệ thống ghi nhật ký viễn thông thu thập hàng triệu sự kiện mỗi giây, hệ thống lưu trữ tin nhắn theo thời gian thực của mạng xã hội, sổ cái giao dịch tài chính, hoặc chuỗi dữ liệu cảm biến IoT — kiến trúc cập nhật tại chỗ (*in-place update*) của B+ Tree lập tức bộc lộ hai điểm nghẽn chí mạng. Thứ nhất, mỗi bản ghi mới có khóa ngẫu nhiên thường rơi vào một nút lá hoàn toàn khác nhau, ép động cơ phải đọc cả trang `4 KB` hoặc `16 KB` từ đĩa lên `BufferPoolManager` ([Chương 32](./chuong_32.md)), sửa vài chục byte, rồi thực hiện **ghi ngẫu nhiên (*Random I/O*)** trả lại toàn bộ trang xuống thiết bị lưu trữ. Trên đĩa cơ học, đầu từ phải dịch chuyển liên tục; còn trên ổ cứng thể rắn NVMe SSD, tầng dịch Flash (*FTL*) phải chạy thu gom rác và sao chép cả khối xóa *Erase Block* cỡ megabyte, tạo ra **khuếch đại ghi (*Write Amplification Factor — WAF*)** nặng nề làm sụt giảm băng thông và mài mòn chip nhớ NAND. Thứ hai, nếu máy chủ đột ngột mất điện đúng lúc đang ghi đè một trang `4 KB` hay `16 KB` qua ranh giới sector `512` byte, phần đầu trang đã xuống đĩa nhưng phần đuôi vẫn còn dữ liệu cũ — hiện tượng **trang bị rách (*Torn Page*)** phá hỏng cấu trúc nhị phân của cả nút cây!

Trong thực tế vận hành các hệ thống lưu trữ quy mô lớn như Google Bigtable, Apache Cassandra, LevelDB, Meta RocksDB hay TiKV, hai nhóm sự cố nghiêm trọng nhất thường không bắt nguồn từ ý tưởng thuật toán tổng thể, mà xuất hiện ngay ở những kẽ hở cài đặt tinh vi của tầng **Nhật ký ghi trước (*Write-Ahead Logging — WAL*)** và cây **LSM-Tree (*Log-Structured Merge-Tree*)**. Nhóm sự cố thứ nhất là **ảo tưởng về độ bền vững (*Durability Illusion*) và hỏng đuôi nhật ký**: lập trình viên gọi `write_all` kèm `File::flush()` rồi báo thành công cho ứng dụng trong khi dữ liệu vẫn nằm trên RAM của nhân hệ điều hành (*OS Page Cache*), khiến hàng nghìn giao dịch bốc hơi khi cúp điện; hoặc khi khởi động lại sau tai nạn, bộ đọc WAL không phát hiện và cắt bỏ khung bị ghi rách ở cuối tệp, làm bản ghi mới nối dính vào mảnh rác hoặc để lọt lỗi lật bit (*bit-rot*) âm thầm do thiếu tổng kiểm tra **CRC32**. Nhóm sự cố thứ hai là **lỗi "ma sống lại" (*Zombie Key Resurrection*) và khuếch đại đọc mất kiểm soát**: nếu cài đặt ngây thơ dùng lệnh `BTreeMap::remove` trong `MemTable` khi xóa khóa thay vì ghi **bia mộ (*Tombstone*)**, thì bản ghi cũ đã xả xuống tệp bất biến `SSTable` trên đĩa sẽ đột ngột sống lại ngay khi khóa bị xóa khỏi RAM; hoặc nếu thiếu dấu mốc đồng bộ nguyên tử trong sổ mục lục `MANIFEST`, một sự cố mất điện giữa lúc xả `MemTable` hay nén gộp `Compaction` có thể làm hồi sinh các `SSTable` cũ lẽ ra đã bị loại bỏ, trong khi thiếu **Chỉ mục Thưa (*Sparse Index*)** và **Bộ lọc Bloom (*Bloom Filter*)** khiến mọi truy vấn khóa không tồn tại phải quét hàng loạt tệp trên đĩa cứng.

Chương này kết nối trực tiếp cơ chế phần cứng đĩa cứng, thứ tự byte *Little-Endian*, mã kiểm tra `CRC32` và thay thế tệp nguyên tử từ [Chương 31](./chuong_31.md), kiến trúc bộ nhớ đệm và bảo vệ tham chiếu từ [Chương 32](./chuong_32.md), cấu trúc bảng băm và thuật toán sắp xếp hợp nhất từ [Chương 30](./chuong_30.md), quy tắc sở hữu và vay mượn an toàn từ [Chương 06](./chuong_06.md)–[Chương 07](./chuong_07.md) cùng xử lý lỗi tường minh từ [Chương 11](./chuong_11.md) để đặt nền móng trực tiếp cho cơ chế giao dịch ACID / MVCC ở [Chương 35](./chuong_35.md) và dự án tổng hợp Mini-Bitcask tại [Chương 36](./chuong_36.md). Bạn có thể tra cứu nhất quán toàn bộ thuật ngữ Việt–Anh tại [Bảng thuật ngữ](./GLOSSARY.md).

Mục tiêu học tập của chương này:
- Phân tích lý do ghi tuần tự qua WAL và LSM-Tree vượt trội ghi ngẫu nhiên của B+ Tree trên SSD/HDD.
- Thiết kế nhật ký WAL nhị phân có khung CRC32, đồng bộ `sync_data`/`sync_all`, gom nhóm và cắt đuôi ghi rách.
- Cài đặt bảng bộ nhớ MemTable với bản ghi bia mộ (Tombstone) và ngưỡng tự động xả xuống đĩa.
- Xây dựng tệp SSTable bất biến gồm khối dữ liệu sắp xếp, chỉ mục thưa, bộ lọc Bloom và footer CRC32.
- Hiện thực thuật toán nén gộp K-way, sổ mục lục MANIFEST nguyên tử và bộ kiểm thử phục hồi sau sự cố.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Để nắm bắt bản chất phối hợp nhịp nhàng giữa **WAL**, **MemTable**, **SSTable**, **Bloom Filter**, **Sparse Index**, **MANIFEST** và **Compaction** mà không bị choáng ngợp bởi chi tiết mã nguồn, hãy hình dung mô hình vận hành của một **cửa hàng bách hóa ghi sổ nợ tốc độ cao với kho lưu trữ thùng sắt bất biến**:

```text
┌──────────────────────────────────────────────────────────────────────────────────────────────┐
│           HÌNH TƯỢNG ĐỜI SỐNG: QUẦY BÁN HÀNG TỐC ĐỘ CAO & KHO THÙNG SẮT BẤT BIẾN             │
├──────────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                              │
│ [1] SỔ TAY CÀI THẮT LƯNG (WAL): Ghi nối đuôi cực nhanh, chữ ký xác nhận trước khi giao hàng  │
│     ┌────────────────────────────────────────────────────────────────────────────┐           │
│     │ [#01 PUT An=100k | CRC32] [#02 PUT Bình=50k | CRC32] [#03 DEL An | CRC32]  │           │
│     └────────────────────────────────────────────────────────────────────────────┘           │
│       ▲ Chỉ viết nối tiếp vào dòng cuối! Nếu cúp điện giữa dòng #04 -> cắt bỏ dòng #04 rách! │
│                                                                                              │
│ [2] BẢNG GHIM GIẤY NHỚ TRÊN BÀN (MEMTABLE trên RAM): Xếp sẵn A-Z, có tờ giấy "ĐÃ XÓA!"       │
│     ┌─────────────────────────────┐                                                          │
│     │ "An"   -> ĐÃ XÓA (Tombstone)│ ◄── Không xé bỏ tên An! Phải kẹp tờ "ĐÃ XÓA" để chặn     │
│     │ "Bình" -> 50k (seq #2)      │     người hỏi tìm xuống các thùng sắt cũ trong kho!      │
│     └──────────────┬──────────────┘                                                          │
│                    │ Khi đầy bàn -> Đóng thùng mới, ghi vào Sổ Kiểm Kê MANIFEST, rồi lau bàn │
│                    ▼                                                                         │
│ [3] KHO THÙNG SẮT BẤT BIẾN (SSTABLE L0 & L1): Đã khóa nắp thì KHÔNG BAO GIỜ mở ra tẩy xóa!   │
│                                                                                              │
│     Thùng L0-2 (mới): [Mục lục nắp thùng] + [Thẻ Bloom: "Chắc chắn KHÔNG có X!"]             │
│     Thùng L0-1 (cũ) : [An=100k (seq #1)]  + [Cường=80k]  (Có thể chồng dải khóa với L0-2!)   │
│                    │                                                                         │
│                    │ Cuối ngày: Thủ kho gom các thùng nhỏ (K-Way Merge Compaction)           │
│                    ▼                                                                         │
│     Thùng L1-A [A..C]: [Bình=50k] [Cường=80k]  (Xé bỏ "An=100k" cũ & tờ "ĐÃ XÓA" ở tầng đáy!)│
│     Thùng L1-B [D..Z]: [Dũng=40k] [Lan=90k]    (Không bao giờ chồng dải khóa giữa các L1!)   │
└──────────────────────────────────────────────────────────────────────────────────────────────┘
```

1. **Cuốn sổ tay cài thắt lưng (Write-Ahead Log — WAL)**: Khi hàng trăm khách ùa vào quầy cùng lúc, người chủ quán không thể chạy đi mở từng quyển hồ sơ khách hàng trong tủ sắt để tẩy xóa con số nợ cũ. Thay vào đó, mỗi khi có giao dịch mới, bác chủ viết nối tiếp ngay một dòng vào cuốn sổ tay nhỏ cài thắt lưng rồi đóng dấu xác nhận (*`sync_data`*). Vì chỉ viết một mạch từ trên xuống cuối trang mà không bao giờ quay lại sửa dòng cũ, tốc độ ghi đạt mức tức thời. Nếu cả khu phố đột ngột mất điện làm bàn làm việc trên quầy bị dọn sạch, bác chỉ cần mở cuốn sổ tay cài thắt lưng ra đọc lại từng dòng từ đầu đến cuối; nếu dòng cuối cùng bị viết dở dang mất chữ ký kiểm tra ở đuôi, bác gạch bỏ đúng phần đuôi rách đó mà toàn bộ giao dịch trước đó vẫn nguyên vẹn tuyệt đối.
2. **Tập giấy nhớ xếp thứ tự A–Z trên mặt bàn (`MemTable` trên RAM)**: Song song với việc ghi sổ tay WAL, bác chủ ghi giao dịch lên các tờ giấy nhớ trên mặt bàn làm việc, luôn xếp sẵn theo thứ tự chữ cái A–Z để khi ai hỏi số nợ của khách đang giao dịch trong ngày, bác liếc mắt trên bàn là thấy ngay. Một chi tiết tối quan trọng: nếu khách hàng tên `"An"` thanh toán hết nợ và yêu cầu xóa hồ sơ trong ngày, mà hồ sơ nợ cũ của `"An"` đã từng bị cất vào một thùng sắt dưới kho từ hôm qua, bác **tuyệt đối không được** chỉ vò nát tờ giấy nhớ `"An"` trên bàn rồi vứt đi! Nếu vứt đi mà không để lại dấu vết, lát nữa có nhân viên hỏi `"An còn nợ không?"`, không thấy trên bàn sẽ chạy xuống kho mở thùng cũ ra và đọc nhầm rằng `"An vẫn còn nợ 100k"`! Vì vậy, bác phải đặt lên bàn một tờ giấy màu đỏ ghi rõ **`"An: ĐÃ XÓA (Tombstone)"`**.
3. **Thùng sắt đóng niêm phong dưới kho (`SSTable` bất biến), Thẻ lọc nhanh (`Bloom Filter`) & Mục lục nắp thùng (`Sparse Index`)**: Khi mặt bàn đã kín giấy nhớ, bác chủ gom toàn bộ giấy nhớ theo đúng thứ tự A–Z đóng thành một thùng sắt mới tinh có đánh số niêm phong rồi cất vào kho **tầng L0** (**SSTable** — *Sorted String Table*). Quy tắc sắt của nhà kho là **tính bất biến (*immutability*)**: một khi thùng sắt đã đóng nắp thì không bao giờ mở ra sửa đè hay tẩy xóa. Để không phải khuân cả thùng sắt nặng hàng chục cân ra lật từng tờ khi có người hỏi thăm khách tên `"Xuyên"`, bác dán ngay ngoài vỏ thùng hai công cụ thần tốc: một **dải tên biên `[min_key .. max_key]`** kèm **một bảng mục lục thưa (*Sparse Index*)** chỉ vị trí từng xấp hồ sơ cách nhau vài chục tờ, và một **tấm thẻ bấm lỗ ma thuật (*Bloom Filter*)** cho phép trả lời tức thì *"khách này CHẮC CHẮN 100% không nằm trong thùng này"* để bỏ qua không cần mở thùng.
4. **Sổ kiểm kê hợp lệ (`MANIFEST`) & Thủ kho dọn dẹp cuối ngày (`Compaction`)**: Sau nhiều đợt đóng thùng, kho tầng `L0` có nhiều thùng chồng chéo tên khách với nhau, và một khách `"An"` có thể nằm ở ba thùng khác nhau kèm một tờ giấy đỏ `"ĐÃ XÓA"`. Định kỳ, người thủ kho mở song song các thùng nhỏ ở `L0` và các thùng liên quan ở `L1`, dùng phương pháp gộp bài đã sắp xếp (**K-way Merge**), giữ lại đúng tờ giấy ghi **số thứ tự giao dịch (`seq`) cao nhất** cho mỗi khách, vứt bỏ các bản ghi cũ bị ghi đè, và khi đã dọn xuống tới tầng đáy cuối cùng của kho thì xé bỏ luôn tờ giấy đỏ `"ĐÃ XÓA"`. Sau khi đóng xong các thùng `L1` mới tinh không bao giờ chồng chéo khoảng chữ cái nhau (`[A..C]`, `[D..Z]`), bác cập nhật **tờ sổ kiểm kê chính thức (`MANIFEST`)** rồi mới mang các thùng cũ đi tiêu hủy — nhờ vậy dù mất điện ở bất kỳ khoảnh khắc nào trong lúc dọn kho, kho hàng vẫn luôn chỉ nhìn thấy một bộ thùng nhất quán hoàn hảo!

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. B+ Tree vs LSM-Tree: Vật lý Thiết bị Lưu trữ & Đánh đổi Khuếch đại (RUM Conjecture)

Để hiểu vì sao cả hai họ cấu trúc lưu trữ lớn nhất trong lịch sử cơ sở dữ liệu — **B+ Tree** (cập nhật tại chỗ hướng trang) và **LSM-Tree** (nhật ký nối đuôi hợp nhất bất biến) — đều tồn tại song song suốt nhiều thập kỷ mà không cấu trúc nào thay thế hoàn toàn cấu trúc kia, ta phải soi vào **ba hệ số khuếch đại (*Amplification Factors*)** gắn liền với phần cứng ổ đĩa mà chúng ta đã khảo sát ở [Chương 31](./chuong_31.md):

1. **Khuếch đại ghi (*Write Amplification — WAF*)**: Tỷ số giữa tổng lượng byte thực tế động cơ ghi xuống chip nhớ NAND/đĩa từ so với lượng byte dữ liệu logic mà ứng dụng yêu cầu ghi.
   - Trong **B+ Tree**, mỗi lần cập nhật một cặp khóa-giá trị nhỏ `64` byte ở khóa ngẫu nhiên đòi hỏi sửa một nút lá kích thước cố định (`4 KB` hoặc `16 KB`), khiến WAF ngay ở tầng ứng dụng đã đạt mức $4096 / 64 = 64\times$ (cộng thêm WAF từ WAL ghi trang đầy đủ *full-page writes* như trong PostgreSQL để chống trang rách, và WAF của tầng FTL bên trong SSD khi phải gom rác khối *Erase Block*!).
   - Trong **LSM-Tree**, thao tác ghi nóng của ứng dụng chỉ gồm hai bước: nối một bản ghi vài chục byte tuần tự vào cuối **WAL** và chèn vào **MemTable** trên RAM. Khi MemTable đầy, cả khối dữ liệu được xả tuần tự thành một tệp **SSTable** liên tiếp trên đĩa cứng. Nhờ ghi nối tuần tự theo lô lớn thẳng hàng với *Erase Block* của NAND Flash, WAF tức thời lúc tiếp nhận ghi xấp xỉ **`1×`**, và tổng WAF suốt vòng đời qua các tầng nén gộp (*Leveled Compaction* với hệ số tầng $T = 10$) vẫn thấp hơn nhiều so với ghi ngẫu nhiên trên B+ Tree khi khối lượng dữ liệu vượt xa dung lượng RAM!
2. **Khuếch đại đọc (*Read Amplification — RAF*)**: Số lần đọc đĩa vật lý cần thiết để trả lời một truy vấn điểm (`get`) hoặc quét dải (`scan_range`).
   - Trong **B+ Tree**, mỗi khóa chỉ tồn tại tại **duy nhất một vị trí** trong toàn bộ cây; một phép đọc điểm đi từ gốc (luôn ghim trong RAM) qua `2`–`3` trang nhánh là tới lá (`RAF` thấp và rất ổn định).
   - Trong **LSM-Tree**, dữ liệu mới nhất của một khóa có thể nằm trong **MemTable**, hoặc trong một trong nhiều tệp **SSTable L0** (nơi các tệp có khoảng khóa chồng lấn nhau vì mỗi tệp sinh ra từ một lần xả MemTable theo thời gian), hoặc ở tầng **L1**, **L2**, ... Điều này tạo ra gánh nặng RAF tự nhiên nếu không có bộ lọc chặn đọc thừa.
3. **Khuếch đại không gian (*Space Amplification — SAF*)**: Tỷ số giữa dung lượng tệp thực tế chiếm trên đĩa so với tổng kích thước dữ liệu sống thực sự của người dùng.
   - Trong **B+ Tree**, các nút trang thường chỉ đầy trung bình khoảng `50%`–`70%` do phân tách nút (*node splitting*) và phân mảnh nội trang.
   - Trong **LSM-Tree**, các tệp bất biến giữ cả những phiên bản cũ bị ghi đè lẫn các bản ghi bia mộ (*Tombstone*) cho tới khi tiến trình **Compaction** hợp nhất chúng lại; với chiến lược *Leveled Compaction* (mỗi tầng dưới lớn gấp `10` lần tầng trên, tổng dung lượng rác ở các tầng trên chỉ chiếm khoảng `10%` toàn bộ cơ sở dữ liệu), SAF đạt mức cực kỳ tiết kiệm (`~1.11×`).

| Tiêu chí kỹ thuật | B+ Tree (PostgreSQL, InnoDB, SQLite) | LSM-Tree (RocksDB, Cassandra, TiKV) |
|---|---|---|
| **Chiến lược cập nhật** | Sửa tại chỗ (*In-place Update*) trên trang `4KB`–`16KB` | Bất biến nối đuôi (*Out-of-place Append*) + Hợp nhất nền |
| **Mẫu I/O khi ghi ngẫu nhiên** | **Random I/O** xuống các trang rải rác trên đĩa | **100% Sequential I/O** (WAL + Flush SSTable + Compaction) |
| **Tối ưu phần cứng Flash NAND** | Gây phân mảnh khối xóa & rác FTL cao khi ghi nhiều | Thân thiện tuyệt đối với *Erase Block*, tận dụng băng thông NVMe |
| **Đọc điểm khóa không tồn tại** | Kiểm tra `2`–`3` nút cây rồi kết luận ngay | Phải kiểm tra `MemTable` + các tầng SSTable (nhờ **Bloom Filter** chặn) |
| **Xóa dữ liệu** | Đánh dấu khe trống tại chỗ trong nút lá (cần dọn rác trang) | Ghi bản ghi **Bia mộ (Tombstone)**, chỉ thu hồi đĩa lúc Compaction đáy |
| **Kịch bản ứng dụng lý tưởng** | OLTP cân bằng đọc/ghi, đọc điểm p99 thấp, truy vấn quan hệ | Bảng log sự kiện, chuỗi thời gian, tin nhắn, kho Key-Value ghi cực lớn |

---

### 2. Nguyên lý Bất biến của WAL: Đường ống 3 Tầng, Group Commit, Khung CRC32 & Khôi phục Đuôi Rách

Dù dữ liệu mới được đưa vào `MemTable` trên RAM nhanh đến đâu, RAM vẫn là **bộ nhớ bay hơi (*volatile memory*)** sẽ xóa sạch ngay khi máy chủ mất điện hoặc tiến trình bị `SIGKILL`. Do đó, **Nhật ký ghi trước (*Write-Ahead Logging — WAL*)** đặt ra quy tắc bất biến tối thượng:

$$\text{Ghi bản ghi vào WAL} \longrightarrow \text{Ép xuống đĩa vật lý (sync\_data / sync\_all)} \longrightarrow \text{Cập nhật MemTable và báo Thành công}$$

Tại sao không thể tin tưởng `File::write_all` hay `File::flush()`? Như đã phân tích chi tiết ở [Chương 31](./chuong_31.md), dữ liệu đi qua ba tầng độc lập: bộ đệm phía người dùng (`BufWriter` trên RAM tiến trình), **OS Page Cache** (vẫn nằm trên RAM của nhân hệ điều hành), và thiết bị lưu trữ vật lý (SSD/HDD). Trên `std::fs::File` trần, phương thức `File::flush()` là một hàm rỗng không làm gì cả (*no-op*), còn trên `BufWriter<File>`, `flush()` mới chỉ đẩy byte qua syscall `write()` vào **OS Page Cache**. Nếu mất điện ngay sau `flush()`, toàn bộ dữ liệu trong Page Cache sẽ biến mất! Chỉ khi gọi **`File::sync_data()`** (`fdatasync` — đẩy dữ liệu cùng siêu dữ liệu kích thước tối thiểu để đọc lại) hoặc **`File::sync_all()`** (`fsync` — đẩy toàn bộ dữ liệu lẫn siêu dữ liệu inode, cộng thêm `sync_parent_dir()` trên Unix khi mới tạo hoặc đổi tên tệp), ta mới nhận được bảo đảm bền vững (*durability*).

```text
  ĐỊNH DẠNG NHỊ PHÂN WAL (`LW34`) & PHÂN BIỆT ĐUÔI GHI RÁCH VS HỎNG BIT (BIT-ROT)

  [TIÊU ĐỀ TỆP WAL: 8 BYTE TẠI OFFSET 0..8]
  ┌──────────────────┬──────────────────┬──────────────────┐
  │ Magic: "LW34"    │ Version: u16 LE  │ Flags: u16 LE    │
  │ 4B (4C 57 33 34) │ 2B (01 00)       │ 2B (00 00)       │
  └──────────────────┴──────────────────┴──────────────────┘

  [CHUỖI KHUNG BẢN GHI NỐI TIẾP TỪ OFFSET 8 TRỞ ĐI]
  ┌────────────┬────────┬────────────┬────────────┬──────────────┬──────────────┬─────────────┐
  │ seq: u64LE │ op: u8 │ klen:u32LE │ vlen:u32LE │ key UTF-8    │ val UTF-8    │ crc32:u32LE │
  │ 8 bytes    │ 1 byte │ 4 bytes    │ 4 bytes    │ klen bytes   │ vlen bytes   │ 4 bytes     │
  │ (đơn điệu) │ 1=Put  │            │            │              │ (0 nếu Del)  │ IEEE802.3   │
  │            │ 2=Del  │            │            │              │              │             │
  └────────────┴────────┴────────────┴────────────┴──────────────┴──────────────┴─────────────┘
   └───────────────────────── TOÀN BỘ PHẦN NÀY ĐƯỢC BẢO VỆ BỞI CRC32 ───────────┘

  HAI KỊCH BẢN LỖI TRÊN ĐĨA KHI MỞ LẠI `WalLog::open`:
  [A] Sập nguồn giữa lúc ghi bản ghi #3 (Torn Tail):
      [Header 8B] [Rec #1 (đủ CRC)] [Rec #2 (đủ CRC)] [11 byte dở dang hoặc frame_len > remaining]
                                                       ▲
                                                       └── Dừng tại valid_end_offset, gọi set_len() + sync_all()
                                                           Cắt sạch đuôi rách để Rec #4 không dính vào rác!

  [B] Đảo bit âm thầm bên trong bản ghi đã ghi đủ (Silent Bit-Rot):
      [Header 8B] [Rec #1: độ dài hợp lệ, đủ bytes nhưng 1 bit bị lật -> actual_crc != expected_crc]
                                                       ▲
                                                       └── Từ chối ngay với `ErrorKind::InvalidData`!
```

Tại sao phiên bản chuyên nghiệp phải chuyển từ định dạng văn bản `SET:k=v\n` sang **khung nhị phân có `CRC32` và `seq: u64`**? Có ba lý do cốt lõi:
1. **Không giới hạn ký tự đầu vào**: Định dạng `SET:k=v\n` sụp đổ ngay lập tức nếu khóa chứa dấu `=` hay `:`, hoặc giá trị chứa ký tự xuống dòng `\n` (như chuỗi JSON đa dòng). Định khung theo độ dài tường minh `[klen: u32 LE][vlen: u32 LE]` cho phép lưu bất kỳ chuỗi UTF-8 hợp lệ nào (kể cả rỗng `""`, ký tự điều khiển `\n`, tiếng Việt có dấu) mà không cần cơ chế thoát ký tự dễ lỗi.
2. **Phân tách rạch ròi Đuôi ghi rách (*Torn Tail*) và Lỗi lật bit (*Bit-Rot*)**: Trong bộ đọc `WalLog::open`, trước khi cấp phát `vec![0u8; klen]` hay `vec![0u8; vlen]`, ta luôn kiểm tra hai điều kiện: (a) tổng độ dài khung `WAL_RECORD_OVERHEAD + klen + vlen` có vượt quá số byte còn lại `remaining` của tệp hay không (nếu vượt, đây chắc chắn là bản ghi cuối bị cắt cụt khi sập nguồn -> dừng đọc và cắt bỏ bằng `file.set_len(valid_end_offset)` + `file.sync_all()`); và (b) `klen <= MAX_KEY_BYTES` và `vlen <= MAX_VALUE_BYTES` để chặn đứng bẫy cấp phát OOM do độ dài rác. Sau khi đọc đủ khung mà `crc32_ieee` không khớp, bộ đọc lập tức phát hiện **hỏng dữ liệu âm thầm (*bit-rot*)** và báo lỗi `InvalidData` thay vì âm thầm trả về sai dữ liệu.
3. **Chủ động kiểm soát `SyncPolicy` & Gom nhóm đồng bộ (*Group Commit*)**: Mỗi lệnh `fsync` trên SSD tiêu tốn hàng chục micro-giây đến vài mili-giây; nếu gọi `sync_data()` sau từng khóa đơn lẻ trong một đợt nhập `1.000` bản ghi, thông lượng bị khóa chặt ở vài trăm đến vài nghìn thao tác/giây. Cơ chế `write_batch` (dùng `BufWriter` gom cả bó bản ghi rồi gọi `flush()?` và **duy nhất `1` lần `sync_data()?`**) nhân thông lượng ghi bền vững lên hàng chục lần mà vẫn bảo toàn tính nguyên tử của lô ghi. Ngoài ra, mô hình `SyncPolicy` (`SyncDataOnWrite`, `SyncAllOnWrite`, `Buffered`) cho phép kỹ sư chủ động cân chỉnh giữa độ bền tức thời tuyệt đối và thông lượng nhóm tối đa.

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Giả sử một tệp `wal.log` có tiêu đề `8` byte hợp lệ, theo sau là `2` bản ghi hoàn chỉnh (`Rec #1` từ byte `8..45`, `Rec #2` từ byte `45..82`). Trong hai sự cố độc lập dưới đây, `WalLog::open` sẽ hành xử ra sao và trả về kết quả gì?
1. **Sự cố A**: Máy chủ mất điện đúng lúc tiến trình đang ghi `Rec #3` dài `50` byte, khiến trên đĩa xuất hiện thêm `19` byte từ `82..101` (với `klen = 20`, `vlen = 9` trong phần đầu).
2. **Sự cố B**: Tia vũ trụ hoặc lỗi flash làm lật đúng `1` bit bên trong phần giá trị của `Rec #1` (kích thước tệp vẫn là `82` byte, các trường độ dài vẫn khớp).

- **Phân tích**:
  1. **Với Sự cố A**: Sau khi đọc thành công `Rec #1` và `Rec #2`, biến `valid_end_offset = 82` và `remaining = 101 - 82 = 19` byte. Vì `19 < WAL_RECORD_OVERHEAD (21)` (hoặc giả sử có `25` byte mà `21 + 20 + 9 = 50 > 25`), `WalLog::open` nhận diện chính xác **đuôi bị ghi rách (*torn tail*)**, không áp dụng `Rec #3` nửa vời, gọi `file.set_len(82)` + `file.sync_all()`, đặt con trỏ ghi tại byte `82`, và trả về `replayed_records = 2, truncated_tail_bytes = 19`.
  2. **Với Sự cố B**: Khi đọc `Rec #1` tại offset `8`, đủ `37` byte cho khung nên bộ đọc tính lại `crc32_ieee` và phát hiện `actual_crc != expected_crc`. Vì đây là hỏng dữ liệu trên một khung đã hoàn chỉnh chứ không phải đuôi bị cắt cụt, `WalLog::open` trả về **`Err(io::ErrorKind::InvalidData)`**, ngăn chặn tuyệt đối việc nạp dữ liệu sai lệch lên `MemTable`!
</details>

---

### 3. `MemTable`, Bia mộ (*Tombstone*) & Lỗi "Ma sống lại" cùng Mô hình Bộ nhớ & Quyền Aquascope

Sau khi bản ghi đã nằm chắc trên WAL, động cơ lưu trữ đưa cặp `(key, value)` vào **`MemTable`** trên RAM. Trong Rust thuần thư viện chuẩn, `std::collections::BTreeMap<String, ValueEntry>` là cấu trúc lý tưởng cho `MemTable` vì ba lý do: (1) duy trì sẵn mọi khóa theo thứ tự từ điển tăng dần trong $O(\log N)$, nên khi xả xuống đĩa ta chỉ việc duyệt tuyến tính `memtable.iter()` là thu ngay được một `SSTable` đã sắp xếp sẵn mà không cần bước `sort` tốn kém; (2) hỗ trợ truy vấn dải `range(start..=end)` gốc; và (3) lưu nút theo mảng B-Tree liền kề thân thiện với bộ nhớ đệm L1/L2 của CPU hơn nhiều so với cây nhị phân cấp phát từng nút rời rạc.

Tuy nhiên, thiết kế `MemTable` trong một LSM-Tree hoàn chỉnh ẩn chứa một nguyên tắc sống còn mà nhiều cài đặt sơ khai thường làm sai: **`delete(key)` KHÔNG ĐƯỢC PHÉP gọi `self.entries.remove(key)`**! Hãy quan sát thảm họa **Lỗi Ma Sống Lại (*Zombie Key Resurrection*)** xảy ra nếu lập trình viên lỡ xóa trực tiếp khóa khỏi `BTreeMap`:

```text
  SO SÁNH XÓA TRỰC TIẾP VS XÓA BIA MỘ (TOMBSTONE) KHI ĐÃ CÓ SSTABLE TRÊN ĐĨA

  ❌ CÀI ĐẶT NGÂY THƠ (`memtable.remove("user:2")`):
     1. put("user:2", "Bob")  -> flush() -> [SSTable L0_1: "user:2" = "Bob"]
     2. delete("user:2")      -> WAL ghi DEL, nhưng MemTable gọi `.remove("user:2")` (rỗng!)
     3. get("user:2")         -> Kiểm MemTable: KHÔNG THẤY -> Tìm xuống L0_1 -> TRẢ VỀ "Bob"!! (MA SỐNG LẠI!)

  ✅ CÀI ĐẶT CHUẨN LSM-TREE (`memtable.insert("user:2", ValueEntry { seq: 5, value: None })`):
     1. put("user:2", "Bob")  -> flush() -> [SSTable L0_1: "user:2" = Some("Bob") (seq=2)]
     2. delete("user:2")      -> WAL ghi DEL(seq=5) -> MemTable lưu `"user:2" -> None (TOMBSTONE, seq=5)`
     3. get("user:2")         -> Kiểm MemTable: GẶP TOMBSTONE (`None`) -> DỪNG TÌM L0_1, TRẢ VỀ `None` NGAY!
     4. flush() tiếp          -> Bia mộ `None (seq=5)` xuống L0_2 -> Vẫn che khuất L0_1 cho tới khi Compaction đáy!
```

Hơn thế nữa, nhờ thiết kế bia mộ (*Tombstone*) và chuỗi số thứ tự đơn điệu `seq: u64`, thao tác **`delete(key)` trong LSM-Tree là một phép ghi mù (*blind write*)**: động cơ không cần đọc bất kỳ tệp `SSTable` nào trên đĩa để kiểm tra xem `key` có đang tồn tại ở tầng cũ hay không, mà chỉ việc nối bản ghi `WalOp::Delete` vào WAL rồi chèn `ValueEntry { seq, value: None }` vào `MemTable` trong $O(\log N)$ trên RAM! Nếu khóa đó vốn chưa từng tồn tại, bia mộ sẽ tự động bị dọn sạch ở lượt `Compaction` tầng đáy kế tiếp.

Hãy đồng thời quan sát hai sơ đồ kiến trúc dưới góc nhìn của trình biên dịch Rust 2024: **bố cục bộ nhớ Stack vs Heap của `MemTable` đối chiếu định dạng đĩa `SSTable`**, và **mô hình quyền sở hữu Aquascope (`R / W / O`)** bảo vệ tính nhất quán khi xả `MemTable` hoặc đọc `WalLog`:

```text
  [1] BỐ CỤC RAM CỦA `MemTable` (`BTreeMap<String, ValueEntry>`) VS DỮ LIỆU PHẲNG TRÊN `SSTable`

  TRONG RAM (`size_of::<String>() = 24B`, `size_of::<ValueEntry>() = 32B` trên kiến trúc 64-bit):
  ┌──────────────────────────────────────────────────────────────────────┐
  │ Nút BTreeMap (Stack/Heap nội bộ):                                    │
  │  Key: String(ptr, len, cap) [24B] ───► Heap: b"user:02"              │
  │  Val: ValueEntry {                                                   │
  │         seq: u64 [8B],                                               │
  │         value: Option<String> [24B nhờ NPO!] ───► Heap: b"Bình"      │
  │       }                                                              │
  └──────────────────────────────────────────────────────────────────────┘
  * Chú ý NPO (Null Pointer Optimization, Chương 10): `String` có `NonNull` nên `Option<String>`
    vẫn chỉ chiếm đúng 24 byte (`ptr == 0` biểu diễn biến thể `None` = Tombstone, 0 byte thừa)!

  TRÊN ĐĨA (`SSTable` — Mảng byte liên tiếp Little-Endian, không con trỏ, không padding):
  ┌──────────┬──────────┬──────────┬──────────┬────────────┬──────────────┐
  │ seq: u64 │ tomb: u8 │ klen:u32 │ vlen:u32 │ b"user:02" │ b"Bình"      │
  │ 8 byte   │ 1 byte   │ 4 byte   │ 4 byte   │ 7 byte     │ 5 byte       │
  └──────────┴──────────┴──────────┴──────────┴────────────┴──────────────┘

  [2] PHÂN TÍCH QUYỀN AQUASCOPE (`R / W / O`) TRONG `MiniLsmEngine`:
  Mã nguồn Rust                           Quyền trên `engine`        Rủi ro nếu C++ cho phép chạy
  ───────────────────────────────────────────────────────────────────────────────────────────────────
  1. let entry = engine.memtable.get("k") engine:   [R - -]          C++ giữ `const ValueEntry*` trỏ
         .unwrap();                       entry:    [R - O]          thẳng vào nút `BTreeMap` trên RAM
                                          Mất quyền [W]!
  2. engine.flush_memtable()?; // E0502!  cần engine: [- W -]        `flush_memtable` gọi `memtable.clear()`
                                          NHƯNG chỉ có [R - -]!      giải phóng hết các nút `BTreeMap`!
  3. println!("{:?}", entry.value);       kéo dài mượn qua bước 2    C++ đọc nhầm vùng nhớ đã `free()`
                                          -> Borrow Checker chặn!    (Use-After-Free / UAF, Chương 38)!
```

Nhờ quy tắc độc quyền truy cập (*Aliasing XOR Mutability*) và hệ thống NLL của Rust 2024, hàm `MiniLsmEngine::get(&mut self, key)` trả về giá trị sở hữu `io::Result<Option<String>>` (tách rời hoàn toàn khỏi vòng đời `&self` sau khi đọc xong từ RAM hoặc từ khối đĩa), nên mã gọi có thể thoải mái xen kẽ `get()`, `put()`, `delete()`, `flush_memtable()` và `compact_all()` mà **không bao giờ** giữ sót một con trỏ treo nào vào cấu trúc bên trong đang bị nén hoặc giải phóng!

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Xét một `MiniLsmEngine` đang lưu `("acc:10", "500")` trong `SSTable L0_1` (`seq = 1`) và `("acc:10", "900")` trong `SSTable L0_2` (`seq = 2`). Sau đó ứng dụng gọi `engine.delete("acc:10")?` (sinh `seq = 3`) và tiếp tục gọi `engine.put("acc:20", "100")?` (với `memtable_max_entries = 2`, kích hoạt `flush_memtable()` tạo `L0_3`). Hãy trả lời:
1. Sau khi `L0_3` được tạo ra, `L0_3` chứa những bản ghi nào và trong `MemTable` còn gì?
2. Khi gọi `engine.get("acc:10")?`, động cơ duyệt qua các thành phần theo thứ tự nào và dừng lại ở đâu? Tại sao `Option<String>` bên trong `ValueEntry` lại không tốn thêm 8 byte thẻ phân biệt (*tag*) trên RAM 64-bit?

- **Phân tích**:
  1. Trước khi xả, `MemTable` giữ `("acc:10", ValueEntry { seq: 3, value: None })` và `("acc:20", ValueEntry { seq: 4, value: Some("100") })`. Vì `len() == 2 >= memtable_max_entries`, lệnh `put("acc:20", ...)` tự động xả cả hai mục (đã sắp xếp `"acc:10"` trước `"acc:20"`) xuống `L0_3` (trong đó `"acc:10"` mang cờ `tombstone = 1`) rồi xóa trắng `MemTable` (`memtable_len() == 0`) và cắt trắng `wal.log`.
  2. Khi gọi `engine.get("acc:10")?`: bước 1 kiểm tra `MemTable` (trống -> bỏ qua); bước 2 quét `l0_tables` **ngược từ mới nhất về cũ nhất** (`L0_3 -> L0_2 -> L0_1`). Ngay tại `L0_3`, bộ đọc tìm thấy `"acc:10"` với `value: None` (Tombstone) nên lập tức trả về **`Ok(None)`** mà **không chạm tới `L0_2` hay `L0_1`**. Còn trên RAM, `String` chứa con trỏ `Unique<u8>` (không bao giờ null), nên trình biên dịch Rust áp dụng **Tối ưu hóa Con trỏ Rỗng (*Null Pointer Optimization — NPO*)**: `Option<String>` chiếm đúng `24` byte bằng chính `String` (giá trị `ptr == 0` đại diện cho `None`/Tombstone).
</details>

---

### 4. Giải phẫu Tệp `SSTable` Bất biến: Data Blocks, Chỉ mục Thưa, Bộ lọc Bloom & Luồng Đọc Đa Tầng

Khi `MemTable` chạm ngưỡng (`memtable_max_entries` hoặc `memtable_max_bytes`), dữ liệu trên RAM được tuần tự hóa thành một tệp **`SSTable` (*Sorted String Table*)** bất biến trên đĩa. Tại sao `SSTable` có thể vừa nén chặt không gian, vừa cho phép tìm kiếm điểm nhanh mà không phải đọc toàn bộ tệp lên RAM? Câu trả lời nằm ở **bố cục 4 vùng** chuẩn mực của `SSTable`:

```text
  BỐ CỤC TỆP SSTABLE (`LS34`) — `SsTableBuilder` -> `SsTableReader`

  Offset 0
  ┌────────────────────────────────────────────────────────────────────────────────────────────┐
  │ [VÙNG 1: DATA REGION] — Các cặp (key, ValueEntry) sắp xếp tăng dần nghiêm ngặt theo key    │
  │  Offset 0   : [k00="user:01", seq=1, live, val="An"]   ◄── SparseIndex[0] = ("user:01",0)  │
  │               [k01="user:02", seq=2, live, val="Bình"]                                     │
  │               ... (mỗi `sparse_index_interval` khóa tạo 1 mốc chỉ mục)                     │
  │  Offset B1  : [k04="user:05", seq=5, live, val="Giang"]◄── SparseIndex[1] = ("user:05",B1  │
  ├────────────────────────────────────────────────────────────────────────────────────────────┤
  │ [VÙNG 2: INDEX & BOUNDS REGION] (tại `index_offset`)                                       │
  │  [min_key: "user:01"][max_key: "user:12"][count: u32][SparseEntry("user:01", 0), ...]      │
  ├────────────────────────────────────────────────────────────────────────────────────────────┤
  │ [VÙNG 3: BLOOM FILTER REGION] (tại `bloom_offset`)                                         │
  │  [num_bits: u32 LE][num_hashes: u8][bitset bytes...]                                       │
  ├────────────────────────────────────────────────────────────────────────────────────────────┤
  │ [VÙNG 4: FIXED FOOTER — ĐÚNG 32 BYTE TẠI `file_len - 32 .. file_len`]                      │
  │  [index_offset:8B][bloom_offset:8B][entry_count:4B][body_crc:4B][footer_crc:4B]["LS34":4B] │
  └────────────────────────────────────────────────────────────────────────────────────────────┘
```

Khi khởi động hoặc sau khi xả bảng mới, `SsTableReader::open` **chỉ thực hiện 1 lần nhảy tới `file_len - 32`** để kiểm chứng `Footer` (xác thực `SST_MAGIC = "LS34"` và `footer_crc`), rồi nạp duy nhất Vùng 2 (**biên `[min_key, max_key]` + `sparse_index`**) và Vùng 3 (**`BloomFilter`**) lên RAM. Toàn bộ Vùng 1 chứa hàng chục đến hàng trăm megabyte giá trị thực tế vẫn nằm yên trên đĩa cứng! Hãy theo dõi 4 tầng lọc thông minh mỗi khi `SsTableReader::get(key)` được gọi:

1. **Lọc biên khóa (*Range Bound Check*) trong $O(1)$**: Nếu `key < min_key || key > max_key`, khóa chắc chắn không nằm trong SSTable này -> tăng bộ đếm `range_skips` và trả về `None` với **0 lần đọc đĩa**, thậm chí không cần tính hàm băm Bloom!
2. **Bộ lọc xác suất Bloom (*Bloom Filter*) dựa trên Double Hashing Kirsch–Mitzenmacher**: Để tránh đánh thức ổ đĩa với những khóa không tồn tại nhưng tình cờ rơi lọt vào khoảng `[min_key .. max_key]`, `BloomFilter` sử dụng một mảng bit gồm $m$ bit và $k$ hàm băm. Thay vì chạy $k$ hàm băm mật mã nặng nề, kỹ thuật kinh điển của Kirsch & Mitzenmacher chứng minh chỉ cần **hai giá trị băm 64-bit độc lập** $(h_1, h_2)$ (từ FNV-1a 64-bit và SplitMix64 ép lẻ để bước nhảy khác `0`) để sinh ra $k$ vị trí bit:
   $$g_i(x) = (h_1(x) + i \cdot h_2(x)) \bmod m, \quad i \in \{0, 1, \dots, k - 1\}$$
   Số lượng hàm băm tối ưu theo lý thuyết xác suất là $k = \text{round}\left(\frac{m}{n} \ln 2\right) \approx 0.693 \times \text{bits\_per\_key}$, và xác suất dương tính giả (*False Positive Rate — FPR*) xấp xỉ:
   $$P_{\text{fp}} \approx \left(1 - e^{-kn/m}\right)^k$$
   Với cấu hình chuẩn công nghiệp `bits_per_key = 10` (`k = 7`), mỗi `1` triệu khóa chỉ tốn khoảng `1.2 MB` RAM nhưng chặn đứng tới **`~99.2%`** lượt đọc đĩa vô ích (FPR $\approx 0.82\%$), trong khi **xác suất âm tính giả bằng `0` tuyệt đối** (*no false negatives*): nếu bất kỳ bit nào trong $k$ vị trí mang giá trị `0`, khóa chắc chắn `100%` không có trong tệp SSTable đó (`bloom_skips += 1`)!
3. **Tìm kiếm nhị phân trên Chỉ mục Thưa (`partition_point`)**: Chỉ khi cả biên khóa lẫn `BloomFilter` đều cho phép đi tiếp (`~0.8%` trường hợp khóa không tồn tại hoặc `100%` khóa thực sự có mặt), `SsTableReader` chạy `self.sparse_index.partition_point(|e| e.key.as_str() <= key)` ngay trên RAM ($O(\log |\text{index}|)$). Thao tác này tìm ra mốc chỉ mục `idx - 1` lớn nhất có khóa nhỏ hơn hoặc bằng `key` cần tìm, xác định đúng một đoạn nhỏ `[block_start .. block_end]` trên đĩa (chỉ gồm tối đa `sparse_index_interval` bản ghi thay vì toàn bộ tệp!).
4. **Một lần nhảy Seek và đọc khối giới hạn (*Bounded Disk Read*)**: `SsTableReader` mở tệp, nhảy thẳng tới `block_start`, đọc đúng `block_end - block_start` byte vào bộ đệm trong **1 lần đọc tuần tự**, rồi quét tuyến tính vài phần tử (dừng ngay khi gặp `entry_key > key`). Hơn nữa, vì `SsTableReader` không giữ `File` handle mở vĩnh viễn cho hàng trăm tệp cũ, hệ thống không bao giờ cạn kiệt File Descriptor và tương thích trơn tru với thao tác xóa tệp trên cả Windows lẫn POSIX lúc nén gộp!

Kết hợp nhiều tầng lại, đường dẫn đọc `MiniLsmEngine::get(key)` đạt độ chính xác tuyệt đối:
- **Tầng `MemTable`**: Tra cứu đầu tiên ($O(\log N)$ trên RAM); thấy giá trị hoặc thấy Tombstone là trả kết quả ngay.
- **Tầng `L0` (`l0_tables.iter().rev()`)**: Vì các tệp `L0` sinh ra từ các lần xả `MemTable` ở những thời điểm khác nhau nên dải khóa của chúng **có thể chồng lấn nhau**. Do đó bắt buộc phải duyệt từ **tệp `L0` mới nhất đến cũ nhất**.
- **Tầng `L1` (`l1_tables`)**: Sau khi chạy nén gộp `Compaction`, các tệp `L1` đã được chia tách thành **các phân đoạn không bao giờ chồng lấn dải khóa** và sắp xếp tăng dần (`l1[0].max_key < l1[1].min_key`). Vì vậy động cơ chỉ cần một phép `partition_point(|t| t.min_key() <= key)` trên `l1_tables` để chọn ra **tối đa đúng 1 tệp `L1` duy nhất** có thể chứa `key`, thay vì phải kiểm tra toàn bộ tầng `L1`!

---

### 5. Tiến trình Nén gộp K-Way Merge (`BinaryHeap`), Hạ cánh Bia mộ & `MANIFEST` Nguyên tử

Nếu chỉ xả `MemTable` mãi xuống `L0`, số lượng tệp `L0` chồng lấn sẽ tăng tuyến tính, khiến độ trễ đọc và dung lượng bản ghi trùng lặp tăng vọt. Tiến trình **Nén gộp (*Compaction*)** giải quyết triệt để hai bài toán cùng lúc: thu hồi dung lượng đĩa từ các phiên bản cũ bị ghi đè và bia mộ, đồng thời sắp xếp lại các tệp thành các phân đoạn `L1` không chồng lấn.

Động cơ `ch34` cài đặt thuật toán **K-Way Merge Streaming** với độ phức tạp bộ nhớ cực nhỏ bằng cách mở mỗi `SsTable` đầu vào qua một con trỏ đọc tuần tự đệm `SsTableCursor` (`BufReader` 8 KB) kết hợp hàng đợi ưu tiên **`BinaryHeap<Reverse<MergeHeapItem>>`** ([Chương 28](./chuong_28.md)–[Chương 30](./chuong_30.md)). Khóa bí quyết nằm ở hàm so sánh `Ord` của `MergeHeapItem`:

```text
  SO SÁNH THỨ TỰ TRONG `BinaryHeap<Reverse<MergeHeapItem>>`:
    item_a < item_b  khi  (item_a.key < item_b.key)
                     HOẶC (item_a.key == item_b.key VÀ item_a.seq > item_b.seq)

  KẾT QUẢ BẬT RA TỪ MIN-HEAP (`Reverse`):
    Lượt 1: ("item:00", seq=10, Some("new_0"))  ──► last_key = "item:00" -> GIỮ LẠI (bản mới nhất!)
    Lượt 2: ("item:00", seq=1,  Some("old_0"))  ──► trùng last_key       -> BỎ QUA (overwritten_versions_dropped += 1)
    Lượt 3: ("item:02", seq=12, None [TOMB])    ──► last_key = "item:02" -> TẦNG ĐÁY -> XÓA BIA MỘ (tombstones_dropped += 1)
    Lượt 4: ("item:02", seq=3,  Some("old_2"))  ──► trùng last_key       -> BỎ QUA!
```

Tại sao quy tắc **"chỉ được phép xóa vĩnh viễn Bia mộ khi nén xuống TẦNG ĐÁY CUỐI CÙNG (*Bottommost Level*)"** lại quan trọng đến vậy? Giả sử một động cơ có 3 tầng (`L0`, `L1`, `L2`) và bạn chạy nén cục bộ chỉ gồm `L0 + L1` (không chạm tới `L2`), trong đó khóa `"user:9"` nằm ở `L2` với giá trị `"Alice"` (`seq = 1`) và có bia mộ xóa ở `L0` (`seq = 50`). Nếu bạn vội xóa mất bia mộ ở tầng `L1`, thì lần đọc tiếp theo sẽ trượt qua `L1` xuống `L2` và làm `"Alice"` sống lại thành Zombie! Trong kiến trúc `L0 + L1` của `MiniLsmEngine::compact_all`, toàn bộ `L0` và `L1` đều được đưa vào cùng phép gộp — nghĩa là không còn bất kỳ tầng nào cũ hơn bên dưới `L1` nữa — nên mọi bia mộ thắng cuộc đều an toàn tuyệt đối để loại bỏ vĩnh viễn, giải phóng hoàn toàn dung lượng đĩa! (Và nếu mọi khóa sống đều bị xóa sạch sau `compact_all`, động cơ thậm chí không tạo tệp `SSTable` rỗng mà thu hồi sạch về `0` tệp trên đĩa!).

Cuối cùng, hãy xem xét **bài toán an toàn khi mất điện trong lúc Xả bảng (`flush_memtable`) và Nén gộp (`compact_all`)**. Điều gì xảy ra nếu máy chủ sập nguồn đúng vào khoảng giữa hai thao tác tệp tin? Hãy theo dõi máy trạng thái giao dịch đĩa thông qua tệp sổ mục lục **`MANIFEST` (`manifest.dat`)** có bảo vệ `CRC32` và dấu mốc **`flushed_seq`**:

```text
  MÁY TRẠNG THÁI CHỐNG SẬP NGUỒN CỦA `flush_memtable` & `compact_all` QUA `MANIFEST`

  [FLUSH]: MemTable (seq 1..50) ──► Ghi .sst.tmp ──► sync_all ──► rename thành L0_000001.sst
                                                                       │
           (A) Mất điện TRƯỚC ĐÂY:                                     ▼
               MANIFEST vẫn ghi flushed_seq=0,                Ghi .manifest.dat.tmp + sync_all
               wal.log vẫn còn đủ seq 1..50                   ──► rename đè `manifest.dat` (flushed_seq=50)
               => Restart: xóa L0_000001.sst mồ côi,                   │
                  phát lại wal.log -> ĐỦ 100%!                         ▼
                                                              (B) Mất điện SAU MANIFEST, TRƯỚC `wal.reset()`:
                                                                  MANIFEST đã có L0_000001.sst & flushed_seq=50!
                                                                  => Restart: nạp L0_000001.sst,
                                                                     bỏ qua mọi bản ghi WAL có seq <= 50!
                                                                       │
                                                                       ▼
                                                              `memtable.clear()` + `wal.reset()` (cắt về 8B)

  [COMPACT]: Đọc L0 + L1 cũ ──► Ghi L1 mới (.tmp -> sync_all -> rename)
                                        │
                                        ▼
                              Swap nguyên tử `manifest.dat` sang danh sách L1 mới
                                        │
                  (C) Mất điện SAU MANIFEST, TRƯỚC `remove_file(L0/L1 cũ)`:
                      Restart chỉ nạp tệp có tên trong MANIFEST -> xóa các tệp `.sst` mồ côi cũ!
                      => Tuyệt đối KHÔNG BAO GIỜ đọc nhầm tệp cũ chứa dữ liệu đã bị xóa!
```

Chính quy trình **Ghi tệp mới hoàn chỉnh (`sync_all` + `rename`) → Chốt `MANIFEST` nguyên tử → Dọn `WAL` / Xóa tệp cũ** kết hợp với bước tự động quét dọn các tệp `.tmp` và `.sst` mồ côi ngay khi `MiniLsmEngine::open` khởi động giúp toàn bộ chu trình sống của động cơ đạt chuẩn an toàn chống mất điện cấp sản xuất!

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Một `MiniLsmEngine` vừa hoàn tất giai đoạn ghi các khóa `item:00..item:05` vào `SSTable L1_000001.sst` (`seq 1..6`), sau đó ghi tiếp lô thứ hai cập nhật `"item:00"` (`seq 7`), xóa `"item:02"` (`seq 8`) vào `L0_000002.sst`. Bây giờ gọi `compact_all()`:
1. Giả sử máy chủ mất điện **ngay sau khi** `manifest.dat` mới (chỉ ghi `L1_000003.sst`) được `rename` xong, nhưng **ngay trước khi** vòng lặp `fs::remove_file` kịp xóa `L1_000001.sst` và `L0_000002.sst`. Khi máy chủ khởi động lại bằng `MiniLsmEngine::open`, `"item:02"` có bị đọc nhầm trở lại từ `L1_000001.sst` không? Vì sao?
2. Nếu thay vì nén toàn bộ `L0 + L1`, ta thiết kế một kiến trúc 3 tầng `L0 -> L1 -> L2` và chạy lệnh chỉ nén `L0` vào `L1` (không chạm `L2`), ta có được phép bỏ qua việc ghi bia mộ `("item:02", None)` vào `L1` không?

- **Phân tích**:
  1. **Tuyệt đối không!** Khi `MiniLsmEngine::open` chạy lại, bước đầu tiên là đọc `manifest.dat` (đã được thay thế nguyên tử với CRC32 hợp lệ), vốn **chỉ liệt kê `L1_000003.sst`**. Sau đó, vòng quét `fs::read_dir` nhận thấy `L1_000001.sst` và `L0_000002.sst` là các tệp `.sst` không nằm trong tập `active_names` của `MANIFEST`, nên lập tức xóa bỏ chúng khỏi đĩa trước khi phục vụ truy vấn. Kết quả `"item:02"` vẫn trả về `None` nhất quán 100%!
  2. **Không được phép!** Nếu `L2` vẫn còn giữ bản ghi sống `("item:02", "old")` từ quá khứ mà tầng nén `L0 -> L1` lại vội vứt bỏ bia mộ `"item:02"`, lần truy vấn `get("item:02")` tiếp theo không thấy ở `L0`/`L1` sẽ đọc xuống `L2` và làm khóa đã xóa sống lại! Chỉ khi nén tới **tầng đáy cuối cùng** (hoặc chứng minh được không tồn tại bất kỳ tệp nào ở các tầng sâu hơn có khoảng khóa giao nhau chứa `"item:02"`), động cơ mới được thu hồi bia mộ.
</details>

---

### 6. Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

Bảng dưới đây đối chiếu những thách thức cốt lõi khi cài đặt động cơ WAL và LSM-Tree giữa `C / C++`, nhóm ngôn ngữ có bộ thu gom rác (`Python / JS / Go`) và **Rust 2024**:

| Khía cạnh kỹ thuật | `C / C++` | `Python / JS / Go` | `Rust 2024` |
|---|---|---|---|
| **Khung nhị phân WAL & Checksum** | Dễ đọc quá biên `memcpy` khi gặp trường độ dài rác hoặc quên kiểm `CRC32` ở đuôi rách | Tốn cấp phát trung gian cho từng lát cắt byte hoặc ngoại lệ ẩn lúc phân tích | `read_array::<const N>` + kiểm biên `frame_len <= remaining` trước khi cấp phát `Vec` (`0` OOM/UB) |
| **An toàn Handle tệp & Nén gộp** | Quên `fclose()` làm cạn File Descriptor hoặc xóa tệp khi `mmap`/handle còn mở | Go `defer f.Close()` dễ nuốt lỗi `Sync()`; GC trì hoãn đóng tệp gây lỗi trên Windows | **RAII `Drop` tất định**: đóng `SsTableCursor` & `BufWriter::into_inner()` tường minh trước `rename`/`remove` |
| **An toàn tham chiếu MemTable** | Giữ `std::string_view` vào `std::map` xuyên qua `clear()` khi flush gây **Use-After-Free** | Trả bản sao chuỗi qua GC, không biểu diễn được quyền sở hữu duy nhất lúc xả bảng | **Chặn `E0502` lúc biên dịch**: không thể giữ tham chiếu `&MemTable` xuyên qua `flush_memtable()` |
| **Biểu diễn Tombstone trên RAM** | Cần cờ `bool` hoặc con trỏ `nullptr` rời rạc dễ dereference nhầm | Cần hộp đối tượng hoặc giá trị sentinel riêng (tốn bộ nhớ phụ trên heap) | **`Option<String>` tối ưu NPO (`24` B)**: `None` đại diện bia mộ, không bao giờ dereference nhầm con trỏ null |
| **Tệp tạm nguyên tử & Chẩn đoán** | Dễ lỗi trộn lẫn `fflush` vs `fsync`, đòi hỏi Valgrind/TSan để dò rò rỉ | Khó ép thứ tự đồng bộ `tmp -> sync_all -> rename` đồng nhất đa nền tảng | **`#![forbid(unsafe_code)]`**, thuần `std`, bắt buộc kiểm tra `io::Result` qua `#[must_use]` |

#### Năm Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Dùng `File::flush()` để kỳ vọng bền vững WAL hoặc quên gọi `BufWriter::flush()?` trước khi hủy**:
   - ❌ **Đối mẫu**: Gọi `wal_file.write_all(&buf)?; wal_file.flush()?;` (trên `File`, `flush()` là hàm rỗng!) hoặc để `BufWriter` tự chạy `Drop` khi ghi lô `append_batch` (nếu đĩa đầy lúc `Drop`, lỗi I/O bị nuốt im lặng!).
   - ✅ **Chuẩn mực**: Dùng `BufWriter` bọc vòng ghi lô, gọi tường minh `writer.flush()?`, thu hồi hoặc trả mượn `File` để gọi `sync_data()?` / `sync_all()?` theo `SyncPolicy`.
2. **Xóa khóa khỏi `MemTable` bằng `BTreeMap::remove` khi có `SSTable` trên đĩa**:
   - ❌ **Đối mẫu**: Viết `self.memtable.remove(key)` trong `delete()`, khiến các phiên bản cũ trong `SSTable L0/L1` sống lại thành **Zombie Key** ngay sau lệnh xóa!
   - ✅ **Chuẩn mực**: Lưu bia mộ `ValueEntry { seq, value: None }` vào `MemTable`, truyền bia mộ xuống `SSTable` khi `flush_memtable()`, và chỉ dọn sạch bia mộ khi nén gộp tới **tầng đáy cuối cùng**.
3. **Tin tưởng mù quáng độ dài đọc từ WAL/SSTable hoặc dùng định dạng văn bản `SET:k=v\n`**:
   - ❌ **Đối mẫu**: Đọc `klen: u32` từ tệp rồi chạy thẳng `vec![0u8; klen as usize]` (1 byte bị hỏng biến `klen` thành `2 GB` gây sập OOM!), hoặc tách bằng `split_once('=')` khiến khóa chứa `'='` hay giá trị chứa `'\n'` làm hỏng cấu trúc nhật ký.
   - ✅ **Chuẩn mực**: Đóng khung nhị phân độ dài tường minh bảo vệ bằng `crc32_ieee`, kiểm tra `frame_len <= remaining` và `klen <= MAX_KEY_BYTES` **trước khi** cấp phát bất kỳ byte nào.
4. **Cắt trắng `WAL` trước khi chốt `MANIFEST` hoặc xóa tệp `SSTable` trước khi đóng cursor trên Windows**:
   - ❌ **Đối mẫu**: Xóa `wal.log` ngay sau khi vừa xả xong `MemTable` chưa kịp cập nhật `MANIFEST`, hoặc gọi `fs::remove_file` / `fs::rename` khi một `File` handle vẫn đang mở trên tệp đó.
   - ✅ **Chuẩn mực**: Ghi tệp mới `.tmp -> flush -> sync_all -> drop(file) -> rename -> sync_parent_dir`, chốt nguyên tử `manifest.dat` (kèm `flushed_seq`), rồi mới xóa `MemTable`, cắt trắng `WAL` hoặc gỡ các `SSTable` cũ.
5. **Duyệt `L0` theo thứ tự cũ-đến-mới hoặc xóa hết bia mộ ở các tầng trung gian**:
   - ❌ **Đối mẫu**: Quét `l0_tables.iter()` từ đầu tới cuối và trả ngay kết quả đầu tiên tìm thấy, vô tình trả về dữ liệu cũ hơn thay vì phiên bản mới nhất vừa xả.
   - ✅ **Chuẩn mực**: Luôn duyệt `l0_tables.iter().rev()` (từ mới nhất về cũ nhất) cho các bảng chồng lấn ở `L0`, dùng `partition_point` trên các phân đoạn `L1` không chồng lấn, và dùng `(key ASC, seq DESC)` trong `BinaryHeap<Reverse<...>>` lúc `Compaction`.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Năm thí nghiệm độc lập dưới đây bóc tách từng mảnh ghép cốt lõi của WAL và LSM-Tree. Mọi đoạn mã đều biên dịch và chạy hoàn toàn ngoại tuyến bằng `rustc --edition 2024`.

### Thí nghiệm 1: WAL Nhị phân Có khung CRC32, `sync_data` & Cắt đuôi Ghi rách (`set_len`)

Thí nghiệm này xây dựng một khung WAL nhị phân tối giản bảo vệ bằng CRC32, mô phỏng sự cố mất điện giữa lúc đang ghi bản ghi thứ ba, và chứng minh quy trình khôi phục cắt gọn đuôi rách để bản ghi mới tiếp theo nằm sạch sẽ trên đĩa.

```rust
use std::fs::{self, OpenOptions};
use std::io::{self, Write};

fn mini_crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

fn encode_frame(seq: u64, k: &str, v: &str) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&seq.to_le_bytes());
    out.extend_from_slice(&(k.len() as u32).to_le_bytes());
    out.extend_from_slice(&(v.len() as u32).to_le_bytes());
    out.extend_from_slice(k.as_bytes());
    out.extend_from_slice(v.as_bytes());
    let crc = mini_crc32(&out);
    out.extend_from_slice(&crc.to_le_bytes());
    out
}

fn main() -> io::Result<()> {
    let path = std::env::temp_dir().join(format!("ch34_lab1_{}.wal", std::process::id()));
    let _ = fs::remove_file(&path);

    // 1. Ghi 2 bản ghi hợp lệ + đồng bộ vật lý `sync_data`
    {
        let mut f = OpenOptions::new().read(true).write(true).create(true).truncate(true).open(&path)?;
        f.write_all(&encode_frame(1, "k=1", "v\n1"))?;
        f.write_all(&encode_frame(2, "k:2", "v=2"))?;
        // Mô phỏng sập nguồn: chỉ ghi 7 byte đầu của bản ghi thứ 3
        let torn = encode_frame(3, "broken", "crash");
        f.write_all(&torn[..7])?;
        f.sync_data()?;
    }

    // 2. Phục hồi: quét các khung đủ & đúng CRC32, cắt bỏ 7 byte rách ở đuôi
    let raw = fs::read(&path)?;
    let (mut pos, mut valid_end) = (0usize, 0usize);
    let mut recovered = Vec::new();
    while pos + 20 <= raw.len() {
        let seq = u64::from_le_bytes(raw[pos..pos + 8].try_into().unwrap());
        let klen = u32::from_le_bytes(raw[pos + 8..pos + 12].try_into().unwrap()) as usize;
        let vlen = u32::from_le_bytes(raw[pos + 12..pos + 16].try_into().unwrap()) as usize;
        let total = 16 + klen + vlen + 4;
        if pos + total > raw.len() {
            break; // Đuôi bị ghi rách!
        }
        let expected = u32::from_le_bytes(raw[pos + total - 4..pos + total].try_into().unwrap());
        assert_eq!(mini_crc32(&raw[pos..pos + total - 4]), expected);
        let key = std::str::from_utf8(&raw[pos + 16..pos + 16 + klen]).unwrap().to_string();
        let val = std::str::from_utf8(&raw[pos + 16 + klen..pos + 16 + klen + vlen]).unwrap().to_string();
        recovered.push((seq, key, val));
        pos += total;
        valid_end = pos;
    }

    let f = OpenOptions::new().write(true).open(&path)?;
    f.set_len(valid_end as u64)?;
    f.sync_all()?;
    assert_eq!(recovered.len(), 2);
    assert_eq!(raw.len() - valid_end, 7);
    println!("Lab 1 OK: phục hồi {} bản ghi (chứa '=', '\\n'), cắt bỏ {}B đuôi rách.", recovered.len(), raw.len() - valid_end);
    fs::remove_file(&path)?;
    Ok(())
}
```

### Thí nghiệm 2: `MemTable` với Bia mộ vs Minh họa "Lỗi Ma Sống Lại" (*Zombie Key Bug*)

Thí nghiệm này đặt hai chiến lược xóa cạnh nhau trên cùng một kịch bản có 1 `SSTable` đã xả xuống dưới: xóa bằng `BTreeMap::remove` khiến giá trị cũ ở `SSTable` sống lại thành Zombie, trong khi xóa bằng `Tombstone (None)` ngăn chặn triệt để.

```rust
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq)]
enum Entry {
    Live(String),
    Tombstone,
}

fn main() {
    let mut sst_l0 = BTreeMap::new();
    sst_l0.insert("user:2".to_string(), "Bob (L0 cũ)".to_string());

    // 1. ❌ Sai lầm: xóa khỏi BTreeMap bằng `.remove()`
    let mut naive_mem: BTreeMap<String, String> = BTreeMap::new();
    naive_mem.remove("user:2");
    let zombie = naive_mem.get("user:2").or_else(|| sst_l0.get("user:2"));
    assert_eq!(zombie.map(String::as_str), Some("Bob (L0 cũ)")); // MA SỐNG LẠI!

    // 2. ✅ Chuẩn LSM-Tree: chèn Bia mộ (`Entry::Tombstone`) vào MemTable
    let mut safe_mem: BTreeMap<String, Entry> = BTreeMap::new();
    safe_mem.insert("user:1".to_string(), Entry::Live("Alice".to_string()));
    safe_mem.insert("user:2".to_string(), Entry::Tombstone);

    let lookup = |key: &str| match safe_mem.get(key) {
        Some(Entry::Live(v)) => Some(v.as_str()),
        Some(Entry::Tombstone) => None, // DỪNG LẠI NGAY, không đọc xuống SSTable cũ!
        None => sst_l0.get(key).map(String::as_str),
    };
    assert_eq!(lookup("user:1"), Some("Alice"));
    assert_eq!(lookup("user:2"), None);
    println!("Lab 2 OK: Đã tái hiện Zombie Key khi .remove() và chặn đứng bằng Tombstone!");
}
```

### Thí nghiệm 3: Bộ lọc Bloom Filter (Double Hashing) — Đo Dương tính Giả & 0 Âm tính Giả

Thí nghiệm này cài đặt Bộ lọc Bloom hoàn toàn tất định với `h1 + i * h2`, kiểm tra `1.000` khóa thực có mặt đạt `0` âm tính giả, và đo trực tiếp hiệu quả giảm tỷ lệ dương tính giả khi tăng `bits_per_key` từ `4` lên `12` bit/khóa.

```rust
fn hash2(key: &[u8]) -> (u64, u64) {
    let mut h1 = 0xcbf2_9ce4_8422_2325u64;
    for &b in key {
        h1 = (h1 ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
    }
    let mut z = h1.rotate_left(31) ^ (key.len() as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    let h2 = (z ^ (z >> 27)) | 1;
    (h1, h2)
}

struct MiniBloom {
    bits: Vec<u8>,
    m: u64,
    k: u64,
}

impl MiniBloom {
    fn build(keys: &[String], bits_per_key: usize) -> Self {
        let m = (keys.len() * bits_per_key).max(64) as u64;
        let k = ((bits_per_key as f64) * std::f64::consts::LN_2).round().clamp(1.0, 16.0) as u64;
        let mut bf = Self { bits: vec![0u8; (m as usize).div_ceil(8)], m, k };
        for key in keys {
            let (h1, h2) = hash2(key.as_bytes());
            for i in 0..bf.k {
                let idx = (h1.wrapping_add(i.wrapping_mul(h2))) % bf.m;
                bf.bits[(idx / 8) as usize] |= 1u8 << (idx % 8);
            }
        }
        bf
    }

    fn may_contain(&self, key: &str) -> bool {
        let (h1, h2) = hash2(key.as_bytes());
        (0..self.k).all(|i| {
            let idx = (h1.wrapping_add(i.wrapping_mul(h2))) % self.m;
            (self.bits[(idx / 8) as usize] & (1u8 << (idx % 8))) != 0
        })
    }
}

fn main() {
    let live: Vec<String> = (0..1_000).map(|i| format!("live:{i:05}")).collect();
    for bpk in [4usize, 10, 14] {
        let bf = MiniBloom::build(&live, bpk);
        assert!(live.iter().all(|k| bf.may_contain(k)), "cấm âm tính giả!");
        let fp = (0..2_000).filter(|i| bf.may_contain(&format!("ghost:{i:05}"))).count();
        println!("bpk={bpk:>2} (k={}): FPR = {fp}/2000 ({:.2}%)", bf.k, fp as f64 / 20.0);
        if bpk >= 10 {
            assert!(fp < 40);
        }
    }
}
```

### Thí nghiệm 4: Tệp SSTable với Chỉ mục Thưa (`partition_point`) & Nhảy `Seek` Có chặn biên

Thí nghiệm này ghi `20` cặp khóa-giá trị tăng dần xuống một tệp SSTable đơn giản có khoảng chỉ mục thưa mỗi `4` khóa, rồi dùng tìm kiếm nhị phân trên `sparse_index` để nhảy thẳng `SeekFrom::Start` vào đúng khối chứa khóa `"k14"` mà chỉ đọc đúng `1` lát cắt byte nhỏ trên đĩa.

```rust
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom, Write};

fn main() -> io::Result<()> {
    let path = std::env::temp_dir().join(format!("ch34_lab4_{}.sst", std::process::id()));
    let _ = fs::remove_file(&path);

    let mut sparse_index: Vec<(String, u64)> = Vec::new();
    let data_end: u64;
    {
        let mut f = File::create(&path)?;
        let mut offset = 0u64;
        for i in 0..20u32 {
            let k = format!("k{i:02}");
            let v = format!("payload_{i:02}");
            if i % 4 == 0 {
                sparse_index.push((k.clone(), offset));
            }
            let mut rec = Vec::new();
            rec.extend_from_slice(&(k.len() as u32).to_le_bytes());
            rec.extend_from_slice(&(v.len() as u32).to_le_bytes());
            rec.extend_from_slice(k.as_bytes());
            rec.extend_from_slice(v.as_bytes());
            f.write_all(&rec)?;
            offset += rec.len() as u64;
        }
        f.sync_all()?;
        data_end = offset;
    }

    // Tra cứu "k14" qua chỉ mục thưa: nhảy vào khối bắt đầu từ "k12" tới trước "k16"!
    let target = "k14";
    let idx = sparse_index.partition_point(|(k, _)| k.as_str() <= target);
    let block_start = sparse_index[idx - 1].1;
    let block_end = sparse_index.get(idx).map_or(data_end, |(_, off)| *off);

    let mut f = File::open(&path)?;
    f.seek(SeekFrom::Start(block_start))?;
    let mut buf = vec![0u8; (block_end - block_start) as usize];
    f.read_exact(&mut buf)?;

    let mut pos = 0usize;
    let mut found = None;
    let mut scanned = 0usize;
    while pos < buf.len() {
        let kl = u32::from_le_bytes(buf[pos..pos + 4].try_into().unwrap()) as usize;
        let vl = u32::from_le_bytes(buf[pos + 4..pos + 8].try_into().unwrap()) as usize;
        let k = std::str::from_utf8(&buf[pos + 8..pos + 8 + kl]).unwrap();
        let v = std::str::from_utf8(&buf[pos + 8 + kl..pos + 8 + kl + vl]).unwrap();
        scanned += 1;
        if k == target {
            found = Some(v.to_string());
            break;
        }
        pos += 8 + kl + vl;
    }
    assert_eq!(found.as_deref(), Some("payload_14"));
    assert_eq!(scanned, 3); // Chỉ quét k12, k13, k14 thay vì cả 20 khóa!
    println!("Lab 4 OK: đọc khối [{}..{}] ({}B), quét {scanned}/20 khóa -> {:?}", block_start, block_end, buf.len(), found);
    fs::remove_file(&path)?;
    Ok(())
}
```

### Thí nghiệm 5: Nén gộp K-Way Merge (`BinaryHeap<Reverse<...>>`) Giải quyết `seq` & Dọn Bia mộ

Thí nghiệm cuối mô phỏng chính xác thuật toán hợp nhất K luồng bất biến có gắn `seq`, bảo đảm bản ghi mới nhất luôn thắng và các bia mộ được dọn sạch khi nén xuống tầng đáy.

```rust
use std::cmp::{Ordering, Reverse};
use std::collections::BinaryHeap;

#[derive(Clone, Eq, PartialEq)]
struct Item {
    key: &'static str,
    seq: u64,
    val: Option<&'static str>, // None = Tombstone
    src: usize,
}

impl Ord for Item {
    fn cmp(&self, other: &Self) -> Ordering {
        self.key
            .cmp(other.key)
            .then_with(|| other.seq.cmp(&self.seq)) // seq CAO HƠN được Reverse bật ra trước
            .then_with(|| self.src.cmp(&other.src))
    }
}
impl PartialOrd for Item {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> { Some(self.cmp(other)) }
}

fn main() {
    let streams = [
        vec![("a", 1, Some("old_a")), ("b", 2, Some("old_b")), ("d", 3, Some("keep_d"))],
        vec![("a", 5, Some("new_a")), ("b", 6, None)], // "a" ghi đè, "b" bị xóa
        vec![("c", 4, Some("mid_c")), ("d", 7, Some("new_d"))],
    ];
    let mut iters: Vec<_> = streams.iter().map(|s| s.iter().copied()).collect();
    let mut heap = BinaryHeap::new();
    for (src, it) in iters.iter_mut().enumerate() {
        if let Some((key, seq, val)) = it.next() {
            heap.push(Reverse(Item { key, seq, val, src }));
        }
    }

    let mut out = Vec::new();
    let mut last_key: Option<&'static str> = None;
    let is_bottommost = true;
    while let Some(Reverse(cur)) = heap.pop() {
        if let Some((key, seq, val)) = iters[cur.src].next() {
            heap.push(Reverse(Item { key, seq, val, src: cur.src }));
        }
        if last_key == Some(cur.key) {
            continue; // Bỏ phiên bản cũ bị ghi đè
        }
        last_key = Some(cur.key);
        match cur.val {
            None if is_bottommost => {} // Hạ cánh tầng đáy -> xóa sạch bia mộ!
            _ => out.push((cur.key, cur.val)),
        }
    }
    assert_eq!(out, vec![("a", Some("new_a")), ("c", Some("mid_c")), ("d", Some("new_d"))]);
    println!("Lab 5 OK: kết quả K-way merge = {out:?}");
}
```

> **Mã nguồn chuẩn thực hành đầy đủ ([`code/ch34/src/main.rs`](./code/ch34/src/main.rs))**: Cài đặt hoàn chỉnh toàn bộ hệ thống WAL nhị phân `CRC32`, `MemTable` hỗ trợ bia mộ, `BloomFilter`, `SsTableBuilder`/`SsTableReader`, `MiniLsmEngine` nhiều tầng kèm nén gộp `K-Way Merge` và sổ mục lục `MANIFEST` nguyên tử với **`#![forbid(unsafe_code)]`**, **`0` `#[allow(dead_code)]`** và **`24` unit tests** chạy song song an toàn. Bạn có thể chạy bằng `cd code && cargo run -p ch34` và `cd code && cargo test -p ch34`.

### Giải phẫu Kiến trúc Crate `ch34` & Bất biến Kỹ thuật

Toàn bộ crate [`code/ch34/src/main.rs`](./code/ch34/src/main.rs) tổ chức thành `5` tầng tách biệt rạch ròi, không dùng bất kỳ crate bên thứ ba nào (`0` phụ thuộc ngoài `std`):

1. **Tầng Nhật ký WAL (`WalOp`, `WalRecord`, `SyncPolicy`, `WalRecoveryReport`, `WalLog`)**:
   - Đóng gói nhị phân `LW34` bảo vệ từng bản ghi bằng `crc32_ieee`, kiểm tra `frame_len <= remaining` và `MAX_KEY_BYTES`/`MAX_VALUE_BYTES` trước khi cấp phát bộ đệm để chống lỗi OOM, tự động cắt bỏ đuôi bị ghi rách (`set_len` + `sync_all`) và phát hiện lật bit âm thầm (`InvalidData`).
   - Hỗ trợ `SyncPolicy` (`SyncDataOnWrite`, `SyncAllOnWrite`, `Buffered`) cùng `append_batch` gom nhiều bản ghi vào `BufWriter(8192)` trước một lần đồng bộ đĩa (*Group Commit*).
2. **Tầng Bộ nhớ Đệm (`ValueEntry`, `MemTable`)**:
   - Dùng `BTreeMap<String, ValueEntry>` tự động duy trì thứ tự tăng dần theo khóa, theo dõi ước lượng dung lượng `approx_bytes` và số lượng bia mộ `tombstone_count`, tách biệt rõ ràng khóa sống (`Some(String)`) với bia mộ (`None`).
3. **Tầng Lọc Xác suất (`BloomFilter`)**:
   - Cài đặt thuật toán Double Hashing Kirsch–Mitzenmacher từ hai hàm băm 64-bit tất định (`hash_pair_64`), hỗ trợ tuần tự hóa (`encode`) và giải mã (`decode`) để nhúng trực tiếp vào cuối mỗi tệp `SSTable`.
4. **Tầng Bảng Bất biến (`SparseIndexEntry`, `SsTableBuilder`, `SsTableReader`, `SsTableCursor`)**:
   - `SsTableBuilder` ghi qua `BufWriter` vào tệp `.tmp`, cưỡng chế thứ tự khóa tăng dần nghiêm ngặt ở từng lệnh `add`, nhúng vùng `[min_key, max_key]` + Chỉ mục Thưa + `BloomFilter` + Footer `32` byte chứa `body_crc`, `footer_crc` và nhãn `LS34`, rồi đổi tên nguyên tử và đồng bộ thư mục cha trên Unix.
   - `SsTableReader` chỉ giữ chỉ mục thưa, biên khóa và bộ lọc Bloom trên RAM; hỗ trợ đọc điểm có thống kê `range_skips`, `bloom_skips`, `sst_disk_reads` và kiểm chứng toàn vẹn toàn tệp `verify_full_checksum`.
5. **Tầng Động cơ & Sổ mục lục (`ManifestRecord`, `LsmConfig`, `BatchOp`, `LsmMetrics`, `CompactionReport`, `MiniLsmEngine`)**:
   - `MiniLsmEngine` điều phối trọn vẹn `put`, `delete`, `write_batch`, `get`, `scan_range`, tự động `flush_memtable` theo ngưỡng, tự động hoặc chủ động `compact_all` theo K-Way Merge (`BinaryHeap<Reverse<MergeHeapItem>>`), chia phân đoạn `L1` không chồng lấn, cập nhật nguyên tử `manifest.dat` với dấu mốc `flushed_seq`, và tự động dọn dẹp các tệp `.tmp`/`.sst` mồ côi khi khởi động lại sau sự cố.
   - Bộ `24` unit tests sử dụng `unique_temp_dir` gắn PID + `AtomicU64` kết hợp `TempDirGuard` đảm bảo chạy song song hoàn toàn độc lập; kiểm thử quyền tệp `0o600` và đồng bộ thư mục cha trên POSIX được đặt đúng chuẩn dưới `#[cfg(all(test, unix))]`.

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Khi tự tay lập trình WAL, `MemTable` và động cơ `MiniLsmEngine` trong Rust 2024, dưới đây là `5` mã lỗi biên dịch xuất hiện thường xuyên nhất ở cả pha kiểm tra kiểu/trait lẫn pha *Borrow Checker*:

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **E0599** | `no method named 'lines' found for struct 'BufReader<R>'` | Gọi `.lines()`, `.read_until()` hoặc `.flush()` mà quên đưa trait `BufRead` / `Write` / `Seek` vào phạm vi. | Thêm `use std::io::{BufRead, Seek, Write};` ở đầu mô-đun (như hàm `read_lines_correct`). |
| **E0382** | `borrow of moved value: 'wal_file'` | Truyền `wal_file` theo giá trị vào `BufWriter::new(wal_file)` làm chuyển quyền sở hữu, rồi tiếp tục gọi `wal_file.sync_data()?`. | Mượn khả biến `BufWriter::new(&mut wal_file)` hoặc thu hồi lại bằng `writer.into_inner()?.sync_data()?`. |
| **E0502** | `cannot borrow 'memtable' as mutable because it is also borrowed as immutable` | Đang giữ tham chiếu `&ValueEntry` hay `&String` từ `memtable.get("k")` xuyên qua lệnh chèn hoặc xả `MemTable`. | Chép/clone giá trị cần giữ ra hoặc kết thúc dùng tham chiếu đọc trước khi gọi thao tác sửa đổi. |
| **E0596** | `cannot borrow 'frozen' as mutable, as it is not declared as mutable` | Gọi các hàm thay đổi trạng thái (`put`, `delete`, `flush_memtable`, `append`) trên biến không khai báo `mut`. | Khai báo `let mut engine = ...;` ở nơi khởi tạo hoặc truyền `&mut`. |
| **E0716** | `temporary value dropped while borrowed` | Lấy lát cắt `&[u8]` trực tiếp từ biểu thức tạm `format!(...).as_bytes()` rồi sử dụng ở dòng sau khi chuỗi tạm đã bị hủy. | Lưu `let line = format!(...);` vào biến cục bộ trước khi mượn `line.as_bytes()`. |

### Chẩn đoán Thực tế từ `rustc --edition 2024` Khi Lập trình WAL & MemTable

Hãy quan sát đoạn mã minh họa tập hợp cả `5` lỗi đặc trưng trên khi thao tác với `BufReader`, `BufWriter`, `File` và `BTreeMap`:

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (dùng `rust,ignore` để minh họa chẩn đoán):
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{BufReader, BufWriter};

fn read_wal_broken(f: File) -> std::io::Result<()> {
    let reader = BufReader::new(f);
    for line in reader.lines() { // E0599: thiếu `use std::io::BufRead;`
        let _ = line?;
    }
    Ok(())
}

fn lsm_borrow_broken(mut memtable: BTreeMap<String, String>, wal_file: File) -> std::io::Result<()> {
    let wal_ro = File::open("wal.log")?;
    let _writer_ro = BufWriter::new(wal_ro);

    let writer = BufWriter::new(wal_file);
    let _ = writer;
    wal_file.sync_data()?; // E0382: `wal_file` đã bị move vào `writer`

    let slice = format!("SET:k=v\n").as_bytes(); // E0716: chuỗi tạm rơi cuối lệnh
    println!("{:?}", slice);

    let val_ref = memtable.get("k");
    memtable.insert("k".into(), "v2".into()); // E0502: mượn `&mut` khi `val_ref` còn mượn `&`
    println!("{:?}", val_ref);

    let frozen = memtable;
    frozen.insert("k2".into(), "v3".into()); // E0596: thiếu `mut` trên `frozen`
    Ok(())
}

fn read_lines_correct(f: File) -> std::io::Result<()> {
    use std::io::BufRead;
    let reader = BufReader::new(f);
    for line in reader.lines() {
        let _ = line?;
    }
    Ok(())
}
```

Đầu ra chẩn đoán thực tế từ trình biên dịch `rustc --edition 2024`:

```text
error[E0599]: no method named `lines` found for struct `BufReader<R>` in the current scope
   --> /tmp/ch34_diag2.rs:7:24
    |
  7 |     for line in reader.lines() { // E0599: thiếu `use std::io::BufRead;`
    |                        ^^^^^ method not found in `BufReader<File>`
    |
help: trait `BufRead` which provides `lines` is implemented but not in scope; perhaps you want to import it
    |
  1 + use std::io::BufRead;
    |

error[E0382]: borrow of moved value: `wal_file`
  --> /tmp/ch34_diag2.rs:19:5
   |
13 | fn lsm_borrow_broken(mut memtable: BTreeMap<String, String>, wal_file: File) -> std::io::Result<()> {
   |                                                              -------- move occurs because `wal_file` has type `File`, which does not implement the `Copy` trait
...
17 |     let writer = BufWriter::new(wal_file);
   |                                 -------- value moved here
18 |     let _ = writer;
19 |     wal_file.sync_data()?; // E0382: `wal_file` đã bị move vào `writer`
   |     ^^^^^^^^ value borrowed here after move
   |
   = note: you can use `File::try_clone` to duplicate a `File` instance

error[E0502]: cannot borrow `memtable` as mutable because it is also borrowed as immutable
  --> /tmp/ch34_diag2.rs:25:5
   |
24 |     let val_ref = memtable.get("k");
   |                   -------- immutable borrow occurs here
25 |     memtable.insert("k".into(), "v2".into()); // E0502: mượn `&mut` khi ...
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ mutable borrow occurs here
26 |     println!("{:?}", val_ref);
   |                      ------- immutable borrow later used here

error[E0596]: cannot borrow `frozen` as mutable, as it is not declared as mutable
  --> /tmp/ch34_diag2.rs:29:5
   |
29 |     frozen.insert("k2".into(), "v3".into()); // E0596: thiếu `mut` trên ...
   |     ^^^^^^ cannot borrow as mutable
   |
help: consider changing this to be mutable
   |
28 |     let mut frozen = memtable;
   |         +++

error[E0716]: temporary value dropped while borrowed
  --> /tmp/ch34_diag2.rs:21:17
   |
21 |     let slice = format!("SET:k=v\n").as_bytes(); // E0716: chuỗi tạm rơi...
   |                 ^^^^^^^^^^^^^^^^^^^^           - temporary value is freed at the end of this statement
   |                 |
   |                 creates a temporary value which is freed while still in use
22 |     println!("{:?}", slice);
   |                      ----- borrow later used here
   |
   = note: consider using a `let` binding to create a longer lived value
```

Chú ý một điểm tinh tế tương tự [Chương 31](./chuong_31.md): với lỗi `E0382`, gợi ý `File::try_clone` tạo ra hai handle cùng chia sẻ chung một con trỏ vị trí trong nhân OS, rất dễ gây loạn offset nếu dùng song song. Giải pháp chuẩn xác nhất trong WAL là dùng `BufWriter::new(&mut self.file)` (giữ trong một phạm vi `{ ... }` rồi gọi `flush()?`) trước khi gọi `self.file.sync_data()?`.

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ
1. **Biến ghi ngẫu nhiên thành ghi tuần tự**: LSM-Tree tiếp nhận mọi lệnh ghi vào WAL nối đuôi tuần tự và `MemTable` trên RAM, giảm mạnh khuếch đại ghi (WAF) trên SSD/HDD so với cập nhật trang tại chỗ của B+ Tree.
2. **Độ bền vững WAL thực thụ**: `File::flush()` không đẩy dữ liệu ra khỏi OS Page Cache; chỉ `sync_data()`/`sync_all()` mới bảo đảm bền vững sau mất điện. Đóng khung nhị phân kèm `CRC32` giúp tách bạch đuôi ghi rách cần cắt bỏ (`set_len`) với lỗi lật bit âm thầm (`InvalidData`), đồng thời `write_batch` gom nhóm giảm số lần `fsync`.
3. **Bia mộ (*Tombstone*) chống lỗi Ma sống lại**: Trong `MemTable` và `SSTable` bất biến, xóa dữ liệu không bao giờ xóa trực tiếp khỏi cây trên RAM mà phải ghi bản ghi bia mộ (`value: None`, $O(1)$ ghi mù) để che khuất mọi phiên bản cũ ở các tầng bên dưới.
4. **Đọc nhanh trên SSTable bất biến**: Tệp `SSTable` kết hợp ba lớp tăng tốc cho truy vấn điểm: kiểm tra dải khóa `[min_key, max_key]` trong $O(1)$, lọc âm tính tuyệt đối bằng `BloomFilter` (giảm `~99%` đọc đĩa vô ích với `10` bit/khóa), và tìm kiếm nhị phân trên `SparseIndex` để nhảy `Seek` đúng một khối hẹp.
5. **Nén gộp K-Way Merge & `MANIFEST` nguyên tử**: Sử dụng `BinaryHeap<Reverse<...>>` gộp các tệp sắp xếp theo `(key ASC, seq DESC)`, chỉ xóa sạch bia mộ khi nén tới tầng đáy cuối cùng, và luôn cập nhật nguyên tử `manifest.dat` (kèm dấu mốc `flushed_seq`) **sau** khi ghi xong tệp mới và **trước** khi làm mới WAL hay xóa tệp cũ.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Mô phỏng Phục hồi WAL Nhị phân Bị Rách Đuôi & Phát lại vào `MemTable`)**:
   Sử dụng `WalLog`, `WalRecord`, `WalOp`, `MemTable`, `SyncPolicy` và `unique_temp_dir` của `ch34`, viết hàm `replay_wal_with_torn_tail(records: &[WalRecord], torn_tail: &[u8]) -> std::io::Result<(usize, u64, Option<String>)>`:
   - Tạo thư mục tạm bằng `unique_temp_dir("ex1_wal")`, mở `WalLog::open`, ghi toàn bộ `records` bằng `append_batch`, sau đó đóng `WalLog`.
   - Mở lại tệp `wal.log` thô để nối thêm mảng byte rác `torn_tail` xuống cuối tệp rồi `sync_all()`.
   - Mở lại `WalLog::open`, phát lại các bản ghi phục hồi vào một `MemTable`, dọn sạch thư mục tạm và trả về `(report.replayed_records, report.truncated_tail_bytes, giá_trị_sống_của_"alpha")`. Viết `#[test]` kiểm chứng chuỗi `Put("alpha", "10") -> Put("beta", "20") -> Put("alpha", "30") -> Delete("beta") -> Put("gamma", "40")` kèm `9` byte rác ở đuôi.
2. **Bài tập 2 (Trung bình — Đo lường Hiệu quả Chặn Đọc Đĩa của Bộ lọc Bloom theo `bits_per_key`)**:
   Sử dụng `MiniLsmEngine`, `LsmConfig`, `SyncPolicy` và `unique_temp_dir` của `ch34`, viết hàm `measure_bloom_savings(total_keys: usize, missing_probes: usize, bits_per_key: usize) -> std::io::Result<(u64, u64)>`:
   - Mở `MiniLsmEngine` với `memtable_max_entries` lớn hơn `total_keys` để chủ động xả đúng `1` tệp `SSTable L0` duy nhất, cấu hình `bloom_bits_per_key = bits_per_key`.
   - Chèn `total_keys` khóa dạng `"k_{i:04}"` rồi gọi `flush_memtable()`.
   - Thực hiện `missing_probes` lần `engine.get(&format!("k_{i:04}_miss"))` (đều nằm trong khoảng khóa `[min_key .. max_key]` để thử thách trực tiếp Bộ lọc Bloom), dọn sạch thư mục tạm và trả về `(metrics.bloom_skips, metrics.sst_disk_reads)`. Viết `#[test]` kiểm chứng khi `total_keys = 200`, `missing_probes = 100`, `bits_per_key = 12` thì số lượt đọc đĩa thừa `sst_disk_reads <= 3`.
3. **Bài tập 3 (Nâng cao — Nén gộp K-Way Merge & Kiểm chứng Bất biến Toàn vẹn Đa tầng)**:
   Sử dụng `MiniLsmEngine`, `LsmConfig`, `BatchOp`, `CompactionReport` và `unique_temp_dir` của `ch34`, viết hàm `compact_and_verify_invariants(dir: &std::path::Path) -> std::io::Result<CompactionReport>`:
   - Khởi tạo `MiniLsmEngine` với `l1_max_entries_per_table = 2` và `memtable_max_entries = 100`.
   - Ghi lô 1 gồm `6` khóa `"item:00"` .. `"item:05"` bằng `write_batch`, xả xuống `L0` rồi nén xuống `L1`.
   - Ghi lô 2 cập nhật `"item:00"`, `"item:05"`, xóa `"item:01"`, `"item:03"`, `"item:04"` bằng `BatchOp::Delete`, rồi xả xuống `L0`.
   - Xác minh ngay trước khi nén rằng cả `3` khóa đã xóa đều trả `Ok(None)` (không tái sinh từ `L1`).
   - Gọi `compact_all()`, chạy `verify_all_sstables()`, kiểm chứng mọi tệp `L1` không chồng lấn khóa (`l1[i].max_key() < l1[i + 1].min_key()`), đóng rồi mở lại động cơ để xác nhận dữ liệu bền vững hoàn toàn và trả về `CompactionReport`.

---

### Gợi ý & Lời giải

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Hãy bao bọc thao tác tạo `WalLog` đầu tiên trong một khối `{ ... }` để `WalLog` được đóng handle trước khi mở tệp `wal.log` thô bằng `OpenOptions::new().write(true)` nhằm nối `torn_tail`. Sau khi mở lại `WalLog::open`, duyệt `for rec in replayed` dùng `match rec.op { WalOp::Put => mt.put(...), WalOp::Delete => mt.delete(...) }`. Cuối cùng trích `mt.get("alpha").and_then(|e| e.value.clone())` và nhớ gọi `fs::remove_dir_all(&dir)` trước khi trả kết quả.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
pub fn replay_wal_with_torn_tail(
    records: &[WalRecord],
    torn_tail: &[u8],
) -> std::io::Result<(usize, u64, Option<String>)> {
    use std::fs::{self, OpenOptions};
    use std::io::{Seek, SeekFrom, Write};

    let dir = unique_temp_dir("sol_ex1");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir)?;
    let wal_path = dir.join("wal.log");

    {
        let (mut wal, _, _) = WalLog::open(&wal_path, SyncPolicy::SyncDataOnWrite)?;
        wal.append_batch(records)?;
    }

    if !torn_tail.is_empty() {
        let mut raw = OpenOptions::new().write(true).open(&wal_path)?;
        raw.seek(SeekFrom::End(0))?;
        raw.write_all(torn_tail)?;
        raw.sync_all()?;
    }

    let (_, replayed, report) = WalLog::open(&wal_path, SyncPolicy::SyncDataOnWrite)?;
    let mut mem = MemTable::new();
    for rec in replayed {
        match rec.op {
            WalOp::Put => mem.put(rec.seq, &rec.key, &rec.value),
            WalOp::Delete => mem.delete(rec.seq, &rec.key),
        }
    }
    let alpha = mem.get("alpha").and_then(|e| e.value.clone());
    let _ = fs::remove_dir_all(&dir);
    Ok((report.replayed_records, report.truncated_tail_bytes, alpha))
}

#[test]
fn exercise1_wal_replay_handles_torn_tail() -> std::io::Result<()> {
    let batch = vec![
        WalRecord::put(1, "alpha", "10"),
        WalRecord::put(2, "beta", "20"),
        WalRecord::put(3, "alpha", "30"),
        WalRecord::delete(4, "beta"),
        WalRecord::put(5, "gamma", "40"),
    ];
    let (replayed, truncated, alpha) =
        replay_wal_with_torn_tail(&batch, &[0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09])?;
    assert_eq!(replayed, 5);
    assert_eq!(truncated, 9);
    assert_eq!(alpha.as_deref(), Some("30"));
    Ok(())
}
```
</details>

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Đặt `cfg.memtable_max_entries = total_keys + 16` và `cfg.memtable_max_bytes = 1024 * 1024` để không bị xả sớm ngoài ý muốn; sau khi chèn xong `0..total_keys`, gọi `engine.flush_memtable()?`. Khi tra cứu `0..missing_probes`, dùng chỉ số `i` nhỏ hơn `total_keys - 1` (ví dụ `i % (total_keys - 1)`) để khóa `"k_{i:04}_miss"` luôn nằm gọn giữa `"k_0000"` và `"k_{last}"`, bảo đảm mọi phép thử đều đi qua `BloomFilter` thay vì bị tầng `range_skips` chặn trước.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
pub fn measure_bloom_savings(
    total_keys: usize,
    missing_probes: usize,
    bits_per_key: usize,
) -> std::io::Result<(u64, u64)> {
    let dir = unique_temp_dir("sol_ex2");
    let _ = std::fs::remove_dir_all(&dir);
    let cfg = LsmConfig {
        memtable_max_entries: total_keys + 16,
        memtable_max_bytes: 1024 * 1024,
        l0_compaction_trigger: 10,
        l1_max_entries_per_table: 256,
        sparse_index_interval: 8,
        bloom_bits_per_key: bits_per_key,
        sync_policy: SyncPolicy::Buffered,
    };

    let mut engine = MiniLsmEngine::open(&dir, cfg)?;
    for i in 0..total_keys {
        engine.put(&format!("k_{i:04}"), "val")?;
    }
    engine.flush_memtable()?;

    let span = total_keys.saturating_sub(1).max(1);
    for i in 0..missing_probes {
        let probe = format!("k_{:04}_miss_{i}", i % span);
        assert_eq!(engine.get(&probe)?, None);
    }
    let m = engine.metrics();
    drop(engine);
    let _ = std::fs::remove_dir_all(&dir);
    Ok((m.bloom_skips, m.sst_disk_reads))
}

#[test]
fn exercise2_bloom_filter_cuts_unnecessary_disk_reads() -> std::io::Result<()> {
    let (skips_12, reads_12) = measure_bloom_savings(200, 100, 12)?;
    assert!(skips_12 >= 97, "Bloom 12 bpk phải chặn >= 97/100 lượt đọc: skips={skips_12}");
    assert!(reads_12 <= 3, "Số lượt đọc đĩa thừa quá cao: reads={reads_12}");
    Ok(())
}
```
</details>

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Thực hiện ghi lô 1 bằng `write_batch`, gọi `flush_memtable()?` rồi `compact_all()?` để đẩy toàn bộ `6` khóa xuống tầng `L1`. Ghi tiếp lô 2 bằng `write_batch` và gọi `flush_memtable()?` để các bản cập nhật và bia mộ nằm ở `L0`. Trước khi nén gộp lần hai, gọi `engine.get("item:01")?`, `"item:03"`, `"item:04"` để xác nhận kết quả là `None`. Sau khi `compact_all()` xong, kiểm tra cặp liên tiếp `l1.windows(2)` thỏa `w[0].max_key() < w[1].min_key()`, gọi `drop(engine)` rồi `MiniLsmEngine::open(&dir, cfg)` đọc kiểm chứng lại lần cuối.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
pub fn compact_and_verify_invariants(dir: &std::path::Path) -> std::io::Result<CompactionReport> {
    let cfg = LsmConfig {
        memtable_max_entries: 100,
        memtable_max_bytes: 1024 * 1024,
        l0_compaction_trigger: 10,
        l1_max_entries_per_table: 2,
        sparse_index_interval: 2,
        bloom_bits_per_key: 10,
        sync_policy: SyncPolicy::SyncDataOnWrite,
    };

    {
        let mut engine = MiniLsmEngine::open(dir, cfg.clone())?;
        engine.write_batch(&[
            BatchOp::Put("item:00", "v0"),
            BatchOp::Put("item:01", "v1"),
            BatchOp::Put("item:02", "v2"),
            BatchOp::Put("item:03", "v3"),
            BatchOp::Put("item:04", "v4"),
            BatchOp::Put("item:05", "v5"),
        ])?;
        engine.flush_memtable()?;
        engine.compact_all()?;

        engine.write_batch(&[
            BatchOp::Put("item:00", "v0_new"),
            BatchOp::Put("item:05", "v5_new"),
            BatchOp::Delete("item:01"),
            BatchOp::Delete("item:03"),
            BatchOp::Delete("item:04"),
        ])?;
        engine.flush_memtable()?;

        // Trước khi nén: bia mộ ở L0 phải chặn dữ liệu cũ ở L1
        assert_eq!(engine.get("item:01")?, None);
        assert_eq!(engine.get("item:03")?, None);
        assert_eq!(engine.get("item:04")?, None);

        let report = engine.compact_all()?;
        engine.verify_all_sstables()?;
        for w in engine.l1_tables().windows(2) {
            assert!(w[0].max_key() < w[1].min_key());
        }
        drop(engine);

        let mut reopened = MiniLsmEngine::open(dir, cfg)?;
        assert_eq!(reopened.get("item:00")?, Some("v0_new".to_string()));
        assert_eq!(reopened.get("item:02")?, Some("v2".to_string()));
        assert_eq!(reopened.get("item:05")?, Some("v5_new".to_string()));
        assert_eq!(reopened.get("item:01")?, None);
        Ok(report)
    }
}

#[test]
fn exercise3_kway_compaction_invariants_hold_after_reopen() -> std::io::Result<()> {
    let dir = unique_temp_dir("sol_ex3");
    let _ = std::fs::remove_dir_all(&dir);
    let report = compact_and_verify_invariants(&dir)?;
    assert_eq!(report.tombstones_dropped, 3);
    assert_eq!(report.overwritten_versions_dropped, 5);
    assert_eq!(report.output_entries, 3);
    assert_eq!(report.output_tables, 2); // 3 khóa chia theo l1_max_entries_per_table = 2
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Andy Pavlo — *CMU 15-445/645: Database Systems* (Carnegie Mellon University): Slotted-Page, Buffer Pool, B+ Tree, WAL & MVCC.
2. Martin Kleppmann — *Designing Data-Intensive Applications (DDIA)* (O'Reilly, 2017): Ch. 3 (Storage & Retrieval) & Ch. 7 (Transactions & MVCC).
3. Patrick O'Neil et al. — *The Log-Structured Merge-Tree (LSM-Tree)* (Acta Informatica, 1996) & Justin Sheehy, David Smith — *Bitcask: A Log-Structured Hash Table* (Basho, 2010).
