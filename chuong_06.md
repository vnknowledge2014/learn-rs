# Chương 06: Trọng tâm Rust: Quy tắc Sở hữu & Cơ chế Di chuyển (The Core of Rust: Ownership Rules & Move Semantics)

## Giới thiệu & Mục tiêu học tập

Trong lịch sử kỹ nghệ phần mềm hệ thống, phần lớn sự cố an ninh nghiêm trọng đều bắt nguồn từ bài toán tưởng chừng đơn giản: **ai là người chịu trách nhiệm giải phóng một khối bộ nhớ trên Heap, và khối bộ nhớ đó hết hiệu lực vào đúng thời điểm nào?** Các báo cáo an toàn bộ nhớ từ *Microsoft Security Response Center (MSRC)* và dự án *Chromium* suốt nhiều năm qua chỉ ra rằng xấp xỉ `70%` lỗ hổng mức độ nghiêm trọng cao trong các hệ thống C và C++ xuất phát từ sai sót quản lý vòng đời bộ nhớ, nổi bật nhất là hai thảm họa kinh điển: **Giải phóng hai lần (*Double Free*, CWE-415)** và **Sử dụng sau khi giải phóng (*Use-After-Free*, CWE-416)**. Trong một bộ phân tích gói tin mạng hay thư viện giải mã mật mã viết bằng C, chỉ cần hai con trỏ cùng trỏ tới một vùng đệm Heap rồi cả hai nhánh dọn dẹp đều gọi `free()`, cấu trúc danh sách khối trống (*free-list*) của trình cấp phát bộ nhớ lập tức bị phá hỏng — mở đường cho kẻ tấn công ghi đè địa chỉ trả về và chiếm quyền điều khiển tiến trình.

Để thoát khỏi cơn ác mộng đó, các ngôn ngữ phổ biến như **Java, Go, Python hay JavaScript** lựa chọn giao toàn bộ quyền dọn dẹp cho **Bộ gom rác (*Garbage Collector — GC*)** chạy ngầm. Nhưng cái giá của sự tiện lợi ấy lại đánh thẳng vào hạ tầng độ trễ thấp: chương trình phải chịu những nhịp dừng **Stop-The-World** khó lường khi GC quét đồ thị đối tượng, đồng thời thường phải cấp dư từ 2 đến 5 lần dung lượng RAM thực tế để giữ chu kỳ gom rác không bóp nghẹt CPU. Ở chiều ngược lại, lập trình viên **C++** dùng kỹ thuật truyền tham trị lại thường xuyên vấp phải một cái bẫy hiệu năng thầm lặng khác: quên một ký tự `&` ở tham số hàm có thể biến thao tác truyền một `std::string` hay `std::vector` thành một phép **sao chép sâu toàn bộ Heap** tốn $O(n)$ thời gian mà không có bất kỳ cảnh báo biên dịch nào.

**Rust 2024** mở ra con đường thứ ba mang tính đột phá: kiểm soát vòng đời mọi tài nguyên ngay tại **thời điểm biên dịch** thông qua **Hệ thống Sở hữu (*Ownership System*)** và **Cơ chế Di chuyển (*Move Semantics*)**. Tiếp nối kiến thức về CPU/RAM từ [Chương 01](./chuong_01.md), tính bất biến mặc định ở [Chương 03](./chuong_03.md), cùng giải phẫu `Stack Frame` và bố cục `ptr | len | capacity` của `String` tại [Chương 05](./chuong_05.md), chương này sẽ đưa bạn đi thẳng vào trái tim của trình biên dịch `rustc`. Toàn bộ bài toán Double Free, Use-After-Free lẫn chi phí sao chép ẩn đều bị triệt tiêu với **0 byte chi phí Garbage Collector** lúc chạy thực tế — đặt nền móng trực tiếp cho [Vay mượn & Tham chiếu](./chuong_07.md), [Vòng đời Lifetimes](./chuong_08.md), [Con trỏ thông minh](./chuong_27.md), và kỹ thuật phòng thủ bộ nhớ ở [Chương 38](./chuong_38.md) (tra cứu thêm thuật ngữ nhất quán tại [Bảng thuật ngữ](./GLOSSARY.md)).

Mục tiêu học tập của chương này:
- Nắm vững 3 quy tắc vàng của Quyền sở hữu và hệ kiểu Ái lực.
- Theo dõi chuyển dịch quyền truy cập qua sơ đồ Aquascope khi gán và gọi hàm.
- Giải phẫu cơ chế Di chuyển, Di chuyển từng phần và bản sao sâu tường minh.
- Phân biệt rạch ròi tính chất sao chép bit với hàm hủy và cấp phát Stack.
- Kiểm soát thứ tự giải phóng tất định khi thoát khối, gán đè hoặc trả lỗi sớm.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Trước khi mổ xẻ thanh ghi và cây kiểm tra mượn của `rustc`, hãy hình dung bốn cơ chế cốt lõi của Quyền sở hữu Rust thông qua bốn tình huống quen thuộc ngoài đời thực:

```text
┌────────────────────────────────────────────────────────────────────────────────────────┐
│               MÔ HÌNH ĐỜI THỰC CỦA SỞ HỮU, DI CHUYỂN, SAO CHÉP VÀ DROP                 │
├────────────────────────────────────────────────────────────────────────────────────────┤
│   SỔ ĐỎ CHÍNH CHỦ (Own)    │  SANG TÊN XE MÁY (Move)    │  TỜ RƠI IN SẴN (Copy)        │
│                            │                            │                              │
│ - 1 tài sản chỉ có ĐÚNG    │ - Trao chìa khóa + giấy tờ │ - Tờ giấy nhỏ in sẵn số `42` │
│   1 chủ sở hữu hợp pháp    │   sang cho người khác      │ - Photocopy trao bản giống   │
│ - Không có 2 sổ đỏ độc     │ - Chủ mới toàn quyền dùng  │   hệt cho bạn đồng hành      │
│   lập cho cùng 1 mảnh đất  │ - Chủ cũ mất quyền mở khóa │ - Cả hai bản dùng độc lập    │
├────────────────────────────────────────────────────────────────────────────────────────┤
│   TRẢ PHÒNG KHÁCH SẠN ĐÚNG GIỜ CHECK-OUT (Drop RAII — LIFO)                            │
│ - Bước qua cửa thoát khỏi phạm vi `{ ... }`: nhân viên dọn phòng tự động thu hồi phòng │
│ - Thu hồi phòng thuê sau trước, phòng thuê trước sau — không cần khách tự tay lau dọn  │
└────────────────────────────────────────────────────────────────────────────────────────┘
```

- **Sổ đỏ nhà đất chính chủ (Quyền sở hữu duy nhất)**: Một mảnh đất trên thực địa (tương ứng một vùng bộ nhớ trên Heap) luôn chỉ được đứng tên bởi một chủ sở hữu hợp pháp tại bất kỳ thời điểm nào. Nếu hai người xa lạ cùng cầm hai cuốn sổ đỏ độc lập cho cùng một căn nhà rồi cùng mang đi bán hoặc phá dỡ, hệ thống pháp lý sẽ sụp đổ ngay lập tức — giống hệt thảm họa Double Free trong quản lý bộ nhớ.
- **Sang tên đổi chủ phương tiện (`Move Semantics`)**: Khi bạn gán `let new_owner = old_bike;`, thay vì đúc một chiếc xe máy mới toanh (việc này tương đương cấp phát một vùng Heap mới và sao chép toàn bộ dữ liệu), bạn chỉ việc trao bộ chìa khóa và giấy đăng ký sang tay người nhận. Kể từ khoảnh khắc đó, người nhận trở thành chủ sở hữu duy nhất; chiếc xe vật lý không hề dịch chuyển khỏi bãi đỗ, còn biến `old_bike` lập tức mất hiệu lực để bạn không bao giờ vô tình dùng nhầm tài sản đã chuyển nhượng.
- **Tờ rơi quảng cáo (`Copy Trait`)**: Ngược lại, nếu thứ bạn muốn chia sẻ chỉ là một con số `i32` hay một cờ `bool` nằm gọn trên tờ giấy nhỏ ở Stack, việc làm thủ tục sang tên là hoàn toàn thừa thãi. Sao chép vài byte ngắn ngủi trên Stack vừa nhanh ngang với một phép gán thanh ghi, vừa không nắm giữ tài nguyên ngoài cần thu hồi. Vì vậy cả bản gốc lẫn bản sao đều có thể tồn tại song song mà không làm phiền nhau.
- **Khách trả phòng khách sạn (`Drop` tất định)**: Khi bạn mở một khối lệnh `{ ... }` và thuê một bộ đệm chuỗi hay một kết nối cơ sở dữ liệu, tài nguyên đó sống trọn trong suốt thời gian bạn còn ở trong phạm vi khối. Ngay giây phút luồng thực thi bước qua dấu ngoặc nhọn đóng `}`, cơ chế dọn dẹp `Drop` tự động bước vào giải phóng đúng một lần duy nhất — không chờ bộ gom rác quét định kỳ, cũng không lo lập trình viên quên gọi hàm giải phóng khi thoát sớm vì lỗi.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Ba Quy tắc Vàng & Hệ kiểu Ái lực (*Affine Type System*)

Toàn bộ cơ chế bảo đảm an toàn bộ nhớ không cần Bộ gom rác của Rust đứng vững trên đúng **ba quy tắc bất biến**:

