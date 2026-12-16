# Chương 04: Điều khiển dòng chảy: Rẽ nhánh và Vòng lặp (Control Flow: If/Else and Loops)

## Giới thiệu & Mục tiêu học tập

Trong các hệ thống thực tế, hàng loạt sự cố nghiêm trọng bắt nguồn ngay từ những cấu trúc rẽ nhánh và vòng lặp tưởng như cơ bản nhất. Ở C/C++, lỗi *dangling else* hoặc gõ nhầm toán tử gán `if (status = 0)` thay vì `if (status == 0)` từng vô hiệu hóa cơ chế xác thực quyền truy cập mà trình biên dịch vẫn cho qua. Ở JavaScript hay Python, quy tắc ép chân lý ngầm (*Truthy/Falsy*) biến chuỗi `"0"` hoặc mảng `"false"` thành `true`, dẫn tới logic kiểm tra cấu hình rẽ sai hướng. Còn với vòng lặp đếm chỉ số thủ công kiểu `for (i = 0; i <= len; i++)`, chỉ một dấu `<=` thừa đủ gây đọc tràn bộ đệm!

Rust khắc phục tận gốc bốn bẫy kinh điển đó ngay từ thiết kế ngữ pháp: **`if` và `match` là biểu thức trả về giá trị**, **nghiêm cấm hoàn toàn Truthy/Falsy** (bắt buộc điều kiện `bool`), **dừng kiểu vét cạn trên `match`**, và vòng lặp **`for` duyệt trực tiếp qua iterator/range** vừa loại bỏ lỗi off-by-one vừa cho phép LLVM triệt tiêu kiểm tra biên thừa lúc biên dịch. Kết hợp với cơ chế **Never Type (`!`)**, **nhãn vòng lặp (`'outer:`)** và **nhãn khối biểu thức (`'block: { break 'block val; }`)**, mã điều khiển dòng chảy trong Rust đạt độ rõ ràng và an toàn tuyệt đối.

Mục tiêu học tập của chương này:
- Phân biệt rạch ròi giữa Câu lệnh (`Statement`) và Biểu thức (`Expression`) cùng kiểu Đơn vị `()`.
- Sử dụng `if / else if / else` như biểu thức gắn biến và áp dụng kỷ luật kiểu `bool`.
- Viết nhánh `match` vét cạn với dải giá trị, mẫu kết hợp và điều kiện canh gác.
- Thành thạo `loop` trả giá trị, `while` có điều kiện và `for .. in` tối ưu bounds-check.
- Áp dụng nhãn vòng lặp `'outer` và nhãn khối biểu thức `'block` thoát đa tầng sạch sẽ.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Hãy liên kết bốn cấu trúc điều khiển dòng chảy với một **trung tâm điều hành phóng tàu vũ trụ tự động** — nơi mọi quyết định phải rõ ràng, có ngưỡng an toàn và không được phép mơ hồ:

```
┌───────────────────────────────────────────────────────────────────────────────────┐
│                 TRẠM ĐIỀU HÀNH PHÓNG TÊN LỬA & 4 MÔ HÌNH DÒNG CHẢY                │
├───────────────────────────────────────────────────────────────────────────────────┤
│    CỔNG KIỂM SOÁT (`if`) │     MÁY BƠM ÁP SUẤT (`loop`)  │   BĂNG CHUYỀN (`for`)  │
│                          │                               │                        │
│ - Điều kiện PHẢI là      │ - Bơm từng nhịp không dừng    │ - Lấy từng phần tử có  │
│   Đúng/Sai rõ (`bool`)   │   cho tới khi khóa ngưỡng     │   thực trên danh sách  │
│ - Nhánh Đúng và Sai trả  │ - Thoát và MANG GIÁ TRỊ ÁP    │ - Không bao giờ bước   │
│   về CÙNG kiểu kết quả   │   SUẤT về (`break psi;`)      │   hụt ra ngoài mảng    │
└──────────────────────────┴───────────────────────────────┴────────────────────────┘
```

- **Đèn báo `if / else` là công tắc hai cực bắt buộc**: Trung tâm điều khiển không chấp nhận tín hiệu *"hơi đúng"* (`"0"` hay `42`). Cảm biến phải trả về đúng hoặc sai (`bool`). Hơn nữa, nếu rẽ nhánh chọn báo cáo cho màn hình trưởng trạm, cả nhánh thuận lẫn nhánh ngược đều phải xuất ra cùng một định dạng báo cáo (cùng kiểu dữ liệu).
- **Vòng `loop` giống buồng nén thủy lực có van xả trả kết quả**: Bạn chưa biết chính xác cần bao nhiêu lần bơm mới đạt ngưỡng `100` PSI, nhưng chắc chắn bơm thành công sẽ mang chính con số áp suất cuối cùng ra gắn vào bảng điều khiển (`let final_psi = loop { ... break psi; };`).
- **Vòng `while` giống bộ sạc ắc-quy theo dõi ngưỡng**: Chừng nào pin còn dưới ngưỡng an toàn (`while cur != 1`), bộ sạc còn chạy tiếp một bước — không có giá trị trả về, chỉ dừng khi điều kiện trở thành `false`.
- **Nhãn `'stage_scan` giống nút tắt khẩn cấp toàn trạm (*E-Stop*)**: Khi đang kiểm tra 4 cảm biến bên trong tầng 2 của tên lửa 3 tầng mà phát hiện nhiệt độ chạm ngưỡng đỏ, kỹ sư không chỉ thoát khỏi cảm biến đó mà nhấn thẳng nút ngắt thoát ra ngoài cả 3 tầng ngay lập tức (`break 'stage_scan;`).

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Ranh giới Ngữ pháp Cốt tử: Câu lệnh (*Statement*) vs Biểu thức (*Expression*)

