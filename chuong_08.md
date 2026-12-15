# Chương 08: Vòng đời dữ liệu: Hiểu đúng mà không cần đau đầu (Lifetimes: Mental Models & Safe References)

## Giới thiệu & Mục tiêu học tập

Trong ngành kỹ nghệ phần mềm hệ thống, những sự cố bảo mật đắt giá bậc nhất thường không đến từ thuật toán phức tạp, mà xuất phát từ **một con trỏ sống dai hơn vùng nhớ mà nó đang trỏ tới**. Ở ngôn ngữ C và C++, kiểu `std::string_view` hay con trỏ `char*` cho phép tạo ra các lát cắt chuỗi không sao chép (*zero-copy*), nhưng lại đẩy toàn bộ trách nhiệm theo dõi tuổi thọ bộ nhớ lên vai lập trình viên. Chỉ cần một hàm vô tình trả về `std::string_view` trỏ tới `std::string` cục bộ, hoặc một lệnh `push_back` làm `std::vector` tái cấp phát sang vùng Heap mới trong khi mã ở xa vẫn giữ con trỏ cũ, chương trình sẽ rơi vào lỗi **Sử dụng sau khi giải phóng (*Use-After-Free — UAF*)**: dữ liệu cũ bị ghi đè thầm lặng, tiến trình sập ngẫu nhiên, hoặc kẻ tấn công đọc được mật khẩu còn sót lại trên khung Ngăn xếp (*Stack Frame*).

Các ngôn ngữ có bộ thu gom rác (*Garbage Collector — GC*) như Python, JavaScript hay Go né tránh thảm họa này bằng cách kéo dữ liệu lên Heap và để GC quét kiểm tra lúc chạy, chấp nhận cái giá về độ trễ dừng chương trình (*GC pause*) hoặc chi phí sao chép bộ đệm. Ngược lại, **Rust 2024** bảo toàn tốc độ không sao chép ngang tầm C/C++ mà vẫn đạt **0 lỗi Use-After-Free** nhờ cơ chế **Vòng đời dữ liệu (*Lifetimes*)**. Sau khi nắm vững bố cục `String` vs `&str` ở [Chương 05](./chuong_05.md), quy tắc sở hữu ở [Chương 06](./chuong_06.md) và phép vay mượn `&T` / `&mut T` ở [Chương 07](./chuong_07.md), chương này giúp bạn làm chủ mảnh ghép còn lại của hệ thống bộ nhớ Rust — trước khi bước sang thiết kế cấu trúc dữ liệu ở [Chương 09](./chuong_09.md) và phân tích lỗ hổng bộ nhớ ở [Chương 38](./chuong_38.md). Bạn cũng có thể tra cứu mọi thuật ngữ chuẩn hóa Việt–Anh tại [GLOSSARY.md](./GLOSSARY.md).

Mục tiêu học tập của chương này:
- Hiểu bản chất ký hiệu `'a` như tập vùng thực thi ngăn tham chiếu lơ lửng ngay lúc biên dịch.
- Phân tích thứ tự `Drop` ngược trên ngăn xếp và hai lớp chặn `E0106`, `E0515` của Borrow Checker.
- Áp dụng ba quy tắc suy luận ngầm (*Lifetime Elision*) và nhận diện bẫy quá chặt trên `&self`.
- Thiết kế `struct` và bộ quét zero-copy tách biệt vòng đời nguồn `'a` khỏi mượn cục bộ.
- Phân biệt `&'static str` với ràng buộc `T: 'static`, quan hệ `'b: 'a` và tính bất biến `&mut`.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Hãy rũ bỏ suy nghĩ rằng `'a` là một công thức toán học trừu tượng. Trong Rust, vòng đời thực chất là bài toán **kiểm tra hợp đồng thời hạn** cực kỳ gần gũi với một trung tâm triển lãm và kho bãi cho thuê phân vùng:

```text
┌────────────────────────────────────────────────────────────────────────────────────────┐
│                 MÔ HÌNH TƯ DUY VỀ VÒNG ĐỜI THAM CHIẾU (LIFETIMES)                      │
├────────────────────────────────────────────────────────────────────────────────────────┤
│  VÉ VÀO CỔNG & MẶT BẰNG  │   CỔNG SOÁT VÉ (Borrow Checker) │  BIA ĐÁ vs SỞ HỮU RIÊNG   │
│     (&'a str vs String)  │      (Kiểm tra lúc biên dịch)   │  (&'static vs T: 'static) │
│                          │                                 │                           │
│ - Khu triển lãm thuê     │ - So khớp hai thước đo trước    │ - Dòng chữ tạc trên       │
│   mặt bằng từ 8h -> 17h  │   khi phát hành bất kỳ vé nào   │   vách núi tồn tại suốt   │
│ - Tấm vé (&'a) KHÔNG     │ - Hạn vé <= Hạn thuê nhà ->     │   đời công viên:          │
│   kéo dài giờ đóng cửa   │   Cấp phép chạy (Zero runtime)  │   &'static str            │
│ - Dùng vé sau 17h là     │ - Hạn vé đòi sống qua 19h ->    │ - Chiếc ba-lô tự mua      │
│   bước vào bãi đất trống │   Chặn đứng bằng E0597/E0515    │   không mượn ai cũng      │
│   (Dangling Reference)   │   ngay trên bàn biên dịch!      │   đạt chuẩn T: 'static    │
└──────────────────────────┴─────────────────────────────────┴───────────────────────────┘
```

- **Tấm vé tham quan (`&'a T`) và Khu triển lãm (Chủ sở hữu `T`)**: Khi bạn mua vé vào hội chợ sách mở cửa từ 8 giờ sáng đến 5 giờ chiều, **tấm vé không có quyền lực kéo dài giờ đóng cửa của hội chợ**. Dù trên vé ghi gì đi nữa, đúng 17 giờ ban tổ chức tháo dỡ gian hàng (`Drop::drop`). Vòng đời `'a` ghi trên tấm vé chỉ là **nhãn mô tả khoảng thời gian hợp lệ**: bất kỳ lúc nào bạn còn rút vé ra quẹt (sử dụng tham chiếu), khu hội chợ phải chắc chắn còn đang mở cửa!
- **Hợp đồng thuê lại mặt bằng (`'long: 'short`)**: Giả sử một tòa nhà có hợp đồng thuê đất `10` năm (`'long`), và một công ty thuê lại một gian phòng trong `3` ngày cuối tuần (`'short`). Chiếc thẻ ra vào tòa nhà có hạn `10` năm hoàn toàn dùng được cho sự kiện `3` ngày (bởi `10 năm` bao trùm `3 ngày`, ký hiệu `'long: 'short`). Ngược lại, bạn không bao giờ được phép lấy chiếc thẻ sự kiện `3` ngày đưa cho bảo vệ để đòi ra vào tòa nhà suốt `10` năm.
- **Bia đá khắc vĩnh cửu (`&'static str`) khác với Hành lý tự sở hữu (`T: 'static`)**: Dòng chữ tạc thẳng lên sườn núi hoa cương (chuỗi hằng nằm trong phân vùng `.rodata` của tệp nhị phân) tồn tại từ giây đầu tiên tiến trình khởi động tới giây cuối cùng tiến trình tắt — đó là `&'static str`. Nhưng nếu bạn mang theo một chiếc ba-lô mua đứt (`String`), bên trong ba-lô **không mượn đồ của bất kỳ ai**, bạn hoàn toàn có quyền giữ nó tới cuối đời chương trình hoặc đem cất bỏ sớm hơn tùy ý. Trong hệ thống kiểu Rust, kiểu tự chủ không chứa mượn ngắn hạn đó được gọi là thỏa mãn ràng buộc **`T: 'static`** — một điểm gây hiểu nhầm kinh điển mà bạn sẽ giải mã triệt để ngay bên dưới.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Tham chiếu dưới góc nhìn Phần cứng, Lỗi Dangling Pointer & Hệ thống Phòng thủ Hai Lớp

Tại sao trả về con trỏ trỏ vào biến cục bộ lại nguy hiểm đến mức `rustc` coi đó là lỗi bất khả xâm phạm? Hãy quan sát điều thực sự diễn ra trên thanh ghi `SP` (*Stack Pointer*) và vùng nhớ Ngăn xếp khi một hàm chạy xong trên CPU x86-64 hoặc ARM64:

```text
BƯỚC 1: Bên trong make_greeting_unsafe() — `s` đang sống trên Stack & Heap
  Stack Frame [make_greeting_unsafe]          Heap (Cấp phát bởi s)
  ┌──────────────────────────────────┐        ┌─────────────────────────┐
  │ s.ptr: 0x6000_0200_0040  ────────┼───────►│ [ C h à o   b ạ n ]     │
  │ s.len: 9 | s.cap: 16             │        └─────────────────────────┘
  └──────────────────────────────────┘
  ▲ SP hiện tại

BƯỚC 2: Hàm kết thúc `}` — Rust chèn `Drop::drop(&mut s)` + dịch thanh ghi SP lên trên
  Stack Frame [cũ đã thu hồi]                 Heap (Allocator thu hồi ô nhớ!)
  ┌──────────────────────────────────┐        ┌─────────────────────────┐
  │ [Rác từ khung hàm kế tiếp ghi đè]│        │ [FREED — có thể chứa    │
  │ Con trỏ &s vẫn trỏ vào 0x7ffe...!│ ──X──► │  secret/token hàm khác] │
  └──────────────────────────────────┘        └─────────────────────────┘
  (Nếu C/C++ cho chạy tiếp: đọc con trỏ trả về = đọc vùng nhớ ma / UAF!)
```

