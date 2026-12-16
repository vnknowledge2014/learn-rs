# Chương 41: Phân tích gói tin mạng không sao chép & Giải mã tệp nhị phân ELF/PE (Zero-Copy Network Packet Inspection & ELF/PE Parsing)

## Giới thiệu & Mục tiêu học tập

Trong các hệ thống phòng thủ mạng tốc độ cao — từ tường lửa trạng thái, bộ định tuyến phân tích gói tin sâu (*Deep Packet Inspection — DPI*), hệ thống phát hiện xâm nhập (*IDS/IPS* như Suricata, Zeek) cho tới các nền tảng phân loại mã độc tự động — kỹ sư hệ thống phải đối mặt đồng thời với hai bài toán ranh giới dữ liệu khắc nghiệt nhất của tin học hiện đại: **giải mã luồng byte từ dây mạng ở tốc độ đường truyền** và **bóc tách cấu trúc tệp thực thi nhị phân ELF/PE từ nguồn không đáng tin cậy**.

Ở mặt trận thứ nhất, hãy xét bài toán vật lý thuần túy trên một card mạng `100 Gbps`. Với khung Ethernet nhỏ nhất hợp lệ là `64` byte (cộng `20` byte tiền tố mở đầu *preamble* và khoảng nghỉ liên khung *IFG* thành `84` byte = `672` bit trên dây dẫn), tốc độ đường truyền tối đa đạt tới xấp xỉ **148,8 triệu gói tin mỗi giây**. Chia `1` giây cho `148,8` triệu gói, ngân sách thời gian toàn trình dành cho **một gói tin** chỉ vỏn vẹn **`6,72` nano-giây**! Trong khi đó, chỉ một cặp gọi `malloc()` và `free()` kèm thao tác sao chép `memcpy()` sang một bộ đệm mới trên vùng nhớ Heap đã tiêu tốn `50–100` nano-giây (chưa kể tranh chấp khóa bộ cấp phát đa luồng và làm vấy bẩn bộ nhớ đệm L1/L2 của CPU như bạn đã khảo sát ở [Chương 01](./chuong_01.md) và [Chương 80](./chuong_80.md)). Nếu bộ giải mã sao chép từng tầng tiêu đề và dữ liệu tải (*payload*) sang các `Vec<u8>` mới ở mỗi lớp Ethernet, IPv4 rồi TCP/UDP, hệ thống phòng thủ sẽ tự đánh sập chính mình ngay trước khi kẻ tấn công kịp gửi gói tin thứ hai.

Ở mặt trận thứ hai — giải mã giao thức nhị phân và cấu trúc tệp thực thi — lịch sử an ninh mạng đã ghi nhận vô số lỗ hổng chí mạng bắt nguồn từ việc bộ phân tích **tin tưởng mù quáng vào các trường độ dài và con trỏ độ lệch (*offset*) nằm trong dữ liệu đầu vào**. Nghiên cứu kinh điển của Ptacek và Newsham (*Insertion, Evasion, and Denial of Service: Eluding Network Intrusion Detection*, 1998) đã chứng minh rằng chỉ cần sự sai khác nhỏ giữa cách tường lửa/IDS cắt độ dài gói tin với cách hệ điều hành đích xử lý — chẳng hạn tin trường `IHL` (*Internet Header Length*) nhỏ hơn `5`, hoặc đọc tới cuối khung đệm Ethernet thay vì dừng tại `Total Length` của IPv4 — kẻ tấn công hoàn toàn có thể tuồn lậu tải trọng độc hại qua mắt cảm biến mạng. Tương tự trong thế giới phân tích tệp nhị phân tĩnh (*Static Malware Triage*), thảm họa **Heartbleed (CVE-2014-0160)** ở tầng giao thức cùng hàng loạt lỗ hổng CVE trong `binutils`/`readelf` và các bộ nạp PE cho thấy: chỉ cần thiếu kiểm tra tràn cộng số nguyên trên trường `e_lfanew` của Windows PE hay tích `e_phnum × e_phentsize` của Linux ELF, hoặc ép kiểu con trỏ cấu trúc C thô lên vùng nhớ không căn lề (*unaligned*), chương trình có thể đọc vượt biên bộ nhớ, treo vô hạn hoặc bị thao túng thực thi mã tùy ý.

Kế thừa mô hình bộ nhớ Ngăn xếp vs Heap tại [Chương 05](./chuong_05.md), cơ chế Vay mượn (*Borrowing*) và Thời gian sống (*Lifetimes*) ở [Chương 07](./chuong_07.md)–[Chương 08](./chuong_08.md), kỷ luật bố cục cấu trúc và căn lề byte ở [Chương 09](./chuong_09.md), nguyên tắc *"Parse, don't validate"* tại [Chương 20](./chuong_20.md), con trỏ béo lát cắt `&[u8]` ở [Chương 26](./chuong_26.md), bản đồ bộ nhớ ảo và chính sách `W^X` tại [Chương 37](./chuong_37.md)–[Chương 38](./chuong_38.md), ranh giới `unsafe` ở [Chương 39](./chuong_39.md) và nền tảng quét mạng từ [Chương 40](./chuong_40.md), chương này dẫn dắt bạn xây dựng bộ máy phân tích gói tin và giải mã tệp nhị phân ELF/PE **không sao chép (*Zero-Copy*)**, **tất định**, và **an toàn tuyệt đối (`#![forbid(unsafe_code)]`)** trên nền tảng Rust 2024. Những kỹ thuật này nối mạch trực tiếp sang tư duy gia cố hệ thống ở [Chương 42](./chuong_42.md), giải phẫu giao thức mạng tại [Chương 65](./chuong_65.md), đường ống dữ liệu nhị phân HFT ở [Chương 74](./chuong_74.md)–[Chương 75](./chuong_75.md), và thực hành khai thác/phòng thủ tại [Chương 98](./chuong_98.md)–[Chương 99](./chuong_99.md). Mọi thuật ngữ kỹ thuật Việt–Anh xuyên suốt bài đều được chuẩn hóa theo [Bảng thuật ngữ](./GLOSSARY.md).

Mục tiêu học tập của chương này:
- Giải phẫu đóng gói gói tin Ethernet II, thẻ 802.1Q VLAN, IPv4, TCP và UDP bằng lát cắt không sao chép.
- Chuyển đổi chính xác thứ tự byte mạng Big-Endian sang thứ tự máy chủ mà không cần ép kiểu con trỏ unsafe.
- Kiểm chứng tổng kiểm tra IPv4 RFC 1071 và chặn đứng tấn công chênh lệch độ dài IHL với Total Length.
- Giải mã đa kiến trúc tệp thực thi Linux ELF và Windows PE, dịch địa chỉ RVA và kiểm toán cờ W^X.
- Phát hiện lỗi biên dịch lifetime và tràn cộng số học khi phân tích dữ liệu nhị phân qua 26 unit tests.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Trước khi lật từng byte thập lục phân của tiêu đề IPv4 hay bảng phân đoạn ELF/PE, hãy neo chặt trực giác kỹ thuật thông qua ba hình ảnh đời sống dưới đây:

```text
┌───────────────────────────────────────────────────────────────────────────────────────────┐
│     HÌNH TƯỢNG HÓA: BĂNG CHUYỀN SÂN BAY ZERO-COPY, CON DẤU HỘ CHIẾU & THÙNG HÀNG GIAN     │
├───────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                           │
│ [1] SOI THẺ HÀNH LÝ TRÊN BĂNG CHUYỀN (ZERO-COPY SLICING `&'a [u8]`)                       │
│     ├─ Cách sao chép cũ (`Vec::to_vec` / `memcpy`):                                       │
│     │    Hành khách mang 100.000 vali/giờ -> nhân viên bưng từng vali sang kho mới,       │
│     │    đổ hết đồ ra sàn mới, dán nhãn lại rồi mới đọc -> TẮC NGHẼN & CHÁY RAM!          │
│     └─ Cách Zero-Copy của Rust (`EthernetFrame<'a>` -> `Ipv4Packet<'a>` -> `TcpSegment`)  │
│          Vali nằm yên trên băng chuyền gốc (`frame_bytes`). Nhân viên chỉ cầm khung       │
│          kính trong suốt (`(ptr, len)`) áp lên đúng ô số 18..38 (IPv4) và ô 58..63        │
│          (Payload) để soi trực tiếp -> 0 byte cấp phát Heap, 0 hạt bụi bị xê dịch!        │
│                                                                                           │
│ [2] CON DẤU QUỐC HUY & MỤC LỤC HỘ CHIẾU (MAGIC BYTES & OFFSET TABLES)                     │
│     Một kẻ gian sửa vỏ bìa hộ chiếu từ `malware.exe` thành `anh_du_lich.jpg`:             │
│     ├─ Mở trang bìa byte 0..4 thấy `0x7F 'E' 'L' 'F'` ──► Hộ chiếu Linux (ELF)!           │
│     │    Trang 4 (`EI_CLASS`) = 1 (32-bit) hay 2 (64-bit) quyết định độ rộng cột số!      │
│     │    Trang 5 (`EI_DATA`)  = 1 (Little) hay 2 (Big) quyết định đọc từ trái hay phải!   │
│     └─ Mở byte 0..2 thấy `'M' 'Z'`, nhảy theo chỉ mục trang `0x3C` (`e_lfanew`)           │
│          thấy dấu triện `"PE\0\0"` ────────────────────► Hộ chiếu Windows (PE/COFF)!      │
│                                                                                           │
│ [3] CÁI BẪY "PHIẾU KHAI BÁO KHÔNG ĐÁNG TIN" (UNTRUSTED LENGTH & WRAPAROUND)               │
│     Hộp giấy thật chỉ dài 20 cm, nhưng nhãn dán ngoài ghi "Nội dung dài 65.535 cm"!       │
│     Hoặc mục lục ghi "Phụ lục bắt đầu ở trang 4.294.967.280 + 4" -> tràn vòng về trang 2! │
│     ==> Bộ phân tích an toàn KHÔNG BAO GIỜ tin con số trên nhãn trước khi đo hộp thật!    │
└───────────────────────────────────────────────────────────────────────────────────────────┘
```

### 1. Máy quét tia la-ze trên băng chuyền sân bay (Zero-Copy Borrowing)

Hãy tưởng tượng băng chuyền hành lý tại một sân bay trung chuyển quốc tế xử lý hàng trăm triệu kiện hàng mỗi giờ — tương đương luồng khung tin ập vào bộ đệm vòng (*ring buffer*) của card mạng NIC. Trong mô hình sao chép dữ liệu truyền thống (*Deep Copying*), mỗi khi một kiện hàng chạy qua trạm kiểm soát tầng 2 (Ethernet), nhân viên bóc lớp vỏ ngoài, tạo một chiếc thùng các-tông mới toanh (cấp phát Heap) để chép phần ruột gửi sang trạm tầng 3 (IPv4); trạm tầng 3 lại tạo thêm một chiếc thùng mới nữa chép dữ liệu cho trạm tầng 4 (TCP). Toàn bộ ngân sách thời gian bị đốt sạch vào việc cấp phát thùng mới, sao chép từng món đồ và thu dọn rác thùng cũ.

Với kỹ thuật **Zero-Copy của Rust**, kiện hàng không bao giờ rời khỏi băng chuyền ban đầu. Từng lớp cấu trúc phân tích (`EthernetFrame<'a>`, `Ipv4Packet<'a>`, `TcpSegment<'a>`) chỉ giữ trên ngăn xếp Stack những chiếc **khung ngắm bằng kính trong suốt** — thực chất là các **lát cắt mượn `&'a [u8]`** chỉ tốn đúng `16` byte (`1` địa chỉ bắt đầu + `1` độ dài). Khung kính tầng Ethernet đặt ở rìa ngoài cùng; khung kính IPv4 thu hẹp ô cửa sổ lại vào phần thân từ byte `14` (hoặc `18` nếu có thẻ VLAN); khung kính TCP tiếp tục thu hẹp vào vùng dữ liệu ứng dụng cuối cùng. Đáng kinh ngạc hơn, trình kiểm tra mượn (*Borrow Checker*) đóng vai trò nhân viên an ninh giám sát: chừng nào bạn vẫn đang cầm khung kính đọc dữ liệu qua `InspectedPacket<'a>`, không ai được phép xáo trộn hay vứt bỏ kiện hàng gốc trên băng chuyền.

### 2. Con dấu quốc huy và cuốn hộ chiếu đa ngôn ngữ (ELF/PE Magic Bytes & Endianness)

Trong điều tra số (*Digital Forensics*), tin vào phần mở rộng tên tệp như `.jpg`, `.pdf` hay `.txt` là sai lầm sơ đẳng nhất, bởi bất kỳ người dùng hay mã độc nào cũng có thể đổi tên `backdoor.exe` thành `hoa_don_thue.pdf`. Thay vào đó, bộ nhận diện định dạng phải đọc thẳng những **Byte ma thuật (*Magic Bytes*)** ở ngay đầu luồng nhị phân — giống như kiểm tra con dấu quốc huy dập nổi trên bìa hộ chiếu bất chấp vỏ bọc bên ngoài ghi chữ gì.

Hơn thế nữa, không phải mọi cuốn hộ chiếu nhị phân đều dùng chung một quy tắc viết chữ. Hệ điều hành Linux dùng chuẩn **ELF** (*Executable and Linkable Format*) có tới bốn "phương ngữ" khác nhau ngay trong cùng một chuẩn: bản 32-bit hay 64-bit (`EI_CLASS`, quyết định mỗi địa chỉ dài 4 hay 8 ô), viết xuôi từ phải sang trái kiểu Little-Endian hay viết ngược kiểu Big-Endian (`EI_DATA`). Trong khi đó, định dạng **PE** (*Portable Executable*) của Windows mang đậm dấu ấn lịch sử tương thích ngược từ kỷ nguyên MS-DOS đầu thập niên 1980: hai byte đầu luôn là `MZ` (viết tắt của kỹ sư Mark Zbikowski), theo sau bởi một chương trình DOS thu nhỏ in câu thông báo quen thuộc *"This program cannot be run in DOS mode"*, và mãi tới ô thứ `0x3C` (byte thứ `60`) mới chứa con trỏ `e_lfanew` chỉ chỗ nhảy cóc tới dấu triện hiện đại `"PE\0\0"`.

### 3. Quy tắc tối thượng: Phiếu khai báo trên nhãn hộp là kẻ nói dối tiềm năng