Rust thuộc dòng họ **ngôn ngữ hướng biểu thức (*expression-oriented language*)**. Mọi khối `{ ... }`, `if/else`, `loop` và `match` đều có thể **tính ra một giá trị**:

```text
Đoạn mã Rust                            Loại cú pháp    Giá trị / Kiểu sinh ra
--------------------------------------  --------------  -------------------------------
let a = 5;                              Statement       Không có giá trị (gắn binding)
5 + 10                                  Expression      15 (kiểu i32)
{ let k = 3; k * 2 }                    Expression      6  (biểu thức đuôi không có `;`)
{ let k = 3; k * 2; }                   Block + `;`     () (dấu `;` biến nó thành Unit `()`)
```

**Tại sao một dấu chấm phẩy `;` thừa ở dòng cuối khối `{ ... }` lại gây lỗi biên dịch ngay?**
Trong C hoặc Java, `;` chỉ là dấu kết thúc dòng vô hại. Trong Rust, đặt dấu `;` ngay sau một biểu thức có nghĩa là: **"hãy thực thi biểu thức đó, vứt bỏ kết quả của nó đi, và biến cả khối này thành kiểu Đơn vị `()` (Unit)"**! Nếu biến hứng bên ngoài đang chờ `i32` mà khối lại kết thúc bằng `;`, trình biên dịch chặn ngay lập tức (`E0308: expected i32, found ()`).

<details>
<summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Quan sát đoạn mã sau và dự đoán giá trị hoặc lỗi biên dịch:

```rust,ignore
let bonus = if wind_kmh < 40 {
    let base = 100;
    base + 20;
} else {
    50
};
```

- **Phân tích**: Đoạn mã **không biên dịch được (`E0308`)!**
- Ở nhánh `if`, dòng cuối `base + 20;` mang dấu chấm phẩy `;`, biến toàn bộ nhánh `if` thành kiểu **`()`**. Trong khi đó, nhánh `else` trả về **`50` (kiểu `{integer}`)**. Rust phát hiện `if` (`()`) và `else` (số nguyên) **khác kiểu nhau** nên dừng ngay tại bước kiểm tra kiểu. Chỉ cần xóa dấu `;` ở dòng `base + 20` là mọi thứ biên dịch sạch với `bonus = 120`.
</details>

### 2. `if` Biểu thức, Nghiêm cấm *Truthy/Falsy* & Bí mật của *Never Type (`!`)*

#### Nghiêm cấm Truthy/Falsy và Gán trong Điều kiện
Trong Rust:
1. Câu lệnh `if count { ... }` (với `count: i32`) bị **từ chối tuyệt đối (`E0308: expected bool, found i32`)**. Bạn phải viết tường minh `if count != 0` hoặc `if !name.is_empty()`.
2. Biểu thức gán `let x = 5` không trả về `5` như phép gán `=` trong C, nên lỗi kinh điển gõ nhầm `if (x = 5)` gần như không thể lọt qua trình biên dịch.
3. Khi dùng `if` để gán giá trị (`let decision = if ... { ... } else { ... };`), bắt buộc **phải có nhánh `else`**! Nếu thiếu `else`, trường hợp điều kiện sai sẽ tạo ra kiểu `()`, lệch với kiểu nhánh `if` (`E0317`).

#### Vai trò Tuyệt vời của Kiểu Never (`!`) khi `break` / `continue` / `return`
Hãy nhìn dòng mã hoàn toàn hợp lệ trích từ `test_18` trong `code/ch04/src/main.rs`:

```rust
let candidate: i32 = if idx < 4 { continue } else { idx * 10 };
```

Khoan đã: nhánh `else` có kiểu **`i32`**, tại sao nhánh `if` chỉ ghi `continue` (hoặc `break`, `return`, `panic!()`) mà trình biên dịch không báo lỗi `E0308` lệch kiểu?!
Câu trả lời là **Kiểu Never (`!`)**: các lệnh điều khiển thoát luồng thực thi (`break`, `continue`, `return`, vòng `loop {}` vô tận không break) mang kiểu đặc biệt là **`!` (Never Type)** — nghĩa là biểu thức này **không bao giờ quay trở lại vị trí gọi nó để sinh ra giá trị**. Về mặt lý thuyết kiểu, `!` có khả năng **ép hợp nhất (*coerce*) thành mọi kiểu `T` bất kỳ** (`! -> i32`, `! -> String`, ...), vì nếu rẽ vào nhánh đó thì CPU đã nhảy đi chỗ khác, không bao giờ gán giá trị vào `candidate`!

<details>
<summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Đoạn mã sau có biên dịch được không? Giải thích tại sao dựa trên Never Type (`!`):

```rust
let mut attempts = 0;
let port: u16 = loop {
    attempts += 1;
    let val = if attempts < 3 {
        break 8080;
    } else {
        443
    };
    if val == 443 {
        break val;
    }
};
```

