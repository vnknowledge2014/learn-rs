# Chương 47: Dự Án Thực Chiến: Xây Dựng Công Cụ CLI Chuẩn Sản Xuất Bằng Vibe Coding (Capstone Project: AI-Assisted Production CLI Tool)

> **Phạm vi thực thi (Clean-Room vs Production):** Crate chính `code/ch47` chạy **100% thuần `std`** để bóc tách nguyên lý phân tích tham số biên-nghiêm, I/O đệm và mã thoát UNIX không phụ thuộc thư viện ngoài; phiên bản thực chiến dùng `clap` v4 derive, `thiserror` và `serde_json` được cung cấp tại companion crate `code/ch47_cli_prod`.

## Giới thiệu & Mục tiêu học tập

Lúc 02:14 sáng trên cụm máy chủ thanh toán, một đợt tăng đột biến các mã lỗi HTTP `503 Service Unavailable` kích hoạt cảnh báo khẩn cấp. Kỹ sư trực ca cần bóc tách nhanh tệp nhật ký truy cập nặng `12 GB` của máy chủ cổng API để xác định địa chỉ IP nào đang gây ngập luồng và đường dẫn cuối nào đang sập. Trong cơn vội vàng, anh nhờ trợ lý AI viết một công cụ dòng lệnh phân tích nhật ký chỉ bằng một câu lệnh ngắn gọn rồi chạy thẳng trên container vận hành bị giới hạn bộ nhớ `512 MB` RAM. Công cụ do AI sinh ra dùng lệnh đọc trọn tệp vào chuỗi (`fs::read_to_string` hoặc `readlines()` trong Python), cố gắng xin hệ điều hành cấp phát liên tiếp hơn `12 GB` bộ nhớ ảo cho một biến chuỗi đơn lẻ. Chưa đầy ba giây sau, nhân hệ điều hành Linux kích hoạt **OOM Killer**, bắn tín hiệu `SIGKILL` tiêu diệt tiến trình phân tích ngay trước khi bất kỳ số liệu nào kịp xuất hiện. Tệ hơn nữa, khi kỹ sư sửa vội sang đọc từng dòng, một dòng nhật ký bị cắt ngang chứa byte nhị phân hỏng từ kết nối đứt gãy lập tức làm hàm `.unwrap()` của bộ phân tích hoảng loạn (`panic!`), đánh sập chương trình ngay tại dòng thứ `4.102` và che khuất hoàn toàn cụm lỗi `503` nằm ở đoạn cuối tệp.

Ở một đội kỹ thuật khác, một sự cố âm thầm nhưng tai hại không kém xảy ra ngay bên trong đường ống tích hợp liên tục (**CI/CD**). Nhóm phát triển sử dụng trợ lý AI để dựng nhanh một công cụ CLI kiểm định nhật ký trước khi đẩy bản phát hành lên môi trường thật. Do thiếu bản đặc tả hợp đồng biên rõ ràng, mã nguồn do AI sinh ra mang đồng thời bốn khuyết tật giao thức UNIX: thứ nhất, khi người dùng gõ `--help`, chương trình in hướng dẫn ra luồng lỗi chuẩn `stderr` và trả về mã thoát `1` khiến kịch bản kiểm tra tự động tưởng nhầm là lỗi nghiêm trọng; thứ hai, chương trình thu thập tham số bằng `std::env::args()` nên sập ngay lập tức khi chạm tên tệp chứa byte không phải UTF-8 trên máy chủ Linux; thứ ba, tên tệp bắt đầu bằng dấu gạch nối như `-access.log` bị bộ phân tích cờ hiểu nhầm thành một cờ lạ; và thứ tư, chức năng xuất JSON dùng phép nội suy chuỗi thô mà không thoát dấu ngoặc kép hay ký tự điều khiển, khiến chỉ một yêu cầu HTTP chứa đường dẫn `/api/"test"` đã phá vỡ cấu trúc JSON và làm sập bộ giám sát `jq` phía sau.

Hai sự cố trên phơi bày ranh giới sống còn giữa **Vibe Coding buông thả** và **Vibe Coding có kỷ luật kiến trúc**. Qua bốn chương trước của Chủ đề 8, bạn đã nắm trong tay bốn trụ cột phương pháp luận: xác lập vị thế Tổng đạo diễn kiến trúc và nguyên tắc **Hợp đồng trước (*Contract-First*)** ở [Chương 43](./chuong_43.md); quản trị ngân sách cửa sổ ngữ cảnh, chắt lọc hợp đồng kiểu và thiết lập ranh giới tin cậy ở [Chương 44](./chuong_44.md); vận hành quy trình **Spec-Driven Development (SDD)** kết hợp **AI-Assisted TDD** ở [Chương 45](./chuong_45.md); và sử dụng trình biên dịch `rustc` làm vị trọng tài tối cao để dẫn dắt vòng lặp tự sửa lỗi và tái cấu trúc không sao chép ở [Chương 46](./chuong_46.md).

Trong chương đại dự án tổng hợp này, chúng ta kết nối toàn bộ nền tảng đó cùng mô hình bộ nhớ ngăn xếp và vùng nhớ tự do ở [Chương 05](./chuong_05.md), quy tắc sở hữu, vay mượn và vòng đời ở [Chương 06](./chuong_06.md), [Chương 07](./chuong_07.md) và [Chương 08](./chuong_08.md), kiểu tổng `enum` và so khớp mẫu ở [Chương 10](./chuong_10.md), xử lý lỗi tường minh `Result` ở [Chương 11](./chuong_11.md), đường ống bộ lặp ở [Chương 16](./chuong_16.md), nghệ thuật mô hình hóa miền *"Parse, don't validate"* ở [Chương 20](./chuong_20.md), và cơ chế bộ nhớ đệm I/O tầng hệ điều hành ở [Chương 31](./chuong_31.md) để kiến tạo **LogPulse v2** — một công cụ dòng lệnh chuẩn sản xuất viết bằng `100%` Rust 2024 thuần thư viện chuẩn (`#![forbid(unsafe_code)]`, không phụ thuộc crate ngoài), sẵn sàng biên dịch độc lập, chạy tất định ngoại tuyến và được bảo chứng bởi `24` kiểm thử đơn vị toàn diện. Mọi thuật ngữ kỹ thuật Việt–Anh xuyên suốt chương được đối chiếu thống nhất tại [Bảng thuật ngữ](./GLOSSARY.md) trước khi bạn tiến sang kiến trúc hệ thống phân tán ở [Chương 48](./chuong_48.md).

Mục tiêu học tập của chương này:
- Hợp nhất đặc tả kiểu, quy trình TDD và phản hồi trình biên dịch để xây công cụ CLI chuẩn sản xuất.
- Thiết kế kiến trúc bốn tầng tách biệt giữa phân tích cờ dòng lệnh, đọc luồng, thống kê và kết xuất.
- Thực thi đọc luồng tái sử dụng bộ đệm có trần bảo vệ nhằm ngăn tràn bộ nhớ khi gặp dòng khổng lồ.
- Áp dụng bóc tách không sao chép với thời gian sống rõ ràng, giới hạn lực lượng và mã thoát POSIX.
- Kiểm chứng toàn bộ đường ống bằng dữ liệu mô phỏng tất định, bảng Unicode an toàn và JSON thoát ký tự chuẩn.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Hãy tưởng tượng bạn cần xây dựng một **Dây chuyền Kiểm định & Phân tích Hàng hóa Tự động tại Cảng Biển** (đại diện cho công cụ CLI **LogPulse**) có khả năng kiểm tra hàng triệu kiện hàng mỗi đêm mà nhà kho không bao giờ bị quá tải. Để chế tạo dây chuyền này trong thời gian kỷ lục mà vẫn bảo đảm vận hành bền bỉ suốt nhiều năm, bạn không tự tay hàn từng con ốc vít, cũng không phó mặc cho đội thợ tự đoán bản vẽ. Thay vào đó, toàn bộ quá trình diễn ra qua **bốn trạm tác nghiệp độc lập** phối hợp cùng **tổ hợp Tổng đạo diễn — Cánh tay Robot AI — Thanh tra Chất lượng**:

```text
┌────────────────────────────────────────────────────────────────────────────────────────┐
│       HÌNH TƯỢNG ĐỜI SỐNG: DÂY CHUYỀN CẢNG BIỂN LOGPULSE & TAM GIÁC VIBE CODING        │
├────────────────────────────────────────────────────────────────────────────────────────┤
│  1. TỔNG ĐẠO DIỄN (Bạn + SPEC.md) ──► Khóa kích thước cổng, nhãn kiện, mã còi báo      │
│  2. ĐỘI ROBOT LẮP RÁP (Trợ lý AI) ──► Dựng nhanh 4 trạm phân loại theo hợp đồng kiểu   │
│  3. THANH TRA VẬT LÝ (rustc + Clippy) ─► Soi từng mối nối mượn/sở hữu trước giờ chạy   │
├─────────────────────────┬───────────────────────────┬──────────────────────────────────┤
│ TRẠM 1: CỔNG AN NINH CLI│ TRẠM 2: BĂNG CHUYỀN LASER │ TRẠM 3 & 4: SỔ CÁI & BẢNG BÁO    │
│ (CliAction & OsString)  │ (Bounded Streaming & Slice│ (Bounded Stats & Writer Trait)   │
│                         │                           │                                  │
│ • Đọc thẻ yêu cầu gốc   │ • Chỉ có ĐÚNG 1 khay đựng │ • Sổ cái ghi đếm theo nhóm IP/lỗi│
│   kể cả tên lạ ngoài    │   tái sử dụng cho mọi kiện│   có trần chống tràn kho chứa!   │
│   bảng mã ASCII!        │   hàng (0 cấp phát thêm!) │ • Tách rời máy in: gắn giấy thật │
│ • Gặp thẻ `--` thì dừng │ • Kiện hàng quá 64KB hoặc │   (Stdout) hay giấy nháp kiểm    │
│   soi cờ, coi mọi thẻ   │   vỡ hộp UTF-8 -> gạt ra  │   thử (Vec<u8>) đều chạy mượt!   │
│   sau là tên kiện hàng! │   khay phế phẩm, KHÔNG    │ • Phóng viên rời đi sớm (Broken  │
│ • Hỏi hướng dẫn? Mở cửa │   dừng cả băng chuyền!    │   Pipe)? Dừng in êm ái, không    │
│   êm (mã 0), sai thẻ -> │ • Đọc mã vạch bằng tia    │   ném còi báo động giả!          │
│   còi báo lỗi tham số!  │   laser ngay trên khay!   │                                  │
└─────────────────────────┴───────────────────────────┴──────────────────────────────────┘
```

Bốn trạm tác nghiệp tại cảng biển giải thích trọn vẹn triết lý thiết kế của `LogPulse` trong `code/ch47/src/main.rs`:

1. **Trạm 1 — Cổng An ninh & Tiếp nhận Phiếu Lệnh (`parse_cli_args` & `CliAction`)**: Nhân viên cổng cảng không xé toạc giấy thông hành nếu thấy một ký tự viết tay lạ trên tên thùng hàng (`OsString`). Nếu khách chỉ tới quầy xin tờ hướng dẫn (`--help`) hoặc hỏi số phiên bản (`--version`), cổng trả lời lịch sự rồi mời về với trạng thái bình thường (mã thoát `0`). Nếu khách xuất trình lá bài đặc biệt `--` (*end-of-options sentinel*), nhân viên cổng hiểu rằng mọi chữ viết sau dấu đó — kể cả cái tên kỳ quặc `-access.log` bắt đầu bằng dấu gạch — đều là tên hàng hóa chứ không phải hiệu lệnh điều khiển.
2. **Trạm 2 — Băng chuyền Tái sử dụng Khay Đựng & Máy Quét Tia Laser (`read_bounded_line` & `LogEntry<'a>`)**: Sai lầm chết người của người nghiệp dư là cứ mỗi thùng hàng lại đi mua một chiếc khay gỗ mới tinh (`String` mới trên Heap cho từng dòng), hoặc tệ hơn là đòi xếp cả đoàn tàu `12 GB` vào sân kho cùng lúc (`fs::read_to_string`). Dây chuyền chuẩn sản xuất chỉ dùng **duy nhất một chiếc khay thép trượt qua lại** (`raw_buf` và `line_buf`). Mỗi kiện hàng lướt lên khay, máy quét laser chiếu thẳng lên nhãn hàng để đọc mã IP, phương thức và đường dẫn (`&'a str` — Zero-Copy Borrowing) mà không cần chép tay sang tờ giấy mới. Nếu gặp một kiện hàng khổng lồ dài bất thường vượt quá `64 KiB` hay hộp bị móp méo sai mã UTF-8, cần gạt lập tức đẩy kiện hàng đó sang giỏ thống kê phế phẩm và lau sạch khay thép cho kiện kế tiếp chạy thông suốt, không bao giờ làm kẹt hay sập cả nhà máy.
3. **Trạm 3 — Sổ Cái Tổng hợp Có Trần Bảo vệ (`LogAnalyzer` & Cardinality Cap)**: Thay vì giữ lại toàn bộ hàng triệu thùng hàng trong kho sau khi đã đọc xong, Trạm 3 chỉ giữ lại các con số tổng hợp: số đơn thành công `2xx`, lỗi khách `4xx`, lỗi hệ thống `5xx`, tổng trọng lượng byte, và bảng đếm theo IP cùng đường dẫn gặp lỗi. Để đề phòng kẻ xấu cố tình thả hàng triệu kiện hàng mang địa chỉ giả mạo nhằm làm nổ tung cuốn sổ cái trên RAM (*Cardinality Explosion*), Trạm 3 quy định rõ sức chứa tối đa của bảng IP và bảng đường dẫn lỗi; khi chạm trần, hệ thống ghi nhận số mục bị lược bỏ thay vì để tràn bộ nhớ.
4. **Trạm 4 — Bàn Đóng gói Hai Đầu ra Có Thể Thay thế (`ReportPrinter` & `W: Write`)**: Trạm 4 không hàn chết vòi mực xuống mặt sàn bê tông (`println!`). Thay vào đó, nó cung cấp một đầu nối tiêu chuẩn (`W: std::io::Write`): ngoài thực tế sản xuất, ta cắm đầu nối vào bộ đệm cửa xuất `BufWriter<StdoutLock>`; trong phòng thí nghiệm kiểm thử tự động, ta cắm đầu nối vào một cuộn băng bộ nhớ `Vec<u8>` để kiểm chứng từng dấu phẩy JSON và từng đường kẻ bảng ASCII. Nếu máy in phía nhận ngắt kết nối sớm vì chỉ cần đọc vài dòng đầu (`| head -n 5`), van áp suất `ignore_broken_pipe` khóa dòng mực êm ái mà không làm văng mã lỗi giả.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Hội tụ Quy trình Vibe Coding Đầu–Cuối & Kiến trúc Phân tầng LogPulse

