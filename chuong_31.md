# Chương 31: Cơ chế lưu trữ đĩa cứng & Thao tác vào ra tệp nhị phân (Disk Storage & File I/O Mechanics)

## Giới thiệu & Mục tiêu học tập

Chào mừng bạn bước sang **Chủ đề 6: Kiến trúc & Thiết kế Cơ sở Dữ liệu trong Rust (Database Internals & Design)**! Trong năm chủ đề đầu tiên, từ ngăn xếp, vùng nhớ tự do [Chương 05](./chuong_05.md) đến mảng liên tiếp, cây nhị phân và bảng băm ở [Chương 26](./chuong_26.md)–[Chương 30](./chuong_30.md), toàn bộ dữ liệu đều cư trú trên **RAM (Random Access Memory)**. RAM cho phép CPU truy cập chỉ trong vài chục nano-giây, nhưng mang một khuyết tật vật lý không thể sửa bằng thuật toán: toàn bộ điện tích trong tụ điện DRAM sẽ xóa trắng chỉ vài mili-giây sau khi máy chủ mất điện (*volatile memory*).

Trong vận hành hệ thống thực tế, hai nhóm sự cố nghiêm trọng nhất ở tầng lưu trữ thường không đến từ thuật toán phức tạp, mà xuất phát từ những ngộ nhận về cơ chế vào/ra tệp tin của hệ điều hành và phần cứng đĩa. Thứ nhất là **ảo tưởng về tính bền vững (Durability Illusion)**: dịch vụ trả mã `200 OK` cho khách hàng ngay sau khi `File::write_all` và `flush()` trả về thành công, nhưng khi sự cố mất điện xảy ra vài giây sau đó, hàng nghìn giao dịch gần nhất bốc hơi hoàn toàn vì dữ liệu mới nằm trong **bộ nhớ đệm trang (*page cache*)** trên RAM của nhân hệ điều hành chứ chưa hề chạm tới đĩa vật lý. Thứ hai là **hỏng cấu trúc âm thầm do ghi rách (*torn write*) và cắt cụt ép kiểu**: khi nguồn điện sập đúng lúc đang ghi một bản ghi dài qua ranh giới `512` byte hoặc `4 KB` của sector đĩa, phần đầu bản ghi có thể đã xuống flash trong khi phần đuôi chưa kịp ghi; nếu không có khung kiểm tra tổng **CRC32** và giới hạn độ dài hợp lý, lần khởi động lại tiếp theo có thể đọc nhầm trường độ dài rác thành hàng gigabyte rồi kích hoạt cấp phát tràn bộ nhớ (*OOM panic*), hoặc tệ hơn nữa là trả về dữ liệu sai lệch âm thầm.

Chương này kết nối trực tiếp hiểu biết về phần cứng, thứ tự byte (*Endianness*), UTF-8 và căn chỉnh bộ nhớ từ [Chương 01](./chuong_01.md), kỹ thuật `std::io` đệm từ [Chương 05](./chuong_05.md), vòng đời tài nguyên RAII từ [Chương 06](./chuong_06.md) và xử lý lỗi bằng `Result` tại [Chương 11](./chuong_11.md) để đặt nền móng cho toàn bộ [Chương 32](./chuong_32.md)–[Chương 36](./chuong_36.md) (Slotted-Page, Buffer Pool, B+Tree, WAL, MVCC và Mini-Bitcask; tra cứu thuật ngữ tại [Bảng thuật ngữ](./GLOSSARY.md)).

Mục tiêu học tập của chương này:
- Phân tích chênh lệch độ trễ giữa thanh ghi CPU, RAM, page cache và đĩa SSD/HDD.
- Giải thích vì sao ghi tuần tự vượt trội ghi ngẫu nhiên trên cả đĩa cơ lẫn flash NAND.
- Thiết kế định dạng nhị phân Little-Endian nén chặt, loại bỏ padding và lỗi cắt cụt độ dài.
- Làm chủ vòng đời tệp qua `OpenOptions`, `Seek`, `BufReader`, `BufWriter`, `sync_data` và `sync_all`.
- Xây dựng kho bản ghi chống ghi rách bằng CRC32, khôi phục đuôi tệp và thay thế nguyên tử.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Hãy hình dung một **văn phòng giao dịch kho bạc có ba tầng lưu trữ và quy trình đóng dấu biên nhận**, phản ánh chính xác con đường một byte dữ liệu đi từ chương trình Rust xuống đến ô nhớ vật lý trên đĩa cứng:

```text
┌────────────────────────────────────────────────────────────────────────────────────────┐
│         BA TẦNG LƯU TRỮ & ĐƯỜNG ỐNG ĐỘ BỀN: TỪ BÀN LÀM VIỆC TỚI KÉT SẮT TẦNG HẦM       │
├──────────────────────────────┬──────────────────────────────┬──────────────────────────┤
│ [1] KHAY NHÁP TRÊN BÀN       │ [2] QUẦY LƯU TRỮ TẠM CỦA TÒA │ [3] KÉT SẮT TẦNG HẦM     │
│     (User-Space BufWriter)   │   NHÀ (OS Kernel Page Cache) │     (NVMe SSD / HDD)     │
│                              │                              │                          │
│ - Nằm trong RAM tiến trình   │ - Vẫn nằm trong RAM của OS   │ - Bộ nhớ không bay hơi   │
│ - Gom 200 phiếu nhỏ vào 1    │ - Tiến trình chết -> OS vẫn  │ - Mất điện vẫn còn nguyên│
│   túi kẹp (8 KB) để chỉ đi   │   giữ giúp và ghi ngầm sau   │ - Cần chữ ký xác nhận    │
│   ra quầy đúng 1 lần         │ - MẤT ĐIỆN -> BAY SẠCH!      │   `sync_data`/`sync_all` │
├──────────────────────────────┴──────────────────────────────┴──────────────────────────┤
│ SO SÁNH GHI TUẦN TỰ VS GHI NGẪU NHIÊN TRONG SỔ CÁI                                     │
│                                                                                        │
│  Ghi tuần tự (Sequential Append):  [Dòng 1][Dòng 2][Dòng 3][Dòng 4] -> Viết nối tiếp!  │
│  Ghi ngẫu nhiên (Random Seek):     [Trang 1] ──nhảy──► [Trang 50] ──nhảy──► [Trang 12] │
└────────────────────────────────────────────────────────────────────────────────────────┘
```

- **Bàn làm việc cá nhân (`BufWriter` / RAM tiến trình) khác hoàn toàn két sắt tầng hầm (SSD/HDD)**: Khi bạn viết ghi chú bằng bút chì ngay trên bàn làm việc, thao tác chỉ tốn tích tắc, nhưng chỉ cần bạn đóng tập hồ sơ sai cách hoặc cúp điện tòa nhà, mọi thứ trên bàn đều mất. Tương tự, bộ đệm người dùng `BufWriter` gom hàng trăm lệnh `write_all` nhỏ thành một bó duy nhất trước khi trao qua cửa sổ giao dịch nhân hệ điều hành (*system call*).
- **Quầy lưu trữ tạm của nhân hệ điều hành (*OS Page Cache*) là điểm gây hiểu lầm lớn nhất**: Khi bạn gọi `flush()` trên `BufWriter`, bạn mới chỉ đưa tập phiếu từ bàn riêng của mình ra **quầy tiếp nhận trung gian** của nhân Linux/Windows/macOS. Nếu tiến trình Rust của bạn gặp sự cố và tắt ngay sau đó nhưng hệ điều hành vẫn chạy bình thường, nhân hệ điều hành vẫn còn bản sao trong quầy và sẽ chép dần xuống tầng hầm sau vài giây. Nhưng nếu cả tòa nhà **mất điện đột ngột**, quầy tiếp nhận trên RAM cũng trống trơn y hệt bàn làm việc của bạn! Chỉ khi bạn yêu cầu bảo vệ mang tập hồ sơ đi thang máy xuống **két sắt tầng hầm** và trả về tờ biên nhận đã khóa chốt (`File::sync_data` hoặc `File::sync_all`), dữ liệu mới thực sự đạt trạng thái bền vững (*durability*).
- **Chép nối đuôi sổ cái (*Sequential Append*) vs nhảy trang sửa lặt vặt (*Random I/O*)**: Nếu thủ quỹ chỉ cần viết nối tiếp từ dòng này sang dòng kế tiếp trên một trang sổ cái đang mở sẵn, ngòi bút chạy liên tục không bao giờ nhấc lên. Ngược lại, nếu mỗi giao dịch bắt nhân viên chạy đi mở một cuốn sổ khác nhau ở trang `50`, quay lại trang `12`, rồi nhảy sang trang `800`, phần lớn thời gian trong ngày bị đốt sạch vào việc đi lại và tìm trang — đó là lý do mọi hệ quản trị cơ sở dữ liệu hiện đại từ PostgreSQL đến RocksDB đều thiết kế đường ghi nóng đi theo lối **ghi nối tuần tự** trước hết.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Phân tầng lưu trữ phần cứng, Page Cache & Vật lý của I/O Tuần tự vs Ngẫu nhiên

Để hiểu vì sao một hệ thống cơ sở dữ liệu được thiết kế xoay quanh từng thao tác đọc/ghi đĩa, ta cần đặt thang đo thời gian phần cứng lên bàn cân thực tế thay vì coi mọi lệnh truy cập dữ liệu đều ngang hàng nhau. Nếu coi `1` chu kỳ truy cập bộ nhớ đệm **L1 Cache** của CPU (~`1` nano-giây) tương đương với `1` giây ngoài đời thực, thì thang đo độ trễ của các tầng lưu trữ sẽ giãn rộng tới mức đáng kinh ngạc:

| Tầng lưu trữ | Độ trễ phần cứng thực tế | Tương đương nếu `1 ns = 1 giây` | Tính bền vững khi mất điện |
|---|---|---|---|
| **Thanh ghi CPU** | ~`0.3` ns | ~`0.3` giây | Bay hơi hoàn toàn |
| **Bộ nhớ đệm L1 / L2 / L3** | `1` – `15` ns | `1` – `15` giây | Bay hơi hoàn toàn |
| **RAM chính (DRAM)** | `60` – `100` ns | ~`1.5` phút | Bay hơi hoàn toàn |
| **NVMe SSD (đọc/ghi 4 KB)** | `20` – `100` µs (`20.000` – `100.000` ns) | ~`6` – `28` giờ | Bền vững (NAND Flash) |
| **SATA SSD (đọc/ghi 4 KB)** | `100` – `300` µs | ~`1` – `3.5` ngày | Bền vững (NAND Flash) |
| **HDD cơ học (Seek ngẫu nhiên)** | `5` – `12` ms (`5.000.000` – `12.000.000` ns) | ~`2` – `4.5` tháng | Bền vững (Đĩa từ) |

Khoảng cách chênh lệch lên tới **năm đến bảy bậc độ lớn** giữa RAM và thiết bị lưu trữ giải thích hai nguyên tắc sống còn trong kỹ nghệ lưu trữ. Nguyên tắc thứ nhất: mọi cấu trúc dữ liệu hiệu năng cao đều phải giảm thiểu số lần chạm đĩa vật lý thông qua tổ chức trang liên tiếp và bộ nhớ đệm (như ta sẽ học ở [Chương 32](./chuong_32.md)). Nguyên tắc thứ hai: ngay cả trên cùng một ổ đĩa, **chế độ truy cập tuần tự (*Sequential I/O*)** và **chế độ truy cập ngẫu nhiên (*Random I/O*)** cho ra thông lượng cách biệt hàng chục đến hàng trăm lần, vì bản chất vật lý của cả ổ cứng cơ HDD lẫn ổ cứng thể rắn SSD đều không ưa các bước nhảy rải rác.

