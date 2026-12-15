# Chương 28: Ngăn xếp, Hàng đợi & Hàng đợi hai đầu: Triển khai an toàn và Ứng dụng thực tế (Stacks, Queues & VecDeque)

## Giới thiệu & Mục tiêu học tập

Trong vận hành hệ thống phần mềm thực tế, những sự cố sập dịch vụ tốn kém bậc nhất hiếm khi bắt nguồn từ thuật toán phức tạp. Một trong những lỗi kinh điển thường xuyên tái diễn ở các dịch vụ xử lý nền là **cái bẫy hàng đợi bậc hai (*Quadratic Queue DoS*)**: một đội kỹ sư dùng mảng động thông thường (`Vec` trong Rust, `list` trong Python, hoặc `Array` trong JavaScript) để làm hàng đợi công việc theo cơ chế đẩy vào cuối và rút phần tử đầu (`vec.remove(0)` hay `array.shift()`). Trên môi trường phát triển chỉ có vài trăm bản ghi mẫu, thao tác rút phần tử đầu chạy nhanh đến mức không ai nhận ra bất thường. Nhưng khi dịch vụ gặp một đợt nghẽn mạng từ hệ thống đối tác khiến hàng trăm nghìn thông điệp dồn ứ trong một **hàng đợi không giới hạn (*unbounded queue*)**, mỗi lần rút một phần tử ở đầu hàng lại ép CPU phải dịch chuyển toàn bộ phần tử còn lại lùi về phía trước một bước. Chi phí xử lý trượt từ kỳ vọng tuyến tính $O(N)$ thành thảm họa bậc hai $O(N^2)$: nhân CPU chạm ngưỡng `100%` chỉ để sao chép bộ nhớ qua lại, bộ kiểm tra sức khỏe (*health check*) hết thời gian chờ, trình điều phối khởi động lại tiến trình liên tục và dịch vụ rơi vào vòng lặp sập nguồn dây chuyền.

Ở thái cực đối diện của cấu trúc **Ngăn xếp (*Stack*)**, các bộ phân tích cú pháp JSON, HTML hoặc biểu thức toán học viết theo kiểu đệ quy hàm trực tiếp trên dữ liệu đầu vào chưa kiểm soát độ sâu thường đối mặt với thảm họa **tràn ngăn xếp cuộc gọi (*Stack Overflow*)**. Vì vùng nhớ ngăn xếp của mỗi luồng hệ điều hành bị giới hạn nghiêm ngặt chỉ vài megabyte và được canh gác bằng một trang bảo vệ (*guard page* đã khảo sát ở [Chương 05](./chuong_05.md)), chỉ cần một chuỗi lồng nhau hàng chục nghìn cặp ngoặc hoặc phần tử lồng cấp sâu là tiến trình bị nhân hệ điều hành chấm dứt tức thì mà không có cơ hội khôi phục lịch sự bằng `Result`. Chuyển thuật toán từ đệ quy ẩn trên ngăn xếp luồng sang dùng một **ngăn xếp tường minh trên Heap (`Vec<T>`)** kèm giới hạn lỗi rõ ràng vừa giữ nguyên bản chất **LIFO (*Last-In, First-Out*)**, vừa biến lỗ hổng sập tiến trình thành một thông báo lỗi có cấu trúc an toàn.

Tiếp nối nền tảng độ phức tạp thuật toán và chi phí khấu hao ở [Chương 25](./chuong_25.md), giải phẫu vùng nhớ liền kề `Vec<T>` tại [Chương 26](./chuong_26.md), danh sách liên kết và `Option::take()` trong [Chương 27](./chuong_27.md), cũng như quy tắc sở hữu, vay mượn và xử lý lỗi từ [Chương 06](./chuong_06.md), [Chương 07](./chuong_07.md), [Chương 10](./chuong_10.md) và [Chương 11](./chuong_11.md), chương này trang bị cho bạn toàn bộ kiến trúc của **Ngăn xếp**, **Hàng đợi FIFO**, **Hàng đợi hai đầu `VecDeque<T>`**, **Vòng đệm tròn hữu hạn an toàn (*Bounded Ring Buffer*)** và **Hàng đợi ưu tiên `BinaryHeap<T>`**. Đây cũng là mảnh ghép thuật toán bắt buộc trước khi bạn bước sang bài toán duyệt cây ở [Chương 29](./chuong_29.md) và tìm đường đi ngắn nhất theo chiều rộng trên đồ thị tại [Chương 30](./chuong_30.md) (tra cứu nhất quán mọi thuật ngữ Việt–Anh tại [Bảng thuật ngữ](./GLOSSARY.md)).

Mục tiêu học tập của chương này:
- Phân biệt nguyên lý LIFO của Ngăn xếp, FIFO của Hàng đợi và tính đối xứng hai đầu của `VecDeque`.
- Giải phẫu bố cục 32 byte và vòng đệm tròn của `VecDeque` qua cặp chỉ số `head` và `len`.
- Giải thích nguyên nhân `Vec::remove(0)` gây thảm họa $O(N^2)$ và chứng minh chi phí khấu hao $O(1)$.
- Triển khai vòng đệm tròn hữu hạn không dùng `unsafe` với `Option::take` và kiểm soát áp lực ngược.
- Vận dụng Ngăn xếp, Hàng đợi hai đầu đơn điệu và `BinaryHeap` vào các bài toán hệ thống thực tế.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Trước khi bước vào các phép tính số học trên chỉ số ô nhớ và luật vay mượn của trình biên dịch, hãy quan sát bốn cơ chế điều phối quen thuộc trong đời sống hằng ngày tương ứng trực tiếp với bốn cấu trúc dữ liệu trọng tâm của chương:

```text
┌────────────────────────────────────────────────────────────────────────────────────────┐
│            HÌNH TƯỢNG ĐỜI SỐNG: NGĂN XẾP, HÀNG ĐỢI, VECDEQUE & PRIORITY QUEUE          │
├───────────────────────────────────────────┬────────────────────────────────────────────┤
│ 1. NGĂN XẾP — CHỒNG ĐĨA TIỆC CƯỚI (LIFO)  │ 2. HÀNG ĐỢI — QUẦY BÁNH MÌ SÁNG (FIFO)     │
│                                           │                                            │
│        Đẩy vào (push) / Rút ra (pop)      │   Phục vụ ra (pop_front)   Vào (push_back) │
│                     ▲                     │         ▲                         ▲        │
│                ┌────┴────┐                │     ┌───┴───┐    ┌───────┐    ┌───┴────┐   │
│                │ Đĩa #3  │ (Mới nhất)     │     │Khách 1│ ◄─ │Khách 2│ ◄─ │Khách 3 │   │
│                ├─────────┤                │     └───────┘    └───────┘    └────────┘   │
│                │ Đĩa #2  │                │    (Đến sớm)                 (Mới đến)     │
│                ├─────────┤                │                                            │
│                │ Đĩa #1  │ (Ở đáy chồng)  │  Ai đến trước được phục vụ trước!          │
│                └─────────┘                │                                            │
├───────────────────────────────────────────┴────────────────────────────────────────────┤
│ 3. VECDEQUE — BĂNG CHUYỀN SUSHI VÒNG TRÒN KHÉP KÍN (CIRCULAR RING BUFFER)              │
│   - Đầu bếp đặt món vào đầu trái (push_front) hoặc cuối phải (push_back) đều O(1).     │
│   - Khi lấy món ở đầu ra, toàn bộ các đĩa phía sau KHÔNG HỀ bị đẩy xê dịch ghế ngồi!   │
│   - Đường ray chạy khép vòng: đi qua ô cuối cùng lại quay về ô số 0 mượt mà.           │
├────────────────────────────────────────────────────────────────────────────────────────┤
│ 4. HÀNG ĐỢI ƯU TIÊN — PHÒNG CẤP CỨU BỆNH VIỆN (`BinaryHeap` + FIFO Tie-Breaker)        │
│   - Bệnh nhân nặng mức 9 luôn được gọi trước mức 2, bất kể ai bước vào phòng chờ trước.│
│   - Nếu hai người cùng mức 9, y tá xét thêm số thứ tự tiếp nhận để giữ công bằng FIFO! │
└────────────────────────────────────────────────────────────────────────────────────────┘
```

- **Ngăn xếp (`Stack`) giống chồng đĩa sứ mới rửa tại nhà hàng**: Người phụ bếp luôn úp chiếc đĩa vừa lau khô lên **trên cùng** của chồng đĩa (`push`), và người phục vụ khi cần bưng món ra bàn cũng nhấc ngay chiếc đĩa nằm ở **đỉnh trên cùng** (`pop`). Không ai rút chiếc đĩa nằm dưới đáy vì làm vậy sẽ đánh đổ cả chồng đĩa. Chính tính chất đảo ngược thời gian *"vào sau ra trước"* (**LIFO**) biến Ngăn xếp thành bộ nhớ tự nhiên cho mọi bài toán cần nhớ đường quay lui: nút *Undo* trong trình soạn thảo, đối chiếu dấu ngoặc lồng nhau trong trình biên dịch, hay lưu vết khung hàm khi CPU thực thi.
- **Hàng đợi (`Queue`) giống hàng người mua bánh mì buổi sáng**: Người tới trước đứng ở đầu hàng (`front`) sẽ được giao bánh và rời đi trước (`pop_front`), còn người tới sau xếp nối vào cuối hàng (`back`, `push_back`). Điểm mấu chốt cần để ý là hình tượng **xê dịch hàng người**: nếu quầy bánh bắt cả `100` người đứng sau đồng loạt bước lên một bước mỗi khi người đầu tiên rời đi, thì phục vụ `100` khách tốn tới gần `5.000` bước chân tập thể vô nghĩa (`Vec::remove(0)`). Cách văn minh và thông minh hơn rất nhiều là giữ mọi người đứng yên tại chỗ trên vạch đánh số, còn người bán hàng chỉ cần bước sang ô kế tiếp (`head` tiến thêm 1)!
- **Hàng đợi hai đầu (`VecDeque`) giống băng chuyền sushi xoay vòng**: Thay vì một vạch thẳng dài vô tận khiến người bán hàng cứ bước mãi sang phải cho đến hết con phố, ta uốn dải ô nhớ thành một **vòng tròn khép kín**. Khi người phục vụ bước tới ô cuối cùng của vòng tròn, bước tiếp theo tự động quay trở lại ô số `0` vốn đã trống khách từ lâu. Thậm chí cả hai đầu trái và phải của vòng tròn đều mở thông thoáng cho phép thêm hoặc bớt ở cả hai phía với đúng vài phép toán chỉ số tức thời $O(1)$.
- **Hàng đợi ưu tiên (`BinaryHeap`) giống phòng phân loại cấp cứu**: Quy tắc FIFO công bằng cho các đơn hàng cùng đẳng cấp, nhưng trong hạ tầng cảnh báo sự cố hay bộ lập lịch hệ điều hành, một cảnh báo mất kết nối cơ sở dữ liệu mức khẩn cấp `9` không thể đứng chờ phía sau một tác vụ thống kê định kỳ mức `2`. Hàng đợi ưu tiên luôn đặt phần tử có trọng số cao nhất lên đỉnh để rút ra trong $O(\log N)$, và khi kết hợp thêm dấu thời gian hay số thứ tự tăng dần (`sequence`), ta vừa giữ được thứ tự ưu tiên tuyệt đối, vừa bảo toàn công bằng FIFO cho các tác vụ đồng hạng.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Ngăn xếp bằng `Vec<T>`: Tại sao Heap Stack vượt trội hơn Đệ quy Ngăn xếp Luồng?

