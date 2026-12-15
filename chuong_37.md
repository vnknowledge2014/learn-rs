# Chương 37: Bản đồ bộ nhớ & Không gian địa chỉ ảo (Virtual Address Space & Memory Layout)

## Giới thiệu & Mục tiêu học tập

Trong kỹ nghệ phần mềm hệ thống và kiểm thử xâm nhập thực chiến, phần lớn những sự cố nghiêm trọng nhất không bắt nguồn từ lỗi nghiệp vụ phức tạp, mà xuất phát từ **một sự hiểu lầm về nơi dữ liệu thực sự cư trú trong bộ nhớ ảo và quyền hạn phần cứng áp đặt lên vùng nhớ đó**. Khi một dịch vụ mạng đột ngột đổ sập với tín hiệu `SIGSEGV`, khi một chuỗi nhập liệu dài làm lệch hướng điều khiển của CPU, hay khi hai luồng chạy song song âm thầm ghi đè lên vùng nhớ toàn cục của nhau, nguyên nhân gốc rễ luôn nằm trên **bản đồ bộ nhớ của tiến trình (*Process Memory Layout*)**. Sự kiện sâu Morris năm 1988 — sự cố an ninh mạng quy mô lớn đầu tiên làm tê liệt hàng nghìn máy chủ Unix qua lỗi tràn bộ đệm trong dịch vụ `fingerd` — đã chứng minh một bài học kinh điển: chỉ cần ghi vượt biên vài chục byte trên ngăn xếp (*Stack*) vào thời kỳ bộ nhớ chưa bật tường ngăn thực thi, kẻ tấn công có thể biến dữ liệu người dùng thành mã lệnh thực thi trực tiếp dưới quyền của tiến trình nạn nhân.

Sự khác biệt giữa các họ ngôn ngữ lập trình thể hiện rõ rệt nhất ngay tại tầng tiếp xúc với bộ nhớ ảo này. Trong **C và C++**, lập trình viên thao tác trực tiếp trên con trỏ địa chỉ ảo thô: một chuỗi hằng có kiểu `char*` nếu bị ghi đè sẽ sập ngay tại phần cứng vì chạm phân vùng chỉ đọc `.rodata`, trong khi các mảng cục bộ đặt sát địa chỉ trả về trên Stack lại không hề có hàng rào kiểm tra biên mặc định. Các ngôn ngữ có máy ảo và bộ thu gom rác (*Garbage Collector — GC*) như **Python, JavaScript hay Go** che giấu hoàn toàn địa chỉ phân vùng khỏi mắt lập trình viên bằng cách đưa đa số đối tượng động lên Heap do runtime quản lý, chấp nhận chi phí bộ nhớ phụ trội và độ trễ dừng thu gom rác, dù bên dưới nhân hệ điều hành vẫn phải dựng từng trang nhớ, trang bảo vệ (*Guard Page*) và bảng trang phần cứng y hệt. Ngược lại, **Rust 2024** trao cho bạn tốc độ và khả năng kiểm soát phân vùng ngang tầm C/C++ — đặt hằng số tĩnh vào `.rodata`, biến nguyên tử vào `.data`/`.bss`, giá trị cố định kích thước lên `Stack`, dữ liệu co giãn lên `Heap` — đồng thời triệt tiêu ngay lúc biên dịch các hành vi ghi đè vùng chỉ đọc, đọc vùng chưa khởi tạo hay giữ con trỏ lơ lửng, mà vẫn cho phép đo đạc tọa độ bộ nhớ an toàn qua Strict Provenance (`.addr()`).

Tiếp nối nền tảng Stack và Heap ở [Chương 05](./chuong_05.md) cùng mô hình vòng đời và chuỗi tĩnh `&'static str` ở [Chương 08](./chuong_08.md), chương mở đầu của **Chủ đề 7: An toàn thông tin & Tư duy OSCP** thiết lập cho bạn tấm bản đồ tác chiến nền tảng trước khi mổ xẻ các lỗ hổng tràn bộ đệm và *Use-After-Free* tại [Chương 38](./chuong_38.md), ranh giới `unsafe`/FFI tại [Chương 39](./chuong_39.md), cấu trúc tệp nhị phân ELF/PE tại [Chương 41](./chuong_41.md), và các lớp phòng thủ ASLR/DEP/Canary tại [Chương 42](./chuong_42.md). Bạn cũng có thể đối chiếu cơ chế phân trang của hệ điều hành ở [Chương 64](./chuong_64.md) và tra cứu hệ thuật ngữ Việt–Anh chuẩn hóa tại [GLOSSARY.md](./GLOSSARY.md).

Mục tiêu học tập của chương này:
- Phân biệt hai nửa không gian địa chỉ chuẩn tắc 48-bit và vùng lỗ hổng phi chuẩn tắc.
- Giải phẫu bảy phân vùng tiến trình cùng chính sách bảo vệ trang `W^X` của phần cứng.
- Theo dõi phép dịch địa chỉ ảo qua bốn cấp bảng trang và cơ chế lỗi trang.
- Phân tích khung ngăn xếp với ba thanh ghi `RIP`, `RSP`, `RBP` và trang bảo vệ.
- Đo đạc căn lề byte, phần đệm `struct` và kiểm toán ASLR bằng Rust 2024.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Nếu tiếp cận ngay bằng sơ đồ bit và thanh ghi phần cứng, nhiều người dễ bị choáng ngợp bởi những con số thập lục phân dài 16 chữ số. Thực chất, toàn bộ kiến trúc **Không gian địa chỉ ảo (*Virtual Address Space*)** vận hành theo cùng nguyên lý với một **tòa nhà chính phủ đa tầng sử dụng hệ thống thẻ từ phân quyền và lễ tân dẫn đường MMU**:

```text
┌──────────────────────────────────────────────────────────────────────────────────┐
│        HÌNH TƯỢNG ĐỜI SỐNG: TÒA NHÀ ĐỊA CHỈ ẢO & LỄ TÂN PHẦN CỨNG MMU            │
├──────────────────────────────────────────────────────────────────────────────────┤
│                                                                                  │
│ [1. BẢN ĐỒ TÒA NHÀ RIÊNG CHO MỖI TIẾN TRÌNH]                                     │
│ ┌──────────────────────────────────────────────────────────────────────┐         │
│ │ Tầng Thượng (Ring 0): Phòng Chỉ huy Nhân Hệ Điều Hành (Kernel Space) │ ◄─ Cấm  │
│ ├══════════════════════════════════════════════════════════════════════┤         │
│ │ Hố Không Khí (Non-Canonical Hole): Khoảng trống không tồn tại        │ ◄─ Lỗi  │
│ ├══════════════════════════════════════════════════════════════════════┤         │
│ │ Tầng Cao (RW-):  Ngăn xếp Stack — Chồng khay tự dọn (Đi xuống ▼)     │         │
│ │ Tầng Đệm (---):  Sàn Kính Bảo Vệ (Guard Page) — Chạm là báo động!    │         │
│ │                  ... Khoảng trống ASLR giãn cách ...                 │         │
│ │ Tầng Thư viện:   Kho liên kết động mmap (.so / .dylib / .dll)        │         │
│ │ Tầng Giữa (RW-): Kho Thuê Ngoài Heap — Cấp tủ có thẻ giữ đồ (▲)      │         │
│ │ Tầng Sảnh (RW-): Bảng ghi chép toàn cục .data & .bss (được sửa)      │         │
│ │ Tầng Két (R--):  Bia đá bất biến .rodata (cấm tuyệt đối sửa chữ)     │         │
│ │ Tầng Nền (R-X):  Dây chuyền máy lệnh .text (chỉ đọc & thực thi)      │         │
│ └──────────────────────────────────────────────────────────────────────┘         │
│                                                                                  │
│ [2. ANH LỄ TÂN MMU & SỔ MẬT BẢNG TRANG 4 CẤP]                                    │
│ Chương trình A gọi "Phòng 0x5555_5554_0000" ──► MMU tra sổ dẫn sang Tủ RAM #100  │
│ Chương trình B gọi "Phòng 0x5555_5554_0000" ──► MMU tra sổ dẫn sang Tủ RAM #742  │
│   => Cùng một số phòng ảo, hai chương trình không bao giờ đụng mặt nhau!         │
└──────────────────────────────────────────────────────────────────────────────────┘
```

- **Tấm bản đồ ảo riêng biệt và Anh lễ tân phần cứng MMU**: Khi hệ điều hành khởi chạy đồng thời hai tiến trình `app_a` và `app_b`, mỗi tiến trình đều được trao một cuốn sơ đồ tòa nhà giống hệt nhau về mặt dải số phòng, từ tầng đáy đến tầng cao. Nếu bạn in địa chỉ một biến trong hai tiến trình chạy độc lập (hoặc tắt ngẫu nhiên hóa địa chỉ để so sánh), chúng hoàn toàn có thể mang cùng một con số địa chỉ ảo như `0x0000_5555_5554_0000`. Tuy nhiên, hai tiến trình không bao giờ nhìn thấy hay ghi đè dữ liệu của nhau bởi giữa mã lệnh CPU và thanh RAM vật lý luôn có **anh lễ tân phần cứng MMU (*Memory Management Unit*)**. Mỗi khi CPU yêu cầu đọc một địa chỉ ảo, MMU đối chiếu cuốn sổ mật riêng của tiến trình đang giữ CPU (gọi là **Bảng trang — *Page Table***) để ánh xạ số phòng ảo đó sang một ô tủ vật lý bất kỳ nằm rải rác trên thanh RAM. Khi một tiến trình gặp lỗi và sập, chỉ bản đồ phòng ảo của riêng nó bị thu hồi; toàn bộ các tiến trình khác và nhân hệ điều hành vẫn an toàn tuyệt đối.
- **Thẻ từ phân quyền ba bit (`R / W / X`) ở từng tầng**: Không chỉ dẫn đường, MMU còn kiểm tra chiếc thẻ quyền hạn gắn trên cửa mỗi tầng nhà. Tầng nền `.text` giống khu xưởng đúc chỉ cho phép xem quy trình (`Read`) và vận hành máy (`Execute`), nghiêm cấm mang bút vào viết sửa bản thiết kế (`No Write`). Tầng bia đá `.rodata` chỉ cho đọc (`Read`), không cho sửa và cũng không cho bấm nút khởi chạy (`No Execute`). Tầng kho `Heap` và chồng khay `Stack` cho phép đọc và ghi thoải mái (`RW-`), nhưng bị tước quyền thực thi (`No Execute`). Nếu một kẻ lạ mặt lén nhét tờ giấy hướng dẫn tự chế vào kho chứa đồ `Heap` rồi đánh lừa công nhân đến đó đọc lệnh chạy, khóa thẻ từ `NX` lập tức khóa chặt cửa và báo động cho bảo vệ hệ điều hành.
- **Sàn kính bảo vệ (*Guard Page*) và Hố không khí (*Non-Canonical Hole*)**: Ngay dưới chân cầu thang đi xuống của tầng `Stack`, kiến trúc sư cố tình chừa một tầng trống lát kính không gắn thẻ ra vào (`---`, không đọc, không ghi, không chạy). Bất kỳ ai bước hụt qua ranh giới ngăn xếp đều dẫm vỡ lớp kính này ngay lập tức, giúp hệ điều hành bắt quả tang lỗi tràn ngăn xếp trước khi nó kịp lấn sang các tầng lưu trữ khác. Tương tự, ngăn cách giữa khu dân sự (*User Space*) và khu chỉ huy quân sự (*Kernel Space*) là một dải địa chỉ giả tưởng không được nối sàn: mọi thao tác bước vào khoảng không này bị CPU từ chối ngay từ ngoài cửa mà không cần mở sổ bảng trang.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Không gian Địa chỉ Ảo 64-bit, Địa chỉ Chuẩn tắc (*Canonical Address*) & Lỗ hổng Phi chuẩn tắc

Một hiểu lầm cực kỳ phổ biến khi nhìn vào thanh ghi con trỏ 64-bit của Rust (`usize` / `*const u8`) là cho rằng phần cứng CPU hiện đại thực sự gắn dây dẫn và bảng tra cho đủ $2^{64}$ byte (tức 16 Exabytes) bộ nhớ ảo. Trên thực tế, phần lớn vi xử lý x86-64 thương mại (theo kiến trúc chuẩn bốn cấp phân trang) và cấu hình mặc định trên Linux/Windows/macOS chỉ giải mã **48 bit thấp** của địa chỉ ảo (từ bit `0` đến bit `47`), cung cấp không gian địa chỉ thực dụng $2^{48} = 256\text{ TiB}$. (Các thế hệ CPU máy chủ mới có thêm chế độ phân trang 5 cấp LA57 mở rộng lên 57 bit, nhưng nguyên tắc đối xứng vẫn giữ nguyên y hệt.)