- **Phân tích**: **Biên dịch hoàn toàn hợp lệ và `port = 8080`!** Ở vòng lặp đầu tiên (`attempts = 1`), biểu thức `break 8080;` thoát thẳng ra khỏi `loop` nên biểu thức đó mang kiểu `!` (Never) cho biến cục bộ `val`, hợp nhất êm đẹp với nhánh `else` kiểu `u16`. Ngay lần lặp đầu (`1 < 3`), `break 8080` kết thúc vòng `loop` và trả về `8080`.
</details>

### 3. Đối chiếu Vét cạn với `match` trên Dải Giá trị & Mẫu Kết hợp

Khi có từ `3` nhánh ngưỡng trở lên, chuỗi `if / else if / else` dễ bỏ sót giá trị biên (như trường hợp để hở khoảng `24.9..25.0`). Với kiểu số nguyên hoặc `enum`, **`match` bắt buộc tính vét cạn (*exhaustiveness*) ngay lúc biên dịch** — bạn không thể quên trường hợp nào:

```rust
match wind_kmh {
    0..=39 => LaunchDecision::Go,          // Khớp bao gồm cả 0 và 39
    40..=59 => LaunchDecision::HoldMonitor,
    60 | 61 => LaunchDecision::AbortWeather, // OR-pattern kết hợp 2 giá trị
    w if w >= 120 => LaunchDecision::AbortWeather, // Guard kèm điều kiện phụ
    _ => LaunchDecision::AbortWeather,       // Wildcard `_` vét hết phần còn lại
}
```

### 4. Ba Vòng lặp & Dấu vết Thực thi: `loop`, `while`, `for`

Hãy so sánh tường minh mục đích, giá trị trả về và bẫy kỹ thuật của cả 3 vòng lặp trong Rust:

| Vòng lặp | Dừng bằng gì? | Trả về giá trị từ `break expr`? | Nguy cơ vòng lặp vô tận | Trường hợp sử dụng tốt nhất |
|---|---|---|---|---|
| **`loop { ... }`** | `break` (hoặc `return`) | **Có** (`let x = loop { break 42; };`) | Cao nếu quên điều kiện thoát | Thử lại kết nối/bơm áp suất; cần trả về kết quả từ vòng lặp |
| **`while cond { ... }`** | Điều kiện `cond == false` | **Không (`E0571`)** — `while` luôn trả về `()` | Trung bình (nếu quên biến đổi biến kiểm tra) | Vòng lặp điều kiện phức tạp (như `collatz_steps` khi chưa biết số bước) |
| **`for x in iter { ... }`** | Hết phần tử trong iterator/range | **Không (`E0571`)** — `for` luôn trả về `()` | **Bằng 0** (tự dừng đúng điểm cuối) | Duyệt dải số (`1..=5`), mảng/slice, bộ sưu tập (ưu tiên hàng đầu!) |

#### Tại sao `for &val in slice` lại Vượt trội hơn `while i < slice.len()` cả về An toàn lẫn Tốc độ?
Trong sách *The Rust Performance Book*, các kỹ sư trình biên dịch chỉ ra một thực tế thú vị:
- Khi bạn viết vòng `while i < data.len()` rồi truy cập `data[i]`, ở mỗi bước lặp, nếu phân tích không chứng minh được hoàn toàn mối liên hệ giữa `i` và độ dài `data.len()`, CPU vẫn phải giữ một lệnh so sánh kiểm tra biên (*bounds check*). Hơn nữa chỉ một dòng viết nhầm `i += 2` hay `<= data.len()` đủ gây hoảng loạn (`panic`) hoặc đọc lố phần tử!
- Khi bạn viết **`for &val in &data`** (hoặc `data.iter().enumerate()`), iterator tiến qua từng con trỏ hợp lệ bên trong dải bộ nhớ liên tục. Trình tối ưu hóa **LLVM loại bỏ hoàn toàn lệnh kiểm tra biên (*Bounds Check Elimination*)** và thường tự động vector hóa bằng tập lệnh SIMD trên CPU!

#### Dấu vết Thực thi từng bước (`pressurize_chamber(80, 100, 5, 10)`)

| Nhịp lặp | Trạng thái đầu nhịp | Điều kiện `psi >= 100` | Điều kiện `cycles >= 10` | Hành động & Trạng thái cuối nhịp |
|---|---|---|---|---|
| **Lần 1** | `psi = 80, cycles = 0` | `false` | `false` | `psi = 85`, `cycles = 1` |
| **Lần 2** | `psi = 85, cycles = 1` | `false` | `false` | `psi = 90`, `cycles = 2` |
| **Lần 3** | `psi = 90, cycles = 2` | `false` | `false` | `psi = 95`, `cycles = 3` |
| **Lần 4** | `psi = 95, cycles = 3` | `false` | `false` | `psi = 100`, `cycles = 4` |
| **Lần 5** | `psi = 100, cycles = 4` | **`true`!** | *(bỏ qua)* | `break PressurizeOutcome::Locked { psi: 100, cycles: 4 }` |

<details>
<summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Vì sao Rust cho phép `let p = loop { break 42; };`, nhưng lại cấm thẳng tay `let p = while x < 10 { break 42; };` (`E0571`)?

