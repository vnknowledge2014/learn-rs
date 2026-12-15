# Chương 05: Hàm, Bộ nhớ Ngăn xếp vs Vùng nhớ tự do, và Nhập/Xuất chuẩn (Functions, Stack vs Heap, and Standard I/O)

## Giới thiệu & Mục tiêu học tập

Trong sản xuất phần mềm thực tế, ba căn bệnh thầm lặng làm sập dịch vụ hoặc tụt thông lượng CPU thường xuyên nhất đều nằm ngay tại ranh giới giữa hàm gọi, bộ nhớ và đầu vào/đầu ra: một hàm đệ quy quên điều kiện dừng gây nổ **Stack Overflow** chấm dứt toàn tiến trình; một vòng lặp ghép chuỗi không gọi `String::with_capacity` kích hoạt hàng loạt lần **tái cấp phát Heap** tốn kém gấp hàng chục lần tính toán thật; và thói quen gọi thẳng `std::io::stdin()` bên trong hàm xử lý nghiệp vụ biến toàn bộ logic CLI thành **mã chết không thể viết unit test tự động**.

Chương 05 kết nối trực tiếp phần cứng từ [Chương 01](./chuong_01.md) và tư duy biểu thức ở [Chương 04](./chuong_04.md) để chuẩn bị bước đệm trực diện cho **Quyền sở hữu (Ownership)** ở [Chương 06](./chuong_06.md). Bạn sẽ nhìn rõ từng byte của một `Stack Frame`, giải phẫu bộ ba từ khóa `ptr | len | capacity` bên trong `String` so với con trỏ béo `ptr | len` của `&str`, làm chủ `.flush()` cho luồng đệm chuẩn, và biết cách tiêm trừu tượng `BufRead` + `Write` để không bao giờ phải gắn `#[allow(dead_code)]` cho code I/O.

Mục tiêu học tập của chương này:
- Thiết kế hàm chuẩn mực với chú thích kiểu tường minh và biểu thức trả về đuôi.
- Phân tích vòng đời khung Ngăn xếp (*Stack Frame*), thanh ghi `SP` và ngưỡng tràn Stack.
- Giải phẫu bố cục bộ nhớ `String` (`ptr | len | capacity`) và `&str` (*Fat Pointer*).
- Đo lường và loại bỏ tái cấp phát Heap dư thừa bằng `String::with_capacity` và `.clear()`.
- Viết hàm nhập xuất `std::io` kiểm thử tự động hoàn toàn qua `BufRead`, `Write` và `Cursor`.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Hãy hình dung một **bệnh viện dã chiến có dây chuyền khám sức khỏe chuẩn hóa**, tương ứng chặt chẽ với Hàm, Stack, Heap và I/O đệm:

```
┌────────────────────────────────────────────────────────────────────────────────────────────┐
│               MÔ HÌNH HÀM, STACK, HEAP VÀ I/O CHUẨN TRONG RUST                             │
├────────────────────────────────────────────────────────────────────────────────────────────┤
│  TRẠM ĐO CHỈ SỐ (`fn`)    │   CHỒNG KHAY THÉP (`Stack`)     │  BÃI KHO MỞ RỘNG (`Heap`)    │
│                           │                                 │                              │
│ - Nhận đúng phiếu ghi     │ - Mỗi lần gọi hàm -> đặt 1 khay │ - Chứa văn bản dài chưa      │
│   kiểu (`weight: f64`)    │   mới lên đỉnh chồng (O(1))     │   biết trước dung lượng      │
│ - Xử lý sạch bên trong    │ - Hàm xong -> nhấc khay trên    │ - Tủ nhỏ (Stack) giữ         │
│ - Trả đúng kết quả rõ     │   đỉnh ra ngay lập tức (POP)    │   thẻ định vị + độ dài       │
│   (`Result<f64, String>`) │ - Kích thước mỗi biến CỐ ĐỊNH   │   + sức chứa (`ptr|len|cap`) │
└───────────────────────────┴─────────────────────────────────┴──────────────────────────────┘
```

- **Hàm (`fn`) là một trạm kiểm tra khép kín có hợp đồng đầu vào/đầu ra nghiêm ngặt**: Bác sĩ trực trạm đo BMI không tự đi đoán xem phiếu khám là kg hay gram — bản thân chữ ký `compute_bmi(weight_kg: f64, height_m: f64) -> Result<f64, String>` buộc bên ngoài phải nộp đúng hai số `f64` và sẵn sàng xử lý cả trường hợp lỗi.
- **Ngăn xếp (`Stack`) giống chồng khay tại quầy thu ngân**: Khay bỏ vào sau phải nhấc ra trước (*LIFO*). Vì mọi biến trên khay (`f64`, `bool`, con trỏ 3 từ của `String`) đều có kích thước đóng khuôn cố định từ lúc biên dịch, thao tác tạo mới hoặc dọn sạch toàn bộ biến cục bộ khi thoát hàm chỉ tốn **một phép cộng/trừ con trỏ thanh ghi CPU**.
- **Vùng nhớ tự do (`Heap`) giống kho gửi đồ thuê ngoài khi hành lý co giãn**: Khi đọc tên bệnh nhân hay chuỗi log dài bất kỳ qua bàn phím, bạn chưa biết chuỗi dài `10` byte hay `100.000` byte. Hệ điều hành cấp một lô trống trong kho `Heap`, trao lại cho Stack chiếc **thẻ kho (`ptr`)**, **số ngăn đã dùng (`len`)** và **tổng số ngăn đã thuê (`capacity`)**. Khi thuê dư chỗ ngay từ đầu (`with_capacity`), bạn không phải chuyển toàn bộ đồ sang phòng mới mỗi lần viết thêm vài chữ!

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Chữ ký Hàm, Suy luận Cục bộ & Hàm Phân kỳ (`-> !`)

Trong Rust, tên hàm dùng chuẩn `snake_case`. Điểm thiết kế đặc biệt so với các ngôn ngữ ML/Haskell là Rust **chỉ suy luận kiểu cục bộ bên trong thân hàm và bắt buộc ghi rõ kiểu tại biên chữ ký hàm (`fn`)**:

```rust
pub fn compute_bmi(weight_kg: f64, height_m: f64) -> Result<f64, String> {
    if !weight_kg.is_finite() || weight_kg <= 0.0 {
        return Err(format!("cân nặng không hợp lệ: {weight_kg}")); // thoát sớm tường minh
    }
    let bmi = weight_kg / (height_m * height_m);
    Ok(bmi) // biểu thức đuôi (không có `;`) là giá trị trả về chuẩn mực
}
```

Tại sao `rustc` buộc bạn ghi rõ tham số và kiểu trả về ở `fn`?
1. **Lỗi kiểu không bao giờ lan truyền mù mờ xuyên tệp**: Khi bạn viết sai bên trong một hàm, lỗi dừng gọn đúng ở chữ ký hàm đó thay vì đổ hàng trăm dòng lỗi sang file gọi hàm ở cách xa `10` module (như template C++).
2. **Đọc chữ ký là đọc hợp đồng API**: Bất kỳ kỹ sư nào chỉ cần nhìn dòng `fn ... -> ...` là biết hàm đọc gì, có thể trả lỗi hay không, và nhận quyền sở hữu hay chỉ mượn dữ liệu.
3. **Biểu thức đuôi vs `return` vs Hàm phân kỳ `-> !`**:
   - Nếu hàm trả về `()`, bạn có thể bỏ hẳn mũi tên `->`.
   - Chỉ dùng `return` cho **thoát sớm (*early return*)** ở các điều kiện bảo vệ đầu hàm; dòng cuối hàm dùng biểu thức **không dấu `;`**.
   - Một hàm không bao giờ trả về cho nơi gọi (như vòng lặp máy chủ vĩnh cửu hay hàm gọi `panic!`) mang kiểu trả về **`-> !` (*Diverging Function*)**, có thể gán vào mọi nhánh `if/else` tương tự `break` ở [Chương 04](./chuong_04.md).

<details>
<summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Hãy nhìn hàm sau và xác định lỗi `rustc` sẽ báo:

```rust,ignore
fn triple(x: i32) -> i32 {
    x * 3;
}
```

- **Phân tích**: Báo lỗi **`E0308: mismatched types — expected i32, found ()`**! Dấu `;` sau `x * 3;` biến biểu thức thành câu lệnh và làm thân hàm trả về kiểu Đơn vị `()`. Bỏ dấu `;` ở dòng cuối (hoặc dùng `return x * 3;`), hàm biên dịch sạch.
</details>

### 2. Dấu vết Khung Ngăn xếp (*Stack Frame Trace*) & *Guard Page*

Hãy theo dõi biến động thực tế của thanh ghi `SP` (*Stack Pointer*) khi `main()` gọi `run_bmi_session()` → `compute_bmi(68.5, 1.72)`:

```text
ĐỈNH STACK (Địa chỉ thấp — Stack mọc hướng đi xuống trên x86-64 / ARM64)
  ▲
  │  ┌────────────────────────────────────────────────────────────────┐
  │  │ [Stack Frame: compute_bmi]                                     │
  │  │   weight_kg: f64 (8B) | height_m: f64 (8B) | bmi: f64 (8B)     │ <- SP trỏ tại đây khi tính
  │  ├────────────────────────────────────────────────────────────────┤
  │  │ [Stack Frame: run_bmi_session]                                 │
  │  │   line_buf: String (ptr|len|cap = 3 từ)                        │ <- SP nhảy về đây ngay khi
  │  ├────────────────────────────────────────────────────────────────┤    `compute_bmi` thoát!
  │  │ [Stack Frame: main]                                            │
  │  │   sample: String (3 từ) | anatomy: StringMemoryAnatomy         │
  │  └────────────────────────────────────────────────────────────────┘
ĐÁY STACK (Địa chỉ cao)
........................................................................
[OS GUARD PAGE]: Vùng đệm cấm đọc/ghi do OS bảo vệ. Đệ quy vô hạn đụng trang này -> Stack Overflow!
```

Hai đặc điểm phần cứng bạn phải nhớ suốt đời khi viết Rust:
1. **Cấp phát & Giải phóng trên Stack là $O(1)$ tức thì**: Không cần tìm ô trống, không phân mảnh bộ nhớ. Thoát hàm chỉ việc cộng lại kích thước khung vào thanh ghi `SP` — toàn bộ biến cục bộ tự động hết hiệu lực.
2. **Dung lượng Stack hữu hạn (~`2`–`8` MB/luồng)**: Đừng cấp phát mảng khổng lồ `[0_u8; 10_000_000]` trực tiếp trên Stack hoặc đệ quy không giới hạn độ sâu; dữ liệu lớn hay kích thước động thuộc về vùng nhớ **Heap** (`Vec`, `String`, `Box`).

### 3. Giải phẫu Bộ nhớ `String` vs `&str` trên Stack và Heap (*Aquascope Layout*)

Rất nhiều người mới thắc mắc: *"Tại sao `size_of_val(&String::from("Xin chào dài 100 ký tự"))` vẫn chỉ ra đúng `24` byte trên máy 64-bit (`3 * size_of::<usize>()`)?"* Hãy soi sơ đồ bộ nhớ thật:

```text
TRÊN STACK                                          TRÊN HEAP (hoặc RODATA)
┌────────────────────────────────────┐              ┌───────────────────────────────────────┐
│ String ("Rust 2024", cap=16)       │              │ [ R u s t   2 0 2 4 | _ _ _ _ _ _ ]   │
│  ptr: 0x6000_01a0_0000  (8B) ──────┼─────────────►│   ↑ 9 byte dùng     ↑ 7 byte dự phòng │
│  len: 9                 (8B)       │              └───────────────────────────────────────┘
│  cap: 16                (8B)       │
└────────────────────────────────────┘              ┌────────────────────────────┐
                                                    │ RODATA (Tĩnh trong binary) │
┌────────────────────────────────────┐              │ [ R O D A T A ]            │
│ &str ("RODATA") — Fat Pointer      │              │   ↑ chỉ đọc suốt đời app   │
│  ptr: 0x0001_0420_0810  (8B) ──────┼─────────────►└────────────────────────────┘
│  len: 6                 (8B)       │
└────────────────────────────────────┘
```