1. **Mỗi giá trị trong Rust đều có một biến đóng vai trò Chủ sở hữu (*Owner*)**. Một giá trị đang tồn tại trên Stack hay Heap không bao giờ trôi nổi vô chủ nếu không được gắn vào một định danh, một trường dữ liệu hoặc một phần tử tập hợp nào đó (trường hợp duy nhất một giá trị tạm thời không gắn tên biến sẽ bị hủy ngay cuối câu lệnh chứa nó).
2. **Tại một thời điểm bất kỳ, chỉ có duy nhất một Chủ sở hữu hợp pháp**. Không thể tồn tại hai biến độc lập cùng giữ quyền sở hữu đối với một vùng tài nguyên Heap. Mọi hành động chuyển giao giá trị không cài đặt `Copy` đều chuyển quyền sở hữu sang đích và vô hiệu hóa nguồn.
3. **Khi Chủ sở hữu đi ra khỏi phạm vi hoạt động (*Scope*), giá trị sẽ tự động bị tiêu hủy (`Drop`)**. Phạm vi cơ bản nhất là một khối lệnh bọc bởi cặp ngoặc nhọn `{ ... }`. Ngay trước khi khung Ngăn xếp kết thúc hoặc khi nhánh điều kiện thoát sớm, `rustc` chèn chính xác lời gọi hủy cho từng chủ sở hữu còn sống.

Dưới góc nhìn lý thuyết ngôn ngữ lập trình, hệ thống kiểu của Rust được xây dựng theo mô hình **Hệ kiểu Ái lực (*Affine Type System*)** — một biến thể thực dụng của *Substructural Type Systems*. Để hiểu tại sao lựa chọn này lại xuất sắc, hãy so sánh ba họ hệ kiểu:

- **Hệ kiểu Tự do (*Unrestricted*)** như C, Python hoặc Go cho phép sử dụng một giá trị `0` lần, `1` lần hoặc `n` lần tùy ý. Điều này khiến trình biên dịch không thể biết liệu biến nào còn giữ bí mật quyền giải phóng tài nguyên duy nhất.
- **Hệ kiểu Tuyến tính thuần (*Linear Type System*)** đòi hỏi mọi biến phải được tiêu thụ **chính xác 1 lần**. Nếu Rust áp dụng kiểu tuyến tính thuần túy, bạn sẽ không thể khai báo một chuỗi rồi thoát sớm ở giữa hàm bằng toán tử `?` hay `return Err(...)` mà không tự tay viết lời gọi hủy chuỗi đó trên mọi nhánh lỗi — gây cực kỳ nặng nề trong mã nguồn sản xuất.
- **Hệ kiểu Ái lực (*Affine Type System*)** yêu cầu mọi tài nguyên sở hữu chỉ được sử dụng **tối đa 1 lần** (*at most once*). Bạn được phép dùng giá trị đó 0 lần (tự động bị `Drop` khi ra khỏi scope) hoặc chuyển giao nó đúng 1 lần (sau đó biến nguồn lập tức hết hiệu lực), nhưng tuyệt đối không được nhân đôi quyền sở hữu ngầm định. Nhờ phép thỏa hiệp thông minh này, Rust vừa giữ được sự gọn gàng khi xử lý lỗi sớm, vừa chứng minh toán học rằng không tài nguyên nào bị giải phóng hai lần.

### 2. Mô hình Quyền Truy cập Aquascope (`R`, `W`, `O`) & Giải phẫu Bộ nhớ

Để đọc mã Rust như một trình biên dịch thực thụ, phương pháp trực quan nhất — được phổ biến bởi nhóm nghiên cứu Đại học Brown trong công cụ **Aquascope** — là hình dung mỗi biến (hoặc từng đường dẫn trường dữ liệu) sở hữu một bộ ba huy hiệu quyền năng tại từng dòng lệnh:

- **`R` (Read)**: Quyền đọc dữ liệu từ biến đó (in ra màn hình, sao chép nếu là `Copy`, tính độ dài).
- **`W` (Write)**: Quyền ghi đè giá trị mới hoặc chỉnh sửa nội dung tại chỗ (yêu cầu biến khai báo với từ khóa `mut` và không bị mượn khóa).
- **`O` (Own)**: Quyền sở hữu tối cao — cho phép bạn **di chuyển (*Move*)** giá trị đi nơi khác hoặc **tiêu hủy (*Drop*)** nó.

Hãy theo dõi từng dòng lệnh của một phép gán chuỗi `String` trên máy tính `64-bit` (`usize = 8` byte) qua sơ đồ Aquascope và bản đồ Stack/Heap dưới đây:

```text
MÃ NGUỒN RUST                                  QUYỀN AQUASCOPE        BỘ NHỚ STACK & HEAP (64-BIT)
──────────────────────────────────────────────────────────────────────────────────────────────────────────
1. let s1 = String::from("Rust");              s1: [R - O]            STACK: s1 = { ptr: 0x6000_01a0,
                                                                                    len: 4, cap: 4 } (24B)
                                                                      HEAP : 0x6000_01a0 -> ['R','u','s','t']

2. let mut s2 = s1;  // MOVE!                  s1: [- - -] (DEAD!)    STACK: s1 = [bị vô hiệu hóa tĩnh]
                                               s2: [R W O]                   s2 = { ptr: 0x6000_01a0,
                                                                                    len: 4, cap: 4 } (24B)
                                                                      HEAP : 0x6000_01a0 -> ['R','u','s','t']
                                                                             ▲ ĐỊA CHỈ HEAP KHÔNG ĐỔI!

3. s2.push_str(" 2024");                       s1: [- - -]            HEAP : 0x6000_01a0 (hoặc cấp mới nếu
                                               s2: [R W O]                   thiếu cap) -> "Rust 2024"

4. // println!("{s1}");                        LỖI E0382!             `s1` thiếu quyền [R] vì đã Move sang `s2`

5. } // Kết thúc khối                          s2: [DROPPED]          CHỈ `s2` gọi giải phóng Heap!
                                                                      `s1` KHÔNG BAO GIỜ gọi Drop -> 0 Double Free!
```

Quan sát thật kỹ dòng số `2` trên sơ đồ phần cứng, vì đây là nơi giải tỏa hai hiểu lầm lớn nhất của người mới học:

Thứ nhất, **cơ chế Move trong Rust làm gì trên CPU?** Khi viết `let mut s2 = s1;`, CPU hoàn toàn **không chạm tới vùng nhớ Heap `0x6000_01a0`**. Thao tác vật lý duy nhất (nếu trình tối ưu LLVM chưa gộp hẳn `s1` và `s2` vào cùng một ô Stack) là chép `24` byte từ thẻ `s1` trên Stack sang thẻ `s2` trên Stack bằng một vài lệnh `mov` / `memcpy` cực nhanh với độ phức tạp $O(1)$, bất kể chuỗi trên Heap dài `4` byte hay `400` megabyte! Điều tạo nên phép màu an toàn không nằm ở phần cứng tại thời điểm chạy, mà nằm ở **bảng trạng thái của trình biên dịch**: ngay tại dòng `2`, huy hiệu quyền của `s1` tụt từ `[R - O]` xuống `[- - -]`. Từ đó trở đi, bất kỳ nỗ lực đọc (`R`), sửa (`W`), hay chuyển giao (`O`) từ `s1` đều bị chặn đứng bằng mã lỗi **`E0382`**.

Thứ hai, **tại sao một biến bất biến `s1` lại có thể di chuyển sang một biến khả biến `mut s2`?** Rất nhiều kỹ sư nhầm lẫn rằng biến `s1` không có `mut` thì chuỗi bên trong "bị đóng băng vĩnh viễn". Hoàn toàn không phải! Trong Rust, **tính bất biến hay khả biến (`mut`) là thuộc tính của định danh giữ quyền (*binding*), không phải thuộc tính cố hữu của giá trị**. Khi `s1` nắm giữ quyền `[R - O]`, nó vẫn có quyền **`O` (Own)** — tức quyền sang tên toàn phần tài sản đó cho chủ nhân mới. Một khi `s2` tiếp quản toàn bộ quyền sở hữu và không còn ai khác dùng `s1`, `s2` hoàn toàn có thể mở khóa quyền **`W`** (`[R W O]`) để chỉnh sửa dữ liệu mà không gây xung đột với bất kỳ bên nào.

<details>
<summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Quan sát đoạn mã sau và dự đoán xem chương trình có biên dịch được không, đồng thời xác định bộ quyền `[R W O]` của `raw` và `editable` tại từng dòng:

```rust
fn main() {
    let raw = String::from("log");
    let mut editable = raw;
    editable.push_str(":ok");
    println!("{editable}");
}
```

- **Phân tích**: Chương trình **biên dịch và chạy hoàn toàn hợp lệ**!
  1. Tại dòng `let raw = String::from("log");`, `raw` nhận quyền `[R - O]` (có `R` và `O`, không có `W` vì thiếu `mut`).
  2. Tại dòng `let mut editable = raw;`, Rust kiểm tra `raw` có quyền **`O` (Own)** hay không — vì có `O`, phép Move thành công. Ngay sau dòng này, `raw` rơi về `[- - -]`, còn `editable` nhận đủ `[R W O]` vì tự khai báo `mut`.
  3. Lệnh `editable.push_str(":ok");` cần quyền `W` trên `editable` và thỏa mãn tuyệt đối. Tính bất biến gắn với *biến*, không đóng băng vĩnh viễn *giá trị* khi đã chuyển giao toàn bộ quyền sở hữu.
</details>

### 3. Đối chiếu Move trong Rust vs `std::move` trong C++ & Cờ Giải phóng (*Drop Flags*)

Những lập trình viên chuyển từ C++ sang Rust thường thắc mắc: *"C++11 cũng có Move Semantics với `std::move`, vậy cơ chế Move của Rust khác gì về bản chất?"* Câu trả lời nằm ở sự đối lập giữa **Move phá hủy tĩnh (*Static Destructive Move*)** của Rust và **Move giữ xác sống (*Non-Destructive Move*)** của C++:

1. **Trong C++**: Lời gọi `std::move(s1)` thực chất không hề di chuyển byte nào cả — nó chỉ là một phép ép kiểu tĩnh biến `s1` thành tham chiếu giá trị phải (`std::string&&`) để kích hoạt *Move Constructor* của biến đích `s2`. Điều đáng nói là sau dòng `std::string s2 = std::move(s1);`, trình biên dịch C++ **vẫn coi `s1` là một biến đang sống hợp lệ**, đặt trong trạng thái gọi là *"valid but unspecified state"* (trạng thái hợp lệ nhưng không xác định nội dung). Hậu quả kép xảy ra ngay lập tức:
   - Thứ nhất, lập trình viên vẫn có thể lỡ tay đọc `s1` sau khi đã `std::move(s1)` và nhận về chuỗi rỗng hoặc dữ liệu rác mà trình biên dịch không hề báo lỗi.
   - Thứ hai, khi kết thúc hàm, C++ **vẫn bắt buộc phải gọi hàm hủy `~string()` lên cả `s2` lẫn `s1`**! Để tránh Double Free, lớp `std::string` của C++ phải gán con trỏ bên trong `s1` về `nullptr` lúc move và luôn phải chèn lệnh kiểm tra nhánh rẽ `if (ptr != nullptr)` bên trong hàm hủy.
2. **Trong Rust**: Cơ chế Move là **phá hủy vĩnh viễn ở cấp độ tĩnh (*Destructive Move*)**. Khi `s1` đã chuyển sang `s2`, `rustc` ghi nhận biến `s1` đã hết vòng đời sở hữu. Do đó, trình biên dịch **không cần biến `s1` thành giá trị rỗng `null`, không chạy `Drop` lên `s1` khi thoát khối, và cũng không cần bất kỳ lệnh kiểm tra `if (ptr != nullptr)` nào lúc giải phóng `s2`**! Mọi chi phí kiểm soát dọn dẹp thừa trên đường dẫn thẳng đều biến mất hoàn toàn khỏi mã máy.

Vậy điều gì xảy ra khi hành động Move **nằm trong một nhánh điều kiện `if` mà trình biên dịch không thể đoán trước kết quả lúc biên dịch**? Hãy xét tình huống tinh tế sau:

```text
  let msg = String::from("cảnh báo");       // [1] Stack có cờ `drop_flag = 1` (nếu cần động)
  if runtime_condition {                    // [2] Chỉ biết true/false khi chương trình chạy!
      consume_string(msg);                  //     Nhánh true: Move `msg` -> đặt `drop_flag = 0`
  }                                         //     Nhánh false: `msg` chưa Move -> `drop_flag` vẫn = 1
  // Kết thúc khối `{ ... }`                // [3] Thoát khối: kiểm tra `drop_flag`!
                                            //     Nếu == 1 -> gọi `Drop` cho `msg`
                                            //     Nếu == 0 -> bỏ qua (hàm `consume_string` đã Drop rồi!)
```

Đây chính là cơ chế **Cờ Giải phóng (*Drop Flags*)** nổi tiếng của `rustc`:
- Ở hơn `95%` mã nguồn thông thường (khi biến chắc chắn còn sống hoặc chắc chắn đã Move trên mọi đường đi), phân tích tĩnh của Rust biết chính xác trạng thái biến và **không tạo bất kỳ Drop Flag nào** (`0` byte, `0` câu lệnh CPU phụ thêm).
- Chỉ khi một biến bị **di chuyển có điều kiện (*conditional move*)** phụ thuộc vào nhánh rẽ lúc chạy, trình biên dịch mới tự động cấp phát một biến `bool` nhỏ (`1` byte) ẩn ngay trên **Stack Frame** (kể từ Rust 1.12 trở đi, cờ này nằm trên Stack chứ không còn nhét vào struct như thời Rust 0.x — giúp kích thước kiểu `String` luôn giữ nguyên `24` byte thuần khiết!). Nhờ chiếc cờ Stack siêu nhẹ này, ngay cả trong các luồng rẽ nhánh phức tạp nhất, mỗi vùng Heap vẫn được bảo đảm giải phóng **chính xác 1 lần duy nhất**.

### 4. Tam giác Bất khả thi: `Copy` vs `Clone` vs `Drop` & Bóc trần 4 Hiểu lầm Kinh điển

Một câu hỏi thường xuyên khiến người mới lúng túng là: *Tại sao `let y = x;` với `x: i32` thì `x` vẫn sống, nhưng với `x: String` hoặc một `struct` bình thường thì `x` lại biến mất?* Bí mật nằm ở hai giao ước hành vi (*trait*) quan trọng nhất của thư viện chuẩn `core::marker::Copy` và `core::clone::Clone`:

1. **`Copy` là một Marker Trait (Giao ước đánh dấu)**: `Copy` không chứa bất kỳ phương thức nào bên trong (`pub trait Copy: Clone {}`). Khi một kiểu triển khai `Copy`, nó cam kết với trình biên dịch rằng: *"Mọi bản sao của kiểu này đều có thể tạo ra an toàn tuyệt đối chỉ bằng cách chép nguyên xi từng bit liền kề trên bộ nhớ (`memcpy`), không cần chạy thêm logic cấp phát nào và cũng không cần hủy bỏ biến gốc!"* Bởi vì mọi kiểu `Copy` đương nhiên có thể sao chép dễ dàng, ngôn ngữ bắt buộc `Copy` phải kế thừa từ `Clone` — nghĩa là mọi kiểu `Copy` đều tự động hỗ trợ gọi `.clone()`, nhưng chiều ngược lại thì không.
2. **`Clone` là một Hành vi Tường minh (*Explicit Trait*)**: `Clone` định nghĩa phương thức `fn clone(&self) -> Self`. Khác với `Copy` âm thầm chạy sau dấu `=`, `.clone()` buộc lập trình viên phải tự tay gõ rõ ý định nhân bản. Bên trong `.clone()`, mã nguồn có thể thực hiện các thao tác tốn kém tùy ý như xin cấp phát vùng nhớ Heap mới và sao chép từng byte của `String`/`Vec<T>`, hoặc tăng bộ đếm tham chiếu nguyên tử của `Arc<T>`.
3. **Quy tắc Loại trừ Tuyệt đối `Copy` vs `Drop` (`E0184`)**: Trong Rust, **một kiểu dữ liệu KHÔNG BAO GIỜ được phép triển khai đồng thời cả `Copy` lẫn `Drop`**! Nếu bạn cố tình viết `#[derive(Clone, Copy)]` lên một `struct` có cài `impl Drop`, trình biên dịch lập tức dừng lại với lỗi **`E0184`**. Lý do toán học rất rõ ràng: một kiểu chỉ cần cài `Drop` khi nó đang giữ một tài nguyên độc quyền cần được giải phóng đúng một lần (như con trỏ Heap, file descriptor từ OS, hoặc socket mạng). Nếu ta đồng thời cho phép sao chép nguyên văn các bit của nó qua `Copy`, hai biến độc lập sẽ cùng giữ chung con trỏ/tài nguyên đó và cùng chạy `Drop` khi thoát phạm vi — tái sinh đúng lỗ hổng Double Free mà Rust sinh ra để tiêu diệt!

Từ nền tảng trên, chúng ta có thể bóc trần **4 hiểu lầm phổ biến nhất** mà ngay cả lập trình viên lâu năm đôi khi vẫn mắc phải:

- **Hiểu lầm 1: "`Copy` nghĩa là dữ liệu nằm trên Stack, còn `!Copy` nghĩa là nằm trên Heap"**.
  *Sự thật*: `Copy` quy định **ngữ nghĩa sao chép khi gán**, hoàn toàn không nói về **vị trí vật lý của dữ liệu**. Một số nguyên `i32` nằm bên trong một `Vec<i32>` thực chất đang cư trú trên **Heap**, nhưng khi bạn lấy nó ra theo giá trị, `i32` vẫn là kiểu `Copy`! Ngược lại, một mảng tĩnh `[u8; 8192]` nặng `8 KB` nằm hoàn toàn trên **Stack**, nó vẫn cài `Copy`, nhưng mỗi lần truyền nó theo giá trị qua hàm là CPU phải chép đủ `8 KB` — chậm hơn rất nhiều so với thao tác Move một `String` chỉ chép `24` byte!
- **Hiểu lầm 2: "Một `struct` chỉ chứa toàn số nguyên trên Stack thì tự động là `Copy`"**.
  *Sự thật*: Hoàn toàn sai! Nếu bạn khai báo `struct Point { x: i32, y: i32 }` mà quên gắn `#[derive(Clone, Copy)]`, `Point` sẽ mặc định dùng cơ chế **Move**! Tại sao Rust lại bảo thủ như vậy? Vì `Copy` là một **cam kết API công khai (*SemVer contract*)**. Nếu bạn viết một thư viện public và gắn `Copy` cho `UserConfig`, về sau bạn chỉ cần bổ sung một trường `description: String` vào `UserConfig` là lập tức không gắn `Copy` được nữa — làm vỡ mã nguồn của hàng nghìn dự án đang dựa vào ngữ nghĩa `Copy` của thư viện bạn. Vì thế Rust bắt tác giả phải chủ động đồng ý gắn `#[derive(Clone, Copy)]`.
- **Hiểu lầm 3: "Mọi tham chiếu đều nhẹ như nhau nên cả `&T` lẫn `&mut T` đều là `Copy`"**.
  *Sự thật*: Tham chiếu chia sẻ chỉ đọc `&T` là **`Copy`** (bạn có thể nhân bản 100 bản sao con trỏ đọc `&String` cùng lúc một cách an toàn). Nhưng tham chiếu khả biến độc quyền `&mut T` thì **KHÔNG phải `Copy`** — nó bị **Move** khi gán hoặc truyền vào hàm! Nếu `&mut T` cho phép `Copy`, hai biến sẽ đồng thời giữ hai con trỏ cùng có quyền ghi vào một vùng nhớ, phá hủy hoàn toàn quy tắc an toàn bộ nhớ mà chúng ta sẽ khảo sát kỹ ở [Chương 07](./chuong_07.md).
