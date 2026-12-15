# Chương 03: Biến, Bất biến và Kiểu dữ liệu nguyên bản (Variables, Mutability & Primitive Types)

## Giới thiệu & Mục tiêu học tập

Ngày 4 tháng 6 năm 1996, tên lửa đẩy **Ariane 5 (Chuyến bay 501)** trị giá khoảng **370 triệu USD** đã tự hủy chỉ `37` giây sau khi rời bệ phóng tại Guiana thuộc Pháp. Nguyên nhân gốc rễ không phải do hỏng động cơ, mà do **một dòng mã chuyển đổi kiểu số**: cảm biến quán tính chuyển vận tốc ngang từ **số thực 64-bit (`f64`) sang số nguyên có dấu 16-bit (`i16`)** mà không kiểm tra tràn dải (`[-32768, 32767]`). Giá trị thực vượt ngưỡng đã gây lỗi số học phần cứng, làm tắt cả hai máy tính dẫn đường!

Lỗi tràn số âm thầm, biến toàn cục bị hàm khác lén sửa giữa chừng, và phép ép kiểu mất mát độ rộng là ba nguồn sinh bug tốn kém nhất trong lịch sử phần mềm hệ thống. Rust không chỉ kế thừa toàn bộ kiểu dữ liệu nguyên bản gắn sát phần cứng từ [Chương 01](./chuong_01.md) mà còn đặt ra kỷ luật nghiêm ngặt ngay tại thời điểm biên dịch: **bất biến mặc định (*Immutability by Default*)**, **che khuất biến (*Shadowing*)**, **cấm ép kiểu ngầm**, và hệ thống **`checked_*` / `TryFrom`** buộc bạn xử lý mọi ca biên trước khi mã máy kịp chạy.

Mục tiêu học tập của chương này:
- Nắm vững triết lý bất biến mặc định, từ khóa `mut` và hằng số `const` / `static`.
- Phân biệt rạch ròi sự khác nhau giữa sửa biến `mut` và che khuất biến `Shadowing`.
- Sử dụng đúng dải kiểu vô hướng (`i8`..`i128`, `u8`..`u128`, `isize`/`usize`, `f32`/`f64`, `bool`, `char`).
- Làm chủ kiểu ghép trên Stack: Bộ (`tuple`), Đơn vị (`()`) và Mảng cố định (`[T; N]`).
- Ngăn chặn lỗi tràn số và mất bit bằng `TryFrom`, `From` và `checked_*`.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Hãy quan sát 3 cơ chế quản lý thông tin quen thuộc ngoài đời thực tương ứng với `let`, `let mut` và *Shadowing* trong Rust:

```
┌───────────────────────────────────────────────────────────────────────────────────┐
│                 MÔ HÌNH BẤT BIẾN, KHẢ BIẾN & CHE KHUẤT TRONG RUST                 │
├───────────────────────────────────────────────────────────────────────────────────┤
│  TÀI LIỆU ĐÓNG DẤU MỘC  │     BẢNG TRẮNG CÓ BÚT XÓA     │   DÁN HỒ SƠ MỚI ĐÈ LÊN  │
│    (`let x = 10;`)      │     (`let mut x = 10;`)       │  (`let x = x.len();`)   │
│                         │                               │                         │
│ - Ghi vào ô nhớ & khóa  │ - Giữ nguyên ô nhớ & kiểu gốc │ - Khai báo ô nhớ MỚI    │
│ - Mọi người đọc tự do   │ - Xóa giá trị cũ, ghi mới vào │ - Được đổi CẢ kiểu      │
│ - Cố ghi đè -> lỗi ngay │ - Bắt buộc CÙNG kiểu dữ liệu  │ - Rời `{}` tự khôi phục │
└─────────────────────────┴───────────────────────────────┴─────────────────────────┘
```

- **Biến bất biến (`let`) là văn bản công chứng niêm phong**: Khi đọc từ một đầu tới cuối hàm, bạn không phải thấp thỏm tự hỏi *"Liệu giữa chừng có hàm nào âm thầm sửa giá trị biến này không?"*. Một đại lượng cố định như năm phát hành hay ngưỡng an toàn nên bất biến suốt vòng đời.
- **Biến khả biến (`let mut`) là chữ ký thông báo ý định thay đổi**: Không chỉ nói cho trình biên dịch biết để mở quyền ghi trên ô nhớ, từ khóa `mut` còn là tín hiệu thị giác cho kỹ sư đọc sau này biết *"Hãy để ý — biến này thay đổi trạng thái theo thời gian!"*.
- **Shadowing (`let x = ...`) là chuyển hóa kiểu dữ liệu qua từng bước**: Người dùng nhập chuỗi `"  42 "` (`&str`). Sau khi cắt khoảng trắng và phân tích sang số (`u16`), bạn không cần đặt những cái tên vụng về kiểu `raw_count_str`, `raw_count_trimmed`, `raw_count_num`. Bạn giữ nguyên tên `raw_count` và để trình biên dịch cấp một biến mới che biến cũ đi — cuối cùng biến `raw_count` mới lại **bất biến trở lại**!

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Bất biến, `mut`, *Shadowing* & Dấu vết Ô nhớ (*Aquascope Trace*)

Khác với nhiều ngôn ngữ khác thường trộn lẫn biến đổi tại chỗ và đổi tên, `let` trong Rust tạo ra một *binding* (ràng buộc giữa định danh và vùng nhớ). Hãy xem dấu vết trạng thái ô nhớ khi thực thi *Shadowing* lồng phạm vi:

```text
Mã nguồn Rust                             Trạng thái các ô nhớ trên Stack
----------------------------------------  ------------------------------------------------
let x = "   ";                            [Slot #1: x_1 (&str) = "   " (ptr|3)]  <- đang hiện
let x = x.len();                          [Slot #1 ẩn đi] [Slot #2: x_2 (usize) = 3] <- hiện
{
    let x = x * 2;                        [Slot #3: x_3 (usize) = 6]  <- chỉ sống trong `{}`
    // Tại đây `x` trỏ tới Slot #3 (= 6)
}                                         <- Hết tầm vực `}`: Slot #3 bị thu hồi!
// Ở đây `x` quay lại trỏ Slot #2 (= 3)!
```

**Hai sự khác biệt sống còn giữa `mut` và *Shadowing***:
1. **`mut` giữ nguyên ô nhớ và bắt buộc giữ nguyên kiểu**: Nếu viết `let mut spaces = "   "; spaces = spaces.len();`, `rustc` từ chối ngay (`E0308`) vì không thể ghi một số `usize` vào ô nhớ vốn được cấp phát cho kiểu `&str`.
2. **Shadowing tôn trọng tầm vực khối (`{ ... }`)**: Nếu một biến được `let mut` sửa đổi bên trong `{ ... }`, giá trị mới **tồn tại luôn ra bên ngoài** sau khi kết thúc khối. Ngược lại, một biến *shadow* bên trong `{ ... }` hoàn toàn tách biệt — khi ra khỏi `}`, biến cũ bên ngoài vẫn nguyên vẹn giá trị trước đó.

#### So sánh `let`, `const` và `static`

| Từ khóa | Thời điểm tính giá trị | Bắt buộc ghi kiểu? | Tầm vực & Địa chỉ trong RAM | Trường hợp sử dụng |
|---|---|---|---|---|
| **`let x = ...`** | Lúc chạy (*runtime*) hoặc tối ưu lúc biên dịch | Tùy chọn (nếu suy luận được) | Chỉ trong khối hàm chứa nó (trên Stack) | Biến cục bộ thông thường |
| **`const MAX: u16 = 500;`** | **Bắt buộc lúc biên dịch** (*compile-time*) | **Bắt buộc ghi rõ kiểu** | Trình biên dịch nội tuyến (*inline*) thẳng vào từng chỗ dùng | Hằng số cấu hình cố định, độ dài mảng `[u8; MAX]` |
| **`static VERSION: &str = "1.0";`** | Lúc biên dịch | **Bắt buộc ghi rõ kiểu** | Một địa chỉ cố định duy nhất suốt vòng đời chương trình (`'static`) | Dữ liệu dùng chung tĩnh; `static mut` đòi hỏi `unsafe` (tránh dùng) |

<details>
<summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Đoạn mã dưới đây có biên dịch được không, và nếu có thì biến `score` cuối cùng bằng bao nhiêu?

```rust
let mut score = 10;
{
    let score = score + 5;
    let _ = score * 10;
}
score += 1;
```

- **Phân tích**: **Biên dịch sạch (`score = 11`)!** Dòng `let score = score + 5;` tạo ra một bản **shadow bất biến cục bộ** có giá trị `15` chỉ sống bên trong khối `{ ... }`. Khi gặp dấu `}`, bản shadow `15` biến mất. Dòng `score += 1;` ngoài khối vẫn tác động lên biến `mut score` ban đầu (giá trị `10`), nên kết quả cuối cùng là **`11`**, không phải `16`.
</details>

### 2. Ma trận Đầy đủ Các Kiểu Số nguyên & Cách Viết Hằng số (*Literals*)

Như đã thấy ở [Chương 01](./chuong_01.md), kiểu số nguyên chia hai nhóm: có dấu (`i`, Bù 2) và không dấu (`u`). Độ rộng `isize`/`usize` bám theo kiến trúc CPU đích (`64-bit` = `8` byte trên laptop hiện đại, `32-bit` = `4` byte trên vi điều khiển hoặc `wasm32-wasip1`):

| Họ kiểu | Kích thước RAM | Dải giá trị chính xác | Kiểu mặc định khi không ghi chú |
|---|---|---|---|
| `i8` / `u8` | 1 byte (8 bit) | `[-128, 127]` / `[0, 255]` | — |
| `i16` / `u16` | 2 byte (16 bit) | `[-32.768, 32.767]` / `[0, 65.535]` | — |
| `i32` / `u32` | 4 byte (32 bit) | $[-2^{31},\ 2^{31}-1]$ / $[0,\ 2^{32}-1]$ | **`i32`** (mặc định của số nguyên trần như `let x = 42;`) |
| `i64` / `u64` | 8 byte (64 bit) | $[-2^{63},\ 2^{63}-1]$ / $[0,\ 2^{64}-1]$ | — |
| `i128` / `u128` | 16 byte (128 bit) | $[-2^{127},\ 2^{127}-1]$ / $[0,\ 2^{128}-1]$ | — (rất hữu ích cho trung gian tài chính & mật mã) |
| `isize` / `usize` | 4 hoặc 8 byte | Theo kích thước con trỏ nền tảng | Kiểu bắt buộc để đánh chỉ mục mảng (`slice[idx]`) |