- **`String` sở hữu bộ đệm trên Heap** (`3 * usize` byte trên Stack: `ptr`, `len`, `capacity`): Có thể mở rộng (`push_str`), co lại, chỉnh sửa và **tự động gọi bộ giải phóng Heap khi biến ra khỏi tầm vực (nguyên lý *RAII / Drop*)** — chính là gốc rễ của **Quyền sở hữu (Ownership)** mà bạn sẽ khám phá chi tiết ở [Chương 06](./chuong_06.md).
- **`&str` chỉ là "Con trỏ Béo" (*Fat Pointer*) đi mượn** (`2 * usize` byte trên Stack: `ptr` + `len`): Không sở hữu bộ đệm, không có trường `capacity`, không giải phóng gì khi biến mất. Một `&str` có thể trỏ tới vùng nhớ tĩnh RODATA (`"RODATA"`) hoặc mượn trực tiếp một đoạn bên trong một `String` trên Heap!
- **Tại sao không thể viết `size_of::<str>()`?** Kiểu gốc `str` (không có dấu `&`) là kiểu **Không xác định kích thước lúc biên dịch (*Unsized / DST*)** vì chuỗi dài ngắn khác nhau. Bạn luôn giữ nó gián tiếp qua `&str` hoặc `Box<str>` (`E0277` nếu cố đo trực tiếp `str`).

<details>
<summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Quan sát hai lệnh sau trên máy 64-bit (`usize = 8` byte):
```rust
let s1 = String::new();
let s2 = String::with_capacity(64);
```
`s1` và `s2` chiếm bao nhiêu byte trên **Stack** và bao nhiêu byte trên **Heap** ngay tại thời điểm khởi tạo?

- **Phân tích**: Cả `s1` lẫn `s2` đều nằm đúng **`24` byte (`3 * 8`) trên Stack** cho 3 trường `ptr`, `len`, `capacity`.
- Tuy nhiên trên **Heap**: `String::new()` cực kỳ thông minh — nó đặt `capacity = 0` và **`0` byte được cấp phát trên Heap** cho tới khi bạn đẩy ký tự không rỗng đầu tiên vào (`trace_string_growth(&[""], 0)` giữ nguyên `capacity == 0`)! Ngược lại, `String::with_capacity(64)` yêu cầu OS/allocator cấp ngay **ít nhất `64` byte trên Heap** để mọi lần `push_str` trong ngân sách `64` byte không phải sao chép chuyển nhà giữa chừng.
</details>

### 4. Tái cấp phát Bộ đệm `String` & Kỹ thuật Tối ưu `with_capacity` / `.clear()`

Khi một `String` hết `capacity` (`len + new_bytes > capacity`), hàm cấp phát Heap không thể lúc nào cũng nới thêm ngay sát vách cũ vì ô nhớ hàng xóm có thể đang bị biến khác chiếm giữ. Nó phải thực hiện 3 công đoạn đắt đỏ:
1. Yêu cầu Heap allocator một vùng nhớ mới **lớn hơn** (thường **nhân đôi sức chứa**: $16 \to 32 \to 64 \to 128 \dots$).
2. **Sao chép toàn bộ `len` byte dữ liệu cũ** sang vùng nhớ mới (`memcpy`).
3. Giải phóng khối Heap cũ.

Hãy đối chiếu từ hàm `trace_string_growth` trong `code/ch05/src/main.rs`:
- Khi tạo `String::new()` rồi gọi `push_str` nhiều lần -> xảy ra hàng loạt lần **tái cấp phát Heap** (`reallocated == true`).
- Khi ước lượng trước kích thước bằng **`String::with_capacity(64)`** -> **số lần tái cấp phát = `0`**, tiết kiệm cả CPU copy lẫn áp lực lên Heap allocator!
- Tương tự trong vòng lặp đọc từng dòng `reader.read_line(&mut line_buf)`: gọi **`line_buf.clear()`** đặt `len = 0` nhưng **giữ nguyên `capacity` trên Heap** (`test_14` trong `ch05`) — đọc 1 triệu dòng tệp log cũng chỉ cấp phát Heap **đúng 1 lần duy nhất**!

### 5. `std::io` Chuẩn Sản xuất: Buffering, `.flush()`, và Kiểm thử Qua `BufRead` + `Write`

Một sai lầm phổ biến khiến chương trình đọc bàn phím bị "đơ dòng nhắc":
- Khi gọi `print!("Nhập cân nặng (kg): ");` (không có `\n`), hệ điều hành dùng **Bộ đệm theo dòng (*Line Buffering*)** cho `stdout`: chữ vẫn nằm chờ trong bộ nhớ đệm, chưa hiện lên màn hình trong khi `stdin().read_line(...)` đã dừng lại chờ người dùng gõ! Giải pháp bắt buộc: luôn gọi **`io::stdout().flush()`** trước khi đọc!
- **Bí quyết tách rời I/O để 100% mã nguồn kiểm thử tự động được** (và chạy mượt trên cả native CLI lẫn `wasm32-wasip1`): Đừng viết cứng `io::stdin().read_line(...)` vào hàm nghiệp vụ rồi gắn `#[allow(dead_code)]` để lách CI! Thay vào đó, như hàm `read_positive_f64<R: BufRead, W: Write>` trong `code/ch05/src/main.rs`, hãy truyền trait **`R: BufRead`** và **`W: Write`**:
  - Trong app CLI thực tế: truyền `io::stdin().lock()` và `io::stdout().lock()`.
  - Trong unit tests (`test_09`..`test_13`, `test_24`): truyền **`std::io::Cursor::new("abc\n68.5\n")`** và **`Vec<u8>`** để kiểm thử cả nhập sai, retry, ký tự `\r\n` Windows, EOF và lỗi pipe mà không cần người ngồi gõ bàn phím!

