# Chương 13: Lập trình hàm là gì? Bất biến, Minh bạch tham chiếu và Hàm toàn phần (Introduction to FP: Immutability, Referential Transparency & Total Functions)

## Giới thiệu & Mục tiêu học tập

Ngày 01 tháng 08 năm 2012, chỉ trong vòng `45` phút sau khi thị trường chứng khoán New York mở cửa, hệ thống giao dịch tự động của công ty **Knight Capital Group** phát đi hàng triệu lệnh mua bán sai lệch với tốc độ máy tính, gây khoản lỗ ròng **440 triệu USD** và đẩy doanh nghiệp này tới bờ vực sụp đổ. Báo cáo điều tra chính thức của Ủy ban Chứng khoán Hoa Kỳ (SEC) chỉ ra hai sai lầm kiến trúc mang tính chí mạng: một cờ cấu hình cũ mang tên *Power Peg* vẫn chia sẻ trạng thái biến đổi ngầm giữa các mô-đun dù lẽ ra phải ngừng hoạt động, khiến hàm xử lý lệnh đọc nhầm trạng thái toàn cục thay vì chỉ phụ thuộc vào tham số đầu vào; đồng thời thiếu cơ chế kiểm soát tính toàn phần ở ranh giới đầu vào để chặn luồng lệnh bất hợp lệ.

Ở chiều ngược lại, các sự cố hệ thống hiện đại thường bắt nguồn từ những **hàm bộ phận (*partial functions*) đội lốt hàm toàn phần**. Hãy nhớ lại hai thảm họa phần mềm bạn đã phân tích ở [Chương 03](./chuong_03.md) và [Chương 11](./chuong_11.md): tên lửa đẩy **Ariane 5** tự hủy sau `37` giây vì một phép ép kiểu số học tràn ngưỡng không được mô hình hóa ở kiểu trả về, còn mạng lưới **Cloudflare** ngày 18 tháng 11 năm 2025 gián đoạn diện rộng vì một lời gọi `.unwrap()` biến lỗi dữ liệu cấu hình có thể phục hồi thành `panic!` đánh sập tiến trình. Ngay cả trong ứng dụng tiếng Việt hằng ngày, chỉ một thao tác cắt chuỗi `&name[..4]` tưởng như vô hại cũng có thể đánh sập dịch vụ lúc nửa đêm nếu byte thứ `4` rơi đúng vào giữa ký tự Unicode đa byte như `'ổ'` hay `'ệ'`.

Kết nối nền tảng bộ nhớ ngăn xếp và vùng nhớ tự do ở [Chương 05](./chuong_05.md), quy tắc sở hữu ở [Chương 06](./chuong_06.md), nguyên lý độc quyền truy cập *Aliasing XOR Mutability* ở [Chương 07](./chuong_07.md), kiểu tùy chọn `Option<T>` ở [Chương 10](./chuong_10.md), xử lý lỗi `Result<T, E>` ở [Chương 11](./chuong_11.md) cùng giao ước `Trait` ở [Chương 12](./chuong_12.md), chương này mở đầu **Chủ đề 3: Lập trình hàm (Functional Programming — FP)**. Rust không phải ngôn ngữ thuần hàm như Haskell, nhưng Rust chắt lọc những nguyên lý thực dụng nhất của lập trình hàm và khóa chặt chúng vào phần cứng: **Bất biến mặc định (*Immutability*)**, **Minh bạch tham chiếu (*Referential Transparency*)**, **Hàm toàn phần (*Total Functions*)**, **Định hướng biểu thức (*Expression-Oriented*)**, và kiến trúc **Lõi Thuần Hàm / Vỏ Mệnh Lệnh**. Những nguyên lý này đặt nền móng trực tiếp cho phép ghép hàm ở [Chương 14](./chuong_14.md), closure ở [Chương 15](./chuong_15.md), đường ống `Iterator` song song ở [Chương 16](./chuong_16.md), luật đại số ở [Chương 18](./chuong_18.md) và mô hình hóa miền ở [Chương 20](./chuong_20.md). Bạn có thể tra cứu mọi thuật ngữ Việt–Anh chuẩn hóa tại [GLOSSARY.md](./GLOSSARY.md).

Mục tiêu học tập của chương này:
- Phân biệt lập trình mệnh lệnh thay đổi trạng thái với đường ống khai báo dữ liệu bất biến.
- Giải thích cơ chế hàm thuần túy, tính tất định và cách cô lập tác dụng phụ khỏi lõi nghiệp vụ.
- Vận dụng tính minh bạch tham chiếu để suy luận bằng đẳng thức và đánh giá hàm lúc biên dịch.
- Chuyển hóa hàm bộ phận dễ sập thành hàm toàn phần qua mở rộng đầu ra hoặc thu hẹp đầu vào.
- Thiết kế biểu thức trả giá trị kết hợp mô hình Lõi Thuần Hàm và Vỏ Mệnh Lệnh trong Rust 2024.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Để cảm nhận bản chất của ba trụ cột trong tiêu đề chương — **Bất biến**, **Minh bạch tham chiếu** và **Hàm toàn phần** — hãy đặt chúng lên bàn cân với ba tình huống thực tế quen thuộc nhất: tự nấu ăn thủ công so với dây chuyền lọc nước RO, cân hóa chất chuẩn xác so với cân bị trôi số, và chiếc máy bán hàng tự động không bao giờ kẹt nuốt tiền.

```text
┌─────────────────────────────────────────────────────────────────────────────────────────┐
│            HÌNH TƯỢNG ĐỜI SỐNG: MỆNH LỆNH VS ĐƯỜNG ỐNG, MINH BẠCH & TOÀN PHẦN           │
├─────────────────────────────┬──────────────────────────────┬────────────────────────────┤
│  CÁCH MỆNH LỆNH THỦ CÔNG    │   DÂY CHUYỀN LỌC NƯỚC RO     │  MÁY BÁN HÀNG TOÀN PHẦN    │
│  ("Tự xoay xở với 5 chiếc   │   (Đường ống FP & Bất biến)  │  (Option/Result vs Panic)  │
│   chảo và nồi dùng chung")  │                              │                            │
│                             │  [Nước thô đầu vào: &Slice]  │  Mọi đồng xu hợp lệ hay    │
│  1. Lấy thau nhôm, gán i=0  │       │ (Chỉ đọc R, nguyên)  │  lỗi đều có câu trả lời:   │
│  2. Sửa biến tổng trực tiếp │       ▼ [Lõi 1: Lọc thô]     │  • Đủ tiền -> Ok(Lon nước) │
│  3. Hai đầu bếp cùng nêm    │       ▼ [Lõi 2: Than hoạt]   │  • Hết hàng -> Err(OutOf)  │
│     vào một nồi -> mặn chát │       ▼ [Lõi 3: Màng RO]     │  • Chặn đồng giả ngay cửa  │
│     (Side-Effect / Race!)   │       ▼                      │    nhận xu (Input Narrow)  │
│  4. Quên tắt bếp -> cháy!   │  [Ly nước tinh khiết mới]    │  KHÔNG BAO GIỜ chập mạch   │
│     (Lỗi trạng thái ngầm)   │  • Nguồn đầu vào không bẩn   │  nổ cầu dao giữa phố!      │
└─────────────────────────────┴──────────────────────────────┴────────────────────────────┘
```

- **Tự nêm chung một nồi canh (Mệnh lệnh & Khả biến tự do) so với Dây chuyền lọc nước RO (Đường ống Bất biến)**: Khi ba đầu bếp cùng cầm muôi nêm trực tiếp vào một nồi súp đặt giữa bếp, chỉ cần một người quên báo cho người kia biết mình đã cho muối, cả nồi súp bị hỏng mà không ai truy vết được lỗi xảy ra ở bước nào. Trong lập trình mệnh lệnh, các biến toàn cục và tham chiếu sửa đổi chia sẻ chính là cái nồi súp dùng chung đó. Ngược lại, trong dây chuyền lọc nước RO, nguồn nước giếng khoan ban đầu đi qua Lõi lọc thô, tới Lõi than hoạt tính, rồi qua Màng thẩm thấu để cho ra một ly nước tinh khiết mới ở đầu vòi. Mỗi lõi lọc thực hiện đúng một phép biến đổi khép kín, không làm nhiễm bẩn bể nước gốc và cũng không phụ thuộc vào việc bể nước hôm nay được đặt ở phòng nào.
- **Công thức hóa học chuẩn xác (Minh bạch tham chiếu) so với chiếc cân lò xo trôi số (Tác dụng phụ)**: Nếu công thức pha dung dịch chuẩn quy định rằng `100` gam đường hòa trong `1000` mililít nước ở nhiệt độ phòng luôn cho nồng độ `C`, bạn có quyền tính sẵn giá trị `C` đó một lần rồi ghi thẳng lên nhãn bình mà không cần thực hiện lại thí nghiệm mỗi khi nhắc tới nồng độ ấy. Khả năng thay thế phép tính bằng chính kết quả của nó mà không làm thay đổi hiện thực hóa học gọi là **tính minh bạch tham chiếu**. Trái lại, nếu chiếc cân của bạn bị lệch kim thêm `5` gam sau mỗi lần đặt vật lên đĩa, hai lần cân liên tiếp cùng một quả táo lại cho hai con số khác nhau; bạn không bao giờ dám thay thế hai lần cân bằng giá trị của một lần cân nhân đôi.
- **Máy bán hàng tự động chuẩn mực (Hàm toàn phần) so với máy hỏng cầu dao (Hàm bộ phận)**: Trên mặt chiếc máy bán hàng có ghi bảng hướng dẫn: "Nhận mọi tờ tiền `10.000` đến `50.000` đồng và trả về đồ uống". Nếu bạn đút vào một tờ tiền nhàu nát hoặc chọn món đã hết hàng mà cả cỗ máy lập tức tắt ngúm nguồn điện rồi bốc khói, đó là chiếc máy nói dối về giao ước — tương đương một hàm bộ phận ném `panic!`. Để biến nó thành chiếc máy toàn phần trung thực, kỹ sư chỉ có đúng hai giải pháp: hoặc **mở rộng khay trả kết quả** để nhả ra biên lai từ chối rõ ràng (`Result::Err`), hoặc **thu hẹp khe nhét xu về mặt cơ học** sao cho đồng xu sai kích cỡ về mặt vật lý không thể lọt vào bên trong đường ray được ngay từ đầu.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Lập trình Mệnh lệnh vs Lập trình Khai báo & Cơ chế Tối ưu Hóa Trình biên dịch

Trong phong cách lập trình mệnh lệnh truyền thống kế thừa từ C, Java hay Python cơ bản, người lập trình tự đóng vai bộ điều khiển vi mô ra lệnh cho CPU từng thao tác đọc-sửa-ghi trên thanh ghi và ô nhớ theo trình tự thời gian. Hãy đối chiếu hai cách giải quyết cùng một bài toán nghiệp vụ trong `code/ch13/src/main.rs`: tính tổng doanh thu và trích xuất tên các mặt hàng đã thanh toán có thành tiền từ `MIN_LINE_TOTAL` (`50_000` đồng) trở lên.

Ở hướng tiếp cận mệnh lệnh, bạn khai báo hai biến tích lũy mang cờ `mut`, tự viết vòng lặp duyệt từng phần tử hoặc thậm chí tự quản lý biến đếm chỉ số `i`, lồng nhiều tầng `if`, và tự đẩy phần tử vào mảng kết quả. Cách viết này buộc cả lập trình viên lẫn trình biên dịch phải đối mặt với ba chi phí ẩn:

1. **Gánh nặng theo dõi trạng thái khả biến trong trí nhớ con người**: Với mỗi biến `mut` tồn tại trong phạm vi vòng lặp, người đọc mã nguồn phải tự mô phỏng trong đầu bảng biến thiên giá trị qua từng vòng lặp: liệu biến tổng đã được reset chưa, điều kiện biên `i < len` hay `i <= len` có bị lệch một đơn vị (*off-by-one*), và thứ tự cập nhật hai biến tích lũy có khớp nhau trên mọi nhánh rẽ hay không.
2. **Chi phí kiểm tra biên mảng (*Bounds Checking*) ở tầng mã máy**: Khi bạn viết vòng lặp theo chỉ số kiểu `for i in 0..list.len()` rồi truy xuất `list[i]`, nếu trình tối ưu hóa không chứng minh được hoàn toàn quan hệ giữa `i` và `list.len()` trong các vòng lặp có điều kiện phức tạp, `rustc` buộc phải chèn lệnh so sánh `cmp i, len` và rẽ nhánh `panic` trước mỗi lần đọc bộ nhớ nhằm giữ an toàn bộ nhớ. Ngược lại, khi duyệt qua bộ lặp `.iter()`, con trỏ nội bộ luôn di chuyển đúng từ đầu đến cuối lát cắt liên tục nên trình biên dịch loại bỏ hoàn toàn phép kiểm tra biên dư thừa.
3. **Bẫy cấp phát bộ nhớ trung gian ở các ngôn ngữ khác so với *Loop Fusion* của Rust**: Nhiều kỹ sư xuất thân từ Python hay JavaScript e ngại phong cách khai báo chuỗi `.iter().filter(...).map(...).sum()` vì trong Python hoặc JavaScript kiểu mảng (`list.filter(...).map(...)`), mỗi bước lại cấp phát một mảng tạm thời mới trên Heap và duyệt lại toàn bộ dữ liệu từ đầu. Trong Rust 2024, các bộ điều hợp `.filter()` và `.map()` hoạt động theo cơ chế **đánh giá lười biếng (*lazy evaluation*)** và **đơn hình hóa (*monomorphization*)** từ [Chương 12](./chuong_12.md): toàn bộ đường ống được bộ tối ưu hóa **LLVM** hợp nhất (*loop fusion*) thành **duy nhất một vòng lặp mã máy phẳng** không hề tạo bất kỳ `Vec` trung gian nào, đạt tốc độ ngang ngửa hoặc nhanh hơn vòng lặp mệnh lệnh viết tay (bạn sẽ mổ xẻ cơ chế này đến từng thanh ghi ở [Chương 16](./chuong_16.md)).

Điều đáng chú ý nữa nằm ở sự nhất quán giữa hai nhánh tính tổng doanh thu và trích xuất tên mặt hàng: trong mô hình mệnh lệnh, chỉ cần một lập trình viên thêm điều kiện kiểm tra mới ở nhánh cộng tiền nhưng quên sửa nhánh gom tên (hoặc ngược lại khi bảo trì tách vòng lặp), hai kết quả lập tức lệch nhau. Với mô hình khai báo dùng chung hàm thuần túy `subtotal(item)`, mỗi bước chuyển đổi trên đường ống là một mệnh đề độc lập, dễ đọc từ trên xuống dưới đúng theo dòng chảy dữ liệu, và không để lộ bất kỳ biến `mut` nào ra tầng logic nghiệp vụ.

---

### 2. Tính Bất biến Mặc định (`let`), *Aliasing XOR Mutability* & Dấu vết Quyền *Aquascope*

Phần lớn ngôn ngữ lập trình phổ biến hiện nay — như C, C++, Python, Java hay Go — chọn **khả biến làm mặc định**: mọi biến cục bộ đều có thể bị gán đè bất kỳ lúc nào trừ khi lập trình viên tự ghi nhớ gắn thêm `const` hoặc `final`. Trong các dự án nhỏ dưới vài trăm dòng, sự tự do ấy tạo cảm giác viết mã nhanh; nhưng trong hệ thống nhiều trăm nghìn dòng có hàng chục kỹ sư cùng bảo trì, việc một hàm nhận tham chiếu rồi âm thầm sửa trường dữ liệu bên trong là nguồn gốc phổ biến nhất của lỗi logic khó tái hiện.

**Rust 2024 đảo ngược mặc định đó**: mọi khai báo `let` đều **bất biến (*immutable*)** ngay từ giây phút ra đời. Muốn thay đổi nội dung một biến hoặc muốn lấy tham chiếu sửa đổi, bạn phải gắn tường minh từ khóa `mut` (ở biến khai báo) và `&mut` (ở kiểu tham số hàm). Cơ chế này không chỉ đóng vai trò một tấm biển cảnh báo thị giác cho người đọc mã; nó nối thẳng vào nguyên lý lõi **Độc quyền truy cập (*Aliasing XOR Mutability*)** của Trình kiểm tra mượn (*Borrow Checker*) từ [Chương 07](./chuong_07.md).

Hãy theo dõi dấu vết quyền truy cập **Aquascope (`R` Read / `W` Write / `O` Own)** và trạng thái bộ nhớ Stack/Heap khi truyền một giỏ hàng `cart: Vec<Item>` vào hai đường đi khác nhau: đường ống khai báo thuần túy `&[Item]` và một thao tác *Shadowing* chuyển đổi dữ liệu trên Stack:

```text
BẢNG VẾT QUYỀN AQUASCOPE (R / W / O) & BỘ NHỚ STACK / HEAP TRONG ĐƯỜNG ỐNG BẤT BIẾN

[A] GỌI ĐƯỜNG ỐNG KHAI BÁO: `let report = build_invoice_report(&cart, discount, 50_000)?;`
    Dòng lệnh                               │ Quyền `cart`  │ Quyền `list: &[Item]` │ Bộ nhớ Heap
    ────────────────────────────────────────┼───────────────┼───────────────────────┼─────────────────────────
    let cart = sample_cart();               │   R   W   O   │ (chưa tồn tại)        │ [0xA00]: 4 Item gốc
    Gọi build_invoice_report(&cart, ...)    │   R   -   -   │   R   -   O (fat ptr) │ [0xA00]: CHỈ ĐỌC (bất khả xâm phạm!)
      └─ Bên trong try_fold: `item: &Item`  │   R   -   -   │   `item` chỉ có `R`   │ Không thể sửa `item.is_paid`!
      └─ Gom `qualifying_names: Vec<String>`│   R   -   -   │   Cấp vùng mới riêng  │ [0xB40]: Vec kết quả mới
    Trả về `Ok(report)` -> hết mượn `&cart` │   R   W   O   │ (giải phóng frame)    │ [0xA00] NGUYÊN VẸN 100%!
                                            │               │                       │ [0xB40] thuộc `report`

[B] PHÂN BIỆT `let mut` (Sửa tại chỗ cùng Slot) VS `Shadowing` (Đóng băng Slot cũ, tạo Slot mới):
    1) `let mut total = 45_000; total += 15_000;`
       Stack [Slot #1: u64] ──► ghi đè trực tiếp 45_000 -> 60_000 (cùng ô nhớ, bắt buộc cùng kiểu u64)
    2) `let raw = " 90000 "; let raw = raw.trim().parse::<u64>()?;`
       Stack [Slot #1: &str (16B)] ──► bị ẩn đi, KHÔNG BAO GIỜ bị sửa!
       Stack [Slot #2: u64   (8B)] ──► ô nhớ MỚI, ĐỔI ĐƯỢC KIỂU, và TIẾP TỤC BẤT BIẾN (`let`)!
```

Sơ đồ trên làm sáng tỏ **hai hiểu lầm kinh điển** về tính bất biến trong lập trình hàm:

- **Hiểu lầm 1: "Bất biến nghĩa là phải sao chép toàn bộ cấu trúc dữ liệu mỗi khi xử lý"**. Thực tế hoàn toàn ngược lại! Nhờ quy tắc *Aliasing XOR Mutability*, khi `build_invoice_report(&cart, ...)` mượn đọc bất biến `&[Item]`, cả `Vec<Item>` lẫn từng chuỗi `sku` và `product_name` bên trong **không hề bị sao chép** lúc đưa vào hàm: trình biên dịch bảo chứng bằng toán học rằng không ai có quyền `W` (Write) lên vùng nhớ `[0xA00]` trong suốt thời gian đường ống đang chạy, nên truyền tham chiếu đọc là an toàn tuyệt đối với chi phí `16` byte cho con trỏ béo `&[Item]`. Bạn chỉ sao chép duy nhất tên của những mặt hàng thỏa mãn bộ lọc để trả về một kết quả độc lập mới.
- **Hiểu lầm 2: "Hàm thuần túy không bao giờ được dùng biến `let mut` ở bên trong thân hàm"**. Đây là điểm phân biệt tinh tế giữa **khả biến quan sát được từ bên ngoài (*observable mutation*)** và **khả biến cục bộ bị cô lập (*scoped local mutation*)**. Bên trong `build_invoice_report`, biến tích lũy `state` của `try_fold` có `let mut` để tăng bộ đếm `state.paid += 1` và đẩy chuỗi vào `state.names.push(...)` ngay tại chỗ trên Heap — tránh phải tái tạo cả một `Vec` mới sau mỗi bước lặp với chi phí $O(n^2)$! Tuy nhiên, `state` sinh ra và thuộc sở hữu độc quyền bên trong thân hàm, không tham chiếu nào tới vùng nhớ bên ngoài bị ghi đè, và đầu vào `&[Item]` vẫn nguyên vẹn 100%. Dưới góc nhìn của người gọi lẫn mọi định lý toán học, `build_invoice_report` là **hàm thuần túy và bất biến 100%**! Thậm chí thiết kế kết hợp *bất biến ở giao diện ngoài* + *biến đổi cục bộ sở hữu độc quyền bên trong* chính là bí quyết giúp Rust đạt cả tính đúng đắn của lập trình hàm lẫn tốc độ phần cứng ngang C.

---

### 3. Hàm Thuần túy (*Pure Functions*), Tác dụng phụ (*Side Effects*) & Lợi ích Hệ thống

Trong khoa học máy tính, khái niệm **Hàm thuần túy (*Pure Function*)** không phải một quy ước phong cách viết mã đẹp, mà là một **định nghĩa hình thức** đòi hỏi thỏa mãn đồng thời đúng hai điều kiện khắt khe:

1. **Tính tất định (*Determinism*)**: Giá trị trả về của hàm **chỉ phụ thuộc duy nhất vào các tham số đầu vào được truyền tường minh**. Bất kể bạn gọi `subtotal(&item)` vào 8 giờ sáng thứ Hai hay 2 giờ khuya thứ Bảy, gọi trên một luồng hay trên `16` luồng đồng thời, gọi lần đầu hay lần thứ một triệu, với cùng đầu vào `item`, hàm luôn luôn trả về một kết quả giống hệt nhau.
2. **Không có tác dụng phụ quan sát được (*No Observable Side Effects*)**: Hàm không được làm thay đổi bất kỳ trạng thái nào tồn tại bên ngoài phạm vi cục bộ của chính nó sau khi hàm kết thúc. Cụ thể, hàm thuần túy không sửa biến toàn cục `static`, không ghi đè vào tham số mượn sửa `&mut`, không ghi hay đọc tệp trên đĩa, không gọi gói tin mạng, không sinh số ngẫu nhiên từ entropy hệ điều hành, và không in log ra `stdout` hay `stderr` bằng `println!`.

```text
SO SÁNH RÀNH MẠCH: HÀM THUẦN TÚY VS HÀM MANG TÁC DỤNG PHỤ NGẦM

[1] HÀM THUẦN TÚY (Pure Function)
    Input: (&[Item], DiscountPct) ──► [ Hộp xử lý cô lập: không đọc Clock, không Global, không I/O ] ──► Output: Result<InvoiceReport, BillingError>
    • Đặc tính: Mọi luồng đọc song song an toàn tuyệt đối (0 Mutex); Unit Test KHÔNG cần Mock Server hay File giả!

[2] HÀM KHÔNG THUẦN TÚY (Impure Function)
    Input: (&[Item]) ──► [ Đọc biến `static IS_HOLIDAY`, ghi log ra đĩa, sửa `&mut global_counter`, gọi `SystemTime::now()` ] ──► Output: ???
    • Hệ quả: Test hôm nay xanh nhưng ngày lễ đỏ; chạy 2 luồng sinh Data Race; không thể tái hiện lỗi khách hàng!
```