Rust hỗ trợ nhiều dạng viết hằng số nguyên (*integer literals*) để đọc rõ ở cấp bit và hậu tố kiểu trực tiếp trên số:
- **Phân tách dễ đọc bằng `_`**: `100_000_000`, `0xDEAD_BEEF`, `0b1111_0000`.
- **Hậu tố gắn kiểu**: `42u8`, `1_000_i64`, `0xffusize`.
- **Byte literal (chỉ ASCII)**: `b'A'` có kiểu chính xác là `u8` (`65`), rất tiện khi viết parser giao thức mạng thay vì tự nhớ mã ASCII!

### 3. Tràn Số nguyên (*Integer Overflow*): `Debug` vs `Release` và 4 Phương thức Tường minh

Một lỗi nhận thức cực kỳ nguy hiểm là tin rằng *"Rust luôn báo lỗi tràn số ở mọi nơi"*. Thực tế phụ thuộc vào hồ sơ biên dịch (như đã đối chiếu ở [Chương 02](./chuong_02.md)):
- **Khi build chế độ `Debug` (`cargo run` / `cargo test`)**: Rust tự động kiểm tra mọi phép `+`, `-`, `*`. Nếu tràn (ví dụ `200_u8 + 100`), tiến trình **panic ngay tại chỗ** với `attempt to add with overflow`.
- **Khi build chế độ `Release` (`--release`)**: Để đạt tốc độ tối đa ngang C, Rust **tắt kiểm tra tràn mặc định** và quay vòng Bù 2 (`200_u8 + 100` ra `44`!).

Do đó, bất cứ khi nào xử lý dữ liệu từ ngoài vào hoặc phép toán có rủi ro chạm biên, hãy từ bỏ phép `+` trần và chọn tường minh **1 trong 4 họ phương thức chuẩn**:

| Họ phương thức | Hành vi khi tràn (`200_u8 + 100`) | Kiểu trả về | Trường hợp sử dụng đúng |
|---|---|---|---|
| `a.checked_add(b)` | Trả về `None` (an toàn không mất dấu) | `Option<T>` | **Mặc định khuyên dùng**: tiền tệ, dung lượng cấp phát, tọa độ |
| `a.saturating_add(b)` | Kẹp cứng tại biên (`255`) | `T` | Âm lượng DSP, độ sáng màn hình pixel, bộ đếm metric không âm |
| `a.wrapping_add(b)` | Quay vòng theo Bù 2 (`44`) | `T` | Thuật toán băm (SHA-256, FNV), sinh số giả ngẫu nhiên, đồng hồ phần cứng |
| `a.overflowing_add(b)` | Trả cả kết quả quay vòng lẫn cờ báo tràn | `(T, bool)` | Bộ cộng nhiều từ (*bignum arithmetic*), cờ carry cho VM/CPU |

#### Phòng thủ Lỗi Ariane 5 (`f64` → `i16`)
Trong trường hợp tên lửa Ariane 5, biến `horizontal_velocity` có kiểu `f64` được ép về `i16`. Chú ý rằng trong Rust:
- Toán tử `as` giữa `f64` và `i16` kể từ Rust 1.45 **thực hiện bão hòa (*saturating cast*)**: `NaN as i16` trở thành **`0`**, còn `40_000.0 as i16` bị kẹp thành **`32_767`** thay vì báo lỗi! Điều đó vẫn gây sai dữ liệu nghiêm trọng nếu hệ thống bay coi `32_767` hoặc `0` là vận tốc thật!
- Cách viết chuẩn mực như hàm `ariane_safe_f64_to_i16` trong `code/ch03/src/main.rs`: kiểm tra `!v.is_finite()` và kiểm tra `v < f64::from(i16::MIN) || v > f64::from(i16::MAX)` rồi trả về `Result::Err(...)` để tầng điều khiển kích hoạt cơ chế dự phòng an toàn.

### 4. Số Thực (`f32`, `f64`), Logic (`bool`), và Ký tự Unicode (`char`)

1. **Số thực dấu phẩy động (`f32`, `f64`)**:
   - Mặc định khi viết `let pi = 3.14;` là **`f64`** (độ chính xác kép 64 bit, chuẩn IEEE 754 đã giải phẫu ở [Chương 01](./chuong_01.md)).
   - Cả `f32` lẫn `f64` chỉ cài đặt trait **`PartialEq` và `PartialOrd`**, **không cài `Eq` hay `Ord`**! Nguyên nhân toán học: giá trị đặc biệt `f64::NAN` (**Not-a-Number**) vi phạm tiên đề phản xạ — theo chuẩn IEEE 754, **`f64::NAN == f64::NAN` luôn trả về `false`**! Muốn kiểm tra `NaN`, phải gọi `.is_nan()` hoặc `.is_finite()`. (Chính vì vậy bạn cũng không thể dùng `f64` trực tiếp làm khóa của `HashMap` hay gọi `.sort()` trực tiếp trên `Vec<f64>`).
2. **Kiểu logic `bool` (`true` / `false`)**:
   - Chiếm trọn **`1` byte** trên RAM (vì CPU đánh địa chỉ tối thiểu từng byte). Tuy nhiên trình biên dịch tận dụng `254` mẫu bit còn trống (*niche value optimization*), nên `Option<bool>` vẫn chỉ tốn **`1` byte** chứ không tốn `2` byte!
   - Rust nghiêm cấm coi số `1` hoặc chuỗi không rỗng là `true` như C/Python/JS.