- **Phân tích**: Vòng `loop` **chắc chắn chỉ có duy nhất một lối thoát là câu lệnh `break`**, nên trình biên dịch biết mọi con đường thoát khỏi `loop` đều cung cấp giá trị `42` cho biến `p`.
- Ngược lại, vòng `while` (và `for`) **có thể thoát tự nhiên ngay khi điều kiện `x < 10` sai ở đầu vòng lặp (thậm chí không chạy lần nào!)**. Trong trường hợp thoát tự nhiên đó, `while` không thể tự bịa ra một giá trị kiểu `i32` để gán cho `p` — nên `while` và `for` chỉ có thể trả về `()`. (Nếu muốn vòng lặp vừa có điều kiện thoát vừa trả về giá trị hoặc thất bại, hãy dùng `Option` kèm `let mut found = None;` hoặc **nhãn khối `'block: { ... }`**!).
</details>

### 5. Nhãn Vòng lặp (`'outer:`) và Nhãn Khối Biểu thức (`'block: { ... }`)

Mỗi nhãn (*lifetime-like label*) bắt đầu bằng dấu nháy đơn `'` theo sau là tên (`'stage_scan`, `'validate`), và **cú pháp chuẩn của Rust giúp thoát sạch mọi cấp lồng nhau mà tuyệt đối không cần biến cờ bool `let mut stop = false;`**:

1. **Nhãn Vòng lặp (`'stage_scan: for ...`)**:
   - Dùng trong hàm `scan_sensor_matrix` ở `code/ch04/src/main.rs`: khi vòng lặp trong tìm thấy cảm biến vượt ngưỡng `>= critical_threshold`, lệnh `break 'stage_scan;` lập tức kết thúc **cả vòng lặp tầng tên lửa bên ngoài**, tránh ghi đè lên lỗi đầu tiên hoặc tốn công quét các tầng còn lại. Bạn cũng có thể dùng `continue 'stage_scan;` để nhảy thẳng sang tầng tiếp theo!
2. **Nhãn Khối Biểu thức (`'validate: { ... break 'validate val; }`)**:
   - Như trong hàm `validate_telemetry_window` ở `code/ch04/src/main.rs`, một khối bình thường không phải vòng lặp vẫn có thể gắn nhãn `'validate:` rồi thoát sớm giữa khối và **trả kèm giá trị qua `break 'validate Err(...)`**! Kỹ thuật này đặc biệt gọn khi kiểm định nhiều bước mà bạn không muốn tách thành một hàm phụ riêng chỉ để dùng `return`.

### 6. Phép Đánh giá Ngắn mạch, Rust 2024 `let`-Chains & Đường ống Điều khiển trong MIR

Khi trình biên dịch `rustc` xử lý mã nguồn ở giai đoạn **MIR (*Mid-level Intermediate Representation*)**, toàn bộ `if/else`, `match`, `loop`, `while` và `for` không còn mang dáng dấp cú pháp lồng nhau nữa, mà được hạ thấp thành **Đồ thị Luồng Điều khiển (*Control Flow Graph — CFG*)** gồm các khối lệnh cơ bản (*basic blocks*) nối với nhau bởi các cung rẽ nhánh:

1. **Đánh giá Ngắn mạch (*Short-Circuit Evaluation*) của `&&` và `||`**:
   - Trong biểu thức `if is_raining || !(-10..=45).contains(&temp_c)`, nếu `is_raining` là `true`, CPU **bỏ qua hoàn toàn** phép kiểm tra nhiệt độ phía sau vì kết quả toàn cục chắc chắn là `true`. Tương tự với `a && b`: nếu vế trái là `false`, vế phải không bao giờ thực thi!
   - Quy luật này cho phép đặt an toàn điều kiện canh gác bên trái như `if idx < slice.len() && slice[idx] > 0` mà không bao giờ sợ lỗi tràn biên. Ngược lại, toán tử `&` và `|` đơn là toán tử **tính cả hai vế (*eager*)**, dễ gây panic nếu dùng nhầm cho điều kiện canh gác.
2. **Làm phẳng Tháp Lồng nhau bằng `if let`, `while let` và `let`-Chains (Rust 2024)**:
   - Khi giá trị trả về là `Option` hoặc `Result` (từ những hàm như `collatz_steps` hay `validate_telemetry_window`), bạn không cần viết `match` dài dòng nếu chỉ quan tâm một trường hợp. Cú pháp `if let Some(steps) = collatz_steps(27) { ... }` và `while let Some(item) = stack.pop() { ... }` là đường cú pháp (*syntactic sugar*) dịch thẳng về cây `match` gọn gàng.
   - Đặc biệt trong **Rust 2024 Edition**, chuẩn **`let`-chains** cho phép ghép trực tiếp kiểm tra mẫu với điều kiện logic bằng `&&` trên cùng một dòng: `if let Ok(val) = trimmed.parse::<f64>() && val.is_finite() && val > 0.0` (chính là cú pháp thực tế được dùng trong `code/ch05` tiếp theo!), loại bỏ hoàn toàn các tầng thụt lề lồng nhau sâu `4`–`5` cấp.