Khi khung ngăn xếp của hàm kết thúc, CPU **không hề xóa trắng từng byte trên Stack** vì làm vậy sẽ lãng phí chu kỳ xung nhịp; nó chỉ dời thanh ghi `SP` về vị trí của hàm gọi, đồng thời với kiểu sở hữu Heap như `String`, trình biên dịch tự động gọi `Drop::drop` để trả lại vùng Heap cho hệ điều hành hoặc bộ cấp phát. Ngay khi hàm gọi thực thi lệnh gọi hàm kế tiếp, khung ngăn xếp mới sẽ ghi đè dữ liệu hoàn toàn khác lên đúng các địa chỉ RAM vừa bỏ trống đó. Một tham chiếu còn sót lại trỏ về địa chỉ cũ chắc chắn trở thành **tham chiếu lơ lửng (*dangling reference*)**.

Để loại bỏ tận gốc hiểm họa này lúc biên dịch, Rust dựng nên **hai lớp phòng thủ nối tiếp nhau**:

1. **Lớp 1 — Kiểm tra nguồn gốc tại chữ ký hàm (`E0106: missing lifetime specifier`)**:
   Khi trình biên dịch phân tích dòng chữ ký `fn make_greeting() -> &str`, nó nhận ra hàm trả về một tham chiếu mượn (`&str`), nhưng trong danh sách tham số đầu vào **không có bất kỳ tham chiếu nào** làm nguồn gốc cho mượn. Theo triết lý kiểm tra cục bộ từng chữ ký hàm của Rust (không đoán mò xuyên qua thân hàm), `rustc` dừng ngay lập tức và nhắc rằng bạn có thể muốn trả về kiểu sở hữu `String` thay vì `&str`.
2. **Lớp 2 — Suy luận vùng thực thi & Kiểm tra mượn (*Borrow Checker* — `E0515`)**:
   Giả sử bạn cố ý đánh lừa Lớp 1 bằng cách thêm một tham số mượn vào chữ ký hàm — chẳng hạn `fn make_greeting_with_hint(_ignored: &str) -> &str` — rồi bên trong thân hàm vẫn lén tạo biến cục bộ `let s = String::from("Xin chào");` và trả về `&s`. Lúc này Lớp 1 cho qua vì thấy có tham số `&str` đầu vào, nhưng Lớp 2 phân tích đồ thị luồng điều khiển bên trong thân hàm, phát hiện `&s` trỏ vào vùng nhớ bị `Drop` ngay tại dấu `}` kết thúc hàm, và lập tức chặn đứng bằng **`error[E0515]: cannot return reference to local variable 's'`**.

> **Lưu ý về thứ tự `Drop` ngược chiều khai báo (LIFO Drop Order)**:
> Theo cơ chế đã giới thiệu ở [Chương 05](./chuong_05.md) và [Chương 06](./chuong_06.md), các biến cục bộ trong cùng một khối `{ ... }` luôn bị hủy theo thứ tự **ngược lại với thứ tự khai báo**. Do đó, nếu bạn khai báo `let source = String::from("...");` trước rồi mới khai báo `let view = SystemConfig::parse(&source);`, lúc kết thúc khối thì `view` (kẻ đi mượn) bị hủy **trước**, `source` (chủ sở hữu) bị hủy **sau** — hoàn toàn an toàn! Ngược lại, nếu bạn khai báo một biến giữ tham chiếu trước (`let mut slot = "";`), sau đó mới khai báo `let local = String::from("...");` rồi gán `slot = &local;`, thì lúc thoát khối `local` lại bị `Drop` trước `slot` — và `rustc` lập tức báo **`E0597: 'local' does not live long enough`** nếu `slot` còn bất kỳ hiệu lực nào chạm tới thời điểm `Drop` của `local`!

### 2. Bản chất thật của `'a`: Vùng Thực thi (Region / Provenance) & Giao Vùng (`'a ∩ 'b`)

Nỗi sợ lớn nhất của người mới học xuất phát từ một hiểu lầm ngôn từ: khi nhìn thấy `fn pick_longer_message<'a>(x: &'a str, y: &'a str) -> &'a str`, họ tưởng `'a` là một chiếc đồng hồ đo thời gian gắn vào biến để "kéo dài" tuổi thọ của `x` hoặc `y`. **Hoàn toàn không phải vậy!**

Trong bộ kiểm tra mượn hiện đại của Rust (**Non-Lexical Lifetimes — NLL** và mô hình phân tích luồng *Polonius*), một vòng đời `'a` không phải số giây lúc chạy, cũng không nhất thiết kéo dài tới tận dấu ngoặc nhọn `}` đóng khối. Thực chất, `'a` là một **tập hợp các điểm thực thi trên đồ thị luồng điều khiển (*Control-Flow Graph — CFG*)** mà tại đó tham chiếu còn sống và quyền truy cập tương ứng vẫn phải được bảo toàn. Khi bạn viết cùng một tham số `'a` cho cả `x`, `y` và giá trị trả về, bạn đang đặt ra một **ràng buộc đại số**:
- Vùng sống của `x` phải chứa `'a` (tức `life(x) : 'a`).
- Vùng sống của `y` phải chứa `'a` (tức `life(y) : 'a`).
- Vì `'a` nằm gọn trong cả hai tập điểm thực thi của `x` và `y`, miền tối đa mà `'a` có thể vươn tới chính là **phần giao nhau (`'a = life(x) ∩ life(y)`)** — nói theo ngôn ngữ đời thường là **tuổi thọ của đầu vào chết sớm nhất**.

Hãy soi bảng dấu vết trạng thái quyền truy cập kiểu **Aquascope** (*R = Read, W = Write, O = Own*) từng dòng trên ví dụ hai phạm vi lồng nhau:

```text
Chương trình theo dõi                             Quyền tại mỗi dòng: msg_1 │ msg_2 │ result
──────────────────────────────────────────────────┼──────────────────────┼───────┼────────
let msg_1 = String::from("Dữ liệu công ty");      │ R, W, O              │ —     │ —
let result_outer_len = {                          │                      │       │
    let msg_2 = String::from("Tạm");              │ R, W, O              │ R,W,O │ —
    let res = pick_longer_message(&msg_1, &msg_2);│ R (mượn bởi `'a`)    │ R(`'a`)│ R, O
    // Tại đây `'a = life(msg_1) ∩ life(msg_2)`:  │ (mất W, O tạm thời)  │(mất W)│
    println!("Chọn: {res}");                      │ R (cuối cùng `'a`!)  │ R(`'a`)│ R (hết!)
    // ---> NLL: ngay sau dòng println!, `res`    │                      │       │
    //      không còn được dùng nữa! Quyền mượn   │ R, W, O (phục hồi!)  │ R,W,O │ (chết)
    //      trên cả msg_1 và msg_2 được TRẢ LẠI!  │                      │       │
    res.len()                                     │ R, W, O              │ R,W,O │ —
}; // <-- msg_2 bị Drop tại đây!                  │ R, W, O              │ (Drop)│ —
// Nếu dòng này cố dùng `res` -> E0597 vì `'a` bị │                      │       │
// chặn cứng bởi ranh giới Drop của `msg_2`!      │                      │       │
```

Nhìn vào bảng dấu vết trên, bạn thấy hai điều kỳ diệu của NLL trong Rust 2024:
1. Nhờ **NLL**, ngay sau lần sử dụng cuối cùng của `res` (`println!`), quyền ghi và sở hữu (`W, O`) của `msg_1` và `msg_2` được khôi phục ngay lập tức ngay cả khi vẫn còn nằm trong dấu `{ ... }`. Bạn thậm chí có thể `msg_2.push_str("...")` ngay dưới dòng `println!` đó nếu muốn.
2. Tuy nhiên, nếu bạn cố đưa bản thân tham chiếu `res` thoát ra ngoài dấu `}`, trình biên dịch sẽ báo **`E0597: 'msg_2' does not live long enough`**. Dù `msg_1` còn sống dài hơn rất nhiều ở bên ngoài, hợp đồng tại chữ ký `pick_longer_message<'a>` không hứa điều gì cụ thể hơn `'a = life(msg_1) ∩ life(msg_2)`.

<details>
<summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Xét đoạn mã sau:
```rust,ignore
fn pick_longer_message<'a>(x: &'a str, y: &'a str) -> &'a str {
    if x.len() >= y.len() { x } else { y }
}

