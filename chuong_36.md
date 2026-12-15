# Chương 36: Dự án lớn: Xây dựng động cơ lưu trữ Mini-Bitcask Key-Value bền vững (Capstone Project: Building a Persistent Mini-Bitcask Key-Value Engine)

## Giới thiệu & Mục tiêu học tập

Chào mừng bạn bước vào dự án tổng hợp cuối cùng của **Chủ đề 6: Thiết kế & Kiến trúc Cơ sở Dữ liệu**! Qua năm chương nền tảng từ [Chương 31](./chuong_31.md) đến [Chương 35](./chuong_35.md), chúng ta đã giải phẫu từng bộ phận rời rạc đứng sau các hệ quản trị dữ liệu hiện đại: cơ chế vào ra nhị phân Little-Endian và đường ống đồng bộ đĩa ở [Chương 31](./chuong_31.md), trang phân khe Slotted-Page cùng bộ nhớ đệm Buffer Pool ở [Chương 32](./chuong_32.md), cây chỉ mục nhiều nhánh B+ Tree tại [Chương 33](./chuong_33.md), nhật ký ghi trước WAL kết hợp cây sáp nhập LSM-Tree tại [Chương 34](./chuong_34.md), và giao dịch đa phiên bản MVCC ở [Chương 35](./chuong_35.md). Giờ là lúc ghép toàn bộ tư duy phần cứng, thuật toán bảng băm ở [Chương 30](./chuong_30.md), mô hình sở hữu và mượn ở [Chương 06](./chuong_06.md)–[Chương 07](./chuong_07.md) cùng xử lý lỗi tường minh ở [Chương 11](./chuong_11.md) thành một động cơ lưu trữ Key-Value bền vững chạy được thực sự: **Mini-Bitcask**.

Trước khi viết dòng mã đầu tiên, hãy nhìn vào hai sự cố vận hành kinh điển trong thực tế khi kỹ sư triển khai kho lưu trữ nhật ký nối đuôi nhưng bỏ sót các bất biến hệ thống. Sự cố thứ nhất xảy ra tại một dịch vụ lưu phiên đăng nhập và siêu dữ liệu cấu hình chuyển từ B+ Tree sang kho nhật ký nối đuôi để tránh ghi ngẫu nhiên: trong tuần đầu, tốc độ ghi tăng gấp mười lần đúng như kỳ vọng, nhưng sau ba tháng chạy liên tục với tần suất cập nhật đè và xóa cao, tệp dữ liệu phình lên tới `40 GB` dù dữ liệu sống chỉ còn `1,2 GB`. Khi máy chủ khởi động lại sau bảo trì, dịch vụ không có cơ chế nén gộp (**Compaction**) và cũng không có tệp gợi ý (**Hint File**), buộc tiến trình phải đọc tuần tự toàn bộ `40 GB` giá trị cũ trên đĩa chỉ để dựng lại bảng chỉ mục RAM — kéo dài thời gian khởi động lên gần hai mươi phút và gây sập dây chuyền do quá tải truy vấn chờ.

Sự cố thứ hai thậm chí còn âm thầm và tàn khốc hơn: một kho lưu trữ nhật ký tự viết gọi `file.write_all(&buf)` rồi gọi `file.flush()` và lập tức trả phản hồi thành công về cho ứng dụng, trong khi quên mất rằng `File::flush()` trên đối tượng `File` trần không hề đẩy dữ liệu ra khỏi **Page Cache** của nhân hệ điều hành. Khi nguồn điện bị ngắt giữa chừng lúc đang ghi một bản ghi mới, hệ thống gặp đồng thời hai thảm họa lúc bật máy lại: hàng loạt giao dịch gần nhất bốc hơi, còn bản ghi cuối cùng bị ghi rách (**torn write**) để lại một trường độ dài bị hỏng thành giá trị hàng gigabyte. Do bộ giải mã không đặt ngưỡng chặn kích thước và không kiểm tra tổng **CRC32**, tiến trình mới khởi động đã lập tức gọi `vec![0u8; huge_len]` gây tràn bộ nhớ (**OOM panic**), hoặc tệ hơn nữa là nén đè tệp tạm chưa `sync_all()` làm mất sạch cả cơ sở dữ liệu.

Kiến trúc **Bitcask** — do hãng Basho Technologies thiết kế làm động cơ lưu trữ mặc định cho cơ sở dữ liệu phân tán **Riak** — giải quyết bài toán trên bằng một triết lý tối giản đáng kinh ngạc: kết hợp **bảng băm chỉ mục nằm trọn trong RAM (`KeyDir`)** với **tệp nhật ký chỉ nối đuôi trên đĩa cứng (`Append-only Log`)**. Trong dự án lớn này, chúng ta sẽ xây dựng `MiniBitcask` từ con số không bằng Pure-Std Rust 2024 (`#![forbid(unsafe_code)]`), có đầy đủ bảo vệ CRC32 IEEE 802.3, chống cấp phát OOM, ghi nhóm Group Sync, phục hồi cắt đuôi rách, nén gộp nguyên tử và tệp gợi ý khởi động nhanh (tra cứu thuật ngữ nhất quán tại [Bảng thuật ngữ](./GLOSSARY.md)).

Mục tiêu học tập của chương này:
- Thiết kế kiến trúc lai kết hợp chỉ mục `KeyDir` trên RAM và tệp nhật ký nối đuôi trên đĩa.
- Đóng gói bản ghi nhị phân Little-Endian với tổng kiểm tra CRC32 và giới hạn chặn cấp phát OOM.
- Bảo đảm độ bền ghi đơn và ghi nhóm qua `BufWriter`, `flush`, `sync_data` và `sync_all`.
- Khôi phục chỉ mục sau sự cố bằng cắt đuôi ghi rách và nạp nhanh từ tệp gợi ý `.hint`.
- Thực thi nén gộp nguyên tử chống mất dữ liệu khi mất điện và kiểm chứng bằng `24` bài test.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Để nắm trọn toàn bộ vòng đời của `MiniBitcask` từ lúc ghi, đọc, xóa, mất điện, cho tới lúc nén gộp và khởi động lại trong một bức tranh duy nhất, hãy hình dung cách một hiệu thuốc bắc lâu năm quản lý kho đơn thuốc bằng bốn vật dụng: **cuốn sổ cái đóng gáy chỉ ghi nối tiếp**, **tấm bảng mục lục kẹp ngoài bìa**, **con dấu niêm phong CRC trên từng dòng**, và **tờ tóm tắt mỏng dùng cho ca sáng hôm sau**.

```text
┌──────────────────────────────────────────────────────────────────────────────────────────┐
│       HÌNH TƯỢNG ĐỜI SỐNG: HIỆU THUỐC BẮC & KIẾN TRÚC MINI-BITCASK HOÀN CHỈNH            │
├──────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                          │
│ [1] TẤM BẢNG MỤC LỤC NGOÀI BÌA (RAM: `KeyDir` HashMap) — Tra cứu O(1)                    │
│ ┌────────────────────────────────────────────────────────────────────────────────────┐   │
│ │ Mã khách   │ Đầu dòng (rec)  │ Chỗ bốc thuốc    │ Dài đơn (val_sz) │ Giờ ghi (ts)  │   │
│ ├────────────┼─────────────────┼──────────────────┼──────────────────┼───────────────┤   │
│ │ "user:101" │ Byte #148       │ Byte #177        │ 31 byte          │ 08:15:02.110  │   │
│ │ "user:103" │ Byte #62        │ Byte #91         │ 18 byte          │ 08:10:44.002  │   │
│ │ ("user:102" đã bị gạch tên khỏi bảng vì có phiếu Hủy/Tombstone ở Byte #208!)       │   │
│ └────────────┴─────────────────┴──────────────────┴──────────────────┴───────────────┘   │
│       │                                                                                  │
│       │  Khách hỏi đơn "user:101": liếc bảng bìa mất 1 tích tắc -> nhảy thẳng Byte #148  │
│       ▼                                                                                  │
│ [2] CUỐN SỔ CÁI CHỈ GHI NỐI ĐUÔI (ĐĨA: `data.db` Append-Only Log)                        │
│ ┌─────────────────────────────────────────────────────────────────────────────────────┐  │
│ │ Byte 0..62    : [Dấu CRC][ts][PUT][user:101 -> "Bản cũ"]   (BỊ GHI ĐÈ — RÁC)        │  │
│ │ Byte 62..109  : [Dấu CRC][ts][PUT][user:103 -> "Charlie"]  ◄── Còn sống             │  │
│ │ Byte 109..148 : [Dấu CRC][ts][PUT][user:102 -> "Bob"]      (BỊ XÓA — RÁC)           │  │
│ │ Byte 148..208 : [Dấu CRC][ts][PUT][user:101 -> "Bản v2"]   ◄── ĐỌC TẠI ĐÂY (1 Seek) │  │
│ │ Byte 208..237 : [Dấu CRC][ts][DEL][user:102 -> ""]         (Bia mộ Tombstone)       │  │
│ │ Byte 237..244 : [7 byte mực nhòe do cúp điện giữa nét bút] ◄── CẮT BỎ KHI MỞ SỔ     │  │
│ └─────────────────────────────────────────────────────────────────────────────────────┘  │
│       │                                                                                  │
│       │  Cuối tháng chạy Compaction: chép 2 dòng sống sang sổ mới + khóa két (sync)      │
│       ▼                                                                                  │
│ [3] SỔ MỚI TINH + TỜ MỤC LỤC MỎNG (`data.db` mới + `data.db.hint`)                       │
│   - `data.db` mới chỉ còn đúng dòng `user:101` và `user:103` (sạch 100% rác).            │
│   - `data.db.hint` chỉ chép: [CRC | ts | rec_offset | tên khóa] — KHÔNG chép đơn thuốc!  │
│   - Sáng hôm sau mở cửa: chỉ cần đọc tờ `.hint` mỏng dính là dựng xong bảng bìa RAM!     │
└──────────────────────────────────────────────────────────────────────────────────────────┘
```

Bốn quy tắc vận hành của tiệm thuốc bắc trên ánh xạ một đối một với mọi phương thức trong crate `ch36`:

1. **Không bao giờ dùng tẩy sửa trang sổ cũ (`set` chỉ nối đuôi)**: Khi khách `"user:101"` đổi đơn thuốc mới dài hơn đơn cũ, bác dược sĩ không thể tẩy dòng cũ tại byte `0` vì phần dư sẽ đè lên dòng kế bên của `"user:103"`. Thay vào đó, bác viết một dòng mới toanh ở cuối cuốn sổ tại byte `148`, đóng dấu niêm phong **CRC32**, chờ mực khô hằn xuống giấy (`sync_data()`), rồi mới lấy bút chì sửa dòng `"user:101"` trên tấm bảng mục lục kẹp ngoài bìa (`KeyDir`) sang tọa độ `148`. Thao tác ghi luôn biến thành đường chạy thẳng cuối trang nên không bao giờ làm xáo trộn các trang cũ.
2. **Xóa bằng phiếu hủy dòng (`delete` ghi Tombstone)**: Nếu bác chỉ gạch tên `"user:102"` trên tấm bảng bìa RAM mà không ghi gì vào sổ cái, sáng hôm sau khi dựng lại bảng bìa từ sổ cái, tên `"user:102"` từ dòng cũ ở byte `109` sẽ sống dậy như thây ma! Vì vậy, thao tác xóa bắt buộc phải ghi thêm một bản ghi **Bia mộ (`FLAG_TOMBSTONE`)** vào cuối sổ ở byte `208` và ép xuống đĩa trước khi xóa khóa khỏi `KeyDir`.
3. **Đọc đúng một lần lật trang kèm kiểm tra con dấu (`get` = 1 Disk Seek + CRC32)**: Khi khách quay lại lấy thuốc, bác dược sĩ liếc tấm bảng bìa (`HashMap::get`) biết ngay tọa độ đầu dòng `148` và tổng độ dài `60` byte, lật phắt một lần duy nhất tới đúng trang đó, đọc trọn cả dòng, soi lại con dấu CRC32 xem mực có bị ẩm mốc đổi nét không, rồi giao giá trị cho khách.
4. **Dọn sổ cuối tháng và kẹp tờ mục lục rời (`compact` + `.hint`)**: Khi cuốn sổ phình to vì quá nhiều dòng cũ và bia mộ, bác dược sĩ mua một cuốn sổ mới (`compact.tmp`), chỉ chép lại các đơn còn hiệu lực theo thứ tự bảng chữ cái A–Z, viết kèm một tờ giấy tóm tắt chỉ ghi tên khách và số trang (`hint.tmp`), khóa két bảo đảm cả hai đã an toàn trên đĩa (`sync_all`), rồi mới thay cuốn sổ cũ bằng cuốn sổ mới (`fs::rename` + `sync_parent_dir`). Nhờ tờ `.hint` mỏng nhẹ đó, sáng hôm sau mở tiệm bác không cần lật qua hàng nghìn trang chi tiết giá trị nữa — miễn là tổng số trang và dấu niêm phong đầu sổ khớp khít với tờ `.hint`!

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Bản chất Kiến trúc Bitcask, Định luật Phần cứng & Giới hạn Dung lượng RAM

Để trả lời câu hỏi *"Vì sao tồn tại một động cơ lưu trữ nằm ngoài cả hai thái cực B+ Tree lẫn LSM-Tree?"*, ta cần đặt ba kiến trúc lên cùng một hệ quy chiếu gồm chi phí ghi đĩa, số lần chạm đĩa khi đọc điểm, khả năng quét dải khóa và giới hạn bộ nhớ RAM.