3. **Cách LLVM Triệt tiêu Kiểm tra Biên trong Vòng `for`**:
   - Khi viết `for &reading in row`, trình lặp nội bộ làm việc trên cặp con trỏ đầu–cuối nằm gọn trong thanh ghi. Do bộ đếm không bao giờ vượt ra ngoài ranh giới `row.as_ptr()..row.as_ptr().add(row.len())`, pha tối ưu hóa LLVM nhận diện bất biến vùng và **xóa bỏ lệnh nhảy kiểm tra hoảng loạn ở mỗi vòng lặp**, thậm chí tự động mở rộng thành vector thanh ghi SIMD xử lý `4`–`16` phần tử cùng lúc. Ngược lại, vòng `while idx < grid.len()` buộc lập trình viên phải tự bảo đảm biến `idx` không bị sửa nhầm ở một nhánh phụ bên trong thân vòng lặp; chỉ cần bất kỳ câu lệnh nhánh nào khiến trình tối ưu không chắc chắn về `idx`, lệnh kiểm tra biên lại quay trở về làm chậm vòng lặp nóng.
4. **Sức mạnh của Cây Quyết định `match` so với Chuỗi `else if`**:
   - Một chuỗi `else if` dài `10` nhánh buộc CPU thử tuần tự từng điều kiện từ trên xuống dưới. Ngược lại, khi dùng `match` trên các dải số nguyên liên tục hoặc hằng số `enum`, `rustc` và LLVM xây dựng **bảng nhảy (*jump table*)** hoặc **cây nhị phân cân bằng**, giúp nhảy thẳng vào nhánh xử lý tương ứng với độ phức tạp hằng số $O(1)$ ngay cả khi số nhánh lên tới hàng chục trường hợp.

### 7. Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

| Khía cạnh điều khiển dòng chảy | `C / C++` | `Python / JavaScript` | `Rust 2024` |
|---|---|---|---|
| **`if` làm biểu thức trả giá trị** | Không (`?:` ba ngôi tách riêng) | Python: `x if cond else y`; JS: `?:` | **`if` bản thân là biểu thức** (và `match`, `loop`, khối `{}`) |
| **Truthy / Falsy** | Số `0` = false, khác `0` = true | `0`, `""`, `[]`, `None`/`null` = falsy | **Không tồn tại!** Chỉ chấp nhận `bool` (`true`/`false`) |
| **Gán nhầm trong `if (x = 5)`** | Hợp lệ & trở thành lỗi bảo mật kinh điển | Python `=` lỗi cú pháp (`:=` tách riêng); JS **vẫn cho qua** | Không gán trong `if` được (`let` là statement, `=` trả `()`) |
| **Thoát đa vòng lặp** | `goto end;` hoặc biến cờ `bool` rườm rà | Tách hàm `return` hoặc `for..else` dễ nhầm (Python); JS có label | **`break 'outer;`** + **Labelled Block Value (`'blk: { break 'blk x; }`)** |
| **Duyệt mảng `0..len`** | `for (i = 0; i <= len; i++)` hay tràn `<=` | Python `range` (chậm hơn); JS `for..of` | **`for x in slice`** (không off-by-one + LLVM bỏ bounds-check) |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Duyệt mảng bằng `while` tăng chỉ số `i += 1` hoặc indexing thủ công**:
   - ❌ **Đối mẫu**: `let mut i = 0; while i < arr.len() { sum += arr[i]; i += 1; }` — rườm rà, dễ quên `i += 1` (treo vô hạn) hoặc dính kiểm tra biên dư thừa.
   - ✅ **Chuẩn mực**: `for &x in &arr { sum += x; }` (hoặc dùng `.iter().enumerate()` khi thực sự cần cả vị trí `idx` lẫn giá trị).
2. **Dùng biến cờ `let mut should_stop = false;` để phá vòng lặp lồng nhau**:
   - ❌ **Đối mẫu**: Ở vòng trong gán `should_stop = true; break;`, rồi ra vòng ngoài lại viết `if should_stop { break; }`.
   - ✅ **Chuẩn mực**: Gắn nhãn `'outer: for ...` ở vòng ngoài và viết một dòng duy nhất `break 'outer;` ở đúng nơi phát sinh điều kiện dừng.
3. **Viết `if cond { true } else { false }`**:
   - ❌ **Đối mẫu**: Gói một biểu thức `bool` sẵn có vào nhánh `if/else` thừa thãi (cảnh báo `clippy::needless_bool`).
   - ✅ **Chuẩn mực**: Trả thẳng biểu thức `bool` đó (`wind_kmh < 40 && !is_raining`).

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Chạy tuần tự 5 thí nghiệm độc lập dưới đây để làm chủ hoàn toàn `if`, `match`, `loop`, `while`, `for` và nhãn:

### Thí nghiệm 1: `if/else` Biểu thức, Khối `{}` và Bẫy Dấu Chấm Phẩy `;`

```rust
fn main() {
    let wind_kmh = 32;
    let status = if wind_kmh < 40 {
        let margin = 40 - wind_kmh;
        // Dòng cuối không có `;` -> giá trị của khối được gán cho `status`
        margin
    } else {
        0
    };
    assert_eq!(status, 8);
    println!("Biên an toàn gió còn lại: {status} km/h");
}
```

### Thí nghiệm 2: Đối chiếu Vét cạn với `match` trên Dải Số và Mẫu Kết hợp

```rust
fn classify_aqi(aqi: u16) -> &'static str {
    match aqi {
        0..=50 => "Tốt (Xanh)",
        51..=100 => "Trung bình (Vàng)",
        101..=150 => "Kém cho nhóm nhạy cảm",
        151..=300 => "Xấu / Rất xấu",
        _ => "Nguy hại",
    }
}

fn main() {
    for score in [25, 88, 120, 350] {
        println!("AQI {score:>3} -> {}", classify_aqi(score));
    }
    assert_eq!(classify_aqi(50), "Tốt (Xanh)");
    assert_eq!(classify_aqi(51), "Trung bình (Vàng)");
}
```