Trên **ổ cứng cơ học (HDD)**, dữ liệu nằm trên các rãnh tròn đồng tâm (*tracks*) của các phiến đĩa từ quay liên tục ở tốc độ `5.400` đến `7.200` vòng/phút. Mỗi khi bạn gọi `seek()` tới một vị trí ngẫu nhiên và đọc/ghi một bản ghi nhỏ, ổ đĩa phải gánh hai chi phí cơ học nặng nề: thời gian di chuyển tay đọc (*seek time*, thường `4`–`8` ms) để đưa đầu từ vào đúng rãnh, cộng thêm độ trễ xoay (*rotational latency*, trung bình nửa vòng quay mất khoảng `4.1` ms ở `7.200` RPM) chờ đúng khu vực (*sector*) lướt qua bên dưới đầu từ. Trong gần `10` mili-giây chờ cơ khí đó, một CPU hiện đại chạy ở `3 GHz` đã có thể thực thi hàng chục triệu phép tính! Ngược lại, khi ghi tuần tự nối tiếp vào cuối tệp, đầu từ giữ nguyên trên đường rãnh hiện tại và đổ hàng trăm megabyte mỗi giây mà gần như không phải trả phí định vị lại.

Nhiều lập trình viên cho rằng khi chuyển sang **NVMe SSD** không còn bộ phận cơ khí chuyển động, thì ghi ngẫu nhiên và ghi tuần tự sẽ nhanh như nhau. Đây là một ngộ nhận tai hại về phần cứng flash NAND. Chip nhớ NAND hoạt động theo hai đơn vị bất đối xứng:
1. **Đơn vị đọc/ghi là Trang Flash (*NAND Page*, thường `4 KB` đến `16 KB`)**, nhưng **đơn vị xóa là Khối Xóa (*Erase Block*, thường `128 KB` đến vài Megabyte)**. NAND Flash không thể ghi đè trực tiếp một byte từ `0` lên `1` hay từ `1` xuống `0` tại chỗ: muốn tái sử dụng một ô đã có dữ liệu, bộ điều khiển phải xóa sạch cả một *Erase Block* lớn trước.
2. **Tầng dịch Flash (*FTL — Flash Translation Layer*) & Khuếch đại ghi (*Write Amplification*)**: Khi chương trình của bạn liên tục nhảy ngẫu nhiên để sửa đè những bản ghi `32` byte nằm rải rác trên tệp, SSD không thể sửa `32` byte tại chỗ. Bộ điều khiển FTL buộc phải tìm trang trống mới để ghi cả trang `4 KB`/`16 KB` mới, đánh dấu trang cũ là rác, rồi chạy tiến trình thu gom rác (*Garbage Collection*) ngầm để gom các trang còn sống từ nhiều khối rải rác sang khối mới và xóa nguyên khối cũ. Điều này vừa làm sụt giảm mạnh băng thông IOPS, vừa tăng hệ số **khuếch đại ghi (*WAF — Write Amplification Factor*)** — ghi `1` byte từ phần mềm nhưng phần cứng phải di dời hàng chục KB, làm mài mòn nhanh tuổi thọ chip flash.

Chính vì vậy, ghi nối đuôi tuần tự (*Sequential Append*) cho phép FTL xếp đầy các trang liên tiếp vào cùng một *Erase Block* sạch sẽ với WAF gần bằng `1`, đạt tốc độ hàng gigabyte/giây trên NVMe SSD và gần như triệt tiêu chuyển động tay đọc trên HDD. Toàn bộ thiết kế nhật ký **WAL** và cây **LSM-Tree** ở [Chương 34](./chuong_34.md) đều bắt nguồn từ định luật vật lý này.

### 2. Đường ống Ghi 3 Tầng: User Buffer → OS Page Cache → Thiết bị Vật lý

Một trong những sai lầm đắt giá nhất khi lập trình I/O bằng Rust là đánh đồng `write_all()` hoặc `flush()` với việc dữ liệu đã nằm an toàn trên ổ cứng. Trên hệ điều hành hiện đại (Linux, macOS, Windows), dữ liệu phải vượt qua **ba tầng độc lập** trước khi trở nên miễn nhiễm với sự cố mất điện:

```text
  TIẾN TRÌNH RUST (User Space)            NHÂN HỆ ĐIỀU HÀNH (Kernel)          PHẦN CỨNG LƯU TRỮ
┌──────────────────────────────┐        ┌───────────────────────────┐         ┌─────────────────────┐
│ BufWriter<File> (8 KB RAM)   │        │ OS Page Cache (RAM Nhân)  │         │ Bộ điều khiển SSD / │
│                              │        │                           │         │ Đĩa từ HDD          │
│ writer.write_all(&frame) ────┼───────►│ Trang nhớ bẩn (Dirty)     │         │                     │
│   (tràn 8KB hoặc gọi flush)  │syscall │                           │         │                     │
│                              │write() │   [NẾU MẤT ĐIỆN LÚC NÀY   │         │                     │
│ File::flush() -> KHÔNG LÀM   │        │    DỮ LIỆU SẼ BỐC HƠI!]   │         │                     │
│ GÌ CẢ (File trần không đệm)  │        │                           │         │                     │
│                              │        │ file.sync_data()          │fdatasync│                     │
│                              │───────►│   (flush Kernel -> SSD)   ├────────►│ NAND Flash / Platter│
│                              │        │ file.sync_all()           │fsync    │ (+ siêu dữ liệu)    │
└──────────────────────────────┘        └───────────────────────────┘         └─────────────────────┘
```

Hãy bóc tách chính xác trách nhiệm của từng phương thức trong `std::io::Write` và `std::fs::File`:

1. **`BufWriter::write_all()`**: Sao chép byte vào mảng bộ đệm `8 KB` nằm ngay trên Heap của tiến trình Rust. Nếu bộ đệm chưa đầy, thậm chí **không có lời gọi hệ thống (*syscall*) nào được gửi xuống nhân hệ điều hành**. Nếu tiến trình bị `SIGKILL` hoặc `panic!` hủy ngang mà chưa `flush()`, dữ liệu vẫn kẹt trong RAM tiến trình và mất trắng.
2. **`Write::flush()`**: Chỉ đẩy phần byte còn đọng trong bộ đệm phía người dùng (*user-space buffer*) xuống **Page Cache của nhân hệ điều hành** thông qua syscall `write()`. Đặc biệt chú ý một sự thật hay bị hiểu sai: với đối tượng `std::fs::File` trần (không bọc trong `BufWriter`), phương thức `File::flush()` là một **hàm rỗng (*no-op*) trả về `Ok(())` ngay lập tức**, bởi bản thân `File` không sở hữu bộ đệm phía người dùng nào cả! Do đó, gọi `file.flush()` sau `file.write_all()` hoàn toàn không đẩy dữ liệu ra khỏi RAM của hệ điều hành.
3. **Tại sao nhân hệ điều hành lại giữ dữ liệu ở Page Cache?** Vì hiệu năng tổng thể của cả máy tính! Khi bạn ghi một bản ghi `40` byte, nhân OS đánh dấu trang RAM `4 KB` tương ứng là "trang bẩn" (*dirty page*) và lập tức trả về `Ok` cho chương trình Rust để bạn chạy tiếp, còn việc đẩy các trang bẩn xuống đĩa sẽ được luồng nhân chạy nền (như `pdflush`/`kworker` trên Linux) gom lại xử lý sau vài giây hoặc vài chục giây. Cơ chế này giúp ứng dụng văn phòng mượt mà, nhưng với cơ sở dữ liệu thì đây là một quả bom nổ chậm nếu không có lệnh đồng bộ tường minh.
4. **`File::sync_data()` (`fdatasync`) vs `File::sync_all()` (`fsync`)**:
   - **`File::sync_data()`** ra lệnh cho nhân hệ điều hành đẩy toàn bộ **dữ liệu nội dung đã sửa** của tệp xuống thiết bị lưu trữ vật lý và chỉ ép ghi kèm phần siêu dữ liệu (*metadata*) tối thiểu bắt buộc để đọc lại được dữ liệu đó (ví dụ như kích thước tệp vừa tăng lên sau khi nối đuôi). Nhờ bỏ qua việc cập nhật dấu thời gian truy cập hay chỉnh sửa không cần thiết, `sync_data()` thường nhanh hơn khi ghi nối đuôi kích thước có sẵn hoặc cập nhật tại chỗ.
   - **`File::sync_all()`** ép đẩy cả nội dung dữ liệu **lẫn toàn bộ siêu dữ liệu inode** xuống đĩa vật lý. Bạn nên dùng `sync_all()` khi vừa thay đổi cấu trúc tệp quan trọng (như khởi tạo tiêu đề tệp mới hoặc cắt ngắn tệp bằng `set_len()` lúc khôi phục sau sự cố). Trên macOS, thư viện chuẩn Rust thậm chí chú ý tới cờ `F_FULLFSYNC` ở tầng hệ thống để bảo đảm dữ liệu vượt qua cả bộ đệm ghi bay hơi bên trong bộ điều khiển ổ đĩa (tùy cấu hình phần cứng/OS).
5. **Bẫy siêu dữ liệu thư mục (*Parent Directory Sync*)**: Một chi tiết tinh tế mà ngay cả kỹ sư dày dạn cũng dễ quên trên hệ thống tệp POSIX (ext4, XFS, APFS): `file.sync_all()` bảo đảm nội dung và inode của tệp đó đã xuống đĩa, nhưng **không bảo đảm mục lục thư mục (*directory entry*) ánh xạ tên `"records.bin"` sang số inode đó đã xuống đĩa**! Nếu bạn vừa tạo một tệp hoàn toàn mới hoặc vừa gọi `fs::rename("tmp", "records.bin")` để thay thế tệp cũ, bạn cần mở thư mục cha và gọi `sync_all()` lên handle thư mục đó (trên Unix; còn trên Windows hệ điều hành không cho mở thư mục bằng `File::open` theo cách đó và cơ chế giao dịch tên tệp hoạt động khác) thì tên tệp mới thực sự an toàn trước sự cố mất điện ngay sau khi tạo hoặc đổi tên.

Dĩ nhiên, cái giá của `sync_data()` / `sync_all()` rất đắt: từ vài chục micro-giây trên NVMe SSD cấp doanh nghiệp có tụ điện dự phòng (*power-loss protection capacitor*) cho đến hàng mili-giây trên ổ đĩa tiêu dùng không có tụ điện (thậm chí chỉ đạt vài trăm `fsync/giây`). Vì vậy, khi cần chèn hàng loạt bản ghi như hàm `append_batch` trong crate `ch31`, kỹ thuật **gom nhóm đồng bộ (*Group Sync*)** — đẩy toàn bộ bó bản ghi qua `BufWriter` rồi gọi `sync_data()` đúng một lần cho cả bó — cho phép nhân thông lượng ghi bền vững lên gấp hàng chục đến hàng trăm lần.

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Giả sử một tiến trình Rust mở `let mut w = BufWriter::new(File::create("tx.log")?);` và thực hiện hai lệnh `w.write_all(b"TX-1")?;` rồi `w.flush()?;`. Đúng `1` mili-giây sau khi `flush()` trả về `Ok(())`, hãy dự đoán điều gì xảy ra với chuỗi `"TX-1"` trong hai kịch bản độc lập sau:

1. **Kịch bản A**: Tiến trình Rust bị hủy cưỡng bức ngay lập tức (`std::process::abort()` hoặc `kill -9`), nhưng máy chủ vẫn còn điện.
2. **Kịch bản B**: Nguồn điện máy chủ bị ngắt đột ngột ngay lúc đó.