Trong thư viện chuẩn Rust, bạn hiếm khi thấy một kiểu dữ liệu rời mang tên `Stack<T>` bởi vì **`Vec<T>` bản thân nó đã là một ngăn xếp hoàn hảo**. Khi chỉ thao tác ở phần đuôi (`push`, `pop`, `last`, `last_mut`), cả hai đầu đọc và ghi cùng hội tụ tại đúng vị trí `len - 1` ngay sát đỉnh vùng nhớ đang được cấp phát:

- **`vec.push(value)`** ghi phần tử mới vào ô nhớ `ptr.add(len)` và tăng `len` thêm `1`. Khi còn sức chứa (`len < capacity`), thao tác này chỉ là một phép ghi trực tiếp ở cuối mảng và phép cộng số nguyên. Khi đầy, `Vec` cấp phát vùng Heap mới lớn gấp đôi, chép bit sang vùng mới và cập nhật con trỏ, mang lại độ phức tạp **thời gian khấu hao (*amortized time*) $O(1)$** như ta đã chứng minh ở [Chương 26](./chuong_26.md).
- **`vec.pop()`** không bao giờ tái cấp phát và cũng không dịch chuyển bất kỳ byte nào của các phần tử còn lại. Nếu `len == 0`, nó trả ngay `None`; ngược lại, nó giảm `len` xuống `1`, đọc giá trị tại vị trí `len` cũ theo cơ chế di chuyển quyền sở hữu (*Move*, không sao chép Heap đối với `String` hay `Vec` lồng bên trong) và gói vào `Some(value)` với chi phí **tuyệt đối $O(1)$**.
- **`vec.last()`** mượn bất biến phần tử trên đỉnh dưới dạng `Option<&T>` để nhìn lén (*peek*) mà không lấy quyền sở hữu ra khỏi ngăn xếp.

Dưới góc độ kỹ nghệ phần mềm hệ thống, giá trị lớn nhất của `Vec<T>` khi dùng làm ngăn xếp tường minh nằm ở khả năng **thay thế đệ quy hàm khi xử lý dữ liệu không tin cậy**. Khi bạn viết một hàm đệ quy kiểm tra cây cú pháp hay phân giải ngoặc sâu `100.000` tầng, mỗi tầng đệ quy tiêu tốn một khung ngăn xếp (*Stack Frame*) khoảng `48` đến `256` byte trên ngăn xếp luồng (*Call Stack*). Chỉ riêng `100.000` tầng đã nuốt trọn vài chục megabyte, vượt xa ngưỡng ngăn xếp luồng mặc định của hệ điều hành và gây nổ **Stack Overflow** chấm dứt toàn tiến trình mà không một câu lệnh `Result` nào đỡ nổi. Ngược lại, một vòng lặp dùng `let mut stack: Vec<(char, usize, usize)> = Vec::new();` trên Heap chỉ tiêu tốn `16` đến `24` byte mỗi phần tử (hoặc ít hơn nếu thu gọn kiểu), hoàn toàn miễn nhiễm với giới hạn Stack Frame của hệ điều hành, và có thể chủ động kiểm tra `if stack.len() >= MAX_DEPTH { return Err(...); }` để trả lỗi sạch sẽ trước khi hết RAM.

Hai bài toán kinh điển của Ngăn xếp trong crate `ch28` minh họa hai khía cạnh thực chiến của cơ chế LIFO:

1. **Chẩn đoán cân bằng dấu ngoặc (`validate_brackets`)**: Khi duyệt chuỗi từ trái sang phải qua `expr.char_indices().enumerate()`, mỗi dấu mở `'('`, `'['`, `'{'` được đẩy kèm cả vị trí ký tự `char_index` và vị trí byte UTF-8 `byte_offset` lên ngăn xếp. Mỗi khi gặp dấu đóng `')'`, `']'`, `'}'`, dấu mở nằm gần nhất trên đỉnh ngăn xếp (`stack.pop()`) bắt buộc phải là cặp tương ứng của nó. Điều tinh tế khi làm việc với văn bản tiếng Việt hoặc Unicode là phải phân biệt **chỉ số ký tự** và **độ dời byte**: chữ `'Đ'` chiếm `2` byte còn chữ `'ạ'` chiếm `3` byte trong UTF-8, nên lưu cả hai tọa độ trên ngăn xếp giúp thông báo lỗi của trình biên dịch hay bộ phân tích cú pháp trỏ đúng chính xác cột ký tự hiển thị cho con người lẫn vị trí cắt lát byte trong bộ đệm.
2. **Máy tính Ký pháp Nghịch đảo Ba Lan (*Reverse Polish Notation — RPN*, `eval_rpn`)**: Đây chính là mô hình máy ảo ngăn xếp đứng sau **Java Virtual Machine (JVM)**, **WebAssembly (Wasm)** và ngôn ngữ **PostScript**. Khi đọc dãy token `["10", "3", "-"]`, các toán hạng số được đẩy vào ngăn xếp theo thứ tự gặp (`[10]`, rồi `[10, 3]`). Khi gặp toán tử nhị phân `"-"`, máy tính rút hai phần tử trên đỉnh ra: vì `3` vào sau nên **`pop()` lần đầu luôn thu được toán hạng phải (`rhs = 3`)**, còn **`pop()` lần thứ hai mới thu được toán hạng trái (`lhs = 10`)**. Với phép cộng hay nhân có tính giao hoán thì thứ tự rút không đổi kết quả, nhưng với phép trừ (`lhs - rhs`) và phép chia (`lhs / rhs`), đảo nhầm thứ tự `rhs - lhs` là lỗi logic chí mạng mà rất nhiều người mới mắc phải! Đồng thời, dùng `checked_add`, `checked_sub`, `checked_mul`, `checked_div` của Rust giúp mọi phép tính tràn số nguyên `i64::MAX + 1` hoặc chia cho `0` trả về `Err(RpnError)` tường minh thay vì gây tràn ngầm hay `panic!`.

---

### 2. Thảm họa Hiệu năng $O(N^2)$ khi Dùng `Vec::remove(0)` làm Hàng đợi

Rất nhiều lập trình viên mới làm quen với Rust có phản xạ tự nhiên: *"Mình đã quen `Vec`, vậy đẩy phần tử vào cuối bằng `vec.push(x)` rồi lấy phần tử đầu ra bằng `vec.remove(0)` là xong ngay một hàng đợi FIFO!"*. Về mặt ngữ nghĩa đúng sai, đoạn mã đó chạy ra đúng thứ tự FIFO. Nhưng ở tầng phần cứng và thanh RAM, đó là một thảm họa hiệu năng âm thầm.

Hãy đối chiếu trực tiếp hai thao tác trên cùng một vùng nhớ Heap chứa `5` phần tử `[A, B, C, D, E]` trong sơ đồ dưới đây:

```text
MÃ NGUỒN RUST                          TRẠNG THÁI TRONG BỘ NHỚ STACK & HEAP (64-BIT)
───────────────────────────────────────────────────────────────────────────────────────────────
[A] Dùng `Vec<T>` làm Hàng đợi (SAI LẦM O(N) mỗi lần dequeue -> tổng O(N^2)!)
    let mut q = vec!['A', 'B', 'C', 'D', 'E'];
    STACK: { ptr: 0x5000, len: 5, cap: 8 }
    HEAP : [ 'A' | 'B' | 'C' | 'D' | 'E' |  _  |  _  |  _  ]

    let x = q.remove(0);               // Lấy 'A', sau đó CPU PHẢI DỜI TOÀN BỘ 4 PHẦN TỬ SAU!
    HEAP : [ 'B' | 'C' | 'D' | 'E' |  _  |  _  |  _  |  _  ]
             ◄─── ◄─── ◄─── ◄───       (ptr::copy dịch trái (len - 1) phần tử!)
    STACK: { ptr: 0x5000, len: 4, cap: 8 }

[B] Dùng `VecDeque<T>` chuẩn mực (ĐÚNG CHUẨN O(1) — ZERO MEMORY SHIFT!)
    let mut dq = VecDeque::from(['A', 'B', 'C', 'D', 'E']);
    STACK: { head: 0, len: 5, ptr: 0x7000, cap: 8 }   (32 BYTE trên Stack!)
    HEAP : [ 'A' | 'B' | 'C' | 'D' | 'E' |  _  |  _  |  _  ]
              ▲head

    let y = dq.pop_front();            // Lấy 'A', CHỈ TĂNG `head` LÊN 1 VÀ GIẢM `len` XUỐNG 4!
    HEAP : [  _  | 'B' | 'C' | 'D' | 'E' |  _  |  _  |  _  ]
                    ▲head              (0 byte nào của 'B', 'C', 'D', 'E' phải dịch chuyển!)
    STACK: { head: 1, len: 4, ptr: 0x7000, cap: 8 }
```

Hãy tính toán chi phí thực sự khi hàng đợi chứa `N = 100.000` phần tử và hệ thống rút lần lượt toàn bộ chúng bằng `vec.remove(0)`:
- Lần rút thứ nhất: dời `99.999` phần tử.
- Lần rút thứ hai: dời `99.998` phần tử.
- Lần rút thứ `k`: dời `N - k` phần tử.
- Tổng số phần tử phải sao chép qua lại trong thanh RAM là:
  $$\sum_{k=1}^{N-1} k = \frac{N(N-1)}{2} \approx 5 \times 10^9 \text{ lượt sao chép!}$$

Nếu mỗi phần tử là một struct `Order` nặng `48` byte, CPU buộc phải luân chuyển xấp xỉ **`240` gigabyte dữ liệu qua bus bộ nhớ** chỉ để xử lý xong `100.000` đơn hàng! Nếu đổi sang `VecDeque::pop_front()`, toàn bộ phần tử đứng yên tại chỗ, CPU chỉ thực hiện `100.000` phép cộng chỉ số và chuyển quyền sở hữu nhẹ nhàng: nhanh hơn hàng chục nghìn lần và loại bỏ hoàn toàn đỉnh nghẽn bậc hai $O(N^2)$.

Tương tự, gọi `vec.insert(0, item)` để chèn đơn hàng VIP lên đầu `Vec` cũng kích hoạt phép `ptr::copy` đẩy toàn bộ `len` phần tử sang phải một ô nhớ — lại tốn $O(N)$ mỗi lần chèn. Trên `VecDeque`, thao tác tương đương là `push_front(item)` chỉ lùi con trỏ `head` lại một bước trong thời gian khấu hao $O(1)$.

---

### 3. Bí mật Bên trong `VecDeque<T>`: 32 Byte trên Stack, Vòng đệm tròn & Tiến hóa Thư viện chuẩn

Nếu mở công cụ đo kích thước bộ nhớ trong Rust 2024 (`std::mem::size_of`), bạn sẽ thấy một sự khác biệt cực kỳ thú vị giữa `Vec<T>` và `VecDeque<T>` trên kiến trúc `64-bit`:
- **`size_of::<Vec<T>>()` = `24` byte**: gồm `3` từ máy (`ptr`, `len`, `cap`). Vì `Vec` luôn neo phần tử đầu tiên cố định tại chỉ số `0`, nó không cần lưu điểm bắt đầu.
- **`size_of::<VecDeque<T>>()` = `32` byte**: gồm `4` từ máy (`head`, `len`, `ptr`, `cap`). Chỉ cần tốn thêm đúng **8 byte** cho biến `head` trên Stack, `VecDeque` giải phóng hoàn toàn điểm bắt đầu khỏi vị trí `0` và biến mảng phẳng thành một **Vòng đệm tròn (*Circular Ring Buffer*)**.

Trong lịch sử Rust, cài đặt nội bộ của `VecDeque<T>` đã trải qua một bước tiến hóa kiến trúc quan trọng mà mọi lập trình viên hệ thống cần phân biệt rạch ròi để tránh nhầm lẫn khi đọc tài liệu cũ:

1. **Mô hình Vòng đệm tròn Cổ điển (`head` & `tail`, sức chứa lũy thừa của `2`)**:
   Trong nhiều giáo trình C/C++ và các phiên bản Rust cũ, vòng đệm dùng hai con trỏ `head` (đầu đọc) và `tail` (vị trí ghi tiếp theo), ép dung lượng `cap` phải là **lũy thừa của `2`** (ví dụ `4, 8, 16, 32`). Lợi thế của lũy thừa `2` là thay thế phép chia lấy dư chậm chạp (`% cap`) trên CPU bằng phép AND bit cực nhanh: `idx & (cap - 1)`. Tuy nhiên, mô hình dùng hai con trỏ `head` và `tail` thuần túy gặp một bế tắc toán học: khi `head == tail`, ta không thể phân biệt hàng đợi đang **rỗng hoàn toàn** (`len = 0`) hay **đầy hoàn toàn** (`len = cap`). Giải pháp cổ điển là cố ý **bỏ trống vĩnh viễn 1 ô nhớ** (`len_max = cap - 1`), khiến một vòng đệm xin `8` ô thực tế chỉ chứa được tối đa `7` phần tử trước khi phải nhân đôi lên `16`! Mô hình lũy thừa `2` không dùng phép chia vẫn cực kỳ phổ biến trong các hàng đợi không khóa (*lock-free SPSC/MPMC ring buffer*) của giao dịch tần suất cao (HFT, Chương 74+) nơi tốc độ từng nano-giây và mặt nạ bit đè bẹp mọi yếu tố khác.
2. **Mô hình `VecDeque<T>` hiện đại trong Rust 2024 (`head` & `len`)**:
   Bằng cách lưu trực tiếp `head` và `len` thay vì giữ `tail` vật lý, sự mơ hồ giữa "đầy" và "rỗng" biến mất hoàn toàn (`len == 0` là rỗng, `len == cap` là đầy!). Hơn thế nữa, thư viện chuẩn hiện đại không còn ép sức chứa của `VecDeque` phải là lũy thừa của `2` và cũng không cấp phát sẵn bộ nhớ khi mới gọi `VecDeque::new()`:
   - `VecDeque::<i32>::new()` có `capacity() == 0` (**0 byte cấp phát trên Heap** cho tới lần `push` đầu tiên).
   - `VecDeque::<i32>::with_capacity(5)` cấp phát chính xác `capacity() == 5` ô nhớ và dùng trọn vẹn cả `5/5` ô nhớ đó mà không bỏ phí ô nào.
   - Vị trí đuôi `tail` được suy ra tức thì bằng số học mô-đun vòng tròn:
     $$\text{tail} = (\text{head} + \text{len}) \bmod \text{cap}$$

Hãy theo dõi từng bước chuyển động của `head`, `len` và hai phân đoạn vật lý trong một vòng đệm tròn sức chứa `cap = 4` (tương ứng đúng với cấu trúc `BoundedRingQueue` trong `code/ch28/src/main.rs`):

```text
CHUỖI THAO TÁC TRÊN VÒNG ĐỆM TRÒN SỨC CHỨA cap = 4 (chỉ số vật lý 0..4)
───────────────────────────────────────────────────────────────────────────────────────────────
[1] Khởi tạo rỗng:   [  _  |  _  |  _  |  _  ]   head = 0, len = 0
[2] push_back(A,B,C):[  A  |  B  |  C  |  _  ]   head = 0, len = 3, tail = (0+3)%4 = 3
                        ▲head           ▲tail
[3] pop_front()->A : [  _  |  B  |  C  |  _  ]   head = (0+1)%4 = 1, len = 2
                              ▲head     ▲tail
[4] push_back(D, E): [  E  |  B  |  C  |  D  ]   head = 1, len = 4, tail = (1+4)%4 = 1 (QUẤN VÒNG!)
                       ▲tail  ▲head
    ► Lúc này vùng dữ liệu hợp lệ tách thành HAI ĐOẠN:
      - Đoạn trước (contiguous front): chỉ số 1..4 -> [B, C, D]  (độ dài 3)
      - Đoạn sau quấn vòng (wrapped back): chỉ số 0..1 -> [E]    (độ dài 1)
[5] push_front(Z) (giả sử từ trạng thái head=0, len=1: [A, _, _, _]):
    Lùi head 1 nấc: head = (0 + 4 - 1) % 4 = 3!  (Cộng `cap` trước `- 1` để tránh tràn âm usize!)
    Kết quả:         [  A  |  _  |  _  |  Z  ]   head = 3, len = 2
                                          ▲head
```

Nhìn kỹ bước `[5]` để thấy một cái bẫy số học kinh điển trong Rust: kiểu chỉ số mảng trong Rust là số nguyên không dấu `usize`. Nếu `head == 0` và bạn viết ngây thơ `(head - 1) % cap`, phép trừ `0usize - 1` sẽ gây **tràn dưới số nguyên (*integer underflow*)** và `panic!` ở chế độ debug (hoặc quay vòng lên `usize::MAX` ở chế độ release!). Cách viết chuẩn mực không bao giờ sai là cộng thêm `cap` trước khi trừ: `self.head = (self.head + cap - 1) % cap;` (hoặc dùng nhánh `if head == 0 { cap - 1 } else { head - 1 }` nhằm tránh cả phép chia `%`!).

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Giả sử một `BoundedRingQueue` có sức chứa `cap = 6`, hiện đang giữ `head = 4` và `len = 5`.
1. Chỉ số vật lý của phần tử **đầu hàng (`front`)** và **cuối hàng (`back`)** nằm ở ô nào?
2. Hàm `slice_lengths()` trả về cặp giá trị nào và `is_wrapped()` bằng `true` hay `false`?
3. Nếu gọi `push_front(X)`, chỉ số `head` mới là bao nhiêu, hay thao tác này báo lỗi?

- **Phân tích**:
  1. Phần tử đầu hàng luôn nằm đúng tại `head = 4`. Phần tử cuối cùng đang có mặt nằm tại `(head + len - 1) % cap = (4 + 5 - 1) % 6 = 8 % 6 = 2` (còn `tail` — vị trí trống tiếp theo để ghi cuối — nằm tại `(4 + 5) % 6 = 3`).
  2. Vì `head + len = 4 + 5 = 9 > 6 = cap`, vùng dữ liệu đang quấn vòng qua rìa phải của mảng (`is_wrapped() == true`). Đoạn trước chạy từ `4..6` gồm `6 - 4 = 2` phần tử (tại ô `4, 5`); đoạn sau quấn về đầu mảng chạy từ `0..3` gồm `5 - 2 = 3` phần tử (tại ô `0, 1, 2`). Vậy `slice_lengths()` trả về `(2, 3)`.
  3. Vì `len = 5 < cap = 6`, vòng đệm còn đúng `1` ô trống (chính là ô số `3`!). Gọi `push_front(X)` **thành công**: `head` lùi về `(4 + 6 - 1) % 6 = 3`, `len` tăng thành `6` (vừa đầy khít 6/6 ô nhớ!).
</details>

---

### 4. Con trỏ Hai đoạn `as_slices()`, `make_contiguous()` & Quyền Mượn Aquascope (`E0502`)

Chính vì dữ liệu bên trong `VecDeque<T>` có thể bị tách làm hai đoạn rời nhau (`[B, C, D]` ở cuối bộ đệm và `[E]` ở đầu bộ đệm như bước `[4]` ở trên), **`VecDeque<T>` không thể tự động chuyển thành một lát cắt đơn `&[T]` như `Vec<T>`**. Thay vào đó, thư viện chuẩn cung cấp hai phương thức bổ trợ tuyệt đẹp:

1. **`dq.as_slices() -> (&[T], &[T])` (0 chi phí sao chép — $O(1)$)**:
   Trả về đồng thời hai lát cắt chỉ đọc ứng với đoạn trước (từ `head` tới hết mảng hoặc hết `len`) và đoạn sau (phần quấn về đầu mảng, rỗng `[]` nếu chưa quấn vòng). Khi đọc dữ liệu tuần tự để băm checksum, tính tổng, hoặc ghi vào `Write` qua nhiều lát cắt (`write_vectored`), dùng `as_slices()` giữ chi phí bằng `0` và không làm xáo trộn một byte nào trong bộ đệm.
2. **`dq.make_contiguous() -> &mut [T]` ($O(1)$ khi chưa quấn, $O(N)$ khi đã quấn)**:
   Nếu bạn bắt buộc phải truyền toàn bộ dữ liệu sang một hàm chỉ nhận một lát cắt duy nhất — chẳng hạn `slice.sort()` hoặc giao diện FFI C — gọi `dq.make_contiguous()` sẽ xoay chuyển các phần tử trong nội bộ bộ đệm về dạng liền kề duy nhất bắt đầu từ chỉ số `0` (bên dưới sử dụng thuật toán xoay mảng hiệu quả `slice::rotate_*` với chi phí $O(N)$ thời gian và $O(1)$ bộ nhớ phụ nếu đã quấn, hoặc trả về ngay lập tức $O(1)$ nếu `back` đang rỗng).

Bây giờ hãy vận dụng lăng kính quyền truy cập **Aquascope (`R / W / O`)** đã học ở [Chương 06](./chuong_06.md) và [Chương 07](./chuong_07.md) để hiểu vì sao một đoạn mã tưởng chừng vô hại sau lại bị trình biên dịch chặn đứng bằng lỗi **`E0502`**, và sự đánh đổi kiến trúc sâu xa giữa `VecDeque` của Rust với `std::deque` của C++:

```text
MÃ NGUỒN RUST                          QUYỀN AQUASCOPE CỦA `q`      ĐIỀU XẢY RA TRÊN HEAP
───────────────────────────────────────────────────────────────────────────────────────────────
1. let mut q = VecDeque::with_capacity(4);
   q.extend([10, 20, 30, 40]);         q: [R W O]                   HEAP 0x8000: [10, 20, 30, 40] (ĐẦY!)

2. let front_ref = q.front();          q: [R - -]                   `front_ref` trỏ vào 0x8000!
                                       front_ref: [R - O] (mượn `&q`) Mất quyền [W] trên `q` để bảo vệ
                                                                    con trỏ tới ô 0x8000!

3. q.push_back(50);  // LỖI E0502!     cần q: [- W -]               Nếu cho phép `push_back` khi đầy:
                                       NHƯNG `q` chỉ có [R - -]!    1. Heap 0x8000 bị FREE!
                                                                    2. Cấp vùng mới 0x9000 (cap=8)!
4. println!("{front_ref:?}");          dùng `front_ref` ở đây       3. `front_ref` trỏ vào 0x8000 ĐÃ CHẾT
                                       kéo dài borrow qua dòng 3!      -> USE-AFTER-FREE (CWE-416)!!
```

Sơ đồ trên bóc tách một nghịch lý mà lập trình viên C++ thường ngạc nhiên khi chuyển sang Rust: trong C++, `std::deque` **không làm mất hiệu lực tham chiếu khi bạn `push_back` hay `push_front`**, trong khi `VecDeque` của Rust lại bị cấm hoàn toàn nếu đang giữ `&T` từ `front()`! Tại sao?

Bí mật nằm ở bố cục vật lý hoàn toàn khác biệt: **`std::deque` của C++ không phải vòng đệm tròn một mảng phẳng**, mà là một **mảng con trỏ hai tầng (*chunked array of fixed blocks*)** quản lý hàng loạt khối bộ nhớ rời rạc. Khi hết chỗ, C++ cấp thêm một khối mới và móc vào bản đồ con trỏ trung tâm mà không di dời các khối cũ, nên con trỏ cũ tới phần tử đầu vẫn sống sót; cái giá phải trả là mọi lần đọc phần tử của `std::deque` trong C++ đều phải nhảy qua hai lần giải tham chiếu con trỏ và phá vỡ tính cục bộ bộ nhớ đệm CPU (*cache miss*). Ngược lại, **`VecDeque` của Rust lưu mọi phần tử trong một dải Heap duy nhất** để tối ưu tuyệt đối tốc độ L1/L2 cache CPU, nhưng vì dải Heap đó sẽ bị di dời địa chỉ khi tăng trưởng dung lượng, trình kiểm tra mượn (*Borrow Checker*) khóa quyền ghi `[W]` trên `q` chừng nào tham chiếu `front_ref` còn được dùng ở phía sau — triệt tiêu `100%` nguy cơ *Use-After-Free* ngay tại thời điểm biên dịch!

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Xét hai hàm sau đều khởi tạo `VecDeque` có sẵn sức chứa dư thừa `with_capacity(8)` và chỉ có `2` phần tử (`[10, 20]`). Liệu hàm nào biên dịch được, hàm nào báo lỗi `E0502`, và tại sao?