### Thí nghiệm 3: Vòng lặp `loop` Trả Kết quả & *Never Type (`!`)*

```rust
fn main() {
    let mut step = 0;
    let locked_at = loop {
        step += 1;
        let reading: u16 = if step < 4 {
            // `continue` có kiểu `!`, hợp nhất trơn tru với `step * 25` (kiểu u16)
            continue;
        } else {
            step * 25
        };
        if reading >= 100 {
            break reading;
        }
    };
    assert_eq!(locked_at, 100);
    println!("Khóa áp suất qua loop ở giá trị: {locked_at} PSI (step {step})");
}
```

### Thí nghiệm 4: Vòng lặp `while` (Collatz) và `for .. in` An toàn Tuyệt đối

```rust
fn main() {
    // 1. while cho điều kiện hội tụ chưa biết trước số bước
    let mut n = 6_u32;
    let mut steps = 0_u32;
    while n != 1 {
        n = if n % 2 == 0 { n / 2 } else { 3 * n + 1 };
        steps += 1;
    }
    assert_eq!(steps, 8);

    // 2. for qua dải đảo ngược (1..=5).rev() và lát cắt không bao giờ tràn mảng
    let telemetry = [12, 18, 25];
    let mut sum = 0;
    for (idx, &val) in telemetry.iter().enumerate() {
        sum += val;
        println!("  Cảm biến #{idx}: {val}");
    }
    assert_eq!(sum, 55);
}
```

### Thí nghiệm 5: Thoát Đa tầng bằng Nhãn `'stage_scan` & Nhãn Khối `'validate`

```rust
fn main() {
    let matrix = [[10, 20], [30, 99], [40, 50]];
    let mut alert = None;

    'stage_scan: for (r, row) in matrix.iter().enumerate() {
        for (c, &val) in row.iter().enumerate() {
            if val >= 90 {
                alert = Some((r + 1, c + 1, val));
                break 'stage_scan;
            }
        }
    }
    assert_eq!(alert, Some((2, 2, 99)));

    // Nhãn khối biểu thức trả kết quả sớm gọn gàng
    let summary: Result<i32, &str> = 'validate: {
        for &x in &[10, 20, -1, 30] {
            if x < 0 {
                break 'validate Err("phát hiện số âm trong luồng");
            }
        }
        Ok(4)
    };
    assert!(summary.is_err());
    println!("Phát hiện sớm ma trận: {alert:?}, validate: {summary:?}");
}
```

> **Mã nguồn chuẩn thực hành đầy đủ (`code/ch04/src/main.rs`)**: Cài đặt hoàn chỉnh bộ điều phối phóng `evaluate_launch`, quy trình `pressurize_chamber`, trình quét nhãn vòng lặp `scan_sensor_matrix`, nhãn khối `validate_telemetry_window`, `collatz_steps` và `countdown_sequence` kèm **24 unit tests**. Chạy `cd code && cargo run -p ch04` và `cd code && cargo test -p ch04` để kiểm chứng toàn bộ.

### Giải phẫu Kiến trúc Crate `ch04` & Bất biến Cần Kiểm chứng