- **Phân tích**:
  1. **Trong Kịch bản A**: Chuỗi `"TX-1"` **nhiều khả năng vẫn sống sót**. Lời gọi `w.flush()` đã hoàn thành syscall `write()` đẩy `4` byte từ bộ đệm người dùng của `BufWriter` sang **OS Page Cache** trong RAM của nhân hệ điều hành. Vì nhân hệ điều hành không bị chết cùng tiến trình, nhân vẫn tiếp tục giữ trang nhớ bẩn đó và xả dần xuống đĩa cứng trong nền.
  2. **Trong Kịch bản B**: Chuỗi `"TX-1"` **có nguy cơ cao bị mất hoàn toàn**. Vì chưa hề có lệnh `sync_data()` hay `sync_all()`, dữ liệu mới chỉ nằm trong Page Cache (RAM) chứ chưa bắt buộc phải ghi xong xuống NAND Flash hoặc phiến đĩa từ. Để chịu được Kịch bản B, bạn bắt buộc phải gọi `w.get_ref().sync_data()?` (hoặc lấy file qua `into_inner()?.sync_data()?`) **sau** khi `w.flush()?`.
</details>

### 3. Tuần tự hóa Nhị phân vs Văn bản, Bố cục RAM (`size_of`) & Endianness

Tại sao mọi cơ sở dữ liệu nhị phân đều từ chối lưu trực tiếp JSON hoặc CSV trên đường dẫn lưu trữ cốt lõi? Hãy đối chiếu cùng một bản ghi `UserRecord { id: 0x0102_0304, age: 25, full_name: "Alice" }` dưới ba góc nhìn: chuỗi văn bản JSON, đối tượng nằm trong RAM của Rust, và định dạng nhị phân nén chặt trên đĩa.

```text
[A] ĐỊNH DẠNG JSON VĂN BẢN (~47 byte)
    {"id":16909060,"age":25,"full_name":"Alice"}
    -> Tốn >3.9x dung lượng, CPU phải quét từng ký tự ASCII, tách ngoặc kép, parse hệ thập phân!

[B] BỐ CỤC TRONG RAM RUST 64-BIT (`size_of::<UserRecord>() = 32 B` trên Stack + Heap)
    STACK (`UserRecord`):
    ┌─────────────────────────────────────────────────────────────────────────────────┐
    │ full_name: String (24 B) │ id (4 B) │ age (1B) │ PAD (3B) │          │          │
    │ ptr (8B) | len (8B) | cap│ 04 03 02 │   0x19   │ ?? ?? ?? │  (Tổng: 32 byte!)   │
    └────┬─────────────────────┴──────────┴──────────┴──────────┴──────────┴──────────┘
         │  TRỎ TỚI ĐỊA CHỈ HEAP ĐỘNG (chỉ hợp lệ trong tiến trình hiện tại!)
         ▼
    HEAP: ['A', 'l', 'i', 'c', 'e'] (5+ byte trên Heap; nếu ghi thẳng `ptr` xuống đĩa = VÔ NGHĨA!)

[C] ĐỊNH DẠNG NHỊ PHÂN NÉN CHẶT TRÊN ĐĨA (`UserRecord::serialize()` = ĐÚNG 12 byte!)
    ┌─────────────────┬─────────┬─────────────────┬─────────────────────────┐
    │ id: u32 LE (4B) │ age(1B) │ name_len: u16LE │ full_name UTF-8 (5B)    │
    │ 04 03 02 01     │ 19      │ 05 00           │ 41 6C 69 63 65          │
    └─────────────────┴─────────┴─────────────────┴─────────────────────────┘
      0..4              4         5..7              7..12   (Tiết kiệm ~74% so với JSON!)
```

Quan sát sơ đồ `[B]` và `[C]`, bạn sẽ thấy ba lý do tuyệt đối **cấm** dùng kỹ thuật ghi thẳng vùng nhớ RAM của `struct` Rust xuống đĩa (như thói quen `fwrite(&record, sizeof(record), 1, fp)` cực kỳ nguy hiểm ở ngôn ngữ C):

1. **Con trỏ gián tiếp (*Pointer Indirection*)**: Trường `full_name: String` bên trong RAM thực chất chỉ giữ **địa chỉ bộ nhớ ảo** (`ptr`), độ dài (`len`), và sức chứa (`cap`) chiếm `24` byte trên máy `64-bit`. Nếu bạn chép nguyên `32` byte của `UserRecord` xuống đĩa, thứ bạn lưu được chỉ là một con số địa chỉ RAM vô nghĩa; khi tắt máy bật lại, địa chỉ `0x6000_...` đó không còn trỏ tới `"Alice"` nữa mà gây ra lỗi truy cập vùng nhớ rác ngay lập tức!
2. **Phần đệm căn chỉnh (*Alignment Padding*) và Bố cục tự do `#[repr(Rust)]`**: Như đã học ở [Chương 01](./chuong_01.md), trình biên dịch Rust mặc định giữ quyền sắp xếp lại thứ tự các trường và chèn thêm các byte đệm chưa khởi tạo (*padding bytes*) để giữ các trường `u64`/`u32`/`usize` nằm trên địa chỉ chia hết cho bội số căn chỉnh của CPU. Ngay cả với một `struct` toàn kiểu nguyên thủy không có `String` như `struct Product { id: u64, price_cents: u64, in_stock: bool }`, kích thước trong RAM lên tới **`24` byte** (`8 + 8 + 1 + 7` byte đệm cuối), trong khi bố cục đóng gói trên đĩa chỉ cần đúng **`17` byte**. Hơn nữa, `#[repr(Rust)]` không cam kết giữ nguyên bố cục qua các phiên bản trình biên dịch khác nhau!
3. **Thứ tự byte (*Endianness*) và Kiểm soát an toàn kiểu số**: Trên các CPU phổ biến hiện nay (x86-64, Apple Silicon ARM64), bộ nhớ sử dụng **Little-Endian** — byte có trọng số nhỏ nhất (*LSB*) đứng trước tại địa chỉ thấp (`0x0102_0304` lưu thành `[0x04, 0x03, 0x02, 0x01]`). Tuy nhiên, để tệp dữ liệu nhị phân có thể đọc đồng nhất bất kể được tạo ra trên chip Little-Endian hay Big-Endian (hoặc chuẩn mạng TCP/IP), mọi trường số nhiều hơn 1 byte trên đĩa **bắt buộc** phải mã hóa và giải mã tường minh qua `.to_le_bytes()` và `from_le_bytes()`.

Cùng với quy tắc Little-Endian, quá trình tuần tự hóa và giải mã nhị phân đòi hỏi hai hàng rào phòng thủ nghiêm ngặt:
- **Không bao giờ dùng `as u16` để nén độ dài chuỗi**: Nếu trường độ dài tên chỉ rộng `2` byte (`u16`, tối đa $2^{16} - 1 = 65.535$ byte) mà ai đó truyền một chuỗi dài `65.540` byte, phép ép kiểu thô `len as u16` sẽ âm thầm cắt bỏ các bit cao, biến `65.540` thành `4`! Khi đó, chương trình ghi đủ `65.540` byte nội dung xuống đĩa nhưng lại ghi tiền tố độ dài là `4`, khiến bộ giải mã đọc sai toàn bộ phần tệp phía sau. Dùng **`u16::try_from(name_bytes.len())`** từ chối lỗi ngay từ đầu với `ErrorKind::InvalidInput` trước khi chạm tới đĩa.
- **Kiểm chứng nghiêm ngặt đầu vào khi giải mã**: Khi đọc từ đĩa lên, không bao giờ giả định byte trên đĩa là sạch. Cần kiểm tra đủ độ dài tối thiểu phần đầu (`7` byte), kiểm tra `total_size` không vượt quá độ dài lát cắt hiện có (`UnexpectedEof`), xác thực chuỗi tên bằng `std::str::from_utf8` (`InvalidData` nếu gặp byte UTF-8 hỏng), và với các trường `bool` hay `enum` trạng thái phải khớp tường minh từng giá trị (`0 => false, 1 => true, _ => Err(...)`) thay vì coi mọi byte khác `0` là `true`.

### 4. Định khung Bản ghi (Framing), Tiêu đề Ma thuật `LR31`, Checksum CRC32 & Khôi phục Đuôi Ghi Rách

Biết cách chuyển một `UserRecord` thành mảng byte `[u8]` mới giải quyết được một nửa bài toán. Nếu ghi trần hàng loạt lát cắt `UserRecord` nối tiếp nhau vào tệp mà không có lớp vỏ bọc (**Framing**), bạn sẽ ngay lập tức vấp phải ba thảm họa vận hành thực tế:

1. **Nhầm lẫn định dạng tệp**: Người dùng lỡ truyền nhầm đường dẫn một tệp ảnh `.png` hay một tệp cấu hình `.toml` vào `BinaryStore::open`. Nếu không có **Nhãn ma thuật (*Magic Bytes*)** và **Phiên bản (*Version*)** ở đầu tệp, kho lưu trữ sẽ cố giải mã byte ngẫu nhiên như bản ghi đầu tiên.
2. **Hỏng dữ liệu âm thầm (*Silent Bit Rot*) và Ghi rách (*Torn Write*)**: Giả sử một bản ghi dài `200` byte đang được ghi xuống ổ đĩa qua hai block hoặc bị ngắt điện đúng lúc mới xuống được `120` byte đầu; hoặc một bit trên đĩa từ/flash bị lật sau nhiều năm lưu trữ. Nếu không có tổng kiểm tra **CRC32**, một bit bị lật trong trường `age` (`25` biến thành `24`) hay trong chuỗi tên sẽ không bao giờ bị phát hiện — hệ thống vẫn trả về dữ liệu sai cho ứng dụng!
3. **Bẫy cấp phát tràn bộ nhớ (*OOM Allocation Bomb*)**: Nếu `4` byte độ dài khung trên đĩa bị hỏng thành `0x7FFF_FFFF` (`~2 GB`) và mã đọc ngay lập tức gọi `vec![0u8; payload_len]`, tiến trình sẽ sập ngay vì hết RAM chỉ vì một lỗi bit đơn lẻ trên đĩa!

Để giải quyết triệt để ba vấn đề trên, kho lưu trữ `BinaryStore` trong crate `ch31` áp dụng bố cục **tệp có tiêu đề + khung bản ghi có checksum CRC32**:

```text
BỐ CỤC TỆP NHỊ PHÂN HOÀN CHỈNH (`BinaryStore` — Định dạng `LR31`)

[TIÊU ĐỀ TỆP: 8 BYTE CỐ ĐỊNH TẠI OFFSET 0..8]
┌──────────────────┬──────────────────┬──────────────────┐
│ Magic: "LR31"    │ Version: u16 LE  │ Flags: u16 LE    │
│ 4B (4C 52 33 31) │ 2B (01 00)       │ 2B (00 00)       │
└──────────────────┴──────────────────┴──────────────────┘

[MỖI KHUNG BẢN GHI NỐI TIẾP TỪ OFFSET 8 TRỞ ĐI]
┌───────────┬──────────────────┬───────────────────────────────────┬──────────────────┐
│ Status    │ Payload Len      │ Payload (UserRecord::serialize)   │ Trailer Checksum │
│ 1 byte    │ 4 bytes (u32 LE) │ N bytes (7 <= N <= 65.542)        │ 4 bytes (CRC32)  │
│ (0x01)    │                  │ [id:4B][age:1B][nlen:2B][name:NB] │ IEEE 802.3       │
└───────────┴──────────────────┴───────────────────────────────────┴──────────────────┘
 └──────────────────── ĐƯỢC BẢO VỆ TOÀN BỘ BỞI CRC32 ──────────────┘
```