<details>
<summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Tại sao hàm `read_positive_f64` tạo `let mut line_buf = String::with_capacity(32);` ở **bên ngoài** vòng lặp `loop` và gọi `line_buf.clear();` ở đầu mỗi vòng lặp, thay vì tạo `let mut line_buf = String::new();` ở bên trong vòng lặp?

- **Phân tích**:
  1. Nếu tạo `String::new()` bên trong vòng lặp, mỗi lần người dùng nhập sai và thử lại, `read_line` phải gọi allocator xin bộ nhớ Heap mới, dùng xong cuối vòng lại giải phóng (`Drop`).
  2. Khai báo `line_buf` ngoài vòng lặp và gọi **`line_buf.clear()`** ở đầu mỗi nhịp chỉ gán `len = 0` trên Stack, **giữ nguyên toàn bộ `capacity` trên Heap đã xin ở lần đầu** — vừa tái sử dụng bộ nhớ ngay lập tức, vừa tránh rò rỉ dữ liệu dòng cũ ghép nối vào dòng mới!
</details>

### 6. Cơ chế Cấp phát Heap, Quy ước Gọi Hàm (ABI), Monomorphization & Thứ tự `Drop` RAII

Để thực sự làm chủ hiệu năng và vòng đời bộ nhớ khi bước sang Hệ thống Sở hữu ở [Chương 06](./chuong_06.md), hãy nhìn sâu xuống bốn cơ chế vận hành bên dưới lớp API hàm và `std::io`:

1. **Quy ước Gọi Hàm (*Calling Convention / System V ABI*) giữa Stack và Thanh ghi**:
   - Không phải lúc nào gọi hàm cũng phải "đẩy cả tham số xuống RAM Stack". Trên kiến trúc x86-64 và Apple Silicon ARM64, các tham số nguyên/số thực nhỏ (như `weight_kg: f64`, `height_m: f64`, hoặc thậm chí cặp con trỏ 2 từ của `&str`) được `rustc` truyền **trực tiếp qua thanh ghi CPU** (`XMM0`, `XMM1`, `RDI`, `RSI`), và giá trị trả về nhỏ (`f64`, `&'static str`, struct nhỏ) cũng quay lại qua thanh ghi!
   - Chỉ khi struct quá lớn hoặc khi bạn lấy địa chỉ ô nhớ của biến, hoặc thanh ghi không đủ chứa toàn bộ biến cục bộ còn sống cùng lúc, phần dữ liệu đó mới thực sự rơi xuống vùng khung Stack vật lý (*register spill*). Tuy vậy, về mặt mô hình tư duy trong Rust, mọi biến có kích thước tĩnh không đi qua Heap đều tuân theo **vòng đời khung ngăn xếp (*Stack discipline*)**: vào khi hàm khởi chạy, ra và mất hiệu lực ngay khi khung hàm đóng lại.
2. **Tại sao `std::string::String` Không Dùng *SSO (Small String Optimization)* và Sức mạnh của `with_capacity`**:
   - Trong C++ (`std::string`), chuỗi ngắn dưới ~`15`–`22` byte thường được giấu trực tiếp ngay bên trong `struct` trên Stack (kỹ thuật *SSO*) để đỡ gọi `malloc`. Ngược lại, `String` của Rust **luôn giữ nguyên bố cục thuần nhất `ptr | len | capacity`** để giữ thao tác di chuyển (`move`) thành sao chép cố định `24` byte (trên 64-bit) mà không phải kiểm tra nhánh rẽ *"đang nằm trên Stack hay Heap?"*, đồng thời bảo đảm con trỏ tới dữ liệu Heap của `String` **không bị đổi địa chỉ** khi chuyển quyền sở hữu biến sang hàm khác!
   - Hệ quả thực hành rõ ràng: nếu bạn tạo hàng loạt `String` từ đầu bằng `push_str`, hãy dùng **`String::with_capacity`** (giảm số lần gọi allocator hệ điều hành từ $O(\log N)$ xuống $O(1)$), hoặc nếu chỉ cần giữ chuỗi hằng không thay đổi nội dung hãy giữ kiểu `&'static str` nằm ngay trong phân vùng RODATA với **0 cấp phát Heap**. Khi phải thu hẹp vĩnh viễn một bộ đệm khổng lồ đã đọc xong (ví dụ từ `512` byte xuống `"hi"` `2` byte như `test_15`), `.shrink_to_fit()` gợi ý allocator trả lại phần đuôi thừa.
3. **Thứ tự Giải phóng Tài nguyên RAII (`Drop`) Ngược Chiều Khai báo (Bước đệm Chương 06)**:
   - Ngay trước khi khung Ngăn xếp của một hàm bị thu hồi lúc kết thúc khối `{ ... }` hoặc lúc gặp `return`, `rustc` tự động chèn lời gọi `Drop::drop` cho mọi biến sở hữu tài nguyên Heap (như `String`, `Vec<u8>`, tệp mở `File`) theo **thứ tự ngược hoàn toàn với thứ tự khai báo (*LIFO Drop Order*)**: biến nào khai báo sau cùng sẽ được giải phóng trước tiên.
   - Quy tắc tất định này bảo đảm mọi tài nguyên mở sau phụ thuộc vào tài nguyên mở trước (chẳng hạn `BufReader` mượn/bọc bên ngoài một `Cursor` hay `File`) luôn được dọn dẹp an toàn trước khi tài nguyên gốc đóng lại — hoàn toàn không cần `try / finally` thủ công và không phụ thuộc vào nhịp quét ngẫu nhiên của Garbage Collector.
