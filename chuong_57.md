# Chương 57: Bảo mật ứng dụng Web — OSWE: SQLi, XSS, IDOR, SSRF, Xác thực & Path Traversal (Web Application Security)

## Giới thiệu & Mục tiêu học tập

Ở [Chủ đề 7](./chuong_42.md) (từ [Chương 37](./chuong_37.md) đến [Chương 42](./chuong_42.md)), bạn đã tiếp cận an toàn hệ thống ở tầng bộ nhớ theo tinh thần chứng chỉ **OSCP**: tràn bộ đệm ngăn xếp, đọc vượt biên vùng nhớ tự do, định dạng chuỗi và gia cố mã máy. Khi bước lên tầng **ứng dụng web**, bức tranh hiểm họa thay đổi hoàn toàn về bản chất. Hầu hết lỗ hổng web nghiêm trọng không phát sinh từ lỗi quản lý con trỏ hay giải phóng bộ nhớ sai, mà xuất phát từ một sai lầm mang tính kiến trúc tại **ranh giới tin cậy** (*Trust Boundary*): chương trình đón nhận chuỗi byte chưa đáng tin cậy từ trình duyệt hoặc API bên ngoài, rồi đưa thẳng chuỗi đó vào bộ phân tích cú pháp SQL, trình kết xuất DOM của trình duyệt, lời gọi mạng nội bộ của máy chủ, hoặc bộ phân giải đường dẫn tệp của hệ điều hành.

Lịch sử an ninh mạng thế giới liên tục chứng kiến những sự cố gây thiệt hại hàng trăm triệu đô-la xuất phát chính xác từ những đường nứt ranh giới này:

1. **Sự cố Capital One năm 2019 (SSRF tới Metadata Đám mây)**: Một tường lửa ứng dụng web cấu hình sai trên hạ tầng AWS EC2 đã cho phép kẻ tấn công chuyển tiếp yêu cầu HTTP nội bộ từ chính máy chủ đó tới địa chỉ `169.254.169.254` — dịch vụ *Instance Metadata Service (IMDS)*. Phản hồi nội bộ trả về thông tin xác thực IAM tạm thời gắn trên máy chủ, giúp kẻ tấn công truy xuất kho lưu trữ đám mây và làm rò rỉ dữ liệu của khoảng 106 triệu khách hàng tại Mỹ và Canada. Lỗi không nằm ở thuật toán mã hóa, mà ở việc máy chủ thực hiện yêu cầu mạng theo đích đến do bên ngoài kiểm soát mà không khóa chặt danh sách trắng hay ranh giới mạng nội bộ.
2. **Lỗ hổng Apache HTTP Server năm 2021 (`CVE-2021-41773` & `CVE-2021-42013` — Path Traversal)**: Ở phiên bản 2.4.49, cơ chế chuẩn hóa đường dẫn URL bị thay đổi thứ tự xử lý khiến chuỗi mã hóa phần trăm đại diện cho dấu chấm (`.%2e`) thoát qua bước kiểm tra ranh giới thư mục gốc trước khi được giải mã thành dấu điều hướng cha. Bản vá đầu tiên ở phiên bản 2.4.50 tiếp tục bị vượt mặt qua kỹ thuật mã hóa kép (`CVE-2021-42013`), biến lỗi đọc tệp tùy ý thành thực thi mã từ xa khi mô-đun CGI được bật. Bài học xương máu ở đây là **thứ tự chuẩn hóa và kiểm tra** mang tính sống còn.
3. **Lỗ hổng Progress MOVEit Transfer năm 2023 (`CVE-2023-34362` — SQL Injection, CVSS 9.8)**: Chỉ từ một lỗ hổng tiêm mã SQL không cần xác thực trên giao diện web truyền tệp, kẻ tấn công có thể thao túng trực tiếp cơ sở dữ liệu nền, thả web shell và đánh cắp dữ liệu của hàng trăm tổ chức toàn cầu. Chỉ một điểm nối chuỗi SQL đơn lẻ đã phá hủy toàn bộ các lớp bảo vệ phía trên.

