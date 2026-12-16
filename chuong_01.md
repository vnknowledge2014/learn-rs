# Chương 01: Máy tính hoạt động thế nào? CPU, RAM và Ngôn ngữ máy (How Computers Work: CPU, RAM, Bits & Bytes)

## Giới thiệu & Mục tiêu học tập

Chào mừng bạn bắt đầu hành trình **Rust 2024**. Rất nhiều người học lập trình gặp khó khăn ở [Chương 06](./chuong_06.md)–[Chương 08](./chuong_08.md) (Ownership, Borrowing, Lifetimes) không phải vì cú pháp Rust phức tạp, mà vì họ chưa từng nhìn thẳng xuống **phần cứng bên dưới**. Một dịch vụ web cắt nhầm lát chuỗi `&s[..100]` đúng giữa ký tự tiếng Việt `'ệ'` hay emoji `'🦀'` có thể làm sập tiến trình lúc chạy thực tế; một struct sắp trường thiếu tính toán có thể nhân đôi số lần đợi RAM (*cache miss*) khiến hệ thống chậm đi hàng chục lần.

Rust được sinh ra để trao cho bạn quyền kiểm soát trực tiếp bộ nhớ phần cứng ngang tầm C và C++, **nhưng không trả giá bằng lỗi tràn bộ đệm hay con trỏ treo lúc chạy**. Hiểu rõ kiến trúc phần cứng ở ngay Chương 01 giúp bạn đọc mọi khái niệm ở [Chương 02](./chuong_02.md), [Chương 03](./chuong_03.md), [Chương 05](./chuong_05.md) và bảng thuật ngữ [GLOSSARY.md](./GLOSSARY.md) như thấy bản thiết kế X-quang của chương trình.

Mục tiêu học tập của chương này:
- Hiểu rõ phân tầng phần cứng CPU, bộ nhớ đệm L1–L3, RAM và ổ cứng.
- Phân biệt sự khác nhau giữa bit, byte, bù 2 (`i8`/`u8`) và thứ tự byte Endianness.
- Giải phẫu biểu diễn số thực IEEE 754 `f64` và mã hóa chuỗi UTF-8 đa byte.
- Đo kích thước thật, căn chỉnh bộ nhớ và khả năng tự sắp xếp trường của Rust.
- Chạy thành thạo dự án đầu tiên bằng Cargo và nhận diện lỗi `rustc` căn bản.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Hãy hình dung một **căn bếp công nghiệp tốc độ cao**, nơi mỗi thiết bị tương ứng chính xác với một tầng phần cứng của máy tính hiện đại:

```
┌────────────────────────────────────────────────────────────────────────────┐
│                  PHÂN TẦNG TỐC ĐỘ PHẦN CỨNG TRONG 1 NHỊP THỜI GIAN         │
├────────────────────────────────────────────────────────────────────────────┤
│  Bàn tay đầu bếp (CPU Registers)       │  ~0.3 ns · vài chục đến trăm byte │
│  Thớt ngay trước mặt (Cache L1/L2/L3)  │  1–15 ns · vài chục KB tới vài MB │
│  Tủ lạnh cạnh bếp (RAM)                │  60–100 ns · 8 GB – 128 GB        │
│  Kho đông lạnh cuối phố (NVMe SSD)     │  20.000–100.000 ns · TB dữ liệu   │
└────────────────────────────────────────┴───────────────────────────────────┘
```

- **CPU là đầu bếp**: Mọi phép cộng, trừ, so sánh đều chỉ diễn ra **trên bàn tay đầu bếp** (Thanh ghi — *Registers*). Dù tủ lạnh (RAM) chứa hàng tỷ nguyên liệu, đầu bếp vẫn phải bưng từng khay lên thớt (Cache L1/L2/L3) mới chế biến được. Nếu bạn bày nguyên liệu lộn xộn với hàng đống khe trống vô ích, một lần bưng khay (1 **Cache Line** = `64` byte) chỉ chứa được nửa số nguyên liệu — đầu bếp phải chạy tới tủ lạnh gấp đôi số lần!
- **RAM là dãy hộp đánh số tuần tự (Byte-Addressable)**: Mỗi hộp có kích thước cố định `1 byte = 8 bit` (8 công tắc `0`/`1`) và mang một địa chỉ duy nhất `0x0000`, `0x0001`, `0x0002`… Tủ lạnh không hề biết hộp số 100 đang chứa chữ cái `'A'`, số nguyên `65` hay một phần của pixel màu đỏ — **chỉ có kiểu dữ liệu của Rust mới quyết định cách đọc dãy công tắc đó**.
- **Nhân viên đọc chuỗi UTF-8 theo thẻ độ dài**: Khác với bảng chữ cái ASCII cũ (mỗi ký tự = 1 tờ giấy 1 byte), văn bản hiện đại trên Internet có hàng trăm nghìn ký tự từ tiếng Việt có dấu đến emoji `🦀`. UTF-8 dán lên byte đầu tiên số hiệu độ dài (`1`, `2`, `3` hay `4` byte) để khi đọc từ trái qua phải, CPU biết ngay phải gom mấy hộp RAM liên tiếp cho một chữ cái.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Kiến trúc Von Neumann, Chu kỳ CPU & Thang đo Độ trễ Phần cứng

Mọi máy tính phổ thông ngày nay (x86-64, Apple Silicon ARM64, RISC-V và cả máy ảo WebAssembly trong trình duyệt) đều xoay quanh vòng lặp 3 bước **Fetch – Decode – Execute**:

```
   ┌──────────────┐     1. Fetch      ┌────────────────────────────────┐
   │  Bộ nhớ RAM  │ ────────────────► │ CPU Control Unit + Thanh ghi   │
   │  (Địa chỉ 0  │ ◄──────────────── │  - Đọc mã lệnh từ địa chỉ PC   │
   │   tới 2^N-1) │   3. Writeback    │  - Giải mã (Decode) & Thực thi │
   └──────────────┘                   │    phép toán trên ALU          │
          ▲                           └────────────────────────────────┘
          │ Cache Line 64 byte (L1/L2/L3)
          ▼
   Đừng bắt CPU đợi RAM: chênh lệch tốc độ giữa L1 (~1 ns) và RAM (~80 ns)
   tương đương sự khác biệt giữa 1 giây và hơn 1 phút ngoài đời thực!
```

Tại sao điều này quyết định cách viết mã Rust của bạn?
1. **CPU không bao giờ nạp lẻ `1` byte từ RAM**: Khi bạn đọc một biến `u8` tại địa chỉ `0x1000`, bộ điều khiển bộ nhớ kéo nguyên một khối **64 byte** liên tiếp (`0x1000..0x1040`) lên đường truyền vào L1/L2 Cache. Nếu 100 phần tử `struct` của bạn được xếp khít cạnh nhau trong một `Vec<T>` liên tục (thay vì rải rác từng con trỏ như danh sách liên kết), CPU tận dụng trọn vẹn băng thông Cache Line — nhanh hơn gấp **5–20 lần** ở tác vụ duyệt mảng thực tế.
2. **Mã nguồn Rust không chạy trực tiếp bằng thông dịch**: Python hay JavaScript cần một chương trình thông dịch hoặc máy ảo JIT chạy song song để đọc từng dòng lệnh lúc thực thi. Trình biên dịch `rustc` (cùng hạ tầng LLVM) dịch thẳng mã Rust thành **mã máy nhị phân gốc** (*native machine code*). Mọi tên biến, kiểm tra kiểu, kiểm tra sở hữu đều đã hoàn tất **lúc biên dịch** (*compile-time*); tệp thực thi chạy thẳng trên thanh ghi CPU với **chi phí bằng 0 cho các lớp trừu tượng an toàn** (*zero-cost abstractions*).

#### Dấu vết thực thi từng bước (CPU Fetch – Decode – Execute Trace)

Hãy theo dõi điều gì diễn ra trên CPU khi thực thi biểu thức cộng hai biến 8-bit `let total: u8 = 65 + 1;`:

| Bước chu kỳ | Thanh ghi `PC` | Lệnh CPU đang giải mã | Thanh ghi `R1` / `R2` | Kết quả & trạng thái bộ nhớ |
|---|---|---|---|---|
| **T1 (Fetch)** | `0x1000` | Nạp mã lệnh `MOV R1, 65` | `R1 = ?`, `R2 = ?` | Nạp hằng số `0x41` (`0100_0001`) vào thanh ghi |
| **T2 (Load)** | `0x1004` | Nạp mã lệnh `MOV R2, 1` | `R1 = 65`, `R2 = ?` | Nạp hằng số `0x01` (`0000_0001`) từ luồng lệnh |
| **T3 (ALU Add)** | `0x1008` | Thực thi `ADD R1, R2` | `R1 = 66`, `R2 = 1` | Bộ cộng nhị phân tính `0100_0010` (`'B'`), kiểm tra cờ tràn `OF` |
| **T4 (Writeback)** | `0x100C` | Ghi vào khung Stack nếu cần | `R1 = 66` (`0x42`) | Ghi xuống Cache L1 ở địa chỉ ngăn xếp của biến `total` |

Ở góc nhìn phần cứng, biến `total` hoàn toàn không mang tên gọi `"total"` trong mã máy. Tên biến chỉ tồn tại ở giai đoạn biên dịch để `rustc` xác định chính xác kích thước `1` byte, địa chỉ tương đối trên Stack và kiểu diễn giải `u8` không dấu.

<details>
<summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Giả sử bạn có mảng `Vec<UnpackedHeader>` gồm `100` phần tử (`24` byte/phần tử) và `Vec<RustAutoHeader>` gồm `100` phần tử (`16` byte/phần tử). Trước khi đọc lời giải, hãy nhẩm xem CPU phải kéo bao nhiêu đường truyền Cache Line `64` byte từ RAM để quét hết cả hai mảng?

- **Phân tích**: Với `UnpackedHeader` (`24` byte), một Cache Line `64` byte chỉ chứa được `64 / 24 = 2` phần tử hoàn chỉnh (lãng phí `16` byte cuối dòng nếu đọc từng phần tử rời hoặc kéo `ceil(2400 / 64) = 38` dòng liên tiếp); hàm `cache_line_fit_report(24, 100)` trả về `(2, 50)` dòng tính theo nhịp đóng gói gọn.
- Với `RustAutoHeader` (`16` byte), đúng **`4` phần tử** vừa khít `1` Cache Line (`4 * 16 = 64`), chỉ cần **`25` Cache Line** để nạp trọn `100` bản ghi. Giảm `8` byte padding không chỉ tiết kiệm `33%` RAM mà còn giảm một nửa áp lực lên băng thông L1/RAM khi dữ liệu không còn chia chéo ranh giới Cache Line.
</details>

### 2. Bit, Byte và Bù 2 (*Two's Complement*)

Đơn vị lưu trữ nhỏ nhất là **bit** (`0` hoặc `1`). CPU nhóm **8 bit** thành **1 byte**, biểu diễn được $2^8 = 256$ trạng thái từ `0000_0000` (`0`) tới `1111_1111` (`255`).