3. **Kiểu ký tự Unicode `char`**:
   - Luôn dùng nháy đơn `'A'`, `'ệ'`, `'🦀'`. Khác với `C` (`char` = 1 byte ASCII) và khác với bộ nhớ chuỗi `&str` (mã hóa UTF-8 độ dài biến đổi `1..4` byte), một giá trị đơn kiểu `char` trong Rust **luôn chiếm cố định `4` byte** biểu diễn một **Unicode Scalar Value** ($[0,\ \text{0xD7FF}] \cup [\text{0xE000},\ \text{0x10FFFF}]$ — loại trừ vùng surrogate UTF-16 không hợp lệ).

<details>
<summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Dự đoán kết quả 3 biểu thức sau trong Rust:
1. `f64::NAN == f64::NAN`
2. `300_u16 as u8`
3. `u8::try_from(300_u16)`

- **Phân tích**:
  1. `f64::NAN == f64::NAN` trả về **`false`** (theo IEEE 754). Hãy dùng `x.is_nan()` như hàm `classify_f64` trong `ch03`.
  2. `300_u16 as u8` trả về **`44`** (`300 = 256 + 44`; phép `as` cắt bỏ 8 bit cao mà **không cảnh báo** cả ở Debug lẫn Release!).
  3. `u8::try_from(300_u16)` trả về **`Err(TryFromIntError)`**, bắt buộc người gọi xử lý tình huống vượt quá `255`!
</details>

### 5. Kiểu Ghép Trên Stack: Bộ (*Tuple*), Đơn vị (`()`) và Mảng Cố định (`[T; N]`)

Trước khi lên tới `Vec` hay `String` trên Heap ở [Chương 05](./chuong_05.md), Rust trang bị hai kiểu ghép có **kích thước biết chắc 100% lúc biên dịch** và nằm gọn hoàn toàn trên **Stack**:

1. **Bộ (*Tuple*) — Nhóm nhiều giá trị khác kiểu có độ dài cố định**:
   ```rust
   let metric: (&str, u16, f64) = ("cpu_temp", 4, 62.5);
   let (name, cores, celsius) = metric; // Giải cấu trúc (Destructuring)
   let core_count = metric.1;           // Truy cập theo chỉ số điểm `.0`, `.1`
   ```
   - **Kiểu Đơn vị `()` (*Unit type*)**: Một tuple rỗng `()` không chứa giá trị nào, có kích thước phần cứng **`0` byte** (`size_of::<()>() == 0`), dùng để biểu diễn việc hàm thực hiện tác vụ thành công mà không cần trả dữ liệu (ví dụ `Result<(), String>`).
2. **Mảng cố định (`[T; N]`) — Chuỗi phần tử CÙNG kiểu nằm liền kề nhau**:
   ```rust
   let quad: [i16; 4] = [-12, 32_000, 1500, 80]; // 4 * 2 byte = 8 byte liền kề trên Stack
   let zeros = [0_u8; 64];                      // Khởi tạo nhanh 64 phần tử đều bằng 0
   ```
   - **Độ dài `N` là một phần của kiểu dữ liệu**: `[i16; 4]` và `[i16; 5]` là hai kiểu **khác nhau hoàn toàn**.
   - **Kiểm tra biên tự động (*Bounds Checking*)**: Nếu bạn truy cập `quad[idx]` với `idx >= 4`, Rust **chặn đứng bằng panic** ngay trước khi CPU kịp đọc lấn sang ô nhớ hàng xóm trên Stack — triệt tiêu hoàn toàn lớp lỗ hổng đọc ngoài mảng kiểu Heartbleed của C/C++! Chỉ số mảng bắt buộc phải mang kiểu `usize`.

### 6. Chuyển đổi Kiểu Có Kỷ luật: `From` / `TryFrom` thay cho `as`

| Cơ chế chuyển đổi | Bảo toàn giá trị? | Lỗi lúc nào? | Nên dùng cho |
|---|---|---|---|
| `u32::from(byte_u8)` / `i32::from(val_i16)` | **100% không mất mát** (chỉ mở rộng bit) | Không bao giờ lỗi | Mọi phép mở rộng kiểu số từ nhỏ sang lớn |
| `u8::try_from(val_u16)` | Có (từ chối nếu vượt dải) | Trả `Result::Err` tại runtime | Thu hẹp kiểu từ đầu vào mạng, tệp tin, người dùng |
| `val_u16 as u8` | **Mất bit cao im lặng** (`300 -> 44`) | Không bao giờ báo lỗi | Chỉ dùng khi cố ý cắt bit cấp phần cứng (kèm comment rõ) |

<details>
<summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Tại sao hàm `summarize_quad(readings: [i16; 4]) -> (i16, i16, i32)` trong `code/ch03/src/main.rs` lại tích lũy `sum` bằng biến `i32` qua `i32::from(val)` thay vì cộng thẳng bằng biến `i16` rồi cuối hàm mới chuyển sang `i32`?

- **Phân tích**: Mỗi cảm biến `i16` có thể mang giá trị tối đa `32.767`. Chỉ cần `2` cảm biến đều đọc `30.000`, tổng `30_000 + 30_000 = 60_000` đã **vượt trần `32.767` của `i16`** (gây panic ở Debug hoặc quay vòng thành số âm `-5.536` ở Release!). Mở rộng từng phần tử bằng `i32::from(val)` trước khi cộng bảo đảm cả `4 * 32_767 = 131_068` vẫn nằm cực kỳ an toàn trong dải 2 tỷ của `i32`.
</details>

### 7. Suy luận Kiểu Số, Thao tác Bit ở Cấp Kiểu Nguyên bản & Tối ưu *Niche*