Chương này tiếp cận bảo mật ứng dụng web theo tinh thần chứng chỉ **OSWE (*Offensive Security Web Expert*)** — chuẩn mực hàng đầu về kiểm toán mã nguồn hộp trắng (*white-box code review*). Thay vì học vẹt các chuỗi thử nghiệm (*payload*) một cách rời rạc, người học OSWE đọc mã nguồn như một kẻ tấn công để tìm ra đúng nơi dữ liệu biến thành mã thực thi, sau đó **tái thiết kế kiến trúc phòng thủ ngay tại kiểu dữ liệu và biên hàm**. Mọi kỹ thuật trong chương đều được xây dựng đồng bộ với các nguyên lý nền tảng bạn đã học ở [Chương 10](./chuong_10.md) về kiểu tổng `enum`, [Chương 11](./chuong_11.md) về xử lý lỗi tường minh `Result`, [Chương 20](./chuong_20.md) về kiểu bọc kiểm chứng (*Parse, don't validate*), và [Chương 55](./chuong_55.md) về kiểm thử tất định không phụ thuộc mạng thật. Sau chương này, phần lõi phòng thủ sẽ nối thẳng sang phát triển dịch vụ web với Axum ở [Chương 61](./chuong_61.md), giao diện WebAssembly ở [Chương 62](./chuong_62.md), cầu IPC desktop ở [Chương 63](./chuong_63.md), giao thức mạng ở [Chương 65](./chuong_65.md), và động cơ khai thác hộp trắng ở [Chương 100](./chuong_100.md). Toàn bộ thuật ngữ kỹ thuật Việt–Anh được chuẩn hóa theo [Bảng thuật ngữ](./GLOSSARY.md).

> **Tuyên bố phạm vi giáo dục**: Mọi đoạn mã mô phỏng tấn công và phòng thủ trong chương đều chạy hoàn toàn ngoại tuyến trên dữ liệu tổng hợp trong bộ nhớ (`MockUserDb`, `MockDnsResolver`, `VirtualVfs`). Không có kết nối mạng thật, không thao tác tệp hệ thống thật và không nhắm tới bất kỳ hạ tầng bên ngoài nào.

Mục tiêu học tập của chương này:
- Phân tích cơ chế bẻ cong cây cú pháp SQL và tách rời tham số khỏi mã lệnh.
- Ngăn XSS bằng bộ thoát theo ngữ cảnh, kiểu bọc SafeHtml và chính sách CSP.
- Triệt tiêu IDOR, cô lập tenant và chặn Mass Assignment qua chữ ký kiểu tĩnh.
- Phòng thủ SSRF đa tầng gồm danh sách trắng, ghim IP chống DNS Rebinding và redirect.
- Cài đặt xác thực bền vững bằng so sánh hằng thời gian, token ký số và CSRF.
- Chặn Path Traversal qua giải mã đơn lượt, Path::components và chuẩn hóa symlink.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Hãy hình dung ứng dụng web của bạn như một **trụ sở đại sứ quán có kho lưu trữ hồ sơ mật và đội ngũ giao liên nội bộ**. Mọi yêu cầu từ công dân bên ngoài gửi vào quầy tiếp tân đều phải đi qua một cửa kính chống đạn gọi là **ranh giới tin cậy** (*Trust Boundary*). Sáu lớp lỗ hổng web kinh điển trong chương chính là sáu cách kẻ gian đánh lừa nhân viên trực quầy để phá vỡ ranh giới này:

```text
┌───────────────────────────────────────────────────────────────────────────────────────────┐
│           HÌNH TƯỢNG ĐỜI SỐNG: TRỤ SỞ ĐẠI SỨ QUÁN & 6 CÁCH VƯỢT RANH GIỚI TIN CẬY         │
├───────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                           │
│  1. SQL INJECTION  = Khách điền vào phiếu xin tra cứu tên: "An' HOẶC MỞ TOÀN BỘ TỦ!"      │
│                      Thư ký đọc liền một mạch cả tên lẫn mệnh lệnh cho thủ kho làm theo.  │
│                      → Sửa: Tách phiếu làm 2 ngăn rời — Ngăn Lệnh cố định, Ngăn Giá Trị.  │
│                                                                                           │
│  2. XSS            = Khách viết lời bình lên bảng tin bằng mực tàng hình chứa mệnh lệnh.  │
│                      Ai tới đọc bảng tin đều vô tình thực hiện lệnh lấy trộm chìa khóa.   │
│                      → Sửa: Đóng dấu niêm phong văn bản thường ("chỉ chữ, cấm lệnh").     │
│                                                                                           │
│  3. IDOR (BOLA)    = Khách cầm vé tủ số 100 nhưng điền tay thành số 101 rồi nhận hồ sơ!   │
│                      Nhân viên chỉ kiểm tra tủ 101 có tồn tại mà quên đối chiếu tên chủ.  │
│                      → Sửa: Muốn mở khóa tủ BẮT BUỘC kẹp thẻ căn cước + mã công ty.       │
│                                                                                           │
│  4. SSRF           = Nhờ nhân viên nội bộ "ra phố mua sách ở địa chỉ X", nhưng X lại là   │
│                      "phòng két sắt tầng hầm". Nhân viên có thẻ nội bộ nên mở cửa luôn!   │
│                      → Sửa: Chỉ giao dịch với danh sách cửa hàng tin cậy & chốt địa chỉ.  │
│                                                                                           │
│  5. AUTH & CSRF    = Nghe tiếng mở két để đoán từng số; hoặc gửi thư giả mạo mượn tay     │
│                      khách đang mở sẵn phiên làm việc để bấm nút chuyển tiền hộ.          │
│                      → Sửa: Khóa xoay đủ vòng bất biến + tem xác nhận dùng đúng 1 lần.    │
│                                                                                           │
│  6. PATH TRAVERSAL = Xin rút hồ sơ trong ngăn "Khách" nhưng viết "../../Hồ sơ Mật", hoặc  │
│                      đặt sẵn một ống dẫn bí mật (symlink) từ ngăn Khách sang phòng Mật.   │
│                      → Sửa: Giải mã tên trước, cấm "..", và soi tận đích cuối của ống dẫn │
└───────────────────────────────────────────────────────────────────────────────────────────┘
```

- **Tách phiếu lệnh khỏi ô điền chữ (SQL Injection)**: Nếu nhân viên nhận lời nói miệng *"Tìm cho tôi hồ sơ tên An hoặc hồ sơ nào cũng được"* rồi chuyển nguyên văn thành chỉ thị cho kho lưu trữ, cấu trúc yêu cầu đã bị thay đổi ngay khi đặt câu. Ngược lại, một **biểu mẫu chuẩn hóa** (*Prepared Statement*) luôn tách khung chỉ thị (`SELECT ... WHERE username = ?`) ra một tờ giấy khác với ô điền giá trị (`[param_0]`). Dù kẻ gian viết cả một bài văn mệnh lệnh vào ô điền giá trị, thủ kho chỉ xem toàn bộ chuỗi đó như một nhãn tên bình thường để đối chiếu chữ ký tự.
- **Đóng khung ngữ cảnh trước khi dán lên bảng tin (XSS)**: Trong một tòa nhà có nhiều bảng tin — bảng tin chữ viết thường, ô gắn nhãn thuộc tính, bảng chỉ đường (`href`), và ngăn máy tính tự động (`<script>` JSON) — mỗi nơi lại có một bộ máy đọc hiểu hoàn toàn khác nhau. Che dấu `<` bằng `&lt;` ngăn người đọc nhầm chữ thành thẻ HTML, nhưng lại vô nghĩa nếu kẻ gian đặt đường dẫn `javascript:...` vào biển chỉ đường `href`. Vì vậy, người phòng thủ không dùng một bình xịt hóa chất duy nhất cho mọi bề mặt, mà bọc từng dữ liệu vào đúng lớp bảo vệ của bề mặt nơi nó sắp xuất hiện.
- **Thẻ năng lực và ống dẫn bí mật (IDOR, SSRF & Path Traversal)**: Điểm chung sâu xa của ba lỗ hổng kiểm soát tài nguyên này là chúng đều khai thác khoảng trống giữa *lúc kiểm tra* và *lúc thực thi*, hoặc sự thiếu hụt thông tin ngữ cảnh ở hàm thực thi. Nếu hàm phát biên lai bắt buộc phải nhận một **chứng từ năng lực** (*Capability Token* như `AuthorizedInvoice`) vốn chỉ được cấp bởi cổng kiểm tra sở hữu và công ty (*tenant*), lập trình viên không bao giờ có thể vô tình gọi hàm phát biên lai cho sai chủ sở hữu. Tương tự, trong SSRF, việc kiểm tra tên miền xong rồi mới tra DNS để kết nối giống như bảo vệ kiểm tra địa chỉ ghi trên phong bì, nhưng kẻ gian lại lén tráo tờ giấy địa chỉ bên trong trước khi tài xế xuất phát (*DNS Rebinding*); giải pháp duy nhất là tra địa chỉ thực tế một lần, kiểm tra xong thì **ghim chặt tọa độ IP đó** và giao tận tay cho tài xế.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. SQL Injection: Tách Rời Cây Cú Pháp AST Khỏi Bộ Đệm Tham Số & Lỗ Hổng `ORDER BY`

#### 1.1. Vì sao lọc ký tự xấu luôn thất bại trước tư duy OSWE?

Sai lầm phổ biến nhất của kỹ sư mới làm web là viết một hàm dọn dẹp kiểu blacklist: xóa dấu nháy đơn `'`, xóa cụm `--`, hoặc lọc từ khóa `OR`, `UNION`, `SELECT`. Trong thực chiến kiểm thử xâm nhập hộp trắng, mọi bộ lọc đen như vậy đều thất bại vì ba nguyên nhân gốc rễ. Thứ nhất, nếu máy chủ chỉ xóa một lần từ khóa `SELECT` mà không lặp đệ quy, chuỗi `SELSELECTECT` sau khi xóa phần giữa lại tái tạo hoàn chỉnh từ khóa `SELECT`. Thứ hai, nhiều hệ quản trị cơ sở dữ liệu xử lý đa dạng ký tự tương đương, chú thích nội tuyến (`/*!50000OR*/`), hoặc nối chuỗi qua mã ASCII khiến bộ lọc chuỗi đơn giản mất tác dụng. Thứ ba, quan trọng nhất về mặt nguyên lý biên dịch: **một ký tự nháy đơn hoàn toàn hợp lệ trong dữ liệu thật** (như tên người `O'Connor` hay chuỗi mật khẩu), nên việc biến đổi hay xóa bỏ dữ liệu đầu vào vừa phá hỏng tính đúng đắn nghiệp vụ vừa không giải quyết được bản chất bài toán.

Bản chất của lỗ hổng SQL Injection (`CWE-89`, thuộc nhóm `A03:2021 Injection` của OWASP) nằm ở **ranh giới giữa phân tích từ vựng và phân tích cú pháp** bên trong động cơ cơ sở dữ liệu. Khi một chuỗi SQL đi vào cơ sở dữ liệu, nó trải qua bốn giai đoạn tuần tự: tách từ (*Lexing*), dựng cây cú pháp trừu tượng (*AST Parsing*), lập kế hoạch thực thi (*Query Planning*), và chạy trên dữ liệu (*Execution*).

```text
[A] GHÉP CHUỖI TRỰC TIẾP (DÍNH LỖI — Dữ liệu xâm nhập TRƯỚC bộ tách từ!)

  input = "admin' OR '1'='1"
     │
     ▼  format!("SELECT * FROM users WHERE username = '{input}'")
  Chuỗi SQL thô: "SELECT * FROM users WHERE username = 'admin' OR '1'='1'"
     │
     ▼  tokenize_sql()  <── ĐỌC CẢ CHUỖI NHƯ MÃ LỆNH!
  Tokens: [Select, Star, From, Ident("users"), Where, Ident("username"), Eq,
           StrLit("admin"), Or, StrLit("1"), Eq, StrLit("1")]
                            ▲
                            └── BIẾN ĐỔI CẤU TRÚC CÂY AST!
  AST sinh ra:  Or( Eq(Col("username"), "admin"),  Eq("1", "1") )
                                                       ▲
                                                       └── LUÔN ĐÚNG VỚI MỌI HÀNG!

[B] TRUY VẤN THAM SỐ HÓA (AN TOÀN — Tách AST & Tham số qua 2 kênh riêng!)

  Template cố định ──► tokenize_sql() ──► AST Cố định: Eq(Col("username"), Param(0))
                                                                             ▲
  input = "admin' OR '1'='1" ──► SqlValue::Text("admin' OR '1'='1") ─────────┘
                                 (Đưa thẳng vào nút lá Param(0) lúc chạy,
                                  KHÔNG BAO GIỜ đi qua bộ tách từ SQL!)
```

Quan sát sơ đồ trên và đối chiếu trực tiếp với `MockUserDb` trong `code/ch57/src/main.rs`: khi gọi `build_vulnerable_sql("admin' OR '1'='1")`, dấu nháy đơn trong dữ liệu đầu vào đóng sớm chuỗi hằng `'admin'`, mở đường cho từ khóa `OR` và biểu thức hằng đúng `'1'='1'` trở thành nhánh con mới của cây cú pháp `SqlExpr::Or`. Khi `eval_expr` duyệt qua ba bản ghi trong bảng `users` (`admin`, `an`, và `binh_locked`), nhánh phải của `Or` trả về `true` cho mọi hàng, làm lộ toàn bộ dữ liệu bảng. Nguy hiểm không kém là kỹ thuật **cắt cụt bằng chú thích** (`build_vulnerable_active_user_sql("binh_locked' -- ")`): dấu `--` nuốt trọn đoạn kiểm tra `AND active = 1` phía sau trong giai đoạn tách từ, cho phép kẻ tấn công đăng nhập vào tài khoản đã bị vô hiệu hóa `binh_locked`!

#### 1.2. Cách Prepared Statement bất biến hóa cây AST & Vùng mù `ORDER BY`

Trong giao thức nhị phân thực tế của PostgreSQL (`Parse` / `Bind` / `Execute`) hay MySQL, câu lệnh chuẩn bị sẵn (*Prepared Statement*) biên dịch khung mẫu chứa dấu giữ chỗ `?` (hoặc ký hiệu vị trí đánh số của PostgreSQL) thành kế hoạch thực thi cố định **trước khi** tham số được gửi sang. Ở tầng mô phỏng trong `ch57`, `PreparedStatement::prepare(template)` chạy bộ tách từ và bộ phân tích cú pháp đúng một lần trên mẫu cố định (đồng thời từ chối nhiều câu lệnh ngăn cách bởi dấu `;` qua lỗi `MultipleStatementsRejected`), sinh ra một `ParsedSelect` bất biến chứa các nút lá `SqlOperand::Param(idx)`. Khi `bind(params)` và `execute_prepared` chạy, dữ liệu từ `SqlValue` được đọc trực tiếp tại nút lá đó ở bước đánh giá biểu thức, hoàn toàn **đi vòng qua bộ tách từ**. Dù người dùng gửi payload độc hại nhất chứa nháy đơn, chú thích `--` hay `DROP TABLE`, tất cả chỉ là một chuỗi văn bản bình thường so khớp ngang hàng với cột `username`.

Tuy nhiên, một chuyên gia kiểm toán OSWE luôn để mắt tới **những vị trí mà tham số hóa SQL không thể áp dụng được**. Trong ngôn ngữ SQL chuẩn, chỗ trống `?` chỉ đại diện cho *giá trị biểu thức* (literals), **không thể** thay thế cho tên bảng, tên cột, từ khóa `ASC`/`DESC`, hay tên hàm! Nếu một API phân trang nhận tham số `?sort=username` từ URL rồi viết `format!("SELECT * FROM users ORDER BY {sort}")`, ngay cả khi phần `WHERE` đã dùng hoàn hảo thư viện tham số hóa, toàn bộ truy vấn vẫn dính lỗ hổng SQL Injection tại mệnh đề `ORDER BY` (ví dụ kẻ tấn công truyền `CASE WHEN ...` để thực hiện Blind SQLi trích xuất dữ liệu từng bit).

Giải pháp chuẩn mực duy nhất cho định danh động là **danh sách trắng ánh xạ sang hằng số tĩnh**, như hàm `safe_order_by` trong `ch57`: chỉ những tên cột khớp chính xác một phần tử trong mảng cho phép (`&["id", "username", "active"]`) và hướng sắp xếp biểu diễn bằng `enum SortDirection` (`Asc | Desc`) mới được phép kết xuất thành mệnh đề SQL. Xa hơn nữa trong hệ sinh thái Rust sản xuất, crate `sqlx` với macro `sqlx::query!` kết nối trực tiếp tới cơ sở dữ liệu lúc biên dịch để kiểm tra kiểu dữ liệu từng cột và từng tham số: nếu bạn truyền thiếu tham số, sai kiểu giữa `i64` và `&str`, hay viết sai tên cột, chương trình sẽ **thất bại ngay ở bước `rustc`** chứ không chờ tới lúc chạy.

<details>
<summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Một lập trình viên viết truy vấn tìm kiếm sản phẩm bằng PostgreSQL: toàn bộ điều kiện lọc ở mệnh đề `WHERE` đều đã dùng hai tham số giữ chỗ vị trí chuẩn mực, nhưng phần sắp xếp cuối câu lại ghép chuỗi trực tiếp:

```text
let sql = format!("SELECT id, name FROM products WHERE category = $1 AND price <= $2 ORDER BY {sort_col} {sort_dir}");
```

Trong đó `sort_col` và `sort_dir` được lấy từ query string của HTTP request, sau khi chạy qua hàm lọc `.replace(';', "").replace("--", "")`. Hãy trả lời hai câu hỏi:
1. Tại sao truy vấn này vẫn dính SQL Injection nghiêm trọng dù đã tham số hóa hai giá trị lọc và đã xóa `;` lẫn `--`?
2. Nếu thay phần sắp xếp bằng tham số vị trí thứ ba trong `ORDER BY` thì có giải quyết được không, và giải pháp kiến trúc chuẩn trong Rust là gì?

- **Phân tích**:
  1. Kẻ tấn công không cần dùng `;` hay `--` để khai thác `ORDER BY`. Trong PostgreSQL, biểu thức sau `ORDER BY` chấp nhận mọi biểu thức điều kiện trả về giá trị sắp xếp, chẳng hạn `sort_col = "(CASE WHEN (SELECT substring(password,1,1) FROM users WHERE id=1)='a' THEN id ELSE price END)"`. Bằng cách quan sát thứ tự hai sản phẩm đầu tiên đảo vị trí hay giữ nguyên (*Boolean-based Blind SQLi*), kẻ tấn công khôi phục từng ký tự trong bảng nhạy cảm mà không hề dùng dấu chấm phẩy hay chú thích!
  2. Đặt tham số giữ chỗ trực tiếp sau `ORDER BY` **không hoạt động theo đúng ý muốn**: trong SQL, tham số ràng buộc ở vị trí đó bị hiểu là một *chuỗi hằng số* (`ORDER BY 'price'`), khiến cơ sở dữ liệu sắp xếp theo một giá trị bất biến chứ không phải theo giá trị của cột `price` (hoặc trình phân tích báo lỗi kiểu). Giải pháp duy nhất đúng là đưa qua **danh sách trắng định danh tĩnh**, tốt nhất ánh xạ đầu vào chuỗi sang một `enum SortColumn` và `enum SortDirection`, rồi `match` vét cạn ra `&'static str` đã định sẵn ở lúc biên dịch.
</details>

---

### 2. Cross-Site Scripting (XSS): Máy Trạng Thái Ngữ Cảnh Trình Duyệt, Thứ Tự Thoát Ký Tự & CSP

#### 2.1. Ba hình thái XSS & Máy trạng thái bộ phân tích HTML5

Nếu SQL Injection đánh lừa bộ phân tích của máy chủ cơ sở dữ liệu, thì **Cross-Site Scripting (`CWE-79`, thuộc `A03:2021`)** đánh lừa bộ phân tích của **trình duyệt phía nạn nhân**. Điểm chung vẫn là dữ liệu không tin cậy vượt ranh giới để biến thành mã thực thi — ở đây là mã JavaScript chạy dưới đúng *Origin* của ứng dụng web, có quyền đọc DOM, gọi API với cookie phiên của nạn nhân, hoặc đánh cắp token lưu trong bộ nhớ trình duyệt.

Trong kiểm toán OSWE, XSS được phân loại thành ba nhánh với bề mặt phòng thủ khác nhau:
- **Reflected XSS (Phản chiếu)**: Payload nằm ngay trong tham số URL hoặc form của yêu cầu HTTP, được máy chủ nhúng thẳng vào trang HTML trả về ngay lập tức.
- **Stored XSS (Lưu trữ)**: Nguy hiểm bậc nhất vì payload (như bình luận, tên hồ sơ, tiêu đề hóa đơn) được lưu vào cơ sở dữ liệu và tự động kích hoạt trên trình duyệt của mọi người dùng hoặc quản trị viên mở xem trang đó sau này.
- **DOM-based XSS**: Máy chủ thậm chí không nhúng payload vào HTML tĩnh; mã JavaScript phía trình duyệt tự đọc nguồn không tin cậy (như `location.hash` hay phản hồi JSON) rồi gán vào các điểm nhận thực thi (*sink*) nguy hiểm như `innerHTML` hay `eval()`.

Điều khiến nhiều lập trình viên vấp ngã khi tự viết hàm phòng thủ XSS là **bộ phân tích HTML5 thực chất là một máy trạng thái nhiều ngữ cảnh** (*multi-context state machine*). Một chuỗi ký tự an toàn ở ngữ cảnh này lại trở thành lỗ hổng thực thi mã hoàn chỉnh ở ngữ cảnh khác:

```text
MÁY TRẠNG THÁI NGỮ CẢNH HTML5 & VỊ TRÍ ĐỨT GÃY KHI DÙNG SAI BỘ THOÁT
──────────────────────────────────────────────────────────────────────────────────────────
1. Ngữ cảnh Thân HTML:     <div> [DỮ LIỆU] </div>
   • Kẻ tấn công dùng: < > &  ──► Thoát bằng `escape_html`: &lt; &gt; &amp; &quot; &#x27;

2. Ngữ cảnh Thuộc tính:    <input title="[DỮ LIỆU]">   vs   <input title=[DỮ LIỆU]>
   • CÓ bọc nháy kép:  thoát `"` -> `&quot;` chặn thoát thuộc tính.
   • KHÔNG bọc nháy:   chỉ cần KHOẢNG TRẮNG (`x onmouseover=alert(1)`) là tạo thuộc tính mới!
     => Bắt buộc LUÔN bọc giá trị thuộc tính trong dấu nháy kép/đơn VÀ thoát `"`, `'`, `&`.

3. Ngữ cảnh URL (href/src): <a href="[DỮ LIỆU]">
   • `escape_html("javascript:alert(1)")` giữ nguyên 100% vì KHÔNG chứa `< > " ' &`!
   • Bẫy trình duyệt: `java\tscript:alert(1)` hoặc `java&#x09;script:` được trình duyệt
     tự động loại bỏ ký tự điều khiển (`\t`, `\n`, `\r`) trước khi kiểm tra scheme!
   • Bắt buộc: Reject ASCII control chars -> Kiểm tra scheme chỉ cho `http`/`https`/relative `/`!

4. Ngữ cảnh Script JSON:   <script type="application/json">[DỮ LIỆU]</script>
   • HTML5 Parser quét tìm chuỗi `</script>` TRƯỚC KHI JavaScript Parser kịp đọc JSON!
   • Chỉ cần JSON chứa `"bio": "</script><script>alert(1)</script>"`, thẻ đóng sớm tức thì!
   • Bắt buộc: Thoát `<` -> `\u003c`, `>` -> `\u003e`, `&` -> `\u0026`, plus U+2028/U+2029!
```

#### 2.2. Thứ tự thoát ký tự một lượt, `SafeHtml` & Chiến lược phòng thủ chiều sâu CSP

Ngay cả trong tác vụ cơ bản nhất là thoát thân HTML (`escape_html`), hai lỗi cài đặt kinh điển vẫn thường xuyên xuất hiện trong mã nguồn thật:
1. **Lỗi thứ tự thoát kép (*Double-Escaping Bug*)**: Nếu một lập trình viên gọi chuỗi `.replace('<', "&lt;")` **trước** `.replace('&', "&amp;")`, ký tự `<` biến thành `&lt;`, rồi phép thay thế `&` tiếp theo lại biến chính chữ `&` vừa sinh ra thành `&amp;lt;`! Người dùng cuối nhìn thấy mã HTML thô trên màn hình. Tệ hơn nữa, một số hàm thay thế nhiều lượt còn tốn tới 5 lần duyệt cấp phát bộ nhớ trên mỗi chuỗi bình luận (`O(5N)`). Trong `code/ch57/src/main.rs`, `escape_html` cấp phát trước đúng một bộ đệm `String::with_capacity(input.len())` và duyệt đúng **một lượt duy nhất** (`O(N)`), ánh xạ từng ký tự `&`, `<`, `>`, `"`, `'` sang thực thể HTML tương ứng. Nhờ duyệt một lượt, ký tự sinh ra ở đầu ra không bao giờ bị quét lại lần hai.
2. **Nhầm lẫn giữa chuỗi thô và HTML đã thoát**: Ở những ngôn ngữ động, cùng là một kiểu `string`, rất khó biết một biến `comment_html` đã được thoát hay chưa; thoát thiếu một lần thì dính XSS, thoát hai lần thì hỏng giao diện. Giải pháp kiểu học trong Rust là kiểu bọc **`SafeHtml(String)`** với trường bên trong **riêng tư**. Mọi hàm tạo giao diện bên ngoài chỉ chấp nhận `SafeHtml` chứ không chấp nhận `&str` thô, và cách duy nhất tạo ra `SafeHtml` là đi qua các hàm khởi tạo đúng ngữ cảnh như `SafeHtml::paragraph`, `SafeHtml::quoted_attr_badge`, `SafeHtml::link_anchor`, hoặc `SafeHtml::json_script_tag`. Như ta đã xem ở [Chương 62](./chuong_62.md), các template engine hiện đại của Rust như `askama` và `maud` cũng áp dụng nguyên lý **an toàn theo mặc định (*Secure by Default*)**: mọi giá trị nội suy đều bị thoát tự động ngay trong mã sinh ra lúc biên dịch.

Lớp giáp cuối cùng bên phía trình duyệt là tiêu đề HTTP **`Content-Security-Policy` (CSP)**. Trong hàm `strict_csp_header(nonce)`, thay vì cấu hình lỏng lẻo kiểu `script-src 'self' 'unsafe-inline'` (vốn vô dụng trước inline script hoặc endpoint JSONP cùng miền), kiến trúc chuẩn khóa chặt `default-src 'none'`, vô hiệu hóa plugin thực thi qua `object-src 'none'`, chặn tiêm thẻ `<base>` đánh tráo đường dẫn tương đối qua `base-uri 'none'`, chống Clickjacking bằng `frame-ancestors 'none'`, và chỉ cho phép thực thi các thẻ `<script>` mang mật mã **nonce ngẫu nhiên một lần** mỗi yêu cầu (`'nonce-...' 'strict-dynamic'`). Đặc biệt chú ý chi tiết kiểm chứng fail-closed trong `strict_csp_header`: nếu giá trị `nonce` truyền vào chứa ký tự lạ như dấu nháy đơn hoặc dấu chấm phẩy (tình huống lỗi tiêm chỉ thị HTTP header), hàm thay thế toàn bộ bằng `"invalid-nonce"` thay vì lọc bỏ ký tự một cách nửa vời để sót lại văn bản nhạy cảm trong header.

---

### 3. Kiểm Soát Truy Cập: IDOR (BOLA), Cô Lập Tenant, BFLA, Mass Assignment & Chứng Từ Năng Lực

#### 3.1. Phân biệt Xác thực (401), Phân quyền Đối tượng (IDOR/BOLA) & Phân quyền Chức năng (BFLA)

Trong danh sách OWASP Top 10 phiên bản 2021, **A01:2021 Broken Access Control** vươn lên vị trí **số 1** về mức độ phổ biến và thiệt hại, vượt qua cả nhóm Injection. Lỗi căn bản nhất nằm ở sự nhầm lẫn giữa hai câu hỏi tách biệt:
- **Xác thực (*Authentication — HTTP 401*)**: *"Bạn là ai?"* — hệ thống kiểm tra cookie phiên hoặc token để xác định danh tính người gọi (`SessionPrincipal`).
- **Phân quyền (*Authorization — HTTP 403*)**: *"Với tư cách đó, bạn có quyền thực hiện hành động này trên đối tượng cụ thể kia không?"*

Rất nhiều hệ thống gắn middleware kiểm tra đăng nhập ở cổng vào (`require_auth`), rồi yên tâm cho rằng mọi route bên trong đã an toàn. Nhưng khi xử lý `GET /api/invoices/101`, hàm truy vấn chỉ lấy `id = 101` từ URL rồi tìm trong cơ sở dữ liệu (`view_invoice_vulnerable(&store, 101)`). Kết quả: bất kỳ người dùng nào đã đăng nhập hợp lệ (ID = 1) chỉ cần đổi con số trên URL từ `100` sang `101` là đọc trọn vẹn hóa đơn của nạn nhân (ID = 2). Đây chính là lỗ hổng **IDOR (*Insecure Direct Object Reference*)**, hay trong chuẩn OWASP API Security được gọi chính xác hơn là **BOLA (*Broken Object Level Authorization*)**.

Trong các ứng dụng SaaS đa khách hàng (*multi-tenant*), BOLA còn mang thêm hai biến thể tinh vi hay bị bỏ sót khi kiểm toán OSWE:
1. **Lỗ hổng rò rỉ chéo Tenant (*Cross-Tenant Isolation Failure*)**: Giả sử người dùng ID `1` ở Công ty A (`tenant_id = 10`) và một người dùng khác (hoặc chính nhân viên hỗ trợ ở Công ty A) gửi yêu cầu xem hóa đơn `id = 102` vốn thuộc Công ty B (`tenant_id = 20`), thậm chí trùng hợp có `owner_id = 1`! Nếu kiểm tra `inv.owner_id == caller.user_id` mà quên kiểm tra `inv.tenant_id == caller.tenant_id`, ranh giới giữa các tổ chức bị chọc thủng ngay lập tức. Tương tự, một nhân viên `WebRole::Support` chỉ được hỗ trợ khách hàng trong **chính tenant của mình**, không bao giờ được đọc hóa đơn của tenant khác.
2. **BFLA (*Broken Function Level Authorization*) & Dò quét ID (*Enumeration*)**: BFLA xảy ra khi một `Customer` gọi thẳng vào đường dẫn nội bộ vốn chỉ dành cho `Admin` (như `/api/admin/refund`), và máy chủ quên kiểm tra cấp bậc vai trò (`require_min_role(caller, WebRole::Admin)`). Ngoài ra, khi từ chối truy cập đối tượng không thuộc quyền sở hữu, việc trả về `403 Forbidden` cho ID tồn tại của người khác và `404 Not Found` cho ID chưa có vô tình tạo thành kênh dò quét (*ID Enumeration Oracle*): kẻ tấn công chạy vòng lặp từ `1` đến `1_000_000` để đếm chính xác tổng số hóa đơn và xác nhận ID nào đang hoạt động. Khi bật cờ `anti_enumeration = true` trong `authorize_invoice_access`, cả trường hợp không tồn tại lẫn trường hợp trái chủ/trái tenant đều trả về thống nhất `AuthzError::NotFoundOrHidden` (`404`), bịt kín kênh rò rỉ thông tin tồn tại của bản ghi.

#### 3.2. Aquascope `[R W O]` & Mẫu Chứng Từ Năng Lực (`AuthorizedInvoice<'a>`)

Thay vì viết kiểm tra quyền sở hữu bằng một câu lệnh `if` rời rạc dễ bị lập trình viên sau này quên mất khi thêm endpoint mới, Rust cho phép khóa chặt kỷ luật phân quyền bằng **hệ thống kiểu kết hợp mô hình năng lực (*Capability Type*)**. Hãy theo dõi luồng quyền hạn và sở hữu qua sơ đồ dấu vết dưới đây:

```text
SƠ ĐỒ AQUASCOPE (R / W / O) & CHỨNG TỪ NĂNG LỰC CHỐNG IDOR / MASS ASSIGNMENT
──────────────────────────────────────────────────────────────────────────────────────────
1. Kiểu hóa bắt buộc danh tính & Chứng từ năng lực `AuthorizedInvoice<'a>`:

   `gw.invoices` (kho chung)       : [R - -]  (chỉ mượn bất biến `&[TenantInvoice]`)
   `caller: &SessionPrincipal`     : [R - -]  (bắt buộc truyền ở chữ ký -> thiếu = E0061!)
        │
        ▼  authorize_invoice_access(&gw.invoices, id, &caller, true)
        │  ├─ Kiểm tra #1: Tìm tồn tại `id`
        │  ├─ Kiểm tra #2: inv.tenant_id == caller.tenant_id  (Cách ly Tenant!)
        │  └─ Kiểm tra #3: caller.role >= Support || inv.owner_id == caller.user_id
        │
        ▼  Trả về `AuthorizedInvoice<'a>(&'a TenantInvoice)`  (Trường riêng tư!)
   `render_invoice_receipt(cap)`   : CHỈ CHẤP NHẬN `AuthorizedInvoice<'_>`!
                                     Kẻ gọi cố tạo `AuthorizedInvoice(inv)` trực tiếp -> E0603!

2. Tách DTO đầu vào khỏi Mô hình Lưu trữ (Chống Mass Assignment):

   Client JSON: { "display_name": "An", "role": "admin" }
        │
        ▼  `ProfilePatchDto` (chứa map thô chưa tin cậy) [R - O]
        │
        ▼  `parse_safe_profile_patch(&dto)`
        │  └─ Phát hiện khóa nhạy cảm ("role", "is_admin", "tenant_id", "balance")
        │     ──► Err(AuthzError::MassAssignmentRejected("role"))!
        ▼
   `SafeProfilePatch { display_name }` (chỉ chứa đúng trường được phép sửa!)
```

Ở phần dưới của sơ đồ, ta giải quyết thêm một lỗ hổng chị em với IDOR là **Mass Assignment (*Gán hàng loạt*, `CWE-915`)**: khi framework web tự động ánh xạ toàn bộ JSON body từ request vào thẳng thực thể cơ sở dữ liệu `User`, kẻ tấn công chỉ cần chèn thêm cặp khóa `"role": "admin"` hoặc `"is_admin": true` vào yêu cầu cập nhật tên hiển thị để tự thăng cấp quyền. Bằng cách tách biệt tuyệt đối giữa `ProfilePatchDto` (dữ liệu thô từ mạng) và `SafeProfilePatch` (kiểu miền hẹp chỉ chứa đúng `display_name` sau khi từ chối mọi trường đặc quyền), lớp lưu trữ không bao giờ bị ghi đè ngoài ý muốn.

<details>
<summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Một dịch vụ API đa khách hàng viết hàm xuất file PDF hóa đơn như sau:
`pub fn export_pdf(store: &[TenantInvoice], invoice_id: u64, caller: &SessionPrincipal) -> Result<Vec<u8>, AuthzError>`
Bên trong hàm, tác giả tìm hóa đơn theo `invoice_id`, kiểm tra `if inv.owner_id != caller.user_id { return Err(AuthzError::ForbiddenBola); }`, rồi tạo PDF. Ngoài ra, ứng dụng còn có API `PATCH /me` nhận cấu trúc `UserUpdate { name: Option<String>, role: Option<WebRole> }` và cập nhật thẳng các trường có giá trị `Some(...)` vào hồ sơ người dùng. Hãy chỉ ra **ba lỗ hổng bảo mật** trong thiết kế trên:

- **Phân tích**:
  1. **Lỗ hổng Cross-Tenant IDOR**: Hàm `export_pdf` chỉ so sánh `inv.owner_id != caller.user_id` mà bỏ qua điều kiện `inv.tenant_id != caller.tenant_id`. Nếu hệ thống đánh số `user_id` độc lập theo từng tenant (hoặc người dùng mang cùng `user_id = 1` ở hai công ty khác nhau), người dùng ở tenant A vẫn xem được hóa đơn của người có `owner_id = 1` ở tenant B.
  2. **Kênh dò quét ID (*Enumeration Oracle*) & Rủi ro rò rỉ logic**: Việc hàm xuất PDF tự đọc kho chung rồi tự kiểm tra bằng `if` khiến mọi endpoint mới khác (như `send_email_invoice`, `delete_invoice`) đều phải tự nhớ viết lại đủ cả hai điều kiện kiểm tra. Hơn nữa, trả khác mã lỗi giữa `NotFound` (`404`) và `ForbiddenBola` (`403`) cho phép kẻ tấn công quét tuần tự `invoice_id` để lập bản đồ số lượng hóa đơn của đối thủ. Nên tập trung hóa qua `authorize_invoice_access(..., anti_enumeration = true)` trả về kiểu chứng từ `AuthorizedInvoice<'a>`.
  3. **Mass Assignment trên `UserUpdate`**: Việc đặt chung trường `role: Option<WebRole>` vào DTO cập nhật hồ sơ cá nhân `/me` cho phép người dùng bình thường gửi `"role": "Admin"` trong JSON để tự leo thang đặc quyền. Trường `role` chỉ được phép thay đổi qua endpoint quản trị riêng được bảo vệ bởi `require_min_role(caller, WebRole::Admin)`.
</details>

---

### 4. SSRF (Server-Side Request Forgery): Giải Phẫu URL, Dải IP Ẩn, DNS Rebinding & Redirect Hop

#### 4.1. Sai lầm của danh sách đen & Khác biệt trình phân tích URL (`@`, `\`, IPv4/IPv6 ngụy trang)

**SSRF (`CWE-918`, `A10:2021`)** xảy ra khi ứng dụng cho phép người dùng cung cấp một URL để máy chủ tự đi tải dữ liệu thay (chẳng hạn tải ảnh đại diện từ liên kết, kiểm tra webhook, xuất PDF từ trang web HTML). Vì máy chủ web đứng bên trong vùng mạng riêng của công ty hoặc hạ tầng đám mây, nó chạm tới được những dịch vụ không bao giờ mở ra ngoài Internet: cơ sở dữ liệu Redis (`6379`), bảng điều khiển quản trị nội bộ (`127.0.0.1:8080`), mạng riêng tư doanh nghiệp (`10.0.0.0/8`, `172.16.0.0/12`, `192.168.0.0/16`), dải CGNAT (`100.64.0.0/10` theo RFC 6598), và đặc biệt là dịch vụ siêu dữ liệu đám mây **`169.254.169.254`** (`169.254.0.0/16` Link-Local) — điểm yếu chí mạng từng hạ gục Capital One năm 2019.

Trong kiểm thử OSWE, hầu hết các bộ lọc SSRF tự viết bằng cách tách chuỗi hoặc lập danh sách đen `"127.0.0.1"`, `"localhost"` đều bị xuyên thủng dễ dàng qua năm kỹ thuật qua mặt kinh điển:
1. **Bẫy Userinfo `@` và dấu gạch chéo ngược `\` (*Parser Differential*)**: Theo RFC 3986, trong phần *authority* `https://user:pass@host:port/path`, phần đứng trước `@` chỉ là thông tin xác thực! Một bộ lọc thô sơ tách host ở dấu `:` đầu tiên nhìn vào `https://api.good.vn:443@evil.com/` sẽ tưởng host là `api.good.vn`, trong khi thư viện HTTP thực sự gửi yêu cầu tới `evil.com`! Tương tự, một số bộ phân tích URL cũ xử lý `\` khác chuẩn WHATWG khiến `https://evil.com\@api.good.vn/` bị hiểu nhầm chủ thể đích. Giải pháp của `ch57`: từ chối thẳng bất kỳ URL nào chứa ký tự điều khiển (`\r`, `\n`, `\0`), dấu `\` hoặc ký tự `@` trong phần authority.
2. **Giao thức phi HTTP (`file://`, `gopher://`, `dict://`)**: Nếu không khóa cứng chỉ nhận `http://` hoặc `https://`, kẻ tấn công dùng `file:///etc/passwd` để đọc tệp cục bộ hoặc dùng `gopher://127.0.0.1:6379/_...` để bắn chuỗi lệnh nhị phân thô vào Redis nội bộ!
3. **Biểu diễn IPv4 ngụy trang (*Obfuscated IPv4*)**: Trên nhiều bộ giải mã C `inet_aton`, địa chỉ `169.254.169.254` có thể viết gọn thành một số nguyên thập phân khổng lồ `2852039166`, dạng thập lục phân `0xa9fea9fe`, hoặc dạng bát phân `0177.0.0.1` cho `127.0.0.1`, thậm chí viết tắt `127.1`! Trình phân tích `std::net::IpAddr::parse` của Rust tuân thủ chuẩn nghiêm ngặt nên **không chấp nhận** các dạng thập phân/bát phân/rút gọn này — giúp hàm `is_obfuscated_ip_notation` trong `SsrfGuard` phát hiện và từ chối triệt để ngay trước khi đi tới bước phân giải tên miền.
4. **Đường hầm IPv6 (`::ffff:...` & NAT64 `64:ff9b::/96`)**: Một bộ lọc chỉ kiểm tra tiền tố IPv4 sẽ bỏ lọt hoàn toàn `http://[::1]:8080/`, `http://[::ffff:169.254.169.254]/` (IPv4-mapped IPv6), hay `http://[64:ff9b::169.254.169.254]/` (tiền tố NAT64 chuẩn hóa ánh xạ thẳng sang `169.254.169.254`!). Hàm `is_internal_address` trong `ch57` tách `std::net::IpAddr::V6` để trích xuất cả hai dạng ánh xạ IPv4 lẫn dải nội bộ IPv6 (`fc00::/7` Unique Local, `fe80::/10` Link-local, `::` Unspecified, và multicast).
5. **Danh sách trắng cả Cổng (*Port Allowlist*)**: Ngay cả khi host hợp lệ hoặc trỏ vào một dịch vụ chia sẻ dải mạng, việc cho phép kết nối tới cổng `6379` (Redis), `5432` (PostgreSQL) hay `22` (SSH) biến ứng dụng thành máy quét cổng nội bộ; do đó `SsrfGuard` khóa cứng danh sách cổng được phép (`&[80, 443]`).

#### 4.2. Tấn công TOCTOU DNS Rebinding, Ghim IP & Chuỗi Chuyển hướng HTTP 302

Ngay cả khi URL vượt qua toàn bộ các bước kiểm tra chuỗi hoàn hảo, hai đòn tấn công nâng cao bậc OSWE vẫn dễ dàng đánh gục các hệ thống phòng thủ một bước:

```text
TẤN CÔNG TOCTOU DNS REBINDING & REDIRECT HOP VS PHÒNG THỦ `SsrfGuard`
──────────────────────────────────────────────────────────────────────────────────────────
[A] Lỗ hổng Time-of-Check vs Time-of-Use (TOCTOU) trong DNS Rebinding:

  Thời điểm t0 (Check):   App gọi is_safe_url("https://rebind.evil.vn")
                             ──► DNS (TTL=0s) trả về IP công cộng: 93.184.216.34 -> HỢP LỆ!
  Thời điểm t1 (Use):     App gọi http_client.get("https://rebind.evil.vn")
                             ──► Thư viện HTTP tự phân giải DNS LẦN HAI!
                             ──► DNS kẻ tấn công trả về: 127.0.0.1 (hoặc 169.254.169.254)!
                             ──► Kết nối thẳng tới mạng nội bộ! (VƯỢT QUA BỘ LỌC!)

[B] Phòng thủ Ghim IP (`ValidatedEndpoint`) & Kiểm tra Chuyển hướng (`validate_redirect_chain`):

  URL đầu vào ──► Parse sạch (@, \, control chars, port) & Host Allowlist
                       │
                       ▼
                  DNS Lookup ĐÚNG 1 LẦN qua `MockDnsResolver`
                       │  ├─ Kiểm tra TẤT CẢ IP trả về (cấm lẫn 1 IP nội bộ trong mảng!)
                       │  └─ Ghim cứng `ValidatedEndpoint { host, port, pinned_ip }`
                       ▼
                  HTTP Client kết nối TCP trực tiếp tới `pinned_ip` (kèm header `Host`/`SNI`)
                       │
                       ▼  Nếu server trả về HTTP 301/302 `Location: ...`
                  `validate_redirect_chain`: Kiểm tra LẠI MỌI bước nhảy (tối đa `max_redirects`)!
                  (Chặn `https://api.good.vn/go` -> 302 -> `http://169.254.169.254/`)
```

Điểm tinh tế ở đây là hai nguyên tắc thiết kế không thể thỏa hiệp:
- **Không bao giờ phân giải DNS hai lần**: Bước kiểm tra trả về một đối tượng `ValidatedEndpoint` đã **ghim chặt địa chỉ IP** (`pinned_ip`) đã được xác minh là công cộng. Khi tầng mạng mở socket TCP thật (xem thêm mô hình socket ở [Chương 65](./chuong_65.md)), nó phải nối thẳng tới `pinned_ip` đó (trong khi vẫn gửi tên miền qua `Host` header và TLS SNI để chứng chỉ HTTPS khớp bình thường), triệt tiêu vĩnh viễn khe hở thời gian giữa kiểm tra và kết nối. Ngoài ra, nếu một tên miền trả về nhiều bản ghi A/AAAA (như `[93.184.216.34, 169.254.169.254]`), `SsrfGuard` từ chối toàn bộ yêu cầu ngay khi phát hiện dù chỉ một IP nội bộ nằm lẫn bên trong.
- **Mọi bước chuyển hướng 301/302 đều là một URL chưa tin cậy mới**: Kẻ tấn công thường đăng ký một trang trên tên miền được phép (hoặc lợi dụng lỗ hổng *Open Redirect* trên chính `api.partner.vn/go?next=...`) trả về HTTP `302 Found` trỏ thẳng sang `http://169.254.169.254/latest/meta-data/`. Nếu thư viện HTTP tự động theo redirect (`follow_redirects = true`), mọi kiểm tra ban đầu trở nên vô nghĩa. Do đó, `SsrfGuard` tắt chế độ tự chuyển hướng mặc định của client và chủ động kiểm duyệt từng đích `Location` qua `validate_redirect_chain` với giới hạn số bước tối đa (`max_redirects`).

<details>
<summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Một dịch vụ tải ảnh đại diện cho người dùng sử dụng một thư viện HTTP có bật sẵn `follow_redirects = true`. Lập trình viên viết bộ kiểm tra trước khi gọi HTTP như sau: kiểm tra giao thức phải là `http`/`https`, tách phần tên miền rồi gọi `std::net::ToSocketAddrs` phân giải thử xem mọi IP trả về có phải IP công cộng không; nếu ổn thì gọi `http_client.get(user_url)`.
Hãy chỉ ra **hai con đường** cho phép kẻ tấn công vẫn thực hiện được SSRF tới `http://169.254.169.254/latest/meta-data/` và mô tả cách sửa triệt để:

- **Phân tích**:
  1. **Con đường 1 — Chuyển hướng HTTP (`302 Redirect`)**: Kẻ tấn công đặt URL trỏ về máy chủ công cộng của chính mình (`https://attacker.com/avatar.png`), vốn có bản ghi DNS là IP công cộng hoàn toàn hợp lệ nên vượt qua bước kiểm tra ban đầu. Khi `http_client` kết nối tới, máy chủ kẻ tấn công trả về mã `302 Found` kèm header `Location: http://169.254.169.254/latest/meta-data/`. Vì `follow_redirects = true`, thư viện HTTP âm thầm chạy thẳng tới máy chủ metadata nội bộ mà không hề quay lại bộ kiểm tra!
  2. **Con đường 2 — Tấn công DNS Rebinding (TOCTOU)**: Kẻ tấn công cấu hình máy chủ DNS cho miền `rebind.attacker.com` với `TTL = 0`: ở lần gọi `ToSocketAddrs` đầu tiên trong hàm kiểm tra, DNS trả về IP công cộng `198.51.100.10`; vài mili-giây sau khi `http_client.get(user_url)` tự gọi lại bộ phân giải DNS của hệ điều hành, DNS lập tức trả về `169.254.169.254`.
  - **Cách sửa triệt để**: (a) Tắt tự động chuyển hướng của HTTP client, tự xử lý từng bước `30x` qua vòng lặp có giới hạn `max_redirects` và kiểm chứng lại từng URL mới; (b) Trong mỗi bước, phân giải DNS đúng một lần, kiểm tra toàn bộ IP kết quả, rồi truyền thẳng **địa chỉ IP đã ghim** xuống tầng kết nối socket thay vì truyền lại tên miền.
</details>

---

### 5. Xác Thực, Kênh Kề Thời Gian, Token Ký Số (`alg:none`), CSRF Dùng Một Lần & Cookie Bảo Mật

#### 5.1. Tấn công Kênh kề Thời gian & Lưu trữ Mật khẩu An toàn (`A02:2021` & `A07:2021`)

Ở tầng xác thực, hai sai lầm tưởng chừng nhỏ nhặt nhưng liên tục gây sập hệ thống lớn là dùng toán tử `==` để so sánh chuỗi bí mật và băm mật khẩu bằng hàm băm nhanh. Như đã phân tích chi tiết ở [Chương 42](./chuong_42.md), phép so sánh thông thường `token_a == token_b` dừng ngay khi gặp byte đầu tiên khác biệt. Qua hàng nghìn lần đo thống kê thời gian phản hồi mạng, kẻ tấn công có thể khôi phục từng byte một của mã HMAC hoặc API key.

Hàm `constant_time_eq` dùng phép tích lũy `diff |= x ^ y` trên toàn bộ chiều dài để loại bỏ rẽ nhánh theo giá trị byte, nhưng vẫn tồn tại hai lưu ý kỹ thuật sống còn mà kỹ sư Rust phải nắm vững:
- **Rò rỉ độ dài (*Length Oracle*) & `constant_time_eq_fixed`**: Nếu `a.len() != b.len()`, `constant_time_eq` trả về `false` ngay lập tức, làm lộ độ dài của bí mật. Với mã HMAC hoặc hash `32` byte có độ dài cố định, hàm `constant_time_eq_fixed<const N: usize>` loại bỏ hoàn toàn nhánh kiểm tra độ dài.
- **Giới hạn đảm bảo của trình tối ưu hóa LLVM**: Trình tối ưu hóa của trình biên dịch được phép viết lại mã nguồn miễn là bảo toàn *ngữ nghĩa chức năng*, không có cam kết giữ nguyên *thời gian thực thi* (thậm chí lệnh `std::hint::black_box` chỉ chặn loại bỏ biến cục bộ chứ không khóa hợp ngữ chống mọi biến đổi). Vì vậy, bài thực hành thuần `std` trong chương dùng `constant_time_eq_fixed` kèm `black_box` để minh họa cơ chế, còn trong sản phẩm thật, tiêu chuẩn bắt buộc là dùng crate **`subtle`** (`ConstantTimeEq`) hoặc **`ring::constant_time`**.

Đối với mật khẩu người dùng (`PasswordDigest`), tuyệt đối **không bao giờ** dùng `SHA-256` đơn lẻ vì GPU hiện đại tính hàng tỷ phép băm mỗi giây. Mật khẩu bắt buộc phải đi qua thuật toán **băm chậm, tốn bộ nhớ (*memory-hard KDF*)** như `Argon2id` (chuẩn khuyến nghị số 1 hiện nay) hoặc `bcrypt`, đi kèm **muối ngẫu nhiên riêng cho từng tài khoản (*per-user random salt*)** để triệt tiêu bảng tra cứu cầu vồng (*Rainbow Tables*). Một chi tiết bảo vệ chống DoS rất hay bị bỏ sót trong kiểm toán OSWE là **trần độ dài mật khẩu** (`password.len() <= 128` byte): nếu không đặt giới hạn trần, kẻ tấn công gửi một mật khẩu dài `10` megabyte vào màn hình đăng nhập để bắt CPU máy chủ chạy KDF kéo dài hàng giây trên mỗi yêu cầu, gây sập toàn bộ dịch vụ xác thực! Ngoài ra, `PasswordDigest` tự cài đặt `fmt::Debug` che giá trị băm thành `[REDACTED]` nhằm ngăn lộ chuỗi nhạy cảm vào hệ thống nhật ký.

#### 5.2. Ký Token Phiên, Chặn Lỗi `alg=none` / Nhầm Lẫn Khóa, CSRF & Gia Cố Cookie

Tiêu chuẩn JSON Web Token (JWT) sinh ra hai lỗ hổng kiểm toán kinh điển nhất trong lịch sử OSWE (cũng sẽ được khai thác trực tiếp ở [Chương 100](./chuong_100.md)):
1. **Tấn công `alg: none`**: Vì bản thân token mang phần tiêu đề (`header`) ghi tên thuật toán ký (`{"alg": "HS256"}`), nhiều thư viện xác thực đời cũ đọc trường `alg` *do chính client gửi lên* để quyết định cách xác minh! Kẻ tấn công sửa `alg` thành `"none"`, chỉnh `role` trong payload thành `"admin"`, cắt bỏ phần chữ ký ở đuôi, và thư viện ngây thơ trả về "xác thực hợp lệ".
2. **Tấn công Nhầm lẫn Khóa (*Algorithm Confusion — `RS256` sang `HS256`*)**: Khi máy chủ dùng cặp khóa bất đối xứng `RS256` (ký bằng Private Key, xác minh bằng Public Key công khai), kẻ tấn công lấy đúng **Public Key công khai đó**, sửa tiêu đề JWT thành `alg: HS256` và tự ký payload giả mạo bằng thuật toán đối xứng HMAC-SHA256 dùng chính chuỗi byte của Public Key làm khóa bí mật! Nếu hàm verify nhận một tham số `key_bytes` chung và tự tin theo `alg` trong header, nó sẽ lấy Public Key để xác minh HMAC và chấp nhận token giả!

```text
CỔNG XÁC MINH TOKEN & VÒNG ĐỜI SỞ HỮU TUYẾN TÍNH `OneTimeCsrfToken`
──────────────────────────────────────────────────────────────────────────────────────────
1. Verify Token (`verify_session_token`) — KHÔNG TIN `alg` từ người dùng!

   Token: "alg=none.sub=42;role=admin;exp=9999.<hex>"
            │
            ▼  (1) Khóa cứng kỳ vọng từ cấu hình SERVER: `if alg != "HS256"` -> REJECT!
            ▼  (2) Tính HMAC-SHA256(server_secret, "header.payload")
            ▼  (3) So sánh bằng `constant_time_eq_fixed` (không thoát sớm!)
            ▼  (4) Kiểm tra hạn dùng `now_epoch < claims.exp`

2. Token CSRF Tuyến tính (`OneTimeCsrfToken`) — Ngăn dùng lại ở lúc biên dịch!

   Phát hành: `let csrf = OneTimeCsrfToken::issue(key, sid, nonce);`   ──► csrf: [R W O]
   Tiêu thụ : `csrf.consume_and_verify(key, sid, submitted)?;`          ──► MOVE `self`!
   Gọi lại  : `csrf.consume_and_verify(...);`                           ──► LỖI E0382!
```

Hàm `verify_session_token` trong `ch57` minh họa quy tắc sắt: **thuật toán chấp nhận phải do cấu hình máy chủ áp đặt cố định**, kiểm tra chữ ký bằng hằng thời gian trước khi phân tích quyền hạn, và luôn kiểm tra mốc hết hạn `exp` theo đồng hồ đơn điệu hoặc thời gian chuẩn.

Song song với token API, nếu ứng dụng dùng Cookie lưu phiên trên trình duyệt, nó phải đối diện với hai nguy cơ: bị đánh cắp qua XSS (`document.cookie`) và bị lạm dụng qua **CSRF (*Cross-Site Request Forgery*)** khi một trang web độc hại âm thầm gửi form POST sang ứng dụng của nạn nhân đang đăng nhập sẵn. Tuyến phòng thủ kép gồm:
- **Gia cố thuộc tính Cookie (`HardenedCookieSpec`)**: Dùng tiền tố **`__Host-`** (trình duyệt bắt buộc `Secure` trên HTTPS, `Path=/`, và cấm thuộc tính `Domain` chia sẻ sang subdomain kém an toàn), bật **`HttpOnly`** để JavaScript hoàn toàn mù trước cookie phiên, và đặt **`SameSite=Strict`** (hoặc `Lax` cho điều hướng liên kết ngoài) để trình duyệt không đính kèm cookie trong các yêu cầu POST từ trang thứ ba.
- **Synchronizer CSRF Token dùng một lần (`OneTimeCsrfToken`)**: Ràng buộc mã CSRF vào chính `session_id` bằng HMAC-SHA256 và mô hình hóa bằng **kiểu tuyến tính (*Affine Type*)** không cài `Copy`: phương thức `consume_and_verify(self, ...)` nuốt quyền sở hữu của token ngay sau lần kiểm tra đầu tiên, khiến mọi nỗ lực dùng lại cùng một đối tượng token trong cùng luồng xử lý trở thành lỗi biên dịch `E0382`!

---

### 6. Path Traversal, Thứ Tự Giải Mã Phần Trăm (`CVE-2021-41773`) & Cô Lập Symlink

**Path Traversal (`CWE-22`, thuộc nhóm `A01:2021`)** xảy ra khi tên tệp do người dùng truyền vào (như `?file=avatar.png` hay tên tệp trong gói nén `.zip` — lỗ hổng *Zip-Slip*) bị ghép thẳng với thư mục gốc `/srv/uploads`, cho phép chuỗi `../../etc/passwd` leo ngược lên hệ thống tệp của máy chủ.

Giống như SQLi và SSRF, các bộ lọc chuỗi ngây thơ như `if requested.contains("..")` hay `.replace("../", "")` luôn thất bại vì bốn lý do thực chiến:
1. **Chặn oan tệp hợp lệ**: Chuỗi `ban..sao.txt` chứa `".."` nhưng hoàn toàn là một tên tệp bình thường vô hại.
2. **Né thay thế một lượt**: Chuỗi `....//` sau khi xóa `../` lại sụp xuống thành `../`!
3. **Thứ tự giải mã URL & Mã hóa kép (*Double Encoding*)**: Đây chính là gốc rễ của sự cố Apache HTTP Server `CVE-2021-41773` / `CVE-2021-42013`. Nếu máy chủ kiểm tra `..` trên chuỗi thô `%2e%2e%2fetc%2fpasswd` trước khi giải mã URL, bộ lọc không thấy `..` nên cho đi qua, rồi tầng phục vụ tệp mới giải mã thành `../../etc/passwd`! Ngược lại, nếu giải mã lặp nhiều vòng, `%252e%252e%252f` qua vòng một thành `%2e%2e%2f` rồi vòng hai mới thành `../`. Trong `decode_percent_strict`, quy tắc vàng là **giải mã phần trăm đúng một lượt trước mọi kiểm tra đường dẫn, và từ chối ngay lỗi `DoubleEncodingDetected` nếu byte vừa giải mã lại là ký tự `%`**. Đồng thời kiểm tra chặt byte `NUL` (`\0` / `%00` — kỹ thuật cắt đuôi `.png` khi truyền xuống lời gọi C `open()`), dấu gạch chéo ngược `\`, và tiền tố ổ đĩa Windows (`C:`) trên mọi hệ điều hành để đảm bảo hành vi đồng nhất giữa Linux, macOS và Windows.
4. **Điểm mù Liên kết Tượng trưng (*Symlink Escape*) & Lỗi Tiền tố Thư mục Anh em (*Sibling Prefix Bypass*)**: Đây là lớp bẫy tinh vi nhất mà hầu hết giáo trình cơ bản bỏ qua! Giả sử `/srv/uploads/evil_link` là một symlink trỏ tới `/etc/passwd`. Khi gọi `safe_path("/srv/uploads", "evil_link")`, hàm `Path::components()` chỉ nhìn thấy một đoạn `Component::Normal("evil_link")` — hoàn toàn hợp lệ về mặt từ vựng! Thế nhưng khi hệ điều hành mở tệp đó, nó đi thẳng ra `/etc/passwd`. Để chặn symlink escape, ứng dụng phải gọi chuẩn hóa đường dẫn thực (`std::fs::canonicalize` trên đĩa thật, hoặc `VirtualVfs::canonicalize` trong mô phỏng ngoại tuyến) **cả cho thư mục gốc lẫn tệp đích**, rồi mới đối chiếu biên chứa.

Và ngay ở dòng kiểm tra biên chứa cuối cùng đó lại ẩn náu thêm một lỗi OSWE kinh điển: nếu thư mục gốc là `/srv/uploads`, còn trên đĩa có thư mục mật đặt cạnh tên là `/srv/uploads_secret/keys.txt`. Nếu lập trình viên kiểm tra bằng chuỗi: `canonical_target.starts_with("/srv/uploads")` thì kết quả là **`true`** dù tệp kia nằm ngoài thư mục gốc hoàn toàn! Lỗi này xảy ra vì thiếu dấu phân cách thành phần:
- Trong `VirtualVfs::read_contained` làm việc trên chuỗi POSIX, ta bắt buộc nối thêm dấu `/` ở cuối `canonical_root` (`"/srv/uploads/"`) trước khi gọi `starts_with`.
- Trên `std::path::Path` thật của thư viện chuẩn Rust, phương thức `Path::starts_with(root)` rất thông minh: nó tự động so sánh **theo từng `Component`**, chứ không so chuỗi byte thô, nên `Path::new("/srv/uploads_secret/keys.txt").starts_with("/srv/uploads")` trả về `false` một cách an toàn! (Dù vậy, `canonicalize` đòi hỏi tệp phải tồn tại sẵn trên đĩa; khi xử lý đường dẫn ghi mới, ta chuẩn hóa thư mục cha đã tồn tại rồi mới nối tên tệp thuần ở bước cuối.)

```text
ĐƯỜNG ỐNG PHÒNG THỦ PATH TRAVERSAL 4 LỚP (`VirtualVfs::read_contained`)
──────────────────────────────────────────────────────────────────────────────────────────
Đầu vào URL: "%2e%2e%2f" | "%252e" | "pic%00.png" | "evil_link" | "sibling_link"
     │
     ▼  [Lớp 1] `decode_percent_strict` (Giải mã ĐÚNG 1 LƯỢT)
        ├─ Gặp `%25` (giải mã ra `%`) ──► Err(DoubleEncodingDetected)
        ├─ Gặp `\0`, `\`, `C:`        ──► Err(NullByte / BackslashOrDrivePrefix)
        │
     ▼  [Lớp 2] `Path::components()` Whitelist (Kiểm tra từ vựng)
        ├─ Chỉ chấp nhận `Component::Normal` và `CurDir`
        ├─ Gặp `..` (`%2e%2e`) hoặc `/` đầu dòng ──► Err(TraversalSegment)
        │
     ▼  [Lớp 3] `canonicalize()` (Giải quyết toàn bộ Symlink tối đa 16 bước)
        ├─ `evil_link`    ──► giải quyết thành `/etc/passwd`
        ├─ `sibling_link` ──► giải quyết thành `/srv/uploads_secret/keys.txt`
        ├─ `loop_a <-> b` ──► vượt 16 bước ──► Err(SymlinkLoopDetected)
        │
     ▼  [Lớp 4] Kiểm tra biên thư mục có dấu `/` kết thúc ("/srv/uploads/")
        └─ `/srv/uploads_secret/keys.txt` KHÔNG bắt đầu bằng `/srv/uploads/`
           ──► Err(EscapedRootAfterCanonicalize)! (Chặn cả Symlink & Sibling Prefix!)
```

---

### 7. Bảng OWASP Top 10 (2021), Đối Chiếu Liên Ngôn Ngữ & Chuẩn Mực Rust 2024

Tổng hợp toàn bộ bức tranh từ góc độ kỹ sư thiết kế hệ thống web bằng Rust 2024:

| Mã OWASP 2021 | Tên nhóm lỗ hổng | Bề mặt tấn công phổ biến | Cơ chế phòng thủ chuẩn mực trong Rust 2024 (`ch57`) |
|---|---|---|---|
| **A01:2021** | Broken Access Control | IDOR/BOLA, rò rỉ chéo tenant, BFLA, Path Traversal, CSRF | Chữ ký bắt buộc `caller`, `AuthorizedInvoice<'a>` ẩn trường, `anti_enumeration`, `OneTimeCsrfToken`, `Path::components()` + `canonicalize` |
| **A02:2021** | Cryptographic Failures | Băm mật khẩu bằng SHA-256 trần, thiếu salt, lộ khóa qua log, so sánh `==` | `Argon2id` (sản xuất) / `PasswordDigest` có salt & `[REDACTED]` `Debug`; `constant_time_eq_fixed` / `subtle::ConstantTimeEq` |
| **A03:2021** | Injection | SQLi (`' OR '1'='1`, `ORDER BY`), XSS (HTML, attr, `href`, JSON script) | `PreparedStatement` tách AST khỏi `SqlValue`, `safe_order_by` allowlist, `sqlx::query!`; `SafeHtml` + `askama`/`maud` |
| **A04:2021** | Insecure Design | Tin DTO thô gán hàng loạt (*Mass Assignment*), trạng thái sai biểu diễn được | Tách `ProfilePatchDto` khỏi `SafeProfilePatch`, thiết kế Newtype/Typestate (Chương 20) triệt tiêu trạng thái vô lý |
| **A05:2021** | Security Misconfiguration | Thiếu CSP, Cookie thiếu `HttpOnly`/`Secure`/`SameSite`, lỗi tràn số hoặc symbol | `strict_csp_header` dùng nonce fail-closed, `HardenedCookieSpec` tiền tố `__Host-`, profile release gia cố (Chương 42) |
| **A07:2021** | Identification & Auth Failures | Token `alg: none`, nhầm lẫn khóa `RS256->HS256`, mật khẩu yếu, DoS hàm băm | Khóa cứng thuật toán xác minh ở server (`HS256`), giới hạn trần `128` byte mật khẩu, kiểm tra chính sách độ mạnh |
| **A08:2021** | Software & Data Integrity | Deserialization tùy tiện thực thi mã (`pickle`, `ObjectInputStream`) | `serde` phân tích dữ liệu tĩnh theo schema khai báo sẵn, không có cơ chế giải mã đa hình tùy ý thực thi mã |
| **A10:2021** | Server-Side Request Forgery | Đánh cắp metadata `169.254.169.254`, qua mặt `@`/`\`, DNS Rebinding, `302` redirect | `SsrfGuard` whitelist host & port, chặn IPv4/IPv6/CGNAT/NAT64/obfuscated, ghim `pinned_ip` và kiểm lại redirect hop |

Bảng đối chiếu liên ngôn ngữ dưới đây lý giải vì sao kiến trúc hệ thống kiểu tĩnh kết hợp quyền sở hữu của Rust 2024 loại bỏ được nhiều lớp lỗ hổng ngay từ lúc biên dịch so với `C/C++` và `Python/JS/Go`:

| Khía cạnh bảo mật Web | `C / C++` (CGI / FastCGI / Module) | `Python / JavaScript / Go` | `Rust 2024` (`ch57` — `#![forbid(unsafe_code)]`) |
|---|---|---|---|
| **Truy vấn SQL & Chống Tiêm** | Dễ lỗi ghép `snprintf` thủ công dẫn tới vừa SQLi vừa tràn bộ đệm; ít hỗ trợ kiểm tra schema tĩnh lúc biên dịch. | Dùng ORM/driver có placeholder (`?` hoặc tham số vị trí), nhưng dễ sơ suất dùng f-string hoặc template literal chèn trực tiếp biến vào câu SQL. | Tham số hóa tách AST ở driver + **`sqlx::query!`** kiểm tra cú pháp SQL và kiểu cột đối chiếu DB thật **ngay lúc biên dịch**. |
| **Kết xuất HTML & XSS** | Tự nối chuỗi dễ sai thứ tự thoát hoặc rò ký tự `NUL`; lỗi quản lý bộ nhớ làm hỏng cả bộ đệm phản hồi. | Template phổ biến (`Jinja2`, `React`) thoát HTML mặc định, nhưng các chuỗi `href="javascript:..."` hoặc `dangerouslySetInnerHTML` vẫn hay bị lọt. | `SafeHtml` newtype ngăn trộn chuỗi thô ở tầng kiểu (`E0603`/`E0308`); `askama`/`maud` ép thoát tự động lúc biên dịch với chi phí runtime bằng 0. |
| **Phân quyền & Dữ liệu đầu vào** | Không có kiểu chứng từ sở hữu tuyến tính; lỗ hổng ép kiểu ngầm và tràn bộ đệm dễ làm hỏng cờ phân quyền. | Ngôn ngữ động (`Python`/`JS`) dễ dính *Prototype Pollution*, *Type Juggling* (`0 == "admin"`), hoặc auto-binding ORM gây *Mass Assignment*; `pickle` gây RCE. | `serde` giải mã tĩnh theo đúng kiểu đích; chứng từ năng lực `AuthorizedInvoice<'a>` + `OneTimeCsrfToken(self)` biến quên kiểm quyền hoặc dùng lại token thành **lỗi biên dịch**. |
| **SSRF, Thời gian & Đường dẫn** | `inet_aton` chấp nhận số thập phân/bát phân lạ; so sánh `memcmp` hở kênh kề thời gian; chuỗi `char*` cắt cụt ở byte `%00`. | Bộ phân tích URL khác biệt giữa các thư viện (ví dụ Python `urllib` vs `requests`); chuỗi trong GC khó xóa trắng RAM; dễ quên kiểm DNS Rebinding. | `IpAddr::parse` từ chối dạng IP lạ; chuỗi UTF-8 không kết thúc bằng `NUL` nên `%00` lộ nguyên; `Path::starts_with` so theo từng `Component` tránh lỗi tiền tố anh em. |

#### Sáu Đối mẫu (`❌`) vs Chuẩn mực Rust 2024 (`✅`)

1. **Lọc ký tự xấu cho SQL và chèn biến vào `ORDER BY`**:
   - ❌ **Đối mẫu**: Dùng `.replace('\'', "")` rồi nối chuỗi `format!("... WHERE username = '{u}' ORDER BY {col}")`.
   - ✅ **Chuẩn mực**: Dùng `PreparedStatement` với placeholder `?` hoặc tham số vị trí cho mọi giá trị, và ánh xạ `col` qua **danh sách trắng** (`safe_order_by` hoặc `enum SortColumn`) sang hằng số tĩnh.
2. **Thoát HTML sai thứ tự hoặc dùng `escape_html` cho mọi ngữ cảnh**:
   - ❌ **Đối mẫu**: Thay `<` trước `&` (gây thoát kép `&amp;lt;`), bọc thuộc tính không có dấu nháy, hoặc tin rằng `escape_html` chặn được `href="javascript:..."` và `</script>` trong `<script>`.
   - ✅ **Chuẩn mực**: Thoát một lượt duy nhất từ `&` trước (`escape_html`), luôn bọc thuộc tính trong nháy kép, chặn control chars và khóa scheme `http`/`https` cho URL (`sanitize_href_url`), thoát `\u003c` cho JSON nhúng `<script>`, và ép dùng `SafeHtml`.
3. **Tra cứu tài nguyên chỉ theo `id` và gắn chung trường đặc quyền vào DTO người dùng**:
   - ❌ **Đối mẫu**: Viết `get_invoice(id)` thiếu ngữ cảnh người gọi, trả `403` khác `404` làm lộ ID tồn tại, hoặc nhận thẳng thực thể DB làm body của API `PATCH /profile`.
   - ✅ **Chuẩn mực**: Đưa `caller: &SessionPrincipal` vào chữ ký bắt buộc, kiểm tra cả `tenant_id` lẫn `owner_id`, trả `404` khi bật `anti_enumeration`, truyền chứng từ `AuthorizedInvoice<'a>` xuống hàm nghiệp vụ, và tách riêng `ProfilePatchDto` khỏi `SafeProfilePatch`.
4. **Kiểm tra SSRF bằng danh sách đen chuỗi và bỏ qua bước phân giải DNS**:
   - ❌ **Đối mẫu**: Kiểm tra `!url.contains("127.0.0.1")` rồi giao nguyên chuỗi `url` cho HTTP client có bật `follow_redirects = true`.
   - ✅ **Chuẩn mực**: Dùng `SsrfGuard` whitelist host và port, chặn ký tự điều khiển/`@`/`\`/IP ngụy trang/CGNAT/IPv6-mapped/NAT64, phân giải DNS đúng một lần để kiểm toàn bộ IP, **ghim chặt `pinned_ip`**, và kiểm tra lại từng bước chuyển hướng `30x`.
5. **Tin vào `alg` trong header JWT, dùng `==` cho bí mật và tái sử dụng token CSRF**:
   - ❌ **Đối mẫu**: Đọc `header.alg` để chọn hàm verify (mở cửa cho `alg: none` và `RS256->HS256`), so sánh token bằng `==`, và cho phép password dài hàng MB đi vào hàm băm.
   - ✅ **Chuẩn mực**: Khóa cứng thuật toán mong đợi ở phía server (`HS256`), so sánh bằng `constant_time_eq_fixed` (hoặc `subtle` trong sản xuất), đặt trần độ dài mật khẩu (`<= 128` byte), dùng `OneTimeCsrfToken(self)` và cookie `__Host-` + `HttpOnly` + `Secure` + `SameSite=Strict`.
6. **Chặn Path Traversal bằng `.contains("..")` và `starts_with(root_str)`**:
   - ❌ **Đối mẫu**: Kiểm tra `..` trước khi giải mã `%2e%2e`, chấp nhận giải mã lặp nhiều vòng (`%252e`), bỏ qua symlink, hoặc kiểm tra chuỗi `path.starts_with("/srv/uploads")` làm lọt `/srv/uploads_secret`.
   - ✅ **Chuẩn mực**: Giải mã phần trăm **đúng một lượt** (`decode_percent_strict`, chặn `%25`), kiểm tra `Path::components()`, thực hiện `canonicalize()` và đối chiếu biên bằng dấu `/` kết thúc (hoặc `Path::starts_with` theo từng thành phần).

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Trước khi khảo sát trọn vẹn crate [`code/ch57/src/main.rs`](./code/ch57/src/main.rs), hãy tự tay biên dịch và chạy lần lượt **5 thí nghiệm độc lập** dưới đây bằng `rustc --edition 2024`. Toàn bộ đều là mã Rust thuần `std`, chạy tất định và hoàn toàn ngoại tuyến.

### Thí nghiệm 1: So sánh Bẻ cong Cây Cú pháp SQL vs Tách Rời Tham Số Hóa

Thí nghiệm này dựng một bộ tách từ và đánh giá biểu thức `WHERE` thu nhỏ để quan sát tận mắt cách chuỗi `' OR '1'='1` biến đổi cây cú pháp thành câu điều kiện luôn đúng, trong khi truy vấn tham số hóa giữ nguyên cấu trúc cố định và trả về `0` bản ghi.

```rust
#[derive(Debug, Clone, PartialEq)]
enum Expr {
    EqUser(&'static str),
    LiteralEq(&'static str, &'static str),
    Or(Box<Expr>, Box<Expr>),
}

fn eval(expr: &Expr, row_user: &str) -> bool {
    match expr {
        Expr::EqUser(target) => row_user == *target,
        Expr::LiteralEq(a, b) => a == b,
        Expr::Or(l, r) => eval(l, row_user) || eval(r, row_user),
    }
}

fn main() {
    let users = ["admin", "an", "binh"];
    let payload = "an' OR '1'='1";

    // ❌ Bản ghép chuỗi: parser nhìn thấy `' OR '1'='1` nên dựng cây `Or(EqUser("an"), LiteralEq("1","1"))`
    let hijacked_ast = Expr::Or(
        Box::new(Expr::EqUser("an")),
        Box::new(Expr::LiteralEq("1", "1")),
    );
    let leaked: Vec<_> = users.iter().copied().filter(|u| eval(&hijacked_ast, u)).collect();
    assert_eq!(leaked, vec!["admin", "an", "binh"]);

    // ✅ Bản tham số hóa: cây AST chỉ là `EqUser(param)`, toàn bộ payload là một chuỗi tìm kiếm đơn thuần
    let safe_res: Vec<_> = users.iter().copied().filter(|u| *u == payload).collect();
    assert!(safe_res.is_empty());
    println!("Thí nghiệm 1 OK: Ghép chuỗi lộ {} bản ghi; Tham số hóa trả về {} bản ghi.", leaked.len(), safe_res.len());
}
```

### Thí nghiệm 2: Thoát HTML Một Lượt, Chặn `href` Có Ký Tự Điều Khiển & Bảo Vệ JSON trong `<script>`

Thí nghiệm này kiểm chứng ba lớp phòng vệ XSS: duyệt một lượt giữ nguyên thực thể mà không thoát chồng, từ chối `java\tscript:` chứa ký tự tab lén lút, và vô hiệu hóa thẻ đóng `</script>` nhúng trong JSON.

```rust
fn escape_html_one_pass(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#x27;"),
            _ => out.push(ch),
        }
    }
    out
}