Câu hỏi kỹ thuật cốt lõi đặt ra là: **16 bit cao còn lại (từ bit `48` đến bit `63`) dùng để làm gì nếu không đánh địa chỉ bảng trang?** Phần cứng quy định một luật sắt gọi là **Dạng Chuẩn tắc (*Canonical Address Form*)**: tất cả các bit từ `48` đến `63` bắt buộc phải **sao chép y hệt giá trị của bit `47`** (phép mở rộng dấu — *sign extension*). Quy tắc phần cứng tưởng chừng đơn giản này cắt không gian 64-bit thành ba vùng rạch ròi:

```text
BẢN ĐỒ KHÔNG GIAN ĐỊA CHỈ ẢO 64-BIT (48-BIT CANONICAL ADDRESSING)

  0xFFFF_FFFF_FFFF_FFFF ┌─────────────────────────────────────────────────────┐
                        │  NỬA TRÊN: KHÔNG GIAN NHÂN (KERNEL SPACE — 128 TiB) │
                        │  Bit 47 = 1  =>  Các bit 48..63 bắt buộc đều là 1   │
                        │  Chỉ mã nguồn Ring 0 (Kernel) mới được phép chạm    │
  0xFFFF_8000_0000_0000 ├─────────────────────────────────────────────────────┤
                        │                                                     │
                        │  HỐ PHI CHUẨN TẮC (NON-CANONICAL HOLE)              │
                        │  Bit 47 không khớp với toàn bộ các bit 48..63       │
                        │  CPU từ chối ngay ở tầng giải mã bằng ngoại lệ #GP  │
                        │  (General Protection Fault), không cần tra PageTable│
                        │                                                     │
  0x0000_7FFF_FFFF_FFFF ├─────────────────────────────────────────────────────┤
                        │  NỬA DƯỚI: KHÔNG GIAN NGƯỜI DÙNG (USER SPACE)       │
                        │  128 TiB — Bit 47 = 0 => Các bit 48..63 đều là 0    │
                        │  Mọi phân vùng tiến trình (.text, Heap, Stack...)   │
  0x0000_0000_0000_0000 └─────────────────────────────────────────────────────┘
```

Tại sao các nhà thiết kế CPU không để mặc định bỏ qua 16 bit cao hoặc ép chúng luôn bằng 0, mà lại chọn quy tắc mở rộng dấu từ bit 47? Câu trả lời nằm ở hai lợi ích kiến trúc và bảo mật sâu sắc:
1. **Chia đôi ranh giới User/Kernel chỉ bằng một dấu bit**: Nửa dưới (`0x0000_0000_0000_0000..=0x0000_7FFF_FFFF_FFFF`) tương ứng chính xác với các số nguyên có dấu 64-bit không âm (`i64 >= 0`), toàn bộ dành riêng cho tiến trình người dùng (*Ring 3*). Nửa trên (`0xFFFF_8000_0000_0000..=0xFFFF_FFFF_FFFF_FFFF`) tương ứng với các số âm (`i64 < 0`), dành riêng cho nhân hệ điều hành (*Ring 0*). Nhờ vậy, phần lớn bảng trang cấp cao của nhân được chia sẻ chung trên nửa trên không gian ảo mà không cần đổi bảng trang hoàn toàn khi người dùng thực hiện lời gọi hệ thống (*syscall*). (Sau lỗ hổng kênh kề Meltdown năm 2018, các hệ điều hành bật cơ chế **KPTI — *Kernel Page Table Isolation*** tách riêng bản sao bảng trang giữa Ring 3 và Ring 0 nhằm ngăn người dùng đọc lén bộ nhớ nhân qua suy đoán thực thi.)
2. **Ngăn phần mềm lợi dụng 16 bit cao làm kho lưu thẻ ẩn (*Pointer Tagging*) tùy tiện**: Nếu CPU bỏ mặc 16 bit cao không kiểm tra, lập trình viên sẽ nhét dữ liệu cờ vào đó; rồi đến khi thế hệ phần cứng tương lai mở rộng lên 57-bit hay 64-bit thật, toàn bộ phần mềm cũ lập tức sụp đổ khi bit 48 trở thành bit địa chỉ thật. Buộc bit `48..63` tuân theo bit 47 đảm bảo tương thích xuôi về sau, đồng thời biến mọi giá trị lọt vào dải `0x0000_8000_0000_0000..=0xFFFF_7FFF_FFFF_FFFF` thành **địa chỉ phi chuẩn tắc (*non-canonical address*)** gây lỗi phần cứng `#GP` (*General Protection Fault*) ngay tức thì. Trên thực tế, không ít lỗ hổng bảo mật cấp nhân nghiêm trọng trong lịch sử (như các lỗi xoay quanh lệnh `SYSRET` trên Intel x86-64) xảy ra khi hệ điều hành quên kiểm tra địa chỉ trả về từ tiến trình người dùng có phải chuẩn tắc hay không trước khi chuyển quyền về Ring 3.

Trong Rust, các kiểu con trỏ tham chiếu thông thường (`&T`, `Box<T>`) luôn do trình biên dịch và bộ cấp phát bảo đảm nằm trong vùng hợp lệ của không gian người dùng. Tuy nhiên, khi tự xây dựng trình mô phỏng phần cứng, bộ phân tích tệp nhị phân ELF (Chương 41) hay công cụ chẩn đoán hạt nhân, bạn bắt buộc phải kiểm chứng tính chuẩn tắc ngay ở ranh giới đầu vào bằng một kiểu bọc (*Newtype*) như `VirtualAddress::new(raw)` trong crate `ch37`.

---

### 2. Bảy Phân vùng Tiến trình (`.text`, `.rodata`, `.data`, `.bss`, `Heap`, `mmap`, `Stack` + `Guard Page`)

Khi một tệp nhị phân được biên dịch bởi `rustc` (định dạng ELF trên Linux, Mach-O trên macOS, PE trên Windows) và được trình nạp (*loader*) của hệ điều hành đưa vào bộ nhớ để chạy, không gian người dùng 128 TiB không phải là một bãi đất trống phẳng lì. Nó được tổ chức thành các phân đoạn (*segments*) với vòng đời, cách khởi tạo và quyền hạn hoàn toàn khác nhau:

```text
BỐ CỤC KHÔNG GIAN ĐỊA CHỈ NGƯỜI DÙNG TIÊU CHUẨN (TỪ ĐỊA CHỈ THẤP LÊN CAO)

  Địa chỉ thấp
  ┌──────────────────────────────────────────────────────────┐
  │ 0x0000_0000_0000_0000  Trang NULL (Không ánh xạ — "---") │ ◄─ Bẫy giải tham chiếu NULL
  ├──────────────────────────────────────────────────────────┤
  │ .text    (R-X)  Mã máy nhị phân thực thi                 │
  │ .rodata  (R--)  Chuỗi hằng &'static str, vtable, jump tbl│
  │ .data    (RW-)  Biến tĩnh khả biến khởi tạo khác 0       │
  │ .bss     (RW-)  Biến tĩnh khả biến khởi tạo = 0 (Demand0)│
  ├──────────────────────────────────────────────────────────┤
  │          ... Khoảng ngẫu nhiên hóa ASLR ...              │
  ├──────────────────────────────────────────────────────────┤
  │ Heap     (RW-)  Cấp phát động: brk + arena trình cấp phát│  ▲ Mở rộng LÊN trên (xu hướng)
  │                                                          │
  │          ... Vùng chưa ánh xạ (Unmapped Hole) ...        │
  │                                                          │
  │ mmap     (R-X / RW-) Thư viện động (.so/.dylib) & tệp    │
  │                                                          │
  │          ... Vùng chưa ánh xạ ...                        │
  │                                                          │
  │ Guard    (---)  Trang bảo vệ vô quyền (1+ trang 4 KiB)   │ ◄─ Dẫm vào = Stack Overflow!
  │ Stack    (RW-)  Khung gọi hàm, biến cục bộ, Saved RIP    │  ▼ Mở rộng XUỐNG dưới
  └──────────────────────────────────────────────────────────┘
  0x0000_7FFF_FFFF_FFFF  Đỉnh không gian người dùng
```

Hãy bóc tách cơ chế phần cứng và ý nghĩa bảo mật của từng phân vùng một cách chính xác:

1. **Trang NULL (`0x0000_0000_0000_0000`)**:
   Trang đầu tiên (thường vài trang đầu từ địa chỉ `0`) cố tình bị hệ điều hành **không ánh xạ** hoặc tước sạch quyền `---`. Mục đích là để bất kỳ con trỏ rỗng `0x0` nào trong mã C/C++ (hoặc mã `unsafe` sai sót) khi bị giải tham chiếu đều kích hoạt lỗi trang phần cứng ngay lập tức thay vì âm thầm đọc nhầm dữ liệu. Đây cũng là nền tảng để kiểu `Option<&T>` của Rust tận dụng `0x0` làm khe trống (*Null Pointer Optimization*) mà bạn đã thấy ở [Chương 10](./chuong_10.md).

2. **Phân đoạn Mã lệnh (`.text segment` — Quyền `R-X`)**:
   Chứa toàn bộ mã máy nhị phân mà CPU nạp qua thanh ghi `RIP` để thực thi. Trong Rust, hàm `sample_text_target` sau khi biên dịch chính là một chuỗi byte lệnh nằm trong `.text`. Phân đoạn này mang quyền **Đọc và Thực thi (`R-X`)**, tuyệt đối **không có quyền Ghi (`No-Write`)**. Ràng buộc này là nửa đầu của nguyên lý phòng thủ **$W \oplus X$ (*Write XOR Execute*)**: ngăn mã độc ghi đè trực tiếp lên các chỉ thị đang chạy. Khi chương trình dùng **PIE (*Position Independent Executable*)** — mặc định ở các bản phân phối Linux và macOS hiện đại — địa chỉ nền của `.text` cũng được trượt ngẫu nhiên mỗi lần khởi động thay vì đóng đinh ở một địa chỉ cố định như `0x400000`.

3. **Phân đoạn Dữ liệu Chỉ đọc (`.rodata segment` — Quyền `R--`)**:
   Đây là điểm nhiều người mới học Rust hay nhầm lẫn với `.data`! Mọi chuỗi hằng nguyên bản (`"Xin chào"`, `static READ_ONLY_BANNER: &str = "..."`), hằng số tĩnh bất biến không chứa khả biến nội tại (`static LIMIT: u64 = 100;`), bảng định tuyến hàm ảo (`vtable` của `dyn Trait`) và bảng nhảy `match` lớn đều được trình biên dịch xếp vào **`.rodata`** với quyền **chỉ Đọc (`R--`)**. Cố gắng sửa nội dung `.rodata` bằng con trỏ thô trong C hoặc `unsafe` Rust sẽ bị MMU bắn hạ ngay bằng `SIGSEGV`. Ở mức ngôn ngữ, Rust thậm chí chặn việc gán lại `static` bất biến ngay từ lúc biên dịch bằng lỗi `E0594`.

4. **Phân đoạn Dữ liệu Khởi tạo (`.data segment` — Quyền `RW-`)**:
   Chỉ những biến toàn cục **vừa có khả năng thay đổi lúc chạy**, vừa có **giá trị khởi tạo khác `0`** mới chiếm chỗ trong `.data`. Trong Rust an toàn (`#![forbid(unsafe_code)]`), bạn không dùng `static mut` (vì vi phạm an toàn đa luồng, kích hoạt `E0133`), mà sử dụng kiểu nguyên tử hoặc khóa đồng bộ có khả biến nội tại (*Interior Mutability*) như `static GLOBAL_DATA_VAR: AtomicI32 = AtomicI32::new(2026);` hay `Mutex<T>` / `OnceLock<T>`. Giá trị `2026` được ghi thẳng vào tệp nhị phân trên đĩa và nạp lên RAM với quyền `RW-` (Đọc + Ghi, **không Thực thi**).

5. **Phân đoạn Biến tĩnh Khởi tạo Bằng Không (`.bss segment` — Quyền `RW-`)**:
   Tên gọi cổ điển từ hợp ngữ IBM 704 (*Block Started by Symbol*) nhưng giữ vai trò cực kỳ thiết thực trong hệ điều hành hiện đại. Giả sử bạn khai báo một bộ đệm tĩnh toàn cục `static RING_BUF: [AtomicU64; 1_000_000]` khởi tạo toàn số `0`. Nếu trình biên dịch cất cả 8 MB toàn byte `0` đó vào tệp thực thi trên ổ cứng (như `.data`), tệp nhị phân sẽ phình to vô ích và đọc từ đĩa cực chậm. Thay vào đó, tệp nhị phân ELF chỉ ghi một dòng siêu dữ liệu nhỏ gọn: *"vùng `.bss` dài 8 MB"* (biểu diễn qua `p_memsz > p_filesz` trong Program Header). Khi tiến trình chạy và chạm vào một trang thuộc `.bss`, nhân hệ điều hành cấp phát trang vật lý **và điền đầy byte `0` trước khi trao cho tiến trình (*Demand-Zero Paging*)**.
   > **Góc độ bảo mật của việc điền `0` (Zero-Fill Confidentiality)**: Tại sao nhân hệ điều hành bắt buộc phải xóa trắng toàn bộ byte thành `0` thay vì giữ nguyên nội dung cũ trên thanh RAM vật lý vừa thu hồi từ một tiến trình khác? Bởi thanh RAM vật lý đó vài mili giây trước có thể vừa chứa khóa riêng tư TLS, mật khẩu người dùng hoặc dữ liệu nhạy cảm của tiến trình ngân hàng vừa kết thúc! Nếu `.bss` hoặc trang ẩn danh `mmap` không được nhân xóa sạch về `0`, bất kỳ tiến trình độc hại nào xin cấp phát mảng lớn đều có thể đọc trộm mảnh dữ liệu còn sót lại trên thanh RAM vật lý của người khác.