Một sai lầm phổ biến khi học lập trình cùng AI là coi các kỹ thuật ở bốn chương trước — *Hợp đồng trước*, *Quản trị ngữ cảnh*, *SDD/TDD*, và *Trình biên dịch làm Trọng tài* — như những mẹo rời rạc. Trong thực chiến xây dựng công cụ hệ thống bằng Rust, bốn kỹ thuật đó tạo thành một **đường ống phản hồi khép kín** áp đặt trực tiếp lên cấu trúc bốn tầng của `LogPulse`:

```text
LUỒNG PHẢN HỒI VIBE CODING KẾT HỢP KIẾN TRÚC BỐN TẦNG CỦA LOGPULSE
══════════════════════════════════════════════════════════════════════════════════════════

[Pha A: Hợp đồng & Đặc tả (Ch43 + Ch44)]
  Khóa trước bất biến: InputSource | CliAction | CliError | StatusCode(100..=599) | ExitCode
  Ranh giới tin cậy: Log từ đĩa là dữ liệu KHÔNG TIN CẬY (tràn dòng, UTF-8 hỏng, tiêm JSON)
        │
        ▼
[Pha B: Viết Test Hợp đồng trước (Ch45 — Red Phase)]
  Viết trước các ca biên: --help -> exit 0, `-- -file.log`, dòng >64KB, UTF-8 lỗi, JSON chứa \"
        │
        ▼
[Pha C: AI Sinh Mã theo 4 Tầng Phụ thuộc Một Chiều]
  ┌───────────────────────────────────────────────────────────────────────────────────┐
  │ Tầng 1: CLI Interface (`parse_cli_args`) -> tạo `CliAction` / `CliConfig`         │
  ├───────────────────────────────────────────────────────────────────────────────────┤
  │ Tầng 2: Bounded Streaming I/O (`read_bounded_line`) + Zero-Copy (`LogEntry<'a>`)  │
  ├───────────────────────────────────────────────────────────────────────────────────┤
  │ Tầng 3: Analytics Engine (`LogAnalyzer`) -> tạo `AnalysisReport` bất biến         │
  ├───────────────────────────────────────────────────────────────────────────────────┤
  │ Tầng 4: Presentation (`ReportPrinter::write_report<W: Write>`) -> Table / JSON    │
  └───────────────────────────────────────────────────────────────────────────────────┘
        │
        ▼
[Pha D: Trọng tài `rustc` & Tái cấu trúc Zero-Clone (Ch46)]
  rustc --edition 2024 --test -D warnings ──► Chặn E0502/E0597/E0382 ──► Khớp 24/24 tests!
```

Tại sao ranh giới phụ thuộc một chiều giữa bốn tầng lại mang tính sống còn đối với Vibe Coding? Hãy thử hình dung chuyện gì xảy ra nếu bạn giao cho AI câu lệnh mơ hồ: *"Viết chương trình Rust đọc file log rồi in báo cáo bảng ra màn hình"*. Theo quán tính sinh mã từ kho dữ liệu huấn luyện khổng lồ, AI gần như chắc chắn sẽ nhét `std::env::args().collect()`, `File::open`, `for line in reader.lines()`, `println!` và `std::process::exit(1)` vào **chung một hàm `main()` dài hai trăm dòng**. Một hàm `main()` trộn lẫn I/O, phân tích chuỗi, tính toán và `println!` có ba điểm yếu chí mạng:

1. **Không thể kiểm thử đơn vị (*Untestable*)**: Bạn không thể viết một bài kiểm thử `#[test]` để kiểm tra định dạng JSON hay mã thoát `--strict` nếu logic đó gọi thẳng `println!` và `std::process::exit(3)` — vì `std::process::exit` giết chết ngay chính tiến trình chạy `cargo test`!
2. **Bùng nổ cửa sổ ngữ cảnh (*Context Bloat*)**: Khi bạn muốn thêm cờ `--ip-filter` hoặc sửa cách xử lý dòng UTF-8 hỏng, AI buộc phải đọc và viết lại toàn bộ hàm `main()` khổng lồ, làm tăng xác suất phá vỡ ngầm các tính năng đang chạy tốt ở các đoạn lân cận.
3. **Mất khả năng cô lập nguồn gốc dữ liệu**: Trong `LogPulse`, bằng cách tách hàm điều phối trung tâm thành `run_with_io<R: BufRead, W: Write, E: Write>(args, stdin, stdout, stderr) -> ExitCode`, toàn bộ quy trình từ phân tích tham số, đọc luồng, tổng hợp số liệu, xuất bảng/JSON cho tới đánh giá chính sách `--strict` đều có thể chạy **thuần túy trong bộ nhớ RAM** với `Cursor` và `Vec<u8>`, hoàn toàn tất định, song song và không phụ thuộc vào tệp đĩa hay trạng thái terminal thật.

---

### 2. Ranh giới Hệ điều hành: `OsString` vs UTF-8 `String`, Cờ `--` & Mã thoát POSIX

Điểm tiếp xúc đầu tiên giữa một công cụ CLI và thế giới bên ngoài là mảng đối số dòng lệnh mà hệ điều hành truyền vào hàm khởi tạo tiến trình. Ở tầng giao diện nhị phân (**ABI**) của nhân hệ điều hành, đối số dòng lệnh **không hề mang bảo đảm UTF-8**:

- Trên các hệ điều hành họ **UNIX / POSIX** (Linux, macOS, FreeBSD), mỗi phần tử trong `argv[]` là một chuỗi byte kết thúc bằng byte `0x00` (`NUL-terminated C string`). Hệ thống tệp ext4 hay APFS cho phép tên tệp chứa các chuỗi byte tùy ý miễn khác `/` và `\0` — ví dụ một tệp nhật ký được tạo bởi kịch bản cũ có thể mang tên `/var/log/err-\xff\xfe.log`.
- Trên **Windows**, đối số được truyền dưới dạng chuỗi `UTF-16` có thể chứa các cặp ký tự thay thế đơn lẻ (*unpaired surrogates* — mã hóa nội bộ trong Rust là **WTF-8**), cũng không thể chuyển đổi mất mát bằng `String` UTF-8 nghiêm ngặt.

Chính vì sự thật phần cứng và hệ điều hành đó, hàm `std::env::args()` trong thư viện chuẩn Rust thực chất chứa một **quả bom hẹn giờ ngầm**: nó gói lấy luồng đối số thô từ hệ điều hành và gọi `.into_string().unwrap()` trên từng phần tử! Chỉ cần một người dùng vô tình truyền tên tệp chứa một byte không hợp lệ UTF-8 vào tham số thứ hai, tiến trình lập tức **hoảng loạn (`panic!`) trước cả khi dòng lệnh đầu tiên trong `main()` kịp chạy xử lý lỗi**.

Giải pháp chuẩn sản xuất trong `code/ch47/src/main.rs` giải quyết triệt để vấn đề này ở hai lớp:

1. **Thu nhận `OsString` và tổng quát hóa bằng `AsRef<OsStr>`**:
   Hàm `main()` gọi `std::env::args_os()` để thu thập `Vec<OsString>` — kiểu sở hữu bảo toàn `100%` từng byte thô trên UNIX và từng đơn vị `WTF-8` trên Windows mà không bao giờ `panic!`. Hàm phân tích `parse_cli_args<S: AsRef<OsStr>>(args: &[S])` chấp nhận mọi lát cắt từ `&[OsString]` của hệ điều hành thật cho tới `&[&str]` hoặc `&[String]` trong bài kiểm thử nhờ ràng buộc trait `AsRef<OsStr>`.
2. **Phân tách đường dẫn tệp (*Lossless PathBuf*) khỏi tên cờ (*Strict ASCII UTF-8*)**:
   Mọi cờ điều khiển hợp lệ (`--verbose`, `--error-only`, `--format=json`, `--ip-filter`, `--top`) đều là từ khóa ASCII thuần túy. Vì vậy, `parse_cli_args` chỉ kiểm tra `os_arg.to_str()` khi tham số đóng vai trò một **cờ** (hoặc giá trị đi kèm của cờ như IP và định dạng). Ngược lại, ngay khi tham số là một **tên tệp vị trí**, `assign_positional` chuyển thẳng `&OsStr` vào `PathBuf::from(os_arg)`, giữ nguyên vẹn từng byte gốc để `File::open(path)` mở đúng tệp trên đĩa mà không cần đối số đó phải là UTF-8 hợp lệ!

Bên cạnh vấn đề bảng mã đối số, bộ phân tích CLI chuẩn POSIX còn phải xử lý chính xác bốn tình huống biên mà mã nguồn AI sơ cấp thường bỏ sót:

- **Dấu hiệu kết thúc tùy chọn `--` (*End-of-Options Sentinel*)**: Theo chuẩn *POSIX Utility Syntax Guidelines*, mọi đối số đứng sau cờ đơn độc `--` bắt buộc phải được diễn giải là đối số vị trí (tên tệp), **tuyệt đối không** diễn giải là cờ dù tên tệp đó bắt đầu bằng dấu `-` (chẳng hạn `logpulse -- -2026-crash.log`).
- **Phân biệt `-` (`Stdin`) với chế độ chạy mặc định (`Demo`)**: Một dấu gạch đơn `-` là quy ước UNIX kinh điển biểu thị luồng nhập chuẩn `stdin` (cho phép nối ống dẫn như `cat access.log | logpulse - --json`). Trong khi đó, chạy `logpulse` hoàn toàn không có đối số (`args.len() <= 1`) kích hoạt `InputSource::Demo` an toàn ngoại tuyến; còn nếu người dùng có truyền cờ nhưng lại quên chỉ định nguồn dữ liệu (như `logpulse --error-only`), hàm trả về `Err(CliError::MissingInputSource)` thay vì chạy nhầm sang dữ liệu mẫu gây hiểu lầm nghiêm trọng!
- **Hỗ trợ đồng thời `--flag value` và `--flag=value`**: Tách chuỗi bằng `text.split_once('=')` cho phép người dùng lẫn kịch bản tự động viết `--format=json`, `--ip-filter=10.0.0.50` hoặc `--top=5` một cách nhất quán.
- **Bảng mã thoát POSIX tường minh (`ExitCode`)**: Trong các đường ống tự động hóa shell (`&&`, `||`, `set -e`, Kubernetes InitContainer hay GitHub Actions), mã thoát `ExitCode` là ngôn ngữ giao tiếp duy nhất để kịch bản cha biết điều gì đã xảy ra:

| Mã thoát | Hằng số trong `ch47` | Ý nghĩa vận hành & Quy chuẩn POSIX | Luồng xuất thông báo |
|---:|---|---|---|
| **`0`** | `EXIT_OK_CODE` | Phân tích thành công; hoặc chạy `--help` / `--version`; hoặc đóng ống dẫn sớm (`BrokenPipe`). | Kết quả ở `stdout` |
| **`1`** | `EXIT_CLI_ERROR_CODE` | Sai cú pháp tham số CLI: cờ lạ, thiếu giá trị sau cờ, IP/số không hợp lệ, thiếu nguồn dữ liệu. | Thông báo lỗi ở `stderr` |
| **`2`** | `EXIT_IO_ERROR_CODE` | Lỗi tầng hệ điều hành: tệp không tồn tại, không đủ quyền đọc, lỗi I/O thiết bị. | Thông báo `[Lỗi I/O]` ở `stderr` |
| **`3`** | `EXIT_POLICY_BREACH_CODE` | Dữ liệu đọc thành công và báo cáo đã xuất, nhưng vi phạm cờ `--strict` (có lỗi `5xx` hoặc dòng dị dạng). | Báo cáo ở `stdout`, cảnh báo ở `stderr` |

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Một trợ lý AI sinh ra đoạn mã khởi động CLI sau cho công cụ phân tích nhật ký chạy trên máy chủ Linux trong đường ống CI/CD:

```rust,ignore
fn bad_cli() -> i32 {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 || args[1] == "--help" {
        eprintln!("Usage: logpulse <file>");
        return 1;
    }
    let path = &args[1];
    if path.starts_with('-') {
        eprintln!("Unknown flag: {path}");
        return 1;
    }
    0
}
```

Hãy chỉ ra **bốn lỗi thiết kế nghiêm trọng** trong đoạn mã ngắn trên khi đưa vào môi trường sản xuất UNIX/Linux:

- **Phân tích**:
  1. **Nguy cơ hoảng loạn (`panic!`) với tên tệp không phải UTF-8**: `std::env::args().collect()` ép mọi đối số sang `String`. Nếu trên hệ thống tệp Linux có một tệp mang tên chứa byte `0xFF`, tiến trình lập tức `panic!` ngay bên trong thư viện chuẩn trước khi chạy được bất kỳ dòng xử lý lỗi nào. Cách đúng là dùng `std::env::args_os()` trả về `OsString` và bảo toàn đường dẫn qua `PathBuf`.
  2. **Trả mã thoát `1` khi người dùng hỏi `--help`**: Người dùng cố tình gọi `logpulse --help` là một yêu cầu hợp lệ — nó phải in hướng dẫn ra **`stdout`** và thoát với **mã `0`** (`EXIT_OK_CODE`), nếu trả `1` ra `stderr` thì mọi bước kiểm tra smoke test trong CI (`logpulse --help`) đều báo thất bại!
  3. **Từ chối đường ống `stdin` (`-`) và thiếu dấu hiệu `--`**: Lệnh `if path.starts_with('-')` chặn luôn cả ký hiệu chuẩn UNIX `-` (đọc từ `stdin`) lẫn tên tệp hợp lệ bắt đầu bằng dấu gạch như `-report.log` khi truyền sau `--`.
  4. **Trả thẳng `i32` rời rạc hoặc `process::exit`**: Thay vì trả `ExitCode` từ `run_with_io`, việc đóng cứng giao diện nhập xuất với `std::env::args()` trực tiếp trong hàm xử lý làm hàm không thể kiểm thử tự động các kịch bản tham số mà không khởi tạo tiến trình con.
</details>

---

### 3. Cơ chế Kernel Page Cache, `BufReader`, Tái sử dụng Bộ đệm & Chống OOM `read_bounded_line`

Khi một công cụ CLI đọc tệp nhật ký nặng nhiều gigabyte từ ổ đĩa cứng hoặc SSD, hiệu năng và mức tiêu thụ RAM được quyết định trực tiếp bởi sự tương tác giữa **không gian nhân hệ điều hành (*Kernel Space*)** và **không gian người dùng (*User Space*)**. Hãy nhìn xuống tầng phần cứng và lời gọi hệ thống (*syscall*) bên dưới ba cách đọc tệp phổ biến:

1. **Cách 1 — Đọc trọn tệp (`fs::read_to_string`)**: Tiến trình gọi `stat()` đo kích thước tệp `12 GB`, xin cấp phát một khối vùng nhớ tự do (*Heap*) liên tục nặng `12 GB`, rồi đọc toàn bộ vào RAM trước khi bắt đầu xử lý dòng đầu tiên. Trên container `512 MB` RAM, hệ thống sập ngay vì tràn bộ nhớ (**OOM**). Thậm chí ngay cả trên máy trạm `32 GB` RAM, việc cấp phát một mảng `12 GB` gây áp lực trang nhớ khổng lồ (*page fault storm*) và độ trễ khởi động nhiều giây trước khi xuất được dòng báo cáo đầu tiên.
2. **Cách 2 — Đọc từng dòng bằng bộ lặp `.lines()` của `BufRead`**: Đây là cái bẫy tinh tế hơn nhiều mà các mô hình AI cực kỳ ưa chuộng vì cú pháp ngắn gọn (`for line in BufReader::new(file).lines()`). Tuy nhiên, hãy kiểm tra chữ ký kiểu trả về của `BufRead::lines()`: mỗi lần gọi `.next()`, nó trả về `io::Result<String>` — tức một **`String` sở hữu mới toanh được cấp phát riêng trên Heap**! Nếu tệp nhật ký có `20 triệu` dòng, vòng lặp `for line in reader.lines()` sẽ kích hoạt **`20 triệu` lần cấp phát `malloc` và `20 triệu` lần giải phóng `free`**! Chi phí quản trị bộ cấp phát bộ nhớ và phân mảnh trang Heap có thể ngốn tới `40–60%` tổng thời gian CPU của toàn công cụ.
3. **Cách 3 — Đọc qua `BufReader` + Tái sử dụng một bộ đệm duy nhất + Trần bảo vệ `MAX_LINE_BYTES` (`read_bounded_line`)**:
   - Đầu tiên, `BufReader` cấp phát **một vùng đệm người dùng cố định `8 KiB`** (`DEFAULT_BUF_SIZE`). Mỗi lần nhân hệ điều hành sao chép dữ liệu từ **OS Page Cache** qua lời gọi `read(2)` (một tác vụ tốn khoảng vài trăm nano-giây để chuyển ngữ cảnh *User ↔ Kernel* và cập nhật bảng trang), `BufReader` lấy trọn một bó `8 KiB` rồi phục vụ hàng trăm dòng liên tiếp hoàn toàn trong không gian người dùng mà **không tốn thêm syscall nào**.
   - Thứ hai, `LogAnalyzer::load_from_reader` tạo sẵn **chỉ một `raw_buf: Vec<u8>` và một `line_buf: String`** ở bên ngoài vòng lặp, rồi tái sử dụng chính cặp vùng nhớ đó qua mọi dòng nhờ `.clear()`. Phép `.clear()` trên `Vec` hoặc `String` trong Rust **chỉ đặt lại trường độ dài `len = 0`**, giữ nguyên hoàn toàn vùng nhớ đã cấp phát trên Heap (`capacity` không đổi và **không gọi `free` hay `realloc`**!). Sau vài dòng đầu tiên đạt độ dài tối đa bình thường (ví dụ `256` byte), vòng lặp chạy qua `100 triệu` dòng tiếp theo với **đúng `0` lần cấp phát Heap**!
   - Thứ ba — và đây là lớp phòng thủ phân biệt mã học thuật với mã chuẩn sản xuất — tại sao `read_bounded_line` lại tự điều khiển `reader.fill_buf()` và `reader.consume()` thay vì gọi thẳng `reader.read_line(&mut line_buf)`? Bởi vì `BufRead::read_line` mang **hai điểm mù chết người** khi đối mặt dữ liệu sản xuất không tin cậy:
     1. **Tấn công tràn RAM trên một dòng đơn (*Single-Line OOM Bomb*)**: Nếu một tệp nhật ký bị lỗi phần cứng mất ký tự xuống dòng `\n`, hoặc kẻ tấn công gửi qua `stdin` một luồng byte dài `500 MB` không có `\n`, hàm `read_line` chuẩn sẽ tiếp tục đẩy độ dài `String` lên mãi tới `500 MB` cho tới khi sập tiến trình! Bằng cách kiểm tra `raw_buf.len() + take_len <= max_bytes` trên từng lát `chunk` lấy từ `fill_buf()`, `read_bounded_line` chốt cứng trần `64 KiB` (`MAX_LINE_BYTES`). Khi vượt ngưỡng, nó chuyển cờ `oversized = true`, giải phóng mảng tích lũy, tiếp tục `consume()` xả bỏ phần thừa cho tới khi gặp `\n` tiếp theo (hoặc EOF) rồi trả về `BoundedLineStatus::Oversized`, giữ nguyên mức RAM đỉnh không bao giờ vượt quá `64 KiB`!
     2. **Phục hồi qua lỗi UTF-8 cục bộ (*UTF-8 Fault Isolation*)**: Nếu dòng thứ `100` chứa một byte nhiễu `0xFF`, hàm `read_line` của thư viện chuẩn lập tức trả về `Err(ErrorKind::InvalidData)`, làm sập toàn bộ phiên phân tích `10 triệu` dòng còn lại. Nhờ tách bước đọc byte thô vào `raw_buf: Vec<u8>` rồi mới gọi `std::str::from_utf8(raw_buf)`, `read_bounded_line` bắt được lỗi UTF-8 ở riêng dòng thứ `100`, báo về `BoundedLineStatus::InvalidUtf8` để `LogAnalyzer` tăng bộ đếm `parse_errors.invalid_utf8`, ghi nhận mẫu lỗi vào `error_samples`, và **tiếp tục phân tích bình thường từ dòng `101` đến hết tệp**!
     3. **Xử lý tín hiệu ngắt `EINTR` (`ErrorKind::Interrupted`)**: Nếu tiến trình nhận một tín hiệu hệ điều hành trong lúc đang chờ `stdin` hoặc ống dẫn, lời gọi `fill_buf()` có thể trả về `Interrupted`; vòng lặp của `read_bounded_line` tự động thử lại an toàn thay vì làm gãy luồng đọc.

Hãy quan sát biểu đồ trạng thái bộ nhớ Stack / Heap / Kernel Page Cache theo phong cách Aquascope khi `load_from_reader` vận hành qua hai vòng lặp liên tiếp:

```text
TRẠNG THÁI BỘ NHỚ STACK · HEAP · OS KERNEL KHI `load_from_reader` CHẠY QUA TỪNG DÒNG
══════════════════════════════════════════════════════════════════════════════════════════

[OS KERNEL PAGE CACHE] ──syscall read(2) 8KB──► [BufReader: 8192B buffer trong User Space]
                                                            │
                                                fill_buf() / consume()
                                                            ▼
LƯỢT DÒNG #1 ("192.168.1.100 GET /index.html 200 4096\n"):
  Stack (`load_from_reader`)                 Heap (Cấp phát ĐÚNG 1 LẦN, giữ cố định!)
  ┌─────────────────────────────────┐        ┌──────────────────────────────────────────┐
  │ raw_buf  : Vec<u8>  (ptr|43|256)├───────►│ [b"192.168.1.100 GET /index.html ..."]   │
  │ line_buf : String   (ptr|43|256)├───┐    └──────────────────────────────────────────┘
  └─────────────────────────────────┘   │    ┌────────────────────────────────────────────┐
                                        └───►│ "192.168.1.100 GET /index.html 200 4096\n" │
                                             └▲───────────────▲───────────────────────────┘
  Lúc gọi `ingest_line(1, &line_buf)`:        │               │
  `entry: LogEntry<'a>` trên Stack:           │               │
   ├── raw_ip: &'a str  (ptr, len=13) ────────┘ (Zero-Copy!)  │
   └── path  : &'a str  (ptr, len=11) ────────────────────────┘ (Zero-Copy!)

LƯỢT DÒNG #2 (Khi `ingest_line` kết thúc -> thời gian sống `'a` CHẤM DỨT!):
  `read_bounded_line` gọi `raw_buf.clear()` & `line_buf.clear()`:
  ┌─────────────────────────────────┐        ┌──────────────────────────────────────────┐
  │ line_buf : String   (ptr| 0|256)├───────►│ Vùng nhớ CŨ (0x55a0_1000) ĐƯỢC GHI ĐÈ!   │
  └─────────────────────────────────┘        └──────────────────────────────────────────┘
  * Nếu giữ `entry` sống qua `clear()`: Borrow Checker chặn ĐỨNG ngay lúc biên dịch (E0502)!
  * Nhờ `cap` giữ nguyên 256B -> 0 malloc/free qua 10 triệu dòng -> Tốc độ tiệm cận phần cứng!
```

---

### 4. Bóc tách Zero-Copy (`LogEntry<'a>`), Quy tắc mượn `[R W O]`, `Parse, Don't Validate` & Chặn Nổ Lực lượng

Sự phối hợp giữa hệ thống thời gian sống (*Lifetime*) ở [Chương 08](./chuong_08.md) và tư duy thiết kế miền *"Parse, don't validate"* ở [Chương 20](./chuong_20.md) thể hiện rõ nét nhất ngay bên trong `LogEntry<'a>` và `LogAnalyzer`:

1. **Vòng đời `'a` và quyền `[R W O]` (*Read — Write — Own*) bảo vệ bộ đệm tái sử dụng**:
   Trong `LogEntry<'a>`, hai trường chuỗi `raw_ip: &'a str` và `path: &'a str` là hai con trỏ béo (*fat pointers*: `ptr + len = 16` byte trên máy `64-bit`) trỏ **thẳng vào vùng nhớ của `line_buf`** chứ không hề cấp phát `String` mới. Ngay khi gọi `let entry = Self::parse_line(trimmed)?;`, biến `line_buf` bước vào trạng thái **bị mượn chia sẻ `[R - -]`**: bất kỳ ai giữ `entry` đều chỉ được đọc, và không một dòng mã nào được phép gọi `line_buf.clear()` hay `line_buf.push_str(...)` (vốn đòi hỏi quyền ghi độc quyền **`[- W -]`**). Chỉ sau khi `ingest_line` hoàn tất việc cập nhật các bộ đếm và thoát khỏi phạm vi hàm, quyền mượn `'a` mới kết thúc, trả lại toàn quyền **`[R W -]`** cho vòng lặp gọi `read_bounded_line` tái sử dụng bộ đệm ở dòng tiếp theo. Trong C hay C++, nếu lập trình viên vô tình lưu `std::string_view` trỏ vào bộ đệm tái sử dụng ra ngoài phạm vi vòng lặp, lỗi **con trỏ treo (*Dangling Pointer* / Use-After-Free)** sẽ âm thầm đọc đè dữ liệu rác của dòng sau; trong Rust 2024, Borrow Checker chứng minh sự bất khả thi của lỗi này về mặt toán học ngay lúc biên dịch.