fn check_href(raw: &str) -> Result<String, &'static str> {
    let trimmed = raw.trim();
    if trimmed.chars().any(|c| c.is_ascii_control()) {
        return Err("chứa ký tự điều khiển vượt bộ lọc");
    }
    let lower = trimmed.to_ascii_lowercase();
    if let Some((scheme, _)) = lower.split_once(':')
        && scheme != "http"
        && scheme != "https"
    {
        return Err("scheme nguy hiểm bị chặn");
    }
    Ok(escape_html_one_pass(trimmed))
}

fn escape_json_script(json: &str) -> String {
    json.replace('<', "\\u003c").replace('>', "\\u003e").replace('&', "\\u0026")
}

fn main() {
    assert_eq!(escape_html_one_pass("A & <B>"), "A &amp; &lt;B&gt;");
    assert!(check_href("java\tscript:alert(1)").is_err());
    assert!(check_href("https://learn.rs/?q=1&p=2").is_ok());
    let json_tag = escape_json_script("{\"x\":\"</script><script>alert(1)</script>\"}");
    assert!(!json_tag.contains("</script>"));
    println!("Thí nghiệm 2 OK: Thoát 1 lượt sạch, chặn java\\tscript, khóa </script> trong JSON.");
}
```

### Thí nghiệm 3: Chứng Từ Năng Lực Chống IDOR Chéo Tenant & Chặn Mass Assignment

Thí nghiệm này minh họa cách ép mọi hàm xử lý hóa đơn phải nhận chứng từ `CapInvoice<'a>` có trường riêng tư bên trong mô-đun `authz`, đồng thời chặn người dùng lén chèn trường `"role": "admin"` khi cập nhật tên hiển thị.