Khi cần biểu diễn cả số âm và số dương bằng 8 công tắc giống hệt nhau, ngành kỹ thuật máy tính chọn chuẩn **Bù 2 (Two's Complement)** vì phép cộng phần cứng dùng **chung một mạch điện** cho cả `u8` lẫn `i8`:
- Bit cao nhất (MSB — *Most Significant Bit*, trọng số $2^7$) đóng vai trò trọng số **âm** ($-128$) trong kiểu có dấu `i8`, và trọng số **dương** ($+128$) trong kiểu không dấu `u8`.
- Do đó, mẫu bit `1111_1111` có hai giá trị tùy cách diễn giải kiểu dữ liệu:
  - Dưới kiểu `u8`: $128 + 64 + 32 + 16 + 8 + 4 + 2 + 1 = 255$.
  - Dưới kiểu `i8`: $-128 + 64 + 32 + 16 + 8 + 4 + 2 + 1 = -1$.
- Điểm vượt trội của Bù 2: chỉ có **duy nhất một số 0** (`0000_0000`), dải `i8` đối xứng lệch 1 là $[-128, 127]$, và phép lấy số đối `-x` tương đương `!x + 1` (đảo toàn bộ bit rồi cộng 1).

| Mẫu nhị phân (`u8` / `i8`) | Hệ thập lục phân | Giá trị `u8` | Giá trị `i8` (Bù 2) | Ý nghĩa thường gặp |
|---|---|---|---|---|
| `0000_0000` | `0x00` | `0` | `0` | Không bit nào bật; ký tự NUL |
| `0100_0001` | `0x41` | `65` | `65` | Ký tự `'A'` trong ASCII & UTF-8 |
| `0111_1111` | `0x7F` | `127` | `127` | Giá trị dương lớn nhất của `i8` |
| `1000_0000` | `0x80` | `128` | `-128` | `i8::MIN`; chỉ bật bit MSB |
| `1111_1111` | `0xFF` | `255` | `-1` | `u8::MAX`; toàn bộ 8 bit đều là `1` |

> **Tại sao C/C++ hay dính lỗi tràn số âm thầm còn Rust thì không?** Ở chế độ phát triển (`cargo run` / `cargo test`), Rust tự động chèn kiểm tra tràn số nguyên và dừng ngay (*panic*) khi phép cộng vượt quá `i8::MAX` hoặc `u8::MAX` — tránh dữ liệu sai âm thầm. Khi cần hành vi quay vòng theo phần cứng một cách tường minh, Rust cung cấp `.wrapping_add()`, `.saturating_add()` hoặc `.checked_add()` (trả về `Option`).

### 3. Thứ tự Byte trong RAM: *Little-Endian* vs *Big-Endian*

Một số nguyên 32-bit `u32 = 0x1234_5678` chiếm `4` byte liên tiếp trong RAM (`0x12`, `0x34`, `0x56`, `0x78`). Phần cứng lưu 4 byte này theo thứ tự nào?

| Địa chỉ RAM tương đối | Little-Endian (`to_le_bytes`) — x86-64, ARM64 | Big-Endian (`to_be_bytes`) — Giao thức mạng TCP/IP |
|---|---|---|
| `offset +0` (địa chỉ thấp) | `0x78` (byte trọng số thấp nhất LSB) | `0x12` (byte trọng số cao nhất MSB) |
| `offset +1` | `0x56` | `0x34` |
| `offset +2` | `0x34` | `0x56` |
| `offset +3` (địa chỉ cao) | `0x12` (byte trọng số cao nhất MSB) | `0x78` (byte trọng số thấp nhất LSB) |

Khi đọc bộ nhớ thô từ mạng internet (RFC quy định **Network Byte Order = Big-Endian**) trên CPU laptop x86-64/Apple Silicon (**Little-Endian**), nếu không gọi `u32::from_be_bytes(...)`, chương trình sẽ đọc đảo ngược toàn bộ số cổng hay độ dài gói tin! Trong Rust, hai phương thức `.to_le_bytes()` và `.to_be_bytes()` biến việc chuyển đổi Endianness thành rõ ràng và bất biến theo kiến trúc.

### 4. Giải phẫu Số Thực IEEE 754 `f64` — Vì sao `0.1 + 0.2 != 0.3`?

Chuẩn **IEEE 754 `binary64`** (`f64` trong Rust) chia `64` bit thành 3 vùng theo công thức:

$$(-1)^{\text{sign}} \times \left(1 + \frac{\text{mantissa}}{2^{52}}\right) \times 2^{\text{exponent} - 1023}$$

- **1 bit dấu** (*sign*, bit 63): `0` là dương, `1` là âm.
- **11 bit số mũ** (*exponent*, bit 62..52): cộng độ lệch *bias* $1023$ để chứa cả số rất lớn ($2^{+1023}$) lẫn rất nhỏ ($2^{-1022}$).
- **52 bit phần định trị** (*mantissa / fraction*, bit 51..0): biểu diễn các phân số dạng $k / 2^m$.

Vì hệ nhị phân chỉ biểu diễn **chính xác hữu hạn** các phân số có mẫu là lũy thừa của `2` (như $0.5 = 2^{-1}$, $0.25 = 2^{-2}$), cả `0.1` ($1/10$) lẫn `0.2` ($1/5$) đều biến thành chuỗi bit **vô hạn tuần hoàn** trong nhị phân (`0.0001100110011..._2`). Khi làm tròn vào `52` bit của `f64` rồi cộng hai số đã làm tròn lại, kết quả lệch đúng **1 ULP** (*Unit in the Last Place*, bit cuối cùng) so với giá trị `0.3` làm tròn trực tiếp:
- `0.1 + 0.2` ra hex `0x3FD3_3333_3333_3334` ($\approx 0.30000000000000004$)
- `0.3` ra hex `0x3FD3_3333_3333_3333` ($\approx 0.29999999999999999$)

**Bài học kỹ thuật tối quan trọng**: Không bao giờ lưu tiền tệ hay đếm token thanh toán bằng `f64` rồi so sánh `total == 0.30`! Hãy luôn dùng số nguyên nhỏ nhất không dấu/có dấu (`u64` đồng, cent, hay `u128` nanodollar) như chuẩn sản xuất.

<details>
<summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Trong RAM đang có đúng 1 byte `0b1000_0000` (`0x80`). Lệnh `let x: i8 = i8::from_be_bytes([0x80]);` và `let y: u8 = 0x80;` cho ra giá trị nào khi in ra màn hình, và nếu cộng thêm `1` theo `wrapping_add(1)` thì chuyện gì xảy ra?

- **Phân tích**: `y` mang giá trị **`128`** vì bit cao nhất đóng vai trò $+128$. Ngược lại, `x` mang giá trị **`-128`** (`i8::MIN`) vì theo Bù 2 bit cao nhất mang trọng số $-128$.
- Khi gọi `y.wrapping_add(1)`, kết quả là `129` (`0b1000_0001`). Khi gọi `x.wrapping_add(1)`, cùng mẫu bit `0b1000_0001` đó đại diện cho $-128 + 1 = -127$. Phần cứng CPU không cần biết đó là `u8` hay `i8` đối với phép cộng nhị phân cơ bản; chính kiểu dữ liệu của Rust quyết định quy tắc kiểm tra tràn và in kết quả.
</details>

### 5. Chuỗi UTF-8 trong Bộ nhớ (`&str` và `String`)

Một lầm tưởng phổ biến từ Python hoặc JavaScript là xem độ dài chuỗi là "số ký tự". Trong Rust, mọi `&str` và `String` được **đảm bảo lúc biên dịch và runtime luôn chứa chuỗi byte UTF-8 hợp lệ**:
- Ký tự ASCII (`'V'`, `'i'`, `'t'`): chiếm **1 byte** mỗi chữ.
- Ký tự tiếng Việt có dấu kết hợp như `'ệ'` (`U+1EC7`): chiếm **3 byte** (`0xE1 0xBB 0x87`).
- Emoji như `'🦀'` (`U+1F980`): chiếm **4 byte** (`0xF0 0x9F 0xA6 0x80`).

Do đó `"Việt🦀".len()` trả về **`10` byte**, trong khi `"Việt🦀".chars().count()` trả về **`5` ký tự Unicode**! Nếu bạn cố cắt lát byte giữa chừng như `&s[..3]`, lát cắt rơi thẳng vào **nửa trong 3 byte của `'ệ'`** — Rust chủ động **panic** để ngăn sinh ra chuỗi UTF-8 hỏng hóc (khác hẳn C/C++ cắt đứt ký tự tạo lỗi *mojibake* hoặc lỗi bảo mật).

<details>
<summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Với chuỗi `let s = "Việt🦀";`, chữ `'V'` chiếm 1 byte (index `0..1`), `'i'` chiếm 1 byte (`1..2`), `'ệ'` chiếm 3 byte (`2..5`), `'t'` chiếm 1 byte (`5..6`), và `'🦀'` chiếm 4 byte (`6..10`). Điều gì xảy ra nếu viết `&s[..4]` thay vì gọi `safe_utf8_prefix(s, 4)`?

- **Phân tích**: Vị trí byte thứ `4` nằm ở giữa 3 byte mã hóa ký tự `'ệ'` (`2..5`), nên `s.is_char_boundary(4)` là `false`. Biểu thức `&s[..4]` lập tức gây **panic** ngay tại runtime (`byte index 4 is not a char boundary; it is inside 'ệ'`) để bảo vệ bất biến UTF-8 hợp lệ của kiểu `&str`.
- Hàm `safe_utf8_prefix("Việt🦀", 4)` trong `ch01` lùi con trỏ cắt về `boundary = 2` (vị trí `is_char_boundary` hợp lệ gần nhất không vượt quá `4`) và trả về an toàn `"Vi"`.
</details>

### 7. Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

Để thấy rõ sự khác biệt triết lý thiết kế ở tầng phần cứng và kiểu dữ liệu, hãy đối chiếu `C/C++`, `Python/JavaScript` và `Rust 2024`:

| Khía cạnh kỹ thuật | `C / C++` | `Python / JavaScript` | `Rust 2024` |
|---|---|---|---|
| **Biên dịch & Thực thi** | Biên dịch AOT ra mã máy trực tiếp | Thông dịch / Bytecode + JIT + Garbage Collector | Biên dịch AOT qua LLVM ra mã máy gốc, **không GC** |
| **Tràn số nguyên (`u8`, `i32`)** | Tràn số có dấu là **Undefined Behavior** | Python: `int` vô hạn (Heap); JS: ép về `f64` (`Number`) | Debug: **panic** rõ ràng; Release: Bù 2 hoặc `checked_*`/`wrapping_*` |
| **Ép kiểu rộng/dấu** | Ngầm chuyển `u8`/`i8`, dễ lọt bit âm thầm | Động hoặc ép ngầm (`"5" + 1`) | **Cấm ép kiểu ngầm**; bắt buộc `From`, `TryFrom` hoặc `as` tường minh |
| **Chuỗi & Unicode** | Mảng byte trần `char*`, dễ cắt hỏng UTF-8 | Lưu UTF-16 (JS) hoặc nội bộ đa bảng (Python) | Mọi `&str`/`String` **bắt buộc UTF-8 chuẩn**, `char` là 4 byte Unicode |
| **Bố cục `struct`** | Giữ nguyên thứ tự trường lập trình viên khai báo | Đóng gói trong object Heap kèm vtable/dict | Tự sắp xếp trường giảm padding (`#[repr(Rust)]`); hỗ trợ `#[repr(C)]` cho FFI |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Lưu tiền tệ bằng số thực `f64` vs số nguyên đơn vị nhỏ nhất**:
   - ❌ **Đối mẫu**: Lưu `let total: f64 = 0.1 + 0.2;` rồi kiểm tra `if total == 0.3 { ... }` -> **Thất bại do lệch 1 ULP IEEE 754**.
   - ✅ **Chuẩn mực**: Dùng đơn vị nhỏ nhất bằng số nguyên (`u64` đồng/cents hoặc `u128` nanodollars) để phép cộng trừ hoàn toàn chính xác tuyệt đối trên ALU.
2. **Cắt lát `&s[..limit]` trực tiếp theo số byte vs kiểm tra `is_char_boundary`**:
   - ❌ **Đối mẫu**: `&user_bio[..20]` để cắt tóm tắt -> dễ panic giữa ký tự tiếng Việt hoặc emoji đa byte.
   - ✅ **Chuẩn mực**: Dùng vòng lặp lùi `is_char_boundary` (như `safe_utf8_prefix` trong `ch01`) hoặc `.floor_char_boundary` / duyệt `.char_indices()`.
3. **Gắn `#[repr(C)]` theo thói quen cho mọi `struct` nội bộ**:
   - ❌ **Đối mẫu**: Gắn `#[repr(C)]` tràn lan khi không gọi thư viện C khiến cấu trúc giữ nguyên các khoảng padding vô ích (`24` byte thay vì `16` byte).
   - ✅ **Chuẩn mực**: Giữ bố cục mặc định `#[repr(Rust)]` cho dữ liệu nội bộ để trình biên dịch tự nén padding, chỉ dùng `#[repr(C)]` tại biên FFI hoặc giao thức nhị phân cố định.

### 6. Căn chỉnh Bộ nhớ (*Alignment*), Đệm (*Padding*) và `#[repr(C)]` vs `#[repr(Rust)]`

CPU đọc ghi dữ liệu 64-bit (`u64`, `align = 8`) hiệu quả nhất khi địa chỉ RAM của biến **chia hết cho `8`** (*aligned*). Nếu bạn khai báo một `struct` chuẩn C (`#[repr(C)]`, trình biên dịch bị **cấm** đổi chỗ các trường):

```text
#[repr(C)] struct UnpackedHeader { tag: u8, sequence: u64, flags: u8 } -> 24 byte!
Byte: | 0   | 1..7 (7B PADDING) | 8..15 (sequence: u64) | 16    | 17..23 (7B PADDING) |
      └ tag ┘                   └───────── 8B ──────────┘ flags ┘   (lãng phí 14/24 byte!)

#[repr(Rust)] struct RustAutoHeader { tag: u8, sequence: u64, flags: u8 } -> 16 byte!
Byte: | 0..7 (sequence: u64)    | 8   | 9     | 10..15 (6B PADDING) |
      └───────── 8B ────────────┘ tag ┘ flags ┘  (tiết kiệm 8 byte/bản ghi!)
```

- Với `#[repr(C)]` đặt trường xấu, mỗi gói tin tốn **`24` byte**, chỉ nhét vừa **`2` bản ghi** vào một Cache Line `64` byte.
- Với bố cục mặc định của Rust (`#[repr(Rust)]`), trình biên dịch **tự động sắp xếp lại** các trường lớn lên trước để giảm kích thước xuống **`16` byte** — nhét khít **`4` bản ghi** vào cùng `64` byte Cache Line (tăng **gấp đôi** mật độ bộ nhớ đệm L1, giảm 33% RAM cho hàng triệu bản ghi)!

### 8. Bản đồ Không gian Bộ nhớ (*Stack* vs *Heap*) & Đường ống Biên dịch `rustc`

Mỗi khi hệ điều hành nạp một chương trình Rust đã biên dịch vào RAM, tiến trình không nhận một vùng nhớ hỗn độn duy nhất, mà được phân hoạch rõ ràng thành các phân vùng chuyên biệt:

1. **Vùng Mã lệnh (*Code / Text Segment*)**: Chứa chuỗi mã máy nhị phân mà CPU đọc trong pha *Fetch*. Vùng này được phần cứng MMU gắn cờ **chỉ đọc và được phép thực thi** (*Read + Execute*), ngăn mọi nỗ lực tự ghi đè lệnh.
2. **Vùng Dữ liệu Tĩnh (*RODATA / Static*)**: Lưu các chuỗi hằng như `"Việt🦀"`, bảng hằng số và thông điệp lỗi bất biến suốt thời gian chạy chương trình. Khi bạn viết `let s: &str = "Việt🦀";`, biến trên ngăn xếp chỉ giữ một con trỏ tới vùng RODATA kèm độ dài `10` byte chứ không cấp phát thêm bộ nhớ động.
3. **Ngăn xếp (*Stack*)**: Vùng bộ nhớ dạng chồng đĩa LIFO (*Last-In, First-Out*) gắn liền với con trỏ thanh ghi `SP` (*Stack Pointer*). Mọi biến cục bộ có kích thước biết chắc lúc biên dịch — như `u8`, `i8`, `u32`, `f64`, hay struct `RustAutoHeader` (`16` byte) — đều nằm trên Stack. Việc cấp phát hay thu hồi toàn bộ khung hàm chỉ tốn **một lệnh cộng/trừ con trỏ thanh ghi CPU** (dưới `1` nano-giây) và dữ liệu luôn nằm sát nhau trên Cache Line. Nhược điểm duy nhất là dung lượng Stack giới hạn (thường `2`–`8` MB mỗi luồng) và mọi biến phải biết trước kích thước cố định.
4. **Đống (*Heap*)**: Vùng bộ nhớ rộng lớn theo đơn vị gigabyte, dùng cho dữ liệu có kích thước thay đổi lúc chạy như `String`, `Vec<Utf8GlyphReport>` trong hàm `inspect_utf8` hay cây tìm kiếm lớn. Khi mở rộng một `Vec`, bộ cấp phát bộ nhớ của hệ điều hành phải tìm khối RAM trống phù hợp, ghi sổ quản lý và trả về con trỏ. Chương 06 và 07 sẽ giải thích cách Rust dùng hệ thống **Sở hữu (Ownership)** để tự động giải phóng bộ nhớ Heap đúng lúc biến rời tầm vực mà không cần bộ thu gom rác (*Garbage Collector*).

Để biến toàn bộ các quy tắc an toàn bộ nhớ này thành mã máy sạch không mất chi phí lúc chạy, trình biên dịch `rustc` dẫn mã nguồn đi qua đường ống bốn tầng: **Source `.rs` → AST** (*Cây cú pháp trừu tượng sau khi mở rộng macro*) **→ HIR** (*Khử đường cú pháp về cấu trúc lõi*) **→ MIR** (*Biểu diễn trung gian dạng đồ thị luồng điều khiển, nơi Borrow Checker chứng minh mọi tham chiếu và vòng đời đều hợp lệ*) **→ LLVM IR → Mã máy đích** (x86-64, ARM64 hoặc `wasm32-wasip1` chạy thẳng trong trình duyệt). Nhờ toàn bộ lớp kiểm tra toán học nằm trọn ở tầng MIR lúc biên dịch, tệp thực thi cuối cùng hoàn toàn không gánh thêm thẻ theo dõi kiểu hay bộ đếm tham chiếu dư thừa lúc CPU chạy từng chu kỳ lệnh.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Thay vì chỉ đọc lý thuyết, hãy thực hành 5 thí nghiệm tăng dần sau (mỗi đoạn mã độc lập và chạy ngay được trên WASM Lab hoặc bằng `cargo run -p ch01`).

### Thí nghiệm 1: Khởi đầu từ Bit, Chú thích kiểu & `println!`

```rust
fn main() {
    let ascii_a: u8 = 0b0100_0001; // Dấu gạch dưới `_` giúp đọc nhị phân theo từng nibble 4 bit
    let hex_a: u8 = 0x41;
    assert_eq!(ascii_a, hex_a);

    println!("Ký tự ASCII cho byte {} là '{}'", ascii_a, ascii_a as char);
    println!("Biểu diễn nhị phân 8 bit đủ số 0 ở đầu: {:08b}", ascii_a);
}
```

### Thí nghiệm 2: Hai góc nhìn `u8` / `i8` (Bù 2) và Thứ tự Byte Endianness

```rust
fn main() {
    let raw_byte: u8 = 0b1111_1111;
    let signed_view: i8 = i8::from_be_bytes([raw_byte]);

    println!("Cùng mẫu {:08b}: u8 = {}, i8 (Bù 2) = {}", raw_byte, raw_byte, signed_view);
    assert_eq!(signed_view, -1);

    let net_port: u32 = 0x1234_5678;
    println!("0x{:08X} trong RAM x86/ARM (LE): {:02X?}", net_port, net_port.to_le_bytes());
    println!("0x{:08X} trên gói mạng (BE)    : {:02X?}", net_port, net_port.to_be_bytes());
}
```

### Thí nghiệm 3: Soi bit IEEE 754 `f64` bằng `.to_bits()` — Chứng minh `0.1 + 0.2 != 0.3`

```rust
fn main() {
    let a = 0.1_f64;
    let b = 0.2_f64;
    let sum = a + b;
    let exact = 0.3_f64;

    println!("0.1 + 0.2 = {:.17} (bits: 0x{:016X})", sum, sum.to_bits());
    println!("0.3       = {:.17} (bits: 0x{:016X})", exact, exact.to_bits());
    assert_ne!(sum, exact);
    assert_eq!(sum.to_bits() - exact.to_bits(), 1); // Sai lệch đúng 1 ULP!

    // Giải pháp chuẩn FinOps: tính bằng số nguyên cent (hoặc nanodollar)
    let cents: u64 = 10 + 20;
    assert_eq!(cents, 30);
}
```

### Thí nghiệm 4: Đo chuỗi UTF-8 Đa byte và Biến Tiếng Việt

```rust
fn main() {
    let text = "Việt🦀";
    println!("\"{}\" chiếm {} byte trong RAM, gồm {} ký tự Unicode.", text, text.len(), text.chars().count());

    for (idx, ch) in text.char_indices() {
        println!("  byte_offset={:>2} | '{}' -> {} byte UTF-8", idx, ch, ch.len_utf8());
    }

    // Lát cắt an toàn theo ranh giới ký tự (dừng ở hết chữ 'V' + 'i' + 'ệ' = 5 byte)
    let safe_prefix = &text[..5];
    assert_eq!(safe_prefix, "Việ");
}
```

### Thí nghiệm 5: Đo kích thước thật `#[repr(C)]` vs `#[repr(Rust)]`

```rust
use std::mem::{align_of, size_of};

#[repr(C)]
struct UnpackedHeader {
    tag: u8,
    sequence: u64,
    flags: u8,
}

struct RustAutoHeader {
    tag: u8,
    sequence: u64,
    flags: u8,
}

fn main() {
    let u = UnpackedHeader { tag: 1, sequence: 9001, flags: 0x0F };
    let r = RustAutoHeader { tag: 1, sequence: 9001, flags: 0x0F };
    println!("UnpackedHeader (C)   : {} bytes (align {}) [tag={}, seq={}, flags={}]",
        size_of::<UnpackedHeader>(), align_of::<UnpackedHeader>(), u.tag, u.sequence, u.flags);
    println!("RustAutoHeader (Rust): {} bytes (align {}) [tag={}, seq={}, flags={}]",
        size_of::<RustAutoHeader>(), align_of::<RustAutoHeader>(), r.tag, r.sequence, r.flags);
    assert_eq!(size_of::<UnpackedHeader>(), 24);
    assert_eq!(size_of::<RustAutoHeader>(), 16);
}
```

> **Mã nguồn chuẩn thực hành đầy đủ (`code/ch01/src/main.rs`)**: Toàn bộ hàm giải phẫu bit/byte, Bù 2, Endianness, IEEE 754, UTF-8 và layout `offset_of!` kèm `18` unit tests đã được cài đặt hoàn chỉnh trong crate `ch01`. Chạy `cd code && cargo run -p ch01` và `cd code && cargo test -p ch01` để kiểm chứng toàn bộ.

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Khi mới làm quen với `rustc` và kiểu dữ liệu cấp phần cứng, bạn sẽ chạm mặt 4 lỗi nền tảng sau. Hãy coi bộ kiểm tra kiểu của `rustc` là người cộng tác khó tính giúp bạn tránh lỗi ngớ ngẩn ở runtime:

| Mã lỗi | Thông báo mẫu từ trình biên dịch | Nguyên nhân cốt lõi | Cách khắc phục nhanh |
|---|---|---|---|
| **E0425** | `cannot find value '...' in this scope` | Quên khai báo biến bằng `let` hoặc gõ sai chính tả tên biến (ví dụ `bytes` vs `byte`). | Kiểm tra chính tả hoặc thêm `let` trước tên biến; chú ý tầm vực `{ ... }`. |
| **E0423** | `expected function, found macro 'println'` | Quên dấu chấm than `!` sau tên macro như `println`, `assert_eq`, `format`. | Thêm dấu `!`: `println!("...")`, `format!("...")`, `assert_eq!(...)`. |
| **E0308** | `mismatched types: expected 'u8', found 'i8'` | Rust **không ép kiểu ngầm** giữa hai độ rộng hoặc dấu khác nhau (`u8` không tự biến thành `u32` hay `i8`). | Chuyển đổi tường minh bằng `u32::from(byte)` (an toàn không mất bit) hoặc `i8::from_be_bytes([byte])`. |
| **E0600** | `cannot apply unary operator '-' to type 'u8'` | Đặt dấu trừ `-` trước kiểu số không dấu (`u8`, `u32`, `usize`) hoặc hằng chưa định kiểu buộc làm `u8`. | Đổi kiểu đích sang số có dấu (`i8`, `i32`, `isize`) trước khi lấy số âm. |

### Thử nghiệm cố tình sai (`❌` — Không biên dịch được)

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (dùng `rust,ignore` để giải thích lỗi thực tế):
fn broken_primitives() {
    let a: u8 = 200;
    let b: i8 = a;            // error[E0308]: mismatched types: expected `i8`, found `u8`
    let neg: u8 = -1;         // error[E0600]: cannot apply unary operator `-` to type `u8`
    println("sum = {}", a);   // error[E0423]: expected function, found macro `println`
}
```

**Tại sao Rust từ chối cả 3 dòng trên?** Trong C, `char c = 200;` hoặc `unsigned x = -1;` biên dịch âm thầm thành `-56` hay `4294967295` rồi sinh lỗi bảo mật tràn bộ nhớ hàng năm sau đó. Rust bắt buộc bạn chọn tường minh `i8::from_be_bytes([a])` (khi thực sự muốn đọc lại mẫu bit) hoặc `wrapping_sub` / kiểu có dấu `i16`.

Đầu ra chẩn đoán thực tế của `rustc` khi gặp các dòng lỗi trên thể hiện rõ vị trí và gợi ý sửa trực tiếp:

```text
error[E0308]: mismatched types
 --> src/main.rs:4:19
  |
4 |     let b: i8 = a;
  |            --   ^ expected `i8`, found `u8`
  |            |
  |            expected due to this
help: you can convert a `u8` to an `i8` and panic if the converted value doesn't fit
  |
4 |     let b: i8 = a.try_into().unwrap();
  |                  ++++++++++++++++++++

error[E0600]: cannot apply unary operator `-` to type `u8`
 --> src/main.rs:5:19
  |
5 |     let neg: u8 = -1;
  |                   ^^ cannot apply unary operator `-` to type `u8`
  |
  = note: unsigned values cannot be negated
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ
1. **Phần cứng ưu tiên bộ nhớ liền kề**: Mọi dữ liệu từ RAM lên L1 Cache đi theo từng dải **64 byte** (*Cache Line*); đóng gói dữ liệu gọn gàng giúp tránh giật lag truy cập RAM.
2. **Cùng một dãy bit, nhiều cách hiểu**: `0b1111_1111` là `255` khi nhìn qua kiểu `u8`, và là `-1` theo quy ước Bù 2 qua kiểu `i8`.
3. **Không bao giờ bỏ qua Endianness và `f64`**: Giao thức mạng dùng **Big-Endian** còn CPU phổ thông dùng **Little-Endian**; số `f64` không biểu diễn chính xác `0.1 + 0.2 == 0.3`.
4. **Chuỗi Rust luôn là UTF-8 chuẩn**: Độ dài byte (`.len()`) khác với số ký tự (`.chars().count()`), giúp loại bỏ lỗi cắt rách ký tự tiếng Việt đa byte.
5. **Rust tự động tối ưu Alignment**: Không cần thuộc tính `#[repr(C)]` trừ khi giao tiếp FFI, `rustc` tự sắp lại thứ tự trường để cắt bỏ padding thừa.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Đóng gói & Giải nén 2 Nibble 4-bit vào 1 Byte)**:
   Viết hàm `pack_nibbles(high: u8, low: u8) -> Result<u8, String>` nhận hai giá trị `0..=15` rồi ghép `high` vào 4 bit cao, `low` vào 4 bit thấp thành `1` byte duy nhất, và hàm `unpack_nibbles(byte: u8) -> (u8, u8)` tách ngược lại. Kiểm chứng kết hợp với `format_bits_u8` của `ch01`.