1. **Đối chiếu với B+ Tree ([Chương 33](./chuong_33.md))**: Một B+ Tree `4` tầng cho phép lưu hàng chục triệu khóa mà không đòi hỏi toàn bộ khóa phải nằm trong RAM, nhưng mỗi lần cập nhật một khóa ngẫu nhiên đòi hỏi tìm tới nút lá, sửa đổi trang `4 KB`, ghi bản ghi vào WAL rồi sớm muộn cũng phải xả trang bẩn ngẫu nhiên xuống đĩa. Như ta đã phân tích định luật vật lý ổ đĩa ở [Chương 31](./chuong_31.md), trên HDD thao tác ghi ngẫu nhiên tốn `5`–`12` ms chờ đầu từ và xoay đĩa; còn trên NVMe SSD, việc sửa rải rác kích hoạt thu gom rác ở tầng **FTL** làm tăng hệ số khuếch đại ghi (**WAF**) và mài mòn chip NAND. Bitcask triệt tiêu hoàn toàn ghi ngẫu nhiên: `100%` thao tác `set` và `delete` là ghi nối đuôi tuần tự với WAF xấp xỉ `1`.
2. **Đối chiếu với LSM-Tree ([Chương 34](./chuong_34.md))**: LSM-Tree cũng đạt tốc độ ghi tuần tự rất cao qua WAL + MemTable + SSTable bất biến, đồng thời hỗ trợ truy vấn dải khóa (`range scan`) hiệu quả mà không cần giữ toàn bộ khóa trong RAM. Tuy nhiên, cái giá của LSM-Tree là **khuếch đại đọc (*Read Amplification*)**: khi đọc một khóa lạnh chưa nằm trong bộ đệm, ngay cả khi có **Bloom Filter**, hệ thống vẫn có thể phải tra cứu nhiều tệp SSTable qua nhiều tầng (`L0`, `L1`, `L2`...) và tìm nhị phân trong chỉ mục thưa của từng tệp. Bitcask loại bỏ hoàn toàn các tầng SSTable trung gian: nếu bỏ qua tầng đệm OS, mọi thao tác `get(key)` chỉ tốn **tối đa đúng `1` lần định vị đĩa (`1` Disk Seek)** vì tọa độ chính xác đã nằm sẵn trong `KeyDir` trên RAM.
3. **Đánh đổi cốt lõi của Bitcask — Bức tường RAM của `KeyDir`**: Cái giá phải trả cho hiệu năng `O(1)` đọc/ghi tuyệt đối này gồm hai ràng buộc không thể né tránh. Thứ nhất, mọi thao tác quét dải (`scan_prefix`) phải sắp xếp các khóa trên RAM thay vì đọc liên tiếp theo thứ tự khóa từ đĩa như SSTable hoặc nút lá B+ Tree. Thứ hai, và quan trọng hơn cả: **toàn bộ tập khóa đang sống phải nằm vừa trong RAM vật lý!**

Hãy thực hiện phép tính ngân sách bộ nhớ RAM thực tế cho cấu trúc `KeyDir = HashMap<String, KeyDirEntry>` trên kiến trúc Rust `64-bit`. Trong `code/ch36/src/main.rs`, ta đã đo được kích thước chính xác lúc biên dịch:
- Mỗi khóa `String` chiếm `24` byte ngay bên trong bảng băm (gồm con trỏ, độ dài và sức chứa) cộng thêm `K` byte vùng nhớ trên Heap chứa nội dung chuỗi UTF-8 (cộng chi phí tiêu đề cấp phát `malloc` khoảng `8`–`16` byte tùy kích thước).
- Mỗi giá trị `KeyDirEntry` gồm bốn trường (`record_offset: u64`, `file_offset: u64`, `value_size: usize`, `timestamp: u64`) chiếm đúng `32` byte liền kề không có byte đệm lãng phí.
- Bản thân `std::collections::HashMap` (dựa trên thiết kế **SwissTable / hashbrown**) cấp phát thêm `1` byte điều khiển cho mỗi ô và luôn giữ hệ số tải tối đa khoảng `87,5%` (tức dư ra khoảng `1/7` số ô trống để tra cứu mở không bị va chạm kéo dài).

Với một khóa dài trung bình `16` byte, mỗi mục trong `KeyDir` tiêu tốn khoảng $24 + 16 + 8 + 32 = 80$ byte dữ liệu cộng khoảng `12` byte dự phòng ô trống bảng băm, tổng cộng vào khoảng **`92` byte/khóa**. Do đó:
- Với **`10` triệu khóa**: `KeyDir` tốn khoảng `920 MB` RAM — hoàn toàn thoải mái trên một máy chủ thông thường `8`–`16 GB` RAM, trong khi tệp dữ liệu trên đĩa có thể lớn tới hàng trăm gigabyte hoặc vài terabyte (nếu mỗi giá trị nặng vài chục kilobyte).
- Với **`1` tỷ khóa**: `KeyDir` cần tới gần **`92 GB` RAM** chỉ riêng cho mục lục chưa kể dữ liệu hay bộ đệm OS Page Cache! Khi bài toán vượt quá ngưỡng RAM chứa tập khóa, kỹ sư bắt buộc phải từ bỏ Bitcask thuần túy để chuyển sang **LSM-Tree** (nếu ưu tiên thông lượng ghi) hoặc **B+ Tree** (nếu ưu tiên đọc ngẫu nhiên có trật tự và ổn định độ trễ p99).

### 2. Định dạng Bản ghi Nhị phân 21-Byte, CRC32 IEEE & Chặn Bơm Cấp phát OOM

Mỗi bản ghi được nối vào tệp dữ liệu của `MiniBitcask` tuân theo một giao ước nhị phân chặt chẽ bằng thứ tự byte **Little-Endian**, bắt đầu ngay từ offset `0` của tệp:

```text
BỐ CỤC NHỊ PHÂN BẢN GHI TRÊN ĐĨA (`data.db` — Tiêu đề 21 Byte + Dữ liệu biến thiên)
Offset tương đối:
 0         4             12       13         17         21                 21+K              21+K+V
┌─────────┬─────────────┬────────┬──────────┬──────────┬──────────────────┬───────────────────────┐
│ crc32   │ timestamp   │ flags  │ key_len  │ val_len  │ key (UTF-8)      │ value (UTF-8 / rỗng)  │
│ u32 LE  │ u64 LE      │ u8     │ u32 LE   │ u32 LE   │ [u8; key_len]    │ [u8; val_len]         │
│ (4 B)   │ (8 B)       │ (1 B)  │ (4 B)    │ (4 B)    │ K <= 64 KiB      │ V <= 16 MiB           │
└─────────┴─────────────┴────────┴──────────┴──────────┴──────────────────┴───────────────────────┘
          └────────────────────── VÙNG ĐƯỢC PHỦ BỞI TỔNG KIỂM TRA CRC32 ─────────────────────────┘
  * flags = 0x00 (FLAG_PUT): Bản ghi thêm/cập nhật hợp lệ (lưu vào KeyDir).
  * flags = 0x01 (FLAG_TOMBSTONE): Bản ghi xóa mềm (val_len = 0, xóa khóa khỏi KeyDir).
  * Mọi giá trị flags >= 0x02 đều bị từ chối ngay với `ErrorKind::InvalidData`.

BỐ CỤC TỆP GỢI Ý KHỞI ĐỘNG NHANH (`data.db.hint` — Tiêu đề tệp 20B + Các mục 28B + K)
[TIÊU ĐỀ TỆP HINT: 20 BYTE CỐ ĐỊNH]
┌───────────────┬──────────────┬───────────────┬──────────────────────┬────────────────────┐
│ Magic: "LRH6" │ Version: u16 │ Reserved: u16 │ data_file_len: u64   │ prefix_crc: u32    │
│ 4 B           │ 2 B (1)      │ 2 B (0)       │ 8 B (độ dài data.db) │ 4 B (CRC 4KB đầu)  │
└───────────────┴──────────────┴───────────────┴──────────────────────┴────────────────────┘
[MỖI MỤC HINT CHO MỘT KHÓA SỐNG: 28 + K BYTE — KHÔNG CHỨA VALUE!]
┌─────────┬─────────────┬───────────────┬──────────┬──────────┬───────────────────────────┐
│ crc32   │ timestamp   │ record_offset │ key_len  │ val_len  │ key (UTF-8)               │
│ u32 LE  │ u64 LE      │ u64 LE        │ u32 LE   │ u32 LE   │ [u8; key_len]             │
└─────────┴─────────────┴───────────────┴──────────┴──────────┴───────────────────────────┘
```

Sơ đồ bố cục trên tích hợp bốn quyết định kỹ nghệ có chủ đích nhằm bảo vệ động cơ khỏi các lỗi kinh điển ở tầng lưu trữ:

1. **Tổng kiểm tra IEEE 802.3 CRC32 phủ toàn bộ phần thân phía sau**: Bốn byte đầu tiên của mọi bản ghi chứa mã CRC32 (`0xEDB88320`) tính nối tiếp trên `17` byte siêu dữ liệu (`timestamp`, `flags`, `key_len`, `val_len`), mảng byte khóa, và mảng byte giá trị. Thay vì dùng vòng lặp dịch bit `8 * N` lần cho mỗi bản ghi như cài đặt thô sơ, crate `ch36` tính sẵn bảng tra `CRC32_TABLE: [u32; 256]` ngay tại thời điểm biên dịch bằng `const fn build_crc32_table()`, giảm chi phí kiểm tra toàn vẹn xuống còn đúng `1` phép tra bảng và `1` phép dịch phải cho mỗi byte. Hơn nữa, vì `KeyDirEntry` lưu giữ cả `record_offset` (tọa độ bắt đầu tiêu đề) lẫn `file_offset` (tọa độ bắt đầu phần giá trị), thao tác `get(key)` chỉ cần nhảy một lần tới `record_offset` rồi đọc liên tục một khối `[21 + K + V]` byte. Trên đĩa SSD hiện đại luôn đọc tối thiểu theo trang `4 KB`, đọc thêm `21 + K` byte nằm ngay sát giá trị tốn **`0` lần seek phụ thêm**, nhưng mang lại bảo đảm kiểm tra CRC32 đầu cuối cho mọi lần đọc!
2. **Chặn bơm cấp phát OOM ngay tại bước giải mã tiêu đề**: Giả sử một lỗi lật bit trên đĩa hoặc một tệp nhị phân không liên quan vô tình có `4` byte tại vị trí `17..21` giải mã thành `v_len = 0x4000_0000` (`1 GiB`). Nếu bộ đọc gọi thẳng `vec![0u8; v_len]` rồi mới đọc dữ liệu và kiểm tra CRC32, tiến trình sẽ xin hệ điều hành cấp `1 GiB` RAM trước khi kịp phát hiện bản ghi bị hỏng! Hàm `decode_record_header` trong `ch36` kiểm tra ngay `flags` phải thuộc `{0x00, 0x01}`, chuyển đổi độ dài an toàn qua `usize::try_from`, và chặn cứng `k_len <= MAX_KEY_BYTES` (`64 KiB`) cùng `v_len <= MAX_VALUE_BYTES` (`16 MiB`) **trước** mọi lệnh cấp phát `Vec` trên Heap. Tương tự ở chiều ghi, `encode_record` gọi `validate_kv_sizes` và `u32::try_from` để từ chối dữ liệu quá khổ với `ErrorKind::InvalidInput` chứ tuyệt đối không dùng phép ép `as u32` có nguy cơ cắt cụt độ dài.
3. **Xác thực UTF-8 chặt chẽ thay cho `from_utf8_lossy`**: Trong bản phác thảo sơ khai, việc giải mã khóa bằng `String::from_utf8_lossy` có vẻ tiện lợi vì không trả lỗi, nhưng thực chất đó là một cái bẫy nguy hiểm: nếu byte của một khóa bị hỏng trên đĩa, `from_utf8_lossy` âm thầm thay thế byte lỗi bằng ký tự thay thế `\u{FFFD}` và biến thành một khóa khác hoàn toàn! `MiniBitcask` sử dụng `String::from_utf8` nghiêm ngặt cả khi quét tệp dữ liệu lẫn khi đọc giá trị, ép mọi sai lệch ký tự phải lộ diện ngay qua `ErrorKind::InvalidData`.
4. **Phân biệt giá trị rỗng `""` với khóa chưa tồn tại hoặc đã xóa**: Một bản ghi hợp lệ với `flags = FLAG_PUT` và `val_len = 0` biểu diễn cặp `(key, "")` tồn tại thực sự trong cơ sở dữ liệu (`get` trả về `Ok(Some(String::new()))`). Ngược lại, một bản ghi xóa mềm luôn mang `flags = FLAG_TOMBSTONE` (cũng có `val_len = 0`), làm `rebuild_keydir` gỡ khóa khỏi `KeyDir` để `get` trả về `Ok(None)`. Phân tách cờ `flags` ra khỏi độ dài `val_len` giúp giá trị rỗng không bị nhầm với thao tác xóa.

### 3. Dấu vết Bộ nhớ, Quyền `[R W O]` & Giải phẫu Lỗi Mượn kép (`E0502` / `E0499`)

Khi viết một động cơ lưu trữ như `MiniBitcask` bằng Rust, một trong những va chạm đầu tiên với **Borrow Checker** (đã học ở [Chương 07](./chuong_07.md)) không đến từ lỗi logic nghiệp vụ, mà từ việc truy cập đồng thời vào hai trường khác nhau của cùng một `struct` thông qua các phương thức `&mut self`. Hãy quan sát mô hình phân bố vùng nhớ và quyền `[R W O]` (*Read — Write — Own*) theo phong cách Aquascope khi hàm `get` và hàm `rebuild_keydir` vận hành:

```text
TRẠNG THÁI BỘ NHỚ & QUYỀN [R W O] TRONG `MiniBitcask::get(&mut self, key: &str)`

[A] KHI GIỮ THAM CHIẾU `&KeyDirEntry` TỪ `self.keydir` (BỊ CHẶN BỞI E0502!)
    Stack (`get`)                         Heap (`self.keydir`)
    ┌─────────────────────────────┐       ┌──────────────────────────────────┐
    │ self: &mut MiniBitcask [RW-]│       │ "user:101" -> KeyDirEntry(32B)   │
    │ ref_e: &KeyDirEntry [R--] ──┼──────►│  rec_off=148, file_off=177, ...  │
    └─────────────────────────────┘       └──────────────────────────────────┘
    Sau đó gọi: `self.read_verified_value(key, *ref_e)`
                 ^^^^ Phương thức `&mut self` đòi quyền W trên TOÀN BỘ `*self`
                      (bao gồm cả `self.keydir` đang bị `ref_e` giữ quyền R!) -> E0502!

[B] KHI SAO CHÉP GIÁ TRỊ NHỎ `KeyDirEntry: Copy` RA STACK (HỢP LỆ 100%!)
    Stack (`get`)                         Heap (`self.keydir`)
    ┌─────────────────────────────┐       ┌──────────────────────────────────┐
    │ entry: KeyDirEntry [R-O]    │       │ "user:101" -> KeyDirEntry(32B)   │
    │  (32B copy độc lập từ RAM!) │       └──────────────────────────────────┘
    │  -> Mượn vào `self.keydir`  │        (KHÔNG còn tham chiếu nào giữ!)
    │     ĐÃ CHẤM DỨT NGAY!       │
    └─────────────────────────────┘
    Gọi `self.read_verified_value(key, entry)` -> `*self` rảnh toàn quyền [RW-]!

[C] CẤU TRÚC ĐA TẦNG CỦA `MiniBitcask` TRÊN STACK, HEAP VÀ KERNEL OS
    STACK (`MiniBitcask`):                 KERNEL OS (Open File Description):
    ├── file: Option<File> (4B, niche!) ──► File Descriptor #fd (con trỏ cursor)
    ├── keydir: HashMap    (48B) ─────────► Bảng SwissTable + các chuỗi khóa `String`
    ├── file_path: PathBuf (24B) ─────────► Đường dẫn `"db.dat"` trên Heap
    └── current_offset, total_records, live_bytes, last_recovery
```

Quan sát sơ đồ `[A]` và `[B]` cho thấy một điểm tinh tế cực kỳ hay gây nhầm lẫn cho người học Rust trung cấp: vì sao `self.file.seek(...)` đặt ngay trong `get()` thì trình biên dịch cho phép dù đang giữ `&KeyDirEntry`, còn khi tách thao tác đọc tệp thành phương thức phụ trợ `self.read_verified_value(...)` thì trình biên dịch lập tức báo **`E0502`**? Câu trả lời nằm ở **độ mịn phân tích trường của Borrow Checker**:
- Khi bạn viết trực tiếp `self.keydir.get(key)` và `self.file.seek(...)` trong cùng một thân hàm, trình biên dịch nhìn thấy rõ hai đường dẫn trường tách biệt (*disjoint fields*): nhánh đầu chỉ mượn bất biến `self.keydir`, nhánh sau chỉ mượn khả biến `self.file`. Hai trường hoàn toàn không giao nhau nên hợp lệ.
- Nhưng ngay khi bạn gọi một phương thức `self.read_verified_value(...)` có chữ ký nhận `&mut self`, ranh giới trừu tượng của hàm che giấu mất việc bên trong chỉ đụng tới `self.file`. Với hàm gọi, `&mut self` mượn độc quyền **toàn bộ cấu trúc `*self`** (gồm cả `self.keydir`, `self.live_bytes` lẫn `self.file`), nên xung đột lập tức với mọi tham chiếu đang trỏ vào `self.keydir`!

Giải pháp chuẩn mực nhất của Rust 2024 là gắn `#[derive(Clone, Copy)]` cho `KeyDirEntry` (`32` byte thuần số nguyên trên Stack, không sở hữu vùng Heap nào) và gọi `self.keydir.get(key).copied()`. Thao tác sao chép `32` byte diễn ra ngay trong thanh ghi/ngăn xếp, kết thúc tức thì mọi liên kết mượn tới `self.keydir`, giải phóng hoàn toàn `&mut self` cho các phương thức I/O tiếp theo.

Một biến thể anh em của lỗi này thậm chí còn xuất hiện trong chính hàm `rebuild_keydir()` nếu không cẩn thận: giả sử bạn viết một phương thức phụ `fn file_mut(&mut self) -> io::Result<&mut File>` để rút `&mut File` ra từ `self.file: Option<File>`, rồi đưa `&mut File` đó vào `BufReader::new(file)`. Vì `file` mang vòng đời mượn từ `&mut self` (chữ ký `fn file_mut(&mut self)` gắn chặt vòng đời trả về với toàn bộ `self`), suốt thời gian `reader` còn sống trong vòng lặp quét tệp, bạn **không thể** cập nhật `self.keydir` hay `self.live_bytes` — trình biên dịch sẽ chặn ngay bằng **`E0499`** và **`E0503`**! Cách giải quyết tốt nhất là gom toàn bộ trạng thái mới vào biến cục bộ `next_keydir` và `next_live_bytes` trong khi `reader` quét tệp, và chỉ gán đè vào `self.keydir` / `self.live_bytes` **sau khi** khối chứa `reader` kết thúc sạch sẽ không có lỗi. Thiết kế đó vừa làm hài lòng Borrow Checker vừa bảo đảm thuộc tính **nguyên tử khi lỗi (*Exception Safety*)**: nếu tệp hỏng giữa chừng khi quét, trạng thái cũ trong `self` không bị biến dạng nửa vời.

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Giả sử bạn giữ `KeyDirEntry` ở dạng không triển khai `Copy` (chỉ có `#[derive(Clone)]`), và bên trong `MiniBitcask::compact(&mut self)` bạn viết vòng lặp:

```rust,ignore
for (key, entry) in &self.keydir {
    let val = self.read_verified_value(key, entry)?;
    writer.write_all(&val)?;
}
```

1. Trình biên dịch báo mã lỗi nào tại dòng gọi `self.read_verified_value(...)` và vì sao?
2. Nếu thay `self.read_verified_value` bằng cách đọc trực tiếp `self.file.as_mut().unwrap().seek(...)` ngay trong vòng lặp `for (key, entry) in &self.keydir`, đoạn mã có biên dịch được không? Vì sao nên hay không nên làm vậy?

- **Phân tích**:
  1. `rustc` báo lỗi **`E0502`** (`cannot borrow *self as mutable because it is also borrowed as immutable`). Vòng lặp `for (key, entry) in &self.keydir` giữ một mượn bất biến vào trường `self.keydir` xuyên suốt cả thân vòng lặp, trong khi `self.read_verified_value(...)` nhận `&mut self` đòi mượn độc quyền toàn bộ `*self`.
  2. Nếu truy cập trực tiếp `self.file.as_mut()` ngay trong thân vòng lặp, Borrow Checker sẽ chấp nhận vì `self.keydir` và `self.file` là hai trường tách biệt! Tuy nhiên, trong `compact()`, cách rõ ràng và dễ bảo trì hơn vẫn là sao chép danh sách khóa đang sống (`Vec<(String, KeyDirEntry)>` — đồng thời phục vụ bước `.sort_by(...)` để tệp nén có thứ tự khóa tất định!), rồi mới gọi `self.read_verified_value` sạch sẽ không dính mượn chéo.
</details>

### 4. Đường ống Bền vững (`sync_data` vs `sync_all`), Ghi nhóm Group Sync & Xóa mềm Tombstone

Trong mọi hệ thống lưu trữ nối đuôi, thứ tự giữa **ghi đĩa**, **đồng bộ vật lý** và **cập nhật chỉ mục RAM** quyết định toàn bộ tính đúng đắn khi mất điện:

1. **Đường dẫn ghi đơn (`set` và `delete`)**:
   - Đầu tiên, `encode_record` kiểm tra kích thước khóa/giá trị, đóng gói `21` byte tiêu đề Little-Endian cùng khóa/giá trị và tính mã `crc32_ieee`. Chưa có byte nào chạm đĩa ở bước này.
   - Tiếp theo, `append_raw` nhảy tới `self.current_offset`, gọi `file.write_all(record)?`, rồi gọi **`file.sync_data()?`** (`fdatasync`). Như đã khảo sát ở [Chương 31](./chuong_31.md), chỉ riêng `write_all()` mới đẩy byte vào **OS Page Cache** (RAM của nhân OS), còn `File::flush()` trên đối tượng `File` không đệm thực chất không làm gì cả! Chỉ `sync_data()` mới ép bộ điều khiển ổ đĩa ghi cả phần dữ liệu lẫn siêu dữ liệu kích thước tệp tăng thêm xuống NAND Flash hoặc phiến từ.
   - Cuối cùng, **chỉ sau khi** `sync_data()?` trả về `Ok(())`, động cơ mới tăng `self.current_offset`, tăng `self.total_records`, điều chỉnh `self.live_bytes` và chèn mục mới vào `self.keydir`. Nếu `sync_data()?` thất bại vì hết đĩa (`ENOSPC`) hoặc lỗi phần cứng (`EIO`), `KeyDir` trên RAM tuyệt đối không bị ô nhiễm bởi một khóa không hề tồn tại bền vững trên đĩa.
2. **Đường dẫn ghi nhóm (`set_batch` — Group Sync)**:
   - Nếu ứng dụng cần nạp `1.000` khóa cấu hình cùng lúc, việc gọi `set()` `1.000` lần sẽ kích hoạt `1.000` lệnh `sync_data()` liên tiếp — trên ổ SSD tiêu dùng mất tới hàng giây chỉ để chờ bộ điều khiển đĩa xả hàng đợi.
   - Phương thức `set_batch(&mut self, pairs: &[(&str, &str)])` giải quyết nút thắt này qua ba pha chặt chẽ:
     - **Pha 1 (Kiểm chứng nguyên tử trong RAM)**: Duyệt toàn bộ `pairs`, mã hóa sẵn từng bản ghi qua `encode_record`. Nếu cặp thứ `500` có khóa vượt quá `64 KiB`, hàm lập tức trả về `Err(InvalidInput)` và **không ghi một byte nào của `499` cặp đầu xuống tệp**!
     - **Pha 2 (Gom bộ đệm `BufWriter` + 1 lần `sync_data`)**: Bọc `&mut File` trong `BufWriter::with_capacity(8192, file)` để giảm hàng trăm syscall `write()` xuống còn vài bó `8 KB`, rồi **bắt buộc gọi tường minh `writer.flush()?`** (vì `Drop` của `BufWriter` âm thầm nuốt lỗi ghi nếu đĩa đầy!), rút `File` ra qua `writer.into_inner()?` và gọi **`sync_data()?` đúng một lần duy nhất** cho cả lô.
     - **Pha 3 (Cập nhật trạng thái RAM)**: Cập nhật `current_offset`, `total_records`, `keydir` và `live_bytes`. Lưu ý chi tiết xử lý ghi đè ngay trong cùng một lô: nếu `pairs` chứa `[("k1", "a"), ("k2", "b"), ("k1", "a_new")]`, vòng lặp áp dụng tuần tự vào `keydir` sẽ tự động trừ `disk_record_bytes` của `"a"` và cộng phần của `"a_new"`, giữ bất biến `live_bytes + dead_bytes == file_size` chính xác đến từng byte.
3. **Kế toán phân mảnh theo thời gian thực (`EngineStats`) và Xóa mềm (`Tombstone`)**:
   - Khi gọi `delete(key)`: nếu `key` không tồn tại trong `keydir`, hàm trả về `Ok(false)` ngay lập tức với **`0` byte ghi thêm vào nhật ký**. Nếu `key` đang sống, động cơ ghi bản ghi `FLAG_TOMBSTONE` (không chứa giá trị, chỉ tốn `21 + key.len()` byte), ép `sync_data()?`, xóa khỏi `keydir`, trừ kích thước bản ghi cũ khỏi `live_bytes`, và tăng `total_records` thêm `1`. Toàn bộ bản ghi cũ lẫn bản ghi bia mộ giờ đều được tính gộp vào `dead_bytes = current_offset - live_bytes`.
   - Nhờ duy trì sẵn `live_bytes` và `total_records` trong $O(1)$ ở mọi phép biến đổi, phương thức `stats()` tính ngay tỷ lệ phân mảnh `fragmentation_ratio = dead_bytes / file_size` mà không cần quét đĩa. Nhờ vậy, ứng dụng có thể đặt ngưỡng chính sách kích hoạt dọn rác thông minh qua `compact_if_fragmented(min_dead_bytes, min_ratio)` — tránh nén gộp vô ích khi tệp chỉ mới có vài chục byte rác.

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Xét một phiên bản `MiniBitcask` đang có `1` khóa `"cfg"` (`30` byte) trên đĩa. Bạn gọi `db.set_batch(&[("k1", "ok"), ("k2", &giant_str)])` trong đó `giant_str` dài `20 MiB` (vượt ngưỡng `MAX_VALUE_BYTES = 16 MiB`).