fn main() {
    let long_outer = String::from("Chuỗi rất dài nằm ở phạm vi ngoài");
    let chosen;
    {
        let tiny_inner = String::from("abc");
        chosen = pick_longer_message(&long_outer, &tiny_inner);
    }
    println!("{chosen}");
}
```
Ở thời điểm chạy thực tế (*runtime*), chuỗi `long_outer` dài hơn hẳn `tiny_inner`, nên nhánh `if` chắc chắn sẽ trả về `x` (tức `long_outer`, vốn vẫn còn sống ở dòng `println!`). Vậy đoạn mã này có biên dịch thành công không? Vì sao?

- **Phân tích**: **Không biên dịch được (`E0597: tiny_inner does not live long enough`)!**
  Borrow Checker của Rust **không bao giờ đoán nhánh logic bên trong thân hàm** để nới lỏng hợp đồng tại nơi gọi; nó kiểm tra hoàn toàn dựa trên **chữ ký hàm** (*local / modular reasoning*). Chữ ký `fn pick_longer_message<'a>(x: &'a str, y: &'a str) -> &'a str` tuyên bố kết quả phụ thuộc vào giao điểm `'a` của cả `x` và `y`. Bởi `chosen` còn sống tới dòng `println!` bên ngoài dấu `}`, tập điểm thực thi `'a` bắt buộc phải kéo dài qua dấu `}` đó — buộc `tiny_inner` cũng phải được mượn vượt quá điểm bị `Drop` của chính nó! Nếu bạn thực sự cần giữ giá trị dài hơn ra ngoài khối, bạn phải tính toán xong dữ liệu nhỏ gọn (ví dụ `chosen.len()`) hoặc chuyển sang sở hữu (`chosen.to_string()`) trước khi `tiny_inner` kết thúc.
</details>

### 3. Tách biệt Vòng đời Độc lập (`'a` vs `'b`) — Tránh "Ràng buộc oan" & Quan hệ Bao hàm (`'b: 'a`)

Một sai lầm cực kỳ phổ biến sau khi vừa biết đến `<'a>` là hễ thấy hàm nhận nhiều tham chiếu liền gắn **cùng một ký hiệu `'a`** cho tất cả mọi tham số! Hãy tưởng tượng bạn viết hàm bóc tiền tố cấu hình như sau:

```rust,ignore
// ❌ Gắn nhầm cùng một vòng đời `'a` cho `prefix`!
fn strip_tag_overconstrained<'a>(line: &'a str, prefix: &'a str) -> &'a str {
    line.strip_prefix(prefix).unwrap_or(line).trim_start()
}
```

Điều gì sẽ xảy ra khi người gọi dùng hàm này? Vì `prefix` cũng mang `'a` giống hệt `line` và giá trị trả về, trình biên dịch **ép `prefix` phải sống ít nhất bằng với kết quả trả về** — dù bên trong thân hàm, `prefix` chỉ dùng để đối chiếu byte trong tích tắc rồi không bao giờ xuất hiện trong kết quả trả về nữa! Nếu người gọi tạo một chuỗi `prefix` tạm thời bên trong khối `{ ... }` để dọn dẹp một dòng cấu hình `line` dài hạn ngoài khối, `rustc` sẽ báo lỗi `E0597` một cách hoàn toàn oan uổng!

Cách sửa đúng chuẩn kỹ nghệ Rust 2024 là **chỉ gắn chung một tên vòng đời cho những tham chiếu thực sự có thể xuất hiện ở đầu ra**; các tham chiếu chỉ đọc để đối chiếu giữ nguyên vòng đời độc lập (hoặc dùng dạng lược bỏ):

```rust
// ✅ `prefix` có vòng đời riêng biệt, có thể hủy ngay sau khi hàm trả về
pub fn strip_tag_demo<'a>(line: &'a str, prefix: &str) -> &'a str {
    line.strip_prefix(prefix).unwrap_or(line).trim_start()
}
```

Khi viết `prefix: &str`, `rustc` tự hiểu `prefix` mang một vòng đời ẩn riêng biệt (như `'b`), hoàn toàn không ràng buộc gì với `'a` của `line` và đầu ra. Tương tự trong thiết kế thực tế của hàm tra cứu `lookup_entry_value<'doc>(entries: &[ConfigEntry<'doc>], target_key: &str) -> Option<&'doc str>`:
- Tham chiếu mượn danh sách `&[ConfigEntry<'doc>]` có vòng đời riêng (gọi là `'slice`).
- Tham chiếu `target_key: &str` có vòng đời riêng (gọi là `'key`).
- Chỉ có trường `value: &'doc str` nằm bên trong mỗi phần tử `ConfigEntry<'doc>` là mang vòng đời `'doc` của tài liệu gốc. Do đó, ngay sau khi gọi `lookup_entry_value(&entries, &temp_key)`, cả vector `entries` lẫn chuỗi tạm `temp_key` đều có thể bị xóa bỏ ngay lập tức trong khối con, trong khi lát cắt `&'doc str` trả về vẫn sống hoàn toàn hợp lệ miễn là văn bản gốc còn sống!

Trong những tình huống tinh vi hơn, khi hai đầu vào thực sự có thể xuất hiện ở đầu ra nhưng bạn biết chắc một đầu vào có tuổi thọ bao trùm đầu vào kia, Rust cho phép biểu diễn quan hệ thứ tự bộ phận giữa các vòng đời bằng **ràng buộc bao hàm (*outlives bound*)** `'long: 'short` (đọc là: *"vòng đời `'long` sống ít nhất bằng `'short`"*):

```rust
pub fn select_longer_outlives<'short, 'long: 'short>(
    short_ref: &'short str,
    long_ref: &'long str,
) -> &'short str {
    if short_ref.len() >= long_ref.len() { short_ref } else { long_ref }
}
```

Nhờ ràng buộc `'long: 'short`, bạn nói rõ với trình biên dịch rằng nếu nhánh `else` trả về `long_ref` thì việc thu hẹp nó thành `&'short str` hoàn toàn hợp lệ, vì mọi điểm thực thi thuộc `'short` đều nằm trọn bên trong `'long`. Thực tế ngay cả khi bạn không viết `'long: 'short` mà dùng chung `<'a>`, khả năng **Hiệp biến (*Covariance*)** của `&'a str` cũng tự động thu hẹp `'long` về `'short` tại nơi gọi — nhưng hiểu tường minh cú pháp `'long: 'short` sẽ trở thành chìa khóa khi bạn đọc các `struct` và `trait` phức tạp ở [Chương 12](./chuong_12.md).

### 4. Ba Quy tắc Suy luận Ngầm (*Lifetime Elision Rules*) & Cái bẫy trên `&self`

Thống kê trên hàng triệu dòng mã Rust thực tế cho thấy có hơn `85%` chữ ký hàm có tham chiếu rơi vào một vài mẫu lặp đi lặp lại. Để bạn không phải gõ `<'a>` khắp mọi nơi, nhóm thiết kế Rust đã chuẩn hóa **ba quy tắc suy luận ngầm (*Lifetime Elision Rules*)** mang tính tất định tuyệt đối. Trình biên dịch lần lượt áp dụng 3 quy tắc này **chỉ dựa trên chữ ký hàm** (tuyệt đối không nhìn vào thân hàm):

1. **Quy tắc 1 (Gán riêng cho từng tham số đầu vào)**: Mỗi vị trí tham chiếu đầu vào (mà chưa được đặt tên) nhận một tham số vòng đời độc lập riêng biệt:
   - `fn foo(a: &str, b: &str)` trở thành `fn foo<'a, 'b>(a: &'a str, b: &'b str)`.
   - Ngay cả một cấu trúc có tham số vòng đời như `fn count(entry: ConfigEntry<'_>)` cũng mang một vòng đời ẩn riêng biệt cho vị trí `'_`.
2. **Quy tắc 2 (Đúng một vòng đời đầu vào)**: Nếu sau Quy tắc 1 chỉ có **duy nhất một** vòng đời đầu vào (chú ý: ngay cả khi đó là một tuple chứa một tham chiếu, nhưng chỉ tính khi tổng số tham số vòng đời đầu vào bằng `1`), vòng đời đó được gán cho **tất cả** các tham chiếu ở kiểu trả về:
   - `fn first_word(s: &str) -> &str` trở thành `fn first_word<'a>(s: &'a str) -> &'a str`.
3. **Quy tắc 3 (Phương thức có `&self` hoặc `&mut self`)**: Nếu có nhiều vòng đời đầu vào, nhưng một trong số đó là `&self` hoặc `&mut self` (tức hàm là một phương thức trong khối `impl`), vòng đời của **`self`** được tự động gán cho tất cả các tham chiếu đầu ra:
   - `fn pick(&self, note: &str) -> &str` trở thành `fn pick<'a, 'b>(&'a self, note: &'b str) -> &'a str`.

Nếu chạy hết cả ba quy tắc mà vẫn còn ít nhất một tham chiếu ở **đầu ra** chưa xác định được vòng đời, `rustc` lập tức từ chối đoán mò và báo lỗi **`E0106`**.

**Nhưng hãy cẩn thận với cái bẫy tinh tế của Quy tắc 3!** Hãy so sánh hai phương thức đặt trên cùng một cấu trúc `SystemConfig<'a>`:

```text
Khai báo trong `impl<'a> SystemConfig<'a>`     Chữ ký thực chất sau Elision     Hệ quả lúc chạy tại nơi gọi
───────────────────────────────────────────┼────────────────────────────────┼────────────────────────────────────
fn name(&self) -> &str                     │ fn name<'b>(&'b self) -> &'b str│ Kết quả gắn với `self` (`'b`)!
                                           │                                │ Không thể drop `cfg` mà giữ lát cắt.