Điểm khác biệt sống còn giữa một trình phân tích học thuật ngây thơ và một trình phân tích chuẩn an ninh mạng nằm ở thái độ hoài nghi tuyệt đối: **mọi con số độ dài, số lượng bản ghi và địa chỉ lệch đọc ra từ gói tin hoặc tệp nhị phân đều do kẻ tấn công kiểm soát**. Nếu một chiếc vali nhỏ dài đúng `20` cm nhưng trên tem dán lại ghi "Chứa `60` cm giấy tờ" (giống hệt gói IPv4 khai báo `IHL = 15` trên một gói cụt `20` byte), hoặc "Chứa `8` cm dữ liệu" (khai báo `IHL = 2` để phần thân lấn ngược lên cả địa chỉ người gửi/người nhận!), hoặc "Mục lục nằm ở trang `0xFFFF_FFF0`" để phép cộng `offset + 4` bị tràn số học vòng về số `0`, mọi phép đọc không kiểm tra biên và tràn số đều trở thành cửa ngõ cho tấn công rò rỉ dữ liệu hoặc từ chối dịch vụ (*DoS*).

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Kinh tế học Thông lượng 100 Gbps, Con trỏ Béo `&'a [u8]` & Sơ đồ Aquascope `R / W / O`

Để hiểu vì sao kỹ thuật không sao chép lại là yêu cầu kiến trúc bắt buộc chứ không phải tiểu xảo tối ưu hóa sớm, hãy đặt lên bàn cân ngân sách chu kỳ xung nhịp của CPU hiện đại. Giả sử một máy chủ chạy ở tần số `3,0 GHz` (`1` chu kỳ xung nhịp dài `0,333 ns`). Ở thông lượng bão hòa `100 Gbps` với các khung Ethernet ngắn nhất (`64` byte khung + `8` byte preamble/SFD + `12` byte khoảng cách liên khung IFG = `84` byte = `672` bit), mỗi giây có gần `148,8` triệu gói tin đổ vào hệ thống, tương đương khoảng **`20` chu kỳ CPU cho mỗi gói tin trên toàn bộ đường truyền** (hoặc chia ra nhiều hàng đợi RX trên nhiều nhân CPU).

Trong khoảng ngân sách vài chục chu kỳ máy ít ỏi đó:
- Một phép cấp phát động trên Heap (`Vec::with_capacity` hoặc `String::from`) ngay cả với bộ cấp phát cực nhanh như `jemalloc` hay `mimalloc` vẫn tiêu tốn hàng chục đến hơn một trăm nano-giây và có nguy cơ chạm trang bộ nhớ mới.
- Một lần trượt bộ nhớ đệm L3 ra RAM chính tốn khoảng `60–100 ns` (`~200–300` chu kỳ).
- Ngược lại, việc truyền một tham chiếu lát cắt `&'a [u8]` trong Rust hoàn toàn chỉ thao tác trên **hai thanh ghi 64-bit** của CPU (hoặc `16` byte trên ngăn xếp Stack): một từ máy chứa địa chỉ con trỏ `ptr` và một từ máy chứa độ dài `len` (**Con trỏ béo — *Fat Pointer***, đã học tại [Chương 26](./chuong_26.md)). Thao tác tách lát cắt con `&raw[header_len..total_len]` chỉ là **một phép cộng con trỏ và một phép trừ độ dài ngay trên thanh ghi** sau khi đã kiểm tra biên — **tốn `0` byte Heap và `0` lệnh sao chép dữ liệu**.

Sơ đồ dưới đây theo dõi chính xác bố cục vùng nhớ, tọa độ các con trỏ béo trên Stack và dòng biến đổi quyền truy cập Aquascope (`R / W / O`) khi gọi `inspect_ethernet_ipv4(&net_frame)` trong `code/ch41/src/main.rs`:

```text
BẢN ĐỒ KHÔNG SAO CHÉP (ZERO-COPY) & QUYỀN SỞ HỮU AQUASCOPE KHI SOI GÓI TIN
────────────────────────────────────────────────────────────────────────────────────────────
VÙNG ĐỆM GỐC `net_frame: Vec<u8>` (Hoặc mảng tĩnh trên Stack / Ring Buffer của NIC, dài 71 byte)
Offset:  0..14      14..18     18..38          38..58         58..63       63..71
       ┌──────────┬──────────┬────────────────┬───────────────┬────────────┬───────────────┐
       │ Eth II   │ 802.1Q   │ IPv4 Header    │ TCP Header    │ HTTP Data  │ Eth Padding   │
       │ (14 B)   │ VLAN 100 │ (IHL=5 -> 20B) │ (DOff=5->20B) │ (b"GET /") │ (8 byte 0x00) │
       └──────────┴──────────┴────────────────┴───────────────┴────────────┴───────────────┘
                    ▲         ▲               ▲              ▲            ▲
                    │         │               │              └──── 5B ────┘ (CẮT TẠI TotalLen!)
                    │         │               └───────────────────────────┐
                    │         └───────────────────────────────────┐       │
CẤU TRÚC KẾT QUẢ `InspectedPacket<'a>` NẰM TRỌN TRÊN STACK:       │       │
  ├─ ethernet.payload: &'a [u8] ──► (ptr = base + 18, len = 53) ──┘       │
  ├─ ipv4.payload:     &'a [u8] ──► (ptr = base + 38, len = 25) ──────────┘ (BỎ 8B PADDING!)
  └─ tcp.payload:      &'a [u8] ──► (ptr = base + 58, len = 5)  ───► Đọc trực tiếp b"GET /"
     Tổng cấp phát trên Heap khi giải mã cả 3 tầng = 0 BYTE!

TRẠNG THÁI QUYỀN AQUASCOPE (`R W O`) TRÊN `net_frame`:
  1. let mut net_frame = build_demo_ethernet_ipv4_tcp();     │ net_frame: [R W O] (Độc quyền đầy đủ)
  2. let pkt = inspect_ethernet_ipv4(&net_frame)?;         │ net_frame: [R - -] (Khóa chia sẻ `'a`!)
     // Trong lúc `pkt` còn được dùng:                     │
     //   net_frame[58] = b'X';                            │ [X] LỖI E0502! Không được sửa đệm gốc!
     //   drop(net_frame);                                 │ [X] LỖI E0505! Không được hủy khi mượn!
  3. println!("{:?}", pkt.tcp_payload); // NLL kết thúc `'a`│ net_frame: [R W O] (Tự động mở khóa!)
```

Nhìn vào sơ đồ Aquascope trên, bạn thấy ngay một lợi thế độc nhất của Rust 2024 so với C/C++: cơ chế **vòng đời không từ vựng (*Non-Lexical Lifetimes — NLL*, [Chương 08](./chuong_08.md))** tự động khóa quyền ghi và quyền hủy đối với `net_frame` ngay trong khoảng thời gian mà `pkt` còn sống, biến mọi kịch bản *Use-After-Free* hay sửa đổi ngầm bộ đệm đang phân tích thành lỗi biên dịch tĩnh `E0502`/`E0505`/`E0597`, rồi giải phóng khóa tức khắc ngay sau câu lệnh sử dụng cuối cùng của `pkt`.

---

### 2. Giải phẫu Đường ống Mạng: Ethernet II, 802.1Q VLAN, IPv4 Checksum, TCP/UDP & Chặn Tấn công Chênh lệch Độ dài

Khi một gói tin đi qua cáp quang hoặc Wi-Fi tới card mạng, nó tuân theo mô hình đóng gói phân tầng (*Protocol Encapsulation* — chi tiết kiến trúc mạng tại [Chương 65](./chuong_65.md)). Từng tầng giao thức chỉ hiểu phần tiêu đề của mình rồi trao phần tải trọng (*payload*) cho tầng kế tiếp:

```text
GIẢI PHẪU KHUNG DỮ LIỆU MẠNG ĐA TẦNG (LAYER 2 -> LAYER 3 -> LAYER 4)
────────────────────────────────────────────────────────────────────────────────────────────
[LAYER 2: ETHERNET II (14B) + TÙY CHỌN 802.1Q VLAN (+4B)]
  0..6   : Destination MAC (6B)         │ 6..12  : Source MAC (6B)
  12..14 : EtherType (2B Big-Endian): 0x0800=IPv4, 0x0806=ARP, 0x86DD=IPv6, 0x8100=802.1Q!
           └─ Nếu 0x8100: [14..16] TCI (12-bit thấp = VLAN ID), [16..18] Inner EtherType!

[LAYER 3: IPV4 HEADER (TỐI THIỂU 20B KHI IHL=5, TỐI ĐA 60B KHI IHL=15)]
  Byte 0     : [4-bit Version (= 4)] [4-bit IHL (tính bằng từ 32-bit -> header_len = IHL * 4)]
  Byte 1     : DSCP / ECN
  Bytes 2..4 : Total Length (16-bit Big-Endian) = header_len + L4_len (KHÔNG tính Padding L2!)
  Bytes 4..6 : Identification           │ Bytes 6..8 : [3-bit Flags] [13-bit Fragment Offset]
  Byte 8     : TTL (Time To Live)       │ Byte 9     : Protocol (1=ICMP, 6=TCP, 17=UDP)
  Bytes 10..12: Header Checksum (RFC 1071 — tổng bù 1 của tất cả các từ 16-bit trong tiêu đề)
  Bytes 12..16: Source IPv4 (4B)        │ Bytes 16..20: Destination IPv4 (4B)
  Bytes 20..header_len: IPv4 Options (nếu IHL > 5)

[LAYER 4: TCP (TỐI THIỂU 20B) HOẶC UDP (CỐ ĐỊNH 8B)]
  TCP: [0..2] SrcPort | [2..4] DstPort | [4..8] Seq | [8..12] Ack
       [12] (4-bit DataOffset * 4 = tcp_hdr_len) | [13] Flags (CWR|ECE|URG|ACK|PSH|RST|SYN|FIN)
       [14..16] Window | [16..18] Checksum | [18..20] Urgent | [20..tcp_hdr_len] Options
  UDP: [0..2] SrcPort | [2..4] DstPort | [4..6] Length (>= 8) | [6..8] Checksum
```

Từ sơ đồ giải phẫu trên, có **năm bẫy bảo mật và độ tin cậy kinh điển** mà mọi bộ phân tích gói tin cấp sản xuất bắt buộc phải xử lý đúng:

1. **Tấn công chồng tiêu đề bằng `IHL < 5`**:
   Trường `IHL` là số nguyên 4-bit (giá trị `0..=15`) tính bằng đơn vị từ 32-bit (`4` byte). Tiêu đề IPv4 cố định dài tối thiểu `20` byte, tức `IHL >= 5`. Nếu kẻ tấn công gửi một gói tin dị dạng đặt `IHL = 2` (tương đương `8` byte) mà bộ phân tích quên kiểm tra `ihl < 5` và vẫn cắt `payload = &raw[header_len..total_len]`, phần "payload" tầng TCP/UDP sẽ **trượt ngược lên đè thẳng vào chính tiêu đề IPv4** (coi trường `TTL`, `Protocol` và `Source/Dest IP` là cổng nguồn/cổng đích TCP)! Dù Rust không hề đọc tràn bộ nhớ trong trường hợp này, đây là một **lỗi logic nghiêm trọng** dẫn tới xuyên tạc dữ liệu định tuyến hoặc qua mặt tường lửa.

2. **Tách biệt ranh giới `Total Length` khỏi lớp đệm cuối khung Ethernet (*Link-Layer Padding Smuggling*)**:
   Chuẩn IEEE 802.3 quy định mọi khung Ethernet truyền trên dây tối thiểu phải dài `64` byte (gồm `14` byte tiêu đề L2 + tối thiểu `46` byte dữ liệu L3 + `4` byte FCS kiểm tra lỗi phần cứng ở cuối thường bị card mạng gỡ bỏ trước khi đưa lên không gian người dùng). Khi bạn gửi một gói tin nhỏ hơn `46` byte — chẳng hạn gói IPv4 `20` byte + UDP `8` byte + `3` byte payload = `31` byte — card mạng gửi sẽ tự động **chèn thêm `15` byte đệm** (thường là `0x00`, nhưng đôi khi chứa dữ liệu rác còn sót lại trong bộ đệm card mạng — lỗ hổng kinh điển **Etherleak CVE-2003-0001**!).
   Nếu bộ giải mã IPv4 ngây thơ viết `let payload = &raw[header_len..];` thay vì `&raw[header_len..total_len];`, phần payload truyền sang tầng UDP/TCP sẽ mang theo cả `15` byte đệm vô nghĩa ở cuối! Kẻ tấn công còn có thể lợi dụng chính khoảng chênh lệch đó để giấu chữ ký độc hại nhằm đánh lừa hệ thống IDS cắt sai độ dài (*Parser Differential*). Ngược lại, hàm `Ipv4Packet::parse` trong `code/ch41/src/main.rs` bắt buộc kiểm tra hai bất đẳng thức:
   $$\text{header\_len} \le \text{total\_len} \le \text{raw.len()}$$
   Nhờ đó, mọi gói có `total_len < header_len` (vô lý về mặt giao thức) hoặc `total_len > raw.len()` (cắt cụt kiểu Heartbleed) đều bị từ chối với `ParseError::MalformedLength`, còn phần đệm cuối khung Ethernet bị gạt bỏ sạch sẽ tại lát cắt `&raw[header_len..total_len]`.

3. **Kiểm chứng Tổng kiểm tra IPv4 (RFC 1071 — 1's Complement Checksum)**:
   Trong tiêu đề IPv4, trường `Bytes 10..12` lưu tổng kiểm tra (*Header Checksum*) bao phủ riêng phần tiêu đề IPv4 (từ byte `0` tới `header_len`, không tính payload). Thuật toán RFC 1071 cộng tất cả các từ 16-bit Big-Endian bằng phép cộng số học 32-bit, rồi gấp phần nhớ (*carry*) ở 16 bit cao cộng dồn ngược vào 16 bit thấp cho tới khi không còn số dư, cuối cùng lấy bù bit 1 (`!(sum as u16)`). Một tính chất toán học tuyệt đẹp của phép bù 1 là: khi tính lại tổng đó trên **chính tiêu đề đã điền sẵn giá trị checksum**, tổng cuối cùng sau khi đảo bit **luôn bằng `0x0000`** (vì tổng gốc + phần bù bit của nó = `0xFFFF`, đảo bit thành `0x0000`)! Vì vậy `verify_ipv4_checksum` không cần xóa trường `Bytes 10..12` ra bản sao tạm — tức là vẫn giữ nguyên tắc **Zero-Copy 100%**.

4. **Giải mã thẻ `802.1Q VLAN` (`0x8100`) và lớp giao vận `TCP Data Offset` / `UDP Length`**:
   Trong hạ tầng mạng doanh nghiệp và trung tâm dữ liệu, lưu lượng nội bộ thường đi qua đường trục mang thẻ VLAN (`EtherType == 0x8100`), đẩy phần tiêu đề IPv4 dịch xuống thêm `4` byte (từ offset `14` xuống `18`). Ở tầng 4, trường `Data Offset` của TCP (4 bit cao của byte `12`) cũng đóng vai trò hệt như `IHL` của IPv4: tối thiểu phải đạt `5` (`20` byte), và mọi trường hợp `data_offset_words < 5` đều phải bị loại bằng `Err(ParseError::InvalidField)` trước khi tách `options` (`20..header_len`) và `payload` (`header_len..`). Tương tự, `UdpDatagram::parse` phải xác minh `8 <= declared_len <= raw.len()` trước khi trả về `&raw[8..declared_len]`.

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Giả sử bộ phân tích của bạn nhận được một khung Ethernet II dài `60` byte (không có thẻ VLAN, đã bỏ FCS), bên trong là một gói IPv4 có byte đầu tiên `raw[14] = 0x45`, `Total Length` (`raw[16..18]`) mang giá trị `0x001D` (`29` byte), giao thức `Protocol = 17` (UDP), theo sau bởi tiêu đề UDP có `Length = 9` và `1` byte dữ liệu `'A'` (`0x41`), phần còn lại tới hết byte thứ `59` là các byte `0x00`.

Hãy trả lời ba câu hỏi sau:
1. Gói tin này chứa bao nhiêu byte đệm Ethernet? Khi gọi `inspect_ethernet_ipv4(&frame)` của crate `ch41`, độ dài của `ipv4.payload` và `udp.payload` lần lượt bằng bao nhiêu?
2. Nếu một phiên bản lỗi của hàm IPv4 quên cắt theo `Total Length` mà viết `payload = &raw[header_len..]` nhưng kiểm tra `UDP Length <= raw.len()` vẫn đạt, điều gì xảy ra nếu kẻ tấn công đổi `UDP Length` thành `46` rồi nhét chữ ký độc hại vào `17` byte đệm phía sau gói UDP thật?
3. Nếu một biến thể tấn công khác đặt `raw[14] = 0x42` (tức `Version = 4`, `IHL = 2`), vì sao Rust vẫn *không* bị `panic` hay đọc tràn bộ nhớ dù parser quên kiểm tra `ihl < 5`, nhưng lỗ hổng bảo mật nào vẫn xảy ra?

- **Phân tích**:
  1. Khung Ethernet `60` byte gồm `14` byte tiêu đề Ethernet II và `46` byte không gian L3. Vì IPv4 khai báo `Total Length = 29` byte (`20` byte IPv4 + `9` byte UDP), nên có đúng `46 - 29 = 17` byte đệm Ethernet ở cuối khung. Nhờ `Ipv4Packet::parse` cắt lát `payload = &raw[20..29]`, độ dài `ipv4.payload` là đúng **`9` byte**, và `UdpDatagram::parse` trả về `udp.payload` là đúng **`1` byte** (`b"A"`), loại bỏ sạch `17` byte đệm!
  2. Nếu IPv4 không cắt tại `Total Length`, `ipv4.payload` sẽ phình từ `9` byte thành `46 - 20 = 26` byte. Khi đó, tầng UDP ngây thơ sẽ nhìn thấy lát cắt `26` byte thay vì `9` byte — cho phép dữ liệu ẩn trong vùng đệm Ethernet lọt vào hệ thống kiểm tra hoặc tạo ra **sai lệch giải mã (*Parser Differential*)** giữa cảm biến IDS (chấp nhận phần đệm) và máy chủ đích (nhân hệ điều hành chỉ đọc tới `Total Length = 29` của IPv4).
  3. Với `IHL = 2`, `header_len = 8 <= total_len (29) <= 46`. Mọi chỉ số cắt lát `&raw[8..29]` vẫn nằm hoàn toàn hợp lệ trong vùng nhớ `46` byte nên Rust **không panic** và không vi phạm an toàn bộ nhớ. Thế nhưng đó là **lỗi logic nghiêm trọng**: `ipv4.payload` sẽ bắt đầu ngay từ byte thứ `8` của chính tiêu đề IPv4 (`TTL`, `Protocol`, `Checksum`, `Source IP`, `Dest IP`), khiến lớp UDP đọc nhầm địa chỉ IP thành cổng nguồn/cổng đích! An toàn bộ nhớ không tự động thay thế cho kiểm chứng bất biến giao thức.
</details>

---

### 3. Thứ tự Byte Mạng, Căn lề Bộ nhớ (*Alignment*), Vì sao Cấm Ép Kiểu `#[repr(C)]` & Truyền Vòng đời `'a`