Hãy quan sát cách lớp định khung này xử lý các tình huống biên tinh vi:
- **Giới hạn độ dài tải trọng `MAX_PAYLOAD_BYTES`**: Trước khi cấp phát `vec![0u8; payload_len]`, bộ đọc luôn kiểm tra `payload_len` phải nằm trong `[7, 65_542]` (kích thước tối thiểu và tối đa hợp lệ của một `UserRecord`). Mọi độ dài rác vượt trần đều bị chặn đứng ngay lập tức bằng `ErrorKind::InvalidData` với `0` byte bộ nhớ bị cấp phát thừa.
- **Tính toán CRC32 chuẩn IEEE 802.3 (`0xEDB88320`)**: Tổng kiểm tra `4` byte ở đuôi khung bao phủ cả `status`, `payload_len` lẫn toàn bộ `payload`. Chỉ cần `1` bit ở bất kỳ đâu trong khung bị lật hoặc một bản ghi mới được ghi dở dang xuống đĩa, phép kiểm tra CRC32 khi đọc lại sẽ lập tức phát hiện bất đồng nhất và báo lỗi `InvalidData` hoặc `UnexpectedEof`.
- **Phân biệt rạch ròi EOF sạch vs Khung bị ghi rách ở đuôi tệp**: Đây là một chi tiết cài đặt rất quan trọng khi quét tuần tự tệp (`scan_all` và `recover_torn_tail`). Nếu bạn dùng ngay `reader.read_exact(&mut header_5_bytes)` ở đầu vòng lặp đọc, khi tệp kết thúc sạch sẽ sau bản ghi cuối cùng (`0` byte còn lại) lẫn khi tệp bị ghi rách mất `2` byte đầu của khung kế tiếp (`3` byte còn lại), `read_exact` **đều trả về `ErrorKind::UnexpectedEof`**! Để phân biệt hai trạng thái hoàn toàn trái ngược này, bộ đọc phải thử đọc **đúng `1` byte đầu tiên** (`status`) bằng `reader.read(&mut first)` (có xử lý thử lại nếu gặp `ErrorKind::Interrupted`):
  - Nếu `read` trả về `Ok(0)`: chúng ta đang đứng chính xác ở ranh giới cuối tệp sạch sẽ — vòng quét kết thúc hợp lệ (`Ok(None)`).
  - Nếu `read` trả về `Ok(1)` mà `4` byte độ dài tiếp theo, phần tải trọng hoặc `4` byte CRC32 bị hụt giữa chừng (`UnexpectedEof`) hoặc sai CRC32 (`InvalidData`): chúng ta phát hiện chính xác **phần đuôi bị ghi rách sau sự cố**!
- **Khôi phục đuôi tệp (`recover_torn_tail`)**: Khi hệ thống khởi động lại sau mất điện, thuật toán quét tuần tự từ offset `8`, ghi nhận `valid_end_offset` của khung hợp lệ cuối cùng. Ngay khi đụng khung lỗi đầu tiên ở phần đuôi, nó gọi `file.set_len(valid_end_offset)?` và `file.sync_all()?` để cắt gọn phần byte rác nửa vời, khôi phục tệp về trạng thái nhất quán để sẵn sàng ghi nối tiếp bản ghi mới ngay tại `valid_end_offset`.

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Xét một tệp `BinaryStore` đang chứa `2` bản ghi hợp lệ kết thúc ở byte `74`. Một tiến trình đang ghi thêm bản ghi thứ `3` dài `32` byte thì mất điện, khiến trên đĩa xuất hiện thêm `12` byte rác ở cuối tệp (`74..86`). Điều gì xảy ra nếu bộ quét tuần tự chỉ dùng `read_exact(&mut [0u8; 5])` mà không đọc tách byte đầu tiên, và điều gì xảy ra nếu không có `MAX_PAYLOAD_BYTES` khi `4` byte độ dài ở `75..79` tình cờ là `[0x00, 0x00, 0x00, 0x40]`?

- **Phân tích**:
  1. Nếu vòng lặp gọi thẳng `read_exact(&mut [0u8; 5])`, bạn sẽ không phân biệt được trạng thái tệp sạch dài `74` byte (lượt đọc thứ `3` gặp `0` byte -> `UnexpectedEof`) với trạng thái tệp rách dài `77` byte (còn `3` byte nửa vời -> cũng `UnexpectedEof`). Phải đọc `1` byte đầu bằng `.read()` (xử lý `Interrupted`) để biết `Ok(0)` là hết tệp sạch, còn `Ok(1)` rồi mới thiếu byte là lỗi rách khung.
  2. Nếu `4` byte độ dài bị hỏng thành `[0x00, 0x00, 0x00, 0x40]` (`1.073.741.824` byte = `1 GiB` theo Little-Endian) mà không có kiểm tra cận trên `MAX_PAYLOAD_BYTES`, câu lệnh `vec![0u8; payload_len]` sẽ lập tức xin OS cấp `1 GiB` RAM vô ích trước khi kịp nhận ra tệp không dài tới mức đó hoặc bị hỏng! Luôn kiểm tra biên độ dài hợp lệ **trước** mọi lệnh cấp phát bộ đệm từ dữ liệu đọc ngoài đĩa.
</details>

### 5. Vòng đời File Descriptor (RAII), `OpenOptions`, Trait `Seek` & Truy cập $O(1)$ vs $O(N)$

Ở tầng hệ điều hành, một `std::fs::File` trong Rust là một kiểu bọc an toàn cực mỏng bao quanh **bộ mô tả tệp (*File Descriptor* — `fd` số nguyên trên Unix, hoặc `HANDLE` trên Windows)**. Hãy quan sát dấu vết sở hữu của `File` theo mô hình quyền và vòng đời từ [Chương 06](./chuong_06.md):

```text
TIẾN TRÌNH RUST (Stack)                         NHÂN HỆ ĐIỀU HÀNH (Kernel Tables)
─────────────────────────                       ───────────────────────────────────
let mut store = BinaryStore::open(path)?;
  └── store.file: File { fd: 3 }  ───sở hữu───► Bảng Open File Description:
                                                  - Con trỏ cursor hiện tại: offset = 8
                                                  - Cờ truy cập: O_RDWR | O_CREAT
                                                  - Tham chiếu tới Inode #48210 trên đĩa

let _ = store.read_record_at(40)?;
  └── `seek(Start(40))` cập nhật cursor ───────► offset = 40 -> read_exact đẩy lên 74

drop(store); // hoặc thoát scope / thoát sớm qua `?`
  └── File::drop() gọi `close(3)` tự động ────► Giải phóng FD #3 ngay lập tức (0 rò rỉ!)
```

Nhờ cơ chế sở hữu duy nhất và `Drop` tất định của Rust, bạn **không bao giờ** rò rỉ File Descriptor (*FD leak*) dù hàm có thoát sớm ở bất kỳ nhánh lỗi `?` nào (lỗi rất hay gặp trong C khi quên `fclose()` trước `return -1`). Tuy nhiên, để điều khiển chính xác hành vi của File Descriptor ngay từ lúc mở tệp, bạn cần nắm chắc bảng cờ của `std::fs::OpenOptions`:

| Tổ hợp `OpenOptions` | Hành vi khi mở tệp | Trường hợp sử dụng chuẩn | Bẫy thường gặp |
|---|---|---|---|
| `File::open(p)` | Chỉ đọc (`read(true)`), lỗi nếu chưa tồn tại | Đọc cấu hình hoặc quét dữ liệu chỉ đọc | Mọi lệnh `.write_all()` đều trả về lỗi hệ thống |
| `File::create(p)` | Ghi (`write + create + truncate(true)`), **xóa trắng nội dung cũ!** | Tạo mới hoặc xuất lại tệp từ đầu | Gọi nhầm `File::create` lên tệp CSDL đang có = **mất trắng dữ liệu cũ!** |
| `.read(true).write(true).create(true).truncate(false)` | Mở tệp hiện có để đọc/ghi, chỉ tạo mới nếu chưa tồn tại, giữ nguyên nội dung cũ | Kho lưu trữ bền vững (`BinaryStore`, `FixedU32Table`) | Cần tự kiểm tra kích thước để phân biệt tệp mới (`0` B) vs tệp cũ |
| `.write(true).create_new(true)` | Tạo tệp mới **nguyên tử**; trả lỗi `AlreadyExists` nếu tệp đã có | Tệp khóa (*lock file*), tệp tạm duy nhất tránh ghi đè | Không có cờ `read` nếu bạn quên gọi `.read(true)` kèm theo |
| `.append(true)` (cùng `.write(true)`) | Kernel **ép mọi lệnh ghi nhảy về cuối tệp (`O_APPEND`)** | Tệp nhật ký văn bản thuần chỉ nối đuôi (*append-only text log*) | **Cấm dùng** khi cần `seek()` tới một vị trí bất kỳ để sửa tại chỗ! |

Cần nhấn mạnh **cái bẫy `.append(true)` vs `Seek`**: trên POSIX, cờ `O_APPEND` ép nhân hệ điều hành tự động dời con trỏ ghi về cuối tệp trước mỗi syscall `write()`, bất chấp ngay dòng trước đó bạn vừa gọi `file.seek(SeekFrom::Start(0))`! Trên Windows, `FILE_APPEND_DATA` cũng hành xử tương tự. Vì thế, cả `BinaryStore` lẫn `FixedU32Table` trong crate `ch31` đều chọn `.read(true).write(true).create(true).truncate(false)` và gọi `seek(SeekFrom::End(0))` tường minh khi nối đuôi — nhờ vậy cùng một handle `File` vừa nối đuôi tuần tự an toàn, vừa có thể `seek(SeekFrom::Start(offset))` đọc lại bất kỳ bản ghi nào hoặc cắt đuôi khi khôi phục.

Trait `std::io::Seek` cung cấp ba điểm mốc dịch chuyển qua `enum SeekFrom`:
- `SeekFrom::Start(u64)`: Đặt con trỏ tại byte thứ `n` tính từ đầu tệp (chỉ nhận số không dấu `u64`).
- `SeekFrom::Current(i64)`: Dịch tiến (dương) hoặc lùi (âm) `n` byte tính từ vị trí con trỏ hiện tại.
- `SeekFrom::End(i64)`: Dịch tính từ cuối tệp (`SeekFrom::End(0)` nhảy ngay về cuối tệp và trả về tổng kích thước tệp hiện tại bằng `u64`!).

Từ đây nảy sinh sự khác biệt độ phức tạp cốt lõi giữa **bản ghi kích thước cố định (*Fixed-Size Record*)** và **bản ghi kích thước biến thiên (*Variable-Length Record*)**:
- **Bản ghi cố định (`FixedU32Table` — `4` byte/phần tử)**: Vì mọi phần tử đều chiếm đúng `4` byte, tọa độ của phần tử thứ `i` tính được ngay bằng một phép nhân số học: $\text{offset}(i) = i \times 4$. Truy cập ngẫu nhiên bất kỳ phần tử nào hay ghi đè tại chỗ phần tử thứ `4` đều đạt **$O(1)$ thao tác Seek** mà không cần chỉ mục phụ và không chạm vào bất kỳ phần tử nào khác!
- **Bản ghi biến thiên (`BinaryStore` — độ dài `full_name` thay đổi)**: Không có công thức số học nào đoán được bản ghi thứ `50` nằm ở byte thứ bao nhiêu nếu không biết độ dài `49` bản ghi trước đó. Nếu biết trước `offset` (ví dụ do `append_record` trả về và lưu vào chỉ mục RAM như ở [Chương 36](./chuong_36.md)), lệnh `read_record_at(offset)` đạt **$O(1)$ Seek**. Ngược lại, nếu không có bảng chỉ mục ngoài, muốn tìm bản ghi thứ `k` buộc phải quét tuần tự từ đầu tệp qua `scan_all` tốn **$O(N)$ thời gian**. Hơn nữa, nếu sửa tên `"An"` thành `"Nguyễn Văn An"` dài hơn tại chỗ trong tệp tuần tự, bạn sẽ ghi đè sang bản ghi kế tiếp — đó chính là động lực trực tiếp dẫn sang kiến trúc **Trang phân khe (Slotted-Page)** ở [Chương 32](./chuong_32.md)!

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Một lập trình viên mở tệp bảng cố định `scores.bin` (đang có `10` số `u32`, tổng `40` byte) bằng cấu hình sau với ý định cập nhật số ở chỉ số `2` (byte `8..12`) thành `999`:

```rust,ignore
let mut f = OpenOptions::new().read(true).append(true).open("scores.bin")?;
f.seek(SeekFrom::Start(8))?;
f.write_all(&999u32.to_le_bytes())?;
```

Kích thước tệp sau ba dòng trên là bao nhiêu byte, và số ở chỉ số `2` có đổi thành `999` không?

- **Phân tích**: Kích thước tệp tăng lên thành **`44` byte**, còn số ở chỉ số `2` tại byte `8..12` **vẫn giữ nguyên giá trị cũ**! Vì tệp được mở với cờ `.append(true)` (`O_APPEND`), hệ điều hành luôn bỏ qua vị trí con trỏ `Start(8)` mỗi khi thực hiện `write_all` và ép ghi `999` vào **cuối tệp** (byte `40..44`). Muốn cập nhật tại chỗ bằng `Seek`, bắt buộc phải bỏ `.append(true)` và dùng `.read(true).write(true).create(true).truncate(false)`.
</details>

### 6. Giảm Syscall bằng `BufReader`/`BufWriter`, Group Sync & Thay thế Nguyên tử

Mỗi lần bạn gọi trực tiếp `file.read_exact(&mut buf_4b)` hay `file.write_all(&buf_10b)` mà không có bộ đệm phía người dùng, tiến trình phải thực hiện một **lời gọi hệ thống (*system call*)** — chuyển CPU từ chế độ người dùng (*User Mode*) sang chế độ nhân (*Kernel Mode*), kiểm tra bảng mô tả tệp, cập nhật Page Cache, rồi chuyển ngữ cảnh quay ngược về chế độ người dùng. Nếu bạn ghi `10.000` mảnh dữ liệu `10` byte trực tiếp vào `File`, bạn phát sinh đúng `10.000` syscall `write()`. Nếu bọc `File` trong `BufWriter::with_capacity(8192, file)`, toàn bộ `100.000` byte đó được gom vào khối `8 KB` trên RAM và chỉ cần **~`13` syscall `write()`** — giảm chi phí chuyển ngữ cảnh tới gần `800` lần! Tương tự, `BufReader::with_capacity(8192, file)` đọc trước cả khối `8 KB` từ OS vào RAM tiến trình trong `1` syscall, giúp các lệnh đọc nhỏ `1` byte hoặc `4` byte liên tiếp trong `scan_all()` thực chất chỉ là sao chép bộ nhớ trong RAM.

Tuy nhiên, dùng `BufWriter` trong hệ thống lưu trữ bền vững đòi hỏi nắm vững **hai quy tắc an toàn sống còn**:

1. **Không bao giờ phó mặc `flush()` cho `Drop` của `BufWriter`**: Khi một `BufWriter` đi ra khỏi phạm vi `{ ... }`, hàm `Drop` của nó tự động đẩy phần dữ liệu còn sót trong bộ đệm xuống nhân OS. Nhưng đặc tả của `Drop::drop` trong Rust **không trả về `Result`** — nếu đĩa vừa hết dung lượng (*ENOSPC*) hoặc gặp lỗi I/O ngay lúc `Drop` xả bộ đệm, `BufWriter::drop` buộc phải **nuốt chửng lỗi đó một cách im lặng**! Trong mã nguồn sản xuất (như bạn sẽ thấy ở `append_batch` và `into_compacted` của `ch31`), bạn **luôn phải tự tay gọi `writer.flush()?` (hoặc `writer.into_inner()?`) trước khi `BufWriter` bị hủy** để mọi lỗi ghi đều được bắt qua `?`.
2. **Thay thế tệp nguyên tử (*Atomic File Replacement*)**: Khi chạy nén tệp (*compaction*) để loại bỏ bản ghi cũ hoặc viết lại tệp cấu hình quan trọng, tuyệt đối không mở tệp gốc với `truncate(true)` rồi ghi lại từ đầu! Nếu mất điện khi mới ghi được `30%`, cả dữ liệu cũ lẫn dữ liệu mới đều mất sạch. Mẫu chuẩn trong kỹ nghệ lưu trữ gồm đúng **5 bước**:
   - **Bước 1**: Tạo một tệp tạm nằm **trong cùng thư mục** với tệp đích (bằng `.create_new(true)`). Đặt cùng thư mục là điều kiện bắt buộc để cả hai cùng nằm trên một phân vùng/hệ thống tệp, nếu khác phân vùng lệnh `rename` sẽ thất bại với lỗi `EXDEV` (*Cross-device link*).
   - **Bước 2**: Ghi toàn bộ dữ liệu mới qua `BufWriter`, sau đó gọi `writer.flush()?`.
   - **Bước 3**: Lấy lại `File` gốc qua `writer.into_inner()?` và gọi **`sync_all()?`** để bảo đảm dữ liệu + kích thước tệp tạm đã nằm cứng trên đĩa trước khi đổi tên.
   - **Bước 4**: **Đóng hoàn toàn mọi handle đang mở trên tệp cũ và tệp tạm** trước khi gọi `fs::rename(&tmp_path, &target_path)?`! Trên POSIX, `rename` hoạt động nguyên tử ngay cả khi tiến trình khác đang mở tệp cũ; nhưng trên Windows, `rename` đè lên một tệp đang có `File` handle mở chưa đóng sẽ thất bại với lỗi chia sẻ (*sharing violation*). Thiết kế hàm `into_compacted(mut self) -> io::Result<Self>` tiêu thụ quyền sở hữu `self` của Rust buộc phải `drop(self.file)` trước `fs::rename`, biến lỗi này thành bất khả thi lúc biên dịch và chạy mượt cả trên Windows lẫn macOS/Linux.
   - **Bước 5**: Trên Unix, gọi thêm `sync_parent_dir(&target_path)?` để ép mục lục thư mục cập nhật bền vững liên kết tên tệp mới xuống đĩa.

### 7. Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

Để nhìn rõ cách hệ thống kiểu và quyền sở hữu của Rust 2024 bảo vệ lập trình viên hệ thống khỏi những bẫy I/O kinh điển, hãy so sánh trực diện giữa `C / C++`, `Python / JavaScript / Go` và `Rust 2024`:

| Khía cạnh kỹ thuật | `C / C++` | `Python / JavaScript / Go` | `Rust 2024` |
|---|---|---|---|
| **Vòng đời File Descriptor** | `fopen`/`open` thủ công — quên `fclose()` khi thoát sớm gây rò rỉ FD | Python: cần `with open(...)`; JS: callback/`close()`; Go: `defer f.Close()` (dễ nuốt lỗi đóng ghi!) | **RAII `Drop` tất định**: tự đóng FD khi thoát phạm vi; `flush()`/`sync_all()` tường minh qua `Result` |
| **Xử lý lỗi I/O** | C: trả `-1` + biến toàn cục `errno` dễ quên kiểm tra | Python/JS: ngoại lệ (*exception*) ẩn; Go: cặp `(n, err)` thủ công dễ bỏ qua `_` | **`io::Result<T>` + `#[must_use]` + toán tử `?`**: trình biên dịch cảnh báo nếu bỏ rơi kết quả lỗi |
| **Ghi cấu trúc nhị phân** | `fwrite(&s, sizeof(s), 1, f)` dễ rò rỉ padding RAM, con trỏ chết, sai Endian | Python `struct.pack`; JS `DataView`; Go `encoding/binary` | Tường minh byte-by-byte với **`.to_le_bytes()`**, **`from_le_bytes()`**, **`u16::try_from`** (không ép cắt cụt) |
| **Tách bộ đệm người dùng vs bền vững** | `fflush(fp)` vs `fsync(fileno(fp))` (lẫn lộn giữa `FILE*` và `fd`) | Python: `f.flush()` + `os.fsync(f.fileno())`; Go: `bufio.Flush()` + `f.Sync()` | Rạch ròi kiểu: `BufWriter::flush()` đẩy tới OS; **`File::sync_data()` / `sync_all()`** đẩy xuống đĩa |
| **An toàn UTF-8 & Cận bộ đệm** | `fread` vào `char[]` dễ tràn bộ đệm hoặc cắt hỏng UTF-8 | Chuỗi có GC, giải mã Unicode lúc đọc | `read_exact` kiểm biên lát cắt; `str::from_utf8` xác thực trước khi tạo `String` (`0` UB) |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Ngộ nhận `File::flush()` là ghi xuống đĩa cứng**:
   - ❌ **Đối mẫu**: Gọi `file.write_all(&bytes)?; file.flush()?;` rồi báo giao dịch đã lưu bền vững — `File::flush()` không làm gì cả, dữ liệu vẫn kẹt trong OS Page Cache!
   - ✅ **Chuẩn mực**: Khi cần bền vững sau mất điện, bắt buộc gọi `file.sync_data()?` (cho nội dung) hoặc `file.sync_all()?` (khi thay đổi kích thước/siêu dữ liệu quan trọng), kết hợp gom nhiều bản ghi trước một lần `sync_data()` để tối ưu thông lượng.
2. **Ép kiểu độ dài `as u16` / `as u32` khi tuần tự hóa**:
   - ❌ **Đối mẫu**: `let len = name.len() as u16;` — nếu `name.len() == 65_540`, `len` âm thầm biến thành `4` và phá hủy toàn bộ tệp nhị phân phía sau!
   - ✅ **Chuẩn mực**: Dùng `u16::try_from(name_bytes.len())?` để từ chối dữ liệu quá khổ trước khi ghi bất kỳ byte nào xuống đĩa.
3. **Bỏ quên lỗi khi hủy `BufWriter` hoặc không đệm khi ghi hàng nghìn mảnh nhỏ**:
   - ❌ **Đối mẫu**: Mở `File` ghi thẳng từng mảnh `8` byte trong vòng lặp `for` (hàng nghìn syscall), hoặc bọc `BufWriter` rồi thoát khối không gọi `.flush()?` (lỗi đĩa đầy lúc `Drop` bị nuốt mất!).
   - ✅ **Chuẩn mực**: Dùng `BufWriter` bọc vòng lặp ghi, luôn gọi tường minh `writer.flush()?` rồi `writer.into_inner()?.sync_data()?`.
4. **Tin tưởng mù quáng độ dài đọc từ đĩa trước khi cấp phát `Vec`**:
   - ❌ **Đối mẫu**: Đọc `len` `u32` từ tệp rồi chạy thẳng `let mut buf = vec![0u8; len as usize];` — một lỗi bit biến `len` thành `3 GB` sẽ đánh sập tiến trình vì OOM!
   - ✅ **Chuẩn mực**: Kiểm tra chặt biên `(MIN_LEN..=MAX_PAYLOAD_BYTES).contains(&payload_len)` trước khi cấp phát, đồng thời xác thực CRC32 toàn khung sau khi đọc xong.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Hãy tự tay kiểm chứng từng cơ chế phần cứng và `std::io` qua 5 thí nghiệm độc lập, tăng dần độ sâu dưới đây. Mọi thí nghiệm đều biên dịch và chạy hoàn toàn ngoại tuyến bằng `rustc --edition 2024`.

### Thí nghiệm 1: So sánh Kích thước Bộ nhớ RAM vs Nhị phân Little-Endian vs Văn bản JSON

Thí nghiệm này kiểm chứng thực tế chênh lệch kích thước giữa `size_of::<UserRecord>()` trong RAM, chuỗi JSON tương đương, định dạng đóng gói Little-Endian `12` byte, và cơ chế chặn cắt cụt `u16::try_from`.

