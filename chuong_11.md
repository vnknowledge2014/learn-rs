# Chương 11: Xử lý lỗi chuyên nghiệp: Panic! vs Result<T, E> và Toán tử `?` (Error Handling: Panic vs Result and the `?` Operator)

## Giới thiệu & Mục tiêu học tập

Ngày 18 tháng 11 năm 2025, mạng lưới phân phối nội dung toàn cầu của **Cloudflare** hứng chịu một sự cố gián đoạn diện rộng khiến lưu lượng web trên hơn ba trăm trung tâm dữ liệu trả về lỗi máy chủ hàng loạt trong nhiều giờ liền. Theo báo cáo hậu kiểm chính thức, nguyên nhân khởi phát từ một thay đổi phân quyền trong cụm cơ sở dữ liệu nội bộ làm truy vấn siêu dữ liệu của hệ thống Bot Management xuất ra các dòng trùng lặp, khiến tệp đặc trưng (*feature file*) phình to vượt quá giới hạn cấp phát trước `200` mục của máy chủ proxy thế hệ mới **FL2** viết bằng **Rust**. Trớ trêu thay, hệ thống không hề vấp phải lỗi tràn bộ đệm hay tham nhũng bộ nhớ như các sự cố C/C++ truyền thống; Rust đã giữ an toàn bộ nhớ tuyệt đối. Thảm họa xảy ra chỉ vì ở ranh giới đọc tệp đặc trưng, lập trình viên đã gọi phương thức **`.unwrap()`** lên giá trị `Result` thay vì kiểm tra nhánh lỗi và hạ cấp về bản cấu hình tốt gần nhất — biến một sai lệch cấu hình hoàn toàn có thể phục hồi thành lệnh **`panic!`** đánh sập liên tiếp các luồng xử lý lưu lượng thực tế.

Lùi lại gần ba thập kỷ trước đó, ngày 04 tháng 6 năm 1996, tên lửa **Ariane 5 Chuyến bay 501** của Cơ quan Vũ trụ châu Âu tự hủy trên bầu trời chỉ `37` giây sau khi rời bệ phóng, gây thiệt hại ước tính khoảng `370` triệu USD. Thủ phạm cũng nằm ở quyết định bỏ qua xử lý ngoại lệ: một hàm chuyển đổi từ số thực `64-bit` sang số nguyên có dấu `16-bit` bị tràn ngưỡng do quỹ đạo gia tốc mới của Ariane 5, phát sinh ngoại lệ phần cứng không được bắt giữ vì mã nguồn cũ thừa hưởng từ Ariane 4 mặc định giả sử giá trị này không bao giờ vượt giới hạn. Cả hai biến cố lịch sử cùng chỉ ra một chân lý cốt lõi trong kỹ nghệ hệ thống: **an toàn bộ nhớ không tự động mang lại tính sẵn sàng (*availability*) nếu bạn đặt sai ranh giới giữa lỗi phải phục hồi và lỗi buộc dừng khẩn cấp**. Sau khi làm chủ kiến trúc bộ nhớ và quyền sở hữu ở [Chương 05](./chuong_05.md) và [Chương 06](./chuong_06.md), cơ chế mượn ở [Chương 07](./chuong_07.md), cấu trúc dữ liệu ở [Chương 09](./chuong_09.md), cùng kiểu liệt kê `enum` và `Option<T>` tại [Chương 10](./chuong_10.md), chương này trang bị cho bạn toàn bộ hệ sinh thái xử lý lỗi của **Rust 2024** — đặt nền móng trực tiếp cho hệ thống Trait ở [Chương 12](./chuong_12.md) và các phép biến đổi hàm tử hai ngôi, đơn nguyên trong [Chương 17](./chuong_17.md) và [Chương 19](./chuong_19.md) (tra cứu thuật ngữ chuẩn hóa Việt–Anh tại [GLOSSARY.md](./GLOSSARY.md)).

Mục tiêu học tập của chương này:
- Phân biệt rạch ròi lỗi không thể phục hồi dùng `panic!` và lỗi phục hồi được dùng `Result<T, E>`.
- Phân tích cơ chế Xổ cuộn Ngăn xếp, chiến lược Abort, Drop RAII và cô lập biên `catch_unwind`.
- Làm chủ thuộc tính `#[must_use]`, các phương thức mở gói an toàn và bẫy đánh giá háo hức của `unwrap_or`.
- Thiết kế toán tử `?`, cầu chuyển đổi `From::from` và chuỗi nguyên nhân qua `std::error::Error`.
- Tối ưu bố cục RAM của `Result` bằng Niche Optimization và xử lý lô nguyên tử hoặc phân tách.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Hãy hình dung kiến trúc xử lý sự cố của Rust thông qua ba cơ chế an toàn quen thuộc trong vận hành thực tế: một tuyến đường sắt cao tốc có hệ thống phanh khẩn cấp, một cây ATM ngân hàng giao tiếp bằng biên lai có cấu trúc, và một người trợ lý văn thư biết chuyển hồ sơ hỏng lên cấp trên ngay lập tức.

```text
┌───────────────────────────────────────────────────────────────────────────────────────┐
│                  HÌNH TƯỢNG ĐỜI SỐNG VỀ XỬ LÝ LỖI TRONG RUST 2024                     │
├───────────────────────────────────────────────────────────────────────────────────────┤
│   CẦU ĐƯỜNG SẮT BỊ SẬP    │     CÂY RÚT TIỀN ATM        │    TRỢ LÝ VĂN THƯ MẪN CÁN   │
│      (Macro panic!)       │       (Kiểu Result<T, E>)   │         (Toán tử ?)         │
│                           │                             │                             │
│ - Phát hiện ray gãy phía  │ - Khách bấm rút 5 triệu VND │ - Đường ray Xanh (Ok):      │
│   trước: KHÔNG THỂ ĐI!    │ - Đủ tiền -> Ok(5_000_000)  │   bóc tách hồ sơ đưa sếp    │
│ - Giật phanh khẩn cấp     │ - Thiếu tiền -> Trả thẻ +   │   ký bước tiếp theo         │
│   dừng đoàn tàu ngay      │   Err(InsufficientBalance)  │ - Đường ray Đỏ (Err):       │
│ - Nhân viên toa xe dọn    │ - Máy KHÔNG phát nổ; khách  │   dừng quy trình, chuyển    │
│   dẹp hành lý theo thứ tự │   có thể chọn số tiền nhỏ   │   đổi mẫu báo cáo (From)    │
│   ngược (Stack Unwinding) │   hơn hoặc hủy giao dịch    │   và trình sếp ngay lập tức │
└───────────────────────────┴─────────────────────────────┴─────────────────────────────┘
```

- **Cầu đường sắt gãy nhịp (`panic!`)**: Khi đoàn tàu đang chạy với vận tốc `300 km/h` và bác lái tàu phát hiện nhịp cầu bắc qua vực sâu đã bị lũ cuốn trôi, đây không phải tình huống thương lượng hay thử lại. Mọi nỗ lực tiếp tục chạy sẽ đưa cả đoàn tàu rơi xuống vực — tương đương với việc một cấu trúc dữ liệu cốt lõi trong bộ nhớ đã phá vỡ bất biến toán học nội tại mà phần mềm tự hứa bảo vệ. Hành động đúng duy nhất là giật cần phanh khẩn cấp (`panic!`). Tuy nhiên, khác với vụ nổ mất kiểm soát trong ngôn ngữ C khi xảy ra lỗi bộ nhớ, hệ thống an toàn trên tàu Rust vẫn kịp đóng khóa van điện, thu dọn hành lý từng toa theo thứ tự từ toa cuối lên đầu tàu (**Xổ cuộn Ngăn xếp — *Stack Unwinding*** và gọi hàm `Drop`) trước khi dừng hẳn tiến trình. Và nếu giữa các toa có gắn khớp nối giảm chấn (**`catch_unwind`**), sự cố hỏng hóc ở một toa tách biệt có thể được cô lập ngay tại khớp nối đó để đầu máy chính không bị kéo sập theo.
- **Cây ATM ngân hàng (`Result<T, E>`)**: Khi khách hàng đưa thẻ vào cây ATM và nhập yêu cầu rút `5.000.000 VND`, việc tài khoản chỉ còn `100.000 VND`, nhập sai ký tự chữ cái, hoặc thẻ đang tạm khóa an ninh đều là **tình huống hoàn toàn lường trước được trong thực tế vận hành**. Một cây ATM thiết kế đúng chuẩn không bao giờ tự cắt cầu dao nổ sập nguồn điện chỉ vì khách gõ nhầm số tiền. Thay vào đó, giao dịch luôn trả về một trong hai kết quả rời nhau rõ ràng: hoặc `Ok(tiền_mặt)` khi mọi điều kiện thỏa mãn, hoặc `Err(PaymentError::InsufficientBalance { balance, requested })` nêu đích xác lý do thất bại dưới dạng cấu trúc dữ liệu để màn hình hiển thị thông báo lịch sự và giữ nguyên trạng thái tài khoản an toàn.
- **Người trợ lý văn thư trên hệ thống đường ray kép (Toán tử `?` — *Railway-Oriented Programming*)**: Một quy trình xử lý thanh toán thực tế hiếm khi chỉ có một bước, mà là chuỗi nối tiếp: đọc cấu hình mạng, phân tích chuỗi số tiền, kiểm tra hạn mức, rồi trừ số dư. Nếu tự tay viết lệnh kiểm tra `match` lồng nhau bốn tầng cho từng bước, logic nghiệp vụ chính sẽ chìm nghỉm dưới hàng chục dòng kiểm tra lỗi. Toán tử **`?`** đóng vai trò người trợ lý đứng tại mỗi ngã rẽ của **hai đường ray song song** (*đường ray Xanh `Ok`* và *đường ray Đỏ `Err`*): nếu hồ sơ ở bước hiện tại hợp lệ (`Ok(val)`), trợ lý bóc lấy lõi `val` đặt sẵn lên bàn để bạn đi tiếp trên đường ray Xanh; ngay khi bước đó phát sinh sự cố (`Err(e)`), trợ lý lập tức bẻ ghi sang đường ray Đỏ, đi qua trạm chuyển đổi mẫu đơn **`From::from(e)`** để quy đổi sang loại báo cáo chung của cấp trên, rồi nộp thẳng lên hàm gọi mà không chạy thêm bất kỳ dòng lệnh nào ở phía sau.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Ranh giới Sinh tử: `panic!` vs `Result<T, E>` và Hợp đồng Bất biến

Trong các ngôn ngữ dùng cơ chế ném ngoại lệ (*Exception*) như Python, Java hay C#, sự phân biệt giữa "lỗi lập trình" và "lỗi dữ liệu môi trường" thường bị làm mờ vì cả hai cùng đi qua một cơ chế `try / catch` duy nhất. Hệ quả là người gọi hàm không thể nhìn vào chữ ký hàm để biết hàm đó có thể thất bại vì nguyên nhân gì, và rất dễ bỏ sót một trường hợp ngoại lệ dẫn tới sập toàn bộ tiến trình ở tầng trên cùng. **Rust 2024** áp đặt một ranh giới kiến trúc minh bạch ngay từ chữ ký hàm bằng hai cơ chế hoàn toàn tách biệt: **`panic!`** dành cho **lỗi bất khả phục hồi (*unrecoverable errors*)** và **`Result<T, E>`** dành cho **lỗi có thể phục hồi (*recoverable errors*)**.

Câu hỏi quan trọng nhất mà mọi kỹ sư Rust phải trả lời chính xác là: *khi nào một sự cố thuộc về `panic!`, và khi nào nó bắt buộc phải trả về `Result`?* Quy tắc vàng dựa trên khái niệm **Hợp đồng Bất biến (*Invariant Contract*)**:

1. **Dùng `Result<T, E>` tại mọi ranh giới tiếp xúc với thế giới bên ngoài hoặc đầu vào không đáng tin cậy**:
   - Dữ liệu người dùng nhập từ bàn phím, giao diện web, tham số dòng lệnh hoặc JSON API.
   - Tệp cấu hình đọc từ ổ đĩa, luồng mạng, biến môi trường, cơ sở dữ liệu hay dịch vụ nội bộ khác (nhớ lại sự cố Cloudflare ngày 18/11/2025: ngay cả dữ liệu sinh ra bởi một dịch vụ nội bộ trong cùng công ty vẫn là đầu vào bên ngoài đối với tiến trình proxy).
   - Tài nguyên phần cứng hữu hạn có thể cạn kiệt hoặc bị tranh chấp: hết dung lượng đĩa, mất kết nối TCP, số dư tài khoản không đủ, mã tài khoản không tồn tại, hoặc phép tính số học trên dữ liệu người dùng có nguy cơ tràn số.
   - Điểm mạnh tuyệt đối của `Result<T, E>` là **mã hóa khả năng thất bại vào chính hệ thống kiểu tĩnh**: trình biên dịch ép người gọi phải xử lý tường minh hai nhánh `Ok` và `Err` trước khi chạm được vào giá trị `T`.
2. **Chỉ dùng `panic!` (hoặc `assert!`, `unreachable!`) khi một bất biến nội bộ bị phá vỡ — tức dấu hiệu của một *bug lập trình***:
   - Chỉ số mảng nằm ngoài độ dài thực tế (`slice[index]` khi vượt `len`): nếu một thuật toán sắp xếp đã tính sai chỉ số biên, tiếp tục đọc vùng nhớ bừa bãi sẽ phá hủy tính đúng đắn dữ liệu hoặc tạo lỗ hổng an toàn bộ nhớ.
   - Vi phạm điều kiện tiên quyết nội bộ sau khi dữ liệu đã vượt qua lớp kiểm tra ở biên ngoài. Ví dụ trong `code/ch11/src/main.rs`, cấu trúc `GatewayConfig::parse_from_reader` trả về `Result<GatewayConfig, ConfigError>` để từ chối giá trị `daily_fee_bps > 10_000` ngay lúc nạp cấu hình. Khi đã vào tới hàm nội bộ `compute_fee_bps_invariant(amount, fee_bps)`, giả thiết `fee_bps <= 10_000` trở thành bất biến toán học của lõi tính phí: nếu tham số nội bộ này vẫn vượt `10_000`, chứng tỏ chính lập trình viên đã sửa đổi nhầm luồng gọi nội bộ và bỏ qua lớp kiểm chứng — khi đó `assert!(fee_bps <= MAX_FEE_BPS)` kích hoạt `panic!` là hoàn toàn chính xác.
   - Trong bài kiểm thử đơn vị (`#[test]`), mẫu thử nhanh (*prototype*), hoặc khi tác giả đã **chứng minh tĩnh bằng mắt và cấu trúc mã** rằng nhánh `Err` bất khả thi về mặt toán học — ví dụ `"127.0.0.1".parse::<std::net::IpAddr>()` (dù vậy, ngay cả trong trường hợp này, dùng `.expect("chuỗi IP loopback hằng số luôn hợp lệ")` vẫn chuẩn mực hơn `.unwrap()` trống rỗng vì nó ghi lại giả định kiến trúc cho người đọc mã sau này).

> **Bài học kiến trúc từ sự cố `.unwrap()` trong sản xuất**:
> Mỗi lần bạn gõ `.unwrap()` trên một `Result`, bạn đang ký một tờ cam kết ngầm với trình biên dịch rằng: *"Tôi khẳng định 100% rằng nhánh `Err` ở đây không bao giờ xảy ra; nếu nó vẫn xảy ra, tôi cho phép tiến trình sập ngay lập tức thay vì trả lỗi lên tầng trên."* Nếu dữ liệu đó có thể chịu ảnh hưởng từ người dùng, từ mạng, từ cơ sở dữ liệu hay từ một tệp cấu hình thay đổi theo thời gian, lời cam kết đó chắc chắn sai. Trong mã nguồn thương mại, hãy bật luật kiểm tra tĩnh của `clippy` (`#![warn(clippy::unwrap_used)]` hoặc kiểm soát chặt tại ranh giới đầu vào) để chuyển mọi lỗ hổng sập tiến trình thành giá trị `Result` có thể kiểm chứng.

---

### 2. Giải phẫu `panic!`: *Stack Unwinding*, `panic = "abort"`, Thứ tự `Drop` & `catch_unwind`

Khi một câu lệnh gọi macro `panic!("thông điệp")` (hoặc kích hoạt qua `assert!`, `.unwrap()` trên `Err`, chia cho `0`, hay truy cập ngoài biên mảng), Rust không hành xử cẩu thả như lệnh `exit(1)` hay lỗi `SIGSEGV` trong ngôn ngữ C. Mặc định, trình biên dịch sinh mã để kích hoạt quy trình **Xổ cuộn Ngăn xếp (*Stack Unwinding*)**.

Hãy quan sát từng bước dịch chuyển của con trỏ Ngăn xếp (`SP`) và trình tự gọi hàm hủy `Drop::drop` trong hệ thống ba khung hàm lồng nhau (`main -> run_isolated_step -> closure_worker`) giống như thiết kế của `code/ch11/src/main.rs`:

```text
TRẠNG THÁI NGĂN XẾP TRƯỚC VÀ TRONG KHI XỔ CUỘN (STACK UNWINDING vs EARLY `?` RETURN)

Khung Ngăn xếp (từ đáy lên đỉnh)             Hành động khi gặp `panic!` ở đỉnh
──────────────────────────────────────────    ──────────────────────────────────────────────
[Frame 1] main()
   └── trace_log: Rc<RefCell<Vec<...>>>   ◄── (4) Khớp nối catch_unwind chặn lại! Chuyển
                                                  payload panic thành Err(...) an toàn.
[Frame 2] run_isolated_step()
   └── catch_unwind(AssertUnwindSafe(...))◄── (3) Dừng xổ cuộn tại ranh giới cô lập!
       │
[Frame 3] closure_worker()                    (2) Xổ cuộn đi ngược qua Frame 3 theo LIFO:
   ├── _outer_guard = DropTracer("outer_session")  ──► gọi Drop::drop() thứ HAI!
   ├── _inner_guard = DropTracer("inner_tx_lock")  ──► gọi Drop::drop() ĐẦU TIÊN!
   └── panic!("Bất biến giả lập bị phá vỡ")   ◄── (1) In Panic Hook ra stderr + khởi động Unwind
```

Quá trình Xổ cuộn Ngăn xếp thực thi ba đảm bảo quan trọng tại thời điểm chạy:

1. **Chạy Panic Hook trước khi tháo khung hàm**: Đầu tiên, luồng thực thi gọi hàm móc (*panic hook*) mặc định để in ra vị trí tệp, số dòng, thông điệp lỗi và dấu vết ngăn xếp nếu biến môi trường chạy **`RUST_BACKTRACE=1`** (hoặc **`RUST_BACKTRACE=full`**) được bật. Cần lưu ý dứt khoát: `RUST_BACKTRACE` là **biến môi trường lúc thực thi chương trình**, hoàn toàn không phải cờ truyền cho trình biên dịch `rustc`; tệp nhị phân biên dịch ở chế độ gỡ lỗi đã mang sẵn bảng ánh xạ ký hiệu DWARF/PDB để hệ thống chạy tra cứu khi cần.
2. **Giải phóng tài nguyên RAII theo đúng thứ tự LIFO (*Last-In, First-Out*)**: Bộ giải phóng ngăn xếp đi ngược từng khung hàm từ điểm phát sinh `panic!` trở xuống gốc luồng. Tại mỗi khung hàm, mọi biến cục bộ còn sống đều được gọi hàm `Drop::drop(&mut self)` theo **đúng thứ tự ngược lại với thứ tự khai báo** — giống hệt như khi hàm thoát bình thường hoặc thoát sớm bằng toán tử `?`. Khóa `Mutex` được nhả ra (đồng thời đánh dấu trạng thái bị "nhiễm độc" *poisoned* để luồng khác biết dữ liệu bảo vệ bởi khóa có thể đang dang dở), tệp tin đóng lại an toàn, bộ đệm Heap của `String` và `Vec` được hoàn trả cho trình cấp phát.
3. **Hai chiến lược thoát sau panic: `unwind` vs `abort`**:
   - **Mặc định (`panic = "unwind"`)**: Thực hiện quy trình xổ cuộn đầy đủ như trên. Nếu không có ranh giới `catch_unwind` nào chặn lại và luồng chính thoát do `panic!`, tiến trình kết thúc với **mã thoát `101`**. Nếu `panic!` xảy ra trong một luồng phụ sinh bởi `std::thread::spawn`, chỉ riêng luồng phụ đó dừng lại (và trả về `Err` khi luồng cha gọi `.join()`), còn các luồng khác trong tiến trình vẫn tiếp tục chạy.
   - **Chiến lược Dừng Tức Thì (`panic = "abort"` trong `Cargo.toml` phần `[profile.release]`)**: Thay vì sinh các bảng metadata khổng lồ (*`.eh_frame` / unwind tables*) và mã xổ cuộn cho từng lời gọi hàm, trình biên dịch thay thế mọi điểm `panic!` bằng một lệnh bẫy hệ điều hành trực tiếp (*process abort*), bỏ qua hoàn toàn mọi lời gọi `Drop` và giao việc thu hồi bộ nhớ, file descriptor cho nhân hệ điều hành. Kỹ thuật này giúp giảm đáng kể kích thước tệp nhị phân (rất phổ biến trong vi điều khiển nhúng, WebAssembly `wasm32`, hoặc các hệ thống độ trễ cực thấp muốn tối ưu bộ nhớ đệm lệnh CPU). Đánh đổi là bạn **mất hoàn toàn khả năng dùng `catch_unwind`** và các `Drop` ghi nhật ký hoặc xả bộ đệm ra đĩa trước khi thoát sẽ không được chạy.

#### Biên cô lập `std::panic::catch_unwind` và Quy tắc Ngoại lệ FFI

Thư viện chuẩn cung cấp hàm `std::panic::catch_unwind` (yêu cầu kiểu đóng gói thỏa mãn trait `UnwindSafe`, hoặc bọc qua `AssertUnwindSafe` khi bạn tự đảm bảo bất biến trạng thái bên trong không bị rách nát nếu dừng giữa chừng). Khi đặt `catch_unwind` ở ranh giới một bộ chạy tác vụ (*worker pool*), một máy chủ web (như Axum/Hyper cô lập từng yêu cầu HTTP), hoặc một ranh giới **FFI (*Foreign Function Interface*)** gọi từ ngôn ngữ C, nó biến một cú xổ cuộn đang lao xuống thành giá trị `Err(Box<dyn Any + Send>)`.

Tuy nhiên, cộng đồng Rust có hai quy tắc sắt đối với `catch_unwind`:
- **TUYỆT ĐỐI KHÔNG dùng `catch_unwind` thay thế cho cơ chế `try / catch` thông thường**: Xổ cuộn ngăn xếp chậm hơn hàng trăm đến hàng nghìn lần so với trả về `Result::Err`, chỉ hoạt động nếu không bật `panic = "abort"`, và không mang thông tin kiểu lỗi tường minh (chỉ là `Box<dyn Any>`).
- **BẮT BUỘC phải chặn `panic!` trước khi vượt qua ranh giới C ABI (`extern "C"`)**: Giao diện nhị phân của ngôn ngữ C không hề hiểu cấu trúc xổ cuộn của Rust; để một `panic!` xuyên qua hàm `extern "C"` là **Hành vi Không Xác định (*Undefined Behavior*)**! Từ Rust 2024, các hàm `extern "C"` (không gắn `-unwind`) tự động ép dừng tiến trình nếu cố tình unwind xuyên biên.

<details>
<summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Quan sát hàm thử nghiệm dùng lại `DropTracer` của `code/ch11/src/main.rs`:

```rust,ignore
fn probe_cleanup(fail_early: bool, trigger_panic: bool, log: Rc<RefCell<Vec<&'static str>>>) -> Result<(), &'static str> {
    let _first = DropTracer::new("first_conn", Rc::clone(&log));
    let _second = DropTracer::new("second_lock", Rc::clone(&log));

    if fail_early {
        Err("hỏng sớm")?;
    }
    if trigger_panic {
        panic!("bất biến hỏng");
    }
    let _third = DropTracer::new("third_buf", Rc::clone(&log));
    Ok(())
}
```