4. **Đánh đổi *Monomorphization* với `<R: BufRead, W: Write>` vs I/O Trực tiếp & `BufWriter`**:
   - Khi bạn định nghĩa hàm generic `read_positive_f64<R: BufRead, W: Write>`, mỗi kiểu cụ thể truyền vào (`BufReader<Cursor<&str>>` trong test vs `StdinLock` ngoài thực tế) sẽ được `rustc` sinh ra một bản mã máy riêng tối ưu chuyên biệt (*monomorphization*). Nhờ vậy bạn đạt được cả hai lợi ích tưởng chừng đối lập: **tính trừu tượng kiểm thử tự động 100%** trong bộ test mà **không mất bất kỳ chi phí nhảy hàm ảo (*dynamic dispatch*) nào** lúc chạy thật!
   - Cũng cần lưu ý chi phí lời gọi hệ thống (*syscall overhead*): mỗi lần gọi `write!` thẳng lên `stdout` không đệm khi đang chuyển hướng ra tệp hoặc ghi hàng nghìn dòng nhỏ sẽ phát sinh một syscall `write` chuyển ngữ cảnh vào nhân hệ điều hành. Nếu cần xuất hàng loạt dòng báo cáo tốc độ cao, bọc bộ ghi trong `std::io::BufWriter::new(io::stdout().lock())` rồi chỉ `.flush()` đúng một lần cuối phiên giúp gom hàng nghìn dòng vào một bộ đệm `8 KB` — nhanh hơn hàng chục lần trong thực tế kỹ nghệ hệ thống.

### 7. Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

| Khía cạnh kỹ thuật | `C / C++` | `Python` | `Go` | `Rust 2024` |
|---|---|---|---|---|
| **Hàm trả về mặc định** | Bắt buộc từ khóa `return` | `return` (thiếu -> `None`) | Bắt buộc `return` | **Biểu thức đuôi không `;`** hoặc `return` khi thoát sớm |
| **Stack vs Heap** | Dev tự quyết (`malloc`/`free`) — dễ *Use-After-Free* | Mọi giá trị nằm trên Heap + GC | Trình biên dịch đoán qua *Escape Analysis* + GC | Rạch ròi: kích thước cố định trên Stack; `String`/`Vec` sở hữu Heap, giải phóng qua RAII (**0 GC**) |
| **Truyền chuỗi an toàn** | Con trỏ thô `char*` (cần `strlen` $O(N)$) | `str` bất biến trên Heap | `string` (header `ptr|len` trên Stack) | **`&str`** (Fat pointer `ptr|len` bất biến, $O(1)$ lấy độ dài) vs **`String`** (`ptr|len|cap`) |
| **Kiểm thử I/O chuẩn** | Hardcode `scanf`/`fgets` dễ tràn buffer | Patch `builtins.input` bằng mock | Tiêm `io.Reader` / `io.Writer` | Tiêm generic **`R: BufRead` + `W: Write`** (Zero-cost monomorphization!) |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Gọi `String::new()` liên tục trong vòng lặp tạo báo cáo lớn**:
   - ❌ **Đối mẫu**: Dùng `let mut log = String::new();` rồi push hàng trăm phần tử mà đã biết trước xấp xỉ độ dài.
   - ✅ **Chuẩn mực**: Dùng `String::with_capacity(estimated_bytes)` (giảm tái cấp phát Heap xuống `0`) và tái sử dụng buffer bằng `.clear()` khi lặp.
2. **Nhận tham số `&String` thay vì `&str` trong hàm chỉ đọc**:
   - ❌ **Đối mẫu**: `fn count_words(text: &String)` — ép mọi nơi gọi đang có chuỗi tĩnh `"hello"` phải gọi `.to_string()` cấp phát Heap vô ích!
   - ✅ **Chuẩn mực**: Luôn viết `fn count_words(text: &str)` khi chỉ đọc — nhận được **cả** `"hello"` tĩnh lẫn `&my_string` nhờ *Deref coercion* (từ `ch06–07`).
3. **Hardcode `io::stdin()` khiến hàm không viết nổi test**:
   - ❌ **Đối mẫu**: Nhúng thẳng `io::stdin()` vào hàm tính toán rồi gắn `#[allow(dead_code)]` né kiểm tra CI.
   - ✅ **Chuẩn mực**: Tách hàm nhận `<R: BufRead, W: Write>`, tiêm `Cursor` trong unit tests và `stdin.lock()` / `stdout.lock()` ngoài `main()`.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Hãy chạy 5 thí nghiệm độc lập dưới đây để tự kiểm chứng trực tiếp Stack, Heap, `String` và `std::io`:

### Thí nghiệm 1: Biểu thức Đuôi Hàm & Thoát sớm với `Result`

```rust
fn calc_bmi(weight_kg: f64, height_m: f64) -> Result<f64, &'static str> {
    if weight_kg <= 0.0 || height_m <= 0.0 {
        return Err("cân nặng và chiều cao phải dương");
    }
    Ok(weight_kg / (height_m * height_m)) // Không có `;` -> trả về trực tiếp
}

fn main() {
    assert!(calc_bmi(0.0, 1.7).is_err());
    let bmi = calc_bmi(68.5, 1.72).expect("dữ liệu hợp lệ");
    println!("BMI = {bmi:.2}");
}
```

### Thí nghiệm 2: Đo Stack Frame và Kích thước Word Của `String` vs `&str`

```rust
use std::mem::{size_of, size_of_val};

fn main() {
    let w = size_of::<usize>();
    let _static_slice: &str = "Xin chào RODATA";
    let heap_string = String::from("Xin chào Heap với độ dài bất kỳ vượt xa 24 byte!");

    assert_eq!(size_of::<&str>(), 2 * w);          // Fat pointer: ptr + len
    assert_eq!(size_of_val(&heap_string), 3 * w);  // Stack header: ptr + len + capacity
    println!("Stack &str = {}B | Stack String = {}B | Heap len = {}B",
        size_of::<&str>(), size_of_val(&heap_string), heap_string.len());
}
```

### Thí nghiệm 3: Đếm Số lần Tái cấp phát Heap: `new()` vs `with_capacity()`