```rust
use std::io;
use std::mem::size_of;

#[derive(Debug, PartialEq, Eq)]
struct CompactUser {
    id: u32,
    age: u8,
    full_name: String,
}

impl CompactUser {
    fn encode_le(&self) -> io::Result<Vec<u8>> {
        let name_bytes = self.full_name.as_bytes();
        let name_len = u16::try_from(name_bytes.len())
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "Tên vượt quá 65.535 byte"))?;
        let mut out = Vec::with_capacity(7 + name_bytes.len());
        out.extend_from_slice(&self.id.to_le_bytes());
        out.push(self.age);
        out.extend_from_slice(&name_len.to_le_bytes());
        out.extend_from_slice(name_bytes);
        Ok(out)
    }

    fn decode_le(bytes: &[u8]) -> io::Result<Self> {
        if bytes.len() < 7 {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "Thiếu header 7 byte"));
        }
        let id = u32::from_le_bytes(bytes[0..4].try_into().unwrap());
        let age = bytes[4];
        let name_len = u16::from_le_bytes(bytes[5..7].try_into().unwrap()) as usize;
        let end = 7 + name_len;
        if bytes.len() < end {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "Thiếu phần tên"));
        }
        let full_name = std::str::from_utf8(&bytes[7..end])
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?
            .to_owned();
        Ok(Self { id, age, full_name })
    }
}

fn main() -> io::Result<()> {
    let user = CompactUser { id: 1001, age: 25, full_name: "Alice".to_string() };
    let json = r#"{"id":1001,"age":25,"full_name":"Alice"}"#;
    let packed = user.encode_le()?;

    println!("RAM Stack size_of::<CompactUser>() = {} byte (+ Heap {}B)", size_of::<CompactUser>(), user.full_name.capacity());
    println!("JSON văn bản                       = {} byte", json.len());
    println!("Nhị phân Little-Endian             = {} byte: {:02X?}", packed.len(), packed);

    assert_eq!(packed.len(), 12);
    assert_eq!(CompactUser::decode_le(&packed)?, user);

    let giant = CompactUser { id: 2, age: 20, full_name: "x".repeat(65_540) };
    assert_eq!(giant.encode_le().unwrap_err().kind(), io::ErrorKind::InvalidInput);
    Ok(())
}
```

### Thí nghiệm 2: `OpenOptions`, Truy cập Số học $O(1)$ bằng `Seek` & Chứng minh Bẫy `.append(true)`

Thí nghiệm này tạo tệp cố định gồm `5` số `u32`, nhảy thẳng tới chỉ số `3` (byte `12`) để sửa tại chỗ từ `40` thành `444` bằng `SeekFrom::Start`, đồng thời chứng minh lý do cờ `.append(true)` luôn đẩy lệnh ghi xuống cuối tệp bất chấp `seek()`.

```rust
use std::fs::{self, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};

fn main() -> io::Result<()> {
    let path = std::env::temp_dir().join(format!("ch31_lab2_{}.bin", std::process::id()));
    let _ = fs::remove_file(&path);

    // 1. Tạo tệp ghi 5 số u32: [10, 20, 30, 40, 50]
    {
        let mut f = OpenOptions::new().read(true).write(true).create(true).truncate(true).open(&path)?;
        for v in [10u32, 20, 30, 40, 50] {
            f.write_all(&v.to_le_bytes())?;
        }
        f.sync_data()?;
    }

    // 2. Nhảy trực tiếp tới phần tử index 3 (offset = 3 * 4 = 12) để đọc & cập nhật tại chỗ
    {
        let mut f = OpenOptions::new().read(true).write(true).open(&path)?;
        f.seek(SeekFrom::Start(3 * 4))?;
        let mut buf = [0u8; 4];
        f.read_exact(&mut buf)?;
        assert_eq!(u32::from_le_bytes(buf), 40);

        f.seek(SeekFrom::Start(3 * 4))?;
        f.write_all(&444u32.to_le_bytes())?;
        f.sync_data()?;
    }

    // 3. Chứng minh bẫy .append(true): seek(Start(0)) vẫn bị kernel ép ghi ra cuối tệp (offset 20)!
    {
        let mut f = OpenOptions::new().append(true).open(&path)?;
        f.seek(SeekFrom::Start(0))?;
        f.write_all(&999u32.to_le_bytes())?;
    }

    let mut verify = OpenOptions::new().read(true).open(&path)?;
    let mut vals = Vec::new();
    let mut slot = [0u8; 4];
    while verify.read_exact(&mut slot).is_ok() {
        vals.push(u32::from_le_bytes(slot));
    }
    assert_eq!(vals, vec![10, 20, 30, 444, 50, 999]);
    println!("Giá trị 6 ô sau cập nhật tại chỗ + append: {vals:?}");

    fs::remove_file(&path)?;
    Ok(())
}
```

### Thí nghiệm 3: Đo lường Cắt giảm Syscall bằng `BufWriter` và `BufReader`

Thí nghiệm này xây dựng bộ đếm bọc quanh `Cursor<Vec<u8>>` để quan sát tận mắt số lần `write()` và `read()` giảm từ hàng trăm lần xuống chỉ còn một vài lần khi có `BufWriter`/`BufReader` đi kèm `flush()`.

```rust
use std::io::{self, BufReader, BufWriter, Cursor, Read, Write};

struct Meter<T> {
    inner: T,
    calls: usize,
}

impl<W: Write> Write for Meter<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.calls += 1;
        self.inner.write(buf)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

impl<R: Read> Read for Meter<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.calls += 1;
        self.inner.read(buf)
    }
}

fn main() -> io::Result<()> {
    // 1. Ghi 300 mảnh 8 byte không đệm vs qua BufWriter(1024)
    let mut direct_w = Meter { inner: Vec::new(), calls: 0 };
    for i in 0..300u64 {
        direct_w.write_all(&i.to_le_bytes())?;
    }

    let mut buf_w = BufWriter::with_capacity(1024, Meter { inner: Vec::new(), calls: 0 });
    for i in 0..300u64 {
        buf_w.write_all(&i.to_le_bytes())?;
    }
    buf_w.flush()?;
    let buffered_w = buf_w.into_inner().map_err(|e| e.into_error())?;

    println!("Ghi 2400B: Không đệm = {} lần write | BufWriter(1024) = {} lần write", direct_w.calls, buffered_w.calls);
    assert_eq!(direct_w.calls, 300);
    assert!(buffered_w.calls <= 3);

    // 2. Đọc lại 300 số u64 qua BufReader(1024)
    let mut buf_r = BufReader::with_capacity(1024, Meter { inner: Cursor::new(buffered_w.inner), calls: 0 });
    let mut num = [0u8; 8];
    let mut sum = 0u64;
    for _ in 0..300 {
        buf_r.read_exact(&mut num)?;
        sum += u64::from_le_bytes(num);
    }
    let read_calls = buf_r.into_inner().calls;
    println!("Đọc 2400B qua BufReader(1024): {} lần read (tổng = {sum})", read_calls);
    assert!(read_calls <= 3);
    assert_eq!(sum, 299 * 300 / 2);
    Ok(())
}
```

### Thí nghiệm 4: Bảo vệ Khung Bản ghi bằng Checksum CRC32 & Chặn Cấp phát OOM

Thí nghiệm này cài đặt CRC32 chuẩn IEEE `0xEDB88320`, đóng khung dữ liệu kèm tổng kiểm tra ở đuôi và kiểm chứng hai lỗi phổ biến trên đĩa: đảo `1` bit dữ liệu và bịa trường độ dài quá cỡ.

```rust
use std::io;

fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

const MAX_FRAME_PAYLOAD: usize = 65_542;

fn wrap_frame(payload: &[u8]) -> Vec<u8> {
    let mut frame = Vec::with_capacity(4 + payload.len() + 4);
    frame.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    frame.extend_from_slice(payload);
    let sum = crc32(&frame);
    frame.extend_from_slice(&sum.to_le_bytes());
    frame
}

fn unwrap_frame(frame: &[u8]) -> io::Result<&[u8]> {
    if frame.len() < 8 {
        return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "Khung quá ngắn"));
    }
    let len = u32::from_le_bytes(frame[0..4].try_into().unwrap()) as usize;
    if len > MAX_FRAME_PAYLOAD || frame.len() < 4 + len + 4 {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "Độ dài khung không hợp lệ"));
    }
    let expected = u32::from_le_bytes(frame[4 + len..8 + len].try_into().unwrap());
    let actual = crc32(&frame[..4 + len]);
    if actual != expected {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "Sai checksum CRC32"));
    }
    Ok(&frame[4..4 + len])
}

fn main() {
    assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
    let mut frame = wrap_frame(b"Ch31-CRC32-Safe");
    assert_eq!(unwrap_frame(&frame).unwrap(), b"Ch31-CRC32-Safe");

    // 1. Lật 1 bit trong payload -> bị bắt ngay
    frame[6] ^= 0x01;
    assert_eq!(unwrap_frame(&frame).unwrap_err().kind(), io::ErrorKind::InvalidData);

    // 2. Độ dài rác 2 GiB -> từ chối trước khi đụng bộ nhớ
    let bad_len = [0x00, 0x00, 0x00, 0x80, 0, 0, 0, 0];
    assert_eq!(unwrap_frame(&bad_len).unwrap_err().kind(), io::ErrorKind::InvalidData);
    println!("CRC32 vector chuẩn + phòng thủ bit-flip + chặn OOM hoạt động chính xác!");
}
```

### Thí nghiệm 5: Khôi phục Đuôi Ghi Rách (`set_len`) & Thay thế Tệp Nguyên tử

Thí nghiệm cuối mô phỏng đầy đủ quy trình cứu hộ một tệp nhật ký bị ghi rách ở cuối bằng `set_len` + `sync_all`, sau đó thực hiện thay thế nguyên tử sang bản nén mới theo chuẩn sản xuất (`tmp -> flush -> sync_all -> drop -> rename`).

```rust
use std::fs::{self, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};

fn main() -> io::Result<()> {
    let base = std::env::temp_dir().join(format!("ch31_lab5_{}.bin", std::process::id()));
    let tmp = std::env::temp_dir().join(format!("ch31_lab5_{}.tmp", std::process::id()));
    let _ = fs::remove_file(&base);
    let _ = fs::remove_file(&tmp);

    // 1. Ghi 2 bản ghi 4-byte sạch (8B) + 3 byte ghi rách ở đuôi (tổng 11B)
    {
        let mut f = OpenOptions::new().read(true).write(true).create(true).truncate(true).open(&base)?;
        f.write_all(&100u32.to_le_bytes())?;
        f.write_all(&200u32.to_le_bytes())?;
        f.write_all(&[0xAA, 0xBB, 0xCC])?;
        f.sync_all()?;
    }

    // 2. Cắt bỏ 3 byte lẻ ở đuôi tệp bằng set_len()
    {
        let mut f = OpenOptions::new().read(true).write(true).open(&base)?;
        let raw_len = f.seek(SeekFrom::End(0))?;
        let valid_end = raw_len - (raw_len % 4);
        f.set_len(valid_end)?;
        f.sync_all()?;
        assert_eq!(valid_end, 8);
    }

    // 3. Thay thế nguyên tử sang tệp mới chỉ giữ phần tử >= 150
    {
        let mut src = OpenOptions::new().read(true).open(&base)?;
        let mut dst = OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        let mut buf = [0u8; 4];
        while src.read_exact(&mut buf).is_ok() {
            let val = u32::from_le_bytes(buf);
            if val >= 150 {
                dst.write_all(&val.to_le_bytes())?;
            }
        }
        dst.sync_all()?;
        drop(src); // Quan trọng trên Windows trước khi rename đè lên `base`
        drop(dst);
        fs::rename(&tmp, &base)?;
    }

    let final_bytes = fs::read(&base)?;
    assert_eq!(final_bytes, 200u32.to_le_bytes());
    println!("Khôi phục đuôi rách + thay thế nguyên tử thành công (còn {} byte)!", final_bytes.len());
    fs::remove_file(&base)?;
    Ok(())
}
```

