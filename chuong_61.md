# Chương 61: Phát triển Backend Web với Axum — Định tuyến, Bộ trích xuất, Trạng thái & Xử lý lỗi (Backend Web Development)

## Giới thiệu & Mục tiêu học tập

Khi một nhóm kỹ sư chuyển từ việc chạy thử vài API đơn giản sang vận hành dịch vụ web backend thực thụ dưới tải cao, những lỗi đắt giá nhất hiếm khi nằm ở thuật toán phức tạp. Phần lớn sự cố sản xuất lại bắt nguồn từ chính lớp ranh giới nơi HTTP chạm vào mã Rust: bộ định tuyến, bộ giải mã đầu vào, trạng thái chia sẻ đa luồng và đường ống xử lý lỗi. Ba kịch bản sự cố thực tế dưới đây cho thấy vì sao nắm vững kiến trúc bên dưới **Axum** là điều kiện tiên quyết trước khi đưa bất kỳ API nào ra môi trường thực:

1. **Sự cố cạn kiệt bộ nhớ từ thân yêu cầu không giới hạn và nhầm lẫn ranh giới trích xuất (`400` / `415` / `422`)**: Một dịch vụ tiếp nhận JSON qua `POST` nhưng bỏ quên giới hạn kích thước thân yêu cầu hoặc đọc nhầm phần thân hai lần bằng các lớp trung gian tự viết. Khi một máy khách gửi tải trọng rác kích thước hàng trăm megabyte, máy chủ âm thầm cấp phát vùng đệm cho toàn bộ luồng byte trước khi báo lỗi giải mã, đẩy tiến trình chạm ngưỡng giới hạn RAM của container và bị nhân Linux chấm dứt bằng `OOM-killer`. Tệ hơn, nhiều API trả chung mã `400 Bad Request` hoặc `500 Internal Server Error` cho cả lỗi thiếu `Content-Type`, lỗi cú pháp JSON lẫn lỗi sai kiểu trường dữ liệu, khiến hệ thống giám sát kích hoạt cảnh báo nhầm và phía gọi không thể tự phục hồi.
2. **Treo toàn bộ luồng công nhân Tokio vì giữ khóa đồng bộ qua ranh giới `.await`**: Trong các ngôn ngữ có bộ thu gom rác như Go hay Node.js, lập trình viên ít khi để ý thời gian sống của một khóa bảo vệ bộ nhớ. Trong Rust bất đồng bộ trên nền [Chương 49](./chuong_49.md), việc giữ một `std::sync::MutexGuard` hay `RwLockWriteGuard` vượt qua điểm `.await` không chỉ bị trình biên dịch chặn ở một số ngữ cảnh đa luồng do mất tính `Send`, mà còn có thể làm đóng băng toàn bộ luồng hệ điều hành của bộ thực thi nếu có khóa bất đồng bộ bị giữ quá lâu trong lúc chờ mạng hoặc tính toán nặng, đẩy độ trễ đuôi $p_{99}$ tăng vọt gấp hàng trăm lần.
3. **Trộn lẫn logic nghiệp vụ vào lớp HTTP khiến bộ kiểm thử chậm và giòn**: Khi các hàm xử lý gọi thẳng cơ sở dữ liệu, phụ thuộc cứng vào các kiểu trích xuất của khung web và chỉ kiểm thử được bằng cách mở cổng TCP thật rồi bắn lệnh `curl` hoặc `reqwest`, thời gian chạy kiểm thử kéo dài hàng chục giây, dễ vướng xung đột cổng trên máy chủ CI và không thể tách bạch lỗi nghiệp vụ với lỗi giao thức HTTP.

Trong [Chương 51](./chuong_51.md), bạn đã tiếp cận Axum ở bức tranh toàn cảnh đặt cạnh gRPC/Tonic và đường ống Tower cho thông lượng cao. Chương này đi sâu vào giải phẫu kiến trúc nội tại của một dịch vụ web Backend thuần túy với **Axum 0.8**: cơ chế định tuyến cây tiền tố phân đoạn, hệ thống bộ trích xuất kiểu tĩnh dựa trên quyền sở hữu `FromRequestParts` và `FromRequest`, kỹ thuật chia sẻ tiểu trạng thái qua `FromRef`, thiết kế kiểu lỗi ngữ nghĩa `IntoResponse`, lớp phần mềm trung gian dạng củ hành, và mô hình **Lõi Thuần túy – Vỏ Mệnh lệnh** ([Chương 20](./chuong_20.md)) cho phép kiểm thử toàn bộ API không cần mở cổng mạng ([Chương 55](./chuong_55.md)). Mọi thuật ngữ Việt–Anh trong chương được thống nhất theo [Bảng thuật ngữ](./GLOSSARY.md).

Mục tiêu học tập:
- Giải thích vòng đời yêu cầu HTTP qua bốn pha: định tuyến, trích xuất, xử lý và phản hồi.
- Thiết kế bộ định tuyến ưu tiên đoạn tĩnh, tham số `{id}`, ký tự đại diện `{*rest}` và `.nest()`.
- Phân biệt rõ hai trait trích xuất `FromRequestParts` và `FromRequest` theo quy tắc quyền sở hữu.
- Quản lý trạng thái chia sẻ an toàn bằng `AppState`, `FromRef`, `Arc<RwLock<T>>` và khóa ngắn.
- Ánh xạ chính xác các mã trạng thái `400`, `401`, `403`, `404`, `405`, `409`, `413`, `415`, `422` và `500`.
- Tách lõi nghiệp vụ khỏi vỏ HTTP để kiểm thử offline với `ch61` và `tower::ServiceExt::oneshot`.

---

## Hình tượng hóa đời sống (Intuitive Everyday Analogy)

Hãy hình dung một **Trung tâm Tiếp nhận Hồ sơ Hành chính Tự động** tiếp nhận hàng nghìn phong bì yêu cầu mỗi giây từ người dân bên ngoài (máy khách HTTP). Để không làm sập phòng thẩm định trung tâm và tránh nhầm lẫn hồ sơ, tòa nhà được chia thành năm trạm kiểm soát nối tiếp nhau cực kỳ kỷ luật, tương ứng chính xác với đường ống xử lý của Axum:

```text
┌──────────────────────────────────────────────────────────────────────────────────────────┐
│     HÌNH TƯỢNG: TRUNG TÂM TIẾP NHẬN HỒ SƠ & ĐƯỜNG ỐNG XỬ LÝ YÊU CẦU TRONG AXUM           │
├──────────────────────────────────────────────────────────────────────────────────────────┤
│                                                                                          │
│  [Phong bì HTTP đến] ──► (Lớp vỏ Middleware: Gắn số thứ tự `x-request-id`, đếm lượt)     │
│         │                                                                                │
│         ▼                                                                                │
│  [1. QUẦY PHÂN LUỒNG — Router (Radix Tree)]                                              │
│      Chỉ đọc nhãn địa chỉ (`/products/featured` ưu tiên hơn `/products/{id}`).           │
│      • Không có quầy nào khớp đường dẫn ──────────────► 404 Not Found (JSON fallback)    │
│      • Có quầy nhưng sai cửa nộp (vd POST vào GET) ───► 405 Method Not Allowed (+ Allow) │
│         │                                                                                │
│         ▼                                                                                │
│  [2. CỬA KIỂM TRA VỎ PHONG BÌ — FromRequestParts]  (CHỈ ĐỌC BÌA, KHÔNG XÉ NIÊM PHONG)    │
│      • `State`: Tra chìa khóa kho tài liệu dùng chung (`FromRef`).                       │
│      • `Path<u64>`: Đọc mã hồ sơ `{id}` trên nhãn; viết chữ thay số ──► 400 Bad Request. │
│      • `Query`: Đọc ghi chú lọc `?min_price=100`; sai định dạng ──────► 400 Bad Request. │
│      • `BearerAdmin`: So thẻ công vụ trong ngăn bì; thiếu ──► 401; giả ──► 403.          │
│         │                                                                                │
│         ▼                                                                                │
│  [3. MÁY MỞ NIÊM PHONG — FromRequest]  (TIÊU THỤ RUỘT PHONG BÌ DUY NHẤT MỘT LẦN!)        │
│      • Thiếu tem `application/json` ─────────────────► 415 Unsupported Media Type.       │
│      • Phong bì nặng quá cân (`DefaultBodyLimit`) ───► 413 Payload Too Large.            │
│      • Chữ bên trong rách nát (JSON hỏng cú pháp) ───► 400 Bad Request.                  │
│      • Đúng chữ nhưng sai mẫu đơn (thiếu trường/kiểu)► 422 Unprocessable Content.        │
│         │                                                                                │
│         ▼                                                                                │
│  [4. CHUYÊN VIÊN THẨM ĐỊNH — Handler + Pure Core]                                        │
│      Chỉ nhận dữ liệu ĐÃ SẠCH (`u64`, `NewProduct`). Không bao giờ tự kiểm tra cú pháp!  │
│      Mở két kho (`RwLock`) trong tích tắc, kiểm tra trùng mã/phiên bản (`409 Conflict`). │
│         │                                                                                │
│         ▼                                                                                │
│  [5. BỘ ĐÓNG GÓI PHẢN HỒI — IntoResponse]                                                │
│      Đổi `Result<Json<Product>, AppError>` thành gói phản hồi HTTP chuẩn mực.            │
└──────────────────────────────────────────────────────────────────────────────────────────┘
```

Sơ đồ tòa nhà hành chính này giải thích hai nguyên lý nền tảng làm nên sức mạnh của Axum so với các framework web truyền thống:

1. **Tách biệt rạch ròi "đọc bìa phong bì" với "xé niêm phong ruột thư"**: Bìa ngoài của phong bì (phương thức HTTP, đường dẫn, chuỗi truy vấn và các *header*) là tập siêu dữ liệu nhỏ gọn nằm sẵn trong bộ nhớ, nên nhiều nhân viên (`State`, `Path`, `Query`, `BearerAdmin`) có thể lần lượt xem qua mà không làm hỏng phong bì. Ngược lại, phần ruột bên trong thân yêu cầu HTTP là một dòng dữ liệu chảy qua socket mạng, có thể nặng nhiều kilobyte hoặc megabyte. Một khi máy mở niêm phong (`Json<T>`) đã xé phong bì để đọc dòng byte đó thành cấu trúc dữ liệu, phong bì gốc không còn nguyên vẹn nữa. Vì vậy luật thép của hệ thống kiểu Rust trong Axum bắt buộc nhân viên đọc ruột phải đứng ở **bước cuối cùng** và chỉ được xuất hiện **tối đa một lần**.
2. **Chuyên viên thẩm định không bao giờ phải xử lý giấy tờ rách**: Trong nhiều ngôn ngữ động, bản thân chuyên viên nghiệp vụ phải tự viết hàng chục dòng `if/else` để kiểm tra xem chuỗi `id` có phải số hay không, header `Content-Type` có đúng không, hay JSON có thiếu trường `price` không. Nếu quên một nhánh kiểm tra, lỗ hổng bảo mật hoặc lỗi sập ứng dụng sẽ xảy ra ngay giữa nghiệp vụ lõi. Axum biến chính chữ ký hàm của chuyên viên thành bản hợp đồng: nếu dữ liệu chưa vượt qua được cửa kiểm tra `Path<u64>`, `BearerAdmin` hay `Json<NewProduct>`, hàm xử lý nghiệp vụ **thậm chí không bao giờ được gọi**.

---

## Khái niệm & Cơ chế kỹ thuật chuyên sâu (In-Depth Technical Mechanics)

### 1. Kiến trúc Định tuyến trong Axum 0.8: Cây Tiền tố `matchit`, Độ đặc hiệu, `.nest()` & `405`

Một bộ định tuyến (*Router*) web thực chất là một hàm ánh xạ từ cặp `(Method, Path)` tới một bộ xử lý (*Handler*) kèm tập tham số động rút trích từ đường dẫn. Nếu cài đặt bộ định tuyến theo cách ngây thơ nhất là lưu một mảng `Vec<Route>` và quét tuần tự từ đầu đến cuối bằng biểu thức chính quy (*Regex*), độ phức tạp mỗi lần tra cứu là $O(R)$ theo số lượng tuyến $R$, đồng thời thứ tự đăng ký tuyến dễ vô tình gây lỗi che khuất lẫn nhau: ví dụ nếu ai đó đăng ký `/products/{id}` trước `/products/featured`, mọi yêu cầu `GET /products/featured` sẽ bị nhánh `{id}` nuốt mất rồi báo lỗi ép kiểu `400` vì `"featured"` không phải số nguyên.

Để giải quyết đồng thời cả hiệu năng lẫn tính đúng đắn cấu trúc, Axum sử dụng bộ định tuyến cây tiền tố nén (*Compressed Radix Tree*) của thư viện `matchit` (độ phức tạp tra cứu tỷ lệ với độ dài đường dẫn $O(k)$, không phụ thuộc tổng số tuyến $R$ trong toàn hệ thống). Khi chuyển từ Axum 0.7 sang **Axum 0.8**, cú pháp tham số động cũng được chuẩn hóa theo chuẩn khuôn mẫu URI (RFC 6570) nhằm loại bỏ các trường hợp nhập nhằng khi đường dẫn chứa dấu hai chấm:

| Loại phân đoạn đường dẫn | Cú pháp Axum <= 0.7 | Cú pháp Axum 0.8 | Độ ưu tiên khớp | Hành vi trích xuất |
|---|---|---|---|---|
| **Đoạn tĩnh (*Static*)** | `/products/featured` | `/products/featured` | Cao nhất (`3`) | Khớp chính xác chuỗi `"featured"`; luôn thắng `{id}` bất kể thứ tự khai báo |
| **Tham số động (*Capture*)** | `/products/:id` | `/products/{id}` | Trung bình (`2`) | Khớp đúng **1** phân đoạn khác rỗng giữa hai dấu `/`; lưu vào bảng tham số dưới khóa `"id"` |
| **Ký tự đại diện (*Wildcard*)** | `/files/*rest` | `/files/{*rest}` | Thấp nhất (`1`) | Chỉ được phép đứng cuối cùng; gom toàn bộ phần đuôi còn lại (`>= 1` đoạn) vào khóa `"rest"` |
| **Thoát ngoặc nhọn tĩnh** | Không cần | `/items/{{raw}}` | Cao nhất (`3`) | Khớp đúng chuỗi ký tự tĩnh `/items/{raw}` thay vì hiểu là tham số động |

Bên dưới cơ chế định tuyến của Axum 0.8 và bản cài đặt thuần `std` trong `code/ch61/src/main.rs` tồn tại **bốn bất biến kiến trúc quan trọng**:

1. **Tính bất biến theo thứ tự đăng ký (Specificity over Registration Order)**: Dù bạn gọi `.route("/products/{id}", ...)` trước hay sau `.route("/products/featured", ...)`, đoạn tĩnh luôn có độ ưu tiên cao hơn tham số động, và tham số động luôn ưu tiên hơn ký tự đại diện `{*rest}`. Điểm phân biệt này giúp ứng dụng lớn gom nhóm tuyến tự do qua nhiều mô-đun mà không sợ thứ tự gọi hàm làm thay đổi hành vi điều phối.
2. **Phát hiện xung đột cấu trúc ngay lúc khởi động (*Fail-Fast Route Conflict*)**: Giả sử một lập trình viên đăng ký `GET /products/{id}` trong mô-đun A, và một người khác đăng ký `GET /products/{product_id}` trong mô-đun B. Về mặt ký tự tên biến, `{id}` khác `{product_id}`, nhưng về mặt cấu trúc hình học của cây tiền tố thì cả hai tuyến đều có dạng `[Static("products"), Param]`. Axum không âm thầm chọn tuyến đầu và bỏ qua tuyến sau; trình dựng router sẽ **từ chối ngay lúc khởi tạo** (`try_route` trả `RouterError::Conflict`, còn `.route()` kích hoạt *panic* ngay khi dựng ứng dụng) để lộ lỗi cấu hình ngay trong bài test đầu tiên thay vì ẩn giấu tới khi chạy sản xuất.
3. **Phân tách rạch ròi `404 Not Found` với `405 Method Not Allowed` + Header `Allow`**: Rất nhiều hệ thống mới viết dùng chung một bộ lọc khớp đồng thời `(method, path)` và trả về `404` cho mọi trường hợp không khớp. Theo đặc tả HTTP (RFC 9110), nếu đường dẫn `/products/1` thực sự tồn tại cho `GET`, `PUT`, `PATCH`, `DELETE`, nhưng máy khách gửi `POST /products/1` hoặc `OPTIONS /products/1`, máy chủ bắt buộc phải trả về **`405 Method Not Allowed`** kèm header **`Allow: DELETE,GET,HEAD,PATCH,PUT`** (các phương thức hợp lệ được sắp xếp chuẩn xác), thay vì đánh lừa máy khách rằng tài nguyên đó không tồn tại (`404`). Ngoài ra, theo đúng hành vi của Axum, mọi tuyến có đăng ký `GET` đều **tự động phục vụ cả phương thức `HEAD`**: khung web gọi lại đúng handler của `GET`, giữ nguyên mã trạng thái và toàn bộ header (`Content-Type`, `x-request-id`), rồi tự động xóa sạch thân phản hồi trước khi đẩy ra mạng.
4. **Lồng ghép phân tầng bằng `.nest()` và Tuyến dự phòng `.fallback()`**: Khi quy mô API mở rộng sang nhóm quản trị `/admin/stats` hoặc phân phiên bản `/api/v1/products`, phương thức `.nest("/admin", admin_router)` cho phép bạn xây dựng một `Router<AppState>` con hoàn toàn độc lập, gắn chính sách bảo mật hoặc giới hạn riêng cho nhánh đó rồi ghép vào router chính. Ngược lại, `.fallback(not_found_fallback)` chỉ kích hoạt khi **không có bất kỳ tuyến nào khớp đường dẫn**, giúp bạn chuyển đổi trang `404` mặc định dạng văn bản rỗng của Axum thành cấu trúc JSON đồng nhất `{"error":"NOT_FOUND","message":...}` cho mọi API REST.

---

### 2. Hệ thống Bộ trích xuất Kiểu tĩnh: `FromRequestParts` vs `FromRequest`, `ViaParts` & Dấu vết Quyền sở hữu

Điểm khiến Axum khác biệt hoàn toàn với hầu hết framework web trong Python, JavaScript hay Go là cách Axum dùng chính **hệ thống kiểu và quy tắc sở hữu của Rust** để mô tả hợp đồng đầu vào của từng *endpoint*. Trong Express hay Gin, mọi handler đều nhận một đối tượng `req` / `ctx` khổng lồ chứa lẫn lộn đường dẫn, header, query string và luồng byte thân yêu cầu; lập trình viên có thể gọi `ctx.ReadBody()` ở dòng 5 rồi vô tình gọi lại lần nữa ở dòng 40 và nhận về mảng byte rỗng.

Axum cắt đứt nguồn lỗi đó ngay từ cấp độ trait bằng cách tách cấu trúc `http::Request<Body>` làm hai nửa có vòng đời sở hữu khác hẳn nhau:

- **`FromRequestParts<S>` — Chỉ mượn phần đầu (`&mut Parts`), KHÔNG tiêu thụ thân**: Mọi siêu dữ liệu nằm trên dòng đầu và vùng header của gói HTTP (phương thức, URI, chuỗi query, các header, các tham số `{id}` đã tách bởi router) được gom vào cấu trúc `Parts`. Các bộ trích xuất như `State<S>`, `Path<T>`, `Query<T>`, `HeaderMap` và bộ trích xuất xác thực tùy biến `BearerAdmin` chỉ mượn `&mut Parts` kèm tham chiếu `&S`. Vì không chiếm quyền sở hữu `Body`, chúng có thể đứng **tùy ý số lượng** và xếp theo **bất kỳ thứ tự nào** ở phần đầu danh sách tham số hàm handler.
- **`FromRequest<S, M>` — Tiêu thụ toàn bộ `Request` bằng *Move***: Luồng byte thân yêu cầu HTTP là một dòng dữ liệu đọc một lần từ socket mạng (*single-pass stream*). Để không ép máy chủ phải mặc định giữ bản sao toàn bộ body trong RAM cho mọi request, các bộ trích xuất đọc body như `Json<T>`, `String`, `Bytes`, `Form<T>` hay `Request` buộc phải nhận quyền sở hữu toàn bộ `Request` theo ngữ nghĩa **di chuyển (*move*)**. Hệ quả trực tiếp từ quy tắc sở hữu của Rust (xem [Chương 06](./chuong_06.md)): một giá trị `Request` chỉ có thể bị di chuyển đúng **một lần duy nhất**, nên **tối đa một bộ trích xuất `FromRequest` được phép có mặt, và nó BẮT BUỘC phải là tham số cuối cùng trong chữ ký hàm handler**.

Nhưng làm thế nào để một chữ ký hàm nhận `fn(Path<u64>, State<CatalogHandle>)` (không có bộ trích xuất body nào) lẫn `fn(State<CatalogHandle>, Path<u64>, Json<UpdateProduct>)` (tham số cuối tiêu thụ body) đều thỏa mãn cùng một trait `Handler<T, S>` mà không đụng lỗi xung đột cài đặt trait (*coherence overlap*) của Rust?

Đây chính là một trong những thiết kế tinh xảo nhất của Axum 0.8 (được cài đặt trực tiếp trong `code/ch61/src/main.rs` để bạn chạy kiểm chứng thuần `std`): Axum gắn thêm một **kiểu đánh dấu (*marker type*)** `M` với giá trị mặc định `ViaRequest` vào trait `FromRequest<S, M = ViaRequest>`, đồng thời cung cấp một bản cài đặt tổng quát duy nhất:

```text
  FromRequestParts<S> ──(blanket impl với marker ViaParts)──► FromRequest<S, ViaParts>
  Json<T> / Bytes     ──(impl trực tiếp với marker mặc định)─► FromRequest<S, ViaRequest>
```

Khi `Router` ghép hàm handler có `n` tham số `(E1, E2, ..., En)` qua trait `Handler<T, S>`, các tham số từ `E1` đến `En-1` **bị ràng buộc cứng phải cài `FromRequestParts<S>`**, chỉ duy nhất tham số cuối `En` được phép cài `FromRequest<S, M>` với `M` tự do suy luận thành `ViaParts` hoặc `ViaRequest`! Nếu bạn vô tình viết `Json<NewProduct>` đứng trước `Path<u64>`, `rustc` sẽ từ chối ngay lúc biên dịch vì `Json<NewProduct>` không cài `FromRequestParts<S>`!

Hãy theo dõi sơ đồ dấu vết quyền sở hữu **`R / W / O`** (*Aquascope Permission Trace*) của một yêu cầu HTTP đi qua hai tầng bộ trích xuất trong đường ống Axum / `ch61`:

```text
DẤU VẾT QUYỀN SỞ HỮU (R / W / O) TRONG ĐƯỜNG ỐNG BỘ TRÍCH XUẤT AXUM 0.8 / CH61
──────────────────────────────────────────────────────────────────────────────────────────
  req: Request { parts: RequestParts, body: Body }            [ R  W  O ] (Sở hữu đầy đủ)
        │
        ├──► 1. Router::dispatch (Định tuyến & Tính điểm):
        │       Mượn `&req.parts.path`, `&req.parts.method`    [ R  -  - ] (Không chạm Body)
        │       • Ghi kết quả `{id}` vào `req.parts.path_params`
        │       • Đường dẫn khớp nhưng sai Method ──► 405 Method Not Allowed (+ Header Allow)
        │
        ├──► 2. Tầng FromRequestParts (Chạy tuần tự E1..En-1 trên `&mut req.parts` & `&state`):
        │       • `State<CatalogHandle>`: `FromRef::from_ref(state)` -> nhân bản `Arc` (tăng refcount)
        │       • `Path<u64>`: phân tích `id` thành `u64` ──(sai cú pháp)──► 400 Bad Request
        │       • `Query<ProductQuery>`: giải mã URL query ─(sai kiểu)────► 400 Bad Request
        │       • `BearerAdmin`: kiểm tra header Auth ────(thiếu/sai)────► 401 / 403
        │       ▲ Sau bước 2: `req` gốc vẫn còn nguyên quyền sở hữu [ R  W  O ]!
        │         Nếu có bất kỳ Extractor nào ở bước 2 trả `Err(Rejection)`,
        │         handler KHÔNG BAO GIỜ chạy và body mạng thậm chí KHÔNG bị đọc vào RAM!
        │
        └──► 3. Tầng FromRequest (Tham số CUỐI En — TIÊU THỤ `req` bằng Move!):
                • `Json<T>` / `JsonPayload<T>`: `req` bị MOVE   [ -  -  - ] (Hết quyền sở hữu!)
                  ├─ Thiếu `Content-Type: application/json` ───► 415 Unsupported Media Type
                  ├─ Đọc stream vượt `DefaultBodyLimit::max` ──► 413 Payload Too Large
                  ├─ Luồng byte không hợp lệ UTF-8 / hỏng `{:` ─► 400 Bad Request
                  └─ Cú pháp JSON đúng nhưng thiếu/sai kiểu T ─► 422 Unprocessable Content
```

Một lợi ích bảo mật và hiệu năng cực kỳ quan trọng của cơ chế thứ tự này ít khi được nhắc tới: **cơ chế cắt sớm trước khi chạm vào thân dữ liệu (*Pre-Body Short-Circuiting*)**. Ở hình trên, `BearerAdmin` chạy ở tầng `FromRequestParts` *trước* `Json<NewProduct>`. Nếu một kẻ tấn công ẩn danh bắn hàng nghìn yêu cầu `POST` mang theo chuỗi JSON khổng lồ vào một tuyến quản trị được bảo vệ bởi `BearerAdmin`, bộ trích xuất `BearerAdmin` kiểm tra header `Authorization` chỉ vài chục byte, phát hiện thiếu token và từ chối ngay với `401 Unauthorized` **mà không tốn một chu kỳ CPU nào để giải mã JSON hay đọc phần thân**. Tương tự, gắn lớp `.layer(DefaultBodyLimit::max(16 * 1024))` đặt chốt chặn ngay ở bước đệm byte để từ chối sớm gói tin quá khổ bằng mã `413 Payload Too Large` trước khi bộ phân tích JSON cấp phát bộ nhớ trên Heap.

<details><summary><b>Kiểm tra tư duy #1 — Mở xem phân tích</b></summary>

Một lập trình viên viết hai hàm handler Axum 0.8 sau đây trong cùng một dự án:

```rust,ignore
// Hàm A
async fn endpoint_a(
    Json(payload): Json<NewProduct>,
    Path(id): Path<u64>,
    State(catalog): State<CatalogHandle>,
) -> Result<StatusCode, AppError> {
    let _ = (payload, id, catalog);
    Ok(StatusCode::OK)
}

// Hàm B
async fn endpoint_b(
    BearerAdmin: BearerAdmin,
    State(catalog): State<CatalogHandle>,
    Path(id): Path<u64>,
    Json(payload): Json<UpdateProduct>,
) -> Result<Json<Product>, AppError> {
    catalog.update(id, payload).map(Json)
}
```

1. Khi gắn vào `.route("/products/{id}", put(endpoint_a))`, trình biên dịch `rustc` sẽ báo lỗi gì (trước cả khi chạy server), và nguyên nhân nằm ở cặp trait nào?
2. Trong `endpoint_b`, nếu một máy khách gửi yêu cầu **thiếu** header `Authorization` đồng thời thân yêu cầu là chuỗi JSON hỏng cú pháp `{bad_json`, mã trạng thái HTTP trả về là `401 Unauthorized` hay `400 Bad Request`? Giải thích theo thứ tự thực thi của bộ trích xuất.

- **Phân tích**:
  1. `rustc` sẽ từ chối `endpoint_a` bằng lỗi **`E0277`** (bộ trích xuất không thỏa mãn ràng buộc trait `Handler<_, _>`). Nguyên nhân là `Json<NewProduct>` chỉ cài đặt `FromRequest<S, ViaRequest>` (tiêu thụ `Request` bằng *move*), **không** cài đặt `FromRequestParts<S>`. Vì `Handler` chỉ cho phép tham số **cuối cùng** dùng `ViaRequest`, còn tất cả tham số đứng trước (`Json` ở vị trí 1 và `Path` ở vị trí 2) bắt buộc phải cài `FromRequestParts<S>`, `endpoint_a` vi phạm hợp đồng kiểu ngay lúc biên dịch. Cách sửa duy nhất là đưa `Json` xuống vị trí cuối cùng như `endpoint_b`.
  2. Mã trạng thái trả về chắc chắn là **`401 Unauthorized`**. Trong mã sinh ra cho `Handler` của Axum (cũng như `EndpointHandler` trong `ch61`), các bộ trích xuất `FromRequestParts` chạy lần lượt từ trái sang phải (`BearerAdmin` -> `State` -> `Path`) **trước khi** `FromRequest` (`Json<UpdateProduct>`) được chạm tới. Ngay khi `BearerAdmin::from_request_parts` thất bại với `AppError::Unauthorized`, hàm trả về phản hồi `401` ngay lập tức, hoàn toàn bỏ qua bước đọc và phân tích thân JSON lỗi.
</details>

---

### 3. Trạng thái Chia sẻ Đa luồng: `AppState`, `FromRef`, `Arc<RwLock<T>>` & Kiểm soát Phiên bản Lạc quan

Máy chủ web bất đồng bộ Axum xử lý hàng nghìn kết nối song song trên bể luồng công nhân (*work-stealing thread pool*) của Tokio ([Chương 49](./chuong_49.md)). Để mọi handler cùng đọc và ghi chung vào kho dữ liệu, bộ cấu hình hệ thống hay bộ đếm đo lường mà không vi phạm quy tắc sở hữu dữ liệu hay gây tranh chấp bộ nhớ (*Data Race*), Axum yêu cầu trạng thái truyền vào `.with_state(state)` phải thỏa mãn **`Clone + Send + Sync + 'static`**.

Một sai lầm phổ biến của người mới chuyển từ `ch61` cơ bản sang dự án thật là bọc toàn bộ trạng thái trong `Arc<Mutex<AppState>>` (một ổ khóa duy nhất bao trùm cả cấu hình tĩnh lẫn dữ liệu động) hoặc bọc `Arc<AppState>` ở tầng ngoài rồi bắt mọi handler đều phải khai báo `State<Arc<AppState>>` cồng kềnh. Kiến trúc chuẩn mực của Axum 0.8 (áp dụng trong cả `code/ch61/src/main.rs` và `code/ch61_axum/src/main.rs`) dùng **mô hình `AppState` phẳng chứa con trỏ đếm tham chiếu bên trong kết hợp `FromRef`**:

```text
BỐ CỤC BỘ NHỚ STACK / HEAP CỦA `AppState` VÀ `FromRef` TRONG AXUM 0.8
──────────────────────────────────────────────────────────────────────────────────────────
  STACK (Mỗi yêu cầu / Route chỉ `.clone()` nông vài chục byte!)
  ┌─────────────────────────────────────────────────────────────────────┐
  │ AppState                                                            │
  │  ├── catalog: CatalogHandle(Arc ptr ────────┐)   (8 byte, tăng RC)  │
  │  ├── config:  ServiceConfig { token, max }  │    (Clone gọn nhẹ)    │
  │  └── metrics: MetricsHandle(Arc ptr ────┐   │)   (8 byte, tăng RC)  │
  └─────────────────────────────────────────┼───┼───────────────────────┘
                                            │   │
                                            ▼   ▼
  HEAP (Chia sẻ an toàn giữa mọi luồng Tokio)
  ┌───────────────────────────────────┐   ┌───────────────────────────────────────────────┐
  │ RequestMetrics                    │   │ RwLock<CatalogStore>                          │
  │  └─ total_requests: AtomicU64     │   │  ├─ products: BTreeMap<u64, Product>          │
  │     (Không khóa — fetch_add 1ns!) │   │  ├─ sku_index: BTreeMap<String, u64>          │
  └───────────────────────────────────┘   │  └─ next_id: u64                              │
                                          └───────────────────────────────────────────────┘
```

Nhìn vào sơ đồ bộ nhớ trên, ta thu được **bốn lợi thế kỹ thuật rõ rệt**:

1. **Tách tiểu trạng thái qua `FromRef` (*Sub-state Decoupling*)**: Thay vì buộc handler `admin_stats` hay extractor `BearerAdmin` phải phụ thuộc vào toàn bộ `AppState` khổng lồ, ta cài đặt trait `FromRef<AppState>` cho từng thành phần độc lập (`CatalogHandle`, `ServiceConfig`, `MetricsHandle`). Nhờ vậy, hàm `list_products` chỉ cần xin `State(catalog): State<CatalogHandle>`, còn `BearerAdmin` chỉ yêu cầu ràng buộc `ServiceConfig: FromRef<S>` nên có thể tái sử dụng y hệt cho bất kỳ ứng dụng Axum nào khác mà không gắn chặt vào tên kiểu `AppState` cụ thể! Đồng thời, vì `AppState` dùng kiểu bọc cục bộ (`CatalogHandle`, `MetricsHandle`) thay vì `Arc<...>` trực tiếp cho biến trạng thái đích, mọi cài đặt `impl FromRef<AppState> for CatalogHandle` đều tuân thủ 100% **quy tắc mồ côi (*Orphan Rule*)** của Rust (`E0117`).
2. **Dùng `RwLock` thay `Mutex` cho tải trọng đọc nhiều hơn ghi + Tránh bẫy `PoisonError`**: Trong phần lớn API web (như danh mục sản phẩm `GET /products` và `GET /products/{id}`), tỷ lệ đọc thường gấp `10–100` lần tỷ lệ ghi (`POST`/`PUT`/`DELETE`). Sử dụng `std::sync::RwLock` cho phép vô số luồng đọc giữ `RwLockReadGuard` đồng thời với chi phí gần như bằng không, chỉ khóa độc quyền khi có lệnh ghi. Thêm vào đó, thay vì gọi `.lock().unwrap()` dễ gây hoảng loạn dây chuyền nếu một luồng nào đó từng panic trong lúc giữ khóa, lớp lõi `CatalogHandle` dùng `.read().map_err(|_| AppError::Internal(...))` để biến khóa nhiễm độc thành phản hồi `500 Internal Server Error` có kiểm soát.
3. **Kỷ luật khóa ngắn (`Short Critical Section`) và nguyên lý không giữ khóa qua `.await`**: Mọi phương thức của `CatalogHandle` chỉ giữ `RwLockReadGuard` hoặc `RwLockWriteGuard` trong đúng khối `{ ... }` thao tác trên bộ nhớ RAM (tính bằng nano-giây hoặc micro-giây), sao chép DTO `Product` hoặc `Vec<Product>` ra ngoài rồi **nhả khóa ngay lập tức** trước khi trả dữ liệu cho tầng tuần tự hóa JSON hay bất kỳ lệnh `.await` I/O nào. Trong hệ thống sản xuất dùng cơ sở dữ liệu thật như PostgreSQL (`sqlx::PgPool`), bản thân *connection pool* đã đóng vai trò trạng thái chia sẻ an toàn đa luồng, giao phó việc kiểm soát đồng thời cho cơ chế MVCC của động cơ cơ sở dữ liệu ([Chương 35](./chuong_35.md)).
4. **Tính nguyên tử đa chỉ mục & Kiểm soát phiên bản lạc quan (*Optimistic Concurrency Control — `409 Conflict`*)**: Khi hai yêu cầu tạo sản phẩm cùng lúc với cùng mã `SKU`, hoặc hai quản trị viên cùng sửa sản phẩm `#1`, việc kiểm tra tồn tại rồi mới khóa để ghi là một lỗi kinh điển (*Time-of-Check to Time-of-Use — TOCTOU*). Do cả `products`, `sku_index` lẫn `next_id` đều nằm bên trong **cùng một `RwLock<CatalogStore>`**, mọi phép kiểm tra trùng `sku`, cấp `id` mới và chèn bản ghi diễn ra trọn vẹn trong một vùng găng nguyên tử duy nhất. Tương tự, trường `version: u64` kết hợp `expected_version: Option<u64>` trong `PUT /products/{id}` ngăn chặn triệt để lỗi ghi đè mất dữ liệu (*Lost Update*): nếu phiên bản trên máy chủ đã tăng lên `2` trong lúc quản trị viên B vẫn đang sửa bản nháp phiên bản `1`, yêu cầu `PUT` mang `expected_version: 1` sẽ bị từ chối ngay với **`409 Conflict`**.

<details><summary><b>Kiểm tra tư duy #2 — Mở xem phân tích</b></summary>

Quan sát đoạn mã cài đặt trạng thái và một handler Axum bất đồng bộ dưới đây:

```rust,ignore
use axum::extract::FromRef;
use std::sync::{Arc, RwLock};

#[derive(Clone)]
pub struct BigState {
    pub db: Arc<RwLock<Vec<String>>>,
}

// Đoạn (A): Cài FromRef giữa hai kiểu ngoại lai (Arc)
impl FromRef<Arc<BigState>> for Arc<RwLock<Vec<String>>> {
    fn from_ref(input: &Arc<BigState>) -> Self {
        input.db.clone()
    }
}

// Đoạn (B): Handler giữ RwLockWriteGuard xuyên qua điểm `.await`
async fn add_and_notify(State(state): State<Arc<BigState>>) -> String {
    let mut guard = state.db.write().unwrap();
    guard.push("item".into());
    send_webhook_http("item").await; // lời gọi mạng bất đồng bộ
    format!("count={}", guard.len())
}
```

1. Vì sao đoạn (A) bị trình biên dịch `rustc` từ chối ngay bằng lỗi `E0117` (vi phạm quy tắc mồ côi), và cách sửa chuẩn là gì?
2. Đoạn (B) vi phạm quy tắc bất đồng bộ nào khiến Axum từ chối hoặc làm treo dịch vụ, và chỉ cần đổi vị trí hai dòng nào để sửa dứt điểm?

- **Phân tích**:
  1. Trong đoạn (A), trait `FromRef` đến từ crate ngoài `axum`, còn cả kiểu đích `Arc<RwLock<Vec<String>>>` lẫn kiểu nguồn `Arc<BigState>` đều bị bọc bên ngoài bởi kiểu ngoại lai `std::sync::Arc` (trong Rust, `Arc` **không** phải kiểu nền tảng *fundamental type* như `&T` hay `Box<T>`). Theo quy tắc mồ côi (RFC 2451), một crate không được cài một trait ngoại lai cho một kiểu ngoại lai trừ khi có kiểu cục bộ lộ trần (*uncovered local type*). Cách sửa chuẩn là bỏ lớp `Arc` bọc ngoài `BigState` (bản thân `BigState` đã chứa `Arc` bên trong và `#[derive(Clone)]` rẻ) và dùng kiểu bọc cục bộ `struct DbHandle(pub Arc<RwLock<Vec<String>>>);` — khi đó `impl FromRef<BigState> for DbHandle` hợp lệ 100%.
  2. Trong đoạn (B), `guard` (`std::sync::RwLockWriteGuard`) vẫn còn sống vượt qua điểm `.await` của `send_webhook_http`. Vì `RwLockWriteGuard` **không triển khai `Send`**, máy trạng thái `Future` sinh ra bởi `async fn` cũng mất tính `Send` nên không thể gắn vào `Router` đa luồng của Tokio (`E0277: future cannot be sent between threads safely`). Ngay cả khi chạy trên runtime đơn luồng, giữ khóa ghi độc quyền trong suốt thời gian chờ mạng (`10–100 ms`) sẽ chặn đứng mọi yêu cầu đọc/ghi khác. Cách sửa: giới hạn khóa trong một khối `{ let mut guard = state.db.write().unwrap(); guard.push(...); guard.len() }` để nhả `guard` **trước** khi gọi `send_webhook_http(...).await`.
</details>

---

### 4. Xử lý lỗi Ngữ nghĩa (`IntoResponse`), Ranh giới Mã HTTP & Middleware Kiểu Củ hành

Trong giao tiếp Web API, mã trạng thái HTTP không phải con số trang trí: đó là **tín hiệu điều khiển luồng máy** cho trình duyệt, thư viện thử lại (*retry client*), CDN và bộ cân bằng tải. Một máy chủ trả `500` cho dữ liệu sai khiến bộ cân bằng tải hiểu nhầm rằng cụm máy chủ đang hỏng và tự động rút máy chủ đó khỏi danh sách phục vụ; ngược lại, trả `200 OK` kèm chuỗi `"error"` bên trong JSON khiến hệ thống giám sát tưởng dịch vụ vẫn hoàn toàn khỏe mạnh.

Axum giải quyết bài toán chuyển đổi lỗi một cách thanh lịch thông qua trait **`IntoResponse`** và kiểu tổng **`enum AppError`** (tư duy lập trình kiểu đại số ở [Chương 10](./chuong_10.md) và phép biến đổi *Bifunctor* của `Result` ở [Chương 19](./chuong_19.md)): hàm handler chỉ việc trả về `Result<Json<Product>, AppError>`, sử dụng toán tử `?` để lan truyền lỗi nghiệp vụ từ `CatalogHandle` ra ngoài, rồi Axum tự động gọi `AppError::into_response` để đóng gói thành cặp `(StatusCode, Json<ErrorEnvelope>)` đồng nhất trên mọi tuyến.

Bảng đối chiếu chuẩn mực các mã trạng thái trong hệ thống Backend Web:

| Mã HTTP | Tình huống phát sinh thực tế | Tầng chịu trách nhiệm | Ý nghĩa vận hành & Phản hồi chuẩn |
|---|---|---|---|
| **200 OK** | Lấy chi tiết, danh sách, cập nhật `PUT`/`PATCH` thành công | Handler + Core | Trả kèm JSON dữ liệu; `HEAD` trả rỗng thân |
| **201 Created** | Tạo tài nguyên mới `POST /products` thành công | Handler | Trả bản ghi vừa tạo + header `Location: /products/{id}` |
| **204 No Content** | Xóa tài nguyên `DELETE /products/{id}` thành công | Handler | Thân phản hồi rỗng hoàn toàn (`Body::empty()`) |
| **400 Bad Request** | `{id}` không phải số, `?min_price=abc`, `min_price > max_price`, JSON hỏng cú pháp `{:` | `Path`/`Query`/`Json` hoặc logic biên | Lỗi cú pháp ở tầng giao thức/định dạng; máy khách không nên tự ý thử lại y nguyên |
| **401 Unauthorized** | Thiếu header `Authorization` hoặc sai định dạng `Bearer ...` | `BearerAdmin` (`FromRequestParts`) | Danh tính chưa được xác thực; máy khách cần đăng nhập/cấp lại token |
| **403 Forbidden** | Đã gửi `Bearer <token>` nhưng token sai hoặc thiếu quyền | `BearerAdmin` / kiểm tra chủ sở hữu ([Chương 57](./chuong_57.md)) | Từ chối phân quyền; so sánh token bằng hàm **hằng thời gian** chống kênh kề |
| **404 Not Found** | Tuyến đường dẫn không tồn tại (`.fallback`) hoặc ID không có trong kho | `Router` / `CatalogHandle` | Đóng gói đồng nhất `{"error":"NOT_FOUND",...}` |
| **405 Method Not Allowed** | Đường dẫn hợp lệ nhưng sai phương thức HTTP (vd `POST /products/1`) | `Router` | Bắt buộc trả kèm header `Allow` liệt kê các phương thức hợp lệ |
| **409 Conflict** | Trùng `SKU` đã có, hoặc `expected_version` cũ hơn phiên bản hiện tại | `CatalogHandle` | Xung đột trạng thái hiện hành của tài nguyên; gợi ý client tải lại bản mới |
| **413 Payload Too Large** | Độ dài thân yêu cầu vượt quá `DefaultBodyLimit::max(...)` | `DefaultBodyLimit` Layer + `Json` | Cắt sớm luồng byte trước khi gây phình RAM/OOM |
| **415 Unsupported Media Type** | Gửi JSON nhưng thiếu hoặc sai `Content-Type: application/json` | `Json<T>` / `JsonPayload<T>` | Từ chối tức thì trước khi phân tích thân |
| **422 Unprocessable Content** | JSON đúng cú pháp nhưng sai kiểu trường (`"price":"abc"`), thiếu trường, hoặc tên rỗng/giá `0` | `Json<T>` (`serde`) / `validate_product_fields` | Định dạng JSON hợp lệ nhưng ngữ nghĩa dữ liệu vi phạm lược đồ hoặc quy tắc nghiệp vụ |
| **500 Internal Server Error** | Lỗi nội bộ phía máy chủ (vd `RwLock` nhiễm độc, lỗi kết nối DB) | `CatalogHandle` / Infrastructure | Không làm lộ chi tiết nhạy cảm nội bộ ra thông điệp công khai |

#### Phần mềm Trung gian Củ hành: `Router::layer` vs `Router::route_layer`

Trong Axum (dựa trên mô hình dịch vụ `tower::Layer` ở [Chương 51](./chuong_51.md) và mẫu *Decorator* hàm bậc cao ở [Chương 17](./chuong_17.md)), các phần mềm trung gian (*middleware*) bọc quanh router giống các lớp vỏ củ hành: yêu cầu đi từ **lớp ngoài cùng vào trong**, còn phản hồi đi ngược từ **trong ra ngoài**.

Có một điểm tinh tế cực kỳ dễ nhầm trong Axum 0.8 khi gắn nhiều `.layer(...)` lên `Router`:
- Nếu bạn viết `router.layer(A).layer(B)`, thì **`B` bọc bên ngoài `A`**: khi yêu cầu đến, **`B` chạy trước `A`**; khi handler trả phản hồi ra, `A` xử lý trước rồi mới qua `B`.
- **`Router::layer(...)`** áp dụng cho **toàn bộ mọi yêu cầu đi vào router**, bao gồm cả các phản hồi `404` từ `.fallback(...)` và `405 Method Not Allowed`. Do đó, các lớp hạ tầng như `request_metrics_and_id` (đếm tổng lưu lượng, gắn header `x-request-id` để truy vết sự cố) hoặc `DefaultBodyLimit::max(...)` nên gắn bằng `.layer(...)`.
- **`Router::route_layer(...)`** chỉ chạy khi yêu cầu **đã khớp một tuyến hợp lệ**, bỏ qua các đường dẫn `404`. Điều này rất hữu ích cho các lớp kiểm tra xác thực hoặc đo đạc riêng từng tuyến mà bạn không muốn tiêu tốn công sức trên hàng nghìn yêu cầu dò quét đường dẫn rác `404` từ bot bên ngoài.

<details><summary><b>Kiểm tra tư duy #3 — Mở xem phân tích</b></summary>

Một đội phát triển cấu hình chuỗi middleware và hàm xác thực token cho dịch vụ Axum 0.8 như sau:

```rust,ignore
let app = Router::new()
    .route("/products", get(list_products))
    .fallback(not_found_fallback)
    .route_layer(middleware::from_fn(inject_request_id))
    .layer(middleware::from_fn(require_admin_header));
```

Và bên trong `BearerAdmin`, họ kiểm tra token bằng biểu thức `token == cfg.admin_token`.

1. Nếu một máy khách gửi yêu cầu hợp lệ tới `/does-not-exist` (không tồn tại) mà **không** mang header admin, phản hồi cuối cùng có mã trạng thái bao nhiêu (`401` hay `404`) và có header `x-request-id` hay không?
2. Tại sao so sánh chuỗi bí mật bằng `token == cfg.admin_token` trong hệ thống xác thực nhạy cảm lại kém an toàn hơn `constant_time_eq(token.as_bytes(), cfg.admin_token.as_bytes())` (đã học ở [Chương 57](./chuong_57.md))?

- **Phân tích**:
  1. Phản hồi trả về là **`401 Unauthorized`** và **KHÔNG có** header `x-request-id`. Lý do: `.layer(require_admin_header)` nằm **bên ngoài** cả `.route_layer(inject_request_id)` lẫn `.fallback(not_found_fallback)`. Yêu cầu bị `require_admin_header` chặn ngay ở vòng ngoài bằng `401` trước khi đi vào router, nên `inject_request_id` (vốn chỉ gắn bằng `route_layer` cho các tuyến khớp) không bao giờ được thực thi. Trong thực tế, lớp gắn `x-request-id` phải luôn đặt ở **ngoài cùng** bằng `.layer(...)` để mọi phản hồi lỗi (`401`, `404`, `405`, `413`) đều mang mã truy vết!
  2. Phép so sánh `==` chuẩn trên chuỗi/mảng byte trong Rust **dừng ngay ở byte khác biệt đầu tiên (*short-circuit*)**. Điều này mở ra lỗ hổng **tấn công kênh kề theo thời gian (*Timing Attack*)**: kẻ tấn công có thể đo sự chênh lệch thời gian phản hồi cỡ nano-giây/micro-giây để đoán đúng từng ký tự đầu của token bí mật. Hàm `constant_time_eq` duyệt trọn độ dài chuỗi bằng phép `XOR` tích lũy (`diff |= x ^ y`) không rẽ nhánh theo từng byte, triệt tiêu rò rỉ thông tin qua thời gian xử lý.
</details>

---

### 5. Kiến trúc "Lõi Thuần túy – Vỏ Mệnh lệnh" & Kiểm thử Tích hợp Không Mở Cổng (`oneshot`)

Khi hệ thống backend lớn dần lên hàng chục *endpoint*, cách bạn tổ chức ranh giới giữa **lõi nghiệp vụ** và **lớp khung web Axum** quyết định trực tiếp tốc độ phát triển lẫn độ tin cậy của bộ kiểm thử ([Chương 55](./chuong_55.md)):

- **Lõi Thuần túy (`CatalogHandle` & `validate_product_fields`)**: Hoàn toàn là các phương thức đồng bộ, không nhập khẩu bất kỳ kiểu dữ liệu HTTP nào (`StatusCode`, `HeaderMap`, `Json`, `Path`, `Parts`). Toàn bộ quy tắc bất biến (chuẩn hóa `SKU` chữ hoa, kiểm tra độ dài tên, giới hạn giá, phát hiện trùng `SKU`, tăng `version` nguyên tử, lọc dải giá `min_price <= max_price`) sống ở đây và trả về `Result<Product, AppError>`.
- **Vỏ Mệnh lệnh (`ch61_axum` handlers & router)**: Mỗi handler chỉ dài đúng `3–6` dòng: nhận các tham số đã được Axum trích xuất sạch sẽ (`State`, `Path`, `Query`, `BearerAdmin`, `Json`), chuyển tiếp xuống `CatalogHandle`, rồi trả về `Result<..., AppError>` để `IntoResponse` tự biến thành gói HTTP.

Với kiến trúc hai lớp này, bạn kiểm thử dịch vụ ở **hai tầng hoàn toàn không mở cổng TCP**:
1. **Kiểm thử đơn vị tốc độ cao trên Lõi (`ch61` / `CatalogHandle`)**: Kiểm tra hàng trăm tổ hợp biên dữ liệu, cạnh tranh đa luồng qua `std::thread::spawn` mà không cần khởi tạo async runtime hay giả lập HTTP header.
2. **Kiểm thử tích hợp toàn tuyến qua `tower::ServiceExt::oneshot` (`ch61_axum`)**: Vì bản thân `axum::Router` triển khai trait `tower::Service<Request<Body>>`, bạn có thể dựng một `http::Request` giả ngay trong RAM, gọi `app.clone().oneshot(req).await` và nhận lại trọn vẹn `Response` thật đi qua đầy đủ middleware, định tuyến, `DefaultBodyLimit`, `Path`/`Query`/`Json`/`BearerAdmin` extractors và `IntoResponse`. Toàn bộ `22` bài kiểm thử tích hợp HTTP của `ch61_axum` chạy xong chỉ trong vài mili-giây mà không bao giờ tranh giành cổng `3000` trên máy chủ CI!

---

### So sánh Kiến trúc Backend Web giữa các Hệ sinh thái

| Tiêu chí kỹ nghệ | C / C++ (`Boost.Beast` / `Drogon`) | Python / JS / Go (`FastAPI` / `Express` / `Gin`) | Rust 2024 (`Axum 0.8` + `Tokio`) |
|---|---|---|---|
| **Trích xuất & Hợp đồng kiểu** | Thường đọc chuỗi thô từ parser, tự ép kiểu thủ công dễ tràn/lỗi | Python/JS dựa vào kiểm tra runtime (Pydantic/Zod); Go dùng `struct` tag + `reflect` | **Kiểm tra lúc biên dịch** qua `FromRequestParts` & `FromRequest`; sai thứ tự là lỗi `E0277` |
| **Quản lý thân yêu cầu (`Body`)** | Tự quản lý bộ đệm vòng / lifetime phức tạp; dễ dính UAF nếu giữ con trỏ sau khi giải phóng | Thân yêu cầu thường cho phép đọc lại hoặc phụ thuộc middleware buffer ngầm | **Di chuyển sở hữu một lần (*Move*)**; bắt buộc đứng cuối chữ ký handler; giới hạn `DefaultBodyLimit` |
| **An toàn đồng thời trạng thái** | Phải tự kỷ luật `std::shared_mutex`, dễ dính *data race* im lặng (UB) khi quên khóa | Python bị giới hạn GIL; JS đơn luồng; Go cho phép *data race* runtime nếu quên `sync.RWMutex` | **`Send + Sync` bắt buộc ở compile-time**; `rustc` chặn `Rc`/`RefCell` và `!Send` guard qua `.await` |
| **Định tuyến & Phân phối** | Tùy thư viện, thường dùng callback hoặc bảng băm | Express quét mảng tuần tự $O(R)$; Gin/Fiber dùng Radix Tree | **`matchit` Compressed Radix Tree** $O(k)$; phát hiện xung đột lúc dựng router; tự động `HEAD` & `405 Allow` |
| **Kiểm thử tích hợp (Integration)** | Khó giả lập nếu gắn chặt với socket ASIO | FastAPI/Express dùng `TestClient`/`supertest`; Go dùng `httptest.NewRecorder` | **`tower::ServiceExt::oneshot`**: chạy toàn bộ Router + Middleware + Extractor trong RAM không mở cổng |

---

### Chuẩn mực *Effective Rust 2024*: Đối mẫu (`❌`) vs Thực hành Chuẩn (`✅`)

1. **Đặt bộ trích xuất tiêu thụ thân (`Json<T>`, `String`, `Bytes`) lên trước `Path` / `State` / `HeaderMap`**:
   - ❌ **Đối mẫu**: Khai báo `async fn update(Json(body): Json<UpdateProduct>, Path(id): Path<u64>)`. Vì `Json` di chuyển mất toàn bộ `Request` trước khi `Path` kịp đọc phần đầu `Parts`, `rustc` từ chối toàn bộ chữ ký hàm với thông báo `Handler` không được cài đặt.
   - ✅ **Chuẩn mực**: Luôn đặt toàn bộ bộ trích xuất chỉ đọc phần đầu (`State`, `Path`, `Query`, `BearerAdmin`) ở phía trước, và đặt **duy nhất một** bộ trích xuất `FromRequest` (`Json<T>`) ở vị trí cuối cùng.

2. **Đặt tên cấu trúc trạng thái là `State` trong mô-đun có `use axum::extract::State`**:
   - ❌ **Đối mẫu**: Viết `use axum::extract::State;` ở đầu tệp rồi khai báo `pub struct State { ... }`. Hai định danh trùng nhau trong cùng không gian tên kiểu (*Type Namespace*) lập tức sinh lỗi biên dịch `E0255`.
   - ✅ **Chuẩn mực**: Đặt tên tường minh là `AppState` (chứa các tiểu trạng thái như `CatalogHandle`, `ServiceConfig`, `MetricsHandle`), hoặc tạo các kiểu bọc cục bộ và cài đặt `FromRef<AppState>` để handler chỉ trích xuất đúng phần dữ liệu mình cần.

3. **Giữ `MutexGuard` / `RwLockGuard` thoát ra khỏi hàm hoặc vượt qua điểm `.await`**:
   - ❌ **Đối mẫu**: Viết `store.lock().unwrap().get(&id)` làm giá trị trả về (gây lỗi `E0515` do tham chiếu sống lâu hơn khóa tạm), hoặc giữ `let guard = state.lock().unwrap(); db_query().await;` làm máy trạng thái `Future` mất tính `Send` và chặn luồng Tokio.
   - ✅ **Chuẩn mực**: Mở khóa trong một khối `{ ... }` hẹp, nhân bản (`.cloned()`) bản ghi hoặc tính toán kết quả ngay trên RAM, thả khóa dứt điểm rồi mới thực hiện tuần tự hóa JSON hay bất kỳ lệnh `.await` nào.

4. **Trả về `500` hoặc `.unwrap()` cho lỗi đầu vào từ máy khách và bỏ quên giới hạn thân yêu cầu**:
   - ❌ **Đối mẫu**: Dùng `.unwrap()` khi phân tích chuỗi ID hoặc JSON, hoặc không cài `DefaultBodyLimit`, khiến máy chủ hoảng loạn sập tiến trình hoặc cạn RAM khi nhận yêu cầu rác từ mạng.
   - ✅ **Chuẩn mực**: Định nghĩa `enum AppError` cài `IntoResponse` để ánh xạ tường minh từng nhóm lỗi (`400`, `401`, `403`, `404`, `405`, `409`, `413`, `415`, `422`, `500`) sang JSON đồng nhất, kết hợp `.layer(DefaultBodyLimit::max(...))`.

5. **Kiểm thử Axum bằng cách khởi chạy `TcpListener` trên cổng cố định `127.0.0.1:3000`**:
   - ❌ **Đối mẫu**: Mỗi bài test mở một server thật trên cổng `3000` và dùng HTTP client thật gọi vào, khiến `cargo test` chạy song song bị lỗi `Address already in use` và phụ thuộc thời gian chờ mạng.
   - ✅ **Chuẩn mực**: Tách toàn bộ logic nghiệp vụ sang các phương thức đồng bộ thuần trên `CatalogHandle` để kiểm thử đơn vị, và dùng `tower::ServiceExt::oneshot` gửi `http::Request` giả trực tiếp vào `Router` trong RAM ở tầng kiểm thử tích hợp.

---

## Mã nguồn minh họa & Thí nghiệm từng bước (Progressive Rust Labs)

Để nắm chắc từng bánh răng bên trong Axum 0.8 trước khi đọc toàn bộ hai crate `ch61` và `ch61_axum`, hãy tự chạy **5 thí nghiệm độc lập bằng Rust 2024 thuần thư viện chuẩn (`std`)** dưới đây. Mỗi thí nghiệm bóc tách một cơ chế cốt lõi và biên dịch trực tiếp được với `rustc --edition 2024`.

### Thí nghiệm 1: Định tuyến Ưu tiên Độ đặc hiệu (`Static > {id} > {*rest}`) & Phân biệt `404` / `405` (`Allow`)

Thí nghiệm này chứng minh cách một bộ định tuyến giải quyết xung đột thứ tự đăng ký bằng điểm đặc hiệu từng phân đoạn, tự động phục vụ `HEAD` từ `GET`, và sinh header `Allow` khi gặp phương thức không được hỗ trợ (`405`).

```rust
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Method { Get, Head, Post, Delete }

impl Method {
    fn as_str(self) -> &'static str {
        match self { Self::Get => "GET", Self::Head => "HEAD", Self::Post => "POST", Self::Delete => "DELETE" }
    }
}

#[derive(Debug, Clone)]
enum Seg { Static(&'static str), Param(&'static str), Wildcard(&'static str) }

fn match_pat(pat: &[Seg], actual: &[&str]) -> Option<(Vec<u8>, BTreeMap<String, String>)> {
    let mut score = Vec::new();
    let mut params = BTreeMap::new();
    for (i, seg) in pat.iter().enumerate() {
        match seg {
            Seg::Static(s) if actual.get(i) == Some(s) => score.push(3),
            Seg::Param(name) if i < actual.len() => {
                params.insert((*name).into(), actual[i].into());
                score.push(2);
            }
            Seg::Wildcard(name) if i < actual.len() => {
                params.insert((*name).into(), actual[i..].join("/"));
                score.push(1);
                return Some((score, params));
            }
            _ => return None,
        }
    }
    (actual.len() == pat.len()).then_some((score, params))
}

fn dispatch(routes: &[(&[Seg], Method, &'static str)], method: Method, path: &str) -> (u16, String, Option<String>) {
    let segs: Vec<&str> = path.trim_matches('/').split('/').filter(|s| !s.is_empty()).collect();
    let mut best_score: Option<Vec<u8>> = None;
    let mut matched_methods: BTreeMap<Method, &'static str> = BTreeMap::new();
    let mut best_params = BTreeMap::new();

    for (pat, m, tag) in routes {
        if let Some((score, params)) = match_pat(pat, &segs) {
            let cmp = best_score.as_ref().map(|b| score.cmp(b));
            match cmp {
                None | Some(std::cmp::Ordering::Greater) => {
                    best_score = Some(score);
                    matched_methods.clear();
                    matched_methods.insert(*m, *tag);
                    best_params = params;
                }
                Some(std::cmp::Ordering::Equal) => {
                    matched_methods.insert(*m, *tag);
                }
                Some(std::cmp::Ordering::Less) => {}
            }
        }
    }

    if matched_methods.is_empty() {
        return (404, "NOT_FOUND".into(), None);
    }
    if let Some(tag) = matched_methods.get(&method) {
        return (200, format!("{tag} params={best_params:?}"), None);
    }
    if method == Method::Head && matched_methods.contains_key(&Method::Get) {
        return (200, String::new(), None); // HEAD tự động mượn GET và cắt thân
    }
    let mut allow: BTreeSet<&'static str> = matched_methods.keys().map(|m| m.as_str()).collect();
    if matched_methods.contains_key(&Method::Get) {
        allow.insert("HEAD");
    }
    (405, "METHOD_NOT_ALLOWED".into(), Some(allow.into_iter().collect::<Vec<_>>().join(",")))
}

fn main() {
    // Cố tình đăng ký `{id}` TRƯỚC `featured` để kiểm tra tính bất biến thứ tự!
    let routes: Vec<(&[Seg], Method, &'static str)> = vec![
        (&[Seg::Static("products"), Seg::Param("id")], Method::Get, "get_by_id"),
        (&[Seg::Static("products"), Seg::Param("id")], Method::Delete, "delete_by_id"),
        (&[Seg::Static("products"), Seg::Static("featured")], Method::Get, "featured_static"),
        (&[Seg::Static("files"), Seg::Wildcard("rest")], Method::Get, "static_file"),
    ];

    let (st, body, _) = dispatch(&routes, Method::Get, "/products/featured");
    assert_eq!(st, 200);
    assert!(body.starts_with("featured_static"));

    let (st_head, body_head, _) = dispatch(&routes, Method::Head, "/products/42");
    assert_eq!((st_head, body_head.as_str()), (200, ""));

    let (st_405, _, allow) = dispatch(&routes, Method::Post, "/products/42");
    assert_eq!(st_405, 405);
    assert_eq!(allow.as_deref(), Some("DELETE,GET,HEAD"));

    let (st_wild, body_wild, _) = dispatch(&routes, Method::Get, "/files/js/app/main.js");
    assert_eq!(st_wild, 200);
    assert!(body_wild.contains("js/app/main.js"));
    println!("Thí nghiệm 1 OK: Static > Param > Wildcard, HEAD -> 200 rỗng, 405 Allow={allow:?}");
}
```

### Thí nghiệm 2: Cơ chế Hai Trait `FromRequestParts` vs `FromRequest` (`ViaParts` / `ViaRequest`)

Thí nghiệm này tái hiện đúng kỹ thuật đánh dấu `ViaParts` và `ViaRequest` giúp Axum cho phép mọi hoán vị của `State` và `Path` ở đầu danh sách, đồng thời ép `JsonPayload` (tiêu thụ `RawReq` bằng *move*) phải đứng ở cuối cùng ngay lúc biên dịch.

```rust
struct ViaParts;
struct ViaRequest;

struct RawReq { id: String, body: String }
struct AppCfg { prefix: &'static str }

trait FromReqParts<S>: Sized {
    fn from_parts(req: &RawReq, state: &S) -> Result<Self, u16>;
}

trait FromReq<S, M = ViaRequest>: Sized {
    fn from_req(req: RawReq, state: &S) -> Result<Self, u16>;
}

impl<S, T: FromReqParts<S>> FromReq<S, ViaParts> for T {
    fn from_req(req: RawReq, state: &S) -> Result<Self, u16> {
        T::from_parts(&req, state)
    }
}

struct ExtractId(u64);
impl<S> FromReqParts<S> for ExtractId {
    fn from_parts(req: &RawReq, _state: &S) -> Result<Self, u16> {
        req.id.parse::<u64>().map(Self).map_err(|_| 400)
    }
}

struct ExtractPrefix(&'static str);
impl FromReqParts<AppCfg> for ExtractPrefix {
    fn from_parts(_req: &RawReq, state: &AppCfg) -> Result<Self, u16> {
        Ok(Self(state.prefix))
    }
}

struct ConsumeBody(String);
// Chỉ cài `FromReq<S, ViaRequest>` (KHÔNG cài `FromReqParts`), nên BẮT BUỘC đứng cuối!
impl<S> FromReq<S, ViaRequest> for ConsumeBody {
    fn from_req(req: RawReq, _state: &S) -> Result<Self, u16> {
        if req.body.is_empty() { Err(422) } else { Ok(Self(req.body)) }
    }
}

trait MiniHandler<T, S> {
    fn invoke(&self, req: RawReq, state: &S) -> (u16, String);
}

impl<F, S, M, E1, E2> MiniHandler<(M, E1, E2), S> for F
where
    F: Fn(E1, E2) -> String,
    E1: FromReqParts<S>,
    E2: FromReq<S, M>,
{
    fn invoke(&self, req: RawReq, state: &S) -> (u16, String) {
        let e1 = match E1::from_parts(&req, state) { Ok(v) => v, Err(c) => return (c, "parts err".into()) };
        match E2::from_req(req, state) {
            Ok(e2) => (200, (self)(e1, e2)),
            Err(c) => (c, "body err".into()),
        }
    }
}

fn call_endpoint<H: MiniHandler<T, AppCfg>, T>(h: H, req: RawReq, cfg: &AppCfg) -> (u16, String) {
    h.invoke(req, cfg)
}

fn main() {
    let cfg = AppCfg { prefix: "prod" };
    // Hợp lệ 1: cả hai đều là FromRequestParts (E2 tự khớp ViaParts)
    let h_parts = |ExtractPrefix(p): ExtractPrefix, ExtractId(id): ExtractId| format!("{p}#{id}");
    assert_eq!(call_endpoint(h_parts, RawReq { id: "7".into(), body: "".into() }, &cfg), (200, "prod#7".into()));

    // Hợp lệ 2: ExtractId (FromRequestParts) trước, ConsumeBody (FromRequest) cuối cùng
    let h_body = |ExtractId(id): ExtractId, ConsumeBody(b): ConsumeBody| format!("{id}:{b}");
    assert_eq!(call_endpoint(h_body, RawReq { id: "9".into(), body: "ok".into() }, &cfg), (200, "9:ok".into()));
    assert_eq!(call_endpoint(h_body, RawReq { id: "abc".into(), body: "".into() }, &cfg).0, 400);

    // Chú ý: nếu đảo `(ConsumeBody, ExtractId)` thì rustc từ chối NGAY lúc biên dịch với E0277!
    println!("Thí nghiệm 2 OK: ViaParts/ViaRequest bảo toàn thứ tự extractor lúc biên dịch.");
}
```

### Thí nghiệm 3: Bộ Phân tích Đầu vào "Phân tích, Đừng Xác thực" (`415` / `413` / `400` / `422`)

Thí nghiệm này minh họa nguyên tắc [Chương 20](./chuong_20.md) ở tầng biên HTTP: tách rạch ròi bốn lớp kiểm tra từ rẻ đến đắt (`Content-Type` -> `DefaultBodyLimit` -> cú pháp chuỗi -> lược đồ kiểu và miền giá trị), bảo đảm lõi nghiệp vụ chỉ nhận giá trị `ValidatedItem` hợp lệ.

```rust
#[derive(Debug, PartialEq, Eq)]
struct ValidatedItem {
    sku: String,
    price: u64,
}

#[derive(Debug, PartialEq, Eq)]
enum ExtractRejection {
    UnsupportedMediaType, // 415
    PayloadTooLarge,      // 413
    BadSyntax,            // 400
    Unprocessable(&'static str), // 422
}

fn parse_item_request(content_type: Option<&str>, body: &[u8], max_bytes: usize) -> Result<ValidatedItem, ExtractRejection> {
    let ct = content_type.unwrap_or("").to_ascii_lowercase();
    if ct != "application/json" && !ct.starts_with("application/json;") {
        return Err(ExtractRejection::UnsupportedMediaType);
    }
    if body.len() > max_bytes {
        return Err(ExtractRejection::PayloadTooLarge);
    }
    let text = std::str::from_utf8(body).map_err(|_| ExtractRejection::BadSyntax)?.trim();
    let inner = text.strip_prefix('{').and_then(|s| s.strip_suffix('}')).ok_or(ExtractRejection::BadSyntax)?;

    let mut sku: Option<String> = None;
    let mut price_raw: Option<&str> = None;
    for pair in inner.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let (k, v) = pair.split_once(':').ok_or(ExtractRejection::BadSyntax)?;
        let key = k.trim().strip_prefix('"').and_then(|s| s.strip_suffix('"')).ok_or(ExtractRejection::BadSyntax)?;
        let val = v.trim();
        match key {
            "sku" => {
                let s = val.strip_prefix('"').and_then(|x| x.strip_suffix('"'))
                    .ok_or(ExtractRejection::Unprocessable("sku phải là chuỗi"))?;
                sku = Some(s.trim().to_ascii_uppercase());
            }
            "price" => price_raw = Some(val),
            _ => {}
        }
    }
    let sku = sku.filter(|s| !s.is_empty()).ok_or(ExtractRejection::Unprocessable("thiếu hoặc rỗng sku"))?;
    let price = price_raw
        .ok_or(ExtractRejection::Unprocessable("thiếu price"))?
        .parse::<u64>()
        .map_err(|_| ExtractRejection::Unprocessable("price phải là số nguyên dương"))?;
    if price == 0 {
        return Err(ExtractRejection::Unprocessable("price phải > 0"));
    }
    Ok(ValidatedItem { sku, price })
}

fn main() {
    assert_eq!(parse_item_request(None, b"{}", 128), Err(ExtractRejection::UnsupportedMediaType));
    assert_eq!(parse_item_request(Some("application/json"), &[b'a'; 200], 128), Err(ExtractRejection::PayloadTooLarge));
    assert_eq!(parse_item_request(Some("application/json"), b"{broken:", 128), Err(ExtractRejection::BadSyntax));
    assert_eq!(
        parse_item_request(Some("application/json"), br#"{"sku":"kb-1","price":"free"}"#, 128),
        Err(ExtractRejection::Unprocessable("price phải là số nguyên dương"))
    );
    let ok = parse_item_request(Some("application/json; charset=utf-8"), br#"{"sku":"kb-1","price":500}"#, 128).unwrap();
    assert_eq!(ok, ValidatedItem { sku: "KB-1".into(), price: 500 });
    println!("Thí nghiệm 3 OK: Đã phân tách chính xác 415 / 413 / 400 / 422 -> {ok:?}");
}
```

### Thí nghiệm 4: Chia sẻ Trạng thái Đa luồng (`Arc<RwLock<...>>`, `FromRef` & Xung đột Phiên bản `409`)

Thí nghiệm này mô phỏng nhiều luồng công nhân cập nhật đồng thời vào kho chung dùng chung `AppState`, tách tiểu trạng thái bằng `FromRef`, thả khóa ngay sau mỗi vùng găng ngắn, và bắt được xung đột phiên bản lạc quan `409 Conflict`.

```rust
use std::collections::BTreeMap;
use std::sync::{Arc, RwLock};

trait MiniFromRef<T> { fn from_ref(src: &T) -> Self; }

#[derive(Clone, Default)]
struct StoreHandle(Arc<RwLock<BTreeMap<u64, (String, u64)>>>);

#[derive(Clone)]
struct CounterLimit { max_items: usize }

#[derive(Clone)]
struct SharedApp { store: StoreHandle, limit: CounterLimit }

impl MiniFromRef<SharedApp> for StoreHandle {
    fn from_ref(src: &SharedApp) -> Self { src.store.clone() }
}
impl MiniFromRef<SharedApp> for CounterLimit {
    fn from_ref(src: &SharedApp) -> Self { src.limit.clone() }
}

fn optimistic_update(app: &SharedApp, id: u64, new_name: &str, expected_ver: u64) -> Result<u64, u16> {
    let store = StoreHandle::from_ref(app);
    let mut guard = store.0.write().map_err(|_| 500u16)?;
    let entry = guard.get_mut(&id).ok_or(404u16)?;
    if entry.1 != expected_ver {
        return Err(409); // Xung đột phiên bản lạc quan
    }
    entry.0 = new_name.into();
    entry.1 += 1;
    Ok(entry.1)
}

fn main() {
    let app = SharedApp { store: StoreHandle::default(), limit: CounterLimit { max_items: 100 } };
    app.store.0.write().unwrap().insert(1, ("Ban đầu".into(), 1));

    // Hai luồng cùng đọc expected_version = 1 và đua nhau ghi: đúng 1 luồng thắng (200), luồng kia nhận 409!
    let mut handles = Vec::new();
    for i in 0..2 {
        let cloned = app.clone();
        handles.push(std::thread::spawn(move || optimistic_update(&cloned, 1, &format!("Worker-{i}"), 1)));
    }
    let results: Vec<Result<u64, u16>> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    let ok_count = results.iter().filter(|r| **r == Ok(2)).count();
    let conflict_count = results.iter().filter(|r| **r == Err(409)).count();
    assert_eq!((ok_count, conflict_count), (1, 1));
    assert_eq!(CounterLimit::from_ref(&app).max_items, 100);
    println!("Thí nghiệm 4 OK: 1 luồng nâng version=2, 1 luồng bị chặn 409 Conflict ({results:?}).");
}
```

### Thí nghiệm 5: Vỏ Middleware Củ hành (`RequestId`) & Xác thực `Bearer` Hằng thời gian

Thí nghiệm cuối ghép lớp vỏ middleware kiểu củ hành lên trên một hàm xử lý thuần túy: bảo đảm mọi phản hồi (kể cả lỗi `401` hay `403` do kiểm tra `Bearer` bằng so sánh hằng thời gian) đều mang header `x-request-id` tăng dần nguyên tử.

```rust
use std::sync::atomic::{AtomicU64, Ordering};

#[derive(Debug, Clone)]
struct HttpIn { path: &'static str, auth: Option<&'static str> }

#[derive(Debug, Clone)]
struct HttpOut { status: u16, req_id: String, body: &'static str }

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() { return false; }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) { diff |= x ^ y; }
    diff == 0
}

fn auth_middleware(req: &HttpIn, secret: &str, next: impl Fn(&HttpIn) -> (u16, &'static str)) -> (u16, &'static str) {
    let Some(hdr) = req.auth else { return (401, "thiếu Authorization"); };
    let Some(token) = hdr.strip_prefix("Bearer ") else { return (401, "sai chuẩn Bearer"); };
    if !constant_time_eq(token.as_bytes(), secret.as_bytes()) {
        return (403, "sai token quản trị");
    }
    next(req)
}

fn request_id_outer(counter: &AtomicU64, req: &HttpIn, next: impl Fn(&HttpIn) -> (u16, &'static str)) -> HttpOut {
    let seq = counter.fetch_add(1, Ordering::Relaxed) + 1;
    let (status, body) = next(req);
    HttpOut { status, req_id: format!("req-{seq}"), body }
}

fn main() {
    let counter = AtomicU64::new(0);
    let secret = "top-secret-key";
    let admin_core = |r: &HttpIn| if r.path == "/admin/stats" { (200, "stats:ok") } else { (404, "not-found") };

    let run = |req: HttpIn| request_id_outer(&counter, &req, |r| auth_middleware(r, secret, admin_core));

    let r1 = run(HttpIn { path: "/admin/stats", auth: None });
    let r2 = run(HttpIn { path: "/admin/stats", auth: Some("Bearer wrong-key") });
    let r3 = run(HttpIn { path: "/admin/stats", auth: Some("Bearer top-secret-key") });

    assert_eq!((r1.status, r1.req_id.as_str()), (401, "req-1"));
    assert_eq!((r2.status, r2.req_id.as_str()), (403, "req-2"));
    assert_eq!((r3.status, r3.req_id.as_str(), r3.body), (200, "req-3", "stats:ok"));
    println!("Thí nghiệm 5 OK: Lớp ngoài `x-request-id` bao trọn 401 -> 403 -> 200.");
}
```

---

### Giải phẫu Kiến trúc Workspace `ch61` + `ch61_axum` & Bất biến Cần Kiểm chứng

Chương này cung cấp trọn vẹn hai crate song hành trong workspace `code/`: phiên bản thuần `std` mô phỏng chính xác kiến trúc bên dưới (`code/ch61/src/main.rs`) và phiên bản thực chiến dùng Axum 0.8 + Tokio + Serde (`code/ch61_axum/src/main.rs`).

> **Chạy & kiểm thử nhanh hai crate** (từ thư mục `code/`):
> - `cargo run -p ch61` và `cargo test -p ch61` (`24` unit tests thuần `std`, `#![forbid(unsafe_code)]`, `0` `#[allow(dead_code)]`)
> - `cargo run -p ch61_axum` (tự kiểm tra ngoại tuyến tất định), `cargo run -p ch61_axum -- --serve` (mở HTTP server thật tại `127.0.0.1:3000`), và `cargo test -p ch61_axum` (`22` bài test HTTP qua `tower::ServiceExt::oneshot`, không mở cổng TCP).

#### 1. Kiến trúc Crate Thuần `std` [`code/ch61/src/main.rs`](./code/ch61/src/main.rs)

Tệp [`code/ch61/src/main.rs`](./code/ch61/src/main.rs) chia thành tám khối mô-đun có ranh giới rõ ràng:
- **Khối 1 — Mô hình HTTP (`Method`, `StatusCode`, `Headers`, `RequestParts`, `Request`, `Response`, `IntoResponse`)**: `Headers` chuẩn hóa mọi khóa về chữ thường (`to_ascii_lowercase`) trong `BTreeMap` để duyệt tất định; `Request::new` tự động tách URI thành `path` và `query`; `IntoResponse` ánh xạ mượt cả `StatusCode`, `String`, `(StatusCode, T)` lẫn `Result<T, E>`.
- **Khối 2 — Bộ phân tích Mini-JSON (`JsonValue`, `JsonError`, `parse_json`, `json_escape`)**: Bộ phân tích đệ quy hạ xuống thuần `std` giới hạn độ sâu `32`, tách rạch ròi lỗi cú pháp (`JsonError::Syntax` -> `400`) với lỗi lược đồ kiểu (`JsonError::Schema` -> `422`), đồng thời thoát ký tự an toàn qua `json_escape`.
- **Khối 3 — Mô hình Dữ liệu & Lỗi Ngữ nghĩa (`Product`, `NewProduct`, `UpdateProduct`, `PatchProduct`, `ProductQuery`, `AppError`)**: Mọi lỗi ánh xạ qua `AppError::into_response` thành JSON có cấu trúc `{"error":"...","message":"..."}`.
- **Khối 4 — Bộ trích xuất Kiểu tĩnh (`FromRef`, `ViaParts`, `ViaRequest`, `FromRequestParts`, `FromRequest`, `State`, `Path`, `Query`, `BearerAdmin`, `JsonPayload`)**: Hiện thực hóa đầy đủ quy tắc chỉ cho phép `JsonPayload` đứng cuối thông qua `EndpointHandler`, kết hợp hàm `constant_time_eq` cho xác thực token và kiểm tra `Content-Type` (`415`) + kích thước thân (`413`).
- **Khối 5 — Bộ định tuyến (`Router`, `MethodRouter`, `Segment`, `RouterError`)**: Chấm điểm độ đặc hiệu đoạn (`Static > Param > Wildcard`), bắt xung đột mẫu tuyến trùng cấu trúc trong `try_route`, tự động ánh xạ `HEAD` -> `GET`, sinh header `Allow` sắp xếp chữ cái cho `405`, hỗ trợ `.nest("/admin", ...)` và `.fallback(...)`.
- **Khối 6–8 — Lõi Nghiệp vụ (`AppState`, `CatalogHandle`), Vỏ Handler & `24` Unit Tests**: Kiểm chứng đầy đủ mọi nhánh thành công, biên lỗi giao thức (`400`, `401`, `403`, `404`, `405`, `409`, `413`, `415`, `422`), giải mã phần trăm URL và tạo bản ghi song song trên `4` luồng `std::thread` mà không mất dữ liệu hay trùng ID.

#### 2. Kiến trúc Crate Axum 0.8 Thực chiến [`code/ch61_axum/src/main.rs`](./code/ch61_axum/src/main.rs)

Bản Axum 0.8 thật giữ nguyên hoàn toàn triết lý thiết kế và lõi nghiệp vụ `CatalogHandle`, chỉ thay lớp vỏ HTTP bằng `axum 0.8`, `tokio 1`, `serde` và `serde_json` (`code/ch61_axum/Cargo.toml`):

```rust
// Trích đoạn kiến trúc lõi trong code/ch61_axum/src/main.rs (Axum 0.8 + FromRef + Middleware)
pub struct BearerAdmin;

impl<S> FromRequestParts<S> for BearerAdmin
where
    S: Send + Sync,
    ServiceConfig: FromRef<S>,
{
    type Rejection = AppError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let cfg = ServiceConfig::from_ref(state);
        let raw = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .ok_or_else(|| AppError::Unauthorized("thiếu header Authorization".into()))?;
        let token = raw.strip_prefix("Bearer ").ok_or_else(|| {
            AppError::Unauthorized("header Authorization phải dùng chuẩn Bearer".into())
        })?;
        if !constant_time_eq(token.as_bytes(), cfg.admin_token.as_bytes()) {
            return Err(AppError::Forbidden("token quản trị không hợp lệ".into()));
        }
        Ok(Self)
    }
}

pub fn app(state: AppState) -> Router {
    let max_body = state.config.max_body_bytes;
    let admin_router = Router::new().route("/stats", get(admin_stats));

    Router::new()
        .route("/health", get(health_check))
        .route("/products", get(list_products).post(create_product))
        .route("/products/featured", get(featured_products))
        .route(
            "/products/{id}",
            get(get_product)
                .put(update_product)
                .patch(patch_product)
                .delete(delete_product),
        )
        .nest("/admin", admin_router)
        .fallback(not_found_fallback)
        .with_state(state.clone())
        .layer(DefaultBodyLimit::max(max_body))
        .layer(middleware::from_fn_with_state(state, request_metrics_and_id))
}
```

Cấu trúc `tests` trong [`code/ch61_axum/src/main.rs`](./code/ch61_axum/src/main.rs) sử dụng `tower::ServiceExt::oneshot` cùng `http_body_util::BodyExt` để kiểm chứng trọn vẹn `22` kịch bản HTTP thực tế: từ `GET /health`, `POST /products` trả header `Location`, lọc truy vấn `?q=...&min_price=...&in_stock=true`, ưu tiên tuyến tĩnh `/products/featured`, `HEAD /products/{id}`, giới hạn `413` từ `DefaultBodyLimit::max`, `415` thiếu `Content-Type`, `400`/`422` từ `JsonRejection`, xung đột lạc quan `409`, `405` kèm `Allow`, xác thực `401`/`403`/`200` trên nhánh `.nest("/admin", ...)`, đến `tokio::join!` gọi đồng thời nhiều yêu cầu cùng lúc.

---

## Bảng tra cứu lỗi biên dịch & Cách khắc phục (Compiler Error Guide)

Khi xây dựng bộ định tuyến, bộ trích xuất và trạng thái chia sẻ trong Axum và Rust 2024, năm mã lỗi `rustc` dưới đây là những người gác cổng xuất hiện thường xuyên nhất:

| Mã lỗi `rustc` | Thông báo mẫu từ trình biên dịch | Nguyên nhân cốt lõi | Cách khắc phục chuẩn mực |
|---|---|---|---|
| **E0255** | ``the name `State` is defined multiple times`` | Tự định nghĩa `struct State` trong khi đã nhập `use axum::extract::State;` trong cùng mô-đun. | Đặt tên khác cho cấu trúc trạng thái như `AppState` hoặc `SharedState` (như `ch61` và `ch61_axum`). |
| **E0277** | `` `Rc<RefCell<Vec<String>>>` cannot be shared between threads safely `` (hoặc `the trait bound ... Handler<_, _> is not satisfied`) | Đưa kiểu không an toàn đa luồng (`Rc`, `RefCell`, `MutexGuard` qua `.await`) vào `AppState`, hoặc đặt `Json<T>` đứng trước `Path<T>`. | Dùng `Arc` + `RwLock`/`Mutex` (nhả khóa trước `.await`), tách `FromRef` cho tiểu trạng thái, và luôn đặt `Json<T>` ở tham số cuối. |
| **E0515** | ``cannot return value referencing temporary value`` | Trả thẳng tham chiếu `&Product` mượn từ `MutexGuard`/`RwLockReadGuard` tạm thời bị hủy ở cuối hàm. | Nhân bản (`.cloned()`) bản ghi ra ngoài trước khi kết thúc khối khóa; không để tham chiếu thoát khỏi phạm vi khóa. |
| **E0382** | ``use of moved value: `req.path` `` | Truyền quyền sở hữu `req` vào bộ trích xuất tiêu thụ thân (`FromRequest`) rồi tiếp tục đọc `req.path` ở dòng sau. | Đọc mọi thông tin từ `&req.parts` (`FromRequestParts`) trước khi giao `req` cho `FromRequest` ở bước cuối cùng. |
| **E0308** | ``mismatched types: expected `Response`, found `()` `` | Một nhánh `if`/`match` trong handler kết thúc bằng câu lệnh có `;` hoặc `println!`, trả về `()` thay vì `Response`/`StatusCode`. | Đảm bảo mọi nhánh trả về đúng kiểu cài `IntoResponse` và bỏ dấu `;` ở biểu thức kết quả cuối nhánh. |

### Chẩn đoán Thực tế từ `rustc --edition 2024`

Đoạn mã minh họa lỗi có chủ đích dưới đây (đặt trong ```` ```rust,ignore ````) tái hiện `E0255` khi trùng tên `State`:

```rust,ignore
mod extract {
    pub struct State<T>(pub T);
}
use extract::State;

pub struct State {
    pub count: u64,
}
```

Đầu ra nguyên văn từ `rustc --edition 2024`:

```text
error[E0255]: the name `State` is defined multiple times
  --> /tmp/ch61_diag.rs:12:1
   |
10 | use extract::State;
   |     -------------- previous import of the type `State` here
11 |
12 | pub struct State {
   | ^^^^^^^^^^^^^^^^ `State` redefined here
   |
   = note: `State` must be defined only once in the type namespace of this module
help: you can use `as` to change the binding name of the import
   |
10 | use extract::State as OtherState;
   |                    +++++++++++++
```

Và đoạn mã dưới đây (đặt trong ```` ```rust,ignore ````) tái tạo đồng thời bốn lỗi kiểu và mượn `E0277`, `E0308`, `E0515`, `E0382` trong bối cảnh chia sẻ trạng thái và trích xuất yêu cầu web:

```rust,ignore
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Arc, Mutex};

// 1. E0277: Trạng thái dùng Rc<RefCell<_>> không thỏa Send + Sync khi chia sẻ đa luồng
pub struct NonThreadSafeStore(pub Rc<RefCell<Vec<String>>>);

pub fn spawn_worker(store: Arc<NonThreadSafeStore>) {
    std::thread::spawn(move || {
        let _ = store.0.borrow().len();
    });
}

// 2. E0515: Trả tham chiếu gắn với MutexGuard tạm bị hủy cuối hàm
pub fn borrow_inside_guard(map: &Mutex<HashMap<u64, String>>, id: u64) -> Option<&String> {
    map.lock().unwrap().get(&id)
}

// 3. E0382: Dùng lại `req.path` sau khi `req` bị move vào bộ trích xuất thân
pub struct MiniRequest {
    pub path: String,
    pub body: Vec<u8>,
}

fn consume_json_body(req: MiniRequest) -> Vec<u8> {
    req.body
}

pub fn bad_extractor_order(req: MiniRequest) -> (String, Vec<u8>) {
    let body = consume_json_body(req);
    (req.path, body)
}

// 4. E0308: Nhánh xử lý thiếu giá trị trả về (`()` thay vì `u16`)
pub fn bad_handler_return(found: bool) -> u16 {
    if found {
        200
    } else {
        println!("missing");
    }
}
```

Đầu ra chẩn đoán nguyên văn từ `rustc --edition 2024 --crate-type lib`:

```text
error[E0277]: `Rc<RefCell<Vec<String>>>` cannot be shared between threads safely
   --> /tmp/ch61_diag2.rs:10:24
    |
 10 |       std::thread::spawn(move || {
    |  _____------------------_^
    | |     |
    | |     required by a bound introduced by this call
 11 | |         let _ = store.0.borrow().len();
 12 | |     });
    | |_____^ `Rc<RefCell<Vec<String>>>` cannot be shared between threads safely
    |
    = help: within `NonThreadSafeStore`, the trait `Sync` is not implemented for `Rc<RefCell<Vec<String>>>`
note: required because it appears within the type `NonThreadSafeStore`
   --> /tmp/ch61_diag2.rs:7:31
    |
  7 | pub struct NonThreadSafeStore(pub Rc<RefCell<Vec<String>>>);
    |                               ^^^^^^^^^^^^^^^^^^^^^^^^^^^^ required by this field
    = note: required for `Arc<NonThreadSafeStore>` to implement `Send`
note: required because `store` is used within this closure
   --> /tmp/ch61_diag2.rs:11:17
    |
 11 |         let _ = store.0.borrow().len();
    |                 ^^^^^
note: required by a bound in `spawn`
   --> /usr/local/Cellar/rust/1.100.1/lib/rustlib/src/rust/library/std/src/thread/functions.rs:128:8
    |
125 | pub fn spawn<F, T>(f: F) -> JoinHandle<T>
...
128 |     F: Send + 'static,
    |        ^^^^ required by this bound in `spawn`

error[E0308]: mismatched types
  --> /tmp/ch61_diag2.rs:39:12
   |
39 |       } else {
   |  ____________^
40 | |         println!("missing");
41 | |     }
   | |_____^ expected `u16`, found `()`

error[E0515]: cannot return value referencing temporary value
  --> /tmp/ch61_diag2.rs:17:5
   |
17 |     map.lock().unwrap().get(&id)
   |     -------------------^^^^^^^^^
   |     |
   |     returns a value referencing data owned by the current function
   |     temporary value created here

error[E0382]: use of moved value: `req.path`
  --> /tmp/ch61_diag2.rs:32:6
   |
30 | pub fn bad_extractor_order(req: MiniRequest) -> (String, Vec<u8>) {
   |                            --- move occurs because `req` has type `MiniRequest`, which does not implement the `Copy` trait
31 |     let body = consume_json_body(req);
   |                                  --- value moved here
32 |     (req.path, body)
   |      ^^^^^^^^ value used here after move

error: aborting due to 5 previous errors
```

Phiên bản đã sửa sạch toàn bộ năm lỗi trên theo chuẩn Rust 2024 (biên dịch trơn tru không cảnh báo):

```rust
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

mod extract {
    pub struct State<T>(pub T);
}
use extract::State;

pub struct AppState {
    pub items: RwLock<Vec<String>>,
}

pub fn spawn_worker(state: State<Arc<AppState>>) -> usize {
    let shared = state.0;
    std::thread::spawn(move || shared.items.read().unwrap().len())
        .join()
        .unwrap()
}

pub fn clone_inside_guard(map: &RwLock<HashMap<u64, String>>, id: u64) -> Option<String> {
    map.read().unwrap().get(&id).cloned()
}

pub struct MiniRequest {
    pub path: String,
    pub body: Vec<u8>,
}

fn consume_json_body(req: MiniRequest) -> Vec<u8> {
    req.body
}

pub fn good_extractor_order(req: MiniRequest) -> (String, Vec<u8>) {
    let path = req.path.clone();
    let body = consume_json_body(req);
    (path, body)
}

pub fn good_handler_return(found: bool) -> u16 {
    if found { 200 } else { 404 }
}
```

---

## Tóm tắt chương & Bài tập rèn luyện (Summary & Exercises)

### 5 Điểm cốt lõi cần ghi nhớ

1. **Vòng đời yêu cầu web qua bốn tầng tách biệt**: Định tuyến (`Router`) -> Trích xuất (`FromRequestParts` trước, `FromRequest` cuối) -> Xử lý (`Handler` + Lõi thuần túy) -> Phản hồi (`IntoResponse`).
2. **Định tuyến Axum 0.8 theo cây tiền tố `matchit`**: Dùng cú pháp `{id}` và `{*rest}`, ưu tiên đoạn tĩnh hơn tham số động bất kể thứ tự khai báo, bắt xung đột cấu trúc ngay lúc khởi tạo, tự động hỗ trợ `HEAD` và trả `405` kèm header `Allow`.
3. **Hệ thống kiểu làm giao diện an toàn**: `FromRequestParts` mượn siêu dữ liệu nên xếp tự do; `FromRequest` tiêu thụ `Request` bằng *move* nên chỉ có một và luôn đứng cuối. Cắt sớm ở header (`401`/`403`/`415`) và giới hạn thân (`413`) bảo vệ lõi khỏi chi phí giải mã rác.
4. **Trạng thái chia sẻ `AppState` + `FromRef` + Kỷ luật khóa ngắn**: Dùng `#[derive(Clone)]` bọc `Arc<RwLock<...>>` và `AtomicU64`, tách tiểu trạng thái bằng `FromRef` hợp lệ quy tắc mồ côi, nhả guard trước `.await` và dùng `version` để bắt `409 Conflict`.
5. **Lõi thuần túy – Vỏ mệnh lệnh & Kiểm thử không mở cổng**: Giữ nghiệp vụ đồng bộ thuần trong `CatalogHandle` và kiểm thử toàn bộ đường ống HTTP Axum 0.8 trong RAM qua `tower::ServiceExt::oneshot`.

### Bài tập rèn luyện tự giải

1. **Bài tập 1 (Cơ bản — Chuẩn hóa Mẫu Tuyến & Phát hiện Xung đột Tham số Động)**:
   Viết hàm `pub fn audit_route_table(specs: &[(Method, &str)]) -> Result<Vec<String>, String>` (sử dụng kiểu `Method`, `Router`, `AppState`, `get`, `get_product` của crate `ch61`) để chuẩn hóa từng phân đoạn mẫu tuyến (`Static(s)` giữ nguyên, `{param}` biến thành `"{*}"`, `{*rest}` biến thành `"{**}"`), từ chối mọi ký tự đại diện không nằm ở cuối đường dẫn, từ chối cặp `(Method, đường_dẫn_chuẩn)` trùng cấu trúc (ví dụ `GET /products/{id}` với `GET /products/{item_id}`), đồng thời đối chiếu kết quả qua `Router::<AppState>::try_route`. Viết `#[test]` kiểm chứng cả trường hợp hợp lệ lẫn phát hiện xung đột.
2. **Bài tập 2 (Trung bình — Bộ bọc Middleware `Idempotency-Key` Chống Tạo Trùng Khi Thử Lại)**:
   Viết cấu trúc `pub struct IdempotencyMiddleware` bọc quanh `BoundApp<AppState>` với phương thức `pub fn handle(&mut self, req: Request) -> Response`: khi nhận `Method::Post` kèm header `idempotency-key`, lưu lại phản hồi theo khóa `(đường_dẫn, idempotency_key)` để lần gửi lại tiếp theo trả thẳng phản hồi đã lưu kèm header `x-idempotent-replay: true` (tránh tạo bản ghi thứ hai hoặc báo lỗi `409` khi client thử lại do rớt mạng); mọi yêu cầu khác hoặc không có khóa đi thẳng qua `BoundApp` kèm `x-idempotent-replay: false`. Viết `#[test]` kiểm chứng.
3. **Bài tập 3 (Nâng cao — Hợp nhất API `ch61`: Bộ Kiểm định Vòng đời CRUD, Xung đột `409`, `405` & Đa luồng)**:
   Sử dụng trực tiếp các API công khai trong `code/ch61/src/main.rs` (`AppState`, `build_app`, `Request`, `Method`, `StatusCode`), viết hàm `pub fn audit_backend_lifecycle() -> (u16, u16, u16, u16, u16, usize)` thực hiện một kịch bản kiểm định hoàn chỉnh: (a) thử `GET /admin/stats` không token (`401`) và sai token (`403`); (b) tạo `2` sản phẩm (`201`) và kiểm tra tạo trùng SKU (`409`); (c) lọc `GET /products?min_price=200000&in_stock=true` để lấy số lượng khớp; (d) cập nhật `PUT /products/1` với `expected_version = 1` thành công rồi gửi lại `expected_version = 1` để thu mã `409`; (e) gửi `OPTIONS /products/1` để xác minh `405` kèm header `Allow`; (f) xóa `DELETE /products/1` (`204`) rồi kiểm tra `GET /admin/stats` có token hợp lệ (`200`). Trả về bộ sáu `(s_unauth, s_forbidden, s_dup_sku, s_stale_ver, s_method_not_allowed, filtered_count)` và viết `#[test]` khẳng định giá trị trả về.

---

### Gợi ý & Lời giải

<details>
<summary><b>Bài tập 1 — Gợi ý</b></summary>

Tách đường dẫn bằng `.trim_matches('/').split('/')`. Nếu một đoạn có dạng `{*...}` mà chưa phải phần tử cuối của lát cắt thì trả `Err(...)`. Dùng `std::collections::HashSet<(Method, Vec<String>)>` để phát hiện hai tuyến có cùng phương thức và cùng hình dạng cấu trúc (bất kể tên tham số `{id}` hay `{item_id}`). Cuối cùng dựng `Router::<AppState>::new().try_route(...)` cho từng phần tử để xác nhận khớp hành vi thật của `ch61`.
</details>

<details><summary><b>Bài tập 1 — Lời giải</b></summary>

```rust
use std::collections::HashSet;

pub fn audit_route_table(specs: &[(Method, &str)]) -> Result<Vec<String>, String> {
    let mut seen: HashSet<(Method, Vec<String>)> = HashSet::new();
    let mut normalized_list = Vec::with_capacity(specs.len());
    let mut router = Router::<AppState>::new();

    for &(method, raw_path) in specs {
        let trimmed = raw_path.trim_matches('/');
        let parts: Vec<&str> = if trimmed.is_empty() {
            Vec::new()
        } else {
            trimmed.split('/').collect()
        };
        let mut shape = Vec::with_capacity(parts.len());
        for (idx, part) in parts.iter().enumerate() {
            if let Some(inner) = part.strip_prefix('{').and_then(|s| s.strip_suffix('}')) {
                if inner.starts_with('*') {
                    if idx + 1 != parts.len() {
                        return Err(format!("wildcard '{part}' phải đứng ở đoạn cuối"));
                    }
                    shape.push("{**}".to_string());
                } else if inner.is_empty() {
                    return Err("tham số động rỗng '{}'".into());
                } else {
                    shape.push("{*}".to_string());
                }
            } else {
                shape.push((*part).to_string());
            }
        }

        if !seen.insert((method, shape.clone())) {
            return Err(format!("xung đột tuyến {} /{}", method, shape.join("/")));
        }
        let mr = MethodRouter::new().on(method, health_check);
        router = router.try_route(raw_path, mr).map_err(|e| e.to_string())?;
        normalized_list.push(format!("{} /{}", method, shape.join("/")));
    }
    Ok(normalized_list)
}

#[test]
fn ex1_route_conflict_and_priority_audit() {
    let valid = audit_route_table(&[
        (Method::Get, "/products/{id}"),
        (Method::Get, "/products/featured"),
        (Method::Post, "/products"),
        (Method::Get, "/files/{*rest}"),
    ])
    .unwrap();
    assert_eq!(valid.len(), 4);
    assert_eq!(valid[0], "GET /products/{*}");

    let conflict = audit_route_table(&[
        (Method::Get, "/products/{id}"),
        (Method::Get, "/products/{item_id}"),
    ])
    .unwrap_err();
    assert!(conflict.contains("xung đột"));

    let bad_wild = audit_route_table(&[(Method::Get, "/files/{*rest}/tail")]).unwrap_err();
    assert!(bad_wild.contains("đoạn cuối"));
}
```
</details>

<details>
<summary><b>Bài tập 2 — Gợi ý</b></summary>

Lưu `cache: std::collections::HashMap<(String, String), Response>` bên trong `IdempotencyMiddleware { app: BoundApp<AppState>, cache: ... }`. Trong `handle`, chỉ kiểm tra `req.parts.method == Method::Post` và lấy giá trị từ `req.parts.headers.get("idempotency-key")`. Nếu đã có trong `cache`, nhân bản `Response` đã lưu và gắn `.with_header("x-idempotent-replay", "true")`; nếu chưa có, gọi `self.app.handle(req)`, lưu bản sao phản hồi vào `cache`, rồi trả phản hồi kèm `"x-idempotent-replay": "false"`.
</details>

<details><summary><b>Bài tập 2 — Lời giải</b></summary>

```rust
use std::collections::HashMap;

pub struct IdempotencyMiddleware {
    app: BoundApp<AppState>,
    cache: HashMap<(String, String), Response>,
}

impl IdempotencyMiddleware {
    pub fn new(app: BoundApp<AppState>) -> Self {
        Self {
            app,
            cache: HashMap::new(),
        }
    }

    pub fn handle(&mut self, req: Request) -> Response {
        if req.parts.method == Method::Post
            && let Some(key) = req.parts.headers.get("idempotency-key")
        {
            let cache_key = (req.parts.path.clone(), key.to_string());
            if let Some(cached) = self.cache.get(&cache_key) {
                return cached.clone().with_header("x-idempotent-replay", "true");
            }
            let res = self.app.handle(req);
            self.cache.insert(cache_key, res.clone());
            return res.with_header("x-idempotent-replay", "false");
        }
        self.app
            .handle(req)
            .with_header("x-idempotent-replay", "false")
    }
}

#[test]
fn ex2_idempotency_middleware_replays_post_safely() {
    let mut mw = IdempotencyMiddleware::new(build_app(AppState::default()));
    let payload = r#"{"sku":"IDEM-1","name":"Ổ cứng NVMe","price":1800000,"stock":4}"#;

    let first = mw.handle(
        Request::new(Method::Post, "/products")
            .with_header("idempotency-key", "req-abc-123")
            .with_json(payload),
    );
    assert_eq!(first.status, StatusCode::CREATED);
    assert_eq!(first.headers.get("x-idempotent-replay"), Some("false"));

    // Gửi lại cùng yêu cầu với cùng Idempotency-Key -> KHÔNG báo 409 trùng SKU, phát lại 201!
    let replay = mw.handle(
        Request::new(Method::Post, "/products")
            .with_header("idempotency-key", "req-abc-123")
            .with_json(payload),
    );
    assert_eq!(replay.status, StatusCode::CREATED);
    assert_eq!(replay.headers.get("x-idempotent-replay"), Some("true"));
    assert_eq!(replay.body, first.body);

    // Kiểm tra thực tế chỉ có 1 sản phẩm được tạo trong kho.
    let stats = mw.handle(
        Request::new(Method::Get, "/admin/stats").with_bearer("dev-admin-secret"),
    );
    assert!(stats.body_str().contains("\"total_products\":1"));
}
```
</details>

<details>
<summary><b>Bài tập 3 — Gợi ý</b></summary>

Khởi tạo `let app = build_app(AppState::default());` rồi thực hiện tuần tự các lời gọi `app.handle(...)`. Khi lọc `GET /products?min_price=200000&in_stock=true`, có thể kiểm tra kết quả JSON trả về bằng `parse_json(filtered.body_str())` và khớp `JsonValue::Array(items)` để lấy `items.len()` chính xác tuyệt đối.
</details>

<details><summary><b>Bài tập 3 — Lời giải</b></summary>

```rust
pub fn audit_backend_lifecycle() -> (u16, u16, u16, u16, u16, usize) {
    let app = build_app(AppState::default());

    let r_unauth = app.handle(Request::new(Method::Get, "/admin/stats"));
    let r_forbidden = app.handle(Request::new(Method::Get, "/admin/stats").with_bearer("wrong"));

    let c1 = app.handle(
        Request::new(Method::Post, "/products")
            .with_json(r#"{"sku":"A-1","name":"Bàn phím","price":500000,"stock":3}"#),
    );
    assert_eq!(c1.status, StatusCode::CREATED);

    let c2 = app.handle(
        Request::new(Method::Post, "/products")
            .with_json(r#"{"sku":"B-2","name":"Cáp USB-C","price":120000,"stock":10}"#),
    );
    assert_eq!(c2.status, StatusCode::CREATED);

    let dup_sku = app.handle(
        Request::new(Method::Post, "/products")
            .with_json(r#"{"sku":"a-1","name":"Trùng","price":900000,"stock":1}"#),
    );

    let filtered = app.handle(Request::new(
        Method::Get,
        "/products?min_price=200000&in_stock=true",
    ));
    assert_eq!(filtered.status, StatusCode::OK);
    let filtered_count = match parse_json(filtered.body_str()).expect("JSON danh sách hợp lệ") {
        JsonValue::Array(items) => items.len(),
        _ => 0,
    };

    let put_ok = app.handle(
        Request::new(Method::Put, "/products/1")
            .with_json(r#"{"sku":"A-1","name":"Bàn phím Pro","price":650000,"stock":2,"expected_version":1}"#),
    );
    assert_eq!(put_ok.status, StatusCode::OK);

    let stale_put = app.handle(
        Request::new(Method::Put, "/products/1")
            .with_json(r#"{"sku":"A-1","name":"Ghi đè cũ","price":700000,"stock":2,"expected_version":1}"#),
    );

    let bad_method = app.handle(Request::new(Method::Options, "/products/1"));
    assert!(bad_method.headers.get("allow").is_some());

    let deleted = app.handle(Request::new(Method::Delete, "/products/1"));
    assert_eq!(deleted.status, StatusCode::NO_CONTENT);

    let admin_ok = app.handle(
        Request::new(Method::Get, "/admin/stats").with_bearer("dev-admin-secret"),
    );
    assert_eq!(admin_ok.status, StatusCode::OK);

    (
        r_unauth.status.as_u16(),
        r_forbidden.status.as_u16(),
        dup_sku.status.as_u16(),
        stale_put.status.as_u16(),
        bad_method.status.as_u16(),
        filtered_count,
    )
}

#[test]
fn ex3_full_lifecycle_audit_verifies_statuses_and_invariants() {
    assert_eq!(
        audit_backend_lifecycle(),
        (401, 403, 409, 409, 405, 1)
    );
}
```
</details>

---

## Tài liệu gốc & Đọc thêm

1. Tokio Contributors — *`axum` Web Framework & Extractor Architecture* (<https://docs.rs/axum/>).
2. The Rust and WebAssembly Working Group — *The Rust and WebAssembly Book* (<https://rustwasm.github.io/docs/book/>) & *Leptos Reactive Book*.
3. Evan Czaplicki — *The Elm Architecture (TEA)*, *Tauri 2.0 Architecture* & *Learn `wgpu`*.