fn app_name_detached(&self) -> &'a str     │ fn ...<'b>(&'b self) -> &'a str │ Kết quả gắn với nguồn gốc `'a`!
                                           │                                │ Drop `cfg` xong lát cắt VẪN SỐNG!
```

Bẫy này còn nghiêm trọng gấp bội khi viết các bộ quét kiểu con trỏ có phương thức `&mut self` (như `ConfigScanner<'a>`):
- Nếu bạn viết `fn next_bad(&mut self) -> Option<&str>`, Quy tắc 3 tự động biến nó thành `fn next_bad<'b>(&'b mut self) -> Option<&'b str>`. Nghĩa là lát cắt trả về đang **giữ chặt quyền mượn khả biến `&mut self` của `scanner`**! Hễ bạn gọi `let first = scanner.next_bad();` rồi gọi tiếp `let second = scanner.next_bad();` trong khi vẫn còn dùng `first`, Borrow Checker sẽ chặn đứng bằng **`E0499: cannot borrow 'scanner' as mutable more than once at a time`** — bạn hoàn toàn không thể thu thập hai lát cắt cạnh nhau vào một `Vec`!
- Trái lại, khi bạn viết tường minh **`pub fn next_entry(&mut self) -> Option<Result<ConfigEntry<'a>, ConfigError>>`**, lát cắt trả về mang vòng đời **`'a` của văn bản gốc**, hoàn toàn **tách rời khỏi `&mut self`**! Ngay khi `next_entry` trả về xong, quyền mượn khả biến trên `scanner` kết thúc tức thì, còn các lát cắt `ConfigEntry<'a>` thu được vẫn sống song song thoải mái miễn là bộ đệm nguồn còn tồn tại. Đây chính là lý do trait `Iterator<Item = &'a str>` chuẩn của Rust luôn tách `'a` khỏi `&mut self`.

<details>
<summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Xét một bộ đọc tối giản dưới đây:
```rust,ignore
struct View<'a> {
    buf: &'a str,
}

impl<'a> View<'a> {
    fn slice_a(&self) -> &str { self.buf }
    fn slice_b(&self) -> &'a str { self.buf }
}

fn main() {
    let source = String::from("Rust 2024 Lifetimes");
    let borrowed = {
        let v = View { buf: &source };
        v.slice_a() // (1) Thử thay bằng v.slice_b()
    };
    println!("{borrowed}");
}
```
Với dòng `(1)` gọi `v.slice_a()`, chương trình có biên dịch được không? Nếu đổi thành `v.slice_b()` thì sao? Giải thích bằng Quy tắc Elision 3.

- **Phân tích**:
  1. Khi gọi **`v.slice_a()`**: **Lỗi biên dịch `E0597: 'v' does not live long enough`**! Vì `slice_a(&self) -> &str` áp dụng Quy tắc 3, viết đầy đủ thành `fn slice_a<'b>(&'b self) -> &'b str`. Kết quả `borrowed` trói chặt vào thời gian sống `'b` của biến cục bộ `v`, nên khi `v` bị hủy ở dấu `}` cuối khối con, `borrowed` không thể thoát ra dòng `println!`.
  2. Khi đổi thành **`v.slice_b()`**: **Biên dịch sạch và chạy hoàn hảo!** Vì `slice_b` ghi tường minh `-> &'a str`, không điền `'b` của `&self`. Do đó `borrowed` mang vòng đời `'a` gắn với `source` ở bên ngoài; khi `v` biến mất, kết quả vẫn hợp lệ chừng nào `source` còn sống!
</details>

### 5. Tính Phương sai (*Variance*): Vì sao `&'a T` Co giãn được còn `&mut &'a str` thì Bất biến?

Đây là phần kiến thức phân biệt người viết mã Rust trung bình với kỹ sư thiết kế thư viện chuẩn xác: **Tính Phương sai (*Variance*)** — quy tắc quyết định khi nào một kiểu có vòng đời dài `'long` được phép tự động ép thành kiểu có vòng đời ngắn `'short`.

Trong Rust an toàn, mọi kiểu chỉ xoay quanh hai quy tắc trực quan:
1. **Tham chiếu bất biến `&'a T` là Hiệp biến (*Covariant*) theo cả `'a` và `T`**:
   Nói đơn giản, bạn luôn có thể **thu hẹp** một thứ sống lâu thành một thứ sống ngắn hơn. Nếu một hàm yêu cầu `&'short str`, bạn thoải mái truyền vào một `&'static str`. Tương tự, một `Vec<&'static str>` có thể ép mượt mà về `Vec<&'short str>` khi chỉ đọc.
2. **Tham chiếu khả biến `&'a mut T` là Hiệp biến theo `'a`, nhưng TUYỆT ĐỐI BẤT BIẾN (*Invariant*) theo `T`**:
   Tại sao `&mut` lại khắt khe đến thế với kiểu `T` nằm phía sau nó? Hãy làm một phép thử phản chứng để thấy lỗ hổng chết người nếu `&mut &'a str` dám cho phép co giãn:

```text
PHẢN CHỨNG: Điều gì xảy ra nếu `&mut &'a str` KHÔNG bất biến theo `'a`?
  1. Ta có ô biến sống suốt đời app:   let mut global_slot: &'static str = "an toàn";
  2. Ta có chuỗi tạm sắp bị Drop:      let local = String::from("dữ liệu tạm trên heap");
  3. Giả sử Rust cho phép gọi:         replace_if_longer(&mut global_slot, &local);
     -> Bên trong hàm: `*slot = &local;` (ghi đè địa chỉ Heap của `local` vào `global_slot`!)
  4. Thoát khối con: `local` bị `Drop`, vùng nhớ Heap của nó bị giải phóng!
  5. Ở ngoài khối con: `global_slot` vẫn có kiểu `&'static str`, nhưng lại trỏ vào vùng Heap ĐÃ CHẾT!
     => USE-AFTER-FREE NGHIÊM TRỌNG!
```

Chính để chặn đứng thảm họa ở bước 3, trình biên dịch quy định: mọi kiểu nằm sau tham chiếu khả biến `&mut T` (ở đây `T = &'a str`) phải **bất biến (khớp chính xác tuyệt đối)**. Khi bạn viết `let mut slot: &'static str = ...;` rồi truyền `&mut slot` cùng với `&local` vào `replace_if_longer<'a>(slot: &mut &'a str, candidate: &'a str)`, `rustc` nhìn thấy `slot` khóa cứng `'a = 'static` nên bắt buộc `candidate` cũng phải sống `'static` — và chặn ngay `&local` bằng `E0597: 'local' does not live long enough`!

Ngược lại, nếu bạn **không** khóa biến `slot` ở kiểu `&'static str` (ví dụ khai báo `let mut slot = DEFAULT_FALLBACK_ENDPOINT;` mà không chú thích `: &'static str`, và không bao giờ đòi dùng `slot` như một `&'static str` sau điểm `local` kết thúc), trình suy luận kiểu thông minh của Rust sẽ tự động gán cho `slot` kiểu `&'local str` ngay từ đầu — khi đó cả hai đối số đều khớp chính xác `'a = 'local` và hàm biên dịch trơn tru!

**Cơ chế Tái mượn (*Reborrowing*) của `&mut T`**:
Một hệ quả nữa liên quan trực tiếp đến tính bất biến: bình thường `&mut T` **không** hiện thực `Copy` (vì không được phép có hai tham chiếu khả biến trỏ tới cùng dữ liệu tồn tại song song). Vậy tại sao trong `main()` bạn có thể truyền một `r: &mut String` vào `helper(r)` hai lần liên tiếp mà `r` không bị *Move* mất ngay sau lần gọi đầu tiên? Câu trả lời là trình biên dịch ngầm thực hiện phép **tái mượn (*reborrow*)**: biến `helper(r)` thành `helper(&mut *r)`! Tham chiếu tái mượn có vòng đời ngắn hơn nằm lồng bên trong `r`; trong lúc `helper` chạy thì `r` tạm thời bị đóng băng, và ngay khi `helper` trả về, `r` được mở khóa hoàn toàn để sử dụng tiếp!

### 6. Phân biệt `&'static str` với `T: 'static`, Vòng đời ẩn `'_`, và Chẩn đoán Mượn Chồng chéo

Rất nhiều lập trình viên mới học Rust sợ hãi khi gặp thông báo lỗi khi viết code đa luồng (`std::thread::spawn`) hoặc trait error yêu cầu **`T: 'static`**, vì tưởng lầm rằng *"mình phải biến mọi dữ liệu thành biến toàn cục sống mãi không bao giờ hủy"*.

Hãy phân tách rạch ròi hai khái niệm hoàn toàn khác nhau cùng dùng từ khóa `'static`:

1. **`&'static T` (Vòng đời của một Tham chiếu)**:
   Đây là một tham chiếu trỏ tới dữ liệu nằm cố định từ lúc khởi động đến lúc tắt tiến trình — tiêu biểu là chuỗi hằng nhúng trong phân vùng `.rodata` của tệp thực thi (`pub const CERTIFIED_BANNER: &str = "...";`) hoặc hằng số `static`. Tham chiếu `&'static str` bản thân nó vẫn có thể thu hẹp về bất kỳ `'a` ngắn hơn nào nhờ tính hiệp biến.
2. **`T: 'static` (Ràng buộc trên Kiểu sở hữu hoặc Kiểu chứa tham chiếu)**:
   Ràng buộc này **không** nói biến kiểu `T` bắt buộc phải sống mãi không được `Drop`. Nó chỉ khẳng định: **bên trong cấu trúc của `T` không chứa bất kỳ tham chiếu mượn ngắn hạn nào** (ngoại trừ `&'static` nếu có).
   - Kiểu `String`, `Vec<u8>`, `i32` và `ConfigError` của chúng ta **đều thỏa mãn `T: 'static`**, bởi chúng tự sở hữu dữ liệu hoặc chỉ giữ `&'static str` tên trường cấu hình! Bạn hoàn toàn có thể tạo `let s = String::from("abc");`, truyền quyền sở hữu `s` sang một hàm đòi `T: 'static` hoặc hủy `s` bất cứ lúc nào.
   - Trái lại, `SystemConfig<'a>` (khi `'a` mượn từ một `String` cục bộ) **không** thỏa mãn `'static` vì nó đang giữ lát cắt trỏ vào vùng nhớ có thể bị hủy trước khi chương trình kết thúc.

**Tại sao thiết kế kiểu lỗi `ConfigError` nên tránh mang vòng đời `'a`?**
Trong thực tế, khi xây dựng `SystemConfig<'a>`, rất dễ có cám dỗ cho `ConfigError<'a>` mượn luôn tên khóa sai từ chuỗi nguồn `raw` để tiết kiệm cấp phát. Tuy nhiên, nếu `ConfigError` mang `<'a>`, người gọi hàm không thể dùng toán tử `?` để đẩy lỗi ra khỏi hàm đóng gói hay tương thích với chuẩn `Box<dyn std::error::Error + Send + Sync + 'static>`, vì nhánh lỗi cứ giữ chặt mượn tới chuỗi cấu hình nguồn ngay cả khi chỉ muốn giữ thông điệp lỗi! Do đó, trong `code/ch08/src/main.rs`, đường lỗi (*cold path*) dùng các nhãn `&'static str` cho tên trường chuẩn (`"port"`, `"monthly_fee"`) và chỉ cấp phát `String` ở nhánh hiếm `UnknownKey`, giữ cho `ConfigError: std::error::Error + 'static`.

**Sử dụng Vòng đời Ẩn `'_` (*Anonymous Lifetime*) trong Rust 2024**:
Khi viết chữ ký hàm hoặc `impl` cho một kiểu có mang tham số vòng đời mà bên trong hàm bạn không cần đặt tên cho tham số đó, Rust khuyến khích dùng **`'_`** để người đọc thấy ngay kiểu đó đang mượn dữ liệu, thay vì giấu nhẹm dấu vết:
- Ví dụ: `impl fmt::Display for ConfigError` không có tham số vòng đời, còn trong `fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result` hay `fn check_unique_nonempty<T>(slot: &Option<T>, entry: ConfigEntry<'_>, field: &'static str)`, ký hiệu `'_` cho thấy `entry` có mang tham chiếu mượn nhưng vòng đời của nó không ràng buộc gì với giá trị trả về.

<details>
<summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Quan sát hai đoạn gọi hàm `replace_if_longer<'a>(slot: &mut &'a str, candidate: &'a str)` dưới đây:
```rust,ignore
// Trường hợp A:
let mut slot_a: &'static str = "mặc định";
let heap_a = String::from("chuỗi dài hơn nằm trên heap");
replace_if_longer(&mut slot_a, &heap_a);
println!("{slot_a}");

// Trường hợp B:
let mut slot_b = "mặc định";
let heap_b = String::from("chuỗi dài hơn nằm trên heap");
replace_if_longer(&mut slot_b, &heap_b);
println!("{slot_b}");
```
Cả hai trường hợp đều dùng chuỗi hằng `"mặc định"` làm giá trị ban đầu và biến `heap_*` cục bộ làm ứng viên. Trường hợp nào biên dịch thành công, trường hợp nào bị từ chối? Tại sao?

- **Phân tích**:
  - **Trường hợp A BỊ TỪ CHỐI (`E0597: 'heap_a' does not live long enough`)**: Do bạn ghi chú thích tường minh `: &'static str` trên `slot_a`, kiểu bên trong `&mut slot_a` bị khóa cứng là `&'static str`. Vì `&mut T` **bất biến (*invariant*)** theo `T`, trình biên dịch bắt buộc tham số `'a` của hàm phải là `'static`, dẫn tới ép `&heap_a` phải sống `'static` — điều bất khả thi với biến `String` cục bộ!
  - **Trường hợp B BIÊN DỊCH THÀNH CÔNG**: Khi bỏ chú thích `: &'static str`, Rust thực hiện **suy luận kiểu dựa trên phạm vi sử dụng** (*type inference with variance*): ban đầu `"mặc định"` có kiểu `&'static str`, nhưng nhờ tính hiệp biến của `&'a str` và vì `slot_b` chỉ cần sống tới dòng `println!("{slot_b}")` (nằm trong cùng tầm vực sống của `heap_b`), trình biên dịch tự động chọn cho `slot_b` kiểu `&'local str` (ngắn hơn `'static`). Lúc này cả `&mut slot_b` và `&heap_b` đều khớp đúng cùng một `'local`, hoàn toàn an toàn vì `slot_b` ngừng sử dụng trước khi `heap_b` bị `Drop`!
</details>

### 7. Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

| Khía cạnh kỹ thuật | `C / C++` | `Python / JS / Go` | `Rust 2024` |
|---|---|---|---|
| **Lát cắt không sao chép (*Zero-copy slice*)** | `char*` hoặc `std::string_view`: nhanh nhưng **không kiểm tra vòng đời**; trả về lát cắt trỏ biến cục bộ gây UAF âm thầm | Cắt chuỗi thường **tạo bản sao trên Heap** hoặc giữ cả chuỗi gốc sống trên Heap qua **GC** (tránh được UAF nhưng tốn bộ nhớ & chu kỳ quét) | **`&'a str`**: Fat pointer `16` byte (`ptr \| len`), **0 sao chép, 0 GC**, trình biên dịch chứng minh an toàn bộ nhớ 100% trước khi chạy |
| **Trả về tham chiếu tới biến cục bộ** | Biên dịch lọt (hoặc chỉ cảnh báo `-Wdangling-pointer` chưa triệt để); bùng nổ ngẫu nhiên lúc chạy | Không có khái niệm con trỏ treo Stack vì biến thoát hàm được kéo (*escape*) lên Heap có GC quản lý | Chặn đứng tuyệt đối ở **2 lớp** (`E0106` tại chữ ký & `E0515` tại thân hàm) |
| **Ghi đè tham chiếu qua con trỏ cấp 2** | `const char** p` cho phép gán con trỏ Stack ngắn hạn vào biến toàn cục mà không có hàng rào nào | Mọi tham chiếu trỏ tới đối tượng GC quản lý nên tự giữ đối tượng sống tiếp | **`&mut &'a T` bất biến theo `'a`**, triệt tiêu mọi lỗ hổng hạ cấp vòng đời |
| **Chi phí kiểm tra an toàn** | `0` lúc biên dịch — trả bằng rủi ro CVE, ASan/Valgrind chỉ bắt được nhánh test đã chạy | Chi phí lúc chạy (*runtime overhead*) cho GC / Reference Counting | **0 byte, 0 chu kỳ CPU lúc chạy**: toàn bộ dấu `'a` biến mất hoàn toàn sau khi `rustc` hạ xuống mã LLVM |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Lạm dụng `.clone()` / `.to_string()` mọi nơi chỉ để "né Borrow Checker"**:
   - ❌ **Đối mẫu**: Đổi toàn bộ trường trong `struct Config` sang `String` và gọi `.to_string()` trên từng dòng cấu hình ngay cả khi chuỗi nguồn gốc đã nằm nguyên trong bộ đệm suốt vòng đời tác vụ.
   - ✅ **Chuẩn mực**: Dùng lát cắt **`&'a str`** (`SystemConfig<'a>`) cho đường phân tích nóng (*hot path*), chỉ cấp phát `String` khi thực sự cần dữ liệu sống độc lập lâu hơn bộ đệm nguồn hoặc cần chuẩn hóa lại chuỗi.
2. **Gán cùng một `'a` cho mọi tham số đầu vào chỉ vì tiện tay**:
   - ❌ **Đối mẫu**: `fn strip_tag<'a>(line: &'a str, prefix: &'a str) -> &'a str` — ép `prefix` phải sống lâu ngang kết quả dù không hề được trả về.
   - ✅ **Chuẩn mực**: Tách **`prefix: &str`** mang vòng đời ẩn riêng biệt (`fn strip_tag<'a>(line: &'a str, prefix: &str) -> &'a str`), cho phép biến truy vấn hoặc tiền tố tạm bị `Drop` ngay sau lời gọi hàm.
3. **Để Quy tắc Elision 3 tự động gắn lát cắt từ `&mut self` trong bộ phân tích luồng**:
   - ❌ **Đối mẫu**: `fn next_entry(&mut self) -> Option<&str>` — khóa chặt quyền mượn khả biến `&mut self` theo kết quả trả về, gây `E0499` khi lấy phần tử thứ hai.
   - ✅ **Chuẩn mực**: Gắn rõ kết quả vào tham số vòng đời nguồn của struct: **`fn next_entry(&mut self) -> Option<Result<ConfigEntry<'a>, ConfigError>>`**, giải phóng `&mut self` ngay lập tức sau mỗi bước quét.
4. **Cố đưa vòng đời `'a` vào kiểu lỗi chuẩn hoặc nhầm `T: 'static` là "sống vĩnh viễn"**:
   - ❌ **Đối mẫu**: Nhét `&'a str` vào mọi biến thể của `ConfigError<'a>` gây cản trở truyền lỗi qua biên giới luồng hoặc kết hợp `Error + 'static`.
   - ✅ **Chuẩn mực**: Giữ `ConfigError` thỏa **`'static`** bằng cách sử dụng nhãn `&'static str` cho tên trường tĩnh (và `String` chỉ ở nhánh lỗi hiếm gặp), đồng thời hiểu đúng `String: 'static` hoàn toàn tương thích.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Dưới đây là `5` thí nghiệm độc lập có thể chạy trực tiếp với `rustc --edition 2024` để bạn kiểm chứng tận mắt từng quy tắc vòng đời trước khi bước vào toàn bộ dự án `code/ch08/src/main.rs`:

### Thí nghiệm 1: Giao vùng Vòng đời `'a = 'outer ∩ 'inner` & Chứng minh Zero-Copy qua Địa chỉ Bộ nhớ

```rust
fn pick_longer<'a>(x: &'a str, y: &'a str) -> &'a str {
    if x.len() >= y.len() { x } else { y }
}

fn is_inside(haystack: &str, needle: &str) -> bool {
    let h0 = haystack.as_ptr().addr();
    let n0 = needle.as_ptr().addr();
    (h0..=(h0 + haystack.len())).contains(&n0)
        && (h0..=(h0 + haystack.len())).contains(&(n0 + needle.len()))
}

fn main() {
    let outer = String::from("Cấu hình bền vững của cụm máy chủ");
    let chosen_len = {
        let inner = String::from("Ngắn");
        let chosen = pick_longer(&outer, &inner);
        assert!(is_inside(&outer, chosen)); // Trỏ thẳng vào bộ đệm của `outer`, 0 copy!
        println!("Bên trong khối con chọn: '{chosen}'");
        chosen.len()
    }; // `inner` hết hạn tại đây, nên `chosen` cũng kết thúc tại đây dù trỏ vào `outer`!
    assert_eq!(chosen_len, outer.len());
}
```

### Thí nghiệm 2: Tách biệt Vòng đời Độc lập (`'doc` vs `'_`) Để Hủy Sớm Biến Truy vấn

```rust
struct Entry<'doc> {
    key: &'doc str,
    val: &'doc str,
}

// Đầu ra `'doc` chỉ phụ thuộc dữ liệu bên trong `entries`, hoàn toàn ĐỘC LẬP với `entries` và `key`!
fn find_val<'doc>(entries: &[Entry<'doc>], target_key: &str) -> Option<&'doc str> {
    entries.iter().find(|e| e.key == target_key).map(|e| e.val)
}