2. **Chuyển từ chuỗi lỏng lẻo sang kiểu đã kiểm chứng (*Parse, Don't Validate*)**:
   Trong phiên bản sơ khai của nhiều công cụ sinh bởi AI, hàm tách dòng thường cắt năm chuỗi con rồi nhét luôn vào struct: `ip: &'a str`, `method: HttpMethod::Other`, `status: u16`. Cách làm đó ẩn chứa ba lỗ hổng nghiệp vụ:
   - Chuỗi `"not-an-ip"` hay `"999.999.999.999"` vẫn được lưu vào bảng thống kê IP như một khách hàng hợp lệ!
   - Mã trạng thái `999` hay `42` vẫn vượt qua phép `parse::<u16>()`, còn chuỗi `"123"` ở cột phương thức âm thầm rơi vào nhánh `HttpMethod::Other` thay vì bị bắt như một dòng sai cột!
   - Một dòng chứa thêm cột rác thứ sáu hoặc bảy phía sau bị `split_whitespace().next()` bỏ qua im lặng thay vì báo lỗi lệch định dạng.

   Ở `LogPulse v2`, bộ phân tích `LogEntry::parse_line` khóa chặt toàn bộ biên giới hợp lệ ngay tại cửa vào:
   - `client_ip: IpAddr`: phân tích trực tiếp qua `std::net::IpAddr::from_str`. Điểm kỳ diệu về hệ thống là `IpAddr` thuộc kiểu `Copy` (`enum { V4([u8; 4]), V6([u8; 16]) }`, kích thước nhỏ gọn trên Stack) — nghĩa là dù bảng thống kê `ip_stats` theo dõi tới `100.000` địa chỉ IPv4 và IPv6 khác nhau, ta **không cần cấp phát bất kỳ `String` nào trên Heap làm khóa cho bảng băm IP**!
   - `HttpMethod::parse`: chỉ chấp nhận các chữ cái ASCII độ dài `1..=16` (từ chối số và ký hiệu lạ như `123` hoặc `GET_ALL`) và so sánh không phân biệt hoa thường bằng `eq_ignore_ascii_case` không tốn bộ nhớ phụ.
   - `path`: xác thực phải bắt đầu bằng `'/'` hoặc bằng `"*"` (chuẩn phương thức `OPTIONS *` trong HTTP) và không chứa ký tự điều khiển ASCII (`0x00..=0x1F`, `0x7F`).
   - `StatusCode(u16)`: Newtype có hàm khởi tạo `StatusCode::new` chỉ chấp nhận dải hợp lệ theo RFC 9110 là `100..=599`, cung cấp phương thức `.class()` ánh xạ tường minh sang `StatusClass` và `.is_error()` tránh mọi phép so sánh số nguyên ma thuật rải rác.
   - Kiểm tra `parts.next().is_some()` để bắt trọn mọi phần tử dư thừa phía cuối bằng `ParseErrorKind::UnexpectedTrailingTokens`.

3. **Chống Nổ Lực lượng (*Cardinality Explosion*) & Phá hòa Tất định (*Deterministic Tie-Breaking*)**:
   Một rủi ro kinh điển khi chạy công cụ thống kê nhật ký trên môi trường sản xuất là **tấn công bùng nổ số lượng khóa duy nhất (*High-Cardinality Attack*)**: khi một máy quét lỗ hổng gửi `5 triệu` yêu cầu `404` tới `5 triệu` đường dẫn ngẫu nhiên khác nhau (`/wp-login-00001`, `/wp-login-00002`, ...) từ hàng trăm nghìn IP giả mạo, nếu `HashMap` cứ chèn thêm mục mới không giới hạn, bộ nhớ RAM của `LogAnalyzer` sẽ phình ra hàng gigabyte bất chấp tầng I/O đã chạy theo luồng!
   `LogAnalyzer` giải quyết vấn đề này bằng hai ngưỡng trần cứng trong `AnalyzerConfig`: `max_tracked_ips` (`100.000`) và `max_tracked_error_paths` (`4.096`). Khi bảng đạt trần, **mọi IP hoặc đường dẫn đã tồn tại trong bảng vẫn tiếp tục được cộng dồn chính xác**, trong khi khóa hoàn toàn mới sẽ không cấp phát thêm khe bảng băm mà được đếm minh bạch vào `dropped_new_ips` / `dropped_new_error_paths`.

   Đồng thời, `std::collections::HashMap` trong Rust sử dụng thuật toán băm **SipHash 1-3 với khóa ngẫu nhiên khởi tạo mỗi lần chạy tiến trình (*RandomState*)** để chống tấn công từ chối dịch vụ HashDoS. Hệ quả là thứ tự các phần tử khi gọi `ip_stats.iter()` là **phi tất định** giữa các lần chạy! Nếu chỉ dùng `.max_by_key(|x| x.1.requests)` đơn thuần trên hai IP cùng có `10` lượt truy cập, kết quả Top 1 sẽ nhảy ngẫu nhiên qua mỗi lần chạy làm test bị chập chờn (*flaky tests*). Hàm `top_client_ips` và `top_error_paths` áp dụng bộ so sánh tổng thứ tự hai tầng: sắp xếp giảm dần theo số lượt (`b.1.requests.cmp(&a.1.requests)`), và **khi hòa lượt thì phá hòa tăng dần theo giá trị khóa** (`a.0.cmp(&b.0)` vì `IpAddr` và `String` đều cài đặt `Ord`), bảo đảm kết quả đầu ra đồng nhất tuyệt đối `100%` trên mọi máy và mọi lần chạy!

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Một lập trình viên muốn lưu toàn bộ danh sách các dòng nhật ký đã bóc tách để thống kê sau khi đọc tệp, nên viết hàm sau bằng `LogEntry<'_>` của `LogPulse`:

```rust,ignore
fn collect_all_entries<R: BufRead>(mut reader: R) -> Vec<LogEntry<'static>> {
    let mut raw_buf = Vec::new();
    let mut line_buf = String::new();
    let mut entries = Vec::new();
    while let Ok(BoundedLineStatus::Line) =
        read_bounded_line(&mut reader, &mut raw_buf, &mut line_buf, MAX_LINE_BYTES)
    {
        if let Ok(entry) = LogEntry::parse_line(line_buf.trim()) {
            entries.push(entry); // ❌ Lỗi biên dịch tại đây!
        }
    }
    entries
}
```

1. Vì sao trình biên dịch `rustc` **chặn đứng** đoạn mã trên với đồng thời lỗi vòng đời (`E0597`) và lỗi mượn chồng chéo (`E0502` / `E0499`)?
2. Tại sao kiến trúc đúng trong `LogAnalyzer` không giữ `Vec<LogEntry<'_>>` mà chỉ giữ bộ đếm tổng hợp và bảng `HashMap<IpAddr, ClientIpStat>`?

- **Phân tích**:
  1. `LogEntry<'a>` là một cấu trúc mượn tham chiếu trực tiếp vào bộ đệm cục bộ `line_buf` nằm trên Stack của hàm `collect_all_entries`. Thứ nhất, `line_buf` sẽ bị hủy ngay khi hàm kết thúc nên không thể trả ra `Vec<LogEntry<'static>>` (`E0597`: `line_buf` does not live long enough). Thứ hai, ngay cả khi không trả ra khỏi hàm, việc giữ `entry` trong `entries` buộc mượn bất biến vào `line_buf` kéo dài sang vòng lặp kế tiếp, nơi `read_bounded_line` đòi mượn khả biến `&mut line_buf` để gọi `line_buf.clear()` — lập tức va chạm với quy tắc *Aliasing XOR Mutability* (`E0502`).
  2. Giữ lại toàn bộ `Vec<LogEntry>` dù có đổi sang `String` sở hữu cũng phá hủy lợi thế I/O theo luồng vì kéo mức tiêu thụ RAM tăng tuyến tính $O(N)$ theo kích thước tệp. `LogAnalyzer` tiêu thụ ngay từng `LogEntry<'a>` trong một lần duyệt (`single-pass streaming aggregation`), trích xuất `IpAddr` (`Copy`, `0` byte Heap phụ), cập nhật các bộ đếm cố định và thả vòng đời `'a` ngay tại cuối `ingest_line` trước khi `line_buf` được làm sạch cho dòng sau.
</details>

---

### 5. Tầng Trình diễn Tiêm Phụ thuộc (`W: Write`), Canh lề Unicode, JSON RFC 8259 & `BrokenPipe`

Một công cụ CLI chuyên nghiệp phải đứng vững trước ba thách thức thực chiến ở tầng xuất dữ liệu:

1. **Tiêm bộ ghi `W: std::io::Write` & Gom bộ đệm `BufWriter`**:
   Thay vì gọi trực tiếp `println!` (vốn khóa và xả bộ đệm `stdout` sau mỗi dòng, đồng thời gây **hoảng loạn `panic!`** nếu việc ghi ra đường ống gặp lỗi!), `ReportPrinter::write_report` nhận tham số tổng quát `out: &mut W` với `W: Write`. Ở môi trường chạy thật, `main()` khóa `io::stdout().lock()` đúng một lần và bọc trong `BufWriter::new(...)` để gom toàn bộ bảng báo cáo thành một lời gọi hệ thống `write(2)` duy nhất. Trong môi trường kiểm thử, `tests` truyền thẳng `&mut Vec<u8>` để kiểm tra từng byte kết xuất.
2. **An toàn Khung bảng ASCII trên Chuỗi UTF-8 (`fit_table_cell`)**:
   Một cái bẫy kinh điển khi định dạng bảng trong Rust là dùng macro `format!("{:<37}", text)` hoặc cắt chuỗi bằng `&text[..34]`. Nếu `text` là đường dẫn dài `60` ký tự, `{:<37}` **không cắt ngắn** mà đẩy ký tự `|` biên phải lệch ra ngoài `23` cột, làm vỡ toàn bộ khung bảng! Ngược lại, nếu cắt ngây thơ bằng lát cắt byte `&text[..34]` trên một đường dẫn tiếng Việt có dấu như `"/var/log/nhật-ký..."`, chỉ số byte `34` có thể chém ngang giữa một ký tự UTF-8 `3` byte và khiến chương trình `panic!`. Hàm `fit_table_cell(text, width)` đếm đúng theo **số ký tự Unicode (`.chars().count()`)** để đệm khoảng trắng vừa khít khi chuỗi ngắn hơn `width`, hoặc cắt theo `.chars().take(width - 3)` kèm `"..."` khi vượt quá chiều rộng, bảo đảm mọi dòng trong bảng luôn có đúng `66` ký tự từ mép trái tới mép phải.
3. **Tuần tự hóa JSON Chuẩn RFC 8259 Không cần `serde` (`escape_json_str`)**:
   Khi xuất dữ liệu cho `jq` hay hệ thống giám sát tự động qua cờ `--json`, không ít bản nháp do AI viết chỉ dùng `format!("{{\"path\":\"{}\"}}", path)`. Hãy thử nạp vào đường dẫn độc hại `/api/"v1"\admin\n` (một đường dẫn hoàn toàn hợp lệ trong nhật ký máy chủ sau khi giải mã URL hoặc lỗi client!): chuỗi JSON tạo ra lập tức chứa dấu `"` và `\` chưa được thoát, làm vỡ cú pháp JSON hoặc thậm chí cho phép **tiêm trường JSON giả mạo (*JSON Injection*)**. Hàm `escape_json_str` quét từng `char`, chuyển đổi đầy đủ mọi ký tự đặc biệt theo đúng đặc tả **RFC 8259** (`\"`, `\\`, `\b`, `\f`, `\n`, `\r`, `\t`, và toàn bộ ký tự điều khiển `< 0x20` sang dạng `\uXXXX`). Đồng thời `AnalysisReport::to_json_string` nối mảng `top_ips` và `top_error_paths` với kiểm soát chỉ số `if idx > 0 { out.push(','); }` để tuyệt đối không bao giờ sinh lỗi phẩy thừa cuối mảng (*trailing comma*).
4. **Xử lý Lỗi Đóng ống Dẫn Sớm UNIX (`ErrorKind::BrokenPipe`)**:
   Trong hệ sinh thái UNIX, lập trình viên rất hay ghép đường ống như `logpulse big.log | head -n 4`. Sau khi nhận đủ `4` dòng đầu tiên, tiến trình `head` đóng đầu đọc ống dẫn và thoát ngay lập tức. Trên C truyền thống, hệ điều hành gửi tín hiệu `SIGPIPE` giết chết tiến trình ghi. Trong Rust, runtime chủ động thiết lập bỏ qua `SIGPIPE` khi khởi động tiến trình để lời gọi ghi tiếp theo trả về `Err(io::ErrorKind::BrokenPipe)` một cách an toàn; tuy nhiên nếu bạn dùng `println!`, thư viện chuẩn sẽ **hoảng loạn (`panic!`)** vì `println!` không xử lý được lỗi ghi! Bằng cách dẫn truyền toàn bộ việc ghi qua `ignore_broken_pipe(ReportPrinter::write_report(...))`, `LogPulse` nhận diện `ErrorKind::BrokenPipe` như một tín hiệu dừng xuất bình thường và trả về `ExitCode::from(EXIT_OK_CODE)` sạch sẽ không một dòng lỗi thừa.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Giả sử hai tình huống sau xảy ra đồng thời khi chạy một công cụ CLI phân tích log trên máy chủ UNIX:
1. Một kẻ dò quét gửi yêu cầu HTTP tạo ra dòng nhật ký: `10.0.0.9 GET /v1/?q="x"\y 500 120`.
2. Quản trị viên gõ lệnh `logpulse access.log --json | head -c 40` để xem thử phần đầu chuỗi JSON.

Nếu công cụ dùng `format!("{{\"path\":\"{}\"}}", path)` và in bằng `println!("{json}")`, hai sự cố cụ thể nào sẽ xảy ra? Hàm `escape_json_str` và `ignore_broken_pipe` trong `code/ch47/src/main.rs` giải quyết chúng ra sao?

- **Phân tích**:
  1. **Hỏng cấu trúc JSON ở tình huống 1**: Chuỗi `format!` sinh ra `"path":"/v1/?q="x"\y"`. Dấu ngoặc kép ngay trước `x` đóng sớm chuỗi JSON của trường `"path"`, biến `x"\y"` thành rác cú pháp (hoặc trường JSON tiêm vào nếu giá trị khéo léo chứa dấu phẩy và dấu hai chấm!), khiến bộ phân tích JSON (`jq`, Prometheus exporter) báo lỗi cú pháp ngay lập tức. `escape_json_str` chuyển chuỗi đó thành `"/v1/?q=\"x\"\\y"` hợp lệ tuyệt đối theo RFC 8259.
  2. **Hoảng loạn (`panic!`) ở tình huống 2**: Khi `head -c 40` đọc đủ `40` byte và đóng ống dẫn, phần còn lại của `println!` nhận `ErrorKind::BrokenPipe` và lập tức **`panic!`** (`failed printing to stdout: Broken pipe`), in ra thông báo stack trace xấu xí trên `stderr` và thoát với mã `101`. Ngược lại, `run_with_io` ghi qua `ReportPrinter::write_report` bọc trong `ignore_broken_pipe`, bắt riêng `ErrorKind::BrokenPipe` để dừng ghi êm ái và thoát với mã `0`.
</details>

---

### 6. Đối chiếu Liên Ngôn ngữ (`C/C++` vs `Python/JS/Go` vs `Rust 2024`) & Chuẩn mực *Effective Rust*

Bảng dưới đây tổng hợp những đánh đổi kiến trúc cốt lõi khi thiết kế một công cụ CLI phân tích dữ liệu chuẩn sản xuất bằng **C/C++**, nhóm **Python/JS/Go**, và **Rust 2024**:

| Khía cạnh kỹ thuật | `C / C++` | `Python / JavaScript / Go` | `Rust 2024` (`LogPulse`) |
|---|---|---|---|
| **Đối số dòng lệnh & Mã hóa** | `char* argv[]` nhận thẳng byte thô, nhưng dễ lỗi tràn biên `argv[i+1]` hoặc con trỏ `NULL` gây *segfault*. | Python tự giải mã `surrogateescape` lúc chạy; Node.js ép chuỗi dễ sai byte gốc; Go giữ `os.Args` dạng `string` không bảo đảm UTF-8. | **`OsString` (`args_os`) + `PathBuf` + `AsRef<OsStr>`**: cờ kiểm tra UTF-8 nghiêm ngặt, tên tệp giữ nguyên từng byte thô trên UNIX. |
| **Đọc luồng & Dòng khổng lồ** | `fgets` / `getline` nhanh, nhưng lập trình viên tự quản lý `realloc` và `free` rất dễ rò rỉ hoặc tràn bộ đệm. | Python `for line in f:` và Go `bufio.Scanner` (vỡ lỗi ở `64 KiB` mặc định và dừng hẳn nếu gặp dòng dài); dễ gây áp lực GC khi tạo nhiều `string`. | **`BufReader` + `read_bounded_line` (`fill_buf`/`consume`)**: tái sử dụng đúng `1` cặp bộ đệm, trần cứng `64 KiB` chống OOM, tự phục hồi qua lỗi UTF-8. |
| **Zero-Copy & An toàn Con trỏ** | `std::string_view` không sao chép, nhưng nếu bộ đệm tái sử dụng gọi `clear()`/`resize()` sẽ tạo **con trỏ treo** (*Use-After-Free*). | Python/JS/Go hầu như luôn cấp phát chuỗi con mới trên Heap (hoặc giữ cả chuỗi lớn trong slice Go gây rò rỉ RAM ngầm) và nhờ GC thu dọn. | **`LogEntry<'a>` mượn `&'a str` được Borrow Checker chứng minh**: `0` cấp phát chuỗi trung gian, cấm tuyệt đối ghi đè bộ đệm khi slice còn sống! |
| **Xử lý Lỗi & Đóng ống `SIGPIPE`** | Kiểm tra mã trả về `-1`/`errno` dễ bị bỏ sót; `SIGPIPE` mặc định giết tiến trình âm thầm nếu không gọi `signal(SIGPIPE, SIG_IGN)`. | Python ném `BrokenPipeError` ở `stdout` nếu không bắt; Node có thể lỗi stream; Go phải tự kiểm tra `err` trên mỗi lệnh `fmt.Fprintln`. | **`Result<T, CliError/ParseErrorKind>` + `ignore_broken_pipe` + `ExitCode`**: bắt buộc xử lý mọi lỗi tại biên, không bao giờ `.unwrap()` dữ liệu ngoài. |
| **Tính tất định & Đóng gói** | Binary nhỏ và nhanh, nhưng thiếu trình quản lý gói/kiểm thử đồng bộ; phụ thuộc thư viện hệ thống `libc`. | Python/Node đòi hỏi cài runtime (`pip`/`node_modules`), khởi động chậm (`30–150 ms`); Go tạo binary tĩnh nhanh nhưng `map` cố tình xáo trộn thứ tự duyệt! | **Binary tĩnh thuần `std` khởi động `< 2 ms`**: `#![forbid(unsafe_code)]`, `24` test tích hợp sẵn, `Ord` trên `IpAddr` cho Top-N tất định `100%`. |

#### Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`) khi Vibe Coding Công cụ CLI

1. **Thu nhận đối số hệ điều hành (`args` vs `args_os`)**:
   - ❌ **Đối mẫu**: Viết `let args: Vec<String> = std::env::args().collect();` và truy cập `args[1]` ngay lập tức để lấy tên tệp và cờ. Chỉ cần người dùng chạy không đối số hoặc truyền tệp tên lạ trên Linux là tiến trình lập tức hoảng loạn (`index out of bounds` hoặc `invalid unicode`).
   - ✅ **Chuẩn mực**: Dùng `std::env::args_os()` kết hợp hàm thuần `parse_cli_args<S: AsRef<OsStr>>` hỗ trợ `--`, `-` (`stdin`), `CliAction::ShowHelp` (exit `0`), và kiểm tra toàn bộ ca thiếu giá trị bằng `CliError` tường minh.
2. **Đọc nhật ký dung lượng lớn (`read_to_string` / `.lines()` vs `read_bounded_line`)**:
   - ❌ **Đối mẫu**: Dùng `fs::read_to_string(&path)?` (nạp `100%` tệp lên RAM gây OOM) hoặc `for line in BufReader::new(file).lines()` (tạo `N` đối tượng `String` trên Heap và dừng ngang cả tệp nếu dòng thứ `k` chứa `1` byte UTF-8 hỏng).
   - ✅ **Chuẩn mực**: Tái sử dụng một `raw_buf: Vec<u8>` và một `line_buf: String` qua `read_bounded_line` dựa trên `fill_buf()` / `consume()`, đặt trần `MAX_LINE_BYTES` chống bom một dòng và đếm lỗi UTF-8 cục bộ để tiếp tục quét phần còn lại.
3. **Bóc tách dữ liệu & Thống kê (`String` + `.unwrap()` vs `Parse, Don't Validate` + Cardinality Cap)**:
   - ❌ **Đối mẫu**: Giữ `client_ip: String` và `status: u16` thô, dùng `.parse::<u16>().unwrap()`, bỏ qua cột thừa và để `HashMap<String, usize>` phình to vô hạn theo đường dẫn lỗi.
   - ✅ **Chuẩn mực**: Mô hình hóa bằng `IpAddr` (`Copy`), `StatusCode(100..=599)`, `HttpMethod::parse`, `ParseErrorKind` và giới hạn `max_tracked_ips` / `max_tracked_error_paths` kèm phá hòa tất định.
4. **Đầu ra bảng/JSON & `println!` (`println!` cứng vs `W: Write` + `escape_json_str`)**:
   - ❌ **Đối mẫu**: Rải `println!` khắp hàm thống kê, dùng `{:<34}` làm vỡ khung bảng khi đường dẫn dài và ghép chuỗi JSON thô không thoát dấu ngoặc kép hay ký tự điều khiển.
   - ✅ **Chuẩn mực**: Tiêm `out: &mut W` (`W: Write`) kết hợp `BufWriter`, căn lề UTF-8 bằng `fit_table_cell`, thoát JSON chuẩn RFC 8259 bằng `escape_json_str` và bao bọc qua `ignore_broken_pipe`.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Trước khi khảo sát toàn bộ mã nguồn hợp nhất của crate `code/ch47/src/main.rs`, hãy tự biên dịch và chạy lần lượt **5 thí nghiệm độc lập** dưới đây (`rustc --edition 2024`). Mỗi thí nghiệm cô lập một tầng kỹ thuật cốt lõi của **LogPulse** từ ngoài vào trong.

### Thí nghiệm 1: Bộ phân tích Đối số `OsString`, Cờ `--` và Phân tách `CliAction`

Thí nghiệm này chứng minh cách một hàm phân tích CLI thuần túy hỗ trợ đồng thời `--help` (mã `0`), `--flag=value`, ký hiệu `-` (`stdin`), cột mốc `--` bảo vệ tên tệp bắt đầu bằng dấu gạch, và từ chối an toàn khi thiếu tham số thay vì `panic!`.

```rust
use std::ffi::{OsStr, OsString};
use std::path::PathBuf;

#[derive(Debug, PartialEq, Eq)]
enum Source { Stdin, File(PathBuf) }

#[derive(Debug, PartialEq, Eq)]
enum Action { Help, Run { source: Source, json: bool } }

fn parse_args<S: AsRef<OsStr>>(args: &[S]) -> Result<Action, String> {
    let mut source = None;
    let mut json = false;
    let mut after_double_dash = false;

    for raw in args.iter().skip(1) {
        let os = raw.as_ref();
        if after_double_dash {
            source = Some(Source::File(PathBuf::from(os)));
            continue;
        }
        if os == OsStr::new("--") {
            after_double_dash = true;
            continue;
        }
        if os == OsStr::new("-") {
            source = Some(Source::Stdin);
            continue;
        }
        let s = os.to_str().ok_or("Cờ chứa byte không phải UTF-8")?;
        match s {
            "-h" | "--help" => return Ok(Action::Help),
            "-j" | "--json" => json = true,
            flag if flag.starts_with('-') => return Err(format!("Cờ lạ: {flag}")),
            _ => source = Some(Source::File(PathBuf::from(os))),
        }
    }
    let source = source.ok_or("Thiếu tên tệp hoặc '-' cho stdin")?;
    Ok(Action::Run { source, json })
}

fn main() {
    assert_eq!(parse_args(&["logpulse", "--help"]), Ok(Action::Help));
    assert_eq!(
        parse_args(&["logpulse", "--json", "--", "-weird.log"]),
        Ok(Action::Run { source: Source::File(PathBuf::from("-weird.log")), json: true })
    );
    assert_eq!(
        parse_args(&[OsString::from("logpulse"), OsString::from("-")]),
        Ok(Action::Run { source: Source::Stdin, json: false })
    );
    assert!(parse_args(&["logpulse", "--json"]).is_err());
    println!("Thí nghiệm 1 OK: Phân tích OsString, sentinel `--` và Action chuẩn xác!");
}
```

### Thí nghiệm 2: Đọc Luồng Tái sử dụng Bộ đệm Có Trần `max_bytes` & Phục hồi UTF-8

Thí nghiệm này cài đặt lõi của `read_bounded_line` trên `BufRead`, chứng minh hai tính chất quan trọng: (a) dung lượng `capacity` của bộ đệm tái sử dụng không tăng thêm sau dòng bình thường đầu tiên (`0` cấp phát mới ở các dòng sau), và (b) một dòng dài vượt trần `32` byte hoặc chứa byte `0xFF` hỏng UTF-8 bị cô lập gọn mà không làm hỏng các dòng hợp lệ kế tiếp.

```rust
use std::io::{self, BufRead, Cursor};

#[derive(Debug, PartialEq, Eq)]
enum LineState { Ok, TooLong, BadUtf8, Eof }

fn read_bounded<R: BufRead>(
    reader: &mut R,
    raw: &mut Vec<u8>,
    line: &mut String,
    max_bytes: usize,
) -> io::Result<LineState> {
    raw.clear();
    line.clear();
    let mut too_long = false;
    loop {
        let chunk = reader.fill_buf()?;
        if chunk.is_empty() {
            return if !too_long && raw.is_empty() { Ok(LineState::Eof) } else { break };
        }
        if let Some(pos) = chunk.iter().position(|&b| b == b'\n') {
            let take = pos + 1;
            if !too_long && raw.len() + take <= max_bytes { raw.extend_from_slice(&chunk[..take]); }
            else if !too_long { too_long = true; raw.clear(); }
            reader.consume(take);
            break;
        }
        let n = chunk.len();
        if !too_long && raw.len() + n <= max_bytes { raw.extend_from_slice(chunk); }
        else if !too_long { too_long = true; raw.clear(); }
        reader.consume(n);
    }
    if too_long { return Ok(LineState::TooLong); }
    match std::str::from_utf8(raw) {
        Ok(s) => { line.push_str(s); Ok(LineState::Ok) }
        Err(_) => Ok(LineState::BadUtf8),
    }
}

fn main() -> io::Result<()> {
    let mut payload = Vec::new();
    payload.extend_from_slice(b"1.1.1.1 GET /ok 200 10\n");
    payload.extend_from_slice(b"1.1.1.1 GET /very-long-line-exceeding-32-bytes 200 10\n");
    payload.extend_from_slice(b"1.1.1.1 GET /\xff\xfe 200 10\n");
    payload.extend_from_slice(b"1.1.1.1 GET /tail 200 99");

    let mut cur = Cursor::new(payload.as_slice());
    let mut raw = Vec::with_capacity(64);
    let mut line = String::with_capacity(64);
    let initial_ptr = line.as_ptr();

    assert_eq!(read_bounded(&mut cur, &mut raw, &mut line, 32)?, LineState::Ok);
    assert_eq!(read_bounded(&mut cur, &mut raw, &mut line, 32)?, LineState::TooLong);
    assert_eq!(read_bounded(&mut cur, &mut raw, &mut line, 32)?, LineState::BadUtf8);
    assert_eq!(read_bounded(&mut cur, &mut raw, &mut line, 32)?, LineState::Ok);
    assert_eq!(line, "1.1.1.1 GET /tail 200 99");
    assert_eq!(line.as_ptr(), initial_ptr); // Cùng 1 vùng Heap được tái sử dụng!
    assert_eq!(read_bounded(&mut cur, &mut raw, &mut line, 32)?, LineState::Eof);
    println!("Thí nghiệm 2 OK: Đọc luồng 0-reallocation + chặn dòng quá khổ + cách ly UTF-8!");
    Ok(())
}
```

### Thí nghiệm 3: Bóc tách Zero-Copy `LogEntry<'a>` & Kiểm chứng Miền `StatusCode(100..=599)`

Thí nghiệm này kiểm chứng bằng địa chỉ con trỏ bộ nhớ thật (`as_ptr()`) rằng `path` trong `LogEntry<'a>` nằm ngay bên trong dải byte của `line` gốc, đồng thời bắt các lỗi cột thừa, IP giả và mã HTTP nằm ngoài dải `100..=599`.

```rust
use std::net::IpAddr;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct StatusCode(u16);

impl StatusCode {
    fn parse(raw: &str) -> Result<Self, &'static str> {
        let code = raw.parse::<u16>().map_err(|_| "mã trạng thái không phải số")?;
        if (100..=599).contains(&code) { Ok(Self(code)) } else { Err("ngoài dải 100..=599") }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Entry<'a> {
    ip: IpAddr,
    path: &'a str,
    status: StatusCode,
    bytes: u64,
}

fn parse_entry<'a>(line: &'a str) -> Result<Entry<'a>, &'static str> {
    let mut it = line.split_whitespace();
    let ip = it.next().ok_or("thiếu IP")?.parse::<IpAddr>().map_err(|_| "IP sai")?;
    let method = it.next().ok_or("thiếu method")?;
    if !method.bytes().all(|b| b.is_ascii_alphabetic()) { return Err("method sai"); }
    let path = it.next().ok_or("thiếu path")?;
    if !(path.starts_with('/') || path == "*") { return Err("path sai"); }
    let status = StatusCode::parse(it.next().ok_or("thiếu status")?)?;
    let bytes = it.next().ok_or("thiếu bytes")?.parse::<u64>().map_err(|_| "bytes sai")?;
    if it.next().is_some() { return Err("dư cột cuối"); }
    Ok(Entry { ip, path, status, bytes })
}

fn main() {
    let raw_line = "2001:db8::1 GET /api/v1/users 200 1024";
    let e = parse_entry(raw_line).unwrap();
    let start = raw_line.as_ptr() as usize;
    let path_ptr = e.path.as_ptr() as usize;
    assert!(path_ptr >= start && path_ptr < start + raw_line.len()); // Zero-Copy!
    assert!(parse_entry("1.1.1.1 GET / 999 10").is_err());
    assert!(parse_entry("1.1.1.1 GET / 200 10 extra").is_err());
    println!("Thí nghiệm 3 OK: Zero-copy slice tại offset +{} và kiểm tra biên chặt!", path_ptr - start);
}
```

### Thí nghiệm 4: Động cơ Thống kê Giới hạn Lực lượng & Phá hòa Tất định

Thí nghiệm này mô phỏng tình huống tấn công tràn bảng băm khi có quá nhiều địa chỉ IP mới cùng đổ về, xác nhận bộ nhớ bảng IP bị khóa cứng ở ngưỡng `max_ips = 2`, IP đã quen vẫn tiếp tục cộng dồn chuẩn xác, và kết quả hòa lượt luôn trả về thứ tự IP tăng dần tất định.

```rust
use std::collections::HashMap;
use std::net::{IpAddr, Ipv4Addr};

struct BoundedCounter {
    max_ips: usize,
    counts: HashMap<IpAddr, usize>,
    dropped_new_ips: usize,
}

impl BoundedCounter {
    fn new(max_ips: usize) -> Self {
        Self { max_ips, counts: HashMap::new(), dropped_new_ips: 0 }
    }

    fn record(&mut self, ip: IpAddr) {
        if let Some(c) = self.counts.get_mut(&ip) {
            *c += 1;
        } else if self.counts.len() < self.max_ips {
            self.counts.insert(ip, 1);
        } else {
            self.dropped_new_ips += 1;
        }
    }

    fn top_ips(&self) -> Vec<(IpAddr, usize)> {
        let mut items: Vec<_> = self.counts.iter().map(|(&ip, &c)| (ip, c)).collect();
        items.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        items
    }
}

fn main() {
    let ip1 = IpAddr::V4(Ipv4Addr::new(10, 0, 0, 1));
    let ip2 = IpAddr::V4(Ipv4Addr::new(10, 0, 0, 2));
    let ip3 = IpAddr::V4(Ipv4Addr::new(10, 0, 0, 3));

    let mut ctr = BoundedCounter::new(2);
    ctr.record(ip2);
    ctr.record(ip1);
    ctr.record(ip3); // Vượt trần 2 -> bị chặn cấp phát mới!
    ctr.record(ip2);
    ctr.record(ip1); // Hòa 2-2 giữa ip1 và ip2 -> ip1 phải đứng trước!

    assert_eq!(ctr.counts.len(), 2);
    assert_eq!(ctr.dropped_new_ips, 1);
    assert_eq!(ctr.top_ips(), vec![(ip1, 2), (ip2, 2)]);
    println!("Thí nghiệm 4 OK: Trần lực lượng khóa cứng bộ nhớ & phá hòa IP tất định!");
}
```

### Thí nghiệm 5: Kết xuất Tiêm `W: Write`, Cắt ô An toàn UTF-8 & Thoát JSON RFC 8259

Thí nghiệm cuối cùng kiểm chứng tầng trình diễn hoàn toàn không phụ thuộc terminal: chuỗi tiếng Việt dài quá khổ bị cắt gọn mà không hoảng loạn giữa ký tự đa byte, và chuỗi đường dẫn chứa ngoặc kép/ký tự điều khiển được thoát chuẩn RFC 8259 khi ghi vào bộ đệm `Vec<u8>`.

```rust
use std::fmt::Write as FmtWrite;
use std::io::{self, Write};

fn escape_json(input: &str, out: &mut String) {
    for ch in input.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => { let _ = write!(out, "\\u{:04x}", c as u32); }
            c => out.push(c),
        }
    }
}

fn fit_cell(text: &str, width: usize) -> String {
    let n = text.chars().count();
    if n <= width {
        return format!("{text}{}", " ".repeat(width - n));
    }
    let mut s: String = text.chars().take(width.saturating_sub(3)).collect();
    s.push_str("...");
    s
}

fn render_line<W: Write>(out: &mut W, label: &str, raw_path: &str) -> io::Result<()> {
    let mut escaped = String::new();
    escape_json(raw_path, &mut escaped);
    let cell = fit_cell(label, 12);
    writeln!(out, "| {cell} | {{\"path\":\"{escaped}\"}}")
}

fn main() -> io::Result<()> {
    let mut buf = Vec::new();
    render_line(&mut buf, "Nhật ký hệ thống dài", "/api/\"v1\"\\a\nb")?;
    let text = String::from_utf8(buf).unwrap();
    assert!(text.starts_with("| Nhật ký h... | "));
    assert!(text.contains(r#"{"path":"/api/\"v1\"\\a\nb"}"#));
    println!("Thí nghiệm 5 OK: {text}");
    Ok(())
}
```

> **Mã nguồn dự án hoàn chỉnh ([code/ch47/src/main.rs](./code/ch47/src/main.rs))**: Tích hợp trọn vẹn cả bốn tầng của **LogPulse v2** trong một crate thuần `std` (`#![forbid(unsafe_code)]`, `0` phụ thuộc ngoài, `0` cảnh báo dưới `-D warnings`), kèm **`24` unit tests** chạy tất định song song. Bạn có thể chạy minh họa demo tại `code/` bằng `cargo run -p ch47` hoặc kiểm tra toàn bộ bộ test bằng `cargo test -p ch47`.

### Giải phẫu Kiến trúc Crate `ch47` & Bất biến Vận hành

Để hiểu cách các thành phần phối hợp trong [code/ch47/src/main.rs](./code/ch47/src/main.rs), hãy rà soát nhanh sáu phần kiến trúc và các bất biến đã được khóa bằng kiểu dữ liệu và unit test:

1. **Hằng số & Mã thoát POSIX (Phần 0)**: Định nghĩa cứng trần đọc một dòng `MAX_LINE_BYTES = 65_536` (`64 KiB`), giới hạn Top-N mặc định `DEFAULT_TOP_N = 3` (trần `100`), trần lực lượng `DEFAULT_MAX_TRACKED_IPS = 100_000`, `DEFAULT_MAX_ERROR_PATHS = 4_096`, và bốn mã thoát tách biệt (`0` thành công, `1` lỗi tham số CLI, `2` lỗi I/O, `3` vi phạm `--strict`).
2. **Mô hình Miền `Parse, Don't Validate` (Phần 1)**: `HttpMethod`, `StatusCode(u16)` (`100..=599`), `ParseErrorKind` (9 biến thể lỗi chi tiết) và `LogEntry<'a>`. Mọi biến thể `LogEntry<'a>` đạt `Copy` (`raw_ip` và `path` mượn thẳng `&'a str` từ bộ đệm dòng) và chỉ được tạo thành công sau khi kiểm chứng đủ 5 trường, không dư cột cuối, IP hợp lệ (`IpAddr`), đường dẫn bắt đầu bằng `/` hoặc `*`, và số byte `u64` hợp lệ.
3. **Tầng Giao diện CLI (Phần 2)**: `parse_cli_args<S: AsRef<OsStr>>` chuyển từ đối số hệ điều hành sang `CliAction` (`ShowHelp`, `ShowVersion`, `Run(CliConfig)`). Xử lý đầy đủ cờ ngắn/dài (`-h/--help`, `-V/--version`, `-v/--verbose`, `-e/--error-only`, `-s/--strict`, `-j/--json`, `-f/--format`, `--ip-filter`/`--ip`, `-n/--top`), cú pháp `--flag=value`, dấu `-` cho `stdin`, và cột mốc `--` cho phép mở tên tệp bắt đầu bằng `-`. Thử nghiệm `unix_non_utf8_os_args_preserves_file_path_without_panic` được bọc trong `#[cfg(all(test, unix))]` để kiểm chứng giữ nguyên tên tệp không phải UTF-8 trên UNIX mà vẫn biên dịch sạch trên Windows.
4. **Tầng Đọc Luồng Có Giới hạn (Phần 3)**: Hàm `read_bounded_line` dùng `BufRead::fill_buf()` và `consume()`, tái sử dụng đúng một cặp `raw_buf` + `line_buf`, phục hồi qua `ErrorKind::Interrupted`, cắt bỏ an toàn dòng vượt `max_line_bytes` và cô lập dòng chứa UTF-8 hỏng để không làm gián đoạn luồng đọc.
5. **Động cơ Phân tích & Báo cáo Bất biến (Phần 4)**: `LogAnalyzer` phối hợp bộ lọc kép `ip_filter` và `error_only`, cộng tổng byte bằng `saturating_add` (không bao giờ tràn số gây `panic!`), gom thống kê vào `StatusBuckets`, `MethodCounts`, `ParseErrorStats`, bảo vệ bộ nhớ qua ngưỡng `max_tracked_ips` và `max_tracked_error_paths`, kiểm tra `check_strict_policy()` cho cờ `--strict`, và đóng gói kết quả bất biến vào `AnalysisReport` với `top_ips` / `top_error_paths` phá hòa tất định.
6. **Tầng Trình diễn & Điều phối Tiêm I/O (Phần 5–7)**: `ReportPrinter` viết ra mọi `W: Write` (bảng ASCII căn khít `66` ký tự qua `fit_table_cell`, JSON chuẩn RFC 8259 qua `escape_json_str`). Hàm `run_with_io` tách hoàn toàn vòng đời thực thi khỏi `std::env` để `24` kiểm thử đơn vị có thể kiểm chứng từ đầu đến cuối cả `BrokenPipeWriter`, `InterruptedOnceReader`, dòng khổng lồ, lỗi UTF-8, `--strict` exit `3`, và lỗi mở tệp exit `2`.

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Trong quá trình cùng trợ lý AI xây dựng và tái cấu trúc công cụ CLI `LogPulse`, đây là **5 lỗi `rustc` tiêu biểu nhất** tương ứng với hai pha kiểm tra của trình biên dịch:

| Mã lỗi `rustc` | Thông báo mẫu từ `rustc` | Nguyên nhân gốc rễ khi viết CLI | Giải pháp chuẩn kiến trúc Rust 2024 |
|---|---|---|---|
| **`E0599`** | `no method named 'read_line' found for struct 'BufReader<R>'` | AI khởi tạo `BufReader::new(file)` nhưng quên đưa trait `std::io::BufRead` vào phạm vi sử dụng nên phương thức của trait không được tìm thấy. | Thêm `use std::io::BufRead;` (hoặc `Write` khi gọi `.flush()` trên `BufWriter`). |
| **`E0308`** | `mismatched types: expected 'u16', found '&str'` | Một nhánh `match` hoặc `return` sớm trả về chuỗi `&str` trong khi chữ ký hàm quy định `Result<u16, String>` (hoặc nhánh `CliAction` trả kiểu không khớp). | Thống nhất kiểu trả về cho mọi nhánh trong `match` hoặc trả về biến thể lỗi `Err(...)` tường minh. |
| **`E0382`** | `borrow of moved value: 'args'` | Vòng lặp `for arg in args` tiêu thụ quyền sở hữu `Vec<String>` qua `into_iter()`, sau đó câu lệnh in log hoặc kiểm tra độ dài vẫn truy cập lại `args`. | Mượn lát cắt `for arg in &args` hoặc truyền `&[OsString]` vào hàm phân tích để không chiếm quyền sở hữu. |
| **`E0502`** | `cannot borrow 'line_buf' as mutable because it is also borrowed as immutable` | Giữ cấu trúc zero-copy `LogEntry<'a>` (đang mượn `&line_buf`) sống tới sau thời điểm gọi `line_buf.clear()`, hoặc vừa giữ tham chiếu trong `HashMap::get` vừa gọi `HashMap::insert`. | Kết thúc hoàn toàn việc sử dụng `LogEntry<'a>` (hoặc sao chép giá trị `Copy` như `*v`) trước khi thực hiện thao tác thay đổi `&mut`. |
| **`E0597`** | `'temp' does not live long enough` | Cố gắn kết quả mượn từ `parse(&temp)` (biến `temp` khai báo trong khối lệnh con) vào một biến có vòng đời dài hơn nằm bên ngoài khối lệnh đó. | Tiêu thụ `LogEntry<'a>` ngay bên trong vòng đời của bộ đệm nguồn, hoặc sở hữu hóa chuỗi bằng `String` nếu thực sự cần lưu lâu dài. |

### Chẩn đoán Thực tế từ `rustc --edition 2024` Khi Lập trình `LogPulse`

Hãy quan sát chính xác cách trình biên dịch `rustc --edition 2024` phân tách quá trình kiểm tra thành hai pha trên các đoạn mã hay gặp khi Vibe Coding CLI:

```rust,ignore
// ❌ PHA 1: LỖI TRAIT & KIỂU DỮ LIỆU (E0599, E0308 — Dùng `rust,ignore` để minh họa)
use std::io::{self, BufReader};
use std::fs::File;

pub fn phase1_type_errors(path: &str) -> Result<u16, String> {
    let f = File::open(path).map_err(|e| e.to_string())?;
    let mut r = BufReader::new(f);
    let mut line = String::new();
    r.read_line(&mut line).map_err(|e| e.to_string())?; // E0599: thiếu trait `BufRead`
    let status = line.trim().parse().unwrap();
    if status >= 500 {
        return Ok("server_error"); // E0308: kỳ vọng `u16`, nhận `&str`
    }
    Ok(status)
}
```

Khi biên dịch đoạn mã Pha 1 bằng `rustc --edition 2024 --crate-type lib`, trình biên dịch chặn ngay từ vòng kiểm tra trait và kiểu trước khi chạy Borrow Checker:

```text
error[E0599]: no method named `read_line` found for struct `BufReader<R>` in the current scope
  --> /tmp/ch47_diag1.rs:8:7
   |
 8 |     r.read_line(&mut line).map_err(|e| e.to_string())?;
   |       ^^^^^^^^^ method not found in `BufReader<File>`
   |
   = help: items from traits can only be used if the trait is in scope
help: trait `BufRead` which provides `read_line` is implemented but not in scope; perhaps you want to import it
   |
 1 + use std::io::BufRead;

error[E0308]: mismatched types
  --> /tmp/ch47_diag1.rs:11:19
   |
11 |         return Ok("server_error");
   |                -- ^^^^^^^^^^^^^^ expected `u16`, found `&str`
   |                |
   |                arguments to this enum variant are incorrect
```

Sau khi bổ sung `use std::io::BufRead;` và sửa kiểu trả về cho đúng hợp đồng, trình biên dịch bước tiếp sang **Pha 2 (Borrow Checker trên MIR)** và phanh phui trọn bộ ba lỗi sở hữu/mượn kinh điển của công cụ CLI zero-copy:

```rust,ignore
// ❌ PHA 2: LỖI SỞ HỮU & MƯỢN BỘ ĐỆM ZERO-COPY (E0382, E0502, E0597)
use std::collections::HashMap;

pub struct Entry<'a> {
    pub path: &'a str,
}

pub fn parse<'a>(line: &'a str) -> Entry<'a> {
    Entry { path: line.trim() }
}

pub fn phase2_borrow_errors(args: Vec<String>) {
    for arg in args { // Move toàn bộ Vec<String>
        let _ = arg;
    }
    println!("len = {}", args.len()); // E0382: dùng `args` sau khi Move!

    let mut line_buf = String::from("/api/v1/ok");
    let entry = parse(&line_buf);
    line_buf.clear(); // E0502: sửa `line_buf` khi `entry` vẫn đang mượn!
    println!("{}", entry.path);

    let saved: Entry<'_>;
    {
        let temp = String::from("/temp");
        saved = parse(&temp); // E0597: `temp` chết ở `}` phía dưới!
    }
    println!("{}", saved.path);

    let mut counts: HashMap<String, usize> = HashMap::new();
    counts.insert("a".to_string(), 1);
    if let Some(v) = counts.get("a") {
        counts.insert("b".to_string(), *v + 1); // E0502: vừa giữ `&usize` vừa `insert`!
        println!("v = {v}");
    }
}
```