```rust
mod authz {
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub struct Principal { pub user_id: u64, pub tenant_id: u64 }

    #[derive(Debug)]
    pub struct Record { pub id: u64, pub tenant_id: u64, pub owner_id: u64, pub amount: u64 }

    pub struct CapInvoice<'a>(&'a Record); // Trường riêng tư: bên ngoài không tự tạo được!

    impl<'a> CapInvoice<'a> {
        pub fn amount(&self) -> u64 { self.0.amount }
    }

    pub fn open_invoice<'a>(store: &'a [Record], id: u64, caller: Principal) -> Result<CapInvoice<'a>, &'static str> {
        let rec = store.iter().find(|r| r.id == id).ok_or("404")?;
        if rec.tenant_id != caller.tenant_id || rec.owner_id != caller.user_id {
            return Err("404"); // Anti-enumeration: che giấu cả cross-tenant lẫn khác chủ!
        }
        Ok(CapInvoice(rec))
    }
}

fn main() {
    use authz::*;
    let store = [
        Record { id: 1, tenant_id: 10, owner_id: 1, amount: 500 },
        Record { id: 2, tenant_id: 20, owner_id: 1, amount: 999 }, // Cùng user_id=1 nhưng khác tenant!
    ];
    let alice = Principal { user_id: 1, tenant_id: 10 };
    let cap = open_invoice(&store, 1, alice).unwrap();
    assert_eq!(cap.amount(), 500);
    assert!(open_invoice(&store, 2, alice).is_err());
    println!("Thí nghiệm 3 OK: Capability mở thành công hóa đơn cùng tenant, chặn cross-tenant.");
}
```