6. **Vùng nhớ Động (`Heap segment` — Quyền `RW-`) & Vùng Ánh xạ (`mmap`)**:
   Khi dùng `Box::new`, `Vec::with_capacity`, hay `String::from`, dữ liệu động được cấp phát trên Heap. Trong sách giáo khoa cổ điển, Heap nằm ngay trên `.bss` và tăng dần địa chỉ lên cao thông qua lời gọi hệ thống `brk` / `sbrk`. Tuy nhiên, trong các trình cấp phát hiện đại (`glibc ptmalloc2`, `jemalloc`, `mimalloc`, hoặc trình cấp phát phân vùng của macOS), thực tế tinh tế hơn nhiều:
   - Các khối cấp phát nhỏ thường đi vào các **vùng con theo lớp kích thước (*size-class bins / arenas*)** riêng cho từng luồng để tránh tranh chấp khóa đa luồng và tái sử dụng ô nhớ vừa được giải phóng (*free list*).
   - Các khối lớn (ví dụ đệm `Vec` hàng chục KB hoặc vài trăm KB trở lên) thường được trình cấp phát xin thẳng qua **`mmap` (*anonymous memory mapping*)** nằm hẳn ở vùng ánh xạ giữa Heap và Stack!
   - Vì thế, nếu bạn chạy thử hai biến `Box::new(1000u64)` cạnh nhau, chúng thường nằm sát gần nhau và có xu hướng tăng dần trong cùng một vùng arena, nhưng một `Vec::<u8>::with_capacity(4096)` có thể nhảy vọt sang một dải địa chỉ hoàn toàn khác! Luôn ghi nhớ bất biến này: **hướng mở rộng tổng thể của Heap truyền thống là đi lên, nhưng địa chỉ cụ thể từng khối cấp phát không bao giờ là cam kết tuần tự**. Trong khi đó, vùng `mmap` ở phía trên còn chứa toàn bộ mã máy của các thư viện liên kết động (`.so`, `.dylib`, `.dll`) và các tệp được ánh xạ trực tiếp vào không gian ảo.

7. **Ngăn xếp Cuộc gọi (`Stack segment` — Quyền `RW-`) & Trang Bảo vệ (`Guard Page` — `---`)**:
   Vùng Stack bắt đầu gần đỉnh không gian người dùng và **phát triển đi xuống từ địa chỉ cao về địa chỉ thấp** mỗi khi một hàm mới được gọi. Mỗi luồng (*thread*) đều được cấp một vùng Stack riêng biệt (thường 2–8 MiB trên Linux/macOS cho luồng chính, 2 MiB mặc định cho luồng sinh bởi `std::thread::spawn` của Rust). Ngay sát bên dưới giới hạn đáy của Stack, hệ điều hành đặt ít nhất một **Trang bảo vệ (*Guard Page*)** không có bất kỳ quyền nào (`---`). Khi hàm đệ quy vô tận đẩy thanh ghi `RSP` tụt vượt quá giới hạn đáy và chạm vào trang này, MMU ném ngay lỗi trang vào nhân; thư viện chuẩn Rust bắt tín hiệu đó trên một ngăn xếp dự phòng riêng (`sigaltstack`) để in ra thông điệp kiểm soát `thread '...' has overflowed its stack` thay vì âm thầm đè hỏng vùng `mmap` hoặc `Heap` phía dưới.

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Xét ba khai báo toàn cục sau trong một tệp mã nguồn Rust:
```rust,ignore
static BANNER: &str = "Rust Security";
static COUNTER_A: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static COUNTER_B: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
```
1. Ba biến này lần lượt được trình biên dịch xếp vào những phân đoạn nào của tệp thực thi? Tại sao `BANNER` không nằm chung với `COUNTER_B`?
2. Nếu hệ điều hành nạp tiến trình chứa `COUNTER_A` (giả sử mở rộng thành mảng 10 triệu phần tử toàn `0`) mà bỏ qua bước xóa trắng trang RAM vật lý khi ánh xạ phân đoạn của `COUNTER_A`, hậu quả bảo mật gì xảy ra?

- **Phân tích**:
  1. `BANNER` là chuỗi hằng bất biến không chứa khả biến nội tại nên cả con trỏ béo lẫn chuỗi byte `"Rust Security"` nằm ở **`.rodata` (`R--`)** (con trỏ `BANNER` nếu nằm trong vùng dữ liệu chỉ đọc cũng mang quyền `R--`). `COUNTER_A` có thể thay đổi nội tại lúc chạy (`AtomicU64`) và khởi tạo bằng `0` nên được đặt trong **`.bss` (`RW-`)**, không tốn byte lưu giá trị `0` trên đĩa. `COUNTER_B` có thể thay đổi và khởi tạo khác `0` (`1`) nên nằm trong **`.data` (`RW-`)**. `BANNER` bị tách sang `.rodata` để MMU tước quyền ghi ở mức phần cứng; nếu đặt chung vào `.data` (`RW-`), một lỗ hổng ghi tùy ý có thể sửa hỏng chuỗi hằng tĩnh của chương trình.
  2. Nếu nhân hệ điều hành không thực hiện xóa trắng về `0` (*demand-zero fill*) cho các trang vật lý cấp phát vào `.bss`, tiến trình mới sẽ đọc thấy dữ liệu rác còn lưu lại trên những trang RAM vật lý đó — vốn có thể thuộc về tiến trình khác đã thoát trước đó (chứa khóa bí mật, mật khẩu, phiên làm việc). Đây chính là lỗ hổng rò rỉ thông tin xuyên tiến trình (*Cross-Process Information Disclosure*).
</details>

---

### 3. Cơ chế Phần cứng MMU: Bảng trang 4 Cấp, TLB, Lỗi trang & Mô hình Quyền Hạn R/W/X

Làm thế nào anh lễ tân **MMU** có thể ánh xạ không gian ảo khổng lồ 256 TiB sang các khung vật lý (*Physical Frames*) 4 KiB mà không tự mình ngốn sạch toàn bộ bộ nhớ RAM của máy chủ?

Hãy thử tính toán phương án ngây thơ nhất: một **mảng bảng trang phẳng (*Flat Page Table*)**. Với kích thước trang $4\text{ KiB} = 2^{12}$ byte và không gian địa chỉ ảo 48-bit ($2^{48}$ byte), số lượng trang ảo trên mỗi tiến trình là $2^{48} / 2^{12} = 2^{36} \approx 68{,}7\text{ tỷ trang}$. Nếu mỗi mục bảng trang (*Page Table Entry — PTE*) chiếm `8` byte (64 bit lưu số khung vật lý + các bit cờ quyền hạn), chỉ một tiến trình trống rỗng thôi cũng tiêu tốn:
$$2^{36} \times 8\text{ byte} = 2^{39}\text{ byte} = 512\text{ GiB RAM}$$
Con số 512 GiB cho **mỗi tiến trình** rõ ràng là bất khả thi. Để giải quyết bài toán thưa thớt này (*sparse address space*), phần cứng x86-64 biến phép dịch địa chỉ thành một **cây tiền tố 4 cấp (*4-level Radix Tree*)** bằng cách chẻ 36 bit chỉ số trang thành **bốn lát cắt `9`-bit đều nhau** ($9 + 9 + 9 + 9 = 36\text{ bit}$), cộng `12` bit phần bù (*Page Offset*) giữ nguyên không đổi:

```text
CẤU TRÚC PHÂN RÃ ĐỊA CHỈ ẢO 48-BIT & BƯỚC ĐI BẢNG TRANG 4 CẤP (x86-64)

  63       48 47      39 38      30 29      21 20      12 11               0
 ┌──────────────────────────────────────────────────────────────────────────┐
 │ Sign Ext  │  PML4    │  PDPT    │   PD     │   PT     │   Page Offset    │
 │ (16 bit)  │ (9 bit)  │ (9 bit)  │ (9 bit)  │ (9 bit)  │    (12 bit)      │
 └─────┬─────┴────┬─────┴────┬─────┴────┬─────┴────┬─────┴────────┬─────────┘
       │          │          │          │          │              │
  Kiểm tra        ▼          ▼          ▼          ▼              │
  Canonical   ┌────────┐  ┌────────┐  ┌────────┐  ┌────────┐        │
   (Bit 47)   │ CR3 ──►│  │ PDPT   │  │  PD    │  │  PT    │        │
              │ [pml4] ├─►│ [pdpt] ├─►│ [pd]   ├─►│ [pt]   ├──► Frame Vật lý
              └────────┘  └────────┘  └────────┘  └────────┘        │
               (512 mục   (512 mục   (512 mục   (512 mục          ▼
                × 8B =     × 8B =     × 8B =     × 8B =   Physical Address =
                4 KiB)     4 KiB)     4 KiB)     4 KiB)   (Frame << 12) | Offset
```

Tại sao con số lại là `9` bit mỗi cấp chứ không phải `8` hay `10`? Bởi $2^9 = 512$ mục; mỗi mục dài `8` byte, nên **$512 \times 8\text{ byte} = 4096\text{ byte} = 4\text{ KiB}$ — khớp khít đúng bằng kích thước một trang bộ nhớ vật lý!** Một bảng chỉ mục ở bất kỳ cấp nào (`PML4` — *Page Map Level 4*, `PDPT` — *Page Directory Pointer Table*, `PD` — *Page Directory*, `PT` — *Page Table*) nằm gọn trong đúng một khung RAM 4 KiB duy nhất. Nhờ cấu trúc cây thưa này, nếu một tiến trình chỉ ánh xạ `37` trang rời rạc trải dài từ `.text` (`0x0000_5555...`) lên `mmap` (`0x0000_7F00...`), `Stack` (`0x0000_7FFF...`) và `Kernel` (`0xFFFF_8800...`), số bảng 4 KiB thực tế phải cấp phát trên cây chỉ khoảng **14 bảng ($\approx 56\text{ KiB}$)** thay vì `512 GiB`! (Trong phần mã nguồn crate `ch37`, bạn sẽ thấy hàm `allocated_table_count()` chứng minh con số `14` bảng cho `37` trang này trực tiếp ngay lúc chạy.)

Tuy nhiên, phép duyệt 4 cấp cây bảng trang cũng kéo theo một chi phí lớn: nếu mỗi câu lệnh đọc biến trên RAM buộc CPU phải đọc thêm `4` lần trên thanh RAM thật (tra `PML4` $\rightarrow$ `PDPT` $\rightarrow$ `PD` $\rightarrow$ `PT`) mới tìm được dữ liệu thật, tốc độ xử lý sẽ giảm đi `5` lần! Để khắc phục, phần cứng đặt ngay bên trong nhân CPU một bộ nhớ đệm siêu tốc gọi là **TLB (*Translation Lookaside Buffer*)** — lưu sẵn cặp `(Virtual Page Number -> Physical Frame + Flags)` vừa dùng gần đây để phục vụ phép dịch trong đúng `1` chu kỳ xung nhịp khi trúng đệm (*TLB Hit*). Chỉ khi trượt đệm (*TLB Miss*), phần cứng mới kích hoạt bộ duyệt bảng trang (*Hardware Page Walker*) đi qua 4 tầng cây. Đó cũng là lý do khi chuyển đổi ngữ cảnh sang tiến trình khác (nạp thanh ghi `CR3` mới) mà không có gắn thẻ **PCID (*Process-Context Identifier*)**, toàn bộ TLB bị xóa trắng (*TLB Flush*), tạo ra chi phí ẩn lớn cho các tiến trình nhảy qua lại liên tục hoặc phân mảnh trang nặng.

