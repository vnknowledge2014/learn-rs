# Chương 32: Kiến trúc trang Slotted-Page & Quản lý bộ nhớ đệm Buffer Pool (Slotted-Page Architecture & Buffer Pool Management)

## Giới thiệu & Mục tiêu học tập

Trong lịch sử vận hành các hệ thống dữ liệu quy mô lớn, hai nhóm sự cố âm thầm nhưng gây thiệt hại nặng nề bậc nhất ở tầng lưu trữ đều xuất phát từ việc đánh giá thấp khoảng cách giữa bộ nhớ RAM và ổ đĩa lưu trữ. Nhóm sự cố đầu tiên xảy ra khi một dịch vụ lưu trữ bản ghi độ dài biến thiên (như hồ sơ người dùng, nhật ký giao dịch hoặc thuộc tính JSON) theo kiểu nối tiếp thô hoặc chèn trực tiếp vào một tệp nhị phân phẳng: chỉ sau vài tuần có thêm, sửa và xóa, tệp dữ liệu bị **phân mảnh nội bộ (*internal fragmentation*)** nặng nề, dung lượng đĩa phình to gấp năm lần kích thước dữ liệu sống, còn mọi nỗ lực di chuyển bản ghi để dọn chỗ trống lại vô tình làm **lệch địa chỉ byte của toàn bộ chỉ mục B+ Tree bên ngoài**, khiến truy vấn trả về dữ liệu của khách hàng khác hoặc hỏng cấu trúc bảng. Một lỗi kinh điển không kém ở tầng trang dữ liệu là **lỗi cắt cụt độ dài (`u16` truncation)** và **tràn dưới phép trừ không dấu (`usize` underflow)**: khi không kiểm tra độ dài bản ghi trước khi ép về `u16`, một bản ghi nặng `65.540` byte có thể bị cắt cụt xuống `4` byte và lọt qua cổng kiểm tra, âm thầm ghi đè lên vùng nhớ lân cận hoặc làm sập tiến trình trong lúc phục vụ truy vấn sản xuất.

Nhóm sự cố thứ hai xuất hiện ở tầng đệm trung gian trên RAM khi hệ quản trị cơ sở dữ liệu xử lý đồng thời nhiều luồng đọc/ghi trong bộ nhớ giới hạn. Nếu một thuật toán thay thế trang đơn giản như **LRU (*Least Recently Used*)** được áp dụng máy móc mà không phân biệt trang đang được đọc (**ghim — *pinned***) với trang nhàn rỗi, bộ quản lý bộ nhớ đệm có thể trục xuất ngay trang RAM mà một truy vấn khác đang giữ tham chiếu đọc, tạo ra lỗi **dùng sau khi trục xuất (*Use-After-Eviction*)** — tương đương lỗ hổng *Use-After-Free* ngay ở tầng cơ sở dữ liệu. Tệ hơn nữa, một thao tác quét toàn bộ bảng dữ liệu lạnh lẽo kích thước hàng chục gigabyte (*Sequential Scan*) chạy qua một bộ nhớ đệm LRU thông thường sẽ tạo ra hiện tượng **ngập lụt bộ nhớ đệm (*Sequential Flooding*)**: hàng triệu trang chỉ đọc một lần đẩy sạch toàn bộ các nút gốc và nút nhánh nóng của cây chỉ mục ra khỏi RAM, khiến độ trễ p99 của toàn hệ thống vọt từ dưới một mili-giây lên hàng chục mili-giây chỉ trong vài giây. Đồng thời, nếu một lần đọc thuần túy hoặc một lần nạp lại khung làm vô tình xóa mất **cờ bẩn (*dirty flag*)** của trang đã sửa đổi chưa ghi xuống đĩa, toàn bộ các giao dịch đã xác nhận thành công có thể biến mất không dấu vết ngay lúc trang bị trục xuất.

Tiếp nối nền tảng vật lý đĩa cứng, độ trễ I/O tuần tự so với ngẫu nhiên và kỹ thuật mã hóa Little-Endian ở [Chương 31](./chuong_31.md), cấu trúc vòng đệm `VecDeque` đạt độ phức tạp $O(1)$ tại [Chương 28](./chuong_28.md), cùng mô hình quyền sở hữu và vay mượn an toàn của Rust từ [Chương 06](./chuong_06.md) và [Chương 07](./chuong_07.md), chương này tháo rời toàn bộ hai trụ cột của mọi động cơ lưu trữ hướng trang hiện đại (như PostgreSQL, SQLite và MySQL InnoDB): **Kiến trúc trang phân khe `SlottedPage` 4KB** và **Bộ quản lý bộ nhớ đệm `BufferPoolManager`**. Đây chính là tầng nền tảng mà cây chỉ mục B+ Tree ở [Chương 33](./chuong_33.md), nhật ký ghi trước WAL tại [Chương 34](./chuong_34.md) và cơ chế kiểm soát đồng thời đa phiên bản MVCC cùng tiến trình dọn rác `VACUUM` ở [Chương 35](./chuong_35.md) trực tiếp đứng lên vận hành (tra cứu nhất quán mọi thuật ngữ Việt–Anh tại [Bảng thuật ngữ](./GLOSSARY.md)).

Mục tiêu học tập của chương này:
- Giải thích lý do hệ quản trị cơ sở dữ liệu dùng trang cố định 4KB đến 16KB thay cho bản ghi rời.
- Phân tích bố cục nhị phân của Slotted-Page gồm header 8 byte, thư mục khe mọc xuôi và dữ liệu mọc ngược.
- Triển khai xóa bia mộ, cập nhật tại chỗ và nén trang bảo toàn định danh Rid không làm hỏng chỉ mục.
- Thiết kế BufferPoolManager quản lý khung RAM, pin_count, cờ bẩn và chính sách trục xuất LRU chống dùng sau khi giải phóng.
- Áp dụng luật mượn Rust để ngăn lỗi sử dụng con trỏ sau nén trang và sau trục xuất ngay lúc biên dịch.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Trước khi đi vào từng phép dịch byte Little-Endian và máy trạng thái của bộ quản lý khung nhớ, hãy đối chiếu hai cơ chế cốt lõi của chương với hai hình ảnh quen thuộc trong đời sống để nắm trọn trực giác thiết kế đằng sau chúng:

```text
┌────────────────────────────────────────────────────────────────────────────────────────┐
│            HÌNH TƯỢNG ĐỜI SỐNG: TRANG SỔ TAY HAI ĐẦU & BÀN HỌC THƯ VIỆN                │
├────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                        │
│ [1. KIẾN TRÚC SLOTTED-PAGE: TỜ GIẤY 4096 Ô CHỮ VIẾT NGƯỢC TỪ HAI ĐẦU]                  │
│ ┌────────────────────────────────────────────────────────────────────────────────────┐ │
│ │ Header (8B): [Mã trang: #1] [Số mục lục: 3] [Đáy giấy còn trống: byte 3934]        │ │
│ ├────────────────────────────────────────────────────────────────────────────────────┤ │
│ │ Mục 0 (4B): Tọa độ = 4050, Dài = 46B  │                                            │ │
│ │ Mục 1 (4B): Tọa độ = 0000 (ĐÃ XÓA!)   │ ▼ Thư mục khe mọc XUÔI từ trên xuống       │ │
│ │ Mục 2 (4B): Tọa độ = 3934, Dài = 66B  │                                            │ │
│ ├ - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - -┤ │
│ │                                                                                    │ │
│ │                   KHOẢNG GIẤY TRẮNG LIỀN KỀ Ở GIỮA (FREE SPACE)                    │ │
│ │                                                                                    │ │
│ ├ - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - - -┤ │
│ │ Bản ghi 2: [Lê Hoàng Cường - Hạng Kim Cương (66B)]   ▲ Dữ liệu mọc NGƯỢC lên trên  │ │
│ │ (Vùng chết 50B do Bản ghi 1 cũ bị xóa — chờ nén trang)                             │ │
│ │ Bản ghi 0: [Nguyễn Văn An - Hà Nội (46B)]                                          │ │
│ └────────────────────────────────────────────────────────────────────────────────────┘ │
│                                                                                        │
│ [2. BUFFER POOL MANAGER: BÀN HỌC THƯ VIỆN CÓ ĐÚNG K CHỖ ĐỂ SÁCH & KẸP ĐÁNH DẤU]        │
│                                                                                        │
│   Kho sách tầng hầm (Ổ đĩa SSD/HDD: hàng vạn trang 4KB)                                │
│            │                                       ▲                                   │
│            ▼  fetch_page() (miss -> đọc đĩa)       │ flush / evict nếu is_dirty=true   │
│   ┌────────────────────────────────────────────────────────────────────────────────┐   │
│   │ Mặt bàn học trên RAM chỉ có đúng 2 khung (Frame 0, Frame 1):                   │   │
│   │  - Frame 0: Trang #1  [pin_count = 1 (có người ĐANG ĐỌC -> CẤM CẤT ĐI!)]       │   │
│   │  - Frame 1: Trang #2  [pin_count = 0 (rảnh), is_dirty = true (có ghi chú bút)] │   │
│   └────────────────────────────────────────────────────────────────────────────────┘   │
│   Khi cần nạp Trang #3:                                                                │
│   -> Bỏ qua Frame 0 vì đang bị ghim!                                                   │
│   -> Chọn Frame 1 (nguội nhất & pin_count == 0), chép lại ghi chú xuống đĩa rồi mới    │
│      thu hồi bàn cho Trang #3! Nếu MỌI khung đều pin_count > 0 -> từ chối rõ ràng!     │
└────────────────────────────────────────────────────────────────────────────────────────┘
```