Tại sao ranh giới giữa hàm thuần túy và tác dụng phụ lại mang giá trị kinh tế trực tiếp trong kỹ nghệ hệ thống Rust?

- **Kiểm thử đơn vị với chi phí gần bằng không**: Để kiểm thử hàm `build_invoice_report` trong `code/ch13/src/main.rs`, bạn không cần dựng cơ sở dữ liệu giả, không cần *mock* đồng hồ hệ thống, không cần bắt luồng xuất `stdout`. Bạn chỉ việc tạo một `Vec<Item>` trên Stack, gọi hàm và `assert_eq!` lên cấu trúc `InvoiceReport` trả về; toàn bộ `24` bài kiểm thử chạy xong trong dưới `1` mili-giây với tính tái lập tuyệt đối.
- **Song song hóa tức thì không cần khóa `Mutex`**: Khi một đường ống xử lý dữ liệu chỉ dùng hàm thuần túy đọc từ `&[Item]` mà không có tác dụng phụ chia sẻ, mọi phần tử trong lát cắt đều độc lập với nhau hoàn toàn. Ở [Chương 16](./chuong_16.md), bạn sẽ thấy một phần thưởng cụ thể không ngôn ngữ mệnh lệnh nào dễ dàng có được: chỉ cần đổi một từ khóa từ `.iter()` sang `.par_iter()` (của thư viện `rayon`), đường ống lập tức chia tải lên toàn bộ các nhân CPU, và hệ thống kiểu `Send + Sync` của Rust bảo đảm **không tồn tại tranh chấp dữ liệu (*data race*)**.
- **Nhật ký sự kiện (*Event Sourcing*) và Khả năng kiểm toán (*Auditability*)**: Trong hệ thống tài chính ngân hàng hay bộ khung tác tử AI, thay vì sửa đè trực tiếp lên số dư hiện tại trong RAM, hàm thuần túy nhận trạng thái cũ và một sự kiện bất biến rồi trả về trạng thái mới cùng danh sách tác dụng phụ cần thực thi. Nhờ đó bạn lưu giữ được toàn bộ lịch sử biến đổi và có thể phát lại (*replay*) chính xác sự cố từ nhật ký WAL hay LSM-Tree như bạn sẽ cài đặt tại [Chương 34](./chuong_34.md) và [Chương 54](./chuong_54.md).

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Hãy đánh giá 4 hàm dưới đây và xác định chính xác hàm nào là **hàm thuần túy thực sự**, hàm nào **vi phạm tính thuần túy** cùng lý do cụ thể:

```rust,ignore
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

static INVOICE_SEQ: AtomicU64 = AtomicU64::new(1);

// Hàm A
fn sum_above_threshold(prices: &[u64], min: u64) -> u64 {
    let mut acc = 0_u64;
    for &p in prices {
        if p >= min {
            acc = acc.saturating_add(p);
        }
    }
    acc
}

// Hàm B
fn calc_with_trace(unit: u64, qty: u32) -> u64 {
    let res = unit.saturating_mul(qty as u64);
    println!("[DEBUG] subtotal = {res}");
    res
}

// Hàm C
fn next_invoice_number(prefix: &str) -> String {
    let seq = INVOICE_SEQ.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}-{seq}")
}

// Hàm D
fn deadline_passed(created: Instant) -> bool {
    created.elapsed().as_secs() > 30
}
```

- **Phân tích**:
  - **Hàm A (`sum_above_threshold`) LÀ HÀM THUẦN TÚY**: Dù bên trong có sử dụng biến `let mut acc`, biến này hoàn toàn cục bộ trên Stack của hàm và không thể quan sát từ bên ngoài. Hàm chỉ đọc lát cắt `&[u64]`, không tạo I/O, không đụng biến toàn cục và luôn cho cùng một kết quả với cùng `(prices, min)`.
  - **Hàm B (`calc_with_trace`) KHÔNG THUẦN TÚY**: Lệnh `println!` ghi dữ liệu ra luồng xuất chuẩn `stdout` (tác dụng phụ I/O lên hệ điều hành). Gọi hàm này `100` lần tạo ra `100` dòng xuất khác hẳn với việc thay biểu thức bằng giá trị kết quả.
  - **Hàm C (`next_invoice_number`) KHÔNG THUẦN TÚY**: Nó vừa đọc vừa sửa đổi trạng thái toàn cục `INVOICE_SEQ` (vi phạm cả hai tiêu chí: không tất định vì hai lần gọi liên tiếp cùng `"INV"` cho `"INV-1"` rồi `"INV-2"`, và gây tác dụng phụ lên bộ nhớ dùng chung).
  - **Hàm D (`deadline_passed`) KHÔNG THUẦN TÚY**: Phương thức `.elapsed()` đọc đồng hồ thời gian thực của hệ điều hành ngầm bên dưới (`Instant::now()`). Gọi cùng một tham số `created` tại hai thời điểm cách nhau `31` giây sẽ trả về `false` rồi `true`, phá vỡ tính tất định. (Cách biến Hàm D thành thuần túy là truyền thêm `now: Instant` tường minh vào tham số!)
</details>

---

### 4. Minh bạch Tham chiếu (*Referential Transparency*), Suy luận Đẳng thức, `const fn` & `#[must_use]`

Ở [Chương 14](./chuong_14.md), bạn sẽ thấy toàn bộ lý thuyết lập trình hàm đứng trên hai trụ cột: **Minh bạch tham chiếu** (chương này) và **Phép ghép hàm** (chương sau). Vậy minh bạch tham chiếu thực sự là gì?

> **Định nghĩa hình thức**: Một biểu thức $e$ được gọi là **minh bạch tham chiếu (*referentially transparent*)** nếu tại mọi vị trí trong chương trình, bạn có thể **thay thế biểu thức $e$ bằng chính giá trị kết quả $v$ của nó** (và ngược lại) mà hoàn toàn không làm thay đổi ngữ nghĩa quan sát được của chương trình.

Một hàm được gọi là *thuần túy* khi và chỉ khi mọi lời gọi hàm đó trên các đối số minh bạch tham chiếu đều tạo ra một biểu thức minh bạch tham chiếu. Hãy quan sát quá trình **Suy luận bằng Đẳng thức (*Equational Reasoning*)** trực tiếp trên hàm `subtotal` và `checked_subtotal` trong `code/ch13/src/main.rs`:

```rust
// Giả sử `item` là SP-01 (unit_price = 45_000, quantity = 2) -> subtotal(&item) == 90_000.
// Do `subtotal` là hàm thuần túy và minh bạch tham chiếu, 4 dòng dưới đây ĐỒNG NHẤT 100%:
let a = subtotal(&item) + subtotal(&item);
let b = { let x = subtotal(&item); x + x };
let c = 90_000 + 90_000;
let d = 180_000;
```

Tại sao tính chất tưởng như hiển nhiên ở đại số phổ thông này lại trở thành **vũ khí tối thượng của cả lập trình viên lẫn trình biên dịch**? Hãy theo dõi sơ đồ biến đổi qua ba tầng từ người lập trình tới phần cứng biên dịch:

```text
ĐƯỜNG ĐI CỦA TÍNH MINH BẠCH THAM CHIẾU TỪ MÃ NGUỒN TỚI MÃ MÁY

Mã nguồn Rust thuần túy: `checked_subtotal(45_000, 2)` + `subtotal(item) + subtotal(item)`
   │
   ├──► [1] Tầng Con người — Suy luận Bằng Đẳng thức (Equational Reasoning):
   │        • Tự do tách hàm dài thành hàm nhỏ, gộp 2 lời gọi thành 1 biến tạm `let x = ...`
   │        • Tự tin Memoization (lưu cache kết quả theo khóa đầu vào) mà không sợ sai lệch!
   │        • Hàm `normalize_name` còn đạt tính Lũy đẳng (Idempotence): f(f(x)) == f(x).
   │
   ├──► [2] Tầng Trình biên dịch `rustc` — Đánh giá Lúc Biên dịch (CTFE qua `const fn`):
   │        • `pub const COMPILETIME_SAMPLE_SUBTOTAL: Option<u64> = checked_subtotal(45_000, 2);`
   │        • Động cơ thông dịch MIR (Miri) tính ra `Some(90_000)` NGAY KHI BIÊN DỊCH!
   │        • Ghi thẳng hằng số vào phân vùng `.rodata` -> 0 xung nhịp CPU lúc chạy!
   │
   └──► [3] Tầng Tối ưu LLVM — CSE & LICM (Loại bỏ Biểu thức Con Chung & Đưa ra Khỏi Vòng lặp):
            • Khi `rustc` biết hàm thuần không đụng bộ nhớ ngoài (`readonly` / `readnone`),
              LLVM tự gộp `f(x) + f(x)` thành `let t = f(x); t * 2` và nhấc `f(cfg)` ra ngoài vòng lặp!
```

Ba cơ chế then chốt gắn chặt với tính minh bạch tham chiếu trong **Rust 2024**:

1. **`const fn` — Hợp đồng Thuần túy Khắt khe Lúc Biên dịch (*CTFE*)**: Khi bạn đánh dấu `pub const fn checked_subtotal(unit_price: u64, quantity: u32) -> Option<u64>`, trình biên dịch `rustc` cấp quyền gọi hàm đó trong ngữ cảnh hằng số (`const` hoặc `static`), tính sẵn kết quả ngay trên máy của người biên dịch và nhúng giá trị cuối cùng vào tệp nhị phân. Để bảo toàn tính minh bạch tham chiếu tuyệt đối, `const fn` **cấm tuyệt đối** mọi tác dụng phụ: không thể gọi `println!`, không đọc `Instant::now()`, không cấp phát I/O hệ điều hành, và mọi lời gọi hàm bên trong cũng phải là `const fn` (nếu vi phạm sẽ bị chặn ngay bằng mã lỗi **`E0015`**). Lưu ý nhỏ: một `const fn` vẫn được phép nhận tham số bất biến hoặc dùng `let mut` cục bộ bên trong thân hàm, và khi gọi ở lúc chạy với dữ liệu động thì nó vẫn chạy như một hàm bình thường tốc độ cao.
2. **`#[must_use]` — Cảnh báo Bỏ rơi Giá trị Hàm Thuần túy**: Hãy tự hỏi điều gì xảy ra nếu bạn viết một dòng `apply_discount_exact(165_000, discount);` kết thúc bằng dấu chấm phẩy mà **không gán kết quả cho bất kỳ biến nào**? Vì hàm thuần túy không sửa đầu vào và không gây tác dụng phụ ra ngoài, việc vứt bỏ kết quả trả về của nó đồng nghĩa với một đoạn mã hoàn toàn vô nghĩa — gần như chắc chắn là lỗi do lập trình viên nhầm lẫn kiểu hàm sửa tại chỗ (`item.apply_discount(10)`) với hàm thuần túy trả giá trị mới! Thuộc tính **`#[must_use]`** ép `rustc` phát cảnh báo ngay tại thời điểm biên dịch bất cứ khi nào giá trị trả về của một hàm thuần túy (hoặc kiểu như `Result`, hay các `Iterator` lười biếng) bị bỏ quên.
3. **Tính Lũy đẳng (*Idempotence*) và Bộ nhớ Đệm (*Memoization*)**: Trong các hệ thống phân tán và xử lý chuỗi, một phân lớp đặc biệt hữu ích của hàm minh bạch tham chiếu là **hàm lũy đẳng**: áp dụng hàm nhiều lần liên tiếp cho kết quả y hệt áp dụng đúng một lần (`f(f(x)) == f(x)`). Ví dụ hàm `normalize_name(raw: &str) -> String` trong `code/ch13/src/main.rs` cắt khoảng trắng hai đầu, gộp nhiều khoảng trắng liên tiếp ở giữa thành một dấu cách rồi chuyển chữ hoa Unicode: chạy một lần trên `"   nguyễn   văn  an "` ra `"NGUYỄN VĂN AN"`, chạy lại trên `"NGUYỄN VĂN AN"` vẫn ra chính `"NGUYỄN VĂN AN"`. Tính chất này giúp hệ thống retry mạng hoặc đường ống làm sạch dữ liệu có thể chạy lại an toàn mà không làm méo mó dữ liệu.

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Một kỹ sư thấy đoạn mã gốc gọi hàm `compute_fee(order)` hai lần liền và quyết định tái cấu trúc bằng cách lưu vào biến tạm `fee` để tối ưu hiệu năng:

```rust,ignore
// Trước tái cấu trúc:
let total_before = compute_fee(&order) + compute_fee(&order);

// Sau tái cấu trúc:
let fee = compute_fee(&order);
let total_after = fee + fee;
```

Hãy xét hai trường hợp cài đặt khác nhau của `compute_fee`:
- **Trường hợp 1**: `compute_fee` là `const fn compute_fee(order: &Order) -> u64 { order.amount.saturating_mul(2) / 100 }`.
- **Trường hợp 2**: `compute_fee` bên trong có cập nhật một biến đếm tĩnh `CALL_COUNT.fetch_add(1, Ordering::Relaxed)` và cộng thêm giá trị đếm đó làm mã phụ thu.

Hỏi: Trong trường hợp nào `total_before == total_after` luôn đúng, và tại sao?

- **Phân tích**:
  - Ở **Trường hợp 1**, `compute_fee` là hàm thuần túy và biểu thức `compute_fee(&order)` hoàn toàn **minh bạch tham chiếu**. Nhờ suy luận bằng đẳng thức, thay `compute_fee(&order) + compute_fee(&order)` bằng `let fee = compute_fee(&order); fee + fee` bảo toàn 100% giá trị lẫn hành vi chương trình (`total_before == total_after`).
  - Ở **Trường hợp 2**, `compute_fee` phụ thuộc và làm biến đổi trạng thái toàn cục `CALL_COUNT` (**phá vỡ tính minh bạch tham chiếu**). Khi gọi hai lần ở đoạn đầu, lần 1 trả về kết quả gắn với `seq = 1`, lần 2 trả về kết quả gắn với `seq = 2`, dẫn tới `total_before` khác hẳn `total_after` (chỉ gọi một lần ở `seq = 1` rồi nhân đôi), đồng thời số lần tăng của `CALL_COUNT` cũng bị thay đổi! Mất minh bạch tham chiếu nghĩa là mất quyền tái cấu trúc mã một cách an toàn.
</details>

---

### 5. Hàm Toàn phần (*Total Functions*) vs Hàm Bộ phận (*Partial Functions*) — Năm Bẫy Ẩn & Hai Phương pháp Chữa trị

Nếu bạn chỉ được mang theo một bài học thực dụng duy nhất từ chương này vào dự án Rust thật, hãy chọn cặp khái niệm **Hàm toàn phần và Hàm bộ phận**. Chính nó giải thích tận gốc vì sao Rust loại bỏ con trỏ `null`, vì sao chuẩn mực Rust đòi hỏi dùng `Option<T>` và `Result<T, E>`, và vì sao một chữ ký hàm tưởng như vô hại lại có thể làm sập cả cụm máy chủ.

- **Hàm toàn phần (*Total Function*)**: Là hàm được xác định đầy đủ trên **100% mọi giá trị đầu vào hợp lệ về mặt kiểu dữ liệu**. Với bất kỳ đối số nào mà hệ thống kiểu cho phép truyền vào, hàm luôn kết thúc bình thường và trả về một kết quả hợp lệ thuộc đúng kiểu đầu ra — không bao giờ `panic!`, không sập luồng, không trả về dữ liệu rác.
- **Hàm bộ phận (*Partial Function*)**: Là hàm chỉ định nghĩa hợp lệ trên một tập con của kiểu đầu vào; với những đầu vào còn lại vẫn lọt qua vòng kiểm tra kiểu, hàm **không có câu trả lời hợp lệ** — nó kích hoạt `panic!`, treo vô hạn hoặc âm thầm trả kết quả sai lệch.

Nguy hiểm lớn nhất nằm ở **những hàm bộ phận đội lốt hàm toàn phần** vì chữ ký của chúng **nói dối**:

```rust
// Chữ ký hứa hẹn: "Đưa tôi hai số nguyên u32 bất kỳ, tôi luôn trả về một số u32!"
fn split_per_person(total: u32, people: u32) -> u32 {
    total / people // Nói dối! Khi people == 0, toàn bộ tiến trình lập tức panic!
}
```

Trong Rust 2024, có **năm cái bẫy hàm bộ phận kinh điển** thường ẩn mình trong mã nguồn tưởng chừng rất tự nhiên:

1. **Phép chia và chia lấy dư (`a / b`, `a % b`)**: Sập `attempt to divide by zero` khi `b == 0`. Tinh vi hơn nữa với số nguyên có dấu (`i32`, `i64`): ngay cả khi đã loại trừ số `0`, phép tính `i32::MIN / -1` vẫn **gây `panic!` vì tràn số học** (vì `|-2_147_483_648| = +2_147_483_648` vượt quá giá trị dương lớn nhất `i32::MAX = 2_147_483_647` đúng `1` đơn vị!). Đó chính là lý do sâu xa tại sao thư viện chuẩn Rust cài toán tử chia trực tiếp cho `u32 / NonZeroU32` (an toàn tuyệt đối!), nhưng lại **không** cài phép chia trực tiếp cho `i32 / NonZeroI32` mà bắt buộc dùng `checked_div`!
2. **Phép toán số học tràn ngưỡng (`a + b`, `a * b`, `a - b`)**: Trong chế độ biên dịch gỡ lỗi (*debug*), tràn số nguyên gây `panic!` tức thì; nhưng trong chế độ phát hành tối ưu (*release*), Rust mặc định sử dụng **bù hai quay vòng (*two's complement wrapping*)**: `u64::MAX + 1` lặng lẽ quay về `0`! Nếu một hóa đơn có dòng hàng vượt ngưỡng tính toán mà `subtotal` dùng phép nhân `*` trần trụi, hệ thống thanh toán có thể tính ra số tiền `0` đồng cho một đơn hàng khổng lồ.
3. **Truy cập chỉ mục trực tiếp (`items[i]`)**: Chỉ cần `i >= items.len()`, chương trình sập ngay với lỗi `index out of bounds`.
4. **Cắt lát cắt chuỗi theo chỉ số byte (`&text[..n]`)**: Chuỗi `str` trong Rust được mã hóa bằng **UTF-8 độ dài biến đổi (`1`–`4` byte mỗi điểm mã Unicode)**. Chữ `'S'` chỉ tốn `1` byte, nhưng chữ `'ổ'` trong `"Sổ tay Rust"` tốn tới `3` byte (`byte 1..4`). Khi lập trình viên cắt tiền tố `&text[..2]` để hiển thị tóm tắt, chỉ số `2` cắt ngang giữa thân ký tự `'ổ'` không phải là `UTF-8` hợp lệ — Rust thà `panic!` ngay lập tức còn hơn tạo ra một `&str` chứa byte vỡ hỏng bất biến!
5. **Lạm dụng `.unwrap()` và `.expect()`**: Mỗi lần bạn gọi `.unwrap()` lên `Option<T>` hoặc `Result<T, E>`, bạn đang tự tay **hạ cấp** một hàm toàn phần minh bạch xuống thành một hàm bộ phận có khả năng đánh sập tiến trình bất cứ lúc nào.

Làm thế nào để **biến một hàm bộ phận thành hàm toàn phần thực thụ**? Khoa học kiểu dữ liệu cung cấp **đúng hai chiến lược đối xứng nhau**:

```text
HAI CON ĐƯỜNG BIẾN HÀM BỘ PHẬN THÀNH HÀM TOÀN PHẦN TRONG RUST 2024

Hàm bộ phận gốc:  f: A  ──(có thể panic với vài giá trị xấu trong A)──►  B

  ┌─ Con đường 1: MỞ RỘNG ĐẦU RA (Expand Codomain)
  │    • Ý tưởng : Giữ nguyên đầu vào A rộng lớn, thêm một biến thể đại diện cho "không có câu trả lời".
  │    • Cú pháp : `A -> Option<B>` hoặc `A -> Result<B, Error>`
  │    • Ví dụ   : `split_bill_checked(total, people: u32) -> Option<(u64, u64)>`
  │                `checked_subtotal(price, qty) -> Option<u64>`
  │                `safe_utf8_prefix(text, max_bytes) -> Result<&str, BillingError>`
  │    • Đánh đổi: Mọi hàm ở tầng gọi đều phải xử lý nhánh `None`/`Err` (lặp lại kiểm tra ở nhiều nơi).
  │
  └─ Con đường 2: THU HẸP ĐẦU VÀO (Constrain Domain — "Parse, Don't Validate")
       • Ý tưởng : Thay kiểu đầu vào rộng A bằng một kiểu chặt chẽ `ValidA` chỉ chứa đúng phần tử hợp lệ!
       • Cú pháp : `ValidA -> B` (kiểm chứng ĐÚNG 1 LẦN qua Smart Constructor / TryFrom ở cổng vào)
       • Ví dụ   : `split_bill_total(total, people: NonZeroU32) -> (u64, u64)`  [chia 0 KHÔNG THỂ biểu diễn!]
                   `apply_discount_exact(price, discount: DiscountPct) -> u64` [giảm >100% KHÔNG THỂ biểu diễn!]
       • Đánh đổi: Hàm lõi tính toán sạch bóng lỗi, không `if`, không `Result`, tốc độ không rẽ nhánh!
```

Bảng đối chiếu dưới đây tổng hợp các hàm bộ phận phổ biến nhất và hai phương án toàn phần hóa chuẩn mực trong Rust 2024:

| Hàm bộ phận (Nguy cơ `panic!` hoặc sai số) | Mở rộng đầu ra (Total qua `Option`/`Result`) | Thu hẹp đầu vào / Bảo toàn miền (Total không lỗi) |
|---|---|---|
| `a / b`, `a % b` (chia `0`, `MIN / -1`) | `a.checked_div(b) -> Option<T>` | `a / nz` với `nz: NonZeroU32` / `NonZeroU64` (số không dấu) |
| `a + b`, `a * b` (tràn số học) | `a.checked_add(b)`, `a.checked_mul(b)` | `saturating_add`, `saturating_mul` hoặc tính trung gian trên `u128` |
| `items[i]` (vượt biên mảng) | `items.get(i) -> Option<&T>` | Lặp bằng `.iter()` hoặc tách cấu trúc lát cắt qua `match` |
| `&s[..n]` (cắt ngang ký tự UTF-8) | `s.get(..n) -> Option<&str>`, `safe_utf8_prefix` | `.chars().take(k).collect()` (đếm theo ký tự Unicode, không cắt mù theo byte) |
| `apply_discount(p, pct)` (`pct > 100`) | `apply_discount_checked(p, pct) -> Result<u64, E>` | `apply_discount_exact(p, pct: DiscountPct)` (`DiscountPct::new` kiểm 1 lần) |
| `.unwrap()` / `.expect()` | Trả `Option` / `Result`, lan truyền bằng `?`, `unwrap_or_else` | Khởi tạo từ hằng số đã chứng minh hoặc loại bỏ trạng thái rỗng ở kiểu vào |

Lưu ý chiến lược kết hợp hai con đường: trong thực tế sản xuất, **mở rộng đầu ra** và **thu hẹp đầu vào** không loại trừ nhau mà bổ trợ nhau theo từng tầng kiến trúc. Ở **biên ngoài hệ thống** (đọc JSON, phân tích chuỗi từ bàn phím, nhận yêu cầu HTTP), đầu vào là thô và chưa đáng tin cậy, nên hàm bắt buộc phải **mở rộng đầu ra** bằng `Result<DiscountPct, BillingError>` hoặc `NonZeroU32::new(n).ok_or(BillingError::DivisionByZero)`. Khi đã vượt qua cổng kiểm chứng đó, mọi tầng xử lý nghiệp vụ bên trong nhận trực tiếp kiểu thu hẹp `DiscountPct` và `NonZeroU32` — nhờ vậy lõi tính toán vừa **toàn phần**, vừa **nhanh không cần nhánh `if` thừa**, đây chính là nguyên lý *"Phân tích, đừng xác thực"* mà bạn sẽ mở rộng toàn diện sang **Typestate** ở [Chương 20](./chuong_20.md).

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Quan sát 4 chữ ký / biểu thức sau trong Rust 2024 và xác định biểu thức nào là **hàm toàn phần thực sự**, biểu thức nào **vẫn còn là hàm bộ phận** có khả năng `panic!`:

1. `fn head_price(prices: &[u64]) -> u64 { prices[0] }`
2. `fn safe_divide_signed(a: i32, b: std::num::NonZeroI32) -> Option<i32> { a.checked_div(b.get()) }`
3. `fn naive_divide_signed(a: i32, b: std::num::NonZeroI32) -> i32 { a / b.get() }`
4. `fn short_tag(name: &str) -> &str { &name[..3] }`

- **Phân tích**:
  1. **`head_price` là HÀM BỘ PHẬN**: Truyền lát cắt rỗng `&[]` (hoàn toàn hợp lệ về kiểu `&[u64]`) sẽ lập tức `panic!` tại `prices[0]`. Cần đổi sang `prices.first().copied() -> Option<u64>` hoặc kiểu mảng không rỗng `[u64; N]` (`N >= 1`).
  2. **`safe_divide_signed` là HÀM TOÀN PHẦN**: Dù `b` đã bị thu hẹp khác `0` nhờ `NonZeroI32`, hàm vẫn dùng thêm `.checked_div(...)` trả về `Option<i32>` để xử lý an toàn trường hợp `a == i32::MIN` và `b == -1` (trả `None` thay vì `panic!`). Không có đầu vào `(i32, NonZeroI32)` nào có thể làm hàm này sập.
  3. **`naive_divide_signed` VẪN LÀ HÀM BỘ PHẬN**: Bẫy cực kỳ tinh vi! `NonZeroI32` loại bỏ được `0`, nhưng cặp `(i32::MIN, NonZeroI32::new(-1).unwrap())` gây tràn số nguyên có dấu (`|-2^31| > 2^31 - 1`) và vẫn kích hoạt `panic: attempt to divide with overflow`!
  4. **`short_tag` là HÀM BỘ PHẬN (với hai nguyên nhân)**: Vừa sập khi `name.len() < 3` (như `"An"`), vừa sập kể cả khi `name.len() >= 3` nếu byte thứ `3` rơi vào giữa ký tự đa byte (như `"Phở"` gồm `'P'` 1 byte, `'h'` 1 byte, `'ở'` 3 byte -> byte index `3` nằm đúng giữa `'ở'`!). Phải thay bằng `name.chars().take(3).collect::<String>()` hoặc `safe_utf8_prefix(name, 3) -> Result<&str, BillingError>`.
</details>

---

### 6. Ngôn ngữ Định hướng Biểu thức (*Expression-Oriented*) & Kiến trúc *Lõi Thuần Hàm / Vỏ Mệnh Lệnh*

Trong ngôn ngữ C hay Java truyền thống, ranh giới giữa **Câu lệnh (*Statement*)** và **Biểu thức (*Expression*)** rất cứng nhắc: `if (...) { ... } else { ... }` là câu lệnh điều khiển luồng chứ không tự sinh ra giá trị. Hệ quả là bạn buộc phải khai báo một biến khả biến (hoặc chưa khởi tạo) ở bên ngoài khối rẽ nhánh, rồi gán giá trị bên trong từng nhánh — dễ gây quên gán ở một nhánh phụ hoặc vô tình để biến ở trạng thái `mut` suốt phần còn lại của hàm.

Rust 2024 là một **ngôn ngữ định hướng biểu thức (*Expression-Oriented Language*)**:

- **Câu lệnh (*Statement*)**: Bao gồm khai báo biến `let x = ...;` và **biểu thức kết thúc bằng dấu chấm phẩy `;`**. Dấu chấm phẩy ở cuối một dòng lệnh biến giá trị tính toán được thành **kiểu đơn vị `()` (*unit type*)** — tương đương hành động vứt bỏ kết quả để lấy tác dụng điều khiển.
- **Biểu thức (*Expression*)**: Đánh giá và trả về một giá trị thực sự. Khối mã `{ ... }`, cấu trúc rẽ nhánh `if / else`, khối so khớp `match`, và thậm chí `loop { break value; }` **đều là biểu thức** trả về giá trị của dòng cuối cùng không có dấu chấm phẩy `;` (với điều kiện mọi nhánh phải cùng kiểu dữ liệu, hoặc nhánh đặc biệt trả về kiểu phân kỳ `!` như `return` / `panic!` vốn tương thích với mọi kiểu).

Hãy xem sức mạnh thực tế của tư duy định hướng biểu thức trong `code/ch13/src/main.rs` ở hàm `classify_line_tier`:

```rust
pub const fn classify_line_tier(line_total: u64) -> LineTier {
    match line_total {
        0..=19_999 => LineTier::Micro,
        20_000..=49_999 => LineTier::Standard,
        50_000..=149_999 => LineTier::Priority,
        150_000..=u64::MAX => LineTier::Enterprise,
    }
}
```

Không một từ khóa `let mut`, không một câu lệnh `return` rải rác, và trình biên dịch dùng bộ kiểm tra vét cạn để chứng minh mọi giá trị từ `0` đến `u64::MAX` đều được phân hạng chính xác — thiếu bất kỳ khoảng nào cũng bị chặn ngay ở `E0004`!

Khi ghép toàn bộ bốn nguyên lý (**Bất biến mặc định + Minh bạch tham chiếu + Hàm toàn phần + Biểu thức trả giá trị**) lại với nhau, ta thu được mẫu kiến trúc thực chiến quan trọng nhất của lập trình hàm hiện đại trong Rust: **Lõi Thuần Hàm / Vỏ Mệnh Lệnh (*Functional Core, Imperative Shell*)**.

```text
KIẾN TRÚC LÕI THUẦN HÀM / VỎ MỆNH LỆNH (FUNCTIONAL CORE / IMPERATIVE SHELL) TRONG CH13

  ┌─────────────────────────── VỎ MỆNH LỆNH (Imperative Shell: main / CLI / DB / HTTP) ───────────────────────────┐
  │ • Nơi DUY NHẤT tiếp xúc thế giới ngoài: đọc tệp, mạng, đồng hồ, in `println!`, nhận input người dùng.         │
  │ • Mỏng hết mức có thể, chứa ít nhánh logic nhất; chỉ lấy dữ liệu -> gọi Lõi -> xuất tác dụng phụ.             │
  │                                                                                                               │
  │   Đầu vào thô (&[Item], discount, people)                           Kế hoạch xuất (Vec<String> / Error)       │
  │                    │                                                              ▲                           │
  │                    ▼                                                              │                           │
  │  ┌────────────────────────────── LÕI THUẦN HÀM (Functional Core) ───────────────────────────────────────────┐ │
  │  │ • `DiscountPct::new` & `NonZeroU32::new`  (Thu hẹp đầu vào tại ranh giới)                                │ │
  │  │ • `checked_subtotal`, `apply_discount_exact`, `split_bill_total`, `classify_line_tier`                   │ │
  │  │ • `build_invoice_report` (`try_fold` toàn phần, kiểm tràn `u64`, bất biến `&[Item]`)                     │ │
  │  │ • `format_invoice_lines` (biến `InvoiceReport` thành `Vec<String>` — KHÔNG gọi `println!` bên trong!)    │ │
  │  │                                                                                                          │ │
  │  │   ► 100% Minh bạch tham chiếu | 0 I/O | 0 Mutex | 0 Mock để Unit Test!                                   │ │
  │  └──────────────────────────────────────────────────────────────────────────────────────────────────────────┘ │
  └───────────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

Thay vì để các hàm tính toán nghiệp vụ tự ý in ra màn hình, tự gọi cơ sở dữ liệu hay đọc biến môi trường, bạn đẩy toàn bộ I/O ra lớp **Vỏ Mệnh Lệnh** thật mỏng ở ngoài cùng (`fn main()` trong `code/ch13/src/main.rs`). Bên trong **Lõi Thuần Hàm**, ngay cả khâu định dạng báo cáo `format_invoice_lines(&report, people) -> Vec<String>` cũng không gọi `println!`, mà trả về dữ liệu chuỗi thuần túy để vỏ ngoài quyết định in ra console, ghi vào tệp tin hay gửi qua HTTP response. Nhờ cấu trúc đó, gần như toàn bộ logic trọng yếu của ứng dụng được kiểm thử trực tiếp bằng các hàm thuần túy tất định chạy ở tốc độ nano-giây.

---

### 7. Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

Bảng dưới đây đối chiếu trực diện cách tiếp cận bất biến, thuần túy và hàm toàn phần giữa **C / C++**, nhóm **Python / JavaScript / Go** và **Rust 2024**:

| Khía cạnh kỹ thuật | `C / C++` | `Python / JavaScript / Go` | `Rust 2024` |
|---|---|---|---|
| **Mặc định biến & tham chiếu** | Khả biến mặc định; `const` trong C/C++ có thể bị ép bỏ (`const_cast`) hoặc chỉ nông (*shallow*) ở con trỏ. | Python/JS/Go: biến và tham chiếu đối tượng mặc định khả biến; chia sẻ tham chiếu dễ bị hàm con sửa ngầm. | **Bất biến mặc định (`let`, `&T`)**: khóa chặt ghi sâu qua *Aliasing XOR Mutability*; mọi thay đổi phải khai báo tường minh `mut` / `&mut`. |
| **Minh bạch tham chiếu lúc biên dịch** | `constexpr` / `consteval` (C++) mạnh nhưng vẫn dễ vướng hành vi bất định (*UB*) nếu thiếu kiểm tra kỹ. | Không có khái niệm hàm đánh giá tĩnh thuần túy ép bởi hệ thống kiểu lúc biên dịch. | **`const fn` + CTFE**: trình biên dịch ép không I/O, không đọc biến toàn cục động (`E0015`), tính sẵn hằng số vào `.rodata`. |
| **Hàm toàn phần & Lỗi biên** | Chia cho `0`, truy cập mảng ngoài biên hoặc tràn số có dấu là **Undefined Behavior**; dễ trả `NULL` / `-1`. | Python/JS ném `Exception` ẩn không hiện trong chữ ký; Go hay trả `nil` hoặc cặp `(val, err)` nhưng không ép kiểm tra `err`. | **`Option<T>`, `Result<T, E>`, `#[must_use]`** ép xử lý mọi trường hợp biên; thu hẹp kiểu bằng `NonZeroU32` và Smart Constructor. |
| **Định hướng biểu thức** | `if`/`switch` là câu lệnh; phải dùng toán tử 3 ngôi `?:` hạn chế hoặc khai báo biến tạm chưa gán. | Python/JS/Go dùng `if`/`switch` làm câu lệnh (trừ biểu thức `x if c else y` đơn dòng ở Python hoặc `?:` ở JS). | **`if/else`, `match`, `{ ... }`, `loop { break v; }`** đều là biểu thức; kết hợp `match` vét cạn loại bỏ hoàn toàn biến tạm `mut`. |
| **Hiệu năng đường ống FP** | C++20 `std::ranges` tạo đường ống lười biếng tốt nhưng biên dịch chậm và lỗi template dài dòng. | Python `[f(x) for x in xs]` / JS `.filter().map()` cấp phát mảng trung gian hoặc hàm gọi ảo tốn GC. | **`Iterator` lười biếng + Đơn hình hóa**: LLVM gộp cả đường ống thành **1 vòng lặp máy** không cấp phát trung gian. |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Dùng biến `mut` và vòng lặp chỉ số thủ công cho phép lọc/biến đổi đơn giản**:
   - ❌ **Đối mẫu**: Khai báo `let mut sum = 0; let mut out = Vec::new();` rồi duyệt chỉ số `list[i]` kèm nhiều tầng `if` lồng nhau để tổng hợp hóa đơn — vừa rườm rà, vừa dễ lệch chỉ số biên hoặc sót nhánh cập nhật đồng bộ.
   - ✅ **Chuẩn mực**: Dùng đường ống khai báo `.iter().filter(...).map(...).sum()` (như `process_declarative`) hoặc `.try_fold(...)` khi cần kiểm tra lỗi tràn số theo từng phần tử (như `build_invoice_report`), giữ dữ liệu đầu vào `&[Item]` bất biến tuyệt đối.
2. **Viết hàm bộ phận núp bóng chữ ký đẹp (`*`, `/`, `slice[i]`, `&s[..n]`, `.unwrap()`)**:
   - ❌ **Đối mẫu**: Viết `fn discount(p: u64, pct: u8) -> u64 { p * (100 - pct as u64) / 100 }` hoặc `&name[..4]` và `.unwrap()` giữa đường ống tính tiền — sập ngay lập tức khi `pct > 100`, `p * 90 > u64::MAX`, hoặc ký tự thứ `4` là tiếng Việt đa byte.
   - ✅ **Chuẩn mực**: Dùng phép mở rộng đầu ra (`checked_subtotal`, `apply_discount_checked`, `safe_utf8_prefix`) ở biên hệ thống và thu hẹp đầu vào (`DiscountPct`, `NonZeroU32`) cho lõi tính toán bên trong, kết hợp tính trung gian trên `u128` khi nhân chia tiền tệ.
3. **Trộn lẫn `println!`, `SystemTime::now()` hoặc ghi tệp vào giữa hàm tính toán nghiệp vụ**:
   - ❌ **Đối mẫu**: Đặt `println!` báo cáo và đọc đồng hồ hệ thống thẳng vào giữa hàm `build_invoice_report`, biến hàm nghiệp vụ thành hàm không thuần túy không thể kiểm chứng đẳng thức hay kiểm thử độc lập nếu thiếu *mock*.
   - ✅ **Chuẩn mực**: Tách rạch ròi **Lõi Thuần Hàm** (`build_invoice_report`, `format_invoice_lines`) chỉ nhận giá trị/tham chiếu đọc và trả dữ liệu có cấu trúc, còn **Vỏ Mệnh Lệnh** (`main`) là nơi duy nhất gọi I/O và đồng hồ ở vòng ngoài.
4. **Bỏ quên thuộc tính `#[must_use]` hoặc cố tự viết `if/else` khởi tạo biến khả biến**:
   - ❌ **Đối mẫu**: Khai báo `let mut tier = LineTier::Micro; if total >= ... { tier = ...; }` và không gắn `#[must_use]` cho hàm thuần túy trả về giá trị mới, khiến người gọi rất dễ gọi nhầm kiểu thủ tục rồi bỏ rơi kết quả.
   - ✅ **Chuẩn mực**: Khai báo trực tiếp `let tier = match line_total { ... };` theo phong cách biểu thức bất biến và gắn `#[must_use]` lên mọi hàm thuần túy (`subtotal`, `apply_discount_exact`, `normalize_name`, `build_invoice_report`).

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Hãy tự biên dịch và chạy tuần tự `5` thí nghiệm độc lập dưới đây để kiểm chứng tận tay từng nguyên lý từ đường ống bất biến, suy luận đẳng thức `const fn`, chuyển hóa 5 bẫy hàm bộ phận, sức mạnh biểu thức định hướng tới kiến trúc Lõi Thuần Hàm / Vỏ Mệnh Lệnh trước khi đọc toàn bộ crate `ch13`.

### Thí nghiệm 1: Đường ống Khai báo vs Mệnh lệnh & Bằng chứng Bất biến Đầu vào

```rust
#[derive(Clone, PartialEq, Debug)]
struct OrderLine {
    name: &'static str,
    cents: u64,
    paid: bool,
}

fn total_imperative(lines: &[OrderLine]) -> u64 {
    let mut sum = 0_u64;
    for line in lines {
        if line.paid && line.cents >= 50_000 {
            sum = sum.saturating_add(line.cents);
        }
    }
    sum
}

fn total_declarative(lines: &[OrderLine]) -> u64 {
    lines
        .iter()
        .filter(|line| line.paid && line.cents >= 50_000)
        .map(|line| line.cents)
        .sum()
}

fn main() {
    let orders = vec![
        OrderLine { name: "Sách Rust", cents: 90_000, paid: true },
        OrderLine { name: "Bút bi", cents: 15_000, paid: true },
        OrderLine { name: "Bàn phím", cents: 180_000, paid: false },
        OrderLine { name: "Chuột", cents: 75_000, paid: true },
    ];
    let snapshot = orders.clone();

    let a = total_imperative(&orders);
    let b = total_declarative(&orders);

    assert_eq!(a, 165_000);
    assert_eq!(a, b);
    // Bằng chứng bất biến: dữ liệu gốc không hề thay đổi sau khi đi qua đường ống
    assert_eq!(orders, snapshot);
    println!("Mệnh lệnh = {a} | Khai báo = {b} | Đầu vào nguyên vẹn = {}", orders == snapshot);
}
```

### Thí nghiệm 2: Minh bạch Tham chiếu, `const fn` Lúc Biên dịch & Lỗi Tác dụng phụ

```rust
use std::sync::atomic::{AtomicU64, Ordering};

// Hàm thuần túy & const fn: minh bạch tham chiếu tuyệt đối từ lúc biên dịch!
#[must_use]
const fn pure_fee(amount: u64) -> u64 {
    amount / 20 // Phí 5%
}

// Hằng số được tính NGAY LÚC BIÊN DỊCH nhờ tính minh bạch tham chiếu (0 chi phí chạy!)
const COMPILETIME_FEE: u64 = pure_fee(200_000);

// Phản ví dụ: hàm có tác dụng phụ đọc/ghi biến đếm toàn cục -> MẤT minh bạch tham chiếu
static COUNTER: AtomicU64 = AtomicU64::new(0);
fn impure_fee(amount: u64) -> u64 {
    let call_id = COUNTER.fetch_add(1, Ordering::Relaxed);
    (amount / 20) + call_id
}

fn main() {
    // 1. Với hàm thuần túy: f(x) + f(x) LUÔN BẰNG (let v = f(x); v + v)
    let direct = pure_fee(200_000) + pure_fee(200_000);
    let cached = pure_fee(200_000);
    let substituted = cached + cached;
    assert_eq!(COMPILETIME_FEE, 10_000);
    assert_eq!(direct, substituted);

    // 2. Với hàm không thuần túy: thay f(x) + f(x) bằng v + v LÀM SAI KẾT QUẢ!
    let impure_direct = impure_fee(200_000) + impure_fee(200_000); // 10_000 + 10_001 = 20_001
    let impure_once = impure_fee(200_000);                          // 10_002
    let impure_sub = impure_once + impure_once;                     // 10_002 + 10_002 = 20_004
    assert_ne!(impure_direct, impure_sub);
    println!("Thuần túy: {direct} == {substituted} | Bất thuần: {impure_direct} != {impure_sub}");
}
```

### Thí nghiệm 3: Chữa trị 5 Hàm Bộ phận thành Hàm Toàn phần (`NonZeroU32`, `checked_*`, `get`, UTF-8)

```rust
use std::num::NonZeroU32;

// Con đường 1 (Mở rộng đầu ra): Option / Result
fn safe_div(a: u64, b: u32) -> Option<u64> {
    a.checked_div(b as u64)
}

fn safe_utf8_prefix(s: &str, max_bytes: usize) -> Option<&str> {
    if max_bytes <= s.len() && s.is_char_boundary(max_bytes) {
        Some(&s[..max_bytes])
    } else {
        None
    }
}

// Con đường 2 (Thu hẹp đầu vào): kiểu NonZeroU32 khiến mẫu số 0 không thể biểu diễn!
fn total_split(total: u64, people: NonZeroU32) -> (u64, u64) {
    let n = people.get() as u64;
    (total / n, total % n)
}

fn main() {
    // 1. Chia 0 & tràn số có dấu i32::MIN / -1
    assert_eq!(safe_div(100, 0), None);
    assert_eq!(i32::MIN.checked_div(-1), None);

    // 2. Thu hẹp đầu vào bằng NonZeroU32
    let group = NonZeroU32::new(3).unwrap();
    assert_eq!(total_split(100_000, group), (33_333, 1));

    // 3. Nhân tràn số u64
    assert_eq!(u64::MAX.checked_mul(2), None);
    assert_eq!(u64::MAX.saturating_mul(2), u64::MAX);

    // 4. Truy cập lát cắt an toàn
    let prices = [10_000_u64, 20_000];
    assert_eq!(prices.get(5), None);

    // 5. Cắt chuỗi UTF-8 tiếng Việt ("Phở bò": 'P'=1B, 'h'=1B, 'ở'=3B tại byte 2..5)
    let dish = "Phở bò";
    assert_eq!(safe_utf8_prefix(dish, 3), None);     // Rơi giữa ký tự 'ở' -> an toàn trả None!
    assert_eq!(safe_utf8_prefix(dish, 5), Some("Phở"));
    println!("5 phép biến đổi toàn phần đều chạy an toàn không panic!");
}
```

### Thí nghiệm 4: Ngôn ngữ Định hướng Biểu thức (`if/else`, `match`, `loop { break v }`) & `#[must_use]`

```rust
#[derive(Debug, PartialEq, Eq)]
enum Tier {
    Micro,
    Standard,
    Enterprise,
}

#[must_use]
fn classify_and_discount(gross: u64) -> (Tier, u64) {
    // Khối `match` là một biểu thức -> gán trực tiếp cho biến bất biến `tier`
    let tier = match gross {
        0..=49_999 => Tier::Micro,
        50_000..=199_999 => Tier::Standard,
        200_000..=u64::MAX => Tier::Enterprise,
    };

    // Khối `if / else` và khối con `{ ... }` đều là biểu thức trả về giá trị
    let net = if tier == Tier::Enterprise {
        let rate = 15;
        gross - (gross * rate / 100) // Không có `;` -> trả về u64!
    } else {
        gross
    };

    (tier, net)
}

fn find_first_over_budget(amounts: &[u64], cap: u64) -> Option<u64> {
    let mut idx = 0;
    // Ngay cả `loop` cũng là biểu thức có thể trả giá trị qua `break val;`
    loop {
        match amounts.get(idx) {
            Some(&val) if val > cap => break Some(val),
            Some(_) => idx += 1,
            None => break None,
        }
    }
}

fn main() {
    let (tier, net) = classify_and_discount(300_000);
    assert_eq!(tier, Tier::Enterprise);
    assert_eq!(net, 255_000);
    assert_eq!(find_first_over_budget(&[20_000, 80_000, 150_000], 100_000), Some(150_000));
    println!("Hạng={tier:?}, Thực thu={net}");
}
```

### Thí nghiệm 5: Lõi Thuần Hàm / Vỏ Mệnh Lệnh & Tính Lũy đẳng (`Idempotence`)

```rust
#[must_use]
fn normalize_label(raw: &str) -> String {
    raw.split_whitespace()
        .collect::<Vec<&str>>()
        .join(" ")
        .to_uppercase()
}

// Lõi Thuần Hàm: nhận lát cắt bất biến, trả Result chứa danh sách dòng hiển thị (không I/O!)
fn render_receipt_core(labels: &[&str], prices: &[u64]) -> Result<Vec<String>, &'static str> {
    if labels.len() != prices.len() {
        return Err("số lượng nhãn và giá không khớp");
    }
    let total = prices
        .iter()
        .try_fold(0_u64, |acc, &p| acc.checked_add(p))
        .ok_or("tràn tổng tiền u64")?;

    let mut lines: Vec<String> = labels
        .iter()
        .zip(prices.iter())
        .map(|(lbl, price)| format!("{}: {} đồng", normalize_label(lbl), price))
        .collect();
    lines.push(format!("TỔNG CỘNG: {total} đồng"));
    Ok(lines)
}

// Vỏ Mệnh Lệnh: điểm duy nhất gọi println!
fn main() {
    let sample = "   sổ   tay   rust  ";
    assert_eq!(normalize_label(&normalize_label(sample)), normalize_label(sample));

    let lines = render_receipt_core(&[sample, "  bút  kỹ  thuật "], &[90_000, 15_000]).unwrap();
    assert_eq!(lines.last().map(String::as_str), Some("TỔNG CỘNG: 105000 đồng"));
    for line in &lines {
        println!("{line}");
    }
}
```

> **Mã nguồn chuẩn thực hành đầy đủ (`code/ch13/src/main.rs`)**: Hệ thống Xử lý Hóa đơn & Sổ cái Bán lẻ Bất biến với `#![forbid(unsafe_code)]`, `0` `#[allow(dead_code)]`, hoàn toàn thuần `std` Rust 2024 và **24 unit tests** tất định ngoại tuyến. Chạy `cd code && cargo run -p ch13` và `cd code && cargo test -p ch13` để kiểm chứng toàn bộ.

### Giải phẫu Kiến trúc Crate `ch13` & Bất biến Cần Kiểm chứng

Crate `code/ch13/src/main.rs` hợp nhất toàn bộ các trụ cột của Chương 13 thành một thư viện nghiệp vụ gọn nhẹ, không có phép đột biến rò rỉ ra ngoài và không có một lệnh `.unwrap()` nào trong mã lõi:

1. **Miền Dữ liệu Thu hẹp & Phân hạng (`DiscountPct`, `LineTier`, `BillingError`)**:
   - `DiscountPct(u8)` giấu trường `u8` ở chế độ riêng tư và bắt buộc khởi tạo qua `DiscountPct::new(percent)` hoặc `TryFrom<u8>`, từ chối mọi giá trị `> 100` bằng `BillingError::DiscountOutOfRange` (`test_08`, `test_23`).
   - `classify_line_tier(line_total: u64) -> LineTier` là `const fn` dùng biểu thức `match` vét cạn trên toàn bộ dải `0..=u64::MAX` (`test_15`).
2. **Minh bạch Tham chiếu & Toàn phần hóa Phép tính (`checked_subtotal`, `apply_discount_exact`, `split_bill_total`, `safe_utf8_prefix`, `normalize_name`)**:
   - Hằng số `COMPILETIME_SAMPLE_SUBTOTAL` gọi trực tiếp `const fn checked_subtotal(45_000, 2)` ngay lúc biên dịch, khẳng định hàm thuần túy khớp nhau giữa CTFE và lúc chạy (`test_04`, `test_05`).
   - `apply_discount` và `apply_discount_exact` tính toán trung gian bằng `u128` nên không bao giờ tràn ngay cả khi `base_price == u64::MAX` (`test_07`, `test_09`).
   - `split_bill_total` nhận `NonZeroU32` (thu hẹp đầu vào) đối chiếu trực tiếp với `split_bill_checked` trả `Option` (mở rộng đầu ra), còn `safe_get_item` và `safe_utf8_prefix` bảo vệ hoàn toàn trước truy cập ngoài biên mảng và cắt ngang ký tự tiếng Việt đa byte (`test_10`..`test_13`).
   - `normalize_name` chứng minh tính tất định và lũy đẳng `f(f(x)) == f(x)` (`test_14`), còn `verify_equational_equivalence` kiểm chứng định luật thay thế đẳng thức (`test_20`).
3. **Đường ống Đối chứng & Lõi Thuần Hàm (`process_imperative`, `process_declarative`, `build_invoice_report`, `format_invoice_lines`)**:
   - Hai hàm `process_imperative` và `process_declarative` cho đầu ra trùng khớp nhau trên giỏ hàng mẫu, giỏ rỗng, giỏ toàn món chưa trả và điểm biên `MIN_LINE_TOTAL` (`test_01`, `test_02`, `test_22`), đồng thời chứng minh lát cắt đầu vào `&[Item]` không bao giờ bị biến đổi (`test_03`).
   - `build_invoice_report` dùng `.try_fold(...)` kết hợp `checked_subtotal` và `checked_add` để bắt cả lỗi tràn số dòng lẫn tràn tổng cộng mà không bao giờ `panic!` (`test_16`..`test_19`), trước khi `format_invoice_lines` chuyển kết quả thành `Vec<String>` sạch bóng I/O để tầng Vỏ Mệnh Lệnh `main()` in ra màn hình (`test_21`, `test_24`).

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Khi chuyển từ thói quen mệnh lệnh sang phong cách bất biến, biểu thức và hàm thuần túy trong Rust 2024, đây là `5` mã lỗi `rustc` phổ biến nhất bạn sẽ gặp trực tiếp trên màn hình:

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục nhanh |
|---|---|---|---|
| **E0384** | `cannot assign twice to immutable variable 'total'` | Cố gán lại giá trị cho biến khai báo bằng `let` (mặc định bất biến trong Rust). | Giữ biến bất biến bằng **Shadowing** (`let total = ...`), tách thành biểu thức mới, hoặc gắn `let mut` nếu thực sự cần tích lũy cục bộ. |
| **E0596** | `cannot borrow 'names' as mutable, as it is not declared as mutable` | Gọi phương thức sửa tại chỗ (`.push()`, `.sort()`) lên biến hoặc tham chiếu không có quyền `W` (`mut`). | Thay bằng đường ống `.iter().map(...).collect()` bất biến, hoặc đổi khai báo thành `let mut` khi viết lõi tích lũy nội bộ. |
| **E0308** | `mismatched types: expected 'bool', found '()'` | Đặt dấu chấm phẩy `;` vào cuối dòng duy nhất trong khối `{ ... }` của `.filter()`, `if` hoặc thân hàm trả về giá trị. | Xóa dấu chấm phẩy `;` ở biểu thức cuối cùng để khối trả về giá trị thật thay vì kiểu rỗng `()`. |
| **E0507** | `cannot move out of '...' which is behind a shared reference` | Cố đoạt quyền sở hữu `String` từ bên trong phần tử `item: &Item` khi đang duyệt qua `.iter()`. | Chỉ mượn đọc `&item.product_name`, dùng `Option::as_deref()`, hoặc gọi `.clone()` có chủ đích khi dựng dữ liệu mới. |
| **E0015** | `cannot call non-const function 'std::io::_print' in constant functions` | Gọi hàm có tác dụng phụ hoặc hàm không gắn `const fn` (như `println!`, `Vec::new()`, đọc đồng hồ) bên trong một `const fn`. | Loại bỏ tác dụng phụ khỏi `const fn` để giữ thuần túy lúc biên dịch, hoặc bỏ từ khóa `const` nếu hàm cần dùng tài nguyên lúc chạy. |

### Chẩn đoán Thực tế: Phản ứng `rustc` với `E0308`, `E0384` & `E0015`

Đoạn mã cố ý sai dưới đây gói ba lỗi điển hình nhất của tư duy mệnh lệnh và tác dụng phụ khi viết hàm thuần túy (`const fn`, bất biến `let`, và dấu `;` trong biểu thức):

```rust,ignore
fn record_price(base: u64) -> u64 {
    let total = base;
    total = total + 10_000;
    total
}

const fn compile_time_fee(x: u64) -> u64 {
    println!("computing fee");
    x + 1_000
}

fn broken_filter(items: &[u64]) -> Vec<u64> {
    items
        .iter()
        .copied()
        .filter(|&v| { v >= 50_000; })
        .collect()
}

fn main() {
    let _ = record_price(40_000);
    let _ = compile_time_fee(10);
    let _ = broken_filter(&[50_000]);
}
```

Đầu ra chẩn đoán nguyên văn từ trình biên dịch `rustc --edition 2024`:

```text
error[E0308]: mismatched types
  --> src/main.rs:16:22
   |
16 |         .filter(|&v| { v >= 50_000; })
   |                      ^^^^^^^^^^^^^-^^
   |                      |            |
   |                      |            help: remove this semicolon to return this value
   |                      expected `bool`, found `()`

error[E0384]: cannot assign twice to immutable variable `total`
 --> src/main.rs:3:5
  |
2 |     let total = base;
  |         ----- first assignment to `total`
3 |     total = total + 10_000;
  |     ^^^^^^^^^^^^^^^^^^^^^^ cannot assign twice to immutable variable
  |
help: consider making this binding mutable
  |
2 |     let mut total = base;
  |         +++

error[E0015]: cannot call non-const function `std::io::_print` in constant functions
    --> src/main.rs:8:5
     |
   8 |     println!("computing fee");
     |     ^^^^^^^^^^^^^^^^^^^^^^^^^
     |
note: function `_print` is not const
     = note: calls in constant functions are limited to constant functions, tuple structs and tuple variants
```

Hãy chú ý thông điệp `E0015` cuối cùng: `println!` thực chất gọi `std::io::_print` — một hàm gây tác dụng phụ hệ điều hành nên bị trình biên dịch cấm tuyệt đối bên trong `const fn`. Đó chính là bằng chứng máy tính rõ ràng nhất cho thấy Rust phân tách rạch ròi giữa tính toán thuần túy và hiệu ứng ra thế giới bên ngoài.

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 6 Điểm cốt lõi cần ghi nhớ
1. **Mệnh lệnh vs Khai báo Đường ống**: Lập trình mệnh lệnh điều khiển từng bước biến đổi trạng thái qua biến `mut`; đường ống khai báo `.iter().filter().map().sum()` miêu tả luồng dữ liệu bất biến, được LLVM hợp nhất thành một vòng lặp duy nhất không cấp phát mảng trung gian.
2. **Bất biến Mặc định & Quyền *Aquascope***: Mặc định `let` và `&T` khóa chặt quyền ghi (`W`), cho phép nhiều hàm đọc song song dữ liệu lớn với chi phí `0` sao chép; khả biến cục bộ bên trong thân hàm vẫn giữ nguyên tính thuần túy nếu không rò rỉ ra ngoài.
3. **Hàm Thuần túy (Pure Functions)**: Kết quả chỉ phụ thuộc vào tham số (tính tất định) và không tạo tác dụng phụ quan sát được (I/O, đồng hồ, biến toàn cục, `&mut`), giúp kiểm thử đơn vị không cần *mock* và mở khóa song song hóa bằng `.par_iter()` ở [Chương 16](./chuong_16.md).
4. **Minh bạch Tham chiếu & `const fn`**: Có thể thay biểu thức bằng chính giá trị của nó mà chương trình không đổi nghĩa — là nền tảng cho suy luận bằng đẳng thức, tính lũy đẳng `f(f(x)) == f(x)`, đánh giá lúc biên dịch `const fn` và cảnh báo `#[must_use]`.
5. **Hàm Toàn phần vs Hàm Bộ phận**: Không để chữ ký hàm nói dối bằng `panic!`. Hãy hóa giải phép chia `0`, tràn số nguyên, chỉ mục ngoài biên, cắt chuỗi giữa UTF-8 và `.unwrap()` bằng **Mở rộng đầu ra** (`Option`, `Result`, `checked_*`) hoặc **Thu hẹp đầu vào** (`NonZeroU32`, Smart Constructor `DiscountPct`).
6. **Biểu thức & Lõi Thuần Hàm / Vỏ Mệnh Lệnh**: Mọi khối `if/else`, `match`, `loop { break v; }` đều trả giá trị; đặt toàn bộ logic tính toán và định dạng ở **Lõi Thuần Hàm**, chỉ giữ `I/O` tại **Vỏ Mệnh Lệnh** ngoài cùng.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Đường ống Khai báo & Biểu thức Đếm)**:
   Cho mảng số nguyên bất biến `let list = vec![3, 8, 12, 5, 20, 7];`. Hãy viết một hàm thuần túy `sum_and_count_odds(list: &[i32]) -> (i32, usize)` bằng phong cách đường ống (sử dụng `.iter()`, `.filter()`, `.map()`, `.sum()`, `.count()` — **không dùng bất kỳ biến `mut` nào**): lọc lấy các số lẻ, nhân đôi từng số lẻ, rồi trả về cặp `(tổng_sau_khi_nhân_đôi, số_lượng_số_lẻ)`. Kiểm chứng đầu ra trên mảng mẫu bằng `(30, 3)`.