fn main() {
    let doc = String::from("RustCloud-Prod");
    let val_out = {
        let entries = vec![Entry { key: "app", val: &doc[..9] }];
        let temp_query = String::from("app");
        find_val(&entries, &temp_query)
    }; // Cả `entries` lẫn `temp_query` đều đã Drop!
    assert_eq!(val_out, Some("RustCloud"));
    println!("Giá trị tách ra vẫn sống an toàn: {:?}", val_out);
}
```

### Thí nghiệm 3: Quy tắc Elision 3 (`&self -> &str`) vs Vòng đời Tách rời (`&self -> &'a str`)

```rust
struct ConfigView<'a> {
    app: &'a str,
}

impl<'a> ConfigView<'a> {
    fn app_elided(&self) -> &str {
        self.app // Quy tắc 3: kết quả gắn chặt vào `&self`
    }

    fn app_detached(&self) -> &'a str {
        self.app // Tách rời: kết quả gắn vào `'a` gốc, sống lâu hơn `self`!
    }
}

fn main() {
    let raw = String::from("Gateway-Alpha");
    let view = ConfigView { app: &raw };
    assert_eq!(view.app_elided(), "Gateway-Alpha");

    let detached = view.app_detached();
    drop(view); // `view` đã bị tiêu hủy, nhưng `detached` vẫn hoàn toàn hợp lệ!
    assert_eq!(detached, "Gateway-Alpha");
    println!("Sau drop(view), app_detached = '{detached}'");
}
```

### Thí nghiệm 4: Bộ quét Trạng thái `MiniScanner<'a>` Cho phép Nhiều Lát cắt Sống Song Song