Một câu hỏi cực kỳ phổ biến của các lập trình viên xuất thân từ C/C++ khi bước sang Rust là: *"Tại sao trong C tôi chỉ cần khai báo một `struct __attribute__((packed)) Ipv4Hdr` rồi ép kiểu con trỏ thẳng lên mảng byte `(const struct Ipv4Hdr*)buf` để đọc một phát hết tất cả các trường, còn trong Rust lại phải tách từng cặp byte qua `u16::from_be_bytes`?"*

Câu trả lời nằm ở ba sự thật phần cứng và trình biên dịch mà cách viết ép kiểu con trỏ của C âm thầm che giấu (và thường gây lỗi khi đưa lên máy chủ thực tế):

| Rủi ro khi ép kiểu `&[u8]` sang `&T` (`unsafe` / `packed`) | Cách giải quyết sạch trong Rust 2024 (`u16::from_be_bytes`) |
|---|---|
| **1. Vi phạm căn lề bộ nhớ (*Unaligned Access UB*)**: Một `struct` bình thường chứa `u32` yêu cầu địa chỉ bộ nhớ chia hết cho `4` (`align_of::<u32>() == 4`). Nhưng tải trọng IPv4 sau khung Ethernet `14` byte bắt đầu ở địa chỉ **`base + 14` (không chia hết cho 4!)**. Giải tham chiếu con trỏ lệch chuẩn trong C/C++ hoặc `unsafe` Rust là **Hành vi bất định (UB)** tức thì — thậm chí gây sập `SIGBUS` trên một số cấu hình ARM/SPARC! | Hàm `u16::from_be_bytes([b0, b1])` hoặc `read_u32_at` đọc từ mảng byte thô `[u8; N]` vốn chỉ yêu cầu căn lề **`1` byte**. Bạn truyền vào bất kỳ offset lẻ nào (`14`, `15`, `27`...) đều **an toàn 100%** và hợp chuẩn mọi kiến trúc CPU. |
| **2. Lệch thứ tự byte (*Endianness*)**: Các trường trong mạng là **Big-Endian** (byte trọng số cao đi trước), còn CPU x86-64/ARM64 thông dụng là **Little-Endian**. Nếu ép kiểu trực tiếp vào `struct` rồi quên gọi `ntohs`/`ntohl` ở một trường duy nhất, giá trị `0x0050` (cổng `80`) lập tức biến thành `0x5000` (cổng `20480`)! | Buộc phải chọn tường minh `from_be_bytes` (cho mạng) hoặc `from_le_bytes` / `from_be_bytes` theo `Endian` (cho ELF/PE). Không thể vô tình đọc nhầm thứ tự byte mà không ghi rõ ý định trong mã nguồn. |
| **3. Ngộ nhận về hiệu năng**: Nhiều người sợ gọi `checked_slice` + `from_be_bytes` sẽ chậm hơn ép kiểu con trỏ C. | Trong bản phát hành tối ưu hóa (`--release` / LLVM `-O3`), chuỗi `u32::from_be_bytes` trên 4 byte liền kề được LLVM biên dịch thành **duy nhất một lệnh nạp không căn lề cộng lệnh đảo byte phần cứng** (`movbe` hoặc `mov` + `bswap` trên x86-64; `ldr` + `rev` trên ARM64) — tốc độ ngang ngửa tuyệt đối mà không đánh đổi bằng UB! |

#### Bẫy Tinh vi về Vòng đời `'a` trong Các Bộ Lặp Zero-Copy

Khi thiết kế một thư viện không sao chép như `PeFile<'a>` trong `code/ch41/src/main.rs`, có một cạm bẫy vòng đời cực kỳ tinh tế mà chính tác giả cũng dễ vấp nếu không nắm vững quy tắc suy luận vòng đời (*Lifetime Elision Rules*, [Chương 08](./chuong_08.md)).

Hãy nhìn vào phương thức `name_str` của `PeSectionHeader<'a>`:
```rust
pub struct PeSectionHeader<'a> {
    pub raw_name: &'a [u8],
    // ...
}
```
Nếu bạn viết chữ ký theo thói quen thông thường:
```rust,ignore
pub fn name_str(&self) -> &str // SAI! Rust suy luận thành: fn name_str<'b>(&'b self) -> &'b str
```
Lúc này, giá trị `&str` trả về bị **trói chặt vào thời gian sống `'b` của tham chiếu `&self`** (tức chính đối tượng tạm `PeSectionHeader` sinh ra trong vòng lặp), chứ không mang thời gian sống `'a` của bộ đệm tệp PE gốc! Hậu quả là ngay khi bạn gọi một đường ống iterator chuẩn mực:
```rust,ignore
let names: Vec<&str> = pe.sections().map(|sec| sec.name_str()).collect(); // LỖI E0515!
```
Trình biên dịch lập tức báo **`E0515: cannot return value referencing function parameter sec`**, bởi vì biến `sec` sống cục bộ bên trong closure `.map(|sec| ...)` và bị hủy cuối mỗi bước lặp, trong khi `Vec<&str>` muốn giữ các con trỏ chuỗi sống lâu hơn closure!

Cách sửa duy nhất và chính xác tuyệt đối là **gắn thẳng tham số vòng đời `'a` của dữ liệu gốc vào kiểu trả về**:
```rust
pub struct DemoSec<'a> {
    pub raw_name: &'a [u8],
}

impl<'a> DemoSec<'a> {
    pub fn name_str(&self) -> &'a str {
        let end = self.raw_name.iter().position(|&b| b == 0).unwrap_or(self.raw_name.len());
        std::str::from_utf8(&self.raw_name[..end]).unwrap_or("<non-utf8>")
    }
}
```
Khi trả về `&'a str`, bạn thông báo chính xác với bộ kiểm tra mượn rằng: chuỗi `&str` này mượn trực tiếp từ vùng nhớ tệp PE gốc `'a` chứ không hề mượn từ cấu trúc `DemoSec` tạm thời. Nhờ đó, `pe.sections().map(|s| s.name_str()).collect::<Vec<&str>>()` biên dịch trơn tru, giữ nguyên đặc tính không cấp phát `String` nào trên Heap!

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Xét một khung Ethernet II dài `60` byte được lưu trong biến cục bộ `let mut pkt = vec![0u8; 60];`. Giả sử bạn gọi `let parsed = inspect_ethernet_ipv4(&pkt)?;` và muốn trích xuất lát cắt `tcp.payload` để phân tích sau.

Hãy trả lời ba câu hỏi sau:
1. Vì sao tiêu đề IPv4 nằm bên trong một khung Ethernet II chuẩn (không VLAN) lại bắt đầu ở độ lệch `14` byte — một địa chỉ **không chia hết cho `4` hay `8`**? Nếu trong C bạn ép kiểu `(const uint32_t*)(pkt.data() + 14 + 12)` để đọc địa chỉ IP nguồn 32-bit, rủi ro gì xảy ra so với `read_u32_at` của Rust?
2. Nếu bạn viết `let payload = parsed.tcp_payload();` rồi ngay dòng kế tiếp gọi `pkt[0] = 0xFF;` trước khi `println!("{:?}", payload);`, trình biên dịch Rust báo lỗi gì và vì sao quy tắc đó lại bảo vệ chương trình không sao chép?
3. Giả sử một cấu trúc `PacketSummary<'a>` chứa trường `pub app_data: &'a [u8]`, nhưng phương thức `pub fn data(&self) -> &[u8]` quên ghi `'a` ở giá trị trả về. Điều gì xảy ra khi bạn viết `let data_ref = parse(&pkt)?.data();` rồi đánh rơi biến trung gian `InspectedPacket` ở cuối dòng đó?

- **Phân tích**:
  1. Tiêu đề Ethernet II chuẩn gồm `6 + 6 + 2 = 14` byte (`14 ≡ 2 mod 4`). Do đó mọi trường 32-bit (`Total Length` + `Identification`, `Source IP`, `Dest IP` tại `14 + 12 = 26`) đều nằm ở **địa chỉ lẻ bội `2` (không căn lề 4 byte)**! Trong chuẩn C/C++, ép kiểu con trỏ `*const u32` không căn lề và giải tham chiếu là **Hành vi bất định (UB)** — trình tối ưu hóa có quyền giả định con trỏ luôn chia hết cho 4 hoặc sinh lệnh SIMD yêu cầu căn lề làm sập chương trình (`SIGBUS`/`SIGSEGV`). Trong Rust, `from_be_bytes` thao tác trên `[u8; 4]` có căn lề `1` byte nên hợp lệ 100% và vẫn được LLVM hạ xuống một lệnh nạp + đảo byte phần cứng duy nhất.
  2. Trình biên dịch chặn đứng bằng lỗi **`E0502: cannot borrow pkt as mutable because it is also borrowed as immutable`**. Vì `payload` vẫn giữ một tham chiếu chia sẻ bất biến `&'a [u8]` trỏ thẳng vào bộ đệm `pkt` (chứ không phải bản sao riêng), việc cho phép ghi đè `pkt[0]` hay gọi `pkt.clear()` sẽ làm hỏng hoặc mất hiệu lực lát cắt mà `payload` đang nhìn vào.
  3. Vì chữ ký `fn data(&self) -> &[u8]` trói vòng đời đầu ra vào `&self` (chứ không phải `'a`), giá trị `InspectedPacket` tạm thời sinh ra trước dấu `.data()` sẽ bị hủy ngay tại dấu `;` cuối dòng! Trình biên dịch lập tức báo lỗi **`E0716: temporary value dropped while borrowed`** dù trên thực tế lát cắt `app_data` trỏ vào `pkt` vẫn còn sống. Viết đúng thành `pub fn data(&self) -> &'a [u8]` giải phóng hoàn toàn kết quả trả về khỏi tuổi thọ của vỏ bọc trung gian.
</details>

---

### 4. Giải phẫu Nhị phân Đa Kiến trúc: Linux ELF (`ELF32`/`ELF64`, LE/BE) & Windows PE (`MZ`/`e_lfanew`/`PE32+`)

Khi chuyển từ phân tích gói tin mạng (vốn cố định chuẩn Big-Endian) sang phân tích tệp nhị phân thực thi trên đĩa, độ phức tạp nhảy vọt lên một bậc: bản thân **tiêu đề tệp tự quy định cách giải mã chính nó**! Một bộ giải mã chỉ dùng một bộ offset cứng hoặc một hàm `from_le_bytes` duy nhất chắc chắn thất bại trên một nửa thế giới phần mềm.

Hãy đối chiếu chi tiết bản đồ byte của hai chuẩn tệp thực thi chủ lực **Linux ELF** và **Windows PE/COFF** mà crate `ch41` triển khai hoàn chỉnh:

```text
SO SÁNH BỐ CỤC TIÊU ĐỀ NHỊ PHÂN LINUX ELF (32/64-BIT) VÀ WINDOWS PE/COFF
────────────────────────────────────────────────────────────────────────────────────────────
[A. LINUX ELF HEADER (`Elf32_Ehdr` = 52B vs `Elf64_Ehdr` = 64B)]
  Offset  0..4  : Magic Bytes [0x7F, 'E', 'L', 'F']
  Offset  4     : `EI_CLASS`  (1 = ELF32 -> 52B, 2 = ELF64 -> 64B)  ──► ĐỔI TOÀN BỘ OFFSET SAU!
  Offset  5     : `EI_DATA`   (1 = Little-Endian, 2 = Big-Endian)   ──► ĐỔI CÁCH ĐỌC MỌI SỐ!
  Offset  6     : `EI_VERSION` (luôn = 1) │ Offset 7: `EI_OSABI`
  Offset 16..18 : `e_type`    (2=EXEC, 3=DYN/PIE) │ 18..20: `e_machine` (0x03=x86, 0x3E=x64, 0xB7=ARM64)
  Offset 20..24 : `e_version` (= 1)
  ┌─────────────────────────┬──────────────────────────┬──────────────────────────┐
  │ Trường dữ liệu          │ Vị trí trên ELF32 (52B)  │ Vị trí trên ELF64 (64B)  │
  ├─────────────────────────┼──────────────────────────┼──────────────────────────┤
  │ `e_entry` (Điểm nhập)   │ 24..28 (4 byte!)         │ 24..32 (8 byte!)         │
  │ `e_phoff` (Bảng PHDR)   │ 28..32 (4 byte!)         │ 32..40 (8 byte!)         │
  │ `e_shoff` (Bảng SHDR)   │ 32..36 (4 byte!)         │ 40..48 (8 byte!)         │
  │ `e_phentsize`/`e_phnum` │ 42..44 / 44..46          │ 54..56 / 56..58          │
  │ `e_shentsize`/`e_shnum` │ 46..48 / 48..50          │ 58..60 / 60..62          │
  └─────────────────────────┴──────────────────────────┴──────────────────────────┘
  Program Header (`PT_LOAD = 1`): Kiểm tra cờ `p_flags`: có vừa `PF_W (0x2)` vừa `PF_X (0x1)`?

[B. WINDOWS PE/COFF (`MZ` -> `e_lfanew` -> `PE\0\0` -> COFF -> Optional Header -> Sections)]
  Offset 0x00..0x02 : DOS Magic `'M' 'Z'` (0x4D, 0x5A)
  Offset 0x02..0x3C : DOS Header + MS-DOS Stub ("This program cannot be run in DOS mode")
  Offset 0x3C..0x40 : `e_lfanew` (u32 Little-Endian) ──► Nhảy tới vị trí `pe_off`!
  Offset pe_off+0..4: PE Signature `"PE\0\0"` (`[0x50, 0x45, 0x00, 0x00]`)
  Offset pe_off+4   : COFF File Header (20 byte):
                        `+0`: Machine (`0x014C`=x86, `0x8664`=AMD64, `0xAA64`=ARM64)
                        `+2`: `NumberOfSections` | `+16`: `SizeOfOptionalHeader` | `+18`: Flags (DLL=0x2000)
  Offset opt_off    : Optional Header (Magic `+0`: `0x010B`=PE32 vs `0x020B`=PE32+):
                        `+16`: `AddressOfEntryPoint` (RVA 32-bit)
                        `+28` (PE32, 4B) hoặc `+24` (PE32+, 8B): `ImageBase`
  Offset sec_off    : Bảng Section (`opt_off + SizeOfOptionalHeader`, mỗi mục 40 byte):
                        `+0..8`: Name (`".text\0\0\0"`) | `+8`: VirtualSize | `+12`: VirtualAddress (RVA)
                        `+16`: SizeOfRawData | `+20`: PointerToRawData | `+36`: Characteristics (W^X?)
```

Hãy phân tích bốn điểm mấu chốt về kiến trúc và bảo mật từ sơ đồ ELF/PE ở trên:

1. **Giải mã đa hình theo `EI_CLASS` và `EI_DATA` của ELF**:
   Trên kiến trúc `ELF32`, địa chỉ điểm khởi chạy `e_entry` chỉ dài `4` byte (`24..28`), và ngay sau nó ở `28..32` đã là `e_phoff` (offset trỏ tới bảng Program Header). Nếu một bộ giải mã cẩu thả luôn đọc `8` byte tại offset `24` cho mọi tệp ELF, nó sẽ **trộn 4 byte của `e_phoff` vào 4 byte cao của `e_entry`** trên toàn bộ tệp 32-bit! Tương tự, vị trí `e_phentsize` và `e_phnum` cũng bị trượt tận `12` byte giữa `ELF32` (`42..46`) và `ELF64` (`54..58`), và cấu trúc bản ghi `Elf32_Phdr` (`32` byte, trong đó `p_flags` nằm gần cuối ở offset `+24`) hoàn toàn khác `Elf64_Phdr` (`56` byte, trong đó `p_flags` chuyển lên ngay sau `p_type` ở offset `+4` nhằm tối ưu căn lề 8 byte!). Ngoài ra, giá trị `EI_DATA = 2` (Big-Endian trên PowerPC, MIPS hoặc s390x) yêu cầu đọc mọi trường số nguyên bằng `from_be_bytes`.

2. **Di sản DOS & Cơ chế nhảy hai bước `e_lfanew` của Windows PE**:
   Trong một tệp `.exe` hoặc `.dll` của Windows, bạn không thể đọc các trường PE tại các offset cố định từ đầu tệp, bởi kích thước của đoạn mã MS-DOS Stub đứng trước có thể thay đổi giữa các trình liên kết (*linker*) hoặc thậm chí chứa thêm chữ ký Rich Header của MSVC. Do đó, tại offset `0x3C` (cuối DOS Header `64` byte) nằm một con trỏ 4 byte Little-Endian gọi là `e_lfanew`. Tuy nhiên, vì `e_lfanew` nằm trong tệp đầu vào do kẻ tấn công chế tác, một bộ giải mã an toàn phải thực hiện **ba lớp phòng thủ** trước khi nhảy:
   - Chặn **`e_lfanew < 64`**: ngăn trường hợp kẻ tấn công trỏ ngược `e_lfanew` vào bên trong chính DOS Header (`0..64`) tạo vùng đọc chồng chéo (*overlapping headers* — kỹ thuật phổ biến để chế tạo tệp *PE polyglot*).
   - Chống **tràn cộng số học (*Integer Overflow*)**: nếu đặt `e_lfanew = 0xFFFF_FFF0`, trong C trên nền 32-bit (hoặc phép cộng không kiểm tra tràn) `e_lfanew + 24` có thể quay vòng thành `8`, vượt qua phép kiểm tra `end <= data.len()`! Hàm `checked_slice` của `ch41` dùng `offset.checked_add(len)` để trả ngay `Err(ParseError::ArithmeticOverflow)`.
   - Kiểm tra cả **phép nhân bảng (`count * entry_size`)**: cả `phnum * phentsize` của ELF lẫn `number_of_sections * 40` của PE đều dùng `checked_mul` + `checked_slice` ngay tại `parse()` trước khi tạo iterator không sao chép.

3. **Dịch địa chỉ RVA sang vị trí trên đĩa (*RVA-to-FileOffset Translation*)**:
   Khi bạn muốn nhảy thẳng tới mã máy tại `AddressOfEntryPoint` của một tệp `.exe` Windows (hoặc tìm bảng Export/Import để kiểm toán API hệ thống), giá trị `AddressOfEntryPoint` là một **RVA (*Relative Virtual Address*)** — độ lệch khi tệp đã được trình nạp Windows ánh xạ lên RAM (sau `ImageBase`), **không phải vị trí byte trên đĩa**! Lý do là trên RAM các section thường được căn lề trang `0x1000` (`4 KiB`), còn trên đĩa chúng được nén sát theo căn lề tệp `0x200` (`512` byte). Hàm `PeFile::rva_to_file_offset` duyệt qua bảng Section để tìm section chứa khoảng `[VirtualAddress .. VirtualAddress + span)`, tính hiệu `delta = rva - sec.virtual_address`, kiểm tra `delta < sec.size_of_raw_data`, rồi trả về `sec.pointer_to_raw_data + delta`. Đây là phép toán nền tảng của mọi công cụ dịch ngược từ Ghidra, IDA Pro tới `objdump`.

4. **Kiểm toán Chính sách `W^X` (*Write XOR Execute*) Phát hiện Packer & Shellcode**:
   Như đã phân tích ở [Chương 37](./chuong_37.md) và [Chương 42](./chuong_42.md), mọi trình biên dịch sạch hiện đại đều phân tách nghiêm ngặt trang mã chỉ đọc & thực thi (`R-X` cho `.text`) khỏi trang dữ liệu chỉ đọc & ghi (`RW-` cho `.data`/`.bss`). Khi kiểm tra các phân đoạn `PT_LOAD` trong ELF (hoặc các Section trong PE), nếu phát hiện bất kỳ phân đoạn nào bật đồng thời cả **quyền Ghi (`W`) và quyền Thực thi (`X`)** (`PF_W | PF_X` ở ELF hoặc `0x8000_0000 | 0x2000_0000` ở PE — điển hình như section `UPX0` của trình nén UPX hoặc mã độc tự giải mã trên bộ nhớ), `is_wx_violation()` lập tức gióng chuông cảnh báo trong quy trình phân loại tệp khả nghi.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Một chuyên gia phân tích mã độc nhận được một tệp đáng ngờ tên `bao_cao_tai_chinh.pdf` dài `128` byte gửi qua email. Khi kiểm tra thập lục phân, tệp có:
- Byte `0..2` = `0x4D, 0x5A` (`MZ`), byte `0x3C..0x40` = `0xFFFF_FFF0` (biểu diễn Little-Endian `F0 FF FF FF`).
- Một mẫu thứ hai là tệp ELF `72` byte hợp lệ ở định dạng `ELF32` Little-Endian (`EI_CLASS = 1`, `EI_DATA = 1`), đặt `e_entry = 0x0804_8000` tại byte `24..28` và `e_phoff = 0x34` (`52`) tại byte `28..32`.

Hãy trả lời ba câu hỏi:
1. Vì sao một parser C chạy trên kiến trúc 32-bit (với `size_t` 32-bit) có thể bị qua mặt nếu viết `if (e_lfanew + 4 > file_len) return ERR;` trên mẫu thứ nhất, và `PeFile::parse` trong `ch41` chặn mẫu này ở bước nào?
2. Trên mẫu ELF32 thứ hai, nếu một parser lỗi luôn gọi `read_u64_at(raw, 24, Endian::Little)` thay vì kiểm tra `EI_CLASS`, giá trị `entry_point` bị đọc sai thành con số hex nào?
3. Giả sử một tệp PE32+ hợp lệ có `AddressOfEntryPoint = 0x1050` và section `.text` có `VirtualAddress = 0x1000`, `VirtualSize = 0x200`, `SizeOfRawData = 0x100`, `PointerToRawData = 0x400`. Mã lệnh khởi đầu của chương trình nằm ở byte thứ mấy tính từ đầu tệp trên đĩa? Nếu đặt một `AddressOfEntryPoint = 0x1150` (nằm trong phần mở rộng BSS zero-filled của `.text`), `rva_to_file_offset` trả về gì?

- **Phân tích**:
  1. Trên kiến trúc 32-bit, phép cộng không dấu `0xFFFF_FFF0u32 + 4` cho kết quả `0xFFFF_FFF4` (chưa tràn), nhưng nếu đọc bảng COFF (`+ 24` byte) thì `0xFFFF_FFF0 + 24 = 0x0000_0008` (**tràn vòng về `8 <= 128`!**). Phép kiểm tra `end > file_len` lúc đó trả kết quả *đạt* một cách dối trá, dẫn tới đọc tràn hoặc tham chiếu sai vị trí! Trong `ch41`, hàm `checked_slice` dùng `offset.checked_add(len)` nên trên bất kỳ hệ thống 32-bit nào (hoặc 64-bit khi kiểm tra giới hạn `raw.len() = 128`), `PeFile::parse` đều từ chối ngay bằng `Err(ParseError::ArithmeticOverflow)` hoặc `Err(ParseError::UnexpectedEof)`. Đồng thời `detect_binary_kind` sẽ **không** bị lừa nhận nhầm một chuỗi văn bản bắt đầu bằng `"MZ"` là tệp PE hoàn chỉnh nếu thiếu chữ ký `"PE\0\0"` và cấu trúc COFF/Optional hợp lệ.
  2. Vì ở ELF32, `e_entry` chiếm `24..28` (`0x0804_8000`) còn `e_phoff` chiếm `28..32` (`0x0000_0034`), việc đọc luôn 8 byte Little-Endian từ `24..32` sẽ ghép `0x0000_0034` làm 32 bit cao và `0x0804_8000` làm 32 bit thấp, sinh ra địa chỉ giả mạo hoàn toàn sai là **`0x0000_0034_0804_8000`**!
  3. Với RVA `0x1050`: `delta = 0x1050 - 0x1000 = 0x50 < SizeOfRawData (0x100)`, nên vị trí thực tế trên đĩa là `PointerToRawData (0x400) + 0x50 = 0x450` (byte thứ `1104`). Với RVA `0x1150`: `delta = 0x150 >= SizeOfRawData (0x100)` — tức địa chỉ này thuộc vùng bộ nhớ chưa khởi tạo được hệ điều hành điền số `0` lúc nạp lên RAM chứ **không tồn tại byte tương ứng trên đĩa**, nên `rva_to_file_offset` trả về chính xác **`None`**.
</details>

---

### 5. Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

Sự khác biệt cốt lõi khi xây dựng bộ phân tích gói tin và định dạng nhị phân giữa các hệ sinh thái ngôn ngữ không nằm ở vòng lặp đọc byte, mà nằm ở câu hỏi: **liệu ngôn ngữ đó có ép bạn trả cái giá của sao chép bộ nhớ (*GC / Heap Copy*) hay cái giá của Hành vi bất định (*UB / Buffer Overread*) để đạt được tốc độ không sao chép hay không?**