```rust,ignore
use std::collections::VecDeque;

fn case_a() {
    let mut q = VecDeque::with_capacity(8);
    q.extend([10, 20]);
    let head = q.front();
    q.push_back(30);
    println!("{head:?}");
}

fn case_b() {
    let mut q = VecDeque::with_capacity(8);
    q.extend([10, 20]);
    let head_val = q.front().copied();
    q.push_back(30);
    println!("{head_val:?}");
}
```

- **Phân tích**:
  - **`case_a` bị từ chối với lỗi `E0502`**! Dù lúc chạy thực tế `q` còn dư `6` ô trống và `push_back(30)` không hề tái cấp phát vùng Heap, `rustc` chỉ phân tích **chữ ký kiểu tĩnh**: `fn front(&self) -> Option<&T>` gắn chặt vòng đời mượn bất biến với `&mut self` của `push_back(&mut self, value: T)`. Trình kiểm tra mượn không đọc giá trị động `capacity` để đoán xem Heap có dời hay không; nguyên tắc độc quyền truy cập (*Aliasing XOR Mutability*) bị vi phạm vì `head` vẫn còn được dùng tại `println!` sau dòng `push_back`.
  - **`case_b` biên dịch và chạy hoàn toàn hợp lệ**! Phương thức `.copied()` sao chép giá trị `i32` (`Copy`) ra khỏi tham chiếu mượn ngay lập tức, biến kiểu từ `Option<&i32>` thành `Option<i32>` sở hữu độc lập. Nhờ cơ chế vòng đời không từ vựng (*Non-Lexical Lifetimes — NLL*), phép mượn `&q` chấm dứt ngay cuối dòng `let head_val = ...;`, trả lại đầy đủ quyền `[R W O]` cho `q` trước khi gọi `q.push_back(30)`.
</details>

---

### 5. Vòng đệm tròn Hữu hạn An toàn (`BoundedRingQueue<T>`) & Kỹ thuật `Option::take()` + Áp lực ngược

Trong các hệ thống máy chủ, bộ định tuyến gói tin hay đường ống nhật ký sản xuất (*telemetry pipeline*), **một hàng đợi không có giới hạn sức chứa (*unbounded queue*) là một quả bom hết RAM (*Out-Of-Memory*) hẹn giờ**. Khi tốc độ sản xuất vượt quá tốc độ tiêu thụ chỉ trong vài phút, một hàng đợi `VecDeque::new()` cứ âm thầm gọi `push_back` và nhân đôi dung lượng mãi cho đến khi hệ điều hành kích hoạt trình tiêu diệt hết bộ nhớ (**OOM Killer**) đánh sập toàn bộ tiến trình — mất luôn cả các tác vụ đang xử lý dở dang.

Để kiểm soát tải an toàn, kiến trúc hệ thống áp dụng một trong hai chính sách khi vòng đệm tròn đạt ngưỡng sức chứa tối đa:
1. **Áp lực ngược tường minh (*Backpressure Rejection*)**: Hàm đẩy trả về `Result<(), RingError>` với lỗi `QueueFull { capacity }` để tầng gọi chủ động làm chậm luồng vào, trả mã quá tải HTTP `429`, hoặc chuyển hướng sang hàng đợi dự phòng thay vì nuốt thêm RAM (`BoundedRingQueue::push_back` và `OrderQueue::try_add_order`).
2. **Ghi đè vòng lặp (*Ring Eviction / Overwrite Oldest*)**: Dùng cho bộ đệm lịch sử bàn phím, cảm biến thời gian thực hoặc hộp đen lưu `N` sự kiện gần nhất — khi vòng đệm đầy, phần tử cũ nhất ở `head` được đẩy ra và trả lại cho người gọi dưới dạng `Option<T>` (`BoundedRingQueue::push_back_overwrite`) thay vì lặng lẽ vứt bỏ thông tin.

Câu hỏi kỹ thuật thú vị là: **làm thế nào tự tay cài đặt một vòng đệm tròn sức chứa cố định `BoundedRingQueue<T>` trong Safe Rust 100% (`#![forbid(unsafe_code)]`) mà không bắt kiểu `T` phải cài đặt `Clone` hay `Default`?**

Bí quyết nằm ở kiểu **`Box<[Option<T>]>` kết hợp với `Option::take()`** đã giới thiệu ở [Chương 27](./chuong_27.md):
- Khi khởi tạo `BoundedRingQueue::new(capacity)`, ta kiểm tra chặn `capacity == 0` ngay tại cổng vào (`Err(RingError::ZeroCapacity)`) để bất biến `% self.capacity()` không bao giờ chia cho `0` trong suốt vòng đời đối tượng. Sau đó cấp phát một lần duy nhất `Vec` gồm `capacity` ô `None` rồi nén thành lát cắt sở hữu `Box<[Option<T>]>` (chỉ tốn `16` byte con trỏ béo `ptr | len`, gọn hơn `Vec` `24` byte vì kích thước không bao giờ thay đổi!).
- Khi rút phần tử tại `self.head`, biểu thức `self.slots[self.head].take()` tráo giá trị `None` vào ô nhớ đó và rút lấy quyền sở hữu `Some(item)` ra ngoài trong đúng $O(1)$ mà không cần `T: Copy` hay `T: Clone`, đồng thời bảo đảm trình biên dịch không bao giờ gọi `Drop` nhầm lần thứ hai lên ô nhớ vừa rút!
- **Đánh đổi thiết kế cần ghi nhận**: dùng `Option<T>` trong mã nguồn Safe Rust trả thêm chi phí thẻ phân biệt (*discriminant tag*) cho các kiểu dữ liệu không có khe trống (*niche*) — chẳng hạn `Option<u64>` chiếm `16` byte thay vì `8` byte (nhưng `Option<String>` hay `Option<Box<T>>` vẫn giữ nguyên `24` / `8` byte nhờ tối ưu hóa NPO ở [Chương 10](./chuong_10.md)!). Trong khi đó, `std::collections::VecDeque<T>` bên trong thư viện chuẩn dùng `MaybeUninit<T>` kết hợp `unsafe` nội bộ được kiểm chứng nghiêm ngặt để không tốn thêm bất kỳ byte thẻ nào ngay cả với `u64` hay `u8`. Trong mã ứng dụng thông thường, bạn luôn nên ưu tiên `std::collections::VecDeque` bọc thêm biến giới hạn `max_pending` (như `OrderQueue` trong `ch28`), còn `BoundedRingQueue` giúp bạn hiểu trọn vẹn toán học quấn vòng và vận hành vòng đệm cố định không tái cấp phát!

---

### 6. Hàng đợi từ Hai Ngăn xếp (`TwoStackQueue`) & Hàng đợi Hai đầu Đơn điệu (`sliding_window_max`)

Ngoài vai trò làm hàng đợi FIFO đơn thuần, cấu trúc Ngăn xếp và Hàng đợi hai đầu còn tỏa sáng trong hai mẫu thuật toán kinh điển xuất hiện dày đặc cả trong công nghiệp lẫn phỏng vấn kỹ thuật cao cấp.

#### Mẫu 1: Dựng Hàng đợi FIFO từ Hai Ngăn xếp (`TwoStackQueue<T>`) & Chứng minh Khấu hao $O(1)$

Trong một số ngôn ngữ hàm thuần túy không có mảng khả biến trên RAM (như danh sách liên kết bất biến ở Haskell, OCaml hay Erlang/Elixir), lập trình viên dựng hàng đợi FIFO bền vững chỉ từ hai ngăn xếp LIFO: **`inbox`** (tiếp nhận phần tử mới đẩy vào bằng `push`) và **`outbox`** (chỉ phục vụ rút ra bằng `pop`).

Quy tắc sắt duy nhất của `TwoStackQueue<T>` là: **chỉ đổ toàn bộ dữ liệu từ `inbox` sang `outbox` khi và chỉ khi `outbox` đã cạn hoàn toàn (`outbox.is_empty()`)**.
- Khi đẩy `1, 2, 3` vào `inbox`: `inbox = [1, 2, 3]` (đỉnh ở `3`), `outbox = []`.
- Khi `pop()` lần đầu tiên: thấy `outbox` rỗng, ta liên tục `inbox.pop()` rồi đẩy sang `outbox.push(...)`. Quá trình này đảo ngược hoàn toàn thứ tự: `outbox = [3, 2, 1]` (đỉnh ở `1`!). Sau đó `outbox.pop()` trả ngay `Some(1)` — chính là phần tử đến sớm nhất!
- Nếu sau đó ta đẩy tiếp `4` vào `inbox = [4]` trong khi `outbox = [3, 2]` vẫn còn phần tử, lệnh `pop()` tiếp theo **tuyệt đối không chạm tới `inbox`** mà tiếp tục rút `2` rồi `3` từ `outbox`. Chỉ khi `outbox` cạn về rỗng thì `4` mới được chuyển sang!

Tại sao một phép `pop()` đôi lúc phải mất vòng lặp $O(N)$ để trút `inbox` sang `outbox` nhưng toàn bộ cấu trúc vẫn đạt **thời gian khấu hao $O(1)$ cho mỗi thao tác**? Bằng **phương pháp kế toán (*Accounting Method*)**: hãy tưởng tượng mỗi phần tử lúc bước vào `inbox` mang theo `3` đồng xu chi phí:
- `1` đồng dùng để trả cho thao tác `inbox.push(x)`.
- `1` đồng bỏ vào két tiết kiệm để lát nữa trả cho lượt chuyển duy nhất từ `inbox` sang `outbox` (`inbox.pop()` + `outbox.push()`).
- `1` đồng để dành cho thao tác `outbox.pop()` cuối cùng.
Vì **mỗi phần tử chỉ đi từ `inbox` sang `outbox` tối đa đúng 1 lần trong suốt cuộc đời của nó**, tổng chi phí cho $N$ thao tác `push` và $N$ thao tác `pop` không bao giờ vượt quá $3N$ — tức chi phí trung bình mỗi thao tác luôn bị chặn bởi một hằng số $O(1)$!

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Điều gì sẽ xảy ra nếu một lập trình viên quên kiểm tra `if self.outbox.is_empty()` và vô tình thực hiện vòng lặp đổ hết `inbox` sang `outbox` ở **mỗi lần gọi `pop()`**? Hãy chỉ ra cả hai hậu quả nghiêm trọng!

- **Phân tích**:
  1. **Phá vỡ hoàn toàn tính đúng đắn FIFO**: Giả sử `outbox = [3, 2]` (phần tử cũ `2` nằm trên đỉnh để sắp ra) và người dùng mới đẩy `4` vào `inbox = [4]`. Nếu ta đổ `4` sang `outbox` ngay lập tức mà không chờ `outbox` cạn, `4` sẽ bị đặt đè lên đỉnh của `outbox` (`[3, 2, 4]`), làm `pop()` trả về `4` (mới nhất) trước `2` (cũ hơn) — biến hàng đợi thành hỗn loạn LIFO lẫn FIFO!
  2. **Sụp đổ độ phức tạp khấu hao về $O(N)$ mỗi thao tác**: Dù khi `inbox` rỗng vòng lặp không chạy, chỉ cần người dùng xen kẽ `push` và `pop` hoặc giữ luân phiên chuyển qua lại trong một số biến thể cài đặt sai, lập luận "mỗi phần tử chỉ di chuyển tối đa 1 lần" sẽ đổ vỡ và làm chi phí toàn cục xấu đi nghiêm trọng.