2. **Bài tập 2 (Giải mã Màu 16-bit `RGB565` đóng gói bit)**:
   Màn hình nhúng thường nén mỗi điểm ảnh vào `1` biến `u16`: **5 bit Red** (bit `15..=11`), **6 bit Green** (bit `10..=5`), **5 bit Blue** (bit `4..=0`). Viết hàm `decode_rgb565(pixel: u16) -> (u8, u8, u8)` tách 3 kênh màu và kiểm chứng bằng `assert_eq!` cả byte cao/thấp theo thứ tự Big-Endian.

3. **Bài tập 3 (Tối ưu Đóng gói Gói tin Tiết kiệm Cache Line)**:
   Cho trước hai cấu trúc mang cùng dữ liệu: `BadTelemetry { version: u8, timestamp: u64, sensor_id: u16, flags: u8 }` gắn `#[repr(C)]` và bản tái sắp xếp `CompactTelemetry` bỏ `#[repr(C)]`. Đo kích thước mảng `[T; 16]` của hai kiểu, chứng minh số byte tiết kiệm được và số lượng bản ghi vừa vặn trong 1 Cache Line `64` byte.

---

### Gợi ý & Lời giải

<details>
<summary><b>Bài tập 1 — Gợi ý</b></summary>

Kiểm tra `high > 15 || low > 15` để trả `Err(...)`. Dùng toán tử dịch bit trái `(high << 4) | low` để ghép, và `(byte >> 4, byte & 0x0F)` để tách.
</details>