Khác với C thường ép kiểu ngầm gây mất dấu hay tràn bit, bộ suy luận kiểu của Rust (*Hindley–Milner type inference* cục bộ) cân bằng giữa sự gọn gàng và tính chính xác tuyệt đối:

- **Khi một biến nguyên không gắn hậu tố**: Rust tạm gán một biến kiểu chung `{integer}`. Nếu các dòng tiếp theo bạn truyền biến đó vào một hàm nhận `u16`, `rustc` **suy luận ngược lại (*bidirectional inference*)** và chốt luôn biến ban đầu là `u16` ngay tại thời điểm biên dịch — không cần viết chú thích thừa. Chỉ khi hoàn toàn không có ràng buộc nào (như `let x = 42;` đứng cô lập), Rust mới hạ mặc định xuống `i32` cho số nguyên và `f64` cho số thực.
- **Cảnh giác bẫy dịch bit (*Bit Shift*) trên phần cứng**: Khi làm việc với thanh ghi hay đóng gói giao thức (như các thao tác nibble và `RGB565` ở [Chương 01](./chuong_01.md)), nếu bạn dịch chuyển số `32-bit` sang trái từ `32` bit trở lên (`1_u32 << 32`), chế độ `Debug` sẽ **panic (`attempt to shift left with overflow`)**, còn chế độ `Release` phần cứng x86/ARM sẽ tự lấy phần dư `32 % 32 = 0` và trả về `1` thay vì `0`! Khi số lượng bit dịch chuyển đến từ dữ liệu động bên ngoài, hãy luôn dùng `.checked_shl(shift)` hoặc `.checked_shr(shift)`.
- **Bộ phương thức thống kê bit tích hợp sẵn**: Mọi kiểu số nguyên đều cung cấp các phép toán sinh thẳng một lệnh phần cứng hiện đại mà không cần viết vòng lặp `for`: `.count_ones()` (đếm số bit `1` — lệnh `POPCNT`), `.leading_zeros()` (đếm số bit `0` đầu — `LZCNT`), `.swap_bytes()` (đổi Endianness), và `.rotate_left(k)` (xoay vòng bit cho mật mã học ở các chương sau).

Ngoài ra, bộ tối ưu hóa bố cục bộ nhớ của `rustc` tận dụng triệt để **giá trị cấm (*Niche Optimization*)** trên các kiểu nguyên bản có cấu trúc đặc biệt:
- `bool` chỉ hợp lệ với hai mẫu bit `0` và `1` (còn dư `254` mẫu từ `2..=255`), nên `Option<bool>` vẫn gọn đúng `1` byte trên Stack thay vì `2` byte.
- `char` chỉ chạy tối đa tới `0x10FFFF`, còn thừa hàng tỷ mẫu bit trên không gian `32-bit`, nên `Option<char>` vẫn giữ nguyên `4` byte như `char` đơn lẻ.
- Kiểu chuẩn `std::num::NonZeroU32` cam kết không bao giờ nhận giá trị `0`, nhờ đó trình biên dịch lấy chính mẫu bit toàn `0` làm đại diện cho `None`, giúp `Option<NonZeroU32>` giữ nguyên kích thước `4` byte và đọc ghi khít vào cùng một thanh ghi CPU.

Hiểu tường tận sự kết hợp giữa dải giá trị chặt chẽ, cơ chế *niche* và kiểm tra tràn số tường minh giúp bạn viết các cấu trúc dữ liệu hiệu năng cao mà không bao giờ hy sinh tính an toàn kiểu tĩnh.

### 8. Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

| Khía cạnh | `C / C++` | `Python / JavaScript` | `Rust 2024` |
|---|---|---|---|
| **Biến mặc định** | Khả biến (*mutable*) mọi nơi | Khả biến (lại có bẫy kiểu động) | **Bất biến mặc định (`let`)**, cần mới thêm `mut` |
| **Che khuất (`Shadowing`)** | Trùng tên cùng scope bị lỗi biên dịch | Tự do gán đè sang kiểu khác (mất dấu lịch sử) | Được phép `let` lại cùng tên để chuyển kiểu an toàn |
| **Hậu quả tràn số có dấu** | **Undefined Behavior** (trình biên dịch có thể xóa code) | Python: cấp phát Bignum; JS: mất độ chính xác > $2^{53}$ | Debug panic; Release Bù 2 hoặc ép tường minh `checked_*` |
| **Ép kiểu `u16 -> u8`** | Cắt ngầm không cần từ khóa! | Không có kiểu số nguyên cố định bit | Bắt buộc `.try_into()` / `TryFrom` hoặc `as` tường minh |
| **Truy cập `arr[99]`** | Đọc/ghi nhầm vùng Stack khác âm thầm | `IndexError` / `undefined` âm thầm (JS!) | Kiểm tra biên bắt buộc -> panic an toàn ngay tại chỗ |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Dùng `as` để thu hẹp độ rộng số từ đầu vào ngoài**:
   - ❌ **Đối mẫu**: `let port: u8 = raw_u16 as u8;` -> dữ liệu lớn hơn 255 âm thầm quay vòng sai lệch.
   - ✅ **Chuẩn mực**: `let port = u8::try_from(raw_u16)?;` (hoặc `i32::from(small)` khi mở rộng để không bao giờ mất bit).
2. **Kiểm tra `NaN` bằng toán tử `==` hoặc cộng tiền bằng `f64`**:
   - ❌ **Đối mẫu**: `if val == f64::NAN { ... }` (luôn `false`!) hoặc `let price: f64 = 19.99;`.
   - ✅ **Chuẩn mực**: `if val.is_nan() { ... }` và `MoneyCents(1_999)` kết hợp `i128` trung gian cho tỷ lệ phần trăm/bps.