Ở mỗi nút lá `Page Table Entry` (tương ứng `PageFlags` trong crate `ch37`), phần cứng kiểm tra đồng thời **hai lớp quy tắc** trước khi cho phép lệnh đọc/ghi/thực thi chạm tới RAM vật lý:
- **Bit hiện diện & Đặc quyền (`Present`, `User/Supervisor`, `Guard`)**: Nếu `Present = 0`, CPU kích hoạt ngắt **Lỗi trang (*Page Fault — `#PF`*)**. Hệ điều hành kiểm tra nguyên nhân: nếu đó là vùng mới cấp phát lười (*Demand Paging*) hoặc trang chưa nạp từ tệp ánh xạ, nhân cấp khung vật lý rồi sửa bảng trang để chạy tiếp êm ru (*Minor Page Fault*); nếu đó là **Trang Bảo vệ (`Guard Page`)**, nhân phát hiện tràn ngăn xếp; nếu địa chỉ hoàn toàn vô chủ, nhân ném tín hiệu **`SIGSEGV`**. Còn nếu `User = 0` (trang thuộc vùng Nhân `Ring 0`) mà CPU đang chạy ở `Ring 3` (Người dùng), CPU từ chối ngay bằng lỗi đặc quyền (`PrivilegeViolation`).
- **Bộ ba quyền truy cập (`Read`, `Write`, `Execute` / `NX`)**: Nếu tiến trình cố ghi vào trang `.text` hoặc `.rodata` (`Write = 0`), phần cứng báo lỗi bảo vệ ghi (`WriteProtectionViolation`). Nếu tiến trình cố đặt thanh ghi `RIP` trỏ vào vùng `Heap` hoặc `Stack` có bit **NX (*No-Execute* / *XD*)** bật (`Execute = 0`), phần cứng chặn đứng bằng ngoại lệ vi phạm thực thi dữ liệu (`NxViolation` — công nghệ **DEP/NX**).

Hãy theo dõi bảng dấu vết trạng thái kiểu **Aquascope** dưới đây để quan sát chính xác đường đi của từng yêu cầu truy cập bộ nhớ qua bốn cấp MMU của crate `ch37`:

```text
Yêu cầu Truy cập Bộ nhớ (Ring, Access, Địa chỉ)   │ Chuẩn tắc? │ Cây 4 cấp │ Cờ trang      │ Kết quả MMU / Tín hiệu
──────────────────────────────────────────────────┼────────────┼───────────┼───────────────┼────────────────────────────────────
(Ring 3, Execute, .text   0x0000_5555_5554_0000)  │ Hợp lệ     │ Có mặt    │ P=1,U=1,R-X   │ OK -> Khung vật lý (0x100 << 12)
(Ring 3, Read,    .rodata 0x0000_5555_5554_4010)  │ Hợp lệ     │ Có mặt    │ P=1,U=1,R--   │ OK -> Khung vật lý + offset 0x010
(Ring 3, Write,   .rodata 0x0000_5555_5554_4010)  │ Hợp lệ     │ Có mặt    │ P=1,U=1,W=0   │ LỖI -> WriteProtectionViolation
(Ring 3, Execute, Stack   0x0000_7fff_ef98_7000)  │ Hợp lệ     │ Có mặt    │ P=1,U=1,X=0   │ LỖI -> NxViolation (chặn shellcode!)
(Ring 3, Write,   Guard   0x0000_7fff_ef98_6000)  │ Hợp lệ     │ Guard=1   │ P=0,---       │ LỖI -> GuardPageTriggered (tràn Stack)
(Ring 3, Read,    Kernel  0xffff_8800_0000_0000)  │ Hợp lệ     │ Có mặt    │ P=1,U=0,R-X   │ LỖI -> PrivilegeViolation (chặn Ring3)
(Ring 0, Execute, Kernel  0xffff_8800_0000_0000)  │ Hợp lệ     │ Có mặt    │ P=1,U=0,R-X   │ OK -> Thực thi hợp lệ dưới Ring 0
(Ring 3, Read,    Hole    0x0000_8000_0000_0000)  │ Phi chuẩn  │ (Bỏ qua)  │ (Không tra)   │ LỖI -> NonCanonicalAddress (#GP)
```

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Giả sử một tiến trình chạy ở chế độ người dùng (`Ring 3`) sử dụng cấu hình bảng trang 4 cấp chuẩn hóa trong `ch37`.
1. Tiến trình cố nhảy con trỏ lệnh `RIP` vào giữa một mảng đệm vừa cấp phát trên `Heap` (`0x0000_5555_56e2_c100`). MMU trả về lỗi gì và tại bước nào trong quá trình kiểm tra?
2. Nếu thay vào đó, tiến trình truyền con trỏ `0x0000_8000_0000_0040` vào lệnh đọc bộ nhớ, MMU có cần tra bảng `PML4` để phát hiện lỗi không? Vì sao?

- **Phân tích**:
  1. MMU duyệt đủ 4 cấp (`PML4 -> PDPT -> PD -> PT`), tìm thấy mục trang hợp lệ của phân vùng `heap` (`Present = 1`, `User = 1`, `Read = 1`, `Write = 1`, `Execute = 0`). Bởi yêu cầu là `MemoryAccess::Execute` nhưng bit thực thi `Execute` bằng `0` (cờ NX được kích hoạt), phần cứng từ chối ngay và phát sinh **`NxViolation`** (DEP/NX chặn đứng hành vi thực thi mã độc trên vùng dữ liệu Heap).
  2. **Không cần tra `PML4`!** Địa chỉ `0x0000_8000_0000_0040` có bit 47 bằng `1` nhưng toàn bộ các bit `48..63` lại bằng `0` — nó rơi ngay vào **Hố Phi chuẩn tắc (*Non-Canonical Hole*)**. Tầng giải mã địa chỉ của CPU kiểm tra điều kiện chuẩn tắc trước khi khởi động bước duyệt bảng trang 4 cấp, do đó lập tức ném **`NonCanonicalAddress` (`#GP`)** ngay tức thì.
</details>

---

### 4. Ba Thanh ghi Sinh tử (`RIP`, `RSP`, `RBP`), Khung Ngăn xếp & Bảo mật Căn chỉnh Byte (*Alignment & Padding*)

Nếu bản đồ 7 phân vùng và cây bảng trang là mặt bằng tổng thể của tòa nhà, thì **Ngăn xếp (*Stack*)** là nơi diễn ra nhịp thở liên tục từng nano-giây của mọi lời gọi hàm. Trên kiến trúc x86-64, sự phối hợp giữa lệnh gọi hàm và ba thanh ghi cốt lõi tạo thành **Khung ngăn xếp (*Stack Frame*)**:

- **Thanh ghi `RIP` (*Instruction Pointer* — tương đương `PC` trên ARM64/RISC-V)**: Giữ địa chỉ ảo nằm trong phân vùng `.text` của lệnh máy kế tiếp mà CPU chuẩn bị nạp và thực thi. Bình thường `RIP` tự tăng tuyến tính theo độ dài từng lệnh hoặc nhảy có điều kiện theo `if`/`loop`. Chỉ khi gặp lệnh `call` và `ret`, `RIP` mới thay đổi qua ngăn xếp.
- **Thanh ghi `RSP` (*Stack Pointer* — tương đương `SP` trên ARM64)**: Luôn trỏ tới địa chỉ **byte thấp nhất** đang sử dụng của đỉnh Stack hiện tại. Vì Stack phát triển đi xuống, khi thực hiện `push x` (đẩy một từ 8 byte lên ngăn xếp), CPU **trừ `RSP` đi `8`** rồi ghi `x` vào `[RSP]`; khi gọi `pop x`, CPU đọc `[RSP]` rồi **cộng `RSP` thêm `8`**.
- **Thanh ghi `RBP` (*Base Pointer / Frame Pointer* — tương đương `FP/X29` trên ARM64)**: Neo vào điểm gốc cố định của khung hàm hiện tại. Trong khi `RSP` có thể dịch chuyển lên xuống khi gọi hàm con hoặc cấp phát tạm thời, các biến cục bộ vẫn được tham chiếu ổn định theo độ lệch âm từ `RBP` (như `[RBP - 8]`, `[RBP - 16]`), còn trình gỡ lỗi (*debugger*) lần theo chuỗi con trỏ `Saved RBP` để dựng lại toàn bộ vết gọi hàm (*Backtrace*). (Lưu ý trong chế độ tối ưu hóa `--release`, trình biên dịch có thể bật cờ bỏ qua khung đáy *omit-frame-pointer* để dùng `RBP` làm thanh ghi đa dụng và tham chiếu biến trực tiếp theo `RSP` nhằm tăng hiệu năng, mặc dù nhiều hệ thống hiện đại lại giữ frame pointer để phục vụ phân tích hiệu năng *profiling* chính xác.)

Hãy theo dõi từng bước giải phẫu bên trong bộ nhớ khi hàm `caller()` thực thi lệnh `call verify_session` theo chuẩn **System V AMD64 ABI**:

```text
DIỄN BIẾN NGĂN XẾP KHI `caller()` GỌI `verify_session()` (ĐỊA CHỈ CAO -> THẤP)

  Địa chỉ cao (High Address — ví dụ 0x0000_7fff_ef98_b000)
  ┌─────────────────────────────────────────────────────────────────────┐
  │ Khung của caller() — RBP cũ trỏ tại đây                             │
  ├─────────────────────────────────────────────────────────────────────┤
  │ [RSP_cũ - 8]  ĐỊA CHỈ TRẢ VỀ (Saved RIP của caller)  ◄─ `call` đẩy  │
  ├─────────────────────────────────────────────────────────────────────┤
  │ [RSP_cũ - 16] Con trỏ khung cũ (Saved RBP)           ◄─ RBP MỚI!    │
  │               (`push rbp; mov rbp, rsp`)                            │
  ├─────────────────────────────────────────────────────────────────────┤
  │ [RBP - 16]    Biến cục bộ + phần đệm căn chỉnh 16-byte              │
  │               (`sub rsp, aligned_locals`)                           │
  ├─────────────────────────────────────────────────────────────────────┤
  │ Đỉnh Stack hiện tại — RSP MỚI (luôn chia hết cho 16!)               │
  └─────────────────────────────────────────────────────────────────────┘
  Địa chỉ thấp (Low Address — hướng tiến về Guard Page `---`)
```

Hai chi tiết kỹ thuật trong sơ đồ trên cực kỳ quan trọng đối với cả lập trình hệ thống lẫn bảo mật:
1. **Quy tắc căn chỉnh `16`-byte của `RSP` (*Stack Alignment Invariant*)**: Theo chuẩn System V AMD64 ABI (Linux, macOS) và tương tự trên ARM64 (nơi `SP` bắt buộc chia hết cho `16` tại mọi lần truy cập bộ nhớ), ngay trước khi lệnh `call` thực thi, `RSP` phải là bội số của `16`. Lệnh `call` đẩy `8` byte `Saved RIP`, làm `RSP` tạm thời lệch `8` byte; sau đó đoạn mở đầu hàm (*prologue*) đẩy tiếp `8` byte `Saved RBP` (hoặc trừ thêm `8`), đưa `RSP` quay trở về **bội số của `16`**! Tại sao ABI bắt buộc nghiêm ngặt như vậy? Bởi các thanh ghi vector **SSE/AVX (`XMM` 128-bit)** trong CPU cần nạp/ghi khối 16 byte căn chỉnh chuẩn để không bị lỗi phần cứng (*General Protection Fault* với lệnh `movaps`). Nếu một chuỗi khai thác *ROP (Return-Oriented Programming)* nhảy lệch qua phần mở đầu làm `RSP` không chia hết cho `16` rồi vô tình gọi tới hàm `printf` hay hàm SIMD, tiến trình sẽ nổ sập ngay dù chưa kịp hoàn tất payload!
2. **Tại sao `Saved RIP` là mục tiêu sinh tử và tại sao kích thước Stack Frame phải biết trước lúc biên dịch**: Mỗi khung hàm nằm liền mạch ngay kế bên khung hàm gọi nó. Do đó, trình biên dịch `rustc` phải biết chính xác kích thước (tính theo byte) của mọi biến cục bộ ngay lúc biên dịch để sinh ra đúng một lệnh `sub rsp, N`. Đây chính là lý do sâu xa giải thích mã lỗi **`E0072: recursive type has infinite size`**: nếu bạn định nghĩa `struct Node { val: u64, next: Node }`, kích thước một khung Stack chứa `Node` sẽ là vô hạn ($8 + \infty = \infty$), không một bộ tạo mã nào có thể phát lệnh `sub rsp, N` hữu hạn được! Bạn buộc phải ngắt vòng lặp đệ quy bằng con trỏ có kích thước cố định `8` byte như `Box<Node>` (chỉ giữ con trỏ trên Stack, còn nút con nằm trên Heap).

Cũng chính khái niệm **Căn chỉnh Byte (*Memory Alignment*)** và **Phần đệm (*Padding*)** quyết định trực tiếp kích thước thật của dữ liệu trên cả Stack lẫn Heap. Phần cứng CPU không đọc bộ nhớ theo từng byte lẻ tẻ mà đọc theo từng **từ máy (*word*, 4 hoặc 8 byte)** và từng **dòng đệm (*cache line*, thường 64 byte)** bắt đầu tại các địa chỉ là bội số của kích thước từ đó. Một giá trị `u64` (`8` byte) yêu cầu căn chỉnh `8` byte (`align_of::<u64>() == 8`) — nghĩa là địa chỉ của nó phải chia hết cho `8`. Nếu `u64` nằm vắt ngang ranh giới hai dòng cache, CPU phải tốn hai chu kỳ đọc bộ nhớ rồi ghép bit lại, thậm chí trên một số kiến trúc nhúng ARM/RISC-V nghiêm ngặt sẽ ném ngoại lệ phần cứng ngay lập tức.