</details>

#### Mẫu 2: Hàng đợi Hai đầu Đơn điệu (`Monotonic Deque` — `sliding_window_max`)

Tại sao `VecDeque` xứng danh là cấu trúc **hai đầu** thay vì chỉ là một hàng đợi một chiều? Bài toán **Cửa sổ trượt cực đại (*Sliding Window Maximum*)** — ứng dụng trực tiếp để tìm đỉnh độ trễ `p100` trong `K` giây gần nhất ở hệ thống giám sát mạng hay theo dõi giá đỉnh trong `K` phiên giao dịch gần nhất — đòi hỏi ta vừa phải xóa ở đầu (`pop_front`), vừa phải xóa ở đuôi (`pop_back`) trong cùng một vòng lặp!

Thuật toán ngây thơ quét lại `window` phần tử tại mỗi vị trí tốn $O(N \cdot K)$. Với `N = 1.000.000` và `K = 10.000`, thuật toán ngây thơ thực hiện `10^10` phép so sánh (mất hàng chục giây). Bằng cách duy trì một **`VecDeque<usize>` lưu chỉ số theo thứ tự giá trị giảm dần nghiêm ngặt từ đầu đến đuôi**, độ phức tạp rơi thẳng xuống **$O(N)$ tuyệt đối**:

```text
MÔ PHỎNG CỬA SỔ TRƯỢT CỰC ĐẠI: values = [12, 5, 18, 9, 4, 25], window = 3
(Deque lưu CHỈ SỐ i, duy trì bất biến: values[front] > ... > values[back])
───────────────────────────────────────────────────────────────────────────────────────────────
idx | val | Bước 1: Hết hạn đầu (front + 3 <= idx)? | Bước 2: Đuôi <= val thì pop_back! | Deque (idx:val) | Đỉnh cửa sổ
────┼─────┼─────────────────────────────────────────┼───────────────────────────────────┼─────────────────┼────────────
 0  |  12 | -                                       | -                                 | [0:12]          | (chưa đủ 3)
 1  |   5 | -                                       | 12 > 5 (giữ)                      | [0:12, 1:5]     | (chưa đủ 3)
 2  |  18 | 0 + 3 = 3 > 2 (còn hạn)                 | 5<=18 (bỏ 1!), 12<=18 (bỏ 0!)     | [2:18]          | 18
 3  |   9 | 2 + 3 = 5 > 3 (còn hạn)                 | 18 > 9 (giữ)                      | [2:18, 3:9]     | 18
 4  |   4 | 2 + 3 = 5 > 4 (còn hạn)                 | 9 > 4 (giữ)                       | [2:18, 3:9, 4:4]| 18
 5  |  25 | 2 + 3 = 5 <= 5 -> BỎ 2 (`pop_front`!)   | 4<=25, 9<=25 (bỏ 4, 3!)           | [5:25]          | 25
```

Trực giác phía sau hai bước cắt tỉa thật sự thanh lịch: nếu phần tử mới `val = 18` đứng **sau** phần tử cũ `12` mà lại **lớn hơn hoặc bằng** `12`, thì phần tử `12` vừa cũ hơn (sẽ hết hạn sớm hơn) vừa nhỏ hơn `18` — nó **không bao giờ có cơ hội làm giá trị cực đại ở bất kỳ cửa sổ tương lai nào nữa**, nên ta mạnh dạn đá `12` khỏi đuôi hàng đợi (`pop_back`) ngay lập tức! Vì mỗi chỉ số `0..N` chỉ được đẩy vào đuôi deque **tối đa 1 lần** và bị loại ra (từ đầu hoặc từ đuôi) **tối đa 1 lần**, tổng số thao tác trên deque trong suốt mảng luôn $\le 2N$, bảo đảm độ phức tạp thời gian chuẩn xác $O(N)$.

---

### 7. Hàng đợi Ưu tiên (`BinaryHeap<T>`), `Reverse<T>` & Công bằng FIFO

Khi nghiệp vụ chuyển từ nguyên tắc *"ai đến trước phục vụ trước"* sang *"việc nào quan trọng nhất xử lý trước"*, Rust cung cấp **`std::collections::BinaryHeap<T>`**. Bên dưới vỏ bọc, `BinaryHeap<T>` lưu các phần tử trên một `Vec<T>` liền kề duy nhất (biểu diễn cây đống nhị phân hoàn chỉnh bằng công thức chỉ số: con của nút `i` nằm ở `2*i + 1` và `2*i + 2`), mang lại `push` và `pop` trong thời gian $O(\log N)$ và xem đỉnh `peek()` trong $O(1)$ với tính cục bộ bộ nhớ đệm cao hơn hẳn cấu trúc con trỏ phân tán.

Tuy nhiên, có **ba chi tiết kỹ thuật sống còn** khi đưa `BinaryHeap<T>` vào hệ thống thực tế:
1. **`BinaryHeap` mặc định là Max-Heap (lớn nhất ra trước)**: Không giống thư viện `heapq` của Python là Min-Heap, `BinaryHeap::pop()` luôn rút phần tử lớn nhất theo trait `Ord`. Nếu bạn muốn xây dựng **Min-Heap** (ví dụ hàng đợi hẹn giờ *timer wheel* cần đánh thức tác vụ có thời điểm đến hạn nhỏ nhất trước), hãy bọc phần tử bằng **`std::cmp::Reverse<T>`** — trình tối ưu đơn hình hóa biên dịch sạch `Reverse` với **0 byte chi phí phụ trội**!
2. **Số thực `f64` không cài `Ord` (`E0277`)**: Vì giá trị đặc biệt `NaN` phá vỡ tính toàn phần của phép so sánh (`NaN != NaN`), kiểu `f64` và các `struct` chứa `f64` như `Order` chỉ triển khai `PartialOrd`, không thể thả thẳng vào `BinaryHeap`. Ta phải dùng trọng số nguyên (`u8`, `u64`), chuẩn hóa điểm số sang số nguyên cố định (*fixed-point*), hoặc viết wrapper rõ ràng xử lý `NaN` trước khi đẩy vào đống.
3. **`BinaryHeap` KHÔNG bảo đảm thứ tự FIFO cho các phần tử đồng hạng**: Nếu bạn đẩy hai sự cố cùng `priority = 9` vào `BinaryHeap`, nút nào được rút ra trước phụ thuộc vào biến động nội bộ của cây đống (*heapify / sift_down*) chứ **không phải thứ tự bạn gọi `.push()`**! Để bảo toàn tuyệt đối thứ tự đến cho các công việc cùng độ ưu tiên, `DispatchScheduler` trong `code/ch28/src/main.rs` gắn thêm số thứ tự tăng đơn điệu `sequence: u64` và tự cài `Ord`:
   ```rust,ignore
   self.priority.cmp(&other.priority)
       .then_with(|| other.sequence.cmp(&self.sequence))
   ```
   Lưu ý phép đảo chiều `other.sequence.cmp(&self.sequence)`! Bởi vì `BinaryHeap` lấy giá trị **lớn nhất** ra trước, nên muốn `sequence` nhỏ hơn (tác vụ đến sớm hơn) thắng thế khi đồng hạng `priority`, ta phải coi đối tượng có `sequence` nhỏ hơn là **"lớn hơn"** trong phép so sánh `Ord`!

Cũng cần nhắc thêm lý do vì sao `std::collections::LinkedList<T>` (đã khảo sát ở [Chương 27](./chuong_27.md)) gần như không bao giờ được chọn làm hàng đợi sản xuất thay thế cho `VecDeque<T>`: dù cả hai đều có độ phức tạp lý thuyết $O(1)$ ở hai đầu, mỗi lần `LinkedList::push_back` đều phải xin cấp phát riêng lẻ một nút nhỏ trên Heap, kéo theo hiện tượng **trượt bộ nhớ đệm (*cache miss*)** liên tiếp khi duyệt, cộng thêm gánh nặng phân mảnh Heap và `16` byte con trỏ `next`/`prev` phụ trội trên mỗi nút. Trên phần cứng hiện đại, `VecDeque<T>` thường nhanh hơn `LinkedList<T>` từ vài lần đến hàng chục lần cho mọi tác vụ xếp hàng và duyệt tuần tự thông thường.

<details><summary><b>Kiểm tra tư duy #4 — Mở xem phân tích</b></summary>

Bạn cần xây dựng bộ lập lịch hẹn giờ chạy lệnh nền: mỗi `TimerEvent { fire_at_ms: u64, seq: u64 }` cần lấy ra sự kiện có **`fire_at_ms` nhỏ nhất** trước; nếu hai sự kiện trùng cùng `fire_at_ms`, sự kiện đăng ký sớm hơn (`seq` nhỏ hơn) phải nổ trước.
1. Nếu dùng `#[derive(Ord, PartialOrd, Eq, PartialEq)]` mặc định trên `struct TimerEvent { fire_at_ms: u64, seq: u64 }` rồi đẩy vào `BinaryHeap<TimerEvent>`, phần tử nào sẽ bị `pop()` đầu tiên?
2. Làm thế nào chỉnh lại chỉ bằng một dòng với `std::cmp::Reverse` mà không phải tự viết tay `impl Ord`?

- **Phân tích**:
  1. `#[derive(Ord)]` sinh phép so sánh từ trên xuống dưới theo thứ tự trường, và `BinaryHeap` là **Max-Heap**, nên phần tử có **`fire_at_ms` LỚN NHẤT** (hẹn xa nhất trong tương lai!) sẽ bị `pop()` đầu tiên — ngược hoàn toàn với yêu cầu Min-Heap!
  2. Chỉ cần đẩy `Reverse((fire_at_ms, seq))` (hoặc đặt `#[derive(Ord, ...)]` lên `TimerEvent` rồi đẩy **`Reverse(event)`** vào `BinaryHeap<Reverse<TimerEvent>>`)! Vì `derive(Ord)` mặc định so sánh `fire_at_ms` tăng dần rồi tới `seq` tăng dần, việc bọc thêm `Reverse(...)` đảo ngược đồng thời cả hai tiêu chí: biến bộ đôi `(nhỏ nhất fire_at_ms, nhỏ nhất seq)` thành giá trị "lớn nhất" trên đỉnh Max-Heap — cực kỳ ngắn gọn và zero-cost!
</details>

---

### 8. Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

Bảng dưới đây đặt các cài đặt Ngăn xếp, Hàng đợi và Hàng đợi ưu tiên của **Rust 2024** cạnh hai nhóm ngôn ngữ công nghiệp phổ biến để làm rõ sự đánh đổi phần cứng và an toàn bộ nhớ:

| Tiêu chí kỹ thuật | `C / C++` | `Python / JS / Go` | `Rust 2024` |
|---|---|---|---|
| **Cấu trúc Ngăn xếp mặc định** | `std::vector` hoặc `std::stack` bọc trên `deque` | Python `list` (`append`/`pop`), JS `Array` (`push`/`pop`), Go `slice` | **`Vec<T>`** (`push`/`pop` ở cuối đạt khấu hao $O(1)$) |
| **Cấu trúc Hàng đợi hai đầu chuẩn** | `std::deque` (**mảng con trỏ trỏ tới nhiều khối rời rạc**) | Python `collections.deque` (chuỗi khối kép), JS không có sẵn trong stdlib (`Array.shift()` là $O(N)$!), Go không có sẵn | **`VecDeque<T>`** (**vòng đệm tròn 1 mảng Heap phẳng**, `32` byte trên Stack) |
| **Truy vấn vào bộ đệm liên tục** | C++ `std::deque` không thể lấy 1 lát cắt liền kề duy nhất cho cả hàng | Không áp dụng trực tiếp với mảng con trỏ thô | `as_slices()` đọc 0-copy hai đoạn, hoặc `make_contiguous()` xoay về `&mut [T]` |
| **An toàn tham chiếu khi hàng đợi tăng trưởng** | `std::vector` làm vô hiệu hóa mọi iterator/con trỏ khi tái cấp phát -> nguy cơ *Use-After-Free* âm thầm | An toàn nhờ GC giữ đối tượng sống, nhưng tốn chi phí quét rác và độ trễ dừng | **Chặn lỗi `E0502` lúc biên dịch**: không thể giữ `&T` từ `front()` xuyên qua `push_back()` |
| **Hàng đợi ưu tiên chuẩn** | `std::priority_queue` (Max-Heap mặc định, không ổn định khi đồng hạng) | Python `heapq` (Min-Heap, bọc trên `list`), Go phải tự cài `container/heap` interface | **`BinaryHeap<T>`** (Max-Heap trên `Vec<T>`, dùng `Reverse<T>` làm Min-Heap) |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Dùng `Vec::remove(0)` hoặc `Vec::insert(0, x)` làm Hàng đợi FIFO**:
   - ❌ **Đối mẫu**: Dùng `Vec<Job>` cho hàng đợi rồi gọi `queue.remove(0)` trong vòng lặp tiêu thụ, tạo độ phức tạp $O(N^2)$ đánh sập CPU khi hàng chờ phình to.
   - ✅ **Chuẩn mực**: Dùng `std::collections::VecDeque<Job>` với `push_back` / `pop_front` / `push_front` đạt chuẩn $O(1)$. Chỉ dùng `Vec::swap_remove` khi **không quan tâm thứ tự**.
2. **Gọi `make_contiguous()` bên trong vòng lặp nóng**:
   - ❌ **Đối mẫu**: Cứ mỗi lần `push_back` hoặc `pop_front` lại gọi `deque.make_contiguous()` để đọc dưới dạng `&[T]`, vô tình biến hàng đợi vòng đệm thành chi phí $O(N)$ mỗi nhịp giống hệt `Vec::remove(0)`.
   - ✅ **Chuẩn mực**: Dùng `deque.as_slices()` hoặc bộ lặp `.iter()` để đọc không sao chép; chỉ gọi `make_contiguous()` đúng một lần tại ranh giới cần lát cắt liên tục (như sắp xếp toàn lô hoặc gửi qua FFI).
3. **Mở hàng đợi không giới hạn trần trước lưu lượng từ bên ngoài**:
   - ❌ **Đối mẫu**: Để `VecDeque::push_back` nhận vô hạn bản ghi từ socket mạng hoặc tác vụ nền khi bên tiêu thụ chậm lại, dẫn tới cạn kiệt RAM (*OOM*).
   - ✅ **Chuẩn mực**: Đặt giới hạn sức chứa tường minh (`OrderQueue::with_capacity_limit` hoặc `BoundedRingQueue`), trả về `Err(QueueFull)` tạo áp lực ngược hoặc ghi đè vòng lặp có kiểm soát (`push_back_overwrite`).
4. **Dùng `.unwrap()` trên `pop()` hoặc đảo ngược thứ tự toán hạng Stack**:
   - ❌ **Đối mẫu**: Gọi `stack.pop().unwrap()` rồi sập tiến trình khi gặp biểu thức thừa dấu đóng ngoặc, hoặc viết `lhs = pop(); rhs = pop();` khiến `10 - 3` biến thành `3 - 10 = -7`.
   - ✅ **Chuẩn mực**: Luôn kiểm tra `Option` bằng `match`, `if let` hoặc `.ok_or_else(...)`, và nhớ quy tắc LIFO: phần tử rút ra **đầu tiên** là toán hạng **bên phải (`rhs`)**.
5. **Thả kiểu có số thực `f64` vào `BinaryHeap` hoặc quên khóa công bằng khi đồng hạng**:
   - ❌ **Đối mẫu**: Cố đưa `f64` vào `BinaryHeap` (lỗi `E0277` vì `NaN` không có `Ord`) hoặc mặc định tin `BinaryHeap` sẽ giữ nguyên thứ tự nạp đối với các tác vụ cùng độ ưu tiên.
   - ✅ **Chuẩn mực**: Chuẩn hóa độ ưu tiên thành số nguyên hoặc cặp `(priority, Reverse(sequence))` để vừa đạt $O(\log N)$ vừa bảo đảm công bằng FIFO khi trùng hạng.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Hãy tự tay biên dịch và chạy năm thí nghiệm độc lập dưới đây. Toàn bộ các chương trình đều viết theo chuẩn **Rust 2024** thuần thư viện chuẩn, không cảnh báo biên dịch, và kiểm chứng trực tiếp từng cơ chế lý thuyết vừa học:

### Thí nghiệm 1: Đo kích thước Stack, cấp phát lười biếng và `Vec` LIFO vs `Vec::remove(0)`

```rust
use std::collections::VecDeque;
use std::mem::size_of;

fn main() {
    // 1. Đo kích thước thẻ điều khiển trên Stack (hệ 64-bit)
    println!("size_of::<Vec<i32>>()      = {} byte", size_of::<Vec<i32>>());
    println!("size_of::<VecDeque<i32>>() = {} byte", size_of::<VecDeque<i32>>());
    assert_eq!(size_of::<Vec<i32>>(), 24);
    assert_eq!(size_of::<VecDeque<i32>>(), 32);

    // 2. VecDeque::new() cấp phát 0 byte Heap; with_capacity(5) cấp đúng 5 ô (không ép lũy thừa 2)
    let empty: VecDeque<i32> = VecDeque::new();
    let exact: VecDeque<i32> = VecDeque::with_capacity(5);
    assert_eq!(empty.capacity(), 0);
    assert_eq!(exact.capacity(), 5);

    // 3. Quan sát địa chỉ ô nhớ phần tử thứ hai khi Vec::remove(0) vs VecDeque::pop_front()
    let mut vec_q = vec![10, 20, 30, 40];
    let addr_20_before = (&raw const vec_q[1]) as usize;
    assert_eq!(vec_q.remove(0), 10);
    let addr_20_after = (&raw const vec_q[0]) as usize;
    assert_ne!(addr_20_before, addr_20_after); // 20 ĐÃ BỊ DỜI Ô NHỚ sang vị trí của 10!

    let mut ring_q = VecDeque::from([10, 20, 30, 40]);
    let ring_addr_20_before = (&raw const ring_q[1]) as usize;
    assert_eq!(ring_q.pop_front(), Some(10));
    let ring_addr_20_after = (&raw const ring_q[0]) as usize;
    assert_eq!(ring_addr_20_before, ring_addr_20_after); // 20 ĐỨNG YÊN TẠI CHỖ (0 byte dời)!

    println!("Thí nghiệm 1 thành công: VecDeque giữ nguyên địa chỉ phần tử sau pop_front.");
}
```

### Thí nghiệm 2: Quan sát Vòng đệm quấn vòng qua `as_slices()` và phẳng hóa bằng `make_contiguous()`

```rust
use std::collections::VecDeque;

fn main() {
    let mut dq = VecDeque::with_capacity(4);
    dq.push_back(1);
    dq.push_back(2);
    dq.push_back(3);
    dq.push_back(4);
    assert_eq!(dq.capacity(), 4);
    assert_eq!(dq.as_slices(), (&[1, 2, 3, 4][..], &[][..]));

    // Rút 2 phần tử đầu -> head dịch sang phải, mở 2 ô trống phía đầu mảng vật lý
    assert_eq!(dq.pop_front(), Some(1));
    assert_eq!(dq.pop_front(), Some(2));
    // Đẩy thêm 5 và 6 -> quấn vòng ngược về ô 0 và ô 1 mà không cấp phát lại!
    dq.push_back(5);
    dq.push_back(6);
    assert_eq!(dq.capacity(), 4);

    let (front_slice, back_slice) = dq.as_slices();
    println!("Trước khi phẳng hóa -> front={front_slice:?}, back={back_slice:?}");
    assert!(!back_slice.is_empty());
    assert_eq!(front_slice, &[3, 4]);
    assert_eq!(back_slice, &[5, 6]);

    // Xoay về một lát cắt liên tục duy nhất để sắp xếp đảo chiều
    let contiguous = dq.make_contiguous();
    contiguous.reverse();
    assert_eq!(dq.as_slices(), (&[6, 5, 4, 3][..], &[][..]));
    println!("Sau make_contiguous + reverse -> {:?}", dq.as_slices());
}
```

### Thí nghiệm 3: Ngăn xếp chẩn đoán ngoặc UTF-8 và Máy tính RPN an toàn tràn số

```rust
fn check_brackets(s: &str) -> Result<(), (char, usize)> {
    let mut stack: Vec<(char, usize)> = Vec::new();
    for (idx, ch) in s.chars().enumerate() {
        match ch {
            '(' | '[' | '{' => stack.push((ch, idx)),
            ')' | ']' | '}' => {
                let want = match ch {
                    ')' => '(',
                    ']' => '[',
                    _ => '{',
                };
                match stack.pop() {
                    Some((open, _)) if open == want => {}
                    _ => return Err((ch, idx)),
                }
            }
            _ => {}
        }
    }
    if let Some((open, idx)) = stack.pop() {
        return Err((open, idx));
    }
    Ok(())
}

fn eval_postfix(tokens: &[&str]) -> Option<i64> {
    let mut stack: Vec<i64> = Vec::new();
    for &tok in tokens {
        match tok {
            "+" | "-" | "*" | "/" => {
                let rhs = stack.pop()?; // Lấy phần tử đỉnh -> toán hạng PHẢI!
                let lhs = stack.pop()?; // Lấy phần tử kế -> toán hạng TRÁI!
                let res = match tok {
                    "+" => lhs.checked_add(rhs)?,
                    "-" => lhs.checked_sub(rhs)?,
                    "*" => lhs.checked_mul(rhs)?,
                    "/" => lhs.checked_div(rhs)?,
                    _ => unreachable!(),
                };
                stack.push(res);
            }
            num => stack.push(num.parse::<i64>().ok()?),
        }
    }
    (stack.len() == 1).then(|| stack[0])
}

fn main() {
    assert_eq!(check_brackets("Khối { [ (1 + 2) ] }"), Ok(()));
    assert_eq!(check_brackets("Mở ( nhưng ] sai"), Err((']', 11)));

    // Biểu thức: ((15 - 5) / 2) * 4 = 20
    let val = eval_postfix(&["15", "5", "-", "2", "/", "4", "*"]);
    assert_eq!(val, Some(20));
    // Chia cho 0 trả None an toàn thay vì panic!
    assert_eq!(eval_postfix(&["10", "0", "/"]), None);
    println!("Thí nghiệm 3 thành công: val={val:?}");
}
```

### Thí nghiệm 4: Đối chiếu Cửa sổ trượt Đơn điệu $O(N)$ với Thuật toán Vét cạn $O(N \cdot K)$

```rust
use std::collections::VecDeque;

fn max_window_naive(nums: &[i32], k: usize) -> Vec<i32> {
    nums.windows(k).map(|w| *w.iter().max().unwrap()).collect()
}

fn max_window_deque(nums: &[i32], k: usize) -> Vec<i32> {
    let mut dq: VecDeque<usize> = VecDeque::with_capacity(k);
    let mut out = Vec::with_capacity(nums.len().saturating_sub(k) + 1);
    for (i, &x) in nums.iter().enumerate() {
        while dq.front().is_some_and(|&front_i| front_i + k <= i) {
            dq.pop_front();
        }
        while dq.back().is_some_and(|&back_i| nums[back_i] <= x) {
            dq.pop_back();
        }
        dq.push_back(i);
        if i + 1 >= k {
            out.push(nums[*dq.front().unwrap()]);
        }
    }
    out
}

fn main() {
    let samples = [4, 2, 12, 3, -1, 8, 8, 1, 15, 7];
    for k in 1..=samples.len() {
        let fast = max_window_deque(&samples, k);
        let oracle = max_window_naive(&samples, k);
        assert_eq!(fast, oracle, "sai lệch tại k={k}");
    }
    println!("Thí nghiệm 4 thành công: O(N) Monotonic Deque khớp 100% với lời giải tham chiếu.");
}
```