3. **Đặt toàn bộ biến đều có `mut` "cho tiện"**:
   - ❌ **Đối mẫu**: Khai báo `let mut` cho mọi biến dù không bao giờ gán lại (sẽ bị chính `rustc` cảnh báo `variable does not need to be mutable`).
   - ✅ **Chuẩn mực**: Chỉ viết `let`, thêm `mut` khi thật sự cập nhật tại chỗ, dùng *Shadowing* khi biến đổi giai đoạn sang kiểu mới.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Hãy chạy thử từng thí nghiệm độc lập sau để quan sát tận mắt mọi quy tắc vừa học:

### Thí nghiệm 1: Bất biến, `mut` và *Shadowing* đổi kiểu an toàn

```rust
fn main() {
    let raw_limit = " 250 ";
    // Shadowing: cắt chuỗi & chuyển sang u8 mà vẫn giữ kết quả cuối bất biến
    let raw_limit: u8 = raw_limit.trim().parse().expect("số nguyên 0..=255");

    let mut remaining = raw_limit;
    remaining = remaining.saturating_sub(50);
    assert_eq!(raw_limit, 250);
    assert_eq!(remaining, 200);
    println!("raw_limit (bất biến)={raw_limit}, remaining (mut)={remaining}");
}
```

### Thí nghiệm 2: Tràn số Tường minh (`checked_add`, `saturating_add`, `wrapping_add`)

```rust
fn main() {
    let a: u8 = 200;
    let b: u8 = 100;

    assert_eq!(a.checked_add(b), None);
    assert_eq!(a.saturating_add(b), 255);
    assert_eq!(a.wrapping_add(b), 44);
    assert_eq!(a.overflowing_add(b), (44, true));
    println!("Bốn chế độ xử lý tràn (200 + 100): None | 255 | 44 | (44, true)");
}
```

### Thí nghiệm 3: Đo `f64` (`NaN` / `Infinity`) và Tiền tệ `MoneyCents`

```rust
fn main() {
    let weird = 0.0_f64 / 0.0_f64;
    assert!(weird.is_nan());
    assert!(!(weird == weird)); // Tiên đề IEEE 754: NaN != NaN

    // Phép tính tài chính chuẩn xác tuyệt đối không dùng f64
    let price_cents: i64 = 19_900; // $199.00
    let qty: i64 = 3;
    let total_cents = price_cents.checked_mul(qty).expect("không tràn i64");
    assert_eq!(total_cents, 59_700);
    println!("NaN tự so sánh = {}, tổng tiền chính xác = {} cent", weird == weird, total_cents);
}
```

### Thí nghiệm 4: `From` vs `TryFrom` thay cho `as` (Chống Lỗi Ariane 5)

```rust
fn safe_velocity_i16(v: f64) -> Result<i16, &'static str> {
    if !v.is_finite() || v < f64::from(i16::MIN) || v > f64::from(i16::MAX) {
        return Err("vượt ngưỡng an toàn i16");
    }
    Ok(v.trunc() as i16)
}

fn main() {
    let byte: u8 = 240;
    let widened = u16::from(byte); // Mở rộng không thể lỗi
    assert_eq!(widened, 240);

    assert_eq!(u8::try_from(300_u16).ok(), None); // Từ chối thay vì cắt thành 44!
    assert!(safe_velocity_i16(40_000.0).is_err());
    assert_eq!(safe_velocity_i16(-150.8), Ok(-150));
    println!("Chuyển đổi an toàn TryFrom & Ariane-5 guard đạt yêu cầu!");
}
```

### Thí nghiệm 5: Bộ (*Tuple*), Đơn vị `()` và Mảng cố định `[T; N]` trên Stack

```rust
fn main() {
    let telemetry: (&str, u16, [i16; 3]) = ("core-0", 45, [-5, 120, 340]);
    let (label, tick, samples) = telemetry;

    let sum: i32 = i32::from(samples[0]) + i32::from(samples[1]) + i32::from(samples[2]);
    let unit: () = ();
    assert_eq!(std::mem::size_of_val(&unit), 0);
    assert_eq!(sum, 455);
    println!("Node {label} @ tick {tick}: samples={samples:?}, sum={sum}");
}
```

> **Mã nguồn chuẩn thực hành đầy đủ (`code/ch03/src/main.rs`)**: Cài đặt hoàn chỉnh bộ xử lý tràn số `OverflowPolicy`, hàng rào `ariane_safe_f64_to_i16`, cấu trúc tài chính `MoneyCents`, phân loại `FloatClass`, thống kê mảng Stack `SensorQuad` và **24 unit tests**. Chạy `cd code && cargo run -p ch03` và `cd code && cargo test -p ch03` để kiểm chứng toàn bộ.

### Giải phẫu Kiến trúc Crate `ch03` & Bất biến Cần Kiểm chứng