Từ quy tắc căn chỉnh đó sinh ra hai bất biến cho mọi cấu trúc dữ liệu (`struct`):
1. Độ căn chỉnh của một `struct` bằng **độ căn chỉnh lớn nhất (*max alignment*)** trong các trường của nó.
2. Tổng kích thước `size_of::<T>()` luôn được **làm tròn lên bội số gần nhất của `align_of::<T>()`** (thêm *trailing padding* ở cuối), bảo đảm rằng khi bạn xếp liên tiếp các phần tử trong mảng `[T; N]` hoặc `Vec<T>`, mọi phần tử thứ `1, 2, 3...` phía sau phần tử `0` đều tự động rơi vào đúng địa chỉ căn chỉnh hợp lệ!

Hãy quan sát cách bố trí byte của cùng 3 trường (`tag: u8` = 1B, `ptr_val: u64` = 8B, `flags: u16` = 2B — tổng dữ liệu hữu ích chỉ có `11` byte!) trong hai chiến lược bố cục `#[repr(C)]` và `#[repr(Rust)]` của crate `ch37`:

```text
SO SÁNH BỐ CỤC BỘ NHỚ STRUCT (11 BYTE DỮ LIỆU THẬT, ALIGN = 8 BYTE)

1. UnpaddedC (#[repr(C)] — giữ nguyên thứ tự khai báo: u8 -> u64 -> u16):
   Offset:  0   1..7 (7B PAD!)   8..15         16..17   18..23 (6B PAD!)
          ┌────┬────────────────┬──────────────┬────────┬────────────────┐
          │tag │ [7 byte RÁC!]  │   ptr_val    │ flags  │ [6 byte RÁC!]  │
          └────┴────────────────┴──────────────┴────────┴────────────────┘
   => Tổng kích thước = 24 BYTE (tới 13 byte đệm lãng phí = hơn 54%!)

2. CompactC (#[repr(C)] xếp giảm dần: u64 -> u16 -> u8) & RustReordered (#[repr(Rust)]):
   Offset:  0..7             8..9     10    11..15 (5B PAD)
          ┌────────────────┬────────┬─────┬────────────────┐
          │    ptr_val     │ flags  │ tag │ [5 byte đệm]   │
          └────────────────┴────────┴─────┴────────────────┘
   => Tổng kích thước = 16 BYTE (chỉ còn 5 byte đệm — tiết kiệm 33% RAM & cache!)
```

Dưới góc độ **An toàn thông tin (OSCP / Kernel Security)**, phần đệm (*padding bytes*) trong `#[repr(C)]` ẩn chứa một cái bẫy chết người khác ngoài vấn đề hiệu năng: **các byte đệm thường mang giá trị rác chưa khởi tạo (*uninitialized stack/heap garbage*)!** Trong mã nguồn C hoặc `unsafe` Rust giao tiếp qua ranh giới mạng/nhân, nếu một hàm cấp phát một `struct UnpaddedC` trên Stack, gán từng trường `tag`, `ptr_val`, `flags`, rồi sao chép thô đủ `24` byte sang vùng nhớ người dùng (qua `copy_to_user`) hoặc gửi thẳng ra socket mạng, kẻ tấn công sẽ đọc nguyên văn **`13` byte dữ liệu mật còn sót lại từ Stack Frame của hàm trước** (như địa chỉ Stack/Kernel giúp phá vỡ ASLR hoặc mảnh khóa bí mật)! Đó là lý do ở chế độ mặc định `#[repr(Rust)]`, trình biên dịch tự động sắp xếp lại các trường theo thứ tự giảm dần căn chỉnh để thu nhỏ kích thước tối đa (`16` byte thay vì `24` byte), và các công cụ bảo mật nghiêm cấm băm/truyền trực tiếp struct có padding mà không khởi tạo bằng không toàn bộ vùng đệm.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Xét một cấu trúc giao tiếp C FFI phải giữ nguyên thứ tự trường bằng `#[repr(C)]`:
```rust,ignore
#[repr(C)]
struct PacketMeta {
    kind: u8,
    seq: u32,
    active: bool,
}
```
1. `size_of::<PacketMeta>()` và `align_of::<PacketMeta>()` lần lượt bằng bao nhiêu byte? Chỉ ra vị trí các khoảng đệm (*padding*)?
2. Nếu bỏ `#[repr(C)]` để quay về `#[repr(Rust)]` mặc định, kích thước `PacketMeta` thay đổi thành bao nhiêu byte? Nếu gửi thẳng toàn bộ byte thô của `#[repr(C)] PacketMeta` vừa khởi tạo trên Stack qua mạng, rủi ro bảo mật gì có thể phát sinh?

- **Phân tích**:
  1. Căn chỉnh lớn nhất trong 3 trường (`u8` = 1, `u32` = 4, `bool` = 1) là **`4` byte**. Tại offset `0` đặt `kind` (`1` byte), phải chèn **`3` byte đệm (`1..4`)** để `seq: u32` bắt đầu ở offset `4` (chia hết cho `4`) và kết thúc ở offset `8`. Tiếp theo đặt `active: bool` ở offset `8` (`1` byte). Để tổng kích thước chia hết cho `align = 4`, phải thêm **`3` byte đệm đuôi (`9..12`)**. Kết quả: `size_of = 12` byte, `align_of = 4` byte (có `6` byte đệm rác dù dữ liệu thật chỉ là `1 + 4 + 1 = 6` byte!).
  2. Dưới `#[repr(Rust)]`, trình biên dịch xếp lại thành `seq` (`0..4`), `kind` (`4`), `active` (`5`), cộng `2` byte đệm đuôi (`6..8`), thu gọn xuống còn **`8` byte**! Còn nếu truyền trực tiếp `12` byte thô của bản `#[repr(C)]` cấp phát trên Stack qua mạng mà không zero-init, `6` byte đệm chưa khởi tạo có thể làm rò rỉ nội dung còn sót lại từ khung ngăn xếp trước (con trỏ ASLR, dữ liệu nhạy cảm) ra bên ngoài!
</details>

---

### 5. ASLR, DEP/NX, PIE, Strict Provenance & Cách Rust Kiểm soát Địa chỉ Bộ nhớ

Hiểu bản đồ bộ nhớ ảo không chỉ để giải mã lỗi crash — đó là nền tảng của cuộc chạy đua giữa kỹ thuật khai thác tấn công (*Exploit Development*) và cơ chế gia cố phòng thủ hiện đại mà bạn sẽ thực hành sâu hơn ở [Chương 38](./chuong_38.md) và [Chương 42](./chuong_42.md):

- **Tại sao `DEP/NX` ra đời và tại sao nó dẫn tới `ROP`?** Trước đầu thập niên 2000, vùng Stack và Heap thường mặc định cho phép thực thi (`RWX`). Kẻ tấn công chỉ việc bơm vài chục byte mã máy (*shellcode*) vào chuỗi nhập liệu trên Stack rồi ghi đè `Saved RIP` trỏ thẳng về bộ đệm đó. Khi phần cứng bổ sung bit `NX` (chính sách **$W \oplus X$** — một trang không bao giờ được vừa Ghi vừa Thực thi), hành vi nhảy về Stack hay Heap bị MMU bóp nghẹt tức thì bằng `NxViolation`. Kẻ tấn công liền chuyển hướng sang kỹ thuật **ROP (*Return-Oriented Programming*)**: thay vì bơm mã mới, chúng ghép các đoạn lệnh nhỏ có sẵn kết thúc bằng `ret` (*gadgets*) bên trong chính phân vùng `.text` hoặc thư viện động `libc` vốn hợp pháp mang quyền `R-X`.
- **Tại sao `ASLR` và `PIE` trở thành phòng tuyến sống còn chống ROP?** Kỹ thuật ROP chỉ thành công nếu kẻ tấn công biết **chính xác địa chỉ ảo** của các gadget trong `.text` hay `libc`. Nhờ **ASLR (*Address Space Layout Randomization*)** kết hợp **PIE**, mỗi lần tiến trình khởi động, hệ điều hành cộng thêm các độ trượt ngẫu nhiên (*entropy slides*) độc lập vào `.text`, `Heap`, `mmap` và `Stack`. Trong mô phỏng của `AddressSpaceMap::new_canonical_layout(aslr_seed, ...)`, bạn thấy rõ khi `aslr_seed != 0`, mỗi lượt chạy sinh ra những tọa độ nền hoàn toàn khác nhau cho cả bốn vùng chính mà vẫn giữ vững trật tự phân cấp và không chồng lấn; còn khi `aslr_seed == 0`, kiểm toán viên `audit_address_space` lập tức gắn cờ cảnh báo `STATIC_ASLR_SEED`. Tuy nhiên, ASLR chỉ hiệu quả nếu **không có lỗ hổng làm rò rỉ dù chỉ một con trỏ bộ nhớ** (*Information Leak*): bởi nếu kẻ tấn công đọc được một địa chỉ hàm trong `libc` hoặc một con trỏ trên Stack, chúng chỉ cần trừ đi độ lệch cố định (*offset*) để khôi phục toàn bộ địa chỉ nền ngẫu nhiên!
- **Strict Provenance (`.addr()`) — Cách Rust 2024 quan sát địa chỉ an toàn tuyệt đối**: Khi muốn đo đạc địa chỉ thật của biến hay vùng đệm trong Rust (giống chương trình X-quang ở chương này), nhiều tài liệu cũ viết `ptr as usize`. Tuy nhiên, một con trỏ trong mô hình bộ nhớ hiện đại (*Pointer Provenance*) không chỉ là một con số `64`-bit thuần túy; nó còn mang theo **nguồn gốc hợp pháp (*provenance*)** xác định đối tượng mà con trỏ được phép chạm vào (giúp trình tối ưu hóa của LLVM suy luận *aliasing* chính xác và công cụ Miri bắt lỗi UB ở [Chương 39](./chuong_39.md)). Kể từ Rust 1.84 / Edition 2024, thư viện chuẩn cung cấp phương thức **`.addr()`** trên con trỏ thô (`*const T`): nó trích xuất phần địa chỉ số nguyên thuần túy để in ấn, so sánh, hoặc đo đạc trong bộ kiểm tra khoảng cách — **mà không tạo ra lời hứa giả tạo rằng con số `usize` đó có thể ép ngược trở lại thành con trỏ hợp lệ**, và **không cần dùng bất kỳ dòng `unsafe` nào**!

---

### 6. Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

Bảng dưới đây đối chiếu cách ba thế hệ ngôn ngữ tương tác với bản đồ bộ nhớ ảo và các lớp bảo vệ phần cứng:

| Khía cạnh kỹ thuật | `C / C++` | `Python / JS / Go` | `Rust 2024` |
|---|---|---|---|
| **Vị trí hằng & tĩnh** | Chuỗi `"abc"` có thể gán vào `char*` (bỏ `const` trên C cũ); ghi vào gây `SIGSEGV` lúc chạy ở `.rodata` | Chuỗi là đối tượng bất biến quản lý trên Heap của runtime/VM; không phân biệt `.rodata`/`.data` | `static` bất biến nằm ở **`.rodata` (`R--`)** bị `rustc` chặn ghi từ gốc (`E0594`); biến tĩnh khả biến dùng `Atomic*`/`Mutex` trong **`.data`/`.bss`** |
| **Stack vs Heap & Biên mảng** | Tự chọn Stack/Heap, nhưng **không kiểm tra biên** mảng `buf[i]` — tràn sang `Saved RIP` khi không có canary | Python/JS đẩy gần như mọi giá trị lên Heap có GC; Go có escape analysis nhưng vẫn trả chi phí runtime GC | Kiểm soát rõ Stack vs `Box`/`Vec` Heap, **kiểm tra biên bắt buộc** khi truy cập lát cắt (`panic!` an toàn thay vì ghi đè `RIP`) |
| **Phần đệm `struct` & Rò rỉ RAM** | Dễ quên `memset(0)` trên `struct` có padding khi gửi qua socket/kernel, làm rò dữ liệu rác trên Stack | Đối tượng VM ẩn hoàn toàn cấu trúc byte và padding khỏi lập trình viên | Mặc định `#[repr(Rust)]` tự tối ưu sắp trường giảm padding; chỉ dùng `#[repr(C)]` tại biên FFI và ép khởi tạo đầy đủ mọi trường |
| **Quan sát địa chỉ & Provenance** | Ép qua lại tự do giữa con trỏ và `uintptr_t`, dễ vỡ tối ưu hóa strict aliasing | `id()` / `%p` chỉ là định danh nội bộ hoặc bị GC dịch chuyển đối tượng (*compacting GC*) | Strict Provenance **`.as_ptr().addr()`** thuần an toàn (`#![forbid(unsafe_code)]`), tách bạch đọc tọa độ với giải tham chiếu |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Dùng `static mut` cho trạng thái toàn cục thay vì kiểu nguyên tử an toàn**:
   - ❌ **Đối mẫu**: Khai báo `static mut GLOBAL_COUNT: u64 = 0;` dẫn tới bắt buộc mở khóa `unsafe` ở mọi điểm đọc/ghi và dính lỗi `E0133` khi bật `#![forbid(unsafe_code)]`.
   - ✅ **Chuẩn mực**: Dùng **`AtomicU64`**, `AtomicI32`, `OnceLock<T>`, hoặc `Mutex<T>` — vừa đặt biến gọn gàng vào đúng phân đoạn `.bss`/`.data`, vừa bảo toàn an toàn đồng thời 100% ở chế độ Safe Rust.