1. Kích thước tệp trên đĩa (`db.file_size()`) và nội dung `db.get("k1")` sau lệnh gọi trên là bao nhiêu?
2. Nếu trước đó có một người dùng viết ngược lại: đẩy trực tiếp `("k1", "ok")` qua `BufWriter` xuống tệp *trước* rồi mới kiểm tra kích thước `"k2"`, điều gì sẽ hỏng?

- **Phân tích**:
  1. `db.file_size()` giữ nguyên **`30` byte** và `db.get("k1")?` trả về **`None`**! Bởi vì `set_batch` thực hiện kiểm tra và mã hóa toàn bộ lô trong RAM ở Pha 1 trước khi mở `BufWriter` ghi xuống `self.file`, lỗi `InvalidInput` ở `"k2"` chặn đứng toàn bộ lô mà không làm rò rỉ `"k1"` xuống đĩa.
  2. Nếu vừa lặp vừa ghi vào `BufWriter` trước khi kiểm tra phần tử sau, khi `"k2"` báo lỗi ở giữa lô, một phần hoặc toàn bộ bản ghi `"k1"` có thể đã tràn khỏi bộ đệm `8 KB` xuống tệp (nhất là khi giá trị `"k1"` lớn hơn `8 KB`), tạo ra trạng thái **"lô nửa vời"**: tệp đĩa chứa `"k1"` nhưng `keydir` trên RAM không chứa `"k1"` — đến khi khởi động lại, `"k1"` bỗng nhiên xuất hiện trở lại một cách bí ẩn!
</details>

### 5. Phục hồi Sau Sự cố (Crash Recovery): Đuôi Ghi Rách vs Hỏng Bit Âm thầm

Khi tiến trình mở lại tệp cơ sở dữ liệu sau một lần tắt đột ngột, `rebuild_keydir` phải đối diện với một thế giới không đáng tin cậy: tệp có thể sạch sẽ, tệp có thể bị cắt ngang giữa chừng ở bất kỳ byte nào của bản ghi cuối, hoặc một sector đĩa có thể bị hỏng bit sau thời gian dài lưu trữ. Thuật toán phục hồi của `MiniBitcask` phân biệt rạch ròi các tình huống này qua máy trạng thái sau:

```text
MÁY TRẠNG THÁI PHỤC HỒI KHI KHỞI ĐỘNG (`MiniBitcask::open` -> `rebuild_keydir`)

[Mở `data.db` -> đo `file_len`]
       │
       ├──► Có tệp `.hint` hợp lệ? (khớp `LRH6`, `data_file_len == file_len`, `prefix_crc`, mọi CRC mục)
       │         ├── CÓ ──► Nạp thẳng `KeyDir` từ `.hint` (0 đọc value!) -> `loaded_from_hint = true`
       │         └── KHÔNG (thiếu / cũ do ghi thêm / hỏng) ──► Quét tuần tự `data.db` từ byte 0:
       │
       ▼
  ┌─► [Đọc 1 byte đầu bằng `read_first_byte_or_eof`]
  │     ├── Ok(None) (đúng 0 byte còn lại) ──────────────► KẾT THÚC SẠCH tại `pointer == file_len`
  │     └── Ok(Some(b0)) ──► Đọc 20 byte còn lại của Header
  │           ├── UnexpectedEof (1..20 byte ở đuôi) ─────► ĐUÔI RÁCH (Torn Header) -> `break`!
  │           └── Đủ 21 byte Header -> `decode_record_header`
  │                 ├── `flags` sai / `k_len > 64K` / `v_len > 16M` ──► LỖI `InvalidData` (Dừng ngay!)
  │                 └── Độ dài hợp lệ -> kiểm tra `pointer + 21 + k_len + v_len > file_len`
  │                       ├── ĐÚNG (thiếu phần thân ở đuôi) ──► ĐUÔI RÁCH (Torn Body) -> `break`!
  │                       └── ĐỦ BYTE -> đọc `key`, `value`, tính `record_crc32` & check UTF-8
  │                             ├── Lệch CRC32 hoặc UTF-8 sai ──► LỖI `InvalidData` (Không xóa oan!)
  │                             └── Hợp lệ -> Cập nhật `next_keydir`, tăng `pointer` ──┘
  ▼
[Sau vòng lặp]: Nếu `pointer < file_len`:
  Gọi `file.set_len(pointer)?` + `file.sync_all()?` -> Cắt gọn `truncated_tail_bytes` rác!
```

Tại sao máy trạng thái này lại chia rẽ hành xử giữa **Đuôi ghi rách (*Torn Tail*)** và **Sai lệch CRC32 / Tiêu đề bất hợp pháp (*InvalidData*)**?

- **Đuôi ghi rách là hệ quả tất yếu của sập nguồn vật lý**: Khi máy chủ mất điện giữa lệnh `write_all()` của bản ghi cuối cùng, hệ điều hành có thể mới ghi được `6` byte của phần đầu `21` byte, hoặc ghi đủ `21` byte đầu nhưng mới xuống được một nửa phần giá trị `value` khiến `record_end > file_len`. Toàn bộ các bản ghi nằm trước `pointer` đã hoàn tất `sync_data()` ở các giao dịch trước và đều vượt qua kiểm tra `CRC32`. Nếu không cắt bỏ phần đuôi thừa từ `pointer` đến `file_len` bằng `file.set_len(pointer)?` + `file.sync_all()?`, lần gọi `set()` tiếp theo sẽ nối bản ghi mới vào ngay phía sau đống byte rác nửa vời đó — làm vòng quét ở lần khởi động kế tiếp vĩnh viễn kẹt tại đống rác!
- **Không bao giờ tự động `set_len()` khi gặp sai lệch CRC32 ở giữa tệp**: Giả sử một tệp cơ sở dữ liệu chứa `10.000` bản ghi hợp lệ, nhưng bản ghi số `5` bị lật `1` bit do lỗi phần cứng lưu trữ cũ. Nếu động cơ ngây thơ coi mọi lỗi `CRC32` là "đuôi rách" rồi chạy `file.set_len(offset_của_bản_ghi_5)`, nó sẽ **cắt phăng và tiêu hủy vĩnh viễn toàn bộ `9.995` bản ghi khỏe mạnh phía sau**! Chính vì thế, `MiniBitcask::open` chỉ tự động cắt gọn trong trường hợp không thể chối cãi là ghi thiếu byte ở phần đuôi (`UnexpectedEof` của header hoặc `record_end > file_len`), còn mọi vi phạm `CRC32`, `flags`, UTF-8 hoặc giới hạn kích thước đều được báo lên tầng ứng dụng bằng `ErrorKind::InvalidData` để người vận hành xử lý cứu hộ có chủ đích.
- **Bảo vệ hai lớp trước lỗi bit-rot thầm lặng**: Không chỉ kiểm tra CRC32 khi khởi động `open()`, phương thức `get()` cũng đọc trọn vẹn `[21 + K + V]` byte từ `entry.record_offset` và kiểm tra lại CRC32 cộng thêm đối chiếu `key_slice == key.as_bytes()` ở mọi lượt truy vấn. Điều này bảo đảm ngay cả khi một ô nhớ NAND bị suy thoái *trong lúc máy chủ đang chạy liên tục suốt nhiều tháng* không khởi động lại, `MiniBitcask` vẫn lập tức bắt được dữ liệu hỏng thay vì trả về chuỗi sai cho ứng dụng.

### 6. Nén Gộp Nguyên tử (`compact`), Tệp Gợi ý (`.hint`) & Bẫy Thế hệ Cũ

Tiến trình `compact()` giải quyết đồng thời hai bài toán: thu hồi `100%` dung lượng bị chiếm bởi các bản ghi cũ bị ghi đè hoặc đã bị xóa mềm Tombstone, và sinh ra tệp gợi ý `.hint` để rút ngắn thời gian khởi động sau này từ $O(\text{tổng dung lượng dữ liệu})$ xuống chỉ còn $O(\text{tổng dung lượng khóa})$.

Hãy theo dõi trình tự **6 bước bất khả xâm phạm** trong `MiniBitcask::compact(&mut self)`:

1. **Chụp danh sách khóa sống và sắp xếp tất định**: Lấy toàn bộ `(key, KeyDirEntry)` hiện có trong `self.keydir` và sắp xếp theo thứ tự từ điển (`live_entries.sort_by(...)`). Việc sắp xếp không chỉ giúp đầu ra tệp nén tất định tuyệt đối giữa các lần chạy kiểm thử, mà còn đảm bảo thứ tự khóa trong `.hint` khớp hoàn toàn với tệp dữ liệu mới.
2. **Ghi song song tệp tạm `.compact.tmp` và `.hint.tmp` trong cùng thư mục**: Vì phép đổi tên nguyên tử `fs::rename` chỉ hoạt động bên trong **cùng một hệ thống tệp / phân vùng** (nếu đặt tệp tạm ở `/tmp` còn DB nằm ở `/var/lib`, `rename` sẽ thất bại với lỗi `EXDEV`), trợ giúp `sibling_temp_path` luôn tạo hai tệp tạm nằm ngay cạnh `self.file_path` bằng cờ `.create_new(true)`. Trong quá trình chép từng khóa, động cơ gọi `read_verified_value` để chắc chắn không chép dữ liệu lỗi từ tệp cũ sang tệp mới, đồng thời thu thập `4.096` byte đầu tiên của tệp mới để tính mã `prefix_crc`.
3. **Ép nội dung cả hai tệp tạm xuống đĩa cứng (`flush` + `sync_all`)**: Cả tệp dữ liệu nén lẫn tệp `.hint` tạm đều phải gọi `BufWriter::flush()?` rồi `into_inner()?.sync_all()?` **trước** khi chạm tới `fs::rename`. Nếu bỏ qua `sync_all()` trên `.compact.tmp`, hệ điều hành có thể ghi cập nhật tên tệp xuống thư mục trước khi ghi nội dung các trang dữ liệu mới; nếu mất điện đúng tích tắc đó, tên `data.db` mới sẽ trỏ tới một tệp `0` byte hoặc chứa toàn byte `0`, trong khi bản đầy đủ cũ đã bị ghi đè vĩnh viễn.
4. **Đóng hoàn toàn handle tệp cũ trước `fs::rename` (`self.file.take()`)**: Đây là bẫy đa nền tảng rất dễ làm gãy hệ thống khi chuyển từ Linux/macOS sang Windows. Trên POSIX, `rename` cho phép ghi đè lên một tệp đang có tiến trình mở handle (inode cũ tiếp tục sống âm thầm cho tới khi `close`). Nhưng trên **Windows**, hệ thống tệp khóa không cho phép `fs::rename` đè lên một đường dẫn đang mở `File` handle nếu không bật cờ chia sẻ đặc biệt — trả về lỗi *sharing violation*. Bằng cách lưu `file: Option<File>` (tốn đúng `4` byte như `File` nhờ tối ưu hóa *niche* của Rust!) và gọi `drop(self.file.take())` ngay trước `fs::rename`, mã nguồn chạy sạch sẽ trên cả Linux, macOS lẫn Windows.
5. **Xóa `.hint` cũ, hoán đổi tệp dữ liệu rồi hoán đổi `.hint`, sau đó `sync_parent_dir`**: Trước khi đổi tên `.compact.tmp` thành `data.db`, ta xóa bỏ tệp `.hint` cũ (nếu có) để tránh bất kỳ cửa sổ thời gian nào tồn tại một tệp `.hint` cũ bên cạnh tệp `data.db` mới. Sau hai lệnh `fs::rename`, trên Unix ta gọi thêm `sync_parent_dir(&self.file_path)?` để ép mục lục thư mục cha ghi nhận bền vững các liên kết tên tệp mới xuống đĩa.
6. **Mở lại handle tệp mới và hoán đổi `KeyDir` trên RAM**: Cập nhật ngay `self.file`, `self.keydir = new_keydir`, `self.current_offset = new_offset`, `self.total_records = live_keys`, và `self.live_bytes = new_offset`. Lúc này `dead_bytes == 0` và `fragmentation_ratio == 0.0`.

**Bẫy Tinh vi: Thế hệ Tệp Gợi ý Cũ (*Stale Hint Generation Bug*)**:
Điều gì xảy ra nếu sau khi `compact()` xong (`data.db` nặng `144` byte và `data.db.hint` cũng ghi nhận `144` byte), ứng dụng tiếp tục chạy `db.set("k99", "new")` làm `data.db` tăng lên `180` byte, hoặc tệ hơn nữa: hệ thống sập nguồn đúng khoảnh khắc sau khi `rename(compact.tmp -> data.db)` nhưng ngay trước `rename(hint.tmp -> data.db.hint)` (khiến `.hint` cũ còn sót lại trỏ sai tọa độ hoàn toàn)?
Để chặn đứng khả năng nạp nhầm `.hint` lỗi thời, tệp `.hint` trong `ch36` lưu đồng thời **hai mỏ neo đối chiếu** trong tiêu đề `20` byte:
- `data_file_len`: tổng độ dài byte chính xác của tệp `data.db` tại thời điểm nén gộp. Nếu sau đó có thêm bất kỳ lệnh `set` hay `delete` nào, độ dài tệp thực tế chắc chắn lớn hơn `data_file_len`.
- `prefix_crc`: mã CRC32 của tối đa `4.096` byte đầu tiên của `data.db`. Ngay cả trong trường hợp cực hiếm khi lần nén mới tình cờ có cùng tổng độ dài byte với lần nén cũ nhưng thứ tự hoặc giá trị bản ghi bên trong đã đổi, `prefix_crc` sẽ phát hiện sự sai khác ngay lập tức!