Hãy dự đoán nội dung của `log` trong 3 trường hợp dưới đây (với chế độ mặc định `panic = "unwind"`):
1. `probe_cleanup(true, false, log)` (thoát sớm qua `?`).
2. `catch_unwind(AssertUnwindSafe(|| probe_cleanup(false, true, log)))` (gặp `panic!` giữa hàm).
3. Cùng kịch bản (2) nhưng chương trình được biên dịch với cấu hình `panic = "abort"`.

- **Phân tích**:
  1. **Trường hợp 1 (`?` thoát sớm)**: `_third` chưa hề được khởi tạo nên không tham gia dọn dẹp. Hai biến đã sống là `_first` và `_second` được gọi `Drop` theo đúng thứ tự ngược LIFO trước khi hàm trả về `Err("hỏng sớm")`. Do đó `log` chứa **`["second_lock", "first_conn"]`**.
  2. **Trường hợp 2 (`panic!` + `unwind`)**: Ngay tại dòng `panic!`, `_third` cũng chưa được tạo. Quy trình Stack Unwinding đi ngược qua khung hàm và gọi `Drop` trên hai biến đang sống theo thứ tự LIFO, sau đó `catch_unwind` bắt lại cú unwind. Do đó `log` vẫn chứa chính xác **`["second_lock", "first_conn"]`** — minh chứng rằng dù thoát sớm bằng `?` hay xổ cuộn vì `panic!`, RAII của Rust vẫn giữ thứ tự dọn dẹp nhất quán tuyệt đối!
  3. **Trường hợp 3 (`panic = "abort"`)**: Ngay tại dòng `panic!`, tiến trình bị nhân hệ điều hành chấm dứt tức thì mà **không chạy bất kỳ hàm `Drop` nào** và `catch_unwind` không kịp thực thi.

</details>

---

### 3. Định nghĩa `Result<T, E>`, Thuộc tính `#[must_use]` và Bố cục RAM (*Tagged Union & Niche Optimization*)

Khác với cơ chế ngoại lệ ẩn bên ngoài hệ thống kiểu, `Result` trong thư viện chuẩn (`std::result::Result`) chỉ là một **`enum` bình thường gồm đúng hai nhánh** nằm trong danh sách nhập sẵn (*prelude*) của mọi tệp Rust:

```rust
#[must_use = "this `Result` may be an `Err` variant, which should be handled"]
pub enum Result<T, E> {
    Ok(T),
    Err(E),
}
```

Định nghĩa tối giản này mang lại hai hệ quả sâu sắc ở cả tầng thiết kế phần mềm lẫn tầng bố cục bộ nhớ phần cứng:

#### Cảnh báo Bắt buộc Kiểm tra (`#[must_use]`)

Trong ngôn ngữ C, hàm `fprintf` hay `close` trả về mã số nguyên âm nếu thất bại, nhưng lập trình viên có thể viết `close(fd);` bỏ quên giá trị trả về mà trình biên dịch hoàn toàn im lặng — dẫn tới vô số lỗ hổng âm thầm nuốt lỗi ghi đĩa đầy. Trong ngôn ngữ Go, hàm trả về `(val, err)` nhưng nhiều mã nguồn vẫn gán `val, _ := doSomething()` hoặc bỏ qua giá trị trả về của `file.Close()` mà trình biên dịch Go tiêu chuẩn không báo cảnh báo.

Ngược lại, Rust gắn trực tiếp thuộc tính **`#[must_use]`** lên định nghĩa kiểu `Result<T, E>`. Bất cứ hàm nào trả về `Result` (kể cả khi `T` là kiểu đơn vị `()` như `std::io::Write::flush(&mut self) -> io::Result<()>`) mà bạn gọi rồi bỏ trống kết quả không sử dụng, `rustc` lập tức phát ra cảnh báo **`unused Result that must be used`** (thậm chí chuyển thành lỗi cứng khi bật `#![deny(unused_must_use)]`). Nếu một tình huống đặc biệt nào đó thực sự không cần quan tâm kết quả (ví dụ ghi một dòng log phụ không quan trọng), bạn buộc phải viết tường minh `let _ = logger.flush();` như một chữ ký xác nhận có chủ đích với người đọc mã sau này.

#### Giải phẫu Bộ nhớ Phần cứng của `Result<T, E>`: *Tagged Union* và *Niche Optimization*

Dưới góc nhìn phần cứng CPU và RAM (tiếp nối kiến thức từ [Chương 09](./chuong_09.md) và [Chương 10](./chuong_10.md)), vì `Result<T, E>` là một `enum` (*Sum Type* — tại một thời điểm chỉ mang **hoặc** `Ok(T)` **hoặc** `Err(E)`), trình biên dịch đặt hai nhánh **chồng lên cùng một vùng nhớ tối đa** chứ không cộng dồn kích thước của cả `T` và `E`. Tuy nhiên, bí mật khiến `Result` nhanh ngang con trỏ C nằm ở cách `rustc` biểu diễn thẻ phân biệt (*Discriminant*):

```text
ĐO BỐ CỤC BỘ NHỚ THỰC TẾ TRÊN KIẾN TRÚC 64-BIT (KIỂM CHỨNG TRONG code/ch11/src/main.rs)

1. Không có khe trống (No Niche): Result<(), u8> -> size_of = 2 byte
   ┌──────────┬──────────┐
   │ tag (1B) │ u8 (1B)  │   (u8 dùng hết cả 256 mẫu bit 0x00..0xFF -> buộc phải tốn
   └──────────┴──────────┘    thêm 1 byte tag riêng để phân biệt Ok(()) vs Err(0)!)

2. Có khe trống ở E: Result<(), NonZeroU8> -> size_of = 1 byte (TIẾT KIỆM 50%!)
   ┌─────────────────────┐
   │  0x00 = Ok(())      │   (NonZeroU8 KHÔNG BAO GIỜ bằng 0 -> rustc tận dụng ngay
   │  0x01..0xFF = Err(n)│    giá trị 0 làm thẻ đại diện Ok(()): 0 byte phụ trội!)
   └─────────────────────┘

3. Có khe trống ở T: Result<&u64, ()> -> size_of = 8 byte (BẰNG ĐÚNG 1 CON TRỎ!)
   ┌─────────────────────────────────────────┐
   │  0x0000_0000_0000_0000 = Err(())        │   (Tham chiếu &u64 không bao giờ null ->
   │  0xXXXX_XXXX_XXXX_XXXX = Ok(&u64)       │    dùng ngay địa chỉ 0x0 biểu diễn Err!)
   └─────────────────────────────────────────┘

4. Khe trống lồng trong String: Result<u64, PaymentError> -> size_of = 24 byte!
   - String = { ptr: NonNull<u8>, cap: usize, len: usize } = 24 byte, align = 8.
   - Do NonNull<u8> luôn khác 0 và kiểu PaymentError mang thẻ nội tại ở phần không dùng
     của con trỏ / trường hợp lệ, rustc NHÉT ĐƯỢC cả tag của PaymentError lẫn tag
     của Result<u64, PaymentError> vào đúng 24 byte, KHÔNG PHÌNH LÊN 32 BYTE!
```

Hai hệ quả hiệu năng thực chiến rút ra trực tiếp từ sơ đồ bộ nhớ trên:
- **Trả về `Result` ở đường đi thành công (*Happy Path*) có chi phí rất thấp**: Khác với `try / catch` trong C++ hay Java đòi hỏi tra cứu bảng unwind lớn hoặc cấp phát đối tượng `Exception` trên Heap kèm thu thập stack trace tốn hàng micro-giây khi xảy ra lỗi, `Result<T, E>` nằm hoàn toàn trên thanh ghi CPU hoặc Stack. Lỗi trong Rust cũng chỉ là một giá trị bình thường được rẽ nhánh kiểm tra cờ 1 nhịp CPU (một lệnh `test` / `cmp` và nhảy có điều kiện thân thiện tuyệt đối với bộ dự đoán nhánh *branch predictor* hiện đại).
- **Cẩn thận kích thước của biến thể `Err(E)` trong vòng lặp nóng**: Kích thước của `Result<T, E>` luôn lớn hơn hoặc bằng `max(size_of::<T>(), size_of::<E>())`. Nếu `T` là một con số `u64` nhỏ gọn (`8` byte) nhưng bạn thiết kế một kiểu lỗi `BigError` chứa mảng đệm thô `[u8; 4096]` trực tiếp trên Stack, thì **mọi lệnh gọi trả về `Result<u64, BigError>` đều bắt CPU chép và dành chỗ cho `4096` byte trên Stack ngay cả khi `99.99%` giao dịch đều trả về `Ok(u64)`**! Trong các hàm cực nóng (*hot path*), nếu kiểu lỗi quá lớn, giải pháp chuẩn là bọc phần dữ liệu chẩn đoán nặng của lỗi vào `Box<LargeErrorDetail>` để phần `Err` trên Stack chỉ giữ đúng `8` byte con trỏ (tương đương một `Result<u64, Box<...>>` gọn nhẹ trên thanh ghi!).

---

### 4. Phép mở gói và Biến đổi `Result`: `match`, `let else`, Combinators & Bẫy Đánh giá Háo hức

Khi trong tay đã có một giá trị kiểu `Result<T, E>`, Rust cung cấp một bộ công cụ phong phú từ tường minh tuyệt đối đến ngắn gọn hàm bậc cao để bóc tách hoặc biến đổi dữ liệu mà vẫn giữ trọn tính an toàn kiểu.

#### Cách 1: `match` và `let ... else` — Kiểm soát Luồng Tường minh

Cấu trúc `match` (đã học ở [Chương 10](./chuong_10.md)) cho phép bạn xử lý riêng biệt từng biến thể con của `E`, ghi log chẩn đoán hoặc khôi phục trạng thái trước khi quyết định bước tiếp theo. Khi muốn viết lối thoát sớm phẳng không lồng ngoặc nhọn (*early return*), Rust 2024 rất chuộng cú pháp **`let Ok(val) = expr else { ... };`**:

```rust
fn double_if_valid(raw: &str) -> Result<u64, &'static str> {
    let Ok(n) = raw.trim().parse::<u64>() else {
        return Err("dữ liệu không phải số nguyên không âm");
    };
    Ok(n * 2)
}
```

Khối `else` của `let ... else` bắt buộc phải **phân kỳ (*diverge*)** — tức luôn kết thúc bằng `return`, `break`, `continue` hoặc `panic!`. Nhờ vậy biến `n` sống trực tiếp ở tầm vực bên ngoài mà không bị thụt lề một tầng như trong `match`.

#### Cách 2: Bảng Chọn Phương thức Bóc tách & Biến đổi Chuẩn mực

| Nhóm công cụ | Chữ ký khái quát | Hành vi khi `Ok(v)` / `Err(e)` | Khi nào nên dùng trong thực tế |
|---|---|---|---|
| **`.unwrap()`** | `self -> T` | Trả `v` / **`panic!` ngay lập tức** | Chỉ dùng trong `#[test]` hoặc mã nháp học tập |
| **`.expect(msg)`** | `self -> T` | Trả `v` / **`panic!` kèm thông điệp `msg`** | Khi đã chứng minh toán học nhánh `Err` bất khả thi |
| **`.unwrap_or(def)`** | `self -> T` | Trả `v` / trả `def` (đã tính sẵn!) | Khi giá trị mặc định là **hằng số nhẹ** (`0`, `false`, `""`) |
| **`.unwrap_or_else(f)`** | `self -> T` | Trả `v` / gọi closure `f(e)` | Khi dự phòng cần **tính toán, cấp phát `String` hay I/O** |
| **`.unwrap_or_default()`** | `self -> T` | Trả `v` / gọi `T::default()` | Khi kiểu `T` cài `Default` (như `Vec::new()`, `0`) |
| **`.map(f)`** | `self -> Result<U, E>` | Đổi `Ok(v)` thành `Ok(f(v))` / giữ `Err(e)` | Chế biến giá trị thành công mà không đổi kiểu lỗi |
| **`.map_err(g)`** | `self -> Result<T, F>` | Giữ `Ok(v)` / đổi `Err(e)` thành `Err(g(e))` | Chuyển đổi sang kiểu lỗi đích ngay trước toán tử `?` |
| **`.and_then(f)`** | `self -> Result<U, E>` | Gọi `f(v) -> Result<U, E>` / giữ `Err(e)` | Xâu chuỗi nhiều bước có thể hỏng nối tiếp nhau |
| **`.or_else(g)`** | `self -> Result<T, F>` | Giữ `Ok(v)` / thử hồi phục qua `g(e)` | Thử nguồn dự phòng thứ hai khi nguồn chính thất bại |
| **`opt.ok_or(err)`** | `Option<T> -> Result<T, E>` | `Some(v) -> Ok(v)` / `None -> Err(err)` | Nâng `Option` lên `Result` với lỗi hằng nhẹ (ZST/unit) |
| **`opt.ok_or_else(f)`** | `Option<T> -> Result<T, E>` | `Some(v) -> Ok(v)` / `None -> Err(f())` | Nâng `Option` lên `Result` khi cần `format!` chuỗi lỗi |