Crate `code/ch03/src/main.rs` chứng minh cách các kiểu dữ liệu nguyên bản phối hợp thành một hệ thống phòng vệ số học an toàn tuyệt đối mà vẫn không cần bất kỳ crate bên ngoài nào:
1. **`OverflowPolicy` & `apply_u8_add`**: Tách biệt rõ ba chiến lược phần cứng (`Checked`, `Saturating`, `Wrapping`) thành một kiểu liệt kê tường minh. Nhờ vậy hành vi cộng hai số `u8` không còn phụ thuộc may rủi vào cờ build `--release` hay `debug` nữa — cùng một đầu vào `200 + 100` luôn cho ra đúng kết quả đã cam kết trên mọi môi trường thực thi.
2. **`ariane_safe_f64_to_i16`**: Trực tiếp hiện thực hóa bài học từ sự cố tên lửa Ariane 5 Flight 501. Hàm kiểm tra `!horizontal_velocity.is_finite()` trước (loại trừ `NaN` và `±Infinity`), sau đó so sánh chặt trên miền `[-32768.0, 32767.0]` thông qua `f64::from(i16::MIN)` và `f64::from(i16::MAX)`. Chỉ khi chắc chắn giá trị không thể cắt mất bit hay bão hòa ngầm, hàm mới chuyển về `i16`.
3. **`MoneyCents` (FinOps với Trung gian `i128`) & `SensorQuad`**: Khi tính chiết khấu theo điểm cơ bản (*basis points*), phép nhân trực tiếp `i64 * 10_000` có thể làm tràn `i64` với những hóa đơn cực lớn dù kết quả cuối cùng sau khi chia `10_000` lại hoàn toàn vừa vặn `i64`! Crate `ch03` nới rộng trung gian lên `i128` trước khi nhân/chia rồi mới thu hẹp an toàn bằng `i64::try_from`. Tương tự, `summarize_quad` mở rộng từng cảm biến `[i16; 4]` sang `i32` qua `i32::from` trước khi cộng tổng để loại bỏ hoàn toàn tràn số trung gian. Bộ `24` unit tests kiểm chứng cả hai phía: ca hợp lệ biên, ca bão hòa `NaN`, thu hẹp `u16 -> u8` bằng `TryFrom` đối chiếu với `as`, và tối ưu *niche* `Option<bool>`.

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục nhanh |
|---|---|---|---|
| **E0384** | `cannot assign twice to immutable variable 'x'` | Gán lại giá trị mới cho biến được khai báo bằng `let x = ...` (không có `mut`). | Thêm `mut` (`let mut x = ...`) hoặc dùng `let x = ...` mới (Shadowing) nếu muốn chuyển hóa giá trị. |
| **E0308** | `mismatched types: expected 'f32', found '{integer}'` | Rust không tự ép kiểu giữa `u8`/`i32` với `f32`/`f64`, hoặc dùng `mut` đổi sang kiểu khác. | Dùng `f32::from(x)` / `TryFrom` (hoặc `let x = ...` shadowing khi đổi kiểu). |
| **E0282** | `type annotations needed` | Trình biên dịch gặp biểu thức mơ hồ như `"42".parse()` hoặc `Vec::new()` mà chưa biết đích. | Ghi rõ kiểu (`let n: u32 = ...` hoặc turbofish `parse::<u32>()`). |
| **E0277** | `cannot add 'f64' to 'i32'` | Toán tử nhị phân `+`, `-`, `*` yêu cầu hai vế **cùng chính xác một kiểu số**. | Đưa hai vế về cùng một kiểu trước khi thực hiện phép toán. |
| **overflowing_literals** | `literal out of range for 'u8'` | Gán hằng số `let x: u8 = 256;` vượt quá dải tối đa của kiểu đã chọn lúc biên dịch. | Dùng kiểu lớn hơn (`u16`) hoặc chọn đúng giá trị trong dải `[0, 255]`. |

### Chẩn đoán Thực tế khi Cố ghi vào Biến Bất biến (`E0384`) và Ép kiểu Sai (`E0308`)

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (dùng `rust,ignore` để minh hoạ):
fn broken_vars() {
    let year = 2024;
    year = 2026;              // E0384: biến bất biến mặc định!

    let mut slot = "42";
    slot = slot.len();        // E0308: mut giữ nguyên kiểu `&str`, không gán được `usize`!
}
```

Đầu ra chẩn đoán từ `rustc`:

```text
error[E0384]: cannot assign twice to immutable variable `year`
 --> src/main.rs:4:5
  |
3 |     let year = 2024;
  |         ---- first assignment to `year`
4 |     year = 2026;
  |     ^^^^^^^^^^^ cannot assign twice to immutable variable
  |
help: consider making this binding mutable
  |
3 |     let mut year = 2024;
  |         +++

error[E0308]: mismatched types
 --> src/main.rs:7:12
  |
6 |     let mut slot = "42";
  |                    ---- expected due to this value
7 |     slot = slot.len();
  |            ^^^^^^^^^^ expected `&str`, found `usize`
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ
1. **Bất biến mặc định (`let`) là tuyến phòng thủ đầu tiên**: Muốn thay đổi mới thêm `mut`; muốn biến đổi sang kiểu mới hãy dùng **Shadowing** (`let x = ...`).
2. **Không bao giờ tin tràn số âm thầm ở bản `--release`**: Với tài chính, kích thước hoặc cảm biến, luôn sử dụng `.checked_*`, `.saturating_*`, `.wrapping_*`.
3. **Nói không với `as` bừa bãi kiểu Ariane 5**: Mở rộng dùng `From` (mất 0 bit); thu hẹp dùng `TryFrom` hoặc kiểm tra `is_finite()` + biên rõ ràng.
4. **Số thực `f64` không có `Eq` toàn phần**: `f64::NAN != f64::NAN`; dùng `.is_nan()` và lưu tiền tệ bằng số nguyên như `MoneyCents`.
5. **Tuple và `[T; N]` sống gọn trên Stack**: Cả độ dài lẫn kiểm tra biên đều được bảo vệ cứng lúc chạy.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Bộ điều nhiệt Kẹp ngưỡng Bão hòa `i8`)**:
   Viết hàm `adjust_thermostat(current: i8, delta: i8) -> i8` mô phỏng cảm biến kho lạnh dải `[-40, 20]` độ C. Dùng phép cộng bão hòa `.saturating_add(delta)` rồi `.clamp(-40, 20)` để nhiệt độ không bao giờ tràn `i8` hoặc vượt ngưỡng kho lạnh dù nhận lệnh đột biến `+127` hay `-128`.