Nếu bất kỳ kiểm tra nào trên `.hint` không khớp — từ nhãn ma thuật `LRH6`, `data_file_len`, `prefix_crc`, cho tới `CRC32` của từng mục trong `.hint` — hàm `try_load_from_hint` âm thầm trả về `Ok(false)` và nhường quyền lại cho `rebuild_keydir` quét đầy đủ tệp dữ liệu chính `data.db`. Nhờ vậy, tệp `.hint` luôn giữ đúng vai trò là **tăng tốc an toàn**: có thì khởi động tức thì, hỏng hoặc lỗi thời thì tự lùi về đường quét chính xác `100%`. (Trong Bitcask đa phân đoạn của Riak, người ta tách các phân đoạn cũ thành bất biến kèm `.hint` cố định, còn phân đoạn đang ghi mới luôn dùng cơ chế quét đầy đủ).

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Giả sử một kỹ sư lược bỏ trường `prefix_crc` khỏi tiêu đề tệp `.hint`, chỉ giữ lại `data_file_len`. Chuyện gì có thể xảy ra trong chuỗi sự cố sau:
1. Lần nén 1 tạo ra `data.db` dài đúng `200` byte chứa `("a", "111")` ở offset `0`, kèm `data.db.hint` ghi `data_file_len = 200`.
2. Sau đó ứng dụng xóa `"a"`, chèn `"b"` có cùng độ dài khóa/giá trị (`("b", "222")`), rồi chạy `compact()` lần 2. Đúng lúc vừa hoàn tất `rename(compact.tmp -> data.db)` (file mới cũng dài đúng `200` byte!) nhưng chưa kịp cập nhật `data.db.hint`, máy chủ mất điện.
3. Khi máy chủ khởi động lại, hệ thống mở `data.db` cùng `data.db.hint` cũ còn sót lại. Điều gì xảy ra khi gọi `db.get("a")` và `db.get("b")`?

- **Phân tích**:
  Nếu thiếu `prefix_crc` (và không xóa `.hint` trước `rename`), `data.db.hint` cũ thấy `200 == 200` nên sẽ nạp `"a" -> offset 0` vào `KeyDir` và bỏ sót hoàn toàn `"b"`! Tệ hơn nữa, khi gọi `db.get("a")`:
  - Nếu `get()` không kiểm tra CRC32 và không đối chiếu lại khóa trên đĩa (`key_slice == key.as_bytes()`), nó sẽ **trả về `"222"` (giá trị của `"b"`) cho truy vấn `"a"`** — một thảm họa sai lệch dữ liệu âm thầm (*silent data corruption*)!
  - Với thiết kế 2 tầng trong `ch36` (`prefix_crc` trên `.hint` + đối chiếu `CRC32` và `key_slice` trong `get()`), `.hint` cũ bị loại ngay lúc `open()` và hệ thống phục hồi chính xác khóa `"b"` từ `data.db`.
</details>

### 7. Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

Khi triển khai cùng một động cơ Bitcask bằng `C/C++`, `Python/JavaScript/Go` và `Rust 2024`, sự khác biệt lớn nhất không nằm ở cú pháp vòng lặp mà ở việc **ai chịu trách nhiệm phát hiện các lỗi trạng thái I/O, vòng đời bộ đệm và sở hữu tài nguyên**:

| Khía cạnh kỹ thuật | `C / C++` | `Python / JavaScript / Go` | `Rust 2024` |
|---|---|---|---|
| **Mượn chỉ mục khi thao tác đĩa** | Giữ con trỏ `Entry*` từ bảng băm; nếu gọi hàm tái băm hay nén gộp ngầm = *Use-After-Free* | Trình dọn rác giữ đối tượng sống trong Heap, tốn cấp phát từng mục | **`KeyDirEntry: Copy` + Borrow Checker**: sao chép `32` byte ra Stack trong `0` cấp phát; `E0502` chặn mọi tham chiếu lơ lửng lúc biên dịch |
| **Đóng handle trước `fs::rename`** | Phải nhớ gọi `fclose()` thủ công trên mọi nhánh thoát lỗi; dễ quên trên Windows | Python `with`, Go `defer Close()` (dễ đóng sai thứ tự với `rename` nếu còn mở) | **`Option<File>` + `take()`** (chiếm `4` byte nhờ niche): ép đóng handle rõ ràng trước `rename` mà vẫn giữ kiểm soát lỗi trả về |
| **Độ dài nhị phân & OOM Defense** | `fread(&hdr, ...)` vào struct có nguy cơ lệch padding + tràn số `malloc(len)` | `struct.unpack` / `encoding/binary`; cấp phát slice lớn dễ gây panic/MemoryError | **Little-Endian tường minh + `try_from` + `MAX_*_BYTES`**: chặn ép kiểu cắt cụt `as u32` và chặn cấp phát OOM trước khi cấp `Vec` |
| **Bộ đệm vs Độ bền vật lý** | Lẫn lộn `fflush(FILE*)` với `fsync(fd)`; quên kiểm tra giá trị trả về | Python `f.flush()` + `os.fsync()`; Go `bufio.Flush()` + `f.Sync()` | Rạch ròi `BufWriter::flush()?` (đẩy tới OS) và **`File::sync_data()` / `sync_all()`** (xuống đĩa), mọi lỗi qua `io::Result` |
| **Chi phí bộ nhớ `KeyDir`** | Thấp nhất nếu tự viết arena C, nhưng tự quản lý giải phóng khóa cực kỳ rủi ro | Python `dict` tốn ~`200`–`300` B/khóa + GC pause; Go `map` cũng quét GC định kỳ | **SwissTable `HashMap` không GC**: ~`92` B/khóa (với khóa `16`B), độ trễ tra cứu ổn định tuyệt đối không bị GC dừng thế giới |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Giữ tham chiếu `&KeyDirEntry` xuyên qua lời gọi `&mut self`**:
   - ❌ **Đối mẫu**: Viết `if let Some(e) = self.keydir.get(k) { let v = self.read_verified_value(k, e)?; }` rồi thắc mắc vì sao `rustc` báo `E0502` dù `self.keydir` và `self.file` là hai trường riêng.
   - ✅ **Chuẩn mực**: Định nghĩa `KeyDirEntry` là `Copy` (`32` byte thuần số nguyên) và dùng `.copied()` để rút ngay một bản sao độc lập ra Stack, chấm dứt hoàn toàn liên kết mượn vào `self.keydir`.
2. **Quên `BufWriter::flush()?` hoặc ngộ nhận `File::flush()` là đồng bộ đĩa**:
   - ❌ **Đối mẫu**: Bọc `BufWriter` quanh `&mut File` trong `set_batch()`, viết xong rồi để `BufWriter` tự hủy khi ra khỏi khối `{}` (nuốt mất lỗi `ENOSPC` trong `Drop`!), hoặc chỉ gọi `file.flush()?` rồi coi dữ liệu đã sống sót qua mất điện.
   - ✅ **Chuẩn mực**: Luôn gọi tường minh `writer.flush()?`, thu hồi file bằng `writer.into_inner()?`, rồi gọi `sync_data()?` (hoặc `sync_all()?` khi thay đổi cấu trúc/cắt tệp) **trước** khi cập nhật `KeyDir`.
3. **Cấp phát `Vec` mù quáng từ độ dài đọc ngoài đĩa**:
   - ❌ **Đối mẫu**: Đọc `v_len` `u32` từ đầu bản ghi rồi chạy thẳng `let mut buf = vec![0u8; v_len as usize];` — chỉ một byte đầu bị lật bit thành `0x7F` cũng đủ làm tiến trình sập OOM tức khắc.
   - ✅ **Chuẩn mực**: Kiểm tra `flags`, dùng `usize::try_from`, và xác minh `k_len <= MAX_KEY_BYTES && v_len <= MAX_VALUE_BYTES` **trước** mọi lệnh cấp phát bộ nhớ, kết hợp kiểm tra tổng `crc32_ieee` toàn khung.
4. **Cắt ngắn tệp bừa bãi khi thấy `CRC32` sai ở bất kỳ vị trí nào**:
   - ❌ **Đối mẫu**: Mỗi khi vòng lặp quét `rebuild_keydir` gặp lỗi (kể cả lỗi CRC ở bản ghi đầu tiên) đều gọi `file.set_len(pointer)?`, vô tình xóa sạch hàng vạn bản ghi hợp lệ nằm phía sau.
   - ✅ **Chuẩn mực**: Phân biệt rạch ròi **đuôi bị cắt cụt** (`UnexpectedEof` header hoặc `record_end > file_len` -> cắt bằng `set_len` + `sync_all`) với **hỏng dữ liệu nguyên khối / bit-rot** (`InvalidData` -> trả lỗi tường minh để bảo vệ phần dữ liệu còn lại).
5. **Chạy `fs::rename` lên tệp đang mở handle và quên kiểm chứng thế hệ `.hint`**:
   - ❌ **Đối mẫu**: Gọi `fs::rename(&compact_tmp, &self.file_path)` trong lúc `self.file` vẫn đang mở (lỗi chia sẻ trên Windows), quên `sync_all()` tệp tạm trước `rename`, hoặc nạp `.hint` mà không kiểm tra `data_file_len` và `prefix_crc`.
   - ✅ **Chuẩn mực**: Dùng `Option<File>` đóng handle cũ trước `rename`, luôn tuân thủ thứ tự *ghi -> `flush` -> `sync_all` -> đóng handle -> `rename` -> `sync_parent_dir`*, và neo `.hint` vào cặp `(data_file_len, prefix_crc)`.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Năm thí nghiệm độc lập dưới đây giúp bạn kiểm chứng từng mảnh ghép cốt lõi của `MiniBitcask` trước khi nhìn vào kiến trúc hợp nhất trong `code/ch36/src/main.rs`. Mọi thí nghiệm đều biên dịch sạch bằng `rustc --edition 2024` và tự dọn dẹp tệp tạm sau khi chạy.

### Thí nghiệm 1: Mã hóa Bản ghi 21-Byte Little-Endian, CRC32 & Chặn Bơm Cấp phát OOM

Thí nghiệm này cài đặt khung bản ghi `21` byte với bảng tra `CRC32` tính tại thời điểm biên dịch (`const fn`), xác thực vector chuẩn IEEE `0xCBF43926`, đồng thời chứng minh cơ chế phát hiện lật `1` bit và từ chối tiêu đề có trường độ dài giả mạo `1 GiB` mà không cấp phát bộ nhớ thừa.

```rust
use std::io;

const HEADER_LEN: usize = 21;
const FLAG_PUT: u8 = 0x00;
const MAX_VAL: usize = 16 * 1024 * 1024;

const fn make_crc_table() -> [u32; 256] {
    let mut t = [0u32; 256];
    let mut i = 0usize;
    while i < 256 {
        let mut c = i as u32;
        let mut b = 0;
        while b < 8 {
            c = if c & 1 != 0 { (c >> 1) ^ 0xEDB8_8320 } else { c >> 1 };
            b += 1;
        }
        t[i] = c;
        i += 1;
    }
    t
}

const CRC_TABLE: [u32; 256] = make_crc_table();

fn crc32(data: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for &b in data {
        c = (c >> 8) ^ CRC_TABLE[((c ^ u32::from(b)) & 0xFF) as usize];
    }
    !c
}

fn pack_record(ts: u64, key: &str, val: &str) -> Vec<u8> {
    let kb = key.as_bytes();
    let vb = val.as_bytes();
    let mut body = Vec::with_capacity(17 + kb.len() + vb.len());
    body.extend_from_slice(&ts.to_le_bytes());
    body.push(FLAG_PUT);
    body.extend_from_slice(&(kb.len() as u32).to_le_bytes());
    body.extend_from_slice(&(vb.len() as u32).to_le_bytes());
    body.extend_from_slice(kb);
    body.extend_from_slice(vb);

    let sum = crc32(&body);
    let mut out = Vec::with_capacity(4 + body.len());
    out.extend_from_slice(&sum.to_le_bytes());
    out.extend_from_slice(&body);
    out
}

fn unpack_record(raw: &[u8]) -> io::Result<(u64, String, String)> {
    if raw.len() < HEADER_LEN {
        return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "Thiếu header 21B"));
    }
    let expected_crc = u32::from_le_bytes(raw[0..4].try_into().unwrap());
    let ts = u64::from_le_bytes(raw[4..12].try_into().unwrap());
    let flags = raw[12];
    let k_len = u32::from_le_bytes(raw[13..17].try_into().unwrap()) as usize;
    let v_len = u32::from_le_bytes(raw[17..21].try_into().unwrap()) as usize;
    if flags != FLAG_PUT || v_len > MAX_VAL || raw.len() < HEADER_LEN + k_len + v_len {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "Tiêu đề/độ dài không hợp lệ"));
    }
    let end = HEADER_LEN + k_len + v_len;
    if crc32(&raw[4..end]) != expected_crc {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "Sai checksum CRC32"));
    }
    let k = std::str::from_utf8(&raw[HEADER_LEN..HEADER_LEN + k_len])
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;
    let v = std::str::from_utf8(&raw[HEADER_LEN + k_len..end])
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;
    Ok((ts, k.to_owned(), v.to_owned()))
}

fn main() -> io::Result<()> {
    assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    let mut frame = pack_record(1_700_000_000, "lang", "Rust 2024");
    assert_eq!(frame.len(), HEADER_LEN + 4 + 9);
    let (_, k, v) = unpack_record(&frame)?;
    assert_eq!((k.as_str(), v.as_str()), ("lang", "Rust 2024"));

    // 1. Lật 1 bit trong payload -> CRC32 bắt ngay
    frame[25] ^= 0x01;
    assert_eq!(unpack_record(&frame).unwrap_err().kind(), io::ErrorKind::InvalidData);

    // 2. Giả mạo v_len = 1 GiB -> bị chặn ngay tại kiểm tra biên trước khi đọc
    let mut giant_hdr = pack_record(1, "k", "v");
    giant_hdr[17..21].copy_from_slice(&1_000_000_000u32.to_le_bytes());
    assert_eq!(unpack_record(&giant_hdr).unwrap_err().kind(), io::ErrorKind::InvalidData);
    println!("Thí nghiệm 1 thành công: Wire layout 21B + CRC32 + OOM guard chuẩn xác!");
    Ok(())
}
```