### Thí nghiệm 5: `BinaryHeap` Max-Heap, Min-Heap (`Reverse`) & Công bằng FIFO khi Đồng hạng

```rust
use std::cmp::{Ordering, Reverse};
use std::collections::BinaryHeap;

#[derive(Debug, PartialEq, Eq)]
struct Incident {
    severity: u8,
    arrival_seq: u64,
    code: &'static str,
}

impl Ord for Incident {
    fn cmp(&self, other: &Self) -> Ordering {
        self.severity
            .cmp(&other.severity)
            .then_with(|| other.arrival_seq.cmp(&self.arrival_seq))
    }
}

impl PartialOrd for Incident {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

fn main() {
    // 1. Min-Heap bằng std::cmp::Reverse
    let mut deadlines = BinaryHeap::from([Reverse(30_u32), Reverse(10), Reverse(20)]);
    assert_eq!(deadlines.pop(), Some(Reverse(10)));
    assert_eq!(deadlines.pop(), Some(Reverse(20)));

    // 2. Priority Queue có giữ công bằng FIFO cho các sự cố cùng mức độ
    let mut triage = BinaryHeap::new();
    triage.push(Incident { severity: 5, arrival_seq: 1, code: "INC-A" });
    triage.push(Incident { severity: 9, arrival_seq: 2, code: "CRIT-1" });
    triage.push(Incident { severity: 9, arrival_seq: 3, code: "CRIT-2" });
    triage.push(Incident { severity: 5, arrival_seq: 4, code: "INC-B" });

    let order: Vec<&str> = std::iter::from_fn(|| triage.pop().map(|i| i.code)).collect();
    assert_eq!(order, vec!["CRIT-1", "CRIT-2", "INC-A", "INC-B"]);
    println!("Thí nghiệm 5 thành công: Thứ tự xử lý ưu tiên + FIFO = {order:?}");
}
```

> **Mã nguồn chuẩn thực hành đầy đủ (`code/ch28/src/main.rs`)**: Cài đặt hoàn chỉnh năm phân hệ gắn kết bằng 100% Safe Rust (`#![forbid(unsafe_code)]`, `0` cảnh báo, `0` `#[allow(dead_code)]`) cùng **26 unit tests** tất định chạy hoàn toàn ngoại tuyến.

### Giải phẫu Kiến trúc Crate `ch28` & Bất biến Kỹ thuật

Để nối liền trực tiếp lý thuyết với mã nguồn sản xuất, crate `code/ch28/src/main.rs` được tổ chức thành năm tầng tách bạch rõ ràng trách nhiệm và bất biến kiểm chứng:

1. **Tầng Ngăn xếp Chẩn đoán & Máy tính RPN (`validate_brackets`, `is_balanced_brackets`, `eval_rpn`)**:
   - `validate_brackets` giữ nguyên hàm đơn giản `is_balanced_brackets(expr: &str) -> bool` làm mặt tiền tương thích ngược, đồng thời cung cấp kiểu lỗi có cấu trúc `BracketError` chứa cả chỉ số ký tự Unicode (`char_index`) và độ dời byte (`byte_offset`).
   - `eval_rpn` bảo vệ mọi phép toán số học trên `Vec<i64>` bằng `checked_add`/`sub`/`mul`/`div`, chặn triệt để cả chia cho `0`, tràn số học `i64::MAX + 1`, thiếu toán hạng (`StackUnderflow`), lẫn dư thừa toán hạng ở cuối biểu thức (`TrailingOperands`).
2. **Tầng Vòng đệm tròn Hữu hạn Safe Rust (`BoundedRingQueue<T>`)**:
   - Cài đặt trên mảng sở hữu cố định `Box<[Option<T>]>` kết hợp hai chỉ số `head` và `len`. Không dùng `unsafe`, không đòi hỏi `T: Clone` hay `T: Default`, và loại bỏ trạng thái vô nghĩa ngay từ hàm tạo `new(capacity)` bằng cách từ chối sức chứa `0`.
   - Hỗ trợ đầy đủ cả hai mặt hợp đồng sản xuất: chặn cứng khi đầy (`push_back` -> `Err(RingError::QueueFull)`) để truyền áp lực ngược, và ghi đè xoay vòng có trả về phần tử bị đẩy ra (`push_back_overwrite` -> `Option<T>`), kèm hai đầu `push_front`/`pop_back` và phương thức quan sát trạng thái quấn vòng `is_wrapped()` / `slice_lengths()`.
3. **Tầng Hàng đợi Đơn hàng Thực chiến trên `VecDeque<Order>` (`Order`, `OrderQueue`)**:
   - Đóng gói `VecDeque<Order>` kèm trần sức chứa tùy chọn `max_pending: Option<usize>`. Giữ trọn bộ API kinh điển (`add_order`, `add_vip_order`, `process_next_order`, `peek_next_order`, `pending_count`) đồng thời bổ sung cổng kiểm chứng `Order::validated`, `try_add_order`, `try_add_vip_order`, `drain_batch(max_items)` rút hàng theo lô không cấp phát thừa và `is_wrapped_in_memory()` soi trực tiếp trạng thái `as_slices()` của `VecDeque` chuẩn.
4. **Tầng Hàng đợi Hai đầu Đơn điệu (`sliding_window_max`)**:
   - Dùng `VecDeque<usize>` duy trì dãy chỉ số có giá trị giảm dần nghiêm ngặt để tính đỉnh mọi cửa sổ trượt độ dài `window` trong đúng $O(N)$ thời gian và $O(\text{window})$ bộ nhớ phụ, kèm lớp lỗi `WindowError` kiểm soát `window == 0` và `window > values.len()`.
5. **Tầng Điều phối Ưu tiên Giữ FIFO (`DispatchJob`, `DispatchScheduler`)**:
   - Kết hợp `BinaryHeap<DispatchJob>` với bộ đếm tuần tự đơn điệu `next_seq: u64` bên trong phép cài `Ord`, bảo đảm mọi tác vụ có `priority` cao hơn chạy trước trong $O(\log N)$, còn các tác vụ đồng hạng luôn giữ đúng thứ tự FIFO ban đầu mà không bị xáo trộn bởi cấu trúc cây đống.

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Dưới đây là 5 mã lỗi biên dịch phổ biến nhất khi thao tác với Ngăn xếp, Hàng đợi hai đầu `VecDeque` và Hàng đợi ưu tiên `BinaryHeap` trong Rust 2024:

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **E0596** | `cannot borrow 'q_immut' as mutable, as it is not declared as mutable` | Gọi `.push()`, `.push_back()`, `.pop_front()` trên biến khai báo bất biến không có `mut`. | Khai báo biến bằng `let mut q = VecDeque::new();`. |
| **E0308** | `mismatched types: expected 'char', found 'Option<char>'` | Gán thẳng kết quả `stack.pop()` hoặc `queue.pop_front()` vào biến kiểu `T` mà quên xử lý trường hợp rỗng (`Option<T>`). | Xử lý an toàn bằng `match`, `if let Some(x)`, `while let Some(x)` hoặc `?`. |
| **E0502** | `cannot borrow 'q' as mutable because it is also borrowed as immutable` | Đang giữ tham chiếu mượn đọc `let first = q.front();` rồi gọi `q.push_back(...)` trong khi `first` còn được dùng phía sau. | Kết thúc việc dùng `first` trước khi ghi, hoặc sao chép/clone phần tử (`.copied()` / `.cloned()`). |
| **E0432** | `unresolved import 'std::collections::Queue'` | Nhập nhầm tên kiểu không tồn tại; thư viện chuẩn Rust không có `Queue` mà dùng `VecDeque`. | Đổi thành `use std::collections::VecDeque;`. |
| **E0277** | `the trait bound 'Task: Ord' is not satisfied` | Đẩy một `struct` hoặc `f64` chưa cài đặt `Ord + Eq` vào `BinaryHeap<T>`. | Bổ sung `#[derive(PartialEq, Eq, PartialOrd, Ord)]` (hoặc cài `Ord` thủ công như `DispatchJob`), tránh đưa trực tiếp `f64` có `NaN`. |

### Chẩn đoán Thực tế từ `rustc` Khi Vi phạm Quy tắc Mượn & Kiểu trên `VecDeque` (`E0596`, `E0502`, `E0308`)

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (dùng `rust,ignore` để minh họa):
use std::collections::VecDeque;

pub fn demo_borrow_errors() {
    let q_immut = VecDeque::from([10, 20]);
    q_immut.push_back(30); // E0596: thiếu `mut` trên binding!

    let mut q = VecDeque::from([1, 2, 3]);
    let first = q.front();
    q.push_back(4);        // E0502: sửa `q` khi `first` vẫn đang mượn vào vùng Heap!
    println!("{first:?}");
}
```

Đầu ra chẩn đoán thực tế từ trình biên dịch `rustc --edition 2024`:

```text
error[E0596]: cannot borrow `q_immut` as mutable, as it is not declared as mutable
 --> src/lib.rs:5:5
  |
5 |     q_immut.push_back(30); // E0596
  |     ^^^^^^^ cannot borrow as mutable
  |
help: consider changing this to be mutable
  |
4 |     let mut q_immut = VecDeque::from([10, 20]);
  |         +++

error[E0502]: cannot borrow `q` as mutable because it is also borrowed as immutable
 --> src/lib.rs:9:5
  |
 8 |     let first = q.front();
   |                 - immutable borrow occurs here
 9 |     q.push_back(4); // E0502
   |     ^^^^^^^^^^^^^^ mutable borrow occurs here
10 |     println!("{first:?}");
   |                ----- immutable borrow later used here
```

Nếu bạn bỏ `let ch: char = stack.pop();`, trình biên dịch lại chặn ngay ở pha kiểm tra kiểu trước khi sang pha kiểm tra mượn:

```text
error[E0308]: mismatched types
 --> src/main.rs:8:20
  |
8 |     let ch: char = stack.pop(); // E0308
  |             ----   ^^^^^^^^^^^ expected `char`, found `Option<char>`
  |             |
  |             expected due to this
  |
  = note: expected type `char`
             found enum `Option<char>`