Crate `code/ch04/src/main.rs` đưa toàn bộ cấu trúc điều khiển dòng chảy vào bài toán điều khiển phóng và phân tích chuỗi tất định (`wasm32-wasip1` tương thích 100%, không cần đồng hồ thật hay ngủ luồng):
1. **`evaluate_launch` (Khẳng định `if` + `match` dải số vét cạn)**: Tách rõ điều kiện loại trừ sớm (`is_raining || !(-10..=45).contains(&temp_c)`) khỏi nhánh đối chiếu tốc độ gió `0..=39`, `40..=59` và `_`. Cách viết này bảo đảm không có khe hở giá trị nào bị lọt lưới giữa các mốc gió hoặc nhiệt độ âm/dương.
2. **`pressurize_chamber` (Phòng vệ Vòng lặp `loop` Khỏi Treo Vô Hạn)**: Khi viết `loop`, rủi ro lớn nhất là tham số đầu vào xấu (`step == 0` khi `initial < target`) làm vòng lặp quay vĩnh viễn! Hàm đặt điều kiện chặn `InvalidStep` trước khi vào `loop`, dùng `saturating_add` tránh tràn `u16`, và giới hạn ngân sách vòng bằng `max_cycles` — mỗi con đường thoát đều dùng `break` mang về đúng một biến thể của `PressurizeOutcome`.
3. **`scan_sensor_matrix` vs `validate_telemetry_window` (Nhãn Vòng lặp vs Nhãn Khối)**: Hàm thứ nhất dùng `'stage_scan: for` để dừng ngay tại cảm biến hỏng đầu tiên mà không cần biến cờ `stop`; hàm thứ hai trình diễn **nhãn khối biểu thức `'validate: { ... }`** để gom nhiều bước kiểm định mảng rỗng, mã sentinel `0xFF`, và kiểm tra tràn tổng `u16` vào một luồng phẳng không lồng ghép sâu.
4. **`collatz_steps` & `countdown_sequence`**: Sử dụng `while cur != 1` kết hợp `checked_mul(3)?.checked_add(1)?` để trả về `None` sạch sẽ nếu quỹ đạo vượt trần `u64::MAX` (tránh panic trong `Debug` hay lặp sai trong `Release`), đồng thời dùng dải nghịch `(1..=from).rev()` trong `for` nhằm bảo đảm an toàn biên tuyệt đối. Bộ `24` unit tests xác nhận từng ca biên `0`, `1`, `27`, `u64::MAX`, chuỗi rỗng và Never Type `!`.

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục nhanh |
|---|---|---|---|
| **E0308** | `mismatched types: expected 'bool', found '{integer}'` | Đặt số nguyên hoặc chuỗi vào điều kiện `if x { ... }` (nhầm kiểu Truthy/Falsy). | Viết biểu thức so sánh trả `bool` tường minh (`x != 0`, `!s.is_empty()`). |
| **E0308** | `` `if` and `else` have incompatible types `` | Các nhánh `if` và `else` trả về kiểu khác nhau (hoặc vô tình đặt `;` ở cuối nhánh làm ra `()`). | Đồng nhất kiểu trả về ở mọi nhánh; bỏ dấu `;` dư ở biểu thức cuối nhánh. |
| **E0317** | `` `if` may be missing an `else` clause `` | Gán `let x = if cond { 1 };` thiếu nhánh `else` nên nhánh còn lại mặc định là `()`. | Thêm nhánh `else { ... }` trả cùng kiểu dữ liệu với nhánh `if`. |
| **E0571** | `` `break` with value from a `while` loop `` | Viết `break 42;` bên trong vòng lặp `while` hoặc `for` (chỉ `loop` và nhãn khối `'lbl: { ... }` mới nhận giá trị sau `break`). | Đổi sang `loop { ... break 42; }` hoặc gán vào `Option` trước khi `break;`. |
| **E0004** | ``non-exhaustive patterns: `i32::MIN..=-1` and `11..=i32::MAX` not covered`` | Câu lệnh `match` bỏ sót trường hợp dải số chưa được xử lý. | Bổ sung các nhánh còn thiếu hoặc nhánh mặc định `_ => ...`. |

### Chẩn đoán Thực tế khi Cố gắng `break` Kèm Giá trị trong `while` (`E0571`) và Thiếu `else` (`E0317`)

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (dùng `rust,ignore` để minh hoạ):
fn broken_loops(flag: bool) {
    let n = if flag { 10 }; // E0317: thiếu nhánh `else`!

    let mut i = 0;
    let found = while i < 5 {
        if i == 3 {
            break i;        // E0571: `while` không thể `break` kèm giá trị!
        }
        i += 1;
    };
}
```

Đầu ra chẩn đoán từ `rustc`:

```text
error[E0317]: `if` may be missing an `else` clause
 --> src/main.rs:3:13
  |
3 |     let n = if flag { 10 };
  |             ^^^^^^^^^^^^^^ expected `()`, found `{integer}`
  |
  = note: `if` expressions without `else` evaluate to `()`
  = help: consider adding an `else` block that evaluates to the expected type

error[E0571]: `break` with value from a `while` loop
 --> src/main.rs:8:13
  |