- **Hiểu lầm 4: "`Box<T>` là con trỏ có kích thước 8 byte nên có thể `Copy`"**.
  *Sự thật*: `Box<i32>` chỉ chiếm đúng `8` byte trên Stack, nhưng nó **sở hữu độc quyền** một ô nhớ `i32` trên Heap và cài `Drop` để gọi hàm giải phóng Heap đó, nên `Box<T>` **luôn luôn là Move**, bất kể `T` bên trong có `Copy` hay không!

Danh sách chuẩn xác các kiểu nguyên thủy tự động cài `Copy` trong Rust: toàn bộ số nguyên (`i8`..`i128`, `u8`..`u128`, `isize`, `usize`), số thực (`f32`, `f64`), kiểu luận lý (`bool`), ký tự Unicode (`char`), đơn vị `()`, tham chiếu chia sẻ `&T`, con trỏ hàm `fn(...) -> ...`, và các `tuple` hoặc mảng cố định `[T; N]` chỉ khi **mọi phần tử bên trong** đều là `Copy`.

<details>
<summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Xem xét bốn kiểu dữ liệu sau đây. Kiểu nào triển khai `Copy`, kiểu nào sẽ kích hoạt cơ chế `Move` khi gán `let b = a;`?

1. `struct Metric { count: u64, flag: bool }` (không có `#[derive(...)]`).
2. `([u8; 4096], bool)`.
3. `&mut String`.
4. `Option<i32>`.

- **Phân tích**:
  1. `Metric` -> **Move**! Dù mọi trường đều là kiểu Stack nhỏ gọn, tác giả chưa chủ động khai báo `#[derive(Clone, Copy)]`, nên mặc định Rust coi là kiểu không `Copy` để tránh phá vỡ SemVer về sau.
  2. `([u8; 4096], bool)` -> **`Copy`**! Mảng `[T; N]` với `u8: Copy` là `Copy`, `bool` là `Copy`, nên tuple chứa cả hai cũng là `Copy`. Lưu ý: mỗi lần gán sẽ sao chép hơn `4 KB` trên Stack — không hề miễn phí!
  3. `&mut String` -> **Move**! Tham chiếu khả biến `&mut T` đại diện cho quyền sửa chữa độc quyền; nếu nó `Copy` thì sẽ tồn tại 2 đường dẫn cùng ghi được vào 1 chuỗi.
  4. `Option<i32>` -> **`Copy`**! Kiểu chuẩn `Option<T>` triển khai `Copy` có điều kiện (`where T: Copy`); vì `i32: Copy` nên `Option<i32>` là `Copy`, trong khi `Option<String>` sẽ là **Move**.
</details>

### 5. Di chuyển Từng phần (*Partial Move*), Chuyển giao Qua Hàm & Mẫu Đường ống

Ở các phần trước, ta xét di chuyển nguyên một biến độc lập. Vậy khi một biến là một `struct` hoặc `tuple` chứa **nhiều trường pha trộn** — ví dụ `SessionTicket { session_id: u64, tier: u8, bearer_token: String }` trong `code/ch06/src/main.rs` — thì trình biên dịch quản lý quyền ở mức biến hay mức trường? Câu trả lời của Rust vô cùng tinh vi: **trình biên dịch theo dõi quyền `[R W O]` cho từng đường dẫn (*Place / Path*) riêng biệt!**

Hãy quan sát điều xảy ra khi ta rút riêng trường `bearer_token` ra khỏi `ticket`:

```text
TRẠNG THÁI ĐƯỜNG DẪN TRONG `SessionTicket`:
1. Khởi tạo `let ticket = SessionTicket { session_id: 9001, tier: 3, bearer_token: String::from("tok") };`
   ├── ticket              : [R - O]
   ├── ticket.session_id   : [R - O]  (u64  -> Copy)
   ├── ticket.tier         : [R - O]  (u8   -> Copy)
   └── ticket.bearer_token : [R - O]  (String -> OwnedHeap)

2. Thực hiện Di chuyển từng phần: `let token = ticket.bearer_token;`
   ├── ticket              : [- - -]  <-- MẤT QUYỀN TOÀN BỘ STRUCT! Không thể truyền hay Drop cả `ticket`!
   ├── ticket.session_id   : [R - O]  <-- VẪN SỐNG & ĐỌC ĐƯỢC BÌNH THƯỜNG!
   ├── ticket.tier         : [R - O]  <-- VẪN SỐNG & ĐỌC ĐƯỢC BÌNH THƯỜNG!
   └── ticket.bearer_token : [- - -]  <-- Đã Move sang `token`!
```

Cơ chế **Di chuyển từng phần (*Partial Move*)** tuân theo hai quy luật sắt đá:
- Bạn **được phép** tách riêng một trường sở hữu Heap ra khỏi một `struct` hoặc `tuple` (miễn là struct đó **không** tự định nghĩa `impl Drop` riêng — bởi nếu có `Drop` tùy chỉnh, hàm `Drop::drop(&mut self)` ở cuối khối sẽ cần toàn bộ các trường còn nguyên vẹn để dọn dẹp, nên Rust sẽ báo lỗi `E0509: cannot move out of type ..., which implements the Drop trait`).
- Ngay sau khi một trường con bị Move, **biến cha `ticket` bị đánh dấu "thiếu mảnh" (mất quyền sử dụng tổng thể)**: bạn không thể truyền nguyên `ticket` vào hàm `consume_ticket(ticket)` hoặc in cả struct bằng `println!("{ticket:?}")` nữa. Tuy nhiên, mọi trường còn lại chưa bị Move — đặc biệt là các trường `Copy` như `ticket.session_id` và `ticket.tier` — vẫn giữ nguyên quyền đọc bình thường! Cuối hàm, Rust không gọi `Drop` lên `ticket.bearer_token` nữa vì quyền sở hữu chuỗi đó đã nằm gọn trong tay biến `token`.

Bên cạnh Partial Move, khi truyền dữ liệu qua biên giới **Hàm (`fn`)**, ngữ nghĩa gán và ngữ nghĩa truyền tham số là **giống hệt nhau**:
- Truyền một kiểu `Copy` (`print_int(base_score)`) sẽ tự động chép giá trị vào khung Stack của hàm được gọi, giữ nguyên biến gốc của người gọi.
- Truyền một kiểu `OwnedHeap` (`consume_string(greeting)`) sẽ **chuyển vĩnh viễn quyền sở hữu** vào tham số hàm. Nếu hàm đó không trả lại giá trị, hàm sẽ tự động gọi `Drop` lên tham số đó khi kết thúc thân hàm — biến `greeting` ở nơi gọi bị vô hiệu hóa hoàn toàn.
- Nếu muốn hàm sửa đổi hoặc đo đạc một chuỗi rồi **trả lại quyền sở hữu** cho người gọi, trong thế giới thuần Ownership (chưa học phép mượn `&T` ở [Chương 07](./chuong_07.md)), ta buộc phải đóng gói dữ liệu vào giá trị trả về, chẳng hạn hàm `calculate_length(s: String) -> (String, usize)` hoặc `append_suffix(mut text: String) -> String`.

Rõ ràng, viết `(s, len)` rồi phải giải nén lại `let (s, len) = calculate_length(s);` cho mọi thao tác đọc đơn giản là vô cùng cồng kềnh — chính sự bất tiện có chủ đích này là động lực ra đời của cơ chế **Vay mượn (`&T` / `&mut T`)** ở chương kế tiếp. Tuy vậy, đừng vội nghĩ mẫu **"truyền giá trị vào rồi trả giá trị mới ra"** chỉ là công cụ giáo dục tạm thời! Trong kiến trúc Rust hiện đại, mô hình di chuyển quyền sở hữu toàn phần chính là nền tảng cho hai mẫu thiết kế cực mạnh:
1. **Đường ống xử lý Zero-Copy (*Ownership Transfer Pipeline*)**: Như cấu trúc `PayloadBuffer` $\to$ `attach_routing_tag` $\to$ `seal_pipeline` $\to$ `SealedEnvelope` trong `code/ch06/src/main.rs`, mỗi chặng nhận quyền sở hữu toàn phần bộ đệm `Vec<u8>`, chỉnh sửa siêu dữ liệu hoặc niêm phong mà **không bao giờ sao chép lại dữ liệu trên Heap**, đồng thời bảo đảm chặng trước không thể vô tình ghi đè vào bộ đệm đã chuyển sang chặng sau.
2. **Mẫu Trạng thái Kiểu (*Typestate Pattern*)**: Khi chuyển đổi một thực thể từ trạng thái `DraftOrder` sang `ValidatedOrder` rồi `PaidOrder` (bạn sẽ đào sâu ở [Chương 20](./chuong_20.md)), việc hàm chuyển đổi nhận `self` theo giá trị (Move) bảo đảm rằng sau khi đơn hàng đã thanh toán thành công, đối tượng `DraftOrder` cũ biến mất khỏi hệ thống kiểu — khiến việc "sửa lại giá tiền sau khi đã thanh toán" trở thành trạng thái **không thể biểu diễn được lúc biên dịch**.

### 6. Thứ tự `Drop` RAII Tất định, Gán đè (*Reassignment Drop*), `std::mem::drop` & *Stack Unwinding*

Khác hoàn toàn với Garbage Collector giải phóng đối tượng vào một thời điểm ngẫu nhiên nào đó trong tương lai, cơ chế **RAII (*Resource Acquisition Is Initialization*)** kết hợp trait **`Drop`** của Rust thực thi việc dọn dẹp theo một lịch trình **tất định 100%** mà bạn có thể kiểm chứng tới từng dòng lệnh. Tuy nhiên, có **năm quy tắc chi tiết về thời điểm chạy `Drop`** mà rất nhiều lập trình viên dễ nhầm lẫn nếu không từng tự kiểm nghiệm:

```text
MÃ NGUỒN MINH HỌA TIMELINE `Drop`                   THỜI ĐIỂM `Drop` THỰC TẾ ĐƯỢC RUSTC CHÈN VÀO
─────────────────────────────────────────────────────────────────────────────────────────────────────
{
    let mut active = TrackedResource("old_conn");  ──┐
    let early      = TrackedResource("early_buf");   │  Sống: [old_conn, early_buf, survivor]
    let survivor   = TrackedResource("survivor");    │
                                                     │
    active = TrackedResource("new_conn");          ──┼─► [1] GÁN ĐÈ: `old_conn` Drop NGAY TẠI ĐÂY!
                                                     │       (Trước khi `new_conn` thay thế vào `active`)
    {                                                │
        let _nested = TrackedResource("nested_tmp"); │
    }                                              ──┼─► [2] THOÁT KHỐI CON: `nested_tmp` Drop NGAY TẠI `}`!
                                                     │
    std::mem::drop(early);                         ──┼─► [3] GỌI `drop()`: `early_buf` Drop NGAY TẠI ĐÂY!
                                                     │
}                                                  ──┴─► [4] THOÁT KHỐI CHÍNH (LIFO — Ngược khai báo!):
                                                             `survivor` Drop TRƯỚC, rồi mới tới `new_conn`!
```

Hãy ghi nhớ chính xác **5 quy luật thực thi của `Drop`**:

1. **Biến cục bộ trên Stack giải phóng theo thứ tự ngược chiều khai báo (LIFO)**: Nếu bạn khai báo `r1`, rồi `r2`, rồi `r3` trong cùng một khối, thì khi khối kết thúc tại `}`, `rustc` luôn gọi `Drop` theo thứ tự **`r3` $\to$ `r2` $\to$ `r1`**. Tại sao phải ngược chiều? Vì trong lập trình thực tế, biến khai báo sau (`r2`) thường mượn hoặc phụ thuộc vào biến khai báo trước (`r1`) — ví dụ một `BufReader` mượn tệp `File` mở trước đó. Dọn `r2` trước bảo đảm mọi tham chiếu phụ thuộc đều biến mất an toàn trước khi tài nguyên nền `r1` đóng lại.
2. **Các trường bên trong một `struct` hoặc `tuple` giải phóng theo chiều THUẬN (từ trên xuống dưới)**: Ngược hẳn với biến cục bộ, nếu `struct TwoStageGuard { first: TrackedResource, second: TrackedResource }` hết phạm vi, Rust sẽ gọi `Drop` lên `first` **trước**, rồi mới tới `second` (sau khi thân hàm `Drop::drop(&mut self)` của chính `TwoStageGuard` chạy xong, nếu có). Khi thiết kế một cấu trúc bọc giữ cả kết nối DB và bộ khóa phiên, bạn phải đặt các trường theo đúng thứ tự phụ thuộc nếu thứ tự đóng có ý nghĩa nghiệp vụ.
3. **Phép gán đè (`x = new_val;`) giải phóng giá trị cũ NGAY LẬP TỨC tại dấu `=`**: Đây là chi tiết sống còn trong lập trình đa luồng và xử lý tệp! Nếu biến `mut active` đang giữ một tài nguyên cũ (chẳng hạn một tệp đang mở khóa ghi hoặc một kết nối TCP), khi bạn gán `active = replacement;`, Rust **gọi `Drop` lên `old_conn` ngay tại dòng gán đè đó** chứ không chờ tới cuối hàm! Nắm quy tắc này giúp bạn tránh những lỗi treo khóa (*deadlock*) ngớ ngẩn khi giữ tài nguyên lâu hơn dự kiến.
4. **Hàm `std::mem::drop` hoàn toàn KHÔNG phải phép thuật của trình biên dịch**: Mở mã nguồn thư viện chuẩn Rust, bạn sẽ bất ngờ thấy toàn bộ cài đặt của `std::mem::drop` chỉ dài đúng một dòng trống: `pub fn drop<T>(_x: T) {}`! Bởi vì chữ ký hàm nhận tham số `_x: T` **theo giá trị (by value)**, bất kỳ biến nào truyền vào `drop(early)` đều bị Move vào phạm vi siêu ngắn của hàm `drop`, rồi ngay khi thân hàm trống kết thúc tại dấu `}`, quy tắc thứ 3 của Ownership tự động hủy `_x` lập tức! Hai hệ quả thực tiễn cực quan trọng đi kèm:
   - Bạn **không được phép** tự gọi phương thức hủy trực tiếp như `early.drop()` — trình biên dịch sẽ báo lỗi **`E0040`** vì sau khi hàm kết thúc, biến `early` vẫn còn trong scope và sẽ bị hủy lần thứ hai. Luôn dùng hàm tự do `drop(early)` (được nhập sẵn trong *prelude* nên không cần viết `std::mem::drop`).
   - **Cạm bẫy kinh điển với `Copy`**: Nếu bạn vô tình viết `drop(x)` với `x: i32` hoặc `drop(&s)` với một tham chiếu `&String`, vì `i32` và `&String` đều cài `Copy`, bản sao của chúng bị đẩy vào `drop`, biến gốc `x` hoặc `s` **vẫn sống nguyên vẹn và không có vùng Heap nào được giải phóng cả**! Trình kiểm tra `clippy` cảnh báo lỗi logic này rất gắt thông qua rule `dropping_copy_types` / `dropping_references`.
5. **Thoát sớm (`return`, `?`) và Xổ cuộn Ngăn xếp (*Stack Unwinding*) khi `panic!`**: Dù hàm thoát bình thường ở dòng cuối, thoát sớm ở giữa hàm qua `return Err(...)` / `?`, hay thậm chí nổ `panic!` (ở chế độ mặc định `unwind`), Rust đều lần ngược qua từng khung Stack đang mở và gọi `Drop` cho mọi giá trị đã được khởi tạo hợp lệ theo đúng thứ tự LIFO. Tuy nhiên, cần phân biệt rạch ròi giữa **An toàn bộ nhớ (*Memory Safety*)** và **Rò rỉ bộ nhớ (*Memory Leak*)**: hàm `std::mem::forget(x)` có thể chuyển quyền sở hữu biến `x` đi và cố tình **bỏ qua không gọi `Drop`** khiến vùng Heap bị rò rỉ vĩnh viễn tới khi tiến trình tắt. Dù nghe có vẻ nguy hiểm, Rust coi việc rò rỉ bộ nhớ là **an toàn bộ nhớ (*safe*)** (vì nó không tạo ra con trỏ lơ lửng hay giải phóng hai lần — chi tiết về sự kiện *Leakpocalypse* sẽ được phân tích thêm ở [Chương 27](./chuong_27.md) và [Chương 39](./chuong_39.md)).

<details>
<summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Dự đoán thứ tự chính xác các chuỗi được in ra màn hình khi thực thi đoạn mã Rust dưới đây (lưu ý `i32` là `Copy`, còn `Guard` tự cài `Drop`):

```rust
struct Guard(&'static str);
impl Drop for Guard {
    fn drop(&mut self) {
        print!("[drop:{}] ", self.0);
    }
}

fn main() {
    let mut a = Guard("A1");
    let b = Guard("B");
    let id: i32 = 99;
    let _prev = a.0;
    a = Guard("A2");
    {
        let _c = Guard("C");
    }
    drop(id);
    drop(b);
    print!("| end-main | ");
    let _last = a.0;
}
```

- **Phân tích**: Đầu ra chính xác theo đúng thứ tự thời gian là:
  `[drop:A1] [drop:C] [drop:B] | end-main | [drop:A2] `
  1. `a = Guard("A2");` gán đè lên `a`, làm `Guard("A1")` bị **Drop ngay tại dòng gán đè** (trước cả khối con lẫn lệnh `println!`).
  2. `{ let _c = Guard("C"); }` hủy `_c` ngay tại dấu `}` của khối lồng nhau.
  3. `drop(id);` chỉ sao chép `99` (`Copy`) vào `drop` — không hề có side-effect hay thông báo nào xảy ra, biến `id` vẫn còn nguyên.
  4. `drop(b);` di chuyển quyền sở hữu `Guard("B")` vào `drop`, kích hoạt `[drop:B]` ngay trước `println!`.
  5. Sau khi in `| end-main |`, khung `main` kết thúc và dọn nốt biến còn sống duy nhất là `a` (`[drop:A2]`).
</details>

### 7. Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

Bảng đối chiếu dưới đây đặt thiết kế Quyền sở hữu & Di chuyển của Rust 2024 cạnh các ngôn ngữ công nghiệp phổ biến để làm rõ sự đánh đổi kỹ thuật:

| Khía cạnh kỹ thuật | `C / C++` | `Python / JS / Go` | `Rust 2024` |
|---|---|---|---|
| **Cơ chế quản lý vòng đời** | Thủ công `malloc`/`free` (C) hoặc RAII + Smart Pointers (C++, dễ dính lỗi cấu hình) | Bộ gom rác tự động (*Garbage Collector*) chạy ngầm định kỳ | **Hệ thống Sở hữu tĩnh lúc biên dịch + `Drop` RAII** (0 GC runtime) |
| **Ngữ nghĩa gán mặc định (`b = a`)** | C sao chép bit thô (dễ tạo 2 con trỏ cùng trỏ 1 Heap); C++ mặc định sao chép sâu $O(n)$ (chỉ Move khi ép `std::move`) | Sao chép **tham chiếu đối tượng** (`b` và `a` trỏ chung 1 object trên Heap) | **`Copy` với kiểu giá trị nhỏ opt-in; `Move` $O(1)$ mặc định với dữ liệu sở hữu Heap** |
| **Trạng thái biến gốc sau khi Move** | C++ `std::move` giữ biến cũ sống ở *moved-from state* — vẫn gọi `~T()` và vẫn đọc nhầm được | Không có khái niệm Move; cả hai biến tiếp tục sống song song | **Vô hiệu hóa vĩnh viễn ở mức tĩnh (`E0382`)**; không chạy `Drop` lên biến đã Move |
| **Chi phí nhân bản sâu (*Deep Copy*)** | Dễ bị kích hoạt **âm thầm** trong C++ khi quên dấu `&` ở tham số hàm | Phải gọi thủ công (`copy.deepcopy` / `structuredClone`) | Bắt buộc viết tường minh **`.clone()`** — chi phí Heap luôn hiện hữu trước mắt |
| **Tính tất định giải phóng tài nguyên** | C tự gọi `free()` dễ quên trên nhánh lỗi; C++ RAII tất định nếu không rò rỉ con trỏ thô | Không tất định — phụ thuộc chu kỳ GC (GC pause *Stop-The-World*) | **Tất định 100% theo thứ tự LIFO** kể cả khi thoát sớm hoặc `panic!` unwind |
| **Nguy cơ Double Free / Use-After-Free** | Cao (~`70%` lỗ hổng nghiêm trọng trong các báo cáo MSRC / Chromium) | Gần như `0` nhờ GC (đổi lại chi phí RAM và độ trễ dừng GC) | **`0` trong Safe Rust** — chặn tuyệt đối ngay trước khi sinh tệp thực thi |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Gọi `.clone()` vô tội vạ chỉ để tắt báo lỗi `E0382` của trình biên dịch**:
   - ❌ **Đối mẫu**: Thấy `rustc` báo `borrow of moved value`, lập tức thêm `.clone()` vào mọi chỗ gọi hàm trong vòng lặp nóng, làm nhân bản hàng megabyte `String`/`Vec` trên Heap vô ích.
   - ✅ **Chuẩn mực**: Trước khi gõ `.clone()`, luôn tự hỏi: *hàm này chỉ cần đọc dữ liệu (`&T` ở Chương 07), hay thực sự cần chiếm quyền sở hữu toàn phần (Move qua đường ống không sao chép)?* Chỉ gọi `.clone()` khi thực sự cần hai bản sao độc lập tồn tại song song.
2. **Dùng `std::mem::drop` sai đối tượng (`&T` hoặc `Copy`)**:
   - ❌ **Đối mẫu**: Viết `drop(&buffer);` hoặc `drop(counter);` (với `counter: usize`) với kỳ vọng giải phóng bộ nhớ sớm — thực chất chỉ truyền một bản `Copy` vào hàm rỗng!
   - ✅ **Chuẩn mực**: Chỉ truyền trực tiếp giá trị sở hữu không `Copy` (`drop(buffer)`), hoặc gom tài nguyên vào một khối `{ ... }` riêng để tận dụng tự động giải phóng ngay tại `}`.
3. **Gắn `#[derive(Copy)]` bừa bãi cho mảng khổng lồ hoặc cấu trúc công khai dễ mở rộng**:
   - ❌ **Đối mẫu**: Gắn `Copy` cho một struct chứa `[u64; 1024]` (`8 KB`) hoặc một `pub struct Config` chưa chốt xong các trường chuỗi văn bản.
   - ✅ **Chuẩn mực**: Chỉ gắn `#[derive(Clone, Copy)]` cho các kiểu dữ liệu nhỏ (thường $\le 64$ byte), ngữ nghĩa thuần giá trị (như tọa độ `Point`, mã màu, `CopyHeader`), và chắc chắn sẽ không cần giữ tài nguyên `Drop` về sau.
4. **Giữ tài nguyên nặng sống quá lâu trong một hàm dài**:
   - ❌ **Đối mẫu**: Mở kết nối, đệm vài megabyte ở đầu hàm, xử lý xong từ dòng 10 nhưng để biến sống tận tới dòng 200 mới kết thúc hàm.
   - ✅ **Chuẩn mực**: Gán đè sớm, gọi `drop(heavy_buf)` ngay sau bước xử lý cuối cùng, hoặc tách đoạn dùng tài nguyên vào một khối `{ ... }` độc lập để giải phóng RAM ngay lập tức.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Hãy tự tay kiểm chứng năm thí nghiệm độc lập dưới đây. Mỗi thí nghiệm bóc tách một khía cạnh then chốt của Quyền sở hữu và Cơ chế Di chuyển, và toàn bộ đều biên dịch sạch không cảnh báo trên Rust 2024:

### Thí nghiệm 1: Chứng minh Move không sao chép Heap (`as_ptr() as usize`) so với `.clone()`

```rust
fn main() {
    let original = String::from("Bộ đệm dữ liệu 100MB mô phỏng trên Heap");
    let addr_before = original.as_ptr() as usize;

    // 1. MOVE: Chỉ chuyển 24 byte thẻ Stack (trên 64-bit), địa chỉ Heap GIỮ NGUYÊN 100%!
    let moved = original;
    let addr_after_move = moved.as_ptr() as usize;
    assert_eq!(addr_before, addr_after_move);

    // 2. CLONE: Xin cấp phát vùng Heap hoàn toàn MỚI, địa chỉ thay đổi!
    let cloned = moved.clone();
    let addr_after_clone = cloned.as_ptr() as usize;
    assert_ne!(addr_after_move, addr_after_clone);
    assert_eq!(moved, cloned);

    println!("Move giữ nguyên địa chỉ Heap: {addr_before:#x} == {addr_after_move:#x}");
    println!("Clone cấp phát Heap mới    : {addr_after_clone:#x}");
}
```

### Thí nghiệm 2: Di chuyển Qua Hàm, Trả Lại Quyền qua Tuple & `Copy` trên Stack

```rust
fn consume_string(text: String) -> usize {
    println!("Đã tiêu thụ & Drop '{text}'");
    text.len()
}

fn calculate_length(s: String) -> (String, usize) {
    let len = s.len();
    (s, len) // Trả lại cả chuỗi lẫn độ dài để người gọi không mất quyền sở hữu
}

fn double_copy_int(n: i32) -> i32 {
    n * 2
}

fn main() {
    let base_score = 50;
    let doubled = double_copy_int(base_score); // `i32` là Copy -> `base_score` vẫn nguyên!
    assert_eq!(base_score, 50);
    assert_eq!(doubled, 100);

    let msg = String::from("Rust 2024");
    let (msg_back, len) = calculate_length(msg); // `msg` mất hiệu lực, `msg_back` nhận lại chuỗi
    assert_eq!(len, 9);
    assert_eq!(consume_string(msg_back), 9); // Từ đây `msg_back` cũng hết hiệu lực
}
```

### Thí nghiệm 3: Kiểu `struct` Mặc định Move vs Opt-in `#[derive(Clone, Copy)]`

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct StackPoint {
    x: i32,
    y: i32,
}

#[derive(Debug, PartialEq, Eq)]
struct NonCopyPoint {
    x: i32,
    y: i32,
}

fn main() {
    let p1 = StackPoint { x: 10, y: 20 };
    let p2 = p1; // Copy bitwise vì đã gắn #[derive(Clone, Copy)]
    assert_eq!(p1, p2);

    let m1 = NonCopyPoint { x: 10, y: 20 };
    let m2 = m1; // MOVE dù hai trường đều là i32! Thử đọc `m1` ở dưới sẽ báo E0382.
    assert_eq!(m2.x + m2.y, 30);
    println!("StackPoint giữ nguyên p1={p1:?}, NonCopyPoint chuyển sang m2={m2:?}");
}
```

### Thí nghiệm 4: Di chuyển Từng phần (*Partial Move*) trên Cấu trúc Pha trộn

```rust
struct AccountPacket {
    account_id: u64,   // Copy
    tier: u8,          // Copy
    secret_key: String // OwnedHeap (không Copy)
}

fn main() {
    let packet = AccountPacket {
        account_id: 2026,
        tier: 3,
        secret_key: String::from("sk_live_rust_core"),
    };

    // Di chuyển riêng trường `secret_key` ra ngoài:
    let extracted_key = packet.secret_key;

    // Hai trường `Copy` còn lại của `packet` VẪN đọc được bình thường!
    assert_eq!(packet.account_id, 2026);
    assert_eq!(packet.tier, 3);
    assert_eq!(extracted_key, "sk_live_rust_core");

    // Lưu ý: Không thể truyền nguyên `packet` đi hay in cả `packet` nữa vì `secret_key` đã Move!
    println!("Partial Move thành công: id={}, tier={}, key={extracted_key}",
        packet.account_id, packet.tier);
}
```

### Thí nghiệm 5: Kiểm chứng Thứ tự `Drop` LIFO, Gán đè Tức thì & Thứ tự Trường `struct`

```rust
use std::sync::mpsc::{self, Sender};

struct ScopeProbe {
    name: &'static str,
    tx: Sender<&'static str>,
}

impl Drop for ScopeProbe {
    fn drop(&mut self) {
        let _ = self.tx.send(self.name);
    }
}

struct Pair {
    first: ScopeProbe,
    second: ScopeProbe,
}

fn main() {
    let (tx, rx) = mpsc::channel();
    {
        let mut slot = ScopeProbe { name: "slot_old", tx: tx.clone() };
        let _ = slot.name;
        slot = ScopeProbe { name: "slot_new", tx: tx.clone() }; // Drop `slot_old` NGAY LẬP TỨC!

        let pair = Pair {
            first: ScopeProbe { name: "field_1", tx: tx.clone() },
            second: ScopeProbe { name: "field_2", tx: tx.clone() },
        };
        assert_eq!((pair.first.name, pair.second.name), ("field_1", "field_2"));
        assert_eq!(slot.name, "slot_new");
        // Khi `pair` (khai báo sau) ra khỏi khối trước `slot`, `field_1` drop trước `field_2` (thuận khai báo),
        // rồi cuối cùng mới tới `slot` (`slot_new`) theo đúng thứ tự LIFO!
    }
    drop(tx);
    let events: Vec<_> = rx.iter().collect();
    assert_eq!(events, vec!["slot_old", "field_1", "field_2", "slot_new"]);
    println!("Thứ tự Drop chính xác: {events:?}");
}
```

> **Mã nguồn chuẩn thực hành đầy đủ (`code/ch06/src/main.rs`)**: Cài đặt hoàn chỉnh bốn hàm sở hữu cơ sở (`consume_string`, `append_suffix`, `calculate_length`, `print_int`), đường ống không sao chép `PayloadBuffer` $\to$ `SealedEnvelope`, minh họa Partial Move qua `SessionTicket`, hệ thống thám tử `Drop` RAII (`TrackedResource` kiểm chứng LIFO, gán đè tức thì, thoát sớm `Result`, thứ tự trường `struct`), và máy trạng thái kiểm tra quyền `R / W / O` **`OwnershipMachine`** kèm **26 unit tests** tất định, `0` `#[allow(dead_code)]`, `#![forbid(unsafe_code)]`.