2. **Giả định thứ tự biến trên Stack hoặc thứ tự tăng đều của Heap là bất biến cứng**:
   - ❌ **Đối mẫu**: Viết mã kỳ vọng biến cục bộ `a` luôn nằm ở địa chỉ cao hơn biến `b` trên Stack, hoặc hai lần `Box::new` liên tiếp luôn cách nhau đúng `16` byte.
   - ✅ **Chuẩn mực**: Coi bố cục chi tiết trên Stack (kể cả khi `#[repr(Rust)]` hoặc thanh ghi tối ưu hóa `--release` thay đổi thứ tự) và chiến lược *size-class arena* của trình cấp phát Heap là **chi tiết cài đặt**, chỉ dựa vào các hợp đồng rõ ràng như `#[repr(C)]` khi cần FFI hoặc `Vec` cho vùng đệm liền kề.
3. **Ép kiểu ngược `usize as *const T` tùy tiện làm hỏng nguồn gốc con trỏ (*Pointer Provenance*)**:
   - ❌ **Đối mẫu**: Lấy địa chỉ từ `.as_ptr() as usize`, cộng trừ số học rồi ép ngược `addr as *const u8` gây cảnh báo hoặc hành vi bất định dưới Miri/Strict Provenance.
   - ✅ **Chuẩn mực**: Dùng **`.as_ptr().addr()`** (Strict Provenance) khi chỉ cần đọc tọa độ, tính khoảng cách hoặc lập bản đồ chẩn đoán; giữ nguyên các thao tác trên lát cắt `&[T]` và kiểu bọc `VirtualAddress(u64)` cho mô phỏng phần cứng.
4. **Đặt bừa `#[repr(C)]` và xếp trường từ nhỏ đến lớn gây phình đệm `padding`**:
   - ❌ **Đối mẫu**: Gắn `#[repr(C)]` theo phản xạ lên các `struct` thuần Rust hoặc xếp `u8 -> u64 -> u16` tốn `24` byte (`13` byte rác) thay vì `16` byte.
   - ✅ **Chuẩn mực**: Mặc định giữ **`#[repr(Rust)]`** để trình biên dịch tự sắp xếp giảm dần căn chỉnh; khi buộc phải dùng `#[repr(C)]` cho giao thức/FFI, chủ động xếp trường từ lớn xuống nhỏ (`u64 -> u16 -> u8`) và xóa sạch bộ đệm trước khi truyền ra ngoài ranh giới tin cậy.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Trước khi bước vào toàn bộ dự án kiểm toán và mô phỏng MMU trong `code/ch37/src/main.rs`, hãy tự tay biên dịch và chạy `5` thí nghiệm độc lập sau đây (mỗi khối là một chương trình hoàn chỉnh tương thích `rustc --edition 2024`) để quan sát tận mắt từng cơ chế vật lý trên máy của chính bạn:

### Thí nghiệm 1: Chụp X-quang Sáu Phân vùng Tiến trình Thực bằng Strict Provenance

Thí nghiệm này đo đạc tọa độ thật của `.text`, `.rodata`, `.data`, `.bss`, hai đối tượng `Heap` khác lớp kích thước (`Box<u64>` và `Vec<u8>` dung lượng `4096` byte), cùng một biến cục bộ trên `Stack` trong tiến trình đang chạy mà không cần một dòng `unsafe` nào:

```rust
use std::hint::black_box;
use std::sync::atomic::{AtomicI32, AtomicU64, Ordering};

static DATA_INIT: AtomicI32 = AtomicI32::new(2026); // .data (khởi tạo != 0)
static BSS_ZERO: AtomicU64 = AtomicU64::new(0);     // .bss  (khởi tạo == 0)
static RODATA_STR: &str = "Chỉ đọc trong .rodata";

#[inline(never)]
fn target_in_text(x: u64) -> u64 {
    black_box(x ^ 0x5A5A)
}

fn main() {
    let text_fn: fn(u64) -> u64 = target_in_text;
    let text_addr = (text_fn as *const ()).addr();
    let rodata_addr = RODATA_STR.as_ptr().addr();
    let data_addr = (&DATA_INIT as *const AtomicI32).addr();
    let bss_addr = (&BSS_ZERO as *const AtomicU64).addr();

    let small_box = Box::new(99u64);
    let large_vec = Vec::<u8>::with_capacity(4096);
    let stack_local: u64 = 0xCAFE;

    println!(".text   : 0x{text_addr:016x} (val={})", target_in_text(1));
    println!(".rodata : 0x{rodata_addr:016x}");
    println!(
        ".data   : 0x{data_addr:016x} (val={})",
        DATA_INIT.load(Ordering::Relaxed)
    );
    println!(
        ".bss    : 0x{bss_addr:016x} (val={})",
        BSS_ZERO.load(Ordering::Relaxed)
    );
    println!("Heap 8B : 0x{:016x}", (&*small_box as *const u64).addr());
    println!("Heap 4K : 0x{:016x}", large_vec.as_ptr().addr());
    println!("Stack   : 0x{:016x}", (&stack_local as *const u64).addr());
}
```

Quan sát kết quả in ra trên máy của bạn: ba vùng `.rodata`, `.data`, `.bss` nằm gần kề phía trên `.text`; khối `Heap 8B` và khối `Heap 4K` thường rơi vào hai dải địa chỉ khác nhau (do trình cấp phát chia theo lớp kích thước/arena); còn biến `Stack` nằm vọt lên vùng cao nhất trong không gian người dùng!

### Thí nghiệm 2: Đo Chiều Phát triển Ngăn xếp (`Stack`) & Bước Nhảy Căn chỉnh `16`-byte

Bằng cách đặt thuộc tính `#[inline(never)]` và giữ biến cục bộ sống qua lời gọi đệ quy nhờ `black_box`, thí nghiệm này buộc CPU tạo ra 4 khung ngăn xếp liên tiếp và kiểm chứng cả chiều giảm dần địa chỉ lẫn tính chia hết cho `16` theo chuẩn System V / ARM64 ABI:

```rust
use std::hint::black_box;

#[inline(never)]
fn trace_stack(depth: usize, prev_addr: usize) {
    let frame_buf: [u64; 4] = black_box([depth as u64; 4]);
    let curr = frame_buf.as_ptr().addr();
    if prev_addr != 0 {
        let step = prev_addr.saturating_sub(curr);
        println!("Frame #{depth}: 0x{curr:016x} | giảm {step} byte | mod 16 = {}", curr % 16);
        assert!(curr < prev_addr, "Stack phải phát triển đi xuống");
        assert_eq!(step % 16, 0, "bước nhảy khung phải giữ căn chỉnh 16 byte");
    } else {
        println!("Frame #{depth}: 0x{curr:016x} (gốc đo)");
    }
    if depth < 4 {
        trace_stack(depth + 1, curr);
    }
    black_box(frame_buf);
}

fn main() {
    trace_stack(1, 0);
}
```

### Thí nghiệm 3: Đo Đạc Căn chỉnh Byte (`align_of`) & Phần đệm `#[repr(C)]` so với `#[repr(Rust)]`

Thí nghiệm này kiểm chứng trực tiếp bằng `std::mem::size_of` và `std::mem::align_of` cách đặt sai thứ tự trường làm cấu trúc `#[repr(C)]` phình từ `16` byte lên `24` byte (`13` byte đệm rác!), trong khi `#[repr(Rust)]` tự động tối ưu hóa:

```rust
use std::mem::{align_of, size_of};

#[repr(C)]
struct BadOrderC {
    a: u8,
    b: u64,
    c: u16,
}

#[repr(C)]
struct GoodOrderC {
    b: u64,
    c: u16,
    a: u8,
}

struct AutoRust {
    a: u8,
    b: u64,
    c: u16,
}

fn main() {
    let bad = BadOrderC { a: 1, b: 2, c: 3 };
    let good = GoodOrderC { b: 2, c: 3, a: 1 };
    let auto = AutoRust { a: 1, b: 2, c: 3 };
    assert_eq!((bad.a, bad.b, bad.c), (good.a, good.b, good.c));
    assert_eq!((auto.a, auto.b, auto.c), (1, 2, 3));

    println!("BadOrderC  : size={}B, align={}B", size_of::<BadOrderC>(), align_of::<BadOrderC>());
    println!("GoodOrderC : size={}B, align={}B", size_of::<GoodOrderC>(), align_of::<GoodOrderC>());
    println!("AutoRust   : size={}B, align={}B", size_of::<AutoRust>(), align_of::<AutoRust>());
    assert_eq!(size_of::<BadOrderC>(), 24);
    assert_eq!(size_of::<GoodOrderC>(), 16);
    assert_eq!(size_of::<AutoRust>(), 16);
}
```

### Thí nghiệm 4: Phân rã Địa chỉ Ảo 48-bit Chuẩn tắc & Bốn Cấp Chỉ mục Bảng trang

Thí nghiệm này cài đặt phép kiểm tra quy tắc mở rộng dấu từ bit 47 và tách chính xác 5 trường `PML4 | PDPT | PD | PT | Offset` trên các địa chỉ biên của vùng Người dùng, Hố Phi chuẩn tắc và vùng Nhân:

```rust
fn is_canonical(addr: u64) -> bool {
    addr <= 0x0000_7FFF_FFFF_FFFF || addr >= 0xFFFF_8000_0000_0000
}

fn split_4level(addr: u64) -> (u16, u16, u16, u16, u16) {
    (
        ((addr >> 39) & 0x1FF) as u16,
        ((addr >> 30) & 0x1FF) as u16,
        ((addr >> 21) & 0x1FF) as u16,
        ((addr >> 12) & 0x1FF) as u16,
        (addr & 0xFFF) as u16,
    )
}

fn main() {
    let probes = [
        ("User top", 0x0000_7FFF_FFFF_FFFFu64),
        ("Hole low", 0x0000_8000_0000_0000u64),
        ("Kernel min", 0xFFFF_8000_0000_0000u64),
    ];
    for (label, addr) in probes {
        let ok = is_canonical(addr);
        let (pml4, pdpt, pd, pt, off) = split_4level(addr);
        println!("{label:<10} 0x{addr:016x} | canonical={ok:<5} | PML4={pml4:3} PDPT={pdpt:3} PD={pd:3} PT={pt:3} OFF=0x{off:03x}");
    }
    assert!(is_canonical(0x0000_7FFF_FFFF_FFFF));
    assert!(!is_canonical(0x0000_8000_0000_0000));
    assert!(is_canonical(0xFFFF_8000_0000_0000));
}
```

### Thí nghiệm 5: Kiểm tra Chính sách $W \oplus X$ (DEP/NX) & Cổng Bảo vệ Ring 0 / Guard Page

Thí nghiệm cuối mô phỏng bộ kiểm tra quyền hạn phần cứng trên một trang nhớ để thấy rõ cách MMU chặn cùng lúc cả hành vi ghi vào `.text` lẫn hành vi chạy mã độc từ `Stack` hay chạm `Guard Page`:

```rust
#[derive(Clone, Copy)]
struct MiniFlags {
    present: bool,
    write: bool,
    exec: bool,
    user: bool,
    guard: bool,
}

#[derive(Debug, PartialEq, Eq)]
enum Access { Read, Write, Exec }

fn check_hw_access(flags: MiniFlags, access: Access, is_user: bool) -> Result<(), &'static str> {
    if flags.guard { return Err("GuardPageTriggered"); }
    if !flags.present { return Err("PageNotPresent"); }
    if is_user && !flags.user { return Err("PrivilegeViolation"); }
    match access {
        Access::Read => Ok(()),
        Access::Write if flags.write => Ok(()),
        Access::Write => Err("WriteProtectionViolation"),
        Access::Exec if flags.exec => Ok(()),
        Access::Exec => Err("NxViolation"),
    }
}

fn main() {
    let stack = MiniFlags { present: true, write: true, exec: false, user: true, guard: false };
    let text = MiniFlags { present: true, write: false, exec: true, user: true, guard: false };
    let guard = MiniFlags { present: false, write: false, exec: false, user: false, guard: true };

    assert_eq!(check_hw_access(text, Access::Read, true), Ok(()));
    assert_eq!(check_hw_access(stack, Access::Exec, true), Err("NxViolation"));
    assert_eq!(check_hw_access(text, Access::Write, true), Err("WriteProtectionViolation"));
    assert_eq!(check_hw_access(guard, Access::Write, true), Err("GuardPageTriggered"));
    assert_eq!(check_hw_access(text, Access::Exec, true), Ok(()));
    println!("Toàn bộ cổng bảo vệ phần cứng DEP/NX & Guard Page hoạt động chính xác!");
}
```