6 |     let found = while i < 5 {
  |                 ----------- you can't `break` with a value in a `while` loop
7 |         if i == 3 {
8 |             break i;
  |             ^^^^^^^ can only break with a value inside `loop` or breakable block
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ
1. **`if`, `match`, `loop` và `{}` đều là biểu thức**: Chỉ một dấu `;` ở cuối khối sẽ biến giá trị thành `()`.
2. **An toàn tuyệt đối khỏi bẫy Truthy/Falsy**: Điều kiện phải luôn là `bool`; Never Type (`!`) cho phép `break`, `continue`, `return` hòa nhập vào bất kỳ nhánh kiểu nào.
3. **`match` bắt buộc tính vét cạn**: Sử dụng dải `a..=b`, mẫu `|` và `_` để trình biên dịch chứng minh không sót ca biên.
4. **Ưu tiên `for .. in` khi biết tập dữ liệu**: Vừa tự nhiên sạch off-by-one vừa giúp LLVM loại bỏ lệnh kiểm tra biên lúc chạy.
5. **Thoát đa tầng văn minh bằng Nhãn**: `'outer: for` cho vòng lặp lồng nhau và `'block: { break 'block val; }` cho kiểm định thoát sớm.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Theo dõi Đỉnh Cao nhất trong Chuỗi Collatz)**:
   Dựa theo hàm `collatz_steps` trong `ch04`, viết hàm `collatz_peak(n: u64) -> Option<(u32, u64)>` dùng vòng `while` trả về `(tổng_số_bước, giá_trị_cực_đại_đạt_được)` trên quỹ đạo về `1` (trả `None` nếu `n == 0` hoặc `checked_mul`/`checked_add` tràn `u64`). Kiểm tra với `n = 27` (hội tụ sau `111` bước với đỉnh `9232`).

2. **Bài tập 2 (Truy tìm Khối Cắt Ngưỡng Trên Ma Trận 4x4 với Nhãn Khối Trả Giá trị)**:
   Viết hàm `find_first_hotspot(grid: &[[u8; 4]; 4], threshold: u8) -> Result<(usize, usize, u8), &'static str>` sử dụng **nhãn khối `'search: { ... }`** kết hợp vòng `for` lồng nhau để trả về ngay `(row, col, value)` (đánh chỉ số `0..4`) của phần tử đầu tiên `>= threshold`, hoặc `Err("toàn ma trận an toàn")` nếu không tìm thấy.

3. **Bài tập 3 (Bảng Phân cấp Rủi ro Thời tiết Vận tải Hàng hải)**:
   Kết hợp hàm `evaluate_launch` của `ch04` với `match`, viết hàm `dispatch_priority(wind_kmh: u16, is_raining: bool, temp_c: i16) -> u8` quy đổi quyết định thành mức ưu tiên (`Go => 1`, `HoldMonitor => 2`, `AbortWeather => 3`) và đếm tổng số chuyến đạt chuẩn `Go` trong một danh sách điều kiện bằng vòng `for`.

---

### Gợi ý & Lời giải

<details>
<summary><b>Bài tập 1 — Gợi ý</b></summary>

Duy trì `let mut peak = n;`. Trong mỗi lượt `while cur != 1`, cập nhật `cur`, kiểm tra tràn bằng toán tử `?`, rồi cập nhật `if cur > peak { peak = cur; }`.
</details>

<details>
<summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
fn collatz_peak(n: u64) -> Option<(u32, u64)> {
    if n == 0 {
        return None;
    }
    let mut cur = n;
    let mut peak = n;
    let mut steps: u32 = 0;

    while cur != 1 {
        cur = if cur.is_multiple_of(2) {
            cur / 2
        } else {
            cur.checked_mul(3)?.checked_add(1)?
        };
        if cur > peak {
            peak = cur;
        }
        steps += 1;
    }
    Some((steps, peak))
}

fn main() {
    assert_eq!(collatz_peak(0), None);
    assert_eq!(collatz_peak(1), Some((0, 1)));
    assert_eq!(collatz_peak(27), Some((111, 9232)));
    assert_eq!(collatz_peak(u64::MAX), None);
    println!("Collatz(27) steps & peak: {:?}", collatz_peak(27));
}
```
</details>

<details>
<summary><b>Bài tập 2 — Gợi ý</b></summary>

Bọc hai vòng `for` bên trong `'search: { for ... { for ... { if val >= threshold { break 'search Ok((r, c, val)); } } } Err("toàn ma trận an toàn") }`.
</details>

<details>
<summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
fn find_first_hotspot(grid: &[[u8; 4]; 4], threshold: u8) -> Result<(usize, usize, u8), &'static str> {
    'search: {
        for (r, row) in grid.iter().enumerate() {
            for (c, &val) in row.iter().enumerate() {
                if val >= threshold {
                    break 'search Ok((r, c, val));
                }
            }
        }
        Err("toàn ma trận an toàn")
    }
}

fn main() {
    let grid = [
        [10, 20, 30, 40],
        [15, 25, 88, 95],
        [99, 10, 10, 10],
        [5, 5, 5, 5],
    ];
    assert_eq!(find_first_hotspot(&grid, 80), Ok((1, 2, 88)));
    assert!(find_first_hotspot(&grid, 100).is_err());
    println!("Hotspot đầu tiên: {:?}", find_first_hotspot(&grid, 80));
}
```
</details>

<details>
<summary><b>Bài tập 3 — Gợi ý</b></summary>

Dùng `match evaluate_launch(wind, rain, temp) { LaunchDecision::Go => 1, LaunchDecision::HoldMonitor => 2, LaunchDecision::AbortWeather => 3 }` rồi đếm bằng vòng `for` qua lát cắt các tuple điều kiện.
</details>

<details>
<summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
fn dispatch_priority(wind_kmh: u16, is_raining: bool, temp_c: i16) -> u8 {
    match evaluate_launch(wind_kmh, is_raining, temp_c) {
        LaunchDecision::Go => 1,
        LaunchDecision::HoldMonitor => 2,
        LaunchDecision::AbortWeather => 3,
    }
}

fn count_go_windows(windows: &[(u16, bool, i16)]) -> usize {
    let mut go_count = 0;
    for &(wind, rain, temp) in windows {
        if dispatch_priority(wind, rain, temp) == 1 {
            go_count += 1;
        }
    }
    go_count
}

fn main() {
    let windows = [(20, false, 24), (45, false, 20), (15, true, 22), (35, false, 30)];
    assert_eq!(dispatch_priority(20, false, 24), 1);
    assert_eq!(dispatch_priority(45, false, 20), 2);
    assert_eq!(dispatch_priority(15, true, 22), 3);
    assert_eq!(count_go_windows(&windows), 2);
    println!("Số cửa sổ phóng đạt Go: {}", count_go_windows(&windows));
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Steve Klabnik & Carol Nichols — *The Rust Programming Language* (No Starch Press, Ch. 1–4: Cài đặt Cargo, Kiểu dữ liệu, Luồng điều khiển, Hàm & Stack/Heap).
2. Randal E. Bryant & David R. O'Hallaron — *Computer Systems: A Programmer's Perspective (CS:APP)*, 3rd ed. (Pearson, Ch. 1–3: Biểu diễn nhị phân & Bố cục bộ nhớ tiến trình).
3. The Rust Project — *The Cargo Book & The Rust Reference* (<https://doc.rust-lang.org/cargo/>).