### Giải phẫu Kiến trúc Crate `ch06` & Bất biến Kỹ thuật

Để biến lý thuyết Quyền sở hữu trừu tượng thành hệ thống phần mềm kiểm chứng được hoàn toàn ngoại tuyến, crate `code/ch06/src/main.rs` được tổ chức thành ba tầng phối hợp chặt chẽ:

1. **Tầng Chứng minh Phần cứng & Đường ống Zero-Copy (`CopyHeader`, `PayloadBuffer`, `SealedEnvelope`, `SessionTicket`)**:
   - `CopyHeader` tách riêng phần siêu dữ liệu nhẹ (`packet_id: u64`, `priority: u8`, `checksum: u32`) với `#[derive(Clone, Copy)]`, chứng minh gán bản sao trên Stack giữ nguyên biến gốc.
   - `PayloadBuffer` mang thêm `channel: String` và `data: Vec<u8>` nên bị buộc phải đi theo ngữ nghĩa Move. Hàm `heap_ptr_addr(&self) -> usize` đọc địa chỉ con trỏ `self.data.as_ptr() as usize` mà **không hề giải tham chiếu con trỏ thô**, hoàn toàn tương thích với `#![forbid(unsafe_code)]`. Khi `PayloadBuffer` đi xuyên qua hai hàm truyền theo giá trị `seal_pipeline` và `attach_routing_tag`, thuộc tính `SealedEnvelope::is_zero_copy()` khẳng định địa chỉ Heap đầu vào và đầu ra **trùng khớp tuyệt đối**, trong khi `.clone()` tạo ra một địa chỉ Heap khác biệt hoàn toàn.
   - `extract_bearer_partial_move` nhận `SessionTicket` theo giá trị, tách riêng `ticket.bearer_token` ra biến độc lập và chứng minh hai trường `Copy` (`session_id`, `tier`) vẫn hợp lệ khi đọc tiếp từ `ticket`.
2. **Tầng Thám tử `Drop` RAII Tất định (`TrackedResource` & 4 hàm `trace_*`)**:
   - Sử dụng `std::sync::mpsc::Sender<String>` thuần thư viện chuẩn (không đụng `Rc`/`RefCell` vốn thuộc [Chương 27](./chuong_27.md), không dùng biến toàn cục, an toàn tuyệt đối khi chạy test song song trên Linux, macOS, Windows và WebAssembly), `TrackedResource` phát ra nhãn tài nguyên ngay trong hàm `Drop::drop`.
   - Bộ bốn hàm `trace_stack_lifo_three`, `trace_early_drop_and_reassignment`, `trace_early_return_cleanup`, và `trace_struct_field_drop_order` kiểm chứng thực nghiệm mọi quy tắc vòng đời: biến cục bộ hủy ngược chiều LIFO, trường `struct` hủy thuận chiều khai báo, phép gán đè hủy giá trị cũ tức thì tại dấu `=`, và hàm trả lỗi sớm `Err` vẫn thu hồi sạch mọi tài nguyên đã cấp phát tới thời điểm lỗi.
3. **Tầng Máy Mô phỏng Quyền Aquascope (`OwnershipMachine`)**:
   - Mô phỏng chính xác tập huy hiệu `PermissionSet` (`[R W O]` / `[R - O]` / `[- - -]`), `ValueKind` (`CopyPrimitive` vs `OwnedHeap`), và bảng biến sử dụng `std::collections::BTreeMap` để bảo đảm dấu vết ảnh chụp (*snapshot*) luôn tất định theo thứ tự từ điển ở mọi lần chạy.
   - Theo dõi `declared_mut` tách biệt với trạng thái hiện hành để tái hiện đúng ngữ nghĩa thực của `rustc`: gán đè vào biến bất biến dù đang sống hay đã Move đều báo **`E0384`**, nhưng gán giá trị mới cho một biến `mut` đã Move (`test_26`) lại khôi phục trạng thái sống hợp lệ mà không gọi `Drop` trùng lên tài nguyên cũ! Đồng thời `ExplicitDrop` trên `CopyPrimitive` mô phỏng chính xác cạm bẫy *"no-op"* của `std::mem::drop(x)` đối với kiểu `Copy` (`test_20`).

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Dưới đây là 5 mã lỗi biên dịch kinh điển nhất do hệ thống Quyền sở hữu và Di chuyển kích hoạt trong Rust 2024:

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **E0382** | `borrow of moved value: 's1'` | Cố đọc, mượn hoặc dùng lại một biến không `Copy` sau khi đã Move quyền sở hữu sang biến hoặc hàm khác. | Truyền tham chiếu mượn `&s1` (Chương 07), trả lại giá trị qua tuple/return, hoặc gọi `.clone()` nếu thực sự cần hai bản Heap độc lập. |
| **E0505** | `cannot move out of 'x' because it is borrowed` | Đang tồn tại một tham chiếu mượn `r = &x` còn dùng ở phía sau, nhưng bạn lại cố chuyển quyền sở hữu `x` đi chỗ khác (nếu cho Move thì `r` sẽ trở thành con trỏ lơ lửng!). | Kết thúc việc dùng tham chiếu `r` trước khi Move `x`, hoặc tách bản sao trước khi mượn. |
| **E0384** | `cannot assign twice to immutable variable` | Biến khai báo không có `mut`, sau đó bạn lại gán đè giá trị mới cho nó (kể cả khi giá trị cũ đã bị Move). | Thêm từ khóa `mut` khi khai báo biến nếu cần gán lại, hoặc dùng kỹ thuật *Shadowing* `let x = ...;` nếu muốn tạo binding mới. |
| **E0184** | `the trait 'Copy' cannot be implemented for this type; the type has a destructor` | Gắn `#[derive(Copy)]` cho một `struct`/`enum` có tự cài đặt `impl Drop` — vi phạm định lý loại trừ Double Free. | Bỏ `Copy`, chỉ giữ `Clone` nếu cần nhân bản có kiểm soát, hoặc bỏ `Drop` nếu là kiểu giá trị thuần túy. |
| **E0040** | `explicit use of destructor method` | Tự tay gọi thẳng phương thức `g.drop()` thay vì để khối lệnh tự hủy hoặc dùng hàm tự do `drop(g)`. | Thay `g.drop()` bằng hàm prelude `drop(g)` (tức `std::mem::drop(g)`). |

### Chẩn đoán Thực tế từ `rustc` Khi Vi phạm Quy tắc Sở hữu (`E0382`, `E0384`, `E0505`)

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (dùng `rust,ignore` để minh họa):
fn demo_borrowck() {
    let s1 = String::from("Rust 2024");
    let _s2 = s1;
    println!("{s1}"); // E0382: sử dụng sau khi đã Move!

    let imm = String::from("immutable");
    let _m = imm;
    imm = String::from("new"); // E0384: gán lại cho biến bất biến!

    let x = String::from("borrowed");
    let r = &x;
    let _y = x;       // E0505: Move trong khi `r` vẫn đang mượn `x`!
    println!("{r}");
}
```

Đầu ra chẩn đoán thực tế từ trình biên dịch `rustc --edition 2024`:

```text
error[E0382]: borrow of moved value: `s1`
 --> src/main.rs:4:16
  |
2 |     let s1 = String::from("Rust 2024");
  |         -- move occurs because `s1` has type `String`, which does not implement the `Copy` trait
3 |     let _s2 = s1;
  |               -- value moved here
4 |     println!("{s1}");
  |                ^^ value borrowed here after move
  |
help: consider cloning the value if the performance cost is acceptable
  |
3 |     let _s2 = s1.clone();
  |                 ++++++++

error[E0384]: cannot assign twice to immutable variable `imm`
 --> src/main.rs:8:5
  |
6 |     let imm = String::from("immutable");
  |         --- first assignment to `imm`
7 |     let _m = imm;
8 |     imm = String::from("new");
  |     ^^^ cannot assign twice to immutable variable
  |
help: consider making this binding mutable
  |
6 |     let mut imm = String::from("immutable");
  |         +++

error[E0505]: cannot move out of `x` because it is borrowed
  --> src/main.rs:12:14
   |
10 |     let x = String::from("borrowed");
   |         - binding `x` declared here
11 |     let r = &x;
   |             -- borrow of `x` occurs here
12 |     let _y = x;
   |              ^ move out of `x` occurs here
13 |     println!("{r}");
   |                - borrow later used here