```rust
fn main() {
    let mut dynamic = String::new();
    let mut reallocs = 0;
    for chunk in ["Rust", " ", "2024", " Stack", " &", " Heap", " Optimization"] {
        let prev = dynamic.capacity();
        dynamic.push_str(chunk);
        if dynamic.capacity() > prev {
            reallocs += 1;
        }
    }

    let mut preallocated = String::with_capacity(64);
    let cap_init = preallocated.capacity();
    preallocated.push_str(&dynamic);
    assert_eq!(preallocated.capacity(), cap_init); // Không tái cấp phát lần nào!
    println!("String::new realloc={reallocs} lần | with_capacity(64) realloc=0 lần");
}
```

### Thí nghiệm 4: Tái sử dụng Bộ đệm Line bằng `.clear()` Tránh Cấp phát Lặp

```rust
fn main() {
    let mut buf = String::with_capacity(32);
    let cap0 = buf.capacity();
    for line in ["dòng một", "dòng hai", "dòng ba"] {
        buf.clear(); // Đặt len = 0 nhưng giữ nguyên capacity trên Heap!
        buf.push_str(line);
        assert_eq!(buf.capacity(), cap0);
        println!("Đang xử lý: \"{buf}\" (len={}, cap={})", buf.len(), buf.capacity());
    }
}
```

### Thí nghiệm 5: Kiểm thử Giao tiếp `BufRead` / `Write` Bằng `std::io::Cursor`

```rust
use std::io::{BufRead, Cursor, Write};

fn greet_user<R: BufRead, W: Write>(r: &mut R, w: &mut W) -> std::io::Result<String> {
    write!(w, "Tên bạn: ")?;
    w.flush()?;
    let mut name = String::new();
    r.read_line(&mut name)?;
    let clean = name.trim().to_string();
    writeln!(w, "Chào {clean}!")?;
    Ok(clean)
}

fn main() {
    let mut input = Cursor::new("Minh\n");
    let mut output = Vec::new();
    let user = greet_user(&mut input, &mut output).unwrap();
    assert_eq!(user, "Minh");
    assert_eq!(String::from_utf8(output).unwrap(), "Tên bạn: Chào Minh!\n");
    println!("Đã kiểm thử I/O tự động thành công!");
}
```

> **Mã nguồn chuẩn thực hành đầy đủ (`code/ch05/src/main.rs`)**: Cài đặt hoàn chỉnh bộ tính BMI `compute_bmi`/`body_status`, trình theo dõi tăng trưởng Heap `trace_string_growth`, giải phẫu bộ nhớ `inspect_string_vs_slice`, đọc số an toàn `read_positive_f64<R: BufRead, W: Write>` và phiên `run_bmi_session` kèm **24 unit tests**. Chạy `cd code && cargo run -p ch05` và `cd code && cargo test -p ch05` để kiểm chứng toàn bộ.

### Giải phẫu Kiến trúc Crate `ch05` & Tính Di động Giữa 64-bit / `wasm32`

Crate `code/ch05/src/main.rs` giải quyết triệt để hai vấn đề thường bị bỏ sót trong sách nhập môn Rust: **khả năng kiểm thử tự động các hàm I/O** và **tính đúng đắn khi chạy chéo giữa kiến trúc 64-bit và 32-bit WebAssembly**:
1. **`compute_bmi` & `body_status` (Phân tách Tầng Thuần Hàm và Ngưỡng Không Hở)**: Hàm tính toán kiểm tra cả `weight_kg.is_finite()` lẫn `bmi.is_finite()` (phòng trường hợp chiều cao cực nhỏ $10^{-20}$ chia ra `INFINITY`), còn `body_status` dùng các điều kiện nối tiếp `< 18.5`, `< 25.0`, `< 30.0`, `else` để các mốc thực `18.49`, `18.5`, `24.99`, `25.0`, `29.99`, `30.0` không bao giờ rơi vào khoảng trống. Đáng chú ý, trả về `&'static str` giúp mọi nhãn kết luận nằm hoàn toàn trong vùng RODATA — **0 byte Heap được cấp phát**.
2. **`trace_string_growth` & `inspect_string_vs_slice` (Đo Kích thước Theo `size_of::<usize>()`)**: Một sai lầm phổ biến là viết cứng `assert_eq!(size_of::<String>(), 24)` trong bộ test! Con số `24` byte chỉ đúng trên CPU `64-bit` (`3 * 8` byte); nếu biên dịch sang mục tiêu WebAssembly `wasm32-wasip1` (`usize = 4` byte), kích thước thẻ `String` chỉ còn **`12` byte (`3 * 4`)** và `&str` chỉ còn **`8` byte (`2 * 4`)**! Cách viết `3 * size_of::<usize>()` và `2 * size_of::<usize>()` trong `test_06` bảo đảm toàn bộ chứng minh kiến trúc luôn đúng trên mọi máy tính lẫn máy ảo WASM trình duyệt.
3. **`read_positive_f64<R: BufRead, W: Write>` & `run_bmi_session` (Loại bỏ `#[allow(dead_code)]` Nhờ Tiêm Phụ Thuộc I/O)**: Trong phiên bản thô sơ trước đây, hàm đọc bàn phím bị cô lập vì gọi trực tiếp `io::stdin()`. Phiên bản mới nhận hai tham số generic `reader: &mut R` và `writer: &mut W`:
   - Luôn gọi `writer.flush()` ngay sau `write!(writer, "{prompt}")` vì cả Terminal TTY (đệm theo dòng khi thiếu `\n`) lẫn pipe chuyển hướng tệp (đệm theo khối 4–8 KB) đều có thể giữ câu hỏi trong bộ nhớ đệm mà chưa đẩy ra màn hình.
   - Khi đọc bằng `reader.read_line(&mut line_buf)`, giá trị trả về `Ok(0)` là tín hiệu chuẩn của **End-Of-File (EOF)** — hàm dừng ngay lập tức thay vì lặp vô hạn như nhiều mã sơ khai hay mắc phải khi chạy trong script tự động.
   - Nhờ tái sử dụng một `line_buf` duy nhất với `.clear()`, cả chuỗi nhập sai nhiều lần (`"abc\n-10\n68.5\n1.72\n"`) đều chạy mượt mà trong `main()` lẫn `24` unit tests trên `Cursor` và mock `AlwaysFailWriter` (kiểm chứng đường lan truyền lỗi `broken pipe`) mà không cần bất kỳ thuộc tính `#[allow(dead_code)]` nào.