2. **Bài tập 2 (Trung bình — Hàm Thuần túy Lũy đẳng & Hàm Toàn phần Kiểm tràn)**:
   - Viết hàm thuần túy `clean_customer_name(full_name: &str) -> String` có tính lũy đẳng: cắt bỏ khoảng trắng hai đầu, gộp nhiều khoảng trắng hoặc tab ở giữa thành đúng một dấu cách, và chuyển toàn bộ sang chữ hoa Unicode (ví dụ `"   nguyễn   văn  an   "` thành `"NGUYỄN VĂN AN"`).
   - Viết hàm toàn phần `safe_average_checked(values: &[u64]) -> Result<u64, &'static str>` tính trung bình cộng làm tròn xuống bằng `try_fold` và `checked_add` + `checked_div`: từ chối lát cắt rỗng bằng lỗi mô tả rõ ràng, phát hiện tràn số `u64` khi cộng dồn thay vì `panic!`.
3. **Bài tập 3 (Nâng cao — Hợp nhất API `ch13`: Lõi Hóa đơn Toàn phần & Suy luận Đẳng thức)**:
   Dùng trực tiếp các kiểu và hàm công khai trong `code/ch13/src/main.rs` (`Item`, `DiscountPct`, `MIN_LINE_TOTAL`, `build_invoice_report`, `format_invoice_lines`, `checked_subtotal`, `verify_equational_equivalence`), viết một hàm thuần túy:
   `run_batch_audit(items: &[Item], discount_pct: u8, people: u32) -> Result<Vec<String>, BillingError>`
   Yêu cầu:
   - Thu hẹp đầu vào tại ranh giới bằng `DiscountPct::new(discount_pct)?` và `NonZeroU32::new(people).ok_or(BillingError::DivisionByZero)?`.
   - Bảo đảm tính toán qua `build_invoice_report` và `format_invoice_lines` (tuyệt đối không `.unwrap()` trong thân hàm `run_batch_audit`).
   - Kiểm chứng cả trường hợp thành công (giảm `20%`, chia `2` người), trường hợp lỗi giảm giá `120%`, lỗi chia `0` người, lỗi tràn dòng hàng `u64::MAX * 2`, và xác nhận `verify_equational_equivalence` đúng trên mọi mặt hàng.