- **Trang sổ tay hai đầu (`SlottedPage`) giải quyết nghịch lý co giãn độ dài**: Hãy tưởng tượng bạn có một tờ giấy đúng `4096` ô chữ để chép hồ sơ khách hàng có độ dài ngắn dài rất khác nhau. Nếu bạn chép nối tiếp các hồ sơ từ đầu trang xuống, bạn không thể định vị nhanh hồ sơ thứ ba mà không đọc đếm từng chữ từ đầu, và khi sửa hồ sơ thứ nhất dài hơn một chút, bạn buộc phải tẩy xóa và chép lùi toàn bộ các hồ sơ bên dưới. Cách thiên tài của kiến trúc Slotted-Page là tách tờ giấy làm hai chiều đối nghịch: ở **mép trên cùng**, bạn lập một **Bảng mục lục (Slot Directory)** gồm các ô kích thước cố định `4` byte — mỗi mục chỉ ghi hai con số là *tọa độ bắt đầu* và *độ dài* của bài viết. Còn **nội dung bài viết thực tế**, bạn bắt đầu chép từ **dòng cuối cùng của tờ giấy chép ngược dần lên trên**. Khi muốn xóa bài viết ở mục lục số 1, bạn chỉ cần gạch bỏ tọa độ ở dòng mục lục số 1 thành `0` (bia mộ — *tombstone*) mà không cần dịch chuyển bất kỳ dòng chữ nào khác trên trang. Khi phần giấy ở giữa quá vụn vì nhiều vết xóa xen kẽ, bạn gom các bài viết còn sống dồn gọn xuống đáy giấy mới và chỉ cập nhật lại con số tọa độ trong bảng mục lục — **số thứ tự mục lục (`slot_id`) hoàn toàn không đổi**, nên mọi cuốn sổ mục lục bên ngoài trỏ vào *(Trang #1, Mục 2)* vẫn trỏ trúng đích mà không cần sửa lại một dấu phẩy nào.
- **Bàn học thư viện (`BufferPoolManager`) có ghim sách và giấy ghi chú**: Thư viện dưới tầng hầm chứa hàng trăm nghìn cuốn sách (tệp dữ liệu trên đĩa SSD), nhưng mặt bàn học trên phòng đọc (RAM dành cho Buffer Pool) chỉ bày được tối đa `K` cuốn sách mở sẵn cùng lúc. Mỗi khi có người cần tra cứu cuốn sách số `#3`, thủ thư kiểm tra trước xem sách đã nằm sẵn trên bàn chưa (*Buffer Hit*). Nếu chưa (*Buffer Miss*), thủ thư phải dọn một chỗ trống trên bàn bằng cách cất bớt một cuốn sách cũ về kho (*Eviction*). Tuy nhiên, có **hai luật sắt không thể phá vỡ**: thứ nhất, cuốn sách nào đang có độc giả đặt tay giữ đọc (**`pin_count > 0`**) thì thủ thư tuyệt đối **không được giật ra khỏi bàn** để đem cất, dù cuốn sách đó được mở ra từ rất lâu trước đó; thứ hai, nếu độc giả có dùng bút viết sửa chữ vào cuốn sách (**`is_dirty == true`**), thủ thư bắt buộc phải sao lưu lại thay đổi xuống kho tầng hầm trước khi giải phóng vị trí đó cho cuốn sách mới, và tuyệt đối không được tẩy xóa đánh dấu "đã sửa" chỉ vì có một độc giả khác đến sau chỉ lật xem lướt qua mà không viết thêm gì.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Phần cứng SSD/HDD, Bộ nhớ ảo 4KB–16KB & Vì sao Trang phải có Kích thước Cố định

Câu hỏi đầu tiên mà mọi kỹ sư khi tiếp cận nội tại cơ sở dữ liệu đều đặt ra là: *"Tại sao PostgreSQL, MySQL InnoDB hay SQLite không lưu trực tiếp từng hàng dữ liệu (`Row` / `Tuple`) thành những khối kích thước tùy ý trên đĩa cứng, mà luôn chia toàn bộ tệp dữ liệu thành các **Trang (Pages)** có kích thước cố định cứng nhắc?"* Câu trả lời không nằm ở sự tiện lợi lập trình, mà bắt nguồn sâu xa từ cách phần cứng lưu trữ vật lý, hệ điều hành và cơ chế khôi phục dữ liệu hoạt động cùng nhau.

Trước hết, ở tầng phần cứng ổ đĩa, đơn vị truyền tải và định địa chỉ vật lý nhỏ nhất không phải là từng byte đơn lẻ mà là từng **khối khu vực (*sector / page*)**:
- Các ổ đĩa cứng cơ học hiện đại (*Advanced Format 4Kn HDD*) sử dụng kích thước sector vật lý chuẩn **`4096` byte (`4KB`)**.
- Các ổ cứng thể rắn **NVMe SSD** bên trong còn tổ chức chip nhớ NAND flash theo cấu trúc phân cấp chặt chẽ hơn: mỗi **NAND Page** có kích thước vật lý phổ biến từ **`4KB` đến `16KB`** (đơn vị nhỏ nhất có thể đọc hoặc lập trình ghi dữ liệu), và hàng trăm NAND Page gộp thành một **Erase Block** kích thước vài megabyte (đơn vị nhỏ nhất có thể xóa trước khi ghi đè). Nếu cơ sở dữ liệu ghi một khối dữ liệu lẻ `150` byte hoặc `5000` byte không khớp ranh giới `4KB`, bộ điều khiển ổ đĩa và nhân hệ điều hành buộc phải thực hiện chu trình **Đọc – Sửa – Ghi (*Read-Modify-Write*)**: đọc nguyên trang `4KB` hoặc `16KB` hiện có lên bộ đệm, sửa đúng `150` byte đó rồi viết đè cả khối sang một vùng nhớ mới trên SSD — gây ra hiện tượng **khuếch đại ghi (*Write Amplification*)** làm giảm tuổi thọ chip nhớ NAND và suy giảm thông lượng I/O.
- Ở tầng **Bộ nhớ ảo (*Virtual Memory*)** của hệ điều hành, đơn vị ánh xạ trong bảng trang phần cứng (*Page Table* của CPU MMU) trên kiến trúc x86-64 mặc định là **`4KB` (`4096` byte)**, còn trên kiến trúc ARM64 như Apple Silicon là **`16KB` (`16384` byte)**. Khi kích thước trang của cơ sở dữ liệu là bội số nguyên của `4KB`, việc sao chép giữa vùng đệm trang của hệ điều hành hoặc giao thức I/O trực tiếp (*Direct I/O — `O_DIRECT`*) với khung trang trên RAM của `BufferPoolManager` diễn ra trọn vẹn trên từng khung phần cứng, không bao giờ bị vắt ngang ranh giới hai trang ảo.

Thứ hai, xét trên bài toán **đánh đổi kỹ thuật giữa `4KB`, `8KB` và `16KB`**:
- **SQLite** chọn mặc định **`4096` byte (`4KB`)**: vừa vặn đúng kích thước trang bộ nhớ ảo và sector 4Kn phổ biến nhất, giảm tối đa lượng dữ liệu thừa phải đọc/ghi khi tải một bản ghi nhỏ trong các thiết bị nhúng hay giao dịch điểm (*point lookup*).
- **PostgreSQL** chọn mặc định **`8192` byte (`8KB`)**: mở rộng không gian chứa hàng trăm khóa trong một nút chỉ mục B+ Tree (tăng **hệ số phân nhánh — *branching factor / fan-out*** ở [Chương 33](./chuong_33.md)), rút ngắn chiều cao cây chỉ mục xuống còn `3` đến `4` tầng cho hàng chục triệu dòng.
- **MySQL InnoDB** chọn mặc định **`16384` byte (`16KB`)**: tối ưu cho các bảng lớn nhiều cột có chiều dài bản ghi lớn hơn, đảm bảo ngay cả các hàng dữ liệu rộng vẫn nhét được ít nhất vài chục hàng trên mỗi trang lá B+ Tree trước khi phải tách nút.

Trong chương này và crate `ch32`, chúng ta chuẩn hóa `PAGE_SIZE = 4096` (`4KB`) để đồng bộ tuyệt đối với bộ nhớ ảo `4KB` và đơn vị sector chuẩn. Vì bố cục của chúng ta lưu tọa độ và độ dài bằng `u16` (giá trị tối đa `65.535`), thiết kế nhị phân này có thể dễ dàng nâng lên `8KB`, `16KB` hoặc `32KB` chỉ bằng cách thay đổi một hằng số `PAGE_SIZE` duy nhất mà không phải sửa bất kỳ độ rộng trường header nào.

---

### 2. Giải phẫu Nhị phân 4096 Byte của `SlottedPage`: Header 8B, Slot Directory, Endianness & Định danh `Rid`

Một `SlottedPage` không lưu trữ hàng loạt `Vec<Vec<u8>>` rời rạc trên Heap, bởi vì nếu lưu rời rạc trên Heap thì mỗi lần ghi trang xuống đĩa hoặc nạp từ đĩa lên RAM, động cơ lưu trữ sẽ phải tốn chi phí CPU tuần tự hóa (*serialize*) và giải tuần tự hóa (*deserialize*) hàng trăm cấp phát nhỏ. Thay vào đó, **toàn bộ trạng thái của một trang nằm gọn trong một mảng byte phẳng `[u8; 4096]` duy nhất**, và mọi thao tác đọc/ghi trường điều khiển đều làm việc trực tiếp trên các lát cắt byte theo thứ tự **Little-Endian** (`to_le_bytes` / `from_le_bytes`) giống chuẩn tệp nhị phân của [Chương 31](./chuong_31.md) để đảm bảo tệp cơ sở dữ liệu tương thích di động giữa CPU x86-64, ARM64 và mọi kiến trúc endianness khác nhau.

Sơ đồ giải phẫu từng byte bên trong `[u8; 4096]` của `SlottedPage`:

```text
ĐỊA CHỈ BYTE   VÙNG DỮ LIỆU & ĐỘ RỘNG             CHI TIẾT TRƯỜNG & BẤT BIẾN
───────────────────────────────────────────────────────────────────────────────────────────────
0x0000 (0)     ┌───────────────────────────────┐
               │ page_id: u32 (Little-Endian)  │  4 byte: Mã số trang duy nhất trên tệp đĩa
0x0004 (4)     ├───────────────────────────────┤
               │ slot_count: u16 (LE)          │  2 byte: Tổng số mục trong Slot Directory
0x0006 (6)     ├───────────────────────────────┤
               │ free_space_pointer: u16 (LE)  │  2 byte: Con trỏ đáy vùng trống (khởi tạo 4096)
0x0008 (8)     ╞═══════════════════════════════╡  ◄── PAGE_HEADER_SIZE = 8 byte
               │ Slot 0: offset(u16)|len(u16)  │  4 byte: offset >= 12 (hoặc 0 = Tombstone)
0x000C (12)    │ Slot 1: offset(u16)|len(u16)  │  4 byte
               │ ... mọc XUÔI từ 8 trở xuống   │
8 + 4*N        ├ - - - - - - - - - - - - - - - ┤  ◄── dir_end = 8 + slot_count * 4
               │                               │
               │   VÙNG TRỐNG LIỀN KỀ Ở GIỮA   │  contiguous_free_space = free_ptr - dir_end
               │   (Không gian có thể cấp phát)│
free_ptr       ├ - - - - - - - - - - - - - - - ┤  ◄── free_space_pointer (mọc NGƯỢC lên trên)
               │ Payload cho Slot N-1          │
               │ ...                           │
               │ Payload cho Slot 0            │  Mọi payload sống nằm trong [free_ptr .. 4096]
0x1000 (4096)  └───────────────────────────────┘  ◄── PAGE_SIZE = 4096
```

Hãy quan sát cách **bộ đôi định danh toàn cục `Rid` (*Record Identifier / Tuple ID*)** hoạt động trên cấu trúc này. Mỗi bản ghi trong toàn bộ bảng cơ sở dữ liệu được định danh duy nhất bởi cặp số nguyên 6 byte `Rid { page_id: u32, slot_id: u16 }`. Một cây chỉ mục B+ Tree ([Chương 33](./chuong_33.md)) hoặc khóa ngoại từ bảng khác chỉ lưu `Rid(page_id, slot_id)`, **tuyệt đối không lưu tọa độ byte `offset` vật lý** như `4050` hay `3934`. Khi một truy vấn tìm thấy `Rid(1, 2)`, bộ thực thi chỉ cần nạp Trang `#1`, nhảy thẳng tới vị trí `8 + 2 * 4 = 16` trong Slot Directory để đọc ra `(offset, length)` rồi cắt lát cắt `&self.data[offset .. offset + length]` trong độ phức tạp **$O(1)$ tuyệt đối** (chính xác một phép nhân dịch chỉ số khe và hai phép đọc `u16`). Tầng chỉ mục bên ngoài được **cách ly hoàn toàn (*indirection*)** khỏi mọi sự dịch chuyển byte xảy ra bên trong trang.

Tuy nhiên, chính phép tính toán tọa độ trên ranh giới `u16` và `usize` trong `insert_record` lại ẩn chứa **hai cái bẫy số học kinh điển** mà rất nhiều cài đặt cơ sở dữ liệu tự viết mắc phải:

1. **Bẫy tràn dưới số nguyên không dấu (`usize` underflow panic)**: Trong phiên bản ngây thơ, nếu lập trình viên viết `let free = (free_ptr as usize) - (dir_end + 4);`, khi trang đã đầy đến mức `free_ptr == dir_end` (hoặc nhỏ hơn `dir_end + 4` do đã cấp hết chỗ cho dữ liệu và chỉ còn lại 0–3 byte lẻ), phép trừ thẳng trên `usize` sẽ bị âm: ở bản biên dịch debug Rust sẽ **`panic!`** ngay lập tức với lỗi *"attempt to subtract with overflow"*, còn ở bản `--release` nó sẽ **quay vòng (*wrap around*) lên xấp xỉ `usize::MAX`** (`18.446.744.073.709.551.615`), khiến mọi phép kiểm tra `record.len() > free` đều sai bét và gây hoảng loạn bộ nhớ ở dòng cắt lát cắt phía sau! Cách giải quyết chuẩn mực trong Rust là dùng **`saturating_sub`** khi tính không gian trống `contiguous_free_space()` (giảm tối đa về `0`, không bao giờ âm) và so sánh `needed > available` trên kiểu `usize` trước khi trừ `free_ptr - record_len`.
2. **Bẫy cắt cụt kiểu `u16` (`65_540 as u16 == 4`)**: Giả sử một người gọi truyền một mảng byte khổng lồ dài `65.540` byte (`64KB + 4B`) vào `insert_record`. Nếu bạn viết `let record_len = record.len() as u16;` **trước** khi kiểm tra sức chứa, `rustc` (hoặc một số lập trình viên tin nhầm vào phép ép kiểu `as`) sẽ cắt bỏ toàn bộ bit cao trên bit thứ 16, biến `65.540` thành `4`! Trang còn trống `100` byte tưởng bản ghi chỉ dài `4` byte nên đồng ý chèn, dẫn tới sai lệch hoặc hoảng loạn `copy_from_slice`! Do đó, quy tắc bất di bất dịch trong `SlottedPage::try_insert_record` là **luôn so sánh `record.len()` ở kiểu `usize` với `Self::MAX_RECORD_SIZE` (`4084` byte) và với `available` trước khi ép kiểu `record.len() as u16`**.

Bên cạnh đó, khi một trang được đọc từ tệp đĩa vật lý lên RAM qua `SlottedPage::from_bytes(raw: [u8; PAGE_SIZE])`, dữ liệu từ đĩa không bao giờ được tin tưởng mù quáng vì đĩa cứng có thể gặp sự cố mất điện giữa chừng (*torn page*) hoặc lỗi bit (*bit rot*). Hàm `from_bytes` kiểm chứng toàn bộ **5 bất biến nhị phân**: (1) `free_space_pointer <= PAGE_SIZE`; (2) `PAGE_HEADER_SIZE + slot_count * SLOT_ENTRY_SIZE <= free_space_pointer` (thư mục khe không chồng lấn vùng bản ghi); (3) nếu khe là bia mộ (`offset == 0`) thì `length == 0`; (4) mọi khe sống phải có `offset >= free_space_pointer`; và (5) `offset + length <= PAGE_SIZE` kiểm tra qua `checked_add`. Nhờ vậy, không một lát cắt bộ nhớ nào trong `read_record` có thể vượt biên gây `panic!` sau khi `from_bytes` đã trả về `Ok(page)`.

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Giả sử một `SlottedPage` kích thước `4096` byte (`PAGE_HEADER_SIZE = 8`, `SLOT_ENTRY_SIZE = 4`) mới khởi tạo rỗng, sau đó bạn chèn liên tiếp các bản ghi có kích thước cố định **`100` byte** cho tới khi không thể chèn thêm được nữa.
1. Trang chứa được tối đa bao nhiêu bản ghi `100` byte? Sau khi chèn đủ số bản ghi đó, `slot_count`, `free_space_pointer` và `contiguous_free_space` có giá trị bằng bao nhiêu?
2. Nếu tiếp tục chèn thêm một bản ghi rỗng `&[]` (độ dài `0` byte), thao tác này có thành công không? Và nếu chèn một mảng dài `65_540` byte, vì sao hàm `try_insert_record` phải trả về `Err(PageError::RecordTooLarge)` thay vì `Err(PageError::PageFull)`?

- **Phân tích**:
  1. Không gian khả dụng sau 8 byte header là `4096 - 8 = 4088` byte. Mỗi bản ghi mới tốn đồng thời `100` byte dữ liệu ở đáy trang **và** `4` byte trong Slot Directory ở đầu trang — tổng cộng `104` byte cho mỗi bản ghi. Ta tính `4088 / 104 = 39` (dư `32` byte). Sau `39` lần chèn: `slot_count = 39`, thư mục khe kết thúc tại `8 + 39 * 4 = 164`, vùng dữ liệu chiếm `39 * 100 = 3900` byte từ đáy lên nên `free_space_pointer = 4096 - 3900 = 196`, và khoảng trống liền kề ở giữa còn đúng `196 - 164 = 32` byte.
  2. Vì `contiguous_free_space = 32` byte và một bản ghi rỗng `&[]` chỉ tốn `0 + 4 = 4` byte cho khe mới (`4 <= 32`), chèn `&[]` **thành công** và được cấp `slot_id = 39`, giảm khoảng trống xuống `28` byte! Còn với bản ghi `65_540` byte, giá trị này lớn hơn cả sức chứa tối đa lý thuyết của một trang trống (`MAX_RECORD_SIZE = 4096 - 8 - 4 = 4084` byte), nên ngay cả khi nén sạch trang hoặc đổi sang trang mới tinh cũng không thể chứa nổi — phân biệt rõ `RecordTooLarge` (bất khả thi với mọi trang) với `PageFull` (chỉ cần xin trang khác hoặc nén trang) giúp tầng gọi quyết định chính xác có nên cấp trang mới hay trả lỗi cho người dùng.
</details>

---

### 3. Xóa Bia mộ (`TOMBSTONE_OFFSET = 0`), Cập nhật Tại chỗ vs Di dời & Nén Trang (`compact`) Bảo toàn `Rid`

Trong cài đặt đơn giản ban đầu, nhiều giáo trình dùng `length == 0` để đánh dấu một khe đã bị xóa. Nhưng quy ước đó vướng phải một lỗ hổng ngữ nghĩa tinh tế: nếu một bản ghi hợp lệ thực sự mang dữ liệu rỗng `&[]` (0 byte — hoàn toàn hợp lệ trong các cấu trúc khóa-giá trị có giá trị rỗng hoặc dòng toàn giá trị mặc định), `length == 0` sẽ khiến hệ thống nhầm lẫn giữa **"bản ghi sống dài 0 byte"** với **"bản ghi đã bị xóa"**.

Để phân biệt rạch ròi hai trạng thái này mà vẫn giữ nguyên cấu trúc khe gọn nhẹ đúng `4` byte (`offset: u16, length: u16`), `SlottedPage` trong `ch32` chọn **`TOMBSTONE_OFFSET = 0`** làm giá trị lính canh đánh dấu khe đã xóa. Tại sao `offset == 0` là bất khả thi đối với mọi bản ghi còn sống? Bởi vì `8` byte đầu tiên `[0..8]` của trang bị chiếm dụng vĩnh viễn bởi `Header` (`page_id`, `slot_count`, `free_space_pointer`). Ngay cả khi một bản ghi rỗng `&[]` được chèn vào một trang mới tinh, tọa độ được cấp cho nó là `free_space_pointer = 4096` (hay tối thiểu luôn `>= 12` khi trang đầy), **tuyệt đối không bao giờ chạm vào byte `0`**. Do đó:
- Khe sống mang giá trị `offset >= 12` (kể cả khi `length == 0` cho bản ghi `&[]`).
- Khe bia mộ mang giá trị `offset == 0, length == 0` (`slot.is_deleted() == true`).

Từ nền tảng bia mộ sạch sẽ này, vòng đời sửa đổi dữ liệu trong trang vận hành qua ba cơ chế phối hợp chặt chẽ:

1. **Xóa trong $O(1)$ và Tái sử dụng Khe Bia mộ (*Tombstone Slot Reuse*)**: Khi gọi `delete_record(slot_id)`, `SlottedPage` chỉ ghi đè `4` byte ở đầu trang thành `RecordSlot { offset: 0, length: 0 }`, không chạm vào vùng payload dưới đáy. Ở lần gọi `try_insert_record` tiếp theo, trang quét tìm khe bia mộ đầu tiên (`first_deleted_slot`). Nếu tìm thấy một khe `sid` đang chết, bản ghi mới sẽ chiếm lại ngay vị trí khe `sid` đó mà **không tốn thêm `4` byte nào trong Slot Directory** (`slot_count` không phình ra vô hạn khi lặp lại thao tác xóa-rồi-thêm). Chi phí duy nhất cần lưu ý khi tái sử dụng `slot_id` trong một hệ quản trị cơ sở dữ liệu thật (như PostgreSQL `LP_DEAD` -> `LP_UNUSED`) là: chỉ mục bên ngoài trỏ vào `Rid` cũ phải đã được gỡ bỏ hoặc đánh dấu hết hạn trước khi cho phép tái sử dụng khe đó.
2. **Cập nhật Tại chỗ (*In-place Update*) vs Di dời Nội trang (*Intra-page Relocation*)**: Khi cập nhật `update_record(slot_id, new_record)`:
   - Nếu `new_record.len() <= slot.length`: dữ liệu mới được ghi đè thẳng vào vùng nhớ cũ `slot.offset .. slot.offset + new_len`, giữ nguyên `slot.offset` và giảm `slot.length` về `new_len`. Không mất bất kỳ byte nào ở khoảng trống liền kề `contiguous_free_space()`, phần dư nhỏ (`old_len - new_len`) trở thành một mảnh rác nhỏ ở đáy trang.
   - Nếu `new_record.len() > slot.length`: chỗ cũ không nhét vừa. `SlottedPage` cấp phát một khoảng mới ở `free_space_pointer - new_len`, ghi `new_record` vào đáy mới, và cập nhật `slot` tại chính `slot_id` cũ để trỏ sang `(new_offset, new_len)` mới! Vùng nhớ cũ ở phía dưới trở thành rác phân mảnh (`fragmented_bytes`), nhưng **tọa độ `Rid(page_id, slot_id)` vẫn bất biến 100%**.
3. **Nén trang (`compact()`) Bảo toàn `Rid`**: Theo thời gian, các thao tác xóa và cập nhật nới dài để lại các "lỗ thủng rác" ở vùng `[free_space_pointer .. PAGE_SIZE]`. Khi `try_insert_record` báo `PageFull` dù tổng dung lượng rác `fragmented_bytes()` cộng `contiguous_free_space()` vẫn đủ chứa bản ghi mới, hàm `compact()` dựng lại vùng payload bằng cách dồn chặt toàn bộ các bản ghi còn sống xuống sát đáy `PAGE_SIZE = 4096`, cập nhật lại `offset` mới trong từng khe tương ứng, và đẩy `free_space_pointer` xuống mức tối đa — **giữ nguyên tuyệt đối vị trí `slot_id` của từng khe trong Slot Directory**.

Tuy nhiên, việc `compact()` di chuyển vị trí byte của các bản ghi bên trong mảng `self.data` mở ra một câu hỏi an toàn bộ nhớ sống còn: **điều gì xảy ra nếu mã gọi vừa lấy một tham chiếu lát cắt `&[u8]` trỏ tới bản ghi ở `slot 2`, rồi ngay sau đó trang bị gọi `compact()` làm byte của bản ghi đó dời sang địa chỉ khác?**

Hãy quan sát mô hình **Aquascope (`R / W / O`)** giải thích cách trình kiểm tra mượn (*Borrow Checker*) của Rust ngăn chặn triệt để lỗi **dùng con trỏ sau nén trang (*Tuple Use-After-Compaction*)** ngay tại thời điểm biên dịch, trong khi C/C++ để lọt lỗi đọc nhầm rác âm thầm:

```text
MÃ NGUỒN RUST                          QUYỀN AQUASCOPE CỦA `page`   ĐIỀU XẢY RA TRONG MẢNG `[u8; 4096]`
───────────────────────────────────────────────────────────────────────────────────────────────────────
1. let mut page = SlottedPage::new(1);
   let s0 = page.insert_record(b"AAAA").unwrap();
   let s1 = page.insert_record(b"BBBB").unwrap();
   page.delete_record(s0).unwrap();    page: [R W O]                 [s0:DEL | s1:4088..4092]

2. let slice = page.read_record(s1)    page: [R - -]                 `slice` trỏ trực tiếp vào
       .unwrap();                      slice: [R - O] (mượn `&page`) &page.data[4088..4092] -> "BBBB"
                                       Mất quyền [W] trên `page`!    (0 copy — con trỏ vào giữa mảng!)

3. page.compact();   // LỖI E0502!     cần page: [- W -]             Nếu C++ cho phép chạy bước này:
                                       NHƯNG `page` chỉ có [R - -]!  1. compact() dời "BBBB" xuống [4092..4096]!
                                                                     2. Vùng [4088..4092] trở thành RÁC CŨ!
4. println!("{:?}", slice);            dùng `slice` sau bước 3       3. C++ `std::string_view` ĐỌC TRÚNG RÁC
                                       kéo dài borrow qua dòng 3!       HOẶC ĐỌC NHẦM DỮ LIỆU BẢN GHI KHÁC!!
```

Chính quy tắc độc quyền truy cập (*Aliasing XOR Mutability*) biến hợp đồng lưu trữ của `SlottedPage` thành một định lý được trình biên dịch chứng minh tĩnh: chừng nào bạn còn giữ một tham chiếu không sao chép `&[u8]` vào bên trong trang, không một thao tác ghi, xóa, cập nhật hay nén trang nào (`&mut self`) được phép chạm vào `SlottedPage` đó!

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Một `SlottedPage` (4096 byte) ban đầu trống. Bạn thực hiện đúng chuỗi thao tác sau:
- Chèn `s0`: `1500` byte.
- Chèn `s1`: `1500` byte.
- Chèn `s2`: `1000` byte.
- Gọi `delete_record(s1)`.

Hãy xác định:
1. Giá trị `slot_count()`, `live_record_count()`, `free_space_pointer()`, `contiguous_free_space()` và `fragmented_bytes()` ngay sau khi xóa `s1` là bao nhiêu?
2. Nếu gọi `try_insert_record(&[0u8; 1400])`, lệnh này có thành công ngay không? Nếu gọi `insert_with_compaction(&[0u8; 1400])`, `slot_id` trả về là bao nhiêu, và sau đó `free_space_pointer()` cùng `fragmented_bytes()` bằng bao nhiêu?

- **Phân tích**:
  1. Trước khi xóa: đã chèn `3` khe (`8 + 3 * 4 = 20` byte đầu trang) và `1500 + 1500 + 1000 = 4000` byte ở đáy trang (`free_space_pointer = 4096 - 4000 = 96`). Sau `delete_record(s1)`: `slot_count() = 3` (vì bia mộ vẫn giữ slot 1 trong thư mục), `live_record_count() = 2` (chỉ còn `s0` và `s2`), `free_space_pointer() = 96` (xóa bia mộ không dịch dữ liệu đáy!), `contiguous_free_space() = 96 - 20 = 76` byte, và `fragmented_bytes() = (4096 - 96) - (1500 + 1000) = 1500` byte.
  2. Gọi `try_insert_record(&[0u8; 1400])` **thất bại với `Err(PageError::PageFull)`** vì khoảng trống liền kề chỉ có `76` byte, mặc dù khe bia mộ `s1` giúp không tốn 4 byte slot. Khi gọi `insert_with_compaction(&[0u8; 1400])`: hàm thấy lỗi `PageFull` và `fragmented_bytes() == 1500 > 0`, nên tự động gọi `compact()` dồn `s0` (`1500`B) và `s2` (`1000`B) xuống đáy, đưa `free_space_pointer` lên `4096 - 2500 = 1596` (lúc này vùng trống liền kề thành `1596 - 20 = 1576` byte!). Sau đó thử chèn lại `1400` byte: hàm **tái sử dụng khe bia mộ `slot_id = 1`**, chèn `1400` byte vào `[196..1596]`, nên trả về `Ok(1)`, `free_space_pointer() = 196` và `fragmented_bytes() = 0`!
</details>

---

### 4. Bộ Quản lý Bộ nhớ Đệm (`BufferPoolManager`): Tại sao Tự Quản lý RAM, `pin_count`, Cờ bẩn & Quy tắc Trục xuất

Một câu hỏi kiến trúc cực kỳ thực tế thường gặp khi kỹ sư mới tiếp cận tầng lưu trữ cơ sở dữ liệu là: *"Nhân hệ điều hành Linux/macOS/Windows vốn đã có **OS Page Cache** (và lời gọi `mmap`) tự động giữ trang đĩa nóng trên RAM rồi, tại sao PostgreSQL, InnoDB, DuckDB hay RocksDB lại bỏ công xây dựng một **`BufferPoolManager` riêng ở không gian người dùng (*user space*)** thay vì ném toàn bộ tệp cho `mmap`?"*

Câu trả lời nằm ở **ba giới hạn chí tử của OS Page Cache và `mmap`** đối với tính toàn vẹn dữ liệu cơ sở dữ liệu:
1. **Mất quyền kiểm soát thứ tự ghi đĩa cho WAL (Write-Ahead Logging)**: Theo nguyên tắc bất khả xâm phạm của giao dịch ACID ([Chương 34](./chuong_34.md) & [Chương 35](./chuong_35.md)), một trang bẩn trên RAM **tuyệt đối không được ghi đè xuống tệp dữ liệu chính trên đĩa trước khi bản ghi nhật ký WAL mô tả thay đổi đó đã được `fsync` an toàn xuống đĩa**. Nếu dùng `mmap`, nhân hệ điều hành có thể tự ý xả (*flush*) bất kỳ trang RAM bẩn nào xuống đĩa bất cứ lúc nào để giải phóng bộ nhớ, phá vỡ hoàn toàn tính nguyên tử của giao dịch và khiến cơ sở dữ liệu không thể khôi phục khi mất điện!
2. **Không có cơ chế Ghim (`pin_count`) và Xử lý I/O Lỗi Lịch sự**: Khi dùng `mmap`, một phép truy cập con trỏ có thể gặp *page fault* bất ngờ khiến cả luồng làm việc bị đóng băng không thể kiểm soát, hoặc gặp lỗi đĩa I/O dẫn tới tín hiệu `SIGBUS` đánh sập toàn bộ tiến trình. Trong `BufferPoolManager` tự quản lý, mọi thao tác đọc/ghi đĩa đều đi qua các phương thức trả về `Result<..., BufferError>`, và mọi khung trang đang có luồng đọc/sửa được bảo vệ tuyệt đối bằng bộ đếm **`pin_count`**.
3. **Tránh Đệm Kép (*Double Buffering*) và Tùy biến Chính sách Trục xuất**: Nhân hệ điều hành chỉ nhìn thấy chuỗi byte vô hồn nên thường dùng biến thể LRU/Clock chung cho mọi ứng dụng, dễ bị quét tuần tự đánh sập bộ nhớ đệm. Một DBMS hiểu rõ cấu trúc B+ Tree (nút gốc luôn phải giữ nóng trên RAM, trang lá quét tuần tự chỉ đọc một lần) nên tự quản lý khung trang trên RAM — thậm chí kết hợp `O_DIRECT` để vượt qua OS Page Cache, tránh nhân đôi một trang 4KB ở cả user space lẫn kernel space.

Để vận hành an toàn và hiệu năng cao, `BufferPoolManager` trong `code/ch32/src/main.rs` tách biệt rạch ròi bốn thành phần hợp tác với nhau:

- **Mảng Khung Trang Cố định (`frames: Vec<PoolFrame>`)**: Thay vì phân bổ `SlottedPage` rời rạc trong một `HashMap<u32, Frame>` như bản đơn giản `BufferPool` (nơi mỗi lần thêm/xóa trang lại có thể làm bảng băm cấp phát lại hoặc di chuyển 4KB dữ liệu), `BufferPoolManager` cấp phát **một lần duy nhất đúng `capacity` khung trang (`PoolFrame`)** ngay lúc khởi tạo (`BufferPoolManager::new`). Mỗi khung có một chỉ số cố định là `frame_id: usize` trong `0..capacity`, mang theo `page: Option<SlottedPage>`, `is_dirty: bool`, và `pin_count: usize`. Các khung rỗi ban đầu nằm trong `free_list: VecDeque<usize>`.
- **Bảng Tra cứu Trang (`page_table: HashMap<u32, usize>`)**: Ánh xạ tức thời $O(1)$ từ mã trang đĩa `page_id: u32` sang số hiệu khung trên RAM `frame_id: usize`.
- **Bộ Đếm Ghim (`pin_count`) & Hợp đồng `LruReplacer`**:
  - Mỗi lần có người gọi `new_page()`, `fetch_page(id)`, hoặc `fetch_page_mut(id)`, bộ đếm `pin_count` của khung tăng thêm `1` và hàm gọi `replacer.pin(frame_id)` để **gỡ ngay khung đó khỏi danh sách ứng viên có thể trục xuất**.
  - Khi xong việc, người gọi bắt buộc gọi `unpin_page(id, is_dirty)`. Bộ đếm `pin_count` giảm `1`; chỉ khi `pin_count` chạm về **`0`**, khung mới được `replacer.unpin(frame_id)` đưa trở lại hàng đợi ứng viên có thể bị trục xuất.
  - Nếu toàn bộ `capacity` khung trên RAM đều đang có `pin_count > 0` mà có yêu cầu nạp trang mới, `acquire_frame()` trả về ngay lỗi tường minh **`Err(BufferError::AllFramesPinned { capacity })`** thay vì treo cứng tiến trình hoặc trục xuất bừa một khung đang có người đọc!
- **Bất biến Đơn điệu của Cờ Bẩn (`is_dirty`)**:
  Một trang trên RAM chỉ chuyển từ sạch (`false`) sang bẩn (`true`) khi bị sửa đổi (qua `fetch_page_mut` hoặc `unpin_page(id, true)`). Một lần đọc chỉ đọc (`fetch_page` rồi `unpin_page(id, false)`) hay một lần `put_page(page, false)` lên trang đã bẩn **tuyệt đối không được phép xóa cờ bẩn về `false`** (`frame.is_dirty |= is_dirty`). Cờ bẩn **chỉ duy nhất được đặt về `false` ngay sau khi `self.disk.write_page(...)` đã thực sự ghi thành công 4KB xuống đĩa** (trong `flush_page` hoặc lúc trục xuất khung bẩn ở `acquire_frame`).

Bên cạnh những bất biến ở tầng runtime (`pin_count`, `is_dirty`), hãy quan sát cách **Rust 2024 ánh xạ chính hợp đồng ghim trang này lên hệ thống kiểu tĩnh** qua sơ đồ Aquascope `[R W O]` dưới đây:

```text
MÃ NGUỒN RUST                             QUYỀN AQUASCOPE CỦA `bpm`      Ý NGHĨA BẢO VỆ TẦNG BUFFER POOL
────────────────────────────────────────────────────────────────────────────────────────────────────────
1. let mut bpm = BufferPoolManager::new(1, disk)?;
   let p1 = bpm.new_page()?;              bpm: [R W O]                   (new_page trả về u32, không giữ mượn!)
   bpm.unpin_page(p1, false)?;            p1 giờ pin_count == 0

2. let page_ref = bpm.fetch_page(p1)?;    bpm: [- - -] (KHÓA TOÀN BỘ!)  fetch_page(&mut self) trả &'a SlottedPage
                                          page_ref: [R - O]              Vòng đời 'a của page_ref gắn chặt
                                          (lúc này p1 đã pin_count=1)    vào &mut bpm — dù page_ref chỉ đọc!

3. let p2 = bpm.new_page()?; // LỖI E0499! cần bpm: [- W -]              Nếu giữ được page_ref xuyên qua dòng 3:
                                          NHƯNG `bpm` đang bị mượn       nếu không có pin_count, bpm có thể
                                          độc quyền bởi `page_ref`!      trục xuất khung p1 và ghi đè p2 vào đó!
4. println!("{:?}", page_ref.read_record(0));  kéo dài borrow qua dòng 3 -> Borrow Checker chặn bằng E0499!!
```

Nhờ `&'a mut self -> Result<&'a SlottedPage, BufferError>`, bạn **không bao giờ có thể vô tình giữ tham chiếu `&SlottedPage` vào một khung RAM trong khi gọi bất kỳ thao tác thay đổi trạng thái nào khác trên `bpm` (như `new_page`, `fetch_page`, `delete_page`)**, vì trình biên dịch chặn ngay từ vòng ngoài bằng lỗi **`E0499`**! Khi bạn chỉ giữ một hàm rút ngắn phạm vi `{ let rec = bpm.fetch_page(p1)?.read_record(0); ... }` hoặc sao chép dữ liệu cần thiết ra rồi gọi `bpm.unpin_page(p1, false)?`, tham chiếu mượn kết thúc đúng theo cơ chế NLL và trả lại toàn quyền `[R W O]` cho `bpm`.

Cũng chính quy tắc kiểm tra mượn NLL này lại giải thích một kỹ thuật lập trình cực kỳ quan trọng ngay bên trong thân hàm `fetch_page` của `BufferPoolManager` (được ghi nhận chính thức là *NLL Problem Case #3* — hay động lực ra đời của bộ phân tích *Polonius* trong trình biên dịch Rust): nếu bạn viết ngây thơ trong `fetch_page`:

```rust,ignore
if let Some(&fid) = self.page_table.get(&page_id) {
    return Ok(self.frames[fid].page.as_ref().unwrap()); // mượn `self.frames` kéo dài tới cuối hàm!
}
let fid = self.acquire_frame()?; // LỖI E0499: không thể mượn `&mut self` vì nhánh `if` đã trả tham chiếu từ `self`!
```

Trong Rust 2024, để tránh hoàn toàn bẫy `E0499` bên trong hàm trả về tham chiếu từ bộ nhớ đệm như `fetch_page`, ta tách bước tính toán sang một hàm phụ trả về giá trị số nguyên sở hữu `Result<usize, BufferError>` (`resolve_frame(page_id, mark_dirty)`). Khi `resolve_frame` trả về `fid: usize` (kiểu `Copy`), mọi lần mượn `&mut self` bên trong nó đã kết thúc hoàn toàn, và `fetch_page` chỉ có **một điểm trả về tham chiếu duy nhất** ở dòng cuối: `Ok(self.frames[fid].page.as_ref().expect(...))`!

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Xét một `BufferPoolManager` có sức chứa **`capacity = 1`**, đĩa ban đầu có trang `p1` chứa bản ghi `b"v1"`. Hãy lần lượt theo dõi từng bước sau và dự đoán kết quả (giá trị trả về, `pin_count`, `is_dirty`, và số lượt đọc/ghi đĩa):
1. Gọi `let p = bpm.fetch_page_mut(p1)?; p.insert_record(b"v2");` (sau đó kết thúc scope của `p`).
2. Gọi `bpm.fetch_page(p1)?;` (mượn đọc một lát rồi thả tham chiếu, **chưa** gọi `unpin_page` nào cả!).
3. Gọi `bpm.unpin_page(p1, false)?;` đúng một lần.
4. Tiếp tục gọi `bpm.new_page()?` để xin trang mới `p2`. Điều gì xảy ra ở bước 4? Vì sao?
5. Sau đó gọi tiếp `bpm.unpin_page(p1, false)?;` lần thứ hai rồi gọi lại `bpm.new_page()?`. Số lượt `writes()` trên đĩa lúc này bằng bao nhiêu?

- **Phân tích**:
  1. Bước 1: `p1` chưa có trên RAM (`misses = 1`, `disk.reads = 1`), được nạp vào khung `0` với `pin_count = 1` và **`is_dirty = true`** (vì dùng `fetch_page_mut`).
  2. Bước 2: `p1` đã nằm sẵn trên RAM (`hits = 1`, `disk.reads` vẫn là `1`), `pin_count` tăng từ `1` lên **`2`**.
  3. Bước 3: `unpin_page(p1, false)` giảm `pin_count` từ `2` xuống **`1`**. Dù tham số truyền vào là `is_dirty = false`, phép `|=` giữ nguyên **`is_dirty = true`**. Vì `pin_count == 1 > 0`, khung `0` **vẫn chưa được đưa vào `LruReplacer`** (`evictable_count == 0`).
  4. Bước 4: `bpm.new_page()` thấy `free_list` rỗng và `LruReplacer` không có ứng viên nào (`pin_count == 0` không có ai!), nên trả về ngay **`Err(BufferError::AllFramesPinned { capacity: 1 })`**, và **không cấp phát trang rác trên đĩa**!
  5. Bước 5: Lần `unpin_page(p1, false)` thứ hai đưa `pin_count` từ `1` về **`0`** và nạp khung `0` vào `LruReplacer`. Khi gọi lại `bpm.new_page()`, `acquire_frame()` trục xuất khung `0` (`p1`): vì `is_dirty == true`, nó buộc phải gọi `disk.write_page(p1, ...)` để lưu cả `b"v1"` lẫn `b"v2"` xuống đĩa trước khi giao khung `0` cho `p2`. Do đó `disk.writes()` tăng từ `0` lên **`1`**!
</details>

---

### 5. Chính sách Trục xuất Trang: LRU, Nghịch lý Quét Tuần tự (*Sequential Flooding*) & Thuật toán Clock / LRU-K

Dù `LruReplacer` rất dễ hiểu và chuẩn xác cho hầu hết khối lượng công việc thông thường, một kỹ sư thiết kế cơ sở dữ liệu cần nhìn rõ cả **hai mặt chi phí và điểm mù thuật toán** của LRU thuần túy:

1. **Chi phí triển khai `LruReplacer`**: Trong cài đặt tối giản dùng `VecDeque<usize>`, thao tác `pin()` và `unpin()` gọi `retain(|&id| id != frame_id)` tốn $O(C)$ với `C` là sức chứa Buffer Pool. Với `C` nhỏ vài nghìn khung thì vòng lặp trên mảng `VecDeque` liền kề cực nhanh nhờ cache L1, nhưng với Buffer Pool hàng chục gigabyte (`C` lên tới hàng triệu khung), `retain()` trở thành nút cổ chai $O(C)$ trên mỗi lần ghim/nhả trang! Để đạt **$O(1)$ thực sự** cho cả `pin`, `unpin` và `evict`, các hệ thống sản xuất dùng **Bảng băm kết hợp Danh sách liên kết đôi trên mảng chỉ số Arena (`Vec<Node>`)** — đúng cấu trúc `ArenaList` không cần `unsafe` mà bạn đã làm quen ở [Chương 27](./chuong_27.md) — hoặc chuyển sang thuật toán **Clock (Second-Chance)** không cần di chuyển nút mỗi lần đọc!
2. **Thảm họa Quét Tuần tự (*Sequential Scan Flooding*)**: Giả sử Buffer Pool có `3` khung (`capacity = 3`), đang giữ 3 trang cực nóng của chỉ mục gốc B+ Tree là `[P1, P2, P3]` (được truy cập hàng triệu lần). Bỗng nhiên có một truy vấn báo cáo quét tuần tự qua `4` trang dữ liệu lạnh chỉ dùng một lần là `P10 -> P11 -> P12 -> P13`, rồi sau đó hệ thống quay lại tra cứu chỉ mục `[P1, P2, P3]`:

```text
MÔ PHỎNG NGẬP LỤT BỘ NHỚ ĐỆM (SEQUENTIAL FLOODING) TRÊN LRU SỨC CHỨA 3 KHUNG
───────────────────────────────────────────────────────────────────────────────────────────────
Trạng thái nóng ban đầu (LRU ở trái, MRU ở phải):  [ P1, P2, P3 ]   (3 trang chỉ mục cực nóng!)

Bước 1: Đọc lạnh P10 (1 lần) -> Trục xuất P1 -> Đệm: [ P2, P3, P10 ]  (MISS!)
Bước 2: Đọc lạnh P11 (1 lần) -> Trục xuất P2 -> Đệm: [ P3, P10, P11 ] (MISS!)
Bước 3: Đọc lạnh P12 (1 lần) -> Trục xuất P3 -> Đệm: [ P10, P11, P12 ](MISS! MẤT SẠCH CHỈ MỤC!)
Bước 4: Đọc lạnh P13 (1 lần) -> Trục xuất P10-> Đệm: [ P11, P12, P13 ](MISS!)

► Sau khi quét xong: quay lại đọc P1, P2, P3 -> TOÀN BỘ 3 LẦN ĐỌC ĐỀU MISS 100%!
  Đệm bị chiếm trọn bởi P11, P12, P13 — những trang gần như không bao giờ được đọc lại nữa!
```

Trong công nghiệp, các hệ quản trị cơ sở dữ liệu giải quyết đồng thời cả **khóa tranh chấp LRU** lẫn **ngập lụt quét tuần tự** bằng ba biến thể thuật toán nổi tiếng:
- **Thuật toán Clock (*Second-Chance / Clock-Sweep*) — PostgreSQL**: Sắp xếp các khung thành một vòng tròn với một kim đồng hồ `hand` và mỗi khung có một bit tham chiếu (hoặc bộ đếm `usage_count` trong PostgreSQL). Khi cần trục xuất, kim quay vòng: nếu thấy khung có `pin_count == 0` và `referenced == true`, nó **xóa bit `referenced = false`** (tặng một cơ hội thứ hai) rồi bước tiếp; nếu gặp khung có `pin_count == 0` và `referenced == false`, nó trục xuất ngay khung đó! Khi truy cập trang đang có sẵn trong RAM, luồng đọc chỉ cần bật bit `referenced = true` tại chỗ trong $O(1)$ mà **không phải khóa toàn bộ danh sách liên kết LRU để dời nút**. (Bạn sẽ tự tay triển khai `ClockReplacer` ở Bài tập 2 cuối chương này!).
- **Thuật toán LRU-K (thường là `LRU-2`) — CMU BusTub & SQL Server**: Thay vì chỉ nhớ dấu thời gian truy cập gần nhất (`K = 1`), `LRU-K` ghi lại lịch sử **`K` lần truy cập gần nhất** của từng trang và tính *khoảng cách lùi thứ K* (*backward K-distance*). Một trang quét tuần tự chỉ mới được đọc `1` lần có khoảng cách lùi thứ 2 bằng **`+∞`**, nên nó lập tức bị đẩy về nhóm ưu tiên trục xuất đầu tiên thay vì hất cẳng trang chỉ mục nóng đã được đọc hàng chục lần!
- **Thuật toán Chèn Giữa (*Midpoint Insertion Strategy*) — MySQL InnoDB**: Chia danh sách LRU thành hai vùng: vùng **New / Young (`5/8`)** chứa các trang nóng thực sự và vùng **Old (`3/8`)** nằm ở nửa dưới. Trang mới nạp từ đĩa không được đưa lên đỉnh đầu danh sách như LRU cổ điển, mà được chèn vào **điểm nối giữa Old và Young**. Chỉ khi trang đó tiếp tục được truy cập lại sau một ngưỡng thời gian tối thiểu (`innodb_old_blocks_time`), nó mới được thăng hạng lên vùng Young; còn các trang quét tuần tự một lần sẽ trôi tuột khỏi đuôi vùng Old mà không hề làm xáo trộn vùng Young đang giữ các trang nóng!

<details><summary><b>Kiểm tra tư duy #4 — Mở xem phân tích</b></summary>

Giả sử một Buffer Pool có sức chứa `3` khung (ID `0, 1, 2`). Ban đầu cả `3` khung đều rảnh (`pin_count == 0`) với trạng thái Clock ban đầu như sau (kim `hand` đang trỏ tại khung `0`):
- Khung `0`: Trang `#10`, `pin_count = 0`, `referenced = true`
- Khung `1`: Trang `#20`, `pin_count = 1`, `referenced = true`
- Khung `2`: Trang `#30`, `pin_count = 0`, `referenced = true`

Bây giờ hệ thống cần trục xuất đúng **1 khung** bằng thuật toán **Clock (Second-Chance)** để nhường chỗ cho Trang `#40`. Hãy mô phỏng từng bước di chuyển của kim `hand` và cho biết **khung nào bị chọn làm nạn nhân**, bit `referenced` của các khung còn lại biến đổi thế nào, và `hand` dừng ở đâu sau khi trục xuất?

- **Phân tích**:
  1. Kim `hand` bắt đầu ở **Khung `0`** (`pin_count == 0`): thấy `referenced == true`, tặng cơ hội thứ hai -> đổi Khung `0` thành **`referenced = false`**, tiến `hand -> 1`.
  2. Kim `hand` ở **Khung `1`**: thấy **`pin_count == 1 > 0`** (đang bị ghim!), bắt buộc bỏ qua hoàn toàn (không sửa bit của Khung `1`), tiến `hand -> 2`.
  3. Kim `hand` ở **Khung `2`** (`pin_count == 0`): thấy `referenced == true`, tặng cơ hội thứ hai -> đổi Khung `2` thành **`referenced = false`**, tiến `hand -> 0`.
  4. Kim `hand` quay vòng lại **Khung `0`** (`pin_count == 0`): lúc này thấy **`referenced == false`**! Do đó **Khung `0` (Trang `#10`) bị chọn làm nạn nhân trục xuất**! Khung `0` được dọn trống để nạp Trang `#40`, còn kim đồng hồ `hand` dừng sẵn ở vị trí kế tiếp là **`(0 + 1) % 3 = 1`** để chuẩn bị cho lần tìm nạn nhân tiếp theo. (Lưu ý rằng Khung `2` bây giờ vẫn còn giữ `referenced == false` sau cú quét vừa rồi!).
</details>

---

### 6. Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

Bảng dưới đây đặt kiến trúc `SlottedPage` và `BufferPoolManager` bằng **Rust 2024** bên cạnh cách tiếp cận phổ biến trong `C / C++` và nhóm ngôn ngữ có bộ thu gom rác (`Python / JS / Go`):

| Tiêu chí kỹ thuật | `C / C++` | `Python / JS / Go` | `Rust 2024` |
|---|---|---|---|
| **Biểu diễn mảng trang 4KB** | `char data[4096]` hoặc `std::byte[4096]`, hay ép kiểu thẳng `reinterpret_cast<Header*>(data)` (rủi ro căn chỉnh & UB *strict aliasing*) | Python `bytearray(4096)` / `memoryview`, JS `Uint8Array` / `DataView`, Go `[4096]byte` + `binary.LittleEndian` | `[u8; 4096]` với `to_le_bytes()` / `from_le_bytes()` **0 UB**, trình biên dịch tối ưu thành 1 lệnh nạp thanh ghi trên x86-64/ARM64 |
| **An toàn lát cắt khi nén trang (`compact`)** | Trả con trỏ `const char*` hoặc `std::string_view`: giữ con trỏ qua `compact()` gây **Use-After-Compaction** âm thầm đọc rác | Hoặc trả về bản sao mới (tốn GC cấp phát), hoặc trả slice chia sẻ làm lộ dữ liệu cũ bị ghi đè | **Chặn lỗi `E0502` lúc biên dịch**: không thể giữ `&[u8]` từ `read_record` xuyên qua `compact()` hay `insert_record()` |
| **An toàn tham chiếu khi Buffer Pool trục xuất** | Trả `Page*`: quên `unpin` hoặc giữ con trỏ quá `evict()` dẫn đến trỏ nhầm vào trang khác vừa nạp vào cùng khung | Tốn bộ thu gom rác quét các đối tượng byte lớn, khó ghim chặt tập khung RAM cố định trên một dải nhớ trước | **Chặn lỗi `E0499` lúc biên dịch**: `&[u8]` / `&SlottedPage` khóa quyền `&mut BufferPoolManager` tới khi hết scope |
| **Kiểm soát tràn số header `u16` / `usize`** | Phép trừ `unsigned` quay vòng im lặng (*unsigned wraparound*), dễ thành lỗ hổng tràn bộ đệm heap khi chèn bản ghi lớn | Python `int` vô hạn không tràn nhưng chậm; Go tràn ngầm số nguyên không dấu | Kiểm tra kích thước ở `usize` trước khi ép `u16`, dùng `checked_add` / `saturating_sub` loại bỏ hoàn toàn tràn biên |
| **Chế độ an toàn & phụ thuộc** | Phụ thuộc kỷ luật lập trình viên, cần AddressSanitizer / Valgrind mới phát hiện lỗi lúc chạy | Chấp nhận chi phí runtime của GC và kiểm tra kiểu động | `#![forbid(unsafe_code)]`, **0 `unsafe`**, thuần `std`, phát hiện lỗi sở hữu và kiểu ngay khi biên dịch |

#### Năm Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Dùng `#[derive(Copy)]` cho cấu trúc trang 4KB (`SlottedPage`) hoặc `#[derive(Default)]` lên `[u8; 4096]`**:
   - ❌ **Đối mẫu**: Gắn `#[derive(Copy, Clone)]` lên struct chứa `[u8; 4096]` khiến mỗi lần truyền `page` qua hàm lại vô tình `memcpy` cả `4KB` trên ngăn xếp thay vì di chuyển quyền sở hữu có chủ đích, hoặc gắn `#[derive(Default)]` lên mảng 4096 byte rồi gặp lỗi `E0277`.
   - ✅ **Chuẩn mực**: Chỉ `#[derive(Clone)]` (không `Copy`) cho `SlottedPage` để ép lập trình viên dùng tham chiếu `&SlottedPage` / `&mut SlottedPage` hoặc di chuyển rõ ràng, và viết hàm tạo `SlottedPage::new(page_id)` khởi tạo tường minh `[0u8; PAGE_SIZE]`.
2. **Ép kiểu `record.len() as u16` trước khi kiểm tra dung lượng trang**:
   - ❌ **Đối mẫu**: Viết `let len = record.len() as u16;` trước phép so sánh `if len as usize > free`, khiến bản ghi `65_540` byte bị cắt cụt xuống `4` byte rồi vượt qua bước kiểm tra và làm sập `copy_from_slice`.
   - ✅ **Chuẩn mực**: Kiểm tra `record.len() > Self::MAX_RECORD_SIZE` và `needed > available` hoàn toàn trên `usize` trước khi thực hiện ép kiểu `record.len() as u16`.
3. **Trừ thẳng `free_ptr - (dir_end + 4)` trên kiểu không dấu hoặc không phân biệt bản ghi rỗng `&[]` với bia mộ**:
   - ❌ **Đối mẫu**: Trừ trực tiếp trên `usize` khi trang gần đầy (gây panic debug / wrap-around release), hoặc dùng `length == 0` đánh dấu đã xóa khiến bản ghi rỗng `&[]` không đọc lại được.
   - ✅ **Chuẩn mực**: Dùng `saturating_sub` / `checked_sub` khi tính khoảng trống liền kề và dùng `TOMBSTONE_OFFSET = 0` trên `offset` (vùng header không thể bị chạm tới) để tách bạch tuyệt đối bản ghi sống `&[]` với bia mộ.
4. **Xóa cờ bẩn `is_dirty` khi nạp lại trang sạch hoặc trả về sớm mượn `&self.frames` trong `fetch_page`**:
   - ❌ **Đối mẫu**: Ghi đè `frame.is_dirty = arg_is_dirty;` khi `unpin_page(id, false)` hay `put_page(page, false)` làm mất thay đổi chưa ghi đĩa; hoặc `return Ok(&self.frames[fid]...)` sớm trong `if let` gây kẹt `E0499`.
   - ✅ **Chuẩn mực**: Dùng phép hợp logic `frame.is_dirty |= is_dirty;` và chỉ xóa về `false` ngay sau `disk.write_page(...)`; trong `fetch_page`, tách bước tìm khung về `resolve_frame(...) -> Result<usize, BufferError>` rồi trả tham chiếu ở một dòng duy nhất cuối hàm.
5. **Trục xuất trang chưa xét `pin_count` hoặc ép kiểu `reinterpret_cast` cấu trúc Rust trực tiếp lên `[u8; 4096]`**:
   - ❌ **Đối mẫu**: Cho phép `evict()` chọn bất kỳ khung đầu hàng đợi LRU nào bất chấp đang có luồng đọc, hoặc dùng `unsafe` ép con trỏ `*const Header` vào mảng byte gây lỗi căn chỉnh (*alignment*) và phụ thuộc Endianness CPU.
   - ✅ **Chuẩn mực**: `LruReplacer` chỉ chứa các khung có `pin_count == 0`, trả `Err(BufferError::AllFramesPinned)` khi mọi khung đều bị ghim, và đọc/ghi mọi trường header qua `from_le_bytes` / `to_le_bytes` trong 100% Safe Rust.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Hãy tự tay biên dịch và chạy năm thí nghiệm độc lập dưới đây bằng `rustc --edition 2024`. Mỗi thí nghiệm tập trung kiểm chứng trực tiếp một cơ chế cốt lõi từ lớp byte `4KB` dưới đáy lên đến máy trạng thái `BufferPoolManager` hoàn chỉnh:

### Thí nghiệm 1: Giải phẫu nhị phân `SlottedPage` 4KB, ranh giới `39` bản ghi & bẫy cắt cụt `u16`

```rust
const PAGE_SIZE: usize = 4096;
const HEADER_SIZE: usize = 8;
const SLOT_SIZE: usize = 4;

struct MiniPage {
    data: [u8; PAGE_SIZE],
}

impl MiniPage {
    fn new(page_id: u32) -> Self {
        let mut p = Self { data: [0u8; PAGE_SIZE] };
        p.data[0..4].copy_from_slice(&page_id.to_le_bytes());
        p.data[4..6].copy_from_slice(&0u16.to_le_bytes());
        p.data[6..8].copy_from_slice(&(PAGE_SIZE as u16).to_le_bytes());
        p
    }

    fn slot_count(&self) -> u16 {
        u16::from_le_bytes(self.data[4..6].try_into().unwrap())
    }

    fn free_ptr(&self) -> u16 {
        u16::from_le_bytes(self.data[6..8].try_into().unwrap())
    }

    fn insert(&mut self, rec: &[u8]) -> Option<u16> {
        // Kiểm tra trên usize TRƯỚC khi ép sang u16 để tránh bẫy 65_540 as u16 == 4!
        if rec.len() > PAGE_SIZE - HEADER_SIZE - SLOT_SIZE {
            return None;
        }
        let count = self.slot_count();
        let ptr = self.free_ptr();
        let slot_pos = HEADER_SIZE + (count as usize) * SLOT_SIZE;
        let free = (ptr as usize).checked_sub(slot_pos + SLOT_SIZE)?;
        if rec.len() > free {
            return None;
        }
        let len_u16 = rec.len() as u16;
        let new_ptr = ptr - len_u16;
        self.data[new_ptr as usize..ptr as usize].copy_from_slice(rec);
        self.data[slot_pos..slot_pos + 2].copy_from_slice(&new_ptr.to_le_bytes());
        self.data[slot_pos + 2..slot_pos + 4].copy_from_slice(&len_u16.to_le_bytes());
        self.data[4..6].copy_from_slice(&(count + 1).to_le_bytes());
        self.data[6..8].copy_from_slice(&new_ptr.to_le_bytes());
        Some(count)
    }
}

fn main() {
    let mut page = MiniPage::new(1);
    let fixed_100 = [0xABu8; 100];
    for expected_slot in 0..39u16 {
        assert_eq!(page.insert(&fixed_100), Some(expected_slot));
    }
    assert_eq!(page.insert(&fixed_100), None); // Bản ghi thứ 40 bị từ chối sạch sẽ
    // Bản ghi lớn hơn u16::MAX (65_540 as u16 == 4) cũng bị từ chối thay vì cắt cụt!
    let mut fresh = MiniPage::new(2);
    assert_eq!(fresh.insert(&vec![0u8; 65_540]), None);
    println!(
        "Thí nghiệm 1 OK: 39 bản ghi 100B khớp 4KB, free_ptr={}, slot_count={}",
        page.free_ptr(),
        page.slot_count()
    );
}
```

### Thí nghiệm 2: Xóa bia mộ (`TOMBSTONE_OFFSET = 0`), phân mảnh chết & nén trang bảo toàn `slot_id`

```rust
const PAGE_SIZE: usize = 4096;
const HEADER: usize = 8;
const SLOT_LEN: usize = 4;

struct CompactPage {
    data: [u8; PAGE_SIZE],
}

impl CompactPage {
    fn new(id: u32) -> Self {
        let mut p = Self { data: [0u8; PAGE_SIZE] };
        p.data[0..4].copy_from_slice(&id.to_le_bytes());
        p.data[6..8].copy_from_slice(&(PAGE_SIZE as u16).to_le_bytes());
        p
    }
    fn slots(&self) -> u16 { u16::from_le_bytes(self.data[4..6].try_into().unwrap()) }
    fn free_ptr(&self) -> u16 { u16::from_le_bytes(self.data[6..8].try_into().unwrap()) }

    fn insert(&mut self, rec: &[u8]) -> Option<u16> {
        let n = self.slots();
        let ptr = self.free_ptr();
        let dir_end = HEADER + (n as usize) * SLOT_LEN;
        if rec.len() + SLOT_LEN > (ptr as usize).saturating_sub(dir_end) {
            return None;
        }
        let off = ptr - rec.len() as u16;
        self.data[off as usize..ptr as usize].copy_from_slice(rec);
        self.data[dir_end..dir_end + 2].copy_from_slice(&off.to_le_bytes());
        self.data[dir_end + 2..dir_end + 4].copy_from_slice(&(rec.len() as u16).to_le_bytes());
        self.data[4..6].copy_from_slice(&(n + 1).to_le_bytes());
        self.data[6..8].copy_from_slice(&off.to_le_bytes());
        Some(n)
    }

    fn delete(&mut self, sid: u16) -> bool {
        if sid >= self.slots() { return false; }
        let base = HEADER + (sid as usize) * SLOT_LEN;
        let off = u16::from_le_bytes(self.data[base..base + 2].try_into().unwrap());
        if off == 0 { return false; }
        self.data[base..base + 4].copy_from_slice(&0u32.to_le_bytes());
        true
    }

    fn read(&self, sid: u16) -> Option<&[u8]> {
        if sid >= self.slots() { return None; }
        let base = HEADER + (sid as usize) * SLOT_LEN;
        let off = u16::from_le_bytes(self.data[base..base + 2].try_into().unwrap()) as usize;
        let len = u16::from_le_bytes(self.data[base + 2..base + 4].try_into().unwrap()) as usize;
        (off != 0).then(|| &self.data[off..off + len])
    }

    fn compact(&mut self) -> usize {
        let old_ptr = self.free_ptr() as usize;
        let mut next = [0u8; PAGE_SIZE];
        next[0..6].copy_from_slice(&self.data[0..6]);
        let mut wptr = PAGE_SIZE;
        for sid in 0..self.slots() {
            let base = HEADER + (sid as usize) * SLOT_LEN;
            let off = u16::from_le_bytes(self.data[base..base + 2].try_into().unwrap()) as usize;
            let len = u16::from_le_bytes(self.data[base + 2..base + 4].try_into().unwrap()) as usize;
            if off == 0 { continue; }
            wptr -= len;
            next[wptr..wptr + len].copy_from_slice(&self.data[off..off + len]);
            next[base..base + 2].copy_from_slice(&(wptr as u16).to_le_bytes());
            next[base + 2..base + 4].copy_from_slice(&(len as u16).to_le_bytes());
        }
        next[6..8].copy_from_slice(&(wptr as u16).to_le_bytes());
        self.data = next;
        wptr - old_ptr
    }
}

fn main() {
    let mut p = CompactPage::new(7);
    let s0 = p.insert(&[]).unwrap();       // Bản ghi rỗng sống!
    let s1 = p.insert(&[0x11; 2000]).unwrap();
    let s2 = p.insert(&[0x22; 1500]).unwrap();
    assert_eq!(p.read(s0), Some(&[][..])); // Đọc được bản ghi rỗng hợp lệ

    assert!(p.delete(s1));                 // Xóa s1 (2000B rác)
    assert_eq!(p.read(s1), None);
    assert_eq!(p.insert(&[0x33; 1800]), None); // Chưa nén -> báo đầy!

    let reclaimed = p.compact();
    assert_eq!(reclaimed, 2000);
    assert_eq!(p.read(s0), Some(&[][..]));
    assert_eq!(p.read(s2), Some(&[0x22; 1500][..])); // RID của s2 vẫn giữ nguyên là 2!
    assert!(p.insert(&[0x33; 1800]).is_some());
    println!("Thí nghiệm 2 OK: thu hồi {reclaimed}B và bảo toàn slot_id sau nén.");
}
```

### Thí nghiệm 3: Kiểm chứng toàn vẹn trang thô từ đĩa (`validate_raw_page`) chống trang hỏng (*Torn Page*)

```rust
const PAGE_SIZE: usize = 4096;

fn validate_raw_page(raw: &[u8; PAGE_SIZE]) -> Result<(u32, u16, u16), &'static str> {
    let page_id = u32::from_le_bytes(raw[0..4].try_into().unwrap());
    let slot_count = u16::from_le_bytes(raw[4..6].try_into().unwrap());
    let free_ptr = u16::from_le_bytes(raw[6..8].try_into().unwrap());

    if free_ptr as usize > PAGE_SIZE {
        return Err("free_space_pointer vượt PAGE_SIZE");
    }
    let dir_end = 8 + (slot_count as usize) * 4;
    if dir_end > free_ptr as usize {
        return Err("thư mục khe đè lên vùng dữ liệu");
    }
    for sid in 0..slot_count {
        let base = 8 + (sid as usize) * 4;
        let off = u16::from_le_bytes(raw[base..base + 2].try_into().unwrap());
        let len = u16::from_le_bytes(raw[base + 2..base + 4].try_into().unwrap());
        if off == 0 {
            if len != 0 {
                return Err("bia mộ có độ dài khác 0");
            }
            continue;
        }
        if (off as usize) < (free_ptr as usize) {
            return Err("offset bản ghi xâm lấn khoảng trống");
        }
        let end = (off as usize).checked_add(len as usize).ok_or("tràn số")?;
        if end > PAGE_SIZE {
            return Err("bản ghi vượt quá ranh giới 4096");
        }
    }
    Ok((page_id, slot_count, free_ptr))
}

fn main() {
    let mut raw = [0u8; PAGE_SIZE];
    raw[0..4].copy_from_slice(&10u32.to_le_bytes());
    raw[4..6].copy_from_slice(&1u16.to_le_bytes());
    raw[6..8].copy_from_slice(&4090u16.to_le_bytes());
    raw[8..10].copy_from_slice(&4090u16.to_le_bytes());
    raw[10..12].copy_from_slice(&6u16.to_le_bytes());
    assert_eq!(validate_raw_page(&raw), Ok((10, 1, 4090)));

    // Giả lập hỏng 2 byte độ dài trên đĩa vượt quá 4096
    raw[10..12].copy_from_slice(&20u16.to_le_bytes());
    assert_eq!(validate_raw_page(&raw), Err("bản ghi vượt quá ranh giới 4096"));
    println!("Thí nghiệm 3 OK: phát hiện trang hỏng từ đĩa trước khi đọc lát cắt.");
}
```

### Thí nghiệm 4: Quan sát bất biến cờ bẩn (`is_dirty`) và hiện tượng ngập lụt LRU (*Sequential Flooding*)

```rust
use std::collections::{HashMap, VecDeque};

struct SimplePool {
    cap: usize,
    frames: HashMap<u32, bool>, // page_id -> is_dirty
    lru: VecDeque<u32>,
}

impl SimplePool {
    fn new(cap: usize) -> Self {
        Self { cap, frames: HashMap::new(), lru: VecDeque::new() }
    }

    fn access(&mut self, id: u32, dirty: bool) -> bool {
        let hit = self.frames.contains_key(&id);
        if !hit && self.frames.len() >= self.cap {
            if let Some(victim) = self.lru.pop_front() {
                self.frames.remove(&victim);
            }
        }
        let was_dirty = self.frames.get(&id).copied().unwrap_or(false);
        self.frames.insert(id, was_dirty || dirty); // Không bao giờ xóa cờ bẩn!
        self.lru.retain(|&x| x != id);
        self.lru.push_back(id);
        hit
    }
}

fn main() {
    let mut pool = SimplePool::new(3);
    // Nạp 3 trang chỉ mục cực nóng (trang 1 sửa bẩn, trang 2 & 3 sạch)
    pool.access(1, true);
    pool.access(2, false);
    pool.access(3, false);
    // Truy cập đọc (dirty=false) lại trang 1 -> cờ bẩn PHẢI giữ nguyên true!
    assert!(pool.access(1, false));
    assert_eq!(pool.frames.get(&1), Some(&true));

    // Quét tuần tự 4 trang lạnh 100..104 -> quét sạch cả 3 trang nóng khỏi bộ đệm!
    for cold in 100..104 {
        assert!(!pool.access(cold, false));
    }
    let hot_hits: usize = [1, 2, 3].into_iter().filter(|&id| pool.access(id, false)).count();
    assert_eq!(hot_hits, 0); // Chứng minh ngập lụt LRU: 0/3 trang nóng còn sống!
    println!("Thí nghiệm 4 OK: bảo toàn cờ bẩn & chứng minh LRU mất 100% trang nóng khi scan.");
}
```

### Thí nghiệm 5: Vòng đời đầy đủ của bộ quản lý khung có `pin_count`, ghim nhiều lần & lỗi cạn khung

```rust
use std::collections::{HashMap, VecDeque};

struct MiniBpm {
    cap: usize,
    pins: HashMap<u32, usize>,
    dirty: HashMap<u32, bool>,
    unpinned_lru: VecDeque<u32>,
    flushes: usize,
}

impl MiniBpm {
    fn new(cap: usize) -> Self {
        Self { cap, pins: HashMap::new(), dirty: HashMap::new(), unpinned_lru: VecDeque::new(), flushes: 0 }
    }

    fn fetch(&mut self, id: u32, write: bool) -> Result<(), &'static str> {
        if let Some(cnt) = self.pins.get_mut(&id) {
            *cnt += 1;
            *self.dirty.entry(id).or_default() |= write;
            self.unpinned_lru.retain(|&x| x != id);
            return Ok(());
        }
        if self.pins.len() >= self.cap {
            let victim = self.unpinned_lru.pop_front().ok_or("AllFramesPinned")?;
            self.pins.remove(&victim);
            if self.dirty.remove(&victim).unwrap_or(false) {
                self.flushes += 1;
            }
        }
        self.pins.insert(id, 1);
        self.dirty.insert(id, write);
        Ok(())
    }

    fn unpin(&mut self, id: u32, dirty: bool) -> Result<usize, &'static str> {
        let cnt = self.pins.get_mut(&id).ok_or("NotFound")?;
        if *cnt == 0 { return Err("ZeroUnpin"); }
        *cnt -= 1;
        *self.dirty.entry(id).or_default() |= dirty;
        if *cnt == 0 {
            self.unpinned_lru.push_back(id);
        }
        Ok(*cnt)
    }
}

fn main() {
    let mut bpm = MiniBpm::new(2);
    bpm.fetch(1, true).unwrap();
    bpm.fetch(2, false).unwrap();
    assert_eq!(bpm.fetch(3, false), Err("AllFramesPinned")); // Cả 2 khung đều ghim -> chặn an toàn!

    assert_eq!(bpm.unpin(1, false), Ok(0));
    bpm.fetch(3, false).unwrap(); // Trục xuất 1 (đang bẩn -> flushes += 1)
    assert_eq!(bpm.flushes, 1);
    assert!(!bpm.pins.contains_key(&1));
    assert_eq!(bpm.pins.get(&2), Some(&1)); // Trang 2 vẫn an toàn vì pin_count == 1!
    println!("Thí nghiệm 5 OK: pin_count ngăn Use-After-Eviction và trả lỗi AllFramesPinned.");
}
```

> **Mã nguồn chuẩn thực hành đầy đủ (`code/ch32/src/main.rs`)**: Cài đặt hoàn chỉnh toàn bộ hệ thống `SlottedPage` 4KB, đĩa giả lập tất định `InMemoryDisk`, `BufferPool` cơ bản và `BufferPoolManager` bằng 100% Safe Rust (`#![forbid(unsafe_code)]`, `0` cảnh báo với `-D warnings`, `0` `#[allow(dead_code)]`) kèm **25 unit tests** chạy hoàn toàn ngoại tuyến.

### Giải phẫu Kiến trúc Crate `ch32` & Bất biến Kỹ thuật

Để nối trực tiếp lý thuyết với thực hành sản xuất, toàn bộ crate [`code/ch32/src/main.rs`](./code/ch32/src/main.rs) được chia làm bốn tầng gắn kết rõ ràng:

1. **Tầng Định danh & Bố cục Trang (`Rid`, `RecordSlot`, `PageError`, `SlottedPage`)**:
   - Đóng gói mảng `[u8; 4096]` kèm header `8` byte theo chuẩn Little-Endian và định danh toàn cục `Rid { page_id, slot_id }`.
   - Cung cấp cả API cơ bản (`new`, `slot_count`, `free_space_pointer`, `insert_record`, `read_record`) lẫn API hoàn chỉnh cấp động cơ lưu trữ (`from_bytes`, `try_insert_record`, `insert_with_compaction`, `delete_record`, `update_record`, `compact`, `fragmented_bytes`, `contiguous_free_space`, `iter_live`).
   - Duy trì bất biến `TOMBSTONE_OFFSET = 0` để tách biệt bản ghi sống rỗng `&[]` với khe đã xóa, tái sử dụng khe bia mộ để ngăn phình Slot Directory, và bảo toàn tuyệt đối mọi `slot_id` sống sau `update_record` lẫn `compact()`.
2. **Tầng Lưu trữ Đĩa Giả lập (`DiskStorage`, `InMemoryDisk`)**:
   - Trừu tượng hóa các thao tác đọc, ghi và cấp phát khối `4KB` thông qua trait `DiskStorage`, giúp cô lập lớp `BufferPoolManager` khỏi hệ thống tệp tin vật lý trong quá trình kiểm thử và đếm chính xác từng lượt `reads()` / `writes()` trên đĩa.
3. **Tầng Đệm Cơ bản & Bộ chọn Nạn nhân (`BufferPool`, `LruReplacer`)**:
   - `BufferPool` giữ nguyên API nền tảng (`new`, `get_page`, `put_page`, `is_dirty`, `page_count`) bổ sung bộ đếm `dirty_evictions()` / `clean_evictions()` và bảo vệ sức chứa `0`.
   - `LruReplacer` quản lý riêng tập hợp các `frame_id` đang ở trạng thái nhàn rỗi (`pin_count == 0`), bảo đảm không bao giờ đề xuất trục xuất một khung đang được sử dụng.
4. **Tầng Quản lý Bộ nhớ Đệm Sản xuất (`BufferPoolManager<D: DiskStorage>`, `PoolMetrics`, `BufferError`)**:
   - Cấp phát tĩnh một lần đúng `capacity` khung `PoolFrame`, ánh xạ qua `page_table` và tái chế khung trống qua `free_list`.
   - Bảo vệ toàn vẹn dữ liệu bằng `pin_count`, giữ bất biến đơn điệu của cờ bẩn (`is_dirty |= ...`), đọc kiểm chứng trang từ đĩa trước khi trục xuất nạn nhân nhằm tránh đuổi oan trang sống khi gặp `PageNotFound`, và cung cấp `flush_page`, `flush_all_pages` cùng `delete_page` có kiểm tra `PageAlreadyPinned`.

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Dưới đây là 5 lỗi biên dịch Rust 2024 tiêu biểu nhất xuất hiện khi tự cài đặt hoặc sử dụng `SlottedPage` và `BufferPool`:

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **E0382** | `borrow of moved value: 'page'` | Truyền giá trị `page: SlottedPage` (không `Copy`) vào `put_page(page, ...)` làm chuyển quyền sở hữu vào `HashMap`, rồi đọc lại `page.page_id` phía sau. | Lưu `let id = page.page_id;` trước khi gọi `put_page`, hoặc đọc lại qua `pool.get_page(id)`. |
| **E0502** | `cannot borrow 'p' as mutable because it is also borrowed as immutable` | Đang giữ lát cắt `&[u8]` trả về từ `p.read_record(0)` (mượn `&p`) trong khi gọi `p.compact()` hoặc `p.insert_record(...)` (`&mut p`). | Chép dữ liệu cần giữ ra hoặc kết thúc dùng lát cắt trước khi sửa đổi trang (nhờ NLL). |
| **E0499** | `cannot borrow 'pool' as mutable more than once at a time` | Giữ tham chiếu trả về từ `pool.get_page(1)` hay `bpm.fetch_page(1)` (đều nhận `&mut self`) xuyên qua một lệnh gọi `&mut self` tiếp theo (`put_page` / `new_page`). | Giới hạn phạm vi tham chiếu trong `{ ... }` hoặc dùng hàm nội bộ trả về `usize` (`resolve_frame`) trước khi trả tham chiếu cuối hàm. |
| **E0277** | `the trait bound '[u8; 4096]: Default' is not satisfied` | Gắn `#[derive(Default)]` lên struct chứa `data: [u8; 4096]`; trait `Default` trong thư viện chuẩn chỉ được cài cho mảng tối đa `32` phần tử. | Xóa `#[derive(Default)]` và khởi tạo mảng tường minh `[0u8; PAGE_SIZE]` trong `new()`. |
| **E0308** | `mismatched types: expected 'u16', found 'usize'` | Gán trực tiếp `record.len()` (`usize`) vào trường `u16` của header/slot hoặc truyền độ dài `u16` vào chỉ số lát cắt `&self.data[..]`. | Kiểm tra giới hạn trên `usize` trước (`<= MAX_RECORD_SIZE`) rồi ép tường minh `as u16` hoặc dùng `try_into()`. |

### Chẩn đoán Thực tế từ `rustc` Khi Vi phạm Quy tắc Kiểu & Mượn trên `SlottedPage` và `BufferPool` (`E0277`, `E0308`, `E0382`, `E0502`, `E0499`)

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (dùng `rust,ignore` để minh họa 2 pha kiểm tra của rustc):
use std::collections::{HashMap, VecDeque};

#[derive(Default)] // LỖI E0277: [u8; 4096] không cài Default!
struct BadDefaultPage {
    page_id: u32,
    data: [u8; 4096],
}

fn demo_all_errors(mut pool: BufferPool, page: SlottedPage) {
    let len_u16: u16 = b"hello".len(); // LỖI E0308: expected `u16`, found `usize`

    pool.put_page(page, false);
    println!("ID: {}", page.page_id); // LỖI E0382: `page` đã move vào pool!

    let mut p = SlottedPage::new(2);
    let rec = p.read_record(0).unwrap();
    p.compact(); // LỖI E0502: `rec` vẫn đang mượn `&p`!
    println!("{:?}", rec);

    let r1 = pool.get_page(1);
    pool.put_page(SlottedPage::new(3), false); // LỖI E0499: `r1` vẫn đang giữ `&mut pool`!
    println!("{:?}", r1.map(|x| x.page_id));
}
```

Khi biên dịch bằng `rustc --edition 2024`, trình biên dịch luôn chạy **pha kiểm tra kiểu và trait trước**: nếu còn lỗi `E0277` hoặc `E0308`, `rustc` dừng ngay ở pha 1 và chưa in lỗi mượn:

```text
error[E0277]: the trait bound `[u8; 4096]: Default` is not satisfied
  --> /tmp/ch32_diag.rs:43:5
   |
40 | #[derive(Default)]
   |          ------- in this derive macro expansion
...
43 |     data: [u8; 4096],
   |     ^^^^^^^^^^^^^^^^ the trait `Default` is not implemented for `[u8; 4096]`
   |
   = help: the following other types implement trait `Default`:
             &[T]
             &mut [T]
             [T; 0]
             [T; 1]
             [T; 2]
             [T; 3]
             [T; 4]
             [T; 5]
           and 27 others

error[E0308]: mismatched types
  --> /tmp/ch32_diag.rs:61:24
   |
61 |     let len_u16: u16 = b"hello".len(); // E0308
   |                  ---   ^^^^^^^^^^^^^^ expected `u16`, found `usize`
   |                  |
   |                  expected due to this
   |
help: you can convert a `usize` to a `u16` and panic if the converted value doesn't fit
   |
61 |     let len_u16: u16 = b"hello".len().try_into().unwrap(); // E0308
   |                                      ++++++++++++++++++++
```

Sau khi bạn gỡ hai lỗi kiểu và trait ở pha 1, pha kiểm tra sở hữu (*Borrow Checker*) mới chạy và chỉ đích danh ba lỗi hệ thống `E0382`, `E0502` và `E0499`:

```text
error[E0382]: borrow of moved value: `page`
  --> /tmp/ch32_borrow.rs:43:24
   |
41 |     let page = SlottedPage::new(1);
   |         ---- move occurs because `page` has type `SlottedPage`, which does not implement the `Copy` trait
42 |     pool.put_page(page);
   |                   ---- value moved here
43 |     println!("ID: {}", page.page_id); // E0382
   |                        ^^^^^^^^^^^^ value borrowed here after move
   |
note: consider changing this parameter type in method `put_page` to borrow instead if owning the value isn't necessary
  --> /tmp/ch32_borrow.rs:27:34
   |
27 |     fn put_page(&mut self, page: SlottedPage) {
   |        -------- in this method   ^^^^^^^^^^^ this parameter takes ownership of the value
note: if `SlottedPage` implemented `Clone`, you could clone the value
  --> /tmp/ch32_borrow.rs:3:1
   |
 3 | struct SlottedPage {
   | ^^^^^^^^^^^^^^^^^^ consider implementing `Clone` for this type
...
42 |     pool.put_page(page);
   |                   ---- you could clone this value

error[E0502]: cannot borrow `p` as mutable because it is also borrowed as immutable
  --> /tmp/ch32_borrow.rs:47:5
   |
46 |     let rec = p.read_record(0).unwrap();
   |               - immutable borrow occurs here
47 |     p.compact(); // E0502
   |     ^^^^^^^^^^^ mutable borrow occurs here
48 |     println!("{:?}", rec);
   |                      --- immutable borrow later used here

error[E0499]: cannot borrow `pool` as mutable more than once at a time
  --> /tmp/ch32_borrow.rs:51:5
   |
50 |     let r1 = pool.get_page(1);
   |              ---- first mutable borrow occurs here
51 |     pool.put_page(SlottedPage::new(3)); // E0499
   |     ^^^^ second mutable borrow occurs here
52 |     println!("{:?}", r1.map(|x| x.page_id));
   |                      -- first borrow later used here
```

Hãy để ý thông điệp cực kỳ chính xác của trình biên dịch ở hai lỗi cuối: ở `E0502`, lát cắt `rec` là một lần mượn bất biến `&p` nên xung đột với `p.compact()`; còn ở `E0499`, kết quả `r1` tuy mang kiểu `Option<&SlottedPage>`, nhưng nó xuất phát từ hàm `get_page(&mut self)` nên giữ chặt **lần mượn khả biến đầu tiên trên `pool`** — buộc `rustc` báo lỗi mượn khả biến kép `E0499` chứ không phải `E0502`.

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ
1. **Trang kích thước cố định (`4KB`–`16KB`)**: Khớp với sector vật lý của ổ đĩa và trang bộ nhớ ảo của hệ điều hành, tránh chu trình đọc-sửa-ghi lãng phí và tối ưu hệ số phân nhánh cho chỉ mục B+ Tree ở chương tiếp theo.
2. **Kiến trúc `SlottedPage` hai đầu tiến vào giữa**: Header `8` byte cùng thư mục khe `4` byte mọc xuôi từ đầu trang, dữ liệu bản ghi mọc ngược từ đáy `4096` lên trên, và kiểm tra ranh giới trên `usize` trước khi ép `u16` để chặn đứng lỗi tràn âm và cắt cụt độ dài.
3. **Bia mộ `TOMBSTONE_OFFSET = 0`, cập nhật & nén trang bảo toàn `Rid`**: Dùng `offset == 0` tách bạch khe đã xóa khỏi bản ghi rỗng hợp lệ `&[]`; cập nhật tại chỗ hoặc di dời nội trang kèm `compact()` giúp thu hồi rác mà vẫn giữ nguyên tuyệt đối `Rid(page_id, slot_id)` cho mọi chỉ mục bên ngoài.
4. **Quản lý khung RAM bằng `pin_count` và cờ bẩn đơn điệu**: `BufferPoolManager` không bao giờ trục xuất khung đang có `pin_count > 0` (trả `AllFramesPinned` khi cạn khung) và chỉ xóa cờ bẩn `is_dirty` sau khi `disk.write_page` thực sự hoàn tất.
5. **Chính sách trục xuất & Bảo vệ tĩnh từ Borrow Checker**: LRU thuần dễ bị ngập lụt khi quét tuần tự nên các CSDL lớn chuyển sang **Clock**, **LRU-K** hoặc **Midpoint Insertion**; đồng thời quy tắc mượn Rust (`E0502`, `E0499`) biến các bất biến chống dùng-sau-nén-trang và dùng-sau-trục-xuất thành định lý kiểm chứng ngay lúc biên dịch.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Tính sức chứa trang lý thuyết & Tỷ lệ sử dụng trang `page_utilization_bps`)**:
   Viết hai hàm thuần túy hỗ trợ phân tích hiệu suất nhồi trang:
   - `pub fn max_records_in_page(page_size: usize, header_size: usize, slot_size: usize, record_len: usize) -> usize`: tính số bản ghi độ dài cố định `record_len` tối đa chứa được trong một trang. Xử lý an toàn các trường hợp biên `page_size <= header_size` hoặc `record_len + slot_size == 0` bằng `checked_sub` / `checked_div` (trả về `0` thay vì panic).
   - `pub fn page_utilization_bps(page: &SlottedPage) -> u32`: tính tỷ lệ phần vạn (*basis points*, `0..=10_000`) không gian thực sự hữu ích của `page`, bằng `(PAGE_HEADER_SIZE + live_slots * SLOT_ENTRY_SIZE + live_payload_bytes) * 10_000 / PAGE_SIZE`. Viết test kiểm chứng `39` bản ghi cho `(4096, 8, 4, 100)` và sự sụt giảm tỷ lệ hữu ích khi xóa bản ghi tạo rác.
2. **Bài tập 2 (Trung bình — Bộ chọn Nạn nhân Đồng hồ `ClockReplacer` / Second-Chance Algorithm)**:
   Thay vì danh sách LRU phải dời nút, cài đặt `pub struct ClockReplacer` mô phỏng thuật toán quét kim đồng hồ (giống PostgreSQL):
   - Khởi tạo `ClockReplacer::new(capacity: usize)` với mảng trạng thái gồm `in_replacer: bool` và `referenced: bool`, cùng con trỏ `hand: usize`.
   - Cài đặt `pin(&mut self, frame_id: usize)` (gỡ khỏi tập ứng viên), `unpin(&mut self, frame_id: usize)` (đưa vào tập ứng viên với `referenced = true`), `evict(&mut self) -> Option<usize>` (quay kim `hand`: nếu `referenced == true` thì hạ xuống `false` và đi tiếp; nếu `referenced == false` thì gỡ khung đó, đặt `hand` sang vị trí kế tiếp và trả về `Some(frame_id)`), và `len(&self) -> usize`.
   - Viết unit test kiểm chứng cơ chế cơ hội thứ hai, bỏ qua khung đã ghim, và trả về `None` khi không còn ứng viên.
3. **Bài tập 3 (Nâng cao — Bộ quản lý Tệp Trang Tuần tự `HeapPageFile` Cấp phát & Truy xuất qua `Rid`)**:
   Xây dựng `pub struct HeapPageFile` kết hợp `Vec<SlottedPage>` và `Rid`:
   - `pub fn new() -> Self` khởi tạo tệp trống bắt đầu `page_id` từ `1`.
   - `pub fn insert(&mut self, record: &[u8]) -> Result<Rid, PageError>`: từ chối bản ghi vượt `SlottedPage::MAX_RECORD_SIZE`; thử lần lượt các trang hiện có bằng `insert_with_compaction(record)` để tận dụng khe bia mộ và tự động nén trang khi bị phân mảnh; chỉ cấp trang `SlottedPage` mới khi không trang cũ nào nhét vừa.
   - `pub fn get(&self, rid: Rid) -> Option<&[u8]>` và `pub fn delete(&mut self, rid: Rid) -> Result<(), PageError>` cùng `pub fn page_count(&self) -> usize`.
   - Viết test kiểm chứng chèn xuyên qua nhiều trang `4KB`, xóa dữ liệu trên Trang 1 tạo rác phân mảnh, rồi chèn một bản ghi mới lấp lại được vào chính Trang 1 nhờ tự động nén thay vì mở thừa Trang 3.

---

### Gợi ý & Lời giải

<details>
<summary><b>Bài tập 1 — Gợi ý</b></summary>

Với `max_records_in_page`, kiểm tra `let usable = page_size.checked_sub(header_size)?;` và `let cost = record_len.checked_add(slot_size)?;` rồi thực hiện `usable.checked_div(cost)`. Với `page_utilization_bps`, duyệt `page.iter_live()` để cộng đồng thời số lượng bản ghi sống và tổng độ dài payload bằng `usize`, nhân với `10_000` trước khi chia cho `PAGE_SIZE`.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
/// Tính số bản ghi độ dài cố định tối đa khớp trong một Slotted-Page.
pub fn max_records_in_page(
    page_size: usize,
    header_size: usize,
    slot_size: usize,
    record_len: usize,
) -> usize {
    let Some(usable) = page_size.checked_sub(header_size) else {
        return 0;
    };
    let Some(per_record_cost) = record_len.checked_add(slot_size) else {
        return 0;
    };
    usable.checked_div(per_record_cost).unwrap_or(0)
}

/// Tính tỷ lệ phần vạn (0..=10_000) dung lượng đang chứa dữ liệu sống + metadata sống.
pub fn page_utilization_bps(page: &SlottedPage) -> u32 {
    let mut live_slots = 0usize;
    let mut live_payload = 0usize;
    for (_, bytes) in page.iter_live() {
        live_slots += 1;
        live_payload += bytes.len();
    }
    let useful = PAGE_HEADER_SIZE + live_slots * SLOT_ENTRY_SIZE + live_payload;
    ((useful * 10_000) / PAGE_SIZE) as u32
}

#[test]
fn capacity_and_utilization_report_match_boundaries() {
    assert_eq!(max_records_in_page(4096, 8, 4, 100), 39);
    assert_eq!(max_records_in_page(4096, 8, 4, 0), 1022);
    assert_eq!(max_records_in_page(4, 8, 4, 100), 0);
    assert_eq!(max_records_in_page(4096, 8, 0, 0), 0);

    let mut page = SlottedPage::new(1);
    let s0 = page.insert_record(&[1u8; 2000]).unwrap();
    let s1 = page.insert_record(&[2u8; 1000]).unwrap();
    let full_bps = page_utilization_bps(&page);
    assert!(full_bps > 7300 && full_bps < 7400);

    page.delete_record(s0).unwrap();
    let after_delete_bps = page_utilization_bps(&page);
    assert!(after_delete_bps < full_bps);
    assert_eq!(page.read_record(s1), Some(&[2u8; 1000][..]));
}
```
</details>

<details>
<summary><b>Bài tập 2 — Gợi ý</b></summary>

Duy trì biến đếm `count: usize` theo dõi chính xác số phần tử đang có `in_replacer == true`. Trong `evict()`, nếu `count == 0` thì trả về `None` ngay lập tức để vòng lặp `loop` chắc chắn luôn kết thúc trong tối đa `2 * capacity` bước quay kim.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
#[derive(Debug, Clone, Copy)]
struct ClockSlot {
    in_replacer: bool,
    referenced: bool,
}

/// Bộ chọn nạn nhân theo thuật toán Đồng hồ (Second-Chance / Clock-Sweep).
pub struct ClockReplacer {
    slots: Vec<ClockSlot>,
    hand: usize,
    count: usize,
}

impl ClockReplacer {
    pub fn new(capacity: usize) -> Self {
        Self {
            slots: vec![
                ClockSlot {
                    in_replacer: false,
                    referenced: false,
                };
                capacity
            ],
            hand: 0,
            count: 0,
        }
    }

    pub fn pin(&mut self, frame_id: usize) {
        if let Some(slot) = self.slots.get_mut(frame_id)
            && slot.in_replacer
        {
            slot.in_replacer = false;
            slot.referenced = false;
            self.count -= 1;
        }
    }

    pub fn unpin(&mut self, frame_id: usize) {
        if let Some(slot) = self.slots.get_mut(frame_id) {
            if !slot.in_replacer {
                slot.in_replacer = true;
                self.count += 1;
            }
            slot.referenced = true;
        }
    }

    pub fn evict(&mut self) -> Option<usize> {
        if self.count == 0 || self.slots.is_empty() {
            return None;
        }
        let n = self.slots.len();
        loop {
            let idx = self.hand;
            self.hand = (self.hand + 1) % n;
            let slot = &mut self.slots[idx];
            if !slot.in_replacer {
                continue;
            }
            if slot.referenced {
                slot.referenced = false; // Tặng một cơ hội thứ hai rồi đi tiếp
            } else {
                slot.in_replacer = false;
                self.count -= 1;
                return Some(idx);
            }
        }
    }

    pub fn len(&self) -> usize {
        self.count
    }

    pub fn is_empty(&self) -> bool {
        self.count == 0
    }
}

#[test]
fn clock_replacer_respects_second_chance_and_pins() {
    let mut clock = ClockReplacer::new(3);
    assert_eq!(clock.evict(), None);

    clock.unpin(0);
    clock.unpin(1);
    clock.unpin(2);
    assert_eq!(clock.len(), 3);

    // Khung 0 được ghim lại -> kim đồng hồ phải bỏ qua khung 0!
    clock.pin(0);
    assert_eq!(clock.len(), 2);

    // Lần quét 1: hạ bit referenced của 1 và 2; lần quét 2: trục xuất 1!
    assert_eq!(clock.evict(), Some(1));
    assert_eq!(clock.len(), 1);

    // Khung 2 chưa được unpin lại -> đến lượt nó bị trục xuất kế tiếp
    assert_eq!(clock.evict(), Some(2));
    assert!(clock.is_empty());
    assert_eq!(clock.evict(), None);
}
```
</details>

<details>
<summary><b>Bài tập 3 — Gợi ý</b></summary>

Vì `next_page_id` cấp liên tục từ `1`, trang ứng với `rid.page_id` nằm ngay ở chỉ số `rid.page_id.checked_sub(1)? as usize` trong `self.pages`. Khi chèn, duyệt lần lượt `self.pages.iter_mut()` gọi `page.insert_with_compaction(record)`: nếu trả về `Ok(slot_id)` thì trả ngay `Ok(Rid::new(page.page_id, slot_id))`; chỉ khi toàn bộ trang hiện có đều trả `Err(PageError::PageFull { .. })` mới tạo thêm `SlottedPage` mới.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
/// Bộ quản lý tập hợp trang `SlottedPage` nối tiếp định vị bằng `Rid`.
pub struct HeapPageFile {
    pages: Vec<SlottedPage>,
    next_page_id: u32,
}

impl HeapPageFile {
    pub fn new() -> Self {
        Self {
            pages: Vec::new(),
            next_page_id: 1,
        }
    }

    pub fn insert(&mut self, record: &[u8]) -> Result<Rid, PageError> {
        if record.len() > SlottedPage::MAX_RECORD_SIZE {
            return Err(PageError::RecordTooLarge {
                len: record.len(),
                max: SlottedPage::MAX_RECORD_SIZE,
            });
        }

        for page in &mut self.pages {
            if let Ok(slot_id) = page.insert_with_compaction(record) {
                return Ok(Rid::new(page.page_id, slot_id));
            }
        }

        let page_id = self.next_page_id;
        self.next_page_id += 1;
        let mut new_page = SlottedPage::new(page_id);
        let slot_id = new_page.try_insert_record(record)?;
        self.pages.push(new_page);
        Ok(Rid::new(page_id, slot_id))
    }

    pub fn get(&self, rid: Rid) -> Option<&[u8]> {
        let idx = rid.page_id.checked_sub(1)? as usize;
        self.pages.get(idx)?.read_record(rid.slot_id)
    }

    pub fn delete(&mut self, rid: Rid) -> Result<(), PageError> {
        let Some(idx) = rid.page_id.checked_sub(1).map(|i| i as usize) else {
            return Err(PageError::CorruptedLayout("page_id không thể bằng 0"));
        };
        let Some(page) = self.pages.get_mut(idx) else {
            return Err(PageError::CorruptedLayout("trang không tồn tại trong tệp"));
        };
        page.delete_record(rid.slot_id)
    }

    pub fn page_count(&self) -> usize {
        self.pages.len()
    }
}

#[test]
fn heap_page_file_allocates_pages_and_reclaims_fragmented_page() {
    let mut heap = HeapPageFile::new();
    let r1 = heap.insert(&[0x11u8; 1200]).unwrap();
    let r2 = heap.insert(&[0x22u8; 1300]).unwrap();
    let r3 = heap.insert(&[0x33u8; 1300]).unwrap();
    // Bản ghi thứ 4 không vừa Trang 1 -> tự động cấp Trang 2
    let r4 = heap.insert(&[0x44u8; 1500]).unwrap();
    assert_eq!(heap.page_count(), 2);
    assert_eq!(r1.page_id, 1);
    assert_eq!(r4.page_id, 2);

    // Xóa r1 và r2 trên Trang 1 để tạo 2500B rác; bản ghi r5 (2100B) lọt vừa Trang 1 nhờ nén tự động!
    heap.delete(r1).unwrap();
    heap.delete(r2).unwrap();
    let r5 = heap.insert(&[0x55u8; 2100]).unwrap();
    assert_eq!(r5, r1); // Tái sử dụng khe bia mộ (1:0)
    assert_eq!(heap.page_count(), 2); // Không mở thừa Trang 3!

    assert_eq!(heap.get(r2), None); // Khe (1:1) vẫn là bia mộ
    assert_eq!(heap.get(r3), Some(&[0x33u8; 1300][..]));
    assert_eq!(heap.get(r4), Some(&[0x44u8; 1500][..]));
    assert_eq!(heap.get(r5), Some(&[0x55u8; 2100][..]));
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Andy Pavlo — *CMU 15-445/645: Database Systems* (Carnegie Mellon University): Slotted-Page, Buffer Pool, B+ Tree, WAL & MVCC.
2. Martin Kleppmann — *Designing Data-Intensive Applications (DDIA)* (O'Reilly, 2017): Ch. 3 (Storage & Retrieval) & Ch. 7 (Transactions & MVCC).
3. Patrick O'Neil et al. — *The Log-Structured Merge-Tree (LSM-Tree)* (Acta Informatica, 1996) & Justin Sheehy, David Smith — *Bitcask: A Log-Structured Hash Table* (Basho, 2010).