Đầu ra chẩn đoán nguyên bản từ `rustc --edition 2024`:

```text
error[E0382]: borrow of moved value: `args`
  --> /tmp/ch47_diag2.rs:15:26
   |
12 |     for arg in args {
   |                ---- `args` moved due to this implicit call to `.into_iter()`
...
15 |     println!("len = {}", args.len());
   |                          ^^^^ value borrowed here after move
help: consider iterating over a slice of the `Vec<String>`'s content to avoid moving into the `for` loop
   |
12 |     for arg in &args {
   |                +

error[E0502]: cannot borrow `line_buf` as mutable because it is also borrowed as immutable
  --> /tmp/ch47_diag2.rs:19:5
   |
18 |     let entry = parse(&line_buf);
   |                       --------- immutable borrow occurs here
19 |     line_buf.clear();
   |     ^^^^^^^^^^^^^^^^ mutable borrow occurs here
20 |     println!("{}", entry.path);
   |                    ---------- immutable borrow later used here

error[E0597]: `temp` does not live long enough
  --> /tmp/ch47_diag2.rs:25:23
   |
24 |         let temp = String::from("/temp");
   |             ---- binding `temp` declared here
25 |         saved = parse(&temp);
   |                       ^^^^^ borrowed value does not live long enough
26 |     }
   |     - `temp` dropped here while still borrowed
27 |     println!("{}", saved.path);
   |                    ---------- borrow later used here

error[E0502]: cannot borrow `counts` as mutable because it is also borrowed as immutable
  --> /tmp/ch47_diag2.rs:32:9
   |
31 |     if let Some(v) = counts.get("a") {
   |                      ------ immutable borrow occurs here
32 |         counts.insert("b".to_string(), *v + 1);
   |         ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ mutable borrow occurs here
33 |         println!("v = {v}");
   |                        - immutable borrow later used here
```