| Khía cạnh kỹ thuật | `C / C++` (Ép kiểu con trỏ + `memcpy`) | `Python / JS / Go` (`memoryview`, `Buffer`, `encoding/binary`) | `Rust 2024` (`ch41`: `&'a [u8]` + `#![forbid(unsafe_code)]`) |
|---|---|---|---|
| **Tốc độ Zero-Copy & Căn lề bộ nhớ** | Nhanh tối đa nhưng ép kiểu `(struct iphdr*)buf` gây **UB lệch căn lề** (*unaligned pointer UB*) và phụ thuộc byte đệm struct từng trình biên dịch. | Python/JS muốn tạo đối tượng cấu trúc thường phải cấp phát object trên Heap; Go `encoding/binary.Read` dùng *reflection* chậm và có thể ép lát cắt trốn lên Heap (*heap escape*). | **`&'a [u8]` + `from_be_bytes`**: `0` cấp phát Heap, `0` UB căn lề (chỉ cần align `1`), LLVM hạ xuống **1 lệnh `mov` + `bswap`/`rev`** ngang ngửa C tối ưu nhất. |
| **An toàn trước đầu vào cắt cụt & tràn số học** | Quên một phép kiểm tra độ dài hoặc tràn phép cộng `e_lfanew + len` dẫn tới đọc lén vùng nhớ lân cận (**Heartbleed**) hoặc sập `SIGSEGV`. | Đọc quá biên ném ngoại lệ / `panic` lúc chạy; không có ép kiểu tĩnh phân biệt trường đã kiểm chứng với dữ liệu thô chưa kiểm tra. | **`checked_slice` + `checked_add` + `checked_mul`**: mọi phép nhảy offset đều trả về `Result<_, ParseError>` tường minh; không thể đọc tràn biên ngay cả trên tệp độc hại. |
| **Vòng đời bộ đệm gốc & Con trỏ treo (*UAF*)** | Giữ con trỏ `const uint8_t *payload` sau khi `free(packet)` gây **Use-After-Free** âm thầm khi bộ đệm NIC được tái sử dụng cho gói tin kế tiếp. | Bộ dọn rác (GC) phải giữ sống toàn bộ mảng `64 KiB` chỉ vì một tham chiếu nhỏ tới `4` byte payload (gây phình RAM âm thầm). | **Vòng đời `'a` tĩnh**: bộ kiểm tra mượn chứng minh tĩnh bộ đệm gốc không thể bị hủy hay sửa (`E0502`/`E0597`) chừng nào `InspectedPacket<'a>` còn sống; `0` chi phí GC! |
| **Truyền chuỗi tên Section không cấp phát** | Trả về `char*` trỏ vào trường 8 byte `.text123` không có ký tự `\0` kết thúc gây lỗi đọc tràn `strlen()` kinh điển của C! | Phải cấp phát `String` mới trên Heap (`bytes.decode()` / `string(...)`) cho mỗi section. | **`PeSectionHeader::name_str(&self) -> &'a str`**: cắt đúng vị trí `\0` đầu tiên hoặc tới hết `8` byte, trả về `&'a str` thẳng vào tệp gốc, **không cần `\0` và không cấp phát Heap**. |

#### Năm Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Dùng `unsafe` ép kiểu lát cắt byte `&[u8]` trực tiếp thành `&MyHeader` (`#[repr(C)]`)**:
   - ❌ **Đối mẫu**: Dùng `unsafe { &*(raw.as_ptr() as *const Ipv4Raw) }` để đọc tiêu đề IPv4 — gãy tức khắc vì lệch căn lề tại offset `14` của Ethernet, sai thứ tự byte trên máy Little-Endian, và làm sập nếu `raw.len() < size_of::<Ipv4Raw>()`.
   - ✅ **Chuẩn mực**: Viết hàm giải mã từ lát cắt `&[u8]` qua `checked_slice` + `u16::from_be_bytes` / `u32::from_be_bytes` dưới lá chắn `#![forbid(unsafe_code)]`. Mã vừa an toàn tuyệt đối, vừa độc lập hoàn toàn với kiến trúc CPU đích.
2. **Cộng trực tiếp `offset + len > data.len()` bằng số nguyên thô rồi cắt `&data[offset..offset + len]`**:
   - ❌ **Đối mẫu**: Viết `if offset + len > data.len() { ... }` rồi đọc `&data[offset..offset + len]` — trong bản phát hành tắt kiểm tra tràn (hoặc khi `offset` lấy từ `u32` ép lên `usize` trên kiến trúc 32-bit), `0xFFFF_FFF0 + 20` quay vòng thành `4`, vượt qua phép kiểm tra rồi gây `panic` hoặc lỗi đọc sai!
   - ✅ **Chuẩn mực**: Dùng duy nhất một hàm rào `checked_slice(data, offset, len, context)` sử dụng `offset.checked_add(len)` và `count.checked_mul(stride)` để biến cả tràn số lẫn cụt dữ liệu thành `Err(ParseError)` tường minh.
3. **Nhân bản payload thành `Vec<u8>` hoặc `String` bên trong struct phân tích**:
   - ❌ **Đối mẫu**: Khai báo `struct ParsedPacket { payload: Vec<u8> }` rồi gọi `raw[hdr..total].to_vec()`, buộc mọi gói tin đi qua tường lửa đều phải xin cấp phát trên Heap.
   - ✅ **Chuẩn mực**: Gắn tham số vòng đời `struct Ipv4Packet<'a> { payload: &'a [u8], ... }` và trả về bộ lặp lười (`ElfPhdrIter<'a>`, `PeSectionIter<'a>`) để toàn bộ đường ống phân tích chạy hoàn toàn trên thanh ghi và Stack.
4. **Cứng hóa offset ELF64 hoặc đọc `ImageBase` giống nhau cho PE32 và PE32+**:
   - ❌ **Đối mẫu**: Luôn cắt `[24..32]` cho `e_entry` của mọi tệp ELF hoặc đọc `u64` tại `+24` cho cả PE32 lẫn PE32+ — làm trộn lẫn `e_phoff` vào `e_entry` trên ELF32 và đọc lệch `ImageBase` trên toàn bộ tệp Windows 32-bit.
   - ✅ **Chuẩn mực**: Phân nhánh tường minh theo `ElfClass` (`Elf32` vs `Elf64`), `Endian` (`EI_DATA`), và `OptionalHeader.Magic` (`0x010B` vs `0x020B`), với từng hằng số độ lệch được kiểm chứng qua unit test cho cả bốn biến thể.
5. **Đặt nhầm vòng đời `&self` thay cho `'a` trên phương thức trích xuất lát cắt con**:
   - ❌ **Đối mẫu**: Viết `pub fn name_str(&self) -> &str` trên `PeSectionHeader<'a>`, khiến chuỗi trả về bị ràng buộc vào biến lặp tạm `sec` và chặn toàn bộ các phép `.map(|s| s.name_str()).collect()`.
   - ✅ **Chuẩn mực**: Ghi tường minh `pub fn name_str(&self) -> &'a str` để truyền thẳng thời gian sống dài `'a` của vùng đệm nguồn ra bên ngoài cấu trúc tạm.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Trước khi khảo sát trọn vẹn kiến trúc crate `ch41`, bạn hãy tự tay biên dịch và chạy lần lượt **5 thí nghiệm độc lập** dưới đây bằng `rustc --edition 2024` (mỗi thí nghiệm tập trung chứng minh một cơ chế cốt lõi bằng số liệu địa chỉ và hành vi thực tế, hoàn toàn ngoại tuyến):

### Thí nghiệm 1: Chứng minh Không Sao Chép (*Zero-Copy Pointer Provenance*) & Kích thước Con trỏ Béo

Thí nghiệm này dựng một khung Ethernet II + VLAN `802.1Q` + IPv4 + TCP trên bộ đệm gốc, cắt lát qua cả 3 tầng giao thức rồi đo **địa chỉ con trỏ bộ nhớ thật (`.as_ptr() as usize`)** và kích thước struct trên Stack để chứng minh: không hề có một byte nào được sao chép hay cấp phát lên Heap.

```rust
use std::mem::size_of;

struct ZeroCopyView<'a> {
    eth_payload: &'a [u8],
    ip_payload: &'a [u8],
    tcp_payload: &'a [u8],
}

fn slice_three_layers<'a>(frame: &'a [u8]) -> Option<ZeroCopyView<'a>> {
    // 14B Ethernet II + 4B 802.1Q VLAN = 18B
    let eth_payload = frame.get(18..)?;
    // IPv4 IHL = 5 (20B), Total Length = bytes 2..4
    let ihl = ((eth_payload.first()? & 0x0F) as usize) * 4;
    let total_len = u16::from_be_bytes([*eth_payload.get(2)?, *eth_payload.get(3)?]) as usize;
    if ihl < 20 || total_len < ihl || total_len > eth_payload.len() {
        return None;
    }
    let ip_payload = &eth_payload[ihl..total_len];
    // TCP Data Offset = 5 (20B)
    let tcp_hdr_len = (((*ip_payload.get(12)? >> 4) & 0x0F) as usize) * 4;
    if tcp_hdr_len < 20 || tcp_hdr_len > ip_payload.len() {
        return None;
    }
    let tcp_payload = &ip_payload[tcp_hdr_len..];
    Some(ZeroCopyView { eth_payload, ip_payload, tcp_payload })
}

fn main() {
    let mut frame = vec![0u8; 18 + 20 + 20 + 5 + 7]; // +7B padding cuối Ethernet!
    frame[18] = 0x45; // Ver=4, IHL=5
    frame[18 + 2..18 + 4].copy_from_slice(&45u16.to_be_bytes()); // TotalLen = 45 (20+20+5)
    frame[18 + 20 + 12] = 5 << 4; // TCP DataOffset = 5
    frame[58..63].copy_from_slice(b"HELLO");

    let view = slice_three_layers(&frame).unwrap();
    let base = frame.as_ptr() as usize;

    assert_eq!(size_of::<&[u8]>(), 16); // Fat pointer = (ptr + len) = 16 byte trên 64-bit
    assert_eq!(size_of::<ZeroCopyView<'_>>(), 48);
    assert_eq!(view.eth_payload.as_ptr() as usize - base, 18);
    assert_eq!(view.ip_payload.as_ptr() as usize - base, 38);
    assert_eq!(view.tcp_payload.as_ptr() as usize - base, 58);
    assert_eq!(view.tcp_payload, b"HELLO"); // 7 byte đệm ở 63..70 bị loại sạch!
    println!(
        "Thí nghiệm 1 OK: offset(eth={}, ip={}, tcp={}), stack_view={}B, payload={:?}",
        view.eth_payload.as_ptr() as usize - base,
        view.ip_payload.as_ptr() as usize - base,
        view.tcp_payload.as_ptr() as usize - base,
        size_of::<ZeroCopyView<'_>>(),
        std::str::from_utf8(view.tcp_payload).unwrap()
    );
}
```

### Thí nghiệm 2: Phòng thủ Trước Gói Tin Dị Dạng (`IHL < 5`, `Total Length` Lệch) & Tổng Kiểm tra RFC 1071

Thí nghiệm này cài đặt trực tiếp thuật toán tổng kiểm tra bù 1 RFC 1071 cho tiêu đề IPv4, chứng minh đặc tính bất biến `checksum(header_with_csum) == 0`, đồng thời thử nghiệm lật đúng `1` bit trên địa chỉ IP và bơm `IHL = 2` để kiểm chứng hàng rào phòng thủ.

```rust
fn ipv4_checksum_ones_complement(hdr: &[u8]) -> u16 {
    let mut sum: u32 = 0;
    let mut i = 0;
    while i + 1 < hdr.len() {
        sum += u16::from_be_bytes([hdr[i], hdr[i + 1]]) as u32;
        i += 2;
    }
    if i < hdr.len() {
        sum += (hdr[i] as u32) << 8;
    }
    while (sum >> 16) != 0 {
        sum = (sum & 0xFFFF) + (sum >> 16);
    }
    !(sum as u16)
}

fn validate_ipv4_min(pkt: &[u8]) -> Result<&[u8], &'static str> {
    if pkt.len() < 20 { return Err("quá ngắn"); }
    let ver = pkt[0] >> 4;
    let ihl = (pkt[0] & 0x0F) as usize;
    if ver != 4 { return Err("sai version"); }
    if ihl < 5 { return Err("IHL < 5: chồng lấn tiêu đề!"); }
    let hdr_len = ihl * 4;
    let total_len = u16::from_be_bytes([pkt[2], pkt[3]]) as usize;
    if total_len < hdr_len || total_len > pkt.len() {
        return Err("Total Length lệch biên");
    }
    if ipv4_checksum_ones_complement(&pkt[..hdr_len]) != 0 {
        return Err("sai tổng kiểm tra RFC 1071");
    }
    Ok(&pkt[hdr_len..total_len])
}

fn main() {
    let mut pkt = [
        0x45, 0x00, 0x00, 24, 0x00, 0x01, 0x40, 0x00, 64, 17, 0x00, 0x00,
        192, 168, 1, 10, 10, 0, 0, 5, b'T', b'E', b'S', b'T',
    ];
    let csum = ipv4_checksum_ones_complement(&pkt[..20]);
    pkt[10..12].copy_from_slice(&csum.to_be_bytes());
    assert_eq!(validate_ipv4_min(&pkt), Ok(&b"TEST"[..]));

    // Lật 1 bit ở IP đích -> phát hiện tức thì!
    let mut flipped = pkt;
    flipped[19] ^= 0x01;
    assert_eq!(validate_ipv4_min(&flipped), Err("sai tổng kiểm tra RFC 1071"));

    // Gói IHL = 2 âm mưu đẩy payload đè lên tiêu đề -> chặn!
    let mut evil_ihl = pkt;
    evil_ihl[0] = 0x42;
    assert_eq!(validate_ipv4_min(&evil_ihl), Err("IHL < 5: chồng lấn tiêu đề!"));
    println!("Thí nghiệm 2 OK: RFC 1071 checksum=0x{csum:04X}, phát hiện 1-bit flip và IHL=2.");
}
```

### Thí nghiệm 3: Giải mã ELF Đa Lớp (`ELF32`/`ELF64`) & Đa Endian (`LE`/`BE`)

Thí nghiệm này tạo ba tiêu đề ELF tổng hợp đại diện cho ba kiến trúc thực tế: `ELF64 Little-Endian` (x86-64), `ELF32 Little-Endian` (i386 — chứng minh không bị trộn `e_phoff` vào `e_entry`), và `ELF64 Big-Endian` (PowerPC), sau đó dùng một hàm duy nhất giải mã chính xác cả ba.

```rust
fn decode_u64(data: &[u8], off: usize, size8: bool, big_endian: bool) -> u64 {
    match (size8, big_endian) {
        (true, false) => u64::from_le_bytes(data[off..off + 8].try_into().unwrap()),
        (true, true) => u64::from_be_bytes(data[off..off + 8].try_into().unwrap()),
        (false, false) => u32::from_le_bytes(data[off..off + 4].try_into().unwrap()) as u64,
        (false, true) => u32::from_be_bytes(data[off..off + 4].try_into().unwrap()) as u64,
    }
}

fn quick_elf_entry(raw: &[u8]) -> Result<(bool, bool, u64), &'static str> {
    if raw.len() < 16 || raw[0..4] != [0x7F, b'E', b'L', b'F'] { return Err("không phải ELF"); }
    let is_64 = match raw[4] { 1 => false, 2 => true, _ => return Err("EI_CLASS sai") };
    let is_be = match raw[5] { 1 => false, 2 => true, _ => return Err("EI_DATA sai") };
    let min_len = if is_64 { 64 } else { 52 };
    if raw.len() < min_len { return Err("ELF bị cắt cụt"); }
    Ok((is_64, is_be, decode_u64(raw, 24, is_64, is_be)))
}

fn main() {
    let mut elf32_le = [0u8; 52];
    elf32_le[0..4].copy_from_slice(&[0x7F, b'E', b'L', b'F']);
    elf32_le[4] = 1; elf32_le[5] = 1;
    elf32_le[24..28].copy_from_slice(&0x0804_8000u32.to_le_bytes()); // e_entry
    elf32_le[28..32].copy_from_slice(&0x0000_0034u32.to_le_bytes()); // e_phoff phải bị tách rời!

    let mut elf64_be = [0u8; 64];
    elf64_be[0..4].copy_from_slice(&[0x7F, b'E', b'L', b'F']);
    elf64_be[4] = 2; elf64_be[5] = 2; // Big-Endian PowerPC
    elf64_be[24..32].copy_from_slice(&0x1000_0000_0000_0080u64.to_be_bytes());

    assert_eq!(quick_elf_entry(&elf32_le), Ok((false, false, 0x0804_8000)));
    assert_eq!(quick_elf_entry(&elf64_be), Ok((true, true, 0x1000_0000_0000_0080)));
    println!("Thí nghiệm 3 OK: ELF32 LE entry=0x08048000 (không dính e_phoff), ELF64 BE đọc chuẩn!");
}
```