### Thí nghiệm 2: Chỉ mục `KeyDir` (`Copy` Entry Tránh `E0502`) & Đọc Đĩa Đúng 1 Lần Seek

Thí nghiệm này dựng một kho mini hỗ trợ ghi nối đuôi và đọc qua `KeyDirEntry` có `Copy`, chứng minh việc lấy `.copied()` giải phóng mượn trên `HashMap` để có thể gọi `self.read_slice(...)` (`&mut self`) mà không chạm lỗi `E0502`, và đối chiếu chính xác số lần `seek()` diễn ra cho mỗi lượt `get()`.

```rust
use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};

#[derive(Clone, Copy, Debug)]
struct Entry {
    offset: u64,
    len: usize,
}

struct MiniIndexLog {
    file: fs::File,
    keydir: HashMap<String, Entry>,
    tail: u64,
    seek_count: usize,
}

impl MiniIndexLog {
    fn open(path: &std::path::Path) -> io::Result<Self> {
        let file = OpenOptions::new().read(true).write(true).create(true).truncate(true).open(path)?;
        Ok(Self { file, keydir: HashMap::new(), tail: 0, seek_count: 0 })
    }

    fn put(&mut self, key: &str, val: &str) -> io::Result<()> {
        let off = self.tail;
        self.file.seek(SeekFrom::Start(off))?;
        self.file.write_all(val.as_bytes())?;
        self.file.sync_data()?;
        self.tail += val.len() as u64;
        self.keydir.insert(key.to_string(), Entry { offset: off, len: val.len() });
        Ok(())
    }

    fn read_slice(&mut self, offset: u64, len: usize) -> io::Result<String> {
        self.seek_count += 1;
        self.file.seek(SeekFrom::Start(offset))?;
        let mut buf = vec![0u8; len];
        self.file.read_exact(&mut buf)?;
        String::from_utf8(buf).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
    }

    fn get(&mut self, key: &str) -> io::Result<Option<String>> {
        // .copied() chép 16B Entry ra Stack -> kết thúc mượn `self.keydir`, tránh E0502!
        let Some(entry) = self.keydir.get(key).copied() else {
            return Ok(None);
        };
        Ok(Some(self.read_slice(entry.offset, entry.len)?))
    }
}

fn main() -> io::Result<()> {
    let path = std::env::temp_dir().join(format!("ch36_lab2_{}.db", std::process::id()));
    let _ = fs::remove_file(&path);
    let mut log = MiniIndexLog::open(&path)?;

    log.put("k1", "value-mot")?;
    log.put("k2", "value-hai")?;
    log.put("k1", "value-mot-da-cap-nhat")?;

    assert_eq!(log.get("k1")?.as_deref(), Some("value-mot-da-cap-nhat"));
    assert_eq!(log.get("k2")?.as_deref(), Some("value-hai"));
    assert_eq!(log.get("missing")?, None);
    assert_eq!(log.seek_count, 2); // Đọc 2 khóa tồn tại -> đúng 2 lần seek!
    println!("Thí nghiệm 2 thành công: Tra cứu RAM + {} lần seek chính xác!", log.seek_count);

    drop(log);
    fs::remove_file(&path)?;
    Ok(())
}
```

### Thí nghiệm 3: Ghi Nhóm Group Sync qua `BufWriter` + `flush()` + `sync_data()`

Thí nghiệm này minh họa cách gom `200` bản ghi vào `BufWriter` rồi chỉ gọi `sync_data()` đúng một lần, kèm theo hàng rào kiểm chứng đầu vào toàn lô trước khi chạm tới đĩa để tránh ghi rò rỉ lô hỏng.

```rust
use std::fs::{self, OpenOptions};
use std::io::{self, BufWriter, Write};

fn write_group_sync(path: &std::path::Path, items: &[(&str, &str)]) -> io::Result<u64> {
    // Pha 1: Kiểm tra và mã hóa toàn bộ trong RAM trước khi chạm tệp
    let mut staged = Vec::with_capacity(items.len());
    for &(k, v) in items {
        if k.len() > 64 || v.len() > 1024 {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "Bản ghi vượt giới hạn"));
        }
        let mut line = Vec::with_capacity(8 + k.len() + v.len());
        line.extend_from_slice(&(k.len() as u32).to_le_bytes());
        line.extend_from_slice(&(v.len() as u32).to_le_bytes());
        line.extend_from_slice(k.as_bytes());
        line.extend_from_slice(v.as_bytes());
        staged.push(line);
    }

    // Pha 2: Gom qua BufWriter(8KB) -> flush() -> 1 lần sync_data() duy nhất
    let file = OpenOptions::new().write(true).create(true).truncate(true).open(path)?;
    let mut writer = BufWriter::with_capacity(8192, file);
    let mut total = 0u64;
    for rec in &staged {
        writer.write_all(rec)?;
        total += rec.len() as u64;
    }
    writer.flush()?; // Bắt buộc trước into_inner/sync_data!
    let inner = writer.into_inner().map_err(|e| io::Error::new(e.error().kind(), e.to_string()))?;
    inner.sync_data()?;
    Ok(total)
}

fn main() -> io::Result<()> {
    let path = std::env::temp_dir().join(format!("ch36_lab3_{}.db", std::process::id()));
    let _ = fs::remove_file(&path);

    let ok_items: Vec<(String, String)> = (0..200)
        .map(|i| (format!("key:{i:03}"), format!("payload-{i:04}")))
        .collect();
    let refs: Vec<(&str, &str)> = ok_items.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
    let written = write_group_sync(&path, &refs)?;
    assert_eq!(fs::metadata(&path)?.len(), written);

    // Thử một lô có phần tử lỗi ở cuối -> tệp cũ không hề bị ghi đè!
    let giant = "x".repeat(2000);
    let bad = vec![("good", "1"), ("bad", giant.as_str())];
    assert_eq!(write_group_sync(&path, &bad).unwrap_err().kind(), io::ErrorKind::InvalidInput);
    assert_eq!(fs::metadata(&path)?.len(), written);
    println!("Thí nghiệm 3 thành công: Group Sync ghi {} B, chặn lô lỗi nguyên vẹn!", written);

    fs::remove_file(&path)?;
    Ok(())
}
```

### Thí nghiệm 4: Giả lập Đuôi Rách (`set_len`) & Vòng đời Xóa mềm Tombstone

Thí nghiệm này mô phỏng đầy đủ kịch bản: ghi `2` khóa, xóa khóa thứ nhất bằng bản ghi Tombstone (`flag = 1`), sau đó giả lập sập nguồn bằng cách chèn thêm `5` byte ghi rách ở cuối tệp, mở lại để quét tuần tự, cắt gọn `5` byte rách bằng `set_len()` + `sync_all()` và kiểm chứng chỉ còn khóa thứ hai sống sót.

```rust
use std::collections::HashMap;
use std::fs::{self, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};

fn encode_mini(is_del: bool, key: &str, val: &str) -> Vec<u8> {
    let mut b = Vec::with_capacity(9 + key.len() + val.len());
    b.push(u8::from(is_del));
    b.extend_from_slice(&(key.len() as u32).to_le_bytes());
    b.extend_from_slice(&(val.len() as u32).to_le_bytes());
    b.extend_from_slice(key.as_bytes());
    b.extend_from_slice(val.as_bytes());
    b
}

fn recover_mini(path: &std::path::Path) -> io::Result<(HashMap<String, String>, u64)> {
    let mut f = OpenOptions::new().read(true).write(true).open(path)?;
    let len = f.seek(SeekFrom::End(0))?;
    f.seek(SeekFrom::Start(0))?;
    let mut pos = 0u64;
    let mut map = HashMap::new();

    while pos + 9 <= len {
        let mut hdr = [0u8; 9];
        f.read_exact(&mut hdr)?;
        let del = hdr[0] == 1;
        let kl = u32::from_le_bytes(hdr[1..5].try_into().unwrap()) as usize;
        let vl = u32::from_le_bytes(hdr[5..9].try_into().unwrap()) as usize;
        let end = pos + 9 + kl as u64 + vl as u64;
        if end > len {
            break; // Đuôi rách giữa thân bản ghi
        }
        let mut kb = vec![0u8; kl];
        let mut vb = vec![0u8; vl];
        f.read_exact(&mut kb)?;
        f.read_exact(&mut vb)?;
        let key = String::from_utf8(kb).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
        if del {
            map.remove(&key);
        } else {
            let val = String::from_utf8(vb).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
            map.insert(key, val);
        }
        pos = end;
    }

    let torn = len - pos;
    if torn > 0 {
        f.set_len(pos)?;
        f.sync_all()?;
    }
    Ok((map, torn))
}

fn main() -> io::Result<()> {
    let path = std::env::temp_dir().join(format!("ch36_lab4_{}.db", std::process::id()));
    let _ = fs::remove_file(&path);
    {
        let mut f = OpenOptions::new().write(true).create(true).truncate(true).open(&path)?;
        f.write_all(&encode_mini(false, "a", "one"))?;
        f.write_all(&encode_mini(false, "b", "two"))?;
        f.write_all(&encode_mini(true, "a", ""))?; // Tombstone xóa "a"
        f.write_all(&[0x00, 0x05, 0x00, 0x00, 0x00])?; // 5 byte rách ở đuôi!
        f.sync_all()?;
    }

    let (map, torn) = recover_mini(&path)?;
    assert_eq!(torn, 5);
    assert_eq!(map.get("a"), None);
    assert_eq!(map.get("b").map(String::as_str), Some("two"));
    println!("Thí nghiệm 4 thành công: Cắt {}B đuôi rách, giữ khóa sống {:?}!", torn, map);

    fs::remove_file(&path)?;
    Ok(())
}
```

### Thí nghiệm 5: Nén Gộp Nguyên tử (`rename`) Kết hợp Xác thực `.hint` qua `prefix_crc`

Thí nghiệm cuối chứng minh cơ chế xác thực thế hệ tệp gợi ý `.hint` bằng cặp `(data_file_len, prefix_crc)`: khi tệp dữ liệu bị thay thế hoặc ghi đè bằng một tệp khác có cùng kích thước byte nhưng khác nội dung đầu tệp, `prefix_crc` sẽ lật tẩy ngay tệp `.hint` cũ để tránh nạp nhầm tọa độ.

```rust
use std::fs;
use std::io;

fn simple_hash(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0x811C_9DC5u32, |acc, &b| acc.wrapping_xor(u32::from(b)).wrapping_mul(0x0100_0193))
}

trait U32XorExt {
    fn wrapping_xor(self, rhs: u32) -> u32;
}
impl U32XorExt for u32 {
    fn wrapping_xor(self, rhs: u32) -> u32 { self ^ rhs }
}

#[derive(Debug, PartialEq, Eq)]
struct HintHeader {
    data_len: u64,
    prefix_hash: u32,
}

impl HintHeader {
    fn matches_data(&self, data_bytes: &[u8]) -> bool {
        let sample = &data_bytes[..data_bytes.len().min(64)];
        self.data_len == data_bytes.len() as u64 && self.prefix_hash == simple_hash(sample)
    }
}

fn main() -> io::Result<()> {
    let base = std::env::temp_dir().join(format!("ch36_lab5_{}.db", std::process::id()));
    let tmp = std::env::temp_dir().join(format!("ch36_lab5_{}.tmp", std::process::id()));

    let gen1 = b"key:a=val111"; // 12 byte
    fs::write(&base, gen1)?;
    let hint_gen1 = HintHeader { data_len: gen1.len() as u64, prefix_hash: simple_hash(gen1) };
    assert!(hint_gen1.matches_data(&fs::read(&base)?));

    // Thế hệ 2 cũng dài đúng 12 byte nhưng nội dung khác!
    let gen2 = b"key:b=val222"; // 12 byte
    fs::write(&tmp, gen2)?;
    fs::rename(&tmp, &base)?;

    // Nếu không có prefix_hash, hint_gen1 (data_len=12) sẽ tưởng nhầm mình vẫn khớp gen2!
    assert!(!hint_gen1.matches_data(&fs::read(&base)?));
    println!("Thí nghiệm 5 thành công: Phát hiện hint cũ dù cùng data_len = 12 byte!");

    fs::remove_file(&base)?;
    Ok(())
}
```

> **Mã nguồn dự án hoàn chỉnh (`code/ch36/src/main.rs`)**: Cài đặt trọn vẹn `MiniBitcask`, `KeyDirEntry`, `RecoveryReport`, `CompactionReport`, `EngineStats`, `DbCleanupGuard`, `crc32_ieee` cùng **`24` unit tests** chạy song song an toàn với `#![forbid(unsafe_code)]` và `0` phụ thuộc ngoài. Bạn có thể chạy minh họa và toàn bộ kiểm thử bằng `cd code && cargo run -p ch36` và `cd code && cargo test -p ch36`.

### Giải phẫu Kiến trúc Crate `ch36` & Bất biến Lưu trữ