#### Phân biệt Đệm Ngăn xếp *TTY* vs *Pipe* & Tối ưu bằng `BufWriter`
Trong hệ điều hành POSIX và Windows, luồng chuẩn `stdout` tự động đổi cơ chế đệm tùy nơi gắn đầu ra: khi chạy trực tiếp trên màn hình dòng lệnh (*TTY*), `stdout` xả ngay mỗi khi gặp ký tự xuống dòng `\n`; nhưng khi bạn chạy `ch05 > out.txt` (chuyển hướng sang *Pipe/File*), `stdout` chuyển sang đệm khối lớn để giảm số lần chuyển ngữ cảnh vào nhân OS (*syscall*). Khi chuyển sang viết công cụ CLI tốc độ cao xuất hàng trăm nghìn dòng văn bản hoặc JSON (các chương xử lý tệp và dữ liệu lớn ở phần sau), việc giữ một `BufWriter` bên ngoài vòng lặp rồi gọi `.flush()` một lần cuối cùng là kỹ năng nền tảng không thể thiếu để giữ thông lượng tối đa.

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục nhanh |
|---|---|---|---|
| **E0308** | `mismatched types: expected 'f64', found '()'` | Thân hàm trả về kiểu nhưng dòng cuối lại đặt dấu `;` khiến nó trả về `()`. | Xóa dấu `;` ở dòng biểu thức cuối thân hàm. |
| **E0061** | `this function takes 2 arguments but 1 argument was supplied` | Gọi hàm truyền thiếu hoặc thừa tham số so với chữ ký `fn`. | Bổ sung hoặc chỉnh đúng số lượng tham số theo định nghĩa hàm. |
| **E0596** | `cannot borrow 'buf' as mutable, as it is not declared as mutable` | Truyền `&mut buf` vào `read_line(&mut buf)` trong khi biến khai báo `let buf = String::new();` thiếu `mut`. | Đổi thành `let mut buf = String::new();`. |
| **E0277** | `the size for values of type 'str' cannot be known at compilation time` | Truyền `str` trần vào tham số hàm hoặc `size_of::<str>()` thay vì dùng `&str`. | Dùng tham chiếu mượn `&str` hoặc `String`. |

### Chẩn đoán Thực tế Khi Đặt Dấu `;` Cuối Hàm (`E0308`) & Thiếu `mut` Khi Cho Mượn (`E0596`)

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (dùng `rust,ignore` để minh hoạ):
fn square(x: i32) -> i32 {
    x * x; // E0308: dấu ';' làm thân hàm trả về Unit `()`!
}

fn read_name() {
    let buf = String::new();
    std::io::stdin().read_line(&mut buf).unwrap(); // E0596: thiếu `mut` ở `buf`!
}
```

Đầu ra chẩn đoán từ `rustc`:

```text
error[E0308]: mismatched types
 --> src/main.rs:2:23
  |
2 | fn square(x: i32) -> i32 {
  |    ------            ^^^ expected `i32`, found `()`
3 |     x * x;
  |          - help: remove this semicolon to return this value

error[E0596]: cannot borrow `buf` as mutable, as it is not declared as mutable
 --> src/main.rs:8:32
  |
8 |     std::io::stdin().read_line(&mut buf).unwrap();
  |                                ^^^^^^^^ cannot borrow as mutable
  |
help: consider changing this to be mutable
  |
7 |     let mut buf = String::new();
  |         +++
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ
1. **Hàm Rust đòi hỏi chữ ký rõ ràng**: Không suy luận kiểu qua biên hàm; dòng cuối không có `;` trả kết quả tức thì.
2. **Stack $O(1)$ nhưng giới hạn dung lượng**: Mọi giá trị biết chắc kích thước nằm trên Stack Frame; giải phóng tự động ngay khi thoát hàm.
3. **Giải phẫu `String` vs `&str`**: `String` giữ 3 word trên Stack (`ptr | len | capacity`) và sở hữu bộ đệm Heap; `&str` chỉ là 2 word (`ptr | len`) đi mượn.
4. **Dùng `with_capacity` và `.clear()` để tránh tái cấp phát Heap**: Giảm copy bộ nhớ thừa từ `N` lần về `0` lần.
5. **Tách I/O qua `<R: BufRead, W: Write>`**: Luôn `.flush()` sau khi in prompt chưa xuống dòng, và kiểm thử luồng nhập/xuất dễ dàng qua `std::io::Cursor`.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Hàm Đọc Số Nguyên Giới hạn Biên qua `BufRead` / `Write`)**:
   Viết hàm `read_u16_in_range<R: BufRead, W: Write>(reader: &mut R, writer: &mut W, min: u16, max: u16) -> Result<u16, String>` tái sử dụng một `String` buffer qua `.clear()` để đọc số nguyên `u16` nằm trong đoạn `[min, max]`, tự động yêu cầu nhập lại nếu sai định dạng hoặc ngoài đoạn, và báo lỗi rõ nếu gặp EOF.

2. **Bài tập 2 (Bộ Đếm Chi phí Tái cấp phát `String` Bằng `trace_string_growth`)**:
   Sử dụng hàm `trace_string_growth` của `ch05`, viết hàm `compare_heap_efficiency(chunks: &[&str]) -> (usize, usize, usize)` trả về `(tổng_byte_cuối, số_lần_realloc_mặc_định, số_lần_realloc_khi_đặt_trước)` trong đó lần gọi thứ hai tính tổng độ dài trước rồi truyền đúng con số đó vào `preallocate`. Chứng minh kết quả đạt đúng `0` lần tái cấp phát.

3. **Bài tập 3 (Xử lý Hàng loạt Hồ sơ BMI Từ Nguồn CSV `BufRead`)**:
   Kết hợp `compute_bmi` và `body_status` của `ch05`, viết hàm `process_bmi_csv<R: BufRead>(reader: &mut R) -> Result<Vec<BmiReport>, String>` đọc từng dòng định dạng `"<weight_kg>,<height_m>"` (bỏ qua dòng trống hoặc comment `#`), trả `Err` kèm số dòng nếu sai cú pháp hoặc không dương.