### Thí nghiệm 4: Theo Dấu Con trỏ `e_lfanew` Windows PE, Chống Tràn Cộng & Dịch Địa chỉ RVA

Thí nghiệm này dựng một tệp `PE32+` tối giản chứa chữ ký `MZ`, `e_lfanew = 0x40`, `"PE\0\0"`, COFF Header, Optional Header `0x020B` và `1` Section `.text`, rồi thực hiện phép dịch RVA sang offset trên đĩa đồng thời kiểm chứng cơ chế `checked_add` chặn con trỏ `e_lfanew = 0xFFFF_FFF0`.

```rust
fn rva_to_offset_mini(
    rva: u32,
    virt_addr: u32,
    virt_size: u32,
    raw_size: u32,
    raw_ptr: u32,
) -> Option<usize> {
    let span = virt_size.max(raw_size);
    if rva >= virt_addr && rva < virt_addr.saturating_add(span) {
        let delta = rva - virt_addr;
        if delta < raw_size {
            return Some((raw_ptr as usize) + (delta as usize));
        }
    }
    None
}

fn check_pe_jump(data: &[u8]) -> Result<usize, &'static str> {
    if data.len() < 64 || &data[0..2] != b"MZ" { return Err("thiếu DOS MZ"); }
    let e_lfanew = u32::from_le_bytes(data[0x3C..0x40].try_into().unwrap()) as usize;
    if e_lfanew < 64 { return Err("e_lfanew đè ngược lên DOS header"); }
    let sig_end = e_lfanew.checked_add(4).ok_or("tràn cộng số học trên e_lfanew!")?;
    if sig_end > data.len() || &data[e_lfanew..sig_end] != b"PE\0\0" {
        return Err("không thấy chữ ký PE\\0\\0 tại e_lfanew");
    }
    Ok(e_lfanew)
}

fn main() {
    let mut pe = vec![0u8; 128];
    pe[0..2].copy_from_slice(b"MZ");
    pe[0x3C..0x40].copy_from_slice(&0x40u32.to_le_bytes());
    pe[0x40..0x44].copy_from_slice(b"PE\0\0");
    assert_eq!(check_pe_jump(&pe), Ok(0x40));

    // Kẻ tấn công đặt e_lfanew = 0xFFFF_FFF0
    pe[0x3C..0x40].copy_from_slice(&0xFFFF_FFF0u32.to_le_bytes());
    assert!(check_pe_jump(&pe).is_err());

    // Dịch RVA 0x1004 trong section .text (VA=0x1000, RawPtr=0x200, RawSize=0x80) -> 0x204
    assert_eq!(rva_to_offset_mini(0x1004, 0x1000, 0x100, 0x80, 0x200), Some(0x204));
    assert_eq!(rva_to_offset_mini(0x1090, 0x1000, 0x100, 0x80, 0x200), None); // phần BSS không có trên đĩa
    println!("Thí nghiệm 4 OK: e_lfanew nhảy an toàn, RVA 0x1004 -> offset 0x204.");
}
```

### Thí nghiệm 5: Truyền Vòng đời `'a` Qua Bộ Lặp Lười Biếng (`&'a str` vs `&'_ str`)

Thí nghiệm cuối cùng minh họa cách xây dựng một bộ lặp Zero-Copy duyệt qua bảng Section `40` byte liên tiếp của tệp PE mà **không cần `Vec` trung gian** và thu thập thẳng tên section `&'a str` sống lâu bằng vùng đệm đầu vào.

```rust
struct LabSec<'a> { raw_name: &'a [u8] }

impl<'a> LabSec<'a> {
    // Trả về `&'a str` gắn với vùng đệm gốc, KHÔNG gắn vào `&self` tạm thời!
    fn name_str(&self) -> &'a str {
        let len = self.raw_name.iter().position(|&b| b == 0).unwrap_or(self.raw_name.len());
        std::str::from_utf8(&self.raw_name[..len]).unwrap_or("<bad>")
    }
}

struct LabSecIter<'a> { table: &'a [u8], pos: usize }

impl<'a> Iterator for LabSecIter<'a> {
    type Item = LabSec<'a>;
    fn next(&mut self) -> Option<Self::Item> {
        let slice = self.table.get(self.pos..self.pos + 8)?;
        self.pos += 8;
        Some(LabSec { raw_name: slice })
    }
}

fn main() {
    let raw_table = b".text\0\0\0.rdata12.data\0\0\0";
    let iter = LabSecIter { table: raw_table, pos: 0 };
    let names: Vec<&str> = iter.map(|sec| sec.name_str()).collect();
    assert_eq!(names, vec![".text", ".rdata12", ".data"]);
    println!("Thí nghiệm 5 OK: Thu thập thẳng tên section {:?} với 0 lần cấp phát String!", names);
}
```

> **Mã nguồn chuẩn thực hành đầy đủ (`code/ch41/src/main.rs`)**: Triển khai hoàn chỉnh bộ kiểm tra biên `checked_slice` và đọc số nguyên đa endian, đường ống soi gói tin 3 tầng `inspect_ethernet_ipv4` (`EthernetFrame<'a>` với `802.1Q` -> `Ipv4Packet<'a>` kèm RFC 1071 checksum -> `TcpSegment<'a>` / `UdpDatagram<'a>`), trình nhận diện `detect_binary_kind`, bộ giải mã `ElfFile<'a>` (ELF32/ELF64, LE/BE, Program Header lazy iterator, `W^X` audit) và `PeFile<'a>` (`MZ`/`e_lfanew`/COFF/`PE32` & `PE32+`, Section lazy iterator, RVA-to-file-offset, `W^X` audit) trong 100% Safe Rust (`#![forbid(unsafe_code)]`, `0` cảnh báo với `-D warnings`, `0` `#[allow(dead_code)]`) kèm **26 unit tests** chạy tất định ngoại tuyến.

---

### Giải phẫu Kiến trúc Crate `ch41` & các Bất biến Thiết kế

Toàn bộ mã nguồn [`code/ch41/src/main.rs`](./code/ch41/src/main.rs) được tổ chức thành ba tầng rành mạch nhằm bảo đảm mọi bất biến về biên bộ nhớ, tràn số học và vòng đời mượn `'a` đều được khóa chặt:

1. **Tầng Nguyên thủy An toàn Biên & Tràn số (`Endian`, `ParseError`, `checked_slice`, `read_u16_at`, `read_u32_at`, `read_u64_at`)**:
   - Mọi phép cắt lát trên dữ liệu thô đều đi qua `checked_slice(data, offset, len, context)`, sử dụng `offset.checked_add(len)` để chặn đứng các payload đặt độ lệch sát trần `usize::MAX`.
   - `ParseError` cài đặt `fmt::Display` và `std::error::Error`, phân tách rành mạch sáu lớp lỗi (`UnexpectedEof`, `InvalidMagic`, `InvalidField`, `MalformedLength`, `ArithmeticOverflow`, `UnsupportedProtocol`) giúp công cụ kiểm toán phân biệt ngay lỗi gói cụt với lỗi giả mạo trường độ dài.
2. **Tầng Phân tích Gói tin Mạng Không Sao Chép (`EthernetFrame<'a>`, `Ipv4Packet<'a>`, `TcpSegment<'a>`, `UdpDatagram<'a>`, `inspect_ethernet_ipv4`)**:
   - `EthernetFrame::parse` hỗ trợ đồng thời khung `14` byte chuẩn và khung mang thẻ `802.1Q VLAN` (`0x8100`, `18` byte).
   - `Ipv4Packet::parse` xác thực `version == 4`, `ihl >= 5`, `header_len <= total_len <= raw.len()`, tính trạng thái `checksum_valid` theo RFC 1071 mà không sửa hay sao chép tiêu đề, đồng thời tách `options` (`20..header_len`) và `payload` (`header_len..total_len`) — cắt bỏ vĩnh viễn byte đệm cuối khung Ethernet.
   - `TcpSegment::parse` kiểm tra `data_offset_words >= 5`, giải mã 8 cờ điều khiển trong `TcpFlags` (`CWR|ECE|URG|ACK|PSH|RST|SYN|FIN`); `UdpDatagram::parse` kiểm tra `8 <= declared_len <= raw.len()`. Cả ba tầng truyền tải cùng một vòng đời mượn `'a` từ vùng đệm gốc.
3. **Tầng Nhận diện & Giải mã Nhị phân Đa Kiến trúc (`detect_binary_kind`, `ElfFile<'a>`, `PeFile<'a>`)**:
   - `detect_binary_kind` chỉ dựa vào Magic Bytes và xác thực cấu trúc thực tế (không tin đuôi tên tệp, và không nhận nhầm văn bản bắt đầu bằng `"MZ"` nếu thiếu chữ ký `"PE\0\0"`).
   - `ElfFile::parse` đọc bảng ánh xạ khác biệt giữa `ELF32` và `ELF64` theo đúng `EI_DATA` (`Little`/`Big`), dùng `checked_mul` + `checked_slice` xác thực toàn bộ bảng Program Header trước khi cấp phát bộ lặp không sao chép `ElfPhdrIter<'a>`, đồng thời cung cấp `ElfProgramHeader::is_wx_violation()` và `segment_bytes()`.
   - `PeFile::parse` xác nhận `"MZ"`, kiểm chứng `e_lfanew >= 64` và chữ ký `"PE\0\0"`, phân nhánh `0x010B` (`PE32`) vs `0x020B` (`PE32+`) để đọc `ImageBase` và `AddressOfEntryPoint` chính xác, xác thực bảng Section qua `checked_mul`, rồi cung cấp `PeSectionIter<'a>`, `PeSectionHeader::name_str(&self) -> &'a str`, `is_wx_violation()`, `section_bytes()` và `rva_to_file_offset()`.

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Khi lập trình bộ phân tích nhị phân không sao chép bằng lát cắt `&'a [u8]` trong Rust 2024, năm mã lỗi biên dịch dưới đây là những hàng rào bảo vệ bạn sẽ gặp thường xuyên nhất — mỗi mã lỗi đều tương ứng với một sai lầm kinh điển về kích thước lát cắt, vòng đời hay quyền mượn:

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **E0308** | `` mismatched types: expected `[u8; 4]`, found `[u8]` `` | Viết `let ip: [u8; 4] = raw[12..16];` — biểu thức chỉ mục `raw[12..16]` có kiểu lát cắt kích thước động `[u8]`, không phải mảng cố định `[u8; 4]`. | Sao chép qua `arr.copy_from_slice(&raw[12..16])` hoặc chuyển đổi rõ ràng `raw[12..16].try_into()`. |
| **E0277** | `` the trait bound `[u8; 4]: From<&[u8]>` is not satisfied `` | Gọi `.into()` trên lát cắt `&[u8]` để ép sang mảng `[u8; 4]`. Vì độ dài lát cắt chỉ biết lúc chạy, `From` không tồn tại. | Dùng `.try_into()` (trả về `Result<[u8; 4], TryFromSliceError>`) hoặc dùng hàm `checked_slice` kiểm tra trước. |
| **E0597** | `` `frame` does not live long enough `` | Tạo một `PacketView<'a>` mượn lát cắt từ biến cục bộ `frame` bên trong phạm vi hẹp rồi tiếp tục dùng `PacketView` sau khi `frame` đã bị hủy. | Mở rộng vòng đời của vùng đệm `frame` bao trùm toàn bộ nơi sử dụng `PacketView`, hoặc trả sở hữu vùng đệm đi cùng. |
| **E0502** | `` cannot borrow `buf` as mutable because it is also borrowed as immutable `` | Vừa giữ một góc nhìn Zero-Copy `view` đang mượn `&buf`, vừa tìm cách ghi đè `buf[4] = 0x00` trước khi `view` kết thúc lần dùng cuối. | Hoàn tất mọi thao tác đọc trên `view` trước khi sửa `buf`, hoặc dùng `.split_at_mut()` nếu cần chia vùng độc lập. |
| **E0515** | `` cannot return value referencing function parameter `s` `` | Chữ ký phương thức ghi `fn name(&self) -> &str` trên `SecRef<'a>`, khiến chuỗi trả về bị trói vào tham số tạm `s` trong `.map(\|s\| ...)` thay vì `'a`. | Sửa chữ ký thành `fn name(&self) -> &'a str` để nối thẳng vòng đời kết quả vào vùng đệm nguồn `'a`. |

### Chẩn đoán Thực tế từ `rustc --edition 2024` Cho 5 Lỗi Kinh điển Khi Phân Tích Zero-Copy

Đoạn mã minh họa dưới đây cố tình vi phạm cả `5` quy tắc trên (đặt trong khối ```` ```rust,ignore ```` để trình kiểm tra sách nhận diện đúng là mã minh họa lỗi):

```rust,ignore
#[derive(Debug)]
pub struct PacketView<'a> {
    pub payload: &'a [u8],
}

pub fn e0308_broken(raw: &[u8]) {
    let _src_ip: [u8; 4] = raw[12..16];
}

pub fn e0277_broken(raw: &[u8]) {
    let _src_ip: [u8; 4] = raw[12..16].into();
}

pub fn e0597_broken() {
    let view;
    {
        let frame = vec![0x45u8, 0, 0, 20, 1, 2, 3, 4];
        view = PacketView { payload: &frame[4..] };
    }
    println!("{:?}", view.payload);
}

pub fn e0502_broken() {
    let mut buf = vec![0x45u8, 0x00, 0x00, 0x18, 0xDE, 0xAD];
    let view = PacketView { payload: &buf[4..] };
    buf[4] = 0x00;
    println!("{:?}", view.payload);
}

pub struct SecRef<'a> {
    pub raw_name: &'a [u8],
}

impl<'a> SecRef<'a> {
    pub fn name_wrong(&self) -> &str {
        std::str::from_utf8(self.raw_name).unwrap_or("")
    }
}