<details>
<summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
fn pack_nibbles(high: u8, low: u8) -> Result<u8, String> {
    if high > 0x0F || low > 0x0F {
        return Err(format!("giá trị nibble phải nằm trong 0..=15, nhận ({high}, {low})"));
    }
    Ok((high << 4) | low)
}

fn unpack_nibbles(byte: u8) -> (u8, u8) {
    (byte >> 4, byte & 0x0F)
}

fn main() {
    let packed = pack_nibbles(0xA, 0x5).expect("nibble hợp lệ");
    assert_eq!(format_bits_u8(packed), "1010_0101");
    assert_eq!(unpack_nibbles(packed), (0xA, 0x5));
    assert!(pack_nibbles(16, 0).is_err());
    println!("Packed 0xA5 -> bits {}", format_bits_u8(packed));
}
```
</details>

<details>
<summary><b>Bài tập 2 — Gợi ý</b></summary>

Dùng mặt nạ bit: Red là `((pixel >> 11) & 0x1F) as u8`, Green là `((pixel >> 5) & 0x3F) as u8`, Blue là `(pixel & 0x1F) as u8`. Hãy dùng `pixel.to_be_bytes()` để thấy byte đầu chứa toàn bộ 5 bit Red + 3 bit cao của Green.
</details>

<details>
<summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
fn decode_rgb565(pixel: u16) -> (u8, u8, u8) {
    let r = ((pixel >> 11) & 0x1F) as u8;
    let g = ((pixel >> 5) & 0x3F) as u8;
    let b = (pixel & 0x1F) as u8;
    (r, g, b)
}

fn encode_rgb565(r: u8, g: u8, b: u8) -> u16 {
    ((u16::from(r & 0x1F)) << 11) | ((u16::from(g & 0x3F)) << 5) | u16::from(b & 0x1F)
}

fn main() {
    let color = encode_rgb565(31, 63, 0); // Đỏ tối đa + Lục tối đa = Vàng RGB565
    assert_eq!(decode_rgb565(color), (31, 63, 0));
    assert_eq!(color.to_be_bytes(), [0xFF, 0xE0]);
    println!("RGB565 0x{color:04X} -> BE bytes {:02X?}", color.to_be_bytes());
}
```
</details>