```

Chú ý trình tự kiểm tra hai pha của `rustc`: trình biên dịch giải quyết hết các lỗi cú pháp, nhập module (`E0432`), sai kiểu (`E0308`) và thiếu trait (`E0277`) trước, rồi mới chạy *Borrow Checker* để báo `E0596` và `E0502`. Khi thấy một lỗi `E0502` quanh `VecDeque`, hãy nhìn chính xác ba dòng chỉ điểm của trình biên dịch: nơi mượn bất biến sinh ra (`q.front()`), nơi mượn khả biến xung đột (`q.push_back()`), và dòng cuối cùng sử dụng tham chiếu đọc — chỉ cần cắt ngắn vòng đời của tham chiếu đọc trước dòng ghi là lỗi biến mất ngay lập tức.

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ
1. **LIFO vs FIFO vs Hai đầu**: Ngăn xếp (`Vec<T>`) lấy phần tử mới nhất ra trước theo LIFO; Hàng đợi (`VecDeque<T>`) lấy phần tử cũ nhất ra trước theo FIFO và hỗ trợ thêm/bớt ở cả hai đầu trong $O(1)$.
2. **Tuyệt đối tránh `Vec::remove(0)` làm Hàng đợi**: Dời toàn bộ mảng ở mỗi lần rút tạo chi phí $O(N^2)$ đánh sập CPU khi tồn đọng hàng chờ; `VecDeque` giữ nguyên dữ liệu trên Heap và chỉ cập nhật cặp chỉ số `head` / `len` (`32` byte trên Stack).
3. **Quan sát & Làm phẳng Vòng đệm**: Dùng `as_slices()` để đọc hai phân đoạn quấn vòng với `0` byte sao chép; chỉ gọi `make_contiguous()` khi thực sự cần một lát cắt liền kề duy nhất `&mut [T]`.
4. **Kiểm soát Tải bằng Giới hạn Sức chứa**: Hàng đợi sản xuất luôn cần giới hạn trần (`BoundedRingQueue` hoặc `OrderQueue::with_capacity_limit`) để phát tín hiệu áp lực ngược `Err` hoặc ghi đè vòng lặp có kiểm soát thay vì để RAM phình tới OOM.
5. **Bài toán Nâng cao với Deque & Heap**: Dùng `VecDeque` đơn điệu để giải cửa sổ trượt cực đại trong $O(N)$, dùng hai ngăn xếp (`inbox` / `outbox`) đạt FIFO khấu hao $O(1)$, và dùng `BinaryHeap` kết hợp `Reverse` cùng `sequence` để lập lịch ưu tiên có giữ công bằng đồng hạng.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Bộ chuyển đổi thập phân sang nhị phân bằng Ngăn xếp `to_binary`)**:
   Áp dụng nguyên lý LIFO của Ngăn xếp (`Vec<u32>`), viết hàm `pub fn to_binary(mut n: u32) -> String`:
   - Xử lý chuẩn xác trường hợp biên `n == 0` trả về `"0"`.
   - Liên tục chia `n` cho `2`, đẩy phần dư vào Ngăn xếp, sau đó rút lần lượt từ đỉnh ra để ghép thành chuỗi nhị phân chuẩn xác và đối chiếu bằng test với `format!("{n:b}")` cho mọi mốc biên tới `u32::MAX`.
2. **Bài tập 2 (Trung bình — Bộ đệm bàn phím sức chứa cố định `KeyBuffer`)**:
   Xây dựng cấu trúc `KeyBuffer` sử dụng `VecDeque<char>` có sức chứa cố định `capacity`:
   - Phương thức `type_key(&mut self, c: char) -> Option<char>` chèn ký tự mới vào cuối; nếu bộ đệm đã đầy thì loại bỏ và **trả về** ký tự cũ nhất ở đầu hàng.
   - Xử lý an toàn cả trường hợp biên `capacity == 0` (không lưu giữ ký tự nào, trả ngay `Some(c)` mà không để bộ đệm phình vượt `0`) và kiểm thử tính bất biến độ dài không bao giờ vượt `capacity`.
3. **Bài tập 3 (Nâng cao — Hàng đợi `TwoStackQueue<T>` có `peek()`, `transfer_count()` & Chứng minh Khấu hao)**:
   Cài đặt cấu trúc `TwoStackQueue<T>` dùng hai ngăn xếp `inbox: Vec<T>` và `outbox: Vec<T>`:
   - Hỗ trợ `push(&mut self, x: T)`, `pop(&mut self) -> Option<T>`, `peek(&mut self) -> Option<&T>` (lưu ý lý do `peek` phải nhận `&mut self`!), `len(&self) -> usize`, `is_empty(&self) -> bool`, và `transfer_count(&self) -> usize` đếm tổng số lần phần tử được chuyển từ `inbox` sang `outbox`.
   - Viết unit test kiểm chứng thứ tự FIFO khi xen kẽ `push`, `peek`, `pop` và khẳng định sau khi đẩy và rút hết `N` phần tử, `transfer_count() == N`.

---

### Gợi ý & Lời giải

<details>
<summary><b>Bài tập 1 — Gợi ý</b></summary>

Chia liên tục cho `2` đẩy phần dư `n % 2` vào `Vec`. Các bit sinh ra theo thứ tự từ trọng số thấp nhất lên cao nhất (ngược chiều đọc), nên cơ chế LIFO khi `pop()` sẽ tự động đảo chúng về đúng chiều xuôi từ trái sang phải. Nhớ chặn `n == 0` trước vòng lặp `while n > 0`.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
/// Chuyển số nguyên không dấu 32-bit sang chuỗi nhị phân bằng Ngăn xếp LIFO.
pub fn to_binary(mut n: u32) -> String {
    if n == 0 {
        return "0".to_string();
    }

    let mut stack = Vec::with_capacity(32);
    while n > 0 {
        stack.push(n % 2);
        n /= 2;
    }

    let mut output = String::with_capacity(stack.len());
    while let Some(bit) = stack.pop() {
        output.push(if bit == 1 { '1' } else { '0' });
    }
    output
}

#[test]
fn to_binary_is_correct() {
    assert_eq!(to_binary(0), "0");
    assert_eq!(to_binary(1), "1");
    assert_eq!(to_binary(10), "1010");
    assert_eq!(to_binary(255), "11111111");
    for n in [0_u32, 1, 7, 64, 1000, u32::MAX] {
        assert_eq!(to_binary(n), format!("{n:b}"));
    }
}
```

Lý do chọn Ngăn xếp ở đây không phải vì nhanh hơn mọi cách khác, mà vì nó **mô hình hóa trung thực bản chất bài toán**: phép chia lấy dư sinh bit theo chiều ngược, và thao tác `pop()` của LIFO đảo ngược hoàn toàn trong $O(1)$ mỗi bit thay vì chèn đầu chuỗi `String::insert(0, ...)` vốn tốn $O(N^2)$.
</details>

<details>
<summary><b>Bài tập 2 — Gợi ý</b></summary>

Kiểm tra `if self.capacity == 0` ngay đầu `type_key` để trả về `Some(c)` (giữ bất biến `buf.len() <= capacity`). Khi `capacity > 0`, nếu `self.buf.len() == self.capacity` thì gọi `self.buf.pop_front()` rồi mới `self.buf.push_back(c)`.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
use std::collections::VecDeque;

/// Bộ đệm bàn phím sức chứa cố định: khi đầy, ký tự cũ nhất bị đẩy ra và trả lại cho nơi gọi.
pub struct KeyBuffer {
    buf: VecDeque<char>,
    capacity: usize,
}

impl KeyBuffer {
    pub fn new(capacity: usize) -> Self {
        Self {
            buf: VecDeque::with_capacity(capacity),
            capacity,
        }
    }

    /// Ghi nhận ký tự mới và trả về ký tự cũ nhất bị đẩy ra (nếu sức chứa đã đầy).
    pub fn type_key(&mut self, c: char) -> Option<char> {
        if self.capacity == 0 {
            return Some(c);
        }
        let evicted = if self.buf.len() == self.capacity {
            self.buf.pop_front()
        } else {
            None
        };
        self.buf.push_back(c);
        evicted
    }

    pub fn contents(&self) -> String {
        self.buf.iter().collect()
    }

    pub fn len(&self) -> usize {
        self.buf.len()
    }

    pub fn is_empty(&self) -> bool {
        self.buf.is_empty()
    }
}

#[test]
fn full_buffer_evicts_oldest() {
    let mut kb = KeyBuffer::new(10);
    for c in "abcdefghij".chars() {
        assert_eq!(kb.type_key(c), None);
    }
    assert_eq!(kb.contents(), "abcdefghij");
    assert_eq!(kb.type_key('k'), Some('a'));
    assert_eq!(kb.contents(), "bcdefghijk");
    assert_eq!(kb.len(), 10);

    // Trường hợp biên sức chứa 0: không lưu gì và trả ngay ký tự vừa gõ
    let mut zero_kb = KeyBuffer::new(0);
    assert_eq!(zero_kb.type_key('x'), Some('x'));
    assert!(zero_kb.is_empty());
}
```

Chi tiết thiết kế đáng chú ý: trả về `Option<char>` thay vì im lặng đánh rơi ký tự cũ cho phép tầng gọi ghi nhật ký hoàn tác (*Undo log*) hoặc đếm tỷ lệ mất mát dữ liệu khi bộ đệm tràn.
</details>

<details>
<summary><b>Bài tập 3 — Gợi ý</b></summary>

Tách một hàm nội bộ `flush_if_needed(&mut self)` chỉ chạy vòng lặp `while let Some(x) = self.inbox.pop()` khi `self.outbox.is_empty()`. Cả `pop(&mut self)` và `peek(&mut self)` đều gọi `self.flush_if_needed()` trước khi đọc/rút `self.outbox`.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
/// Hàng đợi FIFO dựng từ hai Ngăn xếp LIFO đạt chi phí khấu hao O(1).
pub struct TwoStackQueue<T> {
    inbox: Vec<T>,
    outbox: Vec<T>,
    transfers: usize,
}

impl<T> TwoStackQueue<T> {
    pub fn new() -> Self {
        Self {
            inbox: Vec::new(),
            outbox: Vec::new(),
            transfers: 0,
        }
    }

    pub fn push(&mut self, x: T) {
        self.inbox.push(x);
    }

    fn flush_if_needed(&mut self) {
        if self.outbox.is_empty() {
            while let Some(x) = self.inbox.pop() {
                self.outbox.push(x);
                self.transfers += 1;
            }
        }
    }

    pub fn pop(&mut self) -> Option<T> {
        self.flush_if_needed();
        self.outbox.pop()
    }

    /// Cần `&mut self` vì nếu `outbox` đang rỗng, phải dồn từ `inbox` sang mới xem được phần tử đầu!
    pub fn peek(&mut self) -> Option<&T> {
        self.flush_if_needed();
        self.outbox.last()
    }

    pub fn len(&self) -> usize {
        self.inbox.len() + self.outbox.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn transfer_count(&self) -> usize {
        self.transfers
    }
}

#[test]
fn two_stacks_preserve_fifo_and_amortized_transfer_bound() {
    let mut q = TwoStackQueue::new();
    q.push(1);
    q.push(2);
    q.push(3);
    assert_eq!(q.peek(), Some(&1));
    assert_eq!(q.pop(), Some(1));
    q.push(4);
    assert_eq!(q.peek(), Some(&2));
    assert_eq!(q.pop(), Some(2));
    assert_eq!(q.pop(), Some(3));
    assert_eq!(q.pop(), Some(4));
    assert_eq!(q.pop(), None);
    assert!(q.is_empty());
    // Mỗi phần tử chỉ đi qua cầu nối `inbox -> outbox` đúng 1 lần trong cả vòng đời!
    assert_eq!(q.transfer_count(), 4);
}
```

Điểm tinh tế ở chữ ký `peek(&mut self)` cho thấy rõ quy tắc mượn của Rust phản ánh đúng thực tế vận hành: vì hàm `peek` có thể kích hoạt thao tác dịch chuyển nội bộ từ `inbox` sang `outbox` ở lần đọc đầu tiên (*lazy flush*), nó **bắt buộc phải xin quyền mượn khả biến `&mut self`** dù về mặt logic chỉ trả về tham chiếu đọc `&T`.
</details>

---

## Tài liệu gốc & Đọc thêm

1. Thomas H. Cormen, Charles E. Leiserson, Ronald L. Rivest & Clifford Stein — *Introduction to Algorithms (CLRS)*, 4th ed. (MIT Press, 2022): Tiệm cận Big-O, Cấu trúc dữ liệu cơ bản, Bảng băm & Đồ thị.
2. Alexis Beingessner — *Learn Rust With Entirely Too Many Linked Lists* (<https://rust-unofficial.github.io/too-many-lists/>): sở hữu con trỏ thông minh `Box`, `Rc` và `RefCell`.
3. Rust Standard Library Docs — *`std::collections` (`VecDeque`, `BTreeMap`, `HashMap`)* (<https://doc.rust-lang.org/std/collections/>).