pub fn e0515_broken<'a>(items: Vec<SecRef<'a>>) -> Vec<&'a str> {
    items.into_iter().map(|s| s.name_wrong()).collect()
}
```

Khi biên dịch bằng `rustc --edition 2024 --crate-type lib`, trình biên dịch xuất ra chính xác chuỗi chẩn đoán nguyên bản sau:

```text
error[E0308]: mismatched types
 --> /tmp/ch41_diag5.rs:7:28
  |
7 |     let _src_ip: [u8; 4] = raw[12..16];
  |                  -------   ^^^^^^^^^^^ expected `[u8; 4]`, found `[u8]`
  |                  |
  |                  expected due to this

error[E0277]: the trait bound `[u8; 4]: From<&[u8]>` is not satisfied
  --> /tmp/ch41_diag5.rs:11:40
   |
11 |     let _src_ip: [u8; 4] = raw[12..16].into();
   |                                        ^^^^ the trait `From<&[u8]>` is not implemented for `[u8; 4]`
   |
   = help: the following other types implement trait `From<T>`:
             `[T; 1]` implements `From<(T,)>`
             `[T; 2]` implements `From<(T, T)>`
             `[T; 3]` implements `From<(T, T, T)>`
             `[T; 4]` implements `From<(T, T, T, T)>`
             `[T; 5]` implements `From<(T, T, T, T, T)>`
             `[T; 6]` implements `From<(T, T, T, T, T, T)>`
             `[T; 7]` implements `From<(T, T, T, T, T, T, T)>`
             `[T; 8]` implements `From<(T, T, T, T, T, T, T, T)>`
           and 7 others
   = note: required for `&[u8]` to implement `Into<[u8; 4]>`

error[E0597]: `frame` does not live long enough
  --> /tmp/ch41_diag5.rs:18:39
   |
17 |         let frame = vec![0x45u8, 0, 0, 20, 1, 2, 3, 4];
   |             ----- binding `frame` declared here
18 |         view = PacketView { payload: &frame[4..] };
   |                                       ^^^^^ borrowed value does not live long enough
19 |     }
   |     - `frame` dropped here while still borrowed
20 |     println!("{:?}", view.payload);
   |                      ------------ borrow later used here

error[E0502]: cannot borrow `buf` as mutable because it is also borrowed as immutable
  --> /tmp/ch41_diag5.rs:26:5
   |
25 |     let view = PacketView { payload: &buf[4..] };
   |                                       --- immutable borrow occurs here
26 |     buf[4] = 0x00;
   |     ^^^ mutable borrow occurs here
27 |     println!("{:?}", view.payload);
   |                      ------------ immutable borrow later used here
   |
   = help: use `.split_at_mut(position)` to obtain two mutable non-overlapping sub-slices

error[E0515]: cannot return value referencing function parameter `s`
  --> /tmp/ch41_diag5.rs:41:31
   |
41 |     items.into_iter().map(|s| s.name_wrong()).collect()
   |                               -^^^^^^^^^^^^^
   |                               |
   |                               returns a value referencing data owned by the current function
   |                               `s` is borrowed here

error: aborting due to 5 previous errors

Some errors have detailed explanations: E0277, E0308, E0502, E0515, E0597.
```

Phiên bản khắc phục chuẩn mực cho các lỗi trích xuất mảng cố định (`E0308`/`E0277`) và truyền vòng đời (`E0515`) được trình biên dịch chấp nhận sạch sẽ như sau:

```rust
pub struct SecRefFixed<'a> {
    pub raw_name: &'a [u8],
}

impl<'a> SecRefFixed<'a> {
    pub fn name_correct(&self) -> &'a str {
        std::str::from_utf8(self.raw_name).unwrap_or("")
    }
}

pub fn e0308_correct(slice: &[u8]) -> [u8; 4] {
    let mut arr = [0u8; 4];
    arr.copy_from_slice(&slice[0..4]);
    arr
}

pub fn e0515_correct<'a>(items: Vec<SecRefFixed<'a>>) -> Vec<&'a str> {
    items.into_iter().map(|s| s.name_correct()).collect()
}
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ
1. **Zero-Copy bằng Con trỏ Béo `&'a [u8]`**: Biểu diễn mọi tiêu đề Ethernet, VLAN `802.1Q`, IPv4, TCP/UDP và bảng ELF/PE bằng lát cắt mượn trực tiếp vào vùng đệm gốc giúp đạt độ trễ cấp nano-giây và `0` cấp phát Heap, đồng thời được Borrow Checker ngăn chặn tuyệt đối lỗi *Use-After-Free* (`E0597`) và ghi đè ngầm (`E0502`).
2. **Đóng gói Mạng & Bẫy Chênh lệch Độ dài**: Luôn kiểm chứng `ihl >= 5` (`tcp.data_offset_words >= 5`), bất đẳng thức `header_len <= total_len <= raw.len()`, và tổng kiểm tra bù 1 RFC 1071 để loại bỏ triệt để phần đệm Ethernet ở cuối khung và ngăn chặn gói dị dạng đè lên tiêu đề.
3. **Độc lập Căn lề & Thứ tự Byte**: Tránh ép kiểu con trỏ `#[repr(C)]` qua `unsafe`; đọc qua `from_be_bytes` / `from_le_bytes` từ lát cắt `1`-byte vừa an toàn căn lề trên mọi kiến trúc CPU vừa được LLVM tối ưu hóa xuống đúng 1 lệnh nạp kèm đảo byte phần cứng.
4. **Giải phẫu Đa kiến trúc ELF và PE**: Giải mã ELF phải phân nhánh theo `EI_CLASS` (`ELF32` vs `ELF64`) và `EI_DATA` (`Little` vs `Big`); giải mã PE phải kiểm chứng `e_lfanew >= 64`, chữ ký `"PE\0\0"`, phân biệt `PE32` (`0x010B`) với `PE32+` (`0x020B`), dịch RVA sang vị trí tệp, và kiểm tra cờ `W^X`.
5. **Nghi ngờ Tuyệt đối Đầu vào Không Tin Cậy**: Mọi trường độ dài, số lượng bản ghi và con trỏ offset từ mạng hoặc tệp đều phải đi qua `checked_add` và `checked_mul` (`checked_slice`) để dập tắt tràn số học ngay từ cửa ngõ, và phương thức trích lát cắt con phải giữ nguyên vòng đời `'a` của nguồn gốc.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Bộ Kiểm toán Bất thường Gói tin & Phát hiện Mạo danh Đuôi Tệp)**:
   Dựa trên crate `ch41`, hãy cài đặt hai hàm:
   - `pub fn audit_packet_anomalies(frame: &[u8]) -> Result<Vec<&'static str>, ParseError>`: Gọi `inspect_ethernet_ipv4(frame)` rồi gắn nhãn các dấu hiệu đáng ngờ:
     - `"INVALID_IPV4_CHECKSUM"` nếu `!pkt.ipv4.checksum_valid`;
     - `"LOW_TTL"` nếu `pkt.ipv4.ttl <= 1`;
     - `"ZERO_VLAN_TAG"` nếu `pkt.ethernet.vlan_id == Some(0)`;
     - `"TCP_NULL_SCAN"` nếu là TCP và toàn bộ cờ điều khiển bằng `0` (`NONE`);
     - `"TCP_XMAS_SCAN"` nếu là TCP và đồng thời bật cả `FIN`, `PSH` và `URG`.
   - `pub fn check_extension_masquerade(filename: &str, data: &[u8]) -> Option<(&'static str, BinaryKind)>`: Dùng `detect_binary_kind(data)` để kiểm tra xem một tệp mang đuôi tài liệu/ảnh phổ biến (`.jpg`, `.png`, `.pdf`, `.txt` — không phân biệt hoa thường) có thực chất là tệp thực thi `BinaryKind::Elf`, `BinaryKind::Pe` hoặc `BinaryKind::MachO` trá hình hay không. Nếu phát hiện, trả về `Some(("CẢNH BÁO: Tệp thực thi giả mạo định dạng!", kind))`, ngược lại trả `None`. Viết `#[test]` kiểm chứng cả hai hàm.

2. **Bài tập 2 (Trung bình — Trích xuất Tùy chọn `TCP MSS` Chống Vòng lặp Vô hạn & Kiểm toán `W^X` ELF/PE)**:
   - Viết hàm `pub fn extract_tcp_mss(tcp: &TcpSegment<'_>) -> Result<Option<u16>, ParseError>` duyệt chuỗi tùy chọn TCP TLV (*Type-Length-Value*) trong `tcp.options` không cấp phát Heap:
     - Kind `0` (*End of Option List*): dừng vòng lặp ngay và trả `Ok(None)` nếu chưa gặp MSS.
     - Kind `1` (*NOP*): tiến `1` byte.
     - Các Kind khác (`>= 2`): đọc 1 byte `len = options[i + 1]`. **Bẫy bảo mật bắt buộc**: nếu `len < 2` hoặc `i + len > options.len()`, trả ngay `Err(ParseError::MalformedLength { ... })` để ngăn kẻ tấn công gài `len = 0` gây vòng lặp vô hạn (`DoS`)! Nếu `kind == 2` (*MSS*) và `len == 4`, đọc 2 byte `u16::from_be_bytes` trả `Ok(Some(mss))`; nếu không thì nhảy `i += len`.
   - Viết hàm `pub fn collect_wx_findings(elf_raw: Option<&[u8]>, pe_raw: Option<&[u8]>) -> Result<Vec<String>, ParseError>` kiểm tra đồng thời `ElfFile::parse` (tìm mọi `PT_LOAD` vi phạm `is_wx_violation`) và `PeFile::parse` (tìm mọi section vi phạm `is_wx_violation`), trả danh sách mô tả tường minh. Viết `#[test]` kiểm chứng cả đường đi chuẩn (`MSS = 1460`), `len = 0` không bị treo, và phát hiện vi phạm `W^X`.

3. **Bài tập 3 (Nâng cao — Bộ Giải mã Chuỗi Tên Section ELF64 `.shstrtab` Không Sao Chép)**:
   Mở rộng `ElfFile<'a>` từ crate `ch41` để phân tích bảng **Section Header (`Elf64_Shdr`, mỗi mục `64` byte)** và ánh xạ tên từng section từ bảng chuỗi `.shstrtab` hoàn toàn bằng lát cắt `&'a str` (`0` cấp phát `String`):
   - Định nghĩa `#[derive(Debug, Clone, PartialEq, Eq)] pub struct Elf64Section<'a> { pub name: &'a str, pub sh_type: u32, pub flags: u64, pub addr: u64, pub offset: u64, pub size: u64 }`.
   - Viết hàm `pub fn parse_elf64_sections<'a>(elf: &ElfFile<'a>, raw: &'a [u8]) -> Result<Vec<Elf64Section<'a>>, ParseError>`:
     - Xác nhận `elf.header.class == ElfClass::Elf64`, nếu `shnum == 0` trả về `Ok(Vec::new())`.
     - Kiểm chứng `shentsize >= 64`, `shstrndx < shnum`, kiểm biên bảng Section bằng `checked_mul` + `checked_slice` tại `shoff`.
     - Đọc tiêu đề của chính section `.shstrtab` (tại chỉ số `shstrndx`) để lấy lát cắt bảng chuỗi `strtab: &'a [u8]` qua `checked_slice`.
     - Với từng bản ghi `Elf64_Shdr` (`sh_name` u32 tại `+0`, `sh_type` u32 tại `+4`, `sh_flags` u64 tại `+8`, `sh_addr` u64 tại `+16`, `sh_offset` u64 tại `+24`, `sh_size` u64 tại `+32`), cắt lát từ `strtab[sh_name..]` tới byte `\0` đầu tiên làm `name: &'a str` (trả `Err(ParseError::InvalidField)` nếu thiếu ký tự `\0` kết thúc chuỗi trong `strtab`!).
   - Viết `#[test]` dựng một tệp `ELF64` chứa 3 section (`""`, `".text"`, `".shstrtab"`), kiểm chứng trích xuất chính xác tên `&'a str` và kiểm chứng từ chối bảng chuỗi bị cụt hoặc thiếu byte `\0`.

---

### Gợi ý & Lời giải

<details>
<summary><b>Bài tập 1 — Gợi ý</b></summary>

Với `audit_packet_anomalies`, sau khi phân tích gói tin bằng `inspect_ethernet_ipv4(frame)?`, kiểm tra tuần tự các điều kiện của `pkt.ipv4`, `pkt.ethernet.vlan_id`, và `match &pkt.transport { TransportLayer::Tcp(tcp) => ... }`. Với `check_extension_masquerade`, dùng `filename.to_ascii_lowercase()` kết hợp `.ends_with(...)` để xác định đuôi tài liệu/ảnh, rồi đối chiếu `detect_binary_kind(data)`.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
/// Kiểm toán các dấu hiệu bất thường trên gói tin mạng đa tầng đã giải mã Zero-Copy.
pub fn audit_packet_anomalies(frame: &[u8]) -> Result<Vec<&'static str>, ParseError> {
    let pkt = inspect_ethernet_ipv4(frame)?;
    let mut alerts = Vec::new();

    if !pkt.ipv4.checksum_valid {
        alerts.push("INVALID_IPV4_CHECKSUM");
    }
    if pkt.ipv4.ttl <= 1 {
        alerts.push("LOW_TTL");
    }
    if pkt.ethernet.vlan_id == Some(0) {
        alerts.push("ZERO_VLAN_TAG");
    }

    if let TransportLayer::Tcp(tcp) = &pkt.transport {
        let f = tcp.flags;
        if !(f.fin || f.syn || f.rst || f.psh || f.ack || f.urg || f.ece || f.cwr) {
            alerts.push("TCP_NULL_SCAN");
        }
        if f.fin && f.psh && f.urg {
            alerts.push("TCP_XMAS_SCAN");
        }
    }

    Ok(alerts)
}

/// Phát hiện tệp thực thi thực sự đội lốt phần mở rộng ảnh hoặc tài liệu phổ thông.
pub fn check_extension_masquerade(
    filename: &str,
    data: &[u8],
) -> Option<(&'static str, BinaryKind)> {
    let lower = filename.to_ascii_lowercase();
    let benign_ext = lower.ends_with(".jpg")
        || lower.ends_with(".jpeg")
        || lower.ends_with(".png")
        || lower.ends_with(".pdf")
        || lower.ends_with(".txt");

    if !benign_ext {
        return None;
    }

    match detect_binary_kind(data) {
        kind @ (BinaryKind::Elf | BinaryKind::Pe | BinaryKind::MachO) => {
            Some(("CẢNH BÁO: Tệp thực thi giả mạo định dạng!", kind))
        }
        BinaryKind::Unknown => None,
    }
}