```rust
struct MiniScanner<'a> {
    rest: &'a str,
}

impl<'a> MiniScanner<'a> {
    // Phải ghi rõ `-> Option<&'a str>` thay vì `-> Option<&str>`!
    fn next_line(&mut self) -> Option<&'a str> {
        if self.rest.is_empty() {
            return None;
        }
        let (head, tail) = self.rest.split_once('\n').unwrap_or((self.rest, ""));
        self.rest = tail;
        Some(head)
    }
}

fn main() {
    let buf = String::from("port=8080\nenv=prod\n");
    let mut scanner = MiniScanner { rest: &buf };
    let first = scanner.next_line().unwrap();
    let second = scanner.next_line().unwrap(); // Hợp lệ vì `first` mượn từ `'a`, không khóa `&mut scanner`!
    assert_eq!((first, second), ("port=8080", "env=prod"));
    println!("Quét song song thành công: {first} | {second}");
}
```

### Thí nghiệm 5: Tính Bất biến của `&mut &'a str`, Quan hệ `'long: 'short` & Phân biệt `'static`

```rust
fn update_if_longer<'a>(slot: &mut &'a str, candidate: &'a str) -> bool {
    if candidate.len() > slot.len() {
        *slot = candidate;
        true
    } else {
        false
    }
}

fn require_static_owned<T: 'static>(val: T) -> usize {
    // String, Vec, i32 đều thỏa T: 'static dù không sống vĩnh viễn!
    std::mem::size_of_val(&val)
}

fn main() {
    let mut best = "ngắn"; // Không khóa `: &'static str`, nên suy luận được về `'local`
    let local = String::from("chuỗi dài nằm trên heap");
    assert!(update_if_longer(&mut best, &local));
    assert_eq!(best, "chuỗi dài nằm trên heap");

    let owned = String::from("chủ sở hữu độc lập");
    assert!(require_static_owned(owned) > 0);
    println!("Kiểm chứng invariance & T: 'static hoàn tất!");
}
```

> **Mã nguồn chuẩn thực hành đầy đủ (`code/ch08/src/main.rs`)**: Cài đặt hoàn chỉnh bộ phân tích cấu hình zero-copy `ConfigScanner<'a>` (`Iterator`), `SystemConfig<'a>`, kiểu lỗi `'static` `ConfigError`, các hàm giải phẫu vòng đời `pick_longer_message`, `strip_tag`, `select_longer_with_outlives`, `replace_if_longer`, `lookup_entry_value` và phép đo kiểm chứng zero-copy `is_borrowed_from` cùng **22 unit tests**. Chạy `cd code && cargo run -p ch08` và `cd code && cargo test -p ch08` để kiểm chứng toàn bộ.

### Giải phẫu Kiến trúc Crate `ch08` & các Bất biến Thiết kế

Crate `code/ch08/src/main.rs` bảo vệ toàn bộ mã bằng `#![forbid(unsafe_code)]`, hoàn toàn không sử dụng `#[allow(dead_code)]`, và minh họa năm quyết định kiến trúc thực chiến mà bạn sẽ gặp lại ở các chương bộ phân tích giao thức và cơ sở dữ liệu:

1. **Bộ máy Quét Zero-Copy `ConfigScanner<'a>` & Trait `Iterator`**:
   Thay vì đọc từng dòng qua `String` đệm hay tách `Vec<String>` trên Heap, `ConfigScanner<'a>` giữ duy nhất một con trỏ lát cắt `remaining: &'a str` và bộ đếm `next_line: usize`. Mỗi nhịp gọi `next_entry(&mut self)` cắt trực tiếp dòng kế tiếp bằng `.split_once('\n')`, tự động bóc ký tự `\r` của chuẩn CRLF Windows, bỏ qua dòng trống và dòng chú thích `#`, rồi trả về `ConfigEntry<'a>` mang cặp lát cắt `(key, value)` trỏ thẳng vào bộ đệm gốc `source`. Việc cài đặt trait `Iterator<Item = Result<ConfigEntry<'a>, ConfigError>>` chứng minh tại sao `Item` phải gắn vòng đời `'a` chứ không gắn vòng đời `&mut self` — nhờ đó caller có thể gọi `.collect::<Result<Vec<_>, _>>()` thu thập mọi lát cắt cùng lúc với **0 byte sao chép chuỗi lên Heap**. Ngoài ra, hai phương thức `remaining(&self) -> &str` và `remaining_source(&self) -> &'a str` đặt cạnh nhau minh họa trực tiếp sự khác biệt giữa Quy tắc Elision 3 và vòng đời tách rời `'a`.