#### Bẫy Hiệu năng Kinh điển: Đánh giá Háo hức (*Eager*) vs Đánh giá Lười (*Lazy*)

Một trong những lỗi tinh vi mà ngay cả lập trình viên Rust có kinh nghiệm vẫn thỉnh thoảng mắc phải là viết `.unwrap_or(compute_fallback())` hoặc `.ok_or(format!("Không tìm thấy {account_id}"))`. Theo quy tắc gọi hàm thông thường của mọi ngôn ngữ biên dịch, **mọi biểu thức đối số truyền vào hàm đều được CPU tính toán xong xuôi TRƯỚC KHI hàm đó được gọi**. Điều này có nghĩa là:
- Dù `Result` của bạn là `Ok(5_000_000)` (`99.99%` số giao dịch thành công!), câu lệnh `.ok_or(GatewayError::UnknownAccount(account_id.to_string()))` **vẫn cấp phát bộ đệm Heap cho `String` rồi lại vứt bỏ ngay lập tức** ở mọi yêu cầu thành công!
- Tương tự, câu lệnh `primary_cfg.unwrap_or(load_default_from_disk())` vẫn thực hiện đọc ổ đĩa vô ích ngay cả khi `primary_cfg` đã là `Ok(...)`, thậm chí gây tác dụng phụ không mong muốn nếu hàm dự phòng ghi nhật ký cảnh báo!

Đó là lý do trong `code/ch11/src/main.rs`, dòng tra cứu tài khoản bắt buộc phải viết bằng **`.ok_or_else(|| GatewayError::UnknownAccount(account_id.to_string()))?`**: vì đối số của `ok_or_else` và `unwrap_or_else` là một **hàm ẩn danh (*Closure*)**, thân closure chỉ được CPU thực thi khi và chỉ khi nhánh `None` hoặc `Err` thực sự xảy ra (`0` byte cấp phát thừa trên nhánh thành công!).

#### Quy tắc Sở hữu khi Bóc tách `Result`: `.as_ref()` và `.as_deref()`

Bởi vì `Result<T, E>` tuân thủ hệ thống sở hữu như mọi kiểu dữ liệu khác ở [Chương 06](./chuong_06.md), cả `unwrap()`, `match res`, lẫn `?` đều **tiêu thụ quyền sở hữu (`Move`)** của biến `res` nếu `T` hoặc `E` không cài đặt trait `Copy` (chẳng hạn `Result<String, PaymentError>`). Nếu bạn chỉ muốn soi xem nội dung bên trong mà vẫn giữ nguyên `res` ở tầm vực ngoài, hãy gọi:
- **`res.as_ref()`**: chuyển đổi quyền mượn từ `Result<T, E>` thành **`Result<&T, &E>`** không hề sao chép bất kỳ byte Heap nào.
- **`res.as_deref()`**: còn gọn hơn cho chuỗi và vector — biến `Result<String, MyError>` thành **`Result<&str, &MyError>`**, giúp bạn so khớp mẫu thẳng với `"ok"` thay vì `&String`!

<details>
<summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Xét đoạn mã kiểm tra phản hồi máy chủ dưới đây:

```rust,ignore
fn inspect_response(res: Result<String, &'static str>) -> usize {
    let len = match res {
        Ok(body) => body.len(),
        Err(_) => 0,
    };
    if let Ok(text) = res {
        println!("Nội dung: {text}");
    }
    len
}
```

1. Đoạn mã trên có biên dịch thành công không? Nếu không, trình biên dịch báo mã lỗi gì và vì sao?
2. Nếu bạn thay `let res: Result<String, &'static str>` ở một lệnh khác bằng `res.unwrap_or(build_expensive_fallback())`, điều gì xảy ra khi `res` đang mang giá trị `Ok(String::from("200 OK"))`?

- **Phân tích**:
  1. **Không biên dịch được — lỗi `E0382: use of moved value: 'res'` tại dòng `if let Ok(text) = res`**! Lý do là kiểu `String` không cài đặt trait `Copy`. Khi lệnh `match res` đối khớp nhánh `Ok(body)`, biến `body` đã **di chuyển (*Move*)** quyền sở hữu chuỗi `String` ra khỏi `res` rồi bị `Drop` ngay cuối nhánh `match`. Sau `match res`, biến `res` đã mất quyền sở hữu (`[ - - - ]`), không thể đưa vào `if let` lần thứ hai. Cách sửa chuẩn không tốn bản sao Heap: viết `match res.as_ref()` (hoặc `res.as_deref()`) ở bước đầu để chỉ mượn `&String` (`R`), giữ nguyên `res` cho lệnh `if let` phía sau!
  2. **Hàm `build_expensive_fallback()` VẪN BỊ GỌI CHẠY** dù `res` là `Ok`! Vì `.unwrap_or(...)` đánh giá háo hức toàn bộ biểu thức đối số trước khi kiểm tra trạng thái của `Result`. Phải đổi sang `.unwrap_or_else(|_| build_expensive_fallback())` để trì hoãn việc gọi hàm đến khi thực sự rơi vào nhánh `Err`.

</details>

---

### 5. Giải phẫu Toán tử `?`, Cầu Chuyển đổi `From::from` & Thiết kế Chuỗi Lỗi (`std::error::Error`)

Toán tử hậu tố **`?`** (đọc là *question mark operator* hoặc *try operator*) là xương sống giúp mã xử lý lỗi của Rust đạt độ gọn gàng ngang bằng các ngôn ngữ dùng ngoại lệ, nhưng vẫn giữ minh bạch tuyệt đối mọi điểm có thể thất bại ngay trên mặt chữ của mã nguồn.

#### Bản chất Biên dịch của Toán tử `?`

Khi bạn viết một biểu thức kết thúc bằng `?`, giả sử `let cfg = GatewayConfig::parse_from_reader(reader)?;` bên trong một hàm trả về `Result<Out, TargetErr>`, trình biên dịch `rustc` mở rộng phép toán này (thông qua trait nội bộ `std::ops::Try` / `FromResidual`) thành cấu trúc rẽ nhánh tương đương sau:

```rust
let cfg = match GatewayConfig::parse_from_reader(reader) {
    Ok(val) => val,
    Err(err) => return Err(From::from(err)),
};
```

Hãy nhìn thật chậm vào ba chi tiết vàng trong phép giải đường cú pháp (*desugaring*) trên:

1. **Ràng buộc kiểu trả về của hàm bao ngoài**: Toán tử `?` sinh ra câu lệnh **`return Err(...)`** trực tiếp cho toàn bộ hàm hiện tại (hoặc khối `async` / closure đang chứa nó). Vì vậy bạn **chỉ được dùng `?` trong hàm có kiểu trả về tương thích** (`Result<T, E>`, `Option<T>`, hoặc các kiểu triển khai `FromResidual` như `ControlFlow`). Dùng `?` trong `fn main()` mặc định (trả về `()`) sẽ lập tức bị `rustc` từ chối với lỗi `E0277` — muốn dùng `?` ngay ở điểm vào chương trình, hãy đổi chữ ký thành `fn main() -> Result<(), Box<dyn std::error::Error>>` hoặc trả về kiểu lỗi tùy biến của bạn!
2. **Tự động gọi `From::from(err)` — Cầu nối Đa Thư viện**: Toán tử `?` **không yêu cầu kiểu lỗi của biểu thức con phải trùng khít với kiểu lỗi trả về của hàm cha**. Miễn là kiểu lỗi đích `TargetErr` có cài đặt `impl From<SourceErr> for TargetErr` (như [Chương 12](./chuong_12.md) sẽ trình bày sâu về hệ thống Trait), toán tử `?` tự động bắc cầu gọi `From::from(err)` để gói lỗi cấp thấp vào biến thể tương ứng của lỗi cấp cao! (Lưu ý: theo quy tắc phản xạ trong thư viện chuẩn, mọi kiểu `E` luôn tự động cài đặt `impl From<E> for E`, nên nếu hai kiểu lỗi giống hệt nhau thì `From::from(err)` trả về chính `err` với `0` lệnh CPU thừa).
3. **Mối quan hệ chặt chẽ với Sở hữu và Thứ tự `Drop`**: Hãy theo dõi dòng chảy thực thi và quyền sở hữu trên sơ đồ đường ray kép dưới đây:

```text
LUỒNG ĐIỀU KHIỂN ĐƯỜNG RAY KÉP & SỞ HỮU KHI DÙNG TOÁN TỬ `?` (code/ch11/src/main.rs)

  GatewayConfig::parse_from_reader(reader)
       │
       ├──► reader.read_to_string(&mut raw)?
       │       │
       │       ├── [Đường ray Đỏ] Err(io_err: std::io::Error)
       │       │      └─► From<io::Error>::from(io_err) ──► ConfigError::Io(io_err)
       │       │      └─► Drop các biến cục bộ đã khai báo (`raw: String`) theo LIFO!
       │       │      └─► Thoát hàm sớm với Err(ConfigError::Io(...))
       │       │
       │       └── [Đường ray Xanh] Ok(_) ──► Tiếp tục phân tích từng dòng cấu hình
       │
       ▼
  LedgerGateway::process_withdrawal(&mut self, account_id, raw_amount)
       │
       ├──► self.accounts.get_mut(account_id).ok_or_else(|| UnknownAccount)?
       ├──► parse_amount(raw_amount)?     ──► PaymentError -> From::from -> GatewayError::Payment
       ├──► if amount > max_single_tx ... ──► PaymentError::ExceedsSingleLimit -> .into()
       └──► withdraw(raw_amount, ...)?    ──► Cập nhật acc.balance CHỈ SAU KHI MỌI `?` QUA LỌT!
```

Nhìn vào bước cuối của `process_withdrawal`: mọi phép kiểm tra dễ lỗi đều đi trước qua toán tử `?`, còn thao tác thay đổi trạng thái `acc.balance = next_balance` chỉ chạy ở dòng cuối cùng khi toàn bộ các bước kiểm chứng đã an toàn trên đường ray Xanh. Đó chính là bí quyết giữ **tính nguyên tử trạng thái (*State Atomicity*)**: một giao dịch bị từ chối ở bất kỳ chốt `?` nào cũng không bao giờ làm sai lệch nửa vời số dư trong bộ nhớ!

#### Thiết kế Hệ thống Lỗi Chuẩn mực: `enum` + `Display` + `std::error::Error::source()`

Khi xây dựng thư viện hoặc mô-đun nghiệp vụ lớn, việc trả về `Result<T, String>` chỉ phù hợp cho bài tập nhỏ hoặc ứng dụng mẫu nhanh, vì mọi thông tin cấu trúc (ví dụ số dư hiện có là bao nhiêu, tài khoản nào bị khóa, mã lỗi nào cần thử lại) đều bị nghiền nát thành văn bản thô khiến phía gọi không thể `match` để xử lý tự động. Thay vào đó, một kiểu lỗi chuẩn sản xuất trong Rust thuần `std` hội tụ đủ bốn mảnh ghép:

1. **Định nghĩa bằng `enum` mang dữ liệu cấu trúc** (`PaymentError`, `ConfigError`, `GatewayError` trong `code/ch11/src/main.rs`): Từng biến thể đại diện cho một chế độ thất bại rạch ròi mà hệ thống cần phân biệt.
2. **Triển khai `Debug` và `std::fmt::Display`**: `Debug` phục vụ lập trình viên gỡ lỗi, còn `Display` phục vụ thông báo sạch cho người vận hành hoặc nhật ký sản xuất. Đặc biệt lưu ý: **nếu kiểu lỗi bọc bên ngoài cài đặt `source()` trỏ vào lỗi con bên trong, hàm `Display` của lớp bọc KHÔNG nên in lặp lại nội dung `{inner_err}` của lớp con**; nếu không, bất kỳ bộ định dạng chuỗi nguyên nhân nào đi qua `.source()` cũng sẽ in thông điệp lỗi con hai lần liên tiếp!
3. **Triển khai `std::error::Error` kèm `fn source(&self)`**: Khi lỗi đi qua nhiều tầng kiến trúc (từ `ParseIntError` -> `ConfigError::InvalidNumber` -> `GatewayError::Config`), việc trả về `Some(source)` trong phương thức `source()` cho phép hàm chẩn đoán như `format_error_chain` lần ngược toàn bộ chuỗi nhân quả từ tầng cổng thanh toán xuống tận ký tự hỏng gốc ở tầng phân tích số. (Trong quá trình bảo trì, không nên giữ lỗi mất ngữ cảnh như `.map_err(|_| "lỗi")`; ít nhất hãy giữ lại nguyên nhân gốc hoặc mô tả trường nào đang hỏng).
4. **Cài đặt cầu chuyển đổi `impl From<Source> for Target` hoặc dùng `.map_err(...)`**:
   - Nếu có ánh xạ `1–1` tự nhiên (như mọi `std::io::Error` khi đọc cấu hình đều trở thành `ConfigError::Io`, và mọi `PaymentError` đều trở thành `GatewayError::Payment`), cài `impl From<...>` để `?` chạy hoàn toàn tự động.
   - Nếu cùng một lỗi cấp thấp cần đính kèm thêm ngữ cảnh khác nhau tại từng vị trí gọi (như phân tích `max_single_tx` vs `daily_fee_bps` đều sinh ra `ParseIntError`), **không thể** cài `From<ParseIntError>` duy nhất vì nó sẽ làm mất tên trường đang phân tích; lúc này dùng **`.map_err(|source| ConfigError::InvalidNumber { field: "max_single_tx", source })?`** ngay tại điểm gọi là giải pháp hoàn hảo!

Một lưu ý thực tế về trait trên kiểu lỗi: khi kiểu lỗi của bạn bọc trực tiếp `std::io::Error` (như `ConfigError::Io`), bạn **không thể** gắn `#[derive(PartialEq)]` lên `ConfigError` hoặc `GatewayError`, vì `std::io::Error` trong thư viện chuẩn không cài `PartialEq` (bên trong nó có thể mang mã lỗi phụ thuộc hệ điều hành hoặc hộp lỗi tùy biến). Trong các bài kiểm thử đơn vị, ta dùng `matches!(err, GatewayError::Config(ConfigError::Io(_)))` hoặc kiểm tra nội dung chuỗi `format_error_chain(&err)` thay cho `assert_eq!` trực tiếp trên hai thực thể lỗi tổng hợp.

#### `Box<dyn std::error::Error>` ở `fn main()` và Thư viện Hệ sinh thái

Ở tầng cao nhất của ứng dụng (ví dụ hàm `fn main() -> Result<(), Box<dyn std::error::Error>>`), bạn thường không cần định nghĩa thêm một `enum MainError` mới chỉ để in lỗi ra màn hình rồi thoát. Kiểu **`Box<dyn std::error::Error>`** đóng vai trò một chiếc hộp đa hình chứa bất kỳ kiểu nào có cài đặt trait `Error` (nhờ thư viện chuẩn đã cài sẵn `impl<E: Error> From<E> for Box<dyn Error>`!). Nhờ vậy, chỉ cần gắn `?` lên bất kỳ lỗi nào cài `std::error::Error` — từ `io::Error`, `ParseIntError`, cho tới `GatewayError` — chương trình đều gom hết về `main()`. Khi `main()` trả về `Err(e)`, trình thực thi Rust in ra luồng lỗi chuẩn `stderr` theo định dạng `Debug` rồi thoát tiến trình với **mã thoát `1`** (thay vì mã `101` của `panic!`), giúp các kịch bản shell và hệ thống CI/CD nhận biết ngay lệnh đã thất bại có kiểm soát. Tuy nhiên, **tránh dùng `Box<dyn Error>` ở API công khai của thư viện lõi** vì nó xóa mất thông tin biến thể cụ thể, buộc người gọi phải dùng kiểu động (*downcasting*) thay vì so khớp `match` vét cạn lúc biên dịch. (Trong các dự án lớn hơn sau này, bạn sẽ bắt gặp hai crate phổ biến của cộng đồng xây dựng ngay trên đúng hai mô hình này: `thiserror` giúp sinh tự động `Display`, `Error::source` và `From` cho thư viện lõi, còn `anyhow` cung cấp lỗi động đính kèm ngữ cảnh gọn nhẹ cho tầng ứng dụng — hoàn toàn khớp với kiến trúc bạn vừa tự viết tay bằng thuần `std` trong chương này!).

#### Xử lý Tập hợp các `Result`: Ngắn mạch Nguyên tử vs Phân tách Độc lập

Khi xử lý một danh sách nhiều giao dịch (`Vec<Result<T, E>>` hoặc vòng lặp các bước dễ lỗi), kỹ sư hệ thống đứng trước hai chiến lược kiến trúc đối lập:

1. **Chiến lược Tất cả hoặc Không gì cả (*All-or-Nothing* / Fail-Fast)**:
   - Với các bộ lặp trong Rust (sẽ đào sâu ở [Chương 16](./chuong_16.md)), phép biến đổi `iter.collect::<Result<Vec<T>, E>>()` có tính năng đảo ngữ cảnh kỳ diệu (*sequence / traverse*): nó thu thập các kết quả `Ok(t)` vào `Vec<T>`, và **ngay khi bắt gặp phần tử `Err(e)` đầu tiên, nó lập tức dừng vòng lặp (ngắn mạch — *short-circuit*) và trả về `Err(e)`**!
   - Cẩn trọng một bẫy trạng thái: nếu vòng lặp của bạn vừa kiểm tra vừa sửa trực tiếp dữ liệu thật bên trong, việc ngắn mạch ở phần tử thứ hai sẽ để lại phần tử thứ nhất đã bị sửa dở dang! Giải pháp chuẩn như trong `LedgerGateway::process_batch_all_or_nothing` là **chạy toàn bộ lô trên bản sao tạm (*staging*) hoặc tách riêng bước kiểm chứng khỏi bước ghi**, chỉ gán `self.accounts = staging;` khi toàn bộ lô đã vượt qua không có bất kỳ lỗi nào.
2. **Chiến lược Phân tách Lỗi Độc lập (*Partitioned / Partial Recovery*)**:
   - Khi nhập một tệp CSV hàng nghìn dòng hoặc chạy lô thanh toán độc lập giữa nhiều khách hàng khác nhau, một dòng gõ sai không nên làm tê liệt `999` dòng hợp lệ còn lại. Như `LedgerGateway::process_batch_partitioned` minh họa, bạn chạy từng mục độc lập, đẩy kết quả thành công vào danh sách `successes` và gom cặp `(vị_trí, định_danh, GatewayError)` vào danh sách `failures` để báo cáo chi tiết cho người vận hành xử lý riêng các ca hỏng.

<details>
<summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Xem ba hàm sử dụng toán tử `?` sau đây:

```rust,ignore
fn helper_a() -> Result<u64, std::num::ParseIntError> {
    "42".parse::<u64>()
}

fn caller_one() -> Option<u64> {
    let x = helper_a()?; // (1)
    Some(x + 1)
}

fn caller_two() -> Result<u64, String> {
    let x = helper_a()?; // (2)
    Ok(x + 1)
}

fn caller_three() -> Result<u64, String> {
    let x = helper_a().map_err(|e| format!("parse thất bại: {e}"))?; // (3)
    Ok(x + 1)
}
```

Hàm nào trong ba hàm `caller_one`, `caller_two`, `caller_three` biên dịch thành công, hàm nào bị `rustc` chặn lại và nguyên nhân chính xác là gì?

- **Phân tích**:
  - **`caller_one` BỊ CHẶN (`E0277`) tại dòng `(1)`**: Hàm bao ngoài trả về **`Option<u64>`**, trong khi `helper_a()` trả về **`Result<u64, ParseIntError>`**. Toán tử `?` không tự động vứt bỏ giá trị lỗi `ParseIntError` để biến `Result` thành `Option` — bạn phải viết tường minh `helper_a().ok()?` nếu cố ý bỏ qua nguyên nhân lỗi.
  - **`caller_two` BỊ CHẶN (`E0277`) tại dòng `(2)`**: Hàm bao ngoài trả về `Result<u64, String>`, nhưng thư viện chuẩn **không cài đặt `impl From<ParseIntError> for String`** (vì trong Rust có vô số cách định dạng một lỗi thành chuỗi nên `String` không cài `From` tự động cho từng loại lỗi cụ thể!).
  - **`caller_three` BIÊN DỊCH THÀNH CÔNG tại dòng `(3)`**: Phương thức **`.map_err(...)`** đã chuyển đổi `Result<u64, ParseIntError>` thành `Result<u64, String>` *trước khi* chạm tới toán tử `?`, nên `From<String>::from` khớp hoàn toàn với kiểu trả về của hàm!

</details>

---

### 6. Đối chiếu Liên Ngôn ngữ & Chuẩn mực Rust 2024 (*Effective Rust*)

Để thấy rõ vị trí thiết kế của Rust 2024 trên bản đồ các ngôn ngữ hệ thống và ứng dụng hiện đại, hãy đối chiếu năm trục tiêu chí quan trọng dưới đây:

| Khía cạnh thiết kế | `C / C++` | `Python / JavaScript / Go` | `Rust 2024` |
|---|---|---|---|
| **Biểu diễn lỗi phục hồi** | C: mã nguyên âm hoặc `errno` toàn cục; C++: ngoại lệ `throw` (hoặc `std::expected` từ C++23) | Python/JS: ném `Exception` ẩn khỏi chữ ký; Go: trả cặp `(val, err)` | **`Result<T, E>` là kiểu tổng bắt buộc trong chữ ký hàm** |
| **Chống bỏ sót kiểm tra lỗi** | C/C++: dễ bỏ qua giá trị trả về; ngoại lệ không khai báo ở chữ ký dễ bị lọt | Python/JS: không cảnh báo nếu quên `try/catch`; Go: `val, _ := f()` không báo lỗi | **`#[must_use]` cảnh báo ngay lúc biên dịch** nếu bỏ trống `Result` |
| **Chi phí hiệu năng nhánh chuẩn** | C: `0` overhead nhưng dễ sai; C++ exceptions: tốn bảng unwind lớn và chậm khi throw | Python/JS: chậm khi tạo object + stack trace; Go: cấp phát interface `error` trên Heap | **Zero-cost trên thanh ghi/Stack + Niche Optimization** (`Result<&T, ()>` = `8B`) |
| **Ghép nhiều tầng & Chuỗi nguyên nhân** | C: mất ngữ cảnh; C++: bắt đa hình theo kế thừa lớp | Python: `raise ... from e`; Go: `if err != nil { return fmt.Errorf("%w", err) }` lặp lại | **Toán tử `?` + `From::from` + `std::error::Error::source()`** không mất kiểu |
| **Lỗi nghiêm trọng & Dọn tài nguyên** | C: `abort()`/`SIGSEGV` không dọn gì; C++: `throw` có thể rò rỉ nếu không dùng RAII chuẩn | Python/JS: đóng qua `finally` / GC không tức thì; Go: `panic` + `recover` + `defer` | **`panic!` chạy `Drop` LIFO khi Unwind** (hoặc `abort` zero-overhead) + `catch_unwind` cô lập biên |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Dùng `.unwrap()` trực tiếp trên dữ liệu ngoài hoặc cấu hình hệ thống**:
   - ❌ **Đối mẫu**: `let cfg = parse_config(&raw).unwrap();` hoặc `let amt: u64 = user_input.parse().unwrap();` — lặp lại đúng vết xe đổ sự cố Cloudflare: biến lỗi nhập liệu hay tệp cấu hình phình kích thước thành cơn bão sập luồng sản xuất.
   - ✅ **Chuẩn mực**: Dùng toán tử `?` để đẩy `Result` về ranh giới xử lý thích hợp, hoặc hạ cấp êm đẹp qua `load_with_fallback`, `unwrap_or_else` và thông báo người dùng qua `match`. Chỉ giữ `.expect("lý do bất biến đúng")` ở điểm mà nhánh `Err` bất khả thi về logic.