Crate `code/ch36/src/main.rs` đóng gói toàn bộ cơ chế của một động cơ Key-Value chuẩn sản xuất thành một kiến trúc mô-đun gọn gàng không dùng thư viện thứ ba và không chứa mã `unsafe`:

1. **Lớp mã hóa khung bản ghi & bảo vệ toàn vẹn (`encode_record`, `decode_record_header`, `crc32_ieee`)**:
   - Giao ước `RECORD_HEADER_SIZE = 21` byte (`crc32: u32 LE`, `timestamp: u64 LE`, `flags: u8`, `key_len: u32 LE`, `val_len: u32 LE`) tách biệt rõ `FLAG_PUT (0x00)` và `FLAG_TOMBSTONE (0x01)`.
   - Hàm `crc32_ieee` sử dụng bảng tra `CRC32_TABLE` tính sẵn tại thời điểm biên dịch; hàm `record_crc32` và `hint_entry_crc32` tính tổng kiểm tra trực tiếp trên nhiều lát cắt rời nhau mà không cần cấp phát thêm bộ đệm ghép nối trên Heap.
   - Bất biến phòng thủ OOM: `MAX_KEY_BYTES` (`64 KiB`) và `MAX_VALUE_BYTES` (`16 MiB`) luôn được kiểm tra ở cả hai chiều ghi và đọc **trước** bất kỳ lời gọi `vec![0u8; ...]` nào.
2. **Động cơ `MiniBitcask` & Kiểm soát trạng thái (`open`, `set`, `set_batch`, `get`, `delete`, `contains_key`, `keys`, `scan_prefix`)**:
   - Lưu `file: Option<File>` nhằm hỗ trợ đóng handle tường minh (`self.file.take()`) trước khi gọi `fs::rename` trong `compact()`, đồng thời vẫn duy trì kích thước đúng `4` byte trên Unix nhờ tối ưu hóa *niche* của `OwnedFd`.
   - `set()` dùng `append_raw` + `sync_data()`; `set_batch()` xác thực toàn lô trong RAM trước khi đẩy qua `BufWriter(8192)` + `flush()` + `sync_data()`; cả hai chỉ cập nhật `keydir` và `live_bytes` **sau khi** đồng bộ vật lý thành công.
   - `get()` đọc trọn `[21 + K + V]` byte bằng đúng `1` lần `seek(SeekFrom::Start(entry.record_offset))` + `read_exact`, kiểm tra lại `CRC32`, `flags`, chiều dài và khớp khóa trước khi giải mã UTF-8.
3. **Phục hồi sau sự cố & Tăng tốc khởi động (`rebuild_keydir`, `try_load_from_hint`, `RecoveryReport`)**:
   - Khi mở lại tệp non-empty, `rebuild_keydir` thử nạp tệp `.hint` qua `try_load_from_hint` — chỉ chấp nhận khi khớp ma thuật `LRH6`, `HINT_VERSION`, `data_file_len`, `prefix_crc` của `4.096` byte đầu tệp dữ liệu và từng `CRC32` của mỗi mục. Nếu bất kỳ điều kiện nào không thỏa mãn, động cơ lùi về quét tuần tự toàn tệp `data.db` với `BufReader`.
   - Tích lũy vào biến cục bộ `next_keydir` và `next_live_bytes` rồi gán vào `self` sau khi vòng lặp kết thúc, tránh xung đột `E0499`/`E0503` với `BufReader` đồng thời bảo đảm an toàn trạng thái nếu có lỗi giữa chừng.
   - Tự động cắt bỏ đuôi ghi rách (`UnexpectedEof` hoặc `record_end > file_len`) qua `set_len(pointer)?` + `sync_all()?` và ghi nhận số byte đã cắt vào `RecoveryReport::truncated_tail_bytes`.
4. **Nén gộp nguyên tử & Kế toán phân mảnh (`compact`, `compact_if_fragmented`, `stats`, `CompactionReport`, `EngineStats`)**:
   - Duy trì `live_bytes` và `total_records` tăng/giảm theo thời gian thực để `stats()` trả về `dead_bytes` và `fragmentation_ratio` trong $O(1)$.
   - `compact()` sắp xếp khóa sống tất định, viết `.compact.tmp` và `.hint.tmp` cùng thư mục, `flush()` + `sync_all()` cả hai, đóng handle `self.file`, gỡ `.hint` cũ, `fs::rename` lần lượt tệp dữ liệu và tệp `.hint`, gọi `sync_parent_dir` (trên Unix), rồi mở lại handle mới.
5. **Cô lập kiểm thử song song & Đa nền tảng (`unique_temp_db_path`, `DbCleanupGuard`, `#[cfg(all(test, unix))]`)**:
   - `24` unit tests sử dụng `unique_temp_db_path` (kết hợp `std::process::id()` và bộ đếm `AtomicU64`) cùng RAII `DbCleanupGuard` tự động xóa cả `.db` lẫn `.db.hint` khi thoát phạm vi. Bài kiểm thử phân quyền tệp Unix (`OpenOptionsExt::mode(0o600)`) được bao bọc trong `#[cfg(all(test, unix))]` để chạy xanh trên mọi hệ điều hành.

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Khi lập trình động cơ Bitcask bằng Rust 2024, đây là `5` mã lỗi biên dịch phổ biến nhất gắn liền với truy cập trường hỗn hợp, trait I/O, đổi tên tệp và giải mã byte:

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **E0502** | `cannot borrow '*self' as mutable because it is also borrowed as immutable` | Giữ tham chiếu `&KeyDirEntry` lấy từ `self.keydir.get(key)` rồi gọi một phương thức nhận `&mut self` (như `self.read_verified_value(...)`) trước khi sử dụng lại tham chiếu đó. | Triển khai `Copy` cho `KeyDirEntry` (`32` byte) và dùng `.copied()` để chép nhanh ra biến Stack độc lập. |
| **E0599** | `no method named 'seek' found for struct 'File'` | Gọi `.seek(SeekFrom::Start(...))` hoặc `.flush()` nhưng quên đưa trait `std::io::Seek` hoặc `std::io::Write` vào tầm vực mô-đun. | Thêm `use std::io::{Read, Seek, SeekFrom, Write};` ở đầu tệp nguồn. |
| **E0382** | `borrow of moved value: 'temp_path'` | Truyền giá trị sở hữu `PathBuf` vào `fs::rename(temp_path, dest)` khiến quyền sở hữu bị Move, rồi vẫn dùng lại `temp_path` ở dòng ghi log hoặc xóa lỗi phía sau. | Truyền tham chiếu mượn `fs::rename(&temp_path, &dest)` để giữ nguyên quyền sở hữu cho người gọi. |
| **E0308** | `mismatched types: expected '[u8; 4]', found '&[u8]'` | Hàm `u32::from_le_bytes` đòi hỏi mảng kích thước cố định `[u8; 4]` (hoặc biến đích kiểu khác như `u64` nhận kết quả `u32`). | Dùng `raw[0..4].try_into()?` để chuyển lát cắt thành mảng cố định, và `u64::from(...)` khi mở rộng kiểu. |
| **E0596** | `cannot borrow 'f' as mutable, as it is not declared as mutable` | Mọi lệnh `seek`, `read_exact`, `write_all` làm thay đổi vị trí con trỏ tệp trong nhân OS nên yêu cầu `&mut File`, nhưng biến `f` thiếu `mut`. | Sửa khai báo thành `let mut f = File::open(...)?;`. |

### Chẩn đoán Thực tế từ `rustc --edition 2024` Khi Cài đặt `MiniBitcask`

Hãy quan sát hai lượt chẩn đoán thực tế của trình biên dịch: lượt thứ nhất bắt các lỗi kiểm tra kiểu và thiếu trait (`E0599`, `E0308`), và sau khi sửa xong những lỗi đó, lượt thứ hai kích hoạt **Borrow Checker** bắt trọn các lỗi mượn/sở hữu (`E0502`, `E0596`, `E0382`):

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (dùng `rust,ignore` để minh họa chẩn đoán):
use std::collections::HashMap;
use std::fs::File;
use std::io::SeekFrom;
use std::path::PathBuf;

struct DemoStore {
    file: File,
    index: HashMap<String, (u64, usize)>,
}

impl DemoStore {
    fn read_at(&mut self, offset: u64, len: usize) -> Vec<u8> {
        let _ = (&mut self.file, offset);
        vec![0; len]
    }

    fn broken_lookup(&mut self, key: &str, temp_path: PathBuf) -> std::io::Result<()> {
        if let Some(entry) = self.index.get(key) {          // Mượn bất biến vào self.index
            let _bytes = self.read_at(entry.0, entry.1);    // E0502: mượn khả biến *self!
            println!("Đã đọc tại offset {}", entry.0);      // ...khi `entry` vẫn còn sống
        }
        let f = File::open("demo.db")?;
        f.seek(SeekFrom::Start(0))?;                        // E0599 (thiếu Seek) & E0596 (thiếu mut)
        let dest = PathBuf::from("live.db");
        std::fs::rename(temp_path, dest)?;                  // Move `temp_path` vào rename
        println!("Đã đổi tên {:?}", temp_path);             // E0382: dùng `temp_path` sau khi Move!
        let raw = [1u8, 0, 0, 0];
        let _n: u64 = u32::from_le_bytes(&raw[..4]);        // E0308: `&[u8]` vs `[u8; 4]` và `u64` vs `u32`
        Ok(())
    }
}
```

Đầu ra chẩn đoán thu được trực tiếp từ `rustc --edition 2024`:

```text
error[E0599]: no method named `seek` found for struct `File` in the current scope
  --> src/main.rs:23:11
   |
23 |         f.seek(SeekFrom::Start(0))?;
   |           ^^^^ method not found in `File`
   |
help: trait `Seek` which provides `seek` is implemented but not in scope; perhaps you want to import it
   |
 1 + use std::io::Seek;

error[E0308]: mismatched types
  --> src/main.rs:28:42
   |
28 |         let _n: u64 = u32::from_le_bytes(&raw[..4]);
   |                       ------------------ ^^^^^^^^^ expected `[u8; 4]`, found `&[u8]`

error[E0308]: mismatched types
  --> src/main.rs:28:23
   |
28 |         let _n: u64 = u32::from_le_bytes(&raw[..4]);
   |                 ---   ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ expected `u64`, found `u32`

--- Sau khi thêm `use std::io::Seek;` và sửa hai lỗi E0308 ở trên ---

error[E0502]: cannot borrow `*self` as mutable because it is also borrowed as immutable
  --> src/main.rs:19:26
   |