> **Mã nguồn chuẩn thực hành đầy đủ (`code/ch37/src/main.rs`)**: Kết hợp trọn vẹn hai tầng thực chiến — (1) đo đạc tọa độ thực `.text`, `.rodata`, `.data`, `.bss`, `Heap`, `Stack` cùng căn chỉnh `UnpaddedC` / `CompactC` / `RustReordered` trong tiến trình thật, và (2) xây dựng hệ thống mô phỏng MMU 4 cấp (`PML4 -> PDPT -> PD -> PT`), kiểm soát địa chỉ chuẩn tắc 48-bit (`VirtualAddress`), bộ mô phỏng khung ngăn xếp (`StackFrameSimulator`) có trang bảo vệ và trình kiểm toán ASLR/DEP/NX (`audit_address_space`) kèm **23 unit tests** vượt qua `rustc --edition 2024 --test -D warnings`. Chạy `cd code && cargo run -p ch37` và `cd code && cargo test -p ch37` để kiểm chứng toàn bộ.

### Giải phẫu Kiến trúc Crate `ch37` & các Bất biến Thiết kế

Crate `code/ch37/src/main.rs` được bảo vệ toàn bộ bằng `#![forbid(unsafe_code)]`, hoàn toàn không sử dụng `#[allow(dead_code)]`, chạy tất định ngoại tuyến trên mọi hệ điều hành và minh họa năm quyết định kiến trúc cốt lõi của phần mềm an ninh hệ thống:

1. **Kiểu bọc Chuẩn tắc `VirtualAddress` & Phân giải 4 Cấp (`PageIndices`)**:
   Thay vì truyền `u64` trần khắp hệ thống để rồi quên kiểm tra ranh giới lỗ hổng, hàm tạo `VirtualAddress::new(raw)` đóng vai trò cổng xác thực (*Parse, don't validate*): chỉ những địa chỉ thỏa mãn `0 <= raw <= 0x0000_7FFF_FFFF_FFFF` (`AddressHalf::User`) hoặc `raw >= 0xFFFF_8000_0000_0000` (`AddressHalf::Kernel`) mới được phép tồn tại dưới dạng `VirtualAddress`; mọi địa chỉ rơi vào khoảng giữa lập tức trả về `Err(MemoryFault::NonCanonicalAddress)`. Phương thức `indices()` tách `9 + 9 + 9 + 9 + 12` bit, còn `from_indices()` tái dựng chính xác địa chỉ 64-bit kể cả việc tự động mở rộng dấu `0xFFFF_...` khi `pml4 >= 256` (bit `47` bằng `1`).
2. **Mô hình Quyền hạn Phần cứng `PageFlags` & Cây Bảng trang Thưa `MmuSimulator`**:
   `PageFlags` tách rạch ròi sáu trạng thái phần cứng (`present`, `read`, `write`, `execute`, `user_accessible`, `guard`) cùng phương thức `is_wx_violation()` phát hiện trang cấp đồng thời quyền Ghi và Thực thi. Thay vì lưu bảng phẳng, `MmuSimulator` cài đặt đúng cây tiền tố 4 cấp lồng nhau `BTreeMap<u16, ...>` (`PML4 -> PDPT -> PD -> PT`). Khi `enforce_wx = true`, thao tác `map_page` và `map_region` từ chối ngay các vùng `RWX`; còn trong `translate(vaddr, access, ring)`, thứ tự ưu tiên lỗi phản ánh đúng phần cứng thật: kiểm tra `guard` trước (`GuardPageTriggered`), kế đến `present` (`PageNotPresent`), kế đến phân quyền `Ring 3` trên trang `Ring 0` (`PrivilegeViolation`), rồi cuối cùng mới kiểm tra quyền `Write`/`Execute` (`WriteProtectionViolation` và `NxViolation`).
3. **Bản đồ Không gian Tiến trình `AddressSpaceMap` & Trượt ASLR Tất định**:
   Mọi `MemoryRegion` khi khởi tạo bắt buộc căn lề đúng `PAGE_SIZE = 4096`, không rỗng, và không băng qua lỗ hổng phi chuẩn tắc (`end_exclusive - 1` phải cùng nửa `AddressHalf` với `start`). Phương thức `add_region` bảo toàn hai bất biến: **không hai phân vùng nào được phép chồng lấn** (`OverlappingRegion`) và danh sách `regions` luôn sắp xếp tăng dần theo địa chỉ đầu. Hàm `new_canonical_layout(aslr_seed, stack_pages)` dùng bộ băm `splitmix64` thuần túy để sinh ra bốn độ trượt ngẫu nhiên tất định cho `.text`/`.rodata`/`.data`/`.bss` (PIE), `Heap`, `mmap` và `Stack`, giúp các bài kiểm thử tái lập chính xác mọi kịch bản ASLR ngoại tuyến.
4. **Kiểm toán viên Bảo mật Bộ nhớ (`audit_address_space`)**:
   Hàm kiểm toán trả về `SecurityAuditReport` phân loại lỗi theo ba ngưỡng `Critical` / `High` / `Medium`: phát hiện `WX_POLICY` (trang `RWX`), `TEXT_WRITABLE`, `RODATA_UNPROTECTED`, `EXECUTABLE_DATA_OR_STACK` (thiếu DEP/NX), `KERNEL_USER_ACCESSIBLE` (lỗ hổng leo thang đặc quyền Ring 3 chạm trang Ring 0), `MISSING_STACK_GUARD` (kiểm tra vùng `StackGuard` phải nằm sát đáy `Stack` với `guard == true` và không có bất kỳ quyền R/W/X nào), và `STATIC_ASLR_SEED` (khi `aslr_seed == 0`).
5. **Bộ mô phỏng Khung Ngăn xếp (`StackFrameSimulator`) & Phép đo Thực nghiệm (`probe_live_process_layout`)**:
   `StackFrameSimulator` neo tại đỉnh vùng `Stack` và bám dõi thanh ghi `RSP`, `RBP`, `RIP` qua từng nhịp `push_frame` (trừ đúng $16 + \text{align\_up}(\text{locals}, 16)$ byte để lưu `Saved RIP`, `Saved RBP` và giữ chuẩn căn chỉnh `16` byte ABI) và `pop_frame` (khôi phục bộ ba thanh ghi như lệnh `leave; ret`); hễ `new_rsp` chạm vào vùng dưới `stack_limit`, mô phỏng ném ngay `GuardPageTriggered`. Song song đó, `probe_live_process_layout` và `inspect_layout<T>` sử dụng Strict Provenance `.addr()` đo tọa độ thật của tiến trình đang chạy mà không cần bất kỳ khối `unsafe` nào.

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Khi lập trình hệ thống và thao tác trực tiếp với biến tĩnh, con trỏ địa chỉ hay cấu trúc dữ liệu cấp thấp trong Rust 2024, đây là năm lỗi biên dịch kinh điển nhất bạn sẽ gặp từ `rustc`:

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục nhanh |
|---|---|---|---|
| **E0133** | `use of mutable static is unsafe and requires unsafe block` | Đọc hoặc ghi vào `static mut` trong Safe Rust (hoặc khi crate bật `#![forbid(unsafe_code)]`) — dễ gây Data Race giữa các luồng trên phân vùng `.data`/`.bss`. | Thay `static mut` bằng kiểu nguyên tử (`AtomicU64`, `AtomicI32`) hoặc `OnceLock`/`Mutex` để giữ an toàn hoàn toàn không cần `unsafe`. |
| **E0594** | ``cannot assign to immutable static item `READONLY_BANNER` `` | Cố tình gán đè lên biến `static` bất biến — vốn được trình biên dịch đặt trong phân vùng chỉ đọc `.rodata` (`R--`). | Không sửa `static` bất biến; nếu cần bộ đếm hay trạng thái thay đổi lúc chạy, dùng khả biến nội tại an toàn (`Atomic*` / `Mutex`). |
| **E0072** | ``recursive type `StackNode` has infinite size`` | Định nghĩa kiểu cấu trúc chứa trực tiếp chính nó (`next: StackNode`) — kích thước khung Stack trở thành vô hạn, trình biên dịch không thể tính lượng trừ `RSP`. | Chèn gián tiếp có kích thước cố định `8` byte qua con trỏ Heap như `Option<Box<StackNode>>`. |
| **E0308** | ``mismatched types: expected `&u64`, found `*const u64` `` | Gán thẳng con trỏ thô `*const T` (vốn có thể null hoặc lơ lửng) vào tham chiếu an toàn `&T` khi đang đo đạc địa chỉ bộ nhớ. | Chỉ dùng `.addr()` trên `*const T` nếu mục đích là đọc địa chỉ số nguyên thuần túy; không ép ngược về `&T` nếu chưa xác thực an toàn. |
| **E0716** | `temporary value dropped while borrowed` | Lấy lát cắt tham chiếu `.as_slice()` hoặc `.as_str()` trực tiếp từ giá trị tạm trên Heap (`Vec::from(...)`) chưa gắn vào biến sở hữu nên vùng đệm bị giải phóng ngay ở dấu `;`. | Gán `Vec` hoặc `String` vào một biến `let` sống đủ dài trước khi mượn lát cắt hoặc đọc `.as_ptr().addr()`. |

### Chẩn đoán Thực tế Cho các Lỗi Kinh điển (`E0133`, `E0594`, `E0716` & `E0072`)

Đoạn mã minh họa lỗi tĩnh/mượn bộ nhớ (dùng `rust,ignore` để không làm gãy quá trình kiểm tra biên dịch tự động):

```rust,ignore
static READONLY_BANNER: i32 = 42;
static mut MUTABLE_COUNTER: u64 = 0;

fn inspect_static_and_borrow_errors() {
    READONLY_BANNER = 99;
    MUTABLE_COUNTER += 1;
    let dangling: &[u8] = Vec::from([1u8, 2, 3]).as_slice();
    println!("{dangling:?}");
}

fn main() {
    inspect_static_and_borrow_errors();
}
```

Đầu ra chẩn đoán nguyên bản từ `rustc --edition 2024`:

```text
error[E0133]: use of mutable static is unsafe and requires unsafe block
 --> src/main.rs:6:5
  |
6 |     MUTABLE_COUNTER += 1;
  |     ^^^^^^^^^^^^^^^ use of mutable static
  |
  = note: mutable statics can be mutated by multiple threads: aliasing violations or data races will cause undefined behavior

error[E0594]: cannot assign to immutable static item `READONLY_BANNER`
 --> src/main.rs:5:5
  |
1 | static READONLY_BANNER: i32 = 42;
  | --------------------------- this `static` cannot be written to
...
5 |     READONLY_BANNER = 99;
  |     ^^^^^^^^^^^^^^^^^^^^ cannot assign

error[E0716]: temporary value dropped while borrowed
 --> src/main.rs:7:27
  |
7 |     let dangling: &[u8] = Vec::from([1u8, 2, 3]).as_slice();
  |                           ^^^^^^^^^^^^^^^^^^^^^^           - temporary value is freed at the end of this statement
  |                           |
  |                           creates a temporary value which is freed while still in use
8 |     println!("{dangling:?}");
  |                -------- borrow later used here
  |
help: consider using a `let` binding to create a longer lived value
  |
7 ~     let binding = Vec::from([1u8, 2, 3]);
8 ~     let dangling: &[u8] = binding.as_slice();
  |
```

Và khi định nghĩa kiểu đệ quy đặt trực tiếp trên ngăn xếp mà thiếu con trỏ gián tiếp:

```rust,ignore
struct StackNode {
    val: u64,
    next: StackNode,
}
```

Trình biên dịch `rustc --edition 2024` dừng ngay ở bước tính toán bố cục bộ nhớ với chẩn đoán nguyên bản:

```text
error[E0072]: recursive type `StackNode` has infinite size
 --> src/main.rs:1:1
  |
1 | struct StackNode {
  | ^^^^^^^^^^^^^^^^
2 |     val: u64,
3 |     next: StackNode,
  |           --------- recursive without indirection
  |
help: insert some indirection (e.g., a `Box`, `Rc`, or `&`) to break the cycle
  |
3 |     next: Box<StackNode>,
  |           ++++         +
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ
1. **Quy tắc chuẩn tắc 48-bit & Hố phi chuẩn tắc**: Trên kiến trúc 64-bit bốn cấp trang, bit `48..63` phải mở rộng dấu y hệt bit `47`; User Space nằm ở nửa dưới (`0x0000_0000...` – `0x0000_7FFF_FFFF_FFFF`), Kernel Space nằm ở nửa trên (`0xFFFF_8000_0000_0000` – `0xFFFF_FFFF_FFFF_FFFF`), và mọi địa chỉ ở giữa bị CPU loại ngay lập tức bằng `#GP`.
2. **Bảy phân vùng & Chính sách `W^X`**: `.text` chỉ đọc–thực thi (`R-X`), `.rodata` chỉ đọc (`R--`), `.data`/`.bss` đọc–ghi (`RW-`, trong đó `.bss` được nhân xóa trắng về `0` khi cấp phát lười), `Heap` và `Stack` tách biệt qua vùng `mmap` và được ngăn bằng `Guard Page` (`---`) để chặn tràn ngăn xếp và thực thi dữ liệu (DEP/NX).
3. **Cây bảng trang 4 cấp & TLB**: Chẻ 36 bit số trang ảo thành bốn chỉ mục 9-bit (`PML4 -> PDPT -> PD -> PT`) vừa khít một trang `4 KiB` cho mỗi bảng giúp ánh xạ không gian `256 TiB` thưa thớt chỉ bằng vài chục KiB bảng trang thay vì `512 GiB`, kết hợp TLB tăng tốc tra cứu.
4. **Thanh ghi `RIP`/`RSP`/`RBP` & Căn chỉnh Byte**: Ngăn xếp phát triển đi xuống và giữ căn chỉnh `16` byte cho `RSP` qua mỗi lời gọi hàm; kích thước mọi `struct` chia hết cho độ căn chỉnh lớn nhất của các trường (`#[repr(Rust)]` tự tối ưu thứ tự trường để thu gọn phần đệm rác và giảm nguy cơ rò rỉ byte chưa khởi tạo so với `#[repr(C)]`).
5. **Kiểm soát Địa chỉ & Kiểm toán Bảo mật trong Rust 2024**: Rust triệt tiêu ghi đè `.rodata` (`E0594`), `static mut` không an toàn (`E0133`), con trỏ lơ lửng (`E0716`), kiểu vô hạn trên Stack (`E0072`) ngay lúc biên dịch, đồng thời cung cấp `.addr()` theo chuẩn Strict Provenance để quan sát tọa độ bộ nhớ hoàn toàn không cần `unsafe`.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Kiểm chứng Địa chỉ Chuẩn tắc & Phân giải Chỉ mục 4 Tầng)**:
   Sử dụng `VirtualAddress`, `AddressHalf`, `PageIndices`, và `MemoryFault` của `ch37`, hãy viết hàm `inspect_canonical_boundary(addr: u64) -> Result<(AddressHalf, PageIndices), MemoryFault>` kiểm tra một địa chỉ thô có hợp lệ hay không và tách ra nửa không gian kèm bộ chỉ mục 4 cấp. Trong `main()`, kiểm chứng biên trên của User Space (`0x0000_7FFF_FFFF_FFFF`), biên dưới của Kernel Space (`0xFFFF_8000_0000_0000`), và chứng minh địa chỉ ngay trong hố phi chuẩn tắc (`0x0000_8000_0000_0000`) trả về `Err(MemoryFault::NonCanonicalAddress { .. })`, đồng thời tái dựng lại địa chỉ từ `PageIndices` bằng `VirtualAddress::from_indices`.