2. **Bài tập 2 (Trình phân tích Cổng mạng An toàn với `TryFrom` & `narrow_u16_safe`)**:
   Viết hàm `parse_well_known_port(raw: &str) -> Result<u8, String>` nhận chuỗi số cổng người dùng nhập, loại bỏ khoảng trắng, parse sang `u16`, kiểm tra khác `0`, rồi dùng `narrow_u16_safe` trong `ch03` để chỉ chấp nhận cổng hệ thống thu gọn `1..=255`, từ chối rõ ràng `"0"`, `"300"` hay `"abc"`.

3. **Bài tập 3 (Tính Trung bình Cộng Mảng `[u16; 6]` Không Tràn Số)**:
   Cho mảng 6 mẫu đo độ trễ `[u16; 6]` (tối đa mỗi phần tử `65_535` ms). Viết hàm `safe_avg_six(samples: [u16; 6]) -> (u16, u16, u32)` trả về `(min, max, average_rounded_down)` sao cho cộng 6 phần tử đều là `u16::MAX` (`65_535 * 6 = 393_210`) **tuyệt đối không tràn `u16`**.

---

### Gợi ý & Lời giải

<details>
<summary><b>Bài tập 1 — Gợi ý</b></summary>

Hãy sử dụng `current.saturating_add(delta).clamp(-40, 20)`. Nhớ rằng `clamp(min, max)` yêu cầu `min <= max` (ở đây `-40 <= 20`).
</details>

<details>
<summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
fn adjust_thermostat(current: i8, delta: i8) -> i8 {
    current.saturating_add(delta).clamp(-40, 20)
}

fn main() {
    assert_eq!(adjust_thermostat(10, 5), 15);
    assert_eq!(adjust_thermostat(15, 100), 20);
    assert_eq!(adjust_thermostat(-30, -100), -40);
    assert_eq!(adjust_thermostat(i8::MIN, -50), -40);
    println!("Thermostat kẹp biên an toàn: {}", adjust_thermostat(-10, -50));
}
```
</details>

<details>
<summary><b>Bài tập 2 — Gợi ý</b></summary>

Dùng `raw.trim().parse::<u16>().map_err(...)?`, kiểm tra `if port == 0 { return Err(...); }`, sau đó gọi thẳng hàm `narrow_u16_safe(port)` của `ch03`.
</details>

<details>
<summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
fn parse_well_known_port(raw: &str) -> Result<u8, String> {
    let val = raw
        .trim()
        .parse::<u16>()
        .map_err(|e| format!("không parse được u16 từ '{raw}': {e}"))?;
    if val == 0 {
        return Err("cổng 0 không hợp lệ".to_string());
    }
    narrow_u16_safe(val)
}

fn main() {
    assert_eq!(parse_well_known_port(" 80 "), Ok(80));
    assert_eq!(parse_well_known_port("255"), Ok(255));
    assert!(parse_well_known_port("0").is_err());
    assert!(parse_well_known_port("300").is_err());
    assert!(parse_well_known_port("http").is_err());
    println!("Cổng hợp lệ: {:?}", parse_well_known_port("22"));
}
```
</details>

<details>
<summary><b>Bài tập 3 — Gợi ý</b></summary>

Mở rộng từng phần tử sang `u32` bằng `u32::from(x)` trước khi cộng vào biến tổng `u32`, rồi chia cho `6` (hoặc `samples.len() as u32`).
</details>

<details>
<summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
fn safe_avg_six(samples: [u16; 6]) -> (u16, u16, u32) {
    let mut min_v = samples[0];
    let mut max_v = samples[0];
    let mut total: u32 = 0;

    for v in samples {
        if v < min_v {
            min_v = v;
        }
        if v > max_v {
            max_v = v;
        }
        total += u32::from(v);
    }
    (min_v, max_v, total / 6)
}

fn main() {
    let extreme = [u16::MAX; 6];
    assert_eq!(safe_avg_six(extreme), (u16::MAX, u16::MAX, u32::from(u16::MAX)));

    let mixed = [10, 20, 30, 40, 50, 60];
    assert_eq!(safe_avg_six(mixed), (10, 60, 35));
    println!("Tổng & trung bình [u16; 6] an toàn tràn số thành công!");
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Steve Klabnik & Carol Nichols — *The Rust Programming Language* (No Starch Press, Ch. 1–4: Cài đặt Cargo, Kiểu dữ liệu, Luồng điều khiển, Hàm & Stack/Heap).
2. Randal E. Bryant & David R. O'Hallaron — *Computer Systems: A Programmer's Perspective (CS:APP)*, 3rd ed. (Pearson, Ch. 1–3: Biểu diễn nhị phân & Bố cục bộ nhớ tiến trình).
3. The Rust Project — *The Cargo Book & The Rust Reference* (<https://doc.rust-lang.org/cargo/>).