2. **Xác thực Lược đồ Không Trùng Lặp qua Hàm Trợ giúp Dùng chung (`SystemConfig<'a>`)**:
   Hàm `SystemConfig::parse(raw: &'a str)` đi qua luồng `ConfigScanner::new(raw)` một lượt duy nhất (*single-pass*). Ba trường chuỗi (`app_name`, `env`, `endpoint`) dùng chung hàm trợ giúp `assign_unique_str<'a>` (gọi qua `check_unique_nonempty`) để kiểm tra đồng nhất các bất biến: không khai báo trùng (`DuplicateKey`) và không bỏ trống giá trị (`EmptyValue`). Các trường số `port: u16` (chặn `0`) và `monthly_fee: f64` (chặn số âm, `NaN`, `Infinity`) bảo đảm tính hữu hạn và chặt chẽ dữ liệu đầu vào trước khi khởi tạo `SystemConfig<'a>`. Khi kết thúc vòng quét, phân biệt rạch ròi giữa tệp chỉ có comment (`EmptyInput`) với tệp thiếu trường bắt buộc (`MissingRequiredField`).
3. **Tách Ràng buộc Lỗi `ConfigError: 'static` khỏi Đời sống Nguồn `'a`**:
   Các biến thể lỗi của `ConfigError` chỉ dùng các nhãn trường cố định `&'static str` (như `"app_name"`, `"port"`) cho những khóa đã biết trong lược đồ, và chỉ cấp phát `String` trong nhánh hiếm `UnknownKey`. Nhờ cài đặt `fmt::Display` và `std::error::Error`, kiểu lỗi này thỏa mãn `Error + 'static`, giúp các tầng gọi bên trên xử lý hoặc ném lỗi lên luồng khác sau khi chuỗi cấu hình gốc đã bị giải phóng.
4. **Các Phép toán Vòng đời Nâng cao & Tách biệt Đầu vào**:
   - `pick_longer_message<'a>` thể hiện giao vùng hai đầu vào đồng hạng.
   - `strip_tag<'a>(line: &'a str, prefix: &str) -> &'a str` và `lookup_entry_value<'doc>(entries: &[ConfigEntry<'doc>], target_key: &str) -> Option<&'doc str>` tách rời hoàn toàn tuổi thọ của tham chiếu truy vấn khỏi kết quả trả về.
   - `select_longer_with_outlives<'short, 'long: 'short>` biểu diễn rõ ràng ràng buộc bao hàm `'long: 'short`.
   - `replace_if_longer<'a>(slot: &mut &'a str, candidate: &'a str)` chứng minh tính bất biến của `&mut &'a str` và cập nhật tham chiếu an toàn trong một ô mượn.
5. **Kiểm chứng Zero-Copy Bằng Địa chỉ Thật (`is_borrowed_from`)**:
   Sử dụng API Strict Provenance thuần an toàn `.as_ptr().addr()` (không cần `unsafe`), hàm `is_borrowed_from(haystack, needle)` kiểm tra trực tiếp địa chỉ đầu và cuối của `needle` có nằm lọt trong phạm vi bộ đệm của `haystack` hay không. Bộ `22` unit tests kiểm chứng từ lát cắt UTF-8 tiếng Việt đa byte (`"Máy chủ Việt Nam 🦀"`), xuống dòng `\r\n`, ngắt tách `app_name_detached` sau khi `drop(cfg)`, cho đến mọi nhánh lỗi biên dịch/dữ liệu của bộ phân tích.

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục nhanh |
|---|---|---|---|
| **E0106** | `missing lifetime specifier: expected named lifetime parameter` | Hàm trả về tham chiếu mượn nhưng không có tham số tham chiếu nào (hoặc có >= 2 đầu vào mà thiếu `&self`) khiến 3 quy tắc Elision không suy ra được nguồn gốc. | Nếu hàm tự tạo dữ liệu cục bộ, đổi kiểu trả về sang giá trị sở hữu (`String`); nếu chọn giữa nhiều tham chiếu đầu vào, thêm `<'a>` nối đầu vào và đầu ra tương ứng. |
| **E0515** | ``cannot return reference to local variable `s` `` | Thân hàm cố ý trả về tham chiếu trỏ tới biến được tạo bên trong chính hàm đó và sắp bị `Drop` ở dấu `}`. | Chuyển quyền sở hữu ra ngoài bằng cách trả về trực tiếp kiểu sở hữu (`String`, `Vec<T>`) thay vì tham chiếu `&`. |
| **E0597** | `` `temp` does not live long enough (borrowed value does not live long enough)`` | Tham chiếu mượn biến bên trong khối con (hoặc biến cục bộ `local` truyền vào ô `&mut &'static str` bất biến) nhưng vẫn được sử dụng sau điểm biến gốc bị `Drop`. | Đưa biến gốc ra phạm vi bao ngoài, thu hẹp thời gian dùng tham chiếu vào trong khối con, hoặc bỏ chú thích `: &'static str` dư thừa trên biến nhận. |
| **E0621** | ``explicit lifetime required in the type of `y` `` | Đã ghi `<'a>` cho một tham số và đầu ra, nhưng thân hàm lại có nhánh trả về một tham số khác (như `y: &str`) vốn chưa được gắn `'a`. | Gắn cùng `'a` cho tham số còn lại (`y: &'a str`) hoặc thêm ràng buộc `'b: 'a` nếu tuổi thọ khác nhau. |
| **E0499** | ``cannot borrow `c` as mutable more than once at a time`` | Gọi phương thức `&mut self -> &str` hai lần liên tiếp khi lát cắt đầu tiên vẫn còn dùng — do Quy tắc Elision 3 gắn kết quả chặt vào `&mut self`. | Tách vòng đời trả về của phương thức sang vòng đời nguồn `'a` của `struct` (`&mut self -> &'a str`) thay vì để Elision gắn vào `&mut self`. |

### Chẩn đoán Thực tế Cho các Lỗi Kinh điển (`E0106`, `E0597`, `E0621`, `E0499`)

```rust,ignore
// ❌ ĐOẠN MÃ MINH HỌA CÁC LỖI VÒNG ĐỜI (dùng `rust,ignore` để không làm gãy CI):
fn longer(x: &str, y: &str) -> &str { // E0106: 2 đầu vào, không có `&self`
    if x.len() > y.len() { x } else { y }
}

fn wrong_annotation<'a>(x: &'a str, y: &str) -> &'a str { // E0621: thiếu `'a` ở `y`
    if x.len() > y.len() { x } else { y }
}

fn invariant_slot() {
    let mut slot: &'static str = "ban đầu";
    let local = String::from("chuỗi dài hơn nằm trên heap");
    fn overwrite<'a>(s: &mut &'a str, cand: &'a str) {
        if cand.len() > s.len() { *s = cand; }
    }
    overwrite(&mut slot, &local); // E0597: `&mut &'static str` bất biến ép `local` sống `'static`!
    let check_static: &'static str = slot;
    println!("{check_static}");
}

struct Cursor<'a> { buf: &'a str }
impl<'a> Cursor<'a> {
    fn next_elided(&mut self) -> &str { self.buf } // Bẫy Elision 3: gắn vào `&mut self`!
}
fn test_elision() {
    let mut c = Cursor { buf: "a=1" };
    let r1 = c.next_elided();
    let r2 = c.next_elided(); // E0499: `c` vẫn đang bị mượn `&mut` bởi `r1`!
    println!("{r1} {r2}");
}
```

Đầu ra chẩn đoán nguyên bản từ `rustc --edition 2024`:

```text
error[E0106]: missing lifetime specifier
 --> src/main.rs:1:32
  |