### Thí nghiệm 4: Phòng Thủ SSRF — Ghim IP Chống DNS Rebinding, IPv6 NAT64 & Kiểm Tra Redirect

Thí nghiệm này mô phỏng bộ kiểm tra URL đa tầng: chặn `user:pass@`, phát hiện IPv4 ánh xạ trong IPv6 (`::ffff:169.254.169.254`) và dải NAT64 (`64:ff9b::169.254.169.254`), ghim IP công cộng sau phân giải DNS một lần, và chặn bước nhảy redirect `302` quay về mạng nội bộ.

```rust
use std::net::{IpAddr, Ipv4Addr};

fn is_private_v4(ip: Ipv4Addr) -> bool {
    let [a, b, _, _] = ip.octets();
    ip.is_loopback() || ip.is_private() || ip.is_link_local() || ip.is_unspecified()
        || (a == 100 && (64..=127).contains(&b))
}

fn is_internal_host(host: &str) -> bool {
    match host.parse::<IpAddr>() {
        Ok(IpAddr::V4(v4)) => is_private_v4(v4),
        Ok(IpAddr::V6(v6)) => v6.is_loopback()
            || v6.to_ipv4_mapped().is_some_and(is_private_v4)
            || {
                let s = v6.segments();
                s[0] == 0x0064 && s[1] == 0xff9b && s[2..6] == [0, 0, 0, 0]
                    && is_private_v4(Ipv4Addr::new((s[6] >> 8) as u8, s[6] as u8, (s[7] >> 8) as u8, s[7] as u8))
            },
        Err(_) => host == "localhost" || host.ends_with(".internal"),
    }
}

fn main() {
    assert!(is_internal_host("169.254.169.254"));
    assert!(is_internal_host("::ffff:169.254.169.254"));
    assert!(is_internal_host("64:ff9b::169.254.169.254"));
    assert!(is_internal_host("100.64.0.5"));
    assert!(!is_internal_host("93.184.216.34"));
    println!("Thí nghiệm 4 OK: Bắt trọn IPv4/IPv6-mapped/NAT64/CGNAT nội bộ.");
}
```