---

### Gợi ý & Lời giải

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

Hãy viết hai nhánh đường ống đọc từ `list.iter()` mà không sửa đổi `list`: nhánh thứ nhất dùng `.filter(|&&x| x % 2 != 0).map(|&x| x * 2).sum()` để tính tổng, nhánh thứ hai dùng `.filter(|&&x| x % 2 != 0).count()` để đếm số lượng số lẻ. Lưu ý dấu `&` trong `|&&x|` bóc hai lớp tham chiếu khi kết hợp `.iter()` với `.filter()`.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
#[must_use]
pub fn sum_and_count_odds(list: &[i32]) -> (i32, usize) {
    let doubled_sum: i32 = list
        .iter()
        .filter(|&&x| x % 2 != 0)
        .map(|&x| x * 2)
        .sum();

    let odd_count: usize = list
        .iter()
        .filter(|&&x| x % 2 != 0)
        .count();

    (doubled_sum, odd_count)
}

fn main() {
    let list = vec![3, 8, 12, 5, 20, 7];
    let snapshot = list.clone();

    let (total, count) = sum_and_count_odds(&list);
    assert_eq!(total, 30);
    assert_eq!(count, 3);
    assert_eq!(list, snapshot);
    println!("Tổng lẻ nhân đôi = {total}, số phần tử lẻ = {count}");
}