18 |         if let Some(entry) = self.index.get(key) {
   |                              ---------- immutable borrow occurs here
19 |             let _bytes = self.read_at(entry.0, entry.1);
   |                          ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ mutable borrow occurs here
20 |             println!("Đã đọc tại offset {}", entry.0);
   |                                              ------- immutable borrow later used here

error[E0596]: cannot borrow `f` as mutable, as it is not declared as mutable
  --> src/main.rs:23:9
   |
23 |         f.seek(SeekFrom::Start(0))?;
   |         ^ cannot borrow as mutable

error[E0382]: borrow of moved value: `temp_path`
  --> src/main.rs:26:37
   |
25 |         std::fs::rename(temp_path, dest)?;
   |                         --------- value moved here
26 |         println!("Đã đổi tên {:?}", temp_path);
   |                                 ^^^^^^^^^ value borrowed here after move
```

Nhìn cách trình biên dịch chia pha xử lý giải thích trọn vẹn triết lý của Rust: mọi sai sót về chữ ký hàm hoặc thiếu trait (`E0599`, `E0308`) bị chặn ngay từ pha kiểm tra kiểu; sau khi vượt qua pha đó, Borrow Checker tiếp tục quét luồng dữ liệu để bảo đảm không có con trỏ mượn chồng chéo (`E0502`), không có biến bất biến bị sửa chui (`E0596`) và không có đường dẫn tệp bị dùng sau khi đã chuyển giao quyền sở hữu (`E0382`).

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ
1. **Kiến trúc lai Bitcask tối ưu cho I/O đĩa**: Biến `100%` thao tác ghi (`set`, `delete`) thành ghi nối đuôi tuần tự không khuếch đại ghi trên SSD/HDD, đồng thời giữ mọi thao tác đọc (`get`) trong đúng `1` lần định vị đĩa (`seek`) nhờ chỉ mục `KeyDir` trên RAM.
2. **Đánh đổi giới hạn RAM**: Bitcask tỏa sáng khi toàn bộ khóa và mục lục `KeyDirEntry` nằm vừa trong RAM (khoảng `92` byte/khóa với khóa `16`B). Khi số khóa vượt ngưỡng RAM (như hàng tỷ khóa), cần chuyển sang B+ Tree hoặc LSM-Tree giữ chỉ mục trên đĩa.
3. **Đóng gói 21-Byte, CRC32 & Phòng thủ OOM**: Mọi bản ghi nhị phân Little-Endian đều mang `crc32_ieee` ở 4 byte đầu để phát hiện hỏng bit cả lúc khởi động (`open`) lẫn lúc truy vấn (`get`), đồng thời phải kiểm tra `flags` và ngưỡng `MAX_KEY_BYTES` / `MAX_VALUE_BYTES` trước khi cấp phát `Vec`.
4. **Độ bền 3 tầng & Phục hồi phân biệt lỗi**: `File::flush()` không đẩy dữ liệu ra khỏi OS Page Cache; phải gọi `sync_data()` (hoặc gom qua `BufWriter` rồi `flush()?` + `sync_data()?` trong `set_batch`). Khi mở lại, chỉ cắt bỏ đuôi bị thiếu byte bằng `set_len` + `sync_all`, tuyệt đối không cắt xóa oan khi sai CRC32 giữa tệp.
5. **Nén gộp nguyên tử & Tệp `.hint` có kiểm chứng thế hệ**: Quy trình chuẩn luôn là *ghi tệp tạm cùng thư mục -> `flush` -> `sync_all` -> đóng handle tệp cũ -> xóa `.hint` cũ -> `rename` -> `sync_parent_dir`*, kèm neo `(data_file_len, prefix_crc)` trong `.hint` để không bao giờ nạp nhầm tọa độ cũ.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Bộ giải mã và kiểm tra khung bản ghi `verify_record_frame`)**:
   Sử dụng các hằng số `RECORD_HEADER_SIZE`, `FLAG_PUT`, `FLAG_TOMBSTONE`, `MAX_KEY_BYTES`, `MAX_VALUE_BYTES` và hàm `crc32_ieee` của crate `ch36`, viết hàm `verify_record_frame(frame: &[u8]) -> io::Result<(u64, u8, String, Vec<u8>)>` giải mã một khung bản ghi nhị phân, kiểm tra biên độ dài chống cấp phát OOM, xác thực `crc32_ieee`, giải mã khóa UTF-8 nghiêm ngặt, và kiểm chứng cả trường hợp hợp lệ, trường hợp lật `1` bit lẫn trường hợp bịa độ dài quá cỡ.

2. **Bài tập 2 (Trung bình — Đường ống cập nhật hàng loạt & Tự động nén theo ngưỡng trên `MiniBitcask`)**:
   Sử dụng `MiniBitcask`, `EngineStats`, `CompactionReport`, `unique_temp_db_path`, và `DbCleanupGuard` của `ch36`, viết hàm `apply_workload_and_maintain(db: &mut MiniBitcask, puts: &[(&str, &str)], deletes: &[&str], min_dead_bytes: u64, min_ratio: f64) -> io::Result<(EngineStats, Option<CompactionReport>)>` thực hiện ghi nhóm lô `puts` qua `set_batch`, xóa các khóa trong `deletes`, trả về thống kê trước khi nén kèm kết quả `compact_if_fragmented(min_dead_bytes, min_ratio)`.

3. **Bài tập 3 (Nâng cao — Quy trình Cứu hộ Đuôi Rách, Nén Gộp & Nhân bản Snapshot có Kiểm chứng `.hint`)**:
   Sử dụng `MiniBitcask`, `RecoveryReport`, `CompactionReport`, `hint_path_for`, `unique_temp_db_path`, và `DbCleanupGuard` của `ch36`, viết hàm `recover_compact_and_clone_snapshot(src_path: &Path, dst_path: &Path, torn_tail: &[u8]) -> io::Result<(RecoveryReport, CompactionReport, Vec<(String, String)>)>` thực hiện trọn chuỗi thao tác sản xuất:
   - Ghi nối `torn_tail` vào cuối `src_path` để giả lập mất điện giữa chừng.
   - Mở `MiniBitcask::open(src_path)` để cắt bỏ đuôi rách và lấy `RecoveryReport`.
   - Gọi `compact()` để thu hồi rác và sinh tệp `.hint` mới, thu về `CompactionReport`.
   - Đóng bản gốc rồi sao chép cả tệp dữ liệu đã nén lẫn tệp `.hint` sang `dst_path` (và `hint_path_for(dst_path)`).
   - Mở `MiniBitcask::open(dst_path)`, khẳng định `recovery_report().loaded_from_hint == true`, và trả về toàn bộ danh sách khóa–giá trị đã sắp xếp qua `scan_prefix("")`.

---

### Gợi ý & Lời giải

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Kiểm tra `frame.len() < RECORD_HEADER_SIZE` trước (`UnexpectedEof`). Trích xuất `expected_crc` từ `frame[0..4]`, `ts` từ `frame[4..12]`, `flags = frame[12]`, `k_len` từ `frame[13..17]`, `v_len` từ `frame[17..21]`. Kiểm tra `flags` thuộc `{FLAG_PUT, FLAG_TOMBSTONE}`, kiểm tra `k_len <= MAX_KEY_BYTES` và `v_len <= MAX_VALUE_BYTES` rồi kiểm tra `RECORD_HEADER_SIZE + k_len + v_len <= frame.len()` trước khi gọi `crc32_ieee(&frame[4..end])`.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
use std::io;

pub fn verify_record_frame(frame: &[u8]) -> io::Result<(u64, u8, String, Vec<u8>)> {
    if frame.len() < RECORD_HEADER_SIZE {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "Khung bản ghi ngắn hơn 21 byte tiêu đề",
        ));
    }
    let expected_crc = u32::from_le_bytes(frame[0..4].try_into().unwrap());
    let timestamp = u64::from_le_bytes(frame[4..12].try_into().unwrap());
    let flags = frame[12];
    if flags != FLAG_PUT && flags != FLAG_TOMBSTONE {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Cờ bản ghi không hợp lệ: 0x{flags:02X}"),
        ));
    }

    let k_len = u32::from_le_bytes(frame[13..17].try_into().unwrap()) as usize;
    let v_len = u32::from_le_bytes(frame[17..21].try_into().unwrap()) as usize;
    if k_len > MAX_KEY_BYTES || v_len > MAX_VALUE_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "Kích thước khóa hoặc giá trị vượt ngưỡng bảo vệ OOM",
        ));
    }

    let end = RECORD_HEADER_SIZE
        .checked_add(k_len)
        .and_then(|s| s.checked_add(v_len))
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "Tràn kích thước khung"))?;
    if frame.len() < end {
        return Err(io::Error::new(
            io::ErrorKind::UnexpectedEof,
            "Khung bản ghi bị cắt cụt phần thân",
        ));
    }

    let actual_crc = crc32_ieee(&frame[4..end]);
    if actual_crc != expected_crc {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("Sai CRC32: kỳ vọng 0x{expected_crc:08X}, tính được 0x{actual_crc:08X}"),
        ));
    }

    let key = std::str::from_utf8(&frame[RECORD_HEADER_SIZE..RECORD_HEADER_SIZE + k_len])
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?
        .to_owned();
    let value = frame[RECORD_HEADER_SIZE + k_len..end].to_vec();
    Ok((timestamp, flags, key, value))
}

fn main() -> io::Result<()> {
    let mut raw = Vec::new();
    let ts = 1_700_000_123u64;
    let key = b"cfg:host";
    let val = b"127.0.0.1";
    let mut meta = Vec::new();
    meta.extend_from_slice(&ts.to_le_bytes());
    meta.push(FLAG_PUT);
    meta.extend_from_slice(&(key.len() as u32).to_le_bytes());
    meta.extend_from_slice(&(val.len() as u32).to_le_bytes());
    meta.extend_from_slice(key);
    meta.extend_from_slice(val);
    raw.extend_from_slice(&crc32_ieee(&meta).to_le_bytes());
    raw.extend_from_slice(&meta);

    let (got_ts, got_flags, got_k, got_v) = verify_record_frame(&raw)?;
    assert_eq!(got_ts, ts);
    assert_eq!(got_flags, FLAG_PUT);
    assert_eq!(got_k, "cfg:host");
    assert_eq!(got_v, b"127.0.0.1");

    // 1. Lật 1 bit trong phần khóa -> InvalidData
    let mut flipped = raw.clone();
    flipped[RECORD_HEADER_SIZE] ^= 0x01;
    assert_eq!(verify_record_frame(&flipped).unwrap_err().kind(), io::ErrorKind::InvalidData);

    // 2. Bịa độ dài value vượt MAX_VALUE_BYTES -> InvalidData không cấp phát RAM
    let mut giant = raw.clone();
    giant[17..21].copy_from_slice(&u32::MAX.to_le_bytes());
    assert_eq!(verify_record_frame(&giant).unwrap_err().kind(), io::ErrorKind::InvalidData);

    println!("Bài tập 1 hoàn tất: kiểm tra CRC32 và chặn OOM thành công!");
    Ok(())
}
```
</details>

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Gọi `db.set_batch(puts)?`, sau đó lặp `for &k in deletes { db.delete(k)?; }`. Lấy ảnh chụp thống kê trước khi nén qua `let before_stats = db.stats();`, rồi gọi `let compacted = db.compact_if_fragmented(min_dead_bytes, min_ratio)?;` và trả về `Ok((before_stats, compacted))`.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
use std::io;

pub fn apply_workload_and_maintain(
    db: &mut MiniBitcask,
    puts: &[(&str, &str)],
    deletes: &[&str],
    min_dead_bytes: u64,
    min_ratio: f64,
) -> io::Result<(EngineStats, Option<CompactionReport>)> {
    db.set_batch(puts)?;
    for &k in deletes {
        db.delete(k)?;
    }
    let stats_before = db.stats();
    let compaction = db.compact_if_fragmented(min_dead_bytes, min_ratio)?;
    Ok((stats_before, compaction))
}

fn main() -> io::Result<()> {
    let guard = DbCleanupGuard::new(unique_temp_db_path("ex2_maintain"));
    let mut db = MiniBitcask::open(guard.path())?;

    let (st1, cmp1) = apply_workload_and_maintain(
        &mut db,
        &[("k1", "v1"), ("k2", "v2"), ("k3", "v3")],
        &[],
        1,
        0.10,
    )?;
    assert_eq!(st1.dead_bytes, 0);
    assert!(cmp1.is_none());

    let (st2, cmp2) = apply_workload_and_maintain(
        &mut db,
        &[("k1", "v1-new"), ("k1", "v1-final")],
        &["k2"],
        50,
        0.30,
    )?;
    assert!(st2.dead_bytes >= 50);
    assert!(cmp2.is_some());
    assert_eq!(db.stats().dead_bytes, 0);
    assert_eq!(db.get("k1")?, Some("v1-final".to_string()));
    assert_eq!(db.get("k2")?, None);
    assert_eq!(db.get("k3")?, Some("v3".to_string()));

    println!("Bài tập 2 hoàn tất: tự động kích hoạt nén gộp thu hồi {} B!", cmp2.unwrap().reclaimed_bytes);
    Ok(())
}
```
</details>

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Mở tệp thô `src_path` bằng `OpenOptions::new().write(true).open(src_path)?`, seek tới `End(0)` để ghi `torn_tail`, rồi `drop` tệp thô đó trước khi gọi `MiniBitcask::open(src_path)?`. Sau `compact()`, nhớ `drop(db)` để bảo đảm handle trên `src_path` đã đóng hẳn rồi mới dùng `fs::copy` sao chép cả `src_path` lẫn `hint_path_for(src_path)` sang đích.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
use std::fs::{self, OpenOptions};
use std::io::{self, Seek, SeekFrom, Write};
use std::path::Path;

pub fn recover_compact_and_clone_snapshot(
    src_path: &Path,
    dst_path: &Path,
    torn_tail: &[u8],
) -> io::Result<(RecoveryReport, CompactionReport, Vec<(String, String)>)> {
    if !torn_tail.is_empty() {
        let mut raw = OpenOptions::new().write(true).open(src_path)?;
        raw.seek(SeekFrom::End(0))?;
        raw.write_all(torn_tail)?;
        raw.sync_data()?;
    }

    let recovery;
    let compaction;
    {
        let mut src_db = MiniBitcask::open(src_path)?;
        recovery = src_db.recovery_report().clone();
        compaction = src_db.compact()?;
    }

    fs::copy(src_path, dst_path)?;
    let src_hint = hint_path_for(src_path);
    let dst_hint = hint_path_for(dst_path);
    if src_hint.exists() {
        fs::copy(&src_hint, &dst_hint)?;
    }

    let mut clone_db = MiniBitcask::open(dst_path)?;
    assert!(clone_db.recovery_report().loaded_from_hint);
    let snapshot = clone_db.scan_prefix("")?;
    Ok((recovery, compaction, snapshot))
}

fn main() -> io::Result<()> {
    let src_guard = DbCleanupGuard::new(unique_temp_db_path("ex3_src"));
    let dst_guard = DbCleanupGuard::new(unique_temp_db_path("ex3_dst"));

    {
        let mut db = MiniBitcask::open(src_guard.path())?;
        db.set_batch(&[("b", "2"), ("a", "1"), ("c", "3")])?;
        db.set("a", "1-updated")?;
        db.delete("c")?;
    }

    let (rec, cmp, rows) = recover_compact_and_clone_snapshot(
        src_guard.path(),
        dst_guard.path(),
        &[0xDE, 0xAD, 0xBE, 0xEF, 0x09],
    )?;

    assert_eq!(rec.truncated_tail_bytes, 5);
    assert!(cmp.reclaimed_bytes > 0);
    assert_eq!(
        rows,
        vec![
            ("a".to_string(), "1-updated".to_string()),
            ("b".to_string(), "2".to_string()),
        ]
    );
    println!("Bài tập 3 hoàn tất: cắt {}B rách, thu hồi {}B và clone snapshot hint thành công!",
        rec.truncated_tail_bytes, cmp.reclaimed_bytes);
    Ok(())
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Andy Pavlo — *CMU 15-445/645: Database Systems* (Carnegie Mellon University): Slotted-Page, Buffer Pool, B+ Tree, WAL & MVCC.
2. Martin Kleppmann — *Designing Data-Intensive Applications (DDIA)* (O'Reilly, 2017): Ch. 3 (Storage & Retrieval) & Ch. 7 (Transactions & MVCC).
3. Patrick O'Neil et al. — *The Log-Structured Merge-Tree (LSM-Tree)* (Acta Informatica, 1996) & Justin Sheehy, David Smith — *Bitcask: A Log-Structured Hash Table* (Basho, 2010).