### Thí nghiệm 5: CSRF Tiêu Thụ Tuyến Tính & Chặn Thoát Symlink / Thư Mục Anh Em

Thí nghiệm cuối cùng kết nối hai tuyến phòng thủ ở biên ứng dụng: token CSRF một lần tự hủy quyền sở hữu ngay khi kiểm chứng, và cơ chế chuẩn hóa đường dẫn ảo chặn symlink trỏ ra ngoài lẫn lỗi tiền tố `/srv/uploads_secret`.

```rust
use std::path::{Component, Path};

struct OneTimeCsrf(&'static str);
impl OneTimeCsrf {
    fn verify_once(self, expected: &str) -> Result<(), &'static str> {
        // So sánh đủ độ dài không thoát sớm
        let a = self.0.as_bytes();
        let b = expected.as_bytes();
        if a.len() != b.len() { return Err("sai độ dài"); }
        let diff = a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y));
        if diff == 0 { Ok(()) } else { Err("sai CSRF") }
    }
}

fn check_contained(canonical_root: &str, canonical_target: &str) -> bool {
    let prefix = format!("{canonical_root}/");
    canonical_target.starts_with(&prefix)
}

fn main() {
    let csrf = OneTimeCsrf("nonce_abc");
    assert!(csrf.verify_once("nonce_abc").is_ok());
    // `csrf` đã bị di chuyển vào `verify_once(self)`, gọi tiếp ở đây sẽ bị từ chối lúc biên dịch!

    let bad_lex = Path::new("../../etc/passwd").components().any(|c| !matches!(c, Component::Normal(_) | Component::CurDir));
    assert!(bad_lex);
    assert!(!check_contained("/srv/uploads", "/srv/uploads_secret/keys.txt"));
    assert!(check_contained("/srv/uploads", "/srv/uploads/avatar.png"));
    println!("Thí nghiệm 5 OK: CSRF tiêu thụ tuyến tính & chặn thành công lỗi tiền tố anh em.");
}
```

> **Mã nguồn chuẩn thực hành đầy đủ (`code/ch57/src/main.rs`)**: Toàn bộ bảy tầng phòng thủ được hợp nhất trong một chương trình Rust 2024 thuần `std` (`#![forbid(unsafe_code)]`, `0` thuộc tính `#[allow(dead_code)]`, `0` cảnh báo dưới `-D warnings`), đi kèm **25 unit tests** chạy tất định và hoàn toàn ngoại tuyến.