2. **Bài tập 2 (Trung bình — Mô phỏng Dịch Địa chỉ MMU & Ma trận Quyền hạn `W^X` / `Ring 0`)**:
   Sử dụng `AddressSpaceMap::new_canonical_layout`, `MmuSimulator`, `MemoryAccess`, `PrivilegeRing`, `SegmentKind`, và `MemoryFault` của `ch37`, hãy viết hàm `verify_access_matrix(map: &AddressSpaceMap) -> Result<usize, MemoryFault>` nạp bản đồ vào `MmuSimulator::new(true)` và xác nhận tự động 5 kịch bản phần cứng:
   - `Ring 3` thực thi đầu phân vùng `.text` thành công.
   - `Ring 3` đọc đầu phân vùng `.rodata` thành công, nhưng ghi vào `.rodata` bị chặn bởi `WriteProtectionViolation`.
   - `Ring 3` thực thi trên `Stack` hoặc `Heap` bị chặn bởi `NxViolation`.
   - `Ring 3` đọc vùng `Kernel` bị chặn bởi `PrivilegeViolation`.
   - `Ring 3` ghi vào `StackGuard` bị chặn bởi `GuardPageTriggered`.
   Hàm trả về tổng số bảng trang 4 KiB đã được MMU cấp phát (`allocated_table_count()`).

3. **Bài tập 3 (Nâng cao — Kiểm định Độ trượt ASLR & Mô phỏng Tràn Ngăn xếp Chạm Guard Page)**:
   Sử dụng `AddressSpaceMap`, `audit_address_space`, `StackFrameSimulator`, `SegmentKind`, và `MemoryFault` của `ch37`, hãy viết hàm `verify_aslr_and_guard_trap(seed_a: u64, seed_b: u64, stack_pages: usize) -> Result<usize, MemoryFault>`:
   - Tạo hai bản đồ `map_a` và `map_b` từ hai hạt giống `seed_a != seed_b` (đều khác `0`), bảo đảm cả hai đều vượt qua `audit_address_space` với `is_hardened() == true`.
   - Kiểm chứng cả ba vùng `.text`, `Heap`, và `Stack` đều trượt sang địa chỉ nền khác nhau giữa hai bản đồ (`start` khác nhau).
   - Khởi tạo `StackFrameSimulator` trên `map_a`, liên tục đẩy các khung hàm có `raw_locals_bytes = 500` byte cho tới khi `push_frame` chạm ngưỡng `GuardPageTriggered`, rồi trả về số lượng khung đã đẩy thành công trước thời điểm tràn ngăn xếp.

---

### Gợi ý & Lời giải

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Gọi `let v = VirtualAddress::new(addr)?;` để lọc địa chỉ phi chuẩn tắc, sau đó ghép cặp `(v.half(), v.indices())`. Để kiểm tra tái dựng khứ hồi, truyền `indices` vào `VirtualAddress::from_indices(indices)` và đối chiếu `.raw() == addr`.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
fn inspect_canonical_boundary(addr: u64) -> Result<(AddressHalf, PageIndices), MemoryFault> {
    let vaddr = VirtualAddress::new(addr)?;
    Ok((vaddr.half(), vaddr.indices()))
}

fn main() {
    let (u_half, u_idx) = inspect_canonical_boundary(USER_CANONICAL_MAX).unwrap();
    assert_eq!(u_half, AddressHalf::User);
    assert_eq!(u_idx.pml4, 255);
    assert_eq!(
        VirtualAddress::from_indices(u_idx).unwrap().raw(),
        USER_CANONICAL_MAX
    );

    let (k_half, k_idx) = inspect_canonical_boundary(KERNEL_CANONICAL_MIN).unwrap();
    assert_eq!(k_half, AddressHalf::Kernel);
    assert_eq!(k_idx.pml4, 256);
    assert_eq!(
        VirtualAddress::from_indices(k_idx).unwrap().raw(),
        KERNEL_CANONICAL_MIN
    );

    let hole_err = inspect_canonical_boundary(USER_CANONICAL_MAX + 1).unwrap_err();
    assert_eq!(
        hole_err,
        MemoryFault::NonCanonicalAddress {
            addr: USER_CANONICAL_MAX + 1
        }
    );
    println!("Bài tập 1 đạt chuẩn: ranh giới canonical & bảng trang 4 cấp khớp chính xác!");
}
```
</details>

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Chuyển `map` sang MMU qua `let mmu = map.into_mmu(true)?;`. Tra từng phân vùng bằng `map.find_by_kind(SegmentKind::...)` rồi đối chiếu kết quả `mmu.translate(...)` bằng `assert!` / `matches!`. Cuối cùng trả `Ok(mmu.allocated_table_count())`.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
fn verify_access_matrix(map: &AddressSpaceMap) -> Result<usize, MemoryFault> {
    let mmu = map.into_mmu(true)?;
    let text = map.find_by_kind(SegmentKind::Text).expect(".text tồn tại");
    let rodata = map.find_by_kind(SegmentKind::Rodata).expect(".rodata tồn tại");
    let stack = map.find_by_kind(SegmentKind::Stack).expect("stack tồn tại");
    let guard = map.find_by_kind(SegmentKind::StackGuard).expect("guard tồn tại");
    let kernel = map.find_by_kind(SegmentKind::Kernel).expect("kernel tồn tại");

    let exec_ok = mmu.translate(text.start, MemoryAccess::Execute, PrivilegeRing::Ring3User)?;
    assert!(exec_ok.flags.execute && !exec_ok.flags.write);

    let ro_ok = mmu.translate(rodata.start, MemoryAccess::Read, PrivilegeRing::Ring3User)?;
    assert!(ro_ok.flags.read && !ro_ok.flags.write);

    assert!(matches!(
        mmu.translate(rodata.start, MemoryAccess::Write, PrivilegeRing::Ring3User),
        Err(MemoryFault::WriteProtectionViolation { .. })
    ));
    assert!(matches!(
        mmu.translate(stack.start, MemoryAccess::Execute, PrivilegeRing::Ring3User),
        Err(MemoryFault::NxViolation { .. })
    ));
    assert!(matches!(
        mmu.translate(kernel.start, MemoryAccess::Read, PrivilegeRing::Ring3User),
        Err(MemoryFault::PrivilegeViolation {
            ring: PrivilegeRing::Ring3User,
            ..
        })
    ));
    assert!(matches!(
        mmu.translate(guard.start, MemoryAccess::Write, PrivilegeRing::Ring3User),
        Err(MemoryFault::GuardPageTriggered { .. })
    ));

    Ok(mmu.allocated_table_count())
}

fn main() {
    let map = AddressSpaceMap::new_canonical_layout(0x37_2026, 4).unwrap();
    let table_count = verify_access_matrix(&map).unwrap();
    assert!(table_count > 0 && table_count < 30);
    println!("Bài tập 2 đạt chuẩn: ma trận quyền MMU hợp lệ, tổng số bảng 4 KiB = {table_count}");
}
```
</details>

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Dùng `AddressSpaceMap::new_canonical_layout(seed_a, stack_pages)?` và `audit_address_space(&map_a).is_hardened()`. Khởi tạo `StackFrameSimulator::new(stack, guard, text.start)?` rồi lặp `loop` gọi `sim.push_frame(...)`: khi gặp `Err(MemoryFault::GuardPageTriggered { .. })` thì ngắt vòng lặp và trả về `Ok(pushed)`.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
fn verify_aslr_and_guard_trap(
    seed_a: u64,
    seed_b: u64,
    stack_pages: usize,
) -> Result<usize, MemoryFault> {
    assert!(seed_a != 0 && seed_b != 0 && seed_a != seed_b);
    let map_a = AddressSpaceMap::new_canonical_layout(seed_a, stack_pages)?;
    let map_b = AddressSpaceMap::new_canonical_layout(seed_b, stack_pages)?;

    assert!(audit_address_space(&map_a).is_hardened());
    assert!(audit_address_space(&map_b).is_hardened());

    for kind in [SegmentKind::Text, SegmentKind::Heap, SegmentKind::Stack] {
        let a = map_a.find_by_kind(kind).unwrap().start;
        let b = map_b.find_by_kind(kind).unwrap().start;
        assert_ne!(a, b, "ASLR không làm dịch chuyển phân vùng {kind:?}");
    }

    let text = map_a.find_by_kind(SegmentKind::Text).unwrap();
    let stack = map_a.find_by_kind(SegmentKind::Stack).unwrap();
    let guard = map_a.find_by_kind(SegmentKind::StackGuard).unwrap();

    let mut sim = StackFrameSimulator::new(stack, guard, text.start)?;
    let callee = VirtualAddress::new(text.start.raw() + 0x40)?;
    let mut pushed = 0usize;
    loop {
        match sim.push_frame("deep_recurse", callee, 500) {
            Ok(_) => pushed += 1,
            Err(MemoryFault::GuardPageTriggered { addr, .. }) => {
                assert_eq!(addr, guard.start.raw());
                break;
            }
            Err(other) => return Err(other),
        }
    }
    Ok(pushed)
}

fn main() {
    // 2 trang stack = 8192 byte; mỗi khung: 16 + align_up(500, 16) = 528 byte -> tối đa 15 khung.
    let pushed = verify_aslr_and_guard_trap(1111, 2222, 2).unwrap();
    assert_eq!(pushed, 15);
    println!("Bài tập 3 đạt chuẩn: ASLR dịch chuyển cả 3 vùng và bẫy Guard Page đúng sau {pushed} khung!");
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Remzi H. Arpaci-Dusseau & Andrea C. Arpaci-Dusseau — *Operating Systems: Three Easy Pieces (OSTEP)*: Ch. 13–23 (Virtual Memory & Address Spaces).
2. The Rustonomicon — *Meet Safe and Unsafe Rust & Foreign Function Interface (FFI)* (<https://doc.rust-lang.org/nomicon/>).
3. Aleph One (Elias Levy) — *Smashing The Stack For Fun And Profit* (Phrack 49, 1996) & Adam Shostack — *Threat Modeling: Designing for Security* (Wiley, 2014).