```

Hãy chú ý cách `rustc` chỉ ra chính xác cả ba mốc thời gian trong dòng đời của lỗi: *nơi khai báo biến*, *nơi giá trị bị chuyển giao hoặc mượn*, và *nơi vi phạm xảy ra*. Đọc thông báo lỗi theo trình tự từ trên xuống dưới là kỹ năng giúp bạn giải quyết 90% lỗi Ownership chỉ trong vài giây.

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ
1. **Triết lý 1 chủ sở hữu tại một thời điểm**: Mọi giá trị có duy nhất một chủ sở hữu hợp pháp theo hệ kiểu Ái lực; ra khỏi scope thì `Drop` chạy tất định, triệt tiêu hoàn toàn *Double Free* và *Use-After-Free* với **0 chi phí GC**.
2. **Move là chuyển thẻ Stack $O(1)$ kèm vô hiệu hóa tĩnh**: Dữ liệu trên Heap giữ nguyên địa chỉ; nguồn bị khóa quyền `[R W O]` ngay lúc biên dịch (trừ khi rẽ nhánh động cần cờ `Drop Flag` 1 byte trên Stack).
3. **`Copy` vs `Clone` vs `Drop`**: `Copy` là sao chép bit ngầm định; `Clone` là nhân bản tường minh; tuyệt đối không thể cài cả `Copy` và `Drop` (`E0184`); và `Copy` không đồng nghĩa với nằm trên Stack.
4. **Partial Move**: Có thể rút từng trường không `Copy` khỏi `struct`, khi đó biến cha mất quyền dùng tổng thể nhưng các trường `Copy` còn lại vẫn đọc bình thường.
5. **Thứ tự `Drop` tất định**: Biến cục bộ hủy theo LIFO (ngược khai báo), trường `struct` hủy thuận chiều khai báo, phép gán đè hủy giá trị cũ ngay tại dấu `=`, và `drop(val)` chỉ hủy giá trị không `Copy`.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Chứng minh Zero-Copy Move vs `.clone()` qua `PayloadBuffer`)**:
   Sử dụng `PayloadBuffer`, `seal_pipeline`, và `OwnershipError` của `ch06`, viết hàm `verify_zero_copy_vs_clone(packet_id: u64, channel: &str, payload: Vec<u8>) -> Result<(bool, bool), OwnershipError>` thực hiện: tạo một `PayloadBuffer`, nhân bản một bản sao bằng `.clone()`, so sánh địa chỉ Heap giữa bản gốc và bản `.clone()` (`clone_allocated_new: bool`), rồi đưa bản gốc qua `seal_pipeline(..., "lab")` để xác nhận `envelope.is_zero_copy()` (`moved_zero_copy: bool`).

2. **Bài tập 2 (Trung bình — Điều phối Vòng đời `TrackedResource` & Thứ tự `Drop`)**:
   Sử dụng `TrackedResource` của `ch06` và kênh `std::sync::mpsc::channel()`, viết hàm `orchestrate_resource_lifecycle() -> Vec<String>` tạo lần lượt ba tài nguyên `"alpha"` (`10` byte), `"beta"` (`20` byte), `"gamma"` (`30` byte) sao cho chuỗi kết quả ghi nhận thứ tự `Drop` chính xác là `["alpha:10B", "temp:5B", "gamma:30B", "beta:20B"]` bằng cách kết hợp **gán đè** `"alpha"` thành `"temp"` (trong một khối con hoặc drop sớm) và giữ thứ tự LIFO phù hợp.

3. **Bài tập 3 (Nâng cao — Kịch bản Kiểm toán Quyền `R/W/O` trên `OwnershipMachine`)**:
   Sử dụng `OwnershipMachine`, `OwnershipOp`, `OwnershipError`, và `ValueKind` của `ch06`, viết hàm `simulate_ownership_audit() -> (Vec<(String, u64)>, OwnershipError)` mô phỏng:
   - Khai báo `buf_a` (`OwnedHeap`), mở một scope con khai báo `tmp` (`OwnedHeap`), đóng scope con (`tmp` phải bị Drop trước).
   - Di chuyển `buf_a` sang `buf_b`, nhân bản `buf_b` sang `buf_c`, rồi gọi `finish_root_scope()`.
   - Sau đó thử `ReadUse` lên biến đã bị Move `buf_a` và trả về `(vm.drop_log().to_vec(), err)` để xác minh thứ tự `Drop` toàn vòng đời và mã lỗi `E0382`.

---

### Gợi ý & Lời giải

<details>
<summary><b>Bài tập 1 — Gợi ý</b></summary>

Tạo `buf` bằng `PayloadBuffer::new(packet_id, 1, channel, payload)?`. Lấy `let orig_addr = buf.heap_ptr_addr();` trước khi truyền `buf` vào `seal_pipeline(buf, "lab")?`. Trước đó nhớ gọi `let cloned = buf.clone();` và kiểm tra `cloned.heap_ptr_addr() != orig_addr`.
</details>

<details>
<summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
fn verify_zero_copy_vs_clone(
    packet_id: u64,
    channel: &str,
    payload: Vec<u8>,
) -> Result<(bool, bool), OwnershipError> {
    let buf = PayloadBuffer::new(packet_id, 1, channel, payload)?;
    let orig_addr = buf.heap_ptr_addr();
    let cloned = buf.clone();
    let clone_allocated_new = cloned.heap_ptr_addr() != orig_addr;

    // Di chuyển `buf` qua chặng niêm phong — không sao chép lại dữ liệu trên Heap
    let envelope = seal_pipeline(buf, "lab")?;
    let moved_zero_copy = envelope.is_zero_copy();
    Ok((moved_zero_copy, clone_allocated_new))
}

fn main() {
    let (zero_copy, new_alloc) =
        verify_zero_copy_vs_clone(77, "sensor", b"ownership-lab".to_vec()).unwrap();
    assert!(zero_copy);
    assert!(new_alloc);
    println!("Xác minh thành công: zero_copy={zero_copy}, clone_new_heap={new_alloc}");
}
```
</details>

<details>
<summary><b>Bài tập 2 — Gợi ý</b></summary>

Khai báo `mut alpha`, `beta`, `gamma` trong cùng khối chính (đọc nhẹ `alpha.size_bytes` để tránh cảnh báo `unused_assignments`), sau đó mở khối con tạo `tmp` rồi gán đè `alpha = tmp;` — khi đó `alpha:10B` sẽ bị Drop ngay tại dấu `=`, còn `tmp:5B` sống trong `alpha`? Khoan! Muốn `temp:5B` bị Drop **ngay sau** `alpha:10B` và **trước** `gamma:30B` / `beta:20B`, hãy gán đè `alpha = TrackedResource::new("temp", 5, ...)` rồi gọi `drop(alpha);` ngay trước khi khối chính kết thúc!
</details>

<details>
<summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
fn orchestrate_resource_lifecycle() -> Vec<String> {
    let (tx, rx) = std::sync::mpsc::channel();
    {
        let mut alpha = TrackedResource::new("alpha", 10, tx.clone());
        let _beta = TrackedResource::new("beta", 20, tx.clone());
        let _gamma = TrackedResource::new("gamma", 30, tx.clone());
        let _inspected = alpha.size_bytes;

        // 1. Gán đè làm `"alpha:10B"` Drop NGAY TẠI ĐÂY
        alpha = TrackedResource::new("temp", 5, tx.clone());
        // 2. Giải phóng sớm `"temp:5B"` trước khi khối kết thúc
        drop(alpha);
        // 3. Cuối khối: `_gamma` (khai báo sau) Drop trước `_beta` (khai báo trước)
    }
    drop(tx);
    rx.iter().collect()
}

fn main() {
    let log = orchestrate_resource_lifecycle();
    assert_eq!(log, vec!["alpha:10B", "temp:5B", "gamma:30B", "beta:20B"]);
    println!("Chuỗi sự kiện Drop khớp tuyệt đối: {log:?}");
}
```
</details>

<details>
<summary><b>Bài tập 3 — Gợi ý</b></summary>

Dùng `vm.run_program(&[...])?` cho dãy lệnh hợp lệ kết thúc bằng `vm.finish_root_scope()`, sau đó gọi riêng `let err = vm.step(OwnershipOp::ReadUse { name: "buf_a".to_string() }).unwrap_err();`.
</details>

<details>
<summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
fn simulate_ownership_audit() -> (Vec<(String, u64)>, OwnershipError) {
    let mut vm = OwnershipMachine::new();
    let ops = [
        OwnershipOp::Declare {
            name: "buf_a".to_string(),
            mutable: false,
            kind: ValueKind::OwnedHeap,
        }, // #1
        OwnershipOp::EnterScope,
        OwnershipOp::Declare {
            name: "tmp".to_string(),
            mutable: false,
            kind: ValueKind::OwnedHeap,
        }, // #2
        OwnershipOp::ExitScope, // Drop ("tmp", 2)
        OwnershipOp::AssignMoveOrCopy {
            from: "buf_a".to_string(),
            to: "buf_b".to_string(),
            to_mutable: false,
        }, // `buf_a` Moved -> `buf_b` (#1)
        OwnershipOp::CloneFrom {
            from: "buf_b".to_string(),
            to: "buf_c".to_string(),
            to_mutable: false,
        }, // `buf_c` (#3)
    ];

    vm.run_program(&ops).expect("kịch bản mẫu hợp lệ");
    vm.finish_root_scope().expect("đóng scope gốc");

    let err = vm
        .step(OwnershipOp::ReadUse {
            name: "buf_a".to_string(),
        })
        .unwrap_err();

    (vm.drop_log().to_vec(), err)
}

fn main() {
    let (drops, err) = simulate_ownership_audit();
    assert_eq!(
        drops,
        vec![
            ("tmp".to_string(), 2),
            ("buf_c".to_string(), 3),
            ("buf_b".to_string(), 1),
        ]
    );
    assert_eq!(err.error_code(), "E0382");
    println!("Drop log: {drops:?} | Caught: {err}");
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Steve Klabnik & Carol Nichols — *The Rust Programming Language* (Ch. 4 & Ch. 10.3: Ownership, Borrowing & Lifetimes).
2. Will Crichton & Shriram Krishnamurthi — *Rust Book Experiment (Brown University)* (<https://rust-book.cs.brown.edu/>): mô hình quyền đọc/ghi/sở hữu.
3. Nicholas Matsakis & Felix Klock — *RFC 2094: Non-Lexical Lifetimes (NLL)* (<https://rust-lang.github.io/rfcs/2094-nll.html>).