#[test]
fn test_sum_and_count_odds_cases() {
    assert_eq!(sum_and_count_odds(&[3, 8, 12, 5, 20, 7]), (30, 3));
    assert_eq!(sum_and_count_odds(&[2, 4, 6]), (0, 0));
    assert_eq!(sum_and_count_odds(&[]), (0, 0));
}
```
</details>

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Với `clean_customer_name`, hãy dùng `full_name.split_whitespace().collect::<Vec<&str>>().join(" ").to_uppercase()` để xử lý luôn các khoảng trắng thừa ở giữa chuỗi mà không cần biến `mut`. Với `safe_average_checked`, dùng `u64::try_from(values.len())` để chuyển độ dài an toàn rồi ghép `values.iter().try_fold(0_u64, |acc, &v| acc.checked_add(v))` cùng `checked_div(len)`.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
#[must_use]
pub fn clean_customer_name(full_name: &str) -> String {
    full_name
        .split_whitespace()
        .collect::<Vec<&str>>()
        .join(" ")
        .to_uppercase()
}

pub fn safe_average_checked(values: &[u64]) -> Result<u64, &'static str> {
    if values.is_empty() {
        return Err("danh sách rỗng không thể tính trung bình");
    }
    let sum = values
        .iter()
        .try_fold(0_u64, |acc, &v| acc.checked_add(v))
        .ok_or("tràn số học u64 khi cộng dồn")?;
    let count = u64::try_from(values.len()).map_err(|_| "số lượng phần tử vượt u64")?;
    sum.checked_div(count).ok_or("lỗi chia cho 0")
}

fn main() {
    let raw = "   nguyễn   văn\t an   ";
    let once = clean_customer_name(raw);
    let twice = clean_customer_name(&once);
    assert_eq!(once, "NGUYỄN VĂN AN");
    assert_eq!(once, twice); // Kiểm chứng tính lũy đẳng
    assert_eq!(raw, "   nguyễn   văn\t an   ");

    assert_eq!(safe_average_checked(&[10_000, 20_000, 30_000]), Ok(20_000));
    assert!(safe_average_checked(&[]).is_err());
    assert!(safe_average_checked(&[u64::MAX, 1]).is_err());
    println!("Tên chuẩn hóa: {once} | Trung bình: {:?}", safe_average_checked(&[10_000, 20_000, 30_000]));
}

#[test]
fn test_purity_and_total_average() {
    assert_eq!(clean_customer_name("  trần   thị   bình "), "TRẦN THỊ BÌNH");
    assert_eq!(safe_average_checked(&[5, 10, 15]), Ok(10));
    assert_eq!(safe_average_checked(&[]), Err("danh sách rỗng không thể tính trung bình"));
    assert_eq!(safe_average_checked(&[u64::MAX, 1]), Err("tràn số học u64 khi cộng dồn"));
}
```
</details>

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Trong `run_batch_audit`, dùng `DiscountPct::new(discount_pct)?` và `NonZeroU32::new(people).ok_or(BillingError::DivisionByZero)?` để hoàn tất bước thu hẹp đầu vào ở ranh giới hàm, sau đó chuyển tiếp qua `build_invoice_report(items, pct, MIN_LINE_TOTAL)?` và trả về `Ok(format_invoice_lines(&report, nz_people))`. Cuối cùng, kiểm tra từng ca biên lỗi trong `main` và `#[test]` để chắc chắn không có `panic!`.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
pub fn run_batch_audit(
    items: &[Item],
    discount_pct: u8,
    people: u32,
) -> Result<Vec<String>, BillingError> {
    let pct = DiscountPct::new(discount_pct)?;
    let nz_people = std::num::NonZeroU32::new(people).ok_or(BillingError::DivisionByZero)?;
    let report = build_invoice_report(items, pct, MIN_LINE_TOTAL)?;
    Ok(format_invoice_lines(&report, nz_people))
}

fn main() {
    let items = vec![
        Item {
            sku: String::from("B-01"),
            product_name: String::from("Khóa học Rust Nâng cao"),
            unit_price: 100_000,
            quantity: 2,
            is_paid: true,
        },
        Item {
            sku: String::from("B-02"),
            product_name: String::from("Nhãn dán Laptop"),
            unit_price: 20_000,
            quantity: 1,
            is_paid: true,
        },
    ];

    assert!(items.iter().all(verify_equational_equivalence));
    assert_eq!(checked_subtotal(100_000, 2), Some(200_000));

    let lines = run_batch_audit(&items, 20, 2).expect("dữ liệu hợp lệ");
    assert!(lines[0].contains("200000 đồng"));
    assert!(lines[1].contains("160000 đồng"));
    assert!(lines[2].contains("80000 đồng/người (dư 0 đồng)"));

    assert_eq!(
        run_batch_audit(&items, 120, 2),
        Err(BillingError::DiscountOutOfRange(120))
    );
    assert_eq!(
        run_batch_audit(&items, 10, 0),
        Err(BillingError::DivisionByZero)
    );

    let overflow_items = vec![Item {
        sku: String::from("OV-99"),
        product_name: String::from("Hàng siêu giá trị"),
        unit_price: u64::MAX,
        quantity: 2,
        is_paid: true,
    }];
    assert_eq!(
        run_batch_audit(&overflow_items, 0, 1),
        Err(BillingError::ArithmeticOverflow {
            sku: String::from("OV-99")
        })
    );

    for line in &lines {
        println!("{line}");
    }
}

#[test]
fn test_run_batch_audit_total_boundaries() {
    let valid = vec![Item {
        sku: String::from("T-1"),
        product_name: String::from("Sách FP"),
        unit_price: 60_000,
        quantity: 2,
        is_paid: true,
    }];
    let out = run_batch_audit(&valid, 25, 3).unwrap();
    assert!(out[1].contains("90000 đồng"));
    assert!(out[2].contains("30000 đồng/người"));
    assert_eq!(run_batch_audit(&valid, 101, 1), Err(BillingError::DiscountOutOfRange(101)));
    assert_eq!(run_batch_audit(&valid, 10, 0), Err(BillingError::DivisionByZero));
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. John Hughes — *Why Functional Programming Matters* (The Computer Journal 32(2), 1989): tính mô-đun hóa nhờ hàm bậc cao và tính lười.
2. Paul Hudak — *Conception, Evolution, and Application of Functional Programming Languages* (ACM Computing Surveys 21(3), 1989).
3. Rust Standard Library Docs — *`std::iter::Iterator` & Closure Capturing (`Fn`, `FnMut`, `FnOnce`)* (<https://doc.rust-lang.org/std/iter/>).