<details>
<summary><b>Bài tập 3 — Gợi ý</b></summary>

`BadTelemetry` (`u8`, `u64`, `u16`, `u8`) khi dùng `#[repr(C)]` có padding 7 byte trước `timestamp` và padding cuối làm tổng kích thước lên `24` byte (mảng 16 phần tử = `384` byte). Bản `CompactTelemetry` (không dùng `#[repr(C)]`) được Rust gom về `16` byte (mảng 16 phần tử = `256` byte, vừa khít `4` phần tử/Cache Line).
</details>

<details>
<summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
use std::mem::size_of;

#[repr(C)]
struct BadTelemetry {
    version: u8,
    timestamp: u64,
    sensor_id: u16,
    flags: u8,
}

struct CompactTelemetry {
    version: u8,
    timestamp: u64,
    sensor_id: u16,
    flags: u8,
}

fn main() {
    let bad = BadTelemetry { version: 1, timestamp: 42, sensor_id: 7, flags: 0 };
    let compact = CompactTelemetry { version: 1, timestamp: 42, sensor_id: 7, flags: 0 };
    assert_eq!((bad.version, bad.timestamp, bad.sensor_id, bad.flags), (1, 42, 7, 0));
    assert_eq!((compact.version, compact.timestamp, compact.sensor_id, compact.flags), (1, 42, 7, 0));

    let bad_arr = size_of::<[BadTelemetry; 16]>();
    let compact_arr = size_of::<[CompactTelemetry; 16]>();
    assert_eq!(size_of::<BadTelemetry>(), 24);
    assert_eq!(size_of::<CompactTelemetry>(), 16);
    assert_eq!(bad_arr - compact_arr, 128);
    assert_eq!(64 / size_of::<CompactTelemetry>(), 4);
    println!("Mảng 16 telemetry: {} B -> {} B (tiết kiệm {} byte RAM)", bad_arr, compact_arr, bad_arr - compact_arr);
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Steve Klabnik & Carol Nichols — *The Rust Programming Language* (No Starch Press, Ch. 1–4: Cài đặt Cargo, Kiểu dữ liệu, Luồng điều khiển, Hàm & Stack/Heap).
2. Randal E. Bryant & David R. O'Hallaron — *Computer Systems: A Programmer's Perspective (CS:APP)*, 3rd ed. (Pearson, Ch. 1–3: Biểu diễn nhị phân & Bố cục bộ nhớ tiến trình).
3. The Rust Project — *The Cargo Book & The Rust Reference* (<https://doc.rust-lang.org/cargo/>).