> **Mã nguồn chuẩn thực hành đầy đủ (`code/ch31/src/main.rs`)**: Cài đặt hoàn chỉnh bộ kiểm tra `crc32_ieee`, bản ghi `UserRecord`, kho lưu trữ đóng khung bền vững `BinaryStore` (`open`, `append_record`, `append_batch`, `read_record_at`, `scan_all`, `recover_torn_tail`, `into_compacted`), bảng cố định $O(1)$ `FixedU32Table`, và bộ đo `SyscallCounter` cùng **`25` unit tests** chạy song song an toàn với `#![forbid(unsafe_code)]`. Bạn có thể chạy toàn bộ bằng `cd code && cargo run -p ch31` và `cd code && cargo test -p ch31`.

### Giải phẫu Kiến trúc Crate `ch31` & Bất biến Lưu trữ

Crate `code/ch31/src/main.rs` đóng gói toàn bộ cơ chế I/O đĩa cứng của chương này thành một mô-đun hoàn chỉnh, không phụ thuộc thư viện ngoài (`0` crate bên thứ ba) và hoàn toàn không chứa mã `unsafe`:

1. **`UserRecord` & Giao ước dây nén chặt (`WIRE_HEADER_SIZE = 7`)**:
   - Đóng gói `[id: u32 LE][age: u8][name_len: u16 LE][utf8_name]` với `wire_len()` và `serialize()` luôn từ chối chuỗi dài quá `65.535` byte qua `u16::try_from` trước khi ghi bất kỳ byte nào.
   - `deserialize()` dùng bộ trợ giúp `read_array::<const N: usize>` kiểm soát biên chặt chẽ qua `data.get(start..end)` và xác thực UTF-8 bằng `std::str::from_utf8` trước khi cấp phát `String` — tránh hoàn toàn lỗi panic khi cắt lát sai biên.
2. **`BinaryStore` & Bất biến an toàn khung dữ liệu**:
   - **Tiêu đề tệp `LR31` (`FILE_HEADER_SIZE = 8`)**: Khi mở một tệp mới dài `0` byte, `open()` ghi tiêu đề `8` byte, gọi `sync_all()`, và gọi `sync_parent_dir()` (trên Unix) để bảo đảm mục lục thư mục nhận diện được tệp mới ngay cả khi mất điện ngay sau lúc khởi tạo. Nếu tệp đã tồn tại nhưng dài từ `1..8` byte hoặc sai nhãn ma thuật/phiên bản, `open()` từ chối ngay với `ErrorKind::InvalidData`.
   - **Định vị tường minh ở mọi phương thức**: Vì một `File` trong nhân OS chỉ có duy nhất một con trỏ vị trí đọc/ghi dùng chung, mọi phương thức của `BinaryStore` (`append_record`, `append_batch`, `read_record_at`, `scan_all`, `recover_torn_tail`) đều chủ động gọi `seek(...)` trước khi thao tác, tuyệt đối không phụ thuộc vào trạng thái con trỏ còn sót lại từ lệnh trước đó.
   - **Tách riêng đường dẫn đơn (`append_record`) và đường dẫn bó (`append_batch`)**: `append_batch` mã hóa và kiểm tra hợp lệ toàn bộ bản ghi trong RAM **trước khi** chạm vào tệp (nếu bản ghi thứ `2` sai, bản ghi thứ `1` không bị ghi rò rỉ xuống đĩa!), sau đó đẩy toàn bộ bó qua `BufWriter(8192)`, gọi tường minh `writer.flush()?`, và cuối cùng chỉ gọi `sync_data()?` một lần duy nhất.
   - **Khôi phục đuôi (`recover_torn_tail`) & Nén nguyên tử (`into_compacted`)**: `read_next_frame` phân biệt rạch ròi EOF sạch (`read_first_byte_or_eof` trả `None`) với lỗi rách khung hoặc sai `crc32_ieee`. Khi phát hiện đuôi hỏng, `recover_torn_tail()` cắt gọn tệp về `valid_end_offset` bằng `set_len()` + `sync_all()`. Hàm `into_compacted(mut self, keep_if)` tiêu thụ giá trị sở hữu `self`, viết tệp `.compact.tmp` trong cùng thư mục, `sync_all()`, chủ động `drop(self.file)` để tương thích cả Windows lẫn POSIX trước khi `fs::rename()`, rồi đồng bộ thư mục cha và mở lại `BinaryStore`.
3. **`FixedU32Table`, `SyscallCounter` & Cô lập kiểm thử đa luồng**:
   - `FixedU32Table` minh họa trường hợp chuẩn cho bản ghi độ dài cố định (`4` byte/ô): kiểm tra tệp mở có chia hết cho `4` hay không, hỗ trợ `read_at(index)` và `write_at(index, value)` trong $O(1)$ Seek mà không ảnh hưởng tới các ô lân cận.
   - `SyscallCounter<W>` và `compare_buffering_syscalls` chứng minh bằng số liệu đếm trực tiếp chi phí lời gọi `write()` giữa ghi trực tiếp và `BufWriter`.
   - Trong bộ `25` unit tests (chạy song song trên nhiều luồng bởi Cargo), mọi tệp thử nghiệm đều sinh tên duy nhất qua `unique_temp_path()` kết hợp `std::process::id()` và bộ đếm nguyên tử `AtomicU64`, kèm lớp bảo vệ `TempPathGuard` thực thi `Drop` để tự động dọn sạch đĩa ngay cả khi có test thất bại. Bài kiểm thử quyền tệp Unix (`OpenOptionsExt::mode(0o600)` kiểm tra không lộ bit `0o077`) được bọc chuẩn trong `#[cfg(all(test, unix))]` để bộ kiểm thử Windows đi qua mượt mà.

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Khi làm việc với `std::fs::File`, `BufWriter`, các trait của `std::io` và mảng byte `[u8; N]`, bạn sẽ thường xuyên gặp `5` mã lỗi biên dịch cốt lõi sau:

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **E0599** | `no method named 'seek' found for struct 'File'` (hoặc `flush` trên `BufWriter`) | Bạn gọi phương thức thuộc trait `Seek`, `Read`, hoặc `Write` nhưng quên đưa trait đó vào tầm vực hiện tại. | Thêm `use std::io::{Read, Seek, Write};` ở đầu mô-đun. |
| **E0596** | `cannot borrow 'f' as mutable, as it is not declared as mutable` | Mọi lệnh `read`, `write_all`, `seek` đều làm thay đổi con trỏ vị trí trong nhân OS nên đòi hỏi `&mut self`, nhưng biến `f` thiếu từ khóa `mut`. | Đổi khai báo thành `let mut f = File::open(...)?;`. |
| **E0382** | `borrow of moved value: 'f2'` | `BufWriter::new(f2)` hoặc `into_compacted(self)` nhận **quyền sở hữu** `File`; sau đó bạn không thể gọi tiếp `f2.sync_all()` qua biến cũ. | Truyền mượn `BufWriter::new(&mut f2)`, hoặc gọi `writer.get_ref().sync_all()?` / `writer.into_inner()?.sync_all()?`. |
| **E0308** | `mismatched types: expected '[u8; 4]', found '&[u8]'` | Hàm `u32::from_le_bytes` đòi hỏi mảng kích thước cố định `[u8; 4]`, trong khi biểu thức `&raw[0..4]` là lát cắt động `&[u8]`. | Chuyển đổi an toàn qua `raw[0..4].try_into()?` (hoặc trợ giúp `read_array::<4>`). |
| **E0277** | `the '?' operator can only be used in a function that returns 'Result' or 'Option'` | Dùng toán tử `?` lan truyền `io::Error` bên trong `fn main()` có kiểu trả về mặc định `()`. | Đổi chữ ký thành `fn main() -> std::io::Result<()>` và kết thúc bằng `Ok(())`. |

### Chẩn đoán Thực tế từ `rustc --edition 2024` Khi Thao tác I/O & Byte

Hãy quan sát cách trình biên dịch phân tích hai nhóm lỗi điển hình: nhóm lỗi kiểu/trait ở pha kiểm tra kiểu (`E0599`, `E0308`, `E0277`) và nhóm lỗi mượn/sở hữu ở pha *Borrow Checker* (`E0596`, `E0382`):

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (dùng `rust,ignore` để minh họa chẩn đoán):
use std::fs::File;
use std::io::{BufWriter, Seek, SeekFrom};

fn broken_io() -> std::io::Result<()> {
    let f = File::open("records.bin")?;
    f.seek(SeekFrom::Start(8))?; // E0596: thiếu `mut` trên `f`

    let f2 = File::create("out.bin")?;
    let mut writer = BufWriter::new(f2);
    writer.flush()?;             // E0599: thiếu `use std::io::Write;`
    f2.sync_all()?;              // E0382: `f2` đã bị Move vào `writer`

    let raw = [1u8, 0, 0, 0, 5];
    let _id = u32::from_le_bytes(&raw[0..4]); // E0308: `&[u8]` vs `[u8; 4]`
    Ok(())
}

fn main() {
    broken_io()?; // E0277: dùng `?` trong `fn main() -> ()`
}
```

Đầu ra chẩn đoán thực tế từ `rustc --edition 2024`:

```text
error[E0599]: no method named `flush` found for struct `BufWriter<W>` in the current scope
   --> src/main.rs:10:12
    |
 10 |     writer.flush()?;
    |            ^^^^^ method not found in `BufWriter<File>`
    |
help: trait `Write` which provides `flush` is implemented but not in scope; perhaps you want to import it
    |
  2 + use std::io::Write;

error[E0308]: mismatched types
    --> src/main.rs:14:34
     |
  14 |     let _id = u32::from_le_bytes(&raw[0..4]);
     |               ------------------ ^^^^^^^^^^ expected `[u8; 4]`, found `&[u8]`

error[E0277]: the `?` operator can only be used in a function that returns `Result` or `Option`
  --> src/main.rs:19:16
   |