Phiên bản đã sửa sạch cả năm lỗi trên bằng đúng kỷ luật kiến trúc (mượn `&args`, kết thúc vòng đời `entry` trước khi `clear()`, đọc xong giá trị từ `temp` trước khi rời phạm vi, và sao chép `usize` `Copy` qua `.copied()` để kết thúc mượn `HashMap`), biên dịch với `0` cảnh báo:

```rust
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Cursor};

pub struct CleanEntry<'a> {
    pub path: &'a str,
}

pub fn parse_clean<'a>(line: &'a str) -> CleanEntry<'a> {
    CleanEntry { path: line.trim() }
}

pub fn phase1_fixed(raw: &[u8]) -> Result<u16, String> {
    let mut r = BufReader::new(Cursor::new(raw));
    let mut line = String::new();
    r.read_line(&mut line).map_err(|e| e.to_string())?;
    let status = line
        .trim()
        .parse::<u16>()
        .map_err(|e| format!("lỗi phân tích mã trạng thái: {e}"))?;
    if status >= 500 {
        return Err("phát hiện mã lỗi máy chủ 5xx".to_string());
    }
    Ok(status)
}

pub fn phase2_fixed(args: &[String]) {
    for arg in args {
        let _ = arg;
    }
    println!("len = {}", args.len());

    let mut line_buf = String::from("/api/v1/ok");
    {
        let entry = parse_clean(&line_buf);
        println!("path = {}", entry.path);
    }
    line_buf.clear();

    let saved_owned: String;
    {
        let temp = String::from("/temp");
        let entry = parse_clean(&temp);
        saved_owned = entry.path.to_string();
    }
    println!("saved = {saved_owned}");

    let mut counts: HashMap<String, usize> = HashMap::new();
    counts.insert("a".to_string(), 1);
    if let Some(v) = counts.get("a").copied() {
        counts.insert("b".to_string(), v + 1);
        println!("v = {v}");
    }
}
```

