# Chương 69: Hệ thống giao dịch thuật toán — Sổ Lệnh, Khớp Lệnh & Kiểm Định Chiến Lược (Algorithmic Trading Systems)

## Giới thiệu & Mục tiêu học tập

> ⚠️ **Đây là tài liệu kỹ thuật phần mềm, không phải lời khuyên đầu tư.** Mọi chuỗi giá và số liệu thực nghiệm trong chương đều là dữ liệu giả lập tất định sinh bằng bộ tạo số giả ngẫu nhiên có hạt giống cố định. Mục đích duy nhất của chương là giảng dạy kiến trúc hệ thống, mô hình hóa bằng kiểu và tính đúng đắn thuật toán trong Rust.

Trong hệ sinh thái giao dịch hiện đại, các nền tảng mã nguồn mở như [OpenAlgo](https://github.com/marketcalls/openalgo) là những sản phẩm hoàn chỉnh hướng tích hợp: hàng chục trình kết nối môi giới, bảng điều khiển web, đầu nối webhook và trình dựng chiến lược kéo-thả. Phần lớn khối lượng công việc của các nền tảng như vậy nằm ở tầng keo nối (*integration glue*) với API bên thứ ba thay đổi liên tục. Thế nhưng bên dưới lớp giao diện đó, **động cơ cốt lõi** của một hệ thống giao dịch thuật toán — nơi tiếp nhận dữ liệu thị trường, kiểm soát hạn mức trước lệnh, so khớp sổ lệnh và kiểm định chiến lược trên hàng triệu cây nến — lại là bài toán kỹ thuật hệ thống khắc nghiệt bậc nhất:

| Tiêu chí hệ thống | Ngôn ngữ có bộ dọn rác (`Python`, `Java`, `Go`, `C#`) | `Rust 2024` (không GC, kiểm soát bố cục bộ nhớ) |
|---|---|---|
| **Độ trễ trung bình (`p50`)** | Tốt (nhờ JIT hoặc mã biên dịch) | Rất tốt (tối ưu LLVM, cấp phát trên Stack) |
| **Độ trễ đuôi (`p99.9` / `p99.99`)** | Kém ổn định (dọn rác *stop-the-world* xen ngang) | Nhất quán, trần độ trễ do chính mã nguồn quyết định |
| **Điều gì xảy ra khi biến động mạnh?** | Tần suất lệnh tăng kéo cấp phát tăng, kích hoạt GC đúng lúc nóng nhất | Không có bộ dọn rác ngầm; cấu trúc tái dùng bộ nhớ giữ độ trễ phẳng |
| **Kiểm soát trạng thái lệnh & rủi ro** | Dựa vào cờ `bool`/`enum` kiểm tra lúc chạy hoặc kỷ luật lập trình viên | Typestate đưa vòng đời lệnh vào hệ thống kiểu lúc biên dịch |

Trong kỹ nghệ giao dịch, con số trung bình `p50` gần như vô nghĩa nếu phân vị `p99.9` bị vọt lên `50 ms` đúng khoảnh khắc thị trường biến động dữ dội. Thực tế lịch sử ngành tài chính từng ghi nhận những thảm họa kỹ thuật cực kỳ đắt giá xuất phát trực tiếp từ lỗi biểu diễn số học, thiếu hàng rào trạng thái tĩnh và lỗ hổng trong kiểm định chiến lược:

1. **Sự cố Knight Capital Group (tháng 8/2012 — Thiệt hại \$440 triệu USD trong `45` phút)**: Khi triển khai phần mềm định tuyến lệnh mới (*SMARS*) lên tám máy chủ sản xuất tại Sở Giao dịch Chứng khoán New York (NYSE), kỹ sư triển khai bỏ sót một máy chủ và vô tình giữ lại cờ kích hoạt tính năng thử nghiệm cũ (*Power Peg*) đã ngừng dùng từ nhiều năm trước. Không có máy trạng thái kiểu tĩnh (*typestate*) phân tách rõ các pha hợp lệ hay cổng kiểm tra rủi ro cứng chặn tốc độ đốt vốn theo thời gian thực, hệ thống lập tức phát đi hàng triệu lệnh mua cao bán thấp ngoài ý muốn trên `154` mã cổ phiếu chỉ trong `45` phút, đẩy một trong những nhà tạo lập thị trường lớn nhất nước Mỹ tới bờ vực phá sản ngay trong buổi sáng.
2. **Lỗi Cắt Cụt Dấu Phẩy Động trên Sàn Giao dịch Chứng khoán Vancouver (1982–1983 — Chỉ số bốc hơi một nửa giá trị)**: Sàn chứng khoán Vancouver khởi tạo chỉ số tổng hợp mới ở mức `1000.000` bằng phép tính dấu phẩy động có cắt cụt tới ba chữ số thập phân sau mỗi lần giao dịch. Suốt `22` tháng, sai số cắt cụt tích tụ khoảng `25` điểm mỗi tháng làm chỉ số rơi dần xuống `524.81` ngay giữa giai đoạn thị trường đang đi lên. Khi các kỹ sư kiểm toán phát hiện lỗi số học và tính lại bằng số học chính xác qua một dịp cuối tuần, chỉ số lập tức nhảy vọt trở lại `1098.892` vào ngày thứ Hai kế tiếp. Trong tính toán tài chính, ngay cả `f64` chuẩn IEEE 754 cũng không biểu diễn được chính xác con số thập phân tưởng chừng vô hại như `0.1` hay `0.01`, khiến sai số $10^{-16}$ nhân qua hàng triệu giao dịch biến thành chênh lệch kế toán nghiêm trọng.
3. **Ảo Ảnh Kiểm Định (*Backtest Mirage*) từ Lỗi Nhìn Trộm Tương Lai & Độ Trễ Đuôi**: Nhiều chiến lược thuật toán đạt đường vốn tăng dựng đứng trên máy trạm của nhà nghiên cứu nhưng cháy tài khoản ngay tuần đầu chạy thật. Hai nguyên nhân kỹ thuật phổ biến nhất là **nhìn trộm tương lai (*look-ahead bias*)** — tính tín hiệu từ dữ liệu đến hết nến `i` rồi khớp lệnh ngay tại chính giá đóng cửa `data[i].close` chưa từng tồn tại vào thời điểm ra quyết định — và **bỏ qua chi phí ma sát** gồm chênh lệch mua-bán (*bid-ask spread*), trượt giá (*slippage*) cùng phí giao dịch.

Kế thừa biểu diễn số nguyên và tràn số từ [Chương 03](./chuong_03.md), mô hình Stack/Heap và quyền sở hữu ở [Chương 05](./chuong_05.md)–[Chương 08](./chuong_08.md), xử lý lỗi tường minh `Result` tại [Chương 11](./chuong_11.md), nguyên lý hàm thuần túy ở [Chương 13](./chuong_13.md), cấu trúc đại số Vị nhóm (*Monoid*) tại [Chương 18](./chuong_18.md), nghệ thuật **Typestate** của [Chương 20](./chuong_20.md), cây tìm kiếm có thứ tự `BTreeMap` và hàng đợi `VecDeque` ở [Chương 28](./chuong_28.md)–[Chương 29](./chuong_29.md), nguyên tắc ghi nhật ký trước *Write-Ahead Logging* (WAL) của [Chương 34](./chuong_34.md), cùng kỷ luật kiểm thử tính chất ở [Chương 55](./chuong_55.md) và thống kê bền vững ở [Chương 58](./chuong_58.md), chương này xây dựng hoàn chỉnh phần lõi một hệ thống giao dịch thuật toán tất định bằng **Rust 2024 thuần `std`** (`0` phụ thuộc ngoài) trong crate `code/ch69/src/main.rs`. Kiến trúc này là bệ phóng trực tiếp cho chuỗi giao dịch tần suất cao ở [Chương 74](./chuong_74.md)–[Chương 78](./chuong_78.md), tăng tốc FPGA trong [Chương 79](./chuong_79.md), và bộ ba tài chính định lượng ở [Chương 82](./chuong_82.md)–[Chương 85](./chuong_85.md) (mọi thuật ngữ chuẩn hóa Việt–Anh được tra cứu tại [Bảng thuật ngữ](./GLOSSARY.md)).

Mục tiêu học tập của chương này:
- Giải thích vì sao tiền tệ dùng số nguyên tick thay cho số thực và cách tách dấu khi định dạng số âm.
- Thiết kế vòng đời lệnh bằng Typestate và PhantomData để chặn gửi trùng hoặc bỏ qua cổng kiểm tra rủi ro.
- Xây dựng sổ lệnh giới hạn ưu tiên giá và thời gian bằng BTreeMap đảo dấu kết hợp hàng đợi VecDeque.
- Chứng minh bất biến bảo toàn khối lượng qua cơ chế cải thiện giá và giải quyết xung đột mượn E0502.
- Mô hình hóa vị thế thành vị nhóm toán học để gộp lãi lỗ song song tất định theo từng khối.
- Cài đặt bộ kiểm định chiến lược chống nhìn trộm tương lai kèm mô hình trượt giá, phí và sụt giảm.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Hãy hình dung toàn bộ kiến trúc hệ thống giao dịch trong chương này giống như sự vận hành khép kín của **một chợ đầu mối nông sản có kỷ luật sắt**, gồm bốn quy trình kiểm soát chặt chẽ từ lúc thương lái viết phiếu đặt mua cho tới lúc kế toán khóa sổ cuối ngày:

```text
┌─────────────────────────────────────────────────────────────────────────────────────────────────┐
│   HÌNH TƯỢNG: BẢNG RAO VẶT SỔ LỆNH · CỬA KIỂM SOÁT TYPESTATE · SỔ KẾ TOÁN VỊ NHÓM               │
├─────────────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                                 │
│  [1] SỔ LỆNH GIỚI HẠN = BẢNG RAO VẶT HAI CỘT Ở CHỢ ĐẦU MỐI (ƯU TIÊN GIÁ – THỜI GIAN)            │
│      BÊN MUA (Bid — Sẵn sàng trả cao hơn → xếp trên)                                            │
│      ┌───────────────────────────────────────────────────────────────┐                          │
│      │  84.00  ×100  (Bác An, dán 09:00)  ──► #10 (KHỚP TRƯỚC!)      │                          │
│      │  84.00  ×200  (Chị Bình, 09:05)    ──► #11 (XẾP SAU BÁC AN)   │                          │
│      │  83.90  ×500  (Anh Cường)          ──► #12 (GIÁ THẤP HƠN)     │                          │
│      └───────────────────────────────────────────────────────────────┘                          │
│                    ↕  CHÊNH LỆCH MUA–BÁN (Spread = 20 tick) = Chi phí ẩn mỗi lượt vào/ra        │
│      ┌───────────────────────────────────────────────────────────────┐                          │
│      │  84.20  ×150  (Cô Dung)            ──► #20 (BÁN RẺ NHẤT!)     │                          │
│      │  84.30  ×300  (Chú Em)             ──► #21 (GIÁ CAO HƠN)      │                          │
│      └───────────────────────────────────────────────────────────────┘                          │
│      BÊN BÁN (Ask — Sẵn sàng bán rẻ hơn → xếp trên)                                             │
│      • Cải thiện giá: Cô Dung treo bán 84.20. Bạn chào mua tới 85.00 → Bạn chỉ trả 84.20!       │
│        Giá khớp luôn là giá của tờ ĐÃ DÁN SẴN trên bảng (lệnh thụ động).                        │
│                                                                                                 │
│  [2] TYPESTATE + CỔNG RỦI RO = TRẠM KIỂM DUYỆT THU HỒI PHIẾU CŨ KHI CẤP PHIẾU MỚI               │
│      [Phiếu nháp: Draft] ──► Limit::check() ──► [Đã đóng dấu: RiskChecked] ──► send() ──►[Sent] │
│      (Nếu quầy kiểm tra từ chối vì vượt hạn mức hay số lượng <= 0, phiếu bị trả Err ngay!)      │
│      (Phiếu cũ bị thu hồi quyền sở hữu ngay lập tức — không thể photo gửi hai lần!)             │
│                                                                                                 │
│  [3] VỊ THẾ = PHIẾU KIỂM KHO CỘNG DỒN ĐỘC LẬP (`Position::compose` — Vị Nhóm)                   │
│      • Mỗi giao dịch là một cặp `(thay_đổi_hàng, thay_đổi_tiền_mặt)`.                           │
│      • 16 nhân viên kế toán cộng riêng từng xấp phiếu trong ngày rồi cộng dồn 16 kết quả lại    │
│        luôn cho ra CÙNG MỘT SỐ DƯ DUY NHẤT, bất chấp cách chia nhóm!                            │
│                                                                                                 │
│  [4] KIỂM ĐỊNH TRÊN QUÁ KHỨ = QUY TẮC "CHỈ ĐỌC BÁO NGÀY HÔM QUA"                                │
│      • Hết phiên hôm nay (nến `i`), bạn mới biết giá đóng cửa `i.close`.                        │
│      • Lệnh đặt ra lúc đó SỚM NHẤT chỉ khớp được ở giá MỞ CỬA sáng mai (`(i+1).open`)           │
│        cộng thêm trượt giá (luôn mua đắt hơn, bán rẻ hơn) và trừ phí sàn!                       │
└─────────────────────────────────────────────────────────────────────────────────────────────────┘
```

Bốn mảnh ghép trên lý giải vì sao kiến trúc phần mềm giao dịch không cho phép sự tùy tiện. Thứ nhất, nếu tờ rao vặt ghi giá bằng số thực dấu phẩy động kiểu `84.10000000000001`, hai thương lái chào cùng một mức giá trên giấy lại bị máy tính xếp vào hai mức khác nhau trong cây tìm kiếm, phá vỡ thứ tự ưu tiên thời gian! Thứ hai, quy tắc **cải thiện giá** không phải sự hào phóng của sàn giao dịch mà là cơ chế khuyến khích kinh tế sống còn: nhờ biết mình không bao giờ phải trả đắt hơn mức giá tốt nhất đang chờ đối ứng, người tham gia dám đưa ra giá giới hạn thực sự thay vì rón rén dò từng tick một, giúp sổ lệnh có độ sâu thanh khoản tốt hơn. Cuối cùng, việc thu hồi phiếu cũ ở trạm kiểm soát (`move semantics`) biến quy trình phê duyệt hạn mức từ một lời nhắc nhở dễ quên thành định luật vật lý của trình biên dịch.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Số học Tiền tệ Nguyên tử (`Price = i64`), Bẫy IEEE 754 & An toàn Tràn số

Sai lầm phổ biến và đắt giá nhất của người mới bước vào kỹ thuật tài chính là dùng `f64` (hay `float` trong Python/C) để lưu giá cả và số dư tiền mặt. Trong hệ nhị phân chuẩn **IEEE 754**, một số hữu hạn trong hệ thập phân như $0{,}1 = \frac{1}{10}$ lại là một phân số tuần hoàn vô hạn vì mẫu số `10` chứa thừa số nguyên tố `5` không chia hết lũy thừa của `2`:

$$0{,}1_{10} = \frac{1}{16} + \frac{1}{32} + \frac{1}{256} + \frac{1}{512} + \dots = 0{,}00011001100110011\ldots_2$$

Khi bị làm tròn về `53` bit phần định trị (*significand*) của kiểu `f64`, giá trị thực sự lưu trong RAM lớn hơn $0{,}1$ một chút ($\approx 0{,}10000000000000000555$), hoặc khi cộng lặp lại nhiều lần thì sai số làm tròn đổi hướng tùy theo giá trị lũy kế: trong `code/ch69/src/main.rs`, cộng `0.1f64` đúng `10` lần trả về `0.99999999999999988898 != 1.0`, và cộng `0.01f64` đúng `1000` lần cho giá trị khác `10.0` (được kiểm chứng cứng trong bài test `integer_money_has_no_drift`). Nếu bạn dùng `f64` làm khóa của `BTreeMap` hoặc so sánh hai mức giá `a == b`, hai lệnh có cùng mức giá danh nghĩa tính theo hai đường khác nhau (ví dụ `84.0 + 0.3` vs `84.3`) có thể rơi vào hai xô giá khác biệt nhau đúng `1 ULP` (*Unit in the Last Place*), làm sụp đổ toàn bộ quy tắc ưu tiên giá–thời gian!

Giải pháp tiêu chuẩn công nghiệp là quy đổi mọi giá cả về **số nguyên đếm đơn vị nhỏ nhất (*tick / satoshi / cent*)**:

- Crate `ch69` định nghĩa các bí danh kiểu `pub type Price = i64;`, `pub type Quantity = i64;` và `pub type OrderId = u64;`, trong đó `1 tick = 0,01` đơn vị tiền tệ (chẳng hạn giá `84.50` ứng với `8_450` tick).
- Phép cộng và trừ trên `i64` hoàn toàn khép kín, kết hợp và chính xác tuyệt đối với mọi giá trị trong biên giới số nguyên có dấu 64-bit.

Tuy nhiên, làm việc với tiền tệ dạng số nguyên vẫn ẩn chứa hai cạm bẫy kỹ thuật tinh vi mà `code/ch69/src/main.rs` xử lý trực diện:

1. **Bẫy mất dấu trừ khi định dạng số âm nhỏ hơn `100` tick (`tick_to_string`)**: Giả sử vị thế đang lỗ `5` tick (`t = -5`, tức `-0.05`). Nếu lập trình viên ngây thơ viết `format!("{}.{:02}", t / 100, (t % 100).abs())`, phép chia nguyên `-5 / 100` bằng `0` mất sạch dấu trừ, in ra `"0.05"` thay vì `"-0.05"` — biến một khoản lỗ thành khoản lãi trên báo cáo! Thêm vào đó, nếu gọi thẳng `t.abs()`, trường hợp biên `i64::MIN` sẽ gây *panic* trong bản debug hoặc tràn số trong bản release! Vì vậy `tick_to_string` tách riêng cờ dấu `let sign = if t < 0 { "-" } else { "" };` rồi dùng **`t.unsigned_abs()`** (`u64`) để chia lấy phần nguyên và phần trăm `abs / 100` và `abs % 100` an toàn cho mọi giá trị `i64`.
2. **Bẫy tràn phép nhân giá trị lệnh trong cổng kiểm tra rủi ro (`Limit::check`)**: Một lệnh hợp lệ phải có `quantity > 0`, `price > 0` và mã chứng khoán thuộc danh sách cho phép `allowed_symbols`. Khi tính tổng giá trị lệnh `price * quantity`, nếu kẻ tấn công hoặc lỗi dữ liệu nhập gửi một lệnh có `price = 10_000_000_000` và `quantity = 10_000_000_000`, phép nhân thông thường trên `i64` sẽ tràn quay vòng thành **số âm** ở chế độ `--release` và dễ dàng lọt qua điều kiện `if value > self.max_order_value`! `Limit::check` chặn triệt để lỗ hổng này bằng **`order.price.checked_mul(order.quantity).unwrap_or(i64::MAX)`** — coi bất kỳ phép nhân tràn `i64` nào như vượt trần `max_order_value`, trả về `Err(RiskError::ExceedsMaxValue { .. })` thay vì `panic!` làm sập cả động cơ khớp lệnh. Đồng thời, kiểm tra hạn mức vị thế `(current_position + order.side.sign() * order.quantity).abs() > self.max_position` bao phủ đối xứng cả chiều mua quá mức lẫn chiều bán khống (`short`) âm quá ngưỡng (`position_limit_covers_the_short_side_too`).

---

### 2. Vòng Đời Lệnh bằng Typestate (`Order<State>`), Bố cục Bộ nhớ & Vết Quyền Sở Hữu `[R W O]`

Nếu `f64` tạo ra sai số âm thầm ở mức số học thì việc quản lý vòng đời lệnh bằng các cờ `bool` rời rạc (`is_risk_checked: bool, is_sent: bool`) lại mở ra lớp lỗi vận hành thảm khốc như sự cố Knight Capital: gửi một lệnh **chưa qua cổng rủi ro**, hoặc gửi lặp lại **cùng một lệnh hai lần** trong một nhánh thử lại (*retry*). Kế thừa mô hình từ [Chương 20](./chuong_20.md), `ch69` đưa trạng thái vòng đời lệnh trực tiếp vào tham số kiểu `State` của cấu trúc `Order<State>` thông qua **ba kiểu đánh dấu rỗng (*Zero-Sized Types — ZST*)** `Draft`, `RiskChecked` và `Sent`:

```text
BỐ CỤC BỘ NHỚ (64-BIT) & VẾT QUYỀN SỞ HỮU AQUASCOPE [R W O] CỦA `Order<State>` (`ch69`)
───────────────────────────────────────────────────────────────────────────────────────────────

  A. Bố cục Bộ nhớ `Order<State>` (giống hệt nhau ở cả Draft, RiskChecked và Sent):
     ┌─────────────────────────────────────────────────────────────────────────────────────────────────┐
     │ symbol: String    │ id: u64  │ price    │ quantity │ filled   │ side   │ pad (7 B) │ _state     │
     │ (ptr, cap, len)   │ (8 B)    │ (i64 8B) │ (i64 8B) │ (i64 8B) │ (1 B)  │           │ PhantomData│
     │       24 B        │          │          │          │          │        │           │   0 BYTE!  │
     └─────────┬─────────┴──────────┴──────────┴──────────┴──────────┴────────┴───────────┴────────────┘
               ▼                                                                 Tổng Stack = 64 byte!
         Heap: [b'V', b'N', b'M']                                                (Chi phí typestate = 0 B)

  B. Vết Quyền Sở Hữu [R W O] qua từng bước chuyển pha bắt buộc:

     1. let draft = Order::<Draft>::new(1, "VNM", Side::Buy, 8_500, 100);
        │  draft: [R W O]  (Chỉ gọi được `.remaining()`, KHÔNG CÓ `.send()` -> gọi sẽ lỗi E0599!)

     2. let checked: Order<RiskChecked> = limits.check(draft, current_pos)?;
        │                                              ▲
        │  `draft` bị DI CHUYỂN (moved) vào `Limit::check` -> mất sạch [R W O]!
        │  Bên trong `Limit::check`: nếu 5 kiểm tra đều đạt, gọi `fn transition<Next>(self)` (RIÊNG TƯ!).
        │  checked: [R W O]  (Giờ mới mở phương thức `.send(self)`!)

     3. let sent: Order<Sent> = checked.send();
        │                               ▲
        │  `.send(self)` NHẬN `self` THEO GIÁ TRỊ (move) -> `checked` mất sạch [R W O]!
        │  Gọi `checked.send()` lần thứ hai -> [X] LỖI BIÊN DỊCH E0382 (use of moved value)!

     4. let fills = book.submit(sent);
        │                       ▲
        │  `OrderBook::submit` CHỈ chấp nhận `Order<Sent>` và tiêu thụ luôn `sent`!
        │  Không thể truyền `Order<Draft>` hay gửi lại `sent` một lần nữa!
```

Ba quyết định thiết kế tinh tế trong khối typestate của `code/ch69/src/main.rs` giải thích toàn bộ sức mạnh của mẫu này:

1. **Chi phí bộ nhớ và thời gian chạy bằng không (`PhantomData<State>`)**: Vì `Draft`, `RiskChecked` và `Sent` đều là `struct` đơn vị không chứa trường nào, `PhantomData<State>` chỉ đóng vai trò neo giữ tham số kiểu cho trình biên dịch kiểm tra lúc tĩnh. Khi biên dịch sang mã máy `--release`, kích thước `size_of::<Order<Draft>>()`, `size_of::<Order<RiskChecked>>()` và `size_of::<Order<Sent>>()` đều bằng đúng `64` byte — giống hệt khi không dùng typestate — và hàm `transition<Next>` chỉ chuyển quyền sở hữu cấu trúc hiện có mà không tốn thêm bất kỳ bước cấp phát Heap hay kiểm tra `if` nào lúc chạy.
2. **Đóng kín đường chuyển trạng thái bằng quyền riêng tư mô-đun (`fn transition<Next>`)**: Phương thức `Order<S>::transition<Next>(self) -> Order<Next>` được khai báo **riêng tư** (không có `pub`). Trong nội bộ tệp `main.rs` (hàm `main` và mô-đun con `mod tests`), tác giả có thể dựng nhanh lệnh mẫu đã gửi qua `.transition::<RiskChecked>().send()` để cô lập kiểm thử sổ lệnh. Nhưng khi đưa ra ranh giới mô-đun hoặc thư viện ngoài, mọi mã giao dịch bên ngoài **tuyệt đối không thể** gọi `.transition()` để nhảy cóc qua `Limit::check()` (bị chặn bằng lỗi riêng tư `E0624`). Con đường duy nhất từ `Draft` tới `Sent` bắt buộc đi qua cổng kiểm soát rủi ro.
3. **Chủ ý không cài đặt `PartialEq` cho `Order<State>`**: Như chú thích trong bài test `risk_gate_blocks_each_violation_kind`, hai lệnh giao dịch có thể có cùng mã cổ phiếu, cùng giá và cùng khối lượng nhưng vẫn là hai thực thể độc lập mang hai `OrderId` khác nhau; so sánh hai `Order` bằng `==` là vô nghĩa về mặt nghiệp vụ. Do đó khi kiểm thử trường hợp bị từ chối từ `Limit::check(...) -> Result<Order<RiskChecked>, RiskError>`, ta dùng `.unwrap_err()` để rút phần lỗi `RiskError` (vốn cài `PartialEq`) thay vì dùng `assert_eq!` trực tiếp trên toàn bộ `Result`. Đồng thời, các nhãn `Draft`, `RiskChecked`, `Sent` bắt buộc phải gắn `#[derive(Debug)]` để `Order<RiskChecked>` thỏa điều kiện `T: Debug` mà phương thức `Result::unwrap_err()` yêu cầu (`E0277`).

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Hãy kiểm chứng hiểu biết của bạn về số học tick và vòng đời lệnh Typestate qua ba câu hỏi sau:

1. Giả sử một lập trình viên viết `tick_to_string(t)` bằng công thức rút gọn `format!("{}.{:02}", t / 100, (t % 100).abs())`. Khi truyền `t = -5` và `t = i64::MIN`, hàm đó gặp hai lỗi nghiêm trọng nào?
2. Trong `Limit::check`, điều gì xảy ra nếu thay `order.price.checked_mul(order.quantity).unwrap_or(i64::MAX)` bằng phép nhân thường `order.price * order.quantity` khi biên dịch ở chế độ `--release` và nhận một lệnh ác ý có `price = 4_000_000_000`, `quantity = 5_000_000_000`?
3. Tại sao `OrderBook::submit` nhận tham số `order: Order<Sent>` theo giá trị (không phải `Order<Draft>`, cũng không phải `&Order<Sent>`), và điều đó ngăn được những lỗi sản xuất nào?

- **Phân tích**:
  1. Với `t = -5`, phép chia nguyên có dấu `-5 / 100` cho `0`, còn `(-5 % 100).abs()` cho `5`, nên chuỗi in ra là `"0.05"` — đánh mất hoàn toàn dấu âm và biến khoản lỗ `5` xu thành khoản lãi `5` xu! Còn với `t = i64::MIN` (`-9_223_372_036_854_775_808`), biểu thức `(t % 100).abs()` vẫn an toàn vì phần dư là `-8`, nhưng nếu gọi `t.abs()` trực tiếp lên `i64::MIN`, giá trị dương tương ứng vượt quá `i64::MAX` (`+9_223_372_036_854_775_807`), gây *panic* trong bản debug hoặc quay vòng giữ nguyên số âm trong bản release. Dùng `t.unsigned_abs()` giải quyết dứt điểm cả hai lỗi này.
  2. Tích $4\,000\,000\,000 \times 5\,000\,000\,000 = 2 \times 10^{19}$ vượt quá `i64::MAX` ($\approx 9{,}22 \times 10^{18}$). Ở chế độ `--release`, Rust thực hiện phép nhân quay vòng bù-2 (*two's complement wrapping*) và cho ra một giá trị `value` **âm** (xấp xỉ $-4{,}47 \times 10^{18}$), hoàn toàn nhỏ hơn `self.max_order_value`! Lệnh có giá trị khổng lồ này sẽ lọt thẳng qua cổng rủi ro. Dùng `checked_mul(...).unwrap_or(i64::MAX)` ép mọi trường hợp tràn số học trở về trần `i64::MAX` để từ chối an toàn.
  3. Thứ nhất, khóa kiểu tham số là `Order<Sent>` ngăn trình gọi gửi nhầm lệnh chưa qua `Limit::check` (`Order<Draft>`) hoặc chưa gọi `.send()` (`Order<RiskChecked>`), biến lỗi vượt rào rủi ro thành lỗi biên dịch `E0308`. Thứ hai, nhận theo **giá trị** (`move`) giúp sổ lệnh sở hữu trọn vẹn lệnh đang chờ trên `VecDeque` và tự động tước quyền sở hữu tại chỗ gọi — đảm bảo cùng một biến `Order<Sent>` không thể bị gửi hai lần (`E0382`).
</details>

---

### 3. Sổ Lệnh Giới Hạn (`OrderBook`): Đảo Dấu Khóa `BTreeMap`, Tách Khối Mượn Chống `E0502`, Khớp Lệnh & Bảo Toàn Khối Lượng

Một **sổ lệnh giới hạn (*Limit Order Book — LOB*)** phải đáp ứng đồng thời bốn thao tác cốt lõi dưới áp lực thông lượng cực cao:

| Thao tác trên Sổ lệnh | Tần suất | `BTreeMap` + `VecDeque` (`ch69`) | `HashMap` | `Vec` đã sắp thứ tự |
|---|---|---|---|---|
| **Tìm giá tốt nhất (`best_bid` / `best_ask`)** | Cực cao (mọi tick) | $O(\log L)$ (hoặc $O(1)$ với phần tử đầu) | $O(L)$ ❌ (phải quét toàn bộ khóa) | $O(1)$ |
| **Chèn mức giá mới** | Cao | $O(\log L)$ | $O(1)$ khấu hao | $O(L)$ ❌ (dịch bộ nhớ) |
| **Xóa mức giá khi cạn khối lượng** | Cao | $O(\log L)$ | $O(1)$ | $O(L)$ ❌ (dịch bộ nhớ) |
| **Quét liên tiếp nhiều mức giá khi khớp** | Cao | $O(1)$ mỗi bước (duyệt theo thứ tự) | Không hỗ trợ ❌ (thứ tự ngẫu nhiên) | $O(1)$ mỗi bước |

`HashMap` bị loại ngay lập tức vì không giữ thứ tự giá và làm mất tính tất định khi duyệt ([Chương 30](./chuong_30.md)); `Vec` đã sắp lại chậm ở khâu chèn/xóa mức giá ở giữa mảng. `BTreeMap<Price, VecDeque<Order<Sent>>>` (với $L$ là số mức giá đang mở) đạt được điểm cân bằng sạch sẽ nhất cho tầng thư viện chuẩn Rust: mọi mức giá được giữ sẵn theo thứ tự B-Tree thân thiện cache CPU, còn bên trong mỗi mức giá là một hàng đợi hai đầu `VecDeque` ([Chương 28](./chuong_28.md)) phục vụ `push_back` khi đặt mới và `pop_front` khi khớp theo đúng ưu tiên **Vào-Trước–Ra-Trước (FIFO)**.

Một kỹ thuật lưu trữ cực kỳ tinh gọn trong `OrderBook` là **đảo dấu khóa cho bên mua (`buy_side`)**: vì `BTreeMap` luôn sắp xếp khóa tăng dần từ nhỏ đến lớn, bên bán (`sell_side`) lưu thẳng khóa dương `price` để mức giá bán **thấp nhất** nằm ngay ở `.keys().next()`. Ngược lại, bên mua cần mức giá mua **cao nhất** đứng đầu, nên `buy_side` lưu khóa âm `-price` (`-8400 < -8390`), khiến `self.buy_side.keys().next().map(|k| -k)` tự động trả về `8400` mà không phải dùng `keys().next_back()` hay viết riêng bộ bọc `Reverse<Price>`! (Lưu ý an toàn biên: nhờ `Limit::check` đã khóa `price > 0` từ đầu nên phép đảo dấu `-price` không bao giờ chạm `price == i64::MIN` để gây tràn số học.)

Dưới đây là vết thực thi từng bước của `OrderBook::submit` và vết mượn Borrow Checker `[R W O]` cho thấy cách `ch69` xử lý xung đột mượn `E0502` và bảo toàn khối lượng qua từng nhịp khớp:

```text
VẾT THỰC THI `OrderBook::submit` & GIẢI QUYẾT XUNG ĐỘT MƯỢN `E0502` (`ch69`)
───────────────────────────────────────────────────────────────────────────────────────────────

  1. Trạng thái Sổ ban đầu (Demo mục 3 & 4):
     buy_side  (key = -price)            sell_side (key = +price)
     ├─ key -8400: [#10 qty=100, #11 qty=200]   ├─ key +8420: [#20 qty=150]
     └─ key -8390: [#12 qty=500]                └─ key +8430: [#21 qty=300]
     best_bid = 84.00 | best_ask = 84.20 | spread = 20 tick | mid = 84.10

  2. Lệnh tấn công mới tới: Sell #30 (`qty = 250`, `limit_price = 8390`)
     ┌──────────────────── VÒNG LẶP KHỚP (`while order.remaining() > 0`) ────────────────────┐
     │  A. Khối mượn đọc tách biệt `{ ... }` (TRÁNH LỖI `E0502`!):                           │
     │     let contra_side = &self.buy_side;  ──► [R - -] trên `self.buy_side`               │
     │     let k = contra_side.keys().next().copied();  // copy `i64` (-8400) ra ngoài!      │
     │     // `level_price = 8400 >= 8390` (crosses = true!) -> trả về `Some((-8400, 8400))` │
     │  ──► Hết khối `{ ... }`: tham chiếu `&self.buy_side` KẾT THÚC!                        │
     │                                                                                       │
     │  B. Khối mượn ghi độc quyền:                                                          │
     │     let queue = self.buy_side.get_mut(&(-8400)).unwrap(); ──► [R W -]                 │
     │     • Khớp head #10: amount = min(250, 100) = 100 @ fill_price = 8400 (Cải thiện!)    │
     │       #30.filled = 100 (còn 150) | #10.remaining() == 0 -> `queue.pop_front()`!       │
     │     • Khớp head #11: amount = min(150, 200) = 150 @ fill_price = 8400                 │
     │       #30.filled = 250 (còn 0)   | #11.remaining() == 50  -> GIỮ #11 Ở ĐẦU HÀNG ĐỢI!  │
     └───────────────────────────────────────────────────────────────────────────────────────┘

  3. Sổ sau khi khớp xong:
     buy_side: {-8400: [#11 remaining=50], -8390: [#12 remaining=500]}  |  total_order_book() = 4
     Kiểm chứng Bất biến Bảo toàn Khối lượng:
       submitted = (100+200+500) + (150+300) + 250 = 1500
       filled    = 100 + 150 = 250
       resting   = (50 + 500) + (150 + 300) = 1000
       ==>  submitted - 2 * filled = 1500 - 2*(250) = 1000 == resting  ✅ TUYỆT ĐỐI CHÍNH XÁC!
```

Hai chi tiết sống còn trong `OrderBook::submit` và `OrderBook::cancel` đáng được mổ xẻ kỹ:

- **Vì sao cần khối con `{ ... }` cùng `.copied()` để vượt qua `E0502`**: Nếu bạn viết gộp `if let Some(k) = contra_side.keys().next()`, biến `k` có kiểu **`&Price`** đang mượn bất biến vào `self.buy_side` (hoặc `self.sell_side`). Khi bạn gọi `contra_side.get_mut(k)` ở dòng ngay dưới, Rust từ chối thẳng với lỗi **`E0502`** vì không cho phép vừa tồn tại tham chiếu đọc `k` vào cây vừa mở tham chiếu ghi `&mut` vào chính cây đó! Bằng cách bọc đoạn tìm mức giá tốt nhất trong một cặp ngoặc nhọn `{ ... }` và gọi `.copied()` để chép hẳn giá trị `i64` ra biến cục bộ `(key, fill_price)`, vòng đời của tham chiếu đọc kết thúc ngay tại dấu đóng `}` — giải phóng hoàn toàn đường cho `get_mut(&key)` ở bước khớp lệnh.
- **Xóa sạch mức giá rỗng để giữ bất biến cho `best_bid` / `best_ask`**: Nếu một lệnh khớp sạch hàng đợi cuối cùng ở mức giá `8420` (trong `submit`) hoặc bị hủy hết qua `cancel`, nhưng ta lại quên gọi `contra_side.remove(&key)` / `side_map.remove(&k)`, thì `BTreeMap` vẫn giữ lại một `VecDeque` rỗng! Hậu quả tai hại là `best_ask()` sẽ tiếp tục trả về `Some(8420)` cho một mức giá thực chất không còn một cổ phiếu nào, làm sai lệch hoàn toàn `spread()`, `mid()` và làm nghẽn vòng lặp khớp lệnh! Cả `submit` lẫn `cancel` trong `code/ch69/src/main.rs` đều dọn sạch mức giá rỗng ngay lập tức (được bảo vệ bởi bài test `cancel_removes_order_and_prunes_empty_level`). Lưu ý thêm về độ phức tạp: ở cấp độ học thuật của chương này, `cancel(id)` duyệt qua các mức giá (`O(L + Q)`) để tìm `OrderId` nhằm giữ cấu trúc gọn nhẹ một nguồn chân lý duy nhất; trong các động cơ L3 thực chiến tốc độ nano-giây ở [Chương 75](./chuong_75.md), người ta bổ sung thêm một chỉ mục phụ ánh xạ `OrderId -> (Side, Price)` để hủy lệnh trong $O(\log L)$ hoặc $O(1)$.
- **Bất biến bảo toàn khối lượng ($\text{submitted} - 2 \times \text{filled} = \text{resting}$)**: Mỗi đơn vị khớp (`Fill { quantity: q }`) đồng thời trừ `q` đơn vị khỏi *cả* lệnh tấn công đang vào sổ lẫn lệnh thụ động đang nằm chờ trên sổ — tức làm tổng khối lượng treo trên sổ giảm đi đúng `2 * q`. Bài test `quantity_is_conserved_across_fills` đẩy `60` lệnh mua/bán đan xen qua nhiều mức giá chồng lấn và khẳng định đẳng thức cân bằng này giữ vững đến từng đơn vị cuối cùng: không một cổ phiếu nào được sinh ra từ hư vô hay bốc hơi khi khớp từng phần.

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Hãy kiểm chứng thiết kế của `OrderBook` và quy tắc khớp lệnh qua ba tình huống sau:

1. Giả sử trong `OrderBook::submit`, ta xóa cặp ngoặc nhọn `{ ... }` bao quanh phần tìm `best` và giữ trực tiếp khóa tham chiếu `let k_ref = contra_side.keys().next().unwrap();` rồi gọi `contra_side.get_mut(k_ref)`. Vì sao trình kiểm tra mượn từ chối đoạn mã đó, và lỗi gì xảy ra nếu ta thử sửa bằng cách giữ nguyên `let k = *k_ref;` mà vẫn giữ `contra_side` là `&BTreeMap` cùng phạm vi với `contra_side_mut`?
2. Tại sao quy tắc khớp lệnh trả về `fill_price = 84.00` (giá của lệnh nằm sẵn trong sổ) khi lệnh bán #30 chào bán xuống tận `83.90`, và chuyện gì xảy ra với thanh khoản thị trường nếu một sàn giao dịch đảo ngược quy tắc này để khớp ở giá `83.90` của lệnh đến sau?
3. Trong hàm kiểm thử bảo toàn khối lượng, tại sao công thức lại là `submitted - 2 * filled == resting` chứ không phải `submitted - filled == resting`? Điều gì xảy ra nếu sổ lệnh có thêm thao tác hủy một lệnh có khối lượng còn lại là `r` (`cancel`)?

- **Phân tích**:
  1. Nếu giữ `k_ref: &Price`, `k_ref` mượn bất biến vào `self.buy_side` (hoặc `self.sell_side`) và còn được dùng tại đối số của `get_mut(k_ref)` — trùng chéo trực tiếp với lần mượn khả biến `&mut self.buy_side`, gây lỗi `E0502` (*Aliasing XOR Mutability*). Nếu tách ra `let k: Price = *k_ref;` (`i64` là `Copy`) nhưng vẫn gán `let contra_side = &self.buy_side;` ở phạm vi ngoài và dùng sau `get_mut`, nếu `contra_side` không còn dùng nữa thì luật NLL ([Chương 08](./chuong_08.md)) tự thu hồi mượn đọc ngay sau `*k_ref`; nhưng việc gói hẳn vào khối `{ ... }` biến ranh giới kết thúc mượn thành rõ ràng tường minh ngay cho người đọc mã.
  2. Quy tắc khớp tại giá của lệnh thụ động (*passive order price*) là **cải thiện giá** cho người đến sau: người bán #30 sẵn sàng bán từ `83.90` trở lên nhưng gặp người mua #10/#11 đang chờ ở `84.00`, nên người bán được hưởng mức giá cao hơn (`84.00`). Nếu sàn ép khớp ở `83.90`, mọi người tham gia sẽ sợ bị "hớ" khi đặt giá rộng và thu mình đặt sát mức tồi nhất hoặc rút khỏi sổ chờ, khiến chênh lệch mua-bán giãn rộng và sổ lệnh cạn kiệt thanh khoản.
  3. Mỗi giao dịch khớp luôn tiêu thụ `q` đơn vị ở **hai phía** (một lệnh mua và một lệnh bán cùng giảm `remaining()` đi `q`, tổng khối lượng mở giảm `2q`), trong khi biến `submitted` đếm tổng khối lượng của cả hai phía đưa vào sổ. Nếu có các lệnh bị hủy bỏ khi còn dư tổng khối lượng `cancelled_remaining`, công thức bảo toàn tổng quát trở thành: $\text{submitted} - 2 \times \text{filled} - \text{cancelled\_remaining} = \text{resting}$.
</details>

---

### 4. Vị Thế như Một Vị Nhóm (`Position` Monoid), Định Giá Theo Thị Trường & Gộp Song Song Tất Định

Khi động cơ khớp lệnh sinh ra hàng triệu bản ghi `Fill` trên nhiều phân vùng tài sản hoặc nhiều luồng giao dịch, câu hỏi tiếp theo của tầng kế toán và kiểm định là: **Làm thế nào tổng hợp vị thế và lãi/lỗ nhanh nhất mà vẫn bảo đảm tuyệt đối không sai lệch kết quả dù chạy tuần tự hay chia ra `16` luồng CPU song song?**

Câu trả lời nằm ở đại số trừu tượng từ [Chương 18](./chuong_18.md). Một vị thế được mô hình hóa cực kỳ tinh giản bằng một cặp hai số nguyên:

```rust
pub struct Position {
    pub quantity: i64, // >0: đang giữ (long), <0: bán khống (short), 0: phẳng
    pub cash: i64,     // tiền mặt tính bằng tick (mua giảm cash, bán tăng cash)
}
```

Mỗi giao dịch khớp `(side, price, quantity)` ánh xạ thành một delta vị thế qua `Position::from_fill(side, price, quantity)`:
- Với `Side::Buy`: $\Delta q = +q$, $\Delta c = -p \cdot q$ (nhận thêm cổ phiếu, chi tiền mặt).
- Với `Side::Sell`: $\Delta q = -q$, $\Delta c = +p \cdot q$ (giao cổ phiếu, thu tiền mặt).

Khi định nghĩa phép gộp `Position::compose(self, k)` là phép cộng từng thành phần `(self.quantity + k.quantity, self.cash + k.cash)` và phần tử rỗng `Position::EMPTY = Position { quantity: 0, cash: 0 }`, bộ ba `(Position, compose, EMPTY)` tạo thành một **Vị Nhóm Giao Hoán (*Commutative Monoid*)**:

$$\begin{aligned}
\text{Kết hợp: } & (a \cdot b) \cdot c = a \cdot (b \cdot c) \\
\text{Đơn vị: } & a \cdot \text{EMPTY} = \text{EMPTY} \cdot a = a
\end{aligned}$$

Nhờ tính chất kết hợp bất biến này, bài toán cộng dồn $N$ giao dịch không còn bị trói buộc vào thứ tự tuần tự từ trái sang phải:

```text
CÂY RÚT GỌN SONG SONG TẤT ĐỊNH NHỜ ĐỊNH LUẬT VỊ NHÓM (`chunked_position_merge_agrees`)
───────────────────────────────────────────────────────────────────────────────────────────────

   100 Fills: [f0..f6]   [f7..f13]   [f14..f20]   ...   [f91..f97]   [f98..f99]
                 │           │           │                 │            │
                 ▼           ▼           ▼                 ▼            ▼
   Lõi CPU:   (Lõi 0)     (Lõi 1)     (Lõi 2)    ...    (Lõi k)      (Lõi k+1)
               c_0         c_1         c_2               c_13         c_14
                 │           │           │                 │            │
                 └─────┬─────┘           └────────┬────────┘            │
                       ▼                          ▼                     │
                 c_0 · c_1                  c_2 · ... · c_13 ───────────┘
                       │                          │
                       └─────────────┬────────────┘
                                     ▼
                       Position cuối cùng == fold tuần tự 100%!
```

Tại bất kỳ mức giá thị trường $P$ nào, giá trị ròng quy đổi (*Mark-to-Market Net Liquidation Value*) của vị thế được tính trực tiếp bằng `position.net_value(P) = position.cash + position.quantity * P`. Nếu đã đóng hết vị thế (`quantity == 0`) — ví dụ mua `100` ở `80.00` rồi bán `100` ở `85.00` — thì `cash = +50_000` tick và `net_value(P) = 50_000` bất biến theo mọi $P$. Nếu vẫn đang giữ vị thế mở `100 @ 80.00` (`cash = -800_000`), ở mức giá thị trường `80.00` ta hòa vốn (`0`), giá lên `81.00` lãi `+10_000` tick, và giá xuống `79.00` lỗ đối xứng `-10_000` tick. Cần lưu ý một ranh giới thiết kế quan trọng: `Position` dưới dạng vị nhóm tổng hợp theo nguyên tắc **dòng tiền ròng + số lượng ròng** (*net cash + net quantity*) giữ được tính kết hợp hoàn hảo cho tổng lãi/lỗ (*Total PnL*); khi hệ thống cần tách riêng *lãi/lỗ đã thực hiện* theo giá vốn bình quân khi đảo chiều vị thế (*average cost basis* — xem [Chương 77](./chuong_77.md)), phép tính giá vốn sẽ phụ thuộc thứ tự giao dịch và không còn là vị nhóm đơn thuần nữa.

---

### 5. Động Cơ Kiểm Định Chiến Lược (`run_backtest`), Ba Bẫy Tự Lừa Mình & Ranh Giới OpenAlgo vs Rust

Tầng kiểm định quá khứ (*Backtesting Engine*) trong `code/ch69/src/main.rs` xem chiến lược giao dịch là một hàm tất định triển khai trait `Strategy`: nhận lát cắt lịch sử các cây nến **đã khép kín** `&[Candle]` cùng `&Position` hiện tại để phát ra một `Signal` (`Buy(Quantity)`, `Sell(Quantity)`, hoặc `Hold`). Để ngăn chặn hoàn toàn ba cái bẫy kinh điển khiến các báo cáo backtest đánh lừa chính tác giả của nó, vòng lặp `run_backtest` cưỡng chế một trục thời gian nghiêm ngặt theo từng cây nến:

```text
TRỤC THỜI GIAN KHỬ NHÌN TRỘM TƯƠNG LAI TRONG `run_backtest` (`ch69`)
───────────────────────────────────────────────────────────────────────────────────────────────

   Nến i-1                        Nến i (hiện tại)                    Nến i+1 (tương lai)
   ┌──────────────────────┐       ┌──────────────────────┐            ┌──────────────────────┐
   │ open, high, low,     │       │ open, high, low,     │            │ open, high, low,     │
   │ close                │       │ close                │            │ close                │
   └──────────┬───────────┘       └─┬──────────┬─────────┘            └─┬────────────────────┘
              │                     │          │                        │
   [1] Cuối nến i-1:                │          │                        │
       strategy.decide(&data[..=i-1])          │                        │
       ──► trả `pending = Some((Buy, q))`      │                        │
                                    ▼          │                        │
   [2] Đầu nến i (GIÁ MỞ CỬA `candle.open`):   │                        │
       Khớp `pending` ở giá:                   │                        │
       `fill_p = candle.open + sign * slip`    │                        │
       Trừ phí `fee_per_unit * q`              │                        │
                                               ▼                        │
   [3] Cuối nến i (GIÁ ĐÓNG CỬA `candle.close` — MỌI NẾN, KỂ CẢ HOLD!): │
       `equity = position.net_value(candle.close)`                      │
       `peak = peak.max(equity)`                                        │
       `max_dd = max_dd.max(peak - equity)`                             │
       `strategy.decide(&data[..=i], &position)` ──► `pending` mới ─────► Chờ khớp ở (i+1).open!
                                                                          (Nến cuối data[N-1] KHÔNG
                                                                           có nến N để khớp -> tự hủy!)
```

Sơ đồ trên bảo chứng ba quy tắc kỷ luật sắt:

1. **Chặn triệt để Nhìn trộm Tương lai (*Look-ahead Bias*)**: Lệnh sinh ra từ tập nến `&data[..=i]` không bao giờ được khớp tại `data[i].close` mà bị hoãn vào `pending` để khớp tại **`data[i + 1].open`** — giá mở cửa của cây nến kế tiếp. Do đó, tín hiệu phát ra ở cây nến cuối cùng `data[data.len() - 1]` sẽ không có cây nến nào phía sau để khớp và tự động rơi đi, khiến ngay cả một chiến lược `AlwaysBuy` chạy trên `30` cây nến cũng chỉ có thể thực hiện tối đa **`29` giao dịch (`data.len() - 1`)** — điều được khóa chặt bởi bài test `strategy_cannot_peek_at_the_future`.
2. **Mô hình Trượt giá và Phí giao dịch Bất đối xứng Bất lợi**: Trượt giá `slippage_ticks` luôn dịch chuyển giá khớp theo hướng bất lợi cho người giao dịch (`price = candle.open + side.sign() * slippage_ticks`): mua vào phải trả đắt hơn `+slippage_ticks`, bán ra chỉ thu về rẻ hơn `-slippage_ticks`, đồng thời trừ thêm `fee_per_unit * amount` trực tiếp vào `position.cash`. Trên chuỗi `500` nến giả lập tất định `gen_data(500, 8_000, 42)`, cùng một chiến lược `MeanCross { fast: 5, slow: 20, lot_size: 100 }` (thực hiện đúng `46` lệnh) cho kết quả thực tế cực kỳ tỉnh táo:
   - Khi `slippage = 0, fee = 0`: lãi ròng **`-22 000` tick**, sụt giảm tối đa **`29 300` tick**.
   - Khi `slippage = 2, fee = 3`: lãi ròng tụt xuống **`-45 000` tick**, sụt giảm tối đa phình lên **`49 200` tick**!
   Việc `MeanCross` thua lỗ trên một chuỗi bước đi ngẫu nhiên (*random walk*) không phải lỗi của mã nguồn mà là **bằng chứng trung thực** của một bộ kiểm định đúng đắn: trên chuỗi giá không có xu hướng thực sự, chiến lược giao cắt trung bình động chỉ liên tục mua đỉnh bán đáy giả và đốt tiền vào phí giao dịch.
3. **Đo Sụt giảm Tối đa (*Maximum Drawdown*) ở Mọi Nến Giữ Vị thế**: Nếu chỉ cập nhật `equity` và `max_dd` ở những cây nến phát sinh giao dịch, một chiến lược mua một lần rồi ngồi yên chịu đựng giá rơi tự do (`BuyOnce`) sẽ báo cáo sai sụt giảm tối đa bằng `0`! Vòng lặp của `ch69` định giá lại `position.net_value(candle.close)` và cập nhật `peak` / `max_dd` ở **mỗi cây nến** — giúp phát hiện chính xác cú rơi `800` tick trong bài test `drawdown_is_tracked_while_holding`.

Từ các bằng chứng thực nghiệm trên, câu hỏi thực tế về ranh giới kiến trúc với các nền tảng như OpenAlgo trở nên rõ ràng:

| Thành phần hệ thống | Ngôn ngữ & Kiến trúc khuyên dùng | Lý do kỹ thuật |
|---|---|---|
| **36+ trình kết nối API môi giới & Webhook** | `Python` / Tầng tích hợp ngoại vi | API môi giới thay đổi thường xuyên, phụ thuộc I/O mạng và SDK chính thức |
| **Giao diện web, bảng điều khiển & biểu đồ** | `TypeScript` / Web UI | Tối ưu cho trải nghiệm người dùng, hệ sinh thái trực quan hóa phong phú |
| **Cổng kiểm soát rủi ro trước lệnh (`Limit`)** | **`Rust`** (Typestate + `Result`) | Biến lỗi vận hành và vượt rào rủi ro thành lỗi biên dịch không tốn chi phí chạy |
| **Sổ lệnh & Động cơ khớp lệnh (`OrderBook`)** | **`Rust`** (`BTreeMap` + `VecDeque`, không GC) | Loại bỏ dừng GC ở phân vị `p99.9`, bảo chứng bất biến bảo toàn khối lượng |
| **Bộ kiểm định trên dữ liệu lớn (`run_backtest`)** | **`Rust`** (Vị nhóm + song song `rayon`) | Nhanh hơn hàng chục lần, tái lập tất định 100%, gộp lãi lỗ song song không sai số |

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Hãy kiểm chứng các nguyên lý về Vị nhóm `Position` và Bộ kiểm định chiến lược qua ba câu hỏi sau:

1. Giả sử một lập trình viên thêm trường `last_trade_price: Price` vào `Position` và viết `compose` cập nhật `last_trade_price = k.last_trade_price`. Cấu trúc mới này còn thỏa mãn các luật của Vị nhóm (*Monoid*) hay không?
2. Trong `run_backtest`, tại sao ta phải khởi tạo `let mut peak = i64::MIN;` thay vì `let mut peak = 0;`? Và điều gì xảy ra nếu một chiến lược vừa có giao dịch thua ngay nến đầu rồi đường vốn chỉ đi xuống âm mãi?
3. Trong bài test `drawdown_is_tracked_while_holding`, chuỗi giá giảm dần theo công thức `p = 1_000 - 10 * i` cho `i in 0..10`. Tại sao `BuyOnce` mua ở nến `i = 0` nhưng giá trị cuối cùng lại bằng `-800` và `max_drawdown = 800` (chứ không phải `-900` và `900`)?

- **Phân tích**:
  1. Phép cập nhật "lấy phần tử bên phải" vẫn giữ **tính kết hợp** (`(a·b)·c = a·(b·c) = c`), nhưng **vi phạm luật đơn vị phải** (`a.compose(EMPTY)` sẽ ghi đè `last_trade_price` của `a` bằng giá trị giả của `EMPTY` trừ khi gói trong `Option` hoặc `Last` monoid!). Hơn nữa, việc gộp từ `16` khối dữ liệu song song sẽ phụ thuộc vào thứ tự đúng của từng khối — không giao hoán nữa.
  2. Giá trị ròng ban đầu ở nến `0` (khi chưa có lệnh nào khớp) là `0`, nên ngay ở nến `0` câu lệnh `peak = peak.max(equity)` sẽ đẩy `peak` từ `i64::MIN` lên `0` (hoặc giá trị equity đầu tiên nếu đổi logic khởi tạo). Đặt `i64::MIN` bảo đảm `peak` luôn được gán từ điểm thực đầu tiên của đường vốn, không bao giờ giả định sai mốc đỉnh ngay cả khi đường vốn xuất phát từ một số âm (ví dụ khi nạp vị thế mở đang lỗ vào kiểm định).
  3. Tại nến `i = 0` (`p = 1_000`), `BuyOnce` trả về `Signal::Buy(10)`. Do quy tắc chống nhìn trộm tương lai, lệnh này **không khớp tại `i = 0`** mà được đặt vào `pending` và thực sự khớp ở **giá mở cửa nến `i = 1`**, tức `p = 1_000 - 10 × 1 = 990`! Đến cuối chuỗi ở nến `i = 9`, giá đóng cửa là `p = 1_000 - 10 × 9 = 910`. Do đó lỗ ròng đúng bằng `(910 - 990) × 10 = -800`, và sụt giảm từ đỉnh `0` xuống `-800` bằng đúng `800`.
</details>

---

### 6. Đối Chiếu Liên Ngôn Ngữ (`C/C++` vs `Python` vs `Go` vs `Rust 2024`) & Chuẩn Mực *Effective Rust*

Bảng dưới đây đối chiếu trực tiếp bốn hệ sinh thái ngôn ngữ thường dùng để xây dựng hệ thống giao dịch và công cụ định lượng trên cùng sáu yêu cầu kỹ thuật cốt lõi của chương này:

| Tiêu chí kỹ thuật | `C / C++` | `Python` | `Go` | `Rust 2024` (`ch69`) |
|---|---|---|---|---|
| **Biểu diễn tiền tệ** | Dùng `int64_t` thủ công; tràn phép nhân `a * b` là **Hành vi Bất định (UB)** | Mặc định dùng `float` (`f64`) nếu không bật `Decimal` (chậm hơn `~20–50×`) | Phải tự cẩn thận tránh `float64`; phép nhân `int64` tràn quay vòng âm thầm | `Price = i64` + `checked_mul()` buộc xử lý tràn số tường minh |
| **An toàn vòng đời lệnh** | `enum` hoặc cờ `bool` kiểm tra lúc chạy; dễ gửi trùng con trỏ lệnh | Đối tượng động thay đổi trạng thái lúc chạy; lỗi gọi sai pha chỉ lộ khi test tới nhánh đó | `struct` + cờ trạng thái; không có `move semantics` chặn dùng lại lệnh đã gửi | **Typestate `Order<Draft/RiskChecked/Sent>` + Move**: gửi trùng/nhảy cóc lỗi biên dịch (`E0599`/`E0382`) |
| **Độ trễ đuôi (`p99.9`)** | Tuyệt vời (không GC), nhưng rủi ro hỏng bộ nhớ/treo nếu dính UB | Kém (GIL + GC + cấp phát đối tượng từng lệnh chậm) | Có GC; dừng quét heap tăng độ trễ đuôi khi sổ lệnh chứa hàng triệu đối tượng | Tuyệt vời (không GC), kiểm soát chính xác kích thước `Order` = `64` byte |
| **Sổ lệnh & Tính tất định** | `std::map` + `std::deque` ổn định nhưng cẩn thận vòng đời iterator khi xóa mức giá | `dict` giữ thứ tự chèn (không phải thứ tự giá!); cần `sortedcontainers` | `map` duyệt theo thứ tự **cố tình ngẫu nhiên**; không có `BTreeMap` chuẩn | `BTreeMap` + `VecDeque` chuẩn `std`, tất định 100%, Borrow Checker chặn iterator lỗi (`E0502`) |
| **Gộp vị thế song song** | Tự chia vùng nhớ và khóa mutex / atomic dễ vướng *data race* | Dữ liệu lớn phải đẩy sang C/NumPy/Polars mới tận dụng được đa nhân | Goroutine + channel nhưng trình biên dịch không bắt *data race* lúc biên dịch | Vị nhóm `Position::compose` kết hợp tính chất sở hữu cho phép gộp song song an toàn tuyệt đối |
| **An toàn bộ nhớ** | Tự quản lý thủ công; dễ *Use-After-Free* khi hủy lệnh khỏi hàng đợi | An toàn nhờ GC | An toàn nhờ GC | An toàn 100% không cần GC, `0` `unsafe` |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Tính tiền và khóa mức giá bằng số thực dấu phẩy động**:
   - ❌ **Đối mẫu**: Dùng `f64` cho `price`, `cash`, hoặc bọc `OrderedFloat<f64>` làm khóa sổ lệnh — khiến `0.1 + 0.2 != 0.3`, tách một mức giá thành nhiều hàng đợi khác nhau và tích lũy sai số kế toán không đối soát được.
   - ✅ **Chuẩn mực**: Quy đổi mọi đại lượng tiền tệ về số nguyên đơn vị nhỏ nhất (`Price = i64` tick), tách dấu bằng `unsigned_abs()` khi hiển thị số âm, và dùng `checked_mul` tại mọi ranh giới tính giá trị lệnh.
2. **Dùng cờ `bool` hoặc phương thức `&mut self` cho trạng thái lệnh**:
   - ❌ **Đối mẫu**: Lưu `struct Order { is_checked: bool, is_sent: bool }` rồi kiểm tra `assert!(order.is_checked && !order.is_sent)` ở khắp mọi nơi — vừa tốn chi phí kiểm tra lặp lại lúc chạy vừa để lọt lỗi gửi đúp hoặc nhảy cóc tới tận lúc chạy trên thị trường thật.
   - ✅ **Chuẩn mực**: Mã hóa từng giai đoạn thành kiểu rỗng `Order<Draft>`, `Order<RiskChecked>`, `Order<Sent>` với `PhantomData`, khóa hàm chuyển `transition` ở phạm vi riêng tư, và dùng `send(self)` theo giá trị để tiêu thụ lệnh ngay khi gửi.
3. **Giữ tham chiếu `&Price` từ cây `BTreeMap` khi cần sửa đổi chính cây đó**:
   - ❌ **Đối mẫu**: Giữ `let key = self.sell_side.keys().next();` rồi gọi `self.sell_side.get_mut(key.unwrap())` trong cùng phạm vi sống của tham chiếu đọc, kích hoạt xung đột `E0502` (hoặc cố dùng `unsafe` lách qua).
   - ✅ **Chuẩn mực**: Đặt đoạn đọc tìm mức giá tốt nhất trong một khối con `{ ... }` và gọi `.copied()` để chép hẳn giá trị khóa `Price` (`Copy`, `8` byte) ra ngoài trước khi mượn `&mut` để khớp và xóa mức giá rỗng.
4. **Dùng `HashMap` hoặc `std::time::SystemTime` trong lõi khớp lệnh và kiểm định**:
   - ❌ **Đối mẫu**: Dùng `HashMap` cho sổ lệnh hoặc gọi `SystemTime::now()` / PRNG không hạt giống bên trong `run_backtest`, khiến các lần phát lại nhật ký hay chạy hồi quy cho kết quả khác nhau không thể gỡ lỗi.
   - ✅ **Chuẩn mực**: Dùng cấu trúc có thứ tự tất định `BTreeMap` + `VecDeque`, truyền dữ liệu lịch sử hoặc hạt giống cố định từ ngoài vào, giữ hàm `Strategy::decide` hoàn toàn thuần túy theo lịch sử đã đóng.
5. **Khớp lệnh ở giá đóng cửa của chính nến ra tín hiệu và bỏ qua phí/trượt giá**:
   - ❌ **Đối mẫu**: Cho phép chiến lược nhìn `data[i].close` rồi khớp ngay tại `data[i].close` với phí `0`, chỉ cập nhật sụt giảm khi có lệnh mới, tạo ra những đường vốn giả tưởng không bao giờ tồn tại ngoài thực tế.
   - ✅ **Chuẩn mực**: Thực thi tín hiệu của nến `i` tại `data[i + 1].open + side.sign() * slippage_ticks`, trừ phí trên từng đơn vị, và định giá lại đường vốn cùng `max_drawdown` tại mọi nến (bao gồm cả nến đứng yên).

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Thay vì đổ toàn bộ hơn `1.100` dòng mã nguồn vào một khối khổng lồ khó theo dõi, năm thí nghiệm độc lập dưới đây bóc tách từng trụ cột của crate `ch69` thành năm chương trình Rust 2024 thuần `std` ngắn gọn, biên dịch và chạy trực tiếp để bạn quan sát tận mắt từng bất biến.

### Thí nghiệm 1: Số học Tiền tệ Nguyên tử (`Price = i64`), Bẫy `f64` & Định dạng Dấu Âm An toàn

Thí nghiệm này chứng minh sai số cộng dồn của `0.1f64` và `0.01f64`, đồng thời kiểm chứng hàm `tick_to_string` giữ nguyên dấu âm cho các mức giá/lãi lỗ nhỏ hơn `100` tick (`-5` -> `"-0.05"`).

```rust
type Price = i64; // 1 tick = 0,01 đơn vị tiền

fn tick_to_string(t: Price) -> String {
    // Tách dấu RIÊNG trước khi chia: với t = -5, `t / 100 == 0` sẽ đánh mất dấu `-`!
    let sign = if t < 0 { "-" } else { "" };
    let abs = t.unsigned_abs();
    format!("{sign}{}.{:02}", abs / 100, abs % 100)
}

fn main() {
    let sum_ten: f64 = (0..10).map(|_| 0.1f64).sum();
    let sum_thousand: f64 = (0..1000).map(|_| 0.01f64).sum();
    assert_ne!(sum_ten, 1.0);
    assert_ne!(sum_thousand, 10.0);

    let exact_ticks: Price = (0..1000).map(|_| 1i64).sum();
    assert_eq!(exact_ticks, 1000);
    assert_eq!(tick_to_string(exact_ticks), "10.00");
    assert_eq!(tick_to_string(-5), "-0.05");
    assert_eq!(tick_to_string(-8_450), "-84.50");

    println!("Thí nghiệm 1 OK: f64×10 = {sum_ten:.20}, tick -5 = {}", tick_to_string(-5));
}
```

### Thí nghiệm 2: Máy Trạng Thái Typestate `Order<State>` & Cổng Kiểm Tra Rủi Ro `Limit::check`

Thí nghiệm này đóng gói `Order<State>` trong mô-đun `domain` với hàm chuyển trạng thái riêng tư `transition`, chứng minh chi phí bộ nhớ `0` byte của `PhantomData<State>` và kiểm chứng các lỗi `RiskError` gồm cả trường hợp tràn tích `checked_mul` lẫn bán khống vượt trần vị thế.

```rust
mod domain {
    use std::marker::PhantomData;

    pub type Price = i64;
    pub type Quantity = i64;
    pub type OrderId = u64;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Side { Buy, Sell }

    impl Side {
        pub fn sign(self) -> i64 {
            match self { Side::Buy => 1, Side::Sell => -1 }
        }
    }

    #[derive(Debug, Clone, Copy)] pub struct Draft;
    #[derive(Debug, Clone, Copy)] pub struct RiskChecked;
    #[derive(Debug, Clone, Copy)] pub struct Sent;

    #[derive(Debug)]
    pub struct Order<State> {
        pub id: OrderId,
        pub symbol: String,
        pub side: Side,
        pub price: Price,
        pub quantity: Quantity,
        pub filled: Quantity,
        _state: PhantomData<State>,
    }

    impl Order<Draft> {
        pub fn new(id: OrderId, symbol: &str, side: Side, price: Price, quantity: Quantity) -> Self {
            Self { id, symbol: symbol.to_string(), side, price, quantity, filled: 0, _state: PhantomData }
        }
    }

    impl<S> Order<S> {
        fn transition<Next>(self) -> Order<Next> {
            Order {
                id: self.id, symbol: self.symbol, side: self.side,
                price: self.price, quantity: self.quantity, filled: self.filled,
                _state: PhantomData,
            }
        }
    }

    impl Order<RiskChecked> {
        pub fn send(self) -> Order<Sent> { self.transition() }
    }

    #[derive(Debug, PartialEq)]
    pub enum RiskError {
        NonPositiveQuantity(Quantity),
        NonPositivePrice(Price),
        ExceedsMaxValue { value: i64, limit: i64 },
        ExceedsMaxPosition { position_after: i64, limit: i64 },
        UnknownSymbol(String),
    }

    pub struct Limit {
        pub max_order_value: i64,
        pub max_position: i64,
        pub allowed_symbols: Vec<String>,
    }

    impl Limit {
        pub fn check(&self, order: Order<Draft>, current_pos: i64) -> Result<Order<RiskChecked>, RiskError> {
            if order.quantity <= 0 { return Err(RiskError::NonPositiveQuantity(order.quantity)); }
            if order.price <= 0 { return Err(RiskError::NonPositivePrice(order.price)); }
            if !self.allowed_symbols.contains(&order.symbol) {
                return Err(RiskError::UnknownSymbol(order.symbol));
            }
            let value = order.price.checked_mul(order.quantity).unwrap_or(i64::MAX);
            if value > self.max_order_value {
                return Err(RiskError::ExceedsMaxValue { value, limit: self.max_order_value });
            }
            let position_after = current_pos + order.side.sign() * order.quantity;
            if position_after.abs() > self.max_position {
                return Err(RiskError::ExceedsMaxPosition { position_after, limit: self.max_position });
            }
            Ok(order.transition())
        }
    }
}

use domain::{Draft, Limit, Order, RiskChecked, RiskError, Sent, Side};

fn main() {
    assert_eq!(std::mem::size_of::<Order<Draft>>(), std::mem::size_of::<Order<RiskChecked>>());
    assert_eq!(std::mem::size_of::<Order<RiskChecked>>(), std::mem::size_of::<Order<Sent>>());

    let limits = Limit {
        max_order_value: 1_000_000,
        max_position: 500,
        allowed_symbols: vec!["VNM".into()],
    };
    let ok = limits.check(Order::new(1, "VNM", Side::Buy, 8_500, 100), 0).unwrap();
    let sent: Order<Sent> = ok.send();
    assert_eq!(sent.id, 1);

    // Tràn i64 không thể lọt qua cổng rủi ro nhờ `checked_mul`
    let overflow_err = limits.check(Order::new(2, "VNM", Side::Buy, 4_000_000_000, 5_000_000_000), 0).unwrap_err();
    assert!(matches!(overflow_err, RiskError::ExceedsMaxValue { value: i64::MAX, .. }));

    // Bán khống từ 0 vượt quá -500 cũng bị chặn
    let short_err = limits.check(Order::new(3, "VNM", Side::Sell, 100, 600), 0).unwrap_err();
    assert_eq!(short_err, RiskError::ExceedsMaxPosition { position_after: -600, limit: 500 });
    println!("Thí nghiệm 2 OK: Typestate 0-byte & cổng rủi ro chặn mọi biến thể lỗi!");
}
```

### Thí nghiệm 3: Sổ Lệnh Giới Hạn `OrderBook`, Đảo Dấu `BTreeMap`, Cải Thiện Giá & Bảo Toàn Khối Lượng

Thí nghiệm này cài đặt lõi `MiniBook` sử dụng `BTreeMap<i64, VecDeque<MiniOrder>>` (khóa âm cho bên mua), khối `{ ... }` tách mượn tránh `E0502`, và kiểm chứng trực tiếp ba bất biến: ưu tiên giá–thời gian, cải thiện giá tại mức thụ động, và phương trình bảo toàn `submitted - 2 * filled == resting` trên `60` lệnh đan xen.

```rust
use std::collections::{BTreeMap, VecDeque};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Side { Buy, Sell }

struct MiniOrder { id: u64, side: Side, price: i64, qty: i64, filled: i64 }
impl MiniOrder {
    fn remaining(&self) -> i64 { self.qty - self.filled }
}

struct Fill { passive_id: u64, price: i64, qty: i64 }

#[derive(Default)]
struct MiniBook {
    buy_side: BTreeMap<i64, VecDeque<MiniOrder>>,  // khóa âm: giá CAO nhất ở đầu
    sell_side: BTreeMap<i64, VecDeque<MiniOrder>>, // khóa dương: giá THẤP nhất ở đầu
}

impl MiniBook {
    fn submit(&mut self, mut ord: MiniOrder) -> Vec<Fill> {
        let mut fills = Vec::new();
        let contra_is_sell = ord.side == Side::Buy;
        while ord.remaining() > 0 {
            let best = {
                let contra = if contra_is_sell { &self.sell_side } else { &self.buy_side };
                contra.keys().next().copied().and_then(|k| {
                    let level_p = if contra_is_sell { k } else { -k };
                    let crosses = if contra_is_sell { level_p <= ord.price } else { level_p >= ord.price };
                    crosses.then_some((k, level_p))
                })
            };
            let Some((key, fill_price)) = best else { break };
            let contra = if contra_is_sell { &mut self.sell_side } else { &mut self.buy_side };
            let queue = contra.get_mut(&key).unwrap();
            while ord.remaining() > 0 {
                let Some(head) = queue.front_mut() else { break };
                let amt = ord.remaining().min(head.remaining());
                ord.filled += amt;
                head.filled += amt;
                fills.push(Fill { passive_id: head.id, price: fill_price, qty: amt });
                if head.remaining() == 0 { queue.pop_front(); }
            }
            if queue.is_empty() { contra.remove(&key); }
        }
        if ord.remaining() > 0 {
            let key = if ord.side == Side::Buy { -ord.price } else { ord.price };
            let side_map = if ord.side == Side::Buy { &mut self.buy_side } else { &mut self.sell_side };
            side_map.entry(key).or_default().push_back(ord);
        }
        fills
    }
    fn resting_qty(&self) -> i64 {
        self.buy_side.values().chain(self.sell_side.values())
            .flat_map(|q| q.iter().map(MiniOrder::remaining))
            .sum()
    }
}

fn main() {
    let mut book = MiniBook::default();
    book.submit(MiniOrder { id: 10, side: Side::Buy, price: 8_400, qty: 100, filled: 0 });
    book.submit(MiniOrder { id: 11, side: Side::Buy, price: 8_400, qty: 200, filled: 0 });
    let fills = book.submit(MiniOrder { id: 30, side: Side::Sell, price: 8_390, qty: 250, filled: 0 });
    assert_eq!(fills.len(), 2);
    assert_eq!((fills[0].passive_id, fills[0].qty, fills[0].price), (10, 100, 8_400));
    assert_eq!((fills[1].passive_id, fills[1].qty, fills[1].price), (11, 150, 8_400));

    let mut stress = MiniBook::default();
    let (mut submitted, mut filled) = (0i64, 0i64);
    for i in 0..60u64 {
        let side = if i % 2 == 0 { Side::Buy } else { Side::Sell };
        let price = 100 + ((i * 7) % 11) as i64 - 5;
        let qty = 10 + (i % 13) as i64;
        submitted += qty;
        filled += stress.submit(MiniOrder { id: i, side, price, qty, filled: 0 })
            .iter().map(|f| f.qty).sum::<i64>();
    }
    assert_eq!(submitted - 2 * filled, stress.resting_qty());
    println!("Thí nghiệm 3 OK: ưu tiên giá-thời gian, cải thiện giá & bảo toàn khối lượng = {}!", stress.resting_qty());
}
```

### Thí nghiệm 4: Vị Thế như Một Vị Nhóm (`Position::compose`) & Gộp Khối Song Song

Thí nghiệm này xác minh các luật Vị nhóm (tính kết hợp và đơn vị hai phía), đối chiếu phép gộp tuần tự với phép chia khối kích thước `7` trên `100` lệnh khớp liên tiếp, và kiểm tra định giá vị thế mở/đóng.

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Position { quantity: i64, cash: i64 }

impl Position {
    const EMPTY: Self = Self { quantity: 0, cash: 0 };
    fn compose(self, rhs: Self) -> Self {
        Self { quantity: self.quantity + rhs.quantity, cash: self.cash + rhs.cash }
    }
    fn from_fill(is_buy: bool, price: i64, qty: i64) -> Self {
        let s = if is_buy { 1 } else { -1 };
        Self { quantity: s * qty, cash: -s * price * qty }
    }
    fn net_value(self, mark_price: i64) -> i64 {
        self.cash + self.quantity * mark_price
    }
}

fn main() {
    let a = Position::from_fill(true, 8_400, 100);
    let b = Position::from_fill(false, 8_500, 60);
    let c = Position::from_fill(true, 8_450, 20);
    assert_eq!(a.compose(b).compose(c), a.compose(b.compose(c)));
    assert_eq!(a.compose(Position::EMPTY), a);
    assert_eq!(Position::EMPTY.compose(a), a);

    let fills: Vec<Position> = (0..100i64)
        .map(|i| Position::from_fill(i % 3 != 0, 100 + i % 7, 1 + i % 5))
        .collect();
    let seq = fills.iter().fold(Position::EMPTY, |acc, &p| acc.compose(p));
    let chunked = fills.chunks(7)
        .map(|ch| ch.iter().fold(Position::EMPTY, |acc, &p| acc.compose(p)))
        .fold(Position::EMPTY, Position::compose);
    assert_eq!(seq, chunked);

    assert_eq!(a.compose(b).net_value(8_500), 10_000); // Đóng 60 lãi 6000 + giữ 40 lời 4000 = 10000 tick
    println!("Thí nghiệm 4 OK: gộp tuần tự == gộp khối = {seq:?}");
}
```

### Thí nghiệm 5: Động Cơ Kiểm Định Không Nhìn Trộm Tương Lai, Trượt Giá–Phí & Sụt Giảm Tối Đa

Thí nghiệm cuối cùng dựng lại vòng lặp `run_backtest` tất định trên dữ liệu `gen_data(500, 8_000, 42)`, tái hiện chính xác sự sụp đổ lợi nhuận từ `-22 000` tick xuống `-45 000` tick khi thêm `2` tick trượt giá và `3` tick phí/đơn vị, đồng thời chứng minh bất biến chống nhìn trộm tương lai (`AlwaysBuy` chỉ khớp tối đa `data.len() - 1` lệnh) và theo dõi sụt giảm trên nến giữ vị thế.

```rust
#[derive(Clone, Copy)]
struct Candle { open: i64, close: i64 }

#[derive(Clone, Copy)]
enum Signal { Buy(i64), Sell(i64), Hold }

fn gen_closes(n: usize, start: i64, seed: u64) -> Vec<Candle> {
    let (mut s, mut p) = (seed, start);
    (0..n).map(|_| {
        s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let open = p;
        p = (p + ((s >> 33) % 41) as i64 - 20).max(1);
        Candle { open, close: p }
    }).collect()
}

fn backtest(
    data: &[Candle],
    mut decide: impl FnMut(&[Candle], i64) -> Signal,
    slip: i64,
    fee: i64,
) -> (i64, usize, i64) {
    let (mut qty, mut cash, mut trades) = (0i64, 0i64, 0usize);
    let (mut peak, mut max_dd) = (i64::MIN, 0i64);
    let mut pending: Option<(i64, i64)> = None;
    for (i, c) in data.iter().enumerate() {
        if let Some((sign, amt)) = pending.take() && amt > 0 {
            let p = c.open + sign * slip;
            qty += sign * amt;
            cash -= sign * p * amt + fee * amt;
            trades += 1;
        }
        let equity = cash + qty * c.close;
        peak = peak.max(equity);
        max_dd = max_dd.max(peak - equity);
        pending = match decide(&data[..=i], qty) {
            Signal::Buy(q) => Some((1, q)),
            Signal::Sell(q) => Some((-1, q)),
            Signal::Hold => None,
        };
    }
    let last_p = data.last().map_or(0, |c| c.close);
    (cash + qty * last_p, trades, max_dd)
}

fn main() {
    let data = gen_closes(500, 8_000, 42);
    let mean_cross = |hist: &[Candle], pos: i64| -> Signal {
        if hist.len() < 20 { return Signal::Hold; }
        let avg = |k: usize| hist[hist.len() - k..].iter().map(|c| c.close).sum::<i64>() / k as i64;
        let (fast, slow) = (avg(5), avg(20));
        if fast > slow && pos <= 0 { Signal::Buy(100) }
        else if fast < slow && pos > 0 { Signal::Sell(pos) }
        else { Signal::Hold }
    };

    let ideal = backtest(&data, mean_cross, 0, 0);
    let actual = backtest(&data, mean_cross, 2, 3);
    assert_eq!(ideal, (-22_000, 46, 29_300));
    assert_eq!(actual, (-45_000, 46, 49_200));

    let (_, always_trades, _) = backtest(&data[..30], |_, _| Signal::Buy(1), 0, 0);
    assert_eq!(always_trades, 29);
    println!("Thí nghiệm 5 OK: ideal={ideal:?} | actual={actual:?} | anti-lookahead={always_trades}/30");
}
```

> **Mã nguồn dự án hoàn chỉnh (`code/ch69/src/main.rs`)**: Triển khai trọn vẹn cả sáu tầng của hệ thống giao dịch thuật toán bằng Rust 2024 thuần `std` (`0` phụ thuộc ngoài, không có `#[allow(dead_code)]`) cùng **`27` bài kiểm thử đơn vị tất định**. Chạy chương trình minh họa và toàn bộ kiểm thử từ thư mục `code/` bằng `cargo run -p ch69` và `cargo test -p ch69`, hoặc biên dịch kiểm tra độc lập bằng `rustc --edition 2024 --test -D warnings code/ch69/src/main.rs`.

### Giải phẫu Kiến trúc Crate `ch69` & Bất biến Kỹ thuật

Crate [code/ch69/src/main.rs](./code/ch69/src/main.rs) tổ chức mã nguồn thành sáu phần rạch ròi kết nối nối tiếp thành một đường ống khép kín kèm bộ test `27` trường hợp kiểm chứng từng bất biến:

1. **Tầng Số học Nguyên thủy (`Price`, `Quantity`, `OrderId`, `tick_to_string`, `Side`)**: Định danh tiền tệ là số nguyên `i64` tick (`1 tick = 0,01`), cung cấp `Side::opposite` / `Side::sign`, và giữ dấu âm ổn định ở `tick_to_string` qua `unsigned_abs()` (`2` bài test: `integer_money_has_no_drift`, `tick_display_handles_negatives`).
2. **Tầng Vòng đời Typestate (`Draft`, `RiskChecked`, `Sent`, `Order<State>`)**: Đóng gói chuyển pha `transition<Next>` ở phạm vi riêng tư, mở duy nhất `.send()` trên `Order<RiskChecked>` để nhận `self` theo giá trị, và bỏ `PartialEq` để tôn trọng danh tính lệnh theo `OrderId`.
3. **Tầng Cổng Rủi ro (`RiskError`, `Limit::check`)**: Kiểm tra lần lượt năm điều kiện trước giao dịch (`NonPositiveQuantity`, `NonPositivePrice`, `UnknownSymbol`, `ExceedsMaxValue` dùng `checked_mul`, và `ExceedsMaxPosition` kiểm tra đối xứng cả bán khống), chuyển `Order<Draft>` thành `Result<Order<RiskChecked>, RiskError>` (`2` bài test: `risk_gate_blocks_each_violation_kind`, `position_limit_covers_the_short_side_too`).
4. **Tầng Sổ Lệnh & Động cơ Khớp lệnh (`Fill`, `OrderBook`)**: Kết hợp `BTreeMap<Price, VecDeque<Order<Sent>>>` (khóa âm cho `buy_side`, dương cho `sell_side`), tách khối `{ ... }` với `.copied()` tránh xung đột mượn `E0502`, thực thi ưu tiên giá–thời gian kèm cải thiện giá, dọn sạch mức giá rỗng khi khớp hết hoặc `cancel`, và cung cấp `best_bid`, `best_ask`, `spread`, `mid`, `qty_at`, `total_order_book` (`10` bài test phủ mọi tình huống biên, quét đa tầng, hủy lệnh và bảo toàn khối lượng `submitted - 2 * filled == resting`).
5. **Tầng Kế toán Vị thế (`Position`)**: Cài đặt vị nhóm giao hoán `(Position, compose, EMPTY)` kèm `from_fill` và `net_value` để tổng hợp lãi/lỗ tất định cả khi chạy song song (`4` bài test: `position_obeys_monoid_laws`, `chunked_position_merge_agrees`, `buy_then_sell_higher_is_profitable`, `open_position_is_marked_to_market`).
6. **Tầng Kiểm định Chiến lược (`Candle`, `Signal`, `Strategy`, `MeanCross`, `BacktestResult`, `run_backtest`, `gen_data`)**: Tách rạch ròi nến ra quyết định (`&data[..=i]`) khỏi nến khớp lệnh (`data[i + 1].open`), áp dụng trượt giá bất đối xứng và phí, đo sụt giảm tối đa tại mọi nến (bao gồm nến giữ vị thế), và sinh dữ liệu LCG 64-bit tất định (`9` bài test bao phủ tính tái lập, chống nhìn trộm tương lai, thiệt hại chi phí và drawdown trên nến giữ).

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Trong quá trình mở rộng sổ lệnh hoặc viết mã khách gọi các API typestate của `ch69`, đây là những lỗi biên dịch và lỗi logic đặc trưng nhất cùng nguyên nhân gốc rễ:

| Lỗi / Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân trong hệ thống giao dịch | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **E0599** | `no method named send found for struct Order<Draft>` | **Tính năng bảo vệ!** Cố gửi trực tiếp `Order<Draft>` ra sàn mà chưa đi qua cổng kiểm soát rủi ro `Limit::check`. | Chuyển qua `let checked = limits.check(draft, current_pos)?;` trước khi gọi `.send()`. |
| **E0382** | `use of moved value: checked` (hoặc `sent`) | Cố gửi cùng một lệnh hai lần (`checked.send()` lặp lại, hoặc gọi `book.submit(sent)` hai lần). | Đúng như thiết kế — mỗi lệnh chỉ gửi được đúng một lần; tạo `Order` mới với `OrderId` mới nếu muốn đặt tiếp. |
| **E0277** | `` `PendingMarker` doesn't implement `Debug` `` | Gọi `.unwrap_err()` hoặc `dbg!` lên `Result<Order<S>, E>` khi kiểu nhãn trạng thái `S` quên `#[derive(Debug)]` (`#[derive(Debug)]` trên `Order<S>` đòi `S: Debug`). | Gắn `#[derive(Debug, Clone, Copy)]` cho mọi kiểu nhãn trạng thái typestate, hoặc tự cài `Debug` thủ công cho `Order<S>`. |
| **E0502** | `cannot borrow *sell_side as mutable because it is also borrowed as immutable` | Giữ khóa tham chiếu `Option<&Price>` từ `sell_side.keys().next()` rồi gọi `sell_side.get_mut(best_key)` trong cùng phạm vi sống. | Bọc phép tìm khóa tốt nhất vào một khối `{ ... }` riêng và gọi `.copied()` để chép `Price` (`i64`) ra trước khi mượn `&mut`. |
| **E0624** | `method transition is private` | Mã ở mô-đun ngoài cố gọi trực tiếp `order.transition::<RiskChecked>()` để vượt rào cổng kiểm tra rủi ro `Limit::check`. | Không mở `pub` cho `transition`; luôn đi qua `Limit::check` ở biên hệ thống. |
| *Sai số kế toán* | Lệch vài xu hoặc sai khớp giá sau hàng nghìn giao dịch | Dùng `f64` cho giá cả, tiền mặt hoặc làm khóa sổ lệnh. | Chuyển toàn bộ sang số nguyên tick (`i64`) và dùng `checked_mul` khi tính giá trị lệnh. |
| *Lãi giả tạo khi backtest* | Chiến lược sinh lãi đều bất thường trên bước ngẫu nhiên | Nhìn trộm tương lai (khớp ở `data[i].close`) hoặc đặt `slippage_ticks = 0, fee = 0`. | Khớp lệnh quyết định ở cuối nến `i` tại `data[i + 1].open`, cộng trượt giá và phí thực tế. |

### Chẩn đoán Thực tế từ `rustc --edition 2024`

Đoạn mã sau cố tình kích hoạt đồng thời cả bốn rào chắn tĩnh của hệ thống giao dịch (`E0599`, `E0277`, `E0382`, `E0502`) khi biên dịch với `rustc --edition 2024`:

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (dùng `rust,ignore` để minh họa chẩn đoán):
use std::collections::{BTreeMap, VecDeque};
use std::marker::PhantomData;

#[derive(Debug)]
struct Draft;
#[derive(Debug)]
struct RiskChecked;
struct Sent;
struct PendingMarker; // quên #[derive(Debug)]

#[derive(Debug)]
struct Order<State> {
    id: u64,
    _state: PhantomData<State>,
}

impl Order<RiskChecked> {
    fn send(self) -> Order<Sent> {
        Order { id: self.id, _state: PhantomData }
    }
}

fn check_pending() -> Result<Order<PendingMarker>, &'static str> {
    Err("vuot han muc")
}

fn double_send(checked: Order<RiskChecked>) {
    let _first = checked.send();
    let _second = checked.send();
}

fn naive_submit(sell_side: &mut BTreeMap<i64, VecDeque<u64>>) {
    if let Some(best_key) = sell_side.keys().next() {
        let q = sell_side.get_mut(best_key);
        let _ = (best_key, q);
    }
}

fn main() {
    let draft = Order::<Draft> { id: 1, _state: PhantomData };
    let _sent = draft.send();
    let _err = check_pending().unwrap_err();
    let _ = double_send;
    let _ = naive_submit;
}
```

Đầu ra chẩn đoán thu được trực tiếp từ `rustc --edition 2024 --crate-type bin --emit=metadata`:

```text
error[E0599]: no method named `send` found for struct `Order<Draft>` in the current scope
  --> /tmp/ch69_err_demo.rs:41:23
   |
12 | struct Order<State> {
   | ------------------- method `send` not found for this struct
...
41 |     let _sent = draft.send();
   |                       ^^^^ method not found in `Order<Draft>`
   |
   = note: the method was found for `Order<RiskChecked>`

error[E0277]: `PendingMarker` doesn't implement `Debug`
    --> /tmp/ch69_err_demo.rs:42:32
     |
  42 |     let _err = check_pending().unwrap_err();
     |                                ^^^^^^^^^^ the trait `Debug` is not implemented for `PendingMarker`
     |
help: the trait `Debug` is conditionally implemented for `Order<State>`
    --> /tmp/ch69_err_demo.rs:11:10
     |
  11 | #[derive(Debug)]
     |          ^^^^^
  12 | struct Order<State> {
     |              ----- unsatisfied requirement introduced here: `PendingMarker: Debug`
note: required for `Order<PendingMarker>` to implement `Debug`
    --> /tmp/ch69_err_demo.rs:12:8
     |
  11 | #[derive(Debug)]
     |          ----- in this derive macro expansion
  12 | struct Order<State> {
     |        ^^^^^ ----- type parameter would need to implement `Debug`
     = help: consider manually implementing `Debug` to avoid undesired bounds caused by "imperfect derives"
     = note: to learn more, visit <https://github.com/rust-lang/rust/issues/26925>
note: required by a bound in `Result::<T, E>::unwrap_err`
    --> /usr/local/Cellar/rust/1.100.1/lib/rustlib/src/rust/library/core/src/result.rs:1325:12
     |
 574 | impl<T, E> Result<T, E> {
...
1323 |     pub fn unwrap_err(self) -> E
1324 |     where
1325 |         T: fmt::Debug,
     |            ^^^^^^^^^^ required by this bound in `Result::<T, E>::unwrap_err`
help: consider annotating `PendingMarker` with `#[derive(Debug)]`
     |
   9 + #[derive(Debug)]
  10 | struct PendingMarker; // quên #[derive(Debug)]
     |

error[E0382]: use of moved value: `checked`
  --> /tmp/ch69_err_demo.rs:29:19
   |
27 | fn double_send(checked: Order<RiskChecked>) {
   |                ------- move occurs because `checked` has type `Order<RiskChecked>`, which does not implement the `Copy` trait
28 |     let _first = checked.send();
   |                          ------ `checked` moved due to this method call
29 |     let _second = checked.send();
   |                   ^^^^^^^ value used here after move
   |
note: `Order::<RiskChecked>::send` takes ownership of the receiver `self`, which moves `checked`
  --> /tmp/ch69_err_demo.rs:18:13
   |
18 |     fn send(self) -> Order<Sent> {
   |             ^^^^

error[E0502]: cannot borrow `*sell_side` as mutable because it is also borrowed as immutable
  --> /tmp/ch69_err_demo.rs:34:17
   |
33 |     if let Some(best_key) = sell_side.keys().next() {
   |                             --------- immutable borrow occurs here
34 |         let q = sell_side.get_mut(best_key);
   |                 ^^^^^^^^^^^^^^^^^^^^^^^^^^^ mutable borrow occurs here
35 |         let _ = (best_key, q);
   |                  -------- immutable borrow later used here

error: aborting due to 4 previous errors

Some errors have detailed explanations: E0277, E0382, E0502, E0599.
For more information about an error, try `rustc --explain E0277`.
```

Chú ý dòng gợi ý *"imperfect derives"* ngay trong thông báo của `E0277`: vì `#[derive(Debug)]` trên `struct Order<State>` tự động thêm ràng buộc `State: Debug` ngay cả khi `_state` chỉ là `PhantomData<State>`, việc quên `#[derive(Debug)]` trên bất kỳ nhãn trạng thái nào sẽ chặn luôn các phương thức yêu cầu `Order<State>: Debug` như `.unwrap_err()`. Nhờ chẩn đoán trực tiếp của `rustc`, cả bốn lỗi logic nguy hiểm nhất của hệ thống giao dịch đều bị dập tắt ngay trước khi chương trình kịp chạy một dòng nào.

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 6 Điểm cốt lõi cần ghi nhớ

1. **Tiền tệ phải là số nguyên tick (`i64`)**: `f64` không biểu diễn chính xác `0.1` hay `0.01`, tách dấu khi định dạng qua `unsigned_abs()` giữ nguyên dấu trừ cho các giá trị âm nhỏ hơn `100` tick, và `checked_mul` ngăn lỗi tràn nhân lọt qua cổng rủi ro.
2. **Typestate và `PhantomData` khóa chặt vòng đời lệnh với chi phí `0` byte**: `Order<Draft>` không thể bỏ qua `Limit::check`, `Order<RiskChecked>` tiêu thụ `self` khi gọi `send()`, và hàm `transition` riêng tư bảo đảm không có đường vòng.
3. **Sổ lệnh `BTreeMap` + `VecDeque` thực thi ưu tiên giá–thời gian và bảo toàn khối lượng**: Khóa âm cho `buy_side` giúp lấy mua cao nhất và bán thấp nhất trong một mô hình thống nhất, quy tắc cải thiện giá khớp tại giá lệnh thụ động, và mọi giao dịch giữ cân bằng `submitted - 2 * filled == resting`.
4. **Vị thế là Vị nhóm giao hoán (`Position`)**: `compose` kết hợp và có phần tử đơn vị `Position::EMPTY`, bảo chứng gộp lãi/lỗ song song theo từng khối dữ liệu cho kết quả trùng khớp tuyệt đối với gộp tuần tự.
5. **Bộ kiểm định trung thực chống nhìn trộm tương lai và đo sụt giảm mọi nến**: Tín hiệu quyết định trên `&data[..=i]` chỉ được khớp tại `data[i + 1].open` kèm trượt giá bất lợi và phí giao dịch, còn `max_drawdown` phải theo dõi liên tục kể cả khi đang ngồi giữ vị thế.
6. **Phân vai kiến trúc rõ ràng**: Để tầng tích hợp môi giới linh hoạt cho ngôn ngữ kịch bản và dùng Rust cho những thành phần nhạy độ trễ đuôi (`p99.9`), bất biến kiểu tĩnh và kiểm định dữ liệu lớn.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Mở rộng loại lệnh `Market`, `IOC` và `FOK` cho `OrderBook`)**:
   Sử dụng `OrderBook`, `Order`, `Draft`, `RiskChecked`, `Sent`, `Side`, `Price`, `Quantity` và `Fill` trong crate `ch69`:
   - Định nghĩa `pub enum OrderKind { Limit, Market, Ioc, Fok }`.
   - Cài đặt `fillable_quantity(&self, side: Side, price: Price) -> Quantity` chỉ đọc dùng `take_while` trên `BTreeMap` đã sắp thứ tự để đếm tổng khối lượng có thể khớp tới giới hạn `price`, sau đó viết `submit_with_kind(&mut self, order: Order<Sent>, kind: OrderKind) -> Vec<Fill>` xử lý đúng `Market`, `Ioc` (hủy phần dư sau khi khớp) và `Fok` (từ chối sạch nếu `fillable_quantity < order.quantity`).
   - Viết `#[test]` kiểm chứng lệnh `Fok` thiếu thanh khoản giữ nguyên sổ lệnh và lệnh `Ioc` khớp một phần rồi tự hủy phần dư.

2. **Bài tập 2 (Trung bình — Chiến lược Hồi quy về Trung bình dùng Độ lệch Tuyệt đối Trung bình `MAD`)**:
   Sử dụng `Strategy`, `Candle`, `Position`, `Signal`, `Price`, `Quantity`, `MeanCross`, `run_backtest` và `gen_data` trong crate `ch69`:
   - Xây dựng `pub struct MeanReversion { pub window: usize, pub k: i64, pub lot_size: Quantity }` cài đặt `Strategy`: tính trung bình đóng cửa `avg` và độ lệch tuyệt đối trung bình `mad` hoàn toàn bằng số nguyên `i64` trên cửa sổ `window` nến gần nhất; trả `Signal::Buy` khi `price < avg - k * mad` (và chưa giữ vị thế mua) hoặc `Signal::Sell` khi `price > avg + k * mad` (và đang giữ vị thế mua).
   - Viết `#[test]` so sánh `MeanReversion` và `MeanCross` trên cùng dữ liệu `gen_data(500, 8_000, 42)` cùng chi phí `(2, 3)` để kiểm chứng độ dài `equity_curve` và quan sát tác động của chi phí giao dịch lên hai chiến lược.

3. **Bài tập 3 (Nâng cao — Nhật ký Sự kiện `LoggedOrderBook` theo Nguyên tắc Ghi-Trước WAL & Phát lại Tất định)**:
   Sử dụng `OrderBook`, `Order`, `Draft`, `RiskChecked`, `Sent`, `OrderId`, `Side`, `Price`, `Quantity` và `Fill` trong crate `ch69`:
   - Định nghĩa `pub enum Event { OrderReceived { id: OrderId, side: Side, price: Price, quantity: Quantity }, OrderCancelled { id: OrderId } }` và `pub struct LoggedOrderBook { pub book: OrderBook, pub log: Vec<Event> }`.
   - Cài đặt `submit`, `cancel` (luôn ghi `Event` vào `self.log` **trước** khi biến đổi `self.book`), và hàm tĩnh `replay(log: &[Event]) -> OrderBook`.
   - Viết `#[test]` nạp và hủy đan xen `1.000` lệnh vào `LoggedOrderBook`, sau đó phát lại từ `s.log` và khẳng định `best_bid`, `best_ask`, `total_order_book` cùng `qty_at` ở mọi mức giá khớp nhau `100%`.

---

### Gợi ý & Lời giải

<details><summary><b>Bài tập 1 — Gợi ý</b></summary>

- **Thị trường (`Market`)**: chuyển thành lệnh giới hạn với giá cực trị `i64::MAX` cho `Side::Buy` và `1` cho `Side::Sell`, sau đó hủy phần dư nếu sổ cạn thanh khoản trước khi khớp đủ.
- **IOC**: gọi `self.submit(order)` bình thường, giữ lại `id` trước khi move vào `submit`, rồi nếu còn dư thì gọi `self.cancel(id)` để không bao giờ nằm lại sổ.
- **FOK**: dùng `fillable_quantity()` duyệt `take_while` trên phía đối ứng trước khi chạm vào `self.submit` — chỉ khi đủ khối lượng mới cho khớp.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OrderKind {
    Limit,
    Market,
    Ioc,
    Fok,
}

impl OrderBook {
    /// Tính trước khối lượng khớp được mà KHÔNG sửa sổ — cần cho FOK.
    pub fn fillable_quantity(&self, side: Side, price: Price) -> Quantity {
        let contra_side = match side {
            Side::Buy => &self.sell_side,
            Side::Sell => &self.buy_side,
        };
        contra_side
            .iter()
            .take_while(|(key, _)| match side {
                Side::Buy => **key <= price,   // bên bán lưu giá dương
                Side::Sell => -**key >= price, // bên mua lưu giá âm
            })
            .flat_map(|(_, queue)| queue.iter().map(|o| o.remaining()))
            .sum()
    }

    pub fn submit_with_kind(&mut self, mut order: Order<Sent>, kind: OrderKind) -> Vec<Fill> {
        // Lệnh thị trường = lệnh giới hạn với giá cực đoan
        if kind == OrderKind::Market {
            order.price = if order.side == Side::Buy { i64::MAX } else { 1 };
        }
        // FOK: kiểm tra TRƯỚC, không khớp một phần nào
        if kind == OrderKind::Fok && self.fillable_quantity(order.side, order.price) < order.quantity {
            return Vec::new();
        }

        let id = order.id;
        let fills = self.submit(order);

        // IOC và thị trường: phần dư KHÔNG được nằm lại sổ
        if matches!(kind, OrderKind::Ioc | OrderKind::Market) {
            self.cancel(id);
        }
        fills
    }
}

#[test]
fn ioc_and_fok_never_rest_on_book() {
    let sent = |id, side, price, qty| {
        Order::<Draft>::new(id, "VNM", side, price, qty)
            .transition::<RiskChecked>()
            .send()
    };
    let mut book = OrderBook::new();
    book.submit(sent(1, Side::Sell, 100, 10));
    // FOK cần 20 nhưng chỉ có 10 → không khớp gì, sổ giữ nguyên
    assert!(book.submit_with_kind(sent(2, Side::Buy, 100, 20), OrderKind::Fok).is_empty());
    assert_eq!(book.qty_at(Side::Sell, 100), 10);
    // IOC khớp 10, phần dư 10 bị hủy chứ không nằm lại bên mua
    let fills = book.submit_with_kind(sent(3, Side::Buy, 100, 20), OrderKind::Ioc);
    assert_eq!(fills.iter().map(|f| f.quantity).sum::<i64>(), 10);
    assert_eq!(book.best_bid(), None);
}
```

Chú ý `take_while` chứ không phải `filter`: vì `BTreeMap` đã sắp thứ tự, gặp mức giá đầu tiên **không** khớp được nghĩa là mọi mức sau cũng không khớp được. Dừng sớm thay vì duyệt hết sổ giúp giữ chi phí tỷ lệ theo số mức giá chạm tới thay vì tổng kích thước sổ.
</details>

<details><summary><b>Bài tập 2 — Gợi ý</b></summary>

Tính trung bình `avg` và độ lệch tuyệt đối trung bình `mad` trên cửa sổ `window` nến gần nhất bằng phép chia nguyên `i64`. Mua khi `price < avg - k * mad` và chưa giữ vị thế mua; bán đóng khi `price > avg + k * mad` và đang giữ vị thế dương. Nhớ giữ kỷ luật làm tròn sạch hoàn toàn bằng số nguyên giống phần lõi của chương để kết quả tái lập trên mọi kiến trúc CPU.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
pub struct MeanReversion {
    pub window: usize,
    pub k: i64, // số lần độ lệch để coi là "bất thường"
    pub lot_size: Quantity,
}

impl Strategy for MeanReversion {
    fn name(&self) -> &str {
        "Hồi quy về trung bình"
    }

    fn decide(&mut self, history: &[Candle], position: &Position) -> Signal {
        if history.len() < self.window {
            return Signal::Hold;
        }
        let window = &history[history.len() - self.window..];
        let n = self.window as i64;
        let avg: Price = window.iter().map(|c| c.close).sum::<Price>() / n;

        // Độ lệch tuyệt đối trung bình — toàn số nguyên, ít nhạy với dị biệt hơn σ
        let mad: i64 = window.iter().map(|c| (c.close - avg).abs()).sum::<i64>() / n;
        let price = history.last().unwrap().close;
        let threshold = self.k * mad;

        if price < avg - threshold && position.quantity <= 0 {
            Signal::Buy(self.lot_size) // rẻ bất thường → mua
        } else if price > avg + threshold && position.quantity > 0 {
            Signal::Sell(position.quantity) // đắt bất thường → chốt
        } else {
            Signal::Hold
        }
    }
}

#[test]
fn compare_two_strategies_on_same_data() {
    let data = gen_data(500, 8_000, 42);
    let mut mr = MeanReversion { window: 20, k: 1, lot_size: 100 };
    let mut mc = MeanCross { fast: 5, slow: 20, lot_size: 100 };
    let a = run_backtest(&data, &mut mr, 2, 3);
    let b = run_backtest(&data, &mut mc, 2, 3);
    println!("MR: {} / {} lệnh / sụt {}", a.last_value, a.num_trades, a.max_drawdown);
    println!("MC: {} / {} lệnh / sụt {}", b.last_value, b.num_trades, b.max_drawdown);
    assert_eq!(a.equity_curve.len(), b.equity_curve.len());
}
```

Khi chạy cả hai chiến lược trên cùng dữ liệu và cùng chi phí, đừng bao giờ chọn chiến lược chỉ vì nó thắng trên một hạt giống duy nhất. Hãy đổi hạt giống của `gen_data` và chạy lại: nếu thứ hạng đảo lộn hoàn toàn, đó là dấu hiệu của **khớp quá mức (*overfitting*)** vào nhiễu ngẫu nhiên thay vì phát hiện quy luật thật.
</details>

<details><summary><b>Bài tập 3 — Gợi ý</b></summary>

Trong `LoggedOrderBook::submit` và `cancel`, thực hiện theo nguyên tắc ghi-trước (*Write-Ahead Logging* của [Chương 34](./chuong_34.md)): đẩy biến thể `Event` vào `self.log` **trước** khi gọi `self.book.submit(order)` hoặc `self.book.cancel(id)`. Điều kiện tiên quyết để `replay(&s.log)` tái tạo trạng thái giống hệt bản gốc là động cơ khớp lệnh phải hoàn toàn tất định (dùng `BTreeMap` thay vì `HashMap`, không đọc đồng hồ hệ thống).
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    OrderReceived { id: OrderId, side: Side, price: Price, quantity: Quantity },
    OrderCancelled { id: OrderId },
}

#[derive(Default)]
pub struct LoggedOrderBook {
    pub book: OrderBook,
    pub log: Vec<Event>,
}

impl LoggedOrderBook {
    pub fn submit(&mut self, order: Order<Sent>) -> Vec<Fill> {
        // GHI NHẬT KÝ TRƯỚC khi thay đổi trạng thái — nếu sập giữa chừng,
        // nhật ký vẫn đủ để dựng lại. Đây là nguyên tắc WAL của Chương 34.
        self.log.push(Event::OrderReceived {
            id: order.id,
            side: order.side,
            price: order.price,
            quantity: order.quantity,
        });
        self.book.submit(order)
    }

    pub fn cancel(&mut self, id: OrderId) -> bool {
        self.log.push(Event::OrderCancelled { id });
        self.book.cancel(id)
    }

    /// Dựng lại toàn bộ sổ chỉ từ nhật ký. Không cần ảnh chụp trạng thái nào.
    pub fn replay(log: &[Event]) -> OrderBook {
        let mut book = OrderBook::new();
        for event in log {
            match event {
                Event::OrderReceived { id, side, price, quantity } => {
                    let order = Order::<Draft>::new(*id, "VNM", *side, *price, *quantity)
                        .transition::<RiskChecked>()
                        .send();
                    book.submit(order);
                }
                Event::OrderCancelled { id } => {
                    book.cancel(*id);
                }
            }
        }
        book
    }
}

#[test]
fn replaying_the_log_rebuilds_the_book() {
    let mut s = LoggedOrderBook::default();
    for i in 0..1000u64 {
        let side = if i % 2 == 0 { Side::Buy } else { Side::Sell };
        let price = 100 + ((i * 7) % 11) as i64 - 5;
        let order = Order::<Draft>::new(i, "VNM", side, price, 10 + (i % 13) as i64)
            .transition::<RiskChecked>()
            .send();
        s.submit(order);
        if i % 17 == 0 {
            s.cancel(i / 2);
        }
    }
    let rebuilt = LoggedOrderBook::replay(&s.log);
    assert_eq!(rebuilt.best_bid(), s.book.best_bid());
    assert_eq!(rebuilt.best_ask(), s.book.best_ask());
    assert_eq!(rebuilt.total_order_book(), s.book.total_order_book());
    for price in 90..=110 {
        assert_eq!(rebuilt.qty_at(Side::Buy, price), s.book.qty_at(Side::Buy, price));
        assert_eq!(rebuilt.qty_at(Side::Sell, price), s.book.qty_at(Side::Sell, price));
    }
}
```

Thứ tự ghi nhật ký trước rồi mới biến đổi trạng thái giúp toàn bộ sổ lệnh khôi phục được trạng thái xác định ngay cả sau sự cố nguồn điện, đồng thời cung cấp vết kiểm toán từng sự kiện cho tầng đối soát và gỡ lỗi sau giao dịch.
</details>

---

## Tài liệu gốc & Đọc thêm

1. Barry Johnson — *Algorithmic Trading and DMA* (4Myeloma Press, 2010): cơ chế Limit Order Book (Price-Time Priority) & Matching Engine.
2. Martin D. Gould, Mason A. Porter, Stacy Williams, Mark McDonald, Daniel J. Fenn & Sam D. Howison — *Limit Order Books* (Quantitative Finance 13(11), 2013).
3. Ernest P. Chan — *Quantitative Trading: How to Build Your Own Algorithmic Trading Business*, 2nd ed. (Wiley, 2021).