18 | fn main() {
   | --------- this function should return `Result` or `Option` to accept `?`
19 |     broken_io()?;
   |                ^ cannot use the `?` operator in a function that returns `()`

error[E0596]: cannot borrow `f` as mutable, as it is not declared as mutable
 --> src/main.rs:5:5
  |
5 |     f.seek(SeekFrom::Start(8))?;
  |     ^ cannot borrow as mutable

error[E0382]: borrow of moved value: `f2`
  --> src/main.rs:11:5
   |
 8 |     let f2 = File::create("out.bin")?;
   |         -- move occurs because `f2` has type `File`, which does not implement the `Copy` trait
 9 |     let mut writer = BufWriter::new(f2);
   |                                     -- value moved here
11 |     f2.sync_all()?;
   |     ^^ value borrowed here after move
```

Lưu ý một chi tiết tinh tế từ gợi ý của `rustc`: khi gặp `E0382` trên `f2`, trình biên dịch gợi ý `File::try_clone`, nhưng trong kỹ nghệ tệp tin bạn **không nên** sao chép Handle bằng `try_clone()` một cách tùy tiện (hai handle sao chép vẫn dùng chung một con trỏ vị trí trong nhân OS, dễ gây rối loạn đọc/ghi nếu dùng lẫn lộn). Thay vào đó, hãy dùng `writer.into_inner()?.sync_all()?` để lấy lại quyền sở hữu duy nhất đối với `File` ngay sau khi `flush()`, hoặc truyền `&mut f2` vào `BufWriter::new(&mut f2)` như cách `BinaryStore::append_batch` thực hiện.

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ
1. **Ghi tuần tự áp đảo ghi ngẫu nhiên trên mọi phần cứng**: HDD mất hàng mili-giây chờ cơ khí khi nhảy chỗ; SSD tuy không có cơ khí nhưng ghi ngẫu nhiên gây khuếch đại ghi ở tầng FTL và mài mòn khối xóa NAND. Mọi hệ quản trị cơ sở dữ liệu đều tìm cách đưa thao tác ghi nóng về dạng nối đuôi tuần tự.
2. **Đường ống 3 tầng và Bẫy `flush()`**: `BufWriter::flush()` chỉ đẩy byte từ RAM tiến trình vào OS Page Cache (vẫn bay hơi khi mất điện). Phải gọi `File::sync_data()` (`fdatasync`) hoặc `File::sync_all()` (`fsync`) mới bảo đảm dữ liệu xuống thiết bị vật lý, và phải gom bó bản ghi trước một lần sync để đạt thông lượng cao.
3. **Định dạng nhị phân nén chặt và Little-Endian**: Tuyệt đối không chép thẳng struct RAM chứa con trỏ hoặc phần đệm căn chỉnh xuống đĩa. Luôn dùng `.to_le_bytes()`, `from_le_bytes()`, `u16::try_from` chống cắt cụt độ dài, và xác thực UTF-8 khi giải mã.
4. **Định khung CRC32, kiểm soát biên cấp phát và khôi phục đuôi rách**: Bọc bản ghi bằng tiêu đề ma thuật, độ dài có giới hạn trên và tổng kiểm tra CRC32 để phát hiện bit-rot, chặn cấp phát OOM do độ dài rác, và cắt sạch khung ghi dở dang ở cuối tệp bằng `set_len()`.
5. **`OpenOptions`, `Seek` và Thay thế tệp nguyên tử**: Tránh `.append(true)` khi cần nhảy `Seek` cập nhật tại chỗ; luôn gọi `writer.flush()?` trước khi hủy `BufWriter`; và thay thế tệp an toàn qua trình tự viết tệp tạm cùng thư mục, `sync_all()`, đóng handle cũ, `fs::rename()`, rồi đồng bộ thư mục cha trên Unix.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Định dạng nhị phân cố định 17 byte & CRC32 cho `Product`)**:
   Định nghĩa `struct Product { id: u64, price_cents: u64, in_stock: bool }` (lưu tiền tệ bằng đơn vị `cent` nguyên để tránh sai số số thực IEEE 754 từ [Chương 01](./chuong_01.md)). Viết `encode_checked(&self) -> Vec<u8>` đóng gói đúng **`17` byte payload + `4` byte CRC32 (`crc32_ieee`) = `21` byte** theo chuẩn Little-Endian và `decode_checked(bytes: &[u8]) -> std::io::Result<Self>` từ chối khung thiếu byte, sai CRC32, hoặc byte `in_stock` khác `0`/`1`. Chứng minh chênh lệch kích thước giữa `std::mem::size_of::<Product>()` (`24` byte) và `17` byte nén chặt trên đĩa.

2. **Bài tập 2 (Trung bình — Hoán đổi tại chỗ trong $O(1)$ Seek trên `FixedU32Table`)**:
   Sử dụng `FixedU32Table` và `unique_temp_path` của `ch31`, viết hàm `swap_slots_on_disk(table: &mut FixedU32Table, i: u64, j: u64) -> std::io::Result<()>` hoán đổi trực tiếp hai phần tử tại chỉ số `i` và `j` ngay trên đĩa mà không nạp toàn bộ tệp lên RAM. Hàm phải kiểm tra biên `i, j < table.len()?` trước khi ghi, bỏ qua I/O khi `i == j`, và kiểm chứng phần tử lân cận không hề bị xáo trộn.

3. **Bài tập 3 (Nâng cao — Đường ống Đệm Nhóm, Cứu hộ Đuôi Ghi Rách & Nén Nguyên tử `BinaryStore`)**:
   Sử dụng `BinaryStore`, `UserRecord`, `RecoveryReport`, và `unique_temp_path` của `ch31`, viết hàm `append_recover_and_compact(path: &std::path::Path, batch: &[UserRecord], torn_tail: &[u8], min_age: u8) -> std::io::Result<(RecoveryReport, Vec<UserRecord>)>` thực hiện trọn chu trình:
   - Mở `BinaryStore::open(path)` và ghi bó bản ghi qua `append_batch(batch)`.
   - Mô phỏng mất điện bằng cách mở tệp thô ghi nối mảng byte rác `torn_tail` vào cuối tệp rồi đồng bộ xuống đĩa.
   - Mở lại `BinaryStore`, gọi `recover_torn_tail()` thu về `RecoveryReport`, rồi chạy `into_compacted(|r| r.age >= min_age)` và trả về `(report, danh_sách_bản_ghi_còn_lại)`.

---

### Gợi ý & Lời giải

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Cộng kích thước payload: `u64` (`8`) + `u64` (`8`) + `bool` (`1`) = `17` byte. Gọi `crc32_ieee(&buf[..17])` và nối `4` byte kết quả vào cuối thành `21` byte. Khi giải mã, kiểm tra `bytes.len() == 21`, đối chiếu CRC32 trước rồi mới đọc `id`, `price_cents` và `match bytes[16] { 0 => false, 1 => true, _ => return Err(...) }`.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
use std::io;

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub struct Product {
    pub id: u64,
    pub price_cents: u64,
    pub in_stock: bool,
}

impl Product {
    pub const PAYLOAD_SIZE: usize = 17;
    pub const FRAMED_SIZE: usize = 21;

    pub fn encode_checked(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(Self::FRAMED_SIZE);
        out.extend_from_slice(&self.id.to_le_bytes());
        out.extend_from_slice(&self.price_cents.to_le_bytes());
        out.push(u8::from(self.in_stock));
        let sum = crc32_ieee(&out);
        out.extend_from_slice(&sum.to_le_bytes());
        out
    }

    pub fn decode_checked(bytes: &[u8]) -> io::Result<Self> {
        if bytes.len() != Self::FRAMED_SIZE {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "Khung Product phải dài đúng 21 byte",
            ));
        }
        let expected_crc = u32::from_le_bytes(bytes[17..21].try_into().unwrap());
        let actual_crc = crc32_ieee(&bytes[0..17]);
        if actual_crc != expected_crc {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "Sai tổng kiểm tra CRC32 cho bản ghi Product",
            ));
        }
        let in_stock = match bytes[16] {
            0 => false,
            1 => true,
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "Giá trị boolean in_stock không hợp lệ",
                ));
            }
        };
        Ok(Self {
            id: u64::from_le_bytes(bytes[0..8].try_into().unwrap()),
            price_cents: u64::from_le_bytes(bytes[8..16].try_into().unwrap()),
            in_stock,
        })
    }
}

fn main() {
    assert_eq!(std::mem::size_of::<Product>(), 24);
    let p = Product { id: 42, price_cents: 19_950, in_stock: true };
    let framed = p.encode_checked();
    assert_eq!(framed.len(), Product::FRAMED_SIZE);
    assert_eq!(Product::decode_checked(&framed).unwrap(), p);

    let mut flipped = framed.clone();
    flipped[10] ^= 0x01;
    assert_eq!(
        Product::decode_checked(&flipped).unwrap_err().kind(),
        io::ErrorKind::InvalidData
    );
    println!("RAM = {}B | Disk payload = {}B (+4B CRC32 = {}B)",
        std::mem::size_of::<Product>(), Product::PAYLOAD_SIZE, Product::FRAMED_SIZE);
}
```

**Ghi chú kỹ thuật**: Trên đĩa ta loại bỏ `7` byte đệm căn chỉnh của `Product` (`24` byte -> `17` byte payload, tiết kiệm `29%`), đồng thời bảo vệ cả trạng thái `bool` lẫn con số `price_cents` bằng `crc32_ieee`.
</details>

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Lấy `let total = table.len()?;` và kiểm tra `if i >= total || j >= total { return Err(...); }`. Nếu `i == j` trả về `Ok(())` ngay lập tức. Ngược lại, gọi `table.read_at(i)?`, `table.read_at(j)?`, rồi gọi `table.write_at(i, val_j)?` và `table.write_at(j, val_i)?`.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
use std::fs;
use std::io;

pub fn swap_slots_on_disk(table: &mut FixedU32Table, i: u64, j: u64) -> io::Result<()> {
    let total = table.len()?;
    if i >= total || j >= total {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("Chỉ số hoán đổi ({i}, {j}) vượt quá kích thước bảng ({total})"),
        ));
    }
    if i == j {
        return Ok(());
    }
    let val_i = table.read_at(i)?;
    let val_j = table.read_at(j)?;
    table.write_at(i, val_j)?;
    table.write_at(j, val_i)?;
    Ok(())
}

fn main() -> io::Result<()> {
    let path = unique_temp_path("ex2_swap");
    let _ = fs::remove_file(&path);

    let mut table = FixedU32Table::open(&path)?;
    for v in [10u32, 20, 30, 40, 50] {
        table.push(v)?;
    }
    swap_slots_on_disk(&mut table, 1, 4)?;
    assert_eq!(table.read_at(0)?, 10);
    assert_eq!(table.read_at(1)?, 50);
    assert_eq!(table.read_at(2)?, 30);
    assert_eq!(table.read_at(4)?, 20);

    assert_eq!(
        swap_slots_on_disk(&mut table, 0, 99).unwrap_err().kind(),
        io::ErrorKind::InvalidInput
    );

    drop(table);
    fs::remove_file(&path)?;
    println!("Hoán đổi O(1) tại chỗ trên FixedU32Table thành công!");
    Ok(())
}
```
</details>

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Nhớ đóng `BinaryStore` (`drop(store)`) trước khi mở một handle thô khác ghi `torn_tail` vào cuối tệp (hoặc dùng xong thì mở lại bằng `BinaryStore::open(path)`). Sau đó gọi `recover_torn_tail()`, `into_compacted(|r| r.age >= min_age)`, rồi `scan_all()` để trích xuất `Vec<UserRecord>`.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
use std::fs::{self, OpenOptions};
use std::io::{self, Seek, SeekFrom, Write};
use std::path::Path;

pub fn append_recover_and_compact(
    path: &Path,
    batch: &[UserRecord],
    torn_tail: &[u8],
    min_age: u8,
) -> io::Result<(RecoveryReport, Vec<UserRecord>)> {
    {
        let mut store = BinaryStore::open(path)?;
        store.append_batch(batch)?;
    }

    if !torn_tail.is_empty() {
        let mut raw = OpenOptions::new().write(true).open(path)?;
        raw.seek(SeekFrom::End(0))?;
        raw.write_all(torn_tail)?;
        raw.sync_data()?;
    }

    let mut store = BinaryStore::open(path)?;
    let report = store.recover_torn_tail()?;
    let mut compacted = store.into_compacted(|r| r.age >= min_age)?;
    let surviving: Vec<UserRecord> = compacted
        .scan_all()?
        .into_iter()
        .map(|(_, rec)| rec)
        .collect();
    Ok((report, surviving))
}

fn main() -> io::Result<()> {
    let path = unique_temp_path("ex3_pipeline");
    let _ = fs::remove_file(&path);

    let batch = vec![
        UserRecord::new(1, 16, "Minh"),
        UserRecord::new(2, 24, "Lan"),
        UserRecord::new(3, 35, "Hùng"),
    ];
    let (report, kept) = append_recover_and_compact(&path, &batch, &[0x01, 0x99, 0x00], 18)?;

    assert_eq!(report.valid_records, 3);
    assert_eq!(report.truncated_tail_bytes, 3);
    assert_eq!(kept.len(), 2);
    assert_eq!(kept[0].full_name, "Lan");
    assert_eq!(kept[1].full_name, "Hùng");

    fs::remove_file(&path)?;
    println!("Pipeline khôi phục & nén nguyên tử hoàn tất: giữ {} bản ghi!", kept.len());
    Ok(())
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Andy Pavlo — *CMU 15-445/645: Database Systems* (Carnegie Mellon University): Slotted-Page, Buffer Pool, B+ Tree, WAL & MVCC.
2. Martin Kleppmann — *Designing Data-Intensive Applications (DDIA)* (O'Reilly, 2017): Ch. 3 (Storage & Retrieval) & Ch. 7 (Transactions & MVCC).
3. Patrick O'Neil et al. — *The Log-Structured Merge-Tree (LSM-Tree)* (Acta Informatica, 1996) & Justin Sheehy, David Smith — *Bitcask: A Log-Structured Hash Table* (Basho, 2010).