### Cầu nối Production: Companion Crate `code/ch47_cli_prod` (`clap` + `thiserror` + `serde_json`)

Crate chính `code/ch47` cố tình viết bộ phân tích tham số và thoát chuỗi JSON bằng tay để bạn hiểu rõ hợp đồng biên POSIX/RFC 8259 ở tầng nguyên thủy. Trong dự án thực chiến, bạn tái sử dụng đúng kiến trúc 4 tầng đó kết hợp hệ sinh thái crate chuẩn công nghiệp tại companion crate `code/ch47_cli_prod`:

- **`clap` v4 (`#[derive(Parser)]`, `Subcommand`, `ValueEnum`)**: sinh `--help`, kiểm tra `--input=-access.log`, bắt lỗi nhập sai ngay tại tầng biên qua bộ xác thực `FromStr` cho kiểu bọc `HttpStatusFilter(u16)` (`100..=599`) và `NonZeroUsize`.
- **`thiserror` v2 (`CliError`)**: ánh xạ tường minh từng nhóm lỗi sang đúng mã thoát UNIX (`0` đạt chuẩn SLA, `2` lỗi cú pháp/ngữ nghĩa tham số CLI, `1` lỗi I/O hoặc vượt ngưỡng SLA `--max-error-pct`).
- **`serde_json` (`to_writer_pretty`)**: tuần tự hóa cấu trúc `AuditSummary` an toàn tuyệt đối kể cả đường dẫn chứa dấu ngoặc kép `/api/"quoted"` hoặc byte hỏng `0xFF` trên luồng `BufRead` với bộ nhớ cố định.
- **Lệnh kiểm thử**: `cargo test -p ch47_cli_prod` (`21` kiểm thử bao phủ parse cờ, streaming O(1) bộ nhớ, JSON escaping và mã thoát).

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ

1. **Vibe Coding chuẩn sản xuất là quy trình khép kín bốn bước**: Khóa hợp đồng kiểu dữ liệu trước (`Contract-First`), kiểm soát ngữ cảnh đặc tả, viết kiểm thử biên trước khi cài đặt (`SDD/TDD`), rồi dùng thông báo lỗi hai pha của `rustc` để tái cấu trúc về zero-copy.
2. **Tách biệt bốn tầng phụ thuộc một chiều**: `parse_cli_args` (`OsString` + `--` + `CliAction`), `read_bounded_line` + `LogEntry<'a>`, `LogAnalyzer` (`AnalysisReport` bất biến), và `ReportPrinter::write_report<W: Write>` giúp toàn bộ công cụ kiểm thử được `100%` trong bộ nhớ.
3. **Đọc luồng với bộ đệm tái sử dụng và trần `MAX_LINE_BYTES`**: Dùng `fill_buf()` / `consume()` tái sử dụng một `raw_buf` + `line_buf`, chặn bom OOM một dòng và cô lập dòng hỏng UTF-8 để giữ lượng RAM tiêu thụ cố định bất kể tệp log nặng bao nhiêu gigabyte.
4. **`Parse, Don't Validate` & Trần lực lượng**: Dùng `IpAddr` (`Copy`), `StatusCode(100..=599)`, `HttpMethod::parse`, `ParseErrorKind` và trần `max_tracked_ips` / `max_tracked_error_paths` kèm phá hòa `Ord` tất định để vừa tiết kiệm Heap vừa chống suy biến bảng băm.
5. **Đầu ra chuẩn hóa cho cả người và máy**: Canh cột bảng ASCII theo `.chars().count()` chống vỡ biên và hoảng loạn UTF-8, thoát chuỗi JSON chuẩn RFC 8259 không cần `serde`, và xử lý êm `ErrorKind::BrokenPipe` cùng bộ mã thoát POSIX `0 / 1 / 2 / 3`.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Bộ đánh giá ngưỡng SLA `evaluate_sla_health` trên `AnalysisReport`)**:
   Sử dụng trực tiếp `LogAnalyzer`, `AnalyzerConfig`, `AnalysisReport`, `PolicyViolation` và `SAMPLE_ACCESS_LOG` từ `code/ch47/src/main.rs`, viết hàm:
   ```rust,ignore
   pub fn evaluate_sla_health(
       report: &AnalysisReport,
       max_error_rate_pct: f64,
   ) -> Result<String, PolicyViolation>
   ```
   - Nếu `report.matched_requests == 0`, trả về `Ok("SLA OK: không có yêu cầu khớp bộ lọc".to_string())`.
   - Nếu `report.error_rate_percent() > max_error_rate_pct` hoặc `report.status.server_5xx > 0` hoặc `report.parse_errors.total_skipped() > 0`, trả về `Err(PolicyViolation { server_errors: report.status.server_5xx, skipped_lines: report.parse_errors.total_skipped() })`.
   - Ngược lại, trả về chuỗi thông báo đạt chuẩn SLA kèm tỷ lệ lỗi định dạng hai chữ số thập phân. Viết `fn main()` kiểm chứng trên dữ liệu sạch, dữ liệu rỗng và `SAMPLE_ACCESS_LOG`.

2. **Bài tập 2 (Trung bình — Bộ lọc dòng lỗi & Xuất CSV an toàn chống tiêm công thức bảng tính)**:
   Sử dụng `LogEntry` và `ParseErrorKind` của crate `ch47`, viết hai hàm `pub fn format_safe_csv_cell(raw: &str) -> String` và `pub fn extract_safe_csv_errors(lines: &[&str]) -> (Vec<String>, usize)`:
   - `format_safe_csv_cell` thoát mọi dấu ngoặc kép `"` thành `""`, bọc giá trị trong cặp `"..."`, và **chống lỗ hổng tiêm công thức CSV (*CSV Formula Injection*)**: nếu `raw` (sau khi bỏ khoảng trắng đầu) bắt đầu bằng `=`, `+`, `-`, `@`, `\t`, hoặc `\r`, tự động chèn dấu nháy đơn `'` vào đầu giá trị bên trong ô CSV.
   - `extract_safe_csv_errors` duyệt từng dòng trong `lines` (bỏ qua dòng trống hoặc `#`), bóc tách zero-copy bằng `LogEntry::parse_line`, đếm dòng lỗi cú pháp vào biến tổng `malformed`, chỉ giữ các dòng có `entry.status.is_error()` (`4xx` và `5xx`), và định dạng thành `ip,method,path_cell,status,bytes` qua `format_safe_csv_cell(entry.path)`. Kiểm chứng bằng `fn main()` trên cả đường dẫn chứa dấu `"` lẫn chuỗi tiêm công thức `=cmd|calc`.

3. **Bài tập 3 (Nâng cao — Hợp nhất Đường ống `run_with_io` cho Kiểm toán Lô theo IP & Chính sách `--strict`)**:
   Sử dụng trực tiếp `run_with_io`, `EXIT_OK_CODE`, `EXIT_CLI_ERROR_CODE`, `EXIT_POLICY_BREACH_CODE` từ `code/ch47/src/main.rs`, viết hàm:
   ```rust,ignore
   pub fn audit_log_stream_batch(
       ip_filter: &str,
       log_payload: &str,
   ) -> (ExitCode, String, String)
   ```
   - Chuyển đổi các đối số sang `Vec<OsString>` tương ứng lệnh `logpulse - --strict --json --ip-filter <ip_filter>`.
   - Truyền `Cursor::new(log_payload.as_bytes())` làm `stdin` vào `run_with_io` cùng hai bộ đệm `Vec<u8>` cho `stdout` và `stderr`.
   - Trả về bộ ba `(exit_code, stdout_utf8, stderr_utf8)` và viết `fn main()` kiểm chứng cả ba kịch bản: IP sạch không có `5xx` (`EXIT_OK_CODE`), IP có `502` (`EXIT_POLICY_BREACH_CODE`), và IP sai định dạng (`EXIT_CLI_ERROR_CODE`).

---

### Gợi ý & Lời giải

<details>
<summary><b>Bài tập 1 — Gợi ý</b></summary>

Kiểm tra `report.matched_requests == 0` trước để tránh phép chia không hoặc trả chuỗi rỗng. Gọi `let rate = report.error_rate_percent();` và `let skipped = report.parse_errors.total_skipped();`. So sánh `rate > max_error_rate_pct || report.status.server_5xx > 0 || skipped > 0` để trả `Err(PolicyViolation { ... })`.
</details>

<details>
<summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
pub fn evaluate_sla_health(
    report: &AnalysisReport,
    max_error_rate_pct: f64,
) -> Result<String, PolicyViolation> {
    if report.matched_requests == 0 {
        return Ok("SLA OK: không có yêu cầu khớp bộ lọc".to_string());
    }
    let rate = report.error_rate_percent();
    let skipped = report.parse_errors.total_skipped();
    if rate > max_error_rate_pct || report.status.server_5xx > 0 || skipped > 0 {
        return Err(PolicyViolation {
            server_errors: report.status.server_5xx,
            skipped_lines: skipped,
        });
    }
    Ok(format!(
        "SLA OK: {} yêu cầu, tỷ lệ lỗi {:.2}% (ngưỡng {:.2}%)",
        report.matched_requests, rate, max_error_rate_pct
    ))
}

fn main() {
    let mut clean = LogAnalyzer::with_config(AnalyzerConfig::default());
    clean
        .load_from_reader(Cursor::new(
            b"10.0.0.1 GET /health 200 64\n10.0.0.2 GET /missing 404 32\n",
        ))
        .unwrap();
    let clean_report = clean.build_report();
    assert!(evaluate_sla_health(&clean_report, 60.0).is_ok());
    assert!(evaluate_sla_health(&clean_report, 10.0).is_err());

    let mut sample = LogAnalyzer::new(false);
    sample
        .load_from_reader(Cursor::new(SAMPLE_ACCESS_LOG.as_bytes()))
        .unwrap();
    let sample_report = sample.build_report();
    assert_eq!(
        evaluate_sla_health(&sample_report, 80.0),
        Err(PolicyViolation {
            server_errors: 2,
            skipped_lines: 1,
        })
    );
    println!("Bài tập 1 hoàn tất: kiểm định SLA trên AnalysisReport chuẩn xác!");
}
```
</details>

<details>
<summary><b>Bài tập 2 — Gợi ý</b></summary>

Viết trước `pub fn format_safe_csv_cell(raw: &str) -> String`: kiểm tra ký tự đầu sau `trim_start()` có thuộc `['=', '+', '-', '@', '\t', '\r']` không để gắn tiền tố `'`, thoát mọi `"` thành `""`, và bọc cặp `"..."`. Trong `extract_safe_csv_errors`, bỏ qua dòng trống hoặc bắt đầu bằng `#`, gọi `LogEntry::parse_line(trimmed)`, đếm mọi nhánh `Err(_)` vào `malformed`, và giữ các bản ghi thỏa `entry.status.is_error()`.
</details>

<details>
<summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
pub fn format_safe_csv_cell(raw: &str) -> String {
    let needs_formula_guard = raw
        .trim_start()
        .chars()
        .next()
        .is_some_and(|c| matches!(c, '=' | '+' | '-' | '@' | '\t' | '\r'));
    let mut out = String::with_capacity(raw.len() + 4);
    out.push('"');
    if needs_formula_guard {
        out.push('\'');
    }
    for ch in raw.chars() {
        if ch == '"' {
            out.push_str("\"\"");
        } else {
            out.push(ch);
        }
    }
    out.push('"');
    out
}

pub fn extract_safe_csv_errors(lines: &[&str]) -> (Vec<String>, usize) {
    let mut rows = Vec::new();
    let mut malformed = 0usize;

    for &raw in lines {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        match LogEntry::parse_line(trimmed) {
            Ok(entry) if entry.status.is_error() => {
                rows.push(format!(
                    "{},{},{},{},{}",
                    entry.client_ip,
                    entry.method,
                    format_safe_csv_cell(entry.path),
                    entry.status,
                    entry.response_bytes
                ));
            }
            Ok(_) => {}
            Err(ParseErrorKind::InvalidIp)
            | Err(ParseErrorKind::InvalidMethod)
            | Err(ParseErrorKind::InvalidPath)
            | Err(ParseErrorKind::InvalidStatusCode)
            | Err(ParseErrorKind::InvalidByteCount)
            | Err(ParseErrorKind::MissingFields)
            | Err(ParseErrorKind::UnexpectedTrailingTokens)
            | Err(ParseErrorKind::LineTooLong)
            | Err(ParseErrorKind::InvalidUtf8) => malformed += 1,
        }
    }

    (rows, malformed)
}

fn main() {
    assert_eq!(format_safe_csv_cell("=cmd|calc"), "\"'=cmd|calc\"");
    assert_eq!(format_safe_csv_cell("  +SUM(A1:A2)"), "\"'  +SUM(A1:A2)\"");

    let lines = [
        "# comment line",
        "10.0.0.1 GET /ok 200 128",
        "10.0.0.2 POST /checkout?err=timeout 500 64",
        "10.0.0.3 GET /\"quoted\" 404 32",
        "bad-line-only-two-tokens GET",
    ];
    let (rows, malformed) = extract_safe_csv_errors(&lines);
    assert_eq!(malformed, 1);
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0], "10.0.0.2,POST,\"/checkout?err=timeout\",500,64");
    assert_eq!(rows[1], "10.0.0.3,GET,\"/\"\"quoted\"\"\",404,32");
    println!("Bài tập 2 hoàn tất: {} dòng CSV an toàn, {} dòng rác!", rows.len(), malformed);
}
```
</details>

<details>
<summary><b>Bài tập 3 — Gợi ý</b></summary>

Tạo `vec![OsString::from("logpulse"), OsString::from("-"), OsString::from("--strict"), OsString::from("--json"), OsString::from("--ip-filter"), OsString::from(ip_filter)]`. Gọi `run_with_io(&args, Cursor::new(log_payload.as_bytes()), &mut out, &mut err)` rồi chuyển `out` và `err` qua `String::from_utf8`.
</details>

<details>
<summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
pub fn audit_log_stream_batch(
    ip_filter: &str,
    log_payload: &str,
) -> (ExitCode, String, String) {
    let args = vec![
        OsString::from("logpulse"),
        OsString::from("-"),
        OsString::from("--strict"),
        OsString::from("--json"),
        OsString::from("--ip-filter"),
        OsString::from(ip_filter),
    ];
    let mut stdout_buf = Vec::new();
    let mut stderr_buf = Vec::new();
    let code = run_with_io(
        &args,
        Cursor::new(log_payload.as_bytes()),
        &mut stdout_buf,
        &mut stderr_buf,
    );
    (
        code,
        String::from_utf8(stdout_buf).unwrap_or_default(),
        String::from_utf8(stderr_buf).unwrap_or_default(),
    )
}

fn main() {
    let payload = "\
10.0.0.1 GET /home 200 1024
10.0.0.2 POST /checkout 502 256
10.0.0.1 GET /static/app.js 200 2048
";

    let (ok_code, ok_out, ok_err) = audit_log_stream_batch("10.0.0.1", payload);
    assert_eq!(ok_code, ExitCode::from(EXIT_OK_CODE));
    assert!(ok_out.contains("\"matched_requests\":2"));
    assert!(ok_err.is_empty());

    let (breach_code, breach_out, breach_err) = audit_log_stream_batch("10.0.0.2", payload);
    assert_eq!(breach_code, ExitCode::from(EXIT_POLICY_BREACH_CODE));
    assert!(breach_out.contains("\"server_5xx\":1"));
    assert!(breach_err.contains("--strict"));

    let (cli_err_code, _, cli_err_msg) = audit_log_stream_batch("not-an-ip", payload);
    assert_eq!(cli_err_code, ExitCode::from(EXIT_CLI_ERROR_CODE));
    assert!(cli_err_msg.contains("--ip-filter"));
    println!("Bài tập 3 hoàn tất: toàn bộ đường ống run_with_io và mã thoát POSIX chuẩn xác!");
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Andrej Karpathy — *Software 3.0 & Spec-Driven AI Engineering* (2025): vai trò kiến trúc sư, quản trị ngữ cảnh và vòng lặp kiểm chứng.
2. Kent Beck — *Test-Driven Development: By Example* (Addison-Wesley, 2002): dùng TDD làm trọng tài khách quan khi cộng tác với AI.
3. Rust CLI Working Group — *Command Line Applications in Rust* (<https://rust-cli.github.io/book/>) & *`clap` v4 / `thiserror` v2 Documentation*.