1 | fn longer(x: &str, y: &str) -> &str {
  |              ----     ----     ^ expected named lifetime parameter
  |
  = help: this function's return type contains a borrowed value, but the signature does not say whether it is borrowed from `x` or `y`
help: consider introducing a named lifetime parameter
  |
1 | fn longer<'a>(x: &'a str, y: &'a str) -> &'a str {
  |          ++++     ++          ++          ++

error[E0621]: explicit lifetime required in the type of `y`
 --> src/main.rs:6:43
  |
6 |     if x.len() > y.len() { x } else { y }
  |                                       ^ lifetime `'a` required
  |
help: add explicit lifetime `'a` to the type of `y`
  |
5 | fn wrong_annotation<'a>(x: &'a str, y: &'a str) -> &'a str {
  |                                         ++

error[E0597]: `local` does not live long enough
  --> src/main.rs:15:26
   |
10 |     let mut slot: &'static str = "ban đầu";
   |                   ------------ type annotation requires that `local` is borrowed for `'static`
11 |     let local = String::from("chuỗi dài hơn nằm trên heap");
   |         ----- binding `local` declared here
...
15 |     overwrite(&mut slot, &local);
   |                          ^^^^^^ borrowed value does not live long enough
...
18 | }
   | - `local` dropped here while still borrowed

error[E0499]: cannot borrow `c` as mutable more than once at a time
  --> src/main.rs:27:14
   |
26 |     let r1 = c.next_elided();
   |              - first mutable borrow occurs here
27 |     let r2 = c.next_elided();
   |              ^ second mutable borrow occurs here
28 |     println!("{r1} {r2}");
   |                -- first borrow later used here
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ
1. **Bản chất thực của `'a`**: Là tập các điểm thực thi trên đồ thị luồng điều khiển (CFG) mà tại đó tham chiếu còn dùng được; `'a` không kéo dài tuổi thọ của biến gốc mà buộc kết quả khớp với phần giao nhau (`life(x) ∩ life(y)`).
2. **Bảo vệ 2 lớp chống Tham chiếu lơ lửng**: Lớp 1 (`E0106`) kiểm tra nguồn gốc tại chữ ký hàm; Lớp 2 (`E0515`, `E0597`) đối chiếu thứ tự `Drop` LIFO và vùng sống NLL bên trong thân hàm.
3. **Ba quy tắc Elision & Cái bẫy `&self`**: Tự suy luận được với `1` đầu vào hoặc có `&self` / `&mut self`, nhưng phương thức con trỏ nên trả về `'a` tách rời thay vì `&str` mặc định nếu muốn kết quả sống vượt qua `&self`.
4. **Tách biệt vòng đời & Tính bất biến**: Đừng gắn chung `'a` cho tham số chỉ dùng để đối chiếu; nhớ `&mut T` bất biến theo `T` để bảo vệ ô nhớ trước hành vi hạ cấp vòng đời.
5. **Phân biệt `&'static str` với `T: 'static`**: `&'static str` là lát cắt tĩnh trong `.rodata`; còn `T: 'static` nghĩa là kiểu không giữ mượn ngắn hạn (bao gồm `String`, `ConfigError`), hoàn toàn tương thích với giải phóng sớm.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Tách biệt Vòng đời Tra cứu & Giá trị Dự phòng)**:
   Sử dụng `ConfigEntry<'a>`, `ConfigScanner::collect_entries`, `lookup_entry_value`, và `is_borrowed_from` của `ch08`, viết hàm `resolve_setting<'a>(entries: &[ConfigEntry<'a>], key: &str, default_val: &'a str) -> &'a str` tìm giá trị ứng với `key` (bỏ qua nếu giá trị rỗng), trả về `default_val` nếu không tìm thấy. Trong `main()`, chứng minh `key` là một `String` tạo trong khối con bị hủy ngay sau lời gọi, nhưng lát cắt kết quả vẫn hợp lệ bên ngoài khối.

2. **Bài tập 2 (Trung bình — Thu thập Giá trị Dài nhất Zero-Copy Bằng `ConfigScanner` & `replace_if_longer`)**:
   Viết hàm `longest_entry_value<'a>(source: &'a str) -> Result<Option<&'a str>, ConfigError>` duyệt `ConfigScanner::new(source)` và dùng `replace_if_longer` để tìm giá trị (`entry.value`) dài nhất khác rỗng mà **không cấp phát thêm bất kỳ `String` nào trên Heap**. Nếu cấu hình có lỗi cú pháp, trả về ngay `Err`. Kiểm chứng trong `main()` bằng `is_borrowed_from`.

3. **Bài tập 3 (Nâng cao — `AuditSnapshot<'cfg, 'tag>` Đa Vòng đời & Tách Rời `'cfg` khỏi `&self`)**:
   Định nghĩa cấu trúc `AuditSnapshot<'cfg, 'tag>` chứa `config: SystemConfig<'cfg>` và `tag: &'tag str`, với hai phương thức:
   - `fn parse_with_tag(raw: &'cfg str, tag: &'tag str) -> Result<Self, ConfigError>`
   - `fn longest_config_field(&self) -> &'cfg str` (trả về lát cắt dài nhất trong `{app_name, env, endpoint}` qua `pick_longer_message`, mang vòng đời **`'cfg` tách rời khỏi `&self` và `'tag`**).
   Chứng minh trong `main()` rằng khi tạo `AuditSnapshot` bên trong một khối con với `tag` là `String` tạm thời rồi hủy cả `snap` lẫn `tag` ở cuối khối, lát cắt `'cfg` lấy từ `longest_config_field()` vẫn sống ngoài khối và vượt qua `is_borrowed_from`.

---

### Gợi ý & Lời giải

<details>
<summary><b>Bài tập 1 — Gợi ý</b></summary>

Gọi `lookup_entry_value(entries, key)`: nếu trả về `Some(val)` và `!val.is_empty()` thì trả `val`, ngược lại trả `default_val`. Chú ý chỉ đặt `'a` lên `entries: &[ConfigEntry<'a>]`, `default_val: &'a str`, và kiểu trả về `&'a str` — giữ `key: &str` hoàn toàn độc lập!
</details>

<details>
<summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
fn resolve_setting<'a>(
    entries: &[ConfigEntry<'a>],
    key: &str,
    default_val: &'a str,
) -> &'a str {
    match lookup_entry_value(entries, key) {
        Some(val) if !val.is_empty() => val,
        _ => default_val,
    }
}

fn main() {
    let doc = String::from("app_name = EdgeProxy\nenv = production\n");
    let entries = ConfigScanner::collect_entries(&doc).unwrap();

    let selected_env = {
        let ephemeral_key = String::from("env");
        resolve_setting(&entries, &ephemeral_key, DEFAULT_FALLBACK_ENDPOINT)
    }; // `ephemeral_key` bị Drop ở đây, `selected_env` vẫn sống!
    assert_eq!(selected_env, "production");
    assert!(is_borrowed_from(&doc, selected_env));

    let fallback = resolve_setting(&entries, "missing_key", DEFAULT_FALLBACK_ENDPOINT);
    assert_eq!(fallback, "127.0.0.1");
    println!("Bài tập 1 đạt chuẩn: env='{selected_env}', fallback='{fallback}'");
}
```
</details>

<details>
<summary><b>Bài tập 2 — Gợi ý</b></summary>

Duyệt `for item in ConfigScanner::new(source)`: mở `let entry = item?;`. Bỏ qua `entry.value.is_empty()`. Dùng `match &mut best { None => best = Some(entry.value), Some(slot) => { replace_if_longer(slot, entry.value); } }`.
</details>

<details>
<summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
fn longest_entry_value<'a>(source: &'a str) -> Result<Option<&'a str>, ConfigError> {
    let mut best: Option<&'a str> = None;
    for item in ConfigScanner::new(source) {
        let entry = item?;
        if entry.value.is_empty() {
            continue;
        }
        match &mut best {
            None => best = Some(entry.value),
            Some(slot) => {
                replace_if_longer(slot, entry.value);
            }
        }
    }
    Ok(best)
}

fn main() {
    let doc = String::from(
        "# Telemetry sample\n\
         app_name = Core\n\
         endpoint = gateway-cluster-ap-southeast.internal\n\
         port = 8443\n",
    );
    let longest = longest_entry_value(&doc).unwrap().unwrap();
    assert_eq!(longest, "gateway-cluster-ap-southeast.internal");
    assert!(is_borrowed_from(&doc, longest));

    assert!(longest_entry_value("   \n# empty").unwrap().is_none());
    assert!(matches!(
        longest_entry_value("bad_line_without_equals"),
        Err(ConfigError::MissingEquals { line_no: 1 })
    ));
    println!("Bài tập 2 đạt chuẩn (0 heap copy): '{longest}'");
}
```
</details>

<details>
<summary><b>Bài tập 3 — Gợi ý</b></summary>

Trong `impl<'cfg, 'tag> AuditSnapshot<'cfg, 'tag>`, phương thức `longest_config_field(&self) -> &'cfg str` phải khai báo tường minh `'cfg` ở kiểu trả về để tách khỏi `&self` và `'tag`. Gọi lồng `pick_longer_message(pick_longer_message(self.config.app_name, self.config.env), self.config.endpoint)`.
</details>

<details>
<summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
struct AuditSnapshot<'cfg, 'tag> {
    config: SystemConfig<'cfg>,
    tag: &'tag str,
}

impl<'cfg, 'tag> AuditSnapshot<'cfg, 'tag> {
    fn parse_with_tag(raw: &'cfg str, tag: &'tag str) -> Result<Self, ConfigError> {
        let config = SystemConfig::parse(raw)?;
        Ok(Self { config, tag })
    }

    fn longest_config_field(&self) -> &'cfg str {
        let a_or_e = pick_longer_message(self.config.app_name, self.config.env);
        pick_longer_message(a_or_e, self.config.endpoint)
    }

    fn audit_line(&self) -> String {
        format!("[{}] {}", self.tag, self.config.format_summary())
    }
}

fn main() {
    let raw_doc = String::from(
        "app_name = RustGate\n\
         env = production\n\
         endpoint = edge-router.rustcloud.local\n\
         port = 443\n\
         monthly_fee = 99.50\n",
    );

    let (longest_field, summary_owned) = {
        let local_tag = String::from("AUDIT-2026");
        let snap = AuditSnapshot::parse_with_tag(&raw_doc, &local_tag).unwrap();
        let line = snap.audit_line();
        let field = snap.longest_config_field();
        (field, line)
    }; // Cả `local_tag` và `snap` đều bị Drop ở đây, nhưng `longest_field` vẫn sống!

    assert_eq!(longest_field, "edge-router.rustcloud.local");
    assert!(is_borrowed_from(&raw_doc, longest_field));
    assert!(summary_owned.contains("[AUDIT-2026]"));
    println!("Bài tập 3 đạt chuẩn: field='{longest_field}' | {summary_owned}");
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Steve Klabnik & Carol Nichols — *The Rust Programming Language* (Ch. 4 & Ch. 10.3: Ownership, Borrowing & Lifetimes).
2. Will Crichton & Shriram Krishnamurthi — *Rust Book Experiment (Brown University)* (<https://rust-book.cs.brown.edu/>): mô hình quyền đọc/ghi/sở hữu.
3. Nicholas Matsakis & Felix Klock — *RFC 2094: Non-Lexical Lifetimes (NLL)* (<https://rust-lang.github.io/rfcs/2094-nll.html>).