2. **Đánh giá háo hức với `.unwrap_or(...)` và `.ok_or(...)` có cấp phát bộ nhớ**:
   - ❌ **Đối mẫu**: `accounts.get(id).ok_or(GatewayError::UnknownAccount(id.to_string()))?` hoặc `res.unwrap_or(build_default_report())` — luôn cấp phát Heap hoặc chạy hàm nặng ngay cả khi `99%` giao dịch thành công!
   - ✅ **Chuẩn mực**: Dùng **`.ok_or_else(|| ...)`** và **`.unwrap_or_else(|_| ...)`** để trì hoãn hoàn toàn việc cấp phát `String` hay tính toán dự phòng sang đúng khoảnh khắc nhánh lỗi thực sự kích hoạt.
3. **Nghiền nát toàn bộ lỗi nghiệp vụ thành `Result<T, String>` không cấu trúc**:
   - ❌ **Đối mẫu**: Trả về `Err(format!("lỗi tài khoản {id} thiếu tiền"))` ở lõi thư viện khiến caller muốn phân biệt "khóa tài khoản" với "thiếu số dư" buộc phải dùng `.contains("thiếu tiền")` mong manh!
   - ✅ **Chuẩn mực**: Định nghĩa **`enum PaymentError`** / **`enum GatewayError`** với từng biến thể có trường dữ liệu tường minh, cài `Display` và `std::error::Error` có `source()` để máy lẫn người đều đọc chính xác.
4. **Dùng `panic!` cho lỗi nghiệp vụ thông thường hoặc `catch_unwind` làm `try/catch`**:
   - ❌ **Đối mẫu**: Gọi `panic!("số dư không đủ")` trong hàm `withdraw`, rồi bọc `catch_unwind` ở ngoài để bắt lại — vừa phá vỡ chữ ký kiểu, vừa chậm hàng nghìn lần, lại vô tác dụng ngay khi dự án bật `panic = "abort"`.
   - ✅ **Chuẩn mực**: Dùng **`Result<u64, PaymentError>`** cho mọi tình huống nghiệp vụ có thể xảy ra, chỉ giữ `panic!` / `assert!` cho bất biến nội bộ không thể chấp nhận (`compute_fee_bps_invariant`), và chỉ đặt `catch_unwind` tại ranh giới cô lập worker hoặc FFI.
5. **Làm nặng phần `Display` của lỗi cha và làm mất hoặc lặp lại `source()`**:
   - ❌ **Đối mẫu**: Vừa nhúng `{inner_err}` trong `Display` của `GatewayError`, vừa trả `Some(inner_err)` trong `Error::source()` — khiến nhật ký chẩn đoán lặp đôi chuỗi thông báo; hoặc dùng `.map_err(|_| MyError::Failed)` vứt bỏ sạch `ParseIntError`/`io::Error` gốc.
   - ✅ **Chuẩn mực**: Mỗi tầng lỗi giữ `source` gốc bên trong biến thể, chỉ mô tả ngữ cảnh riêng của tầng mình trong `Display`, và trả `Some(source)` trong `Error::source()` để chuỗi nguyên nhân mạch lạc từ đầu tới cuối.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Hãy tự thực hành 5 thí nghiệm độc lập tăng dần dưới đây bằng `rustc --edition 2024` (hoặc trên Rust Playground) để quan sát tận mắt mọi cơ chế từ RAII khi thoát lỗi sớm cho tới tối ưu từng byte trong bộ nhớ RAM.

### Thí nghiệm 1: `main() -> Result` vs `panic!` & Theo dõi Thứ tự `Drop` RAII

Thí nghiệm này chứng minh hai điều thực chiến: (a) cả thoát sớm bằng `?` lẫn xổ cuộn ngăn xếp khi `panic!` đều kích hoạt `Drop` theo đúng thứ tự ngược LIFO, và (b) `catch_unwind` cô lập một worker hỏng mà không đánh sập tiến trình chính.

```rust
use std::cell::RefCell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::Rc;

struct ScopeGuard {
    name: &'static str,
    log: Rc<RefCell<Vec<&'static str>>>,
}

impl Drop for ScopeGuard {
    fn drop(&mut self) {
        self.log.borrow_mut().push(self.name);
    }
}

fn parse_positive(s: &str, log: Rc<RefCell<Vec<&'static str>>>) -> Result<u64, &'static str> {
    let _g1 = ScopeGuard { name: "g1_session", log: Rc::clone(&log) };
    let _g2 = ScopeGuard { name: "g2_lock", log: Rc::clone(&log) };
    let val: u64 = s.trim().parse().map_err(|_| "không phải số")?;
    if val == 0 {
        return Err("phải lớn hơn 0");
    }
    let _g3 = ScopeGuard { name: "g3_commit", log };
    Ok(val)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let log_err = Rc::new(RefCell::new(Vec::new()));
    let res = parse_positive("abc", Rc::clone(&log_err));
    assert_eq!(res, Err("không phải số"));
    // _g3 chưa khởi tạo; _g2 rồi _g1 được Drop theo đúng thứ tự LIFO!
    assert_eq!(*log_err.borrow(), vec!["g2_lock", "g1_session"]);

    let log_panic = Rc::new(RefCell::new(Vec::new()));
    let isolated = catch_unwind(AssertUnwindSafe(|| {
        let _w1 = ScopeGuard { name: "worker_outer", log: Rc::clone(&log_panic) };
        let _w2 = ScopeGuard { name: "worker_inner", log: Rc::clone(&log_panic) };
        panic!("mô phỏng bug nội bộ");
    }));
    assert!(isolated.is_err());
    assert_eq!(*log_panic.borrow(), vec!["worker_inner", "worker_outer"]);

    println!("LIFO Drop cả trên ? ({:?}) lẫn Stack Unwinding ({:?})!", log_err.borrow(), log_panic.borrow());
    Ok(())
}
```

### Thí nghiệm 2: Bẫy Đánh giá Háo hức (`unwrap_or` vs `unwrap_or_else`) & Mở hộp Mượn (`as_deref`)

Thí nghiệm kiểm chứng số lần hàm dự phòng thực sự chạy khi `Result` là `Ok` so với `Err`, đồng thời minh họa cách dùng `.as_deref()` để kiểm tra nội dung `Result<String, E>` mà không di chuyển mất quyền sở hữu.

```rust
fn main() {
    let mut fallback_runs = 0usize;
    let ok_val: Result<u64, &'static str> = Ok(1_500);

    // Dùng unwrap_or_else: closure KHÔNG chạy khi giá trị là Ok!
    let chosen = ok_val.unwrap_or_else(|_| {
        fallback_runs += 1;
        999
    });
    assert_eq!(chosen, 1_500);
    assert_eq!(fallback_runs, 0);

    // Ngược lại, một lời gọi tính trước sẽ luôn bị thực thi dù Result là Ok:
    let mut eager_runs = 0usize;
    let mut make_eager = || {
        eager_runs += 1;
        999
    };
    let _ = ok_val.unwrap_or(make_eager());
    assert_eq!(eager_runs, 1); // Lãng phí 1 lần gọi hàm dù ok_val là Ok!

    // Mượn nội dung Result<String, &str> không tiêu thụ ownership:
    let response: Result<String, &'static str> = Ok(String::from("APPROVED"));
    assert_eq!(response.as_deref(), Ok("APPROVED"));
    // `response` vẫn còn nguyên vẹn ở đây để chuyển quyền sở hữu sau!
    let owned_text = response.unwrap();
    println!("Đã dùng xong chuỗi sở hữu: {owned_text}");
}
```

### Thí nghiệm 3: Thiết kế `enum` Lỗi Tùy biến, `Display`, `Error::source()` & Cầu `From` cho `?`

Thí nghiệm xây dựng hai tầng lỗi (`ParseRuleError` và `PipelineError`) nối với nhau bằng `From::from` và `Error::source()` hoàn toàn bằng Rust 2024 thuần `std`, cho phép hàm cấp cao dùng `?` mượt mà và truy vết được đúng ký tự hỏng gốc.

```rust
use std::error::Error;
use std::fmt;
use std::num::ParseIntError;

#[derive(Debug)]
enum ParseRuleError {
    EmptyInput,
    BadNumber { field: &'static str, source: ParseIntError },
}

impl fmt::Display for ParseRuleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInput => write!(f, "đầu vào cấu hình rỗng"),
            Self::BadNumber { field, .. } => write!(f, "trường '{field}' sai định dạng số"),
        }
    }
}

impl Error for ParseRuleError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::BadNumber { source, .. } => Some(source),
            Self::EmptyInput => None,
        }
    }
}

#[derive(Debug)]
enum PipelineError {
    Rule(ParseRuleError),
    LimitTooLow(u64),
}

impl fmt::Display for PipelineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Rule(_) => write!(f, "lỗi phân tích quy tắc"),
            Self::LimitTooLow(v) => write!(f, "hạn mức {v} nhỏ hơn ngưỡng tối thiểu 100"),
        }
    }
}

impl Error for PipelineError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Rule(err) => Some(err),
            Self::LimitTooLow(_) => None,
        }
    }
}

impl From<ParseRuleError> for PipelineError {
    fn from(err: ParseRuleError) -> Self {
        Self::Rule(err)
    }
}

fn parse_limit(raw: &str) -> Result<u64, ParseRuleError> {
    let s = raw.trim();
    if s.is_empty() {
        return Err(ParseRuleError::EmptyInput);
    }
    s.parse::<u64>()
        .map_err(|source| ParseRuleError::BadNumber { field: "limit", source })
}

fn validate_pipeline(raw: &str) -> Result<u64, PipelineError> {
    let limit = parse_limit(raw)?; // ParseRuleError -> PipelineError tự động qua From!
    if limit < 100 {
        return Err(PipelineError::LimitTooLow(limit));
    }
    Ok(limit)
}

fn main() {
    let err = validate_pipeline("12x").unwrap_err();
    let mut parts = vec![err.to_string()];
    let mut cur = err.source();
    while let Some(cause) = cur {
        parts.push(cause.to_string());
        cur = cause.source();
    }
    let chain = parts.join(" -> ");
    assert!(chain.contains("lỗi phân tích quy tắc"));
    assert!(chain.contains("trường 'limit'"));
    println!("Chuỗi nhân quả: {chain}");
}
```

### Thí nghiệm 4: Xử lý Lô — Ngắn mạch `collect::<Result<Vec<_>, _>>()` vs Phân tách Lỗi Độc lập

Thí nghiệm đối chiếu trực tiếp hai cách thu thập một danh sách phép phân tích `Result`: ngắn mạch tại lỗi đầu tiên để bảo đảm toàn vẹn toàn bộ lô, hoặc tách làm hai vector thành công và thất bại để xử lý từng phần.

```rust
fn parse_batch_strict(inputs: &[&str]) -> Result<Vec<u64>, (usize, String)> {
    inputs
        .iter()
        .enumerate()
        .map(|(idx, s)| {
            s.trim()
                .parse::<u64>()
                .map_err(|e| (idx, format!("mục #{idx} ('{s}') lỗi: {e}")))
        })
        .collect() // Đảo Iterator<Item = Result<u64, _>> -> Result<Vec<u64>, _>!
}

fn parse_batch_partitioned(inputs: &[&str]) -> (Vec<u64>, Vec<(usize, String)>) {
    let mut ok_values = Vec::new();
    let mut bad_items = Vec::new();
    for (idx, s) in inputs.iter().enumerate() {
        match s.trim().parse::<u64>() {
            Ok(v) => ok_values.push(v),
            Err(e) => bad_items.push((idx, format!("'{s}' -> {e}"))),
        }
    }
    (ok_values, bad_items)
}

fn main() {
    let sample = ["100", "250", "oops", "400"];
    // Strict ngắn mạch ngay ở phần tử index = 2:
    let strict = parse_batch_strict(&sample);
    assert!(matches!(strict, Err((2, _))));

    // Partitioned thu thập đủ 3 số hợp lệ và 1 lỗi:
    let (oks, errs) = parse_batch_partitioned(&sample);
    assert_eq!(oks, vec![100, 250, 400]);
    assert_eq!(errs.len(), 1);
    println!("Strict={:?} | Partitioned ok={:?}, err={:?}", strict, oks, errs);
}
```