---

### Gợi ý & Lời giải

<details>
<summary><b>Bài tập 1 — Gợi ý</b></summary>

Khai báo `let mut buf = String::with_capacity(16);` ngoài `loop`. Mỗi lượt gọi `buf.clear(); if reader.read_line(&mut buf)? == 0 { return Err(...); }`. Parse sang `u16` và kiểm tra `(min..=max).contains(&v)`.
</details>

<details>
<summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
fn read_u16_in_range<R: BufRead, W: Write>(
    reader: &mut R,
    writer: &mut W,
    min: u16,
    max: u16,
) -> Result<u16, String> {
    if min > max {
        return Err(format!("khoảng biên không hợp lệ [{min}, {max}]"));
    }
    let mut buf = String::with_capacity(16);
    loop {
        buf.clear();
        let n = reader
            .read_line(&mut buf)
            .map_err(|e| format!("lỗi đọc I/O: {e}"))?;
        if n == 0 {
            return Err("gặp EOF trước khi nhận số u16 hợp lệ".to_string());
        }
        let trimmed = buf.trim();
        if let Ok(val) = trimmed.parse::<u16>()
            && (min..=max).contains(&val)
        {
            return Ok(val);
        }
        writeln!(writer, "Giá trị '{trimmed}' phải thuộc [{min}, {max}].")
            .map_err(|e| format!("lỗi ghi: {e}"))?;
    }
}

fn main() {
    let mut r = Cursor::new("5\n9999\nabc\n80\n");
    let mut w = Vec::new();
    let port = read_u16_in_range(&mut r, &mut w, 20, 443).unwrap();
    assert_eq!(port, 80);
    assert!(String::from_utf8(w).unwrap().contains("phải thuộc [20, 443]"));
    println!("Đọc u16 hợp lệ sau retry: {port}");
}
```
</details>

<details>
<summary><b>Bài tập 2 — Gợi ý</b></summary>

Tính `let total_len: usize = chunks.iter().map(|c| c.len()).sum();`, gọi `trace_string_growth(chunks, 0)` và `trace_string_growth(chunks, total_len)`, rồi đếm `.filter(|s| s.reallocated).count()`.
</details>

<details>
<summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
fn compare_heap_efficiency(chunks: &[&str]) -> (usize, usize, usize) {
    let total_len: usize = chunks.iter().map(|c| c.len()).sum();
    let without = trace_string_growth(chunks, 0);
    let with_prealloc = trace_string_growth(chunks, total_len);
    let reallocs_without = without.iter().filter(|s| s.reallocated).count();
    let reallocs_with = with_prealloc.iter().filter(|s| s.reallocated).count();
    (total_len, reallocs_without, reallocs_with)
}

fn main() {
    let chunks = ["alpha", "-", "1234567890", "-", "telemetry", "-", "payload-end"];
    let (total, r0, r1) = compare_heap_efficiency(&chunks);
    assert!(r0 >= 2);
    assert_eq!(r1, 0);
    println!("Tổng {total}B: mặc định realloc={r0}, đặt trước đúng tổng độ dài realloc={r1}");
}
```
</details>

<details>
<summary><b>Bài tập 3 — Gợi ý</b></summary>

Duyệt `reader.lines().enumerate()`, bỏ qua dòng trống hoặc `#`. Dùng `.split_once(',')` để tách `w_str` và `h_str`, parse `f64`, gọi `compute_bmi(w, h)` và `body_status(bmi)` của `ch05`.
</details>

<details>
<summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
fn process_bmi_csv<R: BufRead>(reader: &mut R) -> Result<Vec<BmiReport>, String> {
    let mut reports = Vec::new();
    for (idx, line_res) in reader.lines().enumerate() {
        let line_no = idx + 1;
        let line = line_res.map_err(|e| format!("dòng {line_no}: lỗi đọc: {e}"))?;
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let (w_s, h_s) = trimmed
            .split_once(',')
            .ok_or_else(|| format!("dòng {line_no}: thiếu dấu ',' phân tách"))?;
        let weight_kg: f64 = w_s
            .trim()
            .parse()
            .map_err(|_| format!("dòng {line_no}: cân nặng không hợp lệ '{w_s}'"))?;
        let height_m: f64 = h_s
            .trim()
            .parse()
            .map_err(|_| format!("dòng {line_no}: chiều cao không hợp lệ '{h_s}'"))?;
        let bmi = compute_bmi(weight_kg, height_m)
            .map_err(|e| format!("dòng {line_no}: {e}"))?;
        let status = body_status(bmi);
        reports.push(BmiReport {
            weight_kg,
            height_m,
            bmi,
            status,
            summary_line: format!("BMI={bmi:.2} | {status}"),
        });
    }
    Ok(reports)
}

fn main() {
    let csv = "# weight_kg, height_m\n68.5, 1.72\n50.0, 1.70\n";
    let mut cursor = Cursor::new(csv);
    let reports = process_bmi_csv(&mut cursor).unwrap();
    assert_eq!(reports.len(), 2);
    assert!(reports[0].status.starts_with("Thể trạng lý tưởng"));
    assert!(reports[1].status.starts_with("Thiếu cân"));
    println!("Đã xử lý {} hồ sơ BMI từ CSV thành công!", reports.len());
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Steve Klabnik & Carol Nichols — *The Rust Programming Language* (No Starch Press, Ch. 1–4: Cài đặt Cargo, Kiểu dữ liệu, Luồng điều khiển, Hàm & Stack/Heap).
2. Randal E. Bryant & David R. O'Hallaron — *Computer Systems: A Programmer's Perspective (CS:APP)*, 3rd ed. (Pearson, Ch. 1–3: Biểu diễn nhị phân & Bố cục bộ nhớ tiến trình).
3. The Rust Project — *The Cargo Book & The Rust Reference* (<https://doc.rust-lang.org/cargo/>).