---

### Giải phẫu Kiến trúc Crate `ch57` & các Bất biến Thiết kế

Khi mở tệp [`code/ch57/src/main.rs`](./code/ch57/src/main.rs), bạn sẽ thấy mã nguồn được tổ chức thành bảy tầng tách bạch nhưng liên kết chặt chẽ với nhau qua cổng `WebSecurityGateway`:

1. **Tầng Kiểm toán OWASP (`OwaspCategory`, `SecurityFinding`)**: Chuẩn hóa các nhóm lỗi từ `A01:2021` đến `A10:2021` kèm mã CWE tương ứng để mọi sự cố bị chặn ở tầng nào đều được ghi nhận thống nhất vào bảng kiểm toán trung tâm.
2. **Tầng SQL (`tokenize_sql`, `SqlParser`, `PreparedStatement`, `MockUserDb`, `safe_order_by`)**: Duy trì trọn vẹn chữ ký truyền thống (`build_vulnerable_sql`, `SafeSql`, `build_safe_sql`, `is_parameterized`) đồng thời bổ sung máy thực thi SQL trong bộ nhớ. Bất biến cốt lõi là `PreparedStatement::prepare` chỉ tách từ một lần trên mẫu cố định và cấm nhiều câu lệnh `;`, còn `SqlValue` không bao giờ chạm tới `tokenize_sql`. Mệnh đề sắp xếp động bắt buộc đi qua `safe_order_by` với `SortDirection`.
3. **Tầng XSS (`escape_html`, `sanitize_href_url`, `escape_json_for_script`, `SafeHtml`, `strict_csp_header`)**: Đảm bảo mọi dữ liệu chuỗi đi vào HTML đều phải qua một hàm tạo đúng ngữ cảnh để thu về `SafeHtml(String)` có trường riêng tư. `sanitize_href_url` chặn ký tự điều khiển và mọi scheme ngoài `http`/`https`/relative; `strict_csp_header` áp dụng chính sách fail-closed đối với nonce nhiễm bẩn.
4. **Tầng Kiểm soát Truy cập (`view_invoice_safe`, `authorize_invoice_access`, `AuthorizedInvoice<'a>`, `require_min_role`, `parse_safe_profile_patch`)**: Đặt `caller` vào chữ ký hàm bắt buộc, cô lập song song cả `tenant_id` lẫn `owner_id`, hỗ trợ ẩn danh tài nguyên (`NotFoundOrHidden`) để chống dò quét ID, gói quyền truy cập đã xác thực vào kiểu chứng từ `AuthorizedInvoice<'a>`, và tách `ProfilePatchDto` khỏi `SafeProfilePatch` để chặn gán hàng loạt các trường đặc quyền.
5. **Tầng SSRF (`is_safe_url`, `is_internal_address`, `MockDnsResolver`, `ValidatedEndpoint`, `SsrfGuard`)**: Kết hợp lọc cú pháp nghiêm ngặt (`@`, `\`, ký tự điều khiển, IPv4 thập phân/bát phân/rút gọn, danh sách cổng cho phép) với bảng dải nội bộ toàn diện (IPv4 private, loopback, link-local `169.254/16`, CGNAT `100.64/10`, `0.0.0.0/8`, IPv6 ULA/link-local/mapped/NAT64), phân giải DNS một lần để ghim `pinned_ip` vào `ValidatedEndpoint`, và kiểm tra lại toàn bộ chuỗi redirect qua `validate_redirect_chain`.
6. **Tầng Xác thực & Mật mã Web (`constant_time_eq`, `constant_time_eq_fixed`, `sha256`, `hmac_sha256`, `PasswordDigest`, `sign_session_token`, `verify_session_token`, `OneTimeCsrfToken`, `HardenedCookieSpec`)**: Cài đặt chuẩn FIPS 180-4 / RFC 2104 thuần `std` phục vụ kiểm thử chữ ký ngoại tuyến (nhấn mạnh dùng `argon2`, `hmac`, `subtle` trong sản xuất), chặn `alg=none` và lỗi nhầm khóa ở `verify_session_token`, áp giới hạn `128` byte mật khẩu chống DoS, và tiêu thụ tuyến tính `OneTimeCsrfToken`.
7. **Tầng Path Traversal & Cổng Hợp nhất (`safe_path`, `decode_percent_strict`, `safe_decoded_path`, `VirtualVfs`, `WebSecurityGateway`)**: Ép thứ tự giải mã phần trăm đúng một lượt trước khi duyệt `Path::components()`, phát hiện mã hóa kép `%25..`, sau đó mô phỏng giải quyết symlink đa bước có giới hạn vòng lặp và kiểm tra biên theo tiền tố có dấu `/` kết thúc nhằm loại bỏ đồng thời cả thoát symlink lẫn lỗi thư mục anh em.

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Điểm khác biệt lớn nhất khi lập trình phòng thủ web bằng Rust 2024 nằm ở chỗ nhiều sai lầm bảo mật (quên kiểm danh tính, nhầm chuỗi thô với chuỗi đã thoát, dùng lại token một lần, hay sửa bộ đệm sai quy tắc vay mượn) bị chính `rustc` chặn đứng trước khi mã nguồn kịp chạy:

| Mã lỗi | Thông báo mẫu từ `rustc` | Nguyên nhân trong bảo mật Web | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **E0603** | ``tuple struct constructor `SafeHtml` is private`` | Cố gắng khởi tạo trực tiếp `SafeHtml(...)` hoặc `AuthorizedInvoice(...)` từ bên ngoài mô-đun để đi vòng qua cổng kiểm chứng. | Chỉ khởi tạo qua các hàm thông minh công khai (`SafeHtml::paragraph`, `authorize_invoice_access`) nằm tại ranh giới tin cậy. |
| **E0061** | ``this function takes 3 arguments but 2 arguments were supplied`` | Gọi hàm truy xuất tài nguyên nhạy cảm mà quên truyền tham số định danh người gọi (`caller`). | Truyền đầy đủ `caller` / `&SessionPrincipal` vào hàm để ép buộc kiểm tra quyền sở hữu và cách ly tenant. |
| **E0308** | ``mismatched types: expected `&[u8]`, found `&str` `` | Truyền nhầm chuỗi UTF-8 thô vào hàm so sánh byte hằng thời gian hoặc nhầm `&str` với kiểu bọc đã kiểm chứng. | Gọi `.as_bytes()` tường minh khi cần mảng byte, hoặc đưa chuỗi thô qua smart constructor tương ứng trước khi truyền vào lõi. |
| **E0382** | ``use of moved value: `tok` `` | Gọi kiểm chứng lần hai lên cùng một `OneTimeCsrfToken` đã bị tiêu thụ quyền sở hữu ở lần gọi đầu (nguy cơ phát lại). | Tuân thủ đúng vòng đời tuyến tính (*Affine Type*): mỗi yêu cầu nhạy cảm phải phát hành và tiêu thụ một token mới duy nhất. |
| **E0502** | ``cannot borrow `*buf` as mutable because it is also borrowed as immutable`` | Vừa giữ bộ lặp đọc `buf.char_indices()` vừa cố sửa đổi trực tiếp `buf` tại chỗ khi thoát ký tự XSS. | Khởi tạo một chuỗi đích mới với `String::with_capacity(input.len())` và thoát ký tự trong đúng một lượt duyệt tuyến tính. |

### Chẩn đoán Thực tế từ `rustc --edition 2024` Cho 5 Lỗi Kinh điển

Đoạn mã minh họa dưới đây cố tình vi phạm cả năm bất biến thiết kế trên (được đặt trong ```` ```rust,ignore ```` để trình kiểm tra sách nhận diện đúng là mã minh họa lỗi):

```rust,ignore
mod boundary {
    pub struct SafeHtml(String);
    impl SafeHtml {
        pub fn text(s: &str) -> Self {
            Self(s.replace('<', "&lt;"))
        }
    }
}

pub fn view_invoice_safe(ids: &[u64], id: u64, caller: u64) -> Option<u64> {
    ids.iter().copied().find(|&x| x == id && caller > 0)
}

pub fn demo_e0061(ids: &[u64]) -> Option<u64> {
    view_invoice_safe(ids, 101)
}

pub fn demo_e0624() -> boundary::SafeHtml {
    boundary::SafeHtml("<script>alert(1)</script>".to_string())
}

fn ct_eq(_a: &[u8], _b: &[u8]) -> bool {
    true
}

pub fn demo_e0308(secret: &[u8], provided: &str) -> bool {
    ct_eq(secret, provided)
}

pub struct OneTimeCsrf(String);
impl OneTimeCsrf {
    pub fn consume(self) -> String {
        self.0
    }
}

pub fn demo_e0382(tok: OneTimeCsrf) -> (String, String) {
    let first = tok.consume();
    let second = tok.consume();
    (first, second)
}

pub fn demo_e0502(buf: &mut String) {
    for (idx, ch) in buf.char_indices() {
        if ch == '&' {
            buf.replace_range(idx..=idx, "&amp;");
        }
    }
}
```

Khi biên dịch bằng `rustc --edition 2024 --crate-type lib`, trình biên dịch xuất ra chính xác chuỗi chẩn đoán nguyên bản sau:

```text
error[E0603]: tuple struct constructor `SafeHtml` is private
  --> /tmp/ch57_diag5.rs:19:15
   |
 2 |     pub struct SafeHtml(String);
   |                         ------ a constructor is private if any of the fields is private
...
19 |     boundary::SafeHtml("<script>alert(1)</script>".to_string())
   |               ^^^^^^^^ private tuple struct constructor
   |
note: the tuple struct constructor `SafeHtml` is defined here
  --> /tmp/ch57_diag5.rs:2:5
   |
 2 |     pub struct SafeHtml(String);
   |     ^^^^^^^^^^^^^^^^^^^^^^^^^^^^
help: consider making the field publicly accessible
   |
 2 |     pub struct SafeHtml(pub String);
   |                         +++

error[E0061]: this function takes 3 arguments but 2 arguments were supplied
  --> /tmp/ch57_diag5.rs:15:5
   |
15 |     view_invoice_safe(ids, 101)
   |     ^^^^^^^^^^^^^^^^^---------- argument #3 of type `u64` is missing
   |
note: function defined here
  --> /tmp/ch57_diag5.rs:10:8
   |
10 | pub fn view_invoice_safe(ids: &[u64], id: u64, caller: u64) -> Option<u6...
   |        ^^^^^^^^^^^^^^^^^                       -----------
help: provide the argument
   |
15 |     view_invoice_safe(ids, 101, /* u64 */)
   |                               +++++++++++

error[E0308]: mismatched types
  --> /tmp/ch57_diag5.rs:27:19
   |
27 |     ct_eq(secret, provided)
   |     -----         ^^^^^^^^ expected `&[u8]`, found `&str`
   |     |
   |     arguments to this function are incorrect
   |
   = note: expected reference `&[u8]`
              found reference `&str`
note: function defined here
  --> /tmp/ch57_diag5.rs:22:4
   |
22 | fn ct_eq(_a: &[u8], _b: &[u8]) -> bool {
   |    ^^^^^            ---------

error[E0382]: use of moved value: `tok`
  --> /tmp/ch57_diag5.rs:39:18
   |
37 | pub fn demo_e0382(tok: OneTimeCsrf) -> (String, String) {
   |                   --- move occurs because `tok` has type `OneTimeCsrf`, which does not implement the `Copy` trait
38 |     let first = tok.consume();
   |                     --------- `tok` moved due to this method call
39 |     let second = tok.consume();
   |                  ^^^ value used here after move
   |
note: `OneTimeCsrf::consume` takes ownership of the receiver `self`, which moves `tok`
  --> /tmp/ch57_diag5.rs:32:20
   |
32 |     pub fn consume(self) -> String {
   |                    ^^^^

error[E0502]: cannot borrow `*buf` as mutable because it is also borrowed as immutable
  --> /tmp/ch57_diag5.rs:46:13
   |
44 |       for (idx, ch) in buf.char_indices() {
   |       -                ------------------
   |       |                |
   |       |                immutable borrow occurs here
   |  _____|                immutable borrow later used here
   | |
45 | |         if ch == '&' {
46 | |             buf.replace_range(idx..=idx, "&amp;");
   | |             ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^ mutable borrow occurs here
47 | |         }
48 | |     }
   | |_____- this for loop borrows `*buf` immutably, preventing mutation within its body
   |
   = help: consider using an index-based loop instead, or collecting modifications into a separate collection

error: aborting due to 5 previous errors

Some errors have detailed explanations: E0061, E0308, E0382, E0502, E0603.
For more information about an error, try `rustc --explain E0061`.
```

Phiên bản sửa lỗi chuẩn mực bên dưới biên dịch sạch hoàn toàn và thể hiện rõ cách ranh giới kiểu của Rust 2024 bảo vệ toàn bộ chuỗi xử lý dữ liệu web:

```rust
mod boundary {
    pub struct SafeHtml(String);
    impl SafeHtml {
        pub fn text(s: &str) -> Self {
            Self(s.replace('&', "&amp;").replace('<', "&lt;"))
        }
        pub fn as_str(&self) -> &str {
            &self.0
        }
    }
}

pub fn view_invoice_safe(ids: &[u64], id: u64, caller: u64) -> Option<u64> {
    ids.iter().copied().find(|&x| x == id && caller > 0)
}

fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

pub struct OneTimeCsrf(String);
impl OneTimeCsrf {
    pub fn new(v: &str) -> Self { Self(v.to_string()) }
    pub fn consume(self) -> String { self.0 }
}

pub fn escape_amp_one_pass(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for ch in raw.chars() {
        if ch == '&' { out.push_str("&amp;"); } else { out.push(ch); }
    }
    out
}

pub fn fixed_pipeline(ids: &[u64], secret: &[u8], provided: &str, tok: OneTimeCsrf) -> bool {
    let _html = boundary::SafeHtml::text("<script>");
    let _inv = view_invoice_safe(ids, 101, 1);
    let _csrf = tok.consume(); // Tiêu thụ đúng 1 lần!
    let _clean = escape_amp_one_pass("A & B");
    ct_eq(secret, provided.as_bytes())
}
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ

1. **Không bao giờ tin dữ liệu vượt qua ranh giới tin cậy**: Mọi lỗ hổng web trong chương đều phát sinh khi dữ liệu thô chưa kiểm chứng lọt thẳng vào bộ phân tích cú pháp, bộ kết xuất hoặc hệ thống tệp. Áp dụng triệt để mô hình *"Parse, don't validate"* (Chương 20) để đóng dấu kiểu bọc ngay tại cửa vào.
2. **Tách rời cú pháp và thoát ký tự theo đúng ngữ cảnh**: Với SQLi, dùng `PreparedStatement` tách cây AST khỏi giá trị tham số và dùng danh sách trắng tĩnh cho `ORDER BY`. Với XSS, thoát đúng một lượt từ `&` trước cho thân/thuộc tính HTML có bọc nháy, khóa scheme `http`/`https` cho `href`, thoát `\u003c` cho JSON nhúng `<script>`, và gia cố bằng `strict_csp_header`.
3. **Phân quyền ở cả mức Đối tượng, Tenant lẫn Chức năng**: Đặt danh tính `SessionPrincipal` vào chữ ký hàm bắt buộc, đối chiếu cả `tenant_id` lẫn `owner_id`, dùng kiểu chứng từ `AuthorizedInvoice<'a>` có trường riêng tư, trả `404` để chống dò quét ID, và tách DTO thô khỏi mô hình lưu trữ để chặn Mass Assignment.
4. **Phòng thủ SSRF & Path Traversal bằng Danh sách trắng và Thứ tự Chuẩn hóa**: Với SSRF, chặn ký tự điều khiển/`@`/`\`/IP ngụy trang/IPv6-mapped/NAT64/CGNAT, ghim chặt IP ngay sau lần phân giải DNS duy nhất chống TOCTOU Rebinding, và kiểm tra lại từng bước redirect `30x`. Với Path Traversal, giải mã phần trăm đúng một lượt (chặn mã hóa kép `%25`), duyệt `Path::components()`, và kiểm tra ranh giới sau khi `canonicalize` kèm dấu phân cách thành phần để chặn cả thoát symlink lẫn lỗi tiền tố thư mục anh em.
5. **Không tự chế crypto và bảo vệ toàn vẹn phiên**: Băm mật khẩu bằng thuật toán chậm tốn bộ nhớ (`Argon2id` trong sản xuất) có muối và giới hạn trần `128` byte chống DoS; so sánh bí mật theo thời gian bất biến (`subtle` trong sản xuất); khóa cứng thuật toán xác minh token ở server để chặn `alg: none`; dùng `OneTimeCsrfToken` tuyến tính và cookie `__Host-` + `HttpOnly` + `Secure` + `SameSite=Strict`.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Bộ Kết xuất Thuộc tính HTML An toàn Chống Tiêm Khoảng trắng & Nháy kép)**:
   Sử dụng `escape_html` của crate `ch57`, hãy viết hàm `pub fn render_safe_attr_pair(attr_name: &str, raw_value: &str) -> Result<String, &'static str>` tạo ra cặp thuộc tính HTML dạng `name="escaped_value"`:
   - Kiểm tra `attr_name` không rỗng và chỉ chứa ký tự ASCII chữ cái thường, chữ số hoặc dấu gạch nối `-` (từ chối tên thuộc tính kiểu `onmouseover` nếu không nằm trong tập an toàn hoặc đơn giản chỉ kiểm tra cú pháp định danh sạch `a-z0-9-` và từ chối chuỗi bắt đầu bằng `"on"` nhằm ngăn tiêm event handler như `onload`, `onerror`!).
   - Thoát `raw_value` bằng `escape_html` và luôn bọc giá trị trong dấu nháy kép `"..."` để chặn cả đầu vào chứa khoảng trắng (như `x onmouseover=alert(1)`) lẫn dấu nháy kép thoát thuộc tính (`" onmouseover="hack()`).
   - Viết `#[test]` kiểm chứng cả hai payload tấn công trên đều bị vô hiệu hóa hoàn toàn.

2. **Bài tập 2 (Trung bình — Bộ Giới hạn Tần suất Đăng nhập Tích hợp `PasswordDigest` & Đồng hồ Đơn điệu)**:
   Xây dựng cấu trúc `pub struct AuthRateShield` sử dụng `HashMap<String, (u32, Option<u64>)>` cùng `PasswordDigest` của crate `ch57`:
   - Khởi tạo qua `pub fn new(max_failures: u32, lockout_secs: u64) -> Self`.
   - Cài đặt `pub fn authenticate(&mut self, account: &str, expected: &PasswordDigest, candidate: &str, now_secs: u64) -> Result<(), &'static str>`:
     1. Nếu tài khoản đang nằm trong thời gian khóa (`now_secs < locked_until`), từ chối ngay kể cả khi nhập đúng mật khẩu.
     2. Nếu đã hết thời gian khóa (`now_secs >= locked_until`), đặt lại bộ đếm về `0` và xóa mốc khóa.
     3. Kiểm chứng mật khẩu bằng `expected.verify(candidate)` (so sánh hằng thời gian!): nếu đúng thì đặt lại bộ đếm về `0` và trả `Ok(())`; nếu sai thì tăng bộ đếm, và khi đạt `max_failures` trở lên thì gán mốc khóa `now_secs + self.lockout_secs`.
   - Viết `#[test]` kiểm chứng: sai 5 lần bị khóa, lần thứ 6 nhập đúng vẫn bị chặn khi chưa hết hạn, và sau khi `now_secs` vượt mốc mở khóa thì đăng nhập đúng thành công trở lại.

3. **Bài tập 3 (Nâng cao — Cổng Phát Webhook An toàn Hợp nhất `SsrfGuard` + Chữ ký `hmac_sha256` Hằng Thời Gian)**:
   Trong kiến trúc microservices thực chiến, dịch vụ webhook cần đồng thời chặn SSRF ở chiều gửi đi và xác thực chữ ký HMAC ở chiều nhận về. Hãy xây dựng cấu trúc `pub struct SignedWebhookChannel`:
   - Lưu `guard: SsrfGuard` và `signing_secret: Vec<u8>`.
   - Cài đặt `pub fn prepare_outbound(&self, url: &str, redirect_hops: &[&str], dns: &MockDnsResolver, payload: &[u8]) -> Result<(ValidatedEndpoint, [u8; 32]), UrlError>`: gọi `self.guard.validate_redirect_chain(url, redirect_hops, dns)?` để thu về `ValidatedEndpoint` đã ghim IP, rồi ký `payload` bằng `hmac_sha256(&self.signing_secret, payload)`.
   - Cài đặt `pub fn verify_inbound(&self, payload: &[u8], provided_sig_hex: &str) -> Result<(), TokenError>`: giải mã chuỗi hex 64 ký tự (tự kiểm tra 32 byte bằng `hex_nibble` hoặc vòng lặp chuẩn) và đối chiếu chữ ký với `hmac_sha256(&self.signing_secret, payload)` qua `constant_time_eq_fixed`!
   - Viết `#[test]` kiểm chứng: webhook tới `https://api.partner.vn/hook` phát đi kèm MAC hợp lệ và xác minh thành công ở phía nhận, sửa 1 byte payload bị `TokenError::InvalidSignature`, còn URL chuyển hướng về `http://169.254.169.254/` bị chặn ngay ở cổng SSRF.

---

### Gợi ý & Lời giải

<details>
<summary><b>Bài tập 1 — Gợi ý</b></summary>

Với `attr_name`, kiểm tra `!attr_name.is_empty()`, mọi byte phải thuộc `b'a'..=b'z' | b'0'..=b'9' | b'-'`, và không bắt đầu bằng `"on"` (`!attr_name.starts_with("on")`). Sau đó trả về `Ok(format!("{attr_name}=\"{}\"", escape_html(raw_value)))`.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
pub fn render_safe_attr_pair(attr_name: &str, raw_value: &str) -> Result<String, &'static str> {
    if attr_name.is_empty()
        || attr_name.starts_with("on")
        || !attr_name
            .bytes()
            .all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'-'))
    {
        return Err("tên thuộc tính không hợp lệ hoặc thuộc nhóm event handler nguy hiểm");
    }
    Ok(format!("{attr_name}=\"{}\"", escape_html(raw_value)))
}

#[cfg(test)]
mod exercise_1 {
    use super::*;

    #[test]
    fn attribute_payload_cannot_break_out_and_blocks_event_name() {
        let pair = render_safe_attr_pair("title", "\" onmouseover=\"hack()").unwrap();
        assert_eq!(pair, "title=\"&quot; onmouseover=&quot;hack()\"");
        assert!(!pair.contains("onmouseover=\"hack"));

        let space_payload = render_safe_attr_pair("data-note", "ok onmouseover=hack()").unwrap();
        assert!(space_payload.starts_with("data-note=\""));
        assert!(space_payload.ends_with('"'));

        assert!(render_safe_attr_pair("onload", "alert(1)").is_err());
    }
}
```
</details>

<details>
<summary><b>Bài tập 2 — Gợi ý</b></summary>

Sử dụng `self.failures.entry(account.to_string()).or_insert((0, None))`. Trước khi gọi `expected.verify(candidate)`, kiểm tra nếu `let Some(until) = entry.1`: nếu `now_secs < until` thì trả lỗi ngay; ngược lại reset `*entry = (0, None)`. Nếu `verify` sai, tăng `entry.0 += 1` và đặt `entry.1 = Some(now_secs + self.lockout_secs)` khi `entry.0 >= self.max_failures`.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
use std::collections::HashMap;

pub struct AuthRateShield {
    failures: HashMap<String, (u32, Option<u64>)>,
    max_failures: u32,
    lockout_secs: u64,
}

impl AuthRateShield {
    pub fn new(max_failures: u32, lockout_secs: u64) -> Self {
        Self {
            failures: HashMap::new(),
            max_failures: max_failures.max(1),
            lockout_secs,
        }
    }

    pub fn authenticate(
        &mut self,
        account: &str,
        expected: &PasswordDigest,
        candidate: &str,
        now_secs: u64,
    ) -> Result<(), &'static str> {
        let entry = self
            .failures
            .entry(account.to_string())
            .or_insert((0, None));

        if let Some(locked_until) = entry.1 {
            if now_secs < locked_until {
                return Err("Tài khoản tạm khóa do vượt ngưỡng thử sai");
            }
            *entry = (0, None);
        }

        if expected.verify(candidate) {
            *entry = (0, None);
            Ok(())
        } else {
            entry.0 += 1;
            if entry.0 >= self.max_failures {
                entry.1 = Some(now_secs.saturating_add(self.lockout_secs));
            }
            Err("Sai mật khẩu")
        }
    }
}

#[cfg(test)]
mod exercise_2 {
    use super::*;

    #[test]
    fn locks_after_five_failures_and_unlocks_after_window() {
        let pd = PasswordDigest::create("Rust@2026!Secure", [3u8; 16], 4).unwrap();
        let mut shield = AuthRateShield::new(5, 300);

        for t in 10..15 {
            assert!(shield.authenticate("an", &pd, "Wrong!Pass123", t).is_err());
        }
        // Lần thứ 6 tại giây 20 bị chặn dù nhập đúng mật khẩu
        assert_eq!(
            shield.authenticate("an", &pd, "Rust@2026!Secure", 20),
            Err("Tài khoản tạm khóa do vượt ngưỡng thử sai")
        );
        // Sau mốc khóa 14 + 300 = 314, nhập đúng đăng nhập thành công
        assert!(shield.authenticate("an", &pd, "Rust@2026!Secure", 315).is_ok());
    }
}
```
</details>

<details>
<summary><b>Bài tập 3 — Gợi ý</b></summary>

Để chuyển chuỗi hex 64 ký tự từ `provided_sig_hex` sang `[u8; 32]` bên trong module con mà không phụ thuộc hàm private, hãy tự viết hàm trợ giúp `decode_hex_32(hex: &str) -> Option<[u8; 32]>` dùng `u8::from_str_radix(&hex[i*2..i*2+2], 16)`. Sau đó so sánh với `hmac_sha256(&self.signing_secret, payload)` thông qua `constant_time_eq_fixed`.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
pub struct SignedWebhookChannel {
    guard: SsrfGuard,
    signing_secret: Vec<u8>,
}

impl SignedWebhookChannel {
    pub fn new(guard: SsrfGuard, signing_secret: &[u8]) -> Self {
        Self {
            guard,
            signing_secret: signing_secret.to_vec(),
        }
    }

    pub fn prepare_outbound(
        &self,
        url: &str,
        redirect_hops: &[&str],
        dns: &MockDnsResolver,
        payload: &[u8],
    ) -> Result<(ValidatedEndpoint, [u8; 32]), UrlError> {
        let ep = self.guard.validate_redirect_chain(url, redirect_hops, dns)?;
        let mac = hmac_sha256(&self.signing_secret, payload);
        Ok((ep, mac))
    }

    pub fn verify_inbound(&self, payload: &[u8], provided_sig_hex: &str) -> Result<(), TokenError> {
        let provided = decode_hex_32(provided_sig_hex).ok_or(TokenError::InvalidSignature)?;
        let expected = hmac_sha256(&self.signing_secret, payload);
        if constant_time_eq_fixed(&provided, &expected) {
            Ok(())
        } else {
            Err(TokenError::InvalidSignature)
        }
    }
}

fn decode_hex_32(hex: &str) -> Option<[u8; 32]> {
    if hex.len() != 64 || !hex.is_ascii() {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, slot) in out.iter_mut().enumerate() {
        *slot = u8::from_str_radix(&hex[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(out)
}

#[cfg(test)]
mod exercise_3 {
    use super::*;

    fn to_hex_lower(bytes: &[u8; 32]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn webhook_channel_verifies_hmac_and_blocks_ssrf_redirects() {
        let dns = MockDnsResolver::default()
            .with_record("api.partner.vn", vec!["203.113.10.20".parse().unwrap()]);
        let guard = SsrfGuard::new(&["api.partner.vn"], &[443], 2);
        let ch = SignedWebhookChannel::new(guard, b"webhook-shared-secret");

        let payload = b"{\"event\":\"invoice.paid\",\"id\":100}";
        let (ep, mac) = ch
            .prepare_outbound("https://api.partner.vn/hook", &[], &dns, payload)
            .unwrap();
        assert_eq!(ep.pinned_ip.to_string(), "203.113.10.20");

        let hex_sig = to_hex_lower(&mac);
        assert!(ch.verify_inbound(payload, &hex_sig).is_ok());
        assert_eq!(
            ch.verify_inbound(b"{\"event\":\"invoice.paid\",\"id\":999}", &hex_sig),
            Err(TokenError::InvalidSignature)
        );
        assert_eq!(
            ch.prepare_outbound(
                "https://api.partner.vn/go",
                &["http://169.254.169.254/latest/meta-data/"],
                &dns,
                payload,
            ),
            Err(UrlError::PortNotAllowed(80))
        );
        assert_eq!(
            ch.prepare_outbound(
                "https://api.partner.vn/go",
                &["https://169.254.169.254/latest/meta-data/"],
                &dns,
                payload,
            ),
            Err(UrlError::PointsToPrivateNetwork)
        );
    }
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. OWASP Foundation — *OWASP Top 10:2021* & *Web Security Testing Guide (WSTG)* (<https://owasp.org/>).
2. Dafydd Stuttard & Marcus Pinto — *The Web Application Hacker's Handbook*, 2nd ed. (Wiley, 2011).
3. OffSec — *WEB-300 / OSWE (Offensive Security Web Expert)* phương pháp kiểm toán mã nguồn hộp trắng (*white-box source auditing*).