### Thí nghiệm 5: Đo Bố cục RAM của `Result<T, E>` & Tối ưu Khe trống (*Niche Optimization*)

Thí nghiệm dùng `std::mem::size_of` thuần túy không `unsafe` để kiểm chứng trên thực tế kích thước từng biến thể `Result` có khe trống và không có khe trống.

```rust
use std::mem::size_of;
use std::num::{NonZeroU8, NonZeroU64};

fn main() {
    // Không có niche trên u8 (0..=255 đều dùng hết) -> cần thêm 1 byte tag = 2 byte
    assert_eq!(size_of::<Result<(), u8>>(), 2);
    // NonZeroU8 bỏ qua giá trị 0 -> dùng luôn bit 0 cho Ok(()) = đúng 1 byte!
    assert_eq!(size_of::<Result<(), NonZeroU8>>(), 1);
    // Tham chiếu &u64 không bao giờ null -> Err(()) dùng địa chỉ 0 = đúng 8 byte!
    assert_eq!(size_of::<Result<&u64, ()>>(), size_of::<&u64>());
    // NonZeroU64 dùng bit 0 cho Err(()) -> đúng 8 byte!
    assert_eq!(size_of::<Result<NonZeroU64, ()>>(), size_of::<u64>());

    println!(
        "Result<(), u8>={}B vs Result<(), NonZeroU8>={}B | Result<&u64, ()>={}B",
        size_of::<Result<(), u8>>(),
        size_of::<Result<(), NonZeroU8>>(),
        size_of::<Result<&u64, ()>>()
    );
}
```

> **Mã nguồn chuẩn thực hành đầy đủ (`code/ch11/src/main.rs`)**: Cài đặt hoàn chỉnh cổng thanh toán tài chính không dùng `unsafe` (`#![forbid(unsafe_code)]`), `0` `#[allow(dead_code)]`, chạy ngoại tuyến tất định 100%, gồm `PaymentError`, `ConfigError`, `GatewayError`, `GatewayConfig`, `LedgerGateway`, `DropTracer`, `run_isolated_step`, `format_error_chain`, `inspect_result_layouts`, và **26 unit tests**. Chạy `cd code && cargo run -p ch11` và `cd code && cargo test -p ch11` để kiểm chứng toàn bộ.

### Giải phẫu Kiến trúc Crate `ch11` & Bất biến Cần Kiểm chứng

Crate `code/ch11/src/main.rs` ghép nối toàn bộ các kỹ thuật trong chương thành một mô hình **Cổng Thanh toán & Nạp Cấu hình An toàn** hoàn chỉnh với bốn lớp kiến trúc tách bạch rõ ràng:

1. **Hệ thống Lỗi Phân tầng Ba Cấp (`PaymentError`, `ConfigError`, `GatewayError`)**:
   - `PaymentError` mô hình hóa `5` chế độ thất bại nghiệp vụ tiền tệ (`InvalidAmount`, `AccountLocked`, `InsufficientBalance { balance, requested }`, `ExceedsSingleLimit { limit, requested }`, `OverflowBalance { current, delta }`), cài đầy đủ `PartialEq`, `Eq`, `Display` và `std::error::Error`.
   - `ConfigError` giữ nguyên lỗi cấp thấp `std::io::Error` và `ParseIntError` thông qua `source()`, đồng thời cài `impl From<std::io::Error> for ConfigError` để phương thức `parse_from_reader` đọc trực tiếp từ mọi nguồn `std::io::Read` bằng toán tử `?`.
   - `GatewayError` hợp nhất hai miền lỗi trên thành một kiểu duy nhất qua `impl From<ConfigError>`, `impl From<PaymentError>` và `impl From<std::io::Error>`, cung cấp hàm `format_error_chain(&dyn Error)` duyệt qua từng lớp `source()` mà không lặp thông điệp (`test_07`, `test_09`, `test_20`, `test_26`).
2. **Hạ cấp Êm đẹp & Chốt Chặn Không Panic (`GatewayConfig::load_with_fallback`)**:
   - Thay vì gọi `.unwrap()` khi cấu hình ngoài bị lỗi cú pháp, hỏng đường ống I/O hoặc vượt ngưỡng `MAX_FEE_BPS` (`10_000` bps), hàm `load_with_fallback` trả về cặp `(GatewayConfig::safe_default(), Option<ConfigError>)` để hệ thống vẫn giữ cấu hình an toàn hoạt động bình thường kèm cảnh báo lỗi đầy đủ (`test_06`..`test_11`).
3. **Bảo toàn Trạng thái Nguyên tử & Giao dịch Lô (`LedgerGateway`)**:
   - `process_withdrawal` kiểm tra theo thứ tự bảo vệ: chế độ bảo trì, tra cứu tài khoản qua `.ok_or_else(|| ...)?` tránh cấp phát thừa, trạng thái khóa thẻ, `parse_amount(raw_amount)?`, hạn mức đơn `max_single_tx`, rồi mới gọi `withdraw(...)` và gán số dư mới ở dòng cuối cùng (`test_12`..`test_15`).
   - `process_batch_all_or_nothing` thực thi toàn bộ lô trên bản sao tạm `staging` của `BTreeMap<String, Account>`: nếu mục thứ `k` thất bại, hàm trả về `GatewayError::BatchFailed { index, account_id, source }` và **toàn bộ các tài khoản trước đó hoàn toàn không bị trừ tiền** (`test_16`, `test_17`). Ngược lại, `process_batch_partitioned` tách rõ danh sách thành công và danh sách lỗi (`test_18`), còn `deposit` dùng `checked_add` để chặn tràn `u64` (`test_19`).
4. **Ranh giới `panic!` Hợp lệ, RAII `DropTracer` & Đo Bộ nhớ `ResultLayoutReport`**:
   - `compute_fee_bps_invariant` kiểm chứng bằng `assert!` điều kiện nội bộ `fee_bps <= MAX_FEE_BPS` đã được xác thực ở tầng cấu hình (`test_24` với `#[should_panic]`).
   - `run_isolated_step` kết hợp `DropTracer` và `catch_unwind(AssertUnwindSafe(...))` để kiểm chứng thứ tự `Drop` LIFO trên cả hai đường dẫn: thoát sớm bằng `?` (`test_22`) và xổ cuộn ngăn xếp khi gặp `panic!` (`test_23`). Cuối cùng, `inspect_result_layouts` đo trực tiếp kích thước từng biến thể `Result` trong `test_25`.

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Bảng dưới đây tổng hợp năm lỗi và cảnh báo điển hình nhất khi làm việc với cơ chế xử lý lỗi trong Rust 2024:

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân cốt lõi | Cách khắc phục nhanh |
|---|---|---|---|
| **E0277** (hàm không trả `Result`) | `the '?' operator can only be used in a function that returns 'Result' or 'Option'` | Dùng `?` trong một hàm trả về `()` (như `fn main()`) hoặc dùng `?` trên `Result` bên trong hàm trả `Option`. | Đổi kiểu trả về hàm sang `Result<T, E>` (hoặc `fn main() -> Result<(), Box<dyn Error>>`), hoặc chuyển `Result` sang `Option` qua `.ok()?`. |
| **E0277** (thiếu `From`) | `'?' couldn't convert the error to 'AppError'` (`the trait From<...> is not implemented`) | Kiểu lỗi của biểu thức đứng trước `?` không có đường chuyển đổi tự động sang kiểu lỗi trả về của hàm chứa nó. | Cài đặt `impl From<SourceErr> for TargetErr`, hoặc chuyển đổi tại chỗ bằng `.map_err(...)` ngay trước dấu `?`. |
| **E0308** | `mismatched types: expected 'u16', found 'Result<u16, AppError>'` | Gán thẳng kết quả một hàm trả về `Result` vào biến kiểu `T` (hoặc trả về giá trị thô mà quên bọc `Ok(...)`). | Thêm `?` ở cuối biểu thức, mở bằng `match` / `let ... else`, hoặc bọc giá trị trả về trong `Ok(val)`. |
| **E0382** | `use of moved value: 'res'` (hoặc `borrow of moved value`) | Dùng `match res` hoặc `.unwrap()` làm di chuyển giá trị `T` không `Copy` ra khỏi `Result`, rồi tiếp tục dùng lại `res` ở dòng sau. | Gọi `res.as_ref()` hoặc `res.as_deref()` trước khi so khớp mẫu để chỉ mượn `&T` / `&E`. |
| **Cảnh báo `unused_must_use`** | `warning: unused 'Result' that must be used` | Gọi hàm trả về `Result` (kể cả `Result<(), E>`) mà không gán, không kiểm tra, và không dùng `?`. | Dùng `?` để lan truyền lỗi, `match` để xử lý, hoặc `let _ = ...;` nếu cố tình bỏ qua có kiểm soát. |

### Chẩn đoán Thực tế Khi Thiếu Cầu `From` (`E0277`), Lệch Kiểu (`E0308`) & Dùng `?` Trong `fn main()`

```rust,ignore
// ❌ ĐOẠN MÃ GÂY LỖI BIÊN DỊCH (dùng `rust,ignore` để minh họa):
#[derive(Debug)]
enum AppError {
    ReadFile(std::io::Error),
    ParseNumber(std::num::ParseIntError),
}

fn read_port(path: &str) -> Result<u16, AppError> {
    let text = std::fs::read_to_string(path)?;
    Ok(text.trim().parse::<u16>()?)
}

fn main() {
    let raw: Result<u16, AppError> = read_port("cfg.txt");
    let port: u16 = raw;
    let x = "42".parse::<u16>()?;
    println!("{port} {x}");
}
```

Đầu ra chẩn đoán nguyên bản từ `rustc --edition 2024`:

```text
error[E0277]: `?` couldn't convert the error to `AppError`
 --> src/main.rs:8:45
  |
7 | fn read_port(path: &str) -> Result<u16, AppError> {
  |                             --------------------- expected `AppError` because of this
8 |     let text = std::fs::read_to_string(path)?;
  |                -----------------------------^ the trait `From<std::io::Error>` is not implemented for `AppError`
  |                |
  |                this can't be annotated with `?` because it has type `Result<_, std::io::Error>`
  |
note: `AppError` needs to implement `From<std::io::Error>`
 --> src/main.rs:2:1
  |
2 | enum AppError {
  | ^^^^^^^^^^^^^
  = note: the question mark operation (`?`) implicitly performs a conversion on the error value using the `From` trait

error[E0277]: `?` couldn't convert the error to `AppError`
 --> src/main.rs:9:34
  |
7 | fn read_port(path: &str) -> Result<u16, AppError> {
  |                             --------------------- expected `AppError` because of this
8 |     let text = std::fs::read_to_string(path)?;
9 |     Ok(text.trim().parse::<u16>()?)
  |                    --------------^ the trait `From<ParseIntError>` is not implemented for `AppError`
  |                    |
  |                    this can't be annotated with `?` because it has type `Result<_, ParseIntError>`
  |
note: `AppError` needs to implement `From<ParseIntError>`
 --> src/main.rs:2:1
  |
2 | enum AppError {
  | ^^^^^^^^^^^^^
  = note: the question mark operation (`?`) implicitly performs a conversion on the error value using the `From` trait

error[E0308]: mismatched types
  --> src/main.rs:14:21
   |
14 |     let port: u16 = raw;
   |               ---   ^^^ expected `u16`, found `Result<u16, AppError>`
   |               |
   |               expected due to this
   |
   = note: expected type `u16`
              found enum `Result<u16, AppError>`
help: consider using `Result::expect` to unwrap the `Result<u16, AppError>` value, panicking if the value is a `Result::Err`
   |
14 |     let port: u16 = raw.expect("REASON");
   |                        +++++++++++++++++

error[E0277]: the `?` operator can only be used in a function that returns `Result` or `Option` (or another type that implements `FromResidual`)
  --> src/main.rs:15:32
   |
12 | fn main() {
   | --------- this function should return `Result` or `Option` to accept `?`
...
15 |     let x = "42".parse::<u16>()?;
   |                                ^ cannot use the `?` operator in a function that returns `()`
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ
1. **Ranh giới `panic!` vs `Result<T, E>`**: Dùng `Result<T, E>` cho mọi lỗi phát sinh từ đầu vào, mạng, ổ đĩa hay cấu hình ngoài; chỉ dành `panic!` / `assert!` cho bất biến nội bộ bị phá vỡ (lỗi lập trình) và tuyệt đối tránh `.unwrap()` ở đường dẫn dữ liệu sản xuất.
2. **Xổ cuộn Ngăn xếp & RAII**: Mặc định `panic!` gọi `Drop` ngược thứ tự LIFO trên từng khung ngăn xếp trước khi thoát (hoặc có thể cô lập ở biên worker/FFI bằng `catch_unwind`), còn `panic = "abort"` dừng ngay lập tức không chạy hàm hủy.
3. **Sức mạnh kiểu tĩnh & Bố cục RAM của `Result`**: Thuộc tính `#[must_use]` chống bỏ sót lỗi lúc biên dịch; cơ chế Niche Optimization giúp `Result<(), NonZeroU8>` chỉ chiếm `1` byte và `Result<&T, ()>` chiếm đúng `8` byte trên kiến trúc `64-bit`.
4. **Cẩn trọng Đánh giá Háo hức & Sở hữu**: Dùng `unwrap_or_else` và `ok_or_else` thay cho `unwrap_or` / `ok_or` mỗi khi phương án dự phòng có cấp phát bộ nhớ hoặc I/O; dùng `.as_ref()` / `.as_deref()` khi muốn đọc nội dung mà không di chuyển quyền sở hữu.
5. **Toán tử `?`, `From::from` & `Error::source()`**: Toán tử `?` tự động chuyển đổi lỗi qua `From::from` khi thoát sớm; kết hợp `enum` tùy biến, `Display` không lặp thông điệp con và `source()` để dựng chuỗi nhân quả rõ ràng từ lõi lên tới ứng dụng.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Kiểm chứng `Result` với `parse_non_negative`)**:
   Viết hàm `parse_non_negative(s: &str) -> Result<i32, String>` nhận một chuỗi văn bản, cắt khoảng trắng hai đầu rồi phân tích sang `i32`. Nếu giá trị là số nguyên không âm (`>= 0`), trả về `Ok(n)`; nếu chuỗi rỗng, không phải số nguyên hoặc mang giá trị âm, trả về `Err(String::from("Số không hợp lệ"))`. Viết đầy đủ kiểm thử cho biên `0`, số dương, số âm, số thực và chuỗi rác.
2. **Bài tập 2 (Trung bình — Tái cấu trúc `.unwrap()` & Lỗi Có Cấu trúc `PortError`)**:
   Đoạn mã giả định sau đang trộn hai lỗi nguy hiểm: gọi `.unwrap()` trên đầu vào mạng và dùng `unwrap_or` háo hức:
   - Hãy định nghĩa `enum PortError` gồm hai biến thể: `Parse(std::num::ParseIntError)` và `PrivilegedPort(u16)` (từ chối cổng `< 1024`), cài `Display`, `std::error::Error` (với `source()`), và `impl From<std::num::ParseIntError> for PortError`.
   - Viết hàm `parse_user_port(raw: &str) -> Result<u16, PortError>` dùng toán tử `?` (nhờ cầu `From`), đồng thời viết hàm `resolve_port_with_default(raw: &str, hits: &mut usize) -> u16` dùng `unwrap_or_else` sao cho `hits` chỉ tăng lên khi phân tích thất bại.
3. **Bài tập 3 (Nâng cao — Hợp nhất API `ch11`: `audit_and_run_gateway`)**:
   Sử dụng trực tiếp `GatewayConfig`, `LedgerGateway`, `GatewayError`, `PaymentError` và `format_error_chain` từ `code/ch11/src/main.rs`, hãy viết hàm `audit_and_run_gateway(raw_cfg: &str, accounts: &[(&str, u64, bool)], batch: &[(&str, &str)]) -> (Vec<u64>, bool, String)` thực hiện:
   - Nạp cấu hình bằng `GatewayConfig::load_with_fallback(raw_cfg.as_bytes())` (ghi nhận cờ `used_fallback: bool` nếu có lỗi cấu hình, tuyệt đối không panic).
   - Khởi tạo `LedgerGateway`, đăng ký toàn bộ danh sách tài khoản, rồi chạy `process_batch_all_or_nothing(batch)`.
   - Nếu lô thành công, trả về danh sách số dư sau giao dịch cùng chuỗi tóm tắt `"OK"`. Nếu lô thất bại, dùng `format_error_chain(&err)` trả về chuỗi nguyên nhân đầy đủ kèm `Vec` rỗng, và kiểm chứng bằng assertion rằng số dư các tài khoản đứng trước mục lỗi vẫn bảo toàn nguyên vẹn.

---

### Gợi ý & Lời giải

<details>
<summary><b>Bài tập 1 — Gợi ý</b></summary>

Dùng `s.trim().parse::<i32>()` kết hợp với cấu trúc `match` và điều kiện bảo vệ mẫu `Ok(n) if n >= 0 => Ok(n)` để xử lý sạch sẽ cả ca số âm lẫn ca lỗi phân tích cú pháp trong cùng một khối.
</details>

<details>
<summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
fn parse_non_negative(s: &str) -> Result<i32, String> {
    match s.trim().parse::<i32>() {
        Ok(n) if n >= 0 => Ok(n),
        Ok(_) | Err(_) => Err(String::from("Số không hợp lệ")),
    }
}

fn main() {
    assert_eq!(parse_non_negative("0"), Ok(0));
    assert_eq!(parse_non_negative("  42 "), Ok(42));
    assert_eq!(parse_non_negative("-1"), Err(String::from("Số không hợp lệ")));
    assert_eq!(parse_non_negative("abc"), Err(String::from("Số không hợp lệ")));
    assert_eq!(parse_non_negative("3.14"), Err(String::from("Số không hợp lệ")));
    println!("parse_non_negative kiểm chứng thành công!");
}

#[test]
fn distinguishes_valid_and_invalid() {
    assert_eq!(parse_non_negative("42"), Ok(42));
    assert_eq!(parse_non_negative("0"), Ok(0));
    assert!(parse_non_negative("-5").is_err());
    assert!(parse_non_negative("abc").is_err());
    assert!(parse_non_negative("3.14").is_err());
}
```
</details>

<details>
<summary><b>Bài tập 2 — Gợi ý</b></summary>

Khi `impl From<std::num::ParseIntError> for PortError` đã có, dòng `let port: u16 = raw.trim().parse()?;` sẽ tự động chuyển `ParseIntError` sang `PortError::Parse(err)` mà không cần `.map_err(...)`. Trong `resolve_port_with_default`, dùng `.unwrap_or_else(|_| { *hits += 1; 8080 })` để bảo đảm biến `hits` chỉ tăng khi vào nhánh `Err`.
</details>

<details>
<summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
use std::error::Error;
use std::fmt;
use std::num::ParseIntError;

#[derive(Debug)]
enum PortError {
    Parse(ParseIntError),
    PrivilegedPort(u16),
}

impl fmt::Display for PortError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Parse(_) => write!(f, "cổng mạng không phải số nguyên 16-bit hợp lệ"),
            Self::PrivilegedPort(p) => write!(f, "cổng {p} thuộc vùng đặc quyền (< 1024)"),
        }
    }
}

impl Error for PortError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Parse(err) => Some(err),
            Self::PrivilegedPort(_) => None,
        }
    }
}

impl From<ParseIntError> for PortError {
    fn from(err: ParseIntError) -> Self {
        Self::Parse(err)
    }
}

fn parse_user_port(raw: &str) -> Result<u16, PortError> {
    let port: u16 = raw.trim().parse()?;
    if port < 1024 {
        return Err(PortError::PrivilegedPort(port));
    }
    Ok(port)
}

fn resolve_port_with_default(raw: &str, hits: &mut usize) -> u16 {
    parse_user_port(raw).unwrap_or_else(|_| {
        *hits += 1;
        8080
    })
}

fn main() {
    let mut hits = 0usize;
    assert_eq!(resolve_port_with_default("9000", &mut hits), 9000);
    assert_eq!(hits, 0);

    assert_eq!(resolve_port_with_default("80", &mut hits), 8080);
    assert_eq!(hits, 1);

    let err = parse_user_port("not_a_port").unwrap_err();
    assert!(err.source().is_some());
    assert!(matches!(
        parse_user_port("443"),
        Err(PortError::PrivilegedPort(443))
    ));
    println!("PortError & lazy unwrap_or_else hoàn tất: hits={hits}");
}
```
</details>

<details>
<summary><b>Bài tập 3 — Gợi ý</b></summary>

Gọi `let (cfg, err_opt) = GatewayConfig::load_with_fallback(raw_cfg.as_bytes());` để lấy `used_fallback = err_opt.is_some()`. Khởi tạo `let mut gw = LedgerGateway::new(cfg);`, đăng ký từng tài khoản qua `gw.register_account(*id, *bal, *active);`, sau đó chạy `match gw.process_batch_all_or_nothing(batch)` và trả về `format_error_chain(&err)` ở nhánh `Err`.
</details>

<details>
<summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
fn audit_and_run_gateway(
    raw_cfg: &str,
    accounts: &[(&str, u64, bool)],
    batch: &[(&str, &str)],
) -> (Vec<u64>, bool, String) {
    let (cfg, cfg_err) = GatewayConfig::load_with_fallback(raw_cfg.as_bytes());
    let used_fallback = cfg_err.is_some();

    let mut gw = LedgerGateway::new(cfg);
    for &(id, balance, active) in accounts {
        gw.register_account(id, balance, active);
    }

    match gw.process_batch_all_or_nothing(batch) {
        Ok(balances) => (balances, used_fallback, String::from("OK")),
        Err(err) => {
            // Kiểm tra bất biến: số dư ban đầu trong `accounts` khớp nguyên trạng trong `gw` khi rollback!
            for &(id, initial_bal, _) in accounts {
                assert_eq!(gw.account(id).unwrap().balance, initial_bal);
            }
            (Vec::new(), used_fallback, format_error_chain(&err))
        }
    }
}

fn main() {
    let good_cfg = "max_single_tx = 500000\ndaily_fee_bps = 10\n";
    let accounts = [("A1", 1_000_000, true), ("A2", 300_000, true)];

    let (ok_bals, fallback, status) =
        audit_and_run_gateway(good_cfg, &accounts, &[("A1", "200000"), ("A2", "100000")]);
    assert_eq!(ok_bals, vec![800_000, 200_000]);
    assert!(!fallback);
    assert_eq!(status, "OK");

    // Cấu hình hỏng -> hạ cấp sang safe_default, nhưng lô vẫn bị hoàn tác khi A2 thiếu tiền:
    let (err_bals, fallback_err, chain) =
        audit_and_run_gateway("bad_cfg = ???", &accounts, &[("A1", "200000"), ("A2", "999999")]);
    assert!(err_bals.is_empty());
    assert!(fallback_err);
    assert!(chain.contains("Lô giao dịch bị hủy tại mục #1"));
    assert!(chain.contains("Số dư không đủ"));
    println!("audit_and_run_gateway pass! chain={chain}");
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Steve Klabnik & Carol Nichols — *The Rust Programming Language* (Ch. 5–10: Struct, Enum, Error Handling, Trait & Generics).
2. Jon Gjengset — *Rust for Rustaceans* (No Starch Press, Ch. 1–2: Type Design & Trait Bounds).
3. Andrew Gallant (BurntSushi) — *Error Handling in Rust* & *The Rust Reference: Trait System* (<https://doc.rust-lang.org/reference/>).