#[test]
fn audit_and_masquerade_detect_anomalies_and_disguised_binaries() {
    let mut frame = build_demo_ethernet_ipv4_tcp();
    // Sửa VLAN ID = 0 (offset 14..16), TTL = 1 (offset 18+8 = 26), TCP Flags = FIN|PSH|URG (0x29 tại offset 38+13 = 51)
    frame[14..16].copy_from_slice(&0u16.to_be_bytes());
    frame[26] = 1;
    frame[51] = 0x29; // FIN | PSH | URG (không tính lại IPv4 checksum -> đồng thời sai checksum)

    let alerts = audit_packet_anomalies(&frame).unwrap();
    assert!(alerts.contains(&"INVALID_IPV4_CHECKSUM"));
    assert!(alerts.contains(&"LOW_TTL"));
    assert!(alerts.contains(&"ZERO_VLAN_TAG"));
    assert!(alerts.contains(&"TCP_XMAS_SCAN"));

    let pe_sample = build_demo_pe32_plus();
    assert_eq!(
        check_extension_masquerade("Hoa_Don_2026.PDF", &pe_sample),
        Some(("CẢNH BÁO: Tệp thực thi giả mạo định dạng!", BinaryKind::Pe))
    );
    assert_eq!(
        check_extension_masquerade("anh_that.jpg", b"\xFF\xD8\xFF\xE0JFIF"),
        None
    );
}
```
</details>

<details>
<summary><b>Bài tập 2 — Gợi ý</b></summary>

Trong `extract_tcp_mss`, giữ con trỏ `let mut i = 0usize;` chạy `while i < opts.len()`. Ở các tùy chọn có độ dài biến đổi (`kind >= 2`), luôn kiểm tra `i + 1 >= opts.len()`, đọc `opt_len = opts[i + 1] as usize`, rồi từ chối `opt_len < 2` trước khi thực hiện `i += opt_len` để vòng lặp luôn tiến về phía trước một cách tất định.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
/// Duyệt chuỗi tùy chọn TCP TLV không cấp phát Heap để trích MSS (Kind = 2, Len = 4).
/// Luôn từ chối `len < 2` nhằm triệt tiêu bẫy vòng lặp vô hạn (DoS).
pub fn extract_tcp_mss(tcp: &TcpSegment<'_>) -> Result<Option<u16>, ParseError> {
    let opts = tcp.options;
    let mut i = 0usize;

    while i < opts.len() {
        let kind = opts[i];
        match kind {
            0 => break,      // EOL: kết thúc danh sách tùy chọn
            1 => i += 1,     // NOP: đệm 1 byte
            _ => {
                if i + 1 >= opts.len() {
                    return Err(ParseError::UnexpectedEof {
                        context: "TCP option length byte",
                        offset: i + 1,
                        needed: 1,
                        available: 0,
                    });
                }
                let opt_len = opts[i + 1] as usize;
                if opt_len < 2 || i + opt_len > opts.len() {
                    return Err(ParseError::MalformedLength {
                        context: "TCP option TLV length",
                        declared: opt_len,
                        actual: opts.len().saturating_sub(i),
                    });
                }
                if kind == 2 {
                    if opt_len != 4 {
                        return Err(ParseError::MalformedLength {
                            context: "TCP MSS option length",
                            declared: opt_len,
                            actual: 4,
                        });
                    }
                    let mss = u16::from_be_bytes([opts[i + 2], opts[i + 3]]);
                    return Ok(Some(mss));
                }
                i += opt_len;
            }
        }
    }

    Ok(None)
}

/// Kiểm toán vi phạm chính sách W^X trên cả tệp Linux ELF lẫn Windows PE.
pub fn collect_wx_findings(
    elf_raw: Option<&[u8]>,
    pe_raw: Option<&[u8]>,
) -> Result<Vec<String>, ParseError> {
    let mut findings = Vec::new();

    if let Some(raw) = elf_raw {
        let elf = ElfFile::parse(raw)?;
        for (idx, phdr) in elf.program_headers().enumerate() {
            if phdr.is_wx_violation() {
                findings.push(format!(
                    "ELF PT_LOAD #{idx} tại vaddr=0x{:X} bật đồng thời PF_W|PF_X",
                    phdr.vaddr
                ));
            }
        }
    }

    if let Some(raw) = pe_raw {
        let pe = PeFile::parse(raw)?;
        for sec in pe.sections() {
            if sec.is_wx_violation() {
                findings.push(format!(
                    "PE Section '{}' tại RVA=0x{:X} bật đồng thời MEM_WRITE|MEM_EXECUTE",
                    sec.name_str(),
                    sec.virtual_address
                ));
            }
        }
    }

    Ok(findings)
}

#[test]
fn tcp_mss_extraction_guards_against_infinite_loop_and_wx_audit_works() {
    // Xây đoạn TCP mang NOP(1), NOP(1), MSS=1460 (Kind=2, Len=4, 0x05B4) -> tổng 6 byte options, làm tròn thành 8 byte (Data Offset = 7)
    let mut tcp_buf = vec![0u8; 28];
    tcp_buf[12] = 7 << 4;
    tcp_buf[20..28].copy_from_slice(&[1, 1, 2, 4, 0x05, 0xB4, 0, 0]);
    let tcp = TcpSegment::parse(&tcp_buf).unwrap();
    assert_eq!(extract_tcp_mss(&tcp), Ok(Some(1460)));

    // Kẻ tấn công đặt Kind = 8, Len = 0 để gài bẫy lặp vô hạn -> phải trả Err ngay!
    tcp_buf[20..28].copy_from_slice(&[8, 0, 2, 4, 0x05, 0xB4, 0, 0]);
    let evil_tcp = TcpSegment::parse(&tcp_buf).unwrap();
    assert!(matches!(
        extract_tcp_mss(&evil_tcp),
        Err(ParseError::MalformedLength { .. })
    ));

    // Kiểm toán ELF có PT_LOAD W^X
    let mut elf = build_demo_elf64();
    elf[64 + 4..64 + 8].copy_from_slice(&7u32.to_le_bytes()); // R|W|X
    let pe = build_demo_pe32_plus();
    let findings = collect_wx_findings(Some(&elf), Some(&pe)).unwrap();
    assert_eq!(findings.len(), 1);
    assert!(findings[0].contains("PT_LOAD #0"));
}
```
</details>

<details>
<summary><b>Bài tập 3 — Gợi ý</b></summary>

Với mỗi `Elf64_Shdr` dài `64` byte ở vị trí `entry_off = shoff + idx * shentsize`, các trường nằm lần lượt tại: `sh_name` (`+0`, u32), `sh_type` (`+4`, u32), `sh_flags` (`+8`, u64), `sh_addr` (`+16`, u64), `sh_offset` (`+24`, u64), `sh_size` (`+32`, u64). Hãy tìm bản ghi `.shstrtab` ở chỉ số `elf.header.shstrndx` trước để tách `strtab: &'a [u8]`, sau đó khi giải mã tên ở chỉ số `sh_name`, dùng `strtab.get(sh_name..)` kèm `.iter().position(|&b| b == 0)` để bảo đảm vừa không tràn biên vừa trả về `&'a str` không sao chép.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
/// Thông tin tóm tắt một Section của ELF64 giữ tên dạng lát cắt `&'a str` (Zero-Copy).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Elf64Section<'a> {
    pub name: &'a str,
    pub sh_type: u32,
    pub flags: u64,
    pub addr: u64,
    pub offset: u64,
    pub size: u64,
}

/// Giải mã toàn bộ bảng Section Header ELF64 và trích tên trực tiếp từ `.shstrtab` không cấp phát Heap.
pub fn parse_elf64_sections<'a>(
    elf: &ElfFile<'a>,
    raw: &'a [u8],
) -> Result<Vec<Elf64Section<'a>>, ParseError> {
    if elf.header.class != ElfClass::Elf64 {
        return Err(ParseError::InvalidField {
            field: "ELF.EI_CLASS",
            value: 1,
            detail: "bộ phân tích Section này chỉ hỗ trợ ELF64",
        });
    }
    if elf.header.shnum == 0 {
        return Ok(Vec::new());
    }

    let shentsize = elf.header.shentsize as usize;
    if shentsize < 64 {
        return Err(ParseError::InvalidField {
            field: "ELF.e_shentsize",
            value: shentsize as u64,
            detail: "Elf64_Shdr tối thiểu phải dài 64 byte",
        });
    }
    if elf.header.shstrndx >= elf.header.shnum {
        return Err(ParseError::InvalidField {
            field: "ELF.e_shstrndx",
            value: elf.header.shstrndx as u64,
            detail: "chỉ số .shstrtab vượt quá số lượng section (e_shnum)",
        });
    }

    let shoff = usize::try_from(elf.header.shoff).map_err(|_| ParseError::ArithmeticOverflow {
        context: "ELF.e_shoff",
    })?;
    let shnum = elf.header.shnum as usize;
    let table_bytes = shnum
        .checked_mul(shentsize)
        .ok_or(ParseError::ArithmeticOverflow {
            context: "ELF64 Section Table size",
        })?;
    let _ = checked_slice(raw, shoff, table_bytes, "ELF64 Section Table")?;

    let endian = elf.header.endian;
    let strtab_hdr_off = shoff + (elf.header.shstrndx as usize) * shentsize;
    let strtab_file_off =
        read_u64_at(raw, strtab_hdr_off + 24, endian, "shstrtab.sh_offset")?;
    let strtab_size = read_u64_at(raw, strtab_hdr_off + 32, endian, "shstrtab.sh_size")?;
    let strtab_off_usize =
        usize::try_from(strtab_file_off).map_err(|_| ParseError::ArithmeticOverflow {
            context: "shstrtab offset",
        })?;
    let strtab_len_usize =
        usize::try_from(strtab_size).map_err(|_| ParseError::ArithmeticOverflow {
            context: "shstrtab size",
        })?;
    let strtab = checked_slice(raw, strtab_off_usize, strtab_len_usize, ".shstrtab bytes")?;

    let mut sections = Vec::with_capacity(shnum);
    for idx in 0..shnum {
        let base = shoff + idx * shentsize;
        let name_off = read_u32_at(raw, base, endian, "shdr.sh_name")? as usize;
        let tail = strtab.get(name_off..).ok_or(ParseError::UnexpectedEof {
            context: ".shstrtab name offset",
            offset: name_off,
            needed: 1,
            available: 0,
        })?;
        let nul_pos = tail.iter().position(|&b| b == 0).ok_or(ParseError::InvalidField {
            field: "shstrtab.name",
            value: name_off as u64,
            detail: "thiếu byte kết thúc chuỗi \\0 trong .shstrtab",
        })?;
        let name = std::str::from_utf8(&tail[..nul_pos]).map_err(|_| ParseError::InvalidField {
            field: "shstrtab.name",
            value: name_off as u64,
            detail: "tên section không phải UTF-8 hợp lệ",
        })?;

        sections.push(Elf64Section {
            name,
            sh_type: read_u32_at(raw, base + 4, endian, "shdr.sh_type")?,
            flags: read_u64_at(raw, base + 8, endian, "shdr.sh_flags")?,
            addr: read_u64_at(raw, base + 16, endian, "shdr.sh_addr")?,
            offset: read_u64_at(raw, base + 24, endian, "shdr.sh_offset")?,
            size: read_u64_at(raw, base + 32, endian, "shdr.sh_size")?,
        });
    }

    Ok(sections)
}

#[test]
fn parse_elf64_sections_resolves_shstrtab_names_zero_copy() {
    // Dựng ELF64 gồm: 64B header + 17B .shstrtab (offset 64) + 3 * 64B Shdr (offset 88..280)
    let strtab_bytes = b"\0.text\0.shstrtab\0"; // offsets: 0="", 1=".text", 7=".shstrtab"
    let shoff = 88usize;
    let mut raw = vec![0u8; shoff + 3 * 64];
    raw[0..4].copy_from_slice(&[0x7F, b'E', b'L', b'F']);
    raw[4] = 2;
    raw[5] = 1;
    raw[6] = 1;
    raw[18..20].copy_from_slice(&0x3Eu16.to_le_bytes());
    raw[20..24].copy_from_slice(&1u32.to_le_bytes());
    raw[40..48].copy_from_slice(&(shoff as u64).to_le_bytes()); // e_shoff
    raw[58..60].copy_from_slice(&64u16.to_le_bytes()); // e_shentsize
    raw[60..62].copy_from_slice(&3u16.to_le_bytes()); // e_shnum
    raw[62..64].copy_from_slice(&2u16.to_le_bytes()); // e_shstrndx = 2

    raw[64..64 + strtab_bytes.len()].copy_from_slice(strtab_bytes);

    // Section 0: NULL (name=0)
    // Section 1: .text (name=1, type=1 PROGBITS, flags=6 ALLOC|EXEC, addr=0x401000)
    let s1 = shoff + 64;
    raw[s1..s1 + 4].copy_from_slice(&1u32.to_le_bytes());
    raw[s1 + 4..s1 + 8].copy_from_slice(&1u32.to_le_bytes());
    raw[s1 + 8..s1 + 16].copy_from_slice(&6u64.to_le_bytes());
    raw[s1 + 16..s1 + 24].copy_from_slice(&0x0040_1000u64.to_le_bytes());

    // Section 2: .shstrtab (name=7, type=3 STRTAB, offset=64, size=17)
    let s2 = shoff + 128;
    raw[s2..s2 + 4].copy_from_slice(&7u32.to_le_bytes());
    raw[s2 + 4..s2 + 8].copy_from_slice(&3u32.to_le_bytes());
    raw[s2 + 24..s2 + 32].copy_from_slice(&64u64.to_le_bytes());
    raw[s2 + 32..s2 + 40].copy_from_slice(&(strtab_bytes.len() as u64).to_le_bytes());

    let elf = ElfFile::parse(&raw).unwrap();
    let sections = parse_elf64_sections(&elf, &raw).unwrap();
    assert_eq!(sections.len(), 3);
    assert_eq!(sections[0].name, "");
    assert_eq!(sections[1].name, ".text");
    assert_eq!(sections[1].addr, 0x0040_1000);
    assert_eq!(sections[2].name, ".shstrtab");
    assert_eq!(sections[1].name.as_ptr() as usize - raw.as_ptr() as usize, 65);

    // Kết thúc vòng đời của `elf`/`sections` trước khi sửa `raw`, sau đó phân tích lại để tránh E0502.
    raw[64 + strtab_bytes.len() - 1] = b'X';
    let elf_corrupt = ElfFile::parse(&raw).unwrap();
    assert!(matches!(
        parse_elf64_sections(&elf_corrupt, &raw),
        Err(ParseError::InvalidField { field: "shstrtab.name", .. })
    ));
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Remzi H. Arpaci-Dusseau & Andrea C. Arpaci-Dusseau — *Operating Systems: Three Easy Pieces (OSTEP)*: Ch. 13–23 (Virtual Memory & Address Spaces).
2. The Rustonomicon — *Meet Safe and Unsafe Rust & Foreign Function Interface (FFI)* (<https://doc.rust-lang.org/nomicon/>).
3. Aleph One (Elias Levy) — *Smashing The Stack For Fun And Profit* (Phrack 49, 1996) & Adam Shostack — *Threat Modeling: Designing for Security* (Wiley, 2014).
